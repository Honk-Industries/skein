//! A thread's authority: the one comparison that decides whether access increases.
//!
//! Every field that can grant access lives here. `Access::diff` names each field explicitly, so a
//! new field cannot be forgotten. Paths are compared by containment of the recorded paths as text;
//! this comparison never resolves paths on disk.

use crate::config::{RunLimitsConfig, StopConfig};
use crate::money::PicoUsd;
use crate::role::short;
use crate::search::SearchService;
use serde::{Deserialize, Serialize};
use std::path::Path;

fn default_command_seconds() -> u64 {
    60
}

fn default_max_output_bytes() -> usize {
    16_384
}

/// Everything a thread or role may do. Behavior that grants no access (prompt, effort, delegation
/// style, clarification, tool guidance) is recorded outside this type.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Access {
    /// Canonical directories that commands may read.
    #[serde(default)]
    pub reads: Vec<String>,
    /// The subset of directories in which commands may change files.
    #[serde(default)]
    pub writes: Vec<String>,
    /// The thread itself may retrieve public pages (an online subagent). A lead uses
    /// `subagent_web` instead.
    #[serde(default)]
    pub web: bool,
    /// The search service the thread itself may use, if it is an online subagent.
    #[serde(default)]
    pub search: Option<Box<SearchService>>,
    /// Subagents of this thread may retrieve public pages, without access to the user's files.
    #[serde(default)]
    pub subagent_web: bool,
    /// The search service that subagents of this thread may use.
    #[serde(default)]
    pub subagent_search: Option<Box<SearchService>>,
    /// External local stdio MCP servers this thread may call.
    #[serde(default)]
    pub mcp: Vec<String>,
    /// Custom executable tools this thread may run.
    #[serde(default)]
    pub tools: Vec<String>,
    /// The models subagents may use. An absent list in a role means only the thread's own model;
    /// the recorded access always names the resolved list.
    #[serde(default)]
    pub subagent_models: Vec<String>,
    /// Limits for one turn.
    #[serde(default)]
    pub limits: RunLimitsConfig,
    /// Spending warning and stop thresholds.
    #[serde(default)]
    pub stop: StopConfig,
    /// Time limit for one command, in seconds.
    #[serde(default = "default_command_seconds")]
    pub command_seconds: u64,
    /// Maximum output kept from one command, in bytes.
    #[serde(default = "default_max_output_bytes")]
    pub max_output_bytes: usize,
}

impl Default for Access {
    fn default() -> Self {
        Self {
            reads: Vec::new(),
            writes: Vec::new(),
            web: false,
            search: None,
            subagent_web: false,
            subagent_search: None,
            mcp: Vec::new(),
            tools: Vec::new(),
            subagent_models: Vec::new(),
            limits: RunLimitsConfig::default(),
            stop: StopConfig::default(),
            command_seconds: default_command_seconds(),
            max_output_bytes: default_max_output_bytes(),
        }
    }
}

/// Whether a recorded path is an absolute path without `.` or `..` components. Access paths are
/// canonical when recorded; a noncanonical path in a journal fails closed in comparisons.
fn clean(path: &str) -> bool {
    let path = Path::new(path);
    path.is_absolute()
        && !path.components().any(|part| {
            matches!(
                part,
                std::path::Component::CurDir | std::path::Component::ParentDir
            )
        })
}

/// A directory is covered when it is equal to, or inside, a recorded directory.
fn covers(allowed: &[String], candidate: &str) -> bool {
    if !clean(candidate) {
        return false;
    }
    let path = Path::new(candidate);
    allowed
        .iter()
        .any(|dir| clean(dir) && path.starts_with(Path::new(dir)))
}

/// Whether `candidate` is equal to or inside one of the recorded canonical directories. A
/// noncanonical candidate is never covered.
pub fn path_covered(allowed: &[String], candidate: &str) -> bool {
    covers(allowed, candidate)
}

/// Paths in `new` that `old` does not cover, in their original order, without duplicates.
fn uncovered(old: &[String], new: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    for path in new {
        if !covers(old, path) && !out.contains(path) {
            out.push(path.clone());
        }
    }
    out
}

fn display(path: &str, here: Option<&Path>) -> String {
    if path == "." || here.is_some_and(|here| Path::new(path) == here) {
        "this directory".to_string()
    } else {
        short(Path::new(path))
    }
}

impl Access {
    /// Describe every way `self` allows more than `old`. An empty result means no increase.
    pub fn diff(&self, old: &Access) -> Vec<String> {
        self.diff_in(old, None)
    }

    /// Like [`Access::diff`], but shows a path equal to `here` as `this directory`.
    pub fn diff_in(&self, old: &Access, here: Option<&Path>) -> Vec<String> {
        // Destructure so that adding a field to `Access` fails to compile until it is compared.
        let Access {
            reads,
            writes,
            web,
            search,
            subagent_web,
            subagent_search,
            mcp,
            tools,
            subagent_models,
            limits,
            stop,
            command_seconds,
            max_output_bytes,
        } = self;
        let mut out = Vec::new();

        let new_writes = uncovered(&old.writes, writes);
        let new_reads: Vec<String> = uncovered(&old.reads, reads)
            .into_iter()
            .filter(|path| !new_writes.contains(path))
            .collect();
        if !new_reads.is_empty() {
            let names: Vec<String> = new_reads.iter().map(|path| display(path, here)).collect();
            out.push(format!("commands can read {}", names.join(", ")));
        }
        if !new_writes.is_empty() {
            let names: Vec<String> = new_writes.iter().map(|path| display(path, here)).collect();
            out.push(format!("commands can change {}", names.join(", ")));
        }
        if *web && !old.web {
            out.push("the thread can read public pages, without access to your files".into());
        }
        if let Some(now) = search {
            if old.search.as_deref().is_none_or(|was| !now.is(was)) {
                out.push(format!(
                    "the thread can search with {}, which receives its queries",
                    now.recipient()
                ));
            }
        }
        if *command_seconds > old.command_seconds {
            out.push(format!(
                "a command can take {command_seconds} seconds instead of {}",
                old.command_seconds
            ));
        }
        if *max_output_bytes > old.max_output_bytes {
            out.push(format!(
                "a command can keep {max_output_bytes} bytes of output instead of {}",
                old.max_output_bytes
            ));
        }
        if *subagent_web && !old.subagent_web {
            out.push("subagents can read public pages, without access to your files".into());
        }
        if let Some(now) = subagent_search {
            if old
                .subagent_search
                .as_deref()
                .is_none_or(|was| !now.is(was))
            {
                out.push(format!(
                    "subagents can search with {}, which receives their queries",
                    now.recipient()
                ));
            }
        }
        let added_mcp: Vec<&str> = mcp
            .iter()
            .filter(|name| !old.mcp.contains(name))
            .map(String::as_str)
            .collect();
        if !added_mcp.is_empty() {
            out.push(format!(
                "role can call external MCP servers: {}",
                added_mcp.join(", ")
            ));
        }
        let added_tools: Vec<&str> = tools
            .iter()
            .filter(|name| !old.tools.contains(name))
            .map(String::as_str)
            .collect();
        if !added_tools.is_empty() {
            out.push(format!(
                "role can run custom executable tools: {}",
                added_tools.join(", ")
            ));
        }
        let added_models: Vec<&str> = subagent_models
            .iter()
            .filter(|name| !old.subagent_models.contains(name))
            .map(String::as_str)
            .collect();
        if !added_models.is_empty() {
            out.push(format!("subagents can use {}", added_models.join(", ")));
        }

        let mut longer = |now: u64, then: u64, unit: &str| {
            if then > now {
                out.push(format!("a turn can take {then} {unit} instead of {now}"));
            }
        };
        let (was, is) = (&old.limits, limits);
        if was.max_wall_seconds % 60 == 0 && is.max_wall_seconds % 60 == 0 {
            longer(
                was.max_wall_seconds / 60,
                is.max_wall_seconds / 60,
                "minutes",
            );
        } else {
            longer(was.max_wall_seconds, is.max_wall_seconds, "seconds");
        }
        longer(was.max_requests.into(), is.max_requests.into(), "requests");
        longer(
            was.max_tool_calls.into(),
            is.max_tool_calls.into(),
            "commands",
        );
        longer(
            was.max_subagent_requests.into(),
            is.max_subagent_requests.into(),
            "requests of subagents",
        );
        longer(was.max_searches.into(), is.max_searches.into(), "searches");
        if is.max_subagent_concurrency > was.max_subagent_concurrency {
            out.push(format!(
                "up to {} subagents can run concurrently instead of {}",
                is.max_subagent_concurrency, was.max_subagent_concurrency
            ));
        }
        // An amount that cannot be read allows nothing.
        let picos = |s: &str| PicoUsd::parse_decimal_str(s, false).unwrap_or_default();
        let more = |a: &str, b: &str| picos(b) > picos(a);
        if more(&old.stop.warn_usd, &stop.warn_usd) {
            out.push(format!(
                "a thread warns at ${} instead of ${}",
                stop.warn_usd, old.stop.warn_usd
            ));
        }
        if more(&old.stop.stop_usd, &stop.stop_usd) {
            out.push(format!(
                "a thread stops at ${} instead of ${}, based on an estimate",
                stop.stop_usd, old.stop.stop_usd
            ));
        }
        out
    }

    /// Whether `self` grants any authority that `old` did not.
    pub fn increases(&self, old: &Access) -> bool {
        !self.diff(old).is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with_limits(requests: u32, seconds: u64) -> Access {
        Access {
            limits: RunLimitsConfig {
                max_requests: requests,
                max_wall_seconds: seconds,
                ..RunLimitsConfig::default()
            },
            ..Access::default()
        }
    }

    #[test]
    fn lower_limits_and_narrower_paths_are_not_increases() {
        let old = with_limits(20, 600);
        let new = with_limits(9, 590);
        assert!(new.diff(&old).is_empty(), "{:?}", new.diff(&old));

        let old = Access {
            reads: vec!["/work".into()],
            writes: vec!["/work".into()],
            ..Access::default()
        };
        let new = Access {
            reads: vec!["/work/sub".into()],
            writes: vec!["/work/sub".into()],
            ..Access::default()
        };
        assert!(new.diff(&old).is_empty(), "{:?}", new.diff(&old));
        let back = old.diff(&new);
        assert!(
            back.iter().any(|m| m.contains("commands can change")),
            "{back:?}"
        );
    }

    #[test]
    fn every_field_reports_its_increase() {
        let old = Access {
            limits: RunLimitsConfig {
                max_subagent_concurrency: 1,
                ..RunLimitsConfig::default()
            },
            ..Access::default()
        };
        let new = Access {
            reads: vec!["/a".into(), "/b".into()],
            writes: vec!["/a".into()],
            web: true,
            search: None,
            subagent_web: true,
            subagent_search: None,
            mcp: vec!["srv".into()],
            tools: vec!["tool".into()],
            subagent_models: vec!["model".into()],
            limits: RunLimitsConfig {
                max_requests: 21,
                max_tool_calls: 41,
                max_wall_seconds: 660,
                max_subagent_requests: 101,
                max_searches: 41,
                max_subagent_concurrency: 8,
            },
            stop: StopConfig {
                warn_usd: "2.00".into(),
                stop_usd: "6.00".into(),
            },
            command_seconds: 61,
            max_output_bytes: 16_385,
        };
        let diff = new.diff(&old).join("; ");
        for wanted in [
            "commands can read /b",
            "commands can change /a",
            "the thread can read public pages",
            "subagents can read public pages",
            "srv",
            "tool",
            "model",
            "a command can take 61 seconds",
            "16385 bytes",
            "21 requests",
            "41 commands",
            "11 minutes",
            "requests of subagents",
            "41 searches",
            "2.00",
            "6.00",
        ] {
            assert!(diff.contains(wanted), "missing {wanted:?} in {diff}");
        }
    }

    #[test]
    fn noncanonical_paths_never_count_as_covered() {
        let old = Access {
            reads: vec!["/work".into()],
            writes: vec!["/work".into()],
            ..Access::default()
        };
        let new = Access {
            reads: vec!["/work/../outside".into()],
            writes: vec!["/work/../outside".into()],
            ..Access::default()
        };
        let diff = new.diff(&old).join("; ");
        assert!(
            diff.contains("commands can change /work/../outside"),
            "{diff}"
        );
        let read_only = Access {
            reads: vec!["/work/../outside".into()],
            ..Access::default()
        };
        let diff = read_only.diff(&old).join("; ");
        assert!(
            diff.contains("commands can read /work/../outside"),
            "{diff}"
        );
        let sibling = Access {
            reads: vec!["/workshop".into()],
            ..Access::default()
        };
        assert!(
            !sibling.diff(&old).is_empty(),
            "a sibling path must not be covered by a prefix"
        );
    }

    #[test]
    fn search_changes_report_the_recipient() {
        use crate::search::{Kind, SearchService};
        let service = |url: &str| SearchService {
            name: "parallel".into(),
            service: Kind::Parallel,
            url: url.into(),
            mode: "fast".into(),
            credential_file: "/key".into(),
            price_usd: "0.001".into(),
            checked_on: "2026-12-30".into(),
        };
        let old = Access {
            subagent_search: Some(Box::new(service("https://eu.parallel.ai/v1/search"))),
            ..Access::default()
        };
        let same = Access {
            subagent_search: Some(Box::new(service("https://eu.parallel.ai/v1/search"))),
            ..Access::default()
        };
        assert!(same.diff(&old).is_empty());
        let changed = Access {
            subagent_search: Some(Box::new(service("https://api.parallel.ai/v1/search"))),
            ..Access::default()
        };
        assert!(changed
            .diff(&old)
            .iter()
            .any(|m| m.contains("subagents can search")));
        let off = Access::default();
        assert!(off.diff(&old).is_empty());
    }
}
