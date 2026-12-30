//! Web search, for subagents that were given permission to use it.
//!
//! A search query, written by a model, is sent to a company. Search is therefore a separate
//! permission from reading pages, and the restriction depends on what the author of the query has
//! seen, not on how the text looks. A search subagent has access only to its task, search results
//! and pages it opened. Its task is either written by a lead that has not seen any of the user's
//! files, or consists of the user's own words (`words::private_source`).
//!
//! Each call sends one request, or none if a subagent already sent the same query in this turn. The
//! exact queries are recorded before they are sent, and never repeated automatically. The service
//! reports a usage count but no price, so no cost is recorded; the price in the settings is used
//! only for the spending threshold.
//!
//! Search results are untrusted text, like web pages. The addresses they contain are numbered, so
//! that `web` can open them. To support another service, add a module like `parallel`.

pub mod parallel;

use crate::credential::read_key;
use crate::durability::{sha256_hex, ExclusiveLock};
use crate::engine::counted;
use crate::interrupt::{self, is_cancelled};
use crate::journal::{now_ms, Effect, Journal, Outcome, Record, ToolResult};
use crate::page;
use crate::provider::ToolCall;
use crate::web::{self, Address, PageCache};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::fs;
use std::path::Path;
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

/// The name of the search tool.
pub const NAME: &str = "search";
/// The maximum length of a query and of the goal, in characters.
const MAX_QUERY_CHARS: usize = 200;
const MAX_GOAL_CHARS: usize = 500;
/// The maximum length of the results shown immediately, per page and in total, in characters.
const MAX_CHARS_PER_PAGE: usize = 500;
const MAX_CHARS_SHOWN: usize = 6000;
/// The maximum number of results that are kept from one search.
const MAX_PAGES: usize = 10;
/// The time limit for one search request.
const REQUEST_TIMEOUT: Duration = Duration::from_secs(20);
/// The time limit for a search, including waiting for another subagent with the same query.
const SEARCH_TIMEOUT: Duration = Duration::from_secs(45);
/// The maximum size of a search response.
const MAX_RESPONSE_BYTES: usize = 2 << 20;
/// How long a query or the service stays blocked if it must not be used again in this turn, in
/// seconds. Longer than the longest turn.
const REST_OF_TURN: u64 = 24 * 3600;
/// The number of seconds to wait after an error if the service does not specify a delay.
const DEFAULT_DELAY: u64 = 5;

// ---- credential and test checks ----

/// The result of a single test query.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TestSearchResult {
    pub status: u16,
    pub latency_ms: u64,
    pub result_count: usize,
}

/// Check that a search service has a private, non-empty key file before a turn or delegate starts.
pub fn check_credential_file(service: &SearchService) -> Result<(), String> {
    if !Path::new(&service.credential_file).is_absolute() {
        return Err(format!(
            "search service {:?}: key file {:?} must be an absolute path; run skein login parallel",
            service.name, service.credential_file
        ));
    }
    match read_key(&service.credential_file) {
        Ok(_) => Ok(()),
        Err(e) => {
            if Path::new(&service.credential_file).metadata().is_err() {
                Err(format!(
                    "search service {:?}: key file {:?} is missing; run skein login parallel",
                    service.name, service.credential_file
                ))
            } else if e.contains("chmod 600") || e.contains("accessible to other users") {
                Err(format!(
                    "search service {:?}: key file {:?} is accessible to other users; run chmod 600 {:?}",
                    service.name, service.credential_file, service.credential_file
                ))
            } else {
                Err(format!("search service {:?}: {e}", service.name))
            }
        }
    }
}

/// Send one minimal search query to verify the service and key. This is only called when the user
/// asks for it.
pub fn test_query(service: &SearchService) -> Result<TestSearchResult, String> {
    check_credential_file(service)?;
    let key = read_key(&service.credential_file)?;
    let question = Question {
        queries: vec!["skein".to_string()],
        goal: None,
    };
    let mut body = service.body(&question);
    body["advanced_settings"]["max_results"] = json!(3);
    let header = match service.service {
        Kind::Parallel => parallel::KEY,
    };
    let began = Instant::now();
    let reply = crate::web::post(
        &service.url,
        (header, &key),
        &body,
        Duration::from_secs(15),
        MAX_RESPONSE_BYTES,
    );
    let latency_ms = began.elapsed().as_millis() as u64;
    match reply {
        Ok((status, _, raw)) => {
            let text = String::from_utf8_lossy(&raw).replace(&key, "[key]");
            if status != 200 {
                let said = match service.service {
                    Kind::Parallel => parallel::why(raw.as_slice()),
                };
                let detail = said.map_or(String::new(), |words| {
                    format!(": {}", short(&words.replace(&key, "[key]"), 300))
                });
                return Err(format!("HTTP {status} after {latency_ms} ms{detail}"));
            }
            match service.service {
                Kind::Parallel => match parallel::results(&text) {
                    Ok(found) => Ok(TestSearchResult {
                        status,
                        latency_ms,
                        result_count: found.len(),
                    }),
                    Err(e) => Err(format!("HTTP {status} after {latency_ms} ms: {e}")),
                },
            }
        }
        Err((sent, e)) => {
            if sent {
                Err(format!("request failed after {latency_ms} ms: {e}"))
            } else {
                Err(format!("nothing was sent after {latency_ms} ms: {e}"))
            }
        }
    }
}

// ---- services ----

/// A pinned search service, configured in `search/NAME.json`. The equivalent of a route.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SearchService {
    /// The name of the file, which must not be repeated in the settings.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
    /// The service that receives the searches.
    pub service: Kind,
    /// The address to which the searches are sent.
    pub url: String,
    /// The search mode that the settings select.
    pub mode: String,
    /// The path of the credential file, never the key itself.
    pub credential_file: String,
    /// The price per search according to the user, and the date it was checked. Used only for the
    /// spending threshold.
    pub price_usd: String,
    pub checked_on: String,
}

/// The search services that Skein supports.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Parallel,
}

impl SearchService {
    /// Validate the settings of the service against what it accepts.
    pub fn check(&self) -> Result<(), String> {
        crate::money::PicoUsd::parse_decimal_str(&self.price_usd, false)
            .map_err(|e| format!("price_usd: {e}"))?;
        crate::config::day(&self.checked_on)
            .ok_or("checked_on: expected a date such as 2026-12-26")?;
        match self.service {
            Kind::Parallel => parallel::check(self),
        }
    }

    /// The recipient of the queries, as displayed to the user and to models.
    pub fn recipient(&self) -> String {
        match self.service {
            Kind::Parallel => format!(
                "Parallel ({}, {})",
                crate::config::host(&self.url),
                self.mode
            ),
        }
    }

    /// The retention policy of the service, as published.
    pub fn retention(&self) -> &'static str {
        match self.service {
            Kind::Parallel => parallel::retention_policy(self),
        }
    }

    /// Whether two services are equivalent, so that the user does not have to accept a change. The
    /// price is ignored.
    pub fn is(&self, other: &Self) -> bool {
        let (price_usd, checked_on) = (other.price_usd.clone(), other.checked_on.clone());
        Self {
            price_usd,
            checked_on,
            ..self.clone()
        } == *other
    }

    /// The maximum number of wordings that the service accepts in one request.
    fn wordings(&self) -> usize {
        match self.service {
            Kind::Parallel => parallel::MAX_WORDINGS,
        }
    }

    /// The request body for one search.
    fn body(&self, q: &Question) -> Value {
        match self.service {
            Kind::Parallel => parallel::body(self, q),
        }
    }
}

/// A search requested by a model, independent of the service.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Question {
    /// Alternative wordings of the same search.
    pub queries: Vec<String>,
    /// What the search should establish, if the model said.
    #[serde(default)]
    pub goal: Option<String>,
}

/// The results of a search, independent of the service.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Reply {
    /// The request ID assigned by the service.
    pub id: String,
    /// The usage count, as reported by the service.
    pub counted: Option<Value>,
    /// Warnings from the service, for the model.
    pub warnings: Vec<String>,
    /// The results, in the order that the service ranked them.
    pub found: Vec<Found>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Found {
    /// The address of the page.
    pub url: String,
    /// The title of the page, if the service gave one.
    pub title: Option<String>,
    /// The publication date, if the service reported one.
    pub dated: Option<String>,
    /// The excerpt that the service returned.
    pub words: String,
}

/// A request, recorded before it is sent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Sent {
    /// The name of the service in the settings.
    pub by: String,
    /// The address to which the search was sent.
    pub url: String,
    /// The body of the request.
    pub body: Value,
    /// The expected price at the time.
    pub price_usd: String,
}

/// The result of a request. The response does not contain a price.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ended {
    /// False if nothing was sent over the network.
    pub sent: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub http_status: Option<u16>,
    /// The request ID assigned by the service.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub search: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub counted: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

// ---- tool interface ----

/// `opens`: whether the subagent can also open pages.
pub fn tool_schema(s: &SearchService, opens: bool) -> Value {
    let max_query_variants = s.wordings();
    json!({
        "type": "function",
        "function": {
            "name": NAME,
            "description": crate::prompts::tools::search_tool_description(&s.recipient(), opens),
            "parameters": {
                "type": "object",
                "additionalProperties": false,
                "required": ["queries"],
                "properties": {
                    "queries": {"type": "array", "minItems": 1, "maxItems": max_query_variants, "items": {"type": "string", "maxLength": MAX_QUERY_CHARS},
                        "description": crate::prompts::tools::search_queries_description(max_query_variants)},
                    "goal": {"type": "string", "maxLength": MAX_GOAL_CHARS, "description": crate::prompts::tools::SEARCH_GOAL_DESCRIPTION}
                }
            }
        }
    })
}

/// Whether these arguments are a search call.
pub fn is_call(arguments: &str) -> bool {
    serde_json::from_str::<Question>(arguments).is_ok()
}

/// The queries of a call, for display.
pub fn requested_queries(arguments: &str) -> Option<String> {
    let question: Question = serde_json::from_str(arguments).ok()?;
    Some(question.queries.join(" · ")).filter(|queries| !queries.is_empty())
}

/// The question, after checking it against the limits of the service.
fn parse_question(arguments: &str, service: &SearchService) -> Result<Question, String> {
    let mut question: Question = serde_json::from_str(arguments)
        .map_err(|error| format!("invalid_tool_arguments: {error}"))?;
    question.goal = question.goal.filter(|goal| !goal.trim().is_empty());
    if question.queries.is_empty() || question.queries.len() > service.wordings() {
        return Err(crate::prompts::errors::search_query_count_error(
            service.wordings(),
        ));
    }
    let exceeds_limit = |text: &String, limit: usize| text.chars().count() > limit;
    if question
        .queries
        .iter()
        .any(|t| t.trim().is_empty() || exceeds_limit(t, MAX_QUERY_CHARS))
        || question
            .goal
            .iter()
            .any(|g| exceeds_limit(g, MAX_GOAL_CHARS))
    {
        return Err(crate::prompts::errors::search_query_length_error(
            MAX_QUERY_CHARS,
            MAX_GOAL_CHARS,
        ));
    }
    Ok(question)
}

/// The key that identifies equivalent searches, regardless of spelling and the order of wordings.
/// The goal is ignored, because every subagent phrases it differently.
fn search_key(s: &SearchService, q: &Question) -> String {
    let plain = |t: &String| {
        t.to_lowercase()
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
    };
    let mut all: Vec<String> = q.queries.iter().map(plain).collect();
    all.sort();
    all.dedup();
    sha256_hex(json!([s.url, s.mode, all]).to_string().as_bytes())[..32].to_string()
}

// ---- sending ----

/// The results of a search that are shared by all subagents of a turn.
#[derive(Serialize, Deserialize)]
struct SharedResults {
    /// When the search was completed.
    at: u64,
    /// The results, as received.
    reply: Reply,
}

enum Claim {
    Finished(SharedResults),
    /// While this lock is held, no other subagent sends the same search.
    Acquired(ExclusiveLock),
}

/// Claim the right to send this search, or return the results that another subagent already
/// received. The lock in `Claim::Acquired` is held until the search has been recorded.
fn claim(
    page_cache: &PageCache,
    key: &str,
    service: &str,
    until: Instant,
) -> Result<Claim, String> {
    let held = page_cache.lock(&format!("search-{key}"), until)?;
    let there = fs::read(page_cache.file(&format!("search-{key}"))).ok();
    if let Some(kept) = there.and_then(|raw| serde_json::from_slice(&raw).ok()) {
        return Ok(Claim::Finished(kept));
    }
    let query_block_key = format!("search-{key}-not");
    let service_backoff_key = format!("service-{service}-until");
    // If the service requested a delay, wait for it. This search has not been sent yet, so nothing
    // is repeated.
    while let Some((_, end)) = web::blocked_until(&page_cache.file(&service_backoff_key))
        .filter(|_| !page_cache.file(&query_block_key).exists())
    {
        let rest = Duration::from_secs(end.saturating_sub(now_ms() / 1000));
        if Instant::now() + rest + REQUEST_TIMEOUT > until {
            break;
        }
        thread::sleep(rest.min(Duration::from_millis(500)));
    }
    let service_backoff = web::blocked_until(&page_cache.file(&service_backoff_key))
        .map(|(reason, end)| (reason, end.saturating_sub(now_ms() / 1000)));
    let query_blocked = web::blocked_until(&page_cache.file(&query_block_key));
    match (service_backoff, query_blocked) {
        // Errors that cannot be resolved within this turn are reported without a time.
        (Some((reason, left)), _) if left > 3600 => {
            Err(crate::prompts::errors::search_permanent_error(&reason))
        }
        (_, Some((reason, _))) => Err(crate::prompts::errors::search_duplicate_blocked(&reason)),
        (Some((reason, left)), None) => Err(crate::prompts::errors::search_temporary_backoff(
            &reason,
            &counted(left, "second"),
        )),
        (None, None) => Ok(Claim::Acquired(held)),
    }
}

/// Send one request. Also returns the results to be shared with other subagents.
fn ask(
    page_cache: &PageCache,
    service: &SearchService,
    key: &str,
    secret: &str,
    body: &Value,
    left: Duration,
) -> (Ended, Option<SharedResults>) {
    let mut end = Ended {
        sent: true,
        http_status: None,
        search: None,
        counted: None,
        error: None,
    };
    let record_block = |reason: &str, name: &str, seconds: u64| {
        web::block_until(&page_cache.file(name), now_ms() / 1000 + seconds, reason);
    };
    let query_block_key = format!("search-{key}-not");
    let service_backoff_key = format!("service-{}-until", service.name);
    let header = match service.service {
        Kind::Parallel => parallel::KEY,
    };
    // Recorded before sending, so that other subagents do not repeat the search if this process
    // dies before recording a result.
    record_block(
        crate::prompts::errors::SEARCH_SENT_OUTCOME_UNKNOWN,
        &query_block_key,
        REST_OF_TURN,
    );
    let (status, wait, raw) = match web::post(
        &service.url,
        (header, secret),
        body,
        REQUEST_TIMEOUT.min(left),
        MAX_RESPONSE_BYTES,
    ) {
        Ok(reply) => reply,
        Err((sent, error)) => {
            // A request that was not sent can be repeated. One that may have been sent may also
            // have been counted.
            if sent {
                record_block(&error, &query_block_key, REST_OF_TURN);
            } else {
                let _ = fs::remove_file(page_cache.file(&query_block_key));
            }
            (end.sent, end.error) = (sent, Some(error));
            return (end, None);
        }
    };
    end.http_status = Some(status);
    // Never pass the API key on, even if the service includes it in its response.
    let raw = String::from_utf8_lossy(&raw)
        .replace(secret, "[key]")
        .into_bytes();
    if status != 200 {
        let said = match service.service {
            Kind::Parallel => parallel::why(&raw),
        };
        // The reason from the service is untrusted text. It must not contain the key or control the
        // terminal.
        let detail = said.map_or(String::new(), |words| {
            format!(
                ": {}",
                short(&short(&words, usize::MAX).replace(secret, "[key]"), 300)
            )
        });
        let error = crate::prompts::errors::search_http_error(&service.name, status, &detail);
        record_block(&error, &query_block_key, REST_OF_TURN);
        match status {
            // Errors related to the key, billing or the account affect all searches until the user
            // resolves them.
            401..=403 => record_block(&error, &service_backoff_key, REST_OF_TURN),
            408 | 429 | 500.. => record_block(
                &error,
                &service_backoff_key,
                wait.unwrap_or(DEFAULT_DELAY).clamp(1, 3600),
            ),
            _ => {}
        }
        end.error = Some(error);
        return (end, None);
    }
    let reply = match service.service {
        Kind::Parallel => parallel::read(&raw),
    };
    match reply {
        Err(error) => {
            record_block(
                &format!("{}: {error}", service.name),
                &query_block_key,
                REST_OF_TURN,
            );
            end.error = Some(format!("{}: {error}", service.name));
            (end, None)
        }
        Ok(reply) => {
            (end.search, end.counted) = (Some(short(&reply.id, 200)), reply.counted.clone());
            let kept = SharedResults {
                at: now_ms(),
                reply,
            };
            // If this fails, the next subagent sends the search again. Nothing else is affected.
            let _ = page_cache.keep(
                &format!("search-{key}"),
                &serde_json::to_vec(&kept).unwrap_or_default(),
            );
            (end, Some(kept))
        }
    }
}

/// The remaining limits of a subagent in this turn.
pub(crate) struct SearchContext<'a> {
    pub service: &'a SearchService,
    /// The subagent can also open pages.
    pub opens: bool,
    /// The pages of this turn, which the results join.
    pub page_cache: &'a Arc<PageCache>,
    /// The time left in the turn.
    pub left: Duration,
    /// The searches left in the turn.
    pub searches: u32,
}

/// Run a search. Also returns the record to write before the result, and whether a search was used
/// up. `may` checks the spending threshold, and is called only if a request would be sent.
pub(crate) fn run(
    context: &SearchContext,
    call: &ToolCall,
    id: &str,
    journal: &mut Journal,
    may: impl FnOnce(&Journal) -> Result<(), String>,
) -> Result<(ToolResult, Option<Record>, bool), String> {
    let service = context.service;
    let refuse = |ran: bool, error: String| {
        let content = json!({"error": error}).to_string();
        ToolResult {
            ran,
            error: Some(error),
            content,
            used: None,
        }
    };
    let refused_result =
        |ran: bool, error: String| Ok::<_, String>((refuse(ran, error), None, false));
    let question = match parse_question(&call.function.arguments, service) {
        Ok(question) => question,
        Err(error) => return refused_result(false, error),
    };
    let began = Instant::now();
    let until = began + SEARCH_TIMEOUT.min(context.left);
    let key = search_key(service, &question);
    let claim_result = {
        let (page_cache, key, name) = (
            Arc::clone(context.page_cache),
            key.clone(),
            service.name.clone(),
        );
        interrupt::run_cancellable(
            move || claim(&page_cache, &key, &name, until),
            SEARCH_TIMEOUT.min(context.left),
        )
        .and_then(|inner| inner)
    };
    let (kept, shared, used) = match claim_result {
        Err(e) => return refused_result(false, format!("nothing was sent: {e}")),
        Ok(Claim::Finished(kept)) => (kept, true, false),
        Ok(Claim::Acquired(held)) => {
            if context.searches == 0 {
                return refused_result(
                    false,
                    crate::prompts::errors::SEARCH_LIMIT_EXHAUSTED.into(),
                );
            }
            if let Err(e) = may(journal) {
                return refused_result(false, format!("nothing was sent: {e}"));
            }
            let secret = match read_key(&service.credential_file) {
                Ok(key) => key,
                Err(e) => return refused_result(false, format!("nothing was sent: {e}")),
            };
            let body = service.body(&question);
            let search_record_id = format!("{id}-search");
            let sent = Sent {
                by: service.name.clone(),
                url: service.url.clone(),
                body: body.clone(),
                price_usd: service.price_usd.clone(),
            };
            journal.append(Record::Intent {
                id: search_record_id.clone(),
                effect: Effect::Search(sent),
            })?;
            let asked = Instant::now();
            let left = until.saturating_duration_since(asked);
            let lost = |sent: bool, e: String| Ended {
                sent,
                http_status: None,
                search: None,
                counted: None,
                error: Some(e),
            };
            let (end, kept) = if is_cancelled() {
                (
                    lost(
                        false,
                        "stopped_by_owner: you stopped it before anything was sent".into(),
                    ),
                    None,
                )
            } else {
                let (page_cache, service, key) =
                    (Arc::clone(context.page_cache), service.clone(), key.clone());
                let work = move || {
                    let done = ask(&page_cache, &service, &key, &secret, &body, left);
                    drop(held);
                    done
                };
                interrupt::run_cancellable(work, left).unwrap_or_else(|e| (lost(true, e), None))
            };
            let (error, used) = (end.error.clone(), end.sent);
            let duration_ms = asked.elapsed().as_millis() as u64;
            journal.append(Record::Receipt {
                id: search_record_id,
                duration_ms,
                outcome: Outcome::Search(end),
            })?;
            match kept {
                Some(kept) => (kept, false, true),
                None => {
                    let error =
                        error.unwrap_or_else(|| crate::prompts::errors::SEARCH_NO_OUTPUT.into());
                    return Ok((refuse(true, error), None, used));
                }
            }
        }
    };
    let left = context.searches - u32::from(used);
    let number = 1 + journal
        .thread()
        .records
        .iter()
        .filter(|r| matches!(r, Record::Search { .. }))
        .count() as u64;
    let known: Vec<String> = web::known(journal.thread())
        .into_iter()
        .map(str::to_string)
        .collect();
    let formatted = format_results(&kept.reply, known, context.opens);
    let mut content = json!({
        "file": format!("s{number}.txt"),
        "by": service.name,
        "pages": formatted.pages,
        "output": formatted.shown,
        "searches_left": left,
    });
    if shared {
        content["cached_in_turn"] = json!(crate::prompts::errors::SEARCH_CACHED_IN_TURN);
    }
    if formatted.pages == 0 {
        content["output"] = json!(crate::prompts::errors::SEARCH_EMPTY_RESULTS);
    }
    if formatted.dropped > 0 {
        content["omitted_pages"] = json!(crate::prompts::errors::search_omitted_pages_notice(
            &counted(formatted.dropped, "page")
        ));
    }
    if !kept.reply.warnings.is_empty() {
        let warnings = kept
            .reply
            .warnings
            .iter()
            .take(5)
            .map(|w| short(w, 300))
            .collect::<Vec<_>>();
        content["warnings"] = json!(warnings.join("; "));
    }
    let record = Record::Search {
        id: id.to_string(),
        number,
        by: service.name.clone(),
        queries: question.queries,
        // The request contained the goal of the first subagent, not of this one.
        goal: question.goal.filter(|_| !shared),
        asked_at: kept.at,
        shared,
        pages: formatted.pages as u32,
        text: formatted.text,
        links: formatted.links,
    };
    let done = ToolResult {
        ran: true,
        error: None,
        content: content.to_string(),
        used: None,
    };
    Ok((done, Some(record), used))
}

struct FormattedResults {
    pages: usize,
    /// The number of results that were dropped because their address is unusable.
    dropped: u64,
    /// The complete text, and the part shown to the model immediately.
    text: String,
    shown: String,
    /// The addresses that this search added to the numbering of the turn.
    links: Vec<String>,
}

/// Shorten untrusted text. Invisible characters are removed, and nothing in it can imitate Skein's
/// link numbers.
fn short(text: &str, most: usize) -> String {
    let clean: String = text.chars().filter_map(page::plain).collect();
    let line = clean.split_whitespace().collect::<Vec<_>>().join(" ");
    match line.char_indices().nth(most) {
        Some((at, _)) => format!("{} …", &line[..at]),
        None => line,
    }
}

/// Format the results for the model, numbering the addresses that the subagent can open.
fn format_results(reply: &Reply, known: Vec<String>, opens: bool) -> FormattedResults {
    let mut out = FormattedResults {
        pages: 0,
        dropped: 0,
        text: String::new(),
        shown: String::new(),
        links: Vec::new(),
    };
    let mut seen: Vec<String> = Vec::new();
    for found in reply.found.iter().take(MAX_PAGES) {
        let Ok(address) = Address::parse(&found.url) else {
            out.dropped += 1;
            continue;
        };
        let address = address.as_str().to_string();
        if seen.contains(&address) {
            continue;
        }
        let number = known
            .iter()
            .chain(&out.links)
            .position(|k| *k == address)
            .map(|n| n + 1);
        let mark = if opens {
            let link_number = number.unwrap_or_else(|| {
                out.links.push(address.clone());
                known.len() + out.links.len()
            });
            format!("{}{link_number}{} ", page::MARKS[0], page::MARKS[1])
        } else {
            String::new()
        };
        let title = found
            .title
            .as_deref()
            .map(|t| short(t, 200))
            .filter(|t| !t.is_empty());
        let dated = found
            .dated
            .as_deref()
            .map(|date| crate::prompts::errors::search_result_published_date(&short(date, 20)));
        let about = [title, dated]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join(" · ");
        let about = if about.is_empty() {
            about
        } else {
            format!("\n{about}")
        };
        let head = format!("{mark}{address}{about}");
        let words: String = found.words.chars().filter_map(page::plain).collect();
        out.text += &format!("{head}\n{}\n\n", words.trim());
        let one = format!("{head}\n{}\n\n", short(&words, MAX_CHARS_PER_PAGE));
        if out.shown.chars().count() + one.chars().count() <= MAX_CHARS_SHOWN {
            out.shown += &one;
        } else {
            out.shown += &format!("{head}\n\n");
        }
        seen.push(address);
        out.pages += 1;
    }
    out.text.truncate(out.text.trim_end().len());
    out.shown.truncate(out.shown.trim_end().len());
    out
}

/// The queries that were sent, for the lead. Taken from the journal, not from the subagent's own
/// report.
pub(crate) fn sent_queries(records: &[Record]) -> Vec<String> {
    let one = |r: &Record| match r {
        Record::Search {
            by,
            queries,
            pages,
            shared,
            ..
        } => {
            let all = queries
                .iter()
                .map(|q| format!("{:?}", short(q, 200)))
                .collect::<Vec<_>>()
                .join(", ");
            let who = if *shared {
                "asked before in this turn".to_string()
            } else {
                format!("by {by}")
            };
            Some(format!(
                "{all}: {}, {who}",
                counted((*pages).into(), "page")
            ))
        }
        Record::Receipt {
            outcome: Outcome::Search(Ended { error: Some(e), .. }),
            ..
        } => Some(format!("failed: {}", short(e, 200))),
        _ => None,
    };
    records.iter().filter_map(one).collect()
}
