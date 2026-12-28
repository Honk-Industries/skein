//! The interface: input focus, navigation, and what Enter will do. It contains no logic about the work
//! itself.

use crate::cited::CitationStatus;
use crate::code;
use crate::dogs;
use crate::edit;
use crate::event::ForkPoint;
use crate::event::{
    now, Act, Choice, Costs, Diff, Event, Files, Ms, Remedy, RoleFile, RolePage, Stats, World,
};
use crate::goose;
use crate::menu::{Menu, MenuKind};
use crate::model::{accepts_text_answer, Agent, Entry, Model, NotFound, State};
use crate::name::slug;
use crate::picture;
use crate::skein::UNPINNED;
use crate::term::{Key, Term, Wake};
use crate::text::{clean, clusters, cut, row_width, spread, width, wrap_row, Row, S};
use crate::view::{self, Page, Target};
use crate::{Verb, VERBS};
use std::collections::{HashMap, HashSet};

mod choose;
mod read;

/// Separates the description of an action from the names of attached images.
const IMAGES_SEPARATOR: &str = " · with ";

#[derive(Clone, Debug, PartialEq)]
pub enum Place {
    Desk,
    /// The start page, with a greeting and an empty input line.
    Start,
    Code(String, String),
    /// Lines of a file as the model received them, and the entry that refers to them.
    Saw(String, String, usize, usize, usize),
    /// A web page as read by a subagent: its file name and the cited lines.
    Page(String, String, usize, usize),
    Turns(String),
    /// The turns in which a line of a file was mentioned.
    Lines(String, String, usize),
    Turn(String, usize),
    Talk(String),
    Subagents(String),
    /// A single open question, displayed from its beginning.
    Question(String),
    All(String),
    Detail(String, usize),
    Cost(String),
    /// The usage of all threads by day and model.
    Costs,
    /// The usage of all threads by period.
    Stats,
    /// The most recent changes made by a thread.
    Diff(String),
    Refs(String),
    /// The permissions and settings of a role, for a copy of the given thread or for a new one.
    Role(Option<String>, String),
    Help,
}

impl Place {
    /// The thread that receives typed text. `None`: the text starts a new thread.
    fn who(&self) -> Option<&str> {
        match self {
            Self::Talk(w)
            | Self::Subagents(w)
            | Self::Question(w)
            | Self::All(w)
            | Self::Detail(w, _)
            | Self::Cost(w)
            | Self::Diff(w)
            | Self::Refs(w)
            | Self::Role(Some(w), _)
            | Self::Code(w, _)
            | Self::Saw(w, ..)
            | Self::Page(w, ..)
            | Self::Turns(w)
            | Self::Lines(w, ..)
            | Self::Turn(w, _) => Some(w),
            _ => None,
        }
    }

    /// Update the name of a renamed thread.
    fn rename(&mut self, old: &str, new: &str) {
        match self {
            Self::Talk(w)
            | Self::Subagents(w)
            | Self::Question(w)
            | Self::All(w)
            | Self::Detail(w, _)
            | Self::Cost(w)
            | Self::Diff(w)
            | Self::Refs(w)
            | Self::Role(Some(w), _)
            | Self::Code(w, _)
            | Self::Saw(w, ..)
            | Self::Page(w, ..)
            | Self::Turns(w)
            | Self::Lines(w, ..)
            | Self::Turn(w, _) => {
                if let Some(rest) = w
                    .strip_prefix(old)
                    .filter(|r| r.is_empty() || r.starts_with('/'))
                {
                    *w = format!("{new}{rest}");
                }
            }
            _ => {}
        }
    }
}

/// In windows taller than this, the input line of a short page is placed below its content instead of at the
/// bottom.
const TALL_WINDOW: usize = 60;
/// In such a window, a page with less content is given this many rows, or half as many while a list is open.
const SHORT_PAGE_ROWS: usize = 40;

struct Screen {
    place: Place,
    sel: Option<Target>,
    scroll: usize,
    /// The other end of the marked range in a file.
    mark: Option<usize>,
    /// The reference that opened this file: its lines, and the entry that contains it.
    cited: Option<(usize, usize, usize)>,
    /// The line selected when the file was opened from a reference, and the other end of the marked range.
    initial_selection: Option<(usize, Option<usize>)>,
    /// The text searched for on this page, in lowercase.
    search_text: Option<String>,
    current_match_row: Option<usize>,
    web_page: view::Read,
    /// Keyboard input goes to the input line and not to the page.
    typing: bool,
}

#[derive(Default, Clone)]
struct Editor {
    text: String,
    at: usize,
    /// The position in the input history, and the text that was on the line before navigating it.
    history_index: usize,
    saved_text: String,
}

impl Editor {
    fn insert(&mut self, s: &str) {
        self.text.insert_str(self.at, s);
        self.at += s.len();
    }

    fn set(&mut self, s: &str) {
        self.text = s.to_string();
        self.at = s.len();
    }

    fn prev(&self) -> usize {
        clusters(&self.text[..self.at])
            .next_back()
            .map_or(0, |c| self.at - c.0.len())
    }

    fn next(&self) -> usize {
        clusters(&self.text[self.at..])
            .next()
            .map_or(self.at, |c| self.at + c.0.len())
    }

    fn line_start(&self) -> usize {
        self.text[..self.at].rfind('\n').map_or(0, |i| i + 1)
    }

    fn line_end(&self) -> usize {
        self.text[self.at..]
            .find('\n')
            .map_or(self.text.len(), |i| self.at + i)
    }

    fn delete(&mut self, from: usize, to: usize) {
        self.text.replace_range(from..to, "");
        self.at = from;
    }

    /// The start of the word before the cursor, and the end of the word after it. A path consists of several
    /// words.
    fn word_left(&self) -> usize {
        let t = self.text[..self.at].trim_end_matches(|c: char| !c.is_alphanumeric());
        t.trim_end_matches(char::is_alphanumeric).len()
    }

    fn word_right(&self) -> usize {
        let t = self.text[self.at..].trim_start_matches(|c: char| !c.is_alphanumeric());
        self.text.len() - t.trim_start_matches(char::is_alphanumeric).len()
    }

    /// The position after the previous space, for Ctrl-W.
    fn word_back(&self) -> usize {
        let t = self.text[..self.at].trim_end();
        t.rfind(char::is_whitespace)
            .map_or(0, |i| i + t[i..].chars().next().map_or(1, char::len_utf8))
    }

    /// The rows of the input line and the cursor position. If the text is too long, the part around the
    /// cursor is shown.
    fn rows(&self, w: usize, most: usize, prompt: S, invite: &str) -> (Vec<Row>, (usize, usize)) {
        if self.text.is_empty() {
            return (
                vec![vec![
                    (prompt, "% ".into()),
                    (S::Dim, cut(invite, w.saturating_sub(3))),
                ]],
                (0, 2),
            );
        }
        let room = w.saturating_sub(3).max(4);
        let (mut rows, mut line, mut col, mut cur) = (Vec::new(), String::new(), 0, (0, 0));
        let mut i = 0;
        for (g, n) in clusters(&self.text) {
            if g != "\n" && col + n > room {
                rows.push(std::mem::take(&mut line));
                col = 0;
            }
            if i == self.at {
                cur = (rows.len(), col);
            }
            if g == "\n" {
                rows.push(std::mem::take(&mut line));
                col = 0;
            } else {
                line += &clean(g);
                col += n;
            }
            i += g.len();
        }
        if self.at == self.text.len() {
            cur = (rows.len(), col);
        }
        rows.push(line);
        let from = (cur.0 + 1).saturating_sub(most);
        let rows: Vec<Row> = rows
            .into_iter()
            .enumerate()
            .skip(from)
            .take(most)
            .map(|(i, t)| {
                vec![
                    (prompt, if i == 0 { "% ".into() } else { "  ".into() }),
                    (S::Plain, t),
                ]
            })
            .collect();
        (rows, (cur.0 - from, cur.1 + 2))
    }
}

/// The action of Enter. The hint below the input line is derived from the same value, so that they always
/// agree.
#[derive(Clone, Debug, PartialEq)]
enum EnterAction {
    Nothing,
    /// The named thread isn't in the list.
    NoThread,
    Act(Act),
    Go(Target),
    Show(Place),
    /// Show the last change of a thread, with undoing it selected.
    PreviewUndo(String),
    Unsend,
    Copy(String),
    Leave,
    /// Display the question again and keep the typed text.
    Look(String),
    Menu(MenuKind),
    Honk,
    Dogs,
    Goose,
    PutBack(String),
}

impl EnterAction {
    /// Whether the hint must have been displayed unchanged before Enter is accepted.
    fn requires_visible_hint(&self) -> bool {
        matches!(
            self,
            EnterAction::Go(Target::Undo)
                | EnterAction::Act(
                    Act::Answer { pick: Some(_), .. }
                        | Act::Stop { .. }
                        | Act::Undo { .. }
                        | Act::Shorten { .. }
                        | Act::PutAway { .. }
                        | Act::Remove { .. }
                        | Act::Fork { .. }
                        | Act::Route { .. }
                        | Act::Role { .. }
                        | Act::Effort { .. }
                )
        )
    }
}

pub struct App {
    world: Box<dyn World>,
    events: Vec<Event>,
    m: Model,
    term: Term,
    stack: Vec<Screen>,
    /// The pages left with "back", the most recent one last. Opening any other page clears them.
    forward: Vec<Screen>,
    /// The directories whose threads are all listed.
    unfolded: Vec<String>,
    drafts: HashMap<String, Editor>,
    /// The saved draft of each thread, and whether it is currently covered by a command.
    saved_drafts: HashMap<String, (String, bool)>,
    /// The last output of `/cost`.
    costs: Costs,
    /// The last output of `/stats`.
    stats: Stats,
    /// The role being displayed, with its permissions and prompt.
    role: RolePage,
    /// The open menus, with the topmost one last.
    menus: Vec<Menu>,
    /// The messages listed in the open fork menu.
    fork_points: Vec<ForkPoint>,
    /// Models that the role doesn't allow yet, and the role that has to allow them.
    disallowed_models: Vec<Choice>,
    granting_role: String,
    /// The OpenRouter model list, once it has been requested.
    catalogue: Vec<(String, String)>,
    page_search: Option<read::PageSearch>,
    /// The conversation from which the user came to the list.
    previous_place: Option<Place>,
    /// When Ctrl-C was pressed without effect. Pressing it again quits.
    quit_requested_at: Ms,
    /// The last output of `/diff`, and the number of undone changes in that thread at the time.
    diff: (Diff, usize),
    /// The web page about to be opened: title, text and marked lines.
    next_web_page: view::Read,
    /// The web pages loaded for the list of sources.
    source_pages: view::Pages,
    /// The thread for which they were loaded, and its number of entries at the time.
    source_pages_for: (String, usize),
    history: Vec<String>,
    /// The last text that was cut, and the state of the line afterwards. Consecutive cuts are combined.
    cut: (String, Editor),
    /// The number of entries of each conversation in the scrollback, and the number of rows printed of the
    /// response being received.
    printed: HashMap<String, usize>,
    /// The amount of text printed. The number of rows depends on the width.
    streamed: usize,
    unfinished: Vec<Row>,
    last_thread: Option<String>,
    asks: HashSet<String>,
    /// How much of each question has been displayed, by its full text. A question must have been displayed
    /// completely before it can be answered.
    question_rows_shown: HashMap<String, usize>,
    note: Option<String>,
    inserted_by_ctrl_c: bool,
    /// The entry that the user selected in the list below the input line. Until then, `at` determines the
    /// selection.
    selected_index: Option<usize>,
    /// The selected search result, regardless of its current position in the list.
    selected_result: Option<Target>,
    /// The question that is completely visible on the screen, and the number of rows printed since its first
    /// one. `None` once any of its rows has scrolled off the screen.
    visible_question: Option<(String, usize)>,
    hint: String,
    hint_moved: Ms,
    by_key: bool,
    bell: bool,
    title: String,
    /// How much of the page is not visible.
    scroll_status: String,
    goose: Goose,
}

/// The state of Gossamer. She doesn't cause unnecessary redraws: `next` is her only timer.
struct Goose {
    here: bool,
    opened: Ms,
    key: Ms,
    honk: Ms,
    flourish: Ms,
    next: Option<Ms>,
    /// When the dogs arrived, and when the user returned to them.
    dogs: Option<(Ms, Option<Ms>)>,
    /// The thread that is working, used to detect when long work ends.
    busy: Option<String>,
}

impl App {
    pub fn new(world: Box<dyn World>, start: Option<String>) -> Result<Self, String> {
        let term = Term::open(world.log().as_deref())?;
        code::begin();
        let events = world.events();
        let m = Model::build(&*world, &events, now());
        let asks = m
            .asks()
            .iter()
            .filter_map(|a| a.ask.as_ref().map(|q| q.id.clone()))
            .collect();
        let mut app = Self {
            world,
            events,
            m,
            term,
            stack: Vec::new(),
            forward: Vec::new(),
            unfolded: Vec::new(),
            drafts: HashMap::new(),
            saved_drafts: HashMap::new(),
            costs: Costs::default(),
            stats: Stats::default(),
            role: Default::default(),
            menus: Vec::new(),
            disallowed_models: Vec::new(),
            granting_role: String::new(),
            catalogue: Vec::new(),
            fork_points: Vec::new(),
            page_search: None,
            previous_place: None,
            quit_requested_at: 0,
            diff: Default::default(),
            next_web_page: Default::default(),
            source_pages: Default::default(),
            source_pages_for: Default::default(),
            history: Vec::new(),
            cut: Default::default(),
            printed: HashMap::new(),
            streamed: 0,
            unfinished: Vec::new(),
            last_thread: None,
            asks,
            question_rows_shown: HashMap::new(),
            note: None,
            inserted_by_ctrl_c: false,
            selected_index: None,
            selected_result: None,
            visible_question: None,
            hint: String::new(),
            hint_moved: 0,
            by_key: true,
            bell: std::env::var("SKEIN_BELL").as_deref() != Ok("0"),
            title: String::new(),
            scroll_status: String::new(),
            goose: Goose {
                here: std::env::var("SKEIN_GOOSE").as_deref() != Ok("0") && !goose::is_away(),
                opened: now(),
                key: now(),
                honk: 0,
                flourish: 0,
                next: None,
                dogs: None,
                busy: None,
            },
        };
        app.go(Place::Desk);
        app.go(match start {
            Some(who) => Place::Talk(who),
            None => Place::Start,
        });
        Ok(app)
    }

    pub fn at_desk(mut self) -> Self {
        self.stack.truncate(1);
        self
    }

    pub fn run(mut self) -> Result<(), String> {
        loop {
            self.paint();
            let next = self
                .events
                .iter()
                .map(|e| e.at)
                .find(|&at| at > self.m.now && self.m.looked.is_none());
            let next = [next, self.m.silent_at]
                .into_iter()
                .flatten()
                .filter(|&t| t < Ms::MAX / 4)
                .min();
            // Combine updates that occur in quick succession. A conversation is updated more often than an
            // overview.
            let gap = if matches!(self.place(), Place::Talk(_)) {
                50
            } else {
                250
            };
            let frame = self.goose.next.map(|t| t.saturating_sub(now()).max(30));
            let ms = [next.map(|t| t.saturating_sub(now()).max(gap)), frame]
                .into_iter()
                .flatten()
                .min();
            match self.term.wait(ms) {
                Wake::Key(k) => {
                    self.by_key = true;
                    self.goose.key = now();
                    if let Some((_, awake)) = &mut self.goose.dogs {
                        awake.get_or_insert(now());
                    }
                    let naming = self.line().starts_with("/w");
                    let leaves = self.key(k)?;
                    self.keep_drafts();
                    if leaves {
                        break;
                    }
                    if self.line().starts_with("/search ") {
                        self.world.need_all();
                    }
                    if !naming && self.line().starts_with("/w") {
                        let who = self.model_of().map_or(String::new(), |a| a.who.clone());
                        self.note = self.world.need_routes(&who).err();
                    }
                }
                Wake::Resize => {
                    let was = self.scroll_anchor();
                    self.term.resized();
                    self.restore_scroll_anchor(was);
                    // All positions on the screen have changed.
                    self.visible_question = None;
                    self.question_rows_shown.clear();
                }
                Wake::World => {
                    self.by_key = false;
                    match self.world.wake() {
                        Ok(false) => {
                            self.events = self.world.events();
                            self.refresh();
                        }
                        Ok(true) => self.changed(),
                        Err(e) => {
                            self.note = Some(e);
                            self.changed();
                        }
                    }
                    // A new answer may refer to additional files.
                    if let Place::Refs(w) = self.place().clone() {
                        let n = self.m.get(&w).map_or(0, |a| a.entries.len());
                        if self.source_pages_for != (w.clone(), n) {
                            let _ = self.load_cited_pages(&w);
                        }
                    }
                }
                Wake::Time => {}
                Wake::End => break,
            }
            if next.is_some_and(|n| n <= now()) {
                // A change caused by a key press isn't an external one.
                if self.by_key {
                    self.settle_hint();
                }
                self.by_key = false;
                self.refresh();
            }
        }
        self.refresh();
        let mut out = view::goodbye(&self.m);
        if self.goose.here && self.term.h >= 16 && self.term.w >= 50 {
            let yarn = view::last_conversation(&self.m).map_or(0, |a| a.color);
            let goose = goose::farewell(self.m.asks().is_empty(), yarn);
            // Align the text with the bottom of the drawing.
            let mut words = vec![Row::new(); goose.len().saturating_sub(out.len())];
            words.append(&mut out);
            out = next_to_goose(goose, words);
        }
        let look = self.term.look;
        self.term.title("");
        self.term.close();
        for r in out {
            println!("{}", look.paint(&r));
        }
        Ok(())
    }

    fn refresh(&mut self) {
        self.m = Model::build(&*self.world, &self.events, now());
        // A long-running task finished while the user was viewing it.
        let here = match self.stack.last().map(|s| &s.place) {
            Some(Place::Talk(w)) => self.m.get(w),
            _ => None,
        };
        let ended = here.filter(|a| self.goose.busy.as_deref() == Some(&a.who) && !a.busy());
        if ended.is_some_and(
            |a| matches!(a.entries.last(), Some((_, Entry::End { ms, .. })) if *ms >= 60_000),
        ) {
            self.goose.flourish = now() + 1_440;
        }
        self.goose.busy = here.filter(|a| a.busy()).map(|a| a.who.clone());
        let mut new = false;
        for a in self.m.asks() {
            if let Some(q) = &a.ask {
                new |= self.asks.insert(q.id.clone());
            }
        }
        if new && self.bell {
            self.term.bell();
        }
        let n = self.m.asks().len();
        // The window title, for when a different tab is active.
        let title = if n > 0 {
            format!("skein: {n} need{} you", if n == 1 { "s" } else { "" })
        } else if let Some((name, how)) = self.world.ended().last() {
            format!("skein: {name} {how}")
        } else if let Some((name, how)) =
            here.and_then(|a| Some((&a.name, &self.world.fact(&a.who)?.state)))
        {
            format!("skein: {name} {}", how)
        } else {
            "skein".into()
        };
        if title != self.title {
            self.term.title(&title);
            self.title = title;
        }
    }

    /// Perform an action. Returns `None` and displays a note if it failed. In that case, the typed text must
    /// be preserved.
    fn act(&mut self, act: Act) -> Option<Act> {
        self.goose.dogs = None;
        let done = match self.world.refuses(&act) {
            Some(why) => Err(why),
            None => self.world.act(act),
        };
        let renamed = match &done {
            Ok(did) => {
                if let Act::Name { who, name } = &did.act {
                    Some((who.clone(), name.clone()))
                } else {
                    None
                }
            }
            Err(_) => None,
        };
        if let Ok(Act::Remove { who }) = done.as_ref().map(|did| &did.act) {
            self.stack
                .retain(|s| s.place.who().is_none_or(|w| w != who));
            self.drafts.remove(who);
            self.saved_drafts.remove(who);
            self.printed.remove(who);
            self.last_thread = self.last_thread.take().filter(|w| w != who);
            if self.stack.is_empty() {
                self.go(Place::Desk);
            }
        }
        let printed = renamed
            .as_ref()
            .and_then(|(old, _)| self.printed.get(old).copied());
        self.changed();
        if let Some((old, new)) = renamed.filter(|(old, _)| self.m.get(old).is_none()) {
            self.renamed(&old, &new, printed);
        }
        match done {
            Ok(did) => Some(did.act),
            Err(e) => {
                self.note = Some(e);
                None
            }
        }
    }

    /// Update everything that is stored under the name of a thread.
    fn renamed(&mut self, old: &str, new: &str, printed: Option<usize>) {
        for s in self.stack.iter_mut().chain(&mut self.forward) {
            s.place.rename(old, new);
            if s.sel == Some(Target::Talk(old.to_string())) {
                s.sel = Some(Target::Talk(new.to_string()));
            }
        }
        // The data of its subagents is stored under their own names and is loaded again when one is opened.
        let theirs = format!("{old}/");
        self.drafts.retain(|w, _| !w.starts_with(&theirs));
        self.saved_drafts.retain(|w, _| !w.starts_with(&theirs));
        if let Some(d) = self.drafts.remove(old) {
            self.drafts.insert(new.to_string(), d);
        }
        if let Some(k) = self.saved_drafts.remove(old) {
            self.saved_drafts.insert(new.to_string(), k);
        }
        self.printed.remove(old);
        if let Some(n) = printed {
            self.printed.insert(new.to_string(), n);
        }
        if self.last_thread.as_deref() == Some(old) {
            self.last_thread = Some(new.to_string());
        }
    }

    /// Save drafts after every key press, so that nothing is lost however the program ends. A command isn't a
    /// draft. The text it covers is restored afterwards.
    fn keep_drafts(&mut self) {
        for (who, e) in &mut self.drafts {
            let (kept, covered) = self.saved_drafts.entry(who.clone()).or_default();
            // While the user navigates the input history, the draft is the text they had started before.
            if e.history_index > 0 && !e.saved_text.is_empty() {
                if e.saved_text != *kept {
                    match self.world.keep_draft(who, &e.saved_text) {
                        Ok(()) => kept.clone_from(&e.saved_text),
                        Err(why) => self.note = Some(why),
                    }
                }
                continue;
            }
            if picture::is_command(&e.text) {
                *covered = true;
            } else if std::mem::take(covered) && e.text.is_empty() {
                e.set(kept);
            } else if e.text != *kept {
                match self.world.keep_draft(who, &e.text) {
                    Ok(()) => kept.clone_from(&e.text),
                    Err(why) => self.note = Some(why),
                }
            }
        }
    }

    // ---- navigation ----

    fn place(&self) -> &Place {
        self.stack.last().map_or(&Place::Desk, |s| &s.place)
    }

    /// Refresh the state of threads that don't report changes by themselves.
    fn update_state(&mut self, who: Option<&str>) {
        let got = match who {
            Some(w) => self.world.need(w, true),
            None => self.world.refresh_threads(),
        };
        if let Err(e) = got {
            self.note = Some(e);
        }
        self.changed();
    }

    /// Printed entries remain valid as long as they are unchanged.
    fn changed(&mut self) {
        let before: HashMap<String, Vec<String>> = self
            .printed
            .iter()
            .filter_map(|(w, &n)| {
                Some((
                    w.clone(),
                    self.m
                        .get(w)?
                        .entries
                        .iter()
                        .take(n)
                        .map(|e| format!("{:?}", e.1))
                        .collect(),
                ))
            })
            .collect();
        self.events = self.world.events();
        self.refresh();
        for (w, old) in before {
            let same = self.m.get(&w).map_or(0, |a| {
                a.entries
                    .iter()
                    .zip(&old)
                    .take_while(|(new, old)| format!("{:?}", new.1) == **old)
                    .count()
            });
            self.printed.insert(w, same);
        }
    }

    /// Load the pages cited by the answers of a thread that are not available yet. Pages that can't be loaded
    /// are ignored.
    fn load_cited_pages(&mut self, who: &str) -> Result<(), String> {
        let Some(a) = self.m.get(who) else {
            return Ok(());
        };
        let (named, n) = (view::cited_pages(a), a.entries.len());
        self.source_pages_for = (who.to_string(), n);
        // If there are more, the page states that they were not loaded.
        for (who, file) in named.into_iter().take(60) {
            let key = (who, file);
            // A page never changes, but a missing one may become available.
            if self.source_pages.get(&key).is_some_and(Option::is_some) {
                continue;
            }
            self.source_pages.remove(&key);
            let text = self
                .world
                .page(&key.0, &key.1)?
                .map(|(_, text)| view::SearchableText::of(&text));
            self.source_pages.insert(key, text);
        }
        Ok(())
    }

    /// Load the content of a page. Returns `false` and displays a note if it isn't available.
    fn load_page(&mut self, place: &Place) -> bool {
        if self.world.refreshed_at().is_none() {
            return true;
        }
        if matches!(place, Place::Desk | Place::Start) {
            self.world.leave();
        }
        match place {
            Place::Costs => match self.world.costs() {
                Ok(costs) => self.costs = costs,
                Err(e) => {
                    self.note = Some(e);
                    return false;
                }
            },
            Place::Stats => match self.world.stats() {
                Ok(stats) => self.stats = stats,
                Err(e) => {
                    self.note = Some(e);
                    return false;
                }
            },
            Place::Diff(who) => match self
                .world
                .need(who, false)
                .and_then(|_| self.world.diff(who))
            {
                Ok(diff) => {
                    self.changed();
                    self.diff = (diff, self.m.get(who).map_or(0, view::undone));
                }
                Err(e) => {
                    self.note = Some(e);
                    return false;
                }
            },
            // The content never changes, so an open page doesn't have to be loaded again.
            Place::Page(..) if self.place() == place => {}
            Place::Page(who, file, line, end) => match self.world.page(who, file) {
                Ok(None) => {
                    self.note = Some(format!("{who} has no page named {file}"));
                    return false;
                }
                Ok(Some((what, text))) => {
                    let turn = if let Place::Turn(_, t) = self.place() {
                        Some(*t)
                    } else {
                        None
                    };
                    let near = self.place().who().and_then(|w| self.m.get(w));
                    let near = near.map(|a| {
                        (
                            a,
                            view::answer_citing_page(a, turn, who, file).unwrap_or_default(),
                        )
                    });
                    self.next_web_page = view::Read::of(&what, &text, (*line, *end), near);
                }
                Err(e) => {
                    self.note = Some(e);
                    return false;
                }
            },
            Place::Role(who, name) => match self
                .world
                .role_page(name, self.folder_of(who.as_deref()).as_deref())
            {
                Ok(page) => self.role = page,
                Err(e) => {
                    self.note = Some(e);
                    return false;
                }
            },
            // Reuse a recent result.
            Place::Desk if self.world.refreshed_at().is_some_and(|t| now() < t + 1000) => {}
            Place::Desk => self.update_state(None),
            Place::Refs(w) => {
                self.update_state(Some(w));
                if let Err(e) = self.load_cited_pages(w) {
                    self.note = Some(e);
                    return false;
                }
            }
            Place::Talk(w)
            | Place::Subagents(w)
            | Place::All(w)
            | Place::Turns(w)
            | Place::Cost(w) => self.update_state(Some(w)),
            // These pages show details of the page from which they were opened, so they use its data.
            _ => {
                if let Some(w) = place.who() {
                    if let Err(e) = self.world.need(w, false) {
                        self.note = Some(e);
                        return false;
                    }
                    self.changed();
                }
            }
        }
        place.who().is_none_or(|w| self.m.get(w).is_some())
    }

    /// The directory of a thread. `None`: the current one, also for threads without file access, because a
    /// copy works there.
    fn folder_of(&self, who: Option<&str>) -> Option<String> {
        self.m.get(who?).filter(|a| !a.is_blind())?.folder.clone()
    }

    fn need_roles(&mut self) -> Result<(), String> {
        let folder = self.folder_of(self.place().who());
        self.world.need_roles(folder.as_deref())
    }

    /// Resolve paths relative to the directory of the open conversation.
    fn use_thread_folder(&self) {
        let folder = self
            .place()
            .who()
            .and_then(|w| self.m.get(w))
            .and_then(|a| a.folder.as_deref());
        code::set_base_folder(folder);
        code::begin();
    }

    fn go(&mut self, place: Place) {
        self.goose.dogs = None;
        if place == Place::Desk
            && matches!(self.place(), Place::Talk(_) | Place::Start)
            && !self.stack.is_empty()
        {
            self.previous_place = Some(self.place().clone());
        }
        if matches!(place, Place::Refs(_)) {
            // The name may now belong to a different thread.
            self.source_pages.clear();
        }
        if !self.load_page(&place) {
            return;
        }
        let who = place.who().unwrap_or("").to_string();
        if !self.drafts.contains_key(&who) {
            let text = self.world.draft(&who);
            let mut e = Editor::default();
            e.set(&text);
            self.drafts.insert(who.clone(), e);
            self.saved_drafts.insert(who, (text, false));
        }
        self.forward.clear();
        // Return to an open conversation or list, and keep its scroll position. Any other page is opened
        // again, so that "back" retraces every step.
        let returns = matches!(place, Place::Desk | Place::Start | Place::Talk(_));
        let open = self.stack.iter().rposition(|s| s.place == place);
        if let Some(i) = open.filter(|i| returns || i + 1 == self.stack.len()) {
            self.stack.truncate(i + 1);
        } else {
            // From a subagent, it is possible to go back to its lead.
            if matches!(&place, Place::Start)
                || matches!(&place, Place::Talk(w) if !w.contains('/'))
            {
                self.stack.truncate(1);
            }
            self.stack.push(Screen {
                place: place.clone(),
                sel: None,
                scroll: 0,
                mark: None,
                cited: None,
                initial_selection: None,
                search_text: None,
                current_match_row: None,
                typing: false,
                web_page: std::mem::take(&mut self.next_web_page),
            });
        }
        if place == Place::Desk {
            self.select_previous_thread();
        }
        self.use_thread_folder();
        // Place the cited line in the middle of the screen.
        if let (Place::Page(..), h) = (&place, self.body_height()) {
            let w = self.term.w;
            if let Some(s) = self.stack.last_mut() {
                let at = view::read_page(&s.web_page, w).1;
                s.scroll = at.saturating_sub(h / 3);
            }
        }
        if let (Place::Code(..), Some(page)) = (&place, self.page()) {
            let h = self.body_height();
            // Below the fixed rows, which would otherwise cover it.
            let above = self.fixed_rows(h).max(h / 3);
            if let Some(s) = self.stack.last_mut() {
                let at = page
                    .iter()
                    .position(|l| l.to.is_some() && l.to == s.sel)
                    .unwrap_or(0);
                s.scroll = at.saturating_sub(above);
            }
        }
        if let Place::Talk(w) = &place {
            if self.m.get(w).is_some_and(|a| a.last > a.seen) {
                let _ = self.act(Act::Seen { who: w.clone() });
            }
        }
    }

    /// In the list, select the thread from which the user came, like going up in a file manager. Ctrl-N finds
    /// threads that need attention.
    fn select_previous_thread(&mut self) {
        let who = self
            .previous_place
            .as_ref()
            .and_then(|p| p.who())
            .and_then(|w| w.split('/').next());
        let Some(t) = who.map(|w| Target::Talk(w.into())) else {
            return;
        };
        if self
            .page()
            .is_some_and(|p| Self::selectable_entries(&p).iter().any(|(_, x)| **x == t))
        {
            if let Some(s) = self.stack.last_mut() {
                s.sel = Some(t);
            }
            self.show_selected();
        }
    }

    fn back(&mut self) {
        if self.stack.len() > 1 {
            // Updates that arrived while it was open have been seen.
            if let Place::Talk(w) = self.place().clone() {
                if self.m.get(&w).is_some_and(|a| a.is_new()) {
                    let _ = self.act(Act::Seen { who: w });
                }
            }
            let left = self.stack.pop();
            let from = left.as_ref().map(|s| s.place.clone());
            self.forward.extend(left);
            let left = from.as_ref().and_then(|p| p.who().map(str::to_string));
            let here = self.place().clone();
            if here == Place::Desk {
                self.previous_place = from.filter(|p| matches!(p, Place::Talk(_) | Place::Start));
                self.select_previous_thread();
            }
            // The window size may have changed.
            self.show_selected();
            // A different thread is now the open one, or the page shows data that is stored only once.
            if here == Place::Desk
                || matches!(here, Place::Role(..) | Place::Diff(_) | Place::Refs(_))
                || (here.who().is_some() && here.who() != left.as_deref())
            {
                self.load_page(&here);
                self.use_thread_folder();
            }
        }
    }

    /// Open the page that was last left with "back".
    fn go_forward(&mut self) {
        let Some(screen) = self.forward.pop() else {
            self.note = Some("There is no next page.".into());
            return;
        };
        let thread_exists = screen.place.who().is_none_or(|w| self.m.get(w).is_some());
        if !thread_exists || !self.load_page(&screen.place) {
            self.forward.clear();
            self.note
                .get_or_insert("The next page is no longer available.".into());
            return;
        }
        if let (Place::Desk, Some(from)) = (self.place().clone(), screen.place.who()) {
            self.previous_place = Some(Place::Talk(from.to_string()));
        }
        self.stack.push(screen);
        self.use_thread_folder();
        self.show_selected();
    }

    /// The open pages, from the list to the current one.
    fn breadcrumb(&self) -> String {
        let last = |path: &str| path.rsplit('/').next().unwrap_or(path).to_string();
        let mut out: Vec<String> = Vec::new();
        let mut thread = None;
        for s in &self.stack {
            // Name the thread if the previous page belongs to a different one, or to none.
            let who = s.place.who();
            if who.is_some()
                && who != thread
                && !matches!(s.place, Place::Talk(_) | Place::Question(_))
            {
                out.extend(who.map(last));
            }
            thread = who;
            let line = match s.sel {
                Some(Target::Line(n) | Target::Link(n, _)) => format!(":{n}"),
                _ => String::new(),
            };
            out.push(match &s.place {
                Place::Desk => "threads".into(),
                Place::Start => "new thread".into(),
                Place::Talk(w) | Place::Question(w) => last(w),
                Place::Code(_, path) => format!("{}{line}", last(path)),
                Place::Saw(_, path, from, ..) => format!("{}:{from} as read", last(path)),
                Place::Page(_, file, ..) => last(file),
                Place::Turns(_) => "turns".into(),
                Place::Lines(_, path, n) => format!("mentions of {}:{n}", last(path)),
                Place::Turn(..) => "turn".into(),
                Place::Subagents(_) => "subagents".into(),
                Place::All(_) => "whole thread".into(),
                Place::Detail(..) => "output".into(),
                Place::Cost(_) | Place::Costs => "cost".into(),
                Place::Stats => "statistics".into(),
                Place::Diff(_) => "last change".into(),
                Place::Refs(_) => "sources".into(),
                Place::Role(_, name) => format!("role {name}"),
                Place::Help => "help".into(),
            });
        }
        out.iter().map(|s| clean(s)).collect::<Vec<_>>().join(" › ")
    }

    fn follow(&mut self, t: Target) {
        match t {
            Target::Talk(w) => {
                // Open the result of a subagent as a page, so that its references can be followed immediately.
                // The conversation of any other thread is opened to continue it.
                let last = w.contains('/').then(|| {
                    self.load_page(&Place::Talk(w.clone()));
                    let a = self.m.get(&w).filter(|a| !a.busy() && a.ask.is_none())?;
                    a.turns().last().copied()
                });
                self.go(match last.flatten() {
                    Some(turn) => Place::Turn(w, turn),
                    None => Place::Talk(w),
                });
            }
            Target::Folder(f) => match self.unfolded.iter().position(|x| *x == f) {
                Some(i) => drop(self.unfolded.remove(i)),
                None => self.unfolded.push(f),
            },
            Target::Detail(i) => {
                if let Some(w) = self.place().who().map(str::to_string) {
                    self.go(Place::Detail(w, i));
                }
            }
            Target::Link(_, t) => self.follow(*t),
            Target::At(w, i, words) => {
                self.go(Place::Turn(w, i));
                self.go_to_match(words);
            }
            Target::Turn(i) => {
                if let Some(w) = self.place().who().map(str::to_string) {
                    // Moving between turns doesn't add to the navigation history.
                    if matches!(self.place(), Place::Turn(..)) {
                        self.stack.pop();
                    }
                    self.go(Place::Turn(w, i));
                }
            }
            Target::Code(path, line, end, by) => {
                // If a file is opened without context, use the most recent conversation about it.
                let last = || view::last_conversation_here(&self.m);
                let Some(w) = self
                    .place()
                    .who()
                    .map(str::to_string)
                    .or_else(|| last().map(|a| a.who.clone()))
                else {
                    self.note = Some("There is no thread for this directory yet.".into());
                    return;
                };
                let cited = by.map(|by| (line, end, by));
                let known = cited.and_then(|c| self.cite(&w, &path, c));
                match (&known, known.as_ref().and_then(|c| c.now())) {
                    // Mark the lines only if all of them were shown.
                    (Some(c), Some((from, to))) => {
                        let mark = (to > from && c.seen.len() == end - line + 1).then_some(to);
                        self.open_file(w, path, from, mark, cited);
                    }
                    (Some(c), None)
                        if matches!(
                            c.status,
                            CitationStatus::Changed
                                | CitationStatus::Absent
                                | CitationStatus::Closed
                        ) || code::read(&path).is_none() =>
                    {
                        self.go(Place::Saw(w, path, line, end, by.unwrap_or(0)))
                    }
                    // Only the line number is known.
                    (Some(_), None) => self.open_file(w, path, line, None, cited),
                    (None, _) => self.open_file(w, path, line, (end > line).then_some(end), None),
                }
            }
            Target::Page(w, file, line, end) => self.go(Place::Page(w, file, line, end)),
            Target::Line(_) => {}
            Target::Set(key) => self.choose(MenuKind::Setting(key), ""),
            Target::Edit(file) => {
                if let Place::Role(_, name) = self.place().clone() {
                    self.write_role(name, file);
                }
            }
            Target::Undo => {
                let (Place::Diff(who), Some(change)) =
                    (self.place().clone(), self.diff.0.undoable.clone())
                else {
                    return;
                };
                let name = self.m.get(&who).map_or(who.clone(), |a| a.name.clone());
                if self.act(Act::Undo { who, change }).is_some() {
                    self.back();
                    self.note = Some(format!("The last change in {name} was undone."));
                }
            }
        }
    }

    /// Go to the row that contains the search text, and select the closest reference after it.
    fn go_to_match(&mut self, words: String) {
        if !matches!(self.place(), Place::Turn(..)) {
            return;
        }
        let Some(page) = self.page() else { return };
        let text = |l: &view::Line| {
            l.row
                .iter()
                .map(|x| x.1.as_str())
                .collect::<String>()
                .to_lowercase()
        };
        let rows: Vec<String> = page.iter().map(text).collect();
        let at = rows.iter().position(|r| r.contains(&words)).or_else(|| {
            // The match may continue in the next row.
            rows.windows(2)
                .position(|r| format!("{} {}", r[0].trim_end(), r[1].trim_start()).contains(&words))
        });
        let Some(at) = at else { return };
        let h = self.body_height();
        let near = Self::selectable_entries(&page)
            .into_iter()
            .find(|(i, _)| (at..at + h / 2).contains(i))
            .map(|x| x.1.clone());
        self.settle_selection();
        if let Some(s) = self.stack.last_mut() {
            s.scroll = at.saturating_sub(h / 3);
            s.sel = near.or(s.sel.take());
            s.search_text = Some(words);
            s.current_match_row = Some(at);
        }
    }

    fn open_file(
        &mut self,
        who: String,
        path: String,
        line: usize,
        mark: Option<usize>,
        cited: Option<(usize, usize, usize)>,
    ) {
        let place = Place::Code(who, path);
        self.stack.push(Screen {
            place: place.clone(),
            sel: Some(Target::Line(line)),
            scroll: 0,
            mark,
            cited,
            initial_selection: Some((line, mark)),
            search_text: None,
            current_match_row: None,
            typing: false,
            web_page: Default::default(),
        });
        self.go(place);
    }

    /// The file was modified while it is open. If the user is still at the referenced position, it moves with
    /// the text. A note above the file reports this.
    fn follow_moved_citation(&mut self) {
        let Some((to, end)) = self.cited().and_then(|c| c.now()) else {
            return;
        };
        let Some(s) = self.stack.last_mut() else {
            return;
        };
        let Some((from, mark)) = s.initial_selection.filter(|s| s.0 != to) else {
            return;
        };
        let new = mark.map(|_| end);
        s.initial_selection = Some((to, new));
        // Don't change a range that the user marked.
        if s.sel == Some(Target::Line(from)) && s.mark == mark {
            s.sel = Some(Target::Line(to));
            s.mark = new;
            s.scroll = (s.scroll + to).saturating_sub(from);
        }
    }

    fn cite(
        &self,
        who: &str,
        path: &str,
        (line, end, by): (usize, usize, usize),
    ) -> Option<view::Cite> {
        Some(view::cite(self.m.get(who)?, path, line, end, by))
    }

    /// The status of the reference that opened the displayed file, based on its current content.
    fn cited(&self) -> Option<view::Cite> {
        let s = self.stack.last()?;
        let Place::Code(who, path) = &s.place else {
            return None;
        };
        self.cite(who, path, s.cited?)
    }

    fn page(&self) -> Option<Page> {
        let w = self.term.w;
        let agent = |who: &str| self.m.get(who);
        Some(match self.place() {
            Place::Talk(_) | Place::Start => return None,
            // The file was deleted while it was open.
            Place::Code(a, path)
                if self.stack.last().is_some_and(|s| s.cited.is_some())
                    && code::read(path).is_none() =>
            {
                let (line, end, by) = self.stack.last()?.cited?;
                view::lines_shown_to_model(agent(a)?, path, line, end, by, self.m.now, w)
            }
            Place::Code(a, path) => view::source(
                agent(a)?,
                path,
                self.marked().filter(|m| m.0 != m.1),
                self.cited().as_ref(),
                self.m.now,
                w,
            ),
            Place::Saw(a, path, line, end, by) => {
                view::lines_shown_to_model(agent(a)?, path, *line, *end, *by, self.m.now, w)
            }
            Place::Turns(a) => view::turns(agent(a)?, self.m.now, w, None),
            Place::Lines(a, path, n) => view::turns(agent(a)?, self.m.now, w, Some((path, *n))),
            Place::Turn(a, i) => {
                let a = agent(a)?;
                let turn = view::one_turn(a, *i, w);
                match a.is_subagent() {
                    // Its permissions and model differ from those of the lead.
                    true => [view::subagent_head(&self.m, a, w), turn].concat(),
                    false => turn,
                }
            }
            Place::Desk => view::desk(
                &self.m,
                w,
                self.term.h,
                self.goose.here,
                &self.unfolded,
                self.stack.last().and_then(|s| s.sel.as_ref()),
            ),
            Place::Subagents(a) => view::subagents(&self.m, agent(a)?, w, self.term.h),
            Place::Question(a) => view::question(agent(a)?, w),
            Place::All(a) => view::all(&self.m, agent(a)?, w),
            Place::Detail(a, i) => view::detail_page(agent(a)?, *i, w),
            Place::Cost(a) => view::cost_page(&self.m, agent(a)?, w),
            Place::Costs => view::costs(&self.costs, w),
            Place::Stats => view::stats(&self.stats, &self.m, w),
            Place::Role(_, name) => view::role(
                name,
                &self.role,
                self.stack.last().and_then(|s| s.sel.as_ref()),
                w,
            ),
            Place::Page(..) => view::read_page(&self.stack.last()?.web_page, w).0,
            Place::Diff(a) => view::diff(
                agent(a)?,
                &self.diff.0,
                view::undone(agent(a)?) > self.diff.1,
                w,
            ),
            Place::Refs(a) => view::refs_in_app(agent(a)?, self.m.now, w, Some(&self.source_pages)),
            Place::Help => view::help(&self.verbs(), &self.useful(), self.world.knows("hurry"), w),
        })
    }

    // ---- input line ----

    /// The current or marked lines of the file.
    fn marked(&self) -> Option<(usize, usize)> {
        let s = self.stack.last()?;
        let at = match (&s.sel, &s.place) {
            // A selected name also refers to its line.
            (Some(Target::Line(at) | Target::Link(at, _)), Place::Code(..)) => *at,
            _ => return None,
        };
        let other = s.mark.unwrap_or(at);
        Some((at.min(other), at.max(other)))
    }

    /// The source location to which typed text refers, if a file is displayed.
    fn about(&self) -> Option<String> {
        let Place::Code(_, path) = self.place() else {
            return None;
        };
        let (from, to) = self.marked()?;
        Some(if from == to {
            format!("{path}:{from}")
        } else {
            format!("{path}:{from}-{to}")
        })
    }

    /// The keys and commands relevant to the page from which help was opened, as named in the help text.
    fn useful(&self) -> Vec<&'static str> {
        let Some(from) = self.stack.iter().rev().nth(1).map(|s| &s.place) else {
            return Vec::new();
        };
        match from {
            Place::Start => vec!["Enter", "←", "↑ ↓", "Ctrl-F", "model", "role", "effort"],
            Place::Desk => vec![
                "j k  ↑ ↓",
                "l  → Enter",
                "n i",
                "/",
                ":",
                "q  Esc h ←",
                "Ctrl-L",
                "archive",
            ],
            Place::Talk(w) | Place::Question(w) => {
                let Some(a) = self.m.get(w) else {
                    return Vec::new();
                };
                if a.busy() || a.ask.is_some() {
                    return vec![
                        "Enter", "Tab", "→", "Ctrl-O", "Ctrl-C", "stop", "queue", "unsend",
                    ];
                }
                let mut out = vec![
                    "Enter", "→", "←", "↑ ↓", "PageUp", "model", "effort", "sources", "copy",
                    "rename", "fork",
                ];
                out.push(if a.state == State::Finished {
                    "archive"
                } else {
                    "retry"
                });
                out
            }
            Place::Code(..) => vec![
                "j k  ↑ ↓",
                "l  → Enter",
                "q  Esc h ←",
                "/",
                "n N",
                "v",
                "i",
                "e",
                "│ ┊",
            ],
            Place::Turns(_) | Place::Lines(..) | Place::Subagents(_) => {
                vec!["j k  ↑ ↓", "l  → Enter", "q  Esc h ←", "/", "n N", "i"]
            }
            Place::Role(..) => vec!["j k  ↑ ↓", "l  → Enter", "q  Esc h ←", "r", "e", "role"],
            _ => vec!["j k  ↑ ↓", "Space b", "q  Esc h ←", "/", "n N", "i"],
        }
    }

    fn draft_key(&self) -> String {
        self.place().who().unwrap_or("").to_string()
    }

    fn editor(&mut self) -> &mut Editor {
        let k = self.draft_key();
        self.drafts.entry(k).or_default()
    }

    /// The content of the input line, if it has focus.
    fn line(&self) -> &str {
        if !self.typing() {
            return "";
        }
        self.drafts.get(&self.draft_key()).map_or("", |e| &e.text)
    }

    fn verbs(&self) -> Vec<&'static Verb> {
        VERBS.iter().filter(|v| self.world.knows(v.name)).collect()
    }

    /// The action of Enter, or of Tab if `after` is set, with its description.
    fn available_action(&self, after: bool) -> (EnterAction, String) {
        let (what, words) = self.requested_action(after);
        match &what {
            EnterAction::Act(act) => match self.world.refuses(act) {
                Some(why) => (EnterAction::Nothing, why),
                None => {
                    let new = self
                        .required_notice(act)
                        .map_or(String::new(), |what| format!(". {what}"));
                    let along = match act {
                        Act::Start { text, .. } | Act::Tell { text, .. } => picture::named(text),
                        _ => Vec::new(),
                    };
                    let names: Vec<String> = along.iter().map(|p| picture::name(p)).collect();
                    let with = if names.is_empty() {
                        String::new()
                    } else {
                        format!("{IMAGES_SEPARATOR}{}", names.join(", "))
                    };
                    (what, words + &with + &new)
                }
            },
            _ => (what, words),
        }
    }

    /// What the user has to be informed about before an action: a provider that receives the thread for the
    /// first time, or a changed price.
    fn required_notice(&self, act: &Act) -> Option<String> {
        let (Act::Tell { who, .. } | Act::Again { who }) = act else {
            return None;
        };
        let a = self.m.get(who)?;
        let price = a
            .new_price
            .as_ref()
            .map(|p| format!("{}{}.", p[..1].to_uppercase(), &p[1..]));
        let all: Vec<String> = a
            .new_provider
            .as_deref()
            .map(new_provider_notice)
            .into_iter()
            .chain(price)
            .collect();
        Some(all.join(" ")).filter(|s| !s.is_empty())
    }

    /// Like `available_action`, but without checking whether this `World` supports the action.
    fn requested_action(&self, after: bool) -> (EnterAction, String) {
        let line = self.line().trim();
        let who = self.place().who();
        let agent = who.and_then(|w| self.m.get(w));
        if let Some(rest) = line.strip_prefix('/').filter(|_| picture::is_command(line)) {
            return self.command(rest, agent);
        }
        if line.is_empty() {
            // The message has not been read yet. Pressing Enter again stops the current step instead of
            // waiting for it.
            if let (Some(a), Place::Talk(_)) = (agent, self.place()) {
                if a.busy() && a.pending.iter().any(|p| !p.2) && self.world.knows("hurry") {
                    return (
                        EnterAction::Act(Act::Hurry { who: a.who.clone() }),
                        "Enter again: stop this step and read it now".into(),
                    );
                }
            }
            let sel = self
                .stack
                .last()
                .and_then(|s| s.sel.clone())
                .filter(|t| !matches!(t, Target::Line(_)));
            return match (sel, agent) {
                (Some(t), _) => {
                    let what = match &t {
                        Target::Talk(w) => format!(
                            "Enter opens {}",
                            self.m.get(w).map_or(w.as_str(), |a| &a.name)
                        ),
                        Target::Folder(f) if self.unfolded.contains(f) => "Enter folds them".into(),
                        Target::Folder(_) => "Enter shows them all".into(),
                        Target::Code(path, line, end, by) => {
                            view::describe_reference(agent, path, *line, *end, *by)
                        }
                        Target::Link(_, t) => match &**t {
                            Target::Code(path, line, end, by) => {
                                view::describe_reference(agent, path, *line, *end, *by)
                            }
                            Target::Talk(w) => format!("Enter opens {w}"),
                            Target::Page(_, file, line, _) => view::opens_page(file, *line),
                            _ => "Enter opens the whole output".into(),
                        },
                        Target::Page(_, file, line, _) => view::opens_page(file, *line),
                        Target::Detail(_) => "Enter opens the output".into(),
                        Target::At(..) => "Enter opens it".into(),
                        Target::Turn(_) => "Enter opens it".into(),
                        Target::Line(_) => "Enter opens it".into(),
                        Target::Set(_) => "Enter change".into(),
                        Target::Edit(_) => "Enter open in your editor".into(),
                        Target::Undo => {
                            "Enter restores the files to their state before this change".into()
                        }
                    };
                    (EnterAction::Go(t), self.hint_line(&what))
                }
                (None, _) => match view::last_conversation_here(&self.m)
                    .filter(|_| *self.place() == Place::Start)
                {
                    Some(a) => (
                        EnterAction::Go(Target::Talk(a.who.clone())),
                        self.hint_line(&format!("Enter continues with {}", a.name)),
                    ),
                    None => (EnterAction::Nothing, self.hint_line("")),
                },
            };
        }
        if line == "?" {
            return (
                EnterAction::Show(Place::Help),
                "Enter shows the keys and commands".into(),
            );
        }
        // Input intended for a shell or a pager must not be sent to a model, because that would cost money.
        match line {
            "help" => {
                return (
                    EnterAction::Nothing,
                    "Not sent. /help shows the keys and commands.".into(),
                )
            }
            "quit" | "exit" => {
                return (
                    EnterAction::Nothing,
                    "Not sent. To quit: /quit. Work continues.".into(),
                )
            }
            _ if line.len() > 1 && line.starts_with('-') && !line.contains(char::is_whitespace) => {
                return (
                    EnterAction::Nothing,
                    "Not sent, because it looks like an option. /help shows the commands.".into(),
                )
            }
            _ => {}
        }
        let a = match (agent, who) {
            (Some(a), _) => a,
            // A message intended for a deleted thread must not start a new one, because that would cost
            // money.
            (None, Some(gone)) => {
                return (
                    EnterAction::Nothing,
                    format!("Not sent: {gone} no longer exists. /list shows the others."),
                )
            }
            (None, None) => return self.start(line),
        };
        if let Some(q) = &a.ask {
            if line.bytes().all(|b| b.is_ascii_digit()) {
                let n: usize = line.parse().unwrap_or(0);
                let Some((name, effect)) = n.checked_sub(1).and_then(|i| q.choices.get(i)) else {
                    return (
                        EnterAction::Nothing,
                        format!("There is no option {line} here."),
                    );
                };
                // A question can be answered only where it is displayed.
                if !matches!(self.place(), Place::Talk(_) | Place::Question(_)) {
                    return (
                        EnterAction::Nothing,
                        format!("{} has a question. Open it first, then decide.", a.short()),
                    );
                }
                if !self.is_question_visible(a) {
                    return (
                        EnterAction::Look(a.who.clone()),
                        "Enter shows the whole question again before you decide".into(),
                    );
                }
                if self.has_unread_rows() {
                    return (
                        EnterAction::Nothing,
                        "The question continues below. Read it to the end first: Page Down.".into(),
                    );
                }
                let act = Act::Answer {
                    id: q.id.clone(),
                    pick: Some(n - 1),
                    words: String::new(),
                };
                return (
                    EnterAction::Act(act),
                    format!("Enter answers {n}, {name}: {effect}"),
                );
            }
            let act = Act::Answer {
                id: q.id.clone(),
                pick: None,
                words: line.into(),
            };
            let hint = if accepts_text_answer(q) {
                format!("Enter gives this answer to {}", a.short())
            } else {
                format!(
                    "Enter sends this to {}. To decide, type a number.",
                    a.short()
                )
            };
            return (EnterAction::Act(act), hint);
        }
        // If a source line is displayed, the message refers to it.
        let about = self.about();
        let said = about
            .as_ref()
            .map_or(line.to_string(), |r| format!("{r} {line}"));
        let tell = |after| {
            EnterAction::Act(Act::Tell {
                who: a.who.clone(),
                text: said.clone(),
                after,
                with: Vec::new(),
            })
        };
        if let Some(r) = about {
            return (
                tell(after && a.busy()),
                format!("Enter asks this about {r}"),
            );
        }
        if a.busy() {
            let hint = if after {
                format!("{} gets this when it is done", a.short())
            } else {
                let tab = if self.file_start(false).is_some() {
                    "Tab completes"
                } else {
                    "Tab: when it is done"
                };
                format!(
                    "Enter: {} gets this before its next step · {tab}",
                    a.short()
                )
            };
            (tell(after), hint)
        } else if self.file_start(false).is_some() {
            (
                tell(false),
                format!("Enter sends this to {} · Tab completes", a.short()),
            )
        } else {
            (
                tell(false),
                format!(
                    "Enter sends this to {}, which continues from there",
                    a.short()
                ),
            )
        }
    }

    fn start(&self, words: &str) -> (EnterAction, String) {
        let name = self.new_name(words);
        let about = self
            .world
            .folder()
            .map_or(String::new(), |f| format!(" in {f}"));
        let hint = match self.file_start(false) {
            Some(_) => "Enter starts this as a new thread · Tab completes".into(),
            None => format!("Enter starts this as a new thread{about}: {name}"),
        };
        (
            EnterAction::Act(Act::Start {
                name,
                text: words.into(),
                with: Vec::new(),
            }),
            hint,
        )
    }

    /// The hint line: the action of Enter, threads that need attention, and relevant keys. If there isn't
    /// enough space, the least important keys are omitted first.
    fn hint_line(&self, first: &str) -> String {
        const ALWAYS: u8 = 0;
        const HELP: u8 = 1;
        const BACK: u8 = 2;
        const OPEN: u8 = 3;
        const MORE: u8 = 4;
        let mut t: Vec<(u8, String)> = Vec::new();
        if !first.is_empty() {
            t.push((ALWAYS, first.to_string()));
        }
        if self.stack.len() > 1 {
            t.push((
                BACK,
                if self.stack.len() == 2 {
                    "← list".into()
                } else {
                    "← back".to_string()
                },
            ));
        }
        match self.place() {
            Place::Talk(w)
                if self
                    .m
                    .subagents(w)
                    .iter()
                    .any(|h| h.busy() || h.ask.is_some()) =>
            {
                t.push((OPEN, "→ subagents".into()));
                t.push((MORE, "Ctrl-C stop".into()));
            }
            Place::Talk(w) if self.m.is_busy(w) => t.push((OPEN, "Ctrl-C stop".into())),
            Place::Talk(w) => {
                if let Some(a) = self.m.get(w).filter(|a| !a.busy()) {
                    if a.here && matches!(a.state, State::Failed | State::Stopped) {
                        // If the context was exceeded, retrying without changes would fail again.
                        let way = if a.too_long {
                            "/omit-output, then /retry continues"
                        } else {
                            "/retry continues"
                        };
                        t.insert(0, (ALWAYS, way.into()));
                    }
                    // Printed output isn't interactive. This explains how to open its references.
                    if view::has_openable_references(a) {
                        t.push((OPEN, "→ choose what to open".into()));
                    }
                    if a.turns().len() > 4 {
                        t.push((MORE, "Ctrl-T turns".into()));
                    }
                }
            }
            Place::Saw(_, path, ..) if code::read(path).is_some() => {
                t.push((OPEN, "→ the file as it is now".into()))
            }
            Place::Code(w, path) => {
                let at_line = matches!(
                    self.stack.last().and_then(|s| s.sel.as_ref()),
                    Some(Target::Line(_))
                );
                if let (Some(a), Some((n, _))) = (self.m.get(w), self.marked().filter(|_| at_line))
                {
                    if !view::about_line(a, path, n).is_empty() {
                        t.push((OPEN, "→ where this was mentioned".into()));
                    }
                }
                let marks = self.stack.last().is_some_and(|s| s.mark.is_some());
                t.push((
                    MORE,
                    if marks {
                        "v unmark".into()
                    } else {
                        "v mark from here".into()
                    },
                ));
                t.push((MORE, "e edit".into()));
            }
            _ => {}
        }
        // The available keys differ between pages and conversations, and it isn't obvious where typed text
        // goes.
        match self.place() {
            Place::Desk => t.extend([
                (OPEN, "n new".to_string()),
                (MORE, "/ find".into()),
                (MORE, "q quit".into()),
            ]),
            Place::Role(..) if !self.typing() => {
                if matches!(
                    self.stack.last().and_then(|s| s.sel.as_ref()),
                    Some(Target::Set(_))
                ) {
                    t.push((OPEN, "r reset".into()));
                }
                if !self.role.project {
                    t.push((MORE, "e edit prompt".into()));
                }
            }
            _ if self.is_conversation() || self.typing() => {}
            p => {
                let about = matches!(p, Place::Code(..)) && self.marked().is_some();
                let to = self
                    .about()
                    .filter(|_| about)
                    .map(|r| r.rsplit('/').next().unwrap_or(&r).to_string());
                t.push(to.map_or((OPEN, "i write".into()), |r| {
                    (HELP, format!("i ask about {r}"))
                }));
                t.push((
                    MORE,
                    if self.stack.last().is_some_and(|s| s.search_text.is_some()) {
                        "n N next"
                    } else {
                        "/ find"
                    }
                    .into(),
                ));
            }
        }
        if !matches!(self.place(), Place::Desk) {
            let asks = self.asks_from_here();
            if let Some(next) = asks.first() {
                let name = next.rsplit('/').next().unwrap_or(next);
                let more = if asks.len() > 1 {
                    format!(", {} more", asks.len() - 1)
                } else {
                    String::new()
                };
                t.push((ALWAYS, format!("Ctrl-N {name} needs you{more}")));
            }
        }
        if let Some((name, how)) = self
            .world
            .ended()
            .last()
            .filter(|_| self.m.asks().is_empty())
        {
            let more = self.world.ended().len() - 1;
            let more = if more > 0 {
                format!(", {more} more")
            } else {
                String::new()
            };
            t.push((ALWAYS, format!("Ctrl-N {name} {how}{more}")));
        }
        t.push((HELP, "? help".into()));
        let room = self
            .room()
            .saturating_sub(self.as_of().map_or(0, |t| width(&t) + 2));
        loop {
            let line = t
                .iter()
                .map(|x| x.1.as_str())
                .collect::<Vec<_>>()
                .join("   ");
            let last = t.iter().map(|x| x.0).max().unwrap_or(ALWAYS);
            // The key for going back is more important than the time.
            let room = if last <= BACK { self.room() } else { room };
            if last == ALWAYS || width(&line) <= room {
                return line;
            }
            // Omit one entry at a time, so that no more than necessary are lost.
            if let Some(at) = t.iter().rposition(|x| x.0 == last) {
                t.remove(at);
            }
        }
    }

    /// The age of the displayed data, if it isn't updated automatically.
    fn as_of(&self) -> Option<String> {
        if matches!(
            self.place(),
            Place::Role(..) | Place::Help | Place::Costs | Place::Stats
        ) {
            return None;
        }
        let looked = self
            .place()
            .who()
            .and_then(|w| self.m.get(w))
            .map_or(self.m.looked, |a| a.looked);
        looked.map(|at| format!("last checked {}", view::clock(at, self.m.now)))
    }

    fn placeholder(&self) -> String {
        let agent = self.place().who().and_then(|w| self.m.get(w));
        if let Some(r) = self.about() {
            return format!("Ask about {}", r.rsplit('/').next().unwrap_or(&r));
        }
        match agent {
            None => "What shall we do?".into(),
            Some(a) => match &a.ask {
                Some(q) if accepts_text_answer(q) => "Type a number or a message".into(),
                Some(_) => "Choose a number or type a message".into(),
                None => format!("Say something to {}", a.short()),
            },
        }
    }

    /// Open questions other than the current one, starting with this thread and continuing in list order.
    fn asks_from_here(&self) -> Vec<String> {
        let here = self.place().who().unwrap_or("");
        let top = here.split('/').next().unwrap_or("");
        let all: Vec<&Agent> = self.m.asks();
        let at = self.m.agents.iter().position(|a| a.who == top).unwrap_or(0);
        let place = |a: &Agent| {
            self.m
                .agents
                .iter()
                .position(|x| Some(x.who.as_str()) == a.who.split('/').next())
                .unwrap_or(0)
        };
        let n = self.m.agents.len().max(1);
        let mut asks: Vec<&&Agent> = all.iter().filter(|a| a.who != here).collect();
        asks.sort_by_key(|a| {
            if top.is_empty() {
                place(a)
            } else {
                (place(a) + n - at) % n
            }
        });
        asks.into_iter().map(|a| a.who.clone()).collect()
    }

    fn next_ask(&mut self) {
        match self.asks_from_here().first() {
            Some(w) => self.go(Place::Talk(w.clone())),
            None => {
                if let Some((w, _)) = self
                    .world
                    .ended()
                    .last()
                    .cloned()
                    .filter(|_| self.m.asks().is_empty())
                {
                    return self.go(Place::Talk(w));
                }
                self.note = Some(if self.m.asks().is_empty() {
                    "Nothing needs your attention.".into()
                } else {
                    "This is the only thread that needs your attention.".into()
                })
            }
        }
    }

    fn is_question_visible(&self, a: &Agent) -> bool {
        !matches!(self.place(), Place::Talk(_))
            || self
                .visible_question
                .as_ref()
                .is_some_and(|s| Some(&s.0) == full_question(a).as_ref())
    }

    /// Track the position of the question as the screen scrolls: `lines` were printed, and `live` rows are
    /// displayed below. Rows that scrolled off the screen don't return when the number of rows below
    /// decreases.
    fn track_question_scroll(&mut self, lines: usize, live: usize) {
        let h = self.term.h;
        self.visible_question = self
            .visible_question
            .take()
            .map(|(q, n)| (q, n + lines))
            .filter(|(_, n)| n + live <= h);
    }

    /// Whether part of a question that is longer than the screen has not been displayed yet.
    fn has_unread_rows(&self) -> bool {
        let Place::Question(w) = self.place() else {
            return false;
        };
        let Some(q) = self.m.get(w).and_then(|a| a.ask.as_ref()) else {
            return false;
        };
        let end = 2 + view::ask_rows(q, self.term.w).len();
        self.question_rows_shown
            .get(&format!("{q:?}"))
            .is_none_or(|&seen| seen < end)
    }

    /// The command most similar to a mistyped one, with at most three differences.
    fn similar_command(&self, word: &str) -> Option<&'static str> {
        // This is pasted text and not a command.
        if word.len() > 20 {
            return None;
        }
        // The names of these commands in similar programs.
        const ELSEWHERE: &[(&str, &str)] = &[
            ("agents", "subagents"),
            ("clear", "new"),
            ("compact", "omit-output"),
            ("context", "cost"),
            ("delete", "rm"),
            ("ls", "list"),
            ("permissions", "role"),
            ("provider", "model"),
            ("resume", "list"),
            ("rewind", "undo"),
            ("sessions", "list"),
            ("status", "list"),
            ("think", "effort"),
            ("threads", "list"),
            ("tokens", "cost"),
            ("usage", "stats"),
        ];
        if let Some((_, name)) = ELSEWHERE.iter().find(|x| x.0 == word) {
            return self
                .verbs()
                .iter()
                .find(|v| v.name == *name)
                .map(|v| v.name);
        }
        let near = |v: &Verb| crate::text::edit_distance(word, v.name);
        let verbs = self.verbs();
        let least = verbs
            .iter()
            .map(|v| near(v))
            .min()
            .filter(|&n| n <= word.chars().count() / 3)?;
        let mut fits = verbs.iter().filter(|v| near(v) == least);
        fits.next()
            .filter(|_| fits.next().is_none())
            .map(|v| v.name)
    }

    fn command(&self, rest: &str, here: Option<&Agent>) -> (EnterAction, String) {
        let no = |t: &str| (EnterAction::Nothing, t.to_string());
        let (word, args) = rest.split_once(char::is_whitespace).unwrap_or((rest, ""));
        let args = args.trim();
        if let (Ok(n), Some(a)) = (word.parse::<usize>(), here) {
            return match view::detail(a, n) {
                Some(i) => (
                    EnterAction::Show(Place::Detail(a.who.clone(), i)),
                    format!("Enter shows the output of number {n}"),
                ),
                None => no("There is no output with that number here."),
            };
        }
        if word == "honk" {
            return (EnterAction::Honk, "Enter honks".into());
        }
        if ["dogs", "frank", "wayne"].contains(&word) {
            return (EnterAction::Dogs, "Enter calls Frank and Wayne".into());
        }
        let fits: Vec<&Verb> = self
            .verbs()
            .into_iter()
            .filter(|v| v.name.starts_with(word))
            .collect();
        if fits.is_empty() && VERBS.iter().any(|v| v.name.starts_with(word)) {
            return no("That word comes later.");
        }
        let verb = match (fits.iter().find(|v| v.name == word), fits.as_slice()) {
            (Some(_), all) if self.selected_index.is_some() => {
                all[self.selected_command(word, all).min(all.len() - 1)].name
            }
            (Some(v), _) => v.name,
            (None, [one]) => one.name,
            // The selected entry, as in every menu.
            (None, [_, ..]) if args.is_empty() => {
                fits[self.selected_command(word, &fits).min(fits.len() - 1)].name
            }
            // Only suggest the command. It has to be typed or completed before it runs.
            (None, []) => {
                return no(&match self.similar_command(word) {
                    Some(v) => format!("Unknown command. Did you mean /{v}? Tab completes it."),
                    None => "Unknown command. /help lists all commands.".into(),
                })
            }
            _ => return no("Keep typing, or press Tab to complete."),
        };
        // The thread to which a command applies: the named, open or selected one.
        let named = || -> Result<&Agent, (EnterAction, String)> {
            if !args.is_empty() {
                if let Some(h) = here.filter(|_| !args.contains('/')) {
                    let top = h.who.split('/').next().unwrap_or("");
                    if let Some(a) = self.m.get(&format!("{top}/{args}")) {
                        return Ok(a);
                    }
                }
                return self.m.find(args).map_err(|e| match e {
                    NotFound::NoMatch(why) => (EnterAction::NoThread, why),
                    NotFound::Unclear(why) => (EnterAction::Nothing, why),
                });
            }
            let sel = match self.stack.last().and_then(|s| s.sel.as_ref()) {
                Some(Target::Talk(w)) => self.m.get(w),
                _ => None,
            };
            here.or(sel).ok_or_else(|| {
                (
                    EnterAction::Nothing,
                    "Specify the name of a thread.".to_string(),
                )
            })
        };
        macro_rules! which {
            () => {
                match named() {
                    Ok(a) => a,
                    Err(e) => return e,
                }
            };
        }
        match verb {
            "new" if args.is_empty() => no("Add your question: /new ..."),
            "new" => self.start(args),
            "show" => {
                let a = which!();
                if here.is_some_and(|h| h.who == a.who) {
                    return (
                        EnterAction::Show(Place::All(a.who.clone())),
                        format!("Enter shows {} from the beginning", a.name),
                    );
                }
                (
                    EnterAction::Go(Target::Talk(a.who.clone())),
                    format!("Enter opens {}", a.name),
                )
            }
            "subagents" => {
                let a = which!();
                let top = a.who.split('/').next().unwrap_or("").to_string();
                if self.m.subagents(&top).is_empty() {
                    return (EnterAction::Nothing, format!("{top} has no subagents."));
                }
                (
                    EnterAction::Show(Place::Subagents(top)),
                    format!(
                        "Enter shows them: {}",
                        view::plural(self.m.subagents(&a.who).len().max(1), "subagent")
                    ),
                )
            }
            "with" => {
                let (names, words) = args.split_once(char::is_whitespace).unwrap_or((args, ""));
                if words.is_empty() {
                    return no(
                        "Tab inserts the selected model. Separate several with commas, then type your question.",
                    );
                }
                let with: Vec<String> = names
                    .split(',')
                    .filter(|n| !n.is_empty())
                    .map(str::to_string)
                    .collect();
                let all = self.routes("");
                if let Some(n) = with
                    .iter()
                    .find(|n| !all.is_empty() && !all.iter().any(|r| r.name == **n))
                {
                    return no(&format!("This role doesn't allow a model named {n}."));
                }
                if let Some((n, why)) = all
                    .iter()
                    .filter(|r| with.contains(&r.name))
                    .find_map(|r| Some((&r.name, r.trouble.as_ref()?)))
                {
                    return no(&format!("{n} is not usable: {why}"));
                }
                let first = with.join(" and ");
                let text = words.trim().to_string();
                match here {
                    Some(a) => (
                        EnterAction::Act(Act::Tell {
                            who: a.who.clone(),
                            text,
                            after: false,
                            with,
                        }),
                        format!(
                            "Enter asks {first} first, then {} with their findings",
                            a.short()
                        ),
                    ),
                    None => {
                        let name = self.new_name(&text);
                        let hint = format!("Enter starts {name}, which asks {first} first");
                        (EnterAction::Act(Act::Start { name, text, with }), hint)
                    }
                }
            }
            "queue" => match here {
                _ if args.is_empty() => no("Add your message: /queue ..."),
                Some(a) => (
                    EnterAction::Act(Act::Tell {
                        who: a.who.clone(),
                        text: args.into(),
                        after: true,
                        with: Vec::new(),
                    }),
                    match a.busy() {
                        true => format!("Enter: {} gets this when it is done", a.short()),
                        false => format!(
                            "Enter sends this to {} now, because it is not working",
                            a.short()
                        ),
                    },
                ),
                None => no("Open the thread first."),
            },
            "unsend" => match here.and_then(|a| a.pending.last()) {
                Some((_, t, _)) => (
                    EnterAction::Unsend,
                    format!("Enter withdraws: {}", cut(&crate::text::one_line(t), 60)),
                ),
                None => no("There are no unread messages."),
            },
            "stop" => {
                let a = which!();
                if !self.m.is_busy(&a.who) && self.m.asks_of(&a.who).is_empty() {
                    let how = match a.state.word() {
                        how @ ("finished" | "failed" | "stopped") => format!("it {how}"),
                        how => how.to_string(),
                    };
                    return (
                        EnterAction::Nothing,
                        format!("{} is not working: {how}.", a.name),
                    );
                }
                let n = self
                    .m
                    .subagents(&a.who)
                    .iter()
                    .filter(|w| w.busy() || w.ask.is_some())
                    .count();
                let with = if n > 0 {
                    format!(" and {}", view::plural(n, "subagent"))
                } else {
                    String::new()
                };
                let sent = self.m.total(&a.who).owed;
                let open = if sent > 0 {
                    format!(
                        " {} may still be billed.",
                        if sent == 1 {
                            "1 request already sent".into()
                        } else {
                            format!("{sent} requests already sent")
                        }
                    )
                } else {
                    String::new()
                };
                (
                    EnterAction::Act(Act::Stop { who: a.who.clone() }),
                    format!(
                        "Enter, or Ctrl-C again, stops {}{with}. Completed work is kept.{open}",
                        a.name
                    ),
                )
            }
            "retry" => {
                let a = which!();
                if a.busy() || a.ask.is_some() {
                    return (
                        EnterAction::Nothing,
                        format!("{} is still running.", a.name),
                    );
                }
                if !a.pending.is_empty() {
                    return (
                        EnterAction::Act(Act::Again { who: a.who.clone() }),
                        format!("Enter continues {}, which then reads your message", a.name),
                    );
                }
                if a.here && a.state == State::Finished {
                    return (
                        EnterAction::Nothing,
                        format!("{} is finished. To continue, send a message.", a.name),
                    );
                }
                let twice = if a.resend {
                    ". This repeats the last request, which may already have been billed"
                } else {
                    ""
                };
                (
                    EnterAction::Act(Act::Again { who: a.who.clone() }),
                    format!("Enter continues {} where it ended{twice}", a.name),
                )
            }
            "model" => (
                EnterAction::Menu(MenuKind::Model),
                "Enter shows the available models".into(),
            ),
            "role" => (
                EnterAction::Menu(MenuKind::Role),
                "Enter shows the roles, to select or change one".into(),
            ),
            "effort" => (
                EnterAction::Menu(MenuKind::Effort),
                "Enter shows the available reasoning efforts".into(),
            ),
            "cost" if args.is_empty() && self.world.refreshed_at().is_some() => (
                EnterAction::Show(Place::Costs),
                "Enter shows the usage of all threads by day and model".into(),
            ),
            "stats" => (
                EnterAction::Show(Place::Stats),
                "Enter shows requests, tokens, cache use and cost by period".into(),
            ),
            "cost" => {
                let a = which!();
                (
                    EnterAction::Show(Place::Cost(a.who.clone())),
                    format!("Enter shows the usage of {}", a.name),
                )
            }
            "search" if args.is_empty() => no("Add a search term: /search ..."),
            "search" => {
                let found = self.found(args);
                let more = if self.world.is_reading() {
                    " · still reading the threads"
                } else if self.world.unread() > 0 {
                    " · some threads could not be read"
                } else if !code::ready() {
                    " · still reading the file names"
                } else if !code::named() {
                    " · some file names could not be read"
                } else {
                    ""
                };
                let more = match self.is_command(args) {
                    Some(v) => format!("{more} · Tab makes it the command /{v}"),
                    None => more.to_string(),
                };
                match self.chosen(&found).and_then(|i| found.get(i)) {
                    Some((row, t)) => {
                        let name = row.get(1).map_or("", |x| x.1.trim());
                        (
                            EnterAction::Go(t.clone()),
                            format!(
                                "Enter opens {name}{}{more}",
                                if found.len() > 1 {
                                    format!(" · ↑ ↓ choose from {}", found.len())
                                } else {
                                    String::new()
                                }
                            ),
                        )
                    }
                    None if !code::ready() => no("Still reading the file names in this folder."),
                    None if !found.is_empty() => {
                        no("Your selection no longer exists. ↑ ↓ select another.")
                    }
                    None => (
                        EnterAction::Nothing,
                        format!("No matches in threads or file names{more}."),
                    ),
                }
            }
            "diff" => {
                let a = which!();
                (
                    EnterAction::Show(Place::Diff(a.who.clone())),
                    format!("Enter shows the last change in {}", a.name),
                )
            }
            "undo" => {
                let a = which!();
                if self.m.is_busy(&a.who) {
                    return (
                        EnterAction::Nothing,
                        format!("{} is working. Stop it first.", a.name),
                    );
                }
                (
                    EnterAction::PreviewUndo(a.who.clone()),
                    format!("Enter shows what undo would revert in {}", a.name),
                )
            }
            "omit-output" => {
                let a = which!();
                if self.m.is_busy(&a.who) {
                    return (
                        EnterAction::Nothing,
                        format!("{} is working. Stop it first.", a.name),
                    );
                }
                (
                    EnterAction::Act(Act::Shorten { who: a.who.clone() }),
                    format!("Enter stops sending images and command output of {}. You can still see them", a.name),
                )
            }
            "rename" => match here {
                Some(a) if a.is_subagent() => {
                    no("A subagent can't be renamed, because its lead refers to it by name.")
                }
                _ if args.is_empty() => no("Add the new name: /rename ..."),
                Some(a) => {
                    let name = slug(args, 40);
                    if self
                        .m
                        .agents
                        .iter()
                        .any(|x| x.name == name || x.who == name)
                    {
                        return (
                            EnterAction::Nothing,
                            format!("The name {name} is already in use."),
                        );
                    }
                    (
                        EnterAction::Act(Act::Name {
                            who: a.who.clone(),
                            name: name.clone(),
                        }),
                        format!("Enter renames {} to {name}", a.name),
                    )
                }
                None => no("Open the thread first."),
            },
            "fork" => {
                let a = which!();
                if a.busy() {
                    return (
                        EnterAction::Nothing,
                        format!("{} is still working.", a.name),
                    );
                }
                (
                    EnterAction::Menu(MenuKind::Fork(a.who.clone())),
                    format!("Enter copies {}, completely or up to a message", a.name),
                )
            }
            "archive" => {
                let a = which!();
                if a.is_subagent() {
                    return (
                        EnterAction::Nothing,
                        "A subagent can't be archived separately from its lead.".into(),
                    );
                }
                if self.m.is_busy(&a.who) || !self.m.asks_of(&a.who).is_empty() {
                    return (
                        EnterAction::Nothing,
                        format!("{} is still working or needs your answer.", a.name),
                    );
                }
                if a.away {
                    return (
                        EnterAction::PutBack(a.who.clone()),
                        format!("{} is already archived.", a.name),
                    );
                }
                (
                    EnterAction::Act(Act::PutAway { who: a.who.clone() }),
                    format!(
                        "Enter removes {} from the list. /search still finds it.",
                        a.name
                    ),
                )
            }
            "rm" => {
                // Typing the full name serves as confirmation.
                let Some(a) = self.m.agents.iter().find(|a| a.name == args) else {
                    let which = here.map_or("NAME".into(), |a| a.name.clone());
                    return (
                        EnterAction::Nothing,
                        format!("To delete it permanently, type its full name: /rm {which}"),
                    );
                };
                if self.m.is_busy(&a.who) {
                    return (
                        EnterAction::Nothing,
                        format!("{} is still working.", a.name),
                    );
                }
                (
                    EnterAction::Act(Act::Remove { who: a.who.clone() }),
                    format!("Enter permanently deletes {}.", a.name),
                )
            }
            "copy" => {
                let Some(a) = here else {
                    return no("Open a thread first.");
                };
                match view::copied(a, args) {
                    Ok((what, hint)) => (EnterAction::Copy(what), format!("Enter copies {hint}")),
                    Err(e) => (EnterAction::Nothing, e),
                }
            }
            "help" => (
                EnterAction::Show(Place::Help),
                "Enter shows the keys and commands".into(),
            ),
            "list" => (
                EnterAction::Show(Place::Desk),
                "Enter goes to the list".into(),
            ),
            "sources" => {
                let a = which!();
                (
                    EnterAction::Show(Place::Refs(a.who.clone())),
                    format!(
                        "Enter shows the sources of {} and whether they have changed",
                        a.name
                    ),
                )
            }
            "goose" => (
                EnterAction::Goose,
                if self.goose.here {
                    "Enter sends Gossamer away until you call her".into()
                } else {
                    "Enter calls Gossamer back".into()
                },
            ),
            "quit" => (EnterAction::Leave, "Enter quits. Work continues.".into()),
            _ => no("This command is only available in the shell."),
        }
    }

    /// The name is taken from the user's message. Generating a title would require an additional request.
    fn new_name(&self, text: &str) -> String {
        let words = picture::without(text);
        let base = slug(
            if words.trim().is_empty() {
                "picture"
            } else {
                &words
            },
            24,
        );
        let taken = |n: &str| self.m.agents.iter().any(|a| a.name == n || a.who == n);
        if !taken(&base) {
            return base;
        }
        (2..)
            .map(|i| format!("{base}-{i}"))
            .find(|n| !taken(n))
            .unwrap_or(base)
    }

    // ---- keyboard ----

    fn key(&mut self, k: Key) -> Result<bool, String> {
        self.follow_moved_citation();
        let had_note = self.note.take().is_some();
        if self.page_search.is_some() {
            self.search_key(k);
            return Ok(false);
        }
        if !self.menus.is_empty() {
            return self.menu_key(k);
        }
        // On pages, letter keys navigate. Only keys with the same meaning everywhere are handled below.
        if !self.typing() {
            if let Some(leaves) = self.page_key(&k)? {
                return Ok(leaves);
            }
        }
        let was_command = picture::is_command(self.line());
        let was_typing = self.typing();
        let done = matches!(k, Key::Enter);
        let leaves = self.any_key(k, had_note)?;
        // After a command, the page regains focus. The draft is preserved.
        if done && was_typing && self.line().is_empty() && was_command {
            self.focus_page();
        }
        // For these commands, the argument is typed in the menu.
        for (command, what) in [
            ("/model ", MenuKind::Model),
            ("/effort ", MenuKind::Effort),
            ("/role ", MenuKind::Role),
        ] {
            if let Some(name) = self.line().strip_prefix(command).map(str::to_string) {
                *self.editor() = Editor::default();
                self.focus_page();
                self.choose(what, &name);
            }
        }
        Ok(leaves)
    }

    fn any_key(&mut self, k: Key, had_note: bool) -> Result<bool, String> {
        // If there is a list below the input line, these keys move its selection. Otherwise, they navigate
        // the input history, as in a shell.
        let lists = self.has_command_list();
        let k = match k {
            Key::Ctrl('p') => Key::Up,
            Key::Ctrl('n')
                if lists
                    || self
                        .drafts
                        .get(&self.draft_key())
                        .is_some_and(|e| e.history_index > 0) =>
            {
                Key::Down
            }
            k => k,
        };
        if !matches!(
            k,
            Key::Up | Key::Down | Key::Enter | Key::Tab | Key::Ctrl('n' | 'p')
        ) {
            self.selected_index = None;
            self.selected_result = None;
        }
        // The command was inserted by Ctrl-C. If the user continues typing, it is replaced.
        if std::mem::take(&mut self.inserted_by_ctrl_c)
            && matches!(&k, Key::Text(t) | Key::Paste(t) if !t.starts_with(' '))
        {
            *self.editor() = Editor::default();
        }
        let empty = self.line().is_empty();
        match k {
            // As in a pager.
            Key::Text(t) if t == " " && empty && matches!(self.place(), Place::Question(_)) => {
                self.scroll(self.term.h as isize * 2 / 3)
            }
            Key::Text(t) if t == "?" && empty => self.go(Place::Help),
            Key::Text(t) => self.editor().insert(&t),
            Key::Paste(t) => self.editor().insert(&t),
            Key::NewLine => self.editor().insert("\n"),
            // The line is already empty, so return focus to the page.
            Key::Backspace if empty => self.focus_page(),
            Key::Backspace => {
                let e = self.editor();
                let from = e.prev();
                let to = e.at;
                e.delete(from, to);
            }
            Key::Delete => {
                let e = self.editor();
                let (from, to) = (e.at, e.next());
                e.delete(from, to);
            }
            Key::Left | Key::WordLeft if empty => self.back(),
            Key::WordRight if empty => self.go_forward(),
            Key::Right if empty => self.open_selected(),
            Key::Ctrl('n') => self.next_ask(),
            Key::Ctrl('f') => self.focus_input("/search "),
            Key::Ctrl('r') => self.choose(MenuKind::Past, ""),
            Key::Ctrl('t') => match self
                .place()
                .who()
                .map(|w| w.split('/').next().unwrap_or(w).to_string())
            {
                Some(w) => self.go(Place::Turns(w)),
                None => self.note = Some("Open a thread first.".into()),
            },
            Key::Ctrl('o') => {
                let who = self.place().who().map(str::to_string);
                let last = who.and_then(|w| self.m.get(&w)).and_then(|a| {
                    (0..a.entries.len())
                        .rev()
                        .find(|&i| view::detail_no(a, i).is_some())
                        .map(|i| Place::Detail(a.who.clone(), i))
                });
                match last {
                    Some(p) => self.go(p),
                    None => self.note = Some("No command has run here yet.".into()),
                }
            }
            Key::Left => self.editor().at = self.editor().prev(),
            Key::Right => self.editor().at = self.editor().next(),
            Key::Home if empty => self.scroll(isize::MIN / 2),
            Key::End if empty => self.scroll(isize::MAX / 2),
            Key::Home | Key::Ctrl('a') => self.editor().at = self.editor().line_start(),
            Key::End | Key::Ctrl('e') => self.editor().at = self.editor().line_end(),
            Key::WordLeft => self.editor().at = self.editor().word_left(),
            Key::WordRight => self.editor().at = self.editor().word_right(),
            Key::Ctrl('u') => self.cut(Editor::line_start),
            Key::Ctrl('k') => self.cut(Editor::line_end),
            Key::Ctrl('w') => self.cut(Editor::word_back),
            Key::CutWordLeft => self.cut(Editor::word_left),
            Key::CutWordRight => self.cut(Editor::word_right),
            Key::Ctrl('y') => {
                let text = self.cut.0.clone();
                self.editor().insert(&text);
            }
            Key::Ctrl('l') => {
                if self.world.refreshed_at().is_some() {
                    let who = self.place().who().map(str::to_string);
                    self.update_state(who.as_deref());
                }
                self.term.resized();
            }
            Key::Ctrl('z') => {
                self.term.suspend();
                self.visible_question = None;
            }
            Key::Ctrl('g') => self.open_in_editor(),
            Key::Ctrl('c') => {
                // Pressing Ctrl-C twice stops the work immediately.
                if self.line().trim() == "/stop"
                    && matches!(
                        self.available_action(false).0,
                        EnterAction::Act(Act::Stop { .. })
                    )
                {
                    return self.enter(false);
                }
                if !empty {
                    self.save_replaced_text();
                    let old = std::mem::take(self.editor()).text;
                    if !picture::is_command(&old) {
                        self.history.push(old);
                        self.note = Some("Cleared. ↑ restores it.".into());
                    }
                } else {
                    let who = self.place().who().map(str::to_string);
                    match who.filter(|w| self.m.is_busy(w) || !self.m.asks_of(w).is_empty()) {
                        Some(_) => {
                            self.focus_input("/stop");
                            self.inserted_by_ctrl_c = true;
                        }
                        None if now() < self.quit_requested_at + 2_000 => return Ok(true),
                        None => {
                            self.quit_requested_at = now();
                            self.note = Some("Press Ctrl-C again to quit.".into());
                        }
                    }
                }
            }
            Key::Ctrl('d') if empty => return Ok(true),
            Key::Ctrl('d') => {
                let e = self.editor();
                e.delete(e.at, e.next());
            }
            Key::Esc if picture::is_command(self.line()) => *self.editor() = Editor::default(),
            // The text is preserved. Only the focus returns to the page.
            Key::Esc if self.stack.last().is_some_and(|s| s.typing) => self.focus_page(),
            Key::Esc if had_note => {}
            // In a conversation, Escape closes open lists and menus, but never the conversation.
            Key::Esc if self.is_conversation() => {
                let stops = self.place().who().is_some_and(|w| self.m.is_busy(w));
                self.note = empty.then(|| {
                    if stops {
                        "Ctrl-C stops the work."
                    } else {
                        "← goes to the list."
                    }
                    .into()
                });
            }
            Key::Esc => self.back(),
            Key::Up => self.move_vertically(-1),
            Key::Down => self.move_vertically(1),
            // Earlier output is in the terminal's scrollback, and the complete conversation is available as a
            // page.
            Key::PageUp if matches!(self.place(), Place::Talk(_)) => {
                if let Some(w) = self.place().who().map(str::to_string) {
                    self.go(Place::All(w));
                    self.settle_selection();
                    self.scroll(isize::MAX / 2);
                    self.scroll(-(self.term.h as isize * 2 / 3));
                }
            }
            Key::PageUp => self.scroll(-(self.term.h as isize * 2 / 3)),
            Key::PageDown => self.scroll(self.term.h as isize * 2 / 3),
            Key::Tab => self.tab()?,
            Key::Enter => return self.enter(false),
            Key::Ctrl(_) => {}
        }
        Ok(false)
    }

    /// Open the selected entry, or the page behind the current one.
    fn open_selected(&mut self) {
        match (
            self.place().clone(),
            self.stack.last().and_then(|s| s.sel.clone()),
        ) {
            (Place::Talk(w), _)
                if self
                    .m
                    .subagents(&w)
                    .iter()
                    .any(|h| h.busy() || h.ask.is_some()) =>
            {
                self.go(Place::Subagents(w))
            }
            (Place::Talk(w), _) => {
                if let Some(i) = self.m.get(&w).and_then(|a| a.turns().last().copied()) {
                    self.go(Place::Turn(w, i));
                }
            }
            (Place::Saw(w, path, line, end, by), _) => {
                if code::read(&path).is_some() {
                    self.open_file(w, path, line, None, Some((line, end, by)));
                }
            }
            (Place::Code(w, path), Some(Target::Line(n))) => {
                if self
                    .m
                    .get(&w)
                    .is_some_and(|a| !view::about_line(a, &path, n).is_empty())
                {
                    self.go(Place::Lines(w, path, n));
                } else {
                    self.note = Some(format!(
                        "Line {n} has not been mentioned yet. You can ask about it."
                    ));
                }
            }
            (Place::Start, _) => {
                if let Some(w) = view::last_conversation_here(&self.m).map(|a| a.who.clone()) {
                    self.go(Place::Talk(w));
                }
            }
            (_, None | Some(Target::Line(_))) => {}
            // Navigating must not cause an action.
            (_, Some(Target::Undo)) => {
                self.note = Some("Press Enter to undo it. → only opens pages.".into())
            }
            (_, Some(t)) => self.follow(t),
        }
    }

    fn move_vertically(&mut self, by: isize) {
        if let Some(all) = self.choosing(self.line()) {
            let part = list_filter(self.line());
            self.selected_index = Some(
                self.at(part, &all)
                    .saturating_add_signed(by)
                    .min(all.len().saturating_sub(1)),
            );
            return;
        }
        if let Some(word) = self.bare_command() {
            let last = self.matching_commands(word).len().saturating_sub(1);
            self.selected_index = Some(
                self.selected_index
                    .unwrap_or(0)
                    .saturating_add_signed(by)
                    .min(last),
            );
            return;
        }
        if let Some(q) = self.line().strip_prefix("/search ") {
            let found = self.found(q);
            let to = self.chosen(&found).map_or(0, |i| {
                i.saturating_add_signed(by)
                    .min(found.len().saturating_sub(1))
            });
            self.selected_result = found.into_iter().nth(to).map(|x| x.1);
            return;
        }
        if self.line().contains('\n') {
            let e = self.editor();
            let start = e.line_start();
            let col = width(&e.text[start..e.at]);
            let to = if by < 0 {
                start
                    .checked_sub(1)
                    .map(|end| (e.text[..end].rfind('\n').map_or(0, |i| i + 1), end))
            } else {
                let end = e.line_end();
                (end < e.text.len()).then(|| {
                    (
                        end + 1,
                        e.text[end + 1..]
                            .find('\n')
                            .map_or(e.text.len(), |i| end + 1 + i),
                    )
                })
            };
            if let Some((from, end)) = to {
                let mut w = 0;
                e.at = from
                    + clusters(&e.text[from..end])
                        .take_while(|c| {
                            w += c.1;
                            w <= col
                        })
                        .map(|c| c.0.len())
                        .sum::<usize>();
            }
            return;
        }
        if !matches!(self.place(), Place::Talk(_) | Place::Start) {
            self.select(by);
            return;
        }
        let mut past = self.input_history();
        // An edited history entry becomes a new draft.
        let e = self.editor().clone();
        if e.history_index > 0
            && past
                .len()
                .checked_sub(e.history_index)
                .and_then(|i| past.get(i))
                != Some(&e.text)
        {
            self.save_replaced_text();
            past = self.input_history();
        }
        let e = self.editor();
        let back = e.history_index.saturating_add_signed(-by).min(past.len());
        if e.history_index == 0 && back > 0 {
            e.saved_text = std::mem::take(&mut e.text);
        }
        if back != e.history_index {
            let text = if back == 0 {
                std::mem::take(&mut e.saved_text)
            } else {
                past[past.len() - back].clone()
            };
            e.set(&text);
            e.history_index = back;
        }
    }

    /// Everything on a page that can be selected, in reading order.
    fn selectable_entries(page: &Page) -> Vec<(usize, &Target)> {
        let mut out = Vec::new();
        for (i, l) in page.iter().enumerate() {
            out.extend(l.to.iter().filter(|_| !l.tail).map(|t| (i, t)));
            out.extend(l.links.iter().map(|(_, t)| (i, t)));
        }
        out
    }

    /// Select the next entry. If there is none nearby, scroll by one line.
    fn select(&mut self, by: isize) {
        let Some(page) = self.page() else { return };
        let heads = Self::selectable_entries(&page);
        let h = self.height_of(&page);
        let reading = matches!(self.place(), Place::Turn(..) | Place::Detail(..));
        let Some(s) = self.stack.last_mut() else {
            return;
        };
        let at = heads.iter().position(|(_, t)| Some(*t) == s.sel.as_ref());
        let to = match at {
            Some(i) => i.checked_add_signed(by).filter(|&i| i < heads.len()),
            None => (!heads.is_empty()).then_some(0),
        };
        // In text, scroll by lines and select an entry only once it is visible.
        let near =
            to.filter(|&i| !reading || (heads[i].0 + 1 >= s.scroll && heads[i].0 < s.scroll + h));
        match near {
            Some(i) => {
                s.sel = Some(heads[i].1.clone());
                if i == 0 && !reading {
                    s.scroll = 0;
                }
                self.show_selected();
            }
            None if reading || heads.is_empty() => self.scroll(by),
            None => {}
        }
    }

    fn scroll(&mut self, by: isize) {
        let Some(page) = self.page() else { return };
        let h = self.height_of(&page);
        let heads = Self::selectable_entries(&page);
        let Some(s) = self.stack.last_mut() else {
            return;
        };
        s.scroll = s
            .scroll
            .saturating_add_signed(by)
            .min(page.len().saturating_sub(h));
        // Keep the selection visible.
        let at = heads
            .iter()
            .find(|(_, t)| Some(*t) == s.sel.as_ref())
            .map(|x| x.0);
        let fits = |i: usize| i >= s.scroll && i < s.scroll + h;
        if at.is_some_and(|i| !fits(i)) || by.unsigned_abs() > page.len() {
            let mut on = heads.iter().filter(|(i, _)| fits(*i));
            if let Some((_, t)) = if by < 0 { on.next() } else { on.next_back() } {
                s.sel = Some((*t).clone());
            }
        }
    }

    /// The number of fixed rows at the top, which cover the rows below them.
    fn fixed_rows(&self, h: usize) -> usize {
        match self.place() {
            Place::Desk => view::pinned(&self.m, self.term.w, self.term.h).min(h / 2),
            Place::Code(..) if h > 8 => {
                2 + self
                    .cited()
                    .map_or(0, |c| view::cite_rows(&c, self.m.now, self.term.w).len())
                    .min(h / 2)
            }
            Place::Turns(_) if h > 8 => 2,
            _ => 0,
        }
    }

    fn show_selected(&mut self) {
        // An entry can become longer when it is selected.
        let Some(page) = self.page() else { return };
        let h = self.height_of(&page).saturating_sub(1).max(1);
        let pin = self.fixed_rows(h);
        let Some(s) = self.stack.last_mut() else {
            return;
        };
        let Some(from) = Self::selectable_entries(&page)
            .iter()
            .find(|(_, t)| Some(*t) == s.sel.as_ref())
            .map(|x| x.0)
        else {
            return;
        };
        let to = from
            + page[from..]
                .iter()
                .take_while(|l| l.to.is_some() && l.to == s.sel)
                .count()
                .max(1);
        // In the list, keep the heading of the directory visible.
        let heading =
            |l: &&view::Line| s.place == Place::Desk && l.to.is_none() && !l.row.is_empty();
        let from = from - page[..from].iter().rev().take_while(heading).count();
        if from < s.scroll + pin {
            s.scroll = from.saturating_sub(pin);
            if s.scroll <= 1 {
                s.scroll = 0;
            }
        } else if to > s.scroll + h {
            s.scroll = (to - h).min(from.saturating_sub(pin));
        }
    }

    /// The selected entry or, if it isn't visible, the scroll offset. Also returns its position on the
    /// screen.
    fn scroll_anchor(&self) -> Option<(Result<Target, usize>, usize)> {
        let (page, s) = (self.page()?, self.stack.last()?);
        let h = self.height_of(&page);
        let top = s.scroll + if s.scroll > 0 { self.fixed_rows(h) } else { 0 };
        let seen = top..s.scroll + h;
        let chosen = Self::selectable_entries(&page)
            .into_iter()
            .find(|(i, t)| Some(*t) == s.sel.as_ref() && seen.contains(i));
        Some(match chosen {
            Some((i, t)) => (Ok(t.clone()), i - s.scroll),
            None => (
                Err(page[..top.min(page.len())]
                    .iter()
                    .map(count_characters)
                    .sum()),
                top - s.scroll,
            ),
        })
    }

    fn restore_scroll_anchor(&mut self, was: Option<(Result<Target, usize>, usize)>) {
        let (Some((what, down)), Some(page)) = (was, self.page()) else {
            return;
        };
        let row = match &what {
            Ok(t) => Self::selectable_entries(&page)
                .into_iter()
                .find(|(_, x)| *x == t)
                .map(|x| x.0),
            Err(0) => Some(0),
            Err(n) => {
                let mut left = *n;
                page.iter().position(|l| {
                    let past = left < count_characters(l).max(1);
                    left = left.saturating_sub(count_characters(l));
                    past
                })
            }
        };
        let down = down.min(self.height_of(&page).saturating_sub(1));
        if let (Some(row), Some(s)) = (row, self.stack.last_mut()) {
            s.scroll = row.saturating_sub(down);
        }
        if what.is_ok() {
            self.show_selected();
        }
    }

    fn body_height(&self) -> usize {
        self.term.h.saturating_sub(self.bottom().0.len()).max(1)
    }

    /// The number of rows for this page. In a very tall window, the input line would otherwise be far from
    /// the content. Lists above the input line cover the page without moving it.
    fn height_of(&self, page: &Page) -> usize {
        let h = self.body_height();
        if self.term.h <= TALL_WINDOW {
            return h;
        }
        let offered = self.palette().len();
        let near = (h + offered)
            .min(SHORT_PAGE_ROWS.max(page.len() + 1))
            .saturating_sub(offered);
        near.max(h.min(SHORT_PAGE_ROWS / 2))
    }

    /// Ctrl-G: open the displayed file or the draft in the user's editor.
    fn open_in_editor(&mut self) {
        if let (Place::Role(_, name), true) = (self.place().clone(), self.line().is_empty()) {
            return self.write_role(name, RoleFile::Prompt);
        }
        let file = match self.place() {
            Place::Code(_, path) if self.line().is_empty() => crate::code::resolve(path),
            _ => None,
        };
        if file.is_none() && matches!(self.place(), Place::Code(..)) && !self.typing() {
            self.note = Some("The file no longer exists.".into());
            return;
        }
        // Display the draft again before the user continues with it.
        if file.is_none() {
            self.focus_input("");
        }
        let (line, text) = (self.marked().map_or(1, |m| m.0), self.line().to_string());
        let done = self.term.suspend_for(|| match &file {
            Some(file) => edit::open(file, line).map(|()| None),
            None => edit::write(&text).map(Some),
        });
        self.visible_question = None;
        match done {
            Ok(Some(text)) => self.editor().set(&text),
            Ok(None) => {}
            Err(e) => self.note = Some(e),
        }
    }

    /// Edit a file of a role in the user's editor, then return to the page.
    fn write_role(&mut self, name: String, file: RoleFile) {
        let who = self.place().who().map(str::to_string);
        let folder = self.folder_of(who.as_deref());
        let done = self
            .term
            .suspend_for(|| self.world.write_role(&name, file, folder.as_deref()));
        self.visible_question = None;
        let looked = self.need_roles();
        if done.is_ok() {
            self.show_role(who, name);
            // Display the edited file next to the settings.
            if let Some(s) = self.stack.last_mut() {
                s.sel = Some(Target::Edit(file));
            }
        }
        self.note = done.and(looked).err().or(self.note.take());
    }

    fn show_role(&mut self, who: Option<String>, name: String) {
        // The selection in the list doesn't apply to the page.
        self.selected_index = None;
        let place = Place::Role(who, name);
        if *self.place() == place {
            self.load_page(&place);
        } else {
            self.go(place);
        }
    }

    fn tab(&mut self) -> Result<(), String> {
        let line = self.line().to_string();
        if line.is_empty() && matches!(self.place(), Place::Code(..)) {
            if let Some(s) = self.stack.last_mut() {
                s.mark = match (&s.sel, s.mark) {
                    (Some(Target::Line(n) | Target::Link(n, _)), None) => Some(*n),
                    _ => None,
                };
            }
            return Ok(());
        }
        // While the thread is working, Tab also sends a message to be read after the work, so complete only
        // paths in that case.
        let waits = matches!(
            self.available_action(true).0,
            EnterAction::Act(Act::Tell { after: true, .. })
        );
        if let Some((at, start, fits)) = self.file_start(!waits) {
            if let Some(first) = fits.first() {
                let same = (0..first.len())
                    .take_while(|&i| {
                        first.is_char_boundary(i + 1)
                            && fits.iter().all(|f| f.get(..i + 1) == first.get(..i + 1))
                    })
                    .count();
                let whole = fits.len() == 1;
                if whole || same > start.len() {
                    let e = self.editor();
                    // Don't add a space if there already is one.
                    let space = whole && !e.text[e.at..].starts_with(char::is_whitespace);
                    let text = format!("{}{}", &first[..same], if space { " " } else { "" });
                    let to = e.at;
                    e.delete(at, to);
                    e.insert(&text);
                }
            }
            return Ok(());
        }
        // Complete an unknown command with the suggested one.
        if let Some(rest) = line
            .strip_prefix('/')
            .filter(|_| picture::is_command(&line))
        {
            let end = rest.find(' ').unwrap_or(rest.len());
            let (word, after) = rest.split_at(end);
            let is_none = !word.is_empty() && !VERBS.iter().any(|v| v.name.starts_with(word));
            if let Some(v) = self
                .similar_command(word)
                .filter(|_| is_none && !matches!(word, "dogs" | "frank" | "wayne" | "honk"))
            {
                let text = format!("/{v}{}", if after.is_empty() { " " } else { after });
                self.editor().set(&text);
                return Ok(());
            }
        }
        // The selected entry, as in every menu.
        if let Some(word) = self.bare_command().map(str::to_string) {
            let fits = self.matching_commands(&word);
            if let Some(v) = fits.get(self.selected_command(&word, &fits)) {
                let text = format!("/{} ", v.name);
                self.editor().set(&text);
                self.selected_index = None;
            }
            return Ok(());
        }
        if let Some((before, part)) = with_argument(&line) {
            let all = self.routes(part);
            if let Some(r) = all.get(self.at(part, &all)) {
                let text = format!("{before}{}", r.name);
                self.editor().set(&text);
                self.selected_index = None;
            }
            return Ok(());
        }
        if let Some(v) = line
            .strip_prefix("/search ")
            .and_then(|t| self.is_command(t))
        {
            self.editor().set(&format!("/{v}"));
            return Ok(());
        }
        if let Some((verb, part)) = line.split_once(' ').filter(|_| picture::is_command(&line)) {
            let names: Vec<String> = self
                .m
                .agents
                .iter()
                .map(|a| a.name.clone())
                .filter(|n| n.starts_with(part))
                .collect();
            if let [one] = names.as_slice() {
                let text = format!("{verb} {one}");
                self.editor().set(&text);
            }
            return Ok(());
        }
        if !line.trim().is_empty()
            && matches!(
                self.available_action(true).0,
                EnterAction::Act(Act::Tell { after: true, .. })
            )
        {
            self.enter(true)?;
        }
        Ok(())
    }

    fn enter(&mut self, after: bool) -> Result<bool, String> {
        let (mut what, mut hint) = self.available_action(after);
        // The thread may have been created elsewhere since the list was read.
        if matches!(what, EnterAction::NoThread) && self.world.refreshed_at().is_some() {
            let who = self.place().who().map(str::to_string);
            self.update_state(None);
            if who.is_some() {
                self.update_state(who.as_deref());
            }
            (what, hint) = self.available_action(after);
            if matches!(what, EnterAction::Act(_)) {
                return Ok(false);
            }
        }
        let discloses =
            matches!(&what, EnterAction::Act(act) if self.required_notice(act).is_some());
        // If a digit and Enter arrive together, they were pasted and not deliberately typed.
        if (what.requires_visible_hint() || discloses)
            && (self.term.burst
                || hint != self.hint
                || (!self.hint_unchanged_since_key() && now() - self.hint_moved < 700))
        {
            self.note = Some("Not decided yet. Check your choice, then press Enter again.".into());
            return Ok(false);
        }
        // The image was deleted or has only just been named.
        let along = |hint: &str| {
            hint.split_once(IMAGES_SEPARATOR)
                .map(|(_, names)| names.to_string())
        };
        if matches!(what, EnterAction::Act(_)) && along(&hint) != along(&self.hint) {
            self.note =
                Some("Not sent yet. Check the attached images, then press Enter again.".into());
            return Ok(false);
        }
        let line = self.line().trim().to_string();
        let done = |app: &mut Self| {
            if !line.is_empty() {
                // Navigation commands aren't added to the input history.
                app.save_replaced_text();
                if !picture::is_command(&line)
                    || ["/with ", "/queue ", "/new "]
                        .iter()
                        .any(|c| line.starts_with(c))
                {
                    app.history.push(line.clone());
                }
                *app.editor() = Editor::default();
                app.focus_page();
            }
        };
        match what {
            EnterAction::Nothing | EnterAction::NoThread | EnterAction::PutBack(_) => {
                if !line.is_empty() {
                    self.note = Some(hint);
                }
            }
            EnterAction::Go(t) => {
                done(self);
                self.follow(t);
            }
            EnterAction::Show(p) => {
                done(self);
                self.go(p);
            }
            EnterAction::PreviewUndo(who) => {
                done(self);
                let place = Place::Diff(who);
                self.go(place.clone());
                if let Some(s) = self.stack.last_mut().filter(|s| s.place == place) {
                    s.sel = self.diff.0.undoable.as_ref().map(|_| Target::Undo);
                    s.scroll = 0;
                }
            }
            EnterAction::Act(act) => {
                let answered_in = match &act {
                    Act::Tell { who, .. } if !matches!(self.place(), Place::Talk(_)) => {
                        Some(who.clone())
                    }
                    _ => None,
                };
                let stale = match &act {
                    Act::Answer { id, .. } => !self
                        .m
                        .asks()
                        .iter()
                        .any(|a| a.ask.as_ref().is_some_and(|q| q.id == *id)),
                    _ => false,
                };
                let away = matches!(act, Act::PutAway { .. } | Act::Remove { .. });
                let act_kind = matches!(act, Act::Answer { pick: Some(_), .. }).then_some(true);
                let Some(did) = self.act(act) else {
                    return Ok(false);
                };
                done(self);
                let open = if let Act::Start { name, .. } | Act::Fork { name, .. } = did {
                    Some(name)
                } else {
                    None
                };
                if matches!(act_kind, Some(true)) && !stale {
                    let left = self.m.asks().len();
                    self.note = (left == 0).then(|| {
                        "That was the last question. Nothing needs your attention now.".to_string()
                    });
                }
                if stale {
                    self.note = Some(
                        "The question was closed before your answer arrived, so it had no effect."
                            .into(),
                    );
                }
                if let Some(name) = open.filter(|n| self.m.get(n).is_some()) {
                    self.go(Place::Talk(name));
                } else if let Some(w) = answered_in {
                    self.go(Place::Talk(w));
                } else if away && !matches!(self.place(), Place::Desk) {
                    self.go(Place::Desk);
                }
            }
            EnterAction::Unsend => {
                let last = self
                    .place()
                    .who()
                    .and_then(|w| self.m.get(w))
                    .and_then(|a| a.pending.last().cloned());
                if let Some((id, text, _)) = last {
                    if self.act(Act::Untell { id }).is_some() {
                        done(self);
                        self.editor().set(&text);
                    }
                }
            }
            EnterAction::Copy(text) => {
                done(self);
                self.note = Some(copy(&clean(&text)));
            }
            EnterAction::Leave => return Ok(true),
            EnterAction::Honk => {
                done(self);
                self.goose.honk = now() + 700;
                if self.bell {
                    self.term.bell();
                }
            }
            EnterAction::Look(w) => self.go(Place::Question(w)),
            EnterAction::Menu(what) => {
                *self.editor() = Editor::default();
                self.focus_page();
                self.choose(what, "");
            }
            EnterAction::Dogs => {
                done(self);
                if !matches!(self.place(), Place::Start | Place::Talk(_)) {
                    self.go(Place::Start);
                }
                self.goose.dogs = Some((now(), None));
            }
            EnterAction::Goose => {
                done(self);
                self.goose.here = !self.goose.here;
                // If the setting can't be saved, the hint would be incorrect.
                if let Err(e) = goose::keep(self.goose.here) {
                    let so = if self.goose.here { "back" } else { "away" };
                    self.note = Some(format!("Gossamer is {so}, but only until you quit: {e}"));
                }
            }
        }
        Ok(false)
    }

    fn hint_unchanged_since_key(&self) -> bool {
        self.hint_moved == 0
    }

    /// A command that is still being typed.
    fn bare_command(&self) -> Option<&str> {
        self.line()
            .strip_prefix('/')
            .filter(|w| !w.contains(char::is_whitespace) && picture::is_command(self.line()))
    }

    fn matching_commands(&self, word: &str) -> Vec<&'static Verb> {
        self.verbs()
            .into_iter()
            .filter(|v| v.name.starts_with(word))
            .collect()
    }

    /// The index of the selected command: the user's selection, an exact match, or the first one.
    fn selected_command(&self, word: &str, fits: &[&Verb]) -> usize {
        // As in other programs, although `/queue` is listed first.
        let word = if word == "q" { "quit" } else { word };
        self.selected_index
            .or_else(|| fits.iter().position(|v| v.name == word))
            .unwrap_or(0)
    }

    /// Whether there is a list below the input line that ↑ and ↓ navigate.
    fn has_command_list(&self) -> bool {
        self.bare_command().is_some()
            || self.line().starts_with("/search ")
            || with_argument(self.line()).is_some()
    }

    /// The thread to which `/model` applies.
    fn model_of(&self) -> Option<&Agent> {
        self.m.get(self.place().who()?)
    }

    /// The models that match the text after `/with`.
    fn choosing(&self, line: &str) -> Option<Vec<Choice>> {
        with_argument(line).map(|(_, part)| self.routes(part))
    }

    /// The index of the selected model: the user's selection, an exact match, or the current model. This
    /// prevents accidental selection by pressing Enter quickly or by a name that is part of another one.
    fn at(&self, part: &str, all: &[Choice]) -> usize {
        let part = part.trim();
        let now = |c: &Choice| part.is_empty() && (c.goes_by || c.current);
        self.selected_index
            .or_else(|| all.iter().position(|c| c.name == part || now(c)))
            .unwrap_or(0)
    }

    fn routes(&self, part: &str) -> Vec<Choice> {
        let a = self.model_of();
        let mut all = self.world.routes(a.map_or("", |a| &a.who));
        let part = part.trim().to_lowercase();
        all.retain(|r| r.name.contains(&part) || r.about.to_lowercase().contains(&part));
        for r in &mut all {
            r.current |= a.is_some_and(|a| a.route == r.name);
        }
        // Preserve the order defined by the role, but list unusable models last.
        all.sort_by_key(|r| r.trouble.is_some() && !r.current);
        all
    }

    /// The entry displayed as selected. `paint` selects the first one by default. If the selected entry no
    /// longer exists, none is selected.
    fn chosen(&self, found: &[(Row, Target)]) -> Option<usize> {
        found
            .iter()
            .position(|(_, t)| Some(t) == self.selected_result.as_ref())
    }

    fn found(&self, query: &str) -> Vec<(Row, Target)> {
        let file = match self.place() {
            Place::Code(_, path) => Some(path.as_str()),
            _ => None,
        };
        view::jump(&self.m, self.place().who(), file, query, self.term.w)
    }

    /// A file name being typed: its start, the text so far and the matching files. It is either an `@name` or
    /// the beginning of a path. `any`: also accept a name without a slash.
    fn file_start(&self, any: bool) -> Option<(usize, String, Vec<String>)> {
        let e = self.drafts.get(&self.draft_key())?;
        // The thread may use a different directory.
        let who = self
            .place()
            .who()
            .and_then(|w| self.m.agents.iter().find(|a| a.name == w));
        if who
            .and_then(|a| a.folder.as_deref())
            .is_some_and(|f| !crate::code::starts_in(f))
        {
            return None;
        }
        let before = &e.text[..e.at];
        let last = before.rfind(char::is_whitespace);
        let at = last.map_or(0, |i| {
            i + before[i..].chars().next().map_or(1, char::len_utf8)
        });
        let bare = before[at..].trim_start_matches(['(', '"', '\'', '`']);
        let (word, fits) = match before[at..].strip_prefix('@') {
            Some(word) => (word, crate::code::complete(word)),
            None if picture::is_command(&e.text)
                || bare.is_empty()
                || !(any || bare.contains('/')) =>
            {
                return None
            }
            None => (bare, crate::code::begin_with(bare)),
        };
        // If the name is already complete, only the space after it is missing.
        let left = !fits.is_empty() && (any || fits != [word]);
        left.then(|| (e.at - word.len(), word.to_string(), fits))
    }

    // ---- drawing ----

    fn palette(&self) -> Vec<Row> {
        let line = self.line();
        if let Some((.., fits)) = self.file_start(false).filter(|f| !f.1.is_empty()) {
            let mut out: Vec<Row> = fits
                .iter()
                .take(6)
                .map(|f| vec![(S::Dim, format!("  {f}"))])
                .collect();
            if fits.len() > 6 {
                out.push(vec![(S::Dim, "  and more".into())]);
            }
            return out;
        }
        if let Some(choices) = self.choosing(line) {
            let pick = self.at(list_filter(line), &choices);
            let mut all: Vec<Vec<Row>> = Vec::new();
            let words = "  · answers now";
            for (i, r) in choices.into_iter().enumerate() {
                let now = match &r.changed {
                    _ if r.current => words.to_string(),
                    Some(what) => format!("  · has changed: {}", clean(what)),
                    None => String::new(),
                };
                let row = vec![
                    (S::Plain, "  ".to_string()),
                    (S::Plain, r.name.clone()),
                    (S::Dim, now),
                ];
                let mut rows = vec![if i == pick { selected(row, false) } else { row }];
                // Never truncated, because the provider and billing are essential for the decision.
                let about = vec![(
                    if r.trouble.is_some() { S::Bad } else { S::Dim },
                    clean(&r.about).replace('\n', " "),
                )];
                for l in wrap_row(&about, self.term.w.saturating_sub(5))
                    .into_iter()
                    .filter(|_| !r.about.is_empty())
                {
                    rows.push([vec![(S::Plain, "    ".to_string())], l].concat());
                }
                all.push(rows);
            }
            // Show as many rows as fit, always including the selected one.
            let most = (self.term.h / 2).max(3);
            let mut from = 0;
            while from < pick
                && all[from..=pick.min(all.len() - 1)]
                    .iter()
                    .map(Vec::len)
                    .sum::<usize>()
                    > most
            {
                from += 1;
            }
            let (count, mut out) = (all.len(), Vec::new());
            let mut shown = from;
            for rows in all.into_iter().skip(from) {
                if !out.is_empty() && out.len() + rows.len() > most {
                    break;
                }
                out.extend(rows);
                shown += 1;
            }
            if from > 0 || shown < count {
                out.push(vec![(
                    S::Dim,
                    format!(
                        "  {} more · ↑ ↓, or type a part of a name",
                        count - (shown - from)
                    ),
                )]);
            }
            return out;
        }
        if let Some(query) = line
            .strip_prefix("/search ")
            .filter(|q| !q.trim().is_empty())
        {
            let found = self.found(query);
            let most = (self.term.h / 3).clamp(3, 9);
            let at = self.chosen(&found);
            let from = at.map_or(0, |i| (i + 1).saturating_sub(most));
            let mut out: Vec<Row> = found
                .iter()
                .enumerate()
                .skip(from)
                .take(most)
                .map(|(i, (r, _))| {
                    if Some(i) == at {
                        selected(r.clone(), false)
                    } else {
                        r.clone()
                    }
                })
                .collect();
            if found.len() > from + most {
                out.push(vec![(
                    S::Dim,
                    format!("  {} more", found.len() - from - most),
                )]);
            }
            return out;
        }
        let Some(word) = self.bare_command() else {
            return Vec::new();
        };
        let fits = self.matching_commands(word);
        let most = (self.term.h / 3).clamp(3, 12);
        let at = self.selected_command(word, &fits);
        let head = |v: &Verb| format!("/{} {}", v.name, v.args);
        // Show the complete description of the only match.
        if let [v] = fits[..] {
            let head = format!("  {:<20} ", head(v));
            let rows = wrap_row(
                &vec![(S::Dim, v.does.to_string())],
                self.term.w.saturating_sub(head.len()).max(20),
            );
            let blank = " ".repeat(head.len());
            let row = |(i, r): (usize, Row)| {
                [
                    vec![(S::Plain, if i == 0 { &head } else { &blank }.clone())],
                    r,
                ]
                .concat()
            };
            return rows.into_iter().enumerate().map(row).collect();
        }
        let from = (at + 1).saturating_sub(most);
        let widest = fits
            .iter()
            .map(|v| head(v).len())
            .max()
            .unwrap_or(0)
            .clamp(18, 26);
        let row = |(i, v): (usize, &&Verb)| {
            let head = head(v);
            let pad = widest.saturating_sub(head.len()) + 2;
            let room = self.term.w.saturating_sub(head.len() + pad + 3);
            let row = vec![
                (S::Plain, "  ".into()),
                (S::Plain, head),
                (S::Dim, " ".repeat(pad) + &cut(v.does, room)),
            ];
            if i == at {
                selected(row, false)
            } else {
                row
            }
        };
        let mut out: Vec<Row> = fits
            .iter()
            .enumerate()
            .skip(from)
            .take(most)
            .map(row)
            .collect();
        if fits.len() > most {
            out.push(vec![(
                S::Dim,
                format!("  {} of {} · ↑ ↓, or type more of it", at + 1, fits.len()),
            )]);
        }
        out
    }

    /// The maximum width of a row below the input line.
    fn room(&self) -> usize {
        self.term.w.saturating_sub(2)
    }

    /// The number of rows for a menu. It never covers all of the page to which it applies.
    fn menu_room(&self) -> usize {
        (self.term.h * 3 / 4)
            .clamp(6, 34)
            .min(self.term.h.saturating_sub(2))
    }

    fn bottom(&self) -> (Vec<Row>, (usize, usize)) {
        if let Some(m) = self.menus.last() {
            let (rows, cur) = m.rows(self.term.w, self.menu_room(), self.note.as_deref());
            let mut out = if self.term.h >= 12 {
                vec![self.separator()]
            } else {
                Vec::new()
            };
            let at = (out.len() + cur.0, cur.1);
            out.extend(rows);
            return (out, at);
        }
        let mut out =
            if self.separator_shows_context() || (self.term.h >= 8 && !self.is_conversation()) {
                vec![self.separator()]
            } else {
                Vec::new()
            };
        out.extend(self.palette());
        let prompt = self
            .place()
            .who()
            .and_then(|w| self.m.get(w))
            .map_or(S::Bold, |a| S::YarnBold(a.color));
        let mut editor = self
            .drafts
            .get(&self.draft_key())
            .cloned()
            .unwrap_or_default();
        if let Some(a) = self
            .place()
            .who()
            .and_then(|w| self.m.get(w))
            .filter(|a| editor.text.is_empty() && !a.draft.is_empty())
        {
            editor.set(&a.draft);
        }
        let mut at = (out.len(), 0);
        if let Some(seek) = &self.page_search {
            let (rows, cur) = self.search_rows(seek);
            out.extend(rows);
            return (out, (at.0 + cur.0, cur.1));
        }
        // The input line is displayed only when it has focus.
        if self.typing() {
            let (rows, cur) = editor.rows(
                self.term.w,
                (self.term.h / 3).max(1),
                prompt,
                &self.placeholder(),
            );
            at = (out.len() + cur.0, cur.1);
            out.extend(rows);
        }
        if self.term.h >= 20 && !self.typing() {
            if let Place::Role(..) = self.place() {
                let selected = self.stack.last().and_then(|s| s.sel.as_ref());
                out.extend(view::explain_setting(&self.role, selected, self.term.w));
            }
        }
        let hint = self
            .note
            .clone()
            .unwrap_or_else(|| self.available_action(false).1);
        let style = if self.note.is_some() { S::Bold } else { S::Dim };
        let mut hint = wrap_row(&vec![(style, clean(&hint).replace('\n', " "))], self.room());
        // The age of the data is less important than the available actions.
        if let (Some(at), true, [only]) = (self.as_of(), self.line().is_empty(), hint.as_slice()) {
            if row_width(only) + width(&at) + 2 <= self.room() {
                hint = spread(only.clone(), vec![(S::Dim, at)], self.room());
            }
        }
        for r in hint {
            let mut row = vec![(S::Plain, "  ".to_string())];
            row.extend(r);
            out.push(row);
        }
        out.extend(
            self.status_line()
                .into_iter()
                .map(|r| [vec![(S::Plain, "  ".to_string())], r].concat()),
        );
        (out, at)
    }

    fn is_conversation(&self) -> bool {
        matches!(self.place(), Place::Talk(_) | Place::Start)
    }

    /// Whether the separator line shows the context usage.
    fn separator_shows_context(&self) -> bool {
        self.term.h >= 14 && self.is_conversation()
    }

    /// The separator line, which shows the scroll position of a page or the context usage of a thread.
    fn separator(&self) -> Row {
        let a = self.model_of().filter(|_| self.separator_shows_context());
        view::separator(a, &self.scroll_status, self.term.w)
    }

    /// Cut the text between the cursor and the given position.
    fn cut(&mut self, to: fn(&Editor) -> usize) {
        let mut e = self.editor().clone();
        let (at, to) = (e.at, to(&e));
        let text = e.text[at.min(to)..at.max(to)].to_string();
        let joins = (&self.cut.1.text, self.cut.1.at) == (&e.text, at);
        let had = std::mem::take(&mut self.cut.0);
        self.cut.0 = match joins || text.is_empty() {
            true if to < at => text + &had,
            true => had + &text,
            false => text,
        };
        e.delete(at.min(to), at.max(to));
        self.cut.1 = e.clone();
        *self.editor() = e;
    }

    /// How to resolve a problem that prevents asking.
    fn describe_remedy(&self, remedy: Option<Remedy>) -> String {
        if remedy == Some(Remedy::Restart) {
            return "close this window and run skein again".into();
        }
        if remedy == Some(Remedy::OtherRole) {
            return "/role selects a different role, /role talk a conversation".into();
        }
        if self.world.routes("").iter().any(|r| r.trouble.is_none()) {
            return "/model selects a different one".into();
        }
        // `skein config` doesn't change existing files.
        if remedy == Some(Remedy::EditFile) {
            return "correct that file, then press Enter here".into();
        }
        // Report the problem of the selected model first. A missing sign-in for a different one is
        // irrelevant.
        let command = if let Some(Remedy::Run(command)) = remedy {
            command
        } else {
            "config"
        };
        format!("run skein {command} in the shell, then press Enter here")
    }

    /// The status line: the model and the cost so far or, on the start page, the directory and model of the
    /// new thread.
    fn status_line(&self) -> Vec<Row> {
        let (w, rows) = (
            self.room(),
            match self.term.h {
                20.. => 4,
                14.. => 2,
                _ => 1,
            },
        );
        if self.term.h < 8 {
            return Vec::new();
        }
        // The model and the usage are relevant only where a message can be written.
        if !self.typing() && *self.place() != Place::Desk {
            let path = self.breadcrumb();
            let over = width(&path).saturating_sub(w);
            let path = match over {
                0 => path,
                // The current page is at the end.
                _ => {
                    let mut from = path.len();
                    for (i, _) in path.char_indices().rev() {
                        if width(&path[i..]) + 1 > w {
                            break;
                        }
                        from = i;
                    }
                    format!("…{}", &path[from..])
                }
            };
            return vec![vec![(S::Dim, path)]];
        }
        let starts = matches!(
            self.available_action(false).0,
            EnterAction::Act(Act::Start { .. })
        );
        if let Some(a) = self.model_of().filter(|_| !starts) {
            return view::status_line(&self.m, a, w, rows, self.separator_shows_context());
        }
        // The thread was deleted elsewhere.
        if self.place().who().is_some() && !starts {
            return Vec::new();
        }
        if let Some(lack) = self.world.start_problem() {
            return vec![vec![(
                S::Dim,
                cut(
                    &format!("not ready: {}", self.describe_remedy(lack.remedy)),
                    w,
                ),
            )]];
        }
        let new = self.world.routes("").into_iter().find(|r| r.goes_by);
        let begins = |r: Choice| {
            let folder = self
                .world
                .folder()
                .map_or(String::new(), |f| format!(" in {f}"));
            let role = self
                .world
                .role()
                .map_or(String::new(), |r| format!(" · role {r}"));
            // The model and billing come first, in case the line is truncated.
            wrap_row(
                &vec![(S::Dim, format!("{}{role} · a new thread{folder}", r.brief))],
                w,
            )
        };
        let mut out = new.map_or(Vec::new(), begins);
        out.truncate(rows);
        out
    }

    /// Initially select the first entry that needs attention. After that, the selection is controlled by the
    /// user.
    fn settle_selection(&mut self) {
        let Some(page) = self.page() else { return };
        let asking = self
            .m
            .asks()
            .first()
            .map(|a| a.who.split('/').next().unwrap_or("").to_string());
        let desk = matches!(self.place(), Place::Desk);
        let h = self.height_of(&page);
        let Some(s) = self.stack.last_mut() else {
            return;
        };
        let heads = Self::selectable_entries(&page);
        if s.sel.is_some() && heads.iter().any(|(_, t)| Some(*t) == s.sel.as_ref()) {
            return;
        }
        let first = page.iter().find(|l| {
            desk && matches!((&l.to, &asking), (Some(Target::Talk(w)), Some(a)) if w == a)
        });
        let last = page
            .iter()
            .rev()
            .find(|l| (desk || matches!(s.place, Place::Turns(_))) && l.to.is_some());
        s.sel = first.or(last).and_then(|l| l.to.clone());
        // In text, prefer the first cited line, then the first file, then command output and adjacent turns.
        let code = |line: bool| {
            heads.iter().find(move |(_, t)| matches!(t, Target::Link(_, l) if matches!(**l, Target::Code(.., by) if by.is_some() || !line) || matches!(**l, Target::Page(..))))
        };
        let file = code(true).or_else(|| code(false));
        // Command output and statistics are displayed from the beginning, not from the first reference in them.
        if matches!(s.place, Place::Detail(..) | Place::Stats) {
            s.sel = heads
                .iter()
                .find(|(i, _)| (s.scroll..s.scroll + h).contains(i))
                .map(|x| x.1.clone());
            return;
        }
        s.sel = s.sel.take().or_else(|| {
            let first = heads.iter().find(|(_, t)| **t != Target::Undo);
            file.or(first).map(|x| x.1.clone())
        });
        self.show_selected();
    }

    fn settle_hint(&mut self) {
        let hint = self.available_action(false).1;
        if hint != self.hint {
            // The note was displayed when Enter was pressed and no longer applies.
            if self.note.as_ref() == Some(&self.hint) {
                self.note = None;
            }
            self.hint = hint;
            self.hint_moved = if self.by_key { 0 } else { now() };
        }
    }

    fn paint(&mut self) {
        self.use_thread_folder();
        self.follow_moved_citation();
        self.settle_selection();
        // Treat the initial selection like one made by the user.
        if let (None, Some(q)) = (
            &self.selected_result,
            self.line()
                .strip_prefix("/search ")
                .filter(|q| !q.trim().is_empty()),
        ) {
            self.selected_result = self.found(q).into_iter().next().map(|x| x.1);
        }
        self.settle_hint();
        self.goose.next = None;
        let closed = self.closed();
        if let Some(m) = self.menus.last_mut() {
            if closed.is_some() {
                m.confirmation = None;
            }
            m.blocked_reason = closed;
        }
        if self.term.w < 16 || self.term.h < 6 {
            return self.term.draw(
                &[vec![(S::Plain, "The window is too small.".into())]],
                (1, 0),
            );
        }
        self.m.now = now();
        match self.place().clone() {
            Place::Talk(w) => self.paint_talk(&w),
            Place::Start => self.paint_start(),
            _ => self.paint_page(),
        }
        self.scroll_status.clear();
        // Only entries that have been displayed can be selected.
        let (w, h) = (self.term.w, self.menu_room());
        if let Some(m) = self.menus.last_mut() {
            m.confirmation_shown.1 = m.confirmation_fits(w, h);
            m.seen = m.marked().map(|i| (i.id.clone(), i.level));
        }
    }

    fn paint_page(&mut self) {
        let Some(page) = self.page() else { return };
        let h = self.height_of(&page);
        // The fixed rows at the top cover content that is out of sight, but aren't part of it.
        let pin = self.fixed_rows(h).min(page.len());
        let Some(s) = self.stack.last_mut() else {
            return;
        };
        s.scroll = s.scroll.min(page.len().saturating_sub(h));
        // Count threads in the list, and rows on other pages.
        let list = s.place == Place::Desk;
        let n = |rows: &[view::Line]| match list {
            true => rows
                .iter()
                .filter(|l| !l.tail && matches!(l.to, Some(Target::Talk(_))))
                .count(),
            false => rows.len(),
        };
        let more = [
            (n(&page[pin..(s.scroll + pin).min(page.len())]), "above"),
            (n(&page[(s.scroll + h).min(page.len())..]), "below"),
        ];
        let more: Vec<String> = more
            .iter()
            .filter(|m| m.0 > 0)
            .map(|(n, side)| format!("{n} {side}"))
            .collect();
        self.scroll_status = more.join(" · ");
        let (bottom, cur) = self.bottom();
        let Some(s) = self.stack.last_mut() else {
            return;
        };
        let to = s.scroll + h;
        let (scroll, sel, words) = (s.scroll, s.sel.clone(), s.search_text.clone());
        if let Place::Question(w) = &s.place {
            if let Some(q) = self.m.get(w).and_then(|a| a.ask.as_ref()) {
                // Count only rows without a gap, because skipped ones have not been read.
                let seen = self
                    .question_rows_shown
                    .entry(format!("{q:?}"))
                    .or_default();
                if scroll <= *seen {
                    *seen = to.max(*seen);
                }
            }
        }
        let mut rows: Vec<Row> = Vec::new();
        let pin = if scroll > 0 { self.fixed_rows(h) } else { 0 };
        let shown: Vec<&view::Line> = page[..pin]
            .iter()
            .chain(page.iter().skip(scroll + pin).take(h - pin))
            .collect();
        let hits = words.as_ref().map(|w| find_matches(&shown, w));
        for (n, l) in shown.into_iter().enumerate() {
            let mut row = l.row.clone();
            for (i, t) in &l.links {
                if Some(t) == sel.as_ref() {
                    row[*i].0 = S::Here;
                }
            }
            if let Some(hits) = &hits {
                row = highlight_matches(row, &hits[n]);
            }
            if l.to.is_some() && l.to == sel && !l.tail {
                row = selected(row, matches!(sel, Some(Target::Line(_))));
            }
            rows.push(row);
        }
        rows.resize(h, Row::new());
        // Place the cursor where the focus is: on the selected entry or on the input line.
        let here = rows
            .iter()
            .position(|r| r.iter().any(|x| x.0 == S::Here))
            .unwrap_or(h.saturating_sub(1));
        let on_page = !self.typing() && self.page_search.is_none() && self.menus.is_empty();
        let at = if on_page {
            (here, 0)
        } else {
            (rows.len() + cur.0, cur.1)
        };
        rows.extend(bottom);
        self.term.draw(&rows, at);
    }

    /// Frank and Wayne, if they are present or due to arrive. `wait`: the required time without input.
    fn update_dogs(&mut self, wait: Ms, yarn: u8) -> Option<Vec<Row>> {
        let (w, h, t) = (self.term.w, self.term.h, now());
        if !self.goose.here || w < dogs::ROOM || h < 20 {
            return None;
        }
        let quiet = !goose::is_awake(t, self.goose.key, wait);
        match &mut self.goose.dogs {
            None if quiet => self.goose.dogs = Some((t, None)),
            None => {
                self.goose.next = Some(
                    self.goose
                        .next
                        .unwrap_or(Ms::MAX)
                        .min(self.goose.key + wait),
                );
                return None;
            }
            // If the user leaves again, they lie down where they are.
            Some((_, awake)) if quiet => *awake = None,
            Some(_) => {}
        }
        let (since, awake) = self.goose.dogs?;
        let look = dogs::scene(t - since, awake.map(|a| t - a), w, yarn, since / 1000);
        let again = awake.is_some().then_some(self.goose.key + wait);
        self.goose.next = [look.next.map(|n| t + n), again]
            .into_iter()
            .flatten()
            .min();
        Some(look.rows)
    }

    fn paint_start(&mut self) {
        let (w, h) = (self.term.w, self.term.h);
        let room = self.goose.here && w >= 60 && h >= 14;
        let yarn = view::last_conversation(&self.m).map_or(0, |a| a.color);
        let company = self.update_dogs(goose::COMPANY, yarn);
        let room = room && company.is_none();
        let mut live = view::start_page(
            &self.m,
            self.world.start_problem().map(|l| l.why).as_deref(),
            self.world.role().as_deref(),
            self.world.changes(),
            self.world.blind(),
            if room { w - goose::WIDE - 3 } else { w },
        );
        if let Some(mut dogs) = company {
            dogs.push(Row::new());
            dogs.append(&mut live);
            live = dogs;
        }
        if room {
            let look = goose::greeting(
                now(),
                self.goose.opened,
                self.goose.key,
                self.goose.honk,
                !self.m.asks().is_empty(),
                yarn,
            );
            self.goose.next = [look.next, self.goose.next].into_iter().flatten().min();
            live = next_to_goose(look.rows, live);
        }
        live.push(Row::new());
        let (bottom, cur) = self.bottom();
        live.extend(bottom.iter().cloned());
        let over = live.len().saturating_sub(self.term.h.saturating_sub(1));
        live.drain(..over);
        let at = (live.len().saturating_sub(bottom.len()) + cur.0, cur.1);
        self.track_question_scroll(0, live.len());
        self.term.print(&[], &live, at);
    }

    fn paint_talk(&mut self, who: &str) {
        let w = self.term.w;
        let mut lines: Vec<Row> = Vec::new();
        let mut asks = None;
        let Some(a) = self.m.get(who) else {
            // The thread was deleted elsewhere. The printed output and the user's draft are kept.
            self.settle_hint();
            let (mut bottom, cur) = self.bottom();
            bottom.insert(0, Row::new());
            return self.term.print(&[], &bottom, (cur.0 + 1, cur.1));
        };
        let done = |e: &Entry| !matches!(e, Entry::Tool { end: None, .. });
        let mut from = self.printed.get(who).copied().unwrap_or(0);
        let opened = self.last_thread.as_deref() != Some(who);
        if opened {
            if self.last_thread.is_some() {
                lines.push(Row::new());
            }
            lines.extend(view::head(
                &self.m,
                a,
                a.route.split(" · ").next().unwrap_or(""),
                w,
            ));
            let turns = a.turns();
            from = turns.last().copied().unwrap_or(0);
            // Print as many earlier entries as fit in the window.
            let room = self.term.h.saturating_sub(14);
            for &t in turns.iter().rev().skip(1) {
                if view::rows_between(a, t, a.entries.len(), w).len() > room {
                    break;
                }
                from = t;
            }
            // An open question takes precedence over later output.
            if a.ask.is_some() {
                from = from.min(
                    a.entries
                        .iter()
                        .rposition(|(_, e)| matches!(e, Entry::Ask(_)))
                        .unwrap_or(from),
                );
            }
            if from > 0 {
                lines.push(Row::new());
                let n = turns.iter().filter(|t| **t < from).count();
                lines.push(vec![(
                    S::Dim,
                    if n > 0 {
                        format!("  {} earlier · Ctrl-T", view::plural(n, "turn"))
                    } else {
                        "  some earlier steps · /show".into()
                    },
                )]);
            }
            self.last_thread = Some(who.to_string());
            self.streamed = 0;
            self.unfinished.clear();
        }
        // Warn about outdated references when a conversation is reopened. In a thread without a recorded
        // directory, they can't be checked.
        let gone = if opened && a.folder.is_some() && !a.busy() {
            view::missing_references(a, from)
        } else {
            Vec::new()
        };
        while from < a.entries.len() && done(&a.entries[from].1) {
            // Consecutive file reads are combined into one line when the last one is known.
            let n = view::span(a, from);
            if matches!(&a.entries[from].1, Entry::Tool { verb, end: Some((_, how)), .. } if verb == "read" && how.is_ok())
                && from + n == a.entries.len()
                && a.busy()
                && a.partial.is_none()
            {
                break;
            }
            let rows = view::entry_rows(a, from, w);
            let is_prose = matches!(a.entries[from].1, Entry::Prose(_));
            if (self.streamed > 0 || !self.unfinished.is_empty()) && !is_prose {
                lines.append(&mut self.unfinished);
                lines.push(vec![(
                    S::Bad,
                    "  … the response was interrupted here. This text is not stored in the thread."
                        .into(),
                )]);
            }
            if matches!(&a.entries[from].1, Entry::Ask(q) if a.ask.as_ref().is_some_and(|o| o.id == q.id))
            {
                asks = full_question(a).map(|q| (q, lines.len()));
            }
            let skip = match &a.entries[from].1 {
                Entry::Prose(t) => rows_of_prefix(t, self.streamed, w).min(rows.len()),
                _ => 0,
            };
            lines.extend(rows.into_iter().skip(skip));
            self.streamed = 0;
            self.unfinished.clear();
            from += n;
        }
        if !gone.is_empty() {
            let t = match &gone[..] {
                [one] => {
                    format!("This source has changed since it was cited: {one}. See /sources.")
                }
                all => {
                    let more = if all.len() > 3 {
                        format!(" and {} more", all.len() - 3)
                    } else {
                        String::new()
                    };
                    let first = all[..all.len().min(3)].join(", ");
                    format!("These sources have changed since they were cited: {first}{more}. See /sources.")
                }
            };
            lines.push(Row::new());
            lines.extend(view::marked("!", S::Need, &t, w));
        }
        self.printed.insert(who.to_string(), from);
        let mut live: Vec<Row> = Vec::new();
        if from < a.entries.len() && done(&a.entries[from].1) {
            live.extend(view::entry_rows(a, from, w));
        }
        if let Some(t) = &a.partial {
            // Complete lines are moved to the scrollback. The incomplete one remains here.
            let whole = crate::text::settled(t);
            if whole.len() > self.streamed {
                lines.extend(view::written(whole, w).into_iter().skip(rows_of_prefix(
                    t,
                    self.streamed,
                    w,
                )));
                self.streamed = whole.len();
            }
            let rest: Vec<Row> = view::written(t, w)
                .into_iter()
                .skip(rows_of_prefix(t, self.streamed, w))
                .collect();
            self.unfinished = rest.clone();
            let most = (self.term.h / 2).max(2);
            let skip = rest.len().saturating_sub(most);
            live.extend(rest.into_iter().skip(skip));
        }
        let t = now();
        let look = match a.state {
            _ if !self.goose.here || w < 40 => None,
            // If there are no automatic updates, Gossamer doesn't react to anything.
            State::Working if a.looked.is_none() => Some(goose::at_work(
                t,
                a.last,
                a.pulse,
                a.partial.is_some(),
                self.goose.honk,
                a.color,
            )),
            _ if t < self.goose.honk => {
                Some(goose::at_work(t, t, 0, false, self.goose.honk, a.color))
            }
            _ if t < self.goose.flourish => Some(goose::flourish(t, self.goose.flourish, a.color)),
            _ => None,
        };
        live.push(Row::new());
        self.goose.next = look.as_ref().and_then(|l| l.next);
        // The user may be reading, so the dogs wait longer here. They never appear while a thread is working
        // or has a question.
        let (idle, yarn, who) = (
            !a.busy() && a.ask.is_none() && look.is_none(),
            a.color,
            a.who.clone(),
        );
        if idle {
            if let Some(dogs) = self.update_dogs(600_000, yarn) {
                live.extend(dogs);
            }
        }
        let Some(a) = self.m.get(&who) else { return };
        live.extend(view::now_rows(
            &self.m,
            a,
            w,
            self.term.h / 3,
            look.map(|l| l.rows),
        ));
        if self.separator_shows_context() && (a.busy() || !a.pending.is_empty()) {
            live.push(Row::new());
        }
        // Count the rows as displayed at this width.
        let after = lines.split_off(asks.as_ref().map_or(0, |a| a.1));
        let within = |rows: Vec<Row>| {
            rows.into_iter()
                .flat_map(|r| crate::text::within(r, w))
                .collect::<Vec<Row>>()
        };
        let (mut lines, after) = (within(lines), within(after));
        if let Some((q, _)) = asks {
            self.visible_question = Some((q, 0));
        }
        let printed = after.len();
        lines.extend(after);
        let above = live.len();
        self.track_question_scroll(printed, above);
        self.settle_hint();
        let (mut bottom, mut cur) = self.bottom();
        self.track_question_scroll(0, above + bottom.len());
        if self.hint != self.available_action(false).1 {
            // These rows push the question off the screen, so update the hint.
            self.settle_hint();
            (bottom, cur) = self.bottom();
        }
        live.extend(bottom.iter().cloned());
        let over = live.len().saturating_sub(self.term.h.saturating_sub(1));
        live.drain(..over);
        let at = (live.len().saturating_sub(bottom.len()) + cur.0, cur.1);
        self.term.print(&lines, &live, at);
    }
}

/// The number of characters, which doesn't depend on wrapping.
fn count_characters(l: &view::Line) -> usize {
    l.row
        .iter()
        .flat_map(|x| x.1.chars())
        .filter(|c| !c.is_whitespace())
        .count()
}

/// The number of rows that the first part of an answer occupies at this width.
fn rows_of_prefix(text: &str, part: usize, w: usize) -> usize {
    text.get(..part)
        .filter(|t| !t.is_empty())
        .map_or(0, |t| view::written(t, w).len())
}

/// The model name being typed after `/with`, and the text before it.
fn with_argument(line: &str) -> Option<(&str, &str)> {
    let names = line
        .strip_prefix("/with ")
        .filter(|n| !n.contains(char::is_whitespace))?;
    let part = names.rsplit(',').next().unwrap_or("");
    Some((&line[..line.len() - part.len()], part))
}

/// The part of the line that filters a list.
fn list_filter(line: &str) -> &str {
    with_argument(line).map_or_else(|| line.split_once(' ').map_or("", |l| l.1), |n| n.1)
}

fn new_provider_notice(provider: &str) -> String {
    format!("{provider} hasn't received this thread before and will be sent all of it.")
}

fn full_question(a: &Agent) -> Option<String> {
    a.ask.as_ref().map(|q| format!("{} {q:?}", a.who))
}

/// Place Gossamer on the left and text on the right.
fn next_to_goose(mut goose: Vec<Row>, words: Vec<Row>) -> Vec<Row> {
    goose
        .iter_mut()
        .for_each(|row| row.truncate(goose::WIDE + 1));
    view::columns(goose, words, goose::WIDE + 3)
}

/// The ranges in each row that match the search text, including matches that continue in the next row.
fn find_matches(rows: &[&view::Line], words: &str) -> Vec<Vec<std::ops::Range<usize>>> {
    let small = |l: &&view::Line| {
        let text: String = l.row.iter().map(|x| x.1.as_str()).collect();
        // The length of some letters changes with their case, and the positions would then be wrong.
        Some(text.to_lowercase())
            .filter(|s| s.len() == text.len())
            .unwrap_or_default()
    };
    let texts: Vec<String> = rows.iter().map(small).collect();
    let mut hits: Vec<Vec<_>> = texts
        .iter()
        .map(|t| {
            t.match_indices(words)
                .map(|(i, _)| i..i + words.len())
                .collect()
        })
        .collect();
    for (n, pair) in texts.windows(2).enumerate() {
        let (above, below) = (pair[0].trim_end(), pair[1].trim_start());
        for (i, _) in words.match_indices(' ') {
            let (start, rest) = (&words[..i], &words[i + 1..]);
            if !start.is_empty()
                && !rest.is_empty()
                && above.ends_with(start)
                && below.starts_with(rest)
            {
                let at = pair[1].len() - below.len();
                hits[n].push(above.len() - start.len()..above.len());
                hits[n + 1].push(at..at + rest.len());
            }
        }
    }
    hits
}

/// Highlight the search text in bold and underlined.
fn highlight_matches(row: Row, hits: &[std::ops::Range<usize>]) -> Row {
    let (mut out, mut at) = (Row::new(), 0);
    for (s, t) in row {
        for c in t.chars() {
            let s = if hits.iter().any(|h| h.contains(&at)) {
                S::Found
            } else {
                s
            };
            at += c.len_utf8();
            match out.last_mut() {
                Some((ls, lt)) if *ls == s => lt.push(c),
                _ => out.push((s, c.into())),
            }
        }
    }
    out
}

/// Highlight the selected row with a pointer in the first column and by reversing its name. Using both means
/// that it is recognizable without color or attributes.
fn selected(mut row: Row, source: bool) -> Row {
    if source {
        // In source code, only the line number is reversed, to keep the text readable.
        row[0] = (S::Bold, "›".into());
        row[1].0 = S::Here;
        return row;
    }
    let mut out: Row = vec![(S::Bold, "›".into())];
    let mut named = false;
    for (i, (s, t)) in row.into_iter().enumerate() {
        let t = if i == 0 {
            t.strip_prefix(' ').unwrap_or(&t).to_string()
        } else {
            t
        };
        let word = t.trim();
        let name = !named
            && width(word) > 1
            && matches!(s, S::Bold | S::Plain | S::Yarn(_) | S::YarnBold(_));
        if name {
            named = true;
            let at = t.find(word).unwrap_or(0);
            out.push((s, t[..at].to_string()));
            out.push((S::Here, word.to_string()));
            out.push((s, t[at + word.len()..].to_string()));
        } else {
            out.push((s, t));
        }
    }
    out
}

fn copy(text: &str) -> String {
    use std::io::Write;
    let far = std::env::var_os("SSH_CONNECTION").is_some();
    if !far {
        for tool in ["pbcopy", "wl-copy"] {
            let child = std::process::Command::new(tool)
                .stdin(std::process::Stdio::piped())
                .stderr(std::process::Stdio::null())
                .spawn();
            if let Ok(mut c) = child {
                let ok = c
                    .stdin
                    .take()
                    .is_some_and(|mut i| i.write_all(text.as_bytes()).is_ok());
                if ok && c.wait().is_ok_and(|s| s.success()) {
                    return "Copied.".into();
                }
            }
        }
    }
    // Not all terminals support this, and there is no way to detect it.
    const B: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for c in text.as_bytes().chunks(3) {
        let n = (c[0] as u32) << 16
            | (*c.get(1).unwrap_or(&0) as u32) << 8
            | *c.get(2).unwrap_or(&0) as u32;
        for i in 0..4 {
            out.push(if i <= c.len() {
                B[(n >> (18 - 6 * i)) as usize & 63] as char
            } else {
                '='
            });
        }
    }
    print!("\x1b]52;c;{out}\x07");
    "Sent to your terminal's clipboard. Not all terminals support this.".into()
}
