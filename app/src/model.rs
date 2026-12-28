//! The state of all threads, derived from their events. Every state is based on an event, and nothing is
//! estimated.

use crate::cited::Evidence;
use crate::context::Context;
pub use crate::event::Ms;
use crate::event::{Act, Ask, Cost, Ev, Event, How, Kind, PerformedAct, Sent, Used, World};
use std::collections::HashMap;

/// Why a thread wasn't found.
#[derive(Debug, Clone, PartialEq)]
pub enum NotFound {
    /// No thread matches. It may have been created since the list was read.
    NoMatch(String),
    /// The name is missing or ambiguous.
    Unclear(String),
}

impl From<NotFound> for String {
    fn from(e: NotFound) -> Self {
        match e {
            NotFound::NoMatch(why) | NotFound::Unclear(why) => why,
        }
    }
}

/// A page request or model request without any activity for this long is reported as silent.
pub const SILENT_AFTER: Ms = 5 * 60 * 1000;
/// Finished threads that the user has viewed are removed from the list after this time. Threads with
/// unresolved problems are never removed.
const FOLD_AFTER: Ms = 24 * 3600 * 1000;

#[derive(Clone, Debug, PartialEq)]
pub enum State {
    Working,
    Silent,
    NeedsYou,
    Stopped,
    Failed,
    /// The journal is damaged and can't be read completely.
    Damaged,
    /// It can't be determined whether the thread is working.
    Unknown,
    Finished,
}

impl State {
    /// Convert the state reported by Skein.
    pub fn of(word: &str) -> Self {
        match word {
            "working" => State::Working,
            "finished" => State::Finished,
            "failed" | "not sent" => State::Failed,
            "damaged" => State::Damaged,
            "unknown" => State::Unknown,
            _ => State::Stopped,
        }
    }

    pub fn mark(&self) -> &'static str {
        match self {
            State::Working => "○",
            State::Silent => "…",
            State::Unknown => "!",
            State::NeedsYou => "?",
            State::Stopped => "–",
            State::Failed => "×",
            State::Damaged => "#",
            State::Finished => "●",
        }
    }

    pub fn word(&self) -> &'static str {
        match self {
            State::Working => "working",
            State::Silent => "silent",
            State::NeedsYou => "needs you",
            State::Stopped => "stopped",
            State::Failed => "failed",
            State::Damaged => "damaged",
            State::Unknown => "unknown",
            State::Finished => "finished",
        }
    }
}

/// A sum of values that may be missing from some responses.
#[derive(Clone, Copy, Default, Debug)]
pub struct Count {
    pub sum: u64,
    pub reported: u64,
    pub missing: u64,
}

impl Count {
    fn add(&mut self, n: Option<u64>) {
        self.sum = self.sum.saturating_add(n.unwrap_or(0));
        self.reported += u64::from(n.is_some());
        self.missing += u64::from(n.is_none());
    }

    fn join(&mut self, o: Count) {
        self.sum = self.sum.saturating_add(o.sum);
        self.reported += o.reported;
        self.missing += o.missing;
    }
}

#[derive(Clone, Default, Debug)]
pub struct Spend {
    pub settled: u64,
    pub settled_n: u64,
    /// The part of `settled` that was spent in the original of a copy, for requests that the copy doesn't
    /// contain.
    pub in_original: u64,
    pub largest: u64,
    pub unknown: u64,
    pub plan: u64,
    /// The number of searches and their price according to the settings. Only the number is displayed,
    /// because the service doesn't report a price.
    pub searches: u64,
    pub searched: u64,
    /// The number of requests in progress.
    pub open: u64,
    /// The number of these that may be billed, regardless of their result.
    pub owed: u64,
    asked: Vec<(String, bool)>,
    pub tin: Count,
    pub cached: Count,
    pub written: Count,
    pub tout: Count,
}

impl Spend {
    pub fn add(&mut self, o: &Spend) {
        self.settled = self.settled.saturating_add(o.settled);
        self.settled_n += o.settled_n;
        self.in_original = self.in_original.saturating_add(o.in_original);
        self.largest = self.largest.max(o.largest);
        self.unknown += o.unknown;
        self.plan += o.plan;
        self.searches += o.searches;
        self.searched = self.searched.saturating_add(o.searched);
        self.open += o.open;
        self.owed += o.owed;
        self.tin.join(o.tin);
        self.cached.join(o.cached);
        self.written.join(o.written);
        self.tout.join(o.tout);
    }

    /// The settled cost, plus the highest settled cost for each unknown one. This estimate is not an upper
    /// bound. `None` if there is no settled cost.
    pub fn estimate(&self) -> Option<u64> {
        (self.unknown == 0 || self.settled_n > 0 || self.in_original > 0).then(|| {
            self.settled
                .saturating_add(self.unknown.saturating_mul(self.largest))
                .saturating_add(self.searched)
        })
    }
}

/// An entry of a conversation, which occupies one or more rows.
#[derive(Clone, Debug)]
pub enum Entry {
    /// `steer`: sent while the thread was working. `lead`: written by the model that started this subagent.
    You {
        text: String,
        steer: bool,
        lead: bool,
    },
    Route(String),
    Differs(String),
    Undone {
        what: String,
        of: Vec<String>,
    },
    Moved(&'static str, String),
    Lost(String),
    Prose(String),
    Tool {
        id: String,
        verb: String,
        arg: String,
        end: Option<(String, How)>,
        out: Vec<String>,
        cut: u64,
        ms: Ms,
        used: Option<Used>,
        sent: Vec<Sent>,
        /// The changed files, if the step summarizes several.
        files: Vec<String>,
    },
    Refused {
        what: String,
        why: String,
    },
    Ask(Ask),
    Answered {
        text: String,
        granted: Option<String>,
    },
    Withdrawn(String),
    Failed {
        why: String,
        way: String,
    },
    Stopped {
        by_user: bool,
        why: String,
    },
    /// The end of a turn, with its usage.
    End {
        ms: Ms,
        waited: Ms,
        spend: Box<Spend>,
    },
}

#[derive(Clone, Debug)]
pub struct Agent {
    /// `heat-pumps` or `heat-pumps/quotes`. Never changes.
    pub who: String,
    pub name: String,
    pub title: String,
    pub route: String,
    /// The initial route.
    pub first_route: String,
    pub reach: String,
    blind: bool,
    pub state: State,
    pub since: Ms,
    pub last: Ms,
    pub began: Ms,
    pub turn: Ms,
    pub entries: Vec<(Ms, Entry)>,
    pub ask: Option<Ask>,
    /// Messages received by Skein but not yet passed on to the model.
    pub pending: Vec<(String, String, bool)>,
    pub partial: Option<String>,
    pub spend: Spend,
    turn_spend: Spend,
    turn_from: usize,
    /// Used only in recordings: the text being typed by the user.
    pub draft: String,
    /// How long the current turn has waited for the user.
    waited: Ms,
    pub asked: usize,
    pub seen: Ms,
    pub away: bool,
    pub color: u8,
    /// Whether the times of its entries are the actual ones.
    pub timed: bool,
    /// The time of the last refresh, if updates aren't automatic.
    pub looked: Option<Ms>,
    /// Details from Skein in addition to the state, and the commands to continue the thread.
    pub detail: String,
    pub go_on: Option<String>,
    pub too_long: bool,
    /// Incremented with every event of the thread. The activity indicator changes only when this does.
    pub pulse: u32,
    /// The directory of the thread, if recorded.
    pub folder: Option<String>,
    /// See `Fact`.
    pub here: bool,
    pub resend: bool,
    pub new_provider: Option<String>,
    pub new_price: Option<String>,
    pub effort_used: Option<String>,
    /// The context usage and the context size of the model, if known.
    pub context: Option<(Context, Option<u64>)>,
    /// The percentage of the last request that was read from the provider's cache.
    pub cache: Option<u64>,
    /// The file contents shown in its output. Analyzed only when a reference is displayed.
    evidence: std::cell::OnceCell<Evidence>,
}

impl Agent {
    /// Whether the thread has no file access, so that its directory is irrelevant.
    pub fn is_blind(&self) -> bool {
        self.blind
    }

    pub fn evidence(&self) -> &Evidence {
        self.evidence.get_or_init(|| Evidence::of(&self.entries))
    }

    pub fn is_subagent(&self) -> bool {
        self.who.contains('/')
    }

    pub fn short(&self) -> &str {
        self.who.rsplit('/').next().unwrap_or(&self.who)
    }

    pub fn busy(&self) -> bool {
        matches!(self.state, State::Working | State::Silent)
    }

    pub fn is_new(&self) -> bool {
        self.last > self.seen && !self.busy()
    }

    pub fn current_activity(&self) -> String {
        let Some(d) = self.doing() else {
            return match self.entries.last() {
                _ if self.partial.is_some() => "writing".into(),
                _ if self.spend.open > 0 => "thinking".into(),
                Some((_, Entry::Moved("busy", _))) => "waiting for the provider".into(),
                _ => "between steps".into(),
            };
        };
        let (verb, arg) = d.split_once(' ').unwrap_or((&d, ""));
        let verb = match verb {
            "ran" => "running",
            "read" => "reading",
            "edited" => "editing",
            "opened" => "opening",
            "searched" => "searching",
            "fetched" => "fetching",
            "sent" => "sending",
            other => other,
        };
        format!("{verb} {arg}")
    }

    /// The subagents for which it is waiting.
    pub fn waits_for(&self) -> &[Sent] {
        let open = self.entries.iter().rev().find_map(|(_, e)| match e {
            Entry::Tool {
                sent, end: None, ..
            } => Some(sent.as_slice()),
            _ => None,
        });
        open.unwrap_or_default()
    }

    pub fn doing(&self) -> Option<String> {
        self.open_step().map(|(verb, arg)| format!("{verb} {arg}"))
    }

    /// The verb and argument of the last step that has not ended.
    fn open_step(&self) -> Option<(&str, &str)> {
        self.entries.iter().rev().find_map(|(_, e)| match e {
            Entry::Tool {
                verb,
                arg,
                end: None,
                ..
            } => Some((verb.as_str(), arg.as_str())),
            _ => None,
        })
    }

    /// The start of each turn, not including messages sent while the thread was working.
    pub fn turns(&self) -> Vec<usize> {
        (0..self.entries.len())
            .filter(|&i| matches!(self.entries[i].1, Entry::You { steer: false, .. }))
            .collect()
    }

    pub fn last_prose(&self) -> Option<&str> {
        self.entries.iter().rev().find_map(|(_, e)| match e {
            Entry::Prose(t) => Some(t.as_str()),
            _ => None,
        })
    }

    pub fn failure(&self) -> Option<(&str, &str)> {
        self.entries.iter().rev().find_map(|(_, e)| match e {
            Entry::Failed { why, way } => Some((why.as_str(), way.as_str())),
            _ => None,
        })
    }
}

pub struct Model {
    pub now: Ms,
    /// In order of creation, which never changes.
    pub agents: Vec<Agent>,
    index: HashMap<String, usize>,
    /// The next time at which the display changes without a new event.
    pub silent_at: Option<Ms>,
    /// The time of the last refresh, if updates aren't automatic.
    pub looked: Option<Ms>,
}

impl Model {
    pub fn build(world: &dyn World, events: &[Event], now: Ms) -> Self {
        let mut m = Self {
            now,
            agents: Vec::new(),
            index: HashMap::new(),
            silent_at: None,
            looked: world.refreshed_at(),
        };
        // Recorded events are in the past, even if their time is in the future because the clock was changed.
        for e in events
            .iter()
            .take_while(|e| e.at <= now || world.refreshed_at().is_some())
        {
            m.apply(e);
        }
        for d in world.actions().iter().filter(|d| d.at <= now) {
            m.apply_act(d);
        }
        // A lead that is waiting for active subagents isn't silent.
        let waits: std::collections::HashSet<String> = m
            .agents
            .iter()
            .filter(|a| a.is_subagent() && (a.busy() || a.ask.is_some()))
            .filter_map(|a| a.who.split('/').next().map(str::to_string))
            .collect();
        for a in &mut m.agents {
            if let Some(f) = world.fact(&a.who) {
                a.state = State::of(&f.state);
                (a.detail, a.go_on, a.folder) =
                    (f.detail.clone(), f.go_on.clone(), f.folder.clone());
                a.too_long = f.too_long;
                (a.here, a.resend, a.away) = (f.here, f.resend, f.away);
                a.effort_used.clone_from(&f.effort_used);
                (a.new_provider, a.context) = (f.new_provider.clone(), Some((f.context, f.limit)));
                a.new_price.clone_from(&f.new_price);
                a.pulse += f.beats;
                if !f.live {
                    (a.last, a.since, a.seen) = (f.changed, f.changed, f.changed);
                    a.looked = Some(f.asked);
                    // The state since then is unknown.
                    continue;
                }
            }
            if a.ask.is_some() {
                a.state = State::NeedsYou;
            }
            // Commands have their own time limit. Page and model requests should show activity.
            let running = a.open_step().is_some_and(|(verb, _)| verb == "ran");
            if a.state == State::Working && !running && !waits.contains(&a.who) {
                let at = a.last + SILENT_AFTER;
                if at <= now {
                    a.state = State::Silent;
                    a.since = a.last;
                } else {
                    m.silent_at = Some(m.silent_at.map_or(at, |s| s.min(at)));
                }
            }
        }
        m
    }

    pub fn get(&self, who: &str) -> Option<&Agent> {
        self.index.get(who).map(|&i| &self.agents[i])
    }

    fn apply(&mut self, e: &Event) {
        if let Ev::Open {
            title,
            route,
            reach,
            blind,
            lead,
            timed,
            ..
        } = &e.ev
        {
            let top = e
                .who
                .split('/')
                .next()
                .and_then(|t| self.get(t))
                .map(|a| a.color);
            let yarn = top.unwrap_or_else(|| (self.assignments().count() % 7) as u8);
            self.index.insert(e.who.clone(), self.agents.len());
            self.agents.push(Agent {
                who: e.who.clone(),
                name: e.who.clone(),
                title: title.clone(),
                route: route.clone(),
                first_route: route.clone(),
                reach: reach.clone(),
                blind: *blind,
                state: State::Working,
                since: e.at,
                last: e.at,
                began: e.at,
                turn: e.at,
                entries: vec![(
                    e.at,
                    Entry::You {
                        text: title.clone(),
                        steer: false,
                        lead: *lead,
                    },
                )],
                ask: None,
                pending: Vec::new(),
                partial: None,
                spend: Spend::default(),
                turn_spend: Spend::default(),
                turn_from: 1,
                draft: String::new(),
                waited: 0,
                asked: 0,
                seen: 0,
                away: false,
                color: yarn,
                timed: *timed,
                looked: None,
                detail: String::new(),
                folder: None,
                here: false,
                resend: false,
                new_provider: None,
                new_price: None,
                effort_used: None,
                context: None,
                cache: None,
                go_on: None,
                too_long: false,
                pulse: 0,
                evidence: Default::default(),
            });
            return;
        }
        let Some(&i) = self.index.get(&e.who) else {
            return;
        };
        if let Some(&top) = e.who.split_once('/').and_then(|(t, _)| self.index.get(t)) {
            self.agents[top].pulse += 1;
        }
        let a = &mut self.agents[i];
        a.pulse += 1;
        let at = e.at;
        let put = |a: &mut Agent, entry: Entry| a.entries.push((at, entry));
        let set = |a: &mut Agent, s: State| {
            if a.state != s {
                a.state = s;
                a.since = at;
            }
        };
        if !matches!(e.ev, Ev::Queued { .. }) {
            a.last = at;
        }
        match &e.ev {
            Ev::Open { .. } => {}
            Ev::Turn => {
                a.turn = at;
                a.turn_from = a.entries.len();
                a.turn_spend = Spend::default();
                a.waited = 0;
                a.away = false;
                set(a, State::Working);
            }
            Ev::Queued { id, text, after } => a.pending.push((id.clone(), text.clone(), *after)),
            Ev::Heard { id, text, lead } => {
                a.pending.retain(|p| p.0 != *id);
                let steer = a.entries.len() > a.turn_from;
                put(
                    a,
                    Entry::You {
                        text: text.clone(),
                        steer,
                        lead: *lead,
                    },
                );
            }
            Ev::Draft(t) => a.draft = t.clone(),
            Ev::Route(r) => {
                a.route = r.clone();
                put(a, Entry::Route(r.clone()));
            }
            Ev::Differs(what) => put(a, Entry::Differs(what.clone())),
            Ev::Undone { what, of } => put(
                a,
                Entry::Undone {
                    what: what.clone(),
                    of: of.clone(),
                },
            ),
            Ev::Moved {
                what,
                now,
                reach,
                blind,
            } => {
                a.reach.clone_from(reach);
                a.blind = *blind;
                put(a, Entry::Moved(what, now.clone()));
            }
            Ev::Partial(t) => a.partial = Some(t.clone()),
            Ev::Text(t) => {
                a.partial = None;
                put(a, Entry::Prose(t.clone()));
            }
            Ev::Tool { id, verb, arg } => {
                put(
                    a,
                    Entry::Tool {
                        id: id.clone(),
                        verb: verb.clone(),
                        arg: arg.clone(),
                        end: None,
                        out: Vec::new(),
                        cut: 0,
                        ms: 0,
                        used: None,
                        sent: Vec::new(),
                        files: Vec::new(),
                    },
                );
            }
            Ev::Files { id, all } => {
                let step = a.entries.iter_mut().rev().find_map(|(_, e)| match e {
                    Entry::Tool { id: i, files, .. } if i == id => Some(files),
                    _ => None,
                });
                step.into_iter().for_each(|files| files.clone_from(all));
            }
            Ev::Sent { id, all } => {
                let step = a.entries.iter_mut().rev().find_map(|(_, e)| match e {
                    Entry::Tool { id: i, sent, .. } if i == id => Some(sent),
                    _ => None,
                });
                step.into_iter().for_each(|sent| sent.clone_from(all));
            }
            Ev::ToolEnd {
                id,
                end,
                how,
                out,
                cut,
                ms,
                used,
            } => {
                if let Some(Entry::Tool {
                    end: e,
                    out: o,
                    cut: c,
                    ms: m,
                    used: u,
                    ..
                }) = a
                    .entries
                    .iter_mut()
                    .rev()
                    .map(|x| &mut x.1)
                    .find(|x| matches!(x, Entry::Tool { id: i, end: None, .. } if i == id))
                {
                    *e = Some((end.clone(), *how));
                    *o = out.clone();
                    *c = *cut;
                    *m = *ms;
                    *u = *used;
                }
            }
            Ev::Request { id, owed } => {
                for s in [&mut a.spend, &mut a.turn_spend] {
                    s.open += 1;
                    s.owed += u64::from(*owed);
                    s.asked.push((id.clone(), *owed));
                }
            }
            Ev::Reply {
                id,
                cost,
                tin,
                cached,
                written,
                tout,
            } => {
                a.partial = None;
                // Cache usage is displayed only if the cache has been used.
                let part = tin
                    .filter(|n| *n > 0)
                    .and_then(|n| Some((*cached)?.min(n) * 100 / n));
                if tin.is_some() {
                    a.cache = part.filter(|p| *p > 0 || a.cache.is_some());
                }
                for s in [&mut a.spend, &mut a.turn_spend] {
                    // Count each request once, regardless of how many events refer to it.
                    let Some(i) = s.asked.iter().position(|r| r.0 == *id) else {
                        continue;
                    };
                    s.open -= 1;
                    s.owed -= u64::from(s.asked.remove(i).1);
                    s.tin.add(*tin);
                    s.cached.add(*cached);
                    s.written.add(*written);
                    s.tout.add(*tout);
                    match cost {
                        Cost::Settled(n) => {
                            s.settled = s.settled.saturating_add(*n);
                            s.settled_n += 1;
                            s.largest = s.largest.max(*n);
                        }
                        Cost::NotMetered => s.plan += 1,
                        Cost::Unknown => s.unknown += 1,
                    }
                }
            }
            Ev::Searched(price) => {
                for s in [&mut a.spend, &mut a.turn_spend] {
                    s.searches += 1;
                    s.searched = s.searched.saturating_add(*price);
                }
            }
            // This cost belongs to no turn of the copy.
            Ev::NotCopied(before) => a.spend.add(before),
            Ev::Lost(what) => put(a, Entry::Lost(what.clone())),
            Ev::Refused { what, why } => put(
                a,
                Entry::Refused {
                    what: what.clone(),
                    why: why.clone(),
                },
            ),
            Ev::Ask(q) => {
                a.ask = Some(q.clone());
                a.asked += 1;
                put(a, Entry::Ask(q.clone()));
                set(a, State::NeedsYou);
            }
            Ev::Answered { text, granted, .. } => {
                a.ask = None;
                a.waited += at - a.since;
                put(
                    a,
                    Entry::Answered {
                        text: text.clone(),
                        granted: granted.clone(),
                    },
                );
                set(a, State::Working);
            }
            Ev::Withdrawn { why, .. } => {
                a.ask = None;
                put(a, Entry::Withdrawn(why.clone()));
            }
            Ev::Failed { why, way } => {
                put(
                    a,
                    Entry::Failed {
                        why: why.clone(),
                        way: way.clone(),
                    },
                );
                set(a, State::Failed);
            }
            Ev::Stopped { by_user, why } => {
                // No results will be received for these requests, so their cost is unknown.
                for s in [&mut a.spend, &mut a.turn_spend] {
                    for (_, owed) in std::mem::take(&mut s.asked) {
                        if owed {
                            s.unknown += 1
                        } else {
                            s.plan += 1
                        }
                    }
                    s.open = 0;
                    s.owed = 0;
                }
                a.partial = None;
                for (_, x) in &mut a.entries {
                    if let Entry::Tool {
                        end: end @ None, ..
                    } = x
                    {
                        *end = Some(("stopped".into(), How::Failed));
                    }
                }
                put(
                    a,
                    Entry::Stopped {
                        by_user: *by_user,
                        why: why.clone(),
                    },
                );
                set(a, State::Stopped);
            }
            Ev::Done => {
                let (ms, spend) = (at - a.turn, Box::new(a.turn_spend.clone()));
                put(
                    a,
                    Entry::End {
                        ms,
                        waited: a.waited,
                        spend,
                    },
                );
                set(a, State::Finished);
            }
        }
    }

    fn apply_act(&mut self, d: &PerformedAct) {
        match &d.act {
            Act::Seen { who } => {
                if let Some(&i) = self.index.get(who) {
                    self.agents[i].seen = self.agents[i].seen.max(d.at);
                }
            }
            Act::Untell { id } => {
                for a in &mut self.agents {
                    a.pending.retain(|p| p.0 != *id);
                }
            }
            Act::Name { who, name } => {
                if let Some(&i) = self.index.get(who) {
                    self.agents[i].name = name.clone();
                }
            }
            Act::PutAway { who } => {
                if let Some(&i) = self.index.get(who) {
                    let a = &mut self.agents[i];
                    a.away = d.at >= a.last && !a.busy() && a.ask.is_none();
                }
            }
            _ => {}
        }
    }

    pub fn subagents(&self, who: &str) -> Vec<&Agent> {
        self.agents
            .iter()
            .filter(|a| a.who.strip_prefix(who).is_some_and(|r| r.starts_with('/')))
            .collect()
    }

    /// The number of failed subagents whose results the lead has not processed yet. Once the lead continues, it
    /// has been informed and its answer takes this into account.
    pub fn failed_subagents(&self, a: &Agent) -> usize {
        let failed = |x: &&&Agent| x.state == State::Failed && x.last >= a.last;
        if a.busy() {
            self.subagents(&a.who).iter().filter(failed).count()
        } else {
            0
        }
    }

    pub fn assignments(&self) -> impl Iterator<Item = &Agent> {
        self.agents.iter().filter(|a| !a.is_subagent())
    }

    /// Whether a thread has been removed from the list. Problems and questions are never removed
    /// automatically.
    pub fn is_earlier(&self, a: &Agent) -> bool {
        let settled =
            self.looked.is_none() && a.state == State::Finished && self.asks_of(&a.who).is_empty();
        a.away || (settled && a.seen >= a.last && self.now.saturating_sub(a.last) > FOLD_AFTER)
    }

    pub fn total(&self, who: &str) -> Spend {
        let mut s = self.get(who).map(|a| a.spend.clone()).unwrap_or_default();
        for w in self.subagents(who) {
            s.add(&w.spend);
        }
        s
    }

    /// All agents in this thread that are waiting for the user.
    pub fn asks_of(&self, who: &str) -> Vec<&Agent> {
        self.agents
            .iter()
            .filter(|a| a.ask.is_some() && (a.who == who || a.who.starts_with(&format!("{who}/"))))
            .collect()
    }

    pub fn asks(&self) -> Vec<&Agent> {
        self.agents.iter().filter(|a| a.ask.is_some()).collect()
    }

    /// Whether the thread or one of its subagents is working.
    pub fn is_busy(&self, who: &str) -> bool {
        self.get(who).is_some_and(Agent::busy) || self.subagents(who).iter().any(|w| w.busy())
    }

    /// Find a thread by name, full path, or an unambiguous prefix of either.
    pub fn find(&self, text: &str) -> Result<&Agent, NotFound> {
        let text = text.trim();
        if text.is_empty() {
            return Err(NotFound::Unclear("specify a thread name".into()));
        }
        if let Some(a) = self.agents.iter().find(|a| a.name == text || a.who == text) {
            return Ok(a);
        }
        let hits: Vec<&Agent> = self
            .agents
            .iter()
            .filter(|a| a.name.starts_with(text) || a.who.starts_with(text))
            .collect();
        let tops: Vec<&&Agent> = hits.iter().filter(|a| !a.is_subagent()).collect();
        let subagents: Vec<&Agent> = self
            .agents
            .iter()
            .filter(|a| a.is_subagent() && a.short().starts_with(text))
            .collect();
        match (tops.as_slice(), hits.as_slice(), subagents.as_slice()) {
            ([one], _, _) => Ok(one),
            ([], [one], _) => Ok(one),
            ([], [], [one]) => Ok(one),
            ([], [], []) => Err(NotFound::NoMatch(format!(
                "there is no thread named {text:?}"
            ))),
            _ => {
                let all = if hits.is_empty() { &subagents } else { &hits };
                let some: Vec<&str> = all.iter().take(6).map(|a| a.name.as_str()).collect();
                Err(NotFound::Unclear(format!(
                    "{text:?} is ambiguous: {}{}",
                    some.join(", "),
                    if all.len() > 6 { " or others" } else { "" }
                )))
            }
        }
    }
}

/// Whether a message is sufficient to answer the question. Additional permissions and unknown results require
/// a numbered choice.
pub fn accepts_text_answer(ask: &Ask) -> bool {
    ask.kind == Kind::Choice
}
