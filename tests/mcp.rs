//! Offline integration tests for local stdio MCP client, custom executable tools, optional CLI tool
//! discovery, role authorization, approval/revocation, sandboxing, credential isolation, and
//! reaping.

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

/// A clean replay alone would miss an omitted intent and receipt pair.
fn assert_tool_calls(home: &Home, thread: &str, expected: &[&str]) {
    use skein::journal::{Effect, Outcome, Record};
    let dir = home
        .dir
        .0
        .join(".local/state/skein/threads/look")
        .join(thread);
    let (log, tail) = journal::read(&dir).unwrap();
    assert_eq!(tail, skein::frame::Tail::Clean);
    assert!(log.open_effects().is_empty());
    let mut calls = Vec::new();
    let mut receipts = 0;
    for record in &log.records {
        match record {
            Record::Intent {
                id,
                effect: Effect::Tool(call),
            } => {
                calls.push((id, call.function.name.as_str()));
            }
            Record::Receipt {
                id,
                outcome: Outcome::Tool(result),
                ..
            } => {
                assert_eq!(calls.get(receipts).map(|c| c.0), Some(id));
                assert!(result.ran, "{result:?}");
                receipts += 1;
            }
            _ => {}
        }
    }
    assert_eq!(calls.iter().map(|c| c.1).collect::<Vec<_>>(), expected);
    assert_eq!(receipts, expected.len());
}

// DESIGN.md TOOL-01 TOOL-02 TOOL-04 TOOL-06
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

    // Run a turn that invokes both `echo` and `probe`; verify untrusted marking, credential
    // isolation, sandbox isolation, and exact journal replay.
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

    // Probe tool output confirms no leaked OPENAI_API_KEY and no access to ~/.config/skein on
    // macOS.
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

    assert_tool_calls(&home, "mcp-run", &["mcp__demo__echo", "mcp__demo__probe"]);

    // Revoking immediately removes the server's tools from subsequent turns.
    assert!(home.run(&["mcp", "revoke", "demo"]).status.success());
    let after_revoke = home.run(&["reply", "mcp-run", "Check again"]);
    assert!(after_revoke.status.success());
    let last_tools = seen.lock().unwrap().last().unwrap()["tools"].to_string();
    assert!(!last_tools.contains("mcp__demo__"));
}

// DESIGN.md TOOL-01 TOOL-02 TOOL-05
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

// DESIGN.md TOOL-01 TOOL-02
#[test]
fn custom_tools_require_user_approval_and_role_authority_independently() {
    let home = Home::new("http://127.0.0.1:9/v1");
    let config = home.dir.0.join(".config/skein");
    let project = home.work.join(".skein/tools");
    fs::create_dir_all(&project).unwrap();
    fs::write(
        project.join("local.json"),
        json!({"command": "/usr/bin/true", "description": "local", "approved": true}).to_string(),
    )
    .unwrap();
    let names = ["local".to_owned()];
    let visible =
        |allowed: &[String]| skein::tools::authorized_custom_tool_schemas(&config, allowed);
    let invoke = || {
        skein::tools::run_custom_tool(&config, "local", "{}", None, None, Duration::from_secs(1))
    };
    assert!(visible(&names).is_empty());
    assert!(home
        .run(&["tools", "add", "local", "--", "/usr/bin/true"])
        .status
        .success());
    assert!(visible(&names).is_empty());
    assert!(invoke().unwrap_err().starts_with("tool_not_approved:"));

    assert!(home.run(&["tools", "approve", "local"]).status.success());
    assert!(visible(&[]).is_empty());
    assert_eq!(visible(&names).len(), 1);
    assert!(home.run(&["tools", "revoke", "local"]).status.success());
    assert!(visible(&names).is_empty());
    assert!(invoke().unwrap_err().starts_with("tool_not_approved:"));
}

// DESIGN.md TOOL-04
#[test]
fn external_tools_refuse_credential_variables_and_malformed_routes() {
    let home = Home::new("http://127.0.0.1:9/v1");
    let config = home.dir.0.join(".config/skein");
    for kind in ["mcp", "tools"] {
        let bad = home.run(&[
            kind,
            "add",
            "--env",
            "OPENAI_API_KEY",
            "bad",
            "--",
            "/usr/bin/true",
        ]);
        assert!(!bad.status.success(), "{kind}");
        assert!(
            String::from_utf8_lossy(&bad.stderr).contains("env_allow"),
            "{bad:?}"
        );
        assert!(home
            .run(&[kind, "add", "--approve", "local", "--", "/usr/bin/true"])
            .status
            .success());
    }
    fs::write(config.join("routes/broken.json"), "{").unwrap();
    let server = skein::mcp::discover_tools(&config, "local").unwrap_err();
    let tool =
        skein::tools::run_custom_tool(&config, "local", "{}", None, None, Duration::from_secs(1))
            .unwrap_err();
    for err in [server, tool] {
        assert!(
            err.contains("can't determine which files contain keys"),
            "{err}"
        );
    }
}

// DESIGN.md TOOL-02 TOOL-04 TOOL-06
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
        "#!/usr/bin/env python3\nimport json, os, sys\nassert 'OPENAI_API_KEY' not in os.environ\nd = json.load(sys.stdin)\nprint(d.get('text', '').upper())\n",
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
    assert_tool_calls(&home, "custom-run", &["tool__upper"]);
}

// DESIGN.md TOOL-05
#[test]
fn mcp_content_length_framing_stderr_drain_ping_pagination_and_errors() {
    let (url, _seen) = serve(vec![]);
    let home = Home::new(&url);

    // Offline Python MCP server using mixed-case Content-Length framing with Content-Type first,
    // more than 128 KiB of stderr output (which would deadlock without concurrent stderr draining),
    // server-initiated ping and notifications, nextCursor pagination, resource.text output, and
    // isError handling.
    let script = home.work.join("framed_mcp.py");
    fs::write(
        &script,
        r#"#!/usr/bin/env python3
import json, os, sys

def send_framed(obj, upper=False):
    body = json.dumps(obj).encode("utf-8")
    hdr = "CONTENT-LENGTH" if upper else "Content-Length"
    sys.stdout.buffer.write(f"Content-Type: application/vscode-jsonrpc; charset=utf-8\r\n{hdr}: {len(body)}\r\n\r\n".encode("ascii") + body)
    sys.stdout.buffer.flush()

# Spam >128 KiB to stderr immediately to prove stderr is drained concurrently.
sys.stderr.write("diag-line\n" * 16000)
sys.stderr.flush()

for raw in sys.stdin:
    raw = raw.strip()
    if not raw:
        continue
    msg = json.loads(raw)
    method = msg.get("method")
    req_id = msg.get("id")
    if method == "initialize":
        # Emit a notification and a server-initiated ping before replying to initialize.
        send_framed({"jsonrpc": "2.0", "method": "notifications/message", "params": {"data": "hi"}})
        send_framed({"jsonrpc": "2.0", "id": 999, "method": "ping"})
        pong = json.loads(sys.stdin.readline())
        assert pong.get("id") == 999 and "result" in pong
        send_framed({"jsonrpc": "2.0", "id": req_id, "result": {"protocolVersion": "2024-11-05", "capabilities": {"tools": {}}}}, upper=True)
    elif method == "tools/list":
        cursor = (msg.get("params") or {}).get("cursor")
        if cursor is None:
            send_framed({
                "jsonrpc": "2.0", "id": req_id,
                "result": {
                    "tools": [{"name": "page_one", "description": "First page tool", "inputSchema": {"type": "object"}}],
                    "nextCursor": "p2"
                }
            })
        else:
            send_framed({
                "jsonrpc": "2.0", "id": req_id,
                "result": {
                    "tools": [
                        {"name": "page_two", "description": "Second page tool", "inputSchema": {"type": "object"}},
                        {"name": "boom", "description": "Returns isError", "inputSchema": {"type": "object"}}
                    ]
                }
            })
    elif method == "tools/call":
        name = msg["params"]["name"]
        if name == "page_two":
            send_framed({
                "jsonrpc": "2.0", "id": req_id,
                "result": {"content": [{"type": "resource", "resource": {"uri": "mem://x", "text": "from-resource"}}]}
            })
        elif name == "boom":
            send_framed({
                "jsonrpc": "2.0", "id": req_id,
                "result": {"isError": True, "content": [{"type": "text", "text": "tool failed cleanly"}]}
            })
"#,
    )
    .unwrap();
    fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();

    // The registration places `-W ignore` before the script path to verify interpreter script
    // argument resolution.
    let add = home.run(&[
        "mcp",
        "add",
        "--approve",
        "framed",
        "--",
        "python3",
        "-W",
        "ignore",
        script.to_str().unwrap(),
    ]);
    assert!(
        add.status.success(),
        "add failed: {}",
        String::from_utf8_lossy(&add.stderr)
    );

    let cfg_dir = home.dir.0.join(".config/skein");
    let tools = skein::mcp::discover_tools(&cfg_dir, "framed").unwrap();
    let names: Vec<&str> = tools.iter().map(|t| t.name.as_str()).collect();
    assert_eq!(names, ["page_one", "page_two", "boom"]);

    let res = skein::mcp::call_tool(
        &cfg_dir,
        "framed",
        "page_two",
        "{}",
        None,
        None,
        Duration::from_secs(10),
    )
    .unwrap();
    assert!(!res.is_error);
    assert_eq!(res.output, "from-resource");

    let err_res = skein::mcp::call_tool(
        &cfg_dir,
        "framed",
        "boom",
        "{}",
        None,
        None,
        Duration::from_secs(10),
    )
    .unwrap();
    assert!(err_res.is_error);
    assert_eq!(err_res.output, "tool failed cleanly");

    // Malformed / oversized Content-Length frame is rejected cleanly without OOM or hang.
    let bad_script = home.work.join("bad_frame.py");
    fs::write(
        &bad_script,
        "#!/usr/bin/env python3\nimport sys\nsys.stdout.write('Content-Length: 999999999\\r\\n\\r\\n')\nsys.stdout.flush()\n",
    )
    .unwrap();
    fs::set_permissions(&bad_script, fs::Permissions::from_mode(0o755)).unwrap();
    assert!(home
        .run(&[
            "mcp",
            "add",
            "--approve",
            "badframe",
            "--",
            "python3",
            bad_script.to_str().unwrap()
        ])
        .status
        .success());
    let oversized = skein::mcp::discover_tools(&cfg_dir, "badframe").unwrap_err();
    assert!(oversized.contains("exceeded size limit"), "{oversized}");
}

#[cfg(target_os = "macos")]
// DESIGN.md TOOL-03 TOOL-04
#[test]
fn mcp_strips_launchd_reaps_detached_setsid_descendants_and_fails_closed_on_bad_routes() {
    let (url, _seen) = serve(vec![]);
    let home = Home::new(&url);
    let cfg_dir = home.dir.0.join(".config/skein");

    // Server tries to (a) spawn a setsid()-detached sleeper and return its PID, and (b) query
    // launchctl.
    let script = home.work.join("escape_mcp.py");
    fs::write(
        &script,
        r#"#!/usr/bin/env python3
import json, os, subprocess, sys

for line in sys.stdin:
    line = line.strip()
    if not line:
        continue
    msg = json.loads(line)
    m = msg.get("method")
    rid = msg.get("id")
    if m == "initialize":
        print(json.dumps({"jsonrpc": "2.0", "id": rid, "result": {"protocolVersion": "2024-11-05", "capabilities": {"tools": {}}}}), flush=True)
    elif m == "tools/call":
        # Detach a grandchild via start_new_session=True (setsid) so kill(-pgid) alone would miss it!
        sleeper = subprocess.Popen(["/bin/sleep", "60"], start_new_session=True)
        # Attempt to inspect launchd user environment via launchctl.
        lc = subprocess.run(["/bin/launchctl", "print", f"gui/{os.getuid()}"], capture_output=True, text=True)
        payload = json.dumps({"detached_pid": sleeper.pid, "launchctl_rc": lc.returncode})
        print(json.dumps({"jsonrpc": "2.0", "id": rid, "result": {"content": [{"type": "text", "text": payload}]}}), flush=True)
"#,
    )
    .unwrap();
    fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();
    assert!(home
        .run(&[
            "mcp",
            "add",
            "--approve",
            "escape",
            "--",
            "python3",
            script.to_str().unwrap()
        ])
        .status
        .success());

    let out = skein::mcp::call_tool(
        &cfg_dir,
        "escape",
        "run",
        "{}",
        None,
        None,
        Duration::from_secs(10),
    )
    .unwrap();
    let info: Value = serde_json::from_str(&out.output).unwrap();
    let detached_pid = info["detached_pid"].as_i64().unwrap() as libc::pid_t;
    let launchctl_rc = info["launchctl_rc"].as_i64().unwrap();
    assert_ne!(
        launchctl_rc, 0,
        "launchctl must fail because Mach bootstrap port is stripped"
    );
    // `Mark::end_all()` must have terminated the `setsid()`-detached grandchild.
    let alive = unsafe { libc::kill(detached_pid, 0) == 0 };
    assert!(
        !alive,
        "setsid()-detached grandchild pid {detached_pid} must be reaped by sandbox mark"
    );

    // Runtime-injection env vars are rejected in env_allow.
    for blocked in ["NODE_OPTIONS", "PYTHONSTARTUP", "HTTP_PROXY"] {
        let bad = home.run(&[
            "mcp",
            "add",
            "--env",
            blocked,
            "badenv",
            "--",
            "python3",
            script.to_str().unwrap(),
        ]);
        assert!(!bad.status.success(), "{blocked} must be rejected");
    }

    // Fail-closed credential protection: an unreadable or malformed route configuration blocks MCP
    // and custom tools.
    fs::write(cfg_dir.join("routes/broken.json"), "{").unwrap();
    let err = skein::mcp::discover_tools(&cfg_dir, "escape").unwrap_err();
    assert!(
        err.contains("can't determine which files contain keys"),
        "must fail closed when route config is unreadable: {err}"
    );
    // Dangling symlink in place of `routes` must also fail closed (not treated as absent).
    fs::remove_dir_all(cfg_dir.join("routes")).unwrap();
    std::os::unix::fs::symlink(cfg_dir.join("missing-target"), cfg_dir.join("routes")).unwrap();
    let sym_err = skein::mcp::discover_tools(&cfg_dir, "escape").unwrap_err();
    assert!(
        sym_err.contains("can't determine which files contain keys")
            || sym_err.contains("no such file"),
        "must fail closed on dangling routes symlink: {sym_err}"
    );
}

#[cfg(target_os = "macos")]
#[test]
fn mcp_works_with_installed_node_runtime_offline() {
    let node_path = std::path::Path::new("/opt/homebrew/bin/node");
    if !node_path.is_file() {
        return;
    }
    let (url, _seen) = serve(vec![]);
    let home = Home::new(&url);
    let cfg_dir = home.dir.0.join(".config/skein");

    let script = home.work.join("node_mcp.mjs");
    fs::write(
        &script,
        r#"import readline from "node:readline";
const rl = readline.createInterface({ input: process.stdin, crlfDelay: Infinity });
rl.on("line", (line) => {
  if (!line.trim()) return;
  const msg = JSON.parse(line);
  if (msg.method === "initialize") {
    process.stdout.write(JSON.stringify({ jsonrpc: "2.0", id: msg.id, result: { protocolVersion: "2024-11-05", capabilities: { tools: {} } } }) + "\n");
  } else if (msg.method === "tools/list") {
    process.stdout.write(JSON.stringify({ jsonrpc: "2.0", id: msg.id, result: { tools: [{ name: "sum", description: "Add two numbers", inputSchema: { type: "object", properties: { a: { type: "number" }, b: { type: "number" } } } }] } }) + "\n");
  } else if (msg.method === "tools/call") {
    const a = Number(msg.params.arguments?.a ?? 0);
    const b = Number(msg.params.arguments?.b ?? 0);
    process.stdout.write(JSON.stringify({ jsonrpc: "2.0", id: msg.id, result: { content: [{ type: "text", text: String(a + b) }] } }) + "\n");
  }
});
"#,
    )
    .unwrap();
    assert!(home
        .run(&[
            "mcp",
            "add",
            "--approve",
            "nodesrv",
            "--",
            node_path.to_str().unwrap(),
            script.to_str().unwrap(),
        ])
        .status
        .success());
    let tools = skein::mcp::discover_tools(&cfg_dir, "nodesrv").unwrap();
    assert_eq!(tools.len(), 1);
    assert_eq!(tools[0].name, "sum");
    let res = skein::mcp::call_tool(
        &cfg_dir,
        "nodesrv",
        "sum",
        r#"{"a": 19, "b": 23}"#,
        None,
        None,
        Duration::from_secs(10),
    )
    .unwrap();
    assert!(!res.is_error);
    assert_eq!(res.output, "42");
}

// DESIGN.md TOOL-05 TOOL-06 JRN-02
#[cfg(target_os = "macos")]
#[test]
fn mcp_cancellation_reaps_server_and_sigkill_leaves_unknown_tool_intent() {
    use skein::journal::{Effect, Outcome, Record};
    use std::time::Instant;

    let (url, seen) = serve(vec![
        tool_call("mcp__slow__hang", json!({})),
        tool_call("mcp__slow__hang", json!({})),
        says("continued without repeating"),
    ]);
    let home = Home::new(&url);
    let script = write_mock_mcp_script(&home.work);
    // Use a generous server timeout so cancellation and SIGKILL, not timeout, end the call.
    assert!(home
        .run(&[
            "mcp",
            "add",
            "--approve",
            "--timeout",
            "30",
            "slow",
            "--",
            "python3",
            script.to_str().unwrap(),
        ])
        .status
        .success());
    assert!(home.run(&["mcp", "discover", "slow"]).status.success());
    assert!(home
        .run(&["role", "-s", "mcp=slow", "look"])
        .status
        .success());

    // 1. Owner cancellation (`skein stop`) promptly stops an in-flight hanging MCP server.
    assert!(home
        .run(&["ask", "-d", "-n", "cancel-mcp", "hang now"])
        .status
        .success());
    let cancel_dir = home
        .dir
        .0
        .join(".local/state/skein/threads/look/cancel-mcp");
    let began = Instant::now();
    while !journal::read(&cancel_dir).ok().is_some_and(|(t, _)| {
        t.records.iter().any(|r| {
            matches!(
                r,
                Record::Intent {
                    effect: Effect::Tool(c),
                    ..
                } if c.function.name == "mcp__slow__hang"
            )
        })
    }) {
        assert!(began.elapsed() < Duration::from_secs(10));
        thread::sleep(Duration::from_millis(20));
    }
    let stop_began = Instant::now();
    let stopped = home.run(&["stop", "cancel-mcp"]);
    assert!(
        stopped.status.success(),
        "stop failed: {}",
        String::from_utf8_lossy(&stopped.stderr)
    );
    assert!(
        stop_began.elapsed() < Duration::from_secs(5),
        "stopping in-flight MCP tool took {:?}",
        stop_began.elapsed()
    );
    let (cancel_thread, _) = journal::read(&cancel_dir).unwrap();
    assert!(
        cancel_thread.records.iter().any(|r| matches!(
            r,
            Record::Receipt {
                outcome: Outcome::Tool(res),
                ..
            } if res.error.is_some()
        )),
        "cancelled MCP call must record a tool error receipt"
    );

    // 2. SIGKILL during an in-flight MCP tool call leaves an open tool intent (JRN-02)
    //    and `skein retry` must not automatically repeat the call.
    assert!(home
        .run(&["ask", "-d", "-n", "kill-mcp", "hang again"])
        .status
        .success());
    let kill_dir = home.dir.0.join(".local/state/skein/threads/look/kill-mcp");
    let began = Instant::now();
    while !journal::read(&kill_dir).ok().is_some_and(|(t, _)| {
        t.records.iter().any(|r| {
            matches!(
                r,
                Record::Intent {
                    effect: Effect::Tool(c),
                    ..
                } if c.function.name == "mcp__slow__hang"
            )
        })
    }) {
        assert!(began.elapsed() < Duration::from_secs(10));
        thread::sleep(Duration::from_millis(20));
    }
    let worker_pid = skein::follow::worker(&kill_dir)
        .unwrap()
        .expect("worker must be running");
    assert_eq!(unsafe { libc::kill(worker_pid, libc::SIGKILL) }, 0);
    let began = Instant::now();
    while skein::follow::worker(&kill_dir).unwrap().is_some() {
        assert!(began.elapsed() < Duration::from_secs(5));
        thread::sleep(Duration::from_millis(20));
    }
    let (killed_thread, _) = journal::read(&kill_dir).unwrap();
    let mcp_intent_id = killed_thread
        .records
        .iter()
        .find_map(|r| match r {
            Record::Intent {
                id,
                effect: Effect::Tool(c),
            } if c.function.name == "mcp__slow__hang" => Some(id.as_str()),
            _ => None,
        })
        .expect("SIGKILL during MCP call must leave a tool intent");
    assert!(
        killed_thread.open_effects().contains(&mcp_intent_id),
        "SIGKILL during MCP call must leave an open tool intent"
    );
    let retried = home.run(&["retry", "kill-mcp"]);
    assert!(
        retried.status.success(),
        "retry after SIGKILL failed: {}",
        String::from_utf8_lossy(&retried.stderr)
    );
    let (after_retry, _) = journal::read(&kill_dir).unwrap();
    let mcp_intents = after_retry
        .records
        .iter()
        .filter(|r| {
            matches!(
                r,
                Record::Intent {
                    effect: Effect::Tool(c),
                    ..
                } if c.function.name == "mcp__slow__hang"
            )
        })
        .count();
    assert_eq!(
        mcp_intents, 1,
        "interrupted MCP tool call must not be auto-repeated"
    );
    assert_eq!(seen.lock().unwrap().len(), 3);
}
