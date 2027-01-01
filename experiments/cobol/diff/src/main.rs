use serde_json::json;
use skein::journal::{self, Effect, Journal, Outcome, Record, Speaker, ToolResult};
use skein::money::BillingOutcome;
use skein::provider::{ModelReply, ReplyStatus};
use skein::subagents::{self, SubagentJob};
use skein::config::SkeinConfig;
use skein::run::RunConfig;
use skein::sandbox::{End, View};
use std::time::Duration;
use std::io::{Read, Write};
use std::path::Path;


fn worker(job: &SubagentJob) {
    let dir = job.lead.join("helpers").join(&job.name);
    let existed = dir.join("journal.hlog").exists();
    let task = job.task.as_str();
    if task.starts_with("NOJOURNAL") { return; }
    if task.starts_with("STDERR_JSON ") {
        let msg = task.strip_prefix("STDERR_JSON ").unwrap();
        let line = json!({"error": msg}).to_string();
        eprintln!("{}", line);
        let _ = std::fs::create_dir_all(dir.parent().unwrap());
        let _ = std::fs::write(job.lead.join("helpers").join(format!("{}.stderr", job.name)), line);
        return;
    }
    if task.starts_with("STDERR_TEXT ") {
        let msg = task.strip_prefix("STDERR_TEXT ").unwrap();
        eprintln!("{}", msg);
        let _ = std::fs::create_dir_all(dir.parent().unwrap());
        let _ = std::fs::write(job.lead.join("helpers").join(format!("{}.stderr", job.name)), msg);
        return;
    }
    let mut j = Journal::open_for(&dir, Some(&job.role)).unwrap();
    let mid = format!("m{}", j.thread().records.len());
    let plan = task.starts_with("PLAN ");
    if !existed {
        let billing = if plan { "subscription" } else { "local" };
        let terms: skein::terms::Terms = serde_json::from_value(json!({
            "folder": "/tmp/work",
            "reads": ["/tmp/work"],
            "route": {
                "name": "local",
                "base_url": "http://127.0.0.1:9/v1",
                "model": "mock",
                "billing": billing,
                "effort": "high"
            }
        })).unwrap();
        j.append(Record::Terms(terms)).unwrap();
    }
    if task.starts_with("FAILED") || task.starts_with("STOPPED") || task.starts_with("NOTSENT") || task.starts_with("OPEN") || task.starts_with("TOOL") {
        j.append(Record::Say {
            text: task.to_string(),
            by: Some(Speaker::Lead),
            piped: None,
            pictures: vec![],
            note: None,
            with: vec![],
            offers: vec![],
            after: None,
        }).unwrap();
    }
    let intent = |id: &str| Record::Intent {
        id: id.into(),
        effect: Effect::Model(serde_json::from_value(json!({
            "base_url": "http://127.0.0.1:9/v1",
            "system": null,
            "params": {"model": "mock"},
            "request_sha256": "abc",
            "reserved": 0
        })).unwrap()),
    };
    let receipt = |id: &str, status: ReplyStatus, text: &str, billing: BillingOutcome, tool_calls: Vec<skein::provider::ToolCall>, error: Option<String>| Record::Receipt {
        id: id.into(),
        duration_ms: 1,
        outcome: Outcome::Model(Box::new(ModelReply {
            status,
            http_status: Some(200),
            response_provider: None,
            response_model: None,
            response_effort: None,
            response_tier: None,
            response_id: None,
            prompt_tokens: Some(1),
            cached_tokens: None,
            cache_write_tokens: None,
            completion_tokens: Some(1),
            reasoning_tokens: None,
            billing,
            text: text.into(),
            tool_calls,
            items: vec![],
            request_id: None,
            again_in: None,
            raw: "{}".into(),
            error,
        })),
    };
    let settled = |p: i128| BillingOutcome::Settled { cost_picos: skein::money::PicoUsd::from_picos(p).unwrap() };
    if task.starts_with("HANG") || task.starts_with("STUBBORN") {
        if task.starts_with("STUBBORN") {
            unsafe { libc::signal(libc::SIGTERM, libc::SIG_IGN); }
        }
        j.append(Record::Say { text: task.to_string(), by: Some(Speaker::Lead), piped: None, pictures: vec![], note: None, with: vec![], offers: vec![], after: None }).unwrap();
        j.append(intent(&mid)).unwrap();
        drop(j);
        std::thread::sleep(std::time::Duration::from_secs(60));
        return;
    }
    if task.starts_with("SLEEP ") {
        let ms: u64 = task.split_whitespace().nth(1).and_then(|s| s.parse().ok()).unwrap_or(100);
        std::thread::sleep(std::time::Duration::from_millis(ms));
        j.append(Record::Say { text: task.to_string(), by: Some(Speaker::Lead), piped: None, pictures: vec![], note: None, with: vec![], offers: vec![], after: None }).unwrap();
        j.append(intent(&mid)).unwrap();
        j.append(receipt(&mid, ReplyStatus::Completed, "slept", settled(1_000_000_000), vec![], None)).unwrap();
        drop(j);
        return;
    }
    if task.starts_with("MEET ") {
        let n: usize = task.split_whitespace().nth(1).and_then(|s| s.parse().ok()).unwrap_or(2);
        let key = task.split_whitespace().nth(2).unwrap_or("all");
        let prefix = format!(".meet-{}-", key);
        let helpers = job.lead.join("helpers");
        let _ = std::fs::create_dir_all(&helpers);
        let mine = helpers.join(format!("{}{}", prefix, job.name));
        let _ = std::fs::write(&mine, "1");
        let began = std::time::Instant::now();
        let mut met = false;
        while began.elapsed() < std::time::Duration::from_millis(1500) {
            let count = std::fs::read_dir(&helpers).map(|rd| rd.flatten().filter(|e| e.file_name().to_string_lossy().starts_with(&prefix)).count()).unwrap_or(0);
            if count >= n { met = true; break; }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        if met { std::thread::sleep(std::time::Duration::from_millis(150)); }
        let _ = std::fs::remove_file(&mine);
        j.append(Record::Say { text: task.to_string(), by: Some(Speaker::Lead), piped: None, pictures: vec![], note: None, with: vec![], offers: vec![], after: None }).unwrap();
        j.append(intent(&mid)).unwrap();
        j.append(receipt(&mid, ReplyStatus::Completed, if met { "met" } else { "alone" }, settled(1_000_000_000), vec![], None)).unwrap();
        drop(j);
        return;
    }
    if task.starts_with("FLOOD") {
        let blob = "x".repeat(200_000);
        let _ = std::io::stdout().write_all(blob.as_bytes());
        let _ = std::io::stderr().write_all(blob.as_bytes());
        j.append(Record::Say { text: task.to_string(), by: Some(Speaker::Lead), piped: None, pictures: vec![], note: None, with: vec![], offers: vec![], after: None }).unwrap();
        j.append(intent(&mid)).unwrap();
        j.append(receipt(&mid, ReplyStatus::Completed, "flooded", settled(1_000_000_000), vec![], None)).unwrap();
        drop(j);
        return;
    }
    if task.starts_with("ANSWER ") || task.starts_with("PLAN ") || task.starts_with("CONTINUE ") {
        let text = task.splitn(2, ' ').nth(1).unwrap_or("done");
        j.append(Record::Say {
            text: task.to_string(),
            by: Some(Speaker::Lead),
            piped: None,
            pictures: vec![],
            note: None,
            with: vec![],
            offers: vec![],
            after: None,
        }).unwrap();
        j.append(intent(&mid)).unwrap();
        let billing = if task.starts_with("PLAN ") { BillingOutcome::NotMetered } else { settled(1_000_000_000) };
        j.append(receipt(&mid, ReplyStatus::Completed, text, billing, vec![], None)).unwrap();
    } else if task.starts_with("ANSWER_FREE ") {
        let text = task.splitn(2, ' ').nth(1).unwrap_or("done");
        j.append(Record::Say { text: task.to_string(), by: Some(Speaker::Lead), piped: None, pictures: vec![], note: None, with: vec![], offers: vec![], after: None }).unwrap();
        j.append(intent(&mid)).unwrap();
        j.append(receipt(&mid, ReplyStatus::Completed, text, BillingOutcome::VerifiedZero { reason: "local".into() }, vec![], None)).unwrap();
    } else if task.starts_with("UNKNOWN ") {
        let text = task.splitn(2, ' ').nth(1).unwrap_or("done");
        j.append(Record::Say { text: task.to_string(), by: Some(Speaker::Lead), piped: None, pictures: vec![], note: None, with: vec![], offers: vec![], after: None }).unwrap();
        j.append(intent(&mid)).unwrap();
        j.append(receipt(&mid, ReplyStatus::Completed, text, BillingOutcome::Unknown { reason: "missing".into(), reported_cost_picos: None }, vec![], None)).unwrap();
    } else if task.starts_with("FAILED") {
        j.append(intent(&mid)).unwrap();
        j.append(receipt(&mid, ReplyStatus::Failed, "", BillingOutcome::Unknown { reason: "missing".into(), reported_cost_picos: None }, vec![], Some("provider_error: boom".into()))).unwrap();
    } else if task.starts_with("STOPPED") {
        j.append(intent(&mid)).unwrap();
        j.append(Record::End { why: skein::journal::Why::Stopped, detail: "stopped_by_owner: you stopped it".into() }).unwrap();
    } else if task.starts_with("NOTSENT") {
        j.append(intent(&mid)).unwrap();
        j.append(receipt(&mid, ReplyStatus::NotSent, "", BillingOutcome::VerifiedZero { reason: "not_sent".into() }, vec![], Some("stopped_by_owner: you stopped it before anything was sent".into()))).unwrap();
    } else if task.starts_with("OPEN") {
        j.append(intent(&mid)).unwrap();
    } else if task.starts_with("TOOL") {
        let call: skein::provider::ToolCall = serde_json::from_value(json!({
            "id": "call1", "type": "function",
            "function": {"name": "exec", "arguments": "{\"command\":\"true\"}"}
        })).unwrap();
        j.append(intent(&mid)).unwrap();
        j.append(receipt(&mid, ReplyStatus::Completed, "", settled(2_000_000_000), vec![call], None)).unwrap();
        j.append(Record::Intent {
            id: "t1".into(),
            effect: Effect::Tool(serde_json::from_value(json!({
                "id":"call1","type":"function",
                "function":{"name":"exec","arguments":"{\"command\":\"true\"}"}
            })).unwrap()),
        }).unwrap();
        j.append(Record::Receipt {
            id: "t1".into(),
            duration_ms: 1,
            outcome: Outcome::Tool(ToolResult { ran: true, error: None, content: "{}".into(), used: None }),
        }).unwrap();
    } else if task.starts_with("LONG") {
        let text = "é".repeat(20_000);
        j.append(Record::Say { text: task.to_string(), by: Some(Speaker::Lead), piped: None, pictures: vec![], note: None, with: vec![], offers: vec![], after: None }).unwrap();
        j.append(intent(&mid)).unwrap();
        j.append(receipt(&mid, ReplyStatus::Completed, &text, settled(1_000_000_000), vec![], None)).unwrap();
    } else {
        j.append(Record::Say { text: task.to_string(), by: Some(Speaker::Lead), piped: None, pictures: vec![], note: None, with: vec![], offers: vec![], after: None }).unwrap();
        j.append(intent(&mid)).unwrap();
        j.append(receipt(&mid, ReplyStatus::Completed, &format!("Got {}", task), settled(1_000_000_000), vec![], None)).unwrap();
    }
    drop(j);
}

fn open_view(path: &str, cred: Option<&str>) -> Result<View, String> {
    let raw = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    let wrapped = format!(
        "{{\"route\":{{\"base_url\":\"http://127.0.0.1:9/v1\",\"model\":\"mock\",\"billing\":\"local\"}},\"view\":{}}}",
        raw
    );
    let cfg = SkeinConfig::parse_strict_json(&wrapped)?;
    let vs = RunConfig::from(cfg).view.ok_or_else(|| "missing view".to_string())?;
    View::open(&vs, cred)
}

fn parse_exec_args(raw: &str) -> Result<String, String> {
    skein::config::validate_no_duplicate_json_keys(raw)?;
    let value: serde_json::Value = serde_json::from_str(raw).map_err(|e| e.to_string())?;
    let obj = value
        .as_object()
        .ok_or_else(|| "invalid type: expected an object".to_string())?;
    if let Some((key, _)) = obj.iter().find(|(k, _)| k.as_str() != "command") {
        return Err(format!("unknown field `{key}`, expected `command`"));
    }
    match obj.get("command") {
        None => Err("missing field `command`".to_string()),
        Some(serde_json::Value::String(s)) => Ok(s.clone()),
        Some(_) => Err("invalid type: expected a string".to_string()),
    }
}

fn run_exec_like(view: &View, raw_args: &str, limit_ms: u64) -> (ToolResult, Option<String>) {
    let refuse = |ran: bool, error: String| {
        (
            ToolResult {
                ran,
                content: json!({"error": error}).to_string(),
                error: Some(error),
                used: None,
            },
            None,
        )
    };
    let command = match parse_exec_args(raw_args) {
        Ok(command) => command,
        Err(e) => {
            return refuse(
                false,
                format!("invalid_tool_arguments: expected {{\"command\":\"...\"}}: {e}"),
            )
        }
    };
    let done = match view.run(&command, Duration::from_millis(limit_ms), || false) {
        Ok(done) => done,
        Err(e) if e.starts_with("sandbox_unavailable:") => return refuse(false, e),
        Err(e) => return refuse(true, format!("exec_failed: {e}")),
    };
    let mut content = json!({"output": done.output.text()});
    if done.output.omitted() > 0 {
        content["omitted_bytes"] = json!(done.output.omitted());
    }
    let error = match done.end {
        End::Exited(code) => {
            content["exit_code"] = json!(code);
            None
        }
        End::Signalled(signal) => Some(format!("killed_by_signal: ended by signal {signal}")),
        End::TimedOut => Some("timed_out: command exceeded its time limit".to_string()),
        End::Cancelled => Some("stopped_by_owner: you stopped it".to_string()),
    };
    let error = match (error, done.left) {
        (e, None) => e,
        (e, Some(left)) => Some(format!(
            "{}still_running: {left}",
            e.map_or(String::new(), |e| format!("{e}; "))
        )),
    };
    if let Some(e) = &error {
        content["error"] = json!(e);
    }
    let moved = done
        .kept
        .map(|at| format!("a command moved protected files away. They are in {at}"));
    (
        ToolResult {
            ran: true,
            error,
            content: content.to_string(),
            used: done.used,
        },
        moved,
    )
}

fn rp_path_covered(candidate: &str, dir: &str) -> bool {
    if candidate == dir {
        return true;
    }
    if dir == "/" {
        return candidate.starts_with('/');
    }
    candidate.len() > dir.len()
        && candidate.starts_with(dir)
        && candidate.as_bytes()[dir.len()] == b'/'
}

fn rp_resolve_view(
    view: &skein::config::ViewConfig,
    here: &Path,
) -> Result<(Vec<String>, Vec<String>, u64, usize), String> {
    let mut reads = Vec::new();
    for raw in &view.read {
        if raw == "." {
            let real = std::fs::canonicalize(here)
                .map_err(|e| format!("directory {:?}: {}", here, e))?;
            reads.push(real.to_string_lossy().into_owned());
        } else {
            if !raw.starts_with('/') {
                return Err("view.read must contain at least one absolute path".into());
            }
            let real = std::fs::canonicalize(raw)
                .map_err(|e| format!("view directory {:?}: {}", raw, e))?;
            if !real.is_dir() {
                return Err(format!("view directory {:?} is not a directory", raw));
            }
            reads.push(real.to_string_lossy().into_owned());
        }
    }
    if reads.is_empty() {
        return Err("view.read must contain at least one absolute path".into());
    }
    let mut writes = Vec::new();
    for raw in &view.write {
        let real_str = if raw == "." {
            let real = std::fs::canonicalize(here)
                .map_err(|e| format!("directory {:?}: {}", here, e))?;
            real.to_string_lossy().into_owned()
        } else {
            if !raw.starts_with('/') {
                return Err(format!(
                    "view.write contains {:?}, which is not inside a directory listed in view.read",
                    raw
                ));
            }
            let real = std::fs::canonicalize(raw)
                .map_err(|e| format!("view directory {:?}: {}", raw, e))?;
            if !real.is_dir() {
                return Err(format!("view directory {:?} is not a directory", raw));
            }
            real.to_string_lossy().into_owned()
        };
        if !reads.iter().any(|r| rp_path_covered(&real_str, r)) {
            return Err(format!(
                "view.write contains {:?}, which is not inside a directory listed in view.read",
                raw
            ));
        }
        writes.push(real_str);
    }
    if !(1..=600).contains(&view.timeout_seconds) {
        return Err(format!(
            "view.timeout_seconds out of bounds (1..=600): {}",
            view.timeout_seconds
        ));
    }
    if !(256..=262_144).contains(&view.max_output_bytes) {
        return Err(format!(
            "view.max_output_bytes out of bounds (256..=262144): {}",
            view.max_output_bytes
        ));
    }
    Ok((reads, writes, view.timeout_seconds, view.max_output_bytes))
}

fn rp_try(
    spec: &serde_json::Value,
) -> Result<(serde_json::Value, Option<String>, u32, u32, u64), String> {
    let config = std::path::PathBuf::from(
        spec.get("config").and_then(|v| v.as_str()).unwrap_or(""),
    );
    let here = std::path::PathBuf::from(
        spec.get("here").and_then(|v| v.as_str()).unwrap_or(""),
    );
    let role_name = spec
        .get("role")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let lead_input = spec
        .get("lead_role")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    let lead_name = if lead_input.is_empty() {
        role_name.clone()
    } else {
        lead_input.to_string()
    };
    let same = role_name == lead_name;
    let route_name = spec
        .get("route_name")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let billing = spec
        .get("billing")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let by_user = spec
        .get("by_user")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    let route_explicit = spec
        .get("route_explicit")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    let changes = spec
        .get("changes")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    let requests = spec
        .get("requests")
        .and_then(|v| v.as_u64())
        .unwrap_or(0) as u32;
    let tool_calls_job = spec
        .get("tool_calls")
        .and_then(|v| v.as_u64())
        .map(|v| v as u32);
    let seconds = spec
        .get("seconds")
        .and_then(|v| v.as_u64())
        .unwrap_or(0);
    let job_system = spec
        .get("system")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string());
    let lead = skein::role::open(&config, &lead_name, &here)?;
    let spec_owned = if same {
        None
    } else {
        Some(skein::role::open(&config, &role_name, &here)?)
    };
    let spec_role = spec_owned.as_ref().unwrap_or(&lead);
    if !same {
        if !by_user {
            if !lead.auto_delegate {
                return Err(
                    "role_selection_disabled: automatic specialist role selection is disabled for this role"
                        .into(),
                );
            }
            if !lead.delegate_roles.iter().any(|r| r == &role_name) {
                return Err(format!(
                    "role_not_allowed: role {:?} is not allowed for delegation by role {:?}",
                    role_name, lead_name
                ));
            }
        }
        if spec_role.from == skein::role::From::Project
            && !skein::role::is_project_role_opted_in(
                &lead.allow_project_roles,
                &role_name,
                &here,
            )
        {
            return Err(format!(
                "project_role_not_opted_in: project role {:?} requires explicit user opt-in in allow_project_roles",
                role_name
            ));
        }
    }
    if !same && !spec_role.routes.iter().any(|r| r == &route_name) {
        return Err(format!(
            "route {:?} is not authorized by role {:?}",
            route_name, role_name
        ));
    }
    if !lead.routes.iter().any(|r| r == &route_name) {
        return Err(format!(
            "route {:?} is not authorized by lead role {:?}",
            route_name, lead_name
        ));
    }
    if !route_explicit {
        let allowed = match lead.parts().3 {
            Some(list) => list.iter().any(|r| r == &route_name),
            None => {
                billing == "local" || lead.default_route() == Some(route_name.as_str())
            }
        };
        if !allowed {
            return Err(format!(
                "route {:?} is not authorized for subagents by lead role {:?}",
                route_name, lead_name
            ));
        }
    }
    let (role_view, role_limits, _, _) = spec_role.parts();
    let (lead_view, lead_limits, _, _) = lead.parts();
    let view_json = match role_view {
        None => {
            if changes {
                if !same {
                    return Err(
                        "specialist role shares no writable directories with the lead".into(),
                    );
                }
                return Err(
                    "view.write is empty: changes require at least one writable directory".into(),
                );
            }
            serde_json::Value::Null
        }
        Some(rv) => {
            let (r_reads, r_writes, r_timeout, r_maxout) = rp_resolve_view(rv, &here)?;
            if changes && r_writes.is_empty() {
                if !same {
                    return Err(
                        "specialist role shares no writable directories with the lead".into(),
                    );
                }
                return Err(
                    "view.write is empty: changes require at least one writable directory".into(),
                );
            }
            if same {
                let writes = if changes { r_writes.clone() } else { Vec::new() };
                json!({
                    "read": r_reads,
                    "write": writes,
                    "timeout_seconds": r_timeout,
                    "max_output_bytes": r_maxout,
                })
            } else {
                let (l_reads, l_writes, l_timeout, l_maxout) = match lead_view {
                    Some(lv) => {
                        let (lr, lw, lt, lm) = rp_resolve_view(lv, &here)?;
                        (lr, lw, Some(lt), Some(lm))
                    }
                    None => (Vec::new(), Vec::new(), None, None),
                };
                let reads = skein::role::intersect_canonical_paths(&l_reads, &r_reads);
                if reads.is_empty() {
                    return Err(
                        "specialist role shares no readable directories with the lead".into(),
                    );
                }
                let writes = if changes {
                    let w = skein::role::intersect_canonical_paths(&l_writes, &r_writes);
                    if w.is_empty() {
                        return Err(
                            "specialist role shares no writable directories with the lead".into(),
                        );
                    }
                    w
                } else {
                    Vec::new()
                };
                let timeout = l_timeout.map_or(r_timeout, |lt| r_timeout.min(lt));
                let maxout = l_maxout.map_or(r_maxout, |lm| r_maxout.min(lm));
                json!({
                    "read": reads,
                    "write": writes,
                    "timeout_seconds": timeout,
                    "max_output_bytes": maxout,
                })
            }
        }
    };
    let system = match job_system {
        Some(s) => Some(s),
        None => spec_role
            .system_prompt
            .as_deref()
            .filter(|s| !s.is_empty())
            .map(str::to_string),
    };
    let max_requests = requests
        .min(role_limits.max_requests)
        .min(lead_limits.max_requests);
    let mut max_tool_calls = role_limits.max_tool_calls.min(lead_limits.max_tool_calls);
    if let Some(tc) = tool_calls_job {
        max_tool_calls = max_tool_calls.min(tc);
    }
    let max_wall_seconds = seconds
        .min(role_limits.max_wall_seconds)
        .min(lead_limits.max_wall_seconds);
    Ok((view_json, system, max_requests, max_tool_calls, max_wall_seconds))
}

fn role_policy(spec: &serde_json::Value) -> serde_json::Value {
    match rp_try(spec) {
        Ok((view, system, requests, tool_calls, wall)) => json!({
            "ok": true,
            "view": view,
            "system": system,
            "limits": {
                "max_requests": requests,
                "max_tool_calls": tool_calls,
                "max_wall_seconds": wall,
            },
            "error": null,
        }),
        Err(e) => json!({
            "ok": false,
            "view": null,
            "system": null,
            "limits": {
                "max_requests": 0,
                "max_tool_calls": 0,
                "max_wall_seconds": 0,
            },
            "error": e,
        }),
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args.get(1).map(String::as_str) {
        Some("journal-read") => {
            let dir = Path::new(&args[2]);
            let out = match journal::read(dir) {
                Ok((thread, tail)) => {
                    let ending = skein::events::ending(&thread);
                    json!({
                        "ok": true,
                        "records": thread.records,
                        "tail": match tail {
                            skein::frame::Tail::Clean => json!({"kind":"clean"}),
                            skein::frame::Tail::Torn { offset, detail } => json!({"kind":"torn","offset":offset,"detail":detail}),
                            skein::frame::Tail::Corrupt { offset, detail } => json!({"kind":"corrupt","offset":offset,"detail":detail}),
                        },
                        "ending": {
                            "state": ending.state,
                            "why": ending.why,
                            "by_user": ending.by_user,
                        }
                    })
                }
                Err(e) => json!({"ok": false, "error": e}),
            };
            println!("{}", out);
        }
        Some("changes-undo") => {
            let dir = Path::new(&args[2]);
            let role = journal::read(dir)
                .ok()
                .and_then(|(t, _)| t.role().map(str::to_string));
            let out = match Journal::open_existing(dir, role.as_deref()) {
                Err(e) => json!({"ok": false, "error": e}),
                Ok(mut j) => match skein::changes::undo(&mut j, None) {
                    Err(e) => json!({"ok": false, "error": e}),
                    Ok((work, messages)) => {
                        let files: Vec<serde_json::Value> = work
                            .files
                            .iter()
                            .map(|f| {
                                json!({
                                    "path": f.path,
                                    "before": f.before,
                                    "after": f.after,
                                    "added": f.added,
                                    "removed": f.removed,
                                    "patch": f.patch,
                                })
                            })
                            .collect();
                        json!({
                            "ok": true,
                            "asked": work.asked,
                            "for_lead": work.for_lead,
                            "commands": work.commands,
                            "files": files,
                            "undone": work.undone,
                            "messages": messages,
                        })
                    }
                },
            };
            println!("{}", out);
        }
        Some("journal-recover") => {
            let dir = Path::new(&args[2]);
            let out = match journal::recover(dir) {
                Ok(removed) => json!({"ok": true, "removed": removed, "error": null}),
                Err(e) => json!({"ok": false, "removed": 0, "error": e}),
            };
            println!("{}", out);
        }
        Some("make-basic") => {
            let dir = Path::new(&args[2]);
            let mut j = Journal::open(dir).unwrap();
            // Journal::open writes Open. Add terms? Terms is needed for result model/billing.
            let terms: skein::terms::Terms = serde_json::from_value(json!({
                "folder": "/tmp/work",
                "reads": ["/tmp/work"],
                "route": {"name":"local","base_url":"http://127.0.0.1:9/v1","model":"mock","billing":"local"}
            })).unwrap();
            j.append(Record::Terms(terms)).unwrap();
            j.append(Record::Say {
                text: "do it".into(),
                by: Some(Speaker::Lead),
                piped: None,
                pictures: vec![],
                note: None,
                with: vec![],
                offers: vec![],
                after: None,
            }).unwrap();
            j.append(Record::Intent {
                id: "m1".into(),
                effect: Effect::Model(serde_json::from_value(json!({
                    "base_url":"http://127.0.0.1:9/v1",
                    "system":null,
                    "params":{"model":"mock"},
                    "request_sha256":"abc",
                    "reserved":0
                })).unwrap()),
            }).unwrap();
            let reply = ModelReply {
                status: ReplyStatus::Completed,
                http_status: Some(200),
                response_provider: None,
                response_model: None,
                response_effort: None,
                response_tier: None,
                response_id: None,
                prompt_tokens: Some(1),
                cached_tokens: None,
                cache_write_tokens: None,
                completion_tokens: Some(1),
                reasoning_tokens: None,
                billing: BillingOutcome::Settled { cost_picos: skein::money::PicoUsd::from_picos(1000000000).unwrap() },
                text: "the answer".into(),
                tool_calls: vec![],
                items: vec![],
                request_id: None,
                again_in: None,
                raw: "{}".into(),
                error: None,
            };
            j.append(Record::Receipt { id: "m1".into(), duration_ms: 1, outcome: Outcome::Model(Box::new(reply)) }).unwrap();
            drop(j);
            println!("{}", json!({"ok": true}));
        }
        Some("make-blob") => {
            let dir = Path::new(&args[2]);
            let mut j = Journal::open(dir).unwrap();
            let big = "x".repeat(40_000);
            j.append(Record::Say {
                text: big,
                by: Some(Speaker::Owner),
                piped: None,
                pictures: vec![],
                note: None,
                with: vec![],
                offers: vec![],
                after: None,
            }).unwrap();
            drop(j);
            println!("{}", json!({"ok": true}));
        }
        Some("make-tool") => {
            let dir = Path::new(&args[2]);
            let mut j = Journal::open(dir).unwrap();
            j.append(Record::Intent {
                id: "t1".into(),
                effect: Effect::Tool(serde_json::from_value(json!({
                    "id":"call1","type":"function",
                    "function":{"name":"exec","arguments":"{\"command\":\"true\"}"}
                })).unwrap()),
            }).unwrap();
            j.append(Record::Receipt {
                id: "t1".into(),
                duration_ms: 2,
                outcome: Outcome::Tool(ToolResult { ran: true, error: None, content: "{\"exit_code\":0}".into(), used: None }),
            }).unwrap();
            drop(j);
            println!("{}", json!({"ok": true}));
        }
        Some("make-records") => {
            let dir = Path::new(&args[2]);
            let raw = std::fs::read_to_string(&args[3]).unwrap();
            let values: Vec<serde_json::Value> = serde_json::from_str(&raw).unwrap();
            let mut j = Journal::open(dir).unwrap();
            for mut v in values {
                if let Some(o) = v.as_object_mut() { o.remove("at"); }
                let r: Record = serde_json::from_value(v).unwrap();
                j.append(r).unwrap();
            }
            drop(j);
            println!("{}", json!({"ok": true}));
        }
        Some("journal-render") => {
            if args.len() < 3 {
                println!("{}", json!({"ok": false, "error": "usage: journal-render DIR [SYSTEM|-] [LAST|-]"}));
                std::process::exit(2);
            }
            let dir = Path::new(&args[2]);
            let system = args.get(3).map(String::as_str).filter(|s| *s != "-");
            let out = match journal::read(dir) {
                Ok((thread, _tail)) => {
                    let mut params = json!({"model": "mock", "prompt_version": 3});
                    if let Some(last) = args.get(4).map(String::as_str).filter(|s| *s != "-") {
                        params["last"] = json!(last);
                    }
                    let messages = skein::provider::chat::render(
                        "http://127.0.0.1:9/v1",
                        system,
                        &params,
                        &thread.records,
                    );
                    match serde_json::to_string(&messages) {
                        Ok(text) => {
                            println!("{}", text);
                            return;
                        }
                        Err(e) => json!({"ok": false, "error": format!("encode messages: {e}")}),
                    }
                }
                Err(e) => json!({"ok": false, "error": e}),
            };
            println!("{}", out);
            std::process::exit(1);
        }
        Some("context-usage") => {
            let dir = Path::new(&args[2]);
            let out = match journal::read(dir) {
                Ok((thread, _tail)) => {
                    let c = skein::context_usage::of_thread(&thread);
                    json!({
                        "ok": true,
                        "measured": c.measured,
                        "estimated": c.estimated,
                        "outputs": c.outputs,
                        "rest": c.rest,
                    })
                }
                Err(e) => json!({"ok": false, "error": e}),
            };
            println!("{}", out);
        }
        Some("journal-newest") => {
            let dir = Path::new(&args[2]);
            let room: u64 = args[3].parse().unwrap();
            let out = match journal::read(dir) {
                Ok((thread, _tail)) => match journal::newest(&thread.records, room) {
                    Some(k) => json!({"ok": true, "kept": {"after": k.after, "tokens": k.tokens}}),
                    None => json!({"ok": true, "kept": null}),
                },
                Err(e) => json!({"ok": false, "error": e}),
            };
            println!("{}", out);
        }
        Some("request-check") => {
            if args.len() < 3 {
                println!("{}", json!({"ok": false, "error": "usage: request-check DIR"}));
                std::process::exit(2);
            }
            let dir = Path::new(&args[2]);
            match journal::read(dir) {
                Err(e) => {
                    println!("{}", json!({"ok": false, "error": e}));
                    std::process::exit(1);
                }
                Ok((thread, _tail)) => {
                    let mut checks = Vec::new();
                    for (index, record) in thread.records.iter().enumerate() {
                        let Record::Intent {
                            effect: Effect::Model(m),
                            ..
                        } = record
                        else {
                            continue;
                        };
                        let body = match journal::rebuild_request(&thread.records, index) {
                            Ok(body) => body,
                            Err(e) => {
                                println!(
                                    "{}",
                                    json!({"ok": false, "index": index, "error": e})
                                );
                                std::process::exit(1);
                            }
                        };
                        let computed_sha256 = skein::durability::sha256_hex(&body);
                        let text = match String::from_utf8(body) {
                            Ok(text) => text,
                            Err(e) => {
                                println!(
                                    "{}",
                                    json!({
                                        "ok": false,
                                        "index": index,
                                        "error": format!("request body is not UTF-8: {e}"),
                                    })
                                );
                                std::process::exit(1);
                            }
                        };
                        checks.push(json!({
                            "index": index,
                            "body": text,
                            "computed_sha256": computed_sha256,
                            "recorded_sha256": m.request_sha256,
                            "matches": computed_sha256 == m.request_sha256,
                        }));
                    }
                    println!("{}", json!({"ok": true, "checks": checks}));
                }
            }
        }
        Some("--subagent") => {
            let mut raw = String::new();
            std::io::stdin().read_to_string(&mut raw).unwrap();
            let job: SubagentJob = serde_json::from_str(&raw).unwrap();
            worker(&job);
            println!("{}", json!({"ok": true}));
        }
        Some("simulate-subagent") => {
            let lead = std::path::PathBuf::from(&args[2]);
            let name = args[3].clone();
            let role = args[4].clone();
            let task = args[5..].join(" ");
            let job = SubagentJob {
                lead,
                pid: std::process::id(),
                role: role.clone(),
                lead_role: role,
                name,
                task,
                given: None,
                route: None,
                effort: None,
                changes: false,
                web: false,
                offers: vec![],
                search: false,
                searches: 0,
                requests: 10,
                tool_calls: None,
                max_concurrency: Some(1),
                seconds: 60,
                accept_unknown_cost: false,
                by_user: true,
                route_explicit: false,
            };
            let (result, requests, searches) = subagents::send(&[job], 1);
            println!("{}", json!({
                "content": result.content,
                "error": result.error,
                "ran": result.ran,
                "requests": requests,
                "searches": searches,
            }));
        }
        Some("simulate-batch") => {
            let lead = std::path::PathBuf::from(&args[2]);
            let raw = std::fs::read_to_string(&args[3]).unwrap();
            let maxc: usize = args[4].parse().unwrap();
            let specs: Vec<serde_json::Value> = serde_json::from_str(&raw).unwrap();
            let jobs: Vec<SubagentJob> = specs.into_iter().map(|v| {
                let name = v["name"].as_str().unwrap_or("one").to_string();
                let role = v["role"].as_str().unwrap_or("look").to_string();
                let task = v["task"].as_str().unwrap_or("ANSWER ok").to_string();
                SubagentJob {
                    lead: lead.clone(), pid: std::process::id(), role: role.clone(), lead_role: role,
                    name, task, given: None, route: None, effort: None, changes: false, web: false,
                    offers: vec![], search: false, searches: 0, requests: 10, tool_calls: None,
                    max_concurrency: v["max_concurrency"].as_u64().map(|n| n as u32),
                    seconds: v["seconds"].as_u64().unwrap_or(60), accept_unknown_cost: false,
                    by_user: true, route_explicit: false,
                }
            }).collect();
            let (result, requests, searches) = subagents::send(&jobs, maxc);
            println!("{}", json!({"content": result.content, "error": result.error, "ran": result.ran, "requests": requests, "searches": searches}));
        }
        Some("simulate-batch-cancel") => {
            skein::interrupt::install_signal_handlers();
            let lead = std::path::PathBuf::from(&args[2]);
            let raw = std::fs::read_to_string(&args[3]).unwrap();
            let maxc: usize = args[4].parse().unwrap();
            let delay: u64 = args[5].parse().unwrap();
            let specs: Vec<serde_json::Value> = serde_json::from_str(&raw).unwrap();
            let jobs: Vec<SubagentJob> = specs.into_iter().map(|v| {
                let name = v["name"].as_str().unwrap_or("one").to_string();
                let role = v["role"].as_str().unwrap_or("look").to_string();
                let task = v["task"].as_str().unwrap_or("HANG").to_string();
                SubagentJob {
                    lead: lead.clone(), pid: std::process::id(), role: role.clone(), lead_role: role,
                    name, task, given: None, route: None, effort: None, changes: false, web: false,
                    offers: vec![], search: false, searches: 0, requests: 10, tool_calls: None,
                    max_concurrency: v["max_concurrency"].as_u64().map(|n| n as u32),
                    seconds: v["seconds"].as_u64().unwrap_or(60), accept_unknown_cost: false,
                    by_user: true, route_explicit: false,
                }
            }).collect();
            std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_millis(delay));
                unsafe { libc::kill(libc::getpid(), libc::SIGTERM); }
            });
            let (result, requests, searches) = subagents::send(&jobs, maxc);
            println!("{}", json!({"content": result.content, "error": result.error, "ran": result.ran, "requests": requests, "searches": searches}));
        }
        Some("check-name") => {
            let what = &args[2];
            let name = &args[3];
            let out = match skein::role::check_name(what, name) {
                Ok(()) => json!({"ok": true}),
                Err(e) => json!({"ok": false, "error": e}),
            };
            println!("{}", out);
        }
        Some("role-open") => {
            let config = Path::new(&args[2]);
            let name = &args[3];
            let here = Path::new(&args[4]);
            let out = match skein::role::open(config, name, here) {
                Err(e) => json!({"ok": false, "error": e}),
                Ok(r) => {
                    let (view, limits, stop, subagents) = r.parts();
                    let view_json = view.map(|v| json!({
                        "read": v.read,
                        "write": v.write,
                        "timeout_seconds": v.timeout_seconds,
                        "max_output_bytes": v.max_output_bytes,
                    }));
                    let limits_json = json!({
                        "max_requests": limits.max_requests,
                        "max_tool_calls": limits.max_tool_calls,
                        "max_wall_seconds": limits.max_wall_seconds,
                        "max_subagent_requests": limits.max_subagent_requests,
                        "max_searches": limits.max_searches,
                        "max_subagent_concurrency": limits.max_subagent_concurrency,
                    });
                    let stop_json = json!({
                        "warn_usd": stop.warn_usd,
                        "stop_usd": stop.stop_usd,
                    });
                    let files: Vec<String> = r.files.iter()
                        .map(|p| p.to_string_lossy().into_owned()).collect();
                    let origin = r.origin();
                    let from = serde_json::to_value(r.from).unwrap();
                    json!({
                        "ok": true,
                        "role": {
                            "from": from,
                            "like": r.like,
                            "files": files,
                            "about": r.about,
                            "routes": r.routes,
                            "preferred_model": r.preferred_model,
                            "effort": r.effort,
                            "delegate_roles": r.delegate_roles,
                            "auto_delegate": r.auto_delegate,
                            "delegation": r.delegation,
                            "allow_project_roles": r.allow_project_roles,
                            "web": r.web,
                            "search": r.search,
                            "clarify": r.clarify,
                            "mcp": r.mcp,
                            "tools": r.tools,
                            "tool_guidance": r.tool_guidance,
                            "system_prompt": r.system_prompt,
                            "own_prompt": r.own_prompt,
                            "view": view_json,
                            "limits": limits_json,
                            "stop": stop_json,
                            "subagents": subagents,
                            "can_start_subagents": r.can_start_subagents(),
                            "origin": origin,
                        }
                    })
                }
            };
            println!("{}", out);
        }
        Some("role-list") => {
            let config = Path::new(&args[2]);
            let here = Path::new(&args[3]);
            let user = skein::role::user_roles(config);
            let all = skein::role::all(config, here);
            let mut names: Vec<String> = Vec::new();
            for n in user.iter().chain(all.iter()) {
                if !names.contains(n) { names.push(n.clone()); }
            }
            for n in ["look", "talk"] {
                if !names.iter().any(|x| x == n) { names.push(n.to_string()); }
            }
            names.sort();
            names.dedup();
            let mut layers_map = serde_json::Map::new();
            for name in names {
                let layers: Vec<serde_json::Value> = skein::role::precedence_layers(config, &name, here)
                    .into_iter().map(|l| {
                        let files: Vec<String> = l.files.iter()
                            .map(|p| p.to_string_lossy().into_owned()).collect();
                        json!({
                            "from": serde_json::to_value(l.from).unwrap(),
                            "active": l.active,
                            "files": files,
                            "note": l.note,
                        })
                    }).collect();
                layers_map.insert(name, serde_json::Value::Array(layers));
            }
            let out = json!({
                "ok": true,
                "list": {
                    "user_roles": user,
                    "all": all,
                    "precedence_layers": layers_map,
                    "default_role": skein::role::default_role(config, here),
                }
            });
            println!("{}", out);
        }
        Some("role-settings") => {
            let config = Path::new(&args[2]);
            let role = &args[3];
            let route_arg = args.get(4).map(String::as_str).filter(|s| !s.is_empty());
            let here = Path::new(&args[5]);
            let out = match skein::role::settings(config, role, route_arg, here) {
                Err(e) => json!({"ok": false, "error": e}),
                Ok((cfg, route_name)) => {
                    let r = &cfg.route;
                    let route = json!({
                        "base_url": r.base_url,
                        "model": r.model,
                        "billing": r.billing,
                        "claude_code": r.claude_code,
                        "expected_response_model": r.expected_response_model,
                        "provider_only": r.provider_only,
                        "expected_response_provider": r.expected_response_provider,
                        "credential_file": r.credential_file,
                        "credits_blocked_on": r.credits_blocked_on,
                        "reasoning_effort": r.reasoning_effort,
                        "efforts": r.efforts,
                        "service_tier": r.service_tier,
                        "max_tokens": r.max_tokens,
                        "stream": r.stream,
                        "disable_provider_cache": r.disable_provider_cache,
                        "prompt_cache": r.prompt_cache,
                        "request": r.request,
                        "timeout_seconds": r.timeout_seconds,
                        "context_tokens": r.context_tokens,
                        "shorten_at": r.shorten_at,
                        "good_for": r.good_for,
                        "price": r.price.as_ref().map(|p| serde_json::to_value(p).unwrap()),
                    });
                    let view = cfg.view.as_ref().map(|v| json!({
                        "read": v.read,
                        "write": v.write,
                        "timeout_seconds": v.timeout_seconds,
                        "max_output_bytes": v.max_output_bytes,
                    }));
                    let view_keys: Vec<String> = cfg
                        .view
                        .as_ref()
                        .map(|v| v.keys.clone())
                        .unwrap_or_default();
                    let limits = cfg.limits.as_ref().map(|l| json!({
                        "max_requests": l.max_requests,
                        "max_tool_calls": l.max_tool_calls,
                        "max_wall_seconds": l.max_wall_seconds,
                        "max_subagent_requests": l.max_subagent_requests,
                        "max_searches": l.max_searches,
                        "max_subagent_concurrency": l.max_subagent_concurrency,
                    }));
                    let stop = cfg.stop.as_ref().map(|s| json!({
                        "warn_usd": s.warn_usd,
                        "stop_usd": s.stop_usd,
                    }));
                    let subagents: Vec<serde_json::Value> = cfg
                        .subagents
                        .iter()
                        .map(|o| json!({"route": o.route, "words": o.words}))
                        .collect();
                    let specialists: Vec<serde_json::Value> = cfg
                        .specialists
                        .iter()
                        .map(|s| json!({
                            "role": s.role,
                            "summary": s.summary,
                            "routes": s.routes,
                            "preferred_route": s.preferred_route,
                            "preferred_effort": s.preferred_effort,
                            "can_read": s.can_read,
                            "can_write": s.can_write,
                            "web": s.web,
                            "search": s.search,
                            "max_requests": s.max_requests,
                            "max_tool_calls": s.max_tool_calls,
                            "max_wall_seconds": s.max_wall_seconds,
                            "max_concurrency": s.max_concurrency,
                        }))
                        .collect();
                    let origin = cfg.origin.as_ref().map(|o| json!({
                        "from": serde_json::to_value(o.from).unwrap(),
                        "like": o.like,
                    }));
                    let excluded: Vec<serde_json::Value> = cfg
                        .excluded_subagent_routes
                        .iter()
                        .map(|(route, reason)| json!([route, reason]))
                        .collect();
                    json!({
                        "ok": true,
                        "route_name": route_name,
                        "config": {
                            "route_name": route_name,
                            "config_dir": cfg.config_dir,
                            "route": route,
                            "system_prompt": cfg.system_prompt,
                            "view": view,
                            "view_keys": view_keys,
                            "limits": limits,
                            "stop": stop,
                            "subagents": subagents,
                            "specialists": specialists,
                            "delegate_roles": cfg.delegate_roles,
                            "auto_delegate": cfg.auto_delegate,
                            "delegation": cfg.delegation.map(|d| d.as_str()),
                            "allow_project_roles": cfg.allow_project_roles,
                            "web": cfg.web,
                            "search": null,
                            "clarify": cfg.clarify,
                            "mcp": cfg.mcp,
                            "custom_tools": cfg.custom_tools,
                            "tool_guidance_enabled": cfg.tool_guidance_enabled,
                            "origin": origin,
                            "excluded_subagent_routes": excluded,
                        }
                    })
                }
            };
            println!("{}", out);
        }
        Some("delegate-schema") => {
            let config = Path::new(&args[2]);
            let role = &args[3];
            let route_arg = args.get(4).map(String::as_str).filter(|s| !s.is_empty());
            let here = Path::new(&args[5]);
            let out = match skein::role::settings(config, role, route_arg, here) {
                Err(e) => json!({"ok": false, "error": e}),
                Ok((cfg, _)) => json!({
                    "ok": true,
                    "schema": skein::subagents::tool_schema(&cfg),
                }),
            };
            println!("{}", out);
        }
        Some("delegate-prepare") => {
            let raw = std::fs::read_to_string(&args[2]).unwrap();
            let spec: serde_json::Value = serde_json::from_str(&raw).unwrap();
            let config = Path::new(spec["config"].as_str().unwrap());
            let role = spec["role"].as_str().unwrap();
            let route_arg = spec["route"].as_str().filter(|s| !s.is_empty());
            let here = Path::new(spec["here"].as_str().unwrap());
            let lead = Path::new(spec["lead"].as_str().unwrap());
            let out = match skein::role::settings(config, role, route_arg, here) {
                Err(e) => json!({"ok": false, "error": e}),
                Ok((cfg, _)) => match journal::read(lead) {
                    Err(e) => json!({"ok": false, "error": e}),
                    Ok((thread, _)) => {
                        let lead_ctx = skein::subagents::Lead {
                            cfg: &cfg,
                            thread: &thread,
                            dir: lead,
                            requests: spec["requests"].as_u64().unwrap_or(0) as u32,
                            searches: spec["searches"].as_u64().unwrap_or(0) as u32,
                            left: Duration::from_millis(
                                spec["left_ms"].as_u64().unwrap_or(0),
                            ),
                            accept_unknown_cost: spec["accept_unknown_cost"]
                                .as_bool()
                                .unwrap_or(false),
                            by_user: spec["by_user"].as_bool().unwrap_or(false),
                        };
                        let arguments = spec["arguments"].as_str().unwrap_or("");
                        match lead_ctx.prepare(arguments) {
                            Err(e) => json!({"ok": false, "error": e}),
                            Ok(jobs) => {
                                let jobs: Vec<serde_json::Value> = jobs
                                    .iter()
                                    .map(|j| {
                                        json!({
                                            "lead": j.lead,
                                            "role": j.role,
                                            "lead_role": j.lead_role,
                                            "given": j.given,
                                            "name": j.name,
                                            "task": j.task,
                                            "route": j.route,
                                            "effort": j.effort,
                                            "changes": j.changes,
                                            "web": j.web,
                                            "offers": j.offers,
                                            "search": j.search,
                                            "searches": j.searches,
                                            "requests": j.requests,
                                            "tool_calls": j.tool_calls,
                                            "max_concurrency": j.max_concurrency,
                                            "seconds": j.seconds,
                                            "accept_unknown_cost": j.accept_unknown_cost,
                                            "by_user": j.by_user,
                                            "route_explicit": j.route_explicit,
                                        })
                                    })
                                    .collect();
                                json!({"ok": true, "jobs": jobs})
                            }
                        }
                    }
                },
            };
            println!("{}", out);
        }
        Some("make-lead") => {
            let raw = std::fs::read_to_string(&args[2]).unwrap();
            let spec: serde_json::Value = serde_json::from_str(&raw).unwrap();
            let dir = Path::new(spec["dir"].as_str().unwrap());
            let role = spec["role"].as_str().unwrap();
            let mut j = Journal::open_for(dir, Some(role)).unwrap();
            let terms: skein::terms::Terms = serde_json::from_value(json!({
                "folder": spec["folder"].as_str().unwrap(),
                "reads": spec["reads"],
                "writes": spec["writes"],
                "route": {
                    "name": spec["route_name"].as_str().unwrap(),
                    "base_url": spec["base_url"].as_str().unwrap(),
                    "model": spec["model"].as_str().unwrap(),
                    "billing": spec["billing"].as_str().unwrap(),
                }
            })).unwrap();
            j.append(Record::Terms(terms)).unwrap();
            if let Some(say) = spec.get("say").and_then(|v| v.as_str()) {
                j.append(Record::Say {
                    text: say.to_string(),
                    by: None,
                    piped: spec.get("piped").and_then(|v| v.as_str()).map(str::to_string),
                    pictures: vec![],
                    note: None,
                    with: vec![],
                    offers: vec![],
                    after: None,
                }).unwrap();
            }
            drop(j);
            println!("{}", json!({"ok": true}));
        }
        Some("make-subagent") => {
            let raw = std::fs::read_to_string(&args[2]).unwrap();
            let spec: serde_json::Value = serde_json::from_str(&raw).unwrap();
            let dir = Path::new(spec["dir"].as_str().unwrap());
            let role = spec["role"].as_str().unwrap();
            let mut j = Journal::open_for(dir, Some(role)).unwrap();
            let terms: skein::terms::Terms = serde_json::from_value(json!({
                "folder": spec["folder"].as_str().unwrap(),
                "reads": spec["reads"],
                "writes": spec["writes"],
                "route": {
                    "name": spec["route_name"].as_str().unwrap(),
                    "base_url": spec["base_url"].as_str().unwrap(),
                    "model": spec["model"].as_str().unwrap(),
                    "billing": spec["billing"].as_str().unwrap(),
                }
            })).unwrap();
            j.append(Record::Terms(terms)).unwrap();
            j.append(Record::Say {
                text: spec["task"].as_str().unwrap_or("task").to_string(),
                by: Some(Speaker::Lead),
                piped: None,
                pictures: vec![],
                note: None,
                with: vec![],
                offers: vec![],
                after: None,
            }).unwrap();
            j.append(Record::Intent {
                id: "m1".into(),
                effect: Effect::Model(serde_json::from_value(json!({
                    "base_url": "http://127.0.0.1:9/v1",
                    "system": null,
                    "params": {"model": "mock"},
                    "request_sha256": "abc",
                    "reserved": 0
                })).unwrap()),
            }).unwrap();
            let reply = ModelReply {
                status: ReplyStatus::Completed,
                http_status: Some(200),
                response_provider: None,
                response_model: None,
                response_effort: None,
                response_tier: None,
                response_id: None,
                prompt_tokens: Some(1),
                cached_tokens: None,
                cache_write_tokens: None,
                completion_tokens: Some(1),
                reasoning_tokens: None,
                billing: BillingOutcome::VerifiedZero { reason: "local".into() },
                text: spec["answer"].as_str().unwrap_or("done").into(),
                tool_calls: vec![],
                items: vec![],
                request_id: None,
                again_in: None,
                raw: "{}".into(),
                error: None,
            };
            j.append(Record::Receipt { id: "m1".into(), duration_ms: 1, outcome: Outcome::Model(Box::new(reply)) }).unwrap();
            drop(j);
            println!("{}", json!({"ok": true}));
        }
        Some("chat-request") => {
            let raw = std::fs::read_to_string(&args[2]).unwrap();
            let profile: serde_json::Value = serde_json::from_str(&raw).unwrap();
            let route_value = profile.get("route").unwrap();
            let field = |name: &str| {
                route_value
                    .get(name)
                    .cloned()
                    .unwrap_or(serde_json::Value::Null)
            };
            let route: skein::config::RouteConfig = serde_json::from_value(json!({
                "base_url": field("base_url"),
                "model": field("model"),
                "billing": field("billing"),
                "stream": field("stream").as_bool().unwrap_or(false),
                "max_tokens": field("max_tokens"),
                "reasoning_effort": field("effort"),
            }))
            .unwrap();
            let tools = profile
                .get("tools")
                .and_then(|v| v.as_array())
                .cloned()
                .unwrap_or_default();
            let mut params = skein::provider::Api::Chat.params(&route, &tools);
            if let Some(choice) = field("tool_choice").as_str() {
                params["tool_choice"] = json!(choice);
            }
            let messages = profile
                .get("messages")
                .cloned()
                .unwrap_or(serde_json::Value::Array(vec![]));
            let body = skein::provider::request_body(&params, "messages", messages).unwrap();
            std::io::stdout().write_all(&body).unwrap();
        }
        Some("role-policy") => {
            let raw = std::fs::read_to_string(&args[2]).unwrap();
            let spec: serde_json::Value = serde_json::from_str(&raw).unwrap();
            println!("{}", role_policy(&spec));
        }
        Some("config-parse") => {
            let raw = std::fs::read_to_string(&args[2]).unwrap();
            match SkeinConfig::parse_strict_json(&raw) {
                Err(e) => println!("{}", json!({"ok": false, "error": e})),
                Ok(c) => {
                    let r = &c.route;
                    let route = json!({
                        "base_url": r.base_url,
                        "model": r.model,
                        "billing": r.billing,
                        "claude_code": r.claude_code,
                        "expected_response_model": r.expected_response_model,
                        "provider_only": r.provider_only,
                        "expected_response_provider": r.expected_response_provider,
                        "credential_file": r.credential_file,
                        "credits_blocked_on": r.credits_blocked_on,
                        "reasoning_effort": r.reasoning_effort,
                        "efforts": r.efforts,
                        "service_tier": r.service_tier,
                        "max_tokens": r.max_tokens,
                        "stream": r.stream,
                        "disable_provider_cache": r.disable_provider_cache,
                        "prompt_cache": r.prompt_cache,
                        "request": r.request,
                        "timeout_seconds": r.timeout_seconds,
                        "context_tokens": r.context_tokens,
                        "shorten_at": r.shorten_at,
                        "good_for": r.good_for,
                        "price": r.price.as_ref().map(|p| serde_json::to_value(p).unwrap()),
                    });
                    let view = c.view.as_ref().map(|v| json!({
                        "read": v.read,
                        "write": v.write,
                        "timeout_seconds": v.timeout_seconds,
                        "max_output_bytes": v.max_output_bytes,
                    }));
                    let limits = c.limits.as_ref().map(|l| json!({
                        "max_requests": l.max_requests,
                        "max_tool_calls": l.max_tool_calls,
                        "max_wall_seconds": l.max_wall_seconds,
                        "max_subagent_requests": l.max_subagent_requests,
                        "max_searches": l.max_searches,
                        "max_subagent_concurrency": l.max_subagent_concurrency,
                    }));
                    let stop = c.stop.as_ref().map(|st| json!({
                        "warn_usd": st.warn_usd,
                        "stop_usd": st.stop_usd,
                    }));
                    let out = json!({
                        "ok": true,
                        "config": {
                            "route": route,
                            "system_prompt": c.system_prompt,
                            "authority": {"allow_dispatch": c.authority.allow_dispatch},
                            "view": view,
                            "limits": limits,
                            "stop": stop,
                        }
                    });
                    println!("{}", out);
                }
            }
        }
        Some("sandbox-schema") => {
            let requests: u32 = args[3].parse().unwrap();
            match open_view(&args[2], None) {
                Ok(v) => println!("{}", v.tool_schema(requests)),
                Err(e) => println!("{}", json!({"ok": false, "error": e})),
            }
        }
        Some("tool-exec") => {
            let raw_args = std::fs::read_to_string(&args[3]).unwrap();
            let limit_ms: u64 = args[4].parse().unwrap();
            let cred = args.get(5).map(String::as_str).filter(|s| !s.is_empty());
            match open_view(&args[2], cred) {
                Err(e) => println!("{}", json!({"ok": false, "error": e})),
                Ok(v) => {
                    let began = std::time::Instant::now();
                    let (mut result, trouble) = run_exec_like(&v, &raw_args, limit_ms);
                    if let Some(t) = trouble {
                        result.error = result.error.or(Some(t));
                    }
                    let duration_ms = began.elapsed().as_millis() as u64;
                    let ToolResult {
                        ran,
                        error,
                        content,
                        used,
                    } = result;
                    println!(
                        "{}",
                        json!({
                            "ok": true,
                            "ran": ran,
                            "error": error,
                            "content": content,
                            "used": used,
                            "duration_ms": duration_ms,
                        })
                    );
                }
            }
        }
        Some("sandbox-open") => {
            let raw = std::fs::read_to_string(&args[2]).unwrap();
            let cred = args.get(3).map(String::as_str).filter(|s| !s.is_empty());
            let wrapped = format!(
                "{{\"route\":{{\"base_url\":\"http://127.0.0.1:9/v1\",\"model\":\"mock\",\"billing\":\"local\"}},\"view\":{}}}",
                raw
            );
            let out = match SkeinConfig::parse_strict_json(&wrapped) {
                Err(e) => json!({"ok": false, "error": e}),
                Ok(cfg) => match RunConfig::from(cfg).view {
                    None => json!({"ok": false, "error": "missing view"}),
                    Some(vs) => match View::open(&vs, cred) {
                        Ok(v) => json!({"ok": true, "writes": v.writes()}),
                        Err(e) => json!({"ok": false, "error": e}),
                    },
                },
            };
            println!("{}", out);
        }
        Some("sandbox-run") => {
            let raw = std::fs::read_to_string(&args[2]).unwrap();
            let command = std::fs::read_to_string(&args[3]).unwrap();
            let limit_ms: u64 = args[4].parse().unwrap();
            let cred = args.get(5).map(String::as_str).filter(|s| !s.is_empty());
            let wrapped = format!(
                "{{\"route\":{{\"base_url\":\"http://127.0.0.1:9/v1\",\"model\":\"mock\",\"billing\":\"local\"}},\"view\":{}}}",
                raw
            );
            let cfg = match SkeinConfig::parse_strict_json(&wrapped) {
                Ok(c) => RunConfig::from(c).view.expect("view"),
                Err(e) => { println!("{}", json!({"ok": false, "error": e})); return; }
            };
            let view = match View::open(&cfg, cred) {
                Ok(v) => v,
                Err(e) => { println!("{}", json!({"ok": false, "error": e})); return; }
            };
            let done = match view.run(&command, Duration::from_millis(limit_ms), || false) {
                Ok(d) => d,
                Err(e) => { println!("{}", json!({"ok": false, "error": e})); return; }
            };
            let hex = |b: &[u8]| b.iter().map(|x| format!("{:02x}", x)).collect::<String>();
            let end = match done.end {
                End::Exited(c) => json!({"kind": "exited", "code": c}),
                End::Signalled(s) => json!({"kind": "signalled", "signal": s}),
                End::TimedOut => json!({"kind": "timed_out"}),
                End::Cancelled => json!({"kind": "cancelled"}),
            };
            let text = done.output.text();
            println!("{}", json!({
                "ok": true,
                "end": end,
                "output_hex": hex(text.as_bytes()),
                "omitted": done.output.omitted(),
                "left": done.left,
                "kept": done.kept,
                "used": done.used,
            }));
        }
        _ => {
            eprintln!("usage: journal-read DIR | journal-recover DIR | journal-render DIR [SYSTEM|-] [LAST|-] | request-check DIR | make-basic DIR | make-blob DIR | make-tool DIR | make-records DIR FILE");
            std::process::exit(2);
        }
    }
}
