//! The layout of all pages and conversations. Pure functions that convert the model to rows, used by the
//! interface and by shell commands. The first column is reserved for Skein. All other text is indented.

use crate::cited::{follow, CitationStatus, Seen};
use crate::code::Ref;
use crate::event::{Ask, CostRow, Costs, Diff, How, Ms, RoleFile, Sent, Stats, Sum, Usage};
use crate::model::{Agent, Entry, Model, Spend, State};
use crate::text::{clean, cut, one_line, pad, prose, row_width, spread, width, wrap_row, Row, S};

// Text uses the full width of the window. The layout of a page can depend on the width.

/// From this width on, additional information is displayed: rows of a list show text in the middle and
/// details on the right, and source files show who referred to a line.
pub const WIDE: usize = 140;

/// What a row refers to.
#[derive(Clone, Debug, PartialEq)]
pub enum Target {
    Talk(String),
    /// The other threads of a directory.
    Folder(String),
    Detail(usize),
    /// A file, the relevant lines, and the entry that refers to them, if any.
    Code(String, usize, usize, Option<usize>),
    /// A web page as read by a subagent: subagent, file name and lines. 0 means that no line was specified.
    Page(String, String, usize, usize),
    /// A line of the displayed file.
    Line(usize),
    /// A turn of a conversation, identified by its first entry.
    Turn(usize),
    /// A turn of a specific conversation, and the search text that it contains.
    At(String, usize, String),
    /// The n-th reference on the page, so that two references to the same file remain distinct. In files and
    /// command output, n is the line that contains the reference.
    Link(usize, Box<Target>),
    /// For a role: one of its settings, and one of its files.
    Set(String),
    Edit(RoleFile),
    /// Undo the displayed change.
    Undo,
}

#[derive(Clone, Debug, Default)]
pub struct Line {
    pub row: Row,
    pub to: Option<Target>,
    /// Whether it belongs to the previous row, for selection.
    pub tail: bool,
    /// References within the row: the index of the piece and its target.
    pub links: Vec<(usize, Target)>,
}

pub type Page = Vec<Line>;

fn p(s: S, t: impl Into<String>) -> (S, String) {
    (s, t.into())
}

/// The symbol of a thread. While it is working or finished, it has the color of the thread.
fn mark(a: &Agent) -> (S, String) {
    let s = if matches!(a.state, State::Finished | State::Working) {
        S::Yarn(a.color)
    } else {
        state_style(&a.state)
    };
    p(s, a.state.mark())
}

/// Rows of a turn are displayed next to a vertical line in the color of the thread.
fn with_thread_bar(rows: Vec<Row>, a: &Agent) -> Vec<Row> {
    let bar = |r: Row| [vec![p(S::Yarn(a.color), "│ ")], r].concat();
    rows.into_iter().map(bar).collect()
}

fn put(page: &mut Page, rows: Vec<Row>) {
    page.extend(rows.into_iter().map(|row| Line {
        row,
        ..Line::default()
    }));
}

fn link(page: &mut Page, rows: Vec<Row>, to: Target) {
    for (i, row) in rows.into_iter().enumerate() {
        page.push(Line {
            row,
            to: Some(to.clone()),
            tail: i > 0,
            ..Line::default()
        });
    }
}

fn gap(page: &mut Page) {
    page.push(Line::default());
}

pub fn state_style(s: &State) -> S {
    match s {
        State::NeedsYou => S::Need,
        State::Failed | State::Damaged | State::Unknown => S::Bad,
        // A silent thread may still be working, so it isn't shown as an error.
        State::Silent | State::Finished => S::Plain,
        State::Stopped => S::Dim,
        State::Working => S::Plain,
    }
}

// ---- numbers ----

/// Format an amount in dollars with at least two significant digits. A nonzero amount is never displayed as
/// `$0.00`.
pub fn money(pico: u64) -> String {
    let d = pico as f64 / 1e12;
    if pico == 0 {
        return "$0".into();
    }
    let places = if d >= 0.095 {
        2
    } else {
        (1.0 - d.log10().floor()) as usize
    };
    format!("${d:.places$}")
}

pub fn count(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

pub fn plural(n: usize, one: &str) -> String {
    format!("{} {one}{}", count(n as u64), if n == 1 { "" } else { "s" })
}

fn searches(n: u64) -> String {
    format!(
        "{} {}",
        count(n),
        if n == 1 { "search" } else { "searches" }
    )
}

/// A short form for a single answer. `/cost` shows the details.
fn brief(s: &Spend) -> String {
    let mut parts = Vec::new();
    if s.settled_n > 0 || s.in_original > 0 {
        parts.push(money(s.settled));
    }
    if s.unknown > 0 {
        parts.push("unknown cost".into());
    }
    if s.plan > 0 {
        parts.push("subscription".into());
    }
    if s.searches > 0 {
        parts.push(searches(s.searches));
    }
    if parts.is_empty() {
        "no request".into()
    } else {
        parts.join(" + ")
    }
}

/// Metered, unknown and subscription costs are listed separately and never added together.
pub fn cost(s: &Spend) -> String {
    let mut parts = Vec::new();
    if s.settled_n > 0 || s.in_original > 0 {
        parts.push(money(s.settled));
    }
    if s.unknown > 0 {
        parts.push(format!(
            "{} at unknown cost",
            plural(s.unknown as usize, "request")
        ));
    }
    if s.plan > 0 {
        parts.push(format!(
            "{} on your subscription",
            plural(s.plan as usize, "request")
        ));
    }
    if s.searches > 0 {
        // The cost page explains that their price is unknown.
        parts.push(searches(s.searches));
    }
    if parts.is_empty() {
        parts.push("no cost yet".into());
    }
    parts.join(" + ")
}

/// An absolute time rather than an age, so that it remains correct without redrawing.
pub fn clock(at: Ms, now: Ms) -> String {
    let tm = |ms: Ms| unsafe {
        let t = (ms / 1000) as _;
        let mut out: libc::tm = std::mem::zeroed();
        libc::localtime_r(&t, &mut out);
        out
    };
    let (a, n) = (tm(at), tm(now));
    let time = format!("{:02}:{:02}", a.tm_hour, a.tm_min);
    if (a.tm_year, a.tm_yday) == (n.tm_year, n.tm_yday) {
        return time;
    }
    if now.saturating_sub(at) < 6 * 24 * 3600 * 1000 {
        return format!(
            "{} {time}",
            ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"][a.tm_wday as usize % 7]
        );
    }
    format!("{}-{:02}-{:02}", a.tm_year + 1900, a.tm_mon + 1, a.tm_mday)
}

pub fn month_day(at: Ms) -> (i32, i32) {
    let t = (at / 1000) as _;
    let tm = unsafe {
        let mut out: libc::tm = std::mem::zeroed();
        libc::localtime_r(&t, &mut out);
        out
    };
    (tm.tm_mon + 1, tm.tm_mday)
}

pub fn dur(ms: Ms) -> String {
    let s = ms / 1000;
    match s {
        0 => format!("{ms} ms"),
        1..=59 => format!("{}.{} s", s, ms % 1000 / 100),
        60..=3599 => format!("{} min {:02} s", s / 60, s % 60),
        _ => format!("{} h {:02} min", s / 3600, s % 3600 / 60),
    }
}

/// The first paragraph, verbatim. Skein never writes its own summaries.
fn first_words(text: &str) -> String {
    let mut parts = text.split("\n\n").map(str::trim);
    let first = parts.clone().next().unwrap_or("");
    // A heading, table or code block isn't meaningful as a single line.
    let t = parts
        .find(|p| !p.starts_with(['|', '`', '#']))
        .unwrap_or(first)
        .replace("```", " ")
        .replace("**", "")
        .replace('`', "");
    one_line(&t)
}

// ---- conversations ----

fn labelled(label: &str, text: &str, s: S, w: usize) -> Vec<Row> {
    const L: usize = 20;
    if w < 60 {
        let mut out = vec![vec![p(S::Dim, format!("  {label}"))]];
        out.extend(prose(text, s, 4, w));
        return out;
    }
    let mut out = prose(text, s, 2 + L, w);
    if let Some(first) = out.first_mut() {
        first[0] = p(S::Dim, format!("  {}", pad(label, L)));
    }
    out
}

/// A complete question. No part of it is ever truncated.
pub fn ask_rows(ask: &Ask, w: usize) -> Vec<Row> {
    let w = w - 2;
    let mut out: Vec<Row> = wrap_row(&vec![p(S::Need, one_line(&ask.title))], w);
    out.push(Row::new());
    for (label, text) in &ask.facts {
        out.extend(labelled(label, text, S::Plain, w).into_iter().map(outdent));
    }
    out.push(Row::new());
    for (i, (name, effect)) in ask.choices.iter().enumerate() {
        for (j, r) in wrap_row(&vec![p(S::Bold, one_line(name))], w - 3)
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
        out.extend(prose(effect, S::Plain, 3, w));
    }
    out.push(Row::new());
    out.extend(prose(&ask.waits, S::Dim, 0, w));
    let bar =
        |(i, r): (usize, Row)| [vec![p(S::Need, if i == 0 { "? " } else { "┃ " })], r].concat();
    out.into_iter().enumerate().map(bar).collect()
}

/// `labelled` reserves two columns for a symbol, which aren't needed next to a vertical line.
fn outdent(mut row: Row) -> Row {
    if let Some(first) = row.first_mut() {
        first.1 = first.1.strip_prefix("  ").unwrap_or(&first.1).to_string();
    }
    row
}

fn tool_rows(
    verb: &str,
    arg: &str,
    end: Option<(&str, How)>,
    ms: Ms,
    cut_bytes: u64,
    detail: Option<usize>,
    w: usize,
) -> Vec<Row> {
    let mut right: Row = Vec::new();
    let mut long = None;
    if let Some((e, how)) = end {
        let e = one_line(e);
        if width(&e) > 30 {
            // A sentence is placed on its own row, so that the command isn't truncated.
            long = Some(e);
        } else {
            let style = if how.is_ok() || how == How::Stopped {
                S::Dim
            } else {
                S::Bad
            };
            right.extend((!e.is_empty()).then(|| p(style, e)));
        }
        if ms >= 1000 {
            right.push(p(S::Dim, dur(ms)));
        }
    }
    right.extend(detail.map(|n| p(S::Dim, format!("/{n}"))));
    for i in (1..right.len()).rev() {
        right.insert(i, p(S::Dim, " · "));
    }
    let arg = one_line(arg);
    // Commands of the user are marked with `%`, those of the model with `$`.
    let style = if is_change(verb) { S::Plain } else { S::Dim };
    let (verb, col) = if verb == "ran" { ("$", 2) } else { (verb, 9) };
    let room = w.saturating_sub(col + 2 + row_width(&right));
    let mut out = if width(&arg) <= room || w < 60 {
        let mut lines = wrap_row(&vec![p(S::Plain, arg)], w.saturating_sub(col));
        if lines.len() > 3 {
            lines.truncate(3);
            lines[2] = vec![p(
                S::Plain,
                cut(
                    &lines[2].iter().map(|x| x.1.as_str()).collect::<String>(),
                    w.saturating_sub(col + 2),
                ) + " …",
            )];
        }
        let last = lines.len() - 1;
        let mut out: Vec<Row> = Vec::new();
        for (i, l) in lines.into_iter().enumerate() {
            let mut row = vec![p(
                style,
                if i == 0 {
                    pad(verb, col)
                } else {
                    " ".repeat(col)
                },
            )];
            row.extend(l);
            out.extend(spread(
                row,
                if i == last { right.clone() } else { Row::new() },
                w,
            ));
        }
        out
    } else {
        spread(
            vec![p(style, pad(verb, col)), p(S::Plain, cut(&arg, room))],
            right,
            w,
        )
    };
    if let Some(e) = long {
        out.extend(prose(&e, S::Bad, col, w));
    }
    if cut_bytes > 0 {
        let t = format!(
            "{} of the output were omitted and not sent to the model.",
            bytes(cut_bytes)
        );
        out.extend(prose(&t, S::Dim, col, w));
    }
    out
}

fn bytes(n: u64) -> String {
    match n {
        0..=9_999 => plural(n as usize, "byte"),
        10_000..=9_999_999 => format!("{} kB", count(n / 1000)),
        _ => format!("{} MB", count(n / 1_000_000)),
    }
}

/// The number with which the output of a command can be opened.
pub fn detail_no(a: &Agent, idx: usize) -> Option<usize> {
    // Commands that are too long to be displayed completely can also be opened. Files that were read are
    // opened through their names.
    let has = |e: &Entry| matches!(e, Entry::Tool { out, arg, .. } if !quiet(e) && (!out.is_empty() || width(arg) > 50));
    has(&a.entries[idx].1).then(|| a.entries[..=idx].iter().filter(|(_, e)| has(e)).count())
}

pub fn detail(a: &Agent, no: usize) -> Option<usize> {
    (0..a.entries.len()).find(|&i| detail_no(a, i) == Some(no))
}

/// `lead`: the message was written by the model of the lead, so it doesn't have the symbol for messages from
/// the user.
fn you_rows(text: &str, lead: bool, yarn: u8, w: usize) -> Vec<Row> {
    let mut out = Vec::new();
    for (i, r) in prose(text, S::Bold, 2, w).into_iter().enumerate() {
        let mut r = r;
        if i == 0 {
            r[0] = p(S::YarnBold(yarn), if lead { "> " } else { "% " });
        }
        out.push(r);
    }
    out
}

fn quiet(e: &Entry) -> bool {
    matches!(e, Entry::Tool { verb, end: Some((_, how)), cut: 0, .. } if verb == "read" && how.is_ok())
}

/// The number of entries that are displayed as one: consecutive file reads are combined.
pub fn span(a: &Agent, idx: usize) -> usize {
    a.entries[idx..]
        .iter()
        .take_while(|(_, e)| quiet(e))
        .count()
        .max(1)
}

pub fn rows_between(a: &Agent, from: usize, to: usize, w: usize) -> Vec<Row> {
    let (mut out, mut i) = (Vec::new(), from);
    while i < to {
        out.extend(entry_rows(a, i, w));
        i += span(a, i).min(to - i);
    }
    out
}

/// The response being received, formatted like a completed one.
pub fn written(t: &str, w: usize) -> Vec<Row> {
    [vec![Row::new()], prose(t, S::Plain, 2, w)].concat()
}

/// An entry as written to the scrollback, with the preceding empty line.
pub fn entry_rows(a: &Agent, idx: usize, w: usize) -> Vec<Row> {
    let (_, entry) = &a.entries[idx];
    let after_tool = idx > 0 && matches!(a.entries[idx - 1].1, Entry::Tool { .. });
    let mut out: Vec<Row> = Vec::new();
    let is_tool = matches!(entry, Entry::Tool { .. });
    if !(is_tool && after_tool) {
        out.push(Row::new());
    }
    // Two columns are reserved for the vertical line.
    let sw = w.saturating_sub(2);
    let mut steps: Vec<Row> = Vec::new();
    match entry {
        Entry::You { text, steer, lead } => {
            let mut rows = you_rows(text, *lead, a.color, w);
            // The time next to the user's messages, for orientation. Older threads don't contain it.
            if a.timed && !steer {
                let time = p(S::Dim, clock(a.entries[idx].0, a.entries[idx].0));
                let first = rows.remove(0);
                let mut top = spread(first, vec![time], w);
                top.truncate(1);
                rows.splice(0..0, top);
            }
            out.extend(rows);
        }
        Entry::Lost(what) => steps.extend(headed("unknown", S::Bad, what, sw)),
        Entry::Route(r) => steps.extend(headed("model", S::Dim, &format!("now {r}"), sw)),
        Entry::Differs(what) => steps.extend(headed("reported", S::Bad, what, sw)),
        Entry::Undone { what, .. } => steps.extend(headed("undone", S::Bold, what, sw)),
        Entry::Moved(what, now) => steps.extend(headed(what, S::Dim, now, sw)),
        Entry::Tool { .. } if span(a, idx) > 1 => {
            let n = span(a, idx);
            let names: Vec<String> = a.entries[idx..idx + n]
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
        Entry::Prose(t) => out.extend(prose(t, S::Plain, 2, w)),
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
            steps.extend(tool_rows(
                verb,
                arg,
                end_ref,
                *ms,
                *cut,
                detail_no(a, idx),
                sw,
            ));
            if is_change(verb) {
                steps.extend(small_change(o, w.saturating_sub(11)).into_iter().map(|r| {
                    let mut row = vec![p(S::Plain, " ".repeat(9))];
                    row.extend(r);
                    row
                }));
            } else if !sent.is_empty() {
                steps.extend(
                    sent_rows(sent, a.color, sw.saturating_sub(9))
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
                for l in &tail[tail.len().saturating_sub(4)..] {
                    steps.push(vec![
                        p(S::Plain, " ".repeat(col)),
                        p(S::Dim, cut_line(l, w.saturating_sub(col + 2))),
                    ]);
                }
            }
        }
        Entry::Refused { what, why } => {
            steps.extend(headed("refused", S::Bad, what, sw));
            steps.extend(prose(why, S::Dim, 9, sw));
        }
        Entry::Ask(q) => out.extend(ask_rows(q, w)),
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
            out.extend(marked("×", S::Bad, why, w));
            if !way.is_empty() {
                out.extend(prose(way, S::Plain, 2, w));
            }
            // Interrupted work leaves files in their current state.
            if matches!(
                a.entries.get(idx + 1),
                None | Some((_, Entry::You { steer: false, .. }))
            ) {
                out.extend(
                    changed(a, idx)
                        .into_iter()
                        .flat_map(|c| prose(&format!("{c}."), S::Dim, 2, w)),
                );
            }
            out.extend(continuation_rows(a, idx, w));
        }
        Entry::Stopped { by_user, why } => {
            let say = if a.timed && !a.here && a.go_on.is_none() {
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
            let seen = changed(a, idx).map_or(String::new(), |c| c + ". ");
            out.extend(marked(
                "–",
                style,
                &format!("{by}. {seen}Everything up to this point is kept.{say}"),
                w,
            ));
            out.extend(continuation_rows(a, idx, w));
        }
        Entry::End { ms, waited, spend } => {
            // The time spent waiting for the user isn't included.
            let seen = changed(a, idx).map_or(String::new(), |c| c + " · ");
            let mut t = seen + &format!("{} · {}", dur(ms.saturating_sub(*waited)), brief(spend));
            if *waited >= 1000 {
                t += &format!(" · waited {} for you", dur(*waited));
            }
            let turn = a.entries[..idx]
                .iter()
                .rev()
                .take_while(|(_, e)| !matches!(e, Entry::You { steer: false, .. }));
            if turn
                .into_iter()
                .any(|(_, e)| matches!(e, Entry::Tool { sent, .. } if !sent.is_empty()))
            {
                t += " · excluding subagent usage";
            }
            // Display the turn summary.
            for (i, r) in wrap_row(&vec![p(S::Dim, t)], w - 2).into_iter().enumerate() {
                out.push(
                    [
                        vec![p(S::Yarn(a.color), if i == 0 { "● " } else { "  " })],
                        r,
                    ]
                    .concat(),
                );
            }
        }
    }
    out.extend(with_thread_bar(steps, a));
    out
}

/// How to continue after work that ended without an answer.
fn continuation_rows(a: &Agent, idx: usize, w: usize) -> Vec<Row> {
    if idx + 1 < a.entries.len() {
        return Vec::new();
    }
    // In the application, the hint line contains this information.
    if a.here {
        return Vec::new();
    }
    a.go_on
        .iter()
        .flat_map(|way| prose(&format!("try: {way}"), S::Dim, 2, w))
        .collect()
}

fn cut_line(l: &str, w: usize) -> String {
    cut(&crate::text::clean(l).replace('\n', " "), w)
}

/// The lines of a small change. They are never truncated, because changes that differ only near the end would
/// look the same. For a larger change, only the size is displayed, and its number opens the complete change
/// with context.
fn small_change(patch: &[String], w: usize) -> Vec<Row> {
    let lines: Vec<_> = patch
        .iter()
        .filter(|l| l.starts_with(['+', '-']))
        .map(|l| crate::text::clean(l))
        .collect();
    if lines.len() > 10 {
        return Vec::new();
    }
    // If there isn't enough space, remove the common indentation first.
    let indent = |l: &String| l[1..].len() - l[1..].trim_start_matches(' ').len();
    let full = lines.iter().filter(|l| !l[1..].trim().is_empty());
    let shared = if lines.iter().any(|l| width(l) > w) {
        full.map(indent).min().unwrap_or(0)
    } else {
        0
    };
    let mut out = Vec::new();
    for l in &lines {
        let text = l[1..].get(shared..).unwrap_or("");
        for (i, r) in wrap_row(&vec![p(diff_style("edited", l), text)], w.saturating_sub(1))
            .into_iter()
            .enumerate()
        {
            let sign = p(diff_style("edited", l), if i == 0 { &l[..1] } else { " " });
            out.push([vec![sign], r].concat());
        }
    }
    if out.len() > 16 {
        return Vec::new();
    }
    out
}

fn diff_style(verb: &str, l: &str) -> S {
    match l.as_bytes().first() {
        Some(b'+') if is_change(verb) => S::Good,
        Some(b'-') if is_change(verb) => S::Bad,
        _ => S::Dim,
    }
}

/// Whether a step describes a change to a file rather than an action of the model.
fn is_change(verb: &str) -> bool {
    matches!(verb, "created" | "edited" | "deleted")
}

fn is_undone(a: &Agent, id: &str) -> bool {
    let command = id.split(' ').next().unwrap_or("");
    a.entries
        .iter()
        .any(|(_, e)| matches!(e, Entry::Undone { of, .. } if of.iter().any(|c| c == command)))
}

/// The number of times the user has undone changes.
pub fn undone(a: &Agent) -> usize {
    a.entries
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

/// What Skein observed during the turn that ends here: the number of changed files, and whether no other
/// command ran after the last change. In that case, only the command that made the change could have tested
/// it, whatever the answer claims.
fn changed(a: &Agent, end: usize) -> Option<String> {
    let (mut files, mut ran) = (std::collections::HashSet::new(), false);
    for (_, e) in a.entries[..end].iter().rev() {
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
pub fn marked(m: &str, s: S, text: &str, w: usize) -> Vec<Row> {
    let mut out = prose(text, S::Plain, 2, w);
    if let Some(first) = out.first_mut() {
        first[0] = p(s, format!("{m} "));
    }
    out
}

fn headed(word: &str, s: S, text: &str, w: usize) -> Vec<Row> {
    let mut out = prose(text, S::Plain, 9, w);
    match out.first_mut() {
        Some(first) => first[0] = p(s, pad(word, 9)),
        None => out.push(vec![p(s, word)]),
    }
    out
}

/// The current activity. A lead is waiting while its subagents are working.
fn doing(m: &Model, a: &Agent) -> String {
    let sent = a.waits_for();
    if !sent.is_empty() {
        let over =
            |x: &&&Agent| !x.busy() && x.ask.is_none() && sent.iter().any(|s| s.name == x.short());
        let left = sent.len()
            - m.subagents(&a.who)
                .iter()
                .filter(over)
                .count()
                .min(sent.len());
        return format!("waiting for {}", plural(left.max(1), "subagent"));
    }
    one_line(&a.current_activity())
}

/// The activity indicator, which changes only when there is an event.
fn spindle(a: &Agent) -> (S, String) {
    p(
        S::YarnBold(a.color),
        ["╷ ", "╴ ", "╵ ", "╶ "][a.pulse as usize % 4],
    )
}

/// The current activity, displayed above the input line. `most`: the maximum number of rows for subagents.
pub fn now_rows(m: &Model, a: &Agent, w: usize, most: usize, goose: Option<Vec<Row>>) -> Vec<Row> {
    let mut out: Vec<Row> = Vec::new();
    let subagents = at_work(m, a, w, most);
    if !subagents.is_empty() {
        out.extend(subagents);
        out.push(Row::new());
    }
    match &a.state {
        State::Working => {
            // Without automatic updates, the display shows the state at the time of the last refresh and says
            // so.
            let then = a.looked.unwrap_or(m.now);
            let since = match a.looked {
                Some(at) => format!("last checked {} · Ctrl-L refreshes", clock(at, m.now)),
                None => format!("since {}", clock(a.turn, m.now)),
            };
            // After some time without activity, report what is known instead of implying that the model is
            // thinking.
            let quiet = then.saturating_sub(a.last) >= crate::goose::SIT_AFTER
                && a.doing().is_none()
                && (a.spend.open > 0 || a.partial.is_some());
            let text = if a.partial.is_some() && !quiet {
                "writing".to_string()
            } else if quiet {
                format!(
                    "still waiting for {} · no activity since {}",
                    if a.partial.is_some() {
                        "the rest"
                    } else {
                        "a response"
                    },
                    clock(a.last, m.now)
                )
            } else {
                doing(m, a)
            };
            let since = if quiet && a.looked.is_none() {
                String::new()
            } else {
                since
            };
            let what = |used: usize| {
                p(
                    S::Plain,
                    cut(&text, w.saturating_sub(since.len() + used + 2)),
                )
            };
            match goose.as_deref() {
                Some([top, feet]) => {
                    out.push(top.clone());
                    let used = row_width(feet) + 2;
                    out.extend(spread(
                        [feet.clone(), vec![p(S::Plain, "  "), what(used)]].concat(),
                        vec![p(S::Dim, since.clone())],
                        w,
                    ));
                }
                _ => out.extend(spread(
                    vec![spindle(a), what(2)],
                    vec![p(S::Dim, since.clone())],
                    w,
                )),
            }
        }
        State::Silent => {
            let head = format!("no activity since {} · ", clock(a.last, m.now));
            let room = w.saturating_sub(width(&head) + 2);
            out.push(vec![
                p(S::Plain, format!("{} {head}", State::Silent.mark())),
                p(S::Plain, cut(&one_line(&a.current_activity()), room)),
            ]);
        }
        _ => out.extend(goose.unwrap_or_default()),
    }
    // Unread messages, formatted as they will appear later, with a note about when they will be read.
    if !a.pending.is_empty() && row_width(out.last().unwrap_or(&Row::new())) > 0 {
        out.push(Row::new());
    }
    for (i, (_, text, after)) in a.pending.iter().enumerate() {
        let when = match after {
            _ if !a.busy() => "when you continue",
            true => "when it is done",
            false => "before its next step",
        };
        let last = if i + 1 == a.pending.len() {
            " · /unsend"
        } else {
            ""
        };
        let when = format!("{when}{last}");
        // In a narrow window, the note is placed below the message.
        let room = w.saturating_sub(width(&when) + 4);
        let room = if room < 24 { w.saturating_sub(2) } else { room };
        out.extend(spread(
            vec![p(S::Dim, "% "), p(S::Plain, cut(&one_line(text), room))],
            vec![p(S::Dim, when)],
            w,
        ));
    }
    out
}

fn state_counts(agents: &[&Agent]) -> Row {
    let mut n: Vec<(State, usize)> = Vec::new();
    for s in [
        State::NeedsYou,
        State::Failed,
        State::Silent,
        State::Working,
        State::Finished,
        State::Stopped,
    ] {
        let k = agents.iter().filter(|a| a.state.word() == s.word()).count();
        if k > 0 {
            n.push((s, k));
        }
    }
    let mut row = Row::new();
    for (i, (s, k)) in n.iter().enumerate() {
        if i > 0 {
            row.push(p(S::Dim, " · "));
        }
        row.push(p(state_style(s), format!("{} {k} {}", s.mark(), s.word())));
    }
    row
}

// ---- thread list ----

fn hour(now: Ms) -> i32 {
    clock(now, now)[..2].parse().unwrap_or(12)
}

fn names(v: &[&Agent]) -> String {
    let mut n: Vec<&str> = v.iter().map(|a| a.name.as_str()).collect();
    let more = n.len().saturating_sub(4);
    n.truncate(4);
    n.join(", ")
        + &if more > 0 {
            format!(" and {more} more")
        } else {
            String::new()
        }
}

fn subagents_failed(n: usize) -> String {
    format!("{} failed", plural(n, "subagent"))
}

/// A summary in one line, which shows whether anything needs the user's attention.
pub fn attention_summary(m: &Model) -> Vec<Row> {
    let hello = match hour(m.now) {
        5..=11 => "Good morning. ",
        12..=17 => "Good afternoon. ",
        18..=22 => "Good evening. ",
        _ => "Hello. ",
    };
    attention_summary_after(m, hello)
}

fn attention_summary_after(m: &Model, hello: &str) -> Vec<Row> {
    let asks = m.asks();
    // Older failures are marked in the list but not reported here.
    let news = |a: &Agent| m.looked.is_none() || m.now.saturating_sub(a.last) < 24 * 3600 * 1000;
    let failed: Vec<&Agent> = m
        .assignments()
        .filter(|a| a.state == State::Failed && !m.is_earlier(a) && news(a))
        .collect();
    let busy = m.assignments().filter(|a| m.is_busy(&a.who)).count();
    let mut out: Vec<Row> = Vec::new();
    let mut row = vec![p(S::Plain, hello)];
    let damaged: Vec<&Agent> = m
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
    let unknown: Vec<&Agent> = m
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
    // The thread itself hasn't failed and may not need these subagents. This is reported once and not in red.
    let short: Vec<(&Agent, usize)> = m
        .assignments()
        .map(|a| (a, m.failed_subagents(a)))
        .filter(|x| x.1 > 0 && !m.is_earlier(x.0))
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
    // The work continues in a different process, and this page isn't updated automatically.
    if let (Some(at), true) = (m.looked, busy > 0) {
        row.push(p(
            S::Dim,
            format!(" As of {}. Ctrl-L refreshes.", clock(at, m.now)),
        ));
    }
    out.push(row);
    out
}

/// The message displayed when the application quits.
pub fn goodbye(m: &Model) -> Vec<Row> {
    let busy = m.assignments().filter(|a| m.is_busy(&a.who)).count();
    let mut out = Vec::new();
    if m.asks().is_empty() {
        let wish = match hour(m.now) {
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
                    m.asks().len(),
                    if m.asks().len() == 1 { "s" } else { "" }
                ),
            ),
            p(S::Plain, names(&m.asks())),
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
fn summary(m: &Model, a: &Agent) -> (S, String) {
    if let Some(q) = m.asks_of(&a.who).first() {
        let title = q.ask.as_ref().map_or(String::new(), |x| one_line(&x.title));
        let from = if q.is_subagent() && q.who != a.who {
            format!("{}: ", q.short())
        } else {
            String::new()
        };
        return (S::Need, format!("{from}{title}"));
    }
    match &a.state {
        State::Failed | State::Damaged | State::Unknown | State::Stopped
            if !a.detail.is_empty() =>
        {
            (S::Plain, one_line(&a.detail))
        }
        State::Failed | State::Damaged => (
            S::Plain,
            a.failure().map_or(String::new(), |f| one_line(f.0)),
        ),
        State::Working if m.looked.is_some() => (S::Dim, String::new()),
        State::Working | State::Silent => (S::Dim, doing(m, a)),
        _ => (
            S::Dim,
            a.last_prose()
                .map(first_words)
                .unwrap_or_else(|| one_line(&a.title)),
        ),
    }
}

/// The summary above the list. In a small window, only the numbers are displayed, because the list contains
/// the names.
fn list_summary(m: &Model, h: usize) -> Vec<Row> {
    let all: Vec<&Agent> = m.assignments().filter(|a| !m.is_earlier(a)).collect();
    if h >= 16 || all.is_empty() {
        return attention_summary(m);
    }
    let asks = m.asks().len();
    let failed = all.iter().map(|a| m.failed_subagents(a)).sum();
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

/// The number of rows at the top of the list that are always visible.
pub fn pinned(m: &Model, w: usize, h: usize) -> usize {
    list_summary(m, h)
        .iter()
        .map(|r| wrap_row(r, w).len())
        .sum::<usize>()
        + 1
}

/// The first rows of a text. An ellipsis in the last row indicates that there is more.
fn at_most(style: S, text: &str, w: usize, most: usize) -> Vec<Row> {
    if most < 2 {
        return vec![vec![p(style, cut(text, w))]];
    }
    let mut rows = wrap_row(&vec![p(style, text)], w.saturating_sub(2));
    if rows.len() > most {
        rows.truncate(most);
        rows[most - 1].push(p(style, " …"));
    }
    rows
}

/// The last answer, or other more relevant information. If there are several rows, an answer keeps its
/// formatting.
fn last_answer_rows(m: &Model, a: &Agent, w: usize, most: usize) -> Vec<Row> {
    let (s, g) = summary(m, a);
    let answer = a
        .last_prose()
        .filter(|t| most > 1 && s == S::Dim && !a.busy() && first_words(t) == g);
    let Some(text) = answer else {
        return at_most(if s == S::Need { S::Plain } else { s }, &g, w, most);
    };
    let mut rows = prose(text, S::Dim, 0, w.saturating_sub(2));
    rows.retain(|r| row_width(r) > 0);
    if rows.len() > most {
        rows.truncate(most);
        rows[most - 1].push(p(S::Dim, " …"));
    }
    rows
}

/// A row of the list in a wide window: name, text and details.
fn wide_row(who: [Row; 2], words: Vec<Row>, facts: Vec<String>, at: usize, w: usize) -> Vec<Row> {
    let mut who = who.into_iter();
    let (mut words, mut facts) = (
        words.into_iter(),
        facts.into_iter().filter(|f| !f.is_empty()),
    );
    let mut out = Vec::new();
    loop {
        let (left, mid, right) = (who.next(), words.next(), facts.next());
        if left.is_none() && mid.is_none() && right.is_none() {
            return out;
        }
        let mut row = left.unwrap_or_default();
        if let Some(mid) = mid {
            row.push(p(S::Plain, " ".repeat(at.saturating_sub(row_width(&row)))));
            row.extend(mid);
        }
        out.extend(spread(
            row,
            right.map_or(Row::new(), |f| vec![p(S::Dim, f)]),
            w,
        ));
    }
}

const DETAILS_WIDTH: usize = 30;

/// A thread with all available information. `most`: the maximum number of rows for the last answer.
fn card(m: &Model, a: &Agent, name_w: usize, w: usize, most: usize) -> Vec<Row> {
    let subagents = m.subagents(&a.who);
    let asks = m.asks_of(&a.who).len();
    let (needs, news) = (asks > 0, a.is_new() && asks == 0);
    let mut state = vec![match needs {
        true if a.ask.is_none() => p(
            S::Need,
            format!(
                "{asks} subagent{} you",
                if asks == 1 { " needs" } else { "s need" }
            ),
        ),
        true => p(S::Need, "needs you"),
        false => p(state_style(&a.state), a.state.word()),
    }];
    if news {
        state.push(p(S::YarnBold(a.color), " · new"));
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
    let name_s = if a.is_new() || needs {
        S::YarnBold(a.color)
    } else {
        S::Yarn(a.color)
    };
    let mark = [
        p(S::Plain, "  "),
        if needs { p(S::Need, "?") } else { mark(a) },
        p(S::Plain, " "),
    ];
    let when = clock(a.last, m.now);
    let g = summary(m, a).1;
    // Until the thread has been renamed, the first message is more informative than its name.
    let title = one_line(&a.title);
    let said = |w: usize| {
        let mut rows = Vec::new();
        if m.looked.is_some() && !title.is_empty() {
            rows.extend(at_most(S::Plain, &title, w, most.div_ceil(2)));
        }
        if m.looked.is_none() || !(g.is_empty() || g == title) {
            rows.extend(last_answer_rows(m, a, w, most));
        }
        rows
    };
    if w >= WIDE {
        let at = name_w.max(22) + 6;
        let who = [
            [&mark[..], &[p(name_s, a.name.clone())]].concat(),
            [vec![p(S::Plain, "    ")], state].concat(),
        ];
        let spent = m.total(&a.who);
        let spent =
            if spent.settled + spent.settled_n + spent.unknown + spent.plan + spent.searches == 0 {
                String::new()
            } else {
                cost(&spent)
            };
        return wide_row(
            who,
            said(w - at - DETAILS_WIDTH),
            vec![when, sent, spent],
            at,
            w,
        );
    }
    let mut rows = if w < 60 {
        if m.failed_subagents(a) > 0 {
            state.push(p(
                S::Plain,
                format!(" · {}", subagents_failed(m.failed_subagents(a))),
            ));
        }
        spread([&mark[..], &[p(name_s, a.name.clone())]].concat(), state, w)
    } else {
        if !sent.is_empty() {
            state.push(p(S::Dim, format!(" · {sent}")));
        }
        let left = [
            &mark[..],
            &[p(name_s, pad(&a.name, name_w)), p(S::Plain, "  ")],
            &state,
        ]
        .concat();
        spread(left, vec![p(S::Dim, when)], w)
    };
    rows.extend(
        said(w.saturating_sub(4))
            .into_iter()
            .map(|r| [vec![p(S::Plain, "    ")], r].concat()),
    );
    rows
}

/// A thread in a single row, with the user's message because it is more informative than the name. If
/// selected, the answer is included.
fn compact_row(m: &Model, a: &Agent, name_w: usize, w: usize, at: bool) -> Vec<Row> {
    let (asks, failed) = (!m.asks_of(&a.who).is_empty(), m.failed_subagents(a));
    // In a narrow window, shorten the name rather than the report of a failure.
    let name_w = match failed {
        0 => name_w,
        n => name_w.min(w.saturating_sub(width(&subagents_failed(n)) + 6)),
    };
    let left = [
        p(S::Plain, "  "),
        if asks { p(S::Need, "?") } else { mark(a) },
        p(S::Plain, " "),
        // Many names in different colors would be distracting.
        p(S::Dim, pad(&cut(&a.name, name_w), name_w)),
        p(S::Plain, "  "),
    ];
    let (mut row, mut title) = (left.to_vec(), one_line(&a.title));
    if asks {
        row.push(p(S::Need, "needs you · "));
    } else if a.state != State::Finished && (w >= 72 || failed == 0) {
        row.push(p(state_style(&a.state), format!("{} · ", a.state.word())));
    }
    // In a narrow window, failures take precedence. The symbol already shows that the thread is working.
    if failed > 0 {
        row.push(p(S::Plain, subagents_failed(failed)));
        // Add the message only if a meaningful part of it fits.
        if row_width(&row) + 20 < w {
            row.push(p(S::Plain, " · "));
        } else {
            title.clear();
        }
    }
    let time = if w < 60 {
        String::new()
    } else {
        clock(a.last, m.now)
    };
    let room = w.saturating_sub(row_width(&row) + width(&time) + 2);
    let (s, words) = summary(m, a);
    let answered = !words.is_empty() && words != one_line(&a.title);
    if w >= WIDE && answered {
        // The message and the answer are displayed side by side, aligned across all rows.
        let to = name_w + 6 + (w / 3).max(60);
        row.push(p(
            S::Plain,
            cut(&title, to.saturating_sub(row_width(&row) + 2)),
        ));
        row.push(p(S::Plain, " ".repeat(to.saturating_sub(row_width(&row)))));
        let room = w.saturating_sub(to + width(&time) + 2);
        row.push(p(
            if s == S::Need { S::Plain } else { s },
            cut(&words, room),
        ));
        return spread(row, vec![p(S::Dim, time)], w);
    }
    row.push(p(S::Plain, cut(&title, room)));
    let mut rows = spread(row, vec![p(S::Dim, time)], w);
    if at && answered {
        rows.push(vec![
            p(S::Plain, "    "),
            p(
                if s == S::Need { S::Plain } else { s },
                cut(&words, w.saturating_sub(4)),
            ),
        ]);
    }
    rows
}

/// The threads of a directory, oldest first.
struct FolderGroup<'a> {
    folder: Option<&'a str>,
    here: bool,
    shown: Vec<&'a Agent>,
    older: usize,
}

/// Group threads by directory. The current directory is last, closest to the input line. For the others, only
/// the most recent threads and those that are working or need attention are listed, until the user expands
/// them.
fn folder_groups<'a>(m: &'a Model, unfolded: &[String]) -> Vec<FolderGroup<'a>> {
    const MAX_COLLAPSED: usize = 3;
    let mut out: Vec<FolderGroup> = Vec::new();
    for a in m.assignments().filter(|a| !m.is_earlier(a)) {
        let folder = a.folder.as_deref();
        match out.iter_mut().find(|x| x.folder == folder) {
            Some(x) => x.shown.push(a),
            None => {
                let here = folder.is_some_and(crate::code::starts_in);
                out.push(FolderGroup {
                    folder,
                    here,
                    shown: vec![a],
                    older: 0,
                });
            }
        }
    }
    // Without automatic updates, the order remains stable.
    if m.looked.is_some() {
        for x in &mut out {
            x.shown.sort_by_key(|a| a.last);
        }
    }
    out.sort_by_key(|x| (x.here, x.shown.last().map(|a| a.last)));
    if out.len() > 1 {
        for x in out
            .iter_mut()
            .filter(|x| !x.here && !unfolded.iter().any(|f| f == x.folder.unwrap_or("")))
        {
            let (n, mut i) = (x.shown.len(), 0);
            // If only one thread would be hidden, display it instead of the row that says so.
            if n == MAX_COLLAPSED + 1 {
                continue;
            }
            x.shown.retain(|a| {
                i += 1;
                i + MAX_COLLAPSED > n || m.is_busy(&a.who) || !m.asks_of(&a.who).is_empty()
            });
            x.older = n - x.shown.len();
        }
    }
    out
}

/// `unfolded`: the directories whose threads are all listed. `sel`: the selected entry. A taller window shows
/// more of each answer.
pub fn desk(
    m: &Model,
    w: usize,
    h: usize,
    goose: bool,
    unfolded: &[String],
    sel: Option<&Target>,
) -> Page {
    let of = |most| desk_with(m, w, h, goose, unfolded, sel, most);
    [6, 4, 2]
        .into_iter()
        .map(of)
        .find(|page| page.len() + 6 <= h)
        .unwrap_or_else(|| of(1))
}

fn desk_with(
    m: &Model,
    w: usize,
    h: usize,
    goose: bool,
    unfolded: &[String],
    sel: Option<&Target>,
    most: usize,
) -> Page {
    let mut page = Page::new();
    let narrow = w < 60;
    for r in list_summary(m, h) {
        put(&mut page, wrap_row(&r, w));
    }
    gap(&mut page);
    let piles = folder_groups(m, unfolded);
    let headed = piles.len() > 1 || piles.iter().any(|x| !x.here && x.folder.is_some());
    let count: usize = piles.iter().map(|x| x.shown.len()).sum();
    let widest = piles
        .iter()
        .flat_map(|x| &x.shown)
        .map(|a| width(&a.name))
        .max()
        .unwrap_or(0);
    // Display threads with all information and spacing if they all fit on the screen. Otherwise, use one row
    // per thread, with details for the selected one.
    let tall = if m.looked.is_some() { 4 } else { 3 };
    let has_spacing = page.len() + count * tall + if headed { piles.len() * 3 } else { 0 } + 5 <= h;
    let brief = !has_spacing && m.looked.is_some();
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
                p(style, crate::text::cut_front(&folder, w.saturating_sub(16))),
            ];
            put(&mut page, spread(left, right, w));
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
                compact_row(m, a, name_w, w, sel == Some(&to))
            } else {
                card(m, a, name_w, w, most)
            };
            link(&mut page, rows, to);
        }
    }
    let earlier = m.assignments().filter(|a| m.is_earlier(a)).count();
    if earlier > 0 {
        gap(&mut page);
        put(
            &mut page,
            vec![vec![p(
                S::Dim,
                format!(
                    "    {} archived · /search finds them",
                    plural(earlier, "thread")
                ),
            )]],
        );
    }
    if piles.is_empty() {
        put(&mut page, vec![vec![p(S::Plain, "    A clear desk.")]]);
        if m.looked.is_some() {
            put(
                &mut page,
                prose(
                    "Threads started with `skein ask` in the shell also appear here.",
                    S::Dim,
                    4,
                    w,
                ),
            );
        }
    }
    if goose
        && h >= page.len() + 10
        && m.asks().is_empty()
        && !m.assignments().any(|a| m.is_busy(&a.who))
    {
        gap(&mut page);
        put(
            &mut page,
            crate::goose::asleep(last_conversation(m).map_or(0, |a| a.color))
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
pub fn subagents(m: &Model, a: &Agent, w: usize, h: usize) -> Page {
    let mut all = m.subagents(&a.who);
    // In the order in which they were started, so that the list is stable.
    let order: Vec<&str> = steps_of(a).map(|s| s.name.as_str()).collect();
    all.sort_by_key(|x| order.iter().position(|name| *name == x.short()));
    let mut page = Page::new();
    let title = vec![
        p(S::Bold, "The subagents of "),
        p(S::YarnBold(a.color), a.name.clone()),
    ];
    let mut sum = Spend::default();
    all.iter().for_each(|x| sum.add(&x.spend));
    put(&mut page, spread(title, vec![p(S::Dim, cost(&sum))], w));
    let mut row = vec![p(S::Plain, "  ")];
    row.extend(state_counts(&all));
    put(&mut page, vec![row]);
    let working = all.iter().filter(|x| x.busy()).count();
    if h >= 20 + 3 * all.len() && working > 1 {
        gap(&mut page);
        let birds = crate::goose::flock(working, a.pulse, a.color, w - 4);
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
        let name = p(S::YarnBold(a.color), x.short());
        let (model, spent, when) = (model_name(&x.route), cost(&x.spend), clock(x.last, m.now));
        let g = if x.busy() {
            one_line(&x.current_activity())
        } else {
            summary(m, x).1
        };
        let said = |w: usize| {
            let mut rows = at_most(S::Plain, &one_line(&x.title), w, most);
            if !g.is_empty() && g != one_line(&x.title) {
                rows.extend(match x.busy() {
                    true => at_most(S::Dim, &g, w, most),
                    false => last_answer_rows(m, x, w, most),
                });
            }
            // The file names used in its answer apply only to this subagent.
            let last = steps_of(a)
                .filter(|s| s.name == x.short() && !x.busy())
                .last();
            for (file, url) in last.iter().filter(|_| most > 1).flat_map(|s| &s.sources) {
                let what = if url.is_empty() {
                    "search result"
                } else {
                    url.trim_start_matches("https://")
                };
                rows.push(vec![p(S::Dim, cut(&format!("{file}  {what}"), w))]);
            }
            rows.extend(
                last.into_iter()
                    .flat_map(|s| &s.wrong)
                    .map(|t| vec![p(S::Bad, cut(t, w))]),
            );
            rows
        };
        if w >= WIDE {
            let who = [
                [&mark[..], &[name]].concat(),
                vec![p(S::Plain, "    "), words],
            ];
            return wide_row(
                who,
                said(w - 28 - DETAILS_WIDTH),
                vec![format!("{model} · {when}"), spent],
                28,
                w,
            );
        }
        let head = [&mark[..], &[name, p(S::Plain, "  "), words]].concat();
        // If the details don't fit in one row, omit the model, which is displayed on the subagent's own page.
        let facts = format!("{model} · {spent} · {when}");
        let fits = row_width(&head) + width(&facts) + 2 <= w;
        let facts = if fits {
            facts
        } else {
            format!("{spent} · {when}")
        };
        let mut rows = spread(head, vec![p(S::Dim, facts)], w);
        rows.extend(
            said(w.saturating_sub(4))
                .into_iter()
                .map(|r| [vec![p(S::Plain, "    ")], r].concat()),
        );
        rows
    };
    let room = h.saturating_sub(page.len() + 6);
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
fn steps_of(a: &Agent) -> impl Iterator<Item = &Sent> {
    a.entries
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
fn model_name(route: &str) -> &str {
    route.split([',', '·']).next().unwrap_or("").trim()
}

/// The results of the subagents started by a step, one per row.
fn sent_rows(sent: &[Sent], yarn: u8, w: usize) -> Vec<Row> {
    let name_w = sent
        .iter()
        .map(|s| width(&s.name))
        .max()
        .unwrap_or(0)
        .min(20);
    let mut out = Vec::new();
    for s in sent.iter().filter(|s| !s.state.is_empty()) {
        let state = State::of(&s.state);
        let good = state == State::Finished;
        let style = if good {
            S::Yarn(yarn)
        } else {
            state_style(&state)
        };
        let name = [
            p(style, format!("{} ", state.mark())),
            p(S::Plain, pad(&s.name, name_w)),
            p(S::Plain, "  "),
        ];
        let mut words = Vec::new();
        if !good {
            words.push(s.why.as_ref().map_or(s.state.clone(), |why| {
                format!("{}: {}", s.state, one_line(why))
            }));
        }
        if s.requests > 0 {
            words.extend([
                s.model.clone(),
                plural(s.requests as usize, "request"),
                s.cost.clone(),
            ]);
        }
        let col = name_w + 4;
        if good && s.requests > 0 && width(&words.join(" · ")) > w.saturating_sub(col) {
            words.remove(0);
        }
        for (i, r) in wrap_row(&vec![p(S::Dim, words.join(" · "))], w.saturating_sub(col))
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

/// The subagents that are currently working, one per row, or their number if there isn't enough space.
fn at_work(m: &Model, a: &Agent, w: usize, most: usize) -> Vec<Row> {
    let sent = a.waits_for();
    let all = m.subagents(&a.who);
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
    let name_w = rows.iter().map(|r| width(r.0)).max().unwrap_or(0).min(20);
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
        let model = Some(model_name(&x.route))
            .filter(|m| !m.is_empty())
            .map_or(String::new(), |m| format!("{m} · "));
        let right = vec![p(S::Dim, format!("{model}{}", cost(&x.spend)))];
        let (style, what) = match &x.ask {
            Some(q) => (S::Need, format!("needs you: {}", one_line(&q.title))),
            None if x.busy() => (S::Plain, one_line(&x.current_activity())),
            None => (state_style(&x.state), x.state.word().into()),
        };
        let left = vec![p(S::Plain, "  "), mark(x), name];
        let used = row_width(&left);
        let right = if w < used + row_width(&right) + 26 {
            Row::new()
        } else {
            right
        };
        let room = w.saturating_sub(used + row_width(&right) + 2);
        out.extend(spread(
            [left, vec![p(style, cut(&what, room))]].concat(),
            right,
            w,
        ));
    }
    out
}

/// A complete question, which has to be read before it can be answered.
pub fn question(a: &Agent, w: usize) -> Page {
    let mut page = Page::new();
    put(
        &mut page,
        vec![vec![
            mark(a),
            p(S::YarnBold(a.color), format!(" {}", a.name)),
            p(S::Need, "  needs you"),
        ]],
    );
    gap(&mut page);
    match &a.ask {
        Some(q) => put(&mut page, ask_rows(q, w)),
        None => put(&mut page, vec![vec![p(S::Dim, "This question is closed.")]]),
    }
    page
}

// ---- complete conversations ----

pub fn all(m: &Model, a: &Agent, w: usize) -> Page {
    let mut page = Page::new();
    // The header shows the initial model. Later changes are displayed where they occurred.
    put(&mut page, head(m, a, &a.first_route, w));
    put(&mut page, rows_between(a, 0, a.entries.len(), w));
    page
}

/// The header of a conversation, with its name and permissions.
pub fn head(m: &Model, a: &Agent, route: &str, w: usize) -> Vec<Row> {
    let began = clock(a.began, m.now);
    let line = "─".repeat(w.saturating_sub(width(&a.name) + width(&began) + 5));
    let mut out = vec![vec![
        p(S::Yarn(a.color), "── "),
        p(S::YarnBold(a.color), a.name.clone()),
        p(S::Yarn(a.color), format!(" {line} ")),
        p(S::Dim, began),
    ]];
    out.extend(prose(&format!("{} · {route}", a.reach), S::Dim, 3, w));
    out
}

/// The header above a turn of a subagent.
pub fn subagent_head(m: &Model, a: &Agent, w: usize) -> Page {
    let mut page = Page::new();
    put(&mut page, head(m, a, &a.route, w));
    gap(&mut page);
    page
}

pub fn detail_page(a: &Agent, idx: usize, w: usize) -> Page {
    let mut page = Page::new();
    if let Entry::Tool {
        id,
        verb,
        arg,
        end,
        out,
        cut,
        ms,
        used,
        ..
    } = &a.entries[idx].1
    {
        let end = end.as_ref().map(|(e, how)| (e.as_str(), *how));
        let back = is_change(verb) && is_undone(a, id);
        put(&mut page, vec![vec![p(S::Dim, format!("{verb} "))]]);
        put(&mut page, prose(arg, S::Bold, 2, w));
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
                a,
                out.iter().map(String::as_str),
                (verb != "deleted").then_some(arg.as_str()),
                false,
                w,
            );
            return page;
        }
        // Open only lines that this command is known to have shown, or files that it listed. Other text that
        // looks like a reference may be a number, part of a name, or a name in a different directory.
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
            let place = |r: &Ref| {
                let near = [n.checked_sub(1), Some(n + 1)]
                    .into_iter()
                    .flatten()
                    .filter_map(|i| out.get(i));
                let sure = match r.file {
                    true => {
                        lists
                            && crate::cited::plain(l) == r.path
                            && !near.into_iter().any(|l| crate::cited::is_cut(l))
                    }
                    false => own(r) && a.evidence().shown_by(idx, &r.path, r.line),
                };
                let to = Target::Code(r.path.clone(), r.line, r.end, (!r.file).then_some(idx));
                sure.then(|| Target::Link(n, Box::new(to)))
            };
            for mut line in linked_rows(row, a, w - 2, place) {
                line.row.insert(0, p(S::Plain, "  "));
                line.links.iter_mut().for_each(|x| x.0 += 1);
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
                    w,
                ),
            );
        }
    }
    page
}

/// Whether the last turn contains any references that can be opened.
pub fn has_openable_references(a: &Agent) -> bool {
    let from = a.turns().last().copied().unwrap_or(0);
    let names = |t: &str| !crate::code::refs_in(t, |p| a.evidence().knows(p)).is_empty();
    (from..a.entries.len()).any(|i| match &a.entries[i].1 {
        Entry::Tool { arg, .. } => names(arg) || detail_no(a, i).is_some(),
        Entry::Prose(t) | Entry::You { text: t, .. } => {
            names(t) || !pages_in(t, a, None).is_empty()
        }
        _ => false,
    })
}

/// The text for `/copy`, unchanged, and its description.
pub fn copied(a: &Agent, what: &str) -> Result<(String, String), String> {
    if let Ok(n) = what.parse::<usize>() {
        return match detail(a, n).map(|i| &a.entries[i].1) {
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
    let t = a.last_prose().ok_or("There is no answer to copy.")?;
    match what {
        "" => Ok((
            t.to_string(),
            "the last answer · /copy code copies only its code · /copy 2 an output".into(),
        )),
        "code" => match code_of(t) {
            c if c.is_empty() => Err("The last answer has no code block.".into()),
            c => Ok((c, "the code in the last answer".into())),
        },
        _ => Err("Usage: /copy, /copy code or /copy N".into()),
    }
}

/// The fenced code blocks of a text, without the fences.
fn code_of(text: &str) -> String {
    let mut code = false;
    let mut out = Vec::new();
    for l in text.lines() {
        if l.trim_start().starts_with("```") {
            code = !code;
        } else if code {
            out.push(l);
        }
    }
    out.join("\n")
}

/// The status rows: the model, the cost of the thread and, if there is no separator line for it, the context
/// usage. `rows`: the number of available rows.
pub fn status_line(m: &Model, a: &Agent, w: usize, rows: usize, seam: bool) -> Vec<Row> {
    // In a small window, only the model and the effort.
    let short = |(i, part): &(usize, &str)| *i == 0 || part.starts_with("effort ");
    let some: Vec<&str> = a
        .route
        .split(" · ")
        .enumerate()
        .filter(|p| rows > 2 || short(p))
        .map(|p| p.1)
        .collect();
    let used = a
        .effort_used
        .as_ref()
        .map_or(String::new(), |e| format!(" · provider reports effort {e}"));
    let s = m.total(&a.who);
    // The type of billing is part of the preceding text.
    let cost = match (s.plan, s.settled + s.settled_n + s.unknown + s.searches) {
        (1.., 0) => plural(s.plan as usize, "request"),
        _ => cost(&s),
    };
    let context = a
        .context
        .filter(|_| !seam)
        .map(|(c, limit)| format!("context {} · ", c.brief(limit)));
    let cost = context.unwrap_or_default() + &cost;
    let who = p(
        S::Dim,
        format!("{}{}", one_line(&some.join(" · ")), one_line(&used)),
    );
    let mut out = if width(&who.1) + width(&cost) + 3 <= w {
        spread(vec![who], vec![p(S::Dim, cost)], w)
    } else {
        wrap_row(&vec![who, p(S::Dim, format!(" · {cost}"))], w)
    };
    if let Some((c, limit, why)) = a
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
        // The warning must not displace the model and cost in a small window, and its suggestion must not be
        // truncated.
        let what = match why == crate::context::OVER {
            _ if rows > 2 || width(&what) <= w => what,
            true => "! Context full. Use /omit-output to continue.".into(),
            false => "! Context nearly full. Use /omit-output.".into(),
        };
        out.splice(0..0, wrap_row(&vec![p(S::Need, what)], w));
    }
    out.truncate(rows);
    out
}

/// The separator between the conversation and the input line, which shows the context usage as a line in the
/// color of the thread. Without color, the used part is drawn with a heavier line.
pub fn separator(a: Option<&Agent>, left: &str, w: usize) -> Row {
    let (context, yarn) = (a.and_then(|a| a.context), a.map_or(0, |a| a.color));
    let mut right = context.map_or(String::new(), |(c, limit)| {
        format!("context {}", c.brief(limit))
    });
    let head = if left.is_empty() {
        String::new()
    } else {
        format!("{left} ")
    };
    // The context usage and the proportion read from the provider's cache. Neither is a cost.
    let cache = a
        .and_then(|a| a.cache)
        .filter(|_| !right.is_empty())
        .map(|p| format!(" · cache {p}%"));
    let cache = cache
        .filter(|c| width(&head) + width(&right) + width(c) + 16 <= w)
        .unwrap_or_default();
    if width(&head) + width(&right) + 8 > w {
        right = right.replace("context ", "");
    }
    right += &cache;
    let room = w.saturating_sub(
        width(&head)
            + if right.is_empty() {
                0
            } else {
                width(&right) + 1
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
fn opens_file(page: &mut Page, a: &Agent, row: Row, file: Option<&str>, line: usize) {
    let mut row = Line {
        row,
        ..Line::default()
    };
    if let Some(path) = file {
        let to = Target::Code(path.into(), line, line, None);
        row.links.push((1, Target::Link(page.len(), Box::new(to))));
        row.row[1].0 = S::Link(a.color);
    }
    page.push(row);
}

/// The current position of a line from a patch, if it is unambiguous: either unchanged or the only identical
/// line.
fn is_at(file: &[String], n: usize, text: &str) -> Option<usize> {
    if file.get(n.checked_sub(1)?).is_some_and(|l| l == text) {
        return Some(n);
    }
    let mut same = file.iter().enumerate().filter(|(_, l)| *l == text);
    match (same.next(), same.next()) {
        (Some((i, _)), None) => Some(i + 1),
        _ => None,
    }
}

/// The lines of a patch without its headers, numbered as after the change. In each hunk, the first changed
/// line number opens the file at the current position of that line. The first position is returned. If the
/// file name is displayed (`named`), it is linked instead of the first line number.
fn hunks<'a>(
    page: &mut Page,
    a: &Agent,
    lines: impl Iterator<Item = &'a str>,
    file: Option<&str>,
    named: bool,
    w: usize,
) -> Option<usize> {
    const NO: usize = 5;
    // The number of the next line, and whether the link to the file is still to be added.
    let (mut n, mut first, mut to_come) = (0, true, false);
    let there = file.and_then(crate::code::read);
    let mut top = None;
    for l in lines {
        // `@@ -12,7 +12,8 @@`
        if let Some(from) = l
            .strip_prefix("@@ -")
            .and_then(|l| l.split('+').nth(1)?.split([',', ' ']).next()?.parse().ok())
        {
            if !std::mem::take(&mut first) {
                put(page, vec![vec![p(S::Dim, format!("{:>NO$}", "⋮"))]]);
            }
            (n, to_come) = (from, false);
            continue;
        }
        let (style, text) = (diff_style("edited", l), crate::text::clean(l));
        to_come |= l.starts_with(['+', '-']);
        let is_now = n > 0 && l.starts_with(['+', ' ']);
        let no = if is_now { n.to_string() } else { String::new() };
        let mut rows =
            wrap_row(&vec![p(style, text.clone())], w.saturating_sub(NO + 1)).into_iter();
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
        opens_file(page, a, row, file.filter(|_| more), line.unwrap_or(1));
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
pub fn diff(a: &Agent, diff: &Diff, undone: bool, w: usize) -> Page {
    /// A file in a patch: its name, the type of change, and its lines.
    type File<'a> = (String, &'static str, Vec<&'a str>);
    let mut files: Vec<File> = Vec::new();
    // The remaining number of lines of the old and the new file. A new file header can start only after
    // these.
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
        put(&mut page, prose(&format!("for “{asked}”"), S::Dim, 0, w));
    }
    // After an undo, the statements about the changes no longer apply.
    let since = ["undone since".to_string()];
    for l in if undone { &since[..] } else { &diff.about } {
        put(&mut page, prose(l, S::Plain, 0, w));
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
        let top = hunks(&mut page, a, lines.iter().copied(), there, true, w);
        let below = page.split_off(head + 1);
        page.pop();
        opens_file(&mut page, a, row, there, top.unwrap_or(1));
        page.extend(below);
    }
    page
}

/// The usage of all threads, by day, model and provider.
pub fn costs(all: &Costs, w: usize) -> Page {
    let mut page = Page::new();
    let day = |r: &CostRow| r.day.clone().unwrap_or("undated".into());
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
    let wide = |i: usize| table.iter().map(|r| width(&r[i])).max().unwrap_or(0);
    let columns = [10, wide(1), wide(2), wide(3), 7, 5];
    let narrow = columns.iter().sum::<usize>() + 2 * (columns.len() - 1) > w;
    if narrow {
        // Each row is split into two.
        let entry = |page: &mut Page, name: &str, style: S, through: Option<&str>, s: &Sum| {
            let settled = s.settled.clone().unwrap_or_default();
            put(
                page,
                spread(
                    vec![p(style, crate::text::clean(name))],
                    vec![p(style, settled)],
                    w,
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
            put(page, prose(&crate::text::clean(&more), S::Dim, 4, w));
        };
        let mut last = None;
        for r in &all.rows {
            if last.replace(day(r)) != Some(day(r)) {
                put(
                    &mut page,
                    vec![vec![p(S::Bold, crate::text::clean(&day(r)))]],
                );
            }
            entry(
                &mut page,
                &format!("  {}", r.model),
                S::Plain,
                Some(&r.through),
                &r.sum,
            );
        }
        entry(&mut page, "total", S::Bold, None, &all.total);
    } else {
        for (i, r) in table.iter().enumerate() {
            let pad = |i: usize| " ".repeat(columns[i].saturating_sub(width(&r[i])));
            let left = (0..3).map(|i| format!("{}{}  ", r[i], pad(i)));
            let right = (3..6)
                .map(|i| format!("{}{}", pad(i), r[i]))
                .collect::<Vec<_>>()
                .join("  ");
            let style = if i == 0 || i == table.len() - 1 {
                S::Bold
            } else {
                S::Plain
            };
            put(
                &mut page,
                wrap_row(&vec![p(style, left.collect::<String>() + &right)], w),
            );
        }
    }
    if !all.missing.is_empty() {
        gap(&mut page);
    }
    for what in &all.missing {
        put(&mut page, prose(&crate::text::clean(what), S::Plain, 0, w));
    }
    gap(&mut page);
    let what = "THROUGH is the provider. SETTLED is the cost reported by providers. UNKNOWN is the number of requests without a reported cost. PLAN is the number of requests on your subscription. /cost NAME shows one thread.";
    let brief = "The amounts were reported by providers. Unknown is the number of requests without a reported cost. /cost NAME shows one thread.";
    let what = if narrow { brief } else { what };
    put(&mut page, prose(what, S::Dim, 0, w));
    page
}

/// The usage of all threads by period and by model. A figure that no provider reported is shown as unavailable.
pub fn stats(all: &Stats, m: &Model, w: usize) -> Page {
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
            let cells = rows.iter().map(|(_, cell)| width(&cell(u)));
            cells.max().unwrap_or(0).max(width(name))
        };
        shown.iter().map(|p| of(p)).collect::<Vec<_>>()
    };
    const LABEL: usize = 17;
    let mut shown: Vec<&(String, Usage)> = all.periods.iter().collect();
    let mut columns = fits(&shown);
    let hidden = LABEL + columns.iter().map(|c| c + 2).sum::<usize>() > w && shown.len() > 2;
    if hidden {
        shown = vec![shown[0], shown[shown.len() - 1]];
        columns = fits(&shown);
    }
    let mut put_row = |label: &str, style: S, cells: Vec<String>| {
        let mut row = vec![p(S::Dim, pad(label, LABEL))];
        for (cell, wide) in cells.iter().zip(&columns) {
            let cell = crate::text::clean(cell);
            let space = " ".repeat(2 + wide.saturating_sub(width(&cell)));
            row.push(p(style, space + &cell));
        }
        put(&mut page, wrap_row(&row, w));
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
        let left = vec![p(S::Plain, format!("  {}", crate::text::clean(model)))];
        let right = vec![p(S::Plain, plural(u.requests as usize, "request"))];
        put(&mut page, spread(left, right, w));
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
        put(&mut page, prose(&more.join(" · "), S::Dim, 4, w));
    }

    let mut facts: Vec<(&str, String, Option<&str>)> = Vec::new();
    if let Some((day, n)) = &all.busiest_day {
        let n = plural(*n as usize, "request");
        facts.push(("busiest day", format!("{day}, {n}"), None));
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
        let rows = labelled(label, &crate::text::clean(&what), S::Plain, w);
        match thread.and_then(|name| m.agents.iter().find(|a| a.name == name)) {
            Some(a) => link(&mut page, rows, Target::Talk(a.who.clone())),
            None => put(&mut page, rows),
        }
    }

    gap(&mut page);
    for what in &all.missing {
        put(&mut page, prose(&crate::text::clean(what), S::Plain, 0, w));
    }
    let mut notes = Vec::new();
    if hidden {
        notes.push("A wider window also shows 7 and 30 days.".to_string());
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
    put(&mut page, prose(&notes.join(" "), S::Dim, 0, w));
    page
}

fn work_time(ms: Ms) -> String {
    match ms / 1000 {
        s @ 0..=59 => format!("{s} s"),
        s @ 60..=3599 => format!("{} min", s / 60),
        s => format!("{} h {} min", s / 3600, s % 3600 / 60),
    }
}

/// The narrowest window in which the page of a role has two columns.
const ROLE_COLUMNS: usize = 100;

/// The settings of a role and, for the selected one, its explanation. In a narrow window, the explanation is
/// displayed above the hint line instead: see `explain_setting`.
pub fn role(
    name: &str,
    role: &crate::event::RolePage,
    selected: Option<&Target>,
    w: usize,
) -> Page {
    let two = w >= ROLE_COLUMNS;
    let whole = w;
    let w = if two { w / 2 - 2 } else { w };
    let mut page = Page::new();
    let kind = match (role.project, role.is_user_role) {
        (true, _) => "defined in this project",
        (_, true) => "your role",
        _ => "built in",
    };
    put(
        &mut page,
        vec![vec![
            p(S::Bold, format!("Role {name}")),
            p(S::Dim, format!("  {kind}")),
        ]],
    );
    for about in role_facts(role, "for") {
        put(&mut page, prose(&about, S::Plain, 2, w));
    }
    let mut group = "";
    for s in &role.settings {
        if s.group != group {
            gap(&mut page);
            group = &s.group;
            put(&mut page, vec![vec![p(S::Bold, format!("  {group}"))]]);
        }
        const L: usize = 20;
        let rows = if w < 46 {
            let mut rows = vec![vec![p(S::Plain, "  "), p(S::Plain, s.label.clone())]];
            rows.extend(prose(&clean(&s.current_value), S::Dim, 4, w));
            rows
        } else {
            let mut rows = prose(&clean(&s.current_value), S::Plain, 2 + L, w);
            if let Some(first) = rows.first_mut() {
                let text = first.split_off(1);
                *first = vec![p(S::Plain, "  "), p(S::Plain, s.label.clone())];
                first.push(p(S::Plain, " ".repeat(L.saturating_sub(width(&s.label)))));
                first.extend(text);
            }
            rows
        };
        if role.project {
            put(&mut page, rows)
        } else {
            link(&mut page, rows, Target::Set(s.key.clone()))
        }
    }
    if role.settings.is_empty() {
        for (what, is) in &role.facts {
            put(&mut page, labelled(what, &clean(is), S::Plain, w));
        }
    }
    if !role.project && !role.settings.is_empty() {
        gap(&mut page);
        put(&mut page, vec![vec![p(S::Bold, "  Files of this role")]]);
        for (label, file) in [
            ("Edit prompt", RoleFile::Prompt),
            ("Edit JSON", RoleFile::Settings),
        ] {
            let row = vec![p(S::Plain, "  "), p(S::Plain, format!("{label:20}"))];
            link(&mut page, vec![row], Target::Edit(file));
        }
    }
    if !two {
        gap(&mut page);
        put(&mut page, role_prompt(role, w));
        gap(&mut page);
        put(&mut page, role_details(role, w));
        return page;
    }
    let right = match selected {
        Some(Target::Set(key)) => role
            .settings
            .iter()
            .find(|s| s.key == *key)
            .map_or(Vec::new(), |s| setting_details(s, w)),
        Some(Target::Edit(RoleFile::Prompt)) => role_prompt(role, w),
        Some(Target::Edit(RoleFile::Settings)) => role_details(role, w),
        _ => [
            role_prompt(role, w),
            vec![Row::new()],
            role_details(role, w),
        ]
        .concat(),
    };
    // The explanation is next to the settings, separated by a line.
    let at = whole / 2 + 1;
    page.resize(page.len().max(right.len() + 2), Line::default());
    let mut right = right.into_iter();
    for l in page.iter_mut().skip(2) {
        let space = at.saturating_sub(row_width(&l.row));
        l.row.push(p(S::Plain, " ".repeat(space)));
        l.row.push(p(S::Dim, "│"));
        l.row.extend(right.next().unwrap_or_default());
    }
    page
}

fn role_facts(role: &crate::event::RolePage, what: &str) -> Vec<String> {
    role.facts
        .iter()
        .filter(|f| f.0 == what)
        .map(|f| clean(&f.1))
        .collect()
}

/// The purpose of a setting, its possible values and the effect of a reset.
fn setting_details(s: &crate::event::Setting, w: usize) -> Vec<Row> {
    let mut out = vec![vec![p(S::Bold, format!("  {}", s.label))]];
    out.extend(prose(&s.description, S::Plain, 2, w));
    out.push(Row::new());
    for c in &s.choices {
        let mark = match (s.many, c.on) {
            (true, true) => "[x]",
            (true, false) => "[ ]",
            (false, true) => "(•)",
            (false, false) => "( )",
        };
        let style = if c.on { S::Bold } else { S::Plain };
        out.push(vec![p(style, format!("  {mark} {}", clean(&c.value)))]);
        if !c.description.is_empty() {
            out.extend(prose(&clean(&c.description), S::Dim, 6, w));
        }
    }
    out.push(Row::new());
    let reset = match &s.reset {
        Some(r) => format!("r resets it to: {}", clean(&r.value)),
        None => "This is the default value.".into(),
    };
    out.extend(prose(&reset, S::Dim, 2, w));
    out
}

/// The explanation of the selected entry of a role in a window with one column.
pub fn explain_setting(
    role: &crate::event::RolePage,
    selected: Option<&Target>,
    w: usize,
) -> Vec<Row> {
    let Some(Target::Set(key)) = selected.filter(|_| w < ROLE_COLUMNS) else {
        return Vec::new();
    };
    let s = role.settings.iter().find(|s| s.key == *key);
    s.map_or(Vec::new(), |s| prose(&s.description, S::Plain, 2, w))
}

fn role_prompt(role: &crate::event::RolePage, w: usize) -> Vec<Row> {
    if role.prompt.is_empty() {
        return vec![vec![p(S::Bold, "  This role has no prompt")]];
    }
    let mut out = vec![vec![p(S::Bold, "  Prompt")]];
    out.extend(prose(&clean(&role.prompt), S::Plain, 2, w));
    out
}

fn role_details(role: &crate::event::RolePage, w: usize) -> Vec<Row> {
    let mut out = vec![vec![p(S::Bold, "  Details")]];
    let mut known = |what: &str, all: Vec<String>| {
        for (i, is) in all.iter().enumerate() {
            out.extend(labelled(if i == 0 { what } else { "" }, is, S::Dim, w));
        }
    };
    known("models", role_facts(role, "model"));
    known("commands", role_facts(role, "commands"));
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

pub fn cost_page(m: &Model, a: &Agent, w: usize) -> Page {
    let s = m.total(&a.who);
    let mut page = Page::new();
    put(
        &mut page,
        vec![vec![p(S::Bold, format!("Usage of {}", a.name))]],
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
    let mut say = |label: &str, text: String| put(&mut page, labelled(label, &text, S::Plain, w));
    say(
        "Settled",
        if s.settled_n > 0 {
            format!(
                "{} for {}, as reported by the provider",
                exact(s.settled.saturating_sub(s.in_original)),
                plural(s.settled_n as usize, "request")
            )
        } else {
            "nothing".into()
        },
    );
    if s.in_original > 0 {
        let what = "for requests of the original that this copy doesn't contain. This cost counts towards the spending threshold of both";
        say("Original", format!("{} {what}", exact(s.in_original)));
    }
    if s.open > 0 {
        let paid = if s.owed > 0 {
            ". Their cost is known once a response has been received"
        } else {
            ""
        };
        say(
            "In progress",
            format!("{}{paid}", plural(s.open as usize, "request")),
        );
    }
    say(
        "Unknown",
        if s.unknown > 0 {
            format!(
                "{}. No cost was reported, so the actual total may be higher than the settled amount",
                plural(s.unknown as usize, "request")
            )
        } else {
            "none".into()
        },
    );
    if s.searches > 0 {
        say(
            "Searches",
            format!(
                "{}. The service doesn't report a cost. According to your settings, it is about {}, which is included only in the estimate",
                searches(s.searches),
                money(s.searched)
            ),
        );
    }
    // If all costs are settled, an estimate isn't necessary.
    if s.unknown + s.searches > 0 {
        say("Estimate", match s.estimate() {
            Some(e) => format!("~{}: the settled cost, plus the highest settled cost for each unknown one and the price of searches according to your settings. Skein compares this with the spending threshold. It is not an upper bound", money(e)),
            None => "not available, because there is no settled cost yet".into(),
        });
    }
    if s.plan > 0 {
        say(
            "Subscription",
            format!(
                "{}, not metered. The subscription usage is unknown",
                plural(s.plan as usize, "request")
            ),
        );
    }
    let (mut theirs, sent) = (Spend::default(), m.subagents(&a.who));
    sent.iter().for_each(|x| theirs.add(&x.spend));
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
        format!("{} tokens in · {} out", some(s.tin), some(s.tout)),
    );
    if s.cached.reported > 0 {
        let whole = s.tin.missing + s.cached.missing == 0 && s.tin.sum > 0;
        let part = if whole {
            format!(", {}% of the input", s.cached.sum * 100 / s.tin.sum)
        } else {
            String::new()
        };
        let written = if s.written.reported > 0 {
            format!(" · {} written", some(s.written))
        } else {
            String::new()
        };
        let rest = s
            .tin
            .sum
            .checked_sub(s.cached.sum + s.written.sum)
            .filter(|_| whole && s.written.missing == 0);
        let rest = rest.map_or(String::new(), |n| format!(" · {} neither", count(n)));
        say(
            "Cache",
            format!(
                "{} tokens read{part}{written}{rest}, as counted by the provider",
                some(s.cached)
            ),
        );
    }
    if let Some((c, limit)) = a.context {
        // The counted and the estimated part are listed separately.
        say(
            "Context",
            c.words(limit).trim_start_matches("context ").into(),
        );
    }
    if let Some(all) = commands(m, a) {
        say("Commands", all);
    }
    say("Energy", "not measured".into());
    page
}

/// The resource usage of all commands of a thread and its subagents. Rejected commands aren't included.
fn commands(m: &Model, a: &Agent) -> Option<String> {
    let (mut n, mut unknown, mut cpu, mut peak) = (0, 0, 0, None);
    for (_, e) in m
        .subagents(&a.who)
        .into_iter()
        .chain([a])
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

/// Place rows next to others, starting at column `at`.
pub fn columns(left: Vec<Row>, right: Vec<Row>, at: usize) -> Vec<Row> {
    let n = left.len().max(right.len());
    let (mut left, mut right) = (left.into_iter(), right.into_iter());
    let row = |_| {
        let mut row = left.next().unwrap_or_default();
        if let Some(more) = right.next().filter(|r| !r.is_empty()) {
            row.push(p(S::Plain, " ".repeat(at.saturating_sub(row_width(&row)))));
            row.extend(more);
        }
        row
    };
    (0..n).map(row).collect()
}

/// `steers`: whether messages can be sent while a thread is working, and subagents and questions are supported.
/// `here`: the keys and commands relevant to the current page, which are listed first.
pub fn help(verbs: &[&crate::Verb], here: &[&str], steers: bool, w: usize) -> Page {
    // Keys and commands side by side, if there is enough space.
    let two = w >= WIDE;
    let w = if two { (w - 4) / 2 } else { w };
    let mut page = Page::new();
    let first = "In a conversation, you type messages. On a page, letters are keys, as in a pager. The bottom row describes what Enter does.";
    let mut rows = wrap_row(&vec![p(S::Bold, first)], w);
    rows.push(Row::new());
    let (mut near, mut rest) = (Vec::new(), Vec::new());
    // The description of a key, and the alternative if messages can't be sent while a thread is working.
    type Keys = &'static [(&'static str, &'static str, &'static str)];
    let talk: Keys = &[
        ("Enter", "the action described below the input line. Twice while a thread is working: stop the current step and read your message now", "the action described below the input line"),
        ("↑ ↓", "navigate the input history. Ctrl-R searches it", "="),
        ("→", "on an empty line: select references in the last answer or, while subagents are working, a subagent", "on an empty line: select references in the last answer"),
        ("←", "on an empty line: go back, and finally to the list. Alt-→ goes forward again", "="),
        ("PageUp", "the whole thread, starting at its end. Ctrl-T lists its turns by your messages", "="),
        ("Tab", "send the message after the current work is done. Completes a /command, a path, or a file name after @", "completes a /command, a path, or a file name after @"),
        ("Ctrl-C", "clears the line. On an empty line, it offers to stop the work or, if there is none, to quit. Press it again to confirm", "clears the line. Twice on an empty line: quit"),
        ("Ctrl-D", "on an empty line: quit. Work continues", "on an empty line: quit"),
        ("Ctrl-J", "insert a line break", "="),
        ("Ctrl-O", "the complete output of the last command", "="),
        ("Alt-← →", "move by words. Ctrl-A, E, W, U, K and Y work as in a shell", "="),
    ];
    let page_keys: Keys = &[
        ("j k  ↑ ↓", "select or, if there is nothing to select, scroll", "="),
        ("l  → Enter", "open the selection. In a source file, → shows where the line was mentioned", "="),
        ("q  Esc h ←", "go back. Alt-→ goes forward again. In the list, q quits Skein, and Esc returns to the previous conversation", "="),
        ("Space b", "page down and up. d and u move by half a page, g and G to the beginning and end", "="),
        ("/", "search this page or, in the list, everything", "="),
        ("n N", "next and previous match", "="),
        ("n i", "in the list: a new thread", "="),
        ("i", "write a message about the selection. Esc returns to the page", "="),
        (":", "a command", "="),
        ("r", "on the page of a role: reset the selected setting", "="),
        ("e", "open the file or role in your editor, $VISUAL or $EDITOR", "="),
        ("v", "mark lines of a file to ask about them", "="),
        ("│ ┊", "next to a source line: it was mentioned in this thread. Dashed: only the line number matches, and it may be a different line", "="),
    ];
    let everywhere: Keys = &[
        (
            "Ctrl-F",
            "search everything: messages, subagents, files, lines of the open file",
            "=",
        ),
        (
            "Ctrl-N",
            "go to a thread that needs your attention, or that ended after you left it",
            "go to a thread that ended after you left it",
        ),
        (
            "Ctrl-G",
            "open your editor, also for the message you are writing",
            "=",
        ),
        (
            "Ctrl-L",
            "",
            "refresh the list. The open thread is updated automatically",
        ),
    ];
    let menus: Keys = &[
        (
            "type",
            "filter the list. ↑ ↓ select, Enter confirms, Esc closes without changes",
            "=",
        ),
        ("Tab", "in /model: keeps a favorite", "="),
    ];
    for (head, keys) in [
        ("In a conversation", talk),
        ("On a page", page_keys),
        ("In a menu", menus),
        ("Everywhere", everywhere),
    ] {
        let mut under = Vec::new();
        for (k, t, without) in keys {
            let t = if steers || *without == "=" {
                t
            } else {
                without
            };
            if !t.is_empty() {
                let is_near = here.contains(k) && head != "In a menu";
                if is_near { &mut near } else { &mut under }.extend(labelled(k, t, S::Plain, w));
            }
        }
        if !under.is_empty() {
            rest.push(vec![p(S::Bold, head)]);
            rest.append(&mut under);
            rest.push(Row::new());
        }
    }
    let mut commands = Vec::new();
    for v in verbs {
        if here.contains(&v.name) {
            &mut near
        } else {
            &mut commands
        }
        .extend(labelled(
            &format!("/{} {}", v.name, v.args),
            v.does,
            S::Plain,
            w,
        ));
    }
    if !near.is_empty() {
        rows.push(vec![p(S::Bold, "Here")]);
        rows.append(&mut near);
        rows.push(Row::new());
    }
    commands.insert(0, vec![p(S::Bold, "Commands")]);
    if two {
        rows.extend(columns(rest, commands, w + 4));
    } else {
        rows.append(&mut rest);
        rows.append(&mut commands);
    }
    rows.push(Row::new());
    rows.push(vec![p(
        S::Dim,
        "The commands for threads are also available in the shell. See skein(1).",
    )]);
    rows.push(Row::new());
    rows.push(vec![p(S::Bold, "Marks")]);
    let marks: Vec<String> = [
        State::Working,
        State::Finished,
        State::NeedsYou,
        State::Failed,
        State::Damaged,
        State::Unknown,
        State::Silent,
        State::Stopped,
    ]
    .iter()
    .map(|s| format!("{} {}", s.mark(), s.word()))
    .collect();
    rows.extend(prose(&marks.join("   "), S::Plain, 2, w));
    put(&mut page, rows);
    page
}

// ---- references ----

/// A reference and its current status.
#[derive(Clone, Debug)]
pub struct Cite {
    pub line: usize,
    pub end: usize,
    pub status: CitationStatus,
    /// The lines that had been shown to the model when the reference was written, by their numbers at that
    /// time. `status` applies only to these.
    pub seen: Vec<usize>,
    /// The number of lines that had not been shown, and of those for which this can't be determined. Applies
    /// only to references written by a model.
    pub unseen: usize,
    pub maybe_shown: usize,
    /// When the lines were last shown.
    pub when: Option<Ms>,
}

/// The entry before which a line must have been shown.
fn until(a: &Agent, by: usize) -> usize {
    match a.entries.get(by) {
        // The user can refer to lines that the model reads afterwards.
        Some((_, Entry::You { .. })) => a
            .turns()
            .into_iter()
            .find(|&t| t > by)
            .unwrap_or(a.entries.len()),
        Some((_, Entry::Tool { .. })) => by + 1,
        _ => by,
    }
}

pub fn cite(a: &Agent, path: &str, line: usize, end: usize, by: usize) -> Cite {
    let line = line.min(crate::cited::MAX_LINE_NUMBER);
    let end = end.clamp(line, crate::cited::MAX_LINE_NUMBER);
    let (around, last) = a.evidence().before(path, line, end, until(a, by));
    let seen: Vec<usize> = around.range(line..=end).map(|x| *x.0).collect();
    let stands = match crate::code::read(path) {
        _ if seen.is_empty() => CitationStatus::Unseen,
        Some(now) => match follow(&around, line, end, &now) {
            // The lines were read again later, and their content at that time is unknown.
            CitationStatus::Changed
                if last
                    .is_some_and(|l| a.evidence().reread(path, (line, end), l, until(a, by))) =>
            {
                CitationStatus::Unsure
            }
            stands => stands,
        },
        None if crate::code::missing(path) => CitationStatus::Absent,
        None => CitationStatus::Closed,
    };
    let claim = matches!(a.entries.get(by), Some((_, Entry::Prose(_))));
    let missing = if claim || seen.is_empty() {
        (end + 1).saturating_sub(line).saturating_sub(seen.len())
    } else {
        0
    };
    let vague = a
        .evidence()
        .possibly_shown(path, (line, end), &seen, missing, until(a, by));
    let when = last.filter(|_| a.timed).map(|i| a.entries[i].0);
    Cite {
        line,
        end,
        status: stands,
        seen,
        unseen: missing - vague,
        maybe_shown: vague,
        when,
    }
}

impl Cite {
    /// The current position of the lines, first and last.
    pub fn now(&self) -> Option<(usize, usize)> {
        let CitationStatus::Here(by) = self.status else {
            return None;
        };
        Some((
            self.seen.first()?.checked_add_signed(by)?,
            self.seen.last()?.checked_add_signed(by)?,
        ))
    }

    fn whole(&self) -> bool {
        self.seen.len() == (self.end + 1).saturating_sub(self.line)
    }

    /// `None` if the reference doesn't include the current line `no`. Otherwise, whether that line was shown
    /// to the model and is unchanged.
    fn refers_to_line(&self, no: usize) -> Option<bool> {
        let then = match self.status {
            CitationStatus::Here(by) => no.checked_add_signed(-by)?,
            CitationStatus::Unsure | CitationStatus::Unseen => no,
            CitationStatus::Changed | CitationStatus::Absent | CitationStatus::Closed => {
                return None
            }
        };
        (self.line..=self.end).contains(&then).then(|| {
            matches!(self.status, CitationStatus::Here(_)) && self.seen.binary_search(&then).is_ok()
        })
    }
}

fn at_lines(line: usize, end: usize) -> String {
    if end > line {
        format!("lines {line}-{end}")
    } else {
        format!("line {line}")
    }
}

/// The status of a reference as text. Empty if the lines were shown completely and are unchanged.
pub fn cite_words(c: &Cite, now: Ms) -> Vec<String> {
    let (it, was) = (
        at_lines(c.line, c.end),
        c.when.map_or("when the model read it".into(), |t| {
            format!("at {}", clock(t, now))
        }),
    );
    let mut out = Vec::new();
    match c.status {
        CitationStatus::Here(0) => {}
        CitationStatus::Here(_) => {
            let (from, to) = c.now().unwrap_or((c.line, c.end));
            out.push(if c.whole() { format!("This was {it} {was}. The same text is now at {}.", at_lines(from, to)) } else { format!("The part of {it} shown to the model is now at {}.", at_lines(from, to)) });
        }
        CitationStatus::Changed => out.push(format!("The text at {it} {was} is no longer in this file.")),
        CitationStatus::Unsure => out.push(format!("It is unclear whether this is still the text of {it}. Only the line number matches.")),
        CitationStatus::Unseen if c.maybe_shown > 0 => out.push(format!("The output in this thread may or may not show {it}, so this is not verified. Only the line number matches.")),
        CitationStatus::Unseen => out.push(format!("No output in this thread shows {it}, so this is not verified. Only the line number matches.")),
        CitationStatus::Absent => out.push("The file was not found, so it can't be compared.".into()),
        CitationStatus::Closed => out.push("Skein doesn't open this file, so it can't determine whether it has changed.".into()),
    }
    if c.status != CitationStatus::Unseen {
        let all = c.end - c.line + 1;
        if c.unseen > 0 {
            out.push(format!(
                "{} of these {all} lines {} never shown to the model.",
                c.unseen,
                if c.unseen == 1 { "was" } else { "were" }
            ));
        }
        if c.maybe_shown > 0 {
            out.push(format!(
                "It is unclear whether {} of these {all} lines were shown to the model.",
                c.maybe_shown
            ));
        }
    }
    out
}

pub fn cite_rows(c: &Cite, now: Ms, w: usize) -> Vec<Row> {
    let style = if matches!(c.status, CitationStatus::Here(_)) && c.unseen + c.maybe_shown == 0 {
        S::Dim
    } else {
        S::Bold
    };
    cite_words(c, now)
        .iter()
        .flat_map(|t| prose(t, style, 2, w))
        .collect()
}

/// The effect of pressing Enter on a reference.
pub fn describe_reference(
    a: Option<&Agent>,
    path: &str,
    line: usize,
    end: usize,
    by: Option<usize>,
) -> String {
    let c = a.zip(by).map(|(a, by)| cite(a, path, line, end, by));
    match c {
        Some(Cite {
            status: CitationStatus::Changed | CitationStatus::Absent | CitationStatus::Closed,
            ..
        }) => {
            format!("Enter shows {path}:{line} as sent to the model")
        }
        Some(_) if crate::code::read(path).is_none() => {
            format!("Enter shows details of {path}:{line}")
        }
        Some(c) => match (c.now(), c.seen.first()) {
            (Some((to, _)), Some(&from)) if to != from => {
                format!("Enter opens {path} at {to}, previously {from}")
            }
            (Some((to, _)), _) => format!("Enter opens {path} at {to}"),
            _ => format!("Enter opens {path} at {line}"),
        },
        None if line > 1 => format!("Enter opens {path} at {line}"),
        None => format!("Enter opens {path}"),
    }
}

/// All references of a conversation to a file, with their status.
fn named(a: &Agent, path: &str) -> Vec<(usize, Ref, Cite)> {
    let mut out = Vec::new();
    for (i, (_, e)) in a.entries.iter().enumerate() {
        let (Entry::Prose(t) | Entry::You { text: t, .. }) = e else {
            continue;
        };
        // Compare the last component, because the rest of the path can be written differently.
        if !t.contains(path.rsplit('/').next().unwrap_or(path)) {
            continue;
        }
        for r in crate::code::refs(t)
            .into_iter()
            .filter(|r| r.path == path && !r.file)
        {
            let c = cite(a, path, r.line, r.end, i);
            out.push((i, r, c));
        }
    }
    out
}

/// The references of a conversation, either all or only those that are outdated. Also returns whether all
/// were found.
pub fn refs_page(a: &Agent, now: Ms, w: usize, all: bool) -> (Page, bool) {
    refs_with(a, now, w, all, None)
}

/// The pages cited by answers, as they were read. `None`: the page doesn't exist.
pub type Pages = std::collections::HashMap<(String, String), Option<SearchableText>>;

fn refs_with(a: &Agent, now: Ms, w: usize, all: bool, pages: Option<&Pages>) -> (Page, bool) {
    let (mut page, mut sound, mut n) = (Page::new(), true, 0);
    let mut never: Vec<String> = Vec::new();
    for (i, (_, e)) in a.entries.iter().enumerate() {
        let Entry::Prose(t) = e else { continue };
        for r in crate::code::refs_in(t, |p| a.evidence().knows(p))
            .into_iter()
            .filter(|r| is_file(a, r))
        {
            let c = cite(a, &r.path, r.line, r.end, i);
            let holds =
                matches!(c.status, CitationStatus::Here(_)) && c.unseen + c.maybe_shown == 0;
            sound &= holds;
            n += 1;
            if holds && !all {
                continue;
            }
            let words = cite_words(&c, now);
            let lines = if r.end > r.line {
                format!("{}-{}", r.line, r.end)
            } else {
                r.line.to_string()
            };
            if c.status == CitationStatus::Unseen && !all {
                // Combined into one sentence, because the explanation is the same.
                never.push(format!("{}:{lines}", r.path));
                continue;
            }
            let row = vec![vec![p(S::Bold, format!("{}:{lines}", r.path))]];
            link(&mut page, row, Target::Code(r.path, r.line, r.end, Some(i)));
            put(
                &mut page,
                prose(
                    &if words.is_empty() {
                        "The text is unchanged.".into()
                    } else {
                        words.join(" ")
                    },
                    if holds { S::Dim } else { S::Plain },
                    2,
                    w,
                ),
            );
        }
    }
    n += pages_read(&mut page, a, w, all, pages);
    if !never.is_empty() {
        never.dedup();
        let words = format!(
            "These can't be verified, because no output in this thread is certain to show them: {}.",
            never.join(", ")
        );
        put(&mut page, prose(&words, S::Plain, 0, w));
    }
    if n == 0 && all {
        put(
            &mut page,
            vec![vec![p(
                S::Plain,
                "The answers contain no references to source lines or web pages.",
            )]],
        );
    } else if !sound && !a.timed {
        gap(&mut page);
        put(&mut page, prose("The directory of this thread was not recorded. Run this command in that directory, because files are compared by relative path.", S::Dim, 0, w));
    }
    (page, sound)
}

/// The page of references, with a margin for the selection.
pub fn refs_in_app(a: &Agent, now: Ms, w: usize, pages: Option<&Pages>) -> Page {
    let mut page = refs_with(a, now, w.saturating_sub(2), true, pages).0;
    for l in page.iter_mut().filter(|l| !l.row.is_empty()) {
        l.row.insert(0, p(S::Plain, "  "));
        l.links.iter_mut().for_each(|x| x.0 += 1);
    }
    page
}

/// The web pages related to a conversation: those cited in its answers, and those on which its subagents rely.
fn pages_read(page: &mut Page, a: &Agent, w: usize, all: bool, pages: Option<&Pages>) -> usize {
    let own = uses_web(a).then_some(a.who.as_str());
    let said: Vec<&String> = a
        .entries
        .iter()
        .filter_map(|(_, e)| {
            if let Entry::Prose(t) = e {
                Some(t)
            } else {
                None
            }
        })
        .collect();
    let mut named: Vec<Target> = said.iter().flat_map(|t| pages_in(t, a, own)).collect();
    let (mut wrong, mut loose) = (Vec::new(), Vec::new());
    let is = |t: &Target, who: &str, file: &str| matches!(t, Target::Page(w, f, ..) if w == who && f == file);
    let mut found = Vec::new();
    for s in steps_of(a) {
        for (file, url) in &s.sources {
            let who = format!("{}/{}", a.who, s.name);
            let by = if named.iter().any(|t| is(t, &who, file)) {
                ""
            } else {
                ", but no answer cites it"
            };
            named.retain(|t| !is(t, &who, file));
            let what = if url.is_empty() {
                format!("{file} of {}", s.name)
            } else {
                url.clone()
            };
            let words = match url.is_empty() {
                true => format!("A search result of {}, not a page that was opened.", s.name),
                false => format!("Read by {} as {file}{by}.", s.name),
            };
            found.push((what, words, Target::Page(who, file.clone(), 0, 0)));
        }
    }
    for t in named {
        if let Target::Page(_, file, line, end) = &t {
            let lines = if end > line {
                format!("{line}-{end}")
            } else {
                line.to_string()
            };
            let (what, words) = match line {
                0 => (file.clone(), "It was read."),
                _ => (
                    format!("{file}:{lines}"),
                    "It was read and contains that line.",
                ),
            };
            let page = pages.and_then(|p| p.get(&(a.who.clone(), file.clone())));
            match page.map(|t| t.as_ref().map(|t| t.ends.len())) {
                None => found.push((what, "Not checked.".into(), t)),
                Some(None) if file.starts_with('s') => {
                    wrong.push(format!("{file}: there is no such search."))
                }
                Some(None) => wrong.push(format!("{file}: there is no such page.")),
                Some(Some(n)) if *end.max(line) > n => wrong.push(format!(
                    "{file}:{lines}: the last line of that page is {n}."
                )),
                Some(_) => found.push((what, words.into(), t)),
            }
        }
    }
    found.dedup_by(|a, b| a.2 == b.2);
    // If subagents used the web, report addresses that none of them cited.
    if steps_of(a).any(|s| !s.sources.is_empty() || !s.wrong.is_empty()) {
        for url in said
            .iter()
            .flat_map(|t| addresses(t))
            .flatten()
            .filter(|x| read_there(a, x).is_none())
        {
            loose.push(format!(
                "{}: not cited by any subagent as a page it read.",
                url.trim_end_matches(CLOSING)
            ));
        }
    }
    for t in pages.iter().flat_map(|p| said.iter().map(move |t| (t, p))) {
        check_quotes(t.0, a, own, t.1, &mut found);
    }
    let mut once = std::collections::HashSet::new();
    wrong.retain(|t| once.insert(t.clone()));
    loose.retain(|t| once.insert(t.clone()));
    let n = found.len() + wrong.len() + loose.len();
    for (what, words, to) in found.into_iter().filter(|_| all) {
        link(page, wrap_row(&vec![p(S::Bold, what)], w), to);
        put(page, prose(&words, S::Dim, 2, w));
    }
    for (name, t) in steps_of(a)
        .filter(|_| all)
        .flat_map(|s| s.wrong.iter().map(|t| (&s.name, t)))
    {
        put(page, prose(&format!("{name} names {t}."), S::Bad, 0, w));
    }
    for t in wrong.iter().filter(|_| all) {
        put(page, prose(t, S::Bad, 0, w));
    }
    // Such an address may still be valid, for example if it was provided by the user.
    for t in loose.iter().filter(|_| all) {
        put(page, prose(t, S::Plain, 0, w));
    }
    n
}

/// For quotations in an answer, find similar text on a page cited in the same paragraph. Whether the wording
/// is identical is left to the reader, for example `C` and `C++` or `[T]he` and `the`. A missing match isn't
/// reported.
fn check_quotes(
    t: &str,
    a: &Agent,
    own: Option<&str>,
    pages: &Pages,
    found: &mut [(String, String, Target)],
) {
    for t in t.split("\n\n") {
        let named: Vec<_> = pages_in(t, a, own)
            .into_iter()
            .filter_map(|x| {
                if let Target::Page(who, file, ..) = x {
                    Some((who, file))
                } else {
                    None
                }
            })
            .collect();
        for q in quotes(t) {
            let Some(((who, file), line)) = named
                .iter()
                .find_map(|n| Some((n, pages.get(n)?.as_ref()?.line_of(&q)?)))
            else {
                continue;
            };
            let its = |x: &&mut (String, String, Target)| matches!(&x.2, Target::Page(w, f, ..) if w == who && f == file);
            if let Some(x) = found
                .iter_mut()
                .find(its)
                .filter(|x| !x.1.contains(" quoted "))
            {
                x.1 += &format!(" Text similar to the quotation is at line {line}.");
            }
        }
    }
}

/// The references from entry `from` on whose text no longer exists in the file. Lines that only moved are
/// found automatically, and lines that were never shown are not evidence.
pub fn missing_references(a: &Agent, from: usize) -> Vec<String> {
    let mut named = Vec::new();
    for (i, (_, e)) in a.entries.iter().enumerate().skip(from) {
        let Entry::Prose(t) = e else { continue };
        for r in crate::code::refs_in(t, |p| a.evidence().knows(p))
            .into_iter()
            .filter(|r| is_file(a, r))
        {
            let place = format!("{}:{}", r.path, r.line);
            let stands = cite(a, &r.path, r.line, r.end, i).status;
            if matches!(stands, CitationStatus::Changed | CitationStatus::Absent)
                && !named.contains(&place)
            {
                named.push(place);
            }
        }
    }
    named
}

/// The lines as shown to the model, for use if the file no longer contains them.
pub fn lines_shown_to_model(
    a: &Agent,
    path: &str,
    line: usize,
    end: usize,
    by: usize,
    now: Ms,
    w: usize,
) -> Page {
    let c = cite(a, path, line, end, by);
    let (seen, _): (Seen, _) = a.evidence().before(path, line, end, until(a, by));
    let mut page = Page::new();
    put(
        &mut page,
        spread(
            vec![
                p(S::Plain, "  "),
                p(
                    S::Bold,
                    format!(
                        "{path}:{}",
                        if end > line {
                            format!("{line}-{end}")
                        } else {
                            line.to_string()
                        }
                    ),
                ),
            ],
            vec![p(S::Dim, "as sent to the model")],
            w,
        ),
    );
    put(&mut page, cite_rows(&c, now, w));
    if !a.timed && c.status == CitationStatus::Changed {
        put(
            &mut page,
            prose(
                "The directory of this thread was not recorded. This may be a different file with the same name.",
                S::Dim,
                2,
                w,
            ),
        );
    }
    gap(&mut page);
    if c.seen.is_empty() {
        return page;
    }
    let digits = seen.keys().last().map_or(1, |n| n.to_string().len());
    let mut last = None;
    for (n, t) in &seen {
        if last.is_some_and(|l| n - l > 1) {
            let (from, to) = (last.unwrap_or(0) + 1, n - 1);
            let vague =
                a.evidence()
                    .possibly_shown(path, (from, to), &[], to + 1 - from, until(a, by))
                    > 0;
            put(
                &mut page,
                vec![vec![p(
                    S::Dim,
                    format!(
                        "  {} not {}shown",
                        at_lines(from, to),
                        if vague { "all certainly " } else { "" }
                    ),
                )]],
            );
        }
        last = Some(*n);
        let bar = if (line..=end).contains(n) {
            p(S::Yarn(a.color), "│")
        } else {
            p(S::Plain, " ")
        };
        for (i, r) in wrap_row(&vec![(S::Plain, t.clone())], w.saturating_sub(digits + 6))
            .into_iter()
            .enumerate()
        {
            let num = if i == 0 {
                format!(" {n:>digits$}  ")
            } else {
                " ".repeat(digits + 5)
            };
            put(
                &mut page,
                vec![[vec![bar.clone(), p(S::Dim, num)], r].concat()],
            );
        }
    }
    page
}

/// Whether the thread used the web, so that file names in it refer to web pages.
fn uses_web(a: &Agent) -> bool {
    a.entries.iter().any(
        |(_, e)| matches!(e, Entry::Tool { verb, .. } if verb == "opened" || verb == "searched"),
    )
}

/// Whether a reference is to a local file and not to a web page.
fn is_file(a: &Agent, r: &Ref) -> bool {
    !r.file && !(is_page(&r.path) && uses_web(a))
}

/// An open web page, as it was read.
#[derive(Default)]
pub struct Read {
    what: Vec<String>,
    lines: Vec<String>,
    at: (usize, usize),
    /// The line contains text quoted in an answer.
    quoted: bool,
    yarn: u8,
}

impl Read {
    /// `near`: the thread and the answer that cited this page. If no line is specified, its quotations
    /// determine the position.
    pub fn of(what: &str, text: &str, at: (usize, usize), near: Option<(&Agent, String)>) -> Self {
        let lines: Vec<String> = text.lines().map(crate::text::clean).collect();
        let what = what
            .lines()
            .map(|l| l.trim().to_string())
            .filter(|l| !l.is_empty())
            .collect();
        let yarn = near.as_ref().map_or(0, |x| x.0.color);
        let quotes = near.map(|x| quotes(&x.1)).unwrap_or_default();
        let plain = SearchableText::of(if at.0 == 0 && !quotes.is_empty() {
            text
        } else {
            ""
        });
        let found = quotes.iter().find_map(|q| plain.line_of(q));
        match found {
            Some(n) => Self {
                what,
                lines,
                at: (n, n),
                quoted: true,
                yarn,
            },
            None => Self {
                what,
                lines,
                at,
                quoted: false,
                yarn,
            },
        }
    }
}

/// Normalize typographic differences.
fn even(t: &str) -> String {
    let t = t
        .replace(['“', '”'], "\"")
        .replace(['‘', '’'], "'")
        .to_lowercase();
    t.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The quotations in a text that are long enough to be found. An opening quotation mark precedes a word and a
/// closing one follows it, so the inch mark in `14" wide` is neither.
fn quotes(t: &str) -> Vec<String> {
    let mut out = Vec::new();
    for t in t.split("\n\n").map(even) {
        let mut open = None;
        for (i, _) in t.match_indices('"') {
            let (before, after) = (t[..i].chars().next_back(), t[i + 1..].chars().next());
            let opens = before.is_none_or(|c| c == ' ' || "([—*".contains(c))
                && after.is_some_and(|c| c != ' ');
            let closes =
                before.is_some_and(|c| c != ' ') && after.is_none_or(|c| !c.is_alphanumeric());
            if opens {
                open = Some(i + 1);
            } else if let Some(from) = open.take_if(|_| closes) {
                out.push(t[from..i].replace(". . .", "…").replace("...", "…"));
            }
        }
    }
    let letters = |q: &str| q.chars().filter(|c| c.is_alphanumeric()).count();
    out.retain(|q| {
        q.split('…')
            .any(|q| q.trim().chars().count() >= 20 && letters(q) >= 12)
    });
    out
}

/// The answer that cites a page: in the turn that begins at `turn` or, if there is none, the last one.
pub fn answer_citing_page(a: &Agent, turn: Option<usize>, who: &str, file: &str) -> Option<String> {
    let (from, to) = turn.map_or((0, a.entries.len()), |t| {
        (
            t,
            a.turns()
                .into_iter()
                .find(|&x| x > t)
                .unwrap_or(a.entries.len()),
        )
    });
    let own = uses_web(a).then_some(a.who.as_str());
    a.entries[from.min(to)..to].iter().rev().find_map(|(_, e)| {
        let Entry::Prose(t) = e else { return None };
        let is = |x: &Target| matches!(x, Target::Page(w, f, ..) if w == who && f == file);
        pages_in(t, a, own).iter().any(is).then(|| t.clone())
    })
}

/// The pages cited in the answers of a thread, as subagent and file name.
pub fn cited_pages(a: &Agent) -> Vec<(String, String)> {
    let own = uses_web(a).then_some(a.who.as_str());
    let said = a.entries.iter().filter_map(|(_, e)| {
        if let Entry::Prose(t) = e {
            Some(t)
        } else {
            None
        }
    });
    let mut out: Vec<_> = said
        .flat_map(|t| pages_in(t, a, own))
        .filter_map(|x| {
            if let Target::Page(who, file, ..) = x {
                Some((who, file))
            } else {
                None
            }
        })
        .collect();
    out.sort();
    out.dedup();
    out
}

/// Normalize a text for comparison: lowercase, single spaces, without link targets and formatting. All other
/// characters are kept, because they can change the meaning of a word or number.
fn bare(t: &str) -> String {
    let t = t.to_lowercase();
    let mut plain = String::new();
    for (i, part) in t.split("](").enumerate() {
        plain.push_str(if i == 0 {
            part
        } else {
            part.split_once(')').map_or(part, |x| x.1)
        });
    }
    // `⟦3⟧` is a link number added by Skein.
    let mut parts = plain.split('⟦');
    let mut text = parts.next().unwrap_or("").to_string();
    for part in parts {
        let rest = part
            .split_once('⟧')
            .filter(|x| x.0.bytes().all(|b| b.is_ascii_digit()));
        text.push_str(rest.map_or(part, |x| x.1));
    }
    let is = |c: Option<&char>, f: fn(&char) -> bool| c.is_some_and(f);
    let digit = |c: &char| c.is_ascii_digit();
    let word = |c: &char| c.is_alphanumeric();
    let mut all: Vec<char> = text
        .trim_start()
        .trim_start_matches(['>', '#', ' '])
        .chars()
        .collect();
    let beside = |all: &[char], i: usize| {
        (
            i.checked_sub(1).and_then(|i| all.get(i)).copied(),
            all.get(i + 1).copied(),
        )
    };
    let set = |i: usize| {
        let (before, after) = beside(&all, i);
        "*`\\".contains(all[i]) && !(is(before.as_ref(), digit) && is(after.as_ref(), digit))
    };
    all = (0..all.len())
        .filter(|&i| !set(i))
        .map(|i| all[i])
        .collect();
    let mut out = String::new();
    for (i, &c) in all.iter().enumerate() {
        let (before, after) = beside(&all, i);
        let (before, after) = (before.as_ref(), after.as_ref());
        if word(&c)
            || c == '_' && is(before, word) && is(after, word)
            || ".,:/".contains(c) && is(before, digit) && is(after, digit)
            || c == '.' && is(after, digit) && !is(before, word)
            || c == '#' && (is(before, word) || is(after, word))
        {
            out.push(c);
        } else if "-−–".contains(c)
            && is(after, |c| c.is_ascii_digit() || "$€£¥.".contains(*c))
            && !is(before, word)
        {
            out.push_str(" -");
        } else if c.is_whitespace()
            || c == '!' && !is(after, |c| *c == '=')
            || ".,:;/?'\"‘’“”„«»()[]{}|—–-−‐‑#_…•·".contains(c)
        {
            out.push(' ');
        } else {
            out.extend([' ', c, ' ']);
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// A page prepared for searching: its words, and the index of the last word of each line.
pub struct SearchableText {
    all: String,
    ends: Vec<usize>,
}

impl SearchableText {
    pub fn of(text: &str) -> Self {
        let mut b = Self {
            all: " ".into(),
            ends: Vec::new(),
        };
        for l in text.lines() {
            let words = bare(l);
            if !words.is_empty() {
                b.all += &words;
                b.all.push(' ');
            }
            b.ends.push(b.all.len());
        }
        b
    }

    /// The line at which a quotation starts, if all parts separated by `…` occur in order.
    fn line_of(&self, words: &str) -> Option<usize> {
        let (mut first, mut from) = (None, 0);
        for part in words.split('…').map(bare).filter(|p| !p.is_empty()) {
            let at = from + self.all[from..].find(&format!(" {part} "))? + 1;
            first = first.or(Some(at));
            from = at + part.len();
        }
        let first = first?;
        self.ends.iter().position(|&end| first < end).map(|i| i + 1)
    }
}

/// The page, and the row at which the cited lines start.
pub fn read_page(r: &Read, w: usize) -> (Page, usize) {
    let mut page = Page::new();
    for (i, t) in r.what.iter().enumerate() {
        put(
            &mut page,
            prose(t, if i == 0 { S::Bold } else { S::Dim }, 2, w),
        );
    }
    if r.at.0 > r.lines.len() {
        let t = format!(
            "There is no line {}. The last line is {}.",
            r.at.0,
            r.lines.len()
        );
        put(&mut page, prose(&t, S::Bad, 2, w));
    }
    if r.quoted {
        let t = format!("Text similar to the quotation is at line {}.", r.at.0);
        put(&mut page, prose(&t, S::Plain, 2, w));
    }
    gap(&mut page);
    let (digits, mut at) = (r.lines.len().max(1).to_string().len(), 0);
    for (i, t) in r.lines.iter().enumerate() {
        let is = (r.at.0..=r.at.1).contains(&(i + 1));
        if is && at == 0 {
            at = page.len();
        }
        let style = if is { S::Bold } else { S::Plain };
        for (k, row) in wrap_row(&vec![p(style, t)], w.saturating_sub(digits + 5))
            .into_iter()
            .enumerate()
        {
            let bar = if is {
                p(S::Yarn(r.yarn), "│")
            } else {
                p(S::Plain, " ")
            };
            let n = if k == 0 {
                format!(" {:>digits$}  ", i + 1)
            } else {
                " ".repeat(digits + 3)
            };
            put(
                &mut page,
                vec![[vec![p(S::Plain, " "), bar, p(S::Dim, n)], row].concat()],
            );
        }
    }
    (page, at)
}

pub fn opens_page(file: &str, line: usize) -> String {
    match (file.starts_with('s'), line) {
        (true, _) => "Enter shows the search results".into(),
        (_, 0) => "Enter opens the stored page".into(),
        (_, n) => format!("Enter opens line {n} of the stored page"),
    }
}

/// Whether this is a file name that a subagent uses for a page or search: `7.txt`, `s2.txt`.
fn is_page(file: &str) -> bool {
    let n = file
        .strip_suffix(".txt")
        .map(|n| n.strip_prefix('s').unwrap_or(n));
    n.is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
}

/// The addresses in a text, with any closing punctuation. An address within another one, as in a web archive,
/// isn't returned separately.
fn addresses(t: &str) -> Vec<Option<&str>> {
    let mut out: Vec<Option<&str>> = Vec::new();
    for (at, _) in t.match_indices("https://") {
        let begin = t[..at].rfind(char::is_whitespace).map_or(0, |n| n + 1);
        let end = t[at..]
            .find(char::is_whitespace)
            .map_or(t.len(), |n| at + n);
        let (before, said) = (&t[begin..at], &t[at..end]);
        // Display `[address](address)` only once.
        let linked = before.ends_with("](");
        if linked
            && out
                .last()
                .is_some_and(|x| x.is_some_and(|x| said.starts_with(&format!("{x})"))))
        {
            continue;
        }
        let alone = linked || before.chars().all(|c| "([{<\"'“‘*_`|—-".contains(c));
        out.push(alone.then(|| said.split("](").next().unwrap_or(said)));
    }
    out
}

/// The page for an address, if a subagent of this thread read exactly this address, and the address without
/// closing punctuation.
fn read_there<'t>(a: &Agent, mut said: &'t str) -> Option<(Target, &'t str)> {
    let read: Vec<_> = steps_of(a)
        .flat_map(|s| s.sources.iter().map(move |(f, url)| (&s.name, f, url)))
        .collect();
    loop {
        let is =
            |url: &str| !url.is_empty() && url.trim_end_matches('/') == said.trim_end_matches('/');
        if let Some((name, file, _)) = read.iter().rev().find(|x| is(x.2)) {
            return Some((
                Target::Page(format!("{}/{name}", a.who), file.to_string(), 0, 0),
                said,
            ));
        }
        said = said.strip_suffix(CLOSING)?;
    }
}

const CLOSING: fn(char) -> bool = |c| ".,:;!?)]>*_`'\"”’…".contains(c);

/// The pages cited in a text, by address or, if `own` read pages, by file name.
fn pages_in(t: &str, a: &Agent, own: Option<&str>) -> Vec<Target> {
    let there = addresses(t)
        .into_iter()
        .flatten()
        .filter_map(|said| read_there(a, said))
        .map(|x| x.0);
    own_pages(t, own)
        .into_iter()
        .map(|x| x.0)
        .chain(there)
        .collect()
}

fn own_pages(t: &str, own: Option<&str>) -> Vec<(Target, std::ops::Range<usize>)> {
    let Some(who) = own else { return Vec::new() };
    let named = crate::code::refs_at(t, is_page)
        .into_iter()
        .filter(|(r, _)| is_page(&r.path));
    let lines = |r: &Ref| if r.file { (0, 0) } else { (r.line, r.end) };
    named
        .map(|(r, at)| {
            (
                Target::Page(who.to_string(), r.path.clone(), lines(&r).0, lines(&r).1),
                at,
            )
        })
        .collect()
}

/// The addresses in an entry, matched to its rows. A row may contain only part of an address, which would be
/// a different one, so addresses are taken from the original text.
#[derive(Default)]
struct Named {
    all: Vec<(String, Option<Target>)>,
    /// In a table, the order may differ from that in the text.
    table: bool,
    next: usize,
}

impl Named {
    /// `shown`: the number of addresses that start in its rows. If it differs, no addresses are linked.
    fn of(a: &Agent, e: &Entry, shown: usize) -> Self {
        let (Entry::Prose(t) | Entry::You { text: t, .. }) = e else {
            return Self::default();
        };
        let all = addresses(t).into_iter().map(|said| {
            match said.map(|said| (said, read_there(a, said))) {
                Some((_, Some((to, url)))) => (url.to_string(), Some(to)),
                Some((said, None)) => (said.to_string(), None),
                None => (String::new(), None),
            }
        });
        let all: Vec<_> = all.collect();
        let table = t.lines().any(|l| l.trim_start().starts_with('|'));
        Self {
            all: if all.len() == shown { all } else { Vec::new() },
            table,
            next: 0,
        }
    }

    fn in_row(&mut self, t: &str) -> Vec<(Target, std::ops::Range<usize>)> {
        let mut out = Vec::new();
        for (from, _) in t.match_indices("https://") {
            let same = |url: &str| -> usize {
                t[from..]
                    .chars()
                    .zip(url.chars())
                    .take_while(|(x, y)| x == y)
                    .map(|x| x.0.len_utf8())
                    .sum()
            };
            // The address continues to its end or to the end of the row.
            let fits = |url: &str| {
                let n = same(url);
                let rest = &t[from + n..];
                let rest = &rest[..rest.find(char::is_whitespace).unwrap_or(rest.len())];
                if n == url.len() {
                    rest.chars().all(CLOSING)
                } else {
                    t[from + n..].trim().is_empty()
                }
            };
            let one = self.all.get(self.next).filter(|x| fits(&x.0));
            self.next += 1;
            let sure = !self.table
                || self
                    .all
                    .iter()
                    .filter(|x| fits(&x.0))
                    .all(|x| Some(&x.1) == one.map(|x| &x.1));
            if let Some((url, Some(to))) = one.filter(|_| sure) {
                out.push((to.clone(), from..from + same(url)));
            }
        }
        out
    }
}

/// Add links to references and numbered output in the rows of a page. A link can only display something, so
/// text written by a model can never trigger an action. `from`: the entry to which each row belongs.
fn link_references(page: &mut Page, a: &Agent, from: &[usize]) {
    let mut named: Vec<Target> = Vec::new();
    let mut link = |t: Target| {
        // Number identical references, so that they remain stable when others are added.
        let n = named.iter().filter(|x| **x == t).count();
        named.push(t.clone());
        Target::Link(n, Box::new(t))
    };
    // A changed file may not have been read before.
    let is_now = |e: &'_ Entry| match e {
        Entry::Tool { verb, arg, .. } if is_change(verb) && verb != "deleted" => Some(arg.clone()),
        _ => None,
    };
    let changed: std::collections::HashSet<String> =
        a.entries.iter().filter_map(|(_, e)| is_now(e)).collect();
    let refs_at =
        |t: &str| crate::code::refs_at(t, |p| changed.contains(p) || a.evidence().knows(p));
    let own = uses_web(a).then_some(a.who.as_str());
    // Consecutive file reads are combined in one row. Each name belongs to a separate step.
    let mut taken = std::collections::HashSet::new();
    let mut step = |by: usize, r: &Ref| {
        let own = |j: &usize| matches!(&a.entries[*j].1, Entry::Tool { arg, .. } if crate::code::refs_in(arg, |p| a.evidence().knows(p)).contains(r));
        let mut steps = (by..by + span(a, by)).filter(own);
        let j = steps
            .clone()
            .find(|j| !taken.contains(j))
            .or(steps.next())
            .unwrap_or(by);
        taken.insert(j);
        j
    };
    // A list of line numbers can continue in the next row: `a.rs:3-5,` followed by `9-12`.
    let mut open: Option<(String, usize)> = None;
    let mut shown = std::collections::HashMap::<usize, usize>::new();
    for (l, &by) in page.iter().zip(from) {
        *shown.entry(by).or_default() += l
            .row
            .iter()
            .map(|x| x.1.matches("https://").count())
            .sum::<usize>();
    }
    let mut web: std::collections::HashMap<usize, Named> = shown
        .into_iter()
        .filter(|x| x.1 > 0)
        .map(|(by, n)| (by, Named::of(a, &a.entries[by].1, n)))
        .collect();
    for (line, &by) in page.iter_mut().zip(from) {
        let mut out = Row::new();
        for (s, t) in std::mem::take(&mut line.row) {
            let mut done = 0;
            // The content of a change contains no references.
            let mut refs = if matches!(s, S::Good | S::Bad) {
                Vec::new()
            } else {
                refs_at(&t)
            };
            if !t.trim().is_empty() {
                if let Some((path, _)) = open.take().filter(|o| o.1 == by) {
                    let (start, first) = (t.len() - t.trim_start().len(), format!("{path}:1, "));
                    let more = refs_at(&format!("{first}{}", t.trim_start()));
                    let more = more.into_iter().skip(1).take_while(|(r, at)| {
                        r.path == path && !t[start + at.start - first.len()..].starts_with(&path)
                    });
                    refs.splice(
                        0..0,
                        more.map(|(r, at)| {
                            (
                                r,
                                at.start - first.len() + start..at.end - first.len() + start,
                            )
                        }),
                    );
                }
                open = refs
                    .last()
                    .filter(|(r, at)| !r.file && t[at.end..].trim_end() == ",")
                    .map(|(r, _)| (r.path.clone(), by));
            }
            let mut pages = own_pages(&t, own);
            pages.extend(web.get_mut(&by).map(|n| n.in_row(&t)).unwrap_or_default());
            pages.sort_by_key(|x| x.1.start);
            let mut pages = pages.into_iter().peekable();
            for (r, at) in refs
                .into_iter()
                .filter(|(r, _)| own.is_none() || !is_page(&r.path))
            {
                while let Some((to, at)) = pages.next_if(|x| x.1.start < at.start) {
                    out.push((s, t[done..at.start].to_string()));
                    line.links.push((out.len(), link(to)));
                    out.push((S::Link(a.color), t[at.clone()].to_string()));
                    done = at.end;
                }
                if at.start < done {
                    continue;
                }
                out.push((s, t[done..at.start].to_string()));
                // Without a line number, the reference is only to the file.
                let by = (!r.file).then(|| {
                    if quiet(&a.entries[by].1) {
                        step(by, &r)
                    } else {
                        by
                    }
                });
                line.links
                    .push((out.len(), link(Target::Code(r.path, r.line, r.end, by))));
                out.push((S::Link(a.color), t[at.clone()].to_string()));
                done = at.end;
            }
            for (to, at) in pages {
                out.push((s, t[done..at.start].to_string()));
                line.links.push((out.len(), link(to)));
                out.push((S::Link(a.color), t[at.clone()].to_string()));
                done = at.end;
            }
            let rest = &t[done..];
            // ` · /3` at the right edge of a step.
            let output = rest.rfind("· /").and_then(|at| {
                Some((
                    at + "· ".len(),
                    rest[at + "· /".len()..].parse::<usize>().ok()?,
                ))
            });
            if let Some((at, i)) = output.and_then(|(at, no)| Some((at, detail(a, no)?))) {
                out.push((s, rest[..at].to_string()));
                line.links.push((out.len(), link(Target::Detail(i))));
                out.push((S::Link(a.color), rest[at..].to_string()));
            } else {
                out.push((s, rest.to_string()));
            }
        }
        line.row = out;
    }
}

/// A row that isn't part of an answer, wrapped, with links to its references. They are determined before
/// wrapping, because a truncated name could refer to something else. `place`: the target of a reference.
fn linked_rows(row: Row, a: &Agent, w: usize, place: impl Fn(&Ref) -> Option<Target>) -> Vec<Line> {
    let (mut whole, mut to) = (Row::new(), Vec::new());
    for (s, t) in row {
        let mut done = 0;
        if t.contains(['/', ':']) {
            for (r, at) in crate::code::refs_at(&t, |_| false) {
                let Some(target) = place(&r).filter(|x| !to.iter().any(|(_, y)| x == y)) else {
                    continue;
                };
                whole.extend([
                    (s, t[done..at.start].to_string()),
                    p(S::Link(a.color), &t[at.clone()]),
                ]);
                to.push((at.len(), target));
                done = at.end;
            }
        }
        whole.push((s, t[done..].to_string()));
    }
    let (mut to, mut left) = (to.into_iter(), 0);
    let rows = wrap_row(&whole, w).into_iter().enumerate();
    rows.map(|(i, row)| {
        let mut line = Line {
            tail: i > 0,
            ..Line::default()
        };
        for (n, (s, t)) in row.iter().enumerate() {
            if !matches!(s, S::Link(_)) {
                continue;
            }
            // The rest of a name that started in the previous row.
            if left == 0 {
                if let Some((len, target)) = to.next() {
                    left = len;
                    line.links.push((n, target));
                }
            }
            left = left.saturating_sub(t.len());
        }
        line.row = row;
        line
    })
    .collect()
}

/// A source file. A vertical line marks the lines to which this conversation refers, at their current
/// position. It is dashed if only the line number matches.
pub fn source(
    a: &Agent,
    path: &str,
    marked: Option<(usize, usize)>,
    cited: Option<&Cite>,
    now: Ms,
    w: usize,
) -> Page {
    let Some(lines) = crate::code::read(path) else {
        return vec![Line {
            row: vec![p(S::Bad, format!("can't read {path}"))],
            ..Line::default()
        }];
    };
    let (mut touched, mut spoke) = (
        std::collections::HashMap::new(),
        std::collections::HashMap::new(),
    );
    let turns = a.turns();
    for (i, r, c) in named(a, path) {
        let by = if let CitationStatus::Here(by) = c.status {
            by
        } else {
            0
        };
        // Next to the first line of a reference, display the user's question from that turn. → opens it.
        let first = r
            .line
            .checked_add_signed(by)
            .filter(|n| c.refers_to_line(*n) == Some(true));
        if let (true, Some(n), Some(&t)) = (w >= WIDE, first, turns.iter().rev().find(|&&t| t <= i))
        {
            if let Entry::You { text, .. } = &a.entries[t].1 {
                let when = if a.timed {
                    format!("{}  ", clock(a.entries[t].0, now))
                } else {
                    String::new()
                };
                spoke.insert(n, when + &one_line(text));
            }
        }
        for no in (r.line..=r.end.min(r.line + 400)).filter_map(|n| n.checked_add_signed(by)) {
            if let Some(sure) = c.refers_to_line(no) {
                *touched.entry(no).or_insert(false) |= sure;
            }
        }
    }
    let mut page = Page::new();
    let n = lines.len();
    put(
        &mut page,
        spread(
            vec![p(S::Plain, "  "), p(S::Bold, path.to_string())],
            vec![p(
                S::Dim,
                format!("{} · current version", plural(n, "line")),
            )],
            w,
        ),
    );
    if let Some(c) = cited {
        put(&mut page, cite_rows(c, now, w));
    }
    gap(&mut page);
    let digits = n.to_string().len();
    let hash = [".py", ".sh", ".toml", ".rb"]
        .iter()
        .any(|k| path.ends_with(k));
    for (i, l) in lines.iter().enumerate() {
        let no = i + 1;
        let t = l.trim_start();
        let style = if t.starts_with("//") || (hash && t.starts_with('#')) {
            S::Dim
        } else {
            S::Plain
        };
        let bar = match touched.get(&no) {
            Some(true) => p(S::Yarn(a.color), "│"),
            Some(false) => p(S::Yarn(a.color), "┊"),
            None => p(S::Plain, " "),
        };
        let inside = marked.is_some_and(|(from, to)| (from..=to).contains(&no));
        let indent = (l.len() - t.len()).min(24) + 2;
        let room = w.saturating_sub(digits + 4);
        let mut first = true;
        // The path is relative to the thread's directory. If a parent directory contains a file with the same
        // relative path, the reference is ambiguous.
        let place = |r: &Ref| {
            let mut nearer = path
                .match_indices('/')
                .map(|(i, _)| format!("{}/{}", &path[..i], r.path));
            let sure = r.path != path && !nearer.any(|n| crate::code::is_here(&n));
            sure.then(|| {
                Target::Link(
                    no,
                    Box::new(Target::Code(r.path.clone(), r.line, r.end, None)),
                )
            })
        };
        let most = room
            .saturating_sub(indent)
            .max(20)
            .max(if width(l) <= room { room } else { 0 });
        for line in linked_rows(vec![(style, l.clone())], a, most, place) {
            let num = if first {
                format!(" {no:>digits$}")
            } else {
                " ".repeat(digits + 1)
            };
            let mut row = vec![
                bar.clone(),
                p(if inside { S::Here } else { S::Dim }, num),
                p(
                    S::Plain,
                    if first {
                        "  ".into()
                    } else {
                        " ".repeat(2 + indent)
                    },
                ),
            ];
            let links = line
                .links
                .into_iter()
                .map(|(i, t)| (i + row.len(), t))
                .collect();
            row.extend(line.row);
            if let Some(words) = spoke.remove(&no) {
                let at = row_width(&row).max(digits + 104) + 2;
                if w >= at + 24 {
                    row.push(p(S::Plain, " ".repeat(at - row_width(&row))));
                    row.push(p(S::Dim, cut(&words, w - at)));
                }
            }
            page.push(Line {
                row,
                to: Some(Target::Line(no)),
                tail: !first,
                links,
            });
            first = false;
        }
    }
    page
}

/// An overview of a long conversation, using the user's own messages and not summaries.
pub fn turns(a: &Agent, now: Ms, w: usize, only: Option<(&str, usize)>) -> Page {
    let mut page = Page::new();
    let starts = a.turns();
    let about = only.map(|(path, line)| about_line(a, path, line));
    let what = match (&about, only) {
        (Some(v), Some((path, line))) => {
            let times = |n: usize| {
                if n == 1 {
                    "once".to_string()
                } else {
                    format!("{n} times")
                }
            };
            match (
                v.iter().filter(|x| x.verified).count(),
                v.iter().filter(|x| x.line_number_only).count(),
            ) {
                (sure, 0) => format!("  {path}:{line} was mentioned {}", times(sure)),
                (0, n) => format!(
                    "  {path}:{line} was mentioned {}, by line number only",
                    times(n)
                ),
                (sure, n) => {
                    format!(
                        "  {path}:{line} was mentioned {}, and {} by line number only",
                        times(sure),
                        times(n)
                    )
                }
            }
        }
        _ => format!("  {}", plural(starts.len(), "turn")),
    };
    put(
        &mut page,
        vec![vec![
            p(S::YarnBold(a.color), a.name.clone()),
            p(S::Plain, what),
        ]],
    );
    gap(&mut page);
    for (k, &i) in starts.iter().enumerate() {
        let (at, Entry::You { text, .. }) = &a.entries[i] else {
            continue;
        };
        let came = about.as_ref().map(|v| v.iter().find(|x| x.turn == i));
        if matches!(came, Some(None)) {
            continue;
        }
        let end = starts.get(k + 1).copied().unwrap_or(a.entries.len());
        // Display long pauses for orientation.
        if k > 0 && about.is_none() {
            let quiet = at.saturating_sub(a.entries[i - 1].0);
            if a.timed && quiet > 20 * 60 * 1000 {
                put(
                    &mut page,
                    vec![
                        Row::new(),
                        vec![p(
                            S::Dim,
                            format!(
                                "  {} later",
                                dur(quiet)
                                    .split(" min")
                                    .next()
                                    .map_or(String::new(), |t| t.to_string() + " min")
                            ),
                        )],
                        Row::new(),
                    ],
                );
            }
        }
        let time = if a.timed {
            format!("{}  ", clock(*at, now))
        } else {
            String::new()
        };
        let head = vec![p(S::Plain, "  "), p(S::Dim, time.clone())];
        let room = w.saturating_sub(row_width(&head));
        let says = a.entries[i..end]
            .iter()
            .rev()
            .find_map(|(_, e)| {
                if let Entry::Prose(t) = e {
                    Some(first_words(t))
                } else {
                    None
                }
            })
            .unwrap_or_default();
        let says = match came.flatten() {
            Some(x) if !x.verified => format!("may refer to a different line · {says}"),
            Some(x) if x.line_number_only => {
                format!("one reference is to this line, another is unclear · {says}")
            }
            _ => says,
        };
        let rows = vec![
            [head, vec![p(S::Bold, cut(&one_line(text), room))]].concat(),
            vec![
                p(S::Plain, " ".repeat(2 + width(&time))),
                p(S::Dim, cut(&says, room)),
            ],
        ];
        link(&mut page, rows, Target::Turn(i));
    }
    page
}

/// A single turn as a page with links. The text is the same as in the scrollback.
pub fn one_turn(a: &Agent, from: usize, w: usize) -> Page {
    let turns = a.turns();
    let at = turns.iter().position(|&t| t == from).unwrap_or(0);
    let to = turns.get(at + 1).copied().unwrap_or(a.entries.len());
    let (mut page, mut belongs, mut i) = (Page::new(), Vec::new(), from);
    while i < to {
        let n = span(a, i).min(to - i);
        put(&mut page, entry_rows(a, i, w));
        belongs.resize(page.len(), i);
        i += n;
    }
    page.remove(0);
    belongs.remove(0);
    link_references(&mut page, a, &belongs);
    for (line, &i) in page.iter_mut().zip(&belongs) {
        let Entry::Tool { sent, .. } = &a.entries[i].1 else {
            continue;
        };
        // The name follows the symbol for its state.
        let at = line
            .row
            .iter()
            .position(|x| !x.1.trim().is_empty() && sent.iter().any(|s| s.name == x.1.trim()));
        if let (Some(at), false) = (at, a.is_subagent()) {
            let to = Target::Talk(format!("{}/{}", a.who, line.row[at].1.trim()));
            line.links = vec![(at, Target::Link(i, Box::new(to)))];
            line.row[at].0 = S::Link(a.color);
            // Padding isn't part of the name.
            let name = line.row[at].1.trim_end().len();
            let fill = line.row[at].1.split_off(name);
            line.row.insert(at + 1, p(S::Plain, fill));
        }
    }
    gap(&mut page);
    // Links to the previous and next turns.
    let near = |i: usize, word: &str| -> (Vec<Row>, Target) {
        let text = if let Entry::You { text, .. } = &a.entries[turns[i]].1 {
            one_line(text)
        } else {
            String::new()
        };
        (
            vec![vec![
                p(S::Dim, format!("  {word}  ")),
                p(S::Plain, cut(&text, w.saturating_sub(12))),
            ]],
            Target::Turn(turns[i]),
        )
    };
    if at > 0 {
        let (rows, to) = near(at - 1, "before");
        link(&mut page, rows, to);
    }
    if at + 1 < turns.len() {
        let (rows, to) = near(at + 1, "after ");
        link(&mut page, rows, to);
    }
    page
}

/// A turn that refers to a line: either verified, by line number only, or both.
pub struct ReferringTurn {
    pub turn: usize,
    pub verified: bool,
    pub line_number_only: bool,
}

/// The turns that refer to a line at its current position.
pub fn about_line(a: &Agent, path: &str, line: usize) -> Vec<ReferringTurn> {
    let turns = a.turns();
    let mut out: Vec<ReferringTurn> = Vec::new();
    for (i, _, c) in named(a, path) {
        let Some(sure) = c.refers_to_line(line) else {
            continue;
        };
        let Some(&turn) = turns.iter().rev().find(|&&t| t <= i) else {
            continue;
        };
        match out.iter_mut().find(|x| x.turn == turn) {
            Some(x) => {
                (x.verified, x.line_number_only) = (x.verified | sure, x.line_number_only | !sure)
            }
            None => out.push(ReferringTurn {
                turn,
                verified: sure,
                line_number_only: !sure,
            }),
        }
    }
    out
}

/// The most recently used conversation, for continuing it.
pub fn last_conversation(m: &Model) -> Option<&Agent> {
    last_conversation_of(m, |_| true)
}

/// The most recently used conversation in the current directory.
pub fn last_conversation_here(m: &Model) -> Option<&Agent> {
    last_conversation_of(m, |a| {
        a.folder.as_deref().is_none_or(crate::code::starts_in)
    })
}

pub fn last_conversation_of(m: &Model, fits: impl Fn(&Agent) -> bool) -> Option<&Agent> {
    let said = |a: &Agent| {
        a.entries
            .iter()
            .rev()
            .find(|(_, e)| matches!(e, Entry::You { .. }))
            .map_or(0, |e| e.0)
    };
    m.assignments()
        .filter(|a| !a.away && fits(a))
        .max_by_key(|a| said(a))
}

const NOTHING: &str = "Nothing needs your attention.";

/// `start_problem`: why a new thread can't be started. `role`: the selected role, which is described further
/// below the input line. `writes`: whether a new thread can change files. `blind`: set if it has no file
/// access, and whether it can use the web.
pub fn start_page(
    m: &Model,
    start_problem: Option<&str>,
    role: Option<&str>,
    writes: bool,
    blind: Option<bool>,
    w: usize,
) -> Vec<Row> {
    let mut all = attention_summary(m);
    if start_problem.is_some() {
        // Omit this text if no question can be asked.
        all.iter_mut()
            .for_each(|r| r.retain(|part| part.1 != NOTHING));
    }
    let mut out: Vec<Row> = all.iter().flat_map(|r| wrap_row(r, w)).collect();
    if let Some(why) = start_problem {
        if m.agents.is_empty() {
            out.clear();
        } else {
            out.push(Row::new());
        }
        out.push(vec![p(S::Need, "Skein is not ready yet.")]);
        let mut why = why.to_string();
        if let Some(first) = why.get_mut(..1) {
            first.make_ascii_uppercase();
        }
        let end = if why.ends_with('?') { "" } else { "." };
        out.extend(prose(&format!("{why}{end}"), S::Plain, 0, w));
    } else if m.agents.is_empty() {
        out.truncate(1);
        if writes {
            out.extend(prose(
                "Describe what to do in this directory. Its files can be changed, except .git, keys and the settings of editors and agents. /undo reverts changes.",
                S::Dim,
                0,
                w,
            ));
        } else if let Some(web) = blind {
            let words = if web {
                "Ask anything. This role has no file access, but can use the web."
            } else {
                "Ask anything. This role has no file access. To allow web access, use /role."
            };
            out.extend(prose(words, S::Dim, 0, w));
        } else if role.is_none() {
            let words = "Ask about this directory. Its files can be read but not changed. To allow changes, use /role.";
            out.extend(prose(words, S::Dim, 0, w));
        }
    }
    if let Some(a) = last_conversation_here(m) {
        out.push(Row::new());
        out.extend(spread(
            vec![
                mark(a),
                p(S::Plain, " "),
                p(S::YarnBold(a.color), a.name.clone()),
            ],
            vec![p(S::Dim, clock(a.last, m.now))],
            w,
        ));
        let words = a.entries.iter().rev().find_map(|(_, e)| {
            if let Entry::You { text, .. } = e {
                Some(one_line(text))
            } else {
                None
            }
        });
        out.push(vec![p(
            S::Dim,
            format!("  {}", cut(&words.unwrap_or_default(), w - 2)),
        )]);
    }
    out
}

/// All matches for a search, closest first: this file, this conversation, names, other conversations, and
/// file names. Results are updated while the user is typing.
pub fn jump(
    m: &Model,
    here: Option<&str>,
    file: Option<&str>,
    query: &str,
    w: usize,
) -> Vec<(Row, Target)> {
    // Must match the comparison used by `skein search`.
    let wanted = query.trim().to_lowercase();
    if wanted.is_empty() {
        return Vec::new();
    }
    let fits = |t: &str| t.to_lowercase().contains(&wanted);
    let mut out: Vec<(u32, Row, Target)> = Vec::new();
    let row = |a: Option<&Agent>, name: &str, text: &str| -> Row {
        let name_w = 24.min(w / 3);
        let style = a.map_or(S::Plain, |a| S::Yarn(a.color));
        vec![
            p(S::Plain, "  "),
            p(style, pad(name, name_w)),
            p(S::Plain, "  "),
            p(S::Dim, cut(&one_line(text), w.saturating_sub(name_w + 5))),
        ]
    };
    if let Some(path) = file {
        for (i, l) in crate::code::read(path)
            .unwrap_or_default()
            .iter()
            .enumerate()
            .filter(|(_, l)| fits(l))
        {
            out.push((
                0,
                row(None, &format!("line {}", i + 1), l.trim()),
                Target::Code(path.into(), i + 1, i + 1, None),
            ));
        }
    }
    let top = here.and_then(|h| h.split('/').next());
    for a in &m.agents {
        let mine = a.who.split('/').next() == top;
        let near = if mine { 0 } else { 2 };
        // The open conversation is already visible.
        let open = file.is_none() && here == Some(a.who.as_str());
        if fits(&a.name) && !open {
            out.push((
                1 + u32::from(a.is_subagent()),
                row(Some(a), &a.name, &a.title),
                Target::Talk(a.who.clone()),
            ));
        }
        let turns = a.turns();
        if turns.len() == 1 && fits(&a.name) && !open {
            // The preview contains the complete text, which is already displayed above.
            continue;
        }
        for (k, &t) in turns.iter().enumerate().rev() {
            let end = turns.get(k + 1).copied().unwrap_or(a.entries.len());
            let said = a.entries[t..end].iter().find_map(|(_, e)| match e {
                Entry::You { text, .. } if fits(text) => Some((0, text.clone())),
                Entry::Prose(text) => text.lines().find(|l| fits(l)).map(|l| (1, l.to_string())),
                _ => None,
            });
            if let Some((rank, text)) = said {
                let when = if a.timed {
                    format!("{} {}", a.name, clock(a.entries[t].0, m.now))
                } else {
                    a.name.clone()
                };
                out.push((
                    3 + near + rank,
                    row(Some(a), &when, &text),
                    Target::At(a.who.clone(), t, wanted.clone()),
                ));
            }
        }
    }
    for f in crate::code::all().iter().filter(|f| fits(f)) {
        out.push((
            4,
            row(None, f.rsplit('/').next().unwrap_or(f), f),
            Target::Code(f.clone(), 1, 1, None),
        ));
    }
    out.sort_by_key(|x| x.0);
    out.into_iter().map(|x| (x.1, x.2)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::event::{Act, Ev, Event, PerformedAct, World};

    struct EmptyWorld;
    impl World for EmptyWorld {
        fn events(&self) -> Vec<Event> {
            Vec::new()
        }
        fn act(&mut self, _: Act) -> Result<PerformedAct, String> {
            Err("not supported here".into())
        }
    }

    fn step(verb: &str, arg: &str, out: &[&str]) -> Vec<Ev> {
        let id = format!("{verb} {arg}");
        let out = out.iter().map(|l| l.to_string()).collect();
        let end = Ev::ToolEnd {
            id: id.clone(),
            end: "ok".into(),
            how: How::Done,
            out,
            cut: 0,
            ms: 1,
            used: None,
        };
        vec![
            Ev::Tool {
                id,
                verb: verb.into(),
                arg: arg.into(),
            },
            end,
        ]
    }

    #[test]
    fn failed_subagent_is_shown_at_every_width() {
        let mut m = swarm("Yes.");
        for a in &mut m.agents {
            a.state = if a.is_subagent() {
                State::Failed
            } else {
                State::Working
            };
            (a.last, a.name) = (
                1000,
                if a.is_subagent() {
                    a.name.clone()
                } else {
                    "a-name-of-24-letters-here".into()
                },
            );
        }
        m.looked = Some(1000);
        let a = m.get("t").unwrap();
        for w in 46..200 {
            let rows = compact_row(&m, a, 25, w, true);
            let row: String = rows[0].iter().map(|x| x.1.as_str()).collect();
            assert!(
                row.contains("1 subagent failed") && !row.trim_end().ends_with('·'),
                "{w}: {row:?}"
            );
            assert!(rows.len() == 1 && row_width(&rows[0]) <= w, "{w}: {rows:?}");
            assert!(
                w < 60 || row.ends_with(&clock(a.last, m.now)),
                "{w}: {row:?}"
            );
        }
    }

    /// A thread with `kernel`, a subagent that read a page.
    fn swarm(answer: &str) -> Model {
        let url = "https://docs.example/landlock.html";
        let open = |title: &str, lead| Ev::Open {
            title: title.into(),
            role: "look".into(),
            route: "m".into(),
            reach: String::new(),
            blind: false,
            lead,
            timed: true,
        };
        let sent = Sent {
            name: "kernel".into(),
            task: "Look".into(),
            state: "finished".into(),
            sources: vec![
                ("1.txt".into(), url.into()),
                ("s1.txt".into(), String::new()),
            ],
            wrong: vec!["7.txt: there is no such page".into()],
            ..Sent::default()
        };
        let mut all = vec![("t", open("Is it inherited?", false)), ("t", Ev::Turn)];
        all.extend(
            step("sent", "1 subagent", &[])
                .into_iter()
                .map(|e| ("t", e)),
        );
        all.push((
            "t",
            Ev::Sent {
                id: "sent 1 subagent".into(),
                all: vec![sent],
            },
        ));
        all.extend([("t/kernel", open("Look", true)), ("t/kernel", Ev::Turn)]);
        let read = [
            step("opened", url, &["A child inherits them."]),
            step("ran", "grep -n child 1.txt", &["5:A child inherits them."]),
        ];
        all.extend(read.into_iter().flatten().map(|e| ("t/kernel", e)));
        all.extend([
            ("t/kernel", Ev::Text("They are (1.txt:5).".into())),
            ("t/kernel", Ev::Done),
        ]);
        all.extend([("t", Ev::Text(answer.into())), ("t", Ev::Done)]);
        let events: Vec<Event> = all
            .into_iter()
            .enumerate()
            .map(|(i, (who, ev))| Event {
                at: i as Ms,
                who: who.into(),
                ev,
            })
            .collect();
        Model::build(&EmptyWorld, &events, 1000)
    }

    fn pages(page: &Page) -> Vec<(String, &Target)> {
        let links = page
            .iter()
            .flat_map(|l| l.links.iter().map(move |(i, t)| (l.row[*i].1.clone(), t)));
        links
            .filter_map(|(s, t)| {
                if let Target::Link(_, t) = t {
                    Some((s, &**t))
                } else {
                    None
                }
            })
            .filter(|(_, t)| matches!(t, Target::Page(..)))
            .collect()
    }

    fn all_of(page: &Page) -> String {
        page.iter()
            .map(|l| l.row.iter().map(|x| x.1.as_str()).collect::<String>() + "\n")
            .collect()
    }

    #[test]
    fn page_names_in_an_answer_link_to_that_page() {
        let m = swarm(
            "Yes: \"a child inherits  them\" (https://docs.example/landlock.html). See https://other.example/x too.",
        );
        let (lead, kernel) = (m.get("t").unwrap(), m.get("t/kernel").unwrap());
        // Linked by address if a subagent read it. An address that was never read isn't linked.
        let page = one_turn(lead, lead.turns()[0], 100);
        let to = Target::Page("t/kernel".into(), "1.txt".into(), 0, 0);
        assert_eq!(
            pages(&page),
            [("https://docs.example/landlock.html".to_string(), &to)]
        );
        // Linked by the file name that the subagent uses.
        let page = one_turn(kernel, kernel.turns()[0], 100);
        let to = Target::Page("t/kernel".into(), "1.txt".into(), 5, 5);
        assert_eq!(pages(&page), [("1.txt:5".to_string(), &to)]);
        // This is a web page, so it isn't compared with a local file.
        assert_eq!(missing_references(kernel, 0), Vec::<String>::new());
        assert!(has_openable_references(lead));
    }

    #[test]
    fn wrapped_address_is_linked_in_its_first_row() {
        let m = swarm("It is https://docs.example/landlock.html.");
        let lead = m.get("t").unwrap();
        for w in [24, 34, 40, 80] {
            assert_eq!(pages(&one_turn(lead, lead.turns()[0], w)).len(), 1, "{w}");
        }
    }

    #[test]
    fn cost_table_fits_a_narrow_window() {
        let row = |day: &str, model: &str, through: &str, settled: Option<&str>, unknown| CostRow {
            day: Some(day.into()),
            model: model.into(),
            through: through.into(),
            sum: Sum {
                settled: settled.map(str::to_string),
                unknown,
                plan: 0,
            },
        };
        let all = Costs {
            rows: vec![
                row("2026-12-25", "luna", "openrouter.ai", Some("$0.12"), 2),
                row("2026-12-26", "luna", "openrouter.ai", Some("$0.01"), 0),
                row(
                    "2026-12-26",
                    "web search",
                    "parallel at eu.parallel.ai",
                    None,
                    5,
                ),
            ],
            total: Sum {
                settled: Some("$0.13".into()),
                unknown: 7,
                plan: 0,
            },
            missing: Vec::new(),
        };
        let table = "DAY         MODEL       THROUGH                     SETTLED  UNKNOWN   PLAN\n\
                     2026-12-25  luna        openrouter.ai                 $0.12        2      -\n\
                     2026-12-26  luna        openrouter.ai                 $0.01        -      -\n\
                     2026-12-26  web search  parallel at eu.parallel.ai        -        5      -\n\
                     total                                                 $0.13        7      -\n";
        assert!(
            all_of(&costs(&all, 100)).starts_with(table),
            "{}",
            all_of(&costs(&all, 100))
        );
        let rows = all_of(&costs(&all, 44));
        let head = "2026-12-25\n  luna                                 $0.12\n    openrouter.ai · 2 unknown\n2026-12-26\n  luna                                 $0.01\n    openrouter.ai\n  web search\n    parallel at eu.parallel.ai · 5 unknown\n";
        assert!(rows.starts_with(head), "{rows}");
        assert!(
            rows.contains("total                                  $0.13\n    7 unknown\n"),
            "{rows}"
        );
        assert!(!rows.contains("DAY"), "{rows}");
    }

    #[test]
    fn table_with_only_separators_does_not_crash() {
        for text in [
            "|---|\n|---|",
            "|---|---|\n|---|---|\n|---|---|",
            "|\n|---|",
        ] {
            let m = swarm(text);
            let a = m.get("t").unwrap();
            for w in [20, 80, 200] {
                one_turn(a, a.turns()[0], w);
            }
        }
    }

    #[test]
    fn quotation_is_searched_on_the_page_cited_next_to_it() {
        let page =
            "# Rules\n\nA child [inherits](https://docs.example/x) *all* of these rules,\nand cannot undo them.\n";
        let its = |answer: &str| {
            let m = swarm(answer);
            let pages: Pages = [(
                ("t/kernel".to_string(), "1.txt".to_string()),
                Some(SearchableText::of(page)),
            )]
            .into();
            all_of(&refs_in_app(m.get("t").unwrap(), 1000, 100, Some(&pages)))
        };
        let url = "https://docs.example/landlock.html";
        // Regardless of formatting and line breaks, and with omissions.
        for q in [
            "a child inherits all of these rules, and cannot undo them",
            "A child inherits all of … rules, and cannot undo them.",
        ] {
            let rows = its(&format!("It says “{q}” ({url})."));
            assert!(
                rows.contains("Text similar to the quotation is at line 3."),
                "{rows}"
            );
        }
        // Text that isn't on the page is not reported. All parts of a quotation have to match.
        for q in [
            "a child can undo all of these rules",
            "a child inherits all of these rules … unless it is root",
        ] {
            assert!(
                !its(&format!("It says \"{q}\" ({url}).")).contains("similar"),
                "{q}"
            );
        }
        // Compare complete words: parts of words, different numbers and different symbols don't match.
        let page = "A child is unable to write to files in this folder.\nThe limit is 15 GB for each process.\nSet the value to 20 before you start it.\nEvery rule of its parent⟦3⟧ holds for a child too.\nThe cafe\u{301} is open for every child on that day.\nIt was –20 °C on that day in the north.\nThey had a net income of -$5.2 million.\nThe price rose by .5 percent in a year.\nThe tool was written in C# for that day.\n";
        let says = |answer: &str| {
            let m = swarm(answer);
            let pages: Pages = [(
                ("t/kernel".to_string(), "1.txt".to_string()),
                Some(SearchableText::of(page)),
            )]
            .into();
            all_of(&refs_in_app(m.get("t").unwrap(), 1000, 100, Some(&pages)))
        };
        assert!(says(&format!(
            "\"every rule of its parent holds for a child\" ({url})"
        ))
        .contains("is at line 4."));
        for q in [
            "able to write to files in this folder",
            "the limit is 1.5 GB for each process",
            "set the value to -20 before you start it",
            "—————————————————————— yes",
            "the cafe is open for every child on that day",
            "it was 20 °C on that day in the north",
            "they had a net income of $5.2 million",
            "the price rose by 5 percent in a year",
            "the tool was written in C for that day",
        ] {
            assert!(
                !says(&format!("\"{q}\" ({url})")).contains("stand at"),
                "{q}"
            );
        }
        assert!(says(&format!(
            "\"it was -20 °C on that day in the north\" ({url})"
        ))
        .contains("is at line 6."));
        // In a different paragraph, the source of the quotation is unknown.
        assert!(!its(&format!(
            "\"A child inherits all of these rules\".\n\nSee {url}."
        ))
        .contains("similar"));
    }

    #[test]
    fn partial_address_is_not_linked() {
        let base = "https://docs.example/landlock.html";
        for more in [
            "https://web.archive.org/web/2020/{U}",
            "https://evil.example/?u={U}",
            "http://evil.example/{U}",
            "```{U}\ncode\n```\n\nSee https:**//x.y** and {U}/evil here.",
        ] {
            let m = swarm(&more.replace("{U}", base));
            let a = m.get("t").unwrap();
            for w in 20..110 {
                let page = one_turn(a, a.turns()[0], w);
                assert!(pages(&page).is_empty(), "{more} at {w}: {}", all_of(&page));
            }
            assert!(
                more.starts_with('`')
                    || !all_of(&refs_page(a, 1000, 100, true).0).contains("1.txt.\n"),
                "{more}"
            );
        }
        for more in [
            "/another/document/that-is-long.html",
            "/evil/other",
            "?x=evil",
            "5-is-another",
            ";v=2",
            ",b",
            "'s",
            "**/evil",
        ] {
            for lead in [
                "",
                "Some words before it: ",
                "Some words before it and then a few more of them: ",
            ] {
                let m = swarm(&format!("{lead}{base}{more}"));
                let a = m.get("t").unwrap();
                for w in 20..110 {
                    let page = one_turn(a, a.turns()[0], w);
                    assert!(
                        pages(&page).is_empty(),
                        "{lead}{more} at {w}: {}",
                        all_of(&page)
                    );
                }
            }
        }
        // Closing punctuation isn't part of the address, and a link with identical text and address counts
        // once.
        for text in [
            "({U}).",
            "**{U}**",
            "\u{201c}{U}\u{201d}",
            "[the page]({U})",
            "[{U}]({U}).",
            "<{U}>, {U}/",
            "| a | b |\n|---|---|\n| x | {U} |",
        ] {
            let m = swarm(&text.replace("{U}", base));
            let a = m.get("t").unwrap();
            assert!(
                !pages(&one_turn(a, a.turns()[0], 100)).is_empty(),
                "{text}: {}",
                all_of(&one_turn(a, a.turns()[0], 100))
            );
        }
    }

    #[test]
    fn page_opens_at_the_quoted_text() {
        let m = swarm("Another page: \"a short line and nothing more\".\n\nA 14\" screen. Yes: “a child\ninherits these, and it cannot undo them” (https://docs.example/landlock.html).");
        let a = m.get("t").unwrap();
        let text =
            "# Title\n\nA short line.\nA child inherits these,   and it cannot undo them. Ever.\n";
        let near = || Some((a, answer_citing_page(a, None, "t/kernel", "1.txt").unwrap()));
        let r = Read::of("  https://a.example/\n  as it was\n", text, (0, 0), near());
        let (page, at) = read_page(&r, 80);
        assert!(
            all_of(&page).contains("Text similar to the quotation is at line 4."),
            "{}",
            all_of(&page)
        );
        assert!(
            all_of(&page[at..].to_vec()).starts_with(" │ 4  A child inherits"),
            "{}",
            all_of(&page)
        );
        // If a line is specified, it takes precedence and quotations are ignored.
        let (page, at) = read_page(&Read::of("https://a.example/", text, (3, 3), near()), 80);
        assert!(all_of(&page[at..].to_vec()).starts_with(" │ 3  A short line."));
        assert!(!all_of(&page).contains("quotes"));
        // A line that doesn't exist is reported.
        let page = read_page(&Read::of("https://a.example/", text, (99, 99), near()), 80).0;
        assert!(
            all_of(&page).contains("There is no line 99. The last line is 4."),
            "{}",
            all_of(&page)
        );
        // An answer that doesn't cite this page has quotations from elsewhere.
        assert_eq!(answer_citing_page(a, None, "t/kernel", "2.txt"), None);
        // An inch mark isn't an opening quotation mark.
        assert!(quotes(
            "Screens of 14\" are common. It said \"no\" and a child inherits these rights always, \"yes\"."
        )
        .is_empty());
    }

    #[test]
    fn cited_page_that_was_never_read_is_reported() {
        let m = swarm("Yes.");
        let lead = m.get("t").unwrap();
        let rows = all_of(&subagents(&m, lead, 100, 40));
        assert!(
            rows.contains("1.txt  docs.example/landlock.html")
                && rows.contains("7.txt: there is no such page"),
            "{rows}"
        );
        let kernel = m.get("t/kernel").unwrap();
        assert_eq!(
            cited_pages(kernel),
            [("t/kernel".to_string(), "1.txt".to_string())]
        );
        let its = |lines: usize| {
            let text = (lines > 0).then(|| SearchableText::of(&"x\n".repeat(lines)));
            all_of(&refs_in_app(
                kernel,
                1000,
                100,
                Some(&[(("t/kernel".to_string(), "1.txt".to_string()), text)].into()),
            ))
        };
        assert!(
            its(9).contains("1.txt:5\n    It was read and contains that line."),
            "{}",
            its(9)
        );
        assert!(its(3).contains("1.txt:5: the last line of that page is 3."));
        assert!(its(0).contains("1.txt: there is no such page."));
        let m = swarm("Also https://docs.example/never-read says so.");
        let rows = all_of(&refs_page(m.get("t").unwrap(), 1000, 100, true).0);
        assert!(
            rows.contains(
                "https://docs.example/never-read: not cited by any subagent as a page it read."
            ),
            "{rows}"
        );
        let rows = all_of(&refs_page(lead, 1000, 100, true).0);
        assert!(
            rows.contains("Read by kernel as 1.txt, but no answer cites it."),
            "{rows}"
        );
        assert!(
            rows.contains("A search result of kernel, not a page that was opened."),
            "{rows}"
        );
        assert!(
            rows.contains("kernel names 7.txt: there is no such page."),
            "{rows}"
        );
    }
}
