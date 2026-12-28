//! Frozen V1 historical prompt rendering templates.
//!
//! These strings exist solely to verify `ModelRequest.request_sha256` digests of threads
//! recorded before `PromptVersion::V2`. They must never be modified and must never be used
//! to render live V2 requests.

use super::subagents::SubagentWrapper;
use serde_json::Value;

/// Legacy tool-argument key recorded in pre-2026-12-28 journals when subagents were called helpers.
pub(crate) const LEGACY_HELPERS_KEY: &str = "helpers";

/// Historical V1 wrapper for user-requested subagent results recorded with the `"helpers"` key.
pub(crate) const LEGACY_HELPER_WRAPPER: SubagentWrapper = SubagentWrapper {
    introduction: "[from Skein, not from the user: the user had helpers work on this before you. They saw nothing of \
                   this conversation. They can be wrong: check what matters.]",
    no_results: "They brought nothing back",
    no_reason: "nothing is on record",
    no_answer: "without a word",
    bytes_omitted: "bytes more were left out",
    tag: "helper",
};

/// Historical V1 wrapper for user-requested subagent results recorded with the `"subagents"` key
/// before `PromptVersion::V2`. Frozen independently of `subagents::LIVE_SUBAGENT_WRAPPER`.
pub(crate) const HISTORICAL_SUBAGENT_WRAPPER: SubagentWrapper = SubagentWrapper {
    introduction: "[from Skein, not from the user: the user assigned this to subagents before asking you. They did \
                   not see this conversation. Their results can be wrong, so verify what matters.]",
    no_results: "They returned no results",
    no_reason: "no reason was recorded",
    no_answer: "no answer",
    bytes_omitted: "more bytes were omitted",
    tag: "subagent",
};

/// Select the historical V1 wrapper based on whether the recorded `by-user` call used `"helpers"`.
pub(crate) fn subagent_wrapper(arguments: &str) -> &'static SubagentWrapper {
    let value: Value = serde_json::from_str(arguments).unwrap_or_default();
    if value.get(LEGACY_HELPERS_KEY).is_some() {
        &LEGACY_HELPER_WRAPPER
    } else {
        &HISTORICAL_SUBAGENT_WRAPPER
    }
}

/// Historical V1 tag-escape prefixes. Pre-2026-12-28 `"helper"` blocks did not escape `<subagent`.
pub(crate) fn tag_escape_prefixes(tag: &str) -> &'static [&'static str] {
    if tag == LEGACY_HELPER_WRAPPER.tag {
        &["</", "<user", "<stdin", "<helper"]
    } else {
        &["</", "<user", "<stdin", "<subagent", "<helper"]
    }
}

/// Historical V1 shortened command-output notice.
pub(crate) fn shortened_output(
    lines: usize,
    bytes: usize,
    omitted_bytes: Option<u64>,
    by_user: bool,
) -> String {
    let more = omitted_bytes.map_or(String::new(), |n| format!(", and {n} bytes you never saw"));
    let actor = if by_user { "The user has" } else { "Skein has" };
    format!(
        "[from Skein: {lines} lines, {bytes} bytes{more}. {actor} left them out to make room. Read again what you need]"
    )
}

/// Historical V1 omitted-images notice.
pub(crate) fn omitted_images(names: &[&str], by_user: bool) -> String {
    let actor = if by_user { "the user has" } else { "Skein has" };
    format!(
        "\n\n[from Skein: {actor} left out the pictures that were here, to make room: {}]",
        names.join(", ")
    )
}

/// Historical V1 undo notice.
pub(crate) fn undone_changes(asked: &str, files: &[String]) -> String {
    format!(
        "[from Skein, not from the user: what you changed for {asked:?} was undone. These files are as they \
         were before that: {}]",
        files.join(", ")
    )
}

/// Historical V1 user-provided URL list prefix.
pub(crate) const USER_URLS_PREFIX: &str =
    "[from Skein: the user wrote these addresses, and you can open them]";

/// Historical V1 Claude Code transcript introduction.
pub(crate) const CLAUDE_CODE_INTRO: &str =
    "This is the conversation so far. <user> is the person you work for. <assistant> is what \
     you, or another model before you, answered and ran, each command with its result. \
     Answer the last <user>, and do not write these tags.";

/// Historical V1 Claude Code interrupted-turn notice.
pub(crate) const CLAUDE_CODE_INTERRUPTED: &str = "The work was interrupted here. Go on with it.";
