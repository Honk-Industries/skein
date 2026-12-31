//! Checks the origin of the text in a task before it is passed to a web subagent.
//!
//! A task can be disclosed to the provider of the subagent's model and, to a small extent, through
//! the pages the subagent chooses to open. Therefore, words that the lead has seen only in command
//! output, piped input or the answers of subagents with file access are rejected, and the lead is
//! told which. The user can allow them by including them in a message. This detects copied text,
//! which a lead tends to include without considering it. It does not detect common words (unless
//! several appear in the same order as in the source), paraphrases, or words that are deliberately
//! split.

use crate::journal::{Effect, Outcome, Record, Speaker, Thread};
use crate::subagents;
use std::collections::HashSet;
use std::fs;
use std::sync::OnceLock;

/// The system word list. Its capitalized entries are mostly names, and they are ignored, so that a
/// name which appears only in private material is still treated as revealing.
const DICTIONARY_PATH: &str = "/usr/share/dict/words";
/// Words missing from the dictionary that reveal nothing. Basic English words are included so the
/// check does not depend on a system word list being installed.
const COMMON: &str = "ve ll re don doesn didn isn wasn aren weren hasn haven hadn couldn wouldn shouldn won ain \
    january february march april june july august september october november december monday tuesday wednesday \
    thursday friday saturday sunday english german french spanish italian dutch chinese japanese arabic russian \
    america american europe european api apis app apps async backend blog boolean browser bsd cli cpu css csv dns docs \
    email faq filename frontend freebsd ftp github gitlab google gpu gui html http https ide ios ip iphone java \
    javascript json jwt kb kernel linux localhost login mac macos malware markdown mb middleware metadata microsoft \
    mozilla mysql namespace nodejs npm oauth ok online openbsd openssl os pdf php plugin postgres postgresql python \
    ram readme repo rfc rust sandbox sdk sha256 sql sqlite ssd ssh stdin stdout sudo svg swift tcp timeout tls tokenizer \
    toml typescript udp ui unicode unix uri url urls usb username utf uuid ux vs web webpage website wifi wikipedia \
    windows workflow xml yaml zip \
    the and to of in a is are was were for that this from as at by be or an not but have has had do does did \
    will would can could should may might must if then than so no yes all any some more most very just also \
    only into out up down over under about after before between through during without within there here where \
    when what which who how why we you they he she me him her them our your their my its one two three new old \
    good first last long short high low same other each every many much few little big small make made get got \
    go going went come came see saw seen know knew think thought take took give gave find found tell told work \
    call called try tried ask asked need needed feel leave left put keep kept let begin began seem help show \
    shown hear play run ran move live lived believe hold bring happen write wrote provide sit stand lose lost \
    pay paid meet met include continue set learn change lead understand watch follow stop create speak read \
    allow add spend grow open walk win offer remember love consider appear buy wait serve die send expect build \
    stay fall cut reach kill remain suggest raise pass sell require report decide pull say plan cost use with on it";
/// Words of at least this length are also detected when the task contains one only as part of a
/// longer word, or when a task word contains a private one.
const MIN_SUBSTRING_LENGTH: usize = 8;
/// A sequence of this many words that also appears in private material counts as copied, even if
/// each word is common.
const COPIED_SEQUENCE_LENGTH: usize = 4;

fn split(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| !c.is_alphanumeric() && !is_mark(c))
        .filter(|w| !w.is_empty())
}

fn words(text: &str) -> impl Iterator<Item = String> + '_ {
    split(text).map(str::to_lowercase)
}

/// Combining marks. A character can be written as one precomposed code point or as a base character
/// followed by a mark, so both forms must be recognized.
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
                // A single separator such as a space or a dash keeps a number together. A letter or
                // a run of two separators starts another one.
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

/// The kind of private material the lead had seen when it wrote its last message, other than the
/// user's messages and public information, or `None` if there is none. Search relies on this rather
/// than on the text of the task, because it covers everything the lead could disclose. The role's
/// prompt and directory names are not included; `private` checks for those.
pub(crate) fn private_source(thread: &Thread) -> Option<&'static str> {
    // Only records written before the lead's last reply can have shaped that reply.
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
            // A command that did not run can still reveal a file name. A delegation that was
            // rejected reveals nothing new.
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
            // The model has seen these terms as well, except for the directory when the role has no
            // file access.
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
                        // Answers of web subagents are based on public information. All others are
                        // private.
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
    let dictionary = dictionary();
    let is_common = |w: &str| forms(w).iter().any(|f| dictionary.contains(f.as_str()));
    let known: HashSet<String> = words(&hidden).collect();
    // A task word that contains one of these long private words is rejected as well.
    let long: Vec<&String> = known
        .iter()
        .filter(|w| w.len() >= MIN_SUBSTRING_LENGTH && !own.contains(*w) && !is_common(w))
        .collect();
    let all: Vec<&str> = split(task).collect();
    let low: Vec<String> = all.iter().map(|w| w.to_lowercase()).collect();
    let mut found: Vec<String> = Vec::new();
    let mut found_seen: HashSet<String> = HashSet::new();
    let mut hold = |what: String| {
        if found_seen.insert(what.to_ascii_lowercase()) {
            found.push(what);
        }
    };
    for (index, word) in low.iter().enumerate() {
        // A private word that the task splits into several words, such as an identifier with a
        // prefix. Only long words that mix digits and letters are checked, because shorter
        // combinations of ordinary words would match by chance.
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
        // A character can be written with a combining mark or precomposed, so a word that contains
        // a combining mark is rejected even when the written forms differ.
        if known.contains(word) || inside || word.contains(is_mark) {
            hold(all[index].to_string());
        }
    }
    let private_numbers = long_numbers(&hidden);
    let own_numbers = long_numbers(&said);
    let private_set: HashSet<&str> = private_numbers.iter().map(String::as_str).collect();
    let own_set: HashSet<&str> = own_numbers.iter().map(String::as_str).collect();
    for number in long_numbers(task) {
        let in_private = private_set.contains(number.as_str())
            || private_numbers.iter().any(|part| part.contains(&number));
        let in_own = own_set.contains(number.as_str())
            || own_numbers.iter().any(|part| part.contains(&number));
        if !is_plain(&number) && in_private && !in_own {
            hold(number);
        }
    }
    // Detect sentences and passphrases, which consist of common words in a specific order.
    let line = |text: &str| -> Vec<String> { words(text).filter(|word| word.len() > 3).collect() };
    let runs = |all: &[String]| -> HashSet<String> {
        all.windows(COPIED_SEQUENCE_LENGTH)
            .map(|run| format!(" {} ", run.join(" ")))
            .collect()
    };
    let private_runs = runs(&line(&hidden));
    let own_runs = runs(&line(&said));
    let of_task: Vec<&String> = low.iter().filter(|w| w.len() > 3).collect();
    let copied = |run: &&[&String]| {
        let key = format!(
            " {} ",
            run.iter().map(|w| w.as_str()).collect::<Vec<_>>().join(" ")
        );
        private_runs.contains(&key) && !own_runs.contains(&key)
    };
    if let Some(run) = of_task.windows(COPIED_SEQUENCE_LENGTH).find(copied) {
        hold(run.iter().map(|w| w.as_str()).collect::<Vec<_>>().join(" "));
    }
    found
}

/// The system word list, loaded once per process. Its capitalized entries are mostly names, and
/// they are ignored, so that a name which appears only in private material is still treated as
/// revealing.
fn dictionary() -> &'static HashSet<String> {
    static DICTIONARY: OnceLock<HashSet<String>> = OnceLock::new();
    DICTIONARY.get_or_init(|| {
        let all = fs::read_to_string(DICTIONARY_PATH).unwrap_or_default();
        let mut dictionary: HashSet<String> = all
            .lines()
            .filter(|word| !word.starts_with(char::is_uppercase))
            .map(str::to_string)
            .collect();
        dictionary.extend(COMMON.split_whitespace().map(str::to_string));
        dictionary
    })
}

/// The dictionary contains only the base form of each word.
fn forms(word: &str) -> Vec<String> {
    let mut out = vec![word.to_string()];
    for end in ["s", "es", "d", "ed", "ing", "er", "ly"] {
        if let Some(stem) = word.strip_suffix(end).filter(|s| s.len() > 1) {
            out.extend([stem.to_string(), format!("{stem}e")]);
            // For doubled consonants, as in `running`.
            let mut letters = stem.chars().rev();
            if let (Some(last), Some(prev)) = (letters.next(), letters.next()) {
                if last == prev {
                    out.push(stem[..stem.len() - last.len_utf8()].to_string());
                }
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
    // DESIGN.md WEB-06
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

    // DESIGN.md WEB-06
    #[test]
    fn copied_private_terms_numbers_unicode_and_phrases_are_detected() {
        let mut t = Thread::default();
        let text = "the plan is called Zanzibarium and costs 734512\n\
            the pass phrase is correct horse battery staple, hunter22\n\
            card 4111 1111 1111 1111, bought on 2026-12-24 for 10000\n\
            M\u{fc}ller doesn't use JSON or GitHub on Monday\n";
        t.records.push(Record::Receipt {
            id: "c".into(),
            duration_ms: 0,
            outcome: Outcome::Tool(ToolResult {
                ran: true,
                error: None,
                content: json!({"output": text}).to_string(),
                used: None,
            }),
        });
        for hidden in [
            "x-zanzibarium-x",
            "ZANZIBARIUM",
            "rezanzibariums",
            "nzibariu",
            "zanzi\u{200b}barium",
            "734512",
            "73 45 12",
            "4111 1111 1111 1111",
            "4111-1111-1111-1111",
            "hunt er22",
            "Mu\u{308}ller",
            "a correct horse, battery staple",
        ] {
            assert!(
                !private(&t, &format!("Look for {hidden}")).is_empty(),
                "expected match for {hidden:?}"
            );
        }
        let plain =
            "say on Monday, 2026-12-24, it doesn't cost 10000 to use the plan with JSON and GitHub";
        assert!(private(&t, plain).is_empty(), "public text must pass");
    }
}
