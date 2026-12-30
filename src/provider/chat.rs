//! OpenAI-compatible Chat Completions request and response handling.
//!
//! Invariants and provider quirks handled here:
//! - Message rendering is byte-exact for `request_sha256` and prompt-cache prefix stability.
//! - Reasoning blocks are returned only when the configured `params["model"]` matches the model
//!   name that produced them (DeepSeek `reasoning_content`, Anthropic contiguous reasoning blocks,
//!   OpenRouter `reasoning_details`).
//! - Metered billing distinguishes provider-reported cost, verified zero cost, BYOK charges, and
//!   unknown cost. Missing or unverified amounts are never coerced to zero.

use super::http::{keep_first, optional_str, parse_tool_calls_value, reply_object};
use super::{ModelReply, ReplyStatus, ToolCall};
use crate::config::{host, RouteConfig};
use crate::journal::{self, ModelRequest, Record, Turn};
use crate::money::{BillingOutcome, PicoUsd};
use crate::picture::Picture;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeMap;

/// Wire message for OpenAI-compatible Chat Completions. Fields are declared in alphabetical order
/// so derived `Serialize` produces byte-identical JSON to `serde_json::Map` (`BTreeMap`) order.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChatMessage {
    /// Text, or a list of text and image parts.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub content: Option<Value>,
    /// The name of the function for a tool result.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Reasoning as plain text, as used by DeepSeek and llama.cpp.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reasoning_content: Option<String>,
    /// The model's reasoning in its original form, for the same model (OpenRouter).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub reasoning_details: Vec<Value>,
    pub role: String,
    /// The ID of the tool call that a tool result answers.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool_call_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool_calls: Option<Vec<ToolCall>>,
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

/// The history as chat messages. The same records always produce the same bytes.
///
/// Reasoning is returned to the model that produced it. Claude binds its reasoning to everything
/// sent before it and rejects it if the prompt, the tools or an output have changed. Claude also
/// does not accept gaps, so all reasoning from before such a change is omitted.
pub fn render(
    base_url: &str,
    system: Option<&str>,
    params: &Value,
    records: &[Record],
) -> Vec<ChatMessage> {
    render_checked(base_url, system, params, records)
        .expect("chat::render called with unsupported prompt_version")
}

/// The history as chat messages, or an error if the recorded prompt version is unsupported.
pub(crate) fn render_checked(
    base_url: &str,
    system: Option<&str>,
    params: &Value,
    records: &[Record],
) -> Result<Vec<ChatMessage>, String> {
    let version = crate::prompts::PromptVersion::from_recorded_params(params)?;
    let turns = journal::sent(records, params)?;
    let of_model = |r: &ModelRequest| r.params["model"] == params["model"];
    let fits = |r: &ModelRequest| {
        r.system.as_deref() == system
            && r.params["tools"] == params["tools"]
            && crate::prompts::PromptVersion::from_recorded_params(&r.params).ok() == Some(version)
    };
    let bound = params["model"]
        .as_str()
        .is_some_and(|m| m.contains("claude"));
    // The DeepSeek API rejects a history with tool calls if `reasoning_content` is missing from any
    // response, including responses from other models. An empty value is accepted.
    let requires_reasoning_field = host(base_url) == "api.deepseek.com";
    let changed = turns
        .iter()
        .rposition(|t| matches!(t, Turn::Reply(_, Some(r)) if bound && of_model(r) && !fits(r)));
    let short = journal::last_shortened(records)
        .filter(|_| bound)
        .and_then(|s| {
            journal::turns_for(&records[..s.0], version)
                .len()
                .checked_sub(1)
        });
    let changed = changed.max(short);
    let system = system
        .filter(|s| !s.is_empty())
        .map(|s| ChatMessage::text("system", s));
    let turns = turns.into_iter().enumerate().map(|(i, turn)| match turn {
        Turn::User(text, pictures) => ChatMessage::user(text.into_owned(), pictures),
        Turn::Reply(m, asked) => {
            let mut message = if m.tool_calls.is_empty() {
                ChatMessage::text("assistant", &m.text)
            } else {
                ChatMessage::assistant_tool_calls(
                    (!m.text.is_empty()).then(|| m.text.clone()),
                    m.tool_calls.clone(),
                )
            };
            let kept = |v: &&Value| {
                v["type"]
                    .as_str()
                    .is_some_and(|t| t.starts_with("reasoning."))
            };
            if asked.is_some_and(of_model) && changed.is_none_or(|c| i > c) {
                message.reasoning_details = m.items.iter().filter(kept).cloned().collect();
                let thought = m
                    .items
                    .iter()
                    .find(|v| message.reasoning_details.is_empty() && v["type"] == THOUGHT);
                message.reasoning_content =
                    thought.and_then(|v| v["text"].as_str()).map(Into::into);
            }
            if requires_reasoning_field {
                message.reasoning_content.get_or_insert_default();
            }
            message
        }
        Turn::Answer(c, content) => ChatMessage::tool_result(&c.id, &c.function.name, content),
    });
    let mut all = Vec::new();
    if let Some(system) = system {
        all.push(system);
    }
    all.extend(turns);
    Ok(all)
}

/// Whether a provider returned a DeepSeek tool call as plain text instead of translating it.
pub fn is_untranslated_call(text: &str) -> bool {
    let last = text.trim_end().lines().last().unwrap_or("");
    text.lines().any(|l| l.starts_with("<｜DSML｜"))
        && last.contains("</｜DSML｜")
        && last.ends_with("calls>")
}

/// The request body without its messages. Identical input always produces identical JSON, because
/// prompt caching requires an identical prefix.
pub(super) fn request_params(route: &RouteConfig, tools: &[Value]) -> Value {
    let mut params = json!({"model": route.model, "stream": route.stream});
    if !tools.is_empty() {
        params["tools"] = json!(tools);
    }
    if route.stream {
        params["stream_options"] = json!({"include_usage": true});
    }
    if let Some(mt) = route.max_tokens {
        params["max_tokens"] = json!(mt);
    }
    if !route.provider_only.is_empty() {
        params["provider"] = json!({"only": route.provider_only, "allow_fallbacks": false});
        // By default, OpenRouter removes the middle of long conversations for models with a small
        // context.
        params["plugins"] = json!([{"id": "context-compression", "enabled": false}]);
    }
    if route.prompt_cache {
        // The provider automatically moves the cache breakpoint to the end of the conversation.
        params["cache_control"] = json!({"type": "ephemeral"});
    }
    if let Some(tier) = &route.service_tier {
        params["service_tier"] = json!(tier);
    }
    if let Some(effort) = &route.reasoning_effort {
        if route.provider_only.is_empty() {
            params["reasoning_effort"] = json!(effort);
        } else {
            params["reasoning"] = json!({"effort": effort});
            // Without this, a provider that does not support a parameter may silently ignore it.
            params["provider"]["require_parameters"] = json!(true);
        }
    }
    for (name, value) in &route.request {
        match (name.as_str(), value.as_object()) {
            ("provider", Some(more)) => {
                for (key, value) in more {
                    params["provider"][key] = value.clone();
                }
            }
            _ => {
                params[name] = value.clone();
                if !route.provider_only.is_empty() {
                    params["provider"]["require_parameters"] = json!(true);
                }
            }
        }
    }
    params
}

/// Extract token counts and the `BillingOutcome` from the `usage` object of an OpenAI-compatible
/// response. The tuple holds the prompt, cached, completion and reasoning token counts, in that
/// order, followed by the billing outcome.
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

    // If the user's own provider key is used, OpenRouter charges a fee and the provider bills the
    // rest.
    let rest = u
        .get("cost_details")
        .and_then(|d| d.get("upstream_inference_cost"))
        .unwrap_or(&Value::Null);
    let whole_cost = |fee: PicoUsd| match u.get("is_byok").unwrap_or(&Value::Null) {
        Value::Bool(true) => fee.checked_add(PicoUsd::from_json_value(rest, false)?),
        Value::Bool(false) => Ok(fee),
        // The response does not always state whose key was used. If it states an upstream cost,
        // even one that cannot be read, the provider may bill it in addition.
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

/// Fields that OpenRouter adds to an error for its own purposes, in addition to the provider's
/// message.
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

/// Extract the message from an error response, including that of the upstream provider if there is
/// one. Responses in an unknown format are returned unchanged.
pub(super) fn provider_error(raw: &str) -> String {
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
        // An HTML error page from a gateway. A one-word title such as "Error" is less informative
        // than the page itself.
        _ => {
            let html = raw.trim_start().starts_with('<');
            let mut title = None;
            if html {
                for tag in ["title", "h1"] {
                    let Some((_, after_open)) = raw.split_once(&format!("<{tag}>")) else {
                        continue;
                    };
                    let Some((named, _)) = after_open.split_once("</") else {
                        continue;
                    };
                    let words: Vec<_> = named.split_whitespace().collect();
                    if words.len() > 1 {
                        title = Some(words.join(" "));
                        break;
                    }
                }
            }
            title.unwrap_or_else(|| raw.to_string())
        }
    }
}

/// The parts of a response, from a JSON object or from the chunks of a stream.
#[derive(Default)]
struct Parts {
    provider: Option<String>,
    model: Option<String>,
    tier: Option<String>,
    id: Option<String>,
    /// The usage object, if the response contained one.
    usage: Option<Value>,
    text: Option<String>,
    tool_calls: Vec<ToolCall>,
    reasoning: Vec<Value>,
    /// Reasoning as plain text, which some providers send in addition.
    thought: String,
    finish: Option<String>,
}

/// Whether a response with this finish reason is complete.
fn ended_well(finish: Option<&str>) -> bool {
    matches!(finish, None | Some("stop" | "tool_calls"))
}

/// A tool call in a stream, identified by its index. Its ID and name are sent once, its arguments
/// in parts.
#[derive(Default)]
struct CallPieces {
    id: Option<String>,
    name: Option<String>,
    arguments: String,
}

impl CallPieces {
    /// Add a piece of a streamed tool call. The ID and name arrive once; the arguments arrive in
    /// parts.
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

/// Combine reasoning pieces with the same index and type. Text, summary and data are appended;
/// other fields take the last value.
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
    /// Read the fields that can occur in any response object. Returns an error if the response
    /// contains one despite status 200.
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

    /// Read a complete response body.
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
            // Once a chunk has reported an error as the finish reason, a later one cannot replace
            // it.
            let finish = optional_str(&choice["finish_reason"], "finish_reason")?;
            if !finish.is_empty() && ended_well(self.finish.as_deref()) {
                self.finish = Some(finish.to_string());
            }
        }
        Ok(false)
    }
}

/// The type of an item that contains reasoning as plain text.
pub const THOUGHT: &str = "reasoning_content";

/// The reason code for the unknown cost of a local response that is not a usable answer.
pub const NO_ANSWER: &str = "local_reply_is_no_answer";

/// The reply from a complete response body or from a stream, with its cost where the response
/// reported one.
pub(super) fn parse_reply(
    raw: &str,
    sse: bool,
    cut: Option<String>,
    local: bool,
    max_sane_picos: Option<PicoUsd>,
) -> ModelReply {
    let mut parts = Parts::default();
    let read = if sse {
        parts.read_sse(raw)
    } else {
        parts.read_json(raw).map(|()| true)
    };
    // Accept a cost only from a response that was received completely.
    let whole = cut.is_none() && (matches!(read, Ok(true)) || (!sse && parts.usage.is_some()));
    let (status, error) = match (cut, read) {
        (Some(e), _) => (ReplyStatus::Incomplete, Some(e)),
        (None, Ok(false)) => (
            ReplyStatus::Incomplete,
            Some("the response ended prematurely".into()),
        ),
        (None, Err(e)) => (ReplyStatus::Failed, Some(e)),
        // Truncated by a limit or a filter. The text is stored in the journal but is not treated as
        // an answer.
        (None, Ok(true)) if !ended_well(parts.finish.as_deref()) => {
            let why = parts.finish.as_deref().unwrap_or_default();
            (
                ReplyStatus::Failed,
                Some(format!("the response was truncated: {why}")),
            )
        }
        (None, Ok(true))
            if parts.text.as_deref().is_none_or(|t| t.trim().is_empty())
                && parts.tool_calls.is_empty() =>
        {
            (ReplyStatus::Failed, Some("the response was empty".into()))
        }
        (None, Ok(true)) => (ReplyStatus::Completed, None),
    };
    if !parts.thought.is_empty() {
        parts
            .reasoning
            .push(json!({"type": THOUGHT, "text": parts.thought}));
    }
    let (prompt_tokens, cached_tokens, completion_tokens, reasoning_tokens, mut billing) =
        parse_usage_and_billing(parts.usage.as_ref(), local, max_sane_picos);
    let named = parts.usage.as_ref().is_some_and(|u| !u["cost"].is_null());
    if local && !named && status != ReplyStatus::Completed {
        // No cost was reported and there is no usable answer. Whether the request was free is
        // determined by the thread.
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
        response_provider: parts.provider,
        response_model: parts.model,
        response_effort: None,
        response_tier: parts.tier,
        response_id: parts.id,
        prompt_tokens,
        cached_tokens,
        cache_write_tokens: parts
            .usage
            .as_ref()
            .and_then(|u| u["prompt_tokens_details"]["cache_write_tokens"].as_u64()),
        completion_tokens,
        reasoning_tokens,
        billing,
        text: parts.text.unwrap_or_default(),
        tool_calls: parts.tool_calls,
        items: parts.reasoning,
        request_id: None,
        again_in: None,
        raw: String::new(),
        error,
    }
}
