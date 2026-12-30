//! `skein mcp` and `skein tools`: configure external local stdio MCP servers, discover tools on
//! demand, approve or revoke access, inspect schemas and permissions, register custom executable
//! tools and inspect discovered optional CLI tools.

use super::args::Arguments;
use super::error::Fail;
use super::output::{single_line, write_stdout};
use super::paths::home;
use serde_json::{json, Value};
use skein::mcp::{
    self, detect_ignored_project_configs, McpServerConfig, DEFAULT_MAX_OUTPUT_BYTES,
    DEFAULT_TIMEOUT_SECONDS,
};
use skein::role::check_name;
use skein::tools::{self, CustomToolConfig};
use skein_shared::text::{display_width, pad_right};
use std::path::Path;

/// Run `skein mcp`: list, show, add, discover, approve, revoke or remove an external local MCP
/// server. Approval is separate from authorization in a role.
pub fn mcp_command(g: &Arguments) -> Result<i32, Fail> {
    let config_dir = home()?.join(".config/skein");
    let here = std::env::current_dir().map_err(|e| format!("current directory: {e}"))?;
    let as_json = g.has_flag("-j");
    let sub = g.operands.first().map(String::as_str).unwrap_or("list");

    match sub {
        "list" => list_mcp(&config_dir, &here, as_json),
        "show" => {
            let name = g
                .operands
                .get(1)
                .ok_or_else(|| Fail::from("specify an MCP server name").hint("skein mcp -h"))?;
            let cfg = mcp::load_server(&config_dir, name)?;
            if as_json {
                let doc = json!({
                    "skein_mcp": 1,
                    "server": server_json(name, &cfg),
                });
                write_stdout(&format!("{doc}\n"))?;
            } else {
                write_stdout(&format_server_detail(name, &cfg))?;
            }
            Ok(0)
        }
        "add" => {
            let name = g
                .operands
                .get(1)
                .ok_or_else(|| Fail::from("usage: skein mcp add NAME COMMAND [ARG...]"))?;
            let command = g
                .operands
                .get(2)
                .ok_or_else(|| Fail::from("usage: skein mcp add NAME COMMAND [ARG...]"))?;
            check_name("mcp server", name)?;
            let args = g.operands.get(3..).unwrap_or(&[]).to_vec();
            let timeout_seconds = match g.value("--timeout") {
                Some(raw) => raw
                    .parse()
                    .map_err(|_| format!("--timeout requires seconds, not {raw:?}"))?,
                None => DEFAULT_TIMEOUT_SECONDS,
            };
            let env_allow = g.values_of("--env").to_vec();
            let cfg = McpServerConfig {
                command: command.clone(),
                args,
                env_allow,
                approved: g.has_flag("--approve"),
                timeout_seconds,
                max_output_bytes: DEFAULT_MAX_OUTPUT_BYTES,
                about: g.value("--about").map(str::to_string),
                tools: Vec::new(),
            };
            let path = mcp::save_server(&config_dir, name, &cfg)?;
            if as_json {
                write_stdout(&format!(
                    "{}\n",
                    json!({
                        "skein_mcp": 1,
                        "server": server_json(name, &cfg),
                        "path": path.display().to_string(),
                    })
                ))?;
            } else {
                let status = if cfg.approved {
                    "approved"
                } else {
                    "not approved yet (run `skein mcp approve` before discovering or calling tools)"
                };
                write_stdout(&format!(
                    "Saved MCP server {name} ({status}). Authorize it in a role with: skein role -s mcp={name} ROLE\n"
                ))?;
            }
            Ok(0)
        }
        "approve" => set_mcp_approval(&config_dir, g.operands.get(1), true, as_json),
        "revoke" => set_mcp_approval(&config_dir, g.operands.get(1), false, as_json),
        "discover" => {
            let name = g
                .operands
                .get(1)
                .ok_or_else(|| Fail::from("specify an MCP server name to discover"))?;
            let discovered = mcp::discover_tools(&config_dir, name)?;
            let cfg = mcp::load_server(&config_dir, name)?;
            if as_json {
                write_stdout(&format!(
                    "{}\n",
                    json!({
                        "skein_mcp": 1,
                        "server": server_json(name, &cfg),
                        "discovered_count": discovered.len(),
                    })
                ))?;
            } else {
                write_stdout(&format!(
                    "Discovered {} tool(s) from {name} (descriptions treated as untrusted):\n",
                    discovered.len()
                ))?;
                for tool in &discovered {
                    write_stdout(&format!(
                        "  {}  {}\n",
                        single_line(&tool.name),
                        single_line(&tool.description)
                    ))?;
                }
            }
            Ok(0)
        }
        "rm" => {
            let name = g
                .operands
                .get(1)
                .ok_or_else(|| Fail::from("specify an MCP server name to remove"))?;
            mcp::remove_server(&config_dir, name)?;
            if as_json {
                write_stdout(&format!("{}\n", json!({"skein_mcp": 1, "removed": name})))?;
            } else {
                write_stdout(&format!("Removed MCP server {name}.\n"))?;
            }
            Ok(0)
        }
        other => Err(Fail::from(format!(
            "unknown mcp action {other:?}; use list, show, add, discover, approve, revoke or rm"
        ))
        .hint("skein mcp -h")),
    }
}

/// Approve or revoke one MCP server. An approved server is still called only by a role that names
/// it.
fn set_mcp_approval(
    config_dir: &Path,
    name: Option<&String>,
    approved: bool,
    as_json: bool,
) -> Result<i32, Fail> {
    let name = name.ok_or_else(|| Fail::from("specify an MCP server name"))?;
    let mut cfg = mcp::load_server(config_dir, name)?;
    cfg.approved = approved;
    mcp::save_server(config_dir, name, &cfg)?;
    if as_json {
        write_stdout(&format!(
            "{}\n",
            json!({"skein_mcp": 1, "server": server_json(name, &cfg)})
        ))?;
    } else if approved {
        write_stdout(&format!(
            "Approved MCP server {name}. Run `skein mcp discover {name}` to inspect its tools.\n"
        ))?;
    } else {
        write_stdout(&format!(
            "Revoked approval for MCP server {name}. It will no longer be discovered or invoked.\n"
        ))?;
    }
    Ok(0)
}

/// One MCP server as the fields of `skein mcp -j`.
fn server_json(name: &str, cfg: &McpServerConfig) -> Value {
    json!({
        "name": name,
        "command": cfg.command,
        "args": cfg.args,
        "env_allow": cfg.env_allow,
        "approved": cfg.approved,
        "timeout_seconds": cfg.timeout_seconds,
        "max_output_bytes": cfg.max_output_bytes,
        "about": cfg.about,
        "tools": cfg.tools,
    })
}

/// One MCP server for a terminal, with its command, limits and discovered tools.
fn format_server_detail(name: &str, cfg: &McpServerConfig) -> String {
    let mut out = format!(
        "MCP server: {name}\nstatus:     {}\ncommand:    {} {}\ntimeout:    {} s\nmax output: {} bytes\n",
        if cfg.approved { "approved" } else { "revoked / pending approval" },
        single_line(&cfg.command),
        cfg.args.iter().map(|a| single_line(a)).collect::<Vec<_>>().join(" "),
        cfg.timeout_seconds,
        cfg.max_output_bytes,
    );
    if !cfg.env_allow.is_empty() {
        out.push_str(&format!("env_allow:  {}\n", cfg.env_allow.join(", ")));
    }
    if cfg.tools.is_empty() {
        out.push_str("tools:      none discovered yet (run `skein mcp discover`)\n");
    } else {
        out.push_str(&format!("tools ({}):\n", cfg.tools.len()));
        for tool in &cfg.tools {
            out.push_str(&format!(
                "  {}  {}\n    schema: {}\n",
                single_line(&tool.name),
                single_line(&tool.description),
                single_line(&tool.input_schema.to_string()),
            ));
        }
    }
    out
}

/// List the configured MCP servers and report project configuration files that Skein ignores.
fn list_mcp(config_dir: &Path, here: &Path, as_json: bool) -> Result<i32, Fail> {
    let names = mcp::list_servers(config_dir)?;
    // A project file is never read or run; report it so that the user knows why it has no effect.
    let ignored = detect_ignored_project_configs(here);
    let mut servers = Vec::new();
    for name in &names {
        if let Ok(cfg) = mcp::load_server(config_dir, name) {
            servers.push((name.clone(), cfg));
        }
    }
    if as_json {
        let items: Vec<Value> = servers
            .iter()
            .map(|(name, cfg)| server_json(name, cfg))
            .collect();
        write_stdout(&format!(
            "{}\n",
            json!({
                "skein_mcp": 1,
                "servers": items,
                "ignored_project_configs": ignored,
            })
        ))?;
        return Ok(0);
    }
    if servers.is_empty() {
        write_stdout("No external MCP servers configured.\nAdd one with: skein mcp add NAME COMMAND [ARG...]\n")?;
    } else {
        let name_width = servers
            .iter()
            .map(|(name, _)| display_width(name))
            .max()
            .unwrap_or(0)
            .max(18);
        let status_width = servers
            .iter()
            .map(|(_, cfg)| if cfg.approved { 8 } else { 10 })
            .max()
            .unwrap_or(0)
            .max(10);
        for (name, cfg) in &servers {
            let status = if cfg.approved {
                "approved"
            } else {
                "unapproved"
            };
            write_stdout(&format!(
                "{}  {}  {} tool(s)  {}\n",
                pad_right(name, name_width),
                pad_right(status, status_width),
                cfg.tools.len(),
                single_line(&cfg.command),
            ))?;
        }
    }
    if !ignored.is_empty() {
        write_stdout(&format!(
            "Ignored project MCP config(s) (never auto-run): {}\n",
            ignored.join(", ")
        ))?;
    }
    Ok(0)
}

/// Run `skein tools`: list optional, custom and discovered MCP tools, and manage custom executable
/// tools. The synopsis is in the manual and in `skein tools -h`.
pub fn tools_command(g: &Arguments) -> Result<i32, Fail> {
    let config_dir = home()?.join(".config/skein");
    let as_json = g.has_flag("-j");
    let sub = g.operands.first().map(String::as_str).unwrap_or("list");

    match sub {
        "list" => list_tools(&config_dir, as_json),
        "show" => {
            let name = g
                .operands
                .get(1)
                .ok_or_else(|| Fail::from("specify a custom tool name"))?;
            let cfg = tools::load_custom_tool(&config_dir, name)?;
            if as_json {
                write_stdout(&format!(
                    "{}\n",
                    json!({
                        "skein_tools": 1,
                        "custom_tool": custom_tool_json(name, &cfg),
                    })
                ))?;
            } else {
                write_stdout(&format!(
                    "Custom tool: {name}\nstatus:      {}\ncommand:     {} {}\ndescription: {}\ntimeout:     {} s\nmax output:  {} bytes\nschema:      {}\n",
                    if cfg.approved { "approved" } else { "revoked / pending approval" },
                    single_line(&cfg.command),
                    cfg.args.iter().map(|a| single_line(a)).collect::<Vec<_>>().join(" "),
                    single_line(&cfg.description),
                    cfg.timeout_seconds,
                    cfg.max_output_bytes,
                    single_line(&cfg.input_schema.to_string()),
                ))?;
            }
            Ok(0)
        }
        "add" => {
            let name = g
                .operands
                .get(1)
                .ok_or_else(|| Fail::from("usage: skein tools add NAME COMMAND [ARG...]"))?;
            let command = g
                .operands
                .get(2)
                .ok_or_else(|| Fail::from("usage: skein tools add NAME COMMAND [ARG...]"))?;
            check_name("tool", name)?;
            let args = g.operands.get(3..).unwrap_or(&[]).to_vec();
            let description = g
                .value("--description")
                .map(str::to_string)
                .unwrap_or_else(|| format!("Custom executable tool {name}"));
            let input_schema = match g.value("--schema") {
                Some(raw) => serde_json::from_str(raw)
                    .map_err(|e| format!("--schema must be valid JSON: {e}"))?,
                None => json!({"type": "object", "properties": {}}),
            };
            let timeout_seconds = match g.value("--timeout") {
                Some(raw) => raw
                    .parse()
                    .map_err(|_| format!("--timeout requires seconds, not {raw:?}"))?,
                None => DEFAULT_TIMEOUT_SECONDS,
            };
            let cfg = CustomToolConfig {
                command: command.clone(),
                args,
                description,
                input_schema,
                env_allow: g.values_of("--env").to_vec(),
                approved: g.has_flag("--approve"),
                timeout_seconds,
                max_output_bytes: DEFAULT_MAX_OUTPUT_BYTES,
            };
            let path = tools::save_custom_tool(&config_dir, name, &cfg)?;
            if as_json {
                write_stdout(&format!(
                    "{}\n",
                    json!({
                        "skein_tools": 1,
                        "custom_tool": custom_tool_json(name, &cfg),
                        "path": path.display().to_string(),
                    })
                ))?;
            } else {
                let status = if cfg.approved {
                    "approved"
                } else {
                    "not approved yet (run `skein tools approve`)"
                };
                write_stdout(&format!(
                    "Registered custom tool {name} ({status}). Authorize it in a role with: skein role -s tools={name} ROLE\n"
                ))?;
            }
            Ok(0)
        }
        "approve" => set_tool_approval(&config_dir, g.operands.get(1), true, as_json),
        "revoke" => set_tool_approval(&config_dir, g.operands.get(1), false, as_json),
        "rm" => {
            let name = g
                .operands
                .get(1)
                .ok_or_else(|| Fail::from("specify a custom tool name to remove"))?;
            tools::remove_custom_tool(&config_dir, name)?;
            if as_json {
                write_stdout(&format!("{}\n", json!({"skein_tools": 1, "removed": name})))?;
            } else {
                write_stdout(&format!("Removed custom tool {name}.\n"))?;
            }
            Ok(0)
        }
        other => Err(Fail::from(format!(
            "unknown tools action {other:?}; use list, show, add, approve, revoke or rm"
        ))
        .hint("skein tools -h")),
    }
}

/// Approve or revoke one custom executable tool. Approval does not authorize its use in a role.
fn set_tool_approval(
    config_dir: &Path,
    name: Option<&String>,
    approved: bool,
    as_json: bool,
) -> Result<i32, Fail> {
    let name = name.ok_or_else(|| Fail::from("specify a custom tool name"))?;
    let mut cfg = tools::load_custom_tool(config_dir, name)?;
    cfg.approved = approved;
    tools::save_custom_tool(config_dir, name, &cfg)?;
    if as_json {
        write_stdout(&format!(
            "{}\n",
            json!({"skein_tools": 1, "custom_tool": custom_tool_json(name, &cfg)})
        ))?;
    } else if approved {
        write_stdout(&format!("Approved custom tool {name}.\n"))?;
    } else {
        write_stdout(&format!("Revoked approval for custom tool {name}.\n"))?;
    }
    Ok(0)
}

/// One custom executable tool as the fields of `skein tools -j`.
fn custom_tool_json(name: &str, cfg: &CustomToolConfig) -> Value {
    json!({
        "name": name,
        "command": cfg.command,
        "args": cfg.args,
        "description": cfg.description,
        "input_schema": cfg.input_schema,
        "env_allow": cfg.env_allow,
        "approved": cfg.approved,
        "timeout_seconds": cfg.timeout_seconds,
        "max_output_bytes": cfg.max_output_bytes,
    })
}

/// List the optional local programs, the registered custom tools and the tools discovered on MCP
/// servers that the user configured.
fn list_tools(config_dir: &Path, as_json: bool) -> Result<i32, Fail> {
    let optional = tools::discover_optional_tools();
    let custom_names = tools::list_custom_tools(config_dir)?;
    let mut custom = Vec::new();
    for name in &custom_names {
        if let Ok(cfg) = tools::load_custom_tool(config_dir, name) {
            custom.push((name.clone(), cfg));
        }
    }
    let mcp_names = mcp::list_servers(config_dir)?;
    let mut mcp_tools = Vec::new();
    for server in &mcp_names {
        if let Ok(cfg) = mcp::load_server(config_dir, server) {
            for tool in cfg.tools {
                mcp_tools.push((server.clone(), cfg.approved, tool));
            }
        }
    }
    if as_json {
        let custom_json: Vec<Value> = custom
            .iter()
            .map(|(name, cfg)| custom_tool_json(name, cfg))
            .collect();
        let mcp_json: Vec<Value> = mcp_tools
            .iter()
            .map(|(server, approved, tool)| {
                json!({
                    "server": server,
                    "approved": approved,
                    "name": tool.name,
                    "description": tool.description,
                    "input_schema": tool.input_schema,
                })
            })
            .collect();
        write_stdout(&format!(
            "{}\n",
            json!({
                "skein_tools": 1,
                "optional": optional,
                "custom": custom_json,
                "mcp": mcp_json,
            })
        ))?;
        return Ok(0);
    }

    write_stdout("Optional local CLI tools:\n")?;
    for tool in &optional {
        let state = match &tool.path {
            Some(path) if tool.sandbox_usable => path.as_str().to_string(),
            Some(path) => format!("{path} [blocked in exec sandbox: {}]", tool.limitation),
            None => "not found".to_string(),
        };
        write_stdout(&format!(
            "  {:12}  {:10}  {}  (fallback: {})\n",
            tool.name, tool.category, state, tool.fallback
        ))?;
    }
    write_stdout("\nCustom executable tools:\n")?;
    if custom.is_empty() {
        write_stdout("  none registered (register with: skein tools add NAME COMMAND [ARG...])\n")?;
    } else {
        for (name, cfg) in &custom {
            let status = if cfg.approved {
                "approved"
            } else {
                "unapproved"
            };
            write_stdout(&format!(
                "  {name:16}  {status:10}  {} — {}\n",
                single_line(&cfg.command),
                single_line(&cfg.description),
            ))?;
        }
    }
    write_stdout("\nDiscovered MCP tools:\n")?;
    if mcp_tools.is_empty() {
        write_stdout("  none discovered (configure with: skein mcp add / approve / discover)\n")?;
    } else {
        for (server, approved, tool) in &mcp_tools {
            let status = if *approved { "approved" } else { "revoked" };
            write_stdout(&format!(
                "  {server}/{}  [{status}]  {}\n",
                single_line(&tool.name),
                single_line(&tool.description),
            ))?;
        }
    }
    Ok(0)
}
