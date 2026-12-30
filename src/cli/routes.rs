//! Route files and provider sign-in status shared by CLI commands.

use super::error::Fail;
use super::files::names;
use super::paths::home;
use serde_json::{json, Value};
use skein::config::{day, Billing, RouteConfig};
use skein::events;
use skein::provider::models::SUBSCRIPTION_MODELS;
use skein::provider::{claude_code, responses};
use skein::role::{self, RouteReadiness};
use std::fs;
use std::path::{Path, PathBuf};

/// The path of the installed Claude Code. This is the symlink, because its target changes with
/// every update.
pub(super) fn installed_claude() -> Option<PathBuf> {
    let path = std::env::var_os("PATH").unwrap_or_default();
    let local_bin = home().ok().map(|h| h.join(".local/bin"));
    std::env::split_paths(&path)
        .chain(local_bin)
        .map(|dir| dir.join("claude"))
        .find(|p| p.is_absolute() && p.is_file())
}

/// Check that the files named in a route exist.
pub fn find_files(route: &RouteConfig) -> Result<(), String> {
    let gone = |file: &&String| !Path::new(file).is_file();
    if let Some(program) = route.claude_code.as_ref().filter(gone) {
        return Err(format!("Claude Code was not found at {program}"));
    }
    if route.claude_code.is_some() {
        claude_code::check_lockout()?;
    }
    match route.credential_file.as_ref().filter(gone) {
        Some(_) if route.billing == Billing::Subscription => Err(SIGN_IN.to_string()),
        Some(file) if file.ends_with("/.config/skein/openrouter.key") => {
            Err("save the key with: skein login openrouter".to_string())
        }
        Some(file) => Err(format!("the key file is missing: {file}")),
        None => Ok(()),
    }
}

/// The error for a subscription route whose sign-in file is missing.
const SIGN_IN: &str = "chatgpt_sign_in_required: sign in with: skein login chatgpt";
/// The description of the date at which the user confirmed that extra usage or credits are off.
pub(super) const DATE: &str =
    "YYYY-MM-DD, the date you confirmed that extra usage or credits are off";

/// Read a route file, or an empty value if it cannot be read.
pub fn read_route(routes: &Path, name: &str) -> Value {
    let text = fs::read_to_string(routes.join(format!("{name}.json"))).unwrap_or_default();
    serde_json::from_str(&text).unwrap_or_default()
}

/// Whether the sign-in file of a ChatGPT route exists. Always true for other routes.
pub(super) fn signed_in(route: &Value) -> bool {
    let file = route["credential_file"]
        .as_str()
        .filter(|_| route["billing"] == "subscription");
    file.is_none_or(|f| Path::new(f).is_file())
}

/// Why a route cannot be used, for display next to its name. A missing sign-in takes precedence
/// over the reason that the route itself reports.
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

/// The sign-in used by a subscription route. Routes with the same sign-in belong to the same
/// subscription.
pub(super) fn sign_in(route: &Value) -> Option<&str> {
    let on_a_plan = route["billing"] == "subscription";
    route["claude_code"]
        .as_str()
        .or(route["credential_file"].as_str())
        .filter(|_| on_a_plan)
}

/// The sort order for routes: the default model of each subscription first, other routes last.
pub(super) fn route_order(route: &Value) -> usize {
    SUBSCRIPTION_MODELS
        .iter()
        .position(|m| route["model"] == m.1)
        .unwrap_or(SUBSCRIPTION_MODELS.len())
}

/// Read a route file and check its local readiness without contacting a provider.
pub fn route_readiness(config: &Path, route: &str) -> RouteReadiness {
    match role::route_file(config, route) {
        Some(cfg) => role::check_route_readiness(config, &cfg),
        None => RouteReadiness::NotReady("route file can't be read".to_string()),
    }
}

/// Create a route for a subscription model. `reuse_settings`: copy the settings of an existing
/// route for that subscription.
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
            claude_code::route_template(model, &program, DATE)
        }
        None => responses::route_template(model, &config.join("chatgpt.json"), DATE),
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
