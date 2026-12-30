//! The reasoning that providers return with a response, for display.
//!
//! Providers return three different things: the reasoning itself, a summary written by another
//! model, or data that only the provider can read. The kind is taken from what the provider
//! declares, never from the text or from token counts.

use super::chat::THOUGHT;
use super::Api;
use serde::Serialize;
use serde_json::{json, Value};
use std::borrow::Cow;

/// What a provider returned.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ReasoningKind {
    /// The reasoning as the model wrote it, according to the provider.
    Text,
    /// A summary of the reasoning.
    Summary,
    /// Data without readable text.
    Encrypted,
}

impl ReasoningKind {
    pub fn name(self) -> &'static str {
        match self {
            Self::Text => "text",
            Self::Summary => "summary",
            Self::Encrypted => "encrypted",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        [Self::Text, Self::Summary, Self::Encrypted]
            .into_iter()
            .find(|kind| kind.name() == name)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Reasoning<'a> {
    pub kind: ReasoningKind,
    /// Empty if the reasoning is encrypted.
    #[serde(skip_serializing_if = "str::is_empty")]
    pub text: Cow<'a, str>,
}

/// The type of the item that keeps the reasoning of an interrupted response for display. Such a
/// response is never sent to a model, and no provider uses this type.
const INTERRUPTED: &str = "interrupted_reasoning";

/// The kind and text of one entry of OpenRouter's `reasoning_details`.
fn detail(item: &Value) -> Option<(ReasoningKind, &str)> {
    // Anthropic and Google return summaries, which OpenRouter passes on as text.
    let is_summarized = item["format"]
        .as_str()
        .is_some_and(|f| f.starts_with("anthropic-") || f.starts_with("google-"));
    match item["type"].as_str()? {
        "reasoning.text" if !is_summarized => {
            Some((ReasoningKind::Text, item["text"].as_str().unwrap_or("")))
        }
        "reasoning.text" => Some((ReasoningKind::Summary, item["text"].as_str().unwrap_or(""))),
        "reasoning.summary" => Some((
            ReasoningKind::Summary,
            item["summary"].as_str().unwrap_or(""),
        )),
        "reasoning.encrypted" => Some((ReasoningKind::Encrypted, "")),
        _ => None,
    }
}

/// The kind and text of the parts of one recorded item.
fn parts(item: &Value) -> Vec<(ReasoningKind, &str)> {
    let texts = |key: &str, kind| {
        item[key]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(move |part| Some((kind, part["text"].as_str()?)))
    };
    match item["type"].as_str() {
        // An output item of the Responses API.
        Some("reasoning") => {
            let mut all = vec![(ReasoningKind::Encrypted, "")];
            all.extend(texts("summary", ReasoningKind::Summary));
            all.extend(texts("content", ReasoningKind::Text));
            all
        }
        Some(THOUGHT) => vec![(ReasoningKind::Text, item["text"].as_str().unwrap_or(""))],
        // Claude Code. Current Claude models return a summary or an empty block.
        Some("thinking") => vec![
            (ReasoningKind::Encrypted, ""),
            (
                ReasoningKind::Summary,
                item["thinking"].as_str().unwrap_or(""),
            ),
        ],
        Some(INTERRUPTED) => {
            let kind = item["kind"].as_str().and_then(ReasoningKind::from_name);
            let text = item["text"].as_str().unwrap_or("");
            kind.map(|kind| (kind, text)).into_iter().collect()
        }
        Some("redacted_thinking") => vec![(ReasoningKind::Encrypted, "")],
        _ => detail(item).into_iter().collect(),
    }
}

/// The reasoning in the recorded items of a reply. `None` if the provider returned none. The
/// reasoning itself takes precedence over a summary. Encrypted data is reported only if there is
/// nothing to read.
pub fn of_items(items: &[Value]) -> Option<Reasoning<'_>> {
    // Some providers send the same text a second time in a different field.
    let has_details = items
        .iter()
        .filter_map(detail)
        .any(|(_, text)| !text.trim().is_empty());
    let all: Vec<_> = items
        .iter()
        .filter(|item| !(has_details && item["type"] == THOUGHT))
        .flat_map(parts)
        .collect();
    let readable = |wanted: ReasoningKind| {
        let texts: Vec<&str> = all
            .iter()
            .filter(|(kind, text)| *kind == wanted && !text.trim().is_empty())
            .map(|(_, text)| *text)
            .collect();
        let text = match texts[..] {
            [] => return None,
            [one] => Cow::Borrowed(one),
            _ => Cow::Owned(texts.join("\n\n")),
        };
        Some(Reasoning { kind: wanted, text })
    };
    readable(ReasoningKind::Text)
        .or_else(|| readable(ReasoningKind::Summary))
        .or_else(|| {
            let is_encrypted = all
                .iter()
                .any(|(kind, _)| *kind == ReasoningKind::Encrypted);
            is_encrypted.then_some(Reasoning {
                kind: ReasoningKind::Encrypted,
                text: Cow::Borrowed(""),
            })
        })
}

/// Collects the readable reasoning of a response while it is received.
#[derive(Default)]
pub struct Stream {
    pub kind: Option<ReasoningKind>,
    pub text: String,
    /// The part of the response to which the last text belongs.
    part: Option<String>,
    has_details: bool,
    /// The last format given for a detail. Later pieces may omit it.
    format: Value,
}

impl Stream {
    /// The first `length` bytes of the reasoning as an item of an interrupted reply.
    pub fn interrupted(&self, length: usize) -> Option<Value> {
        let text = self.text.get(..length).filter(|t| !t.trim().is_empty())?;
        Some(json!({"type": INTERRUPTED, "kind": self.kind?.name(), "text": text}))
    }

    /// Whether a line may contain reasoning, before it is parsed.
    pub fn may_contain(api: Api, data: &str) -> bool {
        match api {
            Api::Chat => data.contains("\"reasoning"),
            Api::Responses => data.contains("response.reasoning"),
            Api::ClaudeCode => data.contains("thinking_delta"),
        }
    }

    /// Add the reasoning of one stream event.
    pub fn read(&mut self, api: Api, event: &Value) {
        match api {
            Api::Chat => {
                let delta = &event["choices"][0]["delta"];
                for item in delta["reasoning_details"].as_array().into_iter().flatten() {
                    let mut item = item.clone();
                    if item["format"].is_string() {
                        self.format = item["format"].clone();
                    } else if item.is_object() {
                        item["format"] = self.format.clone();
                    }
                    if let Some((kind, text)) = detail(&item) {
                        self.has_details |= !text.trim().is_empty();
                        self.add(kind, format!("{}{}", item["type"], item["index"]), text);
                    }
                }
                if !self.has_details {
                    let text = delta[THOUGHT].as_str().unwrap_or("");
                    self.add(ReasoningKind::Text, String::new(), text);
                }
            }
            Api::Responses => {
                let kind = match event["type"].as_str() {
                    Some("response.reasoning_summary_text.delta") => ReasoningKind::Summary,
                    Some("response.reasoning_text.delta") => ReasoningKind::Text,
                    _ => return,
                };
                let part = format!(
                    "{}/{}/{}",
                    event["output_index"], event["summary_index"], event["content_index"]
                );
                self.add(kind, part, event["delta"].as_str().unwrap_or(""));
            }
            Api::ClaudeCode => {
                let text = event["delta"]["thinking"].as_str().unwrap_or("");
                self.add(ReasoningKind::Summary, event["index"].to_string(), text);
            }
        }
    }

    /// Text of a different kind than the first is omitted here. The recorded reply contains it.
    /// White space alone is not reasoning, so nothing is reported until other text arrives.
    fn add(&mut self, kind: ReasoningKind, part: String, text: &str) {
        if text.is_empty()
            || self.text.is_empty() && text.trim().is_empty()
            || kind == ReasoningKind::Encrypted
            || *self.kind.get_or_insert(kind) != kind
        {
            return;
        }
        let is_new = self.part.as_ref() != Some(&part);
        if is_new && !self.text.is_empty() {
            self.text.push_str("\n\n");
        }
        self.part = Some(part);
        self.text.push_str(text);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn of(items: Value) -> Option<(ReasoningKind, String)> {
        of_items(items.as_array().unwrap()).map(|r| (r.kind, r.text.into_owned()))
    }

    #[test]
    fn kind_follows_the_declaration_of_the_provider() {
        let text = |t: &str| (ReasoningKind::Text, t.to_string());
        let summary = |t: &str| (ReasoningKind::Summary, t.to_string());
        let encrypted = Some((ReasoningKind::Encrypted, String::new()));
        let cases = [
            (json!([]), None),
            (json!([{"type": "message", "content": []}]), None),
            // DeepSeek and Mistral through OpenRouter, and DeepSeek itself.
            (
                json!([{"type": "reasoning.text", "text": "a", "format": "unknown"}]),
                Some(text("a")),
            ),
            (json!([{"type": THOUGHT, "text": "a"}]), Some(text("a"))),
            (
                json!([{"type": "reasoning.text", "text": "a"}, {"type": THOUGHT, "text": "a"}]),
                Some(text("a")),
            ),
            // Gemini and Claude through OpenRouter.
            (
                json!([{"type": "reasoning.text", "text": "a", "format": "google-gemini-v1"},
                    {"type": "reasoning.encrypted", "data": "x"}]),
                Some(summary("a")),
            ),
            (
                json!([{"type": "reasoning.text", "text": "a", "format": "anthropic-claude-v1"}]),
                Some(summary("a")),
            ),
            (
                json!([{"type": "reasoning.encrypted", "data": "secret"}]),
                encrypted.clone(),
            ),
            // Readable text beside encrypted data.
            (
                json!([{"type": "reasoning.encrypted", "data": "x"}, {"type": THOUGHT, "text": "a"}]),
                Some(text("a")),
            ),
            // The Responses API.
            (
                json!([{"type": "reasoning", "encrypted_content": "x",
                    "summary": [{"type": "summary_text", "text": "a"}, {"type": "summary_text", "text": "b"}]}]),
                Some(summary("a\n\nb")),
            ),
            (
                json!([{"type": "reasoning", "summary": [], "encrypted_content": "x"}]),
                encrypted.clone(),
            ),
            // Claude Code.
            (
                json!([{"type": "thinking", "thinking": "a"}]),
                Some(summary("a")),
            ),
            (json!([{"type": "thinking", "thinking": ""}]), encrypted),
        ];
        for (items, wanted) in cases {
            assert_eq!(of(items.clone()), wanted, "{items}");
        }
    }

    #[test]
    fn streamed_text_equals_the_recorded_text() {
        let mut chat = Stream::default();
        for piece in ["one", " two"] {
            chat.read(
                Api::Chat,
                &json!({"choices": [{"delta": {"reasoning_content": piece, "reasoning_details":
                    [{"type": "reasoning.text", "index": 0, "text": piece}]}}]}),
            );
        }
        assert_eq!(
            (chat.kind, chat.text.as_str()),
            (Some(ReasoningKind::Text), "one two")
        );

        // Only the first piece names the format.
        let mut summary = Stream::default();
        for (format, piece) in [(json!("google-gemini-v1"), "one"), (Value::Null, " two")] {
            summary.read(
                Api::Chat,
                &json!({"choices": [{"delta": {"reasoning_details":
                    [{"type": "reasoning.text", "index": 0, "text": piece, "format": format}]}}]}),
            );
        }
        assert_eq!(
            (summary.kind, summary.text.as_str()),
            (Some(ReasoningKind::Summary), "one two")
        );

        // White space alone is not reasoning.
        let mut blank = Stream::default();
        let mut read = |piece: &str| {
            blank.read(
                Api::Chat,
                &json!({"choices": [{"delta": {THOUGHT: piece}}]}),
            );
            (blank.kind, blank.text.clone())
        };
        assert_eq!(read("\n\n"), (None, String::new()));
        assert_eq!(read("a "), (Some(ReasoningKind::Text), "a ".to_string()));

        let mut responses = Stream::default();
        for (part, piece) in [(0, "a"), (0, "b"), (1, "c")] {
            responses.read(
                Api::Responses,
                &json!({"type": "response.reasoning_summary_text.delta", "output_index": 0,
                    "summary_index": part, "delta": piece}),
            );
        }
        assert_eq!(
            (responses.kind, responses.text.as_str()),
            (Some(ReasoningKind::Summary), "ab\n\nc")
        );
    }
}
