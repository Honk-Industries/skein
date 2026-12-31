//! Low-level HTTP transport and JSON parsing for provider requests.

use super::reasoning::of_items;
use super::{ModelReply, ReplyStatus, ToolCall, ToolCallFunction};
use crate::credential::KeyFilter;
use serde::Deserialize;
use serde_json::Value;
use std::cell::RefCell;
use std::collections::HashSet;
use std::io::{BufRead, BufReader, Read};
use std::sync::OnceLock;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// The maximum size of a response.
const MAX_REPLY_BYTES: u64 = 16 * 1024 * 1024;

/// The client settings that every provider request shares: no redirects, no proxy taken from the
/// environment, and a resolver that does not call `getaddrinfo`, which loads system frameworks.
fn base_agent_builder() -> ureq::AgentBuilder {
    ureq::AgentBuilder::new()
        .resolver(crate::dns::resolve_netloc)
        .redirects(0)
        .try_proxy_from_env(false)
}

/// Shared HTTP client with TCP connection pooling for idempotent `GET` requests (catalogs, price
/// lists, model lists), where `ureq` safely retries a recycled socket closed by the peer.
fn get_client() -> &'static ureq::Agent {
    static AGENT: OnceLock<ureq::Agent> = OnceLock::new();
    AGENT.get_or_init(|| {
        base_agent_builder()
            .max_idle_connections(8)
            .max_idle_connections_per_host(2)
            .build()
    })
}

/// Shared HTTP client for non-idempotent `POST` requests (model inference, OAuth token renewal).
/// Reuses the `rustls::ClientConfig`, root certificate store, TLS session resumption cache and
/// macOS DNS-SD resolver across requests, while disabling idle socket pooling
/// (`max_idle_connections(0)`).
///
/// Without pooling, `ureq 2.12` cannot report a recycled socket as an `ECONNRESET`
/// (`ErrorKind::Io`) or leave a half-closed idle socket. Either would misclassify an unsent `POST`
/// as `BillingOutcome::Unknown` or lock out sign-in renewal.
pub(super) fn client() -> &'static ureq::Agent {
    static AGENT: OnceLock<ureq::Agent> = OnceLock::new();
    AGENT.get_or_init(|| base_agent_builder().max_idle_connections(0).build())
}

/// Retrieve public JSON without a key. `None` if the document does not exist.
pub fn get_public_json(url: &str) -> Result<Option<Value>, String> {
    get_json(url, None)
}

/// Request a JSON document, with an access token if one is given. `None`: the document does not
/// exist.
pub(super) fn get_json(url: &str, token: Option<&str>) -> Result<Option<Value>, String> {
    let mut asked = get_client()
        .get(url)
        .timeout(Duration::from_secs(20))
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

/// The delay in seconds requested by a busy provider, or 0 if the provider did not specify one.
/// `None` if this is a different error or the provider indicates that a retry will not help.
pub(super) fn retry_delay(status: u16, resp: &ureq::Response) -> Option<u64> {
    if !matches!(status, 429 | 503) || resp.header("x-should-retry") == Some("false") {
        return None;
    }
    const YEAR: f64 = 31_536_000.0;
    let read = |s: &str| s.trim().parse::<f64>().ok().filter(|n| *n >= 0.0);
    // If the value is a date or cannot be parsed, no retry is attempted.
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
            .map_or(0, |seconds| seconds.min(YEAR).ceil() as u64),
    )
}

/// Whether a transport failure originated in TLS setup or handshake.
pub(super) fn transport_is_tls(transport: &ureq::Transport) -> bool {
    let mentions_tls = |text: &str| {
        let lower = text.to_ascii_lowercase();
        lower.contains("tls")
            || lower.contains("certificate")
            || lower.contains("handshake")
            || lower.contains("ssl")
    };
    transport.message().is_some_and(mentions_tls)
        || std::error::Error::source(transport)
            .is_some_and(|error| mentions_tls(&error.to_string()))
}

/// Whether a transport failure was caused by a socket or request timeout.
pub(super) fn transport_is_timeout(transport: &ureq::Transport) -> bool {
    std::error::Error::source(transport)
        .and_then(|error| error.downcast_ref::<std::io::Error>())
        .is_some_and(|io| {
            matches!(
                io.kind(),
                std::io::ErrorKind::TimedOut | std::io::ErrorKind::WouldBlock
            )
        })
        || transport
            .to_string()
            .to_ascii_lowercase()
            .contains("timed out")
}

/// Describe which host could not be reached and why, without the client library's wording.
pub(super) fn connection_error(url: &str, transport: &ureq::Transport) -> String {
    let host = url.splitn(4, '/').take(3).collect::<Vec<_>>().join("/");
    let why = std::error::Error::source(transport)
        .map_or_else(|| transport.to_string(), |error| error.to_string());
    let why = why.split(" (os error").next().unwrap_or_default();
    let why = if transport_is_tls(transport) && !why.to_ascii_lowercase().contains("tls") {
        format!("TLS handshake failed: {why}")
    } else {
        why.to_string()
    };
    match crate::config::is_loopback_base_url(url) && why.contains("refused") {
        true => format!("no model server is reachable at {host}: {why}"),
        false => format!("can't reach {host}: {why}"),
    }
}

/// Whether a response contains the API key. Providers sometimes include it, usually in an error
/// message, and it must never be stored. This protects against mistakes. It cannot stop a malicious
/// provider, which already has the key and could encode it. The parsed fields are checked, in which
/// chunks have been joined, and the body or each event of a stream after decoding escapes. A key
/// contains no characters that JSON escapes. A truncated response may end in the middle of the key.
pub(super) fn reply_contains_key(reply: &ModelReply, key: &str) -> bool {
    fn any(v: &Value, f: &dyn Fn(&str) -> bool) -> bool {
        match v {
            Value::String(s) => f(s),
            Value::Array(l) => l.iter().any(|v| any(v, f)),
            Value::Object(m) => m.iter().any(|(k, v)| f(k) || any(v, f)),
            _ => false,
        }
    }
    /// Like `any`, without the names of fields and types, which are never cut off.
    fn any_content(v: &Value, f: &dyn Fn(&str) -> bool) -> bool {
        match v {
            Value::String(s) => f(s),
            Value::Array(l) => l.iter().any(|v| any_content(v, f)),
            Value::Object(m) => m.iter().any(|(k, v)| k != "type" && any_content(v, f)),
            _ => false,
        }
    }
    let filter = RefCell::new(KeyFilter::new(key));
    let contains = |s: &str| filter.borrow_mut().check(s).is_none();
    // Only received content can end in a part of the key. Names of fields and Skein's own messages
    // can resemble the beginning of a key that consists of words.
    let is_cut = reply.status != ReplyStatus::Completed;
    let ends_in_it = |s: &str| {
        let end = filter.borrow_mut().check(s);
        is_cut && end.is_some_and(|end| end < s.len())
    };
    let decoded = |s: &str| {
        serde_json::from_str(s).is_ok_and(|v| any(&v, &contains) || any_content(&v, &ends_in_it))
    };
    let lines = reply.raw.lines();
    let mut events = lines.filter_map(|l| l.trim().strip_prefix("data:"));
    // The reasoning is displayed as one text, although it can consist of several items.
    of_items(&reply.items).is_some_and(|r| contains(&r.text) || ends_in_it(&r.text))
        || serde_json::to_value(reply).map_or(true, |v| any(&v, &contains))
        || ends_in_it(&reply.text)
        || ends_in_it(&reply.raw)
        || reply
            .items
            .iter()
            .any(|item| any_content(item, &ends_in_it))
        || (reply.raw.contains('\\') && decoded(&reply.raw))
        || events.any(|e| (is_cut || e.contains('\\')) && decoded(e))
}

/// Read a response to its end, or a stream until `[DONE]`. Data received before an error is kept.
pub(super) fn read_reply(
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

/// The tool calls of a response. A repeated ID or anything that is not a function call is an error.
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

// Preserve the decimal number as sent. Conversion to f64 could turn an amount with more than 12
// decimal places into one that appears exact.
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::money::BillingOutcome;

    #[test]
    fn reply_contains_key_detects_unicode_escaped_key_in_object_key_and_value() {
        let key = "sk-test-12345678";
        let mut reply = ModelReply::without_reply(
            ReplyStatus::Completed,
            BillingOutcome::NotMetered,
            String::new(),
        );
        reply.error = None;
        reply.raw = r#"{"\u0073k-test-12345678":"invalid"}"#.to_string();
        assert!(reply_contains_key(&reply, key));

        reply.raw = "data: {\"error\":\"\\u0073k-test-12345678\"}\n".to_string();
        assert!(reply_contains_key(&reply, key));

        reply.raw = "{\"ok\":true}".to_string();
        assert!(!reply_contains_key(&reply, key));

        // An interrupted response whose reasoning ends within the key.
        reply.items =
            vec![serde_json::json!({"type": "reasoning_content", "text": "It is sk-test-12"})];
        assert!(!reply_contains_key(&reply, key));
        reply.status = ReplyStatus::Incomplete;
        assert!(reply_contains_key(&reply, key));

        // A complete response, with the key divided by white space or between two items.
        reply.status = ReplyStatus::Completed;
        reply.items.clear();
        reply.text = "It is sk-test-\n\n12345678.".to_string();
        assert!(reply_contains_key(&reply, key));
        reply.text = "It is sk-test-\n\n1234567.".to_string();
        assert!(!reply_contains_key(&reply, key));
        let part = |text: &str| serde_json::json!({"type": "reasoning.text", "text": text});
        reply.items = vec![part("It is sk-test-"), part("12345678.")];
        assert!(reply_contains_key(&reply, key));
    }

    #[test]
    fn keys_that_resemble_field_names_do_not_discard_responses() {
        let billing = BillingOutcome::NotMetered;
        for key in [
            "text-generation-webui",
            "error-free-local",
            "status-key",
            "type-key",
        ] {
            let not_sent = "nothing was sent: no model server is reachable".to_string();
            let reply = ModelReply::without_reply(ReplyStatus::NotSent, billing.clone(), not_sent);
            assert!(!reply_contains_key(&reply, key), "{key}");

            let interrupted = |text: &str| {
                let mut reply = ModelReply::without_reply(
                    ReplyStatus::Incomplete,
                    billing.clone(),
                    "the response was interrupted".to_string(),
                );
                let detail = serde_json::json!({"type": "reasoning.text", "text": text});
                let event = serde_json::json!({"choices": [{"delta":
                    {"content": text, "reasoning_details": [detail]}}]});
                reply.raw = format!("data: {event}\n\n");
                reply.text = text.to_string();
                reply.items = vec![detail];
                reply
            };
            let useful = interrupted("A useful partial answer");
            assert!(!reply_contains_key(&useful, key), "{key}");
            for part in [key, &key[..6]] {
                let reply = interrupted(&format!("It is {part}"));
                assert!(reply_contains_key(&reply, key), "{part}");
            }
        }
    }
}
