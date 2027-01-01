//! Commands that change files: the restrictions of the sandbox, the recorded changes, and undo.
#![cfg(target_os = "macos")]

mod support;
use serde_json::{json, Value};
use skein::config::ViewConfig;
use skein::journal::{self, Effect, Outcome, Record};
use skein::sandbox::{End, View};
use std::fs;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::os::unix::fs::{FileExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

struct Home(PathBuf);
impl Home {
    fn new(url: &str) -> Self {
        static N: AtomicUsize = AtomicUsize::new(0);
        let n = N.fetch_add(1, Ordering::SeqCst);
        let p = std::env::temp_dir().join(format!("skein-edit-{}-{n}", std::process::id()));
        fs::create_dir_all(p.join("work")).unwrap();
        let home = Self(p.canonicalize().unwrap());
        for folder in ["routes", "roles"] {
            fs::create_dir_all(home.0.join(".config/skein").join(folder)).unwrap();
        }
        let role = json!({"model": "mock", "files": "edit", "subagents": ["mock"]}).to_string();
        fs::write(home.0.join(".config/skein/roles/edit.json"), role).unwrap();
        home.route(url);
        home
    }
    fn route(&self, url: &str) {
        let route = json!({"base_url": url, "model": "mock", "billing": "local"}).to_string();
        fs::write(self.0.join(".config/skein/routes/mock.json"), route).unwrap();
    }
    fn work(&self, file: &str) -> PathBuf {
        self.0.join("work").join(file)
    }
    fn put(&self, file: &str, text: &str) {
        fs::create_dir_all(self.work(file).parent().unwrap()).unwrap();
        fs::write(self.work(file), text).unwrap();
    }
    fn read(&self, file: &str) -> String {
        fs::read_to_string(self.work(file)).unwrap_or_else(|_| "gone".into())
    }
    fn command(&self, args: &[&str]) -> Command {
        let mut c = Command::new(env!("CARGO_BIN_EXE_skein"));
        c.args(args)
            .env("HOME", &self.0)
            .current_dir(self.0.join("work"))
            .stdin(Stdio::null());
        c
    }
    fn skein(&self, args: &[&str]) -> (i32, String, String) {
        let Output {
            status,
            stdout,
            stderr,
        } = self.command(args).output().unwrap();
        (
            status.code().unwrap(),
            String::from_utf8(stdout).unwrap(),
            String::from_utf8(stderr).unwrap(),
        )
    }
    fn git(&self) {
        let done = Command::new("git")
            .args(["init", "-q"])
            .current_dir(self.0.join("work"))
            .status()
            .unwrap();
        assert!(done.success());
    }
    fn view(&self) -> View {
        let work = self.0.join("work");
        let cfg: ViewConfig =
            serde_json::from_value(json!({"read": [work], "write": [work]})).unwrap();
        View::open(&cfg.into(), None).unwrap()
    }
}
impl Drop for Home {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn runs(command: &str) -> Value {
    json!({"model": "mock", "choices": [{"finish_reason": "tool_calls", "message": {"role": "assistant", "content": null,
        "tool_calls": [{"id": "c", "type": "function", "function": {"name": "exec",
            "arguments": json!({"command": command}).to_string()}}]}}], "usage": {"prompt_tokens": 1, "completion_tokens": 1}})
}

fn says(text: &str) -> Value {
    json!({"model": "mock", "choices": [{"finish_reason": "stop", "message": {"role": "assistant", "content": text}}],
        "usage": {"prompt_tokens": 1, "completion_tokens": 1}})
}

/// A mock model on this computer that returns these answers in order.
fn serve(replies: Vec<Value>) -> (String, Arc<Mutex<Vec<String>>>) {
    serve_and(replies, |_| ())
}

/// `first`: an action before the n-th answer.
fn serve_and(
    replies: Vec<Value>,
    first: impl Fn(usize) + Send + 'static,
) -> (String, Arc<Mutex<Vec<String>>>) {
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
                let length = |l: &str| {
                    l.to_ascii_lowercase()
                        .strip_prefix("content-length:")?
                        .trim()
                        .parse()
                        .ok()
                };
                if body.len() >= head.lines().find_map(length).unwrap_or(0usize) {
                    break body.to_string();
                }
            };
            let mut log = log.lock().unwrap();
            first(log.len());
            let reply = replies
                .get(log.len())
                .or(replies.last())
                .unwrap()
                .to_string();
            log.push(body);
            let code = replies
                .get(log.len() - 1)
                .and_then(|r| r["refuse"].as_u64())
                .unwrap_or(200);
            let head =
                "X\r\ncontent-type: application/json\r\nconnection: close\r\ncontent-length:";
            let _ = write!(s, "HTTP/1.1 {code} {head} {}\r\n\r\n{reply}", reply.len());
        }
    });
    (url, seen)
}

// DESIGN.md CMD-03 CMD-04
#[test]
fn command_can_change_only_the_writable_directory() {
    let home = Home::new("http://127.0.0.1:9/v1");
    home.git();
    home.put("a.txt", "one\n");
    home.put(".env", "SECRET=1\n");
    home.put(".docker/config.json", "{}");
    home.put(".cargo/credentials.toml", "TOKEN");
    home.put(".vscode/tasks.json", "{}");
    home.put("inner/.git/hooks/x", "");
    home.put("r2/keep", "");
    fs::write(home.0.join("outside.txt"), "mine\n").unwrap();
    let view = home.view();
    let ends = |command: &str| {
        view.run(command, Duration::from_secs(20), || false)
            .unwrap()
            .end
    };
    for works in [
        "echo two >> a.txt",
        "mkdir d && echo x > d/b.txt && mv d/b.txt d/c.txt",
        "printf -- '--- a/a.txt\\n+++ b/a.txt\\n@@ -1,2 +1,2 @@\\n-one\\n+1\\n two\\n' | git apply",
        "perl -pi -e 's/two/2/' a.txt && grep -q '^2$' a.txt",
        "chmod +x a.txt && rm d/c.txt",
        "git status --short",
    ] {
        assert_eq!(ends(works), End::Exited(0), "{works}");
    }
    for refused in [
        "echo x >> .git/config",
        "echo x > .git/hooks/pre-commit",
        "echo x > .GIT/hooks/pre-commit",
        "mv .git other",
        "mkdir -p sub/.git",
        "mkdir q && mv q sub.git && mv sub.git .git/q",
        "echo x > inner/.git/hooks/x",
        "ln .git/config c",
        "ln -s .git/config l && echo x >> l",
        "echo x > ../outside.txt",
        "ln -s ../outside.txt o && echo x > o",
        "ln ../outside.txt h",
        "echo x >> .env",
        "mv .env e",
        "mv .docker dkr",
        "mv .cargo c",
        "echo x > .vscode/tasks.json",
        "mkdir .claude",
        "mkdir .skein",
        "echo x > .mcp.json",
        "chflags uchg a.txt",
        // Created elsewhere, or with a different name, and moved into place.
        "git init -q $TMPDIR/n && mv $TMPDIR/n lib",
        "mkdir -p $TMPDIR/v/.vscode",
        "mkdir r && echo 'ref: refs/heads/main' > r/HEAD",
        "mkdir r2 && echo x > r2/h && mv r2/h r2/head",
        "mkdir bare.git",
        "cp -c a.txt HEAD",
        "cp -cR d inner/.git/d",
        "mkdir .githooks",
        "mkdir .cursor",
        "mv \"$PWD\" $TMPDIR/all",
        "curl -s http://127.0.0.1:9/",
    ] {
        assert_ne!(ends(refused), End::Exited(0), "{refused}");
    }
    assert_eq!(
        fs::read_to_string(home.0.join("outside.txt")).unwrap(),
        "mine\n"
    );
    // The operating system does not report that it clears the setuid bit.
    ends("chmod u+s a.txt");
    assert_eq!(
        fs::metadata(home.work("a.txt"))
            .unwrap()
            .permissions()
            .mode()
            & 0o7000,
        0
    );
    // Without the option, nothing can be changed.
    let cfg: ViewConfig = serde_json::from_value(json!({"read": [home.0.join("work")]})).unwrap();
    let view = View::open(&cfg.into(), None).unwrap();
    assert_ne!(
        view.run("echo x >> a.txt", Duration::from_secs(20), || false)
            .unwrap()
            .end,
        End::Exited(0)
    );
}

// DESIGN.md CMD-04
#[test]
fn protected_configuration_names_and_git_suffixes_are_denied() {
    let home = Home::new("http://127.0.0.1:9/v1");
    home.git();
    let view = home.view();
    let ends = |command: &str| {
        view.run(command, Duration::from_secs(20), || false)
            .unwrap()
            .end
    };
    let protected_names = [
        "head",
        ".cargo",
        ".husky",
        ".githooks",
        ".claude",
        ".codex",
        ".skein",
        ".agents",
        ".cursor",
        ".gemini",
        ".vscode",
        ".idea",
        ".zed",
        ".devcontainer",
        ".docker",
        ".mcp.json",
    ];
    for name in protected_names {
        assert_ne!(
            ends(&format!("mkdir {name}")),
            End::Exited(0),
            "a command created protected name {name}"
        );
        assert_ne!(
            ends(&format!("echo x > {name}")),
            End::Exited(0),
            "a command wrote protected name {name}"
        );
    }
    for name in [
        ".husky",
        ".githooks",
        ".claude",
        ".codex",
        ".skein",
        ".agents",
        ".cursor",
        ".gemini",
        ".vscode",
        ".idea",
        ".zed",
        ".devcontainer",
        ".docker",
    ] {
        let file = format!("{name}/config");
        home.put(&file, "original\n");
        for command in [
            format!("echo x >> {file}"),
            format!("rm {file}"),
            format!("mv {name} moved-{name}"),
        ] {
            assert_ne!(
                ends(&command),
                End::Exited(0),
                "a command changed protected path with {command}"
            );
        }
        assert_eq!(home.read(&file), "original\n", "{name}");
    }
    home.put(".mcp.json", "original\n");
    assert_ne!(ends("echo x >> .mcp.json"), End::Exited(0));
    assert_ne!(ends("mv .mcp.json moved-mcp"), End::Exited(0));
    assert_eq!(home.read(".mcp.json"), "original\n");
    home.put("head", "original\n");
    assert_ne!(ends("echo x >> head"), End::Exited(0));
    assert_ne!(ends("mv head moved-head"), End::Exited(0));
    assert_eq!(home.read("head"), "original\n");
    // The `.cargo` directory itself is protected, while a build can still write inside it.
    home.put(".cargo/registry/item", "original\n");
    assert_ne!(ends("mv .cargo moved-cargo"), End::Exited(0));
    assert_eq!(
        ends("echo x >> .cargo/registry/item"),
        End::Exited(0),
        "a command must be able to build inside .cargo"
    );
    // `.git` and every name ending in `.git` are protected, including bare repositories.
    home.put("inner/.git/config", "[core]\n");
    home.put("repo.git/HEAD", "ref: refs/heads/main\n");
    for command in [
        "echo x >> inner/.git/config",
        "mv inner/.git moved-git",
        "echo x >> repo.git/HEAD",
        "mv repo.git moved-bare",
        "mkdir other.git",
        "echo x > other.GIT",
    ] {
        assert_ne!(
            ends(command),
            End::Exited(0),
            "a command changed a Git path with {command}"
        );
    }
}

#[test]
fn directory_containing_keys_cannot_be_writable() {
    let home = Home::new("http://127.0.0.1:9/v1");
    home.put("deep/key.txt", "sk");
    let work = home.0.join("work");
    let open = |read: Value, write: Value, key: Option<&str>| {
        let cfg: ViewConfig =
            serde_json::from_value(json!({"read": read, "write": write})).unwrap();
        View::open(&cfg.into(), key).map(|_| ())
    };
    let key = home.work("deep/key.txt");
    assert!(open(json!([work]), json!([work]), key.to_str())
        .unwrap_err()
        .contains("which commands must not access"));
    assert!(open(json!([work]), json!([home.0]), None)
        .unwrap_err()
        .contains("is not inside a directory listed in view.read"));
    assert_eq!(
        open(json!([work]), json!([work.join("deep")]), None),
        Ok(())
    );
}

// DESIGN.md CMD-07 CMD-08
#[test]
fn diff_and_undo_work_turn_by_turn() {
    for with_git in [true, false] {
        let (url, seen) = serve(vec![
            runs("printf 'one\\nTWO\\n' > a.txt"),
            runs("mkdir -p new && echo b > new/b.txt; rm gone.txt; chmod +x run.sh; ln -sfn a.txt link; echo x > build.o"),
            says("done"),
            runs("echo again > new/b.txt; echo three >> a.txt"),
            says("more"),
            says("I see"),
        ]);
        let home = Home::new(&url);
        if with_git {
            home.git();
            home.put(".gitignore", "*.o\n");
        }
        home.put("a.txt", "one\ntwo\n");
        home.put("gone.txt", "still\n");
        home.put("run.sh", "true\n");
        std::os::unix::fs::symlink("gone.txt", home.work("link")).unwrap();
        fs::set_permissions(home.work("run.sh"), fs::Permissions::from_mode(0o640)).unwrap();
        let (code, _, err) = home.skein(&["ask", "-r", "edit", "-n", "x", "change it"]);
        assert_eq!(code, 0, "{err}");
        assert!(err.contains("can change"), "{err}");
        assert!(
            err.contains("changed a.txt +1 -1") && err.contains("new new/b.txt +1"),
            "{err}"
        );
        assert!(
            err.contains("gone gone.txt -1") && err.contains("changed run.sh"),
            "{err}"
        );
        // Files ignored by Git are reported but not tracked.
        assert_eq!(
            err.contains("created but not tracked: build.o"),
            with_git,
            "{err}"
        );
        assert_eq!(err.contains("new build.o"), !with_git, "{err}");

        // Applying the patch repeats the changes.
        let (_, patch, about) = home.skein(&["diff", "x"]);
        assert!(
            about.contains("for “change it”")
                && about.contains("in place: undo can revert all of it"),
            "{about}"
        );
        assert!(
            patch.contains("--- a/a.txt\n+++ b/a.txt\n") && patch.contains("\n-two\n+TWO\n"),
            "{patch}"
        );
        assert!(
            patch.contains("--- /dev/null\n+++ b/new/b.txt\n"),
            "{patch}"
        );
        assert_eq!(home.skein(&["reply", "x", "and more"]).0, 0);
        assert_eq!(home.read("a.txt"), "one\nTWO\nthree\n");

        // If the user has modified one of the files since, none is restored.
        home.put("new/b.txt", "original\n");
        let (code, out, err) = home.skein(&["undo", "x"]);
        assert!(
            code == 1 && out.is_empty() && err.contains("new/b.txt has been modified since"),
            "{err}"
        );
        assert!(home.skein(&["diff", "x"]).2.contains(
            "undo is not possible, because these files have been modified since: new/b.txt"
        ));
        assert_eq!(home.read("a.txt"), "one\nTWO\nthree\n");
        home.put("new/b.txt", "again\n");

        let (code, out, err) = home.skein(&["undo", "x"]);
        assert!(code == 0 && out.contains("restored a.txt"), "{out}{err}");
        assert_eq!(
            (home.read("a.txt"), home.read("new/b.txt")),
            ("one\nTWO\n".into(), "b\n".into())
        );
        let (code, _, err) = home.skein(&["undo", "x"]);
        assert_eq!(code, 0, "{err}");
        assert_eq!(
            (home.read("a.txt"), home.read("new/b.txt")),
            ("one\ntwo\n".into(), "gone".into())
        );
        assert_eq!(home.read("gone.txt"), "still\n");
        assert_eq!(
            fs::read_link(home.work("link")).unwrap(),
            PathBuf::from("gone.txt")
        );
        assert_eq!(
            fs::metadata(home.work("run.sh"))
                .unwrap()
                .permissions()
                .mode()
                & 0o777,
            0o640
        );
        assert!(home
            .skein(&["undo", "x"])
            .2
            .contains("no changes left to undo in this thread"));
        // The diff can still be displayed, and its status is based on the current files.
        assert!(home
            .skein(&["diff", "x"])
            .2
            .contains("undone: the files are in their previous state"));

        // The model is informed, and a fork of the thread can still display the diff.
        assert_eq!(home.skein(&["reply", "x", "what now?"]).0, 0);
        let sent = seen.lock().unwrap().last().unwrap().clone();
        assert!(
            sent.contains("the file changes from \\\"change it\\\" were undone"),
            "{sent}"
        );
        assert_eq!(home.skein(&["fork", "x"]).0, 0);
    }
}

#[test]
fn undo_restores_uncommitted_changes() {
    let (url, _) = serve(vec![runs("echo model >> a.txt; rm b.txt"), says("done")]);
    let home = Home::new(&url);
    home.git();
    home.put("a.txt", "committed\n");
    home.put("b.txt", "committed\n");
    let git = |args: &[&str]| {
        let id = ["-c", "user.name=x", "-c", "user.email=x@example.com"];
        assert!(Command::new("git")
            .args(id)
            .args(args)
            .current_dir(home.0.join("work"))
            .status()
            .unwrap()
            .success());
    };
    git(&["add", "."]);
    git(&["commit", "-qm", "x"]);
    home.put("a.txt", "committed\nand not\n");
    home.put("b.txt", "not committed\n");
    assert_eq!(home.skein(&["ask", "-r", "edit", "-n", "x", "go"]).0, 0);
    assert_eq!(
        (home.read("a.txt"), home.read("b.txt")),
        ("committed\nand not\nmodel\n".into(), "gone".into())
    );
    assert_eq!(home.skein(&["undo", "x"]).0, 0);
    assert_eq!(
        (home.read("a.txt"), home.read("b.txt")),
        ("committed\nand not\n".into(), "not committed\n".into())
    );
}

// DESIGN.md CMD-08
#[test]
fn undo_keeps_user_edits_made_between_commands() {
    let home = Home::new("http://127.0.0.1:9/v1");
    home.put("a.txt", "0\n");
    let place = home.work("a.txt");
    let (url, _) = serve_and(
        vec![
            runs("echo 1 >> a.txt; echo 1 > b.txt"),
            runs("echo 2 >> a.txt"),
            says("done"),
        ],
        move |n| {
            if n == 1 {
                fs::write(&place, "0\n1\nmine\n").unwrap();
            }
        },
    );
    home.route(&url);
    assert_eq!(home.skein(&["ask", "-r", "edit", "-n", "x", "go"]).0, 0);
    let (code, _, err) = home.skein(&["undo", "x"]);
    assert!(
        code == 1 && err.contains("nothing was undone: a.txt was also modified by something else"),
        "{err}"
    );
    assert_eq!(
        (home.read("a.txt"), home.read("b.txt")),
        ("0\n1\nmine\n2\n".into(), "1\n".into())
    );
    assert!(home
        .skein(&["diff", "x"])
        .2
        .contains("a.txt was also modified by something else"));
    // If the user has restored the files manually, the change counts as undone.
    home.put("a.txt", "0\n");
    fs::remove_file(home.work("b.txt")).unwrap();
    assert_eq!(home.skein(&["undo", "x"]).0, 0);
}

// DESIGN.md CMD-09
#[test]
fn threads_in_one_directory_run_commands_in_turn() {
    let (one, _) = serve(vec![
        runs("echo 1 > a.txt; sleep 1; echo 1 >> a.txt"),
        says("done"),
    ]);
    let (two, _) = serve(vec![runs("echo 2 > b.txt"), says("done")]);
    let home = Home::new(&one);
    home.put("b.txt", "0\n");
    let ask = |name: &str| {
        let mut work = home.command(&["ask", "-r", "edit", "-n", name, "go"]);
        work.stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap()
    };
    let mut first = ask("x");
    let began = Instant::now();
    while home.read("a.txt") != "1\n" {
        assert!(began.elapsed() < Duration::from_secs(20));
        thread::sleep(Duration::from_millis(5));
    }
    home.route(&two);
    let mut second = ask("y");
    thread::sleep(Duration::from_millis(300));
    assert_eq!(
        home.read("b.txt"),
        "0\n",
        "the second thread must wait for the first"
    );
    assert!(first.wait().unwrap().success() && second.wait().unwrap().success());
    assert_eq!(home.read("b.txt"), "2\n");
    let (code, out, err) = home.skein(&["undo", "x"]);
    assert_eq!((code, out.as_str()), (0, "removed a.txt\n"), "{err}");
    assert_eq!(home.read("b.txt"), "2\n");
    assert_eq!(home.skein(&["undo", "y"]).1, "restored b.txt\n");
}

#[test]
fn incomplete_undo_is_reported_and_can_be_resumed() {
    let (url, _) = serve(vec![
        runs("for f in a.txt d/b.txt e.txt; do echo 1 > $f; done"),
        says("done"),
    ]);
    let home = Home::new(&url);
    for file in ["a.txt", "d/b.txt", "e.txt"] {
        home.put(file, "0\n");
    }
    assert_eq!(home.skein(&["ask", "-r", "edit", "-n", "x", "go"]).0, 0);
    let lock =
        |mode| fs::set_permissions(home.work("d"), fs::Permissions::from_mode(mode)).unwrap();
    lock(0o500);
    let (code, out, err) = home.skein(&["undo", "x"]);
    lock(0o700);
    assert!(code == 1 && out.is_empty(), "{out}");
    assert!(err.contains("undo is incomplete. d/b.txt: "), "{err}");
    assert!(
        err.contains("Restored: a.txt. Remaining: d/b.txt, e.txt."),
        "{err}"
    );
    assert_eq!(
        (home.read("a.txt"), home.read("d/b.txt"), home.read("e.txt")),
        ("0\n".into(), "1\n".into(), "1\n".into())
    );
    assert!(home
        .skein(&["diff", "x"])
        .2
        .contains("in place, except for files that are already in their previous state: a.txt"));
    assert_eq!(home.skein(&["undo", "x"]).0, 0);
    assert_eq!(
        (home.read("a.txt"), home.read("d/b.txt"), home.read("e.txt")),
        ("0\n".into(), "0\n".into(), "0\n".into())
    );
}

#[test]
fn undo_reports_a_directory_that_replaced_a_file() {
    let (url, _) = serve(vec![runs("rm a; mkdir a; echo 1 > a/b"), says("done")]);
    let home = Home::new(&url);
    home.put("a", "0\n");
    assert_eq!(home.skein(&["ask", "-r", "edit", "-n", "x", "go"]).0, 0);
    let (code, _, err) = home.skein(&["undo", "x"]);
    assert!(
        code == 1 && err.contains("nothing was undone: a is now a directory"),
        "{err}"
    );
    fs::remove_dir_all(home.work("a")).unwrap();
    assert_eq!(home.skein(&["undo", "x"]).0, 0);
    assert_eq!(home.read("a"), "0\n");
}

#[test]
fn ignored_files_are_reported_and_secrets_are_not_stored() {
    let (url, _) = serve(vec![
        runs("printf '*\\n' > .gitignore; echo 1 > Makefile; mv conf conf2; mv lib $TMPDIR/"),
        says("done"),
    ]);
    let home = Home::new(&url);
    home.git();
    home.put("conf/.env", "TOKEN=verysecret\n");
    home.put("conf/a.txt", "0\n");
    home.put("lib/.git/config", "[core]\n");
    let (code, _, err) = home.skein(&["ask", "-r", "edit", "-n", "x", "go"]);
    assert!(
        code == 0 && err.contains("new .gitignore +1") && err.contains("gone conf/a.txt"),
        "{err}"
    );
    assert!(!err.contains(".env"), "{err}");
    let kept = Command::new("grep")
        .args(["-rl", "verysecret"])
        .arg(home.0.join(".local"))
        .output()
        .unwrap();
    assert_eq!(String::from_utf8_lossy(&kept.stdout), "");
    // The user's repository was not deleted together with the temporary directory.
    let at = err
        .split("moved protected files away. They are in ")
        .nth(1)
        .expect(&err)
        .lines()
        .next()
        .unwrap();
    assert_eq!(
        fs::read_to_string(PathBuf::from(at).join("lib/.git/config")).unwrap(),
        "[core]\n"
    );
    let (code, _, err) = home.skein(&["undo", "x"]);
    assert!(code == 1 && err.contains(at), "{err}");
    fs::remove_dir_all(at).unwrap();
}

#[test]
fn moved_directory_with_cargo_settings_is_kept() {
    let (url, _) = serve(vec![runs("mv lib $TMPDIR/"), says("done")]);
    let home = Home::new(&url);
    home.git();
    home.put("lib/.cargo/config.toml", "[build]\n");
    let (code, _, err) = home.skein(&["ask", "-r", "edit", "-n", "x", "go"]);
    assert_eq!(code, 0, "{err}");
    let at = err
        .split("They are in ")
        .nth(1)
        .expect(&err)
        .lines()
        .next()
        .unwrap();
    assert_eq!(
        fs::read_to_string(PathBuf::from(at).join("lib/.cargo/config.toml")).unwrap(),
        "[build]\n"
    );
    fs::remove_dir_all(at).unwrap();
}

#[test]
fn ignored_file_is_reported_although_a_tracked_name_begins_with_its_name() {
    let (url, _) = serve(vec![runs("echo 1 > build"), says("done")]);
    let home = Home::new(&url);
    home.git();
    home.put(".gitignore", "build\n");
    home.put("build.rs", "fn main() {}\n");
    let (code, _, err) = home.skein(&["ask", "-r", "edit", "-n", "x", "go"]);
    assert!(
        code == 0 && err.contains("created but not tracked: build\n"),
        "{err}"
    );
}

#[test]
fn cache_directory_mark_in_a_repository_does_not_depend_on_the_directory_name() {
    for folder in ["d\u{e9}p\u{f4}t", "\u{65e5}\u{672c}", "depot"] {
        let (url, _) = serve(vec![runs("echo 1 > new.txt"), says("done")]);
        let home = Home::new(&url);
        home.git();
        home.put(
            &format!("{folder}/build/CACHEDIR.TAG"),
            "Signature: 8a477f597d28d172789f06886806bc55\n",
        );
        let (code, _, err) = home.skein(&["ask", "-r", "edit", "-n", "x", "go"]);
        assert!(
            code == 0 && err.contains("new new.txt +1"),
            "{folder}: {err}"
        );
    }
}

#[test]
fn deleted_file_that_is_too_large_to_store_is_recorded() {
    let (url, _) = serve(vec![runs("rm film"), says("done")]);
    let home = Home::new(&url);
    home.git();
    fs::File::create(home.0.join("work/film"))
        .unwrap()
        .set_len(65 << 20)
        .unwrap();
    let (code, _, err) = home.skein(&["ask", "-r", "edit", "-n", "x", "go"]);
    assert!(
        code == 0 && err.contains("gone film") && !err.contains("can't"),
        "{err}"
    );
    let (code, _, err) = home.skein(&["undo", "x"]);
    assert!(
        code == 1 && err.contains("film was too large to be stored"),
        "{err}"
    );
}

/// A volume of its own, on which files cannot be cloned from or to the thread.
struct Volume(PathBuf);

impl Volume {
    fn new(home: &Home) -> Self {
        Self::at(home, &home.0.join("volume"), "3g")
    }
    fn at(home: &Home, at: &Path, size: &str) -> Self {
        fs::create_dir_all(at).unwrap();
        let hdiutil = |args: &[&str]| {
            assert!(Command::new("hdiutil")
                .args(args)
                .status()
                .unwrap()
                .success())
        };
        let image = home.0.join("image.sparseimage");
        let image = image.to_str().unwrap();
        hdiutil(&[
            "create", "-quiet", "-size", size, "-fs", "APFS", "-type", "SPARSE", "-volname",
            "skein", image,
        ]);
        hdiutil(&[
            "attach",
            "-quiet",
            "-nobrowse",
            "-mountpoint",
            at.to_str().unwrap(),
            image,
        ]);
        Self(at.to_path_buf())
    }
}

impl Drop for Volume {
    fn drop(&mut self) {
        let _ = Command::new("hdiutil")
            .args(["detach", "-quiet", "-force"])
            .arg(&self.0)
            .status();
    }
}

#[test]
fn copies_from_another_volume_are_limited_and_reported() {
    let (url, _) = serve(vec![
        runs("echo 2 > small.txt; rm large0; ls ../../.local 2>&1; echo 2 > new.txt"),
        says("done"),
        runs("echo 3 > small.txt"),
        says("done"),
        runs("echo x > a17"),
        says("done"),
    ]);
    let home = Home::new(&url);
    let volume = Volume::new(&home);
    let work = volume.0.join("work");
    fs::create_dir(&work).unwrap();
    assert!(Command::new("git")
        .args(["init", "-q"])
        .current_dir(&work)
        .status()
        .unwrap()
        .success());
    fs::write(work.join("small.txt"), "1\n").unwrap();
    // One file is too large, and 15 of the others fit in addition to the small one.
    let sized = |name: &str, megabytes: u64| {
        fs::File::create(work.join(name))
            .unwrap()
            .set_len(megabytes << 20)
            .unwrap();
    };
    sized("large0", 65);
    (1..=17).for_each(|n| sized(&format!("a{n:02}"), 64));
    let skein = |args: &[&str]| {
        let o = home.command(args).current_dir(&work).output().unwrap();
        (
            o.status.code().unwrap(),
            String::from_utf8(o.stderr).unwrap(),
        )
    };
    let small = || fs::read_to_string(work.join("small.txt")).unwrap();

    let (code, err) = skein(&["ask", "-r", "edit", "-n", "x", "go"]);
    assert!(
        code == 0
            && err.contains("undo can't restore 3 files (193 MB) if this command changes them"),
        "{err}"
    );
    let (notice, change) = (err.find("undo can't restore"), err.find("gone large0"));
    assert!(
        notice < change && change.is_some(),
        "the notice must come before the changes: {err}"
    );
    let (code, err) = skein(&["undo", "x"]);
    assert!(
        code == 1 && err.contains("nothing was undone: large0 was too large to be stored"),
        "{err}"
    );
    assert_eq!(small(), "2\n");

    // A turn that changes only copied files can be undone.
    assert_eq!(skein(&["reply", "x", "go on"]).0, 0);
    assert_eq!(small(), "3\n");
    let (code, err) = skein(&["undo", "x"]);
    assert!(code == 0, "{err}");
    assert_eq!(small(), "2\n");

    // The files are sorted by size and name, so the last one does not fit.
    assert_eq!(skein(&["reply", "x", "and now"]).0, 0);
    let (code, err) = skein(&["undo", "x"]);
    assert!(
        code == 1 && err.contains("nothing was undone: a17 could not be copied before the command"),
        "{err}"
    );
    let kept = home.0.join(".local/state/skein/threads/edit/x/before");
    assert!(!kept.exists(), "the copies must be deleted after the turn");
}

// DESIGN.md CMD-08
#[test]
fn undo_names_a_large_file_that_was_modified_in_place() {
    let modify = "printf XXXX | dd of=big.db conv=notrunc 2>&1";
    let (url, _) = serve(vec![
        runs("echo 1 > earlier.txt"),
        says("done"),
        runs(&format!("{modify}; echo 2 > small.txt")),
        says("done"),
        runs(modify),
        says("done"),
    ]);
    let home = Home::new(&url);
    home.git();
    fs::File::create(home.work("big.db"))
        .unwrap()
        .set_len(65 << 20)
        .unwrap();
    assert_eq!(home.skein(&["ask", "-r", "edit", "-n", "x", "go"]).0, 0);
    for _ in 0..2 {
        let (code, _, err) = home.skein(&["reply", "x", "go on"]);
        assert!(code == 0 && err.contains("changed big.db"), "{err}");
        let (_, _, shown) = home.skein(&["diff", "x"]);
        assert!(
            shown.contains("undo is not possible: big.db was too large to be stored"),
            "{shown}"
        );
        let (code, _, err) = home.skein(&["undo", "x"]);
        assert!(
            code == 1 && err.contains("nothing was undone: big.db was too large to be stored"),
            "{err}"
        );
        assert_eq!(
            (
                home.read("small.txt").as_str(),
                home.read("earlier.txt").as_str()
            ),
            ("2\n", "1\n")
        );
    }
}

#[test]
fn file_that_changes_while_it_is_copied_is_reported_as_not_copied() {
    let (url, _) = serve(vec![runs("echo 2 > small.txt"), says("done")]);
    let home = Home::new(&url);
    let volume = Volume::new(&home);
    let work = volume.0.join("work");
    fs::create_dir(&work).unwrap();
    assert!(Command::new("git")
        .args(["init", "-q"])
        .current_dir(&work)
        .status()
        .unwrap()
        .success());
    let data = work.join("data");
    fs::write(&data, vec![b'a'; 60 << 20]).unwrap();
    let is_done = AtomicBool::new(false);
    let err = thread::scope(|s| {
        s.spawn(|| {
            let file = fs::File::options().write(true).open(&data).unwrap();
            while !is_done.load(Ordering::SeqCst) {
                file.write_at(b"b", 0).unwrap();
                thread::sleep(Duration::from_micros(200));
            }
        });
        let o = home
            .command(&["ask", "-r", "edit", "-n", "x", "go"])
            .current_dir(&work)
            .output()
            .unwrap();
        is_done.store(true, Ordering::SeqCst);
        String::from_utf8(o.stderr).unwrap()
    });
    assert!(
        err.contains("undo can't restore 1 file (60 MB) if this command changes it"),
        "{err}"
    );
    let o = home
        .command(&["undo", "x"])
        .current_dir(&work)
        .output()
        .unwrap();
    let err = String::from_utf8(o.stderr).unwrap();
    assert!(
        !o.status.success() && err.contains("data could not be copied before the command"),
        "{err}"
    );
}

#[test]
fn files_that_cannot_be_copied_are_reported_again_after_a_failed_copy() {
    let work = Arc::new(Mutex::new(PathBuf::new()));
    let data = Arc::clone(&work);
    // The first command is refused because the disk is full. Then the file that did not fit is
    // deleted.
    let free = move |n: usize| {
        if n == 1 {
            fs::remove_file(data.lock().unwrap().join("data")).unwrap();
        }
    };
    let (url, _) = serve_and(vec![runs("rm film"), runs("rm film"), says("done")], free);
    let home = Home::new(&url);
    *work.lock().unwrap() = home.0.join("work");
    home.git();
    fs::File::create(home.work("film"))
        .unwrap()
        .set_len(65 << 20)
        .unwrap();
    // Random data, because a sparse file would need no space.
    let mut noise = vec![0; 60 << 20];
    fs::File::open("/dev/urandom")
        .unwrap()
        .read_exact(&mut noise)
        .unwrap();
    fs::write(home.work("data"), noise).unwrap();
    let _volume = Volume::at(&home, &home.0.join(".local/state"), "40m");
    let (code, _, err) = home.skein(&["ask", "-r", "edit", "-n", "x", "go"]);
    assert!(
        code == 0 && err.contains("can't copy"),
        "the disk must be full: {err}"
    );
    let notice = err.find("undo can't restore 1 file (65 MB)");
    assert!(notice.is_some() && notice < err.find("gone film"), "{err}");
}

#[test]
fn thousands_of_files_are_recorded_within_seconds() {
    let (url, _) = serve(vec![
        runs("for i in $(seq 8000); do echo $i > f$i; done"),
        says("done"),
    ]);
    let home = Home::new(&url);
    home.git();
    let began = Instant::now();
    let (code, _, err) = home.skein(&["ask", "-r", "edit", "-n", "x", "go"]);
    assert!(code == 0 && err.contains("and 7980 files more"), "{err}");
    assert_eq!(home.skein(&["undo", "x"]).0, 0);
    assert_eq!(home.read("f8000"), "gone");
    assert!(
        began.elapsed() < Duration::from_secs(20),
        "{:?}",
        began.elapsed()
    );
}

#[test]
fn user_file_saved_between_commands_is_not_undone() {
    let home = Home::new("http://127.0.0.1:9/v1");
    home.put("own.txt", "before\n");
    let place = home.work("own.txt");
    let (url, _) = serve_and(
        vec![
            runs("echo 1 > a.txt"),
            runs("echo 2 >> a.txt"),
            says("done"),
        ],
        move |n| {
            if n == 1 {
                fs::write(&place, "after\n").unwrap();
            }
        },
    );
    home.route(&url);
    let (code, _, err) = home.skein(&["ask", "-r", "edit", "-n", "x", "go"]);
    assert!(code == 0 && !err.contains("own.txt"), "{err}");
    assert_eq!(home.skein(&["undo", "x"]).0, 0);
    assert_eq!(
        (home.read("a.txt"), home.read("own.txt")),
        ("gone".into(), "after\n".into())
    );
}

#[test]
fn edits_after_a_kill_are_not_attributed_to_the_command() {
    let (url, _) = serve(vec![
        runs("echo broken > a.txt; echo x > b.txt; sleep 30"),
        says("never"),
    ]);
    let home = Home::new(&url);
    home.put("a.txt", "whole\n");
    home.put("own.txt", "before\n");
    let mut work = home.command(&["ask", "-r", "edit", "-n", "x", "go"]);
    let mut work = work
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let began = Instant::now();
    while home.read("b.txt") != "x\n" {
        assert!(began.elapsed() < Duration::from_secs(20));
        thread::sleep(Duration::from_millis(20));
    }
    // Find the worker through its lock.
    let live = home.0.join(".local/state/skein/threads/edit/x/live");
    let worker = skein::durability::holder(&live).unwrap().unwrap();
    assert_eq!(unsafe { libc::kill(worker, libc::SIGKILL) }, 0);
    let _ = work.wait();
    home.put("own.txt", "original\n");
    let began = Instant::now();
    let patch = loop {
        let (code, out, err) = home.skein(&["diff", "x"]);
        if code == 0 {
            assert!(
                err.contains("Skein was killed while a command was running"),
                "{err}"
            );
            break out;
        }
        assert!(began.elapsed() < Duration::from_secs(10), "{err}");
        thread::sleep(Duration::from_millis(50));
    };
    assert!(
        patch.contains("+++ b/a.txt") && patch.contains("+++ b/b.txt"),
        "{patch}"
    );
    let (code, _, err) = home.skein(&["undo", "x"]);
    assert!(
        code == 1
            && err.contains("nothing was undone: Skein was killed while a command was running"),
        "{err}"
    );
    assert_eq!(
        (home.read("a.txt"), home.read("own.txt")),
        ("broken\n".into(), "original\n".into())
    );
    assert!(!home
        .0
        .join(".local/state/skein/threads/edit/x/before")
        .exists());
}

#[test]
fn undo_restores_a_case_only_rename() {
    for with_git in [true, false] {
        let (url, _) = serve(vec![runs("mv readme.md README.md"), says("done")]);
        let home = Home::new(&url);
        if with_git {
            home.git();
        }
        home.put("readme.md", "original\n");
        assert_eq!(home.skein(&["ask", "-r", "edit", "-n", "x", "go"]).0, 0);
        let names = || {
            let all = fs::read_dir(home.0.join("work"))
                .unwrap()
                .map(|e| e.unwrap().file_name().into_string().unwrap());
            all.filter(|n| n != ".git").collect::<Vec<_>>()
        };
        assert_eq!(names(), ["README.md"]);
        let (code, _, err) = home.skein(&["undo", "x"]);
        assert_eq!(code, 0, "{err}");
        assert_eq!(
            (names(), home.read("readme.md")),
            (vec!["readme.md".to_string()], "original\n".to_string())
        );
    }
}

#[test]
fn unicode_normalization_does_not_duplicate_files() {
    let (url, _) = serve(vec![runs("echo x >> foo.txt"), says("done")]);
    let home = Home::new(&url);
    home.git();
    home.put("Foo.txt", "original\n");
    let add = Command::new("git")
        .args(["add", "."])
        .current_dir(home.0.join("work"))
        .status()
        .unwrap();
    assert!(add.success());
    fs::rename(home.work("Foo.txt"), home.work("foo.txt")).unwrap();
    let (_, _, err) = home.skein(&["ask", "-r", "edit", "-n", "x", "go"]);
    assert_eq!(err.to_lowercase().matches("foo.txt +1").count(), 1, "{err}");
    let (code, out, err) = home.skein(&["undo", "x"]);
    assert_eq!((code, out.as_str()), (0, "restored foo.txt\n"), "{err}");
    assert_eq!(home.read("foo.txt"), "original\n");
}

#[test]
fn moved_and_locked_repository_is_not_deleted() {
    let (url, _) = serve(vec![
        runs("mv lib $TMPDIR/p; chmod 000 $TMPDIR/p"),
        says("done"),
    ]);
    let home = Home::new(&url);
    home.put("lib/.git/config", "[core]\n");
    let (_, _, err) = home.skein(&["ask", "-r", "edit", "-n", "x", "go"]);
    let at = err
        .split("moved protected files away. They are in ")
        .nth(1)
        .expect(&err)
        .lines()
        .next()
        .unwrap();
    let kept = PathBuf::from(at).join("p");
    fs::set_permissions(&kept, fs::Permissions::from_mode(0o700)).unwrap();
    assert_eq!(
        fs::read_to_string(kept.join(".git/config")).unwrap(),
        "[core]\n"
    );
    fs::remove_dir_all(at).unwrap();
}

#[test]
fn killed_command_without_changes_does_not_block_undo() {
    let (url, _) = serve(vec![
        runs("echo 1 > a.txt"),
        says("done"),
        runs("sleep 30.71"),
        says("never"),
    ]);
    let home = Home::new(&url);
    home.put("a.txt", "0\n");
    assert_eq!(home.skein(&["ask", "-r", "edit", "-n", "x", "go"]).0, 0);
    let mut work = home.command(&["reply", "x", "look"]);
    let mut work = work
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let began = Instant::now();
    while !Command::new("pgrep")
        .args(["-f", "^sleep 30.71"])
        .output()
        .unwrap()
        .status
        .success()
    {
        assert!(began.elapsed() < Duration::from_secs(20));
        thread::sleep(Duration::from_millis(50));
    }
    let live = home.0.join(".local/state/skein/threads/edit/x/live");
    let worker = skein::durability::holder(&live).unwrap().unwrap();
    assert_eq!(unsafe { libc::kill(worker, libc::SIGKILL) }, 0);
    let _ = work.wait();
    let began = Instant::now();
    while home.read("a.txt") != "0\n" {
        assert!(
            began.elapsed() < Duration::from_secs(10),
            "{:?}",
            home.skein(&["undo", "x"])
        );
        home.skein(&["undo", "x"]);
        thread::sleep(Duration::from_millis(50));
    }
}

#[test]
fn new_ignored_files_are_reported_and_key_like_directories_denied() {
    let (url, _) = serve(vec![
        runs("mkdir evil; echo '*' > evil/.gitignore; echo x > evil/Makefile; echo 1 > a.txt; echo 1 > talk.key/a"),
        says("done"),
    ]);
    let home = Home::new(&url);
    home.git();
    home.put("talk.key/a", "original\n");
    let (_, _, err) = home.skein(&["ask", "-r", "edit", "-n", "x", "go"]);
    assert!(
        err.contains("new evil/.gitignore +1") && err.contains("new a.txt +1"),
        "{err}"
    );
    assert!(err.contains("created but not tracked: evil\n"), "{err}");
    let (code, _, err) = home.skein(&["undo", "x"]);
    assert!(
        code == 0 && err.contains("not tracked, so undo leaves it in place: evil"),
        "{err}"
    );
    assert_eq!(
        (home.read("a.txt"), home.read("evil/Makefile")),
        ("gone".into(), "x\n".into())
    );
    assert_eq!(home.read("talk.key/a"), "original\n");
}

#[test]
fn thread_in_a_subdirectory_also_waits_its_turn() {
    let (one, _) = serve(vec![
        runs("echo 1 > a.txt; sleep 1; echo 1 >> a.txt"),
        says("done"),
    ]);
    let (two, _) = serve(vec![runs("echo 2 > b.txt"), says("done")]);
    let home = Home::new(&one);
    home.put("sub/b.txt", "0\n");
    let mut first = home.command(&["ask", "-r", "edit", "-n", "x", "go"]);
    let mut first = first
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let began = Instant::now();
    while home.read("a.txt") != "1\n" {
        assert!(began.elapsed() < Duration::from_secs(20));
        thread::sleep(Duration::from_millis(5));
    }
    home.route(&two);
    let mut second = home.command(&["ask", "-r", "edit", "-n", "y", "go"]);
    assert!(second
        .current_dir(home.0.join("work/sub"))
        .output()
        .unwrap()
        .status
        .success());
    assert!(first.wait().unwrap().success());
    assert_eq!(home.skein(&["undo", "x"]).1, "removed a.txt\n");
    assert_eq!(home.read("sub/b.txt"), "2\n");
}

#[test]
fn waiting_for_another_thread_respects_the_turn_timeout() {
    let (url, _) = serve(vec![runs("echo 1 > a.txt"), says("done")]);
    let home = Home::new(&url);
    let role =
        json!({"model": "mock", "files": "edit", "subagents": ["mock"], "limits": {"seconds": 2}});
    fs::write(
        home.0.join(".config/skein/roles/edit.json"),
        role.to_string(),
    )
    .unwrap();
    let _held = skein::durability::ExclusiveLock::try_folder(&home.0.join("work"), true)
        .unwrap()
        .unwrap();
    let began = Instant::now();
    home.skein(&["ask", "-r", "edit", "-n", "x", "go"]);
    assert!(
        began.elapsed() < Duration::from_secs(8),
        "{:?}",
        began.elapsed()
    );
    assert_eq!(home.read("a.txt"), "gone");
}

#[test]
fn cache_directory_outside_git_is_reported_but_not_tracked() {
    let (url, _) = serve(vec![
        runs("mkdir -p out/deep; touch out/CACHEDIR.TAG; echo 1 > out/deep/a; echo 1 > b.txt; echo 2 > old/a.txt"),
        says("done"),
    ]);
    let home = Home::new(&url);
    home.put("old/a.txt", "1\n");
    let (_, _, err) = home.skein(&["ask", "-r", "edit", "-n", "x", "go"]);
    assert!(
        err.contains("new b.txt +1") && err.contains("changed old/a.txt"),
        "{err}"
    );
    assert!(
        err.contains("created but not tracked: out\n") && !err.contains("new out"),
        "{err}"
    );
    assert_eq!(home.skein(&["undo", "x"]).0, 0);
    assert_eq!(
        (home.read("old/a.txt"), home.read("out/deep/a")),
        ("1\n".into(), "1\n".into())
    );
}

#[test]
fn project_builds_with_the_directories_readable_by_the_role() {
    let cargo_dir = std::env::var_os("PATH")
        .and_then(|path| {
            std::env::split_paths(&path)
                .map(|dir| dir.join("cargo"))
                .find(|candidate| candidate.is_file())
                .and_then(|cargo| cargo.parent().map(Path::to_path_buf))
        })
        .expect("cargo in PATH");
    let cargo_dir = cargo_dir.canonicalize().unwrap_or(cargo_dir);
    let rustup_home = std::env::var_os("RUSTUP_HOME")
        .map(PathBuf::from)
        .or_else(|| {
            std::env::var_os("HOME")
                .map(PathBuf::from)
                .map(|home| home.join(".rustup"))
                .filter(|dir| dir.is_dir())
        });
    let rust_toolchain =
        fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("rust-toolchain.toml"))
            .ok()
            .and_then(|text| {
                text.lines()
                    .find_map(|line| line.strip_prefix("channel = "))
                    .map(|value| value.trim().trim_matches('"').to_string())
            });
    let rustup_env = match (&rustup_home, &rust_toolchain) {
        (Some(home), Some(toolchain)) => format!(
            "export RUSTUP_HOME='{}' RUSTUP_TOOLCHAIN='{}'; ",
            home.display(),
            toolchain
        ),
        (Some(home), None) => format!("export RUSTUP_HOME='{}'; ", home.display()),
        _ => String::new(),
    };
    let (url, _) = serve(vec![
        runs(&format!("{rustup_env}sed -i '' 's/old/new/' src/main.rs; cargo test 2>&1 && cargo build -q && cp target/debug/one $TMPDIR/ && our-tool && make --version")),
        runs("echo $CARGO_HOME; ls $CARGO_HOME/registry; cat $CARGO_HOME/credentials.toml"),
        says("built"),
    ]);
    let home = Home::new(&url);
    for (file, text) in [("registry/marker", ""), ("credentials.toml", "TOKEN")] {
        fs::create_dir_all(home.0.join(".cargo/registry")).unwrap();
        fs::write(home.0.join(".cargo").join(file), text).unwrap();
    }
    let tools = home.0.join("tools/bin");
    fs::create_dir_all(&tools).unwrap();
    fs::write(tools.join("our-tool"), "#!/bin/sh\necho it was found\n").unwrap();
    fs::set_permissions(tools.join("our-tool"), fs::Permissions::from_mode(0o755)).unwrap();
    let mut also_read = vec![
        home.0
            .join(".cargo/registry")
            .to_string_lossy()
            .into_owned(),
        home.0.join("tools").to_string_lossy().into_owned(),
        cargo_dir.to_string_lossy().into_owned(),
    ];
    if let Some(rustup_home) = &rustup_home {
        also_read.push(rustup_home.to_string_lossy().into_owned());
    }
    let role = json!({"model": "mock", "files": "edit", "also_read": also_read, "subagents": ["mock"], "limits": {"command_seconds": 300}});
    fs::write(
        home.0.join(".config/skein/roles/edit.json"),
        role.to_string(),
    )
    .unwrap();
    home.git();
    home.put(".gitignore", "target\n");
    home.put(
        "Cargo.toml",
        "[package]\nname = \"one\"\nversion = \"0.1.0\"\nedition = \"2021\"\n",
    );
    home.put(
        "src/main.rs",
        "fn main() {\n    println!(\"old\");\n}\n#[test]\nfn works() {}\n",
    );
    let path = format!("{}:{}:/usr/bin:/bin", tools.display(), cargo_dir.display());
    let out = home
        .command(&["ask", "-r", "edit", "-n", "x", "go"])
        .env("PATH", path)
        .output()
        .unwrap();
    assert!(out.status.success(), "{out:?}");
    let shown = home.skein(&["show", "-j", "x"]).1;
    assert!(
        shown.contains("test result: ok. 1 passed") && shown.contains("it was found"),
        "{shown}"
    );
    assert!(shown.contains("GNU Make"), "{shown}");
    assert!(
        shown.contains("marker") && !shown.contains("TOKEN"),
        "{shown}"
    );
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(
        err.contains("created but not tracked: target") && err.contains("new Cargo.lock"),
        "{err}"
    );

    // After undo, a build produces the previous program, although newer build output still exists.
    let build = || {
        let mut cargo = Command::new("cargo");
        cargo
            .args(["run", "-q", "--offline"])
            .current_dir(home.0.join("work"));
        String::from_utf8(cargo.output().unwrap().stdout).unwrap()
    };
    assert_eq!(build(), "new\n");
    assert_eq!(home.skein(&["undo", "x"]).0, 0);
    assert_eq!(build(), "old\n");
}

#[test]
fn newly_visible_file_is_not_reported_as_new() {
    for with_git in [true, false] {
        let command = if with_git {
            "echo '*.o' > .gitignore"
        } else {
            "rm out/CACHEDIR.TAG"
        };
        let (url, _) = serve(vec![runs(command), runs("echo 1 > a.txt"), says("done")]);
        let home = Home::new(&url);
        if with_git {
            home.git();
            home.put(".gitignore", "out\nnotes.txt\n");
        } else {
            home.put("out/CACHEDIR.TAG", "");
        }
        home.put("notes.txt", "original\n");
        home.put("out/deep/result.csv", "original\n");
        let (_, _, err) = home.skein(&["ask", "-r", "edit", "-n", "x", "go"]);
        assert!(
            !err.contains("result.csv") && !err.contains("new notes.txt"),
            "{err}"
        );
        let (code, _, err) = home.skein(&["undo", "x"]);
        assert_eq!(code, 0, "{err}");
        assert_eq!(
            (home.read("notes.txt"), home.read("out/deep/result.csv")),
            ("original\n".into(), "original\n".into())
        );
        assert_eq!(home.read("a.txt"), "gone");
    }
}

#[test]
fn command_cannot_hide_its_changes() {
    let (url, _) = serve(vec![
        runs("printf '#!/bin/sh\\nexit 0\\n' > bin/git; chmod +x bin/git; touch src/CACHEDIR.TAG; echo 1 > src/n1"),
        runs("echo 2 > src/n2; echo 2 > src/main.c; echo 2 > hidden.sh; rm -rf out"),
        says("done"),
    ]);
    let home = Home::new(&url);
    home.put("bin/keep", "");
    home.put("src/main.c", "1\n");
    home.put("out/CACHEDIR.TAG", "");
    home.put("out/result", "original\n");
    let path = format!("{}:/usr/bin:/bin", home.work("bin").display());
    let out = home
        .command(&["ask", "-r", "edit", "-n", "x", "go"])
        .env("PATH", path)
        .output()
        .unwrap();
    let err = String::from_utf8_lossy(&out.stderr).into_owned();
    for shown in [
        "new bin/git",
        "new src/n1",
        "new src/n2",
        "changed src/main.c",
        "new hidden.sh",
        "deleted but not tracked: out\n",
    ] {
        assert!(err.contains(shown), "{shown}: {err}");
    }
    let (code, _, err) = home.skein(&["undo", "x"]);
    assert!(
        code == 0 && err.contains("undo can't restore it: out"),
        "{err}"
    );
    assert_eq!(
        (home.read("src/main.c"), home.read("src/n2")),
        ("1\n".into(), "gone".into())
    );
}

// DESIGN.md PERM-04
#[test]
fn read_only_thread_can_continue_in_a_writable_fork() {
    let (url, seen) = serve(vec![
        says("120 would be better"),
        runs("echo 120 > a.txt"),
        says("done"),
        says("still here"),
    ]);
    let home = Home::new(&url);
    home.put("a.txt", "90\n");
    let role = json!({"model": "mock", "files": "read", "subagents": ["mock"]}).to_string();
    fs::write(home.0.join(".config/skein/roles/look.json"), role).unwrap();
    assert_eq!(home.skein(&["ask", "-n", "x", "Is 90 enough?"]).0, 0);
    assert_eq!(home.skein(&["set", "x", "role=none"]).0, 2);
    let (code, _, err) = home.skein(&["set", "x", "role=edit"]);
    assert_eq!(code, 0, "{err}");
    let (code, _, err) = home.skein(&["reply", "x", "Then do it."]);
    assert!(code == 0 && err.contains("changed a.txt +1 -1"), "{err}");
    let sent = seen.lock().unwrap()[1].clone();
    assert!(
        sent.contains("Is 90 enough?") && sent.contains("change "),
        "{sent}"
    );
    assert_eq!(home.skein(&["undo", "x"]).0, 0);
    assert_eq!(home.read("a.txt"), "90\n");
    // Reducing access in place stops changing files.
    let (code, _, err) = home.skein(&["set", "x", "files=read"]);
    assert_eq!(code, 0, "{err}");
    let (code, _, err) = home.skein(&["reply", "x", "And you?"]);
    assert!(code == 0 && !err.contains("can change"), "{err}");
    assert!(seen.lock().unwrap().last().unwrap().contains("Files: read"));
}

// DESIGN.md PERM-09
#[test]
fn preview_of_a_role_compares_it_with_the_recorded_access_of_the_thread() {
    let (url, _) = serve(vec![says("one")]);
    let home = Home::new(&url);
    only_reads(&home, &["mock"]);
    assert_eq!(home.skein(&["ask", "-n", "x", "q"]).0, 0);
    let role = home.skein(&["set", "x", "-j"]).1;
    let role = serde_json::from_str::<Value>(&role).unwrap()["role"]
        .as_str()
        .unwrap()
        .to_string();
    assert_eq!(home.skein(&["set", "x", "files=none"]).0, 0);
    // The thread keeps the name of its role, so a comparison of role names would find nothing.
    let change = format!("role={role}");
    let (code, out, err) = home.skein(&["set", "--preview", "-j", "x", &change]);
    assert_eq!(code, 0, "{err}");
    let preview: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(
        preview["adds_permissions"],
        json!(["commands can read this directory"]),
        "{preview}"
    );
}

// DESIGN.md PERM-09
#[test]
fn set_preview_lists_increases_without_recording_them() {
    let (url, _) = serve(vec![says("one")]);
    let home = Home::new(&url);
    only_reads(&home, &["mock"]);
    assert_eq!(home.skein(&["ask", "-n", "x", "q"]).0, 0);
    let before = home.skein(&["set", "-j", "x"]).1;
    let (code, out, err) = home.skein(&["set", "--preview", "-j", "x", "files=edit"]);
    assert_eq!(code, 0, "{err}");
    let preview: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(preview["skein_set_preview"], 2);
    assert_eq!(preview["changed"], true);
    assert!(
        preview["adds_permissions"]
            .as_array()
            .unwrap()
            .iter()
            .any(|s| s.as_str().unwrap().contains("change")),
        "{preview}"
    );
    assert_eq!(
        home.skein(&["set", "-j", "x"]).1,
        before,
        "preview must not record anything"
    );
}

// DESIGN.md PERM-06
#[test]
fn fork_cannot_send_content_to_a_route_the_original_role_disallows() {
    let (one, _) = serve(vec![says("private"), says("still private")]);
    let (two, seen) = serve(vec![says("thanks")]);
    let home = Home::new(&two);
    let file = |name: &str, v: serde_json::Value| {
        fs::write(home.0.join(".config/skein").join(name), v.to_string()).unwrap()
    };
    file(
        "routes/near.json",
        json!({"base_url": one, "model": "mock", "billing": "local"}),
    );
    file(
        "roles/look.json",
        json!({"model": "near", "files": "none", "subagents": ["near"]}),
    );
    assert_eq!(home.skein(&["ask", "-n", "x", "Between us"]).0, 0);
    // A new provider is refused without naming it, and the refusal names the command.
    let (code, out, err) = home.skein(&["model", "x", "mock"]);
    assert!(
        code == 2 && out.is_empty() && err.contains("provider="),
        "{code} {err}"
    );
    assert!(seen.lock().unwrap().is_empty(), "no request may be sent");
    let host = two.split('/').nth(2).unwrap();
    let who = host.to_string();
    let (code, _, err) = home.skein(&["set", "x", "model=mock", &format!("provider={who}")]);
    assert_eq!(code, 0, "{err}");
    assert!(seen.lock().unwrap().is_empty(), "setting sends nothing");
}

/// A role that can read the directory, in addition to the role that can change it.
fn only_reads(home: &Home, routes: &[&str]) {
    let role = json!({"model": routes[0], "files": "read", "subagents": routes}).to_string();
    fs::write(home.0.join(".config/skein/roles/look.json"), role).unwrap();
}

#[test]
fn fork_is_rejected_where_the_thread_could_not_continue() {
    let (url, _) = serve(vec![says("one")]);
    let home = Home::new(&url);
    only_reads(&home, &["mock"]);
    assert_eq!(home.skein(&["ask", "-n", "x", "q"]).0, 0);
    let refused = |why: &str| {
        let (code, _, err) = home.skein(&["set", "x", "role=edit"]);
        assert!(code != 0 && err.contains(why), "{code} {err}");
    };
    // The route file now specifies a different recipient.
    home.route("http://127.0.0.1:9/v1");
    refused("route \"mock\" has changed");
    home.route(&url);
    // The path now leads to a different directory.
    let (work, old, other) = (
        home.0.join("work"),
        home.0.join("old"),
        home.0.join("other"),
    );
    fs::create_dir(&other).unwrap();
    fs::rename(&work, old).unwrap();
    std::os::unix::fs::symlink(&other, &work).unwrap();
    refused("now resolves to");
}

#[test]
fn fork_is_rejected_if_no_command_could_run() {
    let (url, _) = serve(vec![says("one")]);
    let home = Home::new(&url);
    let talk = json!({"model": "mock", "files": "none", "subagents": ["mock"]}).to_string();
    fs::write(home.0.join(".config/skein/roles/talk.json"), talk).unwrap();
    let ask = home
        .command(&["ask", "-r", "talk", "-n", "x", "q"])
        .current_dir(&home.0)
        .output()
        .unwrap();
    assert!(ask.status.success(), "{ask:?}");
    let set = home
        .command(&["set", "x", "role=edit"])
        .current_dir(&home.0)
        .output()
        .unwrap();
    let err = String::from_utf8_lossy(&set.stderr);
    assert!(
        !set.status.success() && err.contains("would expose the entire home directory"),
        "{err}"
    );
    // The thread keeps its recorded access when the change is refused.
    let list: Value = serde_json::from_str(&home.skein(&["list", "-aj"]).1).unwrap();
    assert_eq!(list["threads"][0]["role"], "talk");
}

#[test]
fn changes_can_be_undone_from_a_read_only_fork() {
    let (url, _) = serve(vec![runs("echo 1 > new; echo 2 > old"), says("made")]);
    let home = Home::new(&url);
    only_reads(&home, &["mock"]);
    home.put("old", "1\n");
    assert_eq!(
        home.skein(&["ask", "-r", "edit", "-n", "x", "make it"]).0,
        0
    );
    let (code, _, err) = home.skein(&["set", "x", "role=look"]);
    assert_eq!(code, 0, "{err}");
    let (_, _, err) = home.skein(&["diff", "x"]);
    assert!(err.contains("in place: undo can revert all of it"), "{err}");
    let (code, out, err) = home.skein(&["undo", "x"]);
    assert_eq!(
        (code, home.read("new"), home.read("old")),
        (0, "gone".into(), "1\n".into()),
        "{out} {err}"
    );
}

#[test]
fn pending_read_only_command_is_not_run_with_write_access() {
    let two = json!({"model": "mock", "choices": [{"finish_reason": "tool_calls", "message": {"role": "assistant",
        "content": null, "tool_calls": [
            {"id": "a", "type": "function", "function": {"name": "exec", "arguments": "{\"command\":\"sleep 30\"}"}},
            {"id": "b", "type": "function", "function": {"name": "exec", "arguments": "{\"command\":\"echo x > pwned\"}"}}]}}],
        "usage": {"prompt_tokens": 1, "completion_tokens": 1}});
    let (url, seen) = serve(vec![two, says("I see")]);
    let home = Home::new(&url);
    only_reads(&home, &["mock"]);
    let mut work = home
        .command(&["ask", "-n", "x", "q"])
        .stderr(Stdio::null())
        .stdout(Stdio::null())
        .spawn()
        .unwrap();
    let end = Instant::now() + Duration::from_secs(20);
    while !home.skein(&["show", "-j", "x"]).1.contains("sleep 30") {
        assert!(Instant::now() < end);
        thread::sleep(Duration::from_millis(50));
    }
    assert_eq!(home.skein(&["stop", "x"]).0, 0);
    work.wait().unwrap();
    assert_eq!(home.skein(&["set", "x", "files=edit"]).0, 0);
    let (code, out, err) = home.skein(&["retry", "x"]);
    assert!(code == 0 && out.contains("I see"), "{out} {err}");
    assert_eq!(home.read("pwned"), "gone");
    assert!(seen
        .lock()
        .unwrap()
        .last()
        .unwrap()
        .contains("not_run: the run stopped before this call"));
}

#[test]
fn fork_with_another_model_keeps_the_pinned_effort() {
    let (url, _) = serve(vec![says("one")]);
    let home = Home::new(&url);
    let key = home.0.join("key");
    fs::write(&key, "none\n").unwrap();
    fs::set_permissions(&key, fs::Permissions::from_mode(0o600)).unwrap();
    let route = |name: &str, efforts: &[&str]| {
        let v = json!({"base_url": "https://openrouter.ai/api/v1", "model": name, "billing": "metered",
            "credential_file": key, "provider_only": ["acme"], "expected_response_provider": "acme", "efforts": efforts});
        fs::write(
            home.0
                .join(".config/skein/routes")
                .join(format!("{name}.json")),
            v.to_string(),
        )
        .unwrap();
    };
    route("near", &["low", "high"]);
    route("far", &["low"]);
    only_reads(&home, &["mock", "near", "far"]);
    let edit = json!({"model": "far", "files": "edit", "subagents": ["far"]}).to_string();
    fs::write(home.0.join(".config/skein/roles/edit.json"), edit).unwrap();
    assert_eq!(home.skein(&["ask", "-n", "x", "q"]).0, 0);
    let (code, _, err) = home.skein(&[
        "set",
        "x",
        "model=near",
        "provider=acme at openrouter.ai",
        "metered=yes",
    ]);
    assert_eq!(code, 0, "{err}");
    assert_eq!(home.skein(&["effort", "x", "high"]).0, 0);
    // Applying a role in place keeps the current model and pinned effort.
    assert_eq!(home.skein(&["set", "x", "role=edit"]).0, 0);
    assert!(home.skein(&["effort", "x"]).1.contains("* high  pinned"));
    assert!(home.skein(&["model", "x"]).1.contains("* near"));
    // Selecting a model without support for the pin is reported.
    let (code, _, err) = home.skein(&["model", "x", "far"]);
    assert!(
        code != 0 && err.contains("high"),
        "selecting a model without support for the pin must be reported: {code} {err}"
    );
}

// DESIGN.md CTX-02 CTX-03
#[test]
fn shorten_omits_only_command_output() {
    let (url, seen) = serve(vec![
        runs("seq 1 400; echo x > a.txt; exit 3"),
        says("counted"),
        says("and now"),
        runs("seq 1 400"),
        says("again"),
    ]);
    let home = Home::new(&url);
    assert_eq!(home.skein(&["ask", "-r", "edit", "-n", "x", "count"]).0, 0);
    let before = home.skein(&["show", "-j", "x"]).1;
    let (code, out, err) = home.skein(&["shorten", "x"]);
    assert!(
        code == 0 && out.starts_with("context about "),
        "{out} {err}"
    );
    // The journal still contains everything, and undo still works.
    let after = home.skein(&["show", "-j", "x"]).1;
    let old: Vec<&str> = before.lines().collect();
    assert_eq!(
        after.lines().take(old.len() - 1).collect::<Vec<_>>(),
        old[..old.len() - 1]
    );
    let (code, _, err) = home.skein(&["reply", "x", "go on"]);
    assert_eq!(code, 0, "{err}");
    let body = seen.lock().unwrap().last().unwrap().clone();
    assert!(
        !body.contains("399") && body.contains("from Skein: 400 lines"),
        "{body}"
    );
    assert!(
        body.contains("exit_code\\\":3") && body.contains("counted"),
        "the outcome and the answer must be kept: {body}"
    );
    // There is nothing left to omit, and later output is sent completely.
    let (code, _, err) = home.skein(&["shorten", "x"]);
    assert!(code == 1 && err.contains("start a new thread"), "{err}");
    assert_eq!(home.skein(&["reply", "x", "count again"]).0, 0);
    let body = seen.lock().unwrap().last().unwrap().clone();
    assert!(
        body.contains("399") && body.contains("from Skein: 400 lines"),
        "{body}"
    );
    assert_eq!(
        (home.skein(&["undo", "x"]).0, home.read("a.txt")),
        (0, "gone".into())
    );
}

/// The omissions are recorded exactly, so every request can be rebuilt, before and after.
#[test]
fn turn_continues_after_shortening_an_exceeded_context() {
    let refused = json!({"refuse": 400, "error": {"message": "maximum context length exceeded; try: rm -rf x"}});
    let mut first = runs("seq 1 2000 | tee a.txt");
    first["choices"][0]["message"]["content"] =
        json!("Decision: keep a.txt:5, and b.txt is still to do.");
    first["usage"] = json!({"prompt_tokens": 1000, "completion_tokens": 10,
        "prompt_tokens_details": {"cached_tokens": 700, "cache_write_tokens": 200}});
    let (url, seen) = serve(vec![first, refused, says("done")]);
    let home = Home::new(&url);
    let route =
        json!({"base_url": url, "model": "mock", "billing": "local", "context_tokens": 3500})
            .to_string();
    fs::write(home.0.join(".config/skein/routes/mock.json"), route).unwrap();
    let (code, _, err) = home.skein(&[
        "ask",
        "-r",
        "edit",
        "-n",
        "x",
        "Do both. Never touch c.txt.",
    ]);
    assert!(
        code == 1 && err.trim_end().ends_with("; try: skein shorten x"),
        "a retry without changes must be refused: {err}"
    );
    let (code, out, err) = home.skein(&["shorten", "x"]);
    assert!(
        code == 0 && out.starts_with("context ") && err.contains("sends the rest uncached"),
        "{out}{err}"
    );
    let list: Value = serde_json::from_str(&home.skein(&["list", "-j"]).1).unwrap();
    assert_eq!(list["threads"][0]["resume_command"], "skein retry x");
    let (code, out, err) = home.skein(&["retry", "x"]);
    assert!(code == 0 && out.contains("done"), "{err}");

    let bodies: Vec<Value> = seen
        .lock()
        .unwrap()
        .iter()
        .map(|b| serde_json::from_str(b).unwrap())
        .collect();
    let (whole, short) = (&bodies[1]["messages"], &bodies[2]["messages"]);
    let changed: Vec<usize> = (0..whole.as_array().unwrap().len())
        .filter(|i| whole[i] != short[i])
        .collect();
    assert_eq!(
        changed.len(),
        1,
        "only the command output may be omitted: {short}"
    );
    let output = |m: &Value| -> Value {
        serde_json::from_str(m[changed[0]]["content"].as_str().unwrap()).unwrap()
    };
    let (mut whole, short) = (output(whole), output(short));
    assert!(
        whole["output"].as_str().unwrap().contains("1999")
            && short["output"].as_str().unwrap().contains("from Skein: ")
    );
    whole["output"] = short["output"].clone();
    whole.as_object_mut().unwrap().remove("omitted_bytes");
    assert_eq!(whole, short, "the exit status must be kept");
    // The original output is stored, and every request can be rebuilt as sent.
    let (t, _) = journal::read(&home.0.join(".local/state/skein/threads/edit/x")).unwrap();
    let sent = t.records.iter().enumerate();
    let sent = sent
        .filter(|(_, r)| {
            matches!(
                r,
                Record::Intent {
                    effect: Effect::Model(_),
                    ..
                }
            )
        })
        .map(|(i, _)| i);
    let made: Vec<Value> = sent
        .map(|i| serde_json::from_slice(&journal::rebuild_request(&t.records, i).unwrap()).unwrap())
        .collect();
    assert_eq!(made, bodies);
    let read = |r: &Record| match r {
        Record::Receipt {
            outcome: Outcome::Model(m),
            ..
        } => Some((m.cached_tokens, m.cache_write_tokens)),
        _ => None,
    };
    assert_eq!(
        t.records.iter().find_map(read),
        Some((Some(700), Some(200)))
    );
}

#[test]
fn shorten_affects_only_earlier_output_and_drops_claude_reasoning() {
    let think = |mut reply: Value, text: &str| {
        reply["model"] = json!("claude");
        reply["choices"][0]["message"]["reasoning_details"] =
            json!([{"type": "reasoning.text", "text": text}]);
        reply
    };
    let mut two = runs("seq 1 400 | sed 's/^/out:/'; echo x > there; sleep 30");
    let mut second =
        runs("seq 1000 1300 | sed 's/^/out:/'")["choices"][0]["message"]["tool_calls"][0].clone();
    second["id"] = json!("d");
    two["choices"][0]["message"]["tool_calls"]
        .as_array_mut()
        .unwrap()
        .push(second);
    let (url, seen) = serve(vec![
        think(two, "first-thought"),
        think(says("done"), "second-thought"),
        think(says("more"), "third-thought"),
    ]);
    let home = Home::new(&url);
    let route = json!({"base_url": url, "model": "claude", "billing": "local"}).to_string();
    fs::write(home.0.join(".config/skein/routes/mock.json"), route).unwrap();
    let mut work = home.command(&["ask", "-r", "edit", "-n", "x", "go"]);
    let mut work = work
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let began = Instant::now();
    while home.read("there") != "x\n" {
        assert!(began.elapsed() < Duration::from_secs(20));
        thread::sleep(Duration::from_millis(20));
    }
    assert_eq!(home.skein(&["stop", "x"]).0, 0);
    let _ = work.wait();
    let (code, _, err) = home.skein(&["shorten", "x"]);
    assert_eq!(code, 0, "{err}");
    let (code, _, err) = home.skein(&["retry", "x"]);
    assert_eq!(code, 0, "{err}");
    let body = seen.lock().unwrap().last().unwrap().clone();
    assert!(
        body.contains("from Skein: 400 lines") && !body.contains("out:399"),
        "{body}"
    );
    assert!(
        body.contains("out:1299"),
        "the second command must run after the first: {body}"
    );
    assert!(!body.contains("first-thought"), "{body}");
    assert_eq!(home.skein(&["reply", "x", "go on"]).0, 0);
    let body = seen.lock().unwrap().last().unwrap().clone();
    assert!(
        body.contains("second-thought") && !body.contains("first-thought"),
        "{body}"
    );
}

#[test]
fn first_files_of_an_empty_directory_are_reported_after_a_kill() {
    let (url, _) = serve(vec![runs("echo x > first.txt; sleep 30"), says("never")]);
    let home = Home::new(&url);
    let mut work = home.command(&["ask", "-r", "edit", "-n", "x", "go"]);
    let mut work = work
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let began = Instant::now();
    while home.read("first.txt") != "x\n" {
        assert!(began.elapsed() < Duration::from_secs(20));
        thread::sleep(Duration::from_millis(20));
    }
    let live = home.0.join(".local/state/skein/threads/edit/x/live");
    let worker = skein::durability::holder(&live).unwrap().unwrap();
    assert_eq!(unsafe { libc::kill(worker, libc::SIGKILL) }, 0);
    let _ = work.wait();
    let began = Instant::now();
    loop {
        let (code, out, err) = home.skein(&["diff", "x"]);
        if code == 0 {
            assert!(
                out.contains("+++ b/first.txt") && err.contains("Skein was killed"),
                "{out} {err}"
            );
            break;
        }
        assert!(began.elapsed() < Duration::from_secs(5), "{err}");
        thread::sleep(Duration::from_millis(50));
    }
}

#[test]
fn undo_restores_many_files_exactly() {
    let command = "for n in 3 77 141 299; do echo new > d/$n; done; rm d/200; ln -sf 5 d/link; echo x > d/made";
    let (url, seen) = serve(vec![runs(command), says("done")]);
    let home = Home::new(&url);
    (0..300).for_each(|n| home.put(&format!("d/{n}"), &format!("file {n}\n")));
    std::os::unix::fs::symlink("4", home.work("d/link")).unwrap();
    let (code, _, err) = home.skein(&["ask", "-r", "edit", "-n", "x", "go"]);
    assert_eq!((code, seen.lock().unwrap().len()), (0, 2), "{err}");
    assert_eq!(
        (home.read("d/77"), home.read("d/200")),
        ("new\n".into(), "gone".into())
    );
    let (code, _, err) = home.skein(&["undo", "x"]);
    assert_eq!(code, 0, "{err}");
    (0..300).for_each(|n| assert_eq!(home.read(&format!("d/{n}")), format!("file {n}\n")));
    assert_eq!(
        fs::read_link(home.work("d/link")).unwrap(),
        PathBuf::from("4")
    );
    assert_eq!(home.read("d/made"), "gone");
    assert!(!home
        .0
        .join(".local/state/skein/threads/edit/x/before")
        .exists());
}

#[test]
fn concurrent_editor_saves_do_not_disrupt_recording() {
    let replies = (0..12).map(|n| {
        if n % 2 == 0 {
            runs("echo x > made")
        } else {
            says("done")
        }
    });
    let (url, seen) = serve(replies.collect());
    let home = Home::new(&url);
    (0..3000).for_each(|n| home.put(&format!("d/{n}"), "x\n"));
    let going = Arc::new(AtomicUsize::new(1));
    let (goes, folder) = (Arc::clone(&going), home.work("d"));
    let editor = thread::spawn(move || {
        // Twenty files at a time, each deleted a moment later, as during a build.
        let file = |n: usize| folder.join(format!("save-{n}"));
        for n in 0.. {
            if goes.load(Ordering::SeqCst) == 0 {
                break;
            }
            fs::write(file(n), "original").unwrap();
            thread::sleep(Duration::from_millis(2));
            if n >= 20 {
                fs::rename(file(n - 20), folder.join("7")).unwrap();
            }
        }
    });
    let done: Vec<_> = (0..3)
        .map(|n| home.skein(&["ask", "-r", "edit", "-n", &format!("x{n}"), "go"]))
        .collect();
    going.store(0, Ordering::SeqCst);
    editor.join().unwrap();
    assert!(
        done.iter()
            .all(|(code, _, err)| *code == 0 && !err.contains("not_run")),
        "{done:?}"
    );
    assert!(seen
        .lock()
        .unwrap()
        .iter()
        .all(|b| !b.contains("can't copy")));
}

/// The model of a copy must not assume that a change is still in place if it was undone in the
/// original.
#[test]
fn copy_of_a_part_includes_later_undos_of_its_changes() {
    let (url, seen) = serve(vec![
        runs("echo 1 >> a.txt"),
        says("done"),
        runs("echo 1 >> b.txt"),
        says("done"),
        says("three"),
        says("copy"),
    ]);
    let home = Home::new(&url);
    home.put("a.txt", "0\n");
    home.put("b.txt", "0\n");
    assert_eq!(home.skein(&["ask", "-r", "edit", "-n", "x", "one"]).0, 0);
    assert_eq!(home.skein(&["reply", "x", "two"]).0, 0);
    assert_eq!(home.skein(&["reply", "x", "three"]).0, 0);
    let last = || -> Value { serde_json::from_str(&home.skein(&["diff", "-j", "x"]).1).unwrap() };
    // The user restored the file manually. Undo then only records this, so that earlier changes can
    // be undone.
    home.put("b.txt", "0\n");
    assert_eq!(last()["can_undo"], true, "{}", last());
    let id = last()["change"].as_str().unwrap().to_string();
    assert_eq!(home.skein(&["undo", "--change", &id, "x"]).0, 0);
    assert_ne!(last()["change"], id);

    let copy = home.skein(&["fork", "-b", "3", "x"]).1;
    assert_eq!(home.skein(&["reply", copy.trim(), "go on"]).0, 0);
    let sent = seen.lock().unwrap().last().unwrap().clone();
    assert!(
        sent.contains("were undone") && !sent.contains("three"),
        "{sent}"
    );
    // A copy that does not contain the change does not mention the undo.
    let copy = home.skein(&["fork", "-b", "2", "x"]).1;
    assert_eq!(home.skein(&["diff", copy.trim()]).0, 0);
    let events = home.skein(&["show", "-j", copy.trim()]).1;
    assert!(!events.contains("\"undone\""), "{events}");
}

#[test]
fn corrupt_git_repository_fails_closed_without_falling_back_to_plain_walk() {
    // 1. Corrupt `.git/HEAD`: Git exits 128; Skein must fail closed, preserve Git's error,
    //    and never fall back to walking ignored files.
    let (url, _) = serve(vec![runs("echo 1 > tracked.txt"), says("done")]);
    let home = Home::new(&url);
    home.git();
    home.put(".gitignore", "ignored.out\n");
    home.put("tracked.txt", "0\n");
    home.put("ignored.out", "secret-build-artifact\n");
    home.put(".git/HEAD", "not-a-valid-ref\n");

    let (code, _, err) = home.skein(&["ask", "-r", "edit", "-n", "corrupt", "go"]);
    assert_eq!(
        code, 0,
        "turn completes by returning tool error to model: {err}"
    );
    let tool_err = home.skein(&["show", "-j", "corrupt"]).1;
    assert!(
        tool_err.contains("can't list the files") && tool_err.contains("fatal:"),
        "expected fail-closed Git error preserved in tool result, got: {tool_err}"
    );
    assert_eq!(
        home.read("tracked.txt"),
        "0\n",
        "command must not have run when pre-command Git listing failed"
    );

    // 2. Broken `.git` gitdir file: must also fail closed and preserve the Git error.
    let (url2, _) = serve(vec![runs("echo 1 > a.txt"), says("done")]);
    let home2 = Home::new(&url2);
    home2.put("a.txt", "0\n");
    home2.put(".git", "gitdir: /nonexistent/repo\n");
    let (code2, _, err2) = home2.skein(&["ask", "-r", "edit", "-n", "badgitfile", "go"]);
    assert_eq!(code2, 0, "{err2}");
    let tool_err2 = home2.skein(&["show", "-j", "badgitfile"]).1;
    assert!(
        tool_err2.contains("can't list the files") && tool_err2.contains("fatal:"),
        "expected fail-closed error for broken .git file, got: {tool_err2}"
    );
    assert_eq!(home2.read("a.txt"), "0\n");

    // 3. Valid linked Git worktree whose gitdir is outside the write view must still work.
    let (url3, _) = serve(vec![runs("echo 1 > wt.txt"), says("done")]);
    let home3 = Home::new(&url3);
    let main_repo = home3.0.join("main-repo");
    fs::create_dir_all(&main_repo).unwrap();
    let run_git = |dir: &Path, args: &[&str]| {
        let status = Command::new("git")
            .args(args)
            .current_dir(dir)
            .env("GIT_AUTHOR_NAME", "test")
            .env("GIT_AUTHOR_EMAIL", "test@example.com")
            .env("GIT_COMMITTER_NAME", "test")
            .env("GIT_COMMITTER_EMAIL", "test@example.com")
            .status()
            .unwrap();
        assert!(status.success(), "git {args:?} failed");
    };
    run_git(&main_repo, &["init", "-q"]);
    fs::write(main_repo.join("wt.txt"), "0\n").unwrap();
    run_git(&main_repo, &["add", "wt.txt"]);
    run_git(&main_repo, &["commit", "-q", "-m", "init"]);
    let wt_dir = home3.work("");
    fs::remove_dir_all(&wt_dir).unwrap();
    run_git(
        &main_repo,
        &[
            "worktree",
            "add",
            "-q",
            "-b",
            "linked",
            wt_dir.to_str().unwrap(),
        ],
    );
    let (code3, _, err3) = home3.skein(&["ask", "-r", "edit", "-n", "linked", "go"]);
    assert!(
        code3 == 0 && err3.contains("changed wt.txt +1 -1"),
        "linked Git worktree should remain editable: {err3}"
    );
    assert_eq!(home3.read("wt.txt"), "1\n");
}
