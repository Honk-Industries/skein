//! The Parallel search service: request format and response parsing. Everything that applies to all
//! services is in `search`.
//!
//! Based on the published API description as of 2026-12-26. Responses contain a usage count but no
//! price.

use crate::search::{Found, Question, Reply, SearchService};
use serde::Deserialize;
use serde_json::{json, Value};

/// The maximum number of wordings per request, which is billed as one search. The service ignores
/// any after the fifth.
pub const MAX_WORDINGS: usize = 3;
/// The request header that carries the API key.
pub const KEY: &str = "x-api-key";
/// The only addresses to which the key is sent, with their data retention policy as published on
/// 2026-12-26.
const ENDPOINTS: [(&str, &str); 2] = [
    (
        "https://eu.parallel.ai/v1/search",
        "states that it stores neither queries nor results",
    ),
    (
        "https://api.parallel.ai/v1/search",
        "may store queries and results and use them for training",
    ),
];
/// The search modes that the service accepts.
const MODES: [&str; 4] = ["fast", "turbo", "basic", "advanced"];
/// Requesting more than ten results costs extra.
const MAX_RESULTS: usize = 10;
/// The total number of excerpt characters to request in one answer.
const MAX_EXCERPT_CHARS: usize = 12_000;

pub fn check(s: &SearchService) -> Result<(), String> {
    if !ENDPOINTS.iter().any(|p| p.0 == s.url) {
        return Err(format!(
            "\"url\" must be {} or {}",
            ENDPOINTS[0].0, ENDPOINTS[1].0
        ));
    }
    if !MODES.contains(&s.mode.as_str()) {
        return Err(format!(
            "unknown mode {:?}; use one of: {}",
            s.mode,
            MODES.join(", ")
        ));
    }
    // The service would reject every request.
    if s.mode == "advanced" && s.url == ENDPOINTS[0].0 {
        return Err("mode \"advanced\" is not available at the EU address".into());
    }
    Ok(())
}

/// The retention policy published for the configured address, for the user to weigh before
/// authorizing searches.
pub fn retention_policy(s: &SearchService) -> &'static str {
    ENDPOINTS.iter().find(|p| p.0 == s.url).map_or("", |p| p.1)
}

pub fn body(s: &SearchService, q: &Question) -> Value {
    // The mode is always set, because the service's default is the slowest and most expensive.
    let mut body = json!({
        "search_queries": q.queries,
        "mode": s.mode,
        "max_chars_total": MAX_EXCERPT_CHARS,
        "advanced_settings": {"max_results": MAX_RESULTS},
    });
    if let Some(goal) = &q.goal {
        body["objective"] = json!(goal);
    }
    body
}

/// The results in a response, for a test query.
pub fn results(raw: &str) -> Result<Vec<Found>, String> {
    Ok(read(raw.as_bytes())?.found)
}

pub fn read(raw: &[u8]) -> Result<Reply, String> {
    #[derive(Deserialize)]
    struct Response {
        search_id: String,
        results: Vec<SearchResult>,
        #[serde(default)]
        warnings: Option<Vec<Warning>>,
        #[serde(default)]
        usage: Option<Value>,
    }
    #[derive(Deserialize)]
    struct SearchResult {
        url: String,
        #[serde(default)]
        title: Option<String>,
        #[serde(default)]
        publish_date: Option<String>,
        excerpts: Vec<String>,
    }
    #[derive(Deserialize)]
    struct Warning {
        message: String,
    }
    let all: Response = serde_json::from_slice(raw).map_err(|error| {
        // The parser's message is omitted, because it would quote the response, which may contain
        // text the user did not intend to share.
        crate::prompts::errors::search_invalid_json(error.line(), error.column())
    })?;
    let one = |r: SearchResult| Found {
        url: r.url,
        title: r.title,
        dated: r.publish_date,
        words: r.excerpts.join("\n\n"),
    };
    Ok(Reply {
        id: all.search_id,
        counted: all.usage,
        warnings: all
            .warnings
            .unwrap_or_default()
            .into_iter()
            .map(|w| w.message)
            .collect(),
        found: all.results.into_iter().map(one).collect(),
    })
}

/// The reason given for a rejected request. The response to an invalid key has a different format
/// from all others.
pub fn why(raw: &[u8]) -> Option<String> {
    let value: Value = serde_json::from_slice(raw).ok()?;
    value["error"]["message"]
        .as_str()
        .or(value["message"].as_str())
        .map(str::to_string)
}
