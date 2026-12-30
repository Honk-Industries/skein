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
use skein::config::{DelegationStyle, ViewConfig, EFFORTS};
use skein::events::plain;
use skein::role::{self, check_name, reach, short, From, Role, PLAIN};
use skein::run::RunConfig;
use skein::sandbox::SANDBOX_AVAILABLE;
use skein::terms::Route;
use skein_shared::text::{display_width, pad_right, truncate_width};
use std::fs;
use std::path::Path;
use std::process::Command;

/// Run `skein role`: list the roles, show one role in detail, or change one.
pub fn roles(g: &Arguments) -> Result<i32, Fail> {
    let config = home()?.join(".config/skein");
    let here = std::env::current_dir().map_err(|e| format!("current directory: {e}"))?;
    let changes = g.values_of("-s");
    let prune = g.has_flag("--prune");
    let preview = g.has_flag("--preview");
    if g.has_flag("-e") && (!changes.is_empty() || prune || preview) {
        return Err(
            Fail::from("-e can't be combined with -s, --prune or --preview").hint("skein role -h"),
        );
    }
    if let Some(from) = g.value("--from") {
        let others = g.has_flag("-e") || g.value("-r").is_some() || !changes.is_empty() || prune;
        return match g.operands.first() {
            Some(name) if preview && !others => preview_switch(&config, from, name, &here),
            _ => Err(
                Fail::from("--from requires --preview and a role, without other changes")
                    .hint("skein role -h"),
            ),
        };
    }
    if let (Some(name), true) = (g.operands.first(), g.has_flag("-e")) {
        if g.has_flag("-j") {
            return edit_json(&config, name, g.value("-r"), &here);
        }
        return edit(&config, name, g.value("-r"), &here);
    }
    if let (Some(name), true) = (
        g.operands.first(),
        !changes.is_empty() || g.value("-r").is_some() || prune || preview,
    ) {
        return set(&config, name, g.value("-r"), changes, &here, prune, preview);
    }
    if g.has_flag("-e") || g.value("-r").is_some() || !changes.is_empty() || prune || preview {
        return Err(
            Fail::from("-e, -r, -s, --prune and --preview require the name of a role")
                .hint("skein role -h"),
        );
    }
    if let Some(name) = g.operands.first() {
        let role =
            role::open(&config, name, &here).map_err(|e| Fail::from(e).hint("skein role"))?;
        let rows = facts(&config, name, &role, &here);
        if g.has_flag("-j") {
            let prompt = role.system_prompt.as_deref().unwrap_or("");
            let facts: Vec<Value> = rows.iter().map(|(what, is)| json!([what, is])).collect();
            let first = role.files.first().filter(|_| role.from != From::Skein);
            // The version of this document. The list of roles below is a separate document with its
            // own version.
            let page = json!({"skein_role": 3, "name": name, "facts": facts, "prompt": prompt, "file": first,
                "inherits": role.like, "prompt_source": prompt_source(&role),
                "settings": settings(&config, name, &role, &here), "followers": role::followers(&config, name, &here), "user": role.from == From::User, "project": role.from == From::Project});
            return write_stdout(&format!("{page}\n"))
                .map(|()| 0)
                .map_err(Fail::from);
        }
        let has_shadowed = role::precedence_layers(&config, name, &here)
            .iter()
            .any(|layer| !layer.active);
        let mut display_rows: Vec<(&'static str, String)> = Vec::new();
        for (what, is) in rows {
            match what {
                "from" => continue,
                "precedence" if !has_shadowed => continue,
                "inherits" if role.like.is_none() => continue,
                "errors" => {
                    let mut kept = Vec::new();
                    for part in is.split("; ") {
                        if !part.starts_with("route ") {
                            kept.push(part);
                        }
                    }
                    if kept.is_empty() {
                        continue;
                    }
                    display_rows.push((what, kept.join("; ")));
                }
                _ => display_rows.push((what, is)),
            }
        }
        let label_w = display_rows
            .iter()
            .map(|(what, _)| display_width(what))
            .max()
            .unwrap_or(9)
            .max(9);
        for (what, is) in display_rows {
            write_stdout(&format!(
                "{}  {}\n",
                pad_right(what, label_w),
                single_line(&is)
            ))?;
        }
        let prompt = role
            .system_prompt
            .map_or("no prompt".into(), |t| output::sanitize_text(&t));
        let indent = " ".repeat(label_w + 2);
        let prompt = prompt.replace('\n', &format!("\n{indent}"));
        return write_stdout(&format!("{}  {}\n", pad_right("prompt", label_w), prompt))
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
            let mut row = json!({
                "name": single_line(name),
                "about": ok.map(|r| single_line(&r.summary(&config, &here))),
                "trouble": role.as_ref().err().map(|e| single_line(plain(e))),
                "project": ok.is_some_and(|r| r.from == From::Project),
                "for": ok.and_then(purpose),
                "blocked_reason": ok.and_then(|r| r.blocked_reason(&config, &here)).map(|e| single_line(&e).to_string()),
                "default": name == default_role,
                "reach": ok.map(|r| single_line(&brief_reach(r))),
                "files": ok.map(Files::of),
                "web": ok.is_some_and(Role::subagents_can_go_online),
                "search": ok.is_some_and(|r| r.search.is_some()),
            });
            if let Some(r) = ok {
                let obj = row.as_object_mut().expect("role row is an object");
                obj.insert("source".into(), json!(r.source_label()));
                if let Some(like) = &r.like {
                    obj.insert("inherits".into(), json!(like));
                }
                obj.insert(
                    "delegation".into(),
                    json!(r.effective_delegation(name).as_str()),
                );
                obj.insert("mcp".into(), json!(r.mcp));
                if !r.routes.is_empty() {
                    obj.insert("routes".into(), json!(r.routes));
                }
                if let Some(pref) = &r.preferred_model {
                    obj.insert("preferred_model".into(), json!(pref));
                }
                if !r.delegate_roles.is_empty() {
                    obj.insert("delegate_roles".into(), json!(r.delegate_roles));
                    obj.insert("auto_delegate".into(), json!(r.auto_delegate));
                }
                if !r.allow_project_roles.is_empty() {
                    obj.insert("allow_project_roles".into(), json!(r.allow_project_roles));
                }
                let shadowed: Vec<String> = role::precedence_layers(&config, name, &here)
                    .into_iter()
                    .filter(|l| !l.active)
                    .map(|l| {
                        let kind = match l.from {
                            From::User => "user",
                            From::Project => "project",
                            From::Skein => "built-in",
                        };
                        match l.note {
                            Some(note) => format!("{kind} ({note})"),
                            None => kind.into(),
                        }
                    })
                    .collect();
                if !shadowed.is_empty() {
                    obj.insert("precedence_shadowed".into(), json!(shadowed));
                }
                let delegatable_by = leads_allowing(&config, name, &all, &here);
                if !delegatable_by.is_empty() {
                    obj.insert("delegatable_by".into(), json!(delegatable_by));
                }
            }
            row
        };
        let rows: Vec<Value> = all.iter().map(one).collect();
        return write_stdout(&format!("{}\n", json!({"skein_role": 1, "roles": rows})))
            .map(|()| 0)
            .map_err(Fail::from);
    }
    let name_width = all
        .iter()
        .map(|(_, name)| display_width(&single_line(name)))
        .max()
        .unwrap_or(0);
    let width = terminal_width();
    for (role, name) in &all {
        let text = match role {
            Ok(r) => {
                let access = match r.blocked_reason(&config, &here) {
                    Some(why) => {
                        let why = why
                            .strip_prefix("can't determine which files contain keys: ")
                            .unwrap_or(&why);
                        format!("{}, not here: {why}", brief_reach(r))
                    }
                    None => r.reach(),
                };
                let routes = match r.routes.len() {
                    0 => "no routes".to_string(),
                    1 => r.routes[0].clone(),
                    n => format!(
                        "{} (+{} more)",
                        r.default_route().unwrap_or(r.routes[0].as_str()),
                        n - 1
                    ),
                };
                let mut parts = vec![access, routes];
                if let Some(about) = purpose(r) {
                    parts.push(about);
                }
                parts.join(" · ")
            }
            Err(e) => format!("not usable: {}", plain(e)),
        };
        let name_text = single_line(name);
        let available = width.saturating_sub(name_width + 2).max(20);
        let what = truncate_width(&single_line(&text), available);
        write_stdout(&format!(
            "{}  {}\n",
            pad_right(&name_text, name_width),
            what
        ))?;
    }
    Ok(0)
}

/// The width that list output should try to stay within.
fn terminal_width() -> usize {
    // SAFETY: `libc::winsize` is a plain-old-data C struct and `TIOCGWINSZ` writes into it.
    let mut size: libc::winsize = unsafe { std::mem::zeroed() };
    let ok = unsafe { libc::ioctl(libc::STDOUT_FILENO, libc::TIOCGWINSZ, &mut size) };
    if ok == 0 && size.ws_col > 0 {
        (size.ws_col as usize).max(80)
    } else {
        100
    }
}

/// Lead roles that currently allow delegating to `target` (respecting project-role opt-in).
fn leads_allowing(
    config: &Path,
    target: &str,
    all: &[(Result<Role, String>, String)],
    here: &Path,
) -> Vec<String> {
    let mut leads = Vec::new();
    for (lead_res, lead_name) in all {
        if lead_name == target {
            continue;
        }
        let Ok(lead) = lead_res else { continue };
        if !lead.delegate_roles.iter().any(|r| r == target) {
            continue;
        }
        let offers = role::settings(config, lead_name, None, here)
            .map(|(c, _)| c.subagents)
            .unwrap_or_default();
        if role::evaluate_specialist(config, lead, &offers, target, here).is_ok() {
            leads.push(lead_name.clone());
        }
    }
    leads
}

/// The effective properties of a new thread in this role and directory, which can differ from the
/// role's file.
fn facts(config: &Path, name: &str, role: &Role, here: &Path) -> Vec<(&'static str, String)> {
    let mut out = Vec::new();
    let mut errors = Vec::new();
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
        [role.origin(), files.clone()]
            .into_iter()
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(": "),
    ));
    let source_desc = if files.is_empty() {
        role.source_label().to_string()
    } else {
        format!("{} ({files})", role.source_label())
    };
    out.push(("source", source_desc));
    let layers = role::precedence_layers(config, name, here);
    let shadowed: Vec<String> = layers
        .iter()
        .filter(|l| !l.active)
        .map(|l| {
            let kind = match l.from {
                From::User => "user",
                From::Project => "project",
                From::Skein => "built-in",
            };
            let paths = l
                .files
                .iter()
                .map(|p| short(p))
                .collect::<Vec<_>>()
                .join(", ");
            let loc = if paths.is_empty() {
                kind.to_string()
            } else {
                format!("{kind} {paths}")
            };
            match &l.note {
                Some(note) => format!("{loc}: {note}"),
                None => loc,
            }
        })
        .collect();
    let prec_desc = if shadowed.is_empty() {
        format!("{} (order: user > project > built-in)", role.source_label())
    } else {
        format!(
            "{} (order: user > project > built-in; {})",
            role.source_label(),
            shadowed.join("; ")
        )
    };
    out.push(("precedence", prec_desc));
    out.push((
        "inherits",
        match &role.like {
            Some(parent) => format!("{parent} (permission source)"),
            None => "none (defines own routes)".into(),
        },
    ));
    let web_only = role.web_only_here_description(here);
    let blocked_here = role.blocked_reason(config, here);
    let files_fact = |fallback: String| -> String {
        if let Some(what) = web_only {
            what.to_string()
        } else if let Some(why) = &blocked_here {
            format!("blocked here ({why})")
        } else {
            fallback
        }
    };
    let mut known: Option<RunConfig> = None;
    let mut spends = false;
    let mut routes = Vec::new();
    let default_route = role.default_route().map(str::to_string);
    for route in &role.routes {
        let read = role::settings(config, name, Some(route), here);
        let read = read.and_then(|(c, _)| {
            find_files(&c.route)?;
            if let role::RouteReadiness::NotReady(reason) =
                role::check_route_readiness(config, &c.route)
            {
                return Err(reason);
            }
            Ok(c)
        });
        let words = match read {
            Ok(cfg) => {
                spends |= cfg.spends_money();
                let words = output::route(&Route::of(route.clone(), &cfg.route));
                // Prefer a route that carries the spending thresholds, which only a metered route
                // has.
                if known.as_ref().is_none_or(|k| k.stop.is_none()) {
                    known = Some(cfg);
                }
                words
            }
            Err(e) => {
                let reason = plain(&route_problem(&config.join("routes"), route, e)).to_string();
                errors.push(format!("route {route}: {reason}"));
                format!("not usable: {reason}")
            }
        };
        let is_default = default_route.as_deref() == Some(route.as_str());
        let first = if is_default && role.preferred_model.as_deref() == Some(route.as_str()) {
            " · preferred (default)"
        } else if is_default {
            " · the default"
        } else {
            ""
        };
        routes.push(("model", format!("{route}: {words}{first}")));
    }
    let Some(cfg) = known else {
        out.push(("files", files_fact(role.reach())));
        out.extend(routes);
        if !errors.is_empty() {
            out.push(("errors", errors.join("; ")));
        }
        return out;
    };
    match &cfg.view {
        Some(v) => {
            out.push((
                "files",
                files_fact(reach(
                    &v.read
                        .iter()
                        .map(|f| short(Path::new(f)))
                        .collect::<Vec<_>>(),
                    &v.write
                        .iter()
                        .map(|f| short(Path::new(f)))
                        .collect::<Vec<_>>(),
                )),
            ));
            if let Some(why) = &blocked_here {
                errors.push(format!("directory blocked: {why}"));
            }
            let blocked = blocked_here.as_ref().map_or(String::new(), |why| {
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
        None => out.push(("files", files_fact("no file access, no commands".into()))),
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
    let of_first = if role.can_start_subagents() {
        role::settings(config, name, None, here)
            .map(|(c, _)| c.subagents)
            .unwrap_or_default()
    } else {
        Vec::new()
    };
    if role.can_start_subagents() {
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
                    "on {on}, {} requests per turn in total, max concurrency {}",
                    limits.max_subagent_requests, limits.max_subagent_concurrency
                ),
            },
        ));
    }
    // Delegation policy and specialist eligibility (both as a lead and as a specialist).
    let mut deleg_parts = vec![format!(
        "style: {}",
        role.effective_delegation(name).as_str()
    )];
    if role.delegate_roles.is_empty() {
        deleg_parts.push("no specialist roles enabled (inherits lead role only)".to_string());
    } else {
        let mode = if role.auto_delegate {
            "automatic selection enabled"
        } else {
            "manual only (-w / /with; automatic model selection disabled)"
        };
        deleg_parts.push(mode.to_string());
        let mut eligible = Vec::new();
        for spec_name in &role.delegate_roles {
            match role::evaluate_specialist(config, role, &of_first, spec_name, here) {
                Ok(offer) => eligible.push(format!("{}: {}", offer.role, offer.summary)),
                Err(why) => {
                    errors.push(format!("delegate role {spec_name}: {why}"));
                    eligible.push(format!("{spec_name}: ineligible ({why})"));
                }
            }
        }
        if !eligible.is_empty() {
            deleg_parts.push(format!("specialists: {}", eligible.join(" | ")));
        }
        if !role.allow_project_roles.is_empty() {
            let formatted: Vec<String> = role
                .allow_project_roles
                .iter()
                .map(|entry| match role::parse_project_role_opt_in(entry) {
                    Ok((dir, r)) => format!("{r} (in {})", short(Path::new(dir))),
                    Err(_) => entry.clone(),
                })
                .collect();
            deleg_parts.push(format!("project role opt-ins: {}", formatted.join(", ")));
        }
    }
    let all_roles: Vec<_> = role::all(config, here)
        .into_iter()
        .map(|n| (role::open(config, &n, here), n))
        .collect();
    let leads = leads_allowing(config, name, &all_roles, here);
    if !leads.is_empty() {
        deleg_parts.push(format!("delegatable by: {}", leads.join(", ")));
    } else if role.from == From::Project {
        deleg_parts.push("not opted in for delegation (project role requires explicit allow_project_roles opt-in)".to_string());
    }
    out.push(("delegation", deleg_parts.join(" · ")));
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
            Some(s) => {
                let mut text = format!(
                    "subagents can search with {}, up to {} per turn in total. The service receives their queries, which \
                     are based on your messages and public information; it {}. Price: ${} per search according to your \
                     settings of {}; the service doesn't report one",
                    s.recipient(),
                    skein::spend::searches(limits.max_searches),
                    s.retention(),
                    s.price_usd,
                    s.checked_on
                );
                if let Err(e) = skein::search::check_credential_file(s) {
                    text += &format!(" · not ready: {e}");
                    errors.push(e);
                }
                text
            }
            None => "none".into(),
        },
    ));
    if !role.mcp.is_empty() {
        out.push(("mcp", role.mcp.join(", ")));
    }
    if !role.tools.is_empty() {
        out.push(("tools", role.tools.join(", ")));
    }
    if role.clarify {
        out.push(("clarify", "on (ask_user enabled)".into()));
    }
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
    if !errors.is_empty() {
        out.push(("errors", errors.join("; ")));
    }
    out
}

/// Where the prompt of a role comes from.
fn prompt_source(role: &Role) -> &'static str {
    if role.from == From::Project {
        "project"
    } else if role
        .files
        .iter()
        .any(|path| path.extension().is_some_and(|extension| extension == "md"))
        || (role.from == From::User
            && role.files.iter().any(|path| {
                path.extension()
                    .is_some_and(|extension| extension == "json")
                    && fs::read_to_string(path)
                        .ok()
                        .and_then(|text| serde_json::from_str::<Value>(&text).ok())
                        .is_some_and(|value| {
                            value
                                .get("system_prompt")
                                .is_some_and(|prompt| prompt.is_string())
                        })
            }))
    {
        "user"
    } else {
        "built-in"
    }
}

/// Quote a project's description of its own role, so that it cannot be mistaken for information
/// from Skein.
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

/// The settings that can be changed without an editor, in display order, with their current values
/// and the available choices. `many` marks settings that accept several values, which are toggled
/// individually. In each choice, `sets` is the value for `skein role -s KEY=VALUE`, or null if the
/// choice cannot be made.
fn setting_rows(config: &Path, name: &str, role: &Role, cwd: &Path) -> Vec<Value> {
    let (view, limits, stop, subagents) = role.parts();
    let mut out = Vec::new();
    let mut row = |group: &str,
                   key: &str,
                   label: &str,
                   about: &str,
                   is: String,
                   all: Vec<(String, String, bool)>| {
        let route_setting = matches!(key, "default" | "routes" | "subagents");
        let all: Vec<Value> = all
            .into_iter()
            .map(|(v, description, on)| {
                let readiness =
                    (route_setting && !matches!(v.as_str(), "auto" | "none")).then(|| {
                        match role::route_file(config, &v) {
                            Some(route) => role::check_route_readiness(config, &route),
                            None => {
                                role::RouteReadiness::NotReady("route file can't be read".into())
                            }
                        }
                    });
                let mut choice =
                    json!({"value": v, "description": single_line(&description), "on": on});
                if let Some(readiness) = readiness {
                    choice["readiness"] = json!(readiness.as_str());
                    choice["readiness_note"] = json!(readiness.note());
                }
                choice
            })
            .collect();
        let many = [
            "routes",
            "subagents",
            "delegate_roles",
            "allow_project_roles",
            "mcp",
        ]
        .contains(&key);
        out.push(
            json!({"group": group, "key": key, "label": label, "about": about, "is": single_line(&is), "choices": all, "many": many}),
        );
    };
    let to_text = |value: &str| value.to_string();
    let here = |all: &[String]| all.iter().any(|f| f == ".");
    let writes = view.is_some_and(|v| !v.write.is_empty());
    row(
        "Capabilities",
        "files",
        "Local files",
        "What commands can do in the directory in which a thread is started. Whatever a command reads is sent to the model's provider.",
        role.web_only_here_description(cwd)
            .map(str::to_string)
            .unwrap_or_else(|| role.reach()),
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
        "Capabilities",
        "web",
        "Web pages",
        "Whether subagents can read public web pages. Such subagents have no access to your files.",
        to_text(if role.web { "on, for subagents" } else { "off" }),
        vec![
            (to_text("off"), to_text("no web access"), !role.web),
            (to_text("on"), to_text(yes), role.web),
        ],
    );
    let has = services(config);
    if has.is_empty() && role.search.is_none() {
        row(
            "Capabilities",
            "search",
            "Web search",
            "Web search lets subagents query a search service. No search service is configured yet; add ~/.config/skein/search/parallel.json or press Enter for setup guidance.",
            "not configured".into(),
            Vec::new(),
        );
    } else {
        let mut all = vec![(to_text("off"), to_text("no search"), role.search.is_none())];
        all.extend(has.into_iter().map(|n| {
            let on = role.search.as_ref() == Some(&n);
            let (who, note) = match role::search_file(config, &n) {
                Ok(service) => {
                    let note = skein::search::check_credential_file(&service)
                        .err()
                        .map_or(String::new(), |e| format!(" · not ready: {e}"));
                    (service.recipient(), note)
                }
                Err(e) => (
                    n.clone(),
                    format!(" · not ready: {}", single_line(plain(&e))),
                ),
            };
            (
                n,
                format!("subagents can search with {who}, which receives their queries{note}"),
                on,
            )
        }));
        let is = role
            .search
            .as_ref()
            .map_or("off".into(), |n| format!("{n}, for subagents"));
        row(
            "Capabilities",
            "search",
            "Web search",
            "The service with which subagents can search the web. It receives their queries.",
            is,
            all,
        );
    }
    row(
        "Capabilities",
        "clarify",
        "Clarification",
        "Whether the model may pause a turn to ask you a clarification question (ask_user).",
        to_text(if role.clarify { "on" } else { "off" }),
        vec![
            (
                to_text("off"),
                to_text("no clarification question"),
                !role.clarify,
            ),
            (
                to_text("on"),
                to_text("the model may pause to ask a clarification question"),
                role.clarify,
            ),
        ],
    );
    let mcp_servers = skein::mcp::list_servers(config).unwrap_or_default();
    if !mcp_servers.is_empty() || !role.mcp.is_empty() {
        let mut names = mcp_servers;
        for authorized in &role.mcp {
            if !names.contains(authorized) {
                names.push(authorized.clone());
            }
        }
        let mut choices = vec![(
            to_text("none"),
            to_text("no external MCP servers"),
            role.mcp.is_empty(),
        )];
        for server in names {
            let description = match skein::mcp::load_server(config, &server) {
                Ok(cfg) => {
                    let status = if cfg.approved {
                        "approved"
                    } else {
                        "unapproved"
                    };
                    let count = cfg.tools.len();
                    let unit = if count == 1 { "tool" } else { "tools" };
                    format!("{status} · {count} {unit}")
                }
                Err(e) => format!("not usable: {}", single_line(plain(&e))),
            };
            let on = role.mcp.contains(&server);
            choices.push((server, description, on));
        }
        let is = if role.mcp.is_empty() {
            to_text("none")
        } else {
            role.mcp.join(", ")
        };
        row(
            "Capabilities",
            "mcp",
            "MCP servers",
            "External local MCP servers this role may call. Adding a server grants its tools and requires confirmation.",
            is,
            choices,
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
    let default_route = role.default_route().map(str::to_string);
    row(
        "Lead & Models",
        "default",
        "Lead model",
        "The model of a new thread, unless you choose another with /model.",
        default_route.clone().unwrap_or_default(),
        all.iter()
            .map(|n| {
                let on = default_route.as_deref() == Some(n.as_str());
                let description = if role.routes.contains(n) {
                    words(n)
                } else {
                    format!("{} (adds to Allowed models)", words(n))
                };
                (n.clone(), description, on)
            })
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
        "Lead & Models",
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
    row(
        "Lead & Models",
        "routes",
        "Allowed models",
        "The models that a thread in this role can use. The files that it reads can be sent to any of them.",
        role.routes.join(", "),
        all.iter()
            .map(|n| (n.clone(), words(n), role.routes.contains(n)))
            .collect(),
    );
    let delegation = role.effective_delegation(name);
    let delegation_is = match role.delegation {
        Some(_) => delegation.as_str().to_string(),
        None => format!("{} (default)", delegation.as_str()),
    };
    row(
        "Delegation",
        "delegation",
        "Delegation style",
        "How readily the lead delegates independent work to subagents. Manual delegates only when you explicitly ask.",
        delegation_is,
        DelegationStyle::ALL
            .iter()
            .map(|style| {
                (
                    to_text(style.as_str()),
                    to_text(style.description()),
                    *style == delegation,
                )
            })
            .collect(),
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
            "Delegation",
            "subagents",
            "Worker models",
            "The models that subagents can use. The model that starts a subagent chooses from them. Metered models are used only if you select them here or if the thread itself uses one.",
            is,
            all,
        );
        row(
            "Delegation",
            "concurrency",
            "Concurrency",
            "Maximum number of subagents allowed to run simultaneously (1 to 8).",
            format!("{}", limits.max_subagent_concurrency),
            {
                let mut of = [1u64, 2, 4, 8].to_vec();
                let now: u64 = limits.max_subagent_concurrency.into();
                of.push(now);
                of.sort_unstable();
                of.dedup();
                of.into_iter()
                    .map(|n| (n.to_string(), format!("{n} concurrent"), n == now))
                    .collect()
            },
        );
        let safe_order = ["explore", "review", "debug", "test", "audit"];
        let mut opened: Vec<(String, Result<Role, String>)> = role::all(config, cwd)
            .into_iter()
            .map(|role_name| {
                let result = role::open(config, &role_name, cwd);
                (role_name, result)
            })
            .collect();
        opened.sort_by(|(left_name, left), (right_name, right)| {
            let key = |role_name: &str, result: &Result<Role, String>| -> (u8, usize, String) {
                match result {
                    Ok(r) if r.from == From::Project => (2, 0, role_name.to_string()),
                    Ok(r) if r.from == From::Skein && safe_order.contains(&role_name) => (
                        0,
                        safe_order
                            .iter()
                            .position(|name| *name == role_name)
                            .unwrap_or(usize::MAX),
                        role_name.to_string(),
                    ),
                    Ok(_) => (1, 0, role_name.to_string()),
                    Err(_) => (3, 0, role_name.to_string()),
                }
            };
            key(left_name, left).cmp(&key(right_name, right))
        });
        let mut specialist_choices = vec![(
            to_text("none"),
            to_text("subagents inherit the lead role only"),
            role.delegate_roles.is_empty(),
        )];
        for (role_name, result) in &opened {
            let desc = match result {
                Ok(r) => {
                    let writable = r.parts().0.is_some_and(|view| !view.write.is_empty());
                    let capability = if writable {
                        "writable"
                    } else if r.web || r.search.is_some() {
                        "web"
                    } else {
                        "read-only"
                    };
                    let mut parts = vec![purpose(r).unwrap_or_else(|| r.reach())];
                    parts.push(capability.to_string());
                    if let Some(effort) = &r.effort {
                        parts.push(format!("effort {effort}"));
                    }
                    if let Some(model) = r.default_route() {
                        parts.push(format!("model: {model}"));
                    }
                    if r.from == From::Project {
                        parts.push("(project role — requires Project specialists opt-in)".into());
                    }
                    parts.join(" · ")
                }
                Err(e) => format!("not usable: {}", plain(e)),
            };
            let on = role.delegate_roles.contains(role_name);
            specialist_choices.push((role_name.clone(), desc, on));
        }
        let deleg_is = if role.delegate_roles.is_empty() {
            to_text("none")
        } else {
            role.delegate_roles.join(", ")
        };
        row(
            "Delegation",
            "delegate_roles",
            "Specialist roles",
            "Specialist roles this lead may delegate to. Effective permissions, routes, and limits are always the intersection of lead and specialist.",
            deleg_is,
            specialist_choices,
        );
        if !role.delegate_roles.is_empty() {
            row(
                "Delegation",
                "auto_delegate",
                "Automatic delegation",
                "Whether the model may automatically choose among allowed specialist roles. Turn off to allow specialist selection only via -w / /with.",
                to_text(if role.auto_delegate { "on" } else { "off" }),
                vec![
                    (
                        to_text("on"),
                        to_text("lead model may choose among eligible specialist roles"),
                        role.auto_delegate,
                    ),
                    (
                        to_text("off"),
                        to_text("only the user (-w / /with) may select specialist roles"),
                        !role.auto_delegate,
                    ),
                ],
            );
            let mut proj_choices = vec![(
                to_text("none"),
                to_text("do not allow project-defined roles for delegation"),
                role.allow_project_roles.is_empty(),
            )];
            let active_root = role::project_root(cwd);
            for role_name in &role.delegate_roles {
                let on = role::is_project_role_opted_in(&role.allow_project_roles, role_name, cwd);
                let scoped_value = active_root
                    .as_deref()
                    .and_then(|root| role::format_project_role_opt_in(root, role_name).ok());
                let Some(val) = scoped_value else {
                    continue;
                };
                let desc = match role::open(config, role_name, cwd) {
                    Ok(r) if r.from == From::Project => format!(
                        "project-defined role in {} (scoped to this project only)",
                        short(active_root.as_deref().unwrap_or(cwd))
                    ),
                    Ok(r) => format!("currently {} role", r.source_label()),
                    Err(_) => "not currently defined".into(),
                };
                proj_choices.push((val, desc, on));
            }
            for entry in &role.allow_project_roles {
                if !proj_choices.iter().any(|(v, _, _)| v == entry) {
                    let desc = match role::parse_project_role_opt_in(entry) {
                        Ok((dir, r)) => {
                            format!("project role {r} scoped to {}", short(Path::new(dir)))
                        }
                        Err(_) => "project-scoped opt-in".into(),
                    };
                    proj_choices.push((entry.clone(), desc, true));
                }
            }
            let proj_is = if role.allow_project_roles.is_empty() {
                to_text("none")
            } else {
                role.allow_project_roles
                    .iter()
                    .map(|entry| match role::parse_project_role_opt_in(entry) {
                        Ok((dir, r)) => format!("{r} (in {})", short(Path::new(dir))),
                        Err(_) => entry.clone(),
                    })
                    .collect::<Vec<_>>()
                    .join(", ")
            };
            row(
                "Delegation",
                "allow_project_roles",
                "Project specialists",
                "Project-defined roles (.skein/roles) explicitly opted in for delegation. Required before delegating to any project role.",
                proj_is,
                proj_choices,
            );
        }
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
            "Limits & Spending",
            key,
            label,
            "A turn ends when it reaches this limit. /retry continues it. You can type any other number.",
            format!("{now} {unit}"),
            numbers(of, now, unit),
        );
    };
    turn(
        "minutes",
        "Time limit",
        minutes,
        &[5, 10, 30, 60, 120, 480],
        "minutes",
    );
    turn(
        "requests",
        "Request limit",
        limits.max_requests.into(),
        &[10, 20, 40, 80, 200],
        "requests",
    );
    if view.is_some() {
        turn(
            "commands",
            "Command limit",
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
        let group = "Limits & Spending";
        let is = |n: &String| format!("at ${n}");
        let all = money(&["0.10", "0.50", "1.00", "5.00"], &stop.warn_usd, "warns");
        row(
            group,
            "warn",
            "Warn threshold",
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
            "Stop threshold",
            "The estimated cost at which a thread stops. Only a limit on the provider's key is a real cap.",
            is(&stop.stop_usd),
            all,
        );
    }
    let group_order = |group: &str| match group {
        "Lead & Models" => 0,
        "Delegation" => 1,
        "Capabilities" => 2,
        "Limits & Spending" => 3,
        _ => 4,
    };
    let key_order = |group: &str, key: &str| match (group, key) {
        ("Lead & Models", "default") => 0,
        ("Lead & Models", "effort") => 1,
        ("Lead & Models", "routes") => 2,
        ("Delegation", "delegation") => 0,
        ("Delegation", "subagents") => 1,
        ("Delegation", "delegate_roles") => 2,
        ("Delegation", "auto_delegate") => 3,
        ("Delegation", "allow_project_roles") => 4,
        ("Delegation", "concurrency") => 5,
        ("Capabilities", "files") => 0,
        ("Capabilities", "web") => 1,
        ("Capabilities", "search") => 2,
        ("Capabilities", "clarify") => 3,
        ("Capabilities", "mcp") => 4,
        ("Limits & Spending", "minutes") => 0,
        ("Limits & Spending", "requests") => 1,
        ("Limits & Spending", "commands") => 2,
        ("Limits & Spending", "warn") => 3,
        ("Limits & Spending", "stop") => 4,
        _ => 5,
    };
    out.sort_by_key(|row| {
        let group = row["group"].as_str().unwrap_or("");
        let key = row["key"].as_str().unwrap_or("");
        (group_order(group), key_order(group, key))
    });
    out
}

/// The settings of a role for its page, including the effect of each choice and of a reset.
fn settings(config: &Path, name: &str, role: &Role, here: &Path) -> Vec<Value> {
    let mut out = setting_rows(config, name, role, here);
    // Mark the choices that would extend the role's permissions. This is determined by comparing
    // the resulting roles, not inferred from the setting.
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
        // If the effect cannot be determined here, it is reported when the change is applied.
        let then = |value: &str| {
            let changed = if key == "routes" {
                let change = [(key.clone(), value.to_string())];
                apply_batch(config, name, &own, &change, true, here).map(|(text, _)| text)?
            } else {
                with_setting(config, name, &own, &key, value, here)?
            };
            role::preview(config, name, &changed, None)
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
        let explicit_subagents: Vec<String> =
            role.parts().3.map(|list| list.to_vec()).unwrap_or_default();
        let lead_default = role.default_route().map(str::to_string);
        let preferred = role.preferred_model.clone();
        for choice in row["choices"].as_array_mut().into_iter().flatten() {
            let value = choice["value"].as_str().unwrap_or("").to_string();
            let sets = if many {
                toggled(&key, &on, &value)
            } else {
                Some(value.clone())
            };
            choice["adds_permissions"] = match &sets {
                Some(_) if !many && choice["on"] == true => Value::Null,
                Some(sets) => adds_permissions(then(sets)),
                None => Value::Null,
            };
            choice["sets"] = json!(sets);
            if key == "routes" && choice["on"] == true {
                let mut removes = Vec::new();
                if lead_default.as_deref() == Some(value.as_str())
                    || preferred.as_deref() == Some(value.as_str())
                {
                    removes.push("Lead model".to_string());
                }
                if explicit_subagents.iter().any(|route| route == &value) {
                    removes.push("Worker models".to_string());
                }
                if !removes.is_empty() {
                    choice["removes_from"] = json!(removes);
                }
            }
        }
        let default = with_setting(config, name, &own, &key, "", here)
            .ok()
            .filter(|t| *t != own)
            .and_then(|t| role::preview(config, name, &t, None).ok());
        row["reset"] = match default {
            Some(then) => {
                let is = setting_rows(config, name, &then, here)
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

/// The complete value of a setting after one of its values was turned on or off. `None` if that
/// would leave a role without models.
fn toggled(key: &str, on: &[String], value: &str) -> Option<String> {
    let alone = |v: &str| {
        (key == "subagents" && ["auto", "none"].contains(&v))
            || (["delegate_roles", "allow_project_roles", "mcp"].contains(&key) && v == "none")
    };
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
        (true, "subagents" | "delegate_roles" | "allow_project_roles" | "mcp") => {
            Some("none".into())
        }
        (true, _) => None,
    }
}

/// Describe what `new` allows that `old` does not: file access, recipients of data and spending.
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
    if new.clarify && !old.clarify {
        out.push("the model may pause a turn to ask you a clarification question".into());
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
    let added_delegates: Vec<&str> = new
        .delegate_roles
        .iter()
        .filter(|name| !old.delegate_roles.contains(name))
        .map(String::as_str)
        .collect();
    if !added_delegates.is_empty() {
        out.push(format!(
            "lead can delegate to specialist roles: {}",
            added_delegates.join(", ")
        ));
    }
    if new.auto_delegate && !old.auto_delegate && !new.delegate_roles.is_empty() {
        out.push("lead model can automatically select allowed specialist roles".into());
    }
    let added_proj_roles: Vec<&str> = new
        .allow_project_roles
        .iter()
        .filter(|name| !old.allow_project_roles.contains(name))
        .map(String::as_str)
        .collect();
    if !added_proj_roles.is_empty() {
        out.push(format!(
            "project-defined roles opted in for delegation: {}",
            added_proj_roles.join(", ")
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
        .default_route()
        .filter(|n| old.default_route() != Some(*n) && paid(&n.to_string()))
    {
        out.push(format!("{n}, which is metered, becomes the default model"));
    }
    // Which models subagents can use depends on the model of the thread. A model that only the new
    // role allows is compared with everything that the old role allowed.
    let (mut starts, mut subagent_routes) = (false, Vec::new());
    for own in &new.routes {
        let before: Vec<String> = if old.routes.contains(own) {
            old.subagent_routes(config, own)
        } else {
            let all = old.routes.iter();
            all.flat_map(|own| old.subagent_routes(config, own))
                .collect()
        };
        let after = new.subagent_routes(config, own);
        starts |= before.is_empty() && !after.is_empty();
        subagent_routes.extend(after.into_iter().filter(|n| !before.contains(n)));
    }
    subagent_routes.sort();
    subagent_routes.dedup();
    if starts {
        out.push("the model can start subagents".into());
    }
    let (metered, others): (Vec<String>, Vec<String>) = subagent_routes.into_iter().partition(paid);
    if !metered.is_empty() {
        out.push(format!(
            "subagents can use {}, which is metered",
            metered.join(", ")
        ));
    }
    // The routes that the new role adds are already listed above.
    let others: Vec<String> = others
        .into_iter()
        .filter(|n| old.routes.contains(n))
        .collect();
    if !others.is_empty() {
        out.push(format!("subagents can use {}", others.join(", ")));
    }
    let mut longer = |now: u64, then: u64, unit: &str| {
        if then > now {
            out.push(format!("a turn can take {then} {unit} instead of {now}"));
        }
    };
    let (now, then) = (was.max_wall_seconds, limits.max_wall_seconds);
    if now % 60 == 0 && then % 60 == 0 {
        longer(now / 60, then / 60, "minutes");
    } else {
        longer(now, then, "seconds");
    }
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
    if limits.max_subagent_concurrency > was.max_subagent_concurrency {
        out.push(format!(
            "up to {} subagents can run concurrently instead of {}",
            limits.max_subagent_concurrency, was.max_subagent_concurrency
        ));
    }
    // An amount that cannot be read allows nothing.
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

/// Report what a thread in role `from` would additionally be allowed to do in role `name`. The
/// output is the document that `--preview` writes for a change to a single role.
fn preview_switch(config: &Path, from: &str, name: &str, here: &Path) -> Result<i32, Fail> {
    let open = |name: &str| {
        role::open(config, name, here)
            .map_err(|e| Fail::from(format!("role {name:?}: {e}")).hint("skein role"))
    };
    let (old, new) = (open(from)?, open(name)?);
    let page = json!({
        "skein_role_preview": 1,
        "name": name,
        "adds_permissions": additional_permissions(config, &old, &new),
        "followers": role::followers(config, name, here),
        "pruned": [],
        "user": new.from == From::User,
    });
    write_stdout(&format!("{page}\n"))
        .map(|()| 0)
        .map_err(Fail::from)
}

/// Change settings of a user role. A built-in role is first copied to the user's roles, and a
/// missing one is created from the role named by `like`. Everything is validated before anything is
/// written.
fn set(
    config: &Path,
    name: &str,
    like: Option<&str>,
    changes: &[String],
    here: &Path,
    prune: bool,
    preview: bool,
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
            // If the source role itself inherits, copy its settings, because they can be more
            // restrictive than those of its parent.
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
    let mut parsed_changes = Vec::new();
    for change in changes {
        let (key, value) = change.split_once('=').ok_or_else(|| {
            Fail::from(format!("expected setting=value, not {change:?}")).hint("skein role -h")
        })?;
        parsed_changes.push((key.to_string(), value.to_string()));
    }
    let (text, pruned) =
        apply_batch(config, name, &before, &parsed_changes, prune, here).map_err(Fail::from)?;
    if !preview && text == before && is_own {
        return check(config, name, here);
    }
    role::try_out(config, name, &text, words.clone(), here)?;
    if let Some((other, why)) = role::role_broken_by(config, name, &text, here) {
        return Err(Fail::from(format!(
            "role {other} inherits from {name} and would no longer be usable: {why}"
        ))
        .hint(format!("skein role {other}")));
    }
    if preview {
        let old_role = match role::open(config, name, here) {
            Ok(old) => old,
            Err(_) => role::preview(config, name, &before, words.clone())
                .unwrap_or_else(|_| Role::without_permissions()),
        };
        let new_role = role::preview(config, name, &text, words.clone())
            .map_err(|e| Fail::from(format!("role {name:?}: {e}")))?;
        let adds = additional_permissions(config, &old_role, &new_role);
        let followers = role::followers(config, name, here);
        let is_user = old_role.from == From::User;
        let page = json!({
            "skein_role_preview": 1,
            "name": name,
            "adds_permissions": adds,
            "followers": followers,
            "pruned": pruned,
            "user": is_user,
        });
        return write_stdout(&format!("{page}\n"))
            .map(|()| 0)
            .map_err(Fail::from);
    }
    private_folder(&folder)?;
    if let Some(words) = words.filter(|_| new_words) {
        save(&md, &words, None)?;
    }
    match old {
        Some(old) => super::files::change(&json, &old, Some(text), "change it")?,
        None => save(&json, &text, None)?,
    }
    for note in pruned {
        write_stdout(&format!("pruned: {note}\n")).map_err(Fail::from)?;
    }
    check(config, name, here)
}

/// Apply a batch of `-s` changes to a role's settings text before cross-field validation. Routes
/// are applied first so that dependent settings see the new route list. When `prune` is true,
/// settings that still reference removed routes are cleaned up; otherwise this returns an
/// actionable error.
fn apply_batch(
    config: &Path,
    name: &str,
    text: &str,
    changes: &[(String, String)],
    prune: bool,
    here: &Path,
) -> Result<(String, Vec<String>), String> {
    let parse = |text: &str| -> Result<Value, String> {
        serde_json::from_str(text).map_err(|e| format!("its file can't be read: {e}"))
    };
    let inherited = |own: &Value| -> Value {
        own["like"]
            .as_str()
            .and_then(|like| fs::read_to_string(config.join(format!("roles/{like}.json"))).ok())
            .and_then(|raw| serde_json::from_str(&raw).ok())
            .unwrap_or_default()
    };
    let effective_routes = |own: &Value, there: &Value| -> Vec<String> {
        let routes = own
            .get("routes")
            .filter(|value| !value.is_null())
            .or_else(|| there.get("routes"));
        match routes {
            Some(value) => serde_json::from_value::<Vec<String>>(value.clone()).unwrap_or_default(),
            None => Vec::new(),
        }
    };
    let before = parse(text)?;
    let there_before = inherited(&before);
    let old_routes = effective_routes(&before, &there_before);

    let mut ordered: Vec<(String, String)> = Vec::new();
    for key in ["routes", "default", "preferred_model", "subagents"] {
        for (change_key, value) in changes {
            if change_key == key {
                ordered.push((change_key.clone(), value.clone()));
            }
        }
    }
    for (key, value) in changes {
        if !["routes", "default", "preferred_model", "subagents"].contains(&key.as_str()) {
            ordered.push((key.clone(), value.clone()));
        }
    }
    let mut text = text.to_string();
    for (key, value) in &ordered {
        text = with_setting(config, name, &text, key, value, here)
            .map_err(|e| format!("role {name:?}: {e}"))?;
    }

    let after = parse(&text)?;
    let there_after = inherited(&after);
    let new_routes = effective_routes(&after, &there_after);
    let removed: Vec<String> = old_routes
        .iter()
        .filter(|route| !new_routes.contains(route))
        .cloned()
        .collect();
    let mut dropped_subagents = Vec::new();
    if let Some(list) = after.get("subagents").and_then(Value::as_array) {
        for route in &removed {
            if list
                .iter()
                .any(|entry| entry.as_str() == Some(route.as_str()))
                && !dropped_subagents.contains(route)
            {
                dropped_subagents.push(route.clone());
            }
        }
    }
    let dropped_preferred = after
        .get("preferred_model")
        .and_then(Value::as_str)
        .filter(|preferred| removed.iter().any(|route| route == preferred))
        .map(str::to_string);
    let mut pruned = Vec::new();
    if !dropped_subagents.is_empty() || dropped_preferred.is_some() {
        if !prune {
            let mut fields = Vec::new();
            if !dropped_subagents.is_empty() {
                fields.push("subagents");
            }
            if dropped_preferred.is_some() {
                fields.push("preferred_model");
            }
            let mut details = Vec::new();
            if !dropped_subagents.is_empty() {
                details.push(format!(
                    "subagents still names {}",
                    dropped_subagents
                        .iter()
                        .map(|route| format!("{route:?}"))
                        .collect::<Vec<_>>()
                        .join(", ")
                ));
            }
            if let Some(preferred) = &dropped_preferred {
                details.push(format!("preferred_model still names {preferred:?}"));
            }
            let removed_list = removed
                .iter()
                .map(|route| format!("{route:?}"))
                .collect::<Vec<_>>()
                .join(", ");
            let command = format!(
                "skein role --prune -s routes={} {name}",
                new_routes.join(",")
            );
            return Err(format!(
                "role {name:?}: removing route {} would leave {} referencing it ({}); run: {command}",
                removed_list,
                fields.join(" and "),
                details.join("; ")
            ));
        }
        if !dropped_subagents.is_empty() {
            if let Some(list) = after.get("subagents").and_then(Value::as_array) {
                let remaining: Vec<String> = list
                    .iter()
                    .filter_map(Value::as_str)
                    .filter(|route| !dropped_subagents.iter().any(|dropped| dropped == route))
                    .map(str::to_string)
                    .collect();
                text = super::files::with_value(&text, "subagents", &json!(remaining)).ok_or_else(
                    || format!("{name}.json has a structure that can only be changed in an editor"),
                )?;
                pruned.push(format!(
                    "removed {} from subagents",
                    dropped_subagents
                        .iter()
                        .map(|route| format!("{route:?}"))
                        .collect::<Vec<_>>()
                        .join(", ")
                ));
            }
        }
        if let Some(preferred) = dropped_preferred {
            if after.get("preferred_model").is_some() {
                text = super::files::without_value(&text, "preferred_model").ok_or_else(|| {
                    format!("{name}.json has a structure that can only be changed in an editor")
                })?;
            }
            pruned.push(format!(
                "cleared preferred_model (route {preferred:?} was removed)"
            ));
        }
    }
    Ok((text, pruned))
}

/// The contents of the role's file with one setting changed.
fn with_setting(
    config: &Path,
    name: &str,
    text: &str,
    key: &str,
    value: &str,
    here: &Path,
) -> Result<String, String> {
    let own: Value =
        serde_json::from_str(text).map_err(|e| format!("its file can't be read: {e}"))?;
    if value.is_empty() {
        return without_setting(config, name, text, &own, key);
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
    let configured = super::files::names(&config.join("routes"))
        .into_iter()
        .filter(|n| role::route_file(config, n).is_some())
        .collect::<Vec<_>>();
    let candidates = |primary: Vec<String>| -> Vec<String> {
        let mut all = primary;
        for name in &configured {
            if !all.contains(name) {
                all.push(name.clone());
            }
        }
        all
    };
    let with_suggestion = |candidates: &[String], query: &str, base: String| -> String {
        let filtered: Vec<String> = candidates
            .iter()
            .filter(|candidate| candidate.as_str() != query)
            .cloned()
            .collect();
        match role::suggest_route(&filtered, query) {
            Some(did) => format!("{base}; did you mean {did:?}?"),
            None => base,
        }
    };
    if key == "default" {
        let mut all: Vec<String> = serde_json::from_value(now("routes")).unwrap_or_default();
        if role::route_file(config, value).is_none() {
            let base = format!("{value:?} is not one of its models");
            return Err(with_suggestion(&candidates(all.clone()), value, base));
        }
        match all.iter().position(|route| route == value) {
            Some(at) => {
                let first = all.remove(at);
                all.insert(0, first);
            }
            None => all.insert(0, value.to_string()),
        }
        let structure =
            || format!("{name}.json has a structure that can only be changed in an editor");
        let mut changed =
            super::files::with_value(text, "routes", &json!(all)).ok_or_else(structure)?;
        if there
            .get("preferred_model")
            .and_then(Value::as_str)
            .is_some()
        {
            changed = super::files::with_value(&changed, "preferred_model", &json!(value))
                .ok_or_else(structure)?;
        } else if own.get("preferred_model").is_some() {
            changed =
                super::files::without_value(&changed, "preferred_model").ok_or_else(structure)?;
        }
        return Ok(changed);
    }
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
            let all_candidates = candidates(Vec::new());
            for route in &all {
                if role::route_file(config, route).is_none() {
                    let base = format!("route {route:?} doesn't exist or can't be read");
                    return Err(with_suggestion(&all_candidates, route, base));
                }
            }
            ("routes".into(), json!(all))
        }
        "preferred_model" if value == "default" => ("preferred_model".into(), Value::Null),
        "preferred_model" => {
            let all: Vec<String> = serde_json::from_value(now("routes")).unwrap_or_default();
            if !all.iter().any(|n| n == value) {
                let base = format!("{value:?} is not one of its models");
                return Err(with_suggestion(&candidates(all), value, base));
            }
            ("preferred_model".into(), json!(value))
        }
        "effort" if value == "default" => ("effort".into(), Value::Null),
        "effort" if EFFORTS.contains(&value) => ("effort".into(), json!(value)),
        "effort" => return Err(format!("effort must be default, {}, not {value:?}", EFFORTS.join(", "))),
        "delegation" if value == "default" => ("delegation".into(), Value::Null),
        "delegation" => {
            let style = DelegationStyle::parse(value)?;
            ("delegation".into(), json!(style.as_str()))
        }
        "subagents" => {
            let effective: Vec<String> = serde_json::from_value(now("routes")).unwrap_or_default();
            let new = match value {
                "auto" => Value::Null,
                "none" => json!([]),
                _ => {
                    let selected = list(value);
                    let all_candidates = candidates(effective.clone());
                    for route in &selected {
                        if !effective.iter().any(|allowed| allowed == route) {
                            let base = format!(
                                "{route:?} is not one of its routes; allowed routes: {}",
                                effective.join(", ")
                            );
                            return Err(with_suggestion(&all_candidates, route, base));
                        }
                    }
                    json!(selected)
                }
            };
            ("subagents".into(), new)
        }
        "delegate_roles" => (
            "delegate_roles".into(),
            if value == "none" {
                json!([])
            } else {
                json!(list(value))
            },
        ),
        "auto_delegate" => ("auto_delegate".into(), json!(on()?)),
        "allow_project_roles" => (
            "allow_project_roles".into(),
            if value == "none" {
                json!([])
            } else {
                let mut scoped = Vec::new();
                for raw in list(value) {
                    let entry = if raw.contains(':') {
                        let (dir, role_name) = role::parse_project_role_opt_in(&raw)?;
                        role::format_project_role_opt_in(Path::new(dir), role_name)?
                    } else {
                        let root = role::project_root(here).ok_or_else(|| {
                            format!(
                                "allow_project_roles={raw:?} requires a project directory with .skein/roles (run inside the project or pass /absolute/project/dir:{raw})"
                            )
                        })?;
                        role::format_project_role_opt_in(&root, &raw)?
                    };
                    if !scoped.contains(&entry) {
                        scoped.push(entry);
                    }
                }
                json!(scoped)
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
        "tool_guidance" => ("tool_guidance".into(), json!(on()?)),
        "search" if value == "off" => ("search".into(), Value::Null),
        "search" => ("search".into(), json!(value)),
        "minutes" => part("limits", "max_wall_seconds", json!(count()?.saturating_mul(60))),
        "requests" => part("limits", "max_requests", json!(count()?)),
        "commands" => part("limits", "max_tool_calls", json!(count()?)),
        "concurrency" => part("limits", "max_subagent_concurrency", json!(count()?)),
        "warn" => part("stop", "warn_usd", json!(value)),
        "stop" => part("stop", "stop_usd", json!(value)),
        "about" => ("about".into(), json!(value)),
        _ => {
            return Err(format!(
                "unknown setting {key:?}; valid settings are files, web, clarify, mcp, tools, tool_guidance, search, routes, default, preferred_model, effort, delegation, subagents, delegate_roles, auto_delegate, allow_project_roles, minutes, \
                 requests, commands, concurrency, warn, stop and about"
            ))
        }
    };
    super::files::with_value(text, &field, &new).ok_or(format!(
        "{name}.json has a structure that can only be changed in an editor"
    ))
}

/// The contents of the role's file with one setting reset to the value of the built-in role with
/// this name, or removed, so that the inherited or default value applies.
fn without_setting(
    config: &Path,
    name: &str,
    text: &str,
    own: &Value,
    key: &str,
) -> Result<String, String> {
    if key == "default" {
        let structure =
            || format!("{name}.json has a structure that can only be changed in an editor");
        let mut changed = text.to_string();
        if own.get("preferred_model").is_some() {
            changed =
                super::files::without_value(&changed, "preferred_model").ok_or_else(structure)?;
        }
        let own_routes: Option<Vec<String>> =
            own.get("routes").and_then(Value::as_array).map(|all| {
                all.iter()
                    .filter_map(Value::as_str)
                    .map(str::to_string)
                    .collect()
            });
        let like = own["like"].as_str();
        let (base_routes, base_default) = if let Some(like) = like {
            let there: Value = fs::read_to_string(config.join(format!("roles/{like}.json")))
                .ok()
                .and_then(|raw| serde_json::from_str(&raw).ok())
                .unwrap_or_default();
            let routes: Vec<String> = there["routes"]
                .as_array()
                .map(|all| {
                    all.iter()
                        .filter_map(Value::as_str)
                        .map(str::to_string)
                        .collect()
                })
                .unwrap_or_default();
            let default = there["preferred_model"]
                .as_str()
                .map(str::to_string)
                .or_else(|| routes.first().cloned());
            (Some(routes), default)
        } else {
            let base: Value = role::base(name)
                .and_then(|raw| serde_json::from_str(raw).ok())
                .unwrap_or_default();
            let routes: Option<Vec<String>> = base["routes"].as_array().map(|all| {
                all.iter()
                    .filter_map(Value::as_str)
                    .map(str::to_string)
                    .collect()
            });
            let default = base["preferred_model"]
                .as_str()
                .map(str::to_string)
                .or_else(|| routes.as_ref().and_then(|routes| routes.first().cloned()));
            (routes, default)
        };
        if let Some(current) = own_routes {
            if let Some(base_routes) = &base_routes {
                let same_set = current.len() == base_routes.len()
                    && base_routes.iter().all(|route| current.contains(route));
                if same_set && like.is_some() {
                    changed =
                        super::files::without_value(&changed, "routes").ok_or_else(structure)?;
                } else if same_set {
                    changed = super::files::with_value(&changed, "routes", &json!(base_routes))
                        .ok_or_else(structure)?;
                } else if let Some(default) = base_default {
                    if let Some(at) = current.iter().position(|route| route == &default) {
                        if at > 0 {
                            let mut reordered = current;
                            let first = reordered.remove(at);
                            reordered.insert(0, first);
                            changed =
                                super::files::with_value(&changed, "routes", &json!(reordered))
                                    .ok_or_else(structure)?;
                        }
                    }
                }
            }
        }
        return Ok(changed);
    }
    let (field, part) = match key {
        "files" => ("view", None),
        "minutes" => ("limits", Some("max_wall_seconds")),
        "requests" => ("limits", Some("max_requests")),
        "commands" => ("limits", Some("max_tool_calls")),
        "concurrency" => ("limits", Some("max_subagent_concurrency")),
        "warn" => ("stop", Some("warn_usd")),
        "stop" => ("stop", Some("stop_usd")),
        "web"
        | "clarify"
        | "mcp"
        | "tools"
        | "tool_guidance"
        | "search"
        | "routes"
        | "preferred_model"
        | "effort"
        | "delegation"
        | "subagents"
        | "delegate_roles"
        | "auto_delegate"
        | "allow_project_roles"
        | "about" => (key, None),
        _ => return Err(format!("unknown setting {key:?}")),
    };
    if key == "routes" && !own["like"].is_string() {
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

/// The settings text of a role before any change: its built-in definition, or a settings file that
/// only inherits.
fn initial_settings(name: &str) -> String {
    role::base(name).map_or_else(|| inheriting_settings(PLAIN), str::to_string)
}

/// The template for a new role.
const BLANK: &str = "# A short description of the role\n\nThe prompt for the model.\n";

/// Open a user role in the editor. A role that is not the user's own yet is first created, from the
/// role with that name if there is one, or from the template.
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

/// Edit the settings file of a user role. It is created if there is none, with the settings that
/// the role already has.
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

/// Edit a copy of a settings file. The file itself is replaced only if the copy is valid and the
/// user has confirmed any additional permissions. Otherwise, the copy is kept and opened again the
/// next time. `template`: the initial text, if the file does not exist yet.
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
    // If the previous permissions cannot be determined, list all new ones.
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

/// The error for a project role, which can only be changed in the project's own files.
fn project_role(name: &str) -> Fail {
    Fail::from(format!(
        "role {name} is defined by this project and can only be changed in its files"
    ))
    .hint(format!("skein role -r {PLAIN} NAME"))
}

/// `-r` selects the role that a new role inherits from. For an existing one, the inherited role is
/// defined in its file.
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

/// Open a file in the user's editor, found in the same way as Git. The editor command can contain
/// options, so a shell runs it. For GUI editors such as `bbedit` or `code`, wait flags are appended
/// automatically unless already set.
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
