//! ChatGPT browser sign-in.
//!
//! The browser returns an authorization code to a loopback listener. Skein exchanges the code,
//! verifies the identity token, and saves the sign-in with the same record format, lock, and
//! durability rules that renewal uses.

use super::chatgpt_auth;
use super::http::client;
use crate::credential::is_plain;
use crate::durability::ExclusiveLock;
use ring::rand::{SecureRandom, SystemRandom};
use ring::signature::{RsaPublicKeyComponents, RSA_PKCS1_2048_8192_SHA256};
use serde_json::{json, Map, Value};
use std::collections::HashMap;
use std::fs::DirBuilder;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::os::unix::fs::DirBuilderExt;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc};
use std::thread;
use std::time::{Duration, Instant};

const ISSUER: &str = "https://auth.openai.com";
const AUTHORIZE: &str = "https://auth.openai.com/api/accounts/authorize";
const TOKEN: &str = "https://auth.openai.com/api/accounts/oauth/token";
const JWKS: &str = "https://auth.openai.com/.well-known/jwks.json";
const RESOURCE: &str = "https://api.openai.com/v1";
const PLAN_SCOPE: &str = "chatgpt.tokens.use.direct";
const SCOPES: &str =
    "openid profile email offline_access resource.invoke chatgpt.tokens.use.direct";
const NEW_CLIENT: &str = "dynamic_agent_client";
const CALLBACK: &str = "/auth/callback";
const WAIT_SECONDS: u64 = 300;
const MAX_REPLY: u64 = 1 << 20;
const TIMEOUT: Duration = Duration::from_secs(30);
const MAX_REQUEST: usize = 16 * 1024;

type CallbackReceiver = mpsc::Receiver<HashMap<String, String>>;

/// Sign in through the browser and save the result in `path`.
pub fn sign_in(path: &str) -> Result<Map<String, Value>, String> {
    let secrets = Secrets::random()?;
    sign_in_with(
        path,
        &secrets,
        open_in_browser,
        chatgpt_auth::now,
        Duration::from_secs(WAIT_SECONDS),
        &Endpoints::default(),
    )
}

/// The values that make one sign-in attempt unique. Tests supply fixed values so that their
/// loopback token endpoint can return a signed token for the expected nonce.
struct Secrets {
    state: String,
    nonce: String,
    verifier: String,
    host_id: String,
}

impl Secrets {
    fn random() -> Result<Self, String> {
        let random = SystemRandom::new();
        let mut host = [0u8; 16];
        random
            .fill(&mut host)
            .map_err(|_| "could not generate the sign-in values".to_string())?;
        host[6] = (host[6] & 0x0f) | 0x40;
        host[8] = (host[8] & 0x3f) | 0x80;
        let host_id = format!(
            "urn:uuid:{:02x}{:02x}{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}",
            host[0], host[1], host[2], host[3], host[4], host[5], host[6], host[7],
            host[8], host[9], host[10], host[11], host[12], host[13], host[14], host[15]
        );
        Ok(Self {
            state: random_url(&random)?,
            nonce: random_url(&random)?,
            verifier: random_url(&random)?,
            host_id,
        })
    }
}

fn random_url(random: &SystemRandom) -> Result<String, String> {
    let mut bytes = [0u8; 32];
    random
        .fill(&mut bytes)
        .map_err(|_| "could not generate the sign-in values".to_string())?;
    Ok(b64url(&bytes))
}

struct Endpoints<'a> {
    authorize: &'a str,
    token: &'a str,
    jwks: &'a str,
}

impl Default for Endpoints<'static> {
    fn default() -> Self {
        Self {
            authorize: AUTHORIZE,
            token: TOKEN,
            jwks: JWKS,
        }
    }
}

fn sign_in_with<F, C>(
    path: &str,
    secrets: &Secrets,
    open_browser: F,
    mut clock: C,
    wait: Duration,
    endpoints: &Endpoints<'_>,
) -> Result<Map<String, Value>, String>
where
    F: FnOnce(&str),
    C: FnMut() -> u64,
{
    ensure_private_parent(path)?;
    let old = {
        let _held = lock(path)?;
        let mut old = if Path::new(path).exists() {
            chatgpt_auth::load_sign_in(path)?
        } else {
            Map::new()
        };
        if !old.contains_key("ext_agent_host_id") {
            // Store this before the first attempt so OpenAI treats a later attempt as the same
            // host even if this one is interrupted.
            old.insert("ext_agent_host_id".into(), json!(secrets.host_id));
            chatgpt_auth::save(path, &old)?;
        }
        old
    };
    let known = old
        .get("client_id")
        .and_then(Value::as_str)
        .map(str::to_string);

    let (port, answer, stop) = start_callback_server(&secrets.state)?;
    let redirect = format!("http://127.0.0.1:{port}{CALLBACK}");
    let mut ask = vec![
        ("client_id", known.as_deref().unwrap_or(NEW_CLIENT)),
        (
            "ext_agent_host_id",
            old["ext_agent_host_id"].as_str().unwrap_or(""),
        ),
        ("response_type", "code"),
        ("redirect_uri", redirect.as_str()),
        ("scope", SCOPES),
        ("resource", RESOURCE),
        ("state", secrets.state.as_str()),
        ("nonce", secrets.nonce.as_str()),
        ("code_challenge_method", "S256"),
    ];
    let challenge = b64url(&sha256(secrets.verifier.as_bytes()));
    ask.push(("code_challenge", challenge.as_str()));
    let agent_hint = "Skein";
    if known.is_none() {
        ask.push(("agent_name_hint", agent_hint));
    }
    let address = format!("{}?{}", endpoints.authorize, form_encode(&ask));
    open_browser(&address);
    let answer = match answer.recv_timeout(wait) {
        Ok(answer) => answer,
        Err(mpsc::RecvTimeoutError::Timeout) => {
            stop.store(true, Ordering::SeqCst);
            return Err("timed out waiting for the browser".to_string());
        }
        Err(mpsc::RecvTimeoutError::Disconnected) => {
            stop.store(true, Ordering::SeqCst);
            return Err("the browser sign-in listener stopped".to_string());
        }
    };
    stop.store(true, Ordering::SeqCst);

    if answer.contains_key("error") || !answer.contains_key("code") {
        let body = serde_json::to_string(&answer).unwrap_or_else(|_| "{}".into());
        return Err(format!(
            "sign-in was not completed ({})",
            chatgpt_auth::error_code(&body)
        ));
    }
    let client_id = match answer.get("client_id") {
        Some(value) if value.is_empty() => None,
        Some(value) => Some(value.clone()),
        None => known.clone(),
    };
    let Some(client_id) = client_id.filter(|value| value != NEW_CLIENT) else {
        return Err("OpenAI did not issue a client id, so the registration is incomplete".into());
    };
    if let Some(known) = &known {
        if &client_id != known {
            return Err(
                "OpenAI answered for a different registration; the saved sign-in is unchanged"
                    .into(),
            );
        }
    }

    let code = answer.get("code").map(String::as_str).unwrap_or("");
    let form = [
        ("grant_type", "authorization_code"),
        ("client_id", client_id.as_str()),
        ("code", code),
        ("code_verifier", secrets.verifier.as_str()),
        ("redirect_uri", redirect.as_str()),
        ("resource", RESOURCE),
    ];
    let tokens = fetch(endpoints.token, Some(&form))?;
    let started = clock();
    let keys = fetch(endpoints.jwks, None)?;
    let verified_at = clock();
    let claims = verified_identity(
        tokens.get("id_token").and_then(Value::as_str),
        &keys,
        &client_id,
        &secrets.nonce,
        verified_at,
    )?;
    if let Some(_known) = &known {
        let old_subject = old.get("subject").and_then(Value::as_str);
        let subject = claims.get("sub").and_then(Value::as_str);
        if old_subject.is_some() && old_subject != subject {
            return Err(
                "a different ChatGPT account signed in; the saved sign-in is unchanged".into(),
            );
        }
    }
    let scopes: Vec<&str> = tokens
        .get("scope")
        .and_then(Value::as_str)
        .unwrap_or("")
        .split_whitespace()
        .collect();
    if !scopes.contains(&PLAN_SCOPE) {
        return Err(
            "signed in, but without permission to use your ChatGPT subscription; nothing was saved"
                .into(),
        );
    }
    let lifetime = tokens
        .get("expires_in")
        .and_then(Value::as_u64)
        .filter(|lifetime| *lifetime > 0);
    let access = tokens
        .get("access_token")
        .and_then(Value::as_str)
        .filter(|token| is_plain(token));
    let refresh = tokens
        .get("refresh_token")
        .and_then(Value::as_str)
        .filter(|token| is_plain(token));
    let (Some(lifetime), Some(access), Some(refresh)) = (lifetime, access, refresh) else {
        return Err("OpenAI's answer has no usable tokens".into());
    };
    let subject = claims
        .get("sub")
        .and_then(Value::as_str)
        .ok_or_else(|| "the identity token has the wrong subject".to_string())?;
    let record = json!({
        "issuer": ISSUER,
        "subject": subject,
        "email": claims.get("email").cloned().unwrap_or(Value::Null),
        "client_id": client_id,
        "ext_agent_host_id": old["ext_agent_host_id"],
        "scopes": scopes,
        "expires_at": started.saturating_add(lifetime),
        "access_token": access,
        "refresh_token": refresh,
    });
    let record: Map<String, Value> = record.as_object().cloned().unwrap_or_default();
    {
        let _held = lock(path)?;
        chatgpt_auth::save(path, &record)?;
    }
    Ok(record)
}

fn lock(path: &str) -> Result<ExclusiveLock, String> {
    ExclusiveLock::acquire(Path::new(&format!("{path}.lock")))
        .map_err(|error| format!("credential_file {path:?}: can't be locked: {error}"))
}

fn ensure_private_parent(path: &str) -> Result<(), String> {
    let parent = Path::new(path).parent().unwrap_or_else(|| Path::new("."));
    if parent.as_os_str().is_empty() {
        return Ok(());
    }
    DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(parent)
        .map_err(|error| format!("credential_file {path:?}: can't create its folder: {error}"))
}

fn open_in_browser(url: &str) {
    println!("Opening your browser to sign in to ChatGPT. Waiting for up to five minutes.");
    let program = if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    let opened = std::process::Command::new(program)
        .arg(url)
        .status()
        .is_ok_and(|status| status.success());
    if !opened {
        println!("Can't open a browser. Open this address manually:\n\n{url}\n");
    }
}

fn fetch(url: &str, form: Option<&[(&str, &str)]>) -> Result<Value, String> {
    let agent = client();
    let request = agent
        .post(url)
        .timeout(TIMEOUT)
        .set("Accept", "application/json")
        .set("User-Agent", "skein-login");
    let answer = match form {
        Some(form) => request.send_form(form),
        None => agent
            .get(url)
            .timeout(TIMEOUT)
            .set("Accept", "application/json")
            .set("User-Agent", "skein-login")
            .call(),
    };
    let (status, reply) = match answer {
        Ok(reply) | Err(ureq::Error::Status(_, reply)) => (reply.status(), reply),
        Err(ureq::Error::Transport(error)) => {
            return Err(format!(
                "could not reach {}: {error}",
                host_of(url).unwrap_or("OpenAI")
            ))
        }
    };
    let mut body = Vec::new();
    reply
        .into_reader()
        .take(MAX_REPLY)
        .read_to_end(&mut body)
        .map_err(|error| format!("could not read OpenAI's answer: {error}"))?;
    if !(200..300).contains(&status) {
        let code = chatgpt_auth::error_code(&String::from_utf8_lossy(&body));
        return Err(format!("OpenAI answered {status} ({code})"));
    }
    let value: Value =
        serde_json::from_slice(&body).map_err(|_| "OpenAI's answer was not JSON".to_string())?;
    if !value.is_object() {
        return Err("OpenAI's answer was not an object".into());
    }
    Ok(value)
}

fn host_of(url: &str) -> Option<&str> {
    let rest = url.split_once("://")?.1;
    Some(rest.split('/').next().unwrap_or(rest))
}

fn start_callback_server(
    expected_state: &str,
) -> Result<(u16, CallbackReceiver, Arc<AtomicBool>), String> {
    let listener = TcpListener::bind(("127.0.0.1", 0))
        .map_err(|error| format!("could not listen for the sign-in callback: {error}"))?;
    let port = listener
        .local_addr()
        .map_err(|error| format!("could not determine the sign-in callback port: {error}"))?
        .port();
    listener
        .set_nonblocking(true)
        .map_err(|error| format!("could not prepare the sign-in listener: {error}"))?;
    let (send, receive) = mpsc::channel();
    let stop = Arc::new(AtomicBool::new(false));
    let expected = expected_state.to_string();
    let stopped = Arc::clone(&stop);
    thread::spawn(move || {
        while !stopped.load(Ordering::SeqCst) {
            match listener.accept() {
                Ok((stream, _)) => {
                    let send = send.clone();
                    let expected = expected.clone();
                    let stopped = Arc::clone(&stopped);
                    thread::spawn(move || {
                        handle_callback(stream, &expected, &send, &stopped);
                    });
                }
                Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                    thread::sleep(Duration::from_millis(5));
                }
                Err(_) => break,
            }
        }
    });
    Ok((port, receive, stop))
}

fn handle_callback(
    mut stream: TcpStream,
    expected_state: &str,
    send: &mpsc::Sender<HashMap<String, String>>,
    stop: &AtomicBool,
) {
    let _ = stream.set_read_timeout(Some(Duration::from_millis(200)));
    let mut request = Vec::new();
    let mut chunk = [0u8; 1024];
    let began = Instant::now();
    while request.len() < MAX_REQUEST && began.elapsed() < Duration::from_secs(2) {
        match stream.read(&mut chunk) {
            Ok(0) => break,
            Ok(count) => {
                request.extend_from_slice(&chunk[..count]);
                if request.windows(4).any(|window| window == b"\r\n\r\n") {
                    break;
                }
            }
            Err(error)
                if error.kind() == std::io::ErrorKind::WouldBlock
                    || error.kind() == std::io::ErrorKind::TimedOut => {}
            Err(_) => break,
        }
        if stop.load(Ordering::SeqCst) {
            return;
        }
    }
    let first = String::from_utf8_lossy(&request)
        .lines()
        .next()
        .unwrap_or("")
        .to_string();
    let mut fields = first.split_whitespace();
    let method = fields.next().unwrap_or("");
    let target = fields.next().unwrap_or("");
    let (path, query) = target.split_once('?').unwrap_or((target, ""));
    let parameters = parse_query(query);
    let ours = method == "GET"
        && path == CALLBACK
        && parameters.as_ref().is_some_and(|parameters| {
            parameters.len() == query.split('&').filter(|p| !p.is_empty()).count()
        })
        && parameters.as_ref().is_some_and(|parameters| {
            parameters
                .get("state")
                .is_some_and(|state| constant_time_eq(state.as_bytes(), expected_state.as_bytes()))
        });
    let body = if ours {
        "Skein received the answer. You can close this tab."
    } else {
        "Not found."
    };
    let response = format!(
        "HTTP/1.1 {} {}\r\nContent-Type: text/plain; charset=utf-8\r\nCache-Control: no-store\r\nReferrer-Policy: no-referrer\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
        if ours { 200 } else { 404 },
        if ours { "OK" } else { "Not Found" },
        body.len(),
        body
    );
    let _ = stream.write_all(response.as_bytes());
    let _ = stream.flush();
    if ours {
        if let Some(parameters) = parameters {
            let _ = send.send(parameters);
        }
    }
}

fn parse_query(query: &str) -> Option<HashMap<String, String>> {
    let mut found = HashMap::new();
    if query.is_empty() {
        return Some(found);
    }
    for part in query.split('&') {
        let (key, value) = part.split_once('=').unwrap_or((part, ""));
        let key = percent_decode(key)?;
        let value = percent_decode(value)?;
        if found.insert(key, value).is_some() {
            return None;
        }
    }
    Some(found)
}

fn percent_decode(text: &str) -> Option<String> {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        match bytes[index] {
            b'+' => out.push(b' '),
            b'%' => {
                if index + 2 >= bytes.len() {
                    return None;
                }
                let high = hex(bytes[index + 1])?;
                let low = hex(bytes[index + 2])?;
                out.push(high << 4 | low);
                index += 2;
            }
            byte => out.push(byte),
        }
        index += 1;
    }
    String::from_utf8(out).ok()
}

fn constant_time_eq(left: &[u8], right: &[u8]) -> bool {
    if left.len() != right.len() {
        return false;
    }
    left.iter()
        .zip(right)
        .fold(0u8, |difference, (left, right)| difference | (left ^ right))
        == 0
}

fn hex(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

fn form_encode(fields: &[(&str, &str)]) -> String {
    fields
        .iter()
        .map(|(key, value)| format!("{}={}", percent_encode(key), percent_encode(value)))
        .collect::<Vec<_>>()
        .join("&")
}

fn percent_encode(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~') {
            out.push(byte as char);
        } else if byte == b' ' {
            out.push('+');
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

fn verified_identity(
    token: Option<&str>,
    keys: &Value,
    client_id: &str,
    nonce: &str,
    now: u64,
) -> Result<Map<String, Value>, String> {
    let invalid = || "the identity token's signature is not valid".to_string();
    let token = token.ok_or_else(invalid)?;
    let parts: Vec<&str> = token.split('.').collect();
    if parts.len() != 3 {
        return Err(invalid());
    }
    let (head, body, signature) = (parts[0], parts[1], parts[2]);
    let header: Value = serde_json::from_slice(&b64url_decode(head).map_err(|_| invalid())?)
        .map_err(|_| invalid())?;
    let header = header.as_object().ok_or_else(invalid)?;
    if header.get("alg").and_then(Value::as_str) != Some("RS256") {
        return Err(invalid());
    }
    let kid = header
        .get("kid")
        .and_then(Value::as_str)
        .ok_or_else(invalid)?;
    let matching: Vec<&Map<String, Value>> = keys
        .get("keys")
        .and_then(Value::as_array)
        .map(|keys| {
            keys.iter()
                .filter_map(Value::as_object)
                .filter(|key| {
                    key.get("kid").and_then(Value::as_str) == Some(kid)
                        && key.get("kty").and_then(Value::as_str) == Some("RSA")
                })
                .collect()
        })
        .unwrap_or_default();
    if matching.len() != 1 {
        return Err(invalid());
    }
    let key = matching[0];
    let n = key
        .get("n")
        .and_then(Value::as_str)
        .and_then(|value| b64url_decode(value).ok())
        .ok_or_else(invalid)?;
    let e = key
        .get("e")
        .and_then(Value::as_str)
        .and_then(|value| b64url_decode(value).ok())
        .ok_or_else(invalid)?;
    let n = trim_leading_zeroes(&n);
    let e = trim_leading_zeroes(&e);
    let signature = b64url_decode(signature).map_err(|_| invalid())?;
    if modulus_bits(n) < 2048
        || e.is_empty()
        || e[e.len() - 1] & 1 == 0
        || signature.len() != n.len()
    {
        return Err(invalid());
    }
    let signed = format!("{head}.{body}");
    RsaPublicKeyComponents { n, e }
        .verify(&RSA_PKCS1_2048_8192_SHA256, signed.as_bytes(), &signature)
        .map_err(|_| invalid())?;
    let claims: Value = serde_json::from_slice(&b64url_decode(body).map_err(|_| invalid())?)
        .map_err(|_| invalid())?;
    let claims = claims.as_object().ok_or_else(invalid)?;
    let audience = match claims.get("aud") {
        Some(Value::String(audience)) => vec![audience.as_str()],
        Some(Value::Array(audience)) => audience
            .iter()
            .map(|value| value.as_str())
            .collect::<Option<Vec<_>>>()
            .unwrap_or_default(),
        _ => Vec::new(),
    };
    let valid = [
        (
            claims.get("iss").and_then(Value::as_str) == Some(ISSUER),
            "issuer",
        ),
        (audience == [client_id], "audience"),
        (
            claims
                .get("exp")
                .is_some_and(|exp| expiry_is_valid(exp, now)),
            "expiry",
        ),
        (
            claims.get("nonce").and_then(Value::as_str) == Some(nonce),
            "nonce",
        ),
        (
            claims
                .get("sub")
                .and_then(Value::as_str)
                .is_some_and(|subject| !subject.is_empty()),
            "subject",
        ),
    ];
    for (ok, what) in valid {
        if !ok {
            return Err(format!("the identity token has the wrong {what}"));
        }
    }
    Ok(claims.clone())
}

fn expiry_is_valid(exp: &Value, now: u64) -> bool {
    if let Some(exp) = exp.as_i64() {
        return exp > now.saturating_sub(5) as i64;
    }
    if let Some(exp) = exp.as_u64() {
        return exp > now.saturating_sub(5);
    }
    if let Some(exp) = exp.as_f64() {
        return exp.is_finite() && (now as f64 - 5.0) < exp && exp < f64::INFINITY;
    }
    false
}

fn trim_leading_zeroes(bytes: &[u8]) -> &[u8] {
    let first = bytes
        .iter()
        .position(|byte| *byte != 0)
        .unwrap_or(bytes.len());
    &bytes[first..]
}

fn modulus_bits(bytes: &[u8]) -> usize {
    match bytes.iter().position(|byte| *byte != 0) {
        Some(index) => (bytes.len() - index - 1) * 8 + (8 - bytes[index].leading_zeros() as usize),
        None => 0,
    }
}

fn sha256(bytes: &[u8]) -> [u8; 32] {
    use sha2::{Digest, Sha256};
    Sha256::digest(bytes).into()
}

fn b64url(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for three in bytes.chunks(3) {
        let value = three
            .iter()
            .fold(0u32, |value, byte| value << 8 | u32::from(*byte))
            << (8 * (3 - three.len()));
        for index in 0..4 {
            if index <= three.len() {
                out.push(ALPHABET[(value >> (18 - 6 * index) & 63) as usize] as char);
            }
        }
    }
    out
}

fn b64url_decode(text: &str) -> Result<Vec<u8>, String> {
    let mut out = Vec::with_capacity(text.len() * 3 / 4);
    let bytes = text.as_bytes();
    if bytes.len() % 4 == 1 {
        return Err("not base64url".into());
    }
    let mut value = 0u32;
    let mut bits = 0u32;
    for byte in bytes {
        let digit = match byte {
            b'A'..=b'Z' => byte - b'A',
            b'a'..=b'z' => byte - b'a' + 26,
            b'0'..=b'9' => byte - b'0' + 52,
            b'-' => 62,
            b'_' => 63,
            _ => return Err("not base64url".into()),
        };
        value = value << 6 | u32::from(digit);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((value >> bits) as u8);
            value &= (1 << bits) - 1;
        }
    }
    if bits > 0 && value != 0 {
        return Err("not base64url".into());
    }
    if b64url(&out) != text {
        return Err("not base64url".into());
    }
    Ok(out)
}

#[cfg(test)]
mod tests;
