//! Requests on a Claude subscription, sent through the user's installation of Claude Code.
//!
//! Claude Code is used only as a transport. It receives the conversation from the journal, has no
//! tools except those provided by Skein, and exits at the end of the turn. Skein never sees the
//! sign-in credentials. One process serves one turn, and receives the recorded tool results before
//! each step.
//!
//! Skein cannot control the following, only document it (see `DESIGN.md`): the exact bytes that are
//! sent, text added by Claude Code, modified retries after a refusal, and the behavior of future
//! versions.

use super::http::parse_tool_calls_value;
use super::models::{claude_models, OfferedModel};
use super::{ModelReply, ReplyStatus};
use crate::config::{day, Billing, RouteConfig};
use crate::events::stopped_by_user;
use crate::follow::Live;
use crate::interrupt::{is_cancelled, sleep, wake};
use crate::journal::Turn;
use crate::money::BillingOutcome;
use crate::sandbox::{homes, plain_path, PrivateFolder};
use crate::subagents;
use crate::{search, web};
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap};
use std::io::{BufRead, BufReader, Write};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender, TryRecvError};
use std::time::{Duration, Instant};

/// The route file for a Claude subscription model through Claude Code.
pub fn route_template(model: &str, program: &Path, credits_blocked_on: &str) -> Value {
    json!({"base_url": BASE_URL, "model": model, "billing": "subscription",
        "claude_code": program, "timeout_seconds": 600, "credits_blocked_on": credits_blocked_on})
}

/// Validate a route that uses Claude Code as its transport.
pub fn validate_route(route: &RouteConfig) -> Result<(), String> {
    if route.billing != Billing::Subscription || route.base_url != BASE_URL {
        return Err(format!(
            "a route through claude_code requires billing \"subscription\" and base_url {:?}",
            BASE_URL
        ));
    }
    if !route
        .claude_code
        .as_deref()
        .is_some_and(|p| Path::new(p).is_absolute())
    {
        return Err("route.claude_code must be an absolute path".to_string());
    }
    if !route.model.starts_with("claude-") {
        return Err(
            "a route through claude_code requires the full name of a model, such as claude-opus-5-6"
                .to_string(),
        );
    }
    if route.credits_blocked_on.as_deref().and_then(day).is_none() {
        return Err(
            "you haven't confirmed yet that extra usage is turned off; run skein config"
                .to_string(),
        );
    }
    route.validate_effort()?;
    for effort in &route.efforts {
        if !EFFORTS.contains(&effort.as_str()) {
            return Err(format!(
                "route.efforts: Claude Code supports {}, not {effort:?}",
                EFFORTS.join(", ")
            ));
        }
    }
    if route.credential_file.is_some() {
        return Err(
            "route.credential_file does not apply to a route through claude_code".to_string(),
        );
    }
    route.reject_settings_without_effect()
}

pub const BASE_URL: &str = "https://api.anthropic.com";
/// The values accepted by `--effort`.
pub const EFFORTS: [&str; 5] = ["low", "medium", "high", "xhigh", "max"];
/// The prefix Claude Code adds to the names of Skein's tools.
const TOOL_PREFIX: &str = "mcp__skein__";
/// The action for a rejected sign-in.
const SIGN_IN: &str = "sign in with: skein login claude";
/// The subscriptions that include usage, as named by Claude Code. Any other account type may be
/// billed by usage.
const PLANS: [&str; 3] = ["Claude Pro", "Claude Max", "Claude Team"];
/// The message for a process that exits without a response.
const ENDED: &str = "Claude Code exited without a response";

/// The sandbox profile for Claude Code. It can start only Apple's Keychain tool, read only its own
/// files in the home directory, and write nowhere else. The `allow` rules name `file-read-data`
/// because the `deny` rule does: a rule for `file-read*` would not override it.
const PROFILE: &str = r#"(version 1)
(allow default)
(deny process-exec*)
(allow process-exec* (literal (param "PROGRAM")) (literal "/usr/bin/security"))
(deny file-read-data (subpath "/Users") (subpath "/Volumes") (subpath (param "HOME")))
(deny file-write*)
(allow file-read-data (literal (param "PROGRAM")) (literal (param "PREFERENCES")))
(allow file-read-data file-write* (prefix (param "OWN")) (subpath (param "KEYCHAINS")) (subpath (param "TMP")))
(allow file-write* (subpath "/dev"))"#;

/// Ensure one request per step, complete requests, and no activity initiated by Claude Code.
const ENVIRONMENT: [&str; 19] = [
    "CLAUDE_CODE_MAX_RETRIES=0",
    "CLAUDE_CODE_DISABLE_NONSTREAMING_FALLBACK=1",
    "CLAUDE_CODE_NO_MODEL_FALLBACK=1",
    "CLAUDE_CODE_DISABLE_REFUSAL_FALLBACK=1",
    "CLAUDE_CODE_DISABLE_REFUSAL_RETRY=1",
    "CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC=1",
    "DISABLE_UPDATES=1",
    "DISABLE_COMPACT=1",
    "CLAUDE_CODE_DISABLE_ATTACHMENTS=1",
    "CLAUDE_CODE_DISABLE_ENVIRONMENT_INFO=1",
    "CLAUDE_CODE_DISABLE_AUTO_MEMORY=1",
    "CLAUDE_CODE_DISABLE_ULTRATHINK=1",
    "CLAUDE_CODE_DISABLE_BACKGROUND_TASKS=1",
    "CLAUDE_CODE_MCP_AUTO_BACKGROUND_MS=0",
    // As long as the longest turn, because a lead waits for all its subagents within a single call.
    "MCP_TOOL_TIMEOUT=28800000",
    // No output is sent while the subagents are working.
    "CLAUDE_CODE_MCP_TOOL_IDLE_TIMEOUT=28800000",
    "CLAUDE_CODE_SDK_MCP_TOOL_IDLE_TIMEOUT=28800000",
    // Otherwise long results are truncated, and the full text is saved to a file.
    "MAX_MCP_OUTPUT_TOKENS=1000000",
    "CLAUDE_CODE_MAX_MCP_DESCRIPTION_LENGTH=100000",
];

/// The request parameters that do not depend on the conversation. `tools` uses the chat completions
/// format.
pub fn params(model: &str, effort: Option<&str>, tools: &[Value]) -> Value {
    let mut params = json!({"model": model});
    if let Some(effort) = effort {
        params["effort"] = json!(effort);
    }
    let tool = |definition: &Value| {
        let function = &definition["function"];
        json!({"name": function["name"], "description": function["description"], "inputSchema": function["parameters"],
            "_meta": {"anthropic/maxResultSizeChars": 2_000_000, "anthropic/alwaysLoad": true}})
    };
    if !tools.is_empty() {
        params["tools"] = tools.iter().map(tool).collect();
    }
    params
}

/// The names of the tools, as used by Claude Code.
fn names(tools: &Value) -> Vec<String> {
    let all = tools.as_array().into_iter().flatten();
    all.filter_map(|t| Some(format!("{TOOL_PREFIX}{}", t["name"].as_str()?)))
        .collect()
}

/// The lifetime of the provider's prompt cache. Skein requests five minutes for subagents, which
/// are short-lived.
fn cache_lifetime(request: &Value) -> &str {
    request["cache"].as_str().unwrap_or("1h")
}

/// Escape text so that it cannot close the enclosing tag, in any spelling that a model might
/// accept: with capital letters, spaces or attributes. In JSON, `\/` is equivalent to `/`.
fn escape_tags(text: &str) -> String {
    let closes = |rest: &str| {
        let name: String = rest
            .trim_start()
            .chars()
            .take_while(char::is_ascii_alphanumeric)
            .collect();
        ["user", "assistant", "result"]
            .iter()
            .any(|tag| name.eq_ignore_ascii_case(tag))
    };
    let mut out = String::with_capacity(text.len());
    for (i, c) in text.char_indices() {
        if c == '/' && text[..i].trim_end().ends_with('<') && closes(&text[i + 1..]) {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

/// The conversation as text, because Claude Code accepts only user messages. New content is always
/// appended, so that the prompt cache remains valid.
pub fn content(turns: &[Turn], params: &Value, version: crate::prompts::PromptVersion) -> Value {
    let words = |t: String| json!({"type": "text", "text": t});
    let mut blocks = vec![words(
        crate::prompts::runtime::claude_code_intro(version).to_string(),
    )];
    let mut work = String::new();
    for turn in turns {
        match turn {
            Turn::User(text, pictures) => {
                if !work.is_empty() {
                    blocks.push(words(format!(
                        "<assistant>\n{}</assistant>",
                        std::mem::take(&mut work)
                    )));
                }
                for picture in *pictures {
                    blocks.push(words(escape_tags(&picture.label())));
                    let source =
                        json!({"type": "base64", "media_type": picture.kind, "data": picture.data});
                    blocks.push(json!({"type": "image", "source": source}));
                }
                blocks.push(words(format!("<user>\n{}\n</user>", escape_tags(text))));
            }
            Turn::Reply(r, _) => work += &format!("{}\n", escape_tags(&r.text)),
            Turn::Answer(call, result) => {
                let function = &call.function;
                work += &format!(
                    "{} {}\n<result>{}</result>\n",
                    function.name,
                    escape_tags(&function.arguments),
                    escape_tags(result)
                );
            }
        }
    }
    if !work.is_empty() {
        blocks.push(words(format!("<assistant>\n{work}</assistant>")));
        blocks.push(words(
            crate::prompts::runtime::claude_code_interrupted(version).to_string(),
        ));
    }
    if let Some(last) = blocks.last_mut() {
        last["cache_control"] = json!({"type": "ephemeral", "ttl": cache_lifetime(params)});
    }
    Value::Array(blocks)
}

/// The file that disables all routes through Claude Code. It is created when extra usage is
/// detected, and the user deletes it after checking their account.
fn lockout_file() -> Result<PathBuf, String> {
    Ok(
        homes(std::env::var_os("HOME").as_deref())?[1]
            .join(".local/state/skein/claude-extra-usage"),
    )
}

/// Return an error if extra usage was detected and the user has not cleared it.
pub fn check_lockout() -> Result<(), String> {
    let file = lockout_file()?;
    match file.symlink_metadata() {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        _ => Err(format!(
            "extra usage was reported for this Claude account; {}",
            how_to_open(&file)
        )),
    }
}

/// The instruction for clearing the lockout, with the file to delete.
fn how_to_open(file: &Path) -> String {
    format!(
        "nothing is sent to Claude until you turn it off on claude.ai and then run: rm '{}'",
        file.display()
    )
}

/// A Claude Code process working on one turn. It is terminated when this is dropped.
pub struct Session {
    child: Child,
    input: Sender<String>,
    /// The lines that the process has written.
    lines: Receiver<String>,
    /// Pending tool calls: call ID, and the values that the response has to contain.
    waiting: HashMap<String, (Value, Value)>,
    /// Whether the billing status was reported. After the first report, only changes are reported.
    billing_reported: bool,
    /// The temporary directory, deleted after the process has exited.
    _tmp: PrivateFolder,
}

impl Drop for Session {
    fn drop(&mut self) {
        // The process may be renewing the sign-in, so give it time to store the result.
        let group = -(self.child.id() as libc::pid_t);
        unsafe { libc::kill(group, libc::SIGTERM) };
        let until = Instant::now() + Duration::from_secs(1);
        while !matches!(
            self.lines
                .recv_timeout(until.saturating_duration_since(Instant::now())),
            Err(RecvTimeoutError::Disconnected | RecvTimeoutError::Timeout)
        ) {}
        unsafe { libc::kill(group, libc::SIGKILL) };
        let _ = self.child.wait();
    }
}

impl Session {
    /// Start Claude Code for one turn inside the sandbox profile. The environment is cleared, so
    /// that an API key cannot take precedence over the subscription.
    fn start(program: &str, request: &Value) -> Result<Self, String> {
        if !crate::sandbox::confinement_available() {
            return Err("routes through Claude Code currently require macOS".into());
        }
        let real = |p: &Path| plain_path(&p.canonicalize().unwrap_or(p.to_path_buf()));
        let home = &homes(std::env::var_os("HOME").as_deref())?[1];
        let program = real(program.as_ref())?;
        if !Path::new(&program).is_file() {
            return Err(format!(
                "Claude Code was not found at {program}, the path in route.claude_code"
            ));
        }
        let folder = PrivateFolder::new()?;
        let tmp = plain_path(&folder.0)?;
        let mut command = Command::new(crate::sandbox::sandbox_exec_path());
        command.args(["-p", PROFILE]);
        for (name, value) in [
            ("PROGRAM", program.clone()),
            ("HOME", plain_path(home)?),
            ("OWN", real(&home.join(".claude"))?),
            ("KEYCHAINS", plain_path(&home.join("Library/Keychains"))?),
            (
                "PREFERENCES",
                plain_path(&home.join("Library/Preferences/com.apple.security.plist"))?,
            ),
            ("TMP", tmp.clone()),
        ] {
            command.arg("-D").arg(format!("{name}={value}"));
        }
        command.args([
            program.as_str(),
            "-p",
            "--input-format",
            "stream-json",
            "--output-format",
            "stream-json",
        ]);
        command.args([
            "--verbose",
            "--include-partial-messages",
            // Current models otherwise return empty thinking blocks.
            "--thinking-display",
            "summarized",
            "--no-session-persistence",
            "--restricted",
        ]);
        command.args([
            "--setting-sources",
            "",
            "--disable-slash-commands",
            "--strict-mcp-config",
            "--tools",
            "",
        ]);
        let tools = names(&request["tools"]).join(",");
        let tools = if tools.is_empty() {
            format!("{TOOL_PREFIX}exec")
        } else {
            tools
        };
        command.args([
            "--allowedTools",
            &tools,
            "--system-prompt",
            request["system"].as_str().unwrap_or(""),
        ]);
        command.args(["--model", request["model"].as_str().unwrap_or("")]);
        if let Some(effort) = request["effort"].as_str() {
            command.args(["--effort", effort]);
        }
        // Clear the environment, so that an API key cannot take precedence over the subscription.
        command
            .env_clear()
            .env("HOME", home)
            .env("TMPDIR", tmp)
            .env("PATH", "/usr/bin:/bin")
            .env("LANG", "en_US.UTF-8");
        command.envs(std::env::var_os("USER").map(|u| ("USER", u)));
        command.envs(ENVIRONMENT.iter().filter_map(|s| s.split_once('=')));
        // Must match the cache marker in `content`, because a longer lifetime cannot follow a
        // shorter one. By default, Claude Code uses one hour for subscriptions and five minutes
        // otherwise.
        command.env(
            if cache_lifetime(request) == "1h" {
                "ENABLE_PROMPT_CACHING_1H"
            } else {
                "FORCE_PROMPT_CACHING_5M"
            },
            "1",
        );
        command.current_dir("/var/empty").process_group(0);
        command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        let mut child = command
            .spawn()
            .map_err(|e| format!("start Claude Code: {e}"))?;
        let (mut stdin, stdout) = (
            child.stdin.take().ok_or("no input")?,
            child.stdout.take().ok_or("no output")?,
        );
        let (input, to_write) = channel::<String>();
        let (heard, lines) = channel();
        std::thread::spawn(move || to_write.iter().all(|l| writeln!(stdin, "{l}").is_ok()));
        std::thread::spawn(move || {
            for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                let _ = heard.send(line);
                wake();
            }
            drop(heard);
            wake();
        });
        Ok(Self {
            child,
            input,
            lines,
            waiting: HashMap::new(),
            billing_reported: false,
            _tmp: folder,
        })
    }

    /// Send a line, ignoring a closed input, which the next read reports.
    fn send(&self, v: &Value) {
        // If the process has exited, the next read reports it.
        let _ = self.input.send(v.to_string());
    }

    fn respond(&self, request: &Value, response: Value) {
        self.send(&json!({"type": "control_response",
            "response": {"subtype": "success", "request_id": request, "response": response}}));
    }

    /// Pass on the pending tool results, as far as they are available.
    fn send_tool_results(&mut self, results: &[(String, String)]) {
        for (id, content) in results {
            if let Some((request, message)) = self.waiting.remove(id) {
                self.reply_to_call(
                    &request,
                    &message,
                    json!({"content": [{"type": "text", "text": content}]}),
                );
            }
        }
    }

    /// The next message that has already been received, if any.
    fn queued(&self) -> Option<Value> {
        self.lines
            .try_recv()
            .ok()
            .map(|line| serde_json::from_str(&line).unwrap_or_default())
    }

    /// The next message, waiting until the deadline or until the user stops the thread.
    fn next(&self, deadline: Instant) -> Result<Value, String> {
        loop {
            match self.lines.try_recv() {
                Ok(line) => return Ok(serde_json::from_str(&line).unwrap_or_default()),
                Err(TryRecvError::Disconnected) => return Err(ENDED.to_string()),
                Err(TryRecvError::Empty) if is_cancelled() => {
                    return Err("stopped_by_owner: you stopped it during the response".to_string())
                }
                Err(TryRecvError::Empty) => {
                    match deadline.saturating_duration_since(Instant::now()) {
                        Duration::ZERO => {
                            return Err("Claude Code exceeded the timeout of the route".to_string())
                        }
                        left => sleep(left)?,
                    }
                }
            }
        }
    }

    /// Before anything is sent, verify that Claude Code would use a subscription.
    /// Return the reply, which also contains the models of the account.
    fn check_account(&self, tools: &Value, deadline: Instant) -> Result<Value, String> {
        let servers = if tools.is_array() {
            json!(["skein"])
        } else {
            json!([])
        };
        self.send(&json!({"type": "control_request", "request_id": "skein",
            "request": {"subtype": "initialize", "sdkMcpServers": servers}}));
        let reply = loop {
            match self.next(deadline) {
                Ok(v) if v["type"] == "control_response" => break v,
                // Claude Code may already ask for the tool list.
                Ok(v) => self.answer_about_tools(&v, tools),
                Err(e) if e == ENDED => {
                    return Err(
                        "Claude Code did not start; route.claude_code must be the program itself, not a script \
                                that starts it"
                            .to_string(),
                    )
                }
                Err(e) => return Err(e),
            }
        };
        let account = &reply["response"]["response"]["account"];
        let no_key = matches!(account["apiKeySource"].as_str(), None | Some("none"));
        let plan = account["subscriptionType"].as_str().unwrap_or("no plan");
        if !PLANS.contains(&plan) || account["apiProvider"] != "firstParty" || !no_key {
            let key = if no_key { "" } else { " and a key" };
            return Err(format!(
                "Claude Code reports {plan}{key}; Skein uses only {}, without a key; {SIGN_IN}",
                PLANS.join(", ")
            ));
        }
        Ok(reply["response"]["response"].clone())
    }

    /// Answer requests about the tools, except for actual tool calls.
    fn answer_about_tools(&self, v: &Value, tools: &Value) {
        let message = &v["request"]["message"];
        let result = match message["method"].as_str() {
            Some("initialize") => json!({"protocolVersion": message["params"]["protocolVersion"],
                "capabilities": {"tools": {}}, "serverInfo": {"name": "skein", "version": env!("CARGO_PKG_VERSION")}}),
            Some("tools/list") => json!({"tools": tools}),
            _ => json!({}),
        };
        if v["type"] == "control_request" {
            self.reply_to_call(&v["request_id"], &message["id"], result);
        }
    }

    fn reply_to_call(&self, request: &Value, id: &Value, result: Value) {
        self.respond(
            request,
            json!({"mcp_response": {"jsonrpc": "2.0", "id": id, "result": result}}),
        );
    }
}

/// The models that Claude Code offers for the user's subscription. No message is sent to a model.
pub fn offered_models(program: &str, timeout: Duration) -> Result<Vec<OfferedModel>, String> {
    check_lockout()?;
    let request = json!({"model": "sonnet"});
    let session = Session::start(program, &request)?;
    let reply = session.check_account(&request["tools"], Instant::now() + timeout)?;
    claude_models(&reply)
}

/// Perform one step: send the conversation or, within a turn, the pending tool results, and receive
/// one response. The session is kept only if a complete response is waiting for tool results.
pub fn step(
    kept: &mut Option<Session>,
    program: &str,
    request: &[u8],
    results: &[(String, String)],
    timeout: Duration,
    live: &mut Live,
) -> ModelReply {
    let deadline = Instant::now() + timeout;
    let request: Value = serde_json::from_slice(request).unwrap_or_default();
    let tools = &request["tools"];
    if is_cancelled() {
        return ModelReply::not_sent(
            "stopped_by_owner: you stopped it before anything was sent".to_string(),
        );
    }
    if let Err(shut) = check_lockout() {
        return ModelReply::not_sent(shut);
    }
    let mut session = match kept.take() {
        Some(session) => session,
        None => {
            let started = Session::start(program, &request)
                .and_then(|s| s.check_account(tools, deadline).map(|_| s))
                .map_err(ModelReply::not_sent);
            let session = match started {
                Ok(session) => session,
                Err(reply) => return reply,
            };
            session.send(&json!({"type": "user", "parent_tool_use_id": null,
                "message": {"role": "user", "content": request["content"]}}));
            session
        }
    };
    let mut reading = Reading::default();
    let mut read = reading.read(&mut session, tools, results, deadline, live);
    if read.is_ok() && !session.billing_reported {
        reading.unknown_cost = Some("payer_not_reported");
        read = Err("Claude Code did not report how this request is billed".to_string());
    }
    let waits = !reading.continued_by_itself;
    let reply = reading.finish(read);
    // Claude Code would reject these arguments itself, so Skein answers the call. The next step
    // then starts from the journal.
    let runs =
        |args: &str| serde_json::from_str(args).is_ok_and(|v: Value| v["command"].is_string());
    let clean = reply
        .tool_calls
        .iter()
        .all(|c| match c.function.name.as_str() {
            "exec" => runs(&c.function.arguments),
            subagents::NAME => subagents::read(&c.function.arguments).is_ok(),
            web::NAME => web::is_call(&c.function.arguments),
            search::NAME => search::is_call(&c.function.arguments),
            _ => false,
        });
    if reply.status == ReplyStatus::Completed && !reply.tool_calls.is_empty() && clean && waits {
        *kept = Some(session);
    }
    reply
}

/// A response that is being received.
#[derive(Default)]
struct Reading {
    raw: String,
    model: Option<String>,
    id: Option<String>,
    text: String,
    /// Tool calls by position in the response: ID, name and arguments.
    calls: BTreeMap<u64, [String; 3]>,
    stop: Option<String>,
    usage: serde_json::Map<String, Value>,
    whole: bool,
    /// Claude Code rejected a call and continued by itself, so it is not waiting for a result from
    /// Skein.
    continued_by_itself: bool,
    /// The thinking blocks, and the index of the last readable one.
    items: Vec<Value>,
    thinking: Option<usize>,
    /// The HTTP status of a refusal by the provider, if any.
    http: Option<u16>,
    /// Why the request may not have been covered by the subscription.
    unknown_cost: Option<&'static str>,
}

impl Reading {
    /// Read messages until the response is complete or fails, and pass on tool results as they
    /// become available.
    fn read(
        &mut self,
        session: &mut Session,
        tools: &Value,
        results: &[(String, String)],
        deadline: Instant,
        live: &mut Live,
    ) -> Result<(), String> {
        loop {
            // Process all messages received so far before sending the results that let it continue.
            let value = match session.queued() {
                Some(value) => value,
                // The billing status is reported right after the response, and must be known before
                // a command runs.
                None if self.whole && !self.calls.is_empty() => {
                    let wait =
                        Duration::from_millis(if session.billing_reported { 500 } else { 5000 });
                    match session.next(deadline.min(Instant::now() + wait)) {
                        Ok(value) => value,
                        Err(_) => return Ok(()),
                    }
                }
                None => {
                    session.send_tool_results(results);
                    session.next(deadline)?
                }
            };
            match value["type"].as_str().unwrap_or_default() {
                // Claude Code has started another request that Skein did not ask for. This response
                // is complete, so the process is terminated here.
                "stream_event" if self.whole && !self.calls.is_empty() => {
                    self.continued_by_itself = true;
                    return Ok(());
                }
                "stream_event" => {
                    let line = format!("data: {}\n", value["event"]);
                    live.process_line(line.as_bytes());
                    self.raw += &line;
                    self.event(&value["event"], &names(tools))?;
                }
                "control_request" => {
                    let call = &value["request"]["message"];
                    if call["method"] != "tools/call" {
                        session.answer_about_tools(&value, tools);
                        continue;
                    }
                    let id = call["params"]["_meta"]["claudecode/toolUseId"]
                        .as_str()
                        .unwrap_or_default();
                    session.waiting.insert(
                        id.to_string(),
                        (value["request_id"].clone(), call["id"].clone()),
                    );
                }
                "system" if value["subtype"] == "init" => {
                    let mut has: Vec<&str> = value["tools"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .filter_map(Value::as_str)
                        .collect();
                    let mut own = names(tools);
                    has.sort_unstable();
                    own.sort_unstable();
                    if !value["tools"].is_array() || has != own {
                        return Err(format!(
                            "Claude Code has tools that Skein didn't provide: {}",
                            value["tools"]
                        ));
                    }
                }
                // Compaction is disabled. If it happened anyway, the model would no longer have the
                // context recorded in the journal.
                "system" if value["subtype"] == "compact_boundary" => {
                    return Err(
                        "Claude Code compacted the conversation, which Skein doesn't allow".into(),
                    )
                }
                "rate_limit_event" => {
                    session.billing_reported = true;
                    self.check_billing(&value["rate_limit_info"])?;
                    if self.whole && !self.calls.is_empty() {
                        return Ok(());
                    }
                }
                "result" if self.whole => return Ok(()),
                "result" => {
                    self.http = value["api_error_status"]
                        .as_u64()
                        .and_then(|n| u16::try_from(n).ok());
                    let why: String = value["result"]
                        .as_str()
                        .unwrap_or("no reason given")
                        .chars()
                        .take(400)
                        .collect();
                    let help = if matches!(self.http, Some(401 | 403)) {
                        format!("; {SIGN_IN}")
                    } else {
                        String::new()
                    };
                    return Err(format!("Claude Code: {why}{help}"));
                }
                "" => return Err("Claude Code sent an invalid message".to_string()),
                _ => {}
            }
        }
    }

    /// Extra usage costs money. The user confirmed that it is turned off, and this verifies it from
    /// the provider's report.
    fn check_billing(&mut self, info: &Value) -> Result<(), String> {
        let paid = info["isUsingOverage"] == true
            || info["overageInUse"] == true
            || info["rateLimitType"] == "overage";
        self.unknown_cost = paid.then_some("extra_usage");
        let on = matches!(
            info["overageStatus"].as_str(),
            Some("allowed" | "allowed_warning")
        );
        if paid || on {
            let file = lockout_file()?;
            let kept = std::fs::write(
                &file,
                "Extra usage was on. Delete this file once it is off.\n",
            );
            let kept = kept.map_or_else(
                |e| format!(" (failed to record this: {e})"),
                |()| String::new(),
            );
            let paid = if paid {
                " and may have been charged for this request"
            } else {
                ""
            };
            return Err(format!(
                "extra usage is on for this Claude account{paid}; {}{kept}",
                how_to_open(&file)
            ));
        }
        Ok(())
    }

    /// Apply one stream event. `tools`: the tools provided by Skein.
    fn event(&mut self, e: &Value, tools: &[String]) -> Result<(), String> {
        let text = |v: &Value| v.as_str().unwrap_or_default().to_string();
        let usage = if e["type"] == "message_start" {
            &e["message"]["usage"]
        } else {
            &e["usage"]
        };
        let counts = usage
            .as_object()
            .into_iter()
            .flatten()
            .filter(|(_, v)| !v.is_null());
        self.usage
            .extend(counts.map(|(k, v)| (k.clone(), v.clone())));
        let at = e["index"].as_u64().unwrap_or_default();
        match e["type"].as_str().unwrap_or_default() {
            "message_start" if self.model.is_some() => {
                return Err("received a second response to one request".to_string())
            }
            "message_start" => {
                self.model = Some(text(&e["message"]["model"]));
                self.id = Some(text(&e["message"]["id"]));
            }
            "content_block_start" => {
                match e["content_block"]["type"].as_str().unwrap_or_default() {
                    "text" if !self.text.is_empty() => self.text += "\n\n",
                    "text" => {}
                    // Without the signature, because the reasoning is never returned.
                    "thinking" => {
                        self.thinking = Some(self.items.len());
                        self.items.push(json!({"type": "thinking", "thinking": text(&e["content_block"]["thinking"])}));
                    }
                    "redacted_thinking" => self.items.push(json!({"type": "redacted_thinking"})),
                    "tool_use" => {
                        let name = text(&e["content_block"]["name"]);
                        self.continued_by_itself |= !tools.contains(&name);
                        let name = name
                            .strip_prefix(TOOL_PREFIX)
                            .map_or(name.clone(), str::to_string);
                        self.calls
                            .insert(at, [text(&e["content_block"]["id"]), name, String::new()]);
                    }
                    other => return Err(format!("unsupported content {other:?}")),
                }
            }
            "content_block_delta" => {
                self.text += e["delta"]["text"].as_str().unwrap_or_default();
                if let (Some(at), Some(more)) = (self.thinking, e["delta"]["thinking"].as_str()) {
                    if let Value::String(all) = &mut self.items[at]["thinking"] {
                        all.push_str(more);
                    }
                }
                if let Some(call) = self.calls.get_mut(&at) {
                    call[2] += e["delta"]["partial_json"].as_str().unwrap_or_default();
                }
            }
            "message_delta" => self.stop = e["delta"]["stop_reason"].as_str().map(str::to_string),
            "message_stop" => match self.stop.as_deref() {
                Some("end_turn" | "tool_use" | "stop_sequence") => self.whole = true,
                other => {
                    return Err(format!(
                        "the response is incomplete: {}",
                        other.unwrap_or("no reason given")
                    ))
                }
            },
            _ => {}
        }
        Ok(())
    }

    /// The reply from the state collected so far, with the read error if the response failed.
    fn finish(self, read: Result<(), String>) -> ModelReply {
        let calls: Vec<Value> = self
            .calls
            .values()
            .map(|[id, name, args]| {
                let args = if args.is_empty() { "{}" } else { args };
                json!({"id": id, "type": "function", "function": {"name": name, "arguments": args}})
            })
            .collect();
        let is_stopped = read.as_ref().is_err_and(|e| stopped_by_user(e));
        let empty = self.text.is_empty() && calls.is_empty();
        let calls = read
            .and_then(|()| parse_tool_calls_value(Some(&Value::Array(calls))))
            .and_then(|calls| {
                if empty {
                    Err("the response is empty".to_string())
                } else {
                    Ok(calls)
                }
            });
        let status = match (&calls, self.http) {
            (Ok(_), _) => ReplyStatus::Completed,
            (_, Some(_)) => ReplyStatus::Refused,
            _ if (self.whole || self.stop.is_some()) && !is_stopped => ReplyStatus::Failed,
            _ if self.model.is_some() => ReplyStatus::Incomplete,
            _ => ReplyStatus::NoReply,
        };
        let billing = match self.unknown_cost {
            Some(why) => BillingOutcome::Unknown {
                reason: why.to_string(),
                reported_cost_picos: None,
            },
            None => BillingOutcome::NotMetered,
        };
        let count = |key: &str| self.usage.get(key).and_then(Value::as_u64);
        let (cached, written) = (
            count("cache_read_input_tokens"),
            count("cache_creation_input_tokens"),
        );
        let (tool_calls, error) =
            calls.map_or_else(|e| (Vec::new(), Some(e)), |calls| (calls, None));
        ModelReply {
            http_status: self.http,
            response_model: self.model,
            response_id: self.id,
            prompt_tokens: count("input_tokens")
                .map(|n| n + cached.unwrap_or(0) + written.unwrap_or(0)),
            cached_tokens: cached,
            cache_write_tokens: written,
            completion_tokens: count("output_tokens"),
            reasoning_tokens: self
                .usage
                .get("output_tokens_details")
                .and_then(|d| d["thinking_tokens"].as_u64()),
            text: self.text,
            tool_calls,
            items: self.items,
            raw: self.raw,
            error,
            ..ModelReply::without_reply(status, billing, String::new())
        }
    }
}
