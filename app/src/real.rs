//! Converts the events printed by Skein to the data structures used by the interface. The cost of a
//! response, lost results and the state of a thread are determined by the engine.
//!
//! Older threads have no times for individual records. The times displayed for them are the sum of
//! the durations of each step, without any pauses.

use crate::context::Context;
use crate::event::{
    now, Ask, Cost, DiffersKind, Ev, Event, Files, How, Kind, Ms, ReasoningKind, Sent, Used,
};
use crate::model::Spend;
use crate::picture;
use serde_json::Value;

pub const VERSION: u64 = 3;

/// Concise, sanitized label for a structured `failure` object emitted by `skein`.
fn format_failure(value: &Value) -> Option<(&'static str, String)> {
    let category = value.get("category")?.as_str()?;
    match category {
        "process" => {
            let detail = value.get("detail")?.as_str()?;
            let mut out = detail.to_string();
            if let Some(stderr) = value.get("stderr").and_then(Value::as_str) {
                let first = stderr.lines().next().unwrap_or("").trim();
                if !first.is_empty() && !out.contains(first) {
                    out.push_str(": ");
                    out.push_str(first);
                }
            }
            Some(("process", out))
        }
        "transport" => {
            let phase = match value.get("phase").and_then(Value::as_str)? {
                "dns" => "DNS",
                "connect" => "connection",
                "tls" => "TLS",
                "timeout" => "timeout",
                "read" => "response read",
                "io" => "I/O",
                _ => return None,
            };
            Some(("transport", format!("Transport failed ({phase})")))
        }
        "provider" => {
            let id = value
                .get("request_id")
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty())
                .map(|id| format!(" [{id}]"))
                .unwrap_or_default();
            Some(("provider", id))
        }
        "storage" => {
            let kind = match value.get("kind").and_then(Value::as_str)? {
                "journal_corrupt" => "journal corrupt",
                "journal_torn" => "journal torn",
                "journal_write" => "journal write",
                "lock_busy" => "thread locked",
                "lock_io" => "lock I/O",
                _ => return None,
            };
            Some(("storage", format!("Storage failure ({kind})")))
        }
        _ => None,
    }
}

/// The kind and text of the reasoning in an event. An unknown kind is not displayed, because its
/// meaning is unknown.
fn reasoning(value: &Value) -> Option<(ReasoningKind, &str)> {
    let kind = match value["kind"].as_str()? {
        "text" => ReasoningKind::Text,
        "summary" => ReasoningKind::Summary,
        "encrypted" => ReasoningKind::Encrypted,
        _ => return None,
    };
    Some((kind, value["text"].as_str().unwrap_or("")))
}

/// A conversation, built from its events.
pub struct ThreadHistory {
    name: String,
    at: Ms,
    /// Whether the timestamp still matches the time the thread was copied.
    copied: bool,
    pub events: Vec<Event>,
    /// The cost of the part of the original that this copy does not contain, until the
    /// first message.
    not_copied: Option<Spend>,
    /// The number of the last record received.
    pub seq: u64,
    /// The response being received and the time of its last update. Not stored in the thread.
    partial: Option<(Ms, String)>,
    /// The same for the reasoning of that response.
    partial_reasoning: Option<(Ms, ReasoningKind, String)>,
    /// The index of the `Open` event, once there has been a message.
    open: Option<usize>,
    role: String,
    /// The most recent description of permissions other than reading the directory.
    permissions: String,
    folder: String,
    reach: String,
    blind: bool,
    files: Files,
    view_notice: Option<String>,
    /// Whether the last failure was reported because the user stopped the step.
    stopped: bool,
    route: Option<String>,
    /// The current model and address.
    answers: Option<(String, String)>,
    message_count: usize,
    /// The last reported deviation of the provider from the request.
    differs: Option<String>,
    /// The error of the last request, held back until it is known whether the user stopped it.
    failed: Option<String>,
    /// Whether the last request was sent to a model on this computer.
    local: bool,
    /// Whether a local model has responded in this thread, always free of charge.
    free: Option<bool>,
    /// The subagents of a call without a result, until they are followed.
    pub sent: Vec<String>,
}

/// Abbreviate the home directory to `~`.
pub fn short(path: &str) -> String {
    let home = std::env::var("HOME").unwrap_or_default();
    match path.strip_prefix(&home) {
        Some(rest) if !home.is_empty() && (rest.is_empty() || rest.starts_with('/')) => {
            format!("~{rest}")
        }
        _ => path.to_string(),
    }
}

/// A required field. If it were silently omitted, the display would be misleading.
fn text<'a>(value: &'a Value, key: &str) -> Result<&'a str, String> {
    value[key]
        .as_str()
        .ok_or_else(|| format!("`skein` returned an event with a missing or invalid field {key:?}"))
}

/// The subagents named in an event.
fn sent(value: &Value) -> Vec<Sent> {
    fn cited(value: &Value) -> impl Iterator<Item = &Value> {
        value["cited"].as_array().into_iter().flatten()
    }
    let words = |h: &Value, k: &str| h[k].as_str().unwrap_or_default().to_string();
    let all = value["subagents"].as_array().into_iter().flatten();
    all.map(|h| Sent {
        name: words(h, "name"),
        task: words(h, "task"),
        state: words(h, "state"),
        why: h["why"].as_str().map(str::to_string),
        model: words(h, "model"),
        requests: h["requests"].as_u64().unwrap_or(0),
        cost: words(h, "cost"),
        duration_ms: h["duration_ms"].as_u64(),
        sources: cited(h)
            .filter_map(|c| Some((c["file"].as_str()?.into(), words(c, "address"))))
            .collect(),
        wrong: cited(h)
            .filter_map(|c| c["wrong"].as_str().map(str::to_string))
            .collect(),
    })
    .collect()
}

fn number(value: &Value, key: &str) -> Result<u64, String> {
    value[key]
        .as_u64()
        .ok_or_else(|| format!("`skein` returned an event with a missing or invalid field {key:?}"))
}

fn used(value: &Value) -> Result<Option<Used>, String> {
    if value.is_null() {
        return Ok(None);
    }
    let cpu = number(value, "user_us")?.saturating_add(number(value, "system_us")?) / 1000;
    Ok(Some(Used {
        cpu,
        peak: value["peak_rss_bytes"].as_u64(),
    }))
}

/// Parse a structured `ask` object from a `show -j` event or `list -j` thread record.
/// Fails closed on missing or unknown fields so incompatible protocol documents are rejected.
pub fn parse_ask(value: &Value) -> Result<Ask, String> {
    let parse_pairs = |key: &str| -> Result<Vec<(String, String)>, String> {
        let arr = value[key].as_array().ok_or_else(|| {
            format!("`skein` returned an ask event with a missing or invalid {key:?} array")
        })?;
        let mut out = Vec::with_capacity(arr.len());
        for pair in arr {
            let items = pair
                .as_array()
                .ok_or_else(|| format!("`skein` returned a malformed entry in ask {key:?}"))?;
            let (Some(a), Some(b)) = (
                items.first().and_then(Value::as_str),
                items.get(1).and_then(Value::as_str),
            ) else {
                return Err(format!("`skein` returned a malformed pair in ask {key:?}"));
            };
            out.push((a.to_string(), b.to_string()));
        }
        Ok(out)
    };
    let kind = match text(value, "kind")? {
        "choice" => Kind::Choice,
        "permission" => Kind::Reach,
        "unknown" => Kind::Unknown,
        other => return Err(format!("`skein` returned an unknown ask kind {other:?}")),
    };
    Ok(Ask {
        id: text(value, "id")?.to_string(),
        kind,
        title: text(value, "title")?.to_string(),
        facts: parse_pairs("facts")?,
        choices: parse_pairs("choices")?,
        waits: text(value, "waits")?.to_string(),
    })
}

/// The context usage reported by an event or a thread.
pub fn context(value: &Value) -> Result<Context, String> {
    let measured = match value.get("context_measured") {
        Some(Value::Null) => None,
        _ => Some(number(value, "context_measured")?),
    };
    Ok(Context {
        measured,
        estimated: number(value, "context_estimated")?,
        ..Context::default()
    })
}

fn cost(value: &Value) -> Result<Cost, String> {
    Ok(match text(value, "kind")? {
        "settled" => Cost::Settled(
            value["picos"]
                .as_u64()
                .or_else(|| value["picos"].as_str()?.parse().ok())
                .ok_or("`skein` returned a cost without an amount")?,
        ),
        "zero" => Cost::Settled(0),
        "not_metered" => Cost::NotMetered,
        "unknown" => Cost::Unknown,
        other => return Err(format!("`skein` returned an unknown type of cost: {other}")),
    })
}

impl ThreadHistory {
    /// `began`: the start time, for threads that do not contain a start time.
    pub fn new(name: &str, began: Ms) -> Self {
        Self {
            name: name.into(),
            at: began,
            copied: false,
            events: Vec::new(),
            not_copied: None,
            seq: 0,
            partial: None,
            partial_reasoning: None,
            open: None,
            role: String::new(),
            permissions: String::new(),
            folder: String::new(),
            reach: String::new(),
            blind: false,
            files: Files::None,
            view_notice: None,
            stopped: false,
            route: None,
            answers: None,
            message_count: 0,
            differs: None,
            failed: None,
            local: false,
            free: None,
            sent: Vec::new(),
        }
    }

    pub fn put(&mut self, ev: Ev) {
        self.events.push(Event {
            at: self.at,
            who: self.name.clone(),
            ev,
        });
    }

    /// Report the pending failure. Called once it is known that the user did not stop the work.
    pub fn add_pending_failure(&mut self) {
        if let Some(why) = self.failed.take() {
            self.put(Ev::Failed {
                why,
                way: String::new(),
            });
        }
    }

    /// All events so far, including the response being received.
    pub fn all_events(&self) -> Vec<Event> {
        let thinks = self.partial_reasoning.as_ref().map(|(at, kind, t)| Event {
            at: *at,
            who: self.name.clone(),
            ev: Ev::Reasoning {
                kind: *kind,
                text: t.as_str().into(),
                live: true,
            },
        });
        let writes = self.partial.as_ref().map(|(at, t)| Event {
            at: *at,
            who: self.name.clone(),
            ev: Ev::Partial(t.clone()),
        });
        self.events
            .iter()
            .cloned()
            .chain(thinks)
            .chain(writes)
            .collect()
    }

    /// Process one event line. Lines that describe the state of the thread are handled separately.
    pub fn hear(&mut self, value: &Value) -> Result<(), String> {
        if value["v"] != VERSION {
            return Err(crate::skein::OTHER_VERSION.into());
        }
        if value["event"] == "partial" && value["reasoning"].is_object() {
            if let Some((kind, new)) = reasoning(&value["reasoning"]) {
                let (at, _, all) = self
                    .partial_reasoning
                    .get_or_insert_with(|| (0, kind, String::new()));
                *at = now();
                all.push_str(new);
            }
            return Ok(());
        }
        if value["event"] == "partial" {
            let (at, all) = self.partial.get_or_insert_default();
            *at = now();
            all.push_str(text(value, "text")?);
            return Ok(());
        }
        // The next event either replaces this text or reports that it was interrupted.
        self.partial = None;
        self.partial_reasoning = None;
        self.seq = value["seq"].as_u64().unwrap_or(self.seq);
        let ms = value["ms"].as_u64().unwrap_or(0);
        // If the system clock was set back, preserve the order of the conversation.
        self.at = value["at"]
            .as_u64()
            .map_or(self.at.saturating_add(ms), |at| {
                if self.copied {
                    at
                } else {
                    at.max(self.at)
                }
            });
        // Records copied from the original are older than the copy.
        self.copied = value["forked_from"].is_object() || (self.copied && value["at"].is_null());
        if value["event"] != "stopped" {
            self.add_pending_failure();
        }
        match text(value, "event")? {
            "began" => {
                self.role = value["role"]
                    .as_str()
                    .map_or("no role recorded".into(), |r| format!("role {r}"));
                self.reach.clone_from(&self.role);
                // The cost of the part of the original that this thread does not contain.
                let before = &value["forked_from"]["not_copied"];
                if before.is_object() {
                    let count = |key: &str| before[key].as_u64().unwrap_or(0);
                    let picos = |key: &str| {
                        let text = || before[key].as_str()?.parse().ok();
                        before[key].as_u64().or_else(text).unwrap_or(0)
                    };
                    let (settled, largest) = (picos("settled"), picos("largest"));
                    let mut spend = Spend::default();
                    (spend.settled, spend.largest) = (settled, largest);
                    spend.in_original = settled;
                    spend.unknown = count("unknown") + count("under_way");
                    (spend.searches, spend.searched) = (count("searches"), picos("searched"));
                    self.not_copied = Some(spend);
                }
            }
            "terms" => self.terms(value)?,
            "instructions" => {
                let paths: Vec<String> = value["instructions"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|instruction| instruction["path"].as_str())
                    .map(str::to_string)
                    .collect();
                self.put(Ev::Moved {
                    what: "instructions",
                    now: paths.join(", "),
                    reach: self.reach.clone(),
                    blind: self.blind,
                    files: self.files,
                    view_notice: self.view_notice.clone(),
                });
            }
            "model" => {
                let now = (
                    text(value, "model")?.to_string(),
                    text(value, "base_url")?.to_string(),
                );
                if self.answers.as_ref() != Some(&now) {
                    let words = format!("{} at {}", now.0, now.1);
                    match self.open.filter(|_| self.answers.is_none()) {
                        // The settings that applied when the first question was asked replace those
                        // recorded before it.
                        Some(i) => {
                            if let Ev::Open { route, .. } = &mut self.events[i].ev {
                                *route = format!("first question: {words}");
                            }
                        }
                        None => self.put(Ev::Route(words)),
                    }
                    self.answers = Some(now);
                }
            }
            "said" => self.words(value)?,
            "request" => {
                let payer = text(value, "payer")?;
                self.local = payer == "local";
                let may_cost = payer != "plan" && !(self.local && self.free == Some(true));
                self.put(Ev::Request {
                    id: text(value, "id")?.into(),
                    owed: may_cost,
                })
            }
            "reply" => {
                let count = |k: &str| value[k].as_u64();
                let answered = count("tokens_out").is_some() || !text(value, "text")?.is_empty();
                match cost(&value["cost"])? {
                    _ if !self.local => {}
                    Cost::Settled(0) if answered => self.free = self.free.or(Some(true)),
                    Cost::Settled(1..) => self.free = Some(false),
                    _ if answered => self.free = Some(false),
                    _ => {}
                }
                let reply = Ev::Reply {
                    id: text(value, "id")?.into(),
                    cost: cost(&value["cost"])?,
                    tin: count("tokens_in"),
                    cached: count("tokens_cached"),
                    written: count("tokens_cache_written"),
                    tout: count("tokens_out"),
                };
                self.put(reply);
                let differs = value["differs"].as_str().map(str::to_string);
                let kind = match value["differs_kind"].as_str() {
                    Some("info") => DiffersKind::Info,
                    Some("mismatch") => DiffersKind::Mismatch,
                    _ => match differs.as_deref() {
                        Some(d)
                            if d.starts_with("no tier was requested,")
                                || d.starts_with("no tier was asked for,") =>
                        {
                            DiffersKind::Info
                        }
                        _ => DiffersKind::Mismatch,
                    },
                };
                if let Some((kind, all)) = reasoning(&value["reasoning"]) {
                    self.put(Ev::Reasoning {
                        kind,
                        text: all.trim().into(),
                        live: false,
                    });
                }
                let words = text(value, "text")?;
                if !words.trim().is_empty() {
                    // Some models end their output with empty lines.
                    self.put(Ev::Text(words.trim_end().into()));
                }
                // After the text, which may already have been displayed while it was received.
                if let Some(d) = differs.clone().filter(|_| self.differs != differs) {
                    self.put(Ev::Differs { text: d, kind });
                }
                self.differs = differs;
            }
            "tool" => {
                let (name, all) = (text(value, "name")?, sent(value));
                let id = text(value, "id")?.to_string();
                if !all.is_empty() {
                    let arg = crate::view::plural(all.len(), "subagent");
                    self.sent = all.iter().map(|h| h.name.clone()).collect();
                    self.put(Ev::Tool {
                        id: id.clone(),
                        verb: "sent".into(),
                        arg,
                    });
                    self.put(Ev::Sent { id, all });
                    return Ok(());
                }
                let (verb, arg) = match name {
                    "exec" => ("ran", value["argument"].as_str().unwrap_or("?")),
                    "read" => ("read", value["argument"].as_str().unwrap_or("?")),
                    "open" => ("opened", value["argument"].as_str().unwrap_or("?")),
                    "search" => ("searched", value["argument"].as_str().unwrap_or("?")),
                    _ => ("used", name),
                };
                self.put(Ev::Tool {
                    id,
                    verb: verb.into(),
                    arg: arg.into(),
                });
            }
            "tool_end" => {
                let ok = value["ok"]
                    .as_bool()
                    .ok_or("`skein` did not return whether a command succeeded")?;
                let how = match ok {
                    true if value["exit_code"] == 0 => How::Success,
                    true => How::Done,
                    false if value["stopped"] == true => How::Stopped,
                    false => How::Failed,
                };
                let out = text(value, "output")?.lines().map(str::to_string).collect();
                self.put(Ev::ToolEnd {
                    id: text(value, "id")?.into(),
                    end: text(value, "end")?.into(),
                    how,
                    out,
                    cut: number(value, "omitted_bytes")?,
                    ms,
                    used: used(&value["used"])?,
                });
                self.sent.clear();
                let all = sent(value);
                if !all.is_empty() {
                    self.put(Ev::Sent {
                        id: text(value, "id")?.into(),
                        all,
                    });
                }
            }
            "changed" => {
                // The number of files per command that are shown as separate steps if there are
                // others. A single additional file is shown as well.
                const MAX_FILE_STEPS: usize = 8;
                let at = value["id"].as_str().unwrap_or("").to_string();
                let files = value["files"]
                    .as_array()
                    .ok_or("`skein` did not return the changed files")?;
                let (mut more, mut named) = (Vec::new(), Vec::new());
                for (i, f) in files.iter().enumerate() {
                    let path = self.below(text(f, "path")?);
                    let verb = match text(f, "how")? {
                        "new" => "created",
                        "gone" => "deleted",
                        _ => "edited",
                    };
                    let mut end = crate::view::counts(number(f, "added")?, number(f, "removed")?);
                    let mut out: Vec<String> =
                        text(f, "patch")?.lines().map(str::to_string).collect();
                    if !out.iter().any(|l| l.starts_with("@@")) {
                        // A short description instead of a patch.
                        end = out.drain(..).next().unwrap_or(end);
                    }
                    if i >= MAX_FILE_STEPS && files.len() > MAX_FILE_STEPS + 1 {
                        more.push(format!("{verb} {path}  {end}"));
                        named.push(path);
                        continue;
                    }
                    self.change(&at, verb, path, end, out);
                }
                if !more.is_empty() {
                    let id = self.change(
                        &at,
                        "edited",
                        format!("{} more files", more.len()),
                        String::new(),
                        more,
                    );
                    self.put(Ev::Files { id, all: named });
                }
                for path in value["lost"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str)
                {
                    let path = self.below(path.trim_end_matches('/'));
                    self.change(
                        &at,
                        "deleted",
                        path,
                        "/undo can't restore it".into(),
                        Vec::new(),
                    );
                }
                if let Some(doubt) = value["doubt"].as_str() {
                    self.put(Ev::Lost(format!(
                        "{doubt}. /undo is therefore not possible."
                    )));
                }
            }
            "shortened" => {
                // Skein reports how much output it kept if it did this automatically.
                let now = match value["kept_tokens"].is_u64() {
                    true => "older command output is no longer sent, to free up context. The model can read files again.",
                    false => "images and the output of the commands above are no longer sent. The model can read files again.",
                };
                self.put(Ev::Moved {
                    what: "shorter",
                    now: now.into(),
                    reach: self.reach.clone(),
                    blind: self.blind,
                    files: self.files,
                    view_notice: self.view_notice.clone(),
                });
            }
            "not_copied" => {
                let files = number(value, "files")?;
                let (what, them) = if files == 1 {
                    ("1 file".into(), "it")
                } else {
                    (format!("{files} files"), "them")
                };
                let now = format!(
                    "/undo can't restore {what} ({} MB) if this command changes {them}. From this volume, Skein \
                     copies at most 1 GB for a turn, and no file that is larger than 64 MB or is being modified.",
                    number(value, "bytes")?.div_ceil(1 << 20)
                );
                self.put(Ev::Moved {
                    what: "no undo",
                    now,
                    reach: self.reach.clone(),
                    blind: self.blind,
                    files: self.files,
                    view_notice: self.view_notice.clone(),
                });
            }
            "search" => self.put(Ev::Searched(number(value, "price")?)),
            "busy" => {
                let seconds = value["seconds"]
                    .as_u64()
                    .ok_or("`skein` did not return the retry delay")?;
                let why = text(value, "why")?.trim_end_matches('.');
                let now = format!("{why}. Retrying in {seconds} s.");
                self.put(Ev::Moved {
                    what: "busy",
                    now,
                    reach: self.reach.clone(),
                    blind: self.blind,
                    files: self.files,
                    view_notice: self.view_notice.clone(),
                });
            }
            "undone" => {
                let files = value["files"]
                    .as_array()
                    .ok_or("`skein` did not return the restored files")?;
                let files: Vec<String> = files
                    .iter()
                    .filter_map(Value::as_str)
                    .map(|f| self.below(f))
                    .collect();
                let (are, they) = if files.len() == 1 {
                    ("is", "it was")
                } else {
                    ("are", "they were")
                };
                let what = match files.as_slice() {
                    [one] => one.clone(),
                    [some @ .., last] if some.len() < 4 => {
                        format!("{} and {last}", some.join(", "))
                    }
                    many => format!("{} and {} more files", many[..3].join(", "), many.len() - 3),
                };
                let asked = value["asked"].as_str().unwrap_or("").trim_end_matches('.');
                let of = value["commands"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|c| Some(c.as_str()?.to_string()));
                self.put(Ev::Undone {
                    what: format!("{what} {are} as {they} before “{asked}”."),
                    of: of.collect(),
                });
            }
            "lost" => {
                let id = text(value, "id")?.to_string();
                self.sent.clear();
                let why = value["why"].as_str();
                let fallback = if value["cost"].is_null() {
                    self.put(Ev::ToolEnd {
                        id,
                        end: "outcome unknown".into(),
                        how: How::Unknown,
                        out: Vec::new(),
                        cut: 0,
                        ms: 0,
                        used: None,
                    });
                    "command interrupted; execution and outcome unknown"
                } else {
                    let reply_cost = cost(&value["cost"])?;
                    let default_why = if self.local {
                        "request interrupted; delivery and outcome unknown"
                    } else {
                        match reply_cost {
                            Cost::NotMetered => {
                                "request interrupted; delivery and plan usage unknown"
                            }
                            _ => "request interrupted; delivery and cost unknown",
                        }
                    };
                    self.put(Ev::Reply {
                        id,
                        cost: reply_cost,
                        tin: None,
                        cached: None,
                        written: None,
                        tout: None,
                    });
                    default_why
                };
                let message = why.unwrap_or(fallback);
                let rendered = if message.ends_with('.') {
                    message.to_string()
                } else {
                    format!("{message}.")
                };
                self.put(Ev::Lost(rendered));
            }
            "failed" => {
                if value["not_sent"] == true {
                    if let Some(id) = value["id"].as_str() {
                        self.put(Ev::NotSent(id.to_string()));
                    }
                }
                // The reason is written as part of a sentence for the shell, but displayed
                // separately here. An address or file name is left unchanged.
                let why = text(value, "why")?;
                let first = why
                    .split(' ')
                    .next()
                    .unwrap_or_default()
                    .trim_end_matches([',', ':', ';']);
                let is_word = first.chars().all(|c| c.is_alphabetic() || c == '\'');
                let length = usize::from(is_word);
                // An action of the user is not a failure, and is reported only once, by the event
                // that follows.
                self.stopped = value["stopped"] == true;
                let mut formatted: String = why
                    .chars()
                    .take(length)
                    .flat_map(char::to_uppercase)
                    .chain(why.chars().skip(length))
                    .collect();
                if let Some((category, label)) = value.get("failure").and_then(format_failure) {
                    match category {
                        "transport" | "storage" => {
                            formatted = format!("{label}: {why}");
                        }
                        "provider" if !label.is_empty() && !formatted.contains(&label) => {
                            formatted.push_str(&label);
                        }
                        _ => {}
                    }
                }
                self.failed = Some(formatted);
            }
            "stopped" => {
                let stopped = std::mem::take(&mut self.stopped);
                self.failed = self.failed.take().filter(|_| !stopped);
                self.add_pending_failure();
                let by_user = value["by_user"]
                    .as_bool()
                    .ok_or("`skein` did not return who stopped the thread")?;
                let mut why = text(value, "why")?.to_string();
                if let Some(("process", process_detail)) =
                    value.get("failure").and_then(format_failure)
                {
                    why = format!("{process_detail}. {why}");
                }
                self.put(Ev::Stopped { by_user, why });
            }
            "finished" => self.put(Ev::Done),
            "renewed" => {}
            "ask" => {
                let ask = parse_ask(value)?;
                self.put(Ev::Ask(ask));
            }
            "answered" => {
                let id = text(value, "id")?.to_string();
                let answer_text = text(value, "text")?.to_string();
                let granted = value["granted"].as_str().map(str::to_string);
                self.put(Ev::Answered {
                    id,
                    text: answer_text,
                    granted,
                });
            }
            "withdrawn" => {
                let id = text(value, "id")?.to_string();
                let why = text(value, "why")?.to_string();
                self.put(Ev::Withdrawn { id, why });
            }
            other => return Err(format!("this `skein` returned an unknown event {other:?}")),
        }
        Ok(())
    }

    /// Add a file changed by a command as a separate step below it.
    /// Returns the ID of the step.
    fn change(
        &mut self,
        at: &str,
        verb: &str,
        path: String,
        end: String,
        out: Vec<String>,
    ) -> String {
        let id = format!("{at} {path}");
        self.put(Ev::Tool {
            id: id.clone(),
            verb: verb.into(),
            arg: path,
        });
        self.put(Ev::ToolEnd {
            id: id.clone(),
            end,
            how: How::Done,
            out,
            cut: 0,
            ms: 0,
            used: None,
        });
        id
    }

    /// A path relative to the thread's directory.
    fn below(&self, path: &str) -> String {
        let path = short(path);
        path.strip_prefix(&format!("{}/", self.folder))
            .unwrap_or(&path)
            .to_string()
    }

    /// Process the settings that apply to the thread from this point on.
    fn terms(&mut self, value: &Value) -> Result<(), String> {
        let folders = |key: &str| -> Option<Vec<String>> {
            Some(
                value[key]
                    .as_array()?
                    .iter()
                    .filter_map(Value::as_str)
                    .map(short)
                    .collect(),
            )
        };
        let reads = folders("reads").ok_or("`skein` did not return the readable directories")?;
        let writes = folders("writes").ok_or("`skein` did not return the writable directories")?;
        let sees = if let Some(who) = value["search"].as_str() {
            let pages = if value["web"] == true {
                ", reads public pages"
            } else {
                ""
            };
            format!("searches with {who}{pages}, none of your files")
        } else if value["web"] == true {
            "reads public pages, none of your files".into()
        } else if reads.is_empty() {
            "no file access".into()
        } else {
            format!("can read {}", reads.join(", "))
        };
        let (model, folder) = (text(value, "model")?, short(text(value, "folder")?));
        let route = text(value, "brief")?.to_string();
        // The ability to read the thread's own directory is not mentioned.
        let more: Vec<_> = reads.iter().filter(|r| **r != folder).cloned().collect();
        let mut sees = if reads.contains(&folder) {
            String::new()
        } else {
            format!(" · {sees}")
        };
        // The ability to change files is always mentioned.
        if writes == [folder.clone()] {
            sees += " · can change files here only";
        } else if !writes.is_empty() {
            sees += &format!(" · can change files only in {}", writes.join(", "));
        }
        if reads.contains(&folder) && !more.is_empty() {
            sees += &format!(" · can read {} too", more.join(" and "));
        }
        // Without file access, the directory is irrelevant.
        let at = if reads.is_empty() {
            String::new()
        } else {
            format!("{folder} · ")
        };
        let reach = format!("{at}{}{sees}", self.role);
        let notice = value["view_notice"]
            .as_str()
            .filter(|n| !n.is_empty())
            .map(str::to_string);
        let (moved, other) = (folder != self.folder, sees != self.permissions);
        let notice_changed = notice != self.view_notice;
        let may = if sees.is_empty() {
            "can only read this folder"
        } else {
            sees.trim_start_matches(" · ")
        };
        let (what, now) = match (moved, other) {
            (true, true) if !sees.is_empty() => ("folder", format!("now in {folder} · {may}")),
            (true, _) => ("folder", format!("now in {folder}")),
            _ => ("reach", may.to_string()),
        };
        self.folder.clone_from(&folder);
        self.reach.clone_from(&reach);
        self.permissions.clone_from(&sees);
        self.blind = reads.is_empty();
        self.files = if writes.is_empty() {
            if reads.is_empty() {
                Files::None
            } else {
                Files::Read
            }
        } else if writes.contains(&folder) {
            Files::Change
        } else {
            Files::ChangeElsewhere
        };
        self.view_notice.clone_from(&notice);
        self.answers = Some((model.into(), text(value, "base_url")?.into()));
        if self.open.is_some() {
            if self.route.as_ref() != Some(&route) {
                self.put(Ev::Route(route.clone()));
            }
            if moved || other {
                self.put(Ev::Moved {
                    what,
                    now,
                    reach,
                    blind: self.blind,
                    files: self.files,
                    view_notice: notice,
                });
            } else if notice_changed {
                self.put(Ev::Moved {
                    what: "notice",
                    now: String::new(),
                    reach,
                    blind: self.blind,
                    files: self.files,
                    view_notice: notice,
                });
            }
        }
        self.route = Some(route);
        Ok(())
    }

    fn words(&mut self, value: &Value) -> Result<(), String> {
        let mut words = picture::brief(text(value, "text")?, &picture::names(&value["pictures"]));
        let lead = value["by"] == "lead";
        if let Some(p) = value["piped"].as_str() {
            words += &match lead {
                true => format!(
                    "\n\n[{} bytes were passed on verbatim with this message]",
                    p.len()
                ),
                false => format!("\n\n[{} bytes of piped input]", p.len()),
            };
        }
        if value["by"] == "piped" {
            words += "\n\n[piped input]";
        }
        if self.open.is_some() {
            if value["midway"] != true {
                self.put(Ev::Turn);
                // Reported once per question.
                self.differs = None;
            }
            self.message_count += 1;
            let id = format!("say{}", self.message_count);
            self.put(Ev::Heard {
                id,
                text: words,
                lead,
            });
        } else {
            // Replaces the placeholder shown until the first message was known.
            if matches!(self.events.first().map(|e| &e.ev), Some(Ev::Open { .. })) {
                self.events.clear();
            }
            self.open = Some(self.events.len());
            let route = self
                .route
                .clone()
                .unwrap_or("route not recorded yet".into());
            self.put(Ev::Open {
                title: words,
                role: self.role.clone(),
                route,
                reach: self.reach.clone(),
                blind: self.blind,
                files: self.files,
                lead,
                timed: value["at"].is_u64(),
            });
            if let Some(notice) = self.view_notice.clone() {
                self.put(Ev::Moved {
                    what: "notice",
                    now: String::new(),
                    reach: self.reach.clone(),
                    blind: self.blind,
                    files: self.files,
                    view_notice: Some(notice),
                });
            }
            if let Some(spend) = self.not_copied.clone() {
                self.put(Ev::NotCopied(spend));
            }
            self.put(Ev::Turn);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn live_reasoning_is_replaced_by_the_recorded_reply() {
        let mut history = ThreadHistory::new("demo", 0);
        let mut hear = |more: Value| {
            let mut line = json!({"v": VERSION, "thread": "t1"});
            line.as_object_mut()
                .unwrap()
                .extend(more.as_object().unwrap().clone());
            history.hear(&line).unwrap();
            let kept = history.all_events().into_iter().filter_map(|e| match e.ev {
                Ev::Reasoning { text, live, .. } => Some(format!("{text}/{live}")),
                Ev::Partial(t) | Ev::Text(t) => Some(t),
                Ev::Differs { text, .. } => Some(text),
                _ => None,
            });
            kept.collect::<Vec<_>>()
        };
        let part = |kind: &str, text: &str| {
            json!({"event": "partial", "id": "1", "text": "",
                "reasoning": {"kind": kind, "text": text}})
        };
        hear(part("text", "Let me "));
        assert_eq!(hear(part("text", "see.")), ["Let me see./true"]);
        // A kind from a later version is not displayed as something else.
        assert_eq!(hear(part("new", "?")), ["Let me see./true"]);
        assert_eq!(
            hear(json!({"event": "partial", "id": "1", "text": "Yes"})),
            ["Let me see./true", "Yes"]
        );
        let reply = json!({"event": "reply", "id": "1", "ms": 1, "seq": 1, "text": "Yes.",
            "cost": {"kind": "not_metered"}, "differs": "a deviation",
            "reasoning": {"kind": "text", "text": "Let me see."}});
        assert_eq!(hear(reply), ["Let me see./false", "Yes.", "a deviation"]);
    }

    #[test]
    fn lost_event_uses_engine_wording_and_preserves_legacy_fallback() {
        let mut history = ThreadHistory::new("demo", 0);
        history
            .hear(&json!({
                "v": VERSION,
                "thread": "t1",
                "seq": 1,
                "at": 1000,
                "event": "said",
                "text": "hi",
                "by": "owner",
                "piped": null,
                "note": null,
                "midway": false
            }))
            .unwrap();
        // Engine-provided `why` is the single source of truth.
        history
            .hear(&json!({
                "v": VERSION,
                "thread": "t1",
                "event": "lost",
                "id": "r1",
                "cost": {"kind": "unknown"},
                "why": "request interrupted; delivery and cost unknown"
            }))
            .unwrap();
        // Legacy `lost` event omitting `why` still renders accurate fallback wording.
        history
            .hear(&json!({
                "v": VERSION,
                "thread": "t1",
                "event": "lost",
                "id": "r2",
                "cost": {"kind": "not_metered"}
            }))
            .unwrap();
        history.local = true;
        history
            .hear(&json!({
                "v": VERSION,
                "thread": "t1",
                "event": "lost",
                "id": "r3",
                "cost": {"kind": "unknown"}
            }))
            .unwrap();
        history
            .hear(&json!({
                "v": VERSION,
                "thread": "t1",
                "event": "lost",
                "id": "t1",
                "cost": null
            }))
            .unwrap();

        let lost: Vec<&str> = history
            .events
            .iter()
            .filter_map(|event| match &event.ev {
                Ev::Lost(text) => Some(text.as_str()),
                _ => None,
            })
            .collect();
        assert_eq!(
            lost,
            vec![
                "request interrupted; delivery and cost unknown.",
                "request interrupted; delivery and plan usage unknown.",
                "request interrupted; delivery and outcome unknown.",
                "command interrupted; execution and outcome unknown.",
            ]
        );
    }

    #[test]
    fn structured_failure_renders_process_transport_provider_and_storage_causes() {
        let mut history = ThreadHistory::new("demo", 0);
        history
            .hear(&json!({
                "v": VERSION,
                "thread": "t1",
                "seq": 1,
                "at": 1000,
                "event": "said",
                "text": "hi",
                "by": "owner",
                "piped": null,
                "note": null,
                "midway": false
            }))
            .unwrap();
        history
            .hear(&json!({
                "v": VERSION,
                "thread": "t1",
                "event": "failed",
                "why": "nothing was sent: can't reach https://x.invalid: lookup failed",
                "id": "r1",
                "not_sent": true,
                "failure": {
                    "category": "transport",
                    "phase": "dns",
                    "host": "x.invalid",
                    "detail": "nothing was sent: can't reach https://x.invalid: lookup failed"
                }
            }))
            .unwrap();
        history
            .hear(&json!({
                "v": VERSION,
                "thread": "t1",
                "event": "stopped",
                "reason": "broke_off",
                "by_user": false,
                "why": "request interrupted; delivery and cost unknown",
                "failure": {
                    "category": "process",
                    "signal": 6,
                    "signal_name": "SIGABRT",
                    "stderr": "objc[44009]: +[NSString initialize] may have been in progress\nmore",
                    "detail": "Worker terminated: SIGABRT (6)"
                }
            }))
            .unwrap();
        let failed: Vec<&str> = history
            .events
            .iter()
            .filter_map(|e| match &e.ev {
                Ev::Failed { why, .. } => Some(why.as_str()),
                _ => None,
            })
            .collect();
        let stopped: Vec<&str> = history
            .events
            .iter()
            .filter_map(|e| match &e.ev {
                Ev::Stopped { why, .. } => Some(why.as_str()),
                _ => None,
            })
            .collect();
        assert_eq!(
            failed,
            vec!["Transport failed (DNS): nothing was sent: can't reach https://x.invalid: lookup failed"]
        );
        assert_eq!(
            stopped,
            vec![
                "Worker terminated: SIGABRT (6): objc[44009]: +[NSString initialize] may have been in progress. request interrupted; delivery and cost unknown"
            ]
        );
    }
}
