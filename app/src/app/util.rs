//! Helper functions for search matching, row styling, clipboard output, and completion.

use super::*;

/// The number of characters in a line, which does not depend on wrapping.
pub(super) fn count_characters(line: &view::Line) -> usize {
    line.row
        .iter()
        .flat_map(|x| x.1.chars())
        .filter(|character| !character.is_whitespace())
        .count()
}

/// The number of rows that the first part of an answer occupies at this width.
pub(super) fn rows_of_prefix(text: &str, part: usize, width: usize) -> usize {
    text.get(..part)
        .filter(|text| !text.is_empty())
        .map_or(0, |text| view::written(text, width).len())
}

/// The model name being typed after `/with`, and the text before it.
pub(super) fn with_argument(line: &str) -> Option<(&str, &str)> {
    let names = line
        .strip_prefix("/with ")
        .filter(|value| !value.contains(char::is_whitespace))?;
    let part = names.rsplit(',').next().unwrap_or("");
    Some((&line[..line.len() - part.len()], part))
}

/// The part of the line that filters a list.
pub(super) fn list_filter(line: &str) -> &str {
    with_argument(line).map_or_else(|| line.split_once(' ').map_or("", |l| l.1), |value| value.1)
}

pub(super) fn new_provider_notice(provider: &str) -> String {
    format!("{provider} hasn't received this thread before and will be sent all of it.")
}

pub(super) fn full_question(agent: &Agent) -> Option<String> {
    agent.ask.as_ref().map(|q| format!("{} {q:?}", agent.who))
}

/// Place Gossamer on the left and text on the right.
pub(super) fn next_to_goose(mut goose: Vec<Row>, words: Vec<Row>) -> Vec<Row> {
    for row in &mut goose {
        row.truncate(goose::WIDE + 1);
    }
    view::columns(goose, words, goose::WIDE + 3)
}

/// The ranges in each row that match the search text, including matches that continue in the
/// next row.
pub(super) fn find_matches(rows: &[&view::Line], words: &str) -> Vec<Vec<std::ops::Range<usize>>> {
    let small = |line: &&view::Line| {
        let text: String = line.row.iter().map(|span| span.1.as_str()).collect();
        // Lowercasing changes the byte length of a few letters, which would shift every match
        // position, so such a row is not searched.
        let lowered = text.to_lowercase();
        if lowered.len() == text.len() {
            lowered
        } else {
            String::new()
        }
    };
    let texts: Vec<String> = rows.iter().map(small).collect();
    let mut hits: Vec<Vec<_>> = texts
        .iter()
        .map(|text| {
            text.match_indices(words)
                .map(|(index, _)| index..index + words.len())
                .collect()
        })
        .collect();
    for (row_index, pair) in texts.windows(2).enumerate() {
        let (above, below) = (pair[0].trim_end(), pair[1].trim_start());
        for (index, _) in words.match_indices(' ') {
            let (start, rest) = (&words[..index], &words[index + 1..]);
            if !start.is_empty()
                && !rest.is_empty()
                && above.ends_with(start)
                && below.starts_with(rest)
            {
                let at = pair[1].len() - below.len();
                hits[row_index].push(above.len() - start.len()..above.len());
                hits[row_index + 1].push(at..at + rest.len());
            }
        }
    }
    hits
}

/// Highlight the search text in bold and underlined.
pub(super) fn highlight_matches(row: Row, hits: &[std::ops::Range<usize>]) -> Row {
    let (mut out, mut at) = (Row::new(), 0);
    for (style, text) in row {
        for character in text.chars() {
            let style = if hits.iter().any(|hit| hit.contains(&at)) {
                S::Found
            } else {
                style
            };
            at += character.len_utf8();
            match out.last_mut() {
                Some((ls, lt)) if *ls == style => lt.push(character),
                _ => out.push((style, character.into())),
            }
        }
    }
    out
}

/// Highlight the selected row with a pointer in the first column and by reversing its name. Both
/// marks make the selection recognizable without color or attributes.
pub(super) fn selected(mut row: Row, source: bool) -> Row {
    if source {
        // In source code, only the line number is reversed, to keep the text readable.
        row[0] = (S::Bold, "›".into());
        row[1].0 = S::Here;
        return row;
    }
    let mut out: Row = vec![(S::Bold, "›".into())];
    let mut named = false;
    for (index, (style, text)) in row.into_iter().enumerate() {
        let text = if index == 0 {
            text.strip_prefix(' ').unwrap_or(&text).to_string()
        } else {
            text
        };
        let word = text.trim();
        let name = !named
            && display_width(word) > 1
            && matches!(
                style,
                S::Bold | S::Plain | S::Yarn(_) | S::YarnBold(_) | S::Model(_)
            );
        if name {
            named = true;
            let at = text.find(word).unwrap_or(0);
            out.push((style, text[..at].to_string()));
            out.push((S::Here, word.to_string()));
            out.push((style, text[at + word.len()..].to_string()));
        } else {
            out.push((style, text));
        }
    }
    out
}

/// Copy `text` to the clipboard, preferring a local clipboard program and otherwise asking the
/// terminal. A remote session skips the local programs, because they would copy on the remote host
/// rather than on the user's machine.
pub(super) fn copy(text: &str) -> String {
    use std::io::Write;
    let far = std::env::var_os("SSH_CONNECTION").is_some();
    if !far {
        for tool in ["pbcopy", "wl-copy"] {
            let child = std::process::Command::new(tool)
                .stdin(std::process::Stdio::piped())
                .stderr(std::process::Stdio::null())
                .spawn();
            if let Ok(mut process) = child {
                let wrote = process
                    .stdin
                    .take()
                    .is_some_and(|mut stdin| stdin.write_all(text.as_bytes()).is_ok());
                if wrote && process.wait().is_ok_and(|status| status.success()) {
                    return "Copied.".into();
                }
            }
        }
    }
    // Not all terminals support this, and there is no way to detect it.
    const B: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for chunk in text.as_bytes().chunks(3) {
        let value = (chunk[0] as u32) << 16
            | (*chunk.get(1).unwrap_or(&0) as u32) << 8
            | *chunk.get(2).unwrap_or(&0) as u32;
        for index in 0..4 {
            out.push(if index <= chunk.len() {
                B[(value >> (18 - 6 * index)) as usize & 63] as char
            } else {
                '='
            });
        }
    }
    print!("\x1b]52;c;{out}\x07");
    "Sent to your terminal's clipboard. Not all terminals support this.".into()
}

/// Byte length of the longest shared UTF-8 character prefix across `candidates`.
pub(super) fn common_utf8_prefix_len(first: &str, candidates: &[String]) -> usize {
    let mut prefix_len = 0;
    for (index, ch) in first.char_indices() {
        let end = index + ch.len_utf8();
        if candidates
            .iter()
            .all(|candidate| candidate.get(..end) == first.get(..end))
        {
            prefix_len = end;
        } else {
            break;
        }
    }
    prefix_len
}

#[cfg(test)]
mod tests {
    use super::common_utf8_prefix_len;

    #[test]
    fn common_utf8_prefix_handles_multibyte_paths() {
        let candidates = vec![
            "docs/café-alpha.md".to_string(),
            "docs/café-beta.md".to_string(),
        ];
        let len = common_utf8_prefix_len(&candidates[0], &candidates);
        assert_eq!(&candidates[0][..len], "docs/café-");
    }
}
