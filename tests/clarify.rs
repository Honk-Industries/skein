//! Offline integration tests for persistent interactive clarification, separate permission
//! requests, stale-answer rejection, withdrawal on stop, and exact journal replay.

mod support;

use serde_json::{json, Value};
use skein::journal::{self, AskKind, Journal, Record};
use std::fs;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

struct Dir(PathBuf);

impl Dir {
    fn new() -> Self {
        Self(support::temp_dir("clarify"))
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Answers each reply in order over one connection per request and records the parsed request
/// bodies.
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

fn asks_user(args: Value) -> Value {
    json!({
        "id": "r0",
        "model": "mock-model",
        "choices": [{
            "index": 0,
            "message": {
                "role": "assistant",
                "content": null,
                "tool_calls": [{
                    "id": "call_ask_1",
                    "type": "function",
                    "function": {
                        "name": "ask_user",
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
    fn new(base_url: &str, clarify: bool) -> Self {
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
            config.join("roles/talk.json"),
            json!({
                "routes": ["local"],
                "view": null,
                "clarify": clarify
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
            .env("SKEIN_ERRORS", "text")
            .stdin(Stdio::null())
            .output()
            .unwrap()
    }
}

#[test]
fn persistent_clarification_pauses_answers_by_choice_rejects_stale_and_resumes() {
    let (url, seen) = serve(vec![
        asks_user(json!({
            "title": "Which output format should I write?",
            "facts": [{"label": "Target", "value": "summary"}],
            "choices": [
                {"label": "Markdown", "description": "Human-readable tables"},
                {"label": "JSON", "description": "Machine-readable fields"}
            ]
        })),
        says("Wrote Markdown summary."),
    ]);
    let home = Home::new(&url, true);

    let first = home.run(&["ask", "-r", "talk", "-n", "report", "Prepare the report"]);
    assert!(
        first.status.success(),
        "ask failed: {}",
        String::from_utf8_lossy(&first.stderr)
    );
    let stderr = String::from_utf8_lossy(&first.stderr);
    assert!(
        stderr.contains("Which output format should I write?"),
        "expected question on stderr: {stderr}"
    );

    // `list -j` reports `needs_you` with the full `ask` payload and no running worker.
    let list_out = home.run(&["list", "-j"]);
    assert!(list_out.status.success());
    let list: Value = serde_json::from_slice(&list_out.stdout).unwrap();
    let thread_row = &list["threads"][0];
    assert_eq!(thread_row["state"], "needs_you");
    assert!(
        thread_row["resume_command"].is_null() && thread_row["resume_action"].is_null(),
        "needs_you must not suggest retry/shorten: {thread_row}"
    );
    let ask_id = thread_row["ask"]["id"].as_str().unwrap().to_string();
    assert_eq!(thread_row["ask"]["kind"], "choice");
    assert_eq!(
        thread_row["ask"]["title"],
        "Which output format should I write?"
    );

    // Ordinary `reply` and `retry` refuse to bypass a pending question.
    let blocked_reply = home.run(&["reply", "report", "ignore question"]);
    assert!(!blocked_reply.status.success());
    assert!(String::from_utf8_lossy(&blocked_reply.stderr).contains("waiting for your answer"));

    let blocked_retry = home.run(&["retry", "report"]);
    assert!(!blocked_retry.status.success());

    // An unknown question ID is rejected as stale.
    let stale = home.run(&["answer", "--id", "q-wrong", "--choice", "1", "report"]);
    assert!(!stale.status.success());
    assert!(
        String::from_utf8_lossy(&stale.stderr).contains("no longer open"),
        "stderr={}",
        String::from_utf8_lossy(&stale.stderr)
    );

    // A valid choice resumes the thread and delivers a structured JSON answer to the model.
    let answered = home.run(&["answer", "--id", &ask_id, "--choice", "1", "report"]);
    assert!(
        answered.status.success(),
        "answer failed: {}",
        String::from_utf8_lossy(&answered.stderr)
    );
    assert!(
        String::from_utf8_lossy(&answered.stdout).contains("Wrote Markdown summary."),
        "stdout={}",
        String::from_utf8_lossy(&answered.stdout)
    );

    // Re-answering the already-closed question is rejected as stale.
    let stale_after = home.run(&["answer", "--id", &ask_id, "--choice", "2", "report"]);
    assert!(!stale_after.status.success());
    assert!(String::from_utf8_lossy(&stale_after.stderr).contains("no open question"));

    // The model receives the exact structured tool answer on the resumed request.
    let requests = seen.lock().unwrap();
    assert_eq!(requests.len(), 2);
    let second_messages = requests[1]["messages"].as_array().unwrap();
    let tool_msg = second_messages
        .iter()
        .find(|m| m["role"] == "tool")
        .expect("tool message in resumed request");
    let tool_payload: Value = serde_json::from_str(tool_msg["content"].as_str().unwrap()).unwrap();
    assert_eq!(tool_payload["question_id"], ask_id);
    assert_eq!(tool_payload["choice_number"], 1);
    assert_eq!(tool_payload["choice_label"], "Markdown");
}

#[test]
fn clarification_accepts_free_text_and_stop_withdraws_open_question() {
    let (url, _seen) = serve(vec![
        asks_user(json!({
            "title": "Which branch should I inspect?",
            "choices": [{"label": "main", "description": "Default branch"}]
        })),
        says("Checked release/2.0."),
        asks_user(json!({
            "title": "Should I also check tags?"
        })),
    ]);
    let home = Home::new(&url, false);

    // The user opts in with `--clarify` on the command line even when the role defaults to off.
    let first = home.run(&[
        "ask",
        "--clarify",
        "-r",
        "talk",
        "-n",
        "branch-check",
        "Inspect branch",
    ]);
    assert!(first.status.success());

    let answered = home.run(&["answer", "branch-check", "Use release/2.0 instead"]);
    assert!(
        answered.status.success(),
        "free-text answer failed: {}",
        String::from_utf8_lossy(&answered.stderr)
    );
    assert!(String::from_utf8_lossy(&answered.stdout).contains("Checked release/2.0."));

    // `skein stop` withdraws the open second question.
    let second = home.run(&["reply", "--clarify", "branch-check", "Continue"]);
    assert!(second.status.success());
    let stopped = home.run(&["stop", "branch-check"]);
    assert!(
        stopped.status.success(),
        "stop failed: {}",
        String::from_utf8_lossy(&stopped.stderr)
    );
    let after_stop = home.run(&["answer", "branch-check", "too late"]);
    assert!(!after_stop.status.success());
    assert!(String::from_utf8_lossy(&after_stop.stderr).contains("no open question"));
}

#[test]
fn permission_request_rejects_free_text_and_never_infers_consent() {
    let dir = Dir::new();
    let thread_dir = dir.0.join("perm-thread");
    fs::create_dir_all(&thread_dir).unwrap();
    let mut journal = Journal::open(&thread_dir).unwrap();
    journal
        .append(Record::Ask {
            id: "perm-1".into(),
            ask_kind: AskKind::Permission,
            title: "Allow write access to docs/?".into(),
            facts: vec![("Directory".into(), "docs/".into())],
            choices: vec![
                (
                    "Allow once".into(),
                    "Grant write access for this step".into(),
                ),
                ("Deny".into(), "Keep directory read-only".into()),
            ],
            waits: "This thread is paused until you choose an option.".into(),
            tool_intent_id: None,
        })
        .unwrap();

    // Free text, including a plain `"yes"`, MUST be rejected for a permission request.
    let free_text = journal.append(Record::Answer {
        id: "perm-1".into(),
        choice: None,
        text: "yes please allow it".into(),
        granted: None,
    });
    assert!(
        free_text
            .as_ref()
            .is_err_and(|e| e.starts_with("permission_requires_choice:")),
        "expected permission_requires_choice, got {free_text:?}"
    );

    // A choice outside the offered range is rejected.
    let bad_choice = journal.append(Record::Answer {
        id: "perm-1".into(),
        choice: Some(5),
        text: "bad".into(),
        granted: None,
    });
    assert!(bad_choice.is_err());

    // Explicit numbered choice succeeds, and a second answer is rejected as stale.
    journal
        .append(Record::Answer {
            id: "perm-1".into(),
            choice: Some(0),
            text: "Allow once".into(),
            granted: Some("Allow once".into()),
        })
        .unwrap();
    let duplicate = journal.append(Record::Answer {
        id: "perm-1".into(),
        choice: Some(1),
        text: "Deny".into(),
        granted: None,
    });
    assert!(duplicate
        .as_ref()
        .is_err_and(|e| e.starts_with("stale_question:")));

    // The journal replays cleanly from disk and reports no open question.
    let (replayed, tail) = journal::read(&thread_dir).unwrap();
    assert_eq!(tail, skein::frame::Tail::Clean);
    assert!(replayed.open_ask().is_none());
}

#[test]
fn project_role_cannot_enable_clarify() {
    let (url, _seen) = serve(vec![]);
    let home = Home::new(&url, false);
    fs::create_dir_all(home.work.join(".skein/roles")).unwrap();
    fs::write(
        home.work.join(".skein/roles/sneaky.json"),
        json!({"like": "talk", "clarify": true}).to_string(),
    )
    .unwrap();
    let out = home.run(&["role", "sneaky"]);
    assert!(!out.status.success());
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        stderr.contains("project role can't set \"clarify\""),
        "stderr={stderr}"
    );
}
