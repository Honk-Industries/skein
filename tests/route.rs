//! The allowed destinations of requests, the key they use, and the responses that are accepted.
//! Offline: every request is sent to a mock on this computer.

mod support;
use serde_json::{json, Value};
use skein::credential::read_key;
use skein::engine::{CancelBoundary, CrashStep, RunAction, RunOutcome};
use skein::journal::{self, Outcome, Record};
use skein::money::BillingOutcome;
use skein::provider::{explain_restriction, refused_cost, Api, ReplyStatus};
use skein::run::RunConfig;
use std::fs;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::os::unix::fs::{symlink, PermissionsExt};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::thread;
use support::{execute_run, temp_dir};

struct Dir(PathBuf);
impl Dir {
    fn new() -> Self {
        Self(temp_dir("route"))
    }
    fn file(&self, name: &str, mode: u32, content: &str) -> PathBuf {
        let p = self.0.join(name);
        fs::write(&p, content).unwrap();
        fs::set_permissions(&p, fs::Permissions::from_mode(mode)).unwrap();
        p
    }
}
impl Drop for Dir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Answers each request with the next (content type, body), repeating the last. Records complete
/// requests, including headers.
fn serve(replies: Vec<(&'static str, String)>) -> (String, Arc<Mutex<Vec<String>>>) {
    serve_status(200, replies)
}

fn serve_status(
    status: u16,
    replies: Vec<(&'static str, String)>,
) -> (String, Arc<Mutex<Vec<String>>>) {
    serve_each(
        replies
            .into_iter()
            .map(|(kind, body)| (format!("{status} X\r\ncontent-type: {kind}"), body))
            .collect(),
    )
}

/// Responses with a status and headers.
fn serve_each(replies: Vec<(String, String)>) -> (String, Arc<Mutex<Vec<String>>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/v1", listener.local_addr().unwrap());
    let seen = Arc::new(Mutex::new(Vec::new()));
    let log = Arc::clone(&seen);
    thread::spawn(move || {
        for stream in listener.incoming() {
            let mut s = stream.unwrap();
            let (mut buf, mut chunk) = (Vec::new(), [0u8; 4096]);
            loop {
                let n = s.read(&mut chunk).unwrap();
                buf.extend_from_slice(&chunk[..n]);
                let text = String::from_utf8_lossy(&buf);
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
                    break;
                }
            }
            let mut log = log.lock().unwrap();
            let (head, body) = replies.get(log.len()).or(replies.last()).unwrap();
            log.push(String::from_utf8(buf).unwrap());
            let _ = write!(
                s,
                "HTTP/1.1 {head}\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
                body.len()
            );
        }
    });
    (url, seen)
}

fn body_of(request: &str) -> Value {
    serde_json::from_str(request.split_once("\r\n\r\n").unwrap().1).unwrap()
}

fn reply(model: &str, text: &str) -> (&'static str, String) {
    let v = json!({"model": model,
        "choices": [{"message": {"content": text}, "finish_reason": "stop"}],
        "usage": {"prompt_tokens": 9, "completion_tokens": 3, "cost": "0.0001"}});
    ("application/json", v.to_string())
}

/// A stream of these chunks, followed by the usage and the end marker.
fn stream(chunks: &[Value]) -> (&'static str, String) {
    let usage = json!({"model": "mock", "choices": [],
        "usage": {"prompt_tokens": 9, "completion_tokens": 3, "cost": "0.0001"}});
    let mut out = String::new();
    for c in chunks.iter().chain([&usage]) {
        out += &format!("data: {c}\n\n");
    }
    ("text/event-stream", out + "data: [DONE]\n\n")
}

fn delta(delta: Value, finish: Value) -> Value {
    json!({"model": "mock", "choices": [{"index": 0, "delta": delta, "finish_reason": finish}]})
}

fn with_view(mut cfg: Value, folder: &Path) -> Value {
    cfg["view"] = json!({"read": [folder]});
    cfg["limits"] = json!({"max_requests": 4, "max_tool_calls": 4});
    cfg
}

fn ask(cfg: &Value, op: &str, thread: &Path) -> Result<RunOutcome, String> {
    let cfg = RunConfig::parse_strict_json(&cfg.to_string())?;
    execute_run(
        &cfg,
        op,
        RunAction::Say("hi"),
        Some(thread),
        CrashStep::None,
        CancelBoundary::None,
    )
}

fn last_reply(thread: &Path) -> skein::provider::ModelReply {
    let (t, _) = journal::read(thread).unwrap();
    match t.records.last() {
        Some(Record::Receipt {
            outcome: Outcome::Model(m),
            ..
        }) => *m.clone(),
        other => panic!("not a model receipt: {other:?}"),
    }
}

// DESIGN.md REQ-04
#[test]
fn route_requires_an_address_and_billing_type() {
    let key = "/keys/provider";
    let pinned = json!({"base_url": "https://openrouter.ai/api/v1", "model": "m",
        "billing": "metered", "credential_file": key,
        "provider_only": ["cloudflare"], "expected_response_provider": "Cloudflare"});
    let change = |pairs: &[(&str, Value)]| {
        let mut r = pinned.clone();
        for (k, v) in pairs {
            match v {
                Value::Null => drop(r.as_object_mut().unwrap().remove(*k)),
                v => r[*k] = v.clone(),
            }
        }
        RunConfig::parse_strict_json(&json!({"route": r}).to_string()).map(|_| ())
    };
    let other = |url: &str| ("base_url", json!(url));
    assert_eq!(change(&[]), Ok(()));
    // Only OpenRouter receives the name of the program, without a public page about it.
    let told = |url: &str| {
        let mut r = pinned.clone();
        r["base_url"] = json!(url);
        let cfg = RunConfig::parse_strict_json(&json!({"route": r}).to_string()).unwrap();
        skein::provider::attribution(&cfg.route)
    };
    // OpenRouter may add a date to the model name, which is still the same model. Other providers
    // do not.
    let is = |url: &str, answered: &str| {
        let mut r = pinned.clone();
        r["base_url"] = json!(url);
        RunConfig::parse_strict_json(&json!({"route": r}).to_string())
            .unwrap()
            .route
            .is_model(answered)
    };
    let there = "https://openrouter.ai/api/v1";
    assert!(is(there, "m") && is(there, "m-20261221") && is("https://provider.example/v1", "m"));
    assert!(!is("https://provider.example/v1", "m-20261221"));
    for other in [
        "",
        "m-",
        "m-mini",
        "m-2026122",
        "m-20261221-x",
        "m20261221",
        "n",
    ] {
        assert!(!is(there, other), "{other}");
    }
    let names = told(there);
    assert!(
        names.contains(&("X-OpenRouter-Title", "Skein"))
            && names.contains(&("X-OpenRouter-App-Visibility", "hidden"))
    );
    assert!(
        told("https://provider.example/v1").is_empty()
            && told("https://openrouter.ai.example/v1").is_empty()
    );
    assert_eq!(
        change(&[
            other("https://provider.example/v1"),
            ("provider_only", Value::Null)
        ]),
        Ok(())
    );
    let local = [other("http://127.0.0.1:9/v1"), ("billing", json!("local"))];
    assert_eq!(change(&local), Ok(()));
    assert_eq!(
        change(&[
            ("reasoning_effort", json!("low")),
            ("efforts", json!(["low"]))
        ]),
        Ok(())
    );

    for (pairs, why) in [
        (vec![("billing", Value::Null)], "missing field `billing`"),
        (vec![("billing", json!("free"))], "unknown variant"),
        (vec![("billing", json!("local"))], "requires a loopback"),
        (vec![other("http://provider.example/v1")], "https"),
        (vec![other("https:///v1")], "must contain a host"),
        (vec![("provider_only", json!([" "]))], "blank"),
        (vec![("expected_response_provider", json!(""))], "blank"),
        (vec![("expected_response_model", json!(""))], "blank"),
        (vec![("reasoning_effort", json!("LOW"))], "simple word"),
        (
            vec![
                other("https://provider.example/v1"),
                ("provider_only", Value::Null),
                ("reasoning_effort", json!("low")),
            ],
            "requires route.efforts",
        ),
        (vec![("credential_file", Value::Null)], "credential_file"),
        (
            vec![("credential_file", json!("keys/provider"))],
            "absolute",
        ),
        (vec![("provider_only", Value::Null)], "provider_only"),
        (
            vec![
                other("https://provider.example/v1"),
                ("provider_only", Value::Null),
                ("prompt_cache", json!(true)),
            ],
            "prompt_cache",
        ),
        (
            vec![("expected_response_provider", Value::Null)],
            "expected_response_provider",
        ),
        (
            vec![
                other("https://OpenRouter.ai:443/v1"),
                ("provider_only", Value::Null),
            ],
            "provider_only",
        ),
        (
            vec![
                other("https://openrouter.ai./v1"),
                ("provider_only", Value::Null),
            ],
            "provider_only",
        ),
        (vec![("api_key_env", json!("KEY"))], "unknown field"),
        (vec![("allow_fallbacks", json!(false))], "unknown field"),
        (
            vec![("verified_free_or_local", json!(true))],
            "unknown field",
        ),
    ] {
        let err = change(&pairs).expect_err(why);
        assert!(err.contains(why), "{pairs:?}: {err}");
    }
    // Notations that a different URL parser would interpret as openrouter.ai, or as a different
    // host.
    for odd in [
        "https://openrouter%2eai/api/v1",
        "https://openrouter.ai\t/api/v1",
        "https://openrouter.ai\n/api/v1",
        "https://openrouter.ai\\../api/v1",
        "https://openrouter\u{3002}ai/api/v1",
        "https://open\u{ad}router.ai/api/v1",
        "https://user@provider.example/v1",
        "https://provider.example/v1?x=y",
        "https://provider.example/v1/../v2",
        "http://127.0.0.1\\@provider.example/v1",
    ] {
        let err = change(&[other(odd), ("provider_only", Value::Null)]).expect_err(odd);
        assert!(err.contains("simple path"), "{odd:?}: {err}");
    }
}

// DESIGN.md CMD-06
#[test]
fn key_file_must_be_private_and_contain_one_key() {
    let dir = Dir::new();
    let good = dir.file("good", 0o600, "sk-secret\n");
    assert_eq!(read_key(good.to_str().unwrap()).unwrap(), "sk-secret");

    symlink(&good, dir.0.join("link")).unwrap();
    let pipe = std::ffi::CString::new(dir.0.join("pipe").to_str().unwrap()).unwrap();
    assert_eq!(unsafe { libc::mkfifo(pipe.as_ptr(), 0o600) }, 0);
    dir.file("group", 0o640, "sk-secret");
    dir.file("world", 0o604, "sk-secret");
    dir.file("empty", 0o600, " \n");
    dir.file("two", 0o600, "sk-secret\nsk-other");
    dir.file("huge", 0o600, &"k".repeat(70_000));
    dir.file("short", 0o600, "sk-1234");
    dir.file("quoted", 0o600, "\"sk-secret\"");
    for name in [
        "short", "quoted", "link", "pipe", "group", "world", "empty", "two", "huge", "missing", ".",
    ] {
        let err = read_key(dir.0.join(name).to_str().unwrap()).expect_err(name);
        assert!(!err.contains("sk-"), "{name}: {err}");
    }
}

// DESIGN.md CMD-06
#[test]
fn key_is_sent_only_to_the_provider_and_never_stored() {
    let dir = Dir::new();
    let key = dir.file("key.txt", 0o600, "sk-secret\n");
    let read_it = json!({"model": "mock", "choices": [{"message": {"content": null, "tool_calls": [
        {"id": "a", "type": "function", "function": {"name": "exec",
            "arguments": json!({"command": format!("cat {}", key.display())}).to_string()}}]}}],
        "usage": {"prompt_tokens": 9, "completion_tokens": 3, "cost": "0.0001"}});
    let (url, seen) = serve(vec![
        ("application/json", read_it.to_string()),
        reply("mock", "done"),
    ]);
    let route = json!({"route": {"base_url": url, "model": "mock", "billing": "metered",
        "credential_file": key}});
    let thread = dir.0.join("thread");
    // The model requests the key file itself, which is in a readable directory.
    let cfg = if cfg!(target_os = "macos") {
        with_view(route, &dir.0)
    } else {
        route
    };
    let result = ask(&cfg, "a", &thread);

    let seen = seen.lock().unwrap();
    assert!(
        seen[0].contains("Authorization: Bearer sk-secret\r\n"),
        "{}",
        seen[0]
    );
    if cfg!(target_os = "macos") {
        assert_eq!(result.unwrap().assistant_text, "done");
        let second = body_of(&seen[1]).to_string();
        assert!(second.contains("Operation not permitted"), "{second}");
    }
    for request in seen.iter() {
        assert!(!body_of(request).to_string().contains("sk-secret"));
    }
    let log = fs::read_to_string(thread.join(journal::FILE)).unwrap();
    assert!(!log.contains("sk-secret"));
}

#[test]
fn response_containing_the_key_is_discarded_but_its_cost_is_kept() {
    let dir = Dir::new();
    let key = dir.file("key.txt", 0o600, "sk-secret");
    let split = |a: &str, b: &str| {
        stream(&[
            delta(json!({"content": a}), Value::Null),
            delta(json!({"content": b}), json!("stop")),
        ])
    };
    let escaped = |r: (&'static str, String)| (r.0, r.1.replace("sk-secret", "\\u0073k-secret"));
    for (n, (status, body)) in [
        (200, reply("mock", "your key is sk-secret")),
        (200, escaped(reply("mock", "your key is sk-secret"))),
        (200, split("your key is sk-", "secret")),
        (200, reply("sk-secret", "x")),
        (
            400,
            (
                "application/json",
                json!({"error": "bad key sk-secret"}).to_string(),
            ),
        ),
        (
            400,
            escaped((
                "application/json",
                json!({"error": "bad key sk-secret"}).to_string(),
            )),
        ),
        (400, ("text/plain", "bad key sk-secret".to_string())),
    ]
    .into_iter()
    .enumerate()
    {
        let is_stream = body.0 == "text/event-stream";
        let (url, _) = serve_status(status, vec![body]);
        let cfg = json!({"route": {"base_url": url, "model": "mock", "billing": "metered",
            "credential_file": key, "stream": is_stream}});
        let thread = dir.0.join(format!("t{n}"));
        let err = ask(&cfg, "a", &thread).unwrap_err();
        assert!(err.contains("discarded"), "{n}: {err}");
        let kept = last_reply(&thread);
        assert_eq!(kept.http_status, Some(status));
        assert_eq!((kept.raw.as_str(), kept.text.as_str()), ("", ""), "{n}");
        if status == 200 {
            assert_eq!(kept.status, ReplyStatus::Failed);
            assert!(
                matches!(kept.billing, BillingOutcome::Settled { .. }),
                "{n}: {kept:?}"
            );
        } else {
            assert_eq!(kept.status, ReplyStatus::Refused);
        }
        let log = fs::read_to_string(thread.join(journal::FILE)).unwrap();
        assert!(!log.contains("k-secret"), "{n}: {log}");
    }
}

// DESIGN.md REQ-03
#[test]
fn response_from_another_model_is_rejected_but_its_cost_is_kept() {
    let dir = Dir::new();
    let nameless = json!({"choices": [{"message": {"content": "x"}}],
        "usage": {"prompt_tokens": 9, "completion_tokens": 3, "cost": "0.0001"}});
    for (n, bad) in [
        reply("mock-mini", "no"),
        reply("Mock", "no"),
        ("application/json", nameless.to_string()),
    ]
    .into_iter()
    .enumerate()
    {
        let (url, seen) = serve(vec![bad, reply("mock", "yes")]);
        let cfg = json!({"route": {"base_url": url, "model": "mock", "billing": "metered"}});
        let thread = dir.0.join(format!("t{n}"));
        assert!(ask(&cfg, "a", &thread)
            .unwrap_err()
            .contains("model_mismatch"));
        let kept = last_reply(&thread);
        assert_eq!(kept.status, ReplyStatus::Failed);
        assert!(
            matches!(kept.billing, BillingOutcome::Settled { .. }),
            "{:?}",
            kept.billing
        );
        assert_eq!(ask(&cfg, "b", &thread).unwrap().assistant_text, "yes");
        let sent = body_of(&seen.lock().unwrap()[1])["messages"].clone();
        assert_eq!(
            sent.as_array().unwrap().len(),
            2,
            "the rejected reply must not be sent again"
        );
    }
    // A provider that reports a longer name can be pinned to it.
    let (url, _) = serve(vec![reply("mock-2026-12", "yes")]);
    let cfg = json!({"route": {"base_url": url, "model": "mock", "billing": "metered",
        "expected_response_model": "mock-2026-12"}});
    assert_eq!(
        ask(&cfg, "a", &dir.0.join("alias")).unwrap().assistant_text,
        "yes"
    );
}

// DESIGN.md REQ-02
#[test]
fn model_requests_ignore_proxy_environment_variables() {
    let home = Dir::new();
    let (url, target) = serve(vec![reply("mock", "direct")]);
    let (proxy, forwarded) = serve(vec![reply("mock", "forwarded")]);
    let config = home.file(
        "config.json",
        0o600,
        &json!({"route": {"base_url": url, "model": "mock", "billing": "local"}}).to_string(),
    );
    // Only the child sees these variables. Other tests can run concurrently.
    let mut cmd = std::process::Command::new(
        Path::new(env!("CARGO_BIN_EXE_skein")).with_file_name("examples/run"),
    );
    for key in ["http_proxy", "HTTP_PROXY", "all_proxy", "ALL_PROXY"] {
        cmd.env(key, proxy.trim_end_matches("/v1"));
    }
    let result = cmd
        .env("HOME", &home.0)
        .env_remove("NO_PROXY")
        .env_remove("no_proxy")
        .arg("--config")
        .arg(config)
        .args(["--prompt", "test", "--no-store"])
        .output()
        .unwrap();
    assert!(result.status.success(), "{result:?}");
    assert_eq!(target.lock().unwrap().len(), 1);
    assert!(forwarded.lock().unwrap().is_empty());
}

// DESIGN.md REQ-02
#[test]
fn redirects_are_not_followed() {
    let dir = Dir::new();
    let (url, seen) = serve_status(302, vec![reply("mock", "looks fine")]);
    let cfg = json!({"route": {"base_url": url, "model": "mock", "billing": "metered"}});
    let thread = dir.0.join("thread");
    assert!(ask(&cfg, "a", &thread).unwrap_err().contains("HTTP 302"));
    assert_eq!(last_reply(&thread).status, ReplyStatus::Refused);
    assert_eq!(seen.lock().unwrap().len(), 1);
}

#[test]
fn streamed_tool_calls_are_assembled_completely() {
    if !cfg!(target_os = "macos") {
        return;
    }
    let dir = Dir::new();
    dir.file("one.txt", 0o600, "FIRST");
    dir.file("two.txt", 0o600, "SECOND");
    let one = json!({"command": "cat one.txt"}).to_string();
    let two = json!({"command": "cat two.txt"}).to_string();
    let piece = |i: u64, id: Value, name: Value, args: &str| {
        delta(
            json!({"tool_calls": [{"index": i, "id": id, "type": "function",
                "function": {"name": name, "arguments": args}}]}),
            Value::Null,
        )
    };
    let calls = stream(&[
        piece(0, json!("a"), json!("exec"), ""),
        piece(1, json!("b"), json!("exec"), &two[..5]),
        piece(0, Value::Null, Value::Null, &one[..9]),
        piece(1, Value::Null, Value::Null, &two[5..]),
        piece(0, Value::Null, Value::Null, &one[9..]),
        delta(json!({}), json!("tool_calls")),
    ]);
    let answer = stream(&[
        delta(json!({"content": "do"}), Value::Null),
        delta(json!({"content": "ne"}), json!("stop")),
    ]);
    let (url, seen) = serve(vec![calls, answer]);
    let cfg = with_view(
        json!({"route": {"base_url": url, "model": "mock", "billing": "metered", "stream": true}}),
        &dir.0,
    );
    let file = dir.file("cfg.json", 0o600, &cfg.to_string());
    let out = std::process::Command::new(
        Path::new(env!("CARGO_BIN_EXE_skein")).with_file_name("examples/run"),
    )
    .args(["--no-store", "--prompt", "hi", "--config"])
    .arg(file)
    .output()
    .unwrap();
    let shown = String::from_utf8_lossy(&out.stdout);
    assert!(
        out.status.success() && shown.contains("done"),
        "{shown}{out:?}"
    );
    let messages = body_of(&seen.lock().unwrap()[1])["messages"].clone();
    for (id, content) in [("a", "FIRST"), ("b", "SECOND")] {
        let m = messages
            .as_array()
            .unwrap()
            .iter()
            .find(|m| m["tool_call_id"] == id)
            .unwrap();
        assert!(m["content"].as_str().unwrap().contains(content), "{m}");
    }
}

/// Writing to the cache costs more than not writing, so prompt caching is requested only when the
/// route enables it.
#[test]
fn prompt_caching_is_requested_only_if_configured() {
    let dir = Dir::new();
    let (url, seen) = serve(vec![reply("mock", "one")]);
    let route = |more: Value| {
        let mut r = json!({"base_url": url, "model": "mock", "billing": "metered", "provider_only": ["anthropic"]});
        r.as_object_mut()
            .unwrap()
            .extend(more.as_object().unwrap().clone());
        json!({"route": r})
    };
    let thread = dir.0.join("t");
    // Prompt caching can be added to a route that a thread already uses.
    ask(&route(json!({})), "a", &thread).unwrap();
    ask(&route(json!({"prompt_cache": true})), "b", &thread).unwrap();
    let bodies: Vec<Value> = seen.lock().unwrap().iter().map(|r| body_of(r)).collect();
    assert_eq!(bodies[0].get("cache_control"), None);
    assert_eq!(bodies[1]["cache_control"], json!({"type": "ephemeral"}));
    assert!(!bodies[1]["messages"].to_string().contains("cache_control"));
}

/// Claude through OpenRouter: the effort is sent in a way that no provider can silently ignore, and
/// the reasoning is returned unchanged, only to the model that produced it.
// DESIGN.md PERM-06
#[test]
fn reasoning_is_returned_only_to_the_model_that_produced_it() {
    let dir = Dir::new();
    let think = |v: Value| delta(json!({"reasoning_details": [v]}), Value::Null);
    let first = stream(&[
        think(
            json!({"type": "reasoning.text", "index": 0, "text": "Let me ", "signature": null, "format": "anthropic-claude-v1"}),
        ),
        think(json!({"type": "reasoning.text", "index": 0, "text": "think."})),
        think(json!({"type": "reasoning.text", "index": 0, "signature": "signed"})),
        think(json!({"type": "reasoning.encrypted", "index": 1, "data": "opaque"})),
        delta(json!({"content": "one"}), json!("stop")),
    ]);
    let (url, seen) = serve(vec![first, reply("mock", "two"), reply("else", "three")]);
    let route = |model: &str| {
        json!({"route": {"base_url": url, "model": model, "billing": "metered", "stream": true,
        "provider_only": ["anthropic"], "reasoning_effort": "low", "efforts": ["low"]}})
    };
    let thread = dir.0.join("t");
    ask(&route("mock"), "a", &thread).unwrap();
    ask(&route("mock"), "b", &thread).unwrap();
    ask(&route("else"), "c", &thread).unwrap();
    let bodies: Vec<Value> = seen.lock().unwrap().iter().map(|r| body_of(r)).collect();
    assert_eq!(bodies[0]["reasoning"], json!({"effort": "low"}));
    assert_eq!(
        bodies[0]["provider"],
        json!({"only": ["anthropic"], "allow_fallbacks": false, "require_parameters": true})
    );
    // Where it is enabled by default, it would remove the middle of a long conversation.
    assert_eq!(
        bodies[0]["plugins"],
        json!([{"id": "context-compression", "enabled": false}])
    );
    let answer = |b: &Value| {
        b["messages"]
            .as_array()
            .unwrap()
            .iter()
            .find(|m| m["role"] == "assistant")
            .unwrap()
            .clone()
    };
    assert_eq!(
        answer(&bodies[1])["reasoning_details"],
        json!([
            {"type": "reasoning.text", "index": 0, "text": "Let me think.", "signature": "signed", "format": "anthropic-claude-v1"},
            {"type": "reasoning.encrypted", "index": 1, "data": "opaque"},
        ])
    );
    assert_eq!(
        answer(&bodies[2]),
        json!({"role": "assistant", "content": "one"})
    );
    // The requests can still be rebuilt from the journal.
    let (t, _) = journal::read(&thread).unwrap();
    let sent = t
        .records
        .iter()
        .enumerate()
        .filter(|(_, r)| matches!(r, Record::Intent { .. }));
    for ((i, _), body) in sent.zip(&bodies) {
        assert_eq!(
            &serde_json::from_slice::<Value>(&journal::rebuild_request(&t.records, i).unwrap())
                .unwrap(),
            body
        );
    }
}

/// DeepSeek's own API: once there are tools, it rejects a history in which a response lacks its
/// reasoning.
#[test]
fn deepseek_receives_the_reasoning_of_every_response() {
    let dir = Dir::new();
    let think = |t: &str| {
        delta(
            json!({"content": null, "reasoning_content": t}),
            Value::Null,
        )
    };
    let said = |model: &str, message: Value| {
        let v = json!({"model": model, "choices": [{"message": message, "finish_reason": "stop"}]});
        ("application/json", v.to_string())
    };
    let hello = " Let me\n think: \u{201c}x\u{201d} ";
    let mut first = stream(&[
        delta(json!({"role": "assistant", "content": ""}), Value::Null),
        think(" Let me\n"),
        think(" think: \u{201c}x\u{201d} "),
        delta(json!({"content": "one"}), json!("stop")),
    ]);
    first.1 = first.1.replace("\"mock\"", "\"deepseek-flash\"");
    let both = json!({"content": "four", "reasoning_content": "twice",
        "reasoning_details": [{"type": "reasoning.text", "text": "twice"}]});
    let (url, seen) = serve(vec![
        first,
        said("deepseek-flash", json!({"content": "two"})),
        said(
            "other",
            json!({"content": "three", "reasoning_content": "my own"}),
        ),
        said("other", both),
        said(
            "deepseek-flash",
            json!({"content": "five", "reasoning_content": "again"}),
        ),
        said("other", json!({"content": "six"})),
    ]);
    let thread = dir.0.join("t");
    let models = [
        "deepseek-flash",
        "deepseek-flash",
        "other",
        "other",
        "deepseek-flash",
        "other",
    ];
    for (n, model) in models.into_iter().enumerate() {
        let route = json!({"route": {"base_url": url, "model": model, "billing": "local", "stream": n == 0,
            "efforts": ["low", "max"], "reasoning_effort": "max"}});
        ask(&with_view(route, &dir.0), &format!("op{n}"), &thread)
            .unwrap_or_else(|e| panic!("{n}: {e}"));
    }
    let bodies: Vec<Value> = seen.lock().unwrap().iter().map(|r| body_of(r)).collect();
    let back = |b: &Value| -> Vec<Value> {
        let messages = b["messages"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|m| m["role"] == "assistant");
        messages.map(|m| m["reasoning_content"].clone()).collect()
    };
    // Unchanged, only to its own model, and without invented content.
    assert_eq!(back(&bodies[1]), [json!(hello)]);
    assert_eq!(
        back(&bodies[3]),
        [Value::Null, Value::Null, json!("my own")]
    );
    assert_eq!(
        back(&bodies[4]),
        [json!(hello), Value::Null, Value::Null, Value::Null]
    );
    // Reasoning received in both formats is returned in one.
    let last = &bodies[5]["messages"];
    let fourth = last
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["content"] == "four")
        .unwrap();
    assert!(
        fourth["reasoning_details"].is_array() && fourth.get("reasoning_content").is_none(),
        "{fourth}"
    );
    // Outside OpenRouter, the effort has this name.
    assert!(bodies[0]["reasoning_effort"] == "max" && bodies[0].get("reasoning").is_none());
    assert!(bodies[0].get("provider").is_none());
    let (t, _) = journal::read(&thread).unwrap();
    let sent = t
        .records
        .iter()
        .enumerate()
        .filter(|(_, r)| matches!(r, Record::Intent { .. }));
    for ((i, _), body) in sent.zip(&bodies) {
        assert_eq!(
            &serde_json::from_slice::<Value>(&journal::rebuild_request(&t.records, i).unwrap())
                .unwrap(),
            body
        );
    }
    // At DeepSeek's own address, a response without reasoning is marked as such, regardless of the
    // model.
    let params = json!({"model": "deepseek-flash"});
    let there = journal::request(
        Api::Chat,
        "https://api.deepseek.com/v1",
        None,
        &params,
        &t.records,
    )
    .unwrap();
    let all = back(&serde_json::from_slice(&there).unwrap());
    assert_eq!(
        all,
        [
            json!(hello),
            json!(""),
            json!(""),
            json!(""),
            json!("again"),
            json!("")
        ]
    );
}

/// Only an explicit overload response is retried, a few times, and only if this costs nothing.
// DESIGN.md REQ-07 REQ-08 REQ-09 REQ-10
#[test]
fn busy_provider_is_retried_but_a_lost_response_is_not() {
    let dir = Dir::new();
    let no = |status: u16, more: &str| {
        (
            format!("{status} X{more}"),
            json!({"error": {"message": "slow down"}}).to_string(),
        )
    };
    let soon = "\r\nretry-after: 1";
    let yes = || {
        (
            "200 OK\r\ncontent-type: application/json".to_string(),
            reply("mock", "ok").1,
        )
    };
    let run = |name: &str, billing: &str, replies: Vec<(String, String)>| {
        let (url, seen) = serve_each(replies);
        let route = json!({"route": {"base_url": url, "model": "mock", "billing": billing}});
        let thread = dir.0.join(name);
        let done = ask(&route, "a", &thread);
        let sent: Vec<Value> = seen.lock().unwrap().iter().map(|r| body_of(r)).collect();
        assert!(
            sent.iter().all(|b| *b == sent[0]),
            "{name}: every attempt must send the same body"
        );
        let waits: Vec<Option<u64>> = (journal::read(&thread).unwrap().0.records.iter())
            .filter_map(|r| match r {
                Record::Receipt {
                    outcome: Outcome::Model(m),
                    ..
                } => Some(m.again_in),
                _ => None,
            })
            .collect();
        assert_eq!(
            waits.len(),
            sent.len(),
            "{name}: every attempt must be recorded"
        );
        (done.map(|d| d.assistant_text), waits)
    };
    // Even in a turn that is limited to one request.
    let (said, waits) = run("busy", "local", vec![no(503, soon), no(429, soon), yes()]);
    assert_eq!(
        (said.unwrap().as_str(), waits),
        ("ok", vec![Some(1), Some(1), None])
    );
    // The response does not specify a time.
    let (said, waits) = run("mute", "local", vec![no(503, ""), yes()]);
    assert_eq!((said.unwrap().as_str(), waits), ("ok", vec![Some(2), None]));
    let (said, waits) = run("always", "local", vec![no(429, soon)]);
    assert!(said.unwrap_err().contains("HTTP 429: slow down"));
    assert_eq!(waits, [Some(1), Some(1), Some(1), None]);
    let (said, waits) = run(
        "long",
        "local",
        vec![no(429, "\r\nretry-after: 3600"), yes()],
    );
    let said = said.unwrap_err();
    assert!(
        said.contains("slow down; the provider requested a retry after 3600 seconds"),
        "{said}"
    );
    assert_eq!(waits, [None]);
    for (name, billing, refusal) in [
        ("useless", "local", no(429, "\r\nx-should-retry: false")),
        ("broken", "local", no(500, soon)),
        (
            "a date",
            "local",
            no(429, "\r\nretry-after: Wed, 01 Jan 2031 00:00:00 GMT"),
        ),
        // The cost of this response is unknown.
        ("paid", "metered", no(429, soon)),
    ] {
        let (said, waits) = run(name, billing, vec![refusal, yes()]);
        assert!(said.is_err() && waits == [None], "{name}: {waits:?}");
    }
}

/// The limits of a role also apply to retries.
// DESIGN.md REQ-08 COST-04
#[test]
fn retries_respect_the_turn_limits() {
    let dir = Dir::new();
    let busy = || ("503 X\r\nretry-after: 1".to_string(), String::new());
    let run = |name: &str, timeout: u64, limits: Value| {
        let (url, seen) = serve_each(vec![busy()]);
        let route = json!({"base_url": url, "model": "mock", "billing": "local", "timeout_seconds": timeout});
        let cfg = json!({"route": route, "view": {"read": [dir.0]}, "limits": limits});
        let error = ask(&cfg, "a", &dir.0.join(name)).unwrap_err();
        assert!(
            error.contains("HTTP 503"),
            "the error must state the reason: {error}"
        );
        let n = seen.lock().unwrap().len();
        n
    };
    assert_eq!(
        run("two", 90, json!({"max_requests": 2, "max_tool_calls": 4})),
        2
    );
    // A retry is not attempted when too little time would remain for an answer.
    assert_eq!(
        run(
            "late",
            90,
            json!({"max_requests": 9, "max_tool_calls": 4, "max_wall_seconds": 20})
        ),
        1
    );
}

/// The provider's message may contain no more than "User not found."
#[test]
fn rejected_key_error_suggests_a_fix() {
    let dir = Dir::new();
    let folder = dir.0.join(".config/skein");
    fs::create_dir_all(&folder).unwrap();
    for (name, helps) in [
        (
            "openrouter.key",
            "was rejected (User not found.); save a new one with: skein login openrouter",
        ),
        ("own.key", "own.key was rejected (User not found.)"),
    ] {
        let key = dir.file(&format!(".config/skein/{name}"), 0o600, "sk-planted-key\n");
        let body = json!({"error": {"message": "User not found.", "code": 401}}).to_string();
        let (url, _) = serve_status(401, vec![("application/json", body)]);
        let cfg = json!({"route": {"base_url": url, "model": "mock", "billing": "metered", "credential_file": key}});
        let error = ask(&cfg, "a", &dir.0.join(format!("{name}.thread"))).unwrap_err();
        assert!(error.contains(helps), "{error}");
    }
}

#[test]
fn rejection_is_free_only_at_openrouter() {
    let route = |url: &str| {
        let r = json!({"base_url": url, "model": "m", "billing": "metered", "credential_file": "/keys/one",
            "provider_only": ["acme"], "expected_response_provider": "Acme"});
        RunConfig::parse_strict_json(&json!({"route": r}).to_string())
            .unwrap()
            .route
    };
    let (mut there, elsewhere) = (
        route("https://openrouter.ai/api/v1"),
        route("https://provider.example/v1"),
    );
    let policy = "No endpoints found matching your data policy";
    assert_eq!(explain_restriction(&there, policy), "");
    there
        .request
        .insert("provider".into(), json!({"data_collection": "deny"}));
    assert!(
        explain_restriction(&there, policy).contains("data_collection in its file")
            && explain_restriction(&there, "busy").is_empty()
    );
    for status in [400, 401, 402, 403, 404, 408, 429, 500, 502, 503, 504] {
        // These statuses may have started a response or incurred a charge, including ambiguous
        // OpenRouter 429 responses.
        let open = [408, 429, 500, 502, 504].contains(&status);
        let zero = matches!(
            refused_cost(&there, status),
            BillingOutcome::VerifiedZero { .. }
        );
        assert_eq!(zero, !open, "{status}");
        assert!(
            matches!(
                refused_cost(&elsewhere, status),
                BillingOutcome::Unknown { .. }
            ),
            "{status}"
        );
    }
}

/// Metered HTTP 429s without proof of no charge must record unknown cost and must not auto-retry,
/// generic 402s must not retry, and local busy retries on 429/503 must remain intact.
// DESIGN.md REQ-07 REQ-08 COST-02
#[test]
fn metered_429_and_402_do_not_auto_retry_and_record_unknown_cost() {
    let openrouter_route = RunConfig::parse_strict_json(
        &json!({
            "route": {
                "base_url": "https://openrouter.ai/api/v1",
                "model": "m",
                "billing": "metered",
                "credential_file": "/keys/one",
                "provider_only": ["acme"],
                "expected_response_provider": "Acme"
            }
        })
        .to_string(),
    )
    .unwrap()
    .route;
    assert!(
        matches!(
            refused_cost(&openrouter_route, 429),
            BillingOutcome::Unknown { .. }
        ),
        "OpenRouter HTTP 429 must be classified as Unknown cost without proof of no charge"
    );

    let dir = Dir::new();
    let refusal = |status: u16, extra_headers: &str| {
        (
            format!("{status} X{extra_headers}"),
            json!({"error": {"message": "rate or payment refused"}}).to_string(),
        )
    };
    let ok_reply = || {
        (
            "200 OK\r\ncontent-type: application/json".to_string(),
            reply("mock", "ok").1,
        )
    };

    for (name, status) in [("metered-429", 429u16), ("metered-402", 402u16)] {
        let (url, seen) = serve_each(vec![refusal(status, "\r\nretry-after: 1"), ok_reply()]);
        let cfg = json!({"route": {"base_url": url, "model": "mock", "billing": "metered"}});
        let thread = dir.0.join(name);
        let err = ask(&cfg, "hi", &thread).unwrap_err();
        assert!(err.contains(&format!("HTTP {status}")), "{name}: {err}");
        assert_eq!(
            seen.lock().unwrap().len(),
            1,
            "{name}: must not auto-retry without proof of no charge"
        );
        let (journal_thread, _) = journal::read(&thread).unwrap();
        let receipts: Vec<_> = journal_thread
            .records
            .iter()
            .filter_map(|r| match r {
                Record::Receipt {
                    outcome: Outcome::Model(m),
                    ..
                } => Some(m),
                _ => None,
            })
            .collect();
        assert_eq!(receipts.len(), 1);
        assert_eq!(
            receipts[0].again_in, None,
            "{name}: must not record retry delay"
        );
        assert!(
            matches!(receipts[0].billing, BillingOutcome::Unknown { .. }),
            "{name}: billing must be Unknown, got {:?}",
            receipts[0].billing
        );
    }

    // Local 429 busy retries remain intact.
    let (url, seen) = serve_each(vec![refusal(429, "\r\nretry-after: 1"), ok_reply()]);
    let cfg = json!({"route": {"base_url": url, "model": "mock", "billing": "local"}});
    let thread = dir.0.join("local-429");
    let done = ask(&cfg, "hi", &thread).unwrap();
    assert_eq!(done.assistant_text, "ok");
    assert_eq!(seen.lock().unwrap().len(), 2, "local 429 must still retry");
}

#[test]
fn response_with_only_reasoning_is_rejected() {
    let dir = Dir::new();
    let first = stream(&[
        delta(json!({"role": "assistant", "content": ""}), Value::Null),
        delta(json!({"reasoning_content": "Hm."}), json!("stop")),
    ]);
    let (url, _) = serve(vec![first]);
    let route =
        json!({"route": {"base_url": url, "model": "mock", "billing": "metered", "stream": true}});
    let thread = dir.0.join("t");
    assert!(ask(&route, "a", &thread)
        .unwrap_err()
        .contains("response was empty"));
    // The rejected request was still billed.
    let r = last_reply(&thread);
    assert!(
        matches!(r.billing, BillingOutcome::Settled { .. }),
        "{:?}",
        r.billing
    );
}

#[test]
fn truncated_or_malformed_response_is_rejected() {
    let dir = Dir::new();
    let call = |index: Value, id: &str| {
        delta(
            json!({"tool_calls": [{"index": index, "id": id,
                "function": {"name": "read", "arguments": "{}"}}]}),
            Value::Null,
        )
    };
    let cut = json!({"model": "mock", "choices": [{"message": {"content": "half"},
        "finish_reason": "length"}],
        "usage": {"prompt_tokens": 9, "completion_tokens": 3, "cost": "0.0001"}});
    for (n, (bad, why)) in [
        (("application/json", cut.to_string()), "truncated: length"),
        (
            stream(&[delta(json!({"content": "half"}), json!("length"))]),
            "truncated: length",
        ),
        (
            stream(&[call(json!(0), "a"), call(json!(0), "b")]),
            "id changed part way",
        ),
        (
            stream(&[call(json!(0), "a"), call(json!(1), "a")]),
            "used twice",
        ),
        (stream(&[call(Value::Null, "a")]), "missing index"),
        // A later valid ending or model name does not make a response valid.
        (
            stream(&[
                delta(json!({"content": "half"}), json!("length")),
                delta(json!({}), json!("stop")),
            ]),
            "truncated: length",
        ),
        (
            stream(&[json!({"model": "other", "choices": [{"delta": {"content": "x"}}]})]),
            "model changed part way",
        ),
        (
            stream(&[
                json!({"model": "mock", "provider": "A", "choices": [{"delta": {"content": "x"}}]}),
                json!({"model": "mock", "provider": "B", "choices": []}),
            ]),
            "provider changed part way",
        ),
        (
            stream(&[delta(json!({"content": "x"}), json!("new_kind_of_failure"))]),
            "truncated",
        ),
        (
            stream(&[delta(json!({"tool_calls": {"index": 0}}), Value::Null)]),
            "expected array",
        ),
        (
            stream(&[
                call(json!(0), "a"),
                delta(
                    json!({"tool_calls": [{"index": 0, "function": {"arguments": 5}}]}),
                    Value::Null,
                ),
            ]),
            "arguments is not text",
        ),
        (
            stream(&[delta(
                json!({"tool_calls": [{"index": 0, "id": "a", "type": 5,
                    "function": {"name": "read", "arguments": "{}"}}]}),
                Value::Null,
            )]),
            "type is not text",
        ),
        (
            (
                "application/json",
                cut.to_string().replace("\"length\"", "[\"stop\"]"),
            ),
            "finish_reason is not text",
        ),
    ]
    .into_iter()
    .enumerate()
    {
        let is_stream = bad.0 == "text/event-stream";
        let (url, _) = serve(vec![bad]);
        let cfg = json!({"route": {"base_url": url, "model": "mock", "billing": "metered",
            "stream": is_stream}});
        let thread = dir.0.join(format!("t{n}"));
        let err = ask(&cfg, "a", &thread).unwrap_err();
        assert!(err.contains(why), "{why}: {err}");
        assert_eq!(last_reply(&thread).status, ReplyStatus::Failed, "{why}");
    }
}

/// Claude rejects its own reasoning if the prompt or tools before it have changed.
#[test]
fn claude_thread_continues_after_a_tool_change() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/v1", listener.local_addr().unwrap());
    let seen = Arc::new(Mutex::new(Vec::<Value>::new()));
    let log = Arc::clone(&seen);
    thread::spawn(move || {
        for (n, stream) in listener.incoming().enumerate() {
            let mut s = stream.unwrap();
            let (mut buf, mut chunk) = (Vec::new(), [0u8; 65_536]);
            let body = loop {
                let n = s.read(&mut chunk).unwrap();
                buf.extend_from_slice(&chunk[..n]);
                let whole = String::from_utf8_lossy(&buf).into_owned();
                if let Some(v) = whole
                    .split_once("\r\n\r\n")
                    .and_then(|(_, b)| serde_json::from_str::<Value>(b).ok())
                {
                    break v;
                }
            };
            let mut log = log.lock().unwrap();
            // Its signature contains the tools and prompt with which it was created.
            let bound = json!([body["tools"], body["messages"][0]]).to_string();
            let sent = body["messages"]
                .as_array()
                .unwrap()
                .iter()
                .flat_map(|m| m["reasoning_details"].as_array());
            let sound =
                body["model"] != "claude" || sent.flatten().all(|r| r["signature"] == bound);
            let model = body["model"].clone();
            log.push(body);
            let (status, reply) = if sound {
                let message = json!({"content": format!("a{n}"),
                    "reasoning_details": [{"type": "reasoning.text", "text": "hm", "signature": bound}]});
                (
                    200,
                    json!({"model": model, "choices": [{"message": message, "finish_reason": "stop"}]}),
                )
            } else {
                (
                    400,
                    json!({"error": {"message": "thinking is bound to a different conversation"}}),
                )
            };
            let reply = reply.to_string();
            let head = "content-type: application/json\r\nconnection: close";
            let _ = write!(
                s,
                "HTTP/1.1 {status} X\r\n{head}\r\ncontent-length: {}\r\n\r\n{reply}",
                reply.len()
            );
        }
    });
    let dir = Dir::new();
    let thread = dir.0.join("t");
    let with = |model: &str, max: usize| {
        json!({"route": {"base_url": url, "model": model, "billing": "local"}, "system_prompt": "Be brief.",
            "view": {"read": [dir.0], "max_output_bytes": max}})
    };
    // The third request uses the original settings again, but reasoning from before the change is
    // still omitted.
    for (n, max) in [4096, 4096, 8192, 8192, 4096, 4096].into_iter().enumerate() {
        ask(&with("claude", max), &format!("op{n}"), &thread).unwrap();
    }
    // Any other model receives its own output.
    let other = dir.0.join("other");
    for (n, max) in [4096, 8192].into_iter().enumerate() {
        ask(&with("gemini", max), &format!("op{n}"), &other).unwrap();
    }
    let seen = seen.lock().unwrap();
    let kept = |body: &Value| -> Vec<bool> {
        let messages = body["messages"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|m| m["role"] == "assistant");
        messages
            .map(|m| m["reasoning_details"].is_array())
            .collect()
    };
    assert_eq!(kept(&seen[1]), [true]);
    assert_eq!(kept(&seen[2]), [false, false]);
    assert_eq!(kept(&seen[3]), [false, false, true]);
    assert_eq!(kept(&seen[5]), [false, false, false, false, true]);
    assert_eq!(kept(&seen[7]), [true]);
}
