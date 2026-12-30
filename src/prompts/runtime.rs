//! Dynamic in-conversation notices and provider-specific transcript framing.
//!
//! Each versioned helper dispatches explicitly on `PromptVersion`:
//! - `PromptVersion::V1` delegates to `super::historical` for frozen historical replay.
//! - V2 and V3 share the same notices.

use super::{historical, PromptVersion};

/// Instruction injected on the final reserved request of a turn.
/// Recorded verbatim in `ModelRequest.params["last"]`, so updating this constant never affects
/// historical request hash verification.
pub(crate) const ANSWER_NOW: &str =
    "[from Skein, not from the user: this turn has reached its request or time limit; no further \
     tool calls will run. Provide your final answer now based on the evidence gathered, and state \
     what remains unverified or incomplete.]";

/// Synthetic tool result when a turn stopped before a requested tool call ran.
pub(crate) const TOOL_NOT_RUN: &str = "not_run: the run stopped before this call";

/// Synthetic tool result when a turn stopped during a tool call with no recorded receipt.
pub(crate) const TOOL_OUTCOME_UNKNOWN: &str =
    "outcome_unknown: the run stopped during this call; it was not repeated";

/// Format the notice replacing omitted command output in history.
pub(crate) fn shortened_output(
    lines: usize,
    bytes: usize,
    omitted_bytes: Option<u64>,
    by_user: bool,
    version: PromptVersion,
) -> String {
    match version {
        PromptVersion::V1 => historical::shortened_output(lines, bytes, omitted_bytes, by_user),
        PromptVersion::V2 | PromptVersion::V3 => {
            let more = omitted_bytes.map_or(String::new(), |n| {
                format!(", plus {n} previously truncated bytes")
            });
            let actor = if by_user { "the user" } else { "Skein" };
            format!(
                "[from Skein: {lines} lines, {bytes} bytes{more} omitted by {actor} to free context. Re-read any needed lines.]"
            )
        }
    }
}

/// Format the notice appended to a user turn whose attached images were omitted.
pub(crate) fn omitted_images(names: &[&str], by_user: bool, version: PromptVersion) -> String {
    match version {
        PromptVersion::V1 => historical::omitted_images(names, by_user),
        PromptVersion::V2 | PromptVersion::V3 => {
            let actor = if by_user { "the user" } else { "Skein" };
            format!(
                "\n\n[from Skein: {actor} omitted the attached images to free context: {}]",
                names.join(", ")
            )
        }
    }
}

/// Format the synthetic user turn notifying the model that a prior turn's file edits were undone.
pub(crate) fn undone_changes(asked: &str, files: &[String], version: PromptVersion) -> String {
    match version {
        PromptVersion::V1 => historical::undone_changes(asked, files),
        PromptVersion::V2 | PromptVersion::V3 => format!(
            "[from Skein, not from the user: the file changes from {asked:?} were undone. The following files \
             were restored to their previous state: {}]",
            files.join(", ")
        ),
    }
}

/// Prefix for the numbered list of user-provided URLs given to web subagents.
pub(crate) fn user_urls_prefix(version: PromptVersion) -> &'static str {
    match version {
        PromptVersion::V1 => historical::USER_URLS_PREFIX,
        PromptVersion::V2 | PromptVersion::V3 => {
            "[from Skein: URLs provided by the user that you can open by number]"
        }
    }
}

/// Leading instruction block explaining Skein's XML transcript format to Claude Code.
pub(crate) fn claude_code_intro(version: PromptVersion) -> &'static str {
    match version {
        PromptVersion::V1 => historical::CLAUDE_CODE_INTRO,
        PromptVersion::V2 | PromptVersion::V3 => {
            "Conversation history follows. <user> contains messages from the user. <assistant> contains \
             previous assistant responses, tool calls, and tool results. Respond to the final <user> \
             message without emitting these XML tags."
        }
    }
}

/// Trailing notice sent to Claude Code when resuming an interrupted turn mid-tool-loop.
pub(crate) fn claude_code_interrupted(version: PromptVersion) -> &'static str {
    match version {
        PromptVersion::V1 => historical::CLAUDE_CODE_INTERRUPTED,
        PromptVersion::V2 | PromptVersion::V3 => {
            "The previous turn was interrupted here. Continue from this point."
        }
    }
}
