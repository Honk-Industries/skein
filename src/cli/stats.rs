//! `skein stats`: requests, tokens, cache use and cost by period and by model. Figures that a
//! provider did not report are shown as unavailable, never as zero, and nothing is estimated.

use super::args::Arguments;
use super::error::Fail;
use super::output::{single_line, write_stderr, write_stdout};
use super::prompt;
use super::threads::{date_days_before, is_interactive, thread_sites};
use serde_json::{json, Value};
use skein::accounting::{self, Call, Sum, UNDATED};
use skein::journal::{Outcome, Record, Thread};
use skein::money::{BillingOutcome, PicoUsd};
use skein_shared::colors::{paint_model_text, resolve_model_accent, Background, ColorMode};
use skein_shared::date::show_day;
use skein_shared::text::{display_width, pad_left, pad_right};
use std::collections::{BTreeMap, HashMap};
use std::io::IsTerminal;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

/// The usage of a set of requests. Each sum of tokens is `None` if no request reported that figure.
#[derive(Default)]
struct Total {
    requests: u64,
    by_subagents: u64,
    /// Requests for which Skein does not know whether a subagent sent them.
    of_unknown_origin: u64,
    tokens_in: Option<u64>,
    tokens_cached: Option<u64>,
    tokens_out: Option<u64>,
    /// The input tokens of the requests that also reported cached tokens.
    cacheable: u64,
    /// Requests that are missing from at least one of the sums, because the figure is unavailable.
    incomplete: u64,
    ms: Option<u64>,
    searches: u64,
    cost: Sum,
}

impl Total {
    fn add(&mut self, c: &Call) -> Result<(), String> {
        // Search services report no price, so searches are counted, but not among the unknown
        // costs.
        if c.search {
            self.searches += 1;
            return Ok(());
        }
        self.requests += 1;
        match c.by_subagent {
            Some(is) => self.by_subagents += u64::from(is),
            None => self.of_unknown_origin += 1,
        }
        let add = |sum: &mut Option<u64>, n: Option<u64>| {
            if let Some(n) = n {
                *sum = Some(sum.unwrap_or(0).saturating_add(n));
            }
        };
        let used = c.usage;
        add(&mut self.tokens_in, used.and_then(|u| u.tokens_in));
        add(&mut self.tokens_cached, used.and_then(|u| u.tokens_cached));
        add(&mut self.tokens_out, used.and_then(|u| u.tokens_out));
        add(&mut self.ms, used.map(|u| u.ms));
        if let Some((Some(all), Some(_))) = used.map(|u| (u.tokens_in, u.tokens_cached)) {
            self.cacheable = self.cacheable.saturating_add(all);
        }
        let complete = used.is_some_and(|u| {
            let counts = [u.tokens_in, u.tokens_cached, u.tokens_out];
            counts.iter().all(Option::is_some)
        });
        self.incomplete += u64::from(!complete);
        self.cost.add(c)
    }

    /// The share of input tokens that was read from the cache, in percent.
    fn cache_percent(&self) -> Option<f64> {
        let cached = self.tokens_cached.filter(|_| self.cacheable > 0)?;
        Some((cached as f64 / self.cacheable as f64 * 1000.0).round() / 10.0)
    }

    /// The totals as the fields of `skein stats -j`.
    fn fields(&self) -> Value {
        json!({
            "requests": self.requests, "by_subagents": self.by_subagents, "of_unknown_origin": self.of_unknown_origin,
            "tokens_in": self.tokens_in, "tokens_cached": self.tokens_cached, "tokens_out": self.tokens_out,
            "cache_percent": self.cache_percent(), "incomplete": self.incomplete, "ms": self.ms,
            "searches": self.searches, "settled": self.cost.settled.map(|s| s.to_string()),
            "unknown": self.cost.unknown, "plan": self.cost.plan,
        })
    }
}

/// The records of a thread that were not copied from another one by a fork.
fn own_records(t: &Thread) -> &[Record] {
    let copied = match t.records.first() {
        Some(Record::Open {
            forked_from: Some(o),
            ..
        }) => o.records as usize + 1,
        _ => 0,
    };
    t.records.get(copied..).unwrap_or_default()
}

/// The settled cost of the thread's own requests.
fn own_cost(t: &Thread) -> Result<Option<PicoUsd>, String> {
    let mut sum = None;
    for record in own_records(t) {
        let Record::Receipt {
            outcome: Outcome::Model(reply),
            ..
        } = record
        else {
            continue;
        };
        if let BillingOutcome::Settled { cost_picos } = &reply.billing {
            sum = Some(sum.unwrap_or(PicoUsd::ZERO).checked_add(*cost_picos)?);
        }
    }
    Ok(sum)
}

/// The working time and settled cost of a stored thread. The cost includes its subagents.
#[derive(Default)]
struct Worked {
    ms: u64,
    settled: Option<PicoUsd>,
}

/// The time spent on requests and tool calls. Searches run within a tool call, so they are already
/// included.
fn working_time(t: &Thread) -> u64 {
    let ms = |r: &Record| match r {
        Record::Receipt {
            duration_ms,
            outcome: Outcome::Model(_) | Outcome::Tool(_),
            ..
        } => *duration_ms,
        _ => 0,
    };
    own_records(t).iter().map(ms).sum()
}

/// Delete the usage records of deleted threads, after confirmation.
fn delete_retained() -> Result<i32, Fail> {
    let files = accounting::retained_files().map_err(Fail::from)?;
    if files.is_empty() {
        write_stderr("there are no usage records of deleted threads");
        return Ok(1);
    }
    let question = "Permanently delete the usage records of all deleted threads? Their requests will no longer be \
                    included in skein cost and skein stats.";
    if !prompt::ask_to_confirm(question)? {
        write_stderr(if is_interactive() {
            "nothing was deleted"
        } else {
            "nothing was deleted, because this requires confirmation in a terminal"
        });
        return Ok(1);
    }
    accounting::delete_retained_files(&files).map_err(Fail::from)?;
    write_stderr("deleted the usage records of all deleted threads");
    Ok(0)
}

pub fn stats(g: &Arguments) -> Result<i32, Fail> {
    if g.has_flag("--delete-records") {
        if g.has_flag("-j") {
            return Err(
                Fail::from("--delete-records and -j can't be combined").hint("skein stats -h")
            );
        }
        return delete_retained();
    }
    // By directory, because threads in different roles can have the same name.
    let mut threads: HashMap<PathBuf, Worked> = HashMap::new();
    let mut failed = None;
    let sites = thread_sites()?;
    let (all, missing) = accounting::all_calls(&sites, |location, thread| {
        let settled = own_cost(thread).unwrap_or_else(|error| {
            failed = Some(error);
            None
        });
        // A subagent is stored in a directory within that of its lead. Include its time and cost in
        // the lead's totals, and report only the lead as a thread record.
        let lead = location.lead_dir.as_deref().unwrap_or(&location.dir);
        let worked = threads.entry(lead.to_path_buf()).or_default();
        worked.ms = worked.ms.saturating_add(working_time(thread));
        worked.settled = match (worked.settled, settled) {
            (Some(first), Some(second)) => first.checked_add(second).ok(),
            (first, second) => first.or(second),
        };
    })?;
    if let Some(e) = failed {
        return Err(e.into());
    }

    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64);
    let since = |days: u64| date_days_before(now, days);
    // Each period includes today.
    let periods = [
        ("today", Some(since(0))),
        ("7 days", Some(since(6))),
        ("30 days", Some(since(29))),
        ("total", None),
    ];
    let mut sums: Vec<Total> = periods.iter().map(|_| Total::default()).collect();
    let mut models: BTreeMap<(&str, &str), Total> = BTreeMap::new();
    let mut days: BTreeMap<&str, u64> = BTreeMap::new();
    for call in all.values().flatten() {
        for ((_, from), sum) in periods.iter().zip(&mut sums) {
            // Requests without a date are older than all periods.
            if from
                .as_ref()
                .is_none_or(|from| call.day != UNDATED && call.day >= *from)
            {
                sum.add(call)?;
            }
        }
        models
            .entry((&call.model, &call.through))
            .or_default()
            .add(call)?;
        if !call.search && call.day != UNDATED {
            *days.entry(&call.day).or_default() += 1;
        }
    }
    let mut models: Vec<_> = models.into_iter().collect();
    models.sort_by_key(|(_, t)| std::cmp::Reverse(t.requests));

    let busiest = days.iter().max_by_key(|(_, n)| **n);
    let longest = all
        .values()
        .flatten()
        .filter_map(|c| Some((c.usage?.tokens_out?, c)))
        .max_by_key(|(n, _)| *n);
    // Index the first site for each directory once, so naming every thread is O(T) instead of a
    // linear scan of all sites per thread.
    let mut names: HashMap<&std::path::Path, &str> = HashMap::with_capacity(sites.len());
    for site in &sites {
        names
            .entry(site.dir.as_path())
            .or_insert(site.command_name.as_str());
    }
    let name = |dir: &PathBuf| names.get(dir.as_path()).copied();
    let most_time = threads
        .iter()
        .filter(|(_, w)| w.ms > 0)
        .filter_map(|(dir, w)| Some((name(dir)?, w)))
        .max_by(|(a_name, a), (b_name, b)| a.ms.cmp(&b.ms).then_with(|| b_name.cmp(a_name)));
    let costliest = threads
        .iter()
        .filter_map(|(dir, w)| Some((w.settled.filter(|s| *s > PicoUsd::ZERO)?, name(dir)?)))
        .max_by(|(a_cost, a_name), (b_cost, b_name)| {
            a_cost.cmp(b_cost).then_with(|| b_name.cmp(a_name))
        });
    let records = json!({
        "busiest_day": busiest.map(|(day, n)| json!({"day": day, "requests": n})),
        "longest_response": longest.map(|(n, c)| json!({"tokens": n, "model": c.model, "day": Some(&c.day).filter(|d| **d != UNDATED)})),
        "longest_working_thread": most_time.as_ref().map(|(name, w)| json!({"thread": name, "ms": w.ms})),
        "most_expensive_thread": costliest.as_ref().map(|(s, name)| json!({"thread": name, "settled": s.to_string()})),
    });

    if g.has_flag("-j") {
        let periods: Vec<Value> = periods
            .iter()
            .zip(&sums)
            .map(|((name, from), t)| json!({"period": name, "from": from, "usage": t.fields()}))
            .collect();
        let models: Vec<Value> = models
            .iter()
            .map(|((model, through), t)| json!({"model": model, "through": through, "usage": t.fields()}))
            .collect();
        let page = json!({"skein_stats": 1, "periods": periods, "models": models, "records": records, "missing": missing});
        write_stdout(&format!("{page}\n"))?;
        return Ok(i32::from(!missing.is_empty()));
    }
    missing
        .iter()
        .for_each(|what| eprintln!("{}", Fail::from(what.as_str())));

    let mut table = vec![[
        "".to_string(),
        "TODAY".into(),
        "7 DAYS".into(),
        "30 DAYS".into(),
        "TOTAL".into(),
    ]];
    let mut row = |label: &str, cell: &dyn Fn(&Total) -> String| {
        let cells: Vec<String> = sums.iter().map(cell).collect();
        let [a, b, c, d] = cells.try_into().unwrap_or_default();
        table.push([label.to_string(), a, b, c, d]);
    };
    // The figures come from requests. Without requests, they are absent and not unavailable.
    let tokens = |t: &Total, n: Option<u64>| match n {
        Some(n) => grouped(n),
        None if t.requests == 0 => "-".into(),
        None => "unavailable".into(),
    };
    row("requests", &|t| grouped(t.requests));
    row("  by subagents", &|t| grouped(t.by_subagents));
    row("  incomplete", &|t| some(t.incomplete));
    row("input tokens", &|t| tokens(t, t.tokens_in));
    row("  read from cache", &|t| tokens(t, t.tokens_cached));
    row("  cache hit rate", &|t| match t.cache_percent() {
        Some(p) => format!("{p:.1}%"),
        None => tokens(t, None),
    });
    row("output tokens", &|t| tokens(t, t.tokens_out));
    row("response time", &|t| t.ms.map_or(tokens(t, None), duration));
    row("settled cost", &|t| {
        t.cost.settled.map_or("-".into(), |s| s.to_string())
    });
    row("unknown costs", &|t| some(t.cost.unknown));
    row("on subscriptions", &|t| some(t.cost.plan));
    row("web searches", &|t| some(t.searches));
    let mut text = aligned(&table, 1);

    if models.iter().any(|(_, t)| t.requests > 0) {
        let mut table = vec![[
            "MODEL",
            "PROVIDER",
            "REQUESTS",
            "INCOMPLETE",
            "INPUT",
            "CACHE HITS",
            "OUTPUT",
            "SETTLED",
            "UNKNOWN",
        ]
        .map(str::to_string)];
        for ((model, through), t) in models.iter().filter(|(_, t)| t.requests > 0) {
            table.push([
                single_line(model).to_string(),
                single_line(through).to_string(),
                grouped(t.requests),
                some(t.incomplete),
                tokens(t, t.tokens_in),
                t.cache_percent()
                    .map_or(tokens(t, None), |p| format!("{p:.1}%")),
                tokens(t, t.tokens_out),
                t.cost.settled.map_or("-".into(), |s| s.to_string()),
                some(t.cost.unknown),
            ]);
        }
        text += "\n";
        let color_mode = ColorMode::detect(std::io::stdout().is_terminal());
        let background = Background::detect();
        text += &aligned_with_model_column(&table, 2, Some(0), color_mode, background);
    }

    let mut facts: Vec<[String; 2]> = Vec::new();
    if let Some((day, n)) = busiest {
        facts.push([
            "busiest day".into(),
            format!("{}, {} requests", show_day(day), grouped(*n)),
        ]);
    }
    if let Some((n, c)) = longest {
        facts.push([
            "longest response".into(),
            format!("{} tokens, {}", grouped(n), single_line(&c.model)),
        ]);
    }
    if let Some((name, w)) = most_time {
        facts.push([
            "longest-working thread".into(),
            format!("{name}, {}", duration(w.ms)),
        ]);
    }
    if let Some((cost, name)) = costliest {
        facts.push(["most expensive thread".into(), format!("{name}, {cost}")]);
    }
    if !facts.is_empty() {
        text += "\n";
        text += &aligned(&facts, 2);
    }
    let total = &sums[sums.len() - 1];
    if total.incomplete > 0 {
        text += "\nIncomplete requests are missing from at least one sum of tokens or time: the provider didn't report \
                 the figure, no result was recorded, or the thread was deleted before Skein kept them.\n";
    }
    if total.of_unknown_origin > 0 {
        text += &format!(
            "For {} requests of deleted threads, it was not kept whether a subagent sent them.\n",
            grouped(total.of_unknown_origin)
        );
    }
    write_stdout(&text)?;
    Ok(i32::from(!missing.is_empty()))
}

/// Format a table whose first `left` columns are aligned left, and the others right.
fn aligned<const N: usize>(table: &[[String; N]], left: usize) -> String {
    aligned_with_model_column(table, left, None, ColorMode::None, Background::Unknown)
}

/// Format a table, optionally accenting data cells in `model_col` using the authoritative model
/// palette.
fn aligned_with_model_column<const N: usize>(
    table: &[[String; N]],
    left: usize,
    model_col: Option<usize>,
    color_mode: ColorMode,
    background: Background,
) -> String {
    let widths: Vec<usize> = (0..N)
        .map(|col| {
            table
                .iter()
                .map(|row| display_width(&row[col]))
                .max()
                .unwrap_or(0)
        })
        .collect();
    let mut out = String::new();
    for (row_index, row) in table.iter().enumerate() {
        let mut cells = Vec::with_capacity(N);
        for (col, (cell, width)) in row.iter().zip(&widths).enumerate() {
            let formatted = if col < left {
                pad_right(cell, *width)
            } else {
                pad_left(cell, *width)
            };
            let rendered = if row_index > 0 && model_col == Some(col) {
                paint_model_text(
                    &formatted,
                    resolve_model_accent(cell),
                    color_mode,
                    background,
                    false,
                )
            } else {
                formatted
            };
            cells.push(rendered);
        }
        let line = cells.join("  ");
        out.push_str(line.trim_end());
        out.push('\n');
    }
    out
}

fn some(n: u64) -> String {
    match n {
        0 => "-".into(),
        n => grouped(n),
    }
}

/// A number with separators, such as 1,234,567.
fn grouped(n: u64) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, d) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(d);
    }
    out
}

fn duration(ms: u64) -> String {
    match ms / 1000 {
        s @ 0..=59 => format!("{s} s"),
        s @ 60..=3599 => format!("{} min", s / 60),
        s => format!("{} h {} min", s / 3600, s % 3600 / 60),
    }
}
