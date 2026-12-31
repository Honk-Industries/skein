//! Keyboard dispatch, vertical movement, selection, scroll anchoring, and Enter/Tab handling.

use super::*;

impl App {
    // ---- keyboard ----

    pub(super) fn key(&mut self, key: Key) -> Result<bool, String> {
        self.follow_moved_citation();
        let had_note = self.note.take().is_some();
        if self.page_search.is_some() {
            self.search_key(key);
            return Ok(false);
        }
        if !self.menus.is_empty() {
            return self.menu_key(key);
        }
        if self.role_switch_confirm.is_some() {
            if !matches!(key, Key::Text(_) | Key::Paste(_)) {
                self.role_switch_key(key);
                return Ok(false);
            }
            // Text belongs to the draft. Closing the confirmation also ensures that a later Enter
            // sends the draft and does not consent to anything.
            self.role_switch_confirm = None;
            let done = self.any_key(key, had_note);
            self.note =
                Some("Nothing was changed. Press Shift-Tab or use /role to ask again.".into());
            return done;
        }
        // On pages, letter keys navigate. Only keys with the same meaning everywhere are
        // handled below.
        if !self.typing() {
            if let Some(leaves) = self.page_key(&key)? {
                return Ok(leaves);
            }
        }
        let was_command = picture::is_command(self.line());
        let was_typing = self.typing();
        let done = matches!(key, Key::Enter);
        let leaves = self.any_key(key, had_note)?;
        // After a command, the page regains focus. The draft is preserved.
        if done && was_typing && self.line().is_empty() && was_command {
            self.focus_page();
        }
        // For these commands, the argument is typed in the menu.
        for (command, what) in [
            ("/model ", MenuKind::Model),
            ("/effort ", MenuKind::Effort),
            ("/delegate ", MenuKind::Delegate),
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

    pub(super) fn any_key(&mut self, key: Key, had_note: bool) -> Result<bool, String> {
        // If there is a list below the input line, these keys move its selection. Otherwise, they
        // navigate the input history, as in a shell.
        let lists = self.has_command_list();
        let key = match key {
            Key::Ctrl('p') => Key::Up,
            Key::Ctrl('n')
                if lists
                    || self
                        .drafts
                        .get(&self.draft_key())
                        .is_some_and(|editor| editor.history_index > 0) =>
            {
                Key::Down
            }
            key => key,
        };
        if !matches!(
            key,
            Key::Up | Key::Down | Key::Enter | Key::Tab | Key::Ctrl('n' | 'p')
        ) {
            self.selected_index = None;
            self.selected_result = None;
        }
        // The command was inserted by Ctrl-C. If the user continues typing, it is replaced.
        if std::mem::take(&mut self.inserted_by_ctrl_c)
            && matches!(&key, Key::Text(text) | Key::Paste(text) if !text.starts_with(' '))
        {
            *self.editor() = Editor::default();
        }
        let empty = self.line().is_empty();
        match key {
            // As in a pager.
            Key::Text(text)
                if text == " "
                    && empty
                    && matches!(self.destination(), Destination::Question(_)) =>
            {
                self.scroll(self.term.h as isize * 2 / 3)
            }
            Key::Text(text) if text == "?" && empty => self.choose(MenuKind::Help, ""),
            Key::Text(text)
                if empty
                    && matches!(self.destination(), Destination::Talk(_))
                    && self
                        .destination()
                        .who()
                        .is_some_and(|who| who.contains('/'))
                    && (text == "[" || text == "]") =>
            {
                self.cycle_subagent(if text == "[" { -1 } else { 1 });
            }
            Key::Text(text) => self.editor().insert(&text),
            Key::Paste(text) => self.editor().insert(&text),
            Key::NewLine => self.editor().insert("\n"),
            // The line is already empty, so return focus to the page.
            Key::Backspace if empty => self.focus_page(),
            Key::Backspace => {
                let editor = self.editor();
                let from = editor.prev();
                let to = editor.at;
                editor.delete(from, to);
            }
            Key::Delete => {
                let editor = self.editor();
                let (from, to) = (editor.at, editor.next());
                editor.delete(from, to);
            }
            Key::Left | Key::WordLeft if empty => self.back(),
            Key::WordRight if empty => self.go_forward(),
            Key::Right if empty => self.open_selected(),
            Key::Ctrl('n') => self.next_ask(),
            Key::Ctrl('f') => self.focus_input("/search "),
            Key::Ctrl('r') => self.choose(MenuKind::Past, ""),
            Key::Ctrl('t') => match self
                .destination()
                .who()
                .map(|who| who.split('/').next().unwrap_or(who).to_string())
            {
                Some(who) => self.go(Destination::Turns(who)),
                None => self.note = Some("Open a thread first.".into()),
            },
            Key::Ctrl('o') => {
                let who = self.destination().who().map(str::to_string);
                let last = who.and_then(|who| self.m.get(&who)).and_then(|agent| {
                    view::last_detail(agent)
                        .map(|index| Destination::Detail(agent.who.clone(), index))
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
                    let who = self.destination().who().map(str::to_string);
                    self.update_state(who.as_deref());
                }
                self.term.resized();
            }
            Key::Ctrl('z') => {
                self.term.suspend();
                self.visible_question = None;
            }
            Key::Ctrl('g') => self.open_in_editor(),
            Key::Ctrl('x') => {
                if self.destination().who().is_some() {
                    self.background_current();
                } else {
                    self.restore_or_choose_background();
                }
            }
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
                    let who = self.destination().who().map(str::to_string);
                    match who.filter(|who| self.m.is_busy(who) || !self.m.asks_of(who).is_empty()) {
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
                let editor = self.editor();
                editor.delete(editor.at, editor.next());
            }
            Key::Esc if picture::is_command(self.line()) => *self.editor() = Editor::default(),
            // The text is preserved. Only the focus returns to the page.
            Key::Esc if self.stack.last().is_some_and(|frame| frame.typing) => self.focus_page(),
            Key::Esc if had_note => {}
            // In a conversation, Escape closes open lists and menus, but never the conversation.
            Key::Esc if self.is_conversation() => {
                let stops = self
                    .destination()
                    .who()
                    .is_some_and(|who| self.m.is_busy(who));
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
            // Earlier output is in the terminal's scrollback, and the complete conversation is
            // available as a page. Many laptops have no Page Up key. On pages, Ctrl-B scrolls
            // up too.
            Key::PageUp | Key::Ctrl('b')
                if matches!(self.destination(), Destination::Talk(_))
                    && (empty || key == Key::PageUp) =>
            {
                if let Some(who) = self.destination().who().map(str::to_string) {
                    self.go(Destination::All(who));
                    self.settle_selection();
                    self.scroll(isize::MAX / 2);
                    self.scroll(-(self.term.h as isize * 2 / 3));
                }
            }
            Key::PageUp => self.scroll(-(self.term.h as isize * 2 / 3)),
            Key::PageDown => self.scroll(self.term.h as isize * 2 / 3),
            Key::Tab => self.tab()?,
            Key::BackTab => self.cycle_role(),
            Key::Enter if !picture::is_command(self.line()) && self.trailing_backslash() => {
                let editor = self.editor();
                let at = editor.at;
                editor.delete(at - 1, at);
                editor.insert("\n");
            }
            Key::Enter => return self.enter(false),
            Key::Alt('m') => self.choose(MenuKind::Model, ""),
            Key::Alt('e') => self.choose(MenuKind::Effort, ""),
            Key::Alt('r') => self.choose(MenuKind::Role, ""),
            Key::Ctrl(_) | Key::Alt(_) => {}
        }
        Ok(false)
    }

    /// Open the selected entry, or the page behind the current one.
    pub(super) fn open_selected(&mut self) {
        match (
            self.destination().clone(),
            self.stack.last().and_then(|frame| frame.sel.clone()),
        ) {
            (Destination::Talk(who), _)
                if self
                    .m
                    .subagents(&who)
                    .iter()
                    .any(|agent| agent.busy() || agent.ask.is_some()) =>
            {
                self.go(Destination::Subagents(who))
            }
            (Destination::Talk(who), _) => {
                if let Some(index) = self.m.get(&who).and_then(|a| a.turns().last().copied()) {
                    self.go(Destination::Turn(who, index));
                }
            }
            (Destination::Saw(who, path, line, end, by), _) => {
                if code::read(&path).is_some() {
                    self.open_file(who, path, line, None, Some((line, end, by)));
                }
            }
            (Destination::Code(who, path), Some(Target::Line(number))) => {
                if self
                    .m
                    .get(&who)
                    .is_some_and(|a| !view::about_line(a, &path, number).is_empty())
                {
                    self.go(Destination::Lines(who, path, number));
                } else {
                    self.note = Some(format!(
                        "Line {number} has not been mentioned yet. You can ask about it."
                    ));
                }
            }
            (Destination::Start { resume: true }, _) => {
                if let Some(who) = view::last_conversation_here(&self.m).map(|a| a.who.clone()) {
                    self.go(Destination::Talk(who));
                }
            }
            (Destination::Start { resume: false }, _) => {}
            (_, None | Some(Target::Line(_))) => {}
            // Navigating must not cause an action.
            (_, Some(Target::Undo)) => {
                self.note = Some("Press Enter to undo it. → only opens pages.".into())
            }
            (_, Some(target)) => self.follow(target),
        }
    }

    pub(super) fn move_vertically(&mut self, by: isize) {
        if let Some((.., fits)) = self.at_file_palette() {
            let last = fits.len().min(6).saturating_sub(1);
            self.selected_index = Some(
                self.selected_index
                    .unwrap_or(0)
                    .saturating_add_signed(by)
                    .min(last),
            );
            return;
        }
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
            let to = self.chosen(&found).map_or(0, |index| {
                index
                    .saturating_add_signed(by)
                    .min(found.len().saturating_sub(1))
            });
            self.selected_result = found.into_iter().nth(to).map(|x| x.1);
            return;
        }
        if self.line().contains('\n') {
            let editor = self.editor();
            let start = editor.line_start();
            let col = display_width(&editor.text[start..editor.at]);
            let to = if by < 0 {
                start.checked_sub(1).map(|end| {
                    (
                        editor.text[..end].rfind('\n').map_or(0, |index| index + 1),
                        end,
                    )
                })
            } else {
                let end = editor.line_end();
                (end < editor.text.len()).then(|| {
                    (
                        end + 1,
                        editor.text[end + 1..]
                            .find('\n')
                            .map_or(editor.text.len(), |index| end + 1 + index),
                    )
                })
            };
            if let Some((from, end)) = to {
                let mut width = 0;
                let mut offset = 0;
                for (grapheme, grapheme_width) in clusters(&editor.text[from..end]) {
                    width += grapheme_width;
                    if width > col {
                        break;
                    }
                    offset += grapheme.len();
                }
                editor.at = from + offset;
            }
            return;
        }
        if !matches!(
            self.destination(),
            Destination::Talk(_) | Destination::Start { .. }
        ) {
            self.select(by);
            return;
        }
        let mut past = self.input_history();
        // An edited history entry becomes a new draft.
        let editor = self.editor().clone();
        if editor.history_index > 0
            && past
                .len()
                .checked_sub(editor.history_index)
                .and_then(|index| past.get(index))
                != Some(&editor.text)
        {
            self.save_replaced_text();
            past = self.input_history();
        }
        let editor = self.editor();
        let back = editor
            .history_index
            .saturating_add_signed(-by)
            .min(past.len());
        if editor.history_index == 0 && back > 0 {
            editor.saved_text = std::mem::take(&mut editor.text);
        }
        if back != editor.history_index {
            let text = if back == 0 {
                std::mem::take(&mut editor.saved_text)
            } else {
                past[past.len() - back].clone()
            };
            editor.set(&text);
            editor.history_index = back;
        }
    }

    /// Everything on a page that can be selected, in reading order.
    pub(super) fn selectable_entries(page: &Page) -> Vec<(usize, &Target)> {
        let mut out = Vec::new();
        for (index, l) in page.iter().enumerate() {
            out.extend(
                l.to.iter()
                    .filter(|_| !l.tail)
                    .map(|target| (index, target)),
            );
            out.extend(l.links.iter().map(|(_, target)| (index, target)));
        }
        out
    }

    /// Select the next entry. If there is none nearby, scroll by one line.
    pub(super) fn select(&mut self, by: isize) {
        let Some(page) = self.page() else { return };
        let heads = Self::selectable_entries(&page);
        let height = self.body_height();
        let reading = matches!(
            self.destination(),
            Destination::Turn(..) | Destination::Detail(..)
        );
        let Some(frame) = self.stack.last_mut() else {
            return;
        };
        let at = heads
            .iter()
            .position(|(_, target)| Some(*target) == frame.sel.as_ref());
        let to = match at {
            Some(index) => index
                .checked_add_signed(by)
                .filter(|&index| index < heads.len()),
            None => (!heads.is_empty()).then_some(0),
        };
        // In text, scroll by lines and select an entry only once it is visible.
        let near = to.filter(|&index| {
            !reading
                || (heads[index].0 + 1 >= frame.scroll && heads[index].0 < frame.scroll + height)
        });
        match near {
            Some(index) => {
                frame.sel = Some(heads[index].1.clone());
                if index == 0 && !reading {
                    frame.scroll = 0;
                }
                self.show_selected();
            }
            None if reading || heads.is_empty() => self.scroll(by),
            None => {}
        }
    }

    pub(super) fn scroll(&mut self, by: isize) {
        let Some(page) = self.page() else { return };
        let height = self.body_height();
        let heads = Self::selectable_entries(&page);
        let Some(frame) = self.stack.last_mut() else {
            return;
        };
        frame.scroll = frame
            .scroll
            .saturating_add_signed(by)
            .min(page.len().saturating_sub(height));
        // Keep the selection visible.
        let at = heads
            .iter()
            .find(|(_, target)| Some(*target) == frame.sel.as_ref())
            .map(|x| x.0);
        let fits = |index: usize| index >= frame.scroll && index < frame.scroll + height;
        if at.is_some_and(|index| !fits(index)) || by.unsigned_abs() > page.len() {
            let mut on = heads.iter().filter(|(index, _)| fits(*index));
            if let Some((_, target)) = if by < 0 { on.next() } else { on.next_back() } {
                frame.sel = Some((*target).clone());
            }
        }
    }

    /// The number of fixed rows at the top, which cover the rows below them.
    pub(super) fn fixed_rows(&self, height: usize) -> usize {
        match self.destination() {
            Destination::Desk => view::pinned(&self.m, self.term.w, self.term.h).min(height / 2),
            Destination::Code(..) if height > 8 => {
                2 + self
                    .cited()
                    .map_or(0, |citation| {
                        view::cite_rows(&citation, self.m.now, self.term.w).len()
                    })
                    .min(height / 2)
            }
            Destination::Turns(_) if height > 8 => 2,
            _ => 0,
        }
    }

    pub(super) fn show_selected(&mut self) {
        // An entry can become longer when it is selected.
        let Some(page) = self.page() else { return };
        let height = self.body_height().saturating_sub(1).max(1);
        let pin = self.fixed_rows(height);
        let Some(frame) = self.stack.last_mut() else {
            return;
        };
        let Some(from) = Self::selectable_entries(&page)
            .iter()
            .find(|(_, target)| Some(*target) == frame.sel.as_ref())
            .map(|x| x.0)
        else {
            return;
        };
        let to = from
            + page[from..]
                .iter()
                .take_while(|l| l.to.is_some() && l.to == frame.sel)
                .count()
                .max(1);
        // In the list, keep the heading of the directory visible.
        let heading = |l: &&view::Line| {
            frame.destination == Destination::Desk && l.to.is_none() && !l.row.is_empty()
        };
        let from = from - page[..from].iter().rev().take_while(heading).count();
        if from < frame.scroll + pin {
            frame.scroll = from.saturating_sub(pin);
            if frame.scroll <= 1 {
                frame.scroll = 0;
            }
        } else if to > frame.scroll + height {
            frame.scroll = (to - height).min(from.saturating_sub(pin));
        }
    }

    /// The selected entry or, if it is not visible, the scroll offset. Also returns its position
    /// on the screen.
    pub(super) fn scroll_anchor(&self) -> Option<(Result<Target, usize>, usize)> {
        let (page, frame) = (self.page()?, self.stack.last()?);
        let height = self.body_height();
        let top = frame.scroll
            + if frame.scroll > 0 {
                self.fixed_rows(height)
            } else {
                0
            };
        let seen = top..frame.scroll + height;
        let chosen = Self::selectable_entries(&page)
            .into_iter()
            .find(|(index, target)| Some(*target) == frame.sel.as_ref() && seen.contains(index));
        Some(match chosen {
            Some((index, target)) => (Ok(target.clone()), index - frame.scroll),
            None => (
                Err(page[..top.min(page.len())]
                    .iter()
                    .map(count_characters)
                    .sum()),
                top - frame.scroll,
            ),
        })
    }

    pub(super) fn restore_scroll_anchor(&mut self, was: Option<(Result<Target, usize>, usize)>) {
        let (Some((what, down)), Some(page)) = (was, self.page()) else {
            return;
        };
        let row = match &what {
            Ok(target) => Self::selectable_entries(&page)
                .into_iter()
                .find(|(_, x)| *x == target)
                .map(|x| x.0),
            Err(0) => Some(0),
            Err(n) => {
                let mut left = *n;
                let mut found = None;
                for (row_index, line) in page.iter().enumerate() {
                    let chars = count_characters(line);
                    if left < chars.max(1) {
                        found = Some(row_index);
                        break;
                    }
                    left = left.saturating_sub(chars);
                }
                found
            }
        };
        let down = down.min(self.body_height().saturating_sub(1));
        if let (Some(row), Some(frame)) = (row, self.stack.last_mut()) {
            frame.scroll = row.saturating_sub(down);
        }
        if what.is_ok() {
            self.show_selected();
        }
    }

    pub(super) fn body_height(&self) -> usize {
        self.term.h.saturating_sub(self.bottom().0.len()).max(1)
    }

    /// Ctrl-G: open the displayed file, diff, role, or draft in the user's editor.
    pub(super) fn open_in_editor(&mut self) {
        if let (Destination::Role(None, name), true) =
            (self.destination().clone(), self.line().is_empty())
        {
            return self.write_role(name, RoleFile::Prompt);
        }
        if matches!(self.destination(), Destination::Diff(_)) && self.line().is_empty() {
            if self.diff.0.patch.is_empty() {
                self.note = Some("There is no diff patch to open.".into());
                return;
            }
            let patch = self.diff.0.patch.clone();
            let done = self.term.suspend_for(|| edit::open_diff_patch(&patch));
            self.visible_question = None;
            if let Err(error) = done {
                self.note = Some(error);
            }
            return;
        }
        let file = match self.destination() {
            Destination::Code(_, path) if self.line().is_empty() => crate::code::resolve(path),
            _ => None,
        };
        if file.is_none() && matches!(self.destination(), Destination::Code(..)) && !self.typing() {
            self.note = Some("The file no longer exists.".into());
            return;
        }
        // Display the draft again before the user continues with it.
        if file.is_none() {
            self.focus_input("");
        }
        let (line, text) = (
            self.marked().map_or(1, |marked| marked.0),
            self.line().to_string(),
        );
        let done = self.term.suspend_for(|| match &file {
            Some(file) => edit::open(file, line).map(|()| None),
            None => edit::write(&text).map(Some),
        });
        self.visible_question = None;
        match done {
            Ok(Some(text)) => self.editor().set(&text),
            Ok(None) => {}
            Err(error) => self.note = Some(error),
        }
    }

    /// Edit a file of a role in the user's editor, then return to the page.
    pub(super) fn write_role(&mut self, name: String, file: RoleFile) {
        let who = self.destination().who().map(str::to_string);
        let folder = self.folder_of(who.as_deref());
        let done = self
            .term
            .suspend_for(|| self.world.write_role(&name, file, folder.as_deref()));
        self.visible_question = None;
        let looked = self.need_roles();
        if done.is_ok() {
            self.clear_role_editor();
            self.show_role(who, name);
            // Display the edited file next to the settings.
            if let Some(frame) = self.stack.last_mut() {
                frame.sel = Some(Target::Edit(file));
            }
        }
        self.note = done.and(looked).err().or(self.note.take());
    }

    /// Run the guided Parallel search setup in the terminal, reload roles, and open Web search
    /// for selection.
    pub(super) fn run_search_setup(&mut self) {
        let role_destination = match self.destination() {
            Destination::Role(who, name) => Some((who.clone(), name.clone())),
            _ => None,
        };
        let done = self.term.suspend_for(|| self.world.setup_search());
        self.visible_question = None;
        let looked = self.need_roles();
        if let Err(error) = done {
            self.note = Some(error);
            return;
        }
        if let Err(error) = looked {
            self.note = Some(error);
            return;
        }
        if let Some((who, name)) = role_destination {
            let destination = Destination::Role(who, name);
            if !self.load_page(&destination) {
                return;
            }
            if let Some(frame) = self.stack.last_mut() {
                if frame.destination == destination {
                    frame.sel = Some(Target::Set("search".into()));
                }
            }
        }
        let configured = self
            .role
            .settings
            .iter()
            .find(|setting| setting.key == "search")
            .is_some_and(|setting| !setting.choices.is_empty());
        if !configured {
            self.note = Some(
                "Web search is still not configured. Run skein login parallel in the shell.".into(),
            );
            return;
        }
        let message = "Web search configured. Select a service and press s to save.";
        if matches!(self.destination(), Destination::Role(..)) {
            self.begin_role_edit("search");
            if let Some(edit) = self.role_editor.editing.as_mut() {
                if let Some(setting) = self.role.settings.iter().find(|s| s.key == "search") {
                    if let Some(index) = setting
                        .choices
                        .iter()
                        .position(|choice| choice.value == "parallel" && !choice.on)
                        .or_else(|| {
                            setting
                                .choices
                                .iter()
                                .position(|choice| choice.value != "off" && !choice.on)
                        })
                    {
                        edit.cursor = index;
                    }
                }
                edit.note = Some(message.into());
                return;
            }
        }
        self.note = Some(message.into());
    }

    pub(super) fn show_role(&mut self, who: Option<String>, name: String) {
        // The selection in the list does not apply to the page.
        self.selected_index = None;
        let destination = Destination::Role(who, name);
        if *self.destination() == destination {
            self.load_page(&destination);
        } else {
            self.go(destination);
        }
    }

    pub(super) fn tab(&mut self) -> Result<(), String> {
        let line = self.line().to_string();
        if line.is_empty() && matches!(self.destination(), Destination::Code(..)) {
            if let Some(frame) = self.stack.last_mut() {
                frame.mark = match (&frame.sel, frame.mark) {
                    (Some(Target::Line(n) | Target::Link(n, _)), None) => Some(*n),
                    _ => None,
                };
            }
            return Ok(());
        }
        // While the thread is working, Tab also sends a message to be read after the work, so
        // complete only paths in that case.
        let waits = matches!(
            self.available_action(true).0,
            EnterAction::Act(Act::Tell { after: true, .. })
        );
        if let Some((at, start, fits)) = self.file_start(!waits) {
            if !fits.is_empty() {
                let chosen_idx = self.selected_index.map(|i| i.min(fits.len() - 1));
                let first = &fits[0];
                let same = common_utf8_prefix_len(first, &fits);
                let pick = match chosen_idx {
                    Some(idx) => Some((&fits[idx][..], true)),
                    None if fits.len() == 1 => Some((&first[..], true)),
                    None if same > start.len() => Some((&first[..same], false)),
                    None => {
                        self.selected_index = Some(0);
                        None
                    }
                };
                if let Some((replacement, whole)) = pick {
                    let editor = self.editor();
                    // Do not add a space if one is already present.
                    let space = whole && !editor.text[editor.at..].starts_with(char::is_whitespace);
                    let text = format!("{replacement}{}", if space { " " } else { "" });
                    let to = editor.at;
                    editor.delete(at, to);
                    editor.insert(&text);
                    self.selected_index = None;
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
        // Use the entry selected in the list, as in every menu.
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
        if let Some(verb) = line
            .strip_prefix("/search ")
            .and_then(|query| self.is_command(query))
        {
            self.editor().set(&format!("/{verb}"));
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

    pub(super) fn enter(&mut self, after: bool) -> Result<bool, String> {
        let (mut what, mut hint) = self.available_action(after);
        // The thread may have been created elsewhere since the list was read.
        if matches!(what, EnterAction::NoThread) && self.world.refreshed_at().is_some() {
            let who = self.destination().who().map(str::to_string);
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
        // A digit and Enter that arrive together were pasted rather than typed, and a hint that
        // has just appeared or moved has not been read. Neither confirms the choice.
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
                // Navigation commands are not added to the input history.
                app.save_replaced_text();
                if !picture::is_command(&line)
                    || ["/with ", "/queue ", "/new "]
                        .iter()
                        .any(|prefix| line.starts_with(prefix))
                {
                    app.history.push(line.clone());
                }
                *app.editor() = Editor::default();
                app.focus_page();
            }
        };
        match what {
            EnterAction::Nothing | EnterAction::NoThread => {
                if !line.is_empty() {
                    self.note = Some(hint);
                }
            }
            EnterAction::Navigate(target) => {
                done(self);
                self.follow(target);
            }
            EnterAction::Show(p) => {
                done(self);
                self.go(p);
            }
            EnterAction::PreviewUndo(who) => {
                done(self);
                let destination = Destination::Diff(who);
                self.go(destination.clone());
                if let Some(frame) = self
                    .stack
                    .last_mut()
                    .filter(|frame| frame.destination == destination)
                {
                    frame.sel = self.diff.0.undoable.as_ref().map(|_| Target::Undo);
                    frame.scroll = 0;
                }
            }
            EnterAction::Act(act) => {
                let answered_in = match &act {
                    Act::Tell { who, .. }
                        if !matches!(self.destination(), Destination::Talk(_)) =>
                    {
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
                let is_choice_answer = matches!(act, Act::Answer { pick: Some(_), .. });
                let Some(did) = self.act(act) else {
                    return Ok(false);
                };
                done(self);
                let open = if let Act::Start { name, .. } | Act::Fork { name, .. } = did {
                    Some(name)
                } else {
                    None
                };
                if is_choice_answer && !stale {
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
                    self.go(Destination::Talk(name));
                } else if let Some(who) = answered_in {
                    self.go(Destination::Talk(who));
                } else if away && !matches!(self.destination(), Destination::Desk) {
                    self.go(Destination::Desk);
                }
            }
            EnterAction::Unsend => {
                let last = self
                    .destination()
                    .who()
                    .and_then(|who| self.m.get(who))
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
            EnterAction::Look(who) => self.go(Destination::Question(who)),
            EnterAction::Menu(what) => {
                *self.editor() = Editor::default();
                self.focus_page();
                self.choose(what, "");
            }
            EnterAction::Dogs => {
                done(self);
                if !matches!(
                    self.destination(),
                    Destination::Start { .. } | Destination::Talk(_)
                ) {
                    self.go(Destination::Start { resume: true });
                }
                self.goose.dogs = Some((now(), None));
            }
            EnterAction::Pets => {
                done(self);
                self.goose.here = !self.goose.here;
                // If the setting cannot be saved, the hint would be incorrect.
                if let Err(error) = goose::keep(self.goose.here) {
                    let so = if self.goose.here { "shown" } else { "hidden" };
                    self.note = Some(format!(
                        "The pets are {so}, but only until you quit: {error}"
                    ));
                }
            }
            EnterAction::Background => {
                done(self);
                self.background_current();
            }
            EnterAction::Restore(name) => {
                done(self);
                match name {
                    Some(who) => self.restore_background(Some(&who)),
                    None => self.restore_or_choose_background(),
                }
            }
        }
        Ok(false)
    }

    /// Whether the cursor sits at the end of a draft immediately after a single trailing backslash
    /// (`\`), which turns Enter into a newline fallback for terminals without Shift-Enter.
    fn trailing_backslash(&self) -> bool {
        let Some(editor) = self.drafts.get(&self.draft_key()) else {
            return false;
        };
        if editor.at != editor.text.len() || !editor.text.ends_with('\\') {
            return false;
        }
        let trailing = editor
            .text
            .bytes()
            .rev()
            .take_while(|&b| b == b'\\')
            .count();
        trailing % 2 == 1
    }

    pub(super) fn hint_unchanged_since_key(&self) -> bool {
        self.hint_moved == 0
    }
}
