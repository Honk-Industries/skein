//! `skein config` and `skein login`: everything needed before the first question.

use super::args::Arguments;
use super::error::Fail;
use super::files::{change, names, private_folder, with_value, write_new};
use super::output::{single_line, write_stdout};
use super::paths::home;
use super::prompt::{ask_to_confirm, read_secret};
use super::routes::{
    find_files, installed_claude, plan_route, read_route, route_order, route_problem, sign_in,
    signed_in,
};
use super::threads::{is_interactive, today_date};
use serde_json::{json, Value};
use skein::config::day;
use skein::credential::save_key;
use skein::events::plain;
use skein::provider::models::SUBSCRIPTION_MODELS;
use skein::provider::openrouter;
use skein::role::{self, short};
use skein::sandbox;
use std::fs;
use std::path::Path;
use std::process::Command;

/// Ask the user to confirm that a subscription can't incur additional charges, which only they can verify.
/// Asked once per subscription. The date is added to all routes of that subscription that don't have one.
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

/// Runs before the application is opened for the first time. The user can decline, and errors don't prevent
/// the application from opening.
pub fn begin(arguments: &Arguments) -> Result<(), Fail> {
    if !names(&home()?.join(".config/skein/roles")).is_empty() {
        return Ok(());
    }
    write_stdout(
        "There are no settings yet. Skein stores them as a few small files in ~/.config/skein.\n",
    )?;
    if ask_to_confirm("Create them now? Nothing is sent to anyone.")? {
        if let Err(e) = config(arguments) {
            eprintln!("{e}");
        }
    }
    write_stdout("\n").map_err(Fail::from)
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

fn is_chatgpt_subscription_route(route: &Value, credential_file: &Path) -> bool {
    if route["billing"] != "subscription" || !route["claude_code"].is_null() {
        return false;
    }
    route["credential_file"]
        .as_str()
        .is_some_and(|file| Path::new(file) == credential_file)
}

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

fn subscription_routes(routes: &Path, claude: bool) -> Vec<String> {
    let mut found = Vec::new();
    for name in names(routes) {
        let route = read_route(routes, &name);
        let matches = if claude {
            is_claude_subscription_route(&route)
        } else {
            route["billing"] == "subscription" && route["credential_file"].is_string()
        };
        if matches && sign_in(&route).is_some() {
            found.push(name);
        }
    }
    found.sort_by_key(|name| route_order(&read_route(routes, name)));
    found
}

/// `skein config`: create missing settings, ask for the necessary confirmations, and print for each route
/// whether it can be used.
pub fn config(_: &Arguments) -> Result<i32, Fail> {
    let config = home()?.join(".config/skein");
    let roles = config.join("roles");
    let routes = config.join("routes");
    private_folder(&roles)?;
    private_folder(&routes)?;
    let first = names(&roles).is_empty();
    let chatgpt = config.join("chatgpt.json");

    // All subscription models that don't have a route yet.
    for (is_claude, wanted) in [
        (
            true,
            installed_claude().is_some() && sandbox::SANDBOX_AVAILABLE,
        ),
        (false, first || chatgpt.is_file()),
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

    if first {
        // Subscriptions come first. A metered route becomes the default only if there is no sign-in for a
        // subscription.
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
            "system_prompt": "Answer from the files, and cite the file and line for each claim. If the directory has an AGENTS.md, read it first.",
            "limits": {"max_requests": 20, "max_tool_calls": 40, "max_wall_seconds": 600}});
        if !sandbox::SANDBOX_AVAILABLE {
            write_stdout(
                "On this system, Skein currently supports conversation only, because sandboxing is not implemented.\n",
            )?;
            role = json!({"routes": role["routes"], "view": null,
                "system_prompt": "You cannot access files. Answer from the information in the question, and say what other information you need."});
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
                "system_prompt": "Implement the requested change in the files, without unrelated modifications. If the directory has an AGENTS.md, read it first. Read a file before you change it, and review the result. Build and test it if that is possible without network access. At the end, report what you changed and what you could not verify.",
                "limits": {"max_requests": 40, "max_tool_calls": 80, "max_wall_seconds": 1800}});
            write_new(&config, "roles/edit.json", &role)?;
        }
    }

    if is_interactive() {
        if let Err(e) = confirm_no_extra_cost(&routes) {
            eprintln!("{e}");
        }
        write_stdout("\n")?;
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
            let ready = match &settings {
                Ok((cfg, _)) if cfg.spends_money() => "ready, metered",
                _ => "ready",
            };
            let trouble = settings.and_then(|(cfg, _)| find_files(&cfg.route)).err();
            if trouble.is_none() {
                usable = true;
            }
            let trouble = trouble
                .map(|e| single_line(plain(&route_problem(&routes, &route_name, e))).to_string());
            let state = match trouble {
                Some(e) => format!("not usable: {e}"),
                None => ready.to_string(),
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

/// `skein login`: store a key, or run the sign-in program. Skein doesn't see what is entered there.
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
            let own = std::env::current_exe()
                .and_then(|path| path.canonicalize())
                .map_err(|e| e.to_string())?;
            let beside = own.with_file_name("skein-login");
            if !beside.is_file() {
                return Err(format!(
                    "chatgpt-login/skein-login is not installed as {}",
                    beside.display()
                )
                .into());
            }
            Command::new(beside)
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
        other => {
            return Err(
                format!("unknown service {other:?}; use claude, chatgpt or openrouter").into(),
            )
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
