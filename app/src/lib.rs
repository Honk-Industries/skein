//! Skein's application: the thread list, conversations and their sources. It obtains all data
//! through the `World` trait. `skein.rs` contains the real implementation, and the tests provide a
//! simulated one.

pub mod app;
pub mod cited;
pub mod code;
pub use skein_shared::{colors, context, name};
pub mod dogs;
pub mod edit;
pub mod event;
pub mod goose;
pub mod menu;
pub mod model;
pub mod picture;
pub mod real;
pub mod shell;
pub mod skein;
pub mod term;
pub mod text;
pub mod view;

/// The slash commands. Those that also exist as `skein` subcommands have the same meaning, but some
/// have different names there.
pub struct Verb {
    pub group: &'static str,
    pub name: &'static str,
    pub args: &'static str,
    pub does: &'static str,
}

const fn v(
    group: &'static str,
    name: &'static str,
    args: &'static str,
    does: &'static str,
) -> Verb {
    Verb {
        group,
        name,
        args,
        does,
    }
}

pub const VERBS: &[Verb] = &[
    v("Threads", "new", "WORDS", "start a new thread"),
    v("Threads", "show", "[NAME]", "open a thread, or show the open one from the beginning"),
    v("Threads", "list", "", "list all threads and their state"),
    v("Threads", "bg", "", "send the current thread to the background (Ctrl-X); work continues"),
    v("Threads", "fg", "[NAME]", "restore the last backgrounded thread, or a named one (Ctrl-X)"),
    v("Threads", "search", "TEXT", "search all threads and file names"),
    v("Threads", "stop", "[NAME]", "stop the work"),
    v("Threads", "retry", "[NAME]", "continue work that failed or was stopped"),
    v("Subagents", "subagents", "[NAME]", "show the subagents of a thread, with their activity, answers and cost"),
    v("Subagents", "with",
        "MODEL,MODEL WORDS",
        "ask these models first, independently. The thread then answers based on their findings",
    ),
    v("Threads", "queue", "WORDS", "send a message that is read only after the current work is done"),
    v("Threads", "unsend", "", "withdraw the last message that has not been read yet"),
    v("Models and roles", "model", "[NAME]", "choose the model, provider and billing, for this thread or a new one"),
    v("Models and roles", "role", "[NAME]", "choose the role of a new thread, or of a copy of this one"),
    v("Models and roles", "effort", "[LEVEL]", "set the reasoning effort, for this thread or a new one"),
    v("Models and roles", "delegate", "[STYLE]", "set delegation aggressiveness (manual, selective, balanced, aggressive)"),
    v("Tools", "mcp", "[ACTION]", "inspect, discover, approve, or revoke external stdio MCP servers"),
    v("Tools", "tools", "[ACTION]", "inspect optional CLI tools, custom executable tools, and MCP tools"),
    v("Usage", "cost", "[NAME]", "show the usage of all threads by day, model and provider, or the exact usage of one thread"),
    v("Usage", "stats", "", "show requests, tokens, cache use and cost for today, 7 days, 30 days and in total"),
    v("Files and answers", "diff", "[NAME]", "show the last change in a thread, which /undo reverts"),
    v("Files and answers", "undo", "[NAME]", "show the last change and revert it after confirmation"),
    v("Usage", "omit-output", "[NAME]", "free up context: stop sending images and command output. You can still see them"),
    v("Files and answers", "sources", "[NAME]", "show the sources of its answers: cited lines and pages that were read"),
    v("Files and answers", "copy", "[code | N]", "copy the last answer, its code, or an output"),
    v("Threads", "rename", "WORDS", "rename the thread"),
    v("Threads", "fork", "[NAME]", "continue in a copy, completely or up to one of your messages"),
    v("Threads", "archive", "[NAME]", "archive finished work, or restore an archived thread to the list"),
    v("Threads", "rm", "NAME", "permanently delete a thread. Its cost and token counts are still included in /cost and /stats"),
    v("Skein", "pets", "", "show or hide Gossamer, Frank and Wayne"),
    v("Skein", "help", "", "keys and commands"),
    v("Skein", "quit", "", "quit; work continues"),
];
