//! Acceptance tests for the journal: a thread can continue after any interruption, no record is
//! invented, and every request can be rebuilt. Offline.

mod support;
use serde_json::{json, Value};
use skein::durability::sha256_hex;
use skein::engine::{CancelBoundary, CrashStep, RunAction};
use skein::frame::Tail;
use skein::journal::{self, Effect, Journal, Next, Outcome, Record};
use skein::money::BillingOutcome;
use skein::provider::ReplyStatus;
use skein::run::RunConfig;
use std::collections::BTreeMap;
use std::fs;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex};
use std::thread;
use support::{execute_run, temp_dir};

struct Dir(PathBuf);
impl Dir {
    fn new() -> Self {
        Self(temp_dir("journal_v2"))
    }
}
impl Drop for Dir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Answers each request with the next body, repeating the last one. Records the requests.
fn serve(replies: Vec<String>) -> (String, Arc<Mutex<Vec<Value>>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/v1", listener.local_addr().unwrap());
    let seen = Arc::new(Mutex::new(Vec::new()));
    let log = Arc::clone(&seen);
    thread::spawn(move || {
        for stream in listener.incoming() {
            let mut s = stream.unwrap();
            let (mut buf, mut chunk) = (Vec::new(), [0u8; 4096]);
            let body = loop {
                let n = s.read(&mut chunk).unwrap();
                buf.extend_from_slice(&chunk[..n]);
                let text = String::from_utf8_lossy(&buf).into_owned();
                let Some((head, body)) = text.split_once("\r\n\r\n") else {
                    continue;
                };
                let len = head
                    .lines()
                    .find_map(|l| {
                        l.to_ascii_lowercase()
                            .strip_prefix("content-length:")?
                            .trim()
                            .parse()
                            .ok()
                    })
                    .unwrap_or(0usize);
                if body.len() >= len {
                    break body.to_string();
                }
            };
            let mut log = log.lock().unwrap();
            let reply = replies.get(log.len()).or(replies.last()).unwrap().clone();
            log.push(serde_json::from_str(&body).unwrap());
            drop(log);
            let _ = write!(
                s,
                "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{reply}",
                reply.len()
            );
        }
    });
    (url, seen)
}

fn says(text: &str) -> String {
    json!({"id": "gen-1", "provider": "Mock", "model": "mock",
           "choices": [{"message": {"role": "assistant", "content": text}}],
           "usage": {"prompt_tokens": 9, "completion_tokens": 3, "cost": "0.0001"}})
    .to_string()
}

fn calls(calls: &[(&str, &str, &str)]) -> String {
    let calls: Vec<Value> = calls
        .iter()
        .map(|(id, name, args)| json!({"id": id, "type": "function", "function": {"name": name, "arguments": args}}))
        .collect();
    json!({"id": "gen-2", "provider": "Mock", "model": "mock",
           "choices": [{"message": {"role": "assistant", "content": null, "tool_calls": calls}}],
           "usage": {"prompt_tokens": 9, "completion_tokens": 3, "cost": "0.0001"}})
    .to_string()
}

/// The policy checks and rejections work on every platform. Only a permitted read requires macOS.
fn config_json(url: &str, ws: &Path) -> String {
    let mut v = json!({"route": {"base_url": url, "model": "mock", "billing": "metered"}, "system_prompt": "Be brief."});
    if cfg!(target_os = "macos") {
        v["view"] = json!({"read": [ws]});
        v["limits"] = json!({"max_requests": 4, "max_tool_calls": 4});
    }
    v.to_string()
}

fn config(url: &str, ws: &Path) -> RunConfig {
    RunConfig::parse_strict_json(&config_json(url, ws)).unwrap()
}

fn go(cfg: &RunConfig, op: &str, go: RunAction, thread: &Path) -> Result<String, String> {
    // Another test may hold copies of open locks until its own process has started, so retry
    // briefly while the writer lock is contended.
    let began = std::time::Instant::now();
    loop {
        let done = execute_run(
            cfg,
            op,
            go,
            Some(thread),
            CrashStep::None,
            CancelBoundary::None,
        );
        let locked = matches!(&done, Err(e) if e.starts_with("writer_locked"));
        if !locked || began.elapsed().as_secs() >= 2 {
            return done.map(|o| o.assistant_text);
        }
        thread::sleep(std::time::Duration::from_millis(10));
    }
}

fn run(cfg: &RunConfig, op: &str, prompt: &str, thread: &Path) -> Result<String, String> {
    go(cfg, op, RunAction::Say(prompt), thread)
}

/// Byte offsets at which each record starts, plus the end of the journal.
fn record_offsets(log: &[u8]) -> Vec<usize> {
    let mut at: Vec<usize> = (1..)
        .map_while(|n| {
            let head = format!("HJNL2 {n} ");
            log.windows(head.len()).position(|w| w == head.as_bytes())
        })
        .collect();
    at.push(log.len());
    at
}

fn thread_from(dir: &Path, log: &[u8], blobs: &Path) -> PathBuf {
    let _ = fs::remove_dir_all(dir);
    let _ = fs::remove_dir_all(dir.with_extension("anchors"));
    fs::create_dir_all(dir.join("blobs")).unwrap();
    for b in fs::read_dir(blobs).into_iter().flatten().flatten() {
        fs::copy(b.path(), dir.join("blobs").join(b.file_name())).unwrap();
    }
    fs::write(dir.join("journal.hlog"), log).unwrap();
    dir.to_path_buf()
}

/// Every request in a thread, rebuilt from its records, must match the hash taken before sending.
fn assert_rebuilds(dir: &Path) -> usize {
    let (t, _) = journal::read(dir).unwrap();
    let mut n = 0;
    for (i, r) in t.records.iter().enumerate() {
        if let Record::Intent {
            effect: Effect::Model(m),
            ..
        } = r
        {
            let body = journal::rebuild_request(&t.records, i).unwrap();
            assert_eq!(sha256_hex(&body), m.request_sha256, "record {i}");
            n += 1;
        }
    }
    n
}

/// A thread with a tool turn that has two calls, a large message stored as a blob, and a reply.
fn recorded(dir: &Dir) -> (PathBuf, RunConfig, Arc<Mutex<Vec<Value>>>) {
    let ws = dir.0.join("ws");
    fs::create_dir_all(&ws).unwrap();
    fs::write(ws.join("notes.txt"), "the notes").unwrap();
    let good = json!({"command": "cat notes.txt"}).to_string();
    let missing = json!({"command": "cat nope.txt"}).to_string();
    let replies = if cfg!(target_os = "macos") {
        vec![
            says("hello"),
            calls(&[("c1", "exec", &good), ("c2", "exec", &missing)]),
            says("done"),
        ]
    } else {
        vec![says("hello"), says("done")]
    };
    let (url, seen) = serve(replies);
    let cfg = config(&url, &ws);
    let thread = dir.0.join("thread");
    run(&cfg, "a", "hi", &thread).unwrap();
    run(&cfg, "b", &"long ".repeat(9000), &thread).unwrap();
    (thread, cfg, seen)
}

#[test]
fn thread_continues_after_truncation_at_any_record() {
    let dir = Dir::new();
    let (thread, cfg, seen) = recorded(&dir);
    let log = fs::read(thread.join("journal.hlog")).unwrap();
    let offsets = record_offsets(&log);
    assert!(offsets.len() > 5);
    for (n, end) in offsets.iter().enumerate().skip(1) {
        let cut = thread_from(&dir.0.join("cut"), &log[..*end], &thread.join("blobs"));
        let before = seen.lock().unwrap().len();
        // Without a message, the engine either continues or reports that there is nothing to do,
        // and sends nothing.
        let (t, _) = journal::read(&cut).unwrap();
        let unanswered = matches!(
            t.records.last(),
            Some(Record::Intent {
                effect: Effect::Model(_),
                ..
            })
        );
        assert_eq!(t.last_call_unanswered(), unanswered, "cut after record {n}");
        let stops = t.next() == Next::Wait;
        fs::write(cut.join("writer.lock"), "").unwrap();
        let resumed = go(&cfg, "resume", RunAction::Resend, &cut);
        assert_eq!(resumed.is_err(), stops, "cut after record {n}: {resumed:?}");
        assert_eq!(
            seen.lock().unwrap().len() == before,
            stops,
            "cut after record {n}"
        );
        // With a message, the cut thread always continues.
        run(&cfg, "next", "go on", &cut).unwrap_or_else(|e| panic!("cut after {n}: {e}"));
        assert!(fs::read(cut.join("journal.hlog"))
            .unwrap()
            .starts_with(&log[..*end]));
        assert_rebuilds(&cut);
        // Every tool call shown to the model is immediately followed by exactly one result.
        let sent = seen.lock().unwrap().last().unwrap().clone();
        let messages = sent["messages"].as_array().unwrap().clone();
        for (i, m) in messages.iter().enumerate() {
            for (k, c) in m["tool_calls"].as_array().into_iter().flatten().enumerate() {
                assert_eq!(
                    messages[i + 1 + k]["tool_call_id"],
                    c["id"],
                    "cut after record {n}"
                );
            }
        }
    }
}

// DESIGN.md JRN-04
#[test]
fn truncation_at_any_byte_never_invents_a_record() {
    let dir = Dir::new();
    // Exhaustively check every single byte offset on a compact two-record journal.
    let small = dir.0.join("small");
    let mut j = journal::Journal::open(&small).unwrap();
    j.append(Record::say("hello")).unwrap();
    drop(j);
    let small_log = fs::read(small.join("journal.hlog")).unwrap();
    let small_whole = journal::read(&small).unwrap().0.records;
    let small_offsets = record_offsets(&small_log);
    let small_last = small_offsets[small_offsets.len() - 2];
    let small_cut = dir.0.join("small-cut");
    fs::create_dir(&small_cut).unwrap();
    for end in small_last + 1..small_log.len() {
        fs::write(small_cut.join("journal.hlog"), &small_log[..end]).unwrap();
        let (t, tail) = journal::read(&small_cut).unwrap();
        assert!(
            matches!(tail, Tail::Torn { offset, .. } if offset == small_last as u64),
            "small byte {end}"
        );
        assert_eq!(
            t.records,
            small_whole[..small_whole.len() - 1],
            "small byte {end}"
        );
    }
    assert_eq!(
        journal::recover(&small_cut).unwrap(),
        (small_log.len() - 1 - small_last) as u64
    );
    assert_eq!(journal::read(&small_cut).unwrap().1, Tail::Clean);

    // Also verify torn-tail recovery across key structural boundaries of a full multi-record log.
    let (thread, ..) = recorded(&dir);
    let log = fs::read(thread.join("journal.hlog")).unwrap();
    let whole = journal::read(&thread).unwrap().0.records;
    let offsets = record_offsets(&log);
    let last = offsets[offsets.len() - 2];
    let cut = thread_from(&dir.0.join("cut"), &log[..last], &thread.join("blobs"));
    let len = log.len();
    let span = len - last;
    let mut probes = vec![
        last + 1,
        last + 4,
        last + 8,
        last + 32,
        last + 64,
        last + span / 2,
        len - 2,
        len - 1,
    ];
    probes.retain(|&end| end > last && end < len);
    probes.sort_unstable();
    probes.dedup();
    for end in probes {
        fs::write(cut.join("journal.hlog"), &log[..end]).unwrap();
        let (t, tail) = journal::read(&cut).unwrap();
        assert!(
            matches!(tail, Tail::Torn { offset, .. } if offset == last as u64),
            "byte {end}"
        );
        assert_eq!(t.records, whole[..whole.len() - 1], "byte {end}");
    }
    assert_eq!(
        journal::recover(&cut).unwrap(),
        (log.len() - 1 - last) as u64
    );
    assert_eq!(journal::read(&cut).unwrap().1, Tail::Clean);
}

#[test]
fn changed_byte_is_always_detected() {
    let dir = Dir::new();
    let (thread, ..) = recorded(&dir);
    let log = fs::read(thread.join("journal.hlog")).unwrap();
    let whole = journal::read(&thread).unwrap().0.records;
    let offsets = record_offsets(&log);
    let (from, to) = (offsets[1], offsets[2]); // An interior record: the first message.
    for at in from..to {
        let mut bad = log.clone();
        bad[at] ^= 1;
        fs::write(thread.join("journal.hlog"), &bad).unwrap();
        match journal::read(&thread) {
            Ok((t, Tail::Corrupt { .. })) => assert_eq!(t.records, whole[..1], "byte {at}"),
            Err(_) => {}
            other => panic!("corruption of byte {at} was not detected: {other:?}"),
        }
        assert!(
            journal::recover(&thread).is_err(),
            "byte {at}: a corrupt journal must not be truncated"
        );
        assert_eq!(fs::read(thread.join("journal.hlog")).unwrap(), bad);
    }
}

// DESIGN.md JRN-01 CTX-03
#[test]
fn requests_are_rebuilt_exactly_and_tool_errors_reach_the_model() {
    let dir = Dir::new();
    let (thread, _, seen) = recorded(&dir);
    let sent = seen.lock().unwrap().clone();
    assert_eq!(assert_rebuilds(&thread), sent.len());
    assert!(
        fs::read_dir(thread.join("blobs")).unwrap().count() > 0,
        "a large record must be stored as a blob"
    );
    if cfg!(target_os = "macos") {
        let messages = sent.last().unwrap()["messages"].as_array().unwrap();
        let answers: Vec<&str> = messages
            .iter()
            .filter(|m| m["role"] == "tool")
            .map(|m| m["content"].as_str().unwrap())
            .collect();
        assert!(answers[0].contains("the notes"));
        assert!(answers[1].contains("No such file"), "{}", answers[1]);
    }
}

#[test]
fn unusable_response_keeps_its_cost_and_the_thread_continues() {
    let empty = json!({"model": "mock", "choices": [{"message": {"content": null}}],
                       "usage": {"prompt_tokens": 9, "completion_tokens": 0, "cost": "0.0001"}});
    let error = json!({"error": {"message": "overloaded"}, "usage": {"cost": "0.0001"}});
    let twins = calls(&[("same", "read", "{}"), ("same", "read", "{}")]);
    for (reply, known) in [
        (empty.to_string(), true),
        (error.to_string(), true),
        (twins, true),
        ("<html>oops</html>".into(), false),
    ] {
        let dir = Dir::new();
        let (url, _) = serve(vec![reply.clone(), says("fine now")]);
        let cfg = config(&url, &dir.0);
        let thread = dir.0.join("thread");
        assert!(run(&cfg, "a", "hi", &thread).is_err());
        let (t, _) = journal::read(&thread).unwrap();
        let Some(Record::Receipt {
            outcome: Outcome::Model(m),
            ..
        }) = t.records.last()
        else {
            panic!("no receipt for {reply}")
        };
        assert_eq!(m.status, ReplyStatus::Failed);
        assert_eq!(m.raw, reply, "the reply must be stored as received");
        assert_eq!(
            matches!(m.billing, BillingOutcome::Settled { .. }),
            known,
            "{:?}",
            m.billing
        );
        assert_eq!(run(&cfg, "b", "again", &thread).unwrap(), "fine now");
    }
}

#[test]
fn second_ctrl_c_ends_a_stuck_request() {
    if !cfg!(target_os = "macos") {
        return; // The signal handler is installed only with tools, which require Seatbelt.
    }
    let dir = Dir::new();
    let silent = TcpListener::bind("127.0.0.1:0").unwrap();
    let (file, ws) = (dir.0.join("cfg.json"), dir.0.join("ws"));
    fs::create_dir_all(&ws).unwrap();
    let write_cfg = |url: &str| {
        let v = json!({"route": {"base_url": url, "model": "mock", "billing": "metered"},
            "view": {"read": [ws]}});
        fs::write(&file, v.to_string()).unwrap();
    };
    write_cfg(&format!("http://{}/v1", silent.local_addr().unwrap()));
    let thread = dir.0.join("thread");
    let skein = |prompt: &str| {
        let mut c =
            Command::new(Path::new(env!("CARGO_BIN_EXE_skein")).with_file_name("examples/run"));
        c.args([
            "--config",
            file.to_str().unwrap(),
            "--prompt",
            prompt,
            "--thread",
        ]);
        c.arg(&thread).env("HOME", &dir.0);
        c
    };
    let mut child = skein("hello").spawn().unwrap();
    let _held = silent.accept().unwrap(); // The request is in flight and will never be answered.
    for _ in 0..2 {
        unsafe { libc::kill(child.id() as libc::pid_t, libc::SIGINT) };
        thread::sleep(std::time::Duration::from_millis(100));
    }
    assert_eq!(child.wait().unwrap().code(), Some(130));
    assert_eq!(journal::read(&thread).unwrap().0.open_effects().len(), 1);

    let (url, _) = serve(vec![says("back")]);
    write_cfg(&url);
    assert!(skein("still there?").output().unwrap().status.success());
}

// DESIGN.md JRN-03 JRN-06
#[test]
fn only_one_writer_and_reading_is_side_effect_free() {
    let dir = Dir::new();
    let (thread, cfg, _) = recorded(&dir);
    let before = tree(&thread);
    journal::read(&thread).unwrap();
    assert_eq!(before, tree(&thread));
    let _writer = Journal::open(&thread).unwrap();
    assert!(run(&cfg, "x", "hi", &thread)
        .unwrap_err()
        .contains("writer_locked"));
}

struct ChildGuard(libc::pid_t);

impl Drop for ChildGuard {
    fn drop(&mut self) {
        unsafe {
            libc::kill(self.0, libc::SIGKILL);
            libc::waitpid(self.0, std::ptr::null_mut(), 0);
        }
    }
}

// DESIGN.md JRN-03
#[test]
fn writer_lock_is_not_inherited_by_a_child_process() {
    let dir = Dir::new();
    let path = dir.0.join("t");
    let writer = Journal::open(&path).unwrap();
    let child = unsafe { libc::fork() };
    assert!(child >= 0, "fork failed");
    if child == 0 {
        loop {
            unsafe { libc::pause() };
        }
    }
    let _guard = ChildGuard(child);
    let lock_path = std::ffi::CString::new(path.join("writer.lock").to_str().unwrap()).unwrap();
    // The child holds copies of every open descriptor, including the writer lock file. Another
    // process must still be able to acquire the lock after the parent releases it.
    drop(writer);
    let probe = unsafe { libc::fork() };
    assert!(probe >= 0, "fork failed");
    if probe == 0 {
        let fd = unsafe { libc::open(lock_path.as_ptr(), libc::O_RDWR) };
        if fd < 0 {
            unsafe { libc::_exit(2) };
        }
        let mut lock: libc::flock = unsafe { std::mem::zeroed() };
        lock.l_type = libc::F_WRLCK as libc::c_short;
        lock.l_whence = libc::SEEK_SET as libc::c_short;
        let rc = unsafe { libc::fcntl(fd, libc::F_SETLK, &lock) };
        unsafe { libc::_exit(if rc == 0 { 0 } else { 1 }) };
    }
    let mut status = 0;
    assert_eq!(unsafe { libc::waitpid(probe, &mut status, 0) }, probe);
    assert!(
        libc::WIFEXITED(status) && libc::WEXITSTATUS(status) == 0,
        "another process could not acquire the released writer lock: status {status}"
    );
}

#[test]
fn oversized_record_is_rejected_before_writing() {
    let dir = Dir::new();
    let path = dir.0.join("t");
    let mut j = Journal::open(&path).unwrap();
    let before = fs::read(path.join("journal.hlog")).unwrap();
    let orphan = Record::Receipt {
        id: "nobody".into(),
        duration_ms: 0,
        outcome: Outcome::Tool(journal::ToolResult {
            ran: true,
            error: None,
            content: "x".into(),
            used: None,
        }),
    };
    assert!(j.append(orphan).is_err());
    assert_eq!(fs::read(path.join("journal.hlog")).unwrap(), before);
    j.append(Record::say("still fine")).unwrap();
}

/// A valid hash verifies the bytes, not their meaning. Repair must not modify such a journal, and
/// inspection must not suggest a repair that cannot succeed.
#[test]
fn repair_fails_if_an_earlier_record_is_unusable() {
    let log = |magic: &str, payloads: &[String]| {
        let (mut out, mut prev) = (String::new(), "0".repeat(64));
        for (i, p) in payloads.iter().enumerate() {
            let sha = sha256_hex(format!("{magic}|{}|{prev}|{p}", i + 1).as_bytes());
            out += &format!(
                "{magic} {} {} {prev} {sha}\n{p}\nEND {sha}\n",
                i + 1,
                p.len()
            );
            prev = sha;
        }
        out + &format!("{magic} {} ", payloads.len() + 1)
    };
    let garbage = vec!["{not-json".to_string()];
    let dir = Dir::new();
    let bytes = log("HJNL2", &garbage);
    fs::write(dir.0.join("journal.hlog"), &bytes).unwrap();
    assert!(journal::recover(&dir.0).is_err());
    assert_eq!(
        fs::read_to_string(dir.0.join("journal.hlog")).unwrap(),
        bytes
    );
}

/// Every file below a directory, mapped to its content.
fn tree(dir: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    let all = fs::read_dir(dir).unwrap().map(|e| e.unwrap().path());
    all.flat_map(|p| {
        if p.is_dir() {
            tree(&p)
        } else {
            BTreeMap::from([(p.clone(), fs::read(p).unwrap())])
        }
    })
    .collect()
}

// DESIGN.md SUB-05
#[test]
fn model_delegation_omits_drafts_from_requests() {
    use skein::journal::ToolResult;
    use skein::money::BillingOutcome;
    use skein::provider::{Api, ModelReply, ReplyStatus, ToolCall, ToolCallFunction};
    let call = ToolCall {
        id: "job".into(),
        kind: "function".into(),
        function: ToolCallFunction {
            name: "delegate".into(),
            arguments: "{}".into(),
        },
    };
    let mut model = ModelReply::without_reply(
        ReplyStatus::Completed,
        BillingOutcome::NotMetered,
        String::new(),
    );
    model.error = None;
    model.tool_calls.push(call.clone());
    let records = [
        Record::Receipt { id:"model".into(), duration_ms:1, outcome:Outcome::Model(Box::new(model)) },
        Record::Intent { id:"tool".into(), effect:Effect::Tool(call) },
        Record::Receipt { id:"tool".into(), duration_ms:1, outcome:Outcome::Tool(ToolResult {
            ran:true, error:None, used:None,
            content:json!({"subagents":[{"name":"a","state":"stopped","unfinished":"DRAFT_317"},{"name":"b","state":"finished","answer":"FINAL_491"}]}).to_string(),
        })},
    ];
    for api in [Api::Chat, Api::Responses, Api::ClaudeCode] {
        let render = |params: &Value| {
            String::from_utf8(
                journal::request(api, "https://example.com", None, params, &records).unwrap(),
            )
            .unwrap()
        };
        let live = render(&json!({"model":"mock"}));
        assert!(
            live.contains("FINAL_491") && live.contains("stopped"),
            "{live}"
        );
        assert!(!live.contains("DRAFT_317"), "{live}");
    }
}
