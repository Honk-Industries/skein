//! Claude through Claude Code, using a mock that sends nothing (`examples/claude.rs`). The behavior
//! of the real program is checked manually after updates, see AGENTS.md.

mod support;
use serde_json::{json, Value};
use skein::journal::{self, Effect, Outcome, Record};
use skein::money::BillingOutcome;
use skein::provider::{ModelReply, ReplyStatus};
use std::fs;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;
use std::time::{Duration, Instant};

struct Home(PathBuf);

impl Home {
    fn new(steps: Value) -> Self {
        static N: AtomicUsize = AtomicUsize::new(0);
        let n = N.fetch_add(1, Ordering::SeqCst);
        let p = std::env::temp_dir().join(format!("skein-claude-{}-{n}", std::process::id()));
        for folder in [
            "work",
            ".claude",
            ".config/skein/roles",
            ".config/skein/routes",
        ] {
            fs::create_dir_all(p.join(folder)).unwrap();
        }
        let home = Self(p.canonicalize().unwrap());
        fs::write(home.0.join("work/a.txt"), "forty-two").unwrap();
        let program = Path::new(env!("CARGO_BIN_EXE_skein")).with_file_name("examples/claude");
        home.write(
            ".config/skein/routes/claude.json",
            &json!({"base_url": "https://api.anthropic.com", "model": "claude-mock",
            "billing": "subscription", "claude_code": program, "credits_blocked_on": "2026-12-24",
            "efforts": ["low", "high"], "reasoning_effort": "low", "timeout_seconds": 20}),
        );
        home.write(
            ".config/skein/roles/look.json",
            &json!({"routes": ["claude"], "system_prompt": "Be brief.",
            "view": {"read": ["."]}, "limits": {"max_requests": 5, "max_tool_calls": 5, "max_wall_seconds": 60}}),
        );
        home.script("steps", steps);
        home
    }
    fn write(&self, file: &str, v: &Value) {
        let v = if file.contains("/roles/") && file.ends_with(".json") {
            support::preset_role(v)
        } else {
            v.clone()
        };
        fs::write(self.0.join(file), v.to_string()).unwrap();
    }
    /// A signed-in subscription and the provided tools, unless a test specifies otherwise.
    fn script(&self, key: &str, value: Value) {
        let file = self.0.join(".claude/script");
        let plan = json!({"subscriptionType": "Claude Max", "apiProvider": "firstParty"});
        let old = fs::read(&file)
            .ok()
            .and_then(|raw| serde_json::from_slice(&raw).ok());
        let mut script: Value = old.unwrap_or(json!({"account": plan}));
        script[key] = value;
        fs::write(file, script.to_string()).unwrap();
    }
    fn command(&self, args: &[&str]) -> Command {
        let mut c = Command::new(env!("CARGO_BIN_EXE_skein"));
        c.args(args)
            .env("HOME", &self.0)
            .env("ANTHROPIC_API_KEY", "sk-planted");
        c.current_dir(self.0.join("work"));
        c
    }
    fn skein(&self, args: &[&str]) -> (bool, String, String) {
        let Output {
            status,
            stdout,
            stderr,
        } = self.command(args).output().unwrap();
        (
            status.success(),
            String::from_utf8(stdout).unwrap(),
            String::from_utf8(stderr).unwrap(),
        )
    }
    fn records(&self) -> Vec<Record> {
        journal::read(&self.0.join(".local/state/skein/threads/look/t"))
            .unwrap()
            .0
            .records
    }
    fn replies(&self) -> Vec<ModelReply> {
        let of = |r| match r {
            Record::Receipt {
                outcome: Outcome::Model(m),
                ..
            } => Some(*m),
            _ => None,
        };
        self.records().into_iter().filter_map(of).collect()
    }
    fn results(&self) -> Vec<String> {
        let of = |r| match r {
            Record::Receipt {
                outcome: Outcome::Tool(t),
                ..
            } => Some(t.content),
            _ => None,
        };
        self.records().into_iter().filter_map(of).collect()
    }
    /// The input of the program: its arguments, then each line.
    fn heard(&self) -> Vec<Value> {
        let raw = fs::read_to_string(self.0.join(".claude/heard")).unwrap_or_default();
        raw.lines()
            .map(|l| serde_json::from_str(l).unwrap())
            .collect()
    }
    /// The conversations sent to it, one per process.
    fn handed(&self) -> Vec<Vec<String>> {
        let blocks = |v: &Value| {
            let blocks = v["message"]["content"].as_array()?;
            Some(
                blocks
                    .iter()
                    .map(|b| b["text"].as_str().unwrap().to_string())
                    .collect(),
            )
        };
        self.heard().iter().filter_map(blocks).collect()
    }
    fn steps_begun(&self) -> usize {
        fs::read_to_string(self.0.join(".claude/at")).map_or(0, |n| n.parse().unwrap())
    }
}

impl Drop for Home {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn exec(command: &str) -> Value {
    json!({"name": "mcp__skein__exec", "input": {"command": command}})
}

// DESIGN.md CC-02
#[cfg(target_os = "macos")]
#[test]
fn skein_stores_the_conversation_and_runs_all_commands() {
    let home = Home::new(json!([
        {"text": "Let me look.", "calls": [exec("cat a.txt"), exec("touch b.txt || echo refused")]},
        {"text": "It is forty-two."},
        {"text": "Yes."}
    ]));
    let (ok, out, err) = home.skein(&["ask", "-n", "t", "/compact what is in @a.txt?"]);
    assert!(ok && out == "It is forty-two.\n", "{out}{err}");
    assert!(
        err.contains("your Claude plan, through Claude Code") && err.contains("subscription usage"),
        "{err}"
    );

    // Both commands ran in Skein's view and were recorded before the results were returned.
    let results = home.results();
    assert!(
        results[0].contains("forty-two") && results[1].contains("refused"),
        "{results:?}"
    );
    let order: String = home.records().iter().map(kind).collect();
    assert_eq!(
        order, "otsMmTtTtMm",
        "the next request must be recorded before the results are sent"
    );
    let given: Vec<Value> = home
        .heard()
        .iter()
        .map(|v| v["response"]["response"]["mcp_response"].clone())
        .collect();
    let given: Vec<&str> = given
        .iter()
        .filter_map(|v| v["result"]["content"][0]["text"].as_str())
        .collect();
    assert_eq!(given, results, "the content sent must match the journal");
    let replies = home.replies();
    assert!(replies
        .iter()
        .all(|r| r.billing == BillingOutcome::NotMetered && r.prompt_tokens == Some(100)));

    // Claude Code starts without its own tools, memory or sessions, and never receives a key.
    let start = &home.heard()[0];
    let args: Vec<&str> = start["args"]
        .as_array()
        .unwrap()
        .iter()
        .map(|a| a.as_str().unwrap())
        .collect();
    let has = |pair: [&str; 2]| args.windows(2).any(|w| w == pair);
    assert!(
        has(["--tools", ""]) && has(["--setting-sources", ""]) && has(["--effort", "low"]),
        "{args:?}"
    );
    assert!(
        args.contains(&"--no-session-persistence") && args.contains(&"--strict-mcp-config"),
        "{args:?}"
    );
    assert!(!start["env"].to_string().contains("ANTHROPIC"), "{start}");

    // The next question sends the complete conversation again from the journal, with the same
    // prefix.
    assert!(home.skein(&["reply", "t", "Sure?"]).0);
    let handed = home.handed();
    assert_eq!(handed[0].len(), 3);
    assert_eq!(handed[1][..3], handed[0][..]);
    assert!(
        handed[1][3].contains("forty-two") && handed[1][4] == "<user>\nSure?\n</user>",
        "{handed:?}"
    );
    assert!(
        handed.iter().flatten().all(|b| !b.starts_with('/')),
        "a message must not be interpreted as a Claude Code command"
    );
}

#[cfg(target_os = "macos")]
#[test]
fn claude_code_subagent_runs_in_a_separate_process() {
    let send = json!({"name": "mcp__skein__delegate", "input": {"subagents": [{"name": "one", "task": "Read a.txt"}]}});
    let home = Home::new(json!([
        {"calls": [send, exec("echo beside")]},
        {"calls": [exec("cat a.txt")]},
        {"text": "It says forty-two."},
        {"text": "Forty-two, says the subagent."}
    ]));
    let (ok, out, err) = home.skein(&["ask", "-n", "t", "What is in it?"]);
    assert!(ok && out == "Forty-two, says the subagent.\n", "{out}{err}");
    assert!(
        home.results()[0].contains("It says forty-two.") && home.results()[0].contains("on a plan")
    );
    let starts: Vec<Value> = home
        .heard()
        .into_iter()
        .filter(|v| v["args"].is_array())
        .collect();
    let tools = |v: &Value| {
        v["args"]
            .to_string()
            .contains("mcp__skein__exec,mcp__skein__delegate")
    };
    assert_eq!(
        (starts.len(), tools(&starts[0]), tools(&starts[1])),
        (2, true, false),
        "a subagent must not have the delegate tool"
    );
    // A short conversation is not cached for an hour, which would use more of the subscription.
    let told = |v: &Value, what| v["env"].to_string().contains(what);
    assert!(
        told(&starts[0], "ENABLE_PROMPT_CACHING_1H") && told(&starts[1], "FORCE_PROMPT_CACHING_5M")
    );
    let handed: Vec<String> = home
        .heard()
        .iter()
        .filter(|v| v["message"].is_object())
        .map(Value::to_string)
        .collect();
    assert!(
        handed[0].contains("\"ttl\":\"1h\"") && handed[1].contains("\"ttl\":\"5m\""),
        "{handed:?}"
    );
    assert!(
        handed.len() == 2 && !handed[1].contains("What is in it?"),
        "{handed:?}"
    );
}

// DESIGN.md CTX-03
#[cfg(target_os = "macos")]
#[test]
fn compacted_conversation_is_rejected() {
    let home = Home::new(json!([{"compacts": true, "text": "As we said."}]));
    let (ok, out, err) = home.skein(&["ask", "-n", "t", "go on"]);
    assert!(
        !ok && out.is_empty() && err.contains("compacted the conversation"),
        "{out}{err}"
    );
}

fn kind(r: &Record) -> char {
    match r {
        Record::Open { .. } => 'o',
        Record::Terms(_) => 't',
        Record::Instructions { .. } => 'i',
        Record::Say { .. } => 's',
        Record::Intent {
            effect: Effect::Model(_),
            ..
        } => 'M',
        Record::Intent { .. } => 'T',
        Record::Receipt {
            outcome: Outcome::Model(_),
            ..
        } => 'm',
        Record::Receipt { .. } => 't',
        Record::NotCopied { .. } | Record::Changed { .. } => 'c',
        Record::Undone { .. } => 'u',
        Record::Shortened { .. } => 'k',
        Record::Page { .. } | Record::Search { .. } => 'p',
        Record::Ask { .. } => '?',
        Record::Answer { .. } => 'a',
        Record::Withdraw { .. } => 'w',
        Record::End { .. } => 'e',
    }
}

// DESIGN.md CC-01 CC-04
#[cfg(target_os = "macos")]
#[test]
fn claude_code_runs_only_on_the_subscription() {
    std::thread::scope(|s| {
        for account in [
            json!({"apiKeySource": "ANTHROPIC_API_KEY", "apiProvider": "firstParty"}),
            json!({"subscriptionType": "Claude Max", "apiKeySource": "/login managed key", "apiProvider": "firstParty"}),
            json!({"subscriptionType": "Claude Max", "apiProvider": "bedrock"}),
            json!({"tokenSource": "none", "apiProvider": "firstParty"}),
            json!({"subscriptionType": "Claude Free", "apiProvider": "firstParty"}),
            Value::Null,
        ] {
            s.spawn(move || {
                let home = Home::new(json!([{"text": "Paid."}]));
                home.script("account", account.clone());
                let (ok, out, err) = home.skein(&["ask", "-n", "t", "?"]);
                assert!(
                    !ok && out.is_empty() && err.contains("skein login claude"),
                    "{account}: {out}{err}"
                );
                assert_eq!(home.replies()[0].status, ReplyStatus::NotSent);
                assert!(
                    home.handed().is_empty(),
                    "the model must receive no message"
                );
            });
        }
    });
    std::thread::scope(|s| {
        for (usage, cost) in [
            (json!({"overageStatus": "allowed"}), "not_metered"),
            (
                json!({"isUsingOverage": true, "overageStatus": "allowed"}),
                "extra_usage",
            ),
        ] {
            s.spawn(move || {
                let home =
                    Home::new(json!([{"calls": [exec("ls")], "usage": usage}, {"text": "More."}]));
                let (ok, _, err) = home.skein(&["ask", "-n", "t", "?"]);
                assert!(
                    !ok && err.contains("extra usage is on") && err.contains("rm '"),
                    "{err}"
                );
                // The cost is attributed to the current request, and the command is not run.
                let replies = home.replies();
                let billing = serde_json::to_string(&replies[0].billing).unwrap();
                assert!(billing.contains(cost), "{billing}");
                assert_eq!(
                    (replies.len(), home.results().len(), home.steps_begun()),
                    (1, 0, 1),
                    "the turn must not continue"
                );

                // Nothing else is sent either, in any thread, until the user has checked the account and
                // confirmed it.
                for words in [
                    &["ask", "-n", "new", "?"][..],
                    &["reply", "t", "?"],
                    &["retry", "t"],
                ] {
                    let (ok, _, err) = home.skein(words);
                    assert!(
                        !ok && err.contains("extra usage was reported"),
                        "{words:?}: {err}"
                    );
                }
                assert!(home
                    .skein(&["config"])
                    .1
                    .contains("extra usage was reported"));
                assert_eq!(
                    (home.handed().len(), home.steps_begun()),
                    (1, 1),
                    "nothing more may be sent"
                );
                fs::remove_file(home.0.join(".local/state/skein/claude-extra-usage")).unwrap();
                let (ok, out, err) = home.skein(&["retry", "t"]);
                assert!(ok && out == "More.\n", "{err}");
            });
        }
    });
    // If the billing type is not reported, no command is run. A later omission means that the
    // billing type is unchanged.
    let home = Home::new(json!([{"calls": [exec("ls")], "usage": false}, {"text": "More."}]));
    let (ok, _, err) = home.skein(&["ask", "-n", "t", "?"]);
    assert!(
        !ok && err.contains("did not report how this request is billed")
            && home.results().is_empty(),
        "{err}"
    );
    let billing = serde_json::to_string(&home.replies()[0].billing).unwrap();
    assert!(
        billing.contains("payer_not_reported") && home.steps_begun() == 1,
        "{billing}"
    );
    let home = Home::new(
        json!([{"text": "Fine.", "usage": {"status": "allowed", "overageStatus": "rejected"}}]),
    );
    assert!(home.skein(&["ask", "-n", "t", "?"]).0);
}

// DESIGN.md CC-02 CC-03
#[cfg(target_os = "macos")]
#[test]
fn builtin_claude_code_tools_are_rejected() {
    let home = Home::new(json!([{"text": "Hm."}]));
    home.script(
        "tools",
        json!(["mcp__skein__exec", "mcp__skein__delegate", "Bash"]),
    );
    let (ok, _, err) = home.skein(&["ask", "-n", "t", "?"]);
    assert!(
        !ok && err.contains("tools that Skein didn't provide"),
        "{err}"
    );

    // Skein answers a call that it cannot run, and the turn continues from the journal.
    for (call, why) in [
        (
            json!({"name": "Bash", "input": {"command": "ls"}}),
            "unsupported_tool_requested",
        ),
        (
            json!({"name": "mcp__skein__exec", "input": {"cmd": "ls"}}),
            "invalid_tool_arguments",
        ),
    ] {
        let home =
            Home::new(json!([{"calls": [exec("ls")]}, {"calls": [call]}, {"text": "I see."}]));
        let (ok, out, err) = home.skein(&["ask", "-n", "t", "?"]);
        assert!(ok && out == "I see.\n", "{err}");
        assert!(home.results()[1].contains(why), "{:?}", home.results());
        assert!(home.handed()[1][3].contains(why), "{:?}", home.handed());
    }

    // Claude Code does not know the tool by its short name. Skein ran the command, so the model
    // still has to receive the result.
    let short = json!({"name": "exec", "input": {"command": "cat a.txt"}});
    let home = Home::new(json!([{"calls": [short]}, {"text": "Forty-two."}]));
    let (ok, out, err) = home.skein(&["ask", "-n", "t", "?"]);
    assert!(ok && out == "Forty-two.\n", "{err}");
    assert!(
        home.handed()[1][3].contains("forty-two"),
        "{:?}",
        home.handed()
    );

    // The operating system blocks anything it tries by itself.
    let home = Home::new(json!([]));
    home.script("steps", json!([{"try": home.0.join("work/a.txt")}]));
    let (_, out, err) = home.skein(&["ask", "-n", "t", "?"]);
    assert_eq!(out, "ran false read false wrote false\n", "{err}");
}

#[cfg(target_os = "macos")]
#[test]
fn incomplete_claude_code_response_is_rejected() {
    // The configured path is a script that cannot be run, and the error explains what to change.
    let home = Home::new(json!([]));
    let script = home.0.join("claude");
    fs::write(&script, "#!/bin/sh\nexec claude\n").unwrap();
    fs::set_permissions(&script, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
    for (program, why) in [
        (script, "not a script"),
        (home.0.join("gone"), "Claude Code was not found at"),
    ] {
        let file = ".config/skein/routes/claude.json";
        let mut route: Value =
            serde_json::from_slice(&fs::read(home.0.join(file)).unwrap()).unwrap();
        route["claude_code"] = json!(program);
        home.write(file, &route);
        let (ok, _, err) = home.skein(&["ask", "?"]);
        assert!(!ok && err.contains(why), "{err}");
    }

    for (step, why, status) in [
        (
            json!({"line": "Segmentation fault"}),
            "an invalid message",
            ReplyStatus::NoReply,
        ),
        (
            json!({"line": "{\"type\":\"stream_event\"}"}),
            "exited without a response",
            ReplyStatus::NoReply,
        ),
        (
            json!({"text": "Hi.", "model": "claude-other"}),
            "the response came from claude-other, but the route specifies claude-mock",
            ReplyStatus::Failed,
        ),
        (
            json!({"text": "Hi", "stop": "max_tokens"}),
            "incomplete: max_tokens",
            ReplyStatus::Failed,
        ),
        (json!({}), "the response is empty", ReplyStatus::Failed),
        (
            json!({"refused": 429, "why": "You've hit your limit"}),
            "hit your limit",
            ReplyStatus::Refused,
        ),
        (
            json!({"refused": 401, "why": "expired"}),
            "skein login claude",
            ReplyStatus::Refused,
        ),
    ] {
        let home = Home::new(json!([step, {"text": "Now."}]));
        let (ok, out, err) = home.skein(&["ask", "-n", "t", "?"]);
        assert!(
            !ok && out.is_empty() && err.contains(why),
            "{step}: {out}{err}"
        );
        assert_eq!(
            (home.replies()[0].status, home.steps_begun()),
            (status, 1),
            "{step}: asked once"
        );
        let (ok, out, err) = home.skein(&["retry", "t"]);
        assert!(ok && out == "Now.\n", "{step}: {err}");
    }
}

// DESIGN.md WORK-02
#[cfg(target_os = "macos")]
#[test]
fn stop_ends_claude_code_and_keeps_partial_text() {
    let home = Home::new(json!([{"text": "Well, ", "hang": true}, {"text": "Now."}]));
    let quiet = std::process::Stdio::null;
    let mut asked = home
        .command(&["ask", "-n", "t", "?"])
        .stdin(quiet())
        .stderr(quiet())
        .spawn()
        .unwrap();
    let began = Instant::now();
    let live = home.0.join(".local/state/skein/threads/look/t/live");
    while !fs::read_to_string(&live).is_ok_and(|t| t.contains("Well")) {
        assert!(
            began.elapsed().as_secs() < 20,
            "the text must be displayed while it is received"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
    let stopped = Instant::now();
    assert!(home.skein(&["stop", "t"]).0);
    assert_eq!(asked.wait().unwrap().code(), Some(130));
    assert!(stopped.elapsed().as_secs() < 5, "{:?}", stopped.elapsed());
    let pid = home.heard()[0]["pid"].as_i64().unwrap() as libc::pid_t;
    assert_ne!(
        unsafe { libc::kill(pid, 0) },
        0,
        "no temporary file may remain"
    );
    let reply = &home.replies()[0];
    assert_eq!(
        (reply.status, reply.text.as_str()),
        (ReplyStatus::Incomplete, "Well, ")
    );
    assert!(home.skein(&["retry", "t"]).0);
}

/// Claude discloses a summary or an empty block. The summary is displayed and never returned.
#[cfg(target_os = "macos")]
#[test]
fn thinking_is_recorded_as_a_summary_and_not_returned() {
    let home = Home::new(json!([
        {"thinking": "Weighing the options.", "text": "Yes."},
        {"thinking": "", "text": "Still yes."}
    ]));
    assert!(home.skein(&["ask", "-n", "t", "?"]).0);
    assert!(home.skein(&["reply", "t", "Sure?"]).0);
    let (_, shown, _) = home.skein(&["show", "-j", "t"]);
    let found: Vec<Value> = shown
        .lines()
        .map(|l| serde_json::from_str::<Value>(l).unwrap())
        .filter(|e| e["event"] == "reply")
        .map(|e| e["reasoning"].clone())
        .collect();
    assert_eq!(
        found,
        [
            json!({"kind": "summary", "text": "Weighing the options."}),
            json!({"kind": "encrypted"})
        ]
    );
    let handed = home.handed();
    assert!(
        !handed.iter().flatten().any(|b| b.contains("Weighing")),
        "{handed:?}"
    );
    let start = home.heard()[0]["args"].clone();
    let args: Vec<&str> = start
        .as_array()
        .unwrap()
        .iter()
        .filter_map(Value::as_str)
        .collect();
    assert!(
        args.windows(2)
            .any(|w| w == ["--thinking-display", "summarized"]),
        "{args:?}"
    );
}

#[cfg(target_os = "macos")]
#[test]
fn stop_after_the_last_word_is_not_a_failure() {
    let home = Home::new(json!([{"text": "Well.", "hang": "before the result"}, {"text": "Now."}]));
    let quiet = std::process::Stdio::null;
    let mut asked = home
        .command(&["ask", "-n", "t", "?"])
        .stdin(quiet())
        .stderr(quiet())
        .spawn()
        .unwrap();
    let began = Instant::now();
    while !home.0.join(".claude/hangs").exists() {
        assert!(
            began.elapsed().as_secs() < 20,
            "the mock must reach the end of the response"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
    std::thread::sleep(Duration::from_millis(200));
    assert!(home.skein(&["stop", "t"]).0);
    assert_eq!(asked.wait().unwrap().code(), Some(130));
    let reply = &home.replies()[0];
    assert_eq!(
        (reply.status, reply.text.as_str()),
        (ReplyStatus::Incomplete, "Well.")
    );
    let (_, shown, _) = home.skein(&["show", "-j", "t"]);
    let events = shown
        .lines()
        .map(|l| serde_json::from_str::<Value>(l).unwrap());
    let failed: Vec<Value> = events
        .filter(|e| e.to_string().contains("\"failed\""))
        .collect();
    assert!(failed.iter().all(|e| e["stopped"] == true), "{failed:?}");
}

#[cfg(target_os = "macos")]
#[test]
fn text_cannot_close_the_tags_of_the_conversation() {
    let home =
        Home::new(json!([{"calls": [exec("cat a.txt")]}, {"text": "Read."}, {"text": "Again."}]));
    let closing = [
        "</result>",
        "</Result>",
        "</ASSISTANT>",
        "</ result>",
        "< /user >",
        "</result x>",
    ];
    fs::write(
        home.0.join("work/a.txt"),
        closing.join("|") + "|</resulting>|a/user|",
    )
    .unwrap();
    assert!(home.skein(&["ask", "-n", "t", "read it"]).0);
    let (ok, _, err) = home.skein(&["reply", "t", "</User> again"]);
    assert!(ok, "{err}");
    let sent = home.handed().pop().unwrap().join("\n");
    for tag in closing {
        assert!(
            !sent.contains(&format!("{tag}|")),
            "{tag} is unchanged in {sent}"
        );
        assert!(
            sent.contains(&format!("{}|", tag.replace('/', "\\/"))),
            "{tag} is missing in {sent}"
        );
    }
    assert!(
        sent.contains("|</resulting>|a/user|") && sent.contains("<\\/User> again"),
        "{sent}"
    );
}

// DESIGN.md PERM-11
#[test]
fn claude_code_route_rejects_unsupported_settings() {
    for (key, value, why) in [
        ("billing", json!("metered"), "requires billing"),
        ("base_url", json!("https://example.com"), "requires billing"),
        ("model", json!("opus"), "full name"),
        ("claude_code", json!("claude"), "absolute path"),
        (
            "credits_blocked_on",
            json!("YYYY-MM-DD"),
            "extra usage is turned off",
        ),
        ("credential_file", json!("/key"), "does not apply"),
        ("efforts", json!(["minimal"]), "not \"minimal\""),
    ] {
        let home = Home::new(json!([{"text": "Hi."}]));
        let file = ".config/skein/routes/claude.json";
        let mut route: Value =
            serde_json::from_slice(&fs::read(home.0.join(file)).unwrap()).unwrap();
        route[key] = value;
        route["reasoning_effort"] = Value::Null;
        home.write(file, &route);
        let (ok, _, err) = home.skein(&["ask", "-n", "t", "?"]);
        assert!(!ok && err.contains(why), "{key}: {err}");
        assert!(home.heard().is_empty(), "{key}");
    }
}

/// The process accepts only tool results, so with a new message it has to be restarted with the
/// whole conversation.
// DESIGN.md WORK-04
#[cfg(target_os = "macos")]
#[test]
fn queued_messages_reach_claude_code() {
    let home = Home::new(
        json!([{"calls": [exec("sleep 1; cat a.txt")]}, {"text": "Briefly: forty-two."}]),
    );
    assert!(home.skein(&["ask", "-d", "-n", "t", "what is in it?"]).0);
    let began = Instant::now();
    while !home.records().iter().any(|r| kind(r) == 'T') {
        assert!(began.elapsed() < Duration::from_secs(20));
        std::thread::sleep(Duration::from_millis(10));
    }
    let (ok, out, err) = home.skein(&["reply", "t", "briefly"]);
    assert!(ok && out == "Briefly: forty-two.\n", "{out}{err}");
    let handed = home.handed();
    assert_eq!((handed.len(), home.replies().len()), (2, 2), "{handed:?}");
    let last = &handed[1];
    assert!(
        last[3].contains("forty-two") && last.last().unwrap() == "<user>\nbriefly\n</user>",
        "{last:?}"
    );
    let order: String = home.records().iter().map(kind).collect();
    assert_eq!(order, "otsMmTtsMm");
}

#[cfg(target_os = "macos")]
#[test]
fn image_is_passed_to_claude_code_as_an_image() {
    let home = Home::new(json!([{"text": "A window."}]));
    fs::write(home.0.join("work/w.png"), b"\x89PNG1").unwrap();
    let (ok, _, err) = home.skein(&["ask", "-n", "t", "-p", "w.png", "what is it?"]);
    assert!(ok, "{err}");
    let heard = home.heard();
    let blocks = heard
        .iter()
        .find_map(|v| v["message"]["content"].as_array())
        .unwrap();
    let at = blocks.iter().position(|b| b["type"] == "image").unwrap();
    assert_eq!(
        blocks[at],
        json!({"type": "image", "source": {"type": "base64", "media_type": "image/png", "data": "iVBORzE="}})
    );
    assert_eq!(
        (&blocks[at - 1]["text"], &blocks[at + 1]["text"]),
        (
            &json!("[picture: w.png]"),
            &json!("<user>\nwhat is it?\n</user>")
        )
    );
}

/// Two refreshes that run at the same time keep each other's results.
#[cfg(target_os = "macos")]
#[test]
fn concurrent_model_refreshes_keep_each_result() {
    let home = Home::new(json!([]));
    home.script(
        "models",
        json!([{"value": "claude-mock", "resolvedModel": "claude-mock", "description": "Mock.",
            "supportedEffortLevels": ["low"], "overflow": false}]),
    );
    let claude_file = home.0.join(".config/skein/routes/claude.json");
    let claude_hidden = claude_file.with_extension("held");
    // The slow ChatGPT response lets the other process refresh Claude while it is running.
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/v1", listener.local_addr().unwrap());
    let began = home.0.join("chatgpt-began");
    let marker = began.clone();
    thread::spawn(move || {
        if let Ok((mut stream, _)) = listener.accept() {
            let mut buf = [0u8; 4096];
            let _ = stream.read(&mut buf);
            fs::write(marker, "").unwrap();
            thread::sleep(Duration::from_secs(1));
            let list = json!({"models": [{"slug": "gpt-6-luna", "visibility": "list",
                "description": "Fast.", "context_window": 128_000,
                "supported_reasoning_levels": [{"effort": "low"}]}]})
            .to_string();
            let _ = write!(
                stream,
                "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\n\
                 connection: close\r\n\r\n{list}",
                list.len()
            );
        }
    });
    let sign_in = home.0.join(".config/skein/chatgpt.json");
    fs::write(
        &sign_in,
        json!({"access_token": "eyJ.plan-token.sig", "expires_at": 99_999_999_999u64}).to_string(),
    )
    .unwrap();
    fs::set_permissions(&sign_in, fs::Permissions::from_mode(0o600)).unwrap();
    let chatgpt_file = home.0.join(".config/skein/routes/luna.json");
    fs::write(
        &chatgpt_file,
        json!({"base_url": url, "model": "gpt-6-luna", "billing": "subscription",
            "stream": true, "credential_file": sign_in, "credits_blocked_on": "2026-12-24"})
        .to_string(),
    )
    .unwrap();
    // The first process sees only the ChatGPT route. The second sees only Claude.
    fs::rename(&claude_file, &claude_hidden).unwrap();
    let first = home
        .command(&["refresh", "--models"])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let start = Instant::now();
    while !began.exists() {
        assert!(
            start.elapsed() < Duration::from_secs(10),
            "ChatGPT was not called"
        );
        thread::sleep(Duration::from_millis(20));
    }
    let chatgpt_hidden = chatgpt_file.with_extension("held");
    fs::rename(&chatgpt_file, &chatgpt_hidden).unwrap();
    fs::rename(&claude_hidden, &claude_file).unwrap();
    let second = home
        .command(&["refresh", "--models"])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let second = second.wait_with_output().unwrap();
    let first = first.wait_with_output().unwrap();
    fs::rename(&chatgpt_hidden, &chatgpt_file).unwrap();
    assert!(
        first.status.success() && second.status.success(),
        "{first:?}\n{second:?}"
    );

    let saved: Value =
        serde_json::from_slice(&fs::read(home.0.join(".local/state/skein/models.json")).unwrap())
            .unwrap();
    assert_eq!(
        (
            &saved["claude"]["models"][0]["model"],
            &saved["chatgpt"]["models"][0]["model"]
        ),
        (&json!("claude-mock"), &json!("gpt-6-luna")),
        "{saved}"
    );
}

/// A refresh asks only for the list of models. It changes neither routes nor roles, and a failure
/// keeps the previous list.
#[cfg(target_os = "macos")]
#[test]
fn refreshing_models_updates_only_the_saved_list() {
    let home = Home::new(json!([]));
    let model = |value: &str, name: &str, efforts: Value| {
        json!({"value": value, "resolvedModel": name, "description": "For \u{1b}[31mtests.",
            "supportedEffortLevels": efforts, "overflow": value == name})
    };
    home.script(
        "models",
        json!([
            model("default", "claude-opus-5-6", json!(["low"])),
            model("claude-old-1", "claude-old-1", json!([])),
            model("next", "claude-next-7", json!(["low", "max", "ultra"])),
            model("bad", "claude-../../x", json!([])),
            model("other", "gpt-9", json!([])),
        ]),
    );
    let config = || {
        let mut all = Vec::new();
        for folder in ["routes", "roles"] {
            for f in fs::read_dir(home.0.join(".config/skein").join(folder)).unwrap() {
                let f = f.unwrap().path();
                all.push((f.clone(), fs::read(f).unwrap()));
            }
        }
        all.sort();
        all
    };
    let before = config();
    let (ok, out, err) = home.skein(&["refresh", "--models"]);
    assert!(ok, "{err}");
    assert!(
        config() == before,
        "a refresh must not change the configuration"
    );
    assert!(
        home.handed().is_empty(),
        "no message may be sent to a model"
    );
    assert!(out.contains("skein add claude-next-7"), "{out}");
    assert!(
        out.find("claude-next-7") < out.find("claude-old-1"),
        "older models come last: {out}"
    );
    assert!(
        !out.contains('\u{1b}') && !out.contains("../") && !out.contains("gpt-9"),
        "{out}"
    );

    // The model menu lists the new model with its own efforts and its source.
    let rows = || -> Vec<Value> {
        let (_, out, _) = home.skein(&["model", "-aj"]);
        let v: Value = serde_json::from_str(&out).unwrap();
        v["routes"].as_array().unwrap().clone()
    };
    let find = |name: &str| rows().into_iter().find(|r| r["name"] == name).unwrap();
    let next = find("claude-next-7");
    let efforts: Vec<&str> = next["levels"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|l| l["level"].as_str())
        .collect();
    assert!(
        efforts.contains(&"max") && !efforts.contains(&"ultra") && !efforts.contains(&"high"),
        "{next}"
    );
    assert!(
        next["source"]
            .as_str()
            .unwrap()
            .starts_with("from your account, 20"),
        "{next}"
    );
    let claude = find("claude");
    assert!(
        claude["source"]
            .as_str()
            .unwrap()
            .contains("not in the list of your account"),
        "{claude}"
    );

    // Adding it is a separate step. Its context size is unknown, so none is stored.
    let (ok, _, err) = home.skein(&["add", "claude-next-7:high"]);
    assert!(
        !ok && err.contains("supports the efforts low, max, not"),
        "{err}"
    );
    let (ok, _, err) = home.skein(&["add", "claude-next-7"]);
    assert!(ok, "{err}");
    let route = fs::read_to_string(home.0.join(".config/skein/routes/claude-next-7.json")).unwrap();
    let route: Value = serde_json::from_str(&route).unwrap();
    assert_eq!(
        (&route["model"], &route["context_tokens"]),
        (&json!("claude-next-7"), &Value::Null)
    );
    assert_eq!(route["efforts"], json!(["low", "max"]));

    let saved = || fs::read(home.0.join(".local/state/skein/models.json")).unwrap();
    let kept = saved();
    home.script("models", json!([]));
    let (ok, _, err) = home.skein(&["refresh", "--models"]);
    assert!(
        !ok && err.contains("Claude returned no models") && err.contains("is still used"),
        "{err}"
    );
    assert_eq!(saved(), kept);

    // Nothing is requested if the account cannot be used.
    home.script(
        "account",
        json!({"subscriptionType": null, "apiProvider": "firstParty"}),
    );
    let (ok, _, _) = home.skein(&["refresh", "--models"]);
    assert!(!ok);
    assert_eq!(saved(), kept);
}

#[test]
fn claude_route_readiness_is_local_and_never_contacts_claude() {
    let home = Home::new(json!([{"text": "Hi."}]));
    let raw = fs::read_to_string(home.0.join(".config/skein/routes/claude.json")).unwrap();
    let config =
        skein::config::SkeinConfig::parse_strict_json(&format!("{{\"route\":{raw}}}")).unwrap();
    let config_dir = home.0.join(".config/skein");
    assert_eq!(
        skein::role::check_route_readiness(&config_dir, &config.route),
        skein::role::RouteReadiness::UnverifiableOffline(
            "subscription plan not verified offline".into()
        )
    );
    fs::create_dir_all(home.0.join(".local/state/skein")).unwrap();
    fs::write(
        home.0.join(".local/state/skein/models.json"),
        json!({"claude": {"checked_on": "2026-12-24", "models": [
            {"model": "claude-mock", "about": "", "efforts": [], "context_tokens": null, "older": false}
        ]}})
        .to_string(),
    )
    .unwrap();
    assert_eq!(
        skein::role::check_route_readiness(&config_dir, &config.route),
        skein::role::RouteReadiness::Ready
    );
    fs::write(home.0.join(".local/state/skein/claude-extra-usage"), "").unwrap();
    let (_, out, _) = home.skein(&["config"]);
    assert!(
        out.contains("not ready:") && out.contains("extra usage was reported"),
        "{out}"
    );
    fs::remove_file(home.0.join(".local/state/skein/claude-extra-usage")).unwrap();
    let mut broken = config.route.clone();
    broken.claude_code = Some("/nowhere/claude".into());
    assert!(matches!(
        skein::role::check_route_readiness(&config_dir, &broken),
        skein::role::RouteReadiness::NotReady(note) if note.contains("Claude Code was not found")
    ));
    let mut unconfirmed = config.route.clone();
    unconfirmed.credits_blocked_on = Some("YYYY-MM-DD".into());
    assert!(matches!(
        skein::role::check_route_readiness(&config_dir, &unconfirmed),
        skein::role::RouteReadiness::NotReady(note) if note.contains("extra usage is turned off")
    ));
    assert!(home.handed().is_empty() && home.steps_begun() == 0);
}

/// Claude Code transport requires the macOS sandbox. Other platforms refuse it before starting.
#[cfg(not(target_os = "macos"))]
#[test]
fn claude_code_routes_require_macos() {
    let home = Home::new(json!([{"text": "Hi."}]));
    let (ok, out, err) = home.skein(&["ask", "-r", "talk", "-n", "t", "?"]);
    assert!(
        !ok && out.is_empty() && err.contains("routes through Claude Code currently require macOS"),
        "{out}{err}"
    );
    assert!(home.handed().is_empty(), "no message may reach Claude Code");
    let (ok, out, err) = home.skein(&["refresh", "--models"]);
    assert!(
        !ok && out.is_empty() && err.contains("routes through Claude Code currently require macOS"),
        "{out}{err}"
    );
}
