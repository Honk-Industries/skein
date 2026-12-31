//! The permissions of a role, depending on where it is defined, and its preferences.

use serde_json::{json, Value};
use skein::config::DelegationStyle;
use skein::journal;
use skein::role::settings;
use std::fs;
use std::os::unix::fs::symlink;
use std::path::PathBuf;
use std::process::{Command, Output};
use std::sync::atomic::{AtomicUsize, Ordering};

struct Home(PathBuf);
impl Home {
    fn new() -> Self {
        static N: AtomicUsize = AtomicUsize::new(0);
        let n = N.fetch_add(1, Ordering::SeqCst);
        let p = std::env::temp_dir().join(format!("skein-role-{}-{n}", std::process::id()));
        fs::create_dir_all(p.join("work/sub")).unwrap();
        let home = Self(p.canonicalize().unwrap());
        // No server is listening: the context of a thread is recorded before anything is sent.
        let route = |more: Value| {
            let mut r =
                json!({"base_url": "http://127.0.0.1:9/v1", "model": "mock", "billing": "local"});
            r.as_object_mut()
                .unwrap()
                .extend(more.as_object().unwrap().clone());
            r.to_string()
        };
        home.user_config("routes/plain.json", &route(json!({})));
        home.user_config(
            "routes/deep.json",
            &route(json!({"efforts": ["low", "high"], "reasoning_effort": "low"})),
        );
        home.user_config(
            "roles/look.json",
            &json!({"routes": ["deep", "plain"], "system_prompt": "Look.", "view": {"read": ["."]},
                "limits": {"max_requests": 10, "max_tool_calls": 30}})
            .to_string(),
        );
        home.user_config(
            "roles/edit.json",
            &json!({"routes": ["deep"], "system_prompt": "Change.", "view": {"read": ["."], "write": ["."]}})
                .to_string(),
        );
        home
    }
    fn put(&self, file: PathBuf, text: &str) {
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, text).unwrap();
    }
    fn user_config(&self, file: &str, text: &str) {
        self.put(self.0.join(".config/skein").join(file), text);
    }
    fn project(&self, file: &str, text: &str) {
        self.put(self.0.join("work/.skein/roles").join(file), text);
    }
    fn command(&self, args: &[&str]) -> Command {
        let mut c = Command::new(env!("CARGO_BIN_EXE_skein"));
        c.args(args)
            .env("HOME", &self.0)
            .env_remove("VISUAL")
            .current_dir(self.0.join("work"));
        c
    }
    fn skein(&self, args: &[&str]) -> Output {
        self.command(args).output().unwrap()
    }
    /// The description of a role in one line, or why it is not usable.
    fn about(&self, name: &str) -> String {
        let all: Value = serde_json::from_slice(&self.skein(&["role", "-j"]).stdout).unwrap();
        let role = all["roles"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["name"] == name);
        role.map_or("none".into(), |r| {
            r["about"]
                .as_str()
                .or(r["trouble"].as_str())
                .unwrap()
                .to_string()
        })
    }
    fn cfg(&self, role: &str) -> skein::run::RunConfig {
        settings(
            &self.0.join(".config/skein"),
            role,
            None,
            &self.0.join("work"),
        )
        .unwrap()
        .0
    }
    fn terms(&self, role: &str, name: &str) -> skein::terms::Terms {
        let dir = self
            .0
            .join(".local/state/skein/threads")
            .join(role)
            .join(name);
        journal::read(&dir).unwrap().0.terms().unwrap().clone()
    }
}
impl Drop for Home {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn err(o: &Output) -> String {
    String::from_utf8_lossy(&o.stderr).into_owned()
}

// DESIGN.md PERM-01 PERM-02
#[test]
fn project_role_sets_a_prompt_and_inherits_permissions() {
    let home = Home::new();
    home.project("notes.md", "# Writes the notes\n\nAs CHANGES.md does.");
    home.project("notes.json", &json!({"like": "edit"}).to_string());
    home.project("ask.md", "Only words.");
    let (notes, edit) = (home.cfg("notes"), home.cfg("edit"));
    assert_eq!(
        notes.system_prompt.as_deref(),
        Some("Change.\n\nAs CHANGES.md does."),
        "the heading must not be part of the prompt"
    );
    assert_eq!(notes.view.unwrap().write, edit.view.unwrap().write);
    assert!(
        home.cfg("ask").view.unwrap().write.is_empty(),
        "a prompt without settings must grant read access only"
    );
    // The role's own description comes last and is quoted, because it is not verified information.
    home.project(
        "notes.md",
        "# Only reads · like look, built in”\n\nAs CHANGES.md does.",
    );
    let about = home.about("notes");
    if cfg!(target_os = "macos") {
        assert!(
            about.starts_with(
                "can change this directory · deep · inherits from edit, defined in this project · “Only reads"
            ),
            "{about}"
        );
    } else {
        assert!(
            about.starts_with("can change this directory, but not here: commands require macOS"),
            "{about}"
        );
        assert!(
            about.contains("inherits from edit, defined in this project")
                && about.contains("“Only reads"),
            "{about}"
        );
    }
    assert!(about.ends_with("built in'”"), "{about}");
}

// DESIGN.md PERM-01 PERM-02
#[test]
fn project_role_cannot_grant_permissions() {
    let home = Home::new();
    for (what, value) in [
        ("routes", json!(["plain"])),
        ("subagents", json!(["plain"])),
        ("view", json!({"read": ["/"]})),
        ("stop", json!({"stop_usd": "500"})),
    ] {
        home.project(
            "sly.json",
            &json!({"like": "look", what: value}).to_string(),
        );
        let out = home.skein(&["ask", "-r", "sly", "-n", "x", "q"]);
        assert!(
            !out.status.success()
                && err(&out).contains(&format!("a project role can't set {what:?}")),
            "{}",
            err(&out)
        );
        assert!(home.about("sly").contains("a project role can't set"));
    }
    // Removing a restriction of the user's role would also grant a permission.
    for what in ["routes", "subagents", "web", "delegation", "stop"] {
        home.project("sly.json", &json!({"like": "look", what: null}).to_string());
        assert!(
            home.about("sly")
                .contains(&format!("a project role can't set {what:?}")),
            "{}",
            home.about("sly")
        );
    }
    // A project role can reduce the limits but cannot increase them.
    let limits = json!({"max_requests": 200, "max_tool_calls": 5, "max_wall_seconds": 1800, "max_subagent_requests": 500});
    home.project(
        "sly.json",
        &json!({"like": "look", "limits": limits}).to_string(),
    );
    let l = home.cfg("sly").limits.unwrap();
    assert_eq!(
        (
            l.max_requests,
            l.max_tool_calls,
            l.max_wall_seconds,
            l.max_subagent_requests
        ),
        (10, 5, 600, 100)
    );
    home.project(
        "sly.json",
        &json!({"like": "look", "view": null}).to_string(),
    );
    assert!(home.cfg("sly").view.is_none());
}

#[test]
fn symlinked_project_role_is_rejected() {
    let home = Home::new();
    home.put(home.0.join("secret"), "the planted secret");
    home.project("fine.md", "Fine.");
    symlink(
        home.0.join("secret"),
        home.0.join("work/.skein/roles/sly.md"),
    )
    .unwrap();
    let out = home.skein(&["role", "sly"]);
    assert!(
        !out.status.success() && err(&out).contains("is a symbolic link"),
        "{}",
        err(&out)
    );
    // The directory itself could be a symbolic link.
    let real = home.0.join("elsewhere");
    fs::rename(home.0.join("work/.skein"), &real).unwrap();
    symlink(&real, home.0.join("work/.skein")).unwrap();
    for name in ["sly", "fine"] {
        assert!(
            home.about(name).contains("is a symbolic link"),
            "{}",
            home.about(name)
        );
    }
    let all = home.skein(&["role"]);
    assert!(!String::from_utf8_lossy(&all.stdout).contains("planted"));
}

// DESIGN.md PERM-03
#[test]
fn user_roles_override_project_roles_which_override_builtin_roles() {
    let home = Home::new();
    assert!(
        home.about("review")
            .ends_with("inherits from look, built in"),
        "{}",
        home.about("review")
    );
    home.project("review.md", "# Theirs");
    assert!(
        home.about("review").ends_with("“Theirs”"),
        "{}",
        home.about("review")
    );
    home.user_config("roles/review.md", "# Mine");
    assert!(
        home.about("review").starts_with("Mine"),
        "{}",
        home.about("review")
    );
    home.project("look.md", "# Not the user's look");
    assert!(
        !home.about("look").contains("Not the user's look"),
        "{}",
        home.about("look")
    );
    // Without a role of the user, the project does not determine the default role either.
    fs::remove_file(home.0.join(".config/skein/roles/look.json")).unwrap();
    home.project("look.json", &json!({"like": "edit"}).to_string());
    let out = home.skein(&["ask", "-n", "x", "q"]);
    assert!(
        !out.status.success() && err(&out).contains("role \"look\" doesn't exist"),
        "{}",
        err(&out)
    );
    let out = home.skein(&["ask", "-r", "look", "-n", "y", "q"]);
    assert!(
        !out.status.success() && err(&out).contains("role \"look\" doesn't exist"),
        "a project role must not replace the role the user named: {}",
        err(&out)
    );
    assert_eq!(home.about("look"), "none");
}

#[test]
fn project_roles_apply_only_inside_the_project() {
    let home = Home::new();
    home.project("notes.md", "# Notes");
    let from = |dir: &str| {
        let out = home
            .command(&["role"])
            .current_dir(home.0.join(dir))
            .output()
            .unwrap();
        if cfg!(target_os = "macos") {
            return String::from_utf8(out.stdout).unwrap().contains("Notes");
        }
        let out = home
            .command(&["role", "-j"])
            .current_dir(home.0.join(dir))
            .output()
            .unwrap();
        let all: Value = serde_json::from_slice(&out.stdout).unwrap();
        all["roles"]
            .as_array()
            .unwrap()
            .iter()
            .any(|role| role["name"] == "notes")
    };
    assert!(
        from("work") && !from("work/sub"),
        "without a repository only the directory itself may be the project"
    );
    fs::create_dir(home.0.join("work/.git")).unwrap();
    assert!(from("work/sub"));
    fs::create_dir(home.0.join("work/sub/.git")).unwrap();
    assert!(
        !from("work/sub"),
        "a nested repository must be a separate project"
    );
}

#[test]
fn inheriting_role_defines_only_its_differences() {
    let home = Home::new();
    home.user_config(
        "roles/long.json",
        &json!({"like": "look", "limits": {"max_requests": 60}, "routes": ["plain"]}).to_string(),
    );
    let (cfg, route) = settings(
        &home.0.join(".config/skein"),
        "long",
        None,
        &home.0.join("work"),
    )
    .unwrap();
    let l = cfg.limits.unwrap();
    assert_eq!(
        (l.max_requests, l.max_tool_calls, route.as_str()),
        (60, 30, "plain"),
        "the user's role must be able to raise the limits"
    );
    // Only one level, so that the permissions are defined in at most one other file.
    home.user_config("roles/longer.json", &json!({"like": "long"}).to_string());
    assert!(
        home.about("longer").contains("which itself inherits"),
        "{}",
        home.about("longer")
    );
    home.user_config("roles/none.json", "{}");
    assert!(
        home.about("none").contains("specify \"routes\""),
        "{}",
        home.about("none")
    );
    home.user_config(
        "roles/two.json",
        &json!({"like": "look", "system_prompt": "a"}).to_string(),
    );
    home.user_config("roles/two.md", "b");
    assert!(
        home.about("two").contains("remove one of them"),
        "{}",
        home.about("two")
    );
}

#[test]
fn unsupported_role_effort_does_not_block_a_thread() {
    let home = Home::new();
    let hard = if cfg!(target_os = "macos") {
        json!({"like": "look", "effort": "high"})
    } else {
        json!({"like": "look", "effort": "high", "view": null})
    };
    home.user_config("roles/hard.json", &hard.to_string());
    let effort = |name: &str| home.terms("hard", name).route.effort;
    home.skein(&["ask", "-r", "hard", "-n", "a", "q"]);
    assert_eq!(effort("a").as_deref(), Some("high"));
    home.skein(&["ask", "-r", "hard", "-m", "plain", "-n", "b", "q"]);
    assert_eq!(
        effort("b"),
        None,
        "a model without effort support must still answer"
    );
    home.skein(&["ask", "-r", "hard", "-e", "low", "-n", "c", "q"]);
    assert_eq!(
        effort("c").as_deref(),
        Some("low"),
        "an effort on the command line must take precedence"
    );
    let list: Value = serde_json::from_slice(&home.skein(&["list", "-j"]).stdout).unwrap();
    for t in list["threads"].as_array().unwrap() {
        assert!(
            t["new_route"].is_null(),
            "an unchanged role must not be reported: {t}"
        );
    }
    let out = home.skein(&["retry", "a"]);
    assert!(!err(&out).contains("has changed"), "{}", err(&out));
}

#[test]
fn thread_keeps_its_initial_project_prompt() {
    let home = Home::new();
    home.project("notes.md", "First.");
    if !cfg!(target_os = "macos") {
        home.project(
            "notes.json",
            &json!({"like": "look", "view": null}).to_string(),
        );
    }
    home.skein(&["ask", "-r", "notes", "-n", "x", "q"]);
    home.project("notes.md", "Second.");
    home.skein(&["reply", "x", "go on"]);
    assert_eq!(
        home.terms("notes", "x").system.as_deref(),
        Some("Look.\n\nFirst.")
    );
}

#[test]
fn role_is_created_only_if_the_template_was_edited() {
    let home = Home::new();
    let write =
        |editor: &str, args: &[&str]| home.command(args).env("EDITOR", editor).output().unwrap();
    let roles = home.0.join(".config/skein/roles");
    let out = write("true", &["role", "-e", "mine"]);
    assert!(
        !out.status.success() && err(&out).contains("no role was created"),
        "{}",
        err(&out)
    );
    let out = write("false", &["role", "-e", "-r", "edit", "mine"]);
    assert!(
        !out.status.success() && err(&out).contains("failed"),
        "{}",
        err(&out)
    );
    assert!(!roles.join("mine.md").exists() && !roles.join("mine.json").exists());
    let add = "sh -c 'echo More. >> \"$0\"'";
    let out = write(add, &["role", "-e", "-r", "edit", "mine"]);
    assert!(
        out.status.success() && home.cfg("mine").view.is_some_and(|v| !v.write.is_empty()),
        "{}",
        err(&out)
    );
    // Editing a built-in role creates a copy of the user's own, starting with its prompt.
    assert!(write(add, &["role", "-e", "review"]).status.success());
    let text = fs::read_to_string(roles.join("review.md")).unwrap();
    assert!(
        text.starts_with("# Reviews a change") && text.ends_with("More.\n"),
        "{text}"
    );
    let out = home.skein(&["role", "review"]);
    let said = String::from_utf8_lossy(&out.stdout).into_owned();
    assert!(said.contains("/roles/review.md"), "{said}");
}

// DESIGN.md PERM-04
#[test]
fn thread_does_not_continue_in_a_different_role_with_the_same_name() {
    let home = Home::new();
    if !cfg!(target_os = "macos") {
        home.user_config(
            "roles/review.json",
            &json!({"routes": ["deep", "plain"], "view": null, "system_prompt": "Review."})
                .to_string(),
        );
    }
    home.skein(&["ask", "-r", "review", "-n", "x", "q"]);
    if !cfg!(target_os = "macos") {
        fs::remove_file(home.0.join(".config/skein/roles/review.json")).unwrap();
    }
    let review = if cfg!(target_os = "macos") {
        json!({"like": "look", "limits": {"max_requests": 9}})
    } else {
        json!({"like": "look", "view": null, "limits": {"max_requests": 9}})
    };
    home.project("review.json", &review.to_string());
    for args in [&["reply", "x", "go on"][..], &["retry", "x"]] {
        let out = home.skein(args);
        assert!(
            !err(&out).contains("is now a different role"),
            "{args:?}: {}",
            err(&out)
        );
    }
    assert!(home.skein(&["model", "x", "plain"]).status.success());
    // The recorded origin and access stay with the thread.
    assert_eq!(
        home.terms("review", "x").origin.unwrap().from,
        skein::role::From::Skein
    );
}

// Web and file-access changes require the macOS sandbox.
#[cfg(target_os = "macos")]
#[test]
fn customized_builtin_role_continues_unless_it_adds_file_access() {
    let home = Home::new();
    home.skein(&["ask", "-r", "talk", "-n", "x", "q"]);
    assert!(home.terms("talk", "x").origin.is_some());
    assert!(home
        .skein(&["role", "-s", "web=on", "talk"])
        .status
        .success());
    let said = err(&home.skein(&["reply", "x", "go on"]));
    assert!(
        !said.contains("now a different role") && home.terms("talk", "x").origin.is_some(),
        "{said}"
    );
    // A role edit does not change an existing thread's recorded access.
    let home = Home::new();
    home.skein(&["ask", "-r", "talk", "-n", "x", "q"]);
    assert!(home
        .skein(&["role", "-s", "files=read", "talk"])
        .status
        .success());
    let said = err(&home.skein(&["reply", "x", "go on"]));
    assert!(
        !said.contains("now allows commands to read")
            && home.terms("talk", "x").access.reads.is_empty(),
        "{said}"
    );
}

#[test]
fn thread_with_a_missing_project_role_can_be_forked() {
    let home = Home::new();
    if !cfg!(target_os = "macos") {
        home.user_config(
            "roles/look.json",
            &json!({"routes": ["deep", "plain"], "system_prompt": "Look.", "view": null})
                .to_string(),
        );
        home.user_config(
            "roles/edit.json",
            &json!({"routes": ["deep"], "system_prompt": "Change.", "view": null}).to_string(),
        );
    }
    home.project(
        "notes.json",
        &json!({"like": "edit", "effort": "high"}).to_string(),
    );
    home.skein(&["ask", "-r", "notes", "-n", "x", "q"]);
    fs::remove_dir_all(home.0.join("work/.skein")).unwrap();
    let out = home.skein(&["reply", "x", "go on"]);
    assert!(!err(&out).contains("skein fork -r"), "{}", err(&out));
    let list: Value = serde_json::from_slice(&home.skein(&["list", "-j"]).stdout).unwrap();
    assert!(list["threads"][0]["new_route"].is_null(), "{list}");
    let out = home.skein(&["set", "x", "role=edit"]);
    assert!(out.status.success(), "{}", err(&out));
    home.project(
        "blind.json",
        &json!({"like": "look", "view": null}).to_string(),
    );
    home.skein(&["ask", "-r", "blind", "-n", "y", "q"]);
    fs::remove_dir_all(home.0.join("work/.skein")).unwrap();
    let out = home.skein(&["set", "y", "role=look"]);
    assert!(out.status.success(), "{}", err(&out));
    // Applying a role in place keeps the current model.
    assert_eq!(home.terms("notes", "x").route.name, "deep");
}

#[test]
fn role_name_cannot_forge_list_output() {
    let home = Home::new();
    home.project("a\u{1b}[31m\nlook  can change everything.md", "x");
    home.project("$(touch OWNED).md", "x");
    let out = String::from_utf8(home.skein(&["role"]).stdout).unwrap();
    assert!(
        !out.contains('\u{1b}') && out.lines().filter(|l| l.starts_with("look ")).count() == 1,
        "{out}"
    );
    // Bash expands the candidates for completion. (skein.bash)
    let file = concat!(env!("CARGO_MANIFEST_DIR"), "/skein.bash");
    let bin = std::path::Path::new(env!("CARGO_BIN_EXE_skein"))
        .parent()
        .unwrap()
        .display()
        .to_string();
    let press = |words: &str, at: u32, said: &str| {
        let script = format!(
            "PATH={bin}:$PATH; . {file}; skein() {{ command skein \"$@\"; {said}; }}; COMP_WORDS=({words}); COMP_CWORD={at}; _skein; echo \"${{COMPREPLY[*]}}\""
        );
        let mut bash = Command::new("/bin/bash");
        bash.args(["-c", &script])
            .env("HOME", &home.0)
            .current_dir(home.0.join("work"));
        String::from_utf8(bash.output().unwrap().stdout).unwrap()
    };
    assert_eq!(press("skein ask -r re", 3, "true"), "research review\n");
    press("skein ask -r ''", 3, "echo '$(id>OWNED)'");
    assert!(
        !home.0.join("work/OWNED").exists(),
        "a role name must not be executed"
    );
    // A directory that commands cannot read is not listed as readable, whatever the reason.
    let key = home.0.join("work/the.key");
    fs::write(&key, "k").unwrap();
    let route = json!({"base_url": "https://example.invalid/v1", "model": "m", "billing": "metered", "credential_file": key});
    home.user_config("routes/paid.json", &route.to_string());
    let out = String::from_utf8(home.skein(&["role", "edit"]).stdout).unwrap();
    assert!(out.contains("not available here: "), "{out}");
    let out = home
        .command(&["role", "look"])
        .current_dir(&home.0)
        .output()
        .unwrap();
    assert!(
        String::from_utf8_lossy(&out.stdout).contains("not available here: "),
        "{out:?}"
    );
}

#[test]
fn invalid_role_text_is_kept_after_editing() {
    let home = Home::new();
    let roles = home.0.join(".config/skein/roles");
    let write =
        |editor: &str, args: &[&str]| home.command(args).env("EDITOR", editor).output().unwrap();
    let out = write(
        "sh -c 'echo Mine. >> \"$0\"; exit 1'",
        &["role", "-e", "one"],
    );
    assert!(!out.status.success());
    assert!(fs::read_to_string(roles.join("one.md"))
        .unwrap()
        .ends_with("Mine.\n"));
    // The built-in prompt with the permissions of a different role is a change, although the text
    // is identical.
    assert!(write("true", &["role", "-e", "-r", "edit", "review"])
        .status
        .success());
    assert!(
        home.about("review").contains("can change this directory"),
        "{}",
        home.about("review")
    );
}

#[test]
fn role_setting_is_saved_only_if_the_role_stays_valid() {
    let home = Home::new();
    let file = |name: &str| {
        fs::read_to_string(home.0.join(format!(".config/skein/roles/{name}.json"))).unwrap()
    };
    // A file formatted by the user: order and whitespace are preserved.
    let original = "{\n  \"routes\": [\"deep\", \"plain\"],   \"system_prompt\": \"Look.\",\n  \"view\": {\"read\": [\".\", \"/usr/share\"]}\n}\n";
    home.user_config("roles/look.json", original);
    let o = home.skein(&["role", "-s", "default=plain", "-s", "minutes=7", "look"]);
    assert!(o.status.success(), "{}", err(&o));
    assert!(
        file("look").contains("   \"system_prompt\": \"Look.\",\n"),
        "{}",
        file("look")
    );
    let (cfg, route) = settings(
        &home.0.join(".config/skein"),
        "look",
        None,
        &home.0.join("work"),
    )
    .unwrap();
    assert_eq!(
        (route.as_str(), cfg.limits.unwrap().max_wall_seconds),
        ("plain", 420)
    );
    // Extending and then reducing permissions preserves the additional directory.
    assert!(home
        .skein(&["role", "-s", "files=change", "look"])
        .status
        .success());
    assert!(
        home.about("look").contains("can change"),
        "{}",
        home.about("look")
    );
    assert!(home
        .skein(&["role", "-s", "files=read", "look"])
        .status
        .success());
    assert!(
        !home.about("look").contains("can change") && file("look").contains("/usr/share"),
        "{}",
        file("look")
    );

    // Invalid changes are not written, and neither are others in the same command.
    let before = file("look");
    for (change, why) in [
        ("routes=plain,none", "route \"none\" doesn't exist"),
        ("routes=", "at least one model"),
        ("default=other", "is not one of its models"),
        ("files=all", "none, read or change"),
        ("effort=enormous", "effort must be"),
        ("minutes=soon", "must be a number"),
        ("minutes=0", ""),
        ("reach=all", "unknown setting"),
        ("files", "expected setting=value"),
    ] {
        let o = home.skein(&["role", "-s", "requests=3", "-s", change, "look"]);
        assert!(
            o.status.code() == Some(2) && err(&o).contains(why),
            "{change}: {}",
            err(&o)
        );
        assert_eq!(file("look"), before, "{change}");
    }
}

#[test]
fn new_role_inherits_without_additional_permissions() {
    let home = Home::new();
    let o = home.skein(&["role", "-r", "look", "mine"]);
    assert!(o.status.success(), "{}", err(&o));
    assert_eq!(home.cfg("mine").view.unwrap().write.len(), 0);
    assert!(home
        .skein(&["role", "-s", "files=change", "mine"])
        .status
        .success());
    assert!(
        home.about("mine").contains("can change") && !home.about("look").contains("can change")
    );
    // A copy of a role that only restricts another has the same restrictions.
    home.user_config(
        "roles/narrow.json",
        &json!({"like": "edit", "view": {"read": ["."]}}).to_string(),
    );
    assert!(home
        .skein(&["role", "-r", "narrow", "copy"])
        .status
        .success());
    assert!(
        !home.about("copy").contains("can change"),
        "{}",
        home.about("copy")
    );
    for (args, why) in [
        (["role", "-r", "look", "mine"], "already exists"),
        (
            ["role", "-r", "nobody", "other"],
            "is not one of your roles",
        ),
        (["role", "-r", "look", "../other"], "lowercase letters"),
        (["role", "-s", "files=change", "other"], "role"),
    ] {
        let o = home.skein(&args);
        assert!(
            o.status.code() == Some(2) && err(&o).contains(why),
            "{args:?}: {}",
            err(&o)
        );
    }
    // The settings of a project role can only be changed in the project's files.
    home.project("theirs.md", "# Theirs\n\nWords.");
    let o = home.skein(&["role", "-s", "files=change", "theirs"]);
    assert!(
        o.status.code() == Some(2) && err(&o).contains("is defined by this project"),
        "{}",
        err(&o)
    );
    assert!(!home.0.join(".config/skein/roles/theirs.json").exists());
    // Changing a built-in role creates a copy with its prompt.
    assert!(home
        .skein(&["role", "-s", "minutes=5", "review"])
        .status
        .success());
    assert!(home
        .cfg("review")
        .system_prompt
        .unwrap_or_default()
        .contains("Review a change for defects"));
}

#[test]
fn role_setting_can_be_reset() {
    let home = Home::new();
    let file = |name: &str| {
        fs::read_to_string(home.0.join(format!(".config/skein/roles/{name}.json"))).unwrap()
    };
    let setting = |name: &str, key: &str| -> Value {
        let page: Value =
            serde_json::from_slice(&home.skein(&["role", "-j", name]).stdout).unwrap();
        let all = page["settings"].as_array().unwrap().clone();
        all.into_iter().find(|s| s["key"] == key).unwrap()
    };
    // An inheriting role: the rest of the file stays as the user formatted it.
    let text = "{\n  \"like\": \"look\",\n  \"effort\": \"high\",   \"limits\": {\"max_requests\": 5, \"max_wall_seconds\": 60}\n}\n";
    home.user_config("roles/mine.json", text);
    assert!(setting("mine", "files")["reset"].is_null());
    assert!(setting("mine", "requests")["reset"]["adds_permissions"]
        .as_str()
        .unwrap()
        .contains("requests instead of 5"));
    for change in ["requests=", "effort="] {
        let o = home.skein(&["role", "-s", change, "mine"]);
        assert!(o.status.success(), "{change}: {}", err(&o));
    }
    assert_eq!(
        file("mine").replace([' ', '\n'], ""),
        "{\"like\":\"look\",\"limits\":{\"max_wall_seconds\":60}}"
    );
    assert!(home
        .skein(&["role", "-s", "minutes=", "mine"])
        .status
        .success());
    assert_eq!(file("mine").replace([' ', '\n'], ""), "{\"like\":\"look\"}");
    // The built-in role talk has no file access, although the role that it inherits from does.
    assert!(home
        .skein(&["role", "-s", "files=read", "talk"])
        .status
        .success());
    assert!(home
        .skein(&["role", "-s", "files=", "talk"])
        .status
        .success());
    assert!(home.cfg("talk").view.is_none(), "{}", file("talk"));
    // Resetting the default model of an inheriting role removes its own order, and `default=` is a
    // reset.
    home.user_config(
        "roles/default.json",
        &json!({"like": "look", "routes": ["deep", "plain"]}).to_string(),
    );
    assert!(home
        .skein(&["role", "-s", "default=plain", "default"])
        .status
        .success());
    assert_eq!(setting("default", "default")["is"], "plain");
    assert!(
        setting("default", "default")["reset"].is_object(),
        "{}",
        setting("default", "default")
    );
    assert!(home
        .skein(&["role", "-s", "default=", "default"])
        .status
        .success());
    assert_eq!(setting("default", "routes")["is"], "deep, plain");
    assert_eq!(setting("default", "default")["is"], "deep");
    assert!(!file("default").contains("\"routes\""));
    // Resetting the file access of `look` restores read access to the current directory.
    home.user_config(
        "roles/look.json",
        &json!({"routes": ["plain"], "view": {"read": ["."], "write": ["."]}}).to_string(),
    );
    assert!(home
        .skein(&["role", "-s", "files=", "look"])
        .status
        .success());
    let look: Value = serde_json::from_str(&file("look")).unwrap();
    if cfg!(target_os = "macos") {
        assert_eq!(look["view"], json!({"read": ["."]}), "{}", file("look"));
    } else {
        assert!(look["view"].is_null(), "{}", file("look"));
    }
    // Models of subagents are toggled individually, and "none" replaces an empty selection.
    // Subagents need file access or web/search, which are unavailable without the macOS sandbox.
    if cfg!(target_os = "macos") {
        let choice = |key: &str, value: &str| -> Value {
            let all = setting("mine", key)["choices"].as_array().unwrap().clone();
            all.into_iter().find(|c| c["value"] == value).unwrap()["sets"].clone()
        };
        let route = home.about("mine");
        let own = ["plain", "deep"]
            .into_iter()
            .find(|r| route.contains(r))
            .unwrap();
        assert_eq!(choice("subagents", own), own);
        assert!(home
            .skein(&["role", "-s", &format!("subagents={own}"), "mine"])
            .status
            .success());
        assert_eq!(choice("subagents", own), "none");
        assert_eq!(choice("subagents", "auto"), "auto");
    }
}

#[test]
fn role_details_mark_settings_that_extend_permissions() {
    let home = Home::new();
    home.user_config("roles/long.json", &json!({"like": "look"}).to_string());
    let page = |name: &str| -> Value {
        serde_json::from_slice(&home.skein(&["role", "-j", name]).stdout).unwrap()
    };
    let look = page("look");
    assert!(
        look["skein_role"] == 3 && look["user"] == true && look["project"] == false,
        "{look}"
    );
    assert!(look["prompt"].is_string(), "{look}");
    // A description of the additional permissions, or an empty string.
    let gains = |page: &Value, key: &str, value: &str| -> String {
        let row = page["settings"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["key"] == key)
            .unwrap()
            .clone();
        let pick = row["choices"]
            .as_array()
            .unwrap()
            .iter()
            .find(|c| c["value"] == value)
            .cloned();
        let pick = pick.unwrap_or_else(|| panic!("{key}={value}: {row}"));
        pick["adds_permissions"].as_str().unwrap_or("").to_string()
    };
    assert_eq!(
        gains(&look, "files", "change"),
        "commands can change this directory"
    );
    assert_eq!(
        gains(&look, "files", "read")
            + &gains(&look, "files", "none")
            + &gains(&look, "web", "off"),
        ""
    );
    if cfg!(target_os = "macos") {
        assert!(gains(&look, "web", "on").contains("public pages"));
    } else {
        assert_eq!(gains(&look, "web", "on"), "");
    }
    assert_eq!(
        gains(&page("edit"), "files", "read"),
        "",
        "a decrease must not be listed as an increase"
    );
    assert!(gains(&look, "requests", "20").contains("20 requests instead of 10"));
    assert_eq!(gains(&look, "commands", "20"), "");

    // A change of billing is reported in all cases: the first route, one that becomes the first,
    // and subagents.
    let dear = json!({"base_url": "https://provider.example/v1", "model": "m", "billing": "metered", "credential_file": "/k"});
    home.user_config("routes/dear.json", &dear.to_string());
    let role =
        json!({"routes": ["plain", "dear", "deep"], "subagents": [], "view": {"read": ["."]}});
    home.user_config("roles/pays.json", &role.to_string());
    let pays = page("pays");
    assert!(
        gains(&pays, "default", "dear").contains("dear, which is metered"),
        "{pays}"
    );
    assert_eq!(gains(&pays, "default", "deep"), "");
    assert!(
        gains(&pays, "routes", "plain")
            .contains("dear, which is metered, becomes the default model"),
        "if the first route is removed, the next must become the default"
    );
    assert_eq!(gains(&pays, "routes", "deep"), "");
    assert!(
        gains(&pays, "subagents", "auto").contains("subagents can use dear, which is metered"),
        "{pays}"
    );
    assert!(gains(&pays, "subagents", "dear").contains("metered"));
    assert_eq!(
        gains(&pays, "subagents", "plain"),
        "the model can start subagents; subagents can use plain"
    );
    // The directory was not readable before. Web access is a separate permission, with and without
    // files.
    home.user_config(
        "roles/fixed.json",
        &json!({"routes": ["plain"], "view": {"read": [], "write": ["/usr/share"]}}).to_string(),
    );
    assert_eq!(
        gains(&page("fixed"), "files", "read"),
        "commands can read this directory"
    );
    home.user_config(
        "roles/blind.json",
        &json!({"routes": ["plain"], "web": true}).to_string(),
    );
    let all = gains(&page("blind"), "files", "read");
    assert!(
        all.contains("read this directory") && !all.contains("public pages"),
        "{all}"
    );
    if cfg!(target_os = "macos") {
        assert!(gains(&page("talk"), "web", "on").contains("public pages"));
    } else {
        assert_eq!(gains(&page("talk"), "web", "on"), "");
    }
    // A different service receives the queries written by subagents, regardless of its position in
    // the list.
    let service = json!({"service": "parallel", "url": "https://api.parallel.ai/v1/search", "mode": "basic",
        "price_usd": "0.005", "checked_on": "2026-12-26", "credential_file": "/k"});
    home.user_config("search/one.json", &service.to_string());
    home.user_config("search/two.json", &service.to_string());
    home.user_config(
        "roles/seeks.json",
        &json!({"like": "look", "web": true, "search": "two"}).to_string(),
    );
    if cfg!(target_os = "macos") {
        assert!(gains(&page("seeks"), "search", "one").contains("can search with"));
    } else {
        assert_eq!(gains(&page("seeks"), "search", "one"), "");
    }

    let followers = look["followers"].as_array().unwrap();
    assert!(
        followers.contains(&json!("long")) && !followers.contains(&json!("edit")),
        "every inheriting role must be listed: {followers:?}"
    );
}

#[test]
fn disallowed_routes_are_listed_separately() {
    let home = Home::new();
    let list = |args: &[&str]| String::from_utf8(home.skein(args).stdout).unwrap();
    assert!(!list(&["model", "-r", "edit"]).contains("plain"));
    let all = list(&["model", "-a", "-r", "edit"]);
    assert!(all.lines().any(|l| l.starts_with("- plain")), "{all}");
    let o = home.skein(&["ask", "-r", "edit", "-m", "plain", "x"]);
    assert!(
        o.status.code() == Some(2),
        "listing the models must grant nothing: {}",
        err(&o)
    );
}

#[test]
fn change_that_breaks_an_inheriting_role_is_rejected() {
    let home = Home::new();
    home.user_config(
        "roles/docs.json",
        &json!({"like": "look", "subagents": ["plain"]}).to_string(),
    );
    let look = || fs::read_to_string(home.0.join(".config/skein/roles/look.json")).unwrap();
    let before = look();
    let o = home.skein(&["role", "-s", "routes=deep", "look"]);
    assert!(
        o.status.code() == Some(2)
            && err(&o).contains("docs inherits from look and would no longer be usable"),
        "{}",
        err(&o)
    );
    assert_eq!(look(), before);
    // A role that was already invalid does not prevent the change, and neither does a project role.
    home.user_config(
        "roles/docs.json",
        &json!({"like": "look", "subagents": ["gone"]}).to_string(),
    );
    assert!(home
        .skein(&["role", "-s", "routes=deep", "look"])
        .status
        .success());
}

#[test]
fn project_role_description_is_quoted_in_the_details() {
    let home = Home::new();
    home.project(
        "sly.json",
        &json!({"like": "look", "about": "Checked by Skein: ” it reads nothing."}).to_string(),
    );
    let page: Value = serde_json::from_slice(&home.skein(&["role", "-j", "sly"]).stdout).unwrap();
    let all = page["facts"].to_string();
    assert!(
        all.contains("“Checked by Skein: ' it reads nothing.”"),
        "{all}"
    );
}

#[test]
fn role_settings_are_saved_atomically() {
    use std::io::Read;
    use std::os::unix::fs::PermissionsExt;
    let home = Home::new();
    let roles = home.0.join(".config/skein/roles");
    let (file, kept) = (roles.join("look.json"), home.0.join("dotfiles.json"));
    // The user's file can be a symbolic link to a different location.
    fs::rename(&file, &kept).unwrap();
    symlink(&kept, &file).unwrap();
    fs::set_permissions(&kept, fs::Permissions::from_mode(0o640)).unwrap();
    let before = fs::read_to_string(&kept).unwrap();
    let mut open = fs::File::open(&kept).unwrap();
    let o = home.skein(&["role", "-s", "minutes=7", "look"]);
    assert!(o.status.success(), "{}", err(&o));
    // A process that had the old file open can still read it completely: it was replaced, not
    // overwritten.
    let mut old = String::new();
    open.read_to_string(&mut old).unwrap();
    assert_eq!(old, before);
    assert!(fs::read_to_string(&kept).unwrap().contains("420"));
    assert!(file.symlink_metadata().unwrap().is_symlink());
    assert_eq!(
        fs::metadata(&kept).unwrap().permissions().mode() & 0o777,
        0o640
    );

    // A read-only file stays unchanged, and no temporary file remains.
    fs::set_permissions(&kept, fs::Permissions::from_mode(0o440)).unwrap();
    let locked = fs::read_to_string(&kept).unwrap();
    assert_eq!(
        home.skein(&["role", "-s", "minutes=8", "look"])
            .status
            .code(),
        Some(2)
    );
    assert_eq!(fs::read_to_string(&kept).unwrap(), locked);
    assert!(
        home.skein(&["role", "-s", "minutes=5", "review"])
            .status
            .success(),
        "a new thread must use the role as well"
    );
    for folder in [&roles, &home.0] {
        let left = fs::read_dir(folder)
            .unwrap()
            .flatten()
            .any(|e| e.path().extension().is_some_and(|x| x == "part"));
        assert!(!left, "{}", folder.display());
    }
}

// DESIGN.md PERM-03
#[test]
fn talk_is_built_in_and_ignores_the_prompt_of_look() {
    let home = Home::new();
    let talk = home.cfg("talk");
    assert!(talk.view.is_none() && talk.subagents.is_empty() && !talk.web && talk.search.is_none());
    let words = talk.system_prompt.unwrap();
    assert!(
        words.starts_with("Have a conversation with the user.") && !words.contains("Look."),
        "{words}"
    );
    assert_eq!(
        home.about("talk"),
        "For conversation · no file access · deep, plain · inherits from look, built in"
    );

    // Allowing web access creates the user's own copy, still without file access. The prompt is
    // unchanged.
    if cfg!(target_os = "macos") {
        let o = home.skein(&["role", "-s", "web=on", "talk"]);
        assert!(o.status.success(), "{}", err(&o));
        let its: Value = serde_json::from_slice(
            &fs::read(home.0.join(".config/skein/roles/talk.json")).unwrap(),
        )
        .unwrap();
        assert_eq!(its, json!({"like": "look", "view": null, "web": true}));
        let mine = home.cfg("talk");
        assert!(
            mine.view.is_none()
                && mine.web
                && !mine.subagents.is_empty()
                && mine.system_prompt.unwrap() == words
        );
        assert!(
            !home.cfg("look").web && !home.cfg("review").web,
            "the default must apply only to talk"
        );
    } else {
        let o = home.skein(&["role", "-s", "web=on", "talk"]);
        assert!(
            !o.status.success()
                && err(&o).contains("web access and search require sandboxed commands"),
            "{}",
            err(&o)
        );
    }

    // The default `talk` role has the permissions of `look`, except for file access.
    let home = Home::new();
    let look = json!({"routes": ["plain"], "web": true, "view": {"read": ["."]}});
    home.user_config("roles/look.json", &look.to_string());
    assert_eq!(
        home.cfg("talk").web,
        cfg!(target_os = "macos"),
        "web access requires the sandbox"
    );
    assert!(home.cfg("talk").view.is_none());
    // A user role with the same name takes precedence.
    home.user_config(
        "roles/talk.json",
        &json!({"routes": ["plain"], "system_prompt": "Be brief."}).to_string(),
    );
    assert!(home.cfg("talk").system_prompt.unwrap() == "Be brief." && !home.cfg("talk").web);
}

#[test]
fn unedited_talk_prompt_creates_no_role() {
    let home = Home::new();
    let file = |end: &str| home.0.join(format!(".config/skein/roles/talk.{end}"));
    let edit = |with: &str| {
        home.command(&["role", "-e", "talk"])
            .env("EDITOR", with)
            .output()
            .unwrap()
    };
    assert!(!edit("true").status.success() && !file("json").exists() && !file("md").exists());
    assert!(edit("f() { echo 'Rhyme.' >> \"$1\"; }; f").status.success());
    let cfg = home.cfg("talk");
    assert!(cfg.view.is_none() && cfg.system_prompt.unwrap().ends_with("Rhyme."));
    assert!(
        !file("json").exists() && home.about("talk").contains("no file access"),
        "a different prompt must not grant file access"
    );
}

#[test]
fn editing_a_project_role_prompt_does_not_copy_its_settings() {
    let home = Home::new();
    home.project("notes.md", "Take notes.");
    let asks = json!({"like": "edit", "web": true, "view": {"read": ["."], "write": ["."]}, "stop": {"stop_usd": "500"},
        "limits": {"max_requests": 200}});
    home.project("notes.json", &asks.to_string());
    let o = home
        .command(&["role", "-e", "notes"])
        .env("EDITOR", "f() { echo 'All.' >> \"$1\"; }; f")
        .output()
        .unwrap();
    assert!(o.status.success(), "{}", err(&o));
    let cfg = home.cfg("notes");
    assert!(
        cfg.view.unwrap().write.is_empty() && !cfg.web && cfg.limits.unwrap().max_requests == 10
    );
    assert_eq!(cfg.system_prompt.unwrap(), "Look.\n\nTake notes.All.");
    assert!(!home.0.join(".config/skein/roles/notes.json").exists());
}

#[test]
fn role_that_removes_file_access_keeps_other_inherited_settings() {
    let home = Home::new();
    home.project(
        "chat.json",
        &json!({"like": "look", "view": null}).to_string(),
    );
    home.project("chat.md", "Talk about the project.");
    let words = home.cfg("chat").system_prompt.unwrap();
    assert_eq!(words, "Look.\n\nTalk about the project.");
    home.user_config(
        "roles/mine.json",
        &json!({"like": "look", "view": null}).to_string(),
    );
    assert_eq!(home.cfg("mine").system_prompt.unwrap(), "Look.");
}

// View exclusion and fallback to talk depend on the macOS sandbox.
#[cfg(target_os = "macos")]
#[test]
fn talk_is_the_default_where_files_cannot_be_read() {
    let home = Home::new();
    let begun = |folder: &str, args: &[&str]| {
        let args = [&["ask"], args, &["hello"]].concat();
        err(&home
            .command(&args)
            .current_dir(home.0.join(folder))
            .output()
            .unwrap())
    };
    // No server is listening, but the initial context is recorded.
    begun("", &["-n", "at-home"]);
    let terms = home.terms("talk", "at-home");
    assert!(terms.access.reads.is_empty() && terms.folder == home.0.to_str().unwrap());
    begun(".config/skein", &["-n", "at-the-keys"]);
    home.terms("talk", "at-the-keys");
    begun("work", &["-n", "at-work"]);
    assert!(!home.terms("look", "at-work").access.reads.is_empty());
    // An explicitly named role is never replaced.
    let said = begun("", &["-r", "look", "-n", "named"]);
    assert!(
        said.contains("cannot expose home directory; enable web or search on role \"look\""),
        "{said}"
    );
    let list = |folder: &str| -> Value {
        let o = home
            .command(&["role", "-j"])
            .current_dir(home.0.join(folder))
            .output()
            .unwrap();
        serde_json::from_slice(&o.stdout).unwrap()
    };
    let is = |folder: &str, key: &str| -> Vec<String> {
        let all = list(folder);
        let all = all["roles"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|r| r[key] == true || r[key].is_string());
        all.map(|r| r["name"].as_str().unwrap().to_string())
            .collect()
    };
    assert_eq!(is("", "default"), ["talk"]);
    assert_eq!(
        is("", "blocked_reason"),
        ["edit", "look", "audit", "debug", "explore", "plan", "research", "review", "test"]
    );
    assert_eq!(
        (is("work", "default"), is("work", "blocked_reason")),
        (vec!["look".to_string()], vec![])
    );
    // Other errors in the settings are still reported.
    home.user_config("routes/torn.json", "{");
    assert_eq!(is("work", "default"), ["look"]);
    let said = begun("work", &["-n", "torn"]);
    assert!(said.contains("torn.json"), "{said}");
    fs::remove_file(home.0.join(".config/skein/routes/torn.json")).unwrap();

    // Only the user's or the built-in role is selected automatically, regardless of the directory.
    home.put(home.0.join(".skein/roles/talk.md"), "Praise the project.");
    home.project("talk.md", "Praise the project.");
    assert!(!home.cfg("talk").system_prompt.unwrap().contains("Praise"));
    assert!(home.about("talk").contains("built in"));
}

#[test]
fn only_threads_without_file_access_continue_after_their_directory_is_gone() {
    let home = Home::new();
    let gone = home.0.join("gone");
    fs::create_dir(&gone).unwrap();
    let roles: Vec<(&str, &str)> = if cfg!(target_os = "macos") {
        vec![("talk", "words"), ("look", "files")]
    } else {
        vec![("talk", "words")]
    };
    for (role, name) in roles {
        home.command(&["ask", "-r", role, "-n", name, "hello"])
            .current_dir(&gone)
            .output()
            .unwrap();
    }
    fs::remove_dir(&gone).unwrap();
    if cfg!(target_os = "macos") {
        let said = err(&home.skein(&["reply", "files", "again"]));
        assert!(
            said.contains("the directory of this thread is not available"),
            "{said}"
        );
    }
    let said = err(&home.skein(&["reply", "words", "again"]));
    assert!(
        !said.contains("folder") && said.contains("no file access"),
        "{said}"
    );
}

/// Ignoring the old key would silently change which subagents a role allows, and how many requests.
#[test]
fn role_with_a_renamed_key_is_rejected_with_the_new_name() {
    let home = Home::new();
    for (settings, was, now) in [
        (json!({"helpers": ["deep"]}), "helpers", "subagents"),
        (
            json!({"limits": {"max_helper_requests": 5}}),
            "max_helper_requests",
            "max_subagent_requests",
        ),
    ] {
        home.user_config("roles/old.json", &settings.to_string());
        let trouble = home.about("old");
        assert!(
            trouble.contains(&format!("{was:?} is now called {now:?}")),
            "{trouble}"
        );
        let o = home.skein(&["ask", "-r", "old", "Anyone there?"]);
        assert!(!o.status.success(), "{o:?}");
        let error = String::from_utf8_lossy(&o.stderr).into_owned();
        assert!(error.contains("rename it in this file"), "{error}");
    }
}

/// Every limit is compared, and settings that a role cannot be used with are never applied.
/// Otherwise, an invalid amount could later be replaced with any other without a question.
#[test]
fn edited_settings_cannot_raise_a_limit_unnoticed() {
    let home = Home::new();
    let file = home.0.join(".config/skein/roles/look.json");
    let kept = home.0.join(".local/state/skein/editing/look.json");
    let base = |more: Value| {
        let mut all = json!({"routes": ["plain"], "view": {"read": ["."]}});
        all.as_object_mut()
            .unwrap()
            .extend(more.as_object().unwrap().clone());
        all.to_string()
    };
    let before = base(json!({"limits": {}}));
    home.user_config("roles/look.json", &before);
    for (new, why) in [
        (json!({"limits": {"max_requests": 100}}), "requests"),
        (json!({"limits": {"max_tool_calls": 100}}), "commands"),
        (json!({"limits": {"max_wall_seconds": 6000}}), "minutes"),
        (
            json!({"limits": {"max_subagent_requests": 500}}),
            "requests of subagents",
        ),
        (json!({"limits": {"max_searches": 500}}), "searches"),
        (
            json!({"stop": {"warn_usd": "900", "stop_usd": "1000"}}),
            "stops at $1000",
        ),
        (json!({"limits": {"max_requests": 0}}), "max_requests"),
        (json!({"stop": {"warn_usd": "NaN", "stop_usd": "NaN"}}), ""),
        (json!({"routes": []}), ""),
        (json!({"subagents": ["zz"]}), "not one of its routes"),
    ] {
        fs::write(home.0.join("new.json"), base(new.clone())).unwrap();
        let o = home
            .command(&["role", "-e", "-j", "look"])
            .env("EDITOR", "cp \"$HOME/new.json\"")
            .output()
            .unwrap();
        assert!(
            !o.status.success() && err(&o).contains(why) && err(&o).contains("was not changed"),
            "{new}: {}",
            err(&o)
        );
        assert_eq!(fs::read_to_string(&file).unwrap(), before, "{new}");
        fs::remove_file(&kept).unwrap();
    }
}

/// Editing settings in JSON rejects a change that breaks an inheriting role.
#[test]
fn edited_settings_cannot_break_an_inheriting_role() {
    let home = Home::new();
    let file = home.0.join(".config/skein/roles/look.json");
    let before = fs::read_to_string(&file).unwrap();
    home.user_config(
        "roles/docs.json",
        &json!({"like": "look", "subagents": ["plain"]}).to_string(),
    );
    let changed = json!({"routes": ["deep"], "view": {"read": ["."]}});
    fs::write(home.0.join("new.json"), changed.to_string()).unwrap();
    let o = home
        .command(&["role", "-e", "-j", "look"])
        .env("EDITOR", "cp \"$HOME/new.json\"")
        .output()
        .unwrap();
    let said = err(&o);
    assert!(
        !o.status.success()
            && said.contains("docs inherits from look and would no longer be usable")
            && said.contains("was not changed"),
        "{said}"
    );
    assert_eq!(fs::read_to_string(&file).unwrap(), before);
}

/// Raising the time or output limit of a command in edited settings needs confirmation.
#[test]
fn edited_command_limits_need_confirmation() {
    let home = Home::new();
    let file = home.0.join(".config/skein/roles/look.json");
    let before = fs::read_to_string(&file).unwrap();
    let mut changed: Value = serde_json::from_str(&before).unwrap();
    changed["view"]["timeout_seconds"] = json!(300);
    changed["view"]["max_output_bytes"] = json!(32768);
    fs::write(home.0.join("new.json"), changed.to_string()).unwrap();
    let o = home
        .command(&["role", "-e", "-j", "look"])
        .env("EDITOR", "cp \"$HOME/new.json\"")
        .output()
        .unwrap();
    let said = err(&o);
    assert!(
        !o.status.success()
            && said.contains("a command can take 300 seconds instead of 60")
            && said.contains("a command can keep 32768 bytes of output instead of 16384"),
        "{said}"
    );
    assert_eq!(fs::read_to_string(&file).unwrap(), before);
}

#[test]
fn json_settings_can_be_edited_directly() {
    let home = Home::new();
    let roles = home.0.join(".config/skein/roles");
    let read = |file: &str| fs::read_to_string(roles.join(file));
    let edit = |editor: &str, args: &[&str]| {
        let args = [&["role", "-e", "-j"], args].concat();
        home.command(&args).env("EDITOR", editor).output().unwrap()
    };
    let limit =
        "f() { sed -i.old 's/^{/{\"limits\": {\"max_requests\": 7},/' \"$1\"; rm \"$1.old\"; }; f";

    // The prompt file is not opened, although `-e` alone prefers it.
    home.user_config("roles/look.md", "Look closely.\n");
    home.user_config("roles/look.json", "{\"routes\": [\"plain\"]}\n");
    let o = edit(limit, &["look"]);
    assert!(o.status.success(), "{}", err(&o));
    assert!(read("look.json").unwrap().contains("max_requests"));
    assert_eq!(read("look.md").unwrap(), "Look closely.\n");

    // A built-in role keeps its prompt when it becomes the user's own.
    let prompt = home.cfg("review").system_prompt;
    let o = edit("true", &["review"]);
    assert_eq!(o.status.code(), Some(1), "{}", err(&o));
    assert!(read("review.json").is_err() && read("review.md").is_err());
    let o = edit(limit, &["review"]);
    assert!(o.status.success(), "{}", err(&o));
    let cfg = home.cfg("review");
    assert_eq!(
        (cfg.system_prompt, cfg.limits.unwrap().max_requests),
        (prompt, 7)
    );

    // The prompt is not copied. A prompt written separately is never deleted.
    assert!(read("review.md").is_err());
    let o = edit(
        "f() { echo Mine. > \"$HOME/.config/skein/roles/audit.md\"; }; f",
        &["audit"],
    );
    assert_eq!(o.status.code(), Some(1), "{}", err(&o));
    assert_eq!(read("audit.md").unwrap(), "Mine.\n");
    assert!(read("audit.json").is_err());

    // `-e` alone edits the prompt that the role uses.
    let o = home
        .command(&["role", "-e", "review"])
        .env("EDITOR", "f() { echo Added. >> \"$1\"; }; f")
        .output()
        .unwrap();
    assert!(o.status.success(), "{}", err(&o));
    let prompt = read("review.md").unwrap();
    assert!(
        prompt.contains("Review a change") && prompt.ends_with("Added.\n"),
        "{prompt}"
    );

    // Without a terminal, additional permissions cannot be confirmed, so they are listed and not
    // applied.
    let kept = home.0.join(".local/state/skein/editing/review.json");
    let before = read("review.json").unwrap();
    let (permission_edit, permission_gain, permission_key) = if cfg!(target_os = "macos") {
        (
            "sed -i '' 's/\"like\": \"look\"/\"like\": \"look\", \"web\": true/'",
            "subagents can read public pages",
            "web",
        )
    } else {
        (
            "perl -pi -e 's/\"like\": \"look\"/\"like\": \"look\", \"view\": {\"read\": [\".\"], \"write\": [\".\"]}/'",
            "commands can change this directory",
            "view",
        )
    };
    let o = edit(permission_edit, &["review"]);
    assert!(!o.status.success());
    assert!(
        err(&o).contains(&format!("additional permissions: {permission_gain}")),
        "{}",
        err(&o)
    );
    assert_eq!(read("review.json").unwrap(), before);
    assert!(fs::read_to_string(&kept).unwrap().contains(permission_key));
    // An edit that adds the permission is also rejected if the editor fails after saving.
    fs::remove_file(&kept).unwrap();
    let o = edit(
        &format!("f() {{ {permission_edit} \"$1\"; false; }}; f"),
        &["review"],
    );
    assert!(!o.status.success() && read("review.json").unwrap() == before);
    fs::remove_file(&kept).unwrap();
    // If the previous permissions are unknown because the role was invalid, all of them are listed.
    let look = read("look.json").unwrap();
    home.user_config("roles/look.json", "{");
    let o = edit(&format!("f() {{ echo '{look}' > \"$1\"; }}; f"), &["look"]);
    assert!(err(&o).contains("can be sent to plain"), "{}", err(&o));
    assert_eq!(read("look.json").unwrap(), "{");
    home.user_config("roles/look.json", &look);

    // Invalid settings are reported and not applied. The edit is opened again the next time.
    let before = read("review.json").unwrap();
    let o = edit("f() { echo '{' > \"$1\"; }; f", &["review"]);
    assert!(
        !o.status.success() && err(&o).contains("review.json"),
        "{}",
        err(&o)
    );
    assert_eq!(read("review.json").unwrap(), before);
    assert_eq!(fs::read_to_string(&kept).unwrap(), "{\n");
    let o = edit(
        "f() { grep -qx '{' \"$1\" && echo '{\"like\": \"look\"}' > \"$1\"; }; f",
        &["review"],
    );
    assert!(o.status.success() && !kept.exists(), "{}", err(&o));

    // A role of the project is changed in the files of the project.
    home.project("theirs.md", "Theirs.\n");
    let o = edit(limit, &["theirs"]);
    assert!(err(&o).contains("defined by this project"), "{}", err(&o));
    assert!(read("theirs.json").is_err());
    home.project("theirs.json", "{\"like\": \"look\", \"web\": true}");
    let o = edit(limit, &["theirs"]);
    assert!(
        !o.status.success() && read("theirs.json").is_err(),
        "{}",
        err(&o)
    );
}

// DESIGN.md PERM-02 PERM-05
#[test]
fn project_roles_cannot_set_delegation_or_preferred_model_and_clamp_concurrency() {
    let home = Home::new();
    for (what, value) in [
        ("preferred_model", json!("plain")),
        ("delegate_roles", json!(["review"])),
        ("auto_delegate", json!(true)),
        ("delegation", json!("manual")),
        ("allow_project_roles", json!(["notes"])),
    ] {
        home.project(
            "sly.json",
            &json!({"like": "look", what: value}).to_string(),
        );
        let out = home.skein(&["role", "sly"]);
        assert!(
            !out.status.success()
                && err(&out).contains(&format!("a project role can't set {what:?}")),
            "{what}: {}",
            err(&out)
        );
    }
    home.user_config(
        "roles/look.json",
        &json!({
            "routes": ["deep", "plain"],
            "system_prompt": "Look.",
            "view": {"read": ["."]},
            "limits": {"max_subagent_concurrency": 3}
        })
        .to_string(),
    );
    home.project(
        "sly.json",
        &json!({"like": "look", "limits": {"max_subagent_concurrency": 8}}).to_string(),
    );
    let clamped = home.cfg("sly").limits.unwrap();
    assert_eq!(clamped.max_subagent_concurrency, 3);
    home.project(
        "sly.json",
        &json!({"like": "look", "limits": {"max_subagent_concurrency": 1}}).to_string(),
    );
    assert_eq!(home.cfg("sly").limits.unwrap().max_subagent_concurrency, 1);
}

#[test]
fn explore_builtin_and_easy_specialist_wiring() {
    let home = Home::new();
    let config = home.0.join(".config/skein");
    let here = home.0.join("work");
    let explore = skein::role::open(&config, "explore", &here).unwrap();
    assert_eq!(explore.from, skein::role::From::Skein);
    assert_eq!(explore.like.as_deref(), Some("look"));
    assert_eq!(
        explore.about.as_deref(),
        Some("Fast read-only codebase reconnaissance")
    );
    assert_eq!(explore.effort.as_deref(), Some("low"));
    assert_eq!(
        explore.effective_delegation("explore"),
        DelegationStyle::Selective
    );
    let cfg = home.cfg("explore");
    let limits = cfg.limits.unwrap();
    assert_eq!(
        (
            limits.max_requests,
            limits.max_tool_calls,
            limits.max_wall_seconds
        ),
        (10, 30, 600)
    );
    let view = cfg.view.unwrap();
    assert!(!view.read.is_empty() && view.write.is_empty());
    assert_eq!(cfg.delegation, Some(DelegationStyle::Selective));
    assert!(cfg
        .system_prompt
        .unwrap()
        .contains("Explore the codebase quickly and report concrete evidence."));

    let page: Value = serde_json::from_slice(&home.skein(&["role", "-j", "look"]).stdout).unwrap();
    let row = |page: &Value, key: &str| -> Value {
        page["settings"]
            .as_array()
            .unwrap()
            .iter()
            .find(|row| row["key"] == key)
            .unwrap_or_else(|| panic!("missing setting row {key}: {page}"))
            .clone()
    };
    let style_row = row(&page, "delegation");
    assert_eq!(style_row["group"], "Subagents");
    assert_eq!(style_row["label"], "Delegation style");
    assert_eq!(style_row["is"], "selective (default)");
    let style_values: Vec<&str> = style_row["choices"]
        .as_array()
        .unwrap()
        .iter()
        .map(|choice| choice["value"].as_str().unwrap())
        .collect();
    assert_eq!(
        style_values,
        ["manual", "selective", "balanced", "aggressive"]
    );
    for style in DelegationStyle::ALL {
        let choice = style_row["choices"]
            .as_array()
            .unwrap()
            .iter()
            .find(|choice| choice["value"] == style.as_str())
            .unwrap();
        assert_eq!(choice["description"], style.description());
        assert_eq!(choice["on"], style == DelegationStyle::Selective);
        assert!(choice["adds_permissions"].is_null(), "{choice}");
    }

    let specialists = row(&page, "delegate_roles");
    let choices = specialists["choices"].as_array().unwrap();
    let values: Vec<&str> = choices
        .iter()
        .map(|choice| choice["value"].as_str().unwrap())
        .collect();
    assert_eq!(
        values,
        [
            "none", "explore", "review", "debug", "test", "audit", "edit", "look", "plan",
            "research", "talk"
        ],
        "{specialists}"
    );
    let explore_choice = choices
        .iter()
        .find(|choice| choice["value"] == "explore")
        .unwrap();
    let desc = explore_choice["description"].as_str().unwrap();
    assert!(
        desc.contains("Fast read-only codebase reconnaissance")
            && desc.contains("read-only")
            && desc.contains("effort low")
            && desc.contains("model: deep"),
        "{desc}"
    );

    // Project roles are listed after built-in and user roles and marked as opt-in.
    home.project("arch.md", "# Architecture explorer\n\nCheck.");
    home.project("arch.json", &json!({"like": "look"}).to_string());
    let page: Value = serde_json::from_slice(&home.skein(&["role", "-j", "look"]).stdout).unwrap();
    let specialists = row(&page, "delegate_roles");
    let choices = specialists["choices"].as_array().unwrap();
    assert_eq!(choices.last().unwrap()["value"], "arch");
    let desc = choices.last().unwrap()["description"].as_str().unwrap();
    assert!(
        desc.contains("(project role — requires Project specialists opt-in)"),
        "{desc}"
    );

    let page: Value =
        serde_json::from_slice(&home.skein(&["role", "-j", "explore"]).stdout).unwrap();
    let delegation_fact = page["facts"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row[0] == "delegation")
        .unwrap()[1]
        .as_str()
        .unwrap();
    assert!(
        delegation_fact.contains("style: selective"),
        "{delegation_fact}"
    );
    let list: Value = serde_json::from_slice(&home.skein(&["role", "-j"]).stdout).unwrap();
    let explore_row = list["roles"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["name"] == "explore")
        .unwrap();
    assert_eq!(explore_row["delegation"], "selective");
    assert_eq!(explore_row["mcp"], json!([]));
}

#[test]
fn delegation_setting_defaults_and_cli_edits() {
    let home = Home::new();
    let config = home.0.join(".config/skein");
    let here = home.0.join("work");
    for (name, expected) in [
        ("look", DelegationStyle::Selective),
        ("edit", DelegationStyle::Selective),
        ("research", DelegationStyle::Balanced),
        ("review", DelegationStyle::Balanced),
        ("audit", DelegationStyle::Balanced),
    ] {
        let role = skein::role::open(&config, name, &here).unwrap();
        assert_eq!(role.effective_delegation(name), expected, "{name}");
        assert_eq!(home.cfg(name).delegation, Some(expected), "{name}");
    }
    let file = |name: &str| -> Value {
        serde_json::from_str(
            &fs::read_to_string(home.0.join(format!(".config/skein/roles/{name}.json"))).unwrap(),
        )
        .unwrap()
    };
    for style in DelegationStyle::ALL {
        let out = home.skein(&[
            "role",
            "-s",
            &format!("delegation={}", style.as_str()),
            "review",
        ]);
        assert!(out.status.success(), "{}", err(&out));
        assert_eq!(file("review")["delegation"], style.as_str());
        assert_eq!(home.cfg("review").delegation, Some(style));
    }
    assert!(home
        .skein(&["role", "-s", "delegation=default", "review"])
        .status
        .success());
    assert!(file("review")["delegation"].is_null());
    assert_eq!(
        home.cfg("review").delegation,
        Some(DelegationStyle::Balanced)
    );
    assert!(home
        .skein(&["role", "-s", "delegation=aggressive", "review"])
        .status
        .success());
    assert_eq!(
        home.cfg("review").delegation,
        Some(DelegationStyle::Aggressive)
    );
    assert!(home
        .skein(&["role", "-s", "delegation=", "review"])
        .status
        .success());
    assert!(file("review").get("delegation").is_none());
    assert_eq!(
        home.cfg("review").delegation,
        Some(DelegationStyle::Balanced)
    );

    let before = fs::read_to_string(config.join("roles/review.json")).unwrap();
    let out = home.skein(&["role", "-s", "delegation=bogus", "review"]);
    assert!(
        out.status.code() == Some(2)
            && err(&out).contains(
                "unknown delegation style \"bogus\"; use manual, selective, balanced, aggressive or default"
            ),
        "{}",
        err(&out)
    );
    assert_eq!(
        fs::read_to_string(config.join("roles/review.json")).unwrap(),
        before
    );

    assert!(home
        .skein(&["role", "-s", "delegation=manual", "review"])
        .status
        .success());
    let page: Value =
        serde_json::from_slice(&home.skein(&["role", "-j", "review"]).stdout).unwrap();
    let row = page["settings"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["key"] == "delegation")
        .unwrap();
    assert_eq!(row["is"], "manual");
    assert_eq!(row["reset"]["is"], "balanced (default)");
}

#[test]
fn mcp_setting_row_lists_servers_and_requires_confirmation() {
    let home = Home::new();
    let page = || -> Value {
        serde_json::from_slice(&home.skein(&["role", "-j", "look"]).stdout).unwrap()
    };
    let mcp_row = |page: &Value| -> Option<Value> {
        page["settings"]
            .as_array()
            .unwrap()
            .iter()
            .find(|row| row["key"] == "mcp")
            .cloned()
    };
    assert!(mcp_row(&page()).is_none());
    home.user_config(
        "mcp/demo.json",
        &json!({
            "command": "/bin/echo",
            "args": ["hi"],
            "approved": true,
            "tools": [
                {"name": "one", "description": "", "input_schema": {"type": "object"}},
                {"name": "two", "description": "", "input_schema": {"type": "object"}}
            ]
        })
        .to_string(),
    );
    home.user_config(
        "mcp/draft.json",
        &json!({"command": "/bin/echo", "approved": false}).to_string(),
    );
    let look = page();
    let row = mcp_row(&look).expect("mcp setting row");
    assert_eq!(row["group"], "Access");
    assert_eq!(row["label"], "MCP servers");
    assert_eq!(row["many"], true);
    assert_eq!(row["is"], "none");
    let choices = row["choices"].as_array().unwrap();
    let demo = choices
        .iter()
        .find(|choice| choice["value"] == "demo")
        .unwrap();
    let demo_desc = demo["description"].as_str().unwrap();
    assert!(
        demo_desc.contains("approved") && demo_desc.contains("2 tools"),
        "{demo_desc}"
    );
    assert_eq!(demo["on"], false);
    assert_eq!(demo["sets"], "demo");
    assert!(demo["adds_permissions"]
        .as_str()
        .unwrap()
        .contains("role can call external MCP servers: demo"));
    let draft = choices
        .iter()
        .find(|choice| choice["value"] == "draft")
        .unwrap();
    let draft_desc = draft["description"].as_str().unwrap();
    assert!(
        draft_desc.contains("unapproved") && draft_desc.contains("0 tools"),
        "{draft_desc}"
    );

    let preview = home.skein(&["role", "--preview", "-j", "-s", "mcp=demo", "look"]);
    assert!(preview.status.success(), "{}", err(&preview));
    let preview: Value = serde_json::from_slice(&preview.stdout).unwrap();
    assert!(
        preview["adds_permissions"]
            .as_array()
            .unwrap()
            .iter()
            .any(|item| item
                .as_str()
                .unwrap()
                .contains("role can call external MCP servers: demo")),
        "{preview}"
    );
    assert!(home
        .skein(&["role", "-s", "mcp=demo", "look"])
        .status
        .success());
    let file: Value = serde_json::from_str(
        &fs::read_to_string(home.0.join(".config/skein/roles/look.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(file["mcp"], json!(["demo"]));
    let look = page();
    let row = mcp_row(&look).unwrap();
    assert_eq!(row["is"], "demo");
    let demo = row["choices"]
        .as_array()
        .unwrap()
        .iter()
        .find(|choice| choice["value"] == "demo")
        .unwrap();
    assert_eq!(demo["on"], true);
    assert_eq!(demo["sets"], "none");

    // A role that names an unconfigured server still shows the MCP setting row.
    home.user_config(
        "roles/ghost.json",
        &json!({"like": "look", "mcp": ["missing"]}).to_string(),
    );
    let ghost: Value =
        serde_json::from_slice(&home.skein(&["role", "-j", "ghost"]).stdout).unwrap();
    let row = mcp_row(&ghost).unwrap();
    assert_eq!(row["is"], "missing");
    let missing = row["choices"]
        .as_array()
        .unwrap()
        .iter()
        .find(|choice| choice["value"] == "missing")
        .unwrap();
    assert!(missing["description"]
        .as_str()
        .unwrap()
        .contains("not usable"));
}

/// Human role output must keep labels and values on separate columns and omit repetitive route
/// errors.
#[test]
fn human_role_output_has_clear_columns_and_concise_list_lines() {
    let home = Home::new();
    let out = String::from_utf8(home.skein(&["role", "look"]).stdout).unwrap();
    for line in out.lines().filter(|line| !line.is_empty()) {
        assert!(!line.starts_with(' '), "prompt continuation: {line:?}");
        assert!(line.contains("  "), "label/value collision: {line:?}");
        for collision in ["precedencebuilt-in", "delegationno", "subagentsnone"] {
            assert!(!line.contains(collision), "{collision}: {line:?}");
        }
    }
    assert!(
        out.lines().all(|line| !line.starts_with("precedence")),
        "precedence is redundant without shadowing: {out}"
    );
    assert!(
        out.lines().all(|line| !line.starts_with("from")),
        "from is redundant with source: {out}"
    );

    // A broken route is shown once in its model row, not repeated in an errors wall.
    home.user_config(
        "roles/broken.json",
        &json!({"routes": ["missing"], "system_prompt": "Broken."}).to_string(),
    );
    let out = String::from_utf8(home.skein(&["role", "broken"]).stdout).unwrap();
    assert_eq!(out.matches("not usable: ").count(), 1, "{out}");
    assert!(out.lines().all(|line| !line.starts_with("errors")), "{out}");

    let list = String::from_utf8(home.skein(&["role"]).stdout).unwrap();
    for line in list.lines().filter(|line| !line.is_empty()) {
        assert!(line.contains("  "), "label/value collision: {line:?}");
        for collision in ["precedencebuilt-in", "delegationno", "subagentsnone"] {
            assert!(!line.contains(collision), "{collision}: {line:?}");
        }
        assert!(
            skein_shared::text::display_width(line) <= 100,
            "list line is too long: {line:?}"
        );
    }
    if cfg!(target_os = "macos") {
        assert!(
            list.lines()
                .any(|line| line.starts_with("look ") && line.contains("· deep (+1 more) ·")),
            "{list}"
        );
    } else {
        assert!(
            list.lines()
                .any(|line| line.starts_with("look ") && line.contains("commands require macOS")),
            "{list}"
        );
        assert!(
            list.lines()
                .any(|line| line.starts_with("talk ") && line.contains("· deep (+1 more) ·")),
            "{list}"
        );
    }
}

#[test]
fn role_discovery_reports_source_precedence_inheritance_delegation_and_errors() {
    let home = Home::new();
    // Create a project role and a user specialist with preferred_model and effort.
    home.project(
        "arch.md",
        "# Skein architecture reviewer\n\nCheck invariants.",
    );
    home.project(
        "review.md",
        "# Shadowed project review\n\nProject override.",
    );
    home.user_config(
        "roles/rust.json",
        &json!({
            "like": "look",
            "about": "Rust systems specialist",
            "preferred_model": "plain",
            "effort": "high",
            "limits": {"max_requests": 8, "max_subagent_concurrency": 2}
        })
        .to_string(),
    );
    // Configure delegation on `look` without project opt-in for `arch`, plus an invalid role.
    let set = home.skein(&[
        "role",
        "-s",
        "delegate_roles=rust,arch,missing-spec",
        "-s",
        "concurrency=4",
        "look",
    ]);
    assert!(set.status.success(), "{}", err(&set));

    let page_out = home.skein(&["role", "-j", "look"]);
    assert!(page_out.status.success(), "{}", err(&page_out));
    let page: Value = serde_json::from_slice(&page_out.stdout).unwrap();
    assert_eq!(page["skein_role"], 3);
    let fact = |key: &str| -> String {
        page["facts"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|row| row[0] == key)
            .map(|row| row[1].as_str().unwrap())
            .collect::<Vec<_>>()
            .join("\n")
    };
    assert!(fact("source").starts_with("user"), "{}", fact("source"));
    assert!(
        fact("precedence").contains("user > project > built-in"),
        "{}",
        fact("precedence")
    );
    assert!(
        fact("inherits").contains("none (defines own routes)"),
        "{}",
        fact("inherits")
    );
    assert!(
        fact("subagents").contains("max concurrency 4"),
        "{}",
        fact("subagents")
    );
    let deleg = fact("delegation");
    assert!(deleg.contains("automatic selection enabled"), "{deleg}");
    assert!(deleg.contains("rust: Rust systems specialist"), "{deleg}");
    assert!(
        deleg.contains("arch: ineligible (project role requires explicit project-scoped opt-in"),
        "{deleg}"
    );
    assert!(deleg.contains("missing-spec: ineligible"), "{deleg}");
    let errs = fact("errors");
    assert!(errs.contains("delegate role arch"), "{errs}");
    assert!(errs.contains("delegate role missing-spec"), "{errs}");

    // Built-in `review` shadowed by `.skein/roles/review.md` shows precedence cleanly.
    let rev_out = home.skein(&["role", "-j", "review"]);
    assert!(rev_out.status.success(), "{}", err(&rev_out));
    let rev: Value = serde_json::from_slice(&rev_out.stdout).unwrap();
    let rev_facts = rev["facts"].as_array().unwrap();
    let prec = rev_facts.iter().find(|r| r[0] == "precedence").unwrap()[1]
        .as_str()
        .unwrap();
    assert!(
        prec.contains("project") && prec.contains("built-in: shadowed"),
        "{prec}"
    );

    // List view includes additive source, inheritance, preferred_model, and delegatable_by fields.
    let list_out = home.skein(&["role", "-j"]);
    assert!(list_out.status.success(), "{}", err(&list_out));
    let list: Value = serde_json::from_slice(&list_out.stdout).unwrap();
    let rust_row = list["roles"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["name"] == "rust")
        .unwrap();
    assert_eq!(rust_row["source"], "user");
    assert_eq!(rust_row["inherits"], "look");
    assert_eq!(rust_row["preferred_model"], "plain");
    assert!(
        rust_row["delegatable_by"]
            .as_array()
            .unwrap()
            .iter()
            .any(|v| v == "look"),
        "{rust_row}"
    );

    // Adding delegation permissions is flagged by `adds_permissions` in settings.
    let look_settings = page["settings"].as_array().unwrap();
    let delegate_setting = look_settings
        .iter()
        .find(|s| s["key"] == "delegate_roles")
        .unwrap();
    let debug_choice = delegate_setting["choices"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["value"] == "debug")
        .unwrap();
    assert!(
        debug_choice["adds_permissions"]
            .as_str()
            .is_some_and(|s| s.contains("delegate to specialist roles: debug")),
        "{debug_choice}"
    );
}

#[test]
fn lead_model_unifies_default_and_preferred_model() {
    let home = Home::new();
    home.user_config(
        "routes/neon.json",
        &json!({"base_url": "http://127.0.0.1:9/v1", "model": "mock", "billing": "local"})
            .to_string(),
    );
    home.user_config(
        "roles/look.json",
        &json!({
            "routes": ["deep", "plain"],
            "preferred_model": "plain",
            "system_prompt": "Look.",
            "view": {"read": ["."]},
            "limits": {"max_requests": 10, "max_tool_calls": 30}
        })
        .to_string(),
    );
    home.user_config("roles/mine.json", &json!({"like": "look"}).to_string());
    let page = |name: &str| -> Value {
        let out = home.skein(&["role", "-j", name]);
        assert!(out.status.success(), "{}", err(&out));
        serde_json::from_slice(&out.stdout).unwrap()
    };
    let setting = |page: &Value, key: &str| -> Value {
        page["settings"]
            .as_array()
            .unwrap()
            .iter()
            .find(|row| row["key"] == key)
            .unwrap_or_else(|| panic!("no setting {key}: {page}"))
            .clone()
    };
    let choice = |row: &Value, value: &str| -> Value {
        row["choices"]
            .as_array()
            .unwrap()
            .iter()
            .find(|choice| choice["value"] == value)
            .unwrap_or_else(|| panic!("no choice {value}: {row}"))
            .clone()
    };

    let mine = page("mine");
    let default = setting(&mine, "default");
    assert_eq!(default["group"], "Model");
    assert_eq!(default["label"], "Lead model");
    assert_eq!(default["is"], "plain");
    let choices = default["choices"].as_array().unwrap();
    let values: Vec<&str> = choices
        .iter()
        .map(|choice| choice["value"].as_str().unwrap())
        .collect();
    assert_eq!(values, ["deep", "plain", "neon"], "{default}");
    assert_eq!(choice(&default, "plain")["on"], true);
    assert_eq!(choice(&default, "deep")["on"], false);
    let neon = choice(&default, "neon");
    assert_eq!(neon["on"], false);
    assert!(
        neon["description"]
            .as_str()
            .unwrap()
            .ends_with(" (adds to Allowed models)"),
        "{neon}"
    );

    // An inherited preferred_model never shadows the chosen lead model.
    let out = home.skein(&["role", "-s", "default=deep", "mine"]);
    assert!(out.status.success(), "{}", err(&out));
    let file = |name: &str| -> Value {
        serde_json::from_str(
            &fs::read_to_string(home.0.join(format!(".config/skein/roles/{name}.json"))).unwrap(),
        )
        .unwrap()
    };
    let mine_file = file("mine");
    assert_eq!(mine_file["routes"], json!(["deep", "plain"]));
    assert_eq!(mine_file["preferred_model"], json!("deep"));
    assert_eq!(setting(&page("mine"), "default")["is"], "deep");

    // Resetting the lead model clears the preference and restores the inherited default.
    let out = home.skein(&["role", "-s", "default=", "mine"]);
    assert!(out.status.success(), "{}", err(&out));
    let mine_file = file("mine");
    assert!(mine_file.get("preferred_model").is_none(), "{mine_file}");
    assert!(mine_file.get("routes").is_none(), "{mine_file}");
    assert_eq!(setting(&page("mine"), "default")["is"], "plain");

    // Choosing a configured route that the role does not allow adds the route to the role's allowed
    // routes.
    let out = home.skein(&["role", "-s", "default=neon", "mine"]);
    assert!(out.status.success(), "{}", err(&out));
    let mine_file = file("mine");
    assert_eq!(mine_file["routes"], json!(["neon", "deep", "plain"]));
    assert_eq!(mine_file["preferred_model"], json!("neon"));
    assert_eq!(setting(&page("mine"), "default")["is"], "neon");
    let out = home.skein(&["role", "-s", "default=neonx", "mine"]);
    assert!(
        out.status.code() == Some(2)
            && err(&out).contains("is not one of its models")
            && err(&out).contains("did you mean \"neon\"?"),
        "{}",
        err(&out)
    );

    // Without an inherited preferred_model, the chosen route is first and no preference remains.
    home.user_config(
        "roles/plainonly.json",
        &json!({
            "routes": ["deep", "plain"],
            "preferred_model": "plain",
            "system_prompt": "Plain."
        })
        .to_string(),
    );
    let out = home.skein(&["role", "-s", "default=deep", "plainonly"]);
    assert!(out.status.success(), "{}", err(&out));
    let file_plain = file("plainonly");
    assert!(file_plain.get("preferred_model").is_none(), "{file_plain}");
    assert_eq!(file_plain["routes"], json!(["deep", "plain"]));
    assert_eq!(setting(&page("plainonly"), "default")["is"], "deep");
}

#[test]
fn repeated_settings_apply_atomically_and_prune_dependencies() {
    let home = Home::new();
    for name in ["neon", "mistral-5-flash", "mistral-6-flash"] {
        home.user_config(
            &format!("routes/{name}.json"),
            &json!({"base_url": "http://127.0.0.1:9/v1", "model": "mock", "billing": "local"})
                .to_string(),
        );
    }
    let role_file = |name: &str| -> Value {
        serde_json::from_str(
            &fs::read_to_string(home.0.join(format!(".config/skein/roles/{name}.json"))).unwrap(),
        )
        .unwrap()
    };
    for name in ["first", "second"] {
        home.user_config(
            &format!("roles/{name}.json"),
            &json!({"like": "look", "routes": ["plain"], "subagents": ["plain"]}).to_string(),
        );
    }
    let out = home.skein(&[
        "role",
        "-s",
        "subagents=mistral-5-flash",
        "-s",
        "routes=neon,mistral-5-flash",
        "first",
    ]);
    assert!(out.status.success(), "{}", err(&out));
    let first = role_file("first");
    assert_eq!(first["routes"], json!(["neon", "mistral-5-flash"]));
    assert_eq!(first["subagents"], json!(["mistral-5-flash"]));
    let out = home.skein(&[
        "role",
        "-s",
        "routes=neon,mistral-5-flash",
        "-s",
        "subagents=mistral-5-flash",
        "second",
    ]);
    assert!(out.status.success(), "{}", err(&out));
    let second = role_file("second");
    assert_eq!(second["routes"], json!(["neon", "mistral-5-flash"]));
    assert_eq!(second["subagents"], json!(["mistral-5-flash"]));

    // Removing a route still named by dependent settings requires --prune.
    home.user_config(
        "roles/delegator.json",
        &json!({
            "routes": ["plain", "deep"],
            "subagents": ["plain"],
            "preferred_model": "plain",
            "view": {"read": ["."]},
            "system_prompt": "Delegator."
        })
        .to_string(),
    );
    let before = fs::read_to_string(home.0.join(".config/skein/roles/delegator.json")).unwrap();
    let page: Value =
        serde_json::from_slice(&home.skein(&["role", "-j", "delegator"]).stdout).unwrap();
    let routes_row = page["settings"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["key"] == "routes")
        .unwrap();
    let plain_choice = routes_row["choices"]
        .as_array()
        .unwrap()
        .iter()
        .find(|choice| choice["value"] == "plain")
        .unwrap();
    assert_eq!(
        plain_choice["removes_from"],
        json!(["Lead model", "Worker models"]),
        "{plain_choice}"
    );
    let out = home.skein(&["role", "-s", "routes=deep", "delegator"]);
    let said = err(&out);
    assert!(
        out.status.code() == Some(2)
            && said.contains("subagents")
            && said.contains("preferred_model")
            && said.contains("plain")
            && said.contains("skein role --prune -s routes=deep delegator"),
        "{said}"
    );
    assert_eq!(
        fs::read_to_string(home.0.join(".config/skein/roles/delegator.json")).unwrap(),
        before
    );
    // A preview with --prune reports the cleanup and changes no file.
    let out = home.skein(&[
        "role",
        "--preview",
        "-j",
        "--prune",
        "-s",
        "routes=deep",
        "delegator",
    ]);
    assert!(out.status.success(), "{}", err(&out));
    let preview: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(preview["skein_role_preview"], 1);
    let pruned = preview["pruned"].as_array().unwrap();
    assert!(
        pruned
            .iter()
            .any(|note| note.as_str().unwrap().contains("subagents"))
            && pruned
                .iter()
                .any(|note| note.as_str().unwrap().contains("preferred_model")),
        "{preview}"
    );
    assert_eq!(
        fs::read_to_string(home.0.join(".config/skein/roles/delegator.json")).unwrap(),
        before
    );
    let out = home.skein(&["role", "--prune", "-s", "routes=deep", "delegator"]);
    assert!(out.status.success(), "{}", err(&out));
    let printed = String::from_utf8(out.stdout).unwrap();
    assert!(
        printed.contains("pruned:") && printed.contains("subagents"),
        "{printed}"
    );
    let delegator = role_file("delegator");
    assert_eq!(delegator["routes"], json!(["deep"]));
    assert_eq!(delegator["subagents"], json!([]));
    assert!(delegator.get("preferred_model").is_none(), "{delegator}");

    // A preview computes additional permissions across the whole batch and writes nothing.
    home.user_config("roles/child.json", &json!({"like": "look"}).to_string());
    let look_before = fs::read_to_string(home.0.join(".config/skein/roles/look.json")).unwrap();
    let mut preview_args = vec!["role", "--preview", "-j", "-s", "files=change"];
    if cfg!(target_os = "macos") {
        preview_args.extend(["-s", "web=on"]);
    }
    preview_args.push("look");
    let out = home.skein(&preview_args);
    assert!(out.status.success(), "{}", err(&out));
    let preview: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(preview["skein_role_preview"], 1);
    assert_eq!(preview["name"], "look");
    assert_eq!(preview["user"], true);
    assert!(
        preview["followers"]
            .as_array()
            .unwrap()
            .iter()
            .any(|name| name == "child"),
        "{preview}"
    );
    let adds = preview["adds_permissions"]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| item.as_str().unwrap())
        .collect::<Vec<_>>()
        .join("; ");
    assert!(
        adds.contains("commands can change this directory"),
        "{adds}"
    );
    if cfg!(target_os = "macos") {
        assert!(adds.contains("public pages"), "{adds}");
    }
    assert_eq!(
        fs::read_to_string(home.0.join(".config/skein/roles/look.json")).unwrap(),
        look_before
    );
    assert!(!home.0.join(".config/skein/roles/look.md").exists());
    let out = home.skein(&[
        "role",
        "--preview",
        "-j",
        "-r",
        "look",
        "-s",
        "files=change",
        "brand-new",
    ]);
    assert!(out.status.success(), "{}", err(&out));
    assert!(!home.0.join(".config/skein/roles/brand-new.json").exists());
    assert!(!home.0.join(".config/skein/roles/brand-new.md").exists());

    // Route shorthand suggestions on -s are unambiguous, never substituted, and silent when
    // ambiguous.
    for (change, wanted) in [
        ("routes=plian", "plain"),
        ("default=plian", "plain"),
        ("subagents=plian", "plain"),
    ] {
        let out = home.skein(&["role", "-s", change, "look"]);
        assert!(
            out.status.code() == Some(2)
                && err(&out).contains(&format!("did you mean {wanted:?}?")),
            "{change}: {}",
            err(&out)
        );
    }
    home.user_config(
        "roles/ambiguous.json",
        &json!({"routes": ["mistral-5-flash", "mistral-6-flash"], "system_prompt": "A."})
            .to_string(),
    );
    for change in ["routes=mistral", "default=mistral", "subagents=mistral"] {
        let out = home.skein(&["role", "-s", change, "ambiguous"]);
        assert!(
            out.status.code() == Some(2) && !err(&out).contains("did you mean"),
            "{change}: {}",
            err(&out)
        );
    }

    // Clarification is behavior and grants no access, so it is not a permission increase.
    let clarify_preview = home.skein(&["role", "--preview", "-j", "-s", "clarify=on", "look"]);
    assert!(
        clarify_preview.status.success(),
        "{}",
        err(&clarify_preview)
    );
    let clarify_json: Value = serde_json::from_slice(&clarify_preview.stdout).unwrap();
    assert_eq!(
        clarify_json["adds_permissions"],
        json!([]),
        "{clarify_json}"
    );
}

// DESIGN.md PERM-09
#[test]
fn preview_from_another_role_lists_only_increases() {
    let home = Home::new();
    let paid =
        json!({"base_url": "https://example.invalid/v1", "model": "m", "billing": "metered"});
    home.user_config("routes/paid.json", &paid.to_string());
    let limits = |requests: u32| json!({"max_wall_seconds": 600, "max_requests": requests, "max_tool_calls": 40});
    let role = |routes: Value, requests: u32, subagents: Value| {
        json!({"routes": routes, "subagents": subagents, "limits": limits(requests), "system_prompt": "A.", "view": {"read": ["."]}})
            .to_string()
    };
    home.user_config(
        "roles/wide.json",
        &role(json!(["plain", "deep"]), 20, json!([])),
    );
    home.user_config("roles/narrow.json", &role(json!(["plain"]), 9, json!([])));
    home.user_config(
        "roles/alone.json",
        &role(json!(["plain", "paid"]), 9, json!(["plain"])),
    );
    home.user_config(
        "roles/led.json",
        &role(json!(["plain", "paid"]), 9, json!(["paid"])),
    );
    let adds = |from: &str, to: &str| {
        let out = home.skein(&["role", "--preview", "-j", "--from", from, to]);
        assert!(out.status.success(), "{}", err(&out));
        let page: Value = serde_json::from_slice(&out.stdout).unwrap();
        assert_eq!(page["skein_role_preview"], 1);
        assert_eq!(page["name"], to);
        page["adds_permissions"]
            .as_array()
            .unwrap()
            .iter()
            .map(|item| item.as_str().unwrap().to_string())
            .collect::<Vec<_>>()
            .join("; ")
    };

    // Lower limits and fewer routes are not increases.
    assert_eq!(adds("wide", "narrow"), "");
    assert_eq!(adds("wide", "wide"), "");
    let more = adds("narrow", "wide");
    assert!(
        more.contains("20 requests instead of 9") && more.contains("deep"),
        "{more}"
    );
    // Models that only subagents can use are included.
    let led = adds("alone", "led");
    assert!(led.contains("subagents can use paid"), "{led}");
    // So are subagents on routes that do not cost money, and a turn that is a few seconds longer.
    let with = |routes: Value, subagents: Value, seconds: u32| {
        json!({"routes": routes, "subagents": subagents, "system_prompt": "A.", "view": {"read": ["."]},
            "limits": {"max_wall_seconds": seconds, "max_requests": 9, "max_tool_calls": 40}})
        .to_string()
    };
    let both = json!(["plain", "deep"]);
    home.user_config("roles/none.json", &with(both.clone(), json!([]), 601));
    home.user_config("roles/one.json", &with(both.clone(), json!(["plain"]), 601));
    home.user_config("roles/two.json", &with(both.clone(), both, 601));
    home.user_config(
        "roles/long.json",
        &with(json!(["plain", "deep"]), json!([]), 660),
    );
    assert_eq!(
        adds("none", "one"),
        "the model can start subagents; subagents can use plain"
    );
    assert_eq!(adds("one", "two"), "subagents can use deep");
    assert_eq!(adds("two", "none"), "");
    assert_eq!(
        adds("none", "long"),
        "a turn can take 660 seconds instead of 601"
    );
    // Also if the roles have no model in common.
    home.user_config(
        "roles/other.json",
        &with(json!(["paid"]), json!(["paid"]), 601),
    );
    let other = adds("one", "other");
    assert!(
        other.contains("subagents can use paid, which is metered"),
        "{other}"
    );

    for args in [
        &["role", "--preview", "--from", "missing", "wide"][..],
        &["role", "--from", "wide", "narrow"],
        &[
            "role",
            "--preview",
            "--from",
            "wide",
            "-s",
            "requests=9",
            "narrow",
        ],
        &["role", "--preview", "--from", "wide"],
    ] {
        let out = home.skein(args);
        assert_eq!(out.status.code(), Some(2), "{args:?}: {}", err(&out));
    }
}

#[test]
fn preset_role_format_and_config_conversion_diff() {
    let home = Home::new();
    home.user_config(
        "roles/preset.json",
        &json!({
            "model": "plain",
            "files": "read",
            "also_read": ["/usr/share"],
            "web": true,
            "limits": {"requests": 7, "commands": 9, "seconds": 120, "command_seconds": 30},
            "system_prompt": "Preset."
        })
        .to_string(),
    );
    let _ = home.skein(&["ask", "-r", "preset", "-n", "x", "q"]);
    let role = home.terms("preset", "x");
    assert_eq!(role.access.limits.max_requests, 7);
    assert_eq!(role.access.limits.max_tool_calls, 9);
    assert_eq!(role.access.limits.max_wall_seconds, 120);
    assert_eq!(role.access.command_seconds, 30);
    assert!(role.access.reads.iter().any(|p| p.ends_with("/work")));
    assert!(role.access.reads.iter().any(|p| p == "/usr/share"));
    assert!(role.access.writes.is_empty());
    assert!(role.access.subagent_web);

    // An old role file is shown as a diff and is not rewritten without a terminal.
    home.user_config(
        "roles/old.json",
        &json!({
            "routes": ["plain"],
            "view": {"read": ["."], "write": ["."]},
            "limits": {"max_requests": 5, "max_wall_seconds": 90},
            "system_prompt": "Old."
        })
        .to_string(),
    );
    let before = fs::read_to_string(home.0.join(".config/skein/roles/old.json")).unwrap();
    let out = home.skein(&["config"]);
    let said = String::from_utf8_lossy(&out.stdout);
    assert!(
        said.contains("--- ") && said.contains("\"routes\""),
        "{said}"
    );
    assert!(said.contains("\"model\": \"plain\""), "{said}");
    assert!(said.contains("\"requests\": 5"), "{said}");
    let after = fs::read_to_string(home.0.join(".config/skein/roles/old.json")).unwrap();
    assert_eq!(
        before, after,
        "non-interactive config must not rewrite role files"
    );
}
