//! `skein ask`, `reply`, `retry` and `fork`: the commands that start work on a thread.
//!
//! Detached work runs in a fresh `skein --worker` process in its own session, and the caller only
//! follows its output, so closing the terminal ends the output but not the work.

use super::args::Arguments;
use super::error::Fail;
use super::files;
use super::output::{
    self, header, sanitize_text, single_line, write_stderr, write_stdout, CommandEnding,
    TerminalOutput,
};
use super::paths::{home, state_folder};
use super::routes;
use super::setup;
use super::threads::{self, thread_locations, ThreadLocation};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use skein::config::{Billing, DelegationStyle, RouteConfig, SkeinConfig};
use skein::context::Context;
use skein::durability::{random_hex, PosixLock};
use skein::engine::{execute, CancelBoundary, CrashStep, RunAction, RunOptions, ALREADY_ACCEPTED};
use skein::events::{self, plain, Failure, Reason};
use skein::follow::{self, FollowUpdate, Listener};
use skein::frame::Tail;
use skein::interrupt::{install_signal_handlers, is_cancelled};
use skein::journal::{
    self, Effect, Journal, Next, Outcome, Part, Record, Speaker, Thread, Watch, Why,
};
use skein::money::BillingOutcome;
use skein::name::slug;
use skein::notes::{self, Note};
use skein::picture::{Picture, TOKENS};
use skein::provider::models::{plan_models, SavedModels, Source, SubscriptionService};
use skein::role::{self, check_name, short};
use skein::sandbox::View;
use skein::spend::Spend;
use skein::subagents::{self, SubagentJob};
use skein::terms::{pin, Route, RunSettings, Subagent, TermChanges, Terms, UNPINNED};
use skein_shared::text::{display_width, pad_right};
use std::cell::{OnceCell, RefCell};
use std::fs::DirBuilder;
use std::fs::File;
use std::io::{Read, Write};
use std::os::fd::{AsRawFd, FromRawFd};
use std::os::unix::fs::DirBuilderExt;
use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

// ---- requests ----

/// A request by the user.
#[derive(Default)]
struct Order {
    role: Option<String>,
    route: Option<String>,
    effort: Option<String>,
    delegation: Option<String>,
    /// An existing thread. If `None`, a new one is created.
    thread: Option<String>,
    /// The name for a new thread.
    name: Option<String>,
    /// The number of records in the thread when the request was made, used to detect duplicate
    /// requests.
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
    /// Opt in to `ask_user` clarification for this invocation.
    clarify: bool,
}

/// Where the work takes place, and with which settings.
struct Plan {
    /// For a new thread, its newly created directory.
    location: ThreadLocation,
    settled: RunSettings,
    /// The terms of the thread when the plan was made.
    seen: Option<Terms>,
    /// The number of records when the plan was made.
    after: u64,
    /// Set when this request has already been recorded, so there is nothing to do.
    taken: bool,
    /// The provider, if it has not received this thread before but others have.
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

/// Prepare a request. This changes nothing, except that it creates the directory of a new thread
/// and removes an incomplete record left by a crash.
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
    let job_lead_terms = job
        .and_then(|e| journal::read(&e.lead).ok())
        .and_then(|(lead_t, _)| lead_t.terms().cloned());
    let requested = TermChanges {
        route: order.route.as_deref(),
        effort: order.effort.as_deref(),
        delegation: order.delegation.as_deref(),
        here: order.moves,
        subagent,
        lead_bounds: job_lead_terms
            .as_ref()
            .map(|lt| (lt.access.reads.as_slice(), lt.access.writes.as_slice())),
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
        let mut settled = Terms::first(&config, role, requested, &order.folder).map_err(|e| {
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
        settled.cfg.clarify |= order.clarify;
        may_send(&config, role, order, &settled)?;
        let location = match (&order.name, order.after) {
            _ if job.is_some() => subagent_location(job)?,
            (Some(name), after) => named_thread(role, name, after.is_some())?,
            (None, _) => fresh_thread(role, &slug(order.say.as_deref().unwrap_or(""), 24))?,
        };
        // If the directory already existed, this is either a repeated request or a different
        // thread. The decision is made again by the process that holds the lock.
        let (t, _) = journal::read(&location.dir).unwrap_or((Thread::default(), Tail::Clean));
        let taken = t
            .has_taken(0, say)
            .map_err(|_| taken_name(&location.name))?;
        let mut context = Context::default();
        skein::context_usage::take(
            &mut context,
            &Record::Terms(Box::new(settled.terms.clone())),
        );
        return Ok(Plan {
            location,
            settled,
            seen: None,
            after: 0,
            taken,
            new_provider: None,
            price_change: None,
            context,
        });
    };
    let location = threads::find_thread(name)?;
    if location.role.is_empty() {
        return Err(
            Fail::from("this thread has no role, so it can only be displayed")
                .hint(format!("skein show {}", location.command_argument())),
        );
    }
    if location.path.is_some() {
        return Err(
            Fail::from("this thread is outside Skein's thread directory")
                .hint(format!("skein fork {}", location.command_argument())),
        );
    }
    let refused = |error: String| with_hint(&location, error.into(), false);
    let (mut t, mut tail) = journal::read(&location.dir).map_err(refused)?;
    if matches!(tail, Tail::Torn { .. }) {
        journal::recover(&location.dir).map_err(refused)?;
        (t, tail) = journal::read(&location.dir).map_err(refused)?;
    }
    if let Tail::Corrupt { detail, .. } | Tail::Torn { detail, .. } = tail {
        return Err(refused(format!("the thread is damaged: {detail}")));
    }
    if t.role() != Some(&location.role) {
        return Err(refused(format!(
            "this thread uses role {:?}",
            t.role().unwrap_or("none")
        )));
    }
    if let Some(open) = t.open_ask() {
        let cmd = format!(
            "skein answer {} --id {}",
            location.command_argument(),
            open.id
        );
        return Err(Fail::from(format!(
            "question_pending: this thread is waiting for your answer to {:?} ({})",
            open.title, open.id
        ))
        .hint(cmd));
    }
    let taken = match order.after {
        Some(after) => t.has_taken(after, say).map_err(refused)?,
        None => false,
    };
    // A subagent keeps its access, even when the user writes to it. A copy of a web subagent also
    // continues without file access. Intersect against the lead's recorded reads and writes, so
    // that continuation and `-C` never fail on a broader specialist view or exceed the lead's
    // permissions.
    let lead_dir = subagents::lead(&location.dir);
    let lead_terms = lead_dir
        .and_then(|dir| journal::read(dir).ok())
        .and_then(|(lead_t, _)| lead_t.terms().cloned());
    let stays = |t: &&Terms| t.outside() || lead_dir.is_some();
    let subagent = t.terms().filter(stays).map(Subagent::of);
    let requested = TermChanges {
        subagent,
        lead_bounds: lead_terms
            .as_ref()
            .map(|lt| (lt.access.reads.as_slice(), lt.access.writes.as_slice())),
        ..requested
    };
    let mut settled = Terms::next(t.terms(), &config, &location.role, requested, &order.folder)
        .map_err(|e| {
            // A project role can disappear when the branch changes. A copy can continue in the user
            // role it inherited from.
            match t
                .terms()
                .and_then(|t| Some((t.origin.as_ref()?, Path::new(&t.folder))))
            {
                Some((o, folder)) if !role::all(&config, folder).contains(&location.role) => {
                    Fail::from(e).hint(format!(
                        "skein fork -r {} {}",
                        o.like,
                        location.command_argument()
                    ))
                }
                _ => refused(e),
            }
        })?;
    settled.cfg.clarify |= order.clarify;
    may_send(&config, &location.role, order, &settled)?;
    let new_provider = new_provider(&t, &settled.terms.route);
    let price_change = new_price(&t, &settled.cfg.route);
    // The application must have shown new providers and changed prices before anything is sent.
    // The command line prints them instead.
    let not_shown = |what: &&String| order.after.is_some() && !taken && !order.told.contains(what);
    if let Some(what) = price_change.as_ref().filter(not_shown) {
        return Err(format!("{what}; nothing was sent").into());
    }
    if let Some(who) = new_provider.as_ref().filter(not_shown) {
        return Err(
            format!("{who} hasn't received this thread before and would be sent all of it; nothing was sent").into()
        );
    }
    let context = skein::context_usage::of_thread(&t);
    Ok(Plan {
        settled,
        seen: t.terms().cloned(),
        after: t.records.len() as u64,
        location,
        taken,
        new_provider,
        price_change,
        context,
    })
}

/// Check the subagents named with `-w` before anything is recorded, instead of having each of them
/// fail separately.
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
    let here = Path::new(&settled.terms.folder);
    let all = role::routes(config, role, here)?;
    let specs: Vec<_> = order
        .with
        .iter()
        .map(|w| subagents::parse_user_spec(w))
        .collect();
    if !order.pictures.is_empty() && specs.iter().any(|s| s.task.is_none()) {
        return Err(
            "subagents don't receive images; give each one its own task (-w ROUTE:TASK or -w @ROLE:TASK)"
                .into(),
        );
    }
    for spec in specs {
        // Explicit route naming (`-w paid` or `-w @role/paid`) authorizes any route of the lead
        // role; implicit route selection (`-w @role` without `/route`) must stay within the
        // lead's subagent route policy, so metered routes are never picked implicitly.
        let mut eligible_routes: Vec<String> = if spec.route.is_some() {
            all.clone()
        } else {
            settled
                .cfg
                .subagents
                .iter()
                .map(|o| o.route.clone())
                .collect()
        };
        let mut spec_default_route: Option<String> = None;
        if let Some(spec_role_name) = spec.role {
            check_name("role", spec_role_name)?;
            let spec_role = role::open(config, spec_role_name, here)?;
            if spec_role.from == role::From::Project
                && !role::is_project_role_opted_in(
                    &settled.cfg.allow_project_roles,
                    spec_role_name,
                    here,
                )
            {
                return Err(Fail::from(format!(
                    "project_role_not_opted_in: project role {spec_role_name:?} requires explicit opt-in in allow_project_roles"
                ))
                .hint(format!(
                    "skein role -s delegate_roles={spec_role_name} -s allow_project_roles={spec_role_name} {role}"
                )));
            }
            if spec_role.parts().0.is_none() {
                return Err(
                    format!("specialist role {spec_role_name:?} has no file access").into(),
                );
            }
            eligible_routes.retain(|r| spec_role.routes.contains(r));
            if eligible_routes.is_empty() {
                return Err(format!(
                    "specialist role {spec_role_name:?} shares no allowed subagent routes with role {role:?} (name an explicit route with -w @{spec_role_name}/ROUTE if permitted)"
                )
                .into());
            }
            spec_default_route = spec_role
                .default_route()
                .filter(|r| eligible_routes.iter().any(|e| e == r))
                .map(str::to_string);
        }
        let chosen_route = match spec.route {
            Some(route_name) => {
                if !eligible_routes.iter().any(|r| r == route_name) {
                    let (mut message, candidates) = match spec.role {
                        Some(spec_role) => (
                            format!(
                                "route {route_name:?} is not permitted by both role {role:?} and specialist role {spec_role:?}; eligible routes: {}",
                                eligible_routes.join(", ")
                            ),
                            eligible_routes.clone(),
                        ),
                        None => (
                            format!(
                                "role {role:?} doesn't allow route {route_name:?}; allowed routes: {}",
                                all.join(", ")
                            ),
                            all.clone(),
                        ),
                    };
                    if let Some(did) = role::suggest_route(&candidates, route_name) {
                        message.push_str(&format!("; did you mean {did:?}?"));
                    }
                    return Err(message.into());
                }
                route_name.to_string()
            }
            None => spec_default_route
                .or_else(|| {
                    eligible_routes
                        .iter()
                        .find(|r| *r == &settled.terms.route.name)
                        .cloned()
                })
                .or_else(|| eligible_routes.first().cloned())
                .ok_or_else(|| format!("role {role:?} has no eligible subagent routes"))?,
        };
        if let Some(effort) = spec.effort {
            let route_cfg = role::route_file(config, &chosen_route)
                .ok_or_else(|| format!("route {chosen_route:?} doesn't exist or can't be read"))?;
            let levels = route_cfg.levels();
            if !levels.iter().any(|l| l == effort) {
                return Err(match levels.as_slice() {
                    [] => format!(
                        "route {chosen_route:?} doesn't list the efforts its model supports, so {effort:?} can't be pinned"
                    ),
                    some => format!(
                        "route {chosen_route:?} supports effort {}, not {effort:?}",
                        some.join(", ")
                    ),
                }
                .into());
            }
        }
    }
    Ok(())
}

/// The new provider, if the thread was sent to other providers but never to this one.
pub fn new_provider(thread: &Thread, new_route: &Route) -> Option<String> {
    let (mut route, mut sent, mut knows) = (None, false, Vec::new());
    for record in &thread.records {
        match record {
            Record::Terms(terms) => route = Some(&terms.route),
            Record::Intent {
                effect: Effect::Model(model),
                ..
            } => {
                sent = true;
                if model.base_url == new_route.base_url {
                    knows.push(route.map_or(&[][..], |route| &route.providers));
                }
            }
            _ => {}
        }
    }
    // If a route names no provider, only earlier routes to the same host that named none count as
    // the same recipient.
    let known = match new_route.providers.as_slice() {
        [] => knows.iter().any(|k| k.is_empty()),
        named => named.iter().all(|p| knows.iter().any(|k| k.contains(p))),
    };
    (sent && !known).then(|| new_route.provider())
}

/// Describe a price change since this model was last used in the thread. Prices of earlier requests
/// remain as recorded.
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
fn make_folder(role: &str, name: &str) -> Result<(ThreadLocation, bool), Fail> {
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
        ThreadLocation {
            role: role.to_string(),
            lead_role: None,
            name: name.to_string(),
            dir,
            path: None,
            subagent: false,
            lead_dir: None,
        },
        new,
    ))
}

/// The directory of a subagent, inside that of its lead.
fn subagent_location(job: Option<&SubagentJob>) -> Result<ThreadLocation, Fail> {
    let job = job.ok_or("this subagent has no lead")?;
    check_name("name", &job.name)?;
    let dir = subagents::subagent_directory(&job.lead, &job.name);
    let made = DirBuilder::new().recursive(true).mode(0o700).create(&dir);
    made.map_err(|e| format!("create {}: {e}", dir.display()))?;
    Ok(ThreadLocation {
        role: job.role.clone(),
        lead_role: (!job.lead_role.is_empty()).then(|| job.lead_role.clone()),
        name: subagents::qualified_name(&dir),
        dir,
        path: None,
        subagent: true,
        lead_dir: Some(job.lead.clone()),
    })
}

/// Create a thread with a name chosen by the user. With `again`, the application may be repeating a
/// request, so the thread can already exist.
fn named_thread(role: &str, name: &str, again: bool) -> Result<ThreadLocation, Fail> {
    if !again && thread_locations()?.iter().any(|p| p.name == name) {
        return Err(taken_name(name));
    }
    Ok(make_folder(role, name)?.0)
}

/// Create a thread with a derived name, adding a number if it is already in use.
fn fresh_thread(role: &str, base: &str) -> Result<ThreadLocation, Fail> {
    let base = &base[..base.len().min(34)];
    let all = thread_locations()?;
    for number in 1.. {
        let name = if number == 1 {
            base.to_string()
        } else {
            format!("{base}-{number}")
        };
        if !all.iter().any(|location| location.name == name) {
            if let (location, true) = make_folder(role, &name)? {
                return Ok(location);
            }
        }
    }
    unreachable!("the range of numbers is unbounded")
}

// ---- working ----

/// Do the work in this process, including messages that arrive in the meantime. `ready` is called
/// once, when the message has been recorded or work has resumed.
fn run_turns(
    p: Plan,
    order: &Order,
    live: &mut OnceCell<Arc<PosixLock>>,
    capture_stderr: bool,
    on_record: impl FnMut(&Record) + 'static,
    ready: impl FnOnce() + 'static,
) -> Result<(), Fail> {
    let location = p.location.clone();
    let mut more = run_turn(p, order, live, capture_stderr, on_record, ready)?;
    while more && !is_cancelled() {
        if notes::waiting(&location.dir, None).is_empty() {
            // Check for messages again after releasing the lock: a sender that saw a worker relies
            // on it.
            if capture_stderr && live.get().is_some() {
                follow::clear_worker_stderr(&location.dir);
            }
            drop(live.take());
            if notes::waiting(&location.dir, None).is_empty() {
                break;
            }
        }
        more = match start_queued_turn(&location, live, capture_stderr) {
            // The pending work was already recorded. A new message can still have arrived.
            Err(f) if f.error == skein::engine::NOTHING => true,
            Err(f) if !notes::waiting(&location.dir, None).is_empty() => {
                // No process is following the output here, so record in the thread why the message
                // was not sent.
                let detail = f.error;
                let _ = Journal::open_existing(&location.dir, Some(&location.role)).and_then(
                    |mut j| {
                        j.anchor(&state_folder()?.join("anchors"))?;
                        // If the turn had started, its result has already been recorded.
                        if j.thread().next() == Next::Wait {
                            j.append(Record::End {
                                why: Why::Failed,
                                detail,
                            })?;
                        }
                        Ok(())
                    },
                );
                false
            }
            Err(f) if live.get().is_some() => return Err(f),
            other => other.unwrap_or(false),
        };
    }
    if capture_stderr && live.get().is_some() {
        follow::clear_worker_stderr(&location.dir);
    }
    Ok(())
}

/// Start a separate turn for a waiting message. Settings, sign-in and consent are checked again.
fn start_queued_turn(
    location: &ThreadLocation,
    live: &OnceCell<Arc<PosixLock>>,
    capture_stderr: bool,
) -> Result<bool, Fail> {
    let order = Order {
        thread: Some(location.display_name()?),
        ..Order::default()
    };
    let turn_plan = plan(&order)?;
    if let Some(who) = &turn_plan.new_provider {
        return Err(
            format!("{who} hasn't received this thread before and would be sent all of it; nothing was sent").into()
        );
    }
    if let Some(what) = &turn_plan.price_change {
        return Err(format!("{what}; nothing was sent").into());
    }
    run_turn(turn_plan, &order, live, capture_stderr, |_| {}, || {})
}

/// Run one turn. Returns `false` if the same request was already carried out.
fn run_turn(
    mut p: Plan,
    order: &Order,
    live: &OnceCell<Arc<PosixLock>>,
    capture_stderr: bool,
    mut hear: impl FnMut(&Record) + 'static,
    ready: impl FnOnce() + 'static,
) -> Result<bool, Fail> {
    reject_private_input(p.settled.cfg.pages.is_some(), order)?;
    if let Some(e) = &order.job {
        // A subagent is limited to the intersection of its role limits and what remains of its
        // lead's limits.
        let limits = p.settled.cfg.limits.get_or_insert_default();
        limits.max_requests = limits.max_requests.min(e.requests);
        if let Some(tool_calls) = e.tool_calls {
            limits.max_tool_calls = limits.max_tool_calls.min(tool_calls);
        }
        limits.max_wall_seconds = limits.max_wall_seconds.min(e.seconds);
        limits.max_searches = limits.max_searches.min(e.searches);
        if let Some(view) = &mut p.settled.cfg.view {
            view.held = true;
        }
    }
    let ThreadLocation { role, dir, .. } = &p.location;
    let go = order
        .say
        .as_deref()
        .map_or(RunAction::Resend, RunAction::Say);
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
    let extras = RunOptions {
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
        capture_stderr,
        with: order.with.clone(),
        offers: order.job.as_ref().map_or(Vec::new(), |e| e.offers.clone()),
    };
    let op = random_hex()?;
    let found = if p.taken {
        Ok(())
    } else {
        routes::find_files(&p.settled.cfg.route)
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
            &p.location,
            Fail {
                code: if begun { 1 } else { 2 },
                error,
                hint: None,
            },
            begun,
        )),
    }
}

/// Payload passed to `skein --worker` on standard input to execute a detached turn in a fresh
/// process.
#[derive(Serialize, Deserialize)]
struct WorkerJob {
    thread: Option<String>,
    role: Option<String>,
    name: Option<String>,
    route: Option<String>,
    effort: Option<String>,
    delegation: Option<String>,
    after: Option<u64>,
    folder: PathBuf,
    moves: bool,
    say: Option<String>,
    by: Option<Speaker>,
    piped: Option<String>,
    pictures: Vec<Picture>,
    accept_unknown_cost: bool,
    told: Vec<String>,
    with: Vec<String>,
    clarify: bool,
    /// Terms validated by the parent before detaching; the worker fails closed if they drift.
    expected_terms: Terms,
    /// Thread terms observed by the parent before detaching (`None` for a new thread or one without
    /// terms).
    expected_seen: Option<Terms>,
}

/// Hand the work over to a fresh `skein --worker` process in its own session, so closing the
/// terminal does not end the work, and Rust threads started earlier cannot make the child unsafe
/// after `fork`. Returns once the message has been recorded or work has resumed.
fn detach_work(p: Plan, order: &Order) -> Result<(), Fail> {
    let os_error = |what: &str, error: std::io::Error| Fail::from(format!("{what}: {error}"));
    let cleanup_new_dir = || {
        if order.thread.is_none() && !p.location.dir.join(journal::FILE).is_file() {
            let _ = std::fs::remove_dir(&p.location.dir);
        }
    };
    let me = match std::env::current_exe() {
        Ok(me) => me,
        Err(e) => {
            cleanup_new_dir();
            return Err(os_error("start the work", e));
        }
    };
    if !me.exists() {
        cleanup_new_dir();
        return Err(Fail::from(
            "Skein was upgraded or moved; run the command again",
        ));
    }
    let folder = if order.folder.is_relative() {
        std::env::current_dir()
            .map(|cwd| cwd.join(&order.folder))
            .unwrap_or_else(|_| order.folder.clone())
    } else {
        order.folder.clone()
    };
    let (thread, role, name, after) = if order.thread.is_some() {
        // Prefer the canonical thread directory path so that specialist and lead role collisions
        // are impossible.
        let target = p
            .location
            .dir
            .to_str()
            .map(str::to_string)
            .unwrap_or_else(|| {
                format!(
                    "{}:{}",
                    p.location.lead_role.as_deref().unwrap_or(&p.location.role),
                    p.location.name
                )
            });
        (Some(target), None, None, order.after)
    } else {
        (
            None,
            Some(p.location.role.clone()),
            Some(p.location.name.clone()),
            order.after.or(Some(0)),
        )
    };
    let job = WorkerJob {
        thread,
        role,
        name,
        route: order.route.clone(),
        effort: order.effort.clone(),
        delegation: order.delegation.clone(),
        after,
        folder,
        moves: order.moves,
        say: order.say.clone(),
        by: order.by,
        piped: order.piped.clone(),
        pictures: order.pictures.clone(),
        accept_unknown_cost: order.accept_unknown_cost,
        told: order.told.clone(),
        with: order.with.clone(),
        clarify: order.clarify,
        expected_terms: p.settled.terms.clone(),
        expected_seen: p.seen.clone(),
    };
    let payload = match serde_json::to_vec(&job) {
        Ok(payload) => payload,
        Err(e) => {
            cleanup_new_dir();
            return Err(Fail::failed(e.to_string()));
        }
    };
    // Flush buffers before spawning so caller output stays ordered.
    let _ = std::io::stdout().flush();
    let _ = std::io::stderr().flush();
    let mut cmd = Command::new(&me);
    cmd.arg("--worker")
        .current_dir("/")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    // SAFETY: `setsid` is async-signal-safe per POSIX and places the worker in its own session
    // before `exec`, so closing the terminal or signaling the caller does not stop active work.
    unsafe {
        cmd.pre_exec(|| {
            if libc::setsid() == -1 {
                return Err(std::io::Error::last_os_error());
            }
            Ok(())
        });
    }
    let mut child = match cmd.spawn() {
        Ok(child) => child,
        Err(e) => {
            cleanup_new_dir();
            return Err(os_error("start the work", e));
        }
    };
    if let Some(mut stdin) = child.stdin.take() {
        // If the worker rejected its input early, it reports the reason on `stdout`.
        let _ = stdin.write_all(&payload);
    }
    let Some(mut hears) = child.stdout.take() else {
        let _ = child.wait();
        cleanup_new_dir();
        return Err(Fail::failed("the worker exited before reporting a result").hint("skein list"));
    };
    let mut first = [0];
    let read = loop {
        match hears.read(&mut first) {
            Ok(n) => break n,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(_) => break 0,
        }
    };
    if read == 1 && first == *b"+" {
        return Ok(());
    }
    let mut rest = String::new();
    let _ = hears.read_to_string(&mut rest);
    let status = child.wait().ok();
    cleanup_new_dir();
    let all = if read == 1 {
        format!("{}{rest}", first[0] as char)
    } else {
        rest
    };
    let mut lines = all.lines();
    let (Some(code), Some(error)) = (lines.next().and_then(|c| c.parse().ok()), lines.next())
    else {
        let error = status
            .and_then(|st| {
                st.signal().map(follow::ProcessExit::Signaled).or_else(|| {
                    st.code()
                        .filter(|&c| c != 0)
                        .map(follow::ProcessExit::Exited)
                })
            })
            .map(follow::ProcessExit::describe)
            .unwrap_or_else(|| "the worker exited before reporting a result".to_string());
        return Err(Fail::failed(error).hint("skein list"));
    };
    let hint = lines.next().filter(|h| !h.is_empty()).map(str::to_string);
    Err(Fail {
        code,
        error: error.to_string(),
        hint,
    })
}

/// Install a concise, sanitized panic hook for detached workers so panics are recorded into
/// `worker.err` (fd 2) without dumping raw environment data or unbounded backtraces.
fn install_worker_panic_hook() {
    std::panic::set_hook(Box::new(|info| {
        let message = if let Some(s) = info.payload().downcast_ref::<&str>() {
            *s
        } else if let Some(s) = info.payload().downcast_ref::<String>() {
            s.as_str()
        } else {
            "worker panicked"
        };
        let where_at = info
            .location()
            .map(|loc| format!(" ({}:{})", loc.file(), loc.line()))
            .unwrap_or_default();
        let _ = writeln!(
            std::io::stderr(),
            "panic: {}{where_at}",
            single_line(message)
        );
    }));
}

/// Entry point for `skein --worker`: run a detached turn in a fresh process.
///
/// Moves the readiness pipe from standard output to a private `FD_CLOEXEC` descriptor, reads the
/// JSON `WorkerJob` from standard input, closes all inherited descriptors, verifies that the
/// planned terms still match, and executes the turns.
pub fn run_worker() -> Result<i32, Fail> {
    let tells_fd = unsafe { libc::fcntl(1, libc::F_DUPFD_CLOEXEC, 3) };
    if tells_fd < 0 {
        return Err(format!("start the work: {}", std::io::Error::last_os_error()).into());
    }
    let tells = Rc::new(RefCell::new(Some(unsafe { File::from_raw_fd(tells_fd) })));
    let keep_fd = tells_fd;
    let thread_dir: Rc<RefCell<Option<PathBuf>>> = Rc::new(RefCell::new(None));
    // Hold `live` across post-turn `worker.err` cleanup or unrecorded-error flush, so that
    // `worker.err` is never modified or unlinked without owning the thread's `live` lock.
    let mut live = OnceCell::new();
    let done = (|| -> Result<(), Fail> {
        let null = File::options()
            .read(true)
            .write(true)
            .open("/dev/null")
            .map_err(|e| format!("/dev/null: {e}"))?;
        // Redirect stdout and stderr immediately so nothing can pollute the readiness pipe.
        if unsafe { libc::dup2(null.as_raw_fd(), 1) < 0 || libc::dup2(null.as_raw_fd(), 2) < 0 } {
            return Err(format!("start the work: {}", std::io::Error::last_os_error()).into());
        }
        let mut raw = Vec::new();
        std::io::stdin()
            .read_to_end(&mut raw)
            .map_err(|e| format!("standard input: {e}"))?;
        if unsafe { libc::dup2(null.as_raw_fd(), 0) < 0 } {
            return Err(format!("start the work: {}", std::io::Error::last_os_error()).into());
        }
        if null.as_raw_fd() > 2 {
            drop(null);
        } else {
            // If `--worker` was invoked manually with fd 0..=2 closed, keep the reopened stdio
            // descriptor alive.
            std::mem::forget(null);
        }
        close_inherited_fds(keep_fd)?;
        install_signal_handlers();
        install_worker_panic_hook();
        let job: WorkerJob = serde_json::from_slice(&raw)
            .map_err(|e| format!("invalid worker request (Skein may have been upgraded): {e}"))?;
        drop(raw);
        let order = Order {
            role: job.role,
            route: job.route,
            effort: job.effort,
            delegation: job.delegation,
            thread: job.thread,
            name: job.name,
            after: job.after,
            folder: job.folder,
            moves: job.moves,
            say: job.say,
            by: job.by,
            piped: job.piped,
            pictures: job.pictures,
            accept_unknown_cost: job.accept_unknown_cost,
            detach: true,
            told: job.told,
            job: None,
            with: job.with,
            clarify: job.clarify,
        };
        let turn_plan = plan(&order)?;
        if !turn_plan.taken
            && (turn_plan.settled.terms != job.expected_terms
                || turn_plan.seen != job.expected_seen)
        {
            return Err("the thread or settings changed before work started; try again".into());
        }
        *thread_dir.borrow_mut() = Some(turn_plan.location.dir.clone());
        let ready_pipe = Rc::clone(&tells);
        run_turns(
            turn_plan,
            &order,
            &mut live,
            true,
            |_| {},
            move || {
                if let Some(mut pipe) = ready_pipe.borrow_mut().take() {
                    let _ = pipe.write_all(b"+");
                }
            },
        )
    })();
    if let Err(f) = &done {
        if let Some(mut pipe) = tells.borrow_mut().take() {
            // Error occurred before `ready`; only clean `worker.err` if this worker acquired
            // `live`.
            if live.get().is_some() {
                if let Some(dir) = thread_dir.borrow().as_ref() {
                    follow::clear_worker_stderr(dir);
                }
            }
            let _ = pipe.write_all(
                format!(
                    "{}\n{}\n{}",
                    f.code,
                    single_line(&f.error),
                    single_line(f.hint.as_deref().unwrap_or(""))
                )
                .as_bytes(),
            );
        } else if live.get().is_some() {
            if let Some(dir) = thread_dir.borrow().as_ref() {
                // Error occurred after `ready` while still holding `live`. If the journal recorded
                // a clean `Record::End`, remove `worker.err`; otherwise record the error to
                // `worker.err` before releasing `live`.
                let recorded_cleanly = journal::read(dir)
                    .ok()
                    .is_some_and(|(t, tail)| tail == Tail::Clean && !events::ending(&t).broke_off);
                if recorded_cleanly {
                    follow::clear_worker_stderr(dir);
                } else {
                    let _ = writeln!(std::io::stderr(), "{}", single_line(&f.error));
                }
            }
        }
    }
    drop(live);
    Ok(done.map_or_else(|f| f.code, |()| 0))
}

/// Close all inherited file descriptors above 2 except `keep_fd`, so that a program reading the
/// command's output sees end-of-file when the caller exits.
fn close_inherited_fds(keep_fd: i32) -> Result<(), Fail> {
    let open: Vec<i32> = std::fs::read_dir("/dev/fd")
        .map_err(|e| format!("/dev/fd: {e}"))?
        .filter_map(|e| e.ok()?.file_name().to_str()?.parse().ok())
        .collect();
    for fd in open.into_iter().filter(|&fd| fd > 2 && fd != keep_fd) {
        unsafe { libc::close(fd) };
    }
    Ok(())
}

/// Follows the output and forwards Ctrl-C to the worker.
struct OutputFollower {
    terminal: TerminalOutput,
    dir: PathBuf,
    asked: bool,
}

impl Listener for OutputFollower {
    fn receive(&mut self, _: &Thread, news: FollowUpdate) -> Result<(), String> {
        match news {
            FollowUpdate::Event { event, .. } => self.terminal.event(&event),
            FollowUpdate::Partial { text, .. } => self.terminal.partial(text),
            FollowUpdate::State {
                working: Err(e), ..
            }
            | FollowUpdate::State { tail: Err(e), .. } => return Err(e),
            FollowUpdate::PartialReasoning { .. } | FollowUpdate::State { .. } => {}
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
        /// The engine refuses to continue until the user accepts unknown costs
        /// (`Spend::may_send_request`).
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

    pub fn command(self, argument: &str) -> String {
        let flag = if self
            == (Self::Retry {
                accept_unknown_cost: true,
            }) {
            " --accept-unknown-cost"
        } else {
            ""
        };
        format!("skein {}{flag} {argument}", self.name())
    }
}

/// Whether the estimated cost has reached the stop line of the role, so that no request can be sent
/// until it is raised. As in the engine, this applies only while the thread uses a metered route,
/// for which `spent` is known.
fn is_at_stop_line(location: &ThreadLocation, t: &Thread, spent: &Spend) -> bool {
    let stop = || {
        let (config, terms) = (home().ok()?.join(".config/skein"), t.terms()?);
        let role = role::open(&config, &location.role, Path::new(&terms.folder)).ok()?;
        spent.is_at_stop_line(&role.parts().2).ok()
    };
    stop() == Some(true)
}

pub fn resume(
    location: &ThreadLocation,
    t: &Thread,
    tail: &Result<Tail, String>,
) -> Option<Resume> {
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
                .and_then(|_| Spend::of_all(t, &location.dir).ok())
        };
        spent.get_or_init(read).as_ref()
    };
    if !matches!(tail, Ok(Tail::Clean | Tail::Torn { .. }))
        || t.next() == Next::WaitAnswer
        || (t.next() == Next::Wait && notes::waiting(&location.dir, Some(t)).is_empty())
        || (is_limited && spent().is_some_and(|spent| is_at_stop_line(location, t, spent)))
        || location.path.is_some()
    {
        return None;
    }
    let context = skein::context_usage::of_thread(t);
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
    if too_much && t.next() != Next::Wait && skein::context_usage::can_be_shortened(&context) {
        return Some(Resume::Shorten);
    }
    // Threads recorded by older versions may have no terms, so no command can resume them; they
    // need the user's next message.
    t.terms()?;
    let accept_unknown_cost = spent().is_some_and(|spent| spent.estimate() == Ok(None));
    Some(Resume::Retry {
        accept_unknown_cost,
    })
}

/// Add a suggested command to a failure. `begun`: the turn was recorded, so the suggestion is
/// based on the thread and not on the error, which can contain text from a provider.
pub fn with_hint(location: &ThreadLocation, f: Fail, begun: bool) -> Fail {
    let name = location.command_argument();
    if !begun && (f.error == journal::COPY || events::code(&f.error) == Some("live_not_writable")) {
        // Files that are shared with a copy cannot be written, but the thread can be copied.
        return f.hint(format!("skein fork {name}"));
    }
    if journal::in_use(&location.dir) == Ok(true) {
        return f.hint(format!("skein show -f {name}"));
    }
    let (t, tail) = match journal::read(&location.dir) {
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
        hint: resume(location, &t, &tail).map(|r| r.command(&name)),
        ..f
    }
}

/// Report the result of a turn to the user who waited for it.
pub fn report_result(location: &ThreadLocation, ending: &CommandEnding) -> Result<i32, Fail> {
    let error = match ending {
        CommandEnding::Finished => return Ok(0),
        CommandEnding::NeedsAnswer(id) => {
            write_stderr(&format!(
                "  answer with: skein answer {} --id {id} ...",
                location.command_argument()
            ));
            return Ok(0);
        }
        CommandEnding::Stopped(Reason::Owner, _, _) => "stopped",
        CommandEnding::Stopped(Reason::BrokeOff, why, failure) => {
            if let Some(Failure::Process { detail, stderr, .. }) = failure {
                write_stderr(detail);
                if let Some(text) = stderr {
                    write_stderr(&format!("  {}", single_line(text)));
                }
            }
            why
        }
        CommandEnding::Failed(why, _) | CommandEnding::Stopped(_, why, _) => why,
    };
    Err(with_hint(
        location,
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
        let mut metadata: libc::stat = std::mem::zeroed();
        if libc::fstat(0, &mut metadata) != 0 {
            0
        } else {
            metadata.st_mode & libc::S_IFMT
        }
    };
    if ![libc::S_IFIFO, libc::S_IFREG, libc::S_IFSOCK].contains(&kind) {
        return Ok(None);
    }
    let mut poll = libc::pollfd {
        fd: 0,
        events: libc::POLLIN,
        revents: 0,
    };
    if unsafe { libc::poll(&mut poll, 1, 3000) } == 0 {
        write_stderr("waiting for standard input; if there is none, add </dev/null");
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
fn order(g: &Arguments) -> Result<Order, Fail> {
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
        delegation: g.value("--delegate").map(str::to_string),
        name: g.value("-n").map(str::to_string),
        after,
        folder,
        moves: g.value("-C").is_some(),
        accept_unknown_cost: g.has_flag("--accept-unknown-cost"),
        detach: g.has_flag("-d"),
        told: g.values_of("--told").to_vec(),
        with: g.values_of("-w").to_vec(),
        clarify: g.has_flag("--clarify"),
        pictures: g
            .values_of("-p")
            .iter()
            .map(|p| Picture::read(Path::new(p)))
            .collect::<Result<_, _>>()?,
        ..Order::default()
    })
}

/// Put the question or piped input into the order. `-` reads the message from standard input, and
/// `--typed` records it as typed by the user rather than piped.
fn add_message(g: &Arguments, question: &str, order: &mut Order) -> Result<(), Fail> {
    if question == "-" {
        order.say = Some(piped()?.ok_or("standard input doesn't contain a question")?);
        order.by = Some(if g.has_flag("--typed") {
            Speaker::Owner
        } else {
            Speaker::Piped
        });
    } else if g.has_flag("--typed") {
        return Err("--typed requires -".into());
    } else if question.trim().is_empty() {
        return Err("the question is empty".into());
    } else {
        (order.say, order.by, order.piped) =
            (Some(question.to_string()), Some(Speaker::Owner), piped()?);
    }
    Ok(())
}

/// `skein ask`: start a new thread with the given question.
pub fn ask(g: &Arguments) -> Result<i32, Fail> {
    let mut order = order(g)?;
    if order.after.is_some_and(|n| n > 0) || (order.after.is_some() && order.name.is_none()) {
        return Err("for a new thread, --after requires -n and the value 0".into());
    }
    add_message(g, &g.operands[0], &mut order)?;
    begin(&order)
}

/// `skein reply`: add a message to an existing thread, or queue it while the thread is working.
pub fn reply(g: &Arguments) -> Result<i32, Fail> {
    let mut order = Order {
        thread: Some(g.operands[0].clone()),
        ..order(g)?
    };
    add_message(g, &g.operands[1], &mut order)?;
    let until = Instant::now() + Duration::from_secs(2);
    loop {
        if let Some(code) = queue_message(&order, g.has_flag("--later"))? {
            return Ok(code);
        }
        match begin(&order) {
            // A worker holds its lock slightly longer than it reads messages. Nothing has been
            // recorded or sent at that point, so trying again is safe.
            Err(f) if f.error == journal::OTHER_WRITER && Instant::now() < until => {
                std::thread::sleep(Duration::from_millis(20))
            }
            done => return done,
        }
    }
}

/// Subagents with web access receive the user's message, but nothing that comes from files or
/// programs.
fn reject_private_input(outside: bool, order: &Order) -> Result<(), Fail> {
    if outside && order.job.is_none() && (order.piped.is_some() || !order.pictures.is_empty()) {
        return Err("this subagent has web access, so it accepts only text messages, not images or piped input".into());
    }
    Ok(())
}

/// Queue a message for a thread that is working. Returns `None` if it is not working, so that the
/// message is handled as an ordinary reply.
fn queue_message(order: &Order, later: bool) -> Result<Option<i32>, Fail> {
    let (Some(name), Some(text)) = (&order.thread, &order.say) else {
        return Ok(None);
    };
    let location = threads::find_thread(name)?;
    // If this cannot be determined, the ordinary reply reports the reason.
    if location.path.is_some() || !follow::reads_notes(&location.dir) {
        return Ok(None);
    }
    let (t, _) = journal::read(&location.dir)?;
    reject_private_input(t.terms().is_some_and(Terms::outside), order)?;
    let same = |s: &str, p: &Option<String>, seen: &[Picture]| {
        s == text && *p == order.piped && *seen == *order.pictures
    };
    // The application may send the same request twice. It is counted once.
    let again = order.after.is_some_and(|n| {
        t.has_said(n, (text, order.piped.as_deref(), &order.pictures))
            || notes::waiting(&location.dir, None)
                .iter()
                .any(|w| w.after == Some(n) && same(&w.text, &w.piped, &w.pictures))
    });
    let more = order.route.is_some()
        || order.effort.is_some()
        || order.delegation.is_some()
        || order.moves
        || order.accept_unknown_cost;
    if !again && (more || !order.with.is_empty()) {
        let what = "this thread is working; -m, -e, --delegate, -w, -C and --accept-unknown-cost can be used once it is done";
        return Err(Fail::from(what).hint(format!("skein show -f {}", location.command_argument())));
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
        let id = notes::leave(&location.dir, &words)?;
        // If the worker has ended in the meantime, the message may not have been read.
        if !follow::reads_notes(&location.dir) && notes::take_back(&location.dir, &id)? {
            return Ok(None);
        }
        left = Some(id);
    }
    if order.detach {
        return write_stdout(&format!("{}\n", location.display_name()?))
            .map(|()| Some(0))
            .map_err(Fail::from);
    }
    let when = if later {
        "when it is done"
    } else {
        "before its next step"
    };
    write_stderr(&format!(
        "{} is working and will read this {when}",
        location.name
    ));
    install_signal_handlers();
    let mut window = OutputFollower {
        terminal: TerminalOutput::new(None, &location.name),
        dir: location.dir.clone(),
        asked: false,
    };
    follow::follow(&location.dir, t.records.len() as u64, true, &mut window)?;
    let code = window
        .terminal
        .ending
        .as_ref()
        .map_or(Ok(0), |e| report_result(&location, e))?;
    // A subagent ends after answering its lead and does not start another turn.
    if notes::waiting(&location.dir, None)
        .iter()
        .any(|w| Some(&w.id) == left.as_ref())
    {
        let hint = format!("skein retry {}", location.command_argument());
        return Err(Fail::failed(
            "the thread finished before reading this message, which is still queued",
        )
        .hint(hint));
    }
    Ok(Some(code))
}

/// Withdraw the last unread message and print it with its piped input.
pub fn unsend(g: &Arguments) -> Result<i32, Fail> {
    let location = threads::find_thread(&g.operands[0])?;
    // Messages that a crashed worker had taken are queued again, if the thread is idle.
    if !follow::at_work(&location.dir)? {
        let (_held, j) = lock_thread(&location)?;
        notes::recover(&location.dir, j.thread())?;
    }
    let mut all = notes::waiting(&location.dir, None);
    all.retain(|n| g.value("--note").is_none_or(|id| n.id == id));
    match all.pop() {
        Some(n) if notes::take_back(&location.dir, &n.id)? => {
            if !n.pictures.is_empty() {
                let names: Vec<&str> = n.pictures.iter().map(|p| p.name.as_str()).collect();
                write_stderr(&format!("attachments were not kept: {}", names.join(", ")));
            }
            let piped = n.piped.map_or(String::new(), |p| {
                format!("\n{}\n", p.trim_end_matches('\n'))
            });
            write_stdout(&format!("{}\n{piped}", n.text))
                .map(|()| 0)
                .map_err(Fail::from)
        }
        _ => Err("there are no unread messages".into()),
    }
}

/// The main function of a subagent process. The lead reads the result from the subagent's journal;
/// only a failure to start is reported here. The subagent ends when its lead does.
pub fn run_subagent() -> Result<i32, Fail> {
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
    let lead_role = if !job.lead_role.is_empty() {
        job.lead_role.clone()
    } else {
        lead.role().unwrap_or(&job.role).to_string()
    };
    let config = home()?.join(".config/skein");
    let sender_folder = Path::new(&sender.folder);
    // Re-verify delegation policy inside the child process, as defense in depth against
    // configuration drift.
    if job.role != lead_role {
        let lead_cfg = role::open(&config, &lead_role, sender_folder)?;
        let spec_cfg = role::open(&config, &job.role, sender_folder)?;
        if !job.by_user {
            if !lead_cfg.auto_delegate {
                return Err("role_selection_disabled: automatic specialist role selection is disabled for this role".into());
            }
            if !lead_cfg.delegate_roles.iter().any(|r| r == &job.role) {
                return Err(format!(
                    "role_not_allowed: role {:?} is not allowed for delegation by role {:?}",
                    job.role, lead_role
                )
                .into());
            }
        }
        if spec_cfg.from == role::From::Project
            && !role::is_project_role_opted_in(
                &lead_cfg.allow_project_roles,
                &job.role,
                sender_folder,
            )
        {
            return Err(format!(
                "project_role_not_opted_in: project role {:?} requires explicit user opt-in in allow_project_roles",
                job.role
            )
            .into());
        }
    }
    let dir = subagents::subagent_directory(&job.lead, &job.name);
    let is_new = !dir.join(journal::FILE).is_file();
    let order = Order {
        thread: (!is_new).then(|| format!("{lead_role}:{}", subagents::qualified_name(&dir))),
        role: Some(job.role.clone()),
        route: job.route.clone(),
        effort: job.effort.clone(),
        folder: PathBuf::from(&sender.folder),
        say: Some(job.task.clone()),
        by: Some(Speaker::Lead),
        piped: job.given.clone(),
        accept_unknown_cost: job.accept_unknown_cost,
        job: Some(job.clone()),
        ..Order::default()
    };
    let mut turn_plan = plan(&order)?;
    // Intersect parent permissions with specialist restrictions and fail closed if the lead role
    // cannot be read.
    let lead_role_cfg = role::open(&config, &lead_role, sender_folder)?;
    let (lead_view, lead_limits, lead_stop, _) = lead_role_cfg.parts();
    if !lead_role_cfg
        .routes
        .contains(&turn_plan.settled.terms.route.name)
    {
        return Err(format!(
            "route {:?} is not authorized by lead role {:?}",
            turn_plan.settled.terms.route.name, lead_role
        )
        .into());
    }
    if !job.route_explicit {
        let route_name = &turn_plan.settled.terms.route.name;
        let recorded_allows = sender
            .access
            .subagent_models
            .iter()
            .any(|m| m == route_name);
        let lead_allowed_subagent = recorded_allows
            || match lead_role_cfg.parts().3 {
                Some(explicit) => explicit.contains(route_name),
                None => route_name == &sender.route.name || !turn_plan.settled.cfg.spends_money(),
            };
        if !lead_allowed_subagent {
            return Err(format!(
                "route {route_name:?} is not authorized for subagents by lead role {lead_role:?}"
            )
            .into());
        }
    }
    if let Some(view) = &mut turn_plan.settled.cfg.view {
        if job.role != lead_role {
            let intersected_reads =
                role::intersect_canonical_paths(&sender.access.reads, &view.read);
            if intersected_reads.is_empty() {
                return Err("specialist role shares no readable directories with the lead".into());
            }
            let intersected_writes = if job.changes {
                let w = role::intersect_canonical_paths(&sender.access.writes, &view.write);
                if w.is_empty() {
                    return Err(
                        "specialist role shares no writable directories with the lead".into(),
                    );
                }
                w
            } else {
                Vec::new()
            };
            view.read = intersected_reads.clone();
            view.write = intersected_writes.clone();
            turn_plan.settled.terms.access.reads = intersected_reads;
            turn_plan.settled.terms.access.writes = intersected_writes;
        }
        if let Some(lv) = lead_view {
            view.timeout_seconds = view.timeout_seconds.min(lv.timeout_seconds);
            view.max_output_bytes = view.max_output_bytes.min(lv.max_output_bytes);
        }
    }
    // Online subagents also inherit tightened timeout/output bounds from the lead's view.
    if let (Some(pages), Some(lv)) = (&mut turn_plan.settled.cfg.pages, lead_view) {
        pages.timeout_seconds = pages.timeout_seconds.min(lv.timeout_seconds);
        pages.max_output_bytes = pages.max_output_bytes.min(lv.max_output_bytes);
    }
    // Intersect turn limits with lead role limits as well.
    let limits = turn_plan.settled.cfg.limits.get_or_insert_default();
    limits.max_requests = limits.max_requests.min(lead_limits.max_requests);
    limits.max_tool_calls = limits.max_tool_calls.min(lead_limits.max_tool_calls);
    limits.max_wall_seconds = limits.max_wall_seconds.min(lead_limits.max_wall_seconds);
    limits.max_searches = limits.max_searches.min(lead_limits.max_searches);
    // Tighter spending threshold wins, so a specialist can never raise the shared stop line. The
    // default stop is materialized first when the specialist has no explicit `stop` field.
    if turn_plan.settled.cfg.spends_money() || turn_plan.settled.cfg.search.is_some() {
        let spec_stop = turn_plan.settled.cfg.stop.get_or_insert_default();
        if let (Ok((lw, ls)), Ok((sw, ss))) = (lead_stop.amounts(), spec_stop.amounts()) {
            if lw < sw {
                spec_stop.warn_usd = lead_stop.warn_usd.clone();
            }
            if ls < ss {
                spec_stop.stop_usd = lead_stop.stop_usd.clone();
            }
            if let Ok((fw, fs)) = spec_stop.amounts() {
                if fw > fs {
                    spec_stop.warn_usd = spec_stop.stop_usd.clone();
                }
            }
        }
    }
    // Final invariant check: a subagent never gets more access than its lead, even if settings
    // changed.
    let own = &turn_plan.settled.terms;
    let covered = |allowed: &[String], path: &str| {
        allowed
            .iter()
            .any(|dir| Path::new(path).starts_with(Path::new(dir)))
    };
    if own
        .access
        .reads
        .iter()
        .any(|r| !covered(&sender.access.reads, r))
        || own
            .access
            .writes
            .iter()
            .any(|w| !covered(&sender.access.writes, w))
    {
        return Err("the role now allows more access than the lead has".into());
    }
    if let Some(who) = &turn_plan.new_provider {
        return Err(format!(
            "{who} hasn't received this subagent's thread before; nothing was sent"
        )
        .into());
    }
    if let Some(what) = &turn_plan.price_change {
        return Err(format!(
            "{what}; nothing was sent, and only the user can continue this subagent"
        )
        .into());
    }
    // Messages queued for later remain queued. Handling them here would delay the lead and replace
    // the answer it is waiting for.
    run_turn(turn_plan, &order, &OnceCell::new(), false, |_| {}, || {}).map(|_| 0)
}

/// `skein answer`: record an answer to an open persistent question and resume the thread.
///
/// Rejects stale or mismatched question IDs, and requires an explicit `--choice N` for permission
/// requests so consent is never inferred from free text.
pub fn answer_question(g: &Arguments) -> Result<i32, Fail> {
    let location = threads::find_thread(&g.operands[0])?;
    if location.role.is_empty() {
        return Err(
            Fail::from("this thread has no role, so it can only be displayed")
                .hint(format!("skein show {}", location.command_argument())),
        );
    }
    if location.path.is_some() {
        return Err(
            Fail::from("this thread is outside Skein's thread directory")
                .hint(format!("skein fork {}", location.command_argument())),
        );
    }
    let choice = match g.value("--choice") {
        Some(raw) => {
            let number: usize = raw
                .parse()
                .map_err(|_| format!("--choice requires a 1-based option number, not {raw:?}"))?;
            if number == 0 {
                return Err("--choice numbers start at 1".into());
            }
            Some(number - 1)
        }
        None => None,
    };
    let explicit_id = g.value("--id");
    let operand_text = g.operands.get(1).map(|s| s.trim().to_string());
    let piped_text =
        if g.has_flag("--typed") || operand_text.as_deref().is_some_and(|s| !s.is_empty()) {
            None
        } else {
            piped()?
        };
    let raw_text = operand_text
        .filter(|s| !s.is_empty())
        .or(piped_text)
        .unwrap_or_default();

    let (open, after_record) = {
        let mut journal = Journal::open_existing(&location.dir, Some(&location.role))?;
        let Some(open) = journal.thread().open_ask().cloned() else {
            return Err(Fail::from(
                "stale_question: this thread has no open question",
            ));
        };
        if let Some(expected_id) = explicit_id {
            if open.id != expected_id {
                return Err(Fail::from(format!(
                    "stale_question: question {expected_id:?} is no longer open (current question is {:?})",
                    open.id
                )));
            }
        }
        if let Some(index) = choice {
            if index >= open.choices.len() {
                return Err(Fail::from(format!(
                    "invalid_choice: option {} does not exist (1..={})",
                    index + 1,
                    open.choices.len()
                )));
            }
        } else if open.kind == skein::journal::AskKind::Permission {
            return Err(Fail::from(
                "permission_requires_choice: permission requests require an explicit --choice N; free text cannot grant consent",
            ));
        } else if raw_text.trim().is_empty() {
            return Err(Fail::from(
                "empty_answer: provide --choice N or answer text",
            ));
        }

        let answer_text = if !raw_text.trim().is_empty() {
            raw_text
        } else if let Some(index) = choice {
            open.choices[index].0.clone()
        } else {
            String::new()
        };

        // Permission answers are typed; free text cannot reach this branch.
        let decision = (open.kind == skein::journal::AskKind::Permission).then(|| {
            choice
                .and_then(|index| open.choices.get(index))
                .map_or(skein::journal::PermissionDecision::Deny, |(label, _)| {
                    skein::journal::PermissionDecision::from_label(label)
                })
        });

        journal.append(Record::Answer {
            id: open.id.clone(),
            choice,
            text: answer_text.clone(),
            granted: None,
            decision,
        })?;
        if let Some(tool_id) = &open.tool_intent_id {
            let content = skein::clarify::format_answer_for_model(&open, choice, &answer_text);
            journal.append(Record::Receipt {
                id: tool_id.clone(),
                duration_ms: 0,
                outcome: skein::journal::Outcome::Tool(skein::journal::ToolResult {
                    ran: true,
                    error: None,
                    content,
                    used: None,
                }),
            })?;
        }
        let needs_resume = journal.thread().next() != Next::Wait;
        (open, needs_resume)
    };

    if !after_record {
        return Ok(0);
    }
    // Resume the thread from its recorded answer (respecting `-d` detach for UIs and scripts).
    let folder = match g.value("-C") {
        Some(dir) => PathBuf::from(dir),
        None => std::env::current_dir().map_err(|e| format!("current directory: {e}"))?,
    };
    let resume_order = Order {
        thread: Some(g.operands[0].clone()),
        detach: g.has_flag("-d"),
        folder,
        moves: g.value("-C").is_some(),
        accept_unknown_cost: g.has_flag("--accept-unknown-cost"),
        clarify: open.kind == skein::journal::AskKind::Choice,
        ..Order::default()
    };
    begin(&resume_order)
}

/// `skein retry`: continue a thread in its current state, without a new message.
pub fn retry(g: &Arguments) -> Result<i32, Fail> {
    begin(&Order {
        thread: Some(g.operands[0].clone()),
        ..order(g)?
    })
}

/// Start or continue a thread, following its output while it works.
fn begin(order: &Order) -> Result<i32, Fail> {
    let turn_plan = plan(order)?;
    let (settled, location, new_provider) = (
        turn_plan.settled.clone(),
        turn_plan.location.clone(),
        turn_plan.new_provider.clone(),
    );
    if turn_plan.taken {
        // The request was already carried out.
        return write_stdout(&format!("{}\n", location.display_name()?))
            .map(|()| 0)
            .map_err(Fail::from);
    }
    let began = Instant::now();
    let price_change = turn_plan.price_change.clone();
    let warned = new_provider.is_some() || price_change.is_some();
    let mut context = turn_plan.context;
    context.add(
        order.say.as_ref().map_or(0, String::len) + order.piped.as_ref().map_or(0, String::len),
    );
    context.estimated += order.pictures.len() as u64 * TOKENS;
    let limit = settled.cfg.route.context_tokens;
    let mut terminal = TerminalOutput::new(limit, &location.name);
    terminal.warn_about_context(context);
    let say_header = {
        let location = location.clone();
        move || {
            write_stderr(&header(&location.role, &settled.terms, &location.name));
            if settled.prompt_changed {
                write_stderr(&format!(
                    "  the prompt of role {} has changed; this thread keeps its original prompt",
                    location.role
                ));
            }
            if settled.tool_guidance_changed {
                write_stderr(&format!(
                    "  the local tool guidance has changed; this thread keeps its original guidance (use -C {} to adopt)",
                    settled.terms.folder
                ));
            }
            if let Some(who) = &new_provider {
                write_stderr(&format!(
                    "  {} hasn't received this thread before and is sent all of it",
                    single_line(who)
                ));
            }
            if let Some(what) = &price_change {
                write_stderr(&format!("  {what}"));
            }
            if !settled.cfg.excluded_subagent_routes.is_empty() {
                let list = settled
                    .cfg
                    .excluded_subagent_routes
                    .iter()
                    .map(|(name, reason)| format!("{name} ({})", single_line(reason)))
                    .collect::<Vec<_>>()
                    .join(", ");
                write_stderr(&format!("excluded unready subagent routes: {list}"));
            }
            if settled.cfg.web && settled.cfg.search.is_none() && !settled.cfg.subagent {
                let text = order.say.as_deref().unwrap_or("");
                let piped = order.piped.as_deref().unwrap_or("");
                if skein::web::written(text).is_empty() && skein::web::written(piped).is_empty() {
                    write_stderr(
                        "Web pages are enabled (can open URLs you share), but web search is off",
                    );
                }
            }
        }
    };
    let settled = turn_plan.settled.clone();
    if !order.detach {
        // From here on, Ctrl-C applies to the work, even if it arrives before the work has started.
        install_signal_handlers();
    }
    let after = turn_plan.after;
    // The header is printed before the work starts only when it warns about a provider or price.
    if warned {
        say_header();
    }
    detach_work(turn_plan, order)?;
    if order.detach {
        return write_stdout(&format!("{}\n", location.display_name()?))
            .map(|()| 0)
            .map_err(Fail::from);
    }
    if !warned {
        say_header();
    }
    let mut window = OutputFollower {
        terminal,
        dir: location.dir.clone(),
        asked: false,
    };
    let followed = follow::follow(&location.dir, after, true, &mut window);
    let watch = format!("skein show -f {}", location.command_argument());
    let done = match (followed, &window.terminal.ending) {
        (Err(e), _) => {
            Err(Fail::failed(format!("{e}; the thread may still be working")).hint(watch))
        }
        (Ok(()), Some(ending)) => report_result(&location, ending),
        (Ok(()), None) => {
            Err(Fail::failed("the output was closed; the thread continues to work").hint(watch))
        }
    };
    let terminal = window.terminal;

    // If nothing was started, there is no cost to report.
    if let Ok((t, _)) = journal::read(&location.dir) {
        let spend = Spend::of_all(&t, &location.dir).ok();
        // The cost shown is that of the thread and its subagents. The spending threshold also
        // includes the lead.
        let own = if subagents::lead(&location.dir).is_some() {
            Spend::of(&t).ok()
        } else {
            spend
        };
        if let Some(line) =
            terminal.footer(Some(&settled.terms), own, began.elapsed().as_secs_f32())
        {
            write_stderr(&line);
        }
        if let (Some(s), true) = (
            spend,
            settled.cfg.spends_money() || settled.cfg.search.is_some(),
        ) {
            let (warn, _) = settled.cfg.stop.clone().unwrap_or_default().amounts()?;
            if !matches!(s.estimate(), Ok(Some(e)) if e < warn) {
                write_stderr(&format!(
                    "the cost of this thread exceeds {warn} or can't be estimated"
                ));
            }
        }
    }
    match terminal.failed {
        Some(error) if done.is_ok() => Err(Fail::failed(error)),
        _ => done,
    }
}

/// The role and terms for the copy of a subagent when its lead is forked to `new_lead_role`:
/// limited to what both the subagent's own role and the new lead role allow.
fn subagent_terms(
    t: &Thread,
    orig_lead_role: &str,
    new_lead_role: &str,
    moved: Option<&Path>,
) -> Result<(String, Terms), String> {
    let old = t.terms().ok_or("it has no recorded permissions")?;
    let config = home()?.join(".config/skein");
    let folder = moved.unwrap_or(Path::new(&old.folder));
    let sub_role = t.role().unwrap_or(orig_lead_role);
    let is_specialist = sub_role != orig_lead_role;
    let target_role = if is_specialist {
        sub_role
    } else {
        new_lead_role
    };
    let lead_routes = role::routes(&config, new_lead_role, folder)?;
    let eligible_routes: Vec<String> = if is_specialist {
        let new_lead = role::open(&config, new_lead_role, folder)?;
        let spec = role::open(&config, sub_role, folder)?;
        if spec.from == role::From::Project
            && !role::is_project_role_opted_in(&new_lead.allow_project_roles, sub_role, folder)
        {
            return Err(format!(
                "project specialist role {sub_role:?} is not opted in on role {new_lead_role:?}"
            ));
        }
        lead_routes
            .into_iter()
            .filter(|r| spec.routes.contains(r))
            .collect()
    } else {
        lead_routes
    };
    if eligible_routes.is_empty() {
        return Err(format!(
            "specialist role {sub_role:?} shares no allowed routes with role {new_lead_role:?}"
        ));
    }
    let route = if eligible_routes.contains(&old.route.name) {
        Some(&old.route.name)
    } else {
        eligible_routes.first()
    };
    let requested = TermChanges {
        route: route.map(String::as_str),
        here: true,
        subagent: Some(Subagent::of(old)),
        ..TermChanges::default()
    };
    let mut settled = Terms::next_as_role(old, &config, target_role, requested, folder)?.terms;
    // Intersect specialist view with the new lead role's view so forking never widens file access.
    if is_specialist && !settled.outside() {
        let lead_settled = Terms::first(&config, new_lead_role, TermChanges::default(), folder)?;
        let reads = role::intersect_canonical_paths(
            &lead_settled.terms.access.reads,
            &settled.access.reads,
        );
        if reads.is_empty() && !settled.access.reads.is_empty() {
            return Err(format!(
                "specialist role {sub_role:?} shares no readable directories with role {new_lead_role:?}"
            ));
        }
        let writes = role::intersect_canonical_paths(
            &lead_settled.terms.access.writes,
            &settled.access.writes,
        );
        settled.access.reads = reads;
        settled.access.writes = writes;
    }
    Ok((target_role.to_string(), settled))
}

/// The copy of a subagent, prepared before anything is written.
struct SubagentCopy {
    name: String,
    from: PathBuf,
    role_and_terms: Option<(String, Terms)>,
    part: Option<Part>,
}

/// Read a thread completely. If part of it cannot be read, its cost is unknown, so it must not be
/// copied.
fn read_undamaged(dir: &Path) -> Result<Thread, String> {
    match journal::read(dir)? {
        (_, skein::frame::Tail::Corrupt { detail, .. }) => Err(format!("it is damaged: {detail}")),
        (t, _) => Ok(t),
    }
}

/// `skein fork -l`: the messages before which a copy can end. The first one is not included,
/// because nothing would remain.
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
        write_stdout(&format!("{}\n", json!({"skein_fork": 1, "messages": rows})))?;
        return Ok(0);
    }
    let times: Vec<String> = rows
        .iter()
        .map(|row| row["at"].as_u64().map_or(String::new(), threads::show_time))
        .collect();
    let times_wide = times.iter().map(|t| display_width(t)).max().unwrap_or(0);
    for (row, time) in rows.iter().zip(&times) {
        let time = pad_right(time, times_wide.max(16));
        let text = single_line(row["text"].as_str().unwrap_or("")).to_string();
        write_stdout(&format!("{:>4}  {time}  {text}\n", row["number"]))?;
    }
    if rows.is_empty() {
        write_stderr("This thread has only one message, so it can only be copied as a whole.");
    }
    Ok(0)
}

/// For each subagent, its directory and the part of it before message `number`, counted from 1.
/// `None`: the subagent did not exist yet or was still working on its first message.
type SubagentParts = Vec<(PathBuf, Option<Part>)>;

/// The part of a thread before message `number`, and the part of each subagent that had ended by
/// then. Working threads and subagents cannot be copied in part.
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
        let subagent_thread = read_undamaged(&sub)
            .map_err(|error| format!("subagent {name} can't be copied: {error}"))?;
        // Copy only the turns that had ended by then.
        let later = |at: &Option<u64>| at.is_some_and(|at| at > until);
        let known = subagent_thread
            .times
            .iter()
            .position(later)
            .unwrap_or(subagent_thread.records.len());
        let end = subagent_thread.end_of_last_turn(known);
        not_copied =
            not_copied
                .plus(&Spend::before(&subagent_thread))?
                .plus(&Spend::of_records(
                    &subagent_thread.records[end.unwrap_or(0)..],
                    &subagent_thread,
                )?)?;
        let part = end.map(|records| Part {
            records,
            not_copied: Spend::default(),
            also: subagent_thread.undone_after(records),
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

pub fn fork(g: &Arguments) -> Result<i32, Fail> {
    let from = threads::find_thread(&g.operands[0])?;
    // Check the thread first. A copy in the directory of the wrong role would not be usable.
    let (t, _) = journal::read(&from.dir)?;
    if g.has_flag("-l") || g.has_flag("-j") {
        return list_messages(&t, g.has_flag("-j"));
    }
    let Some(role) = t.role().filter(|r| *r == from.role) else {
        return Err(Fail::from(format!(
            "this thread belongs to {}",
            t.role()
                .map_or("no role".to_string(), |r| format!("role {r:?}"))
        ))
        .hint(format!("skein show {}", from.command_argument())));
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
        Some(_) if g.has_flag("-r") => {
            return Err(
                "-b and -r can't be combined; copy the thread with -b first, then copy the result with -r"
                    .into(),
            )
        }
        Some(number) => Some(part_before(&from.dir, &t, number)?),
        None => None,
    };
    let mut moved = None;
    // With another role, the copy is treated as if it had been started in that role in the same
    // directory. The original keeps its role.
    let other = match g.value("-r").filter(|r| *r != role) {
        Some(other) => {
            let config = home()?.join(".config/skein");
            let old = t
                .terms()
                .ok_or("this thread predates recorded permissions, so its role can't be changed")?;
            let folder = Path::new(&old.folder);
            // Anything that prevents the original from continuing, such as a moved directory, also
            // prevents this copy.
            let permission_role = old.origin.as_ref().map_or(role, |o| o.like.as_str());
            let can_continue = match &old.origin {
                None => Terms::next(Some(old), &config, role, TermChanges::default(), folder)
                    .map(|_| ()),
                // A project role or built-in role can have been removed or replaced. The user role
                // it inherits from determines the permissions.
                Some(_) => old.check_unchanged(&config, permission_role),
            };
            can_continue.map_err(|e| format!("{} can't continue at the moment: {e}", from.name))?;
            // A thread without file access is not tied to a directory, so the copy uses the current
            // one.
            let blind = old.access.reads.is_empty() && !old.outside();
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
            // Data read in one role must not be sent to providers that this role does not allow.
            if let Some(r) = routes.iter().find(|r| !allowed.contains(r)) {
                return Err(format!(
                    "role {other} allows route {r}, which role {permission_role} does not"
                )
                .into());
            }
            // The copy keeps the thread's route if the new role allows it, and otherwise takes the
            // first route that the role allows.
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
            let new = Terms::next_as_role(old, &config, other, requested, folder)?;
            if let Some(view) = &new.cfg.view {
                View::open(view, new.cfg.route.credential_file.as_deref()).map_err(
                    |e| match blind {
                        true => Fail::from(e).hint(format!(
                            "cd FOLDER && skein fork -r {other} {}",
                            from.command_argument()
                        )),
                        false => e.into(),
                    },
                )?;
            }
            if route.is_some() {
                write_stderr(&format!(
                    "role {other} doesn't allow {}; the copy uses {}",
                    old.route.name, new.terms.route.name
                ));
            }
            Some((other, new.terms))
        }
        None => None,
    };
    let new_role = other.as_ref().map(|o| o.0);
    // Copy the subagents too, because the thread refers to them. Their cost counts towards its
    // spending threshold, also if they cannot be copied.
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
        let subagent_thread = read_undamaged(&dir)
            .map_err(|error| format!("subagent {name} can't be copied: {error}"))?;
        let role_and_terms = new_role
            .map(|new_r| subagent_terms(&subagent_thread, role, new_r, moved.as_deref()))
            .transpose();
        match role_and_terms {
            Ok(role_and_terms) => copies.push(SubagentCopy {
                name,
                from: dir,
                role_and_terms,
                part: own,
            }),
            Err(e) => {
                let whole = part.get_or_insert_with(|| Part {
                    records: t.records.len(),
                    not_copied: Spend::before(&t),
                    also: Vec::new(),
                });
                whole.not_copied = whole.not_copied.plus(&Spend::of(&subagent_thread)?)?;
                write_stderr(&format!(
                    "  subagent {name} was not copied, but its cost still counts: {}",
                    single_line(&e)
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
            let to = subagents::subagent_directory(&to.dir, &sub.name);
            DirBuilder::new()
                .recursive(true)
                .mode(0o700)
                .create(&to)
                .map_err(|e| e.to_string())?;
            let new = sub
                .role_and_terms
                .as_ref()
                .map(|(r, t)| (r.as_str(), t.clone()));
            Journal::fork(&sub.from, &to, new, sub.part)
                .map_err(|e| format!("subagent {} can't be copied: {e}", sub.name))?;
        }
        Ok(())
    });
    done.inspect_err(|_| {
        // The directory was just created by this process and is not in use.
        let _ = std::fs::remove_dir_all(&to.dir);
    })?;
    write_stdout(&format!("{}\n", sanitize_text(&to.name)))?;
    Ok(0)
}

// ---- models and names ----

/// The efforts available on a route, with a description of each and the current one marked.
/// `recorded` is the effort of a thread without a pinned effort, regardless of the current route
/// file.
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

/// Extract display metadata (`model`, `payer`, `metered`, `context_tokens`) from raw route JSON
/// even when full validation or credential checks fail, so that `/model` can still show pricing and
/// billing.
fn fill_route_metadata(out: &mut Value, raw: &Value) {
    if let Some(model) = raw["model"].as_str().filter(|m| !m.trim().is_empty()) {
        out["model"] = json!(single_line(model));
    }
    if let Some(tokens) = raw["context_tokens"].as_u64().filter(|&t| t > 0) {
        out["context_tokens"] = json!(tokens);
    }
    let billing = raw["billing"].as_str();
    let metered = billing == Some("metered");
    out["metered"] = json!(metered);
    let payer = match billing {
        Some("subscription") if raw["claude_code"].is_string() => Some("Claude plan".to_string()),
        Some("subscription") => Some("ChatGPT plan".to_string()),
        Some("local") => Some("this computer".to_string()),
        Some("metered") => {
            // Prices are strings in the route file, and only values that parse as picos are
            // trusted, so an unknown price is reported rather than a wrong one.
            let input = raw["price"]["input_usd"]
                .as_str()
                .filter(|s| skein::price::picos(s).is_some());
            let output = raw["price"]["output_usd"]
                .as_str()
                .filter(|s| skein::price::picos(s).is_some());
            match (input, output) {
                (Some(i), Some(o)) => Some(format!("${i} in, ${o} out")),
                _ => Some("metered, price unknown".to_string()),
            }
        }
        _ => None,
    };
    if let Some(payer) = payer {
        out["payer"] = json!(payer);
    }
}

/// The routes a thread can use, with their effective efforts, or those for a new thread in the
/// given role. `effort` applies as if the user had pinned it. `others` adds routes that the role
/// does not allow yet, with the arguments needed for `skein add -r`.
fn choices(
    thread: Option<&ThreadLocation>,
    role: Option<&str>,
    effort: Option<&str>,
    others: bool,
) -> Result<Vec<Value>, Fail> {
    let config = home()?.join(".config/skein");
    if thread.is_some() && role.is_some() {
        return Err("a thread keeps its role; -r can't be combined with a thread".into());
    }
    let current = thread
        .map(|location| journal::read(&location.dir))
        .transpose()?
        .map(|(thread, _)| thread);
    let terms = current.as_ref().and_then(Thread::terms);
    let effort = effort
        .or(terms.and_then(Terms::pinned))
        .filter(|effort| *effort != UNPINNED);
    let here = match terms {
        Some(terms) => PathBuf::from(&terms.folder),
        None => std::env::current_dir().map_err(|e| format!("current directory: {e}"))?,
    };
    let role = thread
        .map(|location| location.role.as_str())
        .or(role)
        .unwrap_or_else(|| role::default_role(&config, &here));
    missing_role_error(&config, role, &here)?;
    let names = role::routes(&config, role, &here)?;
    let role_default = role::open(&config, role, &here)
        .ok()
        .and_then(|role| role.default_route().map(str::to_string));
    let saved = super::add::saved_lists();
    let one = |(_index, name): (usize, String)| {
        let parsed = role::settings(&config, role, Some(&name), &here);
        let read = parsed
            .as_ref()
            .map_err(|e| e.clone())
            .and_then(|s| routes::find_files(&s.0.route).map(|()| s.clone()))
            .map_err(|e| routes::route_problem(&config.join("routes"), &name, e));
        let own = parsed
            .as_ref()
            .ok()
            .and_then(|(c, _)| c.route.reasoning_effort.clone());
        let takes = parsed
            .as_ref()
            .map(|(c, _)| c.route.levels())
            .unwrap_or_default();
        // The current route is marked even if it is no longer usable.
        let is_default = role_default.as_deref() == Some(name.as_str());
        let selected = terms.map_or(is_default, |terms| terms.route.name == name);
        let recorded = terms
            .filter(|_| selected)
            .map(|terms| terms.route.effort.as_deref());
        let readiness = routes::route_readiness(&config, &name);
        let mut out = json!({"name": name, "about": null, "brief": null, "current": false, "selected": selected,
            "levels": effort_choices(takes, own, effort, recorded), "new_provider": null, "changed": null, "trouble": null,
            "trouble_kind": null, "model": null, "payer": null, "metered": false, "context_tokens": null, "add": null,
            "only_effort": false, "source": "added by you", "description": null,
            "readiness": readiness.as_str(), "readiness_note": readiness.note()});
        if let Ok((cfg, _)) = &parsed {
            if let Some(source) = missing_from_account(&cfg.route, &saved) {
                out["source"] = json!(source);
            }
            out["model"] = json!(single_line(&cfg.route.model));
            out["payer"] = json!(billing_summary(&cfg.route));
            out["metered"] = json!(cfg.route.billing == Billing::Metered);
            out["context_tokens"] = json!(cfg.route.context_tokens);
            // In this case, choosing another effort is sufficient. No sign-in or configuration
            // change is needed.
            out["only_effort"] =
                json!(effort.is_some_and(|e| !cfg.route.levels().iter().any(|l| l == e)));
        } else {
            let raw = routes::read_route(&config.join("routes"), &name);
            fill_route_metadata(&mut out, &raw);
        }
        match read.and_then(|(mut cfg, _)| pin(&mut cfg, &name, effort).map(|()| cfg)) {
            Ok(cfg) => {
                let mut route = Route::of(name, &cfg.route);
                route.effort_pinned = effort.is_some();
                let mut about = vec![output::route(&route)];
                if route.billing == Billing::Metered {
                    about.push(
                        cfg.route
                            .price
                            .as_ref()
                            .map_or("no price in the route file".into(), |p| p.words()),
                    );
                }
                // A thread that fits the context of one model can be too long for another.
                let holds = current
                    .as_ref()
                    .map(skein::context_usage::of_thread)
                    .filter(|c| c.warning(cfg.route.context_tokens).is_some());
                about.extend(holds.map(|c| {
                    format!(
                        "this thread uses {} of it",
                        c.brief(cfg.route.context_tokens)
                    )
                }));
                out["about"] = json!(single_line(&about.join(" · ")));
                out["brief"] = json!(single_line(&route.brief()));
                out["current"] = json!(terms.map_or(is_default, |terms| route.is(&terms.route)));
                let changed = recorded.is_some() && out["current"] == false;
                out["changed"] = json!(terms
                    .filter(|_| changed)
                    .map(|terms| single_line(&route.changes(&terms.route))));
                out["new_provider"] = json!(current
                    .as_ref()
                    .and_then(|thread| new_provider(thread, &route)));
            }
            Err(e) => cannot_be_used(&mut out, &e),
        }
        out
    };
    let mut all: Vec<Value> = names.iter().cloned().enumerate().map(one).collect();
    if others {
        all.extend(other_routes(&config, &names, current.as_ref()));
    }
    Ok(all)
}

/// Add the reason to a row of `skein model -j`. `trouble_kind` is the code of the error, if it has
/// one.
fn cannot_be_used(row: &mut Value, error: &str) {
    row["trouble"] = json!(single_line(plain(error)));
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
        .get(&SubscriptionService::of(&r.model))
        .filter(|_| r.billing == Billing::Subscription)?;
    let is_listed = account.models.iter().any(|m| m.model == r.model);
    (!is_listed).then(|| {
        let source = Source::NotOffered(account.checked_on.clone());
        format!("added by you, {}", source.describe())
    })
}

/// Routes that exist but are not allowed by the role, and subscription models without a route.
/// Listing them does not allow their use.
fn other_routes(config: &Path, names: &[String], t: Option<&Thread>) -> Vec<Value> {
    let (folder, saved) = (config.join("routes"), super::add::saved_lists());
    let row = |name: &str, add: &str, raw: Option<&Value>, r: Result<RouteConfig, String>| {
        let readiness = match &r {
            Ok(route) => role::check_route_readiness(config, route),
            Err(e) => role::RouteReadiness::NotReady(single_line(plain(e))),
        };
        let mut out = json!({"name": name, "about": null, "brief": null, "current": false, "selected": false,
            "levels": [], "new_provider": null, "changed": null, "trouble": null, "trouble_kind": null,
            "model": null, "payer": null, "metered": false, "context_tokens": null, "add": add, "only_effort": false,
            "source": "added by you", "description": null,
            "readiness": readiness.as_str(), "readiness_note": readiness.note()});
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
                let about = [Some(output::route(&route)), price]
                    .into_iter()
                    .flatten()
                    .collect::<Vec<_>>()
                    .join(" · ");
                out["about"] = json!(single_line(&about));
                out["brief"] = json!(single_line(&route.brief()));
                out["model"] = json!(single_line(&r.model));
                out["payer"] = json!(billing_summary(&r));
                out["metered"] = json!(r.billing == Billing::Metered);
                out["context_tokens"] = json!(r.context_tokens);
                out["levels"] = json!(effort_choices(
                    r.levels(),
                    r.reasoning_effort.clone(),
                    None,
                    None
                ));
                out["new_provider"] = json!(t.and_then(|t| new_provider(t, &route)));
            }
            Err(e) => {
                if let Some(raw) = raw {
                    fill_route_metadata(&mut out, raw);
                }
                cannot_be_used(&mut out, &e);
            }
        }
        out
    };
    let existing = files::names(&folder);
    let usable = |route: &Value| {
        let cfg = SkeinConfig::parse_strict_json(&json!({"route": route}).to_string())?;
        routes::find_files(&cfg.route).map(|()| cfg.route)
    };
    let mut all: Vec<Value> = existing
        .iter()
        .filter(|n| !names.contains(n))
        .map(|n| {
            let raw = routes::read_route(&folder, n);
            let read = usable(&raw);
            row(
                n,
                n,
                Some(&raw),
                read.map_err(|e| routes::route_problem(&folder, n, e)),
            )
        })
        .collect();
    let on_plans: Vec<Value> = existing
        .iter()
        .map(|n| routes::read_route(&folder, n))
        .collect();
    let has = |service: SubscriptionService| {
        let claude = service == SubscriptionService::Claude;
        on_plans
            .iter()
            .any(|r| r["billing"] == "subscription" && r["claude_code"].is_string() == claude)
    };
    for model in plan_models(&saved) {
        let already_listed = on_plans.iter().any(|route| {
            route["billing"] == "subscription" && route["model"] == json!(model.model)
        });
        if !already_listed
            && has(SubscriptionService::of(&model.model))
            && !existing.contains(&model.name)
        {
            let (context, efforts) = (model.context_tokens, model.efforts.as_deref());
            let made = routes::plan_route(config, &model.model, context, efforts, true);
            let raw = made.as_ref().ok().cloned();
            let made = made
                .map_err(|error| error.error)
                .and_then(|route| usable(&route));
            let mut row = row(&model.name, &model.name, raw.as_ref(), made);
            row["source"] = json!(model.source.describe());
            row["description"] = json!(single_line(&model.about));
            all.push(row);
        }
    }
    all
}

/// Record new terms for a thread. Nothing is sent.
fn record_terms(
    location: &ThreadLocation,
    route: Option<String>,
    effort: Option<String>,
    delegation: Option<String>,
) -> Result<i32, Fail> {
    let turn_plan = plan(&Order {
        thread: Some(
            location
                .path
                .clone()
                .unwrap_or_else(|| format!("{}:{}", location.role, location.name)),
        ),
        route,
        effort,
        delegation,
        folder: PathBuf::from("/"),
        ..Order::default()
    })?;
    if turn_plan.seen.as_ref() == Some(&turn_plan.settled.terms) {
        return Ok(0);
    }
    let (_held, mut journal) = lock_thread(&turn_plan.location)?;
    if journal.thread().terms() != turn_plan.seen.as_ref() {
        return Err("the thread was changed by another process; try again".into());
    }
    journal
        .append(Record::Terms(Box::new(turn_plan.settled.terms)))
        .map_err(Fail::failed)?;
    Ok(0)
}

/// `skein effort`: list the supported efforts, or pin the thread to one.
pub fn effort(g: &Arguments) -> Result<i32, Fail> {
    let location = g
        .operands
        .first()
        .map(|name| threads::find_thread(name))
        .transpose()?;
    if let (Some(location), Some(level)) = (&location, g.operands.get(1)) {
        return record_terms(location, None, Some(level.clone()), None);
    }
    let all = choices(location.as_ref(), g.value("-r"), None, false)?;
    let selected = all
        .iter()
        .find(|route| route["selected"] == true)
        .ok_or("this thread uses a route that its role doesn't name")?;
    let rows = selected["levels"].as_array().map_or(&[][..], Vec::as_slice);
    for level in rows {
        let mark = if level["counts"] == true { "*" } else { " " };
        let line = format!(
            "{mark} {}  {}",
            level["level"].as_str().unwrap_or(""),
            level["note"].as_str().unwrap_or("")
        );
        write_stdout(&format!("{}\n", line.trim_end()))?;
    }
    if let Some(why) = selected["trouble"].as_str() {
        write_stderr(why);
    } else if rows.len() < 2 {
        write_stderr(&format!(
            "route {} doesn't list the efforts its model supports",
            selected["name"]
        ));
    }
    Ok(0)
}

/// `skein model`: list the available routes, or select one. The selection is recorded immediately.
pub fn model(g: &Arguments) -> Result<i32, Fail> {
    let location = g
        .operands
        .first()
        .map(|name| threads::find_thread(name))
        .transpose()?;
    let (Some(location), Some(route)) = (&location, g.operands.get(1)) else {
        let all = choices(
            location.as_ref(),
            g.value("-r"),
            g.value("-e"),
            g.has_flag("-a"),
        )?;
        if g.has_flag("-j") {
            let config = home()?.join(".config/skein");
            let folder = location.as_ref().and_then(|p| {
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
            let named = location.as_ref().map(|p| p.role.as_str()).or(g.value("-r"));
            let grants = role::permission_source(
                &config,
                named.unwrap_or_else(|| role::default_role(&config, &here)),
                &here,
            );
            write_stdout(&format!(
                "{}\n",
                json!({"skein_model": 1, "routes": all, "in": grants})
            ))?;
            return Ok(0);
        }
        let text = |row: &Value, key: &str| row[key].as_str().unwrap_or("").to_string();
        let mut wide = 0;
        for row in &all {
            wide = wide.max(text(row, "name").len());
        }
        for row in &all {
            let mark = if row["current"] == true { "*" } else { " " };
            let mark = if row["add"].is_string() { "-" } else { mark };
            let what = row["trouble"].as_str().map_or_else(
                || text(row, "about"),
                |error| format!("not usable: {error}"),
            );
            write_stdout(&format!("{mark} {:wide$}  {what}\n", text(row, "name")))?;
        }
        if all.iter().any(|row| row["add"].is_string()) {
            write_stderr("to allow a route marked with -, use: skein add -r ROLE NAME");
        }
        return Ok(0);
    };
    if g.has_flag("-j") {
        return Err("-j can't be combined with a route".into());
    }
    if g.has_flag("-a") {
        return Err("-a can't be combined with a route".into());
    }
    record_terms(
        location,
        Some(route.clone()),
        g.value("-e").map(str::to_string),
        None,
    )
}

/// `skein delegate`: list delegation styles, or pin a thread to one.
pub fn delegate(g: &Arguments) -> Result<i32, Fail> {
    let thread_name = g.operands.first().map(String::as_str);
    let style = g.operands.get(1).map(String::as_str);
    if let (Some(thread_name), Some(style)) = (thread_name, style) {
        let location = threads::find_thread(thread_name)?;
        return record_terms(&location, None, None, Some(style.to_string()));
    }
    if thread_name.is_some() && g.value("-r").is_some() {
        return Err("a thread keeps its role; -r can't be combined with a thread".into());
    }
    let config = home()?.join(".config/skein");
    let (current, pinned, default) = match thread_name {
        Some(name) => {
            let location = threads::find_thread(name)?;
            let (thread, _) = journal::read(&location.dir)?;
            let terms = thread.terms();
            let folder = terms
                .map(|terms| PathBuf::from(&terms.folder))
                .unwrap_or_else(|| std::env::current_dir().unwrap_or_default());
            let role = role::open(&config, &location.role, &folder)?;
            let default = role.effective_delegation(&location.role);
            let pinned = terms.is_some_and(|terms| terms.delegation_pinned);
            let current = if pinned {
                terms.and_then(|terms| terms.delegation).unwrap_or(default)
            } else {
                default
            };
            (current, pinned, default)
        }
        None => {
            let here = std::env::current_dir().map_err(|e| format!("current directory: {e}"))?;
            let role_name = g
                .value("-r")
                .map(str::to_string)
                .unwrap_or_else(|| role::default_role(&config, &here).to_string());
            missing_role_error(&config, &role_name, &here)?;
            let role = role::open(&config, &role_name, &here)?;
            let default = role.effective_delegation(&role_name);
            (default, false, default)
        }
    };
    if g.has_flag("-j") {
        let styles: Vec<Value> = DelegationStyle::ALL
            .iter()
            .map(|style| {
                json!({
                    "style": style.as_str(),
                    "description": style.description(),
                    "current": *style == current,
                    "default": *style == default,
                })
            })
            .collect();
        write_stdout(&format!(
            "{}\n",
            json!({
                "skein_delegate": 1,
                "current": current.as_str(),
                "pinned": pinned,
                "default": default.as_str(),
                "styles": styles,
            })
        ))?;
        return Ok(0);
    }
    let width = DelegationStyle::ALL
        .iter()
        .map(|style| style.as_str().len())
        .max()
        .unwrap_or(0);
    for style in DelegationStyle::ALL {
        let mark = if style == current { "*" } else { " " };
        write_stdout(&format!(
            "{mark} {}  {}\n",
            skein_shared::text::pad_right(style.as_str(), width),
            style.description()
        ))?;
    }
    Ok(0)
}

/// Lock a thread, as a worker does, so that no work can start on it, even under a name that is
/// about to change.
pub fn lock_thread(location: &ThreadLocation) -> Result<(Arc<PosixLock>, Journal), Fail> {
    let open = || {
        let held = follow::attend_briefly(&location.dir)?;
        let mut journal = Journal::open_existing(&location.dir, Some(&location.role))?;
        journal.anchor(&state_folder()?.join("anchors"))?;
        Ok((held, journal))
    };
    open().map_err(|e: String| with_hint(location, e.into(), false))
}

/// `skein name`: rename a thread, moving its directory and its subagents.
pub fn name(g: &Arguments) -> Result<i32, Fail> {
    let (location, new) = (threads::find_thread(&g.operands[0])?, &g.operands[1]);
    check_name("name", new)?;
    if subagents::lead(&location.dir).is_some() {
        return Err("subagents can't be renamed, because their lead refers to them by name".into());
    }
    if location.path.is_some() || location.role.is_empty() {
        return Err(
            Fail::from("this thread is outside Skein's thread directory")
                .hint(format!("skein fork {}", location.command_argument())),
        );
    }
    if location.name == *new {
        return Ok(0);
    }
    if thread_locations()?.iter().any(|p| p.name == *new) {
        return Err(taken_name(new));
    }
    let (_held, j) = lock_thread(&location)?;
    let to = location.dir.with_file_name(new);
    // Subagents are stored inside the thread's directory and move with it. Lock each one to make
    // sure that none is working.
    let mut subagent_locks = Vec::new();
    for directory in subagents::subagent_dirs(&location.dir) {
        let subagent_name = subagents::qualified_name(&directory);
        let location = ThreadLocation {
            role: journal::read_role(&directory).unwrap_or_else(|| location.role.clone()),
            lead_role: Some(location.role.clone()),
            name: subagent_name,
            dir: directory.clone(),
            path: None,
            subagent: true,
            lead_dir: Some(location.dir.clone()),
        };
        let held = lock_thread(&location)?;
        subagent_locks.push((directory, held));
    }
    j.rename(&to).map_err(Fail::failed)?;
    let to = to.canonicalize().map_err(|e| Fail::failed(e.to_string()))?;
    for (directory, (_held, journal)) in subagent_locks {
        let name = directory
            .file_name()
            .map_or_else(String::new, |name| name.to_string_lossy().into_owned());
        journal
            .followed(&subagents::subagent_directory(&to, &name))
            .map_err(Fail::failed)?;
    }
    Ok(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fill_route_metadata_extracts_model_billing_and_context_from_unready_routes() {
        let mut out =
            json!({"model": null, "payer": null, "metered": false, "context_tokens": null});
        let raw = json!({
            "model": "anthropic/claude-sonnet",
            "billing": "metered",
            "context_tokens": 200_000,
            "price": {"input_usd": "3", "output_usd": "15"}
        });
        fill_route_metadata(&mut out, &raw);
        assert_eq!(out["model"], "anthropic/claude-sonnet");
        assert_eq!(out["payer"], "$3 in, $15 out");
        assert_eq!(out["metered"], true);
        assert_eq!(out["context_tokens"], 200_000);

        let mut sub_out =
            json!({"model": null, "payer": null, "metered": false, "context_tokens": null});
        let sub_raw = json!({
            "model": "claude-opus-4-6",
            "billing": "subscription",
            "claude_code": "/usr/local/bin/claude",
            "context_tokens": 1_000_000
        });
        fill_route_metadata(&mut sub_out, &sub_raw);
        assert_eq!(sub_out["model"], "claude-opus-4-6");
        assert_eq!(sub_out["payer"], "Claude plan");
        assert_eq!(sub_out["metered"], false);
        assert_eq!(sub_out["context_tokens"], 1_000_000);
    }
}
