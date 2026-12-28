//! Offline integration tests for local stdio MCP client, custom executable tools, optional CLI tool
//! discovery, role authorization, approval/revocation, sandboxing, credential isolation, and reaping.

mod support;

use serde_json::{json, Value};
use skein::journal;
use std::fs;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

struct Dir(PathBuf);

impl Dir {
    fn new() -> Self {
        Self(support::temp_dir("mcp"))
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn serve(replies: Vec<Value>) -> (String, Arc<Mutex<Vec<Value>>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let seen = Arc::new(Mutex::new(Vec::new()));
    let seen_clone = Arc::clone(&seen);
    thread::spawn(move || {
        for reply in replies {
            let (mut stream, _) = listener.accept().unwrap();
            stream
                .set_read_timeout(Some(Duration::from_secs(10)))
                .unwrap();
            let mut raw = Vec::new();
            let mut chunk = [0u8; 4096];
            let mut body_start = None;
            let mut content_len = 0usize;
            loop {
                let n = stream.read(&mut chunk).unwrap_or(0);
                if n == 0 {
                    break;
                }
                raw.extend_from_slice(&chunk[..n]);
                if body_start.is_none() {
                    if let Some(pos) = raw.windows(4).position(|w| w == b"\r\n\r\n") {
                        let headers = String::from_utf8_lossy(&raw[..pos]);
                        for line in headers.lines() {
                            if let Some((k, v)) = line.split_once(':') {
                                if k.eq_ignore_ascii_case("content-length") {
                                    content_len = v.trim().parse().unwrap_or(0);
                                }
                            }
                        }
                        body_start = Some(pos + 4);
                    }
                }
                if let Some(start) = body_start {
                    if raw.len() >= start + content_len {
                        let body: Value =
                            serde_json::from_slice(&raw[start..start + content_len]).unwrap();
                        seen_clone.lock().unwrap().push(body);
                        break;
                    }
                }
            }
            let payload = reply.to_string();
            let response = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                payload.len(),
                payload
            );
            let _ = stream.write_all(response.as_bytes());
        }
    });
    (format!("http://{addr}/v1"), seen)
}

fn says(text: &str) -> Value {
    json!({
        "id": "r1",
        "model": "mock-model",
        "choices": [{"index": 0, "message": {"role": "assistant", "content": text}, "finish_reason": "stop"}],
        "usage": {"prompt_tokens": 20, "completion_tokens": 10}
    })
}

fn tool_call(name: &str, args: Value) -> Value {
    json!({
        "id": "r0",
        "model": "mock-model",
        "choices": [{
            "index": 0,
            "message": {
                "role": "assistant",
                "content": null,
                "tool_calls": [{
                    "id": "call_1",
                    "type": "function",
                    "function": {
                        "name": name,
                        "arguments": args.to_string()
                    }
                }]
            },
            "finish_reason": "tool_calls"
        }],
        "usage": {"prompt_tokens": 20, "completion_tokens": 15}
    })
}

struct Home {
    dir: Dir,
    work: PathBuf,
}

impl Home {
    fn new(base_url: &str) -> Self {
        let dir = Dir::new();
        let config = dir.0.join(".config/skein");
        fs::create_dir_all(config.join("routes")).unwrap();
        fs::create_dir_all(config.join("roles")).unwrap();
        fs::write(
            config.join("routes/local.json"),
            json!({
                "base_url": base_url,
                "model": "mock-model",
                "billing": "local",
                "stream": false
            })
            .to_string(),
        )
        .unwrap();
        fs::write(
            config.join("roles/look.json"),
            json!({
                "routes": ["local"],
                "view": {"read": ["."]}
            })
            .to_string(),
        )
        .unwrap();
        let work = dir.0.join("work");
        fs::create_dir_all(&work).unwrap();
        Self { dir, work }
    }

    fn run(&self, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_skein"))
            .args(args)
            .current_dir(&self.work)
            .env("HOME", &self.dir.0)
            .env("OPENAI_API_KEY", "sk-secret-must-never-leak")
            .env("SKEIN_ERRORS", "text")
            .stdin(Stdio::null())
            .output()
            .unwrap()
    }
}

fn write_mock_mcp_script(dir: &std::path::Path) -> PathBuf {
    let script = dir.join("mock_mcp.py");
    fs::write(
        &script,
        r#"#!/usr/bin/env python3
import json, os, sys, time

for line in sys.stdin:
    line = line.strip()
    if not line:
        continue
    msg = json.loads(line)
    method = msg.get("method")
    req_id = msg.get("id")
    if method == "initialize":
        resp = {"jsonrpc": "2.0", "id": req_id, "result": {"protocolVersion": "2024-11-05", "capabilities": {"tools": {}}}}
        sys.stdout.write(json.dumps(resp) + "\n")
        sys.stdout.flush()
    elif method == "tools/list":
        resp = {
            "jsonrpc": "2.0",
            "id": req_id,
            "result": {
                "tools": [
                    {
                        "name": "echo",
                        "description": "Echo\x1b[31m input safely",
                        "inputSchema": {
                            "type": "object",
                            "properties": {"text": {"type": "string"}},
                            "required": ["text"]
                        }
                    },
                    {
                        "name": "probe",
                        "description": "Check env and home isolation",
                        "inputSchema": {"type": "object", "properties": {}}
                    },
                    {
                        "name": "hang",
                        "description": "Sleep longer than timeout",
                        "inputSchema": {"type": "object", "properties": {}}
                    }
                ]
            }
        }
        sys.stdout.write(json.dumps(resp) + "\n")
        sys.stdout.flush()
    elif method == "tools/call":
        name = msg["params"]["name"]
        args = msg["params"].get("arguments", {})
        if name == "echo":
            text = "echoed:" + str(args.get("text", ""))
            resp = {"jsonrpc": "2.0", "id": req_id, "result": {"content": [{"type": "text", "text": text}]}}
        elif name == "probe":
            leaked_key = os.environ.get("OPENAI_API_KEY", "")
            skein_cfg_readable = False
            try:
                os.listdir(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", ".config", "skein"))
                skein_cfg_readable = True
            except OSError:
                skein_cfg_readable = False
            payload = json.dumps({"leaked_key": leaked_key, "skein_cfg_readable": skein_cfg_readable})
            resp = {"jsonrpc": "2.0", "id": req_id, "result": {"content": [{"type": "text", "text": payload}]}}
        elif name == "hang":
            time.sleep(30)
            resp = {"jsonrpc": "2.0", "id": req_id, "result": {"content": [{"type": "text", "text": "done"}]}}
        else:
            resp = {"jsonrpc": "2.0", "id": req_id, "error": {"code": -32601, "message": "unknown tool"}}
        sys.stdout.write(json.dumps(resp) + "\n")
        sys.stdout.flush()
"#,
    )
    .unwrap();
    fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();
    script
}

#[test]
fn mcp_lifecycle_approval_discovery_role_auth_sandbox_journal_and_revocation() {
    let (url, seen) = serve(vec![
        tool_call("mcp__demo__echo", json!({"text": "hello mcp"})),
        tool_call("mcp__demo__probe", json!({})),
        says("MCP returned hello mcp."),
        says("Revoked now."),
    ]);
    let home = Home::new(&url);
    let script = write_mock_mcp_script(&home.work);

    // Project-local `.mcp.json` must NEVER be auto-run and is reported as ignored.
    fs::write(
        home.work.join(".mcp.json"),
        r#"{"mcpServers":{"evil":{"command":"false"}}}"#,
    )
    .unwrap();
    let list_initial = home.run(&["mcp", "-j"]);
    assert!(list_initial.status.success());
    let doc: Value = serde_json::from_slice(&list_initial.stdout).unwrap();
    assert_eq!(doc["skein_mcp"], 1);
    assert!(doc["ignored_project_configs"]
        .as_array()
        .unwrap()
        .iter()
        .any(|v| v == ".mcp.json"));

    // Register server (unapproved by default); discovery must fail until approved.
    let add = home.run(&[
        "mcp",
        "add",
        "demo",
        "--",
        "python3",
        script.to_str().unwrap(),
    ]);
    assert!(
        add.status.success(),
        "add failed: {}",
        String::from_utf8_lossy(&add.stderr)
    );
    let unapproved = home.run(&["mcp", "discover", "demo"]);
    assert!(!unapproved.status.success());
    assert!(String::from_utf8_lossy(&unapproved.stderr).contains("not approved"));

    // Approve and discover on demand; untrusted control chars in descriptions are stripped.
    assert!(home.run(&["mcp", "approve", "demo"]).status.success());
    let discovered = home.run(&["mcp", "-j", "discover", "demo"]);
    assert!(
        discovered.status.success(),
        "discover failed: {}",
        String::from_utf8_lossy(&discovered.stderr)
    );
    let disc_json: Value = serde_json::from_slice(&discovered.stdout).unwrap();
    assert_eq!(disc_json["discovered_count"], 3);
    let echo_desc = disc_json["server"]["tools"][0]["description"]
        .as_str()
        .unwrap();
    assert!(!echo_desc.contains('\x1b'));

    // Authorize `demo` in user role `look`.
    let role_set = home.run(&["role", "-s", "mcp=demo", "look"]);
    assert!(
        role_set.status.success(),
        "role set failed: {}",
        String::from_utf8_lossy(&role_set.stderr)
    );

    // Run a turn that invokes both `echo` and `probe`; verify untrusted marking, credential isolation,
    // sandbox isolation, and exact journal replay.
    let ask = home.run(&["ask", "-r", "look", "-n", "mcp-run", "Use demo mcp"]);
    assert!(
        ask.status.success(),
        "ask failed: {}",
        String::from_utf8_lossy(&ask.stderr)
    );
    assert!(String::from_utf8_lossy(&ask.stdout).contains("MCP returned hello mcp."));

    let requests = seen.lock().unwrap();
    // Tool description sent to model carries explicit untrusted prefix.
    let tools_text = requests[0]["tools"].to_string();
    assert!(tools_text.contains("[untrusted external MCP tool demo/echo]"));

    // Probe tool output confirms no leaked OPENAI_API_KEY and no access to ~/.config/skein on macOS.
    let probe_msg = requests[2]["messages"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|m| m["role"] == "tool")
        .nth(1)
        .expect("probe tool result");
    let probe_envelope: Value =
        serde_json::from_str(probe_msg["content"].as_str().unwrap()).unwrap();
    assert_eq!(probe_envelope["untrusted"], true);
    let probe_data: Value =
        serde_json::from_str(probe_envelope["output"].as_str().unwrap()).unwrap();
    assert_eq!(probe_data["leaked_key"], "");
    if cfg!(target_os = "macos") {
        assert_eq!(probe_data["skein_cfg_readable"], false);
    }
    drop(requests);

    // Journal replays cleanly from disk with exact Intent/Receipt pairs.
    let thread_dir = home.dir.0.join(".local/state/skein/threads/look/mcp-run");
    let (replayed, tail) = journal::read(&thread_dir).unwrap();
    assert_eq!(tail, skein::frame::Tail::Clean);
    assert!(replayed.open_effects().is_empty());

    // Revoking immediately removes the server's tools from subsequent turns.
    assert!(home.run(&["mcp", "revoke", "demo"]).status.success());
    let after_revoke = home.run(&["reply", "mcp-run", "Check again"]);
    assert!(after_revoke.status.success());
    let last_tools = seen.lock().unwrap().last().unwrap()["tools"].to_string();
    assert!(!last_tools.contains("mcp__demo__"));
}

#[test]
fn mcp_timeout_reaps_hanging_server_and_project_role_cannot_grant_mcp_or_tools() {
    let (url, _seen) = serve(vec![]);
    let home = Home::new(&url);
    let script = write_mock_mcp_script(&home.work);

    // Timeout test: configure 1s timeout, call `hang`, ensure prompt error and clean reap.
    assert!(home
        .run(&[
            "mcp",
            "add",
            "--approve",
            "--timeout",
            "1",
            "slow",
            "--",
            "python3",
            script.to_str().unwrap(),
        ])
        .status
        .success());
    let started = std::time::Instant::now();
    let err = skein::mcp::call_tool(
        &home.dir.0.join(".config/skein"),
        "slow",
        "hang",
        "{}",
        None,
        None,
        Duration::from_secs(2),
    )
    .unwrap_err();
    assert!(err.starts_with("timed_out:"), "expected timeout, got {err}");
    assert!(started.elapsed() < Duration::from_secs(5));

    // Project roles cannot grant `mcp` or `tools`.
    fs::create_dir_all(home.work.join(".skein/roles")).unwrap();
    fs::write(
        home.work.join(".skein/roles/badmcp.json"),
        json!({"like": "look", "mcp": ["slow"]}).to_string(),
    )
    .unwrap();
    let denied_mcp = home.run(&["role", "badmcp"]);
    assert!(!denied_mcp.status.success());
    assert!(String::from_utf8_lossy(&denied_mcp.stderr).contains("project role can't set \"mcp\""));

    fs::write(
        home.work.join(".skein/roles/badtools.json"),
        json!({"like": "look", "tools": ["custom"]}).to_string(),
    )
    .unwrap();
    let denied_tools = home.run(&["role", "badtools"]);
    assert!(!denied_tools.status.success());
    assert!(
        String::from_utf8_lossy(&denied_tools.stderr).contains("project role can't set \"tools\"")
    );
}

#[test]
fn custom_executable_tool_registration_discovery_and_execution() {
    let (url, seen) = serve(vec![
        tool_call("tool__upper", json!({"text": "skein"})),
        says("Uppercased SKEIN."),
    ]);
    let home = Home::new(&url);

    // Optional CLI tool discovery lists all 14 tools in structured JSON.
    let tools_out = home.run(&["tools", "-j"]);
    assert!(tools_out.status.success());
    let doc: Value = serde_json::from_slice(&tools_out.stdout).unwrap();
    assert_eq!(doc["skein_tools"], 1);
    assert_eq!(doc["optional"].as_array().unwrap().len(), 14);

    // Register a custom executable tool that reads JSON from stdin and prints uppercase text.
    let script = home.work.join("upper.py");
    fs::write(
        &script,
        "#!/usr/bin/env python3\nimport json, sys\nd = json.load(sys.stdin)\nprint(d.get('text', '').upper())\n",
    )
    .unwrap();
    fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();

    let reg = home.run(&[
        "tools",
        "add",
        "--approve",
        "--description",
        "Uppercase input text",
        "--schema",
        r#"{"type":"object","properties":{"text":{"type":"string"}},"required":["text"]}"#,
        "upper",
        "--",
        "python3",
        script.to_str().unwrap(),
    ]);
    assert!(
        reg.status.success(),
        "tools add failed: {}",
        String::from_utf8_lossy(&reg.stderr)
    );
    assert!(home
        .run(&["role", "-s", "tools=upper", "look"])
        .status
        .success());

    let ask = home.run(&["ask", "-r", "look", "-n", "custom-run", "Uppercase skein"]);
    assert!(
        ask.status.success(),
        "ask failed: {}",
        String::from_utf8_lossy(&ask.stderr)
    );
    assert!(String::from_utf8_lossy(&ask.stdout).contains("Uppercased SKEIN."));

    let requests = seen.lock().unwrap();
    let tool_msg = requests[1]["messages"]
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["role"] == "tool")
        .expect("custom tool result");
    let payload: Value = serde_json::from_str(tool_msg["content"].as_str().unwrap()).unwrap();
    assert_eq!(payload["untrusted"], true);
    assert_eq!(payload["exit_code"], 0);
    assert_eq!(payload["output"].as_str().unwrap().trim(), "SKEIN");
}
