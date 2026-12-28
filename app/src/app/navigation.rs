//! Page stack navigation, data loading, breadcrumb formatting, and citation tracking.

use super::*;

impl App {
    // ---- navigation ----

    pub(super) fn destination(&self) -> &Destination {
        self.stack
            .last()
            .map_or(&Destination::Desk, |frame| &frame.destination)
    }

    /// Refresh the state of threads that don't report changes by themselves.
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
        let before: HashMap<String, Vec<String>> = self
            .printed
            .iter()
            .filter_map(|(who, &n)| {
                Some((
                    who.clone(),
                    self.m
                        .get(who)?
                        .entries
                        .iter()
                        .take(n)
                        .map(|entry| format!("{:?}", entry.1))
                        .collect(),
                ))
            })
            .collect();
        self.events = self.world.events();
        self.refresh();
        for (who, old) in before {
            let same = self.m.get(&who).map_or(0, |agent| {
                agent
                    .entries
                    .iter()
                    .zip(&old)
                    .take_while(|(new, old)| format!("{:?}", new.1) == **old)
                    .count()
            });
            self.printed.insert(who, same);
        }
    }

    /// Load the pages cited by the answers of a thread that are not available yet. Pages that can't be loaded
    /// are ignored.
    pub(super) fn load_cited_pages(&mut self, who: &str) -> Result<(), String> {
        let Some(agent) = self.m.get(who) else {
            return Ok(());
        };
        let (named, count) = (view::cited_pages(agent), agent.entries.len());
        self.source_pages_for = (who.to_string(), count);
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
    pub(super) fn load_page(&mut self, destination: &Destination) -> bool {
        if self.world.refreshed_at().is_none() {
            return true;
        }
        if matches!(destination, Destination::Desk | Destination::Start) {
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
            // The content never changes, so an open page doesn't have to be loaded again.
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
            Destination::Role(who, name) => match self
                .world
                .role_page(name, self.folder_of(who.as_deref()).as_deref())
            {
                Ok(page) => self.role = page,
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
            // These pages show details of the page from which they were opened, so they use its data.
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

    /// The directory of a thread. `None`: the current one, also for threads without file access, because a
    /// copy works there.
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
        self.goose.dogs = None;
        if destination == Destination::Desk
            && matches!(
                self.destination(),
                Destination::Talk(_) | Destination::Start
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
        // Return to an open conversation or list, and keep its scroll position. Any other page is opened
        // again, so that "back" retraces every step.
        let returns = matches!(
            destination,
            Destination::Desk | Destination::Start | Destination::Talk(_)
        );
        let open = self
            .stack
            .iter()
            .rposition(|frame| frame.destination == destination);
        if let Some(i) = open.filter(|i| returns || i + 1 == self.stack.len()) {
            self.stack.truncate(i + 1);
        } else {
            // From a subagent, it is possible to go back to its lead.
            if matches!(&destination, Destination::Start)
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
            if let Some(frame) = self.stack.last_mut() {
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
    }

    /// In the list, select the thread from which the user came, like going up in a file manager. Ctrl-N finds
    /// threads that need attention.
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
                    from.filter(|p| matches!(p, Destination::Talk(_) | Destination::Start));
                self.select_previous_thread();
            }
            // The window size may have changed.
            self.show_selected();
            // A different thread is now the open one, or the page shows data that is stored only once.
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
                Destination::Start => "new thread".into(),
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
                // Open the result of a subagent as a page, so that its references can be followed immediately.
                // The conversation of any other thread is opened to continue it.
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
            Target::Folder(f) => match self.unfolded.iter().position(|x| *x == f) {
                Some(i) => drop(self.unfolded.remove(i)),
                None => self.unfolded.push(f),
            },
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
                    // Moving between turns doesn't add to the navigation history.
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
            Target::Set(key) => self.choose(MenuKind::Setting(key), ""),
            Target::Edit(file) => {
                if let Destination::Role(_, name) = self.destination().clone() {
                    self.write_role(name, file);
                }
            }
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
    /// `go` sees the pushed frame at the top of `self.stack` and reuses it after loading and scrolling.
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

    /// The file was modified while it is open. If the user is still at the referenced position, it moves with
    /// the text. A note above the file reports this.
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
        // Don't change a range that the user marked.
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
            Destination::Talk(_) | Destination::Start => return None,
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
                    // Its permissions and model differ from those of the lead.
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
            ),
            Destination::Subagents(who) => {
                view::subagents(&self.m, lookup_agent(who)?, width, self.term.h)
            }
            Destination::Question(who) => view::question(lookup_agent(who)?, width),
            Destination::All(who) => view::all(&self.m, lookup_agent(who)?, width),
            Destination::Detail(who, detail_index) => {
                view::detail_page(lookup_agent(who)?, *detail_index, width)
            }
            Destination::Cost(who) => view::cost_page(&self.m, lookup_agent(who)?, width),
            Destination::Costs => view::costs(&self.costs, width),
            Destination::Stats => view::stats(&self.stats, &self.m, width),
            Destination::Role(_, name) => view::role(
                name,
                &self.role,
                self.stack.last().and_then(|frame| frame.sel.as_ref()),
                width,
            ),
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
        })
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
}
