//! Default thread names, derived from the first significant words of the question. This file is also compiled
//! into the application, which displays the name before the question is sent.

/// Common words that are skipped.
pub const SKIP: &[&str] = &[
    "the", "a", "an", "and", "or", "of", "to", "in", "on", "for", "me", "my", "please", "can",
    "you", "is", "are", "it", "this", "that", "with", "what", "how", "why", "find", "out", "where",
    "when", "who", "which", "do", "does", "did", "we", "i", "us", "our", "be", "was", "were",
    "should", "would", "could", "there", "then", "them", "they", "have", "has", "if", "so", "at",
    "by", "from", "into", "about", "look", "does", "else", "just", "show", "tell", "write", "some",
    "these", "those", "what", "will", "been", "here",
];

/// Convert to lowercase letters, digits and hyphens, because the result is used as a directory name.
pub fn slug(text: &str, max: usize) -> String {
    let text = text.to_lowercase();
    let words: Vec<&str> = text
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty() && w.is_ascii())
        .collect();
    let good: Vec<&str> = words
        .iter()
        .copied()
        .filter(|w| !SKIP.contains(w))
        .collect();
    let pick = if good.is_empty() { words } else { good };
    let mut out = String::new();
    for w in pick.into_iter().take(3) {
        if out.len() + 1 + w.len() > max && !out.is_empty() {
            break;
        }
        if !out.is_empty() {
            out.push('-');
        }
        out += &w[..w.len().min(max)];
    }
    if out.is_empty() {
        "untitled".into()
    } else {
        out
    }
}
