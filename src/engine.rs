//! The run loop: determine the next step from the journal, perform it and record the result.
//!
//! Every model call follows the same sequence: record the intent, send the request once, record the receipt.
//! Skein never repeats an action on its own, except that a request is retried if the provider reported being
//! busy. A failure either ends the run or is returned to the model as a result. The thread can always be
//! continued.

use crate::changes;
use crate::claude_code;
use crate::config::{validate_no_duplicate_json_keys, Billing, SkeinConfig, ViewConfig};
use crate::context::{Context, WARN};
use crate::credential::read_key;
use crate::durability::{sha256_hex, trigger_sigkill};
use crate::exec::{plain_path, End, PrivateFolder, View};
use crate::follow::{attend, Live};
use crate::http_client::{
    dispatch, Api, ModelReply, ReplyStatus, ToolCall, ToolCallFunction, NO_ANSWER,
};
use crate::interrupt::{self, is_cancelled, send_cancellable};
use crate::journal::{
    self, Effect, Journal, ModelRequest, Next, Outcome, Record, Speaker, ToolResult, Watch, Why,
};
use crate::money::{BillingOutcome, PicoUsd};
use crate::notes;
use crate::picture::Picture;
use crate::plan;
use crate::search;
use crate::spend::Spend;
use crate::subagents;
use crate::terms::Terms;
use crate::web::{self, PageCache};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::cell::OnceCell;
use std::fs::File;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Crash-injection points for tests, one between each pair of consecutive steps.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CrashStep {
    None,
    AfterIntentBeforeDispatch,
    AfterDispatchBeforeReceipt,
    AfterReceipt,
    AfterToolIntentBeforeExec,
    AfterToolExecBeforeReceipt,
}

impl CrashStep {
    pub fn parse(s: &str) -> Result<Self, String> {
        match s {
            "none" => Ok(Self::None),
            "after_intent_before_dispatch" => Ok(Self::AfterIntentBeforeDispatch),
            "after_dispatch_before_receipt" => Ok(Self::AfterDispatchBeforeReceipt),
            "after_receipt" => Ok(Self::AfterReceipt),
            "after_tool_intent_before_exec" => Ok(Self::AfterToolIntentBeforeExec),
            "after_tool_exec_before_receipt" => Ok(Self::AfterToolExecBeforeReceipt),
            other => Err(format!("unknown crash step: {other}")),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RunOutcome {
    pub op_id: String,
    pub assistant_text: String,
    pub http_status: u16,
    pub response_provider: Option<String>,
    pub response_model: Option<String>,
    pub prompt_tokens: Option<u64>,
    pub cached_tokens: Option<u64>,
    pub completion_tokens: Option<u64>,
    pub reasoning_tokens: Option<u64>,
    pub billing: BillingOutcome,
    pub wire_request_bytes: usize,
    pub wire_request_sha256: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub requests_executed: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub total_billing_settled_picos: Option<PicoUsd>,
}

/// Points at which tests can trigger a cancellation deterministically.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CancelBoundary {
    None,
    BeforeFirstRequest,
    BeforeToolExec,
    AfterToolBeforeFinalRequest,
}

impl CancelBoundary {
    pub fn parse(s: &str) -> Result<Self, String> {
        match s {
            "none" => Ok(Self::None),
            "before_first_request" => Ok(Self::BeforeFirstRequest),
            "before_tool_exec" => Ok(Self::BeforeToolExec),
            "after_tool_before_final_request" => Ok(Self::AfterToolBeforeFinalRequest),
            other => Err(format!("unknown cancel boundary: {other}")),
        }
    }
}

pub fn counted(n: u64, one: &str) -> String {
    format!("{n} {one}{}", if n == 1 { "" } else { "s" })
}

fn check_wall_remaining(start: Instant, max_wall: Duration) -> Result<Duration, String> {
    let elapsed = start.elapsed();
    if elapsed >= max_wall {
        return Err(format!(
            "wall_time_exceeded: the role allows {} for one turn (max_wall_seconds in its file)",
            counted(max_wall.as_secs(), "second")
        ));
    }
    Ok(max_wall - elapsed)
}

fn check_cancel(current: CancelBoundary, hook: CancelBoundary, stage: &str) -> Result<(), String> {
    if is_cancelled() || hook == current {
        return Err(format!("cancelled_at_safe_boundary:{stage}"));
    }
    Ok(())
}

/// Why a run ended without an answer.
struct Ended {
    why: Why,
    error: String,
}

impl From<String> for Ended {
    fn from(error: String) -> Self {
        Self {
            why: Why::Failed,
            error,
        }
    }
}

impl From<&str> for Ended {
    fn from(error: &str) -> Self {
        error.to_string().into()
    }
}

fn limit(error: String) -> Ended {
    Ended {
        why: Why::Limit,
        error,
    }
}

fn stopped(error: String) -> Ended {
    Ended {
        why: Why::Stopped,
        error,
    }
}

struct Step {
    reply: ModelReply,
    request_bytes: usize,
    request_sha256: String,
}

/// Record the next message that arrived during the turn. `done` includes messages queued for after the turn.
/// Duplicates are detected here, because only the process that holds the lock sees all messages.
fn record_next_message(j: &mut Journal, beside: Option<&Path>, done: bool) -> Result<bool, String> {
    let Some(dir) = beside else { return Ok(false) };
    let n = loop {
        let Some(n) = notes::take(dir, done, j.thread())? else {
            return Ok(false);
        };
        let words = (n.text.as_str(), n.piped.as_deref(), n.pictures.as_slice());
        if !n.after.is_some_and(|a| j.thread().has_said(a, words)) {
            break n;
        }
        notes::forget(dir, &n.id);
    };
    let offers = web::new_user_addresses(j.thread(), n.by, &n.text, &[]);
    j.append(Record::Say {
        text: n.text,
        by: n.by,
        piped: n.piped,
        pictures: n.pictures,
        note: Some(n.id.clone()),
        offers,
        with: Vec::new(),
        after: n.after,
    })?;
    notes::forget(dir, &n.id);
    Ok(true)
}

/// The maximum time reserved for the answer.
const MAX_ANSWER_TIME: Duration = Duration::from_secs(180);

/// The parameters of a model call, apart from its content.
struct Call<'a> {
    cfg: &'a SkeinConfig,
    api_key: Option<&'a str>,
    tools: &'a [Value],
    crash_step: CrashStep,
    /// Receives the text as it is streamed, for stored threads.
    live: Option<&'a Arc<File>>,
    /// Whether a stop request takes effect without waiting for the response.
    prompt_stop: bool,
    /// The number of consecutive busy responses, or `None` if retries are not allowed, and the deadline of
    /// the turn.
    busy: Option<usize>,
    over: Option<Instant>,
    /// Whether this is the last request of the turn, in which the model is told to answer.
    last: bool,
    /// Whether the model was already told to answer but requested a command instead.
    ignored_instruction: bool,
}

/// Delays in seconds before each retry of a busy provider, unless it specifies one.
const RETRY_DELAYS: [u64; 3] = [2, 5, 15];
/// If a provider requests a longer delay than this, in seconds, the turn ends.
const MAX_RETRY_DELAY: u64 = 60;
/// The time in seconds that must remain after the delay, or the route's timeout if that is shorter.
const MIN_TIME_AFTER_DELAY: u64 = 30;

fn wait_before_retry(seconds: u64) -> Result<(), Ended> {
    let until = Instant::now() + Duration::from_secs(seconds);
    loop {
        if is_cancelled() {
            return Err(stopped(
                "stopped_by_owner: you stopped it before the retry".to_string(),
            ));
        }
        let left = until.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Ok(());
        }
        interrupt::sleep(left)?;
    }
}

/// Perform one model call, from intent to receipt. All inference requests are sent from here.
fn call_model(
    call: &Call,
    id: &str,
    j: &mut Journal,
    timeout: Duration,
    claude: &mut Option<claude_code::Session>,
) -> Result<Step, String> {
    let Call {
        cfg,
        api_key,
        tools,
        crash_step,
        live,
        prompt_stop,
        busy,
        over,
        last,
        ignored_instruction,
    } = *call;
    let api = Api::of(&cfg.route);
    let mut params = api.params(&cfg.route, tools);
    if cfg.subagent && api == Api::ClaudeCode {
        // Subagents are short-lived, and the one-hour cache uses more of the subscription's allowance.
        params["cache"] = json!("5m");
    }
    if last {
        params[journal::LAST] = json!(journal::ANSWER_NOW);
    }
    // Only on the second attempt, because it is expensive: some providers then omit the tool definitions, which
    // invalidates the prompt cache. DeepSeek's template also drops the model's earlier reasoning.
    if ignored_instruction && api == Api::Chat {
        params["tool_choice"] = json!("none");
    }
    let records = &j.thread().records;
    let body = journal::request(
        api,
        &cfg.route.base_url,
        cfg.system_prompt.as_deref(),
        &params,
        records,
    )?;
    let request_sha256 = sha256_hex(&body);
    let mut results = if api == Api::ClaudeCode {
        journal::last_results(records)
    } else {
        Vec::new()
    };
    if let Some((_, result)) = results.first_mut().filter(|_| last) {
        // Claude Code is in the middle of a turn and accepts only tool results.
        *result = with_note(result);
    }
    let request = ModelRequest {
        api,
        base_url: cfg.route.base_url.clone(),
        billing: Some(cfg.route.billing),
        system: cfg.system_prompt.clone(),
        params,
        request_sha256: request_sha256.clone(),
        price: cfg.route.price.clone(),
        reserved: PicoUsd::ZERO,
    };
    j.append(Record::Intent {
        id: id.to_string(),
        effect: Effect::Model(request),
    })?;
    if crash_step == CrashStep::AfterIntentBeforeDispatch {
        trigger_sigkill();
    }

    let started = Instant::now();
    let receipt = |reply: &ModelReply| Record::Receipt {
        id: id.to_string(),
        duration_ms: started.elapsed().as_millis() as u64,
        outcome: Outcome::Model(Box::new(reply.clone())),
    };

    // A higher cost for a single request is assumed to be an error in the response, so the cost is recorded
    // as unknown.
    let sane = PicoUsd::parse_decimal_str("1000.00", false).ok();
    let request_bytes = body.len();
    let mut text = Live::begin(live, id, api_key, api);
    let session = j.thread().id();
    let mut reply = if let Some(program) = &cfg.route.claude_code {
        claude_code::step(claude, program, &body, &results, timeout, &mut text)
    } else if prompt_stop {
        send_cancellable(cfg, api_key, session, body, sane, timeout, text)
    } else {
        dispatch(
            &cfg.route,
            api_key,
            session,
            &body,
            sane,
            timeout,
            &mut |l| text.process_line(l),
        )
    };
    if crash_step == CrashStep::AfterDispatchBeforeReceipt {
        trigger_sigkill();
    }

    // An incomplete response from a model whose earlier responses were all free of charge is also counted as
    // free.
    let bare = reply.status == ReplyStatus::Refused || reply.raw.is_empty();
    if let BillingOutcome::Unknown {
        reason,
        reported_cost_picos: None,
    } = &reply.billing
    {
        if (bare || reason == NO_ANSWER)
            && cfg.route.billing == Billing::Local
            && Spend::local_is_free(j.thread())
        {
            reply.billing = BillingOutcome::VerifiedZero {
                reason: format!("local_route: {reason}"),
            };
        }
    }

    if reply.is_2xx() || reply.status == ReplyStatus::Completed {
        if let Some(want) = &cfg.route.expected_response_provider {
            let got = reply.response_provider.as_deref();
            if !got.is_some_and(|g| g.eq_ignore_ascii_case(want)) {
                reply.status = ReplyStatus::Failed;
                reply.error = Some(format!(
                    "provider_escape: the response came from {}, but the route accepts only {want}",
                    got.unwrap_or("an unnamed provider")
                ));
            }
        }
        let want = cfg
            .route
            .expected_response_model
            .as_ref()
            .unwrap_or(&cfg.route.model);
        if reply.status == ReplyStatus::Completed
            && !reply
                .response_model
                .as_deref()
                .is_some_and(|m| cfg.route.is_model(m))
        {
            reply.status = ReplyStatus::Failed;
            reply.error = Some(format!(
                "model_mismatch: the response came from {}, but the route specifies {want}",
                reply
                    .response_model
                    .as_deref()
                    .unwrap_or("an unnamed model")
            ));
        }
        if tools.is_empty() && !reply.tool_calls.is_empty() && reply.error.is_none() {
            reply.status = ReplyStatus::Failed;
            reply.error = Some("the model requested a tool that is not available".to_string());
        }
    }

    if reply.status == ReplyStatus::Completed
        && reply.tool_calls.is_empty()
        && is_untranslated_call(&reply.text)
    {
        reply.status = ReplyStatus::Failed;
        reply.error = Some(
            "the model wrote a command as text instead of requesting it, so it was not run".into(),
        );
    }

    if let Some(asked) = reply.again_in.take() {
        // Retry only if the failed attempt was free of charge. Otherwise the user decides.
        let free = cfg.route.billing == Billing::Local
            || matches!(reply.billing, BillingOutcome::VerifiedZero { .. });
        let pause = busy
            .and_then(|n| RETRY_DELAYS.get(n))
            .map(|p| if asked > 0 { asked } else { *p });
        let left = over.map_or(Duration::MAX, |o| {
            o.saturating_duration_since(Instant::now())
        });
        let fits = |p: u64| {
            Duration::from_secs(p + MIN_TIME_AFTER_DELAY.min(cfg.route.timeout_seconds)) <= left
        };
        reply.again_in = pause.filter(|p| free && *p <= MAX_RETRY_DELAY && fits(*p));
        if asked > MAX_RETRY_DELAY {
            let said = reply
                .error
                .take()
                .filter(|e| !e.is_empty())
                .map_or(String::new(), |e| format!("{e}; "));
            reply.error = Some(format!(
                "{said}the provider requested a retry after {}",
                counted(asked, "second")
            ));
        }
    }

    let mut errors: Vec<String> = reply.error.iter().cloned().collect();
    if let Some(http) = reply
        .http_status
        .filter(|_| reply.status == ReplyStatus::Refused)
    {
        errors = vec![format!("upstream HTTP {http}: {}", errors.join("; "))];
    }
    let kept = j.append(receipt(&reply));
    Live::end(live);
    if let Err(e) = kept {
        // Without a durable receipt, the outcome is unknown.
        errors.push(format!("failed to persist receipt: {e}"));
        return Err(errors.join("; "));
    }
    if crash_step == CrashStep::AfterReceipt {
        trigger_sigkill();
    }
    if errors.is_empty() || reply.again_in.is_some() {
        Ok(Step {
            reply,
            request_bytes,
            request_sha256,
        })
    } else {
        Err(errors.join("; "))
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ExecArgs {
    command: String,
}

/// Run one shell command in the view. A failing command is an ordinary result, not an error. Also returns a
/// notice if its changes need the user's attention.
fn run_exec(view: &View, call: &ToolCall, wall: Duration) -> (ToolResult, Option<String>) {
    let refuse = |ran: bool, error: String| {
        (
            ToolResult {
                ran,
                content: json!({"error": error}).to_string(),
                error: Some(error),
                used: None,
            },
            None,
        )
    };
    let args = match validate_no_duplicate_json_keys(&call.function.arguments)
        .and_then(|()| serde_json::from_str(&call.function.arguments).map_err(|e| e.to_string()))
    {
        Ok(ExecArgs { command }) => command,
        Err(e) => {
            return refuse(
                false,
                format!("invalid_tool_arguments: expected {{\"command\":\"...\"}}: {e}"),
            )
        }
    };
    if is_cancelled() {
        let (mut result, notice) = refuse(false, "you stopped it before this ran".to_string());
        result.error = result.error.map(|e| format!("stopped_by_owner: {e}"));
        return (result, notice);
    }
    let done = match view.run(&args, wall, is_cancelled) {
        Ok(done) => done,
        Err(e) => return refuse(true, format!("exec_failed: {e}")),
    };
    let mut content = json!({"output": done.output.text()});
    if done.output.omitted() > 0 {
        content["omitted_bytes"] = json!(done.output.omitted());
    }
    let error = match done.end {
        End::Exited(code) => {
            content["exit_code"] = json!(code);
            None
        }
        End::Signalled(signal) => Some(format!("killed_by_signal: ended by signal {signal}")),
        End::TimedOut => Some("timed_out: stopped at its time limit".to_string()),
        End::Cancelled => Some("stopped_by_owner: you stopped it".to_string()),
    };
    let error = match (error, done.left) {
        (e, None) => e,
        (e, Some(left)) => Some(format!(
            "{}still_running: {left}",
            e.map_or(String::new(), |e| format!("{e}; "))
        )),
    };
    if let Some(e) = &error {
        content["error"] = json!(e);
    }
    let moved = done
        .kept
        .map(|at| format!("a command moved protected files away. They are in {at}"));
    (
        ToolResult {
            ran: true,
            error,
            content: content.to_string(),
            used: done.used,
        },
        moved,
    )
}

fn renewal_id(op_id: &str, n: u32) -> String {
    if n > 1 {
        format!("{op_id}-renewal{n}")
    } else {
        format!("{op_id}-renewal")
    }
}

/// Renew an expired sign-in token. Like every other action, this is recorded.
fn renew_sign_in(
    cfg: &SkeinConfig,
    file: &str,
    id: String,
    j: &mut Journal,
    needed_for: Duration,
) -> Result<String, String> {
    let url = plan::token_url(&cfg.route.base_url)?;
    j.append(Record::Intent {
        id: id.clone(),
        effect: Effect::Renewal { url: url.clone() },
    })?;
    let began = Instant::now();
    let done = plan::renew(file, &url, needed_for);
    j.append(Record::Receipt {
        id,
        duration_ms: began.elapsed().as_millis() as u64,
        outcome: Outcome::Renewal {
            sent: done.sent,
            error: done.token.as_ref().err().cloned(),
        },
    })?;
    done.token
}

/// How the user continues a thread.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Go<'a> {
    Say(&'a str),
    /// Continue from the last record and repeat a request that has no response. Only the user can decide
    /// this.
    Resend,
}

/// Optional parameters of a run.
#[derive(Default)]
pub struct Extras<'a> {
    /// The directory for anchors, which are used to detect copies of a thread. Required for stored threads.
    pub anchors: Option<&'a Path>,
    pub role: Option<&'a str>,
    /// The user accepts earlier costs that can't be estimated, for this run only.
    pub accept_unknown_cost: bool,
    pub watch: Option<Watch>,
    /// The new terms of the thread, and its terms at the time they were determined.
    pub terms: Option<(Terms, Option<Terms>)>,
    /// The author of the message in `Go::Say`, and its piped input.
    pub by: Option<Speaker>,
    pub piped: Option<String>,
    pub pictures: Vec<Picture>,
    /// The number of records when the request was made, used to detect duplicates.
    pub after: Option<u64>,
    /// Subagents requested by the user together with `Go::Say`. They run before the model is asked, so the
    /// model can't skip them.
    pub with: Vec<String>,
    /// For web subagents: the addresses from the user's messages in the lead's thread.
    pub offers: Vec<String>,
    /// Allow other processes to follow and stop this run, and don't wait for a response after a stop. The
    /// lock is stored here, so that it is held across turns.
    pub live: Option<&'a OnceCell<Arc<File>>>,
}

/// Run a thread until it needs the user. If a turn was started, its end is recorded.
pub fn execute(
    cfg: &SkeinConfig,
    op_id: &str,
    go: Go,
    thread_dir: Option<&Path>,
    crash_step: CrashStep,
    cancel_at: CancelBoundary,
    extras: Extras,
) -> Result<RunOutcome, String> {
    let start = Instant::now();
    // Failures before the thread is opened leave nothing behind.
    if !cfg.authority.allow_dispatch {
        return Err(
            "authority_revoked: cfg.authority.allow_dispatch=false blocks dispatch".to_string(),
        );
    }
    cfg.validate()?;
    let place = match (thread_dir, extras.anchors) {
        (Some(dir), Some(anchors)) => Some((dir, anchors)),
        (Some(_), None) => return Err("a stored thread requires an anchor directory".to_string()),
        (None, _) => None,
    };
    // Web subagents use a directory with their downloaded pages instead of the user's files. Variables are
    // dropped in reverse order of declaration, so this one must be declared here.
    let mut page_cache = None;
    let mut folder = None;
    if cfg.pages.is_some() {
        let dir = thread_dir.ok_or("web access requires a stored thread")?;
        let (all, own) = (
            Arc::new(PageCache::open(subagents::lead(dir).unwrap_or(dir))?),
            PrivateFolder::new()?,
        );
        all.register(&own)?;
        (page_cache, folder) = (Some(all), Some(own));
    }
    let pages = cfg.pages.as_ref().zip(folder.as_ref()).map(|(v, f)| {
        Ok::<_, String>(ViewConfig {
            read: vec![plain_path(&f.0)?],
            write: Vec::new(),
            resolved: true,
            pages: true,
            ..v.clone()
        })
    });
    let pages = pages.transpose()?;
    let own_view = pages.as_ref().or(cfg.view.as_ref());
    let view = own_view
        .map(|v| View::open(v, cfg.route.credential_file.as_deref()))
        .transpose()?;
    let limits = cfg.limits.clone().unwrap_or_default();
    let mut tools: Vec<Value> = match (&view, &folder) {
        (None, _) => Vec::new(),
        (Some(v), None) => vec![v.tool_schema(limits.max_requests)],
        (Some(v), Some(_)) => {
            let what = match (cfg.web, &cfg.search) {
                (_, None) => "the pages you opened, each a file N.txt",
                (true, _) => "what you found, each page you opened a file N.txt and each search a file sN.txt",
                (false, _) => "what you found, each search a file sN.txt",
            };
            vec![v.pages_schema(limits.max_requests, what)]
        }
    };
    if folder.is_some() {
        tools.extend(cfg.search.as_ref().map(|s| search::tool_schema(s, cfg.web)));
        tools.extend(cfg.web.then(web::tool_schema));
    }
    tools.extend(subagents::tool_schema(cfg).filter(|_| place.is_some()));
    let with_tools = !tools.is_empty();
    let (max_requests, max_wall) = if with_tools {
        (
            limits.max_requests,
            Duration::from_secs(limits.max_wall_seconds),
        )
    } else {
        let wall = cfg.limits.as_ref().map_or(u64::MAX, |l| l.max_wall_seconds);
        (1, Duration::from_secs(cfg.route.timeout_seconds.min(wall)))
    };
    let model_id = |n: u32| {
        if with_tools || n > 1 {
            format!("{op_id}-r{n}")
        } else {
            op_id.to_string()
        }
    };
    check_cancel(
        CancelBoundary::BeforeFirstRequest,
        cancel_at,
        "before_first_request",
    )?;
    // A sign-in token has to remain valid for one request, not for the whole turn, which can exceed its
    // lifetime.
    let one_request = Duration::from_secs(cfg.route.timeout_seconds).min(max_wall);
    let sign_in = cfg
        .route
        .credential_file
        .as_deref()
        .filter(|_| cfg.route.billing == Billing::Subscription);
    let mut api_key = match (cfg.route.credential_file.as_deref(), sign_in) {
        (None, _) => None,
        (_, Some(file)) => plan::read_token(file, one_request)?,
        (Some(file), None) => Some(read_key(file)?),
    };

    let Extras {
        watch,
        terms,
        by,
        piped,
        pictures,
        after,
        live,
        accept_unknown_cost,
        with,
        offers,
        ..
    } = extras;
    // This lock identifies the worker to processes that follow or stop it. It is declared before the journal,
    // so that it is released after it.
    let attended = live.is_some();
    let live = match (live, place) {
        (Some(kept), Some((dir, _))) => {
            if kept.get().is_none() {
                let _ = kept.set(attend(dir)?);
            }
            kept.get()
        }
        _ => None,
    };
    let mut j = match place {
        None => Journal::in_memory()?,
        Some((dir, anchors)) => {
            let mut j = match go {
                Go::Say(_) => Journal::open_for(dir, extras.role)?,
                Go::Resend => Journal::open_existing(dir, extras.role)?,
            };
            j.anchor(anchors)?;
            j
        }
    };
    // The thread is locked now. Check that the assumptions made before are still true.
    if let Some(after) = after {
        let words = if let Go::Say(text) = go {
            Some((text, piped.as_deref(), pictures.as_slice()))
        } else {
            None
        };
        if j.thread().has_taken(after, words)? {
            return Err(ALREADY_ACCEPTED.to_string());
        }
    }
    if let Some((_, seen)) = &terms {
        if j.thread().terms() != seen.as_ref() {
            return Err("the thread was changed by another process; try again".to_string());
        }
    }
    if let Some(watch) = watch {
        j.watch(watch);
    }
    // A run that reached a sign-in renewal has already recorded its message.
    if j.thread().has_effect(&model_id(1)) || j.thread().has_effect(&renewal_id(op_id, 1)) {
        return Err(format!("duplicate op_id rejected: {op_id}"));
    }
    let beside = thread_dir.filter(|_| attended);
    changes::recover(&mut j)?;
    if let Some(folder) = &folder {
        j.thread()
            .records
            .iter()
            .try_for_each(|r| web::write_page(&folder.0, r))?;
    }
    let new_terms = terms.map(|t| t.0).filter(|t| j.thread().terms() != Some(t));
    match go {
        Go::Say(text) => {
            if let Some(t) = new_terms {
                j.append(Record::Terms(t))?;
            }
            // Record earlier unread messages first, in their original order.
            while record_next_message(&mut j, beside, false)? {}
            // These can include the current message, if a previous worker was killed before reading it.
            let words = (text, piped.as_deref(), pictures.as_slice());
            if !with.is_empty() || !after.is_some_and(|a| j.thread().has_said(a, words)) {
                let by = by.or(Some(Speaker::Owner));
                let offers = web::new_user_addresses(j.thread(), by, text, &offers);
                j.append(Record::Say {
                    text: text.to_string(),
                    by,
                    piped,
                    pictures,
                    note: None,
                    with,
                    offers,
                    after,
                })?
            }
        }
        Go::Resend => {
            let done = j.thread().next() == Next::Wait;
            let next = beside
                .filter(|_| done)
                .map(|dir| notes::waiting(dir, Some(j.thread())));
            if done && next.is_none_or(|n| n.is_empty()) {
                return Err(NOTHING.to_string());
            }
            if let Some(t) = new_terms {
                j.append(Record::Terms(t))?;
            }
            // The turn is done. A message that arrived in the meantime starts the next one.
            if done && !record_next_message(&mut j, beside, true)? {
                return Err(NOTHING.to_string());
            }
        }
    }
    // The Claude Code process, which exists only during this turn.
    let mut claude = None;
    let mut run = || -> Result<RunOutcome, Ended> {
        let mut requests: u32 = 0;
        let mut renewals: u32 = 0;
        // The number of consecutive busy responses.
        let mut busy = 0;
        let mut tool_calls: u32 = 0;
        let mut of_subagents: u32 = 0;
        // Searches made by this thread and its subagents.
        let mut searches: u32 = 0;
        let mut before = None;
        let mut settled = Some(PicoUsd::ZERO);
        let mut last: Option<Step> = None;
        // Time reserved for the answer. Commands and subagents must end before that.
        let reserve = (max_wall / 5).min(MAX_ANSWER_TIME);
        let mut answer_now = false;
        // Whether the model requested a command after being told to answer. One request is reserved for
        // repeating the instruction.
        let mut ignored_instruction = false;
        let spare = u32::from(max_requests > 2);
        let send = thread_dir
            .filter(|_| with_tools)
            .map_or_else(Vec::new, |d| {
                subagents::requested_by_user(&j.thread().records, d)
            });
        let mut by_user = (!send.is_empty()).then(|| ToolCall {
            id: "by-user".to_string(),
            kind: "function".to_string(),
            function: ToolCallFunction {
                name: subagents::NAME.into(),
                arguments: json!({"subagents": send}).to_string(),
            },
        });
        loop {
            let is_by_user = by_user.is_some();
            match by_user
                .take()
                .map_or_else(|| j.thread().next(), |call| Next::RunTools(vec![call]))
            {
                Next::Wait => {
                    let step = last.ok_or(NOTHING)?;
                    let r = step.reply;
                    return Ok(RunOutcome {
                        op_id: op_id.to_string(),
                        assistant_text: r.text,
                        http_status: r.http_status.unwrap_or(0),
                        response_provider: r.response_provider,
                        response_model: r.response_model,
                        prompt_tokens: r.prompt_tokens,
                        cached_tokens: r.cached_tokens,
                        completion_tokens: r.completion_tokens,
                        reasoning_tokens: r.reasoning_tokens,
                        billing: r.billing,
                        wire_request_bytes: step.request_bytes,
                        wire_request_sha256: step.request_sha256,
                        requests_executed: with_tools.then_some(requests),
                        total_billing_settled_picos: settled.filter(|_| with_tools),
                    });
                }
                Next::CallModel => {
                    // An attended run can be stopped before anything was sent.
                    if tool_calls > 0 || attended {
                        check_cancel(
                            CancelBoundary::AfterToolBeforeFinalRequest,
                            cancel_at,
                            "after_tool_before_final_request",
                        )
                        .map_err(stopped)?;
                    }
                    if cfg.spends_money() {
                        thread_dir
                            .map_or_else(
                                || Spend::of(j.thread()),
                                |dir| Spend::of_all(j.thread(), dir),
                            )?
                            .may_send_request(
                                &cfg.stop.clone().unwrap_or_default(),
                                accept_unknown_cost,
                            )
                            .map_err(limit)?;
                    }
                    // Without tools, the only possible result is an answer, so retries don't count.
                    if requests >= max_requests && (with_tools || busy == 0) {
                        return Err(limit(format!(
                            "request_limit_exceeded: the role allows {} for one turn (max_requests in its file)",
                            counted(max_requests.into(), "request")
                        )));
                    }
                    check_wall_remaining(start, max_wall).map_err(limit)?;
                    while record_next_message(&mut j, beside, false)? {
                        // There is more new content than the tool results it is waiting for, so the whole
                        // conversation has to be sent again.
                        claude = None;
                    }
                    if let Some(kept) = output_to_omit(cfg, &j) {
                        j.append(Record::Shortened { kept: Some(kept) })?;
                        claude = None;
                    }
                    if let Some(file) = sign_in {
                        let needed =
                            one_request.min(check_wall_remaining(start, max_wall).map_err(limit)?);
                        api_key = plan::read_token(file, needed)?;
                        if api_key.is_none() {
                            renewals += 1;
                            api_key = Some(renew_sign_in(
                                cfg,
                                file,
                                renewal_id(op_id, renewals),
                                &mut j,
                                needed,
                            )?);
                        }
                    }
                    let left = check_wall_remaining(start, max_wall).map_err(limit)?;
                    let timeout = Duration::from_secs(cfg.route.timeout_seconds).min(left);
                    requests += 1;
                    answer_now =
                        with_tools && (requests + spare >= max_requests || left <= reserve);
                    let id = model_id(requests);
                    let call = Call {
                        cfg,
                        api_key: api_key.as_deref(),
                        tools: &tools,
                        crash_step,
                        live,
                        prompt_stop: attended,
                        busy: (!with_tools || requests < max_requests).then_some(busy),
                        over: start.checked_add(max_wall),
                        last: answer_now,
                        ignored_instruction,
                    };
                    let step =
                        call_model(&call, &id, &mut j, timeout, &mut claude).map_err(|error| {
                            Ended {
                                why: if attended && is_cancelled() {
                                    Why::Stopped
                                } else {
                                    Why::Failed
                                },
                                error,
                            }
                        })?;
                    settled = match (settled, &step.reply.billing) {
                        (Some(sum), BillingOutcome::Settled { cost_picos }) => {
                            Some(sum.checked_add(*cost_picos)?)
                        }
                        (sum, BillingOutcome::VerifiedZero { .. }) => sum,
                        _ => None,
                    };
                    if let Some(seconds) = step.reply.again_in {
                        busy += 1;
                        wait_before_retry(seconds)?;
                        continue;
                    }
                    busy = 0;
                    last = Some(step);
                }
                Next::RunTools(calls) => {
                    for call in calls {
                        check_cancel(
                            CancelBoundary::BeforeToolExec,
                            cancel_at,
                            "before_tool_exec",
                        )
                        .map_err(stopped)?;
                        let left = check_wall_remaining(start, max_wall).map_err(limit)?;
                        let wall = left.saturating_sub(reserve);
                        tool_calls += 1;
                        let id = format!("{op_id}-t{tool_calls}");
                        j.append(Record::Intent {
                            id: id.clone(),
                            effect: Effect::Tool(call.clone()),
                        })?;
                        if crash_step == CrashStep::AfterToolIntentBeforeExec {
                            trigger_sigkill();
                        }
                        // The run time of the command only, without waiting for other threads or copying
                        // files for undo.
                        let mut took = Duration::ZERO;
                        let refuse = |error: String| {
                            let content = json!({"error": error}).to_string();
                            ToolResult {
                                ran: false,
                                error: Some(error),
                                content,
                                used: None,
                            }
                        };
                        let result = if answer_now {
                            refuse("not_run: this turn had come to its answer".to_string())
                        } else if wall.is_zero() {
                            refuse("not_run: the time that is left is for your answer".to_string())
                        } else if tool_calls > limits.max_tool_calls {
                            refuse(format!(
                                "tool_call_limit_exceeded: not run, the role allows {} for one turn (max_tool_calls in its file)",
                                counted(limits.max_tool_calls.into(), "command")
                            ))
                        } else if let (Some(view), "exec") = (&view, call.function.name.as_str()) {
                            let run = || {
                                let began = Instant::now();
                                let done = run_exec(view, &call, wall);
                                took = began.elapsed();
                                done
                            };
                            match changes::run_and_record(&mut before, view, &mut j, &id, wall, run)
                            {
                                Err(e) => refuse(format!("not_run: {e}")),
                                Ok((done, None)) => done,
                                Ok((done, trouble)) => ToolResult {
                                    error: done.error.or(trouble),
                                    ..done
                                },
                            }
                        } else if let (
                            Some(folder),
                            Some(page_cache),
                            Some(service),
                            search::NAME,
                        ) = (
                            &folder,
                            &page_cache,
                            &cfg.search,
                            call.function.name.as_str(),
                        ) {
                            let began = Instant::now();
                            let context = search::SearchContext {
                                service,
                                opens: cfg.web,
                                page_cache,
                                left: wall,
                                searches: limits.max_searches.saturating_sub(searches),
                            };
                            // Searches cost money regardless of how the model is billed.
                            let may = |j: &Journal| {
                                let all = thread_dir.map_or_else(
                                    || Spend::of(j.thread()),
                                    |d| Spend::of_all(j.thread(), d),
                                )?;
                                all.may_send_request(
                                    &cfg.stop.clone().unwrap_or_default(),
                                    accept_unknown_cost,
                                )
                            };
                            let (done, found, sent) =
                                search::run(&context, &call, &id, &mut j, may)?;
                            took = began.elapsed();
                            searches += u32::from(sent);
                            if let Some(found) = found {
                                web::write_page(&folder.0, &found)?;
                                j.append(found)?;
                            }
                            done
                        } else if let (Some(folder), Some(page_cache), true, web::NAME) =
                            (&folder, &page_cache, cfg.web, call.function.name.as_str())
                        {
                            let began = Instant::now();
                            let (done, page) = web::open(j.thread(), page_cache, &call, &id, wall);
                            took = began.elapsed();
                            if let Some(page) = page {
                                web::write_page(&folder.0, &page)?;
                                j.append(page)?;
                            }
                            done
                        } else if let (Some(dir), subagents::NAME, false) = (
                            thread_dir,
                            call.function.name.as_str(),
                            cfg.subagents.is_empty() && !is_by_user,
                        ) {
                            let lead = subagents::Lead {
                                cfg,
                                thread: j.thread(),
                                dir,
                                requests: limits.max_subagent_requests.saturating_sub(of_subagents),
                                searches: limits.max_searches.saturating_sub(searches),
                                left: wall,
                                accept_unknown_cost,
                                by_user: is_by_user,
                            };
                            match lead.prepare(&call.function.arguments) {
                                Err(e) => refuse(format!("not_sent: {e}")),
                                Ok(jobs) => {
                                    if page_cache.is_none()
                                        && jobs.iter().any(|e| e.web || e.search)
                                    {
                                        // Kept until the end of the turn, so that later subagents can reuse the
                                        // pages.
                                        page_cache = Some(Arc::new(PageCache::open(dir)?));
                                    }
                                    let mut run = || {
                                        let began = Instant::now();
                                        let (done, requests, sent) = subagents::send(&jobs);
                                        took = began.elapsed();
                                        of_subagents += requests;
                                        searches += sent;
                                        (done, None)
                                    };
                                    // Changes made by a subagent are recorded here as well, like those of a
                                    // command.
                                    let done = match view
                                        .as_ref()
                                        .filter(|_| jobs.iter().any(|e| e.changes))
                                    {
                                        Some(view) => changes::run_and_record(
                                            &mut before,
                                            view,
                                            &mut j,
                                            &id,
                                            wall,
                                            run,
                                        ),
                                        None => Ok(run()),
                                    };
                                    match done {
                                        Err(e) => refuse(format!("not_run: {e}")),
                                        Ok((done, trouble)) => ToolResult {
                                            error: done.error.or(trouble),
                                            ..done
                                        },
                                    }
                                }
                            }
                        } else {
                            refuse(format!(
                                "unsupported_tool_requested: there is no tool {:?}",
                                call.function.name
                            ))
                        };
                        let unsent = result.error.clone().filter(|_| is_by_user && !result.ran);
                        if crash_step == CrashStep::AfterToolExecBeforeReceipt {
                            trigger_sigkill();
                        }
                        j.append(Record::Receipt {
                            id,
                            duration_ms: took.as_millis() as u64,
                            outcome: Outcome::Tool(result),
                        })?;
                        if let Some(error) = unsent {
                            // The user asked for the answers of these subagents, so the model is not asked
                            // without them.
                            let why = if attended && is_cancelled() {
                                Why::Stopped
                            } else {
                                Why::Failed
                            };
                            return Err(Ended { why, error });
                        }
                    }
                    // A third request would only add cost, and an answer that arrives too late is useless.
                    let late = answer_now && max_wall.saturating_sub(start.elapsed()) < reserve / 2;
                    if (ignored_instruction || late) && requests < max_requests {
                        return Err(limit(format!(
                            "wall_time_exceeded: little is left of the {} that the role allows for one turn \
                             (max_wall_seconds in its file), and it gave no answer",
                            counted(max_wall.as_secs(), "second")
                        )));
                    }
                    ignored_instruction |= answer_now;
                }
            }
        }
    };
    let done = run();
    done.map_err(|Ended { why, error }| {
        // If the response itself contains the reason for the failure, it isn't recorded twice.
        let said = why == Why::Failed
            && matches!(
                j.thread().records.last(),
                Some(Record::Receipt {
                    outcome: Outcome::Model(_) | Outcome::Renewal { .. },
                    ..
                })
            );
        if attended && !said {
            let detail = match why {
                Why::Stopped if crate::follow::was_lead_lost() => {
                    "its lead is no longer running".to_string()
                }
                Why::Stopped => "stopped_by_owner: you stopped it".to_string(),
                _ => error.clone(),
            };
            // If this can't be written either, the thread is shown as interrupted, which is correct.
            let _ = j.append(Record::End { why, detail });
        }
        error
    })
}

/// The standard notice, appended to a tool result.
fn with_note(result: &str) -> String {
    match serde_json::from_str(result) {
        Ok(Value::Object(mut shown)) => {
            shown.insert("skein".into(), json!(journal::ANSWER_NOW));
            Value::Object(shown).to_string()
        }
        _ => result.to_string(),
    }
}

/// DeepSeek requests tools in a format of its own, which the provider has to translate. If the provider
/// doesn't, the request appears as text and would be mistaken for an answer.
fn is_untranslated_call(text: &str) -> bool {
    let last = text.trim_end().lines().last().unwrap_or("");
    text.lines().any(|l| l.starts_with("<｜DSML｜"))
        && last.contains("</｜DSML｜")
        && last.ends_with("calls>")
}

/// Whether older command output should be omitted now, and which output to keep. For the user's threads, only
/// if the route is configured for it; subagents always do it, because no user is present to free up context.
/// Done in few large steps, because each one invalidates part of the provider's cache.
fn output_to_omit(cfg: &SkeinConfig, j: &Journal) -> Option<journal::Newest> {
    let own = || {
        cfg.route
            .context_tokens
            .filter(|_| cfg.subagent)
            .map(|all| all / 100 * WARN)
    };
    let at = cfg.route.shorten_at.or_else(own)?;
    let context = Context::of(j.thread());
    if context.measured.unwrap_or(0) + context.estimated < at {
        return None;
    }
    journal::newest(&j.thread().records, at / 4)
        .filter(|k| context.outputs.saturating_sub(k.tokens) >= at / 10)
}

pub const NOTHING: &str = "nothing to retry: this thread is waiting for a question";

/// The application sent the same request twice.
pub const ALREADY_ACCEPTED: &str = "this request was already accepted and was not repeated";
