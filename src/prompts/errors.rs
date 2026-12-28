//! Model-facing tool error messages, privacy-source labels, and tool-result notices.
//!
//! All stable machine-readable error prefixes (`not_run:`, `not_sent:`, `stopped_by_owner:`,
//! `timed_out:`, `killed_by_signal:`, `still_running:`, `invalid_tool_arguments:`,
//! `tool_call_limit_exceeded:`, `wall_time_exceeded:`, `unsupported_tool_requested:`,
//! `exec_failed:`, `no_answer:`) are preserved here so callers and event parsers stay aligned.

/// Labels returned by `words::private_source` and embedded into search-task rejection errors.
pub(crate) const PRIVATE_NON_USER_INPUT: &str =
    "what was piped in, a picture or words that may not be the user's";
pub(crate) const PRIVATE_UNDONE_CHANGES: &str = "which files were changed";
pub(crate) const PRIVATE_LOCAL_DATA: &str =
    "files, what commands printed, or what a subagent brought from there";

pub(crate) const TOOL_REFUSED_ANSWER_NOW: &str = "not_run: this turn had come to its answer";
pub(crate) const TOOL_REFUSED_TIME_FOR_ANSWER: &str =
    "not_run: the time that is left is for your answer";

pub(crate) const SUBAGENT_NO_OUTPUT: &str = "it ended without a word";
pub(crate) const SEARCH_NO_OUTPUT: &str = "it ended without a word";
