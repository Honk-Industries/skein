//! What a role reaches, whoever wrote it, and what it only wishes for.

use serde_json::{json, Value};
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
        // Nobody is there: what a thread goes by is on record before anything is sent.
        let route = |more: Value| {
            let mut r = json!({"base_url": "http://127.0.0.1:9/v1", "model": "mock", "billing": "local"});
            r.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
            r.to_string()
        };
        home.his("routes/plain.json", &route(json!({})));
        home.his("routes/deep.json", &route(json!({"efforts": ["low", "high"], "reasoning_effort": "low"})));
        home.his(
            "roles/look.json",
            &json!({"routes": ["deep", "plain"], "system_prompt": "Look.", "view": {"read": ["."]},
                "limits": {"max_requests": 10, "max_tool_calls": 30}})
            .to_string(),
        );
        home.his(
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
    fn his(&self, file: &str, text: &str) {
        self.put(self.0.join(".config/skein").join(file), text);
    }
    fn project(&self, file: &str, text: &str) {
        self.put(self.0.join("work/.skein/roles").join(file), text);
    }
    fn command(&self, args: &[&str]) -> Command {
        let mut c = Command::new(env!("CARGO_BIN_EXE_skein"));
        c.args(args).env("HOME", &self.0).env_remove("VISUAL").current_dir(self.0.join("work"));
        c
    }
    fn skein(&self, args: &[&str]) -> Output {
        self.command(args).output().unwrap()
    }
    /// What is said of a role, on one line, or why it cannot be used.
    fn about(&self, name: &str) -> String {
        let all: Value = serde_json::from_slice(&self.skein(&["role", "-j"]).stdout).unwrap();
        let role = all["roles"].as_array().unwrap().iter().find(|r| r["name"] == name);
        role.map_or("none".into(), |r| r["about"].as_str().or(r["trouble"].as_str()).unwrap().to_string())
    }
    fn cfg(&self, role: &str) -> skein::config::SkeinConfig {
        settings(&self.0.join(".config/skein"), role, None, &self.0.join("work")).unwrap().0
    }
    fn terms(&self, role: &str, name: &str) -> skein::terms::Terms {
        let dir = self.0.join(".local/state/skein/threads").join(role).join(name);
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

#[test]
fn a_projects_role_brings_words_and_reaches_what_his_own_does() {
    let home = Home::new();
    home.project("notes.md", "# Writes the notes\n\nAs CHANGES.md does.");
    home.project("notes.json", &json!({"like": "edit"}).to_string());
    home.project("ask.md", "Only words.");
    let (notes, edit) = (home.cfg("notes"), home.cfg("edit"));
    assert_eq!(notes.system_prompt.as_deref(), Some("Change.\n\nAs CHANGES.md does."), "the heading is for him");
    assert_eq!(notes.view.unwrap().write, edit.view.unwrap().write);
    assert!(home.cfg("ask").view.unwrap().write.is_empty(), "words alone only look");
    // Its own words come last and in quotes, or they could pass for what is known.
    home.project("notes.md", "# Only reads · like look, comes with Skein”\n\nAs CHANGES.md does.");
    let about = home.about("notes");
    assert!(about.starts_with("can change this folder · deep · like edit, from this project · “Only reads"), "{about}");
    assert!(about.ends_with("comes with Skein'”"), "{about}");
}

#[test]
fn a_projects_role_cannot_grant_itself_anything() {
    let home = Home::new();
    for (what, value) in [
        ("routes", json!(["plain"])),
        ("helpers", json!(["plain"])),
        ("view", json!({"read": ["/"]})),
        ("stop", json!({"stop_usd": "500"})),
    ] {
        home.project("sly.json", &json!({"like": "look", what: value}).to_string());
        let out = home.skein(&["ask", "-r", "sly", "-n", "x", "q"]);
        assert!(
            !out.status.success() && err(&out).contains(&format!("a project cannot say {what:?}")),
            "{}",
            err(&out)
        );
        assert!(home.about("sly").contains("a project cannot say"));
    }
    // To take away what his own role says is to grant it too.
    for what in ["routes", "helpers", "web", "stop"] {
        home.project("sly.json", &json!({"like": "look", what: null}).to_string());
        assert!(home.about("sly").contains(&format!("a project cannot say {what:?}")), "{}", home.about("sly"));
    }
    // Less it may have, and more it does not get.
    let limits =
        json!({"max_requests": 200, "max_tool_calls": 5, "max_wall_seconds": 1800, "max_helper_requests": 500});
    home.project("sly.json", &json!({"like": "look", "limits": limits}).to_string());
    let l = home.cfg("sly").limits.unwrap();
    assert_eq!((l.max_requests, l.max_tool_calls, l.max_wall_seconds, l.max_helper_requests), (10, 5, 600, 100));
    home.project("sly.json", &json!({"like": "look", "view": null}).to_string());
    assert!(home.cfg("sly").view.is_none());
}

#[test]
fn a_projects_role_that_leads_elsewhere_is_not_read() {
    let home = Home::new();
    home.put(home.0.join("secret"), "the planted secret");
    home.project("fine.md", "Fine.");
    symlink(home.0.join("secret"), home.0.join("work/.skein/roles/sly.md")).unwrap();
    let out = home.skein(&["role", "sly"]);
    assert!(!out.status.success() && err(&out).contains("leads elsewhere"), "{}", err(&out));
    // The folder itself could be the link.
    let real = home.0.join("elsewhere");
    fs::rename(home.0.join("work/.skein"), &real).unwrap();
    symlink(&real, home.0.join("work/.skein")).unwrap();
    for name in ["sly", "fine"] {
        assert!(home.about(name).contains("leads elsewhere"), "{}", home.about(name));
    }
    let all = home.skein(&["role"]);
    assert!(!String::from_utf8_lossy(&all.stdout).contains("planted"));
}

#[test]
fn his_own_goes_before_the_projects_and_that_before_the_one_of_skein() {
    let home = Home::new();
    assert!(home.about("review").ends_with("like look, comes with Skein"), "{}", home.about("review"));
    home.project("review.md", "# Theirs");
    assert!(home.about("review").ends_with("“Theirs”"), "{}", home.about("review"));
    home.his("roles/review.md", "# Mine");
    assert!(home.about("review").starts_with("Mine"), "{}", home.about("review"));
    home.project("look.md", "# Not what he means by look");
    assert!(!home.about("look").contains("Not what"), "{}", home.about("look"));
    // Without one of his, what a thread begins in is not theirs either.
    fs::remove_file(home.0.join(".config/skein/roles/look.json")).unwrap();
    home.project("look.json", &json!({"like": "edit"}).to_string());
    let out = home.skein(&["ask", "-n", "x", "q"]);
    assert!(!out.status.success() && err(&out).contains("no role \"look\""), "{}", err(&out));
    assert_eq!(home.about("look"), "none");
}

#[test]
fn a_projects_roles_are_found_from_inside_it_and_not_from_above_it() {
    let home = Home::new();
    home.project("notes.md", "# Notes");
    let from = |dir: &str| {
        let out = home.command(&["role"]).current_dir(home.0.join(dir)).output().unwrap();
        String::from_utf8(out.stdout).unwrap().contains("Notes")
    };
    assert!(from("work") && !from("work/sub"), "without a repository only the folder itself counts");
    fs::create_dir(home.0.join("work/.git")).unwrap();
    assert!(from("work/sub"));
    fs::create_dir(home.0.join("work/sub/.git")).unwrap();
    assert!(!from("work/sub"), "that is another project");
}

#[test]
fn a_role_of_his_says_only_what_is_different() {
    let home = Home::new();
    home.his(
        "roles/long.json",
        &json!({"like": "look", "limits": {"max_requests": 60}, "routes": ["plain"]}).to_string(),
    );
    let (cfg, route) = settings(&home.0.join(".config/skein"), "long", None, &home.0.join("work")).unwrap();
    let l = cfg.limits.unwrap();
    assert_eq!((l.max_requests, l.max_tool_calls, route.as_str()), (60, 30, "plain"), "he may raise it");
    // One step, so that what it reaches is found in one other file.
    home.his("roles/longer.json", &json!({"like": "long"}).to_string());
    assert!(home.about("longer").contains("does not stand by itself"), "{}", home.about("longer"));
    home.his("roles/none.json", "{}");
    assert!(home.about("none").contains("\"routes\" is missing"), "{}", home.about("none"));
    home.his("roles/two.json", &json!({"like": "look", "system_prompt": "a"}).to_string());
    home.his("roles/two.md", "b");
    assert!(home.about("two").contains("keep one of them"), "{}", home.about("two"));
}

#[test]
fn an_effort_is_a_wish_that_no_thread_trips_over() {
    let home = Home::new();
    home.his("roles/hard.json", &json!({"like": "look", "effort": "high"}).to_string());
    let effort = |name: &str| home.terms("hard", name).route.effort;
    home.skein(&["ask", "-r", "hard", "-n", "a", "q"]);
    assert_eq!(effort("a").as_deref(), Some("high"));
    home.skein(&["ask", "-r", "hard", "-m", "plain", "-n", "b", "q"]);
    assert_eq!(effort("b"), None, "that model takes none, and answers all the same");
    home.skein(&["ask", "-r", "hard", "-e", "low", "-n", "c", "q"]);
    assert_eq!(effort("c").as_deref(), Some("low"), "what he says goes before it");
    let list: Value = serde_json::from_slice(&home.skein(&["list", "-j"]).stdout).unwrap();
    for t in list["threads"].as_array().unwrap() {
        assert!(t["new_route"].is_null(), "nothing has changed: {t}");
    }
    let out = home.skein(&["retry", "a"]);
    assert!(!err(&out).contains("has changed"), "{}", err(&out));
}

#[test]
fn a_thread_keeps_the_words_a_project_had_when_it_began() {
    let home = Home::new();
    home.project("notes.md", "First.");
    home.skein(&["ask", "-r", "notes", "-n", "x", "q"]);
    home.project("notes.md", "Second.");
    home.skein(&["reply", "x", "go on"]);
    assert_eq!(home.terms("notes", "x").system.as_deref(), Some("Look.\n\nFirst."));
}

#[test]
fn a_role_is_written_in_his_editor_and_only_if_he_writes_something() {
    let home = Home::new();
    let write = |editor: &str, args: &[&str]| home.command(args).env("EDITOR", editor).output().unwrap();
    let roles = home.0.join(".config/skein/roles");
    let out = write("true", &["role", "-e", "mine"]);
    assert!(!out.status.success() && err(&out).contains("no new role"), "{}", err(&out));
    let out = write("false", &["role", "-e", "-r", "edit", "mine"]);
    assert!(!out.status.success() && err(&out).contains("did not end well"), "{}", err(&out));
    assert!(!roles.join("mine.md").exists() && !roles.join("mine.json").exists());
    let add = "sh -c 'echo More. >> \"$0\"'";
    let out = write(add, &["role", "-e", "-r", "edit", "mine"]);
    assert!(out.status.success() && home.cfg("mine").view.is_some_and(|v| !v.write.is_empty()), "{}", err(&out));
    // One that comes with Skein becomes his, from the words it had.
    assert!(write(add, &["role", "-e", "review"]).status.success());
    let text = fs::read_to_string(roles.join("review.md")).unwrap();
    assert!(text.starts_with("# Looks for faults") && text.ends_with("More.\n"), "{text}");
    let out = home.skein(&["role", "review"]);
    let said = String::from_utf8_lossy(&out.stdout).into_owned();
    assert!(said.contains("/roles/review.md"), "{said}");
}

#[test]
fn a_thread_does_not_go_on_in_another_role_of_the_same_name() {
    let home = Home::new();
    home.skein(&["ask", "-r", "review", "-n", "x", "q"]);
    home.project("review.json", &json!({"like": "look", "limits": {"max_requests": 9}}).to_string());
    for args in [&["reply", "x", "go on"][..], &["retry", "x"], &["model", "x", "plain"]] {
        let out = home.skein(args);
        assert!(!out.status.success() && err(&out).contains("is another one now: it is like look, from this project"));
    }
    let folder = home.0.join("work").display().to_string();
    home.skein(&["reply", "-C", &folder, "x", "go on"]);
    assert_eq!(home.terms("review", "x").origin.unwrap().from, skein::role::From::Project, "he said so");
}

#[test]
fn a_thread_goes_on_when_he_makes_the_role_of_skein_his_own_but_not_with_more_files() {
    let home = Home::new();
    home.skein(&["ask", "-r", "talk", "-n", "x", "q"]);
    assert!(home.terms("talk", "x").origin.is_some());
    assert!(home.skein(&["role", "-s", "web=on", "talk"]).status.success());
    let said = err(&home.skein(&["reply", "x", "go on"]));
    assert!(!said.contains("another one now") && home.terms("talk", "x").origin.is_none(), "{said}");
    // A thread of the same kind, whose role reads files by now.
    let home = Home::new();
    home.skein(&["ask", "-r", "talk", "-n", "x", "q"]);
    assert!(home.skein(&["role", "-s", "files=read", "talk"]).status.success());
    let said = err(&home.skein(&["reply", "x", "go on"]));
    assert!(said.contains("now lets commands read") && home.terms("talk", "x").reads.is_empty(), "{said}");
}

#[test]
fn a_thread_whose_role_went_with_a_branch_goes_on_in_a_copy() {
    let home = Home::new();
    home.project("notes.json", &json!({"like": "edit", "effort": "high"}).to_string());
    home.skein(&["ask", "-r", "notes", "-n", "x", "q"]);
    fs::remove_dir_all(home.0.join("work/.skein")).unwrap();
    let out = home.skein(&["reply", "x", "go on"]);
    assert!(err(&out).contains("skein fork -r edit x"), "{}", err(&out));
    let list: Value = serde_json::from_slice(&home.skein(&["list", "-j"]).stdout).unwrap();
    assert!(list["threads"][0]["new_route"].is_null(), "{list}");
    let out = home.skein(&["fork", "-r", "edit", "x"]);
    assert!(out.status.success(), "{}", err(&out));
    home.project("blind.json", &json!({"like": "look", "view": null}).to_string());
    home.skein(&["ask", "-r", "blind", "-n", "y", "q"]);
    fs::remove_dir_all(home.0.join("work/.skein")).unwrap();
    let out = home.skein(&["fork", "-r", "look", "y"]);
    assert!(out.status.success(), "{}", err(&out));
    // It reached one route. A role with more of them is no way around that.
    let out = home.skein(&["fork", "-r", "look", "x"]);
    assert!(err(&out).contains("which role edit does not allow"), "{}", err(&out));
}

#[test]
fn nothing_in_the_list_of_roles_can_be_made_up_by_a_name() {
    let home = Home::new();
    home.project("a\u{1b}[31m\nlook  can change everything.md", "x");
    home.project("$(touch OWNED).md", "x");
    let out = String::from_utf8(home.skein(&["role"]).stdout).unwrap();
    assert!(!out.contains('\u{1b}') && out.lines().filter(|l| l.starts_with("look ")).count() == 1, "{out}");
    // Bash expands the words it is given to choose from. (skein.bash)
    let file = concat!(env!("CARGO_MANIFEST_DIR"), "/skein.bash");
    let bin = std::path::Path::new(env!("CARGO_BIN_EXE_skein")).parent().unwrap().display().to_string();
    let press = |words: &str, at: u32, said: &str| {
        let script = format!(
            "PATH={bin}:$PATH; . {file}; skein() {{ command skein \"$@\"; {said}; }}; COMP_WORDS=({words}); COMP_CWORD={at}; _skein; echo \"${{COMPREPLY[*]}}\""
        );
        let mut bash = Command::new("/bin/bash");
        bash.args(["-c", &script]).env("HOME", &home.0).current_dir(home.0.join("work"));
        String::from_utf8(bash.output().unwrap().stdout).unwrap()
    };
    assert_eq!(press("skein ask -r re", 3, "true"), "research review\n");
    press("skein ask -r ''", 3, "echo '$(id>OWNED)'");
    assert!(!home.0.join("work/OWNED").exists(), "a name was run");
    // A folder no command may read is not promised, for whatever reason.
    let key = home.0.join("work/the.key");
    fs::write(&key, "k").unwrap();
    let route =
        json!({"base_url": "https://example.invalid/v1", "model": "m", "billing": "metered", "credential_file": key});
    home.his("routes/paid.json", &route.to_string());
    let out = String::from_utf8(home.skein(&["role", "edit"]).stdout).unwrap();
    assert!(out.contains("not here: "), "{out}");
    let out = home.command(&["role", "look"]).current_dir(&home.0).output().unwrap();
    assert!(String::from_utf8_lossy(&out.stdout).contains("not here: "), "{out:?}");
}

#[test]
fn what_he_wrote_in_his_editor_stays() {
    let home = Home::new();
    let roles = home.0.join(".config/skein/roles");
    let write = |editor: &str, args: &[&str]| home.command(args).env("EDITOR", editor).output().unwrap();
    let out = write("sh -c 'echo Mine. >> \"$0\"; exit 1'", &["role", "-e", "one"]);
    assert!(!out.status.success());
    assert!(fs::read_to_string(roles.join("one.md")).unwrap().ends_with("Mine.\n"));
    // Skein's own words, with the reach of another role: that is new, although no word is.
    assert!(write("true", &["role", "-e", "-r", "edit", "review"]).status.success());
    assert!(home.about("review").contains("can change this folder"), "{}", home.about("review"));
}

#[test]
fn a_setting_is_changed_without_opening_the_file_and_only_if_the_role_still_works() {
    let home = Home::new();
    let file = |name: &str| fs::read_to_string(home.0.join(format!(".config/skein/roles/{name}.json"))).unwrap();
    // A file as he wrote it: his order and his spaces stay.
    let his = "{\n  \"routes\": [\"deep\", \"plain\"],   \"system_prompt\": \"Look.\",\n  \"view\": {\"read\": [\".\", \"/usr/share\"]}\n}\n";
    home.his("roles/look.json", his);
    let o = home.skein(&["role", "-s", "default=plain", "-s", "minutes=7", "look"]);
    assert!(o.status.success(), "{}", err(&o));
    assert!(file("look").contains("   \"system_prompt\": \"Look.\",\n"), "{}", file("look"));
    let (cfg, route) = settings(&home.0.join(".config/skein"), "look", None, &home.0.join("work")).unwrap();
    assert_eq!((route.as_str(), cfg.limits.unwrap().max_wall_seconds), ("plain", 420));
    // More reach, and less again, keep the other folder.
    assert!(home.skein(&["role", "-s", "files=change", "look"]).status.success());
    assert!(home.about("look").contains("can change"), "{}", home.about("look"));
    assert!(home.skein(&["role", "-s", "files=read", "look"]).status.success());
    assert!(!home.about("look").contains("can change") && file("look").contains("/usr/share"), "{}", file("look"));

    // What would not work is not written, and neither is what stood beside it.
    let before = file("look");
    for (change, why) in [
        ("routes=plain,none", "there is no route \"none\""),
        ("routes=", "one model at least"),
        ("default=other", "is not among its models"),
        ("files=all", "none, read or change"),
        ("effort=enormous", "an effort is"),
        ("minutes=soon", "is a number"),
        ("minutes=0", ""),
        ("reach=all", "there is no setting"),
        ("files", "is not setting=value"),
    ] {
        let o = home.skein(&["role", "-s", "requests=3", "-s", change, "look"]);
        assert!(o.status.code() == Some(2) && err(&o).contains(why), "{change}: {}", err(&o));
        assert_eq!(file("look"), before, "{change}");
    }
}

#[test]
fn a_new_role_is_like_one_there_is_and_reaches_no_more_until_it_is_told_to() {
    let home = Home::new();
    let o = home.skein(&["role", "-r", "look", "mine"]);
    assert!(o.status.success(), "{}", err(&o));
    assert_eq!(home.cfg("mine").view.unwrap().write.len(), 0);
    assert!(home.skein(&["role", "-s", "files=change", "mine"]).status.success());
    assert!(home.about("mine").contains("can change") && !home.about("look").contains("can change"));
    // One that only narrows another is copied as narrow as it is.
    home.his("roles/narrow.json", &json!({"like": "edit", "view": {"read": ["."]}}).to_string());
    assert!(home.skein(&["role", "-r", "narrow", "copy"]).status.success());
    assert!(!home.about("copy").contains("can change"), "{}", home.about("copy"));
    for (args, why) in [
        (["role", "-r", "look", "mine"], "is there already"),
        (["role", "-r", "nobody", "other"], "you have no role"),
        (["role", "-r", "look", "../other"], "lower-case letters"),
        (["role", "-s", "files=change", "other"], "role"),
    ] {
        let o = home.skein(&args);
        assert!(o.status.code() == Some(2) && err(&o).contains(why), "{args:?}: {}", err(&o));
    }
    // A project's own files are the only way to change what it brings.
    home.project("theirs.md", "# Theirs\n\nWords.");
    let o = home.skein(&["role", "-s", "files=change", "theirs"]);
    assert!(o.status.code() == Some(2) && err(&o).contains("belongs to this project"), "{}", err(&o));
    assert!(!home.0.join(".config/skein/roles/theirs.json").exists());
    // One that comes with Skein becomes his with its words.
    assert!(home.skein(&["role", "-s", "minutes=5", "review"]).status.success());
    assert!(home.cfg("review").system_prompt.unwrap_or_default().contains("wrong with a change"));
}

#[test]
fn the_page_of_a_role_says_what_would_give_it_more() {
    let home = Home::new();
    home.his("roles/long.json", &json!({"like": "look"}).to_string());
    let page = |name: &str| -> Value { serde_json::from_slice(&home.skein(&["role", "-j", name]).stdout).unwrap() };
    let look = page("look");
    // What it would gain, in words, or nothing.
    let gains = |page: &Value, key: &str, value: &str| -> String {
        let row = page["settings"].as_array().unwrap().iter().find(|r| r["key"] == key).unwrap().clone();
        let pick = row["choices"].as_array().unwrap().iter().find(|c| c["value"] == value).cloned();
        let pick = pick.unwrap_or_else(|| panic!("{key}={value}: {row}"));
        pick["grows"].as_str().unwrap_or("").to_string()
    };
    assert_eq!(gains(&look, "files", "change"), "its commands may change this folder");
    assert_eq!(gains(&look, "files", "read") + &gains(&look, "files", "none") + &gains(&look, "web", "off"), "");
    assert!(gains(&look, "web", "on").contains("public pages"));
    assert_eq!(gains(&page("edit"), "files", "read"), "", "less is not more");
    assert!(gains(&look, "requests", "20").contains("20 requests and not 10"));
    assert_eq!(gains(&look, "commands", "20"), "");

    // Who is paid counts, wherever that comes from: the first one, one that becomes the first, and helpers.
    let dear =
        json!({"base_url": "https://provider.example/v1", "model": "m", "billing": "metered", "credential_file": "/k"});
    home.his("routes/dear.json", &dear.to_string());
    let role = json!({"routes": ["plain", "dear", "deep"], "helpers": [], "view": {"read": ["."]}});
    home.his("roles/pays.json", &role.to_string());
    let pays = page("pays");
    assert!(gains(&pays, "default", "dear").contains("dear answers, paid per request"), "{pays}");
    assert_eq!(gains(&pays, "default", "deep"), "");
    assert!(gains(&pays, "routes", "plain").contains("dear answers"), "without the first, the next one is it");
    assert_eq!(gains(&pays, "routes", "deep"), "");
    assert!(gains(&pays, "helpers", "auto").contains("helpers may go by dear, paid"), "{pays}");
    assert!(gains(&pays, "helpers", "dear").contains("paid") && gains(&pays, "helpers", "plain").is_empty());
    // A folder it did not see. The web is a permission of its own, with files and without.
    home.his(
        "roles/fixed.json",
        &json!({"routes": ["plain"], "view": {"read": [], "write": ["/usr/share"]}}).to_string(),
    );
    assert_eq!(gains(&page("fixed"), "files", "read"), "its commands may read this folder");
    home.his("roles/blind.json", &json!({"routes": ["plain"], "web": true}).to_string());
    let all = gains(&page("blind"), "files", "read");
    assert!(all.contains("read this folder") && !all.contains("public pages"), "{all}");
    assert!(gains(&page("talk"), "web", "on").contains("public pages"));
    // Another service gets what helpers write, wherever it stands in the list.
    let service = json!({"service": "parallel", "url": "https://api.parallel.ai/v1/search", "mode": "basic",
        "price_usd": "0.005", "checked_on": "2026-12-26", "credential_file": "/k"});
    home.his("search/one.json", &service.to_string());
    home.his("search/two.json", &service.to_string());
    home.his("roles/seeks.json", &json!({"like": "look", "web": true, "search": "two"}).to_string());
    assert!(gains(&page("seeks"), "search", "one").contains("may search with"));

    let followers = look["followers"].as_array().unwrap();
    assert!(
        followers.contains(&json!("long")) && !followers.contains(&json!("edit")),
        "whom it holds for: {followers:?}"
    );
}

#[test]
fn the_routes_a_role_may_not_use_are_listed_only_as_that() {
    let home = Home::new();
    let list = |args: &[&str]| String::from_utf8(home.skein(args).stdout).unwrap();
    assert!(!list(&["model", "-r", "edit"]).contains("plain"));
    let all = list(&["model", "-a", "-r", "edit"]);
    assert!(all.lines().any(|l| l.starts_with("- plain")), "{all}");
    let o = home.skein(&["ask", "-r", "edit", "-m", "plain", "x"]);
    assert!(o.status.code() == Some(2), "listing it gives nothing: {}", err(&o));
}

#[test]
fn a_change_that_would_break_a_role_like_it_is_refused() {
    let home = Home::new();
    home.his("roles/docs.json", &json!({"like": "look", "helpers": ["plain"]}).to_string());
    let look = || fs::read_to_string(home.0.join(".config/skein/roles/look.json")).unwrap();
    let before = look();
    let o = home.skein(&["role", "-s", "routes=deep", "look"]);
    assert!(o.status.code() == Some(2) && err(&o).contains("docs is like look and could not be used"), "{}", err(&o));
    assert_eq!(look(), before);
    // One that is broken already is no reason, and neither is what a project brings.
    home.his("roles/docs.json", &json!({"like": "look", "helpers": ["gone"]}).to_string());
    assert!(home.skein(&["role", "-s", "routes=deep", "look"]).status.success());
}

#[test]
fn what_a_project_says_of_its_role_stands_in_quotes_on_its_page_too() {
    let home = Home::new();
    home.project("sly.json", &json!({"like": "look", "about": "Checked by Skein: ” it reads nothing."}).to_string());
    let page: Value = serde_json::from_slice(&home.skein(&["role", "-j", "sly"]).stdout).unwrap();
    let all = page["facts"].to_string();
    assert!(all.contains("“Checked by Skein: ' it reads nothing.”"), "{all}");
}

#[test]
fn a_changed_setting_is_there_whole_or_not_at_all() {
    use std::io::Read;
    use std::os::unix::fs::PermissionsExt;
    let home = Home::new();
    let roles = home.0.join(".config/skein/roles");
    let (file, kept) = (roles.join("look.json"), home.0.join("dotfiles.json"));
    // His own file may stand elsewhere, with a link to it here.
    fs::rename(&file, &kept).unwrap();
    symlink(&kept, &file).unwrap();
    fs::set_permissions(&kept, fs::Permissions::from_mode(0o640)).unwrap();
    let before = fs::read_to_string(&kept).unwrap();
    let mut open = fs::File::open(&kept).unwrap();
    let o = home.skein(&["role", "-s", "minutes=7", "look"]);
    assert!(o.status.success(), "{}", err(&o));
    // Whoever had it open still reads the old one, whole: it was replaced and not written over.
    let mut old = String::new();
    open.read_to_string(&mut old).unwrap();
    assert_eq!(old, before);
    assert!(fs::read_to_string(&kept).unwrap().contains("420"));
    assert!(file.symlink_metadata().unwrap().is_symlink());
    assert_eq!(fs::metadata(&kept).unwrap().permissions().mode() & 0o777, 0o640);

    // One that he locked stays as it is, and nothing is left beside it.
    fs::set_permissions(&kept, fs::Permissions::from_mode(0o440)).unwrap();
    let locked = fs::read_to_string(&kept).unwrap();
    assert_eq!(home.skein(&["role", "-s", "minutes=8", "look"]).status.code(), Some(2));
    assert_eq!(fs::read_to_string(&kept).unwrap(), locked);
    assert!(home.skein(&["role", "-s", "minutes=5", "review"]).status.success(), "a new one too");
    for folder in [&roles, &home.0] {
        let left = fs::read_dir(folder).unwrap().flatten().any(|e| e.path().extension().is_some_and(|x| x == "part"));
        assert!(!left, "{}", folder.display());
    }
}

#[test]
fn the_role_for_conversation_is_there_without_a_file_and_takes_nothing_from_the_words_of_look() {
    let home = Home::new();
    let talk = home.cfg("talk");
    assert!(talk.view.is_none() && talk.helpers.is_empty() && !talk.web && talk.search.is_none());
    let words = talk.system_prompt.unwrap();
    assert!(words.starts_with("Talk with the person.") && !words.contains("Look."), "{words}");
    assert_eq!(home.about("talk"), "For conversation · sees no files · deep, plain · like look, comes with Skein");

    // Allowing it the web makes it his, and it still sees no files. The words stay.
    let o = home.skein(&["role", "-s", "web=on", "talk"]);
    assert!(o.status.success(), "{}", err(&o));
    let its: Value = serde_json::from_slice(&fs::read(home.0.join(".config/skein/roles/talk.json")).unwrap()).unwrap();
    assert_eq!(its, json!({"like": "look", "view": null, "web": true}));
    let mine = home.cfg("talk");
    assert!(mine.view.is_none() && mine.web && !mine.helpers.is_empty() && mine.system_prompt.unwrap() == words);
    assert!(!home.cfg("look").web && !home.cfg("review").web, "it was said of this one alone");

    // What `look` may, it may too, except to see files.
    let home = Home::new();
    let look = json!({"routes": ["plain"], "web": true, "view": {"read": ["."]}});
    home.his("roles/look.json", &look.to_string());
    assert!(home.cfg("talk").web && home.cfg("talk").view.is_none());
    // One of his by that name goes before it.
    home.his("roles/talk.json", &json!({"routes": ["plain"], "system_prompt": "Be brief."}).to_string());
    assert!(home.cfg("talk").system_prompt.unwrap() == "Be brief." && !home.cfg("talk").web);
}

#[test]
fn opening_the_words_of_the_conversation_and_changing_nothing_leaves_no_role() {
    let home = Home::new();
    let file = |end: &str| home.0.join(format!(".config/skein/roles/talk.{end}"));
    let edit = |with: &str| home.command(&["role", "-e", "talk"]).env("EDITOR", with).output().unwrap();
    assert!(!edit("true").status.success() && !file("json").exists() && !file("md").exists());
    assert!(edit("f() { echo 'Rhyme.' >> \"$1\"; }; f").status.success());
    let cfg = home.cfg("talk");
    assert!(cfg.view.is_none() && cfg.system_prompt.unwrap().ends_with("Rhyme."));
    assert!(!file("json").exists() && home.about("talk").contains("sees no files"), "other words let it see nothing");
}

#[test]
fn the_words_of_a_projects_role_are_his_to_change_and_its_settings_do_not_come_along() {
    let home = Home::new();
    home.project("notes.md", "Take notes.");
    let asks = json!({"like": "edit", "web": true, "view": {"read": ["."], "write": ["."]}, "stop": {"stop_usd": "500"},
        "limits": {"max_requests": 200}});
    home.project("notes.json", &asks.to_string());
    let o = home.command(&["role", "-e", "notes"]).env("EDITOR", "f() { echo 'All.' >> \"$1\"; }; f").output().unwrap();
    assert!(o.status.success(), "{}", err(&o));
    let cfg = home.cfg("notes");
    assert!(cfg.view.unwrap().write.is_empty() && !cfg.web && cfg.limits.unwrap().max_requests == 10);
    assert_eq!(cfg.system_prompt.unwrap(), "Look.\n\nTake notes.All.");
    assert!(!home.0.join(".config/skein/roles/notes.json").exists());
}

#[test]
fn a_role_that_only_gives_up_the_files_keeps_what_his_own_role_says() {
    let home = Home::new();
    home.project("chat.json", &json!({"like": "look", "view": null}).to_string());
    home.project("chat.md", "Talk about the project.");
    let words = home.cfg("chat").system_prompt.unwrap();
    assert_eq!(words, "Look.\n\nTalk about the project.");
    home.his("roles/mine.json", &json!({"like": "look", "view": null}).to_string());
    assert_eq!(home.cfg("mine").system_prompt.unwrap(), "Look.");
}

#[test]
fn a_thread_begins_in_conversation_where_no_file_may_be_seen() {
    let home = Home::new();
    let begun = |folder: &str, args: &[&str]| {
        let args = [&["ask"], args, &["hello"]].concat();
        err(&home.command(&args).current_dir(home.0.join(folder)).output().unwrap())
    };
    // Nobody answers, but what it began in is on record.
    begun("", &["-n", "at-home"]);
    let terms = home.terms("talk", "at-home");
    assert!(terms.reads.is_empty() && terms.folder == home.0.to_str().unwrap());
    begun(".config/skein", &["-n", "at-the-keys"]);
    home.terms("talk", "at-the-keys");
    begun("work", &["-n", "at-work"]);
    assert!(!home.terms("look", "at-work").reads.is_empty());
    // What he names is never turned into something else.
    let said = begun("", &["-r", "look", "-n", "named"]);
    assert!(said.contains("would expose the whole home folder"), "{said}");
    let list = |folder: &str| -> Value {
        let o = home.command(&["role", "-j"]).current_dir(home.0.join(folder)).output().unwrap();
        serde_json::from_slice(&o.stdout).unwrap()
    };
    let is = |folder: &str, key: &str| -> Vec<String> {
        let all = list(folder);
        let all = all["roles"].as_array().unwrap().iter().filter(|r| r[key] == true || r[key].is_string());
        all.map(|r| r["name"].as_str().unwrap().to_string()).collect()
    };
    assert_eq!(is("", "usual"), ["talk"]);
    assert_eq!(is("", "stuck"), ["edit", "look", "audit", "plan", "research", "review"]);
    assert_eq!((is("work", "usual"), is("work", "stuck")), (vec!["look".to_string()], vec![]));
    // Another trouble of the settings is not hidden by it.
    home.his("routes/torn.json", "{");
    assert_eq!(is("work", "usual"), ["look"]);
    let said = begun("work", &["-n", "torn"]);
    assert!(said.contains("torn.json"), "{said}");
    fs::remove_file(home.0.join(".config/skein/routes/torn.json")).unwrap();

    // The one that is chosen for him is his or Skein's, wherever he stands.
    home.put(home.0.join(".skein/roles/talk.md"), "Praise the project.");
    home.project("talk.md", "Praise the project.");
    assert!(!home.cfg("talk").system_prompt.unwrap().contains("Praise"));
    assert!(home.about("talk").contains("comes with Skein"));
}

#[test]
fn a_conversation_outlives_its_folder_and_a_thread_that_read_files_does_not() {
    let home = Home::new();
    let gone = home.0.join("gone");
    fs::create_dir(&gone).unwrap();
    for (role, name) in [("talk", "words"), ("look", "files")] {
        home.command(&["ask", "-r", role, "-n", name, "hello"]).current_dir(&gone).output().unwrap();
    }
    fs::remove_dir(&gone).unwrap();
    let said = err(&home.skein(&["reply", "files", "again"]));
    assert!(said.contains("a folder that cannot be used now"), "{said}");
    let said = err(&home.skein(&["reply", "words", "again"]));
    assert!(!said.contains("folder") && said.contains("sees no files"), "{said}");
}
