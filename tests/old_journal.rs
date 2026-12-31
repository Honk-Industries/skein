//! A journal written by v0.5.0 against a loopback mock provider must stay readable and verifiable.

use skein::durability::sha256_hex;
use skein::journal::{self, Effect, Record};
use std::fs;

fn copy_fixture() -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "skein-v050-fixture-{}-{}",
        std::process::id(),
        skein::durability::random_hex().unwrap()
    ));
    fs::create_dir_all(&dir).unwrap();
    let source =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/v0.5.0/thread");
    fs::copy(source.join("journal.hlog"), dir.join("journal.hlog")).unwrap();
    fs::copy(source.join("writer.lock"), dir.join("writer.lock")).unwrap();
    dir
}

// DESIGN.md JRN-01 JRN-04
#[test]
fn v050_thread_opens_verifies_its_hash_chain_and_rebuilds_requests() {
    let dir = copy_fixture();
    let (thread, tail) = journal::read(&dir).expect("the v0.5.0 fixture must open");
    assert_eq!(tail, skein::frame::Tail::Clean);
    assert_eq!(thread.role(), Some("look"));
    let terms = thread.terms().expect("recorded terms");
    assert!(terms.legacy, "old flat terms must be recognized as legacy");
    assert_eq!(terms.folder, "/private/tmp/honk-v050-fixture/ws");
    assert_eq!(
        terms.access.reads,
        vec!["/private/tmp/honk-v050-fixture/ws".to_string()]
    );
    assert!(terms.access.writes.is_empty());
    assert!(!terms.access.web);
    assert!(!terms.access.subagent_web);
    assert!(terms.access.subagent_search.is_none());
    // The old record lacked limits and subagent models: conservative defaults apply.
    assert_eq!(terms.access.limits.max_requests, 20);
    assert_eq!(terms.access.subagent_models, vec!["mock".to_string()]);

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
    assert_eq!(requests, 1);
    // The hash chain itself is verified by reading every record.
    assert_eq!(thread.shas.len(), thread.records.len());
    fs::remove_dir_all(&dir).unwrap();
}

// DESIGN.md JRN-01
#[test]
fn old_granted_permission_answer_stays_readable_and_new_answers_are_typed() {
    let old: Record = serde_json::from_str(
        r#"{"kind":"answer","id":"q1","choice":0,"text":"Allow once","granted":"Allow once"}"#,
    )
    .unwrap();
    match old {
        Record::Answer {
            granted, decision, ..
        } => {
            assert_eq!(granted.as_deref(), Some("Allow once"));
            assert_eq!(decision, None);
        }
        other => panic!("unexpected record: {other:?}"),
    }
    let new = Record::Answer {
        id: "q2".into(),
        choice: Some(0),
        text: "Allow".into(),
        granted: None,
        decision: Some(skein::journal::PermissionDecision::Allow),
    };
    let text = serde_json::to_string(&new).unwrap();
    assert!(text.contains("\"decision\":\"allow\""), "{text}");
    assert!(!text.contains("granted"), "{text}");
    let back: Record = serde_json::from_str(&text).unwrap();
    assert_eq!(back, new);
}
