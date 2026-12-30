//! Persistent interactive clarification (`ask_user`) and structured answer formatting.
//!
//! Clarification questions (`AskKind::Choice`) allow a model to pause a turn and ask the user to
//! choose between concrete options or supply free-text guidance without terminating the thread or
//! running a daemon. Permission requests (`AskKind::Permission`) are strictly separate: `ask_user`
//! can never create a permission request, and permission requests never accept free text or
//! inferred consent.

use crate::journal::{AskKind, OpenAsk, Record};
use serde::Deserialize;
use serde_json::{json, Value};
use skein_shared::text::single_line;

/// The name of the tool that a model calls to ask the user a question.
pub const NAME: &str = "ask_user";

/// The longest title, in characters. A longer title is truncated.
const MAX_TITLE_CHARS: usize = 240;
/// The maximum number of facts in one question.
const MAX_FACTS: usize = 8;
/// The maximum number of choices in one question.
const MAX_CHOICES: usize = 6;
/// The longest fact value or choice description, in characters. A longer value is truncated.
const MAX_FIELD_CHARS: usize = 400;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct AskArguments {
    title: String,
    #[serde(default)]
    facts: Vec<FactArg>,
    #[serde(default)]
    choices: Vec<ChoiceArg>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct FactArg {
    label: String,
    value: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ChoiceArg {
    label: String,
    #[serde(default)]
    description: String,
}

/// JSON tool definition offered to interactive lead threads when clarification is enabled.
pub fn tool_schema() -> Value {
    json!({
        "type": "function",
        "function": {
            "name": NAME,
            "description": crate::prompts::tools::ASK_USER_TOOL_DESCRIPTION,
            "parameters": {
                "type": "object",
                "additionalProperties": false,
                "required": ["title"],
                "properties": {
                    "title": {
                        "type": "string",
                        "description": crate::prompts::tools::ASK_USER_TITLE_DESCRIPTION
                    },
                    "facts": {
                        "type": "array",
                        "maxItems": MAX_FACTS,
                        "description": crate::prompts::tools::ASK_USER_FACTS_DESCRIPTION,
                        "items": {
                            "type": "object",
                            "additionalProperties": false,
                            "required": ["label", "value"],
                            "properties": {
                                "label": { "type": "string" },
                                "value": { "type": "string" }
                            }
                        }
                    },
                    "choices": {
                        "type": "array",
                        "maxItems": MAX_CHOICES,
                        "description": crate::prompts::tools::ASK_USER_CHOICES_DESCRIPTION,
                        "items": {
                            "type": "object",
                            "additionalProperties": false,
                            "required": ["label"],
                            "properties": {
                                "label": { "type": "string" },
                                "description": { "type": "string" }
                            }
                        }
                    }
                }
            }
        }
    })
}

/// Shorten text to one line of at most `max_chars` characters, ending in an ellipsis if it is
/// longer.
fn bounded(text: &str, max_chars: usize) -> String {
    let clean = single_line(text);
    let mut out = String::new();
    for (count, ch) in clean.chars().enumerate() {
        if count >= max_chars {
            out.push('…');
            break;
        }
        out.push(ch);
    }
    out
}

/// Validate and normalize `ask_user` arguments into a `Record::Ask`.
///
/// Always produces `AskKind::Choice`; a model cannot create a permission request.
pub fn parse_ask_request(
    arguments: &str,
    ask_id: &str,
    tool_intent_id: &str,
) -> Result<Record, String> {
    let parsed: AskArguments = serde_json::from_str(arguments)
        .map_err(|error| format!("invalid_arguments: ask_user: {error}"))?;
    let title = bounded(&parsed.title, MAX_TITLE_CHARS);
    if title.is_empty() {
        return Err("invalid_arguments: ask_user requires a non-empty title".into());
    }
    if parsed.facts.len() > MAX_FACTS {
        return Err(format!(
            "invalid_arguments: ask_user accepts at most {MAX_FACTS} facts"
        ));
    }
    if parsed.choices.len() > MAX_CHOICES {
        return Err(format!(
            "invalid_arguments: ask_user accepts at most {MAX_CHOICES} choices"
        ));
    }
    let mut facts = Vec::with_capacity(parsed.facts.len());
    for fact in parsed.facts {
        let label = bounded(&fact.label, 48);
        let value = bounded(&fact.value, MAX_FIELD_CHARS);
        if label.is_empty() || value.is_empty() {
            return Err(
                "invalid_arguments: ask_user facts require non-empty label and value".into(),
            );
        }
        facts.push((label, value));
    }
    let mut choices = Vec::with_capacity(parsed.choices.len());
    for choice in parsed.choices {
        let label = bounded(&choice.label, 80);
        if label.is_empty() {
            return Err("invalid_arguments: ask_user choices require a non-empty label".into());
        }
        let description = bounded(&choice.description, MAX_FIELD_CHARS);
        choices.push((label, description));
    }
    let waits = if choices.is_empty() {
        "This thread is paused until you reply with your answer. Other threads continue normally."
            .to_string()
    } else {
        "This thread is paused until you pick a numbered option or reply in your own words. Other threads continue normally."
            .to_string()
    };
    Ok(Record::Ask {
        id: ask_id.to_string(),
        ask_kind: AskKind::Choice,
        title,
        facts,
        choices,
        waits,
        tool_intent_id: Some(tool_intent_id.to_string()),
    })
}

/// Format the user's recorded answer as the structured tool result returned to the model.
pub fn format_answer_for_model(open: &OpenAsk, choice: Option<usize>, text: &str) -> String {
    let mut payload = json!({
        "question_id": open.id,
        "kind": match open.kind {
            AskKind::Choice => "choice",
            AskKind::Permission => "permission",
        },
        "text": text,
    });
    if let Some(index) = choice {
        payload["choice_number"] = json!(index + 1);
        if let Some((label, _)) = open.choices.get(index) {
            payload["choice_label"] = json!(label);
        }
    }
    payload.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ask_user_builds_choice_question_and_sanitizes_control_characters() {
        let args = json!({
            "title": "Which output\x1b[31m format?",
            "facts": [{"label": "Target", "value": "docs/report.md"}],
            "choices": [
                {"label": "Markdown", "description": "Keep prose and tables"},
                {"label": "JSON", "description": "Structured fields only"}
            ]
        })
        .to_string();
        let record = parse_ask_request(&args, "q1", "t1").unwrap();
        match record {
            Record::Ask {
                id,
                ask_kind,
                title,
                facts,
                choices,
                tool_intent_id,
                ..
            } => {
                assert_eq!(id, "q1");
                assert_eq!(ask_kind, AskKind::Choice);
                assert!(!title.contains('\x1b'));
                assert_eq!(facts.len(), 1);
                assert_eq!(choices.len(), 2);
                assert_eq!(tool_intent_id.as_deref(), Some("t1"));
            }
            other => panic!("expected Ask record, got {other:?}"),
        }
    }

    #[test]
    fn ask_user_rejects_empty_title_and_excess_choices() {
        assert!(parse_ask_request(r#"{"title":"   "}"#, "q1", "t1").is_err());
        let too_many: Vec<Value> = (0..=MAX_CHOICES)
            .map(|i| json!({"label": format!("Option {i}")}))
            .collect();
        let args = json!({"title": "Pick one", "choices": too_many}).to_string();
        assert!(parse_ask_request(&args, "q1", "t1").is_err());
    }
}
