//! Threads that another version of Skein wrote in a different format are rejected clearly, and
//! their files stay unchanged. Threads in the current format stay readable across versions.

use serde_json::{json, Value};
use skein::durability::{random_hex, sha256_hex};
use skein::events::code;
use skein::frame::Tail;
use skein::journal::{self, Effect, Journal, Record};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

struct Home(PathBuf);

impl Home {
    fn new() -> Self {
        let dir = std::env::temp_dir().join(format!(
            "skein-unsupported-{}-{}",
            std::process::id(),
            random_hex().unwrap()
        ));
        let home = Self(dir);
        home.put("work/.keep", "");
        home.put(
            ".config/skein/roles/look.json",
            r#"{"model": "mock", "files": "read"}"#,
        );
        home.put(
            ".config/skein/routes/mock.json",
            r#"{"base_url": "http://127.0.0.1:9/v1", "model": "mock", "billing": "local"}"#,
        );
        home
    }

    fn put(&self, name: &str, text: &str) {
        let path = self.0.join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn thread(&self, name: &str) -> PathBuf {
        let dir = self.0.join(".local/state/skein/threads/look").join(name);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// Write a thread with these records.
    fn write(&self, name: &str, records: &[Value]) -> PathBuf {
        let dir = self.thread(name);
        let payloads: Vec<String> = records.iter().map(payload).collect();
        fs::write(dir.join("journal.hlog"), log(&payloads)).unwrap();
        fs::write(dir.join("writer.lock"), "").unwrap();
        dir
    }
    /// A thread whose settings lack the recorded access, as before version 0.6.0.
    fn earlier_thread(&self, name: &str) -> PathBuf {
        let mut records = current_records(&self.thread("template"));
        fs::remove_dir_all(self.thread("template")).unwrap();
        records[1].as_object_mut().unwrap().remove("access");
        self.write(name, &records)
    }

    fn skein(&self, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_skein"))
            .args(args)
            .env("HOME", &self.0)
            .current_dir(self.0.join("work"))
            .stdin(Stdio::null())
            .output()
            .unwrap()
    }
}

impl Drop for Home {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Every file below a directory, mapped to its content.
fn tree(dir: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    let mut out = BTreeMap::new();
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            out.extend(tree(&path));
        } else {
            out.insert(path.clone(), fs::read(path).unwrap());
        }
    }
    out
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

// DESIGN.md JRN-09
#[test]
fn commands_reject_a_thread_in_an_unsupported_format_and_leave_its_files_unchanged() {
    let home = Home::new();
    let recent = home.earlier_thread("recent");
    let first = home.thread("first");
    fs::write(first.join("thread.hlog"), "HLOG1 1 a user_message - - 0\n").unwrap();
    let before = (tree(&recent), tree(&first));

    for name in ["recent", "first"] {
        for args in [
            &["reply", name, "hello"][..],
            &["retry", name],
            &["answer", name, "1"],
            &["set", name],
            &["set", name, "files=edit"],
            &["model", name, "mock"],
            &["undo", name],
            &["shorten", name],
            &["unsend", name],
            &["fork", name],
            &["name", name, "other"],
            &["show", "-l", name],
            &["rm", name],
        ] {
            let o = home.skein(args);
            let said = text(&o.stderr);
            assert!(
                !o.status.success()
                    && said.contains("another version of Skein wrote")
                    && said.contains("in an unsupported format")
                    && !said.contains("damaged")
                    && !said.contains("unsupported_format"),
                "{args:?}: {o:?}"
            );
            assert_eq!(
                (tree(&recent), tree(&first)),
                before,
                "{args:?} changed a file"
            );
        }
    }
    let removal = text(&home.skein(&["rm", "recent"]).stderr);
    assert!(
        removal.contains("remove this directory: ") && removal.contains("look/recent"),
        "{removal}"
    );

    let list: Value = serde_json::from_slice(&home.skein(&["list", "-j"]).stdout).unwrap();
    let threads = list["threads"].as_array().unwrap();
    assert_eq!(threads.len(), 2, "{list}");
    for thread in threads {
        assert_eq!(thread["state"], "unsupported", "{thread}");
        assert_eq!(thread["failure"]["kind"], "journal_unsupported", "{thread}");
        assert_eq!(thread["resume_command"], Value::Null, "{thread}");
    }

    // The overviews report what they omit, in one line for all such threads.
    for (args, done) in [
        (&["cost"][..], "included"),
        (&["stats"], "included"),
        (&["search", "notes"], "searched"),
    ] {
        let o = home.skein(args);
        assert_eq!(
            text(&o.stderr).trim_end(),
            format!(
                "skein: 2 threads were not {done}, because another version of Skein wrote them in an unsupported format"
            ),
            "{args:?}"
        );
        assert_eq!(o.status.code(), Some(1), "{args:?}");
    }
    assert_eq!((tree(&recent), tree(&first)), before);
}

/// A record as Skein writes it, with its time as the first field.
fn payload(record: &Value) -> String {
    let mut fields = record.as_object().unwrap().clone();
    let at = fields.remove("at").unwrap();
    format!("{{\"at\":{at},{}", &Value::Object(fields).to_string()[1..])
}

/// A log with these records and a valid hash chain.
fn log(payloads: &[String]) -> String {
    let (mut out, mut prev) = (String::new(), "0".repeat(64));
    for (i, p) in payloads.iter().enumerate() {
        let sha = sha256_hex(format!("HJNL2|{}|{prev}|{p}", i + 1).as_bytes());
        out += &format!("HJNL2 {} {} {prev} {sha}\n{p}\nEND {sha}\n", i + 1, p.len());
        prev = sha;
    }
    out
}

/// The records of a thread that the current version wrote.
fn current_records(dir: &Path) -> Vec<Value> {
    let mut journal = Journal::open_for(dir, Some("look")).unwrap();
    let terms = json!({
        "kind": "terms", "folder": "/work", "confirmed_providers_version": 2,
        "access": {
            "reads": ["/work"], "writes": [], "web": false, "search": null, "subagent_web": false,
            "subagent_search": null, "mcp": [], "tools": [], "subagent_models": [],
            "limits": {"max_requests": 20, "max_tool_calls": 40, "max_wall_seconds": 600,
                "max_subagent_requests": 100, "max_searches": 40, "max_subagent_concurrency": 8},
            "stop": {"warn_usd": "1.00", "stop_usd": "5.00"},
            "command_seconds": 60, "max_output_bytes": 16384
        },
        "route": {"name": "mock", "base_url": "http://127.0.0.1:9/v1", "model": "mock", "billing": "local", "settings": {}}
    });
    let request = json!({
        "kind": "intent", "id": "r1",
        "effect": {"effect": "model", "api": "chat", "base_url": "http://127.0.0.1:9/v1", "billing": "local",
            "system": null, "params": {"model": "mock", "prompt_version": 5}, "request_sha256": "", "reserved": 0}
    });
    for record in [terms, request] {
        let record: Record = serde_json::from_value(record).unwrap();
        journal.append(record).unwrap();
    }
    fs::read_to_string(dir.join("journal.hlog"))
        .unwrap()
        .lines()
        .filter(|line| line.starts_with('{'))
        .map(|line| serde_json::from_str(line).unwrap())
        .collect()
}

// DESIGN.md JRN-09
#[test]
fn a_single_record_in_an_unsupported_format_makes_the_whole_thread_unsupported() {
    let home = Home::new();
    let records = current_records(&home.thread("current"));
    journal::read(&home.write("unchanged", &records)).expect("the current format must be readable");

    // A copy can combine records of several versions. Reading one without verified providers would
    // trust providers that never received it.
    type Change = fn(&mut Vec<Value>);
    let changes: [(&str, Change); 5] = [
        ("renderer", |r| r[0]["renderer"] = json!(0)),
        ("no-access", |r| {
            r[1].as_object_mut().unwrap().remove("access");
        }),
        ("no-provider-version", |r| {
            r[1].as_object_mut()
                .unwrap()
                .remove("confirmed_providers_version");
        }),
        ("provider-version", |r| {
            r[1]["confirmed_providers_version"] = json!(1)
        }),
        ("prompt-version", |r| {
            r[2]["effect"]["params"]["prompt_version"] = json!(4)
        }),
    ];
    for (name, change) in changes {
        let mut changed = records.clone();
        change(&mut changed);
        assert_ne!(changed, records, "{name}");
        let dir = home.write(name, &changed);
        let error = journal::read(&dir).unwrap_err();
        assert_eq!(code(&error), Some(journal::UNSUPPORTED), "{name}: {error}");
        // Without its lock file, opening the thread must not create one.
        for has_lock in [true, false] {
            if !has_lock {
                fs::remove_file(dir.join("writer.lock")).unwrap();
            }
            let before = tree(&dir);
            for error in [
                Journal::open_for(&dir, Some("look")).err().unwrap(),
                Journal::open_existing(&dir, Some("look")).err().unwrap(),
                journal::recover(&dir).unwrap_err(),
            ] {
                assert_eq!(code(&error), Some(journal::UNSUPPORTED), "{name}: {error}");
            }
            assert_eq!(tree(&dir), before, "{name}: a file changed");
        }
    }
}

// DESIGN.md JRN-01 JRN-04
//
// Version 0.6.0 wrote this thread against a loopback mock provider. If this test fails, the format
// or the text that Skein adds to requests has changed, and every existing thread is affected. Make
// such a change only on purpose: increase `PROMPT_VERSION` or the version of the format, and replace
// the fixture.
#[test]
fn thread_of_version_0_6_0_stays_readable_and_rebuilds_its_requests() {
    let home = Home::new();
    let dir = home.thread("fixture");
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/v0.6.0/journal.hlog");
    fs::copy(source, dir.join("journal.hlog")).unwrap();
    let (thread, tail) = journal::read(&dir).expect("version 0.6.0 wrote the current format");
    assert_eq!(tail, Tail::Clean);
    assert!(thread.terms().unwrap().access.reads.is_empty());
    let mut requests = 0;
    for (i, record) in thread.records.iter().enumerate() {
        if let Record::Intent {
            effect: Effect::Model(model),
            ..
        } = record
        {
            let body = journal::rebuild_request(&thread.records, i).unwrap();
            assert_eq!(sha256_hex(&body), model.request_sha256, "record {i}");
            requests += 1;
        }
    }
    assert_eq!(requests, 3);
}

// DESIGN.md JRN-09 JRN-04
#[test]
fn damage_is_not_reported_as_an_unsupported_format() {
    let home = Home::new();
    let records = current_records(&home.thread("current"));
    let dir = home.write("damaged", &records);
    let file = dir.join("journal.hlog");
    let raw = fs::read_to_string(&file).unwrap();
    // The first record is intact, but the second one no longer matches its hash.
    fs::write(&file, raw.replacen("\"/work\"", "\"/wore\"", 1)).unwrap();
    let (thread, tail) = journal::read(&dir).unwrap();
    assert_eq!(thread.records.len(), 1);
    assert!(matches!(tail, Tail::Corrupt { .. }), "{tail:?}");
}
