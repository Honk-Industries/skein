//! `skein config` and `skein login`: everything needed before the first question.

use crate::add::{change, today, with_value};
use crate::ask::{home, Fail};
use crate::desk::is_for_a_person;
use crate::voice::{one_line, say};
use crate::Given;
use serde_json::{json, Value};
use skein::claude_code;
use skein::config::{day, Billing, SkeinConfig};
use skein::credential::save_key;
use skein::durability::random_hex;
use skein::events::{self, plain};
use skein::exec;
use skein::models::SUBSCRIPTION_MODELS;
use skein::role::{self, short};
use std::fs;
use std::io::{BufRead, IsTerminal, Write};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::process::Command;

/// The path of the installed Claude Code. This is the symlink, because its target changes with every update.
fn installed_claude() -> Option<PathBuf> {
    let path = std::env::var_os("PATH").unwrap_or_default();
    let usual = home().ok().map(|h| h.join(".local/bin"));
    std::env::split_paths(&path)
        .chain(usual)
        .map(|dir| dir.join("claude"))
        .find(|p| p.is_absolute() && p.is_file())
}

/// The names of all roles or routes in a directory.
pub fn names(folder: &Path) -> Vec<String> {
    let files = fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path());
    let json = files.filter(|p| p.extension().is_some_and(|e| e == "json"));
    let mut names: Vec<String> = json
        .filter_map(|p| Some(p.file_stem()?.to_str()?.to_string()))
        .collect();
    names.sort();
    names
}

/// Write a settings file atomically, by creating a temporary file and renaming it. `before` is the previous
/// content on which the change is based. If it is `None`, the file must not exist yet.
pub fn save(file: &Path, text: &str, before: Option<&str>) -> Result<(), Fail> {
    let bad = |e: std::io::Error| Fail::from(format!("{}: {e}", short(file)));
    // Preserve symlinks: the target is replaced and keeps its permissions. If the user can't write to the
    // target, the change fails.
    let to = if before.is_some() {
        file.canonicalize().map_err(bad)?
    } else {
        file.to_path_buf()
    };
    let old = before.map(|_| {
        fs::OpenOptions::new()
            .write(true)
            .open(&to)
            .and_then(|f| f.metadata())
    });
    let old = old.transpose().map_err(bad)?;
    let name = to.file_name().unwrap_or_default().to_string_lossy();
    let part = to.with_file_name(format!(".{name}.{}.part", random_hex()?));
    let written = || {
        let mut f = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&part)?;
        if let Some(old) = &old {
            f.set_permissions(old.permissions())?;
        }
        f.write_all(text.as_bytes())?;
        f.sync_all()
    };
    let moved = || match before {
        Some(before) if fs::read_to_string(&to).map_err(bad)? != before => Err(format!(
            "{} was modified by another process, so nothing was written; try again",
            short(file)
        )
        .into()),
        Some(_) => fs::rename(&part, &to).map_err(bad),
        // Unlike a rename, this fails if the file already exists.
        None => fs::hard_link(&part, &to).map_err(bad),
    };
    let done = written().map_err(bad).and_then(|()| moved());
    let _ = fs::remove_file(&part);
    done
}

/// Create a settings file. Never replaces an existing one.
pub fn write_new(config: &Path, file: &str, content: &Value) -> Result<(), Fail> {
    let text = serde_json::to_string_pretty(content).map_err(|e| e.to_string())?;
    if config.join(file).symlink_metadata().is_ok() {
        return Ok(());
    }
    if let Err(e) = save(&config.join(file), &format!("{text}\n"), None) {
        // Another process may have created the file at the same time.
        return if config.join(file).symlink_metadata().is_ok() {
            Ok(())
        } else {
            Err(e)
        };
    }
    say(&format!("new: {}\n", short(&config.join(file)))).map_err(Fail::from)
}

/// Create a directory that only the user can access.
pub fn private_folder(folder: &Path) -> Result<(), Fail> {
    let made = fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(folder);
    made.map_err(|e| format!("create {}: {e}", folder.display()).into())
}

/// Check that the files named in a route exist.
pub fn find_files(cfg: &SkeinConfig) -> Result<(), String> {
    let gone = |file: &&String| !Path::new(file).is_file();
    if let Some(program) = cfg.route.claude_code.as_ref().filter(gone) {
        return Err(format!("Claude Code was not found at {program}"));
    }
    if cfg.route.claude_code.is_some() {
        claude_code::check_lockout()?;
    }
    match cfg.route.credential_file.as_ref().filter(gone) {
        Some(_) if cfg.route.billing == Billing::Subscription => Err(SIGN_IN.to_string()),
        Some(file) if file.ends_with("/.config/skein/openrouter.key") => {
            Err("save the key with: skein login openrouter".to_string())
        }
        Some(file) => Err(format!("the key file is missing: {file}")),
        None => Ok(()),
    }
}

const SIGN_IN: &str = "chatgpt_sign_in_required: sign in with: skein login chatgpt";
const DATE: &str = "YYYY-MM-DD, the date you confirmed that extra usage or credits are off";

pub fn read_route(routes: &Path, name: &str) -> Value {
    let text = fs::read_to_string(routes.join(format!("{name}.json"))).unwrap_or_default();
    serde_json::from_str(&text).unwrap_or_default()
}

/// Whether the sign-in file of a ChatGPT route exists. Always true for other routes.
fn signed_in(route: &Value) -> bool {
    let file = route["credential_file"]
        .as_str()
        .filter(|_| route["billing"] == "subscription");
    file.is_none_or(|f| Path::new(f).is_file())
}

/// Why a route can't be used, for display next to its name. A missing sign-in is reported first.
pub fn route_problem(routes: &Path, route: &str, why: String) -> String {
    if signed_in(&read_route(routes, route)) {
        // The row in which this is displayed already names the route.
        events::reworded(&why, |w| {
            w.strip_prefix(&format!("route {route:?}: "))
                .unwrap_or(w)
                .to_string()
        })
    } else {
        SIGN_IN.into()
    }
}

/// Ask for confirmation. Only an explicit yes counts, and input typed before the question was shown is
/// discarded. Without a terminal, the answer is no.
pub(crate) fn ask_to_confirm(question: &str) -> Result<bool, Fail> {
    if !is_for_a_person() {
        return Ok(false);
    }
    unsafe { libc::tcflush(0, libc::TCIFLUSH) };
    say(&format!("{question} [y/N] "))?;
    let mut line = Vec::new();
    std::io::stdin()
        .lock()
        .read_until(b'\n', &mut line)
        .map_err(|e| format!("standard input: {e}"))?;
    Ok(matches!(
        line.to_ascii_lowercase().as_slice(),
        b"y\n" | b"yes\n"
    ))
}

/// The sign-in used by a subscription route. Routes with the same sign-in belong to the same subscription.
fn sign_in(route: &Value) -> Option<&str> {
    let on_a_plan = route["billing"] == "subscription";
    route["claude_code"]
        .as_str()
        .or(route["credential_file"].as_str())
        .filter(|_| on_a_plan)
}

/// The sort order for routes: the default model of each subscription first, other routes last.
fn route_order(route: &Value) -> usize {
    SUBSCRIPTION_MODELS
        .iter()
        .position(|m| route["model"] == m.1)
        .unwrap_or(SUBSCRIPTION_MODELS.len())
}

/// Create a route for a subscription model. `reuse_settings`: copy the settings of an existing route for that
/// subscription.
pub fn plan_route(
    config: &Path,
    model: &str,
    context: Option<u64>,
    efforts: Option<&[String]>,
    reuse_settings: bool,
) -> Result<Value, Fail> {
    let (routes, is_claude) = (config.join("routes"), model.starts_with("claude-"));
    let mut existing: Vec<Value> = names(&routes)
        .iter()
        .map(|r| read_route(&routes, r))
        .collect();
    existing.retain(|r| {
        reuse_settings && sign_in(r).is_some() && r["claude_code"].is_string() == is_claude
    });
    existing.sort_by_key(|r| r["credits_blocked_on"].as_str().and_then(day).is_none());
    let mut route = match existing.into_iter().next() {
        Some(mut route) => {
            route["model"] = json!(model);
            if let Some(all) = route.as_object_mut() {
                ["reasoning_effort", "expected_response_model", "price"]
                    .iter()
                    .for_each(|n| drop(all.remove(*n)));
            }
            route
        }
        None if is_claude => {
            let program = installed_claude()
                .ok_or("Claude Code is not installed; see claude.com/claude-code")?;
            json!({"base_url": claude_code::BASE_URL, "model": model, "billing": "subscription",
                "claude_code": program, "timeout_seconds": 600, "credits_blocked_on": DATE})
        }
        None => {
            json!({"base_url": "https://api.openai.com/v1", "model": model, "billing": "subscription",
            "stream": true, "credential_file": config.join("chatgpt.json"), "credits_blocked_on": DATE})
        }
    };
    // Skein offers the same efforts for both services.
    let usable = claude_code::EFFORTS
        .into_iter()
        .filter(|e| efforts.is_none_or(|all| all.iter().any(|a| a == e)));
    route["efforts"] = json!(usable.collect::<Vec<_>>());
    if let Some(all) = route.as_object_mut() {
        match context {
            Some(tokens) => all.insert("context_tokens".into(), json!(tokens)),
            None => all.remove("context_tokens"),
        };
    }
    Ok(route)
}

/// Ask the user to confirm that a subscription can't incur additional charges, which only they can verify.
/// Asked once per subscription. The date is added to all of its routes that don't have one.
fn confirm_no_extra_cost(routes: &Path) -> Result<(), Fail> {
    let mut asked: Vec<(String, Vec<String>)> = Vec::new();
    let mut all = names(routes);
    all.sort_by_key(|r| route_order(&read_route(routes, r)));
    for name in all {
        let route = read_route(routes, &name);
        // The user has to sign in first.
        if route["credits_blocked_on"].as_str().and_then(day).is_some() || !signed_in(&route) {
            continue;
        }
        let Some(plan) = sign_in(&route) else {
            continue;
        };
        match asked.iter_mut().find(|(p, _)| p == plan) {
            Some((_, its)) => its.push(name),
            None => asked.push((plan.to_string(), vec![name])),
        }
    }
    for (_, its) in asked {
        let file = |name: &String| routes.join(format!("{name}.json"));
        let read = |name: &String| {
            fs::read_to_string(file(name))
                .map_err(|e| Fail::from(format!("{}: {e}", short(&file(name)))))
        };
        let before = its.iter().map(read).collect::<Result<Vec<_>, _>>()?;
        let question = if read_route(routes, &its[0])["claude_code"].is_string() {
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
        let all = its.join(", ");
        if !ask_to_confirm(&format!("\n{all}: {question}"))? {
            say(&format!(
                "{all} {} disabled until you confirm this. To be asked again, run skein config.\n",
                if its.len() > 1 { "stay" } else { "stays" }
            ))?;
            continue;
        }
        for (name, text) in its.iter().zip(before) {
            let new = with_value(&text, "credits_blocked_on", &json!(today()));
            if let Err(e) = change(
                &file(name),
                &text,
                new,
                "write the day into credits_blocked_on",
            ) {
                eprintln!("{e}");
            }
        }
    }
    Ok(())
}

/// Runs before the application is opened for the first time. The user can decline, and errors don't prevent
/// the application from opening.
pub fn begin(g: &Given) -> Result<(), Fail> {
    if !names(&home()?.join(".config/skein/roles")).is_empty() {
        return Ok(());
    }
    say("There are no settings yet. Skein stores them as a few small files in ~/.config/skein.\n")?;
    if ask_to_confirm("Create them now? Nothing is sent to anyone.")? {
        if let Err(e) = config(g) {
            eprintln!("{e}");
        }
    }
    say("\n").map_err(Fail::from)
}

/// Whether any role allows changing files.
pub fn may_change(config: &Path) -> bool {
    let roles = config.join("roles");
    let role = |name: &String| -> Value {
        let text = fs::read_to_string(roles.join(format!("{name}.json"))).unwrap_or_default();
        serde_json::from_str(&text).unwrap_or_default()
    };
    names(&roles).iter().any(|r| {
        role(r)["view"]["write"]
            .as_array()
            .is_some_and(|w| !w.is_empty())
    })
}

/// `skein config`: create missing settings, ask for the necessary confirmations, and print for each route
/// whether it can be used.
pub fn config(_: &Given) -> Result<i32, Fail> {
    let config = home()?.join(".config/skein");
    let (roles, routes) = (config.join("roles"), config.join("routes"));
    for folder in [&roles, &routes] {
        private_folder(folder)?;
    }
    let text =
        |name: &String| fs::read_to_string(routes.join(format!("{name}.json"))).unwrap_or_default();
    let first = names(&roles).is_empty();
    let chatgpt = config.join("chatgpt.json");
    // All subscription models that don't have a route yet.
    for (is_claude, sign, wanted) in [
        (
            true,
            "\"claude_code\"",
            installed_claude().is_some() && exec::SANDBOX_AVAILABLE,
        ),
        (false, "chatgpt.json", first || chatgpt.is_file()),
    ] {
        if wanted && !names(&routes).iter().any(|r| text(r).contains(sign)) {
            for (name, model, context, _) in SUBSCRIPTION_MODELS
                .iter()
                .filter(|m| m.1.starts_with("claude-") == is_claude)
            {
                write_new(
                    &config,
                    &format!("routes/{name}.json"),
                    &plan_route(&config, model, Some(*context), None, false)?,
                )?;
            }
        }
    }
    let key = config.join("openrouter.key");
    let through = || {
        names(&routes)
            .into_iter()
            .find(|r| text(r).contains("openrouter.ai"))
    };
    if key.is_file() && through().is_none() {
        // The route names one provider, without a fallback. The price is stored with its date.
        let route = json!({"base_url": "https://openrouter.ai/api/v1", "model": "anthropic/claude-sonnet-5.6",
            "billing": "metered", "stream": true, "provider_only": ["anthropic"], "expected_response_provider": "Anthropic",
            "credential_file": key, "efforts": claude_code::EFFORTS, "context_tokens": 1_000_000, "prompt_cache": true,
            "timeout_seconds": 600, "price": {"input_usd": "2.00", "cached_input_usd": "0.10", "cache_write_usd": "2.50",
            "output_usd": "10.00", "checked_on": "2026-12-25"},
            "request": {"provider": {"data_collection": "deny"}}});
        write_new(&config, "routes/openrouter.json", &route)?;
        if through().is_none() {
            say("no route uses the OpenRouter key, because routes/openrouter.json already exists for a different purpose\n")?;
        }
    }
    if first {
        // Subscriptions come first. A metered route becomes the default only if there is no sign-in for a
        // subscription.
        let on = |is_claude: bool| {
            let mut its: Vec<String> = names(&routes);
            its.retain(|r| {
                let r = read_route(&routes, r);
                sign_in(&r).is_some() && r["claude_code"].is_string() == is_claude
            });
            its.sort_by_key(|r| route_order(&read_route(&routes, r)));
            its
        };
        let (mut all, plan) = (on(true), on(false));
        let paid = through().filter(|_| key.is_file());
        if chatgpt.is_file() {
            all.extend(plan.into_iter().chain(paid));
        } else {
            all.extend(paid.into_iter().chain(plan));
        }
        let mut role = json!({"routes": all, "view": {"read": ["."]},
            "system_prompt": "Answer from the files, and cite the file and line for each claim. If the directory has an AGENTS.md, read it first.",
            "limits": {"max_requests": 20, "max_tool_calls": 40, "max_wall_seconds": 600}});
        if !exec::SANDBOX_AVAILABLE {
            say(
                "On this system, Skein currently supports conversation only, because sandboxing is not implemented.\n",
            )?;
            role = json!({"routes": role["routes"], "view": null,
                "system_prompt": "You cannot access files. Answer from the information in the question, and say what other information you need."});
        }
        write_new(&config, "roles/look.json", &role)?;
    }

    if exec::SANDBOX_AVAILABLE && !may_change(&config) {
        // The only default role that can change files. It is used only if the user names it.
        if let Ok(routes) = role::routes(&config, "look", Path::new("/")) {
            // The directories in the home directory in which build tools store dependencies.
            let mut read = vec![".".to_string()];
            read.extend(
                [".cargo/registry", ".local/share/mise/installs"]
                    .iter()
                    .filter_map(|f| {
                        let folder = home().ok()?.join(f);
                        folder
                            .is_dir()
                            .then(|| folder.to_str().map(str::to_string))?
                    }),
            );
            let role = json!({"routes": routes, "view": {"read": read, "write": ["."], "timeout_seconds": 300},
                "system_prompt": "Implement the requested change in the files, without unrelated modifications. If the directory has an AGENTS.md, read it first. Read a file before you change it, and review the result. Build and test it if that is possible without network access. At the end, report what you changed and what you could not verify.",
                "limits": {"max_requests": 40, "max_tool_calls": 80, "max_wall_seconds": 1800}});
            write_new(&config, "roles/edit.json", &role)?;
        }
    }

    if is_for_a_person() {
        if let Err(e) = confirm_no_extra_cost(&routes) {
            eprintln!("{e}");
        }
        say("\n")?;
    }
    // The routes with their status, and the roles to which each status applies.
    let mut found: Vec<(String, String, Vec<String>)> = Vec::new();
    let mut usable = false;
    for role in role::user_roles(&config) {
        let its = match role::routes(&config, &role, Path::new("/")) {
            Ok(routes) => routes,
            Err(e) => {
                say(&format!("{role}: not usable: {}\n", one_line(plain(&e))))?;
                continue;
            }
        };
        for route in its {
            let settings = role::settings(&config, &role, Some(&route), Path::new("/"));
            let ready = match &settings {
                Ok((cfg, _)) if cfg.spends_money() => "ready, metered",
                _ => "ready",
            };
            let trouble = settings.and_then(|(cfg, _)| find_files(&cfg)).err();
            usable |= trouble.is_none();
            let trouble =
                trouble.map(|e| one_line(plain(&route_problem(&routes, &route, e))).to_string());
            let state = trouble.map_or(ready.to_string(), |e| format!("not usable: {e}"));
            match found.iter_mut().find(|f| (&f.0, &f.1) == (&route, &state)) {
                Some(f) => f.2.push(role.clone()),
                None => found.push((route, state, vec![role.clone()])),
            }
        }
    }
    // Combine routes with the same status into one line.
    let mut lines: Vec<(String, &str, Vec<&str>)> = Vec::new();
    for (route, state, roles) in &found {
        let roles = roles.join(", ");
        match lines.iter_mut().find(|l| (&l.0, l.1) == (&roles, state)) {
            Some(l) => l.2.push(route),
            None => lines.push((roles, state, vec![route])),
        }
    }
    for (roles, state, routes) in &lines {
        say(&format!("{roles} with {}: {state}\n", routes.join(", ")))?;
    }
    let mut unnamed = names(&routes);
    unnamed.retain(|r| !found.iter().any(|f| f.0 == *r));
    if let Some(one) = unnamed.first() {
        say(&format!(
            "no role allows {} yet; to add it to look: skein add -r look {one}\n",
            unnamed.join(", ")
        ))?;
    }
    for (plan, is_claude) in [("Claude", true), ("ChatGPT", false)] {
        let existing: Vec<Value> = names(&routes)
            .iter()
            .map(|r| read_route(&routes, r))
            .collect();
        let its = existing
            .iter()
            .filter(|r| sign_in(r).is_some() && r["claude_code"].is_string() == is_claude);
        let its: Vec<&Value> = its.collect();
        let more = SUBSCRIPTION_MODELS
            .iter()
            .filter(|m| m.1.starts_with("claude-") == is_claude);
        let more: Vec<&str> = more
            .filter(|m| !its.iter().any(|r| r["model"] == m.1))
            .map(|m| m.0)
            .collect();
        if let Some(one) = more.first().filter(|_| !its.is_empty()) {
            say(&format!(
                "also included in your {plan} subscription: {}; to add one: skein add {one}\n",
                more.join(", ")
            ))?;
        }
    }
    Ok(if usable { 0 } else { 1 })
}

/// Read a key from the terminal without echo, or from a pipe.
fn read_secret(prompt: &str) -> Result<String, Fail> {
    let mut line = String::new();
    if !std::io::stdin().is_terminal() {
        std::io::stdin()
            .read_line(&mut line)
            .map_err(|e| format!("standard input: {e}"))?;
        return Ok(line.trim().to_string());
    }
    hidden(prompt)
}

/// Read a line without echo. Ctrl-C restores the terminal settings.
#[cfg(not(target_os = "linux"))]
fn hidden(prompt: &str) -> Result<String, Fail> {
    extern "C" {
        fn readpassphrase(
            prompt: *const libc::c_char,
            buf: *mut libc::c_char,
            len: usize,
            flags: libc::c_int,
        ) -> *mut libc::c_char;
    }
    let prompt = std::ffi::CString::new(prompt).map_err(|e| e.to_string())?;
    let mut buf = vec![0u8; 1024];
    if unsafe { readpassphrase(prompt.as_ptr(), buf.as_mut_ptr().cast(), buf.len(), 0) }.is_null() {
        return Err(format!("read the key: {}", std::io::Error::last_os_error()).into());
    }
    let text = std::ffi::CStr::from_bytes_until_nul(&buf).map_err(|e| e.to_string())?;
    Ok(text
        .to_str()
        .map_err(|_| "this is not a valid key")?
        .trim()
        .to_string())
}

/// Read a line from the terminal without echo, on systems that lack `readpassphrase`. Ctrl-C ends the input
/// like Enter, and other signals are blocked until echo has been restored.
#[cfg(target_os = "linux")]
fn hidden(prompt: &str) -> Result<String, Fail> {
    let bad = |e: std::io::Error| Fail::from(format!("read the key: {e}"));
    const CTRL_C: u8 = 3;
    let (mut was, mut blocked): (libc::termios, libc::sigset_t) = unsafe { std::mem::zeroed() };
    if unsafe { libc::tcgetattr(0, &mut was) } != 0 {
        return Err(bad(std::io::Error::last_os_error()));
    }
    let mut quiet = was;
    quiet.c_lflag &= !(libc::ECHO | libc::ISIG);
    quiet.c_cc[libc::VEOL] = CTRL_C;
    let mut buf = [0u8; 1024];
    let read = unsafe {
        let mut all: libc::sigset_t = std::mem::zeroed();
        libc::sigfillset(&mut all);
        libc::sigprocmask(libc::SIG_BLOCK, &all, &mut blocked);
        let mut n = libc::tcsetattr(0, libc::TCSAFLUSH, &quiet) as isize;
        if n == 0 {
            eprint!("{prompt}");
            n = libc::read(0, buf.as_mut_ptr().cast(), buf.len());
        }
        let read = if n < 0 {
            Err(std::io::Error::last_os_error())
        } else {
            Ok(n as usize)
        };
        libc::tcsetattr(0, libc::TCSAFLUSH, &was);
        eprintln!();
        libc::sigprocmask(libc::SIG_SETMASK, &blocked, std::ptr::null_mut());
        read
    };
    let line = std::str::from_utf8(&buf[..read.map_err(bad)?])
        .map_err(|_| "this is not a valid key")?
        .trim();
    match line.bytes().any(|b| b.is_ascii_control()) {
        true => Err("nothing was saved".into()),
        false => Ok(line.to_string()),
    }
}

/// `skein login`: store a key, or run the sign-in program. Skein doesn't see what is entered there.
pub fn login(g: &Given) -> Result<i32, Fail> {
    let mut program = match g.operands[0].as_str() {
        "claude" => {
            let mut c = Command::new(
                installed_claude()
                    .ok_or("Claude Code is not installed; see claude.com/claude-code")?,
            );
            c.args(["auth", "login", "--claudeai"]);
            c
        }
        "chatgpt" => {
            let own = std::env::current_exe()
                .and_then(|p| p.canonicalize())
                .map_err(|e| e.to_string())?;
            let beside = own.with_file_name("skein-login");
            if !beside.is_file() {
                return Err(
                    format!("login/skein-login is not installed as {}", beside.display()).into(),
                );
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
            save_key(
                file,
                &read_secret("OpenRouter key, from openrouter.ai/settings/keys: ")?,
            )?;
            say(&format!("saved in {}\n", short(Path::new(file))))?;
            // Create a route for the key and print the status.
            config(g)?;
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
    if is_for_a_person() {
        config(g)?;
    }
    Ok(0)
}
