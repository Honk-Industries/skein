//! The state of all threads, derived from their events. Every state is based on an event, and
//! nothing is estimated.

use crate::cited::Evidence;
use crate::context::Context;
pub use crate::event::Ms;
use crate::event::{
    Act, Ask, Cost, DiffersKind, Ev, Event, Files, How, Kind, PerformedAct, ReasoningKind, Sent,
    Used, World,
};
use std::collections::HashMap;

/// Why a thread was not found.
#[derive(Debug, Clone, PartialEq)]
pub enum NotFound {
    /// No thread matches. It may have been created since the list was read.
    NoMatch(String),
    /// The name is missing or ambiguous.
    Unclear(String),
}

impl From<NotFound> for String {
    fn from(error: NotFound) -> Self {
        match error {
            NotFound::NoMatch(why) | NotFound::Unclear(why) => why,
        }
    }
}

/// A page request or model request without any activity for this long is reported as silent.
pub const SILENT_AFTER: Ms = 5 * 60 * 1000;
/// Finished threads that the user has viewed are removed from the list after this time. Threads
/// with unresolved problems are never removed.
const FOLD_AFTER: Ms = 24 * 3600 * 1000;

#[derive(Clone, Debug, PartialEq)]
pub enum State {
    Working,
    Silent,
    NeedsYou,
    Stopped,
    Failed,
    /// The journal is damaged and cannot be read completely.
    Damaged,
    /// Another version of Skein wrote the thread in a format that this version cannot read.
    Unsupported,
    /// It cannot be determined whether the thread is working.
    Unknown,
    Finished,
}

impl State {
    /// Convert the state reported by Skein.
    pub fn of(word: &str) -> Self {
        match word {
            "working" => State::Working,
            "needs_you" => State::NeedsYou,
            "finished" => State::Finished,
            "failed" | "not sent" => State::Failed,
            "damaged" => State::Damaged,
            "unsupported" => State::Unsupported,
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
            State::Unsupported => "=",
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
            State::Unsupported => "unsupported",
            State::Unknown => "unknown",
            State::Finished => "finished",
        }
    }
}

/// A sum of values that may be missing from some responses.
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Count {
    pub sum: u64,
    pub reported: u64,
    pub missing: u64,
}

impl Count {
    fn add(&mut self, count: Option<u64>) {
        self.sum = self.sum.saturating_add(count.unwrap_or(0));
        self.reported += u64::from(count.is_some());
        self.missing += u64::from(count.is_none());
    }

    fn join(&mut self, other: Count) {
        self.sum = self.sum.saturating_add(other.sum);
        self.reported += other.reported;
        self.missing += other.missing;
    }
}

#[derive(Clone, Default, Debug, PartialEq)]
pub struct Spend {
    pub settled: u64,
    pub settled_n: u64,
    /// The part of `settled` that was spent in the original of a copy, for requests that the
    /// copy does not contain.
    pub in_original: u64,
    pub largest: u64,
    pub unknown: u64,
    pub plan: u64,
    /// The number of searches and their price according to the settings. Only the number is
    /// displayed, because the service does not report a price.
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
    pub fn add(&mut self, other: &Spend) {
        self.settled = self.settled.saturating_add(other.settled);
        self.settled_n += other.settled_n;
        self.in_original = self.in_original.saturating_add(other.in_original);
        self.largest = self.largest.max(other.largest);
        self.unknown += other.unknown;
        self.plan += other.plan;
        self.searches += other.searches;
        self.searched = self.searched.saturating_add(other.searched);
        self.open += other.open;
        self.owed += other.owed;
        self.tin.join(other.tin);
        self.cached.join(other.cached);
        self.written.join(other.written);
        self.tout.join(other.tout);
    }

    /// The settled cost, plus the highest settled cost for each unknown one. This estimate is not
    /// an upper bound. `None` if there is no settled cost.
    pub fn estimate(&self) -> Option<u64> {
        (self.unknown == 0 || self.settled_n > 0 || self.in_original > 0).then(|| {
            self.settled
                .saturating_add(self.unknown.saturating_mul(self.largest))
                .saturating_add(self.searched)
        })
    }
}

/// An entry of a conversation, which occupies one or more rows.
#[derive(Clone, Debug, PartialEq)]
pub enum Entry {
    /// `steer`: sent while the thread was working. `lead`: written by the model that started
    /// this subagent.
    You {
        text: String,
        steer: bool,
        lead: bool,
    },
    Route(String),
    Differs {
        text: String,
        kind: DiffersKind,
    },
    Undone {
        what: String,
        of: Vec<String>,
    },
    Moved(&'static str, String),
    Lost(String),
    Prose(String),
    /// See `Ev::Reasoning`.
    Reasoning {
        kind: ReasoningKind,
        text: std::sync::Arc<str>,
        live: bool,
    },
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
    pub role: String,
    pub subagent: bool,
    pub title: String,
    pub route: String,
    /// The initial route.
    pub first_route: String,
    pub reach: String,
    /// Why commands have no local file access although the role names a view, such as an
    /// excluded directory.
    pub view_notice: Option<String>,
    blind: bool,
    pub files: Files,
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
    /// Whether the times of its entries are actual times.
    pub timed: bool,
    /// The time of the last refresh, if updates are not automatic.
    pub looked: Option<Ms>,
    /// Details from Skein in addition to the state, and the commands to continue the thread.
    pub detail: String,
    pub resume_command: Option<String>,
    pub too_long: bool,
    /// Incremented with every event of the thread. The activity indicator changes only when
    /// this does.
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
        self.subagent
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
    /// For each thread name, the indices of every subagent below it. Built when agents open, so
    /// lookups do not scan the whole model.
    children: HashMap<String, Vec<usize>>,
    /// The next time at which the display changes without a new event.
    pub silent_at: Option<Ms>,
    /// The time of the last refresh, if updates are not automatic.
    pub looked: Option<Ms>,
    /// Lowercased searchable text and the last search results, built on first use for this model.
    pub(crate) search: std::cell::RefCell<crate::view::references::SearchCache>,
}

impl Model {
    pub fn build(world: &dyn World, events: &[Event], now: Ms) -> Self {
        let mut model = Self {
            now,
            agents: Vec::new(),
            index: HashMap::new(),
            children: HashMap::new(),
            silent_at: None,
            looked: world.refreshed_at(),
            search: Default::default(),
        };
        // Recorded events are in the past, even if their time is in the future because the clock
        // was changed.
        for event in events
            .iter()
            .take_while(|event| event.at <= now || world.refreshed_at().is_some())
        {
            model.apply(event);
        }
        for action in world.actions().iter().filter(|action| action.at <= now) {
            model.apply_act(action);
        }
        // A lead that is waiting for active subagents is not silent.
        let waits: std::collections::HashSet<String> = model
            .agents
            .iter()
            .filter(|agent| agent.is_subagent() && (agent.busy() || agent.ask.is_some()))
            .filter_map(|agent| agent.who.split('/').next().map(str::to_string))
            .collect();
        for agent in &mut model.agents {
            if let Some(fact) = world.fact(&agent.who) {
                agent.state = State::of(&fact.state);
                if fact.began > 0 && agent.began == 0 {
                    agent.began = fact.began;
                    if agent.turn == 0 && agent.busy() {
                        agent.turn = fact.began;
                    }
                }
                (agent.detail, agent.resume_command, agent.folder) = (
                    fact.detail.clone(),
                    fact.resume_command.clone(),
                    fact.folder.clone(),
                );
                agent.too_long = fact.too_long;
                (agent.here, agent.resend, agent.away) = (fact.here, fact.resend, fact.away);
                agent.effort_used.clone_from(&fact.effort_used);
                (agent.new_provider, agent.context) =
                    (fact.new_provider.clone(), Some((fact.context, fact.limit)));
                agent.new_price.clone_from(&fact.new_price);
                agent.pulse += fact.beats;
                if !fact.live {
                    (agent.last, agent.since, agent.seen) =
                        (fact.changed, fact.changed, fact.changed);
                    agent.looked = Some(fact.asked);
                    // The state since then is unknown.
                    continue;
                }
            }
            if agent.ask.is_some() {
                agent.state = State::NeedsYou;
            }
            // Commands have their own time limit. Page and model requests should show activity.
            let running = agent.open_step().is_some_and(|(verb, _)| verb == "ran");
            if agent.state == State::Working && !running && !waits.contains(&agent.who) {
                let at = agent.last + SILENT_AFTER;
                if at <= now {
                    agent.state = State::Silent;
                    agent.since = agent.last;
                } else {
                    model.silent_at = Some(model.silent_at.map_or(at, |time| time.min(at)));
                }
            }
        }
        model
    }

    pub fn get(&self, who: &str) -> Option<&Agent> {
        self.index.get(who).map(|&index| &self.agents[index])
    }

    fn apply(&mut self, event: &Event) {
        if let Ev::Open {
            title,
            role,
            route,
            reach,
            blind,
            files,
            lead,
            timed,
        } = &event.ev
        {
            let top = event
                .who
                .split('/')
                .next()
                .and_then(|top| self.get(top))
                .map(|agent| agent.color);
            let yarn = top.unwrap_or_else(|| (self.assignments().count() % 7) as u8);
            let index = self.agents.len();
            self.index.insert(event.who.clone(), index);
            for (slash, _) in event.who.match_indices('/') {
                self.children
                    .entry(event.who[..slash].to_string())
                    .or_default()
                    .push(index);
            }
            self.agents.push(Agent {
                who: event.who.clone(),
                name: event.who.clone(),
                role: role.clone(),
                subagent: *lead,
                title: title.clone(),
                route: route.clone(),
                first_route: route.clone(),
                reach: reach.clone(),
                view_notice: None,
                blind: *blind,
                files: *files,
                state: State::Working,
                since: event.at,
                last: event.at,
                began: event.at,
                turn: event.at,
                entries: vec![(
                    event.at,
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
                resume_command: None,
                too_long: false,
                pulse: 0,
                evidence: Default::default(),
            });
            return;
        }
        let Some(&index) = self.index.get(&event.who) else {
            return;
        };
        if let Some(&top) = event
            .who
            .split_once('/')
            .and_then(|(top, _)| self.index.get(top))
        {
            self.agents[top].pulse += 1;
        }
        let agent = &mut self.agents[index];
        agent.pulse += 1;
        let at = event.at;
        let put = |agent: &mut Agent, entry: Entry| agent.entries.push((at, entry));
        let set = |agent: &mut Agent, state: State| {
            if agent.state != state {
                agent.state = state;
                agent.since = at;
            }
        };
        if !matches!(event.ev, Ev::Queued { .. }) {
            agent.last = at;
        }
        match &event.ev {
            Ev::Open { .. } => {}
            Ev::Turn => {
                agent.turn = at;
                agent.turn_from = agent.entries.len();
                agent.turn_spend = Spend::default();
                agent.waited = 0;
                agent.away = false;
                set(agent, State::Working);
            }
            Ev::Queued { id, text, after } => agent.pending.push((id.clone(), text.clone(), *after)),
            Ev::Heard { id, text, lead } => {
                agent.pending.retain(|p| p.0 != *id);
                let steer = agent.entries.len() > agent.turn_from;
                put(
                    agent,
                    Entry::You {
                        text: text.clone(),
                        steer,
                        lead: *lead,
                    },
                );
            }
            Ev::Draft(t) => agent.draft = t.clone(),
            Ev::Route(r) => {
                agent.route = r.clone();
                put(agent, Entry::Route(r.clone()));
            }
            Ev::Differs { text, kind } => put(
                agent,
                Entry::Differs {
                    text: text.clone(),
                    kind: *kind,
                },
            ),
            Ev::Undone { what, of } => put(
                agent,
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
                files,
                view_notice,
            } => {
                agent.reach.clone_from(reach);
                agent.blind = *blind;
                agent.files = *files;
                agent.view_notice.clone_from(view_notice);
                if *what != "notice" {
                    put(agent, Entry::Moved(what, now.clone()));
                }
            }
            Ev::Partial(t) => agent.partial = Some(t.clone()),
            Ev::Reasoning { kind, text, live } => {
                // Encrypted data cannot be opened, so a turn mentions it only once.
                let is_known = *kind == ReasoningKind::Encrypted
                    && agent.entries[agent.turn_from.min(agent.entries.len())..]
                        .iter()
                        .any(|(_, e)| matches!(e, Entry::Reasoning { .. }));
                if !is_known {
                    let entry = Entry::Reasoning {
                        kind: *kind,
                        text: text.clone(),
                        live: *live,
                    };
                    put(agent, entry);
                }
            }
            Ev::Text(t) => {
                agent.partial = None;
                put(agent, Entry::Prose(t.clone()));
            }
            Ev::Tool { id, verb, arg } => {
                put(
                    agent,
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
                if let Some(files) = agent.entries.iter_mut().rev().find_map(|(_, entry)| match entry {
                    Entry::Tool {
                        id: tool_id, files, ..
                    } if tool_id == id => Some(files),
                    _ => None,
                }) {
                    files.clone_from(all);
                }
            }
            Ev::Sent { id, all } => {
                if let Some(sent) = agent.entries.iter_mut().rev().find_map(|(_, entry)| match entry {
                    Entry::Tool {
                        id: tool_id, sent, ..
                    } if tool_id == id => Some(sent),
                    _ => None,
                }) {
                    sent.clone_from(all);
                }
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
                    end: end_value,
                    out: output,
                    cut: cut_value,
                    ms: ms_value,
                    used: used_value,
                    ..
                }) = agent
                    .entries
                    .iter_mut()
                    .rev()
                    .map(|entry| &mut entry.1)
                    .find(|entry| matches!(entry, Entry::Tool { id: tool_id, end: None, .. } if tool_id == id))
                {
                    *end_value = Some((end.clone(), *how));
                    *output = out.clone();
                    *cut_value = *cut;
                    *ms_value = *ms;
                    *used_value = *used;
                }
            }
            Ev::Request { id, owed } => {
                for spend in [&mut agent.spend, &mut agent.turn_spend] {
                    spend.open += 1;
                    spend.owed += u64::from(*owed);
                    spend.asked.push((id.clone(), *owed));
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
                agent.partial = None;
                // Cache usage is displayed only if the cache has been used.
                let part = tin
                    .filter(|input_tokens| *input_tokens > 0)
                    .and_then(|input_tokens| Some((*cached)?.min(input_tokens) * 100 / input_tokens));
                if tin.is_some() {
                    agent.cache = part.filter(|percent| *percent > 0 || agent.cache.is_some());
                }
                for spend in [&mut agent.spend, &mut agent.turn_spend] {
                    // Count each request once, regardless of how many events refer to it.
                    let Some(index) = spend.asked.iter().position(|request| request.0 == *id) else {
                        continue;
                    };
                    spend.open -= 1;
                    spend.owed -= u64::from(spend.asked.remove(index).1);
                    spend.tin.add(*tin);
                    spend.cached.add(*cached);
                    spend.written.add(*written);
                    spend.tout.add(*tout);
                    match cost {
                        Cost::Settled(amount) => {
                            spend.settled = spend.settled.saturating_add(*amount);
                            spend.settled_n += 1;
                            spend.largest = spend.largest.max(*amount);
                        }
                        Cost::NotMetered => spend.plan += 1,
                        Cost::Unknown => spend.unknown += 1,
                    }
                }
            }
            Ev::Searched(price) => {
                for spend in [&mut agent.spend, &mut agent.turn_spend] {
                    spend.searches += 1;
                    spend.searched = spend.searched.saturating_add(*price);
                }
            }
            // This cost belongs to no turn of the copy.
            Ev::NotCopied(before) => agent.spend.add(before),
            Ev::Lost(what) => put(agent, Entry::Lost(what.clone())),
            Ev::Refused { what, why } => put(
                agent,
                Entry::Refused {
                    what: what.clone(),
                    why: why.clone(),
                },
            ),
            Ev::Ask(q) => {
                agent.ask = Some(q.clone());
                agent.asked += 1;
                put(agent, Entry::Ask(q.clone()));
                set(agent, State::NeedsYou);
            }
            Ev::Answered { text, granted, .. } => {
                agent.ask = None;
                agent.waited += at - agent.since;
                put(
                    agent,
                    Entry::Answered {
                        text: text.clone(),
                        granted: granted.clone(),
                    },
                );
                set(agent, State::Working);
            }
            Ev::Withdrawn { why, .. } => {
                agent.ask = None;
                put(agent, Entry::Withdrawn(why.clone()));
            }
            Ev::NotSent(id) => {
                // Nothing was sent, so close the pending request without counting it as billed,
                // unknown, or plan usage.
                for spend in [&mut agent.spend, &mut agent.turn_spend] {
                    if let Some(pos) = spend.asked.iter().position(|(k, _)| k == id) {
                        let (_, owed) = spend.asked.remove(pos);
                        spend.open = spend.open.saturating_sub(1);
                        if owed {
                            spend.owed = spend.owed.saturating_sub(1);
                        }
                    }
                }
            }
            Ev::Failed { why, way } => {
                put(
                    agent,
                    Entry::Failed {
                        why: why.clone(),
                        way: way.clone(),
                    },
                );
                set(agent, State::Failed);
            }
            Ev::Stopped { by_user, why } => {
                // No results will be received for these requests, so their cost is unknown.
                for spend in [&mut agent.spend, &mut agent.turn_spend] {
                    for (_, owed) in std::mem::take(&mut spend.asked) {
                        if owed {
                            spend.unknown += 1
                        } else {
                            spend.plan += 1
                        }
                    }
                    spend.open = 0;
                    spend.owed = 0;
                }
                agent.partial = None;
                for (_, x) in &mut agent.entries {
                    if let Entry::Tool {
                        end: end @ None, ..
                    } = x
                    {
                        *end = Some(("stopped".into(), How::Failed));
                    }
                }
                put(
                    agent,
                    Entry::Stopped {
                        by_user: *by_user,
                        why: why.clone(),
                    },
                );
                set(agent, State::Stopped);
            }
            Ev::Done => {
                let (ms, spend) = (at - agent.turn, Box::new(agent.turn_spend.clone()));
                put(
                    agent,
                    Entry::End {
                        ms,
                        waited: agent.waited,
                        spend,
                    },
                );
                set(agent, State::Finished);
            }
        }
    }

    fn apply_act(&mut self, action: &PerformedAct) {
        match &action.act {
            Act::Seen { who } => {
                if let Some(&i) = self.index.get(who) {
                    self.agents[i].seen = self.agents[i].seen.max(action.at);
                }
            }
            Act::Untell { id } => {
                for agent in &mut self.agents {
                    agent.pending.retain(|pending| pending.0 != *id);
                }
            }
            Act::Name { who, name } => {
                if let Some(&index) = self.index.get(who) {
                    self.agents[index].name = name.clone();
                }
            }
            Act::PutAway { who } => {
                if let Some(&index) = self.index.get(who) {
                    let agent = &mut self.agents[index];
                    agent.away = action.at >= agent.last && !agent.busy() && agent.ask.is_none();
                }
            }
            Act::Unarchive { who } => {
                if let Some(&index) = self.index.get(who) {
                    self.agents[index].away = false;
                }
            }
            _ => {}
        }
    }

    pub fn subagents(&self, who: &str) -> Vec<&Agent> {
        self.children.get(who).map_or_else(Vec::new, |indices| {
            indices.iter().map(|&index| &self.agents[index]).collect()
        })
    }

    /// The number of failed subagents whose results the lead has not processed yet. Once the lead
    /// continues, it has been informed and its answer takes this into account.
    pub fn failed_subagents(&self, agent: &Agent) -> usize {
        if !agent.busy() {
            return 0;
        }
        self.children.get(&agent.who).map_or(0, |indices| {
            indices
                .iter()
                .filter(|&&index| {
                    let candidate = &self.agents[index];
                    candidate.state == State::Failed && candidate.last >= agent.last
                })
                .count()
        })
    }

    pub fn assignments(&self) -> impl Iterator<Item = &Agent> {
        self.agents.iter().filter(|agent| !agent.is_subagent())
    }

    /// Whether a thread has been removed from the list. Problems and questions are never removed
    /// automatically.
    pub fn is_earlier(&self, agent: &Agent) -> bool {
        let settled = self.looked.is_none()
            && agent.state == State::Finished
            && self.asks_of(&agent.who).is_empty();
        agent.away
            // No action is possible on such a thread.
            || agent.state == State::Unsupported
            || (settled
                && agent.seen >= agent.last
                && self.now.saturating_sub(agent.last) > FOLD_AFTER)
    }

    pub fn total(&self, who: &str) -> Spend {
        let mut total = self
            .get(who)
            .map(|agent| agent.spend.clone())
            .unwrap_or_default();
        if let Some(indices) = self.children.get(who) {
            for &index in indices {
                total.add(&self.agents[index].spend);
            }
        }
        total
    }

    /// All agents in this thread that are waiting for the user.
    pub fn asks_of(&self, who: &str) -> Vec<&Agent> {
        let mut out = Vec::new();
        if let Some(&index) = self.index.get(who) {
            let agent = &self.agents[index];
            if agent.ask.is_some() {
                out.push(agent);
            }
        }
        if let Some(indices) = self.children.get(who) {
            for &index in indices {
                let agent = &self.agents[index];
                if agent.ask.is_some() {
                    out.push(agent);
                }
            }
        }
        out
    }

    pub fn asks(&self) -> Vec<&Agent> {
        self.agents.iter().filter(|a| a.ask.is_some()).collect()
    }

    /// Whether the thread or one of its subagents is working.
    pub fn is_busy(&self, who: &str) -> bool {
        self.get(who).is_some_and(Agent::busy)
            || self
                .children
                .get(who)
                .is_some_and(|indices| indices.iter().any(|&index| self.agents[index].busy()))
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

/// Whether a message is sufficient to answer the question. Additional permissions and unknown
/// results require a numbered choice.
pub fn accepts_text_answer(ask: &Ask) -> bool {
    ask.kind == Kind::Choice
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::event::{Act, Ev, Event, PerformedAct, World};

    struct EmptyWorld;

    impl World for EmptyWorld {
        fn events(&self) -> Vec<Event> {
            Vec::new()
        }

        fn act(&mut self, _: Act) -> Result<PerformedAct, String> {
            Err("not supported here".into())
        }
    }

    fn open(who: &str, at: Ms) -> Event {
        Event {
            at,
            who: who.into(),
            ev: Ev::Open {
                title: who.into(),
                role: "look".into(),
                route: "mock".into(),
                reach: String::new(),
                blind: false,
                files: crate::event::Files::Read,
                lead: who.contains('/'),
                timed: true,
            },
        }
    }

    #[test]
    fn subagent_lookups_follow_the_parent_index() {
        let mut events = vec![open("a", 1), open("b", 2)];
        for index in 0..200 {
            events.push(open(&format!("a/s{index}"), 3));
            events.push(open(&format!("b/s{index}"), 3));
        }
        let model = Model::build(&EmptyWorld, &events, 1000);
        assert_eq!(model.subagents("a").len(), 200);
        assert_eq!(model.subagents("b").len(), 200);
        assert!(model.subagents("a/s0").is_empty());
        assert!(model.subagents("missing").is_empty());
        assert!(model.asks_of("a").is_empty());
        assert!(model.is_busy("a"));
        assert!(model.failed_subagents(model.get("a").unwrap()) == 0);
    }
}
