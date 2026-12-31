//! The commands that read, search and delete stored threads (`src/cli/desk.rs`). Reading a thread
//! must not have side effects. The tests of the application are in `app/tests`.

use serde_json::{json, Value};
use skein::config::Billing;
use skein::journal::{self, Effect, Journal, ModelRequest, Outcome, Record};
use skein::money::{BillingOutcome, PicoUsd};
use skein::provider::{Api, ModelReply, ReplyStatus, ToolCall, ToolCallFunction};
use skein::spend::Spend;
use skein::terms::{Route, Terms};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::SystemTime;

struct Home(PathBuf);

impl Home {
    fn new() -> Self {
        static N: AtomicUsize = AtomicUsize::new(0);
        let n = N.fetch_add(1, Ordering::SeqCst);
        let p = std::env::temp_dir().join(format!("skein-desk-{}-{n}", std::process::id()));
        fs::create_dir_all(&p).unwrap();
        Self(p.canonicalize().unwrap())
    }
    fn dir(&self, role: &str, name: &str) -> PathBuf {
        self.0
            .join(".local/state/skein/threads")
            .join(role)
            .join(name)
    }
    /// A thread with these records. The writer is released unless it is kept.
    fn thread(&self, role: &str, name: &str, records: Vec<Record>) -> Journal {
        let dir = self.dir(role, name);
        fs::create_dir_all(&dir).unwrap();
        let mut j = Journal::open_for(&dir, Some(role)).unwrap();
        j.append(Record::Terms(Box::new(terms()))).unwrap();
        records.into_iter().for_each(|r| j.append(r).unwrap());
        j
    }
    fn skein(&self, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_skein"))
            .args(args)
            .env("HOME", &self.0)
            .stdin(Stdio::null())
            .output()
            .unwrap()
    }
    fn data(&self, args: &[&str]) -> Value {
        let o = self.skein(args);
        assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
        serde_json::from_slice(&o.stdout).unwrap()
    }
    /// The events of a thread, and its state.
    fn events(&self, args: &[&str]) -> (Vec<Value>, Value) {
        let o = self.skein(args);
        assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
        let mut lines: Vec<Value> = o
            .stdout
            .split(|b| *b == b'\n')
            .filter(|l| !l.is_empty())
            .map(|l| serde_json::from_slice(l).unwrap())
            .collect();
        assert!(lines
            .iter()
            .all(|l| l["v"] == 2 && l["thread"].as_str().unwrap().len() == 32));
        let state = lines.pop().unwrap();
        assert_eq!(state["event"], "state");
        (lines, state)
    }
    fn list(&self) -> BTreeMap<String, Value> {
        let v = self.data(&["list", "-j"]);
        assert_eq!(v["skein_list"], 2);
        v["threads"]
            .as_array()
            .unwrap()
            .iter()
            .map(|a| (a["name"].as_str().unwrap().to_string(), a.clone()))
            .collect()
    }
    /// Every file and directory, with its size and modification time.
    fn everything(&self) -> BTreeMap<PathBuf, (u64, SystemTime)> {
        fn walk(dir: &Path, out: &mut BTreeMap<PathBuf, (u64, SystemTime)>) {
            for e in fs::read_dir(dir).unwrap() {
                let (p, m) = (e.as_ref().unwrap().path(), e.unwrap().metadata().unwrap());
                if m.is_dir() {
                    walk(&p, out);
                }
                out.insert(p, (m.len(), m.modified().unwrap()));
            }
        }
        let mut out = BTreeMap::new();
        walk(&self.0, &mut out);
        out
    }
}

impl Drop for Home {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn terms() -> Terms {
    let route = Route {
        name: "mock".into(),
        base_url: "http://127.0.0.1:1".into(),
        model: "mock".into(),
        billing: Billing::Local,
        providers: vec![],
        effort: None,
        effort_pinned: false,
        tier: None,
        key_file: None,
        only_from: None,
        only_as: None,
        settings: None,
    };
    Terms {
        folder: "/".into(),
        system: None,
        tool_guidance: None,
        access: skein::access::Access::default(),
        prompts: None,
        legacy: false,
        delegation: None,
        delegation_pinned: false,
        origin: None,
        view_notice: None,
        route,
    }
}

fn say(text: &str) -> Record {
    Record::say(text)
}

fn request(id: &str) -> Record {
    let effect = Effect::Model(ModelRequest {
        api: Api::Chat,
        base_url: "http://127.0.0.1:1".into(),
        billing: None,
        system: None,
        params: json!({"model": "mock"}),
        request_sha256: "0".repeat(64),
        price: None,
        reserved: PicoUsd::ZERO,
    });
    Record::Intent {
        id: id.into(),
        effect,
    }
}

fn command(id: &str) -> ToolCall {
    ToolCall {
        id: id.into(),
        kind: "function".into(),
        function: ToolCallFunction {
            name: "exec".into(),
            arguments: r#"{"command":"ls"}"#.into(),
        },
    }
}

fn reply(
    id: &str,
    status: ReplyStatus,
    text: &str,
    tool_calls: Vec<ToolCall>,
    error: Option<&str>,
) -> Record {
    let mut m = ModelReply::without_reply(
        status,
        BillingOutcome::Unknown {
            reason: "test".into(),
            reported_cost_picos: None,
        },
        String::new(),
    );
    (m.text, m.tool_calls, m.error) = (text.into(), tool_calls, error.map(str::to_string));
    Record::Receipt {
        id: id.into(),
        duration_ms: 5,
        outcome: Outcome::Model(Box::new(m)),
    }
}

fn answer(id: &str, text: &str) -> Record {
    reply(id, ReplyStatus::Completed, text, vec![], None)
}

// DESIGN.md JRN-01
#[test]
fn thread_state_is_derived_from_the_journal() {
    let h = Home::new();
    assert!(h.list().is_empty());
    assert_eq!(
        h.everything().len(),
        0,
        "viewing an empty list must create no files"
    );

    let finished = vec![
        say("first"),
        request("a"),
        answer("a", "one"),
        say("second"),
        request("b"),
        answer("b", "two"),
    ];
    drop(h.thread("look", "finished", finished.clone()));
    drop(h.thread(
        "look",
        "failed",
        vec![
            say("q"),
            request("a"),
            reply("a", ReplyStatus::Refused, "", vec![], Some("HTTP 503")),
        ],
    ));
    drop(h.thread("look", "lost-request", vec![say("q"), request("a")]));
    let tool = vec![
        say("q"),
        request("a"),
        reply(
            "a",
            ReplyStatus::Completed,
            "I will look.",
            vec![command("c")],
            None,
        ),
    ];
    drop(h.thread("look", "between", tool.clone()));
    let started = [
        tool,
        vec![Record::Intent {
            id: "t".into(),
            effect: Effect::Tool(command("c")),
        }],
    ]
    .concat();
    drop(h.thread("look", "lost-command", started));
    drop(h.thread("look", "not-asked", vec![]));
    drop(h.thread("look", "torn", finished.clone()));
    let torn = h.dir("look", "torn").join(journal::FILE);
    let whole = fs::read(&torn).unwrap();
    fs::write(&torn, &whole[..whole.len() - 9]).unwrap();
    drop(h.thread("look", "corrupt", finished.clone()));
    let corrupt = h.dir("look", "corrupt").join(journal::FILE);
    let mut bytes = fs::read(&corrupt).unwrap();
    let at = bytes.len() / 2;
    bytes[at] ^= 1;
    fs::write(&corrupt, bytes).unwrap();
    let _held = h.thread("look", "working", vec![say("q"), request("a")]);
    // A lock path that cannot be inspected on either platform: a symbolic link to itself makes
    // opening or resolving it fail, so the thread state is unknown.
    drop(h.thread("look", "unknown-lock", vec![say("q")]));
    let unknown_lock = h.dir("look", "unknown-lock").join("writer.lock");
    fs::remove_file(&unknown_lock).unwrap();
    std::os::unix::fs::symlink("writer.lock", &unknown_lock).unwrap();
    // Not a thread, so there is nothing to report.
    fs::create_dir_all(h.dir("look", "empty-folder")).unwrap();

    let before = h.everything();
    let list = h.list();
    let state = |n: &str| {
        (
            list[n]["state"].as_str().unwrap(),
            list[n]["detail"].as_str().unwrap_or(""),
        )
    };
    assert_eq!(state("finished"), ("finished", ""));
    assert_eq!(
        (&list["finished"]["asked"], &list["finished"]["answer"]),
        (&json!("first"), &json!("two"))
    );
    assert_eq!(state("failed"), ("failed", "HTTP 503"));
    assert_eq!(
        state("lost-request"),
        (
            "stopped",
            "request interrupted; delivery and outcome unknown"
        )
    );
    assert_eq!(
        state("lost-command"),
        (
            "stopped",
            "command interrupted; execution and outcome unknown"
        )
    );
    assert_eq!(
        state("between"),
        ("stopped", "the thread ended before there was an answer")
    );
    assert_eq!(
        list["between"]["answer"],
        Value::Null,
        "text before a tool call must not count as the answer"
    );
    assert_eq!(
        state("not-asked"),
        ("stopped", "the thread contains no question")
    );
    assert_eq!(
        (state("torn").0, state("corrupt").0),
        ("damaged", "damaged")
    );
    assert_eq!(state("working"), ("working", ""));
    assert_eq!(state("unknown-lock").0, "unknown");
    assert_eq!(list.len(), 10);

    // The suggested command works as printed. A new question does not need one.
    let way = |n: &str| list[n]["resume_command"].as_str().unwrap_or("").to_string();
    for name in ["lost-request", "between", "lost-command", "failed"] {
        assert_eq!(
            (way(name), &list[name]["needs"]),
            (format!("skein retry {name}"), &Value::Null)
        );
    }
    for name in ["finished", "not-asked", "corrupt", "working"] {
        assert_eq!(way(name), "", "{name}");
    }

    // The list cannot determine whether the thread is in use, so it does not report the thread as
    // free and suggests no command.
    let unknown = list["unknown-lock"].clone();
    assert!(
        unknown["state"] == "unknown"
            && unknown["detail"]
                .as_str()
                .unwrap()
                .contains("can't determine")
    );
    assert_eq!(
        (&unknown["resume_command"], &unknown["needs"]),
        (&Value::Null, &Value::Null)
    );

    for name in list.keys() {
        let (_, one) = h.events(&["show", "-j", name]);
        for field in ["name", "state", "detail", "resume_command", "needs"] {
            assert_eq!(one[field], list[name][field], "{name}: {field}");
        }
    }
    assert_eq!(
        h.everything(),
        before,
        "viewing must write nothing, not even a lock file"
    );
}

// DESIGN.md JRN-06
#[test]
fn reading_neither_requires_nor_creates_a_lock_file() {
    let h = Home::new();
    drop(h.thread(
        "look",
        "aaaa",
        vec![say("q"), request("a"), answer("a", "x")],
    ));
    let lock = h.dir("look", "aaaa").join("writer.lock");
    fs::remove_file(&lock).unwrap();
    assert_eq!(h.list()["aaaa"]["state"], "finished");
    assert!(!lock.exists());
}

fn kinds(events: &[Value]) -> Vec<&str> {
    events
        .iter()
        .map(|e| e["event"].as_str().unwrap())
        .collect()
}

/// The engine interprets the records, and front ends only display the result.
#[test]
fn events_report_cost_losses_and_outcome() {
    let h = Home::new();
    let long = "long ".repeat(20_000);
    let plan = |id: &str| {
        let Record::Intent {
            effect: Effect::Model(m),
            ..
        } = request(id)
        else {
            unreachable!()
        };
        Record::Intent {
            id: id.into(),
            effect: Effect::Model(ModelRequest {
                api: Api::Responses,
                billing: Some(Billing::Subscription),
                ..m
            }),
        }
    };
    let priced = |id: &str, billing| {
        let mut m = ModelReply::without_reply(ReplyStatus::Completed, billing, String::new());
        (m.text, m.error, m.prompt_tokens) = ("ok".into(), None, Some(7));
        Record::Receipt {
            id: id.into(),
            duration_ms: 5,
            outcome: Outcome::Model(Box::new(m)),
        }
    };
    let tool = |id: &str| Record::Intent {
        id: id.into(),
        effect: Effect::Tool(command("c")),
    };
    let ran = Record::Receipt {
        id: "t".into(),
        duration_ms: 0,
        outcome: Outcome::Tool(journal::ToolResult {
            ran: true,
            error: None,
            content: json!({"output": "x\ny", "exit_code": 3, "omitted_bytes": 9}).to_string(),
            used: Some(journal::Used {
                user_us: 1_500_000,
                system_us: 20_000,
                peak_rss_bytes: None,
            }),
        }),
    };
    drop(h.thread(
        "look",
        "aaaa",
        vec![
            say("one"),
            request("a"),
            reply(
                "a",
                ReplyStatus::Completed,
                "I look.",
                vec![command("c")],
                None,
            ),
            tool("t"),
            ran,
            request("b"),
            priced(
                "b",
                BillingOutcome::Settled {
                    cost_picos: PicoUsd::from_picos(12).unwrap(),
                },
            ),
            say("two"),
            plan("c"),
            priced("c", BillingOutcome::NotMetered),
            say("three"),
            plan("d"),
            say("four"),
            request("e"),
            reply("e", ReplyStatus::Refused, "", vec![], Some("busy")),
            say("five"),
            request("f"),
            answer("f", &long),
            say("six"),
            request("g"),
            tool("lost"),
        ],
    ));
    let (events, state) = h.events(&["show", "-j", "aaaa"]);
    assert_eq!(
        kinds(&events),
        [
            "began", "terms", "said", "model", "request", "reply", "tool", "tool_end", "request",
            "reply", "finished", "said", "request", "reply", "finished", "said", "request", "lost",
            "stopped", "said", "request", "reply", "failed", "said", "request", "reply",
            "finished", "said", "request", "tool", "lost", "lost", "stopped",
        ]
    );
    let of = |kind: &str| {
        events
            .iter()
            .filter(|e| e["event"] == kind)
            .collect::<Vec<_>>()
    };
    let costs: Vec<&Value> = of("reply").iter().map(|e| &e["cost"]["kind"]).collect();
    assert_eq!(
        costs,
        ["unknown", "settled", "not_metered", "unknown", "unknown"]
    );
    assert_eq!(
        (
            &of("reply")[1]["cost"]["picos"],
            &of("reply")[1]["tokens_in"],
            &of("reply")[1]["tokens_out"]
        ),
        (&json!(12), &json!(7), &Value::Null)
    );
    let payers: Vec<&Value> = of("request").iter().map(|e| &e["payer"]).collect();
    assert_eq!(
        payers,
        [
            "not_recorded",
            "not_recorded",
            "plan",
            "plan",
            "not_recorded",
            "not_recorded",
            "not_recorded"
        ]
    );
    // An unanswered request costs nothing on a subscription but may on other routes. A lost command
    // has no cost.
    let lost: Vec<&Value> = of("lost").iter().map(|e| &e["cost"]).collect();
    assert_eq!(
        lost,
        [
            &json!({"kind": "not_metered"}),
            &json!({"kind": "unknown"}),
            &Value::Null
        ]
    );
    let end = of("tool_end")[0];
    assert_eq!(
        (
            &end["ok"],
            &end["end"],
            &end["output"],
            &end["omitted_bytes"],
            &end["ms"]
        ),
        (
            &json!(false),
            &json!("exit 3"),
            &json!("x\ny"),
            &json!(9),
            &json!(0)
        )
    );
    // The peak memory of a process is unknown here, which is not the same as zero.
    assert_eq!(
        end["used"],
        json!({"user_us": 1_500_000, "system_us": 20_000})
    );
    assert_eq!(
        of("reply")[4]["text"],
        long.as_str(),
        "files stored beside the journal must be included"
    );
    assert_eq!(of("said")[0]["by"], "owner");
    assert!(
        events
            .iter()
            .filter(|e| e["seq"].is_u64())
            .all(|e| e["at"].is_u64()),
        "every record must have a time"
    );
    assert!(
        of("lost")[2]["seq"].is_null() && of("stopped")[1]["seq"].is_null(),
        "a value that was not recorded must be absent"
    );
    assert_eq!(
        (&state["state"], &state["resend"]),
        (&json!("stopped"), &json!(true))
    );
}

/// From before times, speakers and settings were recorded. Missing data is not invented.
#[test]
fn missing_data_in_older_threads_stays_missing() {
    let h = Home::new();
    let dir = h.dir("look", "older");
    fs::create_dir_all(&dir).unwrap();
    let zeros = "0".repeat(64);
    let records = [
        json!({"kind": "open", "thread": "a".repeat(32), "renderer": 1, "unix_ms": 5, "role": "look"}),
        json!({"kind": "say", "text": "q"}),
        json!({"kind": "intent", "id": "a", "effect": {"effect": "model", "api": "responses", "base_url": "https://api.openai.com/v1", "system": null, "params": {"model": "m"}, "request_sha256": zeros, "reserved": 0}}),
    ];
    let (mut log, mut prev) = (String::new(), zeros.clone());
    for (i, r) in records.iter().enumerate() {
        let (seq, body) = (i + 1, r.to_string());
        let sha = skein::durability::sha256_hex(format!("HJNL2|{seq}|{prev}|{body}").as_bytes());
        log += &format!(
            "HJNL2 {seq} {} {prev} {sha}\n{body}\nEND {sha}\n",
            body.len()
        );
        prev = sha;
    }
    fs::write(dir.join(journal::FILE), &log).unwrap();
    let before = h.everything();
    let (events, state) = h.events(&["show", "-j", "older"]);
    assert_eq!(
        kinds(&events),
        ["began", "said", "model", "request", "lost", "stopped"]
    );
    assert!(events.iter().all(|e| e.get("at").is_none()), "{events:?}");
    assert_eq!(
        (&events[0]["version"], &events[1]["by"], &state["folder"]),
        (&Value::Null, &Value::Null, &Value::Null)
    );
    assert_eq!(
        events[3]["payer"], "plan",
        "the image type must come from the recorded format"
    );
    assert_eq!(
        (&state["needs"], &state["resume_command"]),
        (&json!("folder"), &Value::Null),
        "a command record must not contain the directory"
    );
    assert_eq!(h.everything(), before);

    // A fork names its origin, and does not invent data for the copied part.
    let fork = h.skein(&["fork", "older"]);
    assert_eq!(String::from_utf8(fork.stdout).unwrap(), "older-2\n");
    let copy = journal::export(&h.dir("look", "older-2")).unwrap();
    assert_eq!(
        copy["records"][0]["forked_from"],
        json!({"thread": "a".repeat(32), "records": 2})
    );
    assert_eq!(copy["records"][1], records[1]);
    assert!(copy["records"][0]["at"].is_u64());
}

#[test]
fn thread_names_are_scoped_by_role_and_sorted_by_start() {
    let h = Home::new();
    for (role, name) in [("look", "bbbb"), ("dev", "bbbb"), ("look", "aaaa")] {
        drop(h.thread(role, name, vec![say(role)]));
        std::thread::sleep(std::time::Duration::from_millis(3));
    }
    let v = h.data(&["list", "-j"]);
    let names: Vec<&str> = v["threads"]
        .as_array()
        .unwrap()
        .iter()
        .map(|a| a["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["look:bbbb", "dev:bbbb", "aaaa"]);
    assert_eq!(h.events(&["show", "-j", "dev:bbbb"]).1["asked"], "dev");
    assert_eq!(
        h.events(&["show", "-j", "aa"]).1["name"],
        "aaaa",
        "a unique prefix must identify the thread"
    );
    let o = h.skein(&["stop", "bbbb"]);
    assert_eq!(
        String::from_utf8_lossy(&o.stderr),
        "skein: \"bbbb\" is ambiguous: dev:bbbb, look:bbbb; try: skein list\n"
    );
    assert!(
        !h.skein(&["show", "-j", "bbbb"]).status.success(),
        "an ambiguous prefix must not select a thread"
    );
}

#[test]
fn ambiguous_or_invalid_names_are_rejected() {
    let h = Home::new();
    for args in [
        &["show", "-j", "nobody"][..],
        &["show", "-j", "../../etc"],
        &["show", "-jl", "x"],
        &["list", "-l"],
        &["show", "-j"],
    ] {
        let o = h.skein(args);
        assert!(
            o.status.code() == Some(2) && o.stdout.is_empty(),
            "{args:?}"
        );
    }
}

/// One line per thread, identical in a pipe and on a terminal, and no output without threads.
#[test]
fn list_has_machine_readable_output() {
    let h = Home::new();
    let list = || String::from_utf8(h.skein(&["list"]).stdout).unwrap();
    assert_eq!(list(), "");
    drop(h.thread(
        "look",
        "aaaa",
        vec![
            say("first\nof \u{1b}[31mtwo"),
            request("a"),
            answer("a", "x"),
        ],
    ));
    std::thread::sleep(std::time::Duration::from_millis(3));
    drop(h.thread("look", "longer", vec![say("second")]));
    let all = list();
    let lines: Vec<&str> = all.lines().collect();
    assert_eq!(lines.len(), 2, "{all}");
    assert!(
        lines[0].starts_with("aaaa    finished  20")
            && lines[0].ends_with("  first of \u{fffd}[31mtwo"),
        "{all}"
    );
    assert!(
        lines[1].starts_with("longer  stopped   20")
            && lines[1].ends_with("  second  — the thread ended before there was an answer"),
        "{all}"
    );
}

#[test]
fn list_includes_a_failure_reason() {
    let h = Home::new();
    drop(h.thread(
        "look",
        "broken",
        vec![
            say("fix the build"),
            request("a"),
            reply("a", ReplyStatus::Refused, "", vec![], Some("HTTP 503")),
        ],
    ));
    let out = String::from_utf8(h.skein(&["list"]).stdout).unwrap();
    let line = out.lines().next().unwrap_or_default();
    assert!(
        line.contains("failed") && line.ends_with("fix the build  — HTTP 503"),
        "{out}"
    );
}

#[test]
fn search_covers_all_threads_and_sets_its_exit_code() {
    let h = Home::new();
    let ran = Record::Receipt {
        id: "t".into(),
        duration_ms: 1,
        outcome: Outcome::Tool(journal::ToolResult {
            ran: true,
            error: None,
            content: json!({"output": "one\n  Needle here\nthree", "exit_code": 0}).to_string(),
            used: None,
        }),
    };
    let tool = Record::Intent {
        id: "t".into(),
        effect: Effect::Tool(command("c")),
    };
    drop(h.thread(
        "look",
        "aaaa",
        vec![
            say("a needle?"),
            request("a"),
            reply("a", ReplyStatus::Completed, "", vec![command("c")], None),
            tool,
            ran,
            request("b"),
            answer("b", "No\nneedle."),
        ],
    ));
    drop(h.thread("look", "bbbb", vec![say("else")]));
    let o = h.skein(&["search", "NEEDLE"]);
    assert_eq!(
        (o.status.code(), String::from_utf8_lossy(&o.stdout).as_ref()),
        (
            Some(0),
            "aaaa: a needle?\naaaa: Needle here\naaaa: needle.\n"
        )
    );
    let o = h.skein(&["search", "zebra"]);
    assert!(
        o.status.code() == Some(1) && o.stdout.is_empty() && o.stderr.is_empty(),
        "{o:?}"
    );
}

/// The last answer is written to a file completely or not at all.
#[test]
fn last_prints_an_answer_or_fails() {
    let h = Home::new();
    let one = vec![say("q"), request("a"), answer("a", "One\n\nanswer.\n")];
    drop(h.thread("look", "done", one.clone()));
    drop(
        h.thread(
            "look",
            "failed",
            [
                one.clone(),
                vec![
                    say("r"),
                    request("b"),
                    reply("b", ReplyStatus::Refused, "half an", vec![], Some("busy")),
                ],
            ]
            .concat(),
        ),
    );
    drop(h.thread("look", "nothing", vec![]));
    let _held = h.thread(
        "look",
        "working",
        [one, vec![say("r"), request("b")]].concat(),
    );
    let last = |n: &str| h.skein(&["show", "-l", n]);
    let o = last("done");
    assert_eq!(
        (o.status.code(), String::from_utf8_lossy(&o.stdout).as_ref()),
        (Some(0), "One\n\nanswer.\n")
    );
    for (name, why) in [
        ("failed", "busy; try: skein retry failed"),
        ("nothing", "contains no question"),
        ("working", "no answer yet; try: skein show -fl working"),
    ] {
        let o = last(name);
        assert!(
            o.status.code() == Some(1)
                && o.stdout.is_empty()
                && String::from_utf8_lossy(&o.stderr).contains(why),
            "{name}: {o:?}"
        );
    }
}

/// A crash interrupted the next question. The answer before it is not the last answer.
#[test]
fn partial_read_of_a_damaged_thread_is_reported() {
    let h = Home::new();
    drop(h.thread(
        "look",
        "torn",
        vec![say("q"), request("a"), answer("a", "Old needle."), say("r")],
    ));
    let file = h.dir("look", "torn").join(journal::FILE);
    let whole = fs::read(&file).unwrap();
    fs::write(&file, &whole[..whole.len() - 9]).unwrap();
    for args in [["show", "-l", "torn"], ["show", "-fl", "torn"]] {
        let o = h.skein(&args);
        let err = String::from_utf8_lossy(&o.stderr).into_owned();
        assert!(o.status.code() == Some(1) && o.stdout.is_empty(), "{o:?}");
        assert!(
            err.contains("damaged")
                && err.ends_with("; try: skein show torn\n")
                && err.lines().count() == 1,
            "{err}"
        );
    }
    let o = h.skein(&["search", "needle"]);
    assert_eq!(
        (o.status.code(), String::from_utf8_lossy(&o.stdout).as_ref()),
        (Some(0), "torn: Old needle.\n")
    );
    assert!(
        String::from_utf8_lossy(&o.stderr).starts_with("skein: only part of torn was searched: "),
        "{o:?}"
    );
}

fn paid(id: &str) -> Record {
    match answer(id, "A needle.") {
        Record::Receipt {
            id,
            duration_ms,
            outcome: Outcome::Model(mut m),
        } => {
            m.billing = BillingOutcome::Settled {
                cost_picos: PicoUsd::from_picos(120_000_000_000).unwrap(),
            };
            Record::Receipt {
                id,
                duration_ms,
                outcome: Outcome::Model(m),
            }
        }
        r => r,
    }
}

// DESIGN.md DEL-01 DEL-02 DEL-03
#[test]
fn deleting_a_thread_keeps_only_its_usage() {
    let h = Home::new();
    let talk = || {
        vec![
            say("Where is the needle?"),
            request("a"),
            paid("a"),
            say("And now?"),
            request("b"),
            answer("b", ""),
        ]
    };
    let j = h.thread("look", "first", talk());
    let state = h.0.join(".local/state/skein");
    fs::create_dir_all(state.join("drafts")).unwrap();
    fs::write(
        state.join("drafts").join(j.thread().id()),
        "a needle in an unsent draft",
    )
    .unwrap();
    // The other threads repeat the same requests, as a fork would.
    drop((
        j,
        h.thread("look", "second", talk()),
        h.thread("look", "torn-off", vec![say("never asked")]),
    ));
    let cost = || String::from_utf8(h.skein(&["cost"]).stdout).unwrap();
    let before = cost();
    assert!(
        before.contains("$0.12") && before.lines().count() == 3,
        "{before}"
    );
    let stats = || h.data(&["stats", "-j"])["periods"].clone();
    let used = stats();
    assert_eq!(used[3]["usage"]["requests"], 2, "{used}");

    let refused = |args: &[&str], why: &str| {
        let (o, all) = (h.skein(args), h.everything());
        assert!(
            !o.status.success() && String::from_utf8_lossy(&o.stderr).contains(why),
            "{o:?}"
        );
        assert_eq!(h.list().len(), 3, "{all:?}");
    };
    refused(&["rm", "fir"], "enter the full name: first");
    let held = skein::follow::attend(&h.dir("look", "first")).unwrap();
    refused(&["rm", "first"], "skein stop first");
    drop(held);
    let file = h.dir("look", "second").join(journal::FILE);
    let whole = fs::read(&file).unwrap();
    let mut bytes = whole.clone();
    bytes[whole.len() / 2] ^= 1;
    fs::write(&file, bytes).unwrap();
    refused(
        &["rm", "second"],
        "to delete it manually, remove this directory: ",
    );
    fs::write(&file, whole).unwrap();

    for (name, left) in [("first", 2), ("look:second", 1), ("torn-off", 0)] {
        let o = h.skein(&["rm", name]);
        assert!(o.status.success() && o.stderr.is_empty(), "{o:?}");
        assert_eq!((h.list().len(), cost()), (left, before.clone()), "{name}");
        assert_eq!(stats(), used, "{name}");
    }
    let mut retained_calls = 0usize;
    for (path, _) in h.everything().iter().filter(|(p, _)| p.is_file()) {
        let raw = fs::read(path).unwrap();
        let body = String::from_utf8_lossy(&raw);
        assert!(!body.contains("needle"), "{path:?}");
        // DESIGN.md DEL-03: retained accounting records may contain only allowed fields.
        if path.parent() == Some(state.join("spent").as_path())
            && path.extension().and_then(|e| e.to_str()) == Some("json")
        {
            let doc: Value = serde_json::from_slice(&raw).unwrap();
            let obj = doc.as_object().unwrap();
            let allowed_call = [
                "day",
                "model",
                "through",
                "billing",
                "on_a_plan",
                "usage",
                "by_subagent",
                "search",
            ];
            let allowed_usage = ["tokens_in", "tokens_cached", "tokens_out", "ms"];
            for (_id, entry) in obj {
                retained_calls += 1;
                let call = entry.as_object().unwrap();
                for key in call.keys() {
                    assert!(
                        allowed_call.contains(&key.as_str()),
                        "unexpected retained call key {key:?} in {path:?}"
                    );
                }
                if let Some(usage) = call.get("usage").and_then(Value::as_object) {
                    for key in usage.keys() {
                        assert!(
                            allowed_usage.contains(&key.as_str()),
                            "unexpected retained usage key {key:?} in {path:?}"
                        );
                    }
                }
            }
        }
    }
    assert!(retained_calls >= 2, "expected retained accounting calls");
    assert_eq!(h.skein(&["rm", "first"]).status.code(), Some(2));
}

/// Copies and forks contain the same requests, but not all contain the same information.
// DESIGN.md DEL-02 COST-06
#[test]
fn deleting_copies_and_forks_does_not_change_the_total_cost() {
    let h = Home::new();
    let state = h.0.join(".local/state/skein");
    let cost = || {
        let o = h.skein(&["cost"]);
        (String::from_utf8(o.stdout).unwrap(), o.status.success())
    };
    // A fork created during the request, several times, because the order of files varies.
    for n in 0..4 {
        drop(h.thread(
            "look",
            &format!("fork{n}"),
            vec![say("Where?"), request("a")],
        ));
    }
    drop(h.thread(
        "look",
        "whole",
        vec![say("Where?"), request("a"), paid("a")],
    ));
    // An outdated copy created manually.
    let mut j = h.thread("look", "new", vec![say("Where?"), request("b"), paid("b")]);
    j.anchor(&state.join("anchors")).unwrap();
    fs::create_dir_all(h.dir("look", "old")).unwrap();
    fs::copy(
        h.dir("look", "new").join(journal::FILE),
        h.dir("look", "old").join(journal::FILE),
    )
    .unwrap();
    for r in [say("And now?"), request("c"), paid("c")] {
        j.append(r).unwrap();
    }
    let id = j.thread().id().to_string();
    drop(j);
    fs::create_dir_all(state.join("drafts")).unwrap();
    fs::write(state.join("drafts").join(&id), "of the new one").unwrap();

    let before = cost();
    assert!(
        before.0.contains("$0.36") && !before.0.contains("unknown") && before.1,
        "{before:?}"
    );
    let rm = |name: &str| {
        let o = h.skein(&["rm", name]);
        assert!(o.status.success(), "{o:?}");
        assert_eq!(cost(), before, "{name}");
    };
    rm("old");
    assert!(state.join("anchors").join(&id).exists() && state.join("drafts").join(&id).exists());
    ["whole", "fork0", "fork1", "fork2", "fork3", "new"]
        .into_iter()
        .for_each(rm);
    assert!(!state.join("anchors").join(&id).exists() && !state.join("drafts").join(&id).exists());

    // An unreadable file hides only itself.
    fs::write(state.join("spent").join(format!("{id}.json")), "{").unwrap();
    let (table, all) = cost();
    assert!(table.contains("$0.12") && !all, "{table}");
}

/// The result of a request with these token counts: input, cached and output.
fn counted(id: &str, counts: [Option<u64>; 3]) -> Record {
    match answer(id, "Yes.") {
        Record::Receipt {
            id,
            outcome: Outcome::Model(mut m),
            ..
        } => {
            [m.prompt_tokens, m.cached_tokens, m.completion_tokens] = counts;
            Record::Receipt {
                id,
                duration_ms: 1500,
                outcome: Outcome::Model(m),
            }
        }
        _ => unreachable!(),
    }
}

// DESIGN.md COST-08
#[test]
fn stats_distinguish_reported_from_unavailable_figures() {
    let h = Home::new();
    let total = || h.data(&["stats", "-j"])["periods"][3]["usage"].clone();
    let nothing = total();
    assert_eq!(nothing["requests"], 0);
    assert!(
        nothing["tokens_in"].is_null() && nothing["cache_percent"].is_null(),
        "{nothing}"
    );

    // The provider reported nothing for this request.
    drop(h.thread(
        "look",
        "silent",
        vec![say("Where?"), request("a"), counted("a", [None; 3])],
    ));
    let t = total();
    assert!(
        t["tokens_in"].is_null() && t["cache_percent"].is_null(),
        "{t}"
    );
    assert_eq!((&t["requests"], &t["incomplete"]), (&json!(1), &json!(1)));
    let text = String::from_utf8(h.skein(&["stats"]).stdout).unwrap();
    assert!(text.contains("unavailable"), "{text}");

    // The cache hit rate includes only requests that reported cached tokens.
    let records = vec![
        say("Where?"),
        request("b"),
        counted("b", [Some(1000), Some(750), Some(20)]),
        request("c"),
        counted("c", [Some(9000), None, Some(5)]),
    ];
    drop(h.thread("look", "counted", records));
    let t = total();
    assert_eq!(t["tokens_in"], 10_000);
    assert_eq!(t["cache_percent"], 75.0);
    assert_eq!((&t["tokens_out"], &t["ms"]), (&json!(25), &json!(4500)));
    assert_eq!((&t["settled"], &t["unknown"]), (&Value::Null, &json!(3)));

    // Records kept by an earlier version contain only the cost.
    let spent = h.0.join(".local/state/skein/spent");
    fs::create_dir_all(&spent).unwrap();
    let unknown = json!({"status": "unknown", "reason": "the service reports no price"});
    let old = json!({
        "d": {"day": "2026-12-01", "model": "m", "through": "p", "billing": null, "on_a_plan": true},
        // Request b was also recorded by an older version, without its token counts.
        "b": {"day": "2026-12-01", "model": "m", "through": "p", "billing": unknown, "on_a_plan": false},
        "s": {"day": "2026-12-01", "model": "web search", "through": "p", "billing": unknown, "on_a_plan": false},
    });
    fs::write(spent.join("0.json"), old.to_string()).unwrap();
    let t = total();
    assert_eq!((&t["requests"], &t["incomplete"]), (&json!(4), &json!(3)));
    assert_eq!(
        (&t["of_unknown_origin"], &t["plan"]),
        (&json!(1), &json!(1))
    );
}

/// A copy cannot be made while the thread or one of its subagents is working.
#[test]
fn cannot_fork_a_working_thread() {
    let h = Home::new();
    let held = h.thread("look", "t", vec![say("q"), request("a")]);
    let o = h.skein(&["fork", "t"]);
    let said = String::from_utf8_lossy(&o.stderr).into_owned();
    assert!(
        !o.status.success() && said.contains("thread and its subagents aren't working"),
        "{said}"
    );
    assert!(
        !h.dir("look", "t-2").exists(),
        "a failed fork must leave no copy"
    );
    drop(held);
    let held = h.thread("look", "t/helpers/one", vec![say("task"), request("b")]);
    let o = h.skein(&["fork", "t"]);
    let said = String::from_utf8_lossy(&o.stderr).into_owned();
    assert!(
        !o.status.success() && said.contains("thread and its subagents aren't working"),
        "{said}"
    );
    assert!(
        !h.dir("look", "t-2").exists(),
        "a failed fork must leave no copy"
    );
    drop(held);
    assert!(h.skein(&["fork", "t"]).status.success());
}

// DESIGN.md COST-06 COST-08
#[test]
fn stats_and_cost_count_duplicate_ids_once_deterministically() {
    let h = Home::new();
    // The same request appears in several threads, with different completeness.
    drop(h.thread("look", "a-incomplete", vec![say("q"), request("shared")]));
    drop(h.thread(
        "look",
        "b-complete",
        vec![
            say("q"),
            request("shared"),
            paid("shared"),
            say("q2"),
            request("unique"),
            counted("unique", [Some(100), Some(50), Some(10)]),
        ],
    ));
    drop(h.thread("look", "c-copy", vec![say("q"), request("shared")]));
    let stats = || {
        let o = h.skein(&["stats", "-j"]);
        assert!(o.status.success(), "{o:?}");
        o.stdout
    };
    let cost = || {
        let o = h.skein(&["cost", "-j"]);
        assert!(o.status.success(), "{o:?}");
        o.stdout
    };
    let (first_stats, first_cost) = (stats(), cost());
    let stats_json: Value = serde_json::from_slice(&first_stats).unwrap();
    let total = &stats_json["periods"][3]["usage"];
    assert_eq!(total["requests"], 2, "{total}");
    assert_eq!(total["settled"], "$0.12", "{total}");
    assert_eq!(total["unknown"], 1, "{total}");
    assert_eq!(total["tokens_in"], 100, "{total}");
    assert_eq!(total["tokens_out"], 10, "{total}");
    assert_eq!(total["cache_percent"], 50.0, "{total}");
    assert_eq!(total["incomplete"], 1, "{total}");
    let cost_json: Value = serde_json::from_slice(&first_cost).unwrap();
    assert_eq!(cost_json["total"]["settled"], "$0.12", "{cost_json}");
    assert_eq!(cost_json["total"]["unknown"], 1, "{cost_json}");
    assert_eq!(cost_json["missing"], json!([]), "{cost_json}");
    for _ in 0..3 {
        assert_eq!(stats(), first_stats);
        assert_eq!(cost(), first_cost);
    }
}

// DESIGN.md COST-05 COST-06 COST-08 JRN-06
#[test]
fn stats_records_choose_unique_maxima_deterministically() {
    let h = Home::new();
    let done =
        |id: &str, tokens_out: u64, duration_ms: u64, cost_picos: u64| match answer(id, "Done.") {
            Record::Receipt {
                id,
                outcome: Outcome::Model(mut m),
                ..
            } => {
                m.prompt_tokens = Some(100);
                m.cached_tokens = Some(50);
                m.completion_tokens = Some(tokens_out);
                m.billing = BillingOutcome::Settled {
                    cost_picos: PicoUsd::from_picos(cost_picos as i128).unwrap(),
                };
                Record::Receipt {
                    id,
                    duration_ms,
                    outcome: Outcome::Model(m),
                }
            }
            _ => unreachable!(),
        };
    for i in 0..32u64 {
        let id = format!("r{i}");
        let records = vec![
            say("q"),
            request(&id),
            done(&id, 100 + i, 10 + i * 3, 120_000_000_000 * (i + 1)),
        ];
        drop(h.thread("look", &format!("t{i:02}"), records));
    }
    let before = h.everything();
    let stats = || {
        let o = h.skein(&["stats", "-j"]);
        assert!(o.status.success(), "{o:?}");
        o.stdout
    };
    let cost = || {
        let o = h.skein(&["cost", "-j"]);
        assert!(o.status.success(), "{o:?}");
        o.stdout
    };
    let (first_stats, first_cost) = (stats(), cost());
    let value: Value = serde_json::from_slice(&first_stats).unwrap();
    assert_eq!(value["missing"], json!([]), "{value}");
    let records = &value["records"];
    assert_eq!(
        records["longest_working_thread"],
        json!({"thread": "t31", "ms": 103})
    );
    assert_eq!(records["longest_response"]["tokens"], 131);
    assert_eq!(records["longest_response"]["model"], "mock");
    assert_eq!(
        records["most_expensive_thread"],
        json!({"thread": "t31", "settled": "$3.84"})
    );
    assert_eq!(records["busiest_day"]["requests"], 32);
    let cost_value: Value = serde_json::from_slice(&first_cost).unwrap();
    assert_eq!(cost_value["missing"], json!([]), "{cost_value}");
    assert_eq!(cost_value["rows"].as_array().unwrap().len(), 1);
    assert_eq!(cost_value["total"]["settled"], "$63.36");
    for _ in 0..3 {
        assert_eq!(stats(), first_stats);
        assert_eq!(cost(), first_cost);
    }
    assert_eq!(h.everything(), before);
}

// DESIGN.md JRN-04 JRN-06
#[test]
fn stats_and_cost_include_torn_prefixes_and_ignore_active_tails() {
    let h = Home::new();
    for name in ["torn", "torn2"] {
        drop(h.thread(
            "look",
            name,
            vec![
                say("q"),
                request(&format!("{name}-id")),
                paid(&format!("{name}-id")),
            ],
        ));
        let file = h.dir("look", name).join(journal::FILE);
        let whole = fs::read(&file).unwrap();
        fs::write(&file, &whole[..whole.len() - 9]).unwrap();
    }
    // A thread that is still locked may end with an incomplete record, which is not reported.
    let active = h.thread(
        "look",
        "active",
        vec![say("q"), request("active-id"), paid("active-id")],
    );
    let active_file = h.dir("look", "active").join(journal::FILE);
    let whole = fs::read(&active_file).unwrap();
    fs::write(&active_file, &whole[..whole.len() - 9]).unwrap();
    let before = h.everything();
    let run = |args: &[&str]| {
        let o = h.skein(args);
        assert_eq!(o.status.code(), Some(1), "{o:?}");
        let value: Value = serde_json::from_slice(&o.stdout).unwrap();
        (o.stdout, value)
    };
    let (first_stats, stats) = run(&["stats", "-j"]);
    let (first_cost, cost) = run(&["cost", "-j"]);
    let missing: Vec<&str> = stats["missing"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap())
        .collect();
    assert_eq!(missing.len(), 2, "{missing:?}");
    assert!(missing
        .iter()
        .any(|m| m.starts_with("torn is not completely included:")));
    assert!(missing
        .iter()
        .any(|m| m.starts_with("torn2 is not completely included:")));
    assert!(!missing.iter().any(|m| m.contains("active")));
    let total = &stats["periods"][3]["usage"];
    assert_eq!(total["requests"], 3, "{total}");
    assert_eq!(total["unknown"], 3, "{total}");
    assert_eq!(cost["total"]["unknown"], 3, "{cost}");
    assert_eq!(cost["missing"], stats["missing"]);
    for _ in 0..2 {
        assert_eq!(run(&["stats", "-j"]).0, first_stats);
        assert_eq!(run(&["cost", "-j"]).0, first_cost);
    }
    assert_eq!(h.everything(), before);
    drop(active);
}

/// A subagent's working time and cost belong to its lead, and equal figures are resolved by name.
#[test]
fn stats_include_subagent_working_time_and_resolve_ties_by_name() {
    let h = Home::new();
    let lasting = |id: &str, duration_ms: u64| match answer(id, "Done.") {
        Record::Receipt { id, outcome, .. } => Record::Receipt {
            id,
            duration_ms,
            outcome,
        },
        r => r,
    };
    drop(h.thread(
        "look",
        "lead",
        vec![say("q"), request("a"), lasting("a", 5)],
    ));
    drop(h.thread(
        "look",
        "lead/helpers/one",
        vec![say("task"), request("b"), lasting("b", 15)],
    ));
    drop(h.thread(
        "look",
        "other",
        vec![say("q"), request("c"), lasting("c", 12)],
    ));
    let longest = |h: &Home| h.data(&["stats", "-j"])["records"]["longest_working_thread"].clone();
    assert_eq!(longest(&h), json!({"thread": "lead", "ms": 20}));
    drop(h.thread(
        "look",
        "alpha",
        vec![say("q"), request("d"), lasting("d", 20)],
    ));
    drop(h.thread(
        "look",
        "beta",
        vec![say("q"), request("e"), lasting("e", 20)],
    ));
    assert_eq!(longest(&h), json!({"thread": "alpha", "ms": 20}));
    assert_eq!(longest(&h), longest(&h));
}

// DESIGN.md COST-06 COST-08
#[test]
fn stats_resolve_duplicate_thread_names_by_role_and_ties_by_command_name() {
    let h = Home::new();
    let worked = |id: &str, duration_ms: u64, picos: i128| match answer(id, "Done.") {
        Record::Receipt {
            id,
            outcome: Outcome::Model(mut m),
            ..
        } => {
            m.billing = BillingOutcome::Settled {
                cost_picos: PicoUsd::from_picos(picos).unwrap(),
            };
            Record::Receipt {
                id,
                duration_ms,
                outcome: Outcome::Model(m),
            }
        }
        r => r,
    };
    // The same top-level name in two roles is qualified by role in command names.
    drop(h.thread(
        "look",
        "same",
        vec![say("q"), request("a"), worked("a", 20_000, 120_000_000_000)],
    ));
    drop(h.thread(
        "work",
        "same",
        vec![say("q"), request("b"), worked("b", 20_000, 240_000_000_000)],
    ));
    let stats = h.data(&["stats", "-j"]);
    let records = &stats["records"];
    // Equal working time is resolved by the qualified command name.
    assert_eq!(
        records["longest_working_thread"],
        json!({"thread": "look:same", "ms": 20_000})
    );
    assert_eq!(
        records["most_expensive_thread"],
        json!({"thread": "work:same", "settled": "$0.24"})
    );
    let text = String::from_utf8(h.skein(&["stats"]).stdout).unwrap();
    assert!(
        text.contains(
            "longest-working thread  look:same, 20 s\nmost expensive thread   work:same, $0.24\n"
        ),
        "{text}"
    );
}

/// A fork contains copies of the requests, which belong to the original.
#[test]
fn copied_requests_do_not_count_as_work_of_the_fork() {
    let h = Home::new();
    let records = vec![
        say("Where?"),
        request("a"),
        paid("a"),
        say("And?"),
        request("b"),
        paid("b"),
    ];
    drop(h.thread("look", "first", records));
    let copy = h.dir("look", "copy");
    fs::create_dir_all(&copy).unwrap();
    Journal::fork(&h.dir("look", "first"), &copy, None, None).unwrap();
    let mut j = Journal::open_for(&copy, Some("look")).unwrap();
    for r in [say("More?"), request("c"), paid("c")] {
        j.append(r).unwrap();
    }
    drop(j);
    let stats = h.data(&["stats", "-j"]);
    assert_eq!(
        stats["periods"].as_array().unwrap().last().unwrap()["usage"]["requests"],
        3
    );
    let records = &stats["records"];
    let expensive = &records["most_expensive_thread"];
    assert_eq!(
        (&expensive["thread"], &expensive["settled"]),
        (&json!("first"), &json!("$0.24"))
    );
    assert_eq!(records["longest_working_thread"]["thread"], "first");
}

// DESIGN.md DEL-01 DEL-02 DEL-04 COST-06
#[test]
fn deleting_the_original_keeps_the_fork_and_counts_shared_requests_once() {
    let home = Home::new();
    let original = home.dir("look", "original");
    drop(home.thread(
        "look",
        "original",
        vec![say("Keep this."), request("a"), paid("a")],
    ));
    let fork = home.dir("look", "copy");
    fs::create_dir_all(&fork).unwrap();
    Journal::fork(&original, &fork, None, None).unwrap();
    let before = fs::read(fork.join(journal::FILE)).unwrap();
    let requests = || home.data(&["stats", "-j"])["periods"][3]["usage"]["requests"].clone();
    assert_eq!(requests(), 1);
    assert!(home.skein(&["rm", "original"]).status.success());
    assert!(!original.exists());
    assert_eq!(fs::read(fork.join(journal::FILE)).unwrap(), before);
    assert_eq!(requests(), 1);

    // Reports still include the surviving journal after the user removes retained records.
    let files = fs::read_dir(home.0.join(".local/state/skein/spent"))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect::<Vec<_>>();
    assert_eq!(files.len(), 1);
    skein::accounting::delete_retained_files(&files).unwrap();
    assert!(!files[0].exists());
    assert_eq!(requests(), 1);
}

// DESIGN.md DEL-04
#[test]
fn deleting_usage_records_requires_confirmation() {
    let h = Home::new();
    drop(h.thread("look", "t", vec![say("Where?"), request("a"), paid("a")]));
    assert!(h.skein(&["rm", "t"]).status.success());
    let o = h.skein(&["stats", "--delete-records"]);
    assert_eq!(o.status.code(), Some(1), "{o:?}");
    assert!(
        String::from_utf8_lossy(&o.stderr).contains("requires confirmation in a terminal"),
        "{o:?}"
    );
    assert!(String::from_utf8_lossy(&h.skein(&["cost"]).stdout).contains("$0.12"));
}

/// A deletion is not reported while the content still exists.
#[test]
fn thread_outside_the_data_directory_is_not_deleted() {
    let h = Home::new();
    drop(h.thread("look", "t", vec![say("a needle")]));
    let real = h.0.join("elsewhere");
    fs::rename(h.dir("look", "t"), &real).unwrap();
    std::os::unix::fs::symlink(&real, h.dir("look", "t")).unwrap();
    let o = h.skein(&["rm", "t"]);
    assert!(
        String::from_utf8_lossy(&o.stderr).contains("to delete it manually, remove this directory")
            && !o.status.success(),
        "{o:?}"
    );
    assert!(real.join(journal::FILE).exists() && h.list().contains_key("t"));

    // The next deletion completes a previous incomplete one.
    let left = h.0.join(".local/state/skein/deleted/1");
    fs::create_dir_all(&left).unwrap();
    fs::write(left.join("log"), "a needle").unwrap();
    drop(h.thread("look", "u", vec![say("hay")]));
    assert!(h.skein(&["rm", "u"]).status.success() && !left.exists());
}

/// The error states whether a rejected request may be billed, with the command to continue.
#[test]
fn error_states_whether_the_request_may_be_billed() {
    let h = Home::new();
    let refused = |id: &str| {
        let mut m = ModelReply::without_reply(
            ReplyStatus::Refused,
            BillingOutcome::Unknown {
                reason: "http_error_503".into(),
                reported_cost_picos: None,
            },
            String::new(),
        );
        m.http_status = Some(503);
        Record::Receipt {
            id: id.into(),
            duration_ms: 5,
            outcome: Outcome::Model(Box::new(m)),
        }
    };
    let on = |billing: Billing, url: &str| {
        let t = terms();
        Record::Terms(Box::new(Terms {
            route: Route {
                base_url: url.into(),
                billing,
                ..t.route
            },
            ..t
        }))
    };
    let paid = Record::Receipt {
        id: "p".into(),
        duration_ms: 5,
        outcome: Outcome::Model(Box::new({
            let mut m = ModelReply::without_reply(
                ReplyStatus::Completed,
                BillingOutcome::Settled {
                    cost_picos: PicoUsd::from_picos(12).unwrap(),
                },
                String::new(),
            );
            (m.text, m.error) = ("ok".into(), None);
            m
        })),
    };
    let host = "https://provider.example/v1";
    drop(h.thread(
        "look",
        "paid",
        vec![
            on(Billing::Metered, host),
            say("q"),
            request("p"),
            paid,
            say("r"),
            request("a"),
            refused("a"),
        ],
    ));
    drop(h.thread(
        "look",
        "first",
        vec![
            on(Billing::Metered, host),
            say("q"),
            request("a"),
            refused("a"),
        ],
    ));
    drop(h.thread(
        "look",
        "plan",
        vec![
            on(Billing::Subscription, host),
            say("q"),
            request("a"),
            refused("a"),
        ],
    ));
    let mut for_nothing = refused("a");
    if let Record::Receipt {
        outcome: Outcome::Model(m),
        ..
    } = &mut for_nothing
    {
        m.billing = BillingOutcome::VerifiedZero {
            reason: "openrouter_charges_no_refusal: HTTP 503".into(),
        };
    }
    drop(h.thread(
        "look",
        "free",
        vec![
            on(Billing::Metered, host),
            say("q"),
            request("a"),
            for_nothing.clone(),
        ],
    ));
    let lost = vec![
        on(Billing::Metered, host),
        say("q"),
        request("a"),
        for_nothing,
        request("b"),
    ];
    drop(h.thread("look", "lost", lost));
    drop(h.thread("look", "local", vec![say("q"), request("a"), refused("a")]));
    for (name, says) in [
        ("paid", "HTTP 503, may be billed; try: skein retry paid"),
        // There is no basis for a cost estimate, so `retry` alone would be rejected.
        ("first", "HTTP 503, may be billed; try: skein retry --accept-unknown-cost first"),
        ("free", "HTTP 503; try: skein retry free"),
        // The request was interrupted without a recorded receipt; delivery and cost are unknown.
        ("lost", "request interrupted; delivery and cost unknown, may be billed; try: skein retry --accept-unknown-cost lost"),
        ("plan", "HTTP 503, may count on your plan; try: skein retry plan"),
        ("local", "HTTP 503; try: skein retry local"),
    ] {
        let o = h.skein(&["show", "-l", name]);
        assert_eq!(
            (o.status.code(), String::from_utf8_lossy(&o.stderr).as_ref()),
            (Some(1), format!("skein: {says}\n").as_str())
        );
    }
}

/// Threads of the removed command `skein run`, and those in the first format, can still be read.
#[test]
fn thread_outside_the_data_directory_can_be_read() {
    let h = Home::new();
    let dir = h.0.join("demo");
    let mut j = Journal::open(&dir).unwrap();
    [say("q"), request("a"), answer("a", "Still here.")]
        .into_iter()
        .for_each(|r| j.append(r).unwrap());
    drop(j);
    let path = dir.to_str().unwrap();
    assert_eq!(
        String::from_utf8(h.skein(&["show", "-l", path]).stdout).unwrap(),
        "Still here.\n"
    );
    assert_eq!(
        kinds(&h.events(&["show", "-j", path]).0),
        ["began", "said", "model", "request", "reply", "finished"]
    );
    for args in [&["reply", path, "x"][..], &["retry", path], &["fork", path]] {
        let o = h.skein(args);
        let err = String::from_utf8_lossy(&o.stderr).into_owned();
        assert!(
            o.status.code() == Some(2)
                && err.contains("no role")
                && err.contains(&format!("try: skein show {path}")),
            "{err}"
        );
    }
}

#[test]
fn closed_pipe_and_missing_application_do_not_crash() {
    let h = Home::new();
    drop(h.thread("look", "aaaa", vec![say(&"x".repeat(300_000))]));
    for args in [
        &["list"][..],
        &["list", "-j"],
        &["search", "x"],
        &["show", "-j", "aaaa"],
    ] {
        let mut child = Command::new(env!("CARGO_BIN_EXE_skein"))
            .args(args)
            .env("HOME", &h.0)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        drop(child.stdout.take());
        let o = child.wait_with_output().unwrap();
        assert!(o.stderr.is_empty(), "{args:?}: {o:?}");
    }

    let alone = h.0.join("skein");
    fs::copy(env!("CARGO_BIN_EXE_skein"), &alone).unwrap();
    let o = Command::new(&alone)
        .args(["show", "aaaa"])
        .env("HOME", &h.0)
        .output()
        .unwrap();
    assert_eq!(o.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&o.stderr).contains("skein-app"));
}

/// A copy that ends before a message contains nothing that came later, also in its subagents. Its
/// spending total includes what was not copied.
// DESIGN.md COST-07
#[test]
fn fork_before_a_message_omits_later_records_and_keeps_the_spending_total() {
    let h = Home::new();
    let later = || std::thread::sleep(std::time::Duration::from_millis(20));
    let turn = |text: &str, id: &str| [say(text), request(id), paid(id)];
    let add = |j: &mut Journal, records: [Record; 3]| {
        later();
        records.into_iter().for_each(|r| j.append(r).unwrap());
        later();
    };
    let mut lead = h.thread("look", "t", turn("One", "a").to_vec());
    let sub = |name: &str| h.thread("look", &format!("t/helpers/{name}"), Vec::new());
    let mut early = sub("early");
    add(&mut early, turn("Early", "e1"));
    add(&mut lead, turn("Two", "b"));
    add(&mut early, turn("Again", "e2"));
    let mut late = sub("late");
    add(&mut late, turn("Late", "l1"));
    add(&mut lead, turn("Three", "c"));
    drop((lead, early, late));

    let list = h.data(&["fork", "-jl", "t"]);
    let all: Vec<_> = list["messages"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| (&m["number"], &m["text"]))
        .collect();
    assert_eq!(
        all,
        [(&json!(2), &json!("Two")), (&json!(3), &json!("Three"))]
    );

    let total = |name: &str| {
        let dir = h.dir("look", name);
        Spend::of_all(&journal::read(&dir).unwrap().0, &dir)
            .unwrap()
            .settled
    };
    let whole = total("t");
    assert_eq!(whole.to_string(), "$0.72");
    let cost = h.data(&["stats", "-j"])["periods"].clone();
    let fork = |args: &[&str]| {
        let o = h.skein(&[&["fork"], args].concat());
        assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
        String::from_utf8(o.stdout).unwrap().trim().to_string()
    };
    let messages = |name: &str| -> Vec<String> {
        let records = journal::read(&h.dir("look", name)).unwrap().0.records;
        let text = |r| {
            if let Record::Say { text, .. } = r {
                Some(text)
            } else {
                None
            }
        };
        records.into_iter().filter_map(text).collect()
    };
    let copy = fork(&["-b", "2", "t"]);
    assert_eq!(messages(&copy), ["One"]);
    assert_eq!(messages(&format!("{copy}/helpers/early")), ["Early"]);
    assert!(!h.dir("look", &format!("{copy}/helpers/late")).exists());
    assert_eq!(total(&copy), whole);
    assert_eq!(
        messages("t"),
        ["One", "Two", "Three"],
        "the original must not change"
    );

    // Another copy, whole or shortened again, keeps the total as well.
    assert_eq!(total(&fork(&[&copy])), whole);
    let copy = fork(&["-b", "3", "t"]);
    assert_eq!((messages(&copy).len(), total(&copy)), (2, whole));
    let copy = fork(&["-b", "2", &copy]);
    assert_eq!((messages(&copy).len(), total(&copy)), (1, whole));
    assert_eq!(
        h.data(&["stats", "-j"])["periods"],
        cost,
        "copied requests must be counted once"
    );

    for wrong in [
        &["-b", "1", "t"][..],
        &["-b", "4", "t"],
        &["-b", "x", "t"],
        &["-b", "2", "-r", "edit", "t"],
    ] {
        let o = h.skein(&[&["fork"], wrong].concat());
        assert!(!o.status.success(), "{wrong:?}");
    }
}

/// The spending total of a copy also includes subagents that cannot be copied, and a damaged one
/// prevents the copy.
#[test]
fn fork_never_lowers_the_spending_total() {
    let h = Home::new();
    let turn = |text: &str, id: &str| vec![say(text), request(id), paid(id)];
    let later = || std::thread::sleep(std::time::Duration::from_millis(20));
    let mut lead = h.thread("look", "t", turn("One", "a"));
    later();
    // The settings of a subagent can be changed after its last turn. The turn is still complete.
    let mut sub = h.thread("look", "t/helpers/early", turn("Early", "e1"));
    later();
    turn("Two", "b")
        .into_iter()
        .for_each(|r| lead.append(r).unwrap());
    later();
    sub.append(Record::Terms(Box::new(terms()))).unwrap();
    drop((lead, sub));
    let total = |name: &str| {
        let dir = h.dir("look", name);
        Spend::of_all(&journal::read(&dir).unwrap().0, &dir)
            .unwrap()
            .settled
    };
    let fork = |args: &[&str]| h.skein(&[&["fork"], args].concat());
    let o = fork(&["-b", "2", "t"]);
    let copy = String::from_utf8(o.stdout).unwrap().trim().to_string();
    assert!(h.dir("look", &format!("{copy}/helpers/early")).is_dir());
    assert_eq!(total(&copy), total("t"));

    let file = h.dir("look", "t/helpers/early").join(journal::FILE);
    let mut text = fs::read(&file).unwrap();
    let middle = text.len() / 2;
    text[middle] ^= 1;
    fs::write(&file, text).unwrap();
    let threads = fs::read_dir(h.dir("look", "")).unwrap().count();
    for args in [&["-b", "2", "t"][..], &["t"]] {
        let o = fork(args);
        let error = String::from_utf8_lossy(&o.stderr).to_string();
        assert!(
            !o.status.success() && error.contains("early can't be copied"),
            "{args:?}: {error}"
        );
    }
    assert_eq!(
        fs::read_dir(h.dir("look", "")).unwrap().count(),
        threads,
        "a failed fork must leave no files"
    );
}

/// A copy contains neither the settings recorded for the omitted message nor unread messages sent
/// with it.
#[test]
fn copy_ends_before_everything_sent_with_the_message() {
    let h = Home::new();
    let mut wider = terms();
    wider.access.reads = vec!["/usr/share".into()];
    let mut unread = say("Also this");
    if let Record::Say { note, .. } = &mut unread {
        *note = Some("x".into());
    }
    let records = vec![
        say("One"),
        request("a"),
        paid("a"),
        unread,
        Record::Terms(Box::new(wider)),
        say("Two"),
        request("b"),
        paid("b"),
    ];
    drop(h.thread("look", "t", records));
    let list = h.data(&["fork", "-jl", "t"]);
    assert_eq!(list["messages"][1]["text"], "Also this\n\nTwo", "{list}");
    let o = h.skein(&["fork", "-b", "3", "t"]);
    let copy = String::from_utf8(o.stdout).unwrap().trim().to_string();
    let copied = journal::read(&h.dir("look", &copy)).unwrap().0;
    assert!(copied.terms().unwrap().access.reads.is_empty());
    let says = |r: &&Record| matches!(r, Record::Say { .. });
    assert_eq!(copied.records.iter().filter(says).count(), 1);
}

/// A role without web access cannot have a web subagent, but its cost still counts for the copy.
// DESIGN.md COST-07
#[test]
fn fork_counts_the_cost_of_a_subagent_that_the_new_role_disallows() {
    let h = Home::new();
    let config = h.0.join(".config/skein");
    for dir in ["routes", "roles"] {
        fs::create_dir_all(config.join(dir)).unwrap();
    }
    let put = |file: &str, v: Value| fs::write(config.join(file), v.to_string()).unwrap();
    put(
        "routes/mock.json",
        json!({"base_url": "http://127.0.0.1:1", "model": "mock", "billing": "local"}),
    );
    put("roles/look.json", json!({"routes": ["mock"]}));
    put("roles/plain.json", json!({"like": "look"}));
    let turn = |text: &str, id: &str| vec![say(text), request(id), paid(id)];
    drop(h.thread("look", "t", turn("One", "a")));
    let mut web = turn("Find it", "w1");
    let mut allowed = terms();
    allowed.access.web = true;
    web.insert(0, Record::Terms(Box::new(allowed)));
    drop(h.thread("look", "t/helpers/w", web));
    let total = |role: &str, name: &str| {
        let dir = h.dir(role, name);
        Spend::of_all(&journal::read(&dir).unwrap().0, &dir)
            .unwrap()
            .settled
    };
    let o = h.skein(&["fork", "-r", "plain", "t"]);
    let error = String::from_utf8_lossy(&o.stderr);
    assert!(
        error.contains("w was not copied, but its cost still counts"),
        "{error}"
    );
    let copy = String::from_utf8(o.stdout).unwrap().trim().to_string();
    assert!(!h.dir("plain", &format!("{copy}/helpers/w")).exists());
    assert!(total("look", "t") > PicoUsd::ZERO);
    assert_eq!(total("plain", &copy), total("look", "t"));
}

/// Interrupted model and tool intents must never claim delivery or execution, must keep the billing
/// classification independent and appropriate to the route, and must share a single source of truth
/// between `lost` events, `stopped` events, and `skein list` / `skein show -l`.
#[test]
fn missing_receipt_wording_is_accurate_route_appropriate_and_shared() {
    let h = Home::new();
    let host = "https://openrouter.example/api/v1";
    let with_billing = |billing: Billing, base_url: &str| {
        let mut t = terms();
        t.route.billing = billing;
        t.route.base_url = base_url.into();
        Record::Terms(Box::new(t))
    };
    let intent = |id: &str, api: Api, billing: Option<Billing>, base_url: &str| Record::Intent {
        id: id.into(),
        effect: Effect::Model(ModelRequest {
            api,
            base_url: base_url.into(),
            billing,
            system: None,
            params: json!({"model": "mock"}),
            request_sha256: "0".repeat(64),
            price: None,
            reserved: PicoUsd::ZERO,
        }),
    };

    drop(h.thread(
        "look",
        "metered-lost",
        vec![
            with_billing(Billing::Metered, host),
            say("q"),
            intent("m1", Api::Chat, Some(Billing::Metered), host),
        ],
    ));
    drop(h.thread(
        "look",
        "plan-lost",
        vec![
            with_billing(Billing::Subscription, host),
            say("q"),
            intent("p1", Api::Responses, Some(Billing::Subscription), host),
        ],
    ));
    drop(h.thread(
        "look",
        "local-lost",
        vec![
            with_billing(Billing::Local, "http://127.0.0.1:1"),
            say("q"),
            intent("l1", Api::Chat, Some(Billing::Local), "http://127.0.0.1:1"),
        ],
    ));
    // Legacy journal with no Record::Terms and no `billing` on the intent (historical
    // compatibility).
    let legacy_dir = h.dir("look", "legacy-lost");
    let mut legacy_j = Journal::open_for(&legacy_dir, Some("look")).unwrap();
    legacy_j.append(say("q")).unwrap();
    legacy_j
        .append(intent("o1", Api::Chat, None, "http://127.0.0.1:1"))
        .unwrap();
    drop(legacy_j);
    // Open tool intent.
    drop(h.thread(
        "look",
        "tool-lost",
        vec![
            say("q"),
            request("r1"),
            Record::Receipt {
                id: "r1".into(),
                duration_ms: 5,
                outcome: Outcome::Model(Box::new(ModelReply {
                    status: ReplyStatus::Completed,
                    http_status: Some(200),
                    response_provider: None,
                    response_model: Some("mock".into()),
                    response_effort: None,
                    response_tier: None,
                    response_id: None,
                    prompt_tokens: Some(1),
                    cached_tokens: None,
                    cache_write_tokens: None,
                    completion_tokens: Some(1),
                    reasoning_tokens: None,
                    billing: BillingOutcome::VerifiedZero {
                        reason: "local".into(),
                    },
                    text: String::new(),
                    tool_calls: vec![ToolCall {
                        id: "c1".into(),
                        kind: "function".into(),
                        function: ToolCallFunction {
                            name: "exec".into(),
                            arguments: json!({"command": "echo hi"}).to_string(),
                        },
                    }],
                    items: Vec::new(),
                    request_id: None,
                    again_in: None,
                    raw: String::new(),
                    error: None,
                })),
            },
            Record::Intent {
                id: "t1".into(),
                effect: Effect::Tool(ToolCall {
                    id: "c1".into(),
                    kind: "function".into(),
                    function: ToolCallFunction {
                        name: "exec".into(),
                        arguments: json!({"command": "echo hi"}).to_string(),
                    },
                }),
            },
        ],
    ));

    let list = h.list();
    for (name, expected_why, expected_cost, expected_cli_note) in [
        (
            "metered-lost",
            "request interrupted; delivery and cost unknown",
            json!({"kind": "unknown"}),
            ", may be billed",
        ),
        (
            "plan-lost",
            "request interrupted; delivery and plan usage unknown",
            json!({"kind": "not_metered"}),
            ", may count on your plan",
        ),
        (
            "local-lost",
            "request interrupted; delivery and outcome unknown",
            json!({"kind": "unknown"}),
            "",
        ),
        (
            "legacy-lost",
            "request interrupted; delivery and cost unknown",
            json!({"kind": "unknown"}),
            "",
        ),
        (
            "tool-lost",
            "command interrupted; execution and outcome unknown",
            Value::Null,
            "",
        ),
    ] {
        assert_eq!(list[name]["state"], "stopped", "{name}: {}", list[name]);
        assert_eq!(list[name]["detail"], expected_why, "{name}: {}", list[name]);
        let (events, _) = h.events(&["show", "-j", name]);
        let lost = events
            .iter()
            .find(|e| e["event"] == "lost")
            .unwrap_or_else(|| panic!("{name}: missing lost event: {events:?}"));
        let stopped = events
            .iter()
            .find(|e| e["event"] == "stopped")
            .unwrap_or_else(|| panic!("{name}: missing stopped event: {events:?}"));
        assert_eq!(lost["why"], expected_why, "{name}: {lost}");
        assert_eq!(lost["cost"], expected_cost, "{name}: {lost}");
        assert_eq!(stopped["why"], expected_why, "{name}: {stopped}");
        assert!(
            !expected_why.contains("was sent") && !expected_why.contains("was started"),
            "{name}: wording must not claim delivery or execution"
        );
        let o = h.skein(&["show", "-l", name]);
        let err = String::from_utf8_lossy(&o.stderr);
        assert!(
            err.contains(&format!("skein: {expected_why}{expected_cli_note}")),
            "{name}: unexpected CLI error: {err}"
        );
        if expected_cli_note.is_empty() {
            assert!(
                !err.contains("may be billed") && !err.contains("may count on your plan"),
                "{name}: unexpected billing note: {err}"
            );
        }
    }
}

/// Structured failure classification covers transport (DNS, connect, TLS, timeout, read),
/// provider (HTTP status + request_id), and storage (torn, corrupt, lock I/O) without conflating
/// failure cause with billing classification.
#[test]
fn structured_failures_classify_transport_provider_and_storage_separately() {
    let h = Home::new();
    let host = "https://openrouter.example/api/v1";
    let reply_receipt = |id: &str,
                         status: ReplyStatus,
                         http_status: Option<u16>,
                         request_id: Option<&str>,
                         billing: BillingOutcome,
                         error: &str| Record::Receipt {
        id: id.into(),
        duration_ms: 10,
        outcome: Outcome::Model(Box::new(ModelReply {
            status,
            http_status,
            response_provider: None,
            response_model: None,
            response_effort: None,
            response_tier: None,
            response_id: None,
            prompt_tokens: None,
            cached_tokens: None,
            cache_write_tokens: None,
            completion_tokens: None,
            reasoning_tokens: None,
            billing,
            text: String::new(),
            tool_calls: Vec::new(),
            items: Vec::new(),
            request_id: request_id.map(str::to_string),
            again_in: None,
            raw: String::new(),
            error: Some(error.into()),
        })),
    };
    let req_to = |id: &str, url: &str| Record::Intent {
        id: id.into(),
        effect: Effect::Model(ModelRequest {
            api: Api::Chat,
            base_url: url.into(),
            billing: Some(Billing::Metered),
            system: None,
            params: json!({"model": "mock"}),
            request_sha256: "0".repeat(64),
            price: None,
            reserved: PicoUsd::ZERO,
        }),
    };
    let zero = || BillingOutcome::VerifiedZero {
        reason: "not_sent".into(),
    };
    let unknown = |why: &str| BillingOutcome::Unknown {
        reason: why.into(),
        reported_cost_picos: None,
    };

    drop(h.thread(
        "look",
        "t-dns",
        vec![
            say("q"),
            req_to("a", host),
            reply_receipt(
                "a",
                ReplyStatus::NotSent,
                None,
                None,
                zero(),
                "nothing was sent: can't reach https://openrouter.example: failed to lookup address information",
            ),
        ],
    ));
    drop(h.thread(
        "look",
        "t-connect",
        vec![
            say("q"),
            req_to("a", "https://dns-tls.example/api/v1"),
            reply_receipt(
                "a",
                ReplyStatus::NotSent,
                None,
                None,
                zero(),
                "nothing was sent: can't reach https://dns-tls.example: Connection refused",
            ),
        ],
    ));
    drop(h.thread(
        "look",
        "t-tls",
        vec![
            say("q"),
            req_to("a", host),
            reply_receipt(
                "a",
                ReplyStatus::NotSent,
                None,
                None,
                zero(),
                "nothing was sent: can't reach https://openrouter.example: TLS handshake failed: invalid peer certificate",
            ),
        ],
    ));
    drop(h.thread(
        "look",
        "t-timeout",
        vec![
            say("q"),
            req_to("a", host),
            reply_receipt(
                "a",
                ReplyStatus::NoReply,
                None,
                None,
                unknown("timeout"),
                "http_transport_error: timed out: operation timed out",
            ),
        ],
    ));
    drop(h.thread(
        "look",
        "t-read",
        vec![
            say("q"),
            req_to("a", host),
            reply_receipt(
                "a",
                ReplyStatus::Incomplete,
                Some(200),
                None,
                unknown("cut"),
                "connection closed before completion",
            ),
        ],
    ));
    drop(h.thread(
        "look",
        "t-provider",
        vec![
            say("q"),
            req_to("a", host),
            reply_receipt(
                "a",
                ReplyStatus::Refused,
                Some(503),
                Some("req-123"),
                unknown("503"),
                "upstream unavailable",
            ),
        ],
    ));

    // Storage failures: torn (truncated trailer), corrupt, and an uninspectable lock path.
    drop(h.thread("look", "s-torn", vec![say("q")]));
    let torn_path = h.dir("look", "s-torn").join(journal::FILE);
    let torn_raw = fs::read(&torn_path).unwrap();
    fs::write(&torn_path, &torn_raw[..torn_raw.len() - 7]).unwrap();
    drop(h.thread("look", "s-corrupt", vec![say("q")]));
    fs::write(h.dir("look", "s-corrupt").join(journal::FILE), b"garbage\n").unwrap();
    drop(h.thread("look", "s-lock", vec![say("q")]));
    let lock = h.dir("look", "s-lock").join("writer.lock");
    fs::remove_file(&lock).unwrap();
    std::os::unix::fs::symlink("writer.lock", &lock).unwrap();

    let list = h.list();

    for (name, phase, expected_host) in [
        ("t-dns", "dns", "openrouter.example"),
        ("t-connect", "connect", "dns-tls.example"),
        ("t-tls", "tls", "openrouter.example"),
        ("t-timeout", "timeout", "openrouter.example"),
        ("t-read", "read", "openrouter.example"),
    ] {
        assert_eq!(
            list[name]["failure"]["category"], "transport",
            "{name}: {}",
            list[name]
        );
        assert_eq!(
            list[name]["failure"]["phase"], phase,
            "{name}: {}",
            list[name]
        );
        assert_eq!(
            list[name]["failure"]["host"], expected_host,
            "{name}: {}",
            list[name]
        );
    }
    assert_eq!(list["t-provider"]["failure"]["category"], "provider");
    assert_eq!(list["t-provider"]["failure"]["http_status"], 503);
    assert_eq!(list["t-provider"]["failure"]["request_id"], "req-123");

    assert_eq!(list["s-torn"]["failure"]["category"], "storage");
    assert_eq!(list["s-torn"]["failure"]["kind"], "journal_torn");
    assert_eq!(list["s-corrupt"]["failure"]["category"], "storage");
    assert_eq!(list["s-corrupt"]["failure"]["kind"], "journal_corrupt");
    assert_eq!(list["s-lock"]["failure"]["category"], "storage");
    assert_eq!(list["s-lock"]["failure"]["kind"], "lock_io");
}

#[test]
fn show_json_batches_multiple_threads_in_one_invocation() {
    let h = Home::new();
    drop(h.thread("look", "first", vec![say("alpha")]));
    drop(h.thread("look", "second", vec![say("beta")]));

    let o = h.skein(&["show", "-j", "--batch", "first", "missing-thread", "second"]);
    assert!(o.status.success(), "{o:?}");
    let lines: Vec<Value> = String::from_utf8(o.stdout)
        .unwrap()
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    let states: Vec<&str> = lines
        .iter()
        .filter(|v| v["event"] == "state")
        .map(|v| v["name"].as_str().unwrap())
        .collect();
    let errors: Vec<&str> = lines
        .iter()
        .filter(|v| v["event"] == "error")
        .map(|v| v["name"].as_str().unwrap())
        .collect();
    assert_eq!(states, vec!["first", "second"]);
    assert_eq!(errors, vec!["missing-thread"]);

    // Without --batch, `skein show -j <thread> <page>` preserves its error behavior.
    let bad = h.skein(&["show", "-j", "first", "1.txt"]);
    assert!(!bad.status.success(), "{bad:?}");
    assert!(String::from_utf8_lossy(&bad.stderr).contains("can't be combined with a page"));
}
