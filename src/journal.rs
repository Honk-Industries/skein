//! The journal: the append-only record of a thread and the only authority on its state.
//!
//! An intent is written before an action and a receipt after it. An assistant message is the
//! receipt of a model call. Everything else is derived: the conversation sent to the model
//! (`turns_for` / `provider::chat`), the next step (`next`) and the actions without a receipt.
//!
//! Every record contains the time it was written. Records from older versions have no time, and
//! none is invented for them.

use crate::changes::Change;
use crate::config::{Billing, PriceConfig};
#[cfg(target_os = "linux")]
use crate::durability::ExclusiveLock;
use crate::durability::{
    durable_sync_dir, held_here, hold_path, is_locked, plain_file, publish_blob, random_hex,
    sha256_hex, stage_blob, verify_blob_readonly, PosixLock,
};
use crate::frame::{self, Layout, Log, Tail};
use crate::money::PicoUsd;
use crate::picture::Picture;
use crate::provider::{Api, ModelReply, ReplyStatus, ToolCall, ToolCallFunction};
use crate::search;
use crate::spend::Spend;
use crate::terms::Terms;
use crate::v1;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::borrow::Cow;
use std::collections::{HashMap, HashSet};
use std::fs::{self, DirBuilder, OpenOptions};
use std::io::{Read, Seek, SeekFrom};
use std::os::unix::fs::DirBuilderExt;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// The name of the journal file inside a thread's directory.
pub const FILE: &str = "journal.hlog";
/// The file that the single writer of a thread locks.
const LOCK: &str = "writer.lock";
/// The framing format of the journal.
const LAYOUT: Layout = Layout {
    magic: "HJNL2",
    meta: &[],
};
/// Must change whenever `render` would produce different messages from existing records.
const RENDERER: u32 = 1;
/// Records of at least this size are stored as a separate blob, with a reference in the log.
const BLOB_THRESHOLD: usize = 32 * 1024;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Record {
    /// The first record of a thread. It names the thread's identity and its role.
    Open {
        thread: String,
        renderer: u32,
        unix_ms: u64,
        /// The role of the thread. Only the routes of this role may receive its data.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        role: Option<String>,
        /// The version of Skein that created the thread.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        version: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        forked_from: Option<Origin>,
    },
    /// The terms of the thread from this record on.
    Terms(Box<Terms>),
    /// The instruction files loaded for this thread from this record on. They are untrusted
    /// guidance, not authority. Written before a request uses them.
    Instructions {
        instructions: Vec<crate::instructions::Instruction>,
    },
    /// A message in the conversation.
    Say {
        text: String,
        /// The author of the message. Unknown for threads from older versions.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        by: Option<Speaker>,
        /// Piped input that accompanied the message. It is never attributed to the author.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        piped: Option<String>,
        /// Attached images.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        pictures: Vec<Picture>,
        /// The ID of the note, if the message was sent while the thread was working.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        note: Option<String>,
        /// Subagents the user requested for this message. Recorded so that a retry includes them.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        with: Vec<String>,
        /// Addresses that a web subagent can open from here on, numbered consecutively.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        offers: Vec<String>,
        /// The number of records the sender had seen, if known. The same message with the same
        /// number is a duplicate request.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        after: Option<u64>,
    },
    Intent {
        id: String,
        effect: Effect,
    },
    Receipt {
        id: String,
        duration_ms: u64,
        outcome: Outcome,
    },
    /// Files that undo cannot restore if the next command changes them, because there was no space
    /// for copies.
    NotCopied {
        files: u64,
        bytes: u64,
    },
    /// The files changed by a command. Written before its receipt, so that a result never exists
    /// without its changes.
    Changed {
        id: String,
        files: Vec<Change>,
        /// Why the list may be incomplete or include changes made by something else.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        doubt: Option<String>,
        /// Untracked files it created, because Git ignores them or they can be regenerated. Names
        /// only.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        ignored: Vec<String>,
        /// Files of this kind that it deleted. Undo cannot restore them.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        lost: Vec<String>,
    },
    /// A web page, available to the model from here on as `NUMBER.txt`. Its links are numbered
    /// consecutively after the addresses already known. Written before the receipt.
    Page {
        id: String,
        number: u64,
        /// The redirects followed within the site. The last entry is the address of the page.
        way: Vec<String>,
        /// When the site was contacted, and whether the page was reused from another subagent.
        read_at: u64,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        shared: bool,
        /// The hash of the original response, before conversion to text.
        sha256: String,
        bytes: u64,
        /// The number of elements omitted because the page hides them.
        #[serde(default, skip_serializing_if = "is_zero")]
        hidden: u32,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        dated: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        title: Option<String>,
        /// Empty if the page only redirects to another site.
        text: String,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        links: Vec<String>,
    },
    /// The results of a search, available to the model from here on as `sNUMBER.txt`. Written
    /// before the receipt. The addresses are numbered like those of a page.
    Search {
        id: String,
        number: u64,
        /// The name of the search service in the settings.
        by: String,
        /// The queries, verbatim.
        queries: Vec<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        goal: Option<String>,
        /// When the service was contacted, and whether the results were reused from earlier in the
        /// turn.
        asked_at: u64,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        shared: bool,
        pages: u32,
        text: String,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        links: Vec<String>,
    },
    /// The user undid the changes of a turn.
    Undone {
        files: Vec<String>,
        /// The beginning of the message that started that turn, and the commands it ran.
        asked: String,
        commands: Vec<String>,
    },
    /// Context was freed up: the output of earlier commands is no longer sent. It remains in the
    /// journal.
    Shortened {
        /// Set if Skein did this automatically, as configured in the route or for a subagent, and
        /// kept the most recent output.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        kept: Option<Newest>,
    },
    /// The turn ended without an answer, and Skein was able to record the reason.
    End {
        why: Why,
        detail: String,
    },
    /// A persistent question waiting for the user's answer. Clarification (`choice`) accepts
    /// numbered options or free text; permission requests (`permission`) require an explicit
    /// numbered choice.
    Ask {
        id: String,
        ask_kind: AskKind,
        title: String,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        facts: Vec<(String, String)>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        choices: Vec<(String, String)>,
        waits: String,
        /// The open tool intent paused on this question, if triggered by a model tool call
        /// (`ask_user`).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        tool_intent_id: Option<String>,
    },
    /// The user's recorded answer to the open `Ask` record with the same `id`.
    Answer {
        id: String,
        /// The index of the chosen option in `choices`. The command line and the model see it as a
        /// number that starts at 1.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        choice: Option<usize>,
        text: String,
        /// The label of the permission that the user granted in an older record. New records use
        /// `decision` instead; the field stays readable.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        granted: Option<String>,
        /// The typed answer to a permission request. New records write this field.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        decision: Option<PermissionDecision>,
    },
    /// The open `Ask` record was withdrawn (for example when the user stopped the thread).
    Withdraw {
        id: String,
        why: String,
    },
}

/// Distinguishes clarification questions from permission requests so consent is never inferred from
/// text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AskKind {
    /// Clarification question: accepts either a numbered choice or free text.
    Choice,
    /// Permission request: requires an explicit numbered choice and never accepts free text.
    Permission,
}

/// A typed answer to a permission request.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PermissionDecision {
    Allow,
    Deny,
    Cancel,
}

impl PermissionDecision {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Allow => "allow",
            Self::Deny => "deny",
            Self::Cancel => "cancel",
        }
    }

    /// Classify a choice label for a permission request without relying on free text.
    pub fn from_label(label: &str) -> Self {
        let lower = label.to_ascii_lowercase();
        if lower.starts_with("cancel") {
            Self::Cancel
        } else if lower.starts_with("deny")
            || lower.starts_with("refuse")
            || lower.starts_with("no")
        {
            Self::Deny
        } else {
            Self::Allow
        }
    }
}

/// Snapshot of the currently unanswered `Record::Ask` in a thread.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OpenAsk {
    pub id: String,
    pub kind: AskKind,
    pub title: String,
    pub facts: Vec<(String, String)>,
    pub choices: Vec<(String, String)>,
    pub waits: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool_intent_id: Option<String>,
}

fn is_zero(n: &u32) -> bool {
    *n == 0
}

/// The command output that is still sent: everything after the first `after` records, about this
/// many tokens.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Newest {
    pub after: u64,
    pub tokens: u64,
}

impl Record {
    /// A message from the user.
    pub fn say(text: impl Into<String>) -> Self {
        Self::Say {
            text: text.into(),
            by: Some(Speaker::Owner),
            piped: None,
            pictures: Vec::new(),
            note: None,
            with: Vec::new(),
            offers: Vec::new(),
            after: None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Speaker {
    /// The user who runs Skein. A program running as that user cannot be distinguished from them.
    Owner,
    /// The question itself was piped in.
    Piped,
    /// The lead of this subagent.
    Lead,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Why {
    /// Stopped deliberately by the user.
    Stopped,
    /// A limit was reached.
    Limit,
    /// A step failed.
    Failed,
}

/// The source of the copied records at the beginning of a fork.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Origin {
    pub thread: String,
    /// The number of copied records, not including the first.
    pub records: u64,
    /// The cost of what was not copied, if the copy ends before one of the messages. It still
    /// counts towards the spending threshold.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub not_copied: Option<Spend>,
}

/// The part of a thread to copy.
#[derive(Debug, Clone)]
pub struct Part {
    /// The number of records to copy, including the first.
    pub records: usize,
    pub not_copied: Spend,
    /// The positions of later records that also apply to the copied ones.
    pub also: Vec<usize>,
}

/// Serialize a `Record` with an optional leading `"at"` timestamp, producing byte-identical JSON to
/// a flattened `{at, ...record}` struct without `#[serde(flatten)]` buffering or codegen overhead.
fn serialize_stamped(at: Option<u64>, record: &Record) -> Result<Vec<u8>, serde_json::Error> {
    let raw = serde_json::to_vec(record)?;
    let Some(ms) = at else {
        return Ok(raw);
    };
    if raw.first() != Some(&b'{') {
        return Ok(raw);
    }
    let prefix = format!("{{\"at\":{ms},");
    let mut out = Vec::with_capacity(prefix.len() + raw.len() - 1);
    out.extend_from_slice(prefix.as_bytes());
    out.extend_from_slice(&raw[1..]);
    Ok(out)
}

/// Deserialize a `{at?, ...record}` frame without `#[serde(flatten)]` outer `Content` buffering.
/// Fast-paths canonical `{"at":<u64>,...}` and unstamped records; falls back to duplicate-checked
/// `Map` extraction for arbitrary key ordering or whitespace.
fn deserialize_stamped(bytes: &[u8]) -> Result<(Option<u64>, Record), String> {
    if let Some(rest) = bytes.strip_prefix(b"{\"at\":") {
        let digits_end = rest.iter().take_while(|b| b.is_ascii_digit()).count();
        let valid_number = digits_end > 0 && (digits_end == 1 || rest[0] != b'0');
        if valid_number && rest.get(digits_end) == Some(&b',') {
            if let Ok(ms) = std::str::from_utf8(&rest[..digits_end])
                .expect("ASCII digits are valid UTF-8")
                .parse::<u64>()
            {
                let mut reader = std::io::Read::chain(&b"{"[..], &rest[digits_end + 1..]);
                return serde_json::from_reader::<_, Record>(&mut reader)
                    .map(|record| (Some(ms), record))
                    .map_err(|e| e.to_string());
            }
        }
    } else if let Ok(record) = serde_json::from_slice::<Record>(bytes) {
        return Ok((None, record));
    }
    let text = std::str::from_utf8(bytes).map_err(|e| e.to_string())?;
    crate::config::validate_no_duplicate_json_keys(text)?;
    let mut map: serde_json::Map<String, Value> =
        serde_json::from_str(text).map_err(|e| e.to_string())?;
    let at = match map.remove("at") {
        None | Some(Value::Null) => None,
        Some(v) => Some(
            v.as_u64()
                .ok_or_else(|| "invalid `at` timestamp".to_string())?,
        ),
    };
    let record: Record = serde_json::from_value(Value::Object(map)).map_err(|e| e.to_string())?;
    Ok((at, record))
}

/// The time now, in milliseconds since 1970.
pub(crate) fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}

/// An action whose outcome Skein has to determine.
// Few records are in memory at the same time, so the size of a price does not matter.
#[allow(clippy::large_enum_variant)]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "effect", rename_all = "snake_case")]
pub enum Effect {
    Model(ModelRequest),
    Tool(ToolCall),
    /// A request to a search service, as part of a tool call.
    Search(search::Sent),
    /// Renewal of the ChatGPT sign-in. This is a network request, but not an inference request. Its
    /// result is stored in the credential file, so a missing receipt does not block anything.
    Renewal {
        url: String,
    },
}

/// Checks whether an outcome has the right type for an action.
type OutcomeCheck = fn(&Outcome) -> bool;

impl Effect {
    fn fitting_outcome(&self) -> OutcomeCheck {
        match self {
            Self::Model(_) => |o| matches!(o, Outcome::Model(_)),
            Self::Tool(_) => |o| matches!(o, Outcome::Tool(_)),
            Self::Search(_) => |o| matches!(o, Outcome::Search(_)),
            Self::Renewal { .. } => |o| matches!(o, Outcome::Renewal { .. }),
        }
    }
}

/// Everything needed, together with the earlier records, to rebuild the request byte for byte.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModelRequest {
    #[serde(default)]
    pub api: Api,
    pub base_url: String,
    /// How the request is billed. Not recorded by older versions.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub billing: Option<Billing>,
    pub system: Option<String>,
    /// The request body without its messages.
    pub params: Value,
    pub request_sha256: String,
    /// The price in the route file at the time of the request. Later price changes do not affect
    /// it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub price: Option<PriceConfig>,
    /// The amount reserved by a strict spending cap. Such caps no longer exist, so this is zero in
    /// new records and is kept only to read old ones.
    pub reserved: PicoUsd,
}

impl ModelRequest {
    /// Whether the request may have cost money if its outcome is unknown. Never true for
    /// subscriptions.
    pub fn may_cost(&self) -> bool {
        self.api == Api::Chat
    }
}

/// The result of an action.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "outcome", rename_all = "snake_case")]
pub enum Outcome {
    Model(Box<ModelReply>),
    Tool(ToolResult),
    Search(search::Ended),
    /// `sent` is false if nothing was sent over the network.
    Renewal {
        sent: bool,
        error: Option<String>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ToolResult {
    /// False if Skein rejected the call without running anything.
    pub ran: bool,
    pub error: Option<String>,
    /// The exact text shown to the model.
    pub content: String,
    /// The resources used by the command. The system reports them once, when it ends. Not recorded
    /// by older versions.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub used: Option<Used>,
}

/// The resources used by a command and its child processes, as reported by the operating system.
/// The actual usage can be higher: processes that detached from the command and ended before it are
/// missing, as are the children of a process that later replaced itself using `exec`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Used {
    /// User and system CPU time, summed over all cores.
    pub user_us: u64,
    pub system_us: u64,
    /// The peak memory of the largest process, not of all processes together. Unknown if processes
    /// had to be killed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub peak_rss_bytes: Option<u64>,
}

impl Used {
    /// The CPU time in milliseconds, summed over all cores.
    pub fn cpu_ms(&self) -> u64 {
        self.user_us.saturating_add(self.system_us) / 1000
    }
}

/// What the thread needs in order to continue.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Next {
    /// The next message from the user.
    Wait,
    /// The user's answer to the currently open `Record::Ask`.
    WaitAnswer,
    /// The model must be called with the conversation so far.
    CallModel,
    /// Tool calls that were requested but never started, and whose permissions still apply.
    RunTools(Vec<ToolCall>),
}

/// The stored form of a record that is too large for the log.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct BlobRef {
    blob: String,
    len: u64,
}

/// The records of a thread and the state that they imply.
#[derive(Debug, Default)]
pub struct Thread {
    pub records: Vec<Record>,
    /// The frame hash of each record. Empty for a thread that is not stored.
    pub shas: Vec<String>,
    /// The time each record was written, if known.
    pub times: Vec<Option<u64>>,
    /// Maps each action ID to its outcome type and whether it has a receipt.
    effects: HashMap<String, (OutcomeCheck, bool)>,
    /// Question IDs already recorded in this thread (prevents duplicate IDs and stale answers).
    seen_asks: HashSet<String>,
    /// The currently unanswered question, if any.
    active_ask: Option<OpenAsk>,
    /// The current terms, derived once during replay.
    current_terms: Option<Terms>,
    /// The terms in force after each record, as an index into `terms_list` (0 = none yet).
    terms_at: Vec<usize>,
    /// Every recorded terms value in order.
    terms_list: Vec<Terms>,
}

impl Thread {
    /// Verify that a record is consistent with the preceding ones without mutating the thread.
    fn check(&self, r: &Record) -> Result<(), String> {
        match r {
            Record::Open {
                renderer, thread, ..
            } if self.records.is_empty() => {
                // The ID is used as a file name outside the thread's directory, so only the format
                // generated by Skein is accepted.
                let hex = |b: u8| b.is_ascii_digit() || (b'a'..=b'f').contains(&b);
                if !thread.is_empty() && !(thread.len() == 32 && thread.bytes().all(hex)) {
                    return Err("malformed thread id".to_string());
                }
                if *renderer != RENDERER {
                    return Err(format!("unsupported renderer version {renderer}"));
                }
            }
            _ if self.records.is_empty() => return Err("journal does not start with open".into()),
            Record::Open { .. } => return Err("second open record".into()),
            Record::Say { .. }
            | Record::Terms(_)
            | Record::Instructions { .. }
            | Record::End { .. } => {}
            Record::Changed { .. } | Record::Undone { .. } | Record::Shortened { .. } => {}
            Record::NotCopied { .. } => {}
            Record::Page { .. } | Record::Search { .. } => {}
            Record::Intent { id, .. } => {
                if self.effects.contains_key(id) {
                    return Err(format!("duplicate effect id rejected: {id}"));
                }
            }
            Record::Receipt { id, outcome, .. } => match self.effects.get(id) {
                Some((fits, done)) if !*done && fits(outcome) => {}
                _ => return Err(format!("receipt without a matching open intent: {id}")),
            },
            Record::Ask {
                id,
                ask_kind,
                title,
                choices,
                ..
            } => {
                if id.trim().is_empty() {
                    return Err("question id must not be empty".into());
                }
                if self.seen_asks.contains(id) {
                    return Err(format!("duplicate question id rejected: {id}"));
                }
                if self.active_ask.is_some() {
                    return Err("cannot open a second question while another is unanswered".into());
                }
                if title.trim().is_empty() {
                    return Err("question title must not be empty".into());
                }
                if *ask_kind == AskKind::Permission && choices.is_empty() {
                    return Err("permission request must provide explicit numbered choices".into());
                }
            }
            Record::Answer {
                id,
                choice,
                text,
                decision,
                ..
            } => {
                let Some(open) = &self.active_ask else {
                    return Err(format!("stale_question: question {id:?} is not open"));
                };
                if open.id != *id {
                    return Err(format!(
                        "stale_question: question {id:?} does not match the open question {:?}",
                        open.id
                    ));
                }
                if let Some(index) = choice {
                    if *index >= open.choices.len() {
                        return Err(format!(
                            "invalid_choice: option {} does not exist (1..={})",
                            index + 1,
                            open.choices.len()
                        ));
                    }
                } else if open.kind == AskKind::Permission {
                    return Err(
                        "permission_requires_choice: permission requests require an explicit numbered choice; free text cannot grant consent"
                            .into(),
                    );
                } else if text.trim().is_empty() {
                    return Err("empty_answer: provide a numbered choice or non-empty text".into());
                }
                if decision.is_some() && open.kind != AskKind::Permission {
                    return Err(
                        "permission_decision: only permission requests have a typed decision"
                            .into(),
                    );
                }
            }
            Record::Withdraw { id, .. } => {
                let Some(open) = &self.active_ask else {
                    return Err(format!("stale_question: question {id:?} is not open"));
                };
                if open.id != *id {
                    return Err(format!(
                        "stale_question: question {id:?} does not match the open question {:?}",
                        open.id
                    ));
                }
            }
        }
        Ok(())
    }

    /// Apply a previously validated record to the in-memory thread state.
    fn push_checked(&mut self, r: Record) {
        match &r {
            Record::Intent { id, effect } => {
                self.effects
                    .insert(id.clone(), (effect.fitting_outcome(), false));
            }
            Record::Receipt { id, .. } => {
                if let Some((_, done)) = self.effects.get_mut(id) {
                    *done = true;
                }
            }
            Record::Ask {
                id,
                ask_kind,
                title,
                facts,
                choices,
                waits,
                tool_intent_id,
            } => {
                self.seen_asks.insert(id.clone());
                self.active_ask = Some(OpenAsk {
                    id: id.clone(),
                    kind: *ask_kind,
                    title: title.clone(),
                    facts: facts.clone(),
                    choices: choices.clone(),
                    waits: waits.clone(),
                    tool_intent_id: tool_intent_id.clone(),
                });
            }
            Record::Answer { .. } | Record::Withdraw { .. } => {
                self.active_ask = None;
            }
            Record::Terms(t) => {
                let value = (**t).clone();
                self.terms_list.push(value.clone());
                self.current_terms = Some(value);
            }
            _ => {}
        }
        self.terms_at.push(self.terms_list.len());
        self.records.push(r);
    }

    /// The currently unanswered question in this thread, if any.
    pub fn open_ask(&self) -> Option<&OpenAsk> {
        self.active_ask.as_ref()
    }

    /// Whether a question with `id` has ever been recorded in this thread.
    pub fn has_ask(&self, id: &str) -> bool {
        self.seen_asks.contains(id)
    }

    /// Add a record, if it is consistent with the preceding ones.
    fn add_checked(&mut self, r: Record) -> Result<(), String> {
        self.check(&r)?;
        self.push_checked(r);
        Ok(())
    }

    /// The identity of the thread, or an empty string for a thread that is only in memory.
    pub fn id(&self) -> &str {
        match self.records.first() {
            Some(Record::Open { thread, .. }) => thread,
            _ => "",
        }
    }

    /// The role that was recorded when the thread was opened.
    pub fn role(&self) -> Option<&str> {
        match self.records.first() {
            Some(Record::Open { role, .. }) => role.as_deref(),
            _ => None,
        }
    }

    /// The current terms. `None` for threads that predate recorded terms.
    pub fn terms(&self) -> Option<&Terms> {
        self.current_terms.as_ref()
    }

    /// The terms in force when the thread had `count` records, or its first terms if it had none by
    /// then.
    pub fn terms_seen(&self, count: usize) -> Option<&Terms> {
        self.terms_before(count).or_else(|| self.terms_list.first())
    }

    /// The terms in force immediately before record `index`.
    pub fn terms_before(&self, index: usize) -> Option<&Terms> {
        let count = if index == 0 {
            0
        } else {
            self.terms_at.get(index - 1).copied().unwrap_or(0)
        };
        count
            .checked_sub(1)
            .and_then(|last| self.terms_list.get(last))
    }

    /// Whether images are still included in requests.
    pub fn shows_pictures(&self) -> bool {
        let new = self
            .records
            .iter()
            .skip(last_shortened(&self.records).map_or(0, |s| s.1));
        new.into_iter()
            .any(|r| matches!(r, Record::Say { pictures, .. } if !pictures.is_empty()))
    }

    /// Whether a request made when the thread had `after` records was already accepted: the next
    /// record is the same message with the same attachments or, for a request without a message,
    /// work resumed. Returns an error if something else happened. This way, a request is carried
    /// out only once, however often it is submitted.
    pub fn has_taken(
        &self,
        after: u64,
        say: Option<(&str, Option<&str>, &[Picture])>,
    ) -> Result<bool, String> {
        let new = usize::try_from(after)
            .ok()
            .and_then(|n| self.records.get(n..));
        // Messages that were waiting during the previous turn are recorded before a new one.
        let aside = |r: &&Record| {
            matches!(
                r,
                Record::Open { .. } | Record::Terms(_) | Record::Say { note: Some(_), .. }
            )
        };
        let next = new.map(|new| new.iter().find(|r| !aside(r)));
        match (next, say) {
            // The thread has only been opened. Later on, changed terms alone also count as a
            // change, because the sender has not seen them.
            (Some(None), _) if after == 0 || new.is_some_and(<[Record]>::is_empty) => Ok(false),
            (
                Some(Some(Record::Say {
                    text,
                    piped,
                    pictures,
                    ..
                })),
                Some(words),
            ) if (text.as_str(), piped.as_deref(), pictures.as_slice()) == words => Ok(true),
            (Some(Some(Record::Intent { .. })), None) => Ok(true),
            _ => Err("the thread has changed since it was displayed; nothing was sent".to_string()),
        }
    }

    /// Whether this message, with its attachments, was recorded from a sender that had seen the
    /// first `after` records. Someone deliberately sending the same message again has seen more
    /// records.
    pub fn has_said(&self, after: u64, words: (&str, Option<&str>, &[Picture])) -> bool {
        self.records.iter().any(|r| {
            matches!(r, Record::Say { text, piped, pictures, after: Some(a), .. }
                if *a == after && (text.as_str(), piped.as_deref(), pictures.as_slice()) == words)
        })
    }

    /// Whether a message with this note ID is recorded.
    pub fn has_note(&self, id: &str) -> bool {
        self.records
            .iter()
            .any(|r| matches!(r, Record::Say { note: Some(n), .. } if n == id))
    }

    /// Whether an action with this ID has no receipt yet.
    pub fn is_open(&self, id: &str) -> bool {
        self.effects.get(id).is_some_and(|(_, done)| !done)
    }

    /// Whether the last action is a request that may cost money and has no response.
    pub fn awaits_reply(&self) -> bool {
        let last = self.records.iter().rev().find_map(|r| match r {
            Record::Intent { id, effect } => Some((id, effect)),
            _ => None,
        });
        last.is_some_and(|(id, e)| {
            matches!(e, Effect::Model(m) if m.may_cost()) && self.is_open(id)
        })
    }

    /// Whether an action with this ID was recorded, whether or not it has a receipt yet.
    pub fn has_effect(&self, id: &str) -> bool {
        self.effects.contains_key(id)
    }

    /// The positions of the messages that started a turn. Messages sent while the thread was
    /// working belong to the same turn.
    pub fn turn_starts(&self) -> Vec<usize> {
        let mut answered = false;
        let mut out = Vec::new();
        for (i, r) in self.records.iter().enumerate() {
            match r {
                Record::Receipt {
                    outcome: Outcome::Model(m),
                    ..
                } => answered = m.status == ReplyStatus::Completed && m.tool_calls.is_empty(),
                Record::Say { note, .. } if note.is_none() || answered => {
                    out.push(i);
                    answered = false;
                }
                _ => {}
            }
        }
        out
    }

    /// Where a copy ends that contains nothing sent with the message at `start`: before the
    /// settings recorded for it, and before unread messages that were sent together with it.
    pub fn before_message(&self, start: usize) -> usize {
        let belongs =
            |r: &Record| matches!(r, Record::Terms(_) | Record::Say { note: Some(_), .. });
        let before = self.records[..start].iter().rposition(|r| !belongs(r));
        before.map_or(start, |i| i + 1)
    }

    /// The end of the last turn that had ended after the first `known` records.
    pub fn end_of_last_turn(&self, known: usize) -> Option<usize> {
        // Terms, omissions and undos do not belong to the work of a turn.
        let separate = |r: &Record| {
            matches!(
                r,
                Record::Terms(_) | Record::Shortened { .. } | Record::Undone { .. }
            )
        };
        let starts = self.turn_starts();
        let ends = starts
            .iter()
            .skip(1)
            .map(|&next| self.before_message(next))
            .chain([self.records.len()]);
        let work_ends = |end: usize| {
            let last = self.records[..end].iter().rposition(|r| !separate(r));
            last.map_or(0, |i| i + 1)
        };
        let ended = |end: &usize| work_ends(*end) <= known;
        let end = ends.take(starts.len()).take_while(ended).last();
        end.map(|end| end.min(known))
    }

    /// The positions of records after `end` that revert changes made before it.
    pub fn undone_after(&self, end: usize) -> Vec<usize> {
        let copied = |id: &String| {
            let is = |r: &Record| matches!(r, Record::Intent { id: i, .. } if i == id);
            self.records[..end].iter().any(is)
        };
        let applies = |r: &Record| match r {
            Record::Undone { commands, .. } => commands.iter().any(copied),
            _ => false,
        };
        (end..self.records.len())
            .filter(|&i| applies(&self.records[i]))
            .collect()
    }

    /// Actions with an intent but no receipt, whose outcome is unknown.
    pub fn open_effects(&self) -> Vec<&str> {
        self.records
            .iter()
            .filter_map(|r| match r {
                Record::Intent { id, .. } if !self.effects[id].1 => Some(id.as_str()),
                _ => None,
            })
            .collect()
    }

    /// The last command that was started and has no result, with its start time.
    pub fn open_command(&self) -> Option<(String, Option<u64>)> {
        self.records
            .iter()
            .zip(&self.times)
            .rev()
            .find_map(|(r, at)| match r {
                Record::Intent {
                    id,
                    effect: Effect::Tool(_),
                } if self.is_open(id) => Some((id.clone(), *at)),
                _ => None,
            })
    }

    /// The last tool call without a result, with its start time.
    pub fn open_call(&self) -> Option<(&ToolCallFunction, Option<u64>)> {
        self.records
            .iter()
            .zip(&self.times)
            .rev()
            .find_map(|(r, at)| match r {
                Record::Intent {
                    id,
                    effect: Effect::Tool(call),
                } if self.is_open(id) => Some((&call.function, *at)),
                _ => None,
            })
    }

    /// The time of the last record, if known.
    pub fn last_time(&self) -> Option<u64> {
        self.times.iter().rev().find_map(|at| *at)
    }

    /// Whether the latest model request was sent, or may have been sent, without a usable response.
    /// Repeating it could cost money twice, so the user decides.
    pub fn last_call_unanswered(&self) -> bool {
        for record in self.records.iter().rev() {
            match record {
                Record::Say { .. } => return false,
                Record::Intent {
                    effect: Effect::Model(_),
                    ..
                } => return true,
                Record::Receipt {
                    outcome: Outcome::Model(reply),
                    ..
                } => return !matches!(reply.status, ReplyStatus::Completed | ReplyStatus::NotSent),
                _ => {}
            }
        }
        false
    }

    /// Count model requests and tool calls already recorded in the current turn so resuming after a
    /// clarification pause enforces the per-turn `max_requests` and `max_tool_calls` limits.
    pub fn current_turn_counts(&self) -> (u32, u32) {
        let start = self.turn_starts().last().copied().unwrap_or(0);
        let records = &self.records[start..];
        let was_not_sent = |id: &str| {
            records.iter().any(|record| {
                matches!(
                    record,
                    Record::Receipt {
                        id: receipt_id,
                        outcome: Outcome::Model(reply),
                        ..
                    } if receipt_id == id && reply.status == ReplyStatus::NotSent
                )
            })
        };
        let mut requests = 0u32;
        let mut tools = 0u32;
        for record in records {
            match record {
                Record::Intent {
                    id,
                    effect: Effect::Model(_),
                } if !was_not_sent(id) => requests = requests.saturating_add(1),
                Record::Intent {
                    effect: Effect::Tool(_),
                    ..
                } => tools = tools.saturating_add(1),
                _ => {}
            }
        }
        (requests, tools)
    }

    /// What the thread needs in order to continue.
    pub fn next(&self) -> Next {
        if self.active_ask.is_some() {
            return Next::WaitAnswer;
        }
        for (i, r) in self.records.iter().enumerate().rev() {
            match r {
                Record::Say { .. } => return Next::CallModel,
                Record::Receipt {
                    outcome: Outcome::Model(reply),
                    ..
                } if reply.status == ReplyStatus::Completed => {
                    if reply.tool_calls.is_empty() {
                        return Next::Wait;
                    }
                    // A command requested under earlier access must not run after the thread gained
                    // authority, and it must not run in another directory.
                    let then = self.terms_before(i);
                    let now = self.terms();
                    let changed = match (then, now) {
                        (Some(then), Some(now)) => {
                            then.folder != now.folder || now.access.increases(&then.access)
                        }
                        (None, Some(_)) => true,
                        _ => false,
                    };
                    if changed {
                        return Next::CallModel;
                    }
                    let answered: HashSet<&str> = answers(&self.records[i + 1..])
                        .filter_map(|record| match record {
                            Record::Intent {
                                effect: Effect::Tool(call),
                                ..
                            } => Some(call.id.as_str()),
                            _ => None,
                        })
                        .collect();
                    let pending: Vec<ToolCall> = reply
                        .tool_calls
                        .iter()
                        .filter(|call| !answered.contains(call.id.as_str()))
                        .cloned()
                        .collect();
                    return if pending.is_empty() {
                        Next::CallModel
                    } else {
                        Next::RunTools(pending)
                    };
                }
                _ => {}
            }
        }
        Next::Wait
    }
}

/// The records that can contain results for the tool calls of a response: up to the next message or
/// response.
fn answers(after: &[Record]) -> impl Iterator<Item = &Record> {
    after.iter().take_while(|r| match r {
        Record::Say { .. } => false,
        Record::Receipt {
            outcome: Outcome::Model(m),
            ..
        } => m.status != ReplyStatus::Completed,
        _ => true,
    })
}

/// The results of a response's tool calls, and their positions in `after`, in call order.
///
/// If the process was killed between `Record::Answer`/`Record::Withdraw` and the corresponding
/// `ask_user` `Record::Receipt`, the structured answer is recovered deterministically from the
/// journal so user input is never lost. The records are read once for all calls.
fn tool_answers(after: &[Record], calls: &[ToolCall]) -> Vec<(Option<usize>, String)> {
    let mut intents: HashMap<&str, &str> = HashMap::new();
    let mut receipts: HashMap<&str, (usize, &str)> = HashMap::new();
    let mut open: HashMap<&str, OpenAsk> = HashMap::new();
    let mut open_ids: HashMap<&str, &str> = HashMap::new();
    let mut asked: HashMap<&str, (usize, String)> = HashMap::new();
    for (at, record) in answers(after).enumerate() {
        match record {
            Record::Intent {
                id,
                effect: Effect::Tool(call),
            } => {
                intents.entry(call.id.as_str()).or_insert(id.as_str());
            }
            Record::Receipt {
                id,
                outcome: Outcome::Tool(t),
                ..
            } => {
                receipts
                    .entry(id.as_str())
                    .or_insert((at, t.content.as_str()));
            }
            Record::Ask {
                id,
                ask_kind,
                title,
                facts,
                choices,
                waits,
                tool_intent_id,
            } => {
                if let Some(intent) = tool_intent_id.as_deref() {
                    if let Some(old) = open.insert(
                        intent,
                        OpenAsk {
                            id: id.clone(),
                            kind: *ask_kind,
                            title: title.clone(),
                            facts: facts.clone(),
                            choices: choices.clone(),
                            waits: waits.clone(),
                            tool_intent_id: tool_intent_id.clone(),
                        },
                    ) {
                        open_ids.remove(old.id.as_str());
                    }
                    open_ids.insert(id.as_str(), intent);
                }
            }
            Record::Answer {
                id, choice, text, ..
            } => {
                if let Some(intent) = open_ids.get(id.as_str()) {
                    if !asked.contains_key(intent) {
                        if let Some(ask) = open.get(intent) {
                            asked.insert(
                                intent,
                                (
                                    at,
                                    crate::clarify::format_answer_for_model(ask, *choice, text),
                                ),
                            );
                        }
                    }
                }
            }
            Record::Withdraw { id, why } => {
                if let Some(intent) = open_ids.get(id.as_str()) {
                    asked.entry(intent).or_insert_with(|| {
                        (
                            at,
                            json!({"error": format!("stopped_by_owner: {why}")}).to_string(),
                        )
                    });
                }
            }
            _ => {}
        }
    }
    calls
        .iter()
        .map(|call| {
            let Some(&intent) = intents.get(call.id.as_str()) else {
                return (
                    None,
                    json!({"error": crate::prompts::runtime::TOOL_NOT_RUN}).to_string(),
                );
            };
            if let Some(&(at, content)) = receipts.get(intent) {
                return (Some(at), content.to_string());
            }
            if let Some((at, text)) = asked.get(intent) {
                return (Some(*at), text.clone());
            }
            (None, unknown())
        })
        .collect()
}

/// The tool result for an action whose outcome was not recorded.
fn unknown() -> String {
    json!({"error": crate::prompts::runtime::TOOL_OUTCOME_UNKNOWN}).to_string()
}

/// The last group of subagents started for a question before the model responded, with their
/// result, if known.
pub(crate) fn first_sent(after: &[Record]) -> Option<(&ToolCall, Option<&ToolResult>)> {
    let (id, call) = answers(after)
        .filter_map(|r| match r {
            Record::Intent {
                id,
                effect: Effect::Tool(c),
            } => Some((id, c)),
            _ => None,
        })
        .last()?;
    let result = answers(after).find_map(|r| match r {
        Record::Receipt {
            id: of,
            outcome: Outcome::Tool(t),
            ..
        } if of == id => Some(t),
        _ => None,
    });
    Some((call, result))
}

/// A tool result without the command's output, or `None` if this would save little. The exit status
/// is kept. `by_user`: requested by the user and not done automatically.
pub fn shortened(content: &str, by_user: bool) -> Option<String> {
    shortened_for(content, by_user, crate::prompts::PromptVersion::CURRENT)
}

/// Like `shortened`, with the wording of the given prompt version.
pub(crate) fn shortened_for(
    content: &str,
    by_user: bool,
    version: crate::prompts::PromptVersion,
) -> Option<String> {
    let mut value: Value = serde_json::from_str(content).ok()?;
    let output = value["output"]
        .as_str()
        .filter(|output| output.len() > 300)?;
    let replacement = crate::prompts::runtime::shortened_output(
        output.lines().count(),
        output.len(),
        value["omitted_bytes"].as_u64(),
        by_user,
        version,
    );
    value["output"] = json!(replacement);
    // The omitted byte count refers to an omission within the output that is now removed.
    value.as_object_mut()?.remove("omitted_bytes");
    Some(value.to_string())
}

/// One turn of the conversation as seen by the model, independent of the API format.
pub enum Turn<'a> {
    /// With attached images.
    User(Cow<'a, str>, &'a [Picture]),
    /// With the request that produced it.
    Reply(&'a ModelReply, Option<&'a ModelRequest>),
    Answer(&'a ToolCall, String),
}

/// The position where output was last omitted, the record before which output is omitted since, and
/// whether the user requested it.
pub(crate) fn last_shortened(records: &[Record]) -> Option<(usize, usize, bool)> {
    records.iter().enumerate().rev().find_map(|(i, r)| match r {
        Record::Shortened { kept: None } => Some((i, i, true)),
        Record::Shortened { kept: Some(k) } => {
            Some((i, usize::try_from(k.after).map_or(i, |a| a.min(i)), false))
        }
        _ => None,
    })
}

/// The most recent output that fits into `room` tokens, estimated by length, if that leaves older
/// output to omit. Output after the last response is always kept, because the model has not seen it
/// yet.
pub fn newest(records: &[Record], room: u64) -> Option<Newest> {
    let before = last_shortened(records).map_or(0, |s| s.1);
    let saves = |r: &Record| match r {
        Record::Receipt {
            outcome: Outcome::Tool(t),
            ..
        } => {
            shortened(&t.content, false).map(|s| t.content.len().saturating_sub(s.len()) as u64 / 4)
        }
        _ => None,
    };
    let replied = |r: &Record| {
        matches!(
            r,
            Record::Receipt {
                outcome: Outcome::Model(_),
                ..
            }
        )
    };
    let seen = records.iter().rposition(replied).unwrap_or(0);
    let mut kept: Option<Newest> = None;
    for (i, r) in records.iter().enumerate().skip(before).rev() {
        let Some(n) = saves(r) else { continue };
        match &mut kept {
            None => {
                kept = Some(Newest {
                    after: i as u64,
                    tokens: n,
                })
            }
            Some(k) if i > seen || k.tokens + n <= room => {
                *k = Newest {
                    after: i as u64,
                    tokens: k.tokens + n,
                }
            }
            Some(_) => return kept,
        }
    }
    None
}

/// Whether a V2–V4 terms record was written for a subagent. Those versions predate explicit
/// subagent metadata and classified the recorded system prompt; keeping the same rule preserves
/// the exact historical request. V5 never uses this fallback.
fn historical_subagent_terms(terms: &Terms) -> bool {
    terms
        .system
        .as_deref()
        .is_some_and(|s| s.contains("You are a subagent:"))
}

/// The conversation as the model sees it, with the configured omissions applied.
pub(crate) fn turns_for(
    records: &[Record],
    version: crate::prompts::PromptVersion,
) -> Vec<Turn<'_>> {
    let mut out = Vec::new();
    let (short, by_user) = last_shortened(records).map_or((0, true), |s| (s.1, s.2));
    let mut numbers = 0;
    let mut previous_terms: Option<&Terms> = None;
    let latest_instructions = records
        .iter()
        .rposition(|r| matches!(r, Record::Instructions { .. }));
    for (i, r) in records.iter().enumerate() {
        match r {
            Record::Say {
                text,
                by,
                piped,
                pictures,
                offers,
                ..
            } => {
                let mut words = Cow::Borrowed(text.as_str());
                match piped {
                    // The text already identifies the source of each part.
                    Some(p) if *by == Some(Speaker::Lead) => {
                        words.to_mut().push_str(&format!("\n\n{p}"))
                    }
                    // Enclose it, so that it cannot close its own tag and continue in the user's
                    // name.
                    Some(p) => {
                        words.to_mut().push_str(&format!(
                            "\n\n<stdin>\n{}\n</stdin>",
                            p.replace("</", "<\\/")
                        ));
                    }
                    None => {}
                }
                if !offers.is_empty() {
                    words.to_mut().push_str(&format!(
                        "\n\n{}",
                        crate::web::describe_addresses(offers, numbers, version)
                    ));
                    numbers += offers.len();
                }
                if i < short && !pictures.is_empty() {
                    let names: Vec<&str> = pictures.iter().map(|p| p.name.as_str()).collect();
                    words
                        .to_mut()
                        .push_str(&crate::prompts::runtime::omitted_images(
                            &names, by_user, version,
                        ));
                }
                // The subagents that the user requested, and not a response, ran before the first
                // request.
                if let Some((c, back)) = first_sent(&records[i + 1..]) {
                    let back = back.map_or_else(unknown, |t| t.content.clone());
                    words.to_mut().push_str(&format!(
                        "\n\n{}",
                        crate::subagents::results_with_question(c, &back, text, version)
                    ));
                }
                out.push(Turn::User(words, if i < short { &[] } else { pictures }));
            }
            Record::Terms(terms) => {
                let changed = previous_terms
                    .is_none_or(|prev| prev.folder != terms.folder || prev.access != terms.access);
                let skip_subagent = matches!(
                    version,
                    crate::prompts::PromptVersion::V2
                        | crate::prompts::PromptVersion::V3
                        | crate::prompts::PromptVersion::V4
                ) && historical_subagent_terms(terms);
                if changed && !skip_subagent {
                    if let Some(note) = crate::prompts::runtime::access_note(terms, version) {
                        out.push(Turn::User(Cow::Owned(note), &[]));
                    }
                }
                previous_terms = Some(terms);
            }
            Record::Instructions { instructions } => {
                if latest_instructions == Some(i) && version == crate::prompts::PromptVersion::V5 {
                    if let Some(note) =
                        crate::prompts::runtime::instructions_note(instructions, version)
                    {
                        out.push(Turn::User(Cow::Owned(note), &[]));
                    }
                }
            }
            Record::Page { links, .. } | Record::Search { links, .. } => numbers += links.len(),
            // Tell the model that the changes were undone, because it would otherwise assume that
            // its changes are still in place.
            Record::Undone { files, asked, .. } => out.push(Turn::User(
                Cow::Owned(crate::prompts::runtime::undone_changes(
                    asked, files, version,
                )),
                &[],
            )),
            Record::Receipt {
                outcome: Outcome::Model(m),
                ..
            } if m.status == ReplyStatus::Completed => {
                let asked = records[..i].iter().rev().find_map(|r| match r {
                    Record::Intent {
                        effect: Effect::Model(m),
                        ..
                    } => Some(m),
                    _ => None,
                });
                // Text that was added to a request must remain in later ones. Changing the history
                // would invalidate the provider's cache and Claude's reasoning.
                tell_last(&mut out, asked.and_then(|a| a.params[LAST].as_str()));
                out.push(Turn::Reply(m, asked));
                let results = tool_answers(&records[i + 1..], &m.tool_calls);
                out.extend(m.tool_calls.iter().zip(results).map(|(c, (at, whole))| {
                    let is_out = at.is_some_and(|at| i + 1 + at < short);
                    Turn::Answer(
                        c,
                        if c.function.name == crate::subagents::NAME {
                            crate::subagents::for_model(whole, version)
                        } else if is_out {
                            shortened_for(&whole, by_user, version).unwrap_or(whole)
                        } else {
                            whole
                        },
                    )
                }));
            }
            _ => {}
        }
    }
    out
}

/// The name of the parameter that contains the instruction added to the last request of a turn. It
/// is recorded, so that the request can be rebuilt even if the wording changes, but it is not
/// itself sent as a parameter.
pub(crate) const LAST: &str = "last";

/// The instruction to answer now. It is not placed in command output, because that is data, and
/// some models rightly ignore instructions found there.
pub(crate) const ANSWER_NOW: &str = crate::prompts::runtime::ANSWER_NOW;

/// The history as sent with these parameters.
pub(crate) fn sent<'a>(records: &'a [Record], params: &Value) -> Result<Vec<Turn<'a>>, String> {
    let version = crate::prompts::PromptVersion::from_recorded_params(params)?;
    let mut all = turns_for(records, version);
    tell_last(&mut all, params[LAST].as_str());
    Ok(all)
}

/// Add the instruction that was sent with the last request to the end of the history.
fn tell_last(turns: &mut Vec<Turn<'_>>, told: Option<&str>) {
    let Some(told) = told else { return };
    match turns.last_mut() {
        Some(Turn::User(words, _)) => words.to_mut().push_str(&format!("\n\n{told}")),
        _ => turns.push(Turn::User(Cow::Owned(told.to_string()), &[])),
    }
}

/// The results of the tool calls in the last response, by call ID.
pub(crate) fn last_results(records: &[Record]) -> Vec<(String, String)> {
    let last = turns_for(records, crate::prompts::PromptVersion::CURRENT)
        .into_iter()
        .rev()
        .map_while(|t| match t {
            Turn::Answer(call, content) => Some((call.id.clone(), content)),
            _ => None,
        });
    last.collect()
}

/// Build the exact request body for a history. The provider decides how to serialize it.
pub fn request(
    api: Api,
    base_url: &str,
    system: Option<&str>,
    params: &Value,
    records: &[Record],
) -> Result<Vec<u8>, String> {
    crate::provider::request(api, base_url, system, params, records)
}

/// Rebuild the exact request body for the model intent at `index`.
pub fn rebuild_request(records: &[Record], index: usize) -> Result<Vec<u8>, String> {
    match records.get(index) {
        Some(Record::Intent {
            effect: Effect::Model(m),
            ..
        }) => request(
            m.api,
            &m.base_url,
            m.system.as_deref(),
            &m.params,
            &records[..index],
        ),
        _ => Err(format!("record {index} is not a model intent")),
    }
}

/// Read a thread without writing, locking or creating anything.
pub fn read(dir: &Path) -> Result<(Thread, Tail), String> {
    let mut reader = Reader::new(dir);
    let tail = reader.more()?;
    Ok((reader.thread, tail))
}

/// Read only the role recorded in the opening frame of a thread, without reading the full journal.
pub fn read_role(dir: &Path) -> Option<String> {
    let mut file = plain_file(&dir.join(FILE), OpenOptions::new().read(true)).ok()?;
    let mut buf = vec![0u8; 4096];
    let n = file.read(&mut buf).ok()?;
    buf.truncate(n);
    let (frames, _, _) = frame::parse_after(&LAYOUT, &buf, 0, frame::GENESIS);
    let first = frames.first()?;
    let (_, record) = deserialize_stamped(first.payload).ok()?;
    match record {
        Record::Open { role, .. } => role,
        _ => None,
    }
}

/// Reads a thread, and then only the records added since.
pub struct Reader {
    dir: PathBuf,
    pub thread: Thread,
    at: u64,
}

impl Reader {
    pub fn new(dir: &Path) -> Self {
        Self {
            dir: dir.to_path_buf(),
            thread: Thread::default(),
            at: 0,
        }
    }

    /// Read new records. While another process is writing, an incomplete last record is normal.
    pub fn more(&mut self) -> Result<Tail, String> {
        let read_error = |error: std::io::Error| format!("read {FILE}: {error}");
        let mut file =
            plain_file(&self.dir.join(FILE), OpenOptions::new().read(true)).map_err(read_error)?;
        if file.metadata().map_err(read_error)?.len() < self.at {
            return Err(format!(
                "refused_corruption: {FILE} became shorter while it was read"
            ));
        }
        file.seek(SeekFrom::Start(self.at)).map_err(read_error)?;
        let mut raw = Vec::new();
        file.read_to_end(&mut raw).map_err(read_error)?;
        let thread = &mut self.thread;
        let last = thread
            .shas
            .last()
            .map_or(frame::GENESIS, |sha| sha)
            .to_string();
        let (frames, taken, tail) =
            frame::parse_after(&LAYOUT, &raw, thread.shas.len() as u64, &last);
        for frame in frames {
            let bad = |error: String| format!("refused_corruption: record {}: {error}", frame.seq);
            let stored;
            let is_blob_ref = frame.payload.len() < 256 && frame.payload.starts_with(b"{\"blob\":");
            let bytes = match is_blob_ref
                .then(|| serde_json::from_slice::<BlobRef>(frame.payload).ok())
                .flatten()
            {
                Some(reference) => {
                    stored = verify_blob_readonly(&self.dir, &reference.blob, reference.len)
                        .map_err(|error| {
                            format!("refused_dangling_blob (seq={}): {error}", frame.seq)
                        })?;
                    stored.as_slice()
                }
                None => frame.payload,
            };
            let (at, record) = deserialize_stamped(bytes).map_err(bad)?;
            thread.add_checked(record).map_err(bad)?;
            thread.times.push(at);
            thread.shas.push(frame.sha.to_string());
        }
        if !thread.records.is_empty() && thread.id().is_empty() {
            return Err("refused_corruption: a stored thread has no id".to_string());
        }
        let from = self.at;
        self.at += taken as u64;
        Ok(match tail {
            Tail::Clean => Tail::Clean,
            Tail::Torn { offset, detail } => Tail::Torn {
                offset: from + offset,
                detail,
            },
            Tail::Corrupt { offset, detail } => Tail::Corrupt {
                offset: from + offset,
                detail,
            },
        })
    }
}

/// Whether a process is working on this thread. The check does not acquire or create the lock.
pub fn in_use(dir: &Path) -> Result<bool, String> {
    let path = dir.join(LOCK);
    // Opening a file releases this process's POSIX record lock on it, so check the in-process
    // registry before opening the lock file.
    if held_here(&path).is_some() {
        return Ok(true);
    }
    is_locked(&path)
        .map_err(|e| format!("can't determine whether the thread is in use: {LOCK}: {e}"))
}

/// The thread was continued elsewhere. This copy can only be continued as a fork.
pub const COPY: &str = "this is a duplicate or outdated copy of the thread";

pub const OTHER_WRITER: &str = "writer_locked: another process is using this thread";

/// The writer lock of a thread. The POSIX record lock is not inherited by child processes, so
/// starting a program while this lock is held cannot keep the lock after the journal releases it.
/// On Linux, `flock` and POSIX locks are independent, so hold the legacy `flock` too while existing
/// workers may still use it.
struct WriterLock {
    _posix: PosixLock,
    #[cfg(target_os = "linux")]
    _flock: ExclusiveLock,
}

/// Acquire the single writer's lock of a thread.
fn lock(dir: &Path) -> Result<WriterLock, String> {
    let path = dir.join(LOCK);
    let mut how = OpenOptions::new();
    how.create(true).truncate(false).read(true).write(true);
    let posix = hold_path(&path, &mut how, false).map_err(|e| match e.raw_os_error() {
        Some(libc::EAGAIN | libc::EACCES) => OTHER_WRITER.to_string(),
        _ => format!("lock error: {e}"),
    })?;
    #[cfg(target_os = "linux")]
    let flock = ExclusiveLock::try_acquire(&path)
        .map_err(|e| format!("lock error: {e}"))?
        .ok_or_else(|| OTHER_WRITER.to_string())?;
    Ok(WriterLock {
        _posix: posix,
        #[cfg(target_os = "linux")]
        _flock: flock,
    })
}

/// The single writer of a thread, or a thread that exists only in memory.
pub struct Journal {
    thread: Thread,
    /// The directory, log and lock of a stored thread.
    store: Option<(PathBuf, Log, WriterLock)>,
    /// Stored outside the thread: the last action this computer started in it.
    anchor: Option<(PathBuf, String)>,
    /// Called with each record after it has been stored.
    watch: Option<Watch>,
}

/// Called with each record after it has been stored.
pub type Watch = Box<dyn FnMut(&Record)>;

impl Journal {
    /// Create a journal in memory, without any files.
    pub fn in_memory() -> Result<Self, String> {
        let mut journal = Self {
            thread: Thread::default(),
            store: None,
            anchor: None,
            watch: None,
        };
        journal.append(Record::Open {
            thread: String::new(),
            renderer: RENDERER,
            unix_ms: 0,
            role: None,
            version: None,
            forked_from: None,
        })?;
        Ok(journal)
    }

    /// Open a thread for writing, creating it if it does not exist.
    pub fn open(dir: &Path) -> Result<Self, String> {
        Self::open_for(dir, None)
    }

    /// Like `open`, but verifies the role. An existing thread keeps its role.
    pub fn open_for(dir: &Path, role: Option<&str>) -> Result<Self, String> {
        Self::open_or_begin(dir, role, None)
    }

    /// Open a thread for writing, or create it and write its opening record.
    fn open_or_begin(
        dir: &Path,
        role: Option<&str>,
        forked_from: Option<Origin>,
    ) -> Result<Self, String> {
        if v1::exists(dir) {
            return Err("this thread uses an old format that is read-only".to_string());
        }
        DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(dir)
            .map_err(|e| format!("create thread directory: {e}"))?;
        let held = lock(dir)?;
        let path = dir.join(FILE);
        let thread = if path.exists() {
            let (t, tail) = read(dir)?;
            match tail {
                Tail::Clean => t,
                Tail::Torn { detail, .. } => {
                    return Err(format!("the last record is incomplete: {detail}"))
                }
                Tail::Corrupt { detail, .. } => {
                    return Err(format!("refused_corruption: {detail}"))
                }
            }
        } else {
            Thread::default()
        };
        let last = thread
            .shas
            .last()
            .map(|sha| (thread.shas.len() as u64, sha.clone()));
        let log = Log::attach(&path, &LAYOUT, last)?;
        let mut journal = Self {
            thread,
            store: Some((dir.to_path_buf(), log, held)),
            anchor: None,
            watch: None,
        };
        if journal.thread.records.is_empty() {
            let version = Some(env!("CARGO_PKG_VERSION").to_string());
            let role = role.map(str::to_string);
            journal.append(Record::Open {
                thread: random_hex()?,
                renderer: RENDERER,
                unix_ms: now_ms(),
                role,
                version,
                forked_from,
            })?;
        }
        if journal.thread.role() != role {
            return Err(match journal.thread.role() {
                Some(own) => format!("this thread uses role {own:?}"),
                None => "this thread has no role".to_string(),
            });
        }
        Ok(journal)
    }

    /// Open an existing thread and complete any sync that was interrupted.
    pub fn open_existing(dir: &Path, role: Option<&str>) -> Result<Self, String> {
        if !dir.join(FILE).is_file() || !dir.join(LOCK).is_file() {
            return Err("not a live thread: journal or writer lock is missing".to_string());
        }
        let journal = Self::open_for(dir, role)?;
        if let Some((_, log, _)) = &journal.store {
            log.sync()?;
        }
        Ok(journal)
    }

    /// The records of the thread.
    pub fn thread(&self) -> &Thread {
        &self.thread
    }

    /// The directory in which the thread is stored.
    pub fn dir(&self) -> Option<&Path> {
        self.store.as_ref().map(|s| s.0.as_path())
    }

    /// Call the watch function with each record after it has been stored.
    pub fn watch(&mut self, watch: Watch) {
        self.watch = Some(watch);
    }

    /// Reject a copy that lacks an action this computer already started, for example one restored
    /// from a backup. If the entire computer is restored, the anchor is restored as well, which
    /// cannot be detected here. Also reject a second directory with the same thread, because the
    /// two would diverge under one identity.
    pub fn anchor(&mut self, anchors: &Path) -> Result<(), String> {
        let (Some((dir, ..)), false) = (&self.store, self.thread.id().is_empty()) else {
            return Err("only a stored thread can have an anchor".to_string());
        };
        let own = fs::canonicalize(dir).map_err(|e| format!("thread directory: {e}"))?;
        let own = own
            .to_str()
            .ok_or("the path of the thread directory is not valid UTF-8")?
            .to_string();
        DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(anchors)
            .map_err(|e| format!("create {}: {e}", anchors.display()))?;
        let file = anchors.join(self.thread.id());
        let last = self.thread.shas.last().map_or("", |s| s);
        // The first directory to register owns the thread, even before any action. Creating a hard
        // link to a complete file is atomic, so a crash cannot leave an empty claim.
        let claim = file.with_extension(random_hex()?);
        let linked =
            fs::write(&claim, format!("{last}\n{own}")).and_then(|()| fs::hard_link(&claim, &file));
        let _ = fs::remove_file(&claim);
        match linked {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                let last = fs::read_to_string(&file).map_err(|e| format!("read anchor: {e}"))?;
                let (sha, folder) = last.split_once('\n').unwrap_or((&last, ""));
                if folder != own || !self.thread.shas.iter().any(|s| s == sha) {
                    return Err(COPY.to_string());
                }
            }
            Err(e) => return Err(format!("write anchor: {e}")),
        }
        self.anchor = Some((file, own));
        Ok(())
    }

    /// Rename the thread's directory and update its anchor. After a crash between the two steps,
    /// the thread counts as moved and can be continued as a fork.
    pub fn rename(self, to: &Path) -> Result<(), String> {
        let (Some((dir, ..)), Some((anchor, own))) = (&self.store, &self.anchor) else {
            return Err("only a stored thread with an anchor can be renamed".to_string());
        };
        let bad = |e: std::io::Error| format!("rename {}: {e}", dir.display());
        // `rename` would silently replace an empty directory.
        if to.symlink_metadata().is_ok() {
            return Err(format!("{} already exists", to.display()));
        }
        let new = Path::new(own).with_file_name(to.file_name().ok_or("a thread requires a name")?);
        let new = new
            .to_str()
            .ok_or("the path of the thread directory is not valid UTF-8")?;
        let old = fs::read_to_string(anchor).map_err(|e| format!("read anchor: {e}"))?;
        let sha = old.lines().next().unwrap_or("");
        let claim = anchor.with_extension(random_hex()?);
        fs::write(&claim, format!("{sha}\n{new}")).map_err(|e| format!("write anchor: {e}"))?;
        fs::rename(dir, to)
            .map_err(bad)
            .inspect_err(|_| drop(fs::remove_file(&claim)))?;
        fs::rename(&claim, anchor).map_err(|e| {
            let _ = fs::rename(to, dir);
            format!("write anchor: {e}")
        })
    }

    /// Update the anchor of a thread whose parent directory was renamed.
    pub fn followed(&self, to: &Path) -> Result<(), String> {
        let (Some((anchor, _)), Some(to)) = (&self.anchor, to.to_str()) else {
            return Err("only a stored thread with an anchor can be moved".to_string());
        };
        let bad = |e: std::io::Error| format!("write anchor: {e}");
        let claim = anchor.with_extension(random_hex()?);
        fs::write(
            &claim,
            format!("{}\n{to}", self.thread.shas.last().map_or("", |s| s)),
        )
        .map_err(bad)?;
        fs::rename(&claim, anchor).map_err(bad)
    }

    /// Copy the records of a thread into a new thread with its own identity. `role` is the new role
    /// and its terms, if they change. `part`: copy only the beginning.
    pub fn fork(
        from: &Path,
        to: &Path,
        role: Option<(&str, Terms)>,
        part: Option<Part>,
    ) -> Result<(), String> {
        let (mut t, tail) = read(from)?;
        // An incomplete last record is not copied.
        if let Tail::Corrupt { detail, .. } = tail {
            return Err(format!("the thread is damaged: {detail}"));
        }
        if to.join(FILE).exists() {
            return Err("the new thread already exists".to_string());
        }
        let mut also = Vec::new();
        let not_copied = match part {
            Some(part) => {
                let one = |&i: &usize| (t.records[i].clone(), t.times.get(i).copied().flatten());
                also.extend(part.also.iter().map(one));
                t.records.truncate(part.records.max(1));
                t.times.truncate(part.records.max(1));
                part.not_copied
            }
            None => Spend::before(&t),
        };
        let origin = Origin {
            thread: t.id().to_string(),
            records: t.records.len() as u64 - 1,
            not_copied: Some(not_copied).filter(|spend| *spend != Spend::default()),
        };
        let own = t.role().map(str::to_string);
        let (role, terms) = role.map_or((own.as_deref(), None), |(role, terms)| {
            (Some(role), Some(terms))
        });
        let mut new = Self::open_or_begin(to, role, Some(origin))?;
        for record in &t.records {
            // The files referenced by a change are stored in the thread.
            let Record::Changed { files, .. } = record else {
                continue;
            };
            for file in files
                .iter()
                .flat_map(|change| [&change.before, &change.after])
                .flatten()
            {
                if let Some(blob) = &file.blob {
                    stage_blob(to, &verify_blob_readonly(from, blob, file.len)?)
                        .map_err(|error| format!("store blob: {error}"))?;
                }
            }
        }
        new.set_defer_sync(true);
        // Keep the original times, if known.
        t.records
            .into_iter()
            .zip(t.times)
            .skip(1)
            .chain(also)
            .try_for_each(|(r, at)| new.put(r, at))?;
        terms.map_or(Ok(()), |terms| new.append(Record::Terms(Box::new(terms))))?;
        new.set_defer_sync(false);
        let blobs = to.join("blobs");
        if blobs.is_dir() {
            durable_sync_dir(&blobs).map_err(|e| format!("sync blobs: {e}"))?;
        }
        new.store.as_ref().map_or(Ok(()), |(_, log, _)| log.sync())
    }

    /// Write records without synchronizing each one.
    fn set_defer_sync(&mut self, yes: bool) {
        if let Some((_, log, _)) = &mut self.store {
            log.defer_sync = yes;
        }
    }

    /// Append a record durably. A record that is inconsistent with the thread is rejected and not
    /// written.
    pub fn append(&mut self, r: Record) -> Result<(), String> {
        self.put(r, Some(now_ms()))
    }

    fn put(&mut self, r: Record, at: Option<u64>) -> Result<(), String> {
        // Validate and persist before mutating in-memory thread state so a disk failure never
        // leaves `records`, `times`, `effects` and `shas` out of sync with the log on disk.
        self.thread.check(&r)?;
        let bytes = serialize_stamped(at, &r).map_err(|e| format!("encode record: {e}"))?;
        let sha = match &mut self.store {
            None => sha256_hex(&bytes),
            Some((dir, log, _)) => {
                if bytes.len() >= BLOB_THRESHOLD {
                    let store = if log.defer_sync {
                        stage_blob
                    } else {
                        publish_blob
                    };
                    let (blob, len) = store(dir, &bytes).map_err(|e| format!("store blob: {e}"))?;
                    let reference =
                        serde_json::to_vec(&BlobRef { blob, len }).map_err(|e| e.to_string())?;
                    log.append(&reference)?.to_string()
                } else {
                    log.append(&bytes)?.to_string()
                }
            }
        };
        self.thread.push_checked(r);
        self.thread.times.push(at);
        self.thread.shas.push(sha);
        if let (Some((anchor, own)), Some(Record::Intent { .. })) =
            (&self.anchor, self.thread.records.last())
        {
            // Written before the action starts. Not synced, because losing it only weakens the
            // detection of copies.
            let new = anchor.with_extension(random_hex()?);
            fs::write(
                &new,
                format!("{}\n{own}", self.thread.shas.last().map_or("", |s| s)),
            )
            .and_then(|()| fs::rename(&new, anchor))
            .map_err(|e| format!("write anchor: {e}"))?;
        }
        self.stored();
        Ok(())
    }

    /// Tell the watch function about the record that was just stored.
    fn stored(&mut self) {
        if let (Some(watch), Some(r)) = (&mut self.watch, self.thread.records.last()) {
            watch(r);
        }
    }
}

/// Remove an incomplete last record. Returns the number of bytes removed.
pub fn recover(dir: &Path) -> Result<u64, String> {
    if v1::exists(dir) {
        return Err("this thread uses an old format that is read-only".into());
    }
    if !dir.join(FILE).is_file() {
        return Err(format!("no {FILE} in {}", dir.display()));
    }
    let _held = lock(dir)?;
    // Verify all earlier records before removing anything.
    read(dir)?;
    frame::repair_torn_tail(&dir.join(FILE), &LAYOUT)
}

/// Export a complete thread in either format as JSON. Read-only.
pub fn export(dir: &Path) -> Result<Value, String> {
    let (format, records, tail) = if v1::exists(dir) {
        let (events, tail) = v1::read(dir)?;
        (1, json!(events), tail)
    } else {
        let (t, tail) = read(dir)?;
        let mut records = Vec::with_capacity(t.records.len());
        for (record, &at) in t.records.iter().zip(&t.times) {
            let mut val = serde_json::to_value(record).map_err(|e| e.to_string())?;
            if let (Some(ms), Some(map)) = (at, val.as_object_mut()) {
                map.insert("at".to_string(), json!(ms));
            }
            records.push(val);
        }
        (3, Value::Array(records), tail)
    };
    let tail = match tail {
        Tail::Clean => "clean".to_string(),
        Tail::Torn { detail, .. } => format!("torn: {detail}"),
        Tail::Corrupt { detail, .. } => format!("corrupt: {detail}"),
    };
    Ok(json!({"skein_export": 1, "format": format, "tail": tail, "records": records}))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn failed_append_does_not_mutate_in_memory_thread() {
        let base = std::env::temp_dir().join(format!(
            "skein-journal-fail-{}-{}",
            std::process::id(),
            random_hex().unwrap()
        ));
        fs::create_dir_all(&base).unwrap();
        let mut journal = Journal::open(&base).unwrap();
        let before_records = journal.thread().records.len();
        let before_times = journal.thread().times.len();
        let before_shas = journal.thread().shas.len();

        // Force blob publication to fail by blocking the blobs directory with a regular file.
        let blobs = base.join("blobs");
        if blobs.is_dir() {
            fs::remove_dir_all(&blobs).unwrap();
        }
        fs::write(&blobs, b"not a directory").unwrap();

        let huge_message = "x".repeat(BLOB_THRESHOLD + 64);
        let result = journal.append(Record::say(huge_message));
        assert!(result.is_err(), "expected blob write failure");
        assert_eq!(journal.thread().records.len(), before_records);
        assert_eq!(journal.thread().times.len(), before_times);
        assert_eq!(journal.thread().shas.len(), before_shas);

        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn stamped_record_round_trip_matches_canonical_and_legacy_layouts() {
        let rec = Record::say("hello");
        let stamped = serialize_stamped(Some(12345), &rec).unwrap();
        assert_eq!(
            std::str::from_utf8(&stamped).unwrap(),
            r#"{"at":12345,"kind":"say","text":"hello","by":"owner"}"#
        );
        assert_eq!(
            deserialize_stamped(&stamped).unwrap(),
            (Some(12345), rec.clone())
        );

        let unstamped = serialize_stamped(None, &rec).unwrap();
        assert_eq!(
            std::str::from_utf8(&unstamped).unwrap(),
            r#"{"kind":"say","text":"hello","by":"owner"}"#
        );
        assert_eq!(
            deserialize_stamped(&unstamped).unwrap(),
            (None, rec.clone())
        );

        let reordered = br#"{"kind":"say","text":"hello","by":"owner","at":67890}"#;
        assert_eq!(deserialize_stamped(reordered).unwrap(), (Some(67890), rec));

        let bad_at = br#"{"kind":"say","text":"hello","by":"owner","at":"nope"}"#;
        assert!(deserialize_stamped(bad_at).is_err());

        // Reject RFC 8259 leading zeros and duplicate keys in both stamped and unstamped frames.
        assert!(deserialize_stamped(br#"{"at":0123,"kind":"say","text":"hello"}"#).is_err());
        assert!(deserialize_stamped(br#"{"kind":"say","text":"a","text":"b"}"#).is_err());
        assert!(deserialize_stamped(br#"{"at":"bad","at":1,"kind":"say","text":"hi"}"#).is_err());
    }
}
