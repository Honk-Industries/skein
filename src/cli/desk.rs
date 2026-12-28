//! `skein list`, `show`, `search`, `stop` and related commands, which operate on stored threads. Viewing a
//! thread never modifies it.
//!
//! With `-j`, they print the data on which user interfaces are based: the state of threads and the events of
//! a thread (`skein::events`). Formatted output is produced by the application, `skein-app`, a separate
//! program. This keeps the interface code out of the process that has access to the API keys.

use super::args::Arguments;
use super::ask::{lock_thread, new_price, new_provider, report_result, resume, with_hint, Resume};
use super::error::Fail;
use super::output::{below, sanitize_text, single_line, write_stderr, write_stdout, CommandEnding};
use super::paths::{home, state_folder};
use super::threads::{find_thread, format_time, tail_problem, thread_locations, ThreadLocation};
use serde_json::{json, Value};
use skein::changes;
use skein::events::{self, Event, EventBuilder, Line};
use skein::follow::{self, FollowUpdate, Listener};
use skein::frame::Tail;
use skein::journal::{self, Outcome, Record, Thread};
use skein::notes;
use skein::picture::Picture;
use skein::provider::ReplyStatus;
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
    let current = std::env::current_exe()
        .and_then(fs::canonicalize)
        .map_err(|error| format!("failed to determine the path of this program: {error}"))?;
    let app = current.with_file_name(APP);
    let error = std::process::Command::new(&app).args(args).exec();
    Err(format!("{}: {error}", app.display()).into())
}

fn changed(dir: &Path) -> u64 {
    let modified = fs::metadata(dir.join(journal::FILE))
        .and_then(|metadata| metadata.modified())
        .ok();
    modified
        .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
        .map_or(0, |duration| duration.as_millis() as u64)
}

/// Read a thread and determine whether it is working. If it changed in the meantime, it is read again, so
/// that work that has just ended isn't reported as interrupted.
fn look(location: &ThreadLocation, name: &str) -> Value {
    let mut tries = 0;
    loop {
        let before = (follow::at_work(&location.dir), changed(&location.dir));
        let read = journal::read(&location.dir);
        let after = (follow::at_work(&location.dir), changed(&location.dir));
        tries += 1;
        if before == after || tries == 5 {
            // A thread that keeps changing is considered to be working.
            let working = after.0.map(|busy| busy || before.1 != after.1);
            let (thread, tail) = match read {
                Ok((thread, tail)) => (thread, Ok(tail)),
                Err(e) => (Thread::default(), Err(e)),
            };
            return row(location, name, &thread, &tail, &working);
        }
    }
}

/// The state of a thread, as provided to user interfaces. All values come from the journal.
fn row(
    location: &ThreadLocation,
    name: &str,
    thread: &Thread,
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
            let ending = events::ending(thread);
            (ending.state, ending.why)
        }
    };
    let began = thread.records.iter().find_map(|record| match record {
        Record::Open { unix_ms, .. } => Some(*unix_ms),
        _ => None,
    });
    // Don't suggest a command that sends a request while a response may still be pending.
    let idle = *working == Ok(false);
    let brief = |all: &[Picture]| all.iter().map(Picture::brief).collect::<Value>();
    let asked = thread.records.iter().find_map(|record| match record {
        Record::Say { text, pictures, .. } => Some((text, pictures)),
        _ => None,
    });
    let waiting = notes::waiting(&location.dir, idle.then_some(thread))
        .into_iter()
        .map(|mut note| {
            let with = brief(&std::mem::take(&mut note.pictures));
            let mut value = json!(note);
            value["pictures"] = with;
            value
        });
    // The model's last answer, not including text that accompanied a tool call.
    let answer = thread.records.iter().rev().find_map(|record| match record {
        Record::Receipt {
            outcome: Outcome::Model(reply),
            ..
        } if reply.status == ReplyStatus::Completed && reply.tool_calls.is_empty() => {
            Some(&reply.text)
        }
        _ => None,
    });
    let needs = match thread.terms() {
        _ if !idle => None,
        None => Some("folder"),
        Some(terms)
            if terms.route.spends_money()
                && Spend::of_all(thread, &location.dir)
                    .is_ok_and(|spent| spent.estimate() == Ok(None)) =>
        {
            Some("cost")
        }
        Some(_) => None,
    };
    let context = skein::context_usage::of_thread(thread);
    let recorded_route = thread.terms().map(|terms| &terms.route);
    let configured_route = thread.terms().and_then(|terms| {
        route_in(
            &home().ok()?.join(".config/skein"),
            &terms.route.name,
            &location.role,
            Path::new(&terms.folder),
        )
    });
    let resume = if idle {
        resume(location, thread, tail)
    } else {
        None
    };
    let mut record = json!({
        // Unaffected by renaming.
        "id": thread.id(),
        "name": name,
        "role": location.role,
        "subagent": location.subagent,
        // The name of the route, if recorded.
        "route": recorded_route.map(|route| &route.name),
        "away": is_archived(&location.dir, thread),
        "folder": thread.terms().map(|terms| &terms.folder),
        "state": state,
        "detail": detail,
        "asked": asked.map(|a| a.0),
        "asked_with": brief(asked.map_or(&[], |a| a.1)),
        "answer": answer,
        "began_unix_ms": began,
        "changed_unix_ms": changed(&location.dir),
        // The number of records that this state is based on. Not every record produces an event.
        "records": thread.records.len(),
        // Continuing without a new message would repeat a request that may already have been billed.
        "resend": thread.last_call_unanswered(),
        // The provider that will receive the next message, if it hasn't received this thread before.
        "new_provider": thread.terms().and_then(|terms| new_provider(thread, &terms.route)),
        "new_price": configured_route.as_ref().and_then(|route| new_price(thread, route)),
        // Changes to the route file that the user has to accept.
        "new_route": recorded_route.zip(configured_route.as_ref()).and_then(|(recorded, current)| Some(json!({"name": recorded.name, "changes": recorded.changed(current)?}))),
        "effort_used": events::effort_used(thread),
        "context_measured": context.measured,
        "context_estimated": context.estimated,
        "context_limit": configured_route.as_ref().and_then(|route| route.context_tokens),
        // The option required to continue: `-C` or `--accept-unknown-cost`.
        "needs": needs,
        // Messages that have not been read yet.
        "waiting": waiting.collect::<Vec<_>>(),
        "resume_command": resume.map(|action| action.command(location)),
        // The action that `resume_command` performs: `retry` or `shorten`.
        "resume_action": resume.map(Resume::name),
    });
    if let Some(open) = thread.open_ask() {
        record["ask"] = json!({
            "id": open.id,
            "kind": open.kind,
            "title": open.title,
            "facts": open.facts,
            "choices": open.choices,
            "waits": open.waits,
        });
    }
    record
}

// ---- skein put-away ----

const ARCHIVED_FILE: &str = "away";

/// The file contains the number of records at the time. The thread reappears when a record is added.
fn is_archived(dir: &Path, thread: &Thread) -> bool {
    fs::read_to_string(dir.join(ARCHIVED_FILE))
        .is_ok_and(|count| count == thread.records.len().to_string())
}

pub fn put_away(g: &Arguments) -> Result<i32, Fail> {
    let location = find_thread(&g.operands[0])?;
    if location.path.is_some() {
        return Err("this thread is outside Skein's thread directory, so it isn't listed".into());
    }
    let (thread, _) = journal::read(&location.dir)?;
    if journal::in_use(&location.dir)? {
        return Err(Fail::from("this thread is working")
            .hint(format!("skein show -f {}", location.command_argument())));
    }
    let file = location.dir.join(ARCHIVED_FILE);
    fs::write(&file, thread.records.len().to_string())
        .map_err(|error| Fail::failed(format!("{}: {error}", file.display())))?;
    Ok(0)
}

// ---- skein rm ----

/// Permanently delete a thread, including its output and unsent draft. Its cost was still incurred, so it
/// continues to be counted. A request without a recorded result is counted as unknown.
pub fn rm(g: &Arguments) -> Result<i32, Fail> {
    let location = find_thread(&g.operands[0])?;
    let by_hand = |why: &str| {
        Fail::failed(format!(
            "{why}; to delete it manually, remove this directory: {}",
            location.dir.display()
        ))
    };
    if location.path.is_some()
        || location
            .dir
            .symlink_metadata()
            .is_ok_and(|m| m.is_symlink())
    {
        return Err(by_hand("this thread is outside Skein's thread directory"));
    }
    if let Some((lead, _)) = location
        .command_argument()
        .rsplit_once('/')
        .filter(|_| subagents::lead(&location.dir).is_some())
    {
        // The cost of a subagent counts towards the threshold of its lead.
        let hint = format!("skein rm {lead}");
        return Err(Fail::from("a subagent can only be deleted together with its lead").hint(hint));
    }
    if ![
        &location.name,
        &format!("{}:{}", location.role, location.name),
    ]
    .contains(&&g.operands[0])
    {
        // A prefix is sufficient to view a thread, but not to delete it.
        return Err(format!(
            "nothing was deleted; enter the full name: {}",
            location.command_argument()
        )
        .into());
    }
    delete(&location).map(|()| 0)
}

fn delete(location: &ThreadLocation) -> Result<(), Fail> {
    let mut all = vec![location.clone()];
    for directory in subagents::subagent_dirs(&location.dir) {
        if !directory.join(journal::FILE).is_file() {
            continue;
        }
        all.push(ThreadLocation {
            role: journal::read_role(&directory).unwrap_or_else(|| location.role.clone()),
            lead_role: Some(location.role.clone()),
            name: subagents::qualified_name(&directory),
            lead_dir: subagents::lead(&directory).map(Path::to_path_buf),
            dir: directory,
            path: None,
            subagent: true,
        });
    }
    // Before deleting anything, make sure that everything can be deleted and that the cost has been recorded.
    let (mut held, mut threads) = (Vec::new(), Vec::new());
    for location in &all {
        let by_hand = |why: &str| {
            Fail::failed(format!(
                "{why}; to delete it manually, remove this directory: {}",
                location.dir.display()
            ))
        };
        let hold = follow::attend_briefly(&location.dir);
        held.push(hold.map_err(|error| {
            Fail::from(error).hint(format!("skein stop {}", location.command_argument()))
        })?);
        let (thread, tail) = journal::read(&location.dir)
            .map_err(|error| by_hand(&format!("its cost can't be read: {error}")))?;
        if let Tail::Corrupt { detail, .. } = tail {
            return Err(by_hand(&format!(
                "its cost can't be read completely: {detail}"
            )));
        }
        threads.push(thread);
    }
    for (thread, location) in threads.iter().zip(&all) {
        skein::accounting::keep(thread, location.subagent).map_err(Fail::failed)?;
    }
    let state = state_folder()?;
    // A copy of a thread has the same ID. These files belong to the thread named in the anchor. Remove the
    // anchors first, while the thread directory still exists, and the drafts after renaming the directory: a
    // stale application window can then neither mistake the thread for a live one nor keep a new draft.
    let mut owned = Vec::new();
    for (location, thread) in all.iter().zip(&threads) {
        let own = fs::canonicalize(&location.dir).map_err(|error| error.to_string())?;
        let (anchor, draft) = (
            state.join("anchors").join(thread.id()),
            state.join("drafts").join(thread.id()),
        );
        let owner = fs::read_to_string(&anchor)
            .ok()
            .and_then(|text| Some(text.split_once('\n')?.1.to_string()));
        if owner.is_none_or(|owner| Path::new(&owner) == own) {
            match fs::remove_file(&anchor) {
                Err(error) if error.kind() != std::io::ErrorKind::NotFound => {
                    return Err(Fail::failed(format!("{}: {error}", anchor.display())));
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
    fs::rename(
        &location.dir,
        deleted.join(skein::durability::random_hex()?),
    )
    .map_err(bad)?;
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
    let thread_locations = thread_locations()?;
    // Every record is read and verified. This is done in parallel, because it would be slow for a thousand
    // threads.
    let worker_count = std::thread::available_parallelism().map_or(1, usize::from);
    let row = |p: &ThreadLocation| look(p, &p.display_name_among(&thread_locations));
    let mut rows: Vec<Value> = std::thread::scope(|s| {
        let parts = thread_locations.chunks(thread_locations.len().div_ceil(worker_count).max(1));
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
        .filter_map(|row| {
            Some((
                row["name"].as_str()?.to_string(),
                row["began_unix_ms"].as_u64(),
            ))
        })
        .collect();
    rows.sort_by_cached_key(|row| {
        let name = row["name"].as_str().unwrap_or("");
        let top = name.split('/').next().unwrap_or("").to_string();
        let first = began.get(&top).copied().flatten();
        (
            first,
            top,
            name.contains('/'),
            row["began_unix_ms"].as_u64(),
            name.to_string(),
        )
    });
    Ok(rows)
}

pub fn list(g: &Arguments) -> Result<i32, Fail> {
    let mut rows = all()?;
    // With a name, list that thread and all its subagents. Without one, subagents are listed only while they are
    // working.
    let one = g
        .operands
        .first()
        .map(|name| find_thread(name)?.display_name().map_err(Fail::from))
        .transpose()?;
    let lead = |r: &Value| {
        r["name"]
            .as_str()
            .and_then(|n| n.split_once('/'))
            .map(|n| n.0.to_string())
    };
    let everything = g.has_flag("-a") && g.has_flag("-j");
    rows.retain(|r| match (&one, lead(r)) {
        (Some(one), l) => r["name"] == **one || l.as_ref() == Some(one),
        (None, Some(_)) => everything || r["state"] == "working",
        (None, None) => g.has_flag("-a") || r["away"] != true,
    });
    if g.has_flag("-j") {
        return write_stdout(&format!(
            "{}\n",
            json!({"skein_list": events::VERSION, "threads": rows})
        ))
        .map(|()| 0)
        .map_err(Into::into);
    }
    let text = |r: &Value, k: &str| single_line(r[k].as_str().unwrap_or(""));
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
            format_time(r["changed_unix_ms"].as_u64().unwrap_or(0)),
            text(r, "asked")
        );
        line.trim_end().to_string() + "\n"
    });
    write_stdout(&lines.collect::<String>())?;
    Ok(0)
}

// ---- skein search ----

pub fn search(g: &Arguments) -> Result<i32, Fail> {
    let wanted = g.operands[0].to_lowercase();
    if wanted.trim().is_empty() {
        return Err("the string is empty".into());
    }
    let (thread_locations, mut found) = (thread_locations()?, false);
    for location in &thread_locations {
        let name = location.display_name_among(&thread_locations);
        let thread = match journal::read(&location.dir) {
            Ok((thread, tail)) => {
                // While a thread is working, its last record can be incomplete.
                if let Some(detail) =
                    tail_problem(&tail).filter(|_| journal::in_use(&location.dir) != Ok(true))
                {
                    eprintln!(
                        "{}",
                        Fail::from(format!("only part of {name} was searched: {detail}"))
                    );
                }
                thread
            }
            Err(error) => {
                eprintln!("{}", Fail::from(format!("can't search {name}: {error}")));
                continue;
            }
        };
        let (mut teller, mut hits) = (EventBuilder::default(), String::new());
        for event in thread
            .records
            .iter()
            .flat_map(|record| teller.events_of(record))
        {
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
                .flat_map(|text| text.lines())
                .filter(|line| line.to_lowercase().contains(&wanted))
            {
                hits += &format!("{name}: {}\n", sanitize_text(line.trim()));
            }
        }
        found |= !hits.is_empty();
        write_stdout(&hits)?;
    }
    Ok(i32::from(!found))
}

// ---- skein show ----

/// Prints one line for each event.
struct Printer<'a> {
    location: &'a ThreadLocation,
    name: String,
    out: BufWriter<StdoutLock<'static>>,
    ending: Option<CommandEnding>,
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

fn lost(error: std::io::Error) -> String {
    if error.kind() == std::io::ErrorKind::BrokenPipe {
        OUTPUT_CLOSED.to_string()
    } else {
        format!("standard output: {error}")
    }
}

impl Listener for Printer<'_> {
    fn receive(&mut self, t: &Thread, news: FollowUpdate) -> Result<(), String> {
        let line = |seq, at| (events::VERSION, t.id(), seq, at);
        let ((v, thread, seq, at), event) = match news {
            FollowUpdate::Event { seq, at, event } => {
                CommandEnding::update(&mut self.ending, &event);
                return self.line(Line {
                    v: events::VERSION,
                    thread: t.id(),
                    seq,
                    at,
                    event,
                });
            }
            FollowUpdate::Partial { id, text } => (
                line(None, None),
                json!({"event": "partial", "id": id, "text": text}),
            ),
            FollowUpdate::State { working, tail } => {
                let mut state = row(self.location, &self.name, t, &tail, &working);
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
fn print_events(location: &ThreadLocation, on: bool) -> Result<i32, Fail> {
    let name = if location.path.is_some() {
        location.name.clone()
    } else {
        location.display_name()?
    };
    let mut printer = Printer {
        location,
        name,
        out: BufWriter::new(std::io::stdout().lock()),
        ending: None,
    };
    match follow::follow(&location.dir, 0, on, &mut printer) {
        Err(error) if error == OUTPUT_CLOSED => {
            // Exit without flushing, because there is no reader.
            std::process::exit(0)
        }
        other => other?,
    }
    // The reason has already been reported as an event. The exit status is for callers that wait for the end.
    Ok(printer
        .ending
        .filter(|_| on)
        .map_or(0, |ending| ending.code()))
}

/// Print the answer to the last question. Prints nothing if there is none.
fn answer(location: &ThreadLocation, wait: bool) -> Result<i32, Fail> {
    #[derive(Default)]
    struct AnswerListener {
        words: String,
        ending: Option<CommandEnding>,
        working: bool,
        damage: Option<String>,
    }
    impl Listener for AnswerListener {
        fn receive(&mut self, _: &Thread, news: FollowUpdate) -> Result<(), String> {
            match news {
                FollowUpdate::Event { event, .. } => {
                    CommandEnding::update(&mut self.ending, &event);
                    if let Event::Reply { text, .. } = event {
                        self.words = text.to_string();
                    }
                }
                FollowUpdate::State { working, tail } => {
                    self.working = working?;
                    self.damage = tail_problem(&tail?).filter(|_| !self.working);
                }
                FollowUpdate::Partial { .. } => {}
            }
            Ok(())
        }
    }
    let mut listener = AnswerListener::default();
    follow::follow(&location.dir, 0, wait, &mut listener)
        .map_err(|e| with_hint(location, Fail::failed(e), false))?;
    if listener.working {
        return Err(Fail::failed("there is no answer yet")
            .hint(format!("skein show -fl {}", location.command_argument())));
    }
    if let Some(detail) = listener.damage {
        // There is content after the readable part, so the last readable answer may not be the most recent.
        return Err(Fail::failed(format!("the thread is damaged: {detail}"))
            .hint(format!("skein show {}", location.command_argument())));
    }
    report_result(
        location,
        &listener
            .ending
            .ok_or(Fail::failed("this thread contains no question"))?,
    )?;
    write_stdout(&format!("{}\n", sanitize_text(listener.words.trim_end())))?;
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
    let Ok(lead) = find_thread(lead) else { return };
    for _ in 0..200 {
        if !subagents::is_starting(&lead.dir, subagent) {
            return;
        }
        std::thread::sleep(Duration::from_millis(25));
    }
}

pub fn show(g: &Arguments) -> Result<i32, Fail> {
    if g.has_flag("-f") {
        await_subagent(&g.operands[0]);
    }
    let location = find_thread(&g.operands[0])?;
    let (on, data) = (g.has_flag("-f"), g.has_flag("-j"));
    if let Some(page) = g.operands.get(1) {
        if on || data || g.has_flag("-l") {
            return Err("options can't be combined with a page".into());
        }
        let thread = journal::read(&location.dir)?.0;
        // Accept a citation with a line number, as written in an answer.
        let (file, line) = page.split_once(':').unwrap_or((page, "1"));
        let line = line
            .split('-')
            .next()
            .and_then(|text| text.parse::<usize>().ok())
            .filter(|&number| number > 0);
        let line = line
            .ok_or_else(|| Fail::from(format!("invalid line number in {}", single_line(page))))?;
        let (what, text) = skein::web::shown(file, &thread.records).ok_or_else(|| {
            Fail::failed(format!(
                "page_not_found: {} has no page named {}",
                location.command_argument(),
                single_line(file)
            ))
        })?;
        let all = text.lines().count();
        if line > all.max(1) {
            return Err(Fail::failed(format!(
                "{file} has no line {line}; the last line is {all}"
            )));
        }
        what.iter()
            .for_each(|w| write_stderr(&format!("  {}", single_line(w))));
        let rest = text
            .split_inclusive('\n')
            .skip(line - 1)
            .collect::<String>();
        write_stdout(&format!("{rest}\n"))?;
        return Ok(0);
    }
    if data && g.has_flag("-l") {
        return Err("-j and -l can't be combined".into());
    }
    if v1::exists(&location.dir) {
        if !data {
            return Err(Fail::from("this thread uses an old format")
                .hint(format!("skein show -j {}", location.command_argument())));
        }
        return write_stdout(&format!("{}\n", journal::export(&location.dir)?))
            .map(|()| 0)
            .map_err(Into::into);
    }
    if data {
        return print_events(&location, on);
    }
    if g.has_flag("-l") {
        return answer(&location, on);
    }
    let name = location
        .path
        .clone()
        .map_or_else(|| location.display_name(), Ok)?;
    app(&[if on { "follow" } else { "show" }, &name])
}

// ---- skein diff, skein undo ----

/// `skein diff`: print the changes that `undo` would revert, as a patch.
pub fn diff(g: &Arguments) -> Result<i32, Fail> {
    let location = find_thread(&g.operands[0])?;
    // If Skein was killed, determine now what the command changed. If the thread is working, use only what is
    // recorded.
    if let Ok((_held, mut journal)) = lock_thread(&location) {
        changes::recover(&mut journal).map_err(Fail::failed)?;
    }
    let thread = journal::read(&location.dir)?.0;
    let none = || Fail::failed("this thread hasn't changed any files");
    let terms = thread.terms().ok_or_else(none)?;
    let work = changes::last_changes(&thread.records, Path::new(&terms.folder)).ok_or_else(none)?;
    let mut patch = String::new();
    for change in &work.files {
        patch.push_str(&change.unified(&location.dir, &terms.folder));
    }
    let (can_undo, state) = work.undo_status(Path::new(&terms.folder));
    let state = single_line(&state).to_string();
    if g.has_flag("-j") {
        let asked = Some(single_line(&work.asked)).filter(|asked| !asked.is_empty());
        let all = json!({"skein_diff": 1, "asked": asked, "state": state,
            "change": work.id(), "can_undo": can_undo,
            "notes": unrestored_changes(&work, Path::new(&terms.folder)), "patch": patch});
        return write_stdout(&format!("{all}\n"))
            .map(|()| 0)
            .map_err(Into::into);
    }
    if !work.asked.is_empty() {
        write_stderr(&format!("  for “{}”", single_line(&work.asked)));
    }
    write_stderr(&format!("  {state}"));
    for what in unrestored_changes(&work, Path::new(&terms.folder)) {
        write_stderr(&format!("  {what}"));
    }
    // When the output is not a terminal, print it unchanged, so that patch(1) accepts it.
    write_stdout(&if std::io::stdout().is_terminal() {
        sanitize_text(&patch)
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
            single_line(&below(&work.ignored, folder))
        ));
    }
    if !work.lost.is_empty() {
        out.push(format!(
            "deleted but not tracked, so undo can't restore it: {}",
            single_line(&below(&work.lost, folder))
        ));
    }
    if let Some(later) = &work.later {
        out.push(format!(
            "the changes of a later turn are unknown: {}",
            single_line(later)
        ));
    }
    out
}

pub fn undo(g: &Arguments) -> Result<i32, Fail> {
    let location = find_thread(&g.operands[0])?;
    let (_held, mut j) = lock_thread(&location)?;
    let (work, done) = changes::undo(&mut j, g.value("--change")).map_err(|e| {
        match location.command_argument().rsplit_once('/') {
            Some((lead, _)) if e == changes::FOR_LEAD => {
                Fail::from(e).hint(format!("skein undo {lead}"))
            }
            _ => Fail::failed(e),
        }
    })?;
    for what in &done {
        write_stdout(&format!("{}\n", single_line(what)))?;
    }
    let folder = j
        .thread()
        .terms()
        .map_or(PathBuf::new(), |t| PathBuf::from(&t.folder));
    unrestored_changes(&work, &folder)
        .iter()
        .for_each(|what| write_stderr(&format!("  {what}")));
    Ok(0)
}

// ---- skein shorten ----

/// `skein shorten`: omit the output of previous commands from future requests. It remains in the thread.
pub fn shorten(g: &Arguments) -> Result<i32, Fail> {
    let location = find_thread(&g.operands[0])?;
    let (_held, mut j) = lock_thread(&location)?;
    let was = skein::context_usage::of_thread(j.thread());
    // A model that doesn't accept images can't continue a thread that contains one, regardless of its size.
    if !skein::context_usage::can_be_shortened(&was) && !j.thread().shows_pictures() {
        return Err(Fail::failed(
            "there is too little command output for this to free up context; start a new thread",
        ));
    }
    j.append(Record::Shortened { kept: None })
        .map_err(Fail::failed)?;
    let route = j.thread().terms().map(|t| t.route.name.clone());
    let limit = route.and_then(|r| context_limit(&home().ok()?.join(".config/skein"), &r));
    write_stdout(&format!(
        "{}\n",
        skein::context_usage::of_thread(j.thread()).words(limit)
    ))?;
    let cached = |r: &Record| match r {
        Record::Receipt {
            outcome: Outcome::Model(m),
            ..
        } => m.cached_tokens.is_some_and(|n| n > 0),
        _ => false,
    };
    if j.thread().records.iter().any(cached) {
        write_stderr("The provider's cache is valid only up to the first omitted output. The next request sends the rest uncached.");
    }
    Ok(0)
}

// ---- skein stop ----

/// `skein stop`: stop the work and wait until it has ended. Subagents that a lead is waiting for stop with it.
/// Subagents that the user started separately may still be working afterwards and are stopped as well.
pub fn stop(g: &Arguments) -> Result<i32, Fail> {
    let location = find_thread(&g.operands[0])?;
    let mut any = false;
    for dir in std::iter::once(location.dir.clone()).chain(subagents::subagent_dirs(&location.dir))
    {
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
        // If the thread is paused waiting for an answer to a persistent question, withdraw it cleanly.
        if let Ok((thread, _)) = journal::read(&location.dir) {
            if let Some(open) = thread.open_ask().cloned() {
                let mut journal =
                    journal::Journal::open_existing(&location.dir, Some(&location.role))?;
                journal.append(Record::Withdraw {
                    id: open.id,
                    why: "stopped by owner".into(),
                })?;
                if let Some(tool_id) = open.tool_intent_id {
                    journal.append(Record::Receipt {
                        id: tool_id,
                        duration_ms: 0,
                        outcome: Outcome::Tool(skein::journal::ToolResult {
                            ran: false,
                            error: Some("stopped_by_owner: question withdrawn".into()),
                            content: json!({"error": "stopped_by_owner: question withdrawn"})
                                .to_string(),
                            used: None,
                        }),
                    })?;
                }
                journal.append(Record::End {
                    why: skein::journal::Why::Stopped,
                    detail: "stopped_by_owner: question withdrawn".into(),
                })?;
                return Ok(0);
            }
        }
        return Err(Fail::failed("the thread is not working"));
    }
    let left = notes::waiting(
        &location.dir,
        journal::read(&location.dir).ok().map(|r| r.0).as_ref(),
    )
    .len();
    if left > 0 {
        let name = location.command_argument();
        write_stderr(&format!(
            "  {left} of your messages were not read. They will be sent when you continue; to withdraw them: skein unsend {name}"
        ));
    }
    Ok(0)
}
