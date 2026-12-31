//! Contract tests for the `-j` JSON documents that commands write for the application and other
//! local programs. See `docs/json.md`. Offline; the only server is a mock on this computer.

mod support;

use serde_json::{json, Map, Value};
use skein::changes::{Change, SavedFile};
use skein::config::{Billing, DelegationStyle};
use skein::journal::{self, Effect, Journal, ModelRequest, Record, Speaker};
use skein::money::PicoUsd;
use skein::notes::{self, Note};
use skein::provider::Api;
use skein::terms::{Route, Terms};
use std::fs;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};
use std::thread;
use support::temp_dir;

struct Home {
    dir: PathBuf,
    work: PathBuf,
}

impl Home {
    fn new() -> Self {
        let dir = temp_dir("json-contracts");
        let work = dir.join("work");
        fs::create_dir_all(&work).unwrap();
        for folder in ["routes", "roles"] {
            fs::create_dir_all(dir.join(".config/skein").join(folder)).unwrap();
        }
        Self { dir, work }
    }

    fn write(&self, file: &str, text: &str) {
        let path = self.dir.join(".config/skein").join(file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        let text = if file.starts_with("roles/") && file.ends_with(".json") {
            serde_json::from_str::<Value>(text)
                .map(|v| support::preset_role(&v).to_string())
                .unwrap_or_else(|_| text.to_string())
        } else {
            text.to_string()
        };
        fs::write(path, text).unwrap();
    }

    fn skein_with(&self, args: &[&str], errors: bool) -> Output {
        let mut command = Command::new(env!("CARGO_BIN_EXE_skein"));
        command
            .args(args)
            .env("HOME", &self.dir)
            .current_dir(&self.work)
            .stdin(Stdio::null());
        if errors {
            command.env("SKEIN_ERRORS", "json");
        }
        command.output().unwrap()
    }

    fn skein(&self, args: &[&str]) -> Output {
        self.skein_with(args, false)
    }

    fn data(&self, args: &[&str]) -> Value {
        let output = self.skein(args);
        assert!(
            output.status.success(),
            "{}: {}",
            args.join(" "),
            String::from_utf8_lossy(&output.stderr)
        );
        serde_json::from_slice(&output.stdout).unwrap()
    }

    fn thread(&self, name: &str) -> PathBuf {
        self.dir.join(".local/state/skein/threads/look").join(name)
    }
}

impl Drop for Home {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

fn local_terms() -> Terms {
    Terms {
        folder: "/".into(),
        system: None,
        tool_guidance: None,
        access: skein::access::Access::default(),
        prompts: None,
        confirmed_providers: Vec::new(),
        legacy: false,
        delegation: Some(DelegationStyle::Selective),
        delegation_pinned: true,
        origin: None,
        view_notice: None,
        route: Route {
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
        },
    }
}

fn prepare_home() -> Home {
    let home = Home::new();
    home.write(
        "routes/mock.json",
        &json!({"base_url": "http://127.0.0.1:1", "model": "mock", "billing": "local"}).to_string(),
    );
    home.write(
        "roles/look.json",
        &json!({"routes": ["mock"], "view": {"read": ["."]}, "system_prompt": "Test."}).to_string(),
    );
    let dir = home.thread("demo");
    fs::create_dir_all(&dir).unwrap();
    let mut journal = Journal::open_for(&dir, Some("look")).unwrap();
    journal
        .append(Record::Terms(Box::new(local_terms())))
        .unwrap();
    journal.append(Record::say("first message")).unwrap();
    journal.append(Record::say("second message")).unwrap();
    journal
        .append(Record::Changed {
            id: "change-1".into(),
            files: vec![Change {
                path: "written.txt".into(),
                before: None,
                after: Some(SavedFile {
                    blob: None,
                    len: 1,
                    mode: 0o644,
                }),
                added: 1,
                removed: 0,
                patch: "+x".into(),
            }],
            doubt: None,
            ignored: Vec::new(),
            lost: Vec::new(),
        })
        .unwrap();
    let piped_note = Note {
        id: String::new(),
        text: "later".into(),
        later: true,
        by: None,
        piped: Some("pipe".into()),
        pictures: Vec::new(),
        after: None,
    };
    let _ = notes::leave(&dir, &piped_note).unwrap();
    let attributed_note = Note {
        id: String::new(),
        text: "attributed".into(),
        later: false,
        by: Some(Speaker::Owner),
        piped: None,
        pictures: Vec::new(),
        after: Some(2),
    };
    let _ = notes::leave(&dir, &attributed_note).unwrap();
    drop(journal);
    home
}

fn object<'a>(value: &'a Value, what: &str) -> &'a Map<String, Value> {
    value
        .as_object()
        .unwrap_or_else(|| panic!("{what} must be an object: {value}"))
}

/// Check a type specification from `docs/json.md`.
fn check_type(value: &Value, spec: &str, what: &str) {
    let okay = match spec {
        "string" => value.is_string(),
        "string|null" => value.is_null() || value.is_string(),
        "integer" => value.is_u64() || value.is_i64(),
        "integer|null" => value.is_null() || value.is_u64() || value.is_i64(),
        "number" => value.is_number(),
        "number|null" => value.is_null() || value.is_number(),
        "boolean" => value.is_boolean(),
        "array" => value.is_array(),
        "object" => value.is_object(),
        "object|null" => value.is_null() || value.is_object(),
        "true" => value == true,
        _ => panic!("unknown type specification {spec}"),
    };
    assert!(okay, "{what} must be {spec}, got {value}");
}

fn check_fields(value: &Value, fields: &[(&str, &str)], what: &str) {
    let map = object(value, what);
    for (key, spec) in fields {
        let field = map
            .get(*key)
            .unwrap_or_else(|| panic!("{what} is missing {key}: {value}"));
        check_type(field, spec, &format!("{what}.{key}"));
    }
}

fn check_enum(value: &Value, allowed: &[&str], what: &str) {
    let text = value
        .as_str()
        .unwrap_or_else(|| panic!("{what} must be a string: {value}"));
    assert!(allowed.contains(&text), "{what} is {text:?}: {value}");
}

fn picture_brief(value: &Value, what: &str) {
    check_fields(value, &[("name", "string"), ("bytes", "integer")], what);
}

fn sum(value: &Value, what: &str) {
    check_fields(
        value,
        &[
            ("settled", "string|null"),
            ("unknown", "integer"),
            ("plan", "integer"),
        ],
        what,
    );
}

fn usage_total(value: &Value, what: &str) {
    check_fields(
        value,
        &[
            ("requests", "integer"),
            ("by_subagents", "integer"),
            ("of_unknown_origin", "integer"),
            ("tokens_in", "integer|null"),
            ("tokens_cached", "integer|null"),
            ("tokens_out", "integer|null"),
            ("cache_percent", "number|null"),
            ("incomplete", "integer"),
            ("ms", "integer|null"),
            ("searches", "integer"),
            ("settled", "string|null"),
            ("unknown", "integer"),
            ("plan", "integer"),
        ],
        what,
    );
}

fn effort_level(value: &Value, what: &str) {
    check_fields(
        value,
        &[
            ("level", "string"),
            ("note", "string"),
            ("counts", "boolean"),
        ],
        what,
    );
}

fn route_choice(value: &Value, what: &str) {
    check_fields(
        value,
        &[
            ("name", "string"),
            ("about", "string|null"),
            ("brief", "string|null"),
            ("current", "boolean"),
            ("selected", "boolean"),
            ("levels", "array"),
            ("new_provider", "string|null"),
            ("changed", "string|null"),
            ("trouble", "string|null"),
            ("trouble_kind", "string|null"),
            ("model", "string|null"),
            ("payer", "string|null"),
            ("metered", "boolean"),
            ("context_tokens", "integer|null"),
            ("add", "string|null"),
            ("only_effort", "boolean"),
            ("source", "string"),
            ("description", "string|null"),
            ("readiness", "string"),
            ("readiness_note", "string|null"),
        ],
        what,
    );
    check_enum(
        &value["readiness"],
        &["ready", "not_ready", "unverifiable_offline"],
        &format!("{what}.readiness"),
    );
    for (index, level) in value["levels"].as_array().unwrap().iter().enumerate() {
        effort_level(level, &format!("{what}.levels[{index}]"));
    }
}

fn thread_record(value: &Value, what: &str) {
    check_fields(
        value,
        &[
            ("id", "string"),
            ("name", "string"),
            ("role", "string"),
            ("subagent", "boolean"),
            ("route", "string|null"),
            ("away", "boolean"),
            ("folder", "string|null"),
            ("state", "string"),
            ("detail", "string|null"),
            ("asked", "string|null"),
            ("asked_with", "array"),
            ("answer", "string|null"),
            ("began_unix_ms", "integer|null"),
            ("changed_unix_ms", "integer"),
            ("records", "integer"),
            ("resend", "boolean"),
            ("new_provider", "string|null"),
            ("new_price", "string|null"),
            ("new_route", "object|null"),
            ("effort_used", "string|null"),
            ("context_measured", "integer|null"),
            ("context_estimated", "integer"),
            ("context_limit", "integer|null"),
            ("needs", "string|null"),
            ("waiting", "array"),
            ("resume_command", "string|null"),
            ("resume_action", "string|null"),
        ],
        what,
    );
    check_enum(
        &value["state"],
        &[
            "working", "finished", "failed", "stopped", "damaged", "unknown",
        ],
        &format!("{what}.state"),
    );
    if !value["needs"].is_null() {
        check_enum(
            &value["needs"],
            &["folder", "cost"],
            &format!("{what}.needs"),
        );
    }
    if !value["resume_action"].is_null() {
        check_enum(
            &value["resume_action"],
            &["retry", "shorten"],
            &format!("{what}.resume_action"),
        );
    }
    for (index, picture) in value["asked_with"].as_array().unwrap().iter().enumerate() {
        picture_brief(picture, &format!("{what}.asked_with[{index}]"));
    }
    if let Some(route) = value["new_route"].as_object() {
        check_fields(
            &Value::Object(route.clone()),
            &[("name", "string"), ("changes", "string")],
            &format!("{what}.new_route"),
        );
    }
    for (index, note) in value["waiting"].as_array().unwrap().iter().enumerate() {
        let what = format!("{what}.waiting[{index}]");
        check_fields(
            note,
            &[
                ("id", "string"),
                ("text", "string"),
                ("later", "boolean"),
                ("pictures", "array"),
            ],
            &what,
        );
        for (p, picture) in note["pictures"].as_array().unwrap().iter().enumerate() {
            picture_brief(picture, &format!("{what}.pictures[{p}]"));
        }
        let map = object(note, &what);
        if let Some(by) = map.get("by") {
            check_enum(by, &["owner", "piped", "lead"], &format!("{what}.by"));
        }
        if let Some(piped) = map.get("piped") {
            check_type(piped, "string", &format!("{what}.piped"));
        }
        if let Some(after) = map.get("after") {
            check_type(after, "integer", &format!("{what}.after"));
        }
    }
}

#[test]
fn error_documents_have_stable_fields_and_representative_kinds() {
    let home = prepare_home();
    // An unknown command has no stable error code, but suggests how to find one.
    let output = home.skein_with(&["not-a-command"], true);
    assert!(!output.status.success());
    let value: Value = serde_json::from_slice(&output.stderr).unwrap();
    check_fields(
        &value,
        &[
            ("skein_error", "integer"),
            ("kind", "string|null"),
            ("error", "string"),
            ("try", "string|null"),
        ],
        "skein_error",
    );
    assert_eq!(value["skein_error"], 1);
    assert!(value["kind"].is_null());
    assert!(value["try"].as_str().unwrap().contains("skein"));
    assert!(!value["error"].as_str().unwrap().contains('\n'));

    // An invalid settings file has a stable code and a command that opens the role.
    home.write("roles/broken.json", "{ not json");
    let output = home.skein_with(&["role", "-j", "broken"], true);
    assert!(!output.status.success());
    let value: Value = serde_json::from_slice(&output.stderr).unwrap();
    check_fields(
        &value,
        &[
            ("skein_error", "integer"),
            ("kind", "string|null"),
            ("error", "string"),
            ("try", "string|null"),
        ],
        "skein_error",
    );
    assert_eq!(value["kind"], "invalid_settings_file");
    assert_eq!(value["try"], "skein role");
    assert!(!value["error"].as_str().unwrap().contains('\n'));

    // Conflicting options have text, a hint and no code.
    let output = home.skein_with(&["stats", "--delete-records", "-j"], true);
    assert!(!output.status.success());
    let value: Value = serde_json::from_slice(&output.stderr).unwrap();
    assert!(value["kind"].is_null());
    assert_eq!(value["try"], "skein stats -h");
}

#[test]
fn thread_documents_keep_their_versions_and_field_types() {
    let home = prepare_home();
    let list = home.data(&["list", "-j"]);
    check_fields(
        &list,
        &[("skein_list", "integer"), ("threads", "array")],
        "skein_list",
    );
    assert_eq!(list["skein_list"], 2);
    let threads = list["threads"].as_array().unwrap();
    assert_eq!(threads.len(), 1);
    thread_record(&threads[0], "threads[0]");

    // The fixture contains queued notes both with optional fields set and with optional fields
    // omitted.
    let waiting = threads[0]["waiting"].as_array().unwrap();
    assert_eq!(waiting.len(), 2);
    let with_pipe = waiting
        .iter()
        .find(|note| note["piped"] == "pipe")
        .expect("the queued note with piped input");
    assert!(with_pipe.get("by").is_none());
    assert!(with_pipe.get("after").is_none());
    assert_eq!(with_pipe["pictures"], json!([]));
    let attributed = waiting
        .iter()
        .find(|note| note["by"] == "owner")
        .expect("the queued note with an author");
    assert_eq!(attributed["after"], 2);
    assert!(attributed.get("piped").is_none());
    assert_eq!(attributed["pictures"], json!([]));

    // A list record with every nullable field set to null still has every required key.
    for key in [
        "route",
        "detail",
        "asked",
        "answer",
        "began_unix_ms",
        "new_provider",
        "new_price",
        "new_route",
        "effort_used",
        "context_measured",
        "context_limit",
        "needs",
        "resume_command",
        "resume_action",
    ] {
        assert!(object(&threads[0], "thread").contains_key(key), "{key}");
    }

    let shown = home.skein(&["show", "-j", "demo"]);
    assert!(shown.status.success());
    let events: Vec<Value> = shown
        .stdout
        .split(|byte| *byte == b'\n')
        .filter(|line| !line.is_empty())
        .map(|line| serde_json::from_slice(line).unwrap())
        .collect();
    assert!(!events.is_empty());
    let check_envelope = |event: &Value, what: &str| {
        check_fields(
            event,
            &[("v", "integer"), ("thread", "string"), ("event", "string")],
            what,
        );
        assert_eq!(event["v"], 2);
        let map = object(event, what);
        if let Some(seq) = map.get("seq") {
            check_type(seq, "integer", &format!("{what}.seq"));
        }
        if let Some(at) = map.get("at") {
            check_type(at, "integer", &format!("{what}.at"));
        }
    };
    let mut saw_began = false;
    let mut saw_terms = false;
    let mut saw_said = false;
    let mut saw_changed = false;
    let mut saw_state = false;
    for (index, event) in events.iter().enumerate() {
        let what = format!("show[{index}]");
        check_envelope(event, &what);
        match event["event"].as_str().unwrap() {
            "began" => {
                saw_began = true;
                check_fields(
                    event,
                    &[
                        ("role", "string|null"),
                        ("version", "string|null"),
                        ("forked_from", "object|null"),
                    ],
                    &what,
                );
            }
            "terms" => {
                saw_terms = true;
                check_fields(
                    event,
                    &[
                        ("folder", "string"),
                        ("reads", "array"),
                        ("writes", "array"),
                        ("route", "string"),
                        ("model", "string"),
                        ("base_url", "string"),
                        ("provider", "string"),
                        ("effort", "string|null"),
                        ("effort_pinned", "boolean"),
                        ("tier", "string|null"),
                        ("payer", "string"),
                        ("brief", "string"),
                        ("delegation", "string"),
                    ],
                    &what,
                );
                assert_eq!(event["delegation"], "selective");
                check_enum(
                    &event["delegation"],
                    &["manual", "selective", "balanced", "aggressive"],
                    &format!("{what}.delegation"),
                );
                check_enum(
                    &event["payer"],
                    &["plan", "metered", "local", "not_recorded"],
                    &format!("{what}.payer"),
                );
                // `web` is optional and omitted when false; `search` is optional and omitted when
                // unset.
                assert!(event.get("web").is_none());
                assert!(event.get("search").is_none());
            }
            "said" => {
                saw_said = true;
                check_fields(
                    event,
                    &[
                        ("text", "string"),
                        ("by", "string|null"),
                        ("piped", "string|null"),
                        ("note", "string|null"),
                        ("midway", "boolean"),
                    ],
                    &what,
                );
                if !event["by"].is_null() {
                    check_enum(
                        &event["by"],
                        &["owner", "piped", "lead"],
                        &format!("{what}.by"),
                    );
                }
            }
            "changed" => {
                saw_changed = true;
                check_fields(
                    event,
                    &[
                        ("id", "string"),
                        ("files", "array"),
                        ("doubt", "string|null"),
                        ("ignored", "array"),
                        ("lost", "array"),
                    ],
                    &what,
                );
                let file = &event["files"][0];
                check_fields(
                    file,
                    &[
                        ("path", "string"),
                        ("how", "string"),
                        ("added", "integer"),
                        ("removed", "integer"),
                        ("patch", "string"),
                    ],
                    &format!("{what}.files[0]"),
                );
                check_enum(
                    &file["how"],
                    &["new", "gone", "changed"],
                    &format!("{what}.files[0].how"),
                );
            }
            "lost" => {
                check_fields(
                    event,
                    &[("id", "string"), ("cost", "object|null"), ("why", "string")],
                    &what,
                );
            }
            "stopped" => {
                check_fields(
                    event,
                    &[
                        ("reason", "string"),
                        ("by_user", "boolean"),
                        ("why", "string"),
                    ],
                    &what,
                );
                check_enum(
                    &event["reason"],
                    &["owner", "limit", "broke_off"],
                    &format!("{what}.reason"),
                );
            }
            "state" => {
                saw_state = true;
                thread_record(event, &what);
                assert_eq!(event["event"], "state");
                assert!(event.get("seq").is_none());
                assert!(event.get("at").is_none());
            }
            other => panic!("unexpected event in contract fixture: {other}"),
        }
    }
    assert!(saw_began && saw_terms && saw_said && saw_changed && saw_state);

    let diff = home.data(&["diff", "-j", "demo"]);
    check_fields(
        &diff,
        &[
            ("skein_diff", "integer"),
            ("asked", "string|null"),
            ("state", "string"),
            ("change", "string"),
            ("can_undo", "boolean"),
            ("notes", "array"),
            ("patch", "string"),
        ],
        "skein_diff",
    );
    assert_eq!(diff["skein_diff"], 1);

    let fork = home.skein(&["fork", "-j", "demo"]);
    assert!(
        fork.status.success(),
        "{}",
        String::from_utf8_lossy(&fork.stderr)
    );
    let fork: Value = serde_json::from_slice(&fork.stdout).unwrap();
    check_fields(
        &fork,
        &[("skein_fork", "integer"), ("messages", "array")],
        "skein_fork",
    );
    assert_eq!(fork["skein_fork"], 1);
    let messages = fork["messages"].as_array().unwrap();
    assert!(!messages.is_empty());
    for (index, message) in messages.iter().enumerate() {
        check_fields(
            message,
            &[
                ("number", "integer"),
                ("at", "integer|null"),
                ("text", "string"),
                ("by_lead", "boolean"),
                ("attachments", "integer"),
                ("with", "array"),
                ("files_changed_since", "boolean"),
            ],
            &format!("messages[{index}]"),
        );
    }

    let export = journal::export(&home.thread("demo")).unwrap();
    check_fields(
        &export,
        &[
            ("skein_export", "integer"),
            ("format", "integer"),
            ("tail", "string"),
            ("records", "array"),
        ],
        "skein_export",
    );
    assert_eq!(export["skein_export"], 1);
    assert_eq!(export["format"], 2);
    assert!(export["records"][0].is_object());

    // Validate the `lost` event contract on an interrupted intent.
    let interrupted_dir = home.thread("interrupted");
    let mut interrupted = Journal::open_for(&interrupted_dir, Some("look")).unwrap();
    interrupted.append(Record::say("interrupted")).unwrap();
    interrupted
        .append(Record::Intent {
            id: "int-1".into(),
            effect: Effect::Model(ModelRequest {
                api: Api::Chat,
                base_url: "https://openrouter.example/api/v1".into(),
                billing: Some(Billing::Metered),
                system: None,
                params: json!({"model": "mock"}),
                request_sha256: "0".repeat(64),
                price: None,
                reserved: PicoUsd::ZERO,
            }),
        })
        .unwrap();
    drop(interrupted);
    let lost_shown = home.skein(&["show", "-j", "interrupted"]);
    assert!(lost_shown.status.success());
    let lost_events: Vec<Value> = lost_shown
        .stdout
        .split(|byte| *byte == b'\n')
        .filter(|line| !line.is_empty())
        .map(|line| serde_json::from_slice(line).unwrap())
        .collect();
    let lost = lost_events
        .iter()
        .find(|e| e["event"] == "lost")
        .expect("expected lost event");
    check_envelope(lost, "interrupted.lost");
    check_fields(
        lost,
        &[("id", "string"), ("cost", "object|null"), ("why", "string")],
        "interrupted.lost",
    );
    assert_eq!(
        lost["why"],
        "request interrupted; delivery and cost unknown"
    );
}

#[test]
fn usage_role_and_model_documents_keep_their_versions_and_field_types() {
    let home = prepare_home();

    let cost = home.data(&["cost", "-j"]);
    check_fields(
        &cost,
        &[
            ("skein_cost", "integer"),
            ("rows", "array"),
            ("total", "object"),
            ("missing", "array"),
        ],
        "skein_cost",
    );
    assert_eq!(cost["skein_cost"], 1);
    sum(&cost["total"], "skein_cost.total");
    for (index, row) in cost["rows"].as_array().unwrap().iter().enumerate() {
        check_fields(
            row,
            &[
                ("day", "string|null"),
                ("model", "string"),
                ("through", "string"),
                ("sum", "object"),
            ],
            &format!("skein_cost.rows[{index}]"),
        );
        sum(&row["sum"], &format!("skein_cost.rows[{index}].sum"));
    }

    let stats = home.data(&["stats", "-j"]);
    check_fields(
        &stats,
        &[
            ("skein_stats", "integer"),
            ("periods", "array"),
            ("models", "array"),
            ("records", "object"),
            ("missing", "array"),
        ],
        "skein_stats",
    );
    assert_eq!(stats["skein_stats"], 1);
    let periods = stats["periods"].as_array().unwrap();
    assert_eq!(periods.len(), 4);
    for (index, period) in periods.iter().enumerate() {
        let what = format!("skein_stats.periods[{index}]");
        check_fields(
            period,
            &[
                ("period", "string"),
                ("from", "string|null"),
                ("usage", "object"),
            ],
            &what,
        );
        usage_total(&period["usage"], &format!("{what}.usage"));
    }
    for (index, model) in stats["models"].as_array().unwrap().iter().enumerate() {
        let what = format!("skein_stats.models[{index}]");
        check_fields(
            model,
            &[
                ("model", "string"),
                ("through", "string"),
                ("usage", "object"),
            ],
            &what,
        );
        usage_total(&model["usage"], &format!("{what}.usage"));
    }
    let records = &stats["records"];
    check_fields(
        records,
        &[
            ("busiest_day", "object|null"),
            ("longest_response", "object|null"),
            ("longest_working_thread", "object|null"),
            ("most_expensive_thread", "object|null"),
        ],
        "skein_stats.records",
    );
    if let Some(busiest) = records["busiest_day"].as_object() {
        check_fields(
            &Value::Object(busiest.clone()),
            &[("day", "string"), ("requests", "integer")],
            "skein_stats.records.busiest_day",
        );
    }
    if let Some(response) = records["longest_response"].as_object() {
        check_fields(
            &Value::Object(response.clone()),
            &[
                ("tokens", "integer"),
                ("model", "string"),
                ("day", "string|null"),
            ],
            "skein_stats.records.longest_response",
        );
    }
    if let Some(worked) = records["longest_working_thread"].as_object() {
        check_fields(
            &Value::Object(worked.clone()),
            &[("thread", "string"), ("ms", "integer")],
            "skein_stats.records.longest_working_thread",
        );
    }
    if let Some(costliest) = records["most_expensive_thread"].as_object() {
        check_fields(
            &Value::Object(costliest.clone()),
            &[("thread", "string"), ("settled", "string")],
            "skein_stats.records.most_expensive_thread",
        );
    }

    let roles = home.data(&["role", "-j"]);
    check_fields(
        &roles,
        &[("skein_role", "integer"), ("roles", "array")],
        "skein_role list",
    );
    assert_eq!(roles["skein_role"], 1);
    for (index, role) in roles["roles"].as_array().unwrap().iter().enumerate() {
        let what = format!("skein_role.roles[{index}]");
        check_fields(
            role,
            &[
                ("name", "string"),
                ("about", "string|null"),
                ("trouble", "string|null"),
                ("project", "boolean"),
                ("for", "string|null"),
                ("blocked_reason", "string|null"),
                ("default", "boolean"),
                ("reach", "string|null"),
                ("files", "string|null"),
                ("web", "boolean"),
                ("search", "boolean"),
                ("delegation", "string"),
                ("mcp", "array"),
            ],
            &what,
        );
        check_enum(
            &role["delegation"],
            &["manual", "selective", "balanced", "aggressive"],
            &format!("{what}.delegation"),
        );
        if !role["files"].is_null() {
            check_enum(
                &role["files"],
                &["none", "read", "change_elsewhere", "change"],
                &format!("{what}.files"),
            );
        }
    }

    let role = home.data(&["role", "-j", "look"]);
    check_fields(
        &role,
        &[
            ("skein_role", "integer"),
            ("name", "string"),
            ("facts", "array"),
            ("prompt", "string"),
            ("file", "string|null"),
            ("settings", "array"),
            ("followers", "array"),
            ("user", "boolean"),
            ("project", "boolean"),
            ("inherits", "string|null"),
            ("prompt_source", "string"),
        ],
        "skein_role page",
    );
    assert_eq!(role["skein_role"], 3);
    check_enum(
        &role["prompt_source"],
        &["project", "user", "built-in"],
        "skein_role.prompt_source",
    );
    for fact in role["facts"].as_array().unwrap() {
        let fact = fact.as_array().unwrap();
        assert_eq!(fact.len(), 2);
        check_type(&fact[0], "string", "role fact label");
        check_type(&fact[1], "string", "role fact value");
    }
    let mut saw_search = false;
    for (index, setting) in role["settings"].as_array().unwrap().iter().enumerate() {
        let what = format!("role.settings[{index}]");
        check_fields(
            setting,
            &[
                ("group", "string"),
                ("key", "string"),
                ("label", "string"),
                ("about", "string"),
                ("is", "string"),
                ("choices", "array"),
                ("many", "boolean"),
                ("reset", "object|null"),
            ],
            &what,
        );
        if setting["key"] == "search" {
            saw_search = true;
            assert_eq!(setting["label"], "Web search");
            assert_eq!(setting["is"], "not configured");
            assert_eq!(setting["choices"], json!([]));
            assert!(setting["reset"].is_null(), "{setting}");
        }
        if setting["key"] == "default" {
            assert_eq!(setting["group"], "Model");
            assert_eq!(setting["label"], "Lead model");
        }
        for (choice_index, choice) in setting["choices"].as_array().unwrap().iter().enumerate() {
            check_fields(
                choice,
                &[
                    ("value", "string"),
                    ("description", "string"),
                    ("on", "boolean"),
                    ("adds_permissions", "string|null"),
                    ("sets", "string|null"),
                ],
                &format!("{what}.choices[{choice_index}]"),
            );
            if let Some(readiness) = choice.get("readiness") {
                check_type(
                    readiness,
                    "string",
                    &format!("{what}.choices[{choice_index}].readiness"),
                );
                check_enum(
                    readiness,
                    &["ready", "not_ready", "unverifiable_offline"],
                    &format!("{what}.choices[{choice_index}].readiness"),
                );
                check_type(
                    &choice["readiness_note"],
                    "string|null",
                    &format!("{what}.choices[{choice_index}].readiness_note"),
                );
            }
            if let Some(removes) = choice.get("removes_from") {
                check_type(
                    removes,
                    "array",
                    &format!("{what}.choices[{choice_index}].removes_from"),
                );
                for item in removes.as_array().unwrap() {
                    check_type(
                        item,
                        "string",
                        &format!("{what}.choices[{choice_index}].removes_from[]"),
                    );
                }
            }
        }
        if let Some(reset) = setting["reset"].as_object() {
            check_fields(
                &Value::Object(reset.clone()),
                &[("is", "string|null"), ("adds_permissions", "string|null")],
                &format!("{what}.reset"),
            );
        }
    }
    assert!(saw_search, "role settings always include Web search");

    let model = home.data(&["model", "-j"]);
    check_fields(
        &model,
        &[
            ("skein_model", "integer"),
            ("routes", "array"),
            ("in", "string"),
        ],
        "skein_model",
    );
    assert_eq!(model["skein_model"], 1);
    for (index, route) in model["routes"].as_array().unwrap().iter().enumerate() {
        route_choice(route, &format!("skein_model.routes[{index}]"));
    }

    let mcp = home.data(&["mcp", "-j"]);
    check_fields(
        &mcp,
        &[
            ("skein_mcp", "integer"),
            ("servers", "array"),
            ("ignored_project_configs", "array"),
        ],
        "skein_mcp",
    );
    assert_eq!(mcp["skein_mcp"], 1);

    let tools = home.data(&["tools", "-j"]);
    check_fields(
        &tools,
        &[
            ("skein_tools", "integer"),
            ("optional", "array"),
            ("custom", "array"),
            ("mcp", "array"),
        ],
        "skein_tools",
    );
    assert_eq!(tools["skein_tools"], 1);
    for (index, opt) in tools["optional"].as_array().unwrap().iter().enumerate() {
        check_fields(
            opt,
            &[
                ("name", "string"),
                ("binary", "string"),
                ("available", "boolean"),
                ("path", "string|null"),
                ("category", "string"),
                ("fallback", "string"),
                ("bounded_usage", "string"),
            ],
            &format!("skein_tools.optional[{index}]"),
        );
    }
}

#[test]
fn add_document_has_its_version_for_search_and_providers() {
    let home = prepare_home();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let served_base = base.clone();
    thread::spawn(move || {
        for stream in listener.incoming() {
            let mut stream = stream.unwrap();
            let mut request = Vec::new();
            let mut chunk = [0u8; 4096];
            loop {
                let count = stream.read(&mut chunk).unwrap();
                request.extend_from_slice(&chunk[..count]);
                let text = String::from_utf8_lossy(&request);
                if text.contains("\r\n\r\n") {
                    break;
                }
            }
            let line = String::from_utf8_lossy(&request);
            let path = line.split_whitespace().nth(1).unwrap_or("");
            let body = if path.contains("/endpoints") {
                json!({"data": {"endpoints": [{
                    "tag": "acme",
                    "pricing": {"prompt": "0.000001", "completion": "0.000002"},
                    "context_length": 100_000
                }]}})
            } else if path.ends_with("/models") {
                json!({"data": [{
                    "id": "acme/model",
                    "name": "Acme Model",
                    "created": 1,
                    "context_length": 100_000,
                    "pricing": {"prompt": "0.000001", "completion": "0.000002"}
                }]})
            } else {
                json!({"data": {"reasoning": {"supported_efforts": ["low", "high"]}}})
            };
            let body = body.to_string();
            let _ = write!(
                stream,
                "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
                body.len()
            );
        }
    });
    let key = home.dir.join(".config/skein/openrouter.key");
    fs::write(&key, "sk-test").unwrap();
    home.write(
        "routes/openrouter.json",
        &json!({"base_url": served_base, "model": "acme/old", "billing": "metered",
            "credential_file": key})
        .to_string(),
    );

    let search = home.data(&["add", "-j", "-l", "model"]);
    check_fields(
        &search,
        &[("skein_add", "integer"), ("models", "array")],
        "skein_add search",
    );
    assert_eq!(search["skein_add"], 1);
    for (index, model) in search["models"].as_array().unwrap().iter().enumerate() {
        check_fields(
            model,
            &[("name", "string"), ("about", "string")],
            &format!("skein_add.models[{index}]"),
        );
    }

    let providers = home.data(&["add", "-j", "acme/model"]);
    check_fields(
        &providers,
        &[
            ("skein_add", "integer"),
            ("model", "string"),
            ("efforts", "array"),
            ("providers", "array"),
        ],
        "skein_add providers",
    );
    assert_eq!(providers["skein_add"], 1);
    for effort in providers["efforts"].as_array().unwrap() {
        check_type(effort, "string", "skein_add.efforts item");
    }
    for (index, provider) in providers["providers"]
        .as_array()
        .unwrap()
        .iter()
        .enumerate()
    {
        check_fields(
            provider,
            &[("name", "string"), ("about", "string")],
            &format!("skein_add.providers[{index}]"),
        );
    }
}

#[test]
fn model_and_role_choices_distinguish_route_readiness_without_live_checks() {
    let home = Home::new();
    let key = home.dir.join("metered.key");
    fs::write(&key, "sk-planted-key-0123").unwrap();
    fs::set_permissions(&key, fs::Permissions::from_mode(0o600)).unwrap();
    let missing = home.dir.join("missing.key");
    home.write(
        "routes/local.json",
        &json!({"base_url": "http://127.0.0.1:9/v1", "model": "local-model", "billing": "local"})
            .to_string(),
    );
    home.write(
        "routes/offline.json",
        &json!({"base_url": "https://example.invalid/v1", "model": "offline-model",
            "billing": "metered", "credential_file": key})
        .to_string(),
    );
    home.write(
        "routes/missing.json",
        &json!({"base_url": "https://example.invalid/v1", "model": "missing-model",
            "billing": "metered", "credential_file": missing})
        .to_string(),
    );
    home.write(
        "roles/look.json",
        &json!({"routes": ["local", "offline", "missing"], "view": {"read": ["."]}}).to_string(),
    );
    let model = home.data(&["model", "-j"]);
    let readiness = |name: &str| -> (String, Value) {
        let row = model["routes"]
            .as_array()
            .unwrap()
            .iter()
            .find(|row| row["name"] == name)
            .unwrap_or_else(|| panic!("missing route {name}: {model}"))
            .clone();
        (
            row["readiness"].as_str().unwrap().to_string(),
            row["readiness_note"].clone(),
        )
    };
    assert_eq!(readiness("local"), ("ready".into(), Value::Null));
    assert_eq!(
        readiness("offline"),
        (
            "unverifiable_offline".into(),
            json!("API key and balance not verified offline")
        )
    );
    let (state, note) = readiness("missing");
    assert_eq!(state, "not_ready");
    assert!(note.as_str().unwrap().contains("missing"));
    let role = home.data(&["role", "-j", "look"]);
    let default = role["settings"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["key"] == "default")
        .unwrap();
    for (name, expected) in [
        ("local", "ready"),
        ("offline", "unverifiable_offline"),
        ("missing", "not_ready"),
    ] {
        let choice = default["choices"]
            .as_array()
            .unwrap()
            .iter()
            .find(|choice| choice["value"] == name)
            .unwrap();
        assert_eq!(choice["readiness"], expected, "{choice}");
        assert!(choice.get("readiness_note").is_some(), "{choice}");
    }
    let allowed = role["settings"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["key"] == "routes")
        .unwrap();
    assert!(allowed["choices"]
        .as_array()
        .unwrap()
        .iter()
        .all(|choice| choice["readiness"].is_string()));
}

#[test]
fn delegate_document_keeps_version_and_field_types() {
    let home = prepare_home();
    let document = home.data(&["delegate", "-j"]);
    check_fields(
        &document,
        &[
            ("skein_delegate", "integer"),
            ("current", "string"),
            ("pinned", "boolean"),
            ("default", "string"),
            ("styles", "array"),
        ],
        "skein_delegate",
    );
    assert_eq!(document["skein_delegate"], 1);
    check_enum(
        &document["current"],
        &["manual", "selective", "balanced", "aggressive"],
        "skein_delegate.current",
    );
    check_enum(
        &document["default"],
        &["manual", "selective", "balanced", "aggressive"],
        "skein_delegate.default",
    );
    assert_eq!(document["current"], "selective");
    assert_eq!(document["default"], "selective");
    assert_eq!(document["pinned"], false);
    let styles = document["styles"].as_array().unwrap();
    assert_eq!(styles.len(), 4);
    for (index, style) in styles.iter().enumerate() {
        check_fields(
            style,
            &[
                ("style", "string"),
                ("description", "string"),
                ("current", "boolean"),
                ("default", "boolean"),
            ],
            &format!("skein_delegate.styles[{index}]"),
        );
        check_enum(
            &style["style"],
            &["manual", "selective", "balanced", "aggressive"],
            &format!("skein_delegate.styles[{index}].style"),
        );
    }
    let values: Vec<&str> = styles
        .iter()
        .map(|style| style["style"].as_str().unwrap())
        .collect();
    assert_eq!(values, ["manual", "selective", "balanced", "aggressive"]);
    assert_eq!(styles[1]["current"], true);
    assert_eq!(styles[1]["default"], true);
    assert_eq!(styles[0]["default"], false);

    // The fixture thread has no file access, so the role used for recorded terms must have no view.
    home.write(
        "roles/look.json",
        &json!({"routes": ["mock"], "system_prompt": "Test."}).to_string(),
    );
    assert!(home
        .skein(&["delegate", "demo", "aggressive"])
        .status
        .success());
    let document = home.data(&["delegate", "-j", "demo"]);
    assert_eq!(document["current"], "aggressive");
    assert_eq!(document["pinned"], true);
    assert_eq!(document["default"], "selective");

    assert!(home
        .skein(&["delegate", "demo", "default"])
        .status
        .success());
    let document = home.data(&["delegate", "-j", "demo"]);
    assert_eq!(document["current"], "selective");
    assert_eq!(document["pinned"], false);
    assert_eq!(document["default"], "selective");
}

#[test]
fn terms_omitting_delegation_fields_deserialize_and_events_omit_delegation() {
    let mut value = serde_json::to_value(local_terms()).unwrap();
    let object = value.as_object_mut().unwrap();
    object.remove("delegation");
    object.remove("delegation_pinned");
    let old: Terms = serde_json::from_value(value).unwrap();
    assert_eq!(old.delegation, None);
    assert!(!old.delegation_pinned);
    let serialized = serde_json::to_value(&old).unwrap();
    assert!(serialized.get("delegation").is_none());
    assert!(serialized.get("delegation_pinned").is_none());

    let record = Record::Terms(Box::new(old));
    let mut builder = skein::events::EventBuilder::default();
    let events = builder.events_of(&record);
    let event = serde_json::to_value(&events).unwrap();
    let terms_event = event
        .as_array()
        .unwrap()
        .iter()
        .find(|event| event["event"] == "terms")
        .unwrap();
    assert!(terms_event.get("delegation").is_none());

    let record = Record::Terms(Box::new(local_terms()));
    let mut builder = skein::events::EventBuilder::default();
    let events = builder.events_of(&record);
    let event = serde_json::to_value(&events).unwrap();
    let terms_event = event
        .as_array()
        .unwrap()
        .iter()
        .find(|event| event["event"] == "terms")
        .unwrap();
    assert_eq!(terms_event["delegation"], "selective");
}
