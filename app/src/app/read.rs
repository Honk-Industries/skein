//! The keys of a page. A page has the keyboard itself, as in a pager or an editor: letters move, and nothing he types
//! there is on its way to a model. `i` goes to the line, `:` to the commands, `/` finds.

use super::*;

/// Looking for a text on the page: what is typed, and where he was before.
pub(super) struct Seek {
    pub text: String,
    was: (usize, Option<Target>, Option<String>),
}

impl App {
    /// Whether what he types goes to the line. In a conversation it always does.
    pub(super) fn typing(&self) -> bool {
        matches!(self.place(), Place::Talk(_) | Place::Start | Place::Question(_))
            || self.stack.last().is_some_and(|s| s.typing)
    }

    /// To the line of this page, with this on it if it is a command.
    pub(super) fn speak(&mut self, command: &str) {
        if let Some(s) = self.stack.last_mut() {
            s.typing = true;
        }
        if !command.is_empty() {
            self.editor().set(command);
        }
    }

    pub(super) fn hush(&mut self) {
        if let Some(s) = self.stack.last_mut() {
            s.typing = false;
        }
    }

    /// `None`: this key means the same here as in a conversation.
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
                    // What came along with a key that leads to a line was typed for that line. After any other that
                    // led away, nobody can say what it was for.
                    let to_line = matches!(g, "i" | "n" | ":" | "/") && (self.typing() || self.seek.is_some());
                    if !rest.is_empty() && to_line {
                        return self.key(Key::Text(rest.to_string())).map(Some);
                    }
                    if *self.place() != place {
                        break;
                    }
                }
            }
            // Nobody pastes to move around.
            Key::Paste(t) => {
                self.speak("");
                self.editor().insert(t);
            }
            Key::Ctrl('d') => self.scroll(h / 2),
            Key::Ctrl('u') => self.scroll(-h / 2),
            Key::Ctrl('b') => self.scroll(2 - h),
            Key::Ctrl('p') => self.select(-1),
            Key::Ctrl('e') => self.scroll(1),
            Key::Ctrl('y') => self.scroll(-1),
            Key::Esc if *self.place() == Place::Desk => {
                let to = self.left.take().filter(|p| p.who().is_none_or(|w| self.m.get(w).is_some()));
                self.go(to.unwrap_or(Place::Start));
            }
            Key::Esc => self.back(),
            // These are for the line, and on a page there is none.
            Key::Tab if matches!(self.place(), Place::Code(..)) => self.tab()?,
            Key::Tab | Key::Backspace | Key::Delete | Key::NewLine | Key::Ctrl('a' | 'k' | 'w') => {}
            Key::WordLeft | Key::WordRight | Key::CutWordLeft | Key::CutWordRight => {}
            _ => return Ok(None),
        }
        Ok(Some(false))
    }

    fn letter(&mut self, g: &str) -> Result<bool, String> {
        let h = self.body_height() as isize;
        let desk = *self.place() == Place::Desk;
        match g {
            "j" => self.up(1),
            "k" => self.up(-1),
            "h" => self.back(),
            "l" => self.into(),
            "g" => self.scroll(isize::MIN / 2),
            "G" => self.scroll(isize::MAX / 2),
            " " | "f" => self.scroll((h - 2).max(1)),
            "b" => self.scroll(-(h - 2).max(1)),
            "d" => self.scroll(h / 2),
            "u" => self.scroll(-h / 2),
            // At the root of it all, that leaves. Work goes on.
            "q" if desk => return Ok(true),
            "q" => self.back(),
            "?" => self.go(Place::Help),
            ":" => self.speak("/"),
            "/" if desk => self.speak("/search "),
            "/" => {
                if let Some(s) = self.stack.last() {
                    let was = (s.scroll, s.sel.clone(), s.words.clone());
                    self.seek = Some(Seek { text: String::new(), was });
                }
            }
            "n" | "i" if desk => self.go(Place::Start),
            "n" => self.next_hit(1),
            "N" => self.next_hit(-1),
            "i" => self.speak(""),
            "e" if matches!(self.place(), Place::Code(..) | Place::Role(..)) => self.elsewhere(),
            "v" if matches!(self.place(), Place::Code(..)) => self.tab()?,
            _ => self.note = Some(format!("{g} does nothing here. {}", self.ways())),
        }
        Ok(false)
    }

    /// What there is instead of typing right away.
    fn ways(&self) -> String {
        match self.place() {
            Place::Desk => "n begins a thread · / finds · : a command · ? all keys".into(),
            p if p.who().is_some() => "i writes to the thread · / finds · : a command · ? all keys".into(),
            _ => "i writes · / finds · : a command · ? all keys".into(),
        }
    }

    // ---- finding a text on the page ----

    pub(super) fn seek_key(&mut self, k: Key) {
        let Some(seek) = &mut self.seek else { return };
        match k {
            Key::Text(t) => seek.text += &t,
            Key::Paste(t) => seek.text += t.lines().next().unwrap_or(""),
            // Back over the slash, as in vi.
            Key::Backspace if seek.text.is_empty() => return self.unseek(),
            Key::Backspace => {
                let to = clusters(&seek.text).next_back().map_or(0, |c| seek.text.len() - c.0.len());
                seek.text.truncate(to);
            }
            Key::Ctrl('u') => seek.text.clear(),
            Key::Enter => {
                self.seek = None;
                return;
            }
            // It was a command that he meant, as in a conversation.
            Key::Tab => {
                if let Some(v) = self.seek.as_ref().and_then(|s| self.is_command(&s.text)) {
                    self.unseek();
                    self.speak(&format!("/{v}"));
                }
                return;
            }
            Key::Down | Key::Ctrl('n') => return self.next_hit(1),
            Key::Up | Key::Ctrl('p') => return self.next_hit(-1),
            Key::Esc | Key::Ctrl('c') => return self.unseek(),
            _ => return,
        }
        let (text, from) = (seek.text.to_lowercase(), seek.was.0);
        let hits = self.hits(&text);
        let Some(s) = self.stack.last_mut() else { return };
        s.words = Some(text).filter(|t| !t.trim().is_empty());
        // The first one from where he was, and round to the top.
        s.hit = hits.iter().find(|r| **r >= from).or(hits.first()).copied();
        self.show_hit();
    }

    /// As if he had not looked.
    fn unseek(&mut self) {
        if let (Some(seek), Some(s)) = (self.seek.take(), self.stack.last_mut()) {
            (s.scroll, s.sel, s.words) = seek.was;
            s.hit = None;
        }
    }

    /// The rows with these words in them. Where they go on in the next row, it is the one they begin in.
    fn hits(&self, words: &str) -> Vec<usize> {
        let Some(page) = self.page().filter(|_| !words.trim().is_empty()) else { return Vec::new() };
        let text = |l: &view::Line| l.row.iter().map(|x| x.1.as_str()).collect::<String>().to_lowercase();
        let rows: Vec<String> = page.iter().map(text).collect();
        let next = |i: usize| rows.get(i + 1).map_or("", |r| r.trim_start());
        let has = |i: &usize| {
            rows[*i].contains(words)
                || (!next(*i).contains(words) && format!("{} {}", rows[*i].trim_end(), next(*i)).contains(words))
        };
        (0..rows.len()).filter(has).collect()
    }

    fn next_hit(&mut self, by: isize) {
        let Some(words) = self.stack.last().and_then(|s| s.words.clone()) else {
            self.note = Some("Nothing was looked for here yet. / finds a text on this page.".into());
            return;
        };
        let hits = self.hits(&words);
        let Some(s) = self.stack.last_mut() else { return };
        let at = s.hit.unwrap_or(s.scroll);
        // Round and round.
        s.hit = match by {
            1 => hits.iter().find(|r| **r > at).or(hits.first()).copied(),
            _ => hits.iter().rev().find(|r| **r < at).or(hits.last()).copied(),
        };
        self.show_hit();
    }

    /// Brings it onto the screen, and what can be chosen there goes along.
    fn show_hit(&mut self) {
        let Some(page) = self.page() else { return };
        let h = self.height_of(&page);
        let pin = self.pin(h);
        let Some(s) = self.stack.last_mut() else { return };
        let Some(at) = s.hit else { return };
        if at < s.scroll + pin || at >= s.scroll + h {
            s.scroll = at.saturating_sub((h / 3).max(pin)).min(page.len().saturating_sub(h));
        }
        if let Some(t) = page.get(at).and_then(|l| l.to.clone().or_else(|| l.links.first().map(|x| x.1.clone()))) {
            s.sel = Some(t);
        }
    }

    /// The row where he types it, and what is to be said of it.
    pub(super) fn seek_rows(&self, seek: &Seek) -> (Vec<Row>, (usize, usize)) {
        let hits = self.hits(&seek.text.to_lowercase());
        let at = self.stack.last().and_then(|s| s.hit).and_then(|h| hits.iter().position(|r| *r == h));
        let how = match (seek.text.trim().is_empty(), at) {
            (true, _) => "Type what to find on this page · Esc goes back · Ctrl-F looks everywhere".to_string(),
            (_, Some(i)) => {
                format!("{} of {} · Enter stays here, and then n and N go on · Esc goes back", i + 1, hits.len())
            }
            _ => "Not on this page · Esc goes back · Ctrl-F looks everywhere".into(),
        };
        let how = match self.is_command(&seek.text) {
            Some(v) => format!("Tab makes it the command /{v} · {how}"),
            None => how,
        };
        let line = vec![(S::Bold, "/ ".into()), (S::Plain, clean(&seek.text))];
        let at = row_width(&line);
        let hint = cut(&how, self.room());
        (vec![line, vec![(S::Dim, format!("  {hint}"))]], (0, at))
    }

    /// The command that a word he looks for could be. `/` begins one in a conversation.
    pub(super) fn is_command(&self, text: &str) -> Option<&'static str> {
        let word = text.trim();
        let fits = if word.len() < 2 { Vec::new() } else { self.fitting(word) };
        fits.iter().find(|v| v.name == word).or(fits.first()).map(|v| v.name)
    }

    // ---- what was typed before ----

    /// What he had begun before he went back through what he typed is not lost when he goes on from there.
    pub(super) fn keep_aside(&mut self) {
        let e = self.editor();
        e.back = 0;
        let begun = std::mem::take(&mut e.aside);
        if !begun.trim().is_empty() {
            self.history.push(begun);
        }
    }

    /// All he typed before, the latest last: in this thread or, where one would begin, what others began with.
    pub(super) fn past(&self) -> Vec<String> {
        let mut out: Vec<String> = match self.place().who().and_then(|w| self.m.get(w)) {
            Some(a) => a
                .entries
                .iter()
                .filter_map(|(_, e)| match e {
                    Entry::You { text, lead: false, .. } => Some(text.clone()),
                    _ => None,
                })
                .collect(),
            None => {
                let mut all: Vec<&Agent> = self.m.agents.iter().filter(|a| !a.is_helper()).collect();
                all.sort_by_key(|a| a.began);
                all.into_iter().map(|a| a.title.clone()).collect()
            }
        };
        out.extend(self.history.iter().cloned());
        // Each once, where it was said last.
        let mut seen = HashSet::new();
        let mut out: Vec<String> =
            out.into_iter().rev().filter(|t| !t.trim().is_empty() && seen.insert(t.clone())).collect();
        out.reverse();
        out
    }
}
