//! `skein set`: show or change a thread's recorded settings in place.

use super::args::Arguments;
use super::error::Fail;
use super::output::{single_line, write_stderr, write_stdout};
use super::paths::home;
use super::prompt::ask_to_confirm;
use super::threads::{self, is_interactive, show_time};
use serde_json::{json, Value};
use skein::config::StopConfig;
use skein::follow;
use skein::journal::{self, Record};
use skein::notes;
use skein::role::{route_file, search_file, short};
use skein::subagents;
use skein::terms::{Route, Terms};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

fn settings_rows(terms: &Terms) -> Vec<(String, String)> {
    let a = &terms.access;
    let list = |all: &[String]| {
        if all.is_empty() {
            "none".into()
        } else {
            all.join(", ")
        }
    };
    let paths = |all: &[String]| {
        if all.is_empty() {
            "none".into()
        } else {
            all.iter()
                .map(|p| short(Path::new(p)))
                .collect::<Vec<_>>()
                .join(", ")
        }
    };
    let search = |s: &Option<Box<skein::search::SearchService>>| {
        s.as_ref()
            .map(|s| s.recipient())
            .unwrap_or_else(|| "off".into())
    };
    let l = &a.limits;
    vec![
        ("folder".into(), short(Path::new(&terms.folder))),
        ("model".into(), terms.route.name.clone()),
        ("reads".into(), paths(&a.reads)),
        ("writes".into(), paths(&a.writes)),
        ("web".into(), if a.web { "on" } else { "off" }.into()),
        ("search".into(), search(&a.search)),
        (
            "subagent_web".into(),
            if a.subagent_web { "on" } else { "off" }.into(),
        ),
        ("subagent_search".into(), search(&a.subagent_search)),
        ("subagents".into(), list(&a.subagent_models)),
        (
            "prompts".into(),
            terms
                .prompts
                .as_deref()
                .map(|p| {
                    if p.is_empty() {
                        "none".to_string()
                    } else {
                        p.join(", ")
                    }
                })
                .unwrap_or_else(|| "none".into()),
        ),
        ("mcp".into(), list(&a.mcp)),
        ("tools".into(), list(&a.tools)),
        (
            "providers".into(),
            if terms.confirmed_providers.is_empty() {
                "none".into()
            } else {
                terms.confirmed_providers.join(", ")
            },
        ),
        ("requests".into(), l.max_requests.to_string()),
        ("commands".into(), l.max_tool_calls.to_string()),
        ("seconds".into(), l.max_wall_seconds.to_string()),
        ("command_seconds".into(), a.command_seconds.to_string()),
        ("output_bytes".into(), a.max_output_bytes.to_string()),
        (
            "subagent_requests".into(),
            l.max_subagent_requests.to_string(),
        ),
        ("searches".into(), l.max_searches.to_string()),
        ("concurrency".into(), l.max_subagent_concurrency.to_string()),
        ("warn".into(), a.stop.warn_usd.clone()),
        ("stop".into(), a.stop.stop_usd.clone()),
    ]
}

fn show(
    location: &threads::ThreadLocation,
    t: &skein::journal::Thread,
    as_json: bool,
) -> Result<i32, Fail> {
    let terms = t.terms().ok_or("this thread predates recorded settings")?;
    let keys: Vec<String> = settings_rows(terms).into_iter().map(|(k, _)| k).collect();
    let mut latest: Vec<(String, String, Option<u64>)> = keys
        .iter()
        .map(|k| (k.clone(), String::new(), None))
        .collect();
    let mut previous: Option<Terms> = None;
    for (i, record) in t.records.iter().enumerate() {
        let Record::Terms(terms) = record else {
            continue;
        };
        let at = t.times.get(i).copied().flatten();
        let now = settings_rows(terms);
        let was = previous.as_ref().map(settings_rows);
        for (slot, (key, value)) in latest.iter_mut().zip(now) {
            let changed = was.as_ref().is_none_or(|old| {
                old.iter().find(|(k, _)| *k == *key).map(|(_, v)| v) != Some(&value)
            });
            if changed {
                *slot = (key, value, at);
            }
        }
        previous = Some((**terms).clone());
    }
    if as_json {
        let fields: Vec<Value> = latest
            .iter()
            .map(|(key, value, at)| json!({"key": key, "value": value, "at": at}))
            .collect();
        let page = json!({
            "skein_set": 2,
            "thread": location.name,
            "role": location.role,
            "fields": fields,
        });
        return write_stdout(&format!("{page}\n"))
            .map(|()| 0)
            .map_err(Fail::from);
    }
    let width = latest.iter().map(|(k, ..)| k.len()).max().unwrap_or(0);
    for (key, value, at) in latest {
        let when = at.map_or("never".to_string(), |ms| format!("set {}", show_time(ms)));
        write_stdout(&format!(
            "{}  {}  ({when})\n",
            skein_shared::text::pad_right(&key, width),
            single_line(&value)
        ))?;
    }
    Ok(0)
}

fn bool_value(key: &str, value: &str) -> Result<bool, String> {
    match value {
        "on" | "true" | "yes" => Ok(true),
        "off" | "false" | "no" => Ok(false),
        _ => Err(format!("{key} must be on or off, not {value:?}")),
    }
}

fn number(key: &str, value: &str) -> Result<u64, String> {
    value
        .parse::<u64>()
        .map_err(|_| format!("{key} must be a whole number, not {value:?}"))
}

fn list(value: &str) -> Vec<String> {
    value
        .split(',')
        .map(str::trim)
        .filter(|v| !v.is_empty())
        .map(str::to_string)
        .collect()
}

fn resolve_dir(folder: &str, value: &str) -> Result<String, String> {
    let mut path = if let Some(rest) = value.strip_prefix("~/") {
        std::env::var("HOME")
            .map(|h| PathBuf::from(h).join(rest))
            .map_err(|_| "HOME is not set".to_string())?
    } else {
        PathBuf::from(value)
    };
    if path.is_relative() {
        path = Path::new(folder).join(path);
    }
    let real = path
        .canonicalize()
        .map_err(|e| format!("directory {value:?}: {e}"))?;
    if !real.is_dir() {
        return Err(format!("{value:?} is not a directory"));
    }
    if let Some(why) = skein::sandbox::exclusion_reason_for(&real) {
        return Err(format!("view directory {value:?} {why}"));
    }
    match real.to_str() {
        Some(p) if !p.bytes().any(|b| b.is_ascii_control()) => Ok(p.to_string()),
        _ => Err(format!("the path of {value:?} is not valid UTF-8")),
    }
}

/// `skein set`: show a thread's values, or change them in place.
pub fn set(g: &Arguments) -> Result<i32, Fail> {
    let as_json = g.has_flag("-j");
    let preview = g.has_flag("--preview");
    let name = g
        .operands
        .first()
        .ok_or_else(|| Fail::from("set takes a thread").hint("skein set -h"))?;
    let location = threads::find_thread(name)?;
    if location.path.is_some() {
        return Err(
            Fail::from("this thread is outside Skein's thread directory")
                .hint(format!("skein fork {}", location.command_argument())),
        );
    }
    if g.operands.len() == 1 {
        let (t, _) = journal::read(&location.dir)?;
        return show(&location, &t, as_json);
    }
    if location.role.is_empty() {
        return Err(
            Fail::from("this thread has no role, so it can only be displayed")
                .hint(format!("skein show {}", location.command_argument())),
        );
    }
    let changes = &g.operands[1..];
    let after = g
        .value("--after")
        .map(|n| {
            n.parse::<u64>()
                .map_err(|_| Fail::from(format!("--after requires a record number, not {n:?}")))
        })
        .transpose()?;
    let config = home()?.join(".config/skein");
    let (t, mut tail) = journal::read(&location.dir).map_err(Fail::from)?;
    if matches!(tail, skein::frame::Tail::Torn { .. }) {
        journal::recover(&location.dir).map_err(Fail::from)?;
        let (again, clean) = journal::read(&location.dir).map_err(Fail::from)?;
        tail = clean;
        if !matches!(tail, skein::frame::Tail::Clean) {
            return Err(Fail::from("the thread is damaged"));
        }
        return change(&location, &config, &again, changes, as_json, after, preview);
    }
    if let skein::frame::Tail::Corrupt { detail, .. } | skein::frame::Tail::Torn { detail, .. } =
        tail
    {
        return Err(Fail::from(format!("the thread is damaged: {detail}")));
    }
    change(&location, &config, &t, changes, as_json, after, preview)
}

fn change(
    location: &threads::ThreadLocation,
    config: &Path,
    t: &skein::journal::Thread,
    changes: &[String],
    as_json: bool,
    after: Option<u64>,
    preview: bool,
) -> Result<i32, Fail> {
    if let Some(after) = after {
        if t.records.len() as u64 != after {
            return Err(Fail::from(
                "the thread has changed since it was displayed; nothing was sent",
            ));
        }
    }
    let recorded = t
        .terms()
        .cloned()
        .ok_or("this thread predates recorded settings")?;
    let mut old = recorded.clone();
    skein::terms::migrate_legacy(&mut old, config, &location.role).map_err(Fail::from)?;
    let mut access = old.access.clone();
    let mut route_name = old.route.name.clone();
    let mut route_changed = false;
    let mut confirmed = super::ask::trusted_providers(t);
    let mut accept_metered = false;
    let mut named_providers: Vec<String> = Vec::new();
    let mut original: Vec<String> = Vec::new();
    let mut role_prompt: Option<Option<String>> = None;
    let mut role_prompts: Option<Option<Vec<String>>> = None;
    let here = old.folder.clone();
    let outside = access.web || access.search.is_some();
    for change in changes {
        let (key, value) = change.split_once('=').ok_or_else(|| {
            Fail::from(format!("expected setting=value, not {change:?}")).hint("skein set -h")
        })?;
        original.push(change.clone());
        match key {
            "role" => {
                let role =
                    skein::role::open(config, value, Path::new(&here)).map_err(Fail::from)?;
                let (view, limits, stop, _) = role.parts();
                access.reads = view
                    .map(|v| {
                        v.read
                            .iter()
                            .map(|p| resolve_dir(&here, p))
                            .collect::<Result<Vec<_>, _>>()
                    })
                    .transpose()?
                    .unwrap_or_default();
                access.writes = view
                    .map(|v| {
                        v.write
                            .iter()
                            .map(|p| resolve_dir(&here, p))
                            .collect::<Result<Vec<_>, _>>()
                    })
                    .transpose()?
                    .unwrap_or_default();
                access.command_seconds = view.map_or(60, |v| v.timeout_seconds);
                access.max_output_bytes = view.map_or(16_384, |v| v.max_output_bytes);
                access.subagent_web = role.web;
                access.subagent_search = role
                    .search
                    .as_ref()
                    .map(|name| search_file(config, name).map(Box::new))
                    .transpose()
                    .map_err(Fail::from)?;
                access.mcp = role.mcp.clone();
                access.tools = role.tools.clone();
                access.limits = limits;
                access.stop = stop;
                access.subagent_models = role.subagent_models(&route_name);
                for path in access.reads.iter().chain(&access.writes) {
                    if let Some(why) = skein::sandbox::exclusion_reason_for(Path::new(path)) {
                        return Err(Fail::from(format!("view directory {path:?} {why}")));
                    }
                }
                role_prompt = Some(role.system_prompt.clone());
                role_prompts = Some(if role.prompts.is_empty() {
                    None
                } else {
                    Some(role.prompts.clone())
                });
            }
            "model" => {
                if route_file(config, value).is_none() {
                    return Err(Fail::from(format!(
                        "route {value:?} doesn't exist or can't be read"
                    )));
                }
                route_name = value.to_string();
                route_changed = true;
            }
            "files" => match value {
                "none" => {
                    access.reads.clear();
                    access.writes.clear();
                }
                "read" => {
                    if !access.reads.contains(&here) {
                        access.reads.insert(0, here.clone());
                    }
                    access.writes.retain(|w| w != &here);
                    if let Some(why) = skein::sandbox::exclusion_reason_for(Path::new(&here)) {
                        return Err(Fail::from(format!("view directory {here:?} {why}")));
                    }
                }
                "edit" | "change" => {
                    if !access.reads.contains(&here) {
                        access.reads.insert(0, here.clone());
                    }
                    if !access.writes.contains(&here) {
                        access.writes.push(here.clone());
                    }
                    if let Some(why) = skein::sandbox::exclusion_reason_for(Path::new(&here)) {
                        return Err(Fail::from(format!("view directory {here:?} {why}")));
                    }
                }
                _ => {
                    return Err(Fail::from(format!(
                        "files must be none, read or edit, not {value:?}"
                    )))
                }
            },
            "read" | "also_read" => {
                let dir = resolve_dir(&here, value)?;
                if !access.reads.contains(&dir) {
                    access.reads.push(dir);
                }
            }
            "unread" => {
                let dir = resolve_dir(&here, value).unwrap_or_else(|_| value.to_string());
                access.reads.retain(|p| p != &dir && p != value);
                access.writes.retain(|p| p != &dir && p != value);
            }
            "web" => {
                let on = bool_value(key, value)?;
                if on && !skein::sandbox::SANDBOX_AVAILABLE {
                    return Err(Fail::from("web access requires sandboxed commands, which are currently available only on macOS"));
                }
                if outside {
                    access.web = on;
                } else {
                    access.subagent_web = on;
                }
            }
            "search" => {
                if value == "off" {
                    if outside {
                        access.search = None;
                    } else {
                        access.subagent_search = None;
                    }
                } else {
                    let service = search_file(config, value).map_err(Fail::from)?;
                    if outside {
                        access.search = Some(Box::new(service));
                    } else {
                        access.subagent_search = Some(Box::new(service));
                    }
                }
            }
            "subagents" => {
                access.subagent_models = match value {
                    "auto" => vec![route_name.clone()],
                    "none" => Vec::new(),
                    other => {
                        let models = list(other);
                        for model in &models {
                            if route_file(config, model).is_none() {
                                return Err(Fail::from(format!(
                                    "route {model:?} doesn't exist or can't be read"
                                )));
                            }
                        }
                        models
                    }
                };
            }
            "mcp" => {
                access.mcp = if value == "none" {
                    Vec::new()
                } else {
                    list(value)
                };
            }
            "tools" => {
                access.tools = if value == "none" {
                    Vec::new()
                } else {
                    list(value)
                };
            }
            "requests" => {
                let n = number(key, value)?;
                if !(1..=200).contains(&n) {
                    return Err(Fail::from("requests out of bounds (1..=200)"));
                }
                access.limits.max_requests = n as u32;
            }
            "commands" => {
                let n = number(key, value)?;
                if !(1..=500).contains(&n) {
                    return Err(Fail::from("commands out of bounds (1..=500)"));
                }
                access.limits.max_tool_calls = n as u32;
            }
            "seconds" | "minutes" => {
                let n = number(key, value)?;
                let seconds = if key == "minutes" {
                    n.saturating_mul(60)
                } else {
                    n
                };
                if !(1..=28_800).contains(&seconds) {
                    return Err(Fail::from("seconds out of bounds (1..=28800)"));
                }
                access.limits.max_wall_seconds = seconds;
            }
            "command_seconds" => {
                let n = number(key, value)?;
                if !(1..=600).contains(&n) {
                    return Err(Fail::from("command_seconds out of bounds (1..=600)"));
                }
                access.command_seconds = n;
            }
            "output_bytes" => {
                let n = number(key, value)?;
                if !(256..=262_144).contains(&n) {
                    return Err(Fail::from("output_bytes out of bounds (256..=262144)"));
                }
                access.max_output_bytes = n as usize;
            }
            "subagent_requests" => {
                let n = number(key, value)?;
                if n > 500 {
                    return Err(Fail::from("subagent_requests out of bounds (0..=500)"));
                }
                access.limits.max_subagent_requests = n as u32;
            }
            "searches" => {
                let n = number(key, value)?;
                if n > 500 {
                    return Err(Fail::from("searches out of bounds (0..=500)"));
                }
                access.limits.max_searches = n as u32;
            }
            "concurrency" => {
                let n = number(key, value)?;
                if !(1..=8).contains(&n) {
                    return Err(Fail::from("concurrency out of bounds (1..=8)"));
                }
                access.limits.max_subagent_concurrency = n as u32;
            }
            "warn" => {
                access.stop.warn_usd = value.to_string();
                StopConfig {
                    warn_usd: access.stop.warn_usd.clone(),
                    stop_usd: access.stop.stop_usd.clone(),
                }
                .amounts()
                .map_err(Fail::from)?;
            }
            "stop" => {
                access.stop.stop_usd = value.to_string();
                StopConfig {
                    warn_usd: access.stop.warn_usd.clone(),
                    stop_usd: access.stop.stop_usd.clone(),
                }
                .amounts()
                .map_err(Fail::from)?;
            }
            "provider" => {
                if value.trim().is_empty() {
                    return Err(Fail::from("provider must not be empty"));
                }
                if !confirmed.iter().any(|p| p == value) {
                    confirmed.push(value.to_string());
                }
                named_providers.push(value.to_string());
            }
            "metered" => {
                accept_metered = bool_value(key, value)?;
            }
            other => {
                return Err(Fail::from(format!(
                    "unknown setting {other:?}; valid settings are role, model, files, read, also_read, unread, web, search, subagents, mcp, tools, requests, commands, seconds, command_seconds, output_bytes, subagent_requests, searches, concurrency, warn, stop, provider and metered"
                )));
            }
        }
    }

    let route = if route_changed {
        let mut route_cfg = route_file(config, &route_name).ok_or_else(|| {
            Fail::from(format!(
                "route {route_name:?} doesn't exist or can't be read"
            ))
        })?;
        if old.route.effort_pinned {
            if let Some(effort) = old.pinned() {
                if !route_cfg.levels().iter().any(|l| l == effort) {
                    return Err(Fail::from(format!(
                        "route {route_name:?} supports effort {}, not {effort:?}",
                        route_cfg.levels().join(", ")
                    )));
                }
                route_cfg.reasoning_effort = Some(effort.to_string());
            }
        }
        let mut route = Route::of(route_name.clone(), &route_cfg);
        route.effort_pinned = old.route.effort_pinned;
        route
    } else {
        old.check_unchanged(config, &location.role)
            .map_err(Fail::from)?;
        old.route.clone()
    };

    let mut new_terms = old.clone();
    new_terms.access = access;
    new_terms.route = route;
    new_terms.confirmed_providers = confirmed.clone();
    new_terms.confirmed_providers_version = skein::terms::CONFIRMED_PROVIDERS_VERSION;
    new_terms.legacy = false;
    if let Some(prompt) = role_prompt {
        new_terms.system = prompt;
    }
    if let Some(prompts) = role_prompts {
        new_terms.prompts = prompts;
    }

    // New providers and metered spending need explicit consent beyond the typed access change.
    let mut extra_providers: Vec<String> = Vec::new();
    let mut extra_metered = false;
    let check_route = |name: &str, extra_providers: &mut Vec<String>, extra_metered: &mut bool| {
        let Some(cfg) = route_file(config, name) else {
            return;
        };
        let route = Route::of(name.to_string(), &cfg);
        let provider = route.provider();
        let already = confirmed.iter().any(|p| p == &provider)
            || named_providers.iter().any(|p| p == &provider);
        if !already
            && super::ask::new_provider(t, &route).is_some()
            && !extra_providers.contains(&provider)
        {
            extra_providers.push(provider);
        }
        if cfg.spends_money() && !*extra_metered {
            let old_spends = old.route.billing == skein::config::Billing::Metered
                && !skein::config::is_loopback_base_url(&old.route.base_url);
            if !old_spends && !accept_metered {
                *extra_metered = true;
            }
        }
    };
    if route_changed {
        check_route(&route_name, &mut extra_providers, &mut extra_metered);
    }
    for model in new_terms.access.subagent_models.iter() {
        if !old.access.subagent_models.contains(model) {
            check_route(model, &mut extra_providers, &mut extra_metered);
        }
    }
    if new_terms.access.subagent_search.is_some()
        && old.access.subagent_search.is_none()
        && !accept_metered
    {
        extra_metered = true;
    }
    if new_terms.access.search.is_some() && old.access.search.is_none() && !accept_metered {
        extra_metered = true;
    }
    let increases = new_terms
        .access
        .diff_in(&old.access, Some(Path::new(&old.folder)));
    let extras = !extra_providers.is_empty() || extra_metered;
    let mut extra_lines = Vec::new();
    for who in &extra_providers {
        extra_lines.push(format!(
            "new provider {who} will receive the thread history"
        ));
    }
    if extra_metered {
        extra_lines.push("the change adds metered spending".to_string());
    }
    if preview {
        let mut preview_terms = new_terms.clone();
        for who in &extra_providers {
            if !preview_terms.confirmed_providers.contains(who) {
                preview_terms.confirmed_providers.push(who.clone());
            }
        }
        let changed = preview_terms != old;
        let mut consent: Vec<String> = extra_providers
            .iter()
            .map(|who| format!("provider={who}"))
            .collect();
        if extra_metered {
            consent.push("metered=yes".to_string());
        }
        write_stdout(&format!(
            "{}\n",
            json!({
                "skein_set_preview": 2,
                "thread": location.name,
                "changed": changed,
                "adds_permissions": increases,
                "extras": extra_lines,
                "consent": consent,
            })
        ))?;
        return Ok(0);
    }
    if extras {
        if !is_interactive() {
            let mut all = original.clone();
            for who in &extra_providers {
                all.push(format!("provider={who}"));
            }
            if extra_metered {
                all.push("metered=yes".to_string());
            }
            let command = format!(
                "skein set {} {}",
                location.command_argument(),
                all.iter()
                    .map(|c| super::threads::quote_argument(c))
                    .collect::<Vec<_>>()
                    .join(" ")
            );
            return Err(Fail::from(format!(
                "not changed: {}; confirm with: {command}",
                extra_lines.join("; ")
            )));
        }
        let question = format!("{}.\nApply this change?", extra_lines.join("\n"));
        if !ask_to_confirm(&question)? {
            return Err(Fail::from("not changed: you did not confirm the change"));
        }
    }
    for who in &extra_providers {
        if !new_terms.confirmed_providers.iter().any(|p| p == who) {
            new_terms.confirmed_providers.push(who.clone());
        }
    }
    if new_terms == old && new_terms == recorded {
        if as_json {
            write_stdout(&format!(
                "{}\n",
                json!({"skein_set": 2, "thread": location.name, "changed": false})
            ))?;
        }
        return Ok(0);
    }

    let access_changed = new_terms.access != recorded.access;
    let reduction = access_changed && increases.is_empty();
    let all_dirs = |location: &threads::ThreadLocation| {
        let mut dirs = vec![location.dir.clone()];
        dirs.extend(subagents::subagent_dirs(&location.dir));
        dirs
    };
    let mut working_dirs = Vec::new();
    for dir in all_dirs(location) {
        match follow::at_work(&dir) {
            Ok(true) => working_dirs.push(dir),
            Ok(false) => {}
            Err(e) => return Err(Fail::from(format!("the reduction did not happen: {e}"))),
        }
    }
    let working = !working_dirs.is_empty();
    if working && !reduction {
        return Err(Fail::from(format!(
            "{} is working; wait until it is done, or reduce access first",
            location.name
        )));
    }
    if reduction {
        // Stop active workers and subagents, then take the writer lock and verify under it that
        // none is active before recording the reduction. A worker that starts in the meantime is
        // stopped and the check is repeated. If any step fails, the old access remains in force.
        let began = Instant::now();
        loop {
            let mut active = Vec::new();
            for dir in all_dirs(location) {
                match follow::at_work(&dir) {
                    Ok(true) => active.push(dir),
                    Ok(false) => {}
                    Err(e) => return Err(Fail::from(format!("the reduction did not happen: {e}"))),
                }
            }
            for dir in &active {
                let ending = follow::ask_to_stop(dir)
                    .map_err(|e| Fail::from(format!("the reduction did not happen: {e}")))?;
                if let Some(ending) = ending {
                    if !ending
                        .wait(Duration::from_secs(5))
                        .map_err(|e| Fail::from(format!("the reduction did not happen: {e}")))?
                    {
                        return Err(Fail::from(
                            "the reduction did not happen: the thread did not stop in time",
                        ));
                    }
                }
            }
            match crate::cli::ask::lock_thread(location) {
                Ok((held, mut journal)) => {
                    if journal.thread().terms() != Some(&recorded)
                        || after.is_some_and(|n| journal.thread().records.len() as u64 != n)
                    {
                        return Err(Fail::from(
                            "the reduction did not happen: the thread changed; try again",
                        ));
                    }
                    // `lock_thread` holds the live lock briefly together with the writer lock,
                    // so no worker can be active or start between this check and the append.
                    let _ = &held;
                    journal
                        .append(Record::Terms(Box::new(new_terms.clone())))
                        .map_err(|e| Fail::from(format!("the reduction did not happen: {e}")))?;
                    break;
                }
                Err(f) if began.elapsed() < Duration::from_secs(5) => {
                    let _ = f;
                    std::thread::sleep(Duration::from_millis(20));
                }
                Err(f) => {
                    return Err(Fail::from(format!(
                        "the reduction did not happen: {}",
                        f.error
                    )))
                }
            }
        }
    } else {
        let (_held, mut journal) = crate::cli::ask::lock_thread(location)?;
        if journal.thread().terms() != Some(&recorded)
            || after.is_some_and(|n| journal.thread().records.len() as u64 != n)
        {
            return Err(Fail::from(
                "the thread changed by another process; try again",
            ));
        }
        // The engine would refuse to deliver such a message, so say so before the change.
        if !increases.is_empty()
            && !notes::waiting(&location.dir, Some(journal.thread())).is_empty()
        {
            return Err(Fail::from(
                "not changed: a queued message is waiting, and a queued message never gains access; send it first, or withdraw it",
            )
            .hint(format!("skein unsend {}", location.command_argument())));
        }
        journal
            .append(Record::Terms(Box::new(new_terms.clone())))
            .map_err(|e| Fail::from(format!("the change did not happen: {e}")))?;
    }
    if as_json {
        write_stdout(&format!(
            "{}\n",
            json!({
                "skein_set": 2,
                "thread": location.name,
                "changed": true,
                "adds_permissions": increases,
                "access": new_terms.access,
            })
        ))?;
    } else if !increases.is_empty() {
        for line in &increases {
            write_stderr(&format!("increase: {line}\n"));
        }
    }
    Ok(0)
}
