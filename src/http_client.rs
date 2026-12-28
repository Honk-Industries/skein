//! Synchronous HTTP/1.1 client for inference requests, based on `ureq` and `rustls`.
//!
//! Guarantees:
//! - One call sends at most one HTTP request. There are no implicit retries, redirects or proxies.
//! - Provider routing is requested and the response is checked, but this doesn't prove what the provider
//!   bills.
//! - Both JSON responses and SSE streams are supported.
//! - `BillingOutcome` distinguishes a verified cost of zero, a settled cost and an unknown cost. A missing or
//!   malformed cost is never treated as zero.

use crate::claude_code;
use crate::config::{Billing, RouteConfig};
use crate::credential::begun;
use crate::money::{BillingOutcome, PicoUsd};
use crate::picture::Picture;
use crate::responses;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashSet};
use std::io::{BufRead, BufReader, Read};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ToolCallFunction {
    pub name: String,
    pub arguments: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ToolCall {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub function: ToolCallFunction,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChatMessage {
    pub role: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    /// Text, or a list of text and image parts.
    pub content: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool_calls: Option<Vec<ToolCall>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool_call_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// The model's reasoning in its original form, for the same model (OpenRouter).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub reasoning_details: Vec<Value>,
    /// Reasoning as plain text, as used by DeepSeek and llama.cpp.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reasoning_content: Option<String>,
}

impl ChatMessage {
    pub fn text(role: impl Into<String>, content: impl Into<String>) -> Self {
        Self {
            role: role.into(),
            content: Some(Value::String(content.into())),
            tool_calls: None,
            tool_call_id: None,
            name: None,
            reasoning_details: Vec::new(),
            reasoning_content: None,
        }
    }

    pub fn user(text: String, pictures: &[Picture]) -> Self {
        if pictures.is_empty() {
            return Self::text("user", text);
        }
        let words = |t: String| json!({"type": "text", "text": t});
        let shown = pictures.iter().flat_map(|p| {
            [
                words(p.label()),
                json!({"type": "image_url", "image_url": {"url": p.url()}}),
            ]
        });
        Self {
            content: Some(shown.chain([words(text)]).collect()),
            ..Self::text("user", "")
        }
    }

    pub fn assistant_tool_calls(content: Option<String>, calls: Vec<ToolCall>) -> Self {
        Self {
            role: "assistant".to_string(),
            content: content.map(Value::String),
            tool_calls: Some(calls),
            tool_call_id: None,
            name: None,
            reasoning_details: Vec::new(),
            reasoning_content: None,
        }
    }

    pub fn tool_result(
        call_id: impl Into<String>,
        name: impl Into<String>,
        content: impl Into<String>,
    ) -> Self {
        Self {
            role: "tool".to_string(),
            content: Some(Value::String(content.into())),
            tool_calls: None,
            tool_call_id: Some(call_id.into()),
            name: Some(name.into()),
            reasoning_details: Vec::new(),
            reasoning_content: None,
        }
    }
}

/// The wire format of a request. It is determined by the type of route.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Api {
    #[default]
    Chat,
    Responses,
    /// The input passed to Claude Code, which sends the request itself.
    ClaudeCode,
}

impl Api {
    pub fn of(route: &RouteConfig) -> Self {
        match route.billing {
            Billing::Subscription if route.claude_code.is_some() => Self::ClaudeCode,
            Billing::Subscription => Self::Responses,
            Billing::Metered | Billing::Local => Self::Chat,
        }
    }

    /// The request body without its messages. Identical input always produces identical bytes.
    pub fn params(self, route: &RouteConfig, tools: &[Value]) -> Value {
        match self {
            Self::Chat => request_params(route, tools),
            Self::Responses => responses::params(route, tools),
            Self::ClaudeCode => {
                claude_code::params(&route.model, route.reasoning_effort.as_deref(), tools)
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReplyStatus {
    /// A usable response. Only responses with this status are included in later requests.
    Completed,
    /// The provider responded, but the response can't be used.
    Failed,
    /// The provider rejected the request.
    Refused,
    /// The response ended prematurely.
    Incomplete,
    /// No response was received.
    NoReply,
    /// Nothing was sent, because Skein was stopped first or no connection could be established.
    NotSent,
}

/// The result of a model request, whether or not it succeeded.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModelReply {
    pub status: ReplyStatus,
    pub http_status: Option<u16>,
    pub response_provider: Option<String>,
    pub response_model: Option<String>,
    /// The effort and tier used, if reported by the provider.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub response_effort: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub response_tier: Option<String>,
    pub response_id: Option<String>,
    pub prompt_tokens: Option<u64>,
    pub cached_tokens: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cache_write_tokens: Option<u64>,
    pub completion_tokens: Option<u64>,
    pub reasoning_tokens: Option<u64>,
    pub billing: BillingOutcome,
    pub text: String,
    pub tool_calls: Vec<ToolCall>,
    /// Data that has to be returned to the same model unchanged: the output items of the Responses API, or
    /// the reasoning that accompanies a chat message.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub items: Vec<Value>,
    /// The request ID assigned by the provider, for support requests.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub request_id: Option<String>,
    /// The provider was busy, and Skein will retry after this number of seconds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub again_in: Option<u64>,
    /// The response as received. Empty if there was none or if it was discarded.
    pub raw: String,
    pub error: Option<String>,
}

impl ModelReply {
    pub fn without_reply(status: ReplyStatus, billing: BillingOutcome, error: String) -> Self {
        Self {
            status,
            http_status: None,
            response_provider: None,
            response_model: None,
            response_effort: None,
            response_tier: None,
            response_id: None,
            prompt_tokens: None,
            cached_tokens: None,
            cache_write_tokens: None,
            completion_tokens: None,
            reasoning_tokens: None,
            billing,
            text: String::new(),
            tool_calls: Vec::new(),
            items: Vec::new(),
            request_id: None,
            again_in: None,
            raw: String::new(),
            error: Some(error),
        }
    }

    /// A request that was never sent has no cost.
    pub fn not_sent(error: String) -> Self {
        Self::without_reply(
            ReplyStatus::NotSent,
            BillingOutcome::VerifiedZero {
                reason: "not_sent".into(),
            },
            error,
        )
    }

    pub fn is_2xx(&self) -> bool {
        self.http_status.is_some_and(|s| (200..300).contains(&s))
    }
}

/// The maximum size of a response.
const MAX_REPLY_BYTES: u64 = 16 * 1024 * 1024;

/// The request body without its messages. Identical input always produces identical JSON, because prompt
/// caching requires an identical prefix.
pub fn request_params(route: &RouteConfig, tools: &[Value]) -> Value {
    let mut p = json!({"model": route.model, "stream": route.stream});
    if !tools.is_empty() {
        p["tools"] = json!(tools);
    }
    if route.stream {
        p["stream_options"] = json!({"include_usage": true});
    }
    if let Some(mt) = route.max_tokens {
        p["max_tokens"] = json!(mt);
    }
    if !route.provider_only.is_empty() {
        p["provider"] = json!({"only": route.provider_only, "allow_fallbacks": false});
        // By default, OpenRouter removes the middle of long conversations for models with a small context.
        p["plugins"] = json!([{"id": "context-compression", "enabled": false}]);
    }
    if route.prompt_cache {
        // The provider automatically moves the cache breakpoint to the end of the conversation.
        p["cache_control"] = json!({"type": "ephemeral"});
    }
    if let Some(tier) = &route.service_tier {
        p["service_tier"] = json!(tier);
    }
    if let Some(effort) = &route.reasoning_effort {
        if route.provider_only.is_empty() {
            p["reasoning_effort"] = json!(effort);
        } else {
            p["reasoning"] = json!({"effort": effort});
            // Without this, a provider that doesn't support a parameter may silently ignore it.
            p["provider"]["require_parameters"] = json!(true);
        }
    }
    for (name, value) in &route.request {
        match (name.as_str(), value.as_object()) {
            ("provider", Some(more)) => more.iter().for_each(|(n, v)| p["provider"][n] = v.clone()),
            _ => {
                p[name] = value.clone();
                if !route.provider_only.is_empty() {
                    p["provider"]["require_parameters"] = json!(true);
                }
            }
        }
    }
    p
}

pub fn request_body(params: &Value, key: &str, history: Value) -> Result<Vec<u8>, String> {
    let mut body = params
        .as_object()
        .ok_or("request parameters are not an object")?
        .clone();
    body.insert(key.to_string(), history);
    serde_json::to_vec(&Value::Object(body)).map_err(|e| format!("encode request: {e}"))
}

/// Extract token counts and the `BillingOutcome` from the `usage` object of an OpenAI-compatible response.
pub fn parse_usage_and_billing(
    usage: Option<&Value>,
    local: bool,
    max_sane_picos: Option<PicoUsd>,
) -> (
    Option<u64>,
    Option<u64>,
    Option<u64>,
    Option<u64>,
    BillingOutcome,
) {
    let Some(u) = usage.and_then(|v| v.as_object()) else {
        let billing = if local {
            BillingOutcome::VerifiedZero {
                reason: "local_route_no_usage".to_string(),
            }
        } else {
            BillingOutcome::Unknown {
                reason: "missing_usage_object".to_string(),
                reported_cost_picos: None,
            }
        };
        return (None, None, None, None, billing);
    };

    let prompt_tokens = u.get("prompt_tokens").and_then(|v| v.as_u64());
    let completion_tokens = u.get("completion_tokens").and_then(|v| v.as_u64());
    let cached_tokens = u
        .get("prompt_tokens_details")
        .and_then(|v| v.get("cached_tokens"))
        .and_then(|v| v.as_u64());
    let reasoning_tokens = u
        .get("completion_tokens_details")
        .and_then(|v| v.get("reasoning_tokens"))
        .and_then(|v| v.as_u64());

    // If the user's own provider key is used, OpenRouter charges a fee and the provider bills the rest.
    let rest = u
        .get("cost_details")
        .and_then(|d| d.get("upstream_inference_cost"))
        .unwrap_or(&Value::Null);
    let whole_cost = |fee: PicoUsd| match u.get("is_byok").unwrap_or(&Value::Null) {
        Value::Bool(true) => fee.checked_add(PicoUsd::from_json_value(rest, false)?),
        Value::Bool(false) => Ok(fee),
        // The response doesn't always state whose key was used. If it states an upstream cost, even one
        // that can't be read, the provider may bill it in addition.
        Value::Null
            if rest.is_null()
                || PicoUsd::from_json_value(rest, false).is_ok_and(PicoUsd::is_zero) =>
        {
            Ok(fee)
        }
        _ => Err("the response doesn't state whose key was used".to_string()),
    };
    let billing = match u.get("cost") {
        None | Some(Value::Null) => {
            if local {
                BillingOutcome::VerifiedZero {
                    reason: "local_route".to_string(),
                }
            } else {
                BillingOutcome::Unknown {
                    reason: "missing_usage_cost".to_string(),
                    reported_cost_picos: None,
                }
            }
        }
        Some(cost_val) => match PicoUsd::from_json_value(cost_val, false) {
            Err(reason) => BillingOutcome::Unknown {
                reason: format!("malformed_or_negative_usage_cost:{reason}"),
                reported_cost_picos: None,
            },
            Ok(fee) => {
                let Ok(picos) = whole_cost(fee) else {
                    let reason = "what_the_provider_charges_beside_it_is_not_clear".to_string();
                    let billing = BillingOutcome::Unknown {
                        reason,
                        reported_cost_picos: None,
                    };
                    return (
                        prompt_tokens,
                        cached_tokens,
                        completion_tokens,
                        reasoning_tokens,
                        billing,
                    );
                };
                if let Some(ceiling) = max_sane_picos {
                    if picos > ceiling {
                        return (
                            prompt_tokens,
                            cached_tokens,
                            completion_tokens,
                            reasoning_tokens,
                            BillingOutcome::Unknown {
                                reason: format!(
                                    "excessive_usage_cost:{} > sanity_ceiling {}",
                                    picos, ceiling
                                ),
                                reported_cost_picos: Some(picos),
                            },
                        );
                    }
                }
                if picos.is_zero() {
                    if local {
                        BillingOutcome::VerifiedZero {
                            reason: "local_route_zero_cost".to_string(),
                        }
                    } else {
                        // Absent optional breakdowns are allowed; malformed ones are not.
                        let valid_detail = |key: &str, field: &str| match u.get(key) {
                            None => true,
                            Some(Value::Object(d)) => !d.contains_key(field) || d[field].is_u64(),
                            _ => false,
                        };
                        if prompt_tokens.is_none()
                            || completion_tokens.is_none()
                            || !valid_detail("prompt_tokens_details", "cached_tokens")
                            || !valid_detail("completion_tokens_details", "reasoning_tokens")
                            || cached_tokens > prompt_tokens
                        {
                            BillingOutcome::Unknown {
                                reason: "unverified_zero_token_counts".into(),
                                reported_cost_picos: Some(picos),
                            }
                        } else if prompt_tokens == Some(0)
                            && completion_tokens == Some(0)
                            && reasoning_tokens.unwrap_or(0) == 0
                        {
                            BillingOutcome::VerifiedZero {
                                reason: "zero_tokens_zero_cost".to_string(),
                            }
                        } else if cached_tokens == prompt_tokens
                            && completion_tokens == Some(0)
                            && reasoning_tokens.unwrap_or(0) == 0
                        {
                            BillingOutcome::VerifiedZero {
                                reason: "verified_100pct_free_cache_hit".to_string(),
                            }
                        } else {
                            BillingOutcome::Unknown {
                                reason: "zero_cost_on_paid_route_with_nonzero_tokens".to_string(),
                                reported_cost_picos: Some(picos),
                            }
                        }
                    }
                } else {
                    BillingOutcome::Settled { cost_picos: picos }
                }
            }
        },
    };

    (
        prompt_tokens,
        cached_tokens,
        completion_tokens,
        reasoning_tokens,
        billing,
    )
}

/// The HTTP client for providers and price lists, without redirects, proxies or retries. Public web pages are
/// requested separately (`web`).
pub(crate) fn agent(timeout: Duration) -> ureq::Agent {
    ureq::AgentBuilder::new()
        .redirects(0)
        .try_proxy_from_env(false)
        .timeout(timeout)
        .build()
}

/// Retrieve public JSON without a key. `None` if it doesn't exist.
pub fn get_public_json(url: &str) -> Result<Option<Value>, String> {
    get_json(url, None)
}

/// Request a JSON document, with an access token if one is given. `None`: it doesn't exist.
pub(crate) fn get_json(url: &str, token: Option<&str>) -> Result<Option<Value>, String> {
    let mut asked = agent(Duration::from_secs(20))
        .get(url)
        .set("Accept", "application/json");
    if let Some(token) = token {
        asked = asked.set("Authorization", &format!("Bearer {token}"));
    }
    let reply = match asked
        .set("User-Agent", concat!("skein/", env!("CARGO_PKG_VERSION")))
        .call()
    {
        Ok(r) if (200..300).contains(&r.status()) => r,
        Err(ureq::Error::Status(404, _)) => return Ok(None),
        Ok(r) | Err(ureq::Error::Status(_, r)) => {
            return Err(format!("failed to retrieve {url}: HTTP {}", r.status()))
        }
        Err(ureq::Error::Transport(t)) => return Err(connection_error(url, &t)),
    };
    let mut raw = Vec::new();
    let max_bytes = 8 << 20;
    reply
        .into_reader()
        .take(max_bytes)
        .read_to_end(&mut raw)
        .map_err(|e| format!("failed to retrieve {url}: {e}"))?;
    serde_json::from_slice(&raw)
        .map(Some)
        .map_err(|e| format!("failed to retrieve {url}: {e}"))
}

/// Fields that OpenRouter adds to an error for its own purposes, in addition to the provider's message.
const OPENROUTER_ERROR_FIELDS: [&str; 11] = [
    "raw",
    "provider_name",
    "is_byok",
    "provider_error_code",
    "limit_source",
    "remedy_hint",
    "retry_after_seconds",
    "retry_after_seconds_raw",
    "headers",
    "routing_funnel",
    "failed_routing_step",
];

/// Extract the message from an error response, including that of the upstream provider if there is one.
/// Responses in an unknown format are returned unchanged.
fn provider_error(raw: &str) -> String {
    let body: Value = serde_json::from_str(raw).unwrap_or(Value::Null);
    let only = |v: &Value, known: &[&str]| {
        v.as_object().is_none_or(|o| {
            o.iter()
                .all(|(k, v)| v.is_null() || known.contains(&k.as_str()))
        })
    };
    let error = &body["error"];
    let alone = only(&body, &["error", "user_id"])
        && only(error, &["message", "type", "code", "metadata"])
        && only(&error["metadata"], &OPENROUTER_ERROR_FIELDS);
    let said = error["message"]
        .as_str()
        .or(error.as_str())
        .filter(|s| alone && !s.trim().is_empty());
    match (said, &error["metadata"]["raw"]) {
        (Some(said), Value::Null) => said.to_string(),
        (Some(said), Value::String(more)) => format!("{said}: {more}"),
        // An HTML error page from a gateway. A one-word title such as "Error" is less informative than the
        // page itself.
        _ => ["title", "h1"]
            .iter()
            .filter(|_| raw.trim_start().starts_with('<'))
            .filter_map(|tag| raw.split_once(&format!("<{tag}>"))?.1.split_once("</"))
            .map(|(named, _)| named.split_whitespace().collect::<Vec<_>>())
            .find(|words| words.len() > 1)
            .map_or_else(|| raw.to_string(), |words| words.join(" ")),
    }
}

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

fn key_refused(file: &str, said: &str) -> String {
    match file.ends_with("/.config/skein/openrouter.key") {
        true => {
            format!("the key was rejected ({said}); save a new one with: skein login openrouter")
        }
        false => format!("the key in {file} was rejected ({said})"),
    }
}

/// The cost of a request for which none was reported.
pub fn unknown_cost(api: Api, reason: &str) -> BillingOutcome {
    match api {
        Api::Chat => BillingOutcome::Unknown {
            reason: reason.to_string(),
            reported_cost_picos: None,
        },
        Api::Responses | Api::ClaudeCode => BillingOutcome::NotMetered,
    }
}

/// The cost of a rejected request. OpenRouter doesn't charge if no response was started (see "Zero Completion
/// Insurance" in its documentation). After a provider error or a timeout, a response may have been started.
pub fn refused_cost(route: &RouteConfig, status: u16) -> BillingOutcome {
    let no_response_started = status == 503 || ((400..500).contains(&status) && status != 408);
    match route.is_openrouter() && no_response_started {
        true => BillingOutcome::VerifiedZero {
            reason: format!("openrouter_charges_no_refusal: HTTP {status}"),
        },
        false => unknown_cost(Api::of(route), &format!("http_error_{status}")),
    }
}

/// The delay in seconds requested by a busy provider, or 0 if it didn't specify one. `None` if this is a
/// different error or the provider indicates that a retry won't help.
fn retry_delay(status: u16, resp: &ureq::Response) -> Option<u64> {
    if !matches!(status, 429 | 503) || resp.header("x-should-retry") == Some("false") {
        return None;
    }
    const YEAR: f64 = 31_536_000.0;
    let read = |s: &str| s.trim().parse::<f64>().ok().filter(|n| *n >= 0.0);
    // If the value is a date or can't be parsed, don't retry.
    let after = match resp.header("retry-after") {
        Some(s) => Some(read(s)?.max(1.0)),
        None => None,
    };
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0.0, |d| d.as_secs_f64());
    // The first value is relative, the second is a Unix time in milliseconds.
    let until =
        || Some(read(resp.header("x-ratelimit-reset")?)? / 1000.0 - now).filter(|s| *s > 0.0);
    Some(
        after
            .or_else(until)
            .map_or(0, |s| s.min(YEAR).ceil() as u64),
    )
}

/// Identifies Skein's requests in the user's OpenRouter statistics. OpenRouter requires a URL for this, and
/// the one used here doesn't resolve. `hidden` requests that no public page is created. OpenRouter creates
/// one anyway once several accounts use the same name; it then shows Skein's total usage, but not that of
/// individual users.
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

/// Send one request and wait for the response, without retries, redirects or proxies. Every failure is also
/// returned as a reply, so that the caller always has something to record. `line` receives each line of a
/// stream as it arrives, before it has been validated.
pub fn dispatch(
    route: &RouteConfig,
    api_key: Option<&str>,
    session: &str,
    body: &[u8],
    max_sane_picos: Option<PicoUsd>,
    timeout: Duration,
    line: &mut dyn FnMut(&[u8]),
) -> ModelReply {
    let api = Api::of(route);
    let path = match api {
        Api::Chat => "chat/completions",
        Api::Responses => "responses",
        Api::ClaudeCode => {
            return ModelReply::not_sent(
                "Skein does not call Anthropic itself on a plan".to_string(),
            )
        }
    };
    let accept = if route.stream {
        "text/event-stream"
    } else {
        "application/json"
    };
    let mut req = agent(timeout)
        .post(&format!("{}/{path}", route.base_url.trim_end_matches('/')))
        .set("Content-Type", "application/json")
        .set("Accept", accept)
        .set("User-Agent", concat!("skein/", env!("CARGO_PKG_VERSION")));
    if let Some(key) = api_key.filter(|k| !k.is_empty()) {
        req = req.set("Authorization", &format!("Bearer {key}"));
    }
    for (name, value) in attribution(route) {
        req = req.set(name, value);
    }
    if route.disable_provider_cache {
        req = req.set("X-OpenRouter-Cache", "false");
    }
    if api == Api::Responses && !session.is_empty() {
        // Undocumented. It only improves caching, so nothing may depend on it.
        req = req.set("session-id", session);
    }

    let request_id = |resp: &ureq::Response| resp.header("x-oai-request-id").map(str::to_string);
    // The client reports a redirect that it didn't follow as success. Only a 2xx response can contain an
    // answer.
    let sent = match req.send_bytes(body) {
        Ok(r) if !(200..300).contains(&r.status()) => Err(ureq::Error::Status(r.status(), r)),
        sent => sent,
    };
    let reply = match sent {
        Ok(resp) => {
            let status = resp.status();
            let id = request_id(&resp);
            let sse = route.stream
                && resp
                    .content_type()
                    .to_ascii_lowercase()
                    .contains("text/event-stream");
            // Only chat streams end with [DONE]. A Responses API stream is read until the connection is
            // closed.
            let mut ignore = |_: &[u8]| {};
            let (raw, cut) = read_reply(
                resp.into_reader(),
                sse && api == Api::Chat,
                if sse { line } else { &mut ignore },
            );
            let mut reply = match api {
                Api::Chat => parse_reply(
                    &raw,
                    sse,
                    cut,
                    route.billing == Billing::Local,
                    max_sane_picos,
                ),
                _ => responses::parse(&raw, cut),
            };
            reply.request_id = id;
            reply.http_status = Some(status);
            reply.raw = raw;
            reply
        }
        Err(ureq::Error::Status(status, resp)) => {
            let id = request_id(&resp);
            let again_in = retry_delay(status, &resp).filter(|_| api == Api::Chat);
            let (raw, _) = read_reply(resp.into_reader(), false, &mut |_| {});
            let error = match api {
                Api::Chat => {
                    let said: String = provider_error(&raw).chars().take(400).collect();
                    // The provider's message may be as short as "User not found."
                    match &route.credential_file {
                        Some(file) if status == 401 => key_refused(file, &said),
                        _ => format!("{said}{}", explain_restriction(route, &said)),
                    }
                }
                _ => responses::explain_http(status, &raw),
            };
            let mut reply =
                ModelReply::without_reply(ReplyStatus::Refused, refused_cost(route, status), error);
            reply.again_in = again_in;
            reply.http_status = Some(status);
            reply.request_id = id;
            reply.raw = raw;
            reply
        }
        Err(ureq::Error::Transport(t)) => match t.kind() {
            // If name resolution, the connection or the TLS handshake failed, the request had not been sent.
            // All other failures, including timeouts, may have occurred after it was sent.
            ureq::ErrorKind::Dns | ureq::ErrorKind::ConnectionFailed => {
                ModelReply::not_sent(format!(
                    "nothing was sent: {}",
                    connection_error(&route.base_url, &t)
                ))
            }
            _ => {
                let error = format!("http_transport_error: {t}");
                ModelReply::without_reply(ReplyStatus::NoReply, unknown_cost(api, &error), error)
            }
        },
    };
    match api_key {
        Some(key) if reply_contains_key(&reply, key) => ModelReply {
            http_status: reply.http_status,
            ..ModelReply::without_reply(
                if reply.is_2xx() {
                    ReplyStatus::Failed
                } else {
                    reply.status
                },
                reply.billing,
                "the response contained the API key, so Skein discarded it".to_string(),
            )
        },
        _ => reply,
    }
}

/// Describe which host could not be reached and why, without the client library's wording.
fn connection_error(url: &str, t: &ureq::Transport) -> String {
    let host = url.splitn(4, '/').take(3).collect::<Vec<_>>().join("/");
    let why = std::error::Error::source(t).map_or_else(|| t.to_string(), |e| e.to_string());
    let why = why.split(" (os error").next().unwrap_or_default();
    match crate::config::is_loopback_base_url(url) && why.contains("refused") {
        true => format!("no model server is reachable at {host}: {why}"),
        false => format!("can't reach {host}: {why}"),
    }
}

/// Whether a response contains the API key. Providers sometimes include it, usually in an error message, and
/// it must never be stored. This protects against mistakes. It can't stop a malicious provider, which already
/// has the key and could encode it. The parsed fields are checked, in which chunks have been joined, and the
/// body or each event of a stream after decoding escapes. A key contains no characters that JSON escapes, so
/// a plain search is sufficient. A truncated response may end in the middle of the key.
fn reply_contains_key(reply: &ModelReply, key: &str) -> bool {
    let cut = |s: &str| begun(s.trim_end(), key) > 0;
    fn any(v: &Value, f: &dyn Fn(&str) -> bool) -> bool {
        match v {
            Value::String(s) => f(s),
            Value::Array(l) => l.iter().any(|v| any(v, f)),
            Value::Object(m) => m.values().any(|v| any(v, f)),
            _ => false,
        }
    }
    let ends_in_it = || {
        let mut events = reply
            .raw
            .lines()
            .filter_map(|l| l.trim().strip_prefix("data:"));
        cut(&reply.text)
            || cut(&reply.raw)
            || events.any(|e| serde_json::from_str(e).is_ok_and(|v| any(&v, &cut)))
    };
    if reply.status != ReplyStatus::Completed && ends_in_it() {
        return true;
    }
    let holds = |v: serde_json::Result<String>| v.map_or(true, |s| s.contains(key));
    let decoded_holds =
        |s: &str| serde_json::from_str::<Value>(s).is_ok_and(|v| holds(serde_json::to_string(&v)));
    holds(serde_json::to_string(reply))
        || decoded_holds(&reply.raw)
        || reply
            .raw
            .lines()
            .filter_map(|l| l.trim().strip_prefix("data:"))
            .any(decoded_holds)
}

/// Read a response to its end, or a stream until `[DONE]`. Data received before an error is kept.
fn read_reply(
    reader: impl Read,
    sse: bool,
    line: &mut dyn FnMut(&[u8]),
) -> (String, Option<String>) {
    let mut lines = BufReader::new(reader.take(MAX_REPLY_BYTES));
    let mut raw = Vec::new();
    let cut = loop {
        let start = raw.len();
        match lines.read_until(b'\n', &mut raw) {
            Ok(0) => break None,
            Ok(_) if sse && raw[start..].trim_ascii() == b"data: [DONE]" => break None,
            Ok(_) => line(&raw[start..]),
            Err(e) => break Some(format!("the response was interrupted: {e}")),
        }
    };
    let cut = cut.or_else(|| {
        (raw.len() as u64 >= MAX_REPLY_BYTES).then(|| "the response exceeds 16 MiB".to_string())
    });
    (String::from_utf8_lossy(&raw).into_owned(), cut)
}

pub(crate) fn parse_tool_calls_value(raw_calls: Option<&Value>) -> Result<Vec<ToolCall>, String> {
    let Some(v) = raw_calls else {
        return Ok(Vec::new());
    };
    if v.is_null() {
        return Ok(Vec::new());
    }
    let arr = v
        .as_array()
        .ok_or_else(|| "invalid tool_calls: expected array".to_string())?;
    let mut out = Vec::with_capacity(arr.len());
    let mut ids = HashSet::new();
    for entry in arr {
        let obj = entry
            .as_object()
            .ok_or_else(|| "invalid tool_calls entry: expected object".to_string())?;
        let id = obj
            .get("id")
            .and_then(|s| s.as_str())
            .filter(|s| !s.trim().is_empty())
            .ok_or_else(|| "invalid tool_calls entry: missing non-empty id".to_string())?;
        if !ids.insert(id) {
            return Err(format!("invalid tool_calls: id {id:?} is used twice"));
        }
        let kind = obj
            .get("type")
            .and_then(|s| s.as_str())
            .ok_or_else(|| "invalid tool_calls entry: missing type".to_string())?;
        if kind != "function" {
            return Err(format!(
                "unsupported tool_call type {kind:?}: only function tools are supported"
            ));
        }
        let func = obj
            .get("function")
            .and_then(|f| f.as_object())
            .ok_or_else(|| "invalid tool_calls entry: missing function object".to_string())?;
        let name = func
            .get("name")
            .and_then(|s| s.as_str())
            .filter(|s| !s.trim().is_empty())
            .ok_or_else(|| "invalid tool_calls entry: missing function.name".to_string())?;
        let arguments = func
            .get("arguments")
            .and_then(|s| s.as_str())
            .ok_or_else(|| {
                "invalid tool_calls entry: missing string function.arguments".to_string()
            })?;
        out.push(ToolCall {
            id: id.to_string(),
            kind: kind.to_string(),
            function: ToolCallFunction {
                name: name.to_string(),
                arguments: arguments.to_string(),
            },
        });
    }
    Ok(out)
}

// Preserve the decimal number as sent. Conversion to f64 could turn an amount with more than 12 decimal
// places into one that appears exact.
pub(crate) fn reply_object(raw: &str) -> Result<Value, String> {
    #[derive(Deserialize)]
    struct Envelope<'a> {
        #[serde(borrow)]
        usage: Option<Usage<'a>>,
    }
    #[derive(Deserialize)]
    struct Usage<'a> {
        #[serde(borrow)]
        cost: Option<&'a serde_json::value::RawValue>,
    }
    crate::config::validate_no_duplicate_json_keys(raw)
        .map_err(|e| format!("invalid provider JSON: {e}"))?;
    let mut val: Value = serde_json::from_str(raw).map_err(|e| e.to_string())?;
    if !val.is_object() {
        return Err("invalid provider JSON: not an object".into());
    }
    if val["usage"]["cost"].is_number() {
        let envelope: Envelope = serde_json::from_str(raw).map_err(|e| e.to_string())?;
        let cost = envelope
            .usage
            .and_then(|u| u.cost)
            .ok_or("missing numeric cost")?;
        val["usage"]["cost"] = Value::String(cost.get().to_owned());
    }
    Ok(val)
}

/// The parts of a response, from a JSON object or from the chunks of a stream.
#[derive(Default)]
struct Parts {
    provider: Option<String>,
    model: Option<String>,
    tier: Option<String>,
    id: Option<String>,
    usage: Option<Value>,
    text: Option<String>,
    tool_calls: Vec<ToolCall>,
    reasoning: Vec<Value>,
    /// Reasoning as plain text, which some providers send in addition.
    thought: String,
    finish: Option<String>,
}

/// An optional string. Any other type is an error and never ignored.
pub(crate) fn optional_str<'a>(v: &'a Value, what: &str) -> Result<&'a str, String> {
    match v {
        Value::Null => Ok(""),
        Value::String(s) => Ok(s),
        _ => Err(format!("invalid reply: {what} is not text")),
    }
}

/// Later chunks may repeat a value but must not change it.
pub(crate) fn keep_first(slot: &mut Option<String>, v: &Value, what: &str) -> Result<(), String> {
    let new = optional_str(v, what)?;
    if !new.is_empty() && slot.get_or_insert_with(|| new.to_string()) != new {
        return Err(format!("invalid reply: {what} changed part way"));
    }
    Ok(())
}

/// Whether a response with this finish reason is complete.
fn ended_well(finish: Option<&str>) -> bool {
    matches!(finish, None | Some("stop" | "tool_calls"))
}

/// A tool call in a stream, identified by its index. Its ID and name are sent once, its arguments in parts.
#[derive(Default)]
struct CallPieces {
    id: Option<String>,
    name: Option<String>,
    arguments: String,
}

impl CallPieces {
    fn add(&mut self, piece: &Value) -> Result<(), String> {
        let function = &piece["function"];
        if !matches!(
            optional_str(&piece["type"], "tool call type")?,
            "" | "function"
        ) || !(function.is_null() || function.is_object())
        {
            return Err("invalid tool_calls: not a function call".into());
        }
        keep_first(&mut self.id, &piece["id"], "tool call id")?;
        keep_first(&mut self.name, &function["name"], "tool call name")?;
        self.arguments
            .push_str(optional_str(&function["arguments"], "tool call arguments")?);
        Ok(())
    }
}

/// Combine reasoning chunks with the same index and type. Text is appended, other fields are kept.
fn add_reasoning(all: &mut Vec<Value>, pieces: &Value) -> Result<(), String> {
    let pieces = match pieces {
        Value::Null => return Ok(()),
        Value::Array(p) => p,
        _ => return Err("invalid reasoning_details: expected array".into()),
    };
    for piece in pieces {
        let new = piece
            .as_object()
            .ok_or("invalid reasoning_details: not an object")?;
        let same = |v: &&mut Value| v["index"] == piece["index"] && v["type"] == piece["type"];
        let Some(Value::Object(old)) = all.last_mut().filter(same) else {
            all.push(piece.clone());
            continue;
        };
        for (k, v) in new.iter().filter(|(_, v)| !v.is_null()) {
            match (old.get_mut(k), v) {
                (Some(Value::String(s)), Value::String(more))
                    if ["text", "summary", "data"].contains(&k.as_str()) =>
                {
                    s.push_str(more)
                }
                _ => {
                    old.insert(k.clone(), v.clone());
                }
            }
        }
    }
    Ok(())
}

impl Parts {
    /// Read the fields that can occur in any response object. Returns an error if the response contains one
    /// despite status 200.
    fn absorb(&mut self, obj: &Value) -> Result<(), String> {
        keep_first(&mut self.provider, &obj["provider"], "provider")?;
        keep_first(&mut self.model, &obj["model"], "model")?;
        if let Some(tier) = obj["service_tier"].as_str() {
            self.tier = Some(tier.into());
        }
        if self.id.is_none() {
            self.id = obj["id"].as_str().map(Into::into);
        }
        match &obj["usage"] {
            Value::Null => {}
            u if u.is_object() && self.usage.is_none() => self.usage = Some(u.clone()),
            _ => {
                self.usage = None;
                return Err("ambiguous usage".into());
            }
        }
        match obj.get("error").filter(|e| !e.is_null()) {
            Some(e) => Err(format!("provider error in reply: {e}")),
            None => Ok(()),
        }
    }

    fn read_json(&mut self, raw: &str) -> Result<(), String> {
        let val = reply_object(raw)?;
        self.absorb(&val)?;
        let msg = val
            .pointer("/choices/0/message")
            .ok_or("missing assistant message")?;
        let finish = optional_str(&val["choices"][0]["finish_reason"], "finish_reason")?;
        self.finish = (!finish.is_empty()).then(|| finish.to_string());
        self.tool_calls = parse_tool_calls_value(msg.get("tool_calls"))?;
        add_reasoning(&mut self.reasoning, &msg["reasoning_details"])?;
        self.thought = optional_str(&msg["reasoning_content"], "reasoning")?.to_string();
        self.text = match &msg["content"] {
            Value::String(s) => Some(s.clone()),
            Value::Null => None,
            _ => return Err("assistant content is not text".into()),
        };
        Ok(())
    }

    /// Returns whether the stream ended with `[DONE]`.
    fn read_sse(&mut self, raw: &str) -> Result<bool, String> {
        let mut calls: BTreeMap<u64, CallPieces> = BTreeMap::new();
        for line in raw.lines() {
            let Some(data) = line.trim().strip_prefix("data:").map(str::trim) else {
                continue;
            };
            if data == "[DONE]" {
                let calls: Vec<Value> = calls
                    .into_values()
                    .map(|c| {
                        json!({"id": c.id, "type": "function",
                            "function": {"name": c.name, "arguments": c.arguments}})
                    })
                    .collect();
                self.tool_calls = parse_tool_calls_value(Some(&Value::Array(calls)))?;
                return Ok(true);
            }
            let obj = reply_object(data)?;
            self.absorb(&obj)?;
            let choice = &obj["choices"][0];
            add_reasoning(&mut self.reasoning, &choice["delta"]["reasoning_details"])?;
            self.thought.push_str(optional_str(
                &choice["delta"]["reasoning_content"],
                "reasoning",
            )?);
            let content = &choice["delta"]["content"];
            if !content.is_null() {
                self.text
                    .get_or_insert_default()
                    .push_str(optional_str(content, "content")?);
            }
            let pieces = match &choice["delta"]["tool_calls"] {
                Value::Null => &[],
                Value::Array(pieces) => pieces.as_slice(),
                _ => return Err("invalid tool_calls: expected array".into()),
            };
            for piece in pieces {
                let index = piece["index"]
                    .as_u64()
                    .ok_or("invalid tool_calls: missing index")?;
                calls.entry(index).or_default().add(piece)?;
            }
            // Once a chunk has reported an error as the finish reason, a later one can't replace it.
            let finish = optional_str(&choice["finish_reason"], "finish_reason")?;
            if !finish.is_empty() && ended_well(self.finish.as_deref()) {
                self.finish = Some(finish.to_string());
            }
        }
        Ok(false)
    }
}

/// The type of an item that contains reasoning as plain text.
pub(crate) const THOUGHT: &str = "reasoning_content";

/// The reason code for the unknown cost of a local response that isn't a usable answer.
pub const NO_ANSWER: &str = "local_reply_is_no_answer";

fn parse_reply(
    raw: &str,
    sse: bool,
    cut: Option<String>,
    local: bool,
    max_sane_picos: Option<PicoUsd>,
) -> ModelReply {
    let mut p = Parts::default();
    let read = if sse {
        p.read_sse(raw)
    } else {
        p.read_json(raw).map(|()| true)
    };
    // Accept a cost only from a response that was received completely.
    let whole = cut.is_none() && (matches!(read, Ok(true)) || (!sse && p.usage.is_some()));
    let (status, error) = match (cut, read) {
        (Some(e), _) => (ReplyStatus::Incomplete, Some(e)),
        (None, Ok(false)) => (
            ReplyStatus::Incomplete,
            Some("the response ended prematurely".into()),
        ),
        (None, Err(e)) => (ReplyStatus::Failed, Some(e)),
        // Truncated by a limit or a filter. The text is stored in the journal but isn't treated as an answer.
        (None, Ok(true)) if !ended_well(p.finish.as_deref()) => {
            let why = p.finish.as_deref().unwrap_or_default();
            (
                ReplyStatus::Failed,
                Some(format!("the response was truncated: {why}")),
            )
        }
        (None, Ok(true))
            if p.text.as_deref().is_none_or(|t| t.trim().is_empty()) && p.tool_calls.is_empty() =>
        {
            (ReplyStatus::Failed, Some("the response was empty".into()))
        }
        (None, Ok(true)) => (ReplyStatus::Completed, None),
    };
    if !p.thought.is_empty() {
        p.reasoning
            .push(json!({"type": THOUGHT, "text": p.thought}));
    }
    let (prompt_tokens, cached_tokens, completion_tokens, reasoning_tokens, mut billing) =
        parse_usage_and_billing(p.usage.as_ref(), local, max_sane_picos);
    let named = p.usage.as_ref().is_some_and(|u| !u["cost"].is_null());
    if local && !named && status != ReplyStatus::Completed {
        // No cost was reported and there is no usable answer. Whether the request was free is determined by
        // the thread.
        billing = BillingOutcome::Unknown {
            reason: NO_ANSWER.into(),
            reported_cost_picos: None,
        };
    } else if !whole && billing.reported_cost_picos().is_some() {
        billing = BillingOutcome::Unknown {
            reason: "incomplete_reply".into(),
            reported_cost_picos: billing.reported_cost_picos(),
        };
    }
    ModelReply {
        status,
        http_status: None,
        response_provider: p.provider,
        response_model: p.model,
        response_effort: None,
        response_tier: p.tier,
        response_id: p.id,
        prompt_tokens,
        cached_tokens,
        cache_write_tokens: p
            .usage
            .as_ref()
            .and_then(|u| u["prompt_tokens_details"]["cache_write_tokens"].as_u64()),
        completion_tokens,
        reasoning_tokens,
        billing,
        text: p.text.unwrap_or_default(),
        tool_calls: p.tool_calls,
        items: p.reasoning,
        request_id: None,
        again_in: None,
        raw: String::new(),
        error,
    }
}
