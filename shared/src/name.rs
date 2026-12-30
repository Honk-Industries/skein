//! Default thread names, derived from the first significant words of the question. The application
//! uses this shared crate to display the name before the question is sent.

/// Common words and conversational fillers skipped when deriving default thread names.
pub const SKIP: &[&str] = &[
    "the",
    "a",
    "an",
    "and",
    "or",
    "of",
    "to",
    "in",
    "on",
    "for",
    "me",
    "my",
    "please",
    "can",
    "you",
    "is",
    "are",
    "it",
    "this",
    "that",
    "with",
    "what",
    "how",
    "why",
    "find",
    "out",
    "where",
    "when",
    "who",
    "which",
    "do",
    "does",
    "did",
    "we",
    "i",
    "us",
    "our",
    "be",
    "was",
    "were",
    "should",
    "would",
    "could",
    "there",
    "then",
    "them",
    "they",
    "have",
    "has",
    "if",
    "so",
    "at",
    "by",
    "from",
    "into",
    "about",
    "look",
    "else",
    "just",
    "show",
    "tell",
    "write",
    "some",
    "these",
    "those",
    "will",
    "been",
    "here",
    "hey",
    "hi",
    "hello",
    "help",
    "want",
    "need",
    "let",
    "lets",
    "actually",
    "really",
    "also",
    "thanks",
    "thank",
    "check",
    "see",
    "try",
    "make",
    "get",
    "use",
    "using",
    "still",
    "maybe",
    "already",
    "basically",
    "quickly",
    "someone",
    "something",
    "anything",
    "everything",
];

/// Common source-file extensions and path prefixes skipped when substantive words exist.
const NOISE: &[&str] = &[
    "rs", "ts", "tsx", "js", "jsx", "py", "md", "json", "toml", "txt", "sh", "go", "rb", "yaml",
    "yml", "src",
];

/// Strip English apostrophe contractions (`let's` → `let`, `don't` → `don`) before tokenizing.
///
/// Without this step the `s` and `t` tails would look like separate single-letter words and would
/// have to be listed among the noise tokens, which would also discard genuine single-letter names
/// such as the `t` in `t/one`.
fn strip_contractions(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\'' || c == '\u{2019}' {
            let rest: String = chars.clone().take(3).collect();
            // Drop a suffix only at a word boundary: the character after it must be absent or
            // non-alphanumeric, so `let's` loses its `s` while a word that merely starts with the
            // same letters keeps them.
            let drop_len = ["re", "ve", "ll"]
                .iter()
                .find(|s| {
                    rest.starts_with(*s)
                        && rest
                            .chars()
                            .nth(s.len())
                            .is_none_or(|n| !n.is_alphanumeric())
                })
                .map(|s| s.len())
                .or_else(|| {
                    ["s", "t", "d", "m"]
                        .iter()
                        .find(|s| {
                            rest.starts_with(*s)
                                && rest.chars().nth(1).is_none_or(|n| !n.is_alphanumeric())
                        })
                        .map(|s| s.len())
                });
            if let Some(n) = drop_len {
                for _ in 0..n {
                    chars.next();
                }
                continue;
            }
        }
        out.push(c);
    }
    out
}

/// Convert to lowercase letters, digits and hyphens, for use as a directory name.
///
/// The result is never empty, because a thread directory needs a name even when the question holds
/// no usable words.
pub fn slug(text: &str, max: usize) -> String {
    let text = strip_contractions(&text.to_lowercase());
    let words: Vec<&str> = text
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty() && w.is_ascii())
        .collect();
    let mut good: Vec<&str> = words
        .iter()
        .copied()
        .filter(|w| !SKIP.contains(w) && !NOISE.contains(w))
        .collect();
    // Deduplicate adjacent identical tokens (for example `auth/auth.rs`).
    good.dedup();
    let pick = if good.is_empty() { words } else { good };
    let mut out = String::new();
    // Words are ASCII, so cutting at `max` bytes cannot split a character.
    for word in pick.into_iter().take(3) {
        if out.len() + 1 + word.len() > max && !out.is_empty() {
            break;
        }
        if !out.is_empty() {
            out.push('-');
        }
        out += &word[..word.len().min(max)];
    }
    if out.is_empty() {
        "untitled".into()
    } else {
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slug_strips_conversational_fillers_and_file_extensions() {
        assert_eq!(
            slug(
                "Hey, can you check why auth_middleware.rs rejects empty bearer tokens?",
                24
            ),
            "auth-middleware-rejects"
        );
        assert_eq!(
            slug(
                "Please help me investigate the flaky retry timeout in router.rs",
                24
            ),
            "investigate-flaky-retry"
        );
        assert_eq!(
            slug(
                "Let's trace why background followers drop state updates",
                24
            ),
            "trace-background"
        );
        assert_eq!(slug("re-stored", 24), "re-stored");
        assert_eq!(slug("t/one", 24), "t-one");
    }

    #[test]
    fn slug_falls_back_cleanly_when_all_words_are_stop_words() {
        assert_eq!(slug("Please help me check it", 24), "please-help-me");
        assert_eq!(slug("...", 24), "untitled");
    }
}
