//! The real implementation of `World`, which runs `skein` and reads its output. It never accesses the files
//! of a thread directly.
//!
//! The thread list reflects its state when it was last read. Only the open conversation and its working
//! subagents are followed, each by a separate `skein show -fj` process. The process ends with the work, or when
//! the conversation or this program is closed.

use crate::event::ForkPoint;
use crate::event::{
    now, Act, Choice, CostRow, Costs, Diff, Ev, Event, Fact, Files, Ms, PerformedAct, Remedy,
    RoleFile, RolePage, Setting, SettingChoice, SettingReset, StartProblem, Stats, Sum, Usage,
    World,
};
use crate::picture;
use crate::real::{self, Story};
use crate::term;
use crate::text::one_line;
use serde_json::Value;
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{channel, Receiver, TryRecvError};
use std::time::Duration;

/// The commands that are supported here. The other entries in `VERBS` are not implemented in Skein yet.
const KNOWN: &[&str] = &[
    "new",
    "show",
    "list",
    "search",
    "stop",
    "retry",
    "model",
    "role",
    "effort",
    "cost",
    "stats",
    "diff",
    "undo",
    "sources",
    "omit-output",
    "copy",
    "subagents",
    "rename",
    "fork",
    "archive",
    "rm",
    "with",
    "queue",
    "unsend",
    "goose",
    "help",
    "quit",
];
pub const OTHER_VERSION: &str =
    "The application and `skein` have different versions. Close this window and run skein \
                             again. If that doesn't help, install both programs again.";

struct Assignment {
    /// Unaffected by renaming. Empty if the journal can't be read.
    id: String,
    name: String,
    role: String,
    route: String,
    asked: String,
    answer: String,
    began: Ms,
    fact: Fact,
    /// The complete conversation, once it has been requested.
    all: Option<Story>,
}

/// A `skein show -fj` process.
struct Follower {
    name: String,
    child: Child,
    received: Receiver<Result<Value, String>>,
    /// The events received so far while the history of a subagent is still being read.
    initial_events: Option<Vec<Value>>,
}

impl Drop for Follower {
    /// Stops following the thread. Its work continues.
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// The name of a loaded thread, its state at the time of the request, and its content.
type LoadedThread = (String, Fact, Result<Assignment, String>);

pub struct Skein {
    program: PathBuf,
    asked_at: Ms,
    all: Vec<Assignment>,
    follower: Option<Follower>,
    /// The processes that follow its working subagents.
    subagents: Vec<Follower>,
    loading: Option<Receiver<LoadedThread>>,
    /// Threads that were still working when the user left them, with their last known state.
    away: Vec<(Follower, String)>,
    /// The threads among them that have ended since, with their result, until the user views them.
    ended: Vec<(String, String)>,
    /// Threads that could not be read for a search, with the reason.
    unread: HashMap<String, String>,
    /// The models available for a new thread, and the one selected.
    new_thread_models: Result<Vec<Choice>, Failure>,
    chosen: Option<String>,
    pinned: Option<String>,
    role: Option<String>,
    roles: Vec<Choice>,
    /// The role of a new thread, as last displayed to the user.
    new_role_shown: Option<(String, Choice)>,
    /// The routes of the thread for which the model menu is open.
    routes: (String, Vec<Choice>),
}

/// The value that clears a pinned effort, as in the engine.
pub const UNPINNED: &str = "default";

/// The directory for unsent drafts, one file per thread, and for the settings chosen for new threads.
const DRAFTS: &str = ".local/state/skein/drafts";
const NEW: &str = "new";
const NEW_MODEL: &str = "new.model";
const NEW_EFFORT: &str = "new.effort";
const NEW_ROLE: &str = "new.role";
/// The user's favorite models, one per line.
const FAVORITES: &str = "favorite.models";
/// The default role, as in the engine.
const ROLE: &str = "look";

fn drafts() -> Result<PathBuf, String> {
    Ok(PathBuf::from(std::env::var_os("HOME").ok_or("HOME is not set")?).join(DRAFTS))
}

fn read_draft(file: &str) -> String {
    drafts()
        .ok()
        .and_then(|d| std::fs::read_to_string(d.join(file)).ok())
        .unwrap_or_default()
}

/// Write a file atomically. If the text is empty, delete it.
fn keep(file: &str, text: &str) -> Result<(), String> {
    use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
    let (dir, private) = (drafts()?, 0o600);
    let to = dir.join(file);
    let done = if text.is_empty() {
        std::fs::remove_file(&to).or_else(|e| {
            if e.kind() == std::io::ErrorKind::NotFound {
                Ok(())
            } else {
                Err(e)
            }
        })
    } else {
        let part = dir.join(format!("{file}.{}", std::process::id()));
        std::fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(&dir)
            .and_then(|()| {
                let how = std::fs::OpenOptions::new()
                    .write(true)
                    .create(true)
                    .truncate(true)
                    .mode(private)
                    .open(&part);
                how?.write_all(text.as_bytes())?;
                std::fs::rename(&part, &to)
            })
    };
    done.map_err(|e| format!("Failed to save your draft: {}: {e}", to.display()))
}

/// For a new thread, `role` and `pinned` are the selected role and effort.
fn choices(
    program: &Path,
    who: &str,
    role: Option<&str>,
    pinned: Option<&str>,
) -> Result<Vec<Choice>, Failure> {
    models(program, "-j", who, role, pinned).map(|all| all.0)
}

/// With `-aj`, also includes routes that the role doesn't allow yet, and the role that has to allow them.
fn models(
    program: &Path,
    how: &str,
    who: &str,
    role: Option<&str>,
    pinned: Option<&str>,
) -> Result<(Vec<Choice>, String), Failure> {
    let who = Some(who).filter(|w| !w.is_empty()).into_iter();
    let args: Vec<&str> = ["model", how]
        .into_iter()
        .chain(role.iter().flat_map(|r| ["-r", r]))
        .chain(pinned.iter().flat_map(|e| ["-e", e]))
        .chain(who)
        .collect();
    let all = ask(program, &args)?;
    let v = all.first().unwrap_or(&Value::Null);
    let list = v["routes"]
        .as_array()
        .filter(|_| v["skein_model"] == 1)
        .ok_or(OTHER_VERSION)?;
    let some = |v: &Value| v.as_str().map(str::to_string);
    let level = |l: &Value| {
        Some((
            some(&l["level"])?,
            some(&l["note"])?,
            l["counts"].as_bool()?,
        ))
    };
    let one = |r: &Value| {
        Some(Choice {
            name: some(&r["name"])?,
            about: some(&r["about"]).or(some(&r["trouble"]))?,
            brief: some(&r["brief"]).unwrap_or_default(),
            current: r["current"].as_bool()?,
            goes_by: r["goes_by"].as_bool()?,
            levels: r["levels"]
                .as_array()?
                .iter()
                .map(level)
                .collect::<Option<_>>()?,
            new_provider: some(&r["new_provider"]),
            changed: some(&r["changed"]),
            trouble: some(&r["trouble"]),
            remedy: remedy(r["trouble_kind"].as_str()),
            model: some(&r["model"]).unwrap_or_default(),
            payer: some(&r["payer"]).unwrap_or_default(),
            metered: r["metered"].as_bool()?,
            add: some(&r["add"]),
            only_effort: r["only_effort"] == true,
            source: some(&r["source"]).unwrap_or_default(),
            description: some(&r["description"]).unwrap_or_default(),
            ..Choice::default()
        })
    };
    let all = list
        .iter()
        .map(|r| one(r).ok_or(OTHER_VERSION.to_string()))
        .collect::<Result<_, _>>()?;
    Ok((all, some(&v["in"]).ok_or(OTHER_VERSION)?))
}

/// `None` if the document has a different structure.
fn read_stats(v: &Value) -> Option<Stats> {
    let text = |v: &Value| v.as_str().map(str::to_string);
    let usage = |v: &Value| {
        let n = |key: &str| v[key].as_u64();
        Some(Usage {
            requests: n("requests")?,
            by_subagents: n("by_subagents")?,
            of_unknown_origin: n("of_unknown_origin")?,
            tokens_in: n("tokens_in"),
            tokens_cached: n("tokens_cached"),
            tokens_out: n("tokens_out"),
            cache_percent: v["cache_percent"].as_f64(),
            incomplete: n("incomplete")?,
            ms: n("ms"),
            searches: n("searches")?,
            cost: Sum {
                settled: text(&v["settled"]),
                unknown: n("unknown")?,
                plan: n("plan")?,
            },
        })
    };
    let list = |key: &str| {
        v[key]
            .as_array()
            .filter(|_| v["skein_stats"] == 1)
            .map(|a| a.iter())
    };
    let is = &v["records"];
    let (day, response) = (&is["busiest_day"], &is["longest_response"]);
    let (time, cost) = (&is["longest_working_thread"], &is["most_expensive_thread"]);
    Some(Stats {
        periods: list("periods")?
            .map(|p| Some((text(&p["period"])?, usage(&p["usage"])?)))
            .collect::<Option<_>>()?,
        models: list("models")?
            .map(|m| {
                Some((
                    text(&m["model"])?,
                    text(&m["through"])?,
                    usage(&m["usage"])?,
                ))
            })
            .collect::<Option<_>>()?,
        busiest_day: text(&day["day"]).zip(day["requests"].as_u64()),
        longest_response: response["tokens"].as_u64().zip(text(&response["model"])),
        longest_working_thread: text(&time["thread"]).zip(time["ms"].as_u64()),
        most_expensive_thread: text(&cost["thread"]).zip(text(&cost["settled"])),
        missing: list("missing")?.map(text).collect::<Option<_>>()?,
    })
}

/// Names with descriptions, as listed by `skein add -j`.
fn named(program: &Path, args: &[&str], what: &str) -> Result<Vec<(String, String)>, String> {
    let all = ask(program, args)?;
    let v = all
        .first()
        .filter(|v| v["skein_add"] == 1)
        .ok_or(OTHER_VERSION)?;
    let some = |v: &Value| {
        v.as_str()
            .map(str::to_string)
            .ok_or(OTHER_VERSION.to_string())
    };
    v[what]
        .as_array()
        .ok_or(OTHER_VERSION)?
        .iter()
        .map(|m| Ok((some(&m["name"])?, some(&m["about"])?)))
        .collect()
}

fn roles(program: &Path, folder: Option<&str>) -> Result<Vec<Choice>, String> {
    let all = ask_in(folder, program, &["role", "-j"])?;
    let v = all.first().unwrap_or(&Value::Null);
    let list = v["roles"]
        .as_array()
        .filter(|_| v["skein_role"] == 1)
        .ok_or(OTHER_VERSION)?;
    let some = |v: &Value| v.as_str().map(str::to_string);
    let one = |r: &Value| {
        // A role that is valid but can't be used in this directory.
        let stuck = some(&r["stuck"]);
        let remedy = stuck.as_ref().map(|_| Remedy::OtherRole);
        let stuck = stuck.map(|why| format!("Not here: {why}."));
        let (trouble, about) = (some(&r["trouble"]).or(stuck), some(&r["about"]));
        let files = match r["files"].as_str() {
            Some("none") => Some(Files::None),
            Some("read") => Some(Files::Read),
            Some("change_elsewhere") => Some(Files::ChangeElsewhere),
            Some("change") => Some(Files::Change),
            Some(_) => return None,
            None => None,
        };
        Some(Choice {
            name: some(&r["name"])?,
            about: about.or(trouble.clone())?,
            trouble,
            project: r["project"] == true,
            goes_by: r["usual"] == true,
            purpose: some(&r["for"]).unwrap_or_default(),
            reach: some(&r["reach"]).unwrap_or_default(),
            remedy,
            files,
            web: r["web"].as_bool()?,
            ..Choice::default()
        })
    };
    list.iter()
        .map(|r| one(r).ok_or(OTHER_VERSION.to_string()))
        .collect()
}

impl Skein {
    /// Use the `skein` next to this program, because one found through PATH could have a different version.
    pub fn open() -> Result<Self, String> {
        let mut s = Self::empty()?;
        // The role was selected in a different directory. If this project defines a role with the same name,
        // the user hasn't seen that one.
        if s.role.is_some()
            && roles(&s.program, None)?
                .iter()
                .any(|r| r.project && Some(&r.name) == s.role.as_ref())
        {
            s.role = None;
        }
        s.refresh_threads()?;
        Ok(s)
    }

    fn empty() -> Result<Self, String> {
        let me = std::env::current_exe()
            .and_then(std::fs::canonicalize)
            .map_err(|e| format!("failed to determine the path of this program: {e}"))?;
        Ok(Self {
            program: me.with_file_name("skein"),
            asked_at: 0,
            all: Vec::new(),
            follower: None,
            subagents: Vec::new(),
            away: Vec::new(),
            ended: Vec::new(),
            loading: None,
            unread: HashMap::new(),
            new_thread_models: Ok(Vec::new()),
            chosen: Some(read_draft(NEW_MODEL)).filter(|m| !m.is_empty()),
            pinned: Some(read_draft(NEW_EFFORT)).filter(|m| !m.is_empty()),
            role: Some(read_draft(NEW_ROLE)).filter(|m| !m.is_empty()),
            roles: Vec::new(),
            new_role_shown: None,
            routes: Default::default(),
        })
    }

    /// The models available for a new thread in the selected role.
    fn load_new_thread_models(&self) -> Result<Vec<Choice>, Failure> {
        choices(
            &self.program,
            "",
            self.role.as_deref(),
            self.pinned.as_deref(),
        )
    }

    /// The default role for a new thread in this directory, and the role that will be used.
    fn load_new_thread_role(&self) -> Option<(String, Choice)> {
        let all = roles(&self.program, None).ok()?;
        let usual = all
            .iter()
            .find(|r| r.goes_by)
            .map_or(ROLE, |r| &r.name)
            .to_string();
        let role = self.role.as_ref().unwrap_or(&usual);
        let role = all.iter().find(|r| r.name == *role)?.clone();
        Some((usual, role))
    }

    fn usual(&self) -> &str {
        self.new_role_shown.as_ref().map_or(ROLE, |m| &m.0)
    }

    fn missing(&self) -> Vec<String> {
        self.all
            .iter()
            .filter(|a| a.all.is_none() && !self.unread.contains_key(&a.name))
            .map(|a| a.name.clone())
            .collect()
    }

    fn get(&self, who: &str) -> Option<&Assignment> {
        self.all.iter().find(|a| a.name == who)
    }

    fn put(&mut self, new: Assignment) {
        match self.all.iter_mut().find(|a| a.name == new.name) {
            Some(old) => *old = new,
            None => self.all.push(new),
        }
    }

    /// Load a single thread, for text output. `on`: continue to follow it. Returns its name.
    pub fn one(who: &str, on: bool) -> Result<(Self, String), String> {
        let mut s = Self::empty()?;
        let mut a = if on {
            let (a, f) = s.listen_to(who)?;
            s.follower = Some(f);
            a
        } else {
            read(&s.program, who)?
        };
        // In the shell, suggest a command to continue.
        a.fact.here = false;
        let name = a.name.clone();
        s.put(a);
        Ok((s, name))
    }

    /// Wait for more events of the followed thread. When its work ends, returns the exit status.
    pub fn wait_for_more(&mut self) -> Result<Option<i32>, String> {
        let Some(f) = &self.follower else {
            return Ok(Some(0));
        };
        let (name, first) = (f.name.clone(), f.received.recv());
        let Ok(first) = first else {
            let end = self.follower.take().map(|mut f| f.child.wait());
            return Ok(Some(
                end.and_then(Result::ok).and_then(|s| s.code()).unwrap_or(1),
            ));
        };
        self.process_event(&name, &first?)?;
        while let Some(Ok(more)) = self.follower.as_ref().map(|f| f.received.try_recv()) {
            self.process_event(&name, &more?)?;
        }
        Ok(None)
    }

    /// Start a process that reports a conversation from the beginning until its work has ended.
    fn start_follower(&self, who: &str) -> Result<Follower, String> {
        let mut child = command(&self.program)
            .args(["show", "-fj", who])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| not_started(&self.program, &e))?;
        let (tx, heard) = channel();
        if let (Some(out), Some(mut err)) = (child.stdout.take(), child.stderr.take()) {
            std::thread::spawn(move || {
                for line in BufReader::new(out).split(b'\n') {
                    let line = line.map_err(|e| e.to_string()).and_then(|l| {
                        serde_json::from_slice(&l)
                            .map_err(|e| format!("`skein show` returned invalid output: {e}"))
                    });
                    if tx.send(line).is_err() {
                        return;
                    }
                    term::request_wake();
                }
                let mut why = String::new();
                if err.read_to_string(&mut why).is_ok() && !why.trim().is_empty() {
                    let _ = tx.send(Err(Failure::of(why.as_bytes()).error));
                }
                drop(tx);
                term::request_wake();
            });
        }
        Ok(Follower {
            name: who.to_string(),
            child,
            received: heard,
            initial_events: None,
        })
    }

    /// The conversation so far, and the process that follows it.
    fn listen_to(&self, who: &str) -> Result<(Assignment, Follower), String> {
        let mut f = self.start_follower(who)?;
        // Wait for the first state, because the events before it are incomplete.
        let mut told = Vec::new();
        loop {
            let v = f.received.recv().map_err(|_| {
                format!("`skein show {who}` ended before returning the state of the thread")
            })??;
            let last = v["event"] == "state";
            told.push(v);
            if last {
                break;
            }
        }
        let mut a = conversation(told)?;
        a.fact.live = a.fact.state == "working";
        f.name.clone_from(&a.name);
        Ok((a, f))
    }

    /// Follow the thread that is now open.
    fn follow(&mut self, who: &str) -> Result<(), String> {
        self.leave();
        self.away.retain(|(f, _)| f.name != who);
        self.ended.retain(|e| e.0 != who);
        let (a, f) = self.listen_to(who)?;
        self.unread.remove(who);
        self.follower = a.fact.live.then_some(f);
        self.put(a);
        self.follow_subagents();
        Ok(())
    }

    /// Resume following the thread on screen after an action on a different one. A renamed thread is already
    /// being followed.
    fn resume_following(&mut self, open: Option<&str>) {
        if let Some(open) = open.filter(|o| self.get(o).is_some()) {
            let _ = self.follow(open);
        }
    }

    /// Read the activity and cost of subagents that are not known yet. Without them, the total would be
    /// incomplete.
    fn read_subagents(&mut self, who: &str) -> Result<(), String> {
        let its = |a: &&Assignment| {
            a.all.is_none() && a.name.strip_prefix(who).is_some_and(|n| n.starts_with('/'))
        };
        let names: Vec<String> = self
            .all
            .iter()
            .filter(its)
            .map(|a| a.name.clone())
            .collect();
        for some in names.chunks(8) {
            let program = &self.program;
            let read: Vec<_> = std::thread::scope(|s| {
                let all: Vec<_> = some
                    .iter()
                    .map(|name| s.spawn(move || read(program, name)))
                    .collect();
                all.into_iter()
                    .map(|h| h.join().unwrap_or_else(|e| std::panic::resume_unwind(e)))
                    .collect()
            });
            for (name, a) in some.iter().zip(read) {
                self.put(
                    a.map_err(|e| format!("Failed to read the activity and cost of {name}: {e}"))?,
                );
            }
        }
        Ok(())
    }

    /// Load the subagents of a single thread, for printing it in the shell. Returns whether it has any.
    pub fn with_subagents(&mut self, who: &str) -> Result<bool, String> {
        // A subagent has no subagents, and a thread given by its path isn't in the list.
        if who.contains('/') {
            return Ok(false);
        }
        let told = ask(&self.program, &["list", "-j", who])?;
        let all = told
            .first()
            .and_then(|v| v["threads"].as_array())
            .ok_or(OTHER_VERSION)?;
        let mut any = false;
        for a in all.iter().map(assignment) {
            let a = a?;
            if a.name.strip_prefix(who).is_some_and(|n| n.starts_with('/')) {
                any = true;
                self.put(a);
            }
        }
        self.read_subagents(who).map(|()| any)
    }

    /// Follow the subagents that the open conversation has just started. If a subagent produces no output, its
    /// failure is reported in the result for its lead.
    fn follow_subagents(&mut self) {
        let Some(lead) = self.follower.as_ref().map(|f| f.name.clone()) else {
            return;
        };
        let story = self
            .all
            .iter_mut()
            .find(|a| a.name == lead)
            .and_then(|a| a.all.as_mut());
        for name in story
            .map(|s| std::mem::take(&mut s.sent))
            .unwrap_or_default()
        {
            let who = format!("{lead}/{name}");
            self.subagents.retain(|f| f.name != who);
            if let Ok(mut f) = self.start_follower(&who) {
                f.initial_events = Some(Vec::new());
                self.subagents.push(f);
            }
        }
    }

    /// Process the events received from subagents. `timeout`: the maximum time to wait for further ones.
    fn process_subagent_events(&mut self, timeout: Duration) {
        let until = std::time::Instant::now() + timeout;
        for mut f in std::mem::take(&mut self.subagents) {
            let gone = loop {
                let left = until.saturating_duration_since(std::time::Instant::now());
                let v = match f.received.try_recv() {
                    Err(TryRecvError::Empty) if !left.is_zero() => {
                        match f.received.recv_timeout(left) {
                            Err(_) => break false,
                            Ok(got) => got,
                        }
                    }
                    Err(e) => break e == TryRecvError::Disconnected,
                    Ok(got) => got,
                };
                let Ok(v) = v else { break true };
                let done = match f.initial_events.take() {
                    None => self.process_event(&f.name, &v),
                    Some(mut told) => {
                        let whole = v["event"] == "state";
                        told.push(v);
                        if whole {
                            conversation(told).map(|mut a| {
                                a.fact.live = a.fact.state == "working";
                                self.put(a);
                            })
                        } else {
                            f.initial_events = Some(told);
                            Ok(())
                        }
                    }
                };
                if done.is_err() {
                    break true;
                }
            };
            if !gone {
                self.subagents.push(f);
            }
        }
    }

    /// Process one event line of the followed conversation.
    fn process_event(&mut self, who: &str, v: &Value) -> Result<(), String> {
        let Some(old) = self.all.iter_mut().find(|a| a.name == who) else {
            return Ok(());
        };
        if v["event"] == "reply" {
            old.fact.context = real::context(v)?;
            old.fact.effort_used = v["effort_used"].as_str().map(str::to_string);
        }
        if let Some(id) = v["note"].as_str() {
            old.fact.waiting.retain(|w| w.0 != id);
        }
        if v["event"] != "state" {
            old.fact.beats += u32::from(v["event"] == "partial");
            return old.all.as_mut().map_or(Ok(()), |s| s.hear(v));
        }
        let mut new = assignment(v)?;
        new.all = old.all.take();
        if let Some(story) = &mut new.all {
            add_state_notice(story, &new.fact);
        }
        *old = new;
        Ok(())
    }

    /// `line_timeout`: how long to wait for each line. `None`: process only lines that are already available.
    fn listen(&mut self, line_timeout: Option<Duration>) -> Result<(), String> {
        self.process_subagent_events(Duration::ZERO);
        while let Some(f) = &self.follower {
            let name = f.name.clone();
            let line = match line_timeout {
                Some(p) => f.received.recv_timeout(p).ok(),
                None => match f.received.try_recv() {
                    Err(TryRecvError::Empty) => return Ok(()),
                    other => other.ok(),
                },
            };
            let done = match line {
                Some(line) => line
                    .and_then(|v| self.process_event(&name, &v))
                    .map(|()| false),
                None => Ok(true),
            };
            self.follow_subagents();
            if done != Ok(false) {
                // The subagents ended before their lead, and their last events are still pending.
                self.process_subagent_events(Duration::from_millis(300));
                self.leave();
                return done.map(|_| ());
            }
        }
        Ok(())
    }

    /// Check whether a thread that the user left has ended. Its process reports the state and exits.
    fn check_left_threads(&mut self) {
        let ended = &mut self.ended;
        self.away.retain_mut(|(f, state)| loop {
            match f.received.try_recv() {
                Ok(Ok(v)) => {
                    if let Some(s) = v["state"].as_str().filter(|_| v["event"] == "state") {
                        s.clone_into(state);
                    }
                }
                Err(TryRecvError::Empty) => return true,
                Ok(Err(_)) | Err(TryRecvError::Disconnected) => {
                    // Only the lead is informed when a subagent ends.
                    if !f.name.contains('/')
                        && ["finished", "failed", "stopped"].contains(&state.as_str())
                    {
                        ended.push((f.name.clone(), state.clone()));
                    }
                    return false;
                }
            }
        });
    }

    /// The provider and price displayed to the user, which the engine compares with the current ones.
    fn notice_arguments<'a>(&'a self, who: &str) -> impl Iterator<Item = &'a str> {
        let shown = self
            .fact(who)
            .into_iter()
            .flat_map(|f| [f.new_provider.as_deref(), f.new_price.as_deref()]);
        shown.flatten().flat_map(|what| ["--told", what])
    }

    fn draft_file<'a>(&'a self, who: &str) -> Option<&'a str> {
        let id = |a: &'a Assignment| Some(a.id.as_str()).filter(|id| !id.is_empty());
        if who.is_empty() {
            Some(NEW)
        } else {
            self.get(who).and_then(id)
        }
    }

    /// Run a command with text and return the current name of the thread. The text is sent through a pipe, so
    /// that it doesn't appear in the process list.
    fn run_with_input(&self, args: &[&str], words: &str) -> Result<String, Failure> {
        let mut child = command(&self.program)
            .args(args)
            .stdin(if words.is_empty() {
                Stdio::null()
            } else {
                Stdio::piped()
            })
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| not_started(&self.program, &e))?;
        if let Some(mut to) = child.stdin.take() {
            // If the command didn't read its input, it reports the reason.
            let _ = to.write_all(words.as_bytes());
        }
        let out = child.wait_with_output().map_err(|e| e.to_string())?;
        if !out.status.success() {
            return Err(Failure::of(&out.stderr));
        }
        Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
    }
}

/// The images named in a message, to be read by `skein`.
fn attached_images(text: &str) -> Vec<String> {
    picture::named(text)
        .into_iter()
        .filter_map(|p| p.into_os_string().into_string().ok())
        .collect()
}

fn subagents(with: &[String]) -> impl Iterator<Item = &str> {
    with.iter().flat_map(|m| ["-w", m])
}

fn pictures(along: &[String]) -> impl Iterator<Item = &str> {
    along.iter().flat_map(|p| ["-p", p])
}

/// The error of a `skein` command.
#[derive(Clone, Debug, PartialEq)]
struct Failure {
    /// The stable code of the error, if it has one. `error` is only displayed.
    kind: Option<String>,
    error: String,
}

impl Failure {
    /// Parse what a failed command wrote to standard error. Its last line is the error as JSON (`command`). The
    /// suggested command is not used, because it applies to the shell.
    fn of(said: &[u8]) -> Self {
        let said = String::from_utf8_lossy(said);
        let last = said
            .trim()
            .lines()
            .last()
            .unwrap_or("`skein` failed without an error message");
        let v: Value = serde_json::from_str(last).unwrap_or_default();
        let kind = v["kind"].as_str().map(str::to_string);
        Self {
            kind,
            error: one_line(v["error"].as_str().unwrap_or(last)).to_string(),
        }
    }

    fn is(&self, kind: &str) -> bool {
        self.kind.as_deref() == Some(kind)
    }
}

impl From<String> for Failure {
    fn from(error: String) -> Self {
        Self { kind: None, error }
    }
}

impl From<&str> for Failure {
    fn from(error: &str) -> Self {
        error.to_string().into()
    }
}

impl From<Failure> for String {
    fn from(f: Failure) -> Self {
        f.error
    }
}

/// How the user can solve a problem with this code.
fn remedy(kind: Option<&str>) -> Option<Remedy> {
    match kind? {
        "chatgpt_sign_in_required" => Some(Remedy::Run("login chatgpt")),
        "invalid_settings_file" => Some(Remedy::EditFile),
        "program_removed" => Some(Remedy::Restart),
        _ => None,
    }
}

/// Why `skein` could not be started. A package manager removes the old version during an upgrade, while windows
/// of that version can still be open.
fn not_started(program: &Path, error: &std::io::Error) -> Failure {
    if program.exists() {
        return format!("{}: {error}", program.display()).into();
    }
    Failure {
        kind: Some("program_removed".into()),
        error: format!(
            "{} no longer exists. If Skein was upgraded or moved, close this window and run skein again. Your \
             threads and unsent text are kept",
            program.display()
        ),
    }
}

/// A `skein` command that reports its error as JSON.
fn command(program: &Path) -> Command {
    let mut c = Command::new(program);
    c.env("SKEIN_ERRORS", "json");
    c
}

fn ask(program: &Path, args: &[&str]) -> Result<Vec<Value>, Failure> {
    ask_in(None, program, args)
}

/// Run a command in this directory.
fn at(folder: Option<&str>, program: &Path) -> Command {
    let mut c = command(program);
    if let Some(f) = folder.filter(|f| Path::new(f).is_dir()) {
        c.current_dir(f);
    }
    c
}

fn ask_in(folder: Option<&str>, program: &Path, args: &[&str]) -> Result<Vec<Value>, Failure> {
    let out = at(folder, program)
        .args(args)
        .stdin(Stdio::null())
        .output()
        .map_err(|e| not_started(program, &e))?;
    if !out.status.success() {
        return Err(Failure::of(&out.stderr));
    }
    let lines = serde_json::Deserializer::from_slice(&out.stdout).into_iter::<Value>();
    lines
        .collect::<Result<_, _>>()
        .map_err(|e| format!("skein {} returned invalid output: {e}", args.join(" ")).into())
}

/// Read a complete conversation in its current state.
fn read(program: &Path, name: &str) -> Result<Assignment, String> {
    conversation(ask(program, &["show", "-j", name])?)
}

/// Build a conversation from its events. The last line contains the state.
fn conversation(mut told: Vec<Value>) -> Result<Assignment, String> {
    let state = told
        .pop()
        .filter(|v| v["v"] == real::VERSION && v["event"] == "state")
        .ok_or(OTHER_VERSION)?;
    let mut a = assignment(&state)?;
    let mut story = Story::new(&a.name, a.began);
    for v in &told {
        story.hear(v)?;
    }
    if a.asked.is_empty() {
        story.events = a.known();
    }
    add_state_notice(&mut story, &a.fact);
    a.all = Some(story);
    Ok(a)
}

/// Add information from the state that isn't part of any event.
fn add_state_notice(story: &mut Story, fact: &Fact) {
    story.add_pending_failure();
    story.seq = fact.records;
    let (why, way) = match fact.state.as_str() {
        "damaged" => (
            format!("The thread is damaged: {}", fact.detail),
            "The part shown above is still readable.",
        ),
        // The thread may still be working, so don't report that it ended.
        "unknown" => (
            format!("Unknown: {}", fact.detail),
            "The conversation above is complete so far. The thread may still be working.",
        ),
        _ => return,
    };
    story.put(Ev::Failed {
        why,
        way: way.into(),
    });
}

const STATES: &[&str] = &[
    "working", "finished", "failed", "stopped", "damaged", "unknown",
];

/// All fields are required. If a missing one were ignored, the display would be misleading.
fn assignment(v: &Value) -> Result<Assignment, String> {
    let bad = |k: &str| format!("`skein` returned a thread with a missing or invalid field {k:?}");
    let text = |k: &str| v[k].as_str().map(str::to_string).ok_or_else(|| bad(k));
    let or_null = |k: &str| match v.get(k) {
        Some(Value::Null) => Ok(String::new()),
        _ => text(k),
    };
    let state = text("state")
        .ok()
        .filter(|s| STATES.contains(&s.as_str()))
        .ok_or_else(|| bad("state"))?;
    let changed = v["changed_unix_ms"]
        .as_u64()
        .ok_or_else(|| bad("changed_unix_ms"))?;
    let began = match v.get("began_unix_ms") {
        Some(Value::Null) => changed,
        other => other
            .and_then(Value::as_u64)
            .ok_or_else(|| bad("began_unix_ms"))?,
    };
    let some = |k: &str| or_null(k).map(|t| Some(t).filter(|t| !t.is_empty()));
    let (go_on, needs) = (some("go_on")?, some("needs")?);
    let too_long = v["go_on_with"] == "shorten";
    let folder = Some(or_null("folder")?).filter(|f| !f.is_empty());
    // Decisions about directories or costs are made in the shell, where they are explained.
    let here = folder.is_some()
        && needs.is_none()
        && ["finished", "failed", "stopped", "damaged"].contains(&state.as_str());
    let resend = v["resend"].as_bool().ok_or_else(|| bad("resend"))?;
    let records = v["records"].as_u64().ok_or_else(|| bad("records"))?;
    let waiting = v["waiting"]
        .as_array()
        .ok_or_else(|| bad("waiting"))?
        .iter()
        .map(|w| {
            let text = |k: &str| w[k].as_str().map(str::to_string);
            let words = picture::aside(&text("text")?, &picture::names(&w["pictures"]), " ");
            Some((text("id")?, words, w["later"].as_bool()?))
        });
    let fact = Fact {
        state,
        detail: or_null("detail")?,
        go_on,
        too_long,
        needs,
        changed,
        asked: now(),
        folder,
        here,
        resend,
        records,
        live: false,
        beats: 0,
        away: v["away"].as_bool().ok_or_else(|| bad("away"))?,
        new_provider: some("new_provider")?,
        new_price: some("new_price")?,
        new_route: match &v["new_route"] {
            Value::Null => None,
            r => Some(
                r["name"]
                    .as_str()
                    .zip(r["changes"].as_str())
                    .ok_or_else(|| bad("new_route"))?,
            )
            .map(|(name, what)| (name.to_string(), what.to_string())),
        },
        effort_used: some("effort_used")?,
        waiting: waiting
            .collect::<Option<_>>()
            .ok_or_else(|| bad("waiting"))?,
        context: real::context(v)?,
        limit: match v.get("context_limit") {
            Some(Value::Null) => None,
            _ => Some(
                v["context_limit"]
                    .as_u64()
                    .ok_or_else(|| bad("context_limit"))?,
            ),
        },
    };
    Ok(Assignment {
        id: text("id")?,
        name: text("name")
            .ok()
            .filter(|n| !n.is_empty())
            .ok_or_else(|| bad("name"))?,
        role: text("role")?,
        route: v["route"].as_str().unwrap_or("").to_string(),
        asked: picture::brief(&or_null("asked")?, &picture::names(&v["asked_with"])),
        answer: or_null("answer")?,
        began: began.min(now()),
        fact,
        all: None,
    })
}

/// Whether two states of a thread are the same.
fn same(a: &Fact, b: &Fact) -> bool {
    (&a.state, &a.detail, a.changed) == (&b.state, &b.detail, b.changed)
}

impl Assignment {
    /// The user's messages that have not been read yet.
    fn waits(&self) -> impl Iterator<Item = Event> + '_ {
        let of = |(id, text, after): &(String, String, bool)| Event {
            at: self.fact.changed,
            who: self.name.clone(),
            ev: Ev::Queued {
                id: id.clone(),
                text: text.clone(),
                after: *after,
            },
        };
        self.fact.waiting.iter().map(of)
    }

    /// The information available from the list, before the conversation has been requested.
    fn known(&self) -> Vec<Event> {
        let role = format!("role {}", self.role);
        let mut out = vec![
            Ev::Open {
                title: self.asked.clone(),
                role: role.clone(),
                route: String::new(),
                reach: role,
                blind: false,
                lead: self.name.contains('/'),
                timed: false,
            },
            Ev::Turn,
        ];
        if !self.answer.is_empty() {
            out.push(Ev::Text(self.answer.clone()));
        }
        out.into_iter()
            .map(|ev| Event {
                at: self.began,
                who: self.name.clone(),
                ev,
            })
            .collect()
    }
}

/// The name for an additional route to the same model, consisting of the model, the provider and any
/// non-default tier. Only lowercase letters, digits and hyphens are allowed, with a maximum length of 40.
fn route_name(model: &str, whom: &str, tier: Option<&str>) -> String {
    let plain = |c: char| {
        if c.is_ascii_alphanumeric() {
            c.to_ascii_lowercase()
        } else {
            '-'
        }
    };
    let end = tier.map_or(String::new(), |t| format!("-{t}"));
    let name: String = format!("{}-{whom}", model.rsplit('/').next().unwrap_or(model))
        .chars()
        .map(plain)
        .collect();
    let name: String = name
        .trim_start_matches('-')
        .chars()
        .take(40 - end.len())
        .collect();
    name.trim_end_matches('-').to_string() + &end
}

impl World for Skein {
    fn events(&self) -> Vec<Event> {
        let told = |a: &Assignment| a.all.as_ref().map_or_else(|| a.known(), Story::all_events);
        self.all
            .iter()
            .flat_map(|a| told(a).into_iter().chain(a.waits()))
            .collect()
    }

    fn act(&mut self, act: Act) -> Result<PerformedAct, String> {
        if let Some(why) = self.refuses(&act) {
            return Err(why);
        }
        let seen = |s: &Self, who: &str| {
            s.get(who)
                .and_then(|a| a.all.as_ref())
                .map_or(0, |s| s.seq)
                .to_string()
        };
        let (done, who) = match &act {
            Act::Start { name, text, with } => {
                // The settings files may have changed since they were displayed.
                let (fresh, may) = (self.load_new_thread_models(), self.load_new_thread_role());
                if (&fresh, &may) != (&self.new_thread_models, &self.new_role_shown) {
                    (self.new_thread_models, self.new_role_shown) = (fresh, may);
                    if self.start_problem().is_none() {
                        return Err(
                            "Your settings have changed. The current ones are shown below. Press Enter again to send."
                                .into(),
                        );
                    }
                }
                let (along, role) = (attached_images(text), self.role());
                // Use the message displayed above the input line. `skein ask` might report a different
                // problem first.
                if let Some(lack) = self.start_problem() {
                    return Err(lack.why);
                }
                // Specify the route by name, so that it is the one displayed to the user.
                let shown = self
                    .routes("")
                    .into_iter()
                    .find(|c| c.goes_by)
                    .map(|c| c.name);
                let effort = self.pinned.iter().flat_map(|e| ["-e", e]);
                let role = role.iter().flat_map(|r| ["-r", r]);
                let model = shown
                    .iter()
                    .flat_map(|m| ["-m", m])
                    .chain(effort)
                    .chain(role);
                let args = ["ask", "-d", "--typed", "--after", "0", "-n", name]
                    .into_iter()
                    .chain(model)
                    .chain(subagents(with))
                    .chain(pictures(&along));
                (
                    self.run_with_input(&args.chain(["-"]).collect::<Vec<_>>(), text),
                    name,
                )
            }
            Act::Tell {
                who,
                text,
                after,
                with,
            } => {
                let along = attached_images(text);
                let (seen, told) = (seen(self, who), self.notice_arguments(who));
                let later = after.then_some("--later");
                let args = ["reply", "-d", "--typed", "--after", &seen]
                    .into_iter()
                    .chain(later)
                    .chain(told)
                    .chain(subagents(with))
                    .chain(pictures(&along));
                (
                    self.run_with_input(&args.chain([who, "-"]).collect::<Vec<_>>(), text),
                    who,
                )
            }
            Act::Again { who } => {
                let (seen, told) = (seen(self, who), self.notice_arguments(who));
                let args = ["retry", "-d", "--after", &seen].into_iter().chain(told);
                (
                    self.run_with_input(&args.chain([who.as_str()]).collect::<Vec<_>>(), ""),
                    who,
                )
            }
            Act::Route { who, route, effort } if who.is_empty() => {
                let first = self
                    .new_thread_models
                    .iter()
                    .flatten()
                    .next()
                    .is_some_and(|c| c.name == *route);
                self.chosen = (!first).then(|| route.clone());
                keep(NEW_MODEL, self.chosen.as_deref().unwrap_or(""))?;
                if let Some(level) = effort {
                    self.pinned = (level != UNPINNED).then(|| level.clone());
                    keep(NEW_EFFORT, self.pinned.as_deref().unwrap_or(""))?;
                    (self.new_thread_models, self.new_role_shown) =
                        (self.load_new_thread_models(), self.load_new_thread_role());
                }
                return Ok(PerformedAct {
                    at: now(),
                    id: String::new(),
                    act,
                });
            }
            Act::Role { role } => {
                self.role = (role != self.usual()).then(|| role.clone());
                // A project role may be different or missing in the directory of the next thread, so it isn't
                // saved.
                let stays = |r: &&str| !self.roles.iter().any(|c| c.name == **r && c.project);
                keep(NEW_ROLE, self.role.as_deref().filter(stays).unwrap_or(""))?;
                (self.new_thread_models, self.new_role_shown) =
                    (self.load_new_thread_models(), self.load_new_thread_role());
                return Ok(PerformedAct {
                    at: now(),
                    id: String::new(),
                    act,
                });
            }
            Act::Effort { who, level } if who.is_empty() => {
                self.pinned = (level != UNPINNED).then(|| level.clone());
                keep(NEW_EFFORT, self.pinned.as_deref().unwrap_or(""))?;
                (self.new_thread_models, self.new_role_shown) =
                    (self.load_new_thread_models(), self.load_new_thread_role());
                return Ok(PerformedAct {
                    at: now(),
                    id: String::new(),
                    act,
                });
            }
            Act::Effort { who, level } => (
                self.run_with_input(&["effort", who, level], "")
                    .map(|_| who.clone()),
                who,
            ),
            Act::Route { who, route, effort } => {
                let effort = effort.iter().flat_map(|e| ["-e", e]);
                let args: Vec<_> = ["model"]
                    .into_iter()
                    .chain(effort)
                    .chain([who.as_str(), route])
                    .collect();
                (self.run_with_input(&args, "").map(|_| who.clone()), who)
            }
            Act::Name { who, name } => {
                let done = self
                    .run_with_input(&["name", who, name], "")
                    .map(|_| name.clone());
                if let (Ok(_), Some(a)) = (&done, self.all.iter_mut().find(|a| a.name == *who)) {
                    // Keep its position in the list.
                    a.name.clone_from(name);
                    self.unread.remove(who);
                    let away = self.away.iter_mut().map(|x| &mut x.0.name);
                    for old in away.chain(self.ended.iter_mut().map(|x| &mut x.0)) {
                        if let Some(own) = old
                            .strip_prefix(who.as_str())
                            .filter(|x| x.is_empty() || x.starts_with('/'))
                        {
                            *old = format!("{name}{own}");
                        }
                    }
                    let theirs = format!("{who}/");
                    for h in &mut self.all {
                        if let Some(own) = h.name.strip_prefix(&theirs) {
                            h.name = format!("{name}/{own}");
                        }
                    }
                }
                (done, who)
            }
            Act::Fork {
                who, role, before, ..
            } => {
                let before = before.map(|n| n.to_string());
                let role = role.iter().flat_map(|r| ["-r", r]);
                let end = before.iter().flat_map(|n| ["-b", n.as_str()]);
                let args: Vec<_> = ["fork"]
                    .into_iter()
                    .chain(role)
                    .chain(end)
                    .chain([who.as_str()])
                    .collect();
                (self.run_with_input(&args, ""), who)
            }
            Act::PutAway { who } => {
                self.run_with_input(&["put-away", who], "")?;
                if let Some(a) = self.all.iter_mut().find(|a| a.name == *who) {
                    a.fact.away = true;
                }
                return Ok(PerformedAct {
                    at: now(),
                    id: String::new(),
                    act,
                });
            }
            Act::Remove { who } => {
                self.run_with_input(&["rm", who], "")?;
                self.leave();
                let theirs = format!("{who}/");
                self.away
                    .retain(|(f, _)| f.name != *who && !f.name.starts_with(&theirs));
                self.ended
                    .retain(|e| e.0 != *who && !e.0.starts_with(&theirs));
                self.all
                    .retain(|a| a.name != *who && !a.name.starts_with(&theirs));
                self.unread.remove(who);
                return Ok(PerformedAct {
                    at: now(),
                    id: String::new(),
                    act,
                });
            }
            Act::Untell { id } => {
                let holds = |a: &&Assignment| a.fact.waiting.iter().any(|w| w.0 == *id);
                let who = &self
                    .all
                    .iter()
                    .find(holds)
                    .ok_or("The message has already been read.")?
                    .name
                    .clone();
                return match self.run_with_input(&["unsend", "--note", id, who], "") {
                    Ok(_) => {
                        if let Some(a) = self.all.iter_mut().find(|a| a.name == *who) {
                            a.fact.waiting.retain(|w| w.0 != *id);
                        }
                        Ok(PerformedAct {
                            at: now(),
                            id: String::new(),
                            act,
                        })
                    }
                    Err(f) => self.need(who, true).and(Err(f.error)),
                };
            }
            Act::Undo { who, change } => (
                self.run_with_input(&["undo", "--change", change, who], "")
                    .map(|_| who.clone()),
                who,
            ),
            Act::Shorten { who } => (
                self.run_with_input(&["shorten", who], "")
                    .map(|_| who.clone()),
                who,
            ),
            Act::Stop { who } => (ask(&self.program, &["stop", who]).map(|_| who.clone()), who),
            _ => {
                return Ok(PerformedAct {
                    at: now(),
                    id: String::new(),
                    act,
                })
            }
        };
        let who = who.clone();
        let open = self.follower.as_ref().map(|f| f.name.clone());
        let name = done.map_err(|e| {
            // The error may be caused by a change that isn't displayed yet. Refresh, so that it can be
            // explained in terms of the current state.
            let _ = self.refresh_threads();
            let _ = self.need(&who, true);
            self.resume_following(open.as_deref().filter(|o| *o != who));
            let asks = matches!(act, Act::Tell { .. } | Act::Again { .. });
            self.refuses(&act)
                .filter(|_| asks && self.fact(&who).is_some_and(|f| f.new_route.is_some()))
                .unwrap_or(e.error)
        })?;
        if matches!(act, Act::Stop { .. }) && self.follower.as_ref().is_some_and(|f| f.name == who)
        {
            // The last events are still pending.
            self.listen(Some(Duration::from_secs(1)))?;
        } else if matches!(act, Act::Stop { .. }) && self.subagents.iter().any(|f| f.name == who) {
            // A subagent of the open conversation was stopped, while the conversation continues.
            self.process_subagent_events(Duration::from_millis(300));
        } else {
            // The action has been recorded. If it can't be displayed now, the next refresh reports the
            // reason.
            let _ = self.follow(&name);
            // If the action doesn't open a different thread, continue to follow the one on screen.
            let goes = matches!(
                act,
                Act::Start { .. } | Act::Tell { .. } | Act::Again { .. } | Act::Fork { .. }
            );
            self.resume_following(open.as_deref().filter(|o| !goes && *o != name));
        }
        let act = if let Act::Start { text, with, .. } = act {
            // The selection applied only to this thread.
            if self.chosen.take().is_some() {
                let _ = keep(NEW_MODEL, "");
            }
            let (pinned, role) = (self.pinned.take(), self.role.take());
            if pinned.is_some() || role.is_some() {
                let _ = (keep(NEW_EFFORT, ""), keep(NEW_ROLE, ""));
                (self.new_thread_models, self.new_role_shown) =
                    (self.load_new_thread_models(), self.load_new_thread_role());
            }
            Act::Start { name, text, with }
        } else if let Act::Fork { role, before, .. } = act {
            Act::Fork {
                who,
                name,
                before,
                role: role.clone(),
            }
        } else {
            act
        };
        Ok(PerformedAct {
            at: now(),
            id: String::new(),
            act,
        })
    }

    fn fact(&self, who: &str) -> Option<&Fact> {
        self.get(who).map(|a| &a.fact)
    }

    fn wake(&mut self) -> Result<bool, String> {
        let mut other = false;
        self.check_left_threads();
        while let Some(coming) = &self.loading {
            match coming.try_recv() {
                // The request was sent earlier, so newer information may be available.
                Ok((name, asked_for, got)) => {
                    if !self
                        .all
                        .iter()
                        .any(|o| o.name == name && o.all.is_none() && same(&o.fact, &asked_for))
                    {
                        continue;
                    }
                    match got {
                        Ok(a) => self.put(a),
                        Err(e) => {
                            self.unread.insert(name, e);
                        }
                    }
                    other = true;
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => self.loading = None,
            }
        }
        self.listen(None).map(|()| other)
    }

    fn refresh_threads(&mut self) -> Result<(), String> {
        self.check_left_threads();
        let all = ask(&self.program, &["list", "-aj"])?;
        let v = all.first().unwrap_or(&Value::Null);
        let list = v["threads"]
            .as_array()
            .filter(|_| v["skein_list"] == real::VERSION)
            .ok_or(OTHER_VERSION)?;
        let mut all = list.iter().map(assignment).collect::<Result<Vec<_>, _>>()?;
        self.leave();
        for a in &mut all {
            // Keep the conversation if the thread hasn't changed.
            if let Some(old) = self
                .all
                .iter_mut()
                .find(|o| o.name == a.name && same(&o.fact, &a.fact))
            {
                a.all = old.all.take();
            }
        }
        // The list now shows these results.
        self.ended.clear();
        (self.all, self.asked_at) = (all, now());
        (self.new_thread_models, self.new_role_shown) =
            (self.load_new_thread_models(), self.load_new_thread_role());
        self.unread.clear();
        Ok(())
    }

    fn refreshed_at(&self) -> Option<Ms> {
        Some(self.asked_at)
    }

    fn need(&mut self, who: &str, anew: bool) -> Result<(), String> {
        self.listen(None)?;
        let followed = self.follower.as_ref().is_some_and(|f| f.name == who);
        let known = self.get(who).is_none_or(|a| a.all.is_some());
        if !followed && (!known || anew) {
            self.follow(who)?;
        }
        self.read_subagents(who)
    }

    fn leave(&mut self) {
        let open = self.follower.take();
        let goes_on = open
            .as_ref()
            .and_then(|f| self.get(&f.name))
            .is_some_and(|a| a.fact.state == "working");
        for f in open.iter().chain(&self.subagents) {
            if let Some(a) = self.all.iter_mut().find(|a| a.name == f.name) {
                (a.fact.live, a.fact.asked) = (false, now());
            }
        }
        self.subagents.clear();
        // Following is inexpensive, because the process sleeps. If there are more threads than this, the user
        // has to check them.
        if let Some(f) = open.filter(|_| goes_on && self.away.len() < 8) {
            self.away.push((f, String::new()));
        }
    }

    fn ended(&self) -> &[(String, String)] {
        &self.ended
    }

    fn need_all(&mut self) {
        let missing = self.missing();
        if missing.is_empty() || self.loading.is_some() {
            return;
        }
        let known: Vec<(String, Fact)> = self
            .all
            .iter()
            .filter(|a| missing.contains(&a.name))
            .map(|a| (a.name.clone(), a.fact.clone()))
            .collect();
        let (tx, rx) = channel();
        let program = self.program.clone();
        self.loading = Some(rx);
        std::thread::spawn(move || {
            for (name, fact) in known {
                let got = read(&program, &name);
                if tx.send((name, fact, got)).is_err() {
                    return;
                }
            }
            drop(tx);
            term::request_wake();
        });
    }

    fn is_reading(&self) -> bool {
        self.loading.is_some()
    }

    fn unread(&self) -> usize {
        self.unread.len()
    }

    fn refuses(&self, act: &Act) -> Option<String> {
        let who = match act {
            Act::Start { .. } | Act::Stop { .. } | Act::Seen { .. } => return None,
            Act::PutAway { .. } | Act::Remove { .. } | Act::Role { .. } | Act::Fork { .. } => {
                return None
            }
            Act::Undo { who, .. }
            | Act::Shorten { who }
            | Act::Route { who, .. }
            | Act::Effort { who, .. }
            | Act::Name { who, .. } => {
                let busy = self.fact(who).is_some_and(|f| f.state == "working");
                return busy
                    .then(|| format!("{who} is working. This can be changed when it is done."));
            }
            Act::Untell { .. } => return None,
            Act::Tell { who, .. } | Act::Again { who } => who,
            _ => return Some("This is not supported here yet.".into()),
        };
        let fact = self.fact(who)?;
        // While the thread is working, messages are queued.
        if let ("working", Act::Tell { with, .. }) = (fact.state.as_str(), act) {
            return (!with.is_empty()).then(|| {
                format!("{who} is working. Subagents can be added to a question when it is done.")
            });
        }
        // `skein` would reject this as well, but only after the message was sent.
        if let Some((name, what)) = &fact.new_route {
            return Some(format!(
                "{name} has changed: {what}. To accept this: /model {name}"
            ));
        }
        if fact.here {
            return None;
        }
        Some(match (fact.state.as_str(), fact.needs.as_deref(), act) {
            ("working", ..) => format!("{who} is working."),
            ("unknown", ..) => "The thread may still be working.".into(),
            (_, Some("folder"), _) => {
                format!("The directory of {who} was not recorded. Specify one in the shell with reply -C.")
            }
            (_, Some("cost"), Act::Tell { text, .. }) => format!(
                "Its cost is unknown. In the shell: skein reply --accept-unknown-cost {who} '{}'",
                text.replace('\'', "'\\''")
            ),
            _ => match &fact.go_on {
                Some(command) => format!("This is only possible in the shell: {command}"),
                None => "This thread can't be continued.".into(),
            },
        })
    }

    fn routes(&self, who: &str) -> Vec<Choice> {
        if !who.is_empty() {
            return if self.routes.0 == who {
                self.routes.1.clone()
            } else {
                Vec::new()
            };
        }
        let mut all = self.new_thread_models.clone().unwrap_or_default();
        // The selected model may not be available in a different role.
        if let Some(chosen) = self
            .chosen
            .as_ref()
            .filter(|m| all.iter().any(|c| c.name == **m))
        {
            for c in &mut all {
                c.goes_by = c.name == *chosen;
                c.current = c.goes_by && c.trouble.is_none();
            }
        }
        all
    }

    fn start_problem(&self) -> Option<StartProblem> {
        let all = match &self.new_thread_models {
            Err(f) => {
                return Some(StartProblem {
                    why: f.error.clone(),
                    remedy: remedy(f.kind.as_deref()),
                })
            }
            Ok(_) => self.routes(""),
        };
        let usual = all.iter().find(|c| c.goes_by)?;
        let Some(why) = usual.trouble.clone() else {
            // The model is available, but the role can't be used here. Selecting a different role is up to
            // the user.
            let (_, role) = self.new_role_shown.as_ref()?;
            let why = role
                .trouble
                .as_ref()?
                .trim_start_matches("Not here: ")
                .trim_end_matches('.');
            let why = format!(
                "role {} cannot work here: {why}. For a conversation: /role talk",
                role.name
            );
            return Some(StartProblem {
                why,
                remedy: Some(Remedy::OtherRole),
            });
        };
        let remedy = usual.remedy;
        // Suggest a different model that is available.
        if let Some(c) = all.iter().find(|c| c.trouble.is_none()) {
            return Some(StartProblem {
                why: format!("{why}. Or choose a different model: /model {}", c.name),
                remedy,
            });
        }
        // If there is none, a sign-in may also solve the problem.
        let sign_in = all
            .iter()
            .find(|c| matches!(c.remedy, Some(Remedy::Run(_))) && c.remedy != remedy);
        Some(match sign_in.and_then(|c| c.trouble.as_ref()) {
            Some(way) => StartProblem {
                why: format!("{why}. Or {way}"),
                remedy,
            },
            None => StartProblem { why, remedy },
        })
    }

    fn need_routes(&mut self, who: &str) -> Result<(), String> {
        if who.is_empty() {
            (self.new_thread_models, self.new_role_shown) =
                (self.load_new_thread_models(), self.load_new_thread_role());
            return self
                .new_thread_models
                .as_ref()
                .map(|_| ())
                .map_err(|f| f.error.clone());
        }
        self.routes = (who.to_string(), choices(&self.program, who, None, None)?);
        Ok(())
    }

    fn roles(&self) -> Vec<Choice> {
        let mut all = self.roles.clone();
        for r in &mut all {
            r.goes_by = r.name == self.role.as_deref().unwrap_or(self.usual());
            r.current = r.goes_by && r.trouble.is_none();
        }
        all
    }

    fn role_of(&self, who: &str) -> Option<String> {
        self.get(who).map(|a| a.role.clone())
    }

    fn role(&self) -> Option<String> {
        self.role.clone().or(Some(self.usual())
            .filter(|r| *r != ROLE)
            .map(str::to_string))
    }

    fn need_roles(&mut self, folder: Option<&str>) -> Result<(), String> {
        self.roles = roles(&self.program, folder)?;
        Ok(())
    }

    fn role_page(&self, name: &str, folder: Option<&str>) -> Result<RolePage, String> {
        let all = ask_in(folder, &self.program, &["role", "-j", name])?;
        let v = all
            .first()
            .filter(|v| v["skein_role"] == 3)
            .ok_or(OTHER_VERSION)?;
        let some = |v: &Value| {
            v.as_str()
                .map(str::to_string)
                .ok_or(OTHER_VERSION.to_string())
        };
        let facts = v["facts"].as_array().ok_or(OTHER_VERSION)?;
        let facts = facts
            .iter()
            .map(|f| Ok((some(&f[0])?, some(&f[1])?)))
            .collect::<Result<_, String>>()?;
        let bad = || OTHER_VERSION.to_string();
        let pick = |c: &Value| {
            Ok(SettingChoice {
                value: some(&c["value"])?,
                sets: c["sets"].as_str().map(str::to_string),
                description: some(&c["means"])?,
                on: c["on"].as_bool().ok_or_else(bad)?,
                extends: c["grows"].as_str().map(str::to_string),
            })
        };
        let setting = |s: &Value| {
            Ok(Setting {
                group: some(&s["group"])?,
                key: some(&s["key"])?,
                label: some(&s["label"])?,
                description: some(&s["about"])?,
                current_value: some(&s["is"])?,
                reset: match &s["reset"] {
                    Value::Null => None,
                    r => Some(SettingReset {
                        value: some(&r["is"])?,
                        extends: r["grows"].as_str().map(str::to_string),
                    }),
                },
                choices: s["choices"]
                    .as_array()
                    .ok_or_else(bad)?
                    .iter()
                    .map(pick)
                    .collect::<Result<_, String>>()?,
                many: s["many"] == true,
            })
        };
        let settings = v["settings"].as_array().ok_or_else(bad)?;
        let followers = v["followers"].as_array().ok_or_else(bad)?;
        Ok(RolePage {
            facts,
            prompt: some(&v["prompt"])?,
            settings: settings
                .iter()
                .map(setting)
                .collect::<Result<_, String>>()?,
            followers: followers.iter().map(some).collect::<Result<_, String>>()?,
            is_user_role: v["user"] == true,
            project: v["project"] == true,
        })
    }

    fn set_role(
        &mut self,
        name: &str,
        folder: Option<&str>,
        like: Option<&str>,
        changes: &[String],
    ) -> Result<(), String> {
        let like = like.iter().flat_map(|l| ["-r", l]);
        let changes = changes.iter().flat_map(|c| ["-s", c.as_str()]);
        let args: Vec<&str> = ["role"]
            .into_iter()
            .chain(like)
            .chain(changes)
            .chain([name])
            .collect();
        let out = at(folder, &self.program)
            .args(&args)
            .stdin(Stdio::null())
            .output();
        let out = out.map_err(|e| not_started(&self.program, &e))?;
        if !out.status.success() {
            return Err(Failure::of(&out.stderr).error);
        }
        (self.new_thread_models, self.new_role_shown) =
            (self.load_new_thread_models(), self.load_new_thread_role());
        self.need_roles(folder)
    }

    fn others(&self, who: &str) -> Result<(Vec<Choice>, String), String> {
        let role = self.role.as_deref().filter(|_| who.is_empty());
        let (mut all, role) = models(&self.program, "-aj", who, role, None)?;
        all.retain(|c| c.add.is_some());
        Ok((all, role))
    }

    fn allow(&mut self, role: &str, model: &str, tier: Option<&str>) -> Result<(), String> {
        let tier_arguments = tier.iter().flat_map(|t| ["-t", t]);
        let args: Vec<&str> = ["add", "-r", role]
            .into_iter()
            .chain(tier_arguments)
            .collect();
        let first = self.run_with_input(&[args.as_slice(), &[model]].concat(), "");
        if !first.as_ref().is_err_and(|f| f.is("route_exists")) {
            return first.map(|_| ()).map_err(String::from);
        }
        // A route for this model already exists with a different provider or tier, so the name of the new one
        // includes the provider.
        let (what, whom) = model.split_once('@').unwrap_or((model, "any"));
        let name = route_name(what, whom, tier);
        self.run_with_input(&[args.as_slice(), &["-n", &name, model]].concat(), "")
            .map(|_| ())
            .map_err(String::from)
    }

    fn catalogue(&self) -> Result<Vec<(String, String)>, String> {
        named(&self.program, &["add", "-jl", ""], "models")
    }

    fn refresh_models(&self) -> Result<(), String> {
        self.run_with_input(&["refresh", "--models"], "")
            .map(|_| ())
            .map_err(String::from)
    }

    fn providers(&self, model: &str) -> Result<Vec<(String, String)>, String> {
        named(&self.program, &["add", "-j", model], "providers")
    }

    fn favorites(&self) -> Vec<String> {
        read_draft(FAVORITES).lines().map(str::to_string).collect()
    }

    fn favor(&mut self, model: &str, on: bool) -> Result<(), String> {
        let mut all = self.favorites();
        all.retain(|m| m != model);
        if on {
            all.push(model.to_string());
        }
        keep(FAVORITES, &all.join("\n"))
    }

    fn recent(&self) -> Vec<String> {
        let mut all: Vec<&Assignment> = self.all.iter().filter(|a| !a.route.is_empty()).collect();
        all.sort_by_key(|a| std::cmp::Reverse(a.fact.changed));
        let mut out: Vec<String> = Vec::new();
        for a in all {
            if !out.contains(&a.route) {
                out.push(a.route.clone());
            }
        }
        out
    }

    fn write_role(&self, name: &str, file: RoleFile, folder: Option<&str>) -> Result<(), String> {
        let options: &[&str] = match file {
            RoleFile::Prompt => &["role", "-e"],
            RoleFile::Settings => &["role", "-e", "-j"],
        };
        let run = at(folder, &self.program)
            .args(options)
            .arg(name)
            .stderr(Stdio::piped())
            .spawn();
        let out = run
            .and_then(Child::wait_with_output)
            .map_err(|e| not_started(&self.program, &e))?;
        if out.status.success() {
            return Ok(());
        }
        Err(Failure::of(&out.stderr).error)
    }

    fn costs(&self) -> Result<Costs, String> {
        let out = command(&self.program)
            .args(["cost", "-j"])
            .stdin(Stdio::null())
            .output();
        let out = out.map_err(|e| not_started(&self.program, &e))?;
        // The exit status is also nonzero if something could not be included.
        if out.stdout.is_empty() {
            return Err(Failure::of(&out.stderr).error);
        }
        let v: Value = serde_json::from_slice(&out.stdout).map_err(|_| OTHER_VERSION)?;
        let text = |v: &Value| v.as_str().map(str::to_string);
        let sum = |v: &Value| {
            Some(Sum {
                settled: text(&v["settled"]),
                unknown: v["unknown"].as_u64()?,
                plan: v["plan"].as_u64()?,
            })
        };
        let row = |r: &Value| {
            let (day, model, through) = (text(&r["day"]), text(&r["model"])?, text(&r["through"])?);
            Some(CostRow {
                day,
                model,
                through,
                sum: sum(&r["sum"])?,
            })
        };
        let read = || {
            let rows = v["rows"]
                .as_array()
                .filter(|_| v["skein_cost"] == 1)?
                .iter()
                .map(row)
                .collect::<Option<_>>()?;
            let missing = v["missing"]
                .as_array()?
                .iter()
                .map(text)
                .collect::<Option<_>>()?;
            Some(Costs {
                rows,
                total: sum(&v["total"])?,
                missing,
            })
        };
        read().ok_or(OTHER_VERSION.to_string())
    }

    fn stats(&self) -> Result<Stats, String> {
        let out = command(&self.program)
            .args(["stats", "-j"])
            .stdin(Stdio::null())
            .output();
        let out = out.map_err(|e| not_started(&self.program, &e))?;
        // The exit status is also nonzero if something could not be included.
        if out.stdout.is_empty() {
            return Err(Failure::of(&out.stderr).error);
        }
        let v: Value = serde_json::from_slice(&out.stdout).map_err(|_| OTHER_VERSION)?;
        read_stats(&v).ok_or(OTHER_VERSION.to_string())
    }

    fn changes(&self) -> bool {
        self.new_role_shown
            .as_ref()
            .is_some_and(|m| m.1.files.is_some_and(Files::can_change))
    }

    fn blind(&self) -> Option<bool> {
        let role = &self.new_role_shown.as_ref()?.1;
        (role.files == Some(Files::None)).then_some(role.web)
    }

    fn page(&self, who: &str, file: &str) -> Result<Option<(String, String)>, String> {
        let out = command(&self.program)
            .args(["show", who, file])
            .stdin(Stdio::null())
            .output();
        let out = out.map_err(|e| not_started(&self.program, &e))?;
        if out.status.success() {
            let [said, text] =
                [&out.stderr, &out.stdout].map(|t| String::from_utf8_lossy(t).into_owned());
            return Ok(Some((said, text)));
        }
        match Failure::of(&out.stderr) {
            f if f.is("page_not_found") => Ok(None),
            f => Err(f.error),
        }
    }

    fn diff(&self, who: &str) -> Result<Diff, String> {
        let all = ask(&self.program, &["diff", "-j", who])?;
        let v = all
            .first()
            .filter(|v| v["skein_diff"] == 1)
            .ok_or(OTHER_VERSION)?;
        let text = |v: &Value| {
            v.as_str()
                .map(str::to_string)
                .ok_or(OTHER_VERSION.to_string())
        };
        let notes = v["notes"].as_array().ok_or(OTHER_VERSION)?;
        let about = std::iter::once(&v["state"])
            .chain(notes)
            .map(text)
            .collect::<Result<_, _>>()?;
        Ok(Diff {
            asked: v["asked"].as_str().map(str::to_string),
            about,
            patch: text(&v["patch"])?,
            undoable: v["change"]
                .as_str()
                .filter(|_| v["can_undo"] == true)
                .map(str::to_string),
        })
    }

    fn fork_points(&self, who: &str) -> Result<Vec<ForkPoint>, String> {
        let all = ask(&self.program, &["fork", "-jl", who])?;
        let messages = all
            .first()
            .filter(|v| v["skein_fork"] == 1)
            .and_then(|v| v["messages"].as_array())
            .ok_or(OTHER_VERSION)?;
        let one = |m: &Value| {
            Some(ForkPoint {
                number: m["number"].as_u64()?,
                at: m["at"].as_u64(),
                text: m["text"].as_str()?.to_string(),
                attachments: m["attachments"].as_u64()?,
                requests_subagents: m["with"].as_array().is_some_and(|w| !w.is_empty()),
                files_changed_since: m["files_changed_since"].as_bool()?,
            })
        };
        messages
            .iter()
            .map(|m| one(m).ok_or(OTHER_VERSION.to_string()))
            .collect()
    }

    fn draft(&self, who: &str) -> String {
        self.draft_file(who).map_or(String::new(), read_draft)
    }

    fn keep_draft(&self, who: &str, text: &str) -> Result<(), String> {
        // Drafts of threads that were deleted elsewhere are deleted as well.
        let state = drafts()?.with_file_name("");
        let file = match self.draft_file(who) {
            None if who.is_empty() || self.get(who).is_some() => {
                return Err("Your draft is not saved, because the thread can't be read.".into())
            }
            None => return Ok(()),
            Some(id) => id,
        };
        // A new thread has no anchor. A stored one is deleted together with its anchor, also after its
        // usage records were deleted.
        if !who.is_empty() && !state.join("anchors").join(file).exists() {
            return Ok(());
        }
        keep(file, text)
    }

    fn knows(&self, verb: &str) -> bool {
        KNOWN.contains(&verb)
    }

    fn folder(&self) -> Option<String> {
        std::env::current_dir().ok()?.to_str().map(real::short)
    }
}

#[cfg(test)]
mod tests {
    use super::route_name;

    #[test]
    fn suggested_name_for_a_second_route_is_valid() {
        assert_eq!(
            route_name("acme/swift-2.5", "acme/flex", None),
            "swift-2-5-acme-flex"
        );
        for tier in [None, Some("priority")] {
            let name = route_name(
                "acme/a-very-long.name-of-a-model-with-a-date-2026",
                "Some/Provider.eu",
                tier,
            );
            assert!(
                name.len() <= 40 && !name.contains(['.', '/']) && !name.ends_with('-'),
                "{name}"
            );
            assert!(tier.is_none_or(|t| name.ends_with(t)), "{name}");
        }
    }
}
