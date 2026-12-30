//! Read-only access to threads created before journal format 2 (`thread.hlog`). They can be viewed
//! and exported, but not continued.

use crate::durability::{hex_encode, verify_blob_readonly};
use crate::frame::{self, Layout, Tail};
use serde_json::{json, Value};
use std::fs;
use std::path::Path;

const FILE: &str = "thread.hlog";
/// The record types that a format 1 journal can contain.
const KINDS: [&str; 7] = [
    "user_message",
    "assistant_message",
    "dispatch_intent",
    "dispatch_receipt",
    "dispatch_error",
    "tool_intent",
    "tool_receipt",
];

// Field validators for `LAYOUT`. `partial` is true for the last field of a frame that the end of
// the file cut off, where a prefix of a valid value is accepted.
fn name(t: &str, _partial: bool) -> bool {
    !t.is_empty()
}
fn kind(t: &str, partial: bool) -> bool {
    KINDS
        .iter()
        .any(|k| if partial { k.starts_with(t) } else { *k == t })
}
fn blob(t: &str, partial: bool) -> bool {
    // `-` records that the payload follows inline. Otherwise the field is the SHA-256 digest of a
    // separate blob file.
    t == "-"
        || (t.bytes().all(|b| b.is_ascii_hexdigit())
            && (t.len() == 64 || (partial && t.len() < 64)))
}
fn number(t: &str, _partial: bool) -> bool {
    !t.is_empty() && t.bytes().all(|b| b.is_ascii_digit())
}

/// Metadata fields: operation ID, type, intent ID, blob hash and blob length.
const LAYOUT: Layout = Layout {
    magic: "HLOG1",
    meta: &[name, kind, name, blob, number],
};

pub fn exists(dir: &Path) -> bool {
    dir.join(FILE).exists()
}

/// All intact events with their content, and the state of the end of the log.
pub fn read(dir: &Path) -> Result<(Vec<Value>, Tail), String> {
    let raw = fs::read(dir.join(FILE)).map_err(|error| format!("read {FILE}: {error}"))?;
    let (frames, tail) = frame::parse(&LAYOUT, &raw);
    let mut events = Vec::with_capacity(frames.len());
    for frame in frames {
        let bytes = if frame.meta[3] == "-" {
            frame.payload.to_vec()
        } else {
            let length = frame.meta[4]
                .parse()
                .map_err(|_| "bad blob length".to_string())?;
            verify_blob_readonly(dir, frame.meta[3], length)
                .map_err(|error| format!("refused_dangling_blob (seq={}): {error}", frame.seq))?
        };
        // Messages are plain text. All other types are JSON objects.
        let payload = match String::from_utf8(bytes) {
            Err(error) => json!({"not_utf8_hex": hex_encode(error.as_bytes())}),
            Ok(text) if frame.meta[1].ends_with("_message") => Value::String(text),
            Ok(text) => serde_json::from_str(&text).unwrap_or(Value::String(text)),
        };
        events.push(json!({
            "seq": frame.seq,
            "op_id": frame.meta[0],
            "kind": frame.meta[1],
            "intent_id": (frame.meta[2] != "-").then_some(frame.meta[2]),
            "payload": payload,
        }));
    }
    Ok((events, tail))
}
