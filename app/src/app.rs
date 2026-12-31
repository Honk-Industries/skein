//! The interface: input focus, navigation, and what Enter will do. It contains no logic about the
//! work itself.

use crate::cited::CitationStatus;
use crate::code;
use crate::dogs;
use crate::edit;
use crate::event::ForkPoint;
use crate::event::{
    now, Act, Choice, Costs, Diff, Event, Files, McpPage, Ms, Remedy, RoleFile, RolePage,
    RolePreview, SavedView, SessionState, Setting, Stats, World,
};
use crate::goose;
use crate::menu::{Menu, MenuKind};
use crate::model::{accepts_text_answer, Agent, Entry, Model, NotFound, State};
use crate::name::slug;
use crate::picture;
use crate::skein::UNPINNED;
use crate::term::{Key, Term, Wake};
use crate::text::{clean, clusters, cut, display_width, row_width, spread, wrap_row, Row, S};
use crate::view::{self, Page, Target};
use crate::{Verb, VERBS};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::time::{Duration, Instant};

mod choose;
mod help;
mod read;
#[cfg(test)]
mod tests;

/// Separates the description of an action from the names of attached images.
const IMAGES_SEPARATOR: &str = " · with ";

#[derive(Clone, Debug, PartialEq)]
pub enum Destination {
    Desk,
    /// The start page, with a greeting and an empty input line. `resume` is true when Enter on an
    /// empty line continues the previous thread of this directory instead of starting a new one.
    Start {
        resume: bool,
    },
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
    /// External local stdio MCP servers, discovered tools, schemas, and approval actions.
    Mcp(Vec<String>),
    /// Optional CLI tools, user-registered custom executable tools, and discovered MCP tools.
    Tools(Vec<String>),
}

impl Destination {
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

    fn who_mut(&mut self) -> Option<&mut String> {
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
        if let Some(who) = self.who_mut() {
            if let Some(rest) = who
                .strip_prefix(old)
                .filter(|r| r.is_empty() || r.starts_with('/'))
            {
                *who = format!("{new}{rest}");
            }
        }
    }
}

struct Frame {
    destination: Destination,
    sel: Option<Target>,
    scroll: usize,
    /// The opposite end of the marked range in a file.
    mark: Option<usize>,
    /// The reference that opened this file: its lines, and the entry that contains it.
    cited: Option<(usize, usize, usize)>,
    /// The line selected when the file was opened from a reference, and the opposite end of the
    /// marked range.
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
    fn insert(&mut self, text: &str) {
        self.text.insert_str(self.at, text);
        self.at += text.len();
    }

    fn set(&mut self, text: &str) {
        self.text = text.to_string();
        self.at = text.len();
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

    /// The start of the word before the cursor, and the end of the word after it. A path consists
    /// of several words.
    fn word_left(&self) -> usize {
        let trimmed =
            self.text[..self.at].trim_end_matches(|character: char| !character.is_alphanumeric());
        trimmed.trim_end_matches(char::is_alphanumeric).len()
    }

    fn word_right(&self) -> usize {
        let trimmed =
            self.text[self.at..].trim_start_matches(|character: char| !character.is_alphanumeric());
        self.text.len() - trimmed.trim_start_matches(char::is_alphanumeric).len()
    }

    /// The position after the previous space, for Ctrl-W.
    fn word_back(&self) -> usize {
        let trimmed = self.text[..self.at].trim_end();
        trimmed.rfind(char::is_whitespace).map_or(0, |index| {
            index + trimmed[index..].chars().next().map_or(1, char::len_utf8)
        })
    }

    /// The rows of the input line and the cursor position. If the text is too long, the part around
    /// the cursor is shown.
    fn rows(
        &self,
        width: usize,
        most: usize,
        prompt: S,
        invite: &str,
    ) -> (Vec<Row>, (usize, usize)) {
        if self.text.is_empty() {
            return (
                vec![vec![
                    (prompt, "% ".into()),
                    (S::Dim, cut(invite, width.saturating_sub(3))),
                ]],
                (0, 2),
            );
        }
        let room = width.saturating_sub(3).max(4);
        let (mut rows, mut line, mut col, mut cur) = (Vec::new(), String::new(), 0, (0, 0));
        let mut index = 0;
        for (grapheme, width) in clusters(&self.text) {
            if grapheme != "\n" && col + width > room {
                rows.push(std::mem::take(&mut line));
                col = 0;
            }
            if index == self.at {
                cur = (rows.len(), col);
            }
            if grapheme == "\n" {
                rows.push(std::mem::take(&mut line));
                col = 0;
            } else {
                line += &clean(grapheme);
                col += width;
            }
            index += grapheme.len();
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
            .map(|(index, text)| {
                vec![
                    (prompt, if index == 0 { "% ".into() } else { "  ".into() }),
                    (S::Plain, text),
                ]
            })
            .collect();
        (rows, (cur.0 - from, cur.1 + 2))
    }
}

/// Pending changes, inline editing and confirmation for the displayed role.
#[derive(Clone, Debug, Default)]
pub(super) struct RoleEditorState {
    /// The role page to which these edits belong: thread and role name.
    pub target: Option<(Option<String>, String)>,
    /// The journal record count shown for a thread page.
    pub thread_after: Option<u64>,
    /// Setting key to the value passed to `skein role -s`. An empty value resets the setting.
    pub pending: BTreeMap<String, String>,
    pub editing: Option<RoleInlineEdit>,
    pub confirm: Option<RoleSaveConfirm>,
    /// Whether the user was warned once that leaving discards pending edits.
    pub discard_warned: bool,
}

#[derive(Clone, Debug)]
pub(super) struct RoleInlineEdit {
    pub key: String,
    /// The highlighted choice, or the reset row after the choices.
    pub cursor: usize,
    /// A custom number typed for a numeric setting.
    pub typed: String,
    /// A cascade warning or an inline error.
    pub note: Option<String>,
}

#[derive(Clone, Debug)]
pub(super) struct McpApproveConfirm {
    pub server: String,
    pub command: String,
    pub args: Vec<String>,
    pub env_allow: Vec<String>,
    pub timeout_seconds: u64,
    pub max_output_bytes: u64,
    pub shown_at: Instant,
    pub fits: bool,
}

#[derive(Clone, Debug)]
pub(super) struct RoleSwitchConfirm {
    pub who: String,
    pub from_role: String,
    pub to_role: String,
    pub to_about: String,
    pub permission_delta: String,
    pub route_notice: Option<String>,
    pub escalates: bool,
    pub thread_entries: usize,
    pub thread_records: Option<u64>,
    pub increases: Vec<String>,
    pub to_role_snapshot: Vec<Setting>,
    pub shown_at: Instant,
    pub fits: bool,
    /// When set, Enter changes files in place to this value instead of applying a role.
    pub files_change: Option<String>,
}

#[derive(Clone, Debug)]
pub(super) struct RoleSaveConfirm {
    pub preview: RolePreview,
    pub changes: Vec<String>,
    pub shown_at: Instant,
    pub fits: bool,
    /// The role state displayed when Save was pressed, for concurrent-edit detection.
    pub snapshot: Vec<Setting>,
    pub followers: Vec<String>,
    pub is_user_role: bool,
    pub project: bool,
    /// The thread whose recorded settings are being changed, if any.
    pub thread: Option<String>,
    pub thread_after: Option<u64>,
    /// Provider and metered spending disclosures shown with the confirmation.
    pub extras: Vec<String>,
}

/// The action of Enter. The hint below the input line is derived from the same value, so that they
/// always agree.
#[derive(Clone, Debug, PartialEq)]
enum EnterAction {
    Nothing,
    /// The named thread is not in the list.
    NoThread,
    Act(Act),
    Navigate(Target),
    Show(Destination),
    /// Show the last change of a thread, with undoing it selected.
    PreviewUndo(String),
    Unsend,
    Copy(String),
    Leave,
    /// Display the question of the named thread again and keep the typed text.
    Look(String),
    Menu(MenuKind),
    Honk,
    Dogs,
    Pets,
    /// Send the current thread to the background while keeping work running.
    Background,
    /// Restore the last backgrounded thread, or a named thread, at its saved view.
    Restore(Option<String>),
}

impl EnterAction {
    /// Whether the hint must have been displayed unchanged before Enter is accepted.
    fn requires_visible_hint(&self) -> bool {
        matches!(
            self,
            EnterAction::Navigate(Target::Undo)
                | EnterAction::Act(
                    Act::Answer { pick: Some(_), .. }
                        | Act::Stop { .. }
                        | Act::Undo { .. }
                        | Act::Shorten { .. }
                        | Act::PutAway { .. }
                        | Act::Unarchive { .. }
                        | Act::Remove { .. }
                        | Act::Fork { .. }
                        | Act::Route { .. }
                        | Act::Role { .. }
                        | Act::Effort { .. }
                        | Act::Delegate { .. }
                )
        )
    }
}

pub struct App {
    world: Box<dyn World>,
    events: Vec<Event>,
    m: Model,
    term: Term,
    stack: Vec<Frame>,
    /// The pages left with "back", the most recent one last. Opening any other page clears them.
    forward: Vec<Frame>,
    /// The directories whose threads are all listed.
    unfolded: Vec<String>,
    /// Whether archived threads are currently expanded on the thread list.
    show_archived: bool,
    /// Whether the thread list is filtered to threads from the current directory only.
    desk_here_only: bool,
    /// Threads sent to the background via Ctrl-X or `/bg` (most recent last).
    backgrounded: Vec<String>,
    /// Saved reading position, selection, and sub-page per destination across switches
    /// and restarts.
    saved_views: HashMap<String, SavedView>,
    /// True once the user has explicitly modified session state (backgrounding, restoring, or
    /// unfolding). Read-only viewing never writes `session.json` so viewing remains
    /// side-effect free.
    session_dirty: bool,
    drafts: HashMap<String, Editor>,
    /// The saved draft of each thread, and whether it is currently covered by a command.
    saved_drafts: HashMap<String, (String, bool)>,
    /// The last output of `/cost`.
    costs: Costs,
    /// The last output of `/stats`.
    stats: Stats,
    /// The role being displayed, with its permissions and prompt.
    role: RolePage,
    /// Pending edits and inline editing of the displayed role.
    role_editor: RoleEditorState,
    /// Last formatted output of `/mcp` or `/tools`.
    info_page: (String, String),
    /// Local stdio MCP servers and tools shown on the interactive `/mcp` page.
    mcp: McpPage,
    /// Pending approval confirmation for a local stdio MCP server.
    mcp_confirm: Option<McpApproveConfirm>,
    /// Pending confirmation for a Shift-Tab role fork inside an existing conversation.
    role_switch_confirm: Option<RoleSwitchConfirm>,
    /// Files choice made during work, for the next turn, by thread.
    pending_files: std::collections::BTreeMap<String, String>,
    /// The open menus, with the topmost one last.
    menus: Vec<Menu>,
    /// The messages listed in the open fork menu.
    fork_points: Vec<ForkPoint>,
    /// Models that the role does not allow yet, and the role that has to allow them.
    disallowed_models: Vec<Choice>,
    granting_role: String,
    /// The OpenRouter model list, once it has been requested.
    catalogue: Vec<(String, String)>,
    page_search: Option<read::PageSearch>,
    /// The conversation from which the user came to the list.
    previous_destination: Option<Destination>,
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
    /// The last text that was cut, and the state of the line afterwards. Consecutive cuts
    /// are combined.
    cut: (String, Editor),
    /// The number of entries of each conversation already printed to scrollback.
    printed: HashMap<String, usize>,
    /// Byte length of the streamed response prefix already printed to scrollback.
    streamed: usize,
    /// The number in the line for the reasoning of that response, if it has been printed as well.
    reasoned: Option<usize>,
    unfinished: Vec<Row>,
    last_thread: Option<String>,
    asks: HashSet<String>,
    /// How much of each question has been displayed, by its full text. A question must have been
    /// displayed completely before it can be answered.
    question_rows_shown: HashMap<String, usize>,
    note: Option<String>,
    inserted_by_ctrl_c: bool,
    /// The entry that the user selected in the list below the input line. Until then, `at`
    /// determines the selection.
    selected_index: Option<usize>,
    /// The selected search result, regardless of its current position in the list.
    selected_result: Option<Target>,
    /// The question that is completely visible on the screen, and the number of rows printed since
    /// its first one. `None` once any of its rows has scrolled off the screen.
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

/// The state of the pets, which are hidden unless the user asks for them. Gossamer does not cause unnecessary redraws: `next` is her only timer.
struct Goose {
    /// Whether the pets are shown.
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
        Ok(Self::with_term(world, start, term))
    }

    #[cfg(test)]
    pub(super) fn headless(
        world: Box<dyn World>,
        start: Option<String>,
        w: usize,
        h: usize,
    ) -> Self {
        let mut app = Self::with_term(world, start, Term::headless(w, h));
        app.goose.here = false;
        app.paint();
        app
    }

    fn with_term(world: Box<dyn World>, start: Option<String>, term: Term) -> Self {
        let events = world.events();
        let model = Model::build(&*world, &events, now());
        let asks = model
            .asks()
            .iter()
            .filter_map(|agent| agent.ask.as_ref().map(|question| question.id.clone()))
            .collect();
        let session = world.load_session();
        let mut app = Self {
            world,
            events,
            m: model,
            term,
            stack: Vec::new(),
            forward: Vec::new(),
            unfolded: session.unfolded,
            show_archived: false,
            desk_here_only: false,
            backgrounded: session.backgrounded,
            saved_views: session.views,
            session_dirty: false,
            drafts: HashMap::new(),
            saved_drafts: HashMap::new(),
            costs: Costs::default(),
            stats: Stats::default(),
            role: Default::default(),
            role_editor: Default::default(),
            info_page: Default::default(),
            mcp: Default::default(),
            mcp_confirm: None,
            role_switch_confirm: None,
            pending_files: std::collections::BTreeMap::new(),
            menus: Vec::new(),
            disallowed_models: Vec::new(),
            granting_role: String::new(),
            catalogue: Vec::new(),
            fork_points: Vec::new(),
            page_search: None,
            previous_destination: None,
            quit_requested_at: 0,
            diff: Default::default(),
            next_web_page: Default::default(),
            source_pages: Default::default(),
            source_pages_for: Default::default(),
            history: Vec::new(),
            cut: Default::default(),
            printed: HashMap::new(),
            streamed: 0,
            reasoned: None,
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
                here: !goose::is_disabled() && goose::is_invited(),
                opened: now(),
                key: now(),
                honk: 0,
                flourish: 0,
                next: None,
                dogs: None,
                busy: None,
            },
        };
        app.go(Destination::Desk);
        app.go(match start {
            Some(who) => Destination::Talk(who),
            None => Destination::Start { resume: true },
        });
        app
    }

    /// Show the pets until the application ends, without changing the stored preference.
    pub fn with_pets(mut self) -> Self {
        self.goose.here = !goose::is_disabled();
        self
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
                .filter(|&time| time < Ms::MAX / 4)
                .min();
            // Combine updates that occur in quick succession. A conversation is updated more often
            // than an overview.
            let gap = if matches!(self.destination(), Destination::Talk(_)) {
                50
            } else {
                250
            };
            let frame = self
                .goose
                .next
                .map(|time| time.saturating_sub(now()).max(30));
            let ms = [next.map(|time| time.saturating_sub(now()).max(gap)), frame]
                .into_iter()
                .flatten()
                .min();
            match self.term.wait(ms) {
                Wake::Key(key) => {
                    self.by_key = true;
                    self.goose.key = now();
                    if let Some((_, awake)) = &mut self.goose.dogs {
                        awake.get_or_insert(now());
                    }
                    let naming = self.line().starts_with("/w");
                    let leaves = self.key(key)?;
                    self.keep_drafts();
                    if leaves {
                        break;
                    }
                    if self.line().starts_with("/search ") {
                        self.world.need_all();
                    }
                    if !naming && self.line().starts_with("/w") {
                        let who = self
                            .model_of()
                            .map_or(String::new(), |agent| agent.who.clone());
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
                    if let Destination::Refs(w) = self.destination().clone() {
                        let next = self.m.get(&w).map_or(0, |agent| agent.entries.len());
                        if self.source_pages_for != (w.clone(), next) {
                            let _ = self.load_cited_pages(&w);
                        }
                    }
                }
                Wake::Time => {}
                Wake::End => break,
            }
            if next.is_some_and(|next| next <= now()) {
                // A change caused by a key press is not an external change.
                if self.by_key {
                    self.settle_hint();
                }
                self.by_key = false;
                self.refresh();
            }
        }
        if self.session_dirty {
            self.remember_current_view();
            self.persist_session();
        }
        self.refresh();
        let mut out = view::goodbye(&self.m);
        if self.goose.here && self.term.h >= 16 && self.term.w >= 50 {
            let yarn = view::last_conversation(&self.m).map_or(0, |agent| agent.color);
            let goose = goose::farewell(self.m.asks().is_empty(), yarn);
            // Align the text with the bottom of the drawing.
            let mut words = vec![Row::new(); goose.len().saturating_sub(out.len())];
            words.append(&mut out);
            out = next_to_goose(goose, words);
        }
        let look = self.term.look;
        self.term.title("");
        self.term.close();
        for row in out {
            println!("{}", look.paint(&row));
        }
        Ok(())
    }

    fn refresh(&mut self) {
        let next = Model::build(&*self.world, &self.events, now());
        self.install_model(next);
    }

    /// Replace the model and update everything derived from it.
    fn install_model(&mut self, next: Model) {
        self.m = next;
        // A long-running task finished while the user was viewing it.
        let here = match self.stack.last().map(|frame| &frame.destination) {
            Some(Destination::Talk(who)) => self.m.get(who),
            _ => None,
        };
        let ended =
            here.filter(|agent| self.goose.busy.as_deref() == Some(&agent.who) && !agent.busy());
        if ended.is_some_and(
            |agent| matches!(agent.entries.last(), Some((_, Entry::End { ms, .. })) if *ms >= 60_000),
        ) {
            self.goose.flourish = now() + 1_440;
        }
        self.goose.busy = here
            .filter(|agent| agent.busy())
            .map(|agent| agent.who.clone());
        let mut new = false;
        for agent in self.m.asks() {
            if let Some(question) = &agent.ask {
                new |= self.asks.insert(question.id.clone());
            }
        }
        if new && self.bell {
            self.term.bell();
        }
        if self
            .menus
            .last()
            .is_some_and(|m| m.what == MenuKind::Background)
        {
            let selected_id = self
                .menus
                .last()
                .and_then(|m| m.marked())
                .map(|i| i.id.clone());
            let items = self.background_menu_items();
            if let Some(menu) = self.menus.last_mut() {
                menu.items = items;
                if let Some(id) = selected_id {
                    menu.go_to(&id);
                } else {
                    menu.at = menu.at.min(menu.fits().len().saturating_sub(1));
                }
            }
        }
        let count = self.m.asks().len();
        // The window title, for when a different tab is active.
        let title = if count > 0 {
            format!(
                "skein: {count} need{} you",
                if count == 1 { "s" } else { "" }
            )
        } else if let Some((name, how)) = self.world.ended().last() {
            format!("skein: {name} {how}")
        } else if let Some((name, how)) =
            here.and_then(|agent| Some((&agent.name, &self.world.fact(&agent.who)?.state)))
        {
            format!("skein: {name} {}", how)
        } else {
            "skein".into()
        };
        if title != self.title {
            self.term.title(&title);
            self.title = title;
        }
        let ready: Vec<(String, String)> = self
            .pending_files
            .iter()
            .filter(|(who, _)| {
                self.m
                    .get(who)
                    .is_some_and(|a| !a.busy() && a.ask.is_none())
            })
            .map(|(who, target)| (who.clone(), target.clone()))
            .collect();
        for (who, target) in ready {
            self.pending_files.remove(&who);
            let after = self.world.fact(&who).map(|f| f.records);
            let act = Act::SetThread {
                who: who.clone(),
                changes: vec![format!("files={target}")],
                after,
            };
            if self.act(act).is_some() {
                self.note = Some(format!("files: {target}"));
            }
        }
    }

    /// Perform an action. Returns `None` and displays a note if it failed. In that case, the typed
    /// text must be preserved.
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
                .retain(|frame| frame.destination.who().is_none_or(|current| current != who));
            let bg_before = self.backgrounded.len();
            let views_before = self.saved_views.len();
            self.backgrounded
                .retain(|name| name != who && !name.starts_with(&format!("{who}/")));
            self.saved_views
                .retain(|key, _| !navigation::view_key_matches(key, who));
            if self.backgrounded.len() != bg_before || self.saved_views.len() != views_before {
                self.session_dirty = true;
            }
            self.drafts.remove(who);
            self.saved_drafts.remove(who);
            self.pending_files
                .retain(|name, _| name != who && !name.starts_with(&format!("{who}/")));
            self.printed.remove(who);
            self.last_thread = self.last_thread.take().filter(|last| last != who);
            self.persist_session();
            if self.stack.is_empty() {
                self.go(Destination::Desk);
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
            Ok(did) => {
                if let Act::Tell { who, .. } = &did.act {
                    if let Some(target) = self.pending_files.get(who).cloned() {
                        let stays = if target == "edit" { "read" } else { "edit" };
                        self.note = Some(format!("queued; files stay {stays}"));
                    }
                }
                Some(did.act)
            }
            Err(error) => {
                self.note = Some(error);
                None
            }
        }
    }

    /// Update everything that is stored under the name of a thread.
    fn renamed(&mut self, old: &str, new: &str, printed: Option<usize>) {
        for frame in self.stack.iter_mut().chain(&mut self.forward) {
            frame.destination.rename(old, new);
            if frame.sel == Some(Target::Talk(old.to_string())) {
                frame.sel = Some(Target::Talk(new.to_string()));
            }
        }
        // The data of its subagents is stored under their own names and is loaded again when one
        // is opened.
        let theirs = format!("{old}/");
        self.drafts.retain(|who, _| !who.starts_with(&theirs));
        self.saved_drafts.retain(|who, _| !who.starts_with(&theirs));
        if let Some(d) = self.drafts.remove(old) {
            self.drafts.insert(new.to_string(), d);
        }
        if let Some(k) = self.saved_drafts.remove(old) {
            self.saved_drafts.insert(new.to_string(), k);
        }
        if let Some(target) = self.pending_files.remove(old) {
            self.pending_files.insert(new.to_string(), target);
        }
        self.pending_files
            .retain(|name, _| !name.starts_with(&theirs));
        self.printed.remove(old);
        if let Some(printed_count) = printed {
            self.printed.insert(new.to_string(), printed_count);
        }
        if self.last_thread.as_deref() == Some(old) {
            self.last_thread = Some(new.to_string());
        }
        let mut session_changed = false;
        let old_slash = format!("{old}/");
        for name in &mut self.backgrounded {
            if name == old {
                *name = new.to_string();
                session_changed = true;
            } else if let Some(rest) = name.strip_prefix(&old_slash) {
                *name = format!("{new}/{rest}");
                session_changed = true;
            }
        }
        let old_prefix = format!("{old}:");
        let renamed_views: Vec<(String, SavedView)> = self
            .saved_views
            .drain()
            .map(|(k, v)| {
                let updated = if k == old {
                    session_changed = true;
                    new.to_string()
                } else if let Some(rest) = k.strip_prefix(&old_prefix) {
                    session_changed = true;
                    format!("{new}:{rest}")
                } else if let Some(rest) = k.strip_prefix(&old_slash) {
                    session_changed = true;
                    format!("{new}/{rest}")
                } else {
                    k
                };
                (updated, v)
            })
            .collect();
        self.saved_views.extend(renamed_views);
        if session_changed {
            self.session_dirty = true;
        }
        self.persist_session();
    }

    /// Save drafts after every key press, so that nothing is lost however the program ends. A
    /// command is not a draft. The text that a command covers is restored afterwards.
    fn keep_drafts(&mut self) {
        for (who, editor) in &mut self.drafts {
            let (kept, covered) = self.saved_drafts.entry(who.clone()).or_default();
            // While the user navigates the input history, the draft is the text they had
            // started before.
            if editor.history_index > 0 && !editor.saved_text.is_empty() {
                if editor.saved_text != *kept {
                    match self.world.keep_draft(who, &editor.saved_text) {
                        Ok(()) => kept.clone_from(&editor.saved_text),
                        Err(why) => self.note = Some(why),
                    }
                }
                continue;
            }
            if picture::is_command(&editor.text) {
                *covered = true;
            } else if std::mem::take(covered) && editor.text.is_empty() {
                editor.set(kept);
            } else if editor.text != *kept {
                match self.world.keep_draft(who, &editor.text) {
                    Ok(()) => kept.clone_from(&editor.text),
                    Err(why) => self.note = Some(why),
                }
            }
        }
    }
}

mod action;
mod keys;
mod navigation;
mod render;
mod util;

use util::*;
