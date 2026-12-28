//! `skein role`: list roles, show what a role can do before it is used, and create or change roles.

use super::args::Arguments;
use super::error::Fail;
use super::files::{private_folder, save};
use super::output::{self, single_line, write_stderr, write_stdout};
use super::paths::{home, state_folder};
use super::prompt::ask_to_confirm;
use super::routes::{find_files, route_problem};
use super::threads::is_interactive;
use serde::Serialize;
use serde_json::{json, Value};
use skein::config::{ViewConfig, EFFORTS};
use skein::events::plain;
use skein::role::{self, check_name, reach, short, From, Role, PLAIN};
use skein::run::RunConfig;
use skein::sandbox::SANDBOX_AVAILABLE;
use skein::terms::Route;
use std::fs;
use std::path::Path;
use std::process::Command;

pub fn roles(g: &Arguments) -> Result<i32, Fail> {
    let config = home()?.join(".config/skein");
    let here = std::env::current_dir().map_err(|e| format!("current directory: {e}"))?;
    let changes = g.values_of("-s");
    if g.has_flag("-e") && !changes.is_empty() {
        return Err(Fail::from("-e and -s can't be combined").hint("skein role -h"));
    }
    if let (Some(name), true) = (g.operands.first(), g.has_flag("-e")) {
        if g.has_flag("-j") {
            return edit_json(&config, name, g.value("-r"), &here);
        }
        return edit(&config, name, g.value("-r"), &here);
    }
    if let (Some(name), true) = (
        g.operands.first(),
        !changes.is_empty() || g.value("-r").is_some(),
    ) {
        return set(&config, name, g.value("-r"), changes, &here);
    }
    if g.has_flag("-e") || g.value("-r").is_some() || !changes.is_empty() {
        return Err(Fail::from("-e, -r and -s require the name of a role").hint("skein role -h"));
    }
    if let Some(name) = g.operands.first() {
        let role =
            role::open(&config, name, &here).map_err(|e| Fail::from(e).hint("skein role"))?;
        let rows = facts(&config, name, &role, &here);
        if g.has_flag("-j") {
            let prompt = role.system_prompt.as_deref().unwrap_or("");
            let facts: Vec<Value> = rows.iter().map(|(what, is)| json!([what, is])).collect();
            let first = role.files.first().filter(|_| role.from != From::Skein);
            // The version of this document. The list of roles below is a separate document with its own version.
            let page = json!({"skein_role": 3, "name": name, "facts": facts, "prompt": prompt, "file": first,
                "settings": settings(&config, name, &role), "followers": role::followers(&config, name, &here), "user": role.from == From::User, "project": role.from == From::Project});
            return write_stdout(&format!("{page}\n"))
                .map(|()| 0)
                .map_err(Fail::from);
        }
        for (what, is) in rows {
            write_stdout(&format!("{what:9}{}\n", single_line(&is)))?;
        }
        let prompt = role
            .system_prompt
            .map_or("no prompt".into(), |t| output::sanitize_text(&t));
        return write_stdout(&format!(
            "{:9}{}\n",
            "prompt",
            prompt.replace('\n', "\n         ")
        ))
        .map(|()| 0)
        .map_err(Fail::from);
    }
    let all: Vec<_> = role::all(&config, &here)
        .into_iter()
        .map(|n| (role::open(&config, &n, &here), n))
        .collect();
    if g.has_flag("-j") {
        let default_role = role::default_role(&config, &here);
        let one = |(role, name): &(Result<Role, String>, String)| {
            let ok = role.as_ref().ok();
            json!({"name": single_line(name), "about": ok.map(|r| single_line(&r.summary(&config, &here))), "trouble": role.as_ref().err().map(|e| single_line(plain(e))),
                "project": ok.is_some_and(|r| r.from == From::Project), "for": ok.and_then(purpose),
                "blocked_reason": ok.and_then(|r| r.blocked_reason(&config, &here)).map(|e| single_line(&e).to_string()), "default": name == default_role,
                "reach": ok.map(|r| single_line(&brief_reach(r))), "files": ok.map(Files::of), "web": ok.is_some_and(Role::subagents_can_go_online)})
        };
        let rows: Vec<Value> = all.iter().map(one).collect();
        return write_stdout(&format!("{}\n", json!({"skein_role": 1, "roles": rows})))
            .map(|()| 0)
            .map_err(Fail::from);
    }
    let wide = all.iter().map(|(_, name)| name.len()).max().unwrap_or(0);
    for (role, name) in &all {
        let what = role.as_ref().map_or_else(
            |e| format!("not usable: {}", plain(e)),
            |r| r.summary(&config, &here),
        );
        write_stdout(&format!(
            "{:wide$}  {}\n",
            single_line(name),
            single_line(&what)
        ))?;
    }
    Ok(0)
}

/// The effective properties of a new thread in this role and directory, which can differ from the role's
/// file.
fn facts(config: &Path, name: &str, role: &Role, here: &Path) -> Vec<(&'static str, String)> {
    let mut out = Vec::new();
    out.extend(role.about.as_ref().map(|a| {
        (
            "for",
            if role.from == From::Project {
                quoted(a)
            } else {
                a.clone()
            },
        )
    }));
    let files = role
        .files
        .iter()
        .map(|f| short(f))
        .collect::<Vec<_>>()
        .join(", ");
    out.push((
        "from",
        [role.origin(), files]
            .into_iter()
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(": "),
    ));
    let mut known: Option<RunConfig> = None;
    let mut spends = false;
    let mut routes = Vec::new();
    for route in &role.routes {
        let read = role::settings(config, name, Some(route), here);
        let read = read.and_then(|(c, _)| find_files(&c.route).map(|()| c));
        let words = match read {
            Ok(cfg) => {
                spends |= cfg.spends_money();
                let words = output::route(&Route::of(route.clone(), &cfg.route));
                // The spending threshold is relevant only if a route is metered.
                if known.as_ref().is_none_or(|k| k.stop.is_none()) {
                    known = Some(cfg);
                }
                words
            }
            Err(e) => format!(
                "not usable: {}",
                plain(&route_problem(&config.join("routes"), route, e))
            ),
        };
        let first = if routes.is_empty() {
            " · the default"
        } else {
            ""
        };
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
                    &v.read
                        .iter()
                        .map(|f| short(Path::new(f)))
                        .collect::<Vec<_>>(),
                    &v.write
                        .iter()
                        .map(|f| short(Path::new(f)))
                        .collect::<Vec<_>>(),
                ),
            ));
            let blocked = role
                .blocked_reason(config, here)
                .map_or(String::new(), |why| {
                    format!("not available here: {why}; otherwise ")
                });
            out.push((
                "commands",
                format!(
                    "{blocked}no network access, timeout {} s",
                    v.timeout_seconds
                ),
            ));
        }
        None => out.push(("files", "no file access, no commands".into())),
    }
    out.extend(routes);
    if let Some(effort) = &role.effort {
        out.push(("effort", format!("{effort}, if the model supports it")));
    }
    let limits = cfg.limits.clone().unwrap_or_default();
    let mut turn = format!("ends after {} requests", limits.max_requests);
    if cfg.view.is_some() {
        turn += &format!(", {} commands", limits.max_tool_calls);
    }
    out.push((
        "a turn",
        format!("{turn} or {} minutes", limits.max_wall_seconds.div_ceil(60)),
    ));
    if role.can_start_subagents() {
        // The subagents available with the default route. With another route, that route is available as well.
        let of_first = role::settings(config, name, None, here)
            .map(|(c, _)| c.subagents)
            .unwrap_or_default();
        let on = of_first
            .iter()
            .map(|o| o.route.as_str())
            .collect::<Vec<_>>()
            .join(", ");
        out.push((
            "subagents",
            match on.is_empty() || limits.max_subagent_requests == 0 {
                true => "none".into(),
                false => format!(
                    "on {on}, {} requests per turn in total",
                    limits.max_subagent_requests
                ),
            },
        ));
    }
    out.push((
        "the web",
        match cfg.web {
            true => "subagents can read public pages, starting from addresses in your messages, and have no access to your files".into(),
            false => "no access".into(),
        },
    ));
    out.push((
        "search",
        match &cfg.search {
            Some(s) => format!(
                "subagents can search with {}, up to {} per turn in total. The service receives their queries, which \
                 are based on your messages and public information; it {}. Price: ${} per search according to your \
                 settings of {}; the service doesn't report one",
                s.recipient(),
                skein::spend::searches(limits.max_searches),
                s.retention(),
                s.price_usd,
                s.checked_on
            ),
            None => "none".into(),
        },
    ));
    if spends || cfg.search.is_some() {
        let stop = cfg
            .stop
            .as_ref()
            .map_or(("1.00", "5.00"), |s| (&s.warn_usd, &s.stop_usd));
        out.push((
            "money",
            format!(
                "a thread warns at ${} and stops at ${}, based on an estimate",
                stop.0, stop.1
            ),
        ));
    }
    out
}

/// Quote a project's description of its own role, so that it can't be mistaken for information from Skein.
fn quoted(words: &str) -> String {
    format!("“{}”", words.replace(['“', '”'], "'"))
}

/// The purpose of a role, for a line in a list.
fn purpose(r: &Role) -> Option<String> {
    let first = |t: &String| {
        t.trim()
            .split_inclusive(['.', '\n'])
            .next()
            .unwrap_or("")
            .trim()
            .to_string()
    };
    let words = r
        .about
        .clone()
        .or(r.system_prompt.as_ref().map(first))
        .filter(|w| !w.is_empty())?;
    let words = single_line(&words).to_string();
    Some(if r.from == From::Project {
        quoted(&words)
    } else {
        words
    })
}

/// The access of a role to files.
#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "snake_case")]
enum Files {
    None,
    Read,
    /// Commands can change files, but not in the current directory.
    ChangeElsewhere,
    Change,
}

impl Files {
    fn of(r: &Role) -> Self {
        match r.parts().0 {
            None => Self::None,
            Some(v) if v.write.iter().any(|f| f == ".") => Self::Change,
            Some(v) if !v.write.is_empty() => Self::ChangeElsewhere,
            Some(_) => Self::Read,
        }
    }
}

/// A short description of the role's access, for a column.
fn brief_reach(r: &Role) -> String {
    let files = match Files::of(r) {
        Files::None => "no files",
        Files::Change => "changes files",
        Files::ChangeElsewhere => "changes some files",
        Files::Read => "reads files",
    };
    let out = if r.subagents_can_go_online() {
        ", the web"
    } else {
        ""
    };
    format!("{files}{out}")
}

/// The names of the configured search services.
fn services(config: &Path) -> Vec<String> {
    super::files::names(&config.join("search"))
}

/// The settings that can be changed without an editor, in display order, with their current values and the
/// available choices. `many` marks settings that accept several values, which are toggled individually. In each
/// choice, `sets` is the value for `skein role -s KEY=VALUE`, or null if the choice can't be made.
fn setting_rows(config: &Path, role: &Role) -> Vec<Value> {
    let (view, limits, stop, subagents) = role.parts();
    let mut out = Vec::new();
    let mut row = |group: &str,
                   key: &str,
                   label: &str,
                   about: &str,
                   is: String,
                   all: Vec<(String, String, bool)>| {
        let all: Vec<Value> = all
            .into_iter()
            .map(|(v, description, on)| json!({"value": v, "description": single_line(&description), "on": on}))
            .collect();
        let many = ["routes", "subagents"].contains(&key);
        out.push(
            json!({"group": group, "key": key, "label": label, "about": about, "is": single_line(&is), "choices": all, "many": many}),
        );
    };
    let to_text = |value: &str| value.to_string();
    let here = |all: &[String]| all.iter().any(|f| f == ".");
    let writes = view.is_some_and(|v| !v.write.is_empty());
    row(
        "Permissions",
        "files",
        "Files",
        "What commands can do in the directory in which a thread is started. Whatever a command reads is sent to the model's provider.",
        role.reach(),
        vec![
            (to_text("none"), to_text("no file access, no commands"), view.is_none()),
            (
                to_text("read"),
                to_text("commands can read this directory, but not change it"),
                view.is_some() && !writes,
            ),
            (
                to_text("change"),
                to_text("commands can also change files in this directory. Each turn can be undone"),
                view.is_some_and(|v| here(&v.write)),
            ),
        ],
    );
    let yes = "subagents can read public pages, without access to your files";
    row(
        "Permissions",
        "web",
        "Web access",
        "Whether subagents can read public web pages. Such subagents have no access to your files.",
        to_text(if role.web { "on, for subagents" } else { "off" }),
        vec![
            (to_text("off"), to_text("no web access"), !role.web),
            (to_text("on"), to_text(yes), role.web),
        ],
    );
    let has = services(config);
    if !has.is_empty() || role.search.is_some() {
        let mut all = vec![(to_text("off"), to_text("no search"), role.search.is_none())];
        all.extend(has.into_iter().map(|n| {
            let on = role.search.as_ref() == Some(&n);
            let who = role::search_file(config, &n).map_or(n.clone(), |x| x.recipient());
            (
                n,
                format!("subagents can search with {who}, which receives their queries"),
                on,
            )
        }));
        let is = role
            .search
            .as_ref()
            .map_or("off".into(), |n| format!("{n}, for subagents"));
        row(
            "Permissions",
            "search",
            "Web search",
            "The service with which subagents can search the web. It receives their queries.",
            is,
            all,
        );
    }
    // All configured routes, starting with those of the role in their order.
    let words = |n: &String| match role::route_file(config, n) {
        Some(r) => {
            let price = r
                .price
                .as_ref()
                .filter(|_| r.spends_money())
                .map(|p| format!(" · {}", p.words()));
            output::route(&Route::of(n.clone(), &r)) + &price.unwrap_or_default()
        }
        None => "its route file can't be read".into(),
    };
    let more = super::files::names(&config.join("routes"))
        .into_iter()
        .filter(|n| !role.routes.contains(n));
    let all: Vec<String> = role.routes.iter().cloned().chain(more).collect();
    row(
        "Models",
        "routes",
        "Allowed models",
        "The models that a thread in this role can use. The files that it reads can be sent to any of them.",
        role.routes.join(", "),
        all.iter()
            .map(|n| (n.clone(), words(n), role.routes.contains(n)))
            .collect(),
    );
    row(
        "Models",
        "default",
        "Default model",
        "The model of a new thread, unless you choose another with /model.",
        role.routes.first().cloned().unwrap_or_default(),
        role.routes
            .iter()
            .enumerate()
            .map(|(i, n)| (n.clone(), words(n), i == 0))
            .collect(),
    );
    let mut efforts = vec![(
        to_text("default"),
        to_text("as set in the route"),
        role.effort.is_none(),
    )];
    efforts.extend(
        EFFORTS
            .iter()
            .map(|e| (to_text(e), String::new(), role.effort.as_deref() == Some(e))),
    );
    row(
        "Models",
        "effort",
        "Reasoning effort",
        "The effort for models that support it. /effort sets it for a single thread.",
        role.effort
            .as_ref()
            .map_or("as set in the route".into(), |e| {
                format!("{e}, if the model supports it")
            }),
        efforts,
    );
    if role.can_start_subagents() {
        let auto = "the thread's own model, and every allowed model that isn't metered";
        let mut all = vec![
            (to_text("auto"), to_text(auto), subagents.is_none()),
            (
                to_text("none"),
                to_text("the model can't start subagents"),
                subagents.is_some_and(<[String]>::is_empty),
            ),
        ];
        all.extend(role.routes.iter().map(|n| {
            let on = subagents.is_some_and(|all| all.contains(n));
            (n.clone(), words(n), on)
        }));
        let is = match subagents {
            None => to_text("automatic"),
            Some([]) => to_text("none"),
            Some(some) => format!("only {}", some.join(", ")),
        };
        row(
            "Models",
            "subagents",
            "Subagent models",
            "The models that subagents can use. The model that starts a subagent chooses from them. Metered models are used only if you select them here or if the thread itself uses one.",
            is,
            all,
        );
    }
    // The current value is always included.
    let numbers = |of: &[u64], now: u64, unit: &str| -> Vec<(String, String, bool)> {
        let mut of = of.to_vec();
        of.push(now);
        of.sort_unstable();
        of.dedup();
        of.into_iter()
            .map(|n| (n.to_string(), format!("{n} {unit}"), n == now))
            .collect()
    };
    let minutes = limits.max_wall_seconds.div_ceil(60);
    let mut turn = |key: &str, label: &str, now: u64, of: &[u64], unit: &str| {
        row(
            "Turn limits",
            key,
            label,
            "A turn ends when it reaches this limit. /retry continues it. You can type any other number.",
            format!("{now} {unit}"),
            numbers(of, now, unit),
        );
    };
    turn(
        "minutes",
        "Time",
        minutes,
        &[5, 10, 30, 60, 120, 480],
        "minutes",
    );
    turn(
        "requests",
        "Requests",
        limits.max_requests.into(),
        &[10, 20, 40, 80, 200],
        "requests",
    );
    if view.is_some() {
        turn(
            "commands",
            "Commands",
            limits.max_tool_calls.into(),
            &[20, 40, 80, 200, 500],
            "commands",
        );
    }
    if role
        .routes
        .iter()
        .filter_map(|n| role::route_file(config, n))
        .any(|r| r.spends_money())
    {
        let money = |of: &[&str], now: &String, what: &str| {
            let mut of: Vec<String> = of.iter().map(|n| to_text(n)).collect();
            if !of.contains(now) {
                of.push(now.clone());
            }
            of.sort_by(|a, b| {
                a.parse::<f64>()
                    .unwrap_or(0.0)
                    .total_cmp(&b.parse().unwrap_or(0.0))
            });
            of.into_iter()
                .map(|n| {
                    (
                        n.clone(),
                        format!("{what} at ${n}, based on an estimate"),
                        n == *now,
                    )
                })
                .collect::<Vec<_>>()
        };
        let group = "Spending";
        let is = |n: &String| format!("at ${n}");
        let all = money(&["0.10", "0.50", "1.00", "5.00"], &stop.warn_usd, "warns");
        row(
            group,
            "warn",
            "Warning",
            "The estimated cost at which a thread shows a warning.",
            is(&stop.warn_usd),
            all,
        );
        let all = money(
            &["0.50", "1.00", "5.00", "10.00", "20.00"],
            &stop.stop_usd,
            "stops",
        );
        row(
            group,
            "stop",
            "Limit",
            "The estimated cost at which a thread stops. Only a limit on the provider's key is a real cap.",
            is(&stop.stop_usd),
            all,
        );
    }
    out
}

/// The settings of a role for its page, including the effect of each choice and of a reset.
fn settings(config: &Path, name: &str, role: &Role) -> Vec<Value> {
    let mut out = setting_rows(config, role);
    // Mark the choices that would extend the role's permissions. This is determined by comparing the
    // resulting roles, not inferred from the setting.
    let own = fs::read_to_string(config.join(format!("roles/{name}.json")));
    let own = own.unwrap_or_else(|_| initial_settings(name));
    for row in &mut out {
        let key = row["key"].as_str().unwrap_or("").to_string();
        let on: Vec<String> = row["choices"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|choice| choice["on"] == true)
            .filter_map(|choice| choice["value"].as_str().map(str::to_string))
            .collect();
        let many = row["many"] == true;
        // If the effect can't be determined here, it is reported when the change is applied.
        let then = |value: &str| {
            with_setting(config, name, &own, &key, value)
                .and_then(|t| role::preview(config, name, &t, None))
        };
        let adds_permissions = |then: Result<Role, String>| {
            let gains = then.map_or(Vec::new(), |then| {
                additional_permissions(config, role, &then)
            });
            match gains.is_empty() {
                true => Value::Null,
                false => json!(single_line(&gains.join("; "))),
            }
        };
        for choice in row["choices"].as_array_mut().into_iter().flatten() {
            let value = choice["value"].as_str().unwrap_or("").to_string();
            let sets = if many {
                toggled(&key, &on, &value)
            } else {
                Some(value)
            };
            choice["adds_permissions"] = match &sets {
                Some(_) if !many && choice["on"] == true => Value::Null,
                Some(sets) => adds_permissions(then(sets)),
                None => Value::Null,
            };
            choice["sets"] = json!(sets);
        }
        let default = with_setting(config, name, &own, &key, "")
            .ok()
            .filter(|t| *t != own)
            .and_then(|t| role::preview(config, name, &t, None).ok());
        row["reset"] = match default {
            Some(then) => {
                let is = setting_rows(config, &then)
                    .iter()
                    .find(|x| x["key"] == row["key"])
                    .map_or(Value::Null, |x| x["is"].clone());
                json!({"is": is, "adds_permissions": adds_permissions(Ok(then))})
            }
            None => Value::Null,
        };
    }
    out
}

/// The complete value of a setting after one of its values was turned on or off. `None` if that would leave a
/// role without models.
fn toggled(key: &str, on: &[String], value: &str) -> Option<String> {
    let alone = |v: &str| key == "subagents" && ["auto", "none"].contains(&v);
    if alone(value) {
        return Some(value.to_string());
    }
    let mut all: Vec<&str> = on
        .iter()
        .map(String::as_str)
        .filter(|v| !alone(v))
        .collect();
    match all.iter().position(|v| *v == value) {
        Some(at) => drop(all.remove(at)),
        // Preserve the existing order and add a new value at the end.
        None => all.push(value),
    }
    match (all.is_empty(), key) {
        (false, _) => Some(all.join(",")),
        (true, "subagents") => Some("none".into()),
        (true, _) => None,
    }
}

/// Describe what `new` allows that `old` doesn't: file access, recipients of data, and spending.
fn additional_permissions(config: &Path, old: &Role, new: &Role) -> Vec<String> {
    let mut out = Vec::new();
    let ((had, was, stop, _), (view, limits, stops, _)) = (old.parts(), new.parts());
    let display_path = |path: &String| {
        if path == "." {
            "this directory".into()
        } else {
            short(Path::new(path))
        }
    };
    let files = |v: Option<&skein::config::ViewConfig>, all: bool| -> Vec<String> {
        let read = v.iter().filter(|_| all).flat_map(|v| &v.read);
        v.iter()
            .flat_map(|v| &v.write)
            .chain(read)
            .map(display_path)
            .collect()
    };
    let new_ones = |all: bool| {
        let known = files(had, all);
        files(view, all)
            .into_iter()
            .filter(|f| !known.contains(f))
            .collect::<Vec<_>>()
    };
    let writes = new_ones(false);
    let reads: Vec<String> = new_ones(true)
        .into_iter()
        .filter(|f| !writes.contains(f))
        .collect();
    if !reads.is_empty() {
        out.push(format!("commands can read {}", reads.join(", ")));
    }
    if !writes.is_empty() {
        out.push(format!("commands can change {}", writes.join(", ")));
    }
    let default_view = ViewConfig::default();
    let timeout =
        |v: Option<&ViewConfig>| v.map_or(default_view.timeout_seconds, |v| v.timeout_seconds);
    let output =
        |v: Option<&ViewConfig>| v.map_or(default_view.max_output_bytes, |v| v.max_output_bytes);
    if timeout(view) > timeout(had) {
        out.push(format!(
            "a command can take {} seconds instead of {}",
            timeout(view),
            timeout(had)
        ));
    }
    if output(view) > output(had) {
        out.push(format!(
            "a command can keep {} bytes of output instead of {}",
            output(view),
            output(had)
        ));
    }
    if new.web && !old.web {
        out.push("subagents can read public pages, without access to your files".into());
    }
    let added_mcp: Vec<&str> = new
        .mcp
        .iter()
        .filter(|name| !old.mcp.contains(name))
        .map(String::as_str)
        .collect();
    if !added_mcp.is_empty() {
        out.push(format!(
            "role can call external MCP servers: {}",
            added_mcp.join(", ")
        ));
    }
    let added_tools: Vec<&str> = new
        .tools
        .iter()
        .filter(|name| !old.tools.contains(name))
        .map(String::as_str)
        .collect();
    if !added_tools.is_empty() {
        out.push(format!(
            "role can run custom executable tools: {}",
            added_tools.join(", ")
        ));
    }
    if let Some(n) = new
        .search
        .as_ref()
        .filter(|n| old.search.as_ref() != Some(n))
    {
        let who = role::search_file(config, n).map_or(n.clone(), |x| x.recipient());
        out.push(format!(
            "subagents can search with {who}, which receives their queries"
        ));
    }
    let words = |n: &String| {
        let words = role::route_file(config, n).map(|r| output::route(&Route::of(n.clone(), &r)));
        words.map_or(n.clone(), |w| format!("{n}: {w}"))
    };
    let paid = |n: &String| role::route_file(config, n).is_some_and(|r| r.spends_money());
    for name in &new.routes {
        if old.routes.contains(name) {
            continue;
        }
        out.push(format!(
            "the contents of its threads can be sent to {}",
            words(name)
        ));
    }
    if let Some(n) = new
        .routes
        .first()
        .filter(|n| old.routes.first() != Some(n) && paid(n))
    {
        out.push(format!("{n}, which is metered, becomes the default model"));
    }
    let mut paid_subagent_routes: Vec<String> = Vec::new();
    for own in new.routes.iter().filter(|n| old.routes.contains(n)) {
        let before = old.paid_subagents(config, own);
        paid_subagent_routes.extend(
            new.paid_subagents(config, own)
                .into_iter()
                .filter(|n| !before.contains(n)),
        );
    }
    paid_subagent_routes.sort();
    paid_subagent_routes.dedup();
    if !paid_subagent_routes.is_empty() {
        out.push(format!(
            "subagents can use {}, which is metered",
            paid_subagent_routes.join(", ")
        ));
    }
    let mut longer = |now: u64, then: u64, unit: &str| {
        if then > now {
            out.push(format!("a turn can take {then} {unit} instead of {now}"));
        }
    };
    longer(
        was.max_wall_seconds.div_ceil(60),
        limits.max_wall_seconds.div_ceil(60),
        "minutes",
    );
    longer(
        was.max_requests.into(),
        limits.max_requests.into(),
        "requests",
    );
    longer(
        was.max_tool_calls.into(),
        limits.max_tool_calls.into(),
        "commands",
    );
    longer(
        was.max_subagent_requests.into(),
        limits.max_subagent_requests.into(),
        "requests of subagents",
    );
    longer(
        was.max_searches.into(),
        limits.max_searches.into(),
        "searches",
    );
    // An amount that can't be read allows nothing.
    let picos = |s: &str| skein::money::PicoUsd::parse_decimal_str(s, false).unwrap_or_default();
    let more = |a: &str, b: &str| picos(b) > picos(a);
    if more(&stop.warn_usd, &stops.warn_usd) {
        out.push(format!(
            "a thread warns at ${} instead of ${}",
            stops.warn_usd, stop.warn_usd
        ));
    }
    if more(&stop.stop_usd, &stops.stop_usd) {
        out.push(format!(
            "a thread stops at ${} instead of ${}, based on an estimate",
            stops.stop_usd, stop.stop_usd
        ));
    }
    out
}

/// Change settings of a user role. A built-in role is first copied to the user's roles, and a missing one is
/// created from the role named by `like`. Everything is validated before anything is written.
fn set(
    config: &Path,
    name: &str,
    like: Option<&str>,
    changes: &[String],
    here: &Path,
) -> Result<i32, Fail> {
    check_name("role", name)?;
    let folder = config.join("roles");
    let (json, md) = (
        folder.join(format!("{name}.json")),
        folder.join(format!("{name}.md")),
    );
    let old = fs::read_to_string(&json).ok();
    let mut words = fs::read_to_string(&md).ok();
    let is_own = old.is_some() || words.is_some();
    if is_own && like.is_some() {
        return Err(
            format!("role {name} already exists; -r can only be used to create a role").into(),
        );
    }
    let is_there = role::open(config, name, here).map(|r| r.from);
    let mut new_words = false;
    let before = match (&old, is_there) {
        (Some(text), _) => text.clone(),
        (None, _) if is_own => initial_settings(name),
        (None, Ok(From::Project)) => return Err(project_role(name)),
        (None, Ok(_)) if like.is_none() => {
            words = role::prompt_of(config, name, here);
            new_words = words.is_some();
            initial_settings(name)
        }
        (None, Ok(_)) => {
            return Err(format!("role {name} already exists; choose another name").into())
        }
        (None, Err(e)) => {
            let like =
                like.ok_or_else(|| Fail::from(e).hint(format!("skein role -r {PLAIN} {name}")))?;
            if !folder.join(format!("{like}.json")).exists() {
                return Err(
                    Fail::from(format!("{like:?} is not one of your roles")).hint("skein role")
                );
            }
            // If the source role itself inherits, copy its settings, because they can be more restrictive
            // than those of its parent.
            let text = fs::read_to_string(folder.join(format!("{like}.json"))).unwrap_or_default();
            if serde_json::from_str::<Value>(&text).is_ok_and(|v| v["like"].is_string()) {
                words = role::prompt_of(config, like, here);
                new_words = words.is_some();
                text
            } else {
                inheriting_settings(like)
            }
        }
    };
    let mut text = before.clone();
    for change in changes {
        let (key, value) = change.split_once('=').ok_or_else(|| {
            Fail::from(format!("expected setting=value, not {change:?}")).hint("skein role -h")
        })?;
        text = with_setting(config, name, &text, key, value)
            .map_err(|e| Fail::from(format!("role {name:?}: {e}")))?;
    }
    if text == before && is_own {
        return check(config, name, here);
    }
    role::try_out(config, name, &text, words.clone(), here)?;
    if let Some((other, why)) = role::role_broken_by(config, name, &text, here) {
        return Err(Fail::from(format!(
            "role {other} inherits from {name} and would no longer be usable: {why}"
        ))
        .hint(format!("skein role {other}")));
    }
    private_folder(&folder)?;
    if let Some(words) = words.filter(|_| new_words) {
        save(&md, &words, None)?;
    }
    match old {
        Some(old) => super::files::change(&json, &old, Some(text), "change it")?,
        None => save(&json, &text, None)?,
    }
    check(config, name, here)
}

/// The contents of the role's file with one setting changed.
fn with_setting(
    config: &Path,
    name: &str,
    text: &str,
    key: &str,
    value: &str,
) -> Result<String, String> {
    let own: Value =
        serde_json::from_str(text).map_err(|e| format!("its file can't be read: {e}"))?;
    if value.is_empty() {
        return without_setting(name, text, &own, key);
    }
    let from = own["like"]
        .as_str()
        .map(|l| config.join(format!("roles/{l}.json")));
    let there = from
        .and_then(|f| fs::read_to_string(f).ok())
        .and_then(|t| serde_json::from_str(&t).ok());
    let there: Value = there.unwrap_or_default();
    // The effective value, whether it is defined here or inherited.
    let now = |k: &str| own.get(k).unwrap_or(&there[k]).clone();
    let list = |v: &str| {
        v.split(',')
            .map(str::trim)
            .filter(|n| !n.is_empty())
            .map(str::to_string)
            .collect::<Vec<_>>()
    };
    let known = |n: &String| match role::route_file(config, n) {
        Some(_) => Ok(()),
        None => Err(format!("route {n:?} doesn't exist or can't be read")),
    };
    let on = || match value {
        "on" => Ok(true),
        "off" => Ok(false),
        _ => Err(format!("{key} must be on or off, not {value:?}")),
    };
    let part = |object: &str, field: &str, new: Value| {
        let mut all = own[object].as_object().cloned().unwrap_or_default();
        all.insert(field.into(), new);
        (object.to_string(), Value::Object(all))
    };
    let count = || {
        value
            .parse::<u64>()
            .map_err(|_| format!("{key} must be a number, not {value:?}"))
    };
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
                _ => return Err(format!("files must be none, read or change, not {value:?}")),
            }
        }
        "routes" => {
            let all = list(value);
            if all.is_empty() {
                return Err("at least one model is required".into());
            }
            all.iter().try_for_each(known)?;
            ("routes".into(), json!(all))
        }
        "default" => {
            let mut all: Vec<String> = serde_json::from_value(now("routes")).unwrap_or_default();
            let at = all.iter().position(|n| n == value).ok_or(format!("{value:?} is not one of its models"))?;
            let first = all.remove(at);
            all.insert(0, first);
            ("routes".into(), json!(all))
        }
        "effort" if value == "default" => ("effort".into(), Value::Null),
        "effort" if EFFORTS.contains(&value) => ("effort".into(), json!(value)),
        "effort" => return Err(format!("effort must be default, {}, not {value:?}", EFFORTS.join(", "))),
        "subagents" => (
            "subagents".into(),
            match value {
                "auto" => Value::Null,
                "none" => json!([]),
                _ => json!(list(value)),
            },
        ),
        "web" | "search" if !SANDBOX_AVAILABLE && value != "off" => {
            return Err("web access and search require sandboxed commands, which are currently available only on macOS"
                .into())
        }
        "web" => ("web".into(), json!(on()?)),
        "clarify" => ("clarify".into(), json!(on()?)),
        "mcp" => (
            "mcp".into(),
            if value == "none" {
                json!([])
            } else {
                json!(list(value))
            },
        ),
        "tools" => (
            "tools".into(),
            if value == "none" {
                json!([])
            } else {
                json!(list(value))
            },
        ),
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
                "unknown setting {key:?}; valid settings are files, web, clarify, mcp, tools, search, routes, default, effort, subagents, minutes, \
                 requests, commands, warn, stop and about"
            ))
        }
    };
    super::files::with_value(text, &field, &new).ok_or(format!(
        "{name}.json has a structure that can only be changed in an editor"
    ))
}

/// The contents of the role's file with one setting reset: to the value of the built-in role with this name, or
/// removed, so that the inherited or default value applies.
fn without_setting(name: &str, text: &str, own: &Value, key: &str) -> Result<String, String> {
    let (field, part) = match key {
        "files" => ("view", None),
        "minutes" => ("limits", Some("max_wall_seconds")),
        "requests" => ("limits", Some("max_requests")),
        "commands" => ("limits", Some("max_tool_calls")),
        "warn" => ("stop", Some("warn_usd")),
        "stop" => ("stop", Some("stop_usd")),
        "web" | "clarify" | "mcp" | "tools" | "search" | "routes" | "effort" | "subagents"
        | "about" => (key, None),
        "default" => ("routes", None),
        _ => return Err(format!("unknown setting {key:?}")),
    };
    if ["routes", "default"].contains(&key) && !own["like"].is_string() {
        return Err("at least one model is required".into());
    }
    // `look` is generated by `skein config`, not a built-in role. Its default view still grants
    // read access to the current directory where sandboxing is available.
    let look_default =
        name == PLAIN && key == "files" && own["like"].is_null() && SANDBOX_AVAILABLE;
    let built_in: Value = if look_default {
        json!({"view": {"read": ["."]}})
    } else {
        role::base(name)
            .and_then(|t| serde_json::from_str(t).ok())
            .unwrap_or_default()
    };
    let changed = match part {
        None => match built_in.get(field) {
            Some(value) => super::files::with_value(text, field, value),
            None => super::files::without_value(text, field),
        },
        Some(part) => {
            let mut all = own[field].as_object().cloned().unwrap_or_default();
            match all.remove(part) {
                None => Some(text.to_string()),
                Some(_) if all.is_empty() => super::files::without_value(text, field),
                Some(_) => super::files::with_value(text, field, &Value::Object(all)),
            }
        }
    };
    changed.ok_or(format!(
        "{name}.json has a structure that can only be changed in an editor"
    ))
}

/// The settings of a role that only inherits.
fn inheriting_settings(like: &str) -> String {
    format!("{{\n  \"like\": {}\n}}\n", json!(like))
}

fn initial_settings(name: &str) -> String {
    role::base(name).map_or_else(|| inheriting_settings(PLAIN), str::to_string)
}

/// The template for a new role.
const BLANK: &str = "# A short description of the role\n\nThe prompt for the model.\n";

/// Open a user role in the editor. A role that isn't the user's own yet is first created, from the role with
/// that name if there is one, or from the template.
fn edit(config: &Path, name: &str, like: Option<&str>, here: &Path) -> Result<i32, Fail> {
    check_name("role", name)?;
    let folder = config.join("roles");
    let [json, md] = ["json", "md"].map(|end| folder.join(format!("{name}.{end}")));
    if json.exists() || md.exists() {
        reject_other_source(name, like, &json)?;
        if md.exists() {
            open(&md)?;
            return check(config, name, here);
        }
        let own: Value = serde_json::from_str(&fs::read_to_string(&json).unwrap_or_default())
            .unwrap_or_default();
        // The settings of a built-in role were changed, but it still has the built-in prompt.
        let Some(prompt) = role::built_in_prompt(name)
            .filter(|_| own.is_object() && own.get("system_prompt").is_none())
        else {
            return edit_settings(config, name, &json, None, here);
        };
        save(&md, prompt, None)?;
        let opened = open(&md);
        if fs::read_to_string(&md).is_ok_and(|now| now == prompt) {
            let _ = fs::remove_file(&md);
        }
        opened?;
        return check(config, name, here);
    }
    let like = existing_source(&folder, like)?;
    private_folder(&folder)?;
    let begin = role::prompt_of(config, name, here).unwrap_or(BLANK.into());
    save(&md, &begin, None)?;
    let reach = inheriting_settings(like);
    let made = if like == PLAIN { None } else { Some(&json) };
    if let Some(json) = made {
        save(json, &reach, None)?;
    }
    let opened = open(&md);
    // Don't create a role if the template was left unchanged.
    let as_made = |file: &Path, was: &str| fs::read_to_string(file).is_ok_and(|now| now == was);
    let untouched = as_made(&md, &begin) && made.is_none_or(|json| as_made(json, &reach));
    if untouched && (opened.is_err() || begin == BLANK || made.is_none()) {
        for file in [Some(&md), made].into_iter().flatten() {
            let _ = fs::remove_file(file);
        }
        opened?;
        write_stderr("the template was not changed, so no role was created. If your editor returns immediately, configure it to wait, for example EDITOR='code --wait'");
        return Ok(1);
    }
    // Keep the user's text even if the editor failed.
    opened?;
    check(config, name, here)
}

/// Edit the settings file of a user role. It is created if there is none, with the settings that the role
/// already has.
fn edit_json(config: &Path, name: &str, like: Option<&str>, here: &Path) -> Result<i32, Fail> {
    check_name("role", name)?;
    let folder = config.join("roles");
    let [json, md] = ["json", "md"].map(|end| folder.join(format!("{name}.{end}")));
    if json.exists() || md.exists() {
        reject_other_source(name, like, &json)?;
    }
    if json.exists() {
        return edit_settings(config, name, &json, None, here);
    }
    let source = existing_source(&folder, like)?;
    let is_known = role::all(config, here).iter().any(|n| n == name);
    if is_known && role::open(config, name, here)?.from == From::Project {
        return Err(project_role(name));
    }
    let begin = match like {
        Some(_) => inheriting_settings(source),
        None => initial_settings(name),
    };
    private_folder(&folder)?;
    edit_settings(config, name, &json, Some(&begin), here)
}

/// Edit a copy of a settings file. The file itself is replaced only if the copy is valid and the user has
/// confirmed any additional permissions. Otherwise, the copy is kept and opened again the next time.
/// `template`: the initial text, if the file doesn't exist yet.
fn edit_settings(
    config: &Path,
    name: &str,
    json: &Path,
    template: Option<&str>,
    here: &Path,
) -> Result<i32, Fail> {
    let read = |file: &Path| {
        fs::read_to_string(file).map_err(|e| Fail::from(format!("{}: {e}", short(file))))
    };
    let before = template.map_or_else(|| read(json), |text| Ok(text.to_string()))?;
    let folder = state_folder()?.join("editing");
    private_folder(&folder)?;
    let copy = folder.join(format!("{name}.json"));
    if copy.exists() && read(&copy)? != before {
        write_stderr(&format!(
            "continuing with your last edit, which was not applied. To discard it, delete {}",
            short(&copy)
        ));
    } else {
        let _ = fs::remove_file(&copy);
        save(&copy, &before, None)?;
    }
    let not_applied = |why: &str| {
        Fail::from(format!(
            "role {name} was not changed: {}. Your edit is kept in {}",
            plain(why),
            short(&copy)
        ))
        .hint(format!("skein role -e -j {name}"))
    };
    let opened = open(&copy);
    let after = read(&copy)?;
    if after == before {
        let _ = fs::remove_file(&copy);
        opened?;
        write_stderr("the settings were not changed. If your editor returns immediately, configure it to wait, for example EDITOR='code --wait'");
        return Ok(1);
    }
    opened.map_err(|e| not_applied(&e.error))?;
    let prompt = fs::read_to_string(json.with_extension("md")).ok();
    role::try_out(config, name, &after, prompt.clone(), here).map_err(|e| not_applied(&e))?;
    if let Some((other, why)) = role::role_broken_by(config, name, &after, here) {
        return Err(not_applied(&format!(
            "role {other} inherits from {name} and would no longer be usable: {why}"
        )));
    }
    let new = role::preview(config, name, &after, prompt).map_err(|e| not_applied(&e))?;
    let is_new = !role::all(config, here).iter().any(|n| n == name);
    let old = match is_new {
        true => role::preview(config, name, &inheriting_settings(PLAIN), None),
        false => role::open(config, name, here),
    };
    // If the previous permissions can't be determined, list all new ones.
    let old = old.unwrap_or_else(|_| Role::without_permissions());
    let gains = additional_permissions(config, &old, &new);
    if !gains.is_empty() {
        let followers = match role::followers(config, name, here).join(", ") {
            all if all.is_empty() => String::new(),
            all => format!(" This also applies to {all}, unless they override it."),
        };
        let gains = gains.join("; ");
        let what = single_line(&format!(
            "Role {name} gets additional permissions: {gains}.{followers}"
        ))
        .to_string();
        if !is_interactive() {
            write_stderr(&what);
            return Err(not_applied(
                "additional permissions have to be confirmed in a terminal",
            ));
        }
        if !ask_to_confirm(&format!("{what}\nApply them?"))? {
            return Err(not_applied("you did not confirm the permissions"));
        }
    }
    let current = template.is_none().then_some(before.as_str());
    save(json, &after, current).map_err(|e| not_applied(&e.error))?;
    let _ = fs::remove_file(&copy);
    check(config, name, here)
}

fn project_role(name: &str) -> Fail {
    Fail::from(format!(
        "role {name} is defined by this project and can only be changed in its files"
    ))
    .hint(format!("skein role -r {PLAIN} NAME"))
}

/// `-r` selects the role that a new role inherits from. For an existing one, this is defined in its file.
fn reject_other_source(name: &str, like: Option<&str>, json: &Path) -> Result<(), Fail> {
    match like {
        None => Ok(()),
        Some(like) => Err(format!(
            "role {name} already exists; to change the role it inherits from, edit {}: \"like\": {like:?}",
            short(json)
        )
        .into()),
    }
}

/// The user role that a new role inherits from.
fn existing_source<'a>(folder: &Path, like: Option<&'a str>) -> Result<&'a str, Fail> {
    let exists = |name: &str| folder.join(format!("{name}.json")).exists();
    if !exists(PLAIN) {
        return Err(Fail::from("there are no roles yet to inherit from").hint("skein config"));
    }
    match like.unwrap_or(PLAIN) {
        like if exists(like) => Ok(like),
        like => Err(Fail::from(format!("{like:?} is not one of your roles")).hint("skein role")),
    }
}

/// Find the editor in the same way as Git. The variable can contain options, so it is run by a shell.
/// For GUI editors such as `bbedit` or `code`, wait flags are appended automatically unless already set.
fn open(file: &Path) -> Result<(), Fail> {
    let editor = skein_shared::editor::configured_editor();
    let file_str = file.to_str().ok_or("the file path is not valid UTF-8")?;
    let args = skein_shared::editor::blocking_edit_args(&editor, file_str);
    let done = Command::new("/bin/sh")
        .args(["-c", &format!("{editor} \"$@\""), "sh"])
        .args(&args)
        .status();
    match done {
        Ok(s) if s.success() => Ok(()),
        _ => Err(format!("the editor {editor:?} failed").into()),
    }
}

/// Keep the user's text, but report immediately if the role is not usable.
fn check(config: &Path, name: &str, here: &Path) -> Result<i32, Fail> {
    let role = role::open(config, name, here)?;
    role::settings(config, name, None, here)?;
    write_stdout(&format!(
        "{name}  {}\n",
        single_line(&role.summary(config, here))
    ))
    .map(|()| 0)
    .map_err(Fail::from)
}
