//! `skein config` and `skein login`: everything needed before the first question.

use super::args::Arguments;
use super::error::Fail;
use super::files::{change, names, private_folder, save, with_value, write_new};
use super::output::{single_line, write_stdout};
use super::paths::home;
use super::prompt::{ask_to_confirm, read_secret};
use super::routes::{
    installed_claude, plan_route, read_route, route_order, route_problem, sign_in, signed_in,
};
use super::threads::{is_interactive, today_date};
use serde_json::{json, Value};
use skein::config::day;
use skein::credential::save_key;
use skein::events::plain;
use skein::provider::models::SUBSCRIPTION_MODELS;
use skein::provider::openrouter;
use skein::role::{self, short, RouteReadiness};
use skein::sandbox;
use std::fs;
use std::io::BufRead;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::Command;

/// Ask the user to confirm that a subscription cannot incur additional charges, which only they can
/// verify. Asked once per subscription. The date is added to all routes of that subscription that
/// do not have one.
fn confirm_no_extra_cost(routes: &Path) -> Result<(), Fail> {
    let mut asked: Vec<(String, Vec<String>)> = Vec::new();
    let mut route_names = names(routes);
    route_names.sort_by_key(|name| route_order(&read_route(routes, name)));
    for name in route_names {
        let route = read_route(routes, &name);
        // The user has to sign in first.
        if route["credits_blocked_on"].as_str().and_then(day).is_some() || !signed_in(&route) {
            continue;
        }
        let Some(plan) = sign_in(&route) else {
            continue;
        };
        let mut grouped = false;
        for (asked_plan, route_names) in &mut asked {
            if asked_plan == plan {
                route_names.push(name.clone());
                grouped = true;
                break;
            }
        }
        if !grouped {
            asked.push((plan.to_string(), vec![name]));
        }
    }
    for (_, route_names) in asked {
        let mut before = Vec::new();
        for name in &route_names {
            let file = routes.join(format!("{name}.json"));
            let text = fs::read_to_string(&file)
                .map_err(|e| Fail::from(format!("{}: {e}", short(&file))))?;
            before.push(text);
        }
        let first = read_route(routes, &route_names[0]);
        let question = if first["claude_code"].is_string() {
            "Skein uses a Claude subscription only while extra usage is off, so that there are no additional charges.\n\
             Please check: https://claude.ai/settings/usage\n\
             Is extra usage off?"
        } else {
            "Skein uses a ChatGPT subscription only if it can't incur additional charges.\n\
             Please check: https://chatgpt.com/settings/usage\n\
             \x20 1. Apps may not use credits.\n\
             \x20 2. This app's limit is below 100%.\n\
             \x20 3. Automatic credit purchases are off.\n\
             Are all three so?"
        };
        let all = route_names.join(", ");
        if !ask_to_confirm(&format!("\n{all}: {question}"))? {
            write_stdout(&format!(
                "{all} {} disabled until you confirm this. To be asked again, run skein config.\n",
                if route_names.len() > 1 {
                    "stay"
                } else {
                    "stays"
                }
            ))?;
            continue;
        }
        for (name, text) in route_names.iter().zip(before) {
            let file = routes.join(format!("{name}.json"));
            let new = with_value(&text, "credits_blocked_on", &json!(today_date()));
            if let Err(e) = change(&file, &text, new, "write the day into credits_blocked_on") {
                eprintln!("{e}");
            }
        }
    }
    Ok(())
}

/// Runs before the application is opened for the first time. The user can decline, and errors do
/// not prevent the application from opening. Returns `true` if interactive setup wrote output to
/// the terminal.
pub fn begin(arguments: &Arguments) -> Result<bool, Fail> {
    if !names(&home()?.join(".config/skein/roles")).is_empty() {
        return Ok(false);
    }
    write_stdout(
        "There are no settings yet. Skein stores them as a few small files in ~/.config/skein.\n",
    )?;
    if ask_to_confirm("Create them now? Nothing is sent to anyone.")? {
        if let Err(e) = config(arguments) {
            eprintln!("{e}");
        }
    }
    write_stdout("\n").map_err(Fail::from)?;
    Ok(true)
}

/// Whether any role allows changing files.
pub fn may_change(config: &Path) -> bool {
    let roles = config.join("roles");
    for name in names(&roles) {
        let path = roles.join(format!("{name}.json"));
        let text = match fs::read_to_string(path) {
            Ok(text) => text,
            Err(_) => continue,
        };
        let role: Value = match serde_json::from_str(&text) {
            Ok(role) => role,
            Err(_) => continue,
        };
        let writable = role["view"]["write"].as_array();
        if writable.is_some_and(|folders| !folders.is_empty()) {
            return true;
        }
    }
    false
}

fn is_claude_subscription_route(route: &Value) -> bool {
    route["claude_code"].is_string()
}

/// Whether `route` belongs to the ChatGPT subscription that signs in with `credential_file`.
fn is_chatgpt_subscription_route(route: &Value, credential_file: &Path) -> bool {
    if route["billing"] != "subscription" || !route["claude_code"].is_null() {
        return false;
    }
    route["credential_file"]
        .as_str()
        .is_some_and(|file| Path::new(file) == credential_file)
}

/// The first metered route that points at OpenRouter, if any.
fn openrouter_route(routes: &Path) -> Option<String> {
    for name in names(routes) {
        let route = read_route(routes, &name);
        if route["billing"] != "metered" {
            continue;
        }
        let Some(base_url) = route["base_url"].as_str() else {
            continue;
        };
        if openrouter::is_openrouter_url(base_url) {
            return Some(name);
        }
    }
    None
}

/// The signed-in subscription routes of one service whose extra cost the user has confirmed, in
/// display order.
fn subscription_routes(routes: &Path, claude: bool) -> Vec<String> {
    let mut found = Vec::new();
    for name in names(routes) {
        let route = read_route(routes, &name);
        let matches = if claude {
            is_claude_subscription_route(&route)
        } else {
            route["billing"] == "subscription" && route["credential_file"].is_string()
        };
        let confirmed = route["credits_blocked_on"].as_str().and_then(day).is_some();
        if matches && sign_in(&route).is_some() && signed_in(&route) && confirmed {
            found.push(name);
        }
    }
    found.sort_by_key(|name| route_order(&read_route(routes, name)));
    found
}

/// Convert older role files to the preset format, showing a diff and writing only after the user
/// confirms. Non-interactive runs show the diff and leave the files untouched.
fn convert_roles(config: &Path, interactive: bool) -> Result<(), Fail> {
    let roles = config.join("roles");
    let mut changed = false;
    for name in names(&roles) {
        let file = roles.join(format!("{name}.json"));
        let Ok(old) = fs::read_to_string(&file) else {
            continue;
        };
        let Ok(mut value) = serde_json::from_str::<Value>(&old) else {
            continue;
        };
        let legacy = [
            "like",
            "routes",
            "preferred_model",
            "delegate_roles",
            "auto_delegate",
            "allow_project_roles",
            "view",
        ]
        .iter()
        .any(|k| value.get(*k).is_some())
            || value["limits"].as_object().is_some_and(|l| {
                l.keys().any(|k| {
                    [
                        "max_requests",
                        "max_tool_calls",
                        "max_wall_seconds",
                        "max_subagent_requests",
                        "max_searches",
                        "max_subagent_concurrency",
                    ]
                    .contains(&k.as_str())
                })
            });
        if !legacy {
            continue;
        }
        // Follow a `like` chain so that the converted preset names the same settings.
        let mut chain = vec![value.clone()];
        let mut parent = value
            .get("like")
            .and_then(Value::as_str)
            .map(str::to_string);
        while let Some(like) = parent {
            let Ok(raw) = fs::read_to_string(roles.join(format!("{like}.json"))) else {
                break;
            };
            let Ok(up) = serde_json::from_str::<Value>(&raw) else {
                break;
            };
            parent = up.get("like").and_then(Value::as_str).map(str::to_string);
            chain.push(up);
        }
        chain.reverse();
        let mut merged = serde_json::Map::new();
        for layer in &chain {
            if let Some(obj) = layer.as_object() {
                for (k, v) in obj {
                    if (k == "limits" || k == "stop")
                        && merged.get(k).is_some_and(Value::is_object)
                        && v.is_object()
                    {
                        let mut all = merged[k].as_object().cloned().unwrap_or_default();
                        all.extend(v.as_object().cloned().unwrap_or_default());
                        merged.insert(k.clone(), Value::Object(all));
                    } else {
                        merged.insert(k.clone(), v.clone());
                    }
                }
            }
        }
        value = Value::Object(merged);
        let mut out = serde_json::Map::new();
        for key in [
            "about",
            "system_prompt",
            "effort",
            "delegation",
            "clarify",
            "tool_guidance",
            "mcp",
            "tools",
            "web",
            "search",
            "stop",
        ] {
            if let Some(v) = value.get(key) {
                out.insert(key.into(), v.clone());
            }
        }
        let routes: Vec<String> = value["routes"]
            .as_array()
            .map(|a| {
                a.iter()
                    .filter_map(Value::as_str)
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default();
        let model = value["preferred_model"]
            .as_str()
            .map(str::to_string)
            .or_else(|| routes.first().cloned());
        if let Some(model) = &model {
            out.insert("model".into(), json!(model));
        }
        if let Some(view) = value.get("view") {
            if view.is_null() {
                out.insert("files".into(), json!("none"));
            } else {
                let writes = view["write"].as_array().map(Vec::len).unwrap_or(0);
                out.insert(
                    "files".into(),
                    json!(if writes > 0 { "edit" } else { "read" }),
                );
                let extra: Vec<String> = view["read"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str)
                    .filter(|p| *p != ".")
                    .map(str::to_string)
                    .collect();
                if !extra.is_empty() {
                    out.insert("also_read".into(), json!(extra));
                }
                if let Some(t) = view["timeout_seconds"].as_u64() {
                    out.insert("command_seconds".into(), json!(t));
                }
            }
        }
        let mut limits = serde_json::Map::new();
        if let Some(old_limits) = value["limits"].as_object() {
            for (old_key, new_key) in [
                ("max_requests", "requests"),
                ("max_tool_calls", "commands"),
                ("max_wall_seconds", "seconds"),
                ("max_subagent_requests", "subagent_requests"),
                ("max_searches", "searches"),
                ("max_subagent_concurrency", "concurrency"),
            ] {
                if let Some(v) = old_limits.get(old_key) {
                    limits.insert(new_key.into(), v.clone());
                }
            }
        }
        if let Some(t) = out.remove("command_seconds") {
            limits.insert("command_seconds".into(), t);
        }
        if let Some(v) = value["subagents"].as_array() {
            out.insert("subagents".into(), json!(v));
        } else if let Some(model) = &model {
            // Explicitly list the effective subagent models of the old role.
            let mut models = Vec::new();
            for route in &routes {
                let route_value = read_route(&config.join("routes"), route);
                let metered = route_value["billing"] == "metered";
                if route == model || !metered {
                    models.push(route.clone());
                }
            }
            if !models.iter().any(|m| m == model) {
                models.insert(0, model.clone());
            }
            out.insert("subagents".into(), json!(models));
        }
        if let Some(prompts) = value.get("delegate_roles") {
            out.insert("prompts".into(), prompts.clone());
        }
        if !limits.is_empty() {
            out.insert("limits".into(), Value::Object(limits));
        }
        let new = format!(
            "{}\n",
            serde_json::to_string_pretty(&Value::Object(out))
                .map_err(|e| Fail::from(e.to_string()))?
        );
        if new == old {
            continue;
        }
        changed = true;
        write_stdout(&format!("--- {}\n+++ {}\n", short(&file), short(&file)))?;
        for line in old.lines() {
            write_stdout(&format!("-{line}\n"))?;
        }
        for line in new.lines() {
            write_stdout(&format!("+{line}\n"))?;
        }
        if interactive && ask_to_confirm(&format!("Write the converted role {}?", short(&file)))? {
            super::files::save(&file, &new, Some(&old))?;
        } else if !interactive {
            write_stdout("run skein config in a terminal to write the converted role files\n")?;
        }
    }
    if changed && !interactive {
        // The diff above is the only change; no file is written without confirmation.
    }
    Ok(())
}

/// `skein config`: create missing settings, ask for the necessary confirmations and print, for each
/// route, whether it can be used.
pub fn config(arguments: &Arguments) -> Result<i32, Fail> {
    let config = home()?.join(".config/skein");
    if let Some(name) = arguments.value("--test-search") {
        let service = role::search_file(&config, name)?;
        skein::search::check_credential_file(&service)?;
        let result = skein::search::test_query(&service)?;
        write_stdout(&format!(
            "search {name}: HTTP {} · {} ms · {} results\n",
            result.status, result.latency_ms, result.result_count
        ))?;
        return Ok(0);
    }
    let roles = config.join("roles");
    let routes = config.join("routes");
    private_folder(&roles)?;
    private_folder(&routes)?;
    let first = names(&roles).is_empty();
    let chatgpt = config.join("chatgpt.json");
    let interactive = is_interactive();
    convert_roles(&config, interactive)?;
    let claude_installed = installed_claude().is_some() && sandbox::SANDBOX_AVAILABLE;

    // All subscription models that do not have a route yet.
    for (is_claude, wanted) in [
        (true, claude_installed && interactive),
        (false, chatgpt.is_file()),
    ] {
        let mut has_route = false;
        for name in names(&routes) {
            let route = read_route(&routes, &name);
            let matches = if is_claude {
                is_claude_subscription_route(&route)
            } else {
                is_chatgpt_subscription_route(&route, &chatgpt)
            };
            if matches {
                has_route = true;
                break;
            }
        }
        if !wanted || has_route {
            continue;
        }
        for (name, model, context, _) in SUBSCRIPTION_MODELS {
            if model.starts_with("claude-") != is_claude {
                continue;
            }
            let route = plan_route(&config, model, Some(context), None, false)?;
            write_new(&config, &format!("routes/{name}.json"), &route)?;
        }
    }

    let key = config.join("openrouter.key");
    if key.is_file() && openrouter_route(&routes).is_none() {
        // The route names one provider, without a fallback. The price is stored with its date.
        let route = openrouter::default_route(&key);
        write_new(&config, "routes/openrouter.json", &route)?;
        if openrouter_route(&routes).is_none() {
            write_stdout("no route uses the OpenRouter key, because routes/openrouter.json already exists for a different purpose\n")?;
        }
    }

    if interactive {
        if let Err(e) = confirm_no_extra_cost(&routes) {
            eprintln!("{e}");
        }
        write_stdout("\n")?;
    }

    if first {
        // Subscriptions come first. A metered route becomes the default only if there is no sign-in
        // for a subscription.
        let claude_routes = subscription_routes(&routes, true);
        let chatgpt_routes = subscription_routes(&routes, false);
        let paid = openrouter_route(&routes).filter(|_| key.is_file());
        let mut all = claude_routes;
        if chatgpt.is_file() {
            all.extend(chatgpt_routes);
            all.extend(paid);
        } else {
            all.extend(paid);
            all.extend(chatgpt_routes);
        }
        let mut role = json!({"routes": all, "view": {"read": ["."]},
            "system_prompt": skein::prompts::roles::DEFAULT_LOOK_PROMPT,
            "limits": {"max_requests": 20, "max_tool_calls": 40, "max_wall_seconds": 600}});
        if !sandbox::SANDBOX_AVAILABLE {
            write_stdout(
                "On this system, Skein currently supports conversation only, because sandboxing is not implemented.\n",
            )?;
            role = json!({"routes": role["routes"], "view": null,
                "system_prompt": skein::prompts::roles::DEFAULT_LOOK_NO_SANDBOX_PROMPT});
        }
        write_new(&config, "roles/look.json", &role)?;
    }

    if sandbox::SANDBOX_AVAILABLE && !may_change(&config) {
        // The only default role that can change files. It is used only if the user names it.
        if let Ok(routes) = role::routes(&config, "look", Path::new("/")) {
            // The directories in the home directory in which build tools store dependencies.
            let mut read = vec![".".to_string()];
            for relative in [".cargo/registry", ".local/share/mise/installs"] {
                let Ok(home_dir) = home() else {
                    continue;
                };
                let folder = home_dir.join(relative);
                if !folder.is_dir() {
                    continue;
                }
                if let Some(path) = folder.to_str() {
                    read.push(path.to_string());
                }
            }
            let role = json!({"routes": routes, "view": {"read": read, "write": ["."], "timeout_seconds": 300},
                "system_prompt": skein::prompts::roles::DEFAULT_EDIT_PROMPT,
                "limits": {"max_requests": 40, "max_tool_calls": 80, "max_wall_seconds": 1800}});
            write_new(&config, "roles/edit.json", &role)?;
        }
    }

    // The routes with their status, and the roles to which each status applies.
    let mut found: Vec<(String, String, Vec<String>)> = Vec::new();
    let mut usable = false;
    for role_name in role::user_roles(&config) {
        let role_routes = match role::routes(&config, &role_name, Path::new("/")) {
            Ok(routes) => routes,
            Err(e) => {
                write_stdout(&format!(
                    "{role_name}: not usable: {}\n",
                    single_line(plain(&e))
                ))?;
                continue;
            }
        };
        for route_name in role_routes {
            let settings = role::settings(&config, &role_name, Some(&route_name), Path::new("/"));
            let state = match settings {
                Ok((cfg, _)) => match role::check_route_readiness(&config, &cfg.route) {
                    RouteReadiness::Ready => {
                        usable = true;
                        if cfg.spends_money() {
                            "ready, metered".to_string()
                        } else {
                            "ready".to_string()
                        }
                    }
                    RouteReadiness::UnverifiableOffline(_) => {
                        usable = true;
                        if cfg.spends_money() {
                            "ready (offline unchecked), metered".to_string()
                        } else {
                            "ready (offline unchecked)".to_string()
                        }
                    }
                    RouteReadiness::NotReady(reason) => format!(
                        "not ready: {}",
                        single_line(plain(&route_problem(&routes, &route_name, reason)))
                    ),
                },
                Err(e) => format!(
                    "not ready: {}",
                    single_line(plain(&route_problem(&routes, &route_name, e)))
                ),
            };
            let mut grouped = false;
            for (found_route, found_state, roles) in &mut found {
                if *found_route == route_name && *found_state == state {
                    roles.push(role_name.clone());
                    grouped = true;
                    break;
                }
            }
            if !grouped {
                found.push((route_name, state, vec![role_name.clone()]));
            }
        }
    }
    // Combine routes with the same status into one line.
    let mut lines: Vec<(String, String, Vec<String>)> = Vec::new();
    for (route, state, roles) in &found {
        let roles = roles.join(", ");
        let mut grouped = false;
        for (line_roles, line_state, line_routes) in &mut lines {
            if *line_roles == roles && *line_state == *state {
                line_routes.push(route.clone());
                grouped = true;
                break;
            }
        }
        if !grouped {
            lines.push((roles, state.clone(), vec![route.clone()]));
        }
    }
    for (roles, state, routes) in &lines {
        write_stdout(&format!("{roles} with {}: {state}\n", routes.join(", ")))?;
    }
    for name in names(&config.join("search")) {
        let checked = role::search_file(&config, &name)
            .and_then(|service| skein::search::check_credential_file(&service).map(|()| service));
        match checked {
            Ok(service) => {
                write_stdout(&format!("search {name}: ready ({})\n", service.recipient()))?
            }
            Err(e) => write_stdout(&format!(
                "search {name}: not ready: {}\n",
                single_line(plain(&e))
            ))?,
        }
    }
    if !chatgpt.is_file() {
        write_stdout(
            "ChatGPT subscription: run skein login chatgpt to sign in and add ChatGPT routes\n",
        )?;
    }
    if claude_installed && subscription_routes(&routes, true).is_empty() {
        write_stdout(
            "Claude subscription: detected claude — run skein config in a terminal to confirm extra usage is off and enable Claude routes\n",
        )?;
    }
    let mut unnamed = names(&routes);
    unnamed.retain(|route_name| !found.iter().any(|f| f.0 == *route_name));
    if let Some(first) = unnamed.first() {
        write_stdout(&format!(
            "no role allows {} yet; to add it to look: skein add -r look {first}\n",
            unnamed.join(", ")
        ))?;
    }
    for (plan_name, is_claude) in [("Claude", true), ("ChatGPT", false)] {
        let mut present_models = Vec::new();
        let mut has_routes = false;
        for name in names(&routes) {
            let route = read_route(&routes, &name);
            if sign_in(&route).is_none() {
                continue;
            }
            if route["claude_code"].is_string() != is_claude {
                continue;
            }
            has_routes = true;
            if let Some(model) = route["model"].as_str() {
                present_models.push(model.to_string());
            }
        }
        let mut more = Vec::new();
        for (short_name, model, _, _) in SUBSCRIPTION_MODELS {
            if model.starts_with("claude-") != is_claude {
                continue;
            }
            if !present_models.iter().any(|present| present == model) {
                more.push(short_name);
            }
        }
        if has_routes {
            if let Some(first) = more.first() {
                write_stdout(&format!(
                    "also included in your {plan_name} subscription: {}; to add one: skein add {first}\n",
                    more.join(", ")
                ))?;
            }
        }
    }
    Ok(if usable { 0 } else { 1 })
}

/// `skein login`: store a key, or run the sign-in program. Skein does not see what is entered
/// there.
pub fn login(arguments: &Arguments) -> Result<i32, Fail> {
    let mut program = match arguments.operands[0].as_str() {
        "claude" => {
            let program = installed_claude()
                .ok_or("Claude Code is not installed; see claude.com/claude-code")?;
            let mut command = Command::new(program);
            command.args(["auth", "login", "--claudeai"]);
            command
        }
        "chatgpt" => {
            let path = home()?.join(".config/skein/chatgpt.json");
            let path = path
                .to_str()
                .ok_or("the path of the home directory is not valid UTF-8")?;
            let record = skein::provider::chatgpt_signin::sign_in(path)
                .map_err(|error| Fail::from(format!("ChatGPT sign-in: {error}")))?;
            let account = record
                .get("email")
                .and_then(Value::as_str)
                .filter(|email| !email.is_empty())
                .map(|email| format!(" as {email}"))
                .unwrap_or_default();
            write_stdout(&format!(
                "\nSigned in{account}. Saved to {path}\n\n\
                 Before using it with Skein, open https://chatgpt.com/settings/usage and make sure that\n\
                 \x20 1. apps can't use credits,\n\
                 \x20 2. the limit of this app is below 100%,\n\
                 \x20 3. automatic credit purchases are off.\n\
                 Skein can't check these settings. skein config asks you to confirm them, unless your route already contains a\n\
                 date. If you change accounts, check them again and update that date (\"credits_blocked_on\") manually.\n"
            ))?;
            if is_interactive() {
                config(arguments)?;
            }
            return Ok(0);
        }
        "openrouter" => {
            let folder = home()?.join(".config/skein");
            private_folder(&folder)?;
            let file = folder.join("openrouter.key");
            let file = file
                .to_str()
                .ok_or("the path of the home directory is not valid UTF-8")?;
            let key = read_secret("OpenRouter key, from openrouter.ai/settings/keys: ")?;
            save_key(file, &key)?;
            write_stdout(&format!("saved in {}\n", short(Path::new(file))))?;
            // Create a route for the key and print the status.
            config(arguments)?;
            return Ok(0);
        }
        "parallel" => return login_parallel(),
        other => {
            return Err(format!(
                "unknown service {other:?}; use claude, chatgpt, openrouter or parallel"
            )
            .into())
        }
    };
    let done = program
        .status()
        .map_err(|e| format!("start the sign-in: {e}"))?;
    if !done.success() {
        return Ok(1);
    }
    // Continue with any other missing configuration.
    if is_interactive() {
        config(arguments)?;
    }
    Ok(0)
}

/// Read one line from the user, or an empty string at end of input.
fn prompt_line(prompt: &str) -> Result<String, Fail> {
    write_stdout(prompt)?;
    let mut line = String::new();
    let count = std::io::stdin()
        .lock()
        .read_line(&mut line)
        .map_err(|e| format!("standard input: {e}"))?;
    if count == 0 {
        return Ok(String::new());
    }
    Ok(line.trim().to_string())
}

/// Guided setup for the native Parallel search service.
fn login_parallel() -> Result<i32, Fail> {
    let folder = home()?.join(".config/skein");
    private_folder(&folder)?;
    let search_folder = folder.join("search");
    private_folder(&search_folder)?;

    write_stdout(
        "\nParallel Search endpoint:\n\
         \x20 [1] EU ZDR (https://eu.parallel.ai/v1/search) [default, recommended]\n\
         \x20 [2] US (https://api.parallel.ai/v1/search)\n",
    )?;
    let endpoint = prompt_line("Endpoint [1]: ")?;
    let url = match endpoint.to_ascii_lowercase().as_str() {
        "" | "1" | "eu" | "eu zdr" => "https://eu.parallel.ai/v1/search",
        "2" | "us" => "https://api.parallel.ai/v1/search",
        other => {
            return Err(format!("unknown endpoint choice {other:?}; use 1 or 2").into());
        }
    };

    let checked_on = today_date();
    write_stdout(&format!(
        "\nSearch mode and reference price (checked on {checked_on}):\n\
         \x20 [1] fast ($0.001/search, $1/1k) [default]\n\
         \x20 [2] turbo ($0.001/search, $1/1k)\n\
         \x20 [3] basic ($0.005/search, $5/1k)\n"
    ))?;
    let chosen_mode = prompt_line("Mode [1]: ")?;
    let (mode, default_price) = match chosen_mode.to_ascii_lowercase().as_str() {
        "" | "1" | "fast" => ("fast", "0.001"),
        "2" | "turbo" => ("turbo", "0.001"),
        "3" | "basic" => ("basic", "0.005"),
        other => {
            return Err(format!("unknown mode choice {other:?}; use 1, 2 or 3").into());
        }
    };
    let entered_price = prompt_line(&format!("Price per search in USD [{default_price}]: "))?;
    let price_usd = if entered_price.is_empty()
        || matches!(entered_price.to_ascii_lowercase().as_str(), "y" | "yes")
    {
        default_price.to_string()
    } else {
        entered_price
    };
    let key = read_secret("Parallel API key: ")?;
    if key.trim().is_empty() {
        return Err("no API key was entered; nothing was saved".into());
    }

    let key_path = folder.join("parallel.key");
    let key_file = key_path
        .to_str()
        .ok_or("the path of the home directory is not valid UTF-8")?
        .to_string();
    let mut service = skein::search::SearchService {
        name: String::new(),
        service: skein::search::Kind::Parallel,
        url: url.to_string(),
        mode: mode.to_string(),
        credential_file: key_file,
        price_usd,
        checked_on,
    };
    service.check().map_err(Fail::from)?;
    service.name = "parallel".to_string();
    save_key(&service.credential_file, &key)?;
    // The folder may already have existed with wider permissions, so tightening it is best effort.
    let _ = fs::set_permissions(&search_folder, fs::Permissions::from_mode(0o700));

    let service_path = search_folder.join("parallel.json");
    let value = json!({
        "service": "parallel",
        "url": service.url,
        "mode": service.mode,
        "credential_file": service.credential_file,
        "price_usd": service.price_usd,
        "checked_on": service.checked_on,
    });
    let text = format!(
        "{}\n",
        serde_json::to_string_pretty(&value).map_err(|e| e.to_string())?
    );
    match fs::read_to_string(&service_path) {
        Ok(before) => change(
            &service_path,
            &before,
            Some(text),
            "write the search service",
        )?,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            save(&service_path, &text, None)?;
        }
        Err(e) => return Err(format!("{}: {e}", short(&service_path)).into()),
    }
    fs::set_permissions(&service_path, fs::Permissions::from_mode(0o600))
        .map_err(|e| format!("{}: {e}", short(&service_path)))?;

    let answer = prompt_line("Run one test query now? [y/N]: ")?;
    if matches!(answer.to_ascii_lowercase().as_str(), "y" | "yes") {
        match skein::search::test_query(&service) {
            Ok(result) => write_stdout(&format!(
                "HTTP {} · {} ms · {} results\n",
                result.status, result.latency_ms, result.result_count
            ))?,
            Err(e) => write_stdout(&format!("test query failed: {e}\n"))?,
        }
    }
    write_stdout(&format!(
        "saved {} — enable on a role with: skein role -s search=parallel research\n",
        short(&service_path)
    ))?;
    Ok(0)
}
