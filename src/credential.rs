//! Reads API keys from private files.
//!
//! Keys are never read from environment variables, because child processes inherit them and they
//! are easily disclosed by accident.

use crate::durability::{durable_sync_dir, durable_sync_file};
use std::fs::{File, OpenOptions};
use std::io::Read;
use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
use std::path::Path;

/// Larger than any key or token.
const MAX_BYTES: u64 = 64 * 1024;

/// Formats an error about a credential file. The message contains the path but never the content.
pub(crate) fn bad(path: &str, why: &str) -> String {
    format!("credential_file {path:?}: {why}")
}

/// Read a file that only its owner can access. Error messages contain the path but never the
/// content.
pub(crate) fn read_private(path: &str) -> Result<String, String> {
    let bad = |why: &str| bad(path, why);
    // Without O_NONBLOCK, opening a named pipe would block before it could be rejected. O_NOFOLLOW
    // makes the ownership and permission checks apply to the file that is actually read.
    let file: File = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK | libc::O_CLOEXEC)
        .open(path)
        .map_err(|e| bad(&e.to_string()))?;
    let meta = file.metadata().map_err(|e| bad(&e.to_string()))?;
    if !meta.is_file() {
        return Err(bad("not a regular file"));
    }
    // SAFETY: `geteuid` has no preconditions and does not fail.
    if meta.uid() != unsafe { libc::geteuid() } {
        return Err(bad("belongs to another user"));
    }
    if meta.mode() & 0o077 != 0 {
        return Err(bad("accessible to other users; run chmod 600"));
    }
    let mut text = String::new();
    file.take(MAX_BYTES + 1)
        .read_to_string(&mut text)
        .map_err(|e| bad(&e.to_string()))?;
    if text.len() as u64 > MAX_BYTES {
        return Err(bad("too large"));
    }
    Ok(text)
}

/// Whether a key is long enough and contains no characters that JSON would escape. Otherwise, the
/// check that a response does not contain the key would be unreliable.
pub(crate) fn is_plain(key: &str) -> bool {
    key.len() >= 8
        && key
            .bytes()
            .all(|b| b.is_ascii_graphic() && b != b'"' && b != b'\\')
}

/// The length of the suffix of a text that could be the beginning of the key, so that no part of a
/// key is written. Matches of up to three characters are ignored.
pub(crate) fn begun(text: &str, key: &str) -> usize {
    (4..key.len())
        .rev()
        .find(|&n| text.as_bytes().ends_with(&key.as_bytes()[..n]))
        .unwrap_or(0)
}

/// The length of the part of an interrupted text that can be stored: nothing if it contains the key,
/// and otherwise everything before a possible beginning of the key. White space is ignored, because
/// a key can be divided between two parts of a response.
pub(crate) fn safe_length(text: &str, key: &str) -> usize {
    let compact: String = text.chars().filter(|c| !c.is_whitespace()).collect();
    if compact.contains(key) {
        return 0;
    }
    let Some(last) = begun(&compact, key).checked_sub(1) else {
        return text.len();
    };
    let mut from_end = text.char_indices().rev().filter(|c| !c.1.is_whitespace());
    from_end.nth(last).map_or(0, |(start, _)| start)
}

/// Save a key in the file to which a route refers, replacing an existing one. The key is durable on
/// disk when this returns.
pub fn save_key(path: &str, key: &str) -> Result<(), String> {
    use std::io::Write;
    if !is_plain(key) {
        return Err(
            "not a valid key: expected at least 8 characters without spaces or quotes".to_string(),
        );
    }
    let new = format!("{path}.new");
    let write = || {
        // An earlier save may have been interrupted before the rename.
        let _ = std::fs::remove_file(&new);
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&new)?;
        writeln!(file, "{key}")?;
        durable_sync_file(&file)?;
        std::fs::rename(&new, path)?;
        durable_sync_dir(Path::new(path).parent().unwrap_or(Path::new("/"))).map(|_| ())
    };
    write().map_err(|e| bad(path, &e.to_string()))
}

/// Read the key of a metered or local route. The file must contain nothing else.
pub fn read_key(path: &str) -> Result<String, String> {
    let text = read_private(path)?;
    let key = text.trim();
    if !is_plain(key) {
        return Err(bad(
            path,
            "must contain a single key of at least 8 characters and nothing else",
        ));
    }
    Ok(key.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn interrupted_text_is_stored_without_any_part_of_the_key() {
        let key = "sk-planted-key-0123456789";
        for (text, stored) in [
            ("Nothing here.\n", "Nothing here.\n"),
            ("It is sk-planted-k", "It is "),
            ("It is sk-planted-k\n", "It is "),
            ("It is sk-planted-\n\nkey-01", "It is "),
            ("It is sk-planted-\n\nkey-0123456789, ok", ""),
            ("ä sk-planted-kn", "ä sk-planted-kn"),
        ] {
            assert_eq!(&text[..safe_length(text, key)], stored, "{text:?}");
        }
    }
}
