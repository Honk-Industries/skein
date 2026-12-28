//! Checks the origin of the text in a task before it is passed to a web subagent.
//!
//! A task can be disclosed to the provider of the subagent's model and, to a small extent, through the pages
//! the subagent chooses to open. Therefore, words that the lead has seen only in command output, piped input or
//! the answers of subagents with file access are rejected, and the lead is told which. The user can allow them
//! by including them in a message. This detects copied text, which a lead tends to include without
//! considering it. It doesn't detect common words (unless several appear in the same order as in the source),
//! paraphrases, or words that are deliberately split.

use crate::journal::{Effect, Outcome, Record, Speaker, Thread};
use crate::subagents;
use std::collections::HashSet;
use std::fs;

/// Common words, which are always allowed. Capitalized entries are mostly names and are ignored.
const DICTIONARY: &str = "/usr/share/dict/words";
/// Words missing from the dictionary that reveal nothing.
const COMMON: &str = "ve ll re don doesn didn isn wasn aren weren hasn haven hadn couldn wouldn shouldn won ain \
    january february march april june july august september october november december monday tuesday wednesday \
    thursday friday saturday sunday english german french spanish italian dutch chinese japanese arabic russian \
    america american europe european api apis app apps async backend blog boolean browser bsd cli cpu css csv dns docs \
    email faq filename frontend freebsd ftp github gitlab google gpu gui html http https ide ios ip iphone java \
    javascript json jwt kb kernel linux localhost login mac macos malware markdown mb middleware metadata microsoft \
    mozilla mysql namespace nodejs npm oauth ok online openbsd openssl os pdf php plugin postgres postgresql python \
    ram readme repo rfc rust sandbox sdk sha256 sql sqlite ssd ssh stdin stdout sudo svg swift tcp timeout tls tokenizer \
    toml typescript udp ui unicode unix uri url urls usb username utf uuid ux vs web webpage website wifi wikipedia \
    windows workflow xml yaml zip";
/// Words of at least this length are also detected as part of other words, and vice versa.
const MIN_SUBSTRING_LENGTH: usize = 8;
/// A sequence of this many words that also appears in private material counts as copied, even if each word is
/// common.
const COPIED_SEQUENCE_LENGTH: usize = 4;

fn split(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| !c.is_alphanumeric() && !is_mark(c))
        .filter(|w| !w.is_empty())
}

fn words(text: &str) -> impl Iterator<Item = String> + '_ {
    split(text).map(str::to_lowercase)
}

/// Combining marks: the same character can be written with one or precomposed.
fn is_mark(c: char) -> bool {
    ('\u{300}'..='\u{36f}').contains(&c)
}

/// Consecutive groups of digits, as in card or phone numbers, are treated as one number.
fn long_numbers(text: &str) -> Vec<String> {
    let mut out = vec![String::new()];
    let mut apart = 0;
    for character in text.chars() {
        match character.is_ascii_digit() {
            true => {
                if apart > 1 {
                    out.push(String::new());
                }
                if let Some(last) = out.last_mut() {
                    last.push(character);
                }
                apart = 0;
            }
            false => apart += if character.is_alphabetic() { 2 } else { 1 },
        }
    }
    out
}

/// Whether a number reveals nothing, such as a round number or a date.
fn is_plain(number: &str) -> bool {
    let day = number.len() == 8 && (number.starts_with("19") || number.starts_with("20"));
    number.len() <= 4 || number.trim_end_matches('0').len() <= 2 || day
}

/// The private material the lead had seen when it wrote its last message, apart from the user's messages and
/// public information, or `None`. Search relies on this rather than on the text of the task, because it
/// covers everything the lead could disclose. The role's prompt and directory names are not included;
/// `private` checks for those.
pub(crate) fn private_source(thread: &Thread) -> Option<&'static str> {
    let last_reply_index = thread
        .records
        .iter()
        .rposition(|record| {
            matches!(
                record,
                Record::Receipt {
                    outcome: Outcome::Model(_),
                    ..
                }
            )
        })
        .unwrap_or(thread.records.len());
    let mut last_delegate_id = "";
    for record in &thread.records[..last_reply_index] {
        match record {
            Record::Say {
                by: Some(Speaker::Owner),
                piped: None,
                pictures,
                ..
            } if pictures.is_empty() => {}
            Record::Say { .. } => return Some(crate::prompts::errors::PRIVATE_NON_USER_INPUT),
            Record::Undone { .. } => return Some(crate::prompts::errors::PRIVATE_UNDONE_CHANGES),
            Record::Intent {
                id,
                effect: Effect::Tool(call),
            } if call.function.name == subagents::NAME => {
                last_delegate_id = id;
            }
            // A command that didn't run can still reveal a file name. A rejected delegation reveals nothing new.
            Record::Receipt {
                id,
                outcome: Outcome::Tool(result),
                ..
            } if result.ran || id != last_delegate_id => {
                let results = subagents::subagent_results(&result.content);
                let public = !results.is_empty()
                    && results
                        .iter()
                        .all(|entry| entry.requests == 0 || entry.outside);
                if !public {
                    return Some(crate::prompts::errors::PRIVATE_LOCAL_DATA);
                }
            }
            _ => {}
        }
    }
    None
}

/// Whether the task is a verbatim excerpt from the user's messages.
pub(crate) fn is_quoted_from_user(t: &Thread, task: &str) -> bool {
    let plain = |s: &str| format!(" {} ", s.split_whitespace().collect::<Vec<_>>().join(" "));
    let task = plain(task);
    t.records
        .iter()
        .any(|r| matches!(r, Record::Say { text, by: Some(Speaker::Owner), .. } if plain(text).contains(&task)))
}

/// The words of a task that occur only in private material, as written by the lead.
pub(crate) fn private(t: &Thread, task: &str) -> Vec<String> {
    // Remove invisible characters, which could be used to split a word.
    let task: &str = &task
        .chars()
        .filter_map(crate::page::plain)
        .collect::<String>();
    let mut own: HashSet<String> = HashSet::new();
    let (mut hidden, mut said) = (String::new(), String::new());
    let mut hide = |text: &str| {
        hidden.push_str(&text.to_lowercase());
        hidden.push('\n');
    };
    for record in &t.records {
        match record {
            Record::Say {
                text, by, piped, ..
            } => {
                match by {
                    None | Some(Speaker::Owner) => {
                        own.extend(words(text));
                        said.push_str(&format!("{text}\n"));
                    }
                    _ => hide(text),
                }
                if let Some(piped) = piped {
                    hide(piped);
                }
            }
            // The model knows these as well, except for the directory if it has no file access.
            Record::Terms(terms) => {
                if !terms.reads.is_empty() {
                    hide(&terms.folder);
                }
                for path in terms.system.iter().chain(&terms.reads).chain(&terms.writes) {
                    hide(path);
                }
            }
            Record::Receipt {
                outcome: Outcome::Tool(result),
                ..
            } => match subagents::subagent_results(&result.content) {
                all if all.is_empty() => {
                    // Use the decoded output, not its JSON encoding.
                    let value: serde_json::Value =
                        serde_json::from_str(&result.content).unwrap_or_default();
                    hide(value["output"].as_str().unwrap_or(&result.content));
                }
                all => {
                    for result in all {
                        // Answers of web subagents are based on public information. All others are private.
                        for text in [&result.answer, &result.unfinished].into_iter().flatten() {
                            if result.outside {
                                own.extend(words(text));
                                said.push_str(&format!("{text}\n"));
                            } else {
                                hide(text);
                            }
                        }
                    }
                }
            },
            _ => {}
        }
    }
    let all = fs::read_to_string(DICTIONARY).unwrap_or_default();
    let mut dictionary: HashSet<&str> = all
        .lines()
        .filter(|w| !w.starts_with(char::is_uppercase))
        .collect();
    dictionary.extend(COMMON.split_whitespace());
    let is_common = |w: &str| forms(w).iter().any(|f| dictionary.contains(f.as_str()));
    let known: HashSet<String> = words(&hidden).collect();
    // For these, words that contain them are rejected as well.
    let long: Vec<&String> = known
        .iter()
        .filter(|w| w.len() >= MIN_SUBSTRING_LENGTH && !own.contains(*w) && !is_common(w))
        .collect();
    let all: Vec<&str> = split(task).collect();
    let low: Vec<String> = all.iter().map(|w| w.to_lowercase()).collect();
    let mut found: Vec<String> = Vec::new();
    let mut hold = |what: String| {
        if !found.iter().any(|f| f.eq_ignore_ascii_case(&what)) {
            found.push(what);
        }
    };
    for (index, word) in low.iter().enumerate() {
        // A private word that was split. Two common words that happen to form one are allowed.
        for length in 2..=4.min(low.len() - index) {
            let whole = low[index..index + length].concat();
            if whole.len() > 5
                && whole.contains(|character: char| character.is_ascii_digit())
                && whole.contains(char::is_alphabetic)
                && known.contains(&whole)
                && !own.contains(&whole)
            {
                hold(all[index..index + length].join(" "));
            }
        }
        let number = word.bytes().all(|byte| byte.is_ascii_digit());
        if word.chars().count() < 2
            || number && is_plain(word)
            || own.contains(word)
            || is_common(word)
        {
            continue;
        }
        let inside = word.len() >= MIN_SUBSTRING_LENGTH
            && (hidden.contains(word.as_str()) || long.iter().any(|part| word.contains(*part)));
        // Characters can be encoded in two ways, only one of which would be found.
        if known.contains(word) || inside || word.contains(is_mark) {
            hold(all[index].to_string());
        }
    }
    let private: String = long_numbers(&hidden).join(" ");
    let own: String = long_numbers(&said).join(" ");
    for number in long_numbers(task) {
        if !is_plain(&number) && private.contains(&number) && !own.contains(&number) {
            hold(number);
        }
    }
    // Detect sentences and passphrases, which consist of common words in a specific order.
    let line = |words: &mut dyn Iterator<Item = String>| {
        let filtered: Vec<String> = words.filter(|word| word.len() > 3).collect();
        format!(" {} ", filtered.join(" "))
    };
    let (private, own) = (line(&mut words(&hidden)), line(&mut words(&said)));
    let of_task: Vec<&String> = low.iter().filter(|w| w.len() > 3).collect();
    let copied = |run: &&[&String]| {
        let run = format!(
            " {} ",
            run.iter().map(|w| w.as_str()).collect::<Vec<_>>().join(" ")
        );
        private.contains(&run) && !own.contains(&run)
    };
    if let Some(run) = of_task.windows(COPIED_SEQUENCE_LENGTH).find(copied) {
        hold(run.iter().map(|w| w.as_str()).collect::<Vec<_>>().join(" "));
    }
    found
}

/// The dictionary contains only the base form of each word.
fn forms(word: &str) -> Vec<String> {
    let mut out = vec![word.to_string()];
    for end in ["s", "es", "d", "ed", "ing", "er", "ly"] {
        if let Some(stem) = word.strip_suffix(end).filter(|s| s.len() > 1) {
            out.extend([stem.to_string(), format!("{stem}e")]);
            // For doubled consonants, as in `running`.
            let mut letters = stem.chars().rev();
            if letters.next().is_some_and(|l| letters.next() == Some(l)) {
                out.push(
                    stem[..stem.len() - stem.chars().next_back().map_or(0, char::len_utf8)]
                        .to_string(),
                );
            }
        }
    }
    if let Some(stem) = word.strip_suffix("ies") {
        out.push(format!("{stem}y"));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::journal::ToolResult;
    use serde_json::json;

    /// A thread whose only tool result is that of one subagent.
    fn thread(key: &str, outside: bool) -> Thread {
        let mut thread = Thread::default();
        let content = json!({key: [{"name": "a", "state": "finished", "answer": "Quaggafinch.",
            "requests": 1, "outside": outside}]});
        thread.records.push(Record::Receipt {
            id: "c".into(),
            duration_ms: 0,
            outcome: Outcome::Tool(ToolResult {
                ran: true,
                error: None,
                content: content.to_string(),
                used: None,
            }),
        });
        thread
    }

    /// Threads recorded before 2026-12-28 use the key "helpers".
    #[test]
    fn answer_from_files_is_private_with_either_key() {
        for key in ["helpers", "subagents"] {
            assert!(private_source(&thread(key, false)).is_some(), "{key}");
            assert!(private_source(&thread(key, true)).is_none(), "{key}");
            assert!(
                !private(&thread(key, false), "Find quaggafinch").is_empty(),
                "{key}"
            );
        }
    }
}
