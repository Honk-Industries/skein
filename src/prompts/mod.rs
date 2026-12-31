//! Skein-authored model-facing prompts, tool descriptions, dynamic notices, and error text.
//!
//! This subsystem owns only language and rendering. Tool execution, validation, authorization,
//! networking, and persistence remain in their respective modules.

pub(crate) mod errors;
pub mod roles;
pub(crate) mod runtime;
pub(crate) mod subagents;
pub(crate) mod tools;

use serde_json::{json, Value};

/// Internal metadata key stored in `ModelRequest.params` to record which dynamic prompt
/// rendering version constructed a request. Stripped before transmitting to any provider.
pub(crate) const PROMPT_VERSION_PARAM: &str = "prompt_version";

/// The version of the text that Skein adds to a conversation. Increase it with every change to that
/// text, because a recorded request can be rebuilt, and its hash verified, only with the same text.
/// A thread that contains a request with another version is in an unsupported format.
pub(crate) const PROMPT_VERSION: u64 = 5;

/// Record the current version in the parameters of a new request.
pub fn stamp_version(params: &mut Value) {
    params[PROMPT_VERSION_PARAM] = json!(PROMPT_VERSION);
}

/// Whether a recorded request contains the text that this version of Skein adds.
pub(crate) fn has_current_version(params: &Value) -> bool {
    params[PROMPT_VERSION_PARAM].as_u64() == Some(PROMPT_VERSION)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_request_with_the_current_version_is_current() {
        let mut params = json!({"model": "test"});
        assert!(!has_current_version(&params));
        for other in [json!(null), json!("5"), json!(4), json!(6)] {
            params[PROMPT_VERSION_PARAM] = other;
            assert!(!has_current_version(&params), "{params}");
        }
        stamp_version(&mut params);
        assert!(has_current_version(&params));
    }
}
