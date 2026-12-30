//! Requests recorded for cost and usage reports, including records retained after thread deletion.

use crate::config::is_loopback_base_url;
use crate::durability::{durable_sync_dir, durable_sync_file};
use crate::events::plain;
use crate::journal::{self, Effect, ModelRequest, Outcome, Record, Speaker, Thread};
use crate::money::{BillingOutcome, PicoUsd};
use crate::paths::state_folder;
use crate::provider::{Api, ReplyStatus};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use skein_shared::text::single_line;
use std::collections::HashMap;
use std::fs;
use std::io::Write;
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::{Path, PathBuf};

/// The day of requests recorded by older versions, which did not store the time.
pub const UNDATED: &str = "undated";

/// Shown in place of a model for web searches.
const SEARCH: &str = "web search";

/// A request that was sent or may have been sent.
#[derive(Serialize, Deserialize)]
pub struct Call {
    pub day: String,
    pub model: String,
    /// The provider. Not recorded by older versions.
    #[serde(default)]
    pub through: String,
    /// `None` if no result was recorded.
    pub billing: Option<BillingOutcome>,
    pub on_a_plan: bool,
    /// `None` if there was no result, or if the thread was deleted by a version that kept only the
    /// cost.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub usage: Option<Usage>,
    /// Whether a subagent sent it. `None` if the thread was deleted by a version that did not keep
    /// this.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by_subagent: Option<bool>,
    /// Whether it is a web search and not a request to a model.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub search: bool,
}

/// The token counts as reported by the provider, and the duration as measured by Skein.
#[derive(Clone, Copy, Serialize, Deserialize)]
pub struct Usage {
    pub tokens_in: Option<u64>,
    /// The part of `tokens_in` that the provider read from its cache.
    pub tokens_cached: Option<u64>,
    pub tokens_out: Option<u64>,
    pub ms: u64,
}

/// Totals that keep settled costs, unknown costs and subscription usage separate, as the accounting
/// guarantees require.
#[derive(Default)]
pub struct Sum {
    /// The sum of the costs that the provider reported. `None` until one is added.
    pub settled: Option<PicoUsd>,
    /// The number of requests whose cost is unknown.
    pub unknown: u64,
    /// The number of requests that used a subscription rather than metered billing.
    pub plan: u64,
}

impl Sum {
    /// Add one request. A cost that is not settled increments `unknown` or `plan` instead, so that
    /// the three totals never mix.
    pub fn add(&mut self, call: &Call) -> Result<(), String> {
        let known = match &call.billing {
            Some(BillingOutcome::Settled { cost_picos }) => *cost_picos,
            Some(BillingOutcome::VerifiedZero { .. }) => PicoUsd::ZERO,
            Some(BillingOutcome::NotMetered) => {
                self.plan += 1;
                return Ok(());
            }
            None if call.on_a_plan => {
                self.plan += 1;
                return Ok(());
            }
            None | Some(BillingOutcome::Unknown { .. }) => {
                self.unknown += 1;
                return Ok(());
            }
        };
        let settled = self.settled.unwrap_or_default();
        self.settled = Some(settled.checked_add(known)?);
        Ok(())
    }

    pub fn fields(&self) -> Value {
        json!({"settled": self.settled.map(|s| s.to_string()), "unknown": self.unknown, "plan": self.plan})
    }

    pub fn cells(&self) -> [String; 3] {
        let some = |n: u64| {
            if n == 0 {
                "-".to_string()
            } else {
                n.to_string()
            }
        };
        [
            self.settled.map_or("-".to_string(), |s| s.to_string()),
            some(self.unknown),
            some(self.plan),
        ]
    }
}

/// The recorded requests of one or more threads, by ID. `None` records a request that was never
/// sent.
pub type Calls = HashMap<String, Option<Call>>;

/// One stored thread location as seen by the accounting scan.
#[derive(Clone)]
pub struct ThreadSite {
    /// The thread's directory.
    pub dir: PathBuf,
    /// How the thread is named in messages: a path, or a name that is unique among duplicates.
    pub command_name: String,
    /// Whether the thread is a subagent.
    pub subagent: bool,
    /// The directory of the lead of a subagent.
    pub lead_dir: Option<PathBuf>,
}

/// Collect the requests of a thread into `all`. A fork contains copies of the original's requests,
/// which share their IDs, so `count` keeps one copy of each.
fn calls(thread: &Thread, is_subagent: bool, all: &mut Calls) {
    let records = &thread.records;
    let times = &thread.times;
    let mut speaker = None;
    let mut open: HashMap<&str, (&ModelRequest, String, bool)> = HashMap::new();
    let mut searches: HashMap<&str, Call> = HashMap::new();
    for (index, record) in records.iter().enumerate() {
        let at = times.get(index).and_then(|time| *time);
        match record {
            Record::Say { by, .. } => speaker = *by,
            Record::Intent {
                id,
                effect: Effect::Model(request),
            } => {
                let by_subagent = is_subagent || speaker == Some(Speaker::Lead);
                open.insert(id, (request, day_of(at), by_subagent));
            }
            Record::Receipt {
                id,
                duration_ms,
                outcome: Outcome::Model(reply),
            } => {
                let Some((request, day, by_subagent)) = open.remove(id.as_str()) else {
                    continue;
                };
                // A request that failed local preflight was never sent, so it contributes nothing.
                let sent = reply.status != ReplyStatus::NotSent;
                let usage = Usage {
                    tokens_in: reply.prompt_tokens,
                    tokens_cached: reply.cached_tokens,
                    tokens_out: reply.completion_tokens,
                    ms: *duration_ms,
                };
                let call = || Call {
                    usage: Some(usage),
                    by_subagent: Some(by_subagent),
                    ..call_of_request(request, day, Some(reply.billing.clone()))
                };
                count(all, id.clone(), sent.then(call));
            }
            Record::Intent {
                id,
                effect: Effect::Search(search),
            } => {
                let host = search.url.split('/').nth(2).unwrap_or(&search.url);
                let through = single_line(&format!("{} at {host}", search.by));
                let day = day_of(at);
                let by_subagent = Some(is_subagent || speaker == Some(Speaker::Lead));
                searches.insert(
                    id,
                    Call {
                        day,
                        model: SEARCH.to_string(),
                        through,
                        billing: None,
                        on_a_plan: false,
                        usage: None,
                        by_subagent,
                        search: true,
                    },
                );
            }
            Record::Receipt {
                id,
                outcome: Outcome::Search(end),
                ..
            } => {
                let Some(mut call) = searches.remove(id.as_str()) else {
                    continue;
                };
                let reason = "the service reports no price".to_string();
                call.billing = Some(BillingOutcome::Unknown {
                    reason,
                    reported_cost_picos: None,
                });
                count(all, id.clone(), end.sent.then_some(call));
            }
            _ => {}
        }
    }
    for (id, (request, day, by_subagent)) in open {
        let call = Call {
            by_subagent: Some(by_subagent),
            ..call_of_request(request, day, None)
        };
        count(all, id.to_string(), Some(call));
    }
    for (id, call) in searches {
        count(all, id.to_string(), Some(call));
    }
}

fn day_of(at: Option<u64>) -> String {
    match at {
        Some(time) => crate::time::format_time(time)[..10].to_string(),
        // Older records have no time.
        None => UNDATED.to_string(),
    }
}

fn call_of_request(request: &ModelRequest, day: String, billing: Option<BillingOutcome>) -> Call {
    let model = single_line(request.params["model"].as_str().unwrap_or("unknown model"));
    let host = request
        .base_url
        .split('/')
        .nth(2)
        .unwrap_or(&request.base_url);
    // Only the providers named in the request can answer it, so they also identify the recipient if
    // the response was lost.
    let mut named = Vec::new();
    if let Some(only) = request.params["provider"]["only"].as_array() {
        for provider in only {
            if let Some(provider) = provider.as_str() {
                named.push(provider);
            }
        }
    }
    let named = named.join(", ");
    let through = match request.api {
        Api::Responses => "ChatGPT plan".to_string(),
        Api::ClaudeCode => "Claude plan".to_string(),
        Api::Chat if is_loopback_base_url(&request.base_url) => "this computer".to_string(),
        Api::Chat if named.is_empty() => single_line(host).to_string(),
        Api::Chat => single_line(&format!("{named} at {host}")).to_string(),
    };
    Call {
        day,
        model,
        through,
        billing,
        on_a_plan: !request.may_cost(),
        usage: None,
        by_subagent: None,
        search: false,
    }
}

/// The directory with the requests of deleted threads: the date, model, cost, token counts and
/// duration of each, but no text and no name of a thread or file.
fn spent() -> Result<PathBuf, String> {
    Ok(state_folder()?.join("spent"))
}

/// Count a request once, even if it exists in several threads, and prefer the most complete copy.
/// `None`: the request was never sent.
fn count(all: &mut Calls, id: String, call: Option<Call>) {
    // A thread deleted by an older version has a result but no token counts.
    let known = |call: &Option<Call>| match call {
        Some(call) if call.billing.is_none() => 0,
        Some(call) if call.usage.is_none() => 1,
        _ => 2,
    };
    if all.get(&id).is_none_or(|old| known(old) < known(&call)) {
        all.insert(id, call);
    }
}

fn read_spent(file: &Path) -> Result<Calls, String> {
    let text = fs::read(file).map_err(|e| format!("{}: {e}", file.display()))?;
    let mut all: Calls =
        serde_json::from_slice(&text).map_err(|e| format!("{}: {e}", file.display()))?;
    // Versions before 2026-12-28 identified searches only by this name, which no model has.
    for entry in all.values_mut() {
        if let Some(call) = entry.as_mut() {
            if call.by_subagent.is_none() {
                call.search |= call.model == SEARCH;
            }
        }
    }
    Ok(all)
}

/// Save the usage of a thread before it is deleted. A copy with the same ID may contain other
/// requests.
pub fn keep(thread: &Thread, is_subagent: bool) -> Result<(), String> {
    let dir = spent()?;
    let file = dir.join(format!("{}.json", thread.id()));
    let error = |e: std::io::Error| format!("failed to save its usage: {}: {e}", file.display());
    let mut all = if file.exists() {
        read_spent(&file)?
    } else {
        Calls::new()
    };
    calls(thread, is_subagent, &mut all);
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(&dir)
        .map_err(error)?;
    let part = file.with_extension("part");
    let mut output = fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .open(&part)
        .map_err(error)?;
    let encoded = serde_json::to_string(&all).map_err(|e| e.to_string())?;
    output.write_all(encoded.as_bytes()).map_err(error)?;
    durable_sync_file(&output).map_err(error)?;
    fs::rename(&part, &file).map_err(error)?;
    durable_sync_dir(&dir).map(|_| ()).map_err(error)
}

/// The files with the requests of deleted threads. `ends` are file name extensions: `part` is a
/// file whose writing was interrupted.
fn retained(ends: &[&str]) -> Result<Vec<PathBuf>, String> {
    let dir = spent()?;
    let entries = match fs::read_dir(&dir) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        other => other,
    };
    let entries = entries.map_err(|e| format!("{}: {e}", dir.display()))?;
    let mut files = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|e| format!("{}: {e}", dir.display()))?;
        let path = entry.path();
        let matches = path
            .extension()
            .is_some_and(|extension| ends.iter().any(|end| extension == *end));
        if matches {
            files.push(path);
        }
    }
    Ok(files)
}

/// The retained usage records that can be deleted.
pub fn retained_files() -> Result<Vec<PathBuf>, String> {
    retained(&["json", "part"])
}

/// Delete the retained usage records after the caller has obtained confirmation.
pub fn delete_retained_files(files: &[PathBuf]) -> Result<(), String> {
    for file in files {
        match fs::remove_file(file) {
            // Another process may have just completed or deleted it.
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
                return Err(format!("{}: {e}", file.display()))
            }
            _ => {}
        }
    }
    durable_sync_dir(&spent()?)
        .map(|_| ())
        .map_err(|e| format!("usage records: {e}"))
}

/// Add the requests of deleted threads. Returns a description of anything that could not be read.
fn deleted(all: &mut Calls) -> Vec<String> {
    let files = match retained(&["json"]) {
        Ok(files) => files,
        Err(e) => return vec![e],
    };
    let mut missing = Vec::new();
    for file in files {
        match read_spent(&file) {
            Ok(some) => {
                for (id, call) in some {
                    count(all, id, call);
                }
            }
            Err(e) => missing.push(e),
        }
    }
    missing
}

/// The requests of all stored and deleted threads, and a description of what could not be included.
/// `visit` is called for each stored thread.
pub fn all_calls(
    sites: &[ThreadSite],
    mut visit: impl FnMut(&ThreadSite, &Thread),
) -> Result<(Calls, Vec<String>), String> {
    let mut all = Calls::new();
    let mut missing = Vec::new();
    for site in sites {
        let trouble = match journal::read(&site.dir) {
            Ok((thread, tail)) => {
                calls(&thread, site.subagent, &mut all);
                visit(site, &thread);
                // A thread that is being written may end with a record that is not complete yet.
                if journal::in_use(&site.dir) == Ok(true) {
                    None
                } else {
                    crate::frame::tail_problem(&tail)
                }
            }
            // The thread was deleted in the meantime, and is counted below.
            Err(_) if !site.dir.exists() => None,
            Err(e) => Some(e),
        };
        if let Some(why) = trouble {
            missing.push(format!(
                "{} is not completely included: {}",
                site.command_name,
                plain(&why)
            ));
        }
    }
    for why in deleted(&mut all) {
        missing.push(format!(
            "deleted threads are not completely included: {}",
            plain(&why)
        ));
    }
    Ok((all, missing))
}
