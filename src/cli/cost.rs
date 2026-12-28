//! `skein cost`: the usage of all stored threads by day, model and provider. Settled costs, unreported costs
//! and subscription usage are listed separately and never added together.

use super::args::Arguments;
use super::error::Fail;
use super::output::write_stdout;
use super::threads::thread_sites;
use serde_json::{json, Value};
use skein::accounting::{self, Sum, UNDATED};
use std::collections::BTreeMap;

pub fn cost(g: &Arguments) -> Result<i32, Fail> {
    let sites = thread_sites()?;
    let (all, missing) = accounting::all_calls(&sites, |_, _| {})?;
    let (mut rows, mut total) = (BTreeMap::<(&str, &str, &str), Sum>::new(), Sum::default());
    for call in all.values().flatten() {
        rows.entry((&call.day, &call.model, &call.through))
            .or_default()
            .add(call)?;
        total.add(call)?;
    }
    // Entries without a date are older than all others.
    let (old, dated): (Vec<_>, Vec<_>) = rows.iter().partition(|((day, ..), _)| *day == UNDATED);
    let rows = old.into_iter().chain(dated);
    if g.has_flag("-j") {
        let row = |((day, model, through), sum): (&(&str, &str, &str), &Sum)| json!({"day": Some(day).filter(|d| **d != UNDATED), "model": model, "through": through, "sum": sum.fields()});
        let rows: Vec<Value> = rows.map(row).collect();
        let all =
            json!({"skein_cost": 1, "rows": rows, "total": total.fields(), "missing": missing});
        write_stdout(&format!("{all}\n"))?;
        return Ok(i32::from(!missing.is_empty()));
    }
    missing
        .iter()
        .for_each(|what| eprintln!("{}", Fail::from(what.as_str())));
    let mut table =
        vec![["DAY", "MODEL", "THROUGH", "SETTLED", "UNKNOWN", "PLAN"].map(str::to_string)];
    let line = |day: &str, model: &str, through: &str, sum: &Sum| {
        let [settled, unknown, plan] = sum.cells();
        [
            day.to_string(),
            model.to_string(),
            through.to_string(),
            settled,
            unknown,
            plan,
        ]
    };
    table.extend(rows.map(|((day, model, through), sum)| line(day, model, through, sum)));
    table.push(line("total", "", "", &total));
    let wide = |i: usize| {
        table
            .iter()
            .map(|r| r[i].chars().count())
            .max()
            .unwrap_or(0)
    };
    let (m, t, s) = (wide(1), wide(2), wide(3));
    let text: String = table
        .iter()
        .map(|[day, model, through, settled, unknown, plan]| {
            format!("{day:10}  {model:m$}  {through:t$}  {settled:>s$}  {unknown:>7}  {plan:>5}\n")
        })
        .collect();
    write_stdout(&text)?;
    Ok(i32::from(!missing.is_empty()))
}
