//! `skein ask`, `reply`, `retry` and `fork`: the commands that start work on a thread.
//!
//! The process forks. The child works in its own session, and the parent only follows its output, so closing
//! the terminal ends the output but not the work.

use crate::desk::{self, Place};
use crate::setup;
use crate::voice::{self, clean, header, note, one_line, say, Ending, TerminalOutput};
use crate::Given;
use serde_json::{json, Value};
use skein::config::{Billing, RouteConfig, SkeinConfig};
use skein::context::Context;
use skein::durability::random_hex;
use skein::engine::{execute, CancelBoundary, CrashStep, Extras, Go, ALREADY_ACCEPTED};
use skein::events::{self, plain, Reason};
use skein::exec::View;
use skein::follow::{self, Listener, News};
use skein::frame::Tail;
use skein::interrupt::{install_signal_handlers, is_cancelled};
use skein::journal::{
    self, Effect, Journal, Next, Outcome, Part, Record, Speaker, Thread, Watch, Why,
};
use skein::models::{plan_models, SavedModels, Service, Source};
use skein::money::BillingOutcome;
use skein::name::slug;
use skein::notes::{self, Note};
use skein::picture::{Picture, TOKENS};
use skein::role::{self, check_name, short};
use skein::spend::Spend;
use skein::subagents::{self, SubagentJob};
use skein::terms::{pin, Route, RunSettings, Subagent, TermChanges, Terms, UNPINNED};
use std::cell::{OnceCell, RefCell};
use std::fmt;
use std::fs::DirBuilder;
use std::fs::File;
use std::io::{Read, Write};
use std::os::fd::{AsRawFd, FromRawFd};
use std::os::unix::fs::DirBuilderExt;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// An error with its exit status and a suggested command.
#[derive(Debug)]
pub struct Fail {
    pub code: i32,
    pub error: String,
    pub hint: Option<String>,
}

impl Fail {
    pub fn failed(error: impl Into<String>) -> Self {
        Self {
            code: 1,
            error: error.into(),
            hint: None,
        }
    }

    /// Suggest a command. It must be complete, without placeholders for the user to fill in.
    pub fn hint(self, command: impl Into<String>) -> Self {
        Self {
            hint: Some(command.into()),
            ..self
        }
    }
}

impl Fail {
    /// Print the error that ends a command. A program can request it as JSON, so that it never has to interpret
    /// the text: `kind` is the code of the error (`events::code`), if it has one.
    pub fn report(&self) {
        if std::env::var(skein::ERRORS).as_deref() != Ok("json") {
            return eprintln!("{self}");
        }
        let (kind, error) = (events::code(&self.error), one_line(plain(&self.error)));
        eprintln!(
            "{}",
            json!({"skein_error": 1, "kind": kind, "error": error, "try": self.hint})
        );
    }
}

/// Usage and configuration errors. Nothing was sent.
impl From<String> for Fail {
    fn from(error: String) -> Self {
        Self {
            code: 2,
            error,
            hint: None,
        }
    }
}

impl From<&str> for Fail {
    fn from(error: &str) -> Self {
        error.to_string().into()
    }
}

impl fmt::Display for Fail {
    /// Printed on one line, whatever text it quotes. Only Skein itself may suggest a command.
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(
            f,
            "skein: {}",
            one_line(plain(&self.error)).replace("; try:", ", try:")
        )?;
        self.hint
            .as_ref()
            .map_or(Ok(()), |h| write!(f, "; try: {h}"))
    }
}

pub fn home() -> Result<PathBuf, String> {
    let home = std::env::var("HOME")
        .ok()
        .filter(|h| Path::new(h).is_absolute());
    Ok(PathBuf::from(home.ok_or("HOME is not set to a directory")?))
}

pub fn state_folder() -> Result<PathBuf, String> {
    Ok(home()?.join(".local/state/skein"))
}

// ---- requests ----

/// A request by the user.
#[derive(Default)]
struct Order {
    role: Option<String>,
    route: Option<String>,
    effort: Option<String>,
    /// An existing thread. If `None`, a new one is created.
    thread: Option<String>,
    /// The name for a new thread.
    name: Option<String>,
    /// The number of records in the thread when the request was made, used to detect duplicate requests.
    after: Option<u64>,
    /// The current directory, or the directory in which the thread is to continue.
    folder: PathBuf,
    /// Whether the thread is to continue in `folder` instead of its own directory.
    moves: bool,
    /// The message. If `None`, unfinished work is continued.
    say: Option<String>,
    by: Option<Speaker>,
    piped: Option<String>,
    pictures: Vec<Picture>,
    accept_unknown_cost: bool,
    detach: bool,
    /// Notices the application has already shown to the user: new providers and changed prices.
    told: Vec<String>,
    /// Set if this thread is a subagent, whose lead is waiting for it.
    job: Option<SubagentJob>,
    /// Subagents to run first, each given as a route or as a route and a task.
    with: Vec<String>,
}

/// Where the work takes place, and with which settings.
struct Plan {
    /// For a new thread, its newly created directory.
    place: Place,
    settled: RunSettings,
    /// The terms of the thread when the plan was made.
    seen: Option<Terms>,
    /// The number of records when the plan was made.
    after: u64,
    /// The same request was already recorded, so there is nothing to do.
    taken: bool,
    /// The provider, if it hasn't received this thread before but others have.
    new_provider: Option<String>,
    /// A description of the price change since the last request in this thread, if any.
    price_change: Option<String>,
    /// The context used by the thread, without the new message.
    context: Context,
}

/// Report a missing role. There may be no settings yet, or they may predate a built-in role.
fn missing_role_error(config: &Path, role: &str, here: &Path) -> Result<(), Fail> {
    check_name("role", role)?;
    if role::all(config, here).iter().any(|r| r == role) {
        return Ok(());
    }
    // `config` creates the `edit` role unless another role can already change files.
    let created_by_config = role == "edit" && !setup::may_change(config);
    let file = config.join("roles").join(format!("{role}.json"));
    let hint = if config.join("roles/look.json").exists() && !created_by_config {
        "skein role"
    } else {
        "skein config"
    };
    Err(Fail::from(format!(
        "role {role:?} doesn't exist yet: {} is missing",
        short(&file)
    ))
    .hint(hint))
}

/// Prepare a request. This changes nothing, except that it creates the directory of a new thread and removes
/// an incomplete record left by a crash.
fn plan(order: &Order) -> Result<Plan, Fail> {
    let job = order.job.as_ref();
    let subagent = job.map(|e| match (e.web || e.search, e.changes) {
        (true, _) => Subagent::Outside {
            web: e.web,
            search: e.search,
        },
        (_, true) => Subagent::Changes,
        (_, false) => Subagent::Reads,
    });
    let requested = TermChanges {
        route: order.route.as_deref(),
        effort: order.effort.as_deref(),
        here: order.moves,
        subagent,
    };
    let config = home()?.join(".config/skein");
    let say = order
        .say
        .as_deref()
        .map(|text| (text, order.piped.as_deref(), order.pictures.as_slice()));
    let Some(name) = &order.thread else {
        let role = order
            .role
            .as_deref()
            .unwrap_or_else(|| role::default_role(&config, &order.folder));
        missing_role_error(&config, role, &order.folder)?;
        let settled = Terms::first(&config, role, requested, &order.folder).map_err(|e| {
            // Another route may be usable. It could also cost money, so only suggest where to look.
            let all = if order.route.is_none() {
                choices(None, Some(role), None, false)
            } else {
                Ok(Vec::new())
            };
            let other = all.is_ok_and(|a| a.iter().any(|r| r["trouble"].is_null()));
            let list = if role == "look" {
                "skein model".to_string()
            } else {
                format!("skein model -r {role}")
            };
            if other {
                Fail::from(e).hint(list)
            } else {
                e.into()
            }
        })?;
        may_send(&config, role, order, &settled)?;
        let place = match (&order.name, order.after) {
            _ if job.is_some() => subagent_place(job)?,
            (Some(name), after) => named_thread(role, name, after.is_some())?,
            (None, _) => fresh_thread(role, &slug(order.say.as_deref().unwrap_or(""), 24))?,
        };
        // If the directory already existed, this is either a repeated request or a different thread. The
        // decision is made again by the process that holds the lock.
        let (t, _) = journal::read(&place.dir).unwrap_or((Thread::default(), Tail::Clean));
        let taken = t.has_taken(0, say).map_err(|_| taken_name(&place.name))?;
        let mut context = Context::default();
        context.take(&Record::Terms(settled.terms.clone()));
        return Ok(Plan {
            place,
            settled,
            seen: None,
            after: 0,
            taken,
            new_provider: None,
            price_change: None,
            context,
        });
    };
    let place = desk::find(name)?;
    if place.role.is_empty() {
        return Err(
            Fail::from("this thread has no role, so it can only be displayed")
                .hint(format!("skein show {}", place.typed())),
        );
    }
    if place.path.is_some() {
        return Err(
            Fail::from("this thread is outside Skein's thread directory")
                .hint(format!("skein fork {}", place.typed())),
        );
    }
    let refused = |error: String| with_hint(&place, error.into(), false);
    let (mut t, mut tail) = journal::read(&place.dir).map_err(refused)?;
    if matches!(tail, Tail::Torn { .. }) {
        journal::recover(&place.dir).map_err(refused)?;
        (t, tail) = journal::read(&place.dir).map_err(refused)?;
    }
    if let Tail::Corrupt { detail, .. } | Tail::Torn { detail, .. } = tail {
        return Err(refused(format!("the thread is damaged: {detail}")));
    }
    if t.role() != Some(&place.role) {
        return Err(refused(format!(
            "this thread uses role {:?}",
            t.role().unwrap_or("none")
        )));
    }
    let taken = match order.after {
        Some(after) => t.has_taken(after, say).map_err(refused)?,
        None => false,
    };
    // A subagent keeps its access, even when the user writes to it. A copy of a web subagent also continues
    // without file access.
    let stays = |t: &&Terms| t.outside() || subagents::lead(&place.dir).is_some();
    let subagent = t.terms().filter(stays).map(Subagent::of);
    let requested = TermChanges {
        subagent,
        ..requested
    };
    let settled =
        Terms::next(t.terms(), &config, &place.role, requested, &order.folder).map_err(|e| {
            // A project role can disappear when the branch changes. A copy can continue in the user role it
            // inherited from.
            match t
                .terms()
                .and_then(|t| Some((t.origin.as_ref()?, Path::new(&t.folder))))
            {
                Some((o, folder)) if !role::all(&config, folder).contains(&place.role) => {
                    Fail::from(e).hint(format!("skein fork -r {} {}", o.like, place.typed()))
                }
                _ => refused(e),
            }
        })?;
    may_send(&config, &place.role, order, &settled)?;
    let new_provider = new_provider(&t, &settled.terms.route);
    let price_change = new_price(&t, &settled.cfg.route);
    // The application must have shown new providers and changed prices before anything is sent. The command
    // line prints them instead.
    let not_shown = |what: &&String| order.after.is_some() && !taken && !order.told.contains(what);
    if let Some(what) = price_change.as_ref().filter(not_shown) {
        return Err(format!("{what}; nothing was sent").into());
    }
    if let Some(who) = new_provider.as_ref().filter(not_shown) {
        return Err(
            format!("{who} hasn't received this thread before and would be sent all of it; nothing was sent").into()
        );
    }
    let context = Context::of(&t);
    Ok(Plan {
        settled,
        seen: t.terms().cloned(),
        after: t.records.len() as u64,
        place,
        taken,
        new_provider,
        price_change,
        context,
    })
}

/// Check the subagents named with `-w` before anything is recorded, instead of having each of them fail
/// separately.
fn may_send(config: &Path, role: &str, order: &Order, settled: &RunSettings) -> Result<(), Fail> {
    if order.with.is_empty() {
        return Ok(());
    }
    if order.with.len() > subagents::MAX_SUBAGENTS {
        return Err(format!("-w can be given at most {} times", subagents::MAX_SUBAGENTS).into());
    }
    if settled.cfg.view.is_none() || settled.cfg.subagent {
        return Err(match settled.cfg.subagent {
            true => "subagents can't start other subagents".to_string(),
            false => {
                format!(
                    "subagents started with -w read files, but role {role:?} has no file access"
                )
            }
        }
        .into());
    }
    let all = role::routes(config, role, Path::new(&settled.terms.folder))?;
    let named: Vec<_> = order.with.iter().map(|w| subagents::named(w)).collect();
    if !order.pictures.is_empty() && named.iter().any(|(_, task)| task.is_none()) {
        return Err(
            "subagents don't receive images; give each one its own task (-w ROUTE:TASK)".into(),
        );
    }
    match named
        .iter()
        .map(|n| n.0)
        .find(|m| !all.iter().any(|r| r == m))
    {
        Some(m) => Err(format!(
            "role {role:?} doesn't allow route {m:?}; allowed routes: {}",
            all.join(", ")
        )
        .into()),
        None => Ok(()),
    }
}

/// The new provider, if the thread was sent to other providers but never to this one.
pub fn new_provider(t: &Thread, new: &Route) -> Option<String> {
    let (mut route, mut sent, mut knows) = (None, false, Vec::new());
    for r in &t.records {
        match r {
            Record::Terms(t) => route = Some(&t.route),
            Record::Intent {
                effect: Effect::Model(m),
                ..
            } => {
                sent = true;
                if m.base_url == new.base_url {
                    knows.push(route.map_or(&[][..], |r| &r.providers));
                }
            }
            _ => {}
        }
    }
    // If a route names no provider, only earlier routes to the same host that named none count as the same
    // recipient.
    let known = match new.providers.as_slice() {
        [] => knows.iter().any(|k| k.is_empty()),
        named => named.iter().all(|p| knows.iter().any(|k| k.contains(p))),
    };
    (sent && !known).then(|| new.provider())
}

/// Describe a price change since this model was last used in the thread. Prices of earlier requests remain as
/// recorded.
pub fn new_price(t: &Thread, new: &RouteConfig) -> Option<String> {
    let now = new.price.as_ref()?;
    let was = t.records.iter().rev().find_map(|r| match r {
        Record::Intent {
            effect: Effect::Model(m),
            ..
        } if m.base_url == new.base_url
            && m.params["model"] == new.model
            && m.params["provider"]["only"].as_array().map_or(0, Vec::len)
                == new.provider_only.len()
            && new
                .provider_only
                .iter()
                .enumerate()
                .all(|(i, p)| m.params["provider"]["only"][i] == **p) =>
        {
            m.price.as_ref()
        }
        _ => None,
    })?;
    let differs = !was.costs_the_same(now);
    differs.then(|| {
        format!(
            "the price has changed since the last request here, from {} to {}",
            was.amounts(),
            now.amounts()
        )
    })
}

// ---- creating threads ----

fn taken_name(name: &str) -> Fail {
    Fail::from(format!("thread {name} already exists")).hint(format!("skein show {name}"))
}

/// Create the directory of a thread. Also returns whether it is new.
fn make_folder(role: &str, name: &str) -> Result<(Place, bool), Fail> {
    check_name("role", role)?;
    check_name("name", name)?;
    let threads = state_folder()?.join("threads").join(role);
    DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(&threads)
        .map_err(|e| format!("create {}: {e}", threads.display()))?;
    let dir = threads.join(name);
    let new = match DirBuilder::new().mode(0o700).create(&dir) {
        Ok(()) => true,
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => false,
        Err(e) => return Err(format!("create {}: {e}", dir.display()).into()),
    };
    Ok((
        Place {
            role: role.to_string(),
            name: name.to_string(),
            dir,
            path: None,
        },
        new,
    ))
}

/// The directory of a subagent, inside that of its lead.
fn subagent_place(job: Option<&SubagentJob>) -> Result<Place, Fail> {
    let e = job.ok_or("this subagent has no lead")?;
    check_name("name", &e.name)?;
    let dir = subagents::place(&e.lead, &e.name);
    let made = DirBuilder::new().recursive(true).mode(0o700).create(&dir);
    made.map_err(|e| format!("create {}: {e}", dir.display()))?;
    Ok(Place {
        role: e.role.clone(),
        name: subagents::qualified_name(&dir),
        dir,
        path: None,
    })
}

/// Create a thread with a name chosen by the user. With `again`, the application may be repeating a request,
/// so the thread can already exist.
fn named_thread(role: &str, name: &str, again: bool) -> Result<Place, Fail> {
    if !again && desk::places()?.iter().any(|p| p.name == name) {
        return Err(taken_name(name));
    }
    Ok(make_folder(role, name)?.0)
}

/// Create a thread with a derived name, adding a number if it is already in use.
fn fresh_thread(role: &str, base: &str) -> Result<Place, Fail> {
    let base = &base[..base.len().min(34)];
    let all = desk::places()?;
    for n in 1.. {
        let name = if n == 1 {
            base.to_string()
        } else {
            format!("{base}-{n}")
        };
        if !all.iter().any(|p| p.name == name) {
            if let (place, true) = make_folder(role, &name)? {
                return Ok(place);
            }
        }
    }
    unreachable!("the range of numbers is unbounded")
}

// ---- working ----

/// Do the work in this process, including messages that arrive in the meantime. `ready` is called once, when
/// the message has been recorded or work has resumed.
fn run_turns(
    p: Plan,
    order: &Order,
    on_record: impl FnMut(&Record) + 'static,
    ready: impl FnOnce() + 'static,
) -> Result<(), Fail> {
    let place = p.place.clone();
    let mut live = OnceCell::new();
    let mut more = run_turn(p, order, &live, on_record, ready)?;
    while more && !is_cancelled() {
        if notes::waiting(&place.dir, None).is_empty() {
            // Check for messages again after releasing the lock: a sender that saw a worker relies on it.
            drop(live.take());
            if notes::waiting(&place.dir, None).is_empty() {
                break;
            }
        }
        more = match start_queued_turn(&place, &live) {
            // The pending work was already recorded. A new message can still have arrived.
            Err(f) if f.error == skein::engine::NOTHING => true,
            Err(f) if !notes::waiting(&place.dir, None).is_empty() => {
                // No process is following the output here, so record in the thread why the message was not
                // sent.
                let detail = f.error;
                let _ = Journal::open_existing(&place.dir, Some(&place.role)).and_then(|mut j| {
                    j.anchor(&state_folder()?.join("anchors"))?;
                    // If the turn had started, its result has already been recorded.
                    if j.thread().next() == Next::Wait {
                        j.append(Record::End {
                            why: Why::Failed,
                            detail,
                        })?;
                    }
                    Ok(())
                });
                false
            }
            other => other.unwrap_or(false),
        };
    }
    Ok(())
}

/// Start a separate turn for a waiting message. Settings, sign-in and consent are checked again.
fn start_queued_turn(place: &Place, live: &OnceCell<Arc<File>>) -> Result<bool, Fail> {
    let order = Order {
        thread: Some(place.called()?),
        ..Order::default()
    };
    let p = plan(&order)?;
    if let Some(who) = &p.new_provider {
        return Err(
            format!("{who} hasn't received this thread before and would be sent all of it; nothing was sent").into()
        );
    }
    if let Some(what) = &p.price_change {
        return Err(format!("{what}; nothing was sent").into());
    }
    run_turn(p, &order, live, |_| {}, || {})
}

/// Run one turn. Returns `false` if the same request was already carried out.
fn run_turn(
    mut p: Plan,
    order: &Order,
    live: &OnceCell<Arc<File>>,
    mut hear: impl FnMut(&Record) + 'static,
    ready: impl FnOnce() + 'static,
) -> Result<bool, Fail> {
    reject_private_input(p.settled.cfg.pages.is_some(), order)?;
    if let Some(e) = &order.job {
        // A subagent is limited to what remains of its lead's limits.
        let limits = p.settled.cfg.limits.get_or_insert_default();
        limits.max_requests = limits.max_requests.min(e.requests);
        limits.max_wall_seconds = limits.max_wall_seconds.min(e.seconds);
        limits.max_searches = e.searches;
        if let Some(view) = &mut p.settled.cfg.view {
            view.held = true;
        }
    }
    let Place { role, dir, .. } = &p.place;
    let go = order.say.as_deref().map_or(Go::Resend, Go::Say);
    let began = Rc::new(RefCell::new(Some(ready)));
    let (first, speaks) = (Rc::clone(&began), order.say.is_some());
    let watch: Watch = Box::new(move |r| {
        let aside = match r {
            Record::Say { note, .. } => speaks && note.is_some(),
            r => matches!(r, Record::Open { .. } | Record::Terms(_)),
        };
        if !aside {
            if let Some(ready) = first.borrow_mut().take() {
                ready();
            }
        }
        hear(r);
    });
    // One directory for all threads, which allows duplicates to be detected.
    let anchors = state_folder()?.join("anchors");
    let extras = Extras {
        anchors: Some(&anchors),
        role: Some(role),
        accept_unknown_cost: order.accept_unknown_cost,
        watch: Some(watch),
        terms: Some((p.settled.terms, p.seen)),
        by: order.by,
        piped: order.piped.clone(),
        pictures: order.pictures.clone(),
        after: order.after.or(order.thread.is_none().then_some(0)),
        live: Some(live),
        with: order.with.clone(),
        offers: order.job.as_ref().map_or(Vec::new(), |e| e.offers.clone()),
    };
    let op = random_hex()?;
    let found = if p.taken {
        Ok(())
    } else {
        setup::find_files(&p.settled.cfg)
    };
    let done = found.and_then(|()| {
        execute(
            &p.settled.cfg,
            &op,
            go,
            Some(dir),
            CrashStep::None,
            CancelBoundary::None,
            extras,
        )
    });
    let begun = began.borrow().is_none();
    match done {
        Ok(_) => Ok(true),
        Err(e) if e == ALREADY_ACCEPTED => {
            if let Some(ready) = began.borrow_mut().take() {
                ready();
            }
            Ok(false)
        }
        Err(error) if !dir.join(journal::FILE).is_file() => {
            // Nothing was recorded, so there is nothing to continue.
            let _ = std::fs::remove_dir(dir);
            Err(error.into())
        }
        Err(error) => Err(with_hint(
            &p.place,
            Fail {
                code: if begun { 1 } else { 2 },
                error,
                hint: None,
            },
            begun,
        )),
    }
}

/// Hand the work over to a child process that outlives this one. Returns once the message has been recorded.
///
/// The child continues without `exec`. This is safe because no thread has been started before this point and
/// Skein uses only the C library, no system frameworks. The child acquires its own locks: the lock that
/// identifies the worker is not inherited, and must identify the child.
fn detach_work(p: Plan, order: &Order) -> Result<(), Fail> {
    let os_error = |what: &str| Fail::from(format!("{what}: {}", std::io::Error::last_os_error()));
    #[cfg(target_os = "macos")]
    {
        extern "C" {
            fn pthread_is_threaded_np() -> libc::c_int;
        }
        debug_assert_eq!(
            unsafe { pthread_is_threaded_np() },
            0,
            "a thread was started before the fork"
        );
    }
    let mut ends = [0; 2];
    if unsafe { libc::pipe(ends.as_mut_ptr()) } != 0 {
        return Err(os_error("start the work"));
    }
    let (mut hears, tells) = unsafe { (File::from_raw_fd(ends[0]), File::from_raw_fd(ends[1])) };
    // Flush buffers, which would otherwise be written by both processes.
    let _ = std::io::stdout().flush();
    match unsafe { libc::fork() } {
        -1 => Err(os_error("start the work")),
        0 => {
            drop(hears);
            // Control must never return from here into the parent's code.
            let code = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                let done = detach(&tells).and_then(|()| {
                    let mut ready = tells.try_clone().map_err(|e| Fail::from(e.to_string()))?;
                    unsafe { libc::fcntl(ready.as_raw_fd(), libc::F_SETFD, libc::FD_CLOEXEC) };
                    run_turns(p, order, |_| {}, move || drop(ready.write_all(b"+")))
                });
                if let Err(f) = &done {
                    // If the message had already been recorded, the parent no longer reads this.
                    let _ = (&tells).write_all(
                        format!(
                            "{}\n{}\n{}",
                            f.code,
                            one_line(&f.error),
                            f.hint.as_deref().unwrap_or("")
                        )
                        .as_bytes(),
                    );
                }
                done.map_or_else(|f| f.code, |()| 0)
            }));
            unsafe { libc::_exit(code.unwrap_or(101)) }
        }
        _ => {
            drop(tells);
            let mut first = [0];
            if matches!(hears.read(&mut first), Ok(1)) && first == *b"+" {
                return Ok(());
            }
            let mut rest = String::new();
            let _ = hears.read_to_string(&mut rest);
            let all = format!("{}{rest}", first[0] as char);
            let mut lines = all.lines();
            let (Some(code), Some(error)) =
                (lines.next().and_then(|c| c.parse().ok()), lines.next())
            else {
                return Err(
                    Fail::failed("the worker exited before reporting a result").hint("skein list")
                );
            };
            let hint = lines.next().filter(|h| !h.is_empty()).map(str::to_string);
            Err(Fail {
                code,
                error: error.to_string(),
                hint,
            })
        }
    }
}

/// Start a new session, so that closing the terminal doesn't end the work, and close all inherited file
/// descriptors, so that a program reading the command's output sees end-of-file.
fn detach(tells: &File) -> Result<(), Fail> {
    // Skein itself has only `tells` open here. All other descriptors were inherited.
    let open: Vec<i32> = std::fs::read_dir("/dev/fd")
        .map_err(|e| format!("/dev/fd: {e}"))?
        .filter_map(|e| e.ok()?.file_name().to_str()?.parse().ok())
        .collect();
    for fd in open
        .into_iter()
        .filter(|&fd| fd > 2 && fd != tells.as_raw_fd())
    {
        unsafe { libc::close(fd) };
    }
    let null = File::options()
        .read(true)
        .write(true)
        .open("/dev/null")
        .map_err(|e| format!("/dev/null: {e}"))?;
    let done = unsafe {
        libc::fcntl(tells.as_raw_fd(), libc::F_SETFD, libc::FD_CLOEXEC);
        libc::setsid() >= 0
            && (0..3).all(|fd| libc::dup2(null.as_raw_fd(), fd) >= 0)
            && libc::chdir(c"/".as_ptr()) == 0
    };
    if !done {
        return Err(format!("start the work: {}", std::io::Error::last_os_error()).into());
    }
    install_signal_handlers();
    Ok(())
}

/// Follows the output and forwards Ctrl-C to the worker.
struct OutputFollower {
    voice: TerminalOutput,
    dir: PathBuf,
    asked: bool,
}

impl Listener for OutputFollower {
    fn receive(&mut self, _: &Thread, news: News) -> Result<(), String> {
        match news {
            News::Event { event, .. } => self.voice.event(&event),
            News::Partial { text, .. } => self.voice.partial(text),
            News::State {
                working: Err(e), ..
            }
            | News::State { tail: Err(e), .. } => return Err(e),
            News::State { .. } => {}
        }
        Ok(())
    }

    fn before_wait(&mut self) -> bool {
        if is_cancelled() && !self.asked {
            self.asked = true;
            if let Err(e) = follow::ask_to_stop(&self.dir) {
                eprintln!("{}", Fail::failed(e));
            }
        }
        true
    }
}

// ---- failures and suggested commands ----

/// How a thread can continue in its current state without a new message.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Resume {
    Retry {
        /// The engine refuses to continue until the user accepts unknown costs (`Spend::may_send_request`).
        accept_unknown_cost: bool,
    },
    /// The context is full. Retrying would fail for the same reason.
    Shorten,
}

impl Resume {
    pub fn name(self) -> &'static str {
        match self {
            Self::Retry { .. } => "retry",
            Self::Shorten => "shorten",
        }
    }

    pub fn command(self, place: &Place) -> String {
        let flag = if self
            == (Self::Retry {
                accept_unknown_cost: true,
            }) {
            " --accept-unknown-cost"
        } else {
            ""
        };
        format!("skein {}{flag} {}", self.name(), place.typed())
    }
}

/// Whether the estimated cost has reached the stop line of the role, so that no request can be sent until it is
/// raised. As in the engine, this applies only while the thread uses a metered route, for which `spent` is known.
fn is_at_stop_line(place: &Place, t: &Thread, spent: &Spend) -> bool {
    let stop = || {
        let (config, terms) = (home().ok()?.join(".config/skein"), t.terms()?);
        let role = role::open(&config, &place.role, Path::new(&terms.folder)).ok()?;
        spent.is_at_stop_line(&role.parts().2).ok()
    };
    stop() == Some(true)
}

pub fn resume(place: &Place, t: &Thread, tail: &Result<Tail, String>) -> Option<Resume> {
    let last = t
        .records
        .iter()
        .rev()
        .find(|r| !matches!(r, Record::Terms(_) | Record::Shortened { .. }));
    let is_limited = matches!(
        last,
        Some(Record::End {
            why: Why::Limit,
            ..
        })
    );
    // Read only if needed, because this includes the journals of all subagents.
    let spent = OnceCell::new();
    let spent = || {
        let read = || {
            t.terms()
                .filter(|t| t.route.spends_money())
                .and_then(|_| Spend::of_all(t, &place.dir).ok())
        };
        spent.get_or_init(read).as_ref()
    };
    if !matches!(tail, Ok(Tail::Clean | Tail::Torn { .. }))
        || (t.next() == Next::Wait && notes::waiting(&place.dir, Some(t)).is_empty())
        || (is_limited && spent().is_some_and(|spent| is_at_stop_line(place, t, spent)))
        || place.path.is_some()
    {
        return None;
    }
    let context = Context::of(t);
    let limit = home()
        .ok()
        .and_then(|h| role::context_limit(&h.join(".config/skein"), &t.terms()?.route.name));
    let refused = t.records.iter().rev().find_map(|r| match r {
        Record::Receipt {
            outcome: Outcome::Model(m),
            ..
        } => Some(matches!(m.http_status, Some(400 | 413))),
        _ => None,
    });
    let too_much = context.part(limit).is_some_and(|p| p > 1.0)
        || (refused == Some(true) && context.is_nearly_full(limit));
    if too_much && t.next() != Next::Wait && context.can_be_shortened() {
        return Some(Resume::Shorten);
    }
    // Threads from older versions may contain no terms. They need a directory first.
    t.terms()?;
    let accept_unknown_cost = spent().is_some_and(|spent| spent.estimate() == Ok(None));
    Some(Resume::Retry {
        accept_unknown_cost,
    })
}

/// Add a suggested command to a failure. `begun`: the turn was recorded, so the suggestion is based on the
/// thread and not on the error, which can contain text from a provider.
pub fn with_hint(place: &Place, f: Fail, begun: bool) -> Fail {
    let name = place.typed();
    if !begun && (f.error == journal::COPY || events::code(&f.error) == Some("live_not_writable")) {
        // Files that are shared with a copy can't be written, but the thread can be copied.
        return f.hint(format!("skein fork {name}"));
    }
    if journal::in_use(&place.dir) == Ok(true) {
        return f.hint(format!("skein show -f {name}"));
    }
    let (t, tail) = match journal::read(&place.dir) {
        Ok((t, tail)) => (t, Ok(tail)),
        Err(e) => (Thread::default(), Err(e)),
    };
    if !matches!(tail, Ok(Tail::Clean | Tail::Torn { .. })) {
        return f.hint(format!("skein show {name}"));
    }
    if !begun {
        return f;
    }
    // A request without an answer may still be billed, unless the provider reported otherwise.
    let last = t.records.iter().rev().find_map(|r| match r {
        Record::Receipt {
            outcome: Outcome::Model(m),
            ..
        } => Some(matches!(m.billing, BillingOutcome::VerifiedZero { .. })),
        // There was no response at all.
        Record::Intent {
            effect: Effect::Model(_),
            ..
        } => Some(false),
        _ => None,
    });
    let free = last == Some(true);
    let route = t
        .terms()
        .map(|t| &t.route)
        .filter(|_| t.last_call_unanswered() && !free);
    let billing_note = match route {
        Some(r) if r.spends_money() => ", may be billed",
        Some(r) if r.billing == Billing::Subscription => ", may count on your plan",
        _ => "",
    };
    let error = plain(&f.error).trim_start_matches("the provider rejected the request, ");
    Fail {
        error: format!("{error}{billing_note}"),
        hint: resume(place, &t, &tail).map(|r| r.command(place)),
        ..f
    }
}

/// Report the result of a turn to the user who waited for it.
pub fn report_result(place: &Place, ending: &Ending) -> Result<i32, Fail> {
    let error = match ending {
        Ending::Finished => return Ok(0),
        Ending::Stopped(Reason::Owner, _) => "stopped",
        Ending::Failed(why) | Ending::Stopped(_, why) => why,
    };
    Err(with_hint(
        place,
        Fail {
            code: ending.code(),
            ..Fail::failed(error)
        },
        true,
    ))
}

// ---- commands ----

const MAX_PIPED_BYTES: u64 = 1024 * 1024;

/// Read piped or redirected standard input. Returns `None` for a terminal or empty input.
fn piped() -> Result<Option<String>, Fail> {
    let kind = unsafe {
        let mut s: libc::stat = std::mem::zeroed();
        if libc::fstat(0, &mut s) != 0 {
            0
        } else {
            s.st_mode & libc::S_IFMT
        }
    };
    if ![libc::S_IFIFO, libc::S_IFREG, libc::S_IFSOCK].contains(&kind) {
        return Ok(None);
    }
    let mut p = libc::pollfd {
        fd: 0,
        events: libc::POLLIN,
        revents: 0,
    };
    if unsafe { libc::poll(&mut p, 1, 3000) } == 0 {
        note("waiting for standard input; if there is none, add </dev/null");
    }
    let mut raw = Vec::new();
    std::io::stdin()
        .take(MAX_PIPED_BYTES + 1)
        .read_to_end(&mut raw)
        .map_err(|e| format!("standard input: {e}"))?;
    if raw.len() as u64 > MAX_PIPED_BYTES {
        return Err("standard input is larger than 1 MiB; save it to a file in the directory and ask about that".into());
    }
    let text = String::from_utf8(raw).map_err(|_| "standard input is not valid UTF-8 text")?;
    Ok(Some(text).filter(|t| !t.trim().is_empty()))
}

/// Parse the options shared by all commands that start work.
fn order(g: &Given) -> Result<Order, Fail> {
    let after = g
        .value("--after")
        .map(|n| {
            n.parse()
                .map_err(|_| format!("--after requires a record number, not {n:?}"))
        })
        .transpose()?;
    let folder = match g.value("-C") {
        Some(dir) => PathBuf::from(dir),
        None => std::env::current_dir().map_err(|e| format!("current directory: {e}"))?,
    };
    Ok(Order {
        role: g.value("-r").map(str::to_string),
        route: g.value("-m").map(str::to_string),
        effort: g.value("-e").map(str::to_string),
        name: g.value("-n").map(str::to_string),
        after,
        folder,
        moves: g.value("-C").is_some(),
        accept_unknown_cost: g.has("--accept-unknown-cost"),
        detach: g.has("-d"),
        told: g.all("--told").to_vec(),
        with: g.all("-w").to_vec(),
        pictures: g
            .all("-p")
            .iter()
            .map(|p| Picture::read(Path::new(p)))
            .collect::<Result<_, _>>()?,
        ..Order::default()
    })
}

fn add_message(g: &Given, question: &str, order: &mut Order) -> Result<(), Fail> {
    if question == "-" {
        order.say = Some(piped()?.ok_or("standard input doesn't contain a question")?);
        order.by = Some(if g.has("--typed") {
            Speaker::Owner
        } else {
            Speaker::Piped
        });
    } else if g.has("--typed") {
        return Err("--typed requires -".into());
    } else if question.trim().is_empty() {
        return Err("the question is empty".into());
    } else {
        (order.say, order.by, order.piped) =
            (Some(question.to_string()), Some(Speaker::Owner), piped()?);
    }
    Ok(())
}

pub fn ask(g: &Given) -> Result<i32, Fail> {
    let mut order = order(g)?;
    if order.after.is_some_and(|n| n > 0) || (order.after.is_some() && order.name.is_none()) {
        return Err("for a new thread, --after requires -n and the value 0".into());
    }
    add_message(g, &g.operands[0], &mut order)?;
    begin(&order)
}

pub fn reply(g: &Given) -> Result<i32, Fail> {
    let mut order = Order {
        thread: Some(g.operands[0].clone()),
        ..order(g)?
    };
    add_message(g, &g.operands[1], &mut order)?;
    let until = Instant::now() + Duration::from_secs(2);
    loop {
        if let Some(code) = queue_message(&order, g.has("--later"))? {
            return Ok(code);
        }
        match begin(&order) {
            // A worker holds its lock slightly longer than it reads messages. Nothing has been recorded or
            // sent at that point, so trying again is safe.
            Err(f) if f.error == journal::OTHER_WRITER && Instant::now() < until => {
                std::thread::sleep(Duration::from_millis(20))
            }
            done => return done,
        }
    }
}

/// Subagents with web access receive the user's message, but nothing that comes from files or programs.
fn reject_private_input(outside: bool, order: &Order) -> Result<(), Fail> {
    if outside && order.job.is_none() && (order.piped.is_some() || !order.pictures.is_empty()) {
        return Err("this subagent has web access, so it accepts only text messages, not images or piped input".into());
    }
    Ok(())
}

/// Queue a message for a thread that is working. Returns `None` if it isn't, so that the message is handled
/// as an ordinary reply.
fn queue_message(order: &Order, later: bool) -> Result<Option<i32>, Fail> {
    let (Some(name), Some(text)) = (&order.thread, &order.say) else {
        return Ok(None);
    };
    let place = desk::find(name)?;
    // If this can't be determined, the ordinary reply reports the reason.
    if place.path.is_some() || !follow::reads_notes(&place.dir) {
        return Ok(None);
    }
    let (t, _) = journal::read(&place.dir)?;
    reject_private_input(t.terms().is_some_and(Terms::outside), order)?;
    let same = |s: &str, p: &Option<String>, seen: &[Picture]| {
        s == text && *p == order.piped && *seen == *order.pictures
    };
    // The application may send the same request twice. It is counted once.
    let again = order.after.is_some_and(|n| {
        t.has_said(n, (text, order.piped.as_deref(), &order.pictures))
            || notes::waiting(&place.dir, None)
                .iter()
                .any(|w| w.after == Some(n) && same(&w.text, &w.piped, &w.pictures))
    });
    let more =
        order.route.is_some() || order.effort.is_some() || order.moves || order.accept_unknown_cost;
    if !again && (more || !order.with.is_empty()) {
        let what = "this thread is working; -m, -e, -w, -C and --accept-unknown-cost can be used once it is done";
        return Err(Fail::from(what).hint(format!("skein show -f {}", place.typed())));
    }
    let mut left = None;
    if !again {
        let (text, piped, pictures) = (text.clone(), order.piped.clone(), order.pictures.clone());
        let words = Note {
            id: String::new(),
            text,
            later,
            by: order.by,
            piped,
            pictures,
            after: order.after,
        };
        let id = notes::leave(&place.dir, &words)?;
        // If the worker has ended in the meantime, the message may not have been read.
        if !follow::reads_notes(&place.dir) && notes::take_back(&place.dir, &id)? {
            return Ok(None);
        }
        left = Some(id);
    }
    if order.detach {
        return say(&format!("{}\n", place.called()?))
            .map(|()| Some(0))
            .map_err(Fail::from);
    }
    let when = if later {
        "when it is done"
    } else {
        "before its next step"
    };
    note(&format!(
        "{} is working and will read this {when}",
        place.name
    ));
    install_signal_handlers();
    let mut window = OutputFollower {
        voice: TerminalOutput::new(None, &place.name),
        dir: place.dir.clone(),
        asked: false,
    };
    follow::follow(&place.dir, t.records.len() as u64, true, &mut window)?;
    let code = window
        .voice
        .ending
        .as_ref()
        .map_or(Ok(0), |e| report_result(&place, e))?;
    // A subagent ends after answering its lead and doesn't start another turn.
    if notes::waiting(&place.dir, None)
        .iter()
        .any(|w| Some(&w.id) == left.as_ref())
    {
        let hint = format!("skein retry {}", place.typed());
        return Err(Fail::failed(
            "the thread finished before reading this message, which is still queued",
        )
        .hint(hint));
    }
    Ok(Some(code))
}

/// Withdraw the last unread message and print it with its piped input.
pub fn unsend(g: &Given) -> Result<i32, Fail> {
    let place = desk::find(&g.operands[0])?;
    // Messages that a crashed worker had taken are queued again, if the thread is idle.
    if !follow::at_work(&place.dir)? {
        let (_held, j) = lock_thread(&place)?;
        notes::recover(&place.dir, j.thread())?;
    }
    let mut all = notes::waiting(&place.dir, None);
    all.retain(|n| g.value("--note").is_none_or(|id| n.id == id));
    match all.pop() {
        Some(n) if notes::take_back(&place.dir, &n.id)? => {
            if !n.pictures.is_empty() {
                let names: Vec<&str> = n.pictures.iter().map(|p| p.name.as_str()).collect();
                note(&format!("attachments were not kept: {}", names.join(", ")));
            }
            let piped = n.piped.map_or(String::new(), |p| {
                format!("\n{}\n", p.trim_end_matches('\n'))
            });
            say(&format!("{}\n{piped}", n.text))
                .map(|()| 0)
                .map_err(Fail::from)
        }
        _ => Err("there are no unread messages".into()),
    }
}

/// The main function of a subagent process. The lead reads the result from the subagent's journal; only a failure
/// to start is reported here. The subagent ends when its lead does.
pub fn help() -> Result<i32, Fail> {
    install_signal_handlers();
    let mut raw = Vec::new();
    std::io::stdin()
        .read_to_end(&mut raw)
        .map_err(|e| format!("standard input: {e}"))?;
    let job: SubagentJob =
        serde_json::from_slice(&raw).map_err(|e| {
            // The program can be replaced while a lead is working.
            format!(
                "this subagent was started by a different version of Skein; it can be started again after the user's \
                 next message ({e})"
            )
        })?;
    follow::end_with(job.pid)?;
    let (lead, _) = journal::read(&job.lead)?;
    let sender = lead.terms().ok_or("the lead has no recorded permissions")?;
    let dir = subagents::place(&job.lead, &job.name);
    let is_new = !dir.join(journal::FILE).is_file();
    let order = Order {
        thread: (!is_new).then(|| format!("{}:{}", job.role, subagents::qualified_name(&dir))),
        role: Some(job.role.clone()),
        route: job.route.clone(),
        effort: job.effort.clone(),
        folder: PathBuf::from(&sender.folder),
        say: Some(job.task.clone()),
        by: Some(Speaker::Lead),
        piped: job.given.clone(),
        accept_unknown_cost: job.accept_unknown_cost,
        job: Some(job),
        ..Order::default()
    };
    let p = plan(&order)?;
    // A subagent never gets more access than its lead, even if the settings have changed.
    let own = &p.settled.terms;
    if own.reads.iter().any(|r| !sender.reads.contains(r))
        || own.writes.iter().any(|w| !sender.writes.contains(w))
    {
        return Err("the role now allows more access than the lead has".into());
    }
    if let Some(who) = &p.new_provider {
        return Err(format!(
            "{who} hasn't received this subagent's thread before; nothing was sent"
        )
        .into());
    }
    if let Some(what) = &p.price_change {
        return Err(format!(
            "{what}; nothing was sent, and only the user can continue this subagent"
        )
        .into());
    }
    // Messages queued for later remain queued. Handling them here would delay the lead and replace the answer
    // it is waiting for.
    run_turn(p, &order, &OnceCell::new(), |_| {}, || {}).map(|_| 0)
}

pub fn retry(g: &Given) -> Result<i32, Fail> {
    begin(&Order {
        thread: Some(g.operands[0].clone()),
        ..order(g)?
    })
}

fn begin(order: &Order) -> Result<i32, Fail> {
    let p = plan(order)?;
    let (settled, place, new_provider) =
        (p.settled.clone(), p.place.clone(), p.new_provider.clone());
    if p.taken {
        // The request was already carried out.
        return say(&format!("{}\n", place.called()?))
            .map(|()| 0)
            .map_err(Fail::from);
    }
    let began = Instant::now();
    let price_change = p.price_change.clone();
    let warned = new_provider.is_some() || price_change.is_some();
    let mut context = p.context;
    context.add(
        order.say.as_ref().map_or(0, String::len) + order.piped.as_ref().map_or(0, String::len),
    );
    context.estimated += order.pictures.len() as u64 * TOKENS;
    let limit = settled.cfg.route.context_tokens;
    let mut voice = TerminalOutput::new(limit, &place.name);
    voice.warn_about_context(context);
    let say_header = {
        let place = place.clone();
        move || {
            note(&header(&place.role, &settled.terms, &place.name));
            if settled.prompt_changed {
                note(&format!(
                    "  the prompt of role {} has changed; this thread keeps its original prompt",
                    place.role
                ));
            }
            if let Some(who) = &new_provider {
                note(&format!(
                    "  {} hasn't received this thread before and is sent all of it",
                    one_line(who)
                ));
            }
            if let Some(what) = &price_change {
                note(&format!("  {what}"));
            }
        }
    };
    let settled = p.settled.clone();
    if !order.detach {
        // From here on, Ctrl-C applies to the work, even if it arrives before the work has started.
        install_signal_handlers();
    }
    let after = p.after;
    // Otherwise the name is printed once the thread exists.
    if warned {
        say_header();
    }
    detach_work(p, order)?;
    if order.detach {
        return say(&format!("{}\n", place.called()?))
            .map(|()| 0)
            .map_err(Fail::from);
    }
    if !warned {
        say_header();
    }
    let mut window = OutputFollower {
        voice,
        dir: place.dir.clone(),
        asked: false,
    };
    let followed = follow::follow(&place.dir, after, true, &mut window);
    let watch = format!("skein show -f {}", place.typed());
    let done = match (followed, &window.voice.ending) {
        (Err(e), _) => {
            Err(Fail::failed(format!("{e}; the thread may still be working")).hint(watch))
        }
        (Ok(()), Some(ending)) => report_result(&place, ending),
        (Ok(()), None) => {
            Err(Fail::failed("the output was closed; the thread continues to work").hint(watch))
        }
    };
    let voice = window.voice;

    // If nothing was started, there is no cost to report.
    if let Ok((t, _)) = journal::read(&place.dir) {
        let spend = Spend::of_all(&t, &place.dir).ok();
        // The cost shown is that of the thread and its subagents. The spending threshold also includes the
        // lead.
        let own = if subagents::lead(&place.dir).is_some() {
            Spend::of(&t).ok()
        } else {
            spend
        };
        if let Some(line) = voice.footer(Some(&settled.terms), own, began.elapsed().as_secs_f32()) {
            note(&line);
        }
        if let (Some(s), true) = (
            spend,
            settled.cfg.spends_money() || settled.cfg.search.is_some(),
        ) {
            let (warn, _) = settled.cfg.stop.clone().unwrap_or_default().amounts()?;
            if !matches!(s.estimate(), Ok(Some(e)) if e < warn) {
                note(&format!(
                    "the cost of this thread exceeds {warn} or can't be estimated"
                ));
            }
        }
    }
    match voice.failed {
        Some(error) if done.is_ok() => Err(Fail::failed(error)),
        _ => done,
    }
}

/// The terms for the copy of a subagent in another role: limited to what both the original and the new role
/// allow. `moved` is the directory of the lead's copy, if it differs from that of the original.
fn subagent_terms(t: &Thread, role: &str, moved: Option<&Path>) -> Result<Terms, String> {
    let old = t.terms().ok_or("it has no recorded permissions")?;
    let config = home()?.join(".config/skein");
    let folder = moved.unwrap_or(Path::new(&old.folder));
    let routes = role::routes(&config, role, folder)?;
    let route = if routes.contains(&old.route.name) {
        Some(&old.route.name)
    } else {
        routes.first()
    };
    let requested = TermChanges {
        route: route.map(String::as_str),
        here: true,
        subagent: Some(Subagent::of(old)),
        ..TermChanges::default()
    };
    Ok(Terms::next(Some(old), &config, role, requested, folder)?.terms)
}

/// The copy of a subagent, prepared before anything is written.
struct SubagentCopy {
    name: String,
    from: PathBuf,
    terms: Option<Terms>,
    part: Option<Part>,
}

/// Read a thread completely. If part of it can't be read, its cost is unknown, so it must not be copied.
fn read_undamaged(dir: &Path) -> Result<Thread, String> {
    match journal::read(dir)? {
        (_, skein::frame::Tail::Corrupt { detail, .. }) => Err(format!("it is damaged: {detail}")),
        (t, _) => Ok(t),
    }
}

/// `skein fork -l`: the messages before which a copy can end. The first one is not included, because nothing
/// would remain.
fn list_messages(t: &Thread, as_json: bool) -> Result<i32, Fail> {
    let starts = t.turn_starts();
    let changed = |from: usize| {
        let of = |r: &Record| matches!(r, Record::Changed { files, .. } if !files.is_empty());
        t.records[from..].iter().any(of)
    };
    let mut rows = Vec::new();
    for (n, &at) in starts.iter().enumerate().skip(1) {
        let Record::Say {
            text,
            piped,
            pictures,
            by,
            with,
            ..
        } = &t.records[at]
        else {
            continue;
        };
        let time = t.times.get(at).copied().flatten();
        // Unread messages that were sent together with this one are not in the copy either.
        let together = t.records[t.before_message(at)..at].iter();
        let texts = together.filter_map(|r| match r {
            Record::Say { text, .. } => Some(text.as_str()),
            _ => None,
        });
        let text = texts
            .chain([text.as_str()])
            .collect::<Vec<_>>()
            .join("\n\n");
        rows.push(json!({"number": n + 1, "at": time, "text": text, "by_lead": *by == Some(Speaker::Lead),
            "attachments": pictures.len() + usize::from(piped.is_some()), "with": with, "files_changed_since": changed(at)}));
    }
    if as_json {
        say(&format!("{}\n", json!({"skein_fork": 1, "messages": rows})))?;
        return Ok(0);
    }
    for r in &rows {
        let time = r["at"].as_u64().map_or(String::new(), desk::when);
        let text = one_line(r["text"].as_str().unwrap_or("")).to_string();
        say(&format!("{:>4}  {time:16}  {text}\n", r["number"]))?;
    }
    if rows.is_empty() {
        note("This thread has only one message, so it can only be copied as a whole.");
    }
    Ok(0)
}

/// The part of a thread before message `number`, counted from 1, and the part of each subagent that existed
/// at that time. `None`: the subagent did not exist yet or was still working on its first message.
type SubagentParts = Vec<(PathBuf, Option<Part>)>;

fn part_before(dir: &Path, t: &Thread, number: &str) -> Result<(Part, SubagentParts), Fail> {
    let number: usize = number
        .parse()
        .map_err(|_| "-b requires the number of a message, as listed by skein fork -l")?;
    let starts = t.turn_starts();
    if number < 2 || number > starts.len() {
        return Err(match starts.len() {
            0 | 1 => "this thread has only one message, so it can only be copied as a whole".into(),
            last => Fail::from(format!("-b requires a message number from 2 to {last}")),
        });
    }
    let start = starts[number - 1];
    let records = t.before_message(start);
    let still = |dir: &Path| {
        match follow::at_work(dir)? {
        true => Err("a copy of part of a thread can only be made when the thread and its subagents aren't working"),
        false => Ok(()),
    }
    .map_err(String::from)
    };
    still(dir)?;
    let mut not_copied = Spend::before(t).plus(&Spend::of_records(&t.records[records..], t)?)?;
    let mut parts = Vec::new();
    for sub in subagents::subagent_dirs(dir) {
        if !sub.join(journal::FILE).is_file() {
            continue;
        }
        still(&sub)?;
        let until = t.times.get(start).copied().flatten().ok_or(
            "this thread has subagents but no recorded times, because it was created by an older version of Skein. It \
             can only be copied as a whole",
        )?;
        let name = sub.file_name().unwrap_or_default().to_string_lossy();
        let s =
            read_undamaged(&sub).map_err(|e| format!("subagent {name} can't be copied: {e}"))?;
        // Copy only the turns that had ended by then.
        let later = |at: &Option<u64>| at.is_some_and(|at| at > until);
        let known = s.times.iter().position(later).unwrap_or(s.records.len());
        let end = s.end_of_last_turn(known);
        not_copied = not_copied
            .plus(&Spend::before(&s))?
            .plus(&Spend::of_records(&s.records[end.unwrap_or(0)..], &s)?)?;
        let part = end.map(|records| Part {
            records,
            not_copied: Spend::default(),
            also: s.undone_after(records),
        });
        parts.push((sub, part));
    }
    let part = Part {
        records,
        not_copied,
        also: t.undone_after(records),
    };
    Ok((part, parts))
}

pub fn fork(g: &Given) -> Result<i32, Fail> {
    let from = desk::find(&g.operands[0])?;
    // Check the thread first. A copy in the directory of the wrong role would not be usable.
    let (t, _) = journal::read(&from.dir)?;
    if g.has("-l") || g.has("-j") {
        return list_messages(&t, g.has("-j"));
    }
    let Some(role) = t.role().filter(|r| *r == from.role) else {
        return Err(Fail::from(format!(
            "this thread belongs to {}",
            t.role()
                .map_or("no role".to_string(), |r| format!("role {r:?}"))
        ))
        .hint(format!("skein show {}", from.typed())));
    };
    if g.value("-b").is_none() {
        let check = |dir: &Path| -> Result<(), Fail> {
            if follow::at_work(dir).map_err(Fail::from)? {
                Err(Fail::from(
                    "a copy can only be made when the thread and its subagents aren't working",
                ))
            } else {
                Ok(())
            }
        };
        check(&from.dir)?;
        for sub in subagents::subagent_dirs(&from.dir) {
            if sub.join(journal::FILE).is_file() {
                check(&sub)?;
            }
        }
    }
    let part = match g.value("-b") {
        Some(_) if g.has("-r") => {
            return Err(
                "-b and -r can't be combined; copy the thread with -b first, then copy the result with -r"
                    .into(),
            )
        }
        Some(number) => Some(part_before(&from.dir, &t, number)?),
        None => None,
    };
    let mut moved = None;
    // With another role, the copy is treated as if it had been started in that role in the same directory.
    // The original keeps its role.
    let other = match g.value("-r").filter(|r| *r != role) {
        Some(other) => {
            let config = home()?.join(".config/skein");
            let old = t
                .terms()
                .ok_or("this thread predates recorded permissions, so its role can't be changed")?;
            let folder = Path::new(&old.folder);
            // Anything that prevents the original from continuing, such as a moved directory, also prevents
            // this copy.
            let permission_role = old.origin.as_ref().map_or(role, |o| o.like.as_str());
            let can_continue = match &old.origin {
                None => Terms::next(Some(old), &config, role, TermChanges::default(), folder)
                    .map(|_| ()),
                // A project role or built-in role can have been removed or replaced. The user role it
                // inherits from determines the permissions.
                Some(_) => old.check_unchanged(&config, permission_role),
            };
            can_continue.map_err(|e| format!("{} can't continue at the moment: {e}", from.name))?;
            // A thread without file access isn't tied to a directory, so the copy uses the current one.
            let blind = old.reads.is_empty() && !old.outside();
            if blind {
                moved =
                    Some(std::env::current_dir().map_err(|e| format!("current directory: {e}"))?);
            }
            let (old_folder, folder) = (folder, moved.as_deref().unwrap_or(folder));
            missing_role_error(&config, other, folder)?;
            let (routes, allowed) = (
                role::routes(&config, other, folder)?,
                role::routes(&config, permission_role, old_folder)?,
            );
            // Data read in one role must not be sent to providers that this role doesn't allow.
            if let Some(r) = routes.iter().find(|r| !allowed.contains(r)) {
                return Err(format!(
                    "role {other} allows route {r}, which role {permission_role} does not"
                )
                .into());
            }
            // Keep the model, if the new role allows it.
            let route = routes.first().filter(|_| !routes.contains(&old.route.name));
            // Name the route explicitly, so that the preferred effort of the new role applies.
            let on = route.unwrap_or(&old.route.name);
            let subagent = old.outside().then(|| Subagent::of(old));
            let requested = TermChanges {
                route: Some(on),
                here: true,
                subagent,
                ..TermChanges::default()
            };
            let new = Terms::next(Some(old), &config, other, requested, folder)?;
            if let Some(view) = &new.cfg.view {
                View::open(view, new.cfg.route.credential_file.as_deref()).map_err(
                    |e| match blind {
                        true => Fail::from(e).hint(format!(
                            "cd FOLDER && skein fork -r {other} {}",
                            from.typed()
                        )),
                        false => e.into(),
                    },
                )?;
            }
            if route.is_some() {
                note(&format!(
                    "role {other} doesn't allow {}; the copy uses {}",
                    old.route.name, new.terms.route.name
                ));
            }
            Some((other, new.terms))
        }
        None => None,
    };
    let new_role = other.as_ref().map(|o| o.0);
    // Copy the subagents too: the thread refers to them. Their cost counts towards its spending threshold,
    // also if they can't be copied.
    let (mut part, parts) = match part {
        Some((part, parts)) => (Some(part), Some(parts)),
        None => (None, None),
    };
    let mut copies = Vec::new();
    for dir in subagents::subagent_dirs(&from.dir) {
        if !dir.join(journal::FILE).is_file() {
            continue;
        }
        let name = dir
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .to_string();
        let own = match &parts {
            None => None,
            Some(all) => match all.iter().find(|p| p.0 == dir) {
                Some((_, Some(own))) => Some(own.clone()),
                _ => continue,
            },
        };
        let s =
            read_undamaged(&dir).map_err(|e| format!("subagent {name} can't be copied: {e}"))?;
        let terms = new_role
            .map(|role| subagent_terms(&s, role, moved.as_deref()))
            .transpose();
        match terms {
            Ok(terms) => copies.push(SubagentCopy {
                name,
                from: dir,
                terms,
                part: own,
            }),
            Err(e) => {
                let whole = part.get_or_insert_with(|| Part {
                    records: t.records.len(),
                    not_copied: Spend::before(&t),
                    also: Vec::new(),
                });
                whole.not_copied = whole.not_copied.plus(&Spend::of(&s)?)?;
                note(&format!(
                    "  subagent {name} was not copied, but its cost still counts: {}",
                    one_line(&e)
                ));
            }
        }
    }
    let to = fresh_thread(
        new_role.unwrap_or(role),
        &if check_name("name", &from.name).is_ok() {
            from.name.clone()
        } else {
            slug(&from.name, 24)
        },
    )?;
    let done = Journal::fork(&from.dir, &to.dir, other, part).and_then(|()| {
        for sub in copies {
            let to = subagents::place(&to.dir, &sub.name);
            DirBuilder::new()
                .recursive(true)
                .mode(0o700)
                .create(&to)
                .map_err(|e| e.to_string())?;
            let new = new_role.zip(sub.terms);
            Journal::fork(&sub.from, &to, new, sub.part)
                .map_err(|e| format!("subagent {} can't be copied: {e}", sub.name))?;
        }
        Ok(())
    });
    done.inspect_err(|_| {
        // The directory was just created by this process and is not in use.
        let _ = std::fs::remove_dir_all(&to.dir);
    })?;
    say(&format!("{}\n", clean(&to.name)))?;
    Ok(0)
}

// ---- models and names ----

/// The efforts available on a route, with a description of each and the current one marked. `recorded` is the
/// effort of a thread without a pinned effort, regardless of the current route file.
fn effort_choices(
    takes: Vec<String>,
    own: Option<String>,
    pinned: Option<&str>,
    recorded: Option<Option<&str>>,
) -> Vec<Value> {
    let word = |e: Option<&str>| e.unwrap_or("not set").to_string();
    let own = own.as_deref();
    let default = match recorded.filter(|r| pinned.is_none() && *r != own) {
        Some(r) => format!("{}, but now {} in the route file", word(r), word(own)),
        None => word(own),
    };
    let row = |level: &str, note: &str, counts: bool| json!({"level": level, "note": note, "counts": counts});
    let mut out = vec![row(UNPINNED, &default, pinned.is_none())];
    out.extend(takes.iter().map(|l| {
        let is = pinned == Some(l);
        row(l, if is { "pinned" } else { "" }, is)
    }));
    if let Some(p) = pinned.filter(|p| !takes.iter().any(|l| l == p)) {
        out.push(row(p, "pinned, but not supported by this route", true));
    }
    out
}

/// The routes a thread can use, with their effective efforts, or those for a new thread in the given role.
/// `effort` applies as if the user had pinned it. `others` adds routes the role doesn't allow yet, with the
/// arguments needed for `skein add -r`.
fn choices(
    thread: Option<&Place>,
    role: Option<&str>,
    effort: Option<&str>,
    others: bool,
) -> Result<Vec<Value>, Fail> {
    let config = home()?.join(".config/skein");
    if thread.is_some() && role.is_some() {
        return Err("a thread keeps its role; -r can't be combined with a thread".into());
    }
    let t = thread
        .map(|p| journal::read(&p.dir))
        .transpose()?
        .map(|(t, _)| t);
    let terms = t.as_ref().and_then(Thread::terms);
    let effort = effort
        .or(terms.and_then(Terms::pinned))
        .filter(|e| *e != UNPINNED);
    let here = match terms {
        Some(t) => PathBuf::from(&t.folder),
        None => std::env::current_dir().map_err(|e| format!("current directory: {e}"))?,
    };
    let role = thread
        .map(|p| p.role.as_str())
        .or(role)
        .unwrap_or_else(|| role::default_role(&config, &here));
    missing_role_error(&config, role, &here)?;
    let names = role::routes(&config, role, &here)?;
    let saved = crate::add::saved_lists();
    let one = |(i, name): (usize, String)| {
        let read = role::settings(&config, role, Some(&name), &here)
            .and_then(|s| setup::find_files(&s.0).map(|()| s))
            .map_err(|e| setup::route_problem(&config.join("routes"), &name, e));
        let own = read
            .as_ref()
            .ok()
            .and_then(|(c, _)| c.route.reasoning_effort.clone());
        let takes = read
            .as_ref()
            .map(|(c, _)| c.route.levels())
            .unwrap_or_default();
        // The current route is marked even if it is no longer usable.
        let goes_by = terms.map_or(i == 0, |t| t.route.name == name);
        let recorded = terms.filter(|_| goes_by).map(|t| t.route.effort.as_deref());
        let mut out = json!({"name": name, "about": null, "brief": null, "current": false, "goes_by": goes_by,
            "levels": effort_choices(takes, own, effort, recorded), "new_provider": null, "changed": null, "trouble": null,
            "trouble_kind": null, "model": null, "payer": null, "metered": false, "add": null,
            "only_effort": false, "source": "added by you", "description": null});
        if let Ok((cfg, _)) = &read {
            if let Some(source) = missing_from_account(&cfg.route, &saved) {
                out["source"] = json!(source);
            }
            out["model"] = json!(one_line(&cfg.route.model));
            out["payer"] = json!(billing_summary(&cfg.route));
            out["metered"] = json!(cfg.route.billing == Billing::Metered);
            // In this case, choosing another effort is sufficient. No sign-in or configuration change is
            // needed.
            out["only_effort"] =
                json!(effort.is_some_and(|e| !cfg.route.levels().iter().any(|l| l == e)));
        }
        match read.and_then(|(mut cfg, _)| pin(&mut cfg, &name, effort).map(|()| cfg)) {
            Ok(cfg) => {
                let mut route = Route::of(name, &cfg.route);
                route.effort_pinned = effort.is_some();
                let mut about = vec![voice::route(&route)];
                if route.billing == Billing::Metered {
                    about.push(
                        cfg.route
                            .price
                            .as_ref()
                            .map_or("no price in the route file".into(), |p| p.words()),
                    );
                }
                // A thread that fits the context of one model can be too long for another.
                let holds = t
                    .as_ref()
                    .map(Context::of)
                    .filter(|c| c.warning(cfg.route.context_tokens).is_some());
                about.extend(holds.map(|c| {
                    format!(
                        "this thread uses {} of it",
                        c.brief(cfg.route.context_tokens)
                    )
                }));
                out["about"] = json!(one_line(&about.join(" · ")));
                out["brief"] = json!(one_line(&route.brief()));
                out["current"] = json!(terms.map_or(i == 0, |t| route.is(&t.route)));
                let changed = recorded.is_some() && out["current"] == false;
                out["changed"] = json!(terms
                    .filter(|_| changed)
                    .map(|t| one_line(&route.changes(&t.route))));
                out["new_provider"] = json!(t.as_ref().and_then(|t| new_provider(t, &route)));
            }
            Err(e) => cannot_be_used(&mut out, &e),
        }
        out
    };
    let mut all: Vec<Value> = names.iter().cloned().enumerate().map(one).collect();
    if others {
        all.extend(other_routes(&config, &names, t.as_ref()));
    }
    Ok(all)
}

/// Add the reason to a row of `skein model -j`. `trouble_kind` is the code of the error, if it has one.
fn cannot_be_used(row: &mut Value, error: &str) {
    row["trouble"] = json!(one_line(plain(error)));
    row["trouble_kind"] = json!(events::code(error));
}

/// A short description of the billing for lists. The price is included only for metered routes.
fn billing_summary(r: &RouteConfig) -> String {
    match (r.billing, &r.price) {
        (Billing::Subscription, _) if r.claude_code.is_some() => "Claude plan".into(),
        (Billing::Subscription, _) => "ChatGPT plan".into(),
        (Billing::Local, _) => "this computer".into(),
        (Billing::Metered, Some(p)) => format!("${} in, ${} out", p.input_usd, p.output_usd),
        (Billing::Metered, None) => "metered, price unknown".into(),
    }
}

/// The source of a subscription model that the service no longer listed for the user's account.
fn missing_from_account(r: &RouteConfig, saved: &SavedModels) -> Option<String> {
    let account = saved
        .get(&Service::of(&r.model))
        .filter(|_| r.billing == Billing::Subscription)?;
    let is_listed = account.models.iter().any(|m| m.model == r.model);
    (!is_listed).then(|| {
        let source = Source::NotOffered(account.checked_on.clone());
        format!("added by you, {}", source.describe())
    })
}

/// Routes that exist but aren't allowed by the role, and subscription models without a route. Listing them
/// doesn't allow their use.
fn other_routes(config: &Path, names: &[String], t: Option<&Thread>) -> Vec<Value> {
    let (folder, saved) = (config.join("routes"), crate::add::saved_lists());
    let row = |name: &str, add: &str, r: Result<RouteConfig, String>| {
        let mut out = json!({"name": name, "about": null, "brief": null, "current": false, "goes_by": false,
            "levels": [], "new_provider": null, "changed": null, "trouble": null, "trouble_kind": null,
            "model": null, "payer": null, "metered": false, "add": add, "only_effort": false,
            "source": "added by you", "description": null});
        match r {
            Ok(r) => {
                if let Some(source) = missing_from_account(&r, &saved) {
                    out["source"] = json!(source);
                }
                let route = Route::of(name.to_string(), &r);
                let price = (r.billing == Billing::Metered).then(|| {
                    r.price
                        .as_ref()
                        .map_or("no price in the route file".into(), |p| p.words())
                });
                let about = [Some(voice::route(&route)), price]
                    .into_iter()
                    .flatten()
                    .collect::<Vec<_>>()
                    .join(" · ");
                out["about"] = json!(one_line(&about));
                out["brief"] = json!(one_line(&route.brief()));
                out["model"] = json!(one_line(&r.model));
                out["payer"] = json!(billing_summary(&r));
                out["metered"] = json!(r.billing == Billing::Metered);
                out["levels"] = json!(effort_choices(
                    r.levels(),
                    r.reasoning_effort.clone(),
                    None,
                    None
                ));
                out["new_provider"] = json!(t.and_then(|t| new_provider(t, &route)));
            }
            Err(e) => cannot_be_used(&mut out, &e),
        }
        out
    };
    let existing = setup::names(&folder);
    let usable = |route: &Value| {
        let cfg = SkeinConfig::parse_strict_json(&json!({"route": route}).to_string())?;
        setup::find_files(&cfg).map(|()| cfg.route)
    };
    let mut all: Vec<Value> = existing
        .iter()
        .filter(|n| !names.contains(n))
        .map(|n| {
            let read = usable(&setup::read_route(&folder, n));
            row(n, n, read.map_err(|e| setup::route_problem(&folder, n, e)))
        })
        .collect();
    let on_plans: Vec<Value> = existing
        .iter()
        .map(|n| setup::read_route(&folder, n))
        .collect();
    let has = |service: Service| {
        let claude = service == Service::Claude;
        on_plans
            .iter()
            .any(|r| r["billing"] == "subscription" && r["claude_code"].is_string() == claude)
    };
    for m in plan_models(&saved) {
        let there = on_plans
            .iter()
            .any(|r| r["billing"] == "subscription" && r["model"] == json!(m.model));
        if !there && has(Service::of(&m.model)) && !existing.contains(&m.name) {
            let (context, efforts) = (m.context_tokens, m.efforts.as_deref());
            let made = setup::plan_route(config, &m.model, context, efforts, true);
            let made = made.map_err(|e| e.error).and_then(|r| usable(&r));
            let mut row = row(&m.name, &m.name, made);
            row["source"] = json!(m.source.describe());
            row["description"] = json!(one_line(&m.about));
            all.push(row);
        }
    }
    all
}

/// Record new terms for a thread. Nothing is sent.
fn record_terms(place: &Place, route: Option<String>, effort: Option<String>) -> Result<i32, Fail> {
    let p = plan(&Order {
        thread: Some(
            place
                .path
                .clone()
                .unwrap_or_else(|| format!("{}:{}", place.role, place.name)),
        ),
        route,
        effort,
        folder: PathBuf::from("/"),
        ..Order::default()
    })?;
    if p.seen.as_ref() == Some(&p.settled.terms) {
        return Ok(0);
    }
    let (_held, mut j) = lock_thread(&p.place)?;
    if j.thread().terms() != p.seen.as_ref() {
        return Err("the thread was changed by another process; try again".into());
    }
    j.append(Record::Terms(p.settled.terms))
        .map_err(Fail::failed)?;
    Ok(0)
}

/// `skein effort`: list the supported efforts, or pin the thread to one.
pub fn effort(g: &Given) -> Result<i32, Fail> {
    let place = g
        .operands
        .first()
        .map(|name| desk::find(name))
        .transpose()?;
    if let (Some(place), Some(level)) = (&place, g.operands.get(1)) {
        return record_terms(place, None, Some(level.clone()));
    }
    let all = choices(place.as_ref(), g.value("-r"), None, false)?;
    let r = all
        .iter()
        .find(|r| r["goes_by"] == true)
        .ok_or("this thread uses a route that its role doesn't name")?;
    let rows = r["levels"].as_array().map_or(&[][..], Vec::as_slice);
    for l in rows {
        let mark = if l["counts"] == true { "*" } else { " " };
        let line = format!(
            "{mark} {}  {}",
            l["level"].as_str().unwrap_or(""),
            l["note"].as_str().unwrap_or("")
        );
        say(&format!("{}\n", line.trim_end()))?;
    }
    if let Some(why) = r["trouble"].as_str() {
        note(why);
    } else if rows.len() < 2 {
        note(&format!(
            "route {} doesn't list the efforts its model supports",
            r["name"]
        ));
    }
    Ok(0)
}

/// `skein model`: list the available routes, or select one. The selection is recorded immediately.
pub fn model(g: &Given) -> Result<i32, Fail> {
    let place = g
        .operands
        .first()
        .map(|name| desk::find(name))
        .transpose()?;
    let (Some(place), Some(route)) = (&place, g.operands.get(1)) else {
        let all = choices(place.as_ref(), g.value("-r"), g.value("-e"), g.has("-a"))?;
        if g.has("-j") {
            let config = home()?.join(".config/skein");
            let folder = place.as_ref().and_then(|p| {
                journal::read(&p.dir)
                    .ok()?
                    .0
                    .terms()
                    .map(|t| t.folder.clone())
            });
            let here = folder
                .map(PathBuf::from)
                .or_else(|| std::env::current_dir().ok())
                .unwrap_or_default();
            let named = place.as_ref().map(|p| p.role.as_str()).or(g.value("-r"));
            let grants = role::permission_source(
                &config,
                named.unwrap_or_else(|| role::default_role(&config, &here)),
                &here,
            );
            say(&format!(
                "{}\n",
                json!({"skein_model": 1, "routes": all, "in": grants})
            ))?;
            return Ok(0);
        }
        let text = |r: &Value, k: &str| r[k].as_str().unwrap_or("").to_string();
        let wide = all.iter().map(|r| text(r, "name").len()).max().unwrap_or(0);
        for r in &all {
            let mark = if r["current"] == true { "*" } else { " " };
            let mark = if r["add"].is_string() { "-" } else { mark };
            let what = r["trouble"]
                .as_str()
                .map_or_else(|| text(r, "about"), |e| format!("not usable: {e}"));
            say(&format!("{mark} {:wide$}  {what}\n", text(r, "name")))?;
        }
        if all.iter().any(|r| r["add"].is_string()) {
            note("to allow a route marked with -, use: skein add -r ROLE NAME");
        }
        return Ok(0);
    };
    if g.has("-j") {
        return Err("-j can't be combined with a route".into());
    }
    if g.has("-a") {
        return Err("-a can't be combined with a route".into());
    }
    record_terms(
        place,
        Some(route.clone()),
        g.value("-e").map(str::to_string),
    )
}

/// Lock a thread, as a worker does, so that no work can start on it, even under a name that is about to
/// change.
pub fn lock_thread(place: &Place) -> Result<(Arc<File>, Journal), Fail> {
    let open = || {
        let held = follow::attend_briefly(&place.dir)?;
        let mut j = Journal::open_existing(&place.dir, Some(&place.role))?;
        j.anchor(&state_folder()?.join("anchors"))?;
        Ok((held, j))
    };
    open().map_err(|e: String| with_hint(place, e.into(), false))
}

pub fn name(g: &Given) -> Result<i32, Fail> {
    let (place, new) = (desk::find(&g.operands[0])?, &g.operands[1]);
    check_name("name", new)?;
    if subagents::lead(&place.dir).is_some() {
        return Err("subagents can't be renamed, because their lead refers to them by name".into());
    }
    if place.path.is_some() || place.role.is_empty() {
        return Err(
            Fail::from("this thread is outside Skein's thread directory")
                .hint(format!("skein fork {}", place.typed())),
        );
    }
    if place.name == *new {
        return Ok(0);
    }
    if desk::places()?.iter().any(|p| p.name == *new) {
        return Err(taken_name(new));
    }
    let (_held, j) = lock_thread(&place)?;
    let to = place.dir.with_file_name(new);
    // Subagents are stored inside the thread's directory and move with it. Lock each one to make sure that none
    // is working.
    let its = subagents::subagent_dirs(&place.dir).into_iter().map(|dir| {
        let name = subagents::qualified_name(&dir);
        let held = lock_thread(&Place {
            role: place.role.clone(),
            name,
            dir: dir.clone(),
            path: None,
        })?;
        Ok((dir, held))
    });
    let its = its.collect::<Result<Vec<_>, Fail>>()?;
    j.rename(&to).map_err(Fail::failed)?;
    let to = to.canonicalize().map_err(|e| Fail::failed(e.to_string()))?;
    for (dir, (_held, j)) in its {
        j.followed(&subagents::place(
            &to,
            &dir.file_name().unwrap_or_default().to_string_lossy(),
        ))
        .map_err(Fail::failed)?;
    }
    Ok(0)
}
