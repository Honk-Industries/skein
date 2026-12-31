//! Reads and renews the stored ChatGPT sign-in.
//!
//! The file is created by the sign-in program. Skein renews an expired access token immediately
//! before a request that needs it, never on a timer. OpenAI replaces the refresh token with every
//! use. Therefore, a renewal whose result is unknown is not repeated, because the old token may
//! already have been used.

use super::http::{client, reply_object};
use crate::config::is_loopback_base_url;
use crate::credential::{bad, is_plain, read_private};
use crate::durability::{durable_sync_dir, durable_sync_file, ExclusiveLock};
use serde_json::{json, Map, Value};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const TOKEN_URL: &str = "https://auth.openai.com/api/accounts/oauth/token";
/// The only service address at which a subscription can be used.
const RESOURCE: &str = "https://api.openai.com/v1";
/// Set before a renewal request is sent, and removed after its result has been saved.
const STARTED: &str = "renewal_started";
const TIMEOUT: Duration = Duration::from_secs(30);

/// The address for renewing the sign-in of a route. For the loopback routes used by tests, it is on
/// this computer.
pub fn token_url(base_url: &str) -> Result<String, String> {
    match base_url.trim_end_matches('/') {
        RESOURCE => Ok(TOKEN_URL.to_string()),
        local if is_loopback_base_url(local) => Ok(format!("{local}/oauth/token")),
        _ => Err(format!("a subscription can only be used at {RESOURCE}")),
    }
}

pub(super) fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// Read and validate a stored sign-in. Each rejection names the corrective action: sign in again.
pub(super) fn load(path: &str) -> Result<Map<String, Value>, String> {
    let record: Map<String, Value> = serde_json::from_str(&read_private(path)?)
        .map_err(|_| bad(path, "not a saved ChatGPT sign-in"))?;
    if !record
        .get("access_token")
        .and_then(Value::as_str)
        .is_some_and(is_plain)
        || !record.get("expires_at").is_some_and(Value::is_u64)
    {
        return Err(bad(
            path,
            "contains no usable ChatGPT sign-in; sign in again with: skein login chatgpt",
        ));
    }
    Ok(record)
}

/// Read a sign-in record while a sign-in attempt may be incomplete. A host-only record is valid
/// input for another attempt, but it is not usable for a request or renewal.
pub(super) fn load_sign_in(path: &str) -> Result<Map<String, Value>, String> {
    serde_json::from_str(&read_private(path)?).map_err(|_| bad(path, "not a saved ChatGPT sign-in"))
}

/// The access token, if it remains valid for the required time.
fn valid_token(record: &Map<String, Value>, needed_for: Duration) -> Option<String> {
    valid_token_at(record, needed_for, now())
}

/// The access token, if it remains valid for the required time at `at`.
fn valid_token_at(record: &Map<String, Value>, needed_for: Duration, at: u64) -> Option<String> {
    let lasts = record["expires_at"].as_u64()? > at + needed_for.as_secs();
    lasts
        .then(|| record["access_token"].as_str().map(str::to_string))
        .flatten()
}

/// Check that a stored sign-in can be used locally, without renewing it. This verifies the file's
/// private permissions, valid JSON and tokens, that no earlier renewal was interrupted, and that an
/// expired access token still has a refresh token.
pub fn check_stored_readiness(path: &str) -> Result<(), String> {
    let record = load(path)?;
    if record.contains_key(STARTED) {
        return Err(bad(
            path,
            "a previous renewal was not completed, so its token may no longer be valid; sign in again with: skein login chatgpt",
        ));
    }
    if valid_token(&record, Duration::ZERO).is_none()
        && !record
            .get("refresh_token")
            .and_then(Value::as_str)
            .is_some_and(is_plain)
    {
        return Err(bad(
            path,
            "the ChatGPT sign-in has expired; sign in again with: skein login chatgpt",
        ));
    }
    Ok(())
}

/// The access token, or `None` if it has to be renewed first. An incomplete renewal is irrelevant
/// as long as the access token is valid, because using it does not involve the refresh token.
pub fn read_token(path: &str, needed_for: Duration) -> Result<Option<String>, String> {
    Ok(valid_token(&load(path)?, needed_for))
}

/// Replace the file atomically. The caller must hold the lock.
pub(super) fn save(path: &str, record: &Map<String, Value>) -> Result<(), String> {
    let temporary = format!("{path}.new");
    let write = || {
        // The temporary file exists only after a crash. It is recreated to ensure correct
        // permissions.
        match fs::remove_file(&temporary) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e),
            _ => {}
        }
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&temporary)?;
        file.write_all(&serde_json::to_vec_pretty(record)?)?;
        durable_sync_file(&file)?;
        fs::rename(&temporary, path)?;
        durable_sync_dir(Path::new(path).parent().unwrap_or(Path::new("/"))).map(|_| ())
    };
    write().map_err(|e| bad(path, &format!("can't be saved: {e}")))
}

/// The result of a renewal. `sent` is false if another process had just renewed the sign-in.
pub struct Renewal {
    pub sent: bool,
    /// The access token, or the reason the renewal did not produce one.
    pub token: Result<String, String>,
}

/// Renew an expired sign-in with a single request. If another process is already renewing it, wait
/// for the result.
pub fn renew(path: &str, url: &str, needed_for: Duration) -> Renewal {
    let mut sent = false;
    let token = try_renew(path, url, needed_for, &mut sent);
    Renewal { sent, token }
}

/// Renew under an exclusive lock, which makes a second process wait rather than renew the same
/// token twice. The `STARTED` marker is saved before the request is sent and removed only after its
/// result has been saved, so a marker found later shows that the outcome is unknown.
fn try_renew(path: &str, url: &str, needed: Duration, sent: &mut bool) -> Result<String, String> {
    let _held = ExclusiveLock::acquire(Path::new(&format!("{path}.lock")))
        .map_err(|e| bad(path, &format!("can't be locked: {e}")))?;
    let mut record = load(path)?;
    if let Some(token) = valid_token(&record, needed) {
        return Ok(token);
    }
    if record.contains_key(STARTED) {
        return Err(bad(
            path,
            "a previous renewal was not completed, so its token may no longer be valid; sign in again with: skein login chatgpt",
        ));
    }
    let text = |key: &str| record.get(key).and_then(Value::as_str).map(str::to_string);
    let (Some(refresh_token), Some(client_id)) = (text("refresh_token"), text("client_id")) else {
        return Err(bad(
            path,
            "the ChatGPT sign-in has expired; sign in again with: skein login chatgpt",
        ));
    };
    record.insert(STARTED.to_string(), json!(now()));
    save(path, &record)?;

    *sent = true;
    let form = [
        ("grant_type", "refresh_token"),
        ("client_id", &client_id),
        ("refresh_token", &refresh_token),
        ("resource", RESOURCE),
    ];
    let answer = client()
        .post(url)
        .timeout(TIMEOUT)
        .set("User-Agent", concat!("skein/", env!("CARGO_PKG_VERSION")))
        .send_form(&form);
    let (status, body) = match answer {
        Ok(r) | Err(ureq::Error::Status(_, r)) => {
            (r.status(), r.into_string().map_err(|_| unknown(path))?)
        }
        Err(ureq::Error::Transport(t)) => {
            use ureq::ErrorKind::{ConnectionFailed, Dns};
            if !matches!(t.kind(), ConnectionFailed | Dns) {
                return Err(unknown(path));
            }
            *sent = false;
            record.remove(STARTED);
            save(path, &record)?;
            return Err(
                "could not reach OpenAI to renew the sign-in; nothing was sent".to_string(),
            );
        }
    };
    if !(200..300).contains(&status) {
        let code = error_code(&body);
        // Only 429 and 503 mean that the request was not processed. After any other failure, such
        // as a gateway error, the token may have been used.
        let not_processed = matches!(status, 429 | 503);
        let refused = matches!(status, 400 | 401 | 403);
        if !not_processed && !refused {
            return Err(format!("{} ({status}, {code})", unknown(path)));
        }
        record.remove(STARTED);
        if refused {
            record.remove("refresh_token");
        }
        save(path, &record)?;
        return Err(if refused {
            format!("OpenAI rejected the renewal of the sign-in ({status}, {code}); sign in again with: skein login chatgpt")
        } else {
            format!("OpenAI is currently unable to renew the sign-in ({status}, {code}); try again later")
        });
    }

    let new = reply_object(&body).map_err(|_| unknown(path))?;
    let plain = |key: &str| new[key].as_str().filter(|t| is_plain(t));
    let (Some(access), Some(refresh), Some(lifetime)) = (
        plain("access_token"),
        plain("refresh_token"),
        new["expires_in"].as_u64(),
    ) else {
        return Err(unknown(path));
    };
    record.insert("access_token".into(), json!(access));
    record.insert("refresh_token".into(), json!(refresh));
    record.insert("expires_at".into(), json!(now().saturating_add(lifetime)));
    record.remove(STARTED);
    save(path, &record)?;
    valid_token(&record, needed)
        .ok_or_else(|| "OpenAI returned a sign-in that expires too soon for a request".to_string())
}

fn unknown(path: &str) -> String {
    bad(path, "the result of the renewal is unknown, so its token may no longer be valid; sign in again with: skein login chatgpt")
}

/// The error code, if it has the expected format. The response body is never included, because it
/// could contain a token.
pub(super) fn error_code(body: &str) -> String {
    let value: Value = serde_json::from_str(body).unwrap_or(Value::Null);
    let code = value["error"]["code"]
        .as_str()
        .or(value["error"].as_str())
        .unwrap_or("");
    let like_a_code = (1..=64).contains(&code.len())
        && code.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_');
    if like_a_code { code } else { "no error code" }.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn token_must_outlast_the_needed_request_time() {
        let record = json!({"access_token": "access", "expires_at": 103});
        let record = record.as_object().unwrap();
        assert_eq!(
            valid_token_at(record, Duration::from_secs(2), 100).as_deref(),
            Some("access")
        );
        assert_eq!(
            valid_token_at(record, Duration::from_secs(2), 101),
            None,
            "a token with only the needed time left must be rejected"
        );
    }
}
