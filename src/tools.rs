//! Optional local CLI tool discovery and user-owned custom executable tool registry.
//!
//! Discovery scans only trusted system and Homebrew binary directories (`/opt/homebrew/bin`,
//! `/usr/local/bin`, `/Library/Developer/CommandLineTools/usr/bin`, `/usr/bin`, `/bin`) on demand.
//! Custom executable tools are registered strictly in `~/.config/skein/tools/<name>.json`, require
//! explicit approval (`approved: true`) and role authorization, receive JSON arguments on stdin,
//! run inside the same process-group and Seatbelt sandbox boundary as MCP servers, and return
//! bounded sanitized output.

use crate::config::validate_no_duplicate_json_keys;
use crate::durability::{durable_sync_dir, durable_sync_file};
use crate::interrupt::is_cancelled;
use crate::mcp::{
    bound_output, is_forbidden_env_name, spawn_confined_stdio, DEFAULT_MAX_OUTPUT_BYTES,
    DEFAULT_TIMEOUT_SECONDS, MAX_OUTPUT_BYTES, MAX_TIMEOUT_SECONDS,
};
use crate::role::{check_name, short};
use crate::sandbox::{PrivateFolder, View};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use skein_shared::editor::find_trusted_binary;
use skein_shared::text::{sanitize_text, single_line};
use std::fs::{self, DirBuilder, OpenOptions};
use std::io::{Read, Write};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

/// Metadata for one optional local CLI tool discovered on demand.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DiscoveredTool {
    /// The name in the catalog, which does not change when an alias is installed.
    pub name: &'static str,
    /// The binary that was found, which may be an alias.
    pub binary: &'static str,
    pub available: bool,
    /// The trusted path of the binary, if it was found.
    pub path: Option<String>,
    pub category: &'static str,
    /// The standard Unix program to use instead when the tool is missing.
    pub fallback: &'static str,
    /// An example invocation that keeps the output small.
    pub bounded_usage: &'static str,
    /// Whether the tool works inside the command sandbox.
    pub sandbox_usable: bool,
    /// What the model must observe when it uses the tool.
    pub limitation: &'static str,
}

/// The catalog entry for one optional tool.
struct OptionalToolSpec {
    name: &'static str,
    /// The names under which the tool may be installed, in order of preference.
    binaries: &'static [&'static str],
    category: &'static str,
    fallback: &'static str,
    bounded_usage: &'static str,
    sandbox_usable: bool,
    limitation: &'static str,
}

/// The tools that Skein recognizes, with the guidance it gives for each.
const OPTIONAL_TOOLS: &[OptionalToolSpec] = &[
    OptionalToolSpec {
        name: "rg",
        binaries: &["rg"],
        category: "search",
        fallback: "grep -rn",
        bounded_usage: "rg --no-heading --line-number --max-count 200 --max-columns 240",
        sandbox_usable: true,
        limitation: "respects .gitignore by default; pass --hidden -u only when needed",
    },
    OptionalToolSpec {
        name: "fd",
        binaries: &["fd", "fdfind"],
        category: "files",
        fallback: "find",
        bounded_usage: "fd --max-results 200",
        sandbox_usable: true,
        limitation: "respects .gitignore by default; use --hidden -I for ignored files",
    },
    OptionalToolSpec {
        name: "ast-grep",
        binaries: &["ast-grep", "sg"],
        category: "search",
        fallback: "rg or grep -rn",
        bounded_usage: "ast-grep --json=compact --pattern PATTERN",
        sandbox_usable: true,
        limitation: "prefer ast-grep binary over deprecated sg alias",
    },
    OptionalToolSpec {
        name: "jq",
        binaries: &["jq"],
        category: "data",
        fallback: "python3 -m json.tool",
        bounded_usage: "jq -c FILTER",
        sandbox_usable: true,
        limitation: "JSON only; slice large arrays before printing",
    },
    OptionalToolSpec {
        name: "yq",
        binaries: &["yq"],
        category: "data",
        fallback: "python3",
        bounded_usage: "yq -o=json FILTER",
        sandbox_usable: true,
        limitation: "YAML/TOML/XML (v4 syntax); quote expressions",
    },
    OptionalToolSpec {
        name: "difftastic",
        binaries: &["difft"],
        category: "diff",
        fallback: "diff -u",
        bounded_usage: "difft --color=never --display=inline LEFT RIGHT",
        sandbox_usable: true,
        limitation: "invoke as difft; disable color for clean output",
    },
    OptionalToolSpec {
        name: "gh",
        binaries: &["gh"],
        category: "vcs",
        fallback: "none (networked GitHub CLI; blocked inside command sandbox)",
        bounded_usage: "gh pr view --json title,state,url",
        sandbox_usable: false,
        limitation: "network access is blocked inside the command sandbox",
    },
    OptionalToolSpec {
        name: "uv",
        binaries: &["uv"],
        category: "python",
        fallback: "python3",
        bounded_usage: "uv run --offline SCRIPT",
        sandbox_usable: true,
        limitation: "offline only (--offline); cannot download packages or create outside $TMPDIR",
    },
    OptionalToolSpec {
        name: "hyperfine",
        binaries: &["hyperfine"],
        category: "benchmark",
        fallback: "time",
        bounded_usage: "hyperfine --runs 5 --export-json \"$TMPDIR/bench.json\" CMD",
        sandbox_usable: true,
        limitation: "write --export-json under $TMPDIR in read-only roles",
    },
    OptionalToolSpec {
        name: "shellcheck",
        binaries: &["shellcheck"],
        category: "lint",
        fallback: "sh -n",
        bounded_usage: "shellcheck -f json FILE",
        sandbox_usable: true,
        limitation: "static POSIX/bash shell linter only",
    },
    OptionalToolSpec {
        name: "shfmt",
        binaries: &["shfmt"],
        category: "format",
        fallback: "none",
        bounded_usage: "shfmt -d FILE",
        sandbox_usable: true,
        limitation: "use -d to diff in read-only roles; -w requires write permission",
    },
    OptionalToolSpec {
        name: "bbedit",
        binaries: &["bbedit"],
        category: "editor",
        fallback: "$VISUAL, $EDITOR, or vi",
        bounded_usage: "bbedit --wait --resume +LINE FILE",
        sandbox_usable: false,
        limitation: "macOS GUI/IPC tool unavailable inside the headless command sandbox",
    },
    OptionalToolSpec {
        name: "bbdiff",
        binaries: &["bbdiff"],
        category: "diff",
        fallback: "difft or diff -u",
        bounded_usage: "bbdiff --wait --resume LEFT RIGHT",
        sandbox_usable: false,
        limitation: "macOS GUI/IPC tool unavailable inside the headless command sandbox",
    },
    OptionalToolSpec {
        name: "bbfind",
        binaries: &["bbfind"],
        category: "search",
        fallback: "rg or grep -rn",
        bounded_usage: "bbfind -S QUERY DIR",
        sandbox_usable: false,
        limitation: "macOS GUI/IPC tool unavailable inside the headless command sandbox",
    },
];

/// Discover optional CLI tools strictly inside trusted system and Homebrew directories.
pub fn discover_optional_tools() -> Vec<DiscoveredTool> {
    let mut found = Vec::with_capacity(OPTIONAL_TOOLS.len());
    for spec in OPTIONAL_TOOLS {
        let mut resolved = None;
        let mut matched_binary = spec.binaries[0];
        for bin in spec.binaries {
            if let Some(path) = find_trusted_binary(bin) {
                resolved = Some(path.display().to_string());
                matched_binary = bin;
                break;
            }
        }
        found.push(DiscoveredTool {
            name: spec.name,
            binary: matched_binary,
            available: resolved.is_some(),
            path: resolved,
            category: spec.category,
            fallback: spec.fallback,
            bounded_usage: spec.bounded_usage,
            sandbox_usable: spec.sandbox_usable,
            limitation: spec.limitation,
        });
    }
    found
}

/// Discover optional CLI tools within an explicit list of directories (used by tests to simulate
/// host inventory changes without mutating system directories).
pub fn discover_optional_tools_in(dirs: &[&Path]) -> Vec<DiscoveredTool> {
    let mut found = Vec::with_capacity(OPTIONAL_TOOLS.len());
    for spec in OPTIONAL_TOOLS {
        let mut resolved = None;
        let mut matched_binary = spec.binaries[0];
        'search: for bin in spec.binaries {
            for dir in dirs {
                let candidate = dir.join(bin);
                if let Ok(meta) = fs::metadata(&candidate) {
                    use std::os::unix::fs::PermissionsExt;
                    if meta.is_file() && (meta.permissions().mode() & 0o111) != 0 {
                        resolved = Some(candidate.display().to_string());
                        matched_binary = bin;
                        break 'search;
                    }
                }
            }
        }
        found.push(DiscoveredTool {
            name: spec.name,
            binary: matched_binary,
            available: resolved.is_some(),
            path: resolved,
            category: spec.category,
            fallback: spec.fallback,
            bounded_usage: spec.bounded_usage,
            sandbox_usable: spec.sandbox_usable,
            limitation: spec.limitation,
        });
    }
    found
}

/// Render a deterministic, compact guidance block teaching models when and how to use authorized
/// local CLI utilities inside `exec`, including bounded examples, aliases, limitations, Unix
/// fallbacks, and network and GUI restrictions. Does not add per-command model tools.
pub fn render_tool_guidance(discovered: &[DiscoveredTool], writable: bool) -> String {
    let mut usable = Vec::new();
    let mut missing = Vec::new();
    let mut restricted = Vec::new();

    for tool in discovered {
        if !tool.sandbox_usable {
            if tool.available {
                restricted.push(tool.binary);
            }
            continue;
        }
        if tool.available {
            // Adjust the command example when an alias binary, such as `sg` or `fdfind`, was
            // matched.
            let example = if tool.name == "ast-grep" && tool.binary == "sg" {
                "sg --json=compact --pattern PATTERN".to_string()
            } else if tool.name == "fd" && tool.binary == "fdfind" {
                "fdfind --max-results 200".to_string()
            } else if tool.name == "shfmt" && writable {
                "shfmt -d FILE (or shfmt -w FILE)".to_string()
            } else {
                tool.bounded_usage.to_string()
            };
            let note = match tool.name {
                "uv" => "offline only",
                "hyperfine" if !writable => "write exports to $TMPDIR",
                "shfmt" if !writable => "read-only diff only",
                "ast-grep" if tool.binary == "ast-grep" => "avoid deprecated sg alias",
                _ => "",
            };
            let suffix = if note.is_empty() {
                format!("fallback: {}", tool.fallback)
            } else {
                format!("{note}; fallback: {}", tool.fallback)
            };
            usable.push(format!(
                "- {} ({}): `{example}` ({suffix})",
                tool.binary, tool.category
            ));
        } else if tool.fallback != "none" {
            missing.push(format!("{} -> {}", tool.name, tool.fallback));
        }
    }

    let mut lines = Vec::new();
    if !usable.is_empty() {
        lines.push(
            "Local CLI utilities available in `exec` (keep output bounded; no extra tool calls needed):"
                .to_string(),
        );
        lines.extend(usable);
    } else {
        lines.push(
            "No optional CLI utilities from Skein's catalog are installed; use standard Unix tools in `exec` (grep -rn, find, diff -u, python3, sh -n)."
                .to_string(),
        );
    }
    if !missing.is_empty() {
        lines.push(format!(
            "Not installed (use Unix fallbacks): {}.",
            missing.join("; ")
        ));
    }
    if !restricted.is_empty() {
        lines.push(format!(
            "Blocked in offline headless `exec` sandbox (do not invoke): {} (network/GUI disabled; use local Unix fallbacks).",
            restricted.join(", ")
        ));
    } else {
        lines.push(
            "Networked and macOS GUI tools (such as gh, bbedit, bbdiff, bbfind) cannot run in the offline headless `exec` sandbox; use local Unix fallbacks."
                .to_string(),
        );
    }
    lines.join("\n")
}

/// Build the live deterministic tool guidance for this host's current trusted binary inventory.
pub fn live_tool_guidance(writable: bool) -> String {
    let discovered = discover_optional_tools();
    render_tool_guidance(&discovered, writable)
}

/// Combine an optional role system prompt with optional persisted tool guidance deterministically.
pub fn combine_system_prompt(system: Option<&str>, guidance: Option<&str>) -> Option<String> {
    match (
        system.filter(|s| !s.is_empty()),
        guidance.filter(|g| !g.is_empty()),
    ) {
        (Some(s), Some(g)) => Some(format!("{s}\n\n{g}")),
        (Some(s), None) => Some(s.to_string()),
        (None, Some(g)) => Some(g.to_string()),
        (None, None) => None,
    }
}

// ---- custom executable tools ----

fn default_timeout_s() -> u64 {
    DEFAULT_TIMEOUT_SECONDS
}

fn default_max_output() -> usize {
    DEFAULT_MAX_OUTPUT_BYTES
}

fn default_schema() -> Value {
    json!({"type": "object", "properties": {}})
}

/// User-owned custom executable tool registered in `~/.config/skein/tools/<name>.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CustomToolConfig {
    /// The program to start. It is never run through a shell.
    pub command: String,
    #[serde(default)]
    pub args: Vec<String>,
    pub description: String,
    /// The JSON schema of the arguments, which the model receives.
    #[serde(default = "default_schema")]
    pub input_schema: Value,
    /// The variables of Skein's environment that the tool receives.
    #[serde(default)]
    pub env_allow: Vec<String>,
    /// Must be true before a role can execute this tool.
    #[serde(default)]
    pub approved: bool,
    #[serde(default = "default_timeout_s")]
    pub timeout_seconds: u64,
    #[serde(default = "default_max_output")]
    pub max_output_bytes: usize,
}

impl CustomToolConfig {
    /// Check the settings against the limits that both Skein and the sandbox require.
    pub fn validate(&self) -> Result<(), String> {
        if self.command.trim().is_empty() {
            return Err("command must not be empty".into());
        }
        if self.command.bytes().any(|b| b.is_ascii_control()) {
            return Err("command contains control characters".into());
        }
        if self.description.trim().is_empty() {
            return Err("description must not be empty".into());
        }
        if !self.input_schema.is_object() {
            return Err("input_schema must be a JSON object".into());
        }
        if self.timeout_seconds == 0 || self.timeout_seconds > MAX_TIMEOUT_SECONDS {
            return Err(format!(
                "timeout_seconds must be between 1 and {MAX_TIMEOUT_SECONDS}"
            ));
        }
        if self.max_output_bytes < 256 || self.max_output_bytes > MAX_OUTPUT_BYTES {
            return Err(format!(
                "max_output_bytes must be between 256 and {MAX_OUTPUT_BYTES}"
            ));
        }
        for var in &self.env_allow {
            if is_forbidden_env_name(var) {
                return Err(format!(
                    "env_allow refuses credential-like variable {var:?}"
                ));
            }
        }
        Ok(())
    }
}

/// The directory that holds the definitions of custom tools.
pub fn tools_dir(config_dir: &Path) -> PathBuf {
    config_dir.join("tools")
}

/// The file of one custom tool. The name is checked first, so that it cannot leave the directory.
pub fn custom_tool_path(config_dir: &Path, name: &str) -> Result<PathBuf, String> {
    check_name("tool", name)?;
    Ok(tools_dir(config_dir).join(format!("{name}.json")))
}

/// The names of the custom tools that are defined, in sorted order.
pub fn list_custom_tools(config_dir: &Path) -> Result<Vec<String>, String> {
    let dir = tools_dir(config_dir);
    let entries = match fs::read_dir(&dir) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        other => other.map_err(|e| format!("{}: {e}", short(&dir)))?,
    };
    let mut names = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|e| format!("{}: {e}", short(&dir)))?;
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) == Some("json") {
            if let Some(stem) = path.file_stem().and_then(|s| s.to_str()) {
                if check_name("tool", stem).is_ok() {
                    names.push(stem.to_string());
                }
            }
        }
    }
    names.sort();
    Ok(names)
}

/// Read and validate the definition of one custom tool.
pub fn load_custom_tool(config_dir: &Path, name: &str) -> Result<CustomToolConfig, String> {
    let path = custom_tool_path(config_dir, name)?;
    let raw = fs::read_to_string(&path).map_err(|e| match e.kind() {
        std::io::ErrorKind::NotFound => {
            format!("there is no custom tool {name:?}: no file {}", short(&path))
        }
        _ => format!("custom tool {name:?}: {}: {e}", short(&path)),
    })?;
    validate_no_duplicate_json_keys(&raw)
        .map_err(|e| format!("invalid_settings_file: {}: {e}", short(&path)))?;
    let cfg: CustomToolConfig = serde_json::from_str(&raw)
        .map_err(|e| format!("invalid_settings_file: {}: {e}", short(&path)))?;
    cfg.validate()
        .map_err(|e| format!("invalid_settings_file: {}: {e}", short(&path)))?;
    Ok(cfg)
}

/// Save a custom tool definition, replacing an existing one atomically.
pub fn save_custom_tool(
    config_dir: &Path,
    name: &str,
    cfg: &CustomToolConfig,
) -> Result<PathBuf, String> {
    cfg.validate()?;
    let path = custom_tool_path(config_dir, name)?;
    let dir = tools_dir(config_dir);
    DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(&dir)
        .map_err(|e| format!("create {}: {e}", short(&dir)))?;
    let part = path.with_extension(format!("part.{}", std::process::id()));
    // The definition becomes visible only when the complete file is renamed, so a reader never sees
    // a partial one.
    let encoded =
        serde_json::to_string_pretty(cfg).map_err(|e| format!("encode tool config: {e}"))? + "\n";
    let mut file = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .open(&part)
        .map_err(|e| format!("write {}: {e}", short(&part)))?;
    file.write_all(encoded.as_bytes())
        .map_err(|e| format!("write {}: {e}", short(&part)))?;
    durable_sync_file(&file).map_err(|e| format!("sync {}: {e}", short(&part)))?;
    drop(file);
    fs::rename(&part, &path).map_err(|e| format!("save {}: {e}", short(&path)))?;
    durable_sync_dir(&dir).map_err(|e| format!("sync {}: {e}", short(&dir)))?;
    Ok(path)
}

/// Delete the definition of one custom tool.
pub fn remove_custom_tool(config_dir: &Path, name: &str) -> Result<(), String> {
    let path = custom_tool_path(config_dir, name)?;
    fs::remove_file(&path).map_err(|e| match e.kind() {
        std::io::ErrorKind::NotFound => format!("there is no custom tool {name:?}"),
        _ => format!("remove {}: {e}", short(&path)),
    })?;
    if let Some(dir) = path.parent() {
        let _ = durable_sync_dir(dir);
    }
    Ok(())
}

/// The name of a custom tool as a model sees it. The prefix keeps it apart from Skein's own tools.
pub fn model_custom_tool_name(name: &str) -> String {
    format!("tool__{name}")
}

/// The custom tool name behind a model-facing name, if this is one.
pub fn parse_model_custom_tool_name(name: &str) -> Option<&str> {
    let rest = name.strip_prefix("tool__")?;
    (!rest.is_empty()).then_some(rest)
}

/// Build OpenAI-compatible function schemas for approved, role-authorized custom executable tools.
pub fn authorized_custom_tool_schemas(
    config_dir: &Path,
    authorized_tools: &[String],
) -> Vec<(String, CustomToolConfig, Value)> {
    let mut out = Vec::new();
    for name in authorized_tools {
        let Ok(cfg) = load_custom_tool(config_dir, name) else {
            continue;
        };
        if !cfg.approved {
            continue;
        }
        let fn_name = model_custom_tool_name(name);
        let desc = format!(
            "[untrusted external custom tool {name}] {}",
            single_line(&cfg.description)
        );
        let schema = json!({
            "type": "function",
            "function": {
                "name": fn_name,
                "description": desc,
                "parameters": cfg.input_schema.clone(),
            }
        });
        out.push((fn_name, cfg, schema));
    }
    out
}

/// Result of running one custom executable tool.
#[derive(Debug, Clone)]
pub struct CustomToolOutput {
    pub exit_code: i32,
    /// The combined output, after sanitizing and bounding.
    pub output: String,
    /// The number of bytes dropped from the output by the size limit.
    pub omitted_bytes: u64,
}

/// Execute an approved custom executable tool with JSON arguments on stdin, sandboxed and bounded.
pub fn run_custom_tool(
    config_dir: &Path,
    name: &str,
    arguments_json: &str,
    view: Option<&View>,
    cwd: Option<&Path>,
    wall_limit: Duration,
) -> Result<CustomToolOutput, String> {
    let cfg = load_custom_tool(config_dir, name)?;
    if !cfg.approved {
        return Err(format!(
            "tool_not_approved: custom tool {name:?} is not approved"
        ));
    }
    let parsed: Value = if arguments_json.trim().is_empty() {
        json!({})
    } else {
        validate_no_duplicate_json_keys(arguments_json)
            .map_err(|e| format!("invalid_arguments: custom tool arguments: {e}"))?;
        serde_json::from_str(arguments_json).map_err(|e| {
            format!("invalid_arguments: custom tool arguments must be valid JSON: {e}")
        })?
    };
    if !parsed.is_object() {
        return Err("invalid_arguments: custom tool arguments must be a JSON object".into());
    }
    let credential_files = crate::role::keys_if_present(config_dir)?;
    let temp = PrivateFolder::new()?;
    let mut guard = spawn_confined_stdio(
        &cfg.command,
        &cfg.args,
        &cfg.env_allow,
        &temp.0,
        view,
        cwd,
        &credential_files,
    )?;
    let mut stdout = guard.take_stdout().ok_or("custom tool has no stdout")?;
    let mut stderr = guard.take_stderr().ok_or("custom tool has no stderr")?;

    // Start readers before writing stdin so a tool that writes output before draining stdin cannot
    // deadlock.
    let cap = cfg.max_output_bytes.saturating_mul(2).max(65_536) as u64;
    let (tx_out, rx_out) = mpsc::channel();
    thread::spawn(move || {
        let mut buf = Vec::new();
        let _ = (&mut stdout).take(cap).read_to_end(&mut buf);
        let _ = tx_out.send(buf);
    });
    let (tx_err, rx_err) = mpsc::channel();
    thread::spawn(move || {
        let mut buf = Vec::new();
        let _ = (&mut stderr).take(cap).read_to_end(&mut buf);
        let _ = tx_err.send(buf);
    });
    if let Some(mut stdin) = guard.take_stdin() {
        let payload = parsed.to_string();
        thread::spawn(move || {
            let _ = stdin.write_all(payload.as_bytes());
        });
    }

    // The tool's own limit applies, unless the turn has less time left.
    let timeout = Duration::from_secs(cfg.timeout_seconds).min(wall_limit);
    let deadline = Instant::now() + timeout;
    let exit_code = loop {
        if is_cancelled() {
            guard.shutdown_and_reap();
            return Err("stopped_by_owner: custom tool cancelled".into());
        }
        match guard.try_wait_code() {
            Ok(Some(code)) => break code,
            Ok(None) if Instant::now() >= deadline => {
                guard.shutdown_and_reap();
                return Err(format!(
                    "timed_out: custom tool {name:?} exceeded {} ms",
                    timeout.as_millis()
                ));
            }
            Ok(None) => thread::sleep(Duration::from_millis(20)),
            Err(e) => {
                guard.shutdown_and_reap();
                return Err(format!("wait for custom tool {name:?}: {e}"));
            }
        }
    };
    guard.shutdown_and_reap();

    // The readers may still be draining the pipes. The process has exited, so the data that remains
    // is already in the pipe.
    let out_bytes = rx_out
        .recv_timeout(Duration::from_millis(200))
        .unwrap_or_default();
    let err_bytes = rx_err
        .recv_timeout(Duration::from_millis(200))
        .unwrap_or_default();
    let mut combined = String::from_utf8_lossy(&out_bytes).into_owned();
    if !err_bytes.is_empty() {
        if !combined.is_empty() && !combined.ends_with('\n') {
            combined.push('\n');
        }
        combined.push_str(&String::from_utf8_lossy(&err_bytes));
    }
    let clean = sanitize_text(&combined);
    let (bounded, omitted_bytes) = bound_output(&clean, cfg.max_output_bytes);
    Ok(CustomToolOutput {
        exit_code,
        output: bounded,
        omitted_bytes,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn discovers_all_14_optional_cli_tools_with_fallbacks() {
        let discovered = discover_optional_tools();
        assert_eq!(discovered.len(), 14);
        let names: Vec<&str> = discovered.iter().map(|t| t.name).collect();
        for expected in [
            "rg",
            "fd",
            "ast-grep",
            "jq",
            "yq",
            "difftastic",
            "gh",
            "uv",
            "hyperfine",
            "shellcheck",
            "shfmt",
            "bbedit",
            "bbdiff",
            "bbfind",
        ] {
            assert!(
                names.contains(&expected),
                "missing optional tool {expected}"
            );
        }
        for tool in &discovered {
            assert!(!tool.fallback.is_empty());
            assert!(!tool.bounded_usage.is_empty());
            if tool.available {
                assert!(tool.path.as_ref().is_some_and(|p| p.starts_with('/')));
            }
        }
    }

    #[test]
    fn tool_guidance_is_deterministic_bounded_and_enforces_aliases_network_and_gui_limits() {
        let discovered = discover_optional_tools();
        let ro_a = render_tool_guidance(&discovered, false);
        let ro_b = render_tool_guidance(&discovered, false);
        assert_eq!(ro_a, ro_b, "tool guidance must be deterministic");
        assert!(
            ro_a.len() <= 1600,
            "prompt overhead must stay compact: {} bytes\n{ro_a}",
            ro_a.len()
        );
        // Networked and GUI tools must never be recommended as runnable sandbox utilities.
        assert!(ro_a.contains("Blocked in offline headless `exec` sandbox"));
        assert!(!ro_a.contains("- gh ("));
        assert!(!ro_a.contains("- bbedit ("));
        assert!(!ro_a.contains("- bbdiff ("));
        assert!(!ro_a.contains("- bbfind ("));

        // Verify alias handling when only `sg` and `fdfind` exist in a synthetic dir.
        let dir = std::env::temp_dir().join(format!("skein-tools-alias-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        for name in ["sg", "fdfind", "jq"] {
            let p = dir.join(name);
            fs::write(&p, "#!/bin/sh\nexit 0\n").unwrap();
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&p, fs::Permissions::from_mode(0o755)).unwrap();
        }
        let synth = discover_optional_tools_in(&[dir.as_path()]);
        let rendered = render_tool_guidance(&synth, false);
        assert!(
            rendered.contains("sg --json=compact --pattern PATTERN"),
            "{rendered}"
        );
        assert!(rendered.contains("fdfind --max-results 200"), "{rendered}");
        assert!(rendered.contains("jq -c FILTER"), "{rendered}");
        assert!(
            rendered.contains("Not installed (use Unix fallbacks):"),
            "{rendered}"
        );
        assert!(rendered.contains("rg -> grep -rn"), "{rendered}");
        let _ = fs::remove_dir_all(&dir);
    }
}
