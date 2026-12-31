//! The layout of all pages and conversations. Pure functions that convert the model to rows, used
//! by the interface and by shell commands. The first column is reserved for Skein. All other text
//! is indented.

use crate::cited::{follow, CitationStatus, Seen};
use crate::code::Ref;
use crate::event::{
    Ask, CostRow, Costs, Diff, How, McpPage, McpServerView, Ms, ReasoningKind, RoleFile, Sent,
    Stats, Sum, Usage,
};
use crate::model::{Agent, Entry, Model, Spend, State};
use crate::text::{
    clean, cut, display_width, model_style, one_line, pad, prose, row_width, spread, wrap_row, Row,
    S,
};
use skein_shared::date::{self, Part};

// Text uses the full width of the window. The layout of a page can depend on the width.

/// From this width on, additional information is displayed: rows of a list show text in the middle
/// and details on the right, and source files show who referred to a line.
pub const WIDE: usize = 140;

/// What a row refers to.
#[derive(Clone, Debug, PartialEq)]
pub enum Target {
    Talk(String),
    /// The other threads of a directory.
    Folder(String),
    /// Toggle display of archived threads on the thread list.
    Archived,
    Detail(usize),
    /// A file, the relevant lines, and the entry that refers to them, if any.
    Code(String, usize, usize, Option<usize>),
    /// A web page as read by a subagent: subagent, file name and lines. 0 means that no line
    /// was specified.
    Page(String, String, usize, usize),
    /// A line of the displayed file.
    Line(usize),
    /// A turn of a conversation, identified by its first entry.
    Turn(usize),
    /// A turn of a specific conversation, and the search text that it contains.
    At(String, usize, String),
    /// The n-th reference on the page, so that two references to the same file remain distinct. In
    /// files and command output, n is the line that contains the reference.
    Link(usize, Box<Target>),
    /// For a role: one of its settings, and one of its files.
    Set(String),
    Edit(RoleFile),
    /// One local stdio MCP server on the MCP management page.
    McpServer(String),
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

fn p(style: S, text: impl Into<String>) -> (S, String) {
    (style, text.into())
}

/// Split a route summary such as `deepseek-v4.1-flash, metered · effort high` into a
/// model-accented leading name and a dimmed remainder. Unknown models fall back to `fallback`.
pub(crate) fn styled_route(route: &str, fallback: S) -> Row {
    let cleaned = one_line(route);
    let split_at = cleaned
        .find(" · ")
        .into_iter()
        .chain(cleaned.find(','))
        .min();
    let (head, tail) = match split_at {
        Some(index) => (&cleaned[..index], &cleaned[index..]),
        None => (cleaned.as_str(), ""),
    };
    let mut row = Vec::new();
    if !head.is_empty() {
        row.push(p(model_style(head, fallback), head));
    }
    if !tail.is_empty() {
        row.push(p(S::Dim, tail));
    }
    row
}

/// The symbol of a thread. While it is working or finished, it has the color of the thread.
fn mark(agent: &Agent) -> (S, String) {
    let style = if matches!(agent.state, State::Finished | State::Working) {
        S::Yarn(agent.color)
    } else {
        state_style(&agent.state)
    };
    p(style, agent.state.mark())
}

/// Rows of a turn are displayed next to a vertical line in the color of the thread.
fn with_thread_bar(rows: Vec<Row>, agent: &Agent) -> Vec<Row> {
    let bar = |r: Row| [vec![p(S::Yarn(agent.color), "│ ")], r].concat();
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

pub fn state_style(state: &State) -> S {
    match state {
        State::NeedsYou => S::Need,
        State::Failed | State::Damaged | State::Unknown => S::Bad,
        // A silent thread may still be working, so it is not shown as an error.
        State::Silent | State::Finished => S::Plain,
        State::Stopped | State::Unsupported => S::Dim,
        State::Working => S::Plain,
    }
}

// ---- numbers ----

/// Format an amount in dollars with at least two significant digits. A nonzero amount is never
/// displayed as `$0.00`.
pub fn money(pico: u64) -> String {
    let dollars = pico as f64 / 1e12;
    if pico == 0 {
        return "$0".into();
    }
    let places = if dollars >= 0.095 {
        2
    } else {
        (1.0 - dollars.log10().floor()) as usize
    };
    format!("${dollars:.places$}")
}

pub fn count(number: u64) -> String {
    let digits = number.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

pub fn plural(number: usize, one: &str) -> String {
    format!(
        "{} {one}{}",
        count(number as u64),
        if number == 1 { "" } else { "s" }
    )
}

fn searches(number: u64) -> String {
    format!(
        "{} {}",
        count(number),
        if number == 1 { "search" } else { "searches" }
    )
}

/// A short form for a single answer. `/cost` shows the details.
fn brief(spend: &Spend) -> String {
    let mut parts = Vec::new();
    if spend.settled_n > 0 || spend.in_original > 0 {
        parts.push(money(spend.settled));
    }
    if spend.unknown > 0 {
        parts.push("unknown cost".into());
    }
    if spend.plan > 0 {
        parts.push("subscription".into());
    }
    if spend.searches > 0 {
        parts.push(searches(spend.searches));
    }
    if parts.is_empty() {
        "no request".into()
    } else {
        parts.join(" + ")
    }
}

/// Metered, unknown and subscription costs are listed separately and never added together.
pub fn cost(spend: &Spend) -> String {
    let mut parts = Vec::new();
    if spend.settled_n > 0 || spend.in_original > 0 {
        parts.push(money(spend.settled));
    }
    if spend.unknown > 0 {
        parts.push(format!(
            "{} at unknown cost",
            plural(spend.unknown as usize, "request")
        ));
    }
    if spend.plan > 0 {
        parts.push(format!(
            "{} on your subscription",
            plural(spend.plan as usize, "request")
        ));
    }
    if spend.searches > 0 {
        // The cost page explains that their price is unknown.
        parts.push(searches(spend.searches));
    }
    if parts.is_empty() {
        parts.push("no cost yet".into());
    }
    parts.join(" + ")
}

fn local_time(at: Ms) -> libc::tm {
    let seconds = (at / 1000) as _;
    unsafe {
        let mut out: libc::tm = std::mem::zeroed();
        libc::localtime_r(&seconds, &mut out);
        out
    }
}

/// An absolute time rather than an age, so that it remains correct without redrawing. The format
/// follows the system settings where they are available.
pub fn clock(at: Ms, now: Ms) -> String {
    let (local, current) = (local_time(at), local_time(now));
    let time = format!("{:02}:{:02}", local.tm_hour, local.tm_min);
    if (local.tm_year, local.tm_yday) == (current.tm_year, current.tm_yday) {
        return date::local(at, Part::Time).unwrap_or(time);
    }
    if now.saturating_sub(at) < 6 * 24 * 3600 * 1000 {
        if let Some(shown) = date::local(at, Part::WeekdayAndTime) {
            return shown;
        }
        return format!(
            "{} {time}",
            ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"][local.tm_wday as usize % 7]
        );
    }
    date::local(at, Part::Date).unwrap_or_else(|| {
        format!(
            "{}-{:02}-{:02}",
            local.tm_year + 1900,
            local.tm_mon + 1,
            local.tm_mday
        )
    })
}

/// The hour of the day in the local time zone, from 0 to 23.
pub(crate) fn hour(at: Ms) -> i32 {
    local_time(at).tm_hour
}

pub fn month_day(at: Ms) -> (i32, i32) {
    let tm = local_time(at);
    (tm.tm_mon + 1, tm.tm_mday)
}

pub fn dur(ms: Ms) -> String {
    let seconds = ms / 1000;
    match seconds {
        0 => format!("{ms} ms"),
        1..=59 => format!("{}.{} s", seconds, ms % 1000 / 100),
        60..=3599 => format!("{} min {:02} s", seconds / 60, seconds % 60),
        _ => format!("{} h {:02} min", seconds / 3600, seconds % 3600 / 60),
    }
}

mod desk;
mod pages;
pub(crate) mod references;
mod thread;

pub use desk::*;
pub use pages::*;
pub use references::*;
pub use thread::*;

#[cfg(test)]
mod tests;
