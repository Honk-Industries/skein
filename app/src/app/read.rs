//! Keyboard input on pages. As in a pager, a page has focus and letter keys navigate, so nothing typed there
//! is sent to a model. `i` moves focus to the input line, `:` starts a command and `/` searches.

use super::*;

/// A search on the page: the search text and the position before it.
pub(super) struct PageSearch {
    pub text: String,
    before: (usize, Option<Target>, Option<String>),
}

impl App {
    /// Whether the input line has focus. This is always the case in a conversation.
    pub(super) fn typing(&self) -> bool {
        matches!(
            self.place(),
            Place::Talk(_) | Place::Start | Place::Question(_)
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
    pub(super) fn page_key(&mut self, k: &Key) -> Result<Option<bool>, String> {
        let h = self.body_height() as isize;
        match k {
            Key::Text(t) => {
                let mut rest = t.as_str();
                while let Some((g, _)) = clusters(rest).next() {
                    rest = &rest[g.len()..];
                    let place = self.place().clone();
                    if self.letter(g)? {
                        return Ok(Some(true));
                    }
                    // Text that arrives together with a key that moves focus to the input line is inserted
                    // there. After any other key that leaves the page, it is ignored, because its purpose is
                    // unclear.
                    let to_line = matches!(g, "i" | "n" | ":" | "/")
                        && (self.typing() || self.page_search.is_some());
                    if !rest.is_empty() && to_line {
                        return self.key(Key::Text(rest.to_string())).map(Some);
                    }
                    if *self.place() != place {
                        break;
                    }
                }
            }
            // Pasted text is never navigation.
            Key::Paste(t) => {
                self.focus_input("");
                self.editor().insert(t);
            }
            Key::Ctrl('d') => self.scroll(h / 2),
            Key::Ctrl('u') => self.scroll(-h / 2),
            Key::Ctrl('b') => self.scroll(2 - h),
            Key::Ctrl('p') => self.select(-1),
            Key::Ctrl('e') => self.scroll(1),
            Key::Ctrl('y') => self.scroll(-1),
            Key::Esc if *self.place() == Place::Desk => {
                let to = self
                    .previous_place
                    .take()
                    .filter(|p| p.who().is_none_or(|w| self.m.get(w).is_some()));
                self.go(to.unwrap_or(Place::Start));
            }
            Key::Esc => self.back(),
            // These keys apply to the input line, which a page doesn't have.
            Key::Tab if matches!(self.place(), Place::Code(..)) => self.tab()?,
            Key::Tab | Key::Backspace | Key::Delete | Key::NewLine | Key::Ctrl('a' | 'k' | 'w') => {
            }
            Key::WordLeft => self.back(),
            Key::WordRight => self.go_forward(),
            Key::CutWordLeft | Key::CutWordRight => {}
            _ => return Ok(None),
        }
        Ok(Some(false))
    }

    fn letter(&mut self, g: &str) -> Result<bool, String> {
        let h = self.body_height() as isize;
        let desk = *self.place() == Place::Desk;
        match g {
            "j" => self.move_vertically(1),
            "k" => self.move_vertically(-1),
            "h" => self.back(),
            "l" => self.open_selected(),
            "g" => self.scroll(isize::MIN / 2),
            "G" => self.scroll(isize::MAX / 2),
            " " | "f" => self.scroll((h - 2).max(1)),
            "b" => self.scroll(-(h - 2).max(1)),
            "d" => self.scroll(h / 2),
            "u" => self.scroll(-h / 2),
            // In the list, this quits. Work continues.
            "q" if desk => return Ok(true),
            "q" => self.back(),
            "?" => self.choose(MenuKind::Help, ""),
            ":" => self.focus_input("/"),
            "/" if desk => self.focus_input("/search "),
            "/" => {
                if let Some(s) = self.stack.last() {
                    let was = (s.scroll, s.sel.clone(), s.search_text.clone());
                    self.page_search = Some(PageSearch {
                        text: String::new(),
                        before: was,
                    });
                }
            }
            "n" | "i" if desk => self.go(Place::Start),
            "n" => self.next_hit(1),
            "N" => self.next_hit(-1),
            "i" => self.focus_input(""),
            "e" if matches!(self.place(), Place::Code(..) | Place::Role(..)) => {
                self.open_in_editor()
            }
            "r" if matches!(self.place(), Place::Role(..)) => self.reset_setting(),
            "v" if matches!(self.place(), Place::Code(..)) => self.tab()?,
            _ => {
                self.note = Some(format!(
                    "{g} has no function here. {}",
                    self.available_keys()
                ))
            }
        }
        Ok(false)
    }

    fn available_keys(&self) -> String {
        match self.place() {
            Place::Desk => "n new thread · / search · : command · ? all keys".into(),
            p if p.who().is_some() => {
                "i write to the thread · / search · : command · ? all keys".into()
            }
            _ => "i write · / search · : command · ? all keys".into(),
        }
    }

    // ---- searching the page ----

    pub(super) fn search_key(&mut self, k: Key) {
        let Some(seek) = &mut self.page_search else {
            return;
        };
        match k {
            Key::Text(t) => seek.text += &t,
            Key::Paste(t) => seek.text += t.lines().next().unwrap_or(""),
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
                if let Some(v) = self
                    .page_search
                    .as_ref()
                    .and_then(|s| self.is_command(&s.text))
                {
                    self.cancel_search();
                    self.focus_input(&format!("/{v}"));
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
        let Some(s) = self.stack.last_mut() else {
            return;
        };
        s.search_text = Some(text).filter(|t| !t.trim().is_empty());
        // The next match from the initial position, continuing at the top.
        s.current_match_row = hits.iter().find(|r| **r >= from).or(hits.first()).copied();
        self.show_hit();
    }

    /// Cancel the search and restore the position.
    fn cancel_search(&mut self) {
        if let (Some(seek), Some(s)) = (self.page_search.take(), self.stack.last_mut()) {
            (s.scroll, s.sel, s.search_text) = seek.before;
            s.current_match_row = None;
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
        let Some(words) = self.stack.last().and_then(|s| s.search_text.clone()) else {
            self.note = Some("There is no search yet. Press / to search this page.".into());
            return;
        };
        let hits = self.hits(&words);
        let Some(s) = self.stack.last_mut() else {
            return;
        };
        let at = s.current_match_row.unwrap_or(s.scroll);
        // Continue at the other end.
        s.current_match_row = match by {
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
        let h = self.height_of(&page);
        let pin = self.fixed_rows(h);
        let Some(s) = self.stack.last_mut() else {
            return;
        };
        let Some(at) = s.current_match_row else {
            return;
        };
        if at < s.scroll + pin || at >= s.scroll + h {
            s.scroll = at
                .saturating_sub((h / 3).max(pin))
                .min(page.len().saturating_sub(h));
        }
        if let Some(t) = page.get(at).and_then(|l| {
            l.to.clone()
                .or_else(|| l.links.first().map(|x| x.1.clone()))
        }) {
            s.sel = Some(t);
        }
    }

    /// The row with the search text, and the hint below it.
    pub(super) fn search_rows(&self, seek: &PageSearch) -> (Vec<Row>, (usize, usize)) {
        let hits = self.hits(&seek.text.to_lowercase());
        let at = self
            .stack
            .last()
            .and_then(|s| s.current_match_row)
            .and_then(|h| hits.iter().position(|r| *r == h));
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

    /// Add the text that was replaced by navigating the input history to that history, so that it isn't lost.
    pub(super) fn save_replaced_text(&mut self) {
        let e = self.editor();
        e.history_index = 0;
        let begun = std::mem::take(&mut e.saved_text);
        if !begun.trim().is_empty() {
            self.history.push(begun);
        }
    }

    /// The input history, oldest first: of this thread or, on the start page, the first messages of all
    /// threads.
    pub(super) fn input_history(&self) -> Vec<String> {
        let mut out: Vec<String> = match self.place().who().and_then(|w| self.m.get(w)) {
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
