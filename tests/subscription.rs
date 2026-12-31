//! The ChatGPT subscription route with a mock on this computer. No live requests.

mod support;
use serde_json::{json, Value};
use skein::engine::{execute, CancelBoundary, CrashStep, RunAction, RunOptions, RunOutcome};
use skein::journal::{self, Effect, Outcome, Record};
use skein::money::BillingOutcome;
use skein::provider::chatgpt_auth;
use skein::provider::{ModelReply, ReplyStatus};
use skein::run::RunConfig;
use std::fs;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;
use support::{execute_run, temp_dir};

const TOKEN: &str = "eyJ.plan-token.sig";

struct Dir(PathBuf);
impl Dir {
    fn new() -> Self {
        Self(temp_dir("subscription"))
    }
    fn private(&self, name: &str, content: &str) -> PathBuf {
        let p = self.0.join(name);
        fs::write(&p, content).unwrap();
        fs::set_permissions(&p, fs::Permissions::from_mode(0o600)).unwrap();
        p
    }
    fn sign_in(&self) -> PathBuf {
        let v = json!({"access_token": TOKEN, "expires_at": 99_999_999_999u64, "other": "x"});
        self.private("chatgpt.json", &v.to_string())
    }
}
impl Drop for Dir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Answers each request with the next (status, body), repeating the last. Records complete
/// requests.
fn serve(replies: Vec<(u16, String)>) -> (String, Arc<Mutex<Vec<String>>>) {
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
            let (status, body) = replies.get(log.len()).or(replies.last()).unwrap();
            log.push(String::from_utf8(buf).unwrap());
            let kind = if *status == 200 {
                "text/event-stream"
            } else {
                "application/json"
            };
            let _ = write!(
                s,
                "HTTP/1.1 {status} X\r\ncontent-type: {kind}\r\nx-oai-request-id: req_7\r\n\
                 content-length: {}\r\nconnection: close\r\n\r\n{body}",
                body.len()
            );
        }
    });
    (url, seen)
}

fn split(request: &str) -> (&str, Value) {
    let (head, body) = request.split_once("\r\n\r\n").unwrap();
    (head, serde_json::from_str(body).unwrap())
}

fn header<'a>(head: &'a str, name: &str) -> Option<&'a str> {
    head.lines()
        .find_map(|l| l.strip_prefix(name)?.strip_prefix(": "))
}

fn sse(events: &[Value]) -> (u16, String) {
    let line = |e: &Value| {
        format!(
            "event: {}\ndata: {e}\n\n",
            e["type"].as_str().unwrap_or("x")
        )
    };
    (200, events.iter().map(line).collect())
}

fn created(model: &str) -> Value {
    json!({"type": "response.created", "response": {"id": "resp_1", "model": model, "usage": null}})
}

fn delta(text: &str) -> Value {
    json!({"type": "response.output_text.delta", "delta": text})
}

fn ended(kind: &str, extra: Value) -> Value {
    let mut r = json!({"id": "resp_1", "model": "luna", "output": [], "usage": {
        "input_tokens": 100, "input_tokens_details": {"cached_tokens": 64, "cache_write_tokens": 8},
        "output_tokens": 7, "output_tokens_details": {"reasoning_tokens": 3}}});
    for (k, v) in extra.as_object().unwrap() {
        r[k] = v.clone();
    }
    json!({"type": kind, "response": r})
}

fn completed(output: Value) -> Value {
    ended("response.completed", json!({"output": output}))
}

fn said(text: &str) -> Value {
    json!({"type": "message", "id": "msg_1", "role": "assistant", "phase": "final_answer",
        "content": [{"type": "output_text", "text": text, "annotations": []}]})
}

fn answer(text: &str) -> (u16, String) {
    sse(&[created("luna"), delta(text), completed(json!([said(text)]))])
}

fn config(url: &str, sign_in: &Path) -> Value {
    json!({"system_prompt": "Be brief.", "route": {"base_url": url, "model": "luna",
        "billing": "subscription", "stream": true, "credential_file": sign_in,
        "credits_blocked_on": "2026-12-23", "reasoning_effort": "low"}})
}

fn parse(cfg: Value) -> Result<RunConfig, String> {
    RunConfig::parse_strict_json(&cfg.to_string())
}

fn ask(cfg: &Value, op: &str, thread: &Path) -> Result<RunOutcome, String> {
    let cfg = parse(cfg.clone())?;
    execute_run(
        &cfg,
        op,
        RunAction::Say(op),
        Some(thread),
        CrashStep::None,
        CancelBoundary::None,
    )
}

fn last_reply(thread: &Path) -> ModelReply {
    match journal::read(thread).unwrap().0.records.last() {
        Some(Record::Receipt {
            outcome: Outcome::Model(m),
            ..
        }) => *m.clone(),
        other => panic!("not a model receipt: {other:?}"),
    }
}

/// Every request received by the server can be rebuilt from the journal, byte for byte.
fn assert_rebuilt(thread: &Path, seen: &[String]) {
    let (t, _) = journal::read(thread).unwrap();
    let rebuilt: Vec<Vec<u8>> = (0..t.records.len())
        .filter(|i| {
            matches!(
                t.records[*i],
                Record::Intent {
                    effect: Effect::Model(_),
                    ..
                }
            )
        })
        .map(|i| journal::rebuild_request(&t.records, i).unwrap())
        .collect();
    let sent: Vec<Vec<u8>> = seen
        .iter()
        .map(|r| r.split_once("\r\n\r\n").unwrap().1.as_bytes().to_vec())
        .collect();
    assert_eq!(rebuilt, sent);
}

// DESIGN.md REQ-04 PERM-11
#[test]
fn subscription_route_rejects_unsupported_settings() {
    let good = config("https://api.openai.com/v1", Path::new("/keys/chatgpt.json"));
    assert!(parse(good.clone()).is_ok());
    for (key, value, why) in [
        (
            "base_url",
            json!("https://api.openai.com.evil.example/v1"),
            "must use https://api.openai.com/v1",
        ),
        (
            "base_url",
            json!("https://chatgpt.com/backend-api"),
            "must use https://api.openai.com/v1",
        ),
        (
            "base_url",
            json!("http://api.openai.com/v1"),
            "must use https://api.openai.com/v1",
        ),
        ("credential_file", Value::Null, "credential_file"),
        (
            "credits_blocked_on",
            Value::Null,
            "you haven't confirmed yet that this subscription can't incur additional charges",
        ),
        (
            "credits_blocked_on",
            json!("yes"),
            "you haven't confirmed yet that this subscription can't incur additional charges",
        ),
        ("stream", json!(false), "stream"),
        ("max_tokens", json!(100), "max_tokens"),
        ("provider_only", json!(["openai"]), "provider_only"),
        (
            "expected_response_provider",
            json!("OpenAI"),
            "expected_response_provider",
        ),
        (
            "disable_provider_cache",
            json!(true),
            "disable_provider_cache",
        ),
        ("prompt_cache", json!(true), "prompt_cache"),
        ("service_tier", json!("priority"), "service_tier"),
        ("reasoning_effort", json!("low\", \"x"), "reasoning_effort"),
        (
            "billing",
            json!("metered"),
            "applies only to subscription routes",
        ),
        (
            "billing",
            json!("local"),
            "applies only to subscription routes",
        ),
    ] {
        let mut cfg = good.clone();
        cfg["route"][key] = value;
        let err = parse(cfg).expect_err(why);
        assert!(err.contains(why), "{key}: {err}");
    }
}

#[test]
fn credential_file_and_key_file_are_not_interchangeable() {
    let dir = Dir::new();
    let minute = Duration::from_secs(60);
    let read = |p: &Path, d| chatgpt_auth::read_token(p.to_str().unwrap(), d);
    let good = dir.sign_in();
    assert_eq!(read(&good, minute).unwrap().as_deref(), Some(TOKEN));
    assert!(skein::credential::read_key(good.to_str().unwrap()).is_err());

    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();
    let soon = json!({"access_token": TOKEN, "expires_at": now + 30}).to_string();
    let soon = dir.private("soon.json", &soon);
    assert!(read(&soon, Duration::from_secs(1)).unwrap().is_some());
    assert_eq!(
        read(&soon, minute).unwrap(),
        None,
        "the server must outlast the run"
    );
    for bad in [
        "sk-secret-key",
        "{}",
        r#"{"access_token": "short", "expires_at": 99999999999}"#,
    ] {
        let err = read(&dir.private("bad.json", bad), minute).unwrap_err();
        assert!(
            !err.contains("sk-secret") && !err.contains("short"),
            "{err}"
        );
    }
    fs::set_permissions(&good, fs::Permissions::from_mode(0o644)).unwrap();
    assert!(read(&good, minute).unwrap_err().contains("chmod 600"));
}

// DESIGN.md COST-01
#[test]
fn subscription_turns_are_sent_completely_and_recorded_as_not_metered() {
    let dir = Dir::new();
    let reasoning =
        json!({"type": "reasoning", "id": "rs_1", "summary": [], "encrypted_content": "gAAA"});
    let first = sse(&[
        created("luna"),
        delta("one"),
        completed(json!([reasoning, said("one")])),
    ]);
    let (url, seen) = serve(vec![first, answer("two")]);
    let cfg = config(&url, &dir.sign_in());
    let thread = dir.0.join("thread");
    let out = ask(&cfg, "first", &thread).unwrap();
    assert_eq!(out.assistant_text, "one");
    assert_eq!(out.billing, BillingOutcome::NotMetered);
    assert_eq!(
        (out.prompt_tokens, out.cached_tokens),
        (Some(100), Some(64))
    );
    assert_eq!(
        (out.completion_tokens, out.reasoning_tokens),
        (Some(7), Some(3))
    );
    let kept = last_reply(&thread);
    assert_eq!(
        (kept.cache_write_tokens, kept.request_id.as_deref()),
        (Some(8), Some("req_7"))
    );
    assert_eq!(ask(&cfg, "second", &thread).unwrap().assistant_text, "two");

    let seen = seen.lock().unwrap();
    let (head, body) = split(&seen[0]);
    assert!(head.starts_with("POST /v1/responses "), "{head}");
    assert_eq!(
        header(head, "Authorization"),
        Some(format!("Bearer {TOKEN}").as_str())
    );
    assert_eq!(
        body,
        json!({"model": "luna", "store": false, "stream": true, "reasoning": {"effort": "low", "summary": "auto"},
            "input": [
                {"type": "message", "role": "developer", "content": "Be brief."},
                {"type": "message", "role": "user", "content": "first"}]})
    );
    let (second_head, second) = split(&seen[1]);
    assert_eq!(
        second["input"][2], reasoning,
        "reasoning items must be returned unmodified"
    );
    assert_eq!(second["input"][3], said("one"));
    assert_eq!(second["input"][4]["content"], "second");
    // Caching requires the same session on every turn. It is the random thread ID and nothing else.
    let session = header(head, "session-id").unwrap();
    assert_eq!(Some(session), header(second_head, "session-id"));
    assert_eq!(session, journal::read(&thread).unwrap().0.id());
    assert_rebuilt(&thread, &seen);
    let log = fs::read_to_string(thread.join(journal::FILE)).unwrap();
    assert!(!log.contains(TOKEN));
}

#[test]
fn tool_calls_are_returned_and_converted_to_text_for_another_model() {
    if !cfg!(target_os = "macos") {
        return;
    }
    let dir = Dir::new();
    let call = json!({"type": "function_call", "id": "fc_1", "call_id": "call_1",
        "namespace": "skein", "name": "exec", "arguments": "{\"command\":\"cat /etc/master.passwd\"}"});
    let asks = sse(&[
        created("luna"),
        json!({"type": "response.output_item.done", "item": call}),
        completed(json!([])),
    ]);
    let mut other = answer("three");
    other.1 = other.1.replace("luna", "sol");
    let (url, seen) = serve(vec![asks, answer("two"), other]);
    let mut cfg = config(&url, &dir.sign_in());
    cfg["view"] = json!({"read": [dir.0]});
    let thread = dir.0.join("thread");
    assert_eq!(ask(&cfg, "first", &thread).unwrap().assistant_text, "two");
    cfg["route"]["model"] = json!("sol");
    assert_eq!(
        ask(&cfg, "second", &thread).unwrap().assistant_text,
        "three"
    );

    let seen = seen.lock().unwrap();
    let tools = split(&seen[0]).1["tools"].clone();
    assert_eq!(
        (&tools[0]["type"], &tools[0]["name"]),
        (&json!("namespace"), &json!("skein"))
    );
    let exec = &tools[0]["tools"][0];
    assert_eq!(
        (&exec["type"], &exec["name"]),
        (&json!("function"), &json!("exec"))
    );
    assert!(exec["parameters"]["properties"]["command"].is_object());

    let second = split(&seen[1]).1["input"].clone();
    assert_eq!(second[2], call);
    assert_eq!(
        (&second[3]["type"], &second[3]["call_id"]),
        (&json!("function_call_output"), &json!("call_1"))
    );
    assert!(
        second[3]["output"].as_str().unwrap().contains("denied"),
        "{second}"
    );

    let third = split(&seen[2]).1["input"].clone();
    assert_eq!(
        third[2]["id"],
        Value::Null,
        "reasoning items of another model must not be sent"
    );
    assert_eq!(
        (&third[2]["call_id"], &third[2]["name"]),
        (&json!("call_1"), &json!("exec"))
    );
    assert_eq!(
        third[4],
        json!({"type": "message", "role": "assistant", "content": "two"})
    );
    assert_rebuilt(&thread, &seen);
}

#[test]
fn only_a_completed_response_is_accepted() {
    let dir = Dir::new();
    let sign_in = dir.sign_in();
    let limit = json!({"code": "subscription_sharing_usage_limit_exceeded", "message": "limit"});
    let custom = json!({"type": "custom_tool_call", "call_id": "c", "name": "x", "input": ""});
    let foreign = json!({"type": "function_call", "call_id": "c", "namespace": "crm",
        "name": "read", "arguments": "{}"});
    let start = || vec![created("luna"), delta("half")];
    let then = |e: Value| {
        let mut all = start();
        all.push(e);
        sse(&all)
    };
    let late = |e: Value| sse(&[created("luna"), completed(json!([said("x")])), e]);
    for (n, (body, status, why)) in [
        (
            sse(&start()),
            ReplyStatus::Incomplete,
            "without a final event",
        ),
        (
            (200, String::new()),
            ReplyStatus::Incomplete,
            "without a final event",
        ),
        (
            (
                200,
                then(completed(json!([said("x")])))
                    .1
                    .replace("\"luna\",\"output\"", "\"sol\",\"output\""),
            ),
            ReplyStatus::Failed,
            "model changed part way",
        ),
        (
            then(ended("response.failed", json!({"error": limit}))),
            ReplyStatus::Failed,
            "settings/usage",
        ),
        (
            then(ended(
                "response.incomplete",
                json!({"incomplete_details": {"reason": "max_output_tokens"}}),
            )),
            ReplyStatus::Failed,
            "truncated: max_output_tokens",
        ),
        (
            then(json!({"type": "error", "code": "server_error", "message": "oops"})),
            ReplyStatus::Failed,
            "server_error: oops",
        ),
        (
            then(completed(json!([]))),
            ReplyStatus::Failed,
            "response was empty",
        ),
        (
            then(completed(json!([said("x"), custom]))),
            ReplyStatus::Failed,
            "unsupported output item",
        ),
        (
            then(completed(json!([foreign.clone()]))),
            ReplyStatus::Failed,
            "unknown namespace",
        ),
        (then(json!({"no": "type"})), ReplyStatus::Failed, "no type"),
        // Nothing may contradict the final event.
        (
            late(ended("response.failed", json!({"error": limit}))),
            ReplyStatus::Failed,
            "settings/usage",
        ),
        (
            late(completed(json!([said("x")]))),
            ReplyStatus::Failed,
            "two final events",
        ),
        (
            late(created("sol")),
            ReplyStatus::Failed,
            "model changed part way",
        ),
        (
            late(json!({"type": "response.output_item.done", "item": said("y")})),
            ReplyStatus::Failed,
            "followed the final event",
        ),
        // An invalid item is an error even if the final event omits it.
        (
            sse(&[
                created("luna"),
                json!({"type": "response.output_item.done", "item": foreign}),
                completed(json!([said("x")])),
            ]),
            ReplyStatus::Failed,
            "unknown namespace",
        ),
        (
            (200, "data: {broken\n\n".into()),
            ReplyStatus::Failed,
            "invalid provider JSON",
        ),
    ]
    .into_iter()
    .enumerate()
    {
        let (url, seen) = serve(vec![body, answer("whole")]);
        let cfg = config(&url, &sign_in);
        let thread = dir.0.join(format!("t{n}"));
        let err = ask(&cfg, "first", &thread).unwrap_err();
        assert!(err.contains(why), "{why}: {err}");
        let kept = last_reply(&thread);
        assert_eq!(
            (kept.status, &kept.billing),
            (status, &BillingOutcome::NotMetered),
            "{why}"
        );
        assert!(kept.items.is_empty() && kept.tool_calls.is_empty(), "{why}");
        // The partial text is not sent to the model.
        assert_eq!(
            ask(&cfg, "second", &thread).unwrap().assistant_text,
            "whole"
        );
        let seen = seen.lock().unwrap();
        assert_eq!(seen.len(), 2);
        assert!(!seen[1].contains("half"), "{why}");
    }
    // A complete final event is valid even if the connection fails afterwards.
    let mut torn = answer("done");
    torn.1 += "data: {\"type\": \"resp";
    let (url, _) = serve(vec![torn]);
    assert_eq!(
        ask(&config(&url, &sign_in), "a", &dir.0.join("torn"))
            .unwrap()
            .assistant_text,
        "done"
    );
}

#[test]
fn failed_response_with_a_tool_call_runs_nothing() {
    if !cfg!(target_os = "macos") {
        return;
    }
    let dir = Dir::new();
    let call = json!({"type": "function_call", "call_id": "c", "name": "exec", "arguments": "{}"});
    // A failure is detected even if it follows an end marker.
    let mut body = sse(&[created("luna"), completed(json!([call]))]);
    body.1 += "data: [DONE]\n\n";
    body.1 += &sse(&[ended(
        "response.failed",
        json!({"error": {"code": "server_error", "message": "late"}}),
    )])
    .1;
    let (url, seen) = serve(vec![body]);
    let mut cfg = config(&url, &dir.sign_in());
    cfg["view"] = json!({"read": [dir.0]});
    let thread = dir.0.join("thread");
    assert!(ask(&cfg, "a", &thread).unwrap_err().contains("late"));
    assert_eq!(seen.lock().unwrap().len(), 1);
    let (t, _) = journal::read(&thread).unwrap();
    assert!(!t.records.iter().any(|r| matches!(
        r,
        Record::Intent {
            effect: Effect::Tool(_),
            ..
        }
    )));
}

#[test]
fn token_split_across_stream_events_is_not_recorded() {
    let dir = Dir::new();
    let mut hidden = sse(&[
        created("luna"),
        delta(TOKEN),
        completed(json!([said("safe")])),
    ]);
    hidden.1 = hidden.1.replace(TOKEN, &TOKEN.replace("eyJ", "\\u0065yJ"));
    let (url, _) = serve(vec![hidden]);
    let thread = dir.0.join("thread");
    let err = ask(&config(&url, &dir.sign_in()), "a", &thread).unwrap_err();
    assert!(err.contains("discarded"), "{err}");
    assert_eq!(last_reply(&thread).raw, "");
}

#[test]
fn rejection_messages_suggest_a_fix() {
    let dir = Dir::new();
    let sign_in = dir.sign_in();
    let coded = |code: &str| json!({"error": {"code": code, "message": "m", "param": "tools"}});
    for (n, (status, body, why)) in [
        (429, coded("subscription_sharing_usage_limit_exceeded"), "doesn't specify which"),
        (503, coded("subscription_sharing_usage_unavailable"), "doesn't mean that a limit was reached"),
        (401, coded("subscription_sharing_invalid_user"), "sign in again"),
        (400, coded("subscription_sharing_unsupported_capability"), "tools]"),
        (400, coded("model_not_found"), "model_not_found"),
        (
            401,
            json!({"detail": "no permission"}),
            "sign in again with: skein login chatgpt, and allow use of the subscription: no permission",
        ),
        (503, json!({"detail": "off"}), "temporary error"),
        (307, json!({"detail": "moved"}), "moved"),
    ]
    .into_iter()
    .enumerate()
    {
        let (url, seen) = serve(vec![(status, body.to_string())]);
        let thread = dir.0.join(format!("t{n}"));
        let err = ask(&config(&url, &sign_in), "a", &thread).unwrap_err();
        assert!(err.contains(why), "{status}: {err}");
        assert_eq!(seen.lock().unwrap().len(), 1, "one attempt without redirects is allowed");
        let kept = last_reply(&thread);
        assert_eq!((kept.http_status, kept.request_id.as_deref()), (Some(status), Some("req_7")));
        assert_eq!(kept.billing, BillingOutcome::NotMetered);
    }
}

/// Expired credentials with a refresh token.
fn expired(dir: &Dir, name: &str) -> PathBuf {
    let v = json!({"access_token": "old-access", "expires_at": 1, "refresh_token": "old-refresh",
        "client_id": "app_1", "email": "a@example.com"});
    dir.private(name, &v.to_string())
}

fn renewed() -> (u16, String) {
    (
        200,
        json!({"access_token": TOKEN, "refresh_token": "new-refresh", "expires_in": 3600})
            .to_string(),
    )
}

fn saved(file: &Path) -> Value {
    serde_json::from_str(&fs::read_to_string(file).unwrap()).unwrap()
}

#[test]
fn expired_token_is_renewed_once_and_recorded() {
    let dir = Dir::new();
    let (url, seen) = serve(vec![renewed(), answer("one"), answer("two")]);
    let file = expired(&dir, "a.json");
    let cfg = config(&url, &file);
    let thread = dir.0.join("thread");
    assert_eq!(ask(&cfg, "first", &thread).unwrap().assistant_text, "one");
    assert_eq!(ask(&cfg, "second", &thread).unwrap().assistant_text, "two");

    let seen = seen.lock().unwrap();
    assert_eq!(seen.len(), 3, "expected one renewal and two model calls");
    let (head, form) = seen[0].split_once("\r\n\r\n").unwrap();
    assert!(head.starts_with("POST /v1/oauth/token "), "{head}");
    assert_eq!(header(head, "Authorization"), None);
    assert_eq!(
        form,
        "grant_type=refresh_token&client_id=app_1&refresh_token=old-refresh\
                      &resource=https%3A%2F%2Fapi.openai.com%2Fv1"
    );
    assert_eq!(
        header(split(&seen[1]).0, "Authorization"),
        Some(format!("Bearer {TOKEN}").as_str())
    );

    let now = saved(&file);
    assert_eq!(
        (&now["access_token"], &now["refresh_token"]),
        (&json!(TOKEN), &json!("new-refresh"))
    );
    assert_eq!(
        (&now["email"], &now["renewal_started"]),
        (&json!("a@example.com"), &Value::Null)
    );
    assert!(now["expires_at"].as_u64().unwrap() > 1_700_000_000);
    assert_eq!(
        fs::metadata(&file).unwrap().permissions().mode() & 0o777,
        0o600
    );

    let (t, _) = journal::read(&thread).unwrap();
    let count = |f: fn(&Record) -> bool| t.records.iter().filter(|r| f(r)).count();
    assert_eq!(
        count(|r| matches!(
            r,
            Record::Intent {
                effect: Effect::Renewal { .. },
                ..
            }
        )),
        1
    );
    assert_eq!(
        count(|r| matches!(
            r,
            Record::Receipt {
                outcome: Outcome::Renewal {
                    sent: true,
                    error: None
                },
                ..
            }
        )),
        1
    );
    assert!(t.open_effects().is_empty());
    let log = fs::read_to_string(thread.join(journal::FILE)).unwrap();
    for secret in [TOKEN, "old-access", "old-refresh", "new-refresh"] {
        assert!(!log.contains(secret), "{secret}");
    }
}

/// A turn can outlast the token.
#[test]
fn token_expiring_during_a_turn_is_renewed() {
    if !cfg!(target_os = "macos") {
        return;
    }
    let dir = Dir::new();
    let asks = |id: &str, command: &str| {
        let call = json!({"type": "function_call", "id": format!("fc_{id}"), "call_id": id, "namespace": "skein",
            "name": "exec", "arguments": json!({"command": command}).to_string()});
        sse(&[
            created("luna"),
            json!({"type": "response.output_item.done", "item": call}),
            completed(json!([])),
        ])
    };
    // Each new token is valid for one request but not for the one after the next command.
    let short = |n: u8| {
        let new = json!({"access_token": format!("access-{n}"), "refresh_token": format!("refresh-{n}"), "expires_in": 5});
        (200, new.to_string())
    };
    // Start with an expired token so setup latency cannot decide whether the first request renews.
    // Renewal saves the token with F_FULLFSYNC before the post-save validity check. With a
    // two-second request requirement, five seconds leaves enough headroom for the save to cross
    // second boundaries. A 3.5-second command leaves less than the two seconds required for the
    // next request, so every subsequent request renews.
    let replies = vec![
        short(1),
        asks("a", "sleep 3.5"),
        short(2),
        asks("b", "sleep 3.5"),
        short(3),
        answer("done"),
    ];
    let (url, seen) = serve(replies);
    let v = json!({"access_token": "access-0", "expires_at": 1, "refresh_token": "refresh-0", "client_id": "app_1"});
    let mut cfg = config(&url, &dir.private("a.json", &v.to_string()));
    cfg["route"]["timeout_seconds"] = json!(2);
    cfg["view"] = json!({"read": [dir.0]});
    cfg["limits"] = json!({"max_wall_seconds": 28_800});
    let thread = dir.0.join("thread");
    assert_eq!(ask(&cfg, "first", &thread).unwrap().assistant_text, "done");

    let seen = seen.lock().unwrap();
    let used = |i: usize| {
        header(seen[i].split_once("\r\n\r\n").unwrap().0, "Authorization")
            .unwrap_or("none")
            .to_string()
    };
    let used: Vec<_> = (0..seen.len()).map(used).collect();
    assert_eq!(
        used,
        [
            "none",
            "Bearer access-1",
            "none",
            "Bearer access-2",
            "none",
            "Bearer access-3"
        ]
    );
    assert!(journal::read(&thread).unwrap().0.open_effects().is_empty());
}

#[test]
fn token_is_renewed_only_for_a_request() {
    let dir = Dir::new();
    let (url, seen) = serve(vec![answer("one")]);
    let thread = dir.0.join("thread");
    ask(&config(&url, &dir.sign_in()), "first", &thread).unwrap();
    // This thread is waiting for a message, so continuing it sends nothing.
    let run = parse(config(&url, &expired(&dir, "old.json"))).unwrap();
    let idle = execute_run(
        &run,
        "c",
        RunAction::Resend,
        Some(&thread),
        CrashStep::None,
        CancelBoundary::None,
    );
    assert!(idle.unwrap_err().contains("nothing to retry"));
    assert_eq!(seen.lock().unwrap().len(), 1);
}

// DESIGN.md PERM-12
#[test]
fn failed_renewal_never_reuses_an_uncertain_token() {
    let dir = Dir::new();
    let thrown = json!({"error": {"code": "invalid_grant", "message": "old-refresh"}}).to_string();
    let short = json!({"access_token": TOKEN, "expires_in": 3600}).to_string();
    for (n, (reply, why, may_retry)) in [
        ((400, thrown), "sign in again", false),
        (
            (200, "<html>".to_string()),
            "result of the renewal is unknown",
            false,
        ),
        ((200, short), "result of the renewal is unknown", false),
        ((503, "{}".to_string()), "try again later", true),
        ((429, "{}".to_string()), "try again later", true),
        (
            (302, "{}".to_string()),
            "result of the renewal is unknown",
            false,
        ),
        (
            (500, "{}".to_string()),
            "result of the renewal is unknown",
            false,
        ),
        (
            (504, "<html>".to_string()),
            "result of the renewal is unknown",
            false,
        ),
    ]
    .into_iter()
    .enumerate()
    {
        let (url, seen) = serve(vec![reply, renewed(), answer("fine")]);
        let file = expired(&dir, &format!("{n}.json"));
        let cfg = config(&url, &file);
        let thread = dir.0.join(format!("t{n}"));
        let err = ask(&cfg, "first", &thread).unwrap_err();
        assert!(
            err.contains(why) && !err.contains("old-refresh"),
            "{why}: {err}"
        );
        assert!(ask(&cfg, "first", &thread)
            .unwrap_err()
            .contains("duplicate op_id"));
        let (t, _) = journal::read(&thread).unwrap();
        let said = t
            .records
            .iter()
            .filter(|r| matches!(r, Record::Say { .. }))
            .count();
        assert_eq!(said, 1, "the message must not be recorded twice");
        let second = ask(&cfg, "second", &thread);
        if may_retry {
            assert_eq!(second.unwrap().assistant_text, "fine");
        } else {
            assert!(second.unwrap_err().contains("sign in again"));
            assert_eq!(
                seen.lock().unwrap().len(),
                1,
                "{why}: the old token must be sent only once"
            );
        }
    }
    // No server is listening, so nothing was sent and the token is still valid.
    let port = TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    let file = expired(&dir, "unreachable.json");
    let cfg = config(&format!("http://127.0.0.1:{port}/v1"), &file);
    assert!(ask(&cfg, "a", &dir.0.join("u"))
        .unwrap_err()
        .contains("nothing was sent"));
    assert_eq!(saved(&file)["refresh_token"], "old-refresh");
    assert_eq!(saved(&file)["renewal_started"], Value::Null);
}

// DESIGN.md PERM-12
#[test]
fn renewal_interrupted_by_a_crash_is_not_repeated() {
    let dir = Dir::new();
    // The server receives the request and never responds. The process is killed while it waits.
    let silent = TcpListener::bind("127.0.0.1:0").unwrap();
    let file = expired(&dir, "a.json");
    let cfg = config(
        &format!("http://{}/v1", silent.local_addr().unwrap()),
        &file,
    );
    let cfg_file = dir.private("cfg.json", &cfg.to_string());
    let thread = dir.0.join("thread");
    let mut run = std::process::Command::new(
        Path::new(env!("CARGO_BIN_EXE_skein")).with_file_name("examples/run"),
    )
    .args(["--prompt", "hi", "--config"])
    .arg(&cfg_file)
    .arg("--thread")
    .arg(&thread)
    .env("HOME", &dir.0)
    .stderr(std::process::Stdio::null())
    .spawn()
    .unwrap();
    let (mut asked, _) = silent.accept().unwrap();
    assert!(asked.read(&mut [0u8; 512]).unwrap() > 0);
    run.kill().unwrap();
    run.wait().unwrap();

    let (url, seen) = serve(vec![renewed(), answer("fine")]);
    let cfg = config(&url, &file);
    assert!(ask(&cfg, "second", &thread)
        .unwrap_err()
        .contains("was not completed"));
    assert!(seen.lock().unwrap().is_empty());
    // A new sign-in replaces the file, and the thread continues.
    fs::rename(dir.sign_in(), &file).unwrap();
    let (url, _) = serve(vec![answer("fine")]);
    assert_eq!(
        ask(&config(&url, &file), "third", &thread)
            .unwrap()
            .assistant_text,
        "fine"
    );
}

#[test]
fn concurrent_processes_renew_the_token_once() {
    let dir = Dir::new();
    let (url, seen) = serve(vec![renewed()]);
    let file = expired(&dir, "a.json");
    let runs: Vec<_> = (0..8)
        .map(|_| {
            let (path, url) = (
                file.to_str().unwrap().to_string(),
                chatgpt_auth::token_url(&url).unwrap(),
            );
            thread::spawn(move || chatgpt_auth::renew(&path, &url, Duration::from_secs(60)))
        })
        .collect();
    let done: Vec<_> = runs.into_iter().map(|r| r.join().unwrap()).collect();
    assert!(done.iter().all(|r| r.token.as_deref() == Ok(TOKEN)));
    assert_eq!(done.iter().filter(|r| r.sent).count(), 1);
    assert_eq!(seen.lock().unwrap().len(), 1);
}

#[test]
fn files_next_to_the_credential_file_are_protected() {
    if cfg!(target_os = "macos") {
        let dir = Dir::new();
        let file = dir.sign_in();
        let file = file.to_str().unwrap();
        for (name, protected) in [
            ("chatgpt.json.new", true),
            ("chatgpt.json.lock", true),
            ("notes.txt", false),
        ] {
            let other = dir.private(name, "x");
            let view: skein::config::ViewConfig =
                serde_json::from_value(json!({"read": [dir.0]})).unwrap();
            let view = skein::sandbox::View::open(&view.into(), Some(file)).unwrap();
            let done = view
                .run(
                    &format!("cat {}", other.display()),
                    Duration::from_secs(5),
                    || false,
                )
                .unwrap();
            assert_eq!(
                done.output.text().contains("not permitted"),
                protected,
                "{name}"
            );
        }
    }
    assert_eq!(
        chatgpt_auth::token_url("https://api.openai.com/v1").unwrap(),
        "https://auth.openai.com/api/accounts/oauth/token"
    );
}

/// OpenAI's own backend has silently changed the effort before. The response contains the actual
/// one, and Skein reports it.
#[test]
fn changed_effort_is_reported() {
    let dir = Dir::new();
    let with = |effort: Value| {
        let made = json!({"type": "response.created", "response": {"model": "luna", "reasoning": {"effort": "low"}}});
        let end = ended(
            "response.completed",
            json!({"output": [said("ok")], "reasoning": {"effort": effort}, "service_tier": "default"}),
        );
        sse(&[made, end])
    };
    let (url, _) = serve(vec![
        with(json!("medium")),
        with(json!("low")),
        with(json!("medium")),
    ]);
    let mut cfg = config(&url, &dir.sign_in());
    let thread = dir.0.join("thread");
    let told = || {
        let t = journal::read(&thread).unwrap().0;
        let mut teller = skein::events::EventBuilder::default();
        let events: Vec<Value> = t
            .records
            .iter()
            .flat_map(|r| teller.events_of(r))
            .map(|e| serde_json::to_value(e).unwrap())
            .collect();
        events.into_iter().rfind(|e| e["event"] == "reply").unwrap()
    };
    ask(&cfg, "a", &thread).unwrap();
    assert_eq!(
        last_reply(&thread).response_effort.as_deref(),
        Some("medium"),
        "the last reported status must be used"
    );
    assert_eq!(
        told()["differs"],
        "effort low was requested, but the provider reports medium"
    );
    ask(&cfg, "b", &thread).unwrap();
    assert_eq!(
        (&told()["differs"], &told()["effort_used"]),
        (&Value::Null, &Value::Null)
    );
    // No effort was requested, so the effort used is information, not a warning. Its tier is not
    // conclusive here.
    cfg["route"]
        .as_object_mut()
        .unwrap()
        .remove("reasoning_effort");
    ask(&cfg, "c", &thread).unwrap();
    assert_eq!(
        (&told()["differs"], &told()["effort_used"]),
        (&Value::Null, &json!("medium"))
    );
    assert_eq!(last_reply(&thread).response_tier, None);
}

#[test]
fn subscription_route_receives_images_in_its_format() {
    let dir = Dir::new();
    let (url, seen) = serve(vec![answer("A window.")]);
    let (cfg, thread) = (
        parse(config(&url, &dir.sign_in())).unwrap(),
        dir.0.join("thread"),
    );
    let file = dir.0.join("w.png");
    fs::write(&file, b"\x89PNG1").unwrap();
    let anchors = thread.with_extension("anchors");
    let pictures = vec![skein::picture::Picture::read(&file).unwrap()];
    let extras = RunOptions {
        anchors: Some(&anchors),
        pictures,
        ..RunOptions::default()
    };
    let go = RunAction::Say("what is it?");
    execute(
        &cfg,
        "op",
        go,
        Some(&thread),
        CrashStep::None,
        CancelBoundary::None,
        extras,
    )
    .unwrap();
    let seen = seen.lock().unwrap();
    assert_eq!(
        split(&seen[0]).1["input"][1],
        json!({"type": "message", "role": "user", "content": [
            {"type": "input_text", "text": "[picture: w.png]"},
            {"type": "input_image", "image_url": "data:image/png;base64,iVBORzE="},
            {"type": "input_text", "text": "what is it?"}]})
    );
    assert_rebuilt(&thread, &seen);
}

#[test]
fn chatgpt_models_are_read_from_the_account_list() {
    let model = |slug: &str, visibility: &str| {
        json!({"slug": slug, "visibility": visibility, "description": "Fast.", "context_window": 272_000,
            "supported_reasoning_levels": [{"effort": "low"}, {"effort": "ultra"}], "base_instructions": "Do."})
    };
    let list = json!({"models": [model("gpt-9-sol", "list"), model("internal", "hide"), model("claude-x", "list")]});
    let (url, seen) = serve(vec![
        (200, list.to_string()),
        (302, String::new()),
        (200, "{}".into()),
    ]);
    let dir = Dir::new();
    let sign_in = dir.sign_in();
    let request = || skein::provider::responses::offered_models(&url, sign_in.to_str().unwrap());
    let all = request().unwrap();
    assert_eq!(all.len(), 1, "{all:?}");
    let m = &all[0];
    assert_eq!(
        (m.model.as_str(), m.context_tokens),
        ("gpt-9-sol", Some(272_000))
    );
    assert_eq!(m.efforts, ["low"]);
    let head = seen.lock().unwrap()[0].to_lowercase();
    assert!(head.starts_with("get /v1/models http"), "{head}");
    assert!(
        head.contains(&format!("authorization: bearer {TOKEN}").to_lowercase()),
        "{head}"
    );

    // The access token is not sent to the target of a redirect.
    assert!(request().is_err());
    assert_eq!(seen.lock().unwrap().len(), 2);
    assert!(request().unwrap_err().contains("no models"));
}

/// Like a message, a request for the models may send the sign-in only to the service itself.
#[test]
fn refreshing_models_sends_no_token_to_another_address() {
    let dir = Dir::new();
    let (url, seen) = serve(vec![(200, "{}".into())]);
    let port = url.rsplit(':').next().unwrap();
    let elsewhere = format!("http://0.0.0.0:{port}");
    for expires_at in [99_999_999_999u64, 1] {
        let v = json!({"access_token": TOKEN, "refresh_token": "again", "expires_at": expires_at});
        let sign_in = dir.private("chatgpt.json", &v.to_string());
        assert!(
            skein::provider::responses::offered_models(&elsewhere, sign_in.to_str().unwrap())
                .is_err()
        );
        let routes = dir.0.join(".config/skein/routes");
        fs::create_dir_all(&routes).unwrap();
        for (base_url, confirmed) in [
            (elsewhere.as_str(), "2026-12-24"),
            (url.as_str(), "YYYY-MM-DD"),
        ] {
            let route = json!({"base_url": base_url, "model": "gpt-6-luna", "billing": "subscription", "stream": true,
                "credential_file": sign_in, "credits_blocked_on": confirmed});
            fs::write(routes.join("luna.json"), route.to_string()).unwrap();
            let o = std::process::Command::new(env!("CARGO_BIN_EXE_skein"))
                .args(["refresh", "--models"])
                .env("HOME", &dir.0)
                .output()
                .unwrap();
            let said = String::from_utf8(o.stderr).unwrap();
            assert!(!o.status.success() && said.contains("route luna"), "{said}");
        }
    }
    assert!(seen.lock().unwrap().is_empty());
}

#[test]
fn sign_in_file_written_by_login_program_is_accepted_for_renewal() {
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/chatgpt-token.json");
    let text = fs::read_to_string(&fixture).unwrap();
    let fixture_value: Value = serde_json::from_str(&text).unwrap();
    let dir = Dir::new();
    let file = dir.private("chatgpt.json", &text);
    let (url, seen) = serve(vec![renewed()]);
    let token_url = chatgpt_auth::token_url(&url).unwrap();
    let renewal = chatgpt_auth::renew(file.to_str().unwrap(), &token_url, Duration::from_secs(60));
    assert!(renewal.sent);
    assert_eq!(renewal.token.as_ref().unwrap(), TOKEN);
    let seen = seen.lock().unwrap();
    assert_eq!(seen.len(), 1);
    let (_, form) = seen[0].split_once("\r\n\r\n").unwrap();
    let client = fixture_value["client_id"].as_str().unwrap();
    let refresh = fixture_value["refresh_token"].as_str().unwrap();
    assert!(form.contains(&format!("client_id={client}")), "{form}");
    assert!(form.contains(&format!("refresh_token={refresh}")), "{form}");
    let saved = saved(&file);
    assert_eq!(
        (&saved["access_token"], &saved["refresh_token"]),
        (&json!(TOKEN), &json!("new-refresh"))
    );
    assert_eq!(
        &saved["ext_agent_host_id"],
        &fixture_value["ext_agent_host_id"]
    );
}

#[test]
fn stored_sign_in_and_route_readiness_are_checked_locally() {
    let dir = Dir::new();
    let path = dir.sign_in();
    let file = path.to_str().unwrap();
    assert_eq!(chatgpt_auth::check_stored_readiness(file), Ok(()));
    fs::set_permissions(&path, fs::Permissions::from_mode(0o644)).unwrap();
    assert!(chatgpt_auth::check_stored_readiness(file)
        .unwrap_err()
        .contains("chmod 600"));
    fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
    let started = json!({"access_token": TOKEN, "expires_at": 99_999_999_999u64,
        "renewal_started": 1});
    fs::write(&path, started.to_string()).unwrap();
    assert!(chatgpt_auth::check_stored_readiness(file)
        .unwrap_err()
        .contains("previous renewal was not completed"));
    let expired = json!({"access_token": TOKEN, "expires_at": 1});
    fs::write(&path, expired.to_string()).unwrap();
    assert!(chatgpt_auth::check_stored_readiness(file)
        .unwrap_err()
        .contains("the ChatGPT sign-in has expired"));
    let refreshable = json!({"access_token": TOKEN, "expires_at": 1,
        "refresh_token": "refresh-token-0123"});
    fs::write(&path, refreshable.to_string()).unwrap();
    assert_eq!(chatgpt_auth::check_stored_readiness(file), Ok(()));

    let cfg = parse(config("https://api.openai.com/v1", &path)).unwrap();
    assert_eq!(
        skein::role::check_route_readiness(&dir.0, &cfg.route),
        skein::role::RouteReadiness::UnverifiableOffline(
            "account status not verified offline".into()
        )
    );
    let missing = dir.0.join("absent.json");
    let cfg = parse(config("https://api.openai.com/v1", &missing)).unwrap();
    assert_eq!(
        skein::role::check_route_readiness(&dir.0, &cfg.route),
        skein::role::RouteReadiness::NotReady(
            "chatgpt_sign_in_required: sign in with: skein login chatgpt".into()
        )
    );
    fs::write(&path, started.to_string()).unwrap();
    let cfg = parse(config("https://api.openai.com/v1", &path)).unwrap();
    assert!(matches!(
        skein::role::check_route_readiness(&dir.0, &cfg.route),
        skein::role::RouteReadiness::NotReady(note) if note.contains("previous renewal was not completed")
    ));
}

#[test]
fn chatgpt_login_runs_in_the_engine_without_a_helper_program() {
    let dir = Dir::new();
    let folder = dir.0.join(".config/skein");
    fs::create_dir_all(&folder).unwrap();
    let file = folder.join("chatgpt.json");
    fs::write(&file, "{not json").unwrap();
    fs::set_permissions(&file, fs::Permissions::from_mode(0o600)).unwrap();
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_skein"))
        .args(["login", "chatgpt"])
        .env("HOME", &dir.0)
        .output()
        .unwrap();
    let said = String::from_utf8_lossy(&output.stderr);
    assert!(!output.status.success(), "{said}");
    assert!(said.contains("not a saved ChatGPT sign-in"), "{said}");
    assert!(!said.contains("skein-login"), "{said}");
}

// DESIGN.md COST-04
#[test]
fn subscription_turn_is_bounded_by_request_limit() {
    if !cfg!(target_os = "macos") {
        return;
    }
    let dir = Dir::new();
    let asks = |id: &str| {
        let call = json!({
            "type": "function_call",
            "id": format!("fc_{id}"),
            "call_id": id,
            "namespace": "skein",
            "name": "exec",
            "arguments": json!({"command": "true"}).to_string()
        });
        sse(&[
            created("luna"),
            json!({"type": "response.output_item.done", "item": call}),
            completed(json!([])),
        ])
    };
    let (url, seen) = serve(vec![asks("1"), asks("2"), asks("3")]);
    let mut cfg = config(&url, &dir.sign_in());
    cfg["view"] = json!({"read": [dir.0]});
    cfg["limits"] = json!({"max_requests": 2, "max_wall_seconds": 30});
    let thread = dir.0.join("thread");
    let err = ask(&cfg, "keep running", &thread).unwrap_err();
    assert!(
        err.contains("max_requests") || err.contains("request limit"),
        "expected subscription turn to stop at request limit, got: {err}"
    );
    assert_eq!(seen.lock().unwrap().len(), 2);
}
