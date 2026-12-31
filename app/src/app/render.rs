//! Rendering of conversations, pages, command palettes, status lines, and menus.

use super::*;

impl App {
    /// A command that is still being typed.
    pub(super) fn bare_command(&self) -> Option<&str> {
        self.line()
            .strip_prefix('/')
            .filter(|w| !w.contains(char::is_whitespace) && picture::is_command(self.line()))
    }

    pub(super) fn matching_commands(&self, word: &str) -> Vec<&'static Verb> {
        self.verbs()
            .into_iter()
            .filter(|v| v.name.starts_with(word))
            .collect()
    }

    /// The index of the selected command: the user's selection, an exact match, or the first one.
    pub(super) fn selected_command(&self, word: &str, fits: &[&Verb]) -> usize {
        // As in other programs, although `/queue` is listed first.
        let word = if word == "q" { "quit" } else { word };
        self.selected_index
            .or_else(|| fits.iter().position(|v| v.name == word))
            .unwrap_or(0)
    }

    /// Whether there is a list below the input line that ↑ and ↓ navigate.
    pub(super) fn has_command_list(&self) -> bool {
        self.bare_command().is_some()
            || self.line().starts_with("/search ")
            || with_argument(self.line()).is_some()
            || self.at_file_palette().is_some()
    }

    /// Active `@file` completion list shown below the input line, when typing `@` or `@prefix` (or
    /// a path prefix with `/`).
    pub(super) fn at_file_palette(&self) -> Option<(usize, String, Vec<String>)> {
        let editor = self.drafts.get(&self.draft_key())?;
        let before = &editor.text[..editor.at];
        let at_trigger = before
            .rsplit(char::is_whitespace)
            .next()
            .is_some_and(|tok| tok.starts_with('@'));
        self.file_start(false)
            .filter(|(_, start, _)| at_trigger || !start.is_empty())
    }

    /// The thread to which `/model` applies.
    pub(super) fn model_of(&self) -> Option<&Agent> {
        self.m.get(self.destination().who()?)
    }

    /// The models that match the text after `/with`.
    pub(super) fn choosing(&self, line: &str) -> Option<Vec<Choice>> {
        with_argument(line).map(|(_, part)| self.routes(part))
    }

    /// The index of the selected model: the user's selection, an exact match, or the current model.
    /// This prevents accidental selection by pressing Enter quickly or by a name that is part of
    /// another one.
    pub(super) fn at(&self, part: &str, all: &[Choice]) -> usize {
        let part = part.trim();
        let now = |c: &Choice| part.is_empty() && (c.selected || c.current);
        self.selected_index
            .or_else(|| all.iter().position(|c| c.name == part || now(c)))
            .unwrap_or(0)
    }

    pub(super) fn routes(&self, part: &str) -> Vec<Choice> {
        let agent = self.model_of();
        let mut all = self.world.routes(agent.map_or("", |agent| &agent.who));
        let part = part.trim().to_lowercase();
        all.retain(|route| {
            route.name.contains(&part) || route.about.to_lowercase().contains(&part)
        });
        for route in &mut all {
            route.current |= agent.is_some_and(|agent| agent.route == route.name);
        }
        // Preserve the order defined by the role, but list unusable models last.
        all.sort_by_key(|route| route.trouble.is_some() && !route.current);
        all
    }

    /// The entry displayed as selected. `paint` selects the first one by default. If the selected
    /// entry no longer exists, none is selected.
    pub(super) fn chosen(&self, found: &[(Row, Target)]) -> Option<usize> {
        found
            .iter()
            .position(|(_, target)| Some(target) == self.selected_result.as_ref())
    }

    pub(super) fn found(&self, query: &str) -> Vec<(Row, Target)> {
        let file = match self.destination() {
            Destination::Code(_, path) => Some(path.as_str()),
            _ => None,
        };
        view::jump(&self.m, self.destination().who(), file, query, self.term.w)
    }

    /// A file name being typed: its start, the text so far and the matching files. It is either an
    /// `@name` or the beginning of a path. `any`: also accept a name without a slash.
    pub(super) fn file_start(&self, any: bool) -> Option<(usize, String, Vec<String>)> {
        let editor = self.drafts.get(&self.draft_key())?;
        // The thread may use a different directory.
        let who = self.destination().who().and_then(|who| self.m.get(who));
        if who
            .and_then(|agent| agent.folder.as_deref())
            .is_some_and(|folder| !crate::code::starts_in(folder))
        {
            return None;
        }
        let before = &editor.text[..editor.at];
        let last = before.rfind(char::is_whitespace);
        let at = last.map_or(0, |index| {
            index + before[index..].chars().next().map_or(1, char::len_utf8)
        });
        let bare = before[at..].trim_start_matches(['(', '"', '\'', '`']);
        let (word, fits) = match before[at..].strip_prefix('@') {
            Some(word) => (word, crate::code::complete(word)),
            None if picture::is_command(&editor.text)
                || bare.is_empty()
                || !(any || bare.contains('/')) =>
            {
                return None
            }
            None => (bare, crate::code::begin_with(bare)),
        };
        // If the name is already complete, only the space after it is missing.
        let left = !fits.is_empty() && (any || fits != [word]);
        left.then(|| (editor.at - word.len(), word.to_string(), fits))
    }

    // ---- drawing ----

    pub(super) fn palette(&self) -> Vec<Row> {
        let line = self.line();
        if let Some((.., fits)) = self.at_file_palette() {
            let pick = self.selected_index.map(|i| i.min(fits.len().min(6) - 1));
            let mut out: Vec<Row> = fits
                .iter()
                .take(6)
                .enumerate()
                .map(|(i, f)| {
                    let row = vec![(S::Plain, "  ".to_string()), (S::Dim, f.clone())];
                    if pick == Some(i) {
                        selected(row, false)
                    } else {
                        row
                    }
                })
                .collect();
            if fits.len() > 6 {
                out.push(vec![(
                    S::Dim,
                    format!("  {} more · ↑ ↓ select · Tab completes", fits.len() - 6),
                )]);
            }
            return out;
        }
        if let Some(choices) = self.choosing(line) {
            let pick = self.at(list_filter(line), &choices);
            let mut all: Vec<Vec<Row>> = Vec::new();
            let words = "  · answers now";
            for (i, r) in choices.into_iter().enumerate() {
                let now = match &r.changed {
                    _ if r.current => words.to_string(),
                    Some(what) => format!("  · has changed: {}", clean(what)),
                    None => String::new(),
                };
                let name_style = if r.trouble.is_some() {
                    S::Dim
                } else {
                    crate::text::model_style_for(&r.name, &r.model, S::Plain)
                };
                let row = vec![
                    (S::Plain, "  ".to_string()),
                    (name_style, r.name.clone()),
                    (S::Dim, now),
                ];
                let mut rows = vec![if i == pick { selected(row, false) } else { row }];
                // Never truncated, because the provider and billing are essential for the decision.
                if !r.about.is_empty() {
                    let about = vec![(
                        if r.trouble.is_some() { S::Bad } else { S::Dim },
                        clean(&r.about).replace('\n', " "),
                    )];
                    for row in wrap_row(&about, self.term.w.saturating_sub(5)) {
                        rows.push([vec![(S::Plain, "    ".to_string())], row].concat());
                    }
                }
                all.push(rows);
            }
            // Show as many rows as fit, always including the selected one.
            let max_rows = (self.term.h / 2).max(3);
            let mut from = 0;
            while from < pick
                && all[from..=pick.min(all.len() - 1)]
                    .iter()
                    .map(Vec::len)
                    .sum::<usize>()
                    > max_rows
            {
                from += 1;
            }
            let (count, mut out) = (all.len(), Vec::new());
            let mut shown = from;
            for rows in all.into_iter().skip(from) {
                if !out.is_empty() && out.len() + rows.len() > max_rows {
                    break;
                }
                out.extend(rows);
                shown += 1;
            }
            if from > 0 || shown < count {
                out.push(vec![(
                    S::Dim,
                    format!(
                        "  {} more · ↑ ↓, or type a part of a name",
                        count - (shown - from)
                    ),
                )]);
            }
            return out;
        }
        if let Some(query) = line
            .strip_prefix("/search ")
            .filter(|q| !q.trim().is_empty())
        {
            let found = self.found(query);
            let max_rows = (self.term.h / 3).clamp(3, 9);
            let at = self.chosen(&found);
            let from = at.map_or(0, |i| (i + 1).saturating_sub(max_rows));
            let mut out: Vec<Row> = found
                .iter()
                .enumerate()
                .skip(from)
                .take(max_rows)
                .map(|(i, (r, _))| {
                    if Some(i) == at {
                        selected(r.clone(), false)
                    } else {
                        r.clone()
                    }
                })
                .collect();
            if found.len() > from + max_rows {
                out.push(vec![(
                    S::Dim,
                    format!("  {} more", found.len() - from - max_rows),
                )]);
            }
            return out;
        }
        let Some(word) = self.bare_command() else {
            return Vec::new();
        };
        let fits = self.matching_commands(word);
        let max_rows = (self.term.h / 3).clamp(3, 12);
        let at = self.selected_command(word, &fits);
        let head = |v: &Verb| format!("/{} {}", v.name, v.args);
        // Show the complete description of the only match.
        if let [v] = fits[..] {
            let head = format!("  {:<20} ", head(v));
            let rows = wrap_row(
                &vec![(S::Dim, v.does.to_string())],
                self.term.w.saturating_sub(head.len()).max(20),
            );
            let blank = " ".repeat(head.len());
            let row = |(i, r): (usize, Row)| {
                [
                    vec![(S::Plain, if i == 0 { &head } else { &blank }.clone())],
                    r,
                ]
                .concat()
            };
            return rows.into_iter().enumerate().map(row).collect();
        }
        let from = (at + 1).saturating_sub(max_rows);
        let widest = fits
            .iter()
            .map(|v| head(v).len())
            .max()
            .unwrap_or(0)
            .clamp(18, 26);
        let row = |(i, v): (usize, &&Verb)| {
            let head = head(v);
            let pad = widest.saturating_sub(head.len()) + 2;
            let room = self.term.w.saturating_sub(head.len() + pad + 3);
            let row = vec![
                (S::Plain, "  ".into()),
                (S::Plain, head),
                (S::Dim, " ".repeat(pad) + &cut(v.does, room)),
            ];
            if i == at {
                selected(row, false)
            } else {
                row
            }
        };
        let mut out: Vec<Row> = fits
            .iter()
            .enumerate()
            .skip(from)
            .take(max_rows)
            .map(row)
            .collect();
        if fits.len() > max_rows {
            out.push(vec![(
                S::Dim,
                format!("  {} of {} · ↑ ↓, or type more of it", at + 1, fits.len()),
            )]);
        }
        out
    }

    /// The maximum width of a row below the input line.
    pub(super) fn room(&self) -> usize {
        self.term.w.saturating_sub(2)
    }

    /// The number of rows for a menu. It never covers all of the page to which it applies.
    pub(super) fn menu_room(&self) -> usize {
        (self.term.h * 3 / 4)
            .clamp(6, 34)
            .min(self.term.h.saturating_sub(2))
    }

    pub(super) fn bottom(&self) -> (Vec<Row>, (usize, usize)) {
        if let Some(m) = self.menus.last() {
            let (rows, cur) = m.rows(self.term.w, self.menu_room(), self.note.as_deref());
            let mut out = if self.term.h >= 12 {
                vec![self.separator()]
            } else {
                Vec::new()
            };
            let at = (out.len() + cur.0, cur.1);
            out.extend(rows);
            return (out, at);
        }
        if self.role_editor.confirm.is_some() {
            return self.role_confirm_bottom();
        }
        if self.mcp_confirm.is_some() {
            return self.mcp_confirm_bottom();
        }
        if self.role_switch_confirm.is_some() {
            return self.role_switch_bottom();
        }
        let mut out =
            if self.separator_shows_context() || (self.term.h >= 8 && !self.is_conversation()) {
                vec![self.separator()]
            } else {
                Vec::new()
            };
        out.extend(self.palette());
        let prompt = self
            .destination()
            .who()
            .and_then(|w| self.m.get(w))
            .map_or(S::Bold, |a| S::YarnBold(a.color));
        let mut editor = self
            .drafts
            .get(&self.draft_key())
            .cloned()
            .unwrap_or_default();
        if let Some(a) = self
            .destination()
            .who()
            .and_then(|w| self.m.get(w))
            .filter(|a| editor.text.is_empty() && !a.draft.is_empty())
        {
            editor.set(&a.draft);
        }
        let mut at = (out.len(), 0);
        if let Some(seek) = &self.page_search {
            let (rows, cur) = self.search_rows(seek);
            out.extend(rows);
            return (out, (at.0 + cur.0, cur.1));
        }
        // The input line is displayed only when it has focus.
        if self.typing() {
            let (rows, cur) = editor.rows(
                self.term.w,
                (self.term.h / 3).max(1),
                prompt,
                &self.placeholder(),
            );
            at = (out.len() + cur.0, cur.1);
            out.extend(rows);
        }
        if !self.typing()
            && matches!(self.destination(), Destination::Role(..))
            && self.role_editor.confirm.is_none()
            && !self.role_editor.pending.is_empty()
        {
            let summary = view::pending_summary(&self.role, &self.role_editor.pending);
            for line in wrap_row(&vec![(S::Need, clean(&summary))], self.room()) {
                let mut row = vec![(S::Plain, "  ".to_string())];
                row.extend(line);
                out.push(row);
            }
        }
        let hint = self
            .note
            .clone()
            .unwrap_or_else(|| self.available_action(false).1);
        let style = if self.note.is_some() { S::Bold } else { S::Dim };
        let mut hint = wrap_row(&vec![(style, clean(&hint).replace('\n', " "))], self.room());
        // The age of the data is less important than the available actions.
        if let (Some(at), true, [only]) = (self.as_of(), self.line().is_empty(), hint.as_slice()) {
            if row_width(only) + display_width(&at) + 2 <= self.room() {
                hint = spread(only.clone(), vec![(S::Dim, at)], self.room());
            }
        }
        for line in hint {
            let mut row = vec![(S::Plain, "  ".to_string())];
            row.extend(line);
            out.push(row);
        }
        if let Some(notice) = self.web_without_search_hint() {
            for line in wrap_row(&vec![(S::Dim, notice)], self.room()) {
                let mut row = vec![(S::Plain, "  ".to_string())];
                row.extend(line);
                out.push(row);
            }
        }
        out.extend(
            self.status_line()
                .into_iter()
                .map(|r| [vec![(S::Plain, "  ".to_string())], r].concat()),
        );
        (out, at)
    }

    /// The rows of the unified permission confirmation for saving a role.
    pub(super) fn role_confirm_rows(&self, width: usize) -> Vec<Row> {
        let Some(confirm) = &self.role_editor.confirm else {
            return Vec::new();
        };
        let name = match self.destination() {
            Destination::Role(who, name) => who.as_deref().unwrap_or(name),
            _ => return Vec::new(),
        };
        let room = width.saturating_sub(2).max(10);
        let mut out = Vec::new();
        let mut say = |style: S, text: &str| {
            for row in wrap_row(&vec![(style, clean(text))], room) {
                let mut line = vec![(S::Plain, "  ".to_string())];
                line.extend(row);
                out.push(line);
            }
        };
        if let Some(thread) = &confirm.thread {
            let head = if confirm.preview.adds_permissions.is_empty() {
                format!("This changes thread {thread}:")
            } else {
                format!("This gives thread {thread} additional permissions:")
            };
            say(S::Need, &head);
        } else {
            say(
                S::Need,
                &format!("This gives role {name} additional permissions:"),
            );
        }
        for permission in &confirm.preview.adds_permissions {
            say(S::Need, &format!("  • {permission}"));
        }
        for extra in &confirm.extras {
            say(S::Need, &format!("  • {extra}"));
        }
        if confirm.thread.is_none() {
            if !confirm.preview.pruned.is_empty() {
                say(
                    S::Dim,
                    &format!("Also pruned: {}", confirm.preview.pruned.join(", ")),
                );
            }
            if !confirm.preview.followers.is_empty() {
                say(
                    S::Dim,
                    &format!(
                        "Also applies to inheriting roles: {}",
                        confirm.preview.followers.join(", ")
                    ),
                );
            }
            if !confirm.preview.is_user_role {
                say(
                    S::Plain,
                    &format!(
                        "Saving settings writes ~/.config/skein/roles/{name}.json. Skein keeps updating the built-in prompt until you edit the prompt itself."
                    ),
                );
            }
        }
        say(S::Bold, "Enter saves all changes · Esc goes back");
        out
    }

    pub(super) fn role_confirm_fits(&self, width: usize, height: usize) -> bool {
        let rows = self.role_confirm_rows(width);
        rows.len() < height && rows.iter().all(|row| row_width(row) <= width)
    }

    fn role_confirm_bottom(&self) -> (Vec<Row>, (usize, usize)) {
        let rows = self.role_confirm_rows(self.term.w);
        let mut out = Vec::new();
        if self.term.h >= 12 {
            out.push(self.separator());
        }
        if self.role_confirm_fits(self.term.w, self.term.h) {
            out.extend(rows);
        } else {
            let message = "This window is too small to show the full permission confirmation.";
            out.push(vec![(S::Need, cut(message, self.term.w))]);
        }
        (out, (0, 0))
    }

    /// The rows of the confirmation for approving a local stdio MCP server.
    pub(super) fn mcp_confirm_rows(&self, width: usize) -> Vec<Row> {
        let Some(confirm) = &self.mcp_confirm else {
            return Vec::new();
        };
        let room = width.saturating_sub(2).max(10);
        let mut out = Vec::new();
        let mut say = |style: S, text: &str| {
            for row in wrap_row(&vec![(style, crate::text::one_line(text))], room) {
                let mut line = vec![(S::Plain, "  ".to_string())];
                line.extend(row);
                out.push(line);
            }
        };
        say(
            S::Need,
            &format!(
                "Approve local stdio MCP server {}?",
                crate::text::one_line(&confirm.server)
            ),
        );
        say(
            S::Need,
            "Runs inside zero-network Seatbelt sandbox with no Skein credentials.",
        );
        say(S::Bold, "Enter approves · Esc cancels");
        say(
            S::Plain,
            &format!("command: {}", crate::text::one_line(&confirm.command)),
        );
        let args = if confirm.args.is_empty() {
            "(none)".to_string()
        } else {
            confirm
                .args
                .iter()
                .map(|arg| {
                    let s = crate::text::one_line(arg);
                    if s.is_empty() || s.chars().any(char::is_whitespace) {
                        format!("{s:?}")
                    } else {
                        s
                    }
                })
                .collect::<Vec<_>>()
                .join(" ")
        };
        say(S::Plain, &format!("args: {args}"));
        let env_allow = if confirm.env_allow.is_empty() {
            "(none)".to_string()
        } else {
            confirm
                .env_allow
                .iter()
                .map(|name| crate::text::one_line(name))
                .collect::<Vec<_>>()
                .join(", ")
        };
        say(S::Plain, &format!("env_allow: {env_allow}"));
        say(
            S::Plain,
            &format!(
                "timeout: {} s · max_output: {} bytes",
                confirm.timeout_seconds, confirm.max_output_bytes
            ),
        );
        say(S::Dim, "Enter approves · Esc cancels");
        out
    }

    pub(super) fn mcp_confirm_fits(&self, width: usize, height: usize) -> bool {
        let rows = self.mcp_confirm_rows(width);
        rows.len() < height && rows.iter().all(|row| row_width(row) <= width)
    }

    fn mcp_confirm_bottom(&self) -> (Vec<Row>, (usize, usize)) {
        let rows = self.mcp_confirm_rows(self.term.w);
        let mut out = Vec::new();
        if self.term.h >= 12 {
            out.push(self.separator());
        }
        if self.mcp_confirm_fits(self.term.w, self.term.h) {
            out.extend(rows);
        } else {
            let message = "This window is too small to show the full approval confirmation.";
            out.push(vec![(S::Need, cut(message, self.term.w))]);
        }
        (out, (0, 0))
    }

    /// The rows of the inline confirmation for forking an existing conversation into another role.
    pub(super) fn role_switch_rows(&self, width: usize) -> Vec<Row> {
        let Some(confirm) = &self.role_switch_confirm else {
            return Vec::new();
        };
        let room = width.saturating_sub(2).max(10);
        let mut out = Vec::new();
        let mut say = |style: S, text: &str| {
            for row in wrap_row(&vec![(style, crate::text::one_line(text))], room) {
                let mut line = vec![(S::Plain, "  ".to_string())];
                line.extend(row);
                out.push(line);
            }
        };
        let head_style = if confirm.escalates { S::Need } else { S::Bold };
        say(
            head_style,
            &format!(
                "Fork {} from role {} into role {}?",
                confirm.who, confirm.from_role, confirm.to_role
            ),
        );
        say(head_style, &confirm.permission_delta);
        if let Some(route_notice) = &confirm.route_notice {
            say(S::Need, route_notice);
        }
        if !confirm.to_about.is_empty() {
            say(S::Dim, &confirm.to_about);
        }
        say(
            S::Dim,
            &format!(
                "A thread keeps its role, so this creates a copy. {} itself is unchanged.",
                confirm.who
            ),
        );
        say(
            S::Bold,
            "Enter applies this role · Shift-Tab next role · Esc cancels",
        );
        out
    }

    pub(super) fn role_switch_fits(&self, width: usize, height: usize) -> bool {
        let rows = self.role_switch_rows(width);
        rows.len() < height && rows.iter().all(|row| row_width(row) <= width)
    }

    fn role_switch_bottom(&self) -> (Vec<Row>, (usize, usize)) {
        let rows = self.role_switch_rows(self.term.w);
        let mut out = Vec::new();
        if self.term.h >= 12 {
            out.push(self.separator());
        }
        if self.role_switch_fits(self.term.w, self.term.h) {
            out.extend(rows);
        } else {
            let message = "This window is too small to show the full role change confirmation.";
            out.push(vec![(S::Need, cut(message, self.term.w))]);
        }
        (out, (0, 0))
    }

    pub(super) fn is_conversation(&self) -> bool {
        matches!(
            self.destination(),
            Destination::Talk(_) | Destination::Start { .. }
        )
    }

    /// Whether the separator line shows the context usage.
    pub(super) fn separator_shows_context(&self) -> bool {
        self.term.h >= 14 && self.is_conversation()
    }

    /// The separator line, which shows the scroll position of a page or the context usage of
    /// a thread.
    pub(super) fn separator(&self) -> Row {
        let agent = self.model_of().filter(|_| self.separator_shows_context());
        view::separator(agent, &self.scroll_status, self.term.w)
    }

    /// Cut the text between the cursor and the given position.
    pub(super) fn cut(&mut self, limit: fn(&Editor) -> usize) {
        let mut editor = self.editor().clone();
        let (cursor, limit) = (editor.at, limit(&editor));
        let text = editor.text[cursor.min(limit)..cursor.max(limit)].to_string();
        let joins = (&self.cut.1.text, self.cut.1.at) == (&editor.text, cursor);
        let had = std::mem::take(&mut self.cut.0);
        self.cut.0 = match joins || text.is_empty() {
            true if limit < cursor => text + &had,
            true => had + &text,
            false => text,
        };
        editor.delete(cursor.min(limit), cursor.max(limit));
        self.cut.1 = editor.clone();
        *self.editor() = editor;
    }

    /// How to resolve a problem that prevents asking.
    pub(super) fn describe_remedy(&self, remedy: Option<Remedy>) -> String {
        if remedy == Some(Remedy::Restart) {
            return "close this window and run skein again".into();
        }
        if remedy == Some(Remedy::OtherRole) {
            return "/role selects a different role, /role talk a conversation".into();
        }
        if self.world.routes("").iter().any(|r| r.trouble.is_none()) {
            return "/model selects a different one".into();
        }
        // `skein config` does not change existing files.
        if remedy == Some(Remedy::EditFile) {
            return "correct that file, then press Enter here".into();
        }
        // Report the problem of the selected model first. A missing sign-in for a different one is
        // irrelevant.
        let command = if let Some(Remedy::Run(command)) = remedy {
            command
        } else {
            "config"
        };
        format!("run skein {command} in the shell, then press Enter here")
    }

    /// The status line: the model and the cost so far or, on the start page, the directory and
    /// model of the new thread.
    pub(super) fn status_line(&self) -> Vec<Row> {
        let (w, rows) = (
            self.room(),
            match self.term.h {
                20.. => 4,
                14.. => 2,
                _ => 1,
            },
        );
        if self.term.h < 8 {
            return Vec::new();
        }
        // The model and the usage are relevant only where a message can be written.
        if !self.typing() && *self.destination() != Destination::Desk {
            let path = self.breadcrumb();
            let over = display_width(&path).saturating_sub(w);
            let path = match over {
                0 => path,
                // The current page is at the end.
                _ => {
                    let mut from = path.len();
                    for (i, _) in path.char_indices().rev() {
                        if display_width(&path[i..]) + 1 > w {
                            break;
                        }
                        from = i;
                    }
                    format!("…{}", &path[from..])
                }
            };
            return vec![vec![(S::Dim, path)]];
        }
        let starts = matches!(
            self.available_action(false).0,
            EnterAction::Act(Act::Start { .. })
        );
        if let Some(a) = self.model_of().filter(|_| !starts) {
            return view::status_line(&self.m, a, w, rows, self.separator_shows_context());
        }
        // The thread was deleted elsewhere.
        if self.destination().who().is_some() && !starts {
            return Vec::new();
        }
        let previous = match self.destination() {
            Destination::Start { resume: true } if !starts && self.line().trim().is_empty() => {
                view::last_conversation_here(&self.m)
            }
            _ => None,
        };
        if let Some(lack) = self.world.start_problem() {
            let text = match previous {
                Some(agent) => format!(
                    "Resume {} with Enter · new thread not ready: {}",
                    agent.name,
                    self.describe_remedy(lack.remedy)
                ),
                None => format!("not ready: {}", self.describe_remedy(lack.remedy)),
            };
            return vec![vec![(S::Dim, cut(&text, w))]];
        }
        let new = self.world.routes("").into_iter().find(|r| r.selected);
        if let Some(agent) = previous {
            let mut row: Row = vec![(
                S::Dim,
                format!("Resume {} with Enter, or type to start", agent.name),
            )];
            let role = self.world.role();
            let model = new.as_ref();
            if role.is_some() || model.is_some() {
                row.push((S::Dim, " · new thread: ".into()));
                if let Some(role) = role {
                    let writes = self.world.changes();
                    let label = if writes {
                        format!("role {role} (changes files)")
                    } else {
                        format!("role {role}")
                    };
                    row.push((if writes { S::Need } else { S::Dim }, label));
                    if model.is_some() {
                        row.push((S::Dim, ", ".into()));
                    }
                }
                if let Some(r) = model {
                    let accent = crate::text::model_style_for(&r.name, &r.model, S::Dim);
                    let (first, rest) = match r.brief.split_once(" · ") {
                        Some((head, tail)) => (head.to_string(), format!(" · {tail}")),
                        None => (r.brief.clone(), String::new()),
                    };
                    row.push((accent, first));
                    row.push((S::Dim, rest));
                }
            }
            let mut out = wrap_row(&row, w);
            out.truncate(rows);
            return out;
        }
        let begins = |r: Choice| {
            let folder = self
                .world
                .folder()
                .map_or(String::new(), |f| format!(" in {f}"));
            let writes = self.world.changes();
            let role_part = self.world.role().map(|r| {
                if writes {
                    format!(" · role {r} (changes files)")
                } else {
                    format!(" · role {r}")
                }
            });
            let accent = crate::text::model_style_for(&r.name, &r.model, S::Dim);
            let (first, rest) = match r.brief.split_once(" · ") {
                Some((head, tail)) => (head.to_string(), format!(" · {tail}")),
                None => (r.brief, String::new()),
            };
            // The model and billing come first, in case the line is truncated.
            let mut spans = vec![(accent, first), (S::Dim, rest)];
            if let Some(role_text) = role_part {
                spans.push((if writes { S::Need } else { S::Dim }, role_text));
            }
            spans.push((S::Dim, format!(" · a new thread{folder}")));
            wrap_row(&spans, w)
        };
        let mut out = new.map_or(Vec::new(), begins);
        out.truncate(rows);
        out
    }

    /// Initially select the first entry that needs attention. After that, the selection is
    /// controlled by the user.
    pub(super) fn settle_selection(&mut self) {
        let Some(page) = self.page() else { return };
        let asking = self
            .m
            .asks()
            .first()
            .map(|agent| agent.who.split('/').next().unwrap_or("").to_string());
        let desk = matches!(self.destination(), Destination::Desk);
        let height = self.body_height();
        let Some(frame) = self.stack.last_mut() else {
            return;
        };
        let heads = Self::selectable_entries(&page);
        if frame.sel.is_some()
            && heads
                .iter()
                .any(|(_, target)| Some(*target) == frame.sel.as_ref())
        {
            return;
        }
        let first = page.iter().find(|l| {
            desk && matches!((&l.to, &asking), (Some(Target::Talk(w)), Some(agent)) if w == agent)
        });
        let last = if desk {
            page.iter()
                .rev()
                .find(|l| matches!(l.to, Some(Target::Talk(_))))
                .or_else(|| page.iter().rev().find(|l| l.to.is_some()))
        } else {
            page.iter()
                .rev()
                .find(|l| matches!(frame.destination, Destination::Turns(_)) && l.to.is_some())
        };
        frame.sel = first.or(last).and_then(|l| l.to.clone());
        // In text, prefer the first cited line, then the first file, then command output and
        // adjacent turns.
        let code = |line: bool| {
            heads.iter().find(move |(_, target)| matches!(target, Target::Link(_, l) if matches!(**l, Target::Code(.., by) if by.is_some() || !line) || matches!(**l, Target::Page(..))))
        };
        let file = code(true).or_else(|| code(false));
        // Command output and statistics are displayed from the beginning, not from the first
        // reference in them.
        if matches!(
            frame.destination,
            Destination::Detail(..) | Destination::Stats
        ) {
            frame.sel = heads
                .iter()
                .find(|(index, _)| (frame.scroll..frame.scroll + height).contains(index))
                .map(|entry| entry.1.clone());
            return;
        }
        frame.sel = frame.sel.take().or_else(|| {
            let first = heads.iter().find(|(_, target)| **target != Target::Undo);
            file.or(first).map(|entry| entry.1.clone())
        });
        self.show_selected();
    }

    pub(super) fn settle_hint(&mut self) {
        let hint = self.available_action(false).1;
        if hint != self.hint {
            // The note was displayed when Enter was pressed and no longer applies.
            if self.note.as_ref() == Some(&self.hint) {
                self.note = None;
            }
            self.hint = hint;
            self.hint_moved = if self.by_key { 0 } else { now() };
        }
    }

    pub(super) fn paint(&mut self) {
        // Pre-draw phase: resolve the active folder, citation movement, selection, and hint
        // before painting.
        self.use_thread_folder();
        self.follow_moved_citation();
        self.settle_selection();
        // Treat the initial selection like one made by the user.
        if let (None, Some(query)) = (
            &self.selected_result,
            self.line()
                .strip_prefix("/search ")
                .filter(|query| !query.trim().is_empty()),
        ) {
            self.selected_result = self.found(query).into_iter().next().map(|entry| entry.1);
        }
        self.settle_hint();
        self.goose.next = None;
        let closed = self.closed();
        if let Some(menu) = self.menus.last_mut() {
            if closed.is_some() {
                menu.confirmation = None;
            }
            menu.blocked_reason = closed;
        }
        if self.term.w < 16 || self.term.h < 6 {
            if let Some(menu) = self.menus.last_mut() {
                menu.confirmation_shown.1 = false;
            }
            if let Some(confirm) = self.role_editor.confirm.as_mut() {
                confirm.fits = false;
            }
            if let Some(confirm) = self.mcp_confirm.as_mut() {
                confirm.fits = false;
            }
            if let Some(confirm) = self.role_switch_confirm.as_mut() {
                confirm.fits = false;
            }
            return self.term.draw(
                &[vec![(S::Plain, "The window is too small.".into())]],
                (1, 0),
            );
        }
        self.m.now = now();
        match self.destination().clone() {
            Destination::Talk(who) => self.paint_talk(&who),
            Destination::Start { .. } => self.paint_start(),
            _ => self.paint_page(),
        }
        self.scroll_status.clear();
        // Post-draw phase: record what was actually displayed so Enter can only confirm a visible
        // menu item.
        let (width, height) = (self.term.w, self.menu_room());
        if let Some(menu) = self.menus.last_mut() {
            menu.confirmation_shown.1 = menu.confirmation_fits(width, height);
            menu.seen = menu.marked().map(|i| (i.id.clone(), i.level));
        }
        if self.role_editor.confirm.is_some() {
            let fits = self.role_confirm_fits(self.term.w, self.term.h);
            if let Some(confirm) = self.role_editor.confirm.as_mut() {
                if fits && !confirm.fits {
                    confirm.shown_at = Instant::now();
                }
                confirm.fits = fits;
            }
        }
        if self.mcp_confirm.is_some() {
            let fits = self.mcp_confirm_fits(self.term.w, self.term.h);
            if let Some(confirm) = self.mcp_confirm.as_mut() {
                if fits && !confirm.fits {
                    confirm.shown_at = Instant::now();
                }
                confirm.fits = fits;
            }
        }
        if self.role_switch_confirm.is_some() {
            let fits = self.role_switch_fits(self.term.w, self.term.h);
            if let Some(confirm) = self.role_switch_confirm.as_mut() {
                if fits && !confirm.fits {
                    confirm.shown_at = Instant::now();
                }
                confirm.fits = fits;
            }
        }
    }

    pub(super) fn paint_page(&mut self) {
        let Some(page) = self.page() else { return };
        let height = self.body_height();
        // The fixed rows at the top cover content that is out of sight, but are not part of it.
        let pin = self.fixed_rows(height).min(page.len());
        let Some(frame) = self.stack.last_mut() else {
            return;
        };
        frame.scroll = frame.scroll.min(page.len().saturating_sub(height));
        // Count threads in the list, and rows on other pages.
        let list = frame.destination == Destination::Desk;
        let count = |rows: &[view::Line]| match list {
            true => rows
                .iter()
                .filter(|line| !line.tail && matches!(line.to, Some(Target::Talk(_))))
                .count(),
            false => rows.len(),
        };
        let more = [
            (
                count(&page[pin..(frame.scroll + pin).min(page.len())]),
                "above",
            ),
            (
                count(&page[(frame.scroll + height).min(page.len())..]),
                "below",
            ),
        ];
        let more: Vec<String> = more
            .iter()
            .filter(|pair| pair.0 > 0)
            .map(|(count, side)| format!("{count} {side}"))
            .collect();
        self.scroll_status = more.join(" · ");
        let (bottom, cur) = self.bottom();
        let Some(frame) = self.stack.last_mut() else {
            return;
        };
        let to = frame.scroll + height;
        let (scroll, sel, words) = (frame.scroll, frame.sel.clone(), frame.search_text.clone());
        if let Destination::Question(who) = &frame.destination {
            if let Some(question) = self.m.get(who).and_then(|a| a.ask.as_ref()) {
                // Count only rows without a gap, because skipped ones have not been read.
                let seen = self
                    .question_rows_shown
                    .entry(format!("{question:?}"))
                    .or_default();
                if scroll <= *seen {
                    *seen = to.max(*seen);
                }
            }
        }
        let mut rows: Vec<Row> = Vec::new();
        let pin = if scroll > 0 {
            self.fixed_rows(height)
        } else {
            0
        };
        let shown: Vec<&view::Line> = page[..pin]
            .iter()
            .chain(page.iter().skip(scroll + pin).take(height - pin))
            .collect();
        let hits = words.as_ref().map(|query| find_matches(&shown, query));
        for (row_index, line) in shown.into_iter().enumerate() {
            let mut row = line.row.clone();
            for (index, target) in &line.links {
                if Some(target) == sel.as_ref() {
                    row[*index].0 = S::Here;
                }
            }
            if let Some(hits) = &hits {
                row = highlight_matches(row, &hits[row_index]);
            }
            if line.to.is_some() && line.to == sel && !line.tail {
                row = selected(row, matches!(sel, Some(Target::Line(_))));
            }
            rows.push(row);
        }
        rows.resize(height, Row::new());
        // Put the cursor where the focus is: on the selected entry or on the input line.
        let here = rows
            .iter()
            .position(|row| row.iter().any(|entry| entry.0 == S::Here))
            .unwrap_or(height.saturating_sub(1));
        let on_page = !self.typing() && self.page_search.is_none() && self.menus.is_empty();
        let at = if on_page {
            (here, 0)
        } else {
            (rows.len() + cur.0, cur.1)
        };
        rows.extend(bottom);
        self.term.draw(&rows, at);
    }

    /// Frank and Wayne, if they are present or due to arrive. `wait`: the required time
    /// without input.
    pub(super) fn update_dogs(&mut self, wait: Ms, yarn: u8) -> Option<Vec<Row>> {
        let (width, height, time) = (self.term.w, self.term.h, now());
        if !self.goose.here || width < dogs::ROOM || height < 20 {
            return None;
        }
        let quiet = !goose::is_awake(time, self.goose.key, wait);
        match &mut self.goose.dogs {
            None if quiet => self.goose.dogs = Some((time, None)),
            None => {
                self.goose.next = Some(
                    self.goose
                        .next
                        .unwrap_or(Ms::MAX)
                        .min(self.goose.key + wait),
                );
                return None;
            }
            // If the user leaves again, they lie down where they are.
            Some((_, awake)) if quiet => *awake = None,
            Some(_) => {}
        }
        let (since, awake) = self.goose.dogs?;
        let look = dogs::scene(
            time - since,
            awake.map(|since_awake| time - since_awake),
            width,
            yarn,
            since / 1000,
        );
        let again = awake.is_some().then_some(self.goose.key + wait);
        self.goose.next = [look.next.map(|delay| time + delay), again]
            .into_iter()
            .flatten()
            .min();
        Some(look.rows)
    }

    pub(super) fn paint_start(&mut self) {
        let (width, height) = (self.term.w, self.term.h);
        let room = self.goose.here && width >= 60 && height >= 14;
        let yarn = view::last_conversation(&self.m).map_or(0, |agent| agent.color);
        let company = self.update_dogs(goose::COMPANY, yarn);
        let room = room && company.is_none();
        let resume = matches!(self.destination(), Destination::Start { resume: true });
        let bg_names: Vec<String> = if !resume {
            self.active_backgrounded()
                .into_iter()
                .take(3)
                .map(|a| a.who.clone())
                .collect()
        } else {
            Vec::new()
        };
        let mut live = view::start_page(
            &self.m,
            self.world.start_problem().map(|l| l.why).as_deref(),
            self.world.role().as_deref(),
            self.world.changes(),
            self.world.blind(),
            resume,
            &bg_names,
            if room { width - goose::WIDE - 3 } else { width },
        );
        if let Some(mut dogs) = company {
            dogs.push(Row::new());
            dogs.append(&mut live);
            live = dogs;
        }
        if room {
            let look = goose::greeting(
                now(),
                self.goose.opened,
                self.goose.key,
                self.goose.honk,
                !self.m.asks().is_empty(),
                yarn,
            );
            self.goose.next = [look.next, self.goose.next].into_iter().flatten().min();
            live = next_to_goose(look.rows, live);
        }
        live.push(Row::new());
        let (bottom, cur) = self.bottom();
        live.extend(bottom.iter().cloned());
        let over = live.len().saturating_sub(self.term.h.saturating_sub(1));
        live.drain(..over);
        let at = (live.len().saturating_sub(bottom.len()) + cur.0, cur.1);
        self.track_question_scroll(0, live.len());
        self.term.print(&[], &live, bottom.len(), at);
    }

    pub(super) fn paint_talk(&mut self, who: &str) {
        let width = self.term.w;
        let mut lines: Vec<Row> = Vec::new();
        let mut asks = None;
        let Some(agent) = self.m.get(who) else {
            // The thread was deleted elsewhere. The printed output and the user's draft are kept.
            self.settle_hint();
            let (mut bottom, cur) = self.bottom();
            bottom.insert(0, Row::new());
            let rows = bottom.len() - 1;
            return self.term.print(&[], &bottom, rows, (cur.0 + 1, cur.1));
        };
        let done = |entry: &Entry| {
            !matches!(
                entry,
                Entry::Tool { end: None, .. } | Entry::Reasoning { live: true, .. }
            )
        };
        let details = view::DetailIndex::of(agent);
        let mut from = self.printed.get(who).copied().unwrap_or(0);
        // Making the window much smaller can move a short conversation out of view.
        let hidden = std::mem::take(&mut self.term.content_hidden) && !agent.busy();
        let opened = hidden || self.last_thread.as_deref() != Some(who);
        if opened {
            if self.last_thread.is_some() {
                lines.push(Row::new());
            }
            lines.extend(view::head(
                &self.m,
                agent,
                agent.route.split(" · ").next().unwrap_or(""),
                width,
            ));
            let turns = agent.turns();
            from = turns.last().copied().unwrap_or(0);
            // Print as many earlier entries as fit in the window.
            let room = self.term.h.saturating_sub(14);
            for &turn in turns.iter().rev().skip(1) {
                if view::rows_between_with(agent, turn, agent.entries.len(), width, &details).len()
                    > room
                {
                    break;
                }
                from = turn;
            }
            // An open question takes precedence over later output.
            if agent.ask.is_some() {
                from = from.min(
                    agent
                        .entries
                        .iter()
                        .rposition(|(_, entry)| matches!(entry, Entry::Ask(_)))
                        .unwrap_or(from),
                );
            }
            if from > 0 {
                lines.push(Row::new());
                let earlier = turns.iter().filter(|turn| **turn < from).count();
                lines.push(vec![(
                    S::Dim,
                    if earlier > 0 {
                        format!("  {} earlier · Ctrl-T", view::plural(earlier, "turn"))
                    } else {
                        "  some earlier steps · /show".into()
                    },
                )]);
            }
            self.last_thread = Some(who.to_string());
            self.streamed = 0;
            self.reasoned = None;
            self.unfinished.clear();
        }
        // Warn about outdated references when a conversation is reopened. In a thread without a
        // recorded directory, they cannot be checked.
        let gone = if opened && agent.folder.is_some() && !agent.busy() {
            view::missing_references(agent, from)
        } else {
            Vec::new()
        };
        // A line for reasoning that became known only after its answer had been printed.
        let mut late: Vec<Row> = Vec::new();
        while from < agent.entries.len() && done(&agent.entries[from].1) {
            // Consecutive file reads are combined into one line when the last one is known.
            let span = view::span(agent, from);
            if matches!(&agent.entries[from].1, Entry::Tool { verb, end: Some((_, how)), .. } if verb == "read" && how.is_ok())
                && from + span == agent.entries.len()
                && agent.busy()
                && agent.partial.is_none()
            {
                break;
            }
            let rows = view::entry_rows_with(agent, from, width, &details);
            let was_printed = self.reasoned.take();
            if matches!(agent.entries[from].1, Entry::Reasoning { .. }) {
                // The streamed text that follows it is kept.
                if was_printed.is_none() && self.streamed == 0 {
                    lines.extend(rows);
                } else if was_printed.is_none() {
                    late = rows;
                }
                from += span;
                continue;
            }
            let is_prose = matches!(agent.entries[from].1, Entry::Prose(_));
            if (self.streamed > 0 || !self.unfinished.is_empty()) && !is_prose {
                lines.append(&mut self.unfinished);
                lines.push(view::interrupted(was_printed));
            }
            if matches!(&agent.entries[from].1, Entry::Ask(q) if agent.ask.as_ref().is_some_and(|o| o.id == q.id))
            {
                asks = full_question(agent).map(|q| (q, lines.len()));
            }
            let skip = match &agent.entries[from].1 {
                Entry::Prose(prose) => rows_of_prefix(prose, self.streamed, width).min(rows.len()),
                _ => 0,
            };
            lines.extend(rows.into_iter().skip(skip));
            lines.append(&mut late);
            self.streamed = 0;
            self.unfinished.clear();
            from += span;
        }
        lines.append(&mut late);
        if !gone.is_empty() {
            let notice = match &gone[..] {
                [one] => {
                    format!("This source has changed since it was cited: {one}. See /sources.")
                }
                all => {
                    let more = if all.len() > 3 {
                        format!(" and {} more", all.len() - 3)
                    } else {
                        String::new()
                    };
                    let first = all[..all.len().min(3)].join(", ");
                    format!("These sources have changed since they were cited: {first}{more}. See /sources.")
                }
            };
            lines.push(Row::new());
            lines.extend(view::marked("!", S::Need, &notice, width));
        }
        self.printed.insert(who.to_string(), from);
        let mut live: Vec<Row> = Vec::new();
        if from < agent.entries.len() && done(&agent.entries[from].1) {
            live.extend(view::entry_rows_with(agent, from, width, &details));
        }
        let mut reasoning = match agent.entries.get(from) {
            Some((_, Entry::Reasoning { live: true, .. })) if self.reasoned.is_none() => {
                view::entry_rows_with(agent, from, width, &details)
            }
            _ => Vec::new(),
        };
        if let Some(partial) = &agent.partial {
            // Complete lines are moved to the scrollback. The incomplete one remains here.
            let whole = crate::text::settled(partial);
            if whole.len() > self.streamed {
                // The reasoning precedes the text.
                if !reasoning.is_empty() {
                    self.reasoned = details.no(from);
                }
                lines.append(&mut reasoning);
                lines.extend(view::written(whole, width).into_iter().skip(rows_of_prefix(
                    partial,
                    self.streamed,
                    width,
                )));
                self.streamed = whole.len();
            }
            let rest: Vec<Row> = view::written(partial, width)
                .into_iter()
                .skip(rows_of_prefix(partial, self.streamed, width))
                .collect();
            self.unfinished = rest.clone();
            live.append(&mut reasoning);
            let kept_rows = (self.term.h / 2).max(2);
            let skip = rest.len().saturating_sub(kept_rows);
            live.extend(rest.into_iter().skip(skip));
        }
        live.append(&mut reasoning);
        // The state of the thread is displayed next to the input line, and the text next to the
        // previous text.
        let text = live.len();
        let time = now();
        let look = match agent.state {
            _ if !self.goose.here || width < 40 => None,
            // If there are no automatic updates, Gossamer does not react to anything.
            State::Working if agent.looked.is_none() => Some(goose::at_work(
                time,
                agent.last,
                agent.pulse,
                agent.partial.is_some(),
                self.goose.honk,
                agent.color,
            )),
            _ if time < self.goose.honk => Some(goose::at_work(
                time,
                time,
                0,
                false,
                self.goose.honk,
                agent.color,
            )),
            _ if time < self.goose.flourish => {
                Some(goose::flourish(time, self.goose.flourish, agent.color))
            }
            _ => None,
        };
        live.push(Row::new());
        self.goose.next = look.as_ref().and_then(|state| state.next);
        // The user may be reading, so the dogs wait longer here. They never appear while a thread
        // is working or has a question.
        let (idle, yarn, who) = (
            !agent.busy() && agent.ask.is_none() && look.is_none(),
            agent.color,
            agent.who.clone(),
        );
        if idle {
            if let Some(dogs) = self.update_dogs(600_000, yarn) {
                live.extend(dogs);
            }
        }
        let Some(agent) = self.m.get(&who) else {
            return;
        };
        live.extend(view::now_rows(
            &self.m,
            agent,
            width,
            self.term.h / 3,
            look.map(|state| state.rows),
        ));
        if self.separator_shows_context() && (agent.busy() || !agent.pending.is_empty()) {
            live.push(Row::new());
        }
        // Count the rows as displayed at this width. Question scroll visibility is checked twice:
        // once after the status area above the input line and again after computing `bottom`,
        // because a tall palette or status line can push the question off the top of the screen and
        // change the Enter hint.
        let after = lines.split_off(asks.as_ref().map_or(0, |ask| ask.1));
        let within = |rows: Vec<Row>| {
            rows.into_iter()
                .flat_map(|r| crate::text::within(r, width))
                .collect::<Vec<Row>>()
        };
        let (mut lines, after) = (within(lines), within(after));
        if let Some((q, _)) = asks {
            self.visible_question = Some((q, 0));
        }
        let printed = after.len();
        lines.extend(after);
        let above = live.len();
        self.track_question_scroll(printed, above);
        self.settle_hint();
        let (mut bottom, mut cur) = self.bottom();
        self.track_question_scroll(0, above + bottom.len());
        if self.hint != self.available_action(false).1 {
            // These rows push the question off the screen, so update the hint.
            self.settle_hint();
            (bottom, cur) = self.bottom();
        }
        live.extend(bottom.iter().cloned());
        let over = live.len().saturating_sub(self.term.h.saturating_sub(1));
        live.drain(..over);
        let at = (live.len().saturating_sub(bottom.len()) + cur.0, cur.1);
        let below = live.len() - text.saturating_sub(over);
        self.term.print(&lines, &live, below, at);
    }
}
