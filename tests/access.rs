//! Regression tests for the one typed access comparison.

use skein::access::Access;
use skein::config::{RunLimitsConfig, StopConfig};

fn limits(requests: u32, seconds: u64) -> RunLimitsConfig {
    RunLimitsConfig {
        max_requests: requests,
        max_wall_seconds: seconds,
        ..RunLimitsConfig::default()
    }
}

// DESIGN.md PERM-09
#[test]
fn access_diff_does_not_report_lower_limits_as_increases() {
    let old = Access {
        limits: limits(20, 600),
        ..Access::default()
    };
    let new = Access {
        limits: limits(9, 590),
        ..Access::default()
    };
    assert_eq!(new.diff(&old), Vec::<String>::new());
    let higher = Access {
        limits: limits(21, 601),
        ..Access::default()
    };
    let diff = higher.diff(&old).join("; ");
    assert!(diff.contains("21 requests"), "{diff}");
    assert!(diff.contains("601 seconds"), "{diff}");
}

// DESIGN.md PERM-09
#[test]
fn access_diff_names_every_field_that_grants_access() {
    let old = Access {
        limits: RunLimitsConfig {
            max_subagent_concurrency: 1,
            ..RunLimitsConfig::default()
        },
        ..Access::default()
    };
    let new = Access {
        reads: vec!["/read".into()],
        writes: vec!["/write".into()],
        web: true,
        subagent_web: true,
        mcp: vec!["server".into()],
        tools: vec!["tool".into()],
        subagent_models: vec!["model".into()],
        limits: RunLimitsConfig {
            max_requests: 21,
            max_tool_calls: 41,
            max_wall_seconds: 660,
            max_subagent_requests: 101,
            max_searches: 41,
            max_subagent_concurrency: 2,
        },
        stop: StopConfig {
            warn_usd: "2.00".into(),
            stop_usd: "6.00".into(),
        },
        command_seconds: 61,
        max_output_bytes: 16_385,
        ..Access::default()
    };
    let diff = new.diff(&old).join("; ");
    for wanted in [
        "commands can read /read",
        "commands can change /write",
        "the thread can read public pages",
        "subagents can read public pages",
        "server",
        "tool",
        "model",
        "a command can take 61 seconds",
        "16385 bytes",
        "21 requests",
        "41 commands",
        "11 minutes",
        "requests of subagents",
        "41 searches",
        "up to 2 subagents",
        "warns at $2.00",
        "stops at $6.00",
    ] {
        assert!(diff.contains(wanted), "missing {wanted:?} in {diff}");
    }
}

// DESIGN.md PERM-09
#[test]
fn access_diff_uses_path_containment() {
    let old = Access {
        reads: vec!["/work".into()],
        writes: vec!["/work".into()],
        ..Access::default()
    };
    let narrower = Access {
        reads: vec!["/work/sub".into()],
        writes: vec!["/work/sub".into()],
        ..Access::default()
    };
    assert_eq!(narrower.diff(&old), Vec::<String>::new());
    let wider = old.diff(&narrower);
    assert!(
        wider
            .iter()
            .any(|m| m.contains("commands can change /work")),
        "{wider:?}"
    );
}

fn terms_with(access: Access) -> skein::terms::Terms {
    use skein::config::Billing;
    use skein::terms::{Route, Terms};
    Terms {
        folder: "/work".into(),
        system: None,
        tool_guidance: None,
        access,
        prompts: None,
        confirmed_providers: Vec::new(),
        confirmed_providers_version: skein::terms::CONFIRMED_PROVIDERS_VERSION,
        delegation: None,
        delegation_pinned: false,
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
            settings: Default::default(),
        },
    }
}

// DESIGN.md JRN-01 PERM-09
#[test]
fn pending_command_never_runs_after_any_access_increase() {
    use skein::journal::{Effect, Journal, Next, Outcome, Record};
    use skein::money::BillingOutcome;
    use skein::provider::{ModelReply, ReplyStatus, ToolCall, ToolCallFunction};

    let old = Access {
        reads: vec!["/work".into()],
        writes: vec!["/work".into()],
        limits: RunLimitsConfig {
            max_subagent_concurrency: 1,
            ..RunLimitsConfig::default()
        },
        ..Access::default()
    };
    let mut new_values: Vec<Access> = Vec::new();
    let mut push = |f: &dyn Fn(&mut Access)| {
        let mut a = old.clone();
        f(&mut a);
        new_values.push(a);
    };
    push(&|a| a.reads.push("/extra".into()));
    push(&|a| a.writes.push("/outside".into()));
    push(&|a| a.web = true);
    push(&|a| a.subagent_web = true);
    push(&|a| a.mcp.push("server".into()));
    push(&|a| a.tools.push("tool".into()));
    push(&|a| a.subagent_models.push("other".into()));
    push(&|a| a.limits.max_requests += 1);
    push(&|a| a.limits.max_tool_calls += 1);
    push(&|a| a.limits.max_wall_seconds += 60);
    push(&|a| a.limits.max_subagent_requests += 1);
    push(&|a| a.limits.max_searches += 1);
    push(&|a| a.limits.max_subagent_concurrency = 2);
    push(&|a| a.stop.warn_usd = "2.00".into());
    push(&|a| a.stop.stop_usd = "6.00".into());
    push(&|a| a.command_seconds += 1);
    push(&|a| a.max_output_bytes += 1);
    push(&|a| {
        a.search = Some(Box::new(skein::search::SearchService {
            name: "parallel".into(),
            service: skein::search::Kind::Parallel,
            url: "https://eu.parallel.ai/v1/search".into(),
            mode: "fast".into(),
            credential_file: "/key".into(),
            price_usd: "0.001".into(),
            checked_on: "2026-12-30".into(),
        }))
    });
    push(&|a| {
        a.subagent_search = Some(Box::new(skein::search::SearchService {
            name: "parallel".into(),
            service: skein::search::Kind::Parallel,
            url: "https://eu.parallel.ai/v1/search".into(),
            mode: "fast".into(),
            credential_file: "/key".into(),
            price_usd: "0.001".into(),
            checked_on: "2026-12-30".into(),
        }))
    });

    for new in new_values {
        let mut journal = Journal::in_memory().unwrap();
        journal
            .append(Record::Terms(Box::new(terms_with(old.clone()))))
            .unwrap();
        journal.append(Record::say("do it")).unwrap();
        journal
            .append(Record::Intent {
                id: "m1".into(),
                effect: Effect::Model(skein::journal::ModelRequest {
                    api: Default::default(),
                    base_url: "http://127.0.0.1:1".into(),
                    billing: skein::config::Billing::Metered,
                    system: None,
                    params: serde_json::json!({"model": "mock", "prompt_version": 5}),
                    request_sha256: "0".repeat(64),
                    price: None,
                    reserved: skein::money::PicoUsd::ZERO,
                }),
            })
            .unwrap();
        let mut reply = ModelReply::without_reply(
            ReplyStatus::Completed,
            BillingOutcome::VerifiedZero {
                reason: "test".into(),
            },
            String::new(),
        );
        reply.tool_calls.push(ToolCall {
            id: "c1".into(),
            kind: "function".into(),
            function: ToolCallFunction {
                name: "exec".into(),
                arguments: r#"{"command":"echo hi"}"#.into(),
            },
        });
        journal
            .append(Record::Receipt {
                id: "m1".into(),
                duration_ms: 1,
                outcome: Outcome::Model(Box::new(reply)),
            })
            .unwrap();
        assert!(matches!(journal.thread().next(), Next::RunTools(_)));
        journal
            .append(Record::Terms(Box::new(terms_with(new.clone()))))
            .unwrap();
        assert!(
            matches!(journal.thread().next(), Next::CallModel),
            "pending command ran under wider access: {:?}",
            new.diff(&old)
        );
    }
}
