//! The menu used for all selections: a list that has focus while it is open. Typing filters it, ↑
//! and ↓ move the selection, Enter confirms, Tab marks a favorite and Escape goes back. The
//! complete description of the selected entry is shown below the list, so that the rows can
//! be short.

use crate::colors::ModelAccent;
use crate::text::{clean, cut, display_width, row_width, wrap_row, Row, S};

#[derive(Clone, Debug, PartialEq)]
pub enum MenuKind {
    Model,
    Effort,
    Delegate,
    Role,
    /// Any model at OpenRouter, followed by its providers.
    Catalogue,
    Providers(String),
    /// The input history.
    Past,
    /// The keys and commands.
    Help,
    /// The messages before which a copy of this thread can end.
    Fork(String),
    /// Backgrounded and concurrently active threads (and their active subagents).
    Background,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Item {
    /// The value used when it is selected.
    pub id: String,
    pub name: String,
    /// Additional columns. A column is truncated when there is not enough space, and the columns
    /// after it are dropped.
    pub cols: Vec<String>,
    /// The heading of its group, displayed while the list is not filtered.
    pub group: String,
    /// Whether the entry is marked as a favorite. The menu displays its `sign` for a marked entry.
    pub mark: bool,
    /// The current value.
    pub now: bool,
    /// The complete description, displayed when it is selected.
    pub about: Vec<(S, String)>,
    /// The levels that ← and → select, and the current one.
    pub levels: Vec<String>,
    pub level: usize,
    /// Why it cannot be selected.
    pub trouble: Option<String>,
    /// The permissions that selecting this entry would grant, if the user has to confirm
    /// them first.
    pub needs_consent: Option<String>,
    /// Always displayed regardless of the filter, because it leads to a different menu.
    pub opens_menu: bool,
    /// Optional model accent color for model and provider entries.
    pub accent: Option<ModelAccent>,
}

#[derive(Clone, Debug)]
pub struct Menu {
    pub what: MenuKind,
    pub title: String,
    pub text: String,
    pub items: Vec<Item>,
    /// The index of the selected entry among those that match.
    pub at: usize,
    /// The effect of pressing Enter again, if confirmation is required.
    pub confirmation: Option<String>,
    /// The relevant keys, most important first.
    pub keys: Vec<&'static str>,
    pub sign: &'static str,
    pub can_mark_favorites: bool,
    /// The name of the setting that ← and → change, such as the effort.
    pub level_name: &'static str,
    /// The entry displayed as selected when the menu was last drawn. Only this one can
    /// be confirmed.
    pub seen: Option<(String, usize)>,
    /// Why nothing can be selected at the moment. The menu can still be viewed.
    pub blocked_reason: Option<String>,
    /// When the confirmation was displayed, and whether it was completely visible.
    pub confirmation_shown: (u64, bool),
}

impl Menu {
    pub fn new(what: MenuKind, title: impl Into<String>, items: Vec<Item>) -> Self {
        let at = items.iter().position(|i| i.now).unwrap_or(0);
        let (title, keys) = (title.into(), vec!["Enter selects", "Esc closes"]);
        Self {
            what,
            title,
            text: String::new(),
            items,
            at,
            confirmation: None,
            keys,
            sign: "★",
            can_mark_favorites: false,
            level_name: "",
            seen: None,
            blocked_reason: None,
            confirmation_shown: (0, false),
        }
    }

    /// The entries that contain all words of the filter. An exact match comes first, followed by
    /// those whose names start with the filter.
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
                _ if i.opens_menu && name.contains(&text) => Some(4),
                _ if i.opens_menu => Some(5),
                _ if name.starts_with(&text) => Some(1),
                _ if name.contains(&text) => Some(2),
                _ => text
                    .split_whitespace()
                    .all(|w| all().contains(w))
                    .then_some(3),
            }
        };
        let mut all: Vec<(usize, &Item)> = self
            .items
            .iter()
            .filter_map(|i| Some((rank(i)?, i)))
            .collect();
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

    /// Select the entry with this ID, regardless of its position.
    pub fn go_to(&mut self, id: &str) {
        self.at = self.fits().iter().position(|i| i.id == id).unwrap_or(0);
    }

    pub fn go(&mut self, by: isize) {
        self.confirmation = None;
        self.at = self
            .at
            .saturating_add_signed(by)
            .min(self.fits().len().saturating_sub(1));
    }

    /// Change the filter. If it is empty, the current value is selected.
    pub fn type_in(&mut self, text: String) {
        self.confirmation = None;
        self.text = text;
        let now = self
            .fits()
            .iter()
            .position(|i| i.now)
            .filter(|_| self.text.trim().is_empty());
        self.at = now.unwrap_or(0);
    }

    /// Select the next or previous level of the selected entry.
    pub fn turn(&mut self, by: isize) {
        self.confirmation = None;
        if let Some(i) = self.marked_mut() {
            i.level = i
                .level
                .saturating_add_signed(by)
                .min(i.levels.len().saturating_sub(1));
        }
    }

    /// The menu in at most `height` rows, and the cursor position after the filter text.
    pub fn rows(
        &self,
        width: usize,
        height: usize,
        note: Option<&str>,
    ) -> (Vec<Row>, (usize, usize)) {
        let fits = self.fits();
        let title = cut(&self.title, width.saturating_sub(14));
        let typed = clean(&self.text);
        let mut head = vec![(S::Bold, format!("{title} ")), (S::Dim, "› ".into())];
        let at = row_width(&head) + display_width(&typed);
        let invite = if self.items.len() > 6 {
            "type to search"
        } else {
            ""
        };
        head.push(if typed.is_empty() {
            (S::Dim, invite.into())
        } else {
            (S::Plain, typed)
        });
        let mut foot = self.foot(width, note);
        if self.confirmation.is_some() {
            // The confirmation takes precedence over the list. It cannot be accepted unless it is
            // completely visible.
            if foot.len() + 2 > height {
                foot.remove(0);
            }
            if !self.confirmation_fits(width, height) {
                foot = vec![vec![(
                    S::Need,
                    cut(
                        "  This window is too small to show the full question.",
                        width,
                    ),
                )]];
            }
        }
        // If there is very little space, the selected entry and the action of Enter take precedence
        // over the list.
        if self.confirmation.is_none() {
            foot.truncate(height.saturating_sub(3).max(1));
        }
        let list_rows = height.saturating_sub(foot.len() + 1).max(1);
        let (list, here) = self.list(&fits, width);
        let from = (here + 1)
            .saturating_sub(list_rows.saturating_sub(1).max(1))
            .min(list.len().saturating_sub(list_rows));
        let visible_count = fits.iter().filter(|i| !i.opens_menu).count();
        let count = if list.len() > list_rows {
            format!(
                "{}/{visible_count}",
                (self.at + 1).min(visible_count.max(1))
            )
        } else {
            String::new()
        };
        let room = width.saturating_sub(row_width(&head) + display_width(&count) + 1);
        if !count.is_empty() && room > 0 {
            head.push((S::Plain, " ".repeat(room)));
            head.push((S::Dim, count));
        }
        let mut out = vec![head];
        out.extend(list.into_iter().skip(from).take(list_rows));
        out.extend(foot);
        (out, (0, at))
    }

    fn name_width(&self, width: usize) -> usize {
        self.items
            .iter()
            .map(|i| display_width(&i.name))
            .max()
            .unwrap_or(0)
            .min((width / 3).max(12))
    }

    /// The rows of the list, and the index of the selected one.
    fn list(&self, fits: &[&Item], width: usize) -> (Vec<Row>, usize) {
        if fits.is_empty() {
            return (vec![vec![(S::Dim, "  No matches.".into())]], 0);
        }
        // The column widths are based on all entries, so that they do not change while the user
        // is typing.
        let name = self.name_width(width);
        let columns = self.items.iter().map(|i| i.cols.len()).max().unwrap_or(0);
        let mut wide: Vec<usize> = (0..columns)
            .map(|c| {
                self.items
                    .iter()
                    .filter_map(|i| i.cols.get(c))
                    .map(|t| display_width(t))
                    .max()
                    .unwrap_or(0)
            })
            .collect();
        // At the right edge: the current value, and the level of the selected entry.
        let levels = self.items.iter().any(|i| i.levels.len() > 1);
        let turns = if width >= 80 {
            format!("{} ", self.level_name)
        } else {
            String::new()
        };
        let side = if levels { 17 + turns.len() } else { 6 };
        let marks = usize::from(self.can_mark_favorites || self.items.iter().any(|i| i.mark)) * 2;
        let room = width.saturating_sub(name + 4 + marks + side);
        // The first column adds the least information to the name, so omit it first.
        while wide.len() > 1
            && wide.iter().map(|n| n + 2).sum::<usize>() > room + wide[wide.len() - 1].min(room / 2)
        {
            let Some(c) = wide
                .iter()
                .position(|n| *n > 0)
                .filter(|c| c + 1 < wide.len())
            else {
                break;
            };
            wide[c] = 0;
        }
        let (mut out, mut here, mut group) = (Vec::new(), 0, "");
        for (n, i) in fits.iter().enumerate() {
            if self.text.trim().is_empty() && i.group != group {
                group = &i.group;
                if !group.is_empty() {
                    out.push(vec![(S::Dim, cut(&format!("  {group}"), width))]);
                }
            }
            let at = n == self.at;
            let mark = if i.mark { self.sign } else { " " };
            let name_style = match () {
                () if at => S::Here,
                () if i.trouble.is_some() => S::Dim,
                () => i.accent.map_or(S::Plain, S::Model),
            };
            let mut row: Row = vec![(S::Bold, if at { "› " } else { "  " }.into())];
            if marks > 0 {
                row.push((S::Bold, format!("{mark} ")));
            }
            row.push((name_style, cut(&clean(&i.name), name)));
            let mut to = 2 + marks + name + 2;
            for (c, text) in i
                .cols
                .iter()
                .enumerate()
                .filter(|(c, _)| wide.get(*c).is_some_and(|n| *n > 0))
            {
                // Reserve space at the right edge only for rows that use it.
                let edge = if at {
                    side
                } else if i.now {
                    6
                } else {
                    0
                };
                let left = (width.saturating_sub(edge + 1)).saturating_sub(to);
                if left < 6 {
                    break;
                }
                row.push((S::Plain, " ".repeat(to.saturating_sub(row_width(&row)))));
                row.push((S::Dim, cut(&clean(text), left)));
                to += wide[c] + 2;
            }
            let mut right = if i.now {
                "now".to_string()
            } else {
                String::new()
            };
            if at && i.levels.len() > 1 {
                let level = &i.levels[i.level.min(i.levels.len() - 1)];
                right = format!("{right}  {turns}‹ {level} ›").trim_start().into();
            }
            if !right.is_empty() {
                row.push((
                    S::Plain,
                    " ".repeat(
                        width
                            .saturating_sub(row_width(&row) + display_width(&right) + 1)
                            .max(1),
                    ),
                ));
                row.push((S::Bold, right));
            }
            if at {
                here = out.len();
            }
            out.push(row);
        }
        (out, here)
    }

    /// Whether the entire confirmation fits in this space.
    pub fn confirmation_fits(&self, width: usize, height: usize) -> bool {
        // The filter row and the selected entry are always displayed. The empty row above the
        // confirmation can be omitted.
        self.confirmation.is_some() && self.foot(width, None).len() < height
    }

    /// The description of the selected entry, followed by the action of Enter and the remaining
    /// keys.
    fn foot(&self, width: usize, note: Option<&str>) -> Vec<Row> {
        let mut out: Vec<Row> = vec![Row::new()];
        let room = width.saturating_sub(3).max(10);
        let mut say = |s: S, t: &str| {
            for row in wrap_row(&vec![(s, clean(t).replace('\n', " "))], room) {
                out.push([vec![(S::Plain, "  ".into())], row].concat());
            }
        };
        // Display only the confirmation, so that it is not overlooked.
        if let Some(sure) = &self.confirmation {
            say(S::Need, sure);
            say(S::Bold, "Enter confirms · Esc goes back");
            return out;
        }
        if let Some(i) = self.marked() {
            // Do not repeat information that is completely visible in the row.
            let beside = |t: &str| {
                matches!(&i.cols[..], [only] if only == t)
                    && display_width(t) + self.name_width(width) + 14 <= width
            };
            for (s, t) in i.about.iter().filter(|t| !t.1.is_empty() && !beside(&t.1)) {
                say(*s, t);
            }
            if let Some(why) = &i.trouble {
                say(S::Bad, why);
            }
        }
        if let Some(note) = note.or(self.blocked_reason.as_deref()) {
            say(S::Bold, note);
        }
        // As many complete key descriptions as fit in one row.
        let mut keys = String::new();
        for key in self
            .keys
            .iter()
            .filter(|k| self.blocked_reason.is_none() || !k.starts_with("Enter"))
        {
            let more = if keys.is_empty() {
                key.to_string()
            } else {
                format!("{keys} · {key}")
            };
            if display_width(&more) > room {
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
        let item = |n: &&str| Item {
            id: n.to_string(),
            name: n.to_string(),
            ..Item::default()
        };
        Menu::new(MenuKind::Model, "Model", names.iter().map(item).collect())
    }

    #[test]
    fn name_filter_prefers_an_exact_match() {
        let mut menu = menu(&["claude-old", "old-luna", "luna"]);
        menu.type_in("luna".into());
        assert_eq!(menu.marked().map(|i| i.id.as_str()), Some("luna"));
        menu.type_in("lu".into());
        assert_eq!(menu.marked().map(|i| i.id.as_str()), Some("luna"));
        menu.type_in("nothing".into());
        assert_eq!(menu.marked(), None);
    }

    #[test]
    fn typed_number_is_not_matched_as_a_prefix() {
        let mut menu = menu(&["10", "60", "120"]);
        menu.items.push(Item {
            id: "20".into(),
            name: "20".into(),
            opens_menu: true,
            ..Item::default()
        });
        menu.type_in("20".into());
        assert_eq!(menu.marked().map(|i| i.id.as_str()), Some("20"));
    }

    #[test]
    fn question_must_be_fully_visible_to_be_answered() {
        let mut menu = menu(&["one", "two", "three"]);
        menu.confirmation = Some(
            "This gives the role more than it has: ".to_string() + &"word ".repeat(30) + "end.",
        );
        for (w, h) in [
            (60, 4),
            (60, 5),
            (60, 6),
            (60, 7),
            (60, 20),
            (30, 9),
            (30, 12),
        ] {
            let (rows, _) = menu.rows(w, h, None);
            let text: String = rows.iter().flatten().map(|x| x.1.as_str()).collect();
            assert!(rows.len() <= h, "{w}x{h}: {text}");
            assert_eq!(
                menu.confirmation_fits(w, h),
                text.contains("end.") && text.contains("Enter confirms"),
                "{w}x{h}: {text}"
            );
            assert!(
                menu.confirmation_fits(w, h) || text.contains("too small"),
                "{w}x{h}: {text}"
            );
        }
        assert!(menu.confirmation_fits(60, 7) && !menu.confirmation_fits(60, 4));
    }

    #[test]
    fn selection_and_enter_hint_stay_visible() {
        let names: Vec<String> = (0..60).map(|n| format!("model-{n:02}")).collect();
        let mut menu = menu(&names.iter().map(String::as_str).collect::<Vec<_>>());
        for height in [5, 8, 14, 40] {
            for at in [0, 1, 30, 58, 59] {
                menu.at = at;
                let (rows, _) = menu.rows(60, height, None);
                let text: Vec<String> = rows
                    .iter()
                    .map(|r| r.iter().map(|x| x.1.as_str()).collect())
                    .collect();
                assert!(rows.len() <= height, "{height} {at}: {text:?}");
                assert!(
                    text.iter()
                        .any(|t| t.contains(&names[at]) && t.starts_with('›')),
                    "{height} {at}: {text:?}"
                );
                assert!(
                    text.iter().any(|t| t.contains("Enter")),
                    "{height} {at}: {text:?}"
                );
            }
        }
    }
}
