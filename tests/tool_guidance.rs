//! Tests for deterministic local CLI tool guidance persistence, explicit adoption,
//! inventory-change isolation, historical replay hash stability, and provider reasoning continuity.

mod support;

use serde_json::{json, Value};
use skein::durability::sha256_hex;
use skein::engine::{execute, CancelBoundary, CrashStep, RunAction, RunOptions};
use skein::journal::{self, Effect, Record};
use skein::terms::{TermChanges, Terms};
use skein::tools::{discover_optional_tools_in, render_tool_guidance};
use std::fs;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

struct Dir(PathBuf);
impl Dir {
    fn new(tag: &str) -> Self {
        Self(support::temp_dir(tag))
    }
}
impl Drop for Dir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn make_exec(dir: &Path, name: &str) {
    let p = dir.join(name);
    fs::write(&p, "#!/bin/sh\nexit 0\n").unwrap();
    fs::set_permissions(&p, fs::Permissions::from_mode(0o755)).unwrap();
}

/// Mock Claude-style server that binds each response's `reasoning_details` signature to
/// `[body["tools"], body["messages"][0]]` and rejects HTTP 400 if an earlier signature mismatches.
fn serve_claude_reasoning(turns: usize) -> (String, Arc<Mutex<Vec<Value>>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let log = Arc::new(Mutex::new(Vec::new()));
    let log_clone = Arc::clone(&log);
    thread::spawn(move || {
        for n in 0..turns {
            let (mut s, _) = listener.accept().unwrap();
            s.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
            let mut raw = Vec::new();
            let mut chunk = [0u8; 4096];
            let mut body_start = None;
            let mut content_len = 0usize;
            loop {
                let got = s.read(&mut chunk).unwrap_or(0);
                if got == 0 {
                    break;
                }
                raw.extend_from_slice(&chunk[..got]);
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
                        let bound = json!([body["tools"], body["messages"][0]]).to_string();
                        let sent = body["messages"]
                            .as_array()
                            .unwrap()
                            .iter()
                            .flat_map(|m| m["reasoning_details"].as_array())
                            .flatten()
                            .collect::<Vec<_>>();
                        let sound = sent.iter().all(|r| r["signature"] == bound);
                        log_clone.lock().unwrap().push(body);
                        let (status, reply) = if sound {
                            (
                                200,
                                json!({
                                    "model": "claude-sonnet-test",
                                    "choices": [{
                                        "message": {
                                            "content": format!("reply-{n}"),
                                            "reasoning_details": [{"type": "reasoning.text", "text": "thought", "signature": bound}]
                                        },
                                        "finish_reason": "stop"
                                    }]
                                }),
                            )
                        } else {
                            (
                                400,
                                json!({"error": {"message": "reasoning signature mismatch"}}),
                            )
                        };
                        let payload = reply.to_string();
                        let resp = format!(
                            "HTTP/1.1 {status} OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{payload}",
                            payload.len()
                        );
                        let _ = s.write_all(resp.as_bytes());
                        break;
                    }
                }
            }
        }
    });
    (format!("http://{addr}/v1"), log)
}

#[cfg(target_os = "macos")]
#[test]
fn inventory_changes_preserve_existing_prompts_replay_hashes_and_claude_reasoning_until_explicit_adoption(
) {
    let (url, seen) = serve_claude_reasoning(3);
    let root = Dir::new("tool-guidance");
    let config = root.0.join(".config/skein");
    let work = root.0.join("work");
    let anchors = root.0.join("anchors");
    let thread_dir = root.0.join("thread");
    let bin_dir = root.0.join("bin");
    for d in [
        config.join("routes"),
        config.join("roles"),
        work.clone(),
        anchors.clone(),
        thread_dir.clone(),
        bin_dir.clone(),
    ] {
        fs::create_dir_all(&d).unwrap();
    }
    fs::write(
        config.join("routes/claude.json"),
        json!({
            "base_url": url,
            "model": "claude-sonnet-test",
            "billing": "local",
            "stream": false
        })
        .to_string(),
    )
    .unwrap();
    fs::write(
        config.join("roles/look.json"),
        support::preset_role(&json!({
            "routes": ["claude"],
            "system_prompt": "Answer from files.",
            "view": {"read": ["."]}
        }))
        .to_string(),
    )
    .unwrap();

    // Inventory A: only `rg` and `jq` exist.
    make_exec(&bin_dir, "rg");
    make_exec(&bin_dir, "jq");
    let inv_a = |writable: bool| {
        render_tool_guidance(&discover_optional_tools_in(&[bin_dir.as_path()]), writable)
    };

    // Turn 1: persists deterministic guidance snapshot A.
    let first =
        Terms::first_with_guidance(&config, "look", TermChanges::default(), &work, inv_a).unwrap();
    assert!(first
        .terms
        .tool_guidance
        .as_ref()
        .unwrap()
        .contains("- rg (search):"));
    assert!(first
        .terms
        .tool_guidance
        .as_ref()
        .unwrap()
        .contains("fd -> find"));
    execute(
        &first.cfg,
        "op-1",
        RunAction::Say("first question"),
        Some(&thread_dir),
        CrashStep::None,
        CancelBoundary::None,
        RunOptions {
            anchors: Some(&anchors),
            role: Some("look"),
            terms: Some((first.terms.clone(), None)),
            ..RunOptions::default()
        },
    )
    .unwrap();

    // Mutate the host tool inventory: install `fd`, `ast-grep`, `gh` and `bbedit`, and remove `jq`.
    fs::remove_file(bin_dir.join("jq")).unwrap();
    make_exec(&bin_dir, "fd");
    make_exec(&bin_dir, "ast-grep");
    make_exec(&bin_dir, "gh");
    make_exec(&bin_dir, "bbedit");
    let inv_b = |writable: bool| {
        render_tool_guidance(&discover_optional_tools_in(&[bin_dir.as_path()]), writable)
    };

    // Turn 2 (a normal reply without `-C`) must keep the persisted guidance from inventory A
    // unchanged.
    let (thread_after_1, _) = journal::read(&thread_dir).unwrap();
    let old_terms = thread_after_1.terms().cloned().unwrap();
    let second = Terms::next_with_guidance(
        Some(&old_terms),
        &config,
        "look",
        TermChanges::default(),
        &work,
        inv_b,
    )
    .unwrap();
    assert!(
        second.tool_guidance_changed,
        "must detect host tool inventory drift"
    );
    assert_eq!(
        second.terms.tool_guidance, old_terms.tool_guidance,
        "existing thread must keep its original persisted guidance"
    );
    execute(
        &second.cfg,
        "op-2",
        RunAction::Say("second question"),
        Some(&thread_dir),
        CrashStep::None,
        CancelBoundary::None,
        RunOptions {
            anchors: Some(&anchors),
            role: Some("look"),
            terms: Some((second.terms.clone(), Some(old_terms.clone()))),
            ..RunOptions::default()
        },
    )
    .unwrap();

    // Turn 1 and Turn 2 must send an identical system prompt and tools, and Turn 2 must preserve
    // Claude's reasoning.
    {
        let reqs = seen.lock().unwrap();
        assert_eq!(reqs.len(), 2);
        assert_eq!(reqs[0]["messages"][0], reqs[1]["messages"][0]);
        assert_eq!(reqs[0]["tools"], reqs[1]["tools"]);
        // No per-command model tools are added: only `exec` and `delegate` are available.
        let tool_names: Vec<&str> = reqs[0]["tools"]
            .as_array()
            .unwrap()
            .iter()
            .map(|t| t["function"]["name"].as_str().unwrap())
            .collect();
        assert_eq!(tool_names, ["exec", "delegate"]);
        // Turn 2 must forward Claude's `reasoning_details` from Turn 1 without stripping them.
        let r1_msg = &reqs[1]["messages"][3];
        assert!(
            r1_msg["reasoning_details"]
                .as_array()
                .is_some_and(|a| !a.is_empty()),
            "Claude reasoning continuity must be preserved across inventory changes: {r1_msg}"
        );
    }

    // Turn 3 (explicit adoption with `here: true`, that is, `-C`) adopts inventory B.
    let (thread_after_2, _) = journal::read(&thread_dir).unwrap();
    let prev_terms = thread_after_2.terms().cloned().unwrap();
    let third = Terms::next_with_guidance(
        Some(&prev_terms),
        &config,
        "look",
        TermChanges {
            here: true,
            ..TermChanges::default()
        },
        &work,
        inv_b,
    )
    .unwrap();
    let g3 = third.terms.tool_guidance.as_ref().unwrap();
    assert!(g3.contains("- fd (files):"), "{g3}");
    assert!(g3.contains("- ast-grep (search):"), "{g3}");
    assert!(g3.contains("jq -> python3 -m json.tool"), "{g3}");
    assert!(g3.contains("gh, bbedit"), "{g3}");
    execute(
        &third.cfg,
        "op-3",
        RunAction::Say("third question after -C"),
        Some(&thread_dir),
        CrashStep::None,
        CancelBoundary::None,
        RunOptions {
            anchors: Some(&anchors),
            role: Some("look"),
            terms: Some((third.terms.clone(), Some(prev_terms))),
            ..RunOptions::default()
        },
    )
    .unwrap();

    // Every historical request, both before and after `-C`, must still rebuild to its exact
    // `request_sha256`.
    let (final_thread, tail) = journal::read(&thread_dir).unwrap();
    assert_eq!(tail, skein::frame::Tail::Clean);
    let mut checked = 0;
    for (i, rec) in final_thread.records.iter().enumerate() {
        if let Record::Intent {
            effect: Effect::Model(m),
            ..
        } = rec
        {
            let rebuilt = journal::rebuild_request(&final_thread.records, i).unwrap();
            assert_eq!(
                sha256_hex(&rebuilt),
                m.request_sha256,
                "historical request {i} hash must stay unchanged"
            );
            checked += 1;
        }
    }
    assert_eq!(checked, 3);

    // A pre-guidance historical thread (`tool_guidance: None`) must stay `None` on normal
    // continuation.
    let mut legacy_terms = first.terms.clone();
    legacy_terms.tool_guidance = None;
    let continued_legacy = Terms::next_with_guidance(
        Some(&legacy_terms),
        &config,
        "look",
        TermChanges::default(),
        &work,
        inv_b,
    )
    .unwrap();
    assert_eq!(continued_legacy.terms.tool_guidance, None);
    assert!(!continued_legacy.tool_guidance_changed);

    // Role without a view (`talk`) and role with `tool_guidance: false` receive no local tool
    // guidance.
    fs::write(
        config.join("roles/quiet.json"),
        json!({
            "routes": ["claude"],
            "system_prompt": "Quiet.",
            "view": {"read": ["."]},
            "tool_guidance": false
        })
        .to_string(),
    )
    .unwrap();
    let quiet =
        Terms::first_with_guidance(&config, "quiet", TermChanges::default(), &work, inv_b).unwrap();
    assert_eq!(quiet.terms.tool_guidance, None);
    let talk =
        Terms::first_with_guidance(&config, "talk", TermChanges::default(), &work, inv_b).unwrap();
    assert_eq!(talk.terms.tool_guidance, None);
}

#[test]
fn measure_tool_guidance_prompt_overhead() {
    let live = skein::tools::discover_optional_tools();
    let ro = render_tool_guidance(&live, false);
    let rw = render_tool_guidance(&live, true);
    let empty_dir = Dir::new("tool-guidance-empty");
    let none = render_tool_guidance(&discover_optional_tools_in(&[empty_dir.0.as_path()]), false);
    eprintln!(
        "TOOL_GUIDANCE_OVERHEAD: host_ro={} bytes (~{} tokens), host_rw={} bytes (~{} tokens), none={} bytes (~{} tokens)",
        ro.len(),
        ro.len().div_ceil(4),
        rw.len(),
        rw.len().div_ceil(4),
        none.len(),
        none.len().div_ceil(4)
    );
    assert!(ro.len() <= 1400, "ro too large: {} bytes", ro.len());
    assert!(rw.len() <= 1450, "rw too large: {} bytes", rw.len());
    assert!(none.len() <= 600, "none too large: {} bytes", none.len());
}
