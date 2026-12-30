//! The OpenAI Responses API as available with a ChatGPT subscription: streaming only, without
//! storage by the provider, and with the complete history in every request.

use super::chatgpt_auth;
use super::http::{get_json, keep_first, optional_str, parse_tool_calls_value, reply_object};
use super::models::{chatgpt_models, OfferedModel};
use super::reasoning::Stream;
use super::{Api, ModelReply, ReplyStatus};
use crate::config::{day, is_loopback_base_url, RouteConfig};
use crate::journal::Turn;
use crate::money::BillingOutcome;
use serde_json::{json, Value};
use std::path::Path;
use std::time::Duration;

/// The only address to which a ChatGPT subscription token may be sent.
pub const PLAN_BASE_URL: &str = "https://api.openai.com/v1";

/// The route file for a ChatGPT subscription model.
pub fn route_template(model: &str, credential_file: &Path, credits_blocked_on: &str) -> Value {
    json!({"base_url": PLAN_BASE_URL, "model": model, "billing": "subscription",
        "stream": true, "credential_file": credential_file,
        "credits_blocked_on": credits_blocked_on})
}

/// Reject settings that this subscription API does not support.
pub fn validate_subscription_route(route: &RouteConfig) -> Result<(), String> {
    if route.base_url.trim_end_matches('/') != PLAN_BASE_URL
        && !is_loopback_base_url(&route.base_url)
    {
        return Err(format!("a subscription route must use {PLAN_BASE_URL}"));
    }
    if route.credential_file.is_none() {
        return Err("a subscription route requires route.credential_file".to_string());
    }
    if route.credits_blocked_on.as_deref().and_then(day).is_none() {
        return Err(
            "you haven't confirmed yet that this subscription can't incur additional charges; run skein config"
                .to_string(),
        );
    }
    route.validate_effort()?;
    route.reject_settings_without_effect()?;
    if !route.stream {
        return Err("a subscription route requires route.stream: true".to_string());
    }
    Ok(())
}

/// With a subscription, this API accepts function tools only within a namespace.
const NAMESPACE: &str = "skein";

/// The models that ChatGPT offers for the user's subscription. No message is sent to a model. An
/// expired sign-in is renewed first.
pub fn offered_models(base_url: &str, sign_in: &str) -> Result<Vec<OfferedModel>, String> {
    // Checked before the sign-in is read.
    let token_url = chatgpt_auth::token_url(base_url)?;
    let needed_for = Duration::from_secs(60);
    let token = match chatgpt_auth::read_token(sign_in, needed_for)? {
        Some(token) => token,
        None => chatgpt_auth::renew(sign_in, &token_url, needed_for).token?,
    };
    let url = format!("{}/models", base_url.trim_end_matches('/'));
    let reply = get_json(&url, Some(&token))?.ok_or(format!("{url} was not found"))?;
    chatgpt_models(&reply)
}

/// The request body without its input. `tools` uses the chat completions format.
pub fn params(route: &RouteConfig, tools: &[Value]) -> Value {
    // Without this setting, the reasoning is returned only in encrypted form.
    let mut params = json!({"model": route.model, "store": false, "stream": true,
        "reasoning": {"summary": "auto"}});
    if let Some(effort) = &route.reasoning_effort {
        params["reasoning"]["effort"] = json!(effort);
    }
    if !tools.is_empty() {
        let functions: Vec<Value> = tools
            .iter()
            .map(|tool| {
                let mut function = tool["function"].clone();
                function["type"] = json!("function");
                function
            })
            .collect();
        params["tools"] = json!([{"type": "namespace", "name": NAMESPACE,
            "description": crate::prompts::tools::RESPONSES_TOOLS_NAMESPACE_DESCRIPTION, "tools": functions}]);
    }
    params
}

fn message(role: &str, text: &str) -> Value {
    json!({"type": "message", "role": role, "content": text})
}

/// Convert the history to input items. A response, including its reasoning, is returned unchanged,
/// but only to the model that generated it. Other models receive its text and tool calls.
pub fn input(system: Option<&str>, model: &Value, turns: &[Turn]) -> Vec<Value> {
    // Newer models cache developer messages but not `instructions`.
    let mut out: Vec<Value> = system
        .filter(|s| !s.is_empty())
        .map(|s| message("developer", s))
        .into_iter()
        .collect();
    for turn in turns {
        match turn {
            Turn::User(text, []) => out.push(message("user", text)),
            Turn::User(text, pictures) => {
                let words = |t: &str| json!({"type": "input_text", "text": t});
                let shown = pictures.iter().flat_map(|p| {
                    [
                        words(&p.label()),
                        json!({"type": "input_image", "image_url": p.url()}),
                    ]
                });
                let all: Vec<Value> = shown.chain([words(text)]).collect();
                out.push(json!({"type": "message", "role": "user", "content": all}));
            }
            Turn::Reply(r, Some(asked))
                if asked.api == Api::Responses
                    && !r.items.is_empty()
                    && r.response_model.as_deref() == model.as_str() =>
            {
                out.extend(r.items.iter().cloned())
            }
            Turn::Reply(r, _) => {
                if !r.text.is_empty() {
                    out.push(message("assistant", &r.text));
                }
                out.extend(r.tool_calls.iter().map(|c| {
                    json!({"type": "function_call", "call_id": c.id, "namespace": NAMESPACE,
                        "name": c.function.name, "arguments": c.function.arguments})
                }));
            }
            Turn::Answer(call, content) => out.push(
                json!({"type": "function_call_output", "call_id": call.id, "output": content}),
            ),
        }
    }
    out
}

/// Parse a complete stream. Only `response.completed` indicates success, and later events must not
/// contradict it. If the stream has no final event, the result is unknown. A connection error after
/// the final event is ignored.
pub fn parse(raw: &str, cut: Option<String>) -> ModelReply {
    let mut reply = ModelReply::without_reply(
        ReplyStatus::Incomplete,
        BillingOutcome::NotMetered,
        cut.unwrap_or_else(|| "the stream ended without a final event".to_string()),
    );
    let (mut partial, mut items) = (String::new(), Vec::new());
    for data in raw
        .lines()
        .filter_map(|l| l.trim().strip_prefix("data:"))
        .map(str::trim)
    {
        if data == "[DONE]" {
            continue;
        }
        let taken = match reply_object(data) {
            Err(_) if reply.status == ReplyStatus::Completed => continue,
            Err(e) => Err(e),
            Ok(ev) => event(&ev, &mut reply, &mut partial, &mut items),
        };
        if let Err(e) = taken {
            reply.status = ReplyStatus::Failed;
            reply.error = Some(e);
            break;
        }
    }
    if reply.status != ReplyStatus::Completed {
        // Kept for the journal only. It is not included in later requests.
        reply.text = partial;
        reply.items.clear();
        let mut reasoning = Stream::default();
        for data in raw.lines().filter_map(|l| l.trim().strip_prefix("data:")) {
            if Stream::may_contain(Api::Responses, data) {
                if let Ok(event) = serde_json::from_str(data) {
                    reasoning.read(Api::Responses, &event);
                }
            }
        }
        reply
            .items
            .extend(reasoning.interrupted(reasoning.text.len()));
        reply.tool_calls.clear();
    }
    reply
}

/// Apply one stream event to the reply. An invalid event fails the response.
fn event(
    ev: &Value,
    reply: &mut ModelReply,
    partial: &mut String,
    items: &mut Vec<Value>,
) -> Result<(), String> {
    let response = &ev["response"];
    keep_first(&mut reply.response_model, &response["model"], "model")?;
    keep_first(&mut reply.response_id, &response["id"], "response id")?;
    // The last value is used. The tier is not recorded, because subscriptions always report
    // `default`.
    if let Some(effort) = response["reasoning"]["effort"].as_str() {
        reply.response_effort = Some(effort.to_string());
    }
    let usage = &response["usage"];
    if usage.is_object() {
        reply.prompt_tokens = usage["input_tokens"].as_u64();
        reply.cached_tokens = usage["input_tokens_details"]["cached_tokens"].as_u64();
        reply.cache_write_tokens = usage["input_tokens_details"]["cache_write_tokens"].as_u64();
        reply.completion_tokens = usage["output_tokens"].as_u64();
        reply.reasoning_tokens = usage["output_tokens_details"]["reasoning_tokens"].as_u64();
    }
    match ev["type"].as_str() {
        Some("response.output_text.delta") => {
            partial.push_str(optional_str(&ev["delta"], "text delta")?)
        }
        Some("response.output_item.done") if reply.status == ReplyStatus::Completed => {
            return Err("invalid response: an item followed the final event".to_string())
        }
        Some("response.output_item.done") => items.push(ev["item"].clone()),
        Some("response.failed") => return Err(explain(&response["error"])),
        Some("response.incomplete") => {
            let why = response["incomplete_details"]["reason"]
                .as_str()
                .unwrap_or("no reason given");
            return Err(format!("the response was truncated: {why}"));
        }
        Some("error") => {
            return Err(explain(if ev["error"].is_object() {
                &ev["error"]
            } else {
                ev
            }))
        }
        Some("response.completed") => {
            if reply.status == ReplyStatus::Completed {
                return Err("invalid response: it contains two final events".to_string());
            }
            // The items are sent twice, as separate events and in the final event. Both must be
            // valid.
            take_output(reply, std::mem::take(items))?;
            if let Some(all) = response["output"].as_array().filter(|a| !a.is_empty()) {
                take_output(reply, all.clone())?;
            }
            if reply.text.is_empty() && reply.tool_calls.is_empty() {
                return Err("the response was empty".to_string());
            }
            reply.status = ReplyStatus::Completed;
            reply.error = None;
        }
        Some(_) => {}
        None => return Err("invalid response: an event has no type".to_string()),
    }
    Ok(())
}

/// Collect the text and tool calls of the final output items, and keep the items for the next
/// request to the same model.
fn take_output(reply: &mut ModelReply, output: Vec<Value>) -> Result<(), String> {
    let (mut texts, mut calls) = (Vec::new(), Vec::new());
    for item in &output {
        match item["type"].as_str() {
            Some("reasoning") => {}
            Some("message") => {
                let mut text = String::new();
                for part in item["content"]
                    .as_array()
                    .ok_or("invalid response: a message has no content")?
                {
                    text += match part["type"].as_str() {
                        Some("output_text") => optional_str(&part["text"], "text")?,
                        Some("refusal") => optional_str(&part["refusal"], "refusal")?,
                        other => return Err(format!("unsupported message content {other:?}")),
                    };
                }
                texts.push(text);
            }
            Some("function_call") => {
                if !matches!(
                    optional_str(&item["namespace"], "namespace")?,
                    "" | NAMESPACE
                ) {
                    return Err(format!(
                        "invalid tool call: unknown namespace {}",
                        item["namespace"]
                    ));
                }
                calls.push(json!({"id": item["call_id"], "type": "function",
                    "function": {"name": item["name"], "arguments": item["arguments"]}}));
            }
            other => return Err(format!("unsupported output item {other:?}")),
        }
    }
    reply.tool_calls = parse_tool_calls_value(Some(&Value::Array(calls)))?;
    reply.text = texts.join("\n\n");
    reply.items = output;
    Ok(())
}

/// Explain a rejected request and what the user can do, based on the response body.
pub fn explain_http(status: u16, raw: &str) -> String {
    let body: Value = serde_json::from_str(raw).unwrap_or(Value::Null);
    if body["error"].is_object() {
        return explain(&body["error"]);
    }
    let detail = body["detail"].as_str().unwrap_or(raw);
    let detail: String = detail.chars().take(400).collect();
    match status {
        401 | 403 => format!("{SIGN_IN}: {detail}"),
        503 => format!("{TEMPORARY}: {detail}"),
        _ => detail,
    }
}

/// The action for a rejected sign-in or a missing permission.
const SIGN_IN: &str =
    "OpenAI rejected the sign-in or its permissions; sign in again with: skein login chatgpt, and \
                       allow use of the subscription";
const TEMPORARY: &str =
    "OpenAI was unable to check the subscription. This is a temporary error and doesn't mean that a limit was \
                         reached. You can try again";

/// The reason for a failed response, with an action that the user can take when there is one.
fn explain(error: &Value) -> String {
    let code = error["code"].as_str().unwrap_or("no code");
    let text: String = error["message"]
        .as_str()
        .unwrap_or("")
        .chars()
        .take(400)
        .collect();
    let hint = match code {
        "subscription_sharing_usage_limit_exceeded" => {
            "a subscription, workspace or app limit was reached; OpenAI doesn't specify which. \
             See https://chatgpt.com/settings/usage"
        }
        "subscription_sharing_usage_unavailable" | "subscription_sharing_user_unavailable" => {
            TEMPORARY
        }
        "subscription_sharing_user_not_eligible" => "this account can't use its subscription here",
        "subscription_sharing_invalid_user"
        | "chatpass_v2_scope_not_authorized"
        | "chatpass_v2_invalid_authorization_context" => SIGN_IN,
        "subscription_sharing_unsupported_capability"
        | "subscription_sharing_route_not_supported" => {
            "Skein sent a request that this route doesn't support; retrying won't help"
        }
        _ => return format!("provider error {code}: {text}"),
    };
    match error["param"].as_str() {
        Some(p) => format!("{hint} [{code}, {p}]: {text}"),
        None => format!("{hint} [{code}]: {text}"),
    }
}
