//! Reads API keys from private files.
//!
//! Keys are never read from environment variables, because child processes inherit them and they
//! are easily disclosed by accident.

use crate::durability::{durable_sync_dir, durable_sync_file};
use crate::page::plain;
use skein_shared::text::char_display_width;
use std::collections::VecDeque;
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

/// Finds the API key in text that arrives in pieces, before the text is displayed or stored.
///
/// The key is found wherever the text is divided, and also if characters that are invisible or only
/// separate text are inserted. Each character is examined once, and the comparison falls back as in
/// the Knuth-Morris-Pratt algorithm. The work is therefore linear in the length of the text, and the
/// memory is limited by the length of the key.
///
/// This protects against mistakes. A provider that encodes the key or inserts visible characters is
/// not detected.
pub(crate) struct KeyFilter {
    key: Vec<u8>,
    /// For each length of a match, the length of the next shorter one that ends at the same place.
    shorter: Vec<usize>,
    /// The positions of the characters that match the beginning of the key.
    matched: VecDeque<usize>,
    read: usize,
    found: bool,
    #[cfg(test)]
    operations: usize,
}

impl KeyFilter {
    /// Shorter matches are common in ordinary text and disclose almost nothing.
    const SHORTEST: usize = 4;

    /// `key` must not be empty and contains only visible ASCII characters, see `is_plain`.
    pub fn new(key: &str) -> Self {
        let key = key.as_bytes().to_vec();
        let mut shorter = vec![0; key.len()];
        let mut length = 0;
        for i in 1..key.len() {
            while length > 0 && key[i] != key[length] {
                length = shorter[length - 1];
            }
            length += usize::from(key[i] == key[length]);
            shorter[i] = length;
        }
        Self {
            key,
            shorter,
            matched: VecDeque::new(),
            read: 0,
            found: false,
            #[cfg(test)]
            operations: 0,
        }
    }

    /// Read the part of `text` that has been added since the last call. Returns the length of the
    /// part of the whole text that cannot belong to the key, or `None` if the text contains the key.
    pub fn read(&mut self, text: &str) -> Option<usize> {
        let new = text.get(self.read..).unwrap_or_default();
        for (at, c) in new.char_indices() {
            if self.found {
                break;
            }
            #[cfg(test)]
            {
                self.operations += 1;
            }
            if c.is_ascii_graphic() {
                self.compare(c as u8, self.read + at);
            } else if !c.is_whitespace() && plain(c).is_some() && char_display_width(c) > 0 {
                self.matched.clear();
            }
        }
        self.read = text.len();
        (!self.found).then(|| match self.matched.front() {
            Some(start) if self.matched.len() >= Self::SHORTEST => *start,
            _ => text.len(),
        })
    }

    fn compare(&mut self, c: u8, at: usize) {
        loop {
            #[cfg(test)]
            {
                self.operations += 1;
            }
            let length = self.matched.len();
            if self.key[length] == c {
                self.matched.push_back(at);
                self.found = self.matched.len() == self.key.len();
                return;
            }
            if length == 0 {
                return;
            }
            self.matched.drain(..length - self.shorter[length - 1]);
        }
    }

    /// Read a complete text that is unrelated to earlier ones. Returns the same as `read`.
    pub fn check(&mut self, text: &str) -> Option<usize> {
        self.matched.clear();
        (self.read, self.found) = (0, false);
        self.read(text)
    }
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

    const KEY: &str = "sk-planted-key-0123456789";

    #[test]
    fn key_is_found_however_the_text_is_divided() {
        for (text, expected) in [
            ("Nothing here.\n", Some("Nothing here.\n")),
            ("a sk-", Some("a sk-")),
            ("a sk-planted-k", Some("a ")),
            ("a sk-planted-k\n", Some("a ")),
            ("a sk-planted-\n\nkey-01", Some("a ")),
            ("a sk-sk-pl", Some("a sk-")),
            ("ä sk-planted-kn", Some("ä sk-planted-kn")),
            ("ä sk-plänted", Some("ä sk-plänted")),
            ("a sk-planted-key-0123456789", None),
            ("a sk-sk-planted-key-0123456789, ok", None),
            ("a s\tk-planted-\r\n\n key-\u{200b}0123456789, ok", None),
            (
                "a sk-planted\u{ad}-key\u{2060}-01234\u{2066}5678\u{e0001}9",
                None,
            ),
            ("s k - p l a n t e d - k e y - 0 1 2 3 4 5 6 7 8 9", None),
        ] {
            assert_eq!(
                KeyFilter::new(KEY).check(text).map(|n| &text[..n]),
                expected
            );
            // One character at a time, and for every division into two pieces.
            let ends = text.char_indices().map(|(i, c)| i + c.len_utf8());
            let mut single = KeyFilter::new(KEY);
            let (mut last, mut released) = (Some(0), 0);
            for end in ends {
                last = single.read(&text[..end]);
                released = released.max(last.unwrap_or(0));
                let mut two = KeyFilter::new(KEY);
                two.read(&text[..end]);
                assert_eq!(two.read(text).map(|n| &text[..n]), expected, "{end}");
            }
            assert_eq!(last.map(|n| &text[..n]), expected);
            // Nothing that has been released can be more than the first three characters.
            let compact: String = text[..released].split_whitespace().collect();
            assert!(
                expected.is_some() || !compact.contains(&KEY[..4]),
                "{compact}"
            );
        }
    }

    #[test]
    fn work_is_linear_and_memory_is_limited_by_the_key() {
        // Keys and texts that match for as long as possible before they differ.
        let same = format!("{}b", "a".repeat(200));
        let pairs = format!("{}c", "ab".repeat(100));
        let nested = format!("{0}c{0}d", "aab".repeat(30));
        let cases = [
            (same.as_str(), "aaaaa"),
            (&same, "a \n"),
            (&pairs, "abababa"),
            (&nested, "aabaabaab"),
            (&nested, "aabaabaac"),
            (KEY, "sk-planted-key-012345678"),
            (KEY, "sk-planted-key "),
            (KEY, "     "),
            (KEY, "\u{200b}\u{301}"),
            (KEY, "Ordinary words. "),
        ];
        for (key, piece) in cases {
            let operations = |pieces: usize| {
                let mut text = String::new();
                let mut filter = KeyFilter::new(key);
                for _ in 0..pieces {
                    text.push_str(piece);
                    assert!(filter.read(&text).is_some(), "{piece:?}");
                    assert!(filter.matched.len() < key.len());
                }
                // Each character is examined once, and each comparison that does not advance
                // shortens a match.
                let limit = 3 * text.chars().count();
                assert!(
                    filter.operations <= limit,
                    "{piece:?}: {}",
                    filter.operations
                );
                // The size of the pieces does not matter.
                let mut whole = KeyFilter::new(key);
                whole.read(&text);
                assert_eq!(whole.operations, filter.operations, "{piece:?}");
                filter.operations
            };
            let (once, eight_times) = (operations(2_000), operations(16_000));
            assert!(
                eight_times <= 8 * once + 8 * key.len(),
                "{piece:?}: {once} and {eight_times}"
            );
        }
    }
}
