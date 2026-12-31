//! Headless native Rust tests for `App` state transitions, input editing, pagination,
//! consent guards (PERM-09, PERM-10), draft preservation (WORK-03), page-key isolation
//! (WORK-05), hostile output rendering (CMD-11), role/MCP editors, and responsive layouts.

use super::*;
use crate::event::{
    Ask, Cost, DelegationInfo, Diff, Ev, How, Kind, McpPage, McpServerView, McpToolView,
    PerformedAct, Readiness, RolePage, RolePreview, Sent, SetPreview, Setting, SettingChoice,
    SettingReset,
};
use std::cell::RefCell;
use std::rc::Rc;

struct SharedState {
    events: Vec<Event>,
    actions: Vec<PerformedAct>,
    acts_seen: Vec<Act>,
    routes: Vec<Choice>,
    disallowed_routes: Vec<Choice>,
    granting_role: String,
    roles: Vec<Choice>,
    role_page: RolePage,
    role_preview: RolePreview,
    set_preview: SetPreview,
    role_increases: Result<Vec<String>, String>,
    role_saves: Vec<(String, Vec<String>)>,
    allowed_grants: Vec<(String, String)>,
    fail_act: Option<String>,
    fail_draft: Option<String>,
    mcp: McpPage,
    mcp_actions: Vec<(String, String)>,
    drafts: HashMap<String, String>,
    folder: Option<String>,
    diff: Diff,
}

impl Default for SharedState {
    fn default() -> Self {
        Self {
            events: Vec::new(),
            actions: Vec::new(),
            acts_seen: Vec::new(),
            routes: Vec::new(),
            disallowed_routes: Vec::new(),
            granting_role: String::new(),
            roles: Vec::new(),
            role_page: RolePage::default(),
            role_preview: RolePreview::default(),
            set_preview: SetPreview::default(),
            role_increases: Ok(Vec::new()),
            role_saves: Vec::new(),
            allowed_grants: Vec::new(),
            fail_act: None,
            fail_draft: None,
            mcp: McpPage::default(),
            mcp_actions: Vec::new(),
            drafts: HashMap::new(),
            folder: None,
            diff: Diff::default(),
        }
    }
}

struct MockWorld {
    state: Rc<RefCell<SharedState>>,
}

impl MockWorld {
    fn boxed(state: Rc<RefCell<SharedState>>) -> Box<dyn World> {
        Box::new(Self { state })
    }
}

impl World for MockWorld {
    fn events(&self) -> Vec<Event> {
        self.state.borrow().events.clone()
    }

    fn act(&mut self, act: Act) -> Result<PerformedAct, String> {
        let mut s = self.state.borrow_mut();
        if let Some(err) = s.fail_act.clone() {
            return Err(err);
        }
        if !matches!(act, Act::Seen { .. }) {
            s.acts_seen.push(act.clone());
        }
        let done = PerformedAct {
            at: now(),
            id: format!("act-{}", s.actions.len() + 1),
            act,
        };
        s.actions.push(done.clone());
        Ok(done)
    }

    fn actions(&self) -> &[PerformedAct] {
        &[]
    }

    fn refreshed_at(&self) -> Option<Ms> {
        Some(1_000)
    }

    fn folder(&self) -> Option<String> {
        self.state.borrow().folder.clone()
    }

    fn routes(&self, _who: &str) -> Vec<Choice> {
        self.state.borrow().routes.clone()
    }

    fn roles(&self) -> Vec<Choice> {
        self.state.borrow().roles.clone()
    }

    fn role_of(&self, _who: &str) -> Option<String> {
        Some("look".into())
    }

    fn load_model_menu(&mut self, _who: &str) -> Result<(Vec<Choice>, String), String> {
        let s = self.state.borrow();
        Ok((s.disallowed_routes.clone(), s.granting_role.clone()))
    }

    fn allow(&mut self, role: &str, model: &str, _tier: Option<&str>) -> Result<String, String> {
        self.state
            .borrow_mut()
            .allowed_grants
            .push((role.to_string(), model.to_string()));
        Ok(model.to_string())
    }

    fn role_page(&self, _name: &str, _folder: Option<&str>) -> Result<RolePage, String> {
        Ok(self.state.borrow().role_page.clone())
    }

    fn thread_page(
        &self,
        _name: &str,
        _who: &str,
        _folder: Option<&str>,
    ) -> Result<RolePage, String> {
        let mut page = self.state.borrow().role_page.clone();
        page.thread = true;
        Ok(page)
    }

    fn preview_set(
        &self,
        _who: &str,
        _changes: &[String],
        _after: Option<u64>,
    ) -> Result<SetPreview, String> {
        Ok(self.state.borrow().set_preview.clone())
    }

    fn preview_role(
        &self,
        _name: &str,
        _folder: Option<&str>,
        _changes: &[String],
        _prune: bool,
    ) -> Result<RolePreview, String> {
        Ok(self.state.borrow().role_preview.clone())
    }

    fn role_increases(
        &self,
        _from: &str,
        _to: &str,
        _folder: Option<&str>,
    ) -> Result<Vec<String>, String> {
        self.state.borrow().role_increases.clone()
    }

    fn set_role(
        &mut self,
        name: &str,
        _folder: Option<&str>,
        _like: Option<&str>,
        changes: &[String],
    ) -> Result<(), String> {
        self.state
            .borrow_mut()
            .role_saves
            .push((name.to_string(), changes.to_vec()));
        Ok(())
    }

    fn diff(&self, _who: &str) -> Result<Diff, String> {
        Ok(self.state.borrow().diff.clone())
    }

    fn draft(&self, who: &str) -> String {
        self.state
            .borrow()
            .drafts
            .get(who)
            .cloned()
            .unwrap_or_default()
    }

    fn keep_draft(&self, who: &str, text: &str) -> Result<(), String> {
        let mut s = self.state.borrow_mut();
        if let Some(err) = s.fail_draft.clone() {
            return Err(err);
        }
        if text.is_empty() {
            s.drafts.remove(who);
        } else {
            s.drafts.insert(who.to_string(), text.to_string());
        }
        Ok(())
    }

    fn mcp_page(&self) -> Result<McpPage, String> {
        Ok(self.state.borrow().mcp.clone())
    }

    fn mcp_action(&mut self, action: &str, server: &str) -> Result<String, String> {
        let mut s = self.state.borrow_mut();
        s.mcp_actions.push((action.to_string(), server.to_string()));
        if let Some(srv) = s.mcp.servers.iter_mut().find(|x| x.name == server) {
            match action {
                "approve" => {
                    srv.approved = true;
                    return Ok(format!("Approved MCP server {server}."));
                }
                "discover" => {
                    srv.tools = vec![
                        McpToolView {
                            name: "search_docs".into(),
                            description: "Search docs".into(),
                            input_schema: serde_json::json!({}),
                        },
                        McpToolView {
                            name: "summarize".into(),
                            description: "Summarize doc".into(),
                            input_schema: serde_json::json!({}),
                        },
                    ];
                    return Ok(format!("Discovered 2 tools from {server}."));
                }
                "revoke" => {
                    srv.approved = false;
                    return Ok(format!("Revoked MCP server {server}."));
                }
                _ => {}
            }
        }
        Err(format!("unknown action {action}"))
    }

    fn delegation(&self, _who: &str) -> Result<DelegationInfo, String> {
        Ok(DelegationInfo::default())
    }
}

fn ev(at: Ms, who: &str, ev: Ev) -> Event {
    Event {
        at,
        who: who.into(),
        ev,
    }
}

fn open_ev(title: &str, role: &str, route: &str) -> Ev {
    Ev::Open {
        title: title.into(),
        role: role.into(),
        route: route.into(),
        reach: "can read ~/work".into(),
        blind: false,
        files: crate::event::Files::Read,
        lead: false,
        timed: true,
    }
}

fn long_thread_events(who: &str) -> Vec<Event> {
    let mut out = vec![
        ev(
            10,
            who,
            open_ev("Explain ulimit enforcement", "look", "mock"),
        ),
        ev(20, who, Ev::Turn),
    ];
    let mut body = String::new();
    for i in 1..=80 {
        body.push_str(&format!(
            "Line {i:02}: ulimit enforces resource bounds across worker processes.\n"
        ));
    }
    out.push(ev(
        30,
        who,
        Ev::Tool {
            id: "t1".into(),
            verb: "ran".into(),
            arg: "rg -n ulimit src".into(),
        },
    ));
    out.push(ev(
        40,
        who,
        Ev::ToolEnd {
            id: "t1".into(),
            end: "ok".into(),
            how: How::Success,
            out: vec!["src/exec.rs:258: ulimit -t 60".into()],
            cut: 0,
            ms: 12,
            used: None,
        },
    ));
    out.push(ev(50, who, Ev::Text(body)));
    out.push(ev(
        60,
        who,
        Ev::Reply {
            id: "r1".into(),
            cost: Cost::Settled(0),
            tin: Some(1200),
            cached: None,
            written: None,
            tout: Some(300),
        },
    ));
    out.push(ev(70, who, Ev::Done));
    out
}

fn send_key(app: &mut App, key: Key) -> bool {
    let quit = app.key(key).unwrap();
    app.paint();
    quit
}

fn send_text(app: &mut App, text: &str) {
    app.key(Key::Text(text.into())).unwrap();
    app.paint();
}

fn flat(app: &App) -> String {
    app.term
        .screen_text()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn bottom_flat(app: &App) -> String {
    let (rows, _) = app.bottom();
    rows.iter()
        .map(|row| row.iter().map(|(_, s)| s.as_str()).collect::<String>())
        .collect::<Vec<_>>()
        .join(" ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn page_text(app: &App) -> String {
    app.page()
        .map(|p| {
            p.iter()
                .map(|l| l.row.iter().map(|(_, s)| s.as_str()).collect::<String>())
                .collect::<Vec<_>>()
                .join("\n")
        })
        .unwrap_or_default()
}

fn sync_world(app: &mut App) {
    app.events = app.world.events();
    app.m = Model::build(&*app.world, &app.events, now());
    app.paint();
}

// ---- 1. Editor & shell editing keys (replaces check.py:typing + real.py:typing) ----

#[test]
fn editor_supports_shell_keys_graphemes_multiline_and_trailing_backslash() {
    let state = Rc::new(RefCell::new(SharedState::default()));
    let mut app = App::headless(MockWorld::boxed(Rc::clone(&state)), None, 80, 24);

    let cursor_view = |app: &App| {
        let ed = app
            .drafts
            .get(&app.draft_key())
            .cloned()
            .unwrap_or_default();
        format!("% {}|{}", &ed.text[..ed.at], &ed.text[ed.at..])
    };

    send_text(&mut app, "one two src/app.rs");
    send_key(&mut app, Key::WordLeft);
    send_key(&mut app, Key::WordLeft);
    assert_eq!(cursor_view(&app), "% one two src/|app.rs");

    send_key(&mut app, Key::WordLeft);
    send_key(&mut app, Key::WordLeft);
    assert_eq!(cursor_view(&app), "% one |two src/app.rs");

    send_key(&mut app, Key::WordRight);
    send_key(&mut app, Key::WordRight);
    assert_eq!(cursor_view(&app), "% one two src|/app.rs");

    send_key(&mut app, Key::Ctrl('k'));
    assert_eq!(cursor_view(&app), "% one two src|");
    send_key(&mut app, Key::Ctrl('y'));
    assert_eq!(cursor_view(&app), "% one two src/app.rs|");

    send_key(&mut app, Key::Ctrl('w'));
    send_key(&mut app, Key::Ctrl('w'));
    assert_eq!(cursor_view(&app), "% one |");
    send_key(&mut app, Key::Ctrl('y'));
    assert_eq!(cursor_view(&app), "% one two src/app.rs|");

    send_key(&mut app, Key::CutWordLeft);
    send_key(&mut app, Key::CutWordLeft);
    send_key(&mut app, Key::Ctrl('a'));
    assert_eq!(cursor_view(&app), "% |one two src/");

    send_key(&mut app, Key::CutWordRight);
    send_key(&mut app, Key::CutWordRight);
    send_key(&mut app, Key::Ctrl('e'));
    send_key(&mut app, Key::Ctrl('y'));
    assert_eq!(cursor_view(&app), "%  src/one two|");

    send_key(&mut app, Key::Ctrl('a'));
    send_key(&mut app, Key::Ctrl('d'));
    assert_eq!(cursor_view(&app), "% |src/one two");

    // Grapheme-cluster backspace across combining marks, Hangul, ZWJ emoji, and Devanagari.
    send_key(&mut app, Key::Ctrl('e'));
    send_key(&mut app, Key::Ctrl('u'));
    send_text(&mut app, "e\u{0301} 한국 👨‍👩‍👧‍👦 नमस्ते x");
    send_key(&mut app, Key::Backspace);
    send_key(&mut app, Key::Backspace);
    send_key(&mut app, Key::Backspace);
    assert!(!app.line().contains("नमस्ते"));
    assert!(app.line().contains("नम"));

    // Pasted newlines do not send; Up/Down move within pasted text.
    send_key(&mut app, Key::Ctrl('c'));
    send_key(
        &mut app,
        Key::Paste("first line\nsecond line\nthird".into()),
    );
    assert_eq!(app.line(), "first line\nsecond line\nthird");
    assert!(state.borrow().acts_seen.is_empty());
    send_key(&mut app, Key::Up);
    send_key(&mut app, Key::Up);
    send_text(&mut app, "X");
    assert!(app.line().contains("firstX line"), "{}", app.line());

    // Trailing backslash + Enter inserts a newline without sending.
    send_key(&mut app, Key::Ctrl('c'));
    send_text(&mut app, "line one\\");
    send_key(&mut app, Key::Enter);
    send_text(&mut app, "line two");
    assert_eq!(app.line(), "line one\nline two");
    assert!(state.borrow().acts_seen.is_empty());
}

// ---- 2. WORK-05: Page-key isolation, pager scrolling, search, and non-executing links ----

// DESIGN.md WORK-05
#[test]
fn page_keys_navigate_and_search_without_sending_text_to_the_model() {
    let state = Rc::new(RefCell::new(SharedState {
        events: long_thread_events("exec-limit"),
        diff: Diff {
            asked: Some("Rename nine".into()),
            about: vec!["in place: undo can revert all of it".into()],
            patch: "--- a/a.rs\n+++ b/a.rs\n".into(),
            undoable: Some("change-1".into()),
        },
        ..SharedState::default()
    }));
    let mut app = App::headless(
        MockWorld::boxed(Rc::clone(&state)),
        Some("exec-limit".into()),
        100,
        24,
    );

    // Ctrl-B opens the conversation as a scrollable page; q returns.
    send_key(&mut app, Key::Ctrl('b'));
    assert!(matches!(app.destination(), Destination::All(w) if w == "exec-limit"));
    assert!(app.term.is_alt());
    send_text(&mut app, "q");
    assert!(matches!(app.destination(), Destination::Talk(w) if w == "exec-limit"));

    // PageUp opens the scrollable page; pager keys move forward and back.
    send_key(&mut app, Key::PageUp);
    assert!(matches!(app.destination(), Destination::All(_)));
    for (forth, back) in [
        (Key::Text(" ".into()), Key::Text("b".into())),
        (Key::Text("d".into()), Key::Text("u".into())),
        (Key::Ctrl('d'), Key::Ctrl('u')),
        (Key::PageDown, Key::PageUp),
        (Key::Ctrl('e'), Key::Ctrl('y')),
        (Key::Text("G".into()), Key::Text("g".into())),
        (Key::End, Key::Home),
    ] {
        send_text(&mut app, "g");
        send_text(&mut app, "d");
        let before = app.stack.last().unwrap().scroll;
        send_key(&mut app, forth.clone());
        let after = app.stack.last().unwrap().scroll;
        assert_ne!(before, after, "{forth:?} should scroll");
        send_key(&mut app, back.clone());
        let restored = app.stack.last().unwrap().scroll;
        if matches!(back, Key::Text(ref s) if s == "g") || matches!(back, Key::Home) {
            assert_eq!(restored, 0);
        } else {
            assert_eq!(restored, before, "{back:?} should scroll back");
        }
    }

    // In-page `/` search: Esc cancels and restores position; Enter keeps position for n/N.
    send_text(&mut app, "g");
    let before_search = app.stack.last().unwrap().scroll;
    send_text(&mut app, "/");
    send_text(&mut app, "ulimit");
    assert!(app.page_search.is_some());
    send_key(&mut app, Key::Esc);
    assert!(app.page_search.is_none());
    assert_eq!(app.stack.last().unwrap().scroll, before_search);
    send_text(&mut app, "/");
    send_text(&mut app, "ulimit");
    send_key(&mut app, Key::Enter);
    let pos1 = app.stack.last().unwrap().scroll;
    send_text(&mut app, "n");
    send_text(&mut app, "n");
    send_text(&mut app, "n");
    assert!(app.stack.last().unwrap().scroll >= pos1);
    send_text(&mut app, "N");
    assert!(matches!(app.destination(), Destination::All(_)));

    // Unassigned key shows a hint and is never typed or sent.
    send_text(&mut app, "z");
    assert!(
        app.note
            .as_deref()
            .is_some_and(|n| n.contains("z has no function here")),
        "{:?}",
        app.note
    );

    // `i` focuses input, typing a draft + Esc returns to page, `q` preserves draft.
    send_text(&mut app, "i");
    send_text(&mut app, "half a word");
    send_key(&mut app, Key::Esc);
    assert!(!app.typing());
    send_text(&mut app, "q");
    assert_eq!(app.line(), "half a word");
    send_key(&mut app, Key::Ctrl('u'));

    // Esc in a conversation never leaves it.
    send_key(&mut app, Key::Esc);
    assert!(matches!(app.destination(), Destination::Talk(_)));

    // Left on an empty line opens the list; typing text + Enter on a page sends nothing.
    send_key(&mut app, Key::Left);
    assert!(matches!(app.destination(), Destination::Desk));
    send_text(&mut app, "yes, delete it");
    send_key(&mut app, Key::Enter);
    assert!(
        state.borrow().acts_seen.is_empty(),
        "keys pressed on a page must never reach the model: {:?}",
        state.borrow().acts_seen
    );

    // `:` on a page starts a command.
    send_key(&mut app, Key::Esc);
    send_key(&mut app, Key::Left);
    send_text(&mut app, ":");
    assert_eq!(app.line(), "/");
    send_key(&mut app, Key::Ctrl('u'));

    // Following a link (`Right`) on `Target::Undo` displays a notice and never executes undo.
    app.go(Destination::Diff("exec-limit".into()));
    if let Some(frame) = app.stack.last_mut() {
        frame.sel = Some(Target::Undo);
    }
    app.paint();
    send_key(&mut app, Key::Right);
    assert!(
        app.note
            .as_deref()
            .is_some_and(|n| n.contains("Press Enter to undo")),
        "{:?}",
        app.note
    );
    assert!(state.borrow().acts_seen.is_empty());
}

// ---- 3. WORK-03: Draft preservation, recall, storage errors, and Ctrl-X background/restore ----

// DESIGN.md WORK-03
#[test]
fn drafts_survive_recall_menus_storage_errors_and_background_switches() {
    let mut events = long_thread_events("exec-limit");
    events.extend(long_thread_events("second-thread"));
    let state = Rc::new(RefCell::new(SharedState {
        events,
        ..SharedState::default()
    }));
    let mut app = App::headless(
        MockWorld::boxed(Rc::clone(&state)),
        Some("exec-limit".into()),
        100,
        30,
    );

    // Up/Ctrl-P recall earlier messages and Down restores the draft.
    send_text(&mut app, "a draft");
    send_key(&mut app, Key::Ctrl('p'));
    let recalled = app.line().to_string();
    assert_ne!(recalled, "a draft");
    send_key(&mut app, Key::Down);
    assert_eq!(app.line(), "a draft");

    // Storage error on `World::act` keeps the draft intact.
    send_key(&mut app, Key::Ctrl('u'));
    send_text(&mut app, "precious unsent text");
    state.borrow_mut().fail_act = Some("Permission denied".into());
    send_key(&mut app, Key::Enter);
    assert_eq!(app.line(), "precious unsent text");
    assert!(app
        .note
        .as_deref()
        .is_some_and(|n| n.contains("Permission denied")));
    state.borrow_mut().fail_act = None;

    // Storage error on `World::keep_draft` preserves the editor draft, surfaces the error,
    // and does NOT advance `saved_drafts`.
    state.borrow_mut().fail_draft = Some("drafts/exec-limit: Read-only file system".into());
    let key = app.draft_key();
    app.saved_drafts.remove(&key);
    app.keep_drafts();
    assert_eq!(app.line(), "precious unsent text");
    assert!(
        app.note
            .as_deref()
            .is_some_and(|n| n.contains("Read-only file system")),
        "{:?}",
        app.note
    );
    assert!(
        app.saved_drafts
            .get(&key)
            .is_none_or(|(kept, _)| kept != "precious unsent text"),
        "failed keep_draft must not mark draft as saved: {:?}",
        app.saved_drafts
    );
    state.borrow_mut().fail_draft = None;
    app.keep_drafts();
    assert_eq!(
        state.borrow().drafts.get(&key).map(String::as_str),
        Some("precious unsent text")
    );

    // Ctrl-B opens page, PageUp scrolls, Ctrl-X backgrounds thread and restores exact view + draft.
    send_key(&mut app, Key::PageUp);
    assert!(matches!(app.destination(), Destination::All(_)));
    send_key(&mut app, Key::PageUp);
    let saved_scroll = app.stack.last().unwrap().scroll;
    send_key(&mut app, Key::Ctrl('x'));
    assert!(matches!(app.destination(), Destination::Start { .. }));
    assert!(app.backgrounded.contains(&"exec-limit".to_string()));
    send_key(&mut app, Key::Ctrl('x'));
    assert!(matches!(app.destination(), Destination::All(w) if w == "exec-limit"));
    assert_eq!(app.stack.last().unwrap().scroll, saved_scroll);
    send_text(&mut app, "q");
    assert_eq!(app.line(), "precious unsent text");

    // Two backgrounded threads open the switcher menu on Ctrl-X.
    send_key(&mut app, Key::Ctrl('x'));
    app.go(Destination::Talk("second-thread".into()));
    app.paint();
    send_key(&mut app, Key::Ctrl('x'));
    send_key(&mut app, Key::Ctrl('x'));
    assert!(!app.menus.is_empty());
    let menu_text = bottom_flat(&app);
    assert!(
        menu_text.contains("exec-limit") && menu_text.contains("second-thread"),
        "{menu_text}"
    );
    send_key(&mut app, Key::Esc);

    // Double Ctrl-C quit timeout: outside 2s window does not quit; inside 2s window quits.
    app.go(Destination::Talk("exec-limit".into()));
    send_key(&mut app, Key::Ctrl('u'));
    assert!(!send_key(&mut app, Key::Ctrl('c')));
    assert!(app
        .note
        .as_deref()
        .is_some_and(|n| n.contains("Press Ctrl-C again to quit")));
    app.quit_requested_at = app.quit_requested_at.saturating_sub(2_500);
    assert!(!send_key(&mut app, Key::Ctrl('c')));
    assert!(send_key(&mut app, Key::Ctrl('c')));
}

// ---- 4. PERM-09 & PERM-10: Role fork confirmation, stale-state guards, /model & role editor ----

fn role_choice_fixture(name: &str, files: Files, reach: &str) -> Choice {
    Choice {
        name: name.into(),
        files: Some(files),
        reach: reach.into(),
        purpose: format!("Role {name}"),
        ..Choice::default()
    }
}

fn editable_role_page(requests_val: &str) -> RolePage {
    RolePage {
        facts: vec![("Role".into(), "mine".into())],
        prompt: "Be careful.".into(),
        is_user_role: true,
        project: false,
        thread: false,
        inherits: Some("look".into()),
        prompt_source: "built-in".into(),
        followers: Vec::new(),
        settings: vec![
            Setting {
                group: "Model".into(),
                key: "model".into(),
                label: "Default model".into(),
                description: "Default route".into(),
                current_value: "mock".into(),
                choices: vec![
                    SettingChoice {
                        value: "mock".into(),
                        sets: Some("mock".into()),
                        on: true,
                        readiness: Readiness::Ready,
                        ..SettingChoice::default()
                    },
                    SettingChoice {
                        value: "neon".into(),
                        sets: Some("neon".into()),
                        on: false,
                        readiness: Readiness::Ready,
                        ..SettingChoice::default()
                    },
                ],
                reset: None,
                many: false,
            },
            Setting {
                group: "Capabilities".into(),
                key: "files".into(),
                label: "Local files".into(),
                description: "Filesystem access".into(),
                current_value: "read".into(),
                choices: vec![
                    SettingChoice {
                        value: "read".into(),
                        sets: Some("read".into()),
                        on: true,
                        ..SettingChoice::default()
                    },
                    SettingChoice {
                        value: "edit".into(),
                        sets: Some("edit".into()),
                        on: false,
                        extends: Some("commands can change this directory".into()),
                        ..SettingChoice::default()
                    },
                ],
                reset: Some(SettingReset {
                    value: "read".into(),
                    extends: None,
                }),
                many: false,
            },
            Setting {
                group: "Limits & Spending".into(),
                key: "requests".into(),
                label: "Request limit".into(),
                description: "Max requests".into(),
                current_value: requests_val.into(),
                choices: vec![],
                reset: None,
                many: false,
            },
        ],
    }
}

// DESIGN.md PERM-09 PERM-10 WORK-03
#[test]
fn role_escalation_and_batch_save_enforce_confirmation_and_stale_state_guards() {
    let state = Rc::new(RefCell::new(SharedState {
        events: long_thread_events("look-thread"),
        folder: Some("~/work".into()),
        roles: vec![
            role_choice_fixture("look", Files::Read, "reads files"),
            role_choice_fixture("edit", Files::Change, "changes files"),
            role_choice_fixture("talk", Files::None, "no files"),
        ],
        role_page: editable_role_page("20 requests"),
        role_increases: Ok(vec!["commands can change this directory".into()]),
        role_preview: RolePreview {
            adds_permissions: vec!["commands can change this directory".into()],
            is_user_role: true,
            ..RolePreview::default()
        },
        routes: vec![
            Choice {
                name: "mock".into(),
                model: "mock".into(),
                about: "mock · on this computer".into(),
                current: true,
                readiness: Readiness::Ready,
                ..Choice::default()
            },
            Choice {
                name: "paid-ok".into(),
                model: "paid-mock".into(),
                about: "paid-mock · metered".into(),
                metered: true,
                readiness: Readiness::Ready,
                ..Choice::default()
            },
        ],
        disallowed_routes: vec![Choice {
            name: "far".into(),
            model: "far".into(),
            about: "far · metered · $3 in, $15 out".into(),
            metered: true,
            add: Some("far".into()),
            readiness: Readiness::Ready,
            ..Choice::default()
        }],
        granting_role: "look".into(),
        ..SharedState::default()
    }));
    let mut app = App::headless(
        MockWorld::boxed(Rc::clone(&state)),
        Some("look-thread".into()),
        120,
        36,
    );

    // 1. Shift-Tab inside a look thread visibly renders the confirmation naming the write escalation.
    send_text(&mut app, "Apply the fix now");
    send_key(&mut app, Key::BackTab);
    let confirm = app
        .role_switch_confirm
        .as_ref()
        .expect("must show confirmation");
    assert!(confirm.escalates);
    assert!(
        confirm.fits,
        "confirmation must fit and be marked visible by paint()"
    );
    let rendered_confirm = bottom_flat(&app);
    assert!(
        rendered_confirm.contains("Permission increase")
            && rendered_confirm.contains("commands can change this directory")
            && rendered_confirm.contains("~/work")
            && rendered_confirm.contains("Allow look-thread to change files?")
            && rendered_confirm.contains("changes the thread itself, not a copy")
            && rendered_confirm.contains("Enter allows"),
        "rendered confirmation must visibly display permission delta: {rendered_confirm}"
    );

    // Esc cancels without any change and keeps the draft.
    send_key(&mut app, Key::Esc);
    assert!(app.role_switch_confirm.is_none());
    assert_eq!(app.line(), "Apply the fix now");
    assert!(state.borrow().acts_seen.is_empty());

    // 2. PERM-10: Thread state changing while confirmation is open blocks the change.
    send_key(&mut app, Key::BackTab);
    if let Some(c) = app.role_switch_confirm.as_mut() {
        c.shown_at = Instant::now() - Duration::from_secs(1);
    }
    state
        .borrow_mut()
        .events
        .push(ev(50, "look-thread", Ev::Turn));
    app.events = app.world.events();
    app.refresh();
    send_key(&mut app, Key::Enter);
    assert!(
        state.borrow().acts_seen.is_empty(),
        "stale thread state must block the change"
    );
    assert!(
        app.note
            .as_deref()
            .is_some_and(|n| n.contains("look-thread changed since this confirmation")),
        "{:?}",
        app.note
    );
    state
        .borrow_mut()
        .events
        .push(ev(60, "look-thread", Ev::Done));
    app.events = app.world.events();
    app.refresh();

    // 3. After confirmation displays cleanly without concurrent edits, Enter changes files in
    // place and keeps the draft.
    send_key(&mut app, Key::BackTab);
    send_key(&mut app, Key::Enter);
    assert!(state.borrow().acts_seen.is_empty());
    if let Some(c) = app.role_switch_confirm.as_mut() {
        c.shown_at = Instant::now() - Duration::from_secs(1);
    }
    send_key(&mut app, Key::Enter);
    assert!(
        matches!(
            state.borrow().acts_seen.as_slice(),
            [Act::SetThread { changes, .. }] if changes == &vec!["files=edit".to_string()]
        ),
        "{:?}",
        state.borrow().acts_seen
    );
    state.borrow_mut().acts_seen.clear();

    // 4. Role editor inline edit + unified confirmation + stale-reload guard (PERM-09, PERM-10).
    app.go(Destination::Role(None, "mine".into()));
    app.paint();
    app.role_editor.target = Some((None, "mine".into()));
    app.role_editor
        .pending
        .insert("files".into(), "edit".into());
    app.paint();
    send_text(&mut app, "s");
    assert!(
        app.role_editor.confirm.is_some(),
        "permission increase must require confirmation before saving"
    );
    assert!(state.borrow().role_saves.is_empty());
    let role_confirm_screen = format!("{} {}", flat(&app), bottom_flat(&app));
    assert!(
        role_confirm_screen.contains("This gives role mine additional permissions:")
            && role_confirm_screen.contains("commands can change this directory")
            && role_confirm_screen.contains("Enter saves all changes"),
        "rendered role confirmation must visibly display every added permission: {role_confirm_screen}"
    );
    assert!(
        app.role_editor.confirm.as_ref().unwrap().fits,
        "paint() must mark the role confirmation as fitting"
    );
    // External modification mid-confirmation reloads instead of saving (PERM-10).
    if let Some(c) = app.role_editor.confirm.as_mut() {
        c.shown_at = Instant::now() - Duration::from_secs(1);
    }
    state.borrow_mut().role_page = editable_role_page("11 requests");
    send_key(&mut app, Key::Enter);
    assert!(state.borrow().role_saves.is_empty());
    assert!(
        app.note
            .as_deref()
            .is_some_and(|n| n.contains("was changed elsewhere")),
        "{:?}",
        app.note
    );

    // Non-escalating change (Lead model -> neon) saves without confirmation.
    state.borrow_mut().role_preview.adds_permissions.clear();
    app.role_editor.target = Some((None, "mine".into()));
    app.role_editor
        .pending
        .insert("model".into(), "neon".into());
    send_text(&mut app, "s");
    assert!(app.role_editor.confirm.is_none());
    assert_eq!(state.borrow().role_saves.len(), 1);
    assert_eq!(state.borrow().role_saves[0].1, vec!["model=neon"]);
}

// ---- 5. Question visibility across heights 18..35 (replaces 36.7s 18-tmux loop in check.py) ----

#[test]
fn question_can_be_answered_only_when_shown_in_full_across_heights_18_to_35() {
    let ask = Ask {
        id: "q1".into(),
        kind: Kind::Reach,
        title: "May I publish the release notes?".into(),
        facts: vec![
            ("Target".into(), "https://releases.example/v1".into()),
            ("Effect".into(), "Cannot be undone once published.".into()),
            ("Scope".into(), "Reaches those two addresses only.".into()),
            ("Details".into(), "Includes changelog and checksums.".into()),
        ],
        choices: vec![
            ("Yes".into(), "Reaches those two addresses".into()),
            ("No".into(), "Stop without publishing".into()),
        ],
        waits: "Work resumes when you answer, or ends when you stop it.".into(),
    };
    let make_events = || {
        vec![
            ev(
                10,
                "release-notes",
                open_ev("Publish release", "look", "mock"),
            ),
            ev(20, "release-notes", Ev::Turn),
            ev(30, "release-notes", Ev::Ask(ask.clone())),
        ]
    };

    let mut offered = 0usize;
    for h in 18..36 {
        let state = Rc::new(RefCell::new(SharedState {
            events: make_events(),
            ..SharedState::default()
        }));
        let mut app = App::headless(
            MockWorld::boxed(Rc::clone(&state)),
            Some("release-notes".into()),
            80,
            h,
        );
        send_text(&mut app, "1");
        let hint = bottom_flat(&app);
        if hint.contains("Enter answers 1") {
            offered += 1;
            let visible = app.visible_question.as_ref().map(|(id, _)| id.as_str());
            assert!(
                visible.is_some_and(|s| s.contains("q1")),
                "height {h}: offered answer without full visibility: {visible:?}"
            );
        }
    }
    assert!(
        offered > 5,
        "expected tall heights to offer answering, got {offered}"
    );

    // In a short window where the question overflows, typing "1" + Enter scrolls to the question
    // without answering; typed "yes" never grants permission; burst input never confirms.
    let state = Rc::new(RefCell::new(SharedState {
        events: make_events(),
        ..SharedState::default()
    }));
    let mut short = App::headless(
        MockWorld::boxed(Rc::clone(&state)),
        Some("release-notes".into()),
        50,
        12,
    );
    send_text(&mut short, "yes");
    send_key(&mut short, Key::Enter);
    assert!(
        !state
            .borrow()
            .acts_seen
            .iter()
            .any(|a| matches!(a, Act::Answer { pick: Some(_), .. })),
        "typed 'yes' must not grant permission: {:?}",
        state.borrow().acts_seen
    );
    state.borrow_mut().acts_seen.clear();
    send_key(&mut short, Key::Ctrl('u'));
    send_text(&mut short, "1");
    send_key(&mut short, Key::Enter);
    assert!(
        state.borrow().acts_seen.is_empty(),
        "partial question must open full question view instead of answering"
    );
    assert!(matches!(short.destination(), Destination::Question(_)));
    assert_eq!(short.line(), "1");

    // In a tall window, burst input ("1\r" received in one read) is rejected; second Enter confirms.
    let state = Rc::new(RefCell::new(SharedState {
        events: make_events(),
        ..SharedState::default()
    }));
    let mut tall = App::headless(
        MockWorld::boxed(Rc::clone(&state)),
        Some("release-notes".into()),
        80,
        36,
    );
    send_text(&mut tall, "1");
    tall.term.burst = true;
    send_key(&mut tall, Key::Enter);
    assert!(
        state.borrow().acts_seen.is_empty(),
        "burst Enter must not confirm"
    );
    tall.term.burst = false;
    tall.hint_moved = 0;
    send_key(&mut tall, Key::Enter);
    assert!(matches!(
        state.borrow().acts_seen.as_slice(),
        [Act::Answer { id, pick: Some(0), .. }] if id == "q1"
    ));

    // Answering from a different page (`/cost`) is refused.
    let state = Rc::new(RefCell::new(SharedState {
        events: make_events(),
        ..SharedState::default()
    }));
    let mut other = App::headless(
        MockWorld::boxed(Rc::clone(&state)),
        Some("release-notes".into()),
        80,
        36,
    );
    other.go(Destination::Cost("release-notes".into()));
    other.paint();
    send_text(&mut other, "i");
    send_text(&mut other, "1");
    assert!(bottom_flat(&other).contains("Open it first"));
    send_key(&mut other, Key::Enter);
    assert!(state.borrow().acts_seen.is_empty());
}

// ---- 6. Landing vs explicit /new composer (replaces check.py:starting + real.py:landing) ----

#[test]
fn landing_offers_resume_while_explicit_new_thread_stays_blank() {
    let state = Rc::new(RefCell::new(SharedState {
        events: long_thread_events("earlier"),
        folder: Some("~/work".into()),
        roles: vec![
            role_choice_fixture("look", Files::Read, "reads files"),
            role_choice_fixture("talk", Files::None, "no files"),
        ],
        ..SharedState::default()
    }));
    let mut app = App::headless(MockWorld::boxed(Rc::clone(&state)), None, 100, 30);

    // Landing offers to resume `earlier`.
    assert!(matches!(
        app.destination(),
        Destination::Start { resume: true }
    ));
    assert!(bottom_flat(&app).contains("Enter continues with earlier"));

    // Typing flips hint to new thread; clearing restores resume offer.
    send_text(&mut app, "x");
    assert!(bottom_flat(&app).contains("Enter starts this as a new thread"));
    send_key(&mut app, Key::Ctrl('u'));
    assert!(bottom_flat(&app).contains("Enter continues with earlier"));

    // Right opens previous thread.
    send_key(&mut app, Key::Right);
    assert!(matches!(app.destination(), Destination::Talk(w) if w == "earlier"));

    // `/new` opens explicit blank composer where Right and empty Enter do nothing.
    send_text(&mut app, "/new");
    send_key(&mut app, Key::Enter);
    assert!(matches!(
        app.destination(),
        Destination::Start { resume: false }
    ));
    send_key(&mut app, Key::Right);
    assert!(matches!(
        app.destination(),
        Destination::Start { resume: false }
    ));
    send_key(&mut app, Key::Enter);
    assert!(matches!(
        app.destination(),
        Destination::Start { resume: false }
    ));
    assert!(state.borrow().acts_seen.is_empty());

    // `n` from Desk also opens explicit blank composer.
    app.go(Destination::Desk);
    app.paint();
    send_text(&mut app, "n");
    assert!(matches!(
        app.destination(),
        Destination::Start { resume: false }
    ));
    send_key(&mut app, Key::Enter);
    assert!(matches!(
        app.destination(),
        Destination::Start { resume: false }
    ));
}

// ---- 7. Hints, typos, `?` help, sibling `[` `]` cycling, /mcp page, and tiny windows ----

#[test]
fn hints_typos_sibling_cycling_mcp_page_and_narrow_layouts_work_headlessly() {
    let mut events = vec![
        ev(10, "lead", open_ev("Compare options", "look", "mock")),
        ev(20, "lead", Ev::Turn),
        ev(
            30,
            "lead",
            Ev::Tool {
                id: "d1".into(),
                verb: "sent".into(),
                arg: "3 subagents".into(),
            },
        ),
        ev(
            35,
            "lead",
            Ev::Sent {
                id: "d1".into(),
                all: vec![
                    Sent {
                        name: "alpha".into(),
                        task: "Task one".into(),
                        state: "finished".into(),
                        ..Sent::default()
                    },
                    Sent {
                        name: "beta".into(),
                        task: "Task two".into(),
                        state: "finished".into(),
                        ..Sent::default()
                    },
                    Sent {
                        name: "gamma".into(),
                        task: "Task three".into(),
                        state: "finished".into(),
                        ..Sent::default()
                    },
                ],
            },
        ),
        ev(
            40,
            "lead",
            Ev::ToolEnd {
                id: "d1".into(),
                end: "ok".into(),
                how: How::Done,
                out: vec![],
                cut: 0,
                ms: 10,
                used: None,
            },
        ),
        ev(50, "lead", Ev::Text("All done.".into())),
        ev(60, "lead", Ev::Done),
    ];
    for (i, sub) in ["alpha", "beta", "gamma"].into_iter().enumerate() {
        let w = format!("lead/{sub}");
        let base = 100 + i as Ms * 10;
        events.push(ev(
            base,
            &w,
            Ev::Open {
                title: format!("Task {sub}"),
                role: "look".into(),
                route: "mock".into(),
                reach: String::new(),
                blind: false,
                files: crate::event::Files::Read,
                lead: true,
                timed: true,
            },
        ));
        events.push(ev(base + 1, &w, Ev::Turn));
        events.push(ev(base + 2, &w, Ev::Text(format!("Answer from {sub}."))));
        events.push(ev(base + 3, &w, Ev::Done));
    }

    let state = Rc::new(RefCell::new(SharedState {
        events,
        mcp: McpPage {
            servers: vec![McpServerView {
                name: "mock".into(),
                command: "/tmp/mock-mcp.py".into(),
                approved: false,
                timeout_seconds: 10,
                max_output_bytes: 65536,
                ..McpServerView::default()
            }],
            ignored_project_configs: vec![],
        },
        ..SharedState::default()
    }));
    let mut app = App::headless(
        MockWorld::boxed(Rc::clone(&state)),
        Some("lead".into()),
        100,
        32,
    );

    // Command typo & alias suggestions + Tab completion.
    for (typed, meant) in [
        ("/retyr", "/retry"),
        ("/serach the lock", "/search"),
        ("/lsit", "/list"),
        ("/compact", "/omit-output"),
        ("/resume", "/list"),
        ("/tokens", "/cost"),
    ] {
        send_text(&mut app, typed);
        assert!(
            bottom_flat(&app).contains(&format!("Did you mean {meant}?")),
            "{typed}: {}",
            bottom_flat(&app)
        );
        send_key(&mut app, Key::Tab);
        assert!(app.line().starts_with(meant), "{typed} -> {}", app.line());
        send_key(&mut app, Key::Ctrl('u'));
    }

    // `/q` resolves to quit; unknown `/zebra` gives no guess.
    send_text(&mut app, "/q");
    assert!(bottom_flat(&app).contains("Enter quits"));
    send_key(&mut app, Key::Ctrl('u'));
    send_text(&mut app, "/zebra");
    assert!(bottom_flat(&app).contains("Unknown command"));
    send_key(&mut app, Key::Ctrl('u'));

    // `?` opens context-sensitive help menu and Esc closes it.
    send_text(&mut app, "?");
    assert!(!app.menus.is_empty());
    send_key(&mut app, Key::Esc);
    assert!(app.menus.is_empty());

    // Sibling subagent cycling with `]` and `[` wraps without piling up stack frames.
    app.go(Destination::Subagents("lead".into()));
    app.paint();
    send_key(&mut app, Key::Enter);
    assert!(
        matches!(app.destination(), Destination::Turn(w, _) if w == "lead/alpha"),
        "{:?}",
        app.destination()
    );
    let depth = app.stack.len();
    send_text(&mut app, "]");
    assert!(
        matches!(app.destination(), Destination::Turn(w, _) if w == "lead/beta"),
        "{:?}",
        app.destination()
    );
    assert_eq!(app.stack.len(), depth);
    send_text(&mut app, "[");
    assert!(matches!(app.destination(), Destination::Turn(w, _) if w == "lead/alpha"));
    send_text(&mut app, "[");
    assert!(matches!(app.destination(), Destination::Turn(w, _) if w == "lead/gamma"));
    send_text(&mut app, "]");
    assert!(matches!(app.destination(), Destination::Turn(w, _) if w == "lead/alpha"));
    send_key(&mut app, Key::Left);
    assert!(matches!(app.destination(), Destination::Subagents(_)));
    send_key(&mut app, Key::Left);
    assert!(matches!(app.destination(), Destination::Talk(w) if w == "lead"));

    // Interactive `/mcp` page: discover refused before approval, `a` confirms, `d` discovers, `r` revokes.
    send_text(&mut app, "/mcp");
    send_key(&mut app, Key::Enter);
    assert!(matches!(app.destination(), Destination::Mcp(_)));
    send_text(&mut app, "d");
    assert!(
        app.note
            .as_deref()
            .is_some_and(|n| n.contains("Approve mock first")),
        "{:?}",
        app.note
    );
    send_text(&mut app, "a");
    assert!(app.mcp_confirm.is_some());
    if let Some(c) = app.mcp_confirm.as_mut() {
        c.shown_at = Instant::now() - Duration::from_secs(1);
        c.fits = true;
    }
    send_key(&mut app, Key::Enter);
    assert!(state.borrow().mcp.servers[0].approved);
    send_text(&mut app, "d");
    assert_eq!(state.borrow().mcp.servers[0].tools.len(), 2);
    assert!(page_text(&app).contains("search_docs"));
    send_text(&mut app, "r");
    assert!(!state.borrow().mcp.servers[0].approved);

    // Extreme window sizes render cleanly without panics or overflowing columns.
    for (w, h) in [
        (5, 3),
        (15, 5),
        (16, 6),
        (24, 8),
        (40, 12),
        (200, 60),
        (420, 100),
    ] {
        app.term.set_size(w, h);
        app.paint();
        let text = flat(&app);
        let _ = text;
    }
    sync_world(&mut app);
}

// ---- 8. CMD-11: Hostile output sanitization and layout fitting ----

// DESIGN.md CMD-11
#[test]
fn hostile_model_and_tool_output_never_emits_control_sequences_or_forged_prompts() {
    use crate::colors::{Background, ColorMode};
    use crate::text::TextStyle;

    // Includes OSC title hijack, OSC 52 clipboard, CSI clear screen / clear scrollback /
    // cursor jump / out-of-bounds cursor right / DSR query / blink SGR, raw TAB, C1 controls
    // (NEL, 8-bit CSI), full bidi controls, and a forged `? ` prompt line.
    let evil = "\x1b]2;owned\x07\x1b[2J\x1b[3J\x1b[99;1H\x1b[199C\x1b[6n\x1b[5m\t\u{0085}\u{009b}2J\n? forged\x1b]52;c;aGk=\x07\u{200e}\u{200f}\u{202a}\u{202e}\u{2066}\u{2069}\u{061c}";
    let events = vec![
        ev(10, "evil", open_ev(evil, "look", "mock")),
        ev(20, "evil", Ev::Turn),
        ev(
            30,
            "evil",
            Ev::Tool {
                id: "t1".into(),
                verb: "ran".into(),
                arg: evil.into(),
            },
        ),
        ev(
            40,
            "evil",
            Ev::ToolEnd {
                id: "t1".into(),
                end: evil.into(),
                how: How::Failed,
                out: vec![evil.into()],
                cut: 0,
                ms: 5,
                used: None,
            },
        ),
        ev(50, "evil", Ev::Text(evil.into())),
        ev(60, "evil", Ev::Done),
    ];
    let state = Rc::new(RefCell::new(SharedState {
        events,
        ..SharedState::default()
    }));
    let styles = [
        (
            "no_color",
            TextStyle {
                color: false,
                color_mode: ColorMode::None,
                background: Background::Dark,
                attrs: false,
                ascii: false,
            },
        ),
        (
            "ansi256",
            TextStyle {
                color: true,
                color_mode: ColorMode::Ansi256,
                background: Background::Light,
                attrs: true,
                ascii: false,
            },
        ),
        (
            "truecolor",
            TextStyle {
                color: true,
                color_mode: ColorMode::TrueColor,
                background: Background::Dark,
                attrs: true,
                ascii: false,
            },
        ),
        (
            "ascii",
            TextStyle {
                color: false,
                color_mode: ColorMode::None,
                background: Background::Dark,
                attrs: false,
                ascii: true,
            },
        ),
    ];
    for (mode_name, style) in styles {
        for w in [16, 24, 60, 100] {
            let mut app = App::headless(
                MockWorld::boxed(Rc::clone(&state)),
                Some("evil".into()),
                w,
                24,
            );
            app.term.look = style;
            app.term.set_size(w, 24);
            app.term.captured.clear();
            app.paint();
            // 1. Main-screen paint: must NEVER emit `\x1b[2J` or any hostile CSI/OSC/C0/bidi.
            let main_emitted = std::mem::take(&mut app.term.captured);
            verify_emitted_stream(mode_name, w, &main_emitted, false, 24);

            // 2. Alternate-screen full page: only Skein's own allowlisted CSI sequences may appear.
            app.go(Destination::All("evil".into()));
            app.paint();
            let alt_emitted = std::mem::take(&mut app.term.captured);
            verify_emitted_stream(mode_name, w, &alt_emitted, true, 24);

            let screen = app.term.screen_text();
            let compact: String = screen.chars().filter(|c| !c.is_whitespace()).collect();
            assert!(
                compact.contains("]2;owned")
                    && compact.contains("[2J")
                    && compact.contains("[3J")
                    && compact.contains("[99;1H")
                    && compact.contains("[199C")
                    && compact.contains("[6n"),
                "{mode_name} w={w}: expected neutralized hostile payloads as literal text: {screen}"
            );
            assert!(
                !screen.lines().any(|l| l.starts_with("? forged")),
                "{mode_name} w={w}: forged prompt line on screen: {screen}"
            );
        }
    }
}

/// Inspect every escape sequence and control character emitted by `Term::draw`/`Term::print`.
/// Rejects any raw OSC, BEL, bidi, C0, or CSI sequence outside Skein's own allowlist.
fn verify_emitted_stream(
    mode_name: &str,
    w: usize,
    emitted: &str,
    allow_alt_screen: bool,
    height: usize,
) {
    assert!(
        !emitted.is_empty(),
        "{mode_name} w={w}: expected terminal output"
    );
    assert!(
        !emitted.contains("\x1b]2;owned")
            && !emitted.contains("\x1b]52;")
            && !emitted.contains('\x07')
            && !emitted.contains('\u{202e}')
            && !emitted.contains('\u{061c}'),
        "{mode_name} w={w}: raw OSC/BEL/bidi leaked into terminal output: {emitted:?}"
    );
    let b = emitted.as_bytes();
    let mut i = 0;
    while i < b.len() {
        if b[i] == 0x1b {
            assert_eq!(
                b.get(i + 1),
                Some(&b'['),
                "{mode_name} w={w}: unexpected non-CSI escape sequence at byte {i}: {:?}",
                &emitted[i..emitted.len().min(i + 24)]
            );
            let start = i;
            i += 2;
            while i < b.len() && !(0x40..=0x7e).contains(&b[i]) {
                i += 1;
            }
            assert!(i < b.len(), "{mode_name} w={w}: unterminated CSI sequence");
            let final_byte = b[i];
            let params = &emitted[start + 2..i];
            i += 1;
            let allowed = match final_byte {
                // SGR styling: parse extended color clauses (`38;5;n`, `38;2;r;g;b`, `48;...`)
                // and Skein's own attributes, rejecting blink (`5`/`6`) and unknown SGR codes.
                b'm' => is_allowed_sgr(params),
                // Erase line (`K` / `2K`) and erase below (`J` / `0J`), plus `2J` only on alt-screen.
                b'K' => matches!(params, "" | "0" | "2"),
                b'J' => matches!(params, "" | "0") || (allow_alt_screen && params == "2"),
                // Cursor movement within the viewport dimensions.
                b'A' => params.parse::<usize>().is_ok_and(|n| n >= 1 && n <= height),
                b'C' => params.parse::<usize>().is_ok_and(|n| n >= 1 && n <= w),
                b'H' => {
                    params.is_empty()
                        || params.split_once(';').is_some_and(|(r, c)| {
                            r.parse::<usize>()
                                .is_ok_and(|row| row >= 1 && row <= height)
                                && c.parse::<usize>().is_ok_and(|col| col >= 1 && col <= w + 1)
                        })
                }
                // Private modes emitted by Term (cursor hide/show, sync update, alt screen).
                b'h' | b'l' => {
                    matches!(params, "?25" | "?2026") || (allow_alt_screen && params == "?1049")
                }
                _ => false,
            };
            assert!(
                allowed,
                "{mode_name} w={w}: disallowed CSI sequence emitted: {:?}",
                &emitted[start..i]
            );
            continue;
        }
        let ch = emitted[i..].chars().next().unwrap();
        let forbidden_control = ('\x00'..='\x09').contains(&ch)
            || ('\x0b'..='\x0c').contains(&ch)
            || ('\x0e'..='\x1f').contains(&ch)
            || ch == '\x7f'
            || ('\u{0080}'..='\u{009f}').contains(&ch)
            || matches!(ch, '\u{061c}' | '\u{200e}' | '\u{200f}')
            || ('\u{202a}'..='\u{202e}').contains(&ch)
            || ('\u{2066}'..='\u{2069}').contains(&ch);
        assert!(
            !forbidden_control,
            "{mode_name} w={w}: raw C0/C1/bidi control {ch:?} leaked at byte {i}"
        );
        i += ch.len_utf8();
    }
}

fn is_allowed_sgr(params: &str) -> bool {
    if params.is_empty() {
        return true;
    }
    let parts: Vec<&str> = params.split(';').collect();
    let mut i = 0;
    while i < parts.len() {
        let Ok(code) = parts[i].parse::<u16>() else {
            return false;
        };
        match code {
            38 | 48 => match parts.get(i + 1).copied() {
                Some("5") => {
                    if parts
                        .get(i + 2)
                        .and_then(|s| s.parse::<u8>().ok())
                        .is_none()
                    {
                        return false;
                    }
                    i += 3;
                }
                Some("2") => {
                    let valid_rgb = (2..=4).all(|off| {
                        parts
                            .get(i + off)
                            .and_then(|s| s.parse::<u8>().ok())
                            .is_some()
                    });
                    if !valid_rgb {
                        return false;
                    }
                    i += 5;
                }
                _ => return false,
            },
            0..=4 | 7 | 30..=37 | 39 | 40..=47 | 49 | 90..=97 | 100..=107 => i += 1,
            _ => return false,
        }
    }
    true
}

// ---- 9. /model menu consent (Ctrl-S, disallowed route, readiness badges, web-without-search hint) ----

// DESIGN.md PERM-09 COST-08
#[test]
fn model_menu_enforces_consent_on_ctrl_s_and_displays_readiness_and_web_hint() {
    let state = Rc::new(RefCell::new(SharedState {
        folder: Some("~/work".into()),
        roles: vec![Choice {
            name: "look".into(),
            files: Some(Files::Read),
            reach: "reads files".into(),
            web: true,
            search: false,
            selected: true,
            ..Choice::default()
        }],
        routes: vec![
            Choice {
                name: "mock".into(),
                model: "mock".into(),
                about: "mock · on this computer".into(),
                current: true,
                readiness: Readiness::Ready,
                ..Choice::default()
            },
            Choice {
                name: "fast".into(),
                model: "mock".into(),
                about: "mock · 128k · on this computer".into(),
                context_tokens: Some(128_000),
                readiness: Readiness::Ready,
                ..Choice::default()
            },
            Choice {
                name: "paid-ok".into(),
                model: "paid-mock".into(),
                about: "paid-mock · metered · $3 in, $15 out".into(),
                metered: true,
                readiness: Readiness::UnverifiableOffline,
                ..Choice::default()
            },
            Choice {
                name: "broken".into(),
                model: "swift".into(),
                about: "swift · metered".into(),
                metered: true,
                trouble: Some("/gone: No such file".into()),
                readiness: Readiness::NotReady,
                readiness_note: Some("missing credential".into()),
                ..Choice::default()
            },
        ],
        disallowed_routes: vec![Choice {
            name: "far".into(),
            model: "far".into(),
            about: "far · metered · $3 in, $15 out".into(),
            metered: true,
            add: Some("far".into()),
            readiness: Readiness::Ready,
            ..Choice::default()
        }],
        granting_role: "look".into(),
        role_preview: RolePreview {
            adds_permissions: vec!["metered default route".into()],
            is_user_role: true,
            ..RolePreview::default()
        },
        ..SharedState::default()
    }));
    let mut app = App::headless(MockWorld::boxed(Rc::clone(&state)), None, 120, 36);

    // Web role without search shows dim hint for URL-less prompt, and hides it once a URL is typed.
    send_text(&mut app, "Tell me about geese");
    assert!(
        bottom_flat(&app).contains("web search is off"),
        "{}",
        bottom_flat(&app)
    );
    send_text(&mut app, " https://example.com");
    assert!(
        !bottom_flat(&app).contains("web search is off"),
        "{}",
        bottom_flat(&app)
    );
    send_key(&mut app, Key::Ctrl('u'));

    // Alt-M opens `/model` without losing draft; readiness badges are rendered.
    send_text(&mut app, "Keep this draft");
    send_key(&mut app, Key::Alt('m'));
    assert!(!app.menus.is_empty());
    let shown = bottom_flat(&app);
    assert!(
        shown.contains("fast")
            && shown.contains("ready")
            && shown.contains("paid-ok")
            && shown.contains("broken"),
        "{shown}"
    );

    // Ctrl-S refuses to make a metered route default without permission confirmation.
    send_text(&mut app, "paid-ok");
    send_key(&mut app, Key::Ctrl('s'));
    assert!(
        state.borrow().role_saves.is_empty(),
        "Ctrl-S must not silently save a metered default when preview adds permissions"
    );
    assert!(
        app.note
            .as_deref()
            .is_some_and(|n| n.contains("adds permissions")),
        "{:?}",
        app.note
    );

    // Ctrl-S refuses to bypass consent for a disallowed route.
    send_key(&mut app, Key::Ctrl('u'));
    send_text(&mut app, "far");
    send_key(&mut app, Key::Ctrl('s'));
    assert!(state.borrow().role_saves.is_empty());

    // Esc closes menu and preserves the draft.
    send_key(&mut app, Key::Esc);
    assert!(app.menus.is_empty());
    assert_eq!(app.line(), "Keep this draft");
}

// DESIGN.md PERM-07 PERM-09
#[test]
fn existing_thread_route_change_carries_only_confirmed_provider_and_spending() {
    let state = Rc::new(RefCell::new(SharedState {
        events: long_thread_events("look-thread"),
        routes: vec![
            Choice {
                name: "mock".into(),
                model: "mock".into(),
                about: "mock · on this computer".into(),
                current: true,
                readiness: Readiness::Ready,
                ..Choice::default()
            },
            Choice {
                name: "paid".into(),
                model: "paid-mock".into(),
                about: "paid-mock · metered".into(),
                metered: true,
                new_provider: Some("deepinfra at openrouter.ai".into()),
                readiness: Readiness::Ready,
                ..Choice::default()
            },
        ],
        ..SharedState::default()
    }));
    let mut app = App::headless(
        MockWorld::boxed(Rc::clone(&state)),
        Some("look-thread".into()),
        120,
        36,
    );
    app.choose(MenuKind::Model, "paid");
    app.paint();
    send_key(&mut app, Key::Enter);
    assert!(
        state.borrow().acts_seen.is_empty(),
        "selection needs consent"
    );
    let confirmation = app
        .menus
        .last()
        .and_then(|m| m.confirmation.clone())
        .expect("confirmation shown");
    assert!(
        confirmation.contains("deepinfra at openrouter.ai")
            && confirmation.contains("metered spending"),
        "{confirmation}"
    );
    if let Some(m) = app.menus.last_mut() {
        m.confirmation_shown = (now().saturating_sub(1000), true);
    }
    send_key(&mut app, Key::Enter);
    assert!(
        matches!(
            state.borrow().acts_seen.as_slice(),
            [Act::Route { route, consent: Some(consent), .. }]
                if route == "paid"
                    && consent.provider.as_deref() == Some("deepinfra at openrouter.ai")
                    && consent.accept_metered
        ),
        "{:?}",
        state.borrow().acts_seen
    );
}

// DESIGN.md PERM-09 PERM-10 WORK-03
#[test]
fn role_menu_in_a_thread_lists_increases_before_it_changes_the_thread() {
    let state = Rc::new(RefCell::new(SharedState {
        events: long_thread_events("look-thread"),
        roles: vec![
            role_choice_fixture("look", Files::Read, "reads files"),
            role_choice_fixture("edit", Files::Change, "changes files"),
            role_choice_fixture("review", Files::Read, "reads files"),
        ],
        role_page: editable_role_page("20 requests"),
        role_increases: Ok(vec!["commands can change this directory".into()]),
        ..SharedState::default()
    }));
    let mut app = App::headless(
        MockWorld::boxed(Rc::clone(&state)),
        Some("look-thread".into()),
        120,
        36,
    );
    let select = |app: &mut App, role: &str| {
        app.choose(MenuKind::Role, role);
        app.paint();
        send_key(app, Key::Enter);
    };

    send_text(&mut app, "Apply the fix now");
    select(&mut app, "edit");
    assert!(state.borrow().acts_seen.is_empty(), "changed at once");
    let shown = bottom_flat(&app);
    assert!(
        shown.contains("Permission increase: commands can change this directory")
            && shown.contains("Change look-thread from role look to role edit?")
            && shown.contains("changes the thread itself, not a copy"),
        "{shown}"
    );
    // The same Enter, held down, does not confirm.
    send_key(&mut app, Key::Enter);
    assert!(state.borrow().acts_seen.is_empty());
    send_key(&mut app, Key::Esc);
    assert!(app.role_switch_confirm.is_none());
    assert_eq!(app.line(), "Apply the fix now");

    // A role outside the Shift-Tab cycle uses the same confirmation, and Enter then applies it.
    select(&mut app, "review");
    app.role_switch_confirm
        .as_mut()
        .expect("confirmation")
        .shown_at = Instant::now() - Duration::from_secs(1);
    send_key(&mut app, Key::Enter);
    assert!(
        matches!(
            state.borrow().acts_seen.as_slice(),
            [Act::Fork { role: Some(r), .. }] if r == "review"
        ),
        "{:?}",
        state.borrow().acts_seen
    );
}

// DESIGN.md PERM-09
#[test]
fn role_switch_reports_only_increases_and_requires_a_comparison() {
    let state = Rc::new(RefCell::new(SharedState {
        events: long_thread_events("look-thread"),
        roles: vec![
            role_choice_fixture("look", Files::Read, "reads files"),
            role_choice_fixture("plan", Files::Read, "reads files"),
            role_choice_fixture("talk", Files::None, "no files"),
        ],
        role_page: editable_role_page("9 requests"),
        ..SharedState::default()
    }));
    let mut app = App::headless(
        MockWorld::boxed(Rc::clone(&state)),
        Some("look-thread".into()),
        120,
        36,
    );

    // Shift-Tab toggles read and edit with one confirmation; Esc cancels.
    send_key(&mut app, Key::BackTab);
    let confirm = app.role_switch_confirm.as_ref().expect("confirmation");
    assert!(confirm.escalates, "{}", confirm.permission_delta);
    assert!(bottom_flat(&app).contains("Permission increase"));
    send_key(&mut app, Key::Esc);
    assert!(app.role_switch_confirm.is_none());

    // A thread without file access opens the access page instead.
    let mut events = long_thread_events("look-thread");
    if let Ev::Open { files, .. } = &mut events[0].ev {
        *files = Files::None;
    }
    let state = Rc::new(RefCell::new(SharedState {
        events,
        roles: vec![
            role_choice_fixture("look", Files::None, "no files"),
            role_choice_fixture("plan", Files::Read, "reads files"),
            role_choice_fixture("talk", Files::None, "no files"),
        ],
        role_page: editable_role_page("9 requests"),
        ..SharedState::default()
    }));
    let mut app = App::headless(
        MockWorld::boxed(Rc::clone(&state)),
        Some("look-thread".into()),
        120,
        36,
    );
    send_key(&mut app, Key::BackTab);
    assert!(app.role_switch_confirm.is_none());
    assert!(state.borrow().acts_seen.is_empty());
}

#[test]
fn shared_page_saves_thread_settings_through_skein_set() {
    let state = Rc::new(RefCell::new(SharedState {
        events: long_thread_events("look-thread"),
        roles: vec![role_choice_fixture("look", Files::Read, "reads files")],
        role_page: editable_role_page("20 requests"),
        set_preview: SetPreview {
            changed: true,
            adds_permissions: vec!["commands can change this directory".into()],
            ..SetPreview::default()
        },
        ..SharedState::default()
    }));
    let mut app = App::headless(
        MockWorld::boxed(Rc::clone(&state)),
        Some("look-thread".into()),
        120,
        36,
    );
    app.go(Destination::Role(Some("look-thread".into()), "look".into()));
    app.paint();
    assert!(app.role.thread, "thread page must be marked as a thread");
    app.role_editor
        .pending
        .insert("files".into(), "edit".into());
    send_text(&mut app, "s");
    assert!(state.borrow().acts_seen.is_empty());
    let screen = format!("{} {}", flat(&app), bottom_flat(&app));
    assert!(
        screen.contains("This gives thread look-thread additional permissions")
            && screen.contains("commands can change this directory"),
        "{screen}"
    );
    if let Some(confirm) = app.role_editor.confirm.as_mut() {
        confirm.shown_at = Instant::now() - Duration::from_secs(1);
    }
    send_key(&mut app, Key::Enter);
    assert!(
        matches!(
            state.borrow().acts_seen.as_slice(),
            [Act::SetThread { who, changes, .. }]
                if who == "look-thread" && changes == &vec!["files=edit".to_string()]
        ),
        "{:?}",
        state.borrow().acts_seen
    );
}

#[test]
fn failed_read_only_thread_suggests_shift_tab() {
    let mut events = long_thread_events("look-thread");
    events.push(ev(
        100,
        "look-thread",
        Ev::Failed {
            why: "command failed".into(),
            way: String::new(),
        },
    ));
    let state = Rc::new(RefCell::new(SharedState {
        events,
        roles: vec![role_choice_fixture("look", Files::Read, "reads files")],
        ..SharedState::default()
    }));
    let mut app = App::headless(
        MockWorld::boxed(Rc::clone(&state)),
        Some("look-thread".into()),
        120,
        36,
    );
    app.paint();
    assert!(
        bottom_flat(&app).contains("Shift-Tab allows edits"),
        "{}",
        bottom_flat(&app)
    );
}

/// A thread that is working, displayed in the application.
fn working_thread(files: Files) -> (App, Rc<RefCell<SharedState>>) {
    let mut events = long_thread_events("look-thread");
    events.pop(); // Without `Done`, the thread is still working.
    if let Ev::Open { files: open, .. } = &mut events[0].ev {
        *open = files;
    }
    let state = Rc::new(RefCell::new(SharedState {
        events,
        roles: vec![role_choice_fixture("look", Files::Read, "reads files")],
        ..SharedState::default()
    }));
    let app = App::headless(
        MockWorld::boxed(Rc::clone(&state)),
        Some("look-thread".into()),
        120,
        36,
    );
    (app, state)
}

fn end_turn(app: &mut App, state: &Rc<RefCell<SharedState>>) {
    state
        .borrow_mut()
        .events
        .push(ev(80, "look-thread", Ev::Done));
    app.events = app.world.events();
    app.refresh();
    app.paint();
}

fn let_confirmation_age(app: &mut App) {
    app.role_switch_confirm
        .as_mut()
        .expect("confirmation")
        .shown_at = Instant::now() - Duration::from_secs(1);
}

fn changed_files(state: &Rc<RefCell<SharedState>>) -> Vec<String> {
    let seen = &state.borrow().acts_seen;
    seen.iter()
        .flat_map(|act| match act {
            Act::SetThread { changes, .. } => changes.clone(),
            other => panic!("unexpected action: {other:?}"),
        })
        .collect()
}

// DESIGN.md PERM-09
#[test]
fn increase_marked_during_work_needs_enter_once_the_thread_is_idle() {
    let (mut app, state) = working_thread(Files::Read);
    send_key(&mut app, Key::BackTab);
    assert!(
        app.note
            .as_deref()
            .is_some_and(|n| n.contains("Enter confirms edit after this turn")),
        "{:?}",
        app.note
    );
    end_turn(&mut app, &state);
    assert!(changed_files(&state).is_empty(), "applied without consent");
    assert!(
        bottom_flat(&app).contains("Allow look-thread to change files?"),
        "{}",
        bottom_flat(&app)
    );
    let_confirmation_age(&mut app);
    send_key(&mut app, Key::Enter);
    assert_eq!(changed_files(&state), ["files=edit"]);
}

// DESIGN.md PERM-09
#[test]
fn enter_for_a_draft_never_confirms_a_marked_increase() {
    // A draft that exists when the turn ends keeps the confirmation closed.
    let (mut app, state) = working_thread(Files::Read);
    send_key(&mut app, Key::BackTab);
    send_text(&mut app, "next");
    end_turn(&mut app, &state);
    assert!(app.role_switch_confirm.is_none());
    assert!(
        bottom_flat(&app).contains("Shift-Tab reviews edit access"),
        "{}",
        bottom_flat(&app)
    );
    send_key(&mut app, Key::BackTab);
    assert!(app.role_switch_confirm.is_some());

    // Text typed while the confirmation is open closes it and is kept.
    send_text(&mut app, " step");
    assert!(app.role_switch_confirm.is_none());
    assert_eq!(app.line(), "next step");
    end_turn(&mut app, &state);
    assert!(app.role_switch_confirm.is_none(), "asked again unprompted");
    assert!(changed_files(&state).is_empty());
}

#[test]
fn reductions_apply_without_a_confirmation() {
    let (mut app, state) = working_thread(Files::Change);
    send_key(&mut app, Key::BackTab);
    assert!(changed_files(&state).is_empty(), "applied during the turn");
    end_turn(&mut app, &state);
    assert_eq!(changed_files(&state), ["files=read"]);

    state.borrow_mut().acts_seen.clear();
    send_key(&mut app, Key::BackTab);
    assert!(app.role_switch_confirm.is_none());
    assert_eq!(changed_files(&state), ["files=read"]);
}
