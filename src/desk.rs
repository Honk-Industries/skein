//! `skein list`, `show`, `search`, `stop` and related commands, which operate on stored threads. Viewing a
//! thread never modifies it.
//!
//! With `-j`, they print the data on which user interfaces are based: the state of threads and the events of
//! a thread (`skein::events`). Formatted output is produced by the application, `skein-app`, a separate
//! program. This keeps the interface code out of the process that has access to the API keys.

use crate::ask::{
    home, lock_thread, new_price, new_provider, report_result, resume, state_folder, with_hint,
    Fail, Resume,
};
use crate::voice::{below, clean, note, one_line, say, Ending};
use crate::Given;
use serde_json::{json, Value};
use skein::changes;
use skein::context::Context;
use skein::events::{self, Event, EventBuilder, Line};
use skein::follow::{self, Listener, News};
use skein::frame::Tail;
use skein::http_client::ReplyStatus;
use skein::journal::{self, Outcome, Record, Thread};
use skein::notes;
use skein::picture::Picture;
use skein::role::{check_name, context_limit, route_in};
use skein::spend::Spend;
use skein::subagents;
use skein::v1;
use std::collections::HashMap;
use std::fs;
use std::io::{BufWriter, IsTerminal, StdoutLock, Write};
use std::os::unix::fs::DirBuilderExt;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, UNIX_EPOCH};

const APP: &str = "skein-app";

/// Replace this process with the application.
pub fn app(args: &[&str]) -> Result<i32, Fail> {
    let me = std::env::current_exe()
        .and_then(fs::canonicalize)
        .map_err(|e| format!("failed to determine the path of this program: {e}"))?;
    let app = me.with_file_name(APP);
    let e = std::process::Command::new(&app).args(args).exec();
    Err(format!("{}: {e}", app.display()).into())
}

pub fn is_for_a_person() -> bool {
    std::io::stdin().is_terminal() && std::io::stdout().is_terminal()
}

// ---- threads ----

#[derive(Clone)]
pub struct Place {
    /// Empty for a thread without a role.
    pub role: String,
    pub name: String,
    pub dir: PathBuf,
    /// The path, if the thread is stored outside the usual directory.
    pub path: Option<String>,
}

impl Place {
    /// The name to display. Threads in different roles can have the same name.
    fn called_among(&self, all: &[Place]) -> String {
        // Subagents whose leads have the same name are distinguished in the same way.
        let top = self.name.split('/').next().unwrap_or("");
        match all.iter().filter(|o| o.name == top).count() {
            0 | 1 => self.name.clone(),
            _ => format!("{}:{}", self.role, self.name),
        }
    }

    pub fn called(&self) -> Result<String, String> {
        Ok(self.called_among(&places()?))
    }

    /// The name as an argument for a command line.
    pub fn typed(&self) -> String {
        let word = self
            .path
            .clone()
            .unwrap_or_else(|| self.called().unwrap_or_else(|_| self.name.clone()));
        let plain = |c: char| c.is_ascii_alphanumeric() || "/._:-".contains(c);
        if word.chars().all(plain) {
            word
        } else {
            format!("'{}'", word.replace('\'', "'\\''"))
        }
    }
}

/// All stored threads, each followed by its subagents, which are named `lead/subagent`. Directories without a
/// journal are skipped.
pub fn places() -> Result<Vec<Place>, String> {
    let root = state_folder()?.join("threads");
    let inside = |dir: &Path| -> Result<Vec<String>, String> {
        let list = match fs::read_dir(dir) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
            other => other.and_then(|l| l.collect::<Result<Vec<_>, _>>()),
        };
        let list = list.map_err(|e| format!("{}: {e}", dir.display()))?;
        let names = list
            .into_iter()
            .filter(|e| e.path().is_dir())
            .filter_map(|e| e.file_name().into_string().ok());
        Ok(names.filter(|n| check_name("name", n).is_ok()).collect())
    };
    let mut out = Vec::new();
    for role in inside(&root)? {
        for name in inside(&root.join(&role))? {
            let dir = root.join(&role).join(&name);
            if dir.join(journal::FILE).is_file() {
                let its = subagents::subagent_dirs(&dir)
                    .into_iter()
                    .filter(|d| d.join(journal::FILE).is_file());
                let its = its.map(|d| Place {
                    role: role.clone(),
                    name: subagents::qualified_name(&d),
                    dir: d,
                    path: None,
                });
                let its: Vec<Place> = its.collect();
                out.push(Place {
                    role: role.clone(),
                    name,
                    dir,
                    path: None,
                });
                out.extend(its);
            }
        }
    }
    Ok(out)
}

/// Find a thread by name, by unambiguous prefix or by path. An ambiguous prefix is an error.
pub fn find(name: &str) -> Result<Place, Fail> {
    let none = || Fail::from(format!("thread {name:?} not found")).hint("skein list");
    let all = places()?;
    let mut fits = all.clone();
    let (role, bare) = name
        .split_once(':')
        .map_or((None, name), |(r, n)| (Some(r), n));
    // The name of a subagent contains a slash, like a path.
    let is_subagent = |p: &Place| {
        role.is_none_or(|r| p.role == r) && p.name.contains('/') && p.name.starts_with(bare)
    };
    if name.contains('/') && !fits.iter().any(is_subagent) {
        let dir = fs::canonicalize(name).map_err(|_| none())?;
        if let Some(i) = fits
            .iter()
            .position(|p| fs::canonicalize(&p.dir).is_ok_and(|d| d == dir))
        {
            return Ok(fits.swap_remove(i));
        }
        if !dir.join(journal::FILE).is_file() && !v1::exists(&dir) {
            return Err(none());
        }
        let role = journal::read(&dir)
            .ok()
            .and_then(|(t, _)| t.role().map(str::to_string));
        let path = dir
            .to_str()
            .ok_or("the path of the thread is not valid UTF-8")?
            .to_string();
        let name = dir.file_name().map_or_else(
            || "thread".to_string(),
            |n| n.to_string_lossy().into_owned(),
        );
        return Ok(Place {
            role: role.unwrap_or_default(),
            name,
            dir,
            path: Some(path),
        });
    }
    if bare.is_empty() {
        return Err(none());
    }
    let same_kind = |p: &Place| p.name.contains('/') == bare.contains('/');
    fits.retain(|p| role.is_none_or(|r| p.role == r) && same_kind(p) && p.name.starts_with(bare));
    if fits.iter().any(|p| p.name == bare) {
        fits.retain(|p| p.name == bare);
    }
    match fits.len() {
        1 => Ok(fits.remove(0)),
        0 => Err(none()),
        _ => {
            let mut some: Vec<String> = fits.iter().map(|p| p.called_among(&all)).collect();
            some.sort();
            some.truncate(6);
            Err(
                Fail::from(format!("{name:?} is ambiguous: {}", some.join(", ")))
                    .hint("skein list"),
            )
        }
    }
}

/// Why only the first part of a thread could be read.
pub fn part(tail: &Tail) -> Option<String> {
    match tail {
        Tail::Clean => None,
        Tail::Torn { detail, .. } | Tail::Corrupt { detail, .. } => Some(detail.clone()),
    }
}

fn changed(dir: &Path) -> u64 {
    let at = fs::metadata(dir.join(journal::FILE))
        .and_then(|m| m.modified())
        .ok();
    at.and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_millis() as u64)
}

/// Read a thread and determine whether it is working. If it changed in the meantime, it is read again, so
/// that work that has just ended isn't reported as interrupted.
fn look(p: &Place, name: &str) -> Value {
    let mut tries = 0;
    loop {
        let before = (follow::at_work(&p.dir), changed(&p.dir));
        let read = journal::read(&p.dir);
        let after = (follow::at_work(&p.dir), changed(&p.dir));
        tries += 1;
        if before == after || tries == 5 {
            // A thread that keeps changing is considered to be working.
            let working = after.0.map(|busy| busy || before.1 != after.1);
            let (t, tail) = match read {
                Ok((t, tail)) => (t, Ok(tail)),
                Err(e) => (Thread::default(), Err(e)),
            };
            return row(p, name, &t, &tail, &working);
        }
    }
}

/// The state of a thread, as provided to user interfaces. All values come from the journal.
fn row(
    p: &Place,
    name: &str,
    t: &Thread,
    tail: &Result<Tail, String>,
    working: &Result<bool, String>,
) -> Value {
    let (state, detail) = match tail {
        _ if *working == Ok(true) => ("working", None),
        _ if working.is_err() => ("unknown", working.clone().err()),
        Err(e) => ("damaged", Some(e.clone())),
        Ok(Tail::Torn { detail, .. } | Tail::Corrupt { detail, .. }) => {
            ("damaged", Some(detail.clone()))
        }
        Ok(Tail::Clean) => {
            let ending = events::ending(t);
            (ending.state, ending.why)
        }
    };
    let began = t.records.iter().find_map(|r| match r {
        Record::Open { unix_ms, .. } => Some(*unix_ms),
        _ => None,
    });
    // Don't suggest a command that sends a request while a response may still be pending.
    let idle = *working == Ok(false);
    let brief = |all: &[Picture]| all.iter().map(Picture::brief).collect::<Value>();
    let asked = t.records.iter().find_map(|r| match r {
        Record::Say { text, pictures, .. } => Some((text, pictures)),
        _ => None,
    });
    let waiting = notes::waiting(&p.dir, idle.then_some(t))
        .into_iter()
        .map(|mut n| {
            let with = brief(&std::mem::take(&mut n.pictures));
            let mut v = json!(n);
            v["pictures"] = with;
            v
        });
    // The model's last answer, not including text that accompanied a tool call.
    let answer = t.records.iter().rev().find_map(|r| match r {
        Record::Receipt {
            outcome: Outcome::Model(m),
            ..
        } if m.status == ReplyStatus::Completed && m.tool_calls.is_empty() => Some(&m.text),
        _ => None,
    });
    let needs = match t.terms() {
        _ if !idle => None,
        None => Some("folder"),
        Some(terms)
            if terms.route.spends_money()
                && Spend::of_all(t, &p.dir).is_ok_and(|s| s.estimate() == Ok(None)) =>
        {
            Some("cost")
        }
        Some(_) => None,
    };
    let context = Context::of(t);
    let was = t.terms().map(|t| &t.route);
    let file = t.terms().and_then(|t| {
        route_in(
            &home().ok()?.join(".config/skein"),
            &t.route.name,
            &p.role,
            Path::new(&t.folder),
        )
    });
    let resume = if idle { resume(p, t, tail) } else { None };
    json!({
        // Unaffected by renaming.
        "id": t.id(),
        "name": name,
        "role": p.role,
        // The name of the route, if recorded.
        "route": was.map(|r| &r.name),
        "away": is_archived(&p.dir, t),
        "folder": t.terms().map(|t| &t.folder),
        "state": state,
        "detail": detail,
        "asked": asked.map(|a| a.0),
        "asked_with": brief(asked.map_or(&[], |a| a.1)),
        "answer": answer,
        "began_unix_ms": began,
        "changed_unix_ms": changed(&p.dir),
        // The number of records that this state is based on. Not every record produces an event.
        "records": t.records.len(),
        // Continuing without a new message would repeat a request that may already have been billed.
        "resend": t.last_call_unanswered(),
        // The provider that will receive the next message, if it hasn't received this thread before.
        "new_provider": t.terms().and_then(|terms| new_provider(t, &terms.route)),
        "new_price": file.as_ref().and_then(|r| new_price(t, r)),
        // Changes to the route file that the user has to accept.
        "new_route": was.zip(file.as_ref()).and_then(|(r, now)| Some(json!({"name": r.name, "changes": r.changed(now)?}))),
        "effort_used": events::effort_used(t),
        "context_measured": context.measured,
        "context_estimated": context.estimated,
        "context_limit": file.as_ref().and_then(|r| r.context_tokens),
        // The option required to continue: `-C` or `--accept-unknown-cost`.
        "needs": needs,
        // Messages that have not been read yet.
        "waiting": waiting.collect::<Vec<_>>(),
        "go_on": resume.map(|r| r.command(p)),
        // What that command does: `retry` or `shorten`.
        "go_on_with": resume.map(Resume::name),
    })
}

// ---- skein put-away ----

const ARCHIVED_FILE: &str = "away";

/// The file contains the number of records at the time. The thread reappears when a record is added.
fn is_archived(dir: &Path, t: &Thread) -> bool {
    fs::read_to_string(dir.join(ARCHIVED_FILE)).is_ok_and(|n| n == t.records.len().to_string())
}

pub fn put_away(g: &Given) -> Result<i32, Fail> {
    let place = find(&g.operands[0])?;
    if place.path.is_some() {
        return Err("this thread is outside Skein's thread directory, so it isn't listed".into());
    }
    let (t, _) = journal::read(&place.dir)?;
    if journal::in_use(&place.dir)? {
        return Err(
            Fail::from("this thread is working").hint(format!("skein show -f {}", place.typed()))
        );
    }
    let file = place.dir.join(ARCHIVED_FILE);
    fs::write(&file, t.records.len().to_string())
        .map_err(|e| Fail::failed(format!("{}: {e}", file.display())))?;
    Ok(0)
}

// ---- skein rm ----

/// Permanently delete a thread, including its output and unsent draft. Its cost was still incurred, so it
/// continues to be counted. A request without a recorded result is counted as unknown.
pub fn rm(g: &Given) -> Result<i32, Fail> {
    let place = find(&g.operands[0])?;
    let by_hand = |why: &str| {
        Fail::failed(format!(
            "{why}; to delete it manually, remove this directory: {}",
            place.dir.display()
        ))
    };
    if place.path.is_some() || place.dir.symlink_metadata().is_ok_and(|m| m.is_symlink()) {
        return Err(by_hand("this thread is outside Skein's thread directory"));
    }
    if let Some((lead, _)) = place
        .typed()
        .rsplit_once('/')
        .filter(|_| subagents::lead(&place.dir).is_some())
    {
        // The cost of a subagent counts towards the threshold of its lead.
        let hint = format!("skein rm {lead}");
        return Err(Fail::from("a subagent can only be deleted together with its lead").hint(hint));
    }
    if ![&place.name, &format!("{}:{}", place.role, place.name)].contains(&&g.operands[0]) {
        // A prefix is sufficient to view a thread, but not to delete it.
        return Err(format!(
            "nothing was deleted; enter the full name: {}",
            place.typed()
        )
        .into());
    }
    delete(&place).map(|()| 0)
}

fn delete(place: &Place) -> Result<(), Fail> {
    let mut all = vec![place.clone()];
    for dir in subagents::subagent_dirs(&place.dir)
        .into_iter()
        .filter(|d| d.join(journal::FILE).is_file())
    {
        all.push(Place {
            role: place.role.clone(),
            name: subagents::qualified_name(&dir),
            dir,
            path: None,
        });
    }
    // Before deleting anything, make sure that everything can be deleted and that the cost has been recorded.
    let (mut held, mut threads) = (Vec::new(), Vec::new());
    for p in &all {
        let by_hand = |why: &str| {
            Fail::failed(format!(
                "{why}; to delete it manually, remove this directory: {}",
                p.dir.display()
            ))
        };
        let hold = follow::attend_briefly(&p.dir);
        held.push(hold.map_err(|e| Fail::from(e).hint(format!("skein stop {}", p.typed())))?);
        let (t, tail) =
            journal::read(&p.dir).map_err(|e| by_hand(&format!("its cost can't be read: {e}")))?;
        if let Tail::Corrupt { detail, .. } = tail {
            return Err(by_hand(&format!(
                "its cost can't be read completely: {detail}"
            )));
        }
        threads.push(t);
    }
    threads
        .iter()
        .zip(&all)
        .try_for_each(|(t, p)| crate::cost::keep(t, p.name.contains('/')))
        .map_err(Fail::failed)?;
    let state = state_folder()?;
    // A copy of a thread has the same ID. These files belong to the thread named in the anchor. Remove the
    // anchors first, while the thread directory still exists, and the drafts after renaming the directory: a
    // stale application window can then neither mistake the thread for a live one nor keep a new draft.
    let mut owned = Vec::new();
    for (p, t) in all.iter().zip(&threads) {
        let own = fs::canonicalize(&p.dir).map_err(|e| e.to_string())?;
        let (anchor, draft) = (
            state.join("anchors").join(t.id()),
            state.join("drafts").join(t.id()),
        );
        let owner = fs::read_to_string(&anchor)
            .ok()
            .and_then(|a| Some(a.split_once('\n')?.1.to_string()));
        if owner.is_none_or(|o| Path::new(&o) == own) {
            match fs::remove_file(&anchor) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
                    return Err(Fail::failed(format!("{}: {e}", anchor.display())));
                }
                _ => {}
            }
            owned.push(draft);
        }
    }
    // Renaming removes the thread in a single step. If deletion is interrupted, the rest is removed the next
    // time.
    let deleted = state.join("deleted");
    let bad = |e: std::io::Error| Fail::failed(format!("{}: {e}", deleted.display()));
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(&deleted)
        .map_err(bad)?;
    fs::rename(&place.dir, deleted.join(skein::durability::random_hex()?)).map_err(bad)?;
    for draft in owned {
        match fs::remove_file(&draft) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
                return Err(Fail::failed(format!("{}: {e}", draft.display())));
            }
            _ => {}
        }
    }
    for left in fs::read_dir(&deleted).map_err(bad)?.flatten() {
        // Finish a deletion that was interrupted before removing the draft.
        if let Ok((t, _)) = journal::read(&left.path()) {
            let id = t.id();
            if !id.is_empty() && !state.join("anchors").join(id).exists() {
                let _ = fs::remove_file(state.join("drafts").join(id));
            }
        }
        fs::remove_dir_all(left.path()).map_err(bad)?;
    }
    Ok(())
}

// ---- skein list ----

/// In order of creation, so that the order is stable.
fn all() -> Result<Vec<Value>, String> {
    let places = places()?;
    // Every record is read and verified. This is done in parallel, because it would be slow for a thousand
    // threads.
    let worker_count = std::thread::available_parallelism().map_or(1, usize::from);
    let row = |p: &Place| look(p, &p.called_among(&places));
    let mut rows: Vec<Value> = std::thread::scope(|s| {
        let parts = places.chunks(places.len().div_ceil(worker_count).max(1));
        let parts: Vec<_> = parts
            .map(|part| s.spawn(move || part.iter().map(row).collect::<Vec<_>>()))
            .collect();
        parts
            .into_iter()
            .flat_map(|h| h.join().unwrap_or_else(|e| std::panic::resume_unwind(e)))
            .collect()
    });
    // List subagents after their lead.
    let began: HashMap<String, Option<u64>> = rows
        .iter()
        .map(|r| (r["name"].to_string(), r["began_unix_ms"].as_u64()))
        .collect();
    rows.sort_by_cached_key(|r| {
        let name = r["name"].as_str().unwrap_or("");
        let top = name.split('/').next().unwrap_or("").to_string();
        let first = began.get(&json!(top).to_string()).copied().flatten();
        (
            first,
            top,
            name.contains('/'),
            r["began_unix_ms"].as_u64(),
            name.to_string(),
        )
    });
    Ok(rows)
}

/// The date of the day this many days before the given time. Days have different lengths when the clocks
/// change, so this can't be calculated in milliseconds.
pub fn days_before(unix_ms: u64, days: u64) -> String {
    let noon = unsafe {
        let mut t: libc::tm = std::mem::zeroed();
        libc::localtime_r(&((unix_ms / 1000) as _), &mut t);
        t.tm_mday -= days as i32;
        (t.tm_hour, t.tm_min, t.tm_isdst) = (12, 0, -1);
        libc::mktime(&mut t)
    };
    when((noon as u64).saturating_mul(1000))[..10].to_string()
}

/// Format a time in the local time zone, to the minute.
pub fn when(unix_ms: u64) -> String {
    let t = unsafe {
        let mut t: libc::tm = std::mem::zeroed();
        libc::localtime_r(&((unix_ms / 1000) as _), &mut t);
        t
    };
    format!(
        "{}-{:02}-{:02} {:02}:{:02}",
        t.tm_year + 1900,
        t.tm_mon + 1,
        t.tm_mday,
        t.tm_hour,
        t.tm_min
    )
}

pub fn list(g: &Given) -> Result<i32, Fail> {
    let mut rows = all()?;
    // With a name, list that thread and all its subagents. Without one, subagents are listed only while they are
    // working.
    let one = g
        .operands
        .first()
        .map(|name| find(name)?.called().map_err(Fail::from))
        .transpose()?;
    let lead = |r: &Value| {
        r["name"]
            .as_str()
            .and_then(|n| n.split_once('/'))
            .map(|n| n.0.to_string())
    };
    let everything = g.has("-a") && g.has("-j");
    rows.retain(|r| match (&one, lead(r)) {
        (Some(one), l) => r["name"] == **one || l.as_ref() == Some(one),
        (None, Some(_)) => everything || r["state"] == "working",
        (None, None) => g.has("-a") || r["away"] != true,
    });
    if g.has("-j") {
        return say(&format!(
            "{}\n",
            json!({"skein_list": events::VERSION, "threads": rows})
        ))
        .map(|()| 0)
        .map_err(Into::into);
    }
    let text = |r: &Value, k: &str| one_line(r[k].as_str().unwrap_or(""));
    let wide = rows
        .iter()
        .map(|r| text(r, "name").len())
        .max()
        .unwrap_or(0);
    let lines = rows.iter().map(|r| {
        let line = format!(
            "{:wide$}  {:8}  {}  {}",
            text(r, "name"),
            text(r, "state"),
            when(r["changed_unix_ms"].as_u64().unwrap_or(0)),
            text(r, "asked")
        );
        line.trim_end().to_string() + "\n"
    });
    say(&lines.collect::<String>())?;
    Ok(0)
}

// ---- skein search ----

pub fn search(g: &Given) -> Result<i32, Fail> {
    let wanted = g.operands[0].to_lowercase();
    if wanted.trim().is_empty() {
        return Err("the string is empty".into());
    }
    let (places, mut found) = (places()?, false);
    for p in &places {
        let name = p.called_among(&places);
        let t = match journal::read(&p.dir) {
            Ok((t, tail)) => {
                // While a thread is working, its last record can be incomplete.
                if let Some(detail) = part(&tail).filter(|_| journal::in_use(&p.dir) != Ok(true)) {
                    eprintln!(
                        "{}",
                        Fail::from(format!("only part of {name} was searched: {detail}"))
                    );
                }
                t
            }
            Err(e) => {
                eprintln!("{}", Fail::from(format!("can't search {name}: {e}")));
                continue;
            }
        };
        let (mut teller, mut hits) = (EventBuilder::default(), String::new());
        for event in t.records.iter().flat_map(|r| teller.events_of(r)) {
            let texts = match &event {
                Event::Said { text, piped, .. } => [*text, piped.unwrap_or("")],
                Event::Reply { text, .. } => [*text, ""],
                Event::Tool { argument, .. } => [argument.as_deref().unwrap_or(""), ""],
                Event::ToolEnd { output, .. } => [output.as_str(), ""],
                Event::Failed { why, .. } => [&**why, ""],
                _ => continue,
            };
            for line in texts
                .iter()
                .flat_map(|t| t.lines())
                .filter(|l| l.to_lowercase().contains(&wanted))
            {
                hits += &format!("{name}: {}\n", clean(line.trim()));
            }
        }
        found |= !hits.is_empty();
        say(&hits)?;
    }
    Ok(i32::from(!found))
}

// ---- skein show ----

/// Prints one line for each event.
struct Printer<'a> {
    place: &'a Place,
    name: String,
    out: BufWriter<StdoutLock<'static>>,
    ending: Option<Ending>,
}

/// Marks a closed standard output, which ends the program without an error message.
const OUTPUT_CLOSED: &str = "gone";

impl Printer<'_> {
    fn line(&mut self, line: Line<impl serde::Serialize>) -> Result<(), String> {
        serde_json::to_writer(&mut self.out, &line)
            .map_err(std::io::Error::from)
            .and_then(|()| self.out.write_all(b"\n"))
            .map_err(lost)
    }
}

fn lost(e: std::io::Error) -> String {
    if e.kind() == std::io::ErrorKind::BrokenPipe {
        OUTPUT_CLOSED.to_string()
    } else {
        format!("standard output: {e}")
    }
}

impl Listener for Printer<'_> {
    fn receive(&mut self, t: &Thread, news: News) -> Result<(), String> {
        let line = |seq, at| (events::VERSION, t.id(), seq, at);
        let ((v, thread, seq, at), event) = match news {
            News::Event { seq, at, event } => {
                Ending::update(&mut self.ending, &event);
                return self.line(Line {
                    v: events::VERSION,
                    thread: t.id(),
                    seq,
                    at,
                    event,
                });
            }
            News::Partial { id, text } => (
                line(None, None),
                json!({"event": "partial", "id": id, "text": text}),
            ),
            News::State { working, tail } => {
                let mut state = row(self.place, &self.name, t, &tail, &working);
                state["event"] = json!("state");
                (line(None, None), state)
            }
        };
        self.line(Line {
            v,
            thread,
            seq,
            at,
            event,
        })?;
        self.out.flush().map_err(lost)
    }

    /// Flush the output before waiting, so that the reader has everything.
    fn before_wait(&mut self) -> bool {
        self.out.flush().is_ok()
    }
}

/// Print the events of a thread and its state. With `on`, continue while the thread is working, then print
/// the final state.
fn print_events(place: &Place, on: bool) -> Result<i32, Fail> {
    let name = if place.path.is_some() {
        place.name.clone()
    } else {
        place.called()?
    };
    let mut p = Printer {
        place,
        name,
        out: BufWriter::new(std::io::stdout().lock()),
        ending: None,
    };
    match follow::follow(&place.dir, 0, on, &mut p) {
        Err(e) if e == OUTPUT_CLOSED => {
            // Exit without flushing, because there is no reader.
            std::process::exit(0)
        }
        other => other?,
    }
    // The reason has already been reported as an event. The exit status is for callers that wait for the end.
    Ok(p.ending.filter(|_| on).map_or(0, |e| e.code()))
}

/// Print the answer to the last question. Prints nothing if there is none.
fn answer(place: &Place, wait: bool) -> Result<i32, Fail> {
    #[derive(Default)]
    struct AnswerListener {
        words: String,
        ending: Option<Ending>,
        working: bool,
        damage: Option<String>,
    }
    impl Listener for AnswerListener {
        fn receive(&mut self, _: &Thread, news: News) -> Result<(), String> {
            match news {
                News::Event { event, .. } => {
                    Ending::update(&mut self.ending, &event);
                    if let Event::Reply { text, .. } = event {
                        self.words = text.to_string();
                    }
                }
                News::State { working, tail } => {
                    self.working = working?;
                    self.damage = part(&tail?).filter(|_| !self.working);
                }
                News::Partial { .. } => {}
            }
            Ok(())
        }
    }
    let mut listener = AnswerListener::default();
    follow::follow(&place.dir, 0, wait, &mut listener)
        .map_err(|e| with_hint(place, Fail::failed(e), false))?;
    if listener.working {
        return Err(Fail::failed("there is no answer yet")
            .hint(format!("skein show -fl {}", place.typed())));
    }
    if let Some(detail) = listener.damage {
        // There is content after the readable part, so the last readable answer may not be the most recent.
        return Err(Fail::failed(format!("the thread is damaged: {detail}"))
            .hint(format!("skein show {}", place.typed())));
    }
    report_result(
        place,
        &listener
            .ending
            .ok_or(Fail::failed("this thread contains no question"))?,
    )?;
    say(&format!("{}\n", clean(listener.words.trim_end())))?;
    Ok(0)
}

/// A subagent can be requested as soon as it is announced, before its thread exists.
fn await_subagent(name: &str) {
    let Some((lead, subagent)) = name
        .rsplit_once('/')
        .filter(|n| check_name("name", n.1).is_ok())
    else {
        return;
    };
    let Ok(lead) = find(lead) else { return };
    for _ in 0..200 {
        if !subagents::is_starting(&lead.dir, subagent) {
            return;
        }
        std::thread::sleep(Duration::from_millis(25));
    }
}

pub fn show(g: &Given) -> Result<i32, Fail> {
    if g.has("-f") {
        await_subagent(&g.operands[0]);
    }
    let place = find(&g.operands[0])?;
    let (on, data) = (g.has("-f"), g.has("-j"));
    if let Some(page) = g.operands.get(1) {
        if on || data || g.has("-l") {
            return Err("options can't be combined with a page".into());
        }
        let t = journal::read(&place.dir)?.0;
        // Accept a citation with a line number, as written in an answer.
        let (file, line) = page.split_once(':').unwrap_or((page, "1"));
        let line = line
            .split('-')
            .next()
            .and_then(|n| n.parse::<usize>().ok())
            .filter(|&n| n > 0);
        let line =
            line.ok_or_else(|| Fail::from(format!("invalid line number in {}", one_line(page))))?;
        let (what, text) = skein::web::shown(file, &t.records).ok_or_else(|| {
            Fail::failed(format!(
                "page_not_found: {} has no page named {}",
                place.typed(),
                one_line(file)
            ))
        })?;
        let all = text.lines().count();
        if line > all.max(1) {
            return Err(Fail::failed(format!(
                "{file} has no line {line}; the last line is {all}"
            )));
        }
        what.iter()
            .for_each(|w| note(&format!("  {}", one_line(w))));
        let rest = text
            .split_inclusive('\n')
            .skip(line - 1)
            .collect::<String>();
        say(&format!("{rest}\n"))?;
        return Ok(0);
    }
    if data && g.has("-l") {
        return Err("-j and -l can't be combined".into());
    }
    if v1::exists(&place.dir) {
        if !data {
            return Err(Fail::from("this thread uses an old format")
                .hint(format!("skein show -j {}", place.typed())));
        }
        return say(&format!("{}\n", journal::export(&place.dir)?))
            .map(|()| 0)
            .map_err(Into::into);
    }
    if data {
        return print_events(&place, on);
    }
    if g.has("-l") {
        return answer(&place, on);
    }
    let name = place.path.clone().map_or_else(|| place.called(), Ok)?;
    app(&[if on { "follow" } else { "show" }, &name])
}

// ---- skein diff, skein undo ----

/// `skein diff`: print the changes that `undo` would revert, as a patch.
pub fn diff(g: &Given) -> Result<i32, Fail> {
    let place = find(&g.operands[0])?;
    // If Skein was killed, determine now what the command changed. If the thread is working, use only what is
    // recorded.
    if let Ok((_held, mut j)) = lock_thread(&place) {
        changes::recover(&mut j).map_err(Fail::failed)?;
    }
    let t = journal::read(&place.dir)?.0;
    let none = || Fail::failed("this thread hasn't changed any files");
    let terms = t.terms().ok_or_else(none)?;
    let work = changes::last_changes(&t.records, Path::new(&terms.folder)).ok_or_else(none)?;
    let patch: String = work
        .files
        .iter()
        .map(|c| c.unified(&place.dir, &terms.folder))
        .collect();
    let (can_undo, state) = work.undo_status(Path::new(&terms.folder));
    let state = one_line(&state).to_string();
    if g.has("-j") {
        let asked = Some(one_line(&work.asked)).filter(|a| !a.is_empty());
        let all = json!({"skein_diff": 1, "asked": asked, "state": state,
            "change": work.id(), "can_undo": can_undo,
            "notes": unrestored_changes(&work, Path::new(&terms.folder)), "patch": patch});
        return say(&format!("{all}\n")).map(|()| 0).map_err(Into::into);
    }
    if !work.asked.is_empty() {
        note(&format!("  for “{}”", one_line(&work.asked)));
    }
    note(&format!("  {state}"));
    unrestored_changes(&work, Path::new(&terms.folder))
        .iter()
        .for_each(|what| note(&format!("  {what}")));
    // When the output is not a terminal, print it unchanged, so that patch(1) accepts it.
    say(&if std::io::stdout().is_terminal() {
        clean(&patch)
    } else {
        patch
    })?;
    Ok(0)
}

fn unrestored_changes(work: &changes::Work, folder: &Path) -> Vec<String> {
    let mut out = Vec::new();
    if !work.ignored.is_empty() {
        out.push(format!(
            "not tracked, so undo leaves it in place: {}",
            one_line(&below(&work.ignored, folder))
        ));
    }
    if !work.lost.is_empty() {
        out.push(format!(
            "deleted but not tracked, so undo can't restore it: {}",
            one_line(&below(&work.lost, folder))
        ));
    }
    if let Some(later) = &work.later {
        out.push(format!(
            "the changes of a later turn are unknown: {}",
            one_line(later)
        ));
    }
    out
}

pub fn undo(g: &Given) -> Result<i32, Fail> {
    let place = find(&g.operands[0])?;
    let (_held, mut j) = lock_thread(&place)?;
    let (work, done) = changes::undo(&mut j, g.value("--change")).map_err(|e| {
        match place.typed().rsplit_once('/') {
            Some((lead, _)) if e == changes::FOR_LEAD => {
                Fail::from(e).hint(format!("skein undo {lead}"))
            }
            _ => Fail::failed(e),
        }
    })?;
    for what in &done {
        say(&format!("{}\n", one_line(what)))?;
    }
    let folder = j
        .thread()
        .terms()
        .map_or(PathBuf::new(), |t| PathBuf::from(&t.folder));
    unrestored_changes(&work, &folder)
        .iter()
        .for_each(|what| note(&format!("  {what}")));
    Ok(0)
}

// ---- skein shorten ----

/// `skein shorten`: omit the output of previous commands from future requests. It remains in the thread.
pub fn shorten(g: &Given) -> Result<i32, Fail> {
    let place = find(&g.operands[0])?;
    let (_held, mut j) = lock_thread(&place)?;
    let was = Context::of(j.thread());
    // A model that doesn't accept images can't continue a thread that contains one, regardless of its size.
    if !was.can_be_shortened() && !j.thread().shows_pictures() {
        return Err(Fail::failed(
            "there is too little command output for this to free up context; start a new thread",
        ));
    }
    j.append(Record::Shortened { kept: None })
        .map_err(Fail::failed)?;
    let route = j.thread().terms().map(|t| t.route.name.clone());
    let limit = route.and_then(|r| context_limit(&home().ok()?.join(".config/skein"), &r));
    say(&format!("{}\n", Context::of(j.thread()).words(limit)))?;
    let cached = |r: &Record| match r {
        Record::Receipt {
            outcome: Outcome::Model(m),
            ..
        } => m.cached_tokens.is_some_and(|n| n > 0),
        _ => false,
    };
    if j.thread().records.iter().any(cached) {
        note("The provider's cache is valid only up to the first omitted output. The next request sends the rest uncached.");
    }
    Ok(0)
}

// ---- skein stop ----

/// `skein stop`: stop the work and wait until it has ended. Subagents that a lead is waiting for stop with it.
/// Subagents that the user started separately may still be working afterwards and are stopped as well.
pub fn stop(g: &Given) -> Result<i32, Fail> {
    let place = find(&g.operands[0])?;
    let mut any = false;
    for dir in std::iter::once(place.dir.clone()).chain(subagents::subagent_dirs(&place.dir)) {
        let Some(end) = follow::ask_to_stop(&dir).map_err(Fail::failed)? else {
            continue;
        };
        any = true;
        if !end.wait(Duration::from_secs(10)).map_err(Fail::failed)? {
            return Err(Fail::failed(
                "the thread was asked to stop but is still working",
            ));
        }
    }
    if !any {
        return Err(Fail::failed("the thread is not working"));
    }
    let left = notes::waiting(
        &place.dir,
        journal::read(&place.dir).ok().map(|r| r.0).as_ref(),
    )
    .len();
    if left > 0 {
        let name = place.typed();
        note(&format!(
            "  {left} of your messages were not read. They will be sent when you continue; to withdraw them: skein unsend {name}"
        ));
    }
    Ok(0)
}
