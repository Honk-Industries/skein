//! Resolved settings for one run: persisted configuration combined with runtime role decisions.

use crate::config::{
    AuthorityConfig, DelegationStyle, Offer, RouteConfig, RunLimitsConfig, SkeinConfig,
    SpecialistOffer, StopConfig, ViewConfig,
};
use crate::role::Origin;
use crate::search::SearchService;
use serde::Deserialize;
use std::path::{Path, PathBuf};

/// A view with runtime paths and restrictions resolved for one run.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ViewSettings {
    #[serde(default)]
    pub read: Vec<String>,
    #[serde(default)]
    pub write: Vec<String>,
    #[serde(default = "default_command_timeout_s")]
    pub timeout_seconds: u64,
    #[serde(default = "default_max_output_bytes")]
    pub max_output_bytes: usize,
    /// `read` contains canonical paths. If a path has been redirected since, nothing is run.
    #[serde(skip)]
    pub resolved: bool,
    /// The credential files of all routes, which commands must not read.
    #[serde(skip)]
    pub keys: Vec<String>,
    /// The lead already holds the lock that prevents other threads from changing files here.
    #[serde(skip)]
    pub held: bool,
    /// The view contains only downloaded web pages.
    #[serde(skip)]
    pub pages: bool,
}

fn default_command_timeout_s() -> u64 {
    60
}

fn default_max_output_bytes() -> usize {
    16_384
}

impl Default for ViewSettings {
    fn default() -> Self {
        Self::from(ViewConfig::default())
    }
}

impl From<ViewConfig> for ViewSettings {
    fn from(config: ViewConfig) -> Self {
        Self {
            read: config.read,
            write: config.write,
            timeout_seconds: config.timeout_seconds,
            max_output_bytes: config.max_output_bytes,
            resolved: false,
            keys: Vec::new(),
            held: false,
            pages: false,
        }
    }
}

impl From<&ViewSettings> for ViewConfig {
    fn from(settings: &ViewSettings) -> Self {
        ViewConfig {
            read: settings.read.clone(),
            write: settings.write.clone(),
            timeout_seconds: settings.timeout_seconds,
            max_output_bytes: settings.max_output_bytes,
        }
    }
}

/// Settings resolved for one run of a thread.
#[derive(Debug, Clone)]
pub struct RunConfig {
    pub route: RouteConfig,
    pub system_prompt: Option<String>,
    pub authority: AuthorityConfig,
    pub view: Option<ViewSettings>,
    pub limits: Option<RunLimitsConfig>,
    pub stop: Option<StopConfig>,
    /// The routes the model can use for subagents. If empty, the `delegate` tool is not offered.
    pub subagents: Vec<Offer>,
    /// Prompt-only specialist roles the model may choose among when delegating.
    pub specialists: Vec<SpecialistOffer>,
    /// Prompt names recorded for the thread, outside its access.
    pub prompts: Vec<String>,
    /// How readily the lead delegates work to subagents. `None` for subagents and persisted
    /// configurations without a role.
    pub delegation: Option<DelegationStyle>,
    /// Whether this thread is a subagent.
    pub subagent: bool,
    /// Whether subagents can read public web pages.
    pub web: bool,
    /// The search service that subagents can use or, for a subagent, that this thread uses.
    pub search: Option<SearchService>,
    /// Set for web subagents, which have no access to the user's files: the limits for commands
    /// that examine downloaded pages.
    pub pages: Option<ViewSettings>,
    /// Whether the model may pause the turn with `ask_user` to ask the user a clarification
    /// question.
    pub clarify: bool,
    /// Approved external stdio MCP servers authorized by the role.
    pub mcp: Vec<String>,
    /// Approved custom executable tools authorized by the role.
    pub custom_tools: Vec<String>,
    /// Whether this role includes persisted local CLI tool guidance on new threads with a local
    /// view.
    pub tool_guidance_enabled: bool,
    /// Persisted deterministic local CLI tool guidance for this thread, which inventory drift never
    /// changes.
    pub tool_guidance: Option<String>,
    /// User configuration directory (`~/.config/skein`) used to load authorized MCP and tool
    /// definitions.
    pub config_dir: Option<PathBuf>,
    /// The origin of the role, unless it is one of the user's own.
    pub origin: Option<Origin>,
    /// A notice for the user when the role runs without local file access because the directory is
    /// excluded.
    pub view_notice: Option<String>,
    /// Subagent routes that were omitted because local readiness checks found them unready.
    pub excluded_subagent_routes: Vec<(String, String)>,
    /// Instruction files loaded for this turn from explicit, authorized sources.
    pub instructions: Vec<crate::instructions::Instruction>,
}

impl From<SkeinConfig> for RunConfig {
    fn from(settings: SkeinConfig) -> Self {
        Self {
            route: settings.route,
            system_prompt: settings.system_prompt,
            authority: settings.authority,
            view: settings.view.map(ViewSettings::from),
            limits: settings.limits,
            stop: settings.stop,
            subagents: Vec::new(),
            specialists: Vec::new(),
            prompts: Vec::new(),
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
        }
    }
}

impl RunConfig {
    /// Load and validate a settings file as a run configuration without runtime role decisions.
    pub fn load_from_path(path: &Path) -> Result<Self, String> {
        Ok(SkeinConfig::load_from_path(path)?.into())
    }

    /// Parse a settings file, rejecting unknown fields instead of ignoring them.
    pub fn parse_strict_json(raw: &str) -> Result<Self, String> {
        Ok(SkeinConfig::parse_strict_json(raw)?.into())
    }

    pub fn validate(&self) -> Result<(), String> {
        let persisted = SkeinConfig {
            route: self.route.clone(),
            system_prompt: self.system_prompt.clone(),
            authority: self.authority.clone(),
            view: self.view.as_ref().map(ViewConfig::from),
            limits: self.limits.clone(),
            stop: None,
        };
        persisted.validate()?;
        if let Some(stop) = &self.stop {
            stop.amounts()?;
        }
        Ok(())
    }

    /// Whether requests can cost money.
    pub fn spends_money(&self) -> bool {
        self.route.spends_money()
    }

    /// Whether the model can run anything on this computer.
    pub fn tools_enabled(&self) -> bool {
        self.view.is_some()
    }
}
