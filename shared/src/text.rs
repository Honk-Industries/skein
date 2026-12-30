//! Sanitizing untrusted text for terminal output.

/// Sanitize text that did not originate in Skein, for output to a terminal.
///
/// Control characters, line and paragraph separators and characters that change the text
/// direction become U+FFFD, so that text from a model, a file or a program cannot control the
/// terminal.
///
/// Newline and tab are kept, because they only affect layout within the text itself.
pub fn sanitize_text(text: &str) -> String {
    text.chars()
        .map(|c| match c {
            '\n' | '\t' => c,
            c if c.is_control() || matches!(c, '\u{61c}' | '\u{2028}' | '\u{2029}' | '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}') => '\u{fffd}',
            c => c,
        })
        .collect()
}

/// Sanitize text for use within one of Skein's own lines, so that it cannot start a new line.
///
/// Runs of whitespace are collapsed, and the result is limited to 2000 characters, so that
/// untrusted text cannot push Skein's own words off the line.
pub fn single_line(text: &str) -> String {
    sanitize_text(text)
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(2000)
        .collect()
}

/// The number of terminal cells that a character occupies.
pub fn char_display_width(c: char) -> usize {
    if c.is_control() {
        return 0;
    }
    // Combining marks, control-like format characters and variation selectors occupy no cells.
    if matches!(
        c,
        '\u{0300}'..='\u{036F}'
            | '\u{1AB0}'..='\u{1AFF}'
            | '\u{1DC0}'..='\u{1DFF}'
            | '\u{20D0}'..='\u{20FF}'
            | '\u{FE20}'..='\u{FE2F}'
            | '\u{200B}'..='\u{200F}'
            | '\u{FE00}'..='\u{FE0F}'
            | '\u{FEFF}'
    ) {
        return 0;
    }
    // East Asian wide and fullwidth blocks, and emoji.
    if matches!(
        c,
        '\u{1100}'..='\u{115F}'
            | '\u{2E80}'..='\u{A4CF}'
            | '\u{AC00}'..='\u{D7A3}'
            | '\u{F900}'..='\u{FAFF}'
            | '\u{FE10}'..='\u{FE6F}'
            | '\u{FF00}'..='\u{FF60}'
            | '\u{FFE0}'..='\u{FFE6}'
            | '\u{20000}'..='\u{3FFFD}'
            | '\u{1F300}'..='\u{1FAFF}'
    ) {
        return 2;
    }
    1
}

/// The number of terminal cells that a string occupies.
pub fn display_width(text: &str) -> usize {
    let mut total = 0;
    for c in text.chars() {
        total += char_display_width(c);
    }
    total
}

/// Pad text on the right with spaces to a display width.
pub fn pad_right(text: &str, width: usize) -> String {
    let current = display_width(text);
    if current >= width {
        return text.to_string();
    }
    let mut out = String::with_capacity(text.len() + width - current);
    out.push_str(text);
    for _ in current..width {
        out.push(' ');
    }
    out
}

/// Pad text on the left with spaces to a display width.
pub fn pad_left(text: &str, width: usize) -> String {
    let current = display_width(text);
    if current >= width {
        return text.to_string();
    }
    let mut out = String::with_capacity(text.len() + width - current);
    for _ in current..width {
        out.push(' ');
    }
    out.push_str(text);
    out
}

/// Truncate text to at most `max` display cells, with a trailing ellipsis when shortened.
pub fn truncate_width(text: &str, max: usize) -> String {
    if display_width(text) <= max {
        return text.to_string();
    }
    if max == 0 {
        return String::new();
    }
    // Reserve one cell for the ellipsis.
    let limit = max - 1;
    let mut out = String::new();
    let mut used = 0;
    for c in text.chars() {
        let width = char_display_width(c);
        if used + width > limit {
            break;
        }
        out.push(c);
        used += width;
    }
    out.push('…');
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn display_width_counts_cells_not_bytes() {
        assert_eq!(char_display_width('a'), 1);
        assert_eq!(display_width("hello"), 5);
        assert_eq!(display_width("·"), 1);
        assert_eq!(display_width("…"), 1);
        assert_eq!(display_width("—"), 1);
        assert_eq!(display_width("●"), 1);
        assert_eq!(display_width("×"), 1);
        assert_eq!(display_width("你好"), 4);
        assert_eq!(display_width("e\u{0301}"), 1);
        assert_eq!(display_width("a\u{200B}b"), 2);
        assert_eq!(display_width("\u{1F600}"), 2);
    }

    #[test]
    fn padding_uses_display_width() {
        assert_eq!(pad_right("abc", 5), "abc  ");
        assert_eq!(pad_right("你好", 5), "你好 ");
        assert_eq!(pad_left("abc", 5), "  abc");
        assert_eq!(pad_left("你好", 5), " 你好");
        assert_eq!(pad_right("abcdef", 3), "abcdef");
        assert_eq!(pad_left("abcdef", 3), "abcdef");
    }

    #[test]
    fn truncation_adds_an_ellipsis_within_the_width() {
        assert_eq!(truncate_width("hello", 10), "hello");
        assert_eq!(truncate_width("hello", 5), "hello");
        assert_eq!(truncate_width("hello world", 8), "hello w…");
        assert_eq!(truncate_width("你好世界", 5), "你好…");
        assert_eq!(truncate_width("hello", 1), "…");
        assert_eq!(truncate_width("hello", 0), "");
        assert!(display_width(&truncate_width("hello world", 8)) <= 8);
    }
}
