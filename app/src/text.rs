//! Text for a terminal: cleaning, measuring, wrapping, styling.

use crate::colors::{
    resolve_model_accent, resolve_route_accent, sgr_foreground_str, Background, ColorMode,
    ModelAccent,
};
use std::sync::atomic::{AtomicBool, Ordering};
use unicode_segmentation::UnicodeSegmentation;
use unicode_width::UnicodeWidthStr;

/// The meaning of a piece of text. It is never conveyed by color alone, but also by a word
/// or symbol.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum S {
    Plain,
    /// Secondary.
    Dim,
    Bold,
    Italic,
    /// Inline code.
    Code,
    /// The accent color, used if the user's attention is required.
    Need,
    Bad,
    Good,
    /// The element that has focus.
    Here,
    /// Matches of a search.
    Found,
    /// The color of a thread. It carries no information beyond its name.
    Yarn(u8),
    YarnBold(u8),
    /// A model accent color from the authoritative palette.
    Model(ModelAccent),
    /// A reference that can be opened.
    Link(u8),
    /// A half-block character that renders two vertical pixels (`0` is transparent).
    Pixel(u8, u8),
}

/// Resolve a model or route identifier to `S::Model`, or `fallback` when the model is unknown.
pub fn model_style(identifier: &str, fallback: S) -> S {
    resolve_model_accent(identifier).map_or(fallback, S::Model)
}

/// Resolve a route/model pair to `S::Model`, preferring the model ID over the route alias.
pub fn model_style_for(route_name: &str, model_name: &str, fallback: S) -> S {
    resolve_route_accent(route_name, model_name).map_or(fallback, S::Model)
}

/// Seven muted colors with a contrast of at least 3.4 to 1 on both light and dark backgrounds. Red,
/// green and orange are reserved, because they have a meaning.
const YARN: [u8; 7] = [31, 133, 100, 98, 30, 132, 67];
/// Distinguishable from the surrounding text, and less prominent than thread colors.
const CODE: &str = "38;5;66";
const YARN_DARK: [u8; 7] = [24, 96, 58, 61, 23, 89, 60];

pub fn yarn_pair(yarn: u8) -> (u8, u8) {
    let index = yarn as usize % YARN.len();
    (YARN[index], YARN_DARK[index])
}

pub type Row = Vec<(S, String)>;

/// Whether inline code is colored instead of shown with backticks. Set by `TextStyle::detect` when
/// the terminal opens and read by `inline`.
static TINTED: AtomicBool = AtomicBool::new(false);

#[derive(Clone, Copy)]
pub struct TextStyle {
    pub color: bool,
    pub color_mode: ColorMode,
    pub background: Background,
    pub attrs: bool,
    pub ascii: bool,
}

impl TextStyle {
    pub fn detect(tty: bool) -> Self {
        let var = |k: &str| std::env::var(k).ok().filter(|v| !v.is_empty());
        let dumb = var("TERM").is_none_or(|t| t == "dumb");
        let locale = var("LC_ALL")
            .or_else(|| var("LC_CTYPE"))
            .or_else(|| var("LANG"));
        let utf8 = locale.is_none_or(|l| l.to_lowercase().replace('-', "").contains("utf8"));
        let color_mode = ColorMode::detect(tty);
        let color = color_mode != ColorMode::None;
        TINTED.store(color, Ordering::Relaxed);
        Self {
            color,
            color_mode,
            background: Background::detect(),
            attrs: tty && !dumb,
            ascii: var("SKEIN_ASCII").is_some() || !utf8,
        }
    }

    fn pixel(&self, top: u8, bottom: u8) -> String {
        if self.color && self.attrs && !self.ascii {
            return match (top, bottom) {
                (0, 0) => " ".into(),
                (t, 0) => format!("\x1b[38;5;{t}m▀\x1b[0m"),
                (0, b) => format!("\x1b[38;5;{b}m▄\x1b[0m"),
                (t, b) if t == b => format!("\x1b[38;5;{t}m█\x1b[0m"),
                (t, b) => format!("\x1b[38;5;{t};48;5;{b}m▀\x1b[0m"),
            };
        }
        // Without color, only the silhouette is drawn, with holes for the eyes.
        let on = |p: u8| !matches!(p, 0 | 130 | 234 | 235);
        match (on(top), on(bottom), self.ascii) {
            (false, false, _) => " ",
            (true, true, false) => "█",
            (true, false, false) => "▀",
            (false, true, false) => "▄",
            (true, true, true) => "#",
            (true, false, true) => "\"",
            (false, true, true) => ",",
        }
        .into()
    }

    pub fn paint(&self, row: &Row) -> String {
        let mut out = String::with_capacity(row.iter().map(|(_, text)| text.len() + 16).sum());
        for (s, text) in row {
            if let S::Pixel(top, bottom) = *s {
                out += &self.pixel(top, bottom);
                continue;
            }
            // A final check, so that no text can control the terminal or start a new line.
            let text = if has_unsafe(text) {
                std::borrow::Cow::Owned(one_line(text))
            } else {
                std::borrow::Cow::Borrowed(text.as_str())
            };
            let text = if self.ascii {
                std::borrow::Cow::Owned(ascii(&text))
            } else {
                text
            };
            let yarn = |n: &u8| YARN[*n as usize % YARN.len()];
            let owned_code: String;
            let code = match s {
                S::Yarn(n) if self.color => {
                    owned_code = format!("38;5;{}", yarn(n));
                    owned_code.as_str()
                }
                S::YarnBold(n) if self.color => {
                    owned_code = format!("1;38;5;{}", yarn(n));
                    owned_code.as_str()
                }
                S::Model(accent) if self.color => {
                    sgr_foreground_str(*accent, self.color_mode, self.background, false)
                        .unwrap_or_default()
                }
                S::Link(n) if self.color => {
                    owned_code = format!("4;38;5;{}", yarn(n));
                    owned_code.as_str()
                }
                S::Link(_) => "4",
                S::Yarn(_) | S::Model(_) => "",
                S::YarnBold(_) => "1",
                S::Plain | S::Pixel(..) => "",
                S::Dim => "2",
                S::Bold => "1",
                S::Italic => "3",
                S::Code if self.color => CODE,
                S::Code => "",
                // Legible on white as well. The usual orange, 208, has a contrast of only 2.4 to 1.
                S::Need if self.color => "1;38;5;166",
                S::Need => "1",
                S::Bad if self.color => "31",
                S::Good if self.color => "32",
                S::Bad | S::Good => "",
                S::Here => "7",
                S::Found => "1;4",
            };
            if code.is_empty() || !self.attrs {
                out.push_str(&text);
            } else {
                out.push_str("\x1b[");
                out.push_str(code);
                out.push('m');
                out.push_str(&text);
                out.push_str("\x1b[0m");
            }
        }
        out
    }
}

/// Convert to ASCII without changing the width, because rows have already been measured.
fn ascii(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for (cluster, cluster_width) in clusters(text) {
        let mut chars = cluster.chars();
        let character = chars.next().unwrap_or(' ');
        // Text in other scripts is preserved. Only Skein's own symbols are replaced.
        if cluster.is_ascii() || character.is_alphabetic() {
            out += cluster;
            continue;
        }
        let mark = match character {
            '─' | '━' | '–' | '−' | '╵' => '-',
            '┄' | '·' => '.',
            '│' | '┃' | '╷' => '|',
            '╴' => '/',
            '╶' => '\\',
            '←' | '≤' | '‹' => '<',
            '●' | '★' => '*',
            '○' => 'o',
            '×' => 'x',
            '✓' | '↓' => 'v',
            '›' | '→' | '≥' => '>',
            '↑' => '^',
            '…' => '~',
            _ => '?',
        };
        out.extend(std::iter::repeat_n(mark, cluster_width));
    }
    out
}

/// Sanitize before measuring, because a replacement can be wider than the original.
fn sanitized(mut row: Row) -> Row {
    for (_, t) in row.iter_mut().filter(|x| has_unsafe(&x.1)) {
        *t = one_line(t);
    }
    row
}

fn has_unsafe(text: &str) -> bool {
    if text.is_ascii() {
        text.bytes().any(|byte| byte.is_ascii_control())
    } else {
        text.chars().any(is_unsafe)
    }
}

/// Characters that move the cursor, change colors, are invisible or reorder a line.
fn is_unsafe(character: char) -> bool {
    character.is_control()
        || matches!(character, '\u{61c}' | '\u{180e}' | '\u{200b}' | '\u{200e}' | '\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{feff}'
            | '\u{fff9}'..='\u{fffb}' | '\u{e0000}'..='\u{e007f}')
}

/// Sanitize text from a model, a program or a file, so that it cannot move the cursor, change
/// colors, hide itself or reorder a line.
pub fn clean(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for character in text.chars() {
        match character {
            '\n' => out.push(character),
            '\t' => out += "    ",
            '\r' => {}
            character if is_unsafe(character) => out.push('\u{fffd}'),
            character => out.push(character),
        }
    }
    out
}

pub fn one_line(text: &str) -> String {
    clean(text).split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Sanitize text while preserving line breaks and leading indentation on every line. Trailing
/// newlines are removed.
pub fn clean_lines(text: &str) -> Vec<String> {
    let cleaned = clean(text);
    let trimmed = cleaned.trim_end_matches('\n');
    if trimmed.trim().is_empty() {
        return vec![String::new()];
    }
    trimmed.split('\n').map(str::to_string).collect()
}

/// Grapheme clusters with their display width.
pub fn clusters(text: &str) -> impl DoubleEndedIterator<Item = (&str, usize)> {
    text.graphemes(true)
        .map(|grapheme| (grapheme, grapheme.width()))
}

pub fn display_width(text: &str) -> usize {
    if text.is_ascii() {
        return text.len();
    }
    text.width()
}

/// The edit distance between two words: insertions, deletions, substitutions and transpositions of
/// adjacent letters.
pub fn edit_distance(first: &str, second: &str) -> usize {
    let (first, second): (Vec<char>, Vec<char>) =
        (first.chars().collect(), second.chars().collect());
    let mut distances = vec![vec![0; second.len() + 1]; first.len() + 1];
    for left in 0..=first.len() {
        for right in 0..=second.len() {
            distances[left][right] = if left == 0 || right == 0 {
                left + right
            } else {
                (distances[left - 1][right - 1] + usize::from(first[left - 1] != second[right - 1]))
                    .min(distances[left - 1][right] + 1)
                    .min(distances[left][right - 1] + 1)
            };
            if left > 1
                && right > 1
                && first[left - 1] == second[right - 2]
                && first[left - 2] == second[right - 1]
            {
                distances[left][right] =
                    distances[left][right].min(distances[left - 2][right - 2] + 1);
            }
        }
    }
    distances[first.len()][second.len()]
}

pub fn row_width(row: &Row) -> usize {
    row.iter().map(|(_, t)| display_width(t)).sum()
}

/// Truncate a label and mark it as truncated. Never used for text that the user has to agree to.
pub fn cut(text: &str, max: usize) -> String {
    if display_width(text) <= max {
        return text.to_string();
    }
    let (mut out, mut w) = (String::new(), 0);
    for (g, n) in clusters(text) {
        if w + n + 1 > max {
            break;
        }
        out += g;
        w += n;
    }
    if max > 0 {
        out.push('…');
    }
    out
}

/// Truncate at the beginning, for example for a path.
pub fn cut_front(text: &str, max: usize) -> String {
    let width = display_width(text);
    if width <= max {
        return text.to_string();
    }
    if max == 0 {
        return "…".to_string();
    }
    if text.is_ascii() {
        // For ASCII, display_width is the byte length, so suffix width is len - i.
        let at = text.len() - max + 1;
        return if at < text.len() {
            format!("…{}", &text[at..])
        } else {
            "…".to_string()
        };
    }
    // When every character is its own grapheme cluster and the widths add up, suffix widths can
    // be computed in one pass. Ligatures and emoji sequences need the exact suffix scan.
    let mut total = 0;
    let mut simple = true;
    for (grapheme, grapheme_width) in clusters(text) {
        if grapheme.chars().count() != 1 {
            simple = false;
            break;
        }
        total += grapheme_width;
    }
    if simple && total == width {
        let mut suffix = total;
        let mut graphemes = clusters(text);
        if let Some((_, grapheme_width)) = graphemes.next() {
            suffix -= grapheme_width;
        }
        for ((index, _), (_, grapheme_width)) in text.char_indices().skip(1).zip(graphemes) {
            if suffix < max {
                return format!("…{}", &text[index..]);
            }
            suffix -= grapheme_width;
        }
        return "…".to_string();
    }
    let mut from = text.char_indices().map(|(i, _)| i).skip(1);
    let rest = from
        .find(|&i| display_width(&text[i..]) < max)
        .map_or("", |i| &text[i..]);
    format!("…{rest}")
}

/// Split a row that is wider than the screen. This is the final check before output. The terminal
/// must never wrap a row itself, because the continuation would start in the first column, which is
/// reserved for Skein's own symbols, and would occupy rows that were not counted.
pub fn within(row: Row, max: usize) -> Vec<Row> {
    let row = sanitized(row);
    if row_width(&row) <= max {
        return vec![row];
    }
    let mut out = wrap_row(&row, max.saturating_sub(2));
    for line in out.iter_mut().skip(1) {
        line.insert(0, (S::Plain, "  ".into()));
    }
    out
}

pub fn fit(row: &Row, max: usize) -> Row {
    let row = sanitized(row.clone());
    if row_width(&row) <= max {
        return row;
    }
    let (mut out, mut left) = (Row::new(), max);
    for (style, text) in row {
        let cut_text = cut(&text, left);
        left -= display_width(&cut_text);
        out.push((style, cut_text));
        if left == 0 {
            break;
        }
    }
    out
}

pub fn pad(text: &str, to: usize) -> String {
    let text = cut(text, to);
    let gap = to.saturating_sub(display_width(&text));
    text + &" ".repeat(gap)
}

/// Wrap styled text at word boundaries. A word that contains several styles is kept together. A
/// word longer than the line is split, never omitted.
pub fn wrap_row(row: &Row, max: usize) -> Vec<Row> {
    let max = max.max(4);
    let add = |line: &mut Row, style: S, text: &str| match line.last_mut() {
        Some((ls, lt)) if *ls == style => lt.push_str(text),
        _ => line.push((style, text.to_string())),
    };
    // Sequences of spaces and of other characters, regardless of style changes.
    let mut words: Vec<(bool, Row)> = Vec::new();
    for (style, text) in row {
        let mut rest = text.as_str();
        while !rest.is_empty() {
            let space = rest.starts_with(' ');
            let end = rest.find(|c| (c == ' ') != space).unwrap_or(rest.len());
            match words.last_mut() {
                Some((same, w)) if *same == space => add(w, *style, &rest[..end]),
                _ => words.push((space, vec![(*style, rest[..end].to_string())])),
            }
            rest = &rest[end..];
        }
    }
    let (mut out, mut line, mut w): (Vec<Row>, Row, usize) = (Vec::new(), Vec::new(), 0);
    for (space, word) in words {
        let word_width = row_width(&word);
        if w + word_width <= max {
            for (style, text) in &word {
                add(&mut line, *style, text);
            }
            w += word_width;
        } else if space {
            out.push(std::mem::take(&mut line));
            w = 0;
        } else {
            if w > 0 && word_width <= max {
                trim_end(&mut line);
                out.push(std::mem::take(&mut line));
                w = 0;
            }
            let all: Vec<(S, &str, usize)> = word
                .iter()
                .flat_map(|(style, text)| clusters(text).map(|(g, gw)| (*style, g, gw)))
                .collect();
            let mut rest = all.as_slice();
            while !rest.is_empty() {
                let mut room = max - w;
                let mut fits = 0;
                for cluster in rest {
                    if cluster.2 > room {
                        break;
                    }
                    room -= cluster.2;
                    fits += 1;
                }
                // Prefer to split after a punctuation mark in the last third rather than within
                // a name.
                let mark = |c: &(S, &str, usize)| "/.,:;(=&?|".contains(c.1);
                let at = rest[..fits].iter().rposition(mark).map_or(0, |i| i + 1);
                let take = if fits < rest.len() && at > fits * 2 / 3 {
                    at
                } else {
                    fits.max(usize::from(w == 0))
                };
                for (style, grapheme, grapheme_width) in &rest[..take] {
                    add(&mut line, *style, grapheme);
                    w += grapheme_width;
                }
                rest = &rest[take..];
                if !rest.is_empty() {
                    out.push(std::mem::take(&mut line));
                    w = 0;
                }
            }
        }
    }
    if !line.is_empty() || out.is_empty() {
        out.push(line);
    }
    out
}

fn trim_end(line: &mut Row) {
    if let Some((_, t)) = line.last_mut() {
        t.truncate(t.trim_end().len());
    }
}

/// Format inline Markdown. Bold text is displayed without asterisks. Code is colored or, without
/// color, displayed with dimmed backticks. An unmatched delimiter is treated as text. `/copy`
/// returns the original text.
pub fn inline(text: &str, base: S) -> Row {
    let mut out: Row = Vec::new();
    let mut rest = text;
    while let Some(i) = rest.find(['*', '`', '[']) {
        if rest[i..].starts_with('[') {
            // A link: its text, followed by the address unless the text already contains it.
            let link = rest[i + 1..].split_once("](").and_then(|(words, on)| {
                let (to, on) = on.split_once(')')?;
                let whole = !words.is_empty()
                    && !words.contains(['[', ']', '\n'])
                    && !to.contains(char::is_whitespace);
                (whole && to.contains(['/', '.', '#'])).then_some((words, to, on))
            });
            let Some((words, to, on)) = link else {
                out.push((base, rest[..=i].to_string()));
                rest = &rest[i + 1..];
                continue;
            };
            out.push((base, rest[..i].to_string()));
            out.extend(inline(words, base));
            if !words.contains(to) {
                out.push((S::Dim, format!(" ({to})")));
            }
            rest = on;
            continue;
        }
        // A single asterisk counts as a delimiter only at the start and end of words, so that `2 *
        // 3` is not affected.
        let single = rest[i..].starts_with('*')
            && rest[i + 1..].starts_with(char::is_alphanumeric)
            && !rest[..i].ends_with(char::is_alphanumeric);
        let mark = if rest[i..].starts_with("**") {
            "**"
        } else if rest[i..].starts_with('`') {
            "`"
        } else if single {
            "*"
        } else {
            ""
        };
        let inner = &rest[i + mark.len()..];
        let end = if mark.is_empty() {
            None
        } else {
            inner
                .find(mark)
                .filter(|&e| e > 0 && (mark != "*" || !inner[..e].ends_with(' ')))
        };
        match end {
            Some(e) => {
                out.push((base, rest[..i].to_string()));
                if mark == "`" && TINTED.load(Ordering::Relaxed) {
                    out.push((S::Code, inner[..e].to_string()));
                } else if mark == "`" {
                    out.extend([
                        (S::Dim, "`".to_string()),
                        (base, inner[..e].to_string()),
                        (S::Dim, "`".to_string()),
                    ]);
                } else {
                    // Code within bold text keeps its backticks.
                    out.extend(inline(
                        &inner[..e],
                        if mark == "*" { S::Italic } else { S::Bold },
                    ));
                }
                rest = &inner[e + mark.len()..];
            }
            None => {
                let next = i + rest[i..]
                    .chars()
                    .take(mark.len().max(1))
                    .map(char::len_utf8)
                    .sum::<usize>();
                out.push((base, rest[..next].to_string()));
                rest = &rest[next..];
            }
        }
    }
    out.push((base, rest.to_string()));
    out.retain(|x| !x.1.is_empty());
    out
}

/// Format prose with basic Markdown: headings, lists, quotes, code blocks and tables.
pub fn prose(text: &str, base: S, indent: usize, max: usize) -> Vec<Row> {
    let mut out = Vec::new();
    let mut code = false;
    let (mut diff, mut hash) = (false, false);
    let room = max.saturating_sub(indent).max(8);
    let text = clean(text);
    let mut lines = text.lines().peekable();
    while let Some(raw) = lines.next() {
        let trimmed = raw.trim_start();
        if !code && trimmed.starts_with('|') {
            let mut table_rows = vec![cells(trimmed)];
            while let Some(next_line) =
                lines.next_if(|next_line| next_line.trim_start().starts_with('|'))
            {
                table_rows.push(cells(next_line.trim_start()));
            }
            for wrapped in table(table_rows, base, room) {
                let mut line = vec![(S::Plain, " ".repeat(indent))];
                line.extend(wrapped);
                out.push(line);
            }
            continue;
        }
        if let Some(lang) = trimmed.strip_prefix("```") {
            code = !code;
            diff = lang.starts_with("diff");
            let word = lang.trim();
            hash = [
                "sh", "bash", "zsh", "python", "py", "toml", "yaml", "yml", "ruby", "rb", "make",
                "perl",
            ]
            .contains(&word);
            continue;
        }
        let lead = raw.len() - trimmed.len();
        if code {
            let style = match raw.as_bytes().first() {
                Some(b'+') if diff => S::Good,
                Some(b'-') if diff => S::Bad,
                _ if trimmed.starts_with("//") || (hash && trimmed.starts_with('#')) => S::Dim,
                _ => S::Plain,
            };
            let room = max.saturating_sub(indent + 2).max(8);
            // Continuation lines are indented to match the first one.
            let lead = lead.min(room / 2);
            let hang = if lead + display_width(trimmed) > room {
                2
            } else {
                0
            };
            let whole = vec![(style, trimmed.to_string())];
            for (i, wrapped) in wrap_row(&whole, room - lead - hang).into_iter().enumerate() {
                let mut line = vec![(
                    S::Plain,
                    " ".repeat(indent + 2 + lead + if i > 0 { hang } else { 0 }),
                )];
                line.extend(wrapped);
                out.push(line);
            }
            continue;
        }
        if let Some(quoted) = trimmed.strip_prefix('>') {
            for wrapped in wrap_row(&inline(quoted.trim_start(), base), room.saturating_sub(2)) {
                out.push(
                    [
                        vec![(S::Plain, " ".repeat(indent)), (S::Dim, "│ ".into())],
                        wrapped,
                    ]
                    .concat(),
                );
            }
            continue;
        }
        let (hang, row) = if trimmed.is_empty() {
            (0, Row::new())
        } else if trimmed.len() > 2
            && ['-', '*', '_']
                .iter()
                .any(|c| trimmed.trim_end().chars().all(|x| x == *c))
        {
            (0, vec![(S::Dim, "───".into())])
        } else if trimmed.starts_with('#') {
            (
                0,
                vec![(
                    S::Bold,
                    trimmed.trim_start_matches('#').trim().replace("**", ""),
                )],
            )
        } else if trimmed.starts_with("- ") || trimmed.starts_with("* ") {
            let mut row = vec![(S::Plain, raw[..lead + 2].to_string())];
            row.extend(inline(&trimmed[2..], base));
            (lead + 2, row)
        } else {
            let digits = trimmed.bytes().take_while(u8::is_ascii_digit).count();
            let listed = digits > 0 && trimmed[digits..].starts_with(". ");
            (
                if listed { lead + digits + 2 } else { lead },
                inline(raw, base),
            )
        };
        for (line_index, row) in wrap_row(&row, room.saturating_sub(hang.min(room / 2)))
            .into_iter()
            .enumerate()
        {
            let by = indent
                + if line_index > 0 {
                    hang.min(room / 2)
                } else {
                    0
                };
            let mut line = vec![(S::Plain, " ".repeat(by))];
            line.extend(row);
            out.push(line);
        }
    }
    out
}

fn cells(line: &str) -> Vec<String> {
    let line = line.trim().trim_start_matches('|');
    let line = line.strip_suffix('|').unwrap_or(line);
    line.replace("\\|", "\u{1}")
        .split('|')
        .map(|cell| cell.trim().replace('\u{1}', "|"))
        .collect()
}

/// Reduce column widths to fit the available room. The widest columns are lowered first, and ties
/// are resolved in favor of the last column, as in lowering one cell at a time.
fn fit_columns(mut wide: Vec<usize>, least: &[usize], room: usize) -> Vec<usize> {
    let gaps = 2 * wide.len().saturating_sub(1);
    let total: usize = wide.iter().sum();
    if total + gaps <= room {
        return wide;
    }
    let excess = total + gaps - room;
    let reducible: usize = wide
        .iter()
        .zip(least)
        .map(|(&wide, &least)| wide.saturating_sub(least))
        .sum();
    let cuts = excess.min(reducible);
    if cuts == 0 {
        return wide;
    }
    if cuts == reducible {
        return least.to_vec();
    }
    let max_height = wide.iter().copied().max().unwrap_or(0);
    let above = |level: usize| -> usize {
        wide.iter()
            .zip(least)
            .map(|(&wide, &least)| wide.saturating_sub(least.max(level)))
            .sum()
    };
    let (mut low, mut high) = (1, max_height);
    while low < high {
        let middle = low + (high - low) / 2;
        if above(middle) <= cuts {
            high = middle;
        } else {
            low = middle + 1;
        }
    }
    let level = low;
    let mut remaining = cuts - above(level);
    for (width, &least) in wide.iter_mut().zip(least) {
        *width = (*width).min(least.max(level));
    }
    for index in (0..wide.len()).rev() {
        if remaining == 0 {
            break;
        }
        if least[index] < level && wide[index] == level {
            wide[index] -= 1;
            remaining -= 1;
        }
    }
    wide
}

/// Format a table in columns if it fits, wrapping the widest ones if necessary. Otherwise, format
/// each row as a block, so that nothing is lost in a narrow terminal.
fn table(mut rows: Vec<Vec<String>>, base: S, room: usize) -> Vec<Row> {
    let rule = |row: &Vec<String>| {
        row.iter().all(|cell| {
            !cell.is_empty()
                && cell
                    .chars()
                    .all(|character| matches!(character, '-' | ':' | ' '))
        })
    };
    let headed = rows.len() > 1 && rule(&rows[1]);
    rows.retain(|row| !rule(row));
    let columns = rows.iter().map(Vec::len).max().unwrap_or(0);
    let seen = |cell: &str| row_width(&inline(cell, base));
    let mut wide: Vec<usize> = (0..columns)
        .map(|column| {
            rows.iter()
                .filter_map(|row| row.get(column))
                .map(|cell| seen(cell))
                .max()
                .unwrap_or(0)
        })
        .collect();
    // The minimum column width, chosen so that common words are not split and the text remains
    // readable.
    let least = |column: usize| {
        let word = |cell: &String| {
            inline(cell, base)
                .iter()
                .flat_map(|span| span.1.split_whitespace())
                .map(display_width)
                .max()
        };
        rows.iter()
            .filter_map(|row| row.get(column))
            .filter_map(word)
            .max()
            .unwrap_or(0)
            .clamp(wide[column].min(14), wide[column].min(28))
    };
    let least: Vec<usize> = (0..columns).map(least).collect();
    let gaps = 2 * columns.saturating_sub(1);
    wide = fit_columns(wide, &least, room);
    let mut out: Vec<Row> = Vec::new();
    if columns > 0 && wide.iter().sum::<usize>() + gaps <= room {
        for (row_index, row) in rows.iter().enumerate() {
            let style = if headed && row_index == 0 {
                S::Bold
            } else {
                base
            };
            let cell = |position: usize| {
                wrap_row(
                    &inline(row.get(position).map_or("", String::as_str), style),
                    wide[position],
                )
            };
            let cells: Vec<Vec<Row>> = (0..columns).map(cell).collect();
            for line_index in 0..cells.iter().map(Vec::len).max().unwrap_or(0) {
                let (mut row, mut gap) = (Row::new(), 0);
                for (cell, width) in cells.iter().zip(&wide) {
                    let Some(line) = cell.get(line_index).filter(|line| row_width(line) > 0) else {
                        gap += width + 2;
                        continue;
                    };
                    if gap > 0 {
                        row.push((S::Plain, " ".repeat(gap)));
                    }
                    row.extend(line.iter().cloned());
                    gap = (width + 2).saturating_sub(row_width(line));
                }
                out.push(row);
            }
        }
        return out;
    }
    // A table can consist only of separator rows.
    let head = if headed && !rows.is_empty() {
        rows.remove(0)
    } else {
        Vec::new()
    };
    for row in &rows {
        for (position, cell) in row.iter().enumerate().filter(|(_, cell)| !cell.is_empty()) {
            let label = head
                .get(position)
                .filter(|heading| position > 0 && !heading.is_empty() && columns > 2)
                .map(|heading| format!("{heading}: "));
            let mut row = vec![(S::Dim, label.unwrap_or_default())];
            row.extend(inline(cell, if position == 0 { S::Bold } else { base }));
            let by = if position == 0 { 0 } else { 2 };
            for line in wrap_row(&row, room - by) {
                let mut whole = vec![(S::Plain, " ".repeat(by))];
                whole.extend(line);
                out.push(whole);
            }
        }
    }
    out
}

/// The part of a response being received whose rows will not change. A table is complete only when
/// it is followed by other text, because its column widths can still change. Empty lines at the end
/// are not included.
pub fn settled(rows: &str) -> &str {
    let last = |end: usize| rows[..end].rfind('\n').map_or(0, |index| index + 1);
    let mut end = rows.rfind('\n').unwrap_or(0);
    while end > 0
        && (rows[last(end)..end].trim_start().starts_with('|')
            || rows[last(end)..end].trim().is_empty())
    {
        end = last(end).saturating_sub(1);
    }
    &rows[..end]
}

/// A label on the left and a value on the right. If both do not fit, the value is placed below.
pub fn spread(left: Row, right: Row, max: usize) -> Vec<Row> {
    let (l, r) = (row_width(&left), row_width(&right));
    if r == 0 {
        return vec![left];
    }
    if l + 2 + r <= max {
        let mut row = left;
        row.push((S::Plain, " ".repeat(max - l - r)));
        row.extend(right);
        return vec![row];
    }
    // Below the label, right-aligned if there is enough space.
    let mut below = vec![(S::Plain, " ".repeat(max.saturating_sub(r).max(4)))];
    below.extend(right);
    vec![left, below]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_thread_state_has_its_own_symbol() {
        use crate::model::State::*;
        let all = [
            Working,
            Silent,
            NeedsYou,
            Stopped,
            Failed,
            Damaged,
            Unsupported,
            Unknown,
            Finished,
        ];
        for ascii_only in [false, true] {
            let mark = |s: &crate::model::State| {
                if ascii_only {
                    ascii(s.mark())
                } else {
                    s.mark().to_string()
                }
            };
            let distinct: std::collections::BTreeSet<String> = all.iter().map(mark).collect();
            assert_eq!(
                distinct.len(),
                all.len(),
                "ASCII only: {ascii_only}: {distinct:?}"
            );
        }
    }

    #[test]
    fn unfinished_text_is_not_final() {
        for (t, whole) in [
            ("one", ""),
            ("one\n", "one"),
            ("one\n\n\n", "one"),
            ("one\n\ntwo\nth", "one\n\ntwo"),
            ("one\n| a |\n|---|\n", "one"),
            ("| a |\n|---|\n\nx", ""),
            ("| a |\n|---|\n\nx\n", "| a |\n|---|\n\nx"),
            ("\n\n", ""),
        ] {
            assert_eq!(settled(t), whole, "{t:?}");
        }
    }

    #[test]
    fn table_keeps_its_columns_with_unbreakable_text() {
        for long in [
            "这".repeat(75),
            format!("https://example.com/{}", "a".repeat(90)),
        ] {
            let text = format!("| What | Where |\n|---|---|\n| one | {long} |\n");
            let rows: Vec<String> = prose(&text, S::Plain, 2, 80)
                .iter()
                .map(|r| r.iter().map(|x| x.1.as_str()).collect())
                .collect();
            assert!(rows[0].starts_with("  What  Where"), "{rows:?}");
            assert!(
                rows.len() > 2 && rows.iter().all(|r| display_width(r) <= 80),
                "{rows:?}"
            );
        }
    }

    #[test]
    fn model_accents_support_truecolor_256_color_no_color_and_unknown_fallback() {
        let row = vec![
            (S::Yarn(0), "│ ".into()),
            (
                model_style("deepseek/deepseek-v4.1-flash-1214", S::Dim),
                "deepseek".into(),
            ),
            (S::Plain, " ".into()),
            (model_style("unknown-model-xyz", S::Dim), "mystery".into()),
        ];

        let truecolor = TextStyle {
            color: true,
            color_mode: ColorMode::TrueColor,
            background: Background::Dark,
            attrs: true,
            ascii: false,
        };
        let painted_tc = truecolor.paint(&row);
        assert!(
            painted_tc.contains("\x1b[38;5;31m│ \x1b[0m"),
            "thread yarn preserved: {painted_tc:?}"
        );
        assert!(
            painted_tc.contains("\x1b[38;2;"),
            "model uses truecolor: {painted_tc:?}"
        );
        assert!(
            painted_tc.contains("\x1b[2mmystery\x1b[0m"),
            "unknown falls back to Dim: {painted_tc:?}"
        );

        let ansi256 = TextStyle {
            color: true,
            color_mode: ColorMode::Ansi256,
            background: Background::Light,
            attrs: true,
            ascii: false,
        };
        let painted_256 = ansi256.paint(&row);
        assert!(
            painted_256.contains("\x1b[38;5;"),
            "model falls back to 256-color: {painted_256:?}"
        );
        assert!(
            !painted_256.contains("38;2;"),
            "256-color mode emits no truecolor: {painted_256:?}"
        );

        let no_color = TextStyle {
            color: false,
            color_mode: ColorMode::None,
            background: Background::Unknown,
            attrs: true,
            ascii: false,
        };
        let painted_nc = no_color.paint(&row);
        assert!(
            !painted_nc.contains("38;"),
            "NO_COLOR emits no color escapes: {painted_nc:?}"
        );
        assert!(
            painted_nc.contains("deepseek"),
            "text preserved under NO_COLOR: {painted_nc:?}"
        );
    }

    #[test]
    fn painted_model_spans_match_cached_sgr_for_every_parameter_combination() {
        use crate::colors::{sgr_foreground, MODEL_COLORS};
        for spec in MODEL_COLORS {
            for color_mode in [ColorMode::None, ColorMode::Ansi256, ColorMode::TrueColor] {
                for background in [Background::Dark, Background::Light, Background::Unknown] {
                    let style = TextStyle {
                        color: color_mode != ColorMode::None,
                        color_mode,
                        background,
                        attrs: true,
                        ascii: false,
                    };
                    let row = vec![(S::Model(spec.accent), "x".to_string())];
                    let expected = match sgr_foreground(spec.accent, color_mode, background, false)
                    {
                        Some(sgr) => format!("\x1b[{sgr}mx\x1b[0m"),
                        None => "x".to_string(),
                    };
                    assert_eq!(
                        style.paint(&row),
                        expected,
                        "{} {color_mode:?} {background:?}",
                        spec.display_name
                    );
                }
            }
        }
    }

    fn reference_cut_front(text: &str, max: usize) -> String {
        if display_width(text) <= max {
            return text.to_string();
        }
        let mut from = text.char_indices().map(|(i, _)| i).skip(1);
        let rest = from
            .find(|&i| display_width(&text[i..]) < max)
            .map_or("", |i| &text[i..]);
        format!("…{rest}")
    }

    #[test]
    fn cut_front_matches_suffix_scan_for_ascii_unicode_and_boundaries() {
        let wide = "日".repeat(40);
        let accented = "é".repeat(40);
        let samples = [
            "",
            "a",
            "abc",
            "abcd",
            "a/b/c/d/e/f/g",
            "a\r\nb\tc",
            "café/日本語/naïve/Ελληνικά/русский",
            "aⵏ⵿ⴾb",
            "aلاb",
            "x\u{2018}\u{FE01}y",
            "a👩‍💻b",
            "a🇺🇸b",
            "a🙂🙂b",
            "e\u{301}abc",
            "a\u{200B}bc",
            wide.as_str(),
            accented.as_str(),
        ];
        for text in samples {
            let limit = display_width(text) + 4;
            for max in 0..=limit.min(50) {
                assert_eq!(
                    cut_front(text, max),
                    reference_cut_front(text, max),
                    "text={text:?} max={max}"
                );
            }
        }
        let long_ascii = "dir/file/".repeat(300);
        let long_unicode = "日本語/naïve/".repeat(150);
        for text in [long_ascii.as_str(), long_unicode.as_str()] {
            for max in [0, 1, 2, 7, 8, 16, 40, 80, 200] {
                assert_eq!(
                    cut_front(text, max),
                    reference_cut_front(text, max),
                    "max={max}"
                );
            }
        }
    }

    fn reference_fit_columns(mut wide: Vec<usize>, least: &[usize], room: usize) -> Vec<usize> {
        let gaps = 2 * wide.len().saturating_sub(1);
        while wide.iter().sum::<usize>() + gaps > room {
            let Some(column) = (0..wide.len())
                .filter(|&column| wide[column] > least[column])
                .max_by_key(|&column| wide[column])
            else {
                break;
            };
            wide[column] -= 1;
        }
        wide
    }

    #[test]
    fn fit_columns_matches_one_cell_at_a_time_for_ties_minimums_and_narrow_rooms() {
        fn walk(wide: &mut [usize], least: &mut [usize], at: usize) {
            if at == wide.len() {
                for room in 0..=18 {
                    let got = fit_columns(wide.to_vec(), least, room);
                    let want = reference_fit_columns(wide.to_vec(), least, room);
                    assert_eq!(got, want, "wide={wide:?} least={least:?} room={room}");
                }
                return;
            }
            for height in 0..=5 {
                wide[at] = height;
                for low in 0..=height {
                    least[at] = low;
                    walk(wide, least, at + 1);
                }
            }
        }
        for columns in 0..=3usize {
            walk(&mut vec![0usize; columns], &mut vec![0usize; columns], 0);
        }
    }
}
