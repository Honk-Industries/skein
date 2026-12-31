//! Skein-authored model-facing prompts, tool descriptions, dynamic notices, and error text.
//!
//! This subsystem owns only language and rendering. Tool execution, validation, authorization,
//! networking, and persistence remain in their respective modules.
//!
//! Historical request reconstruction (`PromptVersion::V1`) is isolated in `historical` so that
//! previously recorded `ModelRequest.request_sha256` digests remain verifiable while live
//! requests always render with `PromptVersion::CURRENT` (`V5`).

pub(crate) mod errors;
pub(crate) mod historical;
pub mod roles;
pub(crate) mod runtime;
pub(crate) mod subagents;
pub(crate) mod tools;

use serde_json::{json, Value};

/// Internal metadata key stored in `ModelRequest.params` to record which dynamic prompt
/// rendering version constructed a request. Stripped before transmitting to any provider.
pub(crate) const PROMPT_VERSION_PARAM: &str = "prompt_version";

/// Immutable compatibility contract for dynamically rendered prompt templates.
///
/// Never mutate an existing variant's rendered output after publication. Introduce a new
/// variant for future template revisions so recorded request hashes remain verifiable.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PromptVersion {
    /// Frozen pre-versioning historical templates used to verify requests recorded before
    /// `prompt_version` existed. Never used as the default live rendering path.
    V1 = 1,
    /// First version with conventional technical English.
    V2 = 2,
    /// Omit unfinished subagent text from both forms of delegation.
    V3 = 3,
    /// Record access in a history note instead of the exec tool description.
    V4 = 4,
    /// Include journaled instruction files as a clearly marked history note.
    V5 = 5,
}

impl PromptVersion {
    /// The version stamped onto all newly constructed live model requests.
    pub const CURRENT: Self = Self::V5;

    /// Only historical requests included partial subagent responses.
    pub(crate) fn includes_drafts(self) -> bool {
        matches!(self, Self::V1 | Self::V2)
    }

    pub const fn as_u64(self) -> u64 {
        self as u64
    }

    /// Stamp the current live rendering version into `ModelRequest.params`.
    pub fn stamp_live(params: &mut Value) {
        params[PROMPT_VERSION_PARAM] = json!(Self::CURRENT.as_u64());
    }

    /// Resolve the rendering version from recorded `ModelRequest.params`.
    ///
    /// Missing or null `prompt_version` identifies a pre-versioning historical V1 request.
    /// Any unknown or non-integer value fails closed instead of falling back to `CURRENT`.
    pub fn from_recorded_params(params: &Value) -> Result<Self, String> {
        let Some(raw) = params.get(PROMPT_VERSION_PARAM) else {
            return Ok(Self::V1);
        };
        if raw.is_null() {
            return Ok(Self::V1);
        }
        match raw.as_u64() {
            Some(1) => Ok(Self::V1),
            Some(2) => Ok(Self::V2),
            Some(3) => Ok(Self::V3),
            Some(4) => Ok(Self::V4),
            Some(5) => Ok(Self::V5),
            _ => Err(format!("unsupported prompt_version: {raw}")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn live_version_is_stamped_explicitly_and_is_not_v1() {
        let mut params = json!({"model": "test"});
        PromptVersion::stamp_live(&mut params);
        assert_eq!(params[PROMPT_VERSION_PARAM], json!(5));
        assert_eq!(
            PromptVersion::from_recorded_params(&params),
            Ok(PromptVersion::V5)
        );
        assert_ne!(PromptVersion::CURRENT, PromptVersion::V1);
    }

    #[test]
    fn missing_version_maps_to_historical_v1_and_unknown_versions_fail_closed() {
        assert_eq!(
            PromptVersion::from_recorded_params(&json!({"model": "m"})),
            Ok(PromptVersion::V1)
        );
        assert_eq!(
            PromptVersion::from_recorded_params(&json!({"prompt_version": null})),
            Ok(PromptVersion::V1)
        );
        assert_eq!(
            PromptVersion::from_recorded_params(&json!({"prompt_version": 1})),
            Ok(PromptVersion::V1)
        );
        assert_eq!(
            PromptVersion::from_recorded_params(&json!({"prompt_version": 2})),
            Ok(PromptVersion::V2)
        );
        assert_eq!(
            PromptVersion::from_recorded_params(&json!({"prompt_version": 3})),
            Ok(PromptVersion::V3)
        );
        assert_eq!(
            PromptVersion::from_recorded_params(&json!({"prompt_version": 4})),
            Ok(PromptVersion::V4)
        );
        assert_eq!(
            PromptVersion::from_recorded_params(&json!({"prompt_version": 5})),
            Ok(PromptVersion::V5)
        );
        for invalid in [
            json!(0),
            json!(6),
            json!(99),
            json!(-1),
            json!("2"),
            json!(true),
            json!({}),
        ] {
            let err = PromptVersion::from_recorded_params(&json!({"prompt_version": invalid}))
                .expect_err("unsupported prompt_version must fail closed");
            assert!(err.contains("unsupported prompt_version"), "{err}");
        }
    }
}
