//! OpenRouter route configuration, discovery, pricing, validation and error policy.

use super::{unknown_cost, Api};
use crate::config::EFFORTS;
use crate::config::{Billing, RouteConfig};
use crate::money::BillingOutcome;
use crate::price::{per_request, picos, ConditionalPrice, PriceConfig};
use crate::provider::claude_code;
use crate::provider::http::get_public_json;
use serde_json::{json, Value};
use std::fs;
use std::path::Path;

/// The default OpenRouter API address.
pub const OPENROUTER: &str = "https://openrouter.ai/api/v1";

/// OpenRouter's message refers to its account settings, but the restriction comes from the route.
pub fn explain_restriction(route: &RouteConfig, said: &str) -> &'static str {
    let deny = || {
        route
            .request
            .get("provider")
            .is_some_and(|p| p["data_collection"] == "deny")
    };
    match route.is_openrouter() && said.contains("data policy") && deny() {
        true => {
            " (this route excludes providers that collect data; see data_collection in its file)"
        }
        false => "",
    }
}

/// The error for a rejected key, with the command that replaces the default key.
pub(super) fn key_refused(file: &str, said: &str) -> String {
    match file.ends_with("/.config/skein/openrouter.key") {
        true => {
            format!("the key was rejected ({said}); save a new one with: skein login openrouter")
        }
        false => format!("the key in {file} was rejected ({said})"),
    }
}

/// The cost of a rejected request. OpenRouter does not charge when no response was started (see
/// "Zero Completion Insurance" in its documentation). HTTP 408, 429, and 5xx errors other than 503
/// may have started a response or incurred a charge (OpenRouter documents exceptional billed 429
/// and partial-output failover paths), so without proof of no charge Skein classifies them as
/// unknown and does not retry them automatically.
pub fn refused_cost(route: &RouteConfig, status: u16) -> BillingOutcome {
    let no_response_started =
        status == 503 || ((400..500).contains(&status) && !matches!(status, 408 | 429));
    match route.is_openrouter() && no_response_started {
        true => BillingOutcome::VerifiedZero {
            reason: format!("openrouter_charges_no_refusal: HTTP {status}"),
        },
        false => unknown_cost(Api::of(route), &format!("http_error_{status}")),
    }
}

/// Identifies Skein's requests in the user's OpenRouter statistics. OpenRouter requires a URL for
/// this, and the one used here does not resolve. `hidden` requests that no public page is created.
/// OpenRouter creates one anyway once several accounts use the same name; it then shows Skein's
/// total usage, but not that of individual users.
pub fn attribution(route: &RouteConfig) -> &'static [(&'static str, &'static str)] {
    match route.is_openrouter() {
        true => &[
            ("HTTP-Referer", "http://localhost/skein"),
            ("X-OpenRouter-Title", "Skein"),
            ("X-OpenRouter-App-Visibility", "hidden"),
        ],
        false => &[],
    }
}

/// Convert a price per token to a price per million tokens, rounded to six decimal places. Used
/// only for display.
fn per_million(price: &Value) -> Option<String> {
    let millionths = picos(price.as_str()?)?;
    let part = format!("{:06}", millionths % 1_000_000);
    Some(format!(
        "{}.{:0<2}",
        millionths / 1_000_000,
        part.trim_end_matches('0')
    ))
}

/// A model at OpenRouter, with its providers.
pub struct Listed {
    /// Every provider of the model, as reported.
    pub all: Vec<Value>,
    /// The effort levels that the model supports.
    pub efforts: Vec<String>,
}

impl Listed {
    /// Look up a model, its providers and the effort levels that it supports.
    pub fn find(base: &str, model: &str) -> Result<Self, String> {
        let valid_character = |byte: u8| byte.is_ascii_alphanumeric() || b"-._:/".contains(&byte);
        let valid_name = model.bytes().all(valid_character)
            && model.split('/').count() == 2
            && !model.split('/').any(|part| part.starts_with('.'));
        if !valid_name {
            return Err(format!(
                "{model:?} is not a valid OpenRouter model name, such as google/gemini-helium"
            ));
        }
        let fetch = |suffix: &str| -> Result<Value, String> {
            let url = format!("{base}/{suffix}");
            let value = get_public_json(&url)?
                .ok_or_else(|| format!("OpenRouter doesn't offer a model {model:?}"))?;
            Ok(value)
        };
        let details = fetch(&format!("model/{model}"))?;
        let endpoints = fetch(&format!("models/{model}/endpoints"))?;
        let providers = endpoints["data"]["endpoints"].as_array();
        let providers = match providers {
            Some(providers) if !providers.is_empty() => providers,
            _ => return Err(format!("{model} currently has no provider at OpenRouter")),
        };
        let supported = details["data"]["reasoning"]["supported_efforts"].as_array();
        let mut efforts = Vec::new();
        for effort in EFFORTS {
            if supported.is_some_and(|levels| levels.iter().any(|level| level == effort)) {
                efforts.push(effort.to_string());
            }
        }
        Ok(Self {
            all: providers.clone(),
            efforts,
        })
    }

    /// The provider entry with this tag.
    pub fn by(&self, tag: &str) -> Option<&Value> {
        self.all.iter().find(|entry| entry["tag"] == tag)
    }
}

/// The models at OpenRouter whose names contain all of these words, newest first. The entire public
/// list is requested, so the search terms are not sent.
pub fn find_models(base: &str, words: &str) -> Result<Vec<(String, String)>, String> {
    let response =
        get_public_json(&format!("{base}/models"))?.ok_or("OpenRouter returned no model list")?;
    let models = response["data"]
        .as_array()
        .ok_or("can't read OpenRouter's model list")?;
    let search_words: Vec<String> = words
        .to_lowercase()
        .split_whitespace()
        .map(str::to_string)
        .collect();
    let mut found: Vec<&Value> = Vec::new();
    for model in models {
        let description = format!(
            "{} {}",
            model["id"].as_str().unwrap_or(""),
            model["name"].as_str().unwrap_or("")
        )
        .to_lowercase();
        if search_words.iter().all(|word| description.contains(word)) {
            found.push(model);
        }
    }
    found.sort_by_key(|model| std::cmp::Reverse(model["created"].as_u64()));
    let mut summaries = Vec::new();
    for model in found {
        let Some(id) = model["id"].as_str() else {
            continue;
        };
        let price_text = price(model, "").map(|price| price.brief()).ok();
        let context = model["context_length"]
            .as_u64()
            .map(|tokens| format!("takes {}k tokens", tokens / 1000));
        let mut parts = Vec::new();
        if let Some(price_text) = price_text {
            parts.push(price_text);
        }
        if let Some(context) = context {
            parts.push(context);
        }
        summaries.push((id.to_string(), parts.join(" · ")));
    }
    Ok(summaries)
}

/// The prices of one provider, including conditional prices, converted to dollars per million
/// tokens.
pub fn price(served: &Value, checked_on: &str) -> Result<PriceConfig, String> {
    let pricing = &served["pricing"];
    let missing = || format!("can't read its price: {pricing}");
    let input = per_million(&pricing["prompt"]).ok_or_else(missing)?;
    let output = per_million(&pricing["completion"]).ok_or_else(missing)?;
    let mut result = PriceConfig {
        input_usd: input,
        cached_input_usd: per_million(&pricing["input_cache_read"]),
        cache_write_usd: per_million(&pricing["input_cache_write"]),
        output_usd: output,
        request_usd: pricing["request"].as_str().and_then(per_request),
        checked_on: checked_on.to_string(),
        ..PriceConfig::default()
    };
    // The list contains an entry for every hour of the week. Keep only prices that differ, and each
    // price once.
    let overrides = match pricing["overrides"].as_array() {
        Some(overrides) => overrides,
        None => return Ok(result),
    };
    let names = [
        "prompt",
        "input_cache_write",
        "input_cache_read",
        "completion",
    ];
    for other in overrides {
        let mut any_override = false;
        let mut all_usual = true;
        for name in names {
            if per_million(&other[name]).is_some() {
                any_override = true;
            }
            let base_value = per_million(&pricing[name]);
            if let Some(other_value) = per_million(&other[name]) {
                if Some(other_value) != base_value {
                    all_usual = false;
                }
            }
        }
        if any_override && all_usual {
            continue;
        }
        let hour = |value: &Value| {
            value
                .as_u64()
                .map(|time| format!("{:02}:{:02}", time / 100, time % 100))
        };
        let start = hour(&other["utc_start"]);
        let end = hour(&other["utc_end"]);
        let hours = match (start, end) {
            (Some(from), Some(to)) => Some([from, to]),
            _ => None,
        };
        let mut days = Vec::new();
        if let Some(entries) = other["utc_days"].as_array() {
            for entry in entries {
                if let Some(day) = entry.as_str() {
                    days.push(day.to_string());
                }
            }
        }
        let conditional = ConditionalPrice {
            above_tokens: other["min_prompt_tokens"].as_u64(),
            days,
            hours: Vec::new(),
            input_usd: per_million(&other["prompt"]),
            cached_input_usd: per_million(&other["input_cache_read"]),
            cache_write_usd: per_million(&other["input_cache_write"]),
            output_usd: per_million(&other["completion"]),
        };
        let matching = if hours.is_some() {
            let mut found = None;
            for existing in &mut result.conditional {
                if existing.hours.is_empty() {
                    continue;
                }
                let without_hours = ConditionalPrice {
                    hours: Vec::new(),
                    ..existing.clone()
                };
                if without_hours == conditional {
                    found = Some(existing);
                    break;
                }
            }
            found
        } else {
            None
        };
        match matching {
            Some(existing) => existing.hours.extend(hours),
            None => {
                let hours = hours.into_iter().collect();
                result.conditional.push(ConditionalPrice {
                    hours,
                    ..conditional
                });
            }
        }
    }
    Ok(result)
}

/// The smallest context limit that the provider reports.
pub fn context_size(served: &Value) -> Option<u64> {
    let total = served["context_length"].as_u64();
    let prompt_limit = served["max_prompt_tokens"].as_u64();
    let mut best = None;
    for value in [total, prompt_limit].into_iter().flatten() {
        if value > 0 && best.is_none_or(|current| value < current) {
            best = Some(value);
        }
    }
    best
}

/// Additional request fields for new OpenRouter routes.
pub fn default_request_fields() -> Value {
    json!({"provider": {"data_collection": "deny"}})
}

/// The OpenRouter address and credential file, taken from an existing route if there is one.
pub fn account(config: &Path) -> (String, Value) {
    let routes = config.join("routes");
    let key = json!(config.join("openrouter.key"));
    let entries = match fs::read_dir(&routes) {
        Ok(entries) => entries,
        Err(_) => return (OPENROUTER.to_string(), key),
    };
    let mut route_files = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if !path
            .extension()
            .is_some_and(|extension| extension == "json")
        {
            continue;
        }
        let Some(name) = path.file_stem().and_then(|name| name.to_str()) else {
            continue;
        };
        route_files.push(name.to_string());
    }
    route_files.sort();
    for name in route_files {
        let text = fs::read_to_string(routes.join(format!("{name}.json"))).unwrap_or_default();
        let route: Value = serde_json::from_str(&text).unwrap_or_default();
        if route["billing"] != "metered" {
            continue;
        }
        if route["credential_file"] != key && route["base_url"] != OPENROUTER {
            continue;
        }
        let base = route["base_url"].as_str().unwrap_or(OPENROUTER).to_string();
        return (base, route["credential_file"].clone());
    }
    (OPENROUTER.to_string(), key)
}

/// The choices for a new metered OpenRouter route.
/// The choices that the user made for a new metered OpenRouter route.
pub struct MeteredRouteOptions<'a> {
    /// The reasoning effort to store, if the user chose one.
    pub effort: Option<&'a str>,
    /// The service tier to store, if the user chose one.
    pub tier: Option<&'a str>,
    pub checked_on: &'a str,
}

/// Build a complete metered OpenRouter route JSON document for `model` pinned to `tag`.
pub fn build_metered_route(
    base: &str,
    key: &Value,
    model: &str,
    tag: &str,
    served: &Value,
    listed: &Listed,
    options: MeteredRouteOptions<'_>,
) -> Result<Value, String> {
    let MeteredRouteOptions {
        effort,
        tier,
        checked_on,
    } = options;
    let mut route = json!({"base_url": base, "model": model, "billing": "metered", "stream": true,
        "provider_only": [tag], "expected_response_provider": served["provider_name"],
        "credential_file": key, "timeout_seconds": 600, "request": default_request_fields()});
    match tier {
        // The list does not contain prices for other tiers, and the standard price would be wrong.
        Some(tier) => route["service_tier"] = json!(tier),
        None => route["price"] = json!(price(served, checked_on)?),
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
    // Caching has to be requested only for Claude models. Other providers do it automatically or
    // not at all.
    if model.starts_with("anthropic/") {
        route["prompt_cache"] = json!(true);
    }
    Ok(route)
}

/// The default route created when the user has an OpenRouter key.
pub fn default_route(credential_file: &Path) -> Value {
    json!({"base_url": OPENROUTER, "model": "anthropic/claude-sonnet-5.6",
        "billing": "metered", "stream": true, "provider_only": ["anthropic"],
        "expected_response_provider": "Anthropic", "credential_file": credential_file,
        "efforts": claude_code::EFFORTS, "context_tokens": 1_000_000, "prompt_cache": true,
        "timeout_seconds": 600, "price": {"input_usd": "2.00", "cached_input_usd": "0.10",
        "cache_write_usd": "2.50", "output_usd": "10.00", "checked_on": "2026-12-25"},
        "request": {"provider": {"data_collection": "deny"}}})
}

/// Validate the OpenRouter service tier setting.
pub fn validate_service_tier(route: &RouteConfig) -> Result<(), String> {
    let Some(tier) = &route.service_tier else {
        return Ok(());
    };
    if route.provider_only.is_empty() || route.billing != Billing::Metered {
        return Err(
            "service_tier requires a metered OpenRouter route with route.provider_only".into(),
        );
    }
    if !["default", "flex", "priority"].contains(&tier.as_str()) {
        return Err(format!(
            "route.service_tier must be default, flex or priority, not {tier:?}"
        ));
    }
    Ok(())
}

/// Validate the OpenRouter prompt cache setting.
pub fn validate_prompt_cache(route: &RouteConfig) -> Result<(), String> {
    if route.prompt_cache && route.provider_only.is_empty() {
        return Err("prompt_cache requires an OpenRouter route with route.provider_only".into());
    }
    Ok(())
}

/// Require a pinned provider for OpenRouter routes.
pub fn validate_pinned_provider(route: &RouteConfig) -> Result<(), String> {
    if is_openrouter_url(&route.base_url)
        && (route.provider_only.is_empty() || route.expected_response_provider.is_none())
    {
        return Err("an OpenRouter route needs route.provider_only and \
                    route.expected_response_provider, or it could be served by anyone"
            .to_string());
    }
    Ok(())
}

/// Whether the address belongs to OpenRouter.
pub fn is_openrouter_url(url: &str) -> bool {
    let host = crate::config::host(url);
    host == "openrouter.ai" || host.ends_with(".openrouter.ai")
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
}
