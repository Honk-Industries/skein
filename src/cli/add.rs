//! `skein add` and `skein refresh`. A route is a pinned configuration for one model, stored in its
//! own file.
//!
//! Model information comes from OpenRouter's public list. The API key is not sent, no model is
//! contacted, and a role can use a new route only if the user allows it.

use super::args::Arguments;
use super::error::Fail;
use super::files::{change, names, private_folder, save, with_value, write_new};
use super::output::{single_line, write_stdout};
use super::paths::{home, state_folder};
use super::routes::{plan_route, read_route};
use super::threads::today_date;
use serde_json::{json, Value};
use skein::config::{day, Billing, PriceConfig, RouteConfig, SkeinConfig, EFFORTS};
use skein::durability::ExclusiveLock;
use skein::provider::claude_code;
use skein::provider::models::{
    plan_models, saved_models, AccountModels, OfferedModel, SavedModels, Source,
    SubscriptionService,
};
use skein::provider::openrouter::{self, context_size, default_request_fields, price, Listed};
use skein::provider::responses;
use skein::role::{self, check_name, plain, short};
use skein_shared::text::{display_width, pad_right};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

fn load(text: &str) -> Result<RouteConfig, String> {
    serde_json::from_str(text).map_err(|e| plain(&e))
}

/// An existing route that is equivalent to the one to be created: same model, provider, address,
/// tier, request fields and, if specified, effort.
fn equivalent_route(
    routes: &Path,
    base: &str,
    model: &str,
    tag: Option<&str>,
    tier: Option<&str>,
    effort: Option<&str>,
) -> Option<String> {
    for name in names(routes) {
        let route = read_route(routes, &name);
        let only = match tag {
            Some(tag) => json!([tag]),
            None => Value::Null,
        };
        let same_kind = route["model"] == model && route["provider_only"] == only;
        let same_kind = same_kind
            && match tag {
                None => route["billing"] == "subscription",
                Some(_) => {
                    route["base_url"] == base
                        && route["service_tier"].as_str() == tier
                        && route["request"] == default_request_fields()
                }
            };
        let same_effort = effort.is_none_or(|wanted| route["reasoning_effort"] == wanted);
        if same_kind && same_effort {
            return Some(name);
        }
    }
    None
}

/// Allow a role to use a route. The route is added at the end, so the default does not change. A
/// role that inherits its routes gets its own list.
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
    write_stdout(&format!(
        "{role} can now use it: skein ask -r {role} -m {route}\n"
    ))
    .map_err(Fail::from)
}

pub fn add(g: &Arguments) -> Result<i32, Fail> {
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
    if g.has_flag("-l") {
        let found = openrouter::find_models(&openrouter::account(&config).0, wanted)?;
        let mut models = Vec::new();
        for (name, about) in found {
            models.push(json!({
                "name": single_line(&name),
                "about": single_line(&about),
            }));
        }
        let found = models;
        if g.has_flag("-j") {
            return write_stdout(&format!("{}\n", json!({"skein_add": 1, "models": found})))
                .map(|()| 0)
                .map_err(Fail::from);
        }
        let text = |model: &Value, key: &str| model[key].as_str().unwrap_or("").to_string();
        let mut wide = 0;
        for model in &found {
            wide = wide.max(display_width(&text(model, "name")));
        }
        for model in &found {
            write_stdout(&format!(
                "{}  {}\n",
                pad_right(&text(model, "name"), wide),
                text(model, "about")
            ))?;
        }
        if found.is_empty() {
            write_stdout(&format!("No model at OpenRouter matches {wanted:?}.\n"))?;
        } else {
            write_stdout("Prices are per million tokens. To list the providers of a model: skein add MODEL\n")?;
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
    let mut created = false;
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
                created = true;
                create(&config, name.unwrap_or(&found.name), &route)?
            }
        }
    } else {
        let (base, key) = openrouter::account(&config);
        if let Some(existing) = tag
            .and_then(|t| equivalent_route(&routes, &base, model, Some(t), tier, effort))
            .filter(|_| name.is_none())
        {
            existing
        } else {
            let listed = Listed::find(&base, model)?;
            let Some(tag) = tag else {
                return providers(model, &listed, g.has_flag("-j"));
            };
            let served = listed.by(tag).ok_or_else(|| {
                Fail::from(format!("{tag:?} is not a provider of {model}"))
                    .hint(format!("skein add {model}"))
            })?;
            if let Some(e) = effort.filter(|e| !listed.efforts.iter().any(|k| k == e)) {
                return Err(lacks(&listed.efforts, e));
            }
            let checked_on = today_date();
            let route = openrouter::build_metered_route(
                &base,
                &key,
                model,
                tag,
                served,
                &listed,
                openrouter::MeteredRouteOptions {
                    effort,
                    tier,
                    checked_on: &checked_on,
                },
            )?;
            SkeinConfig::parse_strict_json(&json!({"route": route}).to_string())?;
            let last = model
                .rsplit('/')
                .next()
                .unwrap_or(model)
                .to_ascii_lowercase();
            let mut suggested_name: String = last
                .chars()
                .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
                .collect();
            suggested_name.truncate(40);
            created = true;
            let made = create(&config, name.unwrap_or(&suggested_name), &route)?;
            if !served["supported_parameters"]
                .as_array()
                .is_some_and(|a| a.iter().any(|p| p == "tools"))
            {
                write_stdout("It doesn't support tools, so it can be used only in roles without file access and subagents.\n")?;
            }
            made
        }
    };
    write_stdout(&format!(
        "{made}: {}\n",
        single_line(&describe_route(&routes, &made))
    ))?;
    if created {
        if name.is_none() {
            write_stdout(&format!(
                "created route {made:?} -- use -n to choose a shorter name\n"
            ))?;
        } else {
            write_stdout(&format!("created route {made:?}\n"))?;
        }
    }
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
            write_stdout(&match roles.join(", ") {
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
            single_line(&existing)
        )
        .into());
    }
    write_new(config, &file, route)?;
    Ok(name.to_string())
}

/// Describe a route on one line: its model, billing, tier, effort and price.
fn describe_route(routes: &Path, name: &str) -> String {
    let route = read_route(routes, name);
    let word = |value: &Value| value.as_str().unwrap_or_default().to_string();
    let who = match (&route["provider_only"][0], route["billing"].as_str()) {
        (Value::String(tag), _) => format!("{tag} at OpenRouter, metered"),
        (_, Some("subscription")) => {
            format!(
                "on your {} subscription",
                if route["claude_code"].is_string() {
                    "Claude"
                } else {
                    "ChatGPT"
                }
            )
        }
        _ => word(&route["base_url"]),
    };
    let effort = route["reasoning_effort"]
        .as_str()
        .map(|e| format!(" · effort {e}"))
        .unwrap_or_default();
    let price = serde_json::from_value::<PriceConfig>(route["price"].clone());
    let price = price
        .map(|p| format!(" · {}", p.amounts()))
        .unwrap_or_default();
    let tier = route["service_tier"]
        .as_str()
        .map(|t| format!(" · tier {t}"))
        .unwrap_or_default();
    format!("{} · {who}{tier}{effort}{price}", word(&route["model"]))
}

/// List all providers of a model. No route or role file is written.
fn providers(model: &str, listed: &Listed, json: bool) -> Result<i32, Fail> {
    let tag = |e: &Value| single_line(e["tag"].as_str().unwrap_or("?")).to_string();
    let wide = listed
        .all
        .iter()
        .map(|e| display_width(&tag(e)))
        .max()
        .unwrap_or(0);
    if json {
        let one = |e: &Value| {
            let price = price(e, &today_date()).map_or_else(|e| e, |p| p.brief());
            let takes = context_size(e)
                .map(|n| format!(" · takes {}k tokens", n / 1000))
                .unwrap_or_default();
            json!({"name": tag(e), "about": single_line(&(price + &takes))})
        };
        let all: Vec<Value> = listed.all.iter().map(one).collect();
        let page =
            json!({"skein_add": 1, "model": model, "efforts": listed.efforts, "providers": all});
        return write_stdout(&format!("{page}\n"))
            .map(|()| 0)
            .map_err(Fail::from);
    }
    // State the largest context size once instead of repeating it for each provider.
    let mut common_tokens = None;
    for entry in &listed.all {
        if let Some(tokens) = context_size(entry) {
            if common_tokens.is_none_or(|current| tokens > current) {
                common_tokens = Some(tokens);
            }
        }
    }
    for entry in &listed.all {
        let price_text = match price(entry, &today_date()) {
            Ok(price) => price.brief(),
            Err(error) => error,
        };
        let less = match context_size(entry).filter(|tokens| Some(*tokens) != common_tokens) {
            Some(tokens) => format!(" · takes {}k tokens", tokens / 1000),
            None => String::new(),
        };
        write_stdout(&format!(
            "{}  {}{less}\n",
            pad_right(&tag(entry), wide),
            single_line(&price_text)
        ))?;
    }
    let note = common_tokens
        .map(|count| {
            format!(
                " The context size is {}k tokens unless stated otherwise.",
                count / 1000
            )
        })
        .unwrap_or_default();
    write_stdout(&format!("Prices are per million tokens.{note}\n"))?;
    if !listed.efforts.is_empty() {
        write_stdout(&format!("efforts: {}\n", listed.efforts.join(", ")))?;
    }
    // The first entry is the cheapest, which is a poor example, because it is often an unfamiliar
    // provider.
    let maker = model.split('/').next().filter(|m| listed.by(m).is_some());
    let (who, such) = maker.map_or((tag(&listed.all[0]), ""), |m| {
        (m.to_string(), ", such as its maker")
    });
    write_stdout(&format!(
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

/// Request the models offered with the user's subscriptions and save the lists. This happens only
/// when the user asks for it. No message is sent to a model, and no route or role is changed.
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
        // Only a route that would also accept a message can request models, so validate it strictly
        // and report a route that fails instead of skipping it.
        match SkeinConfig::parse_strict_json(&format!("{{\"route\": {text}}}")) {
            Ok(c) => existing.push(c.route),
            Err(e) => unusable.push(format!("route {name}: {}", single_line(&e))),
        }
    }
    for why in &unusable {
        eprintln!("skein: {why}");
    }
    if existing.is_empty() && !unusable.is_empty() {
        return Ok(1);
    }
    if existing.is_empty() {
        write_stdout("No route uses a subscription, so there are no models to request.\n")?;
        return Ok(0);
    }
    let state = state_folder()?;
    private_folder(&state)?;
    let _held = ExclusiveLock::acquire(&state.join("models.lock"))
        .map_err(|e| format!("models.lock: {e}"))?;
    let file = state.join("models.json");
    let before = fs::read_to_string(&file).ok();
    let (mut saved, mut code, mut updated) = (saved_models(&file), 0, Vec::new());
    for service in [SubscriptionService::Claude, SubscriptionService::ChatGpt] {
        let Some(route) = existing
            .iter()
            .find(|r| SubscriptionService::of(&r.model) == service)
        else {
            continue;
        };
        match request_models(route) {
            Ok(models) => {
                let checked_on = today_date();
                saved.insert(service, AccountModels { checked_on, models });
                updated.push(service);
            }
            // The other service may still be available.
            Err(e) => {
                code = 1;
                let kept = saved.get(&service).map_or(String::new(), |old| {
                    format!("; the list from {} is still used", old.checked_on)
                });
                eprintln!("skein: {}: {}{kept}", service.name(), single_line(&e));
            }
        }
    }
    if !updated.is_empty() {
        let text = serde_json::to_string_pretty(&saved).map_err(|e| e.to_string())?;
        save(&file, &text, before.as_deref())?;
    }
    let known = plan_models(&saved);
    for service in updated {
        write_stdout(&format!("{}, from your account:\n", service.name()))?;
        for model in &known {
            if SubscriptionService::of(&model.model) != service {
                continue;
            }
            if !matches!(model.source, Source::Account(_)) {
                continue;
            }
            let command = if existing.iter().any(|route| route.model == model.model) {
                "already added".to_string()
            } else {
                format!("skein add {}", model.name)
            };
            write_stdout(&format!(
                "  {:26} {command:36} {}\n",
                model.model,
                single_line(&model.about)
            ))?;
        }
    }
    Ok(code)
}

/// Ask the service of one subscription route for the models that it offers.
fn request_models(route: &RouteConfig) -> Result<Vec<OfferedModel>, String> {
    match (&route.claude_code, &route.credential_file) {
        (Some(program), _) => claude_code::offered_models(program, Duration::from_secs(30)),
        (None, Some(sign_in)) => responses::offered_models(&route.base_url, sign_in),
        (None, None) => Err("the route has no sign-in".into()),
    }
}

/// `skein refresh`: update the prices and context sizes of OpenRouter routes, or with `--models`
/// the lists of subscription models. Nothing else is changed, even if the selected provider or
/// effort is no longer available.
pub fn refresh(g: &Arguments) -> Result<i32, Fail> {
    let config = home()?.join(".config/skein");
    if g.has_flag("--models") {
        if !g.operands.is_empty() {
            return Err(
                Fail::from("--models applies to all subscriptions, not to a single route")
                    .hint("skein refresh -h"),
            );
        }
        return refresh_models(&config);
    }
    let (routes, (base, _)) = (config.join("routes"), openrouter::account(&config));
    // Report routes that cannot be read instead of skipping them.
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
        write_stdout("No route uses OpenRouter, so there is nothing to update.\n")?;
    }
    let mut code = 0;
    for name in all {
        let line = refresh_price(&routes, &name).unwrap_or_else(|e| {
            code = 1;
            format!("{}; nothing was changed", e.error)
        });
        write_stdout(&format!("{name}: {}\n", single_line(&line)))?;
    }
    Ok(code)
}

/// Update the price and context size of one route, and describe what changed. A legacy price is
/// always rewritten in the current form.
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
    let (mut new, tokens) = (price(served, &today_date())?, context_size(served));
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
