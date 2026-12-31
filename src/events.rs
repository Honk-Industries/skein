//! The events that user interfaces receive about a thread.
//!
//! Records contain what was stored. Events describe the meaning of each record: who pays, the cost
//! of a response, whether something was lost, whether the work has ended and why. The meaning is
//! determined only here.
//!
//! Each line contains the protocol version, the thread and the number of the record from which the
//! event was derived. A client that specifies the last number it received gets all later events.
//! Lines without a number describe the current state and are not part of the journal, such as text
//! that is still being received. Fields may be added. A client must reject protocol versions and
//! events that it does not know.

use crate::changes::Change;
use crate::config::{is_loopback_base_url, Billing, DelegationStyle};
use crate::context::Context;
use crate::journal::{
    AskKind, Effect, ModelRequest, Origin, Outcome, Record, Speaker, Thread, Used, Why,
};
use crate::money::{BillingOutcome, PicoUsd};
use crate::picture::Picture;
use crate::provider::reasoning::{self, Reasoning};
use crate::provider::{ModelReply, ReplyStatus};
use crate::subagents::{self, Assignment, SubagentResult};
use crate::terms::Route;
use crate::wake::ProcessExit;
use crate::{search, web};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::borrow::Cow;

/// The version of the event protocol.
pub const VERSION: u32 = 3;

/// How the requests of a route are billed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Payer {
    /// Covered by a subscription.
    Plan,
    /// Billed by usage.
    Metered,
    /// Not billed, because the model runs on this computer.
    Local,
    /// An older record that did not store the billing mode.
    NotRecorded,
}

/// The reported cost of a request. Never an estimate.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Cost {
    /// The amount that the provider reported.
    Settled {
        /// The amount, in pico-dollars.
        picos: PicoUsd,
    },
    /// No cost, for a known reason.
    Zero,
    /// Unmetered subscription usage.
    NotMetered,
    /// The cost is unknown.
    Unknown,
}

/// Whether a provider deviation is a mismatch with the request or information about an unrequested
/// default.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DeviationKind {
    /// A requested effort or service tier differed from what the provider reported.
    Mismatch,
    /// No tier was requested, and the provider reported non-default metadata (such as `flex`).
    Info,
}

/// Why a thread stopped.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Reason {
    /// The user stopped the thread.
    Owner,
    /// A limit was reached.
    Limit,
    /// The process ended without recording a reason.
    BrokeOff,
}

/// Phase of a network transport failure.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TransportPhase {
    Dns,
    Connect,
    Tls,
    Timeout,
    Read,
    Io,
}

impl TransportPhase {
    pub fn label(self) -> &'static str {
        match self {
            Self::Dns => "DNS",
            Self::Connect => "connection",
            Self::Tls => "TLS",
            Self::Timeout => "timeout",
            Self::Read => "response read",
            Self::Io => "I/O",
        }
    }
}

/// Kind of journal or thread-locking storage failure.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StorageFailureKind {
    JournalCorrupt,
    JournalTorn,
    JournalWrite,
    LockBusy,
    LockIo,
}

impl StorageFailureKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::JournalCorrupt => "journal corrupt",
            Self::JournalTorn => "journal torn",
            Self::JournalWrite => "journal write",
            Self::LockBusy => "thread locked",
            Self::LockIo => "lock I/O",
        }
    }
}

/// Structured classification of why execution failed or stopped.
/// Kept strictly separate from work delivery and billing classification.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "category", rename_all = "snake_case")]
pub enum Failure {
    /// The worker process exited abnormally or was terminated by a signal.
    Process {
        #[serde(skip_serializing_if = "Option::is_none")]
        signal: Option<i32>,
        #[serde(skip_serializing_if = "Option::is_none")]
        signal_name: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        exit_code: Option<i32>,
        #[serde(skip_serializing_if = "Option::is_none")]
        stderr: Option<String>,
        detail: String,
    },
    /// A network transport failure (DNS, TCP connect, TLS, timeout, or stream I/O).
    Transport {
        phase: TransportPhase,
        #[serde(skip_serializing_if = "Option::is_none")]
        host: Option<String>,
        detail: String,
    },
    /// The model provider returned an HTTP error or unusable/mismatched response.
    Provider {
        #[serde(skip_serializing_if = "Option::is_none")]
        http_status: Option<u16>,
        #[serde(skip_serializing_if = "Option::is_none")]
        provider: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        model: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        request_id: Option<String>,
        detail: String,
    },
    /// A journal integrity, journal write, or thread-locking failure.
    Storage {
        kind: StorageFailureKind,
        detail: String,
    },
}

fn url_host(base_url: &str) -> Option<String> {
    let rest = base_url
        .strip_prefix("https://")
        .or_else(|| base_url.strip_prefix("http://"))?;
    let host = rest.split('/').next().unwrap_or_default();
    (!host.is_empty()).then(|| host.to_string())
}

impl Failure {
    /// Build a process failure from kernel exit status and/or captured worker stderr. Returns
    /// `None` when no abnormal evidence exists so unattended unknown terminations stay honest.
    pub fn from_process(exit: Option<ProcessExit>, stderr: Option<String>) -> Option<Self> {
        let stderr = stderr.filter(|s| !s.trim().is_empty());
        let exit = exit.filter(|e| !matches!(e, ProcessExit::Exited(0)));
        if exit.is_none() && stderr.is_none() {
            return None;
        }
        let (signal, signal_name, exit_code, detail) = match exit {
            Some(ProcessExit::Signaled(sig)) => (
                Some(sig),
                ProcessExit::signal_name(sig).map(str::to_string),
                None,
                ProcessExit::Signaled(sig).describe(),
            ),
            Some(ProcessExit::Exited(code)) => {
                (None, None, Some(code), ProcessExit::Exited(code).describe())
            }
            None => {
                let detail = if stderr
                    .as_deref()
                    .is_some_and(|s| s.trim_start().starts_with("panic:"))
                {
                    "Worker panicked".to_string()
                } else {
                    "Worker terminated unexpectedly".to_string()
                };
                (None, None, None, detail)
            }
        };
        Some(Self::Process {
            signal,
            signal_name,
            exit_code,
            stderr,
            detail,
        })
    }

    /// Classify a non-completed `ModelReply` into a structured `Provider` or `Transport` failure.
    pub fn from_reply(reply: &ModelReply, base_url: Option<&str>) -> Option<Self> {
        if reply.status == ReplyStatus::Completed {
            return None;
        }
        let is_own = matches!(
            reply.status,
            ReplyStatus::Incomplete | ReplyStatus::NoReply | ReplyStatus::NotSent
        );
        if is_own && reply.error.as_deref().is_some_and(stopped_by_user) {
            return None;
        }
        let detail = reply_problem(reply)
            .map(Cow::into_owned)
            .unwrap_or_else(|| "the last request returned no usable response".to_string());
        let host = base_url.and_then(url_host);
        match reply.status {
            ReplyStatus::Refused | ReplyStatus::Failed => Some(Self::Provider {
                http_status: reply.http_status,
                provider: reply.response_provider.clone(),
                model: reply.response_model.clone(),
                request_id: reply.request_id.clone(),
                detail,
            }),
            ReplyStatus::Incomplete => Some(Self::Transport {
                phase: TransportPhase::Read,
                host,
                detail,
            }),
            ReplyStatus::NoReply => {
                let lower = reply
                    .error
                    .as_deref()
                    .unwrap_or(&detail)
                    .to_ascii_lowercase();
                let phase = if lower.contains("timed out") || lower.contains("timeout") {
                    TransportPhase::Timeout
                } else if lower.contains("tls")
                    || lower.contains("certificate")
                    || lower.contains("handshake")
                {
                    TransportPhase::Tls
                } else {
                    TransportPhase::Io
                };
                Some(Self::Transport {
                    phase,
                    host,
                    detail,
                })
            }
            ReplyStatus::NotSent => {
                let raw = reply.error.as_deref().unwrap_or(&detail);
                // Inspect the transport reason after the URL (`can't reach https://host: <reason>`)
                // so a hostname containing "dns" or "tls" cannot misclassify a TCP connection
                // refusal.
                let reason = raw
                    .split_once("://")
                    .and_then(|(_, after_scheme)| after_scheme.split_once(": "))
                    .map(|(_, reason)| reason)
                    .unwrap_or(raw);
                let reason_lower = reason.to_ascii_lowercase();
                let raw_lower = raw.to_ascii_lowercase();
                let phase = if reason_lower.contains("lookup")
                    || reason_lower.contains("dns")
                    || reason_lower.contains("nodename")
                    || reason_lower.contains("servname")
                    || reason_lower.contains("name or service not known")
                {
                    Some(TransportPhase::Dns)
                } else if reason_lower.contains("tls")
                    || reason_lower.contains("certificate")
                    || reason_lower.contains("handshake")
                {
                    Some(TransportPhase::Tls)
                } else if raw_lower.contains("can't reach")
                    || raw_lower.contains("no model server is reachable")
                    || reason_lower.contains("connection refused")
                {
                    Some(TransportPhase::Connect)
                } else {
                    None
                };
                phase.map(|phase| Self::Transport {
                    phase,
                    host,
                    detail,
                })
            }
            ReplyStatus::Completed => None,
        }
    }

    /// Classify a storage failure from a recorded `Record::End` or CLI error detail.
    pub fn from_storage_detail(detail: &str) -> Option<Self> {
        let clean = plain(detail).to_string();
        if code(detail) == Some("writer_locked") {
            return Some(Self::Storage {
                kind: StorageFailureKind::LockBusy,
                detail: clean,
            });
        }
        if code(detail) == Some("live_not_writable") {
            return Some(Self::Storage {
                kind: StorageFailureKind::LockIo,
                detail: clean,
            });
        }
        if clean.contains("failed to persist") {
            return Some(Self::Storage {
                kind: StorageFailureKind::JournalWrite,
                detail: clean,
            });
        }
        None
    }

    /// Short human-readable classification line, independent of work/billing wording.
    pub fn summary(&self) -> String {
        match self {
            Self::Process { detail, .. } => detail.clone(),
            Self::Transport { phase, host, .. } => match host {
                Some(host) => format!("Transport failed ({}, {host})", phase.label()),
                None => format!("Transport failed ({})", phase.label()),
            },
            Self::Provider {
                http_status,
                request_id,
                ..
            } => {
                let mut head = match http_status {
                    Some(status) => format!("Provider error (HTTP {status})"),
                    None => "Provider error".to_string(),
                };
                if let Some(id) = request_id {
                    head.push_str(&format!(" [{id}]"));
                }
                head
            }
            Self::Storage { kind, .. } => format!("Storage failure ({})", kind.label()),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "event", rename_all = "snake_case")]
pub enum Event<'a> {
    /// The thread was opened, with the role it started with and the version of Skein that created
    /// it.
    Began {
        role: Option<&'a str>,
        version: Option<&'a str>,
        forked_from: Option<&'a Origin>,
    },
    /// The settings that apply to the thread from this point on.
    Terms {
        folder: &'a str,
        reads: &'a [String],
        writes: &'a [String],
        /// The thread can read public web pages and has no file access.
        #[serde(skip_serializing_if = "std::ops::Not::not")]
        web: bool,
        /// The search service to which queries are sent, if the thread can search.
        #[serde(skip_serializing_if = "Option::is_none")]
        search: Option<String>,
        /// The delegation style in effect for the thread, if any.
        #[serde(skip_serializing_if = "Option::is_none")]
        delegation: Option<DelegationStyle>,
        route: &'a str,
        model: &'a str,
        base_url: &'a str,
        /// The name of the provider that receives the thread.
        provider: String,
        effort: Option<&'a str>,
        effort_pinned: bool,
        tier: Option<&'a str>,
        payer: Payer,
        /// A brief description of the model, effort and billing.
        brief: String,
        /// Why commands have no local file access although the role names a view.
        #[serde(skip_serializing_if = "Option::is_none")]
        view_notice: Option<&'a str>,
        /// The complete typed access, including subagent permissions and limits.
        #[serde(skip_serializing_if = "Option::is_none")]
        access: Option<&'a crate::access::Access>,
        /// Prompts a lead may choose for subagents, when recorded.
        #[serde(skip_serializing_if = "Option::is_none")]
        prompts: Option<&'a [String]>,
    },
    /// Instruction files loaded for the thread from this point on.
    Instructions {
        instructions: &'a [crate::instructions::Instruction],
    },
    /// A different model is used from this point on.
    Model {
        model: &'a str,
        base_url: &'a str,
    },
    /// A message in the conversation.
    Said {
        text: &'a str,
        by: Option<Speaker>,
        piped: Option<&'a str>,
        /// The names and sizes of attached images.
        #[serde(skip_serializing_if = "Vec::is_empty")]
        pictures: Vec<Value>,
        /// The ID of the message, if it was sent while the thread was working.
        note: Option<&'a str>,
        /// The message was read between two steps, and the turn continues with it.
        midway: bool,
    },
    /// A model request, recorded before it was sent.
    Request {
        id: &'a str,
        payer: Payer,
    },
    Reply {
        id: &'a str,
        ms: u64,
        /// The reasoning that the provider returned with the response, if any.
        #[serde(skip_serializing_if = "Option::is_none")]
        reasoning: Option<Box<Reasoning<'a>>>,
        text: &'a str,
        cost: Cost,
        tokens_in: Option<u64>,
        /// The input tokens read from and written to the provider's cache.
        tokens_cached: Option<u64>,
        tokens_cache_written: Option<u64>,
        tokens_out: Option<u64>,
        /// The current context usage (`Context`).
        context_measured: Option<u64>,
        context_estimated: u64,
        /// The effort reported by the provider if none was requested.
        effort_used: Option<String>,
        /// Deviations from the request, as reported by the provider.
        differs: Option<String>,
        /// Whether a deviation is a mismatch or information about an unrequested tier.
        #[serde(skip_serializing_if = "Option::is_none")]
        differs_kind: Option<DeviationKind>,
    },
    Tool {
        id: &'a str,
        name: &'a str,
        argument: Option<String>,
        /// The subagents started by this call.
        #[serde(skip_serializing_if = "Vec::is_empty")]
        subagents: Vec<Assignment>,
    },
    ToolEnd {
        id: &'a str,
        ms: u64,
        ok: bool,
        /// The user stopped it.
        #[serde(skip_serializing_if = "std::ops::Not::not")]
        stopped: bool,
        /// The exit status of a command that exited.
        #[serde(skip_serializing_if = "Option::is_none")]
        exit_code: Option<i64>,
        /// `None` if it was not recorded.
        used: Option<Used>,
        end: String,
        output: String,
        omitted_bytes: u64,
        /// The result of each subagent. Their answers are in `output`.
        #[serde(skip_serializing_if = "Vec::is_empty")]
        subagents: Vec<Returned>,
    },
    /// A query was sent to a search service. The service does not report a cost.
    Search {
        by: String,
        /// The price according to the settings, used only for the spending threshold.
        price: PicoUsd,
    },
    /// Files that undo cannot restore if the next command changes them, because there was no space
    /// for copies.
    NotCopied {
        files: u64,
        bytes: u64,
    },
    /// The changes made by a command.
    Changed {
        /// The ID of the command.
        id: &'a str,
        files: Vec<ChangedFile<'a>>,
        /// Why the list may be incomplete or include changes made by something else.
        doubt: Option<&'a str>,
        /// The names of files ignored by Git that were created or deleted.
        ignored: &'a [String],
        lost: &'a [String],
    },
    /// The user reverted the changes of a turn.
    Undone {
        files: &'a [String],
        /// The beginning of the message that started the turn, and the commands it ran.
        asked: &'a str,
        commands: &'a [String],
    },
    /// The output of earlier commands is no longer sent.
    Shortened {
        /// Set if Skein did this automatically: the approximate number of tokens of recent output
        /// that is still sent.
        #[serde(skip_serializing_if = "Option::is_none")]
        kept_tokens: Option<u64>,
    },
    /// The provider was busy, and the request will be retried after this number of seconds.
    Busy {
        why: String,
        seconds: u64,
    },
    /// The ChatGPT sign-in was renewed.
    Renewed,
    /// A step was interrupted before its result was recorded. `cost` applies to requests.
    Lost {
        id: String,
        cost: Option<Cost>,
        /// Accurate, route-appropriate description of the interrupted step (single source of truth
        /// for CLI and TUI).
        why: &'static str,
    },
    Failed {
        why: Cow<'a, str>,
        /// The step failed because the user stopped it.
        #[serde(skip_serializing_if = "std::ops::Not::not")]
        stopped: bool,
        /// The request ID when a model request was never sent (`not_sent: true`).
        #[serde(skip_serializing_if = "Option::is_none")]
        id: Option<&'a str>,
        /// Set when a model attempt failed local preflight before anything was sent.
        #[serde(skip_serializing_if = "std::ops::Not::not")]
        not_sent: bool,
        /// Structured failure classification, kept separate from delivery and billing
        /// classification.
        #[serde(skip_serializing_if = "Option::is_none")]
        failure: Option<Failure>,
    },
    Stopped {
        reason: Reason,
        /// The user stopped it. If a lead ends without waiting for its subagent, `reason` is
        /// `owner` as well.
        by_user: bool,
        why: Cow<'a, str>,
        /// Structured failure classification (for example, kernel exit status or captured stderr).
        #[serde(skip_serializing_if = "Option::is_none")]
        failure: Option<Failure>,
    },
    Finished,
    /// A persistent question waiting for the user's answer.
    Ask {
        id: &'a str,
        kind: AskKind,
        title: &'a str,
        facts: &'a [(String, String)],
        choices: &'a [(String, String)],
        waits: &'a str,
    },
    /// The user answered an open question.
    Answered {
        id: &'a str,
        #[serde(skip_serializing_if = "Option::is_none")]
        choice: Option<usize>,
        text: &'a str,
        #[serde(skip_serializing_if = "Option::is_none")]
        granted: Option<&'a str>,
        /// Typed permission decision, when recorded by this version.
        #[serde(skip_serializing_if = "Option::is_none")]
        decision: Option<&'a str>,
    },
    /// An open question was withdrawn.
    Withdrawn {
        id: &'a str,
        why: &'a str,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ChangedFile<'a> {
    pub path: &'a str,
    /// `new`, `gone` or `changed`.
    pub how: &'static str,
    /// Lines added.
    pub added: u64,
    /// Lines removed.
    pub removed: u64,
    pub patch: &'a str,
}

impl<'a> ChangedFile<'a> {
    pub fn of(c: &'a Change) -> Self {
        let how = match (&c.before, &c.after) {
            (None, _) => "new",
            (_, None) => "gone",
            _ => "changed",
        };
        Self {
            path: &c.path,
            how,
            added: c.added,
            removed: c.removed,
            patch: &c.patch,
        }
    }
}

/// The result of a subagent, with the sources of its answer as separate fields.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Returned {
    #[serde(flatten)]
    pub back: SubagentResult,
    /// The pages that the answer cites.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub cited: Vec<web::Cited>,
}

impl Returned {
    fn of(b: SubagentResult) -> Self {
        let cited = b.sources.iter().map(|s| web::cited(s)).collect();
        Self {
            cited,
            back: SubagentResult {
                answer: None,
                unfinished: None,
                ..b
            },
        }
    }
}

impl Event<'_> {
    /// Whether this event ends the work of the thread.
    pub fn is_ending(&self) -> bool {
        matches!(
            self,
            Self::Failed { .. } | Self::Stopped { .. } | Self::Finished
        )
    }
}

pub fn payer(billing: Billing) -> Payer {
    match billing {
        Billing::Subscription => Payer::Plan,
        Billing::Metered => Payer::Metered,
        Billing::Local => Payer::Local,
    }
}

impl Route {
    /// Whether requests can incur costs.
    pub fn spends_money(&self) -> bool {
        self.billing == Billing::Metered && !is_loopback_base_url(&self.base_url)
    }
}

fn cost(b: &BillingOutcome) -> Cost {
    match b {
        BillingOutcome::Settled { cost_picos } => Cost::Settled { picos: *cost_picos },
        BillingOutcome::VerifiedZero { .. } => Cost::Zero,
        BillingOutcome::NotMetered => Cost::NotMetered,
        BillingOutcome::Unknown { .. } => Cost::Unknown,
    }
}

/// Split an error into its code and its text. An error on whose kind a program depends begins with
/// a code, as in `timed_out: stopped at its time limit`. Codes are stored and exchanged, so they
/// never change. The text is for people, can change at any time, and must not be interpreted.
fn parts(error: &str) -> (Option<&str>, &str) {
    let is_code =
        |c: &str| c.contains('_') && c.bytes().all(|b| b.is_ascii_lowercase() || b == b'_');
    match error.split_once(": ") {
        Some((code, words)) if is_code(code) => (Some(code), words),
        _ => (None, error),
    }
}

/// The code at the start of an error, if it has one.
pub fn code(error: &str) -> Option<&str> {
    parts(error).0
}

/// The text of an error without its code.
pub fn plain(error: &str) -> &str {
    parts(error).1
}

/// Replace the text of an error and keep its code.
pub fn reworded(error: &str, words: impl FnOnce(&str) -> String) -> String {
    match parts(error) {
        (Some(code), text) => format!("{code}: {}", words(text)),
        (None, text) => words(text),
    }
}

/// Whether an error means that the user stopped the work.
pub fn stopped_by_user(error: &str) -> bool {
    // Older versions stored most of these errors without a code. All of them began with these
    // words.
    code(error) == Some("stopped_by_owner") || error.starts_with("you stopped it")
}

/// Why a response is not a usable answer. A provider can reject a request without a message.
fn reply_problem(m: &ModelReply) -> Option<Cow<'_, str>> {
    let said = m.error.as_deref().filter(|e| !e.is_empty()).map(plain);
    match (
        m.http_status.filter(|_| m.status == ReplyStatus::Refused),
        said,
    ) {
        (Some(http), Some(e)) => {
            Some(format!("the provider rejected the request, HTTP {http}: {e}").into())
        }
        (Some(http), None) => {
            Some(format!("the provider rejected the request, HTTP {http}").into())
        }
        (None, Some(e)) => Some(e.into()),
        (None, None) if m.status == ReplyStatus::Completed => None,
        (None, None) => Some("the last request returned no usable response".into()),
    }
}

/// A summary of the results of subagents, such as `2 finished, 1 failed`.
fn summarize(back: &[SubagentResult]) -> String {
    let mut counts: Vec<(&str, usize)> = Vec::new();
    for result in back {
        match counts.iter_mut().find(|entry| entry.0 == result.state) {
            Some(entry) => entry.1 += 1,
            None => counts.push((&result.state, 1)),
        }
    }
    counts
        .iter()
        .map(|(state, n)| format!("{n} {state}"))
        .collect::<Vec<_>>()
        .join(", ")
}

/// The result of a subagent as text.
fn subagent_result(b: &SubagentResult) -> String {
    let why = b.why.as_ref().map_or(String::new(), |w| format!(": {w}"));
    let words = match (&b.answer, &b.unfinished) {
        (Some(a), _) => format!("{a}\n"),
        (None, Some(u)) => format!("Incomplete answer:\n{u}\n"),
        _ => String::new(),
    };
    let searched: String = b
        .searched
        .iter()
        .map(|s| format!("searched {s}\n"))
        .collect();
    format!("{}, {}{why}\n{searched}{words}", b.name, b.state)
}

/// A recorded intent whose receipt has not appeared yet.
enum OpenStep {
    Model {
        id: String,
        payer: Payer,
        cost: Cost,
    },
    Tool {
        id: String,
    },
}

impl OpenStep {
    fn id(&self) -> &str {
        match self {
            Self::Model { id, .. } | Self::Tool { id } => id,
        }
    }

    fn cost(&self) -> Option<Cost> {
        match self {
            Self::Model { cost, .. } => Some(*cost),
            Self::Tool { .. } => None,
        }
    }

    /// Route-appropriate fallback wording for an intent with no recorded receipt.
    /// An intent establishes neither delivery nor execution.
    fn lost_why(&self) -> &'static str {
        match self {
            Self::Model {
                payer: Payer::Local,
                ..
            } => "request interrupted; delivery and outcome unknown",
            Self::Model {
                payer: Payer::Plan, ..
            } => "request interrupted; delivery and plan usage unknown",
            Self::Model {
                payer: Payer::Metered | Payer::NotRecorded,
                ..
            } => "request interrupted; delivery and cost unknown",
            Self::Tool { .. } => "command interrupted; execution and outcome unknown",
        }
    }
}

/// Converts records to events, in order.
#[derive(Default)]
pub struct EventBuilder {
    /// Omit images and command output.
    pub brief: bool,
    /// Steps whose intent was recorded without a matching receipt yet.
    open: Vec<OpenStep>,
    /// The billing mode of the most recent `Record::Terms`, used as fallback when an older intent
    /// omits `billing`.
    terms_payer: Option<Payer>,
    /// The model and base URL of the last request, to detect a change.
    model: Option<(String, String)>,
    /// Whether a question was asked, and whether its turn has ended.
    asked: bool,
    over: bool,
    /// The last record was a message, and more may follow before the next request.
    noted: bool,
    context: Context,
    /// The effort and tier of the last request.
    requested: (Option<String>, Option<String>),
    /// See `Event::Reply`.
    effort_used: Option<String>,
    /// The addresses that the thread can open, by number.
    addresses: Vec<String>,
    /// The search service that has received a query but not responded yet.
    open_search: Option<(String, PicoUsd)>,
    /// Open question ID and its optional paused tool intent ID.
    open_ask: Option<(String, Option<String>)>,
    /// Tool intent IDs for `ask_user` calls, which are presented as `Ask`/`Answered`/`Withdrawn`
    /// events rather than shell-command `Tool`/`ToolEnd` rows.
    ask_tool_ids: std::collections::HashSet<String>,
    /// Most recent structured failure in the current turn, carried onto a trailing `Record::End`.
    last_failure: Option<Failure>,
}

/// Compare the effort and tier reported by the provider with the request. The report itself may be
/// wrong, so differences are attributed to the provider.
fn deviations(
    wanted: &(Option<String>, Option<String>),
    m: &ModelReply,
) -> (Option<String>, Option<String>, Option<DeviationKind>) {
    let same = |t: &str| match t {
        "fast" => "priority".to_string(),
        "standard" => "default".to_string(),
        t => t.to_string(),
    };
    let (mut used, mut differs) = (None, Vec::new());
    let (mut mismatch, mut info) = (false, false);
    match (&wanted.0, &m.response_effort) {
        (Some(asked), Some(says)) if asked != says => {
            mismatch = true;
            differs.push(format!(
                "effort {asked} was requested, but the provider reports {says}"
            ));
        }
        (None, Some(says)) => used = Some(says.clone()),
        _ => {}
    }
    match (
        wanted.1.as_deref().map(same),
        m.response_tier.as_deref().map(same),
    ) {
        (Some(asked), Some(says)) if asked != says => {
            mismatch = true;
            differs.push(format!(
                "the {asked} tier was requested, but the provider reports {says}"
            ));
        }
        (None, Some(says)) if says != "default" && says != "auto" => {
            info = true;
            differs.push(format!(
                "no tier was requested, but the provider reports {says}"
            ));
        }
        _ => {}
    }
    let kind = if mismatch {
        Some(DeviationKind::Mismatch)
    } else if info {
        Some(DeviationKind::Info)
    } else {
        None
    };
    (
        used,
        (!differs.is_empty()).then(|| differs.join("; ")),
        kind,
    )
}

impl EventBuilder {
    /// Whether a step with this ID has no recorded receipt yet.
    pub fn is_open(&self, id: &str) -> bool {
        self.open.iter().any(|o| o.id() == id)
    }

    /// Emit a `Lost` event for each open step and a `Search` event for a query that was sent, and
    /// return the reason of the last open step.
    fn lost<'a>(&mut self, out: &mut Vec<Event<'a>>) -> Option<&'static str> {
        let last = self.open.last().map(OpenStep::lost_why);
        // The query was sent, regardless of its result.
        out.extend(
            self.open_search
                .take()
                .map(|(by, price)| Event::Search { by, price }),
        );
        out.extend(self.open.drain(..).map(|step| {
            let why = step.lost_why();
            let cost = step.cost();
            let id = match step {
                OpenStep::Model { id, .. } | OpenStep::Tool { id } => id,
            };
            Event::Lost { id, cost, why }
        }));
        last
    }

    /// Whether finishing the thread right now would emit `Reason::BrokeOff` (an abrupt
    /// interruption).
    pub fn would_break_off(&self) -> bool {
        if self.open_ask.is_some() {
            return false;
        }
        self.asked && (!self.over || !self.open.is_empty())
    }

    /// The remaining events, if the thread is no longer working.
    pub fn rest<'a>(&mut self) -> Vec<Event<'a>> {
        self.rest_with_failure(None)
    }

    /// The remaining events, attaching optional process-termination evidence to `Reason::BrokeOff`.
    pub fn rest_with_failure<'a>(&mut self, process_failure: Option<Failure>) -> Vec<Event<'a>> {
        let mut out = Vec::new();
        // A thread paused on an open question is waiting for user input, not interrupted.
        if let Some((_, paused_tool_id)) = &self.open_ask {
            if let Some(tool_id) = paused_tool_id {
                self.open.retain(|entry| entry.id() != *tool_id);
            }
            let _ = self.lost(&mut out);
            return out;
        }
        let lost = self.lost(&mut out);
        if self.asked && (!self.over || lost.is_some()) {
            let why = lost
                .unwrap_or("the thread ended before there was an answer")
                .into();
            out.push(Event::Stopped {
                reason: Reason::BrokeOff,
                by_user: false,
                why,
                failure: process_failure,
            });
            self.over = true;
        }
        out
    }

    /// Record the model of a request, open the step and emit the request event.
    fn request<'a>(&mut self, id: &'a str, m: &'a ModelRequest, out: &mut Vec<Event<'a>>) {
        let model = m.params["model"].as_str().unwrap_or("an unknown model");
        let some = |v: &Value| v.as_str().map(str::to_string);
        self.requested = (
            some(&m.params["reasoning"]["effort"]),
            some(&m.params["service_tier"]),
        );
        if self
            .model
            .as_ref()
            .is_none_or(|(n, u)| (n.as_str(), u.as_str()) != (model, &m.base_url))
        {
            self.model = Some((model.to_string(), m.base_url.clone()));
            out.push(Event::Model {
                model,
                base_url: &m.base_url,
            });
        }
        // Only subscription routes use these APIs, so the billing mode is known for older records
        // that did not store it.
        let payer = m.billing.map_or(
            if m.may_cost() {
                Payer::NotRecorded
            } else {
                Payer::Plan
            },
            payer,
        );
        let effective_payer = match payer {
            Payer::NotRecorded => self.terms_payer.unwrap_or(Payer::NotRecorded),
            other => other,
        };
        self.open.push(OpenStep::Model {
            id: id.to_string(),
            payer: effective_payer,
            cost: if m.may_cost() {
                Cost::Unknown
            } else {
                Cost::NotMetered
            },
        });
        out.push(Event::Request { id, payer });
    }

    /// The events for one record, in order.
    pub fn events_of<'a>(&mut self, r: &'a Record) -> Vec<Event<'a>> {
        let mut out = Vec::new();
        crate::context_usage::take(&mut self.context, r);
        self.addresses.extend(web::new_in(r).iter().cloned());
        match r {
            Record::Open {
                role,
                version,
                forked_from,
                ..
            } => out.push(Event::Began {
                role: role.as_deref(),
                version: version.as_deref(),
                forked_from: forked_from.as_ref(),
            }),
            Record::Terms(t) => {
                self.effort_used = None;
                let route_payer = payer(t.route.billing);
                self.terms_payer = Some(route_payer);
                out.push(Event::Terms {
                    folder: &t.folder,
                    reads: &t.access.reads,
                    writes: &t.access.writes,
                    web: t.access.web,
                    search: t.access.search.as_ref().map(|s| s.recipient()),
                    delegation: t.delegation,
                    route: &t.route.name,
                    model: &t.route.model,
                    base_url: &t.route.base_url,
                    provider: t.route.provider(),
                    effort: t.route.effort.as_deref(),
                    effort_pinned: t.route.effort_pinned,
                    tier: t.route.tier.as_deref(),
                    payer: route_payer,
                    brief: t.route.brief(),
                    view_notice: t.view_notice.as_deref(),
                    access: Some(&t.access),
                    prompts: t.prompts.as_deref(),
                })
            }
            Record::Instructions { instructions } => {
                out.push(Event::Instructions { instructions });
            }
            Record::Say {
                text,
                by,
                piped,
                pictures,
                note,
                ..
            } => {
                let midway = self.noted || (note.is_some() && self.asked && !self.over);
                self.noted = note.is_some();
                if midway {
                    self.lost(&mut out);
                } else {
                    out = self.rest();
                }
                (self.asked, self.over) = (true, false);
                self.last_failure = None;
                let pictures = pictures.iter().map(Picture::brief).collect();
                let (piped, note) = (piped.as_deref(), note.as_deref());
                out.push(Event::Said {
                    text,
                    by: *by,
                    piped,
                    pictures,
                    note,
                    midway,
                });
            }
            Record::Intent {
                id,
                effect: Effect::Model(m),
            } => {
                // Work continued without a recorded result for the previous step, so that result is
                // lost.
                self.lost(&mut out);
                (self.over, self.noted) = (false, false);
                self.last_failure = None;
                self.request(id, m, &mut out);
            }
            Record::Intent {
                id,
                effect: Effect::Tool(call),
            } => {
                self.over = false;
                if call.function.name == crate::clarify::NAME {
                    self.ask_tool_ids.insert(id.clone());
                    return out;
                }
                self.open.push(OpenStep::Tool { id: id.clone() });
                let key = match call.function.name.as_str() {
                    "exec" => "command",
                    "read" => "path",
                    crate::clarify::NAME => "title",
                    _ => "",
                };
                let args: Value =
                    serde_json::from_str(&call.function.arguments).unwrap_or_default();
                let mut argument = Some(
                    args[key]
                        .as_str()
                        .unwrap_or(&call.function.arguments)
                        .to_string(),
                );
                if call.function.name == web::NAME {
                    let known: Vec<&str> = self.addresses.iter().map(String::as_str).collect();
                    argument = web::requested_address(&call.function.arguments, &known)
                        .map(str::to_string)
                        .or(argument);
                }
                if call.function.name == search::NAME {
                    argument = search::requested_queries(&call.function.arguments).or(argument);
                }
                let mut sent = Vec::new();
                if call.function.name == subagents::NAME {
                    sent = subagents::read(&call.function.arguments).unwrap_or_default();
                    let names: Vec<&str> = sent.iter().map(|h| h.name.as_str()).collect();
                    argument = Some(names.join(", "))
                        .filter(|n| !n.is_empty())
                        .or(argument);
                }
                out.push(Event::Tool {
                    id,
                    name: &call.function.name,
                    argument,
                    subagents: sent,
                });
            }
            Record::Intent {
                effect: Effect::Renewal { .. },
                ..
            } => {}
            // Reported with the corresponding call.
            Record::Page { .. } | Record::Search { .. } => {}
            Record::Intent {
                effect: Effect::Search(sent),
                ..
            } => {
                let price = PicoUsd::parse_decimal_str(&sent.price_usd, false).unwrap_or_default();
                self.open_search = Some((sent.by.clone(), price));
            }
            Record::NotCopied { files, bytes } => out.push(Event::NotCopied {
                files: *files,
                bytes: *bytes,
            }),
            Record::Changed {
                id,
                files,
                doubt,
                ignored,
                lost,
            } => {
                let files = files.iter().map(ChangedFile::of).collect();
                out.push(Event::Changed {
                    id,
                    files,
                    doubt: doubt.as_deref(),
                    ignored,
                    lost,
                });
            }
            Record::Shortened { kept } => out.push(Event::Shortened {
                kept_tokens: kept.map(|k| k.tokens),
            }),
            Record::Undone {
                files,
                asked,
                commands,
            } => out.push(Event::Undone {
                files,
                asked,
                commands,
            }),
            Record::Receipt {
                id,
                duration_ms,
                outcome,
            } => {
                self.open.retain(|o| o.id() != *id);
                self.receipt(id, *duration_ms, outcome, &mut out);
            }
            Record::End { why, detail } => {
                self.lost(&mut out);
                self.over = true;
                let failure = match why {
                    Why::Stopped => None,
                    Why::Limit => self.last_failure.take(),
                    Why::Failed => {
                        Failure::from_storage_detail(detail).or_else(|| self.last_failure.take())
                    }
                };
                out.push(match why {
                    Why::Stopped => Event::Stopped {
                        reason: Reason::Owner,
                        by_user: stopped_by_user(detail),
                        why: plain(detail).into(),
                        failure: None,
                    },
                    Why::Limit => Event::Stopped {
                        reason: Reason::Limit,
                        by_user: false,
                        why: plain(detail).into(),
                        failure,
                    },
                    Why::Failed => Event::Failed {
                        why: plain(detail).into(),
                        stopped: stopped_by_user(detail),
                        id: None,
                        not_sent: false,
                        failure,
                    },
                });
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
                self.open_ask = Some((id.clone(), tool_intent_id.clone()));
                out.push(Event::Ask {
                    id,
                    kind: *ask_kind,
                    title,
                    facts,
                    choices,
                    waits,
                });
            }
            Record::Answer {
                id,
                choice,
                text,
                granted,
                decision,
            } => {
                self.open_ask = None;
                let shown_grant = granted.as_deref().or_else(|| {
                    matches!(decision, Some(crate::journal::PermissionDecision::Allow))
                        .then_some(text.as_str())
                });
                out.push(Event::Answered {
                    id,
                    // Expose 1-based option number to match CLI `--choice` and model-facing
                    // `choice_number`.
                    choice: choice.map(|index| index + 1),
                    text,
                    granted: shown_grant,
                    decision: decision.as_ref().map(|d| d.as_str()),
                });
            }
            Record::Withdraw { id, why } => {
                self.open_ask = None;
                out.push(Event::Withdrawn { id, why });
            }
        }
        out
    }

    /// The events for the receipt of a request, a tool call or a renewal.
    fn receipt<'a>(
        &mut self,
        id: &'a str,
        ms: u64,
        outcome: &'a Outcome,
        out: &mut Vec<Event<'a>>,
    ) {
        match outcome {
            Outcome::Model(m) => {
                let base_url = self.model.as_ref().map(|(_, url)| url.as_str());
                let failure = Failure::from_reply(m, base_url);
                if m.status == ReplyStatus::NotSent {
                    // Nothing was sent, so this is not a request in the output or turn accounting.
                    let why =
                        reply_problem(m).unwrap_or_else(|| "nothing was sent".to_string().into());
                    let stopped = m.error.as_deref().is_some_and(stopped_by_user);
                    self.last_failure = failure.clone();
                    out.push(Event::Failed {
                        why,
                        stopped,
                        id: Some(id),
                        not_sent: true,
                        failure,
                    });
                    self.over = true;
                    return;
                }
                let (used, differs, differs_kind) = deviations(&self.requested, m);
                self.effort_used.clone_from(&used);
                out.push(Event::Reply {
                    id,
                    ms,
                    reasoning: reasoning::of_items(&m.items).map(Box::new),
                    text: &m.text,
                    cost: cost(&m.billing),
                    tokens_in: m.prompt_tokens,
                    tokens_cached: m.cached_tokens,
                    tokens_cache_written: m.cache_write_tokens,
                    tokens_out: m.completion_tokens,
                    context_measured: self.context.measured,
                    context_estimated: self.context.estimated,
                    effort_used: used,
                    differs,
                    differs_kind,
                });
                if let Some(seconds) = m.again_in {
                    let http = m.http_status.map_or(String::new(), |s| format!("HTTP {s}"));
                    let said = m
                        .error
                        .as_deref()
                        .filter(|e| !e.is_empty())
                        .map(|e| format!(": {}", plain(e)));
                    out.push(Event::Busy {
                        why: http + &said.unwrap_or_default(),
                        seconds,
                    });
                    return;
                }
                match reply_problem(m) {
                    Some(why) => {
                        // A provider's error text could imitate a stop code, so only an error that
                        // Skein produced itself can mark the step as stopped.
                        let is_own = matches!(
                            m.status,
                            ReplyStatus::Incomplete | ReplyStatus::NoReply | ReplyStatus::NotSent
                        );
                        let stopped = is_own && m.error.as_deref().is_some_and(stopped_by_user);
                        self.last_failure = failure.clone();
                        out.push(Event::Failed {
                            why,
                            stopped,
                            id: None,
                            not_sent: false,
                            failure,
                        });
                    }
                    None if m.tool_calls.is_empty() => out.push(Event::Finished),
                    None => return,
                }
                self.over = true;
            }
            Outcome::Tool(tool) => {
                if self.ask_tool_ids.contains(id) {
                    return;
                }
                let content: Value = if self.brief {
                    Value::Null
                } else {
                    serde_json::from_str(&tool.content).unwrap_or_default()
                };
                let exit_code = content["exit_code"].as_i64();
                let back: Vec<SubagentResult> = subagents::results_of(&content);
                let default_end = tool
                    .error
                    .as_deref()
                    .map(|error| plain(error).to_string())
                    .or(exit_code.map(|code| format!("exit {code}")))
                    .unwrap_or_else(|| "ok".into());
                let end = if back.is_empty() || tool.error.is_some() {
                    default_end
                } else {
                    summarize(&back)
                };
                let mut output = ["output", "content"]
                    .iter()
                    .find_map(|key| content[*key].as_str())
                    .unwrap_or_default()
                    .to_string();
                for result in &back {
                    output.push_str(&subagent_result(result));
                }
                // A command reports how much output was omitted, a read only that it was truncated.
                let count = |key: &str| content[key].as_u64();
                let unread = count("file_size")
                    .unwrap_or(0)
                    .saturating_sub(count("bytes_read").unwrap_or(0))
                    .max(1);
                let mut of_subagents = None;
                for result in &back {
                    if let Some(omitted) = result.omitted_bytes {
                        of_subagents = Some(of_subagents.unwrap_or(0) + omitted);
                    }
                }
                let omitted_bytes = count("omitted_bytes").or(of_subagents).unwrap_or(
                    if content["truncated"] == true {
                        unread
                    } else {
                        0
                    },
                );
                out.push(Event::ToolEnd {
                    id,
                    stopped: tool.error.as_deref().is_some_and(stopped_by_user),
                    ms,
                    used: tool.used,
                    exit_code,
                    ok: tool.error.is_none()
                        && exit_code.unwrap_or(0) == 0
                        && back.iter().all(|result| result.state == "finished"),
                    end,
                    output,
                    omitted_bytes,
                    subagents: back.into_iter().map(Returned::of).collect(),
                });
            }
            Outcome::Search(end) => {
                let by = self.open_search.take().filter(|_| end.sent);
                if let Some((by, price)) = by {
                    out.push(Event::Search { by, price });
                }
            }
            Outcome::Renewal {
                error: Some(error), ..
            } => {
                self.over = true;
                out.push(Event::Failed {
                    why: plain(error).into(),
                    stopped: stopped_by_user(error),
                    id: None,
                    not_sent: false,
                    failure: None,
                });
            }
            Outcome::Renewal { error: None, .. } => out.push(Event::Renewed),
        }
    }
}

/// The effort reported by the provider if none was requested.
pub fn effort_used(t: &Thread) -> Option<String> {
    let mut teller = EventBuilder {
        brief: true,
        ..EventBuilder::default()
    };
    for record in &t.records {
        drop(teller.events_of(record));
    }
    teller.effort_used
}

/// The result of a thread that is not working.
pub struct Ending {
    /// `finished`, `failed` or `stopped`.
    pub state: &'static str,
    pub why: Option<String>,
    /// The user stopped it.
    pub by_user: bool,
    /// Structured failure classification, when available.
    pub failure: Option<Failure>,
    /// The thread ended abruptly without a recorded `Record::End` or completed answer.
    pub broke_off: bool,
}

fn ending_of(last: Option<Event<'_>>, open_title: Option<&str>) -> Ending {
    if let Some(title) = open_title {
        return Ending {
            state: "needs_you",
            why: Some(title.to_string()),
            by_user: false,
            failure: None,
            broke_off: false,
        };
    }
    let (state, why, by_user, failure, broke_off) = match last {
        Some(Event::Finished) => ("finished", None, false, None, false),
        Some(Event::Failed { why, failure, .. }) => {
            ("failed", Some(why.into_owned()), false, failure, false)
        }
        Some(Event::Stopped {
            reason,
            why,
            by_user,
            failure,
        }) => (
            "stopped",
            Some(why.into_owned()),
            by_user,
            failure,
            reason == Reason::BrokeOff,
        ),
        _ => (
            "stopped",
            Some("the thread contains no question".into()),
            false,
            None,
            false,
        ),
    };
    Ending {
        state,
        why,
        by_user,
        failure,
        broke_off,
    }
}

/// Determine how a thread ended, from its records and its current state.
pub fn ending(t: &Thread) -> Ending {
    if let Some(open) = t.open_ask() {
        return ending_of(None, Some(&open.title));
    }
    let mut teller = EventBuilder {
        brief: true,
        ..EventBuilder::default()
    };
    let mut last = None;
    for record in &t.records {
        for event in teller.events_of(record) {
            if matches!(event, Event::Said { .. }) {
                last = None;
            } else if event.is_ending() {
                last = Some(event);
            }
        }
    }
    last = teller.rest().pop().or(last);
    ending_of(last, None)
}

/// Determine how a thread ended and the effort its provider reported, in one pass over its records.
pub fn ending_and_effort(t: &Thread) -> (Ending, Option<String>) {
    let open_title = t.open_ask().map(|open| open.title.clone());
    let mut teller = EventBuilder {
        brief: true,
        ..EventBuilder::default()
    };
    let mut last = None;
    for record in &t.records {
        for event in teller.events_of(record) {
            if matches!(event, Event::Said { .. }) {
                last = None;
            } else if event.is_ending() {
                last = Some(event);
            }
        }
    }
    let effort = teller.effort_used.clone();
    let ending = if open_title.is_some() {
        ending_of(None, open_title.as_deref())
    } else {
        let last = teller.rest().pop().or(last);
        ending_of(last, None)
    };
    (ending, effort)
}

/// An event as sent to user interfaces.
#[derive(Serialize)]
pub struct Line<'a, T: Serialize> {
    pub v: u32,
    pub thread: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub seq: Option<u64>,
    /// The time at which it was recorded, if known.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub at: Option<u64>,
    #[serde(flatten)]
    pub event: T,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn errors_have_a_code_only_if_they_begin_with_one() {
        assert_eq!(
            (code("timed_out: too slow"), plain("timed_out: too slow")),
            (Some("timed_out"), "too slow")
        );
        for text in [
            "live: denied",
            "role \"x\": timed_out: y",
            "no code",
            "Not_one: x",
        ] {
            assert_eq!((code(text), plain(text)), (None, text));
        }
        assert_eq!(
            reworded("a_code: text", |t| format!("file: {t}")),
            "a_code: file: text"
        );
        assert_eq!(reworded("text", |t| format!("file: {t}")), "file: text");
    }

    #[test]
    fn stops_by_the_user_are_recognized_by_their_code_and_in_older_journals() {
        assert!(stopped_by_user("stopped_by_owner: worded differently"));
        assert!(stopped_by_user(
            "you stopped it while the reply was on its way"
        ));
        assert!(!stopped_by_user("its lead is no longer running"));
        assert!(!stopped_by_user("timed_out: you stopped it too late"));
    }

    #[test]
    fn provider_text_cannot_claim_that_the_user_stopped_the_work() {
        let stopped = |status: ReplyStatus| {
            let error = "stopped_by_owner: quota exhausted".to_string();
            let reply = ModelReply::without_reply(status, BillingOutcome::NotMetered, error);
            let receipt = Record::Receipt {
                id: "a".into(),
                duration_ms: 1,
                outcome: Outcome::Model(Box::new(reply)),
            };
            let mut teller = EventBuilder::default();
            let events = teller.events_of(&receipt);
            events
                .iter()
                .any(|e| matches!(e, Event::Failed { stopped: true, .. }))
        };
        assert!(stopped(ReplyStatus::NotSent) && stopped(ReplyStatus::Incomplete));
        assert!(!stopped(ReplyStatus::Refused) && !stopped(ReplyStatus::Failed));
    }
}
