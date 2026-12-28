//! Roles and routes, which are small configuration files written by the user.
//!
//! `roles/look.json` defines a prompt, a view, limits, and the routes that may receive the data.
//! `routes/luna.json` is a pinned configuration for reaching one model. Anything a command can read may be
//! sent to the route, so a role can use only the routes it names.
//!
//! A prompt can be stored next to the settings, in `roles/look.md`. A role can inherit from another of the
//! user's roles, including its permissions. Project roles and built-in roles always inherit from one of the
//! user's roles: they can define a prompt and suggest an effort, but can't determine who receives the data,
//! what can be changed or how much can be spent.

use crate::config::{
    validate_no_duplicate_json_keys, AuthorityConfig, Billing, Offer, RouteConfig, RunLimitsConfig,
    StopConfig, ViewConfig,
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

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct RoleFile {
    /// The role to inherit from. Unspecified settings are inherited, and the inherited prompt comes first.
    #[serde(default)]
    like: Option<String>,
    /// A description for the user. It is not sent to the model.
    #[serde(default)]
    about: Option<String>,
    /// The names of the routes this role can use. The first is the default.
    #[serde(default)]
    routes: Option<Vec<String>>,
    /// The routes the model can use for subagents. The default is the thread's own route and all routes that
    /// are not metered. An empty list disables subagents.
    #[serde(default)]
    subagents: Option<Vec<String>>,
    /// Whether subagents can read public web pages. Such subagents have no access to the user's files.
    #[serde(default)]
    web: Option<bool>,
    /// The search service that subagents can use, which receives their queries. Such subagents have no access to
    /// the user's files.
    #[serde(default)]
    search: Option<String>,
    /// Whether the model may pause a turn to ask the user a clarification question via `ask_user`.
    #[serde(default)]
    clarify: Option<bool>,
    /// External local stdio MCP servers authorized for this role (defined in `~/.config/skein/mcp/`).
    #[serde(default)]
    mcp: Option<Vec<String>>,
    /// Custom executable tools authorized for this role (defined in `~/.config/skein/tools/`).
    #[serde(default)]
    tools: Option<Vec<String>>,
    #[serde(default)]
    system_prompt: Option<String>,
    /// The preferred reasoning effort, if the model supports it.
    #[serde(default)]
    effort: Option<String>,
    /// See `ViewConfig`. `"."` is the directory in which Skein is started. `null` removes an inherited view.
    #[serde(default, deserialize_with = "explicit_null")]
    view: Option<Option<ViewConfig>>,
    #[serde(default)]
    limits: Option<RunLimitsConfig>,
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
    User,
    Project,
    Skein,
}

/// The origin of a role that is not the user's own. It is recorded in the thread, because a different role
/// with the same name but different permissions could appear later.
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

/// A role, including everything it inherits.
#[derive(Debug)]
pub struct Role {
    pub from: From,
    pub like: Option<String>,
    /// The files that define the role, followed by those of the role it inherits from.
    pub files: Vec<PathBuf>,
    pub about: Option<String>,
    pub routes: Vec<String>,
    pub effort: Option<String>,
    subagents: Option<Vec<String>>,
    pub web: bool,
    pub search: Option<String>,
    pub clarify: bool,
    pub mcp: Vec<String>,
    pub tools: Vec<String>,
    pub system_prompt: Option<String>,
    view: Option<ViewConfig>,
    limits: Option<RunLimitsConfig>,
    stop: Option<StopConfig>,
}

/// The built-in roles: name, settings (if any) and prompt. A user role with the same name takes precedence.
const BUILT_IN: [(&str, Option<&str>, &str); 5] = crate::prompts::roles::BUILT_IN_ROLES;
/// The role for conversation. It has no file access, so it works in any directory.
pub const TALK: &str = crate::prompts::roles::TALK_ROLE;
/// The roles used when the user names none. A project can't override them.
const DEFAULT_ROLES: [&str; 2] = [PLAIN, TALK];
/// The role from which roles without settings inherit.
pub const PLAIN: &str = crate::prompts::roles::DEFAULT_LOOK_ROLE;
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

fn parse<T: DeserializeOwned>(raw: &str) -> Result<T, String> {
    // This pass reports syntax errors with their line. The next one detects duplicate names.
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

/// Describe an error in a settings file. The parser's own message lists every valid setting, which obscures
/// the relevant one.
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

/// The credential files of all routes and search services. An unreadable configuration file is an error,
/// because it could name a credential file that must be protected.
pub(crate) fn keys(config: &Path) -> Result<Vec<String>, String> {
    let mut all = keys_in(&config.join("routes"))?;
    let search = config.join("search");
    if search.exists() {
        all.extend(keys_in(&search)?);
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

/// Read a file of a role. A project's role must not be a symlink: it could point to a private file, whose
/// contents would be sent to the model.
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

/// Open `.skein/roles/NAME` below a directory, rejecting symlinks at each of the three steps. Checking the
/// path before opening it would allow a symlink to be inserted in between.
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

fn files(folder: &Path, name: &str, from: From) -> Result<Option<Files>, String> {
    let [json, md] = ["json", "md"].map(|end| folder.join(format!("{name}.{end}")));
    let (settings, words) = (text(&json, from)?, text(&md, from)?);
    let there = [
        settings.is_some().then_some(json),
        words.is_some().then_some(md),
    ]
    .into_iter()
    .flatten()
    .collect();
    Ok((settings.is_some() || words.is_some()).then_some((settings, words, there)))
}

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

/// Merge a role's own settings with the inherited ones. Limits are merged individually.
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

/// The user role that determines which routes this role can use, and in which another route can be allowed.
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

/// The first user role that inherits from this one, works now and would stop working with the given settings,
/// together with the reason. Project roles are not considered, so that a project can't prevent the user from
/// changing a role.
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
    // Overriding only the prompt of a built-in role keeps its settings, so it doesn't grant file access.
    let settings = settings.or_else(|| {
        base(name)
            .filter(|_| from != From::Project)
            .map(str::to_string)
    });
    let bad = |e: String| match files.first() {
        Some(file) => reworded(&e, |e| format!("role {name:?}: {}: {e}", short(file))),
        None => reworded(&e, |e| format!("role {name:?}: {e}")),
    };
    let own: RoleFile = settings
        .as_deref()
        .map_or(Ok(RoleFile::default()), parse)
        .map_err(bad)?;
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
            "subagents",
            "web",
            "search",
            "clarify",
            "mcp",
            "tools",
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
    let Some(like) = like else {
        return Ok(whole(own, told, about, from, None, files));
    };
    // Only one level of inheritance is allowed, so that permissions can be found in a single other file.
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
    if from != From::User {
        let (own, most) = (
            file.limits.take().unwrap_or_default(),
            there.limits.unwrap_or_default(),
        );
        file.limits = Some(RunLimitsConfig {
            max_requests: own.max_requests.min(most.max_requests),
            max_tool_calls: own.max_tool_calls.min(most.max_tool_calls),
            max_wall_seconds: own.max_wall_seconds.min(most.max_wall_seconds),
            max_subagent_requests: own.max_subagent_requests.min(most.max_subagent_requests),
            max_searches: own.max_searches.min(most.max_searches),
        });
    }
    // A prompt written for a role with file access doesn't suit a conversation without it.
    let blind = name == TALK
        && from != From::Project
        && file.view.as_ref().is_none_or(Option::is_none)
        && there.view.is_some_and(|v| v.is_some());
    let first = words_there
        .map(|w| heading(&w).1)
        .filter(|w| !w.is_empty())
        .or(there.system_prompt);
    let first = first.filter(|_| !blind);
    let told = [first, told]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join("\n\n");
    files.extend(files_there);
    Ok(whole(
        file,
        Some(told).filter(|t| !t.is_empty()),
        about,
        from,
        Some(like),
        files,
    ))
}

fn whole(
    file: RoleFile,
    system_prompt: Option<String>,
    about: Option<String>,
    from: From,
    like: Option<String>,
    files: Vec<PathBuf>,
) -> Role {
    Role {
        from,
        like,
        files,
        about,
        routes: file.routes.unwrap_or_default(),
        effort: file.effort,
        subagents: file.subagents,
        web: file.web.unwrap_or(false),
        search: file.search,
        clarify: file.clarify.unwrap_or(false),
        mcp: file.mcp.unwrap_or_default(),
        tools: file.tools.unwrap_or_default(),
        system_prompt,
        view: file.view.flatten(),
        limits: file.limits,
        stop: file.stop,
    }
}

/// The prompt of a role as stored in its file, for use as a template.
pub fn prompt_of(config: &Path, name: &str, here: &Path) -> Option<String> {
    find(config, name, here).ok()?.1 .1
}

/// The prompt of a built-in role for which the user has defined settings but no prompt. The prompt of `talk`
/// says that there is no file access, so it applies only in that case.
fn default_prompt(name: &str, settings: &str) -> Option<String> {
    let own: Value = serde_json::from_str(settings).ok()?;
    let fits = name != TALK || own.get("view").is_some_and(Value::is_null);
    built_in_prompt(name)
        .filter(|_| fits && own.get("system_prompt").is_none())
        .map(str::to_string)
}

pub fn built_in_prompt(name: &str) -> Option<&'static str> {
    BUILT_IN.iter().find(|s| s.0 == name).map(|s| s.2)
}

/// The default settings of a built-in role, which apply unless the user has overridden them.
pub fn base(name: &str) -> Option<&'static str> {
    BUILT_IN.iter().find(|s| s.0 == name)?.1
}

/// The role used when the user names none: `look`, or `talk` if the directory can't be exposed to commands.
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

/// The names of all roles available in this directory: the user's, the project's and the built-in ones.
pub fn all(config: &Path, here: &Path) -> Vec<String> {
    let mut all = user_roles(config);
    let ours = BUILT_IN
        .iter()
        .filter(|_| config.join(format!("roles/{PLAIN}.json")).exists());
    let mut theirs = project(here).map_or(Vec::new(), |p| named(&p));
    // Skip project roles that can't be selected because of their name. The name is untrusted text.
    theirs.retain(|n| !DEFAULT_ROLES.contains(&n.as_str()) && check_name("role", n).is_ok());
    for name in theirs.into_iter().chain(ours.map(|s| s.0.to_string())) {
        if !all.contains(&name) {
            all.push(name);
        }
    }
    all
}

/// The names of the routes a role can use, in order of preference.
pub fn routes(config: &Path, role: &str, here: &Path) -> Result<Vec<String>, String> {
    open(config, role, here).map(|r| r.routes)
}

impl Role {
    /// Where the role is defined and which role it inherits from.
    pub fn origin(&self) -> String {
        match (self.origin_of(), &self.like) {
            (Some(o), _) => Origin::words(Some(&o)),
            (None, like) => like
                .as_ref()
                .map_or(String::new(), |l| format!("inherits from {l}")),
        }
    }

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
        for path in view
            .iter_mut()
            .flat_map(|config| config.read.iter_mut().chain(&mut config.write))
            .filter(|path| *path == ".")
        {
            *path = here
                .to_str()
                .ok_or("the path of this directory is not valid UTF-8")?
                .to_string();
        }
        Ok(view)
    }

    /// Whether the model can start subagents of any kind.
    pub fn can_start_subagents(&self) -> bool {
        self.view.is_some() || self.subagents_can_go_online()
    }

    /// Whether subagents can use the web or search. Downloaded pages are examined with sandboxed commands, so
    /// this requires a system where sandboxing is available.
    pub fn subagents_can_go_online(&self) -> bool {
        SANDBOX_AVAILABLE && (self.web || self.search.is_some())
    }

    /// Why commands in this role can't run in the current directory, if so.
    pub fn blocked_reason(&self, config: &Path, here: &Path) -> Option<String> {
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
        )
    }

    /// The settings that the role defines itself, for editing: view, limits, spending thresholds and subagents.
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

    /// The metered routes that subagents could use if the thread itself uses `own`.
    pub fn paid_subagents(&self, config: &Path, own: &str) -> Vec<String> {
        let all = if self.can_start_subagents() {
            offers(config, self, own)
        } else {
            Vec::new()
        };
        let paid = |n: &String| route_file(config, n).is_some_and(|r| r.spends_money());
        all.into_iter().map(|o| o.route).filter(paid).collect()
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

    /// A one-line summary: purpose, file access and routes. If the role has no description, its prompt is
    /// included. Text from a project role is quoted, so that it can't be mistaken for information from Skein.
    pub fn summary(&self, config: &Path, here: &Path) -> String {
        let told = self.system_prompt.clone().filter(|_| self.about.is_none());
        let (mut about, mut told) = (self.about.clone(), told);
        if self.from == From::Project {
            told = about
                .take()
                .or(told)
                .map(|t| format!("“{}”", t.replace(['“', '”'], "'")));
        }
        let reach = match self.blocked_reason(config, here) {
            Some(why) => format!("{}, but not here: {why}", self.reach()),
            None => self.reach(),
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

/// Load a route from its file, or return `None` if it can't be read.
pub fn route_file(folder: &Path, route: &str) -> Option<RouteConfig> {
    load_route(folder, route).ok()
}

/// Load a route and apply the preferences of a role.
pub fn route_in(folder: &Path, route: &str, role: &str, here: &Path) -> Option<RouteConfig> {
    let mut file = route_file(folder, route)?;
    // If the role can't be loaded, the result would be misleading, for example by reporting a change that
    // didn't happen.
    apply_preferred_effort(&mut file, open(folder, role, here).ok()?.effort.as_deref());
    Some(file)
}

/// Apply the preferred effort of a role if the model supports it. Otherwise it is ignored.
fn apply_preferred_effort(route: &mut RouteConfig, effort: Option<&str>) {
    if let Some(effort) = effort.filter(|e| route.levels().iter().any(|l| l == e)) {
        route.reasoning_effort = Some(effort.to_string());
    }
}

/// The routes available for subagents of a thread that uses `own`, with the descriptions given to the model.
/// Unreadable routes are omitted.
fn offers(folder: &Path, file: &Role, own: &str) -> Vec<Offer> {
    let all = file.subagents.as_ref().unwrap_or(&file.routes).iter();
    let one = |name: &String| {
        let route = route_file(folder, name)?;
        // Metered routes other than the thread's own require explicit permission in the role.
        if file.subagents.is_none() && name != own && route.spends_money() {
            return None;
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
            (Billing::Subscription, _) => None,
        };
        let levels = route.levels();
        let efforts = (!levels.is_empty()).then(|| format!("effort {}", levels.join("/")));
        let words = [
            Some(route.model.clone()),
            route.good_for.clone().or(known.map(Into::into)),
            paid,
            efforts,
        ];
        Some(Offer {
            route: name.clone(),
            words: words.into_iter().flatten().collect::<Vec<_>>().join("; "),
        })
    };
    all.filter_map(one).collect()
}

/// The context size of a route's model, if known.
pub fn context_limit(folder: &Path, route: &str) -> Option<u64> {
    route_file(folder, route)?.context_tokens
}

/// The settings for one run in the directory `here`: a role and one of its routes. Also returns the name of
/// that route.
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
    let first = file
        .routes
        .first()
        .ok_or_else(|| format!("role {role:?} doesn't name any routes"))?;
    let route_name = match route {
        Some(name) if file.routes.iter().any(|r| r == name) => name,
        Some(name) => {
            return Err(format!(
                "role {role:?} doesn't allow route {name:?}; allowed routes: {}",
                file.routes.join(", ")
            ))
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
    let subagents = if file.can_start_subagents() {
        offers(folder, &file, &route_name)
    } else {
        Vec::new()
    };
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
        subagent: false,
        pages: None,
        clarify: file.clarify,
        mcp: file.mcp,
        custom_tools: file.tools,
        config_dir: Some(folder.to_path_buf()),
        origin,
    };
    // A role can have both metered and other routes. Spending thresholds matter only if money can be spent.
    if !cfg.spends_money() && cfg.search.is_none() {
        cfg.stop = None;
    }
    // The role was validated above, so remaining errors are usually in the route.
    cfg.validate()
        .map_err(|e| format!("route {route_name:?}: {e}"))?;
    Ok((cfg, route_name))
}
