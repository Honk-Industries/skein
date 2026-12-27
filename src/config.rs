//! Strict JSON configuration loader. Unknown settings are rejected, never ignored.
//!
//! Single canonical config format (JSON):
//! - Rejects duplicate keys at ANY nesting depth BEFORE lossy map conversion.
//! - Rejects unknown keys fail-closed (`#[serde(deny_unknown_fields)]`).
//! - The key comes only from the private file named in the config, never from the environment.

use crate::claude_code;
use crate::money::PicoUsd;
use serde::de::{self, Deserializer, MapAccess, SeqAccess, Visitor};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::collections::HashSet;
use std::fmt;
use std::fs;
use std::path::Path;

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SkeinConfig {
    pub route: RouteConfig,
    #[serde(default)]
    pub system_prompt: Option<String>,
    #[serde(default)]
    pub authority: AuthorityConfig,
    /// What shell commands can access. Without a view, there is no `exec` tool.
    #[serde(default)]
    pub view: Option<ViewConfig>,
    #[serde(default)]
    pub limits: Option<RunLimitsConfig>,
    /// When to stop spending on a remote metered route (default: warn at $1, stop at $5).
    #[serde(default)]
    pub stop: Option<StopConfig>,
    /// The routes the model can use for helpers. If empty, the `delegate` tool isn't offered.
    #[serde(skip)]
    pub helpers: Vec<Offer>,
    /// Whether this thread is a helper.
    #[serde(skip)]
    pub helper: bool,
    /// Whether helpers can read public web pages.
    #[serde(skip)]
    pub web: bool,
    /// The search service that helpers can use or, for a helper, that this thread uses.
    #[serde(skip)]
    pub search: Option<crate::search::Service>,
    /// Set for web helpers, which have no access to the user's files: the limits for commands that examine
    /// downloaded pages.
    #[serde(skip)]
    pub pages: Option<ViewConfig>,
    /// The origin of the role, unless it is one of the user's own.
    #[serde(skip)]
    pub origin: Option<crate::role::Origin>,
}

/// A route for helpers, with the description given to the lead.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Offer {
    pub route: String,
    pub words: String,
}

/// Spending thresholds per thread, based on an estimate. This is not a cap; only a limit on the provider's
/// API key is.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StopConfig {
    #[serde(default = "default_warn_usd")]
    pub warn_usd: String,
    #[serde(default = "default_stop_usd")]
    pub stop_usd: String,
}

fn default_warn_usd() -> String {
    "1.00".to_string()
}

fn default_stop_usd() -> String {
    "5.00".to_string()
}

impl Default for StopConfig {
    fn default() -> Self {
        Self { warn_usd: default_warn_usd(), stop_usd: default_stop_usd() }
    }
}

impl StopConfig {
    /// The warning threshold and the stop threshold.
    pub fn amounts(&self) -> Result<(PicoUsd, PicoUsd), String> {
        let warn = PicoUsd::parse_decimal_str(&self.warn_usd, false)?;
        let stop = PicoUsd::parse_decimal_str(&self.stop_usd, false)?;
        if stop.is_zero() || warn > stop {
            return Err("stop.stop_usd must be positive and at least as high as stop.warn_usd".to_string());
        }
        Ok((warn, stop))
    }
}

fn default_max_output_bytes() -> usize {
    16_384
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ViewConfig {
    /// Absolute paths of the directories commands can read. Commands start in the first one.
    pub read: Vec<String>,
    /// The subset of these directories, or directories inside them, in which commands can change files.
    #[serde(default)]
    pub write: Vec<String>,
    /// Timeout for one command, in seconds (default 60; 1..=600).
    #[serde(default = "default_command_timeout_s")]
    pub timeout_seconds: u64,
    /// Maximum output kept from one command, in bytes (default 16_384; 256..=262_144).
    #[serde(default = "default_max_output_bytes")]
    pub max_output_bytes: usize,
    /// `read` contains canonical paths. If one of them has been redirected since, nothing is run.
    #[serde(skip)]
    pub resolved: bool,
    /// The credential files of all routes, which commands must not read.
    #[serde(skip)]
    pub keys: Vec<String>,
    /// The lead already prevents other threads from changing files here.
    #[serde(skip)]
    pub held: bool,
    /// The view contains only downloaded web pages.
    #[serde(skip)]
    pub pages: bool,
}

fn default_command_timeout_s() -> u64 {
    60
}

impl Default for ViewConfig {
    fn default() -> Self {
        Self {
            read: Vec::new(),
            write: Vec::new(),
            timeout_seconds: default_command_timeout_s(),
            max_output_bytes: default_max_output_bytes(),
            resolved: false,
            keys: Vec::new(),
            held: false,
            pages: false,
        }
    }
}

impl ViewConfig {
    fn validate(&self) -> Result<(), String> {
        if self.read.is_empty() || self.read.iter().any(|f| !Path::new(f).is_absolute()) {
            return Err("view.read must contain at least one absolute path".to_string());
        }
        if let Some(f) = self.write.iter().find(|f| !self.read.iter().any(|r| Path::new(f).starts_with(r))) {
            return Err(format!("view.write contains {f:?}, which is not inside a directory listed in view.read"));
        }
        if !(1..=600).contains(&self.timeout_seconds) {
            return Err(format!("view.timeout_seconds out of bounds (1..=600): {}", self.timeout_seconds));
        }
        if !(256..=262_144).contains(&self.max_output_bytes) {
            return Err(format!("view.max_output_bytes out of bounds (256..=262144): {}", self.max_output_bytes));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RunLimitsConfig {
    /// Max HTTP inference requests in one run (default 20; 1..=200).
    #[serde(default = "default_max_requests")]
    pub max_requests: u32,
    /// Max commands in one run (default 40; 1..=500).
    #[serde(default = "default_max_tool_calls")]
    pub max_tool_calls: u32,
    /// Max total wall-clock seconds for the run (default 600; 1..=28800). Helpers work within it.
    #[serde(default = "default_max_wall_seconds")]
    pub max_wall_seconds: u64,
    /// Max requests of all helpers together in one run (default 100; 0..=500).
    #[serde(default = "default_max_helper_requests")]
    pub max_helper_requests: u32,
    /// Max searches of all helpers together in one run (default 40; 0..=500).
    #[serde(default = "default_max_searches")]
    pub max_searches: u32,
}

impl Default for RunLimitsConfig {
    fn default() -> Self {
        Self {
            max_requests: default_max_requests(),
            max_tool_calls: default_max_tool_calls(),
            max_wall_seconds: default_max_wall_seconds(),
            max_helper_requests: default_max_helper_requests(),
            max_searches: default_max_searches(),
        }
    }
}

fn default_max_requests() -> u32 {
    20
}

fn default_max_tool_calls() -> u32 {
    40
}

fn default_max_wall_seconds() -> u64 {
    600
}

fn default_max_helper_requests() -> u32 {
    100
}

fn default_max_searches() -> u32 {
    40
}

/// The only address to which a ChatGPT subscription token may be sent.
const PLAN_BASE_URL: &str = "https://api.openai.com/v1";

/// How a route is billed. Always configured explicitly, never inferred.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Billing {
    /// Billed by usage.
    Metered,
    /// Covered by a ChatGPT or Claude subscription.
    Subscription,
    /// Free of charge. Allowed only for loopback addresses.
    Local,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RouteConfig {
    /// Base URL, e.g. `http://127.0.0.1:8080/v1` or `https://openrouter.ai/api/v1`.
    pub base_url: String,
    /// Exact pinned model identifier (never inferred).
    pub model: String,
    pub billing: Billing,
    /// The path of Claude Code, for a Claude subscription. It sends the requests using its own sign-in.
    #[serde(default)]
    pub claude_code: Option<String>,
    /// The model name a reply must carry, if the provider reports it differently from `model`.
    #[serde(default)]
    pub expected_response_model: Option<String>,
    /// Optional explicit upstream provider allowlist (`provider.only`).
    #[serde(default)]
    pub provider_only: Vec<String>,
    /// Expected upstream `response.provider` value for post-response escape verification.
    #[serde(default)]
    pub expected_response_provider: Option<String>,
    /// Absolute path of a file that contains only the key and is readable only by its owner.
    #[serde(default)]
    pub credential_file: Option<String>,
    /// The date (`YYYY-MM-DD`) on which the user confirmed that ChatGPT credits or Claude extra usage can't
    /// be charged. Required for subscription routes, because Skein can't verify it.
    #[serde(default)]
    pub credits_blocked_on: Option<String>,
    /// The reasoning effort, for subscriptions and OpenRouter.
    #[serde(default)]
    pub reasoning_effort: Option<String>,
    /// The efforts supported by the model. OpenRouter silently replaces an unsupported effort by the nearest
    /// one, so threads can be pinned only to efforts listed here.
    #[serde(default)]
    pub efforts: Vec<String>,
    /// The OpenRouter service tier: `default`, `flex` or `priority`. Tiers have different prices. OpenRouter
    /// can fall back to another tier unless the provider is named with its tier, as in `openai/flex`.
    #[serde(default)]
    pub service_tier: Option<String>,
    /// Optional explicit max_tokens ceiling sent on the wire.
    #[serde(default)]
    pub max_tokens: Option<u64>,
    /// Streaming mode (`stream: true` SSE vs non-streaming JSON).
    #[serde(default)]
    pub stream: bool,
    /// Send `X-OpenRouter-Cache: false` when true.
    #[serde(default)]
    pub disable_provider_cache: bool,
    /// Request prompt caching. For Claude models, OpenRouter doesn't enable it by default. Writing to the
    /// cache costs more than regular input, so a single request becomes more expensive.
    #[serde(default)]
    pub prompt_cache: bool,
    /// Additional request fields, sent unchanged. Skein doesn't interpret them, and rejects only those that
    /// affect its own guarantees.
    #[serde(default)]
    pub request: Map<String, Value>,
    /// Per-request HTTP timeout in seconds (default 90).
    #[serde(default = "default_timeout_s")]
    pub timeout_seconds: u64,
    /// The context size of the model in tokens. Used to display context usage and to warn.
    #[serde(default)]
    pub context_tokens: Option<u64>,
    /// The context usage in tokens above which older command output is omitted automatically between steps.
    #[serde(default)]
    pub shorten_at: Option<u64>,
    /// The user's description of what the model is suited for, given to models that choose helpers.
    #[serde(default)]
    pub good_for: Option<String>,
    /// The provider's price at the time it was checked. Displayed only; never used to calculate a cost.
    #[serde(default)]
    pub price: Option<PriceConfig>,
}

/// US dollars per million tokens.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PriceConfig {
    pub input_usd: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cached_input_usd: Option<String>,
    /// For input written to the prompt cache, if it costs more.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cache_write_usd: Option<String>,
    pub output_usd: String,
    /// A description of other charges, for example for long conversations or at certain times.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub also: Option<String>,
    /// The date the price was checked (`YYYY-MM-DD`).
    pub checked_on: String,
}

/// Prices older than this number of days are marked as possibly outdated.
const PRICE_DAYS: i64 = 30;

/// The number of days since 1970-01-01. `None` if the text is not a valid date.
pub fn day(date: &str) -> Option<i64> {
    let shape = date.len() == 10 && date.bytes().enumerate().all(|(i, b)| (b == b'-') == (i == 4 || i == 7));
    let mut parts = date.split('-').map(|p| p.bytes().all(|b| b.is_ascii_digit()).then(|| p.parse::<i64>().ok())?);
    let (Some(Some(y)), Some(Some(m)), Some(Some(d))) = (parts.next(), parts.next(), parts.next()) else { return None };
    let leap = y % 4 == 0 && (y % 100 != 0 || y % 400 == 0);
    let days = match m {
        2 => 28 + i64::from(leap),
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    };
    if !shape || !(1..=12).contains(&m) || !(1..=days).contains(&d) {
        return None;
    }
    // Count years from March, so that a leap day is the last day of the year.
    let (y, m) = if m > 2 { (y, m - 3) } else { (y - 1, m + 9) };
    Some(y * 365 + y / 4 - y / 100 + y / 400 + (m * 153 + 2) / 5 + d - 1 - 719_468)
}

/// The host part of a URL.
pub(crate) fn host(url: &str) -> String {
    let host = url.split('/').nth(2).unwrap_or("").split(':').next().unwrap_or("");
    host.trim_end_matches('.').to_ascii_lowercase()
}

/// Whether a field appears to contain a key, judging by its name or format. Detection is incomplete, so the
/// manual also warns about it.
fn holds_key(name: &str, value: &Value) -> bool {
    let name = name.to_ascii_lowercase().replace('-', "_");
    let named = ["api_key", "apikey", "authorization", "secret", "password", "credential", "access_token"];
    named.iter().any(|n| name.contains(n))
        || ["token", "auth", "key"].contains(&name.as_str())
        || match value {
            Value::String(s) => s.starts_with("sk-") || s.starts_with("Bearer "),
            Value::Array(all) => all.iter().any(|v| holds_key("", v)),
            Value::Object(all) => all.iter().any(|(n, v)| holds_key(n, v)),
            _ => false,
        }
}

impl PriceConfig {
    /// Whether two prices are the same, regardless of when they were checked.
    pub fn costs_the_same(&self, other: &Self) -> bool {
        let amounts = |p: &Self| {
            let of = |a: &Option<String>| a.as_deref().map(|a| PicoUsd::parse_decimal_str(a, false).ok());
            let plain = |a: &String| PicoUsd::parse_decimal_str(a, false).ok();
            (plain(&p.input_usd), of(&p.cached_input_usd), of(&p.cache_write_usd), plain(&p.output_usd))
        };
        amounts(self) == amounts(other) && self.also == other.also
    }

    fn validate(&self) -> Result<(), String> {
        for amount in
            [&self.input_usd, &self.output_usd].into_iter().chain(&self.cached_input_usd).chain(&self.cache_write_usd)
        {
            PicoUsd::parse_decimal_str(amount, false).map_err(|e| format!("route.price: {e}"))?;
        }
        day(&self.checked_on).map(|_| ()).ok_or("route.price.checked_on must be a date (YYYY-MM-DD)".to_string())
    }

    /// The prices only.
    pub fn amounts(&self) -> String {
        let some = |usd: &Option<String>, what| usd.as_ref().map_or(String::new(), |c| format!("${c} {what}, "));
        let cached = some(&self.cache_write_usd, "cache write") + &some(&self.cached_input_usd, "cached");
        let also = self.also.as_ref().map_or(String::new(), |a| format!("; {a}"));
        format!("${} in, {cached}${} out per million tokens{also}", self.input_usd, self.output_usd)
    }

    pub fn words(&self) -> String {
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
        let old = day(&self.checked_on).is_none_or(|d| (now / 86_400) as i64 - d > PRICE_DAYS);
        format!("{}, checked {}{}", self.amounts(), self.checked_on, if old { ", may be out of date" } else { "" })
    }
}

fn default_timeout_s() -> u64 {
    90
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AuthorityConfig {
    /// If false, nothing can be sent. Reading still works.
    #[serde(default = "default_true")]
    pub allow_dispatch: bool,
}

impl Default for AuthorityConfig {
    fn default() -> Self {
        Self { allow_dispatch: true }
    }
}

fn default_true() -> bool {
    true
}

/// The efforts defined by OpenAI. The API rejects those that a model doesn't support.
pub const EFFORTS: [&str; 7] = ["none", "minimal", "low", "medium", "high", "xhigh", "max"];

/// Whether the address is on this computer.
pub fn is_loopback_base_url(base_url: &str) -> bool {
    let Some(rest) = base_url.strip_prefix("http://").or_else(|| base_url.strip_prefix("https://")) else {
        return false;
    };
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    if authority.is_empty() || authority.contains('@') {
        return false;
    }
    let valid_port = |p: &str| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit());
    if let Some(after_bracket) = authority.strip_prefix('[') {
        let Some((host, tail)) = after_bracket.split_once(']') else {
            return false;
        };
        if host != "::1" {
            return false;
        }
        if tail.is_empty() {
            return true;
        }
        return tail.strip_prefix(':').map(valid_port).unwrap_or(false);
    }
    let mut parts = authority.split(':');
    let Some(host) = parts.next() else {
        return false;
    };
    let port = parts.next();
    if parts.next().is_some() {
        return false;
    }
    if let Some(p) = port {
        if !valid_port(p) {
            return false;
        }
    }
    host == "127.0.0.1" || host.eq_ignore_ascii_case("localhost")
}

impl RouteConfig {
    /// Whether requests can cost money.
    pub fn spends_money(&self) -> bool {
        self.billing == Billing::Metered && !is_loopback_base_url(&self.base_url)
    }

    /// Whether a response came from the requested model. OpenRouter may add a date to the name: `maker/model`
    /// and `maker/model-20261221` are the same model.
    pub fn is_model(&self, answered: &str) -> bool {
        let want = self.expected_response_model.as_ref().unwrap_or(&self.model);
        let dated = |d: &str| d.len() == 8 && d.bytes().all(|b| b.is_ascii_digit());
        let rest = answered.strip_prefix(want.as_str());
        let with_date = self.is_openrouter() && self.expected_response_model.is_none();
        rest == Some("") || (with_date && rest.and_then(|r| r.strip_prefix('-')).is_some_and(dated))
    }

    pub fn is_openrouter(&self) -> bool {
        let host = host(&self.base_url);
        host == "openrouter.ai" || host.ends_with(".openrouter.ai")
    }

    /// Validate the address, which receives the requests and any key.
    fn validate_destination(&self) -> Result<(), String> {
        if self.credential_file.as_deref().is_some_and(|p| !Path::new(p).is_absolute()) {
            return Err("route.credential_file must be an absolute path".to_string());
        }
        let pins = self.provider_only.iter();
        let pins = pins.chain(&self.expected_response_provider).chain(&self.expected_response_model);
        if pins.into_iter().any(|p| p.trim().is_empty()) {
            return Err("a pinned provider or model name must not be blank".to_string());
        }
        // The HTTP client parses this URL again. Allowing only simple characters ensures that both parsers
        // agree.
        let plain = |b: u8| b.is_ascii_alphanumeric() || b"-._~/:[]".contains(&b);
        if !self.base_url.bytes().all(plain) || self.base_url.split('/').any(|p| p == "..") {
            return Err("route.base_url can contain only a host, a port and a simple path".to_string());
        }
        self.validate_request()?;
        if self.claude_code.is_some() {
            return self.validate_claude_code();
        }
        if self.billing == Billing::Subscription {
            return self.validate_subscription();
        }
        if self.credits_blocked_on.is_some() {
            return Err("credits_blocked_on applies only to subscription routes".into());
        }
        self.validate_effort()?;
        if let Some(tier) = &self.service_tier {
            if self.provider_only.is_empty() || self.billing != Billing::Metered {
                return Err("service_tier requires a metered OpenRouter route with route.provider_only".into());
            }
            if !["default", "flex", "priority"].contains(&tier.as_str()) {
                return Err(format!("route.service_tier must be default, flex or priority, not {tier:?}"));
            }
        }
        if self.prompt_cache && self.provider_only.is_empty() {
            return Err("prompt_cache requires an OpenRouter route with route.provider_only".into());
        }
        if is_loopback_base_url(&self.base_url) {
            return Ok(());
        }
        let authority = self
            .base_url
            .strip_prefix("https://")
            .ok_or("route.base_url must use https:// unless it is a loopback address")?
            .split('/')
            .next()
            .unwrap_or("");
        if authority.is_empty() {
            return Err("route.base_url must contain a host".to_string());
        }
        if self.billing == Billing::Local {
            return Err("route.billing \"local\" requires a loopback address".to_string());
        }
        if self.credential_file.is_none() {
            return Err("a metered route requires route.credential_file".to_string());
        }
        if self.is_openrouter() && (self.provider_only.is_empty() || self.expected_response_provider.is_none()) {
            return Err("an OpenRouter route needs route.provider_only and \
                        route.expected_response_provider, or it could be served by anyone"
                .to_string());
        }
        Ok(())
    }

    /// Validate additional request fields. Users can send any field, except those known to override Skein's
    /// settings, discard content, allow another model to answer or run something at the provider. Values that
    /// look like a key are also rejected. Providers may support other names for the same purpose.
    fn validate_request(&self) -> Result<(), String> {
        const OWN: [&str; 17] = [
            "model",
            "messages",
            "input",
            "system",
            "instructions",
            "stream",
            "stream_options",
            "max_tokens",
            "max_completion_tokens",
            "max_output_tokens",
            "reasoning",
            "reasoning_effort",
            "service_tier",
            "cache_control",
            "usage",
            "n",
            // Not a provider field, but reserved by Skein.
            "last",
        ];
        const ELSEWHERE: [&str; 7] =
            ["models", "fallbacks", "route", "preset", "transforms", "context_management", "prompt"];
        const RUNS: [&str; 8] = [
            "tools",
            "tool_choice",
            "functions",
            "function_call",
            "plugins",
            "web_search_options",
            "search_parameters",
            "enable_search",
        ];
        for name in self.request.keys() {
            let why = match name.as_str() {
                n if OWN.contains(&n) => "is set by Skein or has its own setting",
                n if ELSEWHERE.contains(&n) => "could change what is sent or which model answers",
                n if RUNS.contains(&n) => "could cause the provider to do more than answer",
                _ => continue,
            };
            return Err(format!("route.request.{name} {why}"));
        }
        if let Some(provider) = self.request.get("provider") {
            let provider = provider.as_object().ok_or("route.request.provider must be an object")?;
            for name in ["only", "order", "allow_fallbacks", "require_parameters"] {
                if provider.contains_key(name) {
                    return Err(format!("route.request.provider.{name} is set by Skein, from route.provider_only"));
                }
            }
        }
        if self.request.iter().any(|(name, value)| holds_key(name, value)) {
            return Err(
                "route.request looks as if it held a key, and it is kept with each thread; a key belongs into \
                        the file that route.credential_file names"
                    .to_string(),
            );
        }
        Ok(())
    }

    fn validate_effort(&self) -> Result<(), String> {
        let plain = |e: &String| !e.is_empty() && e != "default" && e.bytes().all(|b| b.is_ascii_lowercase());
        if !self.reasoning_effort.iter().chain(&self.efforts).all(plain) {
            return Err("route.reasoning_effort and route.efforts must be simple words such as \"low\"".to_string());
        }
        match &self.reasoning_effort {
            // OpenRouter would silently use the nearest effort.
            Some(_) if self.efforts.is_empty() && !self.refuses_efforts() => {
                Err("route.reasoning_effort requires route.efforts, the efforts supported by the model".to_string())
            }
            Some(e) if !self.efforts.is_empty() && !self.efforts.contains(e) => {
                Err(format!("route.reasoning_effort {e:?} is not listed in route.efforts"))
            }
            _ => Ok(()),
        }
    }

    /// The efforts to which a thread can be pinned. Empty if the supported efforts are unknown and the
    /// provider wouldn't reject an unsupported one.
    pub fn levels(&self) -> Vec<String> {
        match self.billing {
            Billing::Subscription if self.efforts.is_empty() && self.refuses_efforts() => {
                EFFORTS.map(String::from).to_vec()
            }
            _ => self.efforts.clone(),
        }
    }

    /// Whether the provider rejects an effort that the model doesn't support.
    fn refuses_efforts(&self) -> bool {
        self.billing == Billing::Subscription && self.claude_code.is_none()
    }

    /// Claude Code uses its own address, sign-in and limits, so most settings don't apply.
    fn validate_claude_code(&self) -> Result<(), String> {
        if self.billing != Billing::Subscription || self.base_url != claude_code::BASE_URL {
            return Err(format!(
                "a route through claude_code requires billing \"subscription\" and base_url {:?}",
                claude_code::BASE_URL
            ));
        }
        if !self.claude_code.as_deref().is_some_and(|p| Path::new(p).is_absolute()) {
            return Err("route.claude_code must be an absolute path".to_string());
        }
        if !self.model.starts_with("claude-") {
            return Err(
                "a route through claude_code requires the full name of a model, such as claude-opus-5-6".to_string()
            );
        }
        if self.credits_blocked_on.as_deref().and_then(day).is_none() {
            return Err("you haven't confirmed yet that extra usage is turned off; run skein config".to_string());
        }
        self.validate_effort()?;
        if let Some(e) = self.efforts.iter().find(|e| !claude_code::EFFORTS.contains(&e.as_str())) {
            return Err(format!("route.efforts: Claude Code supports {}, not {e:?}", claude_code::EFFORTS.join(", ")));
        }
        if self.credential_file.is_some() {
            return Err("route.credential_file does not apply to a route through claude_code".to_string());
        }
        self.refuse_what_no_plan_takes()
    }

    /// Reject settings that have no effect on a subscription, instead of ignoring them.
    fn refuse_what_no_plan_takes(&self) -> Result<(), String> {
        for (set, name) in [
            (self.max_tokens.is_some(), "max_tokens"),
            (self.disable_provider_cache, "disable_provider_cache"),
            (self.prompt_cache, "prompt_cache"),
            // The API accepts this setting, but always reports `default`, so the result can't be verified.
            (self.service_tier.is_some(), "service_tier"),
            (!self.provider_only.is_empty(), "provider_only"),
            (self.expected_response_provider.is_some(), "expected_response_provider"),
            (!self.request.is_empty(), "request"),
        ] {
            if set {
                return Err(format!("route.{name} does not apply to a subscription route"));
            }
        }
        Ok(())
    }

    /// Reject settings that this API doesn't support, instead of ignoring them.
    fn validate_subscription(&self) -> Result<(), String> {
        if self.base_url.trim_end_matches('/') != PLAN_BASE_URL && !is_loopback_base_url(&self.base_url) {
            return Err(format!("a subscription route must use {PLAN_BASE_URL}"));
        }
        if self.credential_file.is_none() {
            return Err("a subscription route requires route.credential_file".to_string());
        }
        if self.credits_blocked_on.as_deref().and_then(day).is_none() {
            return Err(
                "you haven't confirmed yet that this subscription can't incur additional charges; run skein config"
                    .to_string(),
            );
        }
        self.validate_effort()?;
        self.refuse_what_no_plan_takes()?;
        if !self.stream {
            return Err("a subscription route requires route.stream: true".to_string());
        }
        Ok(())
    }
}

impl SkeinConfig {
    /// Load and strictly validate a JSON config file, rejecting duplicate keys and unknown fields.
    pub fn load_from_path(path: &Path) -> Result<Self, String> {
        let raw = fs::read_to_string(path).map_err(|e| format!("failed to read config {}: {e}", path.display()))?;
        Self::parse_strict_json(&raw)
    }

    pub fn parse_strict_json(raw: &str) -> Result<Self, String> {
        // Pass 1: fail-closed duplicate-key structural check across the entire JSON tree
        validate_no_duplicate_json_keys(raw)?;
        // Pass 2: deserialize with #[serde(deny_unknown_fields)]
        let cfg: SkeinConfig = serde_json::from_str(raw).map_err(|e| format!("invalid config schema: {e}"))?;
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn validate(&self) -> Result<(), String> {
        if self.route.base_url.trim().is_empty()
            || !(self.route.base_url.starts_with("http://") || self.route.base_url.starts_with("https://"))
        {
            return Err(format!(
                "invalid route.base_url (must start with http:// or https://): {:?}",
                self.route.base_url
            ));
        }
        if self.route.model.trim().is_empty() {
            return Err("route.model must be non-empty".to_string());
        }
        if self.route.timeout_seconds == 0 || self.route.timeout_seconds > 600 {
            return Err(format!("route.timeout_seconds out of bounds (1..=600): {}", self.route.timeout_seconds));
        }
        self.route.validate_destination()?;
        if self.route.context_tokens == Some(0) {
            return Err("route.context_tokens must be positive".to_string());
        }
        if self.route.shorten_at.is_some_and(|n| n < 1000 || self.route.context_tokens.is_some_and(|all| n > all)) {
            return Err("route.shorten_at must be at least 1000 and at most route.context_tokens".to_string());
        }
        if let Some(price) = &self.route.price {
            if self.route.billing != Billing::Metered {
                return Err("route.price requires a metered route".to_string());
            }
            price.validate()?;
        }
        if let Some(stop) = &self.stop {
            stop.amounts()?;
            if !self.spends_money() && self.search.is_none() {
                return Err("stop applies only to metered routes; use limits instead".to_string());
            }
        }

        if let Some(ref lim) = self.limits {
            if lim.max_requests == 0 || lim.max_requests > 200 {
                return Err(format!("limits.max_requests out of bounds (1..=200): {}", lim.max_requests));
            }
            if lim.max_tool_calls == 0 || lim.max_tool_calls > 500 {
                return Err(format!("limits.max_tool_calls out of bounds (1..=500): {}", lim.max_tool_calls));
            }
            if lim.max_wall_seconds == 0 || lim.max_wall_seconds > 28_800 {
                return Err(format!("limits.max_wall_seconds out of bounds (1..=28800): {}", lim.max_wall_seconds));
            }
            if lim.max_helper_requests > 500 {
                return Err(format!("limits.max_helper_requests out of bounds (0..=500): {}", lim.max_helper_requests));
            }
            if lim.max_searches > 500 {
                return Err(format!("limits.max_searches out of bounds (0..=500): {}", lim.max_searches));
            }
        }

        if let Some(view) = &self.view {
            view.validate()?;
        }
        Ok(())
    }

    /// Whether requests can cost money.
    pub fn spends_money(&self) -> bool {
        self.route.spends_money()
    }

    /// Whether the model can run anything on this computer.
    pub fn tools_enabled(&self) -> bool {
        self.view.is_some()
    }
}

/// Verify that no JSON object at any depth of `raw` contains duplicate keys.
pub fn validate_no_duplicate_json_keys(raw: &str) -> Result<(), String> {
    struct NoDupValue;

    impl<'de> Deserialize<'de> for NoDupValue {
        fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
            struct V;
            impl<'de> Visitor<'de> for V {
                type Value = NoDupValue;
                fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                    f.write_str("any valid JSON value without duplicate object keys")
                }
                fn visit_bool<E>(self, _: bool) -> Result<Self::Value, E> {
                    Ok(NoDupValue)
                }
                fn visit_i64<E>(self, _: i64) -> Result<Self::Value, E> {
                    Ok(NoDupValue)
                }
                fn visit_u64<E>(self, _: u64) -> Result<Self::Value, E> {
                    Ok(NoDupValue)
                }
                fn visit_f64<E>(self, _: f64) -> Result<Self::Value, E> {
                    Ok(NoDupValue)
                }
                fn visit_str<E>(self, _: &str) -> Result<Self::Value, E> {
                    Ok(NoDupValue)
                }
                fn visit_unit<E>(self) -> Result<Self::Value, E> {
                    Ok(NoDupValue)
                }
                fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Self::Value, A::Error> {
                    while seq.next_element::<NoDupValue>()?.is_some() {}
                    Ok(NoDupValue)
                }
                fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
                    let mut seen: HashSet<String> = HashSet::new();
                    while let Some(k) = map.next_key::<String>()? {
                        if !seen.insert(k.clone()) {
                            return Err(de::Error::custom(format!("duplicate JSON key: {k:?}")));
                        }
                        let _ = map.next_value::<NoDupValue>()?;
                    }
                    Ok(NoDupValue)
                }
            }
            deserializer.deserialize_any(V)
        }
    }

    let mut de = serde_json::Deserializer::from_str(raw);
    NoDupValue::deserialize(&mut de).map_err(|e| e.to_string())?;
    de.end().map_err(|e| e.to_string())?;
    Ok(())
}
