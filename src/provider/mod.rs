//! Provider integrations: shared request and reply types, and request dispatch.

pub mod chat;
pub mod chatgpt_auth;
pub mod chatgpt_signin;
pub mod claude_code;
pub mod http;
pub mod models;
pub mod openrouter;
pub mod reasoning;
pub mod responses;

use self::{chat as chat_api, http as http_api};
use crate::config::{Billing, RouteConfig};
use crate::money::{BillingOutcome, PicoUsd};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::time::Duration;

pub use chat::{parse_usage_and_billing, ChatMessage, NO_ANSWER};
pub use http::get_public_json;
pub use openrouter::{attribution, explain_restriction, refused_cost};

/// Fields are ordered alphabetically so derived `Serialize` matches `serde_json::Map` (`BTreeMap`)
/// key order for `request_sha256` and prompt-cache prefix stability.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ToolCallFunction {
    pub arguments: String,
    pub name: String,
}

/// Fields are ordered alphabetically so derived `Serialize` matches `serde_json::Map` (`BTreeMap`)
/// key order for `request_sha256` and prompt-cache prefix stability.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ToolCall {
    pub function: ToolCallFunction,
    pub id: String,
    #[serde(rename = "type")]
    pub kind: String,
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
            Self::Chat => chat_api::request_params(route, tools),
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
    /// The provider responded, but the response cannot be used.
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
    /// The provider named in the response, if any. A value that differs from the route rejects the
    /// response.
    pub response_provider: Option<String>,
    /// The model named in the response, if any. A value that differs from the route rejects the
    /// response.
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
    /// Data that has to be returned to the same model unchanged: the output items of the Responses
    /// API, or the reasoning that accompanies a chat message. For Claude Code, the thinking blocks,
    /// which are only displayed and never returned.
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
    /// A reply with no usable response, such as one that was never sent or one that was refused.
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

    /// Whether the HTTP status was a success. A response without a status is not.
    pub fn is_2xx(&self) -> bool {
        self.http_status.is_some_and(|s| (200..300).contains(&s))
    }
}

/// The request body for these parameters and this history.
pub fn request_body(params: &Value, key: &str, history: Value) -> Result<Vec<u8>, String> {
    request_body_with(params, key, &history)
}

/// Serialize `params` (a JSON object with sorted keys) with `key => value` inserted at its sorted
/// position, producing byte-identical JSON to `Map::insert` without materializing `value` as a
/// `Value`.
fn request_body_with<T: Serialize>(
    params: &Value,
    key: &str,
    value: &T,
) -> Result<Vec<u8>, String> {
    struct MapWithField<'a, T> {
        map: &'a serde_json::Map<String, Value>,
        key: &'a str,
        value: &'a T,
    }
    impl<T: Serialize> Serialize for MapWithField<'_, T> {
        fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
            use serde::ser::SerializeMap;
            let len = self.map.len() + usize::from(!self.map.contains_key(self.key));
            let mut out = serializer.serialize_map(Some(len))?;
            let mut inserted = false;
            for (k, v) in self.map {
                if !inserted && k.as_str() >= self.key {
                    out.serialize_entry(self.key, self.value)?;
                    inserted = true;
                    if k.as_str() == self.key {
                        continue;
                    }
                }
                out.serialize_entry(k, v)?;
            }
            if !inserted {
                out.serialize_entry(self.key, self.value)?;
            }
            out.end()
        }
    }
    let map = params
        .as_object()
        .ok_or("request parameters are not an object")?;
    serde_json::to_vec(&MapWithField { map, key, value })
        .map_err(|e| format!("encode request: {e}"))
}

/// Build the exact request body for a history. All provider-specific serialization is selected
/// here.
pub fn request(
    api: Api,
    base_url: &str,
    system: Option<&str>,
    params: &Value,
    records: &[crate::journal::Record],
) -> Result<Vec<u8>, String> {
    let version = crate::prompts::PromptVersion::from_recorded_params(params)?;
    let mut wire = params.clone();
    if let Some(object) = wire.as_object_mut() {
        object.remove(crate::journal::LAST);
        object.remove(crate::prompts::PROMPT_VERSION_PARAM);
    }
    match api {
        Api::Chat => {
            let messages = chat_api::render_checked(base_url, system, params, records)?;
            request_body_with(&wire, "messages", &messages)
        }
        Api::ClaudeCode => {
            let mut conversation = wire;
            conversation["system"] = json!(system.unwrap_or_default());
            let turns = crate::journal::sent(records, params)?;
            request_body_with(
                &conversation,
                "content",
                &claude_code::content(&turns, params, version),
            )
        }
        Api::Responses => {
            let turns = crate::journal::sent(records, params)?;
            let input = responses::input(system, &params["model"], &turns);
            request_body_with(&wire, "input", &input)
        }
    }
}

/// Apply provider-specific adjustments before a model request is recorded.
pub fn prepare_params(api: Api, params: &mut Value, subagent: bool, ignored_instruction: bool) {
    if subagent && api == Api::ClaudeCode {
        // Subagents are short-lived, and the one-hour cache uses more of the subscription's
        // allowance.
        params["cache"] = json!("5m");
    }
    // Only on the second attempt, because it is expensive: some providers then omit the tool
    // definitions, which invalidates the prompt cache. DeepSeek's template also drops the model's
    // earlier reasoning.
    if ignored_instruction && api == Api::Chat {
        params["tool_choice"] = json!("none");
    }
}

/// The cost of a request for which none was reported. A subscription is unmetered, so only a
/// metered request can have an unknown cost.
pub fn unknown_cost(api: Api, reason: &str) -> BillingOutcome {
    match api {
        Api::Chat => BillingOutcome::Unknown {
            reason: reason.to_string(),
            reported_cost_picos: None,
        },
        Api::Responses | Api::ClaudeCode => BillingOutcome::NotMetered,
    }
}

/// Send one request and wait for the response, without retries, redirects or proxies. Every failure
/// is also returned as a reply, so that the caller always has something to record. `line` receives
/// each line of a stream as it arrives, before it has been validated.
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
    #[cfg(test)]
    let base = test_base_url().unwrap_or_else(|| route.base_url.clone());
    #[cfg(test)]
    assert!(
        is_loopback_base_url(&base),
        "test build refused live network dispatch to non-loopback URL: {base}"
    );
    #[cfg(not(test))]
    let base = route.base_url.clone();
    let mut req = http_api::client()
        .post(&format!("{}/{path}", base.trim_end_matches('/')))
        .timeout(timeout)
        .set("Content-Type", "application/json")
        .set("Accept", accept)
        .set("User-Agent", concat!("skein/", env!("CARGO_PKG_VERSION")));
    if let Some(key) = api_key.filter(|k| !k.is_empty()) {
        req = req.set("Authorization", &format!("Bearer {key}"));
    }
    for (name, value) in openrouter::attribution(route) {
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
    // The client reports a redirect that it did not follow as a success. Only a 2xx response can
    // contain an answer.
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
            // Only chat streams end with [DONE]. A Responses API stream is read until the
            // connection is closed.
            let mut ignore = |_: &[u8]| {};
            let (raw, cut) = http_api::read_reply(
                resp.into_reader(),
                sse && api == Api::Chat,
                if sse { line } else { &mut ignore },
            );
            let mut reply = match api {
                Api::Chat => chat_api::parse_reply(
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
            let again_in = http_api::retry_delay(status, &resp).filter(|_| api == Api::Chat);
            let (raw, _) = http_api::read_reply(resp.into_reader(), false, &mut |_| {});
            let error = match api {
                Api::Chat => {
                    let said: String = chat_api::provider_error(&raw).chars().take(400).collect();
                    // The provider's message may be as short as "User not found."
                    match &route.credential_file {
                        Some(file) if status == 401 => openrouter::key_refused(file, &said),
                        _ => format!("{said}{}", openrouter::explain_restriction(route, &said)),
                    }
                }
                _ => responses::explain_http(status, &raw),
            };
            let mut reply = ModelReply::without_reply(
                ReplyStatus::Refused,
                openrouter::refused_cost(route, status),
                error,
            );
            reply.again_in = again_in;
            reply.http_status = Some(status);
            reply.request_id = id;
            reply.raw = raw;
            reply
        }
        Err(ureq::Error::Transport(t)) => match t.kind() {
            // If name resolution, the connection or the TLS handshake failed, the request had not
            // been sent. All other failures, including timeouts, may have occurred after it was
            // sent.
            ureq::ErrorKind::Dns | ureq::ErrorKind::ConnectionFailed => {
                ModelReply::not_sent(format!(
                    "nothing was sent: {}",
                    http_api::connection_error(&route.base_url, &t)
                ))
            }
            _ => {
                let error = if http_api::transport_is_timeout(&t) {
                    format!("http_transport_error: timed out: {t}")
                } else if http_api::transport_is_tls(&t) {
                    format!("http_transport_error: tls: {t}")
                } else {
                    format!("http_transport_error: {t}")
                };
                ModelReply::without_reply(ReplyStatus::NoReply, unknown_cost(api, &error), error)
            }
        },
    };
    match api_key {
        Some(key) if http_api::reply_contains_key(&reply, key) => ModelReply {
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

#[cfg(test)]
thread_local! {
    static TEST_BASE_URL: std::cell::RefCell<Option<String>> = const { std::cell::RefCell::new(None) };
}

#[cfg(test)]
fn test_base_url() -> Option<String> {
    TEST_BASE_URL
        .with(|slot| slot.borrow().clone())
        .or_else(|| std::env::var("SKEIN_TEST_BASE_URL").ok())
}

#[cfg(test)]
pub(crate) struct TestBaseUrlGuard;

#[cfg(test)]
impl Drop for TestBaseUrlGuard {
    fn drop(&mut self) {
        TEST_BASE_URL.with(|slot| *slot.borrow_mut() = None);
    }
}

/// Redirect outgoing HTTP requests on this test thread to a local mock server while preserving
/// `route.base_url` (e.g. `https://openrouter.ai/api/v1`) for OpenRouter billing/header logic.
#[cfg(test)]
pub(crate) fn install_test_base_url(url: String) -> TestBaseUrlGuard {
    TEST_BASE_URL.with(|slot| *slot.borrow_mut() = Some(url));
    TestBaseUrlGuard
}

#[cfg(test)]
fn is_loopback_base_url(url: &str) -> bool {
    let Some(rest) = url
        .strip_prefix("http://")
        .or_else(|| url.strip_prefix("https://"))
    else {
        return false;
    };
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    // Reject userinfo (`user@host`), backslashes, and whitespace unconditionally so a crafted
    // authority like `http://127.0.0.1:80@evil.example/` can never bypass the loopback tripwire.
    if authority.is_empty()
        || authority.contains('@')
        || authority.contains('\\')
        || authority.chars().any(char::is_whitespace)
    {
        return false;
    }
    let (host, port) = if let Some(after_open) = authority.strip_prefix('[') {
        let Some((h, tail)) = after_open.split_once(']') else {
            return false;
        };
        let port = match tail {
            "" => None,
            s => {
                let Some(p) = s.strip_prefix(':') else {
                    return false;
                };
                Some(p)
            }
        };
        (h, port)
    } else {
        match authority.split_once(':') {
            Some((h, p)) => (h, Some(p)),
            None => (authority, None),
        }
    };
    if let Some(p) = port {
        if p.is_empty() || p.parse::<u16>().is_err() {
            return false;
        }
    }
    host.parse::<std::net::IpAddr>()
        .is_ok_and(|ip| ip.is_loopback())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn canonical_chat_messages_serialize_byte_identically_to_json_value() {
        let mut assistant = ChatMessage::assistant_tool_calls(
            Some("checking".into()),
            vec![ToolCall {
                id: "call_1".into(),
                kind: "function".into(),
                function: ToolCallFunction {
                    name: "exec".into(),
                    arguments: r#"{"command":"ls"}"#.into(),
                },
            }],
        );
        assistant.reasoning_content = Some("thinking".into());
        assistant.reasoning_details = vec![json!({"type": "reasoning.text", "text": "step"})];
        // Populate all 7 fields on a single message to lock in every adjacent key's alphabetical
        // order.
        let mut all_fields = assistant.clone();
        all_fields.name = Some("exec".into());
        all_fields.tool_call_id = Some("call_0".into());
        let messages = vec![
            ChatMessage::text("system", "Be brief."),
            ChatMessage::text("user", "hi"),
            assistant,
            all_fields,
            ChatMessage::tool_result("call_1", "exec", r#"{"output":"ok"}"#),
        ];
        let params = json!({"model": "m", "stream": true, "temperature": 0});
        let streamed = request_body_with(&params, "messages", &messages).unwrap();
        let via_value = request_body(&params, "messages", json!(messages)).unwrap();
        assert_eq!(streamed, via_value);
    }

    #[test]
    fn loopback_tripwire_rejects_userinfo_bypasses_and_hostnames() {
        assert!(is_loopback_base_url("http://127.0.0.1:8080/v1"));
        assert!(is_loopback_base_url("http://127.0.0.1/v1"));
        assert!(is_loopback_base_url("http://[::1]:8080/v1"));
        assert!(is_loopback_base_url("http://[::1]/v1"));
        assert!(!is_loopback_base_url("https://openrouter.ai/api/v1"));
        assert!(!is_loopback_base_url("http://127.0.0.1:80@evil.example/v1"));
        assert!(!is_loopback_base_url("http://[::1]:80@evil.example/v1"));
        assert!(!is_loopback_base_url("http://user@127.0.0.1:8080/v1"));
        assert!(!is_loopback_base_url("http://localhost:8080/v1"));
        assert!(!is_loopback_base_url("http://127.0.0.1\\evil.example/v1"));
        assert!(!is_loopback_base_url("http://127.0.0.1:99999/v1"));
    }

    #[test]
    #[should_panic(expected = "test build refused live network dispatch")]
    fn test_build_refuses_live_network_dispatch_without_loopback_override() {
        let route: RouteConfig = serde_json::from_value(json!({
            "base_url": "https://openrouter.ai/api/v1",
            "model": "acme/swift",
            "billing": "metered"
        }))
        .unwrap();
        let _ = dispatch(
            &route,
            None,
            "",
            b"{}",
            None,
            Duration::from_secs(1),
            &mut |_| {},
        );
    }
}
