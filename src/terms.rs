//! The terms of a thread: its directory, prompt, permissions and route.
//!
//! Terms are recorded when a thread starts and whenever the user changes them. They are never
//! re-derived from the current settings or the current directory. If the recorded terms cannot be
//! verified or no longer match the settings, the thread cannot continue until the user decides.

use crate::access::Access;
use crate::config::{Billing, DelegationStyle, RouteConfig};
use crate::provider::claude_code;
use crate::role::{keys, settings, From, Origin};
use crate::run::{RunConfig, ViewSettings};
use crate::sandbox::plain_path;
use crate::search::SearchService;
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{json, Map, Value};
use std::collections::BTreeSet;
use std::path::Path;

/// The terms that a thread keeps: where it works, what it may do and who answers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Terms {
    /// The canonical path, so that a symlink changed later cannot redirect the thread.
    pub folder: String,
    /// The role's prompt when the thread started.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub system: Option<String>,
    /// Deterministic snapshot of local CLI tool guidance persisted when the thread started (or
    /// adopted via `-C`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool_guidance: Option<String>,
    /// Everything that grants authority. New records always write this shape.
    pub access: Access,
    /// Prompts a lead may choose for subagents. It grants no access, so it stays outside `Access`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prompts: Option<Vec<String>>,
    /// Providers the user confirmed for this thread before they received any history.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub confirmed_providers: Vec<String>,
    /// Set when this value was read from the flat fields of an older journal.
    #[serde(skip)]
    pub legacy: bool,
    /// The delegation aggressiveness style in effect for this thread.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub delegation: Option<DelegationStyle>,
    /// The user pinned this delegation style to the thread. It persists across turns and role
    /// changes.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub delegation_pinned: bool,
    /// The origin of the role and the role it inherits from, unless it is one of the user's own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub origin: Option<Origin>,
    /// Why commands have no local file access although the role names a view.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub view_notice: Option<String>,
    pub route: Route,
}

/// The journal shape of a `Terms` record, including the flat fields of older versions.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TermsRaw {
    folder: String,
    #[serde(default)]
    system: Option<String>,
    #[serde(default)]
    tool_guidance: Option<String>,
    #[serde(default)]
    access: Option<Access>,
    #[serde(default)]
    prompts: Option<Vec<String>>,
    #[serde(default)]
    confirmed_providers: Vec<String>,
    #[serde(default)]
    reads: Vec<String>,
    #[serde(default)]
    writes: Vec<String>,
    #[serde(default)]
    web: bool,
    #[serde(default)]
    search: Option<Box<SearchService>>,
    #[serde(default)]
    mcp: Vec<String>,
    #[serde(default)]
    tools: Vec<String>,
    #[serde(default)]
    delegation: Option<DelegationStyle>,
    #[serde(default)]
    delegation_pinned: bool,
    #[serde(default)]
    origin: Option<Origin>,
    #[serde(default)]
    view_notice: Option<String>,
    route: Route,
}

impl<'de> Deserialize<'de> for Terms {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let raw = TermsRaw::deserialize(deserializer)?;
        let (access, legacy) = match raw.access {
            Some(access) => (access, false),
            None => (
                Access {
                    reads: raw.reads,
                    writes: raw.writes,
                    web: raw.web,
                    search: raw.search,
                    subagent_web: false,
                    subagent_search: None,
                    mcp: raw.mcp,
                    tools: raw.tools,
                    subagent_models: vec![raw.route.name.clone()],
                    limits: Default::default(),
                    stop: Default::default(),
                    command_seconds: 60,
                    max_output_bytes: 16_384,
                },
                true,
            ),
        };
        Ok(Self {
            folder: raw.folder,
            system: raw.system,
            tool_guidance: raw.tool_guidance,
            access,
            prompts: raw.prompts,
            confirmed_providers: raw.confirmed_providers,
            legacy,
            delegation: raw.delegation,
            delegation_pinned: raw.delegation_pinned,
            origin: raw.origin,
            view_notice: raw.view_notice,
            route: raw.route,
        })
    }
}

/// Everything that determines who receives the thread, which model answers and how it is billed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Route {
    /// The name of the route file.
    pub name: String,
    pub base_url: String,
    /// The full model name that a request contains.
    pub model: String,
    pub billing: Billing,
    /// The providers that the route pins, if any.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub providers: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effort: Option<String>,
    /// The user pinned this effort to the thread. It overrides the route and persists across route
    /// changes.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub effort_pinned: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tier: Option<String>,
    /// The path of the credential file, which identifies the account that is billed. Never the key
    /// itself.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key_file: Option<String>,
    /// The provider name required in a response, if the route specifies one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub only_from: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub only_as: Option<String>,
    /// Other settings that affect requests, such as caching, `max_tokens` and additional request
    /// fields. Prices and context sizes are excluded because they only describe the model. `None`
    /// if the thread predates this field.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub settings: Option<Map<String, Value>>,
}

/// The changes requested for the current run.
#[derive(Debug, Clone, Copy, Default)]
pub struct TermChanges<'a> {
    /// The route to use, if the user asked for another.
    pub route: Option<&'a str>,
    /// Pin the thread to this effort, or use `UNPINNED` to restore the route's effort.
    pub effort: Option<&'a str>,
    /// Pin the thread to this delegation style, or use `UNPINNED` to restore the role's default.
    pub delegation: Option<&'a str>,
    /// Continue in another directory, using the current settings of the role.
    pub here: bool,
    /// Set if the thread is a subagent.
    pub subagent: Option<Subagent>,
    /// Optional lead `(reads, writes)` bounds for a subagent so continuation and `-C` always stay
    /// within the intersection of the lead's and specialist's views.
    pub lead_bounds: Option<(&'a [String], &'a [String])>,
}

/// A subagent's access, relative to that of its lead (`Reads` grants read-only view access).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Subagent {
    Reads,
    /// Can also change the files that the role can change.
    Changes,
    /// Has no file access. Can read public web pages, search for them, or both.
    Outside {
        web: bool,
        search: bool,
    },
}

impl Subagent {
    /// The kind of subagent that these terms describe.
    pub fn of(terms: &Terms) -> Self {
        match (terms.outside(), terms.access.writes.is_empty()) {
            (true, _) => Self::Outside {
                web: terms.access.web,
                search: terms.access.search.is_some(),
            },
            (_, true) => Self::Reads,
            (_, false) => Self::Changes,
        }
    }
}

/// The settings for a run, and the terms that apply to the thread from now on.
#[derive(Debug, Clone)]
pub struct RunSettings {
    pub cfg: RunConfig,
    pub terms: Terms,
    /// The role's prompt has changed since the thread started. The thread keeps its original
    /// prompt.
    pub prompt_changed: bool,
    /// The host's local CLI tool guidance has changed since the thread started. The thread keeps
    /// its original guidance.
    pub tool_guidance_changed: bool,
}

/// The keyword that removes a pinned effort.
pub const UNPINNED: &str = "default";

/// Apply a pinned effort. An unsupported effort is rejected, never replaced by a similar one.
pub fn pin(cfg: &mut RunConfig, route: &str, effort: Option<&str>) -> Result<(), String> {
    let Some(effort) = effort else { return Ok(()) };
    let levels = cfg.route.levels();
    if levels.iter().any(|l| l == effort) {
        cfg.route.reasoning_effort = Some(effort.to_string());
        return Ok(());
    }
    Err(match levels.as_slice() {
        [] => format!("route {route:?} doesn't list the efforts its model supports, so {effort:?} can't be pinned"),
        some => format!("route {route:?} supports effort {}, not {effort:?}", some.join(", ")),
    })
}

/// The canonical path of the directory, which must exist.
fn resolved(folder: &Path) -> Result<String, String> {
    let real = folder
        .canonicalize()
        .map_err(|e| format!("directory {}: {e}", folder.display()))?;
    if !real.is_dir() {
        return Err(format!("{} is not a directory", real.display()));
    }
    plain_path(&real)
}

/// The settings of a role, with its directories resolved to canonical paths. Opening the view fails
/// if any of these paths has been redirected in the meantime.
fn resolve_settings(
    config: &Path,
    role: &str,
    route: Option<&str>,
    here: &str,
    subagent: Option<Subagent>,
) -> Result<(RunConfig, String), String> {
    let (mut cfg, route) = settings(config, role, route, Path::new(here))?;
    if let Some(may) = subagent {
        // Subagents cannot start subagents or delegate to other roles.
        cfg.subagent = true;
        cfg.subagents.clear();
        cfg.specialists.clear();
        cfg.delegate_roles.clear();
        cfg.auto_delegate = false;
        cfg.delegation = None;
        cfg.allow_project_roles.clear();
        cfg.clarify = false;
        cfg.mcp.clear();
        cfg.custom_tools.clear();
        if let Some(view) = cfg.view.as_mut().filter(|_| may != Subagent::Changes) {
            view.write.clear();
        }
        let more = match may {
            Subagent::Reads => crate::prompts::subagents::SUBAGENT_READ_ONLY.to_string(),
            Subagent::Changes => crate::prompts::subagents::SUBAGENT_WRITABLE.to_string(),
            Subagent::Outside { web, search } => {
                if web && !cfg.web {
                    return Err(format!(
                        "role {role:?} doesn't allow web access; set \"web\": true in its file"
                    ));
                }
                if search && cfg.search.is_none() {
                    return Err(format!(
                        "role {role:?} doesn't allow search; set \"search\" in its file"
                    ));
                }
                // Commands on downloaded pages use the timeout and output limit of the role's view,
                // if it has one.
                cfg.pages = Some(match cfg.view.take() {
                    Some(v) => ViewSettings {
                        read: Vec::new(),
                        ..v
                    },
                    None => ViewSettings {
                        keys: keys(config)?,
                        ..ViewSettings::default()
                    },
                });
                // The role's prompt is withheld as well, because it was written for models with
                // file access.
                cfg.system_prompt = None;
                let recipient = cfg
                    .search
                    .as_ref()
                    .filter(|_| search)
                    .map(|service| service.recipient());
                crate::prompts::subagents::online_subagent_instructions(web, recipient.as_deref())
            }
        };
        let (web, search) = if let Subagent::Outside { web, search } = may {
            (web, search)
        } else {
            (false, false)
        };
        cfg.web = web;
        cfg.search = cfg.search.filter(|_| search);
        if cfg.search.is_none() && !cfg.spends_money() {
            // The spending threshold was needed only for searches, which this subagent cannot make.
            cfg.stop = None;
        }
        cfg.system_prompt = Some(crate::prompts::subagents::assemble_subagent_system_prompt(
            cfg.system_prompt.as_deref(),
            &more,
        ));
    }
    if subagent.is_none() {
        if let Some(service) = &cfg.search {
            crate::search::check_credential_file(service)?;
        }
        let excluded = cfg
            .view
            .as_ref()
            .and_then(crate::role::excluded_view_reason);
        if let Some(why) = excluded {
            let view = cfg.view.as_ref().expect("the excluded view is present");
            let writable = !view.write.is_empty();
            if !writable && (cfg.web || cfg.search.is_some()) {
                cfg.view = None;
                cfg.system_prompt = crate::role::open(config, role, Path::new(here))
                    .ok()
                    .and_then(|role| role.own_prompt);
                cfg.view_notice = Some(if why.contains("home") {
                    "home directory excluded; running without local file access (web subagents only)".to_string()
                } else {
                    "Skein directory excluded; running without local file access (web subagents only)".to_string()
                });
            } else if why.contains("home") && !writable {
                return Err(format!(
                    "cannot expose home directory; enable web or search on role {role:?}, use -r talk, or run in a project directory"
                ));
            } else {
                let folder = view
                    .read
                    .iter()
                    .chain(view.write.iter())
                    .find(|folder| {
                        crate::sandbox::exclusion_reason_for(Path::new(folder)).is_some()
                    })
                    .cloned()
                    .unwrap_or_else(|| here.to_string());
                return Err(format!(
                    "view directory {folder:?} {why}; use -r talk or run in a project directory"
                ));
            }
        }
    }
    if let Some(view) = &mut cfg.view {
        for folder in view.read.iter_mut().chain(&mut view.write) {
            *folder = resolved(Path::new(folder))?;
        }
        view.resolved = true;
    }
    Ok((cfg, route))
}

/// Apply a requested delegation style or a previously pinned style. Returns whether the result is
/// pinned.
fn apply_delegation(
    cfg: &mut RunConfig,
    requested: Option<&str>,
    old_pinned: Option<DelegationStyle>,
) -> Result<bool, String> {
    let requested_style = match requested {
        Some(UNPINNED) => None,
        Some(raw) => Some(DelegationStyle::parse(raw)?),
        None => None,
    };
    if cfg.subagent {
        cfg.delegation = None;
        return Ok(false);
    }
    if let Some(style) = requested_style {
        cfg.delegation = Some(style);
        return Ok(true);
    }
    if requested == Some(UNPINNED) {
        return Ok(false);
    }
    match old_pinned {
        Some(style) => {
            cfg.delegation = Some(style);
            Ok(true)
        }
        None => Ok(false),
    }
}

impl Terms {
    /// Whether the thread can access the web or a search service, and therefore has no access to
    /// files.
    pub fn outside(&self) -> bool {
        self.access.web || self.access.search.is_some()
    }

    /// Whether the thread can continue after its directory was moved or deleted. This requires that
    /// it has no file access and that its role is not defined in that directory.
    fn is_independent_of_directory(&self) -> bool {
        self.access.reads.is_empty()
            && !self
                .origin
                .as_ref()
                .is_some_and(|o| o.from == From::Project)
    }

    /// The access implied by a run configuration.
    fn access_of(cfg: &RunConfig) -> Access {
        let online = cfg.pages.is_some();
        let view = cfg.view.as_ref().or(cfg.pages.as_ref());
        let (reads, writes) = if online {
            (Vec::new(), Vec::new())
        } else {
            cfg.view.as_ref().map_or((Vec::new(), Vec::new()), |v| {
                (v.read.clone(), v.write.clone())
            })
        };
        let lead = !cfg.subagent && !online;
        Access {
            reads,
            writes,
            web: online && cfg.web,
            search: if online {
                cfg.search.clone().map(Box::new)
            } else {
                None
            },
            subagent_web: lead && cfg.web,
            subagent_search: if lead {
                cfg.search.clone().map(Box::new)
            } else {
                None
            },
            mcp: if cfg.subagent || online {
                Vec::new()
            } else {
                cfg.mcp.clone()
            },
            tools: if cfg.subagent || online {
                Vec::new()
            } else {
                cfg.custom_tools.clone()
            },
            subagent_models: if lead {
                cfg.subagents.iter().map(|o| o.route.clone()).collect()
            } else {
                Vec::new()
            },
            limits: cfg.limits.clone().unwrap_or_default(),
            stop: cfg.stop.clone().unwrap_or_default(),
            command_seconds: view.map_or(60, |v| v.timeout_seconds),
            max_output_bytes: view.map_or(16_384, |v| v.max_output_bytes),
        }
    }

    /// The terms of this configuration for this directory and route.
    fn of(cfg: &RunConfig, folder: String, route: String) -> Self {
        Self {
            folder,
            system: cfg.system_prompt.clone(),
            tool_guidance: cfg.tool_guidance.clone(),
            access: Self::access_of(cfg),
            prompts: (!cfg.delegate_roles.is_empty()).then(|| cfg.delegate_roles.clone()),
            confirmed_providers: Vec::new(),
            legacy: false,
            delegation: cfg.delegation,
            delegation_pinned: false,
            origin: cfg.origin.clone(),
            view_notice: cfg.view_notice.clone(),
            route: Route::of(route, &cfg.route),
        }
    }

    /// The terms of a new thread that starts in `here`.
    pub fn first(
        config: &Path,
        role: &str,
        requested: TermChanges,
        here: &Path,
    ) -> Result<RunSettings, String> {
        Self::first_with_guidance(
            config,
            role,
            requested,
            here,
            crate::tools::live_tool_guidance,
        )
    }

    /// Like [`Terms::first`], but uses a caller-supplied tool-guidance generator (for deterministic
    /// tests).
    pub fn first_with_guidance(
        config: &Path,
        role: &str,
        requested: TermChanges,
        here: &Path,
        guidance_for: impl Fn(bool) -> String,
    ) -> Result<RunSettings, String> {
        let folder = match requested.subagent {
            // Web subagents do not use the lead's directory, so it does not have to exist.
            Some(Subagent::Outside { .. }) => resolved(here).or_else(|_| plain_path(here))?,
            _ => resolved(here)?,
        };
        let (mut cfg, route) =
            resolve_settings(config, role, requested.route, &folder, requested.subagent)?;
        clamp_subagent_view(&mut cfg, requested)?;
        // Persist deterministic local CLI tool guidance only for local command views when enabled
        // by the role.
        if cfg.view.is_some() && cfg.pages.is_none() && cfg.tool_guidance_enabled {
            let writable = cfg.view.as_ref().is_some_and(|v| !v.write.is_empty());
            cfg.tool_guidance = Some(guidance_for(writable));
        }
        let effort = requested.effort.filter(|e| *e != UNPINNED);
        pin(&mut cfg, &route, effort)?;
        let delegation_pinned = apply_delegation(&mut cfg, requested.delegation, None)?;
        let mut terms = Self::of(&cfg, folder, route);
        terms.route.effort_pinned = effort.is_some();
        terms.delegation_pinned = delegation_pinned;
        Ok(RunSettings {
            terms,
            cfg,
            prompt_changed: false,
            tool_guidance_changed: false,
        })
    }

    /// Check that the directory and the route are unchanged, regardless of the thread's own role.
    pub fn check_unchanged(&self, config: &Path, _like: &str) -> Result<(), String> {
        let folder = if self.is_independent_of_directory() {
            self.folder.clone()
        } else {
            resolved(Path::new(&self.folder))?
        };
        if folder != self.folder {
            return Err(format!("{} now resolves to {folder}", self.folder));
        }
        let file = crate::role::route_file(config, &self.route.name)
            .ok_or_else(|| format!("route {:?} doesn't exist or can't be read", self.route.name))?;
        let now = Route {
            effort: self.route.effort.clone(),
            effort_pinned: self.route.effort_pinned,
            ..Route::of(self.route.name.clone(), &file)
        };
        match now.is(&self.route) {
            true => Ok(()),
            false => Err(format!(
                "route {:?} has changed: {}",
                now.name,
                now.changes(&self.route)
            )),
        }
    }

    /// The effort to which the thread is pinned.
    pub fn pinned(&self) -> Option<&str> {
        self.route
            .effort
            .as_deref()
            .filter(|_| self.route.effort_pinned)
    }

    /// The terms for continuing a thread. `old` is `None` if the thread predates recorded terms.
    pub fn next(
        old: Option<&Self>,
        config: &Path,
        role: &str,
        requested: TermChanges,
        stands: &Path,
    ) -> Result<RunSettings, String> {
        Self::next_with_guidance(
            old,
            config,
            role,
            requested,
            stands,
            crate::tools::live_tool_guidance,
        )
    }

    /// Like [`Terms::next`], but uses a caller-supplied tool-guidance generator (for deterministic
    /// tests).
    pub fn next_with_guidance(
        old: Option<&Self>,
        config: &Path,
        role: &str,
        requested: TermChanges,
        stands: &Path,
        guidance_for: impl Fn(bool) -> String,
    ) -> Result<RunSettings, String> {
        let Some(old) = old else {
            return Err(
                "this thread predates recorded directories; specify its directory with -C"
                    .to_string(),
            );
        };
        let role_file = crate::role::open(config, role, Path::new(&old.folder)).ok();
        let new_folder = if requested.here {
            let folder = resolved(stands)?;
            let probe = if old.is_independent_of_directory() {
                old.folder.clone()
            } else {
                resolved(Path::new(&old.folder)).unwrap_or_else(|_| old.folder.clone())
            };
            if !old.is_independent_of_directory() {
                let _ = probe;
            }
            folder
        } else {
            let now = if old.is_independent_of_directory() {
                Ok(old.folder.clone())
            } else {
                resolved(Path::new(&old.folder))
            };
            let now = now.map_err(|e| {
                format!(
                    "the directory of this thread is not available: {e}; specify another one with -C"
                )
            })?;
            if now != old.folder {
                return Err(format!(
                    "the directory of this thread, {}, now resolves to {now}; specify the directory to continue in with -C",
                    old.folder
                ));
            }
            now
        };
        let mut access = old.access.clone();
        if requested.here && new_folder != old.folder {
            let move_own = |list: &mut Vec<String>| {
                for path in list.iter_mut() {
                    if *path == old.folder {
                        *path = new_folder.clone();
                    }
                }
            };
            move_own(&mut access.reads);
            move_own(&mut access.writes);
            for path in access.reads.iter().chain(&access.writes) {
                if let Some(why) = crate::sandbox::exclusion_reason_for(Path::new(path)) {
                    return Err(format!("view directory {path:?} {why}"));
                }
            }
        }
        if old.legacy {
            if let Some(role_cfg) = &role_file {
                let (_, role_limits, role_stop, _) = role_cfg.parts();
                access.limits.max_requests =
                    access.limits.max_requests.min(role_limits.max_requests);
                access.limits.max_tool_calls =
                    access.limits.max_tool_calls.min(role_limits.max_tool_calls);
                access.limits.max_wall_seconds = access
                    .limits
                    .max_wall_seconds
                    .min(role_limits.max_wall_seconds);
                access.limits.max_subagent_requests = access
                    .limits
                    .max_subagent_requests
                    .min(role_limits.max_subagent_requests);
                access.limits.max_searches =
                    access.limits.max_searches.min(role_limits.max_searches);
                access.limits.max_subagent_concurrency = access
                    .limits
                    .max_subagent_concurrency
                    .min(role_limits.max_subagent_concurrency);
                let picos = |s: &str| {
                    crate::money::PicoUsd::parse_decimal_str(s, false).unwrap_or_default()
                };
                if picos(&role_stop.warn_usd) < picos(&access.stop.warn_usd) {
                    access.stop.warn_usd = role_stop.warn_usd.clone();
                }
                if picos(&role_stop.stop_usd) < picos(&access.stop.stop_usd) {
                    access.stop.stop_usd = role_stop.stop_usd.clone();
                }
            }
        }
        // The route is the recorded one unless the user names another. Its file must still match
        // the recorded configuration unless the user explicitly accepts the change with -m.
        let route_name = requested.route.unwrap_or(&old.route.name);
        let mut route_cfg = crate::role::route_file(config, route_name)
            .ok_or_else(|| format!("route {route_name:?} doesn't exist or can't be read"))?;
        let effort = requested.effort.or(old.pinned()).filter(|e| *e != UNPINNED);
        if let Some(effort) = effort {
            let levels = route_cfg.levels();
            if !levels.iter().any(|l| l == effort) {
                let error = match levels.as_slice() {
                    [] => format!(
                        "route {route_name:?} doesn't list the efforts its model supports, so {effort:?} can't be pinned"
                    ),
                    some => format!(
                        "route {route_name:?} supports effort {}, not {effort:?}",
                        some.join(", ")
                    ),
                };
                return Err(match requested.effort {
                    None => format!(
                        "{error}, to which this thread is pinned; choose another effort, or {UNPINNED}, with -e"
                    ),
                    Some(_) => error,
                });
            }
            route_cfg.reasoning_effort = Some(effort.to_string());
        }
        let mut route = Route::of(route_name.to_string(), &route_cfg);
        route.effort_pinned = effort.is_some();
        if requested.route.is_none() && requested.effort.is_none() {
            route.effort = old.route.effort.clone();
            route.effort_pinned = old.route.effort_pinned;
        }
        let same_route = |new: &Route, old: &Route| {
            let asked = requested.effort.is_some();
            let effort = if asked {
                new.effort.clone()
            } else {
                old.effort.clone()
            };
            let effort_pinned = if asked {
                new.effort_pinned
            } else {
                old.effort_pinned
            };
            new.is(&Route {
                effort,
                effort_pinned,
                ..old.clone()
            })
        };
        if requested.route.is_none() && !same_route(&route, &old.route) {
            return Err(format!(
                "route {:?} has changed since this thread last used it: {}; to accept this, use -m {}",
                old.route.name,
                route.changes(&old.route),
                old.route.name
            ));
        }
        // Delegation is behavior, not authority.
        let requested_style = match requested.delegation {
            Some(UNPINNED) => None,
            Some(raw) => Some(DelegationStyle::parse(raw)?),
            None => None,
        };
        let (delegation, delegation_pinned) = if requested.subagent.is_some() {
            (None, false)
        } else if let Some(style) = requested_style {
            (Some(style), true)
        } else if requested.delegation == Some(UNPINNED) {
            (
                role_file.as_ref().map(|r| r.effective_delegation(role)),
                false,
            )
        } else if old.delegation_pinned {
            (old.delegation, true)
        } else {
            (
                old.delegation
                    .or_else(|| role_file.as_ref().map(|r| r.effective_delegation(role))),
                false,
            )
        };
        if let Some((lead_reads, lead_writes)) = requested.lead_bounds {
            if !access.reads.is_empty() {
                let reads = crate::role::intersect_canonical_paths(lead_reads, &access.reads);
                if reads.is_empty() {
                    return Err(
                        "specialist role shares no readable directories with the lead".into(),
                    );
                }
                access.reads = reads;
            }
            if !access.writes.is_empty() {
                let writes = crate::role::intersect_canonical_paths(lead_writes, &access.writes);
                if writes.is_empty() {
                    return Err(
                        "specialist role shares no writable directories with the lead".into(),
                    );
                }
                access.writes = writes;
            }
        }
        let guidance =
            if !access.reads.is_empty() && role_file.as_ref().is_some_and(|r| r.tool_guidance) {
                Some(guidance_for(!access.writes.is_empty()))
            } else {
                None
            };
        let tool_guidance_changed = old.tool_guidance.is_some() && guidance != old.tool_guidance;
        let tool_guidance = if requested.here {
            guidance
        } else {
            old.tool_guidance.clone()
        };
        let terms = Terms {
            folder: new_folder,
            system: old.system.clone(),
            tool_guidance,
            access,
            prompts: old.prompts.clone(),
            confirmed_providers: old.confirmed_providers.clone(),
            legacy: false,
            delegation,
            delegation_pinned,
            origin: old.origin.clone(),
            view_notice: old.view_notice.clone(),
            route,
        };
        let cfg = cfg_from_terms(config, &terms, role_file.as_ref(), role, &requested)?;
        let prompt_changed = role_file
            .as_ref()
            .is_some_and(|r| r.system_prompt != old.system);
        Ok(RunSettings {
            cfg,
            terms,
            prompt_changed,
            tool_guidance_changed,
        })
    }
}

impl Terms {
    /// Continue a thread in another role's settings. Used only by `fork -r` until it is removed;
    /// recorded access otherwise takes precedence over the role.
    pub fn next_as_role(
        old: &Self,
        config: &Path,
        role: &str,
        requested: TermChanges,
        stands: &Path,
    ) -> Result<RunSettings, String> {
        let folder = if requested.here {
            resolved(stands)?
        } else {
            let now = if old.is_independent_of_directory() {
                old.folder.clone()
            } else {
                resolved(Path::new(&old.folder))?
            };
            if now != old.folder {
                return Err(format!(
                    "the directory of this thread, {}, now resolves to {now}; specify the directory to continue in with -C",
                    old.folder
                ));
            }
            now
        };
        let (mut cfg, route) =
            resolve_settings(config, role, requested.route, &folder, requested.subagent)?;
        clamp_subagent_view(&mut cfg, requested)?;
        let effort = requested.effort.or(old.pinned()).filter(|e| *e != UNPINNED);
        pin(&mut cfg, &route, effort)?;
        let pinned_from_old = if old.delegation_pinned {
            old.delegation
        } else {
            None
        };
        let delegation_pinned = apply_delegation(&mut cfg, requested.delegation, pinned_from_old)?;
        if cfg.view.is_some() && cfg.pages.is_none() && cfg.tool_guidance_enabled {
            let writable = cfg.view.as_ref().is_some_and(|v| !v.write.is_empty());
            cfg.tool_guidance = Some(crate::tools::live_tool_guidance(writable));
        }
        let mut terms = Self::of(&cfg, folder, route);
        terms.route.effort_pinned = effort.is_some();
        terms.delegation_pinned = delegation_pinned;
        terms.system.clone_from(&old.system);
        terms.tool_guidance.clone_from(&old.tool_guidance);
        terms.prompts.clone_from(&old.prompts);
        cfg.system_prompt.clone_from(&old.system);
        cfg.tool_guidance.clone_from(&old.tool_guidance);
        Ok(RunSettings {
            cfg,
            terms,
            prompt_changed: false,
            tool_guidance_changed: false,
        })
    }
}

/// Build a run configuration from recorded terms, without re-reading authority from the role.
fn cfg_from_terms(
    config: &Path,
    terms: &Terms,
    role_file: Option<&crate::role::Role>,
    role: &str,
    requested: &TermChanges<'_>,
) -> Result<RunConfig, String> {
    let mut route = crate::role::route_file(config, &terms.route.name).ok_or_else(|| {
        format!(
            "route {:?} doesn't exist or can't be read",
            terms.route.name
        )
    })?;
    route.reasoning_effort = terms.route.effort.clone();
    let access = &terms.access;
    let online = access.web || access.search.is_some();
    let is_subagent = requested.subagent.is_some();
    let view = if access.reads.is_empty() && access.writes.is_empty() {
        None
    } else {
        Some(ViewSettings {
            read: access.reads.clone(),
            write: access.writes.clone(),
            timeout_seconds: access.command_seconds,
            max_output_bytes: access.max_output_bytes,
            resolved: true,
            keys: keys(config)?,
            held: false,
            pages: false,
        })
    };
    let pages = if online {
        Some(ViewSettings {
            read: Vec::new(),
            write: Vec::new(),
            timeout_seconds: access.command_seconds,
            max_output_bytes: access.max_output_bytes,
            resolved: false,
            keys: keys(config)?,
            held: false,
            pages: false,
        })
    } else {
        None
    };
    let search = if online {
        access.search.clone().map(|s| *s)
    } else {
        access.subagent_search.clone().map(|s| *s)
    };
    // A changed search service endpoint, account or mode requires explicit consent (PERM-08).
    for recorded in [access.search.as_deref(), access.subagent_search.as_deref()]
        .into_iter()
        .flatten()
    {
        let current = crate::role::search_file(config, &recorded.name)
            .map_err(|e| format!("search service {:?}: {e}", recorded.name))?;
        if !current.is(recorded) {
            return Err(format!(
                "search service {:?} has changed: it previously searched with {}, not {}; to accept this, use skein set {} search={}",
                recorded.name,
                recorded.recipient(),
                current.recipient(),
                role,
                recorded.name
            ));
        }
    }
    if !is_subagent {
        if let Some(service) = &search {
            crate::search::check_credential_file(service)?;
        }
    }
    let (subagents, excluded_subagent_routes) =
        if !is_subagent && !online && !access.subagent_models.is_empty() {
            crate::role::offers_for(config, &access.subagent_models, &terms.route.name)
        } else {
            (Vec::new(), Vec::new())
        };
    let specialists = role_file
        .filter(|_| !is_subagent && !online)
        .map(|r| crate::role::specialist_offers(config, r, &subagents, Path::new(&terms.folder)))
        .unwrap_or_default();
    let stop = if route.spends_money() || search.is_some() {
        Some(access.stop.clone())
    } else {
        None
    };
    let mut cfg = RunConfig {
        route,
        system_prompt: terms.system.clone(),
        authority: Default::default(),
        view,
        limits: Some(access.limits.clone()),
        stop,
        subagents,
        specialists,
        delegate_roles: role_file.map_or(Vec::new(), |r| r.delegate_roles.clone()),
        auto_delegate: role_file.is_some_and(|r| r.auto_delegate),
        delegation: terms.delegation,
        allow_project_roles: role_file.map_or(Vec::new(), |r| r.allow_project_roles.clone()),
        subagent: is_subagent,
        web: access.subagent_web || access.web,
        search,
        pages,
        clarify: role_file.is_some_and(|r| r.clarify),
        mcp: if is_subagent || online {
            Vec::new()
        } else {
            access.mcp.clone()
        },
        custom_tools: if is_subagent || online {
            Vec::new()
        } else {
            access.tools.clone()
        },
        tool_guidance_enabled: role_file.is_some_and(|r| r.tool_guidance),
        tool_guidance: terms.tool_guidance.clone(),
        config_dir: Some(config.to_path_buf()),
        origin: terms.origin.clone(),
        view_notice: terms.view_notice.clone(),
        excluded_subagent_routes,
    };
    if is_subagent {
        cfg.delegation = None;
    }
    let _ = role;
    cfg.validate()
        .map_err(|e| format!("route {:?}: {e}", terms.route.name))?;
    Ok(cfg)
}

/// Restrict a specialist's view to the directories that its lead can also reach.
fn clamp_subagent_view(cfg: &mut RunConfig, requested: TermChanges<'_>) -> Result<(), String> {
    let Some((lead_reads, lead_writes)) = requested.lead_bounds else {
        return Ok(());
    };
    let Some(view) = &mut cfg.view else {
        return Ok(());
    };
    let reads = crate::role::intersect_canonical_paths(lead_reads, &view.read);
    if reads.is_empty() {
        return Err("specialist role shares no readable directories with the lead".into());
    }
    let writes = if requested.subagent == Some(Subagent::Changes) {
        let w = crate::role::intersect_canonical_paths(lead_writes, &view.write);
        if w.is_empty() {
            return Err("specialist role shares no writable directories with the lead".into());
        }
        w
    } else {
        Vec::new()
    };
    view.read = reads;
    view.write = writes;
    Ok(())
}

/// Settings of a route that affect requests but have no field of their own in `Route`.
fn other_settings(r: &RouteConfig) -> Map<String, Value> {
    let mut out = Map::new();
    for (is, name) in [
        (r.stream, "stream"),
        (r.prompt_cache, "prompt_cache"),
        (r.disable_provider_cache, "disable_provider_cache"),
    ] {
        if is {
            out.insert(name.into(), json!(true));
        }
    }
    out.extend(r.max_tokens.map(|n| ("max_tokens".into(), json!(n))));
    if !r.request.is_empty() {
        out.insert("request".into(), json!(r.request));
    }
    out
}

impl Route {
    /// Whether the routes are equivalent, so that the user does not have to accept a change.
    pub fn is(&self, old: &Self) -> bool {
        let settings = old.settings.clone().or(self.settings.clone());
        *self
            == Self {
                settings,
                ..old.clone()
            }
    }

    /// The terms of a route, recorded under this name.
    pub fn of(name: String, r: &RouteConfig) -> Self {
        Self {
            name,
            base_url: r.base_url.clone(),
            model: r.model.clone(),
            billing: r.billing,
            providers: r.provider_only.clone(),
            effort: r.reasoning_effort.clone(),
            effort_pinned: false,
            tier: r.service_tier.clone(),
            key_file: r.credential_file.clone(),
            only_from: r.expected_response_provider.clone(),
            only_as: r.expected_response_model.clone(),
            settings: Some(other_settings(r)),
        }
    }

    /// The recipient of the thread: the host and, if the route names them, the providers behind it.
    pub fn provider(&self) -> String {
        let host = self.base_url.split('/').nth(2).unwrap_or(&self.base_url);
        match self.providers.as_slice() {
            [] => host.to_string(),
            some => format!("{} at {host}", some.join(", ")),
        }
    }

    /// A short description: model, explicit settings and billing. Unset values are omitted, and the
    /// provider is included only for metered routes.
    pub fn brief(&self) -> String {
        let mut parts = vec![self.model.clone()];
        if let Some(e) = &self.effort {
            parts.push(format!(
                "effort {e}{}",
                if self.effort_pinned { ", pinned" } else { "" }
            ));
        }
        parts.extend(self.tier.iter().map(|t| format!("{t} tier")));
        parts.push(match self.billing {
            Billing::Subscription => self
                .plan()
                .split(',')
                .next()
                .unwrap_or_default()
                .to_string(),
            Billing::Metered => format!("{}, metered", self.provider()),
            Billing::Local => "on this computer".to_string(),
        });
        parts.join(" · ")
    }

    /// The subscription that the route uses.
    pub fn plan(&self) -> &'static str {
        if self.base_url == claude_code::BASE_URL {
            "your Claude plan, through Claude Code"
        } else {
            "your ChatGPT plan"
        }
    }

    /// The changes to the route file since the thread last used it, if the user has to accept them.
    pub fn changed(&self, file: &RouteConfig) -> Option<String> {
        let mut now = Self::of(self.name.clone(), file);
        if self.effort_pinned {
            (now.effort, now.effort_pinned) = (self.effort.clone(), true);
        }
        (!now.is(self)).then(|| now.changes(self))
    }

    /// The differences from `old`, setting by setting.
    pub fn changes(&self, old: &Self) -> String {
        let all = |r: &Self| {
            let mut fields = serde_json::to_value(r)
                .ok()
                .and_then(|v| v.as_object().cloned())
                .unwrap_or_default();
            let settings = fields.remove("settings");
            fields.remove("effort_pinned");
            // Threads that predate this field cannot be compared by it.
            if old.settings.is_some() {
                if let Some(Value::Object(extra)) = settings {
                    fields.extend(extra);
                }
            }
            fields
        };
        let (was, is) = (all(old), all(self));
        let words = |v: Option<&Value>| match v {
            None => "not set".to_string(),
            Some(Value::String(s)) => s.clone(),
            Some(v) => v.to_string(),
        };
        let names: BTreeSet<&String> = was
            .keys()
            .chain(is.keys())
            .filter(|n| was.get(*n) != is.get(*n))
            .collect();
        let one = |n: &String| {
            format!(
                "{} was {}, is {}",
                n.replace('_', " "),
                words(was.get(n)),
                words(is.get(n))
            )
        };
        names.into_iter().map(one).collect::<Vec<_>>().join("; ")
    }
}
