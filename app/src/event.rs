//! The events of a thread and the actions of the user, as used by the interface. Skein does not
//! send all of these events yet, but the simulated `World` used by the tests does.

use crate::context::Context;
use crate::model::Spend;
use std::path::PathBuf;

pub type Ms = u64;

pub fn now() -> Ms {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as Ms)
}

/// How a step ended. The text that describes the end is only displayed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum How {
    /// A command exited with status 0. The size of its output is more informative than
    /// its description.
    Success,
    Done,
    Failed,
    /// Stopped by the user, which is not a failure.
    Stopped,
    /// The step was interrupted before its result was recorded.
    Unknown,
}

impl How {
    pub fn is_ok(self) -> bool {
        matches!(self, Self::Success | Self::Done)
    }
}

/// The recorded cost of a response, in pico-dollars.
#[derive(Clone, Debug, PartialEq)]
pub enum Cost {
    Settled(u64),
    NotMetered,
    Unknown,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
    /// Additional permissions. They can be granted only by a numbered choice.
    Reach,
    /// A step was interrupted before its result was recorded.
    Unknown,
    /// A preference of the user, which can also be expressed in a message.
    Choice,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Ask {
    pub id: String,
    pub kind: Kind,
    pub title: String,
    /// Label and full text. Never truncated.
    pub facts: Vec<(String, String)>,
    /// The name of each choice and its effect.
    pub choices: Vec<(String, String)>,
    /// A description of the work that is blocked until this question is answered, and of the work
    /// that continues.
    pub waits: String,
}

/// A subagent, as described by the events of its lead. While it is working, only its name, its task
/// and possibly the requested model are known.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sent {
    /// The pages cited in its answer: the name used and the address, which is empty for a
    /// search result.
    pub sources: Vec<(String, String)>,
    /// Cited pages that the subagent never read.
    pub wrong: Vec<String>,
    pub name: String,
    pub task: String,
    /// The state as reported by Skein. Empty while the subagent is working.
    pub state: String,
    pub why: Option<String>,
    pub model: String,
    pub requests: u64,
    pub cost: String,
    /// The elapsed wall-clock time in milliseconds, if recorded.
    pub duration_ms: Option<u64>,
}

/// The resource usage of a command, if recorded: CPU time and the peak memory usage of a
/// single process.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Used {
    pub cpu: Ms,
    pub peak: Option<u64>,
}

/// Whether a deviation reported by the provider is a mismatch or informational.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DiffersKind {
    /// A requested effort or tier differed from what the provider reported.
    Mismatch,
    /// No tier was requested, but the provider reported non-default metadata.
    Info,
}

/// What the provider returned about the model's reasoning.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ReasoningKind {
    /// The reasoning itself, according to the provider.
    Text,
    /// A summary.
    Summary,
    /// Data that only the provider can read.
    Encrypted,
}

#[derive(Clone, Debug)]
pub enum Ev {
    /// `lead`: the message was written by the model of the lead, not by the user. `timed`: whether
    /// the times of the following events are actual times.
    Open {
        title: String,
        role: String,
        route: String,
        reach: String,
        /// The thread has no file access.
        blind: bool,
        /// The recorded access to files.
        files: Files,
        lead: bool,
        timed: bool,
    },
    /// Starts a turn: `Open`, or a later message from the user.
    Turn,
    /// A message was received by Skein. `after`: to be read only when the current work is done.
    Queued {
        id: String,
        text: String,
        after: bool,
    },
    /// The message was passed on to the model.
    Heard {
        id: String,
        text: String,
        lead: bool,
    },
    /// Text that is still being received. Not stored in the journal and may be discarded.
    Partial(String),
    /// The reasoning of a response. Shared, because all events are copied for every update.
    /// `live`: still being received and not stored in the journal yet.
    Reasoning {
        kind: ReasoningKind,
        text: std::sync::Arc<str>,
        live: bool,
    },
    /// Used only in recordings: the text being typed by the user.
    Draft(String),
    /// The provider reports a deviation from the request.
    Differs {
        text: String,
        kind: DiffersKind,
    },
    /// The user reverted the changes of a turn. `of`: the commands that made them.
    Undone {
        what: String,
        of: Vec<String>,
    },
    /// A different model is used from this point on.
    Route(String),
    /// From this point on, the thread has a different directory, different permissions, or sends
    /// less. `what`: the setting that changed. `now`: its new value.
    Moved {
        what: &'static str,
        now: String,
        reach: String,
        blind: bool,
        files: Files,
        view_notice: Option<String>,
    },
    Text(String),
    Tool {
        id: String,
        verb: String,
        arg: String,
    },
    ToolEnd {
        id: String,
        end: String,
        how: How,
        out: Vec<String>,
        cut: u64,
        ms: Ms,
        used: Option<Used>,
    },
    /// The files changed in a step that summarizes several changes.
    Files {
        id: String,
        all: Vec<String>,
    },
    /// The subagents started in this step or, once it has ended, their results.
    Sent {
        id: String,
        all: Vec<Sent>,
    },
    Request {
        id: String,
        /// Whether the request may be billed, regardless of its result.
        owed: bool,
    },
    /// `None`: the number of tokens was not reported.
    Reply {
        id: String,
        cost: Cost,
        tin: Option<u64>,
        cached: Option<u64>,
        written: Option<u64>,
        tout: Option<u64>,
    },
    /// A query was sent to a search service, which does not report a price. Contains the price
    /// according to the settings.
    Searched(u64),
    /// The cost of the part of the original that this copy does not contain. It counts towards
    /// the threshold.
    NotCopied(Spend),
    /// A step was interrupted before its result was recorded. Skein does not repeat it.
    Lost(String),
    Refused {
        what: String,
        why: String,
    },
    Ask(Ask),
    Answered {
        id: String,
        text: String,
        granted: Option<String>,
    },
    Withdrawn {
        id: String,
        why: String,
    },
    /// A model request failed local preflight before anything was sent; closes the pending request
    /// without billing.
    NotSent(String),
    Failed {
        why: String,
        way: String,
    },
    /// `by_user`: the user stopped it.
    Stopped {
        by_user: bool,
        why: String,
    },
    Done,
}

#[derive(Clone, Debug)]
pub struct Event {
    pub at: Ms,
    /// `heat-pumps` or `heat-pumps/quotes`.
    pub who: String,
    pub ev: Ev,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Act {
    /// `with`: the models that first work on the question as subagents.
    Start {
        name: String,
        text: String,
        with: Vec<String>,
    },
    Tell {
        who: String,
        text: String,
        after: bool,
        with: Vec<String>,
    },
    Untell {
        id: String,
    },
    /// Read the user's message now instead of finishing the current step.
    Hurry {
        who: String,
    },
    /// `effort`: the effort to pin, or `None` to keep the current setting.
    Route {
        who: String,
        route: String,
        effort: Option<String>,
        /// The exact confirmations the user gave for this change, if any.
        consent: Option<Box<RouteConsent>>,
    },
    /// Set the role of the next new thread. `persist`: store in `new.role` across restarts before
    /// the thread starts (`false` keeps quick Shift-Tab cycling within this run of Skein).
    Role {
        role: String,
        persist: bool,
    },
    /// Pin an effort for the thread, or remove the pin with `default`.
    Effort {
        who: String,
        level: String,
    },
    /// Set the delegation style for a thread or, with an empty `who`, for the next new thread.
    /// `default` removes the override.
    Delegate {
        who: String,
        style: String,
    },
    Stop {
        who: String,
    },
    /// Stop sending the output of previous commands.
    Shorten {
        who: String,
    },
    /// Revert a change that the user has seen. Any other change is refused.
    Undo {
        who: String,
        change: String,
    },
    Again {
        who: String,
    },
    Answer {
        id: String,
        pick: Option<usize>,
        words: String,
    },
    /// Mark as seen. This removes the highlight but does not resolve anything.
    Seen {
        who: String,
    },
    Name {
        who: String,
        name: String,
    },
    /// Change the recorded settings of a thread in place.
    SetThread {
        who: String,
        changes: Vec<String>,
        after: Option<u64>,
    },
    /// Continue in a copy, optionally with a different role or only with what precedes one of the
    /// messages. The name of the copy is known once it has been created.
    Fork {
        who: String,
        name: String,
        role: Option<String>,
        before: Option<u64>,
    },
    PutAway {
        who: String,
    },
    Unarchive {
        who: String,
    },
    Remove {
        who: String,
    },
}

/// Confirmations for an existing thread's route change.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RouteConsent {
    /// The provider confirmed for this exact change.
    pub provider: Option<String>,
    /// Whether metered spending was confirmed for this exact change.
    pub accept_metered: bool,
}

impl RouteConsent {
    pub fn none() -> Self {
        Self::default()
    }

    pub fn is_empty(&self) -> bool {
        self.provider.is_none() && !self.accept_metered
    }
}

#[derive(Clone, Debug)]
pub struct PerformedAct {
    pub at: Ms,
    /// Assigned by the client. An action with the same ID is never performed twice.
    pub id: String,
    pub act: Act,
}

/// The state of a thread as reported by Skein. If there is none, the state is derived from
/// the events.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Fact {
    pub state: String,
    pub detail: String,
    /// The command that continues the thread in its current state.
    pub resume_command: Option<String>,
    /// Whether that command frees up context, because retrying would exceed it again.
    pub too_long: bool,
    /// A decision required from the user before the thread can continue, such as a directory or
    /// accepting an unknown cost.
    pub needs: Option<String>,
    pub changed: Ms,
    /// When the thread began.
    pub began: Ms,
    /// When the state was read.
    pub asked: Ms,
    /// The directory of the thread, if recorded.
    pub folder: Option<String>,
    /// Whether the thread can be continued in the application, without the shell.
    pub here: bool,
    /// Whether continuing without a new message repeats the last request.
    pub resend: bool,
    /// The number of records. Used to detect whether the thread has changed since it was displayed.
    pub records: u64,
    /// Whether updates arrive automatically.
    pub live: bool,
    /// The number of updates of the response being received.
    pub beats: u32,
    /// Whether the thread was removed from the list.
    pub away: bool,
    /// The provider that will receive the next message, if it has not received this thread
    /// before.
    pub new_provider: Option<String>,
    /// The notice to display if the price differs from that of the previous requests.
    pub new_price: Option<String>,
    /// The name of the route and its changes, if the user has to accept them first.
    pub new_route: Option<(String, String)>,
    /// The effort reported by the provider if none was requested.
    pub effort_used: Option<String>,
    /// The user's unread messages: ID, text, and whether they are to be read only after the work
    /// is done.
    pub waiting: Vec<(String, String, bool)>,
    pub context: Context,
    /// The context size of the model, if set in the route.
    pub limit: Option<u64>,
}

/// Whether a route or search service can be used according to the checks that can run without a
/// network request.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Readiness {
    #[default]
    Unknown,
    Ready,
    NotReady,
    UnverifiableOffline,
}

impl Readiness {
    pub fn parse(value: Option<&str>) -> Self {
        match value {
            Some("ready") => Self::Ready,
            Some("not_ready") => Self::NotReady,
            Some("unverifiable_offline") => Self::UnverifiableOffline,
            _ => Self::Unknown,
        }
    }

    /// A short label that distinguishes known problems from checks that need network access.
    pub fn badge(self, note: Option<&str>) -> Option<String> {
        match self {
            Self::Unknown => None,
            Self::Ready => Some("ready".into()),
            Self::UnverifiableOffline => Some("ready (offline unchecked)".into()),
            Self::NotReady => {
                let note = note.map(str::trim).filter(|note| !note.is_empty());
                Some(match note {
                    Some(note) => format!("not ready: {note}"),
                    None => "not ready".into(),
                })
            }
        }
    }
}

/// Whether a message contains a URL that a web subagent can open.
pub fn has_url(text: &str) -> bool {
    let lowercase = text.to_ascii_lowercase();
    lowercase.contains("https://") || lowercase.contains("http://") || lowercase.contains("www.")
}

/// A model that can be selected, with all information relevant to the decision, as reported
/// by Skein.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Choice {
    pub name: String,
    /// The model, provider, effort, tier, billing and price.
    pub about: String,
    /// A short form for the status line.
    pub brief: String,
    /// Whether the thread uses this route with exactly these settings.
    pub current: bool,
    /// Whether the thread uses a route with this name, even if its settings have changed.
    pub selected: bool,
    /// The available efforts with a description, and which one is active.
    pub levels: Vec<(String, String, bool)>,
    pub new_provider: Option<String>,
    /// How the settings of the route have changed since the thread last used it.
    pub changed: Option<String>,
    /// Why it cannot be used.
    pub trouble: Option<String>,
    /// How the user can solve that problem, if known.
    pub remedy: Option<Remedy>,
    /// Whether the role is defined in the current project.
    pub project: bool,
    /// The model name and the billing, for separate columns.
    pub model: String,
    pub payer: String,
    /// Whether requests are paid for individually.
    pub metered: bool,
    /// Context window size in tokens, if configured in the route.
    pub context_tokens: Option<u64>,
    /// The name with which it can be added, if the role does not allow it yet.
    pub add: Option<String>,
    /// Whether it can be used after removing the pinned effort.
    pub only_effort: bool,
    /// Where the information about the model comes from, and the description by its service.
    pub source: String,
    pub description: String,
    /// For a role: its purpose and permissions for files.
    pub purpose: String,
    pub reach: String,
    /// Its access to files, if the role can be read, and whether it can use the web.
    pub files: Option<Files>,
    pub web: bool,
    /// Whether the role has a search service configured.
    pub search: bool,
    /// Whether a route can be used, and why not or what cannot be checked offline.
    pub readiness: Readiness,
    pub readiness_note: Option<String>,
}

/// The access of a role to files.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Files {
    None,
    Read,
    ChangeElsewhere,
    Change,
}

impl Files {
    pub fn can_change(self) -> bool {
        matches!(self, Self::Change | Self::ChangeElsewhere)
    }
}

/// The two files that define a role.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RoleFile {
    Prompt,
    Settings,
}

/// What the user has to do before a model or role can be used.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Remedy {
    /// Run this `skein` command.
    Run(&'static str),
    /// Correct a settings file, which is named in the error.
    EditFile,
    /// The role cannot be used in this directory.
    OtherRole,
    /// The programs of this version were removed, for example by an upgrade.
    Restart,
}

/// Why a new thread cannot be started.
#[derive(Clone, Debug, PartialEq)]
pub struct StartProblem {
    pub why: String,
    pub remedy: Option<Remedy>,
}

/// A message before which a copy of the thread can end.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ForkPoint {
    pub number: u64,
    pub at: Option<Ms>,
    pub text: String,
    /// The number of images and piped inputs sent with it.
    pub attachments: u64,
    /// Whether it requested subagents with /with.
    pub requests_subagents: bool,
    /// Whether files were changed in this thread after the message.
    pub files_changed_since: bool,
}

/// The changes that `Act::Undo` would revert.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Diff {
    /// The beginning of the message that started the turn.
    pub asked: Option<String>,
    /// Whether the changes are still in place, and what undo does not restore.
    pub about: Vec<String>,
    pub patch: String,
    /// The ID of the change, if it can be undone.
    pub undoable: Option<String>,
}

/// The usage of all threads.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Costs {
    pub rows: Vec<CostRow>,
    pub total: Sum,
    /// The threads and records that could not be included.
    pub missing: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct CostRow {
    /// Not recorded by older versions.
    pub day: Option<String>,
    pub model: String,
    pub through: String,
    pub sum: Sum,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sum {
    /// The formatted amount, if any cost was reported.
    pub settled: Option<String>,
    /// The number of requests without a reported cost.
    pub unknown: u64,
    /// The number of requests on a subscription.
    pub plan: u64,
}

/// Usage by period and by model, as reported by Skein. `None`: no provider reported this figure.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Usage {
    pub requests: u64,
    pub by_subagents: u64,
    /// Requests for which it is unknown whether a subagent sent them.
    pub of_unknown_origin: u64,
    pub tokens_in: Option<u64>,
    pub tokens_cached: Option<u64>,
    pub tokens_out: Option<u64>,
    pub cache_percent: Option<f64>,
    /// Requests missing from at least one of the sums, because the figure is unavailable.
    pub incomplete: u64,
    pub ms: Option<Ms>,
    pub searches: u64,
    pub cost: Sum,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Stats {
    /// From the shortest period to all requests.
    pub periods: Vec<(String, Usage)>,
    /// Model, provider and usage.
    pub models: Vec<(String, String, Usage)>,
    /// The day with the most requests, and their number.
    pub busiest_day: Option<(String, u64)>,
    /// The tokens and the model.
    pub longest_response: Option<(u64, String)>,
    /// These two name a thread.
    pub longest_working_thread: Option<(String, Ms)>,
    pub most_expensive_thread: Option<(String, String)>,
    pub missing: Vec<String>,
}

/// A setting of a role, as reported by Skein.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Setting {
    pub group: String,
    pub key: String,
    pub label: String,
    pub description: String,
    pub current_value: String,
    pub choices: Vec<SettingChoice>,
    /// The effect of a reset. `None` if the setting already has its default or inherited value.
    pub reset: Option<SettingReset>,
    /// Whether several values can be selected independently.
    pub many: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct SettingReset {
    pub value: String,
    /// The additional permissions or the higher limit that this would give the role, if any.
    pub extends: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct SettingChoice {
    pub value: String,
    /// The value of the whole setting after this choice. `None` if a role cannot be without it.
    pub sets: Option<String>,
    pub description: String,
    pub on: bool,
    /// The additional permissions or the higher limit that this value would give the role, if any.
    pub extends: Option<String>,
    /// Settings that also change when this choice is removed, for example `Worker models`.
    pub removes_from: Vec<String>,
    /// For a route or search service: whether it can be used, and why not or what cannot be
    /// checked offline.
    pub readiness: Readiness,
    pub readiness_note: Option<String>,
}

/// All information about a role.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RolePage {
    pub facts: Vec<(String, String)>,
    pub prompt: String,
    pub settings: Vec<Setting>,
    /// The roles that inherit from it and change with it.
    pub followers: Vec<String>,
    /// Whether it is defined in one of the user's own files. Otherwise, changing it creates such a
    /// file, except for project roles, which cannot be changed.
    pub is_user_role: bool,
    pub project: bool,
    /// Whether the page edits the recorded settings of one thread instead of a role.
    pub thread: bool,
    /// The role whose settings this role inherits, if any.
    pub inherits: Option<String>,
    /// Where the prompt comes from: `built-in`, `user` or `project`.
    pub prompt_source: String,
}

/// What a set of thread changes would do, without applying it.
#[derive(Default, Clone, Debug, PartialEq)]
pub struct SetPreview {
    pub changed: bool,
    pub adds_permissions: Vec<String>,
    pub extras: Vec<String>,
    pub consent: Vec<String>,
}

/// The effect of saving a set of changes to a role without changing it.
#[derive(Default, Clone, Debug)]
pub struct RolePreview {
    pub adds_permissions: Vec<String>,
    pub followers: Vec<String>,
    pub pruned: Vec<String>,
    pub is_user_role: bool,
}

/// One delegation style, as reported by `skein delegate -j`.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct DelegationChoice {
    pub style: String,
    pub description: String,
    pub current: bool,
    pub is_default: bool,
}

/// The delegation styles and the current choice for a thread or a new thread.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct DelegationInfo {
    pub current: String,
    pub pinned: bool,
    pub default_style: String,
    pub styles: Vec<DelegationChoice>,
}

/// One discovered tool of a local stdio MCP server.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct McpToolView {
    pub name: String,
    pub description: String,
    pub input_schema: serde_json::Value,
}

/// One configured local stdio MCP server, its approval state and its roles.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct McpServerView {
    pub name: String,
    pub command: String,
    pub args: Vec<String>,
    pub env_allow: Vec<String>,
    pub approved: bool,
    pub timeout_seconds: u64,
    pub max_output_bytes: u64,
    pub about: Option<String>,
    pub tools: Vec<McpToolView>,
    pub attached_roles: Vec<String>,
}

/// The interactive local stdio MCP management page.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct McpPage {
    pub servers: Vec<McpServerView>,
    pub ignored_project_configs: Vec<String>,
}

/// Saved reading position and selection for one destination, persisted across thread switches
/// and restarts.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SavedView {
    pub scroll: usize,
    pub selection: Option<String>,
    pub mark: Option<usize>,
    /// Optional sub-page destination within a thread (such as `all` or `turn:3`), restored by `/fg`
    /// or `Ctrl-X`.
    pub page: Option<String>,
}

/// Persistent UI session state, stored separately from thread journals in
/// `~/.local/state/skein/session.json`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SessionState {
    pub backgrounded: Vec<String>,
    pub unfolded: Vec<String>,
    pub views: std::collections::HashMap<String, SavedView>,
}

/// The source of all data and the recipient of all actions.
pub trait World {
    /// All known events in chronological order.
    fn events(&self) -> Vec<Event>;
    fn act(&mut self, act: Act) -> Result<PerformedAct, String>;

    fn actions(&self) -> &[PerformedAct] {
        &[]
    }
    fn fact(&self, _who: &str) -> Option<&Fact> {
        None
    }
    /// A file that grows when there are new events.
    fn log(&self) -> Option<PathBuf> {
        None
    }
    /// The file has grown, or requested data has arrived. Returns `true` if previous events may
    /// have been replaced.
    fn wake(&mut self) -> Result<bool, String> {
        Ok(false)
    }
    /// Refresh the state of all threads, if they are not updated automatically.
    fn refresh_threads(&mut self) -> Result<(), String> {
        Ok(())
    }
    /// The time of the last refresh. `None` if updates are automatic.
    fn refreshed_at(&self) -> Option<Ms> {
        None
    }
    /// Load a conversation before it is displayed. `anew`: load it again.
    fn need(&mut self, _who: &str, _anew: bool) -> Result<(), String> {
        Ok(())
    }
    /// No conversation is open any longer.
    fn leave(&mut self) {}
    /// Threads that have ended since the user left them, with their result.
    fn ended(&self) -> &[(String, String)] {
        &[]
    }
    /// Load all conversations before a search. Wakes the interface when they are available.
    fn need_all(&mut self) {}
    fn is_reading(&self) -> bool {
        false
    }
    /// The number of conversations that cannot be searched.
    fn unread(&self) -> usize {
        0
    }
    /// Whether a new thread can change files.
    fn changes(&self) -> bool {
        false
    }
    /// For a new thread without file access: whether it can use the web.
    fn blind(&self) -> Option<bool> {
        None
    }
    /// The title and text of a web page as read by a subagent, or `None` if there is no such page.
    fn page(&self, _who: &str, _file: &str) -> Result<Option<(String, String)>, String> {
        Err("Pages are not available here.".into())
    }
    /// Fetch several pages. The default reads them one after another; implementations may read them
    /// in parallel. The result has the same order as `requests`.
    fn pages(
        &self,
        requests: &[(String, String)],
    ) -> Result<Vec<Option<(String, String)>>, String> {
        let mut out = Vec::with_capacity(requests.len());
        for (who, file) in requests {
            out.push(self.page(who, file)?);
        }
        Ok(out)
    }

    fn diff(&self, _who: &str) -> Result<Diff, String> {
        Err("Changes are not available here.".into())
    }
    /// Why an action is not possible here, and what to do instead.
    fn refuses(&self, _act: &Act) -> Option<String> {
        None
    }
    /// Whether a command from `VERBS` is supported.
    fn knows(&self, _verb: &str) -> bool {
        true
    }
    /// The directory of a new thread.
    fn folder(&self) -> Option<String> {
        None
    }
    /// The models that can be selected for a thread or, without a name, for a new one.
    fn routes(&self, _who: &str) -> Vec<Choice> {
        Vec::new()
    }
    /// The roles available for a new thread. `selected` marks the current choice.
    fn roles(&self) -> Vec<Choice> {
        Vec::new()
    }
    /// The role of a thread, if roles are supported.
    fn role_of(&self, _who: &str) -> Option<String> {
        None
    }
    /// The role selected for the next thread, if it is not the default role.
    fn role(&self) -> Option<String> {
        None
    }
    /// Load the roles before they are displayed. `folder`: the directory of the thread, if it is
    /// not the current directory.
    fn need_roles(&mut self, _folder: Option<&str>) -> Result<(), String> {
        Ok(())
    }
    fn start_problem(&self) -> Option<StartProblem> {
        None
    }
    /// Load the routes before they are displayed.
    fn need_routes(&mut self, _who: &str) -> Result<(), String> {
        Ok(())
    }
    /// The usage of all threads.
    fn costs(&self) -> Result<Costs, String> {
        Err("This information is not available here.".into())
    }
    fn stats(&self) -> Result<Stats, String> {
        Err("This information is not available here.".into())
    }
    fn role_page(&self, _name: &str, _folder: Option<&str>) -> Result<RolePage, String> {
        Err("This information is not available here.".into())
    }
    /// The recorded settings of one thread, shown with the same editor as a role.
    fn thread_page(
        &self,
        name: &str,
        _who: &str,
        folder: Option<&str>,
    ) -> Result<RolePage, String> {
        self.role_page(name, folder)
    }
    /// What a set of thread changes would do, without applying it.
    fn preview_set(
        &self,
        _who: &str,
        _changes: &[String],
        _after: Option<u64>,
    ) -> Result<SetPreview, String> {
        Err("This information is not available here.".into())
    }
    /// Determine what a set of changes would do without changing the role.
    fn preview_role(
        &self,
        _name: &str,
        _folder: Option<&str>,
        _changes: &[String],
        _prune: bool,
    ) -> Result<RolePreview, String> {
        Err("This information is not available here.".into())
    }
    /// What role `to` allows in addition to role `from`, as compared by the engine.
    fn role_increases(
        &self,
        _from: &str,
        _to: &str,
        _folder: Option<&str>,
    ) -> Result<Vec<String>, String> {
        Err("This information is not available here.".into())
    }
    /// Change settings of a role, each as `key=value`. `like`: create the role, based on this one.
    fn set_role(
        &mut self,
        _name: &str,
        _folder: Option<&str>,
        _like: Option<&str>,
        _changes: &[String],
    ) -> Result<(), String> {
        Err("This is not supported here.".into())
    }
    /// Change settings of a role in one atomic operation, optionally pruning removed routes from
    /// dependent settings.
    fn set_role_pruned(
        &mut self,
        name: &str,
        folder: Option<&str>,
        like: Option<&str>,
        changes: &[String],
        _prune: bool,
    ) -> Result<(), String> {
        self.set_role(name, folder, like, changes)
    }
    /// Load both allowed and disallowed routes for the `/model` menu in one step, returning
    /// disallowed routes and the role that can grant them.
    fn load_model_menu(&mut self, who: &str) -> Result<(Vec<Choice>, String), String> {
        self.need_routes(who)?;
        Ok(Default::default())
    }
    /// Add a route for `model@provider` with an optional tier, and return its route name.
    fn allow(&mut self, _role: &str, _model: &str, _tier: Option<&str>) -> Result<String, String> {
        Err("This is not supported here.".into())
    }
    /// All models at OpenRouter with their prices, from the public list.
    fn catalogue(&self) -> Result<Vec<(String, String)>, String> {
        Err("This information is not available here.".into())
    }
    /// Request the current models of the user's subscriptions. No route or role is changed.
    fn refresh_models(&self) -> Result<(), String> {
        Err("This is not supported here.".into())
    }
    /// The providers of a model with their prices.
    fn providers(&self, _model: &str) -> Result<Vec<(String, String)>, String> {
        Err("This information is not available here.".into())
    }
    /// The messages before which a copy of a thread can end, oldest first.
    fn fork_points(&self, _who: &str) -> Result<Vec<ForkPoint>, String> {
        Ok(Vec::new())
    }
    /// The user's favorite models.
    fn favorites(&self) -> Vec<String> {
        Vec::new()
    }
    fn favor(&mut self, _model: &str, _on: bool) -> Result<(), String> {
        Ok(())
    }
    /// The most recently used models, latest first.
    fn recent(&self) -> Vec<String> {
        Vec::new()
    }
    /// Open a file of a role in the user's editor. If it is not one of the user's own roles, a copy
    /// is created first.
    fn write_role(
        &self,
        _name: &str,
        _file: RoleFile,
        _folder: Option<&str>,
    ) -> Result<(), String> {
        Err("This is not supported here.".into())
    }
    /// Run the interactive guided setup for the Parallel search service.
    fn setup_search(&mut self) -> Result<(), String> {
        Err("Interactive search setup is not available here.".into())
    }
    /// The unsent draft for a thread, or for a new one.
    fn draft(&self, _who: &str) -> String {
        String::new()
    }
    fn keep_draft(&self, _who: &str, _text: &str) -> Result<(), String> {
        Ok(())
    }
    /// Persistent UI state (backgrounded threads, unfolded folders, per-view scroll/selection).
    fn load_session(&self) -> SessionState {
        SessionState::default()
    }
    fn save_session(&self, _state: &SessionState) -> Result<(), String> {
        Ok(())
    }
    /// Run `skein mcp ...` and return formatted text output for the `/mcp` page.
    fn mcp_text(&self, _args: &[String]) -> Result<String, String> {
        Ok("No external MCP servers configured.\nUse `skein mcp add NAME COMMAND [ARG...]` in the shell.".into())
    }
    /// The local stdio MCP servers, their tools and approval state.
    fn mcp_page(&self) -> Result<McpPage, String> {
        Ok(McpPage::default())
    }
    /// Approve, discover or revoke a local stdio MCP server. Only these actions are accepted.
    fn mcp_action(&mut self, _action: &str, _server: &str) -> Result<String, String> {
        Err("MCP management is not available here.".into())
    }
    /// The delegation styles and the current choice for a thread or a new thread.
    fn delegation(&self, _who: &str) -> Result<DelegationInfo, String> {
        let styles = [
            (
                "manual",
                "The model can't start subagents on its own; only /with starts them.",
            ),
            (
                "selective",
                "The model starts subagents only for tasks that clearly benefit from them.",
            ),
            (
                "balanced",
                "The model weighs speed against parallel subagent work.",
            ),
            (
                "aggressive",
                "The model delegates readily to parallel subagents.",
            ),
        ]
        .into_iter()
        .map(|(style, description)| DelegationChoice {
            style: style.into(),
            description: description.into(),
            current: style == "selective",
            is_default: style == "selective",
        })
        .collect();
        Ok(DelegationInfo {
            current: "selective".into(),
            pinned: false,
            default_style: "selective".into(),
            styles,
        })
    }
    /// Run `skein tools ...` and return formatted text output for the `/tools` page.
    fn tools_text(&self, _args: &[String]) -> Result<String, String> {
        Ok(
            "Use `skein tools` in the shell to inspect discovered CLI tools and custom tools."
                .into(),
        )
    }
}
