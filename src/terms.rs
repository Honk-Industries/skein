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
    /// Version of `confirmed_providers`. Older journals may contain intent-derived entries that
    /// never reached the provider; version 2 trusts only confirmations written by this protocol.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub confirmed_providers_version: u8,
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

/// The current version of `confirmed_providers` written by this program.
pub const CONFIRMED_PROVIDERS_VERSION: u8 = 2;

fn is_zero(value: &u8) -> bool {
    *value == 0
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
    confirmed_providers_version: u8,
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
            confirmed_providers_version: raw.confirmed_providers_version,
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
    /// The recorded terms of the lead, for a subagent. Its access and limits come from this value.
    pub lead: Option<&'a Terms>,
    /// The prompt chosen for a subagent. It supplies text only; access comes from the lead.
    pub prompt: Option<&'a str>,
    /// Optional lead `(reads, writes)` bounds kept for older callers.
    pub lead_bounds: Option<(&'a [String], &'a [String])>,
    /// Providers confirmed by receipts or earlier trusted records for this continuation.
    pub confirmed_providers: Option<&'a [String]>,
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

/// The settings of a role, with its directories resolved to canonical paths. A directory that
/// cannot be exposed (for example the home directory) starts the thread with files none, which is
/// displayed, instead of failing.
fn resolve_settings(
    config: &Path,
    role: &str,
    route: Option<&str>,
    here: &str,
) -> Result<(RunConfig, String), String> {
    let (mut cfg, route) = settings(config, role, route, Path::new(here))?;
    if let Some(service) = &cfg.search {
        crate::search::check_credential_file(service)?;
    }
    let excluded = cfg
        .view
        .as_ref()
        .and_then(crate::role::excluded_view_reason);
    if let Some(why) = excluded {
        let view = cfg.view.as_ref().expect("the excluded view is present");
        let own = Path::new(here);
        let other = view.read.iter().chain(&view.write).find(|p| {
            Path::new(p) != own && crate::sandbox::exclusion_reason_for(Path::new(p)).is_some()
        });
        if let Some(folder) = other {
            return Err(format!("view directory {folder:?} {why}"));
        }
        if crate::sandbox::exclusion_reason_for(own).is_some() {
            if why.contains("home") {
                cfg.view = None;
                cfg.view_notice = Some(format!("{why}; files: none"));
                cfg.system_prompt = crate::role::open(config, role, own)
                    .ok()
                    .and_then(|role| role.own_prompt)
                    .or(cfg.system_prompt);
            } else {
                return Err(format!("view directory {here:?} {why}"));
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

/// Keep only subagent offers whose provider is already confirmed for the thread. A model may not
/// choose a provider that has not received the thread or been confirmed for it.
fn filter_confirmed_subagents(config: &Path, cfg: &mut RunConfig, terms: &Terms) {
    cfg.subagents.retain(|offer| {
        crate::role::route_file(config, &offer.route).is_some_and(|file| {
            let route = Route::of(offer.route.clone(), &file);
            let provider = route.provider();
            terms.confirmed_providers.iter().any(|p| p == &provider)
        })
    });
    if cfg.subagents.is_empty() {
        cfg.specialists.clear();
        cfg.web = terms.access.web;
        cfg.search = terms.access.search.clone().map(|s| *s);
    }
}

/// Apply the conservative defaults of a legacy flat record and cap them by the current role before
/// the record is compared, continued, or rewritten. Missing limits and command bounds take the
/// lower of the conservative default and the role's value.
pub fn migrate_legacy(terms: &mut Terms, config: &Path, role: &str) -> Result<(), String> {
    if !terms.legacy {
        return Ok(());
    }
    if let Ok(role_cfg) = crate::role::open(config, role, Path::new(&terms.folder)) {
        clamp_legacy_access(&mut terms.access, &role_cfg);
    }
    terms.legacy = false;
    Ok(())
}

/// Cap the fields that a legacy flat record lacked by the values of the role that created it.
fn clamp_legacy_access(access: &mut Access, role: &crate::role::Role) {
    let (view, role_limits, role_stop, _) = role.parts();
    access.limits.max_requests = access.limits.max_requests.min(role_limits.max_requests);
    access.limits.max_tool_calls = access.limits.max_tool_calls.min(role_limits.max_tool_calls);
    access.limits.max_wall_seconds = access
        .limits
        .max_wall_seconds
        .min(role_limits.max_wall_seconds);
    access.limits.max_subagent_requests = access
        .limits
        .max_subagent_requests
        .min(role_limits.max_subagent_requests);
    access.limits.max_searches = access.limits.max_searches.min(role_limits.max_searches);
    access.limits.max_subagent_concurrency = access
        .limits
        .max_subagent_concurrency
        .min(role_limits.max_subagent_concurrency);
    access.command_seconds = access
        .command_seconds
        .min(view.map_or(60, |v| v.timeout_seconds));
    access.max_output_bytes = access
        .max_output_bytes
        .min(view.map_or(16_384, |v| v.max_output_bytes));
    let picos = |s: &str| crate::money::PicoUsd::parse_decimal_str(s, false).unwrap_or_default();
    if picos(&role_stop.warn_usd) < picos(&access.stop.warn_usd) {
        access.stop.warn_usd = role_stop.warn_usd.clone();
    }
    if picos(&role_stop.stop_usd) < picos(&access.stop.stop_usd) {
        access.stop.stop_usd = role_stop.stop_usd.clone();
    }
}

/// Build the settings of a subagent from the recorded access of its lead. A subagent never gets
/// authority beyond the lead's current access, even if its role file changed or its own thread was
/// started under wider access.
fn subagent_settings(
    config: &Path,
    lead: &Terms,
    old: Option<&Terms>,
    requested: TermChanges,
    folder: String,
    role: &str,
    guidance_for: impl Fn(bool) -> String,
) -> Result<RunSettings, String> {
    let may = requested
        .subagent
        .ok_or("a subagent needs its kind of access")?;
    if let Subagent::Outside { web, search } = may {
        if web && !lead.access.subagent_web {
            return Err("the lead does not allow web access for subagents".into());
        }
        if search && lead.access.subagent_search.is_none() {
            return Err("the lead does not allow search for subagents".into());
        }
    }
    let route_name = requested
        .route
        .map(str::to_string)
        .or_else(|| old.map(|t| t.route.name.clone()))
        .unwrap_or_else(|| lead.route.name.clone());
    let mut route_cfg = crate::role::route_file(config, &route_name)
        .ok_or_else(|| format!("route {route_name:?} doesn't exist or can't be read"))?;
    let effort = requested
        .effort
        .filter(|e| *e != UNPINNED)
        .map(str::to_string)
        .or_else(|| old.and_then(|t| t.pinned()).map(str::to_string));
    if let Some(effort) = &effort {
        let levels = route_cfg.levels();
        if !levels.iter().any(|l| l == effort) {
            return Err(match levels.as_slice() {
                [] => format!(
                    "route {route_name:?} doesn't list the efforts its model supports, so {effort:?} can't be pinned"
                ),
                some => format!(
                    "route {route_name:?} supports effort {}, not {effort:?}",
                    some.join(", ")
                ),
            });
        }
        route_cfg.reasoning_effort = Some(effort.clone());
    }
    let mut recorded_route = Route::of(route_name.clone(), &route_cfg);
    recorded_route.effort_pinned = effort.is_some();
    if requested.route.is_none() && requested.effort.is_none() {
        if let Some(old) = old {
            recorded_route.effort = old.route.effort.clone();
            recorded_route.effort_pinned = old.route.effort_pinned;
        }
    }
    if requested.route.is_none() && requested.effort.is_none() {
        if let Some(old) = old {
            if !recorded_route.is(&old.route) {
                return Err(format!(
                    "route {:?} has changed since this thread last used it: {}; to accept this, use -m {}",
                    old.route.name,
                    recorded_route.changes(&old.route),
                    old.route.name
                ));
            }
        }
    }
    let mut access = lead.access.clone();
    access.mcp.clear();
    access.tools.clear();
    access.subagent_models.clear();
    access.subagent_web = false;
    access.subagent_search = None;
    match may {
        Subagent::Outside { web, search } => {
            if let Some(old) = old {
                if !old.outside() {
                    return Err("a file subagent cannot become an online subagent".into());
                }
                if old.access.web != web || old.access.search.is_some() != search {
                    return Err("subagent mode mismatch".into());
                }
            }
            access.reads.clear();
            access.writes.clear();
            access.web = web;
            access.search = if search {
                lead.access.subagent_search.clone()
            } else {
                None
            };
        }
        Subagent::Reads | Subagent::Changes => {
            if let Some(old) = old {
                if old.outside() {
                    return Err("an online subagent cannot become a file subagent".into());
                }
            }
            access.web = false;
            access.search = None;
            access.reads = match old {
                Some(old) => {
                    let reads = crate::role::intersect_canonical_paths(
                        &lead.access.reads,
                        &old.access.reads,
                    );
                    if reads.is_empty()
                        && !lead.access.reads.is_empty()
                        && !old.access.reads.is_empty()
                    {
                        return Err(
                            "the lead no longer allows the subagent's readable directories".into(),
                        );
                    }
                    reads
                }
                None => lead.access.reads.clone(),
            };
            if matches!(may, Subagent::Changes) {
                if old.is_some_and(|o| o.access.writes.is_empty()) {
                    return Err("a read-only subagent cannot become writable".into());
                }
                let lead_writes = lead.access.writes.clone();
                access.writes = match old {
                    Some(old) => {
                        let writes = crate::role::intersect_canonical_paths(
                            &lead_writes,
                            &old.access.writes,
                        );
                        if writes.is_empty()
                            && !lead_writes.is_empty()
                            && !old.access.writes.is_empty()
                        {
                            return Err(
                                "the lead no longer allows the subagent's writable directories"
                                    .into(),
                            );
                        }
                        writes
                    }
                    None => {
                        if lead_writes.is_empty() {
                            return Err(
                                "the lead has no writable directory for the subagent".into()
                            );
                        }
                        lead_writes
                    }
                };
            } else {
                access.writes.clear();
            }
        }
    }
    access.limits = lead.access.limits.clone();
    access.stop = lead.access.stop.clone();
    access.command_seconds = lead.access.command_seconds;
    access.max_output_bytes = lead.access.max_output_bytes;
    let online = access.web || access.search.is_some();
    let keys = keys(config)?;
    let view = if !online && (!access.reads.is_empty() || !access.writes.is_empty()) {
        Some(ViewSettings {
            read: access.reads.clone(),
            write: access.writes.clone(),
            timeout_seconds: access.command_seconds,
            max_output_bytes: access.max_output_bytes,
            resolved: true,
            keys: keys.clone(),
            held: false,
            pages: false,
        })
    } else {
        None
    };
    let pages = if online {
        Some(ViewSettings {
            read: Vec::new(),
            write: Vec::new(),
            timeout_seconds: access.command_seconds,
            max_output_bytes: access.max_output_bytes,
            resolved: false,
            keys: keys.clone(),
            held: false,
            pages: false,
        })
    } else {
        None
    };
    let recipient = if online {
        access.search.as_ref().map(|s| s.recipient())
    } else {
        None
    };
    let more = match may {
        Subagent::Reads => crate::prompts::subagents::SUBAGENT_READ_ONLY.to_string(),
        Subagent::Changes => crate::prompts::subagents::SUBAGENT_WRITABLE.to_string(),
        Subagent::Outside { web, search } => {
            crate::prompts::subagents::online_subagent_instructions(
                web,
                if search { recipient.as_deref() } else { None },
            )
        }
    };
    let system_prompt = if online {
        Some(more)
    } else if old.is_some() && requested.prompt.is_none() {
        old.and_then(|t| t.system.clone())
    } else {
        let base = requested
            .prompt
            .map(str::to_string)
            .or_else(|| lead.system.clone());
        Some(crate::prompts::subagents::assemble_subagent_system_prompt(
            base.as_deref(),
            &more,
        ))
    };
    let tool_guidance = if view.is_some() {
        old.and_then(|t| t.tool_guidance.clone())
            .or_else(|| lead.tool_guidance.clone())
            .or_else(|| Some(guidance_for(!access.writes.is_empty())))
    } else {
        None
    };
    let search = if online {
        access.search.clone().map(|s| *s)
    } else {
        None
    };
    let mut cfg = RunConfig {
        route: route_cfg,
        system_prompt: system_prompt.clone(),
        authority: Default::default(),
        view,
        limits: Some(access.limits.clone()),
        stop: Some(access.stop.clone()),
        subagents: Vec::new(),
        specialists: Vec::new(),
        prompts: Vec::new(),
        delegation: None,
        subagent: true,
        web: online && access.web,
        search,
        pages,
        clarify: false,
        mcp: Vec::new(),
        custom_tools: Vec::new(),
        tool_guidance_enabled: false,
        tool_guidance: tool_guidance.clone(),
        config_dir: Some(config.to_path_buf()),
        origin: old.and_then(|t| t.origin.clone()),
        view_notice: None,
        excluded_subagent_routes: Vec::new(),
        instructions: Vec::new(),
    };
    cfg.validate()
        .map_err(|e| format!("route {route_name:?}: {e}"))?;
    let mut confirmed_providers: Vec<String> = old
        .filter(|t| t.confirmed_providers_version >= CONFIRMED_PROVIDERS_VERSION)
        .map(|t| t.confirmed_providers.clone())
        .unwrap_or_default();
    if let Some(extra) = requested.confirmed_providers {
        for provider in extra {
            if !confirmed_providers.contains(provider) {
                confirmed_providers.push(provider.clone());
            }
        }
    }
    let mut terms = Terms {
        folder,
        system: system_prompt,
        tool_guidance,
        access,
        prompts: None,
        confirmed_providers,
        confirmed_providers_version: CONFIRMED_PROVIDERS_VERSION,
        legacy: false,
        delegation: None,
        delegation_pinned: false,
        origin: old.and_then(|t| t.origin.clone()),
        view_notice: None,
        route: recorded_route,
    };
    terms.route.effort = cfg.route.reasoning_effort.clone();
    terms.route.effort_pinned = effort.is_some();
    let provider = terms.route.provider();
    if !terms.confirmed_providers.iter().any(|p| p == &provider) {
        terms.confirmed_providers.push(provider);
    }
    cfg.instructions = crate::instructions::load(config, &terms)?;
    let _ = role;
    Ok(RunSettings {
        cfg,
        terms,
        prompt_changed: false,
        tool_guidance_changed: false,
    })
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
            prompts: (!cfg.prompts.is_empty()).then(|| cfg.prompts.clone()),
            confirmed_providers: Vec::new(),
            confirmed_providers_version: CONFIRMED_PROVIDERS_VERSION,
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
        if let (Some(_), Some(lead)) = (requested.subagent, requested.lead) {
            return subagent_settings(config, lead, None, requested, folder, role, guidance_for);
        }
        let (mut cfg, route) = resolve_settings(config, role, requested.route, &folder)?;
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
        terms.confirmed_providers.push(terms.route.provider());
        filter_confirmed_subagents(config, &mut cfg, &terms);
        cfg.instructions = crate::instructions::load(config, &terms)?;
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
        let new_folder = if requested.here {
            resolved(stands)?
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
        if let (Some(_), Some(lead)) = (requested.subagent, requested.lead) {
            return subagent_settings(
                config,
                lead,
                Some(old),
                requested,
                new_folder,
                role,
                guidance_for,
            );
        }
        let role_file = crate::role::open(config, role, Path::new(&old.folder)).ok();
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
                clamp_legacy_access(&mut access, role_cfg);
            }
        }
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
        let current_guidance =
            if !access.reads.is_empty() && role_file.as_ref().is_some_and(|r| r.tool_guidance) {
                Some(guidance_for(!access.writes.is_empty()))
            } else {
                None
            };
        let tool_guidance_changed =
            old.tool_guidance.is_some() && current_guidance != old.tool_guidance;
        let guidance = if requested.here {
            current_guidance
        } else {
            old.tool_guidance.clone()
        };
        let mut confirmed_providers: Vec<String> =
            if old.confirmed_providers_version >= CONFIRMED_PROVIDERS_VERSION {
                old.confirmed_providers.clone()
            } else {
                Vec::new()
            };
        if let Some(extra) = requested.confirmed_providers {
            for provider in extra {
                if !confirmed_providers.contains(provider) {
                    confirmed_providers.push(provider.clone());
                }
            }
        }
        let terms = Terms {
            folder: new_folder.clone(),
            system: old.system.clone(),
            tool_guidance: guidance,
            access,
            prompts: old.prompts.clone(),
            confirmed_providers,
            confirmed_providers_version: CONFIRMED_PROVIDERS_VERSION,
            legacy: false,
            delegation,
            delegation_pinned,
            origin: old.origin.clone(),
            view_notice: if requested.here && new_folder != old.folder {
                None
            } else {
                old.view_notice.clone()
            },
            route,
        };
        let mut cfg = cfg_from_terms(config, &terms, role_file.as_ref(), role, &requested)?;
        cfg.instructions = crate::instructions::load(config, &terms)?;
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
    let prompts = terms.prompts.clone().unwrap_or_default();
    let specialists = if !is_subagent && !online && !subagents.is_empty() {
        crate::role::specialist_offers(config, &prompts, Path::new(&terms.folder))
    } else {
        Vec::new()
    };
    let mut cfg = RunConfig {
        route,
        system_prompt: terms.system.clone(),
        authority: Default::default(),
        view,
        limits: Some(access.limits.clone()),
        stop: Some(access.stop.clone()),
        subagents,
        specialists,
        prompts,
        delegation: terms
            .delegation
            .or_else(|| role_file.map(|r| r.effective_delegation(role))),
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
        instructions: Vec::new(),
    };
    if is_subagent {
        cfg.delegation = None;
    }
    filter_confirmed_subagents(config, &mut cfg, terms);
    cfg.validate()
        .map_err(|e| format!("route {:?}: {e}", terms.route.name))?;
    Ok(cfg)
}

/// Rebuild subagent offers after providers are confirmed during a plan. Offers filtered out
/// before confirmation are restored without changing access or limits.
pub fn reconcile_offers(config: &Path, terms: &Terms, cfg: &mut RunConfig) {
    if cfg.subagent {
        return;
    }
    let online = terms.access.web || terms.access.search.is_some();
    let (subagents, excluded_subagent_routes) =
        if !cfg.subagent && !online && !terms.access.subagent_models.is_empty() {
            crate::role::offers_for(config, &terms.access.subagent_models, &terms.route.name)
        } else {
            (Vec::new(), Vec::new())
        };
    let prompts = terms.prompts.clone().unwrap_or_default();
    let specialists = if !cfg.subagent && !online && !subagents.is_empty() {
        crate::role::specialist_offers(config, &prompts, Path::new(&terms.folder))
    } else {
        Vec::new()
    };
    cfg.subagents = subagents;
    cfg.specialists = specialists;
    cfg.excluded_subagent_routes = excluded_subagent_routes;
    cfg.web = terms.access.subagent_web || terms.access.web;
    cfg.search = if online {
        terms.access.search.clone().map(|s| *s)
    } else {
        terms.access.subagent_search.clone().map(|s| *s)
    };
    filter_confirmed_subagents(config, cfg, terms);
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
