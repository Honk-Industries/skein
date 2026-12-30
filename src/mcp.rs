//! External local stdio MCP (Model Context Protocol) client and server configuration registry.
//!
//! Security and process-management invariants:
//! - Server configurations live strictly in user-owned `~/.config/skein/mcp/<name>.json`.
//!   Project-local files such as `.mcp.json` are never read or auto-executed.
//! - Every server requires explicit user approval (`approved: true`) before tool discovery or
//!   invocation, and can be revoked at any time (`approved: false`).
//! - Child processes run with a minimal sanitized environment (never passing Skein API keys,
//!   tokens, or host credential variables) and inside macOS Seatbelt sandboxing when available.
//! - Each child runs in its own process group (`setpgid(0, 0)`). On timeout, cancellation, or drop,
//!   the entire process group is terminated (`SIGTERM`, then `SIGKILL`) and reaped with `waitpid`.
//! - Tool names, descriptions, schemas, and outputs are treated as untrusted: control characters
//!   are stripped, lengths are bounded, and truncated outputs report `omitted_bytes`.

use crate::config::validate_no_duplicate_json_keys;
use crate::durability::{durable_sync_dir, durable_sync_file};
use crate::interrupt::is_cancelled;
use crate::role::{check_name, short};
use crate::sandbox::{PrivateFolder, View, COMMAND_PATH};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use skein_shared::text::{sanitize_text, single_line};
use std::fs::{self, DirBuilder, File, OpenOptions};
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

/// The timeout of a server, in seconds, unless its settings name another.
pub const DEFAULT_TIMEOUT_SECONDS: u64 = 30;
/// The longest timeout that a server may set.
pub const MAX_TIMEOUT_SECONDS: u64 = 300;
/// The output kept from one call, in bytes, unless the server's settings name another.
pub const DEFAULT_MAX_OUTPUT_BYTES: usize = 16_384;
/// The largest output that a server may keep.
pub const MAX_OUTPUT_BYTES: usize = 262_144;
/// The maximum number of tools used from one server.
const MAX_TOOLS_PER_SERVER: usize = 64;
/// The maximum length of a tool description, in characters.
const MAX_DESCRIPTION_CHARS: usize = 500;
/// The protocol version that Skein announces.
const MCP_PROTOCOL_VERSION: &str = "2024-11-05";

/// Metadata of one tool discovered from an external MCP server.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct McpToolInfo {
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default = "default_object_schema")]
    pub input_schema: Value,
}

fn default_object_schema() -> Value {
    json!({"type": "object", "properties": {}})
}

fn default_timeout_s() -> u64 {
    DEFAULT_TIMEOUT_SECONDS
}

fn default_max_output() -> usize {
    DEFAULT_MAX_OUTPUT_BYTES
}

/// User-owned configuration for one external local stdio MCP server.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct McpServerConfig {
    pub command: String,
    /// The arguments passed to the command.
    #[serde(default)]
    pub args: Vec<String>,
    /// Explicit host environment variable names forwarded to the server (credential-like names are
    /// rejected).
    #[serde(default)]
    pub env_allow: Vec<String>,
    /// Must be true before Skein will connect to discover or invoke tools.
    #[serde(default)]
    pub approved: bool,
    /// The time limit for one connection to the server, in seconds.
    #[serde(default = "default_timeout_s")]
    pub timeout_seconds: u64,
    /// The output kept from one call, in bytes.
    #[serde(default = "default_max_output")]
    pub max_output_bytes: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub about: Option<String>,
    /// Tools last discovered on demand via `skein mcp discover <name>`.
    #[serde(default)]
    pub tools: Vec<McpToolInfo>,
}

impl McpServerConfig {
    /// Check the settings against the documented limits.
    pub fn validate(&self) -> Result<(), String> {
        if self.command.trim().is_empty() {
            return Err("command must not be empty".into());
        }
        if self.command.bytes().any(|b| b.is_ascii_control()) {
            return Err("command contains control characters".into());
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
                    "env_allow refuses credential-like variable {var:?}; Skein never forwards credentials to MCP servers"
                ));
            }
        }
        Ok(())
    }
}

/// Reject credential-like and runtime-injection environment variable names so MCP servers and
/// custom tools cannot exfiltrate credentials or override sanitized `PATH`/`HOME`/`TMPDIR`/`LANG`.
pub fn is_forbidden_env_name(name: &str) -> bool {
    let upper = name.to_ascii_uppercase();
    if upper.is_empty()
        || !upper
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_')
    {
        return true;
    }
    const RESERVED_EXACT: &[&str] = &[
        "PATH",
        "HOME",
        "TMPDIR",
        "LANG",
        "BASH_ENV",
        "ENV",
        "ZDOTDIR",
        "IFS",
        "PYTHONSTARTUP",
        "PYTHONPATH",
        "NODE_OPTIONS",
        "PERL5OPT",
        "RUBYOPT",
        "GIT_SSH_COMMAND",
        "HTTP_PROXY",
        "HTTPS_PROXY",
        "ALL_PROXY",
        "NO_PROXY",
        "SSL_CERT_FILE",
        "CURL_CA_BUNDLE",
        "XDG_CONFIG_HOME",
    ];
    const FORBIDDEN_PREFIXES: &[&str] = &[
        "SKEIN_",
        "OPENAI_",
        "ANTHROPIC_",
        "OPENROUTER_",
        "CLAUDE_",
        "AWS_",
        "DYLD_",
        "LD_",
        "LC_",
        "GH_TOKEN",
        "GITHUB_TOKEN",
        "HF_TOKEN",
    ];
    const FORBIDDEN_SUBSTRINGS: &[&str] = &[
        "API_KEY",
        "APIKEY",
        "SECRET",
        "TOKEN",
        "PASSWORD",
        "PASSWD",
        "CREDENTIAL",
        "PRIVATE_KEY",
        "AUTH",
    ];
    const FORBIDDEN_SUFFIXES: &[&str] = &["_KEY", "_PASS", "_PWD"];
    RESERVED_EXACT.contains(&upper.as_str())
        || FORBIDDEN_PREFIXES.iter().any(|p| upper.starts_with(p))
        || FORBIDDEN_SUBSTRINGS.iter().any(|s| upper.contains(s))
        || FORBIDDEN_SUFFIXES.iter().any(|s| upper.ends_with(s))
}

/// The directory in which the settings of MCP servers are stored.
pub fn mcp_dir(config_dir: &Path) -> PathBuf {
    config_dir.join("mcp")
}

/// The settings file of one server, after checking its name.
pub fn server_path(config_dir: &Path, name: &str) -> Result<PathBuf, String> {
    check_name("mcp server", name)?;
    Ok(mcp_dir(config_dir).join(format!("{name}.json")))
}

/// List all user-configured MCP server names in sorted order. Never reads project configs.
pub fn list_servers(config_dir: &Path) -> Result<Vec<String>, String> {
    let dir = mcp_dir(config_dir);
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
                if check_name("mcp server", stem).is_ok() {
                    names.push(stem.to_string());
                }
            }
        }
    }
    names.sort();
    Ok(names)
}

/// Load and validate one user-owned MCP server configuration.
pub fn load_server(config_dir: &Path, name: &str) -> Result<McpServerConfig, String> {
    let path = server_path(config_dir, name)?;
    let raw = fs::read_to_string(&path).map_err(|e| match e.kind() {
        std::io::ErrorKind::NotFound => {
            format!("there is no MCP server {name:?}: no file {}", short(&path))
        }
        _ => format!("MCP server {name:?}: {}: {e}", short(&path)),
    })?;
    validate_no_duplicate_json_keys(&raw)
        .map_err(|e| format!("invalid_settings_file: {}: {e}", short(&path)))?;
    let cfg: McpServerConfig = serde_json::from_str(&raw)
        .map_err(|e| format!("invalid_settings_file: {}: {e}", short(&path)))?;
    cfg.validate()
        .map_err(|e| format!("invalid_settings_file: {}: {e}", short(&path)))?;
    Ok(cfg)
}

/// Atomically persist one user-owned MCP server configuration with mode `0o600`.
pub fn save_server(
    config_dir: &Path,
    name: &str,
    cfg: &McpServerConfig,
) -> Result<PathBuf, String> {
    cfg.validate()?;
    let path = server_path(config_dir, name)?;
    let dir = mcp_dir(config_dir);
    DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(&dir)
        .map_err(|e| format!("create {}: {e}", short(&dir)))?;
    let part = path.with_extension(format!("part.{}", std::process::id()));
    let encoded =
        serde_json::to_string_pretty(cfg).map_err(|e| format!("encode MCP config: {e}"))? + "\n";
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

/// Delete a user-owned MCP server configuration file.
pub fn remove_server(config_dir: &Path, name: &str) -> Result<(), String> {
    let path = server_path(config_dir, name)?;
    fs::remove_file(&path).map_err(|e| match e.kind() {
        std::io::ErrorKind::NotFound => format!("there is no MCP server {name:?}"),
        _ => format!("remove {}: {e}", short(&path)),
    })?;
    if let Some(dir) = path.parent() {
        let _ = durable_sync_dir(dir);
    }
    Ok(())
}

/// Detect untrusted project-local MCP configs (which Skein deliberately ignores and never
/// auto-runs).
pub fn detect_ignored_project_configs(here: &Path) -> Vec<String> {
    const CANDIDATES: &[&str] = &[".mcp.json", ".skein/mcp.json", ".skein/mcp"];
    let mut found = Vec::new();
    for rel in CANDIDATES {
        if here.join(rel).exists() {
            found.push((*rel).to_string());
        }
    }
    found
}

/// Encode the model-facing function name for an authorized MCP tool (`mcp__<server>__<tool>`).
pub fn model_tool_name(server: &str, tool: &str) -> Option<String> {
    let safe_tool: String = tool
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect();
    if safe_tool.is_empty() || safe_tool.len() > 48 {
        return None;
    }
    Some(format!("mcp__{server}__{safe_tool}"))
}

/// Split a model-facing MCP function name `mcp__<server>__<tool>` back into `(server, tool)`.
pub fn parse_model_tool_name(name: &str) -> Option<(&str, &str)> {
    let rest = name.strip_prefix("mcp__")?;
    let (server, tool) = rest.split_once("__")?;
    if server.is_empty() || tool.is_empty() {
        return None;
    }
    Some((server, tool))
}

/// Build OpenAI-compatible function tool definitions for all approved, role-authorized MCP servers.
/// Tool descriptions are marked explicitly as untrusted external text, and colliding sanitized
/// names are deduplicated so providers never receive duplicate function definitions.
pub fn authorized_tool_schemas(
    config_dir: &Path,
    authorized_servers: &[String],
) -> Vec<(String, String, McpToolInfo, Value)> {
    let mut out = Vec::new();
    let mut seen_names = std::collections::HashSet::new();
    for server_name in authorized_servers {
        let Ok(cfg) = load_server(config_dir, server_name) else {
            continue;
        };
        if !cfg.approved {
            continue;
        }
        for tool in cfg.tools.into_iter().take(MAX_TOOLS_PER_SERVER) {
            let Some(fn_name) = model_tool_name(server_name, &tool.name) else {
                continue;
            };
            if fn_name.len() > 64 || !seen_names.insert(fn_name.clone()) {
                continue;
            }
            let clean_desc = truncate_chars(&single_line(&tool.description), MAX_DESCRIPTION_CHARS);
            let description = if clean_desc.is_empty() {
                format!("[untrusted external MCP tool {server_name}/{}]", tool.name)
            } else {
                format!(
                    "[untrusted external MCP tool {server_name}/{}] {clean_desc}",
                    tool.name
                )
            };
            let schema = json!({
                "type": "function",
                "function": {
                    "name": fn_name,
                    "description": description,
                    "parameters": sanitize_schema(&tool.input_schema),
                }
            });
            out.push((fn_name, server_name.clone(), tool, schema));
        }
    }
    out
}

/// The schema itself if it is an object, or an empty object schema otherwise.
fn sanitize_schema(schema: &Value) -> Value {
    if schema.is_object() {
        schema.clone()
    } else {
        default_object_schema()
    }
}

/// Shorten text to at most `max` characters, ending in an ellipsis if it is longer.
fn truncate_chars(text: &str, max: usize) -> String {
    let mut out = String::new();
    for (count, ch) in text.chars().enumerate() {
        if count >= max {
            out.push('…');
            break;
        }
        out.push(ch);
    }
    out
}

/// Guard that terminates and reaps the child process group AND any `setsid()`-detached descendants
/// carrying the session sandbox mark so no external MCP or custom tool process can leak.
pub(crate) struct ProcessGroupGuard {
    pid: Option<libc::pid_t>,
    pgid: libc::pid_t,
    reaped: bool,
    stdin: Option<File>,
    stdout: Option<File>,
    stderr: Option<File>,
    #[cfg(target_os = "macos")]
    mark: crate::sandbox::spawn::Mark,
}

impl ProcessGroupGuard {
    pub(crate) fn take_stdin(&mut self) -> Option<File> {
        self.stdin.take()
    }

    pub(crate) fn take_stdout(&mut self) -> Option<File> {
        self.stdout.take()
    }

    pub(crate) fn take_stderr(&mut self) -> Option<File> {
        self.stderr.take()
    }

    /// Non-blocking check for leader exit status (`Ok(Some(exit_code))` once exited).
    pub(crate) fn try_wait_code(&mut self) -> Result<Option<i32>, String> {
        let Some(pid) = self.pid else {
            return Ok(Some(0));
        };
        let mut status: libc::c_int = 0;
        let rc = unsafe { libc::waitpid(pid, &mut status, libc::WNOHANG) };
        if rc == 0 {
            return Ok(None);
        }
        if rc < 0 {
            let err = std::io::Error::last_os_error();
            if err.kind() == std::io::ErrorKind::Interrupted {
                return Ok(None);
            }
            self.pid = None;
            return Err(err.to_string());
        }
        self.pid = None;
        let code = if libc::WIFEXITED(status) {
            libc::WEXITSTATUS(status)
        } else if libc::WIFSIGNALED(status) {
            128 + libc::WTERMSIG(status)
        } else {
            1
        };
        Ok(Some(code))
    }

    /// Close stdin gracefully, wait briefly for leader exit, then unconditionally signal the entire
    /// process group (`SIGTERM`, then `SIGKILL`), reap the leader, and sweep any
    /// `setsid()`-detached descendants carrying the session sandbox mark.
    pub(crate) fn shutdown_and_reap(&mut self) {
        if self.reaped {
            return;
        }
        self.reaped = true;
        drop(self.stdin.take());
        let mut leader_exited = self.pid.is_none();
        if !leader_exited {
            let deadline = Instant::now() + Duration::from_millis(150);
            loop {
                match self.try_wait_code() {
                    Ok(Some(_)) => {
                        leader_exited = true;
                        break;
                    }
                    Ok(None) if Instant::now() < deadline => {
                        thread::sleep(Duration::from_millis(10));
                    }
                    _ => break,
                }
            }
        }
        // Always signal the entire process group (even if the leader already exited) to terminate
        // descendants.
        unsafe {
            libc::kill(-self.pgid, libc::SIGTERM);
        }
        if !leader_exited {
            let kill_deadline = Instant::now() + Duration::from_millis(150);
            loop {
                match self.try_wait_code() {
                    Ok(Some(_)) => break,
                    Ok(None) if Instant::now() < kill_deadline => {
                        thread::sleep(Duration::from_millis(10));
                    }
                    _ => break,
                }
            }
        } else {
            thread::sleep(Duration::from_millis(20));
        }
        unsafe {
            libc::kill(-self.pgid, libc::SIGKILL);
        }
        if let Some(pid) = self.pid.take() {
            let mut status: libc::c_int = 0;
            loop {
                let rc = unsafe { libc::waitpid(pid, &mut status, 0) };
                if rc >= 0
                    || std::io::Error::last_os_error().kind() != std::io::ErrorKind::Interrupted
                {
                    break;
                }
            }
        }
        #[cfg(target_os = "macos")]
        {
            let _ = self.mark.end_all();
        }
    }
}

impl Drop for ProcessGroupGuard {
    fn drop(&mut self) {
        self.shutdown_and_reap();
    }
}

/// Whether the command is a script interpreter that runs a script file.
fn is_script_interpreter(command: &str) -> bool {
    let base = command.rsplit('/').next().unwrap_or(command);
    matches!(
        base,
        "python"
            | "python3"
            | "node"
            | "deno"
            | "bun"
            | "ruby"
            | "perl"
            | "sh"
            | "bash"
            | "zsh"
            | "uv"
    )
}

/// Find the script-file argument passed to a script interpreter, skipping leading flags and known
/// option values (such as `python3 -W ignore /path/to/server.py`, `ruby -I lib /path/server.rb`, or
/// `node --require mod /path/to/srv.js`).
fn first_interpreter_script_arg<'a>(command: &str, args: &'a [String]) -> Option<&'a str> {
    let base = command.rsplit('/').next().unwrap_or(command);
    let i_takes_arg = matches!(base, "ruby" | "perl");
    let mut skip_next = false;
    for arg in args {
        if skip_next {
            skip_next = false;
            continue;
        }
        if arg == "--" {
            continue;
        }
        if arg == "-I" {
            skip_next = i_takes_arg;
            continue;
        }
        if matches!(
            arg.as_str(),
            "-W" | "-X" | "-r" | "--require" | "--import" | "-C"
        ) {
            skip_next = true;
            continue;
        }
        if arg.starts_with('-') {
            continue;
        }
        return Some(arg.as_str());
    }
    None
}

/// Spawn an external command in its own process group with filtered environment, stripped Mach
/// ports, sandbox mark, and macOS Seatbelt sandbox. Fails closed on platforms without sandboxing.
pub(crate) fn spawn_confined_stdio(
    command: &str,
    args: &[String],
    env_allow: &[String],
    temp_dir: &Path,
    view: Option<&View>,
    cwd: Option<&Path>,
    credential_files: &[String],
) -> Result<ProcessGroupGuard, String> {
    if !crate::sandbox::confinement_available() {
        return Err(
            "sandbox_unavailable: external MCP servers and custom tools require macOS sandboxing"
                .into(),
        );
    }

    #[cfg(not(target_os = "macos"))]
    {
        let _ = (
            command,
            args,
            env_allow,
            temp_dir,
            view,
            cwd,
            credential_files,
        );
        return Err(
            "sandbox_unavailable: external MCP servers and custom tools require macOS sandboxing"
                .into(),
        );
    }

    #[cfg(target_os = "macos")]
    {
        // Grant read-only literal access only to the executable itself and (for script
        // interpreters) the first positional script-file argument, never arbitrary data-file
        // arguments.
        let mut extra_files = Vec::new();
        let mut allow_file = |candidate: &str| {
            if candidate.contains('/') {
                if let Ok(real) = fs::canonicalize(candidate) {
                    if real.is_file() {
                        if let Ok(plain) = crate::sandbox::plain_path(&real) {
                            if !extra_files.contains(&plain) {
                                extra_files.push(plain);
                            }
                        }
                    }
                }
            }
        };
        allow_file(command);
        if is_script_interpreter(command) {
            if let Some(script_arg) = first_interpreter_script_arg(command, args) {
                allow_file(script_arg);
            }
        }

        let mark = crate::sandbox::spawn::Mark::new()?;
        let mark_str = mark.name.to_str().map_err(|e| e.to_string())?;
        let (profile, params) = match view {
            Some(v) => v.mcp_sandbox_args(temp_dir, &extra_files, mark_str),
            None => {
                View::minimal_mcp_sandbox_args(temp_dir, &extra_files, credential_files, mark_str)?
            }
        };
        let mut argv = vec![
            crate::sandbox::sandbox_exec_path(),
            "-p".to_string(),
            profile,
        ];
        for param in params {
            argv.push("-D".to_string());
            argv.push(param);
        }
        argv.push("--".to_string());
        argv.push(command.to_string());
        argv.extend(args.iter().cloned());

        let mut env = vec![
            format!("PATH={COMMAND_PATH}"),
            format!("HOME={}", temp_dir.display()),
            format!("TMPDIR={}", temp_dir.display()),
            "LANG=C.UTF-8".to_string(),
        ];
        for var in env_allow {
            if !is_forbidden_env_name(var) {
                if let Ok(value) = std::env::var(var) {
                    env.push(format!("{var}={value}"));
                }
            }
        }
        let work_dir = cwd.unwrap_or(temp_dir);
        let work_str = work_dir
            .to_str()
            .ok_or("working directory path is not valid UTF-8")?;
        let child = crate::sandbox::spawn::spawn_confined_pipes(&argv, &env, work_str)?;
        Ok(ProcessGroupGuard {
            pid: Some(child.pid),
            pgid: child.pid,
            reaped: false,
            stdin: child.stdin,
            stdout: child.stdout,
            stderr: child.stderr,
            mark,
        })
    }
}

/// Read a single `\n`-terminated line without allocating more than `max_bytes` bytes.
fn read_bounded_line<R: BufRead>(
    reader: &mut R,
    max_bytes: usize,
) -> Result<Option<String>, String> {
    let mut out = Vec::new();
    loop {
        let buf = reader
            .fill_buf()
            .map_err(|e| format!("read from MCP server: {e}"))?;
        if buf.is_empty() {
            if out.is_empty() {
                return Ok(None);
            }
            return Ok(Some(String::from_utf8_lossy(&out).into_owned()));
        }
        if let Some(newline_pos) = buf.iter().position(|&b| b == b'\n') {
            let take = newline_pos + 1;
            if out.len() + take > max_bytes {
                return Err(format!(
                    "MCP response exceeded size limit (> {max_bytes} bytes)"
                ));
            }
            out.extend_from_slice(&buf[..take]);
            reader.consume(take);
            return Ok(Some(String::from_utf8_lossy(&out).into_owned()));
        }
        let len = buf.len();
        if out.len() + len > max_bytes {
            return Err(format!(
                "MCP response exceeded size limit (> {max_bytes} bytes)"
            ));
        }
        out.extend_from_slice(buf);
        reader.consume(len);
    }
}

struct StdioSession {
    // The field order matters: `stdin` is declared before `guard` so stdin closes first, which
    // gives the child an EOF signal before `ProcessGroupGuard::drop` terminates the process group.
    stdin: Option<File>,
    guard: ProcessGroupGuard,
    responses: mpsc::Receiver<Result<Value, String>>,
    stderr_tail: mpsc::Receiver<String>,
    next_id: u64,
}

/// Parse an HTTP/LSP-style header line (`Name: value`) case-insensitively.
fn parse_header(line: &str) -> Option<(&str, &str)> {
    let (name, value) = line.split_once(':')?;
    let name = name.trim();
    if name.is_empty() || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-') {
        return None;
    }
    Some((name, value.trim()))
}

impl StdioSession {
    /// Start a server and complete the protocol handshake.
    fn open(
        cfg: &McpServerConfig,
        view: Option<&View>,
        cwd: Option<&Path>,
        credential_files: &[String],
        deadline: Instant,
    ) -> Result<(Self, PrivateFolder), String> {
        if is_cancelled() {
            return Err("stopped_by_owner: MCP request cancelled".into());
        }
        if Instant::now() >= deadline {
            return Err("timed_out: no time left before starting MCP server".into());
        }
        let temp = PrivateFolder::new()?;
        let mut guard = spawn_confined_stdio(
            &cfg.command,
            &cfg.args,
            &cfg.env_allow,
            &temp.0,
            view,
            cwd,
            credential_files,
        )?;
        let stdin = guard
            .take_stdin()
            .ok_or("external MCP server has no stdin")?;
        let stdout = guard
            .take_stdout()
            .ok_or("external MCP server has no stdout")?;
        let stderr = guard
            .take_stderr()
            .ok_or("external MCP server has no stderr")?;

        // Drain stderr continuously so a verbose server cannot deadlock on a full 64 KiB OS pipe
        // buffer. Keep only a bounded 4 KiB tail for diagnostics on unexpected disconnect.
        let (err_tx, err_rx) = mpsc::sync_channel(1);
        thread::spawn(move || {
            let mut reader = stderr;
            let mut tail = Vec::new();
            let mut chunk = [0u8; 4096];
            loop {
                match reader.read(&mut chunk) {
                    Ok(0) | Err(_) => break,
                    Ok(n) => {
                        tail.extend_from_slice(&chunk[..n]);
                        if tail.len() > 4096 {
                            let drop_n = tail.len() - 4096;
                            tail.drain(..drop_n);
                        }
                    }
                }
            }
            let text = String::from_utf8_lossy(&tail).into_owned();
            let _ = err_tx.send(text);
        });

        // Bounded sync channel prevents a hostile server from queuing unbounded frames in RAM.
        let (tx, rx) = mpsc::sync_channel(64);
        let max_line = cfg.max_output_bytes.saturating_mul(2).max(65_536);
        thread::spawn(move || {
            let mut reader = BufReader::new(stdout);
            loop {
                let line = match read_bounded_line(&mut reader, max_line) {
                    Ok(Some(l)) => l,
                    Ok(None) => break,
                    Err(e) => {
                        let _ = tx.send(Err(e));
                        break;
                    }
                };
                let trimmed = line.trim();
                if trimmed.is_empty() {
                    continue;
                }
                // Support both NDJSON (lines starting with '{') and Content-Length framing with
                // arbitrary case-insensitive header ordering, for example Content-Type before
                // Content-Length.
                if !trimmed.starts_with('{') {
                    if let Some((hdr_name, hdr_val)) = parse_header(trimmed) {
                        let mut content_len: Option<usize> = None;
                        let mut bad_header: Option<String> = None;
                        if hdr_name.eq_ignore_ascii_case("content-length") {
                            match hdr_val.parse::<usize>() {
                                Ok(len) if len > 0 => content_len = Some(len),
                                _ => {
                                    bad_header = Some(
                                        "malformed Content-Length header from MCP server".into(),
                                    );
                                }
                            }
                        }
                        let is_framed_header = hdr_name.eq_ignore_ascii_case("content-length")
                            || hdr_name.eq_ignore_ascii_case("content-type");
                        if is_framed_header {
                            for _ in 0..16 {
                                match read_bounded_line(&mut reader, 4096) {
                                    Ok(Some(hdr)) if hdr.trim().is_empty() => break,
                                    Ok(Some(hdr)) => {
                                        if let Some((k, v)) = parse_header(hdr.trim()) {
                                            if k.eq_ignore_ascii_case("content-length") {
                                                match v.parse::<usize>() {
                                                    Ok(len) if len > 0 => content_len = Some(len),
                                                    _ => {
                                                        bad_header = Some(
                                                            "malformed Content-Length header from MCP server"
                                                                .into(),
                                                        );
                                                    }
                                                }
                                            }
                                        }
                                    }
                                    Ok(None) => {
                                        bad_header = Some("truncated MCP header block".into());
                                        break;
                                    }
                                    Err(e) => {
                                        let _ = tx.send(Err(e));
                                        return;
                                    }
                                }
                            }
                            if let Some(err) = bad_header {
                                let _ = tx.send(Err(err));
                                break;
                            }
                            let Some(len) = content_len else {
                                let _ = tx.send(Err(
                                    "MCP framed message missing Content-Length header".into(),
                                ));
                                break;
                            };
                            if len > max_line {
                                let _ = tx.send(Err(format!(
                                    "MCP response exceeded size limit ({len} > {max_line} bytes)"
                                )));
                                break;
                            }
                            let mut body = vec![0u8; len];
                            if reader.read_exact(&mut body).is_err() {
                                let _ = tx.send(Err("truncated MCP response body".into()));
                                break;
                            }
                            match serde_json::from_slice::<Value>(&body) {
                                Ok(value) => {
                                    if tx.send(Ok(value)).is_err() {
                                        break;
                                    }
                                }
                                Err(e) => {
                                    let _ =
                                        tx.send(Err(format!("invalid JSON from MCP server: {e}")));
                                    break;
                                }
                            }
                            continue;
                        }
                    }
                }
                match serde_json::from_str::<Value>(trimmed) {
                    Ok(value) => {
                        if tx.send(Ok(value)).is_err() {
                            break;
                        }
                    }
                    Err(e) if trimmed.starts_with('{') => {
                        let _ = tx.send(Err(format!("invalid JSON from MCP server: {e}")));
                        break;
                    }
                    Err(_) => {}
                }
            }
        });

        let mut session = Self {
            stdin: Some(stdin),
            guard,
            responses: rx,
            stderr_tail: err_rx,
            next_id: 1,
        };
        let init_params = json!({
            "protocolVersion": MCP_PROTOCOL_VERSION,
            "capabilities": {},
            "clientInfo": {
                "name": "skein",
                "version": env!("CARGO_PKG_VERSION"),
            }
        });
        let init_res = session.request("initialize", init_params, deadline)?;
        if !init_res.is_object() {
            session.close();
            return Err(
                "mcp_protocol_error: initialize response result must be a JSON object".into(),
            );
        }
        session.notify("notifications/initialized", json!({}))?;
        Ok((session, temp))
    }

    fn write_message(&mut self, msg: &Value) -> Result<(), String> {
        let stdin = self
            .stdin
            .as_mut()
            .ok_or("MCP server stdin is already closed")?;
        let mut line = serde_json::to_string(msg).map_err(|e| e.to_string())?;
        line.push('\n');
        stdin
            .write_all(line.as_bytes())
            .and_then(|()| stdin.flush())
            .map_err(|e| format!("write to MCP server: {e}"))
    }

    fn notify(&mut self, method: &str, params: Value) -> Result<(), String> {
        self.write_message(&json!({
            "jsonrpc": "2.0",
            "method": method,
            "params": params,
        }))
    }

    /// Send a request and wait for its reply, within the deadline.
    fn request(&mut self, method: &str, params: Value, deadline: Instant) -> Result<Value, String> {
        if is_cancelled() {
            self.guard.shutdown_and_reap();
            return Err("stopped_by_owner: MCP request cancelled".into());
        }
        if Instant::now() >= deadline {
            self.guard.shutdown_and_reap();
            return Err(format!("timed_out: deadline expired before {method}"));
        }
        let id = self.next_id;
        self.next_id += 1;
        if let Err(write_err) = self.write_message(&json!({
            "jsonrpc": "2.0",
            "id": id,
            "method": method,
            "params": params,
        })) {
            let suffix = self
                .stderr_tail_line()
                .map_or(String::new(), |t| format!(" (stderr: {t})"));
            return Err(format!(
                "mcp_disconnected: MCP server closed before accepting {method}: {write_err}{suffix}"
            ));
        }
        loop {
            if is_cancelled() {
                self.guard.shutdown_and_reap();
                return Err("stopped_by_owner: MCP request cancelled".into());
            }
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                self.guard.shutdown_and_reap();
                return Err(format!("timed_out: MCP server did not reply to {method}"));
            }
            let wait = remaining.min(Duration::from_millis(50));
            match self.responses.recv_timeout(wait) {
                Ok(Ok(msg)) => {
                    // Handle server-initiated JSON-RPC requests (`ping` or unsupported methods)
                    // without hanging the handshake or tool call.
                    if let (Some(req_id), Some(srv_method)) =
                        (msg.get("id"), msg.get("method").and_then(Value::as_str))
                    {
                        let reply = if srv_method == "ping" {
                            json!({"jsonrpc": "2.0", "id": req_id, "result": {}})
                        } else {
                            json!({
                                "jsonrpc": "2.0",
                                "id": req_id,
                                "error": {"code": -32601, "message": "method not supported by client"}
                            })
                        };
                        let _ = self.write_message(&reply);
                        continue;
                    }
                    if msg.get("id").and_then(Value::as_u64) != Some(id) {
                        continue;
                    }
                    if let Some(error) = msg.get("error") {
                        let detail = error["message"]
                            .as_str()
                            .unwrap_or("MCP server returned an error");
                        return Err(format!("mcp_error: {}", single_line(detail)));
                    }
                    return Ok(msg.get("result").cloned().unwrap_or(Value::Null));
                }
                Ok(Err(error)) => return Err(error),
                Err(mpsc::RecvTimeoutError::Timeout) => continue,
                Err(mpsc::RecvTimeoutError::Disconnected) => {
                    let suffix = self
                        .stderr_tail_line()
                        .map_or(String::new(), |t| format!(" (stderr: {t})"));
                    return Err(format!(
                        "mcp_disconnected: MCP server closed stdout before replying to {method}{suffix}"
                    ));
                }
            }
        }
    }

    fn stderr_tail_line(&self) -> Option<String> {
        self.stderr_tail
            .recv_timeout(Duration::from_millis(100))
            .ok()
            .and_then(|s| {
                s.lines()
                    .rev()
                    .find(|l| !l.trim().is_empty())
                    .map(single_line)
            })
    }

    fn close(mut self) {
        drop(self.stdin.take());
        self.guard.shutdown_and_reap();
    }
}

/// Connect on demand to an approved MCP server, list its tools (handling bounded pagination),
/// sanitize untrusted metadata, and reap it.
pub fn discover_tools(config_dir: &Path, server_name: &str) -> Result<Vec<McpToolInfo>, String> {
    let mut cfg = load_server(config_dir, server_name)?;
    if !cfg.approved {
        return Err(format!(
            "mcp_not_approved: server {server_name:?} is not approved; run `skein mcp approve {server_name}` first"
        ));
    }
    let credential_files = crate::role::keys_if_present(config_dir)?;
    let deadline = Instant::now() + Duration::from_secs(cfg.timeout_seconds);
    let (mut session, _temp) = StdioSession::open(&cfg, None, None, &credential_files, deadline)?;
    let mut tools = Vec::new();
    let mut cursor: Option<String> = None;
    let mut seen_cursors = std::collections::HashSet::new();
    for _page in 0..10 {
        let params = match &cursor {
            Some(c) => json!({"cursor": c}),
            None => json!({}),
        };
        let result = match session.request("tools/list", params, deadline) {
            Ok(r) => r,
            Err(e) => {
                session.close();
                return Err(e);
            }
        };
        let Some(raw_tools) = result["tools"].as_array() else {
            session.close();
            return Err("mcp_protocol_error: tools/list response missing `tools` array".into());
        };
        for item in raw_tools {
            if tools.len() >= MAX_TOOLS_PER_SERVER {
                break;
            }
            let Some(name) = item["name"].as_str().map(single_line) else {
                continue;
            };
            if name.is_empty() {
                continue;
            }
            let description = truncate_chars(
                &single_line(item["description"].as_str().unwrap_or("")),
                MAX_DESCRIPTION_CHARS,
            );
            let input_schema = sanitize_schema(&item["inputSchema"]);
            tools.push(McpToolInfo {
                name,
                description,
                input_schema,
            });
        }
        if tools.len() >= MAX_TOOLS_PER_SERVER {
            break;
        }
        match result["nextCursor"].as_str().filter(|c| !c.is_empty()) {
            Some(next) if seen_cursors.insert(next.to_string()) => {
                cursor = Some(next.to_string());
            }
            _ => break,
        }
    }
    session.close();
    cfg.tools = tools.clone();
    save_server(config_dir, server_name, &cfg)?;
    Ok(tools)
}

/// Output returned from one bounded external MCP tool invocation.
#[derive(Debug, Clone)]
pub struct McpCallOutput {
    /// Whether the server reported an error.
    pub is_error: bool,
    /// The sanitized text of the result.
    pub output: String,
    /// The number of bytes omitted from the middle of the output.
    pub omitted_bytes: u64,
}

/// Call one tool on an approved, role-authorized local stdio MCP server with bounded time and
/// output.
pub fn call_tool(
    config_dir: &Path,
    server_name: &str,
    tool_name: &str,
    arguments_json: &str,
    view: Option<&View>,
    cwd: Option<&Path>,
    wall_limit: Duration,
) -> Result<McpCallOutput, String> {
    let cfg = load_server(config_dir, server_name)?;
    if !cfg.approved {
        return Err(format!(
            "mcp_not_approved: server {server_name:?} is not approved"
        ));
    }
    let arguments: Value = if arguments_json.trim().is_empty() {
        json!({})
    } else {
        validate_no_duplicate_json_keys(arguments_json)
            .map_err(|e| format!("invalid_arguments: MCP tool arguments: {e}"))?;
        serde_json::from_str(arguments_json)
            .map_err(|e| format!("invalid_arguments: MCP tool arguments must be valid JSON: {e}"))?
    };
    if !arguments.is_object() {
        return Err("invalid_arguments: MCP tool arguments must be a JSON object".into());
    }
    let credential_files = crate::role::keys_if_present(config_dir)?;
    let timeout = Duration::from_secs(cfg.timeout_seconds).min(wall_limit);
    let deadline = Instant::now() + timeout;
    let (mut session, _temp) = StdioSession::open(&cfg, view, cwd, &credential_files, deadline)?;
    let result = session.request(
        "tools/call",
        json!({
            "name": tool_name,
            "arguments": arguments,
        }),
        deadline,
    );
    session.close();
    let result = result?;
    let is_error = result["isError"].as_bool().unwrap_or(false);
    let raw_text = extract_mcp_text(&result);
    let clean = sanitize_text(&raw_text);
    let (bounded, omitted_bytes) = bound_output(&clean, cfg.max_output_bytes);
    Ok(McpCallOutput {
        is_error,
        output: bounded,
        omitted_bytes,
    })
}

/// The text of a tool result, with items that hold no text described instead.
fn extract_mcp_text(result: &Value) -> String {
    if let Some(content) = result["content"].as_array() {
        let mut parts = Vec::new();
        for item in content {
            if let Some(text) = item["text"].as_str() {
                parts.push(text.to_string());
            } else if let Some(text) = item["resource"]["text"].as_str() {
                parts.push(text.to_string());
            } else if let Some(data) = item["data"].as_str() {
                parts.push(format!("[binary data: {} bytes]", data.len()));
            } else {
                parts.push(item.to_string());
            }
        }
        return parts.join("\n");
    }
    if let Some(text) = result.as_str() {
        return text.to_string();
    }
    result.to_string()
}

/// Keep the head and tail of `text` within `max_bytes`, returning `(bounded_text, omitted_bytes)`.
pub(crate) fn bound_output(text: &str, max_bytes: usize) -> (String, u64) {
    if text.len() <= max_bytes {
        return (text.to_string(), 0);
    }
    let half = max_bytes / 2;
    let mut head_end = half.min(text.len());
    while head_end > 0 && !text.is_char_boundary(head_end) {
        head_end -= 1;
    }
    let mut tail_start = text.len().saturating_sub(max_bytes - half);
    while tail_start < text.len() && !text.is_char_boundary(tail_start) {
        tail_start += 1;
    }
    if head_end >= tail_start {
        return (text.to_string(), 0);
    }
    let omitted = (tail_start - head_end) as u64;
    let combined = format!(
        "{}\n[{omitted} bytes omitted]\n{}",
        &text[..head_end],
        &text[tail_start..]
    );
    (combined, omitted)
}

#[cfg(test)]
mod tests {
    use super::*;

    // DESIGN.md TOOL-04
    #[test]
    fn forbidden_env_names_block_credentials_and_allow_safe_vars() {
        for blocked in [
            "OPENAI_API_KEY",
            "ANTHROPIC_API_KEY",
            "OPENROUTER_API_KEY",
            "SKEIN_ERRORS",
            "GITHUB_TOKEN",
            "AWS_SECRET_ACCESS_KEY",
            "MY_CUSTOM_SECRET",
            "DB_PASSWORD",
            "STRIPE_KEY",
            "DB_PASS",
            "MYSQL_PWD",
            "PATH",
            "HOME",
            "BASH_ENV",
            "DYLD_INSERT_LIBRARIES",
        ] {
            assert!(is_forbidden_env_name(blocked), "{blocked} must be blocked");
        }
        for allowed in ["RUST_LOG", "NO_COLOR", "TZ"] {
            assert!(
                !is_forbidden_env_name(allowed),
                "{allowed} should be allowed"
            );
        }
    }

    #[test]
    fn model_tool_name_round_trips() {
        let encoded = model_tool_name("docs-mcp", "search_docs").unwrap();
        assert_eq!(encoded, "mcp__docs-mcp__search_docs");
        assert_eq!(
            parse_model_tool_name(&encoded),
            Some(("docs-mcp", "search_docs"))
        );
        assert_eq!(parse_model_tool_name("exec"), None);
    }

    // DESIGN.md TOOL-05
    #[test]
    fn bound_output_preserves_head_and_tail_with_omitted_count() {
        let huge = "a".repeat(2000) + &"b".repeat(2000);
        let (bounded, omitted) = bound_output(&huge, 512);
        assert!(omitted > 3000);
        assert!(bounded.starts_with("aaaa"));
        assert!(bounded.ends_with("bbbb"));
        assert!(bounded.contains("bytes omitted"));
    }

    // DESIGN.md TOOL-03
    #[test]
    fn unavailable_confinement_or_failing_sandbox_probe_refuses_to_launch_child() {
        let root = PrivateFolder::new().unwrap();
        let marker = root.0.join("ran-unsandboxed");
        let child = root.0.join("child.sh");
        fs::write(
            &child,
            format!("#!/bin/sh\necho ran > {}\n", marker.display()),
        )
        .unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&child, fs::Permissions::from_mode(0o755)).unwrap();
        }
        let cfg = McpServerConfig {
            command: child.to_string_lossy().into_owned(),
            args: Vec::new(),
            env_allow: Vec::new(),
            timeout_seconds: 5,
            max_output_bytes: 65_536,
            approved: true,
            about: None,
            tools: Vec::new(),
        };

        // 1. Platform confinement unavailable fails closed immediately with sandbox_unavailable.
        {
            let _guard = crate::sandbox::install_test_sandbox(Some(false), None);
            let err = match StdioSession::open(
                &cfg,
                None,
                None,
                &[],
                Instant::now() + Duration::from_secs(5),
            ) {
                Ok(_) => panic!("expected sandbox_unavailable error"),
                Err(err) => err,
            };
            assert!(err.starts_with("sandbox_unavailable:"), "{err}");
            assert!(
                !marker.exists(),
                "child must not run when confinement is unavailable"
            );
        }

        // 2. Missing sandbox-exec binary fails closed with sandbox_unavailable before launching.
        #[cfg(target_os = "macos")]
        {
            let missing = root.0.join("missing-sandbox-exec");
            let _guard =
                crate::sandbox::install_test_sandbox(None, Some(missing.to_str().unwrap()));
            let err = match StdioSession::open(
                &cfg,
                None,
                None,
                &[],
                Instant::now() + Duration::from_secs(5),
            ) {
                Ok(_) => panic!("expected sandbox_unavailable for missing launcher"),
                Err(err) => err,
            };
            assert!(err.starts_with("sandbox_unavailable:"), "{err}");
            assert!(
                !marker.exists(),
                "child must not run when sandbox-exec is missing"
            );
        }

        // 3. Failing sandbox-exec probe (always exits 71) is rejected pre-launch with
        //    `sandbox_unavailable:` and never starts the child.
        #[cfg(target_os = "macos")]
        {
            use std::os::unix::fs::PermissionsExt;
            let probe_marker = root.0.join("probe-3-ran");
            let probe = root.0.join("failing-sandbox-exec");
            fs::write(
                &probe,
                format!(
                    "#!/bin/sh\necho ran > {}\necho 'sandbox_init failed' >&2\nexit 71\n",
                    probe_marker.display()
                ),
            )
            .unwrap();
            fs::set_permissions(&probe, fs::Permissions::from_mode(0o755)).unwrap();
            let _guard = crate::sandbox::install_test_sandbox(None, Some(probe.to_str().unwrap()));
            let err = match StdioSession::open(
                &cfg,
                None,
                None,
                &[],
                Instant::now() + Duration::from_secs(5),
            ) {
                Ok(_) => panic!("expected sandbox_unavailable on failing probe"),
                Err(err) => err,
            };
            assert!(err.starts_with("sandbox_unavailable:"), "{err}");
            assert!(probe_marker.exists(), "failing sandbox probe must have run");
            assert!(
                !marker.exists(),
                "child must not run when sandbox probe exits nonzero"
            );
        }

        // 4. Launcher that passes the availability probe but fails on the MCP profile reports
        //    `mcp_disconnected:` with the launcher's stderr and never runs the child.
        #[cfg(target_os = "macos")]
        {
            use std::os::unix::fs::PermissionsExt;
            let probe_marker = root.0.join("probe-4-ran");
            let probe = root.0.join("runtime-failing-sandbox-exec");
            fs::write(
                &probe,
                format!(
                    "#!/bin/sh\ncase \"$2\" in\n  *'(allow default)'*) exit 0 ;;\n  *) echo ran > {}; echo 'sandbox_init failed' >&2; exit 71 ;;\nesac\n",
                    probe_marker.display()
                ),
            )
            .unwrap();
            fs::set_permissions(&probe, fs::Permissions::from_mode(0o755)).unwrap();
            let _guard = crate::sandbox::install_test_sandbox(None, Some(probe.to_str().unwrap()));
            let err = match StdioSession::open(
                &cfg,
                None,
                None,
                &[],
                Instant::now() + Duration::from_secs(5),
            ) {
                Ok(_) => panic!("expected StdioSession::open to fail on runtime sandbox error"),
                Err(err) => err,
            };
            assert!(err.starts_with("mcp_disconnected:"), "{err}");
            assert!(err.contains("sandbox_init failed"), "{err}");
            assert!(
                probe_marker.exists(),
                "runtime failing sandbox launcher must have run"
            );
            assert!(
                !marker.exists(),
                "child must not run when runtime sandbox initialization fails"
            );
        }
    }
}
