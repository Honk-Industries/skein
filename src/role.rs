//! Roles and routes, which are small configuration files written by the user.
//!
//! A role is a saved set of settings and a prompt, copied into a thread when the thread starts.
//! Every role starts from the built-in `look` settings and overrides individual keys. A role never
//! restricts the routes that a thread may choose: the model is selected independently of the role.
//! A project supplies only prompt text, which the user must select or allow by name.

pub use crate::config::DelegationStyle;
use crate::config::{
    validate_no_duplicate_json_keys, Billing, Offer, RouteConfig, RunLimitsConfig, SpecialistOffer,
    StopConfig, ViewConfig,
};
use crate::events::{self, reworded};
use crate::provider::models::subscription_model;
use crate::run::{RunConfig, ViewSettings};
use crate::sandbox::{View, SANDBOX_AVAILABLE};
use crate::search::SearchService;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::fs::{self, File, OpenOptions};
use std::io::{self, ErrorKind, Read};
use std::os::fd::{AsRawFd, FromRawFd};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Component, Path, PathBuf};

/// Limits in a role file, using the preset names.
#[derive(Debug, Default, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct RoleLimits {
    #[serde(default)]
    requests: Option<u32>,
    #[serde(default)]
    commands: Option<u32>,
    #[serde(default)]
    seconds: Option<u64>,
    #[serde(default)]
    command_seconds: Option<u64>,
    #[serde(default)]
    output_bytes: Option<usize>,
    #[serde(default)]
    subagent_requests: Option<u32>,
    #[serde(default)]
    searches: Option<u32>,
    #[serde(default)]
    concurrency: Option<u32>,
}

impl RoleLimits {
    fn to_run(&self) -> RunLimitsConfig {
        let d = RunLimitsConfig::default();
        RunLimitsConfig {
            max_requests: self.requests.unwrap_or(d.max_requests),
            max_tool_calls: self.commands.unwrap_or(d.max_tool_calls),
            max_wall_seconds: self.seconds.unwrap_or(d.max_wall_seconds),
            max_subagent_requests: self.subagent_requests.unwrap_or(d.max_subagent_requests),
            max_searches: self.searches.unwrap_or(d.max_searches),
            max_subagent_concurrency: self.concurrency.unwrap_or(d.max_subagent_concurrency),
        }
    }

    fn command_seconds(&self) -> Option<u64> {
        self.command_seconds
    }

    fn output_bytes(&self) -> Option<usize> {
        self.output_bytes
    }
}

/// A role file, as the user writes it. Every setting that is absent uses the built-in `look`
/// default.
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct RoleFile {
    #[serde(default)]
    about: Option<String>,
    /// The default route for a new thread in this role.
    #[serde(default)]
    model: Option<String>,
    /// Files: `none`, `read`, or `edit` for the thread's own directory.
    #[serde(default)]
    files: Option<String>,
    /// Additional directories that commands may read.
    #[serde(default)]
    also_read: Option<Vec<String>>,
    /// Routes that subagents may use. An absent list allows only the thread's own route.
    #[serde(default)]
    subagents: Option<Vec<String>>,
    /// Prompts that a lead may choose for subagents.
    #[serde(default)]
    prompts: Option<Vec<String>>,
    /// Whether subagents can read public web pages.
    #[serde(default)]
    web: Option<bool>,
    /// The search service that subagents can use.
    #[serde(default)]
    search: Option<String>,
    /// Whether the model may pause a turn to ask a clarification question.
    #[serde(default)]
    clarify: Option<bool>,
    /// External local stdio MCP servers authorized for this role.
    #[serde(default)]
    mcp: Option<Vec<String>>,
    /// Custom executable tools authorized for this role.
    #[serde(default)]
    tools: Option<Vec<String>>,
    /// Whether new threads persist local CLI tool guidance.
    #[serde(default)]
    tool_guidance: Option<bool>,
    /// The prompt, if it is written in this file rather than in the file beside it.
    #[serde(default)]
    system_prompt: Option<String>,
    /// The preferred reasoning effort, if the model supports it.
    #[serde(default)]
    effort: Option<String>,
    /// How readily the lead delegates work to subagents.
    #[serde(default)]
    delegation: Option<DelegationStyle>,
    /// Limits for one turn.
    #[serde(default)]
    limits: Option<RoleLimits>,
    /// Spending warning and stop thresholds.
    #[serde(default)]
    stop: Option<StopConfig>,
}

/// Where a role or prompt is defined.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum From {
    /// One of the user's own roles.
    User,
    /// A project's `.skein/roles` directory.
    Project,
    /// A prompt or role that Skein provides.
    Skein,
}

/// The origin of a role that is not the user's own, recorded in old threads and in new threads
/// that use a built-in or project prompt.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Origin {
    pub from: From,
    pub like: String,
}

impl Origin {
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

/// A role, including the built-in defaults it overrides.
#[derive(Debug)]
pub struct Role {
    pub from: From,
    /// The files that define the role.
    pub files: Vec<PathBuf>,
    pub about: Option<String>,
    /// The default route for a new thread in this role.
    pub model: Option<String>,
    pub effort: Option<String>,
    subagents: Option<Vec<String>>,
    /// Prompts that the model may choose for subagents.
    pub prompts: Vec<String>,
    pub delegation: Option<DelegationStyle>,
    pub web: bool,
    pub search: Option<String>,
    pub clarify: bool,
    pub mcp: Vec<String>,
    pub tools: Vec<String>,
    pub tool_guidance: bool,
    pub system_prompt: Option<String>,
    pub own_prompt: Option<String>,
    view: Option<ViewConfig>,
    limits: RunLimitsConfig,
    stop: StopConfig,
    command_seconds: u64,
    max_output_bytes: usize,
}

/// The built-in prompts and roles: name, preset settings and prompt. A user role with the same
/// name takes precedence.
const BUILT_IN: [(&str, Option<&str>, &str); 9] = crate::prompts::roles::BUILT_IN_ROLES;
/// The role for conversation. It has no file access, so it works in any directory.
pub const TALK: &str = crate::prompts::roles::TALK_ROLE;
/// The role used when the user names none.
pub const PLAIN: &str = crate::prompts::roles::DEFAULT_LOOK_ROLE;
/// The roles that a project prompt must not replace.
const DEFAULT_ROLES: [&str; 2] = [PLAIN, TALK];
/// The largest prompt file that a role or project prompt may have.
const MAX_PROMPT_BYTES: u64 = 64 * 1024;
/// The default limit for one command, in seconds.
const DEFAULT_COMMAND_SECONDS: u64 = 60;
/// The default limit on command output, in bytes.
const DEFAULT_OUTPUT_BYTES: usize = 16_384;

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

/// Check a prompt name, which may name a project prompt as `project:NAME`.
pub fn check_prompt_name(name: &str) -> Result<(), String> {
    if let Some(rest) = name.strip_prefix("project:") {
        return check_name("prompt", rest);
    }
    check_name("prompt", name)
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
    if query.is_empty() || candidates.is_empty() {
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

/// The names of the route configuration files in a Skein configuration directory, whether or not
/// their files can be read.
pub fn route_names(config: &Path) -> Vec<String> {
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
                if check_name("route", name).is_ok() {
                    names.push(name.to_string());
                }
            }
        }
    }
    names.sort();
    names
}

/// The names of the readable route configuration files in a Skein configuration directory.
pub fn configured_routes(config: &Path) -> Vec<String> {
    route_names(config)
        .into_iter()
        .filter(|name| route_file(config, name).is_some())
        .collect()
}

/// The route a new thread in this role uses by default: the role's chosen default, or the first
/// readable configured route. This is the one rule used for display, previews, and execution.
pub fn effective_route(config: &Path, role: &Role) -> Option<String> {
    role.default_route()
        .map(str::to_string)
        .or_else(|| configured_routes(config).into_iter().next())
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

/// Like [`keys`], but returns an empty list only if the `routes` directory is genuinely absent.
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

/// Read a role or prompt file. A project's prompt must not be a symlink: it could point to a
/// private file whose contents would be sent to the model.
fn text(file: &Path, from: From) -> Result<Option<String>, String> {
    let bad = |e: String| format!("{}: {e}", short(file));
    let opened = match from {
        From::Project => open_without_symlinks(file),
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
                "it is a symbolic link, which is not allowed for project prompts".into(),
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
fn open_without_symlinks(file: &Path) -> io::Result<File> {
    let steps: Vec<_> = file.iter().collect();
    if steps.len() < 3 {
        return Err(io::Error::new(ErrorKind::InvalidInput, "path is too short"));
    }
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

/// The settings, prompt and paths of a user role, or `None` if it has no file here.
fn user_files(folder: &Path, name: &str) -> Result<Option<Files>, String> {
    let [json, md] = ["json", "md"].map(|end| folder.join(format!("{name}.{end}")));
    let (settings, words) = (text(&json, From::User)?, text(&md, From::User)?);
    let there = [
        settings.is_some().then_some(json),
        words.is_some().then_some(md),
    ]
    .into_iter()
    .flatten()
    .collect();
    Ok((settings.is_some() || words.is_some()).then_some((settings, words, there)))
}

/// The prompt of a project file, if it exists.
fn project_prompt(
    _config: &Path,
    name: &str,
    here: &Path,
) -> Result<Option<(String, PathBuf)>, String> {
    check_name("prompt", name)?;
    let Some(folder) = project(here) else {
        return Ok(None);
    };
    let file = folder.join(format!("{name}.md"));
    let bad = |e: String| format!("project prompt {name:?}: {e}");
    match text(&file, From::Project).map_err(bad)? {
        Some(words) => Ok(Some((words, file))),
        None => Ok(None),
    }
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

/// Find and build a role. Precedence is user, built-in, project: a project prompt never replaces a
/// user or built-in role or prompt.
fn find(config: &Path, name: &str, here: &Path) -> Result<(From, Files), String> {
    check_name("role", name)?;
    let own = config.join("roles");
    let failed = |e: String| format!("role {name:?}: {e}");
    if let Some(files) = user_files(&own, name).map_err(failed)? {
        return Ok((From::User, files));
    }
    if let Some((settings, words)) = BUILT_IN.iter().find(|s| s.0 == name).map(|s| (s.1, s.2)) {
        if own.join(format!("{PLAIN}.json")).exists() {
            return Ok((
                From::Skein,
                (
                    settings.map(str::to_string),
                    Some(words.to_string()),
                    Vec::new(),
                ),
            ));
        }
        // A built-in name never falls through to a project prompt, even when the built-in role is
        // not currently available because the user's look role is missing.
    } else if !DEFAULT_ROLES.contains(&name) {
        if let Some((words, file)) = project_prompt(config, name, here).map_err(failed)? {
            return Ok((From::Project, (None, Some(words), vec![file])));
        }
    }
    let file = short(&own.join(format!("{name}.json")));
    Err(format!(
        "there is no role {name:?}: no file {file} and no project prompt"
    ))
}

/// The built-in prompt or role text, if the name is built in.
pub fn built_in_prompt(name: &str) -> Option<&'static str> {
    BUILT_IN.iter().find(|s| s.0 == name).map(|s| s.2)
}

/// The default settings of a built-in prompt or role, which apply unless the user has overridden
/// them.
pub fn base(name: &str) -> Option<&'static str> {
    BUILT_IN.iter().find(|s| s.0 == name)?.1
}

/// The built-in `look` prompt used when a role does not define its own prompt.
fn look_prompt() -> Option<String> {
    built_in_prompt(PLAIN).map(str::to_string)
}

/// Load a role with its current settings, for use in the directory `here`.
pub fn open(config: &Path, name: &str, here: &Path) -> Result<Role, String> {
    let (from, (settings, words, files)) = find(config, name, here)?;
    build(config, name, from, settings.as_deref(), words, files)
}

/// A user role as it would be with the given settings and prompt.
pub fn preview(
    config: &Path,
    name: &str,
    settings: &str,
    words: Option<String>,
) -> Result<Role, String> {
    check_name("role", name)?;
    build(
        config,
        name,
        From::User,
        Some(settings),
        words,
        vec![config.join(format!("roles/{name}.json"))],
    )
}

/// Check whether a role would be usable with the given settings and prompt.
pub fn try_out(
    config: &Path,
    name: &str,
    settings: &str,
    words: Option<String>,
    here: &Path,
) -> Result<(), String> {
    let role = preview(config, name, settings, words)?;
    settings_of(config, name, role, None, here).map(|_| ())
}

fn parse_role(settings: &str, from: From, files: &[PathBuf]) -> Result<RoleFile, String> {
    crate::config::validate_no_duplicate_json_keys(settings).map_err(invalid)?;
    let value: Value = serde_json::from_str(settings)
        .map_err(|e| plain(&e))
        .map_err(invalid)?;
    for (was, is_used, now) in [
        ("helpers", value.get("helpers").is_some(), "subagents"),
        (
            "max_helper_requests",
            value["limits"].get("max_helper_requests").is_some(),
            "subagent_requests",
        ),
    ] {
        if is_used {
            return Err(invalid(format!(
                "{was:?} is now called {now:?}; rename it in this file"
            )));
        }
    }
    let removed = [
        "like",
        "routes",
        "preferred_model",
        "delegate_roles",
        "auto_delegate",
        "allow_project_roles",
        "view",
    ]
    .into_iter()
    .find(|key| value.get(*key).is_some())
    .or_else(|| {
        value["limits"].as_object().and_then(|limits| {
            [
                "max_requests",
                "max_tool_calls",
                "max_wall_seconds",
                "max_subagent_requests",
                "max_searches",
                "max_subagent_concurrency",
            ]
            .into_iter()
            .find(|key| limits.get(*key).is_some())
        })
    });
    if let Some(key) = removed {
        let where_ = files
            .first()
            .map_or(String::new(), |f| format!(" in {}", short(f)));
        return Err(invalid(format!(
            "role setting {key:?}{where_} uses the old format; run skein config to convert the role files"
        )));
    }
    let _ = from;
    validate_no_duplicate_json_keys(settings).map_err(invalid)?;
    serde_json::from_str(settings)
        .map_err(|e| plain(&e))
        .map_err(invalid)
}

fn build(
    _config: &Path,
    name: &str,
    from: From,
    settings: Option<&str>,
    words: Option<String>,
    files: Vec<PathBuf>,
) -> Result<Role, String> {
    let bad = |e: String| match files.first() {
        Some(file) => reworded(&e, |e| format!("role {name:?}: {}: {e}", short(file))),
        None => reworded(&e, |e| format!("role {name:?}: {e}")),
    };
    let own: RoleFile = match settings {
        Some(settings) => parse_role(settings, from, &files).map_err(bad)?,
        None => RoleFile::default(),
    };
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
    if let Some(files) = &own.files {
        if !["none", "read", "edit", "change"].contains(&files.as_str()) {
            return Err(bad(format!(
                "files must be none, read or edit, not {files:?}"
            )));
        }
    }
    if let Some(model) = &own.model {
        check_name("route", model).map_err(bad)?;
    }
    for route in own.subagents.iter().flatten() {
        check_name("route", route).map_err(bad)?;
    }
    for prompt in own.prompts.iter().flatten() {
        check_prompt_name(prompt).map_err(bad)?;
    }
    if let Some(search) = &own.search {
        check_name("search", search).map_err(bad)?;
    }
    for path in own.also_read.iter().flatten() {
        if path.trim().is_empty() || path.bytes().any(|b| b.is_ascii_control()) {
            return Err(bad(format!("also_read path {path:?} is invalid")));
        }
    }
    if let Some(limits) = &own.limits {
        validate_limits(limits).map_err(bad)?;
    }
    if let Some(stop) = &own.stop {
        stop.amounts().map_err(bad)?;
    }
    let limits = own
        .limits
        .as_ref()
        .map(RoleLimits::to_run)
        .unwrap_or_default();
    let command_seconds = own
        .limits
        .as_ref()
        .and_then(RoleLimits::command_seconds)
        .unwrap_or(DEFAULT_COMMAND_SECONDS);
    let max_output_bytes = own
        .limits
        .as_ref()
        .and_then(RoleLimits::output_bytes)
        .unwrap_or(DEFAULT_OUTPUT_BYTES);
    let stop = own.stop.clone().unwrap_or_default();
    let default_files = if !SANDBOX_AVAILABLE || name == TALK {
        "none"
    } else {
        "read"
    };
    let files_mode = own.files.as_deref().unwrap_or(default_files);
    let view = match files_mode {
        "none" => None,
        _ => {
            let mut v = ViewConfig {
                read: vec![".".into()],
                write: Vec::new(),
                timeout_seconds: command_seconds,
                max_output_bytes,
            };
            if files_mode == "edit" || files_mode == "change" {
                v.write.push(".".into());
            }
            if let Some(extra) = &own.also_read {
                for path in extra {
                    if !v.read.contains(path) {
                        v.read.push(path.clone());
                    }
                }
            }
            Some(v)
        }
    };
    // A user role without a prompt uses the built-in prompt of its own name when there is one,
    // and otherwise the built-in look prompt. A project or built-in prompt is the role's prompt.
    let built_in = built_in_prompt(name)
        .filter(|_| name != TALK || files_mode == "none")
        .map(|raw| heading(raw).1)
        .filter(|text| !text.is_empty());
    let system_prompt = if from == From::User {
        told.clone()
            .or(built_in)
            .or_else(look_prompt)
            .filter(|p| !p.is_empty())
    } else {
        told.clone().filter(|p| !p.is_empty())
    };
    let own_prompt = told.filter(|t| !t.is_empty());
    Ok(Role {
        from,
        files,
        about,
        model: own.model,
        effort: own.effort,
        subagents: own.subagents,
        prompts: own.prompts.unwrap_or_default(),
        delegation: own.delegation,
        web: own.web.unwrap_or(false),
        search: own.search,
        clarify: own.clarify.unwrap_or(false),
        mcp: own.mcp.unwrap_or_default(),
        tools: own.tools.unwrap_or_default(),
        tool_guidance: own.tool_guidance.unwrap_or(true),
        system_prompt,
        own_prompt,
        view,
        limits,
        stop,
        command_seconds,
        max_output_bytes,
    })
}

fn validate_limits(limits: &RoleLimits) -> Result<(), String> {
    let run = limits.to_run();
    if !(1..=200).contains(&run.max_requests) {
        return Err(format!(
            "limits.requests out of bounds (1..=200): {}",
            run.max_requests
        ));
    }
    if !(1..=500).contains(&run.max_tool_calls) {
        return Err(format!(
            "limits.commands out of bounds (1..=500): {}",
            run.max_tool_calls
        ));
    }
    if !(1..=28_800).contains(&run.max_wall_seconds) {
        return Err(format!(
            "limits.seconds out of bounds (1..=28800): {}",
            run.max_wall_seconds
        ));
    }
    if let Some(seconds) = limits.command_seconds() {
        if !(1..=600).contains(&seconds) {
            return Err(format!(
                "limits.command_seconds out of bounds (1..=600): {seconds}"
            ));
        }
    }
    if let Some(bytes) = limits.output_bytes() {
        if !(256..=262_144).contains(&bytes) {
            return Err(format!(
                "limits.output_bytes out of bounds (256..=262144): {bytes}"
            ));
        }
    }
    if run.max_subagent_requests > 500 {
        return Err(format!(
            "limits.subagent_requests out of bounds (0..=500): {}",
            run.max_subagent_requests
        ));
    }
    if run.max_searches > 500 {
        return Err(format!(
            "limits.searches out of bounds (0..=500): {}",
            run.max_searches
        ));
    }
    if !(1..=8).contains(&run.max_subagent_concurrency) {
        return Err(format!(
            "limits.concurrency out of bounds (1..=8): {}",
            run.max_subagent_concurrency
        ));
    }
    Ok(())
}

/// The prompt of a role as stored in its file, for use as a template.
pub fn prompt_of(config: &Path, name: &str, here: &Path) -> Option<String> {
    find(config, name, here).ok()?.1 .1
}

/// The role used when the user names none. Starting in the home directory still uses `look` and
/// shows files none; starting in Skein's own storage uses the conversation role.
pub fn default_role(_config: &Path, here: &Path) -> &'static str {
    match crate::sandbox::exclusion_reason_for(here) {
        Some(why) if !why.contains("home") => TALK,
        _ => PLAIN,
    }
}

/// The names of the user's own roles.
pub fn user_roles(config: &Path) -> Vec<String> {
    named(&config.join("roles"))
}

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

/// The names of all roles available in this directory: the user's, the built-in ones, and project
/// prompts that do not replace a user or built-in role or prompt.
pub fn all(config: &Path, here: &Path) -> Vec<String> {
    let mut all = user_roles(config);
    let ours = BUILT_IN
        .iter()
        .filter(|_| config.join(format!("roles/{PLAIN}.json")).exists());
    for (name, ..) in ours {
        if !all.iter().any(|n| n == name) {
            all.push(name.to_string());
        }
    }
    let mut theirs = project(here).map_or(Vec::new(), |p| named_prompts(&p));
    theirs.retain(|n| {
        !DEFAULT_ROLES.contains(&n.as_str())
            && check_name("role", n).is_ok()
            && !BUILT_IN.iter().any(|s| s.0 == n)
            && !all.contains(n)
    });
    all.extend(theirs);
    all
}

/// One candidate definition layer for a role name, in precedence order (user > built-in > project).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoleSourceLayer {
    pub from: From,
    pub active: bool,
    pub files: Vec<PathBuf>,
    pub note: Option<String>,
}

pub fn precedence_layers(config: &Path, name: &str, here: &Path) -> Vec<RoleSourceLayer> {
    if check_name("role", name).is_err() {
        return Vec::new();
    }
    let mut layers = Vec::new();
    let own = config.join("roles");
    let user_files: Vec<PathBuf> = ["json", "md"]
        .into_iter()
        .map(|ext| own.join(format!("{name}.{ext}")))
        .filter(|p| p.symlink_metadata().is_ok())
        .collect();
    if !user_files.is_empty() {
        layers.push(RoleSourceLayer {
            from: From::User,
            active: true,
            files: user_files,
            note: None,
        });
    }
    let built_in =
        BUILT_IN.iter().any(|s| s.0 == name) && own.join(format!("{PLAIN}.json")).exists();
    if built_in {
        let active = layers.is_empty();
        layers.push(RoleSourceLayer {
            from: From::Skein,
            active,
            files: Vec::new(),
            note: (!active).then(|| "shadowed by your role".into()),
        });
    }
    if let Some(proj) = project(here) {
        let file = proj.join(format!("{name}.md"));
        if file.symlink_metadata().is_ok() {
            let blocked_default = DEFAULT_ROLES.contains(&name);
            let active = layers.is_empty() && !blocked_default;
            let note = if blocked_default {
                Some("ignored: projects cannot override default roles look and talk".into())
            } else if !layers.is_empty() {
                Some("shadowed by a higher-precedence role or prompt".into())
            } else {
                None
            };
            layers.push(RoleSourceLayer {
                from: From::Project,
                active,
                files: vec![file],
                note,
            });
        }
    }
    layers
}

/// Compute the intersection of two lists of canonical directory paths.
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

/// Resolve one path of a role for display and comparison.
fn role_path(path: &str, here: &Path) -> String {
    let mut full = if path == "." {
        here.to_path_buf()
    } else if let Some(rest) = path.strip_prefix("~/") {
        match std::env::var("HOME") {
            Ok(home) => PathBuf::from(home).join(rest),
            Err(_) => PathBuf::from(path),
        }
    } else if Path::new(path).is_relative() {
        here.join(path)
    } else {
        PathBuf::from(path)
    };
    if let Ok(real) = full.canonicalize() {
        if let Ok(plain) = crate::sandbox::plain_path(&real) {
            return plain;
        }
    }
    full = full
        .components()
        .filter(|c| !matches!(c, Component::CurDir))
        .collect();
    full.to_string_lossy().into_owned()
}

impl Role {
    pub fn effective_delegation(&self, name: &str) -> DelegationStyle {
        self.delegation
            .unwrap_or_else(|| DelegationStyle::default_for_role(name))
    }

    /// The default route explicitly named by this role, if any.
    pub fn default_route(&self) -> Option<&str> {
        self.model.as_deref()
    }

    pub fn source_label(&self) -> &'static str {
        match self.from {
            From::User => "user",
            From::Project => "project",
            From::Skein => "built-in",
        }
    }

    pub fn origin(&self) -> String {
        match self.from {
            From::User => String::new(),
            From::Project => "defined in this project".into(),
            From::Skein => "built in".into(),
        }
    }

    fn origin_of(&self) -> Option<Origin> {
        match self.from {
            From::User => None,
            from => Some(Origin {
                from,
                like: PLAIN.to_string(),
            }),
        }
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
            } else if Path::new(path).is_relative() {
                *path = here
                    .join(path.as_str())
                    .to_str()
                    .ok_or("the path of this directory is not valid UTF-8")?
                    .to_string();
            }
        }
        Ok(view)
    }

    /// The routes that subagents may use for a thread whose own route is `own`.
    pub fn subagent_models(&self, own: &str) -> Vec<String> {
        if !self.can_start_subagents() {
            return Vec::new();
        }
        match &self.subagents {
            Some(list) => list.clone(),
            None => vec![own.to_string()],
        }
    }

    /// Whether this role can start subagents of any kind.
    pub fn can_start_subagents(&self) -> bool {
        if self.subagents.as_ref().is_some_and(Vec::is_empty) {
            return false;
        }
        self.view.is_some() || self.web || self.search.is_some()
    }

    /// Whether subagents can use the web or search.
    pub fn subagents_can_go_online(&self) -> bool {
        SANDBOX_AVAILABLE && (self.web || self.search.is_some())
    }

    /// How this role starts in `here` when `here` itself is the home directory: files none,
    /// because the home directory cannot be exposed to commands.
    pub fn no_local_files_here(&self, here: &Path) -> Option<String> {
        let view = self.view(here).ok().flatten()?;
        let why = excluded_view_reason(&ViewSettings::from(view))?;
        why.contains("home")
            .then(|| format!("no local files here ({why})"))
    }

    pub fn blocked_reason(&self, config: &Path, here: &Path) -> Option<String> {
        if self.no_local_files_here(here).is_some() {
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

    pub fn without_permissions() -> Self {
        build(
            Path::new("/"),
            "empty",
            From::User,
            Some(r#"{"files":"none"}"#),
            None,
            Vec::new(),
        )
        .expect("empty role is valid")
    }

    /// The settings that the role defines: view, limits, spending thresholds and subagents.
    pub fn parts(
        &self,
    ) -> (
        Option<&ViewConfig>,
        RunLimitsConfig,
        StopConfig,
        Option<&[String]>,
    ) {
        (
            self.view.as_ref(),
            self.limits.clone(),
            self.stop.clone(),
            self.subagents.as_deref(),
        )
    }

    pub fn command_seconds(&self) -> u64 {
        self.command_seconds
    }

    pub fn max_output_bytes(&self) -> usize {
        self.max_output_bytes
    }

    pub fn limits(&self) -> &RunLimitsConfig {
        &self.limits
    }

    pub fn stop(&self) -> &StopConfig {
        &self.stop
    }

    /// The role's authority as a typed access value for one comparison with another role.
    pub fn access(&self, config: &Path, here: &Path) -> Result<crate::access::Access, String> {
        let (view, limits, stop, _) = self.parts();
        let reads = view
            .map(|v| v.read.iter().map(|p| role_path(p, here)).collect())
            .unwrap_or_default();
        let writes = view
            .map(|v| v.write.iter().map(|p| role_path(p, here)).collect())
            .unwrap_or_default();
        let search = self
            .search
            .as_ref()
            .map(|name| search_file(config, name).map(Box::new))
            .transpose()?;
        let own = effective_route(config, self).unwrap_or_default();
        let subagent_models = if own.is_empty() {
            self.subagents.clone().unwrap_or_default()
        } else {
            self.subagent_models(&own)
        };
        Ok(crate::access::Access {
            reads,
            writes,
            web: false,
            search: None,
            subagent_web: self.web && !subagent_models.is_empty(),
            subagent_search: if subagent_models.is_empty() {
                None
            } else {
                search
            },
            mcp: self.mcp.clone(),
            tools: self.tools.clone(),
            subagent_models,
            limits,
            stop,
            command_seconds: self.command_seconds,
            max_output_bytes: self.max_output_bytes,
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

    /// A one-line summary: purpose, file access, online access and prompt.
    pub fn summary(&self, config: &Path, here: &Path) -> String {
        let told = self.system_prompt.clone().filter(|_| self.about.is_none());
        let (mut about, mut told) = (self.about.clone(), told);
        if self.from == From::Project {
            told = about
                .take()
                .or(told)
                .map(|t| format!("“{}”", t.replace(['“', '”'], "'")));
        }
        let reach = match self.no_local_files_here(here) {
            Some(what) => what,
            None => match self.blocked_reason(config, here) {
                Some(why) => format!("{}, but not here: {why}", self.reach()),
                None => self.reach(),
            },
        };
        let online = match (self.web, &self.search) {
            _ if !self.subagents_can_go_online() => None,
            (false, None) => None,
            (true, None) => Some("subagents can read public pages".to_string()),
            (false, Some(who)) => Some(format!("subagents can search with {who}")),
            (true, Some(who)) => Some(format!(
                "subagents can search with {who} and read public pages"
            )),
        };
        let parts = [about, Some(reach), online, Some(self.origin()), told];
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

/// A prompt that a subagent may use. It supplies only text and a suggested effort.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Prompt {
    pub name: String,
    pub text: String,
    pub effort: Option<String>,
    pub from: From,
    pub about: Option<String>,
}

/// Resolve a prompt by name for a subagent. User and built-in prompts take precedence over project
/// prompts with the same name.
pub fn prompt(config: &Path, name: &str, here: &Path) -> Result<Prompt, String> {
    check_prompt_name(name)?;
    if let Some(rest) = name.strip_prefix("project:") {
        if config.join(format!("roles/{rest}.json")).exists()
            || config.join(format!("roles/{rest}.md")).exists()
            || BUILT_IN.iter().any(|s| s.0 == rest)
        {
            return Err(format!(
                "project prompt {rest:?} cannot replace a user or built-in role or prompt"
            ));
        }
        if let Some((text, _)) = project_prompt(config, rest, here)? {
            return Ok(Prompt {
                name: format!("project:{rest}"),
                text,
                effort: None,
                from: From::Project,
                about: None,
            });
        }
        return Err(format!("there is no project prompt {rest:?}"));
    }
    if config.join(format!("roles/{name}.json")).exists()
        || config.join(format!("roles/{name}.md")).exists()
    {
        if let Some(found) = find_user_prompt(config, name, here)? {
            return Ok(found);
        }
        return Err(format!("role {name:?} has no prompt"));
    }
    if let Some((settings, text)) = BUILT_IN.iter().find(|s| s.0 == name).map(|s| (s.1, s.2)) {
        let effort = settings
            .and_then(|raw| serde_json::from_str::<Value>(raw).ok())
            .and_then(|v| v["effort"].as_str().map(str::to_string));
        return Ok(Prompt {
            name: name.to_string(),
            text: text.to_string(),
            effort,
            from: From::Skein,
            about: None,
        });
    }
    if project_prompt(config, name, here)?.is_some() {
        return Err(format!(
            "there is no prompt {name:?}; name the project prompt as \"project:{name}\""
        ));
    }
    Err(format!("there is no prompt {name:?}"))
}

fn find_user_prompt(config: &Path, name: &str, here: &Path) -> Result<Option<Prompt>, String> {
    if !config.join(format!("roles/{name}.json")).exists()
        && !config.join(format!("roles/{name}.md")).exists()
    {
        return Ok(None);
    }
    let role = open(config, name, here)?;
    let text = role
        .own_prompt
        .clone()
        .or_else(|| role.system_prompt.clone())
        .unwrap_or_default();
    if text.trim().is_empty() {
        return Ok(None);
    }
    Ok(Some(Prompt {
        name: name.to_string(),
        text,
        effort: role.effort,
        from: From::User,
        about: role.about,
    }))
}

/// Build the eligible specialist prompt offers for a recorded or configured prompt list.
pub fn specialist_offers(config: &Path, prompts: &[String], here: &Path) -> Vec<SpecialistOffer> {
    let mut out = Vec::new();
    let mut seen = Vec::new();
    for name in prompts {
        if seen.contains(name) {
            continue;
        }
        seen.push(name.clone());
        let Ok(prompt) = prompt(config, name, here) else {
            continue;
        };
        let about = prompt
            .about
            .clone()
            .or_else(|| {
                prompt
                    .text
                    .lines()
                    .find(|l| !l.trim().is_empty() && !l.starts_with('#'))
                    .map(|l| {
                        l.trim()
                            .split_inclusive(['.', '\n'])
                            .next()
                            .unwrap_or(l)
                            .trim()
                            .to_string()
                    })
            })
            .unwrap_or_default();
        let summary = if prompt.from == From::Project {
            format!("“{}”", about.replace(['“', '”'], "'"))
        } else {
            about
        };
        out.push(SpecialistOffer {
            role: prompt.name,
            summary,
            effort: prompt.effort,
        });
    }
    out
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

/// Why a route file cannot be used, if it exists.
pub fn route_error(folder: &Path, route: &str) -> Option<String> {
    let file = folder.join("routes").join(format!("{route}.json"));
    if !file.is_file() {
        return None;
    }
    load_route(folder, route).err()
}

/// Apply the preferred effort of a role if the model supports it. Otherwise it is ignored.
fn apply_preferred_effort(route: &mut RouteConfig, effort: Option<&str>) {
    if let Some(effort) = effort.filter(|e| route.levels().iter().any(|l| l == e)) {
        route.reasoning_effort = Some(effort.to_string());
    }
}

/// What local checks say about whether a route can be used.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RouteReadiness {
    Ready,
    NotReady(String),
    UnverifiableOffline(String),
}

impl RouteReadiness {
    pub fn is_known_unready(&self) -> bool {
        matches!(self, Self::NotReady(_))
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Ready => "ready",
            Self::NotReady(_) => "not_ready",
            Self::UnverifiableOffline(_) => "unverifiable_offline",
        }
    }

    pub fn note(&self) -> Option<&str> {
        match self {
            Self::Ready => None,
            Self::NotReady(note) | Self::UnverifiableOffline(note) => Some(note),
        }
    }
}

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
    let template = RunConfig {
        route: cfg.clone(),
        system_prompt: None,
        authority: Default::default(),
        view: None,
        limits: None,
        stop: None,
        subagents: Vec::new(),
        specialists: Vec::new(),
        delegation: None,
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
        instructions: Vec::new(),
        prompts: Vec::new(),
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

/// The offers for an explicit list of subagent models recorded in a thread or role.
pub fn offers_for(
    folder: &Path,
    models: &[String],
    _own: &str,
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
    (offers, excluded)
}

/// The context size of a route's model, if known.
pub fn context_limit(folder: &Path, route: &str) -> Option<u64> {
    route_file(folder, route)?.context_tokens
}

/// The settings for one run in the directory `here`: a role and a route.
pub fn settings(
    folder: &Path,
    role: &str,
    route: Option<&str>,
    here: &Path,
) -> Result<(RunConfig, String), String> {
    settings_of(folder, role, open(folder, role, here)?, route, here)
}

fn settings_of(
    folder: &Path,
    role: &str,
    file: Role,
    route: Option<&str>,
    here: &Path,
) -> Result<(RunConfig, String), String> {
    let route_name = match route {
        Some(name) => {
            if route_file(folder, name).is_none() {
                if let Some(error) = route_error(folder, name) {
                    if route_names(folder).contains(&name.to_string()) {
                        return Err(error);
                    }
                }
                let all = configured_routes(folder);
                return Err(format_unknown_route(
                    name,
                    &all,
                    &format!("role {role:?} does not restrict routes"),
                ));
            }
            name.to_string()
        }
        None => {
            let name = effective_route(folder, &file).ok_or_else(|| {
                format!("role {role:?} names no model and no route is configured")
            })?;
            if route_file(folder, &name).is_none() {
                if let Some(error) = route_error(folder, &name) {
                    return Err(error);
                }
                let all = configured_routes(folder);
                return Err(format_unknown_route(&name, &all, "configured routes"));
            }
            name
        }
    };
    let mut route = load_route(folder, &route_name)?;
    apply_preferred_effort(&mut route, file.effort.as_deref());
    let models = file.subagent_models(&route_name);
    for name in &models {
        if route_file(folder, name).is_none() && !route_names(folder).contains(&name.to_string()) {
            let all = configured_routes(folder);
            return Err(format!(
                "subagent route {name:?} is not one of its routes (configured routes: {})",
                all.join(", ")
            ));
        }
    }
    let (subagents, excluded_subagent_routes) = if models.is_empty() {
        (Vec::new(), Vec::new())
    } else {
        offers_for(folder, &models, &route_name)
    };
    let specialists = specialist_offers(folder, &file.prompts, here);
    let mut view = file.view(here)?.map(ViewSettings::from);
    if let Some(view) = &mut view {
        view.keys = keys(folder)?;
    }
    let search = if subagents.is_empty() {
        None
    } else {
        file.search
            .as_ref()
            .map(|name| search_file(folder, name))
            .transpose()?
    };
    let origin = file.origin_of();
    let delegation = file.effective_delegation(role);
    let has_subagents = !subagents.is_empty();
    let mut cfg = RunConfig {
        route,
        system_prompt: file.system_prompt,
        authority: Default::default(),
        view,
        limits: Some(file.limits),
        stop: Some(file.stop),
        subagents,
        specialists,
        prompts: file.prompts,
        delegation: Some(delegation),
        subagent: false,
        web: file.web && has_subagents,
        search,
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
        instructions: Vec::new(),
    };
    if cfg.subagents.is_empty() {
        cfg.web = false;
        cfg.search = None;
        cfg.specialists.clear();
    }
    cfg.validate()
        .map_err(|e| format!("route {route_name:?}: {e}"))?;
    Ok((cfg, route_name))
}
