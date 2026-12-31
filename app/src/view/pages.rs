//! Detail pages: command output, status bar, context separator, costs, statistics, diff, and
//! role views.

use super::*;

pub fn detail_page(agent: &Agent, idx: usize, width: usize) -> Page {
    let mut page = Page::new();
    let entry = agent.entries.get(idx).map(|(_, entry)| entry);
    if let Some(Entry::Reasoning { kind, text, live }) = entry {
        let about = match kind {
            ReasoningKind::Text => "from the model",
            _ => "written by the provider, which does not return the reasoning itself",
        };
        let state = if *live {
            " · still being received"
        } else {
            ""
        };
        let label = reasoning_label(*kind);
        put(
            &mut page,
            prose(&format!("{label} · {about}{state}"), S::Dim, 0, width),
        );
        gap(&mut page);
        put(&mut page, prose(text, S::Plain, 2, width));
        return page;
    }
    if !entry.is_some_and(openable) {
        // The entry existed only while the response was being received, or its position was saved
        // by an earlier version.
        put(
            &mut page,
            vec![vec![p(S::Dim, "This output is no longer available.")]],
        );
        return page;
    }
    if let Some(Entry::Tool {
        id,
        verb,
        arg,
        end,
        out,
        cut,
        ms,
        used,
        ..
    }) = entry
    {
        let end = end.as_ref().map(|(e, how)| (e.as_str(), *how));
        let back = is_change(verb) && is_undone(agent, id);
        put(&mut page, vec![vec![p(S::Dim, format!("{verb} "))]]);
        put(&mut page, prose(arg, S::Bold, 2, width));
        if let Some((e, how)) = end {
            put(
                &mut page,
                vec![vec![p(
                    if how.is_ok() { S::Dim } else { S::Bad },
                    match how {
                        How::Unknown => format!("  {e}"),
                        _ if is_change(verb) => {
                            format!("  {e}{}", if back { " · undone since" } else { "" })
                        }
                        _ => {
                            let used = used.map_or(String::new(), |u| {
                                let peak = u.peak.map_or("unknown".into(), bytes);
                                format!(" · processor {} · memory {peak}", dur(u.cpu))
                            });
                            format!("  {e} · {}{used}", dur(*ms))
                        }
                    },
                )]],
            );
        }
        gap(&mut page);
        if is_change(verb) && out.iter().any(|l| l.starts_with("@@")) {
            hunks(
                &mut page,
                agent,
                out.iter().map(String::as_str),
                (verb != "deleted").then_some(arg.as_str()),
                false,
                width,
            );
            return page;
        }
        // Open only lines that this command is known to have shown, or files that it listed. Other
        // text that looks like a reference may be a number, part of a name, or a name in a
        // different directory.
        let lists = verb == "ran" && crate::cited::lists(arg);
        for (n, l) in out.iter().enumerate() {
            let row = vec![p(diff_style(verb, l), crate::text::clean(l))];
            // The source of the row itself, not a reference in its text.
            let own = |r: &Ref| {
                let mut at = l.splitn(3, ':');
                let path = at.next().map(crate::cited::plain);
                path.as_ref() == Some(&r.path)
                    && at.next().and_then(crate::cited::number) == Some(r.line)
                    && r.line == r.end
            };
            let target_for = |reference: &Ref| {
                let mut near = [n.checked_sub(1), Some(n + 1)]
                    .into_iter()
                    .flatten()
                    .filter_map(|i| out.get(i));
                let sure = match reference.file {
                    true => {
                        lists
                            && crate::cited::plain(l) == reference.path
                            && !near.any(|line| crate::cited::is_cut(line))
                    }
                    false => {
                        own(reference)
                            && agent
                                .evidence()
                                .shown_by(idx, &reference.path, reference.line)
                    }
                };
                let target = Target::Code(
                    reference.path.clone(),
                    reference.line,
                    reference.end,
                    (!reference.file).then_some(idx),
                );
                sure.then(|| Target::Link(n, Box::new(target)))
            };
            for mut line in linked_rows(row, agent, width - 2, target_for) {
                line.row.insert(0, p(S::Plain, "  "));
                for link in &mut line.links {
                    link.0 += 1;
                }
                page.push(line);
            }
        }
        if *cut > 0 {
            gap(&mut page);
            put(
                &mut page,
                prose(
                    &format!(
                        "This is the output sent to the model. {} more were omitted and are stored in the thread.",
                        bytes(*cut)
                    ),
                    S::Dim,
                    2,
                    width,
                ),
            );
        }
    }
    page
}

/// Whether the last turn contains any references that can be opened.
pub fn has_openable_references(agent: &Agent) -> bool {
    let from = agent.turns().last().copied().unwrap_or(0);
    let names = |t: &str| !crate::code::refs_in(t, |p| agent.evidence().knows(p)).is_empty();
    (from..agent.entries.len()).any(|i| match &agent.entries[i].1 {
        Entry::Tool { arg, .. } => names(arg) || openable(&agent.entries[i].1),
        Entry::Prose(t) | Entry::You { text: t, .. } => {
            names(t) || !pages_in(t, agent, None).is_empty()
        }
        _ => false,
    })
}

/// The text for `/copy`, unchanged, and its description.
pub fn copied(agent: &Agent, what: &str) -> Result<(String, String), String> {
    if let Ok(n) = what.parse::<usize>() {
        return match detail(agent, n).map(|i| &agent.entries[i].1) {
            Some(Entry::Tool { arg, out, .. }) => Ok((
                if out.is_empty() {
                    arg.clone()
                } else {
                    out.join("\n")
                },
                format!("the output of number {n}"),
            )),
            _ => Err("There is no output with that number.".into()),
        };
    }
    let answer = agent.last_prose().ok_or("There is no answer to copy.")?;
    match what {
        "" => Ok((
            answer.to_string(),
            "the last answer · /copy code copies only its code · /copy 2 an output".into(),
        )),
        "code" => match code_of(answer) {
            c if c.is_empty() => Err("The last answer has no code block.".into()),
            c => Ok((c, "the code in the last answer".into())),
        },
        _ => Err("Usage: /copy, /copy code or /copy N".into()),
    }
}

/// The fenced code blocks of a text, without the fences.
pub(crate) fn code_of(text: &str) -> String {
    let mut code = false;
    let mut out = Vec::new();
    for line in text.lines() {
        if line.trim_start().starts_with("```") {
            code = !code;
        } else if code {
            out.push(line);
        }
    }
    out.join("\n")
}

/// The status rows: the model, the cost of the thread and, if there is no separator line for it,
/// the context usage. `rows`: the number of available rows.
pub fn status_line(
    model: &Model,
    agent: &Agent,
    width: usize,
    rows: usize,
    seam: bool,
) -> Vec<Row> {
    // In a small window, only the model and the effort.
    let short = |(i, part): &(usize, &str)| *i == 0 || part.starts_with("effort ");
    let some: Vec<&str> = agent
        .route
        .split(" · ")
        .enumerate()
        .filter(|p| rows > 2 || short(p))
        .map(|p| p.1)
        .collect();
    let used = agent
        .effort_used
        .as_ref()
        .map_or(String::new(), |e| format!(" · provider reports effort {e}"));
    let spent = model.total(&agent.who);
    // The type of billing is part of the preceding text.
    let cost = match (
        spent.plan,
        spent.settled + spent.settled_n + spent.unknown + spent.searches,
    ) {
        (1.., 0) => plural(spent.plan as usize, "request"),
        _ => cost(&spent),
    };
    let context = agent
        .context
        .filter(|_| !seam)
        .map(|(c, limit)| format!("context {} · ", c.brief(limit)));
    let cost = context.unwrap_or_default() + &cost;
    let mut who_row = styled_route(&some.join(" · "), S::Dim);
    let used_text = one_line(&used);
    if !used_text.is_empty() {
        who_row.push(p(S::Dim, used_text));
    }
    if rows >= 2 && !agent.role.is_empty() {
        let writes = agent.reach.contains("can change");
        let cleaned = one_line(&agent.role);
        let role_name = cleaned.strip_prefix("role ").unwrap_or(&cleaned);
        let role_label = if writes {
            format!(" · role {role_name} (write)")
        } else {
            format!(" · role {role_name}")
        };
        who_row.push(p(if writes { S::Need } else { S::Dim }, role_label));
    }
    let notice = agent
        .view_notice
        .as_deref()
        .map(one_line)
        .filter(|n| !n.is_empty());
    let notice_rows = notice
        .as_deref()
        .map(|n| wrap_row(&vec![p(S::Need, format!("! {n}"))], width))
        .unwrap_or_default();
    // Keep the model and cost visible: if there is only one row, append the notice to them.
    let inline_notice = notice.filter(|_| rows <= notice_rows.len());
    if let Some(n) = &inline_notice {
        who_row.push(p(S::Need, format!(" · {n}")));
    }
    let mut out = if row_width(&who_row) + display_width(&cost) + 3 <= width {
        spread(who_row, vec![p(S::Dim, cost)], width)
    } else {
        let mut wrapped = wrap_row(&who_row, width);
        wrapped.extend(wrap_row(&vec![p(S::Dim, cost)], width));
        wrapped
    };
    if inline_notice.is_none() && !notice_rows.is_empty() {
        let mut all = notice_rows;
        all.extend(out);
        out = all;
    }
    if let Some((c, limit, why)) = agent
        .context
        .and_then(|(c, limit)| Some((c, limit, c.warning(limit)?)))
    {
        // The warning takes precedence over the names.
        let what = match seam {
            true => format!("! {why}. /omit-output frees up context."),
            false if why == crate::context::OVER => {
                format!(
                    "! context {}. {why}. /omit-output frees up context.",
                    c.brief(limit)
                )
            }
            false => format!(
                "! context {}: requests fail once it is full. /omit-output frees up context.",
                c.brief(limit)
            ),
        };
        // The warning must not displace the model and cost in a small window, and its suggestion
        // must not be truncated.
        let what = match why == crate::context::OVER {
            _ if rows > 2 || display_width(&what) <= width => what,
            true => "! Context full. Use /omit-output to continue.".into(),
            false => "! Context nearly full. Use /omit-output.".into(),
        };
        out.splice(0..0, wrap_row(&vec![p(S::Need, what)], width));
    }
    out.truncate(rows);
    out
}

/// The separator between the conversation and the input line, which shows the context usage as a
/// line in the color of the thread. Without color, the used part is drawn with a heavier line.
pub fn separator(agent: Option<&Agent>, left: &str, width: usize) -> Row {
    let (context, yarn) = (agent.and_then(|a| a.context), agent.map_or(0, |a| a.color));
    let mut right = context.map_or(String::new(), |(c, limit)| {
        format!("context {}", c.brief(limit))
    });
    let head = if left.is_empty() {
        String::new()
    } else {
        format!("{left} ")
    };
    // The context usage and the proportion read from the provider's cache. Neither is a cost.
    let cache = agent
        .and_then(|a| a.cache)
        .filter(|_| !right.is_empty())
        .map(|p| format!(" · cache {p}%"));
    let cache = cache
        .filter(|c| display_width(&head) + display_width(&right) + display_width(c) + 16 <= width)
        .unwrap_or_default();
    if display_width(&head) + display_width(&right) + 8 > width {
        right = right.replace("context ", "");
    }
    right += &cache;
    let room = width.saturating_sub(
        display_width(&head)
            + if right.is_empty() {
                0
            } else {
                display_width(&right) + 1
            },
    );
    let part = context
        .and_then(|(c, limit)| c.part(limit))
        .unwrap_or(0.0)
        .clamp(0.0, 1.0);
    let full = context.is_some_and(|(c, limit)| c.is_nearly_full(limit));
    // Display any nonzero usage, however small.
    let used_cells = if part > 0.0 {
        ((room as f64 * part).round() as usize).clamp(1, room.max(1))
    } else {
        0
    };
    let mut row = vec![
        p(S::Dim, head),
        p(
            if full { S::Need } else { S::Yarn(yarn) },
            "━".repeat(used_cells),
        ),
        p(S::Dim, "─".repeat(room - used_cells.min(room))),
    ];
    if !right.is_empty() {
        row.push(p(if full { S::Need } else { S::Dim }, format!(" {right}")));
    }
    row
}

/// A row whose second piece opens a file, provided that the file exists.
pub(crate) fn opens_file(
    page: &mut Page,
    agent: &Agent,
    row: Row,
    file: Option<&str>,
    line: usize,
) {
    let mut row = Line {
        row,
        ..Line::default()
    };
    if let Some(path) = file {
        let to = Target::Code(path.into(), line, line, None);
        row.links.push((1, Target::Link(page.len(), Box::new(to))));
        row.row[1].0 = S::Link(agent.color);
    }
    page.push(row);
}

/// The current position of a line from a patch, if it is unambiguous: either unchanged or the only
/// identical line.
pub(crate) fn is_at(file: &[String], number: usize, text: &str) -> Option<usize> {
    if file.get(number.checked_sub(1)?).is_some_and(|l| l == text) {
        return Some(number);
    }
    let mut same = file.iter().enumerate().filter(|(_, l)| *l == text);
    match (same.next(), same.next()) {
        (Some((i, _)), None) => Some(i + 1),
        _ => None,
    }
}

/// The lines of a patch without its headers, numbered as after the change. In each hunk, the first
/// changed line number opens the file at the current position of that line. The first position is
/// returned. If the file name is displayed (`named`), it is linked instead of the first
/// line number.
pub(crate) fn hunks<'a>(
    page: &mut Page,
    agent: &Agent,
    lines: impl Iterator<Item = &'a str>,
    file: Option<&str>,
    named: bool,
    width: usize,
) -> Option<usize> {
    const NO: usize = 5;
    // The number of the next line, and whether the link to the file is still to be added.
    let (mut n, mut first, mut to_come) = (0, true, false);
    let there = file.and_then(crate::code::read);
    let mut top = None;
    for line in lines {
        // `@@ -12,7 +12,8 @@`
        if let Some(from) = line
            .strip_prefix("@@ -")
            .and_then(|l| l.split('+').nth(1)?.split([',', ' ']).next()?.parse().ok())
        {
            if !std::mem::take(&mut first) {
                put(page, vec![vec![p(S::Dim, format!("{:>NO$}", "⋮"))]]);
            }
            (n, to_come) = (from, false);
            continue;
        }
        let (style, text) = (diff_style("edited", line), crate::text::clean(line));
        to_come |= line.starts_with(['+', '-']);
        let is_now = n > 0 && line.starts_with(['+', ' ']);
        let no = if is_now { n.to_string() } else { String::new() };
        let mut rows =
            wrap_row(&vec![p(style, text.clone())], width.saturating_sub(NO + 1)).into_iter();
        let pad = " ".repeat(NO.saturating_sub(no.len()));
        let row = [
            vec![p(S::Plain, pad), p(S::Dim, no), p(S::Plain, " ")],
            rows.next().unwrap_or_default(),
        ]
        .concat();
        let begins = is_now && std::mem::take(&mut to_come);
        let line = there
            .as_ref()
            .filter(|_| begins)
            .and_then(|f| is_at(f, n, text.get(1..)?));
        let more = line.is_some() && (top.is_some() || !named);
        top = top.or(line);
        opens_file(page, agent, row, file.filter(|_| more), line.unwrap_or(1));
        put(
            page,
            rows.map(|r| [vec![p(S::Plain, " ".repeat(NO + 1))], r].concat())
                .collect(),
        );
        n += usize::from(is_now);
    }
    top
}

/// The changes of the last turn. `undone`: whether they have been undone since.
pub fn diff(agent: &Agent, diff: &Diff, undone: bool, width: usize) -> Page {
    /// A file in a patch: its name, the type of change, and its lines.
    type File<'a> = (String, &'static str, Vec<&'a str>);
    let mut files: Vec<File> = Vec::new();
    // The remaining number of lines of the old and the new file. A new file header can start only
    // after these.
    let (mut old, mut new) = (0, 0);
    let mut lines = diff.patch.lines().peekable();
    while let Some(l) = lines.next() {
        if (old, new) == (0, 0) {
            if let Some(to) = lines.next_if(|n| l.starts_with("--- ") && n.starts_with("+++ ")) {
                let name = |side: &str| crate::text::clean(side.get(6..).unwrap_or(""));
                files.push(match (l, to) {
                    ("--- /dev/null", _) => (name(to), "created", Vec::new()),
                    (_, "+++ /dev/null") => (name(l), "deleted", Vec::new()),
                    _ => (name(to), "edited", Vec::new()),
                });
                continue;
            }
        }
        if let Some(at) = l.strip_prefix("@@ -") {
            let many = |side: Option<&str>| {
                let side = side.and_then(|s| s.split(' ').next()).unwrap_or("");
                side.split_once(',')
                    .map_or(1, |n| n.1.parse::<usize>().unwrap_or(0))
            };
            (old, new) = (many(Some(at)), many(at.split_once('+').map(|x| x.1)));
        } else {
            old = old.saturating_sub(usize::from(l.starts_with(['-', ' '])));
            new = new.saturating_sub(usize::from(l.starts_with(['+', ' '])));
        }
        if let Some(f) = files.last_mut() {
            f.2.push(l);
        }
    }
    let count =
        |lines: &[&str], sign: char| lines.iter().filter(|l| l.starts_with(sign)).count() as u64;
    let sum = |sign| files.iter().map(|f| count(&f.2, sign)).sum();
    let mut page = Page::new();
    let mut title = format!("  {}", plural(files.len(), "file"));
    let all = counts(sum('+'), sum('-'));
    if !all.is_empty() {
        title += &format!(" · {all}");
    }
    put(
        &mut page,
        vec![vec![p(S::Bold, "Last change"), p(S::Dim, title)]],
    );
    if let Some(asked) = &diff.asked {
        put(
            &mut page,
            prose(&format!("for “{asked}”"), S::Dim, 0, width),
        );
    }
    // After an undo, the statements about the changes no longer apply.
    let since = ["undone since".to_string()];
    for line in if undone { &since[..] } else { &diff.about } {
        put(&mut page, prose(line, S::Plain, 0, width));
    }
    if diff.undoable.is_some() && !undone {
        let row = vec![p(S::Plain, "  "), p(S::Bold, "Undo this change")];
        link(&mut page, vec![row], Target::Undo);
    }
    for (name, how, lines) in &files {
        gap(&mut page);
        let there = (*how != "deleted").then_some(name.as_str());
        let row = vec![
            p(S::Plain, format!("{how} ")),
            p(S::Bold, name.as_str()),
            p(
                S::Dim,
                format!("  {}", counts(count(lines, '+'), count(lines, '-'))),
            ),
        ];
        let head = page.len();
        page.push(Line::default());
        let top = hunks(&mut page, agent, lines.iter().copied(), there, true, width);
        let below = page.split_off(head + 1);
        page.pop();
        opens_file(&mut page, agent, row, there, top.unwrap_or(1));
        page.extend(below);
    }
    page
}

/// The usage of all threads, by day, model and provider.
pub fn costs(all: &Costs, width: usize) -> Page {
    let mut page = Page::new();
    let day = |r: &CostRow| r.day.as_deref().map_or("undated".into(), date::show_day);
    let some = |n: u64| {
        if n == 0 {
            "-".to_string()
        } else {
            n.to_string()
        }
    };
    let cells = |s: &Sum| {
        [
            s.settled.clone().unwrap_or("-".into()),
            some(s.unknown),
            some(s.plan),
        ]
    };
    let line = |day: String, model: &str, through: &str, [settled, unknown, plan]: [String; 3]| {
        [day, model.into(), through.into(), settled, unknown, plan].map(|t| crate::text::clean(&t))
    };
    let mut table =
        vec![["DAY", "MODEL", "THROUGH", "SETTLED", "UNKNOWN", "PLAN"].map(str::to_string)];
    table.extend(
        all.rows
            .iter()
            .map(|r| line(day(r), &r.model, &r.through, cells(&r.sum))),
    );
    table.push(line("total".into(), "", "", cells(&all.total)));
    let wide = |i: usize| {
        table
            .iter()
            .map(|r| display_width(&r[i]))
            .max()
            .unwrap_or(0)
    };
    let columns = [wide(0).max(10), wide(1), wide(2), wide(3), 7, 5];
    let narrow = columns.iter().sum::<usize>() + 2 * (columns.len() - 1) > width;
    if narrow {
        // Each row is split into two.
        let entry = |page: &mut Page, name: &str, style: S, through: Option<&str>, s: &Sum| {
            let settled = s.settled.clone().unwrap_or_default();
            put(
                page,
                spread(
                    vec![p(style, crate::text::clean(name))],
                    vec![p(style, settled)],
                    width,
                ),
            );
            let counts = [(s.unknown, "unknown"), (s.plan, "on your subscription")];
            let counts = counts
                .iter()
                .filter(|c| c.0 > 0)
                .map(|c| format!("{} {}", c.0, c.1));
            let more = through
                .map(str::to_string)
                .into_iter()
                .chain(counts)
                .collect::<Vec<_>>()
                .join(" · ");
            put(page, prose(&crate::text::clean(&more), S::Dim, 4, width));
        };
        let mut last = None;
        for row in &all.rows {
            if last.replace(day(row)) != Some(day(row)) {
                put(
                    &mut page,
                    vec![vec![p(S::Bold, crate::text::clean(&day(row)))]],
                );
            }
            entry(
                &mut page,
                &format!("  {}", row.model),
                model_style(&row.model, S::Plain),
                Some(&row.through),
                &row.sum,
            );
        }
        entry(&mut page, "total", S::Bold, None, &all.total);
    } else {
        for (i, r) in table.iter().enumerate() {
            let pad_col =
                |col: usize| " ".repeat(columns[col].saturating_sub(display_width(&r[col])));
            let style = if i == 0 || i == table.len() - 1 {
                S::Bold
            } else {
                S::Plain
            };
            let model_cell_style = if i == 0 || i == table.len() - 1 {
                style
            } else {
                model_style(&r[1], style)
            };
            let right = (3..6)
                .map(|col| format!("{}{}", pad_col(col), r[col]))
                .collect::<Vec<_>>()
                .join("  ");
            let row = vec![
                p(style, format!("{}{}  ", r[0], pad_col(0))),
                p(model_cell_style, r[1].clone()),
                p(
                    style,
                    format!("{}  {}{}  {right}", pad_col(1), r[2], pad_col(2)),
                ),
            ];
            put(&mut page, wrap_row(&row, width));
        }
    }
    if !all.missing.is_empty() {
        gap(&mut page);
    }
    for what in &all.missing {
        put(
            &mut page,
            prose(&crate::text::clean(what), S::Plain, 0, width),
        );
    }
    gap(&mut page);
    let what = "THROUGH is the provider. SETTLED is the cost reported by providers. UNKNOWN is the number of requests without a reported cost. PLAN is the number of requests on your subscription. /cost NAME shows one thread.";
    let brief = "The amounts were reported by providers. Unknown is the number of requests without a reported cost. /cost NAME shows one thread.";
    let what = if narrow { brief } else { what };
    put(&mut page, prose(what, S::Dim, 0, width));
    page
}

/// The usage of all threads by period and by model. A figure that no provider reported is shown
/// as unavailable.
pub fn stats(all: &Stats, model: &Model, width: usize) -> Page {
    let mut page = Page::new();
    let number = |u: &Usage, n: Option<u64>| match n {
        Some(n) => count(n),
        None if u.requests == 0 => "-".into(),
        None => "unavailable".into(),
    };
    let some = |n: u64| match n {
        0 => "-".to_string(),
        n => count(n),
    };
    let percent = |u: &Usage| match u.cache_percent {
        Some(p) => format!("{p:.1}%"),
        None => number(u, None),
    };
    let time = |u: &Usage| u.ms.map_or(number(u, None), work_time);
    type Cell<'a> = &'a dyn Fn(&Usage) -> String;
    let rows: [(&str, Cell); 12] = [
        ("requests", &|u| count(u.requests)),
        ("  by subagents", &|u| count(u.by_subagents)),
        ("  incomplete", &|u| some(u.incomplete)),
        ("input tokens", &|u| number(u, u.tokens_in)),
        ("  read from cache", &|u| number(u, u.tokens_cached)),
        ("  cache hit rate", &percent),
        ("output tokens", &|u| number(u, u.tokens_out)),
        ("response time", &time),
        ("settled cost", &|u| {
            u.cost.settled.clone().unwrap_or("-".into())
        }),
        ("unknown costs", &|u| some(u.cost.unknown)),
        ("on subscriptions", &|u| some(u.cost.plan)),
        ("web searches", &|u| some(u.searches)),
    ];
    // In a narrow window, only the first and the last period fit.
    let fits = |shown: &[&(String, Usage)]| {
        let of = |(name, u): &(String, Usage)| {
            let cells = rows.iter().map(|(_, cell)| display_width(&cell(u)));
            cells.max().unwrap_or(0).max(display_width(name))
        };
        shown.iter().map(|p| of(p)).collect::<Vec<_>>()
    };
    const LABEL: usize = 17;
    let mut shown: Vec<&(String, Usage)> = all.periods.iter().collect();
    let mut columns = fits(&shown);
    let mut dropped_periods: Vec<String> = Vec::new();
    while LABEL + columns.iter().map(|c| c + 2).sum::<usize>() > width && shown.len() > 2 {
        let removed = shown.remove(shown.len() - 2);
        dropped_periods.push(removed.0.clone());
        columns = fits(&shown);
    }
    let mut put_row = |label: &str, style: S, cells: Vec<String>| {
        let mut row = vec![p(S::Dim, pad(label, LABEL))];
        for (cell, wide) in cells.iter().zip(&columns) {
            let cell = crate::text::clean(cell);
            let space = " ".repeat(2 + wide.saturating_sub(display_width(&cell)));
            row.push(p(style, space + &cell));
        }
        put(&mut page, wrap_row(&row, width));
    };
    let names = shown.iter().map(|(name, _)| name.to_uppercase()).collect();
    put_row("", S::Bold, names);
    for (label, cell) in &rows {
        put_row(
            label,
            S::Plain,
            shown.iter().map(|(_, u)| cell(u)).collect(),
        );
    }

    if all.models.iter().any(|(_, _, u)| u.requests > 0) {
        gap(&mut page);
        put(&mut page, vec![vec![p(S::Bold, "Models")]]);
    }
    for (model, through, u) in all.models.iter().filter(|(_, _, u)| u.requests > 0) {
        let model_text = crate::text::clean(model);
        let left = vec![
            p(S::Plain, "  "),
            p(model_style(&model_text, S::Plain), model_text),
        ];
        let right = vec![p(S::Plain, plural(u.requests as usize, "request"))];
        put(&mut page, spread(left, right, width));
        let mut more = vec![crate::text::clean(through)];
        match (u.tokens_in, u.tokens_out) {
            (None, None) => more.push("token counts unavailable".into()),
            (given, received) => more.push(format!(
                "{} tokens in, {} out",
                number(u, given),
                number(u, received)
            )),
        }
        if u.incomplete > 0 && u.tokens_in.is_some() {
            more.push(format!("{} incomplete", count(u.incomplete)));
        }
        more.extend(u.cache_percent.map(|c| format!("{c:.1}% from cache")));
        more.extend(u.cost.settled.clone());
        if u.cost.unknown > 0 {
            more.push(format!("{} at unknown cost", count(u.cost.unknown)));
        }
        put(&mut page, prose(&more.join(" · "), S::Dim, 4, width));
    }

    let mut facts: Vec<(&str, String, Option<&str>)> = Vec::new();
    if let Some((day, n)) = &all.busiest_day {
        let count_text = plural(*n as usize, "request");
        facts.push((
            "busiest day",
            format!("{}, {count_text}", date::show_day(day)),
            None,
        ));
    }
    if let Some((n, model)) = &all.longest_response {
        let what = format!("{} tokens, {model}", count(*n));
        facts.push(("longest response", what, None));
    }
    if let Some((name, ms)) = &all.longest_working_thread {
        let what = format!("{name}, {}", work_time(*ms));
        facts.push(("most time", what, Some(name)));
    }
    if let Some((name, cost)) = &all.most_expensive_thread {
        facts.push(("highest cost", format!("{name}, {cost}"), Some(name)));
    }
    if !facts.is_empty() {
        gap(&mut page);
        put(&mut page, vec![vec![p(S::Bold, "Records")]]);
    }
    for (label, what, thread) in facts {
        let rows = labelled(label, &crate::text::clean(&what), S::Plain, width);
        match thread.and_then(|name| model.agents.iter().find(|a| a.name == name)) {
            Some(a) => link(&mut page, rows, Target::Talk(a.who.clone())),
            None => put(&mut page, rows),
        }
    }

    gap(&mut page);
    for what in &all.missing {
        put(
            &mut page,
            prose(&crate::text::clean(what), S::Plain, 0, width),
        );
    }
    let mut notes = Vec::new();
    if !dropped_periods.is_empty() {
        dropped_periods.reverse();
        notes.push(format!(
            "A wider window also shows {}.",
            dropped_periods.join(" and ")
        ));
    }
    if let Some((_, u)) = all.periods.last() {
        if u.incomplete > 0 {
            notes.push("Incomplete requests are missing from at least one sum of tokens or time: the provider didn't report the figure, no result was recorded, or the thread was deleted before Skein kept them.".into());
        }
        if u.of_unknown_origin > 0 {
            notes.push(format!(
                "For {} requests of deleted threads, it was not kept whether a subagent sent them.",
                count(u.of_unknown_origin)
            ));
        }
    }
    notes.push("/cost shows the cost by day. skein stats --delete-records, in a shell, deletes the usage records of deleted threads.".into());
    put(&mut page, prose(&notes.join(" "), S::Dim, 0, width));
    page
}

pub(crate) fn work_time(ms: Ms) -> String {
    match ms / 1000 {
        s @ 0..=59 => format!("{s} s"),
        s @ 60..=3599 => format!("{} min", s / 60),
        s => format!("{} h {} min", s / 3600, s % 3600 / 60),
    }
}

/// The narrowest window in which the page of a role has two columns.
pub(crate) const ROLE_COLUMNS: usize = 96;

/// The numeric settings that accept a number typed by the user.
pub(crate) fn role_numeric_setting(key: &str) -> bool {
    ["minutes", "requests", "commands", "warn", "stop"].contains(&key)
}

/// The inline edit of one setting of a role.
#[derive(Clone, Copy, Debug, Default)]
pub struct RoleEditing<'a> {
    pub key: &'a str,
    pub cursor: usize,
    pub typed: &'a str,
    pub note: Option<&'a str>,
}

/// A human-readable summary of the pending changes of a role.
pub fn pending_summary(
    role: &crate::event::RolePage,
    pending: &std::collections::BTreeMap<String, String>,
) -> String {
    let mut parts = Vec::new();
    for setting in &role.settings {
        let Some(value) = pending.get(&setting.key) else {
            continue;
        };
        let shown = if value.is_empty() {
            "default".to_string()
        } else if setting.many {
            value
                .split(',')
                .filter(|v| !v.is_empty())
                .collect::<Vec<_>>()
                .join(", ")
        } else {
            value.clone()
        };
        parts.push(format!("{} → {}", setting.label, shown));
    }
    let mut extra: Vec<&String> = pending
        .keys()
        .filter(|key| !role.settings.iter().any(|s| s.key == **key))
        .collect();
    extra.sort();
    for key in extra {
        let value = &pending[key];
        let shown = if value.is_empty() {
            "default".to_string()
        } else {
            value.split(',').collect::<Vec<_>>().join(", ")
        };
        parts.push(format!("{key} → {shown}"));
    }
    format!("Pending: {}", parts.join(", "))
}

fn effective_choice_on(
    setting: &crate::event::Setting,
    choice: &crate::event::SettingChoice,
    pending: &std::collections::BTreeMap<String, String>,
) -> bool {
    let Some(value) = pending.get(&setting.key) else {
        return choice.on;
    };
    if value.is_empty() {
        // A reset returns to the inherited value, whose selected choices are not listed here.
        return false;
    }
    if setting.many {
        match setting.key.as_str() {
            "subagents" if value == "auto" || value == "none" => choice.value == *value,
            "subagents" if choice.value == "auto" || choice.value == "none" => false,
            "delegate_roles" | "allow_project_roles" | "mcp" if value == "none" => {
                choice.value == "none"
            }
            "delegate_roles" | "allow_project_roles" | "mcp" if choice.value == "none" => false,
            _ => value.split(',').any(|v| v == choice.value),
        }
    } else {
        match &choice.sets {
            Some(sets) => sets == value,
            None => choice.value == *value,
        }
    }
}

fn search_not_configured(setting: &crate::event::Setting) -> bool {
    setting.key == "search" && setting.choices.is_empty()
}

fn not_configured_description() -> &'static str {
    "Not configured. Create ~/.config/skein/search/parallel.json with your Parallel API key and price to let \
     subagents search the web. Press Enter to run guided Parallel search setup (EU ZDR default, 0600 key file, \
     optional test query)."
}

fn choice_badge(choice: &crate::event::SettingChoice) -> Option<(S, String)> {
    let badge = choice.readiness.badge(choice.readiness_note.as_deref())?;
    let style = match choice.readiness {
        crate::event::Readiness::NotReady => S::Bad,
        _ => S::Dim,
    };
    Some((style, badge))
}

fn readiness_note(choice: &crate::event::SettingChoice) -> Option<&str> {
    choice
        .readiness_note
        .as_deref()
        .map(str::trim)
        .filter(|note| !note.is_empty())
}

fn current_readiness(setting: &crate::event::Setting) -> Option<(S, String)> {
    let choice = setting.choices.iter().find(|choice| {
        choice.on && (choice.value == setting.current_value || setting.key == "default")
    })?;
    choice_badge(choice)
}

/// The explanation of a setting, its possible values and the effect of a reset.
pub(crate) fn setting_details(
    setting: &crate::event::Setting,
    pending: &std::collections::BTreeMap<String, String>,
    width: usize,
) -> Vec<Row> {
    let mut out = vec![vec![p(S::Bold, format!("  {}", setting.label))]];
    out.extend(prose(&setting.description, S::Plain, 2, width));
    if search_not_configured(setting) {
        out.push(Row::new());
        out.extend(prose(not_configured_description(), S::Plain, 2, width));
        return out;
    }
    out.push(Row::new());
    for choice in &setting.choices {
        let on = effective_choice_on(setting, choice, pending);
        let mark = match (setting.many, on) {
            (true, true) => "[x]",
            (true, false) => "[ ]",
            (false, true) => "(•)",
            (false, false) => "( )",
        };
        let style = if on { S::Bold } else { S::Plain };
        let mut row = vec![p(style, format!("  {mark} {}", clean(&choice.value)))];
        if let Some((badge_style, badge)) = choice_badge(choice) {
            row.push(p(S::Plain, "  "));
            row.push(p(badge_style, badge));
        }
        out.extend(wrap_row(&row, width));
        if !choice.description.is_empty() {
            out.extend(prose(&clean(&choice.description), S::Dim, 6, width));
        }
        if choice.readiness == crate::event::Readiness::UnverifiableOffline {
            if let Some(note) = readiness_note(choice) {
                out.extend(prose(&clean(note), S::Dim, 6, width));
            }
        }
        if let Some(extends) = &choice.extends {
            if !choice.on || pending.contains_key(&setting.key) {
                out.extend(prose(&format!("Adds: {extends}"), S::Need, 6, width));
            }
        }
    }
    out.push(Row::new());
    let reset = match &setting.reset {
        Some(r) => format!("r resets it to: {}", clean(&r.value)),
        None => "This is the default value.".into(),
    };
    out.extend(prose(&reset, S::Dim, 2, width));
    out
}

/// The active inline editor of a setting: its choices, descriptions, cascade warnings and optional
/// number entry. `cursor` marks the highlighted choice, or the reset row after the choices.
pub(crate) fn setting_edit_details(
    setting: &crate::event::Setting,
    edit: RoleEditing<'_>,
    pending: &std::collections::BTreeMap<String, String>,
    width: usize,
) -> Vec<Row> {
    let mut out = vec![vec![p(S::Bold, format!("  {}", setting.label))]];
    out.extend(prose(&setting.description, S::Plain, 2, width));
    if search_not_configured(setting) {
        out.push(Row::new());
        out.extend(prose(not_configured_description(), S::Plain, 2, width));
        if let Some(note) = edit.note {
            out.push(Row::new());
            out.extend(prose(note, S::Need, 2, width));
        }
        out.push(Row::new());
        out.extend(prose("← / Esc done", S::Dim, 2, width));
        return out;
    }
    out.push(Row::new());
    for (i, choice) in setting.choices.iter().enumerate() {
        let active = effective_choice_on(setting, choice, pending);
        let cursor = i == edit.cursor;
        let mark = match (setting.many, active) {
            (true, true) => "[x]",
            (true, false) => "[ ]",
            (false, true) => "(•)",
            (false, false) => "( )",
        };
        let marker = if cursor { "› " } else { "  " };
        let style = match (cursor, active) {
            (true, _) => S::Here,
            (false, true) => S::Bold,
            (false, false) => S::Plain,
        };
        let mut row = vec![p(
            style,
            format!("  {marker}{mark} {}", clean(&choice.value)),
        )];
        if let Some((badge_style, badge)) = choice_badge(choice) {
            row.push(p(S::Plain, "  "));
            row.push(p(badge_style, badge));
        }
        out.extend(wrap_row(&row, width));
        if !choice.description.is_empty() {
            out.extend(prose(&clean(&choice.description), S::Dim, 6, width));
        }
        if cursor && choice.readiness == crate::event::Readiness::UnverifiableOffline {
            if let Some(note) = readiness_note(choice) {
                out.extend(prose(&clean(note), S::Dim, 6, width));
            }
        }
        if let Some(extends) = &choice.extends {
            if cursor || active {
                out.extend(prose(&format!("Adds: {extends}"), S::Need, 6, width));
            }
        }
        if cursor && active && !choice.removes_from.is_empty() {
            let labels = choice.removes_from.join(" and ");
            let warning = if setting.key == "routes" {
                format!("Removing {} also removes it from {labels}", choice.value)
            } else {
                format!("Removing {} also changes {labels}", choice.value)
            };
            out.extend(prose(&warning, S::Need, 2, width));
        }
    }
    if let Some(reset) = &setting.reset {
        let at_reset = edit.cursor == setting.choices.len();
        let marker = if at_reset { "› " } else { "  " };
        let style = if at_reset { S::Here } else { S::Dim };
        let row = vec![p(
            style,
            format!("  {marker}↺ reset to {}", clean(&reset.value)),
        )];
        out.extend(wrap_row(&row, width));
    }
    if role_numeric_setting(&setting.key) {
        out.push(Row::new());
        let shown = match edit.typed.is_empty() {
            true => "type a number".to_string(),
            false => edit.typed.to_string(),
        };
        let style = if edit.typed.is_empty() {
            S::Dim
        } else {
            S::Bold
        };
        out.push(vec![
            p(S::Plain, "  Custom: "),
            p(style, format!("[ {shown}▏ ]")),
        ]);
    }
    if let Some(note) = edit.note {
        out.push(Row::new());
        out.extend(prose(note, S::Need, 2, width));
    }
    out.push(Row::new());
    let hint = if role_numeric_setting(&setting.key) {
        "← / Esc done · type a number, then Enter · Space/Enter selects a preset"
    } else if setting.many {
        "← / Esc done · Space/Enter toggle · ↑ ↓ choose"
    } else {
        "← / Esc done · Space/Enter selects"
    };
    out.extend(prose(hint, S::Dim, 2, width));
    out
}

/// The header, facts, settings and source files of a role. `highlight` marks a setting that is
/// being edited.
fn role_body(
    name: &str,
    role: &crate::event::RolePage,
    pending: &std::collections::BTreeMap<String, String>,
    width: usize,
    left_width: usize,
    highlight: Option<&str>,
) -> (Page, usize) {
    let mut page = Page::new();
    let source = match role.prompt_source.as_str() {
        "" => "prompt".to_string(),
        other => format!("{other} prompt"),
    };
    let (title, rest) = if role.thread {
        (format!("Thread {name}"), " · recorded settings".to_string())
    } else {
        let rest = if role.project {
            " · project role · read-only".to_string()
        } else if let Some(parent) = &role.inherits {
            format!(" · inherits {parent} ({source}) · applies to new threads")
        } else if role.is_user_role {
            format!(" · your role ({source}) · applies to new threads")
        } else {
            format!(" · built-in role ({source}) · applies to new threads")
        };
        (format!("Role {name}"), rest)
    };
    let head = vec![p(S::Bold, title), p(S::Dim, rest)];
    for row in wrap_row(&head, width) {
        put(&mut page, vec![row]);
    }
    for about in role_facts(role, "for") {
        put(&mut page, prose(&about, S::Plain, 2, left_width));
    }
    let right_from = page.len().max(2);
    let mut group = "";
    for setting in &role.settings {
        if setting.group != group {
            gap(&mut page);
            group = &setting.group;
            put(&mut page, vec![vec![p(S::Bold, format!("  {group}"))]]);
        }
        const L: usize = 20;
        let pending_here = pending.contains_key(&setting.key);
        let editing_here = highlight == Some(setting.key.as_str());
        let label_style = if pending_here || editing_here {
            S::Need
        } else {
            S::Plain
        };
        let value_style = if pending_here { S::Need } else { S::Plain };
        let is_search = search_not_configured(setting);
        let base_value = if is_search {
            "not configured — Enter to set up".to_string()
        } else {
            clean(&setting.current_value)
        };
        let value_text = if pending_here {
            format!("{base_value} *")
        } else {
            base_value
        };
        let mut rows = if left_width < 46 || is_search {
            let mut rows = vec![vec![
                p(label_style, "  "),
                p(label_style, setting.label.clone()),
            ]];
            rows.extend(prose(&value_text, value_style, 4, left_width));
            rows
        } else {
            let mut rows = prose(&value_text, value_style, 2 + L, left_width);
            if let Some(first) = rows.first_mut() {
                let text = first.split_off(1);
                *first = vec![
                    p(S::Plain, "  "),
                    p(label_style, pad(&setting.label, L - 1)),
                    p(S::Plain, " "),
                ];
                first.extend(text);
            }
            rows
        };
        if let Some((badge_style, badge)) = current_readiness(setting) {
            let indent = if left_width < 46 || is_search {
                4
            } else {
                2 + L
            };
            let placed = rows
                .iter_mut()
                .rev()
                .find(|row| row.iter().any(|(_, text)| !text.trim().is_empty()))
                .is_some_and(|row| {
                    if row_width(row) + 2 + display_width(&badge) <= left_width {
                        row.push(p(S::Plain, "  "));
                        row.push(p(badge_style, badge.clone()));
                        true
                    } else {
                        false
                    }
                });
            if !placed {
                rows.extend(prose(&badge, badge_style, indent, left_width));
            }
        }
        if role.project {
            put(&mut page, rows)
        } else {
            link(&mut page, rows, Target::Set(setting.key.clone()))
        }
    }
    if role.settings.is_empty() {
        for (what, is) in &role.facts {
            put(&mut page, labelled(what, &clean(is), S::Plain, left_width));
        }
    }
    if !role.project && !role.thread {
        gap(&mut page);
        put(&mut page, vec![vec![p(S::Bold, "  Source & Files")]]);
        for (label, file) in [
            ("Edit prompt (e)", RoleFile::Prompt),
            ("Edit JSON (E)", RoleFile::Settings),
        ] {
            let row = vec![p(S::Plain, "  "), p(S::Plain, format!("{label:20}"))];
            link(&mut page, vec![row], Target::Edit(file));
        }
    }
    (page, right_from)
}

/// The settings of a role and, for the selected one, its explanation or inline editor. In a narrow
/// window, editing a setting shows only that setting at full width.
pub fn role(
    name: &str,
    role: &crate::event::RolePage,
    selected: Option<&Target>,
    width: usize,
    pending: &std::collections::BTreeMap<String, String>,
    editing: Option<RoleEditing<'_>>,
) -> Page {
    let two = width >= ROLE_COLUMNS;
    let whole = width;
    // Keep enough room for the inline editor of a route and its cascade warning. Wider windows use
    // the middle, while narrower two-column windows give the right pane the space it needs.
    let standard_at = whole / 2 + 1;
    let at = if two && editing.is_some() && whole < 118 {
        whole.saturating_sub(58).max(28).min(standard_at)
    } else {
        standard_at
    };
    let left_width = if two {
        match at == standard_at {
            true => width / 2 - 2,
            false => at.saturating_sub(2),
        }
    } else {
        width
    };
    if let Some(edit) = editing.filter(|_| !two) {
        if let Some(setting) = role.settings.iter().find(|s| s.key == edit.key) {
            let mut page = Page::new();
            put(
                &mut page,
                setting_edit_details(setting, edit, pending, width),
            );
            return page;
        }
    }
    let highlight = editing.map(|e| e.key);
    let (mut page, right_from) = role_body(name, role, pending, width, left_width, highlight);
    if !two {
        gap(&mut page);
        if !role.thread {
            put(&mut page, role_prompt(role, left_width));
            gap(&mut page);
        }
        put(&mut page, role_details(role, left_width));
        return page;
    }
    let right_width = whole.saturating_sub(at + 2).max(16);
    let right = if let Some(edit) = editing {
        role.settings
            .iter()
            .find(|s| s.key == edit.key)
            .map_or(Vec::new(), |s| {
                setting_edit_details(s, edit, pending, right_width)
            })
    } else {
        match selected {
            Some(Target::Set(key)) => role
                .settings
                .iter()
                .find(|s| s.key == *key)
                .map_or(Vec::new(), |s| setting_details(s, pending, right_width)),
            Some(Target::Edit(RoleFile::Prompt)) => role_prompt(role, right_width),
            Some(Target::Edit(RoleFile::Settings)) => role_details(role, right_width),
            _ if role.thread => Vec::new(),
            _ => [
                role_prompt(role, right_width),
                vec![Row::new()],
                role_details(role, right_width),
            ]
            .concat(),
        }
    };
    // The explanation is next to the settings, separated by a line.
    page.resize(page.len().max(right_from + right.len()), Line::default());
    let mut right = right.into_iter();
    for line in page.iter_mut().skip(right_from) {
        line.row = crate::text::fit(&line.row, at.saturating_sub(2));
        let space = at.saturating_sub(1).saturating_sub(row_width(&line.row));
        line.row.push(p(S::Plain, " ".repeat(space)));
        line.row.push(p(S::Dim, " │ "));
        line.row.extend(right.next().unwrap_or_default());
    }
    page
}

pub(crate) fn role_facts(role: &crate::event::RolePage, what: &str) -> Vec<String> {
    role.facts
        .iter()
        .filter(|f| f.0 == what)
        .map(|f| clean(&f.1))
        .collect()
}

pub(crate) fn role_prompt(role: &crate::event::RolePage, width: usize) -> Vec<Row> {
    if role.prompt.is_empty() {
        return vec![vec![p(S::Bold, "  This role has no prompt")]];
    }
    let mut out = vec![vec![p(S::Bold, "  Prompt")]];
    out.extend(prose(&clean(&role.prompt), S::Plain, 2, width));
    out
}

pub(crate) fn role_details(role: &crate::event::RolePage, width: usize) -> Vec<Row> {
    let mut out = vec![vec![p(S::Bold, "  Details")]];
    let mut known = |what: &str, all: Vec<String>| {
        for (i, is) in all.iter().enumerate() {
            out.extend(labelled(if i == 0 { what } else { "" }, is, S::Dim, width));
        }
    };
    known("source", role_facts(role, "source"));
    known("precedence", role_facts(role, "precedence"));
    known("inherits", role_facts(role, "inherits"));
    known("models", role_facts(role, "model"));
    known("commands", role_facts(role, "commands"));
    known("delegation", role_facts(role, "delegation"));
    known("errors", role_facts(role, "errors"));
    known("from", role_facts(role, "from"));
    if !role.followers.is_empty() {
        known("inherited by", vec![role.followers.join(", ")]);
    }
    if role.project {
        known(
            "changed by",
            vec!["the files of this project, which can't grant more than your own role".into()],
        );
    }
    out
}

pub fn cost_page(model: &Model, agent: &Agent, width: usize) -> Page {
    let spent = model.total(&agent.who);
    let mut page = Page::new();
    put(
        &mut page,
        vec![vec![p(S::Bold, format!("Usage of {}", agent.name))]],
    );
    gap(&mut page);
    let exact = |n: u64| {
        format!(
            "${}.{}",
            n / 1_000_000_000_000,
            if n.is_multiple_of(1000) {
                format!("{:09}", n / 1000 % 1_000_000_000)
            } else {
                format!("{:012}", n % 1_000_000_000_000)
            }
        )
    };
    let mut say =
        |label: &str, text: String| put(&mut page, labelled(label, &text, S::Plain, width));
    say(
        "Settled",
        if spent.settled_n > 0 {
            format!(
                "{} for {}, as reported by the provider",
                exact(spent.settled.saturating_sub(spent.in_original)),
                plural(spent.settled_n as usize, "request")
            )
        } else {
            "nothing".into()
        },
    );
    if spent.in_original > 0 {
        let what = "for requests of the original that this copy doesn't contain. This cost counts towards the spending threshold of both";
        say("Original", format!("{} {what}", exact(spent.in_original)));
    }
    if spent.open > 0 {
        let paid = if spent.owed > 0 {
            ". Their cost is known once a response has been received"
        } else {
            ""
        };
        say(
            "In progress",
            format!("{}{paid}", plural(spent.open as usize, "request")),
        );
    }
    say(
        "Unknown",
        if spent.unknown > 0 {
            format!(
                "{}. No cost was reported, so the actual total may be higher than the settled amount",
                plural(spent.unknown as usize, "request")
            )
        } else {
            "none".into()
        },
    );
    if spent.searches > 0 {
        say(
            "Searches",
            format!(
                "{}. The service doesn't report a cost. According to your settings, it is about {}, which is included only in the estimate",
                searches(spent.searches),
                money(spent.searched)
            ),
        );
    }
    // If all costs are settled, an estimate is not necessary.
    if spent.unknown + spent.searches > 0 {
        say("Estimate", match spent.estimate() {
            Some(e) => format!("~{}: the settled cost, plus the highest settled cost for each unknown one and the price of searches according to your settings. Skein compares this with the spending threshold. It is not an upper bound", money(e)),
            None => "not available, because there is no settled cost yet".into(),
        });
    }
    if spent.plan > 0 {
        say(
            "Subscription",
            format!(
                "{}, not metered. The subscription usage is unknown",
                plural(spent.plan as usize, "request")
            ),
        );
    }
    let (mut theirs, sent) = (Spend::default(), model.subagents(&agent.who));
    for subagent in &sent {
        theirs.add(&subagent.spend);
    }
    if !sent.is_empty() {
        say(
            "Subagents",
            format!("{} of this. /subagents shows each one", cost(&theirs)),
        );
    }
    let some = |c: crate::model::Count| match (c.reported, c.missing) {
        (0, 1..) => "an unknown number".to_string(),
        (_, 0) => count(c.sum),
        _ => format!("at least {}", count(c.sum)),
    };
    say(
        "Text",
        format!("{} tokens in · {} out", some(spent.tin), some(spent.tout)),
    );
    if spent.cached.reported > 0 {
        let whole = spent.tin.missing + spent.cached.missing == 0 && spent.tin.sum > 0;
        let part = if whole {
            format!(", {}% of the input", spent.cached.sum * 100 / spent.tin.sum)
        } else {
            String::new()
        };
        let written = if spent.written.reported > 0 {
            format!(" · {} written", some(spent.written))
        } else {
            String::new()
        };
        let rest = spent
            .tin
            .sum
            .checked_sub(spent.cached.sum + spent.written.sum)
            .filter(|_| whole && spent.written.missing == 0);
        let rest = rest.map_or(String::new(), |n| format!(" · {} neither", count(n)));
        say(
            "Cache",
            format!(
                "{} tokens read{part}{written}{rest}, as counted by the provider",
                some(spent.cached)
            ),
        );
    }
    if let Some((c, limit)) = agent.context {
        // The counted and the estimated part are listed separately.
        say(
            "Context",
            c.words(limit).trim_start_matches("context ").into(),
        );
    }
    if let Some(all) = commands(model, agent) {
        say("Commands", all);
    }
    say("Energy", "not measured".into());
    page
}

/// The resource usage of all commands of a thread and its subagents. Rejected commands are not
/// included.
pub(crate) fn commands(model: &Model, agent: &Agent) -> Option<String> {
    let (mut n, mut unknown, mut cpu, mut peak) = (0, 0, 0, None);
    for (_, e) in model
        .subagents(&agent.who)
        .into_iter()
        .chain([agent])
        .flat_map(|a| &a.entries)
    {
        let Entry::Tool {
            verb,
            end: Some((_, how)),
            ms,
            used,
            ..
        } = e
        else {
            continue;
        };
        if verb != "ran" || used.is_none() && *ms == 0 && *how != How::Unknown {
            continue;
        }
        n += 1;
        match used {
            Some(u) => (cpu, peak) = (cpu + u.cpu, peak.max(u.peak)),
            None => unknown += 1,
        }
    }
    let time = match (n - unknown, unknown) {
        (0, 0) => return None,
        (0, _) => "CPU time unknown".to_string(),
        (_, 0) => format!("{} CPU time", dur(cpu)),
        _ => format!("at least {} CPU time, unknown for {unknown}", dur(cpu)),
    };
    let peak = peak.map_or(String::new(), |b| {
        format!(" · peak memory of one process {}", bytes(b))
    });
    Some(format!("{n} · {time}{peak}"))
}

/// The rows of one local stdio MCP server in the server list.
fn mcp_server_list_rows(server: &McpServerView, width: usize) -> Vec<Row> {
    let room = width.saturating_sub(2).max(8);
    let status = if server.approved {
        (S::Good, "approved")
    } else {
        (S::Need, "unapproved")
    };
    let head = vec![
        p(S::Bold, one_line(&server.name)),
        p(S::Plain, "  "),
        p(status.0, status.1),
        p(S::Dim, format!("  {}", plural(server.tools.len(), "tool"))),
    ];
    let mut out = Vec::new();
    for row in wrap_row(&head, room) {
        out.push([vec![p(S::Plain, "  ")], row].concat());
    }
    let roles = if server.attached_roles.is_empty() {
        "not attached".to_string()
    } else {
        let names = server
            .attached_roles
            .iter()
            .map(|role| one_line(role))
            .collect::<Vec<_>>()
            .join(", ");
        format!("roles: {names}")
    };
    for row in wrap_row(&vec![p(S::Dim, roles)], room) {
        out.push([vec![p(S::Plain, "  ")], row].concat());
    }
    out
}

/// The full details and discovered tools of one local stdio MCP server.
fn mcp_detail_rows(server: &McpServerView, width: usize) -> Vec<Row> {
    let room = width.saturating_sub(2).max(8);
    let mut out = Vec::new();
    let mut say = |row: Row| {
        for wrapped in wrap_row(&row, room) {
            out.push([vec![p(S::Plain, "  ")], wrapped].concat());
        }
    };
    let status = if server.approved {
        (S::Good, "approved")
    } else {
        (S::Need, "unapproved")
    };
    say(vec![
        p(S::Bold, one_line(&server.name)),
        p(S::Plain, "  "),
        p(status.0, status.1),
    ]);
    say(vec![
        p(S::Bold, "command: "),
        p(S::Plain, one_line(&server.command)),
    ]);
    let args = if server.args.is_empty() {
        "(none)".to_string()
    } else {
        server
            .args
            .iter()
            .map(|arg| one_line(arg))
            .collect::<Vec<_>>()
            .join(" ")
    };
    say(vec![p(S::Bold, "args: "), p(S::Plain, args)]);
    let env_allow = if server.env_allow.is_empty() {
        "(none)".to_string()
    } else {
        server
            .env_allow
            .iter()
            .map(|name| one_line(name))
            .collect::<Vec<_>>()
            .join(", ")
    };
    say(vec![p(S::Bold, "env_allow: "), p(S::Plain, env_allow)]);
    say(vec![
        p(S::Bold, "timeout: "),
        p(S::Plain, format!("{} s", server.timeout_seconds)),
    ]);
    say(vec![
        p(S::Bold, "max_output: "),
        p(S::Plain, format!("{} bytes", server.max_output_bytes)),
    ]);
    let about = server
        .about
        .as_deref()
        .map(one_line)
        .filter(|text| !text.is_empty())
        .unwrap_or_else(|| "(none)".into());
    say(vec![p(S::Bold, "about: "), p(S::Plain, about)]);
    let roles = if server.attached_roles.is_empty() {
        "(none)".to_string()
    } else {
        server
            .attached_roles
            .iter()
            .map(|role| one_line(role))
            .collect::<Vec<_>>()
            .join(", ")
    };
    say(vec![p(S::Bold, "attached roles: "), p(S::Plain, roles)]);
    if server.tools.is_empty() {
        say(vec![p(
            S::Dim,
            "tools: none discovered yet · approve and press d",
        )]);
    } else {
        say(vec![
            p(S::Bold, "tools: "),
            p(S::Plain, plural(server.tools.len(), "tool")),
        ]);
        for tool in &server.tools {
            let mut row = vec![p(S::Plain, "• "), p(S::Bold, one_line(&tool.name))];
            let description = one_line(&tool.description);
            if !description.is_empty() {
                row.push(p(S::Plain, " — "));
                row.push(p(S::Dim, description));
            }
            say(row);
        }
    }
    say(vec![p(
        S::Dim,
        "a approve · d discover · r revoke · e attach in /role",
    )]);
    out
}

/// The interactive page of local stdio MCP servers, their approval state, roles and
/// discovered tools.
pub fn mcp_page(data: &McpPage, selected: Option<&Target>, width: usize) -> Page {
    let mut page = Page::new();
    let count = plural(data.servers.len(), "server");
    let head = vec![
        p(S::Bold, "MCP servers"),
        p(
            S::Dim,
            format!(" · {count} · local stdio only · zero-network Seatbelt sandbox"),
        ),
    ];
    put(&mut page, wrap_row(&head, width.max(4)));
    if !data.ignored_project_configs.is_empty() {
        gap(&mut page);
        let list = data
            .ignored_project_configs
            .iter()
            .map(|name| one_line(name))
            .collect::<Vec<_>>()
            .join(", ");
        let text = format!("! Project MCP configs are ignored and never auto-run: {list}");
        put(&mut page, wrap_row(&vec![p(S::Need, text)], width.max(4)));
    }
    if data.servers.is_empty() {
        gap(&mut page);
        let missing = "No local stdio MCP servers configured.";
        put(&mut page, wrap_row(&vec![p(S::Dim, missing)], width.max(4)));
        let instructions = "Add one in the shell: skein mcp add NAME COMMAND [ARG...]";
        put(
            &mut page,
            wrap_row(&vec![p(S::Dim, instructions)], width.max(4)),
        );
        gap(&mut page);
        let note = "Local stdio only: servers run inside the zero-network Seatbelt sandbox with no Skein credentials.";
        put(&mut page, wrap_row(&vec![p(S::Dim, note)], width.max(4)));
        return page;
    }
    let selected_name = match selected {
        Some(Target::McpServer(name)) => Some(name.as_str()),
        _ => None,
    };
    let chosen = selected_name
        .and_then(|name| data.servers.iter().find(|server| server.name == name))
        .or_else(|| data.servers.first());
    gap(&mut page);
    if width >= ROLE_COLUMNS {
        let at = width / 2 + 1;
        let left_width = width / 2 - 2;
        let right_width = width.saturating_sub(at + 2).max(16);
        let mut left = Page::new();
        for (index, server) in data.servers.iter().enumerate() {
            if index > 0 {
                left.push(Line::default());
            }
            let rows = mcp_server_list_rows(server, left_width);
            link(&mut left, rows, Target::McpServer(server.name.clone()));
        }
        let right = match chosen {
            Some(server) => mcp_detail_rows(server, right_width),
            None => Vec::new(),
        };
        let right_from = page.len();
        let count = left.len().max(right.len());
        page.resize(right_from + count, Line::default());
        let mut right_rows = right.into_iter();
        for (index, line) in page.iter_mut().skip(right_from).enumerate() {
            if let Some(left_line) = left.get(index) {
                *line = left_line.clone();
            }
            line.row = crate::text::fit(&line.row, at.saturating_sub(2));
            let space = at.saturating_sub(1).saturating_sub(row_width(&line.row));
            line.row.push(p(S::Plain, " ".repeat(space)));
            line.row.push(p(S::Dim, " │ "));
            line.row.extend(right_rows.next().unwrap_or_default());
        }
    } else {
        for (index, server) in data.servers.iter().enumerate() {
            if index > 0 {
                gap(&mut page);
            }
            let rows = mcp_server_list_rows(server, width);
            link(&mut page, rows, Target::McpServer(server.name.clone()));
        }
        if let Some(server) = chosen {
            gap(&mut page);
            put(&mut page, mcp_detail_rows(server, width));
        }
    }
    page
}

/// Render a plain-text status or tool-inspection page (`/mcp`, `/tools`) cleanly wrapped
/// to `width`.
pub fn info_page(title: &str, body: &str, width: usize) -> Page {
    let mut page = Page::new();
    put(&mut page, vec![vec![p(S::Bold, clean(title))]]);
    gap(&mut page);
    for line in body.lines() {
        let cleaned = clean(line);
        if cleaned.trim().is_empty() {
            gap(&mut page);
        } else {
            put(
                &mut page,
                wrap_row(&vec![p(S::Plain, cleaned)], width.saturating_sub(2).max(8)),
            );
        }
    }
    page
}

/// Screen rows next to others, starting at column `at`.
pub fn columns(left: Vec<Row>, right: Vec<Row>, at: usize) -> Vec<Row> {
    let count = left.len().max(right.len());
    let (mut left_rows, mut right_rows) = (left.into_iter(), right.into_iter());
    let mut combined = Vec::with_capacity(count);
    for _ in 0..count {
        let mut row = left_rows.next().unwrap_or_default();
        if let Some(more) = right_rows.next().filter(|r| !r.is_empty()) {
            row.push(p(S::Plain, " ".repeat(at.saturating_sub(row_width(&row)))));
            row.extend(more);
        }
        combined.push(row);
    }
    combined
}
