//! Page stack navigation, data loading, breadcrumb formatting, and citation tracking.

use super::*;

impl App {
    // ---- navigation ----

    pub(super) fn destination(&self) -> &Destination {
        self.stack
            .last()
            .map_or(&Destination::Desk, |frame| &frame.destination)
    }

    /// Refresh the state of threads that do not report changes by themselves.
    pub(super) fn update_state(&mut self, who: Option<&str>) {
        let got = match who {
            Some(who) => self.world.need(who, true),
            None => self.world.refresh_threads(),
        };
        if let Err(error) = got {
            self.note = Some(error);
        }
        self.changed();
    }

    /// Printed entries remain valid as long as they are unchanged.
    pub(super) fn changed(&mut self) {
        let printed: Vec<(String, usize)> = self
            .printed
            .iter()
            .map(|(who, &n)| (who.clone(), n))
            .collect();
        self.events = self.world.events();
        let next = Model::build(&*self.world, &self.events, now());
        for (who, n) in printed {
            if let Some(same) = unchanged(self.m.get(&who), next.get(&who), n) {
                self.printed.insert(who, same);
            }
        }
        self.install_model(next);
    }

    /// Load the pages cited by the answers of a thread that are not available yet. Pages that
    /// cannot be loaded are ignored.
    pub(super) fn load_cited_pages(&mut self, who: &str) -> Result<(), String> {
        let Some(agent) = self.m.get(who) else {
            return Ok(());
        };
        let (named, count) = (view::cited_pages(agent), agent.entries.len());
        self.source_pages_for = (who.to_string(), count);
        load_missing_cited_pages(&*self.world, &mut self.source_pages, named)
    }

    /// Load the content of a page. Returns `false` and displays a note if it is not available.
    pub(super) fn load_page(&mut self, destination: &Destination) -> bool {
        if !matches!(destination, Destination::Mcp(args) if args.is_empty()) {
            self.mcp_confirm = None;
        }
        self.role_switch_confirm = None;
        if self.world.refreshed_at().is_none() {
            return true;
        }
        if matches!(destination, Destination::Desk | Destination::Start { .. }) {
            self.world.leave();
        }
        match destination {
            Destination::Costs => match self.world.costs() {
                Ok(costs) => self.costs = costs,
                Err(error) => {
                    self.note = Some(error);
                    return false;
                }
            },
            Destination::Stats => match self.world.stats() {
                Ok(stats) => self.stats = stats,
                Err(error) => {
                    self.note = Some(error);
                    return false;
                }
            },
            Destination::Diff(who) => match self
                .world
                .need(who, false)
                .and_then(|_| self.world.diff(who))
            {
                Ok(diff) => {
                    self.changed();
                    self.diff = (diff, self.m.get(who).map_or(0, view::undone));
                }
                Err(error) => {
                    self.note = Some(error);
                    return false;
                }
            },
            // The content never changes, so an open page does not have to be loaded again.
            Destination::Page(..) if self.destination() == destination => {}
            Destination::Page(who, file, line, end) => match self.world.page(who, file) {
                Ok(None) => {
                    self.note = Some(format!("{who} has no page named {file}"));
                    return false;
                }
                Ok(Some((what, text))) => {
                    let turn = if let Destination::Turn(_, turn) = self.destination() {
                        Some(*turn)
                    } else {
                        None
                    };
                    let near = self.destination().who().and_then(|who| self.m.get(who));
                    let near = near.map(|agent| {
                        (
                            agent,
                            view::answer_citing_page(agent, turn, who, file).unwrap_or_default(),
                        )
                    });
                    // Stashed for `go` to take when constructing the pushed `Frame`.
                    self.next_web_page = view::Read::of(&what, &text, (*line, *end), near);
                }
                Err(error) => {
                    self.note = Some(error);
                    return false;
                }
            },
            Destination::Role(who, name) => {
                let folder = self.folder_of(who.as_deref());
                let loaded = match who {
                    Some(w) => self
                        .world
                        .thread_page(name, w, folder.as_deref())
                        .map(|page| (page, self.world.fact(w).map(|f| f.records))),
                    None => self
                        .world
                        .role_page(name, folder.as_deref())
                        .map(|page| (page, None)),
                };
                match loaded {
                    Ok((page, after)) => {
                        self.role = page;
                        let target = (who.clone(), name.clone());
                        if self.role_editor.target.as_ref() != Some(&target) {
                            self.role_editor = RoleEditorState {
                                target: Some(target),
                                thread_after: after,
                                ..RoleEditorState::default()
                            };
                        } else {
                            self.role_editor.thread_after = after;
                        }
                    }
                    Err(error) => {
                        self.note = Some(error);
                        return false;
                    }
                }
            }
            Destination::Mcp(args) if args.is_empty() => match self.world.mcp_page() {
                Ok(page) => self.mcp = page,
                Err(error) => {
                    self.note = Some(error);
                    return false;
                }
            },
            Destination::Mcp(args) => match self.world.mcp_text(args) {
                Ok(text) => self.info_page = ("MCP servers".into(), text),
                Err(error) => {
                    self.note = Some(error);
                    return false;
                }
            },
            Destination::Tools(args) => match self.world.tools_text(args) {
                Ok(text) => self.info_page = ("Tools".into(), text),
                Err(error) => {
                    self.note = Some(error);
                    return false;
                }
            },
            // Reuse a recent result.
            Destination::Desk
                if self
                    .world
                    .refreshed_at()
                    .is_some_and(|time| now() < time + 1000) => {}
            Destination::Desk => self.update_state(None),
            Destination::Refs(who) => {
                self.update_state(Some(who));
                if let Err(error) = self.load_cited_pages(who) {
                    self.note = Some(error);
                    return false;
                }
            }
            Destination::Talk(who)
            | Destination::Subagents(who)
            | Destination::All(who)
            | Destination::Turns(who)
            | Destination::Cost(who) => self.update_state(Some(who)),
            // These pages show details of the page from which they were opened, so they use
            // its data.
            _ => {
                if let Some(who) = destination.who() {
                    if let Err(error) = self.world.need(who, false) {
                        self.note = Some(error);
                        return false;
                    }
                    self.changed();
                }
            }
        }
        destination
            .who()
            .is_none_or(|who| self.m.get(who).is_some())
    }

    /// The directory of a thread. `None`: the current one, also for threads without file access,
    /// because a copy works there.
    pub(super) fn folder_of(&self, who: Option<&str>) -> Option<String> {
        self.m
            .get(who?)
            .filter(|agent| !agent.is_blind())?
            .folder
            .clone()
    }

    pub(super) fn need_roles(&mut self) -> Result<(), String> {
        let folder = self.folder_of(self.destination().who());
        self.world.need_roles(folder.as_deref())
    }

    /// Resolve paths relative to the directory of the open conversation.
    pub(super) fn use_thread_folder(&self) {
        let folder = self
            .destination()
            .who()
            .and_then(|who| self.m.get(who))
            .and_then(|agent| agent.folder.as_deref());
        code::set_base_folder(folder);
        code::begin();
    }

    pub(super) fn go(&mut self, destination: Destination) {
        self.remember_current_view();
        self.goose.dogs = None;
        if destination == Destination::Desk
            && matches!(
                self.destination(),
                Destination::Talk(_) | Destination::Start { .. }
            )
            && !self.stack.is_empty()
        {
            self.previous_destination = Some(self.destination().clone());
        }
        if matches!(destination, Destination::Refs(_)) {
            // The name may now belong to a different thread.
            self.source_pages.clear();
        }
        if !self.load_page(&destination) {
            return;
        }
        let who = destination.who().unwrap_or("").to_string();
        if !self.drafts.contains_key(&who) {
            let text = self.world.draft(&who);
            let mut editor = Editor::default();
            editor.set(&text);
            self.drafts.insert(who.clone(), editor);
            self.saved_drafts.insert(who, (text, false));
        }
        self.forward.clear();
        // Return to an open conversation or list, and keep its scroll position. Any other page is
        // opened again, so that "back" retraces every step.
        let returns = matches!(
            destination,
            Destination::Desk | Destination::Start { .. } | Destination::Talk(_)
        );
        let open = self
            .stack
            .iter()
            .rposition(|frame| frame.destination == destination);
        if let Some(i) = open.filter(|i| returns || i + 1 == self.stack.len()) {
            self.stack.truncate(i + 1);
        } else {
            // From a subagent, it is possible to go back to its lead.
            if matches!(&destination, Destination::Start { .. })
                || matches!(&destination, Destination::Talk(who) if !who.contains('/'))
            {
                self.stack.truncate(1);
            }
            self.stack.push(Frame {
                destination: destination.clone(),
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
        if destination == Destination::Desk {
            self.select_previous_thread();
        }
        self.restore_saved_view();
        self.use_thread_folder();
        // Put the cited line in the middle of the page.
        if let (Destination::Page(..), height) = (&destination, self.body_height()) {
            let width = self.term.w;
            if let Some(frame) = self.stack.last_mut() {
                let at = view::read_page(&frame.web_page, width).1;
                frame.scroll = at.saturating_sub(height / 3);
            }
        }
        if let (Destination::Code(..), Some(page)) = (&destination, self.page()) {
            let height = self.body_height();
            // Below the fixed rows, which would otherwise cover it.
            let above = self.fixed_rows(height).max(height / 3);
            if let Some(frame) = self.stack.last_mut().filter(|frame| frame.scroll == 0) {
                let at = page
                    .iter()
                    .position(|l| l.to.is_some() && l.to == frame.sel)
                    .unwrap_or(0);
                frame.scroll = at.saturating_sub(above);
            }
        }
        if let Destination::Talk(who) = &destination {
            if self.m.get(who).is_some_and(|agent| agent.last > agent.seen) {
                let _ = self.act(Act::Seen { who: who.clone() });
            }
        }
        if !matches!(self.destination(), Destination::Role(..)) {
            self.clear_role_editor();
        }
    }

    /// In the list, select the thread from which the user came, like going up in a file manager.
    /// Ctrl-N finds threads that need attention.
    pub(super) fn select_previous_thread(&mut self) {
        let who = self
            .previous_destination
            .as_ref()
            .and_then(|p| p.who())
            .and_then(|who| who.split('/').next());
        let Some(target) = who.map(|name| Target::Talk(name.into())) else {
            return;
        };
        if self.page().is_some_and(|p| {
            Self::selectable_entries(&p)
                .iter()
                .any(|(_, x)| **x == target)
        }) {
            if let Some(frame) = self.stack.last_mut() {
                frame.sel = Some(target);
            }
            self.show_selected();
        }
    }

    pub(super) fn back(&mut self) {
        if let Destination::Role(_, name) = self.destination().clone() {
            if self.role_editor.confirm.is_some() {
                self.role_editor.confirm = None;
                self.note = Some("Not saved. Your changes are still pending.".into());
                return;
            }
            if !self.role_editor.pending.is_empty() {
                if !self.role_editor.discard_warned {
                    self.role_editor.discard_warned = true;
                    self.note = Some(format!(
                        "Unsaved edits in role {name}. Press s to save, or ← again to discard."
                    ));
                    return;
                }
                self.clear_role_editor();
            }
        }
        self.remember_current_view();
        if self.stack.len() > 1 {
            // Updates that arrived while it was open have been seen.
            if let Destination::Talk(who) = self.destination().clone() {
                if self.m.get(&who).is_some_and(|agent| agent.is_new()) {
                    let _ = self.act(Act::Seen { who });
                }
            }
            let left = self.stack.pop();
            let from = left.as_ref().map(|frame| frame.destination.clone());
            self.forward.extend(left);
            let left = from.as_ref().and_then(|p| p.who().map(str::to_string));
            let here = self.destination().clone();
            if here == Destination::Desk {
                self.previous_destination =
                    from.filter(|p| matches!(p, Destination::Talk(_) | Destination::Start { .. }));
                self.select_previous_thread();
            }
            // The window size may have changed.
            self.show_selected();
            // A different thread is now the open one, or the page shows data that is stored
            // only once.
            if here == Destination::Desk
                || matches!(
                    here,
                    Destination::Role(..) | Destination::Diff(_) | Destination::Refs(_)
                )
                || (here.who().is_some() && here.who() != left.as_deref())
            {
                self.load_page(&here);
                self.use_thread_folder();
            }
            if !matches!(self.destination(), Destination::Role(..)) {
                self.clear_role_editor();
            }
        }
    }

    /// Open the page that was last left with "back".
    pub(super) fn go_forward(&mut self) {
        let Some(frame) = self.forward.pop() else {
            self.note = Some("There is no next page.".into());
            return;
        };
        let thread_exists = frame
            .destination
            .who()
            .is_none_or(|who| self.m.get(who).is_some());
        if !thread_exists || !self.load_page(&frame.destination) {
            self.forward.clear();
            self.note
                .get_or_insert("The next page is no longer available.".into());
            return;
        }
        if let (Destination::Desk, Some(from)) =
            (self.destination().clone(), frame.destination.who())
        {
            self.previous_destination = Some(Destination::Talk(from.to_string()));
        }
        self.stack.push(frame);
        self.use_thread_folder();
        self.show_selected();
        if !matches!(self.destination(), Destination::Role(..)) {
            self.clear_role_editor();
        }
    }

    /// The open pages, from the list to the current one.
    pub(super) fn breadcrumb(&self) -> String {
        let last = |path: &str| path.rsplit('/').next().unwrap_or(path).to_string();
        let mut out: Vec<String> = Vec::new();
        let mut thread = None;
        for frame in &self.stack {
            // Name the thread if the previous page belongs to a different one, or to none.
            let who = frame.destination.who();
            if who.is_some()
                && who != thread
                && !matches!(
                    frame.destination,
                    Destination::Talk(_) | Destination::Question(_)
                )
            {
                out.extend(who.map(last));
            }
            thread = who;
            let line = match frame.sel {
                Some(Target::Line(n) | Target::Link(n, _)) => format!(":{n}"),
                _ => String::new(),
            };
            out.push(match &frame.destination {
                Destination::Desk => "threads".into(),
                Destination::Start { .. } => "new thread".into(),
                Destination::Talk(who) | Destination::Question(who) => last(who),
                Destination::Code(_, path) => format!("{}{line}", last(path)),
                Destination::Saw(_, path, from, ..) => format!("{}:{from} as read", last(path)),
                Destination::Page(_, file, ..) => last(file),
                Destination::Turns(_) => "turns".into(),
                Destination::Lines(_, path, n) => format!("mentions of {}:{n}", last(path)),
                Destination::Turn(..) => "turn".into(),
                Destination::Subagents(_) => "subagents".into(),
                Destination::All(_) => "whole thread".into(),
                Destination::Detail(..) => "output".into(),
                Destination::Cost(_) | Destination::Costs => "cost".into(),
                Destination::Stats => "statistics".into(),
                Destination::Diff(_) => "last change".into(),
                Destination::Refs(_) => "sources".into(),
                Destination::Role(_, name) => format!("role {name}"),
                Destination::Mcp(_) => "mcp".into(),
                Destination::Tools(_) => "tools".into(),
            });
        }
        out.iter()
            .map(|label| clean(label))
            .collect::<Vec<_>>()
            .join(" › ")
    }

    pub(super) fn follow(&mut self, target: Target) {
        match target {
            Target::Talk(who) => {
                // Open the result of a subagent as a page, so that its references can be followed
                // immediately. The conversation of any other thread is opened to continue it.
                let last_turn = if who.contains('/') {
                    self.load_page(&Destination::Talk(who.clone()));
                    self.m
                        .get(&who)
                        .filter(|agent| !agent.busy() && agent.ask.is_none())
                        .and_then(|agent| agent.turns().last().copied())
                } else {
                    None
                };
                self.go(match last_turn {
                    Some(turn) => Destination::Turn(who, turn),
                    None => Destination::Talk(who),
                });
            }
            Target::Folder(f) => {
                match self.unfolded.iter().position(|x| *x == f) {
                    Some(i) => drop(self.unfolded.remove(i)),
                    None => self.unfolded.push(f),
                }
                self.session_dirty = true;
                self.persist_session();
            }
            Target::Archived => {
                self.show_archived = !self.show_archived;
            }
            Target::Detail(i) => {
                if let Some(who) = self.destination().who().map(str::to_string) {
                    self.go(Destination::Detail(who, i));
                }
            }
            Target::Link(_, target) => self.follow(*target),
            Target::At(who, i, words) => {
                self.go(Destination::Turn(who, i));
                self.go_to_match(words);
            }
            Target::Turn(i) => {
                if let Some(who) = self.destination().who().map(str::to_string) {
                    // Moving between turns does not add to the navigation history.
                    if matches!(self.destination(), Destination::Turn(..)) {
                        self.stack.pop();
                    }
                    self.go(Destination::Turn(who, i));
                }
            }
            Target::Code(path, line, end, by) => {
                // If a file is opened without context, use the most recent conversation about it.
                let last = || view::last_conversation_here(&self.m);
                let Some(who) = self
                    .destination()
                    .who()
                    .map(str::to_string)
                    .or_else(|| last().map(|agent| agent.who.clone()))
                else {
                    self.note = Some("There is no thread for this directory yet.".into());
                    return;
                };
                let cited = by.map(|by| (line, end, by));
                let known = cited.and_then(|c| self.cite(&who, &path, c));
                match (&known, known.as_ref().and_then(|c| c.now())) {
                    // Mark the lines only if all of them were shown.
                    (Some(c), Some((from, to))) => {
                        let mark = (to > from && c.seen.len() == end - line + 1).then_some(to);
                        self.open_file(who, path, from, mark, cited);
                    }
                    (Some(c), None)
                        if matches!(
                            c.status,
                            CitationStatus::Changed
                                | CitationStatus::Absent
                                | CitationStatus::Closed
                        ) || code::read(&path).is_none() =>
                    {
                        self.go(Destination::Saw(who, path, line, end, by.unwrap_or(0)))
                    }
                    // Only the line number is known.
                    (Some(_), None) => self.open_file(who, path, line, None, cited),
                    (None, _) => self.open_file(who, path, line, (end > line).then_some(end), None),
                }
            }
            Target::Page(who, file, line, end) => self.go(Destination::Page(who, file, line, end)),
            Target::Line(_) => {}
            Target::Set(key) => self.begin_role_edit(&key),
            Target::Edit(file) => {
                if let Destination::Role(_, name) = self.destination().clone() {
                    self.write_role(name, file);
                }
            }
            Target::McpServer(name) => self.mcp_activate_server(&name),
            Target::Undo => {
                let (Destination::Diff(who), Some(change)) =
                    (self.destination().clone(), self.diff.0.undoable.clone())
                else {
                    return;
                };
                let name = self
                    .m
                    .get(&who)
                    .map_or(who.clone(), |agent| agent.name.clone());
                if self.act(Act::Undo { who, change }).is_some() {
                    self.back();
                    self.note = Some(format!("The last change in {name} was undone."));
                }
            }
        }
    }

    /// Go to the row that contains the search text, and select the closest reference after it.
    pub(super) fn go_to_match(&mut self, words: String) {
        if !matches!(self.destination(), Destination::Turn(..)) {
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
        let height = self.body_height();
        let near = Self::selectable_entries(&page)
            .into_iter()
            .find(|(i, _)| (at..at + height / 2).contains(i))
            .map(|x| x.1.clone());
        self.settle_selection();
        if let Some(frame) = self.stack.last_mut() {
            frame.scroll = at.saturating_sub(height / 3);
            frame.sel = near.or(frame.sel.take());
            frame.search_text = Some(words);
            frame.current_match_row = Some(at);
        }
    }

    /// Pre-populate a `Frame` with line selection, mark and citation metadata before calling `go`.
    /// `go` sees the pushed frame at the top of `self.stack` and reuses it after loading
    /// and scrolling.
    pub(super) fn open_file(
        &mut self,
        who: String,
        path: String,
        line: usize,
        mark: Option<usize>,
        cited: Option<(usize, usize, usize)>,
    ) {
        let destination = Destination::Code(who, path);
        self.stack.push(Frame {
            destination: destination.clone(),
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
        self.go(destination);
    }

    /// The file was modified while it is open. If the user is still at the referenced position, it
    /// moves with the text. A note above the file reports this.
    pub(super) fn follow_moved_citation(&mut self) {
        let Some((to, end)) = self.cited().and_then(|c| c.now()) else {
            return;
        };
        let Some(frame) = self.stack.last_mut() else {
            return;
        };
        let Some((from, mark)) = frame
            .initial_selection
            .filter(|selection| selection.0 != to)
        else {
            return;
        };
        let new = mark.map(|_| end);
        frame.initial_selection = Some((to, new));
        // Do not change a range that the user marked.
        if frame.sel == Some(Target::Line(from)) && frame.mark == mark {
            frame.sel = Some(Target::Line(to));
            frame.mark = new;
            frame.scroll = (frame.scroll + to).saturating_sub(from);
        }
    }

    pub(super) fn cite(
        &self,
        who: &str,
        path: &str,
        (line, end, by): (usize, usize, usize),
    ) -> Option<view::Cite> {
        Some(view::cite(self.m.get(who)?, path, line, end, by))
    }

    /// The status of the reference that opened the displayed file, based on its current content.
    pub(super) fn cited(&self) -> Option<view::Cite> {
        let frame = self.stack.last()?;
        let Destination::Code(who, path) = &frame.destination else {
            return None;
        };
        self.cite(who, path, frame.cited?)
    }

    pub(super) fn page(&self) -> Option<Page> {
        let width = self.term.w;
        let lookup_agent = |who: &str| self.m.get(who);
        Some(match self.destination() {
            Destination::Talk(_) | Destination::Start { .. } => return None,
            // The file was deleted while it was open.
            Destination::Code(who, path)
                if self.stack.last().is_some_and(|frame| frame.cited.is_some())
                    && code::read(path).is_none() =>
            {
                let (line, end, by) = self.stack.last()?.cited?;
                view::lines_shown_to_model(
                    lookup_agent(who)?,
                    path,
                    line,
                    end,
                    by,
                    self.m.now,
                    width,
                )
            }
            Destination::Code(who, path) => view::source(
                lookup_agent(who)?,
                path,
                self.marked().filter(|m| m.0 != m.1),
                self.cited().as_ref(),
                self.m.now,
                width,
            ),
            Destination::Saw(who, path, line, end, by) => view::lines_shown_to_model(
                lookup_agent(who)?,
                path,
                *line,
                *end,
                *by,
                self.m.now,
                width,
            ),
            Destination::Turns(who) => view::turns(lookup_agent(who)?, self.m.now, width, None),
            Destination::Lines(who, path, line_number) => view::turns(
                lookup_agent(who)?,
                self.m.now,
                width,
                Some((path, *line_number)),
            ),
            Destination::Turn(who, turn_index) => {
                let agent = lookup_agent(who)?;
                let turn = view::one_turn(agent, *turn_index, width);
                match agent.is_subagent() {
                    // A subagent's permissions and model differ from those of its lead.
                    true => [view::subagent_head(&self.m, agent, width), turn].concat(),
                    false => turn,
                }
            }
            Destination::Desk => view::desk(
                &self.m,
                width,
                self.term.h,
                self.goose.here,
                &self.unfolded,
                self.stack.last().and_then(|frame| frame.sel.as_ref()),
                view::DeskOptions {
                    show_archived: self.show_archived,
                    here_only: self.desk_here_only,
                },
            ),
            Destination::Subagents(who) => view::subagents(
                &self.m,
                lookup_agent(who)?,
                width,
                self.term.h,
                self.goose.here,
            ),
            Destination::Question(who) => view::question(lookup_agent(who)?, width),
            Destination::All(who) => view::all(&self.m, lookup_agent(who)?, width),
            Destination::Detail(who, detail_index) => {
                view::detail_page(lookup_agent(who)?, *detail_index, width)
            }
            Destination::Cost(who) => view::cost_page(&self.m, lookup_agent(who)?, width),
            Destination::Costs => view::costs(&self.costs, width),
            Destination::Stats => view::stats(&self.stats, &self.m, width),
            Destination::Role(who, name) => {
                let editing = self
                    .role_editor
                    .editing
                    .as_ref()
                    .map(|edit| view::RoleEditing {
                        key: &edit.key,
                        cursor: edit.cursor,
                        typed: &edit.typed,
                        note: edit.note.as_deref(),
                    });
                view::role(
                    who.as_deref().unwrap_or(name),
                    &self.role,
                    self.stack.last().and_then(|frame| frame.sel.as_ref()),
                    width,
                    &self.role_editor.pending,
                    editing,
                )
            }
            Destination::Page(..) => view::read_page(&self.stack.last()?.web_page, width).0,
            Destination::Diff(who) => view::diff(
                lookup_agent(who)?,
                &self.diff.0,
                view::undone(lookup_agent(who)?) > self.diff.1,
                width,
            ),
            Destination::Refs(who) => view::refs_in_app(
                lookup_agent(who)?,
                self.m.now,
                width,
                Some(&self.source_pages),
            ),
            Destination::Mcp(args) if args.is_empty() => {
                let selected = self.stack.last().and_then(|frame| frame.sel.as_ref());
                view::mcp_page(&self.mcp, selected, width)
            }
            Destination::Mcp(_) | Destination::Tools(_) => {
                view::info_page(&self.info_page.0, &self.info_page.1, width)
            }
        })
    }

    /// The subagents of the lead of `who`, in the same order as the subagent list, and
    /// `who`'s position.
    pub(super) fn sibling_subagents(&self, who: &str) -> Option<(String, Vec<String>, usize)> {
        if !who.contains('/') {
            return None;
        }
        let lead = who.split('/').next()?;
        let agent = self.m.get(lead)?;
        let order: Vec<&str> = view::steps_of(agent)
            .map(|step| step.name.as_str())
            .collect();
        let mut all = self.m.subagents(lead);
        all.sort_by_key(|candidate| order.iter().position(|name| *name == candidate.short()));
        let siblings: Vec<String> = all.iter().map(|candidate| candidate.who.clone()).collect();
        let pos = siblings.iter().position(|sibling| sibling == who)?;
        Some((lead.to_string(), siblings, pos))
    }

    /// Switch to the previous or next sibling subagent, replacing the current sibling page.
    pub(super) fn cycle_subagent(&mut self, step: isize) -> bool {
        let (all_page, who) = match self.destination() {
            Destination::All(who) if who.contains('/') => (true, who.clone()),
            Destination::Talk(who) if who.contains('/') => (false, who.clone()),
            Destination::Turn(who, _) if who.contains('/') => (false, who.clone()),
            _ => return false,
        };
        let Some((_lead, siblings, pos)) = self.sibling_subagents(&who) else {
            return false;
        };
        if siblings.len() <= 1 {
            self.note = Some("This lead has no other subagents.".into());
            return true;
        }
        let next_idx = (pos as isize + step).rem_euclid(siblings.len() as isize) as usize;
        let next_who = siblings[next_idx].clone();
        let next_short = next_who.rsplit('/').next().unwrap_or(&next_who).to_string();
        self.note = Some(format!(
            "Subagent {} of {}: {}",
            next_idx + 1,
            siblings.len(),
            next_short
        ));
        // Replace the current sibling frame, so that going back returns to the parent page.
        self.stack.pop();
        if all_page {
            self.go(Destination::All(next_who));
        } else {
            self.follow(Target::Talk(next_who));
        }
        true
    }

    // ---- input line ----

    /// The current or marked lines of the file.
    pub(super) fn marked(&self) -> Option<(usize, usize)> {
        let frame = self.stack.last()?;
        let at = match (&frame.sel, &frame.destination) {
            // A selected name also refers to its line.
            (Some(Target::Line(at) | Target::Link(at, _)), Destination::Code(..)) => *at,
            _ => return None,
        };
        let other = frame.mark.unwrap_or(at);
        Some((at.min(other), at.max(other)))
    }

    /// The source location to which typed text refers, if a file is displayed.
    pub(super) fn about(&self) -> Option<String> {
        let Destination::Code(_, path) = self.destination() else {
            return None;
        };
        let (from, to) = self.marked()?;
        Some(if from == to {
            format!("{path}:{from}")
        } else {
            format!("{path}:{from}-{to}")
        })
    }

    pub(super) fn draft_key(&self) -> String {
        self.destination().who().unwrap_or("").to_string()
    }

    pub(super) fn editor(&mut self) -> &mut Editor {
        let key = self.draft_key();
        self.drafts.entry(key).or_default()
    }

    /// The content of the input line, if it has focus.
    pub(super) fn line(&self) -> &str {
        if !self.typing() {
            return "";
        }
        self.drafts
            .get(&self.draft_key())
            .map_or("", |editor| &editor.text)
    }

    pub(super) fn verbs(&self) -> Vec<&'static Verb> {
        VERBS.iter().filter(|v| self.world.knows(v.name)).collect()
    }

    // ---- background/restore & persistent session views ----

    /// Persist the current session state (backgrounded stack, unfolded folders,
    /// per-view positions).
    pub(super) fn persist_session(&self) {
        if !self.session_dirty && self.backgrounded.is_empty() && self.unfolded.is_empty() {
            return;
        }
        let state = SessionState {
            backgrounded: self.backgrounded.clone(),
            unfolded: self.unfolded.clone(),
            views: self.saved_views.clone(),
        };
        let _ = self.world.save_session(&state);
    }

    /// Record the active frame's reading position, selection, and mark so switching threads or
    /// restarting restores them accurately.
    pub(super) fn remember_current_view(&mut self) {
        let Some(frame) = self.stack.last() else {
            return;
        };
        let Some(key) = destination_key(&frame.destination) else {
            return;
        };
        let selection = frame.sel.as_ref().and_then(encode_target);
        self.saved_views.insert(
            key,
            SavedView {
                scroll: frame.scroll,
                selection,
                mark: frame.mark,
                page: None,
            },
        );
        // For any thread-scoped page, also record which sub-page was last active in that thread so
        // `Ctrl-X` / `/fg` returns to the exact view.
        if let Some(who) = frame.destination.who() {
            if let Some(page_code) = encode_thread_page(&frame.destination) {
                let entry = self.saved_views.entry(who.to_string()).or_default();
                entry.page = Some(page_code);
            }
        }
    }

    /// Restore saved scroll, selection, and mark for the newly opened top frame. Nothing is
    /// restored when an explicit initial line or citation selection was set (for example when
    /// opening a cited line), or when the frame already has a selection or a nonzero scroll.
    pub(super) fn restore_saved_view(&mut self) {
        let Some(frame) = self.stack.last_mut() else {
            return;
        };
        if frame.initial_selection.is_some() || frame.sel.is_some() || frame.scroll > 0 {
            return;
        }
        let Some(key) = destination_key(&frame.destination) else {
            return;
        };
        let Some(saved) = self.saved_views.get(&key).cloned() else {
            return;
        };
        frame.scroll = saved.scroll;
        frame.mark = saved.mark;
        if let Some(encoded) = saved.selection {
            frame.sel = decode_target(&encoded);
        }
    }

    /// Background the active thread: save its draft, selection, reading position, and sub-page,
    /// keep following its active work without polling, and return to the start screen ready for a
    /// new task.
    pub(super) fn background_current(&mut self) {
        let Some(who) = self.destination().who().map(str::to_string) else {
            self.restore_or_choose_background();
            return;
        };
        self.remember_current_view();
        self.keep_drafts();
        self.backgrounded.retain(|name| name != &who);
        self.backgrounded.push(who.clone());
        let label = self
            .m
            .get(&who)
            .map_or(who.clone(), |agent| agent.name.clone());
        self.session_dirty = true;
        self.persist_session();
        self.go(Destination::Start { resume: false });
        let bg_count = self.background_candidates().len();
        self.note = Some(if bg_count > 1 {
            format!("Backgrounded {label} ({bg_count} in background). Ctrl-X switches.")
        } else {
            format!("Backgrounded {label}. Ctrl-X or /fg restores it.")
        });
    }

    /// Restore directly if a single explicitly backgrounded thread exists, or open the switcher
    /// menu when two or more backgrounded/active threads are available to restore.
    pub(super) fn restore_or_choose_background(&mut self) {
        self.backgrounded.retain(|name| self.m.get(name).is_some());
        let bg = self.active_backgrounded();
        if bg.len() == 1 {
            let who = bg[0].who.clone();
            self.restore_background(Some(&who));
            return;
        }
        let candidates = self.background_candidates();
        if candidates.len() > 1 {
            self.choose(MenuKind::Background, "");
            return;
        }
        if let Some((who, _)) = candidates.first() {
            let who = who.clone();
            self.restore_background(Some(&who));
        } else {
            self.restore_background(None);
        }
    }

    /// Backgrounded threads (most recent first) followed by other concurrently active threads and
    /// active subagents of backgrounded threads, excluding the currently open thread.
    pub(super) fn background_candidates(&self) -> Vec<(String, &'static str)> {
        let here = self.destination().who();
        let mut out: Vec<(String, &'static str)> = Vec::new();
        let mut seen: HashSet<String> = HashSet::new();
        for name in self.backgrounded.iter().rev() {
            if here == Some(name.as_str()) {
                continue;
            }
            if let Some(agent) = self.m.get(name) {
                if seen.insert(agent.who.clone()) {
                    out.push((agent.who.clone(), "Backgrounded"));
                }
                for sub in self.m.subagents(&agent.who) {
                    if here != Some(sub.who.as_str())
                        && (sub.busy() || sub.ask.is_some() || sub.state == State::Failed)
                        && seen.insert(sub.who.clone())
                    {
                        out.push((sub.who.clone(), "Active subagents"));
                    }
                }
            }
        }
        for agent in self.m.assignments() {
            if here == Some(agent.who.as_str()) {
                continue;
            }
            let active = self.m.is_busy(&agent.who) || !self.m.asks_of(&agent.who).is_empty();
            if active && seen.insert(agent.who.clone()) {
                out.push((agent.who.clone(), "Working in background"));
            }
        }
        out
    }

    /// Restore the most recently backgrounded thread (or a specifically named one) at its exact
    /// saved sub-page, selection, reading position, and draft.
    pub(super) fn restore_background(&mut self, requested: Option<&str>) {
        // Prune threads that no longer exist.
        self.backgrounded.retain(|name| self.m.get(name).is_some());
        let target = match requested {
            Some(name) => match self.m.find(name) {
                Ok(agent) => Some(agent.who.clone()),
                Err(error) => {
                    self.note = Some(error.into());
                    return;
                }
            },
            None => self
                .backgrounded
                .pop()
                .or_else(|| view::last_conversation_here(&self.m).map(|agent| agent.who.clone())),
        };
        let Some(who) = target else {
            self.note = Some(
                "No backgrounded thread to restore. Press Ctrl-X inside a thread to background it."
                    .into(),
            );
            return;
        };
        self.backgrounded.retain(|name| name != &who);
        let saved_page_code = self
            .saved_views
            .get(&who)
            .and_then(|view| view.page.clone());
        self.session_dirty = true;
        self.persist_session();
        // Open `Talk(who)` first so `use_thread_folder()` activates the restored thread's directory
        // before `decode_thread_page` checks any saved relative source-file path.
        self.go(Destination::Talk(who.clone()));
        if let Some(code) = saved_page_code.as_deref() {
            if let Some(dest) = decode_thread_page(&who, code) {
                // Positions that an earlier version saved may refer to a different entry.
                let is_valid = self.m.get(&who).is_some_and(|agent| match dest {
                    Destination::Talk(_) => false,
                    Destination::Turn(_, turn) => agent.turns().contains(&turn),
                    Destination::Detail(_, idx) => view::DetailIndex::of(agent).no(idx).is_some(),
                    _ => true,
                });
                if is_valid {
                    self.go(dest);
                }
            }
        }
    }

    /// Active backgrounded threads (excluding the currently viewed thread).
    pub(super) fn active_backgrounded(&self) -> Vec<&Agent> {
        let here = self.destination().who();
        let mut out = Vec::new();
        for name in self.backgrounded.iter().rev() {
            if here == Some(name.as_str()) {
                continue;
            }
            if let Some(agent) = self.m.get(name) {
                out.push(agent);
            }
        }
        out
    }
}

/// The number of printed entries that are still unchanged. Only entries that were already printed
/// are compared, so appended entries do not affect the count. `None` if the thread was not in the
/// previous model.
fn unchanged(old: Option<&Agent>, new: Option<&Agent>, printed: usize) -> Option<usize> {
    let old = old?;
    // Stop counting at the first entry that changed; that entry and every later one are printed
    // again.
    Some(new.map_or(0, |new| {
        old.entries
            .iter()
            .take(printed)
            .zip(&new.entries)
            .take_while(|((_, old), (_, new))| old == new)
            .count()
    }))
}

/// Fetch all missing cited pages in one batch. If there are more than 60 pages, the rest are
/// reported as not loaded by the page.
fn load_missing_cited_pages(
    world: &dyn World,
    pages: &mut view::Pages,
    named: Vec<(String, String)>,
) -> Result<(), String> {
    let mut missing = Vec::new();
    for (who, file) in named.into_iter().take(60) {
        let key = (who, file);
        // A page never changes, but a missing one may become available.
        if pages.get(&key).is_some_and(Option::is_some) {
            continue;
        }
        if missing.contains(&key) {
            continue;
        }
        pages.remove(&key);
        missing.push(key);
    }
    if missing.is_empty() {
        return Ok(());
    }
    let loaded = world.pages(&missing)?;
    if loaded.len() != missing.len() {
        return Err(format!(
            "loaded {} pages for {} requested",
            loaded.len(),
            missing.len()
        ));
    }
    for (key, page) in missing.into_iter().zip(loaded) {
        let text = page.map(|(_, text)| view::SearchableText::of(&text));
        pages.insert(key, text);
    }
    Ok(())
}

pub(super) fn view_key_matches(key: &str, who: &str) -> bool {
    key == who || key.starts_with(&format!("{who}:")) || key.starts_with(&format!("{who}/"))
}

fn destination_key(destination: &Destination) -> Option<String> {
    match destination {
        Destination::All(who) => Some(format!("{who}:all")),
        Destination::Turns(who) => Some(format!("{who}:turns")),
        Destination::Turn(who, turn) => Some(format!("{who}:turn:{turn}")),
        Destination::Detail(who, idx) => Some(format!("{who}:detail:{idx}")),
        Destination::Code(who, path) => Some(format!("{who}:code:{path}")),
        Destination::Subagents(who) => Some(format!("{who}:subagents")),
        Destination::Cost(who) => Some(format!("{who}:cost")),
        Destination::Diff(who) => Some(format!("{who}:diff")),
        Destination::Refs(who) => Some(format!("{who}:refs")),
        Destination::Talk(who) => Some(format!("{who}:talk")),
        _ => None,
    }
}

fn encode_thread_page(destination: &Destination) -> Option<String> {
    match destination {
        Destination::Talk(_) => Some("talk".into()),
        Destination::All(_) => Some("all".into()),
        Destination::Turns(_) => Some("turns".into()),
        Destination::Turn(_, turn) => Some(format!("turn:{turn}")),
        Destination::Detail(_, idx) => Some(format!("detail:{idx}")),
        Destination::Code(_, path) => Some(format!("code:{path}")),
        Destination::Subagents(_) => Some("subagents".into()),
        Destination::Cost(_) => Some("cost".into()),
        Destination::Diff(_) => Some("diff".into()),
        Destination::Refs(_) => Some("refs".into()),
        _ => None,
    }
}

fn decode_thread_page(who: &str, code: &str) -> Option<Destination> {
    if code == "talk" {
        return Some(Destination::Talk(who.to_string()));
    }
    if code == "all" {
        return Some(Destination::All(who.to_string()));
    }
    if code == "turns" {
        return Some(Destination::Turns(who.to_string()));
    }
    if code == "subagents" {
        return Some(Destination::Subagents(who.to_string()));
    }
    if code == "cost" {
        return Some(Destination::Cost(who.to_string()));
    }
    if code == "diff" {
        return Some(Destination::Diff(who.to_string()));
    }
    if code == "refs" {
        return Some(Destination::Refs(who.to_string()));
    }
    if let Some(turn) = code.strip_prefix("turn:").and_then(|n| n.parse().ok()) {
        return Some(Destination::Turn(who.to_string(), turn));
    }
    if let Some(idx) = code.strip_prefix("detail:").and_then(|n| n.parse().ok()) {
        return Some(Destination::Detail(who.to_string(), idx));
    }
    if let Some(path) = code.strip_prefix("code:") {
        if crate::code::read(path).is_some() {
            return Some(Destination::Code(who.to_string(), path.to_string()));
        }
    }
    None
}

fn encode_target(target: &Target) -> Option<String> {
    match target {
        Target::Talk(w) => Some(format!("talk:{w}")),
        Target::Folder(f) => Some(format!("folder:{f}")),
        Target::Detail(i) => Some(format!("detail:{i}")),
        Target::Line(n) => Some(format!("line:{n}")),
        Target::Turn(i) => Some(format!("turn:{i}")),
        _ => None,
    }
}

fn decode_target(encoded: &str) -> Option<Target> {
    if let Some(w) = encoded.strip_prefix("talk:") {
        return Some(Target::Talk(w.to_string()));
    }
    if let Some(f) = encoded.strip_prefix("folder:") {
        return Some(Target::Folder(f.to_string()));
    }
    if let Some(i) = encoded.strip_prefix("detail:").and_then(|n| n.parse().ok()) {
        return Some(Target::Detail(i));
    }
    if let Some(n) = encoded.strip_prefix("line:").and_then(|n| n.parse().ok()) {
        return Some(Target::Line(n));
    }
    if let Some(i) = encoded.strip_prefix("turn:").and_then(|n| n.parse().ok()) {
        return Some(Target::Turn(i));
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::event::{Ev, How, PerformedAct};
    use std::cell::{Cell, RefCell};
    use std::collections::HashMap;

    struct PageWorld {
        answers: HashMap<(String, String), Option<(String, String)>>,
        page_calls: Cell<usize>,
        batch_calls: RefCell<Vec<Vec<(String, String)>>>,
    }

    impl World for PageWorld {
        fn events(&self) -> Vec<Event> {
            Vec::new()
        }

        fn act(&mut self, _: Act) -> Result<PerformedAct, String> {
            Err("not supported here".into())
        }

        fn page(&self, who: &str, file: &str) -> Result<Option<(String, String)>, String> {
            self.page_calls.set(self.page_calls.get() + 1);
            Ok(self
                .answers
                .get(&(who.to_string(), file.to_string()))
                .cloned()
                .flatten())
        }

        fn pages(
            &self,
            requests: &[(String, String)],
        ) -> Result<Vec<Option<(String, String)>>, String> {
            self.batch_calls.borrow_mut().push(requests.to_vec());
            Ok(requests
                .iter()
                .map(|key| self.answers.get(key).cloned().flatten())
                .collect())
        }
    }

    #[test]
    fn cited_pages_are_fetched_in_one_batch_in_order() {
        let page = |title: &str, text: &str| Some((title.to_string(), text.to_string()));
        let world = PageWorld {
            answers: [
                (
                    ("t/w".to_string(), "1.txt".to_string()),
                    page("One", "Alpha"),
                ),
                (("t/w".to_string(), "2.txt".to_string()), None),
                (
                    ("t/w".to_string(), "3.txt".to_string()),
                    page("Three", "Gamma"),
                ),
            ]
            .into_iter()
            .collect(),
            page_calls: Cell::new(0),
            batch_calls: RefCell::new(Vec::new()),
        };
        let mut pages: view::Pages = [
            (
                ("t/w".to_string(), "0.txt".to_string()),
                Some(view::SearchableText::of("already loaded")),
            ),
            (
                ("t/w".to_string(), "1.txt".to_string()),
                Some(view::SearchableText::of("also loaded")),
            ),
        ]
        .into_iter()
        .collect();
        let named = vec![
            ("t/w".to_string(), "0.txt".to_string()),
            ("t/w".to_string(), "1.txt".to_string()),
            ("t/w".to_string(), "2.txt".to_string()),
            ("t/w".to_string(), "3.txt".to_string()),
        ];
        load_missing_cited_pages(&world, &mut pages, named).unwrap();
        assert_eq!(
            world.page_calls.get(),
            0,
            "the sequential page method must not be called"
        );
        let calls = world.batch_calls.borrow();
        assert_eq!(calls.len(), 1, "all missing pages are fetched in one call");
        assert_eq!(
            calls[0],
            vec![
                ("t/w".to_string(), "2.txt".to_string()),
                ("t/w".to_string(), "3.txt".to_string()),
            ]
        );
        assert!(pages
            .get(&("t/w".into(), "0.txt".into()))
            .is_some_and(Option::is_some));
        assert!(pages
            .get(&("t/w".into(), "1.txt".into()))
            .is_some_and(Option::is_some));
        assert!(pages
            .get(&("t/w".into(), "2.txt".into()))
            .is_some_and(Option::is_none));
        assert!(pages
            .get(&("t/w".into(), "3.txt".into()))
            .is_some_and(Option::is_some));
    }

    struct ModelWorld {
        events: Vec<Event>,
        actions: Vec<PerformedAct>,
    }

    impl World for ModelWorld {
        fn events(&self) -> Vec<Event> {
            self.events.clone()
        }

        fn act(&mut self, _: Act) -> Result<PerformedAct, String> {
            Err("not supported here".into())
        }

        fn actions(&self) -> &[PerformedAct] {
            &self.actions
        }
    }

    fn open_ev() -> Ev {
        Ev::Open {
            title: "Talk".into(),
            role: "look".into(),
            route: "m".into(),
            reach: String::new(),
            blind: false,
            files: crate::event::Files::Read,
            lead: false,
            timed: true,
        }
    }

    fn tool(verb: &str, arg: &str, out: &str) -> Vec<Ev> {
        let id = format!("{verb} {arg}");
        vec![
            Ev::Tool {
                id: id.clone(),
                verb: verb.into(),
                arg: arg.into(),
            },
            Ev::ToolEnd {
                id,
                end: "ok".into(),
                how: How::Done,
                out: vec![out.into()],
                cut: 0,
                ms: 1,
                used: None,
            },
        ]
    }

    fn model(events: Vec<Ev>, actions: Vec<PerformedAct>) -> Model {
        let events = events
            .into_iter()
            .enumerate()
            .map(|(i, ev)| Event {
                at: i as Ms,
                who: "t".into(),
                ev,
            })
            .collect();
        let world = ModelWorld { events, actions };
        Model::build(&world, &world.events, 1000)
    }

    fn history(first: &str, second: &str, last: &str) -> Vec<Ev> {
        let mut events = vec![open_ev(), Ev::Turn];
        events.extend(tool("ran", "echo a", first));
        events.extend(tool("ran", "echo b", second));
        events.push(Ev::Text(last.into()));
        events
    }

    #[test]
    fn unchanged_compares_printed_entries_structurally() {
        let old = model(history("one", "two", "done"), Vec::new());
        let same = model(history("one", "two", "done"), Vec::new());
        let agent = old.get("t").unwrap();
        let len = agent.entries.len();
        assert_eq!(len, 4);
        assert_eq!(
            unchanged(Some(agent), same.get("t"), len),
            Some(len),
            "rebuilt but equal entries stay printed"
        );
        // Appended entries are not part of the printed prefix.
        let mut appended = history("one", "two", "done");
        appended.push(Ev::Text("more".into()));
        let appended = model(appended, Vec::new());
        assert_eq!(unchanged(Some(agent), appended.get("t"), len), Some(len));
        assert_eq!(appended.get("t").unwrap().entries.len(), len + 1);
        // A changed entry ends the unchanged prefix.
        let changed = model(history("one", "TWO", "done"), Vec::new());
        assert_eq!(
            unchanged(Some(agent), changed.get("t"), len),
            Some(2),
            "entries after the changed one are printed again"
        );
        // An entry replaced by another kind also counts as changed.
        let mut replaced = vec![open_ev(), Ev::Turn];
        replaced.extend(tool("ran", "echo a", "one"));
        replaced.push(Ev::Text("replaced".into()));
        replaced.push(Ev::Text("done".into()));
        let replaced = model(replaced, Vec::new());
        assert_eq!(unchanged(Some(agent), replaced.get("t"), len), Some(2));
        // Renaming the thread does not change its entries.
        let renamed = model(
            history("one", "two", "done"),
            vec![PerformedAct {
                at: 1,
                id: "rename".into(),
                act: Act::Name {
                    who: "t".into(),
                    name: "renamed".into(),
                },
            }],
        );
        assert_eq!(renamed.get("t").unwrap().name, "renamed");
        assert_eq!(unchanged(Some(agent), renamed.get("t"), len), Some(len));
        // Stopping closes an open step in place, so the printed prefix ends before it.
        let mut open = vec![open_ev(), Ev::Turn];
        open.push(Ev::Tool {
            id: "run".into(),
            verb: "ran".into(),
            arg: "sleep 10".into(),
        });
        let before = model(open.clone(), Vec::new());
        open.push(Ev::Stopped {
            by_user: true,
            why: "stopped by the user".into(),
        });
        let after = model(open, Vec::new());
        let before = before.get("t").unwrap();
        assert_eq!(before.entries.len(), 2);
        assert_eq!(
            unchanged(Some(before), after.get("t"), 2),
            Some(1),
            "the closed step and later entries are printed again"
        );
        // A missing thread starts over, while a thread absent from the old model is left alone.
        assert_eq!(unchanged(Some(agent), None, len), Some(0));
        assert_eq!(unchanged(None, Some(agent), len), None);
    }
}
