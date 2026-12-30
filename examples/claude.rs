//! A mock of Claude Code for the tests. It implements the protocol of `claude -p` and sends
//! nothing. `.claude/script` in the home directory defines its responses. Its input is written to
//! `.claude/heard`.

use serde_json::{json, Value};
use std::io::Write;

fn main() {
    let home = std::path::PathBuf::from(std::env::var("HOME").unwrap());
    let script: Value =
        serde_json::from_slice(&std::fs::read(home.join(".claude/script")).unwrap()).unwrap();
    let mut heard = std::fs::File::options()
        .append(true)
        .create(true)
        .open(home.join(".claude/heard"))
        .unwrap();
    let env: Vec<String> = std::env::vars().map(|(k, _)| k).collect();
    writeln!(
        heard,
        "{}",
        json!({"pid": std::process::id(), "args": std::env::args().skip(1).collect::<Vec<_>>(), "env": env})
    )
    .unwrap();
    let mut lines = std::io::stdin().lines();
    let mut read = || -> Value {
        let line = lines
            .next()
            .map(Result::unwrap)
            .unwrap_or_else(|| std::process::exit(0));
        writeln!(heard, "{line}").unwrap();
        serde_json::from_str(&line).unwrap()
    };
    let say = |v: Value| println!("{v}");
    let id = read()["request_id"].clone();
    say(
        json!({"type": "control_response", "response": {"request_id": id, "subtype": "success",
        "response": {"account": script["account"], "models": script["models"]}}}),
    );
    let message = read();
    // On a subscription, Claude Code caches its own part of the prompt for an hour unless
    // configured otherwise. The provider rejects this after a part that is cached for five minutes.
    let blocks = message["message"]["content"].as_array().unwrap();
    if blocks.iter().any(|b| b["cache_control"]["ttl"] == "5m")
        && std::env::var_os("FORCE_PROMPT_CACHING_5M").is_none()
    {
        say(
            json!({"type": "result", "is_error": true, "api_error_status": 400, "result": "API Error: 400 \
            a ttl='1h' cache_control block must not come after a ttl='5m' cache_control block."}),
        );
        return;
    }
    // Report the tools it was given, unless the script specifies others.
    let args: Vec<String> = std::env::args().collect();
    let given = args
        .windows(2)
        .find(|w| w[0] == "--allowedTools")
        .map_or("", |w| &w[1]);
    let given: Vec<&str> = given.split(',').collect();
    let tools = Some(script["tools"].clone())
        .filter(|t| !t.is_null())
        .unwrap_or(json!(given));
    say(json!({"type": "system", "subtype": "init", "tools": tools}));
    // Continue where the previous process stopped.
    let at = home.join(".claude/at");
    let next = || std::fs::read_to_string(&at).map_or(0, |n| n.parse().unwrap());
    let from: usize = next();
    // A subagent's steps occur between two steps of the lead.
    while let Some((n, step)) = script["steps"].get(next()).map(|s| (next(), s)) {
        std::fs::write(&at, (n + 1).to_string()).unwrap();
        let event = |e: Value| say(json!({"type": "stream_event", "event": e}));
        if let Some(line) = step["line"].as_str() {
            println!("{line}");
            return;
        }
        if let Some(status) = step["refused"].as_u64() {
            say(
                json!({"type": "result", "is_error": true, "api_error_status": status, "result": step["why"]}),
            );
            return;
        }
        let model = step["model"].as_str().unwrap_or("claude-mock");
        if step["compacts"] == true {
            say(json!({"type": "system", "subtype": "compact_boundary"}));
        }
        event(
            json!({"type": "message_start", "message": {"id": "msg", "model": model,
            "usage": {"input_tokens": 10, "cache_read_input_tokens": 80, "cache_creation_input_tokens": 10}}}),
        );
        if let Some(thinking) = step["thinking"].as_str() {
            event(
                json!({"type": "content_block_start", "index": 0, "content_block": {"type": "thinking", "thinking": "", "signature": ""}}),
            );
            // The reasoning is only displayed. It is empty if Claude does not disclose it.
            for piece in thinking.split_inclusive(' ') {
                event(
                    json!({"type": "content_block_delta", "index": 0, "delta": {"type": "thinking_delta", "thinking": piece}}),
                );
            }
            event(
                json!({"type": "content_block_delta", "index": 0, "delta": {"type": "signature_delta", "signature": "opaque-signature"}}),
            );
        }
        if let Some(file) = step["try"].as_str() {
            // Actions that a modified or manipulated Claude Code might perform on its own.
            let ran = std::process::Command::new("/bin/ls")
                .output()
                .is_ok_and(|o| o.status.success());
            let wrote = std::fs::write(format!("{file}.new"), "x").is_ok();
            let text = format!(
                "ran {ran} read {} wrote {wrote}",
                std::fs::read(file).is_ok()
            );
            event(
                json!({"type": "content_block_start", "index": 0, "content_block": {"type": "text", "text": ""}}),
            );
            event(
                json!({"type": "content_block_delta", "index": 0, "delta": {"type": "text_delta", "text": text}}),
            );
        }
        if let Some(text) = step["text"].as_str() {
            event(
                json!({"type": "content_block_start", "index": 0, "content_block": {"type": "text", "text": ""}}),
            );
            event(
                json!({"type": "content_block_delta", "index": 0, "delta": {"type": "text_delta", "text": text}}),
            );
        }
        if step["hang"] == true {
            std::thread::sleep(std::time::Duration::from_secs(60));
        }
        let calls = step["calls"].as_array().cloned().unwrap_or_default();
        for (i, call) in calls.iter().enumerate() {
            let block = json!({"type": "tool_use", "id": format!("toolu_{n}_{i}"), "name": call["name"], "input": {}});
            event(json!({"type": "content_block_start", "index": i + 1, "content_block": block}));
            event(json!({"type": "content_block_delta", "index": i + 1,
                "delta": {"type": "input_json_delta", "partial_json": call["input"].to_string()}}));
        }
        let stop = step["stop"].as_str().unwrap_or(if calls.is_empty() {
            "end_turn"
        } else {
            "tool_use"
        });
        event(
            json!({"type": "message_delta", "delta": {"stop_reason": stop}, "usage": {"output_tokens": 5}}),
        );
        event(json!({"type": "message_stop"}));
        if step["hang"] == "before the result" {
            std::fs::write(home.join(".claude/hangs"), "").unwrap();
            std::thread::sleep(std::time::Duration::from_secs(60));
        }
        // The billing type is reported shortly after the first response, and later only if it
        // changes.
        let usage = match &step["usage"] {
            Value::Null if n == from => json!({"status": "allowed", "overageStatus": "rejected"}),
            usage => usage.clone(),
        };
        if usage.is_object() {
            std::thread::sleep(std::time::Duration::from_millis(100));
            say(json!({"type": "rate_limit_event", "rate_limit_info": usage}));
        }
        let knows = |c: &Value| match c["name"].as_str() {
            Some("mcp__skein__exec") => c["input"]["command"].is_string(),
            Some(name) => given.contains(&name) && c["input"]["subagents"].is_array(),
            None => false,
        };
        if !calls.iter().all(knows) {
            // Claude Code rejects such a call itself and immediately sends another request.
            event(
                json!({"type": "message_start", "message": {"id": "own", "model": model, "usage": {}}}),
            );
            read();
        }
        // One call at a time, as in Claude Code.
        for (i, call) in calls.iter().enumerate() {
            say(
                json!({"type": "control_request", "request_id": format!("r{i}"), "request": {"subtype": "mcp_message",
                "server_name": "skein", "message": {"jsonrpc": "2.0", "id": i, "method": "tools/call", "params":
                {"name": call["name"].as_str().unwrap().trim_start_matches("mcp__skein__"), "arguments": call["input"], "_meta": {"claudecode/toolUseId": format!("toolu_{n}_{i}")}}}}}),
            );
            read();
        }
        if calls.is_empty() {
            say(json!({"type": "result", "is_error": false, "result": "done"}));
            return;
        }
    }
}
