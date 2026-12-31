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
