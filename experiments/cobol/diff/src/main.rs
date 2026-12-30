use serde_json::json;
use skein::journal::{self, Effect, Journal, Outcome, Record, Speaker, ToolResult};
use skein::money::BillingOutcome;
use skein::provider::{ModelReply, ReplyStatus};
use std::path::Path;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args.get(1).map(String::as_str) {
        Some("journal-read") => {
            let dir = Path::new(&args[2]);
            let out = match journal::read(dir) {
                Ok((thread, tail)) => {
                    let ending = skein::events::ending(&thread);
                    json!({
                        "ok": true,
                        "records": thread.records,
                        "tail": match tail {
                            skein::frame::Tail::Clean => json!({"kind":"clean"}),
                            skein::frame::Tail::Torn { offset, detail } => json!({"kind":"torn","offset":offset,"detail":detail}),
                            skein::frame::Tail::Corrupt { offset, detail } => json!({"kind":"corrupt","offset":offset,"detail":detail}),
                        },
                        "ending": {
                            "state": ending.state,
                            "why": ending.why,
                            "by_user": ending.by_user,
                        }
                    })
                }
                Err(e) => json!({"ok": false, "error": e}),
            };
            println!("{}", out);
        }
        Some("make-basic") => {
            let dir = Path::new(&args[2]);
            let mut j = Journal::open(dir).unwrap();
            // Journal::open writes Open. Add terms? Terms is needed for result model/billing.
            let terms: skein::terms::Terms = serde_json::from_value(json!({
                "folder": "/tmp/work",
                "reads": ["/tmp/work"],
                "route": {"name":"local","base_url":"http://127.0.0.1:9/v1","model":"mock","billing":"local"}
            })).unwrap();
            j.append(Record::Terms(terms)).unwrap();
            j.append(Record::Say {
                text: "do it".into(),
                by: Some(Speaker::Lead),
                piped: None,
                pictures: vec![],
                note: None,
                with: vec![],
                offers: vec![],
                after: None,
            }).unwrap();
            j.append(Record::Intent {
                id: "m1".into(),
                effect: Effect::Model(serde_json::from_value(json!({
                    "base_url":"http://127.0.0.1:9/v1",
                    "system":null,
                    "params":{"model":"mock"},
                    "request_sha256":"abc",
                    "reserved":0
                })).unwrap()),
            }).unwrap();
            let reply = ModelReply {
                status: ReplyStatus::Completed,
                http_status: Some(200),
                response_provider: None,
                response_model: None,
                response_effort: None,
                response_tier: None,
                response_id: None,
                prompt_tokens: Some(1),
                cached_tokens: None,
                cache_write_tokens: None,
                completion_tokens: Some(1),
                reasoning_tokens: None,
                billing: BillingOutcome::Settled { cost_picos: skein::money::PicoUsd::from_picos(1000000000).unwrap() },
                text: "the answer".into(),
                tool_calls: vec![],
                items: vec![],
                request_id: None,
                again_in: None,
                raw: "{}".into(),
                error: None,
            };
            j.append(Record::Receipt { id: "m1".into(), duration_ms: 1, outcome: Outcome::Model(Box::new(reply)) }).unwrap();
            drop(j);
            println!("{}", json!({"ok": true}));
        }
        Some("make-blob") => {
            let dir = Path::new(&args[2]);
            let mut j = Journal::open(dir).unwrap();
            let big = "x".repeat(40_000);
            j.append(Record::Say {
                text: big,
                by: Some(Speaker::Owner),
                piped: None,
                pictures: vec![],
                note: None,
                with: vec![],
                offers: vec![],
                after: None,
            }).unwrap();
            drop(j);
            println!("{}", json!({"ok": true}));
        }
        Some("make-tool") => {
            let dir = Path::new(&args[2]);
            let mut j = Journal::open(dir).unwrap();
            j.append(Record::Intent {
                id: "t1".into(),
                effect: Effect::Tool(serde_json::from_value(json!({
                    "id":"call1","type":"function",
                    "function":{"name":"exec","arguments":"{\"command\":\"true\"}"}
                })).unwrap()),
            }).unwrap();
            j.append(Record::Receipt {
                id: "t1".into(),
                duration_ms: 2,
                outcome: Outcome::Tool(ToolResult { ran: true, error: None, content: "{\"exit_code\":0}".into(), used: None }),
            }).unwrap();
            drop(j);
            println!("{}", json!({"ok": true}));
        }
        Some("make-records") => {
            let dir = Path::new(&args[2]);
            let raw = std::fs::read_to_string(&args[3]).unwrap();
            let values: Vec<serde_json::Value> = serde_json::from_str(&raw).unwrap();
            let mut j = Journal::open(dir).unwrap();
            for mut v in values {
                if let Some(o) = v.as_object_mut() { o.remove("at"); }
                let r: Record = serde_json::from_value(v).unwrap();
                j.append(r).unwrap();
            }
            drop(j);
            println!("{}", json!({"ok": true}));
        }
        _ => {
            eprintln!("usage: journal-read DIR | make-basic DIR | make-blob DIR | make-tool DIR | make-records DIR FILE");
            std::process::exit(2);
        }
    }
}
