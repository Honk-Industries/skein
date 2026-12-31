//! Conversation layout: turns, questions, tool steps, and scrollback rows.

use super::*;

/// The first paragraph that reads as prose, with code fences and emphasis markers removed. Skein
/// never writes its own summaries.
pub(crate) fn first_words(text: &str) -> String {
    let mut parts = text.split("\n\n").map(str::trim);
    let first = parts.clone().next().unwrap_or("");
    // A heading, table or code block is not meaningful as a single line.
    let paragraph = parts
        .find(|part| !part.starts_with(['|', '`', '#']))
        .unwrap_or(first)
        .replace("```", " ")
        .replace("**", "")
        .replace('`', "");
    one_line(&paragraph)
}

// ---- conversations ----

pub(crate) fn labelled(label: &str, text: &str, style: S, width: usize) -> Vec<Row> {
    const L: usize = 20;
    if width < 60 {
        let mut out = vec![vec![p(S::Dim, format!("  {label}"))]];
        out.extend(prose(text, style, 4, width));
        return out;
    }
    let mut out = prose(text, style, 2 + L, width);
    if let Some(first) = out.first_mut() {
        first[0] = p(S::Dim, format!("  {} ", pad(label, L - 1)));
    }
    out
}

/// A complete question. No part of it is ever truncated.
pub fn ask_rows(ask: &Ask, width: usize) -> Vec<Row> {
    let inner_width = width - 2;
    let mut out: Vec<Row> = wrap_row(&vec![p(S::Need, one_line(&ask.title))], inner_width);
    out.push(Row::new());
    for (label, text) in &ask.facts {
        out.extend(
            labelled(label, text, S::Plain, inner_width)
                .into_iter()
                .map(outdent),
        );
    }
    out.push(Row::new());
    for (i, (name, effect)) in ask.choices.iter().enumerate() {
        for (j, r) in wrap_row(&vec![p(S::Bold, one_line(name))], inner_width - 3)
            .into_iter()
            .enumerate()
        {
            let mut row = vec![p(
                S::Need,
                if j == 0 {
                    format!("{}  ", i + 1)
                } else {
                    "   ".into()
                },
            )];
            row.extend(r);
            out.push(row);
        }
        out.extend(prose(effect, S::Plain, 3, inner_width));
    }
    out.push(Row::new());
    out.extend(prose(&ask.waits, S::Dim, 0, inner_width));
    let bar =
        |(i, r): (usize, Row)| [vec![p(S::Need, if i == 0 { "? " } else { "┃ " })], r].concat();
    out.into_iter().enumerate().map(bar).collect()
}

/// `labelled` reserves two columns for a symbol, which are not needed next to a vertical line.
pub(crate) fn outdent(mut row: Row) -> Row {
    if let Some(first) = row.first_mut() {
        first.1 = first.1.strip_prefix("  ").unwrap_or(&first.1).to_string();
    }
    row
}

pub(crate) fn tool_rows(
    verb: &str,
    arg: &str,
    end: Option<(&str, How)>,
    ms: Ms,
    cut_bytes: u64,
    detail: Option<usize>,
    width: usize,
) -> Vec<Row> {
    let mut right: Row = Vec::new();
    let mut long = None;
    if let Some((e, how)) = end {
        let output = one_line(e);
        if display_width(&output) > 30 {
            // A sentence is placed on its own row, so that the command is not truncated.
            long = Some(output);
        } else {
            let style = if how.is_ok() || how == How::Stopped {
                S::Dim
            } else {
                S::Bad
            };
            right.extend((!output.is_empty()).then(|| p(style, output)));
        }
        if ms >= 1000 {
            right.push(p(S::Dim, dur(ms)));
        }
    }
    right.extend(detail.map(|n| p(S::Dim, format!("/{n}"))));
    for index in (1..right.len()).rev() {
        right.insert(index, p(S::Dim, " · "));
    }
    // Commands of the user are marked with `%`, those of the model with `$`.
    let style = if is_change(verb) { S::Plain } else { S::Dim };
    let (label, col) = if verb == "ran" { ("$", 2) } else { (verb, 9) };
    let single = |text: String| -> Vec<Row> {
        let mut lines = wrap_row(&vec![p(S::Plain, text)], width.saturating_sub(col));
        if lines.len() > 3 {
            lines.truncate(3);
            lines[2] = vec![p(
                S::Plain,
                cut(
                    &lines[2].iter().map(|x| x.1.as_str()).collect::<String>(),
                    width.saturating_sub(col + 2),
                ) + " …",
            )];
        }
        let last = lines.len() - 1;
        let mut out: Vec<Row> = Vec::new();
        for (i, l) in lines.into_iter().enumerate() {
            let mut row = vec![p(
                style,
                if i == 0 {
                    pad(label, col)
                } else {
                    " ".repeat(col)
                },
            )];
            row.extend(l);
            out.extend(spread(
                row,
                if i == last { right.clone() } else { Row::new() },
                width,
            ));
        }
        out
    };
    let mut out = if verb == "ran" {
        let lines = crate::text::clean_lines(arg);
        if lines.len() > 1 {
            const MAX_COMMAND_LINES: usize = 8;
            let more = lines.len().saturating_sub(MAX_COMMAND_LINES);
            let shown = if more > 0 {
                &lines[..MAX_COMMAND_LINES]
            } else {
                &lines[..]
            };
            let mut rows: Vec<Row> = Vec::new();
            let mut first = true;
            for line in shown {
                for piece in wrap_row(&vec![p(S::Plain, line.clone())], width.saturating_sub(col)) {
                    let prefix = if first {
                        pad(label, col)
                    } else {
                        " ".repeat(col)
                    };
                    first = false;
                    let mut row = vec![p(style, prefix)];
                    row.extend(piece);
                    rows.push(row);
                }
            }
            if more > 0 {
                rows.push(vec![
                    p(style, " ".repeat(col)),
                    p(S::Dim, format!("… (+{more} more lines)")),
                ]);
            }
            let last = rows.len().saturating_sub(1);
            let mut out: Vec<Row> = Vec::new();
            for (i, row) in rows.into_iter().enumerate() {
                out.extend(spread(
                    row,
                    if i == last { right.clone() } else { Row::new() },
                    width,
                ));
            }
            out
        } else {
            single(lines.into_iter().next().unwrap_or_default())
        }
    } else {
        single(one_line(arg))
    };
    if let Some(e) = long {
        out.extend(prose(&e, S::Bad, col, width));
    }
    if cut_bytes > 0 {
        let notice = format!(
            "{} of the output were omitted and not sent to the model.",
            bytes(cut_bytes)
        );
        out.extend(prose(&notice, S::Dim, col, width));
    }
    out
}

pub(crate) fn bytes(number: u64) -> String {
    match number {
        0..=9_999 => plural(number as usize, "byte"),
        10_000..=9_999_999 => format!("{} kB", count(number / 1000)),
        _ => format!("{} MB", count(number / 1_000_000)),
    }
}

/// Whether the output of an entry can be opened by its number.
pub(crate) fn openable(entry: &Entry) -> bool {
    // Commands that are too long to be displayed completely can also be opened. Files that were
    // read are opened through their names.
    match entry {
        Entry::Tool { out, arg, .. } => {
            !quiet(entry) && (!out.is_empty() || display_width(arg) > 50)
        }
        Entry::Reasoning { text, .. } => !text.trim().is_empty(),
        _ => false,
    }
}

/// The output numbers of a conversation's entries, computed in one pass.
pub struct DetailIndex(Vec<Option<usize>>);

impl DetailIndex {
    pub fn of(agent: &Agent) -> Self {
        let mut count = 0;
        Self(
            agent
                .entries
                .iter()
                .map(|(_, entry)| {
                    if openable(entry) {
                        count += 1;
                        Some(count)
                    } else {
                        None
                    }
                })
                .collect(),
        )
    }

    /// The output number of the entry at `idx`, if it can be opened.
    pub fn no(&self, idx: usize) -> Option<usize> {
        self.0.get(idx).copied().flatten()
    }

    /// The entry with output number `no`.
    pub fn find(&self, no: usize) -> Option<usize> {
        self.0.iter().position(|&number| number == Some(no))
    }
}

/// What the provider returned, without implying more.
pub(crate) fn reasoning_label(kind: ReasoningKind) -> &'static str {
    match kind {
        ReasoningKind::Text => "reasoning",
        ReasoningKind::Summary => "reasoning summary",
        ReasoningKind::Encrypted => "reasoning not readable (encrypted)",
    }
}

/// The number with which the output of a command can be opened.
pub fn detail_no(agent: &Agent, idx: usize) -> Option<usize> {
    let entry = &agent.entries[idx].1;
    openable(entry).then(|| {
        agent.entries[..=idx]
            .iter()
            .filter(|(_, e)| openable(e))
            .count()
    })
}

/// The entry with output number `no`.
pub fn detail(agent: &Agent, no: usize) -> Option<usize> {
    let mut count = 0;
    for (idx, (_, entry)) in agent.entries.iter().enumerate() {
        if openable(entry) {
            count += 1;
            if count == no {
                return Some(idx);
            }
        }
    }
    None
}

/// The last command whose output can be opened, as Ctrl-O opens it.
pub fn last_detail(agent: &Agent) -> Option<usize> {
    agent
        .entries
        .iter()
        .rposition(|(_, entry)| matches!(entry, Entry::Tool { .. }) && openable(entry))
}

/// `lead`: the message was written by the model of the lead, so it does not have the symbol for
/// messages from the user.
pub(crate) fn you_rows(text: &str, lead: bool, yarn: u8, width: usize) -> Vec<Row> {
    let mut out = Vec::new();
    for (i, r) in prose(text, S::Bold, 2, width).into_iter().enumerate() {
        let mut row = r;
        if i == 0 {
            row[0] = p(S::YarnBold(yarn), if lead { "> " } else { "% " });
        }
        out.push(row);
    }
    out
}

pub(crate) fn quiet(entry: &Entry) -> bool {
    matches!(entry, Entry::Tool { verb, end: Some((_, how)), cut: 0, .. } if verb == "read" && how.is_ok())
}

/// The number of entries that are displayed as one: consecutive file reads are combined.
pub fn span(agent: &Agent, idx: usize) -> usize {
    agent.entries[idx..]
        .iter()
        .take_while(|(_, e)| quiet(e))
        .count()
        .max(1)
}

pub fn rows_between(agent: &Agent, from: usize, to: usize, width: usize) -> Vec<Row> {
    let details = DetailIndex::of(agent);
    rows_between_with(agent, from, to, width, &details)
}

/// Rows of a range of entries, using precomputed output numbers.
pub fn rows_between_with(
    agent: &Agent,
    from: usize,
    to: usize,
    width: usize,
    details: &DetailIndex,
) -> Vec<Row> {
    let (mut out, mut i) = (Vec::new(), from);
    while i < to {
        out.extend(entry_rows_with(agent, i, width, details));
        i += span(agent, i).min(to - i);
    }
    out
}

/// The note below text that was printed while it was received and then interrupted. `reasoning`: the
/// number that was printed for its reasoning. A later output can receive the same number.
pub fn interrupted(reasoning: Option<usize>) -> Row {
    let what = match reasoning {
        Some(n) => format!("This text and its reasoning (/{n}) are"),
        None => "This text is".into(),
    };
    vec![p(
        S::Bad,
        format!("  … the response was interrupted here. {what} not stored in the thread."),
    )]
}

/// The response being received, formatted like a completed one.
pub fn written(text: &str, width: usize) -> Vec<Row> {
    [vec![Row::new()], prose(text, S::Plain, 2, width)].concat()
}

/// An entry as written to the scrollback, with the preceding empty line.
pub fn entry_rows(agent: &Agent, idx: usize, width: usize) -> Vec<Row> {
    entry_rows_numbered(agent, idx, width, detail_no(agent, idx))
}

/// An entry as written to the scrollback, with its output number from `details`.
pub fn entry_rows_with(agent: &Agent, idx: usize, width: usize, details: &DetailIndex) -> Vec<Row> {
    entry_rows_numbered(agent, idx, width, details.no(idx))
}

fn entry_rows_numbered(agent: &Agent, idx: usize, width: usize, detail: Option<usize>) -> Vec<Row> {
    let (_, entry) = &agent.entries[idx];
    let is_step = |e: &Entry| matches!(e, Entry::Tool { .. } | Entry::Reasoning { .. });
    let after_step = idx > 0 && is_step(&agent.entries[idx - 1].1);
    let mut out: Vec<Row> = Vec::new();
    if !(is_step(entry) && after_step) {
        out.push(Row::new());
    }
    // Two columns are reserved for the vertical line.
    let sw = width.saturating_sub(2);
    let mut steps: Vec<Row> = Vec::new();
    match entry {
        Entry::You { text, steer, lead } => {
            let mut rows = you_rows(text, *lead, agent.color, width);
            // The time next to the user's messages, for orientation. Older threads do not
            // contain it.
            if agent.timed && !steer {
                let time = p(S::Dim, clock(agent.entries[idx].0, agent.entries[idx].0));
                let first = rows.remove(0);
                let mut top = spread(first, vec![time], width);
                top.truncate(1);
                rows.splice(0..0, top);
            }
            out.extend(rows);
        }
        Entry::Lost(what) => steps.extend(headed("unknown", S::Bad, what, sw)),
        Entry::Route(r) => {
            let mut row = vec![p(S::Plain, "now ")];
            row.extend(styled_route(r, S::Plain));
            let wrapped = wrap_row(&row, sw.saturating_sub(9).max(8));
            for (i, line) in wrapped.into_iter().enumerate() {
                let prefix = if i == 0 {
                    p(S::Dim, pad("model", 9))
                } else {
                    p(S::Plain, " ".repeat(9))
                };
                steps.push([vec![prefix], line].concat());
            }
        }
        Entry::Differs { text, kind } => {
            let (style, words) = match kind {
                crate::event::DiffersKind::Mismatch => (S::Need, text.clone()),
                crate::event::DiffersKind::Info => {
                    let tier = text
                        .strip_prefix("no tier was requested, but the provider reports ")
                        .or_else(|| {
                            text.strip_prefix("no tier was asked for, and the provider reports ")
                        });
                    let words = match tier {
                        Some(tier) => format!("service tier: {} (not requested)", one_line(tier)),
                        None => text.clone(),
                    };
                    (S::Dim, words)
                }
            };
            let mut rows = prose(&words, style, 9, sw);
            if let Some(first) = rows.first_mut() {
                first[0] = p(style, pad("reported", 9));
            }
            steps.extend(rows);
        }
        Entry::Undone { what, .. } => steps.extend(headed("undone", S::Bold, what, sw)),
        Entry::Moved(what, now) => steps.extend(headed(what, S::Dim, now, sw)),
        Entry::Tool { .. } if span(agent, idx) > 1 => {
            let span_count = span(agent, idx);
            let names: Vec<String> = agent.entries[idx..idx + span_count]
                .iter()
                .filter_map(|(_, e)| {
                    if let Entry::Tool { arg, .. } = e {
                        Some(one_line(arg))
                    } else {
                        None
                    }
                })
                .collect();
            steps.extend(headed("read", S::Dim, &names.join("   "), sw));
        }
        Entry::Prose(t) => out.extend(prose(t, S::Plain, 2, width)),
        Entry::Reasoning { kind, .. } => {
            let mut row = vec![p(S::Dim, reasoning_label(*kind))];
            if let Some(n) = detail {
                row.extend([p(S::Dim, " · "), p(S::Dim, format!("/{n}"))]);
            }
            steps.push(row);
        }
        Entry::Tool {
            verb,
            arg,
            end,
            out: o,
            cut,
            ms,
            sent,
            ..
        } => {
            // If a command succeeded, only the size of its output is shown.
            let came = if o.is_empty() {
                "no output".into()
            } else {
                plural(o.len(), "line")
            };
            let end_ref = end.as_ref().map(|(e, how)| match how {
                // The rows of the subagents contain their results.
                _ if sent.iter().any(|s| !s.state.is_empty()) => ("", How::Done),
                How::Success => (came.as_str(), How::Success),
                _ => (e.as_str(), *how),
            });
            steps.extend(tool_rows(verb, arg, end_ref, *ms, *cut, detail, sw));
            if is_change(verb) {
                steps.extend(
                    small_change(o, width.saturating_sub(11))
                        .into_iter()
                        .map(|r| {
                            let mut row = vec![p(S::Plain, " ".repeat(9))];
                            row.extend(r);
                            row
                        }),
                );
            } else if !sent.is_empty() {
                steps.extend(
                    sent_rows(sent, agent.color, sw.saturating_sub(9))
                        .into_iter()
                        .map(|r| {
                            let mut row = vec![p(S::Plain, " ".repeat(9))];
                            row.extend(r);
                            row
                        }),
                );
            } else if end.as_ref().is_some_and(|(_, how)| !how.is_ok()) {
                // The output of other steps is displayed only if they failed.
                let col = if verb == "ran" { 2 } else { 9 };
                let tail = o
                    .iter()
                    .filter(|l| !l.trim().is_empty())
                    .collect::<Vec<_>>();
                for line in &tail[tail.len().saturating_sub(4)..] {
                    steps.push(vec![
                        p(S::Plain, " ".repeat(col)),
                        p(S::Dim, cut_line(line, width.saturating_sub(col + 2))),
                    ]);
                }
            }
        }
        Entry::Refused { what, why } => {
            steps.extend(headed("refused", S::Bad, what, sw));
            steps.extend(prose(why, S::Dim, 9, sw));
        }
        Entry::Ask(q) => out.extend(ask_rows(q, width)),
        Entry::Answered { text, granted } => {
            steps.extend(headed("you", S::Bold, text, sw));
            if let Some(g) = granted {
                steps.extend(prose(&format!("Allowed: {g}"), S::Dim, 9, sw));
            }
        }
        Entry::Withdrawn(why) => steps.extend(headed(
            "closed",
            S::Dim,
            &format!("the question was withdrawn: {why}"),
            sw,
        )),
        Entry::Failed { why, way } => {
            out.extend(marked("×", S::Bad, why, width));
            if !way.is_empty() {
                out.extend(prose(way, S::Plain, 2, width));
            }
            // Interrupted work leaves files in their current state.
            if matches!(
                agent.entries.get(idx + 1),
                None | Some((_, Entry::You { steer: false, .. }))
            ) {
                out.extend(
                    changed(agent, idx)
                        .into_iter()
                        .flat_map(|c| prose(&format!("{c}."), S::Dim, 2, width)),
                );
            }
            out.extend(continuation_rows(agent, idx, width));
        }
        Entry::Stopped { by_user, why } => {
            let say = if agent.timed && !agent.here && agent.resume_command.is_none() {
                " To continue, send a message."
            } else {
                ""
            };
            let mut letters = why.chars();
            let (style, by) = match by_user {
                true => (
                    S::Dim,
                    letters
                        .next()
                        .into_iter()
                        .flat_map(char::to_uppercase)
                        .chain(letters)
                        .collect(),
                ),
                false => (S::Bad, format!("Stopped: {why}")),
            };
            let seen = changed(agent, idx).map_or(String::new(), |c| c + ". ");
            out.extend(marked(
                "–",
                style,
                &format!("{by}. {seen}Everything up to this point is kept.{say}"),
                width,
            ));
            out.extend(continuation_rows(agent, idx, width));
        }
        Entry::End { ms, waited, spend } => {
            // The time spent waiting for the user is not included.
            let seen = changed(agent, idx).map_or(String::new(), |c| c + " · ");
            let mut summary_text =
                seen + &format!("{} · {}", dur(ms.saturating_sub(*waited)), brief(spend));
            if *waited >= 1000 {
                summary_text += &format!(" · waited {} for you", dur(*waited));
            }
            let turn = agent.entries[..idx]
                .iter()
                .rev()
                .take_while(|(_, e)| !matches!(e, Entry::You { steer: false, .. }));
            if turn
                .into_iter()
                .any(|(_, e)| matches!(e, Entry::Tool { sent, .. } if !sent.is_empty()))
            {
                summary_text += " · excluding subagent usage";
            }
            // Display the turn summary.
            for (i, r) in wrap_row(&vec![p(S::Dim, summary_text)], width - 2)
                .into_iter()
                .enumerate()
            {
                out.push(
                    [
                        vec![p(S::Yarn(agent.color), if i == 0 { "● " } else { "  " })],
                        r,
                    ]
                    .concat(),
                );
            }
        }
    }
    out.extend(with_thread_bar(steps, agent));
    out
}

/// How to continue after work that ended without an answer.
pub(crate) fn continuation_rows(agent: &Agent, idx: usize, width: usize) -> Vec<Row> {
    if idx + 1 < agent.entries.len() {
        return Vec::new();
    }
    // In the application, the hint line contains this information.
    if agent.here {
        return Vec::new();
    }
    agent
        .resume_command
        .iter()
        .flat_map(|way| prose(&format!("try: {way}"), S::Dim, 2, width))
        .collect()
}

pub(crate) fn cut_line(line: &str, width: usize) -> String {
    cut(&crate::text::clean(line).replace('\n', " "), width)
}

/// The lines of a small change. They are never truncated, because changes that differ only near the
/// end would look the same. For a larger change, only the size is displayed, and its number opens
/// the complete change with context.
pub(crate) fn small_change(patch: &[String], width: usize) -> Vec<Row> {
    let lines: Vec<_> = patch
        .iter()
        .filter(|l| l.starts_with(['+', '-']))
        .map(|l| crate::text::clean(l))
        .collect();
    if lines.len() > 10 {
        return Vec::new();
    }
    // If there is not enough space, remove the common indentation first.
    let indent = |l: &String| l[1..].len() - l[1..].trim_start_matches(' ').len();
    let full = lines.iter().filter(|l| !l[1..].trim().is_empty());
    let shared = if lines.iter().any(|l| display_width(l) > width) {
        full.map(indent).min().unwrap_or(0)
    } else {
        0
    };
    let mut out = Vec::new();
    for line in &lines {
        let text = line[1..].get(shared..).unwrap_or("");
        for (i, r) in wrap_row(
            &vec![p(diff_style("edited", line), text)],
            width.saturating_sub(1),
        )
        .into_iter()
        .enumerate()
        {
            let sign = p(
                diff_style("edited", line),
                if i == 0 { &line[..1] } else { " " },
            );
            out.push([vec![sign], r].concat());
        }
    }
    if out.len() > 16 {
        return Vec::new();
    }
    out
}

pub(crate) fn diff_style(verb: &str, line: &str) -> S {
    match line.as_bytes().first() {
        Some(b'+') if is_change(verb) => S::Good,
        Some(b'-') if is_change(verb) => S::Bad,
        _ => S::Dim,
    }
}

/// Whether a step describes a change to a file rather than an action of the model.
pub(crate) fn is_change(verb: &str) -> bool {
    matches!(verb, "created" | "edited" | "deleted")
}

pub(crate) fn is_undone(agent: &Agent, id: &str) -> bool {
    let command = id.split(' ').next().unwrap_or("");
    agent
        .entries
        .iter()
        .any(|(_, e)| matches!(e, Entry::Undone { of, .. } if of.iter().any(|c| c == command)))
}

/// The number of times the user has undone changes.
pub fn undone(agent: &Agent) -> usize {
    agent
        .entries
        .iter()
        .filter(|(_, e)| matches!(e, Entry::Undone { .. }))
        .count()
}

/// The number of added and removed lines.
pub fn counts(added: u64, removed: u64) -> String {
    let some = [("+", added), ("\u{2212}", removed)]
        .into_iter()
        .filter(|l| l.1 > 0);
    some.map(|(sign, n)| format!("{sign}{n}"))
        .collect::<Vec<_>>()
        .join(" ")
}

/// What Skein observed during the turn that ends here: the number of changed files, and whether no
/// other command ran after the last change. In that case, only the command that made the change
/// could have tested that change, whatever the answer claims.
pub(crate) fn changed(agent: &Agent, end: usize) -> Option<String> {
    let (mut files, mut ran) = (std::collections::HashSet::new(), false);
    for (_, e) in agent.entries[..end].iter().rev() {
        match e {
            Entry::You { steer: false, .. } => break,
            Entry::Tool {
                verb,
                arg,
                files: several,
                ..
            } if is_change(verb) => match several.is_empty() {
                true => files.extend([arg.as_str()]),
                false => files.extend(several.iter().map(String::as_str)),
            },
            Entry::Tool { .. } => ran |= files.is_empty(),
            _ => {}
        }
    }
    match files.len() {
        0 => None,
        n => Some(format!(
            "{} changed{}",
            plural(n, "file"),
            if ran { "" } else { ", no command since" }
        )),
    }
}

/// Text with a symbol in the first column.
pub fn marked(symbol: &str, style: S, text: &str, width: usize) -> Vec<Row> {
    let mut out = prose(text, S::Plain, 2, width);
    if let Some(first) = out.first_mut() {
        first[0] = p(style, format!("{symbol} "));
    }
    out
}

pub(crate) fn headed(word: &str, style: S, text: &str, width: usize) -> Vec<Row> {
    let mut out = prose(text, S::Plain, 9, width);
    match out.first_mut() {
        Some(first) => first[0] = p(style, pad(word, 9)),
        None => out.push(vec![p(style, word)]),
    }
    out
}

/// The current activity. A lead is waiting while its subagents are working.
pub(crate) fn doing(model: &Model, agent: &Agent) -> String {
    let sent = agent.waits_for();
    if !sent.is_empty() {
        let over =
            |x: &&&Agent| !x.busy() && x.ask.is_none() && sent.iter().any(|s| s.name == x.short());
        let total = sent.len();
        let done = model
            .subagents(&agent.who)
            .iter()
            .filter(over)
            .count()
            .min(total);
        let left = total.saturating_sub(done).max(1);
        let mut text = if total > 1 {
            format!("waiting for {left} of {total} subagents")
        } else {
            "waiting for 1 subagent".to_string()
        };
        let mut sum = Spend::default();
        let mut earliest: Ms = 0;
        for subagent in model
            .subagents(&agent.who)
            .into_iter()
            .filter(|x| x.busy() || sent.iter().any(|s| s.name == x.short()))
        {
            sum.add(&subagent.spend);
            let start = if subagent.began > 0 {
                subagent.began
            } else {
                subagent.turn
            };
            if start > 0 && (earliest == 0 || start < earliest) {
                earliest = start;
            }
        }
        let spent = cost(&sum);
        if !spent.is_empty() && spent != "$0" && spent != "no cost yet" {
            text.push_str(&format!(" · {spent}"));
        }
        let start = if earliest > 0 { earliest } else { agent.turn };
        if start > 0 && model.now > start {
            let elapsed = model.now - start;
            if elapsed >= 1000 {
                text.push_str(&format!(" · {}", dur(elapsed)));
            }
        }
        return text;
    }
    one_line(&agent.current_activity())
}

/// The activity indicator, which changes only when there is an event.
pub(crate) fn spindle(agent: &Agent) -> (S, String) {
    p(
        S::YarnBold(agent.color),
        ["╷ ", "╴ ", "╵ ", "╶ "][agent.pulse as usize % 4],
    )
}

/// The current activity, displayed above the input line. `most`: the maximum number of rows
/// for subagents.
pub fn now_rows(
    model: &Model,
    agent: &Agent,
    width: usize,
    most: usize,
    goose: Option<Vec<Row>>,
) -> Vec<Row> {
    let mut out: Vec<Row> = Vec::new();
    let subagents = at_work(model, agent, width, most);
    if !subagents.is_empty() {
        out.extend(subagents);
        out.push(Row::new());
    }
    match &agent.state {
        State::Working => {
            // Without automatic updates, the display shows the state at the time of the last
            // refresh and says so.
            let then = agent.looked.unwrap_or(model.now);
            let since = match agent.looked {
                Some(at) => format!("last checked {} · Ctrl-L refreshes", clock(at, model.now)),
                None => format!("since {}", clock(agent.turn, model.now)),
            };
            // After some time without activity, report what is known instead of implying that the
            // model is thinking.
            let quiet = then.saturating_sub(agent.last) >= crate::goose::SIT_AFTER
                && agent.doing().is_none()
                && (agent.spend.open > 0 || agent.partial.is_some());
            let text = if agent.partial.is_some() && !quiet {
                "writing".to_string()
            } else if quiet {
                format!(
                    "still waiting for {} · no activity since {}",
                    if agent.partial.is_some() {
                        "the rest"
                    } else {
                        "a response"
                    },
                    clock(agent.last, model.now)
                )
            } else {
                doing(model, agent)
            };
            let since = if quiet && agent.looked.is_none() {
                String::new()
            } else {
                since
            };
            let what = |used: usize| {
                p(
                    S::Plain,
                    cut(
                        &text,
                        width.saturating_sub(display_width(&since) + used + 2),
                    ),
                )
            };
            match goose.as_deref() {
                Some([top, feet]) => {
                    out.push(top.clone());
                    let used = row_width(feet) + 2;
                    out.extend(spread(
                        [feet.clone(), vec![p(S::Plain, "  "), what(used)]].concat(),
                        vec![p(S::Dim, since.clone())],
                        width,
                    ));
                }
                _ => out.extend(spread(
                    vec![spindle(agent), what(2)],
                    vec![p(S::Dim, since.clone())],
                    width,
                )),
            }
        }
        State::Silent => {
            let head = format!("no activity since {} · ", clock(agent.last, model.now));
            let room = width.saturating_sub(display_width(&head) + 2);
            out.push(vec![
                p(S::Plain, format!("{} {head}", State::Silent.mark())),
                p(S::Plain, cut(&one_line(&agent.current_activity()), room)),
            ]);
        }
        _ => out.extend(goose.unwrap_or_default()),
    }
    // Unread messages, formatted as they will appear later, with a note about when they will
    // be read.
    if !agent.pending.is_empty() && row_width(out.last().unwrap_or(&Row::new())) > 0 {
        out.push(Row::new());
    }
    for (i, (_, text, after)) in agent.pending.iter().enumerate() {
        let when = match after {
            _ if !agent.busy() => "when you continue",
            true => "when it is done",
            false => "before its next step",
        };
        let last = if i + 1 == agent.pending.len() {
            " · /unsend"
        } else {
            ""
        };
        let when = format!("{when}{last}");
        // In a narrow window, the note is placed below the message.
        let room = width.saturating_sub(display_width(&when) + 4);
        let room = if room < 24 {
            width.saturating_sub(2)
        } else {
            room
        };
        out.extend(spread(
            vec![p(S::Dim, "% "), p(S::Plain, cut(&one_line(text), room))],
            vec![p(S::Dim, when)],
            width,
        ));
    }
    out
}

pub(crate) fn state_counts(agents: &[&Agent]) -> Row {
    let mut counts: Vec<(State, usize)> = Vec::new();
    for state in [
        State::NeedsYou,
        State::Failed,
        State::Silent,
        State::Working,
        State::Finished,
        State::Stopped,
    ] {
        let count = agents
            .iter()
            .filter(|a| a.state.word() == state.word())
            .count();
        if count > 0 {
            counts.push((state, count));
        }
    }
    let mut row = Row::new();
    for (i, (s, k)) in counts.iter().enumerate() {
        if i > 0 {
            row.push(p(S::Dim, " · "));
        }
        row.push(p(state_style(s), format!("{} {k} {}", s.mark(), s.word())));
    }
    row
}

// ---- thread list ----

pub(crate) fn names(agents: &[&Agent]) -> String {
    let mut names_list: Vec<&str> = agents.iter().map(|a| a.name.as_str()).collect();
    let more = names_list.len().saturating_sub(4);
    names_list.truncate(4);
    names_list.join(", ")
        + &if more > 0 {
            format!(" and {more} more")
        } else {
            String::new()
        }
}

pub(crate) fn subagents_failed(number: usize) -> String {
    format!("{} failed", plural(number, "subagent"))
}

/// A summary in one line, which shows whether anything needs the user's attention.
pub fn attention_summary(model: &Model) -> Vec<Row> {
    let hello = match hour(model.now) {
        5..=11 => "Good morning. ",
        12..=17 => "Good afternoon. ",
        18..=22 => "Good evening. ",
        _ => "Hello. ",
    };
    attention_summary_after(model, hello)
}

pub(crate) fn attention_summary_after(model: &Model, hello: &str) -> Vec<Row> {
    let asks = model.asks();
    // Older failures are marked in the list but not reported here.
    let news =
        |a: &Agent| model.looked.is_none() || model.now.saturating_sub(a.last) < 24 * 3600 * 1000;
    let failed: Vec<&Agent> = model
        .assignments()
        .filter(|a| a.state == State::Failed && !model.is_earlier(a) && news(a))
        .collect();
    let busy = model
        .assignments()
        .filter(|a| model.is_busy(&a.who))
        .count();
    let mut out: Vec<Row> = Vec::new();
    let mut row = vec![p(S::Plain, hello)];
    let damaged: Vec<&Agent> = model
        .assignments()
        .filter(|a| a.state == State::Damaged)
        .collect();
    // The greeting line is omitted if there are errors.
    let calm = failed.is_empty() && damaged.is_empty();
    if asks.is_empty() && calm {
        row.push(p(S::Bold, NOTHING));
    } else if !asks.is_empty() {
        row.push(p(
            S::Need,
            if asks.len() == 1 {
                "1 needs you: ".into()
            } else {
                format!("{} need you: ", asks.len())
            },
        ));
        row.push(p(S::Plain, names(&asks)));
    }
    if calm || !asks.is_empty() {
        out.push(std::mem::take(&mut row));
    }
    if !failed.is_empty() {
        row.push(p(S::Bad, format!("{} failed: ", failed.len())));
        row.push(p(S::Plain, format!("{}. ", names(&failed))));
    }
    let unknown: Vec<&Agent> = model
        .assignments()
        .filter(|a| a.state == State::Unknown)
        .collect();
    if !unknown.is_empty() {
        row.push(p(S::Bad, format!("{} unknown: ", unknown.len())));
        row.push(p(S::Plain, format!("{}. ", names(&unknown))));
    }
    if !damaged.is_empty() {
        row.push(p(S::Bad, format!("{} damaged: ", damaged.len())));
        row.push(p(S::Plain, format!("{}. ", names(&damaged))));
    }
    row.push(p(
        S::Dim,
        match busy {
            0 if !unknown.is_empty() => "Nothing else is known to be running.".into(),
            0 => "Nothing is running.".into(),
            n => format!("{n} working."),
        },
    ));
    // The thread itself has not failed and may not need these subagents. This is reported once and
    // not in red.
    let short: Vec<(&Agent, usize)> = model
        .assignments()
        .map(|a| (a, model.failed_subagents(a)))
        .filter(|x| x.1 > 0 && !model.is_earlier(x.0))
        .collect();
    if !short.is_empty() {
        let leads: Vec<&Agent> = short.iter().map(|x| x.0).collect();
        row.push(p(
            S::Plain,
            format!(
                " {} in {}.",
                subagents_failed(short.iter().map(|x| x.1).sum()),
                names(&leads)
            ),
        ));
    }
    // The work continues in a different process, and this page is not updated automatically.
    if let (Some(at), true) = (model.looked, busy > 0) {
        row.push(p(
            S::Dim,
            format!(" As of {}. Ctrl-L refreshes.", clock(at, model.now)),
        ));
    }
    out.push(row);
    out
}

/// The message displayed when the application quits.
pub fn goodbye(model: &Model) -> Vec<Row> {
    let busy = model
        .assignments()
        .filter(|a| model.is_busy(&a.who))
        .count();
    let mut out = Vec::new();
    if model.asks().is_empty() {
        let wish = match hour(model.now) {
            5..=11 => "Enjoy the morning.",
            12..=17 => "Enjoy the afternoon.",
            18..=22 => "Enjoy the evening.",
            _ => "Sleep well.",
        };
        out.push(vec![
            p(S::Bold, "Nothing needs your attention. "),
            p(S::Plain, wish),
        ]);
    } else {
        out.push(vec![
            p(
                S::Need,
                format!(
                    "{} still need{} you: ",
                    model.asks().len(),
                    if model.asks().len() == 1 { "s" } else { "" }
                ),
            ),
            p(S::Plain, names(&model.asks())),
        ]);
    }
    if busy > 0 {
        out.push(vec![p(
            S::Dim,
            format!(
                "{busy} continue{} without you.",
                if busy == 1 { "s" } else { "" }
            ),
        )]);
    }
    out
}

/// The most relevant information about a thread, as a verbatim quotation.
pub(crate) fn summary(model: &Model, agent: &Agent) -> (S, String) {
    if let Some(q) = model.asks_of(&agent.who).first() {
        let title = q.ask.as_ref().map_or(String::new(), |x| one_line(&x.title));
        let from = if q.is_subagent() && q.who != agent.who {
            format!("{}: ", q.short())
        } else {
            String::new()
        };
        return (S::Need, format!("{from}{title}"));
    }
    match &agent.state {
        State::Failed | State::Damaged | State::Unknown | State::Stopped
            if !agent.detail.is_empty() =>
        {
            (S::Plain, one_line(&agent.detail))
        }
        State::Failed | State::Damaged => (
            S::Plain,
            agent.failure().map_or(String::new(), |f| one_line(f.0)),
        ),
        State::Working if model.looked.is_some() => (S::Dim, String::new()),
        State::Working | State::Silent => (S::Dim, doing(model, agent)),
        _ => (
            S::Dim,
            agent
                .last_prose()
                .map(first_words)
                .unwrap_or_else(|| one_line(&agent.title)),
        ),
    }
}

/// The summary above the list. In a small window, only the numbers are displayed, because the list
/// contains the names.
pub(crate) fn list_summary(model: &Model, height: usize) -> Vec<Row> {
    let all: Vec<&Agent> = model
        .assignments()
        .filter(|a| !model.is_earlier(a))
        .collect();
    if height >= 16 || all.is_empty() {
        return attention_summary(model);
    }
    let asks = model.asks().len();
    let failed = all.iter().map(|a| model.failed_subagents(a)).sum();
    let mut row = state_counts(
        &all.into_iter()
            .filter(|a| a.state != State::NeedsYou)
            .collect::<Vec<_>>(),
    );
    if failed > 0 {
        row.push(p(S::Plain, format!(" · {}", subagents_failed(failed))));
    }
    if asks > 0 {
        row.splice(
            0..0,
            [
                p(
                    S::Need,
                    format!("? {asks} need{} you", if asks == 1 { "s" } else { "" }),
                ),
                p(S::Dim, " · "),
            ],
        );
    }
    vec![row]
}
