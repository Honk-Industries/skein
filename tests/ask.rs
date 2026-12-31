//! `skein ask` with the real program, a temporary home directory and a mock model on this computer.
//! `view.rs` tests the commands run by a model.

mod support;
use serde_json::{json, Value};
use skein::config::{DelegationStyle, StopConfig};
use skein::engine::{execute, CancelBoundary, CrashStep, RunAction, RunOptions};
use skein::journal::{self, Effect, Journal, ModelRequest, Next, Outcome, Record};
use skein::money::{BillingOutcome, PicoUsd};
use skein::provider::{Api, ModelReply, ReplyStatus};
use skein::role::settings;
use skein::spend::Spend;
use std::fs;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;

struct Home(PathBuf);
impl Home {
    fn new(url: &str) -> Self {
        static N: AtomicUsize = AtomicUsize::new(0);
        let n = N.fetch_add(1, Ordering::SeqCst);
        let p = std::env::temp_dir().join(format!("skein-ask-{}-{n}", std::process::id()));
        fs::create_dir_all(p.join("work")).unwrap();
        let home = Self(p.canonicalize().unwrap());
        home.write(
            "routes/mock.json",
            &json!({"base_url": url, "model": "mock", "billing": "local"}),
        );
        home.write(
            "roles/look.json",
            &json!({"model": "mock", "files": "none", "subagents": ["mock"], "system_prompt": "Be brief."}),
        );
        home
    }
    fn config(&self) -> PathBuf {
        self.0.join(".config/skein")
    }
    fn write(&self, file: &str, v: &Value) {
        let f = self.config().join(file);
        fs::create_dir_all(f.parent().unwrap()).unwrap();
        fs::write(f, v.to_string()).unwrap();
    }
    fn command(&self, args: &[&str]) -> Command {
        let mut c = Command::new(env!("CARGO_BIN_EXE_skein"));
        c.args(args)
            .env("HOME", &self.0)
            .current_dir(self.0.join("work"));
        c
    }
    fn skein(&self, args: &[&str]) -> Output {
        self.command(args).output().unwrap()
    }
    /// The thread names of a role, in no particular order.
    fn threads(&self) -> Vec<String> {
        let dir = self.0.join(".local/state/skein/threads/look");
        let found = fs::read_dir(dir).into_iter().flatten().flatten();
        found
            .map(|e| e.file_name().into_string().unwrap())
            .collect()
    }
    fn records(&self, name: &str) -> usize {
        journal::read(&self.thread(name)).unwrap().0.records.len()
    }
    fn thread(&self, name: &str) -> PathBuf {
        self.0.join(".local/state/skein/threads/look").join(name)
    }
    /// The only route is metered at an address that cannot exist, so any attempt to send a request
    /// fails with a DNS error.
    fn paid(&self) {
        let key = self.0.join("key");
        fs::write(&key, "sk-planted-key").unwrap();
        fs::set_permissions(&key, std::os::unix::fs::PermissionsExt::from_mode(0o600)).unwrap();
        self.write(
            "routes/paid.json",
            &json!({"base_url": "https://skein-test.invalid/v1", "model": "m",
            "billing": "metered", "credential_file": key}),
        );
        self.write(
            "roles/look.json",
            &json!({"model": "paid", "files": "none", "subagents": ["paid"]}),
        );
    }
    /// The command that the list suggests for its only thread, as arguments of `skein`.
    fn way(&self) -> Vec<String> {
        let list: Value = serde_json::from_slice(&self.skein(&["list", "-j"]).stdout).unwrap();
        list["threads"][0]["resume_command"]
            .as_str()
            .map_or_else(Vec::new, |w| {
                w.split(' ').skip(1).map(String::from).collect()
            })
    }
    fn go(&self, words: &[String]) -> Output {
        self.skein(&words.iter().map(String::as_str).collect::<Vec<_>>())
    }
}
impl Drop for Home {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Skein never waits for a thread that is in use. Programs started by other tests briefly hold
/// copies of every open lock, so these tests must retry for a short time.
fn unlocked<T>(mut act: impl FnMut() -> Result<T, String>) -> Result<T, String> {
    let began = std::time::Instant::now();
    loop {
        match act() {
            Err(e) if e.starts_with("writer_locked") && began.elapsed().as_secs() < 2 => {
                thread::sleep(std::time::Duration::from_millis(10))
            }
            done => return done,
        }
    }
}

fn text(o: &[u8]) -> String {
    String::from_utf8(o.to_vec()).unwrap()
}

fn serve(replies: Vec<Value>) -> (String, Arc<Mutex<Vec<Value>>>) {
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
            let reply = replies
                .get(log.len())
                .or(replies.last())
                .unwrap()
                .to_string();
            log.push(serde_json::from_str(&body).unwrap());
            let _ = write!(
                s,
                "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{reply}",
                reply.len()
            );
        }
    });
    (url, seen)
}

fn says(text: &str) -> Value {
    json!({"model": "mock", "choices": [{"message": {"content": text}}],
        "usage": {"prompt_tokens": 200, "completion_tokens": 5, "prompt_tokens_details": {"cached_tokens": 50}}})
}

#[test]
fn ask_answers_and_continues_a_thread() {
    let (url, seen) = serve(vec![says("Vienna."), says("German.")]);
    let home = Home::new(&url);
    let first = home.skein(&["ask", "Capital of Austria?"]);
    let notes = text(&first.stderr);
    assert!(first.status.success(), "{notes}");
    assert_eq!(
        text(&first.stdout),
        "Vienna.\n",
        "stdout must contain only the answer"
    );
    let name = home.threads().pop().unwrap();
    assert_eq!(
        name, "capital-austria",
        "the thread is named after its question"
    );
    let host = url.split('/').nth(2).unwrap();
    let head = format!("look · mock · {host} · local · no file access · thread {name}\n");
    assert!(notes.starts_with(&head), "{notes}");
    assert!(
        notes.contains("1 request · tokens in: 200 (25% cached), out: 5"),
        "{notes}"
    );
    let second = home.skein(&["reply", &name, "And the language?"]);
    assert_eq!(text(&second.stdout), "German.\n");
    assert_eq!(home.threads().len(), 1);
    let seen = seen.lock().unwrap();
    assert_eq!(
        seen[0]["messages"][0],
        json!({"role": "system", "content": "Be brief."})
    );
    assert_eq!(seen[1]["messages"].as_array().unwrap().len(), 5);
    let mode = std::os::unix::fs::PermissionsExt::mode(
        &fs::metadata(home.thread(&name)).unwrap().permissions(),
    );
    assert_eq!(
        mode & 0o077,
        0,
        "a journal must be readable only by its owner"
    );
}

// DESIGN.md CMD-11
#[test]
fn model_text_cannot_imitate_skein_output() {
    let (url, _) = serve(vec![says("a\u{1b}[2Jb\rc\u{202e}d\n\ttab\u{7f}")]);
    let home = Home::new(&url);
    let out = home.skein(&["ask", "?"]);
    assert_eq!(
        text(&out.stdout),
        "a\u{fffd}[2Jb\u{fffd}c\u{fffd}d\n\ttab\u{fffd}\n"
    );
}

/// The command suggested at the end of an error, as arguments of `skein`. The test runs it
/// unchanged.
fn advice(o: &Output) -> Vec<String> {
    let err = text(&o.stderr);
    let last = err.lines().last().unwrap();
    assert!(last.starts_with("skein: "), "{err}");
    last.rsplit_once("; try: skein ")
        .expect(&err)
        .1
        .split(' ')
        .map(String::from)
        .collect()
}

#[test]
fn unknown_options_are_never_sent_as_a_question() {
    let (url, seen) = serve(vec![says("Fine.")]);
    let home = Home::new(&url);
    let sent = || seen.lock().unwrap().len();
    for typo in [
        "-effort",
        "-exec",
        "-resend",
        "-?",
        "--resnd",
        "-v is what?",
        "-dx",
        "--",
    ] {
        let o = home.skein(&["ask", typo]);
        assert!(
            o.status.code() == Some(2) && o.stdout.is_empty(),
            "{typo}: {o:?}"
        );
    }
    // `-help` parses as `-h` and `-e lp`, and still displays the help.
    let o = home.skein(&["ask", "-help"]);
    assert!(
        o.status.success() && text(&o.stdout).starts_with("usage: skein ask"),
        "{o:?}"
    );
    assert_eq!(
        (sent(), home.threads().len()),
        (0, 0),
        "no request may be sent and no thread created"
    );

    let asked = home.skein(&["ask", "--", "-h"]);
    assert_eq!(
        (text(&asked.stdout).as_str(), sent()),
        ("Fine.\n", 1),
        "{asked:?}"
    );
    assert_eq!(seen.lock().unwrap()[0]["messages"][2]["content"], "-h");

    let name = home.threads().pop().unwrap();
    let before = fs::read(home.thread(&name).join(journal::FILE)).unwrap();
    for (args, code) in [
        (["reply", &name, "-resend"], 2),
        (["reply", &name, "-h"], 0),
        (["retry", &name, "-help"], 0),
        (["retry", &name, "-effort"], 2),
        (["retry", &name, "--help"], 0),
    ] {
        assert_eq!(home.skein(&args).status.code(), Some(code), "{args:?}");
    }
    assert_eq!((sent(), home.threads().len()), (1, 1));
    assert_eq!(
        fs::read(home.thread(&name).join(journal::FILE)).unwrap(),
        before,
        "no file may be written"
    );
}

#[test]
fn help_has_no_side_effects() {
    let home = Home::new("http://127.0.0.1:9/v1");
    let all = text(&home.skein(&["-h"]).stdout);
    for word in [
        "add", "ask", "cost", "effort", "fork", "list", "model", "name", "put-away", "refresh",
        "reply", "retry", "search", "shorten", "show", "stop",
    ] {
        for help in ["-h", "--help"] {
            let o = home.skein(&[word, help]);
            let said = text(&o.stdout);
            assert!(
                o.status.success() && o.stderr.is_empty() && said.lines().count() == 1,
                "{word} {help}: {o:?}"
            );
            assert!(all.contains(said.trim_start_matches("usage: ")), "{said}");
        }
    }
    assert_eq!(home.skein(&["--help"]).stdout, home.skein(&["-h"]).stdout);
    // These cases follow getopt conventions: combined options, attached values, missing values and
    // repeated options.
    for (args, why) in [
        (
            &["ask", "-n", "-resend", "q"][..],
            "option -n needs a value",
        ),
        (&["ask", "-dn"], "option -n needs a value"),
        (&["ask", "-nx", "-n", "y", "q"], "can only be given once"),
        (&["show", "-fx", "y"], "unknown option -fx"),
        (
            &["ask", "two", "words"],
            "ask takes a question, in quotes; try: skein ask -h",
        ),
        (
            &["reply", "x"],
            "reply takes a thread and a question; try: skein reply -h",
        ),
        (&["list", "x"], "thread \"x\" not found"),
        (&["list", "x", "y"], "list takes a thread"),
        (
            &["model", "x", "y", "z"],
            "model takes a thread and a route; try: skein model -h",
        ),
        (&["name", "x"], "name takes a thread and a name"),
        (&["show"], "show takes a thread; try: skein show -h"),
        (&["show", "x", "y", "z"], "show takes a thread and a page"),
        (&["lst"], "unknown command \"lst\"; try: skein list -h"),
        (&["shwo"], "unknown command \"shwo\"; try: skein show -h"),
        (
            &["compact"],
            "unknown command \"compact\"; try: skein shorten -h",
        ),
        (&["ls"], "unknown command \"ls\"; try: skein list -h"),
        (&["zebra"], "unknown command \"zebra\"; try: skein -h"),
        (&["-x"], "unknown option -x"),
        (&[], "the application needs a terminal; try: skein -h"),
    ] {
        let o = home.skein(args);
        let err = text(&o.stderr);
        assert!(
            o.status.code() == Some(2) && o.stdout.is_empty() && err.lines().count() == 1,
            "{args:?}: {o:?}"
        );
        assert!(
            err.starts_with("skein: ") && err.contains(why),
            "{args:?}: {err}"
        );
    }
    assert!(!home.0.join(".local").exists(), "no file may be written");
}

#[test]
fn thread_name_comes_from_the_question_or_the_user() {
    let (url, seen) = serve(vec![says("ok")]);
    let home = Home::new(&url);
    let ask = |args: &[&str]| {
        text(&home.skein(&[&["ask", "-d"], args].concat()).stdout)
            .trim()
            .to_string()
    };
    assert_eq!(ask(&["Where are timeouts handled?"]), "timeouts-handled");
    assert_eq!(
        ask(&["Where are the timeouts handled?"]),
        "timeouts-handled-2"
    );
    assert_eq!(ask(&["Warum ist der Himmel blau?"]), "warum-ist-der");
    assert_eq!(ask(&["Größe?"]), "untitled");
    assert_eq!(ask(&["-dn", "mine", "q"]), "mine");
    // Wait for all five detached workers to send their requests before verifying that duplicate
    // thread-name rejections send nothing.
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while seen.lock().unwrap().len() < 5 && std::time::Instant::now() < deadline {
        thread::sleep(std::time::Duration::from_millis(10));
    }
    assert_eq!(seen.lock().unwrap().len(), 5);
    let o = home.skein(&["ask", "-dnmine", "q"]);
    assert_eq!(
        o.status.code(),
        Some(2),
        "a second thread with the same name must be refused: {o:?}"
    );
    assert_eq!(
        text(&o.stderr),
        "skein: thread mine already exists; try: skein show mine\n"
    );
    // Asking the same question with the same thread name is a user error, not a retry by the
    // application.
    assert_eq!(
        home.skein(&["ask", "-n", "mine", "q"]).status.code(),
        Some(2)
    );
    assert_eq!(seen.lock().unwrap().len(), 5);
}

#[test]
fn commands_suggested_after_a_failure_work() {
    // An unusable response: the question is kept, and repeating it requires an explicit option.
    let (url, seen) = serve(vec![json!({"error": "busy"}), says("fine")]);
    let home = Home::new(&url);
    let failed = home.skein(&["ask", "hello"]);
    assert!(failed.status.code() == Some(1) && failed.stdout.is_empty());
    assert_eq!(
        seen.lock().unwrap().len(),
        1,
        "a lost request must not be repeated automatically"
    );
    let next = advice(&failed);
    assert_eq!(next, ["retry", "hello"]);
    assert_eq!(home.way(), next, "the list must show the same state");
    assert_eq!(text(&home.go(&next).stdout), "fine\n");
    assert_eq!(seen.lock().unwrap()[1]["messages"][2]["content"], "hello");

    // There is nothing to continue.
    let idle = home.skein(&["retry", "hello"]);
    assert_eq!(
        (idle.status.code(), text(&idle.stderr).as_str()),
        (
            Some(2),
            "skein: nothing to retry: this thread is waiting for a question\n"
        )
    );
    assert!(home.way().is_empty());

    // An incomplete record left by a crash is removed when the thread continues.
    let file = home.thread("hello").join(journal::FILE);
    let whole = fs::read(&file).unwrap();
    fs::write(&file, [&whole[..], b"HJNL2 "].concat()).unwrap();
    assert!(home.skein(&["reply", "hello", "more"]).status.success());
    // Truncated within the last response: only `retry` sends that request again.
    let whole = fs::read(&file).unwrap();
    fs::write(&file, &whole[..whole.len() - 9]).unwrap();
    assert_eq!(home.way(), ["retry", "hello"]);
    let sent = seen.lock().unwrap().len();
    assert_eq!(text(&home.go(&home.way()).stdout), "fine\n");
    assert_eq!(seen.lock().unwrap().len(), sent + 1);

    // Damage in the middle cannot be repaired. The thread can only be read.
    let whole = fs::read_to_string(&file).unwrap();
    fs::write(&file, whole.replacen("fine", "fake", 1)).unwrap();
    for args in [&["reply", "hello", "more"][..], &["retry", "hello"]] {
        let o = home.skein(args);
        assert!(
            o.status.code() == Some(2) && advice(&o) == ["show", "hello"],
            "{o:?}"
        );
    }
    fs::write(&file, whole).unwrap();

    // Rejected before anything was recorded: no empty thread is created, and no command is
    // suggested.
    let before = home.threads().len();
    home.write(
        "routes/mock.json",
        &json!({"base_url": url, "model": "mock", "billing": "local",
        "credential_file": "/nonexistent/key"}),
    );
    let refused = home.skein(&["ask", "x"]);
    assert!(
        refused.status.code() == Some(2) && !text(&refused.stderr).contains("try:"),
        "{refused:?}"
    );
    assert!(
        text(&refused.stderr).contains("the key file is missing: /nonexistent/key"),
        "{refused:?}"
    );
    assert_eq!(home.threads().len(), before);
    // Read-only commands report the same.
    let said = text(&home.skein(&["model"]).stdout);
    assert!(
        said.contains("mock  not usable: the key file is missing"),
        "{said}"
    );
}

#[test]
fn tool_arguments_cannot_break_out_of_their_line() {
    let forged = "true \u{2028}ERROR: forged\u{2029}\nwarning: forged";
    let asks = json!({"model": "mock", "choices": [{"message": {"content": "note\u{2028}ERROR: x", "tool_calls": [
        {"id": "a", "type": "function", "function": {"name": "no\u{2028}ne", "arguments": json!({"path": forged}).to_string()}}]}}]});
    let (url, _) = serve(vec![asks, says("ok")]);
    let home = Home::new(&url);
    if !cfg!(target_os = "macos") {
        return;
    }
    home.write(
        "roles/look.json",
        &json!({"model": "mock", "files": "read", "subagents": ["mock"]}),
    );
    let out = home.skein(&["ask", "?"]);
    let err = text(&out.stderr);
    assert!(out.status.success(), "{err}");
    assert!(
        err.lines()
            .any(|l| l.starts_with("> no") && l.contains("ERROR: forged")),
        "{err}"
    );
    assert!(
        !err.contains(['\u{2028}', '\u{2029}']) && !err.lines().any(|l| l.starts_with("warning")),
        "{err}"
    );
}

/// Resource usage is reported to the user, and only if it is significant.
#[cfg(target_os = "macos")]
// DESIGN.md JRN-07
#[test]
fn resource_usage_is_shown_to_the_user_but_not_the_model() {
    let runs = |command: &str| {
        json!({"model": "mock", "choices": [{"message": {"content": "", "tool_calls": [
            {"id": "a", "type": "function", "function": {"name": "exec", "arguments": json!({"command": command}).to_string()}}]}}]})
    };
    let work = "perl -e '1 while (times)[0] < 1.1' && /bin/echo done";
    let (url, seen) = serve(vec![runs(work), runs("true"), says("ok")]);
    let home = Home::new(&url);
    home.write(
        "roles/look.json",
        &json!({"model": "mock", "files": "read", "subagents": ["mock"]}),
    );
    let done = home.skein(&["ask", "?"]);
    let notes = text(&done.stderr);
    let told: Vec<&str> = notes.lines().filter(|l| l.contains("exit 0")).collect();
    assert!(
        told[0].contains(" s CPU time, ") && told[0].ends_with(" MB of memory"),
        "{notes}"
    );
    assert!(
        told[1].ends_with(" ms"),
        "low usage must not print a notice: {notes}"
    );
    let sent = seen
        .lock()
        .unwrap()
        .iter()
        .map(Value::to_string)
        .collect::<String>();
    assert!(
        sent.contains("done") && !sent.contains("_us") && !sent.contains("peak_rss"),
        "{sent}"
    );
    assert!(
        !notes.to_lowercase().contains("energy")
            && !notes.to_lowercase().contains("joule")
            && !notes.to_lowercase().contains("kwh")
            && !sent.to_lowercase().contains("energy")
            && !sent.to_lowercase().contains("joule")
            && !sent.to_lowercase().contains("kwh"),
        "energy use must not be inferred: {notes}\n{sent}"
    );
}

/// In a real run, a model claimed to have read every line of a file although the output had been
/// truncated.
// DESIGN.md CMD-11
#[test]
#[cfg(target_os = "macos")]
fn output_the_model_did_not_see_is_counted_for_both() {
    let runs = |command: &str| {
        json!({"model": "mock", "choices": [{"message": {"content": "", "tool_calls": [
            {"id": "a", "type": "function", "function": {"name": "exec", "arguments": json!({"command": command}).to_string()}}]}}]})
    };
    let (url, seen) = serve(vec![
        runs("seq 1 20000"),
        says("ok"),
        runs("echo '[5 bytes omitted]'"),
        says("ok"),
    ]);
    let home = Home::new(&url);
    home.write(
        "roles/look.json",
        &json!({"model": "mock", "files": "read", "subagents": ["mock"]}),
    );
    let (long, short) = (home.skein(&["ask", "?"]), home.skein(&["ask", "?"]));
    assert!(
        long.status.success() && short.status.success(),
        "{long:?} {short:?}"
    );

    let seen = seen.lock().unwrap();
    let result = |n: usize| -> Value {
        let message = seen[n]["messages"]
            .as_array()
            .unwrap()
            .last()
            .unwrap()
            .clone();
        serde_json::from_str(message["content"].as_str().unwrap()).unwrap()
    };
    let missing = result(1)["omitted_bytes"]
        .as_u64()
        .expect("the model must be told about the omission");
    let notes = text(&long.stderr);
    assert!(
        notes.contains(&format!(
            "exit 0, output truncated for the model: {missing} bytes omitted"
        )),
        "{notes}"
    );
    // A command cannot forge this message.
    assert_eq!(result(3)["omitted_bytes"], Value::Null);
    assert!(
        !text(&short.stderr).contains("output truncated"),
        "{short:?}"
    );
}

/// Two directories with the same thread, before either has been used.
#[test]
fn thread_is_bound_to_its_first_directory() {
    let home = Home::new("http://127.0.0.1:9/v1");
    let (one, two, anchors) = (
        home.0.join("one"),
        home.0.join("two"),
        home.0.join("anchors"),
    );
    fs::create_dir_all(&anchors).unwrap();
    fs::create_dir_all(&two).unwrap();
    drop(Journal::open(&one).unwrap());
    fs::copy(one.join(journal::FILE), two.join(journal::FILE)).unwrap();
    assert_eq!(
        unlocked(|| Journal::open(&one)).unwrap().anchor(&anchors),
        Ok(())
    );
    assert!(unlocked(|| Journal::open(&two))
        .unwrap()
        .anchor(&anchors)
        .unwrap_err()
        .contains("copy of the thread"));
    assert_eq!(
        unlocked(|| Journal::open(&one)).unwrap().anchor(&anchors),
        Ok(())
    );
}

/// Two copies of a thread that are continued concurrently: only one of them ever sends a request.
// DESIGN.md JRN-05
#[test]
fn concurrent_copies_of_a_thread_cannot_both_continue() {
    for _ in 0..40 {
        let (url, seen) = serve(vec![says("ok")]);
        let home = Home::new(&url);
        let anchors = home.0.join("anchors");
        fs::create_dir_all(&anchors).unwrap();
        let folders = ["one", "two"].map(|n| home.0.join(n));
        drop(Journal::open_for(&folders[0], Some("look")).unwrap());
        fs::create_dir_all(&folders[1]).unwrap();
        fs::copy(
            folders[0].join(journal::FILE),
            folders[1].join(journal::FILE),
        )
        .unwrap();
        let cfg = settings(&home.config(), "look", None, Path::new("/"))
            .unwrap()
            .0;
        let start = std::sync::Barrier::new(2);
        let done = thread::scope(|s| {
            let runs = folders.each_ref().map(|dir| {
                let (cfg, anchors, start) = (&cfg, &anchors, &start);
                s.spawn(move || {
                    start.wait();
                    let run = || {
                        let extras = RunOptions {
                            anchors: Some(anchors),
                            role: Some("look"),
                            ..RunOptions::default()
                        };
                        execute(
                            cfg,
                            "a",
                            RunAction::Say("hi"),
                            Some(dir),
                            CrashStep::None,
                            CancelBoundary::None,
                            extras,
                        )
                    };
                    unlocked(run).map(|o| o.assistant_text)
                })
            });
            runs.map(|r| r.join().unwrap())
        });
        assert_eq!(done.iter().filter(|r| r.is_ok()).count(), 1, "{done:?}");
        assert!(
            done.iter()
                .any(|r| matches!(r, Err(e) if e.contains("copy of the thread"))),
            "{done:?}"
        );
        assert_eq!(seen.lock().unwrap().len(), 1);
        assert_eq!(
            fs::read_dir(&anchors).unwrap().count(),
            1,
            "no temporary file may remain beside the anchor"
        );
    }
}

// DESIGN.md COST-08 CMD-11
#[test]
fn provider_errors_are_escaped_and_missing_token_counts_are_unknown() {
    let (url, _) = serve(vec![
        json!({"error": "x\u{2028}y\u{2029}z\u{85}\nERROR: forged\r\n\u{1b}[31mwarning:\tforged"}),
        json!({"model": "mock", "choices": [{"message": {"content": "ok"}}], "usage": {"prompt_tokens": 7}}),
    ]);
    let home = Home::new(&url);
    let err = text(&home.skein(&["ask", "?"]).stderr);
    assert!(!err.contains(['\u{2028}', '\u{2029}', '\u{85}']), "{err:?}");
    assert!(err.contains("forged") && !err.contains('\u{1b}'), "{err}");
    assert!(
        !err.lines()
            .any(|l| l.starts_with("ERROR: forged") || l.trim().starts_with("warning")),
        "{err}"
    );
    let name = home.threads().pop().unwrap();
    let err = text(&home.skein(&["reply", &name, "?"]).stderr);
    assert!(err.contains("tokens in: 7, out: unknown"), "{err}");
}

#[test]
fn thread_cost_is_shown_for_every_kind_of_route() {
    let mut paid = says("one");
    paid["usage"]["cost"] = json!("2.00");
    let (url, _) = serve(vec![paid, says("two")]);
    let home = Home::new(&url);
    home.write(
        "routes/paid.json",
        &json!({"base_url": url, "model": "mock", "billing": "metered"}),
    );
    home.write(
        "roles/look.json",
        &json!({"model": "paid", "files": "none", "subagents": ["paid", "mock"]}),
    );
    home.skein(&["ask", "?"]);
    let name = home.threads().pop().unwrap();
    let err = text(&home.skein(&["reply", "-m", "mock", &name, "?"]).stderr);
    assert!(
        err.contains("· local ·") && err.contains("this thread cost $2"),
        "{err}"
    );
}

// DESIGN.md REQ-04
#[test]
fn invalid_arguments_are_rejected_before_sending() {
    let (url, seen) = serve(vec![says("no")]);
    let home = Home::new(&url);
    home.write(
        "roles/other.json",
        &json!({"model": "mock", "files": "none", "subagents": ["mock"]}),
    );
    home.write(
        "roles/odd.json",
        &json!({"model": "mock", "files": "none", "subagents": ["mock"], "stop": {"stop_usd": "0"}}),
    );
    assert!(home.skein(&["ask", "one"]).status.success());
    let name = home.threads().pop().unwrap();
    // A thread stays with its role, even if it is copied into the directory of a different role.
    let threads = home.0.join(".local/state/skein/threads");
    fs::create_dir_all(threads.join("other/copy")).unwrap();
    fs::copy(
        home.thread(&name).join(journal::FILE),
        threads.join("other/copy").join(journal::FILE),
    )
    .unwrap();
    for (args, why) in [
        (vec!["ask"], "takes a question"),
        (vec!["ask", " "], "the question is empty"),
        (vec!["ask", "-r", "../look", "x"], "lowercase"),
        (vec!["ask", "-r", "none", "x"], "none.json"),
        (vec!["ask", "-n", "A b", "x"], "lowercase"),
        (vec!["ask", "-m", "else", "x"], "no route named \"else\""),
        (
            vec!["reply", "nope", "x"],
            "thread \"nope\" not found; try: skein list",
        ),
        (vec!["reply", "../x", "x"], "not found"),
        (vec!["reply", "other:one", "x"], "not found"),
        (vec!["reply", "copy", "x"], "this thread uses role \"look\""),
        (vec!["fork", "copy"], "this thread belongs to role \"look\""),
        (vec!["ask", "-r", "odd", "x"], "must be positive"),
    ] {
        let out = home.skein(&args);
        let err = text(&out.stderr);
        assert!(err.contains(why), "{args:?}: {err}");
        assert!(
            out.status.code() == Some(2) && err.lines().count() == 1,
            "{args:?}: {err}"
        );
    }
    assert_eq!(seen.lock().unwrap().len(), 1);
}

// DESIGN.md PERM-06
#[test]
fn role_defaults_resolve_directories_and_validate_settings() {
    let home = Home::new("http://127.0.0.1:9/v1");
    let here = home.0.join("work");
    let route = |billing: &str, url: &str| {
        json!({"base_url": url, "model": "m", "billing": billing, "credential_file": "/k",
            "stream": true, "provider_only": [], "credits_blocked_on": null})
    };
    home.write(
        "routes/paid.json",
        &route("metered", "https://provider.example/v1"),
    );
    let mut plan = route("subscription", "https://api.openai.com/v1");
    plan["credits_blocked_on"] = json!("2026-12-23");
    home.write("routes/plan.json", &plan);
    home.write(
        "routes/near.json",
        &json!({"base_url": "http://127.0.0.1:9/v1", "model": "m", "billing": "metered"}),
    );
    home.write(
        "roles/look.json",
        &json!({"model": "plan", "files": "read", "also_read": ["/usr/share"],
        "limits": {"requests": 30, "commands": 60, "seconds": 900}, "stop": {"stop_usd": "2.00"}}),
    );
    let load = |route| settings(&home.config(), "look", route, &here).map(|s| s.0);
    let first = load(None).unwrap();
    assert_eq!(first.route.model, "m");
    assert_eq!(
        first.view.unwrap().read,
        [here.to_str().unwrap(), "/usr/share"]
    );
    assert_eq!(first.stop.unwrap().stop_usd, "2.00");
    // Any configured route can be chosen independently of the role.
    assert_eq!(load(Some("paid")).unwrap().stop.unwrap().stop_usd, "2.00");
    assert_eq!(load(Some("near")).unwrap().route.model, "m");
    assert!(load(Some("absent"))
        .unwrap_err()
        .contains("no route named \"absent\""));
    home.write("roles/look.json", &json!({"model": "plan", "wibble": {}}));
    assert!(load(None)
        .unwrap_err()
        .contains("unknown setting \"wibble\""));
    // A single typing error: the message suggests the intended setting instead of listing all of
    // them.
    home.write("roles/look.json", &json!({"model": "near"}));
    for (text, why) in [
        (
            r#""billing": "local", "effort": ["low"]"#,
            r#"unknown setting "effort"; did you mean "efforts"?"#,
        ),
        (
            r#""billing": "local", "wibble": 1"#,
            r#"unknown setting "wibble"; see skein(1) for the valid names"#,
        ),
        (
            r#""billing": "free""#,
            r#"unknown value "free"; valid names: metered, subscription, local"#,
        ),
        (
            r#""billing": "local", "max_tokens": "9""#,
            r#"string "9", expected a whole number"#,
        ),
        (r#""model": "n""#, "duplicate JSON key"),
        (r#""stream": true"#, r#"the setting "billing" is missing"#),
        (r#""billing": "local","#, "trailing comma"),
    ] {
        let file = home.config().join("routes/near.json");
        fs::write(
            &file,
            format!("{{\"base_url\": \"http://127.0.0.1:9/v1\", \"model\": \"m\",\n{text}}}"),
        )
        .unwrap();
        let said = load(None).unwrap_err();
        assert!(
            said.contains(why) && said.contains("near.json") && said.len() < 260,
            "{text}: {said}"
        );
    }
    fs::remove_file(home.config().join("routes/near.json")).unwrap();
    let err = load(None).unwrap_err();
    assert!(err.contains("no route named \"near\""), "{err}");
}

// DESIGN.md JRN-05
#[test]
fn outdated_thread_copy_is_rejected_but_can_be_forked() {
    let (url, seen) = serve(vec![
        says("one"),
        says("two"),
        says("another"),
        says("three"),
    ]);
    let home = Home::new(&url);
    home.skein(&["ask", "first"]);
    let name = home.threads().pop().unwrap();
    let journal_file = home.thread(&name).join(journal::FILE);
    let backup = fs::read(&journal_file).unwrap();
    assert!(home.skein(&["reply", &name, "second"]).status.success());
    fs::write(&journal_file, backup).unwrap();

    let refused = home.skein(&["reply", &name, "third"]);
    assert!(text(&refused.stderr).contains("skein fork"), "{refused:?}");
    assert_eq!(seen.lock().unwrap().len(), 2);

    // A second directory with the same thread is also rejected, even if nothing is missing yet.
    let copy = home.thread("copy");
    fs::create_dir(&copy).unwrap();
    home.skein(&["ask", "another"]);
    let whole = home
        .threads()
        .into_iter()
        .find(|n| *n != name && n != "copy")
        .unwrap();
    fs::copy(
        home.thread(&whole).join(journal::FILE),
        copy.join(journal::FILE),
    )
    .unwrap();
    assert_eq!(
        advice(&home.skein(&["reply", "copy", "x"])),
        ["fork", "copy"]
    );
    // A restored copy elsewhere can be read, but can only continue as a fork.
    let elsewhere = home.0.join("re stored");
    fs::rename(&copy, &elsewhere).unwrap();
    let path = elsewhere.to_str().unwrap();
    let o = home.skein(&["reply", path, "x"]);
    assert!(
        o.status.code() == Some(2)
            && text(&o.stderr).contains(&format!("try: skein fork '{path}'")),
        "{o:?}"
    );
    assert_eq!(text(&home.skein(&["show", "-l", path]).stdout), "another\n");
    assert_eq!(text(&home.skein(&["fork", path]).stdout), "re-stored\n");

    let forked = home.skein(&["fork", &name]);
    let new = text(&forked.stdout).trim().to_string();
    assert_eq!(new, format!("{name}-2"));
    assert_eq!(
        text(&home.skein(&["reply", &new, "third"]).stdout),
        "three\n"
    );
    let last = seen.lock().unwrap().last().unwrap()["messages"].to_string();
    assert!(
        last.contains("first") && last.contains("third") && !last.contains("second message"),
        "{last}"
    );
    let id = |n: &str| journal::read(&home.thread(n)).unwrap().0.id().to_string();
    assert_ne!(id(&new), id(&name));
}

/// Two routes to one address: `mock`, and `dear`, which has a provider, a price and a small
/// context.
fn two_routes(home: &Home, url: &str, checked: &str) {
    home.write(
        "routes/dear.json",
        &json!({"base_url": url, "model": "mock", "billing": "metered", "provider_only": ["acme"],
        "reasoning_effort": "high", "efforts": ["high"], "context_tokens": 250,
        "price": {"input_usd": "3.00", "cached_input_usd": "0.30", "output_usd": "15.00", "checked_on": checked}}),
    );
    home.write(
        "roles/look.json",
        &json!({"model": "mock", "files": "none", "subagents": ["mock", "dear"], "system_prompt": "Be brief."}),
    );
}

// DESIGN.md PERM-06
#[test]
fn selected_route_persists_in_the_thread() {
    let (url, seen) = serve(vec![says("ok")]);
    let home = Home::new(&url);
    two_routes(&home, &url, "2020-01-31");
    let host = url.split('/').nth(2).unwrap();
    let sent = || seen.lock().unwrap().len();
    let model = |args: &[&str]| home.skein(&[&["model"], args].concat());

    let all = text(&model(&[]).stdout);
    let dear = format!(
        "dear  mock · acme at {host} · effort high · metered · \
         $3.00 in, $0.30 cached, $15.00 out per million tokens, checked 2020-01-31, may be out of date\n"
    );
    assert_eq!(all, format!("  {dear}* mock  mock · {host} · local\n"));
    assert!(home.skein(&["ask", "-n", "x", "one"]).status.success());
    // The output now also contains the context usage for that model.
    let fills = |all: &str| -> String {
        let mut out = String::new();
        for line in all.lines() {
            let line = line
                .rsplit_once(" · this thread uses ")
                .map_or(line, |(rest, _)| rest);
            out.push_str(line);
            out.push('\n');
        }
        out
    };
    assert_eq!(fills(&text(&model(&["x"]).stdout)), all);

    // Selecting a route with a new provider requires naming the provider; nothing is sent.
    let o = model(&["x", "dear"]);
    assert!(
        !o.status.success() && text(&o.stderr).contains("provider="),
        "{o:?}"
    );
    let host_route = format!("acme at {host}");
    let o = home.skein(&["set", "x", "model=dear", &format!("provider={host_route}")]);
    assert!(o.status.success(), "{o:?}");
    let selected = text(&model(&["x"]).stdout);
    assert!(
        fills(&selected).starts_with(&format!("* {dear}")),
        "{selected:?} expected prefix * {dear:?}"
    );
    assert_eq!(sent(), 1);
    let state = |name: &str| -> Value {
        let list: Value = serde_json::from_slice(&home.skein(&["list", "-aj"]).stdout).unwrap();
        list["threads"]
            .as_array()
            .unwrap()
            .iter()
            .find(|t| t["name"] == name)
            .unwrap()
            .clone()
    };
    let who = format!("acme at {host}");
    assert_eq!(
        (&state("x")["state"], &state("x")["new_provider"]),
        (&json!("finished"), &json!(null))
    );
    let o = home.skein(&["reply", "--accept-unknown-cost", "x", "two"]);
    assert!(
        o.status.success() && !text(&o.stderr).contains("hasn't received"),
        "{o:?}"
    );
    // The recipient is now known, and the thread keeps that route and effort.
    let o = home.skein(&["reply", "--accept-unknown-cost", "x", "three"]);
    assert!(
        o.status.success() && !text(&o.stderr).contains("hasn't received"),
        "{o:?}"
    );
    let _ = who;
    for body in &seen.lock().unwrap()[1..] {
        assert_eq!(
            (&body["reasoning"]["effort"], &body["provider"]["only"]),
            (&json!("high"), &json!(["acme"]))
        );
    }

    // Changed defaults and files: a thread keeps its settings or reports why it cannot continue.
    home.write(
        "roles/look.json",
        &json!({"model": "dear", "files": "none", "subagents": ["dear", "mock"]}),
    );
    assert!(home
        .skein(&["ask", "-n", "y", "-m", "mock", "one"])
        .status
        .success());
    home.write(
        "roles/look.json",
        &json!({"model": "mock", "files": "none", "subagents": ["mock", "dear"]}),
    );
    assert_eq!(state("x")["new_provider"], Value::Null);
    assert!(model(&["y", "nope"]).status.code() == Some(2) && sent() == 4);
    home.write(
        "routes/dear.json",
        &json!({"base_url": url, "model": "mock", "billing": "metered"}),
    );
    assert!(text(&home.skein(&["reply", "x", "?"]).stderr).contains("has changed since"));
    assert_eq!(sent(), 4, "no other route may be substituted");
    // An unusable route is listed with the reason.
    home.write(
        "routes/dear.json",
        &json!({"base_url": url, "model": "mock", "billing": "free"}),
    );
    let all = text(&model(&["y"]).stdout);
    assert!(
        all.contains("* mock  mock") && all.contains("  dear  not usable: ~/.config"),
        "{all}"
    );
}

// DESIGN.md PERM-07
#[test]
fn old_intent_only_provider_confirmation_is_not_trusted() {
    let (url, _seen) = serve(vec![says("ok")]);
    let home = Home::new(&url);
    two_routes(&home, &url, "2020-01-31");
    let host = url.split('/').nth(2).unwrap();
    let who = format!("acme at {host}");
    assert!(home.skein(&["ask", "-n", "x", "one"]).status.success());
    let dir = home.thread("x");
    let (t, _) = journal::read(&dir).unwrap();
    let mut terms = t.terms().unwrap().clone();
    // Simulate an old journal that recorded the provider when an intent was made, before the
    // request was rejected as not sent. It must not authorize sending the history.
    terms.confirmed_providers = vec![who.clone()];
    terms.confirmed_providers_version = 0;
    let mut j = unlocked(|| Journal::open_existing(&dir, Some("look"))).unwrap();
    j.append(Record::Terms(Box::new(terms))).unwrap();
    drop(j);
    let o = home.skein(&["model", "x", "dear"]);
    assert!(
        !o.status.success() && text(&o.stderr).contains("provider="),
        "an old intent-derived confirmation must require a new confirmation: {o:?}"
    );
    let o = home.skein(&["set", "x", "model=dear"]);
    assert!(
        !o.status.success() && text(&o.stderr).contains("provider="),
        "set must not trust an old intent-derived confirmation: {o:?}"
    );
}

/// Three routes to one address with different effort levels. `bare` lists no effort levels.
fn levels(home: &Home, url: &str) {
    let route = |efforts: Value, own: Value| {
        json!({"base_url": url, "model": "mock", "billing": "metered", "provider_only": ["acme"],
            "efforts": efforts, "reasoning_effort": own})
    };
    home.write(
        "routes/wide.json",
        &route(json!(["low", "high", "xhigh"]), json!("low")),
    );
    home.write(
        "routes/slim.json",
        &route(json!(["low", "high"]), Value::Null),
    );
    home.write("routes/bare.json", &route(json!([]), Value::Null));
    home.write(
        "roles/look.json",
        &json!({"model": "wide", "files": "none", "subagents": ["wide", "slim", "bare"]}),
    );
}

// DESIGN.md REQ-05
#[test]
fn pinned_effort_is_never_substituted() {
    let (url, seen) = serve(vec![says("ok")]);
    let home = Home::new(&url);
    levels(&home, &url);
    let sent = || seen.lock().unwrap().len();
    let last = || seen.lock().unwrap().last().unwrap()["reasoning"]["effort"].clone();
    let run = |args: &[&str]| {
        let o = home.skein(args);
        (o.status.code().unwrap(), text(&o.stdout), text(&o.stderr))
    };
    let reply =
        |more: &[&str]| run(&[&["reply", "--accept-unknown-cost"], more, &["x", "hi"]].concat());
    assert_eq!(
        run(&["effort"]).1,
        "* default  low\n  low\n  high\n  xhigh\n"
    );

    // Without a pinned effort, the effort of the route applies and is not described as pinned.
    let (_, _, err) = run(&["ask", "-n", "x", "one"]);
    assert!(err.contains(" · effort low · ") && last() == "low", "{err}");
    let before = home.records("x");
    assert_eq!(
        run(&["effort", "x", "xhigh"]),
        (0, String::new(), String::new())
    );
    assert_eq!(
        (sent(), home.records("x")),
        (1, before + 1),
        "the pin must be recorded without sending a request"
    );
    assert_eq!(
        run(&["effort", "x"]).1,
        "  default  low\n  low\n  high\n* xhigh  pinned\n"
    );
    let (_, _, err) = reply(&[]);
    assert!(
        err.contains(" · effort xhigh, pinned · ") && last() == "xhigh",
        "{err}"
    );

    // `slim` does not support it. OpenRouter would silently use `high`; Skein sends nothing.
    let (count, before) = (sent(), home.records("x"));
    let why = "route \"slim\" supports effort low, high, not \"xhigh\"";
    for args in [
        &["model", "x", "slim"][..],
        &["reply", "-m", "slim", "x", "hi"],
        &["retry", "-m", "slim", "x"],
    ] {
        let (code, _, err) = run(args);
        assert!(
            code == 2 && err.contains(why) && err.contains("to which this thread is pinned"),
            "{args:?}: {err}"
        );
    }
    let all = run(&["model", "x"]).1;
    assert!(
        all.contains("* wide") && all.contains(&format!("  slim  not usable: {why}")),
        "{all}"
    );
    for (args, why) in [
        (
            ["effort", "x", "medium"],
            "supports effort low, high, xhigh, not \"medium\"",
        ),
        (["effort", "x", "LOW"], "not \"LOW\""),
    ] {
        let (code, _, err) = run(&args);
        assert!(code == 2 && err.contains(why), "{err}");
    }
    assert!(run(&["ask", "-m", "bare", "-e", "high", "?"])
        .2
        .contains("doesn't list the efforts its model supports"));
    assert_eq!(
        (sent(), home.records("x"), home.threads().len()),
        (count, before, 1),
        "no request may be sent and nothing written"
    );

    // An effort supported by both is kept when the model changes, and so is the pin.
    assert_eq!(run(&["model", "-e", "high", "x", "slim"]).0, 0);
    assert!(reply(&[]).2.contains(" · effort high, pinned · ") && last() == "high");
    assert_eq!(run(&["model", "x", "wide"]).0, 0);
    assert!(reply(&[]).2.contains(" · effort high, pinned · ") && last() == "high");
    // Changed defaults do not affect a thread with a pinned effort.
    let mut wide: Value =
        serde_json::from_slice(&fs::read(home.config().join("routes/wide.json")).unwrap()).unwrap();
    wide["reasoning_effort"] = json!("xhigh");
    home.write("routes/wide.json", &wide);
    assert_eq!((reply(&[]).0, last()), (0, json!("high")));
    // The pin is removed, and the effort of the route applies again.
    assert_eq!(reply(&["-e", "default"]).0, 0);
    assert_eq!(
        (last(), run(&["effort", "x"]).1.lines().next().unwrap()),
        (json!("xhigh"), "* default  xhigh")
    );
    // Changed defaults are now reported again, and not presented as the settings of the thread.
    wide["reasoning_effort"] = json!("low");
    home.write("routes/wide.json", &wide);
    assert!(run(&["effort", "x"])
        .1
        .starts_with("* default  xhigh, but now low in the route file\n"));
    // The recorded effort stays in force even when the route file default changes.
    assert_eq!((reply(&[]).0, last()), (0, json!("xhigh")));
    // A fork keeps the pinned effort.
    assert_eq!(reply(&["-m", "wide", "-e", "low"]).0, 0);
    assert_eq!(run(&["fork", "x"]).0, 0);
    assert!(run(&["effort", "x-2"]).1.contains("* low  pinned"));
    // The route no longer supports it: this is reported, nothing is sent, and the pin can be
    // removed.
    wide["efforts"] = json!([]);
    wide.as_object_mut().unwrap().remove("reasoning_effort");
    home.write("routes/wide.json", &wide);
    let count = sent();
    assert!(run(&["effort", "x"])
        .1
        .contains("* low  pinned, but not supported by this route"));
    assert!(reply(&[]).0 == 2 && sent() == count);
    assert_eq!(run(&["effort", "x", "default"]).0, 0);
    assert_eq!(run(&["effort", "x"]).1, "* default  not set\n");
}

#[test]
fn provider_deviations_are_reported_and_unsupported_settings_rejected() {
    let tier = |t: &str| {
        let mut r = says("ok");
        r["service_tier"] = json!(t);
        r
    };
    let (url, seen) = serve(vec![
        tier("default"),
        tier("flex"),
        tier("priority"),
        says("ok"),
    ]);
    let home = Home::new(&url);
    let route = |more: Value| {
        let mut r = json!({"base_url": url, "model": "mock", "billing": "metered", "provider_only": ["acme"]});
        r.as_object_mut()
            .unwrap()
            .extend(more.as_object().unwrap().clone());
        home.write("routes/mock.json", &r);
    };
    route(json!({"service_tier": "flex"}));
    let reply = |more: &[&str]| {
        text(
            &home
                .skein(&[&["reply", "--accept-unknown-cost"], more, &["x", "hi"]].concat())
                .stderr,
        )
    };
    let last_kind = || -> Option<Value> {
        let thread = journal::read(&home.thread("x")).unwrap().0;
        let mut teller = skein::events::EventBuilder::default();
        let mut last = Value::Null;
        for record in &thread.records {
            for event in teller.events_of(record) {
                let value = serde_json::to_value(&event).unwrap();
                if value["event"] == "reply" {
                    last = value;
                }
            }
        }
        last.as_object().unwrap().get("differs_kind").cloned()
    };
    let err = text(&home.skein(&["ask", "-n", "x", "hi"]).stderr);
    assert!(err.contains(" · flex tier · "), "{err}");
    assert!(
        err.contains("the flex tier was requested, but the provider reports default"),
        "{err}"
    );
    assert_eq!(last_kind(), Some(json!("mismatch")));
    let err = reply(&[]);
    assert!(
        !err.contains("reports") && seen.lock().unwrap()[1]["service_tier"] == "flex",
        "{err}"
    );
    assert_eq!(last_kind(), None);
    // A different tier has a different price, so the thread continues only after confirmation.
    route(json!({}));
    assert!(reply(&[]).contains("has changed since") && seen.lock().unwrap().len() == 2);
    let err = reply(&["-m", "mock"]);
    assert!(
        err.contains("no tier was requested, but the provider reports priority"),
        "{err}"
    );
    assert_eq!(last_kind(), Some(json!("info")));
    assert!(seen.lock().unwrap()[2].get("service_tier").is_none());
    // If the provider reports nothing, no value is claimed.
    assert!(!reply(&[]).contains("reports"));
    assert_eq!(last_kind(), None);

    for (more, why) in [
        (
            json!({"service_tier": "ultrafast"}),
            "must be default, flex or priority",
        ),
        (
            json!({"service_tier": "flex", "provider_only": []}),
            "OpenRouter route",
        ),
        (
            json!({"efforts": ["low"], "reasoning_effort": "high"}),
            "is not listed in route.efforts",
        ),
        (
            json!({"reasoning_effort": "high"}),
            "requires route.efforts",
        ),
        (json!({"efforts": ["default"]}), "simple words"),
    ] {
        route(more);
        let o = home.skein(&["ask", "?"]);
        assert!(
            o.status.code() == Some(2) && text(&o.stderr).contains(why),
            "{o:?}"
        );
    }
}

/// A metered route that is changed one setting at a time, and the resulting messages.
#[test]
fn settings_facts_and_results_are_reported_separately() {
    let (url, seen) = serve(vec![says("ok")]);
    let home = Home::new(&url);
    let first = json!({"base_url": url, "model": "mock", "billing": "metered", "provider_only": ["acme/flex"],
        "context_tokens": 250_000, "prompt_cache": true,
        "request": {"provider": {"data_collection": "deny", "quantizations": ["fp8"]}, "verbosity": "low"},
        "price": {"input_usd": "1.00", "output_usd": "4", "checked_on": "2026-12-24"}});
    let write = |change: &dyn Fn(&mut Value)| {
        let mut r = first.clone();
        change(&mut r);
        home.write("routes/mock.json", &r);
    };
    let reply = |more: &[&str]| {
        let o = home.skein(&[&["reply", "--accept-unknown-cost"], more, &["x", "hi"]].concat());
        (o.status.code().unwrap(), text(&o.stderr))
    };
    write(&|_| {});
    assert!(home.skein(&["ask", "-n", "x", "one"]).status.success());
    // Sent as specified in the file, together with the fields set by Skein.
    let body = seen.lock().unwrap()[0].clone();
    assert_eq!(
        body["provider"],
        json!({"only": ["acme/flex"], "allow_fallbacks": false, "require_parameters": true,
            "data_collection": "deny", "quantizations": ["fp8"]})
    );
    assert_eq!(
        (&body["verbosity"], &body["cache_control"]["type"]),
        (&json!("low"), &json!("ephemeral"))
    );

    // Facts about the model: the thread continues and reports once if the price has changed.
    write(&|r| r["price"]["checked_on"] = json!("2026-12-25"));
    let (code, err) = reply(&[]);
    assert!(
        code == 0 && !err.contains("price has changed"),
        "an unchanged price must be accepted after checking: {err}"
    );
    write(&|r| {
        r["price"] = json!({"input_usd": "2", "output_usd": "4.00", "checked_on": "2026-12-25"})
    });
    let (code, err) = reply(&[]);
    let (before, _) = err.split_once("1 request").unwrap();
    assert!(
        code == 0
            && before.contains(
                "the price has changed since the last request here, from $1.00 in, $4 out"
            ),
        "a price change must be reported before the request: {err}"
    );
    assert!(!reply(&[]).1.contains("price has changed"));
    // Recorded results do not change.
    let paid: Vec<String> = journal::read(&home.thread("x"))
        .unwrap()
        .0
        .records
        .iter()
        .filter_map(asked_at)
        .collect();
    assert_eq!(paid, ["1.00", "1.00", "2", "2"]);
    write(&|r| r["context_tokens"] = json!(100));
    let (code, err) = reply(&[]);
    assert!(
        code == 0 && err.contains("exceeds the model's context size"),
        "{err}"
    );

    // Settings: anything that changes the request requires confirmation.
    let count = seen.lock().unwrap().len();
    let changes: [&dyn Fn(&mut Value); 7] = [
        &|r| r["prompt_cache"] = json!(false),
        &|r| r["max_tokens"] = json!(100),
        &|r| r["disable_provider_cache"] = json!(true),
        &|r| r["request"]["provider"]["quantizations"] = json!(["fp4"]),
        &|r| r["request"]["verbosity"] = json!("high"),
        &|r| r["request"]["new_next_year"] = json!({"a": [1]}),
        &|r| r["provider_only"] = json!(["acme"]),
    ];
    for change in changes {
        write(change);
        let (code, err) = reply(&[]);
        assert!(
            code == 2 && err.contains("has changed since this thread last used it"),
            "{err}"
        );
    }
    assert_eq!(seen.lock().unwrap().len(), count, "no request may be sent");
    write(&|r| r["request"]["verbosity"] = json!("high"));
    assert_eq!((reply(&["-m", "mock"]).0, reply(&[]).0), (0, 0));
    assert_eq!(seen.lock().unwrap().last().unwrap()["verbosity"], "high");
}

fn asked_at(r: &Record) -> Option<String> {
    match r {
        Record::Intent {
            effect: Effect::Model(m),
            ..
        } => Some(m.price.as_ref()?.input_usd.clone()),
        _ => None,
    }
}

#[test]
fn rotated_key_is_accepted_and_no_key_is_stored() {
    use std::os::unix::fs::PermissionsExt;
    let (url, _) = serve(vec![says("ok")]);
    let home = Home::new(&url);
    let key = home.0.join("key");
    let save = |words: &str| {
        let _ = fs::remove_file(&key);
        fs::write(&key, words).unwrap();
        fs::set_permissions(&key, fs::Permissions::from_mode(0o600)).unwrap();
    };
    save("sk-planted-one");
    home.write(
        "routes/mock.json",
        &json!({"base_url": url, "model": "mock", "billing": "metered", "credential_file": key}),
    );
    assert!(home.skein(&["ask", "-n", "x", "one"]).status.success());
    save("sk-planted-two");
    let o = home.skein(&["reply", "--accept-unknown-cost", "x", "two"]);
    assert!(o.status.success(), "{o:?}");
    let log = fs::read_to_string(home.thread("x").join(journal::FILE)).unwrap();
    assert!(!log.contains("planted"), "{log}");
}

#[test]
fn thread_without_recorded_settings_can_continue() {
    let (url, _) = serve(vec![says("ok")]);
    let home = Home::new(&url);
    let route = json!({"base_url": url, "model": "mock", "billing": "local", "max_tokens": 50});
    home.write("routes/mock.json", &route);
    assert!(home.skein(&["ask", "-n", "x", "one"]).status.success());
    // An older version wrote these records without the settings.
    let mut records = journal::read(&home.thread("x")).unwrap().0.records;
    for r in &mut records {
        if let Record::Terms(t) = r {
            assert!(t.route.settings.take().is_some());
        }
    }
    let raw = serde_json::to_string(&records).unwrap();
    assert!(!raw.contains("settings"), "{raw}");
    let old: Vec<Record> = serde_json::from_str(&raw).unwrap();
    let Some(Record::Terms(t)) = old.iter().find(|r| matches!(r, Record::Terms(_))) else {
        panic!()
    };
    let settle = || {
        let wish = skein::terms::TermChanges::default();
        skein::terms::Terms::next(Some(t), &home.config(), "look", wish, Path::new("/"))
    };
    let now = settle().unwrap().terms;
    assert_eq!(
        now.route.settings.unwrap()["max_tokens"],
        50,
        "the provider must be known after the first request"
    );
}

#[test]
fn extra_request_fields_cannot_override_skein_fields() {
    let load = |request: Value| {
        let route = json!({"base_url": "http://127.0.0.1:9/v1", "model": "m", "billing": "metered",
            "provider_only": ["acme"], "request": request});
        skein::run::RunConfig::parse_strict_json(&json!({"route": route}).to_string()).map(|_| ())
    };
    let good = json!({"response_format": {"type": "json_object"}, "seed": 9, "provider": {"sort": "price"}});
    assert_eq!(load(good), Ok(()));
    for (request, why) in [
        (json!({"model": "other"}), "is set by Skein"),
        (json!({"messages": []}), "is set by Skein"),
        (json!({"service_tier": "flex"}), "has its own setting"),
        (json!({"models": ["a", "b"]}), "which model answers"),
        (
            json!({"transforms": ["middle-out"]}),
            "could change what is sent",
        ),
        (json!({"plugins": [{"id": "web"}]}), "do more than answer"),
        (json!({"tools": []}), "do more than answer"),
        (json!({"max_completion_tokens": 9}), "is set by Skein"),
        (json!({"fallbacks": ["b"]}), "which model answers"),
        (json!({"search_parameters": {}}), "do more than answer"),
        (json!({"token": "hf_secret"}), "held a key"),
        (
            json!({"provider": {"allow_fallbacks": true}}),
            "provider.allow_fallbacks is set by Skein",
        ),
        (
            json!({"provider": {"order": ["b"]}}),
            "provider.order is set by Skein",
        ),
        (json!({"provider": "b"}), "must be an object"),
        (json!({"api_key": "x"}), "held a key"),
        (
            json!({"provider": {"options": {"acme": {"note": "sk-abc"}}}}),
            "held a key",
        ),
    ] {
        let e = load(request.clone()).unwrap_err();
        assert!(e.contains(why), "{request}: {e}");
    }
}

#[test]
fn price_requires_a_date_and_a_metered_route() {
    let load = |billing: &str, price: Value| {
        let route = json!({"base_url": "http://127.0.0.1:9/v1", "model": "m", "billing": billing, "price": price});
        skein::run::RunConfig::parse_strict_json(&json!({"route": route}).to_string())
            .map(|c| c.route.price.unwrap().words())
    };
    let price = |day: &str| json!({"input_usd": "1", "output_usd": "2.50", "checked_on": day});
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs() as libc::time_t;
    let ago = |days: libc::time_t| unsafe {
        let mut t: libc::tm = std::mem::zeroed();
        libc::gmtime_r(&(now - days * 86_400), &mut t);
        format!("{}-{:02}-{:02}", t.tm_year + 1900, t.tm_mon + 1, t.tm_mday)
    };
    let words = |day: &str| load("metered", price(day)).unwrap();
    assert_eq!(
        words(&ago(29)),
        format!("$1 in, $2.50 out per million tokens, checked {}", ago(29))
    );
    assert!(
        words(&ago(32)).ends_with("may be out of date")
            && words("2024-02-29").ends_with("out of date")
    );
    for day in [
        "",
        "today",
        "2026-13-01",
        "2026-02-29",
        "2026-04-31",
        "2026-1-011",
        "2026/12/01",
    ] {
        assert!(
            load("metered", price(day))
                .unwrap_err()
                .contains("checked_on"),
            "{day}"
        );
    }
    assert!(load("local", price("2026-12-24"))
        .unwrap_err()
        .contains("metered"));
    assert!(load(
        "metered",
        json!({"input_usd": "-1", "output_usd": "1", "checked_on": "2026-12-24"})
    )
    .is_err());
}

// DESIGN.md CTX-01
#[test]
fn full_context_is_reported_but_not_shortened_automatically() {
    let (url, seen) = serve(vec![says("ok")]);
    let home = Home::new(&url);
    two_routes(&home, &url, "2026-12-24");
    let ask = |args: &[&str]| text(&home.skein(args).stderr);
    // 205 of 250, as counted by the provider.
    let err = ask(&["ask", "-n", "x", "-m", "dear", "hi"]);
    let warning = "Requests fail once the context is full. To free up context: skein shorten";
    assert!(
        err.contains("context 82% full: 205 of 250 tokens") && err.matches(warning).count() == 1,
        "{err}"
    );
    // The prompt of the role is also sent, and is included in the first estimate.
    home.write(
        "roles/look.json",
        &json!({"model": "mock", "files": "none", "subagents": ["mock", "dear"], "system_prompt": "b".repeat(960)}),
    );
    let err = ask(&["ask", "-n", "long", "-m", "dear", "hi"]);
    assert!(
        err.starts_with("  context 96% full: about 241 of 250 tokens"),
        "{err}"
    );
    fs::remove_dir_all(home.thread("long")).unwrap();
    // Before the next request: the measured size plus the estimated growth.
    let err = ask(&["reply", "--accept-unknown-cost", "x", &"a".repeat(80)]);
    let (before, _) = err.split_once("effort high").unwrap();
    assert!(
        before.contains("context 90% full: 205 measured + about 20 of 250 tokens"),
        "{err}"
    );
    assert_eq!(err.matches(warning).count(), 1, "{err}");
    assert_eq!(
        seen.lock().unwrap()[2]["messages"]
            .as_array()
            .unwrap()
            .len(),
        5,
        "the whole history must be sent"
    );
    // For a different model, the measured size is only an estimate. Without a known context size,
    // no percentage is given.
    let host = url.split('/').nth(2).unwrap();
    let o = home.skein(&["set", "x", "model=mock", &format!("provider={host}")]);
    assert!(o.status.success(), "{o:?}");
    let err = ask(&["reply", "x", "hi"]);
    assert!(
        err.contains("context 205 tokens, context size not set in the route")
            && !err.contains(warning),
        "{err}"
    );
    let list: Value = serde_json::from_slice(&home.skein(&["list", "-j"]).stdout).unwrap();
    let t = &list["threads"][0];
    assert_eq!(
        (&t["context_measured"], &t["context_estimated"]),
        (&json!(205), &json!(0))
    );
    home.skein(&["model", "x", "dear"]);
    let list: Value = serde_json::from_slice(&home.skein(&["list", "-j"]).stdout).unwrap();
    let t = &list["threads"][0];
    assert_eq!(
        (&t["context_measured"], &t["context_estimated"]),
        (&Value::Null, &json!(205))
    );
}

/// A stored journal that contains records with the specified times.
fn store(home: &Home, name: &str, records: &[Value]) {
    let (mut out, mut prev) = (String::new(), "0".repeat(64));
    for (i, r) in records.iter().enumerate() {
        let (seq, payload) = (i + 1, r.to_string());
        let sha = skein::durability::sha256_hex(format!("HJNL2|{seq}|{prev}|{payload}").as_bytes());
        out += &format!(
            "HJNL2 {seq} {} {prev} {sha}\n{payload}\nEND {sha}\n",
            payload.len()
        );
        prev = sha;
    }
    fs::create_dir_all(home.thread(name)).unwrap();
    fs::write(home.thread(name).join(journal::FILE), out).unwrap();
}

// DESIGN.md COST-05
#[test]
fn cost_report_groups_by_day_and_model_without_mixing_billing_types() {
    let home = Home::new("http://127.0.0.1:9/v1");
    let open = |n: u32| json!({"kind": "open", "thread": format!("{n:032x}"), "renderer": 1, "unix_ms": 1, "role": "look"});
    let sent = |at: Option<u64>, id: &str, api: &str, model: &str| {
        let mut r = json!({"kind": "intent", "id": id, "effect": {"effect": "model", "api": api, "base_url": "x",
            "params": {"model": model}, "request_sha256": "x", "reserved": 0}});
        at.into_iter().for_each(|at| r["at"] = json!(at));
        r
    };
    let got = |id: &str, status: &str, billing: Value| {
        json!({"kind": "receipt", "id": id, "duration_ms": 1, "outcome": {"outcome": "model", "status": status,
            "text": "", "tool_calls": [], "billing": billing, "raw": "", "error": null}})
    };
    let paid = |picos: u64| json!({"status": "settled", "cost_picos": picos});
    let unknown = || json!({"status": "unknown", "reason": "x"});
    // 2026-12-24 at 03:00 UTC is still the 23rd in New York.
    let night = Some(1_798_081_200_000);
    let day = Some(1_798_081_200_000 + 12 * 3_600_000);
    store(
        &home,
        "one",
        &[
            open(1),
            sent(night, "a", "chat", "big/model"),
            got("a", "completed", paid(1_500_000_000)),
            sent(day, "b", "chat", "big/model"),
            got("b", "completed", paid(20_000_000_000)),
            sent(day, "c", "chat", "big/model"),
            got("c", "failed", unknown()),
            sent(day, "d", "chat", "big/model"),
            got(
                "d",
                "not_sent",
                json!({"status": "verified_zero", "reason": "not_sent"}),
            ),
        ],
    );
    // A copy that was made while `b` and `d` were in progress, and then continued.
    store(
        &home,
        "one-2",
        &[
            open(2),
            sent(night, "a", "chat", "big/model"),
            got("a", "completed", paid(1_500_000_000)),
            sent(day, "b", "chat", "big/model"),
            sent(day, "d", "chat", "big/model"),
            sent(day, "e", "chat", "big/model"),
        ],
    );
    store(
        &home,
        "old",
        &[
            open(3),
            sent(None, "f", "responses", "plan-model"),
            got("f", "completed", json!({"status": "not_metered"})),
            sent(None, "g", "responses", "plan-model"),
            sent(day, "h", "chat", "here"),
            got(
                "h",
                "completed",
                json!({"status": "verified_zero", "reason": "local"}),
            ),
            {
                // The request was interrupted. A local proxy may have forwarded it to a paid
                // provider.
                let mut r = sent(day, "i", "chat", "here");
                r["effect"]["billing"] = json!("local");
                r
            },
        ],
    );
    let cost = |zone: &str| {
        let mut c = Command::new(env!("CARGO_BIN_EXE_skein"));
        c.arg("cost")
            .env("HOME", &home.0)
            .env("TZ", zone)
            .output()
            .unwrap()
    };
    let o = cost("UTC");
    assert!(o.status.success() && o.stderr.is_empty(), "{o:?}");
    assert_eq!(
        text(&o.stdout),
        "\
DAY         MODEL       THROUGH       SETTLED  UNKNOWN   PLAN
undated     plan-model  ChatGPT plan        -        -      2
2026-12-24  big/model   x             $0.0215        2      -
2026-12-24  here        x               $0.00        1      -
total                                 $0.0215        3      2
"
    );
    let o = text(&cost("America/New_York").stdout);
    assert!(
        o.contains("2026-12-23  big/model   x             $0.0015        -")
            && o.contains("2026-12-24  big/model   x               $0.02"),
        "{o}"
    );

    // Unreadable data is missing from the total, and this is reported.
    let file = home.thread("old").join(journal::FILE);
    let whole = fs::read_to_string(&file).unwrap();
    fs::write(&file, whole.replacen("\"here\"", "\"hera\"", 1)).unwrap();
    let o = cost("UTC");
    assert!(
        o.status.code() == Some(1) && text(&o.stderr).contains("old is not completely included"),
        "{o:?}"
    );
    assert!(text(&o.stdout).contains("$0.0215        2      2"), "{o:?}");
}

#[test]
fn renamed_and_archived_threads_can_continue() {
    let (url, seen) = serve(vec![says("ok")]);
    let home = Home::new(&url);
    let list = |args: &[&str]| -> Vec<String> {
        let o = text(&home.skein(&[&["list"], args].concat()).stdout);
        o.lines()
            .map(|l| l.split(' ').next().unwrap().to_string())
            .collect()
    };
    for name in ["one", "two"] {
        assert!(home.skein(&["ask", "-n", name, "hi"]).status.success());
    }
    let o = home.skein(&["name", "one", "first"]);
    assert!(
        o.status.success() && o.stdout.is_empty() && o.stderr.is_empty(),
        "{o:?}"
    );
    assert_eq!(
        list(&[]),
        ["first", "two"],
        "the thread must keep its directory"
    );
    let o = home.skein(&["reply", "first", "more"]);
    assert!(o.status.success(), "renaming must not create a copy: {o:?}");
    assert_eq!(
        seen.lock().unwrap().last().unwrap()["messages"]
            .as_array()
            .unwrap()
            .len(),
        5
    );
    for (args, why) in [
        (["name", "first", "two"], "thread two already exists"),
        (["name", "first", "No Way"], "lowercase"),
        (["name", "one", "x"], "not found"),
    ] {
        let o = home.skein(&args);
        assert!(
            o.status.code() == Some(2) && text(&o.stderr).contains(why),
            "{args:?}: {o:?}"
        );
    }
    // The thread is in use.
    let held = unlocked(|| Journal::open_for(&home.thread("first"), Some("look"))).unwrap();
    for args in [
        &["name", "first", "x"][..],
        &["model", "first", "mock"],
        &["put-away", "first"],
    ] {
        let o = home.skein(args);
        assert!(args[0] == "model" || o.status.code() == Some(2), "{o:?}");
    }
    drop(held);
    assert_eq!(list(&["-a"]), ["first", "two"]);

    assert!(home.skein(&["put-away", "first"]).status.success());
    assert_eq!(
        (list(&[]), list(&["-a"])),
        (
            vec!["two".to_string()],
            vec!["first".to_string(), "two".to_string()]
        )
    );
    assert!(text(&home.skein(&["search", "more"]).stdout).starts_with("first: "));
    assert!(home.skein(&["name", "first", "third"]).status.success());
    assert_eq!(
        list(&[]),
        ["two"],
        "renaming must not return an archived thread to the list"
    );
    assert!(home.skein(&["reply", "third", "again"]).status.success());
    assert_eq!(
        list(&[]),
        ["third", "two"],
        "a message must return an archived thread to the list"
    );
    assert!(home.skein(&["put-away", "third"]).status.success());
    assert_eq!(list(&[]), ["two"]);
    assert!(home.skein(&["put-away", "-u", "third"]).status.success());
    assert_eq!(
        list(&[]),
        ["third", "two"],
        "put-away -u must restore an archived thread without sending a request"
    );
}

fn call(id: &str, api: Api, billing: Option<BillingOutcome>) -> Vec<Record> {
    let request = ModelRequest {
        api,
        base_url: "x".into(),
        billing: None,
        system: None,
        params: json!({}),
        request_sha256: "x".into(),
        price: None,
        reserved: PicoUsd::ZERO,
    };
    let mut out = vec![Record::Intent {
        id: id.into(),
        effect: Effect::Model(request),
    }];
    if let Some(b) = billing {
        let m = ModelReply::without_reply(ReplyStatus::Failed, b, "x".into());
        out.push(Record::Receipt {
            id: id.into(),
            duration_ms: 1,
            outcome: Outcome::Model(Box::new(m)),
        });
    }
    out
}

// DESIGN.md COST-02 COST-03
#[test]
fn spending_threshold_uses_an_estimate_and_reports_unknown_costs() {
    let usd = |s: &str| PicoUsd::parse_decimal_str(s, false).unwrap();
    let paid = |s: &str| Some(BillingOutcome::Settled { cost_picos: usd(s) });
    let lost = || {
        Some(BillingOutcome::Unknown {
            reason: "x".into(),
            reported_cost_picos: None,
        })
    };
    let spend = |calls: Vec<(Api, Option<BillingOutcome>)>| {
        let mut j = Journal::in_memory().unwrap();
        for (i, (api, b)) in calls.into_iter().enumerate() {
            call(&i.to_string(), api, b)
                .into_iter()
                .for_each(|r| j.append(r).unwrap());
        }
        Spend::of(j.thread()).unwrap()
    };
    let stop = StopConfig::default();
    use Api::{Chat, Responses};

    let s = spend(vec![(Chat, paid("1.50")), (Chat, paid("0.50"))]);
    assert_eq!(
        (s.settled, s.unknown, s.estimate()),
        (usd("2.00"), 0, Ok(Some(usd("2.00"))))
    );
    assert!(s.may_send_request(&stop, false).is_ok());
    // An unknown cost is estimated as the largest known one. An unanswered call is also unknown.
    let s = spend(vec![(Chat, paid("1.50")), (Chat, lost()), (Chat, None)]);
    assert_eq!(
        (s.settled, s.unknown, s.estimate()),
        (usd("1.50"), 2, Ok(Some(usd("4.50"))))
    );
    assert!(s.may_send_request(&stop, false).is_ok());
    let s = spend(vec![(Chat, paid("2.00")), (Chat, lost()), (Chat, lost())]);
    let err = s.may_send_request(&stop, true).unwrap_err();
    assert!(
        err.contains("Settled: $2") && err.contains("Unknown costs: 2"),
        "{err}"
    );
    // There is no basis for an estimate, so the user has to decide.
    let s = spend(vec![(Chat, lost())]);
    assert_eq!(s.estimate(), Ok(None));
    assert!(s
        .may_send_request(&stop, false)
        .unwrap_err()
        .contains("--accept-unknown-cost"));
    assert!(s.may_send_request(&stop, true).is_ok());
    // An amount too large to calculate exceeds the threshold, whatever the user accepts.
    let vast = Some(PicoUsd::from_picos(i128::MAX).unwrap());
    let odd = || {
        Some(BillingOutcome::Unknown {
            reason: "x".into(),
            reported_cost_picos: vast,
        })
    };
    let s = spend(vec![(Chat, odd()), (Chat, odd())]);
    assert!(s
        .may_send_request(&stop, true)
        .unwrap_err()
        .contains("too large"));
    // Exactly at the threshold counts as exceeding it.
    assert!(spend(vec![(Chat, paid("5.00"))])
        .may_send_request(&stop, true)
        .is_err());
    // Requests on a subscription cost no money, whether answered or not.
    let s = spend(vec![
        (Responses, Some(BillingOutcome::NotMetered)),
        (Responses, None),
    ]);
    assert_eq!(s, Spend::default());
}

/// Without a connection there was no request, so its cost is known to be zero.
#[test]
fn unsent_request_costs_nothing_and_can_be_retried() {
    let home = Home::new("http://127.0.0.1:9/v1");
    home.paid();
    let failed = home.skein(&["ask", "hello"]);
    let err = text(&failed.stderr);
    assert!(
        failed.status.code() == Some(1)
            && err.contains("nothing was sent: can't reach https://skein-test.invalid")
            && !err.contains("billed"),
        "{failed:?}"
    );
    assert_eq!(
        (home.way(), advice(&failed)),
        (
            vec!["retry".into(), "hello".into()],
            vec!["retry".into(), "hello".into()]
        )
    );
    for args in [&["retry", "hello"][..], &["reply", "hello", "again"]] {
        let err = text(&home.skein(args).stderr);
        assert!(
            err.contains("nothing was sent") && !err.contains("can't be estimated"),
            "{args:?}: {err}"
        );
    }

    // No server is listening, or the server does not support TLS.
    let closed = TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap();
    let deaf = TcpListener::bind("127.0.0.1:0").unwrap();
    let plain = deaf.local_addr().unwrap();
    thread::spawn(move || {
        deaf.incoming()
            .for_each(|s| drop(s.unwrap().write_all(b"HTTP/1.1 400 Bad\r\n\r\n")))
    });
    let refused = format!("nothing was sent: no model server is reachable at http://{closed}: Connection refused; try");
    let private = format!("nothing was sent: can't reach https://{plain}");
    for (url, why) in [
        (format!("http://{closed}/v1"), refused),
        (format!("https://{plain}/v1"), private),
    ] {
        let home = Home::new(&url);
        home.write(
            "routes/mock.json",
            &json!({"base_url": url, "model": "mock", "billing": "metered"}),
        );
        let failed = home.skein(&["ask", "hello"]);
        assert!(text(&failed.stderr).contains(&why), "{failed:?}");
        let (t, _) = journal::read(&home.thread(&home.threads()[0])).unwrap();
        assert!(!t.last_call_unanswered(), "{url}: {failed:?}");
        assert_eq!(Spend::of(&t).unwrap(), Spend::default(), "{url}");
    }
}

/// After a rejected key, or Ctrl-C during the first response, the cost is unknown.
#[test]
fn unknown_cost_error_names_the_option_to_continue() {
    let home = Home::new("http://127.0.0.1:9/v1");
    home.paid();
    home.skein(&["ask", "hello"]);
    let name = home.threads().pop().unwrap();
    let add = |id: &str, billing: BillingOutcome| {
        let mut j = unlocked(|| Journal::open_existing(&home.thread(&name), Some("look"))).unwrap();
        call(id, Api::Chat, Some(billing))
            .into_iter()
            .for_each(|r| j.append(r).unwrap());
    };
    let flag = "--accept-unknown-cost";
    add(
        "lost",
        BillingOutcome::Unknown {
            reason: "http_error_401".into(),
            reported_cost_picos: None,
        },
    );

    // Without the option, the request is rejected, and the error names the option. The message is
    // kept.
    let refused = home.skein(&["reply", &name, "more"]);
    assert!(
        refused.status.code() == Some(1)
            && text(&refused.stderr).contains("is unknown and can't be estimated"),
        "{refused:?}"
    );
    assert_eq!(advice(&refused), ["retry", flag, "hello"]);
    add(
        "lost too",
        BillingOutcome::Unknown {
            reason: "http_error_401".into(),
            reported_cost_picos: None,
        },
    );
    assert_eq!(home.way(), ["retry", flag, "hello"]);
    for args in [
        &["retry", flag, "hello"][..],
        &["reply", flag, "hello", "again"],
    ] {
        let err = text(&home.skein(args).stderr);
        assert!(
            err.contains("nothing was sent") && !err.contains("is unknown and can't"),
            "the arguments must be rejected: {args:?}: {err}"
        );
    }

    // Once there is a cost on which to base an estimate, no confirmation is needed.
    add(
        "paid",
        BillingOutcome::Settled {
            cost_picos: PicoUsd::parse_decimal_str("0.01", false).unwrap(),
        },
    );
    assert!(!home.way().contains(&flag.to_string()));

    // At the threshold, no command is suggested, because the role defines it.
    add(
        "dear",
        BillingOutcome::Settled {
            cost_picos: PicoUsd::parse_decimal_str("5.00", false).unwrap(),
        },
    );
    let refused = home.skein(&["reply", &name, "more"]);
    let err = text(&refused.stderr);
    assert!(
        refused.status.code() == Some(1) && err.contains("stop line $5") && !err.contains("try:"),
        "{err}"
    );
    // The suggestion depends on the cost, not on the wording of the recorded reason.
    let limit = |detail: &str| {
        let mut j = unlocked(|| Journal::open_existing(&home.thread(&name), Some("look"))).unwrap();
        j.append(Record::End {
            why: journal::Why::Limit,
            detail: detail.into(),
        })
        .unwrap();
    };
    limit("worded differently");
    assert_eq!(home.way(), Vec::<String>::new());
    let set = home.skein(&["set", &name, "stop=100"]);
    assert!(set.status.success(), "{set:?}");
    limit("this mentions a stop line");
    assert_eq!(home.way(), ["retry", "hello"]);
}

/// The stop line applies to metered routes only, so it does not prevent a thread from continuing on
/// an unmetered route.
#[test]
fn unmetered_route_can_continue_after_the_stop_line() {
    let (url, _) = serve(vec![json!({"error": "busy"})]);
    let home = Home::new(&url);
    home.skein(&["ask", "hello"]);
    let name = home.threads().pop().unwrap();
    let mut j = unlocked(|| Journal::open_existing(&home.thread(&name), Some("look"))).unwrap();
    let paid = BillingOutcome::Settled {
        cost_picos: PicoUsd::parse_decimal_str("9.00", false).unwrap(),
    };
    call("dear", Api::Chat, Some(paid))
        .into_iter()
        .for_each(|r| j.append(r).unwrap());
    j.append(Record::End {
        why: journal::Why::Limit,
        detail: "the work has reached its request limit".into(),
    })
    .unwrap();
    drop(j);
    assert_eq!(home.way(), ["retry", "hello"]);
}

/// Error codes are for programs. Lists and descriptions contain only the text.
#[test]
fn error_codes_are_not_displayed() {
    let home = Home::new("http://127.0.0.1:9/v1");
    let has_code = |out: &Output| {
        let all = text(&out.stdout) + &text(&out.stderr);
        assert!(
            all.contains("line 2"),
            "the invalid file must be reported: {all}"
        );
        all.split(|c: char| !(c.is_ascii_lowercase() || c == '_' || c == ':'))
            .any(|w| w.contains('_') && w.ends_with(':'))
    };
    let check = |commands: &[&[&str]]| {
        for args in commands {
            let out = home.skein(args);
            assert!(!has_code(&out), "{args:?}: {out:?}");
        }
    };
    home.write(
        "roles/look.json",
        &json!({"model": "mock", "files": "read", "subagents": ["mock"]}),
    );
    let route = home.config().join("routes/broken.json");
    fs::write(&route, "{\n  oops").unwrap();
    check(&[
        &["role"],
        &["role", "look"],
        &["role", "-j"],
        &["ask", "hi"],
    ]);
    fs::remove_file(route).unwrap();
    fs::write(home.config().join("roles/look.json"), "{\n  oops").unwrap();
    check(&[
        &["role"],
        &["role", "look"],
        &["role", "-j"],
        &["config"],
        &["ask", "hi"],
    ]);
}

/// Programs that run `skein` rely on these codes, while the text can change.
#[test]
fn errors_can_be_requested_as_json_with_a_stable_code() {
    let (url, _) = serve(vec![says("Fine.")]);
    let home = Home::new(&url);
    assert!(home.skein(&["ask", "-n", "one", "hi"]).status.success());
    let ask = |args: &[&str]| -> Value {
        let out = home
            .command(args)
            .env("SKEIN_ERRORS", "json")
            .output()
            .unwrap();
        assert!(!out.status.success() && out.stdout.is_empty(), "{out:?}");
        serde_json::from_slice(&out.stderr).unwrap()
    };
    let v = ask(&["show", "one", "7.txt"]);
    assert_eq!(
        (&v["skein_error"], &v["kind"]),
        (&json!(1), &json!("page_not_found")),
        "{v}"
    );
    assert!(
        !v["error"].as_str().unwrap().contains("page_not_found"),
        "{v}"
    );
    let v = ask(&["show", "none"]);
    assert!(
        v["kind"].is_null()
            && v["error"]
                .as_str()
                .is_some_and(|e| !e.starts_with("skein: ")),
        "{v}"
    );
    assert!(
        v["try"].as_str().is_some_and(|t| t.starts_with("skein ")),
        "{v}"
    );
    fs::write(home.config().join("routes/mock.json"), "{\n  oops").unwrap();
    assert_eq!(ask(&["ask", "hi"])["kind"], "invalid_settings_file");
    // Without the variable, errors remain text.
    let err = text(&home.skein(&["show", "one", "7.txt"]).stderr);
    assert!(
        err.starts_with("skein: one has no page named 7.txt"),
        "{err}"
    );
}

/// The engine itself checks before every metered request, regardless of the caller.
// DESIGN.md COST-03
#[test]
fn metered_run_stops_at_the_threshold_before_sending() {
    let home = Home::new("http://127.0.0.1:9/v1");
    home.paid();
    let cfg = settings(&home.config(), "look", None, Path::new("/"))
        .unwrap()
        .0;
    let dir = home.0.join("t");
    let mut j = Journal::open(&dir).unwrap();
    let paid = BillingOutcome::Settled {
        cost_picos: PicoUsd::parse_decimal_str("5.00", false).unwrap(),
    };
    call("old", Api::Chat, Some(paid))
        .into_iter()
        .for_each(|r| j.append(r).unwrap());
    drop(j);
    let run = |op: &str| {
        let go = RunAction::Say("hi");
        let anchors = home.0.join("anchors");
        unlocked(|| {
            let extras = RunOptions {
                anchors: Some(&anchors),
                ..RunOptions::default()
            };
            execute(
                &cfg,
                op,
                go,
                Some(&dir),
                CrashStep::None,
                CancelBoundary::None,
                extras,
            )
        })
    };
    let err = run("a").unwrap_err();
    assert!(err.contains("stop line $5"), "{err}");
    assert!(
        !err.to_lowercase().contains("cap"),
        "a spending threshold must not be described as a cap: {err}"
    );
    let (t, _) = journal::read(&dir).unwrap();
    assert!(!t.has_effect("a"), "no engine may be started");
}

/// The ID is used in the path of a file outside the thread, so a crafted one must never be used.
#[test]
fn crafted_thread_id_is_rejected() {
    let home = Home::new("http://127.0.0.1:9/v1");
    let dir = home.0.join("t");
    drop(Journal::open(&dir).unwrap());
    let file = dir.join(journal::FILE);
    let good = fs::read_to_string(&file).unwrap();
    let id = journal::read(&dir).unwrap().0.id().to_string();
    for bad in [
        "",
        "/tmp/skein-evil/0000000000000000",
        "../../../../../../tmp/skein-evil",
        &id.to_uppercase().replace('0', "A"),
    ] {
        let payload = good.lines().nth(1).unwrap().replace(&id, bad);
        let zeros = "0".repeat(64);
        let sha = skein::durability::sha256_hex(format!("HJNL2|1|{zeros}|{payload}").as_bytes());
        fs::write(
            &file,
            format!(
                "HJNL2 1 {} {zeros} {sha}\n{payload}\nEND {sha}\n",
                payload.len()
            ),
        )
        .unwrap();
        let err = journal::read(&dir).map(|_| ()).unwrap_err();
        assert!(
            err.contains("malformed thread id") || err.contains("has no id"),
            "{bad}: {err}"
        );
    }
}

/// The engine uses the same anchors, regardless of the caller (`examples/run.rs`).
fn engine() -> PathBuf {
    Path::new(env!("CARGO_BIN_EXE_skein")).with_file_name("examples/run")
}

struct Runs {
    home: Home,
    settings: PathBuf,
    seen: Arc<Mutex<Vec<Value>>>,
}

impl Runs {
    fn new(replies: usize) -> Self {
        let (url, seen) = serve((0..replies).map(|_| says("ok")).collect());
        let home = Home::new(&url);
        let route = json!({"base_url": url, "model": "mock", "billing": "local"});
        home.write("run.json", &json!({"route": route}));
        let settings = home.config().join("run.json");
        Self {
            home,
            settings,
            seen,
        }
    }
    fn command(&self, thread: &Path, more: &[&str]) -> Command {
        let mut c = Command::new(engine());
        c.arg("--config")
            .arg(&self.settings)
            .arg("--thread")
            .arg(thread)
            .args(more);
        c.env("HOME", &self.home.0)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        c
    }
    fn run(&self, thread: &Path, more: &[&str]) -> Result<(), String> {
        unlocked(|| {
            let out = self.command(thread, more).output().unwrap();
            let err = text(&out.stderr);
            if out.status.success() {
                Ok(())
            } else {
                Err(err)
            }
        })
    }
    fn copy(&self, from: &Path, name: &str) -> PathBuf {
        let to = self.home.0.join(name);
        fs::create_dir_all(&to).unwrap();
        for file in [journal::FILE, "writer.lock"] {
            fs::copy(from.join(file), to.join(file)).unwrap();
        }
        to
    }
    fn requests(&self) -> usize {
        self.seen.lock().unwrap().len()
    }
}

#[test]
fn engine_rejects_an_outdated_copy_instead_of_resending() {
    let r = Runs::new(3);
    let thread = r.home.0.join("thread");
    r.run(&thread, &["--prompt", "do it once"]).unwrap();
    // The copy resembles a backup: it contains the message but not the resulting request.
    let old = r.copy(&thread, "old");
    let whole = fs::read(old.join(journal::FILE)).unwrap();
    let cut = whole.windows(8).position(|w| w == b"HJNL2 3 ").unwrap();
    fs::write(old.join(journal::FILE), &whole[..cut]).unwrap();
    assert_eq!(
        journal::read(&old).unwrap().0.next(),
        Next::CallModel,
        "the original must reach the point of sending"
    );

    for more in [&[][..], &["--prompt", "again"]] {
        let err = r.run(&old, more).unwrap_err();
        assert!(err.contains("copy of the thread"), "{more:?}: {err}");
    }
    assert_eq!(
        fs::read(old.join(journal::FILE)).unwrap(),
        &whole[..cut],
        "a rejected copy must not be modified"
    );
    // A copy restored in place of the original remains older than the recorded request.
    fs::write(thread.join(journal::FILE), &whole[..cut]).unwrap();
    assert!(r
        .run(&thread, &[])
        .unwrap_err()
        .contains("copy of the thread"));
    assert_eq!(r.requests(), 1);
    fs::write(thread.join(journal::FILE), &whole).unwrap();

    // A fork can continue, and only an explicit command sends the message again.
    let new = r.home.0.join("new");
    Journal::fork(&old, &new, None, None).unwrap();
    assert_eq!(r.requests(), 1);
    r.run(&new, &[]).unwrap();
    r.run(&thread, &["--prompt", "the original goes on too"])
        .unwrap();
    assert_eq!(r.requests(), 3);
}

#[test]
fn engine_rejects_a_duplicate_while_the_original_continues() {
    let r = Runs::new(2);
    let thread = r.home.0.join("thread");
    r.run(&thread, &["--prompt", "one"]).unwrap();
    let copy = r.copy(&thread, "copy");
    assert!(r
        .run(&copy, &["--prompt", "next"])
        .unwrap_err()
        .contains("copy of the thread"));
    r.run(&thread, &["--prompt", "next"]).unwrap();
    assert!(r
        .run(&copy, &["--prompt", "next"])
        .unwrap_err()
        .contains("copy of the thread"));
    assert_eq!(r.requests(), 2);
}

#[test]
fn concurrent_copies_send_only_one_request() {
    for _ in 0..10 {
        let r = Runs::new(2);
        let made = r.home.0.join("made");
        drop(Journal::open(&made).unwrap());
        // Both are copies, so that this process never held either lock.
        let both = [r.copy(&made, "one"), r.copy(&made, "two")]
            .map(|t| r.command(&t, &["--prompt", "hi"]).spawn().unwrap());
        let ended = both.map(|c| c.wait_with_output().unwrap());
        assert_eq!(
            ended.iter().filter(|o| o.status.success()).count(),
            1,
            "{ended:?}"
        );
        assert!(
            ended
                .iter()
                .any(|o| text(&o.stderr).contains("copy of the thread")),
            "{ended:?}"
        );
        assert_eq!(r.requests(), 1);
    }
}

#[test]
fn stored_thread_requires_an_anchor() {
    let r = Runs::new(1);
    let thread = r.home.0.join("thread");
    let cfg = skein::run::RunConfig::load_from_path(&r.settings).unwrap();
    let bare = execute(
        &cfg,
        "a",
        RunAction::Say("hi"),
        Some(&thread),
        CrashStep::None,
        CancelBoundary::None,
        RunOptions::default(),
    );
    assert!(bare.unwrap_err().contains("requires an anchor directory"));
    let homeless = r
        .command(&thread, &["--prompt", "hi"])
        .env_remove("HOME")
        .output()
        .unwrap();
    assert!(text(&homeless.stderr).contains("HOME is not set"));
    assert!(
        !thread.exists() && r.requests() == 0,
        "the request must be rejected before a thread is created"
    );

    // Nothing is stored, so nothing can be copied, and no directory is created.
    let mut c = Command::new(engine());
    c.arg("--config")
        .arg(&r.settings)
        .args(["--prompt", "hi", "--no-store"]);
    assert!(c.env_remove("HOME").output().unwrap().status.success());
    assert!(!r.home.0.join(".local").exists());
}

#[test]
fn first_run_suggests_config_which_creates_the_settings() {
    let home = Home::new("http://127.0.0.1:9/v1");
    fs::remove_dir_all(home.config()).unwrap();
    // Installed in the usual way: only the location of the file matters here.
    fs::create_dir_all(home.0.join(".local/bin")).unwrap();
    fs::write(home.0.join(".local/bin/claude"), "").unwrap();
    for words in [&["ask", "?"][..], &["model"], &["effort"]] {
        let o = home.skein(words);
        assert_eq!(
            (o.status.code(), advice(&o)),
            (Some(2), vec!["config".to_string()]),
            "{o:?}"
        );
    }
    // Two concurrent starts must not interfere with each other's new files.
    let twice = || {
        let mut config = Command::new(env!("CARGO_BIN_EXE_skein"));
        config
            .arg("config")
            .env("HOME", &home.0)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        config.spawn().unwrap()
    };
    let starts: Vec<Output> = [twice(), twice(), twice()]
        .into_iter()
        .map(|child| child.wait_with_output().unwrap())
        .collect();
    for o in &starts {
        assert!(
            o.status.code() == Some(1) && text(&o.stderr).is_empty(),
            "{o:?}"
        );
    }
    if !cfg!(target_os = "macos") {
        assert!(
            starts.iter().any(|o| text(&o.stdout).contains(
                "On this system, Skein currently supports conversation only, because sandboxing is not implemented."
            )),
            "{:?}",
            starts.iter().map(|o| text(&o.stdout)).collect::<Vec<_>>()
        );
    }
    let o = home.skein(&["config"]);
    let said = text(&o.stdout);
    assert_eq!(
        o.status.code(),
        Some(1),
        "no role may be usable yet: {said}"
    );
    // Clean seeding: no unauthenticated ChatGPT or unconfirmed Claude routes are created.
    assert!(
        said.contains(
            "ChatGPT subscription: run skein login chatgpt to sign in and add ChatGPT routes"
        ),
        "{said}"
    );
    if cfg!(target_os = "macos") {
        assert!(
            said.contains(
                "Claude subscription: detected claude — run skein config in a terminal to confirm extra usage is off and enable Claude routes"
            ),
            "{said}"
        );
    } else {
        assert!(
            !said.contains("Claude subscription: detected claude"),
            "{said}"
        );
    }
    assert!(!home.config().join("routes/sonnet.json").exists());
    assert!(!home.config().join("routes/sol.json").exists());
    let look: Value =
        serde_json::from_slice(&fs::read(home.config().join("roles/look.json")).unwrap()).unwrap();
    assert!(look["model"].is_null(), "{look}");
    if cfg!(target_os = "macos") {
        assert_eq!(look["files"], "read", "{look}");
        let edit: Value =
            serde_json::from_slice(&fs::read(home.config().join("roles/edit.json")).unwrap())
                .unwrap();
        assert!(edit["model"].is_null(), "{edit}");
        assert_eq!(edit["files"], "edit", "{edit}");
    } else {
        assert_eq!(look["files"], "none", "{look}");
        assert!(!home.config().join("roles/edit.json").exists());
    }
    // Without a terminal, Skein does not request confirmation, and it does not accept piped input
    // as an answer.
    let mut config = Command::new(env!("CARGO_BIN_EXE_skein"));
    config
        .arg("config")
        .env("HOME", &home.0)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped());
    let mut child = config.spawn().unwrap();
    let _ = child.stdin.take().unwrap().write_all(b"y\ny\ny\n");
    let o = child.wait_with_output().unwrap();
    assert!(
        !o.status.success() && !text(&o.stdout).contains("[y/N]"),
        "{o:?}"
    );

    // ChatGPT route files are seeded only when chatgpt.json exists, and unconfirmed routes stay
    // out of look.json.
    fs::remove_dir_all(home.config()).unwrap();
    home.write(
        "chatgpt.json",
        &json!({"access_token": "eyJ.plan-token.sig", "expires_at": 99_999_999_999u64}),
    );
    let said = text(&home.skein(&["config"]).stdout);
    assert!(said.contains("astra:"), "{said}");
    for name in ["sol", "astra", "terra", "luna"] {
        assert!(
            home.config().join(format!("routes/{name}.json")).is_file(),
            "{name}"
        );
    }
    let look: Value =
        serde_json::from_slice(&fs::read(home.config().join("roles/look.json")).unwrap()).unwrap();
    assert!(look["model"].is_null(), "{look}");

    // A confirmed Claude route is used for the first role, and an unconfirmed route is not ready.
    fs::remove_dir_all(home.config()).unwrap();
    fs::create_dir_all(home.config().join("routes")).unwrap();
    let program = home.0.join(".local/bin/claude");
    let route =
        skein::provider::claude_code::route_template("claude-sonnet-5-6", &program, "2026-12-24");
    home.write("routes/sonnet.json", &route);
    let said = text(&home.skein(&["config"]).stdout);
    assert!(said.contains("sonnet: ready"), "{said}");
    let file = home.config().join("routes/sonnet.json");
    let mut route: Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
    route["credits_blocked_on"] =
        json!("YYYY-MM-DD, the date you confirmed that extra usage or credits are off");
    fs::write(&file, route.to_string()).unwrap();
    let said = text(&home.skein(&["config"]).stdout);
    assert!(
        said.contains("not ready:") && said.contains("extra usage is turned off"),
        "{said}"
    );
    route["credits_blocked_on"] = json!("2026-12-24");
    let installed = route["claude_code"].take();
    for (program, said) in [
        (
            json!("/nowhere/claude"),
            "not ready: Claude Code was not found at /nowhere/claude",
        ),
        (installed, "ready"),
    ] {
        route["claude_code"] = program;
        fs::write(&file, route.to_string()).unwrap();
        let o = home.skein(&["config"]);
        assert!(text(&o.stdout).contains(said), "{o:?}");
    }
    let o = home.skein(&["config"]);
    let said = text(&o.stdout);
    assert!(
        o.status.success() && said.contains("sonnet: ready") && !said.contains("new:"),
        "{said}"
    );
    assert_eq!(fs::read_to_string(&file).unwrap(), route.to_string());

    // Existing settings: a new local route is usable and no route files are auto-seeded for it.
    fs::remove_file(&file).unwrap();
    if cfg!(target_os = "macos") {
        fs::remove_file(home.config().join("roles/edit.json")).unwrap();
    }
    home.write(
        "routes/mine.json",
        &json!({"base_url": "http://127.0.0.1:9/v1", "model": "m", "billing": "local"}),
    );
    home.write(
        "roles/look.json",
        &json!({"model": "mine", "files": "none", "subagents": ["mine"]}),
    );
    let said = text(&home.skein(&["config"]).stdout);
    assert!(
        said.contains("mine: ready") && !said.contains("not usable"),
        "{said}"
    );
    // A Claude route with a different name is used for the first role.
    fs::remove_dir_all(home.config()).unwrap();
    route["claude_code"] = json!(home.0.join(".local/bin/claude"));
    fs::create_dir_all(home.config().join("routes")).unwrap();
    home.write("routes/opus.json", &route);
    let said = text(&home.skein(&["config"]).stdout);
    assert!(
        said.contains("opus: ready") && !said.contains("sonnet.json"),
        "{said}"
    );
    let o = home.skein(&["login", "gemini"]);
    assert_eq!(o.status.code(), Some(2), "{o:?}");

    // A key is saved with private permissions and not displayed. Saving the key can be the first
    // command.
    fs::remove_dir_all(home.config()).unwrap();
    let mut login = Command::new(env!("CARGO_BIN_EXE_skein"));
    login
        .args(["login", "openrouter"])
        .env("HOME", &home.0)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped());
    let mut login = login.spawn().unwrap();
    login
        .stdin
        .take()
        .unwrap()
        .write_all(b"sk-or-planted\n")
        .unwrap();
    let said = text(&login.wait_with_output().unwrap().stdout);
    let file = home.config().join("openrouter.key");
    assert!(
        said.contains("saved in ~/.config/skein/openrouter.key") && !said.contains("planted"),
        "{said}"
    );
    assert_eq!(
        skein::credential::read_key(file.to_str().unwrap()).unwrap(),
        "sk-or-planted"
    );
    // The seeded route specifies one provider and is metered. A subscription would come first, but
    // none exists.
    assert!(
        said.contains("openrouter: ready (offline unchecked), metered"),
        "{said}"
    );
    let route: Value =
        serde_json::from_slice(&fs::read(home.config().join("routes/openrouter.json")).unwrap())
            .unwrap();
    assert_eq!(
        (&route["billing"], &route["provider_only"]),
        (&json!("metered"), &json!(["anthropic"]))
    );
    let said = text(&home.skein(&["model"]).stdout);
    assert!(
        said.contains("anthropic at openrouter.ai · metered"),
        "{said}"
    );
    assert!(
        said.contains("$2.00 in, $2.50 cache write, $0.10 cached") && said.contains("2026-12-25"),
        "{said}"
    );
    assert!(
        !text(&home.skein(&["config"]).stdout).contains("new:"),
        "a second run must write nothing"
    );
    // An existing route of the user is used with its own name, and no second one is written.
    fs::remove_dir_all(home.config().join("roles")).unwrap();
    fs::rename(
        home.config().join("routes/openrouter.json"),
        home.config().join("routes/opus.json"),
    )
    .unwrap();
    let said = text(&home.skein(&["config"]).stdout);
    assert!(
        said.contains("opus: ready (offline unchecked), metered")
            && !said.contains("openrouter.json"),
        "{said}"
    );
}

// DESIGN.md CMD-01
#[test]
fn role_without_file_access_gets_no_exec_tool() {
    let (url, seen) = serve(vec![says("ok")]);
    let home = Home::new(&url);
    let run = |args: &[&str]| {
        let o = home.skein(args);
        (o.status.code().unwrap(), text(&o.stdout), text(&o.stderr))
    };
    let look = if cfg!(target_os = "macos") {
        json!({"model": "mock", "files": "read", "subagents": ["mock"], "system_prompt": "Look."})
    } else {
        json!({"model": "mock", "files": "none", "subagents": ["mock"], "system_prompt": "Look."})
    };
    home.write("roles/look.json", &look);
    home.write(
        "roles/talk.json",
        &json!({"model": "other", "files": "none", "subagents": ["other", "mock"], "system_prompt": "Talk."}),
    );
    home.write(
        "roles/torn.json",
        &json!({"model": "mock", "files": "none", "subagents": ["mock"], "tools": {}}),
    );
    let all = run(&["role"]).1;
    let look_reach = if cfg!(target_os = "macos") {
        "can read this directory"
    } else {
        "no file access"
    };
    assert!(
        all.starts_with(&format!(
            "look      {look_reach} · mock · Look.\ntalk      no file access · other · Talk.\ntorn      not usable: "
        )),
        "{all}"
    );
    // Model choice is independent of the role.
    assert!(run(&["model"]).1.starts_with("* mock"));
    assert!(run(&["model", "-r", "talk"]).1.starts_with("  mock  mock"));
    let (code, _, err) = run(&["ask", "-r", "talk", "-m", "mock", "-n", "x", "hi"]);
    assert!(
        code == 0 && err.contains("talk · ") && err.contains("no file access"),
        "{err}"
    );
    let sent = seen.lock().unwrap().last().unwrap().clone();
    assert!(
        sent.get("tools").is_none() && sent["messages"][0]["content"] == "Talk.",
        "{sent}"
    );
    assert!(run(&["model", "-r", "look", "x"])
        .2
        .contains("a thread keeps its role"));
}

#[test]
fn route_shorthand_suggestions_and_preferred_default_selection() {
    let (url, seen) = serve(vec![says("ok")]);
    let home = Home::new(&url);
    for name in ["plain", "mistral-5-flash", "mistral-6-flash"] {
        home.write(
            &format!("routes/{name}.json"),
            &json!({"base_url": url, "model": "mock", "billing": "local"}),
        );
    }
    home.write(
        "roles/look.json",
        &json!({"model": "plain", "files": "read", "subagents": ["mock", "plain"], "system_prompt": "Look."}),
    );
    // Unambiguous shorthand on -m and -w suggests without substituting or sending.
    for args in [
        vec!["ask", "-m", "plian", "q"],
        vec!["ask", "-w", "plian:task", "q"],
    ] {
        let out = home.skein(&args);
        let err = text(&out.stderr);
        assert!(
            out.status.code() == Some(2)
                && (err.contains("no route named \"plian\"")
                    || err.contains("route \"plian\" doesn't exist"))
                && err.contains("did you mean \"plain\"?"),
            "{args:?}: {err}"
        );
    }
    assert!(seen.lock().unwrap().is_empty());
    // Ambiguous shorthand gives no suggestion.
    home.write(
        "roles/look.json",
        &json!({"model": "mock", "files": "read", "subagents": ["mock", "mistral-5-flash", "mistral-6-flash"], "system_prompt": "Look."}),
    );
    for args in [
        vec!["ask", "-m", "mistral", "q"],
        vec!["ask", "-w", "mistral:task", "q"],
    ] {
        let out = home.skein(&args);
        let err = text(&out.stderr);
        assert!(
            out.status.code() == Some(2)
                && (err.contains("no route named \"mistral\"")
                    || err.contains("route \"mistral\" doesn't exist"))
                && !err.contains("did you mean"),
            "{args:?}: {err}"
        );
    }
    assert!(seen.lock().unwrap().is_empty());
    // The preferred model is selected for a new thread.
    home.write(
        "roles/look.json",
        &json!({"model": "plain", "files": "none", "subagents": ["mock", "plain"], "system_prompt": "Look."}),
    );
    let out = home.skein(&["model", "-j", "-r", "look"]);
    assert!(out.status.success(), "{}", text(&out.stderr));
    let page: Value = serde_json::from_slice(&out.stdout).unwrap();
    let routes = page["routes"].as_array().unwrap();
    let row = |name: &str| -> Value {
        routes
            .iter()
            .find(|route| route["name"] == name)
            .unwrap()
            .clone()
    };
    assert_eq!(row("plain")["selected"], true, "{page}");
    assert_eq!(row("plain")["current"], true, "{page}");
    assert_eq!(row("mock")["selected"], false, "{page}");
    assert_eq!(row("mock")["current"], false, "{page}");
}

#[test]
fn delegate_command_and_flag_persist_and_unpin_delegation_style() {
    if !cfg!(target_os = "macos") {
        return; // Delegation requires file access, which requires the macOS sandbox.
    }
    let (url, seen) = serve(vec![says("ok")]);
    let home = Home::new(&url);
    home.write(
        "roles/look.json",
        &json!({"model": "mock", "files": "read", "subagents": ["mock"], "system_prompt": "Be brief."}),
    );
    let terms = || {
        journal::read(&home.thread("t"))
            .unwrap()
            .0
            .terms()
            .cloned()
            .unwrap()
    };
    let delegate_description = |index: usize| -> String {
        let seen = seen.lock().unwrap();
        seen[index]["tools"]
            .as_array()
            .unwrap()
            .iter()
            .find(|tool| tool["function"]["name"] == "delegate")
            .unwrap()["function"]["description"]
            .as_str()
            .unwrap()
            .to_string()
    };

    let list = text(&home.skein(&["delegate"]).stdout);
    for (style, description) in [
        ("manual", "delegate only when explicitly asked"),
        (
            "selective",
            "delegate substantial independent tasks where parallelism or cheaper workers clearly help",
        ),
        (
            "balanced",
            "proactively distribute exploration, inspection, web research, and verification",
        ),
        (
            "aggressive",
            "maximize bounded parallelism within concurrency and turn limits",
        ),
    ] {
        assert!(
            list.lines().any(|line| line
                .trim_start_matches(['*', ' '])
                .starts_with(style)
                && line.contains(description)),
            "{style}: {list}"
        );
    }
    assert!(
        list.lines().any(|line| line.starts_with("* selective ")),
        "{list}"
    );

    let document: Value = serde_json::from_slice(&home.skein(&["delegate", "-j"]).stdout).unwrap();
    assert_eq!(document["skein_delegate"], 1);
    assert_eq!(document["current"], "selective");
    assert_eq!(document["default"], "selective");
    assert_eq!(document["pinned"], false);
    let styles = document["styles"].as_array().unwrap();
    assert_eq!(styles.len(), 4);
    let names: Vec<&str> = styles
        .iter()
        .map(|style| style["style"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["manual", "selective", "balanced", "aggressive"]);
    assert_eq!(styles[1]["current"], true);
    assert_eq!(styles[1]["default"], true);
    assert_eq!(styles[0]["current"], false);
    assert_eq!(styles[0]["default"], false);
    assert!(styles[1]["description"]
        .as_str()
        .unwrap()
        .contains("substantial independent tasks"));

    let review: Value =
        serde_json::from_slice(&home.skein(&["delegate", "-j", "-r", "review"]).stdout).unwrap();
    assert_eq!(review["current"], "balanced");
    assert_eq!(review["default"], "balanced");

    let out = home.skein(&["ask", "-n", "t", "--delegate", "bogus", "one"]);
    assert!(
        out.status.code() == Some(2)
            && text(&out.stderr).contains(
                "unknown delegation style \"bogus\"; use manual, selective, balanced, aggressive or default"
            ),
        "{out:?}"
    );

    let out = home.skein(&["ask", "-n", "t", "--delegate", "manual", "one"]);
    assert!(out.status.success(), "{out:?}");
    let now = terms();
    assert_eq!(now.delegation, Some(DelegationStyle::Manual));
    assert!(now.delegation_pinned);
    assert!(delegate_description(0).contains(
        "Delegation style: manual. Do not call delegate unless the user explicitly asks you to delegate or run subagents."
    ));
    let out = home.skein(&["delegate", "t", "bogus"]);
    assert!(
        !out.status.success() && text(&out.stderr).contains("unknown delegation style \"bogus\""),
        "{out:?}"
    );

    // A pinned style persists across replies even after the role default changes.
    home.write(
        "roles/look.json",
        &json!({"model": "mock", "files": "read", "subagents": ["mock"], "system_prompt": "Be brief.", "delegation": "aggressive"}),
    );
    let out = home.skein(&["reply", "t", "two"]);
    assert!(out.status.success(), "{out:?}");
    let now = terms();
    assert_eq!(now.delegation, Some(DelegationStyle::Manual));
    assert!(now.delegation_pinned);
    assert!(delegate_description(1).contains("Delegation style: manual."));

    let document: Value =
        serde_json::from_slice(&home.skein(&["delegate", "-j", "t"]).stdout).unwrap();
    assert_eq!(document["current"], "manual");
    assert_eq!(document["pinned"], true);
    assert_eq!(document["default"], "aggressive");
    let list = text(&home.skein(&["delegate", "t"]).stdout);
    assert!(
        list.lines().any(|line| line.starts_with("* manual ")),
        "{list}"
    );

    assert!(home.skein(&["delegate", "t", "balanced"]).status.success());
    let now = terms();
    assert_eq!(now.delegation, Some(DelegationStyle::Balanced));
    assert!(now.delegation_pinned);
    let out = home.skein(&["reply", "t", "three"]);
    assert!(out.status.success(), "{out:?}");
    assert!(delegate_description(2).contains("Delegation style: balanced."));

    // `default` unpins and returns to the role's current effective style.
    assert!(home.skein(&["delegate", "t", "default"]).status.success());
    let now = terms();
    assert_eq!(now.delegation, Some(DelegationStyle::Aggressive));
    assert!(!now.delegation_pinned);
    let out = home.skein(&["reply", "t", "four"]);
    assert!(out.status.success(), "{out:?}");
    let now = terms();
    assert_eq!(now.delegation, Some(DelegationStyle::Aggressive));
    assert!(!now.delegation_pinned);
    assert!(delegate_description(3).contains("Delegation style: aggressive."));

    // `--delegate default` unpins directly on reply.
    assert!(home.skein(&["delegate", "t", "manual"]).status.success());
    let out = home.skein(&["reply", "t", "--delegate", "default", "five"]);
    assert!(out.status.success(), "{out:?}");
    let now = terms();
    assert_eq!(now.delegation, Some(DelegationStyle::Aggressive));
    assert!(!now.delegation_pinned);
    assert!(delegate_description(4).contains("Delegation style: aggressive."));
}

#[test]
fn pinned_gateway_does_not_confirm_unpinned_route() {
    let (url, _) = serve(vec![says("ok")]);
    let home = Home::new(&url);
    home.write(
        "routes/pinned.json",
        &json!({"base_url": url, "model": "mock", "billing": "local", "provider_only": ["acme"]}),
    );
    home.write(
        "routes/plain.json",
        &json!({"base_url": url, "model": "mock", "billing": "local"}),
    );
    home.write(
        "roles/look.json",
        &json!({"model": "pinned", "files": "none", "subagents": ["pinned", "plain"], "system_prompt": "Be brief."}),
    );
    assert!(home
        .skein(&["ask", "-n", "x", "-m", "pinned", "hi"])
        .status
        .success());
    let o = home.skein(&["model", "x", "plain"]);
    assert!(
        o.status.code() == Some(2)
            && text(&o.stderr).contains("hasn't received this thread")
            && text(&o.stderr).contains("provider="),
        "{o:?}"
    );
    let host = url.split('/').nth(2).unwrap();
    let o = home.skein(&["set", "x", "model=plain", &format!("provider={host}")]);
    assert!(o.status.success(), "{o:?}");
}
