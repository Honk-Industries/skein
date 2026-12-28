//! External local stdio MCP (Model Context Protocol) client and server configuration registry.
//!
//! Security and process-management invariants:
//! - Server configurations live strictly in user-owned `~/.config/skein/mcp/<name>.json`. Project-local
//!   files such as `.mcp.json` are never read or auto-executed.
//! - Every server requires explicit user approval (`approved: true`) before tool discovery or invocation,
//!   and can be revoked at any time (`approved: false`).
//! - Child processes run with a minimal sanitized environment (never passing Skein API keys, tokens, or
//!   host credential variables) and inside macOS Seatbelt sandboxing when available.
//! - Each child runs in its own process group (`setpgid(0, 0)`). On timeout, cancellation, or drop, the
//!   entire process group is terminated (`SIGTERM`, then `SIGKILL`) and reaped with `waitpid`.
//! - Tool names, descriptions, schemas, and outputs are treated as untrusted: control characters are
//!   stripped, lengths are bounded, and truncated outputs report `omitted_bytes`.

use crate::config::validate_no_duplicate_json_keys;
use crate::durability::{durable_sync_dir, durable_sync_file};
use crate::interrupt::is_cancelled;
use crate::role::{check_name, short};
use crate::sandbox::{PrivateFolder, View, COMMAND_PATH, SANDBOX_AVAILABLE};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use skein_shared::text::{sanitize_text, single_line};
use std::fs::{self, DirBuilder, OpenOptions};
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

pub const DEFAULT_TIMEOUT_SECONDS: u64 = 30;
pub const MAX_TIMEOUT_SECONDS: u64 = 300;
pub const DEFAULT_MAX_OUTPUT_BYTES: usize = 16_384;
pub const MAX_OUTPUT_BYTES: usize = 262_144;
const MAX_TOOLS_PER_SERVER: usize = 64;
const MAX_DESCRIPTION_CHARS: usize = 500;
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
    #[serde(default)]
    pub args: Vec<String>,
    /// Explicit host environment variable names forwarded to the server (credential-like names are rejected).
    #[serde(default)]
    pub env_allow: Vec<String>,
    /// Must be true before Skein will connect to discover or invoke tools.
    #[serde(default)]
    pub approved: bool,
    #[serde(default = "default_timeout_s")]
    pub timeout_seconds: u64,
    #[serde(default = "default_max_output")]
    pub max_output_bytes: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub about: Option<String>,
    /// Tools last discovered on demand via `skein mcp discover <name>`.
    #[serde(default)]
    pub tools: Vec<McpToolInfo>,
}

impl McpServerConfig {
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

/// Reject credential-like environment variable names so MCP servers and custom tools cannot exfiltrate keys.
/// Reject credential-like and runtime-injection environment variable names so MCP servers and custom
/// tools cannot exfiltrate credentials or override sanitized `PATH`/`HOME`/`TMPDIR`/`LANG`.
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
        "PATH", "HOME", "TMPDIR", "LANG", "BASH_ENV", "ENV", "ZDOTDIR", "IFS",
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

pub fn mcp_dir(config_dir: &Path) -> PathBuf {
    config_dir.join("mcp")
}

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

/// Detect untrusted project-local MCP configs (which Skein deliberately ignores and never auto-runs).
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
/// Tool descriptions are marked explicitly as untrusted external text, and colliding sanitized names
/// are deduplicated so providers never receive duplicate function definitions.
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

fn sanitize_schema(schema: &Value) -> Value {
    if schema.is_object() {
        schema.clone()
    } else {
        default_object_schema()
    }
}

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

/// Guard that terminates and reaps the child process group on drop so no external MCP process leaks.
pub(crate) struct ProcessGroupGuard {
    child: Option<Child>,
    pgid: libc::pid_t,
}

impl ProcessGroupGuard {
    pub(crate) fn new(child: Child) -> Self {
        let pgid = child.id() as libc::pid_t;
        Self {
            child: Some(child),
            pgid,
        }
    }

    pub(crate) fn child_mut(&mut self) -> &mut Child {
        self.child.as_mut().expect("child already taken")
    }

    /// Close stdin gracefully, wait briefly for leader exit, then unconditionally signal the entire
    /// process group (`SIGTERM`, then `SIGKILL`) so no background descendants survive or hold pipes open.
    pub(crate) fn shutdown_and_reap(&mut self) {
        if let Some(mut child) = self.child.take() {
            drop(child.stdin.take());
            let mut leader_exited = false;
            let deadline = Instant::now() + Duration::from_millis(150);
            loop {
                match child.try_wait() {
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
            // Always signal the entire process group (even if the leader already exited) to terminate descendants.
            unsafe {
                libc::kill(-self.pgid, libc::SIGTERM);
            }
            if !leader_exited {
                let kill_deadline = Instant::now() + Duration::from_millis(150);
                loop {
                    match child.try_wait() {
                        Ok(Some(_)) => {
                            leader_exited = true;
                            break;
                        }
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
            if !leader_exited {
                let _ = child.wait();
            }
        }
    }
}

impl Drop for ProcessGroupGuard {
    fn drop(&mut self) {
        self.shutdown_and_reap();
    }
}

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

/// Spawn an external command in its own process group with filtered environment and macOS Seatbelt sandbox.
/// Fails closed on platforms without sandboxing so external tools never run unconfined.
pub(crate) fn spawn_confined_stdio(
    command: &str,
    args: &[String],
    env_allow: &[String],
    temp_dir: &Path,
    view: Option<&View>,
    cwd: Option<&Path>,
    credential_files: &[String],
) -> Result<ProcessGroupGuard, String> {
    if !SANDBOX_AVAILABLE {
        return Err(
            "sandbox_unavailable: external MCP servers and custom tools require macOS sandboxing"
                .into(),
        );
    }

    // Grant read-only literal access only to the executable itself and (for script interpreters)
    // the first script-file argument, never arbitrary data-file arguments.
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
        if let Some(script_arg) = args.iter().find(|arg| !arg.starts_with('-')) {
            allow_file(script_arg);
        }
    }

    let (profile, params) = match view {
        Some(v) => v.mcp_sandbox_args(temp_dir, &extra_files),
        None => View::minimal_mcp_sandbox_args(temp_dir, &extra_files, credential_files)?,
    };
    let mut cmd = Command::new("/usr/bin/sandbox-exec");
    cmd.arg("-p").arg(&profile);
    for param in &params {
        cmd.arg("-D").arg(param);
    }
    cmd.arg("--").arg(command).args(args);

    cmd.env_clear()
        .env("PATH", COMMAND_PATH)
        .env("HOME", temp_dir)
        .env("TMPDIR", temp_dir)
        .env("LANG", "C.UTF-8")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    if let Some(dir) = cwd {
        cmd.current_dir(dir);
    } else {
        cmd.current_dir(temp_dir);
    }

    for var in env_allow {
        if !is_forbidden_env_name(var) {
            if let Ok(value) = std::env::var(var) {
                cmd.env(var, value);
            }
        }
    }

    unsafe {
        cmd.pre_exec(|| {
            if libc::setpgid(0, 0) != 0 {
                return Err(std::io::Error::last_os_error());
            }
            Ok(())
        });
    }

    let child = cmd
        .spawn()
        .map_err(|e| format!("failed to start external server {command:?}: {e}"))?;
    Ok(ProcessGroupGuard::new(child))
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
    // Field drop order is load-bearing: `stdin` is declared before `guard` so stdin closes first,
    // giving the child an EOF signal before `ProcessGroupGuard::drop` terminates the process group.
    stdin: Option<std::process::ChildStdin>,
    guard: ProcessGroupGuard,
    responses: mpsc::Receiver<Result<Value, String>>,
    next_id: u64,
}

impl StdioSession {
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
            .child_mut()
            .stdin
            .take()
            .ok_or("external MCP server has no stdin")?;
        let stdout = guard
            .child_mut()
            .stdout
            .take()
            .ok_or("external MCP server has no stdout")?;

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
                if let Some(len_str) = trimmed
                    .strip_prefix("Content-Length:")
                    .or_else(|| trimmed.strip_prefix("content-length:"))
                {
                    let Ok(len) = len_str.trim().parse::<usize>() else {
                        let _ =
                            tx.send(Err("malformed Content-Length header from MCP server".into()));
                        break;
                    };
                    if len > max_line {
                        let _ = tx.send(Err(format!(
                            "MCP response exceeded size limit ({len} > {max_line} bytes)"
                        )));
                        break;
                    }
                    loop {
                        match read_bounded_line(&mut reader, 4096) {
                            Ok(Some(hdr)) if !hdr.trim().is_empty() => continue,
                            Ok(_) => break,
                            Err(e) => {
                                let _ = tx.send(Err(e));
                                return;
                            }
                        }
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
                            let _ = tx.send(Err(format!("invalid JSON from MCP server: {e}")));
                            break;
                        }
                    }
                    continue;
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
        let _ = session.request("initialize", init_params, deadline)?;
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
        self.write_message(&json!({
            "jsonrpc": "2.0",
            "id": id,
            "method": method,
            "params": params,
        }))?;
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
                    return Err(format!(
                        "mcp_disconnected: MCP server closed stdout before replying to {method}"
                    ));
                }
            }
        }
    }

    fn close(mut self) {
        drop(self.stdin.take());
        self.guard.shutdown_and_reap();
    }
}

/// Connect on demand to an approved MCP server, list its tools, sanitize untrusted metadata, and reap it.
pub fn discover_tools(config_dir: &Path, server_name: &str) -> Result<Vec<McpToolInfo>, String> {
    let mut cfg = load_server(config_dir, server_name)?;
    if !cfg.approved {
        return Err(format!(
            "mcp_not_approved: server {server_name:?} is not approved; run `skein mcp approve {server_name}` first"
        ));
    }
    let credential_files = crate::role::keys(config_dir).unwrap_or_default();
    let deadline = Instant::now() + Duration::from_secs(cfg.timeout_seconds);
    let (mut session, _temp) = StdioSession::open(&cfg, None, None, &credential_files, deadline)?;
    let result = session.request("tools/list", json!({}), deadline);
    session.close();
    let result = result?;
    let raw_tools = result["tools"]
        .as_array()
        .ok_or("mcp_protocol_error: tools/list response missing `tools` array")?;
    let mut tools = Vec::new();
    for item in raw_tools.iter().take(MAX_TOOLS_PER_SERVER) {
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
    cfg.tools = tools.clone();
    save_server(config_dir, server_name, &cfg)?;
    Ok(tools)
}

/// Output returned from one bounded external MCP tool invocation.
#[derive(Debug, Clone)]
pub struct McpCallOutput {
    pub is_error: bool,
    pub output: String,
    pub omitted_bytes: u64,
}

/// Call one tool on an approved, role-authorized local stdio MCP server with bounded time and output.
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
    let credential_files = crate::role::keys(config_dir).unwrap_or_default();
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

fn extract_mcp_text(result: &Value) -> String {
    if let Some(content) = result["content"].as_array() {
        let mut parts = Vec::new();
        for item in content {
            if let Some(text) = item["text"].as_str() {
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

    #[test]
    fn bound_output_preserves_head_and_tail_with_omitted_count() {
        let huge = "a".repeat(2000) + &"b".repeat(2000);
        let (bounded, omitted) = bound_output(&huge, 512);
        assert!(omitted > 3000);
        assert!(bounded.starts_with("aaaa"));
        assert!(bounded.ends_with("bbbb"));
        assert!(bounded.contains("bytes omitted"));
    }
}
