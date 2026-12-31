//! Command dispatch, Enter/Tab action resolution, and dynamic hint generation.

use super::*;

impl App {
    /// The action of Enter, or of Tab if `after` is set, with its description.
    pub(super) fn available_action(&self, after: bool) -> (EnterAction, String) {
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

    /// The role of the new thread or open conversation, if it is known.
    fn active_role(&self) -> Option<Choice> {
        let all = self.world.roles();
        match self.destination() {
            Destination::Start { .. } => all.into_iter().find(|role| role.selected),
            Destination::Talk(who) => {
                let name = self.world.role_of(who)?;
                all.into_iter().find(|role| role.name == name)
            }
            _ => None,
        }
    }

    /// A dim hint when the active role allows web pages without search, and the message contains
    /// no URL.
    pub(super) fn web_without_search_hint(&self) -> Option<String> {
        let line = self.line();
        if line.trim().is_empty() || line.trim_start().starts_with('/') {
            return None;
        }
        if !matches!(
            self.destination(),
            Destination::Start { .. } | Destination::Talk(_)
        ) {
            return None;
        }
        if crate::event::has_url(line) {
            return None;
        }
        let role = self.active_role()?;
        (role.web && !role.search).then(|| {
            "Web pages are enabled (can open URLs you share), but web search is off".to_string()
        })
    }

    /// What the user has to be informed about before an action: a provider that receives the thread
    /// for the first time, or a changed price.
    pub(super) fn required_notice(&self, act: &Act) -> Option<String> {
        let (Act::Tell { who, .. } | Act::Again { who }) = act else {
            return None;
        };
        let agent = self.m.get(who)?;
        let price = agent
            .new_price
            .as_ref()
            .map(|p| format!("{}{}.", p[..1].to_uppercase(), &p[1..]));
        let all: Vec<String> = agent
            .new_provider
            .as_deref()
            .map(new_provider_notice)
            .into_iter()
            .chain(price)
            .collect();
        Some(all.join(" ")).filter(|s| !s.is_empty())
    }

    /// Like `available_action`, but without checking whether this `World` supports the action.
    pub(super) fn requested_action(&self, after: bool) -> (EnterAction, String) {
        let line = self.line().trim();
        let who = self.destination().who();
        let agent = who.and_then(|w| self.m.get(w));
        if let Some(rest) = line.strip_prefix('/').filter(|_| picture::is_command(line)) {
            return self.command(rest, agent);
        }
        if line.is_empty() {
            // The message has not been read yet. Pressing Enter again stops the current step
            // instead of waiting for it.
            if let (Some(agent), Destination::Talk(_)) = (agent, self.destination()) {
                if agent.busy() && agent.pending.iter().any(|p| !p.2) && self.world.knows("hurry") {
                    return (
                        EnterAction::Act(Act::Hurry {
                            who: agent.who.clone(),
                        }),
                        "Enter again: stop this step and read it now".into(),
                    );
                }
            }
            let sel = self
                .stack
                .last()
                .and_then(|s| s.sel.clone())
                .filter(|target| !matches!(target, Target::Line(_)));
            return match (sel, agent) {
                (Some(target), _) => {
                    let what = match &target {
                        Target::Talk(w) => format!(
                            "Enter opens {}",
                            self.m.get(w).map_or(w.as_str(), |agent| &agent.name)
                        ),
                        Target::Folder(f) if self.unfolded.contains(f) => "Enter folds them".into(),
                        Target::Folder(_) => "Enter shows them all".into(),
                        Target::Archived if self.show_archived => {
                            "Enter hides archived threads".into()
                        }
                        Target::Archived => "Enter shows archived threads".into(),
                        Target::Code(path, line, end, by) => {
                            view::describe_reference(agent, path, *line, *end, *by)
                        }
                        Target::Link(_, inner) => match &**inner {
                            Target::Code(path, line, end, by) => {
                                view::describe_reference(agent, path, *line, *end, *by)
                            }
                            Target::Talk(w) => format!("Enter opens {w}"),
                            Target::Page(_, file, line, _) => view::opens_page(file, *line),
                            _ => "Enter opens the whole output".into(),
                        },
                        Target::Page(_, file, line, _) => view::opens_page(file, *line),
                        Target::Detail(_) => "Enter opens the output".into(),
                        Target::At(..) | Target::Turn(_) | Target::Line(_) => {
                            "Enter opens it".into()
                        }
                        Target::Set(_) => "Enter edits it".into(),
                        Target::Edit(_) => "Enter open in your editor".into(),
                        Target::McpServer(name) => format!("Enter opens {name}"),
                        Target::Undo => {
                            "Enter restores the files to their state before this change".into()
                        }
                    };
                    (EnterAction::Navigate(target), self.hint_line(&what))
                }
                (None, _) => match self.destination() {
                    Destination::Start { resume: true } => {
                        match view::last_conversation_here(&self.m) {
                            Some(agent) => (
                                EnterAction::Navigate(Target::Talk(agent.who.clone())),
                                self.hint_line(&format!("Enter continues with {}", agent.name)),
                            ),
                            None => (EnterAction::Nothing, self.hint_line("")),
                        }
                    }
                    Destination::Start { resume: false } => (
                        EnterAction::Nothing,
                        self.hint_line(
                            "Type a question to start a new thread · Shift-Tab role · Alt-M model",
                        ),
                    ),
                    Destination::Talk(w) => {
                        let read_only = self
                            .world
                            .role_of(w)
                            .and_then(|name| {
                                self.world.roles().into_iter().find(|r| r.name == name)
                            })
                            .and_then(|r| r.files)
                            == Some(Files::Read);
                        let failed = self
                            .m
                            .get(w)
                            .is_some_and(|a| matches!(a.state, State::Failed | State::Stopped));
                        if read_only && failed {
                            (
                                EnterAction::Nothing,
                                self.hint_line("Shift-Tab allows edits for this thread"),
                            )
                        } else {
                            (EnterAction::Nothing, self.hint_line(""))
                        }
                    }
                    _ => (EnterAction::Nothing, self.hint_line("")),
                },
            };
        }
        if line == "?" {
            return (
                EnterAction::Menu(MenuKind::Help),
                "Enter shows the keys and commands".into(),
            );
        }
        // Input intended for a shell or a pager must not be sent to a model, because that would
        // cost money. Skip the leading-dash heuristic when answering an open question so free-text
        // answers like `-1` or `--flag` are accepted cleanly.
        let answering = agent.is_some_and(|a| a.ask.is_some());
        match line {
            "help" if !answering => {
                return (
                    EnterAction::Nothing,
                    "Not sent. /help shows the keys and commands.".into(),
                )
            }
            "quit" | "exit" if !answering => {
                return (
                    EnterAction::Nothing,
                    "Not sent. To quit: /quit. Work continues.".into(),
                )
            }
            _ if !answering
                && line.len() > 1
                && line.starts_with('-')
                && !line.contains(char::is_whitespace) =>
            {
                return (
                    EnterAction::Nothing,
                    "Not sent, because it looks like an option. /help shows the commands.".into(),
                )
            }
            _ => {}
        }
        let agent = match (agent, who) {
            (Some(agent), _) => agent,
            // A message intended for a deleted thread must not start a new one, because that would
            // cost money.
            (None, Some(gone)) => {
                return (
                    EnterAction::Nothing,
                    format!("Not sent: {gone} no longer exists. /list shows the others."),
                )
            }
            (None, None) => return self.start(line),
        };
        if let Some(question) = &agent.ask {
            if !question.choices.is_empty() && line.bytes().all(|b| b.is_ascii_digit()) {
                let choice_number: usize = line.parse().unwrap_or(0);
                let Some((name, effect)) = choice_number
                    .checked_sub(1)
                    .and_then(|i| question.choices.get(i))
                else {
                    return (
                        EnterAction::Nothing,
                        format!("There is no option {line} here."),
                    );
                };
                // A question can be answered only where it is displayed.
                if !matches!(
                    self.destination(),
                    Destination::Talk(_) | Destination::Question(_)
                ) {
                    return (
                        EnterAction::Nothing,
                        format!(
                            "{} has a question. Open it first, then decide.",
                            agent.short()
                        ),
                    );
                }
                if !self.is_question_visible(agent) {
                    return (
                        EnterAction::Look(agent.who.clone()),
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
                    id: question.id.clone(),
                    pick: Some(choice_number - 1),
                    words: String::new(),
                };
                return (
                    EnterAction::Act(act),
                    format!("Enter answers {choice_number}, {name}: {effect}"),
                );
            }
            let act = Act::Answer {
                id: question.id.clone(),
                pick: None,
                words: line.into(),
            };
            let hint = if accepts_text_answer(question) {
                format!("Enter gives this answer to {}", agent.short())
            } else {
                format!(
                    "Enter sends this to {}. To decide, type a number.",
                    agent.short()
                )
            };
            return (EnterAction::Act(act), hint);
        }
        // If a source line is displayed, the message refers to that line.
        let about = self.about();
        let said = about
            .as_ref()
            .map_or(line.to_string(), |r| format!("{r} {line}"));
        let tell = |after| {
            EnterAction::Act(Act::Tell {
                who: agent.who.clone(),
                text: said.clone(),
                after,
                with: Vec::new(),
            })
        };
        if let Some(r) = about {
            return (
                tell(after && agent.busy()),
                format!("Enter asks this about {r}"),
            );
        }
        if agent.busy() {
            let hint = if after {
                format!("{} gets this when it is done", agent.short())
            } else {
                let tab = if self.file_start(false).is_some() {
                    "Tab completes"
                } else {
                    "Tab: when it is done"
                };
                format!(
                    "Enter: {} gets this before its next step · {tab}",
                    agent.short()
                )
            };
            (tell(after), hint)
        } else if self.file_start(false).is_some() {
            (
                tell(false),
                format!("Enter sends this to {} · Tab completes", agent.short()),
            )
        } else if self
            .pending_files
            .get(&agent.who)
            .is_some_and(|target| target == "edit")
        {
            // The confirmation did not open by itself, because of this draft.
            (
                tell(false),
                "Enter sends this with read access · Shift-Tab reviews edit access".into(),
            )
        } else {
            (
                tell(false),
                format!(
                    "Enter sends this to {}, which continues from there",
                    agent.short()
                ),
            )
        }
    }

    pub(super) fn start(&self, words: &str) -> (EnterAction, String) {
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

    /// The hint line: the action of Enter, threads that need attention, and relevant keys. If
    /// there is not enough space, the least important keys are omitted first.
    pub(super) fn hint_line(&self, first: &str) -> String {
        if let Some(edit) = &self.role_editor.editing {
            let numeric = view::role_numeric_setting(&edit.key);
            let many = self
                .role
                .settings
                .iter()
                .find(|setting| setting.key == edit.key)
                .is_some_and(|setting| setting.many);
            let choose = if numeric {
                "type a number, then Enter · Space/Enter selects a preset"
            } else if many {
                "Space/Enter toggle"
            } else {
                "Space/Enter selects"
            };
            return format!("↑ ↓ choose · {choose} · ← / Esc done");
        }
        if self.role_editor.confirm.is_some() {
            return "Enter saves all changes · Esc goes back".into();
        }
        if self.mcp_confirm.is_some() {
            return "Enter approves · Esc cancels".into();
        }
        if let Some(confirm) = &self.role_switch_confirm {
            return confirm.keys().into();
        }
        const ALWAYS: u8 = 0;
        const HELP: u8 = 1;
        const BACK: u8 = 2;
        const OPEN: u8 = 3;
        const MORE: u8 = 4;
        let mut toolbar: Vec<(u8, String)> = Vec::new();
        if !first.is_empty() {
            toolbar.push((ALWAYS, first.to_string()));
        }
        if self.stack.len() > 1 {
            toolbar.push((
                BACK,
                if self.stack.len() == 2 {
                    "← list".into()
                } else {
                    "← back".to_string()
                },
            ));
        }
        let subagent_view = match self.destination() {
            Destination::Talk(who) | Destination::All(who) | Destination::Turn(who, _)
                if who.contains('/') =>
            {
                Some(who.as_str())
            }
            _ => None,
        };
        if let Some(who) = subagent_view {
            if self
                .sibling_subagents(who)
                .is_some_and(|(_, siblings, _)| siblings.len() > 1)
            {
                toolbar.push((OPEN, "[ ] sibling".into()));
            }
        }
        match self.destination() {
            Destination::Talk(w)
                if self
                    .m
                    .subagents(w)
                    .iter()
                    .any(|subagent| subagent.busy() || subagent.ask.is_some()) =>
            {
                toolbar.push((OPEN, "→ subagents".into()));
                toolbar.push((OPEN, "Ctrl-X background".into()));
                toolbar.push((MORE, "Ctrl-C stop".into()));
            }
            Destination::Talk(w) if self.m.is_busy(w) => {
                toolbar.push((OPEN, "Ctrl-X background".into()));
                toolbar.push((OPEN, "Ctrl-C stop".into()));
            }
            Destination::Talk(w) => {
                if let Some(agent) = self.m.get(w).filter(|agent| !agent.busy()) {
                    if agent.here && matches!(agent.state, State::Failed | State::Stopped) {
                        // If the context was exceeded, retrying without changes would fail again.
                        let way = if agent.too_long {
                            "/omit-output, then /retry continues"
                        } else {
                            "/retry continues"
                        };
                        toolbar.insert(0, (ALWAYS, way.into()));
                    }
                    // Printed output is not interactive. The hint explains how to open its
                    // references.
                    if view::has_openable_references(agent) {
                        toolbar.push((OPEN, "→ choose what to open".into()));
                    }
                    if agent.turns().len() > 4 {
                        toolbar.push((MORE, "Ctrl-T turns".into()));
                    }
                    if !agent.is_subagent() && self.world.knows("role") {
                        toolbar.push((MORE, "Shift-Tab read/edit".into()));
                    }
                }
            }
            Destination::Saw(_, path, ..) if code::read(path).is_some() => {
                toolbar.push((OPEN, "→ the file as it is now".into()))
            }
            Destination::Code(w, path) => {
                let at_line = matches!(
                    self.stack.last().and_then(|s| s.sel.as_ref()),
                    Some(Target::Line(_))
                );
                if let (Some(agent), Some((line_number, _))) =
                    (self.m.get(w), self.marked().filter(|_| at_line))
                {
                    if !view::about_line(agent, path, line_number).is_empty() {
                        toolbar.push((OPEN, "→ where this was mentioned".into()));
                    }
                }
                let marks = self.stack.last().is_some_and(|s| s.mark.is_some());
                toolbar.push((
                    MORE,
                    if marks {
                        "v unmark".into()
                    } else {
                        "v mark from here".into()
                    },
                ));
                toolbar.push((MORE, "e edit".into()));
            }
            _ => {}
        }
        // The available keys differ between pages and conversations, and where typed text goes
        // is not obvious.
        match self.destination() {
            Destination::Desk => {
                toolbar.extend([
                    (OPEN, "n new".to_string()),
                    (MORE, "a archive".into()),
                    (MORE, "r rename".into()),
                    (
                        MORE,
                        if self.desk_here_only {
                            "w all dirs"
                        } else {
                            "w this dir"
                        }
                        .into(),
                    ),
                    (MORE, "/ search".into()),
                    (MORE, "q quit".into()),
                ]);
            }
            Destination::Mcp(args) if args.is_empty() && !self.typing() => {
                toolbar.push((OPEN, "a approve".into()));
                toolbar.push((MORE, "d discover".into()));
                toolbar.push((MORE, "r revoke".into()));
            }
            Destination::Role(..) if !self.typing() => {
                if self.role_editor.editing.is_some() {
                    return "↑ ↓ choose · Space/Enter select or toggle · ← / Esc done".into();
                }
                if matches!(
                    self.stack.last().and_then(|s| s.sel.as_ref()),
                    Some(Target::Set(_))
                ) {
                    toolbar.push((OPEN, "r reset".into()));
                }
                if !self.role_editor.pending.is_empty() {
                    toolbar.push((ALWAYS, "s save".into()));
                }
                if !self.role.project {
                    toolbar.push((MORE, "e edit prompt".into()));
                    toolbar.push((MORE, "E edit JSON".into()));
                }
            }
            _ if self.is_conversation() || self.typing() => {}
            p => {
                let about = matches!(p, Destination::Code(..)) && self.marked().is_some();
                let to = self
                    .about()
                    .filter(|_| about)
                    .map(|r| r.rsplit('/').next().unwrap_or(&r).to_string());
                toolbar.push(to.map_or((OPEN, "i write".into()), |r| {
                    (HELP, format!("i ask about {r}"))
                }));
                toolbar.push((
                    MORE,
                    if self.stack.last().is_some_and(|s| s.search_text.is_some()) {
                        "n N next"
                    } else {
                        "/ search"
                    }
                    .into(),
                ));
            }
        }
        if !matches!(self.destination(), Destination::Desk) {
            let asks = self.asks_from_here();
            if let Some(next) = asks.first() {
                let name = next.rsplit('/').next().unwrap_or(next);
                let more = if asks.len() > 1 {
                    format!(", {} more", asks.len() - 1)
                } else {
                    String::new()
                };
                toolbar.push((ALWAYS, format!("Ctrl-N {name} needs you{more}")));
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
            toolbar.push((ALWAYS, format!("Ctrl-N {name} {how}{more}")));
        } else {
            let bg = self.active_backgrounded();
            if !bg.is_empty() {
                let working = bg.iter().filter(|agent| self.m.is_busy(&agent.who)).count();
                let waiting = bg
                    .iter()
                    .filter(|agent| !self.m.asks_of(&agent.who).is_empty())
                    .count();
                let summary = if bg.len() > 1 {
                    if waiting > 0 {
                        format!("Ctrl-X {} backgrounded ({waiting} needs you)", bg.len())
                    } else if working > 0 {
                        format!("Ctrl-X {} backgrounded ({working} working)", bg.len())
                    } else {
                        format!("Ctrl-X {} backgrounded", bg.len())
                    }
                } else if waiting > 0 {
                    format!("Ctrl-X restore {} ({waiting} needs you)", bg[0].name)
                } else if working > 0 {
                    format!("Ctrl-X restore {} ({working} working)", bg[0].name)
                } else {
                    format!("Ctrl-X restore {}", bg[0].name)
                };
                toolbar.push((OPEN, summary));
            }
        }
        toolbar.push((HELP, "? help".into()));
        let room = self.room().saturating_sub(
            self.as_of()
                .map_or(0, |timestamp| display_width(&timestamp) + 2),
        );
        loop {
            let line = toolbar
                .iter()
                .map(|x| x.1.as_str())
                .collect::<Vec<_>>()
                .join("   ");
            let last = toolbar.iter().map(|x| x.0).max().unwrap_or(ALWAYS);
            // The key for going back is more important than the time.
            let room = if last <= BACK { self.room() } else { room };
            if last == ALWAYS || display_width(&line) <= room {
                return line;
            }
            // Omit one entry at a time, so that no more than necessary are lost.
            if let Some(at) = toolbar.iter().rposition(|x| x.0 == last) {
                toolbar.remove(at);
            }
        }
    }

    /// The age of the displayed data, if it is not updated automatically.
    pub(super) fn as_of(&self) -> Option<String> {
        let no_time = matches!(
            self.destination(),
            Destination::Role(..) | Destination::Costs | Destination::Stats
        ) || matches!(self.destination(), Destination::Mcp(args) if args.is_empty());
        if no_time {
            return None;
        }
        let looked = self
            .destination()
            .who()
            .and_then(|w| self.m.get(w))
            .map_or(self.m.looked, |agent| agent.looked);
        looked.map(|at| format!("last checked {}", view::clock(at, self.m.now)))
    }

    pub(super) fn placeholder(&self) -> String {
        let agent = self.destination().who().and_then(|w| self.m.get(w));
        if let Some(r) = self.about() {
            return format!("Ask about {}", r.rsplit('/').next().unwrap_or(&r));
        }
        match agent {
            None => "What shall we do?".into(),
            Some(agent) => match &agent.ask {
                Some(question) if accepts_text_answer(question) => {
                    "Type a number or a message".into()
                }
                Some(_) => "Choose a number or type a message".into(),
                None => format!("Say something to {}", agent.short()),
            },
        }
    }

    /// Open questions other than the current one, starting with this thread and continuing in
    /// list order.
    pub(super) fn asks_from_here(&self) -> Vec<String> {
        let here = self.destination().who().unwrap_or("");
        let top = here.split('/').next().unwrap_or("");
        let all: Vec<&Agent> = self.m.asks();
        let at = self
            .m
            .agents
            .iter()
            .position(|agent| agent.who == top)
            .unwrap_or(0);
        let list_position = |agent: &Agent| {
            self.m
                .agents
                .iter()
                .position(|x| Some(x.who.as_str()) == agent.who.split('/').next())
                .unwrap_or(0)
        };
        let count = self.m.agents.len().max(1);
        let mut asks: Vec<&&Agent> = all.iter().filter(|agent| agent.who != here).collect();
        asks.sort_by_key(|agent| {
            if top.is_empty() {
                list_position(agent)
            } else {
                (list_position(agent) + count - at) % count
            }
        });
        asks.into_iter().map(|agent| agent.who.clone()).collect()
    }

    pub(super) fn next_ask(&mut self) {
        match self.asks_from_here().first() {
            Some(w) => self.go(Destination::Talk(w.clone())),
            None => {
                if let Some((w, _)) = self
                    .world
                    .ended()
                    .last()
                    .cloned()
                    .filter(|_| self.m.asks().is_empty())
                {
                    return self.go(Destination::Talk(w));
                }
                self.note = Some(if self.m.asks().is_empty() {
                    "Nothing needs your attention.".into()
                } else {
                    "This is the only thread that needs your attention.".into()
                })
            }
        }
    }

    pub(super) fn is_question_visible(&self, agent: &Agent) -> bool {
        !matches!(self.destination(), Destination::Talk(_))
            || self
                .visible_question
                .as_ref()
                .is_some_and(|s| Some(&s.0) == full_question(agent).as_ref())
    }

    /// Track the position of the question as the screen scrolls: `lines` were printed, and `live`
    /// rows are displayed below. Rows that scrolled off the screen do not return when the number of
    /// rows below decreases.
    pub(super) fn track_question_scroll(&mut self, lines: usize, live: usize) {
        let height = self.term.h;
        self.visible_question = self
            .visible_question
            .take()
            .map(|(question, count)| (question, count + lines))
            .filter(|(_, count)| count + live <= height);
    }

    /// Whether part of a question that is longer than the screen has not been displayed yet.
    pub(super) fn has_unread_rows(&self) -> bool {
        let Destination::Question(w) = self.destination() else {
            return false;
        };
        let Some(question) = self.m.get(w).and_then(|agent| agent.ask.as_ref()) else {
            return false;
        };
        let end = 2 + view::ask_rows(question, self.term.w).len();
        self.question_rows_shown
            .get(&format!("{question:?}"))
            .is_none_or(|&seen| seen < end)
    }

    /// The command most similar to a mistyped one, when the difference is at most a third of the
    /// length of what was typed.
    pub(super) fn similar_command(&self, word: &str) -> Option<&'static str> {
        // Pasted text is longer than any command name.
        if word.len() > 20 {
            return None;
        }
        // The names of these commands in similar programs.
        const ELSEWHERE: &[(&str, &str)] = &[
            ("agents", "subagents"),
            ("background", "bg"),
            ("clear", "new"),
            ("compact", "omit-output"),
            ("context", "cost"),
            ("delete", "rm"),
            ("foreground", "fg"),
            ("goose", "pets"),
            ("ls", "list"),
            ("models", "model"),
            ("permissions", "role"),
            ("provider", "model"),
            ("resume", "list"),
            ("rewind", "undo"),
            ("roles", "role"),
            ("sessions", "list"),
            ("status", "list"),
            ("think", "effort"),
            ("threads", "list"),
            ("tokens", "cost"),
            ("unarchive", "archive"),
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
            .filter(|&distance| distance <= word.chars().count() / 3)?;
        let mut fits = verbs.iter().filter(|v| near(v) == least);
        let first = fits.next()?;
        fits.next().is_none().then_some(first.name)
    }

    pub(super) fn command(&self, rest: &str, here: Option<&Agent>) -> (EnterAction, String) {
        let no = |message: &str| (EnterAction::Nothing, message.to_string());
        let (word, args) = rest.split_once(char::is_whitespace).unwrap_or((rest, ""));
        let args = args.trim();
        if let (Ok(output_number), Some(agent)) = (word.parse::<usize>(), here) {
            return match view::detail(agent, output_number) {
                Some(i) => (
                    EnterAction::Show(Destination::Detail(agent.who.clone(), i)),
                    format!("Enter shows the output of number {output_number}"),
                ),
                None => no("There is no output with that number here."),
            };
        }
        if ["honk", "dogs", "frank", "wayne"].contains(&word) && !self.goose.here {
            return no("The pets are hidden. /pets shows them.");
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
        // The name is a verb, but this world does not support it.
        if fits.is_empty() && VERBS.iter().any(|v| v.name.starts_with(word)) {
            return no("That word comes later.");
        }
        let verb = match (fits.iter().find(|v| v.name == word), fits.as_slice()) {
            (Some(_), all) if self.selected_index.is_some() => {
                all[self.selected_command(word, all).min(all.len() - 1)].name
            }
            (Some(v), _) => v.name,
            (None, [one]) => one.name,
            // Use the entry selected in the list, as in every menu.
            (None, [_, ..]) if args.is_empty() => {
                fits[self.selected_command(word, &fits).min(fits.len() - 1)].name
            }
            // Only suggest the command. The user must type or complete it before it runs.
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
                if let Some(current) = here.filter(|_| !args.contains('/')) {
                    let top = current.who.split('/').next().unwrap_or("");
                    if let Some(agent) = self.m.get(&format!("{top}/{args}")) {
                        return Ok(agent);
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
                    Ok(agent) => agent,
                    Err(e) => return e,
                }
            };
        }
        match verb {
            "new" if args.is_empty() => (
                EnterAction::Show(Destination::Start { resume: false }),
                "Enter opens a new thread".into(),
            ),
            "new" => self.start(args),
            "show" => {
                let agent = which!();
                if here.is_some_and(|current| current.who == agent.who) {
                    return (
                        EnterAction::Show(Destination::All(agent.who.clone())),
                        format!("Enter shows {} from the beginning", agent.name),
                    );
                }
                (
                    EnterAction::Navigate(Target::Talk(agent.who.clone())),
                    format!("Enter opens {}", agent.name),
                )
            }
            "subagents" => {
                let agent = which!();
                let top = agent.who.split('/').next().unwrap_or("").to_string();
                if self.m.subagents(&top).is_empty() {
                    return (EnterAction::Nothing, format!("{top} has no subagents."));
                }
                (
                    EnterAction::Show(Destination::Subagents(top.clone())),
                    format!(
                        "Enter shows them: {}",
                        view::plural(self.m.subagents(&top).len().max(1), "subagent")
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
                    .filter(|name| !name.is_empty())
                    .map(str::to_string)
                    .collect();
                let all = self.routes("");
                if let Some(name) = with
                    .iter()
                    .find(|name| !all.iter().any(|r| r.name == **name))
                {
                    if let Some(did) = suggest_route(&all, name) {
                        return no(&format!("No route named {name:?}; did you mean {did:?}?"));
                    }
                    return no(&format!("This role doesn't allow a route named {name:?}."));
                }
                if let Some((name, why)) = all
                    .iter()
                    .filter(|r| with.contains(&r.name))
                    .find_map(|r| Some((&r.name, r.trouble.as_ref()?)))
                {
                    return no(&format!("{name} is not usable: {why}"));
                }
                let first = with.join(" and ");
                let text = words.trim().to_string();
                match here {
                    Some(agent) => (
                        EnterAction::Act(Act::Tell {
                            who: agent.who.clone(),
                            text,
                            after: false,
                            with,
                        }),
                        format!(
                            "Enter asks {first} first, then {} with their findings",
                            agent.short()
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
                Some(agent) => (
                    EnterAction::Act(Act::Tell {
                        who: agent.who.clone(),
                        text: args.into(),
                        after: true,
                        with: Vec::new(),
                    }),
                    match agent.busy() {
                        true => format!("Enter: {} gets this when it is done", agent.short()),
                        false => format!(
                            "Enter sends this to {} now, because it is not working",
                            agent.short()
                        ),
                    },
                ),
                None => no("Open the thread first."),
            },
            "unsend" => match here.and_then(|agent| agent.pending.last()) {
                Some((_, message, _)) => (
                    EnterAction::Unsend,
                    format!(
                        "Enter withdraws: {}",
                        cut(&crate::text::one_line(message), 60)
                    ),
                ),
                None => no("There are no unread messages."),
            },
            "stop" => {
                let agent = which!();
                if !self.m.is_busy(&agent.who) && self.m.asks_of(&agent.who).is_empty() {
                    let how = match agent.state.word() {
                        how @ ("finished" | "failed" | "stopped") => format!("it {how}"),
                        how => how.to_string(),
                    };
                    return (
                        EnterAction::Nothing,
                        format!("{} is not working: {how}.", agent.name),
                    );
                }
                let count = self
                    .m
                    .subagents(&agent.who)
                    .iter()
                    .filter(|w| w.busy() || w.ask.is_some())
                    .count();
                let with = if count > 0 {
                    format!(" and {}", view::plural(count, "subagent"))
                } else {
                    String::new()
                };
                let sent = self.m.total(&agent.who).owed;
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
                    EnterAction::Act(Act::Stop {
                        who: agent.who.clone(),
                    }),
                    format!(
                        "Enter, or Ctrl-C again, stops {}{with}. Completed work is kept.{open}",
                        agent.name
                    ),
                )
            }
            "retry" => {
                let agent = which!();
                if agent.busy() || agent.ask.is_some() {
                    return (
                        EnterAction::Nothing,
                        format!("{} is still running.", agent.name),
                    );
                }
                if !agent.pending.is_empty() {
                    return (
                        EnterAction::Act(Act::Again {
                            who: agent.who.clone(),
                        }),
                        format!(
                            "Enter continues {}, which then reads your message",
                            agent.name
                        ),
                    );
                }
                if agent.here && agent.state == State::Finished {
                    return (
                        EnterAction::Nothing,
                        format!("{} is finished. To continue, send a message.", agent.name),
                    );
                }
                let twice = if agent.resend {
                    ". This repeats the last request, which may already have been billed"
                } else {
                    ""
                };
                (
                    EnterAction::Act(Act::Again {
                        who: agent.who.clone(),
                    }),
                    format!("Enter continues {} where it ended{twice}", agent.name),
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
            "delegate" => (
                EnterAction::Menu(MenuKind::Delegate),
                "Enter shows the delegation styles".into(),
            ),
            "mcp" => {
                let parts: Vec<String> = args.split_whitespace().map(str::to_string).collect();
                let hint = if parts.is_empty() {
                    "Enter opens local MCP server management".into()
                } else {
                    format!("Enter runs /mcp {args}")
                };
                (EnterAction::Show(Destination::Mcp(parts)), hint)
            }
            "tools" => {
                let parts: Vec<String> = args.split_whitespace().map(str::to_string).collect();
                let hint = if parts.is_empty() {
                    "Enter shows optional CLI tools, custom tools, and discovered MCP tools".into()
                } else {
                    format!("Enter runs /tools {args}")
                };
                (EnterAction::Show(Destination::Tools(parts)), hint)
            }
            "cost" if args.is_empty() && self.world.refreshed_at().is_some() => (
                EnterAction::Show(Destination::Costs),
                "Enter shows the usage of all threads by day and model".into(),
            ),
            "stats" => (
                EnterAction::Show(Destination::Stats),
                "Enter shows requests, tokens, cache use and cost by period".into(),
            ),
            "cost" => {
                let agent = which!();
                (
                    EnterAction::Show(Destination::Cost(agent.who.clone())),
                    format!("Enter shows the usage of {}", agent.name),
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
                    Some((row, target)) => {
                        let name = row.get(1).map_or("", |x| x.1.trim());
                        (
                            EnterAction::Navigate(target.clone()),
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
                let agent = which!();
                (
                    EnterAction::Show(Destination::Diff(agent.who.clone())),
                    format!("Enter shows the last change in {}", agent.name),
                )
            }
            "undo" => {
                let agent = which!();
                if self.m.is_busy(&agent.who) {
                    return (
                        EnterAction::Nothing,
                        format!("{} is working. Stop it first.", agent.name),
                    );
                }
                (
                    EnterAction::PreviewUndo(agent.who.clone()),
                    format!("Enter shows what undo would revert in {}", agent.name),
                )
            }
            "omit-output" => {
                let agent = which!();
                if self.m.is_busy(&agent.who) {
                    return (
                        EnterAction::Nothing,
                        format!("{} is working. Stop it first.", agent.name),
                    );
                }
                (
                    EnterAction::Act(Act::Shorten { who: agent.who.clone() }),
                    format!("Enter stops sending images and command output of {}. You can still see them", agent.name),
                )
            }
            "rename" => {
                let target_agent =
                    here.or_else(|| match self.stack.last().and_then(|s| s.sel.as_ref()) {
                        Some(Target::Talk(w)) => self.m.get(w),
                        _ => None,
                    });
                match target_agent {
                    Some(agent) if agent.is_subagent() => {
                        no("A subagent can't be renamed, because its lead refers to it by name.")
                    }
                    _ if args.is_empty() => no("Add the new name: /rename ..."),
                    Some(agent) => {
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
                                who: agent.who.clone(),
                                name: name.clone(),
                            }),
                            format!("Enter renames {} to {name}", agent.name),
                        )
                    }
                    None => no("Select or open a thread first."),
                }
            }
            "fork" => {
                let agent = which!();
                if agent.busy() {
                    return (
                        EnterAction::Nothing,
                        format!("{} is still working.", agent.name),
                    );
                }
                (
                    EnterAction::Menu(MenuKind::Fork(agent.who.clone())),
                    format!("Enter copies {}, completely or up to a message", agent.name),
                )
            }
            "archive" => {
                let agent = which!();
                if agent.is_subagent() {
                    return (
                        EnterAction::Nothing,
                        "A subagent can't be archived separately from its lead.".into(),
                    );
                }
                if agent.away {
                    return (
                        EnterAction::Act(Act::Unarchive {
                            who: agent.who.clone(),
                        }),
                        format!("Enter restores {} to the thread list.", agent.name),
                    );
                }
                if self.m.is_busy(&agent.who) || !self.m.asks_of(&agent.who).is_empty() {
                    return (
                        EnterAction::Nothing,
                        format!("{} is still working or needs your answer.", agent.name),
                    );
                }
                (
                    EnterAction::Act(Act::PutAway {
                        who: agent.who.clone(),
                    }),
                    format!(
                        "Enter removes {} from the list. /search still finds it.",
                        agent.name
                    ),
                )
            }
            "rm" => {
                // Typing the full name serves as confirmation.
                let Some(agent) = self.m.agents.iter().find(|agent| agent.name == args) else {
                    let which = here.map_or("NAME".into(), |agent| agent.name.clone());
                    return (
                        EnterAction::Nothing,
                        format!("To delete it permanently, type its full name: /rm {which}"),
                    );
                };
                if self.m.is_busy(&agent.who) {
                    return (
                        EnterAction::Nothing,
                        format!("{} is still working.", agent.name),
                    );
                }
                (
                    EnterAction::Act(Act::Remove {
                        who: agent.who.clone(),
                    }),
                    format!("Enter permanently deletes {}.", agent.name),
                )
            }
            "copy" => {
                let Some(agent) = here else {
                    return no("Open a thread first.");
                };
                match view::copied(agent, args) {
                    Ok((what, hint)) => (EnterAction::Copy(what), format!("Enter copies {hint}")),
                    Err(e) => (EnterAction::Nothing, e),
                }
            }
            "help" => (
                EnterAction::Menu(MenuKind::Help),
                "Enter shows the keys and commands".into(),
            ),
            "list" => (
                EnterAction::Show(Destination::Desk),
                "Enter goes to the list".into(),
            ),
            "bg" => match here {
                Some(agent) => (
                    EnterAction::Background,
                    format!(
                        "Enter sends {} to the background (work continues; Ctrl-X restores)",
                        agent.name
                    ),
                ),
                None => no("Open a thread first to send it to the background."),
            },
            "fg" => {
                if args.is_empty() {
                    let candidates = self.background_candidates();
                    match candidates.as_slice() {
                        [only] => {
                            let name = self
                                .m
                                .get(&only.0)
                                .map_or(only.0.as_str(), |agent| agent.name.as_str());
                            (
                                EnterAction::Restore(None),
                                format!("Enter restores {name} at its saved position"),
                            )
                        }
                        [_, ..] => (
                            EnterAction::Menu(MenuKind::Background),
                            format!(
                                "Enter opens the switcher for {} background/active threads",
                                candidates.len()
                            ),
                        ),
                        [] => (
                            EnterAction::Restore(None),
                            "Enter restores the last thread".into(),
                        ),
                    }
                } else {
                    let agent = which!();
                    (
                        EnterAction::Restore(Some(agent.who.clone())),
                        format!("Enter restores {} at its saved position", agent.name),
                    )
                }
            }
            "sources" => {
                let agent = which!();
                (
                    EnterAction::Show(Destination::Refs(agent.who.clone())),
                    format!(
                        "Enter shows the sources of {} and whether they have changed",
                        agent.name
                    ),
                )
            }
            "pets" if crate::goose::is_disabled() => no("SKEIN_GOOSE=0 keeps the pets hidden."),
            "pets" => (
                EnterAction::Pets,
                if self.goose.here {
                    "Enter hides Gossamer, Frank and Wayne".into()
                } else {
                    "Enter shows Gossamer, Frank and Wayne, also after a restart".into()
                },
            ),
            "quit" => (EnterAction::Leave, "Enter quits. Work continues.".into()),
            _ => no("This command is only available in the shell."),
        }
    }

    /// The name is taken from the user's message. Generating a title would require an
    /// additional request.
    pub(super) fn new_name(&self, text: &str) -> String {
        let words = picture::without(text);
        let base = slug(
            if words.trim().is_empty() {
                "picture"
            } else {
                &words
            },
            24,
        );
        let taken = |candidate: &str| {
            self.m
                .agents
                .iter()
                .any(|agent| agent.name == candidate || agent.who == candidate)
        };
        if !taken(&base) {
            return base;
        }
        (2..)
            .map(|i| format!("{base}-{i}"))
            .find(|candidate| !taken(candidate))
            .unwrap_or(base)
    }
}

/// A unique route matching a typed shorthand, ignoring case, by prefix or by a token separated by
/// `-`, `/` or `_`.
fn suggest_route(all: &[Choice], name: &str) -> Option<String> {
    let query = name.to_lowercase();
    if query.is_empty() {
        return None;
    }
    let mut matches: Vec<&str> = Vec::new();
    for route in all {
        if route.name == name {
            continue;
        }
        let candidate = route.name.to_lowercase();
        let prefix = candidate.starts_with(&query);
        let token = candidate
            .split(['-', '/', '_'])
            .any(|part| part == query || part.starts_with(&query));
        if prefix || token {
            matches.push(&route.name);
        }
    }
    matches.sort_unstable();
    matches.dedup();
    match matches.as_slice() {
        [only] => Some((*only).to_string()),
        _ => None,
    }
}
