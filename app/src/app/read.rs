//! Keyboard input on pages. As in a pager, a page has focus and letter keys navigate, so nothing
//! typed there is sent to a model. `i` moves focus to the input line, `:` starts a command and
//! `/` searches.

use super::*;

/// A search on the page: the search text and the position before the search began.
pub(super) struct PageSearch {
    pub text: String,
    before: (usize, Option<Target>, Option<String>),
}

impl App {
    /// Whether the input line has focus. This is always the case in a conversation.
    pub(super) fn typing(&self) -> bool {
        matches!(
            self.destination(),
            Destination::Talk(_) | Destination::Start { .. } | Destination::Question(_)
        ) || self.stack.last().is_some_and(|s| s.typing)
    }

    /// Move focus to the input line of this page, optionally starting a command.
    pub(super) fn focus_input(&mut self, command: &str) {
        if let Some(s) = self.stack.last_mut() {
            s.typing = true;
        }
        if !command.is_empty() {
            self.editor().set(command);
        }
    }

    pub(super) fn focus_page(&mut self) {
        if let Some(s) = self.stack.last_mut() {
            s.typing = false;
        }
    }

    /// Returns `None` if the key has the same meaning as in a conversation.
    pub(super) fn page_key(&mut self, key: &Key) -> Result<Option<bool>, String> {
        if let Some(done) = self.role_page_key(key)? {
            return Ok(Some(done));
        }
        if let Some(done) = self.mcp_page_key(key)? {
            return Ok(Some(done));
        }
        let height = self.body_height() as isize;
        match key {
            Key::Text(text) => {
                let mut rest = text.as_str();
                while let Some((grapheme, _)) = clusters(rest).next() {
                    rest = &rest[grapheme.len()..];
                    let destination = self.destination().clone();
                    if self.letter(grapheme)? {
                        return Ok(Some(true));
                    }
                    // Text that arrives together with a key that moves focus to the input line is
                    // inserted there. After any other key that leaves the page, it is ignored,
                    // because its purpose is unclear.
                    let to_line = matches!(grapheme, "i" | "n" | ":" | "/")
                        && (self.typing() || self.page_search.is_some());
                    if !rest.is_empty() && to_line {
                        return self.key(Key::Text(rest.to_string())).map(Some);
                    }
                    if *self.destination() != destination {
                        break;
                    }
                }
            }
            // Pasted text is never navigation.
            Key::Paste(text) => {
                self.focus_input("");
                self.editor().insert(text);
            }
            Key::Ctrl('d') => self.scroll(height / 2),
            Key::Ctrl('u') => self.scroll(-height / 2),
            Key::Ctrl('b') => self.scroll(2 - height),
            Key::Ctrl('p') => self.select(-1),
            Key::Ctrl('e') => self.scroll(1),
            Key::Ctrl('y') => self.scroll(-1),
            Key::Esc if *self.destination() == Destination::Desk => {
                let to = self
                    .previous_destination
                    .take()
                    .filter(|previous| previous.who().is_none_or(|w| self.m.get(w).is_some()));
                self.go(to.unwrap_or(Destination::Start { resume: true }));
            }
            Key::Esc => self.back(),
            // These keys apply to the input line, which a page does not have.
            Key::Tab if matches!(self.destination(), Destination::Code(..)) => self.tab()?,
            Key::Tab | Key::Backspace | Key::Delete | Key::NewLine | Key::Ctrl('a' | 'k' | 'w') => {
            }
            Key::WordLeft => self.back(),
            Key::WordRight => self.go_forward(),
            Key::CutWordLeft | Key::CutWordRight => {}
            _ => return Ok(None),
        }
        Ok(Some(false))
    }

    fn letter(&mut self, grapheme: &str) -> Result<bool, String> {
        let height = self.body_height() as isize;
        let desk = *self.destination() == Destination::Desk;
        let subagent = self
            .destination()
            .who()
            .is_some_and(|who| who.contains('/'));
        let mcp = matches!(self.destination(), Destination::Mcp(args) if args.is_empty());
        match grapheme {
            "a" if mcp => self.mcp_key_action("a"),
            "d" if mcp => self.mcp_key_action("d"),
            "r" if mcp => self.mcp_key_action("r"),
            "e" if mcp => self.mcp_key_action("e"),
            "[" if subagent => {
                self.cycle_subagent(-1);
            }
            "]" if subagent => {
                self.cycle_subagent(1);
            }
            "j" => self.move_vertically(1),
            "k" => self.move_vertically(-1),
            "h" => self.back(),
            "l" => self.open_selected(),
            "g" => self.scroll(isize::MIN / 2),
            "G" => self.scroll(isize::MAX / 2),
            " " | "f" => self.scroll((height - 2).max(1)),
            "b" => self.scroll(-(height - 2).max(1)),
            "d" => self.scroll(height / 2),
            "u" => self.scroll(-height / 2),
            // In the list, this quits. Work continues.
            "q" if desk => return Ok(true),
            "q" => self.back(),
            "?" => self.choose(MenuKind::Help, ""),
            ":" => self.focus_input("/"),
            "/" if desk => self.focus_input("/search "),
            "/" => {
                if let Some(frame) = self.stack.last() {
                    let was = (frame.scroll, frame.sel.clone(), frame.search_text.clone());
                    self.page_search = Some(PageSearch {
                        text: String::new(),
                        before: was,
                    });
                }
            }
            "n" | "i" if desk => self.go(Destination::Start { resume: false }),
            "a" if desk => self.toggle_selected_archive(),
            "A" if desk => {
                self.show_archived = !self.show_archived;
                let count = self
                    .m
                    .assignments()
                    .filter(|a| self.m.is_earlier(a))
                    .count();
                if count == 0 {
                    self.show_archived = false;
                    self.note = Some("There are no archived threads.".into());
                }
            }
            "w" if desk => {
                self.desk_here_only = !self.desk_here_only;
                self.note = Some(if self.desk_here_only {
                    "Showing threads in this directory only. Press w for all directories.".into()
                } else {
                    "Showing threads from all directories.".into()
                });
            }
            "r" if desk => {
                if let Some(Target::Talk(who)) =
                    self.stack.last().and_then(|frame| frame.sel.clone())
                {
                    if let Some(agent) = self.m.get(&who) {
                        if agent.is_subagent() {
                            self.note = Some(
                                "A subagent can't be renamed, because its lead refers to it by name."
                                    .into(),
                            );
                        } else {
                            self.focus_input("/rename ");
                        }
                    }
                } else {
                    self.note = Some("Select a thread first to rename it.".into());
                }
            }
            "n" => self.next_hit(1),
            "N" => self.next_hit(-1),
            "i" => self.focus_input(""),
            "e" if matches!(
                self.destination(),
                Destination::Code(..) | Destination::Role(..) | Destination::Diff(_)
            ) =>
            {
                self.open_in_editor()
            }
            "E" if matches!(self.destination(), Destination::Role(None, _)) => {
                if let Destination::Role(_, name) = self.destination().clone() {
                    self.write_role(name, RoleFile::Settings);
                }
            }
            "r" if matches!(self.destination(), Destination::Role(..)) => self.reset_setting(),
            "s" if matches!(self.destination(), Destination::Role(..)) => self.save_role(),
            "v" if matches!(self.destination(), Destination::Code(..)) => self.tab()?,
            _ => {
                self.note = Some(format!(
                    "{grapheme} has no function here. {}",
                    self.available_keys()
                ))
            }
        }
        Ok(false)
    }

    fn toggle_selected_archive(&mut self) {
        let Some(Target::Talk(who)) = self.stack.last().and_then(|frame| frame.sel.clone()) else {
            self.note = Some("Select a thread first.".into());
            return;
        };
        let Some(agent) = self.m.get(&who).cloned() else {
            return;
        };
        if agent.is_subagent() {
            self.note = Some("A subagent can't be archived separately from its lead.".into());
            return;
        }
        if agent.away {
            if self
                .act(Act::Unarchive {
                    who: agent.who.clone(),
                })
                .is_some()
            {
                self.note = Some(format!("Restored {} to the thread list.", agent.name));
            }
            return;
        }
        if self.m.is_busy(&agent.who) || !self.m.asks_of(&agent.who).is_empty() {
            self.note = Some(format!(
                "{} is still working or needs your answer.",
                agent.name
            ));
            return;
        }
        if self
            .act(Act::PutAway {
                who: agent.who.clone(),
            })
            .is_some()
        {
            self.note = Some(format!(
                "Archived {}. Press A to show archived threads or /search to find it.",
                agent.name
            ));
        }
    }

    fn available_keys(&self) -> String {
        match self.destination() {
            Destination::Desk => {
                "n new thread · a archive · r rename · A archived · w folder · / search · ? all keys"
                    .into()
            }
            current if current.who().is_some() => {
                "i write to the thread · / search · : command · ? all keys".into()
            }
            _ => "i write · / search · : command · ? all keys".into(),
        }
    }

    // ---- local stdio MCP management ----

    /// Keys while the MCP confirmation banner is open. Returns `None` if the key belongs to
    /// the page.
    pub(super) fn mcp_page_key(&mut self, key: &Key) -> Result<Option<bool>, String> {
        if self.typing() || !matches!(self.destination(), Destination::Mcp(args) if args.is_empty())
        {
            return Ok(None);
        }
        if self.mcp_confirm.is_some() {
            match key {
                Key::Enter => self.confirm_mcp_approve(),
                Key::Esc | Key::Ctrl('c') => {
                    self.mcp_confirm = None;
                    self.note = Some("Not approved.".into());
                }
                Key::Ctrl('l') => self.term.resized(),
                _ => {}
            }
            return Ok(Some(false));
        }
        Ok(None)
    }

    fn selected_mcp_server(&self) -> Option<crate::event::McpServerView> {
        let name = match self.stack.last().and_then(|frame| frame.sel.as_ref()) {
            Some(Target::McpServer(name)) => Some(name.as_str()),
            _ => None,
        };
        match name {
            Some(name) => self
                .mcp
                .servers
                .iter()
                .find(|server| server.name == name)
                .cloned(),
            None => self.mcp.servers.first().cloned(),
        }
    }

    fn active_role_name(&self) -> String {
        self.world
            .roles()
            .into_iter()
            .find(|role| role.selected)
            .map(|role| role.name)
            .or_else(|| self.world.role())
            .unwrap_or_else(|| "look".into())
    }

    pub(super) fn mcp_activate_server(&mut self, name: &str) {
        let Some(server) = self
            .mcp
            .servers
            .iter()
            .find(|server| server.name == name)
            .cloned()
        else {
            self.note = Some(format!("MCP server {name} is no longer configured."));
            return;
        };
        if server.approved {
            let role = self.active_role_name();
            self.note = Some(format!(
                "Use /role {role} → Capabilities → MCP servers to attach {name} with permission confirmation."
            ));
        } else {
            self.open_mcp_approve(&server);
        }
    }

    fn open_mcp_approve(&mut self, server: &crate::event::McpServerView) {
        self.mcp_confirm = Some(McpApproveConfirm {
            server: server.name.clone(),
            command: server.command.clone(),
            args: server.args.clone(),
            env_allow: server.env_allow.clone(),
            timeout_seconds: server.timeout_seconds,
            max_output_bytes: server.max_output_bytes,
            shown_at: Instant::now(),
            fits: false,
        });
        self.note = None;
    }

    fn mcp_key_action(&mut self, key: &str) {
        match key {
            "a" => match self.selected_mcp_server() {
                None => self.note = Some("No local stdio MCP servers configured.".into()),
                Some(server) if server.approved => {
                    self.note = Some(format!("{} is already approved.", server.name));
                }
                Some(server) => self.open_mcp_approve(&server),
            },
            "d" => match self.selected_mcp_server() {
                None => self.note = Some("No local stdio MCP servers configured.".into()),
                Some(server) if !server.approved => {
                    self.note = Some(format!(
                        "Approve {} first (press a) before discovering tools.",
                        server.name
                    ));
                }
                Some(server) => {
                    let _ = self.mcp_apply_action("discover", &server.name);
                }
            },
            "r" => match self.selected_mcp_server() {
                None => self.note = Some("No local stdio MCP servers configured.".into()),
                Some(server) if !server.approved => {
                    self.note = Some(format!("{} is not approved.", server.name));
                }
                Some(server) => {
                    let _ = self.mcp_apply_action("revoke", &server.name);
                }
            },
            "e" => {
                let role = self.active_role_name();
                self.show_role(None, role);
            }
            _ => {}
        }
    }

    fn mcp_apply_action(&mut self, action: &str, server: &str) -> Result<(), String> {
        match self.world.mcp_action(action, server) {
            Ok(message) => {
                match self.world.mcp_page() {
                    Ok(page) => {
                        self.mcp = page;
                        self.note = Some(message);
                    }
                    Err(error) => self.note = Some(error),
                }
                Ok(())
            }
            Err(error) => {
                self.note = Some(error.clone());
                Err(error)
            }
        }
    }

    fn confirm_mcp_approve(&mut self) {
        let Some(mut confirm) = self.mcp_confirm.take() else {
            return;
        };
        let waited = confirm.shown_at.elapsed();
        if waited < Duration::from_millis(500) || !confirm.fits {
            if waited < Duration::from_millis(500) {
                confirm.shown_at = Instant::now();
            }
            self.note = Some("Check the confirmation, then press Enter again.".into());
            self.mcp_confirm = Some(confirm);
            return;
        }
        let server = confirm.server.clone();
        if self.mcp_apply_action("approve", &server).is_err() {
            self.mcp_confirm = Some(confirm);
        }
    }

    // ---- searching the page ----

    pub(super) fn search_key(&mut self, key: Key) {
        let Some(seek) = &mut self.page_search else {
            return;
        };
        match key {
            Key::Text(text) => seek.text += &text,
            Key::Paste(text) => seek.text += text.lines().next().unwrap_or(""),
            // Deleting the slash ends the search, as in vi.
            Key::Backspace if seek.text.is_empty() => return self.cancel_search(),
            Key::Backspace => {
                let to = clusters(&seek.text)
                    .next_back()
                    .map_or(0, |c| seek.text.len() - c.0.len());
                seek.text.truncate(to);
            }
            Key::Ctrl('u') => seek.text.clear(),
            Key::Enter => {
                self.page_search = None;
                return;
            }
            // Convert the search text to a command, as in a conversation.
            Key::Tab => {
                if let Some(verb) = self
                    .page_search
                    .as_ref()
                    .and_then(|search| self.is_command(&search.text))
                {
                    self.cancel_search();
                    self.focus_input(&format!("/{verb}"));
                }
                return;
            }
            Key::Down | Key::Ctrl('n') => return self.next_hit(1),
            Key::Up | Key::Ctrl('p') => return self.next_hit(-1),
            Key::Esc | Key::Ctrl('c') => return self.cancel_search(),
            _ => return,
        }
        let (text, from) = (seek.text.to_lowercase(), seek.before.0);
        let hits = self.hits(&text);
        let Some(frame) = self.stack.last_mut() else {
            return;
        };
        frame.search_text = Some(text).filter(|text| !text.trim().is_empty());
        // The next match from the initial position, continuing at the top.
        frame.current_match_row = hits.iter().find(|r| **r >= from).or(hits.first()).copied();
        self.show_hit();
    }

    /// Cancel the search and restore the position.
    fn cancel_search(&mut self) {
        if let (Some(seek), Some(frame)) = (self.page_search.take(), self.stack.last_mut()) {
            (frame.scroll, frame.sel, frame.search_text) = seek.before;
            frame.current_match_row = None;
        }
    }

    /// The rows that contain the search text. If a match spans two rows, the first one is returned.
    fn hits(&self, words: &str) -> Vec<usize> {
        let Some(page) = self.page().filter(|_| !words.trim().is_empty()) else {
            return Vec::new();
        };
        let text = |l: &view::Line| {
            l.row
                .iter()
                .map(|x| x.1.as_str())
                .collect::<String>()
                .to_lowercase()
        };
        let rows: Vec<String> = page.iter().map(text).collect();
        let next = |i: usize| rows.get(i + 1).map_or("", |r| r.trim_start());
        let has = |i: &usize| {
            rows[*i].contains(words)
                || (!next(*i).contains(words)
                    && format!("{} {}", rows[*i].trim_end(), next(*i)).contains(words))
        };
        (0..rows.len()).filter(has).collect()
    }

    fn next_hit(&mut self, by: isize) {
        let Some(words) = self
            .stack
            .last()
            .and_then(|frame| frame.search_text.clone())
        else {
            self.note = Some("There is no search yet. Press / to search this page.".into());
            return;
        };
        let hits = self.hits(&words);
        let Some(frame) = self.stack.last_mut() else {
            return;
        };
        let at = frame.current_match_row.unwrap_or(frame.scroll);
        // Wrap around to the other end of the page.
        frame.current_match_row = match by {
            1 => hits.iter().find(|r| **r > at).or(hits.first()).copied(),
            _ => hits
                .iter()
                .rev()
                .find(|r| **r < at)
                .or(hits.last())
                .copied(),
        };
        self.show_hit();
    }

    /// Scroll to the match and select the closest reference.
    fn show_hit(&mut self) {
        let Some(page) = self.page() else { return };
        let height = self.body_height();
        let pin = self.fixed_rows(height);
        let Some(frame) = self.stack.last_mut() else {
            return;
        };
        let Some(at) = frame.current_match_row else {
            return;
        };
        if at < frame.scroll + pin || at >= frame.scroll + height {
            frame.scroll = at
                .saturating_sub((height / 3).max(pin))
                .min(page.len().saturating_sub(height));
        }
        if let Some(target) = page.get(at).and_then(|line| {
            line.to
                .clone()
                .or_else(|| line.links.first().map(|link| link.1.clone()))
        }) {
            frame.sel = Some(target);
        }
    }

    /// The row with the search text, and the hint below it.
    pub(super) fn search_rows(&self, seek: &PageSearch) -> (Vec<Row>, (usize, usize)) {
        let hits = self.hits(&seek.text.to_lowercase());
        let at = self
            .stack
            .last()
            .and_then(|frame| frame.current_match_row)
            .and_then(|row_index| hits.iter().position(|row| *row == row_index));
        let how = match (seek.text.trim().is_empty(), at) {
            (true, _) => {
                "Search this page · Esc goes back · Ctrl-F searches everywhere".to_string()
            }
            (_, Some(i)) => {
                format!(
                    "{} of {} · Enter stays here, then n and N move between matches · Esc goes back",
                    i + 1,
                    hits.len()
                )
            }
            _ => "No matches on this page · Esc goes back · Ctrl-F searches everywhere".into(),
        };
        let how = match self.is_command(&seek.text) {
            Some(v) => format!("Tab turns it into the command /{v} · {how}"),
            None => how,
        };
        let line = vec![(S::Bold, "/ ".into()), (S::Plain, clean(&seek.text))];
        let at = row_width(&line);
        let hint = cut(&how, self.room());
        (vec![line, vec![(S::Dim, format!("  {hint}"))]], (0, at))
    }

    /// The command that matches the search text, because `/` starts a command in a conversation.
    pub(super) fn is_command(&self, text: &str) -> Option<&'static str> {
        let word = text.trim();
        let fits = if word.len() < 2 {
            Vec::new()
        } else {
            self.matching_commands(word)
        };
        fits.iter()
            .find(|v| v.name == word)
            .or(fits.first())
            .map(|v| v.name)
    }

    // ---- input history ----

    /// Add the text that was replaced by navigating the input history to that history, so that it
    /// is not lost.
    pub(super) fn save_replaced_text(&mut self) {
        let editor = self.editor();
        editor.history_index = 0;
        let begun = std::mem::take(&mut editor.saved_text);
        if !begun.trim().is_empty() {
            self.history.push(begun);
        }
    }

    /// The input history, oldest first: of this thread or, on the start page, the first messages of
    /// all threads.
    pub(super) fn input_history(&self) -> Vec<String> {
        let mut out: Vec<String> = match self.destination().who().and_then(|w| self.m.get(w)) {
            Some(a) => a
                .entries
                .iter()
                .filter_map(|(_, e)| match e {
                    Entry::You {
                        text, lead: false, ..
                    } => Some(text.clone()),
                    _ => None,
                })
                .collect(),
            None => {
                let mut all: Vec<&Agent> =
                    self.m.agents.iter().filter(|a| !a.is_subagent()).collect();
                all.sort_by_key(|a| a.began);
                all.into_iter().map(|a| a.title.clone()).collect()
            }
        };
        out.extend(self.history.iter().cloned());
        // Include duplicates only once, at the most recent position.
        let mut seen = HashSet::new();
        let mut out: Vec<String> = out
            .into_iter()
            .rev()
            .filter(|t| !t.trim().is_empty() && seen.insert(t.clone()))
            .collect();
        out.reverse();
        out
    }
}
