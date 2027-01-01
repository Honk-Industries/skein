//! The run loop: determine the next step from the journal, perform it and record the result.
//!
//! Every model call follows the same sequence: record the intent, send the request once, record the
//! receipt. Skein never repeats an action on its own, except that a request is retried if the
//! provider reported being busy. A failure either ends the run or is returned to the model as a
//! result. The thread can always be continued.

use crate::changes;
use crate::config::{validate_no_duplicate_json_keys, Billing};
use crate::context::WARN;
use crate::credential::read_key;
use crate::durability::{sha256_hex, trigger_sigkill, PosixLock};
use crate::follow::{attend, Live};
use crate::interrupt::{self, is_cancelled, send_cancellable};
use crate::journal::{
    self, Effect, Journal, ModelRequest, Next, Outcome, Record, Speaker, ToolResult, Watch, Why,
};
use crate::money::{BillingOutcome, PicoUsd};
use crate::notes;
use crate::picture::Picture;
use crate::provider::chatgpt_auth;
use crate::provider::claude_code;
use crate::provider::{
    dispatch, Api, ModelReply, ReplyStatus, ToolCall, ToolCallFunction, NO_ANSWER,
};
use crate::run::{RunConfig, ViewSettings};
use crate::sandbox::{plain_path, End, Finished, PrivateFolder, View};
use crate::search;
use crate::spend::Spend;
use crate::subagents;
use crate::terms::Terms;
use crate::web::{self, PageCache};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::cell::OnceCell;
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

/// What one run of the engine produced.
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
    /// True when the turn paused on a persistent `Record::Ask` waiting for the user's answer.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub needs_answer: bool,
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

/// A number followed by a noun, with a plural `s` unless the number is one.
pub fn counted(n: u64, one: &str) -> String {
    format!("{n} {one}{}", if n == 1 { "" } else { "s" })
}

/// The time that remains in the turn, or an error if the limit has been reached.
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

/// Stop if the user cancelled, or if a test asked for this boundary to fail.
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

/// One model call that produced a reply, with the request that was sent.
struct Step {
    reply: ModelReply,
    request_bytes: usize,
    request_sha256: String,
}

/// Record the next message that arrived during the turn. `done` includes messages queued for after
/// the turn. Duplicates are detected here, because only the process that holds the lock sees all
/// messages.
fn record_next_message(
    journal: &mut Journal,
    beside: Option<&Path>,
    done: bool,
) -> Result<bool, String> {
    let Some(dir) = beside else { return Ok(false) };
    let note = loop {
        let Some(note) = notes::take(dir, done, journal.thread())? else {
            return Ok(false);
        };
        let words = (
            note.text.as_str(),
            note.piped.as_deref(),
            note.pictures.as_slice(),
        );
        if !note
            .after
            .is_some_and(|after| journal.thread().has_said(after, words))
        {
            break note;
        }
        notes::forget(dir, &note.id);
    };
    if let Err(why) = keeps_its_access(journal.thread(), dir, &note) {
        // The message was already claimed, so queue it again for the user to withdraw.
        notes::recover(dir, journal.thread())?;
        return Err(why);
    }
    let offers = web::new_user_addresses(
        journal.thread(),
        note.by.unwrap_or(Speaker::Owner),
        &note.text,
        &[],
    );
    journal.append(Record::Say {
        text: note.text,
        by: note.by.unwrap_or(Speaker::Owner),
        piped: note.piped,
        pictures: note.pictures,
        note: Some(note.id.clone()),
        offers,
        with: Vec::new(),
        after: note.after,
    })?;
    notes::forget(dir, &note.id);
    Ok(true)
}

/// Refuse a queued message if the thread gained access after the message was queued. The user
/// approved the message under the earlier access. The check is made here, when the message is
/// delivered, because only the process that holds the lock sees the final order of both events.
fn keeps_its_access(
    thread: &journal::Thread,
    dir: &Path,
    note: &notes::Note,
) -> Result<(), String> {
    let Some(seen) = note.seen else {
        return Err("queued_before_increase: the queued message was not sent, because another version of Skein queued it without recording the access of this thread. Withdraw the message and send it again".to_string());
    };
    let (Some(then), Some(now)) = (thread.terms_seen(seen as usize), thread.terms()) else {
        return Ok(());
    };
    let mut then = then.access.clone();
    if subagents::lead(dir).is_some() {
        // During its lead's turn, the limits of a subagent are its share of that turn. They return
        // to their usual values afterwards, without a decision by the user.
        then.limits = now.access.limits.clone();
    }
    let gained = now.access.diff_in(&then, Some(Path::new(&now.folder)));
    if gained.is_empty() {
        return Ok(());
    }
    Err(format!(
        "queued_before_increase: the queued message was not sent, because this thread gained access after it was queued: {}. Withdraw the message and send it again",
        gained.join("; ")
    ))
}

/// The maximum time reserved for the answer.
const MAX_ANSWER_TIME: Duration = Duration::from_secs(180);
/// The maximum number of local rejections (model requests that were never sent) in one turn.
const MAX_LOCAL_REJECTIONS: u32 = 8;

/// The parameters of a model call, apart from its content.
struct Call<'a> {
    cfg: &'a RunConfig,
    api_key: Option<&'a str>,
    tools: &'a [Value],
    crash_step: CrashStep,
    /// Receives the text as it is streamed, for stored threads.
    live: Option<&'a Arc<PosixLock>>,
    /// Whether a stop request takes effect without waiting for the response.
    prompt_stop: bool,
    /// The number of consecutive busy responses, or `None` if retries are not allowed.
    busy: Option<usize>,
    /// The deadline of the turn.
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
/// The time in seconds that must remain after the delay ends, or the route's timeout if that is
/// shorter.
const MIN_TIME_AFTER_DELAY: u64 = 30;

/// The provider has already checked the HTTP status and retry headers.
fn retry_pause(
    billing: &BillingOutcome,
    busy: Option<usize>,
    asked: u64,
    left: Duration,
    timeout: u64,
) -> Option<u64> {
    if !matches!(billing, BillingOutcome::VerifiedZero { .. }) {
        return None;
    }
    let default = *RETRY_DELAYS.get(busy?)?;
    let delay = if asked == 0 { default } else { asked };
    (delay <= MAX_RETRY_DELAY
        && Duration::from_secs(delay + MIN_TIME_AFTER_DELAY.min(timeout)) <= left)
        .then_some(delay)
}

/// Sleep for the retry delay, and stop early if the user stops the thread.
fn wait_before_retry(seconds: u64) -> Result<(), Ended> {
    #[cfg(test)]
    if record_test_retry_sleep(seconds) {
        if is_cancelled() {
            return Err(stopped(
                "stopped_by_owner: you stopped it before the retry".to_string(),
            ));
        }
        return Ok(());
    }
    #[cfg(test)]
    notify_test_retry_wait_entered();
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
    journal: &mut Journal,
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
    crate::prompts::stamp_version(&mut params);
    if last {
        params[journal::LAST] = json!(journal::ANSWER_NOW);
    }
    crate::provider::prepare_params(api, &mut params, cfg.subagent, ignored_instruction);
    // Journal the instruction snapshot before any request uses it. Unchanged snapshots are reused
    // without another record or another copy in the context.
    let last_instructions = crate::instructions::latest(&journal.thread().records);
    if last_instructions != Some(cfg.instructions.as_slice())
        && (last_instructions.is_some() || !cfg.instructions.is_empty())
    {
        journal.append(Record::Instructions {
            instructions: cfg.instructions.clone(),
        })?;
    }
    let records = &journal.thread().records;
    let effective_system = crate::tools::combine_system_prompt(
        cfg.system_prompt.as_deref(),
        cfg.tool_guidance.as_deref(),
    );
    let body = journal::request(
        api,
        &cfg.route.base_url,
        effective_system.as_deref(),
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
        billing: cfg.route.billing,
        system: effective_system,
        params,
        request_sha256: request_sha256.clone(),
        price: cfg.route.price.clone(),
        reserved: PicoUsd::ZERO,
    };
    journal.append(Record::Intent {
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

    // A higher cost for a single request is assumed to be an error in the response, so the cost is
    // recorded as unknown.
    let sane = PicoUsd::parse_decimal_str("1000.00", false).ok();
    let request_bytes = body.len();
    let mut text = Live::begin(live, id, api_key, api);
    let session = journal.thread().id();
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

    // A local proxy can bill an overload response even after a free request.
    // Never use earlier costs to authorize a retry or price a busy response.
    let bare = reply.status == ReplyStatus::Refused || reply.raw.is_empty();
    if let BillingOutcome::Unknown {
        reason,
        reported_cost_picos: None,
    } = &reply.billing
    {
        if (bare || reason == NO_ANSWER)
            && cfg.route.billing == Billing::Local
            && !matches!(reply.http_status, Some(429 | 503))
            && Spend::local_is_free(journal.thread())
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
        && crate::provider::chat::is_untranslated_call(&reply.text)
    {
        reply.status = ReplyStatus::Failed;
        reply.error = Some(
            "the model wrote a command as text instead of requesting it, so it was not run".into(),
        );
    }

    if let Some(asked) = reply.again_in.take() {
        let left = over.map_or(Duration::MAX, |o| {
            o.saturating_duration_since(Instant::now())
        });
        reply.again_in = retry_pause(&reply.billing, busy, asked, left, cfg.route.timeout_seconds);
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
    let not_sent = reply.status == ReplyStatus::NotSent;
    let kept = journal.append(receipt(&reply));
    Live::end(live);
    if let Err(e) = kept {
        // Without a durable receipt, the outcome is unknown.
        errors.push(format!("failed to persist receipt: {e}"));
        return Err(errors.join("; "));
    }
    if crash_step == CrashStep::AfterReceipt {
        trigger_sigkill();
    }
    if (errors.is_empty() || reply.again_in.is_some()) && !not_sent {
        Ok(Step {
            reply,
            request_bytes,
            request_sha256,
        })
    } else if errors.is_empty() {
        Err("nothing was sent".to_string())
    } else {
        Err(errors.join("; "))
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ExecArgs {
    command: String,
}

/// Run one shell command in the view. A failing command is an ordinary result, not an error. Also
/// returns a notice if its changes need the user's attention.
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
        return refuse(
            false,
            crate::prompts::errors::EXEC_STOPPED_BEFORE_RUN.to_string(),
        );
    }
    let done = match view.run(&args, wall, is_cancelled) {
        Ok(done) => done,
        Err(e) if e.starts_with("sandbox_unavailable:") => return refuse(false, e),
        Err(e) => return refuse(true, format!("exec_failed: {e}")),
    };
    finished_result(done)
}

/// Turn the result of a command into the result the model receives.
fn finished_result(done: Finished) -> (ToolResult, Option<String>) {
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
        End::TimedOut => Some(crate::prompts::errors::EXEC_TIMED_OUT.to_string()),
        End::Cancelled => Some(crate::prompts::errors::EXEC_STOPPED.to_string()),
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

/// The identifier of the `n`th sign-in renewal of this operation.
fn renewal_id(op_id: &str, n: u32) -> String {
    if n > 1 {
        format!("{op_id}-renewal{n}")
    } else {
        format!("{op_id}-renewal")
    }
}

/// Renew an expired sign-in token. Like every other action, this is recorded.
fn renew_sign_in(
    cfg: &RunConfig,
    file: &str,
    id: String,
    journal: &mut Journal,
    needed_for: Duration,
) -> Result<String, String> {
    let url = chatgpt_auth::token_url(&cfg.route.base_url)?;
    journal.append(Record::Intent {
        id: id.clone(),
        effect: Effect::Renewal { url: url.clone() },
    })?;
    let began = Instant::now();
    let done = chatgpt_auth::renew(file, &url, needed_for);
    journal.append(Record::Receipt {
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
pub enum RunAction<'a> {
    Say(&'a str),
    /// Continue from the last record and repeat a request that has no response. Only the user can
    /// decide this.
    Resend,
}

/// Optional parameters of a run.
#[derive(Default)]
pub struct RunOptions<'a> {
    /// The directory for anchors, which are used to detect copies of a thread. Required for stored
    /// threads.
    pub anchors: Option<&'a Path>,
    pub role: Option<&'a str>,
    /// The user accepts earlier costs that cannot be estimated, for this run only.
    pub accept_unknown_cost: bool,
    pub watch: Option<Watch>,
    /// The new terms of the thread, and its terms at the time they were determined.
    pub terms: Option<(Terms, Option<Terms>)>,
    /// The author of the message in `RunAction::Say`, and its piped input.
    pub by: Option<Speaker>,
    pub piped: Option<String>,
    pub pictures: Vec<Picture>,
    /// The number of records when the request was made, used to detect duplicates.
    pub after: Option<u64>,
    /// Subagents requested by the user together with `RunAction::Say`. They run before the model is
    /// asked, so the model cannot skip them.
    pub with: Vec<String>,
    /// For web subagents: the addresses from the user's messages in the lead's thread.
    pub offers: Vec<String>,
    /// Allow other processes to follow and stop this run, and do not wait for a response after a
    /// stop. The lock is stored here, so that it is held across turns.
    pub live: Option<&'a OnceCell<Arc<PosixLock>>>,
    /// Redirect standard error to the thread's private `worker.err` once the `live` lock is
    /// acquired.
    pub capture_stderr: bool,
}

/// Run a thread until it needs the user. If a turn was started, its end is recorded.
pub fn execute(
    cfg: &RunConfig,
    op_id: &str,
    action: RunAction,
    thread_dir: Option<&Path>,
    crash_step: CrashStep,
    cancel_at: CancelBoundary,
    extras: RunOptions,
) -> Result<RunOutcome, String> {
    let start = Instant::now();
    // Failures before the thread is opened leave nothing behind.
    if !cfg.authority.allow_dispatch {
        return Err(
            "authority_revoked: cfg.authority.allow_dispatch=false blocks dispatch".to_string(),
        );
    }
    cfg.validate()?;
    let stored_thread = match (thread_dir, extras.anchors) {
        (Some(dir), Some(anchors)) => Some((dir, anchors)),
        (Some(_), None) => return Err("a stored thread requires an anchor directory".to_string()),
        (None, _) => None,
    };
    // Web subagents use a directory with their downloaded pages instead of the user's files. The
    // declaration order matters: `folder` must drop before `page_cache` (drop order is the reverse
    // of the declaration order), so the private temporary directory is removed while the shared
    // `web/` lock is still held, before `PageCache::drop` sweeps `web/`.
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
        Ok::<_, String>(ViewSettings {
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
            let scope = crate::prompts::tools::exec_online_scope(cfg.web, cfg.search.is_some());
            vec![v.pages_schema(limits.max_requests, scope)]
        }
    };
    if folder.is_some() {
        tools.extend(cfg.search.as_ref().map(|s| search::tool_schema(s, cfg.web)));
        tools.extend(cfg.web.then(|| web::tool_schema(cfg.search.is_some())));
    }
    tools.extend(subagents::tool_schema(cfg).filter(|_| stored_thread.is_some()));
    if cfg.clarify && stored_thread.is_some() && !cfg.subagent && folder.is_none() {
        tools.push(crate::clarify::tool_schema());
    }
    let mut authorized_mcp_tools: std::collections::HashMap<String, (String, String)> =
        std::collections::HashMap::new();
    let mut authorized_custom_tools: std::collections::HashMap<String, String> =
        std::collections::HashMap::new();
    if let (Some(config_dir), false, true) = (&cfg.config_dir, cfg.subagent, folder.is_none()) {
        for (fn_name, server, info, schema) in
            crate::mcp::authorized_tool_schemas(config_dir, &cfg.mcp)
        {
            authorized_mcp_tools.insert(fn_name, (server, info.name));
            tools.push(schema);
        }
        for (fn_name, _, schema) in
            crate::tools::authorized_custom_tool_schemas(config_dir, &cfg.custom_tools)
        {
            if let Some(tool_name) = crate::tools::parse_model_custom_tool_name(&fn_name) {
                authorized_custom_tools.insert(fn_name.clone(), tool_name.to_string());
                tools.push(schema);
            }
        }
    }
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
    // A sign-in token has to remain valid for one request, not for the whole turn, which can exceed
    // its lifetime.
    let one_request = Duration::from_secs(cfg.route.timeout_seconds).min(max_wall);
    let sign_in = cfg
        .route
        .credential_file
        .as_deref()
        .filter(|_| cfg.route.billing == Billing::Subscription);
    let mut api_key = match (cfg.route.credential_file.as_deref(), sign_in) {
        (None, _) => None,
        (_, Some(file)) => chatgpt_auth::read_token(file, one_request)?,
        (Some(file), None) => Some(read_key(file)?),
    };

    let RunOptions {
        watch,
        terms,
        by,
        piped,
        pictures,
        after,
        live,
        capture_stderr,
        accept_unknown_cost,
        with,
        offers,
        ..
    } = extras;
    // Acquire the `live` lock before opening the journal, and keep the owning `Arc<File>` in the
    // caller's `OnceCell` so it outlives the local `journal` (`writer.lock`). Otherwise a follower
    // or `ask_to_stop` could observe `writer.lock` held with no `live` holder and fail to stop the
    // worker.
    let attended = live.is_some();
    let live = match (live, stored_thread) {
        (Some(kept), Some((dir, _))) => {
            if kept.get().is_none() {
                let _ = kept.set(attend(dir)?);
            }
            if capture_stderr {
                let _ = crate::follow::open_worker_stderr(dir);
            }
            kept.get()
        }
        _ => None,
    };
    let mut journal = match stored_thread {
        None => Journal::in_memory()?,
        Some((dir, anchors)) => {
            let mut journal = match action {
                RunAction::Say(_) => Journal::open_for(dir, extras.role)?,
                RunAction::Resend => Journal::open_existing(dir, extras.role)?,
            };
            journal.anchor(anchors)?;
            journal
        }
    };
    // The thread is locked now. Check that the assumptions made before are still true.
    if let Some(after) = after {
        let words = if let RunAction::Say(text) = action {
            Some((text, piped.as_deref(), pictures.as_slice()))
        } else {
            None
        };
        if journal.thread().has_taken(after, words)? {
            return Err(ALREADY_ACCEPTED.to_string());
        }
    }
    if let Some((_, seen)) = &terms {
        if journal.thread().terms() != seen.as_ref() {
            return Err("the thread was changed by another process; try again".to_string());
        }
    }
    if let Some(watch) = watch {
        journal.watch(watch);
    }
    // A run that reached a sign-in renewal has already recorded its message.
    if journal.thread().has_effect(&model_id(1))
        || journal.thread().has_effect(&renewal_id(op_id, 1))
    {
        return Err(format!("duplicate op_id rejected: {op_id}"));
    }
    let beside = thread_dir.filter(|_| attended);
    changes::recover(&mut journal)?;
    if let Some(folder) = &folder {
        for record in &journal.thread().records {
            web::write_page(&folder.0, record)?;
        }
    }
    let new_terms = terms
        .map(|t| t.0)
        .filter(|t| journal.thread().terms() != Some(t));
    match action {
        RunAction::Say(text) => {
            if let Some(t) = new_terms {
                journal.append(Record::Terms(Box::new(t)))?;
            }
            // Record earlier unread messages first, in their original order.
            while record_next_message(&mut journal, beside, false)? {}
            // The unread messages can include the current message, if a previous worker was killed
            // before reading it.
            let words = (text, piped.as_deref(), pictures.as_slice());
            if !with.is_empty() || !after.is_some_and(|a| journal.thread().has_said(a, words)) {
                let by = by.unwrap_or(Speaker::Owner);
                let offers = web::new_user_addresses(journal.thread(), by, text, &offers);
                journal.append(Record::Say {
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
        RunAction::Resend => {
            let done = journal.thread().next() == Next::Wait;
            let next = beside
                .filter(|_| done)
                .map(|dir| notes::waiting(dir, Some(journal.thread())));
            if done && next.is_none_or(|n| n.is_empty()) {
                return Err(NOTHING.to_string());
            }
            if let Some(t) = new_terms {
                journal.append(Record::Terms(Box::new(t)))?;
            }
            // The turn is done. A message that arrived in the meantime starts the next one.
            if done && !record_next_message(&mut journal, beside, true)? {
                return Err(NOTHING.to_string());
            }
        }
    }
    // The Claude Code process, which exists only during this turn.
    let mut claude = None;
    let mut run = || -> Result<RunOutcome, Ended> {
        let resumed_from_answer = matches!(action, RunAction::Resend)
            && matches!(
                journal.thread().records.iter().rev().find(|r| matches!(
                    r,
                    Record::Answer { .. } | Record::End { .. } | Record::Say { .. }
                )),
                Some(Record::Answer { .. })
            );
        let (prior_requests, prior_tools) = if resumed_from_answer {
            journal.thread().current_turn_counts()
        } else {
            (0, 0)
        };
        let mut model_attempts: u32 = if resumed_from_answer {
            let start = journal.thread().turn_starts().last().copied().unwrap_or(0);
            journal.thread().records[start..]
                .iter()
                .filter(|record| {
                    matches!(
                        record,
                        Record::Intent {
                            effect: Effect::Model(_),
                            ..
                        }
                    )
                })
                .count() as u32
        } else {
            0
        };
        let mut requests: u32 = prior_requests;
        let mut subagent_not_sent_rounds: u32 = 0;
        let mut renewals: u32 = 0;
        // The number of consecutive busy responses.
        let mut busy = 0;
        let mut tool_calls: u32 = prior_tools;
        let mut of_subagents: u32 = 0;
        // Searches made by this thread and its subagents.
        let mut searches: u32 = 0;
        let mut before = None;
        let mut settled = Some(PicoUsd::ZERO);
        let mut last: Option<Step> = None;
        // Time reserved for the answer. Commands and subagents must end before that.
        let reserve = (max_wall / 5).min(MAX_ANSWER_TIME);
        let mut answer_now = false;
        // Whether the model requested a command after being told to answer. One request is reserved
        // for repeating the instruction.
        let mut ignored_instruction = false;
        let spare = u32::from(max_requests > 2);
        let send = thread_dir
            .filter(|_| with_tools)
            .map_or_else(Vec::new, |d| {
                subagents::requested_by_user(&journal.thread().records, d)
            });
        let mut by_user = (!send.is_empty()).then(|| ToolCall {
            id: "by-user".to_string(),
            kind: "function".to_string(),
            function: ToolCallFunction {
                name: subagents::NAME.into(),
                arguments: json!({"subagents": send}).to_string(),
            },
        });
        'run: loop {
            let is_by_user = by_user.is_some();
            match by_user.take().map_or_else(
                || journal.thread().next(),
                |call| Next::RunTools(vec![call]),
            ) {
                Next::WaitAnswer => {
                    return Ok(RunOutcome {
                        op_id: op_id.to_string(),
                        assistant_text: String::new(),
                        http_status: last.as_ref().and_then(|s| s.reply.http_status).unwrap_or(0),
                        response_provider: last
                            .as_ref()
                            .and_then(|s| s.reply.response_provider.clone()),
                        response_model: last.as_ref().and_then(|s| s.reply.response_model.clone()),
                        prompt_tokens: last.as_ref().and_then(|s| s.reply.prompt_tokens),
                        cached_tokens: last.as_ref().and_then(|s| s.reply.cached_tokens),
                        completion_tokens: last.as_ref().and_then(|s| s.reply.completion_tokens),
                        reasoning_tokens: last.as_ref().and_then(|s| s.reply.reasoning_tokens),
                        billing: last.as_ref().map_or(
                            BillingOutcome::VerifiedZero {
                                reason: "paused_waiting_for_answer".into(),
                            },
                            |s| s.reply.billing.clone(),
                        ),
                        wire_request_bytes: last.as_ref().map_or(0, |s| s.request_bytes),
                        wire_request_sha256: last
                            .as_ref()
                            .map_or_else(String::new, |s| s.request_sha256.clone()),
                        requests_executed: with_tools.then_some(requests),
                        total_billing_settled_picos: settled.filter(|_| with_tools),
                        needs_answer: true,
                    });
                }
                Next::Wait => {
                    let step = last.ok_or(NOTHING)?;
                    let reply = step.reply;
                    return Ok(RunOutcome {
                        op_id: op_id.to_string(),
                        assistant_text: reply.text,
                        http_status: reply.http_status.unwrap_or(0),
                        response_provider: reply.response_provider,
                        response_model: reply.response_model,
                        prompt_tokens: reply.prompt_tokens,
                        cached_tokens: reply.cached_tokens,
                        completion_tokens: reply.completion_tokens,
                        reasoning_tokens: reply.reasoning_tokens,
                        billing: reply.billing,
                        wire_request_bytes: step.request_bytes,
                        wire_request_sha256: step.request_sha256,
                        requests_executed: with_tools.then_some(requests),
                        total_billing_settled_picos: settled.filter(|_| with_tools),
                        needs_answer: false,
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
                                || Spend::of(journal.thread()),
                                |dir| Spend::of_all(journal.thread(), dir),
                            )?
                            .may_send_request(
                                &cfg.stop.clone().unwrap_or_default(),
                                accept_unknown_cost,
                            )
                            .map_err(limit)?;
                    }
                    // Without tools, the only possible result is an answer, so retries do not
                    // count.
                    if requests >= max_requests && (with_tools || busy == 0) {
                        return Err(limit(format!(
                            "request_limit_exceeded: the role allows {} for one turn (max_requests in its file)",
                            counted(max_requests.into(), "request")
                        )));
                    }
                    check_wall_remaining(start, max_wall).map_err(limit)?;
                    while record_next_message(&mut journal, beside, false)? {
                        // There is more new content than the tool results that the Claude Code
                        // process is waiting for, so the whole conversation has to be sent again.
                        claude = None;
                    }
                    if let Some(kept) = output_to_omit(cfg, &journal) {
                        journal.append(Record::Shortened { kept: Some(kept) })?;
                        claude = None;
                    }
                    if let Some(file) = sign_in {
                        let needed =
                            one_request.min(check_wall_remaining(start, max_wall).map_err(limit)?);
                        api_key = chatgpt_auth::read_token(file, needed)?;
                        if api_key.is_none() {
                            renewals += 1;
                            api_key = Some(renew_sign_in(
                                cfg,
                                file,
                                renewal_id(op_id, renewals),
                                &mut journal,
                                needed,
                            )?);
                        }
                    }
                    let left = check_wall_remaining(start, max_wall).map_err(limit)?;
                    let timeout = Duration::from_secs(cfg.route.timeout_seconds).min(left);
                    requests += 1;
                    answer_now =
                        with_tools && (requests + spare >= max_requests || left <= reserve);
                    model_attempts += 1;
                    let id = model_id(model_attempts);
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
                    let step = call_model(&call, &id, &mut journal, timeout, &mut claude).map_err(
                        |error| Ended {
                            why: if attended && is_cancelled() {
                                Why::Stopped
                            } else {
                                Why::Failed
                            },
                            error,
                        },
                    )?;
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
                        journal.append(Record::Intent {
                            id: id.clone(),
                            effect: Effect::Tool(call.clone()),
                        })?;
                        if crash_step == CrashStep::AfterToolIntentBeforeExec {
                            trigger_sigkill();
                        }
                        // The run time of the command only, without waiting for other threads or
                        // copying files for undo.
                        let mut took = Duration::ZERO;
                        let was_delegate = call.function.name == subagents::NAME;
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
                            refuse(crate::prompts::errors::TOOL_REFUSED_ANSWER_NOW.to_string())
                        } else if wall.is_zero() {
                            refuse(crate::prompts::errors::TOOL_REFUSED_TIME_FOR_ANSWER.to_string())
                        } else if tool_calls > limits.max_tool_calls {
                            refuse(crate::prompts::errors::tool_call_limit_exceeded(&counted(
                                limits.max_tool_calls.into(),
                                "command",
                            )))
                        } else if let (Some(view), "exec") = (&view, call.function.name.as_str()) {
                            let run = || {
                                let began = Instant::now();
                                let done = run_exec(view, &call, wall);
                                took = began.elapsed();
                                done
                            };
                            match changes::run_and_record(
                                &mut before,
                                view,
                                &mut journal,
                                &id,
                                wall,
                                run,
                            ) {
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
                            let may = |journal: &Journal| {
                                let all = thread_dir.map_or_else(
                                    || Spend::of(journal.thread()),
                                    |d| Spend::of_all(journal.thread(), d),
                                )?;
                                all.may_send_request(
                                    &cfg.stop.clone().unwrap_or_default(),
                                    accept_unknown_cost,
                                )
                            };
                            let (done, found, sent) =
                                search::run(&context, &call, &id, &mut journal, may)?;
                            took = began.elapsed();
                            searches += u32::from(sent);
                            if let Some(found) = found {
                                web::write_page(&folder.0, &found)?;
                                journal.append(found)?;
                            }
                            done
                        } else if let (Some(folder), Some(page_cache), true, web::NAME) =
                            (&folder, &page_cache, cfg.web, call.function.name.as_str())
                        {
                            let began = Instant::now();
                            let (done, page) =
                                web::open(journal.thread(), page_cache, &call, &id, wall);
                            took = began.elapsed();
                            if let Some(page) = page {
                                web::write_page(&folder.0, &page)?;
                                journal.append(page)?;
                            }
                            done
                        } else if let (Some(dir), subagents::NAME, false) = (
                            thread_dir,
                            call.function.name.as_str(),
                            cfg.subagents.is_empty() && !is_by_user,
                        ) {
                            let lead = subagents::Lead {
                                cfg,
                                thread: journal.thread(),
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
                                        // Kept until the end of the turn, so that later subagents
                                        // can reuse the pages.
                                        page_cache = Some(Arc::new(PageCache::open(dir)?));
                                    }
                                    let max_concurrency = limits.max_subagent_concurrency as usize;
                                    let mut run = || {
                                        let began = Instant::now();
                                        let (done, requests, sent) =
                                            subagents::send(&jobs, max_concurrency);
                                        took = began.elapsed();
                                        of_subagents += requests;
                                        searches += sent;
                                        (done, None)
                                    };
                                    // Changes made by a subagent are recorded here as well, like
                                    // those of a command.
                                    let done = match view
                                        .as_ref()
                                        .filter(|_| jobs.iter().any(|e| e.changes))
                                    {
                                        Some(view) => changes::run_and_record(
                                            &mut before,
                                            view,
                                            &mut journal,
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
                        } else if call.function.name == crate::clarify::NAME
                            && cfg.clarify
                            && stored_thread.is_some()
                            && !cfg.subagent
                            && folder.is_none()
                        {
                            let ask_id = format!("q-{}", crate::durability::random_hex()?);
                            match crate::clarify::parse_ask_request(
                                &call.function.arguments,
                                &ask_id,
                                &id,
                            ) {
                                Ok(ask_record) => {
                                    journal.append(ask_record)?;
                                    // Pause immediately without running later tool calls until
                                    // `skein answer` resumes.
                                    continue 'run;
                                }
                                Err(error) => refuse(error),
                            }
                        } else if let (Some(config_dir), Some((server_name, tool_name))) = (
                            cfg.config_dir.as_deref(),
                            authorized_mcp_tools.get(&call.function.name),
                        ) {
                            let began = Instant::now();
                            let cwd = cfg
                                .view
                                .as_ref()
                                .and_then(|v| v.read.first())
                                .map(Path::new);
                            let call_res = crate::mcp::call_tool(
                                config_dir,
                                server_name,
                                tool_name,
                                &call.function.arguments,
                                view.as_ref(),
                                cwd,
                                wall,
                            );
                            took = began.elapsed();
                            match call_res {
                                Ok(out) => ToolResult {
                                    ran: true,
                                    error: out
                                        .is_error
                                        .then(|| format!("mcp_tool_error: {server_name}/{tool_name} reported an error")),
                                    content: json!({
                                        "server": server_name,
                                        "tool": tool_name,
                                        "untrusted": true,
                                        "is_error": out.is_error,
                                        "output": out.output,
                                        "omitted_bytes": out.omitted_bytes,
                                    })
                                    .to_string(),
                                    used: None,
                                },
                                Err(error) => ToolResult {
                                    ran: !error.starts_with("mcp_not_approved:"),
                                    error: Some(error.clone()),
                                    content: json!({
                                        "server": server_name,
                                        "tool": tool_name,
                                        "untrusted": true,
                                        "error": error,
                                    })
                                    .to_string(),
                                    used: None,
                                },
                            }
                        } else if let (Some(config_dir), Some(tool_name)) = (
                            cfg.config_dir.as_deref(),
                            authorized_custom_tools.get(&call.function.name),
                        ) {
                            let began = Instant::now();
                            let cwd = cfg
                                .view
                                .as_ref()
                                .and_then(|v| v.read.first())
                                .map(Path::new);
                            let call_res = crate::tools::run_custom_tool(
                                config_dir,
                                tool_name,
                                &call.function.arguments,
                                view.as_ref(),
                                cwd,
                                wall,
                            );
                            took = began.elapsed();
                            match call_res {
                                Ok(out) => ToolResult {
                                    ran: true,
                                    error: (out.exit_code != 0)
                                        .then(|| format!("exit {}", out.exit_code)),
                                    content: json!({
                                        "tool": tool_name,
                                        "untrusted": true,
                                        "exit_code": out.exit_code,
                                        "output": out.output,
                                        "omitted_bytes": out.omitted_bytes,
                                    })
                                    .to_string(),
                                    used: None,
                                },
                                Err(error) => ToolResult {
                                    ran: !error.starts_with("tool_not_approved:"),
                                    error: Some(error.clone()),
                                    content: json!({
                                        "tool": tool_name,
                                        "untrusted": true,
                                        "error": error,
                                    })
                                    .to_string(),
                                    used: None,
                                },
                            }
                        } else {
                            refuse(format!(
                                "unsupported_tool_requested: there is no tool {:?}",
                                call.function.name
                            ))
                        };
                        let unsent = result.error.clone().filter(|_| is_by_user && !result.ran);
                        let delegate_not_sent = was_delegate
                            && (result
                                .error
                                .as_deref()
                                .is_some_and(|error| error.starts_with("not_sent:"))
                                || serde_json::from_str::<Value>(&result.content)
                                    .ok()
                                    .is_some_and(|content| {
                                        subagents::results_of(&content)
                                            .iter()
                                            .any(|entry| entry.state == "not sent")
                                    }));
                        if crash_step == CrashStep::AfterToolExecBeforeReceipt {
                            trigger_sigkill();
                        }
                        journal.append(Record::Receipt {
                            id,
                            duration_ms: took.as_millis() as u64,
                            outcome: Outcome::Tool(result),
                        })?;
                        if delegate_not_sent {
                            subagent_not_sent_rounds += 1;
                            if subagent_not_sent_rounds >= MAX_LOCAL_REJECTIONS {
                                return Err(limit(format!(
                                    "subagent_not_sent_limit_exceeded: {} in one turn (MAX_LOCAL_REJECTIONS)",
                                    counted(MAX_LOCAL_REJECTIONS.into(), "failed subagent delegation")
                                )));
                            }
                        }
                        if let Some(error) = unsent {
                            // The user asked for the answers of these subagents, so the model is
                            // not asked without them.
                            let why = if attended && is_cancelled() {
                                Why::Stopped
                            } else {
                                Why::Failed
                            };
                            return Err(Ended { why, error });
                        }
                    }
                    // A third request would only add cost, and an answer that arrives too late is
                    // useless.
                    let late = answer_now && max_wall.saturating_sub(start.elapsed()) < reserve / 2;
                    if (ignored_instruction || late) && requests < max_requests {
                        return Err(limit(crate::prompts::errors::wall_time_exceeded_no_answer(
                            &counted(max_wall.as_secs(), "second"),
                        )));
                    }
                    ignored_instruction |= answer_now;
                }
            }
        }
    };
    let done = run();
    done.map_err(|Ended { why, error }| {
        // If the response itself contains the reason for the failure, it is not recorded twice.
        let already_recorded = why == Why::Failed
            && matches!(
                journal.thread().records.last(),
                Some(Record::Receipt {
                    outcome: Outcome::Model(_) | Outcome::Renewal { .. },
                    ..
                })
            );
        if attended && !already_recorded {
            let detail = match why {
                Why::Stopped if crate::follow::was_lead_lost() => {
                    crate::prompts::errors::LEAD_TERMINATED.to_string()
                }
                Why::Stopped => crate::prompts::errors::EXEC_STOPPED.to_string(),
                _ => error.clone(),
            };
            // If this cannot be written either, the thread is shown as interrupted, which is
            // correct.
            let _ = journal.append(Record::End { why, detail });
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

/// Whether older command output should be omitted now, and which output to keep. For the user's
/// threads, only if the route is configured for it; subagents do it when the route reports its
/// context size, because no user is present to free up context. Done in few large steps, because
/// each one invalidates part of the provider's cache.
fn output_to_omit(cfg: &RunConfig, journal: &Journal) -> Option<journal::Newest> {
    let own = || {
        cfg.route
            .context_tokens
            .filter(|_| cfg.subagent)
            .map(|all| all / 100 * WARN)
    };
    let at = cfg.route.shorten_at.or_else(own)?;
    let context = crate::context_usage::of_thread(journal.thread());
    if context.measured.unwrap_or(0) + context.estimated < at {
        return None;
    }
    journal::newest(&journal.thread().records, at / 4)
        .filter(|k| context.outputs.saturating_sub(k.tokens) >= at / 10)
}

pub const NOTHING: &str = "nothing to retry: this thread is waiting for a question";

/// The application sent the same request twice.
pub const ALREADY_ACCEPTED: &str = "this request was already accepted and was not repeated";

// DESIGN.md REQ-07 REQ-08 REQ-09
#[test]
fn only_verified_free_attempts_can_retry_within_the_turn_budget() {
    let free = BillingOutcome::VerifiedZero {
        reason: "no response started".into(),
    };
    let pause = |bill: &BillingOutcome, n, wait, seconds| {
        retry_pause(bill, n, wait, Duration::from_secs(seconds), 90)
    };
    for (n, delay) in [2, 5, 15].into_iter().enumerate() {
        assert_eq!(pause(&free, Some(n), 0, 100), Some(delay));
    }
    assert_eq!(pause(&free, Some(0), 1, 31), Some(1));
    assert_eq!(pause(&free, Some(0), 1, 30), None);
    assert_eq!(pause(&free, Some(3), 1, 100), None);
    assert_eq!(pause(&free, None, 1, 100), None);
    assert_eq!(pause(&free, Some(0), 61, 100), None);
    for bill in [
        crate::provider::unknown_cost(Api::Chat, "http_error_429"),
        BillingOutcome::NotMetered,
        BillingOutcome::Settled {
            cost_picos: PicoUsd::ZERO,
        },
    ] {
        assert_eq!(pause(&bill, Some(0), 1, 100), None);
    }

    // OpenRouter 503 is verified zero and can retry up to the retry limit; 429/408/500 and
    // non-OpenRouter 503 stay unknown and never retry.
    let or_route: crate::config::RouteConfig = serde_json::from_value(json!({
        "base_url": "https://openrouter.ai/api/v1",
        "model": "acme/swift",
        "billing": "metered"
    }))
    .unwrap();
    let local_route: crate::config::RouteConfig = serde_json::from_value(json!({
        "base_url": "http://127.0.0.1:9/v1",
        "model": "local",
        "billing": "local"
    }))
    .unwrap();
    let or_503 = crate::provider::refused_cost(&or_route, 503);
    assert!(matches!(or_503, BillingOutcome::VerifiedZero { .. }));
    assert_eq!(pause(&or_503, Some(0), 0, 100), Some(2));
    assert_eq!(pause(&or_503, Some(1), 4, 100), Some(4));
    assert_eq!(pause(&or_503, Some(2), 0, 100), Some(15));
    assert_eq!(pause(&or_503, Some(3), 0, 100), None);
    for (route, status) in [
        (&or_route, 429),
        (&or_route, 408),
        (&or_route, 500),
        (&local_route, 503),
        (&local_route, 429),
    ] {
        let bill = crate::provider::refused_cost(route, status);
        assert!(matches!(bill, BillingOutcome::Unknown { .. }), "{status}");
        assert_eq!(pause(&bill, Some(0), 1, 100), None, "{status}");
    }
}

// DESIGN.md REQ-08
#[test]
fn wait_before_retry_stops_promptly_when_cancelled() {
    const CHILD: &str = "SKEIN_RETRY_WAIT_CHILD";
    if std::env::var_os(CHILD).is_none() {
        let exe = std::env::current_exe().expect("current test binary");
        let out = std::process::Command::new(exe)
            .args([
                "--exact",
                "engine::wait_before_retry_stops_promptly_when_cancelled",
                "--nocapture",
            ])
            .env(CHILD, "1")
            .output()
            .expect("run child test");
        assert!(
            out.status.success(),
            "child failed:\n{}\n{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        return;
    }
    let canceler = std::thread::spawn(|| {
        std::thread::sleep(Duration::from_millis(50));
        crate::interrupt::request_cancellation();
    });
    let began = Instant::now();
    let err = wait_before_retry(60).unwrap_err();
    canceler.join().unwrap();
    assert!(
        began.elapsed() < Duration::from_secs(1),
        "{:?}",
        began.elapsed()
    );
    assert_eq!(err.why, Why::Stopped);
    assert!(err.error.contains("stopped_by_owner"), "{}", err.error);
}

#[cfg(test)]
thread_local! {
    static TEST_RETRY_SLEEPS: std::cell::RefCell<Option<Vec<u64>>> =
        const { std::cell::RefCell::new(None) };
    static TEST_RETRY_ENTER: std::cell::RefCell<Option<std::sync::mpsc::Sender<()>>> =
        const { std::cell::RefCell::new(None) };
}

#[cfg(test)]
fn notify_test_retry_wait_entered() {
    TEST_RETRY_ENTER.with(|slot| {
        if let Some(tx) = slot.borrow_mut().take() {
            let _ = tx.send(());
        }
    });
}

#[cfg(test)]
struct TestRetryEnterGuard;

#[cfg(test)]
impl Drop for TestRetryEnterGuard {
    fn drop(&mut self) {
        TEST_RETRY_ENTER.with(|slot| *slot.borrow_mut() = None);
    }
}

#[cfg(test)]
fn watch_test_retry_wait_enter() -> (TestRetryEnterGuard, std::sync::mpsc::Receiver<()>) {
    let (tx, rx) = std::sync::mpsc::channel();
    TEST_RETRY_ENTER.with(|slot| *slot.borrow_mut() = Some(tx));
    (TestRetryEnterGuard, rx)
}

#[cfg(test)]
fn record_test_retry_sleep(seconds: u64) -> bool {
    TEST_RETRY_SLEEPS.with(|slot| {
        if let Some(log) = slot.borrow_mut().as_mut() {
            log.push(seconds);
            true
        } else {
            false
        }
    })
}

#[cfg(test)]
struct TestRetrySleepGuard;

#[cfg(test)]
impl Drop for TestRetrySleepGuard {
    fn drop(&mut self) {
        TEST_RETRY_SLEEPS.with(|slot| *slot.borrow_mut() = None);
    }
}

#[cfg(test)]
fn install_test_retry_sleeper() -> TestRetrySleepGuard {
    TEST_RETRY_SLEEPS.with(|slot| *slot.borrow_mut() = Some(Vec::new()));
    TestRetrySleepGuard
}

#[cfg(test)]
fn take_test_retry_sleeps() -> Vec<u64> {
    TEST_RETRY_SLEEPS.with(|slot| {
        slot.borrow_mut()
            .as_mut()
            .map_or_else(Vec::new, std::mem::take)
    })
}

#[cfg(test)]
type CapturedBodies = std::sync::Arc<std::sync::Mutex<Vec<Vec<u8>>>>;

#[cfg(test)]
fn serve_http_sequence(responses: Vec<String>) -> (String, CapturedBodies) {
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::sync::{Arc, Mutex};
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let bodies = Arc::new(Mutex::new(Vec::new()));
    let bodies_ref = Arc::clone(&bodies);
    std::thread::spawn(move || {
        for raw_resp in responses {
            let Ok((mut stream, _)) = listener.accept() else {
                break;
            };
            let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
            let mut buf = Vec::new();
            let mut chunk = [0u8; 4096];
            let mut start = None;
            let mut content_len = 0usize;
            loop {
                let n = stream.read(&mut chunk).unwrap_or(0);
                if n == 0 {
                    break;
                }
                buf.extend_from_slice(&chunk[..n]);
                if start.is_none() {
                    if let Some(pos) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
                        let headers = String::from_utf8_lossy(&buf[..pos]);
                        for line in headers.lines() {
                            if let Some((k, v)) = line.split_once(':') {
                                if k.eq_ignore_ascii_case("content-length") {
                                    content_len = v.trim().parse().unwrap_or(0);
                                }
                            }
                        }
                        start = Some(pos + 4);
                    }
                }
                if let Some(s) = start {
                    if buf.len() >= s + content_len {
                        bodies_ref
                            .lock()
                            .unwrap()
                            .push(buf[s..s + content_len].to_vec());
                        break;
                    }
                }
            }
            let _ = stream.write_all(raw_resp.as_bytes());
        }
    });
    (format!("http://{addr}/v1"), bodies)
}

#[cfg(test)]
fn openrouter_test_cfg(tmp: &Path) -> RunConfig {
    let key_file = tmp.join("or.key");
    std::fs::write(&key_file, "sk-or-test-key\n").unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&key_file, std::fs::Permissions::from_mode(0o600)).unwrap();
    }
    let raw = json!({
        "route": {
            "base_url": "https://openrouter.ai/api/v1",
            "model": "acme/swift",
            "billing": "metered",
            "provider_only": ["Acme"],
            "expected_response_provider": "Acme",
            "credential_file": key_file,
            "timeout_seconds": 60
        },
        "limits": {
            "max_requests": 10,
            "max_wall_seconds": 120
        }
    });
    RunConfig::parse_strict_json(&raw.to_string()).unwrap()
}

// DESIGN.md REQ-07 REQ-08 REQ-09
#[test]
fn multi_attempt_retry_loop_rechecks_billing_records_each_attempt_and_respects_limits() {
    let http_err = |status: u16, headers: &str, msg: &str| {
        let body = json!({"error": {"message": msg}}).to_string();
        format!(
            "HTTP/1.1 {status} Err\r\nContent-Type: application/json\r\n{headers}Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        )
    };
    let ok_json = json!({
        "id": "gen-3",
        "provider": "Acme",
        "model": "acme/swift",
        "choices": [{"message": {"role": "assistant", "content": "succeeded on attempt 3"}, "finish_reason": "stop"}],
        "usage": {"prompt_tokens": 10, "completion_tokens": 5, "cost": 0.0005}
    })
    .to_string();
    let http_ok = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{ok_json}",
        ok_json.len()
    );

    // 1. Real HTTP 503 (`Retry-After: 3`) -> real HTTP 503 (`X-RateLimit-Reset`) -> real HTTP 200:
    //    exercises real `provider::dispatch`, `http::retry_delay`, `openrouter::refused_cost`,
    //    `chat::parse_reply`, `retry_pause`, `wait_before_retry`, and on-disk Journal recording.
    {
        let root = crate::sandbox::PrivateFolder::new().unwrap();
        let cfg = openrouter_test_cfg(&root.0);
        let reset_ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis() as u64
            + 2_500;
        let (url, bodies) = serve_http_sequence(vec![
            http_err(503, "Retry-After: 3\r\n", "busy 1"),
            http_err(503, &format!("X-RateLimit-Reset: {reset_ms}\r\n"), "busy 2"),
            http_ok,
        ]);
        let _url_guard = crate::provider::install_test_base_url(url);
        let _sleep_guard = install_test_retry_sleeper();
        let thread = root.0.join("thread");
        let anchors = root.0.join("anchors");
        let outcome = execute(
            &cfg,
            "op",
            RunAction::Say("hello"),
            Some(&thread),
            CrashStep::None,
            CancelBoundary::None,
            RunOptions {
                anchors: Some(&anchors),
                ..RunOptions::default()
            },
        )
        .unwrap();
        let sleeps = take_test_retry_sleeps();
        assert_eq!(sleeps.len(), 2, "expected 2 retry delays, got {sleeps:?}");
        assert_eq!(sleeps[0], 3, "Retry-After: 3 must be respected");
        assert!(
            (1..=5).contains(&sleeps[1]),
            "X-RateLimit-Reset ~2.5s ahead must produce 1..=5s delay, got {:?}",
            sleeps[1]
        );
        let sent = bodies.lock().unwrap();
        assert_eq!(sent.len(), 3);
        assert_eq!(sent[0], sent[1], "retry request body must be identical");
        assert_eq!(sent[1], sent[2], "retry request body must be identical");
        let expected_picos = PicoUsd::parse_decimal_str("0.0005", false).unwrap();
        assert_eq!(outcome.assistant_text, "succeeded on attempt 3");
        assert_eq!(
            outcome.billing,
            BillingOutcome::Settled {
                cost_picos: expected_picos
            }
        );

        let (loaded, _) = crate::journal::read(&thread).unwrap();
        let model_intents: Vec<&str> = loaded
            .records
            .iter()
            .filter_map(|r| match r {
                Record::Intent {
                    id,
                    effect: Effect::Model(_),
                } => Some(id.as_str()),
                _ => None,
            })
            .collect();
        let model_receipts: Vec<(&str, &ReplyStatus, &BillingOutcome)> = loaded
            .records
            .iter()
            .filter_map(|r| match r {
                Record::Receipt {
                    id,
                    outcome: Outcome::Model(m),
                    ..
                } => Some((id.as_str(), &m.status, &m.billing)),
                _ => None,
            })
            .collect();
        assert_eq!(model_intents, vec!["op", "op-r2", "op-r3"]);
        assert_eq!(model_receipts.len(), 3);
        assert_eq!(model_receipts[0].1, &ReplyStatus::Refused);
        assert!(matches!(
            model_receipts[0].2,
            BillingOutcome::VerifiedZero { .. }
        ));
        assert_eq!(model_receipts[1].1, &ReplyStatus::Refused);
        assert!(matches!(
            model_receipts[1].2,
            BillingOutcome::VerifiedZero { .. }
        ));
        assert_eq!(model_receipts[2].1, &ReplyStatus::Completed);
        assert_eq!(
            model_receipts[2].2,
            &BillingOutcome::Settled {
                cost_picos: expected_picos
            }
        );
    }

    // 2. Per-attempt re-check (REQ-08, REQ-09): attempt 1 is 503 (VerifiedZero) so attempt 2 runs;
    //    attempt 2 is 429 (Unknown cost) so attempt 3 must not be sent. Setting
    //    `accept_unknown_cost: true` prevents `Spend::may_send_request()` from masking a
    //    regression in `retry_pause()`.
    {
        let root = crate::sandbox::PrivateFolder::new().unwrap();
        let cfg = openrouter_test_cfg(&root.0);
        let (url, bodies) = serve_http_sequence(vec![
            http_err(503, "Retry-After: 1\r\n", "busy"),
            http_err(429, "Retry-After: 1\r\n", "rate limited"),
        ]);
        let _url_guard = crate::provider::install_test_base_url(url);
        let _sleep_guard = install_test_retry_sleeper();
        let thread = root.0.join("thread");
        let anchors = root.0.join("anchors");
        let err = execute(
            &cfg,
            "op",
            RunAction::Say("hello"),
            Some(&thread),
            CrashStep::None,
            CancelBoundary::None,
            RunOptions {
                anchors: Some(&anchors),
                accept_unknown_cost: true,
                ..RunOptions::default()
            },
        )
        .unwrap_err();
        assert!(err.contains("upstream HTTP 429"), "{err}");
        {
            let sent = bodies.lock().unwrap();
            assert_eq!(sent.len(), 2);
            assert_eq!(sent[0], sent[1], "retry request body must be identical");
        }
        assert_eq!(take_test_retry_sleeps(), vec![1]);
        let (loaded, _) = crate::journal::read(&thread).unwrap();
        let intents: Vec<&str> = loaded
            .records
            .iter()
            .filter_map(|r| match r {
                Record::Intent {
                    id,
                    effect: Effect::Model(_),
                } => Some(id.as_str()),
                _ => None,
            })
            .collect();
        let bills: Vec<(&str, &BillingOutcome)> = loaded
            .records
            .iter()
            .filter_map(|r| match r {
                Record::Receipt {
                    id,
                    outcome: Outcome::Model(m),
                    ..
                } => Some((id.as_str(), &m.billing)),
                _ => None,
            })
            .collect();
        assert_eq!(intents, vec!["op", "op-r2"]);
        assert_eq!(bills.len(), 2);
        assert_eq!(bills[0].0, "op");
        assert!(matches!(bills[0].1, BillingOutcome::VerifiedZero { .. }));
        assert_eq!(bills[1].0, "op-r2");
        assert!(matches!(bills[1].1, BillingOutcome::Unknown { .. }));
        assert!(matches!(
            loaded.records.last(),
            Some(Record::Receipt {
                id,
                outcome: Outcome::Model(m),
                ..
            }) if id == "op-r2" && m.status == ReplyStatus::Refused
        ));
    }

    // 3. `X-Should-Retry: false` forbids retry even on verified-zero OpenRouter 503 (REQ-08).
    {
        let root = crate::sandbox::PrivateFolder::new().unwrap();
        let cfg = openrouter_test_cfg(&root.0);
        let (url, bodies) = serve_http_sequence(vec![http_err(
            503,
            "X-Should-Retry: false\r\nRetry-After: 1\r\n",
            "do not retry",
        )]);
        let _url_guard = crate::provider::install_test_base_url(url);
        let _sleep_guard = install_test_retry_sleeper();
        let thread = root.0.join("thread");
        let anchors = root.0.join("anchors");
        let err = execute(
            &cfg,
            "op",
            RunAction::Say("hello"),
            Some(&thread),
            CrashStep::None,
            CancelBoundary::None,
            RunOptions {
                anchors: Some(&anchors),
                ..RunOptions::default()
            },
        )
        .unwrap_err();
        assert!(err.contains("upstream HTTP 503"), "{err}");
        assert_eq!(bodies.lock().unwrap().len(), 1);
        assert_eq!(take_test_retry_sleeps(), Vec::<u64>::new());
        let (loaded, _) = crate::journal::read(&thread).unwrap();
        let intents: Vec<&str> = loaded
            .records
            .iter()
            .filter_map(|r| match r {
                Record::Intent {
                    id,
                    effect: Effect::Model(_),
                } => Some(id.as_str()),
                _ => None,
            })
            .collect();
        let receipts: Vec<(&str, &ReplyStatus, &BillingOutcome)> = loaded
            .records
            .iter()
            .filter_map(|r| match r {
                Record::Receipt {
                    id,
                    outcome: Outcome::Model(m),
                    ..
                } => Some((id.as_str(), &m.status, &m.billing)),
                _ => None,
            })
            .collect();
        assert_eq!(intents, vec!["op"]);
        assert_eq!(receipts.len(), 1);
        assert_eq!(receipts[0].0, "op");
        assert_eq!(receipts[0].1, &ReplyStatus::Refused);
        assert!(matches!(receipts[0].2, BillingOutcome::VerifiedZero { .. }));
        assert!(matches!(
            loaded.records.last(),
            Some(Record::Receipt {
                id,
                outcome: Outcome::Model(m),
                ..
            }) if id == "op" && m.status == ReplyStatus::Refused
        ));
    }

    // 4. Retry limit exhaustion (REQ-07, REQ-09): 4 consecutive 503s use default backoff
    //    [2, 5, 15], stop after 1 initial + 3 retries = 4 total attempts, and record every
    //    attempt separately in the on-disk journal.
    {
        let root = crate::sandbox::PrivateFolder::new().unwrap();
        let cfg = openrouter_test_cfg(&root.0);
        let (url, bodies) = serve_http_sequence(vec![
            http_err(503, "", "busy 1"),
            http_err(503, "", "busy 2"),
            http_err(503, "", "busy 3"),
            http_err(503, "", "busy 4"),
        ]);
        let _url_guard = crate::provider::install_test_base_url(url);
        let _sleep_guard = install_test_retry_sleeper();
        let thread = root.0.join("thread");
        let anchors = root.0.join("anchors");
        let err = execute(
            &cfg,
            "op",
            RunAction::Say("hello"),
            Some(&thread),
            CrashStep::None,
            CancelBoundary::None,
            RunOptions {
                anchors: Some(&anchors),
                ..RunOptions::default()
            },
        )
        .unwrap_err();
        assert!(err.contains("upstream HTTP 503"), "{err}");
        {
            let sent = bodies.lock().unwrap();
            assert_eq!(sent.len(), 4);
            for pair in sent.windows(2) {
                assert_eq!(pair[0], pair[1], "retry request bodies must be identical");
            }
        }
        assert_eq!(take_test_retry_sleeps(), vec![2, 5, 15]);
        let (loaded, _) = crate::journal::read(&thread).unwrap();
        let intents: Vec<&str> = loaded
            .records
            .iter()
            .filter_map(|r| match r {
                Record::Intent {
                    id,
                    effect: Effect::Model(_),
                } => Some(id.as_str()),
                _ => None,
            })
            .collect();
        let receipts: Vec<(&str, &ReplyStatus, &BillingOutcome)> = loaded
            .records
            .iter()
            .filter_map(|r| match r {
                Record::Receipt {
                    id,
                    outcome: Outcome::Model(m),
                    ..
                } => Some((id.as_str(), &m.status, &m.billing)),
                _ => None,
            })
            .collect();
        assert_eq!(intents, vec!["op", "op-r2", "op-r3", "op-r4"]);
        assert_eq!(receipts.len(), 4);
        for (i, expected_id) in ["op", "op-r2", "op-r3", "op-r4"].iter().enumerate() {
            assert_eq!(receipts[i].0, *expected_id);
            assert_eq!(receipts[i].1, &ReplyStatus::Refused);
            assert!(matches!(receipts[i].2, BillingOutcome::VerifiedZero { .. }));
        }
        assert!(matches!(
            loaded.records.last(),
            Some(Record::Receipt {
                id,
                outcome: Outcome::Model(m),
                ..
            }) if id == "op-r4" && m.status == ReplyStatus::Refused
        ));
    }
}

// DESIGN.md REQ-08
#[test]
fn execute_stops_during_retry_wait_without_sending_second_attempt() {
    const CHILD: &str = "SKEIN_EXEC_RETRY_CANCEL_CHILD";
    if std::env::var_os(CHILD).is_none() {
        let exe = std::env::current_exe().expect("current test binary");
        let out = std::process::Command::new(exe)
            .args([
                "--exact",
                "engine::execute_stops_during_retry_wait_without_sending_second_attempt",
                "--nocapture",
            ])
            .env(CHILD, "1")
            .output()
            .expect("run child test");
        assert!(
            out.status.success(),
            "child failed:\n{}\n{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        return;
    }

    let root = crate::sandbox::PrivateFolder::new().unwrap();
    let cfg = openrouter_test_cfg(&root.0);
    let body = json!({"error": {"message": "busy"}}).to_string();
    let resp_503 = format!(
        "HTTP/1.1 503 Err\r\nContent-Type: application/json\r\nRetry-After: 25\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    let (url, bodies) = serve_http_sequence(vec![resp_503]);
    std::env::set_var("SKEIN_TEST_BASE_URL", &url);
    let thread = root.0.join("thread");
    std::fs::create_dir_all(&thread).unwrap();
    let anchors = root.0.join("anchors");
    let (enter_guard, entered_wait) = watch_test_retry_wait_enter();
    let canceler = std::thread::spawn(move || {
        // Wait until `execute()` has actually entered `wait_before_retry()`, eliminating any
        // fixed-delay race with the initial HTTP request. Bounded so a regression never hangs.
        entered_wait
            .recv_timeout(Duration::from_secs(5))
            .expect("execute() did not enter wait_before_retry within 5s");
        crate::interrupt::request_cancellation();
    });
    let live_lock = OnceCell::new();
    let began = Instant::now();
    let err = execute(
        &cfg,
        "op",
        RunAction::Say("hello"),
        Some(&thread),
        CrashStep::None,
        CancelBoundary::None,
        RunOptions {
            anchors: Some(&anchors),
            live: Some(&live_lock),
            ..RunOptions::default()
        },
    )
    .unwrap_err();
    drop(enter_guard);
    canceler.join().unwrap();
    assert!(
        began.elapsed() < Duration::from_secs(2),
        "cancellation during retry wait took {:?}",
        began.elapsed()
    );
    assert!(
        err.contains("stopped_by_owner: you stopped it before the retry"),
        "expected retry-wait stop diagnostic, got: {err}"
    );
    assert_eq!(
        bodies.lock().unwrap().len(),
        1,
        "must not send a second attempt"
    );
    let (loaded, _) = crate::journal::read(&thread).unwrap();
    assert!(
        matches!(
            loaded.records.last(),
            Some(Record::End {
                why: Why::Stopped,
                ..
            })
        ),
        "expected Why::Stopped journal end, got {:?}",
        loaded.records.last()
    );
}

// DESIGN.md REQ-04
#[test]
fn execute_rejects_unavailable_confinement_before_sending_any_request() {
    let root = crate::sandbox::PrivateFolder::new().unwrap();
    let work = root.0.join("work");
    std::fs::create_dir_all(&work).unwrap();
    let (url, bodies) = serve_http_sequence(vec![]);
    let raw = json!({
        "route": {
            "base_url": url,
            "model": "mock",
            "billing": "local",
            "timeout_seconds": 10
        },
        "view": {
            "read": [work]
        }
    });
    let cfg = RunConfig::parse_strict_json(&raw.to_string()).unwrap();

    // 1. Missing sandbox-exec fails before sending any model request.
    {
        let missing = root.0.join("no-such-sandbox-exec");
        let _guard = crate::sandbox::install_test_sandbox(None, Some(missing.to_str().unwrap()));
        let thread = root.0.join("thread-missing");
        let anchors = root.0.join("anchors");
        let err = execute(
            &cfg,
            "op",
            RunAction::Say("hello"),
            Some(&thread),
            CrashStep::None,
            CancelBoundary::None,
            RunOptions {
                anchors: Some(&anchors),
                ..RunOptions::default()
            },
        )
        .unwrap_err();
        assert!(err.contains("sandboxing"), "{err}");
        assert_eq!(
            bodies.lock().unwrap().len(),
            0,
            "must reject missing sandbox-exec before sending any model request"
        );
    }

    // 2. Existing but non-initializing sandbox-exec (exits 71) also fails before sending.
    #[cfg(target_os = "macos")]
    {
        use std::os::unix::fs::PermissionsExt;
        let probe = root.0.join("failing-sandbox-exec");
        std::fs::write(
            &probe,
            "#!/bin/sh\necho 'sandbox_init failed' >&2\nexit 71\n",
        )
        .unwrap();
        std::fs::set_permissions(&probe, std::fs::Permissions::from_mode(0o755)).unwrap();
        let _guard = crate::sandbox::install_test_sandbox(None, Some(probe.to_str().unwrap()));
        let thread = root.0.join("thread-probe");
        let anchors = root.0.join("anchors");
        let err = execute(
            &cfg,
            "op",
            RunAction::Say("hello"),
            Some(&thread),
            CrashStep::None,
            CancelBoundary::None,
            RunOptions {
                anchors: Some(&anchors),
                ..RunOptions::default()
            },
        )
        .unwrap_err();
        assert!(err.contains("sandboxing"), "{err}");
        assert_eq!(
            bodies.lock().unwrap().len(),
            0,
            "must reject failing sandbox-exec probe before sending any model request"
        );
    }

    // 3. Runtime sandbox initialization failure inside `run_exec` is classified as `ran: false`
    //    with `sandbox_unavailable:`, never as an ordinary command exit 71.
    #[cfg(target_os = "macos")]
    {
        use std::os::unix::fs::PermissionsExt;
        let view = View::open(cfg.view.as_ref().unwrap(), None).unwrap();
        let probe = root.0.join("runtime-failing-sandbox-exec");
        std::fs::write(
            &probe,
            "#!/bin/sh\necho 'sandbox_init failed' >&2\nexit 71\n",
        )
        .unwrap();
        std::fs::set_permissions(&probe, std::fs::Permissions::from_mode(0o755)).unwrap();
        let _guard = crate::sandbox::install_test_sandbox(None, Some(probe.to_str().unwrap()));
        let call = ToolCall {
            id: "c1".into(),
            kind: "function".into(),
            function: crate::provider::ToolCallFunction {
                name: "exec".into(),
                arguments: json!({"command": "echo hi"}).to_string(),
            },
        };
        let (result, _) = run_exec(&view, &call, Duration::from_secs(5));
        assert!(!result.ran, "sandbox failure must not report ran: true");
        let err = result.error.as_deref().unwrap_or("");
        assert!(err.starts_with("sandbox_unavailable:"), "{err}");
        assert!(err.contains("sandbox_init failed"), "{err}");

        // 4. Pre-spawn launcher disappearance after `View::open()` also reports `ran: false`
        //    with `sandbox_unavailable:`.
        drop(_guard);
        let missing = root.0.join("vanished-sandbox-exec");
        let _guard = crate::sandbox::install_test_sandbox(None, Some(missing.to_str().unwrap()));
        let (result, _) = run_exec(&view, &call, Duration::from_secs(5));
        assert!(
            !result.ran,
            "missing sandbox-exec must report ran: false, got {result:?}"
        );
        let err = result.error.as_deref().unwrap_or("");
        assert!(err.starts_with("sandbox_unavailable:"), "{err}");
    }
}

// DESIGN.md CMD-10
#[test]
fn incomplete_termination_is_reported_in_tool_result() {
    let done = |end, left: &str| Finished {
        end,
        output: crate::sandbox::Output::default(),
        left: Some(left.to_string()),
        used: None,
        kept: None,
    };
    let left = "failed to terminate a process started by the command";
    let (result, moved) = finished_result(done(End::Exited(0), left));
    assert!(moved.is_none());
    assert!(result.ran);
    let expected = format!("still_running: {left}");
    assert_eq!(result.error.as_deref(), Some(expected.as_str()));
    let content: Value = serde_json::from_str(&result.content).unwrap();
    assert_eq!(content["error"], expected);
    assert_eq!(content["exit_code"], 0);

    let (result, _) = finished_result(done(End::TimedOut, left));
    let expected = format!(
        "{}; still_running: {left}",
        crate::prompts::errors::EXEC_TIMED_OUT
    );
    assert_eq!(result.error.as_deref(), Some(expected.as_str()));
}
