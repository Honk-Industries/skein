//! Skein's application: the thread list, conversations and their sources. It obtains all data through the
//! `World` trait. `skein.rs` contains the real implementation, and the tests provide a simulated one.

pub mod app;
pub mod cited;
pub mod code;
/// Shared with the engine, so that both use the same wording.
#[path = "../../src/context.rs"]
pub mod context;
pub mod dogs;
pub mod edit;
pub mod event;
pub mod goose;
pub mod menu;
pub mod model;
/// Shared with the engine, so that both derive the same thread name.
#[path = "../../src/name.rs"]
pub mod name;
pub mod picture;
pub mod real;
pub mod shell;
pub mod skein;
pub mod term;
pub mod text;
pub mod view;

/// The slash commands. Those that also exist as `skein` subcommands have the same meaning, but some have
/// different names there.
pub struct Verb {
    pub name: &'static str,
    pub args: &'static str,
    pub does: &'static str,
}

const fn v(name: &'static str, args: &'static str, does: &'static str) -> Verb {
    Verb { name, args, does }
}

pub const VERBS: &[Verb] = &[
    v("new", "WORDS", "start a new thread"),
    v("show", "[NAME]", "open a thread, or show the open one from the beginning"),
    v("list", "", "list all threads and their state"),
    v("search", "TEXT", "search all threads and file names"),
    v("stop", "[NAME]", "stop the work"),
    v("retry", "[NAME]", "continue work that failed or was stopped"),
    v("subagents", "[NAME]", "show the subagents of a thread, with their activity, answers and cost"),
    v(
        "with",
        "MODEL,MODEL WORDS",
        "ask these models first, independently. The thread then answers based on their findings",
    ),
    v("queue", "WORDS", "send a message that is read only after the current work is done"),
    v("unsend", "", "withdraw the last message that has not been read yet"),
    v("model", "[NAME]", "choose the model, provider and billing, for this thread or a new one"),
    v("role", "[NAME]", "choose the role of a new thread, or of a copy of this one"),
    v("effort", "[LEVEL]", "set the reasoning effort, for this thread or a new one"),
    v("cost", "[NAME]", "show the usage of all threads by day, model and provider, or the exact usage of one thread"),
    v("stats", "", "show requests, tokens, cache use and cost for today, 7 days, 30 days and in total"),
    v("diff", "[NAME]", "show the last change in a thread, which /undo reverts"),
    v("undo", "[NAME]", "show the last change and revert it after confirmation"),
    v("omit-output", "[NAME]", "free up context: stop sending images and command output. You can still see them"),
    v("sources", "[NAME]", "show the sources of its answers: cited lines and pages that were read"),
    v("copy", "[code | N]", "copy the last answer, its code, or an output"),
    v("rename", "WORDS", "rename the thread"),
    v("fork", "[NAME]", "continue in a copy, completely or up to one of your messages"),
    v("archive", "[NAME]", "remove finished work from the list. /search still finds it"),
    v("rm", "NAME", "permanently delete a thread. Its cost and token counts are still included in /cost and /stats"),
    v("goose", "", "send Gossamer away, or call her back"),
    v("help", "", "keys and commands"),
    v("quit", "", "quit; work continues"),
];
