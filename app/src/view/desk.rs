//! Thread list (desk), start page, subagent overview, and global jump/search views.

use super::*;

/// The number of rows at the top of the list that are always visible.
pub fn pinned(model: &Model, width: usize, height: usize) -> usize {
    list_summary(model, height)
        .iter()
        .map(|r| wrap_row(r, width).len())
        .sum::<usize>()
        + 1
}

/// The first rows of a text. An ellipsis in the last row indicates that there is more.
pub(crate) fn at_most(style: S, text: &str, width: usize, most: usize) -> Vec<Row> {
    if most < 2 {
        return vec![vec![p(style, cut(text, width))]];
    }
    let mut rows = wrap_row(&vec![p(style, text)], width.saturating_sub(2));
    if rows.len() > most {
        rows.truncate(most);
        rows[most - 1].push(p(style, " …"));
    }
    rows
}

/// The last answer, or other more relevant information. If there are several rows, an answer keeps
/// its formatting.
pub(crate) fn last_answer_rows(
    model: &Model,
    agent: &Agent,
    width: usize,
    most: usize,
) -> Vec<Row> {
    let (s, g) = summary(model, agent);
    let answer = agent
        .last_prose()
        .filter(|t| most > 1 && s == S::Dim && !agent.busy() && first_words(t) == g);
    let Some(text) = answer else {
        return at_most(if s == S::Need { S::Plain } else { s }, &g, width, most);
    };
    let mut rows = prose(text, S::Dim, 0, width.saturating_sub(2));
    rows.retain(|r| row_width(r) > 0);
    if rows.len() > most {
        rows.truncate(most);
        rows[most - 1].push(p(S::Dim, " …"));
    }
    rows
}

/// A row of the list in a wide window: name, text and details.
pub(crate) fn wide_row(
    who: [Row; 2],
    words: Vec<Row>,
    facts: Vec<Row>,
    at: usize,
    width: usize,
) -> Vec<Row> {
    let mut who = who.into_iter();
    let (mut words, mut facts) = (
        words.into_iter(),
        facts.into_iter().filter(|f| row_width(f) > 0),
    );
    let mut out = Vec::new();
    loop {
        let (left, mid, right) = (who.next(), words.next(), facts.next());
        if left.is_none() && mid.is_none() && right.is_none() {
            return out;
        }
        let mut row =
            left.map_or_else(Row::new, |who| crate::text::fit(&who, at.saturating_sub(2)));
        if let Some(mid) = mid {
            let space = at.saturating_sub(row_width(&row)).max(2);
            row.push(p(S::Plain, " ".repeat(space)));
            row.extend(mid);
        }
        out.extend(spread(row, right.unwrap_or_default(), width));
    }
}

pub(crate) const DETAILS_WIDTH: usize = 30;

/// A thread with all available information. `most`: the maximum number of rows for the last answer.
pub(crate) fn card(
    model: &Model,
    agent: &Agent,
    name_w: usize,
    width: usize,
    most: usize,
) -> Vec<Row> {
    let subagents = model.subagents(&agent.who);
    let asks = model.asks_of(&agent.who).len();
    let (needs, news) = (asks > 0, agent.is_new() && asks == 0);
    let mut state = vec![match needs {
        true if agent.ask.is_none() => p(
            S::Need,
            format!(
                "{asks} subagent{} you",
                if asks == 1 { " needs" } else { "s need" }
            ),
        ),
        true => p(S::Need, "needs you"),
        false => p(state_style(&agent.state), agent.state.word()),
    }];
    if news {
        state.push(p(S::YarnBold(agent.color), " · new"));
    }
    let failed = subagents
        .iter()
        .filter(|x| x.state == State::Failed)
        .count();
    let sent = match (
        subagents.len(),
        failed,
        subagents.iter().filter(|x| x.busy()).count(),
    ) {
        (0, ..) => String::new(),
        (n, 0, 0) => plural(n, "subagent"),
        (n, 0, busy) => format!("{busy} of {} working", plural(n, "subagent")),
        (n, failed, 0) => format!("{}, {failed} failed", plural(n, "subagent")),
        (n, failed, busy) => format!("{}, {failed} failed, {busy} working", plural(n, "subagent")),
    };
    let name_s = if agent.is_new() || needs {
        S::YarnBold(agent.color)
    } else {
        S::Yarn(agent.color)
    };
    let mark = [
        p(S::Plain, "  "),
        if needs { p(S::Need, "?") } else { mark(agent) },
        p(S::Plain, " "),
    ];
    let when = clock(agent.last, model.now);
    let summary_text = summary(model, agent).1;
    // Until the thread has been renamed, the first message is more informative than its name.
    let title = one_line(&agent.title);
    let said = |w: usize| {
        let mut rows = Vec::new();
        if model.looked.is_some() && !title.is_empty() {
            rows.extend(at_most(S::Plain, &title, w, most.div_ceil(2)));
        }
        if model.looked.is_none() || !(summary_text.is_empty() || summary_text == title) {
            rows.extend(last_answer_rows(model, agent, w, most));
        }
        rows
    };
    if width >= WIDE {
        let at = name_w.max(22) + 6;
        let who = [
            [&mark[..], &[p(name_s, agent.name.clone())]].concat(),
            [vec![p(S::Plain, "    ")], state].concat(),
        ];
        let spent = model.total(&agent.who);
        let spent =
            if spent.settled + spent.settled_n + spent.unknown + spent.plan + spent.searches == 0 {
                String::new()
            } else {
                cost(&spent)
            };
        let mut right_facts = vec![vec![p(S::Dim, when)]];
        if !sent.is_empty() {
            right_facts.push(vec![p(S::Dim, sent)]);
        } else if agent.busy() && !model_name(&agent.route).is_empty() {
            let route_label = model_name(&agent.route);
            right_facts.push(vec![p(model_style(route_label, S::Dim), route_label)]);
        }
        if !spent.is_empty() {
            right_facts.push(vec![p(S::Dim, spent)]);
        }
        return wide_row(
            who,
            said(width - at - DETAILS_WIDTH),
            right_facts,
            at,
            width,
        );
    }
    let mut rows = if width < 60 {
        if model.failed_subagents(agent) > 0 {
            state.push(p(
                S::Plain,
                format!(" · {}", subagents_failed(model.failed_subagents(agent))),
            ));
        }
        spread(
            [&mark[..], &[p(name_s, agent.name.clone())]].concat(),
            state,
            width,
        )
    } else {
        if !sent.is_empty() {
            state.push(p(S::Dim, format!(" · {sent}")));
        }
        let left = [
            &mark[..],
            &[p(name_s, pad(&agent.name, name_w)), p(S::Plain, "  ")],
            &state,
        ]
        .concat();
        spread(left, vec![p(S::Dim, when)], width)
    };
    rows.extend(
        said(width.saturating_sub(4))
            .into_iter()
            .map(|r| [vec![p(S::Plain, "    ")], r].concat()),
    );
    rows
}

/// A thread in a single row, with the user's message because it is more informative than the name.
/// If selected, the answer is included.
pub(crate) fn compact_row(
    model: &Model,
    agent: &Agent,
    name_w: usize,
    width: usize,
    at: bool,
) -> Vec<Row> {
    let (asks, failed) = (
        !model.asks_of(&agent.who).is_empty(),
        model.failed_subagents(agent),
    );
    // In a narrow window, shorten the name rather than the report of a failure.
    let name_w = match failed {
        0 => name_w,
        n => name_w.min(width.saturating_sub(display_width(&subagents_failed(n)) + 6)),
    };
    let left = [
        p(S::Plain, "  "),
        if asks { p(S::Need, "?") } else { mark(agent) },
        p(S::Plain, " "),
        // Many names in different colors would be distracting.
        p(S::Dim, pad(&cut(&agent.name, name_w), name_w)),
        p(S::Plain, "  "),
    ];
    let (mut row, mut title) = (left.to_vec(), one_line(&agent.title));
    if asks {
        row.push(p(S::Need, "needs you · "));
    } else if agent.state != State::Finished && (width >= 72 || failed == 0) {
        row.push(p(
            state_style(&agent.state),
            format!("{} · ", agent.state.word()),
        ));
    }
    // In a narrow window, failures take precedence. The symbol already shows that the thread
    // is working.
    if failed > 0 {
        row.push(p(S::Plain, subagents_failed(failed)));
        // Add the message only if a meaningful part of it fits.
        if row_width(&row) + 20 < width {
            row.push(p(S::Plain, " · "));
        } else {
            title.clear();
        }
    }
    let time = if width < 60 {
        String::new()
    } else {
        clock(agent.last, model.now)
    };
    let room = width.saturating_sub(row_width(&row) + display_width(&time) + 2);
    let (s, words) = summary(model, agent);
    let answered = !words.is_empty() && words != one_line(&agent.title);
    if width >= WIDE && answered {
        // The message and the answer are displayed side by side, aligned across all rows.
        let to = name_w + 6 + (width / 3).max(60);
        row.push(p(
            S::Plain,
            cut(&title, to.saturating_sub(row_width(&row) + 2)),
        ));
        row.push(p(S::Plain, " ".repeat(to.saturating_sub(row_width(&row)))));
        let room = width.saturating_sub(to + display_width(&time) + 2);
        row.push(p(
            if s == S::Need { S::Plain } else { s },
            cut(&words, room),
        ));
        return spread(row, vec![p(S::Dim, time)], width);
    }
    row.push(p(S::Plain, cut(&title, room)));
    let mut rows = spread(row, vec![p(S::Dim, time)], width);
    if at && answered {
        rows.push(vec![
            p(S::Plain, "    "),
            p(
                if s == S::Need { S::Plain } else { s },
                cut(&words, width.saturating_sub(4)),
            ),
        ]);
    }
    rows
}

/// The threads of a directory, oldest first.
pub(crate) struct FolderGroup<'a> {
    folder: Option<&'a str>,
    here: bool,
    shown: Vec<&'a Agent>,
    older: usize,
}

/// Display options for the thread list (`desk`).
#[derive(Clone, Copy, Debug, Default)]
pub struct DeskOptions {
    pub show_archived: bool,
    pub here_only: bool,
}

/// This groups threads by directory. The current directory is last, closest to the input line. For
/// each other directory, only the most recent threads and those that are working or need attention
/// are listed, until the user expands them.
pub(crate) fn folder_groups<'a>(
    model: &'a Model,
    unfolded: &[String],
    here_only: bool,
) -> Vec<FolderGroup<'a>> {
    const MAX_COLLAPSED: usize = 3;
    let mut out: Vec<FolderGroup> = Vec::new();
    for assignment in model
        .assignments()
        .filter(|assignment| !model.is_earlier(assignment))
    {
        let folder = assignment.folder.as_deref();
        let here = folder.is_some_and(crate::code::starts_in);
        if here_only && !here {
            continue;
        }
        match out.iter_mut().find(|x| x.folder == folder) {
            Some(x) => x.shown.push(assignment),
            None => {
                out.push(FolderGroup {
                    folder,
                    here,
                    shown: vec![assignment],
                    older: 0,
                });
            }
        }
    }
    // Without automatic updates, the order remains stable.
    if model.looked.is_some() {
        for group in &mut out {
            group.shown.sort_by_key(|a| a.last);
        }
    }
    out.sort_by_key(|x| (x.here, x.shown.last().map(|a| a.last)));
    if out.len() > 1 {
        for group in out
            .iter_mut()
            .filter(|x| !x.here && !unfolded.iter().any(|f| f == x.folder.unwrap_or("")))
        {
            let total = group.shown.len();
            // If collapsing would hide only one thread, keep all of them instead of printing a
            // count.
            if total == MAX_COLLAPSED + 1 {
                continue;
            }
            let mut kept = Vec::with_capacity(total);
            for (index, agent) in std::mem::take(&mut group.shown).into_iter().enumerate() {
                let is_recent = index + 1 + MAX_COLLAPSED > total;
                if is_recent || model.is_busy(&agent.who) || !model.asks_of(&agent.who).is_empty() {
                    kept.push(agent);
                }
            }
            group.older = total - kept.len();
            group.shown = kept;
        }
    }
    out
}

/// `unfolded`: the directories whose threads are all listed. `sel`: the selected entry. A taller
/// window shows more of each answer.
pub fn desk(
    model: &Model,
    width: usize,
    height: usize,
    goose: bool,
    unfolded: &[String],
    sel: Option<&Target>,
    opts: DeskOptions,
) -> Page {
    let of = |most| desk_with(model, width, height, goose, unfolded, sel, opts, most);
    [6, 4, 2]
        .into_iter()
        .map(of)
        .find(|page| page.len() + 6 <= height)
        .unwrap_or_else(|| of(1))
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn desk_with(
    model: &Model,
    width: usize,
    height: usize,
    goose: bool,
    unfolded: &[String],
    sel: Option<&Target>,
    opts: DeskOptions,
    most: usize,
) -> Page {
    let mut page = Page::new();
    let narrow = width < 60;
    for row in list_summary(model, height) {
        put(&mut page, wrap_row(&row, width));
    }
    if opts.here_only {
        put(
            &mut page,
            vec![vec![p(
                S::Dim,
                "  This directory only · press w to show all directories",
            )]],
        );
    }
    gap(&mut page);
    let piles = folder_groups(model, unfolded, opts.here_only);
    let headed = piles.len() > 1 || piles.iter().any(|x| !x.here && x.folder.is_some());
    let archived_threads: Vec<&Agent> = model
        .assignments()
        .filter(|a| {
            model.is_earlier(a)
                && (!opts.here_only || a.folder.as_deref().is_some_and(crate::code::starts_in))
        })
        .collect();
    let count: usize = piles.iter().map(|x| x.shown.len()).sum::<usize>()
        + if opts.show_archived {
            archived_threads.len()
        } else {
            0
        };
    let widest = piles
        .iter()
        .flat_map(|x| &x.shown)
        .chain(if opts.show_archived {
            archived_threads.as_slice()
        } else {
            &[]
        })
        .map(|a| display_width(&a.name))
        .max()
        .unwrap_or(0);
    // Display threads with all information and spacing if they all fit on the screen. Otherwise,
    // use one row per thread, with details for the selected one.
    let tall = if model.looked.is_some() { 4 } else { 3 };
    let has_spacing =
        page.len() + count * tall + if headed { piles.len() * 3 } else { 0 } + 5 <= height;
    let brief = !has_spacing && model.looked.is_some();
    let name_w = widest.clamp(8, if brief && narrow { 14 } else { 24 });
    for (n, x) in piles.iter().enumerate() {
        if headed {
            if n > 0 {
                gap(&mut page);
            }
            let folder = x
                .folder
                .map_or("directory not recorded".into(), crate::real::short);
            let total = plural(x.shown.len() + x.older, "thread");
            let right = vec![p(S::Dim, if narrow { String::new() } else { total })];
            let style = if x.here { S::Bold } else { S::Plain };
            let left = vec![
                p(S::Plain, "  "),
                p(
                    style,
                    crate::text::cut_front(&folder, width.saturating_sub(16)),
                ),
            ];
            put(&mut page, spread(left, right, width));
            let key = x.folder.unwrap_or("");
            let open = unfolded.iter().any(|f| f == key);
            if x.older > 0 || open && !x.here {
                let words = if open {
                    "    most recent only".into()
                } else {
                    format!("    {} older", x.older)
                };
                link(
                    &mut page,
                    vec![vec![p(S::Dim, words)]],
                    Target::Folder(key.to_string()),
                );
            }
        }
        for (i, a) in x.shown.iter().enumerate() {
            if has_spacing && (i > 0 || headed) {
                gap(&mut page);
            }
            let to = Target::Talk(a.who.clone());
            let rows = if brief {
                compact_row(model, a, name_w, width, sel == Some(&to))
            } else {
                card(model, a, name_w, width, most)
            };
            link(&mut page, rows, to);
        }
    }
    let earlier = archived_threads.len();
    if earlier > 0 {
        gap(&mut page);
        let label = if opts.show_archived {
            format!(
                "  ▾ {} archived · Enter or A hides · a restores",
                plural(earlier, "thread")
            )
        } else {
            format!(
                "    {} archived · Enter or A shows · /search finds them",
                plural(earlier, "thread")
            )
        };
        link(&mut page, vec![vec![p(S::Dim, label)]], Target::Archived);
        if opts.show_archived {
            for a in &archived_threads {
                let to = Target::Talk(a.who.clone());
                let rows = compact_row(model, a, name_w, width, sel == Some(&to));
                link(&mut page, rows, to);
            }
        }
    }
    if piles.is_empty() && (!opts.show_archived || earlier == 0) {
        let empty_msg = if opts.here_only {
            "    No active threads in this directory. Press w to show all."
        } else {
            "    A clear desk."
        };
        put(&mut page, vec![vec![p(S::Plain, empty_msg)]]);
        if !opts.here_only && model.looked.is_some() {
            put(
                &mut page,
                prose(
                    "Threads started with `skein ask` in the shell also appear here.",
                    S::Dim,
                    4,
                    width,
                ),
            );
        }
    }
    if goose
        && height >= page.len() + 10
        && model.asks().is_empty()
        && !model.assignments().any(|a| model.is_busy(&a.who))
    {
        gap(&mut page);
        put(
            &mut page,
            crate::goose::asleep(last_conversation(model).map_or(0, |a| a.color))
                .into_iter()
                .map(|r| [vec![p(S::Plain, "    ")], r].concat())
                .collect(),
        );
    }
    page
}

// ---- subagents ----

/// The subagents of a thread, with their tasks, activity, answers and cost. Each can be opened as a
/// conversation.
pub fn subagents(model: &Model, agent: &Agent, width: usize, height: usize, goose: bool) -> Page {
    let mut all = model.subagents(&agent.who);
    // In the order in which they were started, so that the list is stable.
    let order: Vec<&str> = steps_of(agent).map(|s| s.name.as_str()).collect();
    all.sort_by_key(|x| order.iter().position(|name| *name == x.short()));
    let mut page = Page::new();
    let title = vec![
        p(S::Bold, "The subagents of "),
        p(S::YarnBold(agent.color), agent.name.clone()),
    ];
    let mut sum = Spend::default();
    for subagent in &all {
        sum.add(&subagent.spend);
    }
    put(&mut page, spread(title, vec![p(S::Dim, cost(&sum))], width));
    let mut row = vec![p(S::Plain, "  ")];
    row.extend(state_counts(&all));
    put(&mut page, vec![row]);
    let working = all.iter().filter(|x| x.busy()).count();
    if goose && height >= 20 + 3 * all.len() && working > 1 {
        gap(&mut page);
        let birds = crate::goose::flock(working, agent.pulse, agent.color, width - 4);
        put(
            &mut page,
            birds
                .into_iter()
                .map(|r| [vec![p(S::Plain, "  ")], r].concat())
                .collect(),
        );
    }
    // A taller window shows more rows for each subagent.
    let of = |x: &Agent, most: usize| {
        let words = match x.ask {
            Some(_) => p(S::Need, "needs you"),
            None => p(state_style(&x.state), x.state.word()),
        };
        let mark = [p(S::Plain, "  "), mark(x), p(S::Plain, " ")];
        let name = p(S::YarnBold(agent.color), x.short());
        let (route_name, spent, when) = (
            model_name(&x.route),
            cost(&x.spend),
            clock(x.last, model.now),
        );
        let reason = summary(model, x).1;
        let failure_reason = !x.busy()
            && matches!(
                x.state,
                State::Failed | State::Damaged | State::Unsupported | State::Stopped
            )
            && !reason.is_empty();
        let activity_text = if x.busy() {
            one_line(&x.current_activity())
        } else {
            reason.clone()
        };
        let said = |w: usize| {
            let mut rows = at_most(S::Plain, &one_line(&x.title), w, most);
            if failure_reason {
                // Reserve at least one line for the failure reason, even under height pressure.
                if reason != one_line(&x.title) {
                    rows.extend(at_most(S::Plain, &reason, w, most.max(1)));
                }
            } else if !activity_text.is_empty() && activity_text != one_line(&x.title) {
                rows.extend(match x.busy() {
                    true => at_most(S::Dim, &activity_text, w, most),
                    false => last_answer_rows(model, x, w, most),
                });
            }
            // The file names used in its answer apply only to this subagent.
            let last = steps_of(agent)
                .filter(|s| s.name == x.short() && !x.busy())
                .last();
            if let Some(last_step) = last {
                if most > 1 {
                    for (file, url) in &last_step.sources {
                        let what = if url.is_empty() {
                            "search result"
                        } else {
                            url.trim_start_matches("https://")
                        };
                        rows.push(vec![p(S::Dim, cut(&format!("{file}  {what}"), w))]);
                    }
                }
                for warning in &last_step.wrong {
                    rows.push(vec![p(S::Bad, cut(warning, w))]);
                }
            }
            rows
        };
        if width >= WIDE {
            let who = [
                [&mark[..], &[name]].concat(),
                vec![p(S::Plain, "    "), words],
            ];
            let mut route_when = Vec::new();
            if !route_name.is_empty() {
                route_when.push(p(model_style(route_name, S::Dim), route_name));
                route_when.push(p(S::Dim, format!(" · {when}")));
            } else {
                route_when.push(p(S::Dim, when));
            }
            return wide_row(
                who,
                said(width - 28 - DETAILS_WIDTH),
                vec![route_when, vec![p(S::Dim, spent)]],
                28,
                width,
            );
        }
        let head = [&mark[..], &[name, p(S::Plain, "  "), words]].concat();
        // If the details do not fit in one row, omit the model, which is displayed on the
        // subagent's own page.
        let facts_text = format!("{route_name} · {spent} · {when}");
        let fits = row_width(&head) + display_width(&facts_text) + 2 <= width;
        let facts = if fits && !route_name.is_empty() {
            vec![
                p(model_style(route_name, S::Dim), route_name),
                p(S::Dim, format!(" · {spent} · {when}")),
            ]
        } else {
            vec![p(S::Dim, format!("{spent} · {when}"))]
        };
        let mut rows = spread(head, facts, width);
        rows.extend(
            said(width.saturating_sub(4))
                .into_iter()
                .map(|r| [vec![p(S::Plain, "    ")], r].concat()),
        );
        rows
    };
    let room = height.saturating_sub(page.len() + 6);
    let mut each: Vec<Vec<Row>> = all.iter().map(|x| of(x, 1)).collect();
    // Use the remaining space to show more of all answers, distributed evenly.
    let mut used: usize = each.iter().map(|r| r.len() + 1).sum();
    for most in [2, 3, 4, 6] {
        for (x, rows) in all.iter().zip(&mut each) {
            let more = of(x, most);
            if used + more.len() <= room + rows.len() {
                used = used + more.len() - rows.len();
                *rows = more;
            }
        }
    }
    for (x, rows) in all.iter().zip(each) {
        gap(&mut page);
        link(&mut page, rows, Target::Talk(x.who.clone()));
    }
    page
}

/// All subagents that this thread has started.
pub(crate) fn steps_of(agent: &Agent) -> impl Iterator<Item = &Sent> {
    agent
        .entries
        .iter()
        .filter_map(|(_, e)| {
            if let Entry::Tool { sent, .. } = e {
                Some(sent)
            } else {
                None
            }
        })
        .flatten()
}

/// The model name without provider, billing and effort.
pub(crate) fn model_name(route: &str) -> &str {
    route.split([',', '·']).next().unwrap_or("").trim()
}

/// The results of the subagents started by a step, one per row.
pub(crate) fn sent_rows(sent: &[Sent], yarn: u8, width: usize) -> Vec<Row> {
    let max_name = sent
        .iter()
        .map(|s| display_width(&s.name))
        .max()
        .unwrap_or(0);
    let cap = (width / 3).clamp(20, 44);
    let name_w = max_name.min(cap).min(width.saturating_sub(24).max(12));
    let mut out = Vec::new();
    for subagent in sent.iter().filter(|candidate| !candidate.state.is_empty()) {
        let state = State::of(&subagent.state);
        let good = state == State::Finished;
        let style = if good {
            S::Yarn(yarn)
        } else {
            state_style(&state)
        };
        let name = [
            p(style, format!("{} ", state.mark())),
            p(S::Plain, pad(&subagent.name, name_w)),
            p(S::Plain, "  "),
        ];
        let mut spans: Vec<(S, String)> = Vec::new();
        if !good {
            spans.push(p(
                S::Dim,
                subagent.why.as_ref().map_or(subagent.state.clone(), |why| {
                    format!("{}: {}", subagent.state, one_line(why))
                }),
            ));
        }
        if subagent.requests > 0 {
            let model_text = one_line(&subagent.model);
            spans.push(p(model_style(&model_text, S::Dim), model_text));
            spans.push(p(S::Dim, plural(subagent.requests as usize, "request")));
            spans.push(p(S::Dim, subagent.cost.clone()));
        }
        if let Some(ms) = subagent.duration_ms {
            if ms > 0 {
                spans.push(p(S::Dim, dur(ms)));
            }
        }
        let col = name_w + 4;
        let plain_width: usize = spans
            .iter()
            .map(|(_, text)| display_width(text))
            .sum::<usize>()
            + spans.len().saturating_sub(1) * 3;
        if good && subagent.requests > 0 && plain_width > width.saturating_sub(col) {
            spans.remove(0);
        }
        let mut detail_row = Row::new();
        for (i, span) in spans.into_iter().enumerate() {
            if i > 0 {
                detail_row.push(p(S::Dim, " · "));
            }
            detail_row.push(span);
        }
        for (i, r) in wrap_row(&detail_row, width.saturating_sub(col))
            .into_iter()
            .enumerate()
        {
            let lead = if i == 0 {
                name.to_vec()
            } else {
                vec![p(S::Plain, " ".repeat(col))]
            };
            out.push([lead, r].concat());
        }
    }
    out
}

/// The subagents that are currently working, one per row, or their number if there is not enough
/// space.
pub(crate) fn at_work(model: &Model, agent: &Agent, width: usize, most: usize) -> Vec<Row> {
    let sent = agent.waits_for();
    let all = model.subagents(&agent.who);
    let mut rows: Vec<(&str, Option<&Agent>)> = sent
        .iter()
        .map(|s| {
            (
                s.name.as_str(),
                all.iter().find(|x| x.short() == s.name).copied(),
            )
        })
        .collect();
    let others = all
        .iter()
        .filter(|x| (x.busy() || x.ask.is_some()) && !sent.iter().any(|s| s.name == x.short()));
    rows.extend(others.map(|x| (x.short(), Some(*x))));
    if rows.is_empty() {
        return Vec::new();
    }
    if rows.len() > most {
        let known: Vec<&Agent> = rows.iter().filter_map(|r| r.1).collect();
        let row = [
            vec![p(
                S::Plain,
                format!("  {}  ", plural(rows.len(), "subagent")),
            )],
            state_counts(&known),
        ]
        .concat();
        return vec![row];
    }
    let max_name = rows.iter().map(|r| display_width(r.0)).max().unwrap_or(0);
    let cap = (width / 3).clamp(20, 44);
    let name_w = max_name.min(cap).min(width.saturating_sub(24).max(12));
    let mut out = Vec::new();
    for (name, x) in rows {
        let name = p(S::Plain, format!(" {}  ", pad(name, name_w)));
        let Some(x) = x else {
            out.push(vec![
                p(S::Plain, "  "),
                p(S::Dim, "·"),
                name,
                p(S::Dim, "beginning"),
            ]);
            continue;
        };
        let route_model = model_name(&x.route);
        let mut facts: Vec<Row> = Vec::new();
        if !route_model.is_empty() {
            facts.push(vec![p(model_style(route_model, S::Dim), route_model)]);
        }
        facts.push(vec![p(S::Dim, cost(&x.spend))]);
        let start = if x.began > 0 { x.began } else { x.turn };
        if start > 0 && model.now > start {
            facts.push(vec![p(S::Dim, dur(model.now - start))]);
        }
        let join = |facts: &[Row]| {
            let mut row = Row::new();
            for (i, fact) in facts.iter().enumerate() {
                if i > 0 {
                    row.push(p(S::Dim, " · "));
                }
                row.extend(fact.iter().cloned());
            }
            row
        };
        let (style, what) = match &x.ask {
            Some(q) => (S::Need, format!("needs you: {}", one_line(&q.title))),
            None if x.busy() => (S::Plain, one_line(&x.current_activity())),
            None => (state_style(&x.state), x.state.word().into()),
        };
        let left = vec![p(S::Plain, "  "), mark(x), name];
        let used = row_width(&left);
        let mut right = join(&facts);
        while !right.is_empty() && width < used + row_width(&right) + 26 {
            facts.remove(0);
            right = join(&facts);
        }
        let room = width.saturating_sub(used + row_width(&right) + 2);
        out.extend(spread(
            [left, vec![p(style, cut(&what, room))]].concat(),
            right,
            width,
        ));
    }
    out
}

/// A complete question, which has to be read before it can be answered.
pub fn question(agent: &Agent, width: usize) -> Page {
    let mut page = Page::new();
    put(
        &mut page,
        vec![vec![
            mark(agent),
            p(S::YarnBold(agent.color), format!(" {}", agent.name)),
            p(S::Need, "  needs you"),
        ]],
    );
    gap(&mut page);
    match &agent.ask {
        Some(q) => put(&mut page, ask_rows(q, width)),
        None => put(&mut page, vec![vec![p(S::Dim, "This question is closed.")]]),
    }
    page
}

// ---- complete conversations ----

pub fn all(model: &Model, agent: &Agent, width: usize) -> Page {
    let mut page = Page::new();
    // The header shows the initial model. Later changes are displayed where they occurred.
    put(&mut page, head(model, agent, &agent.first_route, width));
    put(
        &mut page,
        rows_between(agent, 0, agent.entries.len(), width),
    );
    page
}

/// The header of a conversation, with its name and permissions.
pub fn head(model: &Model, agent: &Agent, route: &str, width: usize) -> Vec<Row> {
    let began = clock(agent.began, model.now);
    let line =
        "─".repeat(width.saturating_sub(display_width(&agent.name) + display_width(&began) + 5));
    let mut out = vec![vec![
        p(S::Yarn(agent.color), "── "),
        p(S::YarnBold(agent.color), agent.name.clone()),
        p(S::Yarn(agent.color), format!(" {line} ")),
        p(S::Dim, began),
    ]];
    let mut subtitle = vec![p(S::Dim, format!("{} · ", one_line(&agent.reach)))];
    subtitle.extend(styled_route(route, S::Dim));
    for wrapped in wrap_row(&subtitle, width.saturating_sub(3).max(8)) {
        let mut row = vec![p(S::Plain, "   ")];
        row.extend(wrapped);
        out.push(row);
    }
    if let Some(notice) = &agent.view_notice {
        let notice = one_line(notice);
        if !notice.is_empty() {
            for wrapped in wrap_row(
                &vec![p(S::Need, format!("! {notice}"))],
                width.saturating_sub(3).max(8),
            ) {
                let mut row = vec![p(S::Plain, "   ")];
                row.extend(wrapped);
                out.push(row);
            }
        }
    }
    out
}

/// The header above a turn of a subagent.
pub fn subagent_head(model: &Model, agent: &Agent, width: usize) -> Page {
    let mut page = Page::new();
    put(&mut page, head(model, agent, &agent.route, width));
    gap(&mut page);
    page
}
