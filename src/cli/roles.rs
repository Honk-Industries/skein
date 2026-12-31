//! `skein role`: list roles, show what a role can do before it is used, and create or change roles.

use super::args::Arguments;
use super::error::Fail;
use super::files::{private_folder, save};
use super::output::{self, single_line, write_stderr, write_stdout};
use super::paths::{home, state_folder};
use super::prompt::ask_to_confirm;
use super::routes::route_problem;
use super::threads::is_interactive;
use serde_json::{json, Value};
use skein::config::{DelegationStyle, EFFORTS};
use skein::events::plain;
use skein::role::{self, check_name, check_prompt_name, reach, short, From, Role, PLAIN};
use skein::terms::Route;
use skein_shared::text::{display_width, pad_right, truncate_width};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

/// Run `skein role`: list the roles, show one role in detail, or change one.
pub fn roles(g: &Arguments) -> Result<i32, Fail> {
    let config = home()?.join(".config/skein");
    let here = std::env::current_dir().map_err(|e| format!("current directory: {e}"))?;
    let changes = g.values_of("-s");
    let preview = g.has_flag("--preview");
    if g.has_flag("-e") && (!changes.is_empty() || preview) {
        return Err(Fail::from("-e can't be combined with -s or --preview").hint("skein role -h"));
    }
    if let Some(from) = g.value("--from") {
        let others = g.has_flag("-e") || g.value("-r").is_some() || !changes.is_empty();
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
        !changes.is_empty() || g.value("-r").is_some() || preview,
    ) {
        return set(
            &config,
            name,
            g.value("-r"),
            changes,
            &here,
            preview,
            g.has_flag("--accept-permissions"),
        );
    }
    if g.has_flag("-e") || g.value("-r").is_some() || !changes.is_empty() || preview {
        return Err(
            Fail::from("-e, -r, -s and --preview require the name of a role").hint("skein role -h"),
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
            let page = json!({"skein_role": 4, "name": name, "facts": facts, "prompt": prompt, "file": first,
                "inherits": null, "prompt_source": prompt_source(&role),
                "settings": settings(&config, name, &role, &here), "followers": [], "user": role.from == From::User, "project": role.from == From::Project});
            return write_stdout(&format!("{page}\n"))
                .map(|()| 0)
                .map_err(Fail::from);
        }
        let label_w = rows
            .iter()
            .map(|(what, _)| display_width(what))
            .max()
            .unwrap_or(9)
            .max(9);
        for (what, is) in rows {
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
                "files": ok.map(files_of),
                "web": ok.is_some_and(Role::subagents_can_go_online),
                "search": ok.is_some_and(|r| r.search.is_some()),
            });
            if let Some(r) = ok {
                let obj = row.as_object_mut().expect("role row is an object");
                obj.insert("source".into(), json!(r.source_label()));
                obj.insert(
                    "delegation".into(),
                    json!(r.effective_delegation(name).as_str()),
                );
                obj.insert("mcp".into(), json!(r.mcp));
                if let Some(model) = &r.model {
                    obj.insert("model".into(), json!(model));
                }
                if !r.prompts.is_empty() {
                    obj.insert("prompts".into(), json!(r.prompts));
                }
            }
            row
        };
        let rows: Vec<Value> = all.iter().map(one).collect();
        let ignored = role::ignored_project_files(&here);
        let doc = if ignored.is_empty() {
            json!({"skein_role": 2, "roles": rows})
        } else {
            json!({"skein_role": 2, "roles": rows, "ignored_project_files": ignored})
        };
        return write_stdout(&format!("{doc}\n"))
            .map(|()| 0)
            .map_err(Fail::from);
    }
    for ignored in role::ignored_project_files(&here) {
        write_stderr(&format!(
            "ignored project role file {ignored}: only .md files are offered as prompts\n"
        ));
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
                let mut parts = vec![access];
                if let Some(model) = &r.model {
                    parts.push(model.clone());
                }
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

/// The effective properties of a new thread in this role and directory.
fn facts(config: &Path, name: &str, role: &Role, here: &Path) -> Vec<(&'static str, String)> {
    let mut out = Vec::new();
    let mut errors = Vec::new();
    if let Some(about) = &role.about {
        out.push((
            "for",
            if role.from == From::Project {
                quoted(about)
            } else {
                about.clone()
            },
        ));
    }
    let files = role
        .files
        .iter()
        .map(|f| short(f))
        .collect::<Vec<_>>()
        .join(", ");
    let source_desc = if role.files.is_empty() {
        role.source_label().to_string()
    } else {
        format!("{} ({files})", role.source_label())
    };
    out.push(("source", source_desc));
    let no_files_here = role.no_local_files_here(here);
    let blocked_here = role.blocked_reason(config, here);
    let files_fact = |fallback: String| -> String {
        if let Some(what) = &no_files_here {
            what.clone()
        } else if let Some(why) = &blocked_here {
            format!("blocked here ({why})")
        } else {
            fallback
        }
    };
    let default_route = role::effective_route(config, role);
    let model = default_route.as_deref().unwrap_or("choose with -m");
    let mut route_words = model.to_string();
    if let Some(route_name) = default_route.as_deref() {
        if let Some(route) = role::route_file(config, route_name) {
            if let role::RouteReadiness::NotReady(reason) =
                role::check_route_readiness(config, &route)
            {
                let routes_dir = config.join("routes");
                let problem = route_problem(&routes_dir, route_name, reason);
                let reason = plain(&problem).to_string();
                route_words = format!("not usable: {reason}");
            } else {
                route_words = output::route(&Route::of(route_name.to_string(), &route));
            }
        } else {
            route_words = "not usable: route file can't be read".into();
        }
    }
    out.push(("model", route_words));
    let (view, limits, stop, _) = role.parts();
    match view {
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
                    "{blocked}no network access, timeout {} s, {} bytes output",
                    v.timeout_seconds, v.max_output_bytes
                ),
            ));
        }
        None => out.push(("files", files_fact("no file access, no commands".into()))),
    }
    if let Some(effort) = &role.effort {
        out.push(("effort", format!("{effort}, if the model supports it")));
    }
    let mut turn = format!("ends after {} requests", limits.max_requests);
    if view.is_some() {
        turn += &format!(", {} commands", limits.max_tool_calls);
    }
    out.push((
        "a turn",
        format!("{turn} or {} seconds", limits.max_wall_seconds),
    ));
    let models = role::effective_route(config, role)
        .map(|own| role.subagent_models(&own))
        .unwrap_or_default();
    if role.can_start_subagents() {
        out.push((
            "subagents",
            match models.is_empty() || limits.max_subagent_requests == 0 {
                true => "none".into(),
                false => format!(
                    "on {}, {} requests per turn in total, max concurrency {}",
                    models.join(", "),
                    limits.max_subagent_requests,
                    limits.max_subagent_concurrency
                ),
            },
        ));
        if !role.prompts.is_empty() {
            out.push(("prompts", role.prompts.join(", ")));
        }
    }
    out.push((
        "delegation",
        format!("style: {}", role.effective_delegation(name).as_str()),
    ));
    out.push((
        "the web",
        match role.web {
            true => "subagents can read public pages, starting from addresses in your messages, and have no access to your files".into(),
            false => "no access".into(),
        },
    ));
    out.push((
        "search",
        match &role.search {
            Some(name) => match role::search_file(config, name) {
                Ok(s) => {
                    let mut text = format!(
                        "subagents can search with {}, up to {} per turn in total. The service receives their queries, which are based on your messages and public information; it {}. Price: ${} per search according to your settings of {}; the service doesn't report one",
                        s.recipient(),
                        skein::spend::searches(limits.max_searches),
                        s.retention(),
                        s.price_usd,
                        s.checked_on
                    );
                    if let Err(e) = skein::search::check_credential_file(&s) {
                        text += &format!(" · not ready: {e}");
                        errors.push(e);
                    }
                    text
                }
                Err(e) => {
                    errors.push(e.clone());
                    format!("not ready: {e}")
                }
            },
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
    if role::effective_route(config, role)
        .and_then(|n| role::route_file(config, &n))
        .is_some_and(|r| r.spends_money())
        || role.search.is_some()
    {
        out.push((
            "money",
            format!(
                "a thread warns at ${} and stops at ${}, based on an estimate",
                stop.warn_usd, stop.stop_usd
            ),
        ));
    }
    if !errors.is_empty() {
        out.push(("errors", errors.join("; ")));
    }
    out
}

fn prompt_source(role: &Role) -> &'static str {
    if role.from == From::Project {
        "project"
    } else if role
        .files
        .iter()
        .any(|f| f.extension().is_some_and(|e| e == "md"))
    {
        "user"
    } else if role.from == From::Skein {
        "built-in"
    } else if role.own_prompt.is_some() {
        "user"
    } else {
        "built-in"
    }
}

fn quoted(words: &str) -> String {
    format!("“{}”", single_line(words).replace(['“', '”'], "'"))
}

fn purpose(r: &Role) -> Option<String> {
    r.about.clone().or_else(|| {
        r.system_prompt.as_deref().map(|p| {
            p.trim()
                .split_inclusive(['.', '\n'])
                .next()
                .unwrap_or("")
                .trim()
                .to_string()
        })
    })
}

fn files_of(r: &Role) -> &'static str {
    match r.parts().0 {
        None => "none",
        Some(v) if v.write.is_empty() => "read",
        Some(_) => "change",
    }
}

fn brief_reach(r: &Role) -> String {
    let files = match files_of(r) {
        "none" => "no files",
        "read" => "reads files",
        _ => "changes files",
    };
    let out = if r.subagents_can_go_online() {
        ", the web"
    } else {
        ""
    };
    format!("{files}{out}")
}

fn services(config: &Path) -> Vec<String> {
    super::files::names(&config.join("search"))
}

/// The settings that can be changed without an editor, in display order.
fn setting_rows(config: &Path, name: &str, role: &Role, cwd: &Path) -> Vec<Value> {
    let (view, limits, stop, subagents) = role.parts();
    let mut out = Vec::new();
    let mut row = |group: &str,
                   key: &str,
                   label: &str,
                   about: &str,
                   is: String,
                   all: Vec<(String, String, bool)>| {
        let route_setting = matches!(key, "model" | "subagents");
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
        let many = ["subagents", "prompts", "also_read", "mcp", "tools"].contains(&key);
        out.push(
            json!({"group": group, "key": key, "label": label, "about": about, "is": single_line(&is), "choices": all, "many": many}),
        );
    };
    let to_text = |value: &str| value.to_string();
    let here = |all: &[String]| all.iter().any(|f| f == ".");
    let writes = view.is_some_and(|v| !v.write.is_empty());
    row(
        "Access",
        "files",
        "Local files",
        "What commands can do in the directory in which a thread is started. Whatever a command reads is sent to the model's provider.",
        role.no_local_files_here(cwd).unwrap_or_else(|| role.reach()),
        vec![
            (to_text("none"), to_text("no file access, no commands"), view.is_none()),
            (
                to_text("read"),
                to_text("commands can read this directory, but not change it"),
                view.is_some() && !writes,
            ),
            (
                to_text("edit"),
                to_text("commands can also change files in this directory. Each turn can be undone"),
                view.is_some_and(|v| here(&v.write)),
            ),
        ],
    );
    let also_read: Vec<String> = view
        .map(|v| {
            v.read
                .iter()
                .filter(|p| p.as_str() != ".")
                .cloned()
                .collect()
        })
        .unwrap_or_default();
    if !also_read.is_empty() {
        row(
            "Access",
            "also_read",
            "Also read",
            "Additional directories that commands may read.",
            also_read.join(", "),
            also_read
                .iter()
                .map(|p| (p.clone(), short(Path::new(p)), true))
                .collect(),
        );
    }
    let yes = "subagents can read public pages, without access to your files";
    row(
        "Access",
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
            "Access",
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
            "Access",
            "search",
            "Web search",
            "The service with which subagents can search the web. It receives their queries.",
            is,
            all,
        );
    }
    row(
        "Access",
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
            "Access",
            "mcp",
            "MCP servers",
            "External local MCP servers this role may call. Adding a server grants its tools and requires confirmation.",
            is,
            choices,
        );
    }
    let custom_tools = skein::tools::list_custom_tools(config).unwrap_or_default();
    if !custom_tools.is_empty() || !role.tools.is_empty() {
        let mut names = custom_tools;
        for authorized in &role.tools {
            if !names.contains(authorized) {
                names.push(authorized.clone());
            }
        }
        let mut choices = vec![(
            to_text("none"),
            to_text("no custom executable tools"),
            role.tools.is_empty(),
        )];
        for tool in names {
            let description = match skein::tools::load_custom_tool(config, &tool) {
                Ok(cfg) => {
                    let status = if cfg.approved {
                        "approved"
                    } else {
                        "unapproved"
                    };
                    format!("{status} · {}", single_line(&cfg.description))
                }
                Err(e) => format!("not usable: {}", single_line(plain(&e))),
            };
            let on = role.tools.contains(&tool);
            choices.push((tool, description, on));
        }
        let is = if role.tools.is_empty() {
            to_text("none")
        } else {
            role.tools.join(", ")
        };
        row(
            "Access",
            "tools",
            "Custom tools",
            "Custom executable tools this role may run. Adding a tool grants its actions and requires confirmation.",
            is,
            choices,
        );
    }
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
    let all = role::route_names(config);
    let default_route = role::effective_route(config, role);
    row(
        "Model",
        "model",
        "Default model",
        "The model of a new thread in this role, unless you choose another with /model.",
        default_route.clone().unwrap_or_default(),
        all.iter()
            .map(|n| {
                (
                    n.clone(),
                    words(n),
                    default_route.as_deref() == Some(n.as_str()),
                )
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
        "Model",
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
    let delegation = role.effective_delegation(name);
    let delegation_is = match role.delegation {
        Some(_) => delegation.as_str().to_string(),
        None => format!("{} (default)", delegation.as_str()),
    };
    row(
        "Subagents",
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
        let auto = "the thread's own model only";
        let mut all = vec![
            (to_text("auto"), to_text(auto), subagents.is_none()),
            (
                to_text("none"),
                to_text("the model can't start subagents"),
                subagents.is_some_and(<[String]>::is_empty),
            ),
        ];
        all.extend(role::route_names(config).into_iter().map(|n| {
            let on = subagents.is_some_and(|all| all.contains(&n));
            (n.clone(), words(&n), on)
        }));
        let is = match subagents {
            None => to_text("auto"),
            Some([]) => to_text("none"),
            Some(some) => format!("only {}", some.join(", ")),
        };
        row(
            "Subagents",
            "subagents",
            "Worker models",
            "The models that subagents can use. An absent list allows only the thread's own model.",
            is,
            all,
        );
        let mut prompt_choices: Vec<(String, String, bool)> = role::all(config, cwd)
            .into_iter()
            .filter_map(|p| {
                let prompt = role::prompt(config, &p, cwd)
                    .or_else(|_| role::prompt(config, &format!("project:{p}"), cwd))
                    .ok()?;
                let name = prompt.name.clone();
                let desc = prompt
                    .about
                    .or_else(|| {
                        prompt
                            .text
                            .lines()
                            .find(|l| !l.trim().is_empty() && !l.starts_with('#'))
                            .map(|l| l.trim().to_string())
                    })
                    .unwrap_or_default();
                Some((name.clone(), desc, role.prompts.contains(&name)))
            })
            .collect();
        prompt_choices.sort_by(|a, b| a.0.cmp(&b.0));
        if prompt_choices.is_empty() {
            prompt_choices.push((
                to_text("none"),
                to_text("no prompts are available"),
                role.prompts.is_empty(),
            ));
        }
        let is = if role.prompts.is_empty() {
            to_text("none")
        } else {
            role.prompts.join(", ")
        };
        row(
            "Subagents",
            "prompts",
            "Specialist prompts",
            "Prompts the lead model may choose for subagents. They supply only a prompt and an effort; access and limits come from the lead.",
            is,
            prompt_choices,
        );
    }
    let numbers = |of: &[u64], now: u64, unit: &str| -> Vec<(String, String, bool)> {
        let mut of = of.to_vec();
        of.push(now);
        of.sort_unstable();
        of.dedup();
        of.into_iter()
            .map(|n| (n.to_string(), format!("{n} {unit}"), n == now))
            .collect()
    };
    let mut turn = |key: &str, label: &str, now: u64, of: &[u64], unit: &str| {
        row(
            "Limits",
            key,
            label,
            "A turn ends when it reaches this limit. /retry continues it. You can type any other number.",
            format!("{now} {unit}"),
            numbers(of, now, unit),
        );
    };
    turn(
        "seconds",
        "Time limit",
        limits.max_wall_seconds,
        &[300, 600, 1800, 3600, 7200, 28800],
        "seconds",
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
        turn(
            "command_seconds",
            "Command time limit",
            view.map_or(60, |v| v.timeout_seconds),
            &[30, 60, 120, 300, 600],
            "seconds",
        );
        turn(
            "output_bytes",
            "Command output limit",
            view.map_or(16_384, |v| v.max_output_bytes) as u64,
            &[4096, 16_384, 65_536, 262_144],
            "bytes",
        );
    }
    if role.can_start_subagents() {
        turn(
            "subagent_requests",
            "Subagent request limit",
            limits.max_subagent_requests.into(),
            &[20, 50, 100, 200, 500],
            "requests",
        );
        turn(
            "searches",
            "Search limit",
            limits.max_searches.into(),
            &[0, 10, 20, 40, 100],
            "searches",
        );
        turn(
            "concurrency",
            "Subagent concurrency",
            limits.max_subagent_concurrency.into(),
            &[1, 2, 4, 8],
            "concurrent",
        );
    }
    if role::effective_route(config, role)
        .and_then(|n| role::route_file(config, &n))
        .is_some_and(|r| r.spends_money())
        || role.search.is_some()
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
        let group = "Limits";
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
        "Model" => 0,
        "Subagents" => 1,
        "Access" => 2,
        "Limits" => 3,
        _ => 4,
    };
    let key_order = |group: &str, key: &str| match (group, key) {
        ("Model", "model") => 0,
        ("Model", "effort") => 1,
        ("Subagents", "delegation") => 0,
        ("Subagents", "subagents") => 1,
        ("Subagents", "prompts") => 2,
        ("Access", "files") => 0,
        ("Access", "also_read") => 1,
        ("Access", "web") => 2,
        ("Access", "search") => 3,
        ("Access", "clarify") => 4,
        ("Access", "mcp") => 5,
        ("Access", "tools") => 6,
        ("Limits", "seconds") => 0,
        ("Limits", "requests") => 1,
        ("Limits", "commands") => 2,
        ("Limits", "command_seconds") => 3,
        ("Limits", "output_bytes") => 4,
        ("Limits", "subagent_requests") => 5,
        ("Limits", "searches") => 6,
        ("Limits", "concurrency") => 7,
        ("Limits", "warn") => 8,
        ("Limits", "stop") => 9,
        _ => 10,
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
    let own = fs::read_to_string(config.join(format!("roles/{name}.json")))
        .unwrap_or_else(|_| initial_settings(name));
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
        let then = |value: &str| -> Result<Role, String> {
            let changed = with_setting(config, name, &own, &key, value, here)?;
            role::preview(config, name, &changed, None)
        };
        let adds = |then: Result<Role, String>| -> (Value, bool) {
            match then {
                Ok(then) => match additional_permissions(config, role, &then) {
                    Ok(gains) if gains.is_empty() => (Value::Null, true),
                    Ok(gains) => (json!(single_line(&gains.join("; "))), true),
                    Err(e) => (
                        json!(format!("cannot determine: {}", single_line(&e))),
                        false,
                    ),
                },
                Err(e) => (
                    json!(format!("cannot determine: {}", single_line(&e))),
                    false,
                ),
            }
        };
        for choice in row["choices"].as_array_mut().into_iter().flatten() {
            let value = choice["value"].as_str().unwrap_or("").to_string();
            let sets = if many {
                toggled(&key, &on, &value)
            } else {
                Some(value.clone())
            };
            let (adds_permissions, valid) = match &sets {
                Some(_) if !many && choice["on"] == true => (Value::Null, true),
                Some(sets) => adds(then(sets)),
                None => (Value::Null, true),
            };
            choice["adds_permissions"] = adds_permissions;
            if !valid {
                choice["sets"] = Value::Null;
            } else {
                choice["sets"] = json!(sets);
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
                let (adds_permissions, _) = adds(Ok(then));
                json!({"is": is, "adds_permissions": adds_permissions})
            }
            None => Value::Null,
        };
    }
    out
}

fn toggled(key: &str, on: &[String], value: &str) -> Option<String> {
    let alone = |v: &str| {
        (key == "subagents" && ["auto", "none"].contains(&v))
            || (["prompts", "also_read", "mcp", "tools"].contains(&key) && v == "none")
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
        None => all.push(value),
    }
    match (all.is_empty(), key) {
        (false, _) => Some(all.join(",")),
        (true, "subagents") => Some("none".into()),
        (true, "prompts" | "also_read" | "mcp" | "tools") => Some("none".into()),
        (true, _) => None,
    }
}

/// Describe what `new` allows that `old` does not: file access, recipients of data and spending.
fn access_increases(config: &Path, old: &Role, new: &Role) -> Result<Vec<String>, String> {
    let here = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("/"));
    let was = old.access(config, &here)?;
    let is = new.access(config, &here)?;
    Ok(is.diff_in(&was, Some(&here)))
}

/// Like `access_increases`, and also names a default model change that makes new threads spend
/// money or send to another recipient. Applying a role to an existing thread keeps its model, so
/// only changes to a saved role use this comparison.
fn additional_permissions(config: &Path, old: &Role, new: &Role) -> Result<Vec<String>, String> {
    let mut gains = access_increases(config, old, new)?;
    let route = |role: &Role| {
        let name = role::effective_route(config, role)?;
        let cfg = role::route_file(config, &name)?;
        let route = Route::of(name, &cfg);
        Some((route, cfg.spends_money()))
    };
    let was = route(old);
    let now = route(new);
    if let Some((now, metered)) = now {
        let was_metered = was.as_ref().is_some_and(|(_, m)| *m);
        let was_provider = was.as_ref().map(|(r, _)| r.provider());
        if metered && !was_metered {
            gains.push(format!("new threads use metered route {:?}", now.name));
        }
        let now_provider = now.provider();
        if was_provider.as_deref() != Some(now_provider.as_str()) {
            gains.push(format!("new threads send to {now_provider}"));
        }
    }
    Ok(gains)
}

fn preview_switch(config: &Path, from: &str, name: &str, here: &Path) -> Result<i32, Fail> {
    let open = |name: &str| {
        role::open(config, name, here)
            .map_err(|e| Fail::from(format!("role {name:?}: {e}")).hint("skein role"))
    };
    let (old, new) = (open(from)?, open(name)?);
    let adds = access_increases(config, &old, &new).map_err(Fail::from)?;
    let page = json!({
        "skein_role_preview": 2,
        "name": name,
        "adds_permissions": adds,
        "followers": [],
        "pruned": [],
        "user": new.from == From::User,
    });
    write_stdout(&format!("{page}\n"))
        .map(|()| 0)
        .map_err(Fail::from)
}

/// Validate copied settings completely before writing any file.
fn validate_copied_role(config: &Path, name: &str, text: &str, here: &Path) -> Result<(), Fail> {
    skein::config::validate_no_duplicate_json_keys(text)
        .map_err(|e| Fail::from(format!("source role settings: {e}")))?;
    serde_json::from_str::<Value>(text)
        .map_err(|e| Fail::from(format!("source role settings: {e}")))?;
    role::try_out(config, name, text, None, here)
        .map_err(|e| Fail::from(format!("source role settings: {e}")))
}

/// The settings text of an existing user role, copied for a new role with `-r`.
fn copied_source(config: &Path, from: &str) -> Result<String, Fail> {
    check_name("role", from)?;
    let file = config.join("roles").join(format!("{from}.json"));
    if !file.is_file() {
        if !config.join("roles").join(format!("{PLAIN}.json")).exists() {
            return Err(Fail::from("there are no roles yet to copy").hint("skein config"));
        }
        return Err(Fail::from(format!("{from:?} is not one of your roles")).hint("skein role"));
    }
    fs::read_to_string(&file).map_err(|e| Fail::from(format!("{}: {e}", short(&file))))
}

/// Change settings of a user role. Everything is validated before anything is written.
fn set(
    config: &Path,
    name: &str,
    from: Option<&str>,
    changes: &[String],
    here: &Path,
    preview: bool,
    accept_permissions: bool,
) -> Result<i32, Fail> {
    check_name("role", name)?;
    let folder = config.join("roles");
    let (json, md) = (
        folder.join(format!("{name}.json")),
        folder.join(format!("{name}.md")),
    );
    let old = fs::read_to_string(&json).ok();
    let words = fs::read_to_string(&md).ok();
    let is_own = old.is_some() || words.is_some();
    if is_own && from.is_some() {
        return Err(Fail::from(format!(
            "role {name} already exists; choose another name"
        )));
    }
    let is_there = role::open(config, name, here).map(|r| r.from);
    if !is_own && matches!(is_there, Ok(From::Project)) {
        return Err(Fail::from(format!(
            "role {name} is defined by this project and can only be changed in its files"
        ))
        .hint(format!("skein role -r {PLAIN} NAME")));
    }
    let before = match (old.clone(), from) {
        (Some(old), _) => old,
        (None, Some(source)) => {
            let text = copied_source(config, source)?;
            validate_copied_role(config, name, &text, here)?;
            text
        }
        (None, None) => initial_settings(name),
    };
    let mut text = before.clone();
    for change in changes {
        let (key, value) = change.split_once('=').ok_or_else(|| {
            Fail::from(format!("expected setting=value, not {change:?}")).hint("skein role -h")
        })?;
        text = with_setting(config, name, &text, key, value, here)
            .map_err(|e| Fail::from(format!("role {name:?}: {e}")))?;
    }
    role::try_out(config, name, &text, words.clone(), here)?;
    if preview {
        let old_role = match role::open(config, name, here) {
            Ok(old) => old,
            Err(_) => role::preview(config, name, &before, words.clone())
                .or_else(|_| role::preview(config, PLAIN, "{}", None))
                .unwrap_or_else(|_| Role::without_permissions()),
        };
        let new_role = role::preview(config, name, &text, words.clone())
            .map_err(|e| Fail::from(format!("role {name:?}: {e}")))?;
        let adds = additional_permissions(config, &old_role, &new_role).map_err(Fail::from)?;
        let page = json!({
            "skein_role_preview": 2,
            "name": name,
            "adds_permissions": adds,
            "followers": [],
            "pruned": [],
            "user": old_role.from == From::User,
        });
        return write_stdout(&format!("{page}\n"))
            .map(|()| 0)
            .map_err(Fail::from);
    }
    if text == before && is_own {
        return check(config, name, here);
    }
    let old_role = match role::open(config, name, here) {
        Ok(old) => old,
        Err(_) => role::preview(config, name, &before, words.clone())
            .or_else(|_| role::preview(config, PLAIN, "{}", None))
            .unwrap_or_else(|_| Role::without_permissions()),
    };
    let new_role = role::preview(config, name, &text, words.clone())
        .map_err(|e| Fail::from(format!("role {name:?}: {e}")))?;
    let gains = additional_permissions(config, &old_role, &new_role).map_err(Fail::from)?;
    if !gains.is_empty() && !accept_permissions {
        let gains = single_line(&gains.join("; "));
        let what = format!("Role {name} gets additional permissions: {gains}.");
        if !is_interactive() {
            write_stderr(&what);
            return Err(Fail::from(
                "additional permissions have to be confirmed in a terminal",
            ));
        }
        if !ask_to_confirm(&format!("{what}\nApply them?"))? {
            return Err(Fail::from(
                "not changed: you did not confirm the permissions",
            ));
        }
    }
    private_folder(&folder)?;
    match old {
        Some(old) => super::files::change(&json, &old, Some(text), "change it")?,
        None => save(&json, &text, None)?,
    }
    check(config, name, here)
}

fn with_setting(
    config: &Path,
    name: &str,
    text: &str,
    key: &str,
    value: &str,
    here: &Path,
) -> Result<String, String> {
    skein::config::validate_no_duplicate_json_keys(text)
        .map_err(|e| format!("its file can't be read: {e}"))?;
    let mut value_json: Value =
        serde_json::from_str(text).map_err(|e| format!("its file can't be read: {e}"))?;
    let object = value_json
        .as_object_mut()
        .ok_or_else(|| "its file must contain a JSON object".to_string())?;
    let set = |object: &mut serde_json::Map<String, Value>, key: &str, v: Value| {
        object.insert(key.to_string(), v);
    };
    let remove = |object: &mut serde_json::Map<String, Value>, key: &str| {
        object.remove(key);
    };
    let on = |v: &str| match v {
        "on" | "true" | "yes" => Ok(true),
        "off" | "false" | "no" => Ok(false),
        _ => Err(format!("expected on or off, not {v:?}")),
    };
    let list = |v: &str| -> Vec<String> {
        v.split(',')
            .map(str::trim)
            .filter(|p| !p.is_empty())
            .map(str::to_string)
            .collect()
    };
    let number = |v: &str| -> Result<u64, String> {
        v.parse::<u64>()
            .map_err(|_| format!("expected a whole number, not {v:?}"))
    };
    fn limits_mut(
        object: &mut serde_json::Map<String, Value>,
    ) -> &mut serde_json::Map<String, Value> {
        if !object.get("limits").is_some_and(Value::is_object) {
            object.insert("limits".into(), json!({}));
        }
        object["limits"]
            .as_object_mut()
            .expect("limits is an object")
    }
    match key {
        "model" | "default" => {
            if value.is_empty() || value == "default" {
                remove(object, "model");
            } else {
                if role::route_file(config, value).is_none() {
                    let all = role::configured_routes(config);
                    let mut message = format!("route {value:?} doesn't exist or can't be read");
                    if let Some(did) = role::suggest_route(&all, value) {
                        message.push_str(&format!("; did you mean {did:?}?"));
                    }
                    return Err(message);
                }
                set(object, "model", json!(value));
            }
        }
        "effort" => {
            if value.is_empty() || value == "default" {
                remove(object, "effort");
            } else if EFFORTS.contains(&value) {
                set(object, "effort", json!(value));
            } else {
                return Err(format!(
                    "effort must be one of {}, not {value:?}",
                    EFFORTS.join(", ")
                ));
            }
        }
        "files" => match value {
            "" => remove(object, "files"),
            "none" | "read" | "edit" | "change" => {
                set(
                    object,
                    "files",
                    json!(if value == "change" { "edit" } else { value }),
                );
            }
            _ => return Err(format!("files must be none, read or edit, not {value:?}")),
        },
        "also_read" => {
            let all = list(value);
            if all.is_empty() || value == "none" {
                remove(object, "also_read");
            } else {
                for path in &all {
                    if path.bytes().any(|b| b.is_ascii_control()) {
                        return Err(format!("also_read path {path:?} is invalid"));
                    }
                }
                set(object, "also_read", json!(all));
            }
        }
        "web" => {
            if value.is_empty() {
                remove(object, "web");
            } else {
                set(object, "web", json!(on(value)?));
            }
        }
        "search" => {
            if value.is_empty() || matches!(value, "off" | "none") {
                remove(object, "search");
            } else {
                role::search_file(config, value)?;
                set(object, "search", json!(value));
            }
        }
        "clarify" => {
            if value.is_empty() {
                remove(object, "clarify");
            } else {
                set(object, "clarify", json!(on(value)?));
            }
        }
        "tool_guidance" => {
            if value.is_empty() {
                remove(object, "tool_guidance");
            } else {
                set(object, "tool_guidance", json!(on(value)?));
            }
        }
        "mcp" | "tools" => {
            let all = list(value);
            if all.is_empty() || value == "none" {
                remove(object, key);
            } else {
                set(object, key, json!(all));
            }
        }
        "subagents" => {
            if value.is_empty() || value == "auto" {
                remove(object, "subagents");
            } else if value == "none" {
                set(object, "subagents", json!([]));
            } else {
                let all = list(value);
                for route in &all {
                    check_name("route", route)?;
                    if role::route_file(config, route).is_none() {
                        let routes = role::configured_routes(config);
                        let mut message = format!("route {route:?} doesn't exist or can't be read");
                        if let Some(did) = role::suggest_route(&routes, route) {
                            message.push_str(&format!("; did you mean {did:?}?"));
                        }
                        return Err(message);
                    }
                }
                set(object, "subagents", json!(all));
            }
        }
        "prompts" => {
            let all = list(value);
            if all.is_empty() || value == "none" {
                remove(object, "prompts");
            } else {
                for prompt in &all {
                    check_prompt_name(prompt)?;
                }
                set(object, "prompts", json!(all));
            }
        }
        "delegation" => {
            if value.is_empty() || value == "default" {
                remove(object, "delegation");
            } else {
                let style = DelegationStyle::parse(value)?;
                set(object, "delegation", json!(style));
            }
        }
        "requests" | "commands" | "seconds" | "minutes" | "command_seconds" | "output_bytes"
        | "subagent_requests" | "searches" | "concurrency" => {
            if value.is_empty() {
                limits_mut(object).remove(key);
            } else {
                let n = number(value)?;
                let (key, n) = if key == "minutes" {
                    ("seconds", n.saturating_mul(60))
                } else {
                    (key, n)
                };
                limits_mut(object).insert(key.to_string(), json!(n));
            }
        }
        "warn" | "stop" => {
            let stop_key = if key == "warn" { "warn_usd" } else { "stop_usd" };
            if value.is_empty() {
                if let Some(stop) = object.get_mut("stop").and_then(Value::as_object_mut) {
                    stop.remove(stop_key);
                }
            } else {
                if !object.get("stop").is_some_and(Value::is_object) {
                    object.insert("stop".into(), json!({}));
                }
                object["stop"]
                    .as_object_mut()
                    .expect("stop is an object")
                    .insert(stop_key.to_string(), json!(value));
            }
            if let Some(stop) = object.get("stop").and_then(Value::as_object) {
                let warn = stop.get("warn_usd").and_then(Value::as_str).unwrap_or("1.00");
                let stop_usd = stop.get("stop_usd").and_then(Value::as_str).unwrap_or("5.00");
                skein::config::StopConfig {
                    warn_usd: warn.to_string(),
                    stop_usd: stop_usd.to_string(),
                }
                .amounts()?;
            }
        }
        "system_prompt" => {
            if value.is_empty() {
                remove(object, "system_prompt");
            } else {
                set(object, "system_prompt", json!(value));
            }
        }
        "about" => {
            if value.is_empty() {
                remove(object, "about");
            } else {
                set(object, "about", json!(value));
            }
        }
        other => {
            return Err(format!(
                "unknown setting {other:?}; valid settings are model, effort, files, also_read, web, search, clarify, tool_guidance, mcp, tools, subagents, prompts, delegation, requests, commands, seconds, command_seconds, output_bytes, subagent_requests, searches, concurrency, warn, stop, system_prompt and about"
            ))
        }
    }
    let _ = here;
    let _ = name;
    if let Some(obj) = value_json.as_object_mut() {
        for key in ["limits", "stop"] {
            if obj
                .get(key)
                .is_some_and(|v| v.as_object().is_some_and(|m| m.is_empty()))
            {
                obj.remove(key);
            }
        }
    }
    let before: Value = serde_json::from_str(text).unwrap_or_else(|_| json!({}));
    if value_json == before {
        return Ok(text.to_string());
    }
    if let (Some(before_obj), Some(after_obj)) = (before.as_object(), value_json.as_object()) {
        let mut out = text.to_string();
        let mut ok = true;
        for key in before_obj.keys() {
            if !after_obj.contains_key(key) {
                match super::files::without_value(&out, key) {
                    Some(next) => out = next,
                    None => ok = false,
                }
            }
        }
        if ok {
            for (key, value) in after_obj {
                if before_obj.get(key) != Some(value) {
                    match super::files::with_value(&out, key, value) {
                        Some(next) => out = next,
                        None => ok = false,
                    }
                }
            }
        }
        if ok && serde_json::from_str::<Value>(&out).ok().as_ref() == Some(&value_json) {
            return Ok(out);
        }
    }
    Ok(format!(
        "{}\n",
        serde_json::to_string_pretty(&value_json).map_err(|e| e.to_string())?
    ))
}

fn initial_settings(name: &str) -> String {
    role::base(name).map_or_else(|| "{}\n".to_string(), str::to_string)
}

const BLANK: &str = "# A short description of the role\n\nThe prompt for the model.\n";

/// Open a user role in the editor. A role that is not the user's own yet is first created.
fn edit(config: &Path, name: &str, from: Option<&str>, here: &Path) -> Result<i32, Fail> {
    check_name("role", name)?;
    let folder = config.join("roles");
    let [json, md] = ["json", "md"].map(|end| folder.join(format!("{name}.{end}")));
    if (json.exists() || md.exists()) && from.is_some() {
        return Err(Fail::from(format!(
            "role {name} already exists; choose another name"
        )));
    }
    if json.exists() || md.exists() {
        if md.exists() {
            open(&md)?;
            return check(config, name, here);
        }
        let own: Value = serde_json::from_str(&fs::read_to_string(&json).unwrap_or_default())
            .unwrap_or_default();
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
    let made = match from {
        Some(source) => {
            let source_text = copied_source(config, source)?;
            validate_copied_role(config, name, &source_text, here)?;
            let mut value: Value = serde_json::from_str(&source_text)
                .map_err(|e| Fail::from(format!("source role settings: {e}")))?;
            if let Some(obj) = value.as_object_mut() {
                obj.remove("system_prompt");
            }
            Some(format!(
                "{}\n",
                serde_json::to_string_pretty(&value).map_err(|e| Fail::from(e.to_string()))?
            ))
        }
        None => None,
    };
    private_folder(&folder)?;
    let begin = role::prompt_of(config, name, here).unwrap_or(BLANK.into());
    save(&md, &begin, None)?;
    if let Some(text) = &made {
        if let Err(e) = save(&json, text, None) {
            let _ = fs::remove_file(&md);
            return Err(e);
        }
    }
    let opened = open(&md);
    let untouched = fs::read_to_string(&md).is_ok_and(|now| now == begin);
    if untouched && (opened.is_err() || begin == BLANK || made.is_none()) {
        let _ = fs::remove_file(&md);
        if made.is_some() {
            let _ = fs::remove_file(&json);
        }
        opened?;
        write_stderr("the template was not changed, so no role was created. If your editor returns immediately, configure it to wait, for example EDITOR='code --wait'");
        return Ok(1);
    }
    opened?;
    check(config, name, here)
}

fn edit_json(config: &Path, name: &str, from: Option<&str>, here: &Path) -> Result<i32, Fail> {
    check_name("role", name)?;
    let folder = config.join("roles");
    let json = folder.join(format!("{name}.json"));
    let md = folder.join(format!("{name}.md"));
    if (json.exists() || md.exists()) && from.is_some() {
        return Err(Fail::from(format!(
            "role {name} already exists; choose another name"
        )));
    }
    if json.exists() {
        return edit_settings(config, name, &json, None, here);
    }
    if role::open(config, name, here).is_ok_and(|r| r.from == From::Project) {
        return Err(Fail::from(format!(
            "role {name} is defined by this project and can only be changed in its files"
        ))
        .hint(format!("skein role -r {PLAIN} NAME")));
    }
    let begin = match from {
        Some(source) => {
            let text = copied_source(config, source)?;
            validate_copied_role(config, name, &text, here)?;
            text
        }
        None => initial_settings(name),
    };
    private_folder(&folder)?;
    edit_settings(config, name, &json, Some(&begin), here)
}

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
    let new = role::preview(config, name, &after, prompt).map_err(|e| not_applied(&e))?;
    let is_new = !role::all(config, here).iter().any(|n| n == name);
    let old = match is_new {
        true => role::preview(config, name, &initial_settings(name), None)
            .or_else(|_| role::preview(config, PLAIN, "{}", None)),
        false => role::open(config, name, here),
    };
    let old = old.unwrap_or_else(|_| Role::without_permissions());
    let gains = additional_permissions(config, &old, &new).map_err(|e| not_applied(&e))?;
    if !gains.is_empty() {
        let gains = gains.join("; ");
        let what = single_line(&format!(
            "Role {name} gets additional permissions: {gains}."
        ));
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
