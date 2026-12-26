//! `skein role`: which roles there are, what one of them can do before anybody uses it, and a way to
//! write one.

use crate::ask::{home, Fail};
use crate::setup::{find_files, first_trouble, private_folder, save};
use crate::voice::{self, note, one_line, say};
use crate::Given;
use serde_json::{json, Value};
use skein::config::{SkeinConfig, EFFORTS};
use skein::exec::POSSIBLE;
use skein::role::{self, check_name, reach, short, From, Role, PLAIN};
use skein::terms::Route;
use std::fs;
use std::path::Path;
use std::process::Command;

pub fn roles(g: &Given) -> Result<i32, Fail> {
    let config = home()?.join(".config/skein");
    let here = std::env::current_dir().map_err(|e| format!("this folder: {e}"))?;
    let changes = g.all("-s");
    if g.has("-e") && !changes.is_empty() {
        return Err(Fail::from("-e and -s do not go together").hint("skein role -h"));
    }
    if let (Some(name), true) = (g.operands.first(), g.has("-e")) {
        return edit(&config, name, g.value("-r"), &here);
    }
    if let (Some(name), true) = (g.operands.first(), !changes.is_empty() || g.value("-r").is_some()) {
        return set(&config, name, g.value("-r"), changes, &here);
    }
    if g.has("-e") || g.value("-r").is_some() || !changes.is_empty() {
        return Err(Fail::from("-e, -r and -s take the name of the role to write").hint("skein role -h"));
    }
    if let Some(name) = g.operands.first() {
        let role = role::open(&config, name, &here).map_err(|e| Fail::from(e).hint("skein role"))?;
        let rows = facts(&config, name, &role, &here);
        if g.has("-j") {
            let told = role.system_prompt.as_deref().unwrap_or("");
            let facts: Vec<Value> = rows.iter().map(|(what, is)| json!([what, is])).collect();
            let first = role.files.first().filter(|_| role.from != From::Skein);
            let page = json!({"skein_role": 1, "name": name, "facts": facts, "told": told, "file": first,
                "settings": settings(&config, name, &role), "followers": role::followers(&config, name, &here), "his": role.from == From::Him, "project": role.from == From::Project});
            return say(&format!("{page}\n")).map(|()| 0).map_err(Fail::from);
        }
        for (what, is) in rows {
            say(&format!("{what:9}{}\n", one_line(&is)))?;
        }
        let told = role.system_prompt.map_or("nothing before your words".into(), |t| voice::clean(&t));
        return say(&format!("{:9}{}\n", "told", told.replace('\n', "\n         "))).map(|()| 0).map_err(Fail::from);
    }
    let all: Vec<_> = role::all(&config, &here).into_iter().map(|n| (role::open(&config, &n, &here), n)).collect();
    if g.has("-j") {
        let usual = role::usual(&config, &here);
        let one = |(role, name): &(Result<Role, String>, String)| {
            let ok = role.as_ref().ok();
            json!({"name": one_line(name), "about": ok.map(|r| one_line(&r.line(&config, &here))), "trouble": role.as_ref().err().map(|e| one_line(e)),
                "project": ok.is_some_and(|r| r.from == From::Project), "for": ok.and_then(purpose),
                "stuck": ok.and_then(|r| r.stuck(&config, &here)).map(|e| one_line(&e).to_string()), "usual": name == usual,
                "reach": ok.map(|r| one_line(&brief_reach(r)))})
        };
        let rows: Vec<Value> = all.iter().map(one).collect();
        return say(&format!("{}\n", json!({"skein_role": 1, "roles": rows}))).map(|()| 0).map_err(Fail::from);
    }
    let wide = all.iter().map(|(_, name)| name.len()).max().unwrap_or(0);
    for (role, name) in &all {
        let what = role.as_ref().map_or_else(|e| format!("cannot be used: {e}"), |r| r.line(&config, &here));
        say(&format!("{:wide$}  {}\n", one_line(name), one_line(&what)))?;
    }
    Ok(0)
}

/// What holds for a thread in this role that begins here: as it would be, and not as the file says.
fn facts(config: &Path, name: &str, role: &Role, here: &Path) -> Vec<(&'static str, String)> {
    let mut out = Vec::new();
    out.extend(role.about.as_ref().map(|a| ("for", if role.from == From::Project { quoted(a) } else { a.clone() })));
    let files = role.files.iter().map(|f| short(f)).collect::<Vec<_>>().join(", ");
    out.push(("from", [role.origin(), files].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(": ")));
    let mut known: Option<SkeinConfig> = None;
    let mut spends = false;
    let mut routes = Vec::new();
    for route in &role.routes {
        let read = role::settings(config, name, Some(route), here);
        let read = read.and_then(|(c, _)| find_files(&c).map(|()| c));
        let words = match read {
            Ok(cfg) => {
                spends |= cfg.spends_money();
                let words = voice::route(&Route::of(route.clone(), &cfg.route));
                // The line where it stops is known only where money is spent.
                if known.as_ref().is_none_or(|k| k.stop.is_none()) {
                    known = Some(cfg);
                }
                words
            }
            Err(e) => format!("cannot be used: {}", first_trouble(&config.join("routes"), route, e)),
        };
        let first = if routes.is_empty() { " · the default" } else { "" };
        routes.push(("model", format!("{route}: {words}{first}")));
    }
    let Some(cfg) = known else {
        out.push(("files", role.reach()));
        out.extend(routes);
        return out;
    };
    match &cfg.view {
        Some(v) => {
            out.push((
                "files",
                reach(
                    &v.read.iter().map(|f| short(Path::new(f))).collect::<Vec<_>>(),
                    &v.write.iter().map(|f| short(Path::new(f))).collect::<Vec<_>>(),
                ),
            ));
            let stuck = role.stuck(config, here).map_or(String::new(), |why| format!("not here: {why}; else "));
            out.push(("commands", format!("{stuck}without a network, {} s each at most", v.timeout_seconds)));
        }
        None => out.push(("files", "sees no files and runs no commands".into())),
    }
    out.extend(routes);
    if let Some(effort) = &role.effort {
        out.push(("effort", format!("{effort}, where the model takes it")));
    }
    let limits = cfg.limits.clone().unwrap_or_default();
    let mut turn = format!("ends after {} requests", limits.max_requests);
    if cfg.view.is_some() {
        turn += &format!(", {} commands", limits.max_tool_calls);
    }
    out.push(("a turn", format!("{turn} or {} minutes", limits.max_wall_seconds.div_ceil(60))));
    if role.sends() {
        // For the first model. With another one, it can be sent as well.
        let of_first = role::settings(config, name, None, here).map(|(c, _)| c.helpers).unwrap_or_default();
        let on = of_first.iter().map(|o| o.route.as_str()).collect::<Vec<_>>().join(", ");
        out.push((
            "helpers",
            match on.is_empty() || limits.max_helper_requests == 0 {
                true => "none".into(),
                false => format!("on {on}, {} requests a turn for all together", limits.max_helper_requests),
            },
        ));
    }
    out.push((
        "the web",
        match cfg.web {
            true => "helpers may read public pages: those you wrote the address of, and links from there. Such a one sees none of your files".into(),
            false => "not reached".into(),
        },
    ));
    out.push((
        "search",
        match &cfg.search {
            Some(s) => format!(
                "helpers may search with {}, {} a turn for all together. What they write goes there, made of your words \
                 and of what is public; it {}. The price is ${} each by your settings of {}, and it reports none",
                s.who(),
                skein::spend::searches(limits.max_searches),
                s.keeps(),
                s.price_usd,
                s.checked_on
            ),
            None => "none".into(),
        },
    ));
    if spends || cfg.search.is_some() {
        let stop = cfg.stop.as_ref().map_or(("1.00", "5.00"), |s| (&s.warn_usd, &s.stop_usd));
        out.push(("money", format!("a thread warns at ${} and stops at ${}, by estimate", stop.0, stop.1)));
    }
    out
}

/// Whatever a project says of its own role stands in quotes, or it could pass for what is known here.
fn quoted(words: &str) -> String {
    format!("“{}”", words.replace(['“', '”'], "'"))
}

/// What it is for, in a line of a list.
fn purpose(r: &Role) -> Option<String> {
    let first = |t: &String| t.trim().split_inclusive(['.', '\n']).next().unwrap_or("").trim().to_string();
    let words = r.about.clone().or(r.system_prompt.as_ref().map(first)).filter(|w| !w.is_empty())?;
    let words = one_line(&words).to_string();
    Some(if r.from == From::Project { quoted(&words) } else { words })
}

/// What it does with files, for a column.
fn brief_reach(r: &Role) -> String {
    let files = match r.parts().0 {
        None => "no files",
        Some(v) if v.write.iter().any(|f| f == ".") => "changes files",
        Some(v) if !v.write.is_empty() => "changes some files",
        Some(_) => "reads files",
    };
    let out = if r.goes_out() { ", the web" } else { "" };
    format!("{files}{out}")
}

/// The names of the search services he has.
fn services(config: &Path) -> Vec<String> {
    crate::setup::names(&config.join("search"))
}

/// What can be set in a role without an editor, in the order it is read: what it is, what holds now, and the choices
/// with what each means. `skein role -s KEY=VALUE` takes the same words. `many`: any number of them, each by itself.
fn settings(config: &Path, name: &str, role: &Role) -> Vec<Value> {
    let (view, limits, stop, helpers) = role.parts();
    let mut out = Vec::new();
    let mut row = |group: &str, key: &str, label: &str, is: String, all: Vec<(String, String, bool)>| {
        let all: Vec<Value> =
            all.into_iter().map(|(v, means, on)| json!({"value": v, "means": one_line(&means), "on": on})).collect();
        let many = key == "routes";
        out.push(
            json!({"group": group, "key": key, "label": label, "is": one_line(&is), "choices": all, "many": many}),
        );
    };
    let s = |t: &str| t.to_string();
    let here = |all: &[String]| all.iter().any(|f| f == ".");
    let writes = view.is_some_and(|v| !v.write.is_empty());
    row(
        "What it may do",
        "files",
        "files",
        role.reach(),
        vec![
            (s("none"), s("sees no files and runs no commands"), view.is_none()),
            (s("read"), s("commands read this folder and change nothing"), view.is_some() && !writes),
            (
                s("change"),
                s("commands may also change the files of this folder. Each turn can be undone"),
                view.is_some_and(|v| here(&v.write)),
            ),
        ],
    );
    let yes = "helpers may read public pages, and then see none of your files";
    row(
        "What it may do",
        "web",
        "the web",
        s(if role.web { yes } else { "not reached" }),
        vec![(s("off"), s("nobody reaches it"), !role.web), (s("on"), s(yes), role.web)],
    );
    let has = services(config);
    if !has.is_empty() || role.search.is_some() {
        let mut all = vec![(s("off"), s("nobody searches"), role.search.is_none())];
        all.extend(has.into_iter().map(|n| {
            let on = role.search.as_ref() == Some(&n);
            let who = role::search_file(config, &n).map_or(n.clone(), |x| x.who());
            (n, format!("helpers may search with {who}. What they write goes there"), on)
        }));
        let is = role.search.as_ref().map_or("none".into(), |n| format!("helpers may search with {n}"));
        row("What it may do", "search", "search", is, all);
    }
    // Every route he has: those it names first, in their order.
    let words = |n: &String| match role::route_file(config, n) {
        Some(r) => {
            let price = r.price.as_ref().filter(|_| r.spends_money()).map(|p| format!(" · {}", p.words()));
            voice::route(&Route::of(n.clone(), &r)) + &price.unwrap_or_default()
        }
        None => "its route file cannot be read".into(),
    };
    let more = crate::setup::names(&config.join("routes")).into_iter().filter(|n| !role.routes.contains(n));
    let all: Vec<String> = role.routes.iter().cloned().chain(more).collect();
    row(
        "Who answers",
        "routes",
        "models",
        role.routes.join(", "),
        all.iter().map(|n| (n.clone(), words(n), role.routes.contains(n))).collect(),
    );
    row(
        "Who answers",
        "default",
        "used unless you choose",
        role.routes.first().cloned().unwrap_or_default(),
        role.routes.iter().enumerate().map(|(i, n)| (n.clone(), words(n), i == 0)).collect(),
    );
    let mut efforts = vec![(s("default"), s("what the route says"), role.effort.is_none())];
    efforts.extend(EFFORTS.iter().map(|e| (s(e), String::new(), role.effort.as_deref() == Some(e))));
    row(
        "Who answers",
        "effort",
        "effort",
        role.effort.as_ref().map_or("what the route says".into(), |e| format!("{e}, where the model takes it")),
        efforts,
    );
    if role.sends() {
        let auto = "the one that answers, and all that are not paid by use";
        let mut all = vec![
            (s("auto"), s(auto), helpers.is_none()),
            (s("none"), s("the model sends no helpers"), helpers.is_some_and(<[String]>::is_empty)),
        ];
        all.extend(
            role.routes
                .iter()
                .map(|n| (n.clone(), format!("only {}", words(n)), helpers == Some(std::slice::from_ref(n)))),
        );
        let is = match helpers {
            None => s(auto),
            Some([]) => s("none"),
            Some(some) => format!("only {}", some.join(", ")),
        };
        row("Who answers", "helpers", "helpers", is, all);
    }
    // What stands there now is always among them.
    let numbers = |of: &[u64], now: u64, unit: &str| -> Vec<(String, String, bool)> {
        let mut of = of.to_vec();
        of.push(now);
        of.sort_unstable();
        of.dedup();
        of.into_iter().map(|n| (n.to_string(), format!("{n} {unit}"), n == now)).collect()
    };
    let minutes = limits.max_wall_seconds.div_ceil(60);
    let mut turn = |key: &str, label: &str, now: u64, of: &[u64], unit: &str| {
        row("When a turn ends", key, label, format!("after {now} {unit}"), numbers(of, now, unit));
    };
    turn("minutes", "time", minutes, &[5, 10, 30, 60, 120, 480], "minutes");
    turn("requests", "requests", limits.max_requests.into(), &[10, 20, 40, 80, 200], "requests");
    if view.is_some() {
        turn("commands", "commands", limits.max_tool_calls.into(), &[20, 40, 80, 200, 500], "commands");
    }
    if role.routes.iter().filter_map(|n| role::route_file(config, n)).any(|r| r.spends_money()) {
        let money = |of: &[&str], now: &String, what: &str| {
            let mut of: Vec<String> = of.iter().map(|n| s(n)).collect();
            if !of.contains(now) {
                of.push(now.clone());
            }
            of.sort_by(|a, b| a.parse::<f64>().unwrap_or(0.0).total_cmp(&b.parse().unwrap_or(0.0)));
            of.into_iter().map(|n| (n.clone(), format!("{what} at ${n}, by estimate"), n == *now)).collect::<Vec<_>>()
        };
        let group = "What a thread may cost";
        let is = |what: &str, n: &String| format!("at ${n}, by estimate{what}");
        let all = money(&["0.10", "0.50", "1.00", "5.00"], &stop.warn_usd, "warns");
        row(group, "warn", "warns", is("", &stop.warn_usd), all);
        let all = money(&["0.50", "1.00", "5.00", "10.00", "20.00"], &stop.stop_usd, "stops");
        row(group, "stop", "stops", is(". Only a limit on the provider's key is a real cap", &stop.stop_usd), all);
    }
    // Whoever chooses one of these gives the role more than it had: that is compared, and not guessed from the setting.
    let own = fs::read_to_string(config.join(format!("roles/{name}.json")));
    let own = own.unwrap_or_else(|_| begins_as(name));
    for r in &mut out {
        let (key, many) = (r["key"].as_str().unwrap_or("").to_string(), r["many"] == true);
        for c in r["choices"].as_array_mut().into_iter().flatten() {
            let value = c["value"].as_str().unwrap_or("").to_string();
            let wanted = match (many, c["on"] == true) {
                (false, true) => continue,
                (false, false) => value,
                // One of several is taken away or comes last, and the others stay.
                (true, true) => role.routes.iter().filter(|n| **n != value).cloned().collect::<Vec<_>>().join(","),
                (true, false) => format!("{},{value}", role.routes.join(",")),
            };
            // What cannot be told is told when it is tried.
            let then = with(config, name, &own, &key, &wanted).and_then(|t| role::would_be(config, name, &t, None));
            let gains = then.map_or(Vec::new(), |then| gains_of(config, role, &then));
            c["grows"] = if gains.is_empty() { Value::Null } else { json!(one_line(&gains.join("; "))) };
        }
    }
    out
}

/// What a role may do that it could not before, in words: see or change files, reach somebody, spend.
fn gains_of(config: &Path, old: &Role, new: &Role) -> Vec<String> {
    let mut out = Vec::new();
    let ((had, was, stop, _), (view, limits, stops, _)) = (old.parts(), new.parts());
    let place = |f: &String| if f == "." { "this folder".into() } else { short(Path::new(f)) };
    let files = |v: Option<&skein::config::ViewConfig>, all: bool| -> Vec<String> {
        let read = v.iter().filter(|_| all).flat_map(|v| &v.read);
        v.iter().flat_map(|v| &v.write).chain(read).map(place).collect()
    };
    let new_ones = |all: bool| {
        let known = files(had, all);
        files(view, all).into_iter().filter(|f| !known.contains(f)).collect::<Vec<_>>()
    };
    let writes = new_ones(false);
    let reads: Vec<String> = new_ones(true).into_iter().filter(|f| !writes.contains(f)).collect();
    if !reads.is_empty() {
        out.push(format!("its commands may read {}", reads.join(", ")));
    }
    if !writes.is_empty() {
        out.push(format!("its commands may change {}", writes.join(", ")));
    }
    if new.web && !old.web {
        out.push("its helpers may read public pages, and then see none of your files".into());
    }
    if let Some(n) = new.search.as_ref().filter(|n| old.search.as_ref() != Some(n)) {
        let who = role::search_file(config, n).map_or(n.clone(), |x| x.who());
        out.push(format!("its helpers may search with {who}, and what they write goes there"));
    }
    let words = |n: &String| {
        let words = role::route_file(config, n).map(|r| voice::route(&Route::of(n.clone(), &r)));
        words.map_or(n.clone(), |w| format!("{n}: {w}"))
    };
    let paid = |n: &String| role::route_file(config, n).is_some_and(|r| r.spends_money());
    for n in new.routes.iter().filter(|n| !old.routes.contains(n)) {
        out.push(format!("what its threads hold may go to {}", words(n)));
    }
    if let Some(n) = new.routes.first().filter(|n| old.routes.first() != Some(n) && paid(n)) {
        out.push(format!("unless you choose, {n} answers, paid per request"));
    }
    let mut helps: Vec<String> = Vec::new();
    for own in new.routes.iter().filter(|n| old.routes.contains(n)) {
        let before = old.paid_helpers(config, own);
        helps.extend(new.paid_helpers(config, own).into_iter().filter(|n| !before.contains(n)));
    }
    helps.sort();
    helps.dedup();
    if !helps.is_empty() {
        out.push(format!("its helpers may go by {}, paid per request", helps.join(", ")));
    }
    let mut longer = |now: u64, then: u64, unit: &str| {
        if then > now {
            out.push(format!("a turn may take {then} {unit} and not {now}"));
        }
    };
    longer(was.max_wall_seconds.div_ceil(60), limits.max_wall_seconds.div_ceil(60), "minutes");
    longer(was.max_requests.into(), limits.max_requests.into(), "requests");
    longer(was.max_tool_calls.into(), limits.max_tool_calls.into(), "commands");
    let more = |a: &str, b: &str| b.parse::<f64>().unwrap_or(0.0) > a.parse::<f64>().unwrap_or(0.0);
    if more(&stop.warn_usd, &stops.warn_usd) {
        out.push(format!("a thread warns only at ${} and not at ${}", stops.warn_usd, stop.warn_usd));
    }
    if more(&stop.stop_usd, &stops.stop_usd) {
        out.push(format!("a thread stops only at ${} and not at ${}, by estimate", stops.stop_usd, stop.stop_usd));
    }
    out
}

/// Change some settings of a role of his. One that comes with Skein is made his by it, and one that is not there is
/// made from the one that `like` names. Everything is tried before a letter is written.
fn set(config: &Path, name: &str, like: Option<&str>, changes: &[String], here: &Path) -> Result<i32, Fail> {
    check_name("role", name)?;
    let folder = config.join("roles");
    let (json, md) = (folder.join(format!("{name}.json")), folder.join(format!("{name}.md")));
    let old = fs::read_to_string(&json).ok();
    let mut words = fs::read_to_string(&md).ok();
    let is_his = old.is_some() || words.is_some();
    if is_his && like.is_some() {
        return Err(format!("role {name} is there already; -r is for a new one").into());
    }
    let is_there = role::open(config, name, here).map(|r| r.from);
    let mut new_words = false;
    let before = match (&old, is_there) {
        (Some(text), _) => text.clone(),
        (None, _) if is_his => begins_as(name),
        (None, Ok(From::Project)) => {
            return Err(Fail::from(format!("role {name} belongs to this project, and only its files change it"))
                .hint(format!("skein role -r {PLAIN} NAME")))
        }
        (None, Ok(_)) if like.is_none() => {
            words = role::words(config, name, here);
            new_words = words.is_some();
            begins_as(name)
        }
        (None, Ok(_)) => return Err(format!("there is a role {name} already; give the new one another name").into()),
        (None, Err(e)) => {
            let like = like.ok_or_else(|| Fail::from(e).hint(format!("skein role -r {PLAIN} {name}")))?;
            if !folder.join(format!("{like}.json")).exists() {
                return Err(Fail::from(format!("you have no role {like:?} that it could be like")).hint("skein role"));
            }
            // One that is itself like another is copied as it stands: it may reach less than that one.
            let text = fs::read_to_string(folder.join(format!("{like}.json"))).unwrap_or_default();
            if serde_json::from_str::<Value>(&text).is_ok_and(|v| v["like"].is_string()) {
                words = role::words(config, like, here);
                new_words = words.is_some();
                text
            } else {
                like_only(like)
            }
        }
    };
    let mut text = before.clone();
    for change in changes {
        let (key, value) = change
            .split_once('=')
            .ok_or_else(|| Fail::from(format!("{change:?} is not setting=value")).hint("skein role -h"))?;
        text = with(config, name, &text, key, value).map_err(|e| Fail::from(format!("role {name:?}: {e}")))?;
    }
    if text == before && is_his {
        return check(config, name, here);
    }
    role::try_out(config, name, &text, words.clone(), here)?;
    if let Some((other, why)) = role::breaks(config, name, &text, here) {
        return Err(Fail::from(format!("{other} is like {name} and could not be used any more: {why}"))
            .hint(format!("skein role {other}")));
    }
    private_folder(&folder)?;
    if let Some(words) = words.filter(|_| new_words) {
        save(&md, &words, None)?;
    }
    match old {
        Some(old) => crate::add::change(&json, &old, Some(text), "change it")?,
        None => save(&json, &text, None)?,
    }
    check(config, name, here)
}

/// The text of his file with one setting changed.
fn with(config: &Path, name: &str, text: &str, key: &str, value: &str) -> Result<String, String> {
    let own: Value = serde_json::from_str(text).map_err(|e| format!("its file cannot be read: {e}"))?;
    let from = own["like"].as_str().map(|l| config.join(format!("roles/{l}.json")));
    let there = from.and_then(|f| fs::read_to_string(f).ok()).and_then(|t| serde_json::from_str(&t).ok());
    let there: Value = there.unwrap_or_default();
    // As it holds now, wherever it is said.
    let now = |k: &str| own.get(k).unwrap_or(&there[k]).clone();
    let list = |v: &str| v.split(',').map(str::trim).filter(|n| !n.is_empty()).map(str::to_string).collect::<Vec<_>>();
    let known = |n: &String| match role::route_file(config, n) {
        Some(_) => Ok(()),
        None => Err(format!("there is no route {n:?} that can be read")),
    };
    let on = || match value {
        "on" => Ok(true),
        "off" => Ok(false),
        _ => Err(format!("{key} is on or off, not {value:?}")),
    };
    let part = |object: &str, field: &str, new: Value| {
        let mut all = own[object].as_object().cloned().unwrap_or_default();
        all.insert(field.into(), new);
        (object.to_string(), Value::Object(all))
    };
    let count = || value.parse::<u64>().map_err(|_| format!("{key} is a number, not {value:?}"));
    let (field, new) = match key {
        "files" => {
            let mut view = now("view").as_object().cloned().unwrap_or_default();
            let mut held = |what: &str, wanted: bool| {
                let mut all = view.get(what).and_then(Value::as_array).cloned().unwrap_or_default();
                if wanted && !all.iter().any(|f| f == ".") {
                    all.insert(0, json!("."));
                }
                view.insert(what.into(), json!(all));
            };
            match value {
                "none" => ("view".into(), Value::Null),
                "read" => {
                    held("read", true);
                    view.remove("write");
                    ("view".into(), Value::Object(view))
                }
                "change" => {
                    held("read", true);
                    held("write", true);
                    ("view".into(), Value::Object(view))
                }
                _ => return Err(format!("files is none, read or change, not {value:?}")),
            }
        }
        "routes" => {
            let all = list(value);
            if all.is_empty() {
                return Err("it needs one model at least".into());
            }
            all.iter().try_for_each(known)?;
            ("routes".into(), json!(all))
        }
        "default" => {
            let mut all: Vec<String> = serde_json::from_value(now("routes")).unwrap_or_default();
            let at = all.iter().position(|n| n == value).ok_or(format!("{value:?} is not among its models"))?;
            let first = all.remove(at);
            all.insert(0, first);
            ("routes".into(), json!(all))
        }
        "effort" if value == "default" => ("effort".into(), Value::Null),
        "effort" if EFFORTS.contains(&value) => ("effort".into(), json!(value)),
        "effort" => return Err(format!("an effort is default, {}, not {value:?}", EFFORTS.join(", "))),
        "helpers" => (
            "helpers".into(),
            match value {
                "auto" => Value::Null,
                "none" => json!([]),
                _ => json!(list(value)),
            },
        ),
        "web" | "search" if !POSSIBLE && value != "off" => {
            return Err("nobody can be sent to the web here: what helpers bring is looked through by commands, and \
                        those run only on macOS"
                .into())
        }
        "web" => ("web".into(), json!(on()?)),
        "search" if value == "off" => ("search".into(), Value::Null),
        "search" => ("search".into(), json!(value)),
        "minutes" => part("limits", "max_wall_seconds", json!(count()?.saturating_mul(60))),
        "requests" => part("limits", "max_requests", json!(count()?)),
        "commands" => part("limits", "max_tool_calls", json!(count()?)),
        "warn" => part("stop", "warn_usd", json!(value)),
        "stop" => part("stop", "stop_usd", json!(value)),
        "about" => ("about".into(), json!(value)),
        _ => {
            return Err(format!(
                "there is no setting {key:?}; there are files, web, search, routes, default, effort, helpers, minutes, \
                 requests, commands, warn, stop and about"
            ))
        }
    };
    crate::add::with_value(text, &field, &new)
        .ok_or(format!("its file has a form that only you can change: {name}.json"))
}

/// The settings of a role that says nothing else.
fn like_only(like: &str) -> String {
    format!("{{\n  \"like\": {}\n}}\n", json!(like))
}

/// Those that one has of itself, before he changes any.
fn begins_as(name: &str) -> String {
    role::base(name).map_or_else(|| like_only(PLAIN), str::to_string)
}

/// What a new one begins as.
const BLANK: &str = "# What it is for, in a few words\n\nWhat the model is told.\n";

/// Hand a role of his to his editor. One that is not his yet is written from the one there is by that
/// name, or from nothing.
fn edit(config: &Path, name: &str, like: Option<&str>, here: &Path) -> Result<i32, Fail> {
    check_name("role", name)?;
    let folder = config.join("roles");
    let [json, md] = ["json", "md"].map(|end| folder.join(format!("{name}.{end}")));
    if json.exists() || md.exists() {
        if let Some(like) = like {
            return Err(format!(
                "role {name} is there already; what it is like stands in {}: \"like\": {like:?}",
                short(&json)
            )
            .into());
        }
        open(if md.exists() { &md } else { &json })?;
        return check(config, name, here);
    }
    if !folder.join(format!("{PLAIN}.json")).exists() {
        return Err(Fail::from("there are no roles yet that another could be like").hint("skein config"));
    }
    let like = like.unwrap_or(PLAIN);
    if !folder.join(format!("{like}.json")).exists() {
        return Err(Fail::from(format!("you have no role {like:?} that it could be like")).hint("skein role"));
    }
    private_folder(&folder)?;
    let begin = role::words(config, name, here).unwrap_or(BLANK.into());
    save(&md, &begin, None)?;
    let reach = like_only(like);
    let made = if like == PLAIN { None } else { Some(&json) };
    if let Some(json) = made {
        save(json, &reach, None)?;
    }
    let opened = open(&md);
    // Nobody wants a role that says what the blank one says.
    let as_made = |file: &Path, was: &str| fs::read_to_string(file).is_ok_and(|now| now == was);
    let untouched = as_made(&md, &begin) && made.is_none_or(|json| as_made(json, &reach));
    if untouched && (opened.is_err() || begin == BLANK || made.is_none()) {
        for file in [Some(&md), made].into_iter().flatten() {
            let _ = fs::remove_file(file);
        }
        opened?;
        note("nothing was changed, so there is no new role. An editor that returns at once has to be told to wait, as in EDITOR='code --wait'");
        return Ok(1);
    }
    // What he wrote stays, however his editor ended.
    opened?;
    check(config, name, here)
}

/// As git finds it. The words can hold options, so a shell reads them.
fn open(file: &Path) -> Result<(), Fail> {
    let set = |v| std::env::var(v).ok().filter(|e| !e.trim().is_empty());
    let editor = set("VISUAL").or_else(|| set("EDITOR")).unwrap_or_else(|| "vi".into());
    let done = Command::new("/bin/sh").args(["-c", &format!("{editor} \"$1\""), "sh"]).arg(file).status();
    match done {
        Ok(s) if s.success() => Ok(()),
        _ => Err(format!("the editor {editor:?} did not end well").into()),
    }
}

/// What he wrote stays, but he hears at once if it cannot be used.
fn check(config: &Path, name: &str, here: &Path) -> Result<i32, Fail> {
    let role = role::open(config, name, here)?;
    role::settings(config, name, None, here)?;
    say(&format!("{name}  {}\n", one_line(&role.line(config, here)))).map(|()| 0).map_err(Fail::from)
}
