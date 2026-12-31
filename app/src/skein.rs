//! The real implementation of `World`, which runs `skein` and reads its output. It never accesses
//! the files of a thread directly.
//!
//! The thread list reflects its state when it was last read. Only the open conversation and its
//! working subagents are followed, each by a separate `skein show -fj` process. The process ends
//! with the work, or when the conversation or this program is closed.

use crate::event::ForkPoint;
use crate::event::{
    now, Act, Ask, Choice, CostRow, Costs, DelegationChoice, DelegationInfo, Diff, Ev, Event, Fact,
    Files, McpPage, McpServerView, McpToolView, Ms, PerformedAct, Readiness, Remedy, RoleFile,
    RolePage, RolePreview, SavedView, SessionState, SetPreview, Setting, SettingChoice,
    SettingReset, StartProblem, Stats, Sum, Usage, World,
};
use crate::picture;
use crate::real::{self, ThreadHistory};
use crate::term;
use crate::text::one_line;
use serde_json::Value;
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{channel, Receiver, TryRecvError};
use std::time::Duration;

/// The commands that are implemented here; they match the entries in `VERBS`.
const KNOWN: &[&str] = &[
    "new",
    "show",
    "list",
    "bg",
    "fg",
    "search",
    "stop",
    "retry",
    "model",
    "role",
    "effort",
    "delegate",
    "mcp",
    "tools",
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
    "pets",
    "help",
    "quit",
];
pub const OTHER_VERSION: &str =
    "The application and `skein` have different versions. Close this window and run skein \
                             again. If that doesn't help, install both programs again.";

struct Assignment {
    /// Unaffected by renaming. Empty if the journal cannot be read.
    id: String,
    name: String,
    role: String,
    route: String,
    subagent: bool,
    asked: String,
    answer: String,
    began: Ms,
    fact: Fact,
    /// Open persistent question from `list -j`, before the full conversation is loaded.
    ask: Option<Ask>,
    /// The complete conversation, once it has been requested.
    all: Option<ThreadHistory>,
}

/// A `skein show -fj` process.
struct Follower {
    name: String,
    subagent: bool,
    child: Child,
    received: Receiver<Result<Value, String>>,
    /// The events received so far while the history of a subagent is still being read.
    initial_events: Option<Vec<Value>>,
}

impl Drop for Follower {
    /// Stop following the thread without disturbing its engine. Killing and reaping `child` closes
    /// its stdout pipe, which causes the detached reader thread to observe EOF and exit cleanly.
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
    /// The models available for a new thread, with the selected one marked.
    new_thread_models: Result<Vec<Choice>, Failure>,
    chosen: Option<String>,
    pinned: Option<String>,
    /// The delegation style selected for the next new thread.
    new_delegation: Option<String>,
    role: Option<String>,
    roles: Vec<Choice>,
    /// The role of a new thread, as last displayed to the user.
    new_role_shown: Option<(String, Choice)>,
    /// The routes of the thread for which the model menu is open.
    routes: (String, Vec<Choice>),
}

/// The value that clears a pinned effort, as in the engine.
pub const UNPINNED: &str = "default";

/// The directory for unsent drafts, one file per thread, and for the settings chosen for
/// new threads.
const DRAFTS: &str = ".local/state/skein/drafts";
const NEW: &str = "new";
const NEW_MODEL: &str = "new.model";
const NEW_EFFORT: &str = "new.effort";
const NEW_DELEGATION: &str = "new.delegation";
const NEW_ROLE: &str = "new.role";
/// Persistent UI state (backgrounded threads, unfolded folders, reading positions), stored outside
/// `drafts/` so `drafts/` contains only per-thread draft files.
const SESSION_PATH: &str = ".local/state/skein/session.json";

fn session_file() -> Result<PathBuf, String> {
    Ok(PathBuf::from(std::env::var_os("HOME").ok_or("HOME is not set")?).join(SESSION_PATH))
}

fn read_session_file() -> String {
    session_file()
        .ok()
        .and_then(|path| std::fs::read_to_string(path).ok())
        .unwrap_or_default()
}

/// Write `text` to `to` as a private file. A temporary file in the same directory replaces `to`
/// atomically, so a reader never observes a partial write. The directory is created with mode 0700;
/// the file gets mode 0600. An empty `text` removes `to` instead, tolerating a missing file.
fn write_private_file(to: &Path, text: &str, what: &str) -> Result<(), String> {
    use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
    let done = if text.is_empty() {
        std::fs::remove_file(to).or_else(|e| {
            if e.kind() == std::io::ErrorKind::NotFound {
                Ok(())
            } else {
                Err(e)
            }
        })
    } else {
        let dir = to.parent().ok_or("invalid path")?;
        let name = to.file_name().and_then(|n| n.to_str()).unwrap_or("tmp");
        let part = dir.join(format!("{name}.{}", std::process::id()));
        std::fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(dir)
            .and_then(|()| {
                let mut file = std::fs::OpenOptions::new()
                    .write(true)
                    .create(true)
                    .truncate(true)
                    .mode(0o600)
                    .open(&part)?;
                file.write_all(text.as_bytes())?;
                std::fs::rename(&part, to)
            })
    };
    done.map_err(|e| format!("Failed to save {what}: {}: {e}", to.display()))
}

fn write_session_file(text: &str) -> Result<(), String> {
    write_private_file(&session_file()?, text, "session state")
}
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
    write_private_file(&drafts()?.join(file), text, "your draft")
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

/// With `-aj`, also includes routes that the role does not allow yet, and the role that has to
/// allow them.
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
    let document = all.first().unwrap_or(&Value::Null);
    let list = document["routes"]
        .as_array()
        .filter(|_| document["skein_model"] == 2)
        .ok_or(OTHER_VERSION)?;
    let some = |value: &Value| value.as_str().map(str::to_string);
    let level = |level: &Value| {
        Some((
            some(&level["level"])?,
            some(&level["note"])?,
            level["counts"].as_bool()?,
        ))
    };
    let one = |route: &Value| {
        Some(Choice {
            name: some(&route["name"])?,
            about: some(&route["about"]).or(some(&route["trouble"]))?,
            brief: some(&route["brief"]).unwrap_or_default(),
            current: route["current"].as_bool()?,
            selected: route["selected"].as_bool()?,
            levels: route["levels"]
                .as_array()?
                .iter()
                .map(level)
                .collect::<Option<_>>()?,
            new_provider: some(&route["new_provider"]),
            changed: some(&route["changed"]),
            trouble: some(&route["trouble"]),
            remedy: remedy(route["trouble_kind"].as_str()),
            model: some(&route["model"]).unwrap_or_default(),
            payer: some(&route["payer"]).unwrap_or_default(),
            metered: route["metered"].as_bool()?,
            context_tokens: route["context_tokens"].as_u64().filter(|&n| n > 0),
            add: some(&route["add"]),
            only_effort: route["only_effort"] == true,
            source: some(&route["source"]).unwrap_or_default(),
            description: some(&route["description"]).unwrap_or_default(),
            readiness: Readiness::parse(route["readiness"].as_str()),
            readiness_note: route["readiness_note"].as_str().map(str::to_string),
            ..Choice::default()
        })
    };
    let all = list
        .iter()
        .map(|route| one(route).ok_or(OTHER_VERSION.to_string()))
        .collect::<Result<_, _>>()?;
    Ok((all, some(&document["in"]).ok_or(OTHER_VERSION)?))
}

/// `None` if the document has a different structure.
fn read_stats(value: &Value) -> Option<Stats> {
    let text = |v: &Value| v.as_str().map(str::to_string);
    let usage = |v: &Value| {
        let field = |key: &str| v[key].as_u64();
        Some(Usage {
            requests: field("requests")?,
            by_subagents: field("by_subagents")?,
            of_unknown_origin: field("of_unknown_origin")?,
            tokens_in: field("tokens_in"),
            tokens_cached: field("tokens_cached"),
            tokens_out: field("tokens_out"),
            cache_percent: v["cache_percent"].as_f64(),
            incomplete: field("incomplete")?,
            ms: field("ms"),
            searches: field("searches")?,
            cost: Sum {
                settled: text(&v["settled"]),
                unknown: field("unknown")?,
                plan: field("plan")?,
            },
        })
    };
    let list = |key: &str| {
        value[key]
            .as_array()
            .filter(|_| value["skein_stats"] == 1)
            .map(|a| a.iter())
    };
    let is = &value["records"];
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
    let document = all
        .first()
        .filter(|value| value["skein_add"] == 1)
        .ok_or(OTHER_VERSION)?;
    let some = |value: &Value| {
        value
            .as_str()
            .map(str::to_string)
            .ok_or(OTHER_VERSION.to_string())
    };
    document[what]
        .as_array()
        .ok_or(OTHER_VERSION)?
        .iter()
        .map(|model| Ok((some(&model["name"])?, some(&model["about"])?)))
        .collect()
}

fn roles(program: &Path, folder: Option<&str>) -> Result<Vec<Choice>, String> {
    let all = ask_in(folder, program, &["role", "-j"])?;
    let document = all.first().unwrap_or(&Value::Null);
    let list = document["roles"]
        .as_array()
        .filter(|_| document["skein_role"] == 2)
        .ok_or(OTHER_VERSION)?;
    let some = |value: &Value| value.as_str().map(str::to_string);
    let one = |role: &Value| {
        // A role that is valid but cannot be used in this directory.
        let blocked = some(&role["blocked_reason"]);
        let remedy = blocked.as_ref().map(|_| Remedy::OtherRole);
        let blocked = blocked.map(|why| format!("Not here: {why}."));
        let (trouble, about) = (some(&role["trouble"]).or(blocked), some(&role["about"]));
        let files = match role["files"].as_str() {
            Some("none") => Some(Files::None),
            Some("read") => Some(Files::Read),
            Some("change_elsewhere") => Some(Files::ChangeElsewhere),
            Some("change") => Some(Files::Change),
            Some(_) => return None,
            None => None,
        };
        Some(Choice {
            name: some(&role["name"])?,
            about: about.or(trouble.clone())?,
            trouble,
            project: role["project"] == true,
            selected: role["default"] == true,
            purpose: some(&role["for"]).unwrap_or_default(),
            reach: some(&role["reach"]).unwrap_or_default(),
            remedy,
            files,
            web: role["web"].as_bool()?,
            search: role["search"].as_bool().unwrap_or(false),
            ..Choice::default()
        })
    };
    list.iter()
        .map(|role| one(role).ok_or(OTHER_VERSION.to_string()))
        .collect()
}

impl Skein {
    /// Use the `skein` next to this program, because one found through PATH could have a
    /// different version.
    pub fn open() -> Result<Self, String> {
        let mut skein = Self::empty()?;
        // Load roles once on startup to clear shadowed project roles and cache capabilities,
        // without spawning `skein role -j` more than once.
        let initial_roles = match roles(&skein.program, None) {
            Ok(all) => {
                if all
                    .iter()
                    .any(|r| r.project && skein.role.as_deref() == Some(r.name.as_str()))
                {
                    skein.role = None;
                }
                Some(all)
            }
            Err(e) if skein.role.is_some() => return Err(e),
            Err(_) => None,
        };
        skein.refresh_threads_with_roles(initial_roles)?;
        Ok(skein)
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
            new_delegation: Some(read_draft(NEW_DELEGATION)).filter(|m| !m.is_empty()),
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

    /// Select the default role and effective role for a new thread from an already-loaded
    /// role list.
    fn select_new_thread_role(&self, all: &[Choice]) -> Option<(String, Choice)> {
        let default_choice = all
            .iter()
            .find(|r| r.selected)
            .map_or(ROLE, |r| &r.name)
            .to_string();
        let role = self.role.as_ref().unwrap_or(&default_choice);
        let role = all.iter().find(|r| r.name == *role)?.clone();
        Some((default_choice, role))
    }

    /// The default role for a new thread in this directory, and the role that will be used.
    fn load_new_thread_role(&self) -> Option<(String, Choice)> {
        let all = roles(&self.program, None).ok()?;
        self.select_new_thread_role(&all)
    }

    /// Refresh the new-thread models and role list in a single `skein role -j` call.
    fn reload_new_thread_defaults(&mut self, prefetched_roles: Option<Vec<Choice>>) {
        self.new_thread_models = self.load_new_thread_models();
        let all = prefetched_roles.or_else(|| roles(&self.program, None).ok());
        self.new_role_shown = all.as_deref().and_then(|a| self.select_new_thread_role(a));
        if let Some(all) = all {
            self.roles = all;
        }
    }

    fn refresh_threads_with_roles(
        &mut self,
        prefetched_roles: Option<Vec<Choice>>,
    ) -> Result<(), String> {
        self.check_left_threads();
        let all = ask(&self.program, &["list", "-aj"])?;
        let document = all.first().unwrap_or(&Value::Null);
        let list = document["threads"]
            .as_array()
            .filter(|_| document["skein_list"] == real::VERSION)
            .ok_or(OTHER_VERSION)?;
        let mut all = list.iter().map(assignment).collect::<Result<Vec<_>, _>>()?;
        self.leave();
        for assignment in &mut all {
            // Keep the conversation if the thread has not changed.
            if let Some(old) = self
                .all
                .iter_mut()
                .find(|o| o.name == assignment.name && same(&o.fact, &assignment.fact))
            {
                assignment.all = old.all.take();
            }
        }
        // The list now shows these results.
        self.ended.clear();
        (self.all, self.asked_at) = (all, now());
        self.reload_new_thread_defaults(prefetched_roles);
        self.unread.clear();
        Ok(())
    }

    fn default_role_name(&self) -> &str {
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
        let mut skein = Self::empty()?;
        let mut assignment = if on {
            let (assignment, follower) = skein.listen_to(who)?;
            skein.follower = Some(follower);
            assignment
        } else {
            read(&skein.program, who)?
        };
        // In the shell, suggest a command to continue.
        assignment.fact.here = false;
        let name = assignment.name.clone();
        skein.put(assignment);
        Ok((skein, name))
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
            subagent: self.get(who).is_some_and(|a| a.subagent),
            child,
            received: heard,
            initial_events: None,
        })
    }

    /// The conversation so far, and the process that follows it.
    fn listen_to(&self, who: &str) -> Result<(Assignment, Follower), String> {
        let mut follower = self.start_follower(who)?;
        // Wait for the first state, because the events before it are incomplete.
        let mut told = Vec::new();
        loop {
            let value = follower.received.recv().map_err(|_| {
                format!("`skein show {who}` ended before returning the state of the thread")
            })??;
            let last = value["event"] == "state";
            told.push(value);
            if last {
                break;
            }
        }
        let mut assignment = conversation(told)?;
        assignment.fact.live = assignment.fact.state == "working";
        follower.name.clone_from(&assignment.name);
        Ok((assignment, follower))
    }

    /// Follow the thread that is now open.
    fn follow(&mut self, who: &str) -> Result<(), String> {
        self.leave();
        self.away.retain(|(f, _)| f.name != who);
        self.ended.retain(|ended| ended.0 != who);
        let (assignment, follower) = self.listen_to(who)?;
        self.unread.remove(who);
        self.follower = assignment.fact.live.then_some(follower);
        self.put(assignment);
        self.follow_subagents();
        Ok(())
    }

    /// Resume following the thread on screen after an action on a different one. A renamed thread
    /// is already being followed.
    fn resume_following(&mut self, open: Option<&str>) {
        if let Some(open) = open.filter(|o| self.get(o).is_some()) {
            let _ = self.follow(open);
        }
    }

    /// Read the activity and cost of subagents that are not known yet in a single batched
    /// `skein show -j` process. Includes subagents recorded in the lead's `Ev::Sent` events that
    /// were created while the lead ran in the background (so they are not yet in `self.all`).
    fn read_subagents(&mut self, who: &str) -> Result<(), String> {
        let mut names: Vec<String> = Vec::new();
        // Names found in the thread list must exist on disk, so a failure to read one is reported
        // below; names seen only in the lead's events may have been rejected before creating
        // a journal.
        let mut known_in_list: std::collections::HashSet<String> = std::collections::HashSet::new();
        for assignment in &self.all {
            let stale = assignment.all.is_none()
                || matches!(assignment.fact.state.as_str(), "working" | "needs_you");
            if stale
                && assignment
                    .name
                    .strip_prefix(who)
                    .is_some_and(|suffix| suffix.starts_with('/'))
            {
                known_in_list.insert(assignment.name.clone());
                names.push(assignment.name.clone());
            }
        }
        if !who.contains('/') {
            if let Some(history) = self.get(who).and_then(|a| a.all.as_ref()) {
                for event in &history.events {
                    if let Ev::Sent { all, .. } = &event.ev {
                        for sub in all {
                            if sub.name.is_empty() {
                                continue;
                            }
                            let sub_who = format!("{who}/{}", sub.name);
                            let loaded = self.get(&sub_who).is_some_and(|a| {
                                a.all.is_some()
                                    && !matches!(a.fact.state.as_str(), "working" | "needs_you")
                            });
                            if !loaded && !names.contains(&sub_who) {
                                names.push(sub_who);
                            }
                        }
                    }
                }
            }
        }
        if names.is_empty() {
            return Ok(());
        }
        let program = self.program.clone();
        for chunk in names.chunks(32) {
            let mut failed: Option<String> = None;
            stream_batch(&program, chunk, |name, got| match got {
                Ok(assignment) => {
                    self.put(assignment);
                    true
                }
                Err(e) if known_in_list.contains(name) => {
                    failed = Some(format!(
                        "Failed to read the activity and cost of {name}: {e}"
                    ));
                    false
                }
                // A subagent rejected before creating a journal has no directory on disk.
                Err(_) => true,
            })?;
            if let Some(err) = failed {
                return Err(err);
            }
        }
        Ok(())
    }

    /// Load the subagents of a single thread, for printing it in the shell. Returns whether it
    /// has any.
    pub fn with_subagents(&mut self, who: &str) -> Result<bool, String> {
        // A subagent has no subagents, and a thread given by its path is not in the list.
        if who.contains('/') {
            return Ok(false);
        }
        let told = ask(&self.program, &["list", "-j", who])?;
        let all = told
            .first()
            .and_then(|v| v["threads"].as_array())
            .ok_or(OTHER_VERSION)?;
        let mut any = false;
        for assignment in all.iter().map(assignment) {
            let assignment = assignment?;
            if assignment
                .name
                .strip_prefix(who)
                .is_some_and(|n| n.starts_with('/'))
            {
                any = true;
                self.put(assignment);
            }
        }
        self.read_subagents(who).map(|()| any)
    }

    /// Follow the subagents that the open conversation has just started. If a subagent produces no
    /// output, its failure is reported in the result for its lead.
    fn follow_subagents(&mut self) {
        let Some(lead) = self.follower.as_ref().map(|follower| follower.name.clone()) else {
            return;
        };
        let story = self
            .all
            .iter_mut()
            .find(|a| a.name == lead)
            .and_then(|assignment| assignment.all.as_mut());
        for name in story
            .map(|history| std::mem::take(&mut history.sent))
            .unwrap_or_default()
        {
            let who = format!("{lead}/{name}");
            self.subagents.retain(|follower| follower.name != who);
            if let Ok(mut follower) = self.start_follower(&who) {
                follower.initial_events = Some(Vec::new());
                self.subagents.push(follower);
            }
        }
    }

    /// Process the events received from subagents. `timeout`: the maximum time to wait for
    /// further ones.
    fn process_subagent_events(&mut self, timeout: Duration) {
        let until = std::time::Instant::now() + timeout;
        for mut follower in std::mem::take(&mut self.subagents) {
            let gone = loop {
                let left = until.saturating_duration_since(std::time::Instant::now());
                let value = match follower.received.try_recv() {
                    Err(TryRecvError::Empty) if !left.is_zero() => {
                        match follower.received.recv_timeout(left) {
                            Err(_) => break false,
                            Ok(got) => got,
                        }
                    }
                    Err(error) => break error == TryRecvError::Disconnected,
                    Ok(got) => got,
                };
                let Ok(value) = value else { break true };
                let done = match follower.initial_events.take() {
                    None => self.process_event(&follower.name, &value),
                    Some(mut told) => {
                        let whole = value["event"] == "state";
                        told.push(value);
                        if whole {
                            conversation(told).map(|mut a| {
                                a.fact.live = a.fact.state == "working";
                                self.put(a);
                            })
                        } else {
                            follower.initial_events = Some(told);
                            Ok(())
                        }
                    }
                };
                if done.is_err() {
                    break true;
                }
            };
            if !gone {
                self.subagents.push(follower);
            }
        }
    }

    /// Process one event line of the followed conversation.
    fn process_event(&mut self, who: &str, value: &Value) -> Result<(), String> {
        let Some(old) = self.all.iter_mut().find(|a| a.name == who) else {
            return Ok(());
        };
        if value["event"] == "reply" {
            old.fact.context = real::context(value)?;
            old.fact.effort_used = value["effort_used"].as_str().map(str::to_string);
        }
        if let Some(id) = value["note"].as_str() {
            old.fact.waiting.retain(|w| w.0 != id);
        }
        if value["event"] != "state" {
            old.fact.beats += u32::from(value["event"] == "partial");
            return old.all.as_mut().map_or(Ok(()), |s| s.hear(value));
        }
        let mut new = assignment(value)?;
        new.all = old.all.take();
        if let Some(story) = &mut new.all {
            add_state_notice(story, &new.fact);
        }
        *old = new;
        Ok(())
    }

    /// `line_timeout`: how long to wait for each line. `None`: process only lines that are
    /// already available.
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

    /// Check whether a thread that the user left has changed state or ended. Its process reports
    /// events and exits when idle. Returns `true` if any thread's cached state changed.
    fn check_left_threads(&mut self) -> bool {
        let mut changed = false;
        let mut still_away = Vec::with_capacity(self.away.len());
        for (follower, mut state) in self.away.drain(..) {
            let mut active = true;
            loop {
                match follower.received.try_recv() {
                    Ok(Ok(value)) => {
                        if value["event"] == "state" {
                            if let Some(state_text) = value["state"].as_str() {
                                state_text.clone_into(&mut state);
                            }
                            if let Ok(mut updated) = assignment(&value) {
                                if let Some(old) =
                                    self.all.iter_mut().find(|a| a.name == updated.name)
                                {
                                    // Drop cached history when the journal advanced so `known()`
                                    // reflects the live `Fact` until the user reopens the thread.
                                    if old.fact.records == updated.fact.records {
                                        updated.all = old.all.take();
                                    }
                                    *old = updated;
                                    changed = true;
                                }
                            }
                        }
                    }
                    Err(TryRecvError::Empty) => break,
                    Ok(Err(_)) | Err(TryRecvError::Disconnected) => {
                        // Only the lead is informed when a subagent ends.
                        if !follower.subagent
                            && ["finished", "failed", "stopped", "needs_you"]
                                .contains(&state.as_str())
                        {
                            let label = if state == "needs_you" {
                                "needs you".to_string()
                            } else {
                                state.clone()
                            };
                            self.ended.push((follower.name.clone(), label));
                            changed = true;
                        }
                        active = false;
                        break;
                    }
                }
            }
            if active {
                still_away.push((follower, state));
            }
        }
        self.away = still_away;
        changed
    }

    /// The provider and price displayed to the user, which the engine compares with the
    /// current ones.
    fn notice_arguments<'a>(&'a self, who: &str) -> impl Iterator<Item = &'a str> {
        let shown = self
            .fact(who)
            .into_iter()
            .flat_map(|fact| [fact.new_provider.as_deref(), fact.new_price.as_deref()]);
        shown.flatten().flat_map(|what| ["--told", what])
    }

    fn draft_file<'a>(&'a self, who: &str) -> Option<&'a str> {
        let id =
            |assignment: &'a Assignment| Some(assignment.id.as_str()).filter(|id| !id.is_empty());
        if who.is_empty() {
            Some(NEW)
        } else {
            self.get(who).and_then(id)
        }
    }

    /// Run a command with text and return the current name of the thread. The text is sent through
    /// a pipe, so that it does not appear in the process list.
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
            .map_err(|error| not_started(&self.program, &error))?;
        if let Some(mut to) = child.stdin.take() {
            // If the command did not read its input, it reports the reason.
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
        .filter_map(|path| path.into_os_string().into_string().ok())
        .collect()
}

fn subagents(with: &[String]) -> impl Iterator<Item = &str> {
    with.iter().flat_map(|model| ["-w", model])
}

fn pictures(along: &[String]) -> impl Iterator<Item = &str> {
    along.iter().flat_map(|path| ["-p", path])
}

/// The error of a `skein` command.
#[derive(Clone, Debug, PartialEq)]
struct Failure {
    /// The stable code of the error, if it has one. `error` is only displayed.
    kind: Option<String>,
    error: String,
}

impl Failure {
    /// Parse what a failed command wrote to standard error. Its last line is the error as JSON
    /// (`command`). The suggested command is not used, because it applies to the shell.
    fn of(said: &[u8]) -> Self {
        let said = String::from_utf8_lossy(said);
        let last = said
            .trim()
            .lines()
            .last()
            .unwrap_or("`skein` failed without an error message");
        let value: Value = serde_json::from_str(last).unwrap_or_default();
        let kind = value["kind"].as_str().map(str::to_string);
        Self {
            kind,
            error: one_line(value["error"].as_str().unwrap_or(last)).to_string(),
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
    fn from(failure: Failure) -> Self {
        failure.error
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

/// Why `skein` could not be started. A package manager removes the old version during an upgrade,
/// while windows of that version can still be open.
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
    let mut process = Command::new(program);
    process.env("SKEIN_ERRORS", "json");
    process
}

fn ask(program: &Path, args: &[&str]) -> Result<Vec<Value>, Failure> {
    ask_in(None, program, args)
}

/// Run a command in this directory.
fn at(folder: Option<&str>, program: &Path) -> Command {
    let mut process = command(program);
    if let Some(f) = folder.filter(|f| Path::new(f).is_dir()) {
        process.current_dir(f);
    }
    process
}

fn ask_in(folder: Option<&str>, program: &Path, args: &[&str]) -> Result<Vec<Value>, Failure> {
    let out = at(folder, program)
        .args(args)
        .stdin(Stdio::null())
        .output()
        .map_err(|error| not_started(program, &error))?;
    if !out.status.success() {
        return Err(Failure::of(&out.stderr));
    }
    let lines = serde_json::Deserializer::from_slice(&out.stdout).into_iter::<Value>();
    lines.collect::<Result<_, _>>().map_err(|error| {
        format!("skein {} returned invalid output: {error}", args.join(" ")).into()
    })
}

/// Read a complete conversation in its current state.
fn read(program: &Path, name: &str) -> Result<Assignment, String> {
    conversation(ask(program, &["show", "-j", name])?)
}

/// Read multiple conversations in a single `skein show -j --batch <names...>` process, invoking
/// `on_each` as each thread's final `state`, `error`, or legacy `skein_export` line arrives.
fn stream_batch(
    program: &Path,
    names: &[String],
    mut on_each: impl FnMut(&str, Result<Assignment, String>) -> bool,
) -> Result<(), String> {
    if names.is_empty() {
        return Ok(());
    }
    if names.len() == 1 {
        let _ = on_each(&names[0], read(program, &names[0]));
        return Ok(());
    }
    let mut args = Vec::with_capacity(names.len() + 3);
    args.push("show");
    args.push("-j");
    args.push("--batch");
    for name in names {
        args.push(name.as_str());
    }
    let mut child = command(program)
        .args(&args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| not_started(program, &e).error)?;
    let out = child.stdout.take().ok_or("no stdout")?;
    // Ensure the child is always killed and reaped on early `?` returns so no zombie leaks.
    struct ChildGuard(Option<Child>);
    impl Drop for ChildGuard {
        fn drop(&mut self) {
            if let Some(mut c) = self.0.take() {
                let _ = c.kill();
                let _ = c.wait();
            }
        }
    }
    let mut guard = ChildGuard(Some(child));
    let mut current: Vec<Value> = Vec::new();
    let mut index = 0usize;
    let mut stopped = false;
    for line in BufReader::new(out).split(b'\n') {
        let raw = line.map_err(|e| e.to_string())?;
        if raw.is_empty() {
            continue;
        }
        let value: Value = serde_json::from_slice(&raw)
            .map_err(|e| format!("`skein show -j --batch` returned invalid output: {e}"))?;
        let completed = if value.get("skein_export").is_some() {
            current.clear();
            Some((None, Err(OTHER_VERSION.to_string())))
        } else if value["event"] == "error" {
            current.clear();
            let fallback = value["name"].as_str().map(str::to_string);
            let msg = value["error"]
                .as_str()
                .unwrap_or("failed to read thread")
                .to_string();
            Some((fallback, Err(msg)))
        } else {
            let is_state = value["event"] == "state";
            current.push(value);
            is_state.then(|| (None, conversation(std::mem::take(&mut current))))
        };
        if let Some((fallback, got)) = completed {
            let requested = names
                .get(index)
                .map(String::as_str)
                .or(fallback.as_deref())
                .unwrap_or("");
            index += 1;
            if !on_each(requested, got) {
                stopped = true;
                break;
            }
        }
    }
    let mut child = guard.0.take().expect("child still owned");
    if stopped {
        let _ = child.kill();
    }
    let output = child.wait_with_output().map_err(|e| e.to_string())?;
    if !stopped {
        if !output.status.success() {
            return Err(Failure::of(&output.stderr).error);
        }
        if !current.is_empty() || index < names.len() {
            return Err(
                "`skein show -j --batch` ended before reporting all requested threads".into(),
            );
        }
    }
    Ok(())
}

/// Build a conversation from its events. The last line contains the state.
fn conversation(mut told: Vec<Value>) -> Result<Assignment, String> {
    let state = told
        .pop()
        .filter(|v| v["v"] == real::VERSION && v["event"] == "state")
        .ok_or(OTHER_VERSION)?;
    let mut assignment = assignment(&state)?;
    let mut story = ThreadHistory::new(&assignment.name, assignment.began);
    for event in &told {
        story.hear(event)?;
    }
    if assignment.asked.is_empty() {
        story.events = assignment.known();
    }
    add_state_notice(&mut story, &assignment.fact);
    assignment.all = Some(story);
    Ok(assignment)
}

/// Add information from the state that is not part of any event.
fn add_state_notice(story: &mut ThreadHistory, fact: &Fact) {
    story.add_pending_failure();
    story.seq = fact.records;
    let (why, way) = match fact.state.as_str() {
        "damaged" => (
            format!("The thread is damaged: {}", fact.detail),
            "The part shown above is still readable.",
        ),
        // The thread may still be working, so do not report that it ended.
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
fn assignment(value: &Value) -> Result<Assignment, String> {
    let bad = |k: &str| format!("`skein` returned a thread with a missing or invalid field {k:?}");
    let text = |k: &str| value[k].as_str().map(str::to_string).ok_or_else(|| bad(k));
    let or_null = |k: &str| match value.get(k) {
        Some(Value::Null) => Ok(String::new()),
        _ => text(k),
    };
    let state = text("state")
        .ok()
        .filter(|s| STATES.contains(&s.as_str()))
        .ok_or_else(|| bad("state"))?;
    let changed = value["changed_unix_ms"]
        .as_u64()
        .ok_or_else(|| bad("changed_unix_ms"))?;
    let began = match value.get("began_unix_ms") {
        Some(Value::Null) => changed,
        other => other
            .and_then(Value::as_u64)
            .ok_or_else(|| bad("began_unix_ms"))?,
    };
    let some = |k: &str| or_null(k).map(|t| Some(t).filter(|t| !t.is_empty()));
    let (resume_command, needs) = (some("resume_command")?, some("needs")?);
    let too_long = value["resume_action"] == "shorten";
    let folder = Some(or_null("folder")?).filter(|f| !f.is_empty());
    // Decisions about directories or costs are made in the shell, where they are explained.
    let here = folder.is_some()
        && needs.is_none()
        && ["finished", "failed", "stopped", "damaged"].contains(&state.as_str());
    let resend = value["resend"].as_bool().ok_or_else(|| bad("resend"))?;
    let records = value["records"].as_u64().ok_or_else(|| bad("records"))?;
    let waiting = value["waiting"]
        .as_array()
        .ok_or_else(|| bad("waiting"))?
        .iter()
        .map(|w| {
            let text = |k: &str| w[k].as_str().map(str::to_string);
            let words = picture::aside(&text("text")?, &picture::names(&w["pictures"]), " ");
            Some((text("id")?, words, w["later"].as_bool()?))
        });
    let began = began.min(now());
    let fact = Fact {
        state,
        detail: or_null("detail")?,
        resume_command,
        too_long,
        needs,
        changed,
        began,
        asked: now(),
        folder,
        here,
        resend,
        records,
        live: false,
        beats: 0,
        away: value["away"].as_bool().ok_or_else(|| bad("away"))?,
        new_provider: some("new_provider")?,
        new_price: some("new_price")?,
        new_route: match &value["new_route"] {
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
        context: real::context(value)?,
        limit: match value.get("context_limit") {
            Some(Value::Null) => None,
            _ => Some(
                value["context_limit"]
                    .as_u64()
                    .ok_or_else(|| bad("context_limit"))?,
            ),
        },
    };
    let ask = match value.get("ask") {
        Some(v) if !v.is_null() => Some(real::parse_ask(v).map_err(|_| bad("ask"))?),
        _ => None,
    };
    Ok(Assignment {
        id: text("id")?,
        name: text("name")
            .ok()
            .filter(|n| !n.is_empty())
            .ok_or_else(|| bad("name"))?,
        role: text("role")?,
        route: value["route"].as_str().unwrap_or("").to_string(),
        subagent: value["subagent"].as_bool().ok_or_else(|| bad("subagent"))?,
        asked: picture::brief(&or_null("asked")?, &picture::names(&value["asked_with"])),
        answer: or_null("answer")?,
        began,
        fact,
        ask,
        all: None,
    })
}

/// Whether two states of a thread are the same.
fn same(left: &Fact, right: &Fact) -> bool {
    (&left.state, &left.detail, left.changed) == (&right.state, &right.detail, right.changed)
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
                files: crate::event::Files::Read,
                lead: self.subagent,
                timed: false,
            },
            Ev::Turn,
        ];
        if !self.answer.is_empty() {
            out.push(Ev::Text(self.answer.clone()));
        }
        if let Some(ask) = &self.ask {
            out.push(Ev::Ask(ask.clone()));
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

/// The name for an additional route to the same model, consisting of the model, the provider and
/// any non-default tier. Only lowercase letters, digits and hyphens are allowed, with a maximum
/// length of 40.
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

mod world;

#[cfg(test)]
mod tests;
