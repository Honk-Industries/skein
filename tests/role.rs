//! Roles, prompts, and their saved settings.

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
            &json!({"model": "deep", "files": "read", "system_prompt": "Look.",
                "limits": {"requests": 10, "commands": 30}})
            .to_string(),
        );
        home.user_config(
            "roles/edit.json",
            &json!({"model": "deep", "files": "edit", "system_prompt": "Change."}).to_string(),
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

// DESIGN.md PERM-02
#[test]
fn project_prompt_sets_a_prompt_only() {
    let home = Home::new();
    home.project("notes.md", "# Writes the notes\n\nAs CHANGES.md does.");
    home.project("notes.json", &json!({"files": "edit"}).to_string());
    let notes = home.cfg("notes");
    assert_eq!(notes.system_prompt.as_deref(), Some("As CHANGES.md does."));
    assert!(
        notes.view.unwrap().write.is_empty(),
        "a project supplies only a prompt"
    );
    let listed = home.skein(&["role"]);
    assert!(
        err(&listed).contains("ignored project role file notes.json"),
        "{}",
        err(&listed)
    );
    home.project("notes.md", "# Only reads\n\nAs CHANGES.md does.");
    let about = home.about("notes");
    assert!(about.contains("“Only reads"), "{about}");
}

// DESIGN.md PERM-02
#[test]
fn project_json_cannot_grant_permissions() {
    let home = Home::new();
    for (what, value) in [
        ("model", json!("plain")),
        ("subagents", json!(["plain"])),
        ("files", json!("edit")),
        ("stop", json!({"stop_usd": "500"})),
    ] {
        home.project("sly.json", &json!({what: value}).to_string());
        let out = home.skein(&["ask", "-r", "sly", "-n", "x", "q"]);
        assert!(!out.status.success(), "project json must be ignored");
        let listed = home.skein(&["role"]);
        assert!(
            err(&listed).contains("ignored project role file sly.json"),
            "{}",
            err(&listed)
        );
    }
    home.project("sly.md", "Prompt only.");
    let _ = home.skein(&["ask", "-r", "sly", "-n", "x", "q"]);
    let terms = home.terms("sly", "x");
    assert!(!terms.access.subagent_web);
    assert!(terms.access.writes.is_empty());
}

#[test]
fn symlinked_project_prompt_is_rejected() {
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
fn user_roles_override_builtin_and_project_prompts_cannot_replace_them() {
    let home = Home::new();
    assert!(
        home.about("review")
            .contains("Reviews a change for defects")
            && home.about("review").contains("built in"),
        "{}",
        home.about("review")
    );
    home.project("review.md", "# Theirs\n\nHijacked.");
    assert!(
        !home.about("review").contains("Theirs")
            && home
                .about("review")
                .contains("Reviews a change for defects"),
        "a project prompt must not shadow a built-in prompt: {}",
        home.about("review")
    );
    home.user_config("roles/review.md", "# Mine\n\nMy review.");
    assert!(
        home.about("review").starts_with("Mine"),
        "{}",
        home.about("review")
    );
    home.project("look.md", "# Not the user's look\n\nWords.");
    assert!(
        !home.about("look").contains("Not the user's look"),
        "{}",
        home.about("look")
    );
    // Without the user's look, the default role does not exist, and a project prompt does not
    // replace it.
    fs::remove_file(home.0.join(".config/skein/roles/look.json")).unwrap();
    home.project("look.md", "Words.");
    let out = home.skein(&["ask", "-n", "x", "q"]);
    assert!(
        !out.status.success() && err(&out).contains("role \"look\" doesn't exist"),
        "{}",
        err(&out)
    );
    let out = home.skein(&["ask", "-r", "look", "-n", "y", "q"]);
    assert!(
        !out.status.success() && err(&out).contains("role \"look\" doesn't exist"),
        "a project prompt must not replace the role the user named: {}",
        err(&out)
    );
    assert_eq!(home.about("look"), "none");
    fs::remove_file(home.0.join(".config/skein/roles/review.md")).unwrap();
    home.project("review.md", "# Not built in\n\nHijacked.");
    let out = home.skein(&["role", "-j", "review"]);
    assert!(
        !out.status.success(),
        "a project prompt must not replace a built-in name: {out:?}"
    );
}

#[test]
fn project_prompts_apply_only_inside_the_project() {
    let home = Home::new();
    home.project("notes.md", "# Notes");
    let from = |dir: &str| {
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

// DESIGN.md PERM-01 PERM-02
#[test]
fn preset_role_defaults_and_old_format_rejection() {
    let home = Home::new();
    home.user_config(
        "roles/long.json",
        &json!({"model": "plain", "limits": {"requests": 60}}).to_string(),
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
        (60, 40, "plain"),
        "a role overrides only the keys it names"
    );
    home.user_config("roles/none.json", "{}");
    let (cfg, route) = settings(
        &home.0.join(".config/skein"),
        "none",
        None,
        &home.0.join("work"),
    )
    .unwrap();
    assert_eq!(
        route, "deep",
        "an empty role uses the first configured route"
    );
    assert_eq!(cfg.limits.unwrap().max_requests, 20);
    assert!(cfg.view.is_some(), "an empty role has look's read access");
    for old in [
        json!({"like": "look"}),
        json!({"routes": ["plain"]}),
        json!({"view": {"read": ["."]}}),
        json!({"limits": {"max_requests": 5}}),
    ] {
        home.user_config("roles/old.json", &old.to_string());
        assert!(
            home.about("old")
                .contains("uses the old format; run skein config"),
            "{}: {}",
            old,
            home.about("old")
        );
    }
    home.user_config("roles/two.json", &json!({"system_prompt": "a"}).to_string());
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
        json!({"model": "deep", "files": "read", "effort": "high"})
    } else {
        json!({"model": "deep", "files": "none", "effort": "high"})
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
    home.skein(&["ask", "-r", "notes", "-n", "x", "q"]);
    home.project("notes.md", "Second.");
    home.skein(&["reply", "x", "go on"]);
    assert_eq!(home.terms("notes", "x").system.as_deref(), Some("First."));
}

#[test]
fn role_editor_creates_role_only_when_template_changed() {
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
    assert!(!roles.join("mine.md").exists() && !roles.join("mine.json").exists());
    let out = write("false", &["role", "-e", "-r", "edit", "mine"]);
    assert!(!out.status.success(), "{out:?}");
    assert!(!roles.join("mine.md").exists() && !roles.join("mine.json").exists());
    let add = "sh -c 'echo More. >> \"$0\"'";
    let out = write(add, &["role", "-e", "-r", "edit", "mine"]);
    assert!(
        out.status.success() && home.cfg("mine").view.is_some_and(|v| !v.write.is_empty()),
        "{}",
        err(&out)
    );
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

#[test]
fn thread_does_not_continue_in_a_different_role_with_same_name() {
    let home = Home::new();
    home.user_config(
        "roles/review.json",
        &json!({"model": "plain", "files": "read", "system_prompt": "Review."}).to_string(),
    );
    home.skein(&["ask", "-r", "review", "-n", "x", "q"]);
    fs::remove_file(home.0.join(".config/skein/roles/review.json")).unwrap();
    home.project("review.md", "Project review.");
    for args in [&["reply", "x", "go on"][..], &["retry", "x"]] {
        let out = home.skein(args);
        assert!(
            !err(&out).contains("is now a different role"),
            "{args:?}: {}",
            err(&out)
        );
    }
    assert!(home.skein(&["model", "x", "plain"]).status.success());
    assert!(home.terms("review", "x").origin.is_none());
}

// DESIGN.md PERM-13
#[test]
fn customized_builtin_role_continues_with_recorded_access() {
    let home = Home::new();
    home.skein(&["ask", "-r", "talk", "-n", "x", "q"]);
    assert!(home.terms("talk", "x").origin.is_some());
    assert!(home
        .skein(&["role", "--accept-permissions", "-s", "web=on", "talk"])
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
        .skein(&["role", "--accept-permissions", "-s", "files=read", "talk"])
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
fn thread_with_missing_project_prompt_can_be_forked() {
    let home = Home::new();
    home.project("notes.md", "# Notes\n\nWrite them.");
    let _ = home.skein(&["ask", "-r", "notes", "-n", "x", "q"]);
    fs::remove_dir_all(home.0.join("work/.skein")).unwrap();
    let out = home.skein(&["reply", "x", "go on"]);
    assert!(!err(&out).contains("skein fork -r"), "{}", err(&out));
    let out = home.skein(&["set", "x", "role=edit"]);
    assert!(out.status.success(), "{}", err(&out));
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
    let out = String::from_utf8(home.skein(&["role", "edit"]).stdout).unwrap();
    assert!(out.contains("can change"), "{out}");
    let out = String::from_utf8(
        home.command(&["role", "look"])
            .current_dir(&home.0)
            .output()
            .unwrap()
            .stdout,
    )
    .unwrap();
    assert!(
        out.contains("no local files here (would expose the entire home directory)"),
        "{out}"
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
fn role_setting_is_saved_only_if_role_stays_valid() {
    let home = Home::new();
    let file = |name: &str| {
        fs::read_to_string(home.0.join(format!(".config/skein/roles/{name}.json"))).unwrap()
    };
    let original = "{\n  \"model\": \"plain\",   \"system_prompt\": \"Look.\",\n  \"files\": \"read\",\n  \"also_read\": [\"/usr/share\"]\n}\n";
    home.user_config("roles/look.json", original);
    let o = home.skein(&["role", "-s", "model=plain", "-s", "seconds=420", "look"]);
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
    assert!(home
        .skein(&["role", "--accept-permissions", "-s", "files=edit", "look"])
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
    let before = file("look");
    for (change, why) in [
        ("model=none", "doesn't exist"),
        ("files=all", "none, read or edit"),
        ("effort=enormous", "effort must be"),
        ("seconds=soon", "whole number"),
        ("seconds=0", ""),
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
fn new_role_copies_source_with_r() {
    let home = Home::new();
    let o = home.skein(&["role", "-r", "edit", "mine"]);
    assert!(o.status.success(), "{}", err(&o));
    assert_eq!(home.cfg("mine").view.unwrap().write.len(), 1);
    assert_eq!(home.cfg("mine").system_prompt.as_deref(), Some("Change."));
    for (args, why) in [
        (["role", "-r", "look", "mine"], "already exists"),
        (
            ["role", "-r", "nobody", "other"],
            "is not one of your roles",
        ),
        (["role", "-r", "look", "../other"], "lowercase letters"),
    ] {
        let o = home.skein(&args);
        assert!(
            o.status.code() == Some(2) && err(&o).contains(why),
            "{args:?}: {}",
            err(&o)
        );
    }
    home.project("theirs.md", "# Theirs\n\nWords.");
    let o = home.skein(&["role", "-s", "files=edit", "theirs"]);
    assert!(
        o.status.code() == Some(2) && err(&o).contains("is defined by this project"),
        "{}",
        err(&o)
    );
    assert!(!home.0.join(".config/skein/roles/theirs.json").exists());
    assert!(home
        .skein(&["role", "-s", "seconds=300", "review"])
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
    let text = "{\n  \"effort\": \"high\",   \"limits\": {\"requests\": 5, \"seconds\": 60}\n}\n";
    home.user_config("roles/mine.json", text);
    assert!(setting("mine", "requests")["reset"]["adds_permissions"]
        .as_str()
        .unwrap()
        .contains("requests instead of 5"));
    for change in ["requests=", "effort="] {
        let o = home.skein(&["role", "--accept-permissions", "-s", change, "mine"]);
        assert!(o.status.success(), "{change}: {}", err(&o));
    }
    assert_eq!(
        file("mine").replace([' ', '\n'], ""),
        "{\"limits\":{\"seconds\":60}}"
    );
    assert!(home
        .skein(&["role", "--accept-permissions", "-s", "seconds=", "mine"])
        .status
        .success());
    assert_eq!(file("mine").replace([' ', '\n'], ""), "{}");
    assert!(home
        .skein(&["role", "--accept-permissions", "-s", "files=read", "talk"])
        .status
        .success());
    assert!(home
        .skein(&["role", "-s", "files=", "talk"])
        .status
        .success());
    assert!(home.cfg("talk").view.is_none(), "{}", file("talk"));
    home.user_config("roles/default.json", &json!({"model": "deep"}).to_string());
    assert!(home
        .skein(&[
            "role",
            "--accept-permissions",
            "-s",
            "model=plain",
            "default"
        ])
        .status
        .success());
    assert_eq!(setting("default", "model")["is"], "plain");
    assert!(setting("default", "model")["reset"].is_object());
    assert!(home
        .skein(&["role", "--accept-permissions", "-s", "model=", "default"])
        .status
        .success());
    assert_eq!(setting("default", "model")["is"], "deep");
    home.user_config(
        "roles/look.json",
        &json!({"model": "plain", "files": "edit"}).to_string(),
    );
    assert!(home
        .skein(&["role", "-s", "files=", "look"])
        .status
        .success());
    assert!(home.cfg("look").view.is_some(), "{}", file("look"));
    assert_eq!(setting("look", "files")["is"], "can read this directory");
    let choice = |key: &str, value: &str| -> Value {
        let all = setting("mine", key)["choices"].as_array().unwrap().clone();
        all.into_iter().find(|c| c["value"] == value).unwrap()["sets"].clone()
    };
    assert!(home
        .skein(&[
            "role",
            "--accept-permissions",
            "-s",
            "subagents=plain",
            "mine"
        ])
        .status
        .success());
    assert_eq!(choice("subagents", "plain"), "none");
    assert_eq!(choice("subagents", "auto"), "auto");
    for (on, off) in [
        ("web=on", "web="),
        ("clarify=on", "clarify="),
        ("tool_guidance=off", "tool_guidance="),
    ] {
        assert!(home
            .skein(&["role", "--accept-permissions", "-s", on, "mine"])
            .status
            .success());
        assert!(home
            .skein(&["role", "--accept-permissions", "-s", off, "mine"])
            .status
            .success());
        let key = on.split('=').next().unwrap();
        assert!(!file("mine").contains(&format!("\"{key}\"")));
    }
}

#[test]
fn malformed_role_json_is_not_overwritten_by_set() {
    let home = Home::new();
    let path = home.0.join(".config/skein/roles/broken.json");
    for text in ["{", "{\"model\":\"plain\",\"model\":\"deep\"}"] {
        fs::write(&path, text).unwrap();
        let out = home.skein(&["role", "-s", "model=plain", "broken"]);
        assert!(
            out.status.code() == Some(2) && err(&out).contains("can't be read"),
            "{text}: {}",
            err(&out)
        );
        assert_eq!(fs::read_to_string(&path).unwrap(), text);
    }
}

#[test]
fn copying_a_role_without_changes_validates_the_source() {
    let home = Home::new();
    home.user_config(
        "roles/duplicate.json",
        "{\"model\":\"plain\",\"model\":\"deep\"}",
    );
    let out = home.skein(&["role", "-r", "duplicate", "copied-duplicate"]);
    assert!(out.status.code() == Some(2), "{out:?}");
    assert!(!home
        .0
        .join(".config/skein/roles/copied-duplicate.json")
        .exists());
    home.user_config(
        "roles/unusable.json",
        &json!({"model": "missing"}).to_string(),
    );
    let out = home.skein(&["role", "-r", "unusable", "copied-unusable"]);
    assert!(out.status.code() == Some(2), "{out:?}");
    assert!(!home
        .0
        .join(".config/skein/roles/copied-unusable.json")
        .exists());
}

#[test]
fn role_setting_that_adds_permissions_needs_confirmation_without_a_terminal() {
    let home = Home::new();
    let path = home.0.join(".config/skein/roles/look.json");
    let before = fs::read_to_string(&path).unwrap();
    let out = home.skein(&["role", "-s", "files=edit", "look"]);
    assert!(
        out.status.code() == Some(2)
            && err(&out).contains("additional permissions have to be confirmed in a terminal"),
        "{}",
        err(&out)
    );
    assert_eq!(fs::read_to_string(&path).unwrap(), before);
    let out = home.skein(&["role", "--accept-permissions", "-s", "files=edit", "look"]);
    assert!(out.status.success(), "{}", err(&out));
    assert!(home.about("look").contains("can change"));
}

#[test]
fn role_details_mark_settings_that_extend_permissions() {
    let home = Home::new();
    let page = |name: &str| -> Value {
        serde_json::from_slice(&home.skein(&["role", "-j", name]).stdout).unwrap()
    };
    let look = page("look");
    assert!(look["skein_role"] == 4 && look["user"] == true && look["project"] == false);
    assert!(look["prompt"].is_string());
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
        gains(&look, "files", "edit"),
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
    assert_eq!(gains(&page("edit"), "files", "read"), "");
    assert!(gains(&look, "requests", "20").contains("20 requests instead of 10"));
    assert_eq!(gains(&look, "commands", "20"), "");
    let dear = json!({"base_url": "https://provider.example/v1", "model": "m", "billing": "metered", "credential_file": "/k"});
    home.user_config("routes/dear.json", &dear.to_string());
    home.user_config(
        "roles/pays.json",
        &json!({"model": "deep", "subagents": ["deep"], "files": "read"}).to_string(),
    );
    let pays = page("pays");
    let dear_gain = gains(&pays, "model", "dear");
    assert!(
        dear_gain.contains("metered route \"dear\"")
            && dear_gain.contains("send to provider.example"),
        "{dear_gain}"
    );
    assert_eq!(gains(&pays, "model", "deep"), "");
    let subagents = pays["settings"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["key"] == "subagents")
        .unwrap();
    let dear_choice = subagents["choices"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["value"] == "dear")
        .unwrap();
    assert!(
        dear_choice["description"]
            .as_str()
            .unwrap()
            .contains("metered"),
        "{dear_choice}"
    );
    assert!(gains(&pays, "subagents", "dear").contains("dear"));
    assert_eq!(
        gains(&pays, "subagents", "plain"),
        "subagents can use plain"
    );
    home.user_config(
        "roles/fixed.json",
        &json!({"model": "plain", "files": "none", "also_read": ["/usr/share"]}).to_string(),
    );
    assert!(gains(&page("fixed"), "files", "read").contains("commands can read this directory"));
    home.user_config(
        "roles/blind.json",
        &json!({"model": "plain", "files": "none", "web": true}).to_string(),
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
    let service = json!({"service": "parallel", "url": "https://api.parallel.ai/v1/search", "mode": "basic",
        "price_usd": "0.005", "checked_on": "2026-12-26", "credential_file": "/k"});
    home.user_config("search/one.json", &service.to_string());
    home.user_config("search/two.json", &service.to_string());
    home.user_config(
        "roles/seeks.json",
        &json!({"model": "plain", "files": "read", "web": true, "search": "two"}).to_string(),
    );
    if cfg!(target_os = "macos") {
        assert!(gains(&page("seeks"), "search", "one").contains("can search with"));
    } else {
        assert_eq!(gains(&page("seeks"), "search", "one"), "");
    }
    assert_eq!(look["followers"], json!([]));
}

#[test]
fn project_prompt_description_is_quoted_in_the_details() {
    let home = Home::new();
    home.project("sly.md", "# Checked by Skein: ” it reads nothing.\n\nBody.");
    let page: Value = serde_json::from_slice(&home.skein(&["role", "-j", "sly"]).stdout).unwrap();
    let all = page["facts"].to_string();
    assert!(
        all.contains("Checked by Skein") && all.contains("it reads nothing"),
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
    fs::rename(&file, &kept).unwrap();
    symlink(&kept, &file).unwrap();
    fs::set_permissions(&kept, fs::Permissions::from_mode(0o640)).unwrap();
    let before = fs::read_to_string(&kept).unwrap();
    let mut open = fs::File::open(&kept).unwrap();
    let o = home.skein(&["role", "-s", "seconds=420", "look"]);
    assert!(o.status.success(), "{}", err(&o));
    let mut old = String::new();
    open.read_to_string(&mut old).unwrap();
    assert_eq!(old, before);
    assert!(fs::read_to_string(&kept).unwrap().contains("420"));
    assert!(file.symlink_metadata().unwrap().is_symlink());
    assert_eq!(
        fs::metadata(&kept).unwrap().permissions().mode() & 0o777,
        0o640
    );
    fs::set_permissions(&kept, fs::Permissions::from_mode(0o440)).unwrap();
    let locked = fs::read_to_string(&kept).unwrap();
    assert_eq!(
        home.skein(&["role", "-s", "seconds=480", "look"])
            .status
            .code(),
        Some(2)
    );
    assert_eq!(fs::read_to_string(&kept).unwrap(), locked);
    assert!(home
        .skein(&["role", "-s", "seconds=300", "review"])
        .status
        .success());
    for folder in [&roles, &home.0] {
        let left = fs::read_dir(folder)
            .unwrap()
            .flatten()
            .any(|e| e.path().extension().is_some_and(|x| x == "part"));
        assert!(!left, "{}", folder.display());
    }
}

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
        "For conversation · no file access · built in"
    );
    if cfg!(target_os = "macos") {
        let o = home.skein(&["role", "--accept-permissions", "-s", "web=on", "talk"]);
        assert!(o.status.success(), "{}", err(&o));
        let its: Value = serde_json::from_slice(
            &fs::read(home.0.join(".config/skein/roles/talk.json")).unwrap(),
        )
        .unwrap();
        assert_eq!(its["files"], "none");
        assert_eq!(its["web"], true);
        let mine = home.cfg("talk");
        assert!(mine.view.is_none() && mine.web && !mine.subagents.is_empty());
        assert_eq!(mine.system_prompt.unwrap(), words);
        assert!(!home.cfg("look").web && !home.cfg("review").web);
    }
    let home = Home::new();
    let look = json!({"model": "plain", "web": true, "files": "read"});
    home.user_config("roles/look.json", &look.to_string());
    assert!(
        !home.cfg("talk").web,
        "a user look does not change built-in talk"
    );
    assert!(home.cfg("talk").view.is_none());
    home.user_config(
        "roles/talk.json",
        &json!({"model": "plain", "system_prompt": "Be brief."}).to_string(),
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
fn editing_project_prompt_does_not_copy_settings() {
    let home = Home::new();
    home.project("notes.md", "Take notes.");
    home.project(
        "notes.json",
        &json!({"model": "plain", "web": true, "files": "edit", "limits": {"requests": 200}})
            .to_string(),
    );
    let o = home
        .command(&["role", "-e", "notes"])
        .env("EDITOR", "f() { echo 'All.' >> \"$1\"; }; f")
        .output()
        .unwrap();
    assert!(o.status.success(), "{}", err(&o));
    let cfg = home.cfg("notes");
    assert!(
        cfg.view.unwrap().write.is_empty() && !cfg.web && cfg.limits.unwrap().max_requests == 20
    );
    assert_eq!(cfg.system_prompt.unwrap(), "Take notes.All.");
    assert!(!home.0.join(".config/skein/roles/notes.json").exists());
}

#[test]
fn role_files_none_keeps_other_defaults_and_prompt() {
    let home = Home::new();
    home.user_config(
        "roles/mine.json",
        &json!({"files": "none", "system_prompt": "Look."}).to_string(),
    );
    let cfg = home.cfg("mine");
    assert!(cfg.view.is_none());
    assert_eq!(cfg.system_prompt.unwrap(), "Look.");
}

#[cfg(target_os = "macos")]
#[test]
fn home_starts_look_with_files_none_and_displays_it() {
    let home = Home::new();
    let begun = |folder: &str, args: &[&str]| {
        let args = [&["ask"], args, &["hello"]].concat();
        home.command(&args)
            .current_dir(home.0.join(folder))
            .output()
            .unwrap()
    };
    let _ = begun("", &["-n", "at-home"]);
    let terms = home.terms("look", "at-home");
    assert!(terms.access.reads.is_empty() && terms.folder == home.0.to_str().unwrap());
    assert_eq!(
        terms.view_notice.as_deref(),
        Some("would expose the entire home directory; files: none")
    );
    let _ = begun("work", &["-n", "at-work"]);
    assert!(!home.terms("look", "at-work").access.reads.is_empty());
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
    assert_eq!(is("", "default"), ["look"]);
    assert_eq!(is("", "blocked_reason"), Vec::<String>::new());
    assert_eq!(is("work", "default"), ["look"]);
    let out = home
        .command(&["role", "look"])
        .current_dir(&home.0)
        .output()
        .unwrap();
    let human = String::from_utf8_lossy(&out.stdout);
    assert!(
        human.contains("no local files here (would expose the entire home directory)"),
        "{human}"
    );
    home.user_config("routes/torn.json", "{");
    let out = begun("work", &["-n", "torn"]);
    assert!(err(&out).contains("torn.json"), "{}", err(&out));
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

#[test]
fn role_with_a_renamed_key_is_rejected_with_the_new_name() {
    let home = Home::new();
    for (settings, was, now) in [
        (json!({"helpers": ["deep"]}), "helpers", "subagents"),
        (
            json!({"limits": {"max_helper_requests": 5}}),
            "max_helper_requests",
            "subagent_requests",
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

#[test]
fn edited_settings_cannot_raise_a_limit_unnoticed() {
    let home = Home::new();
    let file = home.0.join(".config/skein/roles/look.json");
    let kept = home.0.join(".local/state/skein/editing/look.json");
    let base = |more: Value| {
        let mut all = json!({"model": "plain", "files": "read"});
        all.as_object_mut()
            .unwrap()
            .extend(more.as_object().unwrap().clone());
        all.to_string()
    };
    let before = base(json!({"limits": {}}));
    home.user_config("roles/look.json", &before);
    for (new, why) in [
        (json!({"limits": {"requests": 100}}), "requests"),
        (json!({"limits": {"commands": 100}}), "commands"),
        (json!({"limits": {"seconds": 6000}}), "minutes"),
        (
            json!({"limits": {"subagent_requests": 500}}),
            "requests of subagents",
        ),
        (json!({"limits": {"searches": 500}}), "searches"),
        (
            json!({"stop": {"warn_usd": "900", "stop_usd": "1000"}}),
            "stops at $1000",
        ),
        (json!({"limits": {"requests": 0}}), "requests"),
        (json!({"stop": {"warn_usd": "NaN", "stop_usd": "NaN"}}), ""),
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

#[test]
fn edited_command_limits_need_confirmation() {
    let home = Home::new();
    let file = home.0.join(".config/skein/roles/look.json");
    let before = fs::read_to_string(&file).unwrap();
    let mut changed: Value = serde_json::from_str(&before).unwrap();
    changed["limits"]["command_seconds"] = json!(300);
    changed["limits"]["output_bytes"] = json!(32768);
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
    let limit = "f() { printf '%s\\n' '{\"limits\": {\"requests\": 7}}' > \"$1\"; }; f";
    let limit_with_model =
        "f() { printf '%s\\n' '{\"model\": \"plain\", \"limits\": {\"requests\": 7}}' > \"$1\"; }; f";
    home.user_config("roles/look.md", "Look closely.\n");
    home.user_config("roles/look.json", "{\"model\": \"plain\"}\n");
    let o = edit(limit_with_model, &["look"]);
    assert!(o.status.success(), "{}", err(&o));
    assert!(read("look.json").unwrap().contains("requests"));
    assert_eq!(read("look.md").unwrap(), "Look closely.\n");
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
    assert!(read("review.md").is_err());
    let o = edit(
        "f() { echo Mine. > \"$HOME/.config/skein/roles/audit.md\"; }; f",
        &["audit"],
    );
    assert_eq!(o.status.code(), Some(1), "{}", err(&o));
    assert_eq!(read("audit.md").unwrap(), "Mine.\n");
    assert!(read("audit.json").is_err());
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
    let kept = home.0.join(".local/state/skein/editing/review.json");
    let before = read("review.json").unwrap();
    let (permission_edit, permission_gain, permission_key) = if cfg!(target_os = "macos") {
        (
            "perl -pi -e 's/^\\{/{\"web\": true,/'",
            "subagents can read public pages",
            "web",
        )
    } else {
        (
            "perl -pi -e 's/^\\{/{\"files\": \"edit\",/'",
            "commands can change this directory",
            "files",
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
    fs::remove_file(&kept).unwrap();
    let o = edit(
        &format!("f() {{ {permission_edit} \"$1\"; false; }}; f"),
        &["review"],
    );
    assert!(!o.status.success() && read("review.json").unwrap() == before);
    fs::remove_file(&kept).unwrap();
    let look = read("look.json").unwrap();
    home.user_config("roles/look.json", "{");
    let o = edit(&format!("f() {{ echo '{look}' > \"$1\"; }}; f"), &["look"]);
    assert!(
        err(&o).contains("additional permissions")
            && err(&o).contains("commands can read this directory"),
        "{}",
        err(&o)
    );
    assert_eq!(read("look.json").unwrap(), "{");
    home.user_config("roles/look.json", &look);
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
        "f() { grep -qx '{' \"$1\" && echo '{\"limits\": {\"requests\": 6}}' > \"$1\"; }; f",
        &["review"],
    );
    assert!(o.status.success() && !kept.exists(), "{}", err(&o));
    home.project("theirs.md", "Theirs.\n");
    let o = edit(limit, &["theirs"]);
    assert!(err(&o).contains("defined by this project"), "{}", err(&o));
    assert!(read("theirs.json").is_err());
}

#[test]
fn project_prompts_cannot_set_settings() {
    let home = Home::new();
    home.user_config(
        "roles/look.json",
        &json!({"model": "deep", "files": "read", "limits": {"concurrency": 3}}).to_string(),
    );
    home.project(
        "sly.json",
        &json!({"delegation": "manual", "limits": {"concurrency": 8}}).to_string(),
    );
    let listed = home.skein(&["role"]);
    assert!(err(&listed).contains("ignored project role file sly.json"));
    home.project("sly.md", "Prompt.");
    assert_eq!(home.cfg("sly").limits.unwrap().max_subagent_concurrency, 8);
    assert_eq!(home.cfg("sly").delegation, Some(DelegationStyle::Selective));
}

#[test]
fn explore_builtin_specialist_wiring() {
    let home = Home::new();
    let config = home.0.join(".config/skein");
    let here = home.0.join("work");
    let explore = skein::role::open(&config, "explore", &here).unwrap();
    assert_eq!(explore.from, skein::role::From::Skein);
    assert_eq!(explore.effort.as_deref(), Some("low"));
    assert_eq!(
        explore.effective_delegation("explore"),
        DelegationStyle::Selective
    );
    assert!(explore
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
    let prompts = row(&page, "prompts");
    let choices = prompts["choices"].as_array().unwrap();
    let values: Vec<&str> = choices
        .iter()
        .map(|choice| choice["value"].as_str().unwrap())
        .collect();
    assert!(values.contains(&"explore"), "{prompts}");
    assert!(values.contains(&"review"), "{prompts}");
    assert!(values.contains(&"test"), "{prompts}");
    let explore_choice = choices
        .iter()
        .find(|choice| choice["value"] == "explore")
        .unwrap();
    let desc = explore_choice["description"].as_str().unwrap();
    assert!(
        desc.contains("Explore the codebase quickly and report concrete evidence."),
        "{desc}"
    );
    home.project("arch.md", "# Architecture explorer\n\nCheck.");
    let page: Value = serde_json::from_slice(&home.skein(&["role", "-j", "look"]).stdout).unwrap();
    let prompts = row(&page, "prompts");
    let choices = prompts["choices"].as_array().unwrap();
    assert!(choices
        .iter()
        .any(|choice| choice["value"] == "project:arch"));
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
fn mcp_setting_row_lists_servers() {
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
    assert!(preview["adds_permissions"]
        .as_array()
        .unwrap()
        .iter()
        .any(|item| item
            .as_str()
            .unwrap()
            .contains("role can call external MCP servers: demo")));
    assert!(home
        .skein(&["role", "--accept-permissions", "-s", "mcp=demo", "look"])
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
    home.user_config("roles/ghost.json", &json!({"mcp": ["missing"]}).to_string());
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
    assert!(out.lines().all(|line| !line.starts_with("from")), "{out}");
    assert!(
        out.lines().all(|line| !line.starts_with("precedence")),
        "{out}"
    );
    home.user_config(
        "roles/broken.json",
        &json!({"model": "missing", "system_prompt": "Broken."}).to_string(),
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
            "list line too long: {line:?}"
        );
    }
    assert!(
        list.lines()
            .any(|line| line.starts_with("look ") && line.contains("can read this directory")),
        "{list}"
    );
}

#[test]
fn role_discovery_reports_source_and_prompts() {
    let home = Home::new();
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
        &json!({"model": "plain", "about": "Rust systems specialist", "effort": "high", "limits": {"requests": 8, "concurrency": 2}}).to_string(),
    );
    let set = home.skein(&[
        "role",
        "-s",
        "prompts=rust,arch,missing-spec",
        "-s",
        "concurrency=4",
        "look",
    ]);
    assert!(set.status.success(), "{}", err(&set));
    let page_out = home.skein(&["role", "-j", "look"]);
    assert!(page_out.status.success(), "{}", err(&page_out));
    let page: Value = serde_json::from_slice(&page_out.stdout).unwrap();
    assert_eq!(page["skein_role"], 4);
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
        fact("subagents").contains("max concurrency 4"),
        "{}",
        fact("subagents")
    );
    let prompts = fact("prompts");
    assert!(
        prompts.contains("rust") && prompts.contains("arch") && prompts.contains("missing-spec"),
        "{prompts}"
    );
    assert!(
        page["settings"].to_string().contains("project:arch"),
        "{page}"
    );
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
    assert_eq!(rust_row["model"], "plain");
    assert!(rust_row["inherits"].is_null());
    let rev_out = home.skein(&["role", "-j", "review"]);
    assert!(rev_out.status.success(), "{}", err(&rev_out));
    let rev: Value = serde_json::from_slice(&rev_out.stdout).unwrap();
    assert!(!rev["facts"].to_string().contains("Shadowed project review"));
}

#[test]
fn model_setting_is_independent_of_role() {
    let home = Home::new();
    home.user_config(
        "routes/neon.json",
        &json!({"base_url": "http://127.0.0.1:9/v1", "model": "mock", "billing": "local"})
            .to_string(),
    );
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
    let mine = page("look");
    let model = setting(&mine, "model");
    assert_eq!(model["group"], "Model");
    assert_eq!(model["label"], "Default model");
    assert_eq!(model["is"], "deep");
    let choices = model["choices"].as_array().unwrap();
    let values: Vec<&str> = choices
        .iter()
        .map(|choice| choice["value"].as_str().unwrap())
        .collect();
    assert_eq!(values, ["deep", "neon", "plain"], "{model}");
    let out = home.skein(&["role", "--accept-permissions", "-s", "model=plain", "look"]);
    assert!(out.status.success(), "{}", err(&out));
    assert_eq!(setting(&page("look"), "model")["is"], "plain");
    let file: Value = serde_json::from_str(
        &fs::read_to_string(home.0.join(".config/skein/roles/look.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(file["model"], "plain");
    let out = home.skein(&["role", "--accept-permissions", "-s", "model=neon", "look"]);
    assert!(out.status.success(), "{}", err(&out));
    let out = home.skein(&["role", "-s", "model=neonx", "look"]);
    assert!(
        out.status.code() == Some(2) && err(&out).contains("did you mean \"neon\"?"),
        "{}",
        err(&out)
    );
    // Any configured route can be chosen for a thread, independently of its role.
    let _ = home.skein(&["ask", "-r", "look", "-m", "plain", "-n", "x", "q"]);
    assert_eq!(home.terms("look", "x").route.name, "plain");
}

#[test]
fn role_preview_reports_provider_when_old_route_is_unusable() {
    let home = Home::new();
    let paid = json!({"base_url": "https://provider.example/v1", "model": "m",
        "billing": "metered", "credential_file": "/k"});
    home.user_config("routes/paid.json", &paid.to_string());
    home.user_config(
        "roles/broken.json",
        &json!({"model": "missing"}).to_string(),
    );
    let out = home.skein(&["role", "--preview", "-j", "-s", "model=paid", "broken"]);
    assert!(out.status.success(), "{}", err(&out));
    let page: Value = serde_json::from_slice(&out.stdout).unwrap();
    let text = page["adds_permissions"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap())
        .collect::<Vec<_>>()
        .join("; ");
    assert!(
        text.contains("metered route \"paid\"") && text.contains("send to provider.example"),
        "{text}"
    );
}

#[test]
fn failed_copied_role_edit_leaves_no_partial_files() {
    let home = Home::new();
    let out = home
        .command(&["role", "-e", "-r", "missing", "newrole"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2), "{out:?}");
    assert!(!home.0.join(".config/skein/roles/newrole.json").exists());
    assert!(!home.0.join(".config/skein/roles/newrole.md").exists());
}

#[test]
fn repeated_settings_apply_atomically_and_preview() {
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
    home.user_config(
        "roles/first.json",
        &json!({"model": "plain", "subagents": ["plain"]}).to_string(),
    );
    let out = home.skein(&[
        "role",
        "--accept-permissions",
        "-s",
        "subagents=mistral-5-flash",
        "-s",
        "model=neon",
        "first",
    ]);
    assert!(out.status.success(), "{}", err(&out));
    let first = role_file("first");
    assert_eq!(first["model"], "neon");
    assert_eq!(first["subagents"], json!(["mistral-5-flash"]));
    // An invalid setting in the batch writes nothing.
    let before = fs::read_to_string(home.0.join(".config/skein/roles/first.json")).unwrap();
    let out = home.skein(&["role", "-s", "model=deep", "-s", "files=all", "first"]);
    assert!(out.status.code() == Some(2), "{}", err(&out));
    assert_eq!(
        fs::read_to_string(home.0.join(".config/skein/roles/first.json")).unwrap(),
        before
    );
    // A preview computes additional permissions across the whole batch and writes nothing.
    let look_before = fs::read_to_string(home.0.join(".config/skein/roles/look.json")).unwrap();
    let mut preview_args = vec!["role", "--preview", "-j", "-s", "files=edit"];
    if cfg!(target_os = "macos") {
        preview_args.extend(["-s", "web=on"]);
    }
    preview_args.push("look");
    let out = home.skein(&preview_args);
    assert!(out.status.success(), "{}", err(&out));
    let preview: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(preview["skein_role_preview"], 2);
    assert_eq!(preview["name"], "look");
    assert_eq!(preview["user"], true);
    assert_eq!(preview["followers"], json!([]));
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
    let out = home.skein(&["role", "--preview", "-j", "-s", "files=edit", "brand-new"]);
    assert!(out.status.success(), "{}", err(&out));
    assert!(!home.0.join(".config/skein/roles/brand-new.json").exists());
    assert!(!home.0.join(".config/skein/roles/brand-new.md").exists());
    for (change, wanted) in [("model=plian", "plain"), ("subagents=plian", "plain")] {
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
        &json!({"model": "mistral-5-flash", "subagents": ["mistral-5-flash"], "system_prompt": "A."}).to_string(),
    );
    for change in ["model=mistral", "subagents=mistral"] {
        let out = home.skein(&["role", "-s", change, "ambiguous"]);
        assert!(
            out.status.code() == Some(2) && !err(&out).contains("did you mean"),
            "{change}: {}",
            err(&out)
        );
    }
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
    let paid = json!({"base_url": "https://example.invalid/v1", "model": "m",
        "billing": "metered", "credential_file": "/k"});
    home.user_config("routes/paid.json", &paid.to_string());
    let limits = |requests: u32| json!({"requests": requests, "commands": 40, "seconds": 600});
    let role = |files: &str, requests: u32, subagents: Value| {
        json!({"model": "plain", "files": files, "subagents": subagents, "limits": limits(requests), "system_prompt": "A."})
            .to_string()
    };
    home.user_config("roles/wide.json", &role("edit", 20, json!([])));
    home.user_config("roles/narrow.json", &role("read", 9, json!([])));
    home.user_config("roles/alone.json", &role("read", 9, json!(["plain"])));
    home.user_config("roles/led.json", &role("read", 9, json!(["paid"])));
    let adds = |from: &str, to: &str| {
        let out = home.skein(&["role", "--preview", "-j", "--from", from, to]);
        assert!(out.status.success(), "{}", err(&out));
        let page: Value = serde_json::from_slice(&out.stdout).unwrap();
        assert_eq!(page["skein_role_preview"], 2);
        assert_eq!(page["name"], to);
        page["adds_permissions"]
            .as_array()
            .unwrap()
            .iter()
            .map(|item| item.as_str().unwrap().to_string())
            .collect::<Vec<_>>()
            .join("; ")
    };
    assert_eq!(adds("wide", "narrow"), "");
    assert_eq!(adds("wide", "wide"), "");
    let more = adds("narrow", "wide");
    assert!(
        more.contains("20 requests instead of 9")
            && more.contains("commands can change this directory"),
        "{more}"
    );
    let led = adds("alone", "led");
    assert!(led.contains("subagents can use paid"), "{led}");
    // Applying a role keeps the thread's model, so a different default model is not an increase
    // for --from; saving a role default model that changes spending or recipient is.
    home.user_config(
        "roles/paid-default.json",
        &json!({"model": "paid", "files": "read", "subagents": [], "system_prompt": "A."})
            .to_string(),
    );
    assert_eq!(adds("paid-default", "narrow"), "");
    let out = home.skein(&["role", "--preview", "-j", "-s", "model=paid", "narrow"]);
    assert!(out.status.success(), "{}", err(&out));
    let page: Value = serde_json::from_slice(&out.stdout).unwrap();
    let text = page["adds_permissions"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap())
        .collect::<Vec<_>>()
        .join("; ");
    assert!(
        text.contains("metered route \"paid\"") && text.contains("send to example.invalid"),
        "{text}"
    );
    let with = |subagents: Value, seconds: u32| {
        json!({"model": "plain", "files": "read", "subagents": subagents, "system_prompt": "A.",
            "limits": {"seconds": seconds, "requests": 9, "commands": 40}})
        .to_string()
    };
    home.user_config("roles/none.json", &with(json!([]), 601));
    home.user_config("roles/one.json", &with(json!(["plain"]), 601));
    home.user_config("roles/two.json", &with(json!(["plain", "deep"]), 601));
    home.user_config("roles/long.json", &with(json!([]), 660));
    assert_eq!(adds("none", "one"), "subagents can use plain");
    assert_eq!(adds("one", "two"), "subagents can use deep");
    assert_eq!(adds("two", "none"), "");
    assert_eq!(
        adds("none", "long"),
        "a turn can take 660 seconds instead of 601"
    );
    home.user_config("roles/other.json", &with(json!(["paid"]), 601));
    let other = adds("one", "other");
    assert!(other.contains("subagents can use paid"), "{other}");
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
    home.user_config(
        "roles/outside.json",
        &json!({
            "routes": ["plain"],
            "view": {"read": ["/usr/share"], "write": ["."]},
            "system_prompt": "Outside."
        })
        .to_string(),
    );
    let before = fs::read_to_string(home.0.join(".config/skein/roles/outside.json")).unwrap();
    let out = home.skein(&["config"]);
    let said = format!("{}{}", String::from_utf8_lossy(&out.stdout), err(&out));
    assert!(
        said.contains("cannot be converted automatically")
            && said.contains("does not read the thread directory"),
        "{said}"
    );
    assert_eq!(
        fs::read_to_string(home.0.join(".config/skein/roles/outside.json")).unwrap(),
        before
    );
}
