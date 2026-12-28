//! `skein cost`: the usage of all stored threads by day, model and provider. Settled costs, unreported costs
//! and subscription usage are listed separately and never added together.

use crate::ask::{state_folder, Fail};
use crate::desk::{part, places, when};
use crate::voice::{one_line, say};
use crate::Given;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use skein::config::is_loopback_base_url;
use skein::durability::durable_sync_dir;
use skein::events::plain;
use skein::http_client::{Api, ReplyStatus};
use skein::journal::{self, Effect, ModelRequest, Outcome, Record, Thread};
use skein::money::{BillingOutcome, PicoUsd};
use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::io::Write;
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::{Path, PathBuf};

/// The day of requests recorded by older versions, which did not store the time.
const UNDATED: &str = "undated";

/// A request that was sent or may have been sent.
#[derive(Serialize, Deserialize)]
struct Call {
    day: String,
    model: String,
    /// The provider. Not recorded by older versions.
    #[serde(default)]
    through: String,
    /// `None` if no result was recorded.
    billing: Option<BillingOutcome>,
    on_a_plan: bool,
}

#[derive(Default)]
struct Sum {
    settled: Option<PicoUsd>,
    unknown: u64,
    plan: u64,
}

impl Sum {
    fn add(&mut self, c: &Call) -> Result<(), String> {
        let known = match &c.billing {
            Some(BillingOutcome::Settled { cost_picos }) => *cost_picos,
            Some(BillingOutcome::VerifiedZero { .. }) => PicoUsd::ZERO,
            Some(BillingOutcome::NotMetered) => {
                self.plan += 1;
                return Ok(());
            }
            None if c.on_a_plan => {
                self.plan += 1;
                return Ok(());
            }
            None | Some(BillingOutcome::Unknown { .. }) => {
                self.unknown += 1;
                return Ok(());
            }
        };
        self.settled = Some(self.settled.unwrap_or_default().checked_add(known)?);
        Ok(())
    }

    fn fields(&self) -> Value {
        json!({"settled": self.settled.map(|s| s.to_string()), "unknown": self.unknown, "plan": self.plan})
    }

    fn cells(&self) -> [String; 3] {
        let some = |n: u64| {
            if n == 0 {
                "-".to_string()
            } else {
                n.to_string()
            }
        };
        [
            self.settled.map_or("-".to_string(), |s| s.to_string()),
            some(self.unknown),
            some(self.plan),
        ]
    }
}

/// Collect the requests of a thread. A fork contains copies of the original's requests, which are identified
/// by their ID. If only one copy has a recorded result, that one is used.
fn calls(records: &[Record], times: &[Option<u64>], all: &mut Calls) {
    let mut open: HashMap<&str, (&ModelRequest, String)> = HashMap::new();
    let mut searches: HashMap<&str, Call> = HashMap::new();
    let day = |at: &Option<u64>| at.map_or(UNDATED.to_string(), |at| when(at)[..10].to_string());
    for (r, at) in records.iter().zip(times) {
        match r {
            Record::Intent {
                id,
                effect: Effect::Model(m),
            } => {
                // Older records have no time.
                open.insert(id, (m, day(at)));
            }
            Record::Receipt {
                id,
                outcome: Outcome::Model(reply),
                ..
            } => {
                if let Some((m, day)) = open.remove(id.as_str()) {
                    let sent = reply.status != ReplyStatus::NotSent;
                    count(
                        all,
                        id.clone(),
                        sent.then(|| call(m, day, Some(reply.billing.clone()))),
                    );
                }
            }
            Record::Intent {
                id,
                effect: Effect::Search(s),
            } => {
                let through = one_line(&format!(
                    "{} at {}",
                    s.by,
                    s.url.split('/').nth(2).unwrap_or(&s.url)
                ));
                let (day, model) = (day(at), "web search".to_string());
                searches.insert(
                    id,
                    Call {
                        day,
                        model,
                        through,
                        billing: None,
                        on_a_plan: false,
                    },
                );
            }
            Record::Receipt {
                id,
                outcome: Outcome::Search(end),
                ..
            } => {
                if let Some(mut c) = searches.remove(id.as_str()) {
                    let reason = "the service reports no price".to_string();
                    c.billing = Some(BillingOutcome::Unknown {
                        reason,
                        reported_cost_picos: None,
                    });
                    count(all, id.clone(), end.sent.then_some(c));
                }
            }
            _ => {}
        }
    }
    for (id, (m, day)) in open {
        count(all, id.to_string(), Some(call(m, day, None)));
    }
    searches
        .into_iter()
        .for_each(|(id, c)| count(all, id.to_string(), Some(c)));
}

fn call(m: &ModelRequest, day: String, billing: Option<BillingOutcome>) -> Call {
    let model = one_line(m.params["model"].as_str().unwrap_or("unknown model"));
    let host = m.base_url.split('/').nth(2).unwrap_or(&m.base_url);
    // Only the providers named in the request can answer it, so they also identify the recipient if the
    // response was lost.
    let named = m.params["provider"]["only"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|p| p.as_str());
    let named = named.collect::<Vec<_>>().join(", ");
    let through = match m.api {
        Api::Responses => "ChatGPT plan".to_string(),
        Api::ClaudeCode => "Claude plan".to_string(),
        Api::Chat if is_loopback_base_url(&m.base_url) => "this computer".to_string(),
        Api::Chat if named.is_empty() => one_line(host).to_string(),
        Api::Chat => one_line(&format!("{named} at {host}")).to_string(),
    };
    Call {
        day,
        model,
        through,
        billing,
        on_a_plan: !m.may_cost(),
    }
}

/// The file for requests of deleted threads. It contains the date, model and cost of each, but no text.
fn spent() -> Result<PathBuf, String> {
    Ok(state_folder()?.join("spent"))
}

type Calls = HashMap<String, Option<Call>>;

/// Count a request once, even if it exists in several threads, and prefer the copy with a recorded result.
/// `None`: the request was never sent.
fn count(all: &mut Calls, id: String, call: Option<Call>) {
    let open = |c: &Option<Call>| c.as_ref().is_some_and(|c| c.billing.is_none());
    if all.get(&id).is_none_or(open) {
        all.insert(id, call);
    }
}

fn read_spent(file: &Path) -> Result<Calls, String> {
    let text = fs::read(file).map_err(|e| format!("{}: {e}", file.display()))?;
    serde_json::from_slice(&text).map_err(|e| format!("{}: {e}", file.display()))
}

/// Save the costs of a thread before it is deleted. A copy with the same ID may contain other requests.
pub fn keep(t: &Thread) -> Result<(), String> {
    let dir = spent()?;
    let file = dir.join(format!("{}.json", t.id()));
    let bad = |e: std::io::Error| format!("failed to save its cost: {}: {e}", file.display());
    let mut all = if file.exists() {
        read_spent(&file)?
    } else {
        Calls::new()
    };
    calls(&t.records, &t.times, &mut all);
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(&dir)
        .map_err(bad)?;
    let part = file.with_extension("part");
    let mut f = fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .open(&part)
        .map_err(bad)?;
    f.write_all(
        serde_json::to_string(&all)
            .map_err(|e| e.to_string())?
            .as_bytes(),
    )
    .map_err(bad)?;
    f.sync_all()
        .and_then(|()| fs::rename(&part, &file))
        .map_err(bad)?;
    durable_sync_dir(&dir).map(|_| ()).map_err(bad)
}

/// Add the requests of deleted threads. Returns a description of anything that couldn't be read.
fn deleted(all: &mut Calls) -> Vec<String> {
    let files = spent().map(|dir| {
        fs::read_dir(dir)
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
    });
    let files = match files {
        Ok(files) => files.filter(|p| p.extension().is_some_and(|e| e == "json")),
        Err(e) => return vec![e],
    };
    let mut missing = Vec::new();
    for file in files {
        match read_spent(&file) {
            Ok(some) => some.into_iter().for_each(|(id, c)| count(all, id, c)),
            Err(e) => missing.push(e),
        }
    }
    missing
}

pub fn cost(g: &Given) -> Result<i32, Fail> {
    // `missing`: the threads and records that could not be included.
    let (mut all, mut missing) = (Calls::new(), Vec::new());
    let places = places()?;
    for p in &places {
        let trouble = match journal::read(&p.dir) {
            Ok((t, tail)) => {
                calls(&t.records, &t.times, &mut all);
                part(&tail).filter(|_| journal::in_use(&p.dir) != Ok(true))
            }
            // The thread was deleted in the meantime, and is counted below.
            Err(_) if !p.dir.exists() => None,
            Err(e) => Some(e),
        };
        if let Some(why) = trouble {
            missing.push(format!(
                "{} is not completely included: {}",
                p.typed(),
                plain(&why)
            ));
        }
    }
    for why in deleted(&mut all) {
        missing.push(format!(
            "deleted threads are not completely included: {}",
            plain(&why)
        ));
    }
    let (mut rows, mut total) = (BTreeMap::<(&str, &str, &str), Sum>::new(), Sum::default());
    for c in all.values().flatten() {
        rows.entry((&c.day, &c.model, &c.through))
            .or_default()
            .add(c)?;
        total.add(c)?;
    }
    // Entries without a date are older than all others.
    let (old, dated): (Vec<_>, Vec<_>) = rows.iter().partition(|((day, ..), _)| *day == UNDATED);
    let rows = old.into_iter().chain(dated);
    if g.has("-j") {
        let row = |((day, model, through), sum): (&(&str, &str, &str), &Sum)| json!({"day": Some(day).filter(|d| **d != UNDATED), "model": model, "through": through, "sum": sum.fields()});
        let rows: Vec<Value> = rows.map(row).collect();
        let all =
            json!({"skein_cost": 1, "rows": rows, "total": total.fields(), "missing": missing});
        say(&format!("{all}\n"))?;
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
    say(&text)?;
    Ok(i32::from(!missing.is_empty()))
}
