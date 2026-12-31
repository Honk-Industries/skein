//! Roles and routes, which are small configuration files written by the user.
//!
//! `roles/look.json` defines a prompt, a view, limits, and the routes that may receive the data.
//! `routes/luna.json` is a pinned configuration for reaching one model. Anything a command can read
//! may be sent to the route, so a role can use only the routes it names.
//!
//! A prompt can be stored next to the settings, in `roles/look.md`. A role can inherit from another
//! of the user's roles, including its permissions. Project roles and built-in roles always inherit
//! from one of the user's roles: they can define a prompt and suggest an effort, but cannot
//! determine who receives the data, what can be changed or how much can be spent.

pub use crate::config::DelegationStyle;
use crate::config::{
    validate_no_duplicate_json_keys, AuthorityConfig, Billing, Offer, RouteConfig, RunLimitsConfig,
    SpecialistOffer, StopConfig, ViewConfig,
};
use crate::events::{self, reworded};
use crate::provider::models::subscription_model;
use crate::run::{RunConfig, ViewSettings};
use crate::sandbox::{is_excluded, View, SANDBOX_AVAILABLE};
use crate::search::SearchService;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;
use std::fs::{self, File, OpenOptions};
use std::io::{self, ErrorKind, Read};
use std::os::fd::{AsRawFd, FromRawFd};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};

/// Limits in a role file, accepting both the older long names and the preset names.
#[derive(Debug, Default, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct RoleLimits {
    #[serde(default)]
    max_requests: Option<u32>,
    #[serde(default)]
    requests: Option<u32>,
    #[serde(default)]
    max_tool_calls: Option<u32>,
    #[serde(default)]
    commands: Option<u32>,
    #[serde(default)]
    max_wall_seconds: Option<u64>,
    #[serde(default)]
    seconds: Option<u64>,
    #[serde(default)]
    minutes: Option<u64>,
    #[serde(default)]
    command_seconds: Option<u64>,
    #[serde(default)]
    max_subagent_requests: Option<u32>,
    #[serde(default)]
    subagent_requests: Option<u32>,
    #[serde(default)]
    max_searches: Option<u32>,
    #[serde(default)]
    searches: Option<u32>,
    #[serde(default)]
    max_subagent_concurrency: Option<u32>,
    #[serde(default)]
    concurrency: Option<u32>,
}

impl RoleLimits {
    fn to_run(&self) -> RunLimitsConfig {
        let d = RunLimitsConfig::default();
        RunLimitsConfig {
            max_requests: self
                .requests
                .or(self.max_requests)
                .unwrap_or(d.max_requests),
            max_tool_calls: self
                .commands
                .or(self.max_tool_calls)
                .unwrap_or(d.max_tool_calls),
            max_wall_seconds: self
                .seconds
                .or_else(|| self.minutes.map(|m| m.saturating_mul(60)))
                .or(self.max_wall_seconds)
                .unwrap_or(d.max_wall_seconds),
            max_subagent_requests: self
                .subagent_requests
                .or(self.max_subagent_requests)
                .unwrap_or(d.max_subagent_requests),
            max_searches: self
                .searches
                .or(self.max_searches)
                .unwrap_or(d.max_searches),
            max_subagent_concurrency: self
                .concurrency
                .or(self.max_subagent_concurrency)
                .unwrap_or(d.max_subagent_concurrency),
        }
    }

    fn from_run(l: &RunLimitsConfig) -> Self {
        Self {
            max_requests: Some(l.max_requests),
            max_tool_calls: Some(l.max_tool_calls),
            max_wall_seconds: Some(l.max_wall_seconds),
            max_subagent_requests: Some(l.max_subagent_requests),
            max_searches: Some(l.max_searches),
            max_subagent_concurrency: Some(l.max_subagent_concurrency),
            ..Self::default()
        }
    }

    fn command_seconds(&self) -> Option<u64> {
        self.command_seconds
    }
}

/// A role file, as the user writes it. Every setting that is absent is inherited.
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct RoleFile {
    /// The role to inherit from. Unspecified settings are inherited, and the inherited prompt comes
    /// first.
    #[serde(default)]
    like: Option<String>,
    /// A description for the user. It is not sent to the model.
    #[serde(default)]
    about: Option<String>,
    /// The model preset for a new thread.
    #[serde(default)]
    model: Option<String>,
    /// Files: none, read or edit for the thread's directory.
    #[serde(default)]
    files: Option<String>,
    /// Additional readable directories.
    #[serde(default)]
    also_read: Option<Vec<String>>,
    /// Prompts a lead may choose for subagents.
    #[serde(default)]
    prompts: Option<Vec<String>>,
    /// The names of the routes this role can use. The first is the default unless `preferred_model`
    /// is set.
    #[serde(default)]
    routes: Option<Vec<String>>,
    /// Optional preferred route within `routes` (must be listed in `routes`).
    #[serde(default)]
    preferred_model: Option<String>,
    /// The routes the model can use for subagents. The default is the thread's own route and all
    /// routes that are not metered. An empty list disables subagents.
    #[serde(default)]
    subagents: Option<Vec<String>>,
    /// Specialist role names that this lead role is explicitly allowed to delegate to.
    #[serde(default)]
    delegate_roles: Option<Vec<String>>,
    /// Whether the model may automatically choose among `delegate_roles`. Defaults to true when
    /// `delegate_roles` is non-empty; set false to allow only explicit user selection (`-w`).
    #[serde(default)]
    auto_delegate: Option<bool>,
    /// How readily the lead delegates work to subagents.
    #[serde(default)]
    delegation: Option<DelegationStyle>,
    /// Explicit user opt-in list of project-defined role names (`.skein/roles`) allowed for
    /// delegation.
    #[serde(default)]
    allow_project_roles: Option<Vec<String>>,
    /// Whether subagents can read public web pages. Such subagents have no access to the user's
    /// files.
    #[serde(default)]
    web: Option<bool>,
    /// The search service that subagents can use, which receives their queries. Such subagents have
    /// no access to the user's files.
    #[serde(default)]
    search: Option<String>,
    /// Whether the model may pause a turn to ask the user a clarification question via `ask_user`.
    #[serde(default)]
    clarify: Option<bool>,
    /// External local stdio MCP servers authorized for this role (defined in
    /// `~/.config/skein/mcp/`).
    #[serde(default)]
    mcp: Option<Vec<String>>,
    /// Custom executable tools authorized for this role (defined in `~/.config/skein/tools/`).
    #[serde(default)]
    tools: Option<Vec<String>>,
    /// Whether new threads in this role persist deterministic local CLI tool guidance (default:
    /// true).
    #[serde(default)]
    tool_guidance: Option<bool>,
    /// The prompt, if it is written in this file rather than in the file beside it.
    #[serde(default)]
    system_prompt: Option<String>,
    /// The preferred reasoning effort, if the model supports it.
    #[serde(default)]
    effort: Option<String>,
    /// See `ViewConfig`. `"."` is the directory in which Skein is started. `null` removes an
    /// inherited view.
    #[serde(default, deserialize_with = "explicit_null")]
    view: Option<Option<ViewConfig>>,
    /// The limits for one turn.
    #[serde(default)]
    limits: Option<RoleLimits>,
    /// The spending threshold for metered routes.
    #[serde(default)]
    stop: Option<StopConfig>,
}

/// Distinguish an explicit `null` from a missing setting.
fn explicit_null<'de, D: Deserializer<'de>>(d: D) -> Result<Option<Option<ViewConfig>>, D::Error> {
    Option::deserialize(d).map(Some)
}

/// Where a role is defined.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum From {
    /// One of the user's own roles.
    User,
    /// A project's `.skein/roles` directory.
    Project,
    /// A role that Skein provides.
    Skein,
}

/// The origin of a role that is not the user's own. It is recorded in the thread, because a
/// different role with the same name but different permissions could appear later.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Origin {
    /// Where the role is defined.
    pub from: From,
    /// The user role that it inherits from.
    pub like: String,
}

impl Origin {
    /// The origin in words, for the user.
    pub fn words(of: Option<&Self>) -> String {
        match of {
            None => "your own".into(),
            Some(Self {
                from: From::Project,
                like,
            }) => format!("inherits from {like}, defined in this project"),
            Some(Self { like, .. }) => format!("inherits from {like}, built in"),
        }
    }
}

/// A role, including everything it inherits.
#[derive(Debug)]
pub struct Role {
    /// Where the role file is, which decides what it may grant.
    pub from: From,
    /// The user role that it inherits from, if any.
    pub like: Option<String>,
    /// The files that define the role, followed by those of the role it inherits from.
    pub files: Vec<PathBuf>,
    pub about: Option<String>,
    /// The routes this role can use. Anything a command can read may be sent to them.
    pub routes: Vec<String>,
    /// The route to use unless the user names another.
    pub preferred_model: Option<String>,
    pub effort: Option<String>,
    subagents: Option<Vec<String>>,
    /// The specialist roles that this lead may delegate to.
    pub delegate_roles: Vec<String>,
    /// Whether the model may choose a specialist role, rather than only the user.
    pub auto_delegate: bool,
    pub delegation: Option<DelegationStyle>,
    /// The project roles that the user has allowed for delegation in this project.
    pub allow_project_roles: Vec<String>,
    /// Whether subagents can read public web pages.
    pub web: bool,
    /// The search service that subagents can use.
    pub search: Option<String>,
    pub clarify: bool,
    /// The approved MCP servers.
    pub mcp: Vec<String>,
    /// The approved custom tools.
    pub tools: Vec<String>,
    /// Whether new threads receive the local CLI tool guidance.
    pub tool_guidance: bool,
    pub system_prompt: Option<String>,
    /// The role's own prompt, without the prompt of the role it inherits from.
    pub own_prompt: Option<String>,
    view: Option<ViewConfig>,
    limits: Option<RunLimitsConfig>,
    stop: Option<StopConfig>,
}

/// The built-in roles: name, settings (if any) and prompt. A user role with the same name takes
/// precedence.
const BUILT_IN: [(&str, Option<&str>, &str); 8] = crate::prompts::roles::BUILT_IN_ROLES;
/// The role for conversation. It has no file access, so it works in any directory.
pub const TALK: &str = crate::prompts::roles::TALK_ROLE;
/// The roles used when the user names none. A project cannot override them.
const DEFAULT_ROLES: [&str; 2] = [PLAIN, TALK];
/// The role from which roles without settings inherit.
pub const PLAIN: &str = crate::prompts::roles::DEFAULT_LOOK_ROLE;
/// The largest prompt file that a role may have.
const MAX_PROMPT_BYTES: u64 = 64 * 1024;

/// Names are used as file names, so only a restricted character set is allowed.
pub fn check_name(what: &str, name: &str) -> Result<(), String> {
    let plain = |b: u8| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-';
    if name.is_empty() || name.len() > 40 || name.starts_with('-') || !name.bytes().all(plain) {
        return Err(format!(
            "{what} {name:?}: use only lowercase letters, digits and hyphens"
        ));
    }
    Ok(())
}

/// A path for display, with the home directory abbreviated.
pub fn short(path: &Path) -> String {
    match std::env::var("HOME")
        .ok()
        .and_then(|h| path.strip_prefix(h).ok().map(Path::to_path_buf))
    {
        Some(rest) => format!("~/{}", rest.display()),
        None => path.display().to_string(),
    }
}

/// Suggest a route name only when the query matches exactly one candidate.
pub fn suggest_route(candidates: &[String], query: &str) -> Option<String> {
    let query = query.trim().to_ascii_lowercase();
    if query.is_empty() {
        return None;
    }
    if candidates.is_empty() {
        return None;
    }
    let candidates: Vec<&String> = candidates.iter().collect();
    let prefix: Vec<&String> = candidates
        .iter()
        .copied()
        .filter(|candidate| candidate.to_ascii_lowercase().starts_with(&query))
        .collect();
    if !prefix.is_empty() {
        return match prefix.as_slice() {
            [only] => Some((*only).clone()),
            _ => None,
        };
    }
    let token_matches = |candidate: &str| {
        candidate
            .split(['-', '_', '/', '.'])
            .map(|token| token.to_ascii_lowercase())
            .any(|token| token == query || token.starts_with(&query))
    };
    let tokens: Vec<&String> = candidates
        .iter()
        .copied()
        .filter(|candidate| token_matches(candidate))
        .collect();
    if !tokens.is_empty() {
        return match tokens.as_slice() {
            [only] => Some((*only).clone()),
            _ => None,
        };
    }
    let near: Vec<&String> = candidates
        .iter()
        .copied()
        .filter(|candidate| levenshtein(&candidate.to_ascii_lowercase(), &query) <= 2)
        .collect();
    match near.as_slice() {
        [only] => Some((*only).clone()),
        _ => None,
    }
}

/// The edit distance between two strings.
fn levenshtein(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    let mut previous: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.iter().enumerate() {
        let mut current = vec![i + 1; b.len() + 1];
        for (j, cb) in b.iter().enumerate() {
            let replace = previous[j] + usize::from(ca != cb);
            current[j + 1] = replace.min(previous[j + 1] + 1).min(current[j] + 1);
        }
        previous = current;
    }
    previous[b.len()]
}

/// An error that names an unknown route and, when unambiguous, suggests the closest one.
pub fn format_unknown_route(query: &str, candidates: &[String], context: &str) -> String {
    let suggestion = suggest_route(candidates, query);
    if candidates.is_empty() {
        return match suggestion {
            Some(did) => format!("no route named {query:?}; did you mean {did:?}?"),
            None => format!("no route named {query:?} ({context})"),
        };
    }
    match suggestion {
        Some(did) => format!(
            "no route named {query:?}; did you mean {did:?}? ({context}: {})",
            candidates.join(", ")
        ),
        None => format!(
            "no route named {query:?} ({context}: {})",
            candidates.join(", ")
        ),
    }
}

/// The names of the readable route configuration files in a Skein configuration directory.
fn configured_route_names(config: &Path) -> Vec<String> {
    let folder = config.join("routes");
    let entries = match fs::read_dir(&folder) {
        Ok(entries) => entries,
        Err(_) => return Vec::new(),
    };
    let mut names = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().is_some_and(|e| e == "json") {
            if let Some(name) = path.file_stem().and_then(|s| s.to_str()) {
                if route_file(config, name).is_some() {
                    names.push(name.to_string());
                }
            }
        }
    }
    names.sort();
    names
}

/// Why a view's directories may not be exposed, if any.
pub fn excluded_view_reason(view: &ViewSettings) -> Option<&'static str> {
    for folder in view.read.iter().chain(view.write.iter()) {
        if let Some(why) = crate::sandbox::exclusion_reason_for(Path::new(folder)) {
            return Some(why);
        }
    }
    None
}

/// Read and parse a role, route or search service file.
fn load<T: DeserializeOwned>(folder: &Path, kind: &str, name: &str) -> Result<T, String> {
    check_name(kind, name)?;
    // The directory for routes is plural, but the one for search services is not.
    let all = if kind == "route" { "routes" } else { kind };
    let file = folder.join(all).join(format!("{name}.json"));
    let raw = fs::read_to_string(&file).map_err(|e| match e.kind() {
        ErrorKind::NotFound => format!("there is no {kind} {name:?}: no file {}", short(&file)),
        _ => format!("{kind} {name:?}: {}: {e}", short(&file)),
    })?;
    parse(&raw).map_err(|e| reworded(&e, |e| format!("{kind} {name:?}: {}: {e}", short(&file))))
}

/// Parse a settings file, rejecting the names that older versions used.
fn parse<T: DeserializeOwned>(raw: &str) -> Result<T, String> {
    // The first pass reports syntax errors with their line. The second pass detects
    // duplicate names.
    let value = serde_json::from_str::<Value>(raw)
        .map_err(|error| plain(&error))
        .map_err(invalid)?;
    for (was, is_used, now) in [
        ("helpers", value.get("helpers").is_some(), "subagents"),
        (
            "max_helper_requests",
            value["limits"].get("max_helper_requests").is_some(),
            "max_subagent_requests",
        ),
    ] {
        if is_used {
            return Err(invalid(format!(
                "{was:?} is now called {now:?}; rename it in this file"
            )));
        }
    }
    validate_no_duplicate_json_keys(raw).map_err(invalid)?;
    serde_json::from_str(raw)
        .map_err(|e| plain(&e))
        .map_err(invalid)
}

/// Only the user can correct such a file, so user interfaces have to recognize this error.
fn invalid(error: String) -> String {
    format!("invalid_settings_file: {error}")
}

/// Describe an error in a settings file. The parser's own message lists every valid setting, which
/// obscures the relevant one.
pub fn plain(e: &serde_json::Error) -> String {
    let said = e.to_string();
    let said = said.rsplit_once(" at line ").map_or(said.as_str(), |s| s.0);
    let names: Vec<&str> = said.split('`').skip(1).step_by(2).collect();
    let what = match names.split_first() {
        Some((wrong, known)) if said.starts_with("unknown ") => {
            // The number of letters that differ.
            let off = |k: &str| wrong.len().max(k.len()) - common_affix_length(wrong, k);
            let near = known
                .iter()
                .min_by_key(|k| off(k))
                .filter(|k| off(k) <= 2 && off(k) * 2 <= k.len());
            let way = match near {
                Some(k) => format!("did you mean {k:?}?"),
                None if known.len() > 6 => "see skein(1) for the valid names".into(),
                None => format!("valid names: {}", known.join(", ")),
            };
            let kind = if said.starts_with("unknown field") {
                "setting"
            } else {
                "value"
            };
            format!("unknown {kind} {wrong:?}; {way}")
        }
        Some((one, _)) if said.starts_with("missing field") => {
            format!("the setting {one:?} is missing")
        }
        _ if said.starts_with("EOF") => "unexpected end of file".into(),
        _ => said
            .replace("invalid type: ", "")
            .replace("expected u64", "expected a whole number")
            .replace("expected a sequence", "expected a list in [ ]")
            .replace("expected a string", "expected a string in quotes"),
    };
    format!("line {}: {what}", e.line().max(1))
}

/// The combined length of the common prefix and suffix of two names.
fn common_affix_length(a: &str, b: &str) -> usize {
    let same = |n: usize, (x, y): (u8, u8)| if x == y { Ok(n + 1) } else { Err(n) };
    let start = a
        .bytes()
        .zip(b.bytes())
        .try_fold(0, same)
        .unwrap_or_else(|n| n);
    let suffix_limit = a.len().min(b.len()) - start;
    start
        + a.bytes()
            .rev()
            .zip(b.bytes().rev())
            .take(suffix_limit)
            .try_fold(0, same)
            .unwrap_or_else(|n| n)
}

/// The credential files of all routes and search services. An unreadable configuration file is an
/// error, because it could name a credential file that must be protected.
pub(crate) fn keys(config: &Path) -> Result<Vec<String>, String> {
    let mut all = keys_in(&config.join("routes"))?;
    let search = config.join("search");
    if search.exists() {
        all.extend(keys_in(&search)?);
    }
    Ok(all)
}

/// Like [`keys`], but returns an empty list only if the `routes` directory is genuinely absent
/// (`ErrorKind::NotFound`). Any metadata error (`EACCES`, a dangling symlink or another such
/// failure) or unreadable route or search configuration file fails closed.
pub(crate) fn keys_if_present(config: &Path) -> Result<Vec<String>, String> {
    let mut all = Vec::new();
    for dir in [config.join("routes"), config.join("search")] {
        match fs::symlink_metadata(&dir) {
            Ok(_) => all.extend(keys_in(&dir)?),
            Err(e) if e.kind() == ErrorKind::NotFound => {}
            Err(e) => {
                return Err(format!(
                    "can't determine which files contain keys: {}: {e}",
                    short(&dir)
                ));
            }
        }
    }
    Ok(all)
}

/// The credential files named by the configuration files in this directory. An unreadable file is
/// an error, because it could name a credential file that must be protected.
fn keys_in(folder: &Path) -> Result<Vec<String>, String> {
    let bad = |at: &Path, e: String| {
        reworded(&e, |e| {
            format!(
                "can't determine which files contain keys: {}: {e}",
                short(at)
            )
        })
    };
    let mut keys = Vec::new();
    for entry in fs::read_dir(folder).map_err(|e| bad(folder, e.to_string()))? {
        let file = entry.map_err(|e| bad(folder, e.to_string()))?.path();
        // Match the extension as a case-insensitive file system does.
        if file
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("json"))
        {
            let raw = fs::read_to_string(&file).map_err(|e| bad(&file, e.to_string()))?;
            let route: Value =
                serde_json::from_str(&raw).map_err(|e| bad(&file, invalid(plain(&e))))?;
            keys.extend(route["credential_file"].as_str().map(str::to_string));
        }
    }
    Ok(keys)
}

/// Find the project's `.skein/roles` directory, in `here` or in a parent directory within the same
/// repository.
fn project(here: &Path) -> Option<PathBuf> {
    let here = here.canonicalize().ok()?;
    let top = here
        .ancestors()
        .position(|d| d.join(".git").exists())
        .unwrap_or(0);
    here.ancestors()
        .take(top + 1)
        .map(|d| d.join(".skein/roles"))
        .find(|d| d.is_dir())
}

/// The canonical root directory of the project owning `.skein/roles` for `here`, if any.
pub fn project_root(here: &Path) -> Option<PathBuf> {
    let roles_dir = project(here)?;
    let root = roles_dir.parent()?.parent()?;
    root.canonicalize().ok()
}

/// Parse one project-scoped delegation opt-in entry `"<absolute-project-dir>:<role-name>"`.
pub fn parse_project_role_opt_in(entry: &str) -> Result<(&str, &str), String> {
    let Some((dir, role)) = entry.rsplit_once(':') else {
        return Err(format!(
            "allow_project_roles entry {entry:?} must be scoped to a project directory (\"/absolute/project/dir:role\")"
        ));
    };
    if dir.is_empty() || !Path::new(dir).is_absolute() || dir.bytes().any(|b| b.is_ascii_control())
    {
        return Err(format!(
            "allow_project_roles entry {entry:?} must begin with an absolute project directory path"
        ));
    }
    check_name("allow_project_roles", role)?;
    Ok((dir, role))
}

/// Format a canonical project-scoped opt-in entry for `role_name` inside `project_dir`.
pub fn format_project_role_opt_in(project_dir: &Path, role_name: &str) -> Result<String, String> {
    check_name("allow_project_roles", role_name)?;
    let canonical = project_dir
        .canonicalize()
        .map_err(|e| format!("project directory {}: {e}", short(project_dir)))?;
    let plain = crate::sandbox::plain_path(&canonical)?;
    Ok(format!("{plain}:{role_name}"))
}

/// Whether `role_name` defined by the project at `here` is explicitly opted in for delegation.
/// Matches ONLY when the entry's canonical project root equals the canonical root of the
/// `.skein/roles` directory governing `here`, so opting into a role in one repository never
/// authorizes another repository.
pub fn is_project_role_opted_in(
    allow_project_roles: &[String],
    role_name: &str,
    here: &Path,
) -> bool {
    let Some(active_root) = project_root(here) else {
        return false;
    };
    for entry in allow_project_roles {
        let Ok((dir, name)) = parse_project_role_opt_in(entry) else {
            continue;
        };
        if name != role_name {
            continue;
        }
        if let Ok(allowed_root) = Path::new(dir).canonicalize() {
            if allowed_root == active_root {
                return true;
            }
        }
    }
    false
}

/// Read a file of a role. A project's role must not be a symlink: it could point to a private file,
/// whose contents would be sent to the model.
fn text(file: &Path, from: From) -> Result<Option<String>, String> {
    let bad = |e: String| format!("{}: {e}", short(file));
    let opened = match from {
        From::Project => open_without_symlinks(file),
        // Avoid blocking if the path is a FIFO.
        _ => OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_NONBLOCK)
            .open(file),
    };
    let file_there = match opened {
        Err(e) if e.kind() == ErrorKind::NotFound && file.symlink_metadata().is_err() => {
            return Ok(None)
        }
        Err(e)
            if [libc::ELOOP, libc::ENOTDIR, libc::EMLINK]
                .map(Some)
                .contains(&e.raw_os_error()) =>
        {
            return Err(bad(
                "it is a symbolic link, which is not allowed for project roles".into(),
            ))
        }
        opened => opened.map_err(|e| bad(e.to_string()))?,
    };
    let mut words = String::new();
    let is_file = file_there
        .metadata()
        .map_err(|e| bad(e.to_string()))?
        .is_file();
    if is_file {
        file_there
            .take(MAX_PROMPT_BYTES + 1)
            .read_to_string(&mut words)
            .map_err(|e| bad(e.to_string()))?;
    }
    if !is_file || words.len() as u64 > MAX_PROMPT_BYTES {
        return Err(bad(format!(
            "it is not a regular file of at most {} kB",
            MAX_PROMPT_BYTES / 1024
        )));
    }
    Ok(Some(words))
}

/// Open `.skein/roles/NAME` below a directory, rejecting symlinks at each of the three steps.
/// Checking the path before opening it would allow a symlink to be inserted in between.
fn open_without_symlinks(file: &Path) -> io::Result<File> {
    let steps: Vec<_> = file.iter().collect();
    let (above, steps) = steps.split_at(steps.len() - 3);
    let mut at = File::open(above.iter().collect::<PathBuf>())?;
    for (i, step) in steps.iter().enumerate() {
        let name = std::ffi::CString::new(step.as_bytes())?;
        let folder = if i < 2 { libc::O_DIRECTORY } else { 0 };
        let how = libc::O_RDONLY | libc::O_NOFOLLOW | libc::O_NONBLOCK | libc::O_CLOEXEC | folder;
        at = match unsafe { libc::openat(at.as_raw_fd(), name.as_ptr(), how) } {
            -1 => return Err(io::Error::last_os_error()),
            fd => unsafe { File::from_raw_fd(fd) },
        };
    }
    Ok(at)
}

/// The contents of a role's files: settings, prompt and paths.
type Files = (Option<String>, Option<String>, Vec<PathBuf>);

/// The settings, prompt and paths of a role, or `None` if it has no file here.
fn files(folder: &Path, name: &str, from: From) -> Result<Option<Files>, String> {
    let [json, md] = ["json", "md"].map(|end| folder.join(format!("{name}.{end}")));
    // Project files supply only prompt text; a `.json` file is ignored with a visible notice.
    let (settings, words) = if from == From::Project {
        (None, text(&md, from)?)
    } else {
        (text(&json, from)?, text(&md, from)?)
    };
    let there = [
        settings.is_some().then_some(json),
        words.is_some().then_some(md),
    ]
    .into_iter()
    .flatten()
    .collect();
    Ok((settings.is_some() || words.is_some()).then_some((settings, words, there)))
}

/// Find the files of a role, in the order of precedence: the user's, the project's, then Skein's.
fn find(config: &Path, name: &str, here: &Path) -> Result<(From, Files), String> {
    check_name("role", name)?;
    let own = config.join("roles");
    let failed = |e: String| format!("role {name:?}: {e}");
    if let Some(files) = files(&own, name, From::User).map_err(failed)? {
        return Ok((From::User, files));
    }
    if let Some(folder) = project(here).filter(|_| !DEFAULT_ROLES.contains(&name)) {
        if let Some(files) = files(&folder, name, From::Project).map_err(failed)? {
            return Ok((From::Project, files));
        }
    }
    let ours = BUILT_IN
        .iter()
        .find(|s| s.0 == name)
        .filter(|_| own.join(format!("{PLAIN}.json")).exists());
    let ours = ours.ok_or_else(|| {
        let file = short(&own.join(format!("{name}.json")));
        format!("there is no role {name:?}: no file {file}")
    })?;
    Ok((
        From::Skein,
        (
            ours.1.map(str::to_string),
            Some(ours.2.to_string()),
            Vec::new(),
        ),
    ))
}

/// Split a prompt into its heading, which describes the role, and the text sent to the model.
fn heading(words: &str) -> (Option<String>, String) {
    let words = words.trim();
    match words
        .strip_prefix("# ")
        .map(|w| w.split_once('\n').unwrap_or((w, "")))
    {
        Some((first, rest)) => (Some(first.trim().to_string()), rest.trim().to_string()),
        None => (None, words.to_string()),
    }
}

/// Merge a role's own settings with its inherited settings. Limits and spending thresholds are
/// merged individually, so that a role can lower one limit without repeating every remaining limit.
fn merge_settings(like: &str, own: &str) -> Result<RoleFile, String> {
    let object = |raw: &str| serde_json::from_str::<Value>(raw).map_err(|e| plain(&e));
    let (mut all, own) = (object(like)?, object(own)?);
    for (key, new) in own.as_object().into_iter().flatten() {
        match (all.get_mut(key), new) {
            (Some(Value::Object(old)), Value::Object(new)) if key == "limits" || key == "stop" => {
                old.extend(new.clone());
            }
            _ => all[key.as_str()] = new.clone(),
        }
    }
    serde_json::from_value(all).map_err(|e| e.to_string())
}

/// The user role that determines which routes this role can use, and in which another route can be
/// allowed.
pub fn permission_source(config: &Path, name: &str, here: &Path) -> String {
    let own = fs::read_to_string(config.join(format!("roles/{name}.json"))).unwrap_or_default();
    let own: Value = serde_json::from_str(&own).unwrap_or_default();
    let like = || open(config, name, here).ok().and_then(|r| r.like);
    if own["routes"].is_array() {
        name.to_string()
    } else {
        like().unwrap_or_else(|| name.to_string())
    }
}

/// The roles that inherit from this one and are affected by changes to it.
pub fn followers(config: &Path, name: &str, here: &Path) -> Vec<String> {
    let mut all = self::all(config, here);
    all.retain(|n| {
        n != name && open(config, n, here).is_ok_and(|r| r.like.as_deref() == Some(name))
    });
    all
}

/// Load a role with its current settings, for use in the directory `here`.
pub fn open(config: &Path, name: &str, here: &Path) -> Result<Role, String> {
    build(config, name, find(config, name, here)?, None)
}

/// A user role as it would be with the given settings and prompt.
pub fn preview(
    config: &Path,
    name: &str,
    settings: &str,
    words: Option<String>,
) -> Result<Role, String> {
    check_name("role", name)?;
    let files = (
        Some(settings.to_string()),
        words,
        vec![config.join(format!("roles/{name}.json"))],
    );
    build(config, name, (From::User, files), None)
}

/// The first user role that inherits from this one, works now and would stop working with the given
/// settings, together with the reason. Project roles are not considered, so that a project cannot
/// prevent the user from changing a role.
pub fn role_broken_by(
    config: &Path,
    name: &str,
    settings: &str,
    here: &Path,
) -> Option<(String, String)> {
    let works = |f: &str, with| {
        let role = find(config, f, here).and_then(|found| build(config, f, found, with))?;
        Ok(role.from == From::User && settings_of(config, f, role, None, here).map(|_| true)?)
    };
    let mut all = followers(config, name, here)
        .into_iter()
        .filter(|f| works(f, None) == Ok(true));
    all.find_map(|f| works(&f, Some(settings)).err().map(|e| (f, e)))
}

/// Check whether a role would be usable with the given settings and prompt.
pub fn try_out(
    config: &Path,
    name: &str,
    settings: &str,
    words: Option<String>,
    here: &Path,
) -> Result<(), String> {
    settings_of(
        config,
        name,
        preview(config, name, settings, words)?,
        None,
        here,
    )
    .map(|_| ())
}

/// `instead` replaces the settings of the role that this one inherits from.
fn build(
    config: &Path,
    name: &str,
    found: (From, Files),
    instead: Option<&str>,
) -> Result<Role, String> {
    let (from, (settings, words, mut files)) = found;
    let words = words.or_else(|| {
        settings
            .as_deref()
            .filter(|_| from == From::User)
            .and_then(|s| default_prompt(name, s))
    });
    // Overriding only the prompt of a built-in role keeps its settings, so it does not grant file
    // access.
    let settings = settings.or_else(|| {
        base(name)
            .filter(|_| from != From::Project)
            .map(str::to_string)
    });
    let bad = |e: String| match files.first() {
        Some(file) => reworded(&e, |e| format!("role {name:?}: {}: {e}", short(file))),
        None => reworded(&e, |e| format!("role {name:?}: {e}")),
    };
    let mut own: RoleFile = settings
        .as_deref()
        .map_or(Ok(RoleFile::default()), parse)
        .map_err(bad)?;
    if let Some(files) = &own.files {
        if !["none", "read", "edit", "change"].contains(&files.as_str()) {
            return Err(bad(format!(
                "files must be none, read or edit, not {files:?}"
            )));
        }
    }
    let modern = own.model.is_some()
        || own.files.is_some()
        || own.also_read.is_some()
        || own.prompts.is_some();
    if modern && own.like.is_none() {
        own.like = Some(PLAIN.to_string());
    }
    if let Some(model) = own.model.clone() {
        own.routes = Some(vec![model.clone()]);
        own.preferred_model = Some(model);
    }
    let (title, told) = words.map_or((None, None), |w| {
        let (title, told) = heading(&w);
        (title, Some(told).filter(|t| !t.is_empty()))
    });
    if told.is_some() && own.system_prompt.is_some() {
        return Err(bad(format!(
            "the prompt is defined both here and in {name}.md; remove one of them"
        )));
    }
    let told = told.or(own.system_prompt.clone());
    let about = own.about.clone().or(title);
    if from != From::User {
        // Check the original JSON, because an explicit `null` would remove an inherited setting.
        let said: Value = settings
            .as_deref()
            .map_or(Ok(Value::Null), serde_json::from_str)
            .map_err(|e| bad(plain(&e)))?;
        let granted = |what: &str| {
            said.get(what)
                .is_some_and(|v| what != "view" || !v.is_null())
        };
        if let Some(what) = [
            "routes",
            "preferred_model",
            "subagents",
            "delegate_roles",
            "auto_delegate",
            "delegation",
            "allow_project_roles",
            "web",
            "search",
            "clarify",
            "mcp",
            "tools",
            "tool_guidance",
            "view",
            "stop",
        ]
        .into_iter()
        .find(|w| granted(w))
        {
            return Err(bad(format!(
                "a project role can't set {what:?}: only your own roles determine who receives the files, what can be \
                 changed and how much can be spent. Use \"like\" to inherit from one of them"
            )));
        }
    }
    let like = match (&own.like, &settings) {
        (Some(like), _) => Some(like.clone()),
        (None, None) => Some(PLAIN.to_string()),
        (None, Some(_)) if own.routes.is_some() => None,
        (None, Some(_)) => {
            return Err(bad(
                "specify \"routes\", or \"like\" with the name of another role".into(),
            ))
        }
    };
    let own_prompt = told.clone().filter(|t| !t.is_empty());
    let Some(like) = like else {
        return Ok(whole(own, told, about, from, None, files, own_prompt));
    };
    // Only one level of inheritance is allowed, so that permissions can be found in a single other
    // file.
    check_name("role", &like).map_err(bad)?;
    let none = || {
        bad(format!(
            "it inherits from {like:?}, which is not one of your roles"
        ))
    };
    let (settings_there, words_there, files_there) =
        self::files(&config.join("roles"), &like, From::User)?.ok_or_else(none)?;
    let base = instead
        .map(str::to_string)
        .or(settings_there)
        .ok_or_else(none)?;
    let there: RoleFile =
        parse(&base).map_err(|e| reworded(&e, |e| format!("role {like:?}: {e}")))?;
    let words_there = words_there.or_else(|| default_prompt(&like, &base));
    if there.like.is_some() || there.routes.is_none() {
        return Err(bad(format!(
            "it inherits from {like:?}, which itself inherits; name a role that defines \"routes\""
        )));
    }
    let mut file = merge_settings(&base, settings.as_deref().unwrap_or("{}")).map_err(bad)?;
    if own.routes.is_some() {
        let own_routes = file.routes.as_deref().unwrap_or(&[]);
        if own.subagents.is_none() {
            if let Some(sub) = &mut file.subagents {
                sub.retain(|r| own_routes.contains(r));
            }
        }
        if own.preferred_model.is_none()
            && file
                .preferred_model
                .as_ref()
                .is_some_and(|p| !own_routes.contains(p))
        {
            file.preferred_model = None;
        }
    }
    if from != From::User {
        let own_limits = file
            .limits
            .as_ref()
            .map(RoleLimits::to_run)
            .unwrap_or_default();
        let most = there
            .limits
            .as_ref()
            .map(RoleLimits::to_run)
            .unwrap_or_default();
        let clamped = RunLimitsConfig {
            max_requests: own_limits.max_requests.min(most.max_requests),
            max_tool_calls: own_limits.max_tool_calls.min(most.max_tool_calls),
            max_wall_seconds: own_limits.max_wall_seconds.min(most.max_wall_seconds),
            max_subagent_requests: own_limits
                .max_subagent_requests
                .min(most.max_subagent_requests),
            max_searches: own_limits.max_searches.min(most.max_searches),
            max_subagent_concurrency: own_limits
                .max_subagent_concurrency
                .min(most.max_subagent_concurrency),
        };
        file.limits = Some(RoleLimits::from_run(&clamped));
    }
    if modern && file.subagents.is_none() {
        file.subagents = Some(
            file.routes
                .as_ref()
                .and_then(|r| r.first())
                .cloned()
                .into_iter()
                .collect(),
        );
    }
    // A prompt written for a role with file access does not suit a conversation without it.
    let blind = name == TALK
        && from != From::Project
        && file.view.as_ref().is_none_or(Option::is_none)
        && there.view.is_some_and(|v| v.is_some());
    let first = words_there
        .map(|w| heading(&w).1)
        .filter(|w| !w.is_empty())
        .or(there.system_prompt);
    let first = first.filter(|_| !blind && from != From::Project);
    let joined = [first, told]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join("\n\n");
    files.extend(files_there);
    Ok(whole(
        file,
        Some(joined).filter(|t| !t.is_empty()),
        about,
        from,
        Some(like),
        files,
        own_prompt,
    ))
}

fn whole(
    file: RoleFile,
    system_prompt: Option<String>,
    about: Option<String>,
    from: From,
    like: Option<String>,
    files: Vec<PathBuf>,
    own_prompt: Option<String>,
) -> Role {
    let delegate_roles = file
        .delegate_roles
        .clone()
        .or_else(|| file.prompts.clone())
        .unwrap_or_default();
    let auto_delegate = file.auto_delegate.unwrap_or(!delegate_roles.is_empty());
    let mut view = file.view.flatten();
    let limits = file.limits.as_ref().map(RoleLimits::to_run);
    let command_seconds = file
        .limits
        .as_ref()
        .and_then(RoleLimits::command_seconds)
        .or_else(|| view.as_ref().map(|v| v.timeout_seconds))
        .unwrap_or(60);
    if let Some(files) = &file.files {
        if files == "none" {
            view = None;
        } else {
            let mut v = view.unwrap_or(ViewConfig {
                read: Vec::new(),
                write: Vec::new(),
                timeout_seconds: command_seconds,
                max_output_bytes: 16_384,
            });
            if !v.read.iter().any(|p| p == ".") {
                v.read.insert(0, ".".into());
            }
            if files == "edit" || files == "change" {
                if !v.write.iter().any(|p| p == ".") {
                    v.write.push(".".into());
                }
            } else {
                v.write.retain(|p| p != ".");
            }
            if let Some(t) = file.limits.as_ref().and_then(RoleLimits::command_seconds) {
                v.timeout_seconds = t;
            }
            if let Some(extra) = &file.also_read {
                for path in extra {
                    if !v.read.contains(path) {
                        v.read.push(path.clone());
                    }
                }
            }
            view = Some(v);
        }
    } else if let (Some(v), Some(extra)) = (&mut view, &file.also_read) {
        for path in extra {
            if !v.read.contains(path) {
                v.read.push(path.clone());
            }
        }
    }
    Role {
        from,
        like,
        files,
        about,
        routes: file.routes.unwrap_or_default(),
        preferred_model: file.preferred_model,
        effort: file.effort,
        subagents: file.subagents,
        delegate_roles,
        auto_delegate,
        delegation: file.delegation,
        allow_project_roles: file.allow_project_roles.unwrap_or_default(),
        web: file.web.unwrap_or(false),
        search: file.search,
        clarify: file.clarify.unwrap_or(false),
        mcp: file.mcp.unwrap_or_default(),
        tools: file.tools.unwrap_or_default(),
        tool_guidance: file.tool_guidance.unwrap_or(true),
        system_prompt,
        own_prompt,
        view,
        limits,
        stop: file.stop,
    }
}

/// The prompt of a role as stored in its file, for use as a template.
pub fn prompt_of(config: &Path, name: &str, here: &Path) -> Option<String> {
    find(config, name, here).ok()?.1 .1
}

/// The prompt of a built-in role for which the user has defined settings but no prompt. The prompt
/// of `talk` says that there is no file access, so it applies only in that case.
fn default_prompt(name: &str, settings: &str) -> Option<String> {
    let own: Value = serde_json::from_str(settings).ok()?;
    let fits = name != TALK || own.get("view").is_some_and(Value::is_null);
    built_in_prompt(name)
        .filter(|_| fits && own.get("system_prompt").is_none())
        .map(str::to_string)
}

/// The prompt of a built-in role, as Skein provides it.
pub fn built_in_prompt(name: &str) -> Option<&'static str> {
    BUILT_IN.iter().find(|s| s.0 == name).map(|s| s.2)
}

/// The default settings of a built-in role, which apply unless the user has overridden them.
pub fn base(name: &str) -> Option<&'static str> {
    BUILT_IN.iter().find(|s| s.0 == name)?.1
}

/// The role used when the user names none: `look`, or `talk` if the directory cannot be exposed to
/// commands.
pub fn default_role(config: &Path, here: &Path) -> &'static str {
    let view = |name| open(config, name, here).and_then(|r| r.view(here));
    let shut = view(PLAIN)
        .ok()
        .flatten()
        .is_some_and(|v| v.read.iter().any(|f| is_excluded(Path::new(f))));
    if shut && view(TALK).is_ok_and(|v| v.is_none()) {
        TALK
    } else {
        PLAIN
    }
}

/// The names of the user's own roles.
pub fn user_roles(config: &Path) -> Vec<String> {
    named(&config.join("roles"))
}

/// The names of the role files in this directory, without their extension.
fn named(folder: &Path) -> Vec<String> {
    let files = fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path());
    let ours = files.filter(|p| p.extension().is_some_and(|e| e == "json" || e == "md"));
    let mut names: Vec<String> = ours
        .filter_map(|p| Some(p.file_stem()?.to_str()?.to_string()))
        .collect();
    names.sort();
    names.dedup();
    names
}

/// The names of prompt files in a project's role directory (only `.md` files are offered).
fn named_prompts(folder: &Path) -> Vec<String> {
    let files = fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path());
    let mut names: Vec<String> = files
        .filter(|p| p.extension().is_some_and(|e| e == "md"))
        .filter_map(|p| Some(p.file_stem()?.to_str()?.to_string()))
        .collect();
    names.sort();
    names.dedup();
    names
}

/// The `.json` role files in a project's role directory, which are ignored.
pub fn ignored_project_files(here: &Path) -> Vec<String> {
    let Some(folder) = project(here) else {
        return Vec::new();
    };
    let mut names: Vec<String> = fs::read_dir(&folder)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "json"))
        .filter_map(|p| p.file_name()?.to_str().map(str::to_string))
        .collect();
    names.sort();
    names
}

/// The names of all roles available in this directory: the user's, the project's and the built-in
/// ones.
pub fn all(config: &Path, here: &Path) -> Vec<String> {
    let mut all = user_roles(config);
    let ours = BUILT_IN
        .iter()
        .filter(|_| config.join(format!("roles/{PLAIN}.json")).exists());
    let mut theirs = project(here).map_or(Vec::new(), |p| named_prompts(&p));
    // Skip project roles that cannot be selected because of their name. The name is untrusted text.
    theirs.retain(|n| !DEFAULT_ROLES.contains(&n.as_str()) && check_name("role", n).is_ok());
    for name in theirs.into_iter().chain(ours.map(|s| s.0.to_string())) {
        if !all.contains(&name) {
            all.push(name);
        }
    }
    all
}

/// One candidate definition layer for a role name, in precedence order (user > project > built-in).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoleSourceLayer {
    /// Where this layer is defined.
    pub from: From,
    /// Whether this layer supplies the role.
    pub active: bool,
    /// The files of this layer.
    pub files: Vec<PathBuf>,
    /// Why the layer does not apply, for display.
    pub note: Option<String>,
}

/// Inspect all definition layers for `name` (user, project, built-in) in precedence order.
pub fn precedence_layers(config: &Path, name: &str, here: &Path) -> Vec<RoleSourceLayer> {
    if check_name("role", name).is_err() {
        return Vec::new();
    }
    let mut layers = Vec::new();
    let mut has_active = false;
    let own = config.join("roles");
    let has_user_files = ["json", "md"]
        .into_iter()
        .map(|ext| own.join(format!("{name}.{ext}")))
        .filter(|p| p.symlink_metadata().is_ok())
        .collect::<Vec<_>>();
    if !has_user_files.is_empty() {
        layers.push(RoleSourceLayer {
            from: From::User,
            active: true,
            files: has_user_files,
            note: None,
        });
        has_active = true;
    }
    if let Some(proj) = project(here) {
        let proj_files = ["md"]
            .into_iter()
            .map(|ext| proj.join(format!("{name}.{ext}")))
            .filter(|p| p.symlink_metadata().is_ok())
            .collect::<Vec<_>>();
        if !proj_files.is_empty() {
            let blocked_default = DEFAULT_ROLES.contains(&name);
            let active = !has_active && !blocked_default;
            let note = if blocked_default {
                Some("ignored: projects cannot override default roles look and talk".into())
            } else if has_active {
                Some("shadowed by your role".into())
            } else {
                None
            };
            if active {
                has_active = true;
            }
            layers.push(RoleSourceLayer {
                from: From::Project,
                active,
                files: proj_files,
                note,
            });
        }
    }
    if BUILT_IN.iter().any(|s| s.0 == name) && own.join(format!("{PLAIN}.json")).exists() {
        let active = !has_active;
        let note = if has_active {
            Some("shadowed by higher-precedence role".into())
        } else {
            None
        };
        layers.push(RoleSourceLayer {
            from: From::Skein,
            active,
            files: Vec::new(),
            note,
        });
    }
    layers
}

/// The names of the routes a role can use, in order of preference.
pub fn routes(config: &Path, role: &str, here: &Path) -> Result<Vec<String>, String> {
    open(config, role, here).map(|r| r.routes)
}

/// Compute the intersection of two lists of canonical directory paths.
/// A path is retained when it is equal to or nested inside a directory permitted by the other set.
pub fn intersect_canonical_paths(parent: &[String], specialist: &[String]) -> Vec<String> {
    let covers = |allowed: &[String], candidate: &str| {
        let cand_path = Path::new(candidate);
        allowed
            .iter()
            .any(|dir| cand_path.starts_with(Path::new(dir)))
    };
    let mut out = Vec::new();
    for path in parent {
        if covers(specialist, path) && !out.contains(path) {
            out.push(path.clone());
        }
    }
    for path in specialist {
        if covers(parent, path) && !out.contains(path) {
            out.push(path.clone());
        }
    }
    out
}

impl Role {
    /// The effective delegation style for this role, using the role's name when it has no explicit
    /// setting.
    pub fn effective_delegation(&self, name: &str) -> DelegationStyle {
        self.delegation
            .unwrap_or_else(|| DelegationStyle::default_for_role(name))
    }

    /// The preferred default route for this role: `preferred_model` if set, otherwise `routes[0]`.
    pub fn default_route(&self) -> Option<&str> {
        self.preferred_model
            .as_deref()
            .or_else(|| self.routes.first().map(String::as_str))
    }

    /// Source label for human and structured display.
    pub fn source_label(&self) -> &'static str {
        match self.from {
            From::User => "user",
            From::Project => "project",
            From::Skein => "built-in",
        }
    }

    /// Where the role is defined and which role it inherits from.
    pub fn origin(&self) -> String {
        match (self.origin_of(), &self.like) {
            (Some(o), _) => Origin::words(Some(&o)),
            (None, like) => like
                .as_ref()
                .map_or(String::new(), |l| format!("inherits from {l}")),
        }
    }

    /// The origin of the role, unless it is one of the user's own.
    fn origin_of(&self) -> Option<Origin> {
        let like = self.like.clone().filter(|_| self.from != From::User)?;
        Some(Origin {
            from: self.from,
            like,
        })
    }

    /// The view, with `"."` resolved to the current directory.
    fn view(&self, here: &Path) -> Result<Option<ViewConfig>, String> {
        let mut view = self.view.clone();
        let home = std::env::var("HOME").ok();
        for path in view
            .iter_mut()
            .flat_map(|config| config.read.iter_mut().chain(&mut config.write))
        {
            if *path == "." {
                *path = here
                    .to_str()
                    .ok_or("the path of this directory is not valid UTF-8")?
                    .to_string();
            } else if let Some(rest) = path.strip_prefix("~/") {
                if let Some(home) = &home {
                    *path = format!("{home}/{rest}");
                }
            }
        }
        Ok(view)
    }

    /// Whether the model can start subagents of any kind.
    pub fn can_start_subagents(&self) -> bool {
        self.view.is_some() || self.subagents_can_go_online()
    }

    /// Whether subagents can use the web or search. Downloaded pages are examined with sandboxed
    /// commands, so this requires a system where sandboxing is available.
    pub fn subagents_can_go_online(&self) -> bool {
        SANDBOX_AVAILABLE && (self.web || self.search.is_some())
    }

    /// Whether this role, in this directory, has no local file access because the directory is
    /// excluded, and can still delegate to web or search subagents.
    pub fn is_web_only_here(&self, here: &Path) -> bool {
        let Ok(Some(view)) = self.view(here) else {
            return false;
        };
        if !view.write.is_empty() {
            return false;
        }
        excluded_view_reason(&ViewSettings::from(view)).is_some() && self.subagents_can_go_online()
    }

    /// A description of the role's access in a directory where it runs without local files but with
    /// web subagents.
    pub fn web_only_here_description(&self, here: &Path) -> Option<&'static str> {
        if !self.is_web_only_here(here) {
            return None;
        }
        let why = self
            .view(here)
            .ok()
            .flatten()
            .and_then(|view| excluded_view_reason(&ViewSettings::from(view)));
        Some(if why.is_some_and(|why| why.contains("home")) {
            "no local files here (home directory excluded; web subagents only)"
        } else {
            "no local files here (Skein directory excluded; web subagents only)"
        })
    }

    /// Why commands in this role cannot run in the current directory, if so.
    pub fn blocked_reason(&self, config: &Path, here: &Path) -> Option<String> {
        if self.is_web_only_here(here) {
            return None;
        }
        let open = |v: ViewConfig| {
            let mut settings = ViewSettings::from(v);
            settings.keys = keys(config)?;
            View::open(&settings, None)
        };
        let why = self
            .view(here)
            .and_then(|v| v.map(open).transpose())
            .err()?;
        Some(events::plain(&why).replace(
            &format!("view directory {:?}", here.display().to_string()),
            "this directory",
        ))
    }

    /// A role that allows nothing, for comparison.
    pub fn without_permissions() -> Self {
        whole(
            RoleFile::default(),
            None,
            None,
            From::User,
            None,
            Vec::new(),
            None,
        )
    }

    /// The settings that the role defines itself, for editing: view, limits, spending thresholds
    /// and subagents.
    pub fn parts(
        &self,
    ) -> (
        Option<&ViewConfig>,
        RunLimitsConfig,
        StopConfig,
        Option<&[String]>,
    ) {
        let (limits, stop) = (
            self.limits.clone().unwrap_or_default(),
            self.stop.clone().unwrap_or_default(),
        );
        (self.view.as_ref(), limits, stop, self.subagents.as_deref())
    }

    /// The routes that subagents could use if the thread itself uses `own`. Empty if the model cannot
    /// start subagents.
    pub fn subagent_routes(&self, config: &Path, own: &str) -> Vec<String> {
        if !self.can_start_subagents() {
            return Vec::new();
        }
        let (included, excluded) = offers(config, self, own);
        let mut routes: Vec<String> = included.into_iter().map(|o| o.route).collect();
        routes.extend(excluded.into_iter().map(|(route, _)| route));
        routes
    }

    /// The role's authority as a typed access value, for one comparison with another role.
    pub fn access(&self, config: &Path, here: &Path) -> Result<crate::access::Access, String> {
        let (view, limits, stop, _) = self.parts();
        let here = here
            .to_str()
            .ok_or("the path of this directory is not valid UTF-8")?
            .to_string();
        let path = |p: &String| if p == "." { here.clone() } else { p.clone() };
        let (reads, writes) = match view {
            Some(v) => (
                v.read.iter().map(path).collect(),
                v.write.iter().map(path).collect(),
            ),
            None => (Vec::new(), Vec::new()),
        };
        let search = self
            .search
            .as_ref()
            .map(|name| search_file(config, name).map(Box::new))
            .transpose()?;
        Ok(crate::access::Access {
            reads,
            writes,
            web: false,
            search: None,
            subagent_web: self.web,
            subagent_search: search,
            mcp: self.mcp.clone(),
            tools: self.tools.clone(),
            subagent_models: Vec::new(),
            limits,
            stop,
            command_seconds: view.map_or(60, |v| v.timeout_seconds),
            max_output_bytes: view.map_or(16_384, |v| v.max_output_bytes),
        })
    }

    /// A description of the role's file access.
    pub fn reach(&self) -> String {
        let here = |all: &[String]| -> Vec<String> {
            all.iter()
                .map(|f| {
                    if f == "." {
                        "this directory".into()
                    } else {
                        short(Path::new(f))
                    }
                })
                .collect()
        };
        self.view.as_ref().map_or_else(
            || reach(&[], &[]),
            |v| reach(&here(&v.read), &here(&v.write)),
        )
    }

    /// A one-line summary: purpose, file access and routes. If the role has no description, its
    /// prompt is included. Text from a project role is quoted, so that it cannot be mistaken for
    /// information from Skein.
    pub fn summary(&self, config: &Path, here: &Path) -> String {
        let told = self.system_prompt.clone().filter(|_| self.about.is_none());
        let (mut about, mut told) = (self.about.clone(), told);
        if self.from == From::Project {
            told = about
                .take()
                .or(told)
                .map(|t| format!("“{}”", t.replace(['“', '”'], "'")));
        }
        let reach = match self.web_only_here_description(here) {
            Some(what) => what.to_string(),
            None => match self.blocked_reason(config, here) {
                Some(why) => format!("{}, but not here: {why}", self.reach()),
                None => self.reach(),
            },
        };
        let out = match (self.web, &self.search) {
            _ if !self.subagents_can_go_online() => None,
            (false, None) => None,
            (true, None) => Some("subagents can read public pages".to_string()),
            (false, Some(who)) => Some(format!("subagents can search with {who}")),
            (true, Some(who)) => Some(format!(
                "subagents can search with {who} and read public pages"
            )),
        };
        let parts = [
            about,
            Some(reach),
            out,
            Some(self.routes.join(", ")),
            Some(self.origin()),
            told,
        ];
        parts
            .into_iter()
            .flatten()
            .filter(|p| !p.is_empty())
            .collect::<Vec<_>>()
            .join(" · ")
    }
}

/// Describes the access of a web subagent.
pub const ON_THE_WEB: &str = "reads public pages, no access to your files";

/// Describes the access of a search subagent. `who` is the name of the service.
pub fn outside(opens: bool, who: &str) -> String {
    let pages = if opens { ", reads public pages" } else { "" };
    format!("searches with {who}{pages}, no access to your files")
}

/// A description of file access.
pub fn reach(reads: &[String], writes: &[String]) -> String {
    let read = reads
        .iter()
        .filter(|r| !writes.contains(r))
        .cloned()
        .collect::<Vec<_>>()
        .join(", ");
    let write = writes.join(", ");
    match (read.is_empty(), write.is_empty()) {
        (true, true) => "no file access".to_string(),
        (false, true) => format!("can read {read}"),
        (true, false) => format!("can change {write}"),
        (false, false) => format!("can read {read} · can change {write}"),
    }
}

/// Load a route from its file. The context size of subscription models is known without it.
fn load_route(folder: &Path, name: &str) -> Result<RouteConfig, String> {
    let mut route: RouteConfig = load(folder, "route", name)?;
    if route.billing == Billing::Subscription {
        route.context_tokens = route
            .context_tokens
            .or(subscription_model(&route.model).map(|m| m.2));
    }
    Ok(route)
}

/// Load a search service from its file.
pub fn search_file(folder: &Path, name: &str) -> Result<SearchService, String> {
    let mut found: SearchService = load(folder, "search", name)?;
    let bad = |e: String| format!("search {name:?}: {e}");
    if !found.name.is_empty() {
        return Err(bad(
            "remove \"name\"; the name is taken from the file name".into()
        ));
    }
    found.check().map_err(bad)?;
    found.name = name.to_string();
    Ok(found)
}

/// Load a route from its file, or return `None` if it cannot be read.
pub fn route_file(folder: &Path, route: &str) -> Option<RouteConfig> {
    load_route(folder, route).ok()
}

/// Load a route and apply the preferences of a role.
pub fn route_in(folder: &Path, route: &str, role: &str, here: &Path) -> Option<RouteConfig> {
    let mut file = route_file(folder, route)?;
    // If the role cannot be loaded, the result would be misleading, for example by reporting a
    // change that did not happen.
    apply_preferred_effort(&mut file, open(folder, role, here).ok()?.effort.as_deref());
    Some(file)
}

/// Apply the preferred effort of a role if the model supports it. Otherwise it is ignored.
fn apply_preferred_effort(route: &mut RouteConfig, effort: Option<&str>) {
    if let Some(effort) = effort.filter(|e| route.levels().iter().any(|l| l == e)) {
        route.reasoning_effort = Some(effort.to_string());
    }
}

/// What local checks say about whether a route can be used. Remote account or balance status cannot
/// be verified without a live request and is therefore never guessed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RouteReadiness {
    /// Local checks pass and no remote check is needed (for example, a local route) or a cached
    /// account verification succeeded.
    Ready,
    /// Known unready from concrete local evidence: missing key or token, bad permissions, expired
    /// sign-in without renewal, missing binary, lockout, or an unconfirmed subscription route.
    NotReady(String),
    /// Local files and permissions are valid, but remote provider, account or plan status cannot be
    /// verified offline without a live request.
    UnverifiableOffline(String),
}

impl RouteReadiness {
    /// Whether local evidence shows that the route cannot be used.
    pub fn is_known_unready(&self) -> bool {
        matches!(self, Self::NotReady(_))
    }

    /// The readiness as a stable name, for structured output.
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Ready => "ready",
            Self::NotReady(_) => "not_ready",
            Self::UnverifiableOffline(_) => "unverifiable_offline",
        }
    }

    /// The reason, when the route is not ready.
    pub fn note(&self) -> Option<&str> {
        match self {
            Self::Ready => None,
            Self::NotReady(note) | Self::UnverifiableOffline(note) => Some(note),
        }
    }
}

/// Whether the account of a subscription is known from the saved model list, which shows that the
/// model is offered to this account.
fn cached_account_has_model(config: &Path, model: &str) -> bool {
    let Some(file) = config
        .parent()
        .and_then(Path::parent)
        .map(|home| home.join(".local/state/skein/models.json"))
    else {
        return false;
    };
    let saved = crate::provider::models::saved_models(&file);
    saved
        .get(&crate::provider::models::SubscriptionService::of(model))
        .is_some_and(|account| account.models.iter().any(|m| m.model == model))
}

/// Check route readiness using only local evidence. Never contacts a provider.
pub fn check_route_readiness(config: &Path, cfg: &RouteConfig) -> RouteReadiness {
    // Validate the route structure first, using the same checks as a run configuration.
    let template = RunConfig {
        route: cfg.clone(),
        system_prompt: None,
        authority: AuthorityConfig::default(),
        view: None,
        limits: None,
        stop: None,
        subagents: Vec::new(),
        specialists: Vec::new(),
        delegate_roles: Vec::new(),
        auto_delegate: false,
        delegation: None,
        allow_project_roles: Vec::new(),
        subagent: false,
        web: false,
        search: None,
        pages: None,
        clarify: false,
        mcp: Vec::new(),
        custom_tools: Vec::new(),
        tool_guidance_enabled: false,
        tool_guidance: None,
        config_dir: None,
        origin: None,
        view_notice: None,
        excluded_subagent_routes: Vec::new(),
    };
    if let Err(e) = template.validate() {
        return RouteReadiness::NotReady(e);
    }
    if cfg.claude_code.is_some() {
        if let Some(program) = cfg.claude_code.as_deref() {
            if !Path::new(program).is_file() {
                return RouteReadiness::NotReady(format!("Claude Code was not found at {program}"));
            }
        }
        if let Err(e) = crate::provider::claude_code::check_lockout() {
            return RouteReadiness::NotReady(e);
        }
        if let Err(e) = crate::provider::claude_code::validate_route(cfg) {
            return RouteReadiness::NotReady(e);
        }
        if cached_account_has_model(config, &cfg.model) {
            RouteReadiness::Ready
        } else {
            RouteReadiness::UnverifiableOffline(
                "subscription plan not verified offline".to_string(),
            )
        }
    } else if cfg.billing == Billing::Subscription {
        if let Err(e) = crate::provider::responses::validate_subscription_route(cfg) {
            return RouteReadiness::NotReady(e);
        }
        let file = cfg.credential_file.as_deref().unwrap_or("");
        if file.is_empty() || !Path::new(file).is_file() {
            return RouteReadiness::NotReady(
                "chatgpt_sign_in_required: sign in with: skein login chatgpt".to_string(),
            );
        }
        if let Err(e) = crate::provider::chatgpt_auth::check_stored_readiness(file) {
            return RouteReadiness::NotReady(e);
        }
        if cached_account_has_model(config, &cfg.model) {
            RouteReadiness::Ready
        } else {
            RouteReadiness::UnverifiableOffline("account status not verified offline".to_string())
        }
    } else if cfg.billing == Billing::Metered {
        if let Some(path) = cfg.credential_file.as_deref() {
            if !Path::new(path).exists() {
                if Path::new(path)
                    .file_name()
                    .is_some_and(|name| name == "openrouter.key")
                {
                    return RouteReadiness::NotReady(
                        "save the key with: skein login openrouter".to_string(),
                    );
                }
                return RouteReadiness::NotReady(format!("the key file is missing: {path}"));
            }
            if let Err(e) = crate::credential::read_key(path) {
                return RouteReadiness::NotReady(e);
            }
        }
        RouteReadiness::UnverifiableOffline("API key and balance not verified offline".to_string())
    } else {
        if let Some(path) = cfg.credential_file.as_deref() {
            if let Err(e) = crate::credential::read_key(path) {
                return RouteReadiness::NotReady(e);
            }
        }
        RouteReadiness::Ready
    }
}

/// The routes available for subagents of a thread that uses `own`, with the descriptions given to
/// the model. Unreadable routes are omitted, and routes that local checks show to be unready are
/// excluded with the reason.
fn offers(folder: &Path, file: &Role, own: &str) -> (Vec<Offer>, Vec<(String, String)>) {
    let all = file.subagents.as_ref().unwrap_or(&file.routes).iter();
    let mut offers = Vec::new();
    let mut excluded = Vec::new();
    for name in all {
        let Some(route) = route_file(folder, name) else {
            continue;
        };
        // Metered routes other than the thread's own require explicit permission in the role.
        if file.subagents.is_none() && name != own && route.spends_money() {
            continue;
        }
        let readiness = check_route_readiness(folder, &route);
        if let RouteReadiness::NotReady(reason) = readiness {
            excluded.push((name.clone(), reason));
            continue;
        }
        let known = subscription_model(&route.model)
            .filter(|_| route.billing == Billing::Subscription)
            .map(|m| m.3);
        let paid = match (route.billing, &route.price) {
            (Billing::Metered, Some(p)) => Some(p.for_models()),
            (Billing::Metered, None) => {
                Some(crate::prompts::tools::METERED_MODEL_OFFER_LABEL.into())
            }
            (Billing::Local, _) => Some(crate::prompts::tools::LOCAL_MODEL_OFFER_LABEL.into()),
            (Billing::Subscription, _) => Some("subscription".into()),
        };
        let levels = route.levels();
        let efforts = (!levels.is_empty()).then(|| format!("effort {}", levels.join("/")));
        let words = [
            Some(route.model.clone()),
            route.good_for.clone().or(known.map(Into::into)),
            paid,
            efforts,
        ];
        offers.push(Offer {
            route: name.clone(),
            words: words.into_iter().flatten().collect::<Vec<_>>().join("; "),
        });
    }
    (offers, excluded)
}

/// The offers for an explicit list of subagent models recorded in a thread.
pub fn offers_for(
    folder: &Path,
    models: &[String],
    own: &str,
) -> (Vec<Offer>, Vec<(String, String)>) {
    let mut offers = Vec::new();
    let mut excluded = Vec::new();
    for name in models {
        let Some(route) = route_file(folder, name) else {
            continue;
        };
        let readiness = check_route_readiness(folder, &route);
        if let RouteReadiness::NotReady(reason) = readiness {
            excluded.push((name.clone(), reason));
            continue;
        }
        let known = subscription_model(&route.model)
            .filter(|_| route.billing == Billing::Subscription)
            .map(|m| m.3);
        let paid = match (route.billing, &route.price) {
            (Billing::Metered, Some(p)) => Some(p.for_models()),
            (Billing::Metered, None) => {
                Some(crate::prompts::tools::METERED_MODEL_OFFER_LABEL.into())
            }
            (Billing::Local, _) => Some(crate::prompts::tools::LOCAL_MODEL_OFFER_LABEL.into()),
            (Billing::Subscription, _) => Some("subscription".into()),
        };
        let levels = route.levels();
        let efforts = (!levels.is_empty()).then(|| format!("effort {}", levels.join("/")));
        let words = [
            Some(route.model.clone()),
            route.good_for.clone().or(known.map(Into::into)),
            paid,
            efforts,
        ];
        offers.push(Offer {
            route: name.clone(),
            words: words.into_iter().flatten().collect::<Vec<_>>().join("; "),
        });
    }
    let _ = own;
    (offers, excluded)
}

/// Evaluate whether a named specialist role can be delegated to by `lead` under
/// `lead_subagent_routes`, returning either the resolved `SpecialistOffer` (intersection of parent
/// permissions, specialist restrictions, and user delegation policy) or a concise human-readable
/// reason why it is ineligible.
pub fn evaluate_specialist(
    folder: &Path,
    lead: &Role,
    lead_subagent_routes: &[Offer],
    specialist_name: &str,
    here: &Path,
) -> Result<SpecialistOffer, String> {
    let spec = open(folder, specialist_name, here).map_err(|e| events::plain(&e).to_string())?;
    if spec.from == From::Project
        && !is_project_role_opted_in(&lead.allow_project_roles, specialist_name, here)
    {
        return Err(format!(
            "project role requires explicit project-scoped opt-in (allow_project_roles={specialist_name})"
        ));
    }
    if let Some(pref) = &spec.preferred_model {
        if !spec.routes.contains(pref) {
            return Err(format!(
                "preferred_model {pref:?} is not one of its allowed routes"
            ));
        }
    }
    // Eligible routes are the intersection of parent-allowed subagent routes and specialist-allowed
    // routes.
    let mut eligible_routes = Vec::new();
    let preferred_in_spec = spec.default_route().map(str::to_string);
    if let Some(pref) = &preferred_in_spec {
        if lead_subagent_routes.iter().any(|o| o.route == *pref)
            && spec.routes.contains(pref)
            && !eligible_routes.contains(pref)
        {
            eligible_routes.push(pref.clone());
        }
    }
    for route_name in &spec.routes {
        if lead_subagent_routes.iter().any(|o| o.route == *route_name)
            && !eligible_routes.contains(route_name)
        {
            eligible_routes.push(route_name.clone());
        }
    }
    eligible_routes.retain(|name| {
        route_file(folder, name)
            .is_some_and(|route| !check_route_readiness(folder, &route).is_known_unready())
    });
    if eligible_routes.is_empty() {
        return Err("shares no allowed subagent routes with this lead".to_string());
    }
    let preferred_route = preferred_in_spec
        .filter(|p| eligible_routes.contains(p))
        .or_else(|| eligible_routes.first().cloned());

    let lead_view = lead.view(here).ok().flatten();
    let spec_view = spec.view(here).ok().flatten();
    let canonicalize_list = |paths: &[String]| -> Vec<String> {
        paths
            .iter()
            .filter_map(|p| {
                fs::canonicalize(p)
                    .ok()
                    .and_then(|c| crate::sandbox::plain_path(&c).ok())
            })
            .collect()
    };
    let (can_read, can_write) = match (&lead_view, &spec_view) {
        (Some(lv), Some(sv)) => {
            let l_reads = canonicalize_list(&lv.read);
            let s_reads = canonicalize_list(&sv.read);
            let can_read = !intersect_canonical_paths(&l_reads, &s_reads).is_empty();
            let l_writes = canonicalize_list(&lv.write);
            let s_writes = canonicalize_list(&sv.write);
            let can_write = can_read && !intersect_canonical_paths(&l_writes, &s_writes).is_empty();
            (can_read, can_write)
        }
        _ => (false, false),
    };
    let web = SANDBOX_AVAILABLE && lead.web && spec.web;
    let search = SANDBOX_AVAILABLE && lead.search.is_some() && lead.search == spec.search;
    if !can_read && !web && !search {
        return Err("has no file, web, or search capabilities permitted by both roles".to_string());
    }

    let lead_limits = lead.limits.clone().unwrap_or_default();
    let spec_limits = spec.limits.clone().unwrap_or_default();
    let max_requests = lead_limits.max_requests.min(spec_limits.max_requests);
    let max_tool_calls = lead_limits.max_tool_calls.min(spec_limits.max_tool_calls);
    let max_wall_seconds = lead_limits
        .max_wall_seconds
        .min(spec_limits.max_wall_seconds);
    let max_concurrency = lead_limits
        .max_subagent_concurrency
        .min(spec_limits.max_subagent_concurrency);

    let purpose = spec
        .about
        .clone()
        .or_else(|| {
            spec.system_prompt.as_deref().map(|p| {
                p.trim()
                    .split_inclusive(['.', '\n'])
                    .next()
                    .unwrap_or("")
                    .trim()
                    .to_string()
            })
        })
        .unwrap_or_default();
    let purpose = if spec.from == From::Project && !purpose.is_empty() {
        format!("“{}”", purpose.replace(['“', '”'], "'"))
    } else {
        purpose
    };
    let access = match (can_read, can_write, web, search) {
        (true, true, true, true) => "read/write, web, search",
        (true, true, true, false) => "read/write, web",
        (true, true, false, true) => "read/write, search",
        (true, true, false, false) => "read/write (single-writer)",
        (true, false, true, true) => "read-only, web, search",
        (true, false, true, false) => "read-only, web",
        (true, false, false, true) => "read-only, search",
        (true, false, false, false) => "read-only",
        (false, _, true, true) => "web and search only",
        (false, _, true, false) => "web only",
        (false, _, false, true) => "search only",
        (false, _, false, false) => "none",
    };
    let route_briefs: Vec<String> = eligible_routes
        .iter()
        .map(|name| {
            let details = route_file(folder, name).map(|r| {
                let cost = match (r.billing, &r.price) {
                    (Billing::Metered, Some(p)) => p.for_models(),
                    (Billing::Metered, None) => {
                        crate::prompts::tools::METERED_MODEL_OFFER_LABEL.into()
                    }
                    (Billing::Local, _) => crate::prompts::tools::LOCAL_MODEL_OFFER_LABEL.into(),
                    (Billing::Subscription, _) => "subscription".into(),
                };
                format!("{}, {cost}", r.model)
            });
            let is_pref = preferred_route.as_deref() == Some(name.as_str());
            let mark = if is_pref && eligible_routes.len() > 1 {
                "*"
            } else {
                ""
            };
            match details {
                Some(d) => format!("{name}{mark} ({d})"),
                None => format!("{name}{mark}"),
            }
        })
        .collect();
    let effort_part = spec.effort.as_deref().map(|e| format!("effort: {e}"));
    let limits_part = format!(
        "limits: <= {max_requests} req, <= {max_tool_calls} cmd, <= {max_wall_seconds}s, concurrency {max_concurrency}"
    );
    let mut parts = Vec::new();
    if !purpose.is_empty() {
        parts.push(purpose);
    }
    parts.push(format!("authority: {access}"));
    parts.push(format!("routes: {}", route_briefs.join(", ")));
    if let Some(ep) = effort_part {
        parts.push(ep);
    }
    parts.push(limits_part);

    Ok(SpecialistOffer {
        role: specialist_name.to_string(),
        summary: parts.join("; "),
        routes: eligible_routes,
        preferred_route,
        preferred_effort: spec.effort,
        can_read,
        can_write,
        web,
        search,
        max_requests,
        max_tool_calls,
        max_wall_seconds,
        max_concurrency,
    })
}

/// Build the eligible specialist offers for a lead role when automatic specialist delegation is
/// enabled.
pub fn specialist_offers(
    folder: &Path,
    lead: &Role,
    lead_subagent_routes: &[Offer],
    here: &Path,
) -> Vec<SpecialistOffer> {
    if !lead.can_start_subagents() || !lead.auto_delegate || lead_subagent_routes.is_empty() {
        return Vec::new();
    }
    let mut out = Vec::new();
    let mut seen = Vec::new();
    for spec_name in &lead.delegate_roles {
        if seen.contains(spec_name) {
            continue;
        }
        seen.push(spec_name.clone());
        if let Ok(offer) = evaluate_specialist(folder, lead, lead_subagent_routes, spec_name, here)
        {
            out.push(offer);
        }
    }
    out
}

/// The context size of a route's model, if known.
pub fn context_limit(folder: &Path, route: &str) -> Option<u64> {
    route_file(folder, route)?.context_tokens
}

/// The settings for one run in the directory `here`: a role and one of its routes. Also returns the
/// name of that route.
pub fn settings(
    folder: &Path,
    role: &str,
    route: Option<&str>,
    here: &Path,
) -> Result<(RunConfig, String), String> {
    settings_of(folder, role, open(folder, role, here)?, route, here)
}

/// The settings for one run in the directory `here`, from a role that has already been opened.
fn settings_of(
    folder: &Path,
    role: &str,
    file: Role,
    route: Option<&str>,
    here: &Path,
) -> Result<(RunConfig, String), String> {
    if let Some(pref) = &file.preferred_model {
        if !file.routes.contains(pref) {
            return Err(format!(
                "role {role:?}: \"preferred_model\" names {pref:?}, which is not one of its routes"
            ));
        }
    }
    for spec_name in &file.delegate_roles {
        check_name("delegate_roles", spec_name).map_err(|e| format!("role {role:?}: {e}"))?;
    }
    for entry in &file.allow_project_roles {
        let (_, proj_name) =
            parse_project_role_opt_in(entry).map_err(|e| format!("role {role:?}: {e}"))?;
        if !file.delegate_roles.iter().any(|r| r == proj_name) {
            return Err(format!(
                "role {role:?}: \"allow_project_roles\" contains {entry:?}, whose role {proj_name:?} is not in \"delegate_roles\""
            ));
        }
    }
    let first = file
        .default_route()
        .ok_or_else(|| format!("role {role:?} doesn't name any routes"))?;
    let route_name = match route {
        Some(name) if file.routes.iter().any(|r| r == name) => name,
        Some(name) => {
            let suggestion = suggest_route(&file.routes, name).or_else(|| {
                let mut candidates = file.routes.clone();
                for route in configured_route_names(folder) {
                    if route != *name && !candidates.contains(&route) {
                        candidates.push(route);
                    }
                }
                suggest_route(&candidates, name)
            });
            let hint = match suggestion {
                Some(did) => format!("; did you mean {did:?}?"),
                None => String::new(),
            };
            return Err(format!(
                "role {role:?} doesn't allow route {name:?}; allowed routes: {}{hint}",
                file.routes.join(", ")
            ));
        }
        None => first,
    };
    if let Some(other) = file
        .subagents
        .iter()
        .flatten()
        .find(|h| !file.routes.contains(h))
    {
        return Err(format!(
            "role {role:?}: \"subagents\" contains {other:?}, which is not one of its routes"
        ));
    }
    let route_name = route_name.to_string();
    let mut route = load_route(folder, &route_name)?;
    apply_preferred_effort(&mut route, file.effort.as_deref());
    // Without a view and without subagents, the model has no tools and can only answer.
    let (subagents, excluded_subagent_routes) = if file.can_start_subagents() {
        offers(folder, &file, &route_name)
    } else {
        (Vec::new(), Vec::new())
    };
    let specialists = specialist_offers(folder, &file, &subagents, here);
    if let Some(stop) = &file.stop {
        stop.amounts().map_err(|e| format!("role {role:?}: {e}"))?;
    }
    let mut view = file.view(here)?.map(ViewSettings::from);
    if let Some(view) = &mut view {
        view.keys = keys(folder)?;
    }
    let search = file
        .search
        .as_ref()
        .map(|name| search_file(folder, name))
        .transpose()?;
    let origin = file.origin_of();
    let delegation = file.effective_delegation(role);
    let mut cfg = RunConfig {
        stop: file.stop,
        route,
        system_prompt: file.system_prompt,
        authority: AuthorityConfig::default(),
        view,
        limits: file.limits,
        web: file.web && !subagents.is_empty(),
        search: search.filter(|_| !subagents.is_empty()),
        subagents,
        specialists,
        delegate_roles: file.delegate_roles,
        auto_delegate: file.auto_delegate,
        delegation: Some(delegation),
        allow_project_roles: file.allow_project_roles,
        subagent: false,
        pages: None,
        clarify: file.clarify,
        mcp: file.mcp,
        custom_tools: file.tools,
        tool_guidance_enabled: file.tool_guidance,
        tool_guidance: None,
        config_dir: Some(folder.to_path_buf()),
        origin,
        view_notice: None,
        excluded_subagent_routes,
    };
    // A role can have both metered and other routes. Spending thresholds matter only if money can
    // be spent.
    if !cfg.spends_money() && cfg.search.is_none() {
        cfg.stop = None;
    }
    // The role was validated above, so remaining errors are usually in the route.
    cfg.validate()
        .map_err(|e| format!("route {route_name:?}: {e}"))?;
    Ok((cfg, route_name))
}
