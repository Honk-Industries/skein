//! Source file views, cited-line matching, web-page reader, and reference linking.

use super::*;
use std::sync::Arc;

// ---- references ----

/// A reference and its current status.
#[derive(Clone, Debug)]
pub struct Cite {
    pub line: usize,
    pub end: usize,
    pub status: CitationStatus,
    /// The lines that had been shown to the model when the reference was written, by their numbers
    /// at that time. `status` applies only to these.
    pub seen: Vec<usize>,
    /// The number of lines that had not been shown, and of those for which this cannot be
    /// determined. Applies only to references written by a model.
    pub unseen: usize,
    pub maybe_shown: usize,
    /// When the lines were last shown.
    pub when: Option<Ms>,
}

/// The entry before which a line must have been shown.
pub(crate) fn until(agent: &Agent, by: usize) -> usize {
    match agent.entries.get(by) {
        // The user can refer to lines that the model reads afterwards.
        Some((_, Entry::You { .. })) => agent
            .turns()
            .into_iter()
            .find(|&t| t > by)
            .unwrap_or(agent.entries.len()),
        Some((_, Entry::Tool { .. })) => by + 1,
        _ => by,
    }
}

pub fn cite(agent: &Agent, path: &str, line: usize, end: usize, by: usize) -> Cite {
    let line = line.min(crate::cited::MAX_LINE_NUMBER);
    let end = end.clamp(line, crate::cited::MAX_LINE_NUMBER);
    let (around, last) = agent.evidence().before(path, line, end, until(agent, by));
    let seen: Vec<usize> = around.range(line..=end).map(|x| *x.0).collect();
    let stands = match crate::code::read(path) {
        _ if seen.is_empty() => CitationStatus::Unseen,
        Some(now) => match follow(&around, line, end, &now) {
            // The lines were read again later, and their content at that time is unknown.
            CitationStatus::Changed
                if last.is_some_and(|l| {
                    agent
                        .evidence()
                        .reread(path, (line, end), l, until(agent, by))
                }) =>
            {
                CitationStatus::Unsure
            }
            stands => stands,
        },
        None if crate::code::missing(path) => CitationStatus::Absent,
        None => CitationStatus::Closed,
    };
    let claim = matches!(agent.entries.get(by), Some((_, Entry::Prose(_))));
    let missing = if claim || seen.is_empty() {
        (end + 1).saturating_sub(line).saturating_sub(seen.len())
    } else {
        0
    };
    let vague =
        agent
            .evidence()
            .possibly_shown(path, (line, end), &seen, missing, until(agent, by));
    let when = last.filter(|_| agent.timed).map(|i| agent.entries[i].0);
    Cite {
        line,
        end,
        status: stands,
        seen,
        unseen: missing - vague,
        maybe_shown: vague,
        when,
    }
}

impl Cite {
    /// The current position of the lines, first and last.
    pub fn now(&self) -> Option<(usize, usize)> {
        let CitationStatus::Here(by) = self.status else {
            return None;
        };
        Some((
            self.seen.first()?.checked_add_signed(by)?,
            self.seen.last()?.checked_add_signed(by)?,
        ))
    }

    fn whole(&self) -> bool {
        self.seen.len() == (self.end + 1).saturating_sub(self.line)
    }

    /// `None` if the reference does not include the current line `no`. Otherwise, whether that
    /// line was shown to the model and is unchanged.
    fn refers_to_line(&self, no: usize) -> Option<bool> {
        let then = match self.status {
            CitationStatus::Here(by) => no.checked_add_signed(-by)?,
            CitationStatus::Unsure | CitationStatus::Unseen => no,
            CitationStatus::Changed | CitationStatus::Absent | CitationStatus::Closed => {
                return None
            }
        };
        (self.line..=self.end).contains(&then).then(|| {
            matches!(self.status, CitationStatus::Here(_)) && self.seen.binary_search(&then).is_ok()
        })
    }
}

pub(crate) fn at_lines(line: usize, end: usize) -> String {
    if end > line {
        format!("lines {line}-{end}")
    } else {
        format!("line {line}")
    }
}

/// The status of a reference as text. Empty if the lines were shown completely and are unchanged.
pub fn cite_words(cite: &Cite, now: Ms) -> Vec<String> {
    let (it, was) = (
        at_lines(cite.line, cite.end),
        cite.when.map_or("when the model read it".into(), |t| {
            format!("at {}", clock(t, now))
        }),
    );
    let mut out = Vec::new();
    match cite.status {
        CitationStatus::Here(0) => {}
        CitationStatus::Here(_) => {
            let (from, to) = cite.now().unwrap_or((cite.line, cite.end));
            out.push(if cite.whole() { format!("This was {it} {was}. The same text is now at {}.", at_lines(from, to)) } else { format!("The part of {it} shown to the model is now at {}.", at_lines(from, to)) });
        }
        CitationStatus::Changed => out.push(format!("The text at {it} {was} is no longer in this file.")),
        CitationStatus::Unsure => out.push(format!("It is unclear whether this is still the text of {it}. Only the line number matches.")),
        CitationStatus::Unseen if cite.maybe_shown > 0 => out.push(format!("The output in this thread may or may not show {it}, so this is not verified. Only the line number matches.")),
        CitationStatus::Unseen => out.push(format!("No output in this thread shows {it}, so this is not verified. Only the line number matches.")),
        CitationStatus::Absent => out.push("The file was not found, so it can't be compared.".into()),
        CitationStatus::Closed => out.push("Skein doesn't open this file, so it can't determine whether it has changed.".into()),
    }
    if cite.status != CitationStatus::Unseen {
        let all = cite.end - cite.line + 1;
        if cite.unseen > 0 {
            out.push(format!(
                "{} of these {all} lines {} never shown to the model.",
                cite.unseen,
                if cite.unseen == 1 { "was" } else { "were" }
            ));
        }
        if cite.maybe_shown > 0 {
            out.push(format!(
                "It is unclear whether {} of these {all} lines were shown to the model.",
                cite.maybe_shown
            ));
        }
    }
    out
}

pub fn cite_rows(cite: &Cite, now: Ms, width: usize) -> Vec<Row> {
    let style =
        if matches!(cite.status, CitationStatus::Here(_)) && cite.unseen + cite.maybe_shown == 0 {
            S::Dim
        } else {
            S::Bold
        };
    cite_words(cite, now)
        .iter()
        .flat_map(|t| prose(t, style, 2, width))
        .collect()
}

/// The effect of pressing Enter on a reference.
pub fn describe_reference(
    agent: Option<&Agent>,
    path: &str,
    line: usize,
    end: usize,
    by: Option<usize>,
) -> String {
    let citation = agent
        .zip(by)
        .map(|(agent, by)| cite(agent, path, line, end, by));
    match citation {
        Some(Cite {
            status: CitationStatus::Changed | CitationStatus::Absent | CitationStatus::Closed,
            ..
        }) => {
            format!("Enter shows {path}:{line} as sent to the model")
        }
        Some(_) if crate::code::read(path).is_none() => {
            format!("Enter shows details of {path}:{line}")
        }
        Some(c) => match (c.now(), c.seen.first()) {
            (Some((to, _)), Some(&from)) if to != from => {
                format!("Enter opens {path} at {to}, previously {from}")
            }
            (Some((to, _)), _) => format!("Enter opens {path} at {to}"),
            _ => format!("Enter opens {path} at {line}"),
        },
        None if line > 1 => format!("Enter opens {path} at {line}"),
        None => format!("Enter opens {path}"),
    }
}

/// All references of a conversation to a file, with their status.
pub(crate) fn named(agent: &Agent, path: &str) -> Vec<(usize, Ref, Cite)> {
    let mut out = Vec::new();
    for (i, (_, e)) in agent.entries.iter().enumerate() {
        let (Entry::Prose(t) | Entry::You { text: t, .. }) = e else {
            continue;
        };
        // Compare the last component, because the rest of the path can be written differently.
        if !t.contains(path.rsplit('/').next().unwrap_or(path)) {
            continue;
        }
        for reference in crate::code::refs(t)
            .into_iter()
            .filter(|r| r.path == path && !r.file)
        {
            let citation = cite(agent, path, reference.line, reference.end, i);
            out.push((i, reference, citation));
        }
    }
    out
}

/// The references of a conversation, either all or only those that are outdated. The result also
/// reports whether all were found.
pub fn refs_page(agent: &Agent, now: Ms, width: usize, all: bool) -> (Page, bool) {
    refs_with(agent, now, width, all, None)
}

/// The pages cited by answers, as they were read. `None`: the page does not exist.
pub type Pages = std::collections::HashMap<(String, String), Option<SearchableText>>;

pub(crate) fn refs_with(
    agent: &Agent,
    now: Ms,
    width: usize,
    all: bool,
    pages: Option<&Pages>,
) -> (Page, bool) {
    let (mut page, mut sound, mut n) = (Page::new(), true, 0);
    let mut never: Vec<String> = Vec::new();
    for (i, (_, e)) in agent.entries.iter().enumerate() {
        let Entry::Prose(t) = e else { continue };
        for reference in crate::code::refs_in(t, |path| agent.evidence().knows(path))
            .into_iter()
            .filter(|r| is_file(agent, r))
        {
            let citation = cite(agent, &reference.path, reference.line, reference.end, i);
            let holds = matches!(citation.status, CitationStatus::Here(_))
                && citation.unseen + citation.maybe_shown == 0;
            sound &= holds;
            n += 1;
            if holds && !all {
                continue;
            }
            let words = cite_words(&citation, now);
            let lines = if reference.end > reference.line {
                format!("{}-{}", reference.line, reference.end)
            } else {
                reference.line.to_string()
            };
            if citation.status == CitationStatus::Unseen && !all {
                // Combined into one sentence, because the explanation is the same.
                never.push(format!("{}:{lines}", reference.path));
                continue;
            }
            let row = vec![vec![p(S::Bold, format!("{}:{lines}", reference.path))]];
            link(
                &mut page,
                row,
                Target::Code(reference.path, reference.line, reference.end, Some(i)),
            );
            put(
                &mut page,
                prose(
                    &if words.is_empty() {
                        "The text is unchanged.".into()
                    } else {
                        words.join(" ")
                    },
                    if holds { S::Dim } else { S::Plain },
                    2,
                    width,
                ),
            );
        }
    }
    n += pages_read(&mut page, agent, width, all, pages);
    if !never.is_empty() {
        never.dedup();
        let words = format!(
            "These can't be verified, because no output in this thread is certain to show them: {}.",
            never.join(", ")
        );
        put(&mut page, prose(&words, S::Plain, 0, width));
    }
    if n == 0 && all {
        put(
            &mut page,
            vec![vec![p(
                S::Plain,
                "The answers contain no references to source lines or web pages.",
            )]],
        );
    } else if !sound && !agent.timed {
        gap(&mut page);
        put(&mut page, prose("The directory of this thread was not recorded. Run this command in that directory, because files are compared by relative path.", S::Dim, 0, width));
    }
    (page, sound)
}

/// The page of references, with a margin for the selection.
pub fn refs_in_app(agent: &Agent, now: Ms, width: usize, pages: Option<&Pages>) -> Page {
    let mut page = refs_with(agent, now, width.saturating_sub(2), true, pages).0;
    for line in page.iter_mut().filter(|l| !l.row.is_empty()) {
        line.row.insert(0, p(S::Plain, "  "));
        line.links.iter_mut().for_each(|x| x.0 += 1);
    }
    page
}

/// The web pages related to a conversation: those cited in its answers, and those on which its
/// subagents rely.
pub(crate) fn pages_read(
    page: &mut Page,
    agent: &Agent,
    width: usize,
    all: bool,
    pages: Option<&Pages>,
) -> usize {
    let own = uses_web(agent).then_some(agent.who.as_str());
    let said: Vec<&String> = agent
        .entries
        .iter()
        .filter_map(|(_, e)| {
            if let Entry::Prose(t) = e {
                Some(t)
            } else {
                None
            }
        })
        .collect();
    let mut named: Vec<Target> = said.iter().flat_map(|t| pages_in(t, agent, own)).collect();
    let (mut wrong, mut loose) = (Vec::new(), Vec::new());
    let is = |t: &Target, who: &str, file: &str| matches!(t, Target::Page(w, f, ..) if w == who && f == file);
    let mut found = Vec::new();
    for step in steps_of(agent) {
        for (file, url) in &step.sources {
            let who = format!("{}/{}", agent.who, step.name);
            let by = if named.iter().any(|t| is(t, &who, file)) {
                ""
            } else {
                ", but no answer cites it"
            };
            named.retain(|t| !is(t, &who, file));
            let what = if url.is_empty() {
                format!("{file} of {}", step.name)
            } else {
                url.clone()
            };
            let words = match url.is_empty() {
                true => format!(
                    "A search result of {}, not a page that was opened.",
                    step.name
                ),
                false => format!("Read by {} as {file}{by}.", step.name),
            };
            found.push((what, words, Target::Page(who, file.clone(), 0, 0)));
        }
    }
    for target in named {
        if let Target::Page(_, file, line, end) = &target {
            let lines = if end > line {
                format!("{line}-{end}")
            } else {
                line.to_string()
            };
            let (what, words) = match line {
                0 => (file.clone(), "It was read."),
                _ => (
                    format!("{file}:{lines}"),
                    "It was read and contains that line.",
                ),
            };
            let page = pages.and_then(|p| p.get(&(agent.who.clone(), file.clone())));
            match page.map(|t| t.as_ref().map(|t| t.ends.len())) {
                None => found.push((what, "Not checked.".into(), target)),
                Some(None) if file.starts_with('s') => {
                    wrong.push(format!("{file}: there is no such search."))
                }
                Some(None) => wrong.push(format!("{file}: there is no such page.")),
                Some(Some(n)) if *end.max(line) > n => wrong.push(format!(
                    "{file}:{lines}: the last line of that page is {n}."
                )),
                Some(_) => found.push((what, words.into(), target)),
            }
        }
    }
    found.dedup_by(|a, b| a.2 == b.2);
    // If subagents used the web, report addresses that none of them cited.
    if steps_of(agent).any(|s| !s.sources.is_empty() || !s.wrong.is_empty()) {
        for url in said
            .iter()
            .flat_map(|t| addresses(t))
            .flatten()
            .filter(|x| read_there(agent, x).is_none())
        {
            loose.push(format!(
                "{}: not cited by any subagent as a page it read.",
                url.trim_end_matches(CLOSING)
            ));
        }
    }
    if let Some(pages) = pages {
        for answer in &said {
            check_quotes(answer, agent, own, pages, &mut found);
        }
    }
    let mut seen_warnings = std::collections::HashSet::new();
    wrong.retain(|warning| seen_warnings.insert(warning.clone()));
    loose.retain(|warning| seen_warnings.insert(warning.clone()));
    let total = found.len() + wrong.len() + loose.len();
    if all {
        for (what, words, to) in found {
            link(page, wrap_row(&vec![p(S::Bold, what)], width), to);
            put(page, prose(&words, S::Dim, 2, width));
        }
        for step in steps_of(agent) {
            for warning in &step.wrong {
                put(
                    page,
                    prose(&format!("{} names {warning}.", step.name), S::Bad, 0, width),
                );
            }
        }
        for warning in &wrong {
            put(page, prose(warning, S::Bad, 0, width));
        }
        // Such an address may still be valid, for example if it was provided by the user.
        for warning in &loose {
            put(page, prose(warning, S::Plain, 0, width));
        }
    }
    total
}

/// For quotations in an answer, find similar text on a page cited in the same paragraph. Whether
/// the wording is identical is left to the reader, for example `C` and `C++` or `[T]he` and `the`.
/// A missing match is not reported.
pub(crate) fn check_quotes(
    text: &str,
    agent: &Agent,
    own: Option<&str>,
    pages: &Pages,
    found: &mut [(String, String, Target)],
) {
    for paragraph in text.split("\n\n") {
        let named: Vec<_> = pages_in(paragraph, agent, own)
            .into_iter()
            .filter_map(|x| {
                if let Target::Page(who, file, ..) = x {
                    Some((who, file))
                } else {
                    None
                }
            })
            .collect();
        for quotation in quotes(paragraph) {
            let Some(((who, file), line)) = named
                .iter()
                .find_map(|n| Some((n, pages.get(n)?.as_ref()?.line_of(&quotation)?)))
            else {
                continue;
            };
            let same_page = |entry: &&mut (String, String, Target)| matches!(&entry.2, Target::Page(owner, name, ..) if owner == who && name == file);
            if let Some(found) = found
                .iter_mut()
                .find(same_page)
                .filter(|entry| !entry.1.contains(" quoted "))
            {
                found.1 += &format!(" Text similar to the quotation is at line {line}.");
            }
        }
    }
}

/// The references from entry `from` on whose text no longer exists in the file. Lines that only
/// moved are found automatically, and lines that were never shown are not evidence.
pub fn missing_references(agent: &Agent, from: usize) -> Vec<String> {
    let mut named = Vec::new();
    for (i, (_, e)) in agent.entries.iter().enumerate().skip(from) {
        let Entry::Prose(t) = e else { continue };
        for reference in crate::code::refs_in(t, |path| agent.evidence().knows(path))
            .into_iter()
            .filter(|reference| is_file(agent, reference))
        {
            let key = format!("{}:{}", reference.path, reference.line);
            let stands = cite(agent, &reference.path, reference.line, reference.end, i).status;
            if matches!(stands, CitationStatus::Changed | CitationStatus::Absent)
                && !named.contains(&key)
            {
                named.push(key);
            }
        }
    }
    named
}

/// The lines as shown to the model, for use if the file no longer contains them.
pub fn lines_shown_to_model(
    agent: &Agent,
    path: &str,
    line: usize,
    end: usize,
    by: usize,
    now: Ms,
    width: usize,
) -> Page {
    let citation = cite(agent, path, line, end, by);
    let (seen, _): (Seen, _) = agent.evidence().before(path, line, end, until(agent, by));
    let mut page = Page::new();
    put(
        &mut page,
        spread(
            vec![
                p(S::Plain, "  "),
                p(
                    S::Bold,
                    format!(
                        "{path}:{}",
                        if end > line {
                            format!("{line}-{end}")
                        } else {
                            line.to_string()
                        }
                    ),
                ),
            ],
            vec![p(S::Dim, "as sent to the model")],
            width,
        ),
    );
    put(&mut page, cite_rows(&citation, now, width));
    if !agent.timed && citation.status == CitationStatus::Changed {
        put(
            &mut page,
            prose(
                "The directory of this thread was not recorded. This may be a different file with the same name.",
                S::Dim,
                2,
                width,
            ),
        );
    }
    gap(&mut page);
    if citation.seen.is_empty() {
        return page;
    }
    let digits = seen.keys().last().map_or(1, |n| n.to_string().len());
    let mut last = None;
    for (n, t) in &seen {
        if last.is_some_and(|l| n - l > 1) {
            let (from, to) = (last.unwrap_or(0) + 1, n - 1);
            let vague = agent.evidence().possibly_shown(
                path,
                (from, to),
                &[],
                to + 1 - from,
                until(agent, by),
            ) > 0;
            put(
                &mut page,
                vec![vec![p(
                    S::Dim,
                    format!(
                        "  {} not {}shown",
                        at_lines(from, to),
                        if vague { "all certainly " } else { "" }
                    ),
                )]],
            );
        }
        last = Some(*n);
        let bar = if (line..=end).contains(n) {
            p(S::Yarn(agent.color), "│")
        } else {
            p(S::Plain, " ")
        };
        for (i, r) in wrap_row(
            &vec![(S::Plain, t.clone())],
            width.saturating_sub(digits + 6),
        )
        .into_iter()
        .enumerate()
        {
            let num = if i == 0 {
                format!(" {n:>digits$}  ")
            } else {
                " ".repeat(digits + 5)
            };
            put(
                &mut page,
                vec![[vec![bar.clone(), p(S::Dim, num)], r].concat()],
            );
        }
    }
    page
}

/// Whether the thread used the web, so that file names in it refer to web pages.
pub(crate) fn uses_web(agent: &Agent) -> bool {
    agent.entries.iter().any(
        |(_, e)| matches!(e, Entry::Tool { verb, .. } if verb == "opened" || verb == "searched"),
    )
}

/// Whether a reference is to a local file and not to a web page.
pub(crate) fn is_file(agent: &Agent, reference: &Ref) -> bool {
    !reference.file && !(is_page(&reference.path) && uses_web(agent))
}

/// An open web page, as it was read.
#[derive(Default)]
pub struct Read {
    what: Vec<String>,
    lines: Vec<String>,
    at: (usize, usize),
    /// The line contains text quoted in an answer.
    quoted: bool,
    yarn: u8,
}

impl Read {
    /// `near`: the thread and the answer that cited this page. If no line is specified, its
    /// quotations determine the position.
    pub fn of(what: &str, text: &str, at: (usize, usize), near: Option<(&Agent, String)>) -> Self {
        let lines: Vec<String> = text.lines().map(crate::text::clean).collect();
        let what = what
            .lines()
            .map(|l| l.trim().to_string())
            .filter(|l| !l.is_empty())
            .collect();
        let yarn = near.as_ref().map_or(0, |x| x.0.color);
        let quotes = near.map(|x| quotes(&x.1)).unwrap_or_default();
        let plain = SearchableText::of(if at.0 == 0 && !quotes.is_empty() {
            text
        } else {
            ""
        });
        let found = quotes.iter().find_map(|q| plain.line_of(q));
        match found {
            Some(n) => Self {
                what,
                lines,
                at: (n, n),
                quoted: true,
                yarn,
            },
            None => Self {
                what,
                lines,
                at,
                quoted: false,
                yarn,
            },
        }
    }
}

/// Normalize typographic differences.
pub(crate) fn even(text: &str) -> String {
    let normalized = text
        .replace(['“', '”'], "\"")
        .replace(['‘', '’'], "'")
        .to_lowercase();
    normalized.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The quotations in a text that are long enough to be found. An opening quotation mark precedes a
/// word and a closing one follows it, so the inch mark in `14" wide` is neither.
pub(crate) fn quotes(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    for paragraph in text.split("\n\n").map(even) {
        let mut open = None;
        for (i, _) in paragraph.match_indices('"') {
            let (before, after) = (
                paragraph[..i].chars().next_back(),
                paragraph[i + 1..].chars().next(),
            );
            let opens = before.is_none_or(|c| c == ' ' || "([—*".contains(c))
                && after.is_some_and(|c| c != ' ');
            let closes =
                before.is_some_and(|c| c != ' ') && after.is_none_or(|c| !c.is_alphanumeric());
            if opens {
                open = Some(i + 1);
            } else if let Some(from) = open.take_if(|_| closes) {
                out.push(paragraph[from..i].replace(". . .", "…").replace("...", "…"));
            }
        }
    }
    let letters = |q: &str| q.chars().filter(|c| c.is_alphanumeric()).count();
    out.retain(|q| {
        q.split('…')
            .any(|q| q.trim().chars().count() >= 20 && letters(q) >= 12)
    });
    out
}

/// The answer that cites a page: in the turn that begins at `turn` or, if there is none, the
/// last one.
pub fn answer_citing_page(
    agent: &Agent,
    turn: Option<usize>,
    who: &str,
    file: &str,
) -> Option<String> {
    let (from, to) = turn.map_or((0, agent.entries.len()), |t| {
        (
            t,
            agent
                .turns()
                .into_iter()
                .find(|&x| x > t)
                .unwrap_or(agent.entries.len()),
        )
    });
    let own = uses_web(agent).then_some(agent.who.as_str());
    agent.entries[from.min(to)..to]
        .iter()
        .rev()
        .find_map(|(_, e)| {
            let Entry::Prose(t) = e else { return None };
            let is = |x: &Target| matches!(x, Target::Page(w, f, ..) if w == who && f == file);
            pages_in(t, agent, own).iter().any(is).then(|| t.clone())
        })
}

/// The pages cited in the answers of a thread, as subagent and file name.
pub fn cited_pages(agent: &Agent) -> Vec<(String, String)> {
    let own = uses_web(agent).then_some(agent.who.as_str());
    let said = agent.entries.iter().filter_map(|(_, e)| {
        if let Entry::Prose(t) = e {
            Some(t)
        } else {
            None
        }
    });
    let mut out: Vec<_> = said
        .flat_map(|t| pages_in(t, agent, own))
        .filter_map(|x| {
            if let Target::Page(who, file, ..) = x {
                Some((who, file))
            } else {
                None
            }
        })
        .collect();
    out.sort();
    out.dedup();
    out
}

/// Normalize a text for comparison: lowercase, single spaces, without link targets and formatting.
/// All other characters are kept, because they can change the meaning of a word or number.
pub(crate) fn bare(text: &str) -> String {
    let lowercase = text.to_lowercase();
    let mut plain = String::new();
    for (i, part) in lowercase.split("](").enumerate() {
        plain.push_str(if i == 0 {
            part
        } else {
            part.split_once(')').map_or(part, |x| x.1)
        });
    }
    // `⟦3⟧` is a link number added by Skein.
    let mut parts = plain.split('⟦');
    let mut text = parts.next().unwrap_or("").to_string();
    for part in parts {
        let rest = part
            .split_once('⟧')
            .filter(|x| x.0.bytes().all(|b| b.is_ascii_digit()));
        text.push_str(rest.map_or(part, |x| x.1));
    }
    let is = |c: Option<&char>, f: fn(&char) -> bool| c.is_some_and(f);
    let digit = |c: &char| c.is_ascii_digit();
    let word = |c: &char| c.is_alphanumeric();
    let mut all: Vec<char> = text
        .trim_start()
        .trim_start_matches(['>', '#', ' '])
        .chars()
        .collect();
    let beside = |all: &[char], i: usize| {
        (
            i.checked_sub(1).and_then(|i| all.get(i)).copied(),
            all.get(i + 1).copied(),
        )
    };
    let set = |i: usize| {
        let (before, after) = beside(&all, i);
        "*`\\".contains(all[i]) && !(is(before.as_ref(), digit) && is(after.as_ref(), digit))
    };
    all = (0..all.len())
        .filter(|&i| !set(i))
        .map(|i| all[i])
        .collect();
    let mut out = String::new();
    for (i, &c) in all.iter().enumerate() {
        let (before, after) = beside(&all, i);
        let (before, after) = (before.as_ref(), after.as_ref());
        if word(&c)
            || c == '_' && is(before, word) && is(after, word)
            || ".,:/".contains(c) && is(before, digit) && is(after, digit)
            || c == '.' && is(after, digit) && !is(before, word)
            || c == '#' && (is(before, word) || is(after, word))
        {
            out.push(c);
        } else if "-−–".contains(c)
            && is(after, |c| c.is_ascii_digit() || "$€£¥.".contains(*c))
            && !is(before, word)
        {
            out.push_str(" -");
        } else if c.is_whitespace()
            || c == '!' && !is(after, |c| *c == '=')
            || ".,:;/?'\"‘’“”„«»()[]{}|—–-−‐‑#_…•·".contains(c)
        {
            out.push(' ');
        } else {
            out.extend([' ', c, ' ']);
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// A page prepared for searching: its words, and the index of the last word of each line.
pub struct SearchableText {
    all: String,
    ends: Vec<usize>,
}

impl SearchableText {
    pub fn of(text: &str) -> Self {
        let mut searchable = Self {
            all: " ".into(),
            ends: Vec::new(),
        };
        for line in text.lines() {
            let words = bare(line);
            if !words.is_empty() {
                searchable.all += &words;
                searchable.all.push(' ');
            }
            searchable.ends.push(searchable.all.len());
        }
        searchable
    }

    /// The line at which a quotation starts, if all parts separated by `…` occur in order.
    fn line_of(&self, words: &str) -> Option<usize> {
        let (mut first, mut from) = (None, 0);
        for part in words.split('…').map(bare).filter(|p| !p.is_empty()) {
            let at = from + self.all[from..].find(&format!(" {part} "))? + 1;
            first = first.or(Some(at));
            from = at + part.len();
        }
        let first = first?;
        self.ends.iter().position(|&end| first < end).map(|i| i + 1)
    }
}

/// The page, and the row at which the cited lines start.
pub fn read_page(read: &Read, width: usize) -> (Page, usize) {
    let mut page = Page::new();
    for (i, t) in read.what.iter().enumerate() {
        put(
            &mut page,
            prose(t, if i == 0 { S::Bold } else { S::Dim }, 2, width),
        );
    }
    if read.at.0 > read.lines.len() {
        let notice = format!(
            "There is no line {}. The last line is {}.",
            read.at.0,
            read.lines.len()
        );
        put(&mut page, prose(&notice, S::Bad, 2, width));
    }
    if read.quoted {
        let notice = format!("Text similar to the quotation is at line {}.", read.at.0);
        put(&mut page, prose(&notice, S::Plain, 2, width));
    }
    gap(&mut page);
    let (digits, mut at) = (read.lines.len().max(1).to_string().len(), 0);
    for (i, t) in read.lines.iter().enumerate() {
        let is = (read.at.0..=read.at.1).contains(&(i + 1));
        if is && at == 0 {
            at = page.len();
        }
        let style = if is { S::Bold } else { S::Plain };
        for (k, row) in wrap_row(&vec![p(style, t)], width.saturating_sub(digits + 5))
            .into_iter()
            .enumerate()
        {
            let bar = if is {
                p(S::Yarn(read.yarn), "│")
            } else {
                p(S::Plain, " ")
            };
            let number_text = if k == 0 {
                format!(" {:>digits$}  ", i + 1)
            } else {
                " ".repeat(digits + 3)
            };
            put(
                &mut page,
                vec![[vec![p(S::Plain, " "), bar, p(S::Dim, number_text)], row].concat()],
            );
        }
    }
    (page, at)
}

pub fn opens_page(file: &str, line: usize) -> String {
    match (file.starts_with('s'), line) {
        (true, _) => "Enter shows the search results".into(),
        (_, 0) => "Enter opens the stored page".into(),
        (_, n) => format!("Enter opens line {n} of the stored page"),
    }
}

/// Whether this is a file name that a subagent uses for a page or search: `7.txt`, `s2.txt`.
pub(crate) fn is_page(file: &str) -> bool {
    let stem = file
        .strip_suffix(".txt")
        .map(|n| n.strip_prefix('s').unwrap_or(n));
    stem.is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
}

/// The addresses in a text, with any closing punctuation. An address within another one, as in a
/// web archive, is not returned separately.
pub(crate) fn addresses(text: &str) -> Vec<Option<&str>> {
    let mut out: Vec<Option<&str>> = Vec::new();
    for (at, _) in text.match_indices("https://") {
        let begin = text[..at].rfind(char::is_whitespace).map_or(0, |n| n + 1);
        let end = text[at..]
            .find(char::is_whitespace)
            .map_or(text.len(), |n| at + n);
        let (before, said) = (&text[begin..at], &text[at..end]);
        // Display `[address](address)` only once.
        let linked = before.ends_with("](");
        if linked
            && out
                .last()
                .is_some_and(|x| x.is_some_and(|x| said.starts_with(&format!("{x})"))))
        {
            continue;
        }
        let alone = linked || before.chars().all(|c| "([{<\"'“‘*_`|—-".contains(c));
        out.push(alone.then(|| said.split("](").next().unwrap_or(said)));
    }
    out
}

/// The page for an address, if a subagent of this thread read exactly this address, and the address
/// without closing punctuation.
pub(crate) fn read_there<'t>(agent: &Agent, mut said: &'t str) -> Option<(Target, &'t str)> {
    let read: Vec<_> = steps_of(agent)
        .flat_map(|s| s.sources.iter().map(move |(f, url)| (&s.name, f, url)))
        .collect();
    loop {
        let is =
            |url: &str| !url.is_empty() && url.trim_end_matches('/') == said.trim_end_matches('/');
        if let Some((name, file, _)) = read.iter().rev().find(|x| is(x.2)) {
            return Some((
                Target::Page(format!("{}/{name}", agent.who), file.to_string(), 0, 0),
                said,
            ));
        }
        said = said.strip_suffix(CLOSING)?;
    }
}

pub(crate) const CLOSING: fn(char) -> bool = |c| ".,:;!?)]>*_`'\"”’…".contains(c);

/// The pages cited in a text, by address or, if `own` read pages, by file name.
pub(crate) fn pages_in(text: &str, agent: &Agent, own: Option<&str>) -> Vec<Target> {
    let there = addresses(text)
        .into_iter()
        .flatten()
        .filter_map(|said| read_there(agent, said))
        .map(|x| x.0);
    own_pages(text, own)
        .into_iter()
        .map(|x| x.0)
        .chain(there)
        .collect()
}

pub(crate) fn own_pages(text: &str, own: Option<&str>) -> Vec<(Target, std::ops::Range<usize>)> {
    let Some(who) = own else { return Vec::new() };
    let named = crate::code::refs_at(text, is_page)
        .into_iter()
        .filter(|(r, _)| is_page(&r.path));
    let lines = |r: &Ref| if r.file { (0, 0) } else { (r.line, r.end) };
    named
        .map(|(r, at)| {
            (
                Target::Page(who.to_string(), r.path.clone(), lines(&r).0, lines(&r).1),
                at,
            )
        })
        .collect()
}

/// The addresses in an entry, matched to its rows. A row may contain only part of an address, which
/// would be a different one, so addresses are taken from the original text.
#[derive(Default)]
pub(crate) struct Named {
    all: Vec<(String, Option<Target>)>,
    /// In a table, the order may differ from that in the text.
    table: bool,
    next: usize,
}

impl Named {
    /// `shown`: the number of addresses that start in its rows. If it differs, no addresses
    /// are linked.
    fn of(agent: &Agent, entry: &Entry, shown: usize) -> Self {
        let (Entry::Prose(t) | Entry::You { text: t, .. }) = entry else {
            return Self::default();
        };
        let all = addresses(t).into_iter().map(|said| {
            match said.map(|said| (said, read_there(agent, said))) {
                Some((_, Some((to, url)))) => (url.to_string(), Some(to)),
                Some((said, None)) => (said.to_string(), None),
                None => (String::new(), None),
            }
        });
        let all: Vec<_> = all.collect();
        let table = t.lines().any(|l| l.trim_start().starts_with('|'));
        Self {
            all: if all.len() == shown { all } else { Vec::new() },
            table,
            next: 0,
        }
    }

    fn in_row(&mut self, text: &str) -> Vec<(Target, std::ops::Range<usize>)> {
        let mut out = Vec::new();
        for (from, _) in text.match_indices("https://") {
            let same = |url: &str| -> usize {
                text[from..]
                    .chars()
                    .zip(url.chars())
                    .take_while(|(x, y)| x == y)
                    .map(|x| x.0.len_utf8())
                    .sum()
            };
            // The address continues to its end or to the end of the row.
            let fits = |url: &str| {
                let matched = same(url);
                let rest = &text[from + matched..];
                let rest = &rest[..rest.find(char::is_whitespace).unwrap_or(rest.len())];
                if matched == url.len() {
                    rest.chars().all(CLOSING)
                } else {
                    text[from + matched..].trim().is_empty()
                }
            };
            let one = self.all.get(self.next).filter(|x| fits(&x.0));
            self.next += 1;
            let sure = !self.table
                || self
                    .all
                    .iter()
                    .filter(|x| fits(&x.0))
                    .all(|x| Some(&x.1) == one.map(|x| &x.1));
            if let Some((url, Some(to))) = one.filter(|_| sure) {
                out.push((to.clone(), from..from + same(url)));
            }
        }
        out
    }
}

/// Add links to references and numbered output in the rows of a page. A link can only display
/// something, so text written by a model can never trigger an action. `from`: the entry to which
/// each row belongs.
pub(crate) fn link_references(
    page: &mut Page,
    agent: &Agent,
    from: &[usize],
    details: &DetailIndex,
) {
    let mut named: Vec<Target> = Vec::new();
    let mut link = |t: Target| {
        // Number identical references, so that they remain stable when others are added.
        let index = named.iter().filter(|x| **x == t).count();
        named.push(t.clone());
        Target::Link(index, Box::new(t))
    };
    // A changed file may not have been read before.
    let is_now = |e: &'_ Entry| match e {
        Entry::Tool { verb, arg, .. } if is_change(verb) && verb != "deleted" => Some(arg.clone()),
        _ => None,
    };
    let changed: std::collections::HashSet<String> = agent
        .entries
        .iter()
        .filter_map(|(_, e)| is_now(e))
        .collect();
    let refs_at =
        |t: &str| crate::code::refs_at(t, |p| changed.contains(p) || agent.evidence().knows(p));
    let own = uses_web(agent).then_some(agent.who.as_str());
    // Consecutive file reads are combined in one row. Each name belongs to a separate step.
    let mut taken = std::collections::HashSet::new();
    let mut step = |by: usize, r: &Ref| {
        let own = |j: &usize| matches!(&agent.entries[*j].1, Entry::Tool { arg, .. } if crate::code::refs_in(arg, |p| agent.evidence().knows(p)).contains(r));
        let mut steps = (by..by + span(agent, by)).filter(own);
        let step_index = steps
            .clone()
            .find(|j| !taken.contains(j))
            .or(steps.next())
            .unwrap_or(by);
        taken.insert(step_index);
        step_index
    };
    // A list of line numbers can continue in the next row: `a.rs:3-5,` followed by `9-12`.
    let mut open: Option<(String, usize)> = None;
    let mut shown = std::collections::HashMap::<usize, usize>::new();
    for (l, &by) in page.iter().zip(from) {
        *shown.entry(by).or_default() += l
            .row
            .iter()
            .map(|x| x.1.matches("https://").count())
            .sum::<usize>();
    }
    let mut web: std::collections::HashMap<usize, Named> = shown
        .into_iter()
        .filter(|x| x.1 > 0)
        .map(|(by, n)| (by, Named::of(agent, &agent.entries[by].1, n)))
        .collect();
    for (line, &by) in page.iter_mut().zip(from) {
        let mut out = Row::new();
        for (s, t) in std::mem::take(&mut line.row) {
            let mut done = 0;
            // The content of a change contains no references.
            let mut refs = if matches!(s, S::Good | S::Bad) {
                Vec::new()
            } else {
                refs_at(&t)
            };
            if !t.trim().is_empty() {
                if let Some((path, _)) = open.take().filter(|o| o.1 == by) {
                    let (start, first) = (t.len() - t.trim_start().len(), format!("{path}:1, "));
                    let more = refs_at(&format!("{first}{}", t.trim_start()));
                    let more = more.into_iter().skip(1).take_while(|(r, at)| {
                        r.path == path && !t[start + at.start - first.len()..].starts_with(&path)
                    });
                    refs.splice(
                        0..0,
                        more.map(|(r, at)| {
                            (
                                r,
                                at.start - first.len() + start..at.end - first.len() + start,
                            )
                        }),
                    );
                }
                open = refs
                    .last()
                    .filter(|(r, at)| !r.file && t[at.end..].trim_end() == ",")
                    .map(|(r, _)| (r.path.clone(), by));
            }
            let mut pages = own_pages(&t, own);
            pages.extend(web.get_mut(&by).map(|n| n.in_row(&t)).unwrap_or_default());
            pages.sort_by_key(|x| x.1.start);
            let mut pages = pages.into_iter().peekable();
            for (r, at) in refs
                .into_iter()
                .filter(|(r, _)| own.is_none() || !is_page(&r.path))
            {
                while let Some((to, at)) = pages.next_if(|x| x.1.start < at.start) {
                    out.push((s, t[done..at.start].to_string()));
                    line.links.push((out.len(), link(to)));
                    out.push((S::Link(agent.color), t[at.clone()].to_string()));
                    done = at.end;
                }
                if at.start < done {
                    continue;
                }
                out.push((s, t[done..at.start].to_string()));
                // Without a line number, the reference is only to the file.
                let by = (!r.file).then(|| {
                    if quiet(&agent.entries[by].1) {
                        step(by, &r)
                    } else {
                        by
                    }
                });
                line.links
                    .push((out.len(), link(Target::Code(r.path, r.line, r.end, by))));
                out.push((S::Link(agent.color), t[at.clone()].to_string()));
                done = at.end;
            }
            for (to, at) in pages {
                out.push((s, t[done..at.start].to_string()));
                line.links.push((out.len(), link(to)));
                out.push((S::Link(agent.color), t[at.clone()].to_string()));
                done = at.end;
            }
            let rest = &t[done..];
            // ` · /3` at the right edge of a step.
            let output = rest.rfind("· /").and_then(|at| {
                Some((
                    at + "· ".len(),
                    rest[at + "· /".len()..].parse::<usize>().ok()?,
                ))
            });
            if let Some((at, i)) = output.and_then(|(at, no)| Some((at, details.find(no)?))) {
                out.push((s, rest[..at].to_string()));
                line.links.push((out.len(), link(Target::Detail(i))));
                out.push((S::Link(agent.color), rest[at..].to_string()));
            } else {
                out.push((s, rest.to_string()));
            }
        }
        line.row = out;
    }
}

/// A row that is not part of an answer, wrapped, with links to its references. They are
/// determined before wrapping, because a truncated name could refer to something else.
/// `target_for`: resolves each reference.
pub(crate) fn linked_rows(
    row: Row,
    agent: &Agent,
    width: usize,
    target_for: impl Fn(&Ref) -> Option<Target>,
) -> Vec<Line> {
    let (mut whole, mut to) = (Row::new(), Vec::new());
    for (s, t) in row {
        let mut done = 0;
        if t.contains(['/', ':']) {
            for (r, at) in crate::code::refs_at(&t, |_| false) {
                let Some(target) = target_for(&r)
                    .filter(|target| !to.iter().any(|(_, existing)| target == existing))
                else {
                    continue;
                };
                whole.extend([
                    (s, t[done..at.start].to_string()),
                    p(S::Link(agent.color), &t[at.clone()]),
                ]);
                to.push((at.len(), target));
                done = at.end;
            }
        }
        whole.push((s, t[done..].to_string()));
    }
    let mut pending_links = to.into_iter();
    let mut remaining_bytes = 0usize;
    let mut lines = Vec::new();
    for (i, row) in wrap_row(&whole, width).into_iter().enumerate() {
        let mut line = Line {
            tail: i > 0,
            ..Line::default()
        };
        for (span_index, (style, text)) in row.iter().enumerate() {
            if !matches!(style, S::Link(_)) {
                continue;
            }
            // The rest of a name that started in the previous row.
            if remaining_bytes == 0 {
                if let Some((len, target)) = pending_links.next() {
                    remaining_bytes = len;
                    line.links.push((span_index, target));
                }
            }
            remaining_bytes = remaining_bytes.saturating_sub(text.len());
        }
        line.row = row;
        lines.push(line);
    }
    lines
}

/// A source file. A vertical line marks the lines to which this conversation refers, at their
/// current position. It is dashed if only the line number matches.
pub fn source(
    agent: &Agent,
    path: &str,
    marked: Option<(usize, usize)>,
    cited: Option<&Cite>,
    now: Ms,
    width: usize,
) -> Page {
    let Some(lines) = crate::code::read(path) else {
        return vec![Line {
            row: vec![p(S::Bad, format!("can't read {path}"))],
            ..Line::default()
        }];
    };
    let (mut touched, mut spoke) = (
        std::collections::HashMap::new(),
        std::collections::HashMap::new(),
    );
    let turns = agent.turns();
    for (i, r, c) in named(agent, path) {
        let by = if let CitationStatus::Here(by) = c.status {
            by
        } else {
            0
        };
        // Next to the first line of a reference, display the user's question from that turn. →
        // opens it.
        let first = r
            .line
            .checked_add_signed(by)
            .filter(|n| c.refers_to_line(*n) == Some(true));
        if let (true, Some(n), Some(&t)) =
            (width >= WIDE, first, turns.iter().rev().find(|&&t| t <= i))
        {
            if let Entry::You { text, .. } = &agent.entries[t].1 {
                let when = if agent.timed {
                    format!("{}  ", clock(agent.entries[t].0, now))
                } else {
                    String::new()
                };
                spoke.insert(n, when + &one_line(text));
            }
        }
        for no in (r.line..=r.end.min(r.line + 400)).filter_map(|n| n.checked_add_signed(by)) {
            if let Some(sure) = c.refers_to_line(no) {
                *touched.entry(no).or_insert(false) |= sure;
            }
        }
    }
    let mut page = Page::new();
    let line_count = lines.len();
    put(
        &mut page,
        spread(
            vec![p(S::Plain, "  "), p(S::Bold, path.to_string())],
            vec![p(
                S::Dim,
                format!("{} · current version", plural(line_count, "line")),
            )],
            width,
        ),
    );
    if let Some(c) = cited {
        put(&mut page, cite_rows(c, now, width));
    }
    gap(&mut page);
    let digits = line_count.to_string().len();
    let hash = [".py", ".sh", ".toml", ".rb"]
        .iter()
        .any(|k| path.ends_with(k));
    for (i, l) in lines.iter().enumerate() {
        let no = i + 1;
        let trimmed = l.trim_start();
        let style = if trimmed.starts_with("//") || (hash && trimmed.starts_with('#')) {
            S::Dim
        } else {
            S::Plain
        };
        let bar = match touched.get(&no) {
            Some(true) => p(S::Yarn(agent.color), "│"),
            Some(false) => p(S::Yarn(agent.color), "┊"),
            None => p(S::Plain, " "),
        };
        let inside = marked.is_some_and(|(from, to)| (from..=to).contains(&no));
        let indent = (l.len() - trimmed.len()).min(24) + 2;
        let room = width.saturating_sub(digits + 4);
        let mut first = true;
        // The path is relative to the thread's directory. If a parent directory contains a file
        // with the same relative path, the reference is ambiguous.
        let target_for = |reference: &Ref| {
            let mut nearer = path
                .match_indices('/')
                .map(|(index, _)| format!("{}/{}", &path[..index], reference.path));
            let sure =
                reference.path != path && !nearer.any(|nearer| crate::code::is_here(&nearer));
            sure.then(|| {
                Target::Link(
                    no,
                    Box::new(Target::Code(
                        reference.path.clone(),
                        reference.line,
                        reference.end,
                        None,
                    )),
                )
            })
        };
        let max_width = room
            .saturating_sub(indent)
            .max(20)
            .max(if display_width(l) <= room { room } else { 0 });
        for line in linked_rows(vec![(style, l.clone())], agent, max_width, target_for) {
            let num = if first {
                format!(" {no:>digits$}")
            } else {
                " ".repeat(digits + 1)
            };
            let mut row = vec![
                bar.clone(),
                p(if inside { S::Here } else { S::Dim }, num),
                p(
                    S::Plain,
                    if first {
                        "  ".into()
                    } else {
                        " ".repeat(2 + indent)
                    },
                ),
            ];
            let links = line
                .links
                .into_iter()
                .map(|(i, t)| (i + row.len(), t))
                .collect();
            row.extend(line.row);
            if let Some(words) = spoke.remove(&no) {
                let at = row_width(&row).max(digits + 104) + 2;
                if width >= at + 24 {
                    row.push(p(S::Plain, " ".repeat(at - row_width(&row))));
                    row.push(p(S::Dim, cut(&words, width - at)));
                }
            }
            page.push(Line {
                row,
                to: Some(Target::Line(no)),
                tail: !first,
                links,
            });
            first = false;
        }
    }
    page
}

/// An overview of a long conversation, using the user's own messages and not summaries.
pub fn turns(agent: &Agent, now: Ms, width: usize, only: Option<(&str, usize)>) -> Page {
    let mut page = Page::new();
    let starts = agent.turns();
    let about = only.map(|(path, line)| about_line(agent, path, line));
    let what = match (&about, only) {
        (Some(v), Some((path, line))) => {
            let times = |n: usize| {
                if n == 1 {
                    "once".to_string()
                } else {
                    format!("{n} times")
                }
            };
            match (
                v.iter().filter(|x| x.verified).count(),
                v.iter().filter(|x| x.line_number_only).count(),
            ) {
                (sure, 0) => format!("  {path}:{line} was mentioned {}", times(sure)),
                (0, n) => format!(
                    "  {path}:{line} was mentioned {}, by line number only",
                    times(n)
                ),
                (sure, n) => {
                    format!(
                        "  {path}:{line} was mentioned {}, and {} by line number only",
                        times(sure),
                        times(n)
                    )
                }
            }
        }
        _ => format!("  {}", plural(starts.len(), "turn")),
    };
    put(
        &mut page,
        vec![vec![
            p(S::YarnBold(agent.color), agent.name.clone()),
            p(S::Plain, what),
        ]],
    );
    gap(&mut page);
    for (k, &i) in starts.iter().enumerate() {
        let (at, Entry::You { text, .. }) = &agent.entries[i] else {
            continue;
        };
        let came = about.as_ref().map(|v| v.iter().find(|x| x.turn == i));
        if matches!(came, Some(None)) {
            continue;
        }
        let end = starts.get(k + 1).copied().unwrap_or(agent.entries.len());
        // Display long pauses for orientation.
        if k > 0 && about.is_none() {
            let quiet = at.saturating_sub(agent.entries[i - 1].0);
            if agent.timed && quiet > 20 * 60 * 1000 {
                put(
                    &mut page,
                    vec![
                        Row::new(),
                        vec![p(
                            S::Dim,
                            format!(
                                "  {} later",
                                dur(quiet)
                                    .split(" min")
                                    .next()
                                    .map_or(String::new(), |t| t.to_string() + " min")
                            ),
                        )],
                        Row::new(),
                    ],
                );
            }
        }
        let time = if agent.timed {
            format!("{}  ", clock(*at, now))
        } else {
            String::new()
        };
        let head = vec![p(S::Plain, "  "), p(S::Dim, time.clone())];
        let room = width.saturating_sub(row_width(&head));
        let says = agent.entries[i..end]
            .iter()
            .rev()
            .find_map(|(_, e)| {
                if let Entry::Prose(t) = e {
                    Some(first_words(t))
                } else {
                    None
                }
            })
            .unwrap_or_default();
        let says = match came.flatten() {
            Some(x) if !x.verified => format!("may refer to a different line · {says}"),
            Some(x) if x.line_number_only => {
                format!("one reference is to this line, another is unclear · {says}")
            }
            _ => says,
        };
        let rows = vec![
            [head, vec![p(S::Bold, cut(&one_line(text), room))]].concat(),
            vec![
                p(S::Plain, " ".repeat(2 + display_width(&time))),
                p(S::Dim, cut(&says, room)),
            ],
        ];
        link(&mut page, rows, Target::Turn(i));
    }
    page
}

/// A single turn as a page with links. The text is the same as in the scrollback.
pub fn one_turn(agent: &Agent, from: usize, width: usize) -> Page {
    let turns = agent.turns();
    let at = turns.iter().position(|&t| t == from).unwrap_or(0);
    let to = turns.get(at + 1).copied().unwrap_or(agent.entries.len());
    let details = DetailIndex::of(agent);
    let (mut page, mut belongs, mut i) = (Page::new(), Vec::new(), from);
    while i < to {
        let span_count = span(agent, i).min(to - i);
        put(&mut page, entry_rows_with(agent, i, width, &details));
        belongs.resize(page.len(), i);
        i += span_count;
    }
    page.remove(0);
    belongs.remove(0);
    link_references(&mut page, agent, &belongs, &details);
    for (line, &i) in page.iter_mut().zip(&belongs) {
        let Entry::Tool { sent, .. } = &agent.entries[i].1 else {
            continue;
        };
        // The name follows the symbol for its state.
        let at = line
            .row
            .iter()
            .position(|x| !x.1.trim().is_empty() && sent.iter().any(|s| s.name == x.1.trim()));
        if let (Some(at), false) = (at, agent.is_subagent()) {
            let to = Target::Talk(format!("{}/{}", agent.who, line.row[at].1.trim()));
            line.links = vec![(at, Target::Link(i, Box::new(to)))];
            line.row[at].0 = S::Link(agent.color);
            // Padding is not part of the name.
            let name = line.row[at].1.trim_end().len();
            let fill = line.row[at].1.split_off(name);
            line.row.insert(at + 1, p(S::Plain, fill));
        }
    }
    gap(&mut page);
    // Links to the previous and next turns.
    let near = |i: usize, word: &str| -> (Vec<Row>, Target) {
        let text = if let Entry::You { text, .. } = &agent.entries[turns[i]].1 {
            one_line(text)
        } else {
            String::new()
        };
        (
            vec![vec![
                p(S::Dim, format!("  {word}  ")),
                p(S::Plain, cut(&text, width.saturating_sub(12))),
            ]],
            Target::Turn(turns[i]),
        )
    };
    if at > 0 {
        let (rows, to) = near(at - 1, "before");
        link(&mut page, rows, to);
    }
    if at + 1 < turns.len() {
        let (rows, to) = near(at + 1, "after ");
        link(&mut page, rows, to);
    }
    page
}

/// A turn that refers to a line: either verified, by line number only, or both.
pub struct ReferringTurn {
    pub turn: usize,
    pub verified: bool,
    pub line_number_only: bool,
}

/// The turns that refer to a line at its current position.
pub fn about_line(agent: &Agent, path: &str, line: usize) -> Vec<ReferringTurn> {
    let turns = agent.turns();
    let mut out: Vec<ReferringTurn> = Vec::new();
    for (i, _, c) in named(agent, path) {
        let Some(sure) = c.refers_to_line(line) else {
            continue;
        };
        let Some(&turn) = turns.iter().rev().find(|&&t| t <= i) else {
            continue;
        };
        match out.iter_mut().find(|x| x.turn == turn) {
            Some(x) => {
                (x.verified, x.line_number_only) = (x.verified | sure, x.line_number_only | !sure)
            }
            None => out.push(ReferringTurn {
                turn,
                verified: sure,
                line_number_only: !sure,
            }),
        }
    }
    out
}

/// The most recently used conversation, for continuing it.
pub fn last_conversation(model: &Model) -> Option<&Agent> {
    last_conversation_of(model, |_| true)
}

/// The most recently used conversation in the current directory.
pub fn last_conversation_here(model: &Model) -> Option<&Agent> {
    last_conversation_of(model, |a| {
        a.folder.as_deref().is_none_or(crate::code::starts_in)
    })
}

pub fn last_conversation_of(model: &Model, fits: impl Fn(&Agent) -> bool) -> Option<&Agent> {
    let said = |a: &Agent| {
        a.entries
            .iter()
            .rev()
            .find(|(_, e)| matches!(e, Entry::You { .. }))
            .map_or(0, |e| e.0)
    };
    model
        .assignments()
        .filter(|a| !a.away && fits(a))
        .max_by_key(|a| said(a))
}

pub(crate) const NOTHING: &str = "Nothing needs your attention.";

/// `start_problem`: why a new thread cannot be started. `role`: the selected role, which is
/// described further below the input line. `writes`: whether a new thread can change files.
/// `blind`: set if it has no file access, and whether it can use the web. `resume`: whether to
/// offer the previous thread of this directory.
#[allow(clippy::too_many_arguments)]
pub fn start_page(
    model: &Model,
    start_problem: Option<&str>,
    role: Option<&str>,
    writes: bool,
    blind: Option<bool>,
    resume: bool,
    backgrounded: &[String],
    width: usize,
) -> Vec<Row> {
    let mut all = attention_summary(model);
    if start_problem.is_some() {
        // Omit this text if no question can be asked.
        all.iter_mut()
            .for_each(|r| r.retain(|part| part.1 != NOTHING));
    }
    let mut out: Vec<Row> = all.iter().flat_map(|r| wrap_row(r, width)).collect();
    if let Some(why) = start_problem {
        if model.agents.is_empty() {
            out.clear();
        } else {
            out.push(Row::new());
        }
        out.push(vec![p(S::Need, "Skein is not ready yet.")]);
        let mut why = why.to_string();
        if let Some(first) = why.get_mut(..1) {
            first.make_ascii_uppercase();
        }
        let end = if why.ends_with('?') { "" } else { "." };
        out.extend(prose(&format!("{why}{end}"), S::Plain, 0, width));
    } else if model.agents.is_empty() {
        out.truncate(1);
        if writes {
            out.extend(prose(
                "Describe what to do in this directory. Its files can be changed, except .git, keys and the settings of editors and agents. /undo reverts changes.",
                S::Dim,
                0,
                width,
            ));
        } else if let Some(web) = blind {
            let words = if web {
                "Ask anything. This role has no file access, but can use the web."
            } else {
                "Ask anything. This role has no file access. To allow web access, use /role."
            };
            out.extend(prose(words, S::Dim, 0, width));
        } else if role.is_none() {
            let words = "Ask about this directory. Its files can be read but not changed. To allow changes, use Shift-Tab or /role.";
            out.extend(prose(words, S::Dim, 0, width));
        }
    }
    let previous = if resume {
        last_conversation_here(model)
    } else {
        None
    };
    if let Some(a) = previous {
        out.push(Row::new());
        out.extend(spread(
            vec![
                mark(a),
                p(S::Plain, " "),
                p(S::YarnBold(a.color), a.name.clone()),
            ],
            vec![p(S::Dim, clock(a.last, model.now))],
            width,
        ));
        let words = a.entries.iter().rev().find_map(|(_, e)| {
            if let Entry::You { text, .. } = e {
                Some(one_line(text))
            } else {
                None
            }
        });
        out.push(vec![p(
            S::Dim,
            format!("  {}", cut(&words.unwrap_or_default(), width - 2)),
        )]);
    } else if !backgrounded.is_empty() && start_problem.is_none() {
        out.push(Row::new());
        for who in backgrounded {
            let Some(a) = model.get(who) else {
                continue;
            };
            let subs = model.subagents(&a.who);
            let sub_busy = subs.iter().filter(|s| s.busy()).count();
            let status = if !model.asks_of(&a.who).is_empty() {
                "needs you".to_string()
            } else if sub_busy > 0 {
                format!(
                    "{} · {} working",
                    a.state.word(),
                    plural(sub_busy, "subagent")
                )
            } else {
                a.state.word().to_string()
            };
            let status_style = if !model.asks_of(&a.who).is_empty() {
                S::Need
            } else {
                state_style(&a.state)
            };
            out.extend(spread(
                vec![
                    mark(a),
                    p(S::Plain, " "),
                    p(S::Yarn(a.color), a.name.clone()),
                    p(S::Dim, "  "),
                    p(status_style, status),
                ],
                vec![p(S::Dim, clock(a.last, model.now))],
                width,
            ));
        }
    }
    out
}

/// Lowercased searchable text and the last query's match list, built on first use for a
/// `Model`. A new `Model` starts with an empty cache. File names and current-file lines are
/// replaced when their cached snapshot changes.
#[derive(Default)]
pub(crate) struct SearchCache {
    corpus: Option<Corpus>,
    files: Option<FileNames>,
    files_rev: u64,
    file_lines: Option<FileLines>,
    file_lines_rev: u64,
    results: Option<CachedResults>,
}

struct Corpus {
    agents: Vec<AgentIndex>,
}

struct AgentIndex {
    name: String,
    title: String,
    combined: String,
    turns: Vec<TurnIndex>,
}

struct TurnIndex {
    start: usize,
    entries: Vec<IndexedEntry>,
}

enum IndexedEntry {
    You {
        entry: usize,
        lower: String,
    },
    Prose {
        entry: usize,
        lines: Vec<IndexedLine>,
    },
}

struct IndexedLine {
    lower: String,
    start: usize,
    len: usize,
}

struct FileNames {
    source: Arc<Vec<String>>,
    lower: Vec<String>,
}

struct FileLines {
    source: Arc<Vec<String>>,
    lower: Vec<String>,
}

struct ResultKey {
    wanted: String,
    here: Option<String>,
    file: Option<String>,
    file_lines_rev: Option<u64>,
    files_rev: u64,
}

impl ResultKey {
    fn matches(&self, other: &Self) -> bool {
        self.wanted == other.wanted
            && self.here == other.here
            && self.file == other.file
            && self.file_lines_rev == other.file_lines_rev
            && self.files_rev == other.files_rev
    }
}

struct CachedResults {
    key: ResultKey,
    matches: Vec<(u32, Match)>,
}

enum Match {
    /// A line of the current file, by zero-based line index.
    Line(usize),
    /// A thread whose name or title matched.
    Agent(usize),
    /// A message in a turn: the agent, turn start, entry, and prose line span if it is prose.
    Turn {
        agent: usize,
        turn: usize,
        entry: usize,
        line: Option<(usize, usize)>,
    },
    /// A file name, by index into the cached file list.
    File(usize),
}

impl SearchCache {
    fn ensure_corpus(&mut self, agents: &[Agent]) {
        if self.corpus.is_some() {
            return;
        }
        let agents = agents
            .iter()
            .map(|agent| {
                let turns = agent.turns();
                let indexed_turns = turns
                    .iter()
                    .enumerate()
                    .map(|(k, &start)| {
                        let end = turns.get(k + 1).copied().unwrap_or(agent.entries.len());
                        let entries = agent.entries[start..end]
                            .iter()
                            .enumerate()
                            .filter_map(|(offset, (_, entry))| match entry {
                                Entry::You { text, .. } => Some(IndexedEntry::You {
                                    entry: start + offset,
                                    lower: text.to_lowercase(),
                                }),
                                Entry::Prose(text) => Some(IndexedEntry::Prose {
                                    entry: start + offset,
                                    lines: text
                                        .lines()
                                        .map(|line| IndexedLine {
                                            lower: line.to_lowercase(),
                                            start: line.as_ptr() as usize - text.as_ptr() as usize,
                                            len: line.len(),
                                        })
                                        .collect(),
                                }),
                                _ => None,
                            })
                            .collect();
                        TurnIndex { start, entries }
                    })
                    .collect();
                AgentIndex {
                    name: agent.name.to_lowercase(),
                    title: agent.title.to_lowercase(),
                    combined: format!("{} {}", agent.name, agent.title).to_lowercase(),
                    turns: indexed_turns,
                }
            })
            .collect();
        self.corpus = Some(Corpus { agents });
    }

    fn ensure_files(&mut self, files: &Arc<Vec<String>>) -> u64 {
        let same = self.files.as_ref().is_some_and(|cached| {
            Arc::ptr_eq(&cached.source, files)
                // The file list is empty until the background read finishes, and `all` returns a
                // fresh empty `Arc` each time.
                || (files.is_empty() && cached.source.is_empty())
        });
        if !same {
            self.files = Some(FileNames {
                source: Arc::clone(files),
                lower: files.iter().map(|file| file.to_lowercase()).collect(),
            });
            self.files_rev += 1;
        }
        self.files_rev
    }

    fn ensure_file_lines(&mut self, lines: Option<&Arc<Vec<String>>>) -> Option<u64> {
        let lines = lines?;
        let same = self
            .file_lines
            .as_ref()
            .is_some_and(|cached| Arc::ptr_eq(&cached.source, lines));
        if !same {
            self.file_lines = Some(FileLines {
                source: Arc::clone(lines),
                lower: lines.iter().map(|line| line.to_lowercase()).collect(),
            });
            self.file_lines_rev += 1;
        }
        Some(self.file_lines_rev)
    }

    fn matches(
        &self,
        model: &Model,
        here: Option<&str>,
        file: Option<&str>,
        wanted: &str,
        words: &[&str],
        file_lines_rev: Option<u64>,
    ) -> Vec<(u32, Match)> {
        let corpus = self.corpus.as_ref().expect("corpus built before matching");
        let fits_words = |lower: &str| {
            lower.contains(wanted)
                || (words.len() > 1 && words.iter().all(|word| lower.contains(word)))
        };
        let mut out: Vec<(u32, Match)> = Vec::new();
        if file.is_some() {
            if let (Some(rev), Some(lines)) = (file_lines_rev, &self.file_lines) {
                if rev == self.file_lines_rev {
                    for (i, lower) in lines.lower.iter().enumerate() {
                        if lower.contains(wanted) {
                            out.push((0, Match::Line(i)));
                        }
                    }
                }
            }
        }
        let top = here.and_then(|h| h.split('/').next());
        for (ai, agent) in model.agents.iter().enumerate() {
            let index = &corpus.agents[ai];
            let mine = agent.who.split('/').next() == top;
            let near = if mine { 0 } else { 2 };
            // The open conversation is already visible.
            let open = file.is_none() && here == Some(agent.who.as_str());
            let name_or_title =
                fits_words(&index.name) || fits_words(&index.title) || fits_words(&index.combined);
            if name_or_title && !open {
                let rank = if index.name.contains(wanted) { 1 } else { 2 }
                    + u32::from(agent.is_subagent());
                out.push((rank, Match::Agent(ai)));
            }
            if index.turns.len() == 1 && name_or_title && !open {
                // The preview contains the complete text, which is already displayed above.
                continue;
            }
            for turn in index.turns.iter().rev() {
                let said = turn.entries.iter().find_map(|entry| match entry {
                    IndexedEntry::You { entry, lower } if lower.contains(wanted) => {
                        Some((0, *entry, None))
                    }
                    IndexedEntry::Prose { entry, lines } => lines
                        .iter()
                        .find(|line| line.lower.contains(wanted))
                        .map(|line| (1, *entry, Some((line.start, line.len)))),
                    _ => None,
                });
                if let Some((rank, entry, line)) = said {
                    out.push((
                        3 + near + rank,
                        Match::Turn {
                            agent: ai,
                            turn: turn.start,
                            entry,
                            line,
                        },
                    ));
                }
            }
        }
        if let Some(files) = &self.files {
            for (fi, lower) in files.lower.iter().enumerate() {
                if lower.contains(wanted) {
                    out.push((4, Match::File(fi)));
                }
            }
        }
        out.sort_by_key(|entry| entry.0);
        out
    }
}

fn jump_with(
    model: &Model,
    here: Option<&str>,
    file: Option<&str>,
    file_lines: Option<Arc<Vec<String>>>,
    files: Arc<Vec<String>>,
    query: &str,
    width: usize,
) -> Vec<(Row, Target)> {
    // Must match the comparison used by `skein search`. Multi-word queries also match thread names
    // and titles when every word appears in any order.
    let wanted = query.trim().to_lowercase();
    if wanted.is_empty() {
        return Vec::new();
    }
    let words: Vec<&str> = wanted.split_whitespace().collect();
    let mut cache = model.search.borrow_mut();
    cache.ensure_corpus(&model.agents);
    let files_rev = cache.ensure_files(&files);
    let file_lines_rev = cache.ensure_file_lines(file_lines.as_ref());
    let key = ResultKey {
        wanted: wanted.clone(),
        here: here.map(str::to_string),
        file: file.map(str::to_string),
        file_lines_rev,
        files_rev,
    };
    let stale = cache
        .results
        .as_ref()
        .is_none_or(|results| !results.key.matches(&key));
    if stale {
        let matches = cache.matches(model, here, file, &wanted, &words, file_lines_rev);
        cache.results = Some(CachedResults { key, matches });
    }
    let matches = &cache
        .results
        .as_ref()
        .expect("search results computed")
        .matches;
    let row = |a: Option<&Agent>, name: &str, text: &str| -> Row {
        let name_w = 24.min(width / 3);
        let style = a.map_or(S::Plain, |a| S::Yarn(a.color));
        vec![
            p(S::Plain, "  "),
            p(style, pad(name, name_w)),
            p(S::Plain, "  "),
            p(
                S::Dim,
                cut(&one_line(text), width.saturating_sub(name_w + 5)),
            ),
        ]
    };
    let mut out = Vec::with_capacity(matches.len());
    for (_, found) in matches {
        let (row, target) = match found {
            Match::Line(i) => {
                let path = file.expect("line matches require a file");
                let lines = cache
                    .file_lines
                    .as_ref()
                    .expect("line matches require file lines");
                let line = lines.source.get(*i).map_or("", String::as_str);
                (
                    row(None, &format!("line {}", i + 1), line.trim()),
                    Target::Code(path.into(), i + 1, i + 1, None),
                )
            }
            Match::Agent(ai) => {
                let agent = &model.agents[*ai];
                let preview = if agent.away {
                    format!("[archived] {}", one_line(&agent.title))
                } else {
                    agent.title.clone()
                };
                (
                    row(Some(agent), &agent.name, &preview),
                    Target::Talk(agent.who.clone()),
                )
            }
            Match::Turn {
                agent,
                turn,
                entry,
                line,
            } => {
                let agent = &model.agents[*agent];
                let text = match (line, &agent.entries[*entry].1) {
                    (None, Entry::You { text, .. }) => text.clone(),
                    (Some((start, len)), Entry::Prose(text)) => {
                        text.get(*start..*start + *len).unwrap_or("").to_string()
                    }
                    _ => String::new(),
                };
                let when = if agent.timed {
                    format!(
                        "{} {}",
                        agent.name,
                        clock(agent.entries[*turn].0, model.now)
                    )
                } else {
                    agent.name.clone()
                };
                (
                    row(Some(agent), &when, &text),
                    Target::At(agent.who.clone(), *turn, wanted.clone()),
                )
            }
            Match::File(fi) => {
                let files = cache
                    .files
                    .as_ref()
                    .expect("file matches require the file list");
                let path = &files.source[*fi];
                (
                    row(None, path.rsplit('/').next().unwrap_or(path), path),
                    Target::Code(path.clone(), 1, 1, None),
                )
            }
        };
        out.push((row, target));
    }
    out
}

/// All matches for a search, closest first: this file, this conversation, names, other
/// conversations, and file names. Results are updated while the user is typing.
pub fn jump(
    model: &Model,
    here: Option<&str>,
    file: Option<&str>,
    query: &str,
    width: usize,
) -> Vec<(Row, Target)> {
    if query.trim().is_empty() {
        return Vec::new();
    }
    let file_lines = file.and_then(crate::code::read);
    let files = crate::code::all();
    jump_with(model, here, file, file_lines, files, query, width)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::event::{Act, Ev, Event, PerformedAct, World};

    struct EmptyWorld;

    impl World for EmptyWorld {
        fn events(&self) -> Vec<Event> {
            Vec::new()
        }

        fn act(&mut self, _: Act) -> Result<PerformedAct, String> {
            Err("not supported here".into())
        }
    }

    fn ev(at: Ms, who: &str, ev: Ev) -> Event {
        Event {
            at,
            who: who.into(),
            ev,
        }
    }

    fn open(title: &str, lead: bool, timed: bool) -> Ev {
        Ev::Open {
            title: title.into(),
            role: "look".into(),
            route: "mock".into(),
            reach: String::new(),
            blind: false,
            files: crate::event::Files::Read,
            lead,
            timed,
        }
    }

    fn heard(id: &str, text: &str) -> Ev {
        Ev::Heard {
            id: id.into(),
            text: text.into(),
            lead: false,
        }
    }

    fn search_model() -> Model {
        let events = vec![
            ev(0, "alpha", open("Fix the heating pump", false, true)),
            ev(1, "alpha", Ev::Turn),
            ev(
                2,
                "alpha",
                Ev::Text("First prose line\r\nSecond line about CAFÉ\r\nÜber alles".into()),
            ),
            ev(3, "alpha", heard("m1", "please check the pump")),
            ev(4, "alpha", Ev::Turn),
            ev(5, "alpha", heard("m2", "Second turn message with Straße")),
            ev(
                6,
                "alpha",
                Ev::Text("More prose with zeta\nmulti word content\nneedle in alpha prose".into()),
            ),
            ev(7, "alpha", Ev::Done),
            ev(
                8,
                "alpha/sub",
                open("Investigate pump pressure", true, true),
            ),
            ev(9, "alpha/sub", Ev::Turn),
            ev(
                10,
                "alpha/sub",
                heard("s1", "Subagent question about heating"),
            ),
            ev(11, "alpha/sub", Ev::Text("subagent prose needle".into())),
            ev(12, "alpha/sub", Ev::Done),
            ev(
                13,
                "beta",
                open("Beta archived pleasure trip", false, false),
            ),
            ev(14, "beta", Ev::Turn),
            ev(15, "beta", heard("b1", "archived thread needle")),
            ev(
                16,
                "beta",
                Ev::Text("beta prose needle\nsecond beta line".into()),
            ),
            ev(17, "beta", Ev::Done),
            ev(18, "gamma", open("Single turn needle title", false, true)),
            ev(19, "gamma", Ev::Done),
            ev(
                20,
                "delta",
                open("Empty and unicode İSTANBUL ΣΟΦΙΑ", false, false),
            ),
            ev(21, "delta", Ev::Turn),
            ev(22, "delta", heard("d1", "unicode message İstanbul café")),
            ev(23, "delta", Ev::Text(String::new())),
            ev(24, "delta", Ev::Done),
        ];
        let mut model = Model::build(&EmptyWorld, &events, 100_000);
        for agent in &mut model.agents {
            if agent.who == "alpha" {
                agent.name = "renamed-alpha".into();
            }
            if agent.who == "beta" {
                agent.away = true;
            }
        }
        model
    }

    /// The previous implementation, kept here to verify exact equivalence of the cached search.
    fn reference(
        model: &Model,
        here: Option<&str>,
        file: Option<&str>,
        file_lines: Option<&Arc<Vec<String>>>,
        files: &Arc<Vec<String>>,
        query: &str,
        width: usize,
    ) -> Vec<(Row, Target)> {
        let wanted = query.trim().to_lowercase();
        if wanted.is_empty() {
            return Vec::new();
        }
        let words: Vec<&str> = wanted.split_whitespace().collect();
        let fits = |t: &str| t.to_lowercase().contains(&wanted);
        let fits_words = |t: &str| {
            let lower = t.to_lowercase();
            lower.contains(&wanted) || (words.len() > 1 && words.iter().all(|w| lower.contains(w)))
        };
        let mut out: Vec<(u32, Row, Target)> = Vec::new();
        let row = |a: Option<&Agent>, name: &str, text: &str| -> Row {
            let name_w = 24.min(width / 3);
            let style = a.map_or(S::Plain, |a| S::Yarn(a.color));
            vec![
                p(S::Plain, "  "),
                p(style, pad(name, name_w)),
                p(S::Plain, "  "),
                p(
                    S::Dim,
                    cut(&one_line(text), width.saturating_sub(name_w + 5)),
                ),
            ]
        };
        if let Some(path) = file {
            if let Some(lines) = file_lines {
                for (i, l) in lines.iter().enumerate().filter(|(_, l)| fits(l)) {
                    out.push((
                        0,
                        row(None, &format!("line {}", i + 1), l.trim()),
                        Target::Code(path.into(), i + 1, i + 1, None),
                    ));
                }
            }
        }
        let top = here.and_then(|h| h.split('/').next());
        for agent in &model.agents {
            let mine = agent.who.split('/').next() == top;
            let near = if mine { 0 } else { 2 };
            let open = file.is_none() && here == Some(agent.who.as_str());
            let name_or_title = fits_words(&agent.name)
                || fits_words(&agent.title)
                || fits_words(&format!("{} {}", agent.name, agent.title));
            if name_or_title && !open {
                let preview = if agent.away {
                    format!("[archived] {}", one_line(&agent.title))
                } else {
                    agent.title.clone()
                };
                let rank = if fits(&agent.name) { 1 } else { 2 } + u32::from(agent.is_subagent());
                out.push((
                    rank,
                    row(Some(agent), &agent.name, &preview),
                    Target::Talk(agent.who.clone()),
                ));
            }
            let turns = agent.turns();
            if turns.len() == 1 && name_or_title && !open {
                continue;
            }
            for (k, &t) in turns.iter().enumerate().rev() {
                let end = turns.get(k + 1).copied().unwrap_or(agent.entries.len());
                let said = agent.entries[t..end].iter().find_map(|(_, e)| match e {
                    Entry::You { text, .. } if fits(text) => Some((0, text.clone())),
                    Entry::Prose(text) => {
                        text.lines().find(|l| fits(l)).map(|l| (1, l.to_string()))
                    }
                    _ => None,
                });
                if let Some((rank, text)) = said {
                    let when = if agent.timed {
                        format!("{} {}", agent.name, clock(agent.entries[t].0, model.now))
                    } else {
                        agent.name.clone()
                    };
                    out.push((
                        3 + near + rank,
                        row(Some(agent), &when, &text),
                        Target::At(agent.who.clone(), t, wanted.clone()),
                    ));
                }
            }
        }
        for file in files.iter().filter(|f| fits(f)) {
            out.push((
                4,
                row(None, file.rsplit('/').next().unwrap_or(file), file),
                Target::Code(file.clone(), 1, 1, None),
            ));
        }
        out.sort_by_key(|x| x.0);
        out.into_iter().map(|x| (x.1, x.2)).collect()
    }

    #[test]
    fn cached_search_matches_previous_results_for_broad_queries() {
        let model = search_model();
        let files = Arc::new(
            [
                "src/alpha.rs",
                "docs/Needle.md",
                "src/Über.rs",
                "src/pleasure.rs",
            ]
            .into_iter()
            .map(str::to_string)
            .collect::<Vec<_>>(),
        );
        let lines = Arc::new(
            [
                "let needle = 1;",
                "  Pump heating  ",
                "CAFÉ line",
                "needle second",
            ]
            .into_iter()
            .map(str::to_string)
            .collect::<Vec<_>>(),
        );
        let queries = [
            "",
            "   ",
            "pump",
            "Pump",
            "pump heating",
            "heating pump",
            "pump   heating",
            "HEATING PUMP",
            "café",
            "CAFÉ",
            "über",
            "ÜBER",
            "straße",
            "STRASSE",
            "İstanbul",
            "i̇stanbul",
            "istanbul",
            "ΣΟΦΙΑ",
            "σοφια",
            "ζ",
            "zeta",
            "second turn",
            "turn second",
            "needle",
            "NEEDLE",
            "alpha",
            "renamed",
            "sub",
            "archived",
            "pleasure",
            "single",
            "empty",
            "unicode",
            "prose",
            "line",
            "first line",
            "line first",
            "one two",
            "multi word",
            "word multi",
            "no-such-term",
            "check the pump",
            "pump check",
            "please",
            "please check",
            "archived needle",
            "needle archived",
            "beta",
            "gamma",
            "delta",
            "RENAMED-ALPHA",
            "CAFÉ line",
            "pump\nheating",
        ];
        type Context<'a> = (
            Option<&'a str>,
            Option<&'a str>,
            Option<&'a Arc<Vec<String>>>,
        );
        let contexts: [Context; 6] = [
            (None, None, None),
            (Some("alpha"), None, None),
            (Some("alpha/sub"), None, None),
            (Some("beta"), Some("src/alpha.rs"), Some(&lines)),
            (Some("gamma"), Some("missing/path.rs"), None),
            (Some("other"), Some("src/alpha.rs"), Some(&lines)),
        ];
        for width in [24, 80] {
            for &(here, file, file_lines) in &contexts {
                for query in queries {
                    let new = jump_with(
                        &model,
                        here,
                        file,
                        file_lines.map(Arc::clone),
                        Arc::clone(&files),
                        query,
                        width,
                    );
                    let old = reference(&model, here, file, file_lines, &files, query, width);
                    assert_eq!(
                        new, old,
                        "query {query:?}, here {here:?}, file {file:?}, width {width}"
                    );
                }
            }
        }
    }

    #[test]
    fn search_ranks_results_and_keeps_navigation_targets_stable() {
        let model = search_model();
        let files = Arc::new(vec!["docs/Needle.md".to_string()]);
        let lines = Arc::new(vec![
            "  first needle line  ".to_string(),
            "other".to_string(),
        ]);
        let query = "needle";
        let found = jump_with(
            &model,
            None,
            Some("src/alpha.rs"),
            Some(Arc::clone(&lines)),
            Arc::clone(&files),
            query,
            80,
        );
        let targets: Vec<Target> = found.iter().map(|entry| entry.1.clone()).collect();
        assert_eq!(targets[0], Target::Code("src/alpha.rs".into(), 1, 1, None));
        let at = |target: &Target| targets.iter().position(|found| found == target);
        let file = Target::Code("docs/Needle.md".into(), 1, 1, None);
        let gamma = Target::Talk("gamma".into());
        let beta = Target::At("beta".into(), 1, "needle".into());
        assert!(at(&gamma) < at(&file), "{targets:?}");
        assert!(at(&file) < at(&beta), "{targets:?}");
        assert!(at(&Target::At("alpha".into(), 3, "needle".into())).is_some());
        assert!(found[0]
            .0
            .iter()
            .any(|(_, text)| text.contains("first needle line")));

        // Repeated calls reuse the same match list and produce identical rows and targets.
        let again = jump_with(
            &model,
            None,
            Some("src/alpha.rs"),
            Some(Arc::clone(&lines)),
            Arc::clone(&files),
            query,
            80,
        );
        assert_eq!(again, found);
        // Changing the width changes row layout, not the targets used for selection.
        let narrow = jump_with(
            &model,
            None,
            Some("src/alpha.rs"),
            Some(Arc::clone(&lines)),
            Arc::clone(&files),
            query,
            24,
        );
        assert_eq!(
            narrow
                .iter()
                .map(|entry| entry.1.clone())
                .collect::<Vec<_>>(),
            targets
        );
    }

    #[test]
    fn search_cache_invalidates_when_threads_change() {
        let events = vec![
            ev(0, "thread", open("old searchword", false, true)),
            ev(1, "thread", Ev::Done),
        ];
        let first = Model::build(&EmptyWorld, &events, 1000);
        let files = Arc::new(Vec::new());
        let found = jump_with(
            &first,
            None,
            None,
            None,
            Arc::clone(&files),
            "searchword",
            80,
        );
        assert!(found[0]
            .0
            .iter()
            .any(|(_, text)| text.contains("old searchword")));

        let mut changed = events.clone();
        changed[0] = ev(0, "thread", open("new searchword", false, true));
        changed.push(ev(2, "fresh", open("another searchword", false, true)));
        let second = Model::build(&EmptyWorld, &changed, 1000);
        let found = jump_with(
            &second,
            None,
            None,
            None,
            Arc::clone(&files),
            "searchword",
            80,
        );
        assert_eq!(found.len(), 2);
        assert!(found.iter().all(|entry| !entry
            .0
            .iter()
            .any(|(_, text)| text.contains("old searchword"))));
        assert!(found[0]
            .0
            .iter()
            .any(|(_, text)| text.contains("new searchword")));
    }

    #[test]
    fn search_cache_invalidates_when_files_and_current_lines_change() {
        let model = search_model();
        let files_a = Arc::new(vec!["src/alpha.rs".to_string()]);
        let files_b = Arc::new(vec!["docs/alpha.md".to_string()]);
        let files_empty = Arc::new(Vec::new());

        let found = jump_with(
            &model,
            None,
            Some("src/alpha.rs"),
            Some(Arc::new(vec!["no match".to_string()])),
            Arc::clone(&files_a),
            "alpha",
            80,
        );
        assert!(found
            .iter()
            .any(|entry| entry.1 == Target::Code("src/alpha.rs".into(), 1, 1, None)));
        assert!(!found
            .iter()
            .any(|entry| entry.1 == Target::Code("docs/alpha.md".into(), 1, 1, None)));

        let found = jump_with(
            &model,
            None,
            Some("src/alpha.rs"),
            Some(Arc::new(vec!["no match".to_string()])),
            Arc::clone(&files_b),
            "alpha",
            80,
        );
        assert!(!found
            .iter()
            .any(|entry| entry.1 == Target::Code("src/alpha.rs".into(), 1, 1, None)));
        assert!(found
            .iter()
            .any(|entry| entry.1 == Target::Code("docs/alpha.md".into(), 1, 1, None)));

        let lines_a = Arc::new(vec!["first needle".to_string(), "second".to_string()]);
        let lines_b = Arc::new(vec!["first".to_string(), "second needle".to_string()]);
        let found = jump_with(
            &model,
            None,
            Some("src/alpha.rs"),
            Some(Arc::clone(&lines_a)),
            Arc::clone(&files_empty),
            "needle",
            80,
        );
        assert!(found
            .iter()
            .any(|entry| entry.1 == Target::Code("src/alpha.rs".into(), 1, 1, None)));
        assert!(!found
            .iter()
            .any(|entry| entry.1 == Target::Code("src/alpha.rs".into(), 2, 2, None)));

        let found = jump_with(
            &model,
            None,
            Some("src/alpha.rs"),
            Some(Arc::clone(&lines_b)),
            Arc::clone(&files_empty),
            "needle",
            80,
        );
        assert!(!found
            .iter()
            .any(|entry| entry.1 == Target::Code("src/alpha.rs".into(), 1, 1, None)));
        assert!(found
            .iter()
            .any(|entry| entry.1 == Target::Code("src/alpha.rs".into(), 2, 2, None)));
    }
}
