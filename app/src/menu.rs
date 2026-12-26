//! The one way to choose something: a list that has the keyboard while it is open. What he types narrows it, ↑↓ mark,
//! Enter takes the marked one, Tab marks one to keep, and Esc goes a step back. It says all of the marked one below the
//! list, so the rows above can stay short.

use crate::text::{clean, cut, row_width, width, wrap_row, Row, S};

/// What is being chosen.
#[derive(Clone, Debug, PartialEq)]
pub enum What {
    Model,
    Effort,
    Role,
    /// One setting of the role on the page.
    Setting(String),
    /// Any model at OpenRouter, and then who serves that one.
    Catalogue,
    Providers(String),
    /// What he typed before.
    Past,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Item {
    /// What it is called where it is used.
    pub id: String,
    pub name: String,
    /// Beside the name, each under the one above it. The last one is cut where there is no room.
    pub cols: Vec<String>,
    /// The heading it stands under while nothing is typed.
    pub group: String,
    /// `★` one he keeps, `✓` one of several that hold.
    pub mark: bool,
    /// What holds now.
    pub now: bool,
    /// Everything about it, whole, for when it is marked.
    pub about: Vec<(S, String)>,
    /// What ← and → choose from, and which one of it.
    pub levels: Vec<String>,
    pub level: usize,
    /// Why it cannot be taken.
    pub trouble: Option<String>,
    /// He has to say yes to this first.
    pub grows: Option<String>,
    /// It is there whatever he types, and leads on to something else.
    pub leads: bool,
}

#[derive(Clone, Debug)]
pub struct Menu {
    pub what: What,
    pub title: String,
    pub text: String,
    pub items: Vec<Item>,
    /// Which of those that fit is marked.
    pub at: usize,
    /// What Enter would do next, if he has to say so twice.
    pub sure: Option<String>,
    /// The keys worth knowing here, the most needed first.
    pub keys: Vec<&'static str>,
    pub sign: &'static str,
    /// Tab marks one.
    pub marks: bool,
    /// What ← and → change.
    pub turns: &'static str,
    /// What was marked when it was last painted: only that can be taken.
    pub seen: Option<(String, usize)>,
    /// Why nothing can be taken just now. It can be looked at all the same.
    pub closed: Option<String>,
    /// Since when the question stands there, and whether all of it was on the screen.
    pub asked: (u64, bool),
}

impl Menu {
    pub fn new(what: What, title: impl Into<String>, items: Vec<Item>) -> Self {
        let at = items.iter().position(|i| i.now).unwrap_or(0);
        let (title, keys) = (title.into(), vec!["Enter takes it", "Esc closes"]);
        Self {
            what,
            title,
            text: String::new(),
            items,
            at,
            sure: None,
            keys,
            sign: "★",
            marks: false,
            turns: "",
            seen: None,
            closed: None,
            asked: (0, false),
        }
    }

    /// Those that hold every word he typed. The one with just that name comes first, then those that begin so.
    pub fn fits(&self) -> Vec<&Item> {
        let text = self.text.trim().to_lowercase();
        if text.is_empty() {
            return self.items.iter().collect();
        }
        let rank = |i: &Item| {
            let name = i.name.to_lowercase();
            let all = || format!("{name} {} {}", i.cols.join(" "), i.group).to_lowercase();
            match () {
                _ if name == text => Some(0),
                _ if i.leads => Some(4),
                _ if name.starts_with(&text) => Some(1),
                _ if name.contains(&text) => Some(2),
                _ => text.split_whitespace().all(|w| all().contains(w)).then_some(3),
            }
        };
        let mut all: Vec<(usize, &Item)> = self.items.iter().filter_map(|i| Some((rank(i)?, i))).collect();
        all.sort_by_key(|x| x.0);
        all.into_iter().map(|x| x.1).collect()
    }

    pub fn marked(&self) -> Option<&Item> {
        self.fits().get(self.at).copied()
    }

    pub fn marked_mut(&mut self) -> Option<&mut Item> {
        let id = self.marked()?.id.clone();
        self.items.iter_mut().find(|i| i.id == id)
    }

    /// To the one with this id, wherever it stands by now.
    pub fn go_to(&mut self, id: &str) {
        self.at = self.fits().iter().position(|i| i.id == id).unwrap_or(0);
    }

    pub fn go(&mut self, by: isize) {
        self.sure = None;
        self.at = self.at.saturating_add_signed(by).min(self.fits().len().saturating_sub(1));
    }

    /// Other words. While there are none, what holds now is marked.
    pub fn type_in(&mut self, text: String) {
        self.sure = None;
        self.text = text;
        let now = self.fits().iter().position(|i| i.now).filter(|_| self.text.trim().is_empty());
        self.at = now.unwrap_or(0);
    }

    /// The next level of the marked one, or the one before it.
    pub fn turn(&mut self, by: isize) {
        self.sure = None;
        if let Some(i) = self.marked_mut() {
            i.level = i.level.saturating_add_signed(by).min(i.levels.len().saturating_sub(1));
        }
    }

    /// All of it in at most `h` rows, and where the cursor stands: behind what he types.
    pub fn rows(&self, w: usize, h: usize, note: Option<&str>) -> (Vec<Row>, (usize, usize)) {
        let fits = self.fits();
        let title = cut(&self.title, w.saturating_sub(14));
        let typed = clean(&self.text);
        let mut head = vec![(S::Bold, format!("{title} ")), (S::Dim, "› ".into())];
        let at = row_width(&head) + width(&typed);
        let invite = if self.items.len() > 6 { "type to find" } else { "" };
        head.push(if typed.is_empty() { (S::Dim, invite.into()) } else { (S::Plain, typed) });
        let mut foot = self.foot(w, note);
        if self.sure.is_some() {
            // Before the list, the question: nobody says yes to half of it.
            if foot.len() + 2 > h {
                foot.remove(0);
            }
            if !self.asks_whole(w, h) {
                foot = vec![vec![(S::Need, cut("  This window is too low for what that means.", w))]];
            }
        }
        // Where there is next to no room, what is marked and what Enter does are worth more than the list.
        if self.sure.is_none() {
            foot.truncate(h.saturating_sub(3).max(1));
        }
        let most = h.saturating_sub(foot.len() + 1).max(1);
        let (list, here) = self.list(&fits, w);
        let from = (here + 1).saturating_sub(most.saturating_sub(1).max(1)).min(list.len().saturating_sub(most));
        let n = fits.iter().filter(|i| !i.leads).count();
        let count = if list.len() > most { format!("{}/{n}", (self.at + 1).min(n.max(1))) } else { String::new() };
        let room = w.saturating_sub(row_width(&head) + width(&count) + 1);
        if !count.is_empty() && room > 0 {
            head.push((S::Plain, " ".repeat(room)));
            head.push((S::Dim, count));
        }
        let mut out = vec![head];
        out.extend(list.into_iter().skip(from).take(most));
        out.extend(foot);
        (out, (0, at))
    }

    fn name_width(&self, w: usize) -> usize {
        self.items.iter().map(|i| width(&i.name)).max().unwrap_or(0).min((w / 3).max(12))
    }

    /// The rows of the list, and which one is marked.
    fn list(&self, fits: &[&Item], w: usize) -> (Vec<Row>, usize) {
        if fits.is_empty() {
            return (vec![vec![(S::Dim, "  Nothing here has that in it.".into())]], 0);
        }
        // The columns are as wide as all of them need, so that nothing moves while he types.
        let name = self.name_width(w);
        let columns = self.items.iter().map(|i| i.cols.len()).max().unwrap_or(0);
        let mut wide: Vec<usize> = (0..columns)
            .map(|c| self.items.iter().filter_map(|i| i.cols.get(c)).map(|t| width(t)).max().unwrap_or(0))
            .collect();
        // At the right edge: what holds now, and the level of the marked one.
        let levels = self.items.iter().any(|i| i.levels.len() > 1);
        let turns = if w >= 80 { format!("{} ", self.turns) } else { String::new() };
        let side = if levels { 17 + turns.len() } else { 6 };
        let marks = usize::from(self.marks || self.items.iter().any(|i| i.mark)) * 2;
        let room = w.saturating_sub(name + 4 + marks + side);
        // What comes first says least that the name does not.
        while wide.len() > 1 && wide.iter().map(|n| n + 2).sum::<usize>() > room + wide[wide.len() - 1].min(room / 2) {
            let Some(c) = wide.iter().position(|n| *n > 0).filter(|c| c + 1 < wide.len()) else { break };
            wide[c] = 0;
        }
        let (mut out, mut here, mut group) = (Vec::new(), 0, "");
        for (n, i) in fits.iter().enumerate() {
            if self.text.trim().is_empty() && i.group != group {
                group = &i.group;
                if !group.is_empty() {
                    out.push(vec![(S::Dim, cut(&format!("  {group}"), w))]);
                }
            }
            let at = n == self.at;
            let mark = if i.mark { self.sign } else { " " };
            let name_style = match () {
                () if at => S::Here,
                () if i.trouble.is_some() => S::Dim,
                () => S::Plain,
            };
            let mut row: Row = vec![(S::Bold, if at { "› " } else { "  " }.into())];
            if marks > 0 {
                row.push((S::Bold, format!("{mark} ")));
            }
            row.push((name_style, cut(&clean(&i.name), name)));
            let mut to = 2 + marks + name + 2;
            for (c, text) in i.cols.iter().enumerate().filter(|(c, _)| wide.get(*c).is_some_and(|n| *n > 0)) {
                // Only a row that says something at the right edge leaves room for it.
                let edge = if at {
                    side
                } else if i.now {
                    6
                } else {
                    0
                };
                let left = (w.saturating_sub(edge + 1)).saturating_sub(to);
                if left < 6 {
                    break;
                }
                row.push((S::Plain, " ".repeat(to.saturating_sub(row_width(&row)))));
                row.push((S::Dim, cut(&clean(text), left)));
                to += wide[c] + 2;
            }
            let mut right = if i.now { "now".to_string() } else { String::new() };
            if at && i.levels.len() > 1 {
                let level = &i.levels[i.level.min(i.levels.len() - 1)];
                right = format!("{right}  {turns}‹ {level} ›").trim_start().into();
            }
            if !right.is_empty() {
                row.push((S::Plain, " ".repeat(w.saturating_sub(row_width(&row) + width(&right) + 1).max(1))));
                row.push((S::Bold, right));
            }
            if at {
                here = out.len();
            }
            out.push(row);
        }
        (out, here)
    }

    /// Whether he can read the whole question in this room.
    pub fn asks_whole(&self, w: usize, h: usize) -> bool {
        // The row where he types and the marked one stay, and the blank one above the question does not have to.
        self.sure.is_some() && self.foot(w, None).len() < h
    }

    /// All about the marked one, then what Enter does and the other keys.
    fn foot(&self, w: usize, note: Option<&str>) -> Vec<Row> {
        let mut out: Vec<Row> = vec![Row::new()];
        let room = w.saturating_sub(3).max(10);
        let mut say = |s: S, t: &str| {
            for r in wrap_row(&vec![(s, clean(t).replace('\n', " "))], room) {
                out.push([vec![(S::Plain, "  ".into())], r].concat());
            }
        };
        // The question alone, so that nothing else is read instead of it.
        if let Some(sure) = &self.sure {
            say(S::Need, sure);
            say(S::Bold, "Enter says yes · Esc goes back");
            return out;
        }
        if let Some(i) = self.marked() {
            // What stands whole beside its name is not said again.
            let beside =
                |t: &str| matches!(&i.cols[..], [only] if only == t) && width(t) + self.name_width(w) + 14 <= w;
            for (s, t) in i.about.iter().filter(|t| !t.1.is_empty() && !beside(&t.1)) {
                say(*s, t);
            }
            if let Some(why) = &i.trouble {
                say(S::Bad, why);
            }
        }
        if let Some(note) = note.or(self.closed.as_deref()) {
            say(S::Bold, note);
        }
        // Whole keys, as many as one row holds.
        let mut keys = String::new();
        for k in self.keys.iter().filter(|k| self.closed.is_none() || !k.starts_with("Enter")) {
            let more = if keys.is_empty() { k.to_string() } else { format!("{keys} · {k}") };
            if width(&more) > room {
                break;
            }
            keys = more;
        }
        say(S::Dim, &keys);
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn menu(names: &[&str]) -> Menu {
        let item = |n: &&str| Item { id: n.to_string(), name: n.to_string(), ..Item::default() };
        Menu::new(What::Model, "Model", names.iter().map(item).collect())
    }

    #[test]
    fn a_name_that_is_part_of_another_is_not_taken_for_it() {
        let mut m = menu(&["claude-old", "old-luna", "luna"]);
        m.type_in("luna".into());
        assert_eq!(m.marked().map(|i| i.id.as_str()), Some("luna"));
        m.type_in("lu".into());
        assert_eq!(m.marked().map(|i| i.id.as_str()), Some("luna"));
        m.type_in("nothing".into());
        assert_eq!(m.marked(), None);
    }

    #[test]
    fn a_number_he_types_is_not_taken_for_a_longer_one() {
        let mut m = menu(&["10", "60", "120"]);
        m.items.push(Item { id: "20".into(), name: "20".into(), leads: true, ..Item::default() });
        m.type_in("20".into());
        assert_eq!(m.marked().map(|i| i.id.as_str()), Some("20"));
    }

    #[test]
    fn a_question_is_shown_whole_or_cannot_be_answered() {
        let mut m = menu(&["one", "two", "three"]);
        m.sure = Some("This gives the role more than it has: ".to_string() + &"word ".repeat(30) + "end.");
        for (w, h) in [(60, 4), (60, 5), (60, 6), (60, 7), (60, 20), (30, 9), (30, 12)] {
            let (rows, _) = m.rows(w, h, None);
            let text: String = rows.iter().flatten().map(|x| x.1.as_str()).collect();
            assert!(rows.len() <= h, "{w}x{h}: {text}");
            assert_eq!(m.asks_whole(w, h), text.contains("end.") && text.contains("Enter says"), "{w}x{h}: {text}");
            assert!(m.asks_whole(w, h) || text.contains("too low"), "{w}x{h}: {text}");
        }
        assert!(m.asks_whole(60, 7) && !m.asks_whole(60, 4));
    }

    #[test]
    fn the_marked_one_and_what_enter_does_stay_in_sight() {
        let names: Vec<String> = (0..60).map(|n| format!("model-{n:02}")).collect();
        let mut m = menu(&names.iter().map(String::as_str).collect::<Vec<_>>());
        for h in [5, 8, 14, 40] {
            for at in [0, 1, 30, 58, 59] {
                m.at = at;
                let (rows, _) = m.rows(60, h, None);
                let text: Vec<String> = rows.iter().map(|r| r.iter().map(|x| x.1.as_str()).collect()).collect();
                assert!(rows.len() <= h, "{h} {at}: {text:?}");
                assert!(text.iter().any(|t| t.contains(&names[at]) && t.starts_with('›')), "{h} {at}: {text:?}");
                assert!(text.iter().any(|t| t.contains("Enter")), "{h} {at}: {text:?}");
            }
        }
    }
}
