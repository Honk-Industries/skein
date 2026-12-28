//! `skein add` and `skein refresh`. A route is a pinned configuration for one model, stored in its own file.
//!
//! Model information comes from OpenRouter's public list. The API key isn't sent, no model is contacted, and
//! a role can use a new route only if the user allows it.

use crate::ask::{home, state_folder, Fail};
use crate::desk::when;
use crate::setup::{names, plan_route, private_folder, read_route, save, write_new};
use crate::voice::{one_line, say};
use crate::Given;
use serde_json::value::RawValue;
use serde_json::{json, Value};
use skein::claude_code;
use skein::config::{day, Billing, PriceConfig, RouteConfig, SkeinConfig, EFFORTS};
use skein::durability::ExclusiveLock;
use skein::http_client::get_public_json;
use skein::models::{
    plan_models, saved_models, AccountModels, OfferedModel, SavedModels, Service, Source,
};
use skein::price::{per_request, picos, ConditionalPrice};
use skein::responses;
use skein::role::{self, check_name, plain, short};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

const OPENROUTER: &str = "https://openrouter.ai/api/v1";

/// Replace or add one value in the text of a settings file, leaving everything else unchanged.
pub fn with_value(text: &str, name: &str, new: &Value) -> Option<String> {
    let all: BTreeMap<String, &RawValue> = serde_json::from_str(text).ok()?;
    let words = serde_json::to_string_pretty(new)
        .ok()?
        .replace('\n', "\n  ");
    let changed = match all.get(name) {
        Some(old) => {
            let at = old.get().as_ptr() as usize - text.as_ptr() as usize;
            format!("{}{words}{}", &text[..at], &text[at + old.get().len()..])
        }
        None => text.replacen('{', &format!("{{\n  \"{name}\": {words},"), 1),
    };
    let mut wanted: Value = serde_json::from_str(text).ok()?;
    wanted[name] = new.clone();
    (serde_json::from_str::<Value>(&changed).ok()? == wanted).then_some(changed)
}

/// Remove one value from the text of a settings file, leaving everything else unchanged.
pub fn without_value(text: &str, name: &str) -> Option<String> {
    let all: BTreeMap<String, &RawValue> = serde_json::from_str(text).ok()?;
    let Some(old) = all.get(name) else {
        return Some(text.to_string());
    };
    let start = old.get().as_ptr() as usize - text.as_ptr() as usize;
    let end = start + old.get().len();
    let key = text[..start].rfind(&format!("\"{name}\""))?;
    let after = text[end..].trim_start();
    let changed = match after.strip_prefix(',') {
        Some(rest) => format!("{}{}", &text[..key], rest.trim_start()),
        None => {
            let before = text[..key].trim_end();
            let before = before.strip_suffix(',').unwrap_or(before);
            format!("{before}{}", &text[end..])
        }
    };
    let mut wanted: Value = serde_json::from_str(text).ok()?;
    wanted.as_object_mut()?.remove(name);
    (serde_json::from_str::<Value>(&changed).ok()? == wanted).then_some(changed)
}

/// Convert a price per token to a price per million tokens, rounded to six decimal places. Used only for
/// display.
fn per_million(one: &Value) -> Option<String> {
    let millionths = picos(one.as_str()?)?;
    let part = format!("{:06}", millionths % 1_000_000);
    Some(format!(
        "{}.{:0<2}",
        millionths / 1_000_000,
        part.trim_end_matches('0')
    ))
}

pub fn today() -> String {
    let now = std::time::UNIX_EPOCH
        .elapsed()
        .map_or(0, |d| d.as_millis() as u64);
    when(now)[..10].to_string()
}

/// A model at OpenRouter, with its providers.
struct Listed {
    all: Vec<Value>,
    efforts: Vec<String>,
}

impl Listed {
    fn find(base: &str, model: &str) -> Result<Self, String> {
        let plain = |b: u8| b.is_ascii_alphanumeric() || b"-._:/".contains(&b);
        if !model.bytes().all(plain)
            || model.split('/').count() != 2
            || model.split('/').any(|p| p.starts_with('.'))
        {
            return Err(format!(
                "{model:?} is not a valid OpenRouter model name, such as google/gemini-helium"
            ));
        }
        let get = |what: String| {
            get_public_json(&format!("{base}/{what}"))?
                .ok_or_else(|| format!("OpenRouter doesn't offer a model {model:?}"))
        };
        let about = get(format!("model/{model}"))?;
        let who = get(format!("models/{model}/endpoints"))?;
        let all = who["data"]["endpoints"]
            .as_array()
            .filter(|a| !a.is_empty());
        let takes = |e: &str| {
            about["data"]["reasoning"]["supported_efforts"]
                .as_array()
                .is_some_and(|a| a.iter().any(|v| v == e))
        };
        Ok(Self {
            all: all
                .ok_or_else(|| format!("{model} currently has no provider at OpenRouter"))?
                .clone(),
            efforts: EFFORTS
                .iter()
                .filter(|e| takes(e))
                .map(|e| e.to_string())
                .collect(),
        })
    }

    fn by(&self, tag: &str) -> Option<&Value> {
        self.all.iter().find(|e| e["tag"] == tag)
    }
}

/// The models at OpenRouter whose names contain all of these words, newest first. The entire public list is
/// requested, so the search terms are not sent.
fn find_models(base: &str, words: &str) -> Result<Vec<Value>, String> {
    let all =
        get_public_json(&format!("{base}/models"))?.ok_or("OpenRouter returned no model list")?;
    let all = all["data"]
        .as_array()
        .ok_or("can't read OpenRouter's model list")?;
    let words: Vec<String> = words
        .to_lowercase()
        .split_whitespace()
        .map(str::to_string)
        .collect();
    let fits = |m: &&Value| {
        let text = format!(
            "{} {}",
            m["id"].as_str().unwrap_or(""),
            m["name"].as_str().unwrap_or("")
        )
        .to_lowercase();
        words.iter().all(|w| text.contains(w))
    };
    let mut found: Vec<&Value> = all.iter().filter(fits).collect();
    found.sort_by_key(|m| std::cmp::Reverse(m["created"].as_u64()));
    let one = |m: &Value| {
        let name = one_line(m["id"].as_str()?).to_string();
        let price = price(m).map(|p| p.brief()).ok();
        let takes = m["context_length"]
            .as_u64()
            .map(|n| format!("takes {}k tokens", n / 1000));
        let about = [price, takes]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join(" · ");
        Some(json!({"name": name, "about": one_line(&about)}))
    };
    Ok(found.into_iter().filter_map(one).collect())
}

fn price(served: &Value) -> Result<PriceConfig, String> {
    let all = &served["pricing"];
    let missing = || format!("can't read its price: {all}");
    let mut price = PriceConfig {
        input_usd: per_million(&all["prompt"]).ok_or_else(missing)?,
        cached_input_usd: per_million(&all["input_cache_read"]),
        cache_write_usd: per_million(&all["input_cache_write"]),
        output_usd: per_million(&all["completion"]).ok_or_else(missing)?,
        request_usd: all["request"].as_str().and_then(per_request),
        checked_on: today(),
        ..PriceConfig::default()
    };
    // The list contains an entry for every hour of the week. Keep only prices that differ, and each price once.
    for other in all["overrides"].as_array().into_iter().flatten() {
        let is_usual = |name: &str| {
            per_million(&other[name]).is_none_or(|usd| per_million(&all[name]) == Some(usd))
        };
        let names = [
            "prompt",
            "input_cache_write",
            "input_cache_read",
            "completion",
        ];
        if names
            .iter()
            .any(|name| per_million(&other[*name]).is_some())
            && names.into_iter().all(is_usual)
        {
            continue;
        }
        let hour = |v: &Value| v.as_u64().map(|n| format!("{:02}:{:02}", n / 100, n % 100));
        let hours = hour(&other["utc_start"])
            .zip(hour(&other["utc_end"]))
            .map(|(from, to)| [from, to]);
        let days = other["utc_days"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str);
        let new = ConditionalPrice {
            above_tokens: other["min_prompt_tokens"].as_u64(),
            days: days.map(str::to_string).collect(),
            hours: Vec::new(),
            input_usd: per_million(&other["prompt"]),
            cached_input_usd: per_million(&other["input_cache_read"]),
            cache_write_usd: per_million(&other["input_cache_write"]),
            output_usd: per_million(&other["completion"]),
        };
        let same = |c: &&mut ConditionalPrice| {
            hours.is_some()
                && !c.hours.is_empty()
                && ConditionalPrice {
                    hours: Vec::new(),
                    ..(**c).clone()
                } == new
        };
        match price.conditional.iter_mut().find(same) {
            Some(c) => c.hours.extend(hours),
            None => price.conditional.push(ConditionalPrice {
                hours: hours.into_iter().collect(),
                ..new
            }),
        }
    }
    Ok(price)
}

fn context_size(served: &Value) -> Option<u64> {
    let (all, sent) = (
        served["context_length"].as_u64(),
        served["max_prompt_tokens"].as_u64(),
    );
    all.into_iter().chain(sent).filter(|n| *n > 0).min()
}

fn load(text: &str) -> Result<RouteConfig, String> {
    serde_json::from_str(text).map_err(|e| plain(&e))
}

/// Additional request fields for new OpenRouter routes.
fn default_request_fields() -> Value {
    json!({"provider": {"data_collection": "deny"}})
}

/// An existing route that is equivalent to the one to be created: same model, provider, address, tier,
/// request fields and, if specified, effort.
fn equivalent_route(
    routes: &Path,
    base: &str,
    model: &str,
    tag: Option<&str>,
    tier: Option<&str>,
    effort: Option<&str>,
) -> Option<String> {
    names(routes).into_iter().find(|name| {
        let r = read_route(routes, name);
        let only = tag.map_or(Value::Null, |t| json!([t]));
        r["model"] == model
            && r["provider_only"] == only
            && match tag {
                None => r["billing"] == "subscription",
                Some(_) => {
                    r["base_url"] == base
                        && r["service_tier"].as_str() == tier
                        && r["request"] == default_request_fields()
                }
            }
            && effort.is_none_or(|e| r["reasoning_effort"] == e)
    })
}

/// The OpenRouter address and credential file, taken from an existing route if there is one.
fn account(config: &Path) -> (String, Value) {
    let (routes, key) = (config.join("routes"), json!(config.join("openrouter.key")));
    let existing = names(&routes)
        .iter()
        .map(|r| read_route(&routes, r))
        .find(|r| {
            r["billing"] == "metered"
                && (r["credential_file"] == key || r["base_url"] == OPENROUTER)
        });
    existing.map_or((OPENROUTER.to_string(), key), |r| {
        (
            r["base_url"].as_str().unwrap_or(OPENROUTER).to_string(),
            r["credential_file"].clone(),
        )
    })
}

/// Change a settings file, if it has not been modified in the meantime.
pub fn change(file: &Path, before: &str, after: Option<String>, by_hand: &str) -> Result<(), Fail> {
    let after = after.ok_or_else(|| format!("{by_hand} yourself: {}", short(file)))?;
    save(file, &after, Some(before))
}

/// Allow a role to use a route. It is added at the end, so the default route doesn't change. If the role
/// inherits its routes, it gets its own list.
fn allow(config: &Path, role: &str, route: &str) -> Result<(), Fail> {
    check_name("role", role)?;
    let here = std::env::current_dir().map_err(|e| format!("current directory: {e}"))?;
    let file = config.join(format!("roles/{role}.json"));
    let text = fs::read_to_string(&file).map_err(|e| format!("{}: {e}", short(&file)))?;
    let mut routes = role::routes(config, role, &here)?;
    if !routes.iter().any(|r| r == route) {
        routes.push(route.into());
        let new = with_value(&text, "routes", &json!(routes));
        if let Some(new) = &new {
            let words = role::prompt_of(config, role, &here);
            role::try_out(config, role, new, words, &here)?;
        }
        change(&file, &text, new, &format!("add {route:?} to \"routes\""))?;
    }
    say(&format!(
        "{role} can now use it: skein ask -r {role} -m {route}\n"
    ))
    .map_err(Fail::from)
}

pub fn add(g: &Given) -> Result<i32, Fail> {
    let config = home()?.join(".config/skein");
    let routes = config.join("routes");
    private_folder(&routes)?;
    let (name, role) = (g.value("-n"), g.value("-r"));
    if let Some(name) = name {
        check_name("route", name)?;
    }
    if let Some(role) = role {
        check_name("role", role)?;
        if !config.join(format!("roles/{role}.json")).is_file() {
            return Err(Fail::from(format!("role {role:?} not found")).hint("skein role"));
        }
    }
    let wanted = g.operands[0].as_str();
    if g.has("-l") {
        let found = find_models(&account(&config).0, wanted)?;
        if g.has("-j") {
            return say(&format!("{}\n", json!({"skein_add": 1, "models": found})))
                .map(|()| 0)
                .map_err(Fail::from);
        }
        let text = |m: &Value, k: &str| m[k].as_str().unwrap_or("").to_string();
        let wide = found
            .iter()
            .map(|m| text(m, "name").len())
            .max()
            .unwrap_or(0);
        for m in &found {
            say(&format!(
                "{:wide$}  {}\n",
                text(m, "name"),
                text(m, "about")
            ))?;
        }
        if found.is_empty() {
            say(&format!("No model at OpenRouter matches {wanted:?}.\n"))?;
        } else {
            say("Prices are per million tokens. To list the providers of a model: skein add MODEL\n")?;
        }
        return Ok(i32::from(found.is_empty()));
    }
    // The default tier is used if none is specified.
    let tier = g.value("-t").filter(|t| *t != "default");
    if let Some(t) = tier.filter(|t| !["flex", "priority"].contains(t)) {
        return Err(format!("the tier must be default, flex or priority, not {t:?}").into());
    }
    let (rest, effort) = match wanted.rsplit_once(':') {
        Some((rest, e)) if EFFORTS.contains(&e) => (rest, Some(e)),
        _ => (wanted, None),
    };
    let (model, tag) = rest
        .split_once('@')
        .map_or((rest, None), |(m, t)| (m, Some(t)));
    let lacks = |efforts: &[String], e: &str| match efforts.join(", ") {
        all if all.is_empty() => Fail::from(format!(
            "{model} doesn't support efforts, so {e:?} can't be used"
        )),
        all => Fail::from(format!("{model} supports the efforts {all}, not {e:?}")),
    };

    if tier.is_some() && tag.is_none() {
        return Err(
            "-t requires an OpenRouter model with a provider: -t flex model@provider".into(),
        );
    }
    let is_route = tag.is_none() && effort.is_none() && check_name("route", model).is_ok();
    let made = if is_route && name.is_none() && routes.join(format!("{model}.json")).is_file() {
        // The name of an existing route.
        model.to_string()
    } else if !model.contains('/') {
        let known = plan_models(&saved_lists());
        let by_model = known.iter().find(|m| m.model == model);
        let Some(found) = by_model.or_else(|| known.iter().find(|m| m.name == model)) else {
            let all: Vec<&str> = known.iter().map(|m| m.name.as_str()).collect();
            return Err(Fail::from(format!(
                "{model:?} is neither a route nor a known model of a subscription, which are {}; a model at OpenRouter \
                 is named as in google/gemini-helium",
                all.join(", ")
            ))
            .hint("skein refresh --models"));
        };
        let model = found.model.as_str();
        if tag.is_some() {
            return Err("the provider of a subscription can't be selected".into());
        }
        let mut known = claude_code::EFFORTS.map(String::from).to_vec();
        known.retain(|e| found.efforts.as_ref().is_none_or(|all| all.contains(e)));
        if let Some(e) = effort.filter(|e| !known.iter().any(|k| k == e)) {
            return Err(lacks(&known, e));
        }
        match equivalent_route(&routes, "", model, None, None, effort).filter(|_| name.is_none()) {
            Some(existing) => existing,
            None => {
                let mut route =
                    plan_route(&config, model, found.context_tokens, Some(&known), true)?;
                if let Some(e) = effort {
                    route["reasoning_effort"] = json!(e);
                }
                create(&config, name.unwrap_or(&found.name), &route)?
            }
        }
    } else {
        let (base, key) = account(&config);
        if let Some(existing) = tag
            .and_then(|t| equivalent_route(&routes, &base, model, Some(t), tier, effort))
            .filter(|_| name.is_none())
        {
            existing
        } else {
            let listed = Listed::find(&base, model)?;
            let Some(tag) = tag else {
                return providers(model, &listed, g.has("-j"));
            };
            let served = listed.by(tag).ok_or_else(|| {
                Fail::from(format!("{tag:?} is not a provider of {model}"))
                    .hint(format!("skein add {model}"))
            })?;
            if let Some(e) = effort.filter(|e| !listed.efforts.iter().any(|k| k == e)) {
                return Err(lacks(&listed.efforts, e));
            }
            let mut route = json!({"base_url": base, "model": model, "billing": "metered", "stream": true,
                "provider_only": [tag], "expected_response_provider": served["provider_name"],
                "credential_file": key, "timeout_seconds": 600, "request": default_request_fields()});
            match tier {
                // The list doesn't contain prices for other tiers, and the standard price would be wrong.
                Some(tier) => route["service_tier"] = json!(tier),
                None => route["price"] = json!(price(served)?),
            }
            if let Some(tokens) = context_size(served) {
                route["context_tokens"] = json!(tokens);
            }
            if !listed.efforts.is_empty() {
                route["efforts"] = json!(listed.efforts);
            }
            if let Some(e) = effort {
                route["reasoning_effort"] = json!(e);
            }
            // Caching has to be requested only for Claude models. Other providers do it automatically or not
            // at all.
            if model.starts_with("anthropic/") {
                route["prompt_cache"] = json!(true);
            }
            SkeinConfig::parse_strict_json(&json!({"route": route}).to_string())?;
            let last = model
                .rsplit('/')
                .next()
                .unwrap_or(model)
                .to_ascii_lowercase();
            let mut usual: String = last
                .chars()
                .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
                .collect();
            usual.truncate(40);
            let made = create(&config, name.unwrap_or(&usual), &route)?;
            if !served["supported_parameters"]
                .as_array()
                .is_some_and(|a| a.iter().any(|p| p == "tools"))
            {
                say("It doesn't support tools, so it can be used only in roles without file access and subagents.\n")?;
            }
            made
        }
    };
    say(&format!(
        "{made}: {}\n",
        one_line(&describe_route(&routes, &made))
    ))?;
    match role {
        Some(role) => allow(&config, role, &made)?,
        None => {
            let may = |r: &String| {
                let text =
                    fs::read_to_string(config.join(format!("roles/{r}.json"))).unwrap_or_default();
                let role: Value = serde_json::from_str(&text).unwrap_or_default();
                role["routes"]
                    .as_array()
                    .is_some_and(|a| a.iter().any(|x| x == &made))
            };
            let roles: Vec<String> = names(&config.join("roles"))
                .into_iter()
                .filter(may)
                .collect();
            say(&match roles.join(", ") {
                all if all.is_empty() => {
                    format!("No role allows it yet. To add it to look: skein add -r look {made}\n")
                }
                all => format!("Roles that can use it: {all}\n"),
            })?;
        }
    }
    Ok(0)
}

/// Create a route. Never replaces an existing one.
fn create(config: &Path, name: &str, route: &Value) -> Result<String, Fail> {
    let file = format!("routes/{name}.json");
    check_name("route", name)?;
    if config.join(&file).exists() {
        let existing = describe_route(&config.join("routes"), name);
        return Err(format!(
            "route_exists: route {name} already exists: {}; choose another name with -n",
            one_line(&existing)
        )
        .into());
    }
    write_new(config, &file, route)?;
    Ok(name.to_string())
}

/// Print the model, billing and limits of a route.
fn describe_route(routes: &Path, name: &str) -> String {
    let r = read_route(routes, name);
    let word = |v: &Value| v.as_str().unwrap_or_default().to_string();
    let who = match (&r["provider_only"][0], r["billing"].as_str()) {
        (Value::String(tag), _) => format!("{tag} at OpenRouter, metered"),
        (_, Some("subscription")) => {
            format!(
                "on your {} subscription",
                if r["claude_code"].is_string() {
                    "Claude"
                } else {
                    "ChatGPT"
                }
            )
        }
        _ => word(&r["base_url"]),
    };
    let effort = r["reasoning_effort"]
        .as_str()
        .map(|e| format!(" · effort {e}"))
        .unwrap_or_default();
    let price = serde_json::from_value::<PriceConfig>(r["price"].clone());
    let price = price
        .map(|p| format!(" · {}", p.amounts()))
        .unwrap_or_default();
    let tier = r["service_tier"]
        .as_str()
        .map(|t| format!(" · tier {t}"))
        .unwrap_or_default();
    format!("{} · {who}{tier}{effort}{price}", word(&r["model"]))
}

/// List all providers of a model. Nothing is written.
fn providers(model: &str, listed: &Listed, json: bool) -> Result<i32, Fail> {
    let tag = |e: &Value| one_line(e["tag"].as_str().unwrap_or("?")).to_string();
    let wide = listed.all.iter().map(|e| tag(e).len()).max().unwrap_or(0);
    if json {
        let one = |e: &Value| {
            let price = price(e).map_or_else(|e| e, |p| p.brief());
            let takes = context_size(e)
                .map(|n| format!(" · takes {}k tokens", n / 1000))
                .unwrap_or_default();
            json!({"name": tag(e), "about": one_line(&(price + &takes))})
        };
        let all: Vec<Value> = listed.all.iter().map(one).collect();
        let page =
            json!({"skein_add": 1, "model": model, "efforts": listed.efforts, "providers": all});
        return say(&format!("{page}\n")).map(|()| 0).map_err(Fail::from);
    }
    // State the most common context size once instead of repeating it for each provider.
    let common_tokens = listed.all.iter().filter_map(context_size).max();
    for e in &listed.all {
        let price = price(e).map_or_else(|e| e, |p| p.brief());
        let less = context_size(e).filter(|n| Some(*n) != common_tokens);
        let less = less
            .map(|n| format!(" · takes {}k tokens", n / 1000))
            .unwrap_or_default();
        say(&format!("{:wide$}  {}{less}\n", tag(e), one_line(&price)))?;
    }
    let usual = common_tokens
        .map(|n| {
            format!(
                " The context size is {}k tokens unless stated otherwise.",
                n / 1000
            )
        })
        .unwrap_or_default();
    say(&format!("Prices are per million tokens.{usual}\n"))?;
    if !listed.efforts.is_empty() {
        say(&format!("efforts: {}\n", listed.efforts.join(", ")))?;
    }
    // The first entry is the cheapest, which is a poor example, because it is often an unfamiliar provider.
    let maker = model.split('/').next().filter(|m| listed.by(m).is_some());
    let (who, such) = maker.map_or((tag(&listed.all[0]), ""), |m| {
        (m.to_string(), ", such as its maker")
    });
    say(&format!(
        "Nothing was added. Specify a provider{such}: skein add {model}@{who}\n"
    ))?;
    Ok(0)
}

/// The model lists of the user's subscriptions, as saved by the last refresh.
pub fn saved_lists() -> SavedModels {
    lists_file().map_or_else(|_| SavedModels::new(), |file| saved_models(&file))
}

fn lists_file() -> Result<PathBuf, String> {
    Ok(state_folder()?.join("models.json"))
}

/// Request the models offered with the user's subscriptions and save the lists. This happens only when the
/// user asks for it. No message is sent to a model, and no route or role is changed.
fn refresh_models(config: &Path) -> Result<i32, Fail> {
    let routes = config.join("routes");
    let mut existing: Vec<RouteConfig> = Vec::new();
    let mut unusable = Vec::new();
    for name in names(&routes) {
        let text = fs::read_to_string(routes.join(format!("{name}.json"))).unwrap_or_default();
        let is_other = |r: &Value| r["billing"] != "subscription";
        if serde_json::from_str(&text).is_ok_and(|r| is_other(&r)) {
            continue;
        }
        // A route receives the sign-in only if it could also be used for a message.
        match SkeinConfig::parse_strict_json(&format!("{{\"route\": {text}}}")) {
            Ok(c) => existing.push(c.route),
            Err(e) => unusable.push(format!("route {name}: {}", one_line(&e))),
        }
    }
    for why in &unusable {
        eprintln!("skein: {why}");
    }
    if existing.is_empty() && !unusable.is_empty() {
        return Ok(1);
    }
    if existing.is_empty() {
        say("No route uses a subscription, so there are no models to request.\n")?;
        return Ok(0);
    }
    let state = state_folder()?;
    private_folder(&state)?;
    let _held = ExclusiveLock::acquire(&state.join("models.lock"))
        .map_err(|e| format!("models.lock: {e}"))?;
    let file = state.join("models.json");
    let before = fs::read_to_string(&file).ok();
    let (mut saved, mut code, mut updated) = (saved_models(&file), 0, Vec::new());
    for service in [Service::Claude, Service::ChatGpt] {
        let Some(route) = existing.iter().find(|r| Service::of(&r.model) == service) else {
            continue;
        };
        match request_models(route) {
            Ok(models) => {
                let checked_on = today();
                saved.insert(service, AccountModels { checked_on, models });
                updated.push(service);
            }
            // The other service may still be available.
            Err(e) => {
                code = 1;
                let kept = saved.get(&service).map_or(String::new(), |old| {
                    format!("; the list from {} is still used", old.checked_on)
                });
                eprintln!("skein: {}: {}{kept}", service.name(), one_line(&e));
            }
        }
    }
    if !updated.is_empty() {
        let text = serde_json::to_string_pretty(&saved).map_err(|e| e.to_string())?;
        save(&file, &text, before.as_deref())?;
    }
    let known = plan_models(&saved);
    for service in updated {
        say(&format!("{}, from your account:\n", service.name()))?;
        let known = known.iter().filter(|m| Service::of(&m.model) == service);
        for m in known.filter(|m| matches!(m.source, Source::Account(_))) {
            let command = match existing.iter().any(|r| r.model == m.model) {
                true => "already added".to_string(),
                false => format!("skein add {}", m.name),
            };
            say(&format!(
                "  {:26} {command:36} {}\n",
                m.model,
                one_line(&m.about)
            ))?;
        }
    }
    Ok(code)
}

fn request_models(route: &RouteConfig) -> Result<Vec<OfferedModel>, String> {
    match (&route.claude_code, &route.credential_file) {
        (Some(program), _) => claude_code::offered_models(program, Duration::from_secs(30)),
        (None, Some(sign_in)) => responses::offered_models(&route.base_url, sign_in),
        (None, None) => Err("the route has no sign-in".into()),
    }
}

/// `skein refresh`: update the prices and context sizes of OpenRouter routes, or with `--models` the lists of
/// subscription models. Nothing else is changed, even if the selected provider or effort is no longer
/// available.
pub fn refresh(g: &Given) -> Result<i32, Fail> {
    let config = home()?.join(".config/skein");
    if g.has("--models") {
        if !g.operands.is_empty() {
            return Err(
                Fail::from("--models applies to all subscriptions, not to a single route")
                    .hint("skein refresh -h"),
            );
        }
        return refresh_models(&config);
    }
    let (routes, (base, _)) = (config.join("routes"), account(&config));
    // Report routes that can't be read instead of skipping them.
    let through = |n: &String| {
        let text = fs::read_to_string(routes.join(format!("{n}.json"))).unwrap_or_default();
        load(&text).map_or(text.contains("openrouter.ai"), |r| {
            r.billing == Billing::Metered && (r.is_openrouter() || r.base_url == base)
        })
    };
    let all = match g.operands.first() {
        Some(one) => {
            check_name("route", one)?;
            let file = routes.join(format!("{one}.json"));
            if !file.is_file() {
                return Err(Fail::from(format!("route {one:?} not found")).hint("skein config"));
            }
            load(&fs::read_to_string(&file).unwrap_or_default())
                .map_err(|e| format!("{}: {e}", short(&file)))?;
            if !through(one) {
                return Err(
                    format!("{one} doesn't use OpenRouter, so there is nothing to update").into(),
                );
            }
            vec![one.clone()]
        }
        None => names(&routes).into_iter().filter(through).collect(),
    };
    if all.is_empty() {
        say("No route uses OpenRouter, so there is nothing to update.\n")?;
    }
    let mut code = 0;
    for name in all {
        let line = refresh_price(&routes, &name).unwrap_or_else(|e| {
            code = 1;
            format!("{}; nothing was changed", e.error)
        });
        say(&format!("{name}: {}\n", one_line(&line)))?;
    }
    Ok(code)
}

fn refresh_price(routes: &Path, name: &str) -> Result<String, Fail> {
    let file = routes.join(format!("{name}.json"));
    let text = fs::read_to_string(&file).map_err(|e| e.to_string())?;
    let old = load(&text)?;
    let [tag] = &old.provider_only[..] else {
        return Err("it allows several providers, each with its own price".into());
    };
    if let Some(tier) = old.service_tier.as_ref().filter(|t| *t != "default") {
        return Err(format!("the model list doesn't contain a price for tier {tier}").into());
    }
    let listed = Listed::find(old.base_url.trim_end_matches('/'), &old.model)?;
    let served = listed
        .by(tag)
        .ok_or_else(|| format!("{tag} no longer offers {}", old.model))?;
    if let Some(e) = old
        .reasoning_effort
        .as_ref()
        .filter(|e| !listed.efforts.contains(e))
    {
        return Err(format!("{} no longer supports effort {e}", old.model).into());
    }
    let (mut new, tokens) = (price(served)?, context_size(served));
    let is_legacy = old.price.as_ref().is_some_and(PriceConfig::is_legacy);
    new.also = old
        .price
        .as_ref()
        .filter(|_| !is_legacy)
        .and_then(|p| p.also.clone());
    let mut said = Vec::new();
    match &old.price {
        Some(p) if p.costs_the_same(&new) => {}
        Some(p) => said.push(format!("{} instead of {}", new.amounts(), p.amounts())),
        None => said.push(new.amounts()),
    }
    let mut after = with_value(&text, "price", &json!(new));
    if let Some(n) = tokens.filter(|n| old.context_tokens != Some(*n)) {
        let before = old
            .context_tokens
            .map_or(String::new(), |b| format!(" instead of {b}"));
        said.push(format!("takes {n} tokens{before}"));
        after = after.and_then(|t| with_value(&t, "context_tokens", &json!(n)));
    }
    let checked = old
        .price
        .as_ref()
        .is_some_and(|p| day(&p.checked_on).is_some() && p.checked_on == new.checked_on);
    if !(said.is_empty() && checked) || is_legacy {
        let now: Value =
            serde_json::from_str(after.as_deref().unwrap_or(&text)).map_err(|e| e.to_string())?;
        SkeinConfig::parse_strict_json(&json!({"route": now}).to_string())?;
        change(&file, &text, after, "write the price")?;
    }
    Ok(if said.is_empty() {
        "price unchanged".to_string()
    } else {
        said.join(" · ")
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn price_conversion_is_exact_to_a_millionth() {
        for (one, million) in [
            ("0.0000015", "1.50"),
            ("0.000000013", "0.013"),
            ("0.0000000375", "0.0375"),
            ("0.00001", "10.00"),
            ("0", "0.00"),
            ("1", "1000000.00"),
            ("0.0000000416666666666667", "0.041667"),
            ("0.0000001499999999999999999", "0.15"),
        ] {
            assert_eq!(per_million(&json!(one)).as_deref(), Some(million), "{one}");
        }
        for bad in [
            json!("-1"),
            json!("1e-7"),
            json!(""),
            json!("."),
            json!(0.1),
            json!("99999999999999"),
            Value::Null,
        ] {
            assert_eq!(per_million(&bad), None, "{bad}");
        }
        for (listed, stored) in [
            ("0.005", Some("0.005")),
            ("0.0166666666666667", Some("0.016666666667")),
            ("2", Some("2")),
            ("0", None),
            ("0.0000000000000001", None),
            ("-1", None),
        ] {
            assert_eq!(per_request(listed).as_deref(), stored, "{listed}");
        }
    }

    #[test]
    fn replacing_a_value_preserves_other_formatting() {
        let existing =
            "{ \"model\":\"m\",\n\t\"price\" : {\"a\": \"price\"} , \"routes\":[\"x\"]\n}\n\n";
        let new = with_value(existing, "price", &json!("p")).unwrap();
        assert_eq!(new, existing.replace("{\"a\": \"price\"}", "\"p\""));
        assert!(with_value(existing, "context_tokens", &json!(5))
            .unwrap()
            .starts_with("{\n  \"context_tokens\": 5, \"model\""));
        assert_eq!(
            (
                with_value("{}", "a", &json!(1)),
                with_value("[", "a", &json!(1))
            ),
            (None, None)
        );
    }
}
