//! Helpers shared by integration tests. Nothing here talks to the network or spends money.

#![allow(dead_code)]

use serde_json::Value;
use skein::engine::{execute, CancelBoundary, CrashStep, RunAction, RunOptions, RunOutcome};
use skein::run::RunConfig;
use std::fs;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// Convert a role fixture written in the v0.5.0 format into the v0.6.0 preset format for tests
/// that are not about role migration. Roles that already use preset keys are returned unchanged.
pub fn preset_role(value: &Value) -> Value {
    let Some(object) = value.as_object() else {
        return value.clone();
    };
    let legacy = [
        "like",
        "routes",
        "preferred_model",
        "delegate_roles",
        "auto_delegate",
        "allow_project_roles",
        "view",
    ]
    .iter()
    .any(|k| object.contains_key(*k))
        || object
            .get("limits")
            .and_then(Value::as_object)
            .is_some_and(|l| {
                [
                    "max_requests",
                    "max_tool_calls",
                    "max_wall_seconds",
                    "max_subagent_requests",
                    "max_searches",
                    "max_subagent_concurrency",
                ]
                .iter()
                .any(|k| l.contains_key(*k))
            });
    if !legacy {
        return value.clone();
    }
    let mut out = serde_json::Map::new();
    for key in [
        "about",
        "system_prompt",
        "effort",
        "delegation",
        "clarify",
        "tool_guidance",
        "mcp",
        "tools",
        "web",
        "search",
        "stop",
    ] {
        if let Some(v) = object.get(key) {
            out.insert(key.into(), v.clone());
        }
    }
    let routes: Vec<String> = object
        .get("routes")
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(Value::as_str)
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default();
    let model = object
        .get("preferred_model")
        .and_then(Value::as_str)
        .map(str::to_string)
        .or_else(|| routes.first().cloned());
    if let Some(model) = &model {
        out.insert("model".into(), serde_json::json!(model));
    }
    let mut limits = serde_json::Map::new();
    let view = object.get("view");
    if view.is_none() || view.is_some_and(Value::is_null) {
        out.insert("files".into(), serde_json::json!("none"));
    } else if let Some(view) = view {
        let writes = view["write"].as_array().map(Vec::len).unwrap_or(0);
        out.insert(
            "files".into(),
            serde_json::json!(if writes > 0 { "edit" } else { "read" }),
        );
        let extra: Vec<String> = view["read"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .filter(|p| *p != ".")
            .map(str::to_string)
            .collect();
        if !extra.is_empty() {
            out.insert("also_read".into(), serde_json::json!(extra));
        }
        if let Some(t) = view["timeout_seconds"].as_u64() {
            limits.insert("command_seconds".into(), serde_json::json!(t));
        }
        if let Some(t) = view["max_output_bytes"].as_u64() {
            limits.insert("output_bytes".into(), serde_json::json!(t));
        }
    }
    if let Some(old_limits) = object.get("limits").and_then(Value::as_object) {
        for (old_key, new_key) in [
            ("max_requests", "requests"),
            ("max_tool_calls", "commands"),
            ("max_wall_seconds", "seconds"),
            ("max_subagent_requests", "subagent_requests"),
            ("max_searches", "searches"),
            ("max_subagent_concurrency", "concurrency"),
        ] {
            if let Some(v) = old_limits.get(old_key) {
                limits.insert(new_key.into(), v.clone());
            }
        }
    }
    if !limits.is_empty() {
        out.insert("limits".into(), Value::Object(limits));
    }
    if let Some(v) = object.get("subagents") {
        out.insert("subagents".into(), v.clone());
    } else if !routes.is_empty() {
        out.insert("subagents".into(), serde_json::json!(routes));
    }
    if let Some(prompts) = object.get("delegate_roles") {
        out.insert("prompts".into(), prompts.clone());
    }
    Value::Object(out)
}

/// A unique temporary directory. The caller removes it when the test ends.
pub fn temp_dir(prefix: &str) -> PathBuf {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    for _ in 0..100 {
        let sequence = NEXT.fetch_add(1, Ordering::SeqCst);
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = std::env::temp_dir().join(format!(
            "skein-{prefix}-{}-{sequence}-{nanos}",
            std::process::id()
        ));
        match fs::create_dir(&path) {
            Ok(()) => return path.canonicalize().unwrap(),
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(error) => panic!("create test directory: {error}"),
        }
    }
    panic!("could not create a unique test directory");
}

/// RAII temporary directory cleaned up on drop.
pub struct TempDir(pub PathBuf);

impl TempDir {
    pub fn new(prefix: &str) -> Self {
        Self(temp_dir(prefix))
    }

    pub fn path(&self) -> &Path {
        &self.0
    }

    pub fn join(&self, relative: &str) -> PathBuf {
        self.0.join(relative)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Serve a fixed sequence of JSON responses over HTTP/1.1 and record parsed request bodies.
pub fn serve_json(replies: Vec<Value>) -> (String, Arc<Mutex<Vec<Value>>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let seen = Arc::new(Mutex::new(Vec::new()));
    let seen_clone = Arc::clone(&seen);
    thread::spawn(move || {
        for reply in replies {
            let Ok((mut stream, _)) = listener.accept() else {
                break;
            };
            let _ = stream.set_read_timeout(Some(Duration::from_secs(10)));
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

/// Run the engine like the program does, with anchors next to the thread. A test that restores a
/// thread and deletes that directory simulates a different computer.
pub fn execute_run(
    cfg: &RunConfig,
    op_id: &str,
    action: RunAction,
    thread: Option<&Path>,
    crash: CrashStep,
    cancel: CancelBoundary,
) -> Result<RunOutcome, String> {
    let anchors = thread.map(|thread| thread.with_extension("anchors"));
    let extras = RunOptions {
        anchors: anchors.as_deref(),
        ..RunOptions::default()
    };
    execute(cfg, op_id, action, thread, crash, cancel, extras)
}
