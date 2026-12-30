//! Determines whether a source reference still refers to the same text. This is based on the text
//! that the model received, not on the line number alone. It does not verify whether a line
//! supports a claim.

use crate::model::{Entry, Ms};
use crate::text::clean;
use std::collections::{BTreeMap, HashMap, HashSet};

/// Up to this many adjacent lines are compared on each side.
const CONTEXT_LINES: usize = 2;
/// Adjacent lines are compared only within this distance.
pub const REACH: usize = 6;
/// Larger numbers are not line numbers, because no file read here has more lines.
pub const MAX_LINE_NUMBER: usize = 10_000_000;

/// Lines of a file by number, as shown to the model.
pub type Seen = BTreeMap<usize, String>;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CitationStatus {
    /// Matching text was found, shifted by this signed line delta from the cited line.
    Here(isize),
    /// The text no longer exists in the file.
    Changed,
    /// There are several possible positions, or not enough text was shown.
    Unsure,
    /// None of these lines were shown in any output.
    Unseen,
    /// The file does not exist.
    Absent,
    /// The file may exist, but the application does not open it.
    Closed,
}

/// All lines of files that were shown in output, with the entries that contain them.
#[derive(Clone, Debug, Default)]
pub struct Evidence {
    lines: HashMap<String, BTreeMap<usize, Vec<(usize, String)>>>,
    /// Lines adjacent to omitted output, which may be incomplete.
    incomplete: HashMap<String, Vec<(usize, usize)>>,
    /// Entries whose output may contain lines that cannot be identified.
    unidentified: Vec<(usize, Unidentified)>,
}

impl Evidence {
    pub fn of(entries: &[(Ms, Entry)]) -> Self {
        let mut all = Self::default();
        for (i, (_, e)) in entries.iter().enumerate() {
            let Entry::Tool {
                verb,
                arg,
                out,
                cut,
                ..
            } = e
            else {
                continue;
            };
            if out.is_empty() {
                continue;
            }
            let got = match verb.as_str() {
                "ran" => shown(arg, out, *cut > 0),
                "read" => whole(arg, out, *cut > 0),
                _ => continue,
            };
            for (path, n, text) in got.lines {
                all.lines
                    .entry(path)
                    .or_default()
                    .entry(n)
                    .or_default()
                    .push((i, text));
            }
            for (path, n) in got.incomplete_lines {
                all.incomplete.entry(path).or_default().push((i, n));
            }
            if got.unidentified_files != Unidentified::Nothing {
                all.unidentified.push((i, got.unidentified_files));
            }
        }
        all
    }

    /// Whether entry `by` showed this line completely.
    pub fn shown_by(&self, by: usize, path: &str, line: usize) -> bool {
        self.lines
            .get(path)
            .and_then(|f| f.get(&line))
            .is_some_and(|v| v.iter().any(|(i, _)| *i == by))
    }

    /// Whether a file with this name was read, according to the available evidence.
    pub fn knows(&self, path: &str) -> bool {
        self.lines.contains_key(path)
            || self.incomplete.contains_key(path)
            || self.unidentified.iter().any(|h| h.1.names(path))
    }

    /// Whether lines `a` to `b` were or may have been read between two entries in a way that
    /// cannot be compared.
    pub fn reread(&self, path: &str, (a, b): (usize, usize), after: usize, by: usize) -> bool {
        let between = |i: &usize| (after + 1..by).contains(i);
        self.unidentified
            .iter()
            .any(|(i, h)| between(i) && h.names(path))
            || self
                .incomplete
                .get(path)
                .into_iter()
                .flatten()
                .any(|(i, n)| between(i) && (a..=b).contains(n))
    }

    /// The number of `missing` lines between `a` and `b`, not contained in `seen`, that may
    /// nevertheless have been shown before entry `by`.
    pub fn possibly_shown(
        &self,
        path: &str,
        (a, b): (usize, usize),
        seen: &[usize],
        missing: usize,
        by: usize,
    ) -> usize {
        if self
            .unidentified
            .iter()
            .any(|(i, h)| *i < by && (matches!(h, Unidentified::Any(_)) || h.names(path)))
        {
            return missing;
        }
        let lines = self
            .incomplete
            .get(path)
            .into_iter()
            .flatten()
            .filter(|(i, n)| *i < by && (a..=b).contains(n) && !seen.contains(n));
        lines
            .map(|x| x.1)
            .collect::<HashSet<_>>()
            .len()
            .min(missing)
    }

    /// The content shown for lines `start` to `end` and adjacent ones before entry `by`, and the
    /// last entry that showed one of these lines.
    pub fn before(&self, path: &str, start: usize, end: usize, by: usize) -> (Seen, Option<usize>) {
        let (mut seen, mut last) = (Seen::new(), None);
        for (n, v) in self
            .lines
            .get(path)
            .into_iter()
            .flat_map(|f| f.range(start.saturating_sub(REACH)..=end.saturating_add(REACH)))
        {
            if let Some((i, t)) = v.iter().rev().find(|(i, _)| *i < by) {
                seen.insert(*n, t.clone());
                if (start..=end).contains(n) {
                    last = last.max(Some(*i));
                }
            }
        }
        (seen, last)
    }
}

/// Find the current position of lines `start` to `end`.
pub fn follow(seen: &Seen, start: usize, end: usize, now: &[String]) -> CitationStatus {
    if start == 0 || start > end || end > MAX_LINE_NUMBER {
        return CitationStatus::Unsure;
    }
    let is_long_enough = |t: &str| t.trim().chars().count() > 8;
    let want: Vec<(usize, &str)> = seen
        .range(start..=end)
        .map(|(n, t)| (*n, t.as_str()))
        .collect();
    // Start with the longest line, because it has the fewest matches.
    let Some(&(n0, t0)) = want.iter().rev().max_by_key(|w| w.1.chars().count()) else {
        return CitationStatus::Unseen;
    };
    if !want
        .iter()
        .any(|w| w.1.contains(|c: char| c.is_alphanumeric() || c == '_'))
    {
        return CitationStatus::Unsure;
    }
    let at = |n: usize, by: isize| {
        n.checked_add_signed(by)
            .and_then(|n| n.checked_sub(1))
            .and_then(|i| now.get(i))
            .map(|l| l.trim_end())
    };
    let positions = now
        .iter()
        .enumerate()
        .filter(|(_, line)| line.trim_end() == t0)
        .map(|(index, _)| index as isize + 1 - n0 as isize);
    let positions: Vec<isize> = positions
        .filter(|&by| want.iter().all(|&(n, t)| at(n, by) == Some(t)))
        .collect();
    if positions.is_empty() {
        return CitationStatus::Changed;
    }
    let above = seen
        .range(start.saturating_sub(REACH)..start)
        .rev()
        .filter(|x| is_long_enough(x.1))
        .take(CONTEXT_LINES);
    let below = seen
        .range(end.saturating_add(1)..=end.saturating_add(REACH))
        .filter(|x| is_long_enough(x.1))
        .take(CONTEXT_LINES);
    let near: Vec<(usize, &str)> = above.chain(below).map(|(n, t)| (*n, t.as_str())).collect();
    let agree = |by: isize| near.iter().filter(|&&(n, t)| at(n, by) == Some(t)).count();
    let mut best: Vec<(usize, isize)> = positions.into_iter().map(|by| (agree(by), by)).collect();
    best.sort_unstable_by(|x, y| y.cmp(x));
    let (score, by) = best[0];
    let tie = best.get(1).is_some_and(|b| b.0 == score);
    let few = want.iter().filter(|w| is_long_enough(w.1)).count() + score < 2;
    // The majority of the adjacent lines shown must match, not just one.
    let doubted = !near.is_empty() && 2 * score <= near.len();
    if tie || few || doubted {
        CitationStatus::Unsure
    } else {
        CitationStatus::Here(by)
    }
}

// ---- analyzing output ----

/// The output of one part of a command, as far as it can be determined.
#[derive(Debug, PartialEq)]
enum Piece {
    /// Numbered lines of a file, from the first to the last, if specified.
    Lines(String, usize, Option<usize>),
    /// Requested lines whose numbers are not printed. The output may contain fewer.
    Span(String, usize, usize),
    /// Matches with line numbers in this file or directory or, if `None`, in any.
    Hits(Option<String>),
    /// The content of these files without line numbers.
    Raw(Vec<String>),
    /// Fixed text.
    Words(String),
    /// File names. These are harmless by themselves, but a name can look like any other output.
    Names,
    Other,
}

/// The files from which an output may have shown lines that cannot be identified.
#[derive(Clone, Debug, PartialEq)]
enum Unidentified {
    Nothing,
    Files(HashSet<String>),
    /// Any file. Contains the command, which may name a file.
    Any(String),
}

impl Unidentified {
    fn names(&self, path: &str) -> bool {
        match self {
            Unidentified::Nothing => false,
            Unidentified::Files(f) => f.contains(path),
            Unidentified::Any(command) => command.contains(path.rsplit('/').next().unwrap_or(path)),
        }
    }
}

/// The lines shown by an output: complete lines whose file and number are certain, as `(file,
/// number, text)`, lines that may be incomplete, and other possible content.
#[derive(Debug, PartialEq)]
struct Shown {
    lines: Vec<(String, usize, String)>,
    incomplete_lines: Vec<(String, usize)>,
    unidentified_files: Unidentified,
}

/// Normalize a path: `./src//a.rs` and `src/a.rs` are the same file.
pub fn plain(path: &str) -> String {
    let parts: Vec<&str> = path
        .split('/')
        .filter(|p| !p.is_empty() && *p != ".")
        .collect();
    format!(
        "{}{}",
        if path.starts_with('/') { "/" } else { "" },
        parts.join("/")
    )
}

/// The words of a command, with `;`, `|` and `&` as separate entries. `None` if it contains any
/// other shell syntax.
fn words(command: &str) -> Option<Vec<String>> {
    let (mut out, mut word, mut chars) = (Vec::new(), None::<String>, command.chars().peekable());
    while let Some(c) = chars.next() {
        match c {
            c if c.is_whitespace() => out.extend(word.take()),
            ';' | '|' | '&' => {
                out.extend(word.take());
                let mut mark = String::from(c);
                while let Some(m) = chars.next_if(|m| ";|&".contains(*m)) {
                    mark.push(m);
                }
                // Distinguish operators from the same characters in quotes.
                out.push(format!("\0{mark}"));
            }
            '\'' => {
                let word = word.get_or_insert_with(String::new);
                loop {
                    match chars.next()? {
                        '\'' => break,
                        c => word.push(c),
                    }
                }
            }
            '"' => {
                let word = word.get_or_insert_with(String::new);
                loop {
                    match chars.next()? {
                        '"' => break,
                        '\\' => match chars.next()? {
                            c @ ('"' | '\\') => word.push(c),
                            c => word.extend(['\\', c]),
                        },
                        '`' | '$' if chars.peek().is_some_and(|c| *c == '(') => return None,
                        c => word.push(c),
                    }
                }
            }
            '\\' => word.get_or_insert_with(String::new).push(chars.next()?),
            // The output of these cannot be determined from the command.
            '#' | '<' | '>' | '`' | '(' | ')' => return None,
            c => word.get_or_insert_with(String::new).push(c),
        }
    }
    out.extend(word);
    Some(out)
}

fn pieces(command: &str) -> Vec<Piece> {
    // After changing the directory, file names are ambiguous.
    let mut names = command.split(|c: char| !c.is_alphanumeric() && c != '_');
    if names.any(|w| ["cd", "pushd", "popd"].contains(&w)) {
        return vec![Piece::Other];
    }
    let Some(words) = words(command) else {
        return vec![Piece::Other];
    };
    let mut out = Vec::new();
    for part in words.split(|w| w == "\0;" || w == "\0&&") {
        let stages: Vec<Vec<&str>> = part
            .split(|w| w == "\0|")
            .map(|s| s.iter().map(String::as_str).collect())
            .collect();
        match piece(&stages) {
            Some(p) => out.extend(p),
            None => out.push(Piece::Other),
        }
    }
    out
}

/// Whether a command prints only file names, relative to its initial directory.
pub fn lists(command: &str) -> bool {
    pieces(command).iter().all(|p| *p == Piece::Names)
}

/// `head`, `head -40` or `head -n 40`: complete lines from the beginning. Returns the number,
/// if specified.
fn head(stage: &[&str]) -> Option<Option<usize>> {
    match stage {
        ["head"] => Some(Some(10)),
        ["head", "-n", n] => n.parse().ok().map(Some),
        ["head", n] => n.strip_prefix('-')?.parse().ok().map(Some),
        _ => None,
    }
}

/// The ranges of `sed -n '3,9p;12p'`.
fn ranges(spans: &str) -> Option<Vec<(usize, usize)>> {
    let mut out: Vec<(usize, usize)> = Vec::new();
    for span in spans.split(';') {
        let range = span.strip_suffix('p')?;
        let (a, b) = range.split_once(',').unwrap_or((range, range));
        let (a, b) = (number(a)?, number(b)?);
        // `sed` prints lines in file order, regardless of the order of the ranges.
        if a > b || a <= out.last().map_or(0, |l| l.1) {
            return None;
        }
        // Adjacent ranges are printed as one.
        match out.last_mut() {
            Some(last) if last.1 + 1 == a => last.1 = b,
            _ => out.push((a, b)),
        }
    }
    Some(out)
}

fn piece(stages: &[Vec<&str>]) -> Option<Vec<Piece>> {
    let (first, rest) = stages.split_first()?;
    match first.as_slice() {
        ["nl", "-ba", file] | ["cat", "-n", file] if !file.starts_with('-') => match rest {
            [] => Some(vec![Piece::Lines(plain(file), 1, None)]),
            [one] if one.first() == Some(&"head") => {
                Some(vec![Piece::Lines(plain(file), 1, head(one)?)])
            }
            [sed] => {
                let ["sed", "-n", spans] = sed.as_slice() else {
                    return None;
                };
                Some(
                    ranges(spans)?
                        .into_iter()
                        .map(|(a, b)| Piece::Lines(plain(file), a, Some(b)))
                        .collect(),
                )
            }
            _ => None,
        },
        ["sed", "-n", spans, file] if rest.is_empty() && !file.starts_with('-') => Some(
            ranges(spans)?
                .into_iter()
                .map(|(a, b)| Piece::Span(plain(file), a, b))
                .collect(),
        ),
        [program @ ("rg" | "grep"), args @ ..] if rest.iter().all(|r| head(r).is_some()) => {
            let (mut numbered, mut names, mut args) = (false, Vec::new(), args.iter());
            let (mut pattern, mut listed) = (false, false);
            while let Some(&w) = args.next() {
                if let Some(long) = w.strip_prefix("--") {
                    let (name, value) = long
                        .split_once('=')
                        .map_or((long, None), |(n, v)| (n, Some(v)));
                    match name {
                        "glob" | "include" | "exclude" | "exclude-dir" if value.is_some() => {}
                        "glob" => drop(args.next()?),
                        "line-number" => numbered = true,
                        "files-with-matches" => listed = true,
                        "hidden" | "no-ignore" | "ignore-case" | "fixed-strings" | "no-heading" => {
                        }
                        // Other options may print something other than complete lines.
                        _ => return None,
                    }
                } else if let Some(short) = w.strip_prefix('-').filter(|s| !s.is_empty()) {
                    let (plain, valued) = if *program == "rg" {
                        ("nliFwSsPx", "egt")
                    } else {
                        ("nliFwExPrRHI", "e")
                    };
                    // The last short option may take a value, which is the next argument.
                    let last = short.chars().last().filter(|c| valued.contains(*c));
                    if !short[..short.len() - usize::from(last.is_some())]
                        .chars()
                        .all(|c| plain.contains(c))
                    {
                        return None;
                    }
                    if last.is_some() {
                        args.next()?;
                        pattern |= last == Some('e');
                    }
                    numbered |= short.contains('n');
                    listed |= short.contains('l');
                } else {
                    names.push(w);
                }
            }
            if listed {
                return Some(vec![Piece::Names]);
            }
            let matching_names = if pattern {
                names.as_slice()
            } else {
                names.get(1..)?
            };
            numbered.then(|| {
                vec![Piece::Hits(if let [one] = matching_names {
                    Some(plain(one)).filter(|p| !p.is_empty())
                } else {
                    None
                })]
            })
        }
        ["cat", files @ ..]
            if rest.is_empty()
                && files
                    .iter()
                    .all(|f| !f.starts_with('-') && !f.contains(['*', '?', '[', '{', '$'])) =>
        {
            Some(vec![Piece::Raw(files.iter().map(|f| plain(f)).collect())])
        }
        ["echo" | "wc", words @ ..]
            if rest.is_empty() && !words.iter().any(|w| w.contains(['*', '?', '$', '\\'])) =>
        {
            Some(vec![Piece::Words(words.join(" "))])
        }
        ["ls" | "find" | "pwd" | "date" | "stat" | "du", args @ ..]
            if !args.iter().any(|a| {
                ["-exec", "-ok", "-printf", "-fprintf"]
                    .iter()
                    .any(|x| a.starts_with(x))
            }) && rest.iter().all(|r| {
                ["sort", "wc", "uniq"].contains(&r.first().copied().unwrap_or(""))
                    || head(r).is_some()
            }) =>
        {
            Some(vec![Piece::Names])
        }
        _ => None,
    }
}

/// `   12<tab>text`, as printed by `nl`.
fn numbered(line: &str) -> Option<(usize, &str)> {
    let (n, text) = line.split_once('\t')?;
    Some((number(n.trim_start())?, text))
}

pub fn number(text: &str) -> Option<usize> {
    let digits = !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit());
    text.parse()
        .ok()
        .filter(|n| digits && (1..=MAX_LINE_NUMBER).contains(n))
}

pub fn is_cut(line: &str) -> bool {
    line.trim()
        .strip_prefix('[')
        .and_then(|l| l.strip_suffix(" bytes omitted]"))
        .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
}

/// Lines without numbers, provided that all requested ones are present. If one is missing, the
/// position of the others is unknown. An error message of `sed` would also count as a line.
fn counted(plan: &[Piece], out: &[String]) -> Option<Vec<(String, usize, String)>> {
    let (mut got, mut left) = (Vec::new(), out);
    for piece in plan {
        match piece {
            Piece::Span(file, a, b) => {
                let (these, rest) = left.split_at_checked(b - a + 1)?;
                if these.iter().any(|l| l.starts_with("sed: ") || is_cut(l)) {
                    return None;
                }
                got.extend(
                    these
                        .iter()
                        .enumerate()
                        .map(|(i, l)| (file.clone(), a + i, text(l))),
                );
                left = rest;
            }
            Piece::Words(w) => left = left.split_first().filter(|(l, _)| l.trim() == w)?.1,
            _ => return None,
        }
    }
    left.is_empty().then_some(got)
}

fn shown(command: &str, out: &[String], cut: bool) -> Shown {
    let plan = pieces(command);
    if let Some(lines) = counted(&plan, out).filter(|l| !cut && !l.is_empty()) {
        return Shown {
            lines,
            incomplete_lines: Vec::new(),
            unidentified_files: Unidentified::Nothing,
        };
    }
    let any = || Shown {
        lines: Vec::new(),
        incomplete_lines: Vec::new(),
        unidentified_files: Unidentified::Any(command.to_string()),
    };
    let nothing = Shown {
        lines: Vec::new(),
        incomplete_lines: Vec::new(),
        unidentified_files: Unidentified::Nothing,
    };
    let mut nl: Vec<(&str, usize, usize)> = Vec::new();
    let (mut searches, mut raw, mut words, mut names) = (Vec::new(), Vec::new(), Vec::new(), false);
    for piece in &plan {
        match piece {
            Piece::Lines(f, a, b) => nl.push((f, *a, b.unwrap_or(MAX_LINE_NUMBER))),
            Piece::Hits(at) => searches.push(at.as_deref()),
            Piece::Raw(files) => raw.extend(files.iter().cloned()),
            Piece::Span(file, ..) => raw.push(file.clone()),
            Piece::Words(w) => words.push(w.as_str()),
            Piece::Names => names = true,
            Piece::Other => return any(),
        }
    }
    if nl.is_empty() && searches.is_empty() {
        return if raw.is_empty() {
            nothing
        } else {
            Shown {
                unidentified_files: Unidentified::Files(raw.into_iter().collect()),
                ..nothing
            }
        };
    }
    // Numbers and matches count only if no other part of the command can print something similar.
    let forged = |mark: char| words.iter().any(|w| w.contains(mark));
    if names
        || !raw.is_empty()
        || searches.len() > 1
        || forged('\t')
        || (!searches.is_empty() && forged(':'))
    {
        return any();
    }
    let cuts: Vec<usize> = (0..out.len()).filter(|&i| is_cut(&out[i])).collect();
    // Lines adjacent to omitted output may be incomplete.
    let (head, tail, beside) = match cuts.as_slice() {
        [] if !cut => (out, &out[..0], Vec::new()),
        [at] => (
            &out[..at.saturating_sub(1)],
            out.get(at + 2..).unwrap_or(&[]),
            [at.checked_sub(1), Some(at + 1)]
                .into_iter()
                .flatten()
                .filter_map(|i| out.get(i))
                .collect(),
        ),
        _ => return any(),
    };
    let mut got = nothing;
    let mut hazy = HashSet::new();

    // Each numbered line, and whether it immediately follows the previous one.
    let mut lines: Vec<(usize, &str, bool)> = Vec::new();
    let mut behind = usize::MAX;
    for (l, first) in head
        .iter()
        .map(|l| (l, false))
        .chain(tail.iter().enumerate().map(|(i, l)| (l, i == 0)))
    {
        if first {
            behind = lines.len();
        }
        match numbered(l) {
            Some((n, t)) => lines.push((n, t, true)),
            None => {
                if let Some(last) = lines.last_mut() {
                    last.2 = false;
                }
            }
        }
    }
    // A line is assigned to a file only if every possible assignment of the lines to the parts of
    // the command, in order, results in that file. A part may print nothing or end early.
    let begins = |l: usize, p: usize| {
        lines[l].0 <= nl[p].2 && (lines[l].0 == nl[p].1 || (l == behind && lines[l].0 > nl[p].1))
    };
    let goes_on = |l: usize, p: usize| {
        let (last, n) = (&lines[l - 1], lines[l].0);
        n <= nl[p].2
            && if l == behind {
                n > last.0
            } else {
                last.2 && n == last.0 + 1
            }
    };
    let (n, m) = (lines.len(), nl.len());
    let mut before = vec![vec![false; m]; n];
    for line in 0..n {
        let mut earlier = line == 0;
        for part in 0..m {
            before[line][part] = (earlier && begins(line, part))
                || (line > 0 && before[line - 1][part] && goes_on(line, part));
            earlier |= line > 0 && before[line - 1][part];
        }
    }
    let mut after = vec![true; m];
    for line in (0..n).rev() {
        let of: HashSet<&str> = (0..m)
            .filter(|&part| before[line][part] && after[part])
            .map(|part| nl[part].0)
            .collect();
        match of.iter().next() {
            Some(file) if of.len() == 1 => {
                got.lines
                    .push((file.to_string(), lines[line].0, text(lines[line].1)))
            }
            _ => hazy.extend(nl.iter().map(|x| x.0.to_string())),
        }
        if line > 0 {
            let next: Vec<bool> = (0..m)
                .map(|part| {
                    (after[part] && goes_on(line, part))
                        || (part + 1..m).any(|later| after[later] && begins(line, later))
                })
                .collect();
            after = next;
        }
    }
    got.lines.reverse();
    got.incomplete_lines.extend(
        beside
            .iter()
            .filter_map(|l| numbered(l))
            .flat_map(|(n, _)| nl.iter().map(move |f| (f.0.to_string(), n))),
    );

    if let [search] = searches.as_slice() {
        let own = |line: &str| {
            words.iter().any(|word| {
                line.trim() == *word
                    || word
                        .split(' ')
                        .next_back()
                        .is_some_and(|part| !part.is_empty() && line.trim_end().ends_with(part))
            })
        };
        for line in head
            .iter()
            .chain(tail)
            .filter(|line| nl.is_empty() || numbered(line).is_none())
        {
            match hit(line, *search) {
                Some((path, n, t)) => got.lines.push((path, n, text(t))),
                None if line.trim().is_empty() || own(line) => {}
                // The output contains something that cannot be interpreted.
                None => {
                    return Shown {
                        unidentified_files: Unidentified::Any(command.to_string()),
                        ..got
                    }
                }
            }
        }
        got.incomplete_lines.extend(
            beside
                .iter()
                .filter_map(|line| hit(line, *search))
                .map(|(path, n, _)| (path, n)),
        );
    }
    if !hazy.is_empty() {
        got.unidentified_files = Unidentified::Files(hazy);
    }
    got
}

fn text(text: &str) -> String {
    clean(text).trim_end().to_string()
}

/// A match with a line number: `12:text` for a single file, or `src/a.rs:12:text`.
fn hit<'a>(line: &'a str, search: Option<&str>) -> Option<(String, usize, &'a str)> {
    let (name, rest) = line.split_once(':')?;
    if let (Some(file), Some(number)) = (search, number(name)) {
        return Some((file.to_string(), number, rest));
    }
    let (line_number, text) = rest.split_once(':')?;
    let path = plain(name);
    let inside = search.is_none_or(|prefix| {
        path == prefix
            || path
                .strip_prefix(prefix)
                .is_some_and(|remainder| remainder.starts_with('/'))
    });
    let named = !name.contains(char::is_whitespace)
        && name.contains(|character: char| character.is_ascii_alphabetic());
    (inside && named).then_some((path, number(line_number)?, text))
}

/// A file that was read directly: `src/a.rs`, or `src/a.rs:20-40`.
fn whole(arg: &str, out: &[String], cut: bool) -> Shown {
    let (path, part) = match arg.rsplit_once(':') {
        None => (arg, Some((1, MAX_LINE_NUMBER))),
        Some((path, lines)) => {
            let (a, b) = lines.split_once('-').unwrap_or((lines, lines));
            (path, number(a).zip(number(b)))
        }
    };
    // If there are more lines than requested, this is different output.
    match part.filter(|(a, b)| !cut && a <= b && out.len() <= b - a + 1) {
        Some((from, _)) => Shown {
            lines: out
                .iter()
                .enumerate()
                .map(|(i, l)| (plain(path), from + i, text(l)))
                .collect(),
            incomplete_lines: Vec::new(),
            unidentified_files: Unidentified::Nothing,
        },
        None => Shown {
            lines: Vec::new(),
            incomplete_lines: Vec::new(),
            unidentified_files: Unidentified::Files(HashSet::from([plain(path)])),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(text: &str) -> Vec<String> {
        text.lines().map(str::to_string).collect()
    }

    const FILE: &str = "use std::fs;\n\nfn lock(path: &str) {\n    if rc == 0 {\n        return Ok(guard);\n    }\n    let err = last_error();\n}\n\nfn sync(path: &str) {\n    if rc == 0 {\n        return Ok(FullSync);\n    }\n    let raw = err.code();\n}\n";

    fn seen(of: std::ops::RangeInclusive<usize>) -> Seen {
        lines(FILE)
            .into_iter()
            .enumerate()
            .map(|(i, l)| (i + 1, l))
            .filter(|x| of.contains(&x.0))
            .collect()
    }

    #[test]
    fn line_is_found_after_insertions_above_it() {
        let now = lines(&format!("// one\n// two\n// three\n{FILE}"));
        assert_eq!(follow(&seen(1..=15), 4, 4, &now), CitationStatus::Here(3));
        assert_eq!(follow(&seen(1..=15), 3, 8, &now), CitationStatus::Here(3));
        assert_eq!(
            follow(&seen(1..=15), 4, 4, &lines(FILE)),
            CitationStatus::Here(0)
        );
    }

    #[test]
    fn identical_text_in_another_function_is_not_a_match() {
        // `lock` was removed. `if rc == 0 {` still occurs in `sync`, with a different meaning.
        let now: Vec<String> = lines(FILE).split_off(8);
        assert_eq!(follow(&seen(1..=8), 4, 4, &now), CitationStatus::Unsure);
    }

    #[test]
    fn changed_line_is_not_matched_elsewhere() {
        let now = lines(&FILE.replace("last_error", "first_error"));
        assert_eq!(follow(&seen(1..=15), 7, 7, &now), CitationStatus::Changed);
        assert_eq!(follow(&seen(1..=15), 3, 8, &now), CitationStatus::Changed);
        assert_eq!(follow(&seen(1..=15), 3, 3, &now), CitationStatus::Here(0));
    }

    #[test]
    fn insufficient_context_is_reported_as_unclear() {
        assert_eq!(
            follow(&seen(8..=8), 8, 8, &lines(FILE)),
            CitationStatus::Unsure,
            "a brace"
        );
        assert_eq!(
            follow(&seen(7..=7), 7, 7, &lines(FILE)),
            CitationStatus::Unsure,
            "a line without context"
        );
        assert_eq!(
            follow(&seen(1..=2), 7, 7, &lines(FILE)),
            CitationStatus::Unseen
        );
        let twice = lines(&format!("{FILE}{FILE}"));
        assert_eq!(
            follow(&seen(1..=15), 4, 6, &twice),
            CitationStatus::Unsure,
            "a copy with its surrounding lines"
        );
    }

    #[test]
    fn numbered_output_is_attributed_to_the_right_file() {
        let out = lines("    20\tlet a;\n    21\tlet b;\n     5\tfn c() {}\nREADME\nsrc/z.rs:9:not from a search");
        let got = shown(
            "nl -ba src/x.rs | sed -n '20,21p'; nl -ba ./src/y.rs | sed -n '5,5p'; echo README",
            &out,
            false,
        )
        .lines;
        let want = [
            ("src/x.rs", 20, "let a;"),
            ("src/x.rs", 21, "let b;"),
            ("src/y.rs", 5, "fn c() {}"),
        ];
        assert_eq!(got, want.map(|(f, n, t)| (f.to_string(), n, t.to_string())));
    }

    fn all(cmd: &str, out: &str, cut: bool) -> Vec<(String, usize, String)> {
        shown(cmd, &lines(out), cut).lines
    }

    fn some(want: &[(&str, usize, &str)]) -> Vec<(String, usize, String)> {
        want.iter()
            .map(|(f, n, t)| (f.to_string(), *n, t.to_string()))
            .collect()
    }

    #[test]
    fn unnumbered_output_counts_only_if_complete() {
        let two = some(&[
            ("a.rs", 3, "three"),
            ("a.rs", 4, "four"),
            ("a.rs", 9, "nine"),
            ("b.rs", 1, "one"),
        ]);
        let cmd = "sed -n '3,4p;9p' a.rs; echo ----; sed -n 1p ./b.rs";
        assert_eq!(all(cmd, "three\nfour\nnine\n----\none", false), two);
        assert_eq!(
            all(
                "cat -n a.rs | sed -n '3,4p;9p'",
                "     3\tthree\n     4\tfour\n     9\tnine",
                false
            ),
            two[..3]
        );
        for (cmd, out, cut) in [
            (cmd, "three\nfour\n----\none", false),
            (cmd, "three\nfour\nnine\n----\none", true),
            (
                "sed -n 3,4p a.rs; sed -n 1p b.rs",
                "sed: a.rs: No such file or directory\nx\none",
                false,
            ),
            ("sed -n 3,4p a.rs; sed -n 1p b.rs", "three\none", false),
        ] {
            let got = shown(cmd, &lines(out), cut);
            assert!(
                got.lines.is_empty() && got.unidentified_files.names("a.rs"),
                "{cmd}: {got:?}"
            );
        }
        assert_eq!(
            all(
                "sed -n 3,4p a.rs | cat -n",
                "     1\tthree\n     2\tfour",
                false
            ),
            [],
            "the numbers belong to a different file"
        );
    }

    #[test]
    fn lines_next_to_a_truncation_do_not_count() {
        let out = "     1\tone\n     2\ttwo\n     3\tthr\n[900 bytes omitted]\new\n     8\teight\n     1\tother\n     2\tlast";
        // Three sequences and two files, with only one possible assignment.
        assert_eq!(
            all("nl -ba a.rs; nl -ba b.rs", out, true),
            some(&[
                ("a.rs", 1, "one"),
                ("a.rs", 2, "two"),
                ("a.rs", 8, "eight"),
                ("b.rs", 1, "other"),
                ("b.rs", 2, "last")
            ])
        );
        assert_eq!(
            all("nl -ba a.rs", "     1\tone\n     2\ttw", true),
            [],
            "output truncated at an unknown position"
        );
        // They may be complete, so they are not reported as never shown.
        let beside = "     1\tone\n     2\ttwo\n[9 bytes omitted]\n     7\tseven\n     8\teight";
        assert_eq!(
            shown("nl -ba a.rs", &lines(beside), true).incomplete_lines,
            [("a.rs".to_string(), 2), ("a.rs".to_string(), 7)]
        );
        assert_eq!(
            shown(
                "rg -n t src",
                &lines("src/a.rs:1:t\nsrc/a.rs:2:tw\n[9 bytes omitted]\nrs:7:t\nsrc/b.rs:8:t"),
                true
            )
            .incomplete_lines,
            [("src/a.rs".to_string(), 2)]
        );
    }

    #[test]
    fn empty_file_is_not_credited_with_output() {
        assert_eq!(
            all(
                "nl -ba empty.rs; nl -ba b.rs",
                "     1\tone\n     2\ttwo",
                false
            ),
            []
        );
        assert_eq!(
            all(
                "nl -ba empty.rs; nl -ba b.rs",
                "     1\tone\n     2\tt\n[900 bytes omitted]\nx\n     9\tnine",
                true
            ),
            []
        );
        assert_eq!(
            all(
                "nl -ba gone.rs; nl -ba b.rs",
                "nl: gone.rs: No such file\n     1\tone",
                false
            ),
            []
        );
        // Beyond the end of the first file, but only one of the parts can start at 5.
        assert_eq!(
            all(
                "nl -ba a.rs | sed -n '900,950p'; nl -ba b.rs | sed -n '5,6p'",
                "     5\tfive\n     6\tsix",
                false
            ),
            some(&[("b.rs", 5, "five"), ("b.rs", 6, "six")])
        );
        for spans in ["3,4p;1,2p", "1,4p;2,6p", "4,2p"] {
            assert_eq!(
                pieces(&format!("nl -ba a.rs | sed -n '{spans}'")),
                [Piece::Other],
                "sed prints in file order"
            );
        }
        // An uninterrupted sequence of numbers can still come from two files.
        let row = "     2\ta\n     3\tb\n     4\tc\n     5\td\n     6\te";
        assert_eq!(
            all(
                "nl -ba a.rs | sed -n '2,10p'; nl -ba b.rs | sed -n '5,6p'",
                row,
                false
            ),
            some(&[("a.rs", 2, "a"), ("a.rs", 3, "b"), ("a.rs", 4, "c")])
        );
        assert_eq!(
            all(
                "nl -ba a.rs | sed -n '2,4p'; nl -ba b.rs | sed -n '5,6p'",
                row,
                false
            )[3],
            ("b.rs".to_string(), 5, "d".to_string())
        );
        assert_eq!(
            all(
                "nl -ba a.rs | sed -n '1,2p;3,4p'",
                "     1\ta\n     2\tb\n     3\tc",
                false
            )
            .len(),
            3,
            "ranges that touch"
        );
    }

    #[test]
    fn search_matches_are_attributed_to_their_file() {
        let at = |cmd: &str, out: &str| all(cmd, out, false);
        assert_eq!(
            at("rg -n 'a|b' src", "src/x.rs:12:13:35 a"),
            some(&[("src/x.rs", 12, "13:35 a")])
        );
        assert_eq!(
            at("grep -n a call.log", "7:13:35:14 a"),
            some(&[("call.log", 7, "13:35:14 a")])
        );
        assert_eq!(
            at("rg -n a . | head -5", "./src/x.rs:12:a"),
            some(&[("src/x.rs", 12, "a")])
        );
        assert_eq!(
            at("rg -n a src", "lib/x.rs:12:a"),
            [],
            "outside the searched path"
        );
        assert_eq!(
            at("rg -n a .; printf 'x.rs:9:a'", "x.rs:9:a"),
            [],
            "a second command may have printed the line"
        );
        assert_eq!(at("rg -n a .; cat notes.txt", "x.rs:9:a"), []);
        assert_eq!(at("rg -n a x.rs; echo '9:a'", "9:a"), []);
        assert_eq!(at("nl -ba a.rs; echo '2\ttwo'", "     1\tone\n2\ttwo"), []);
        assert_eq!(at("nl -ba a.rs; cat b.rs", "     1\tone\n2\ttwo"), []);
        assert_eq!(at("nl -ba a.rs; du .", "     1\tone\n2\t./src"), []);
        assert_eq!(
            at("rg -n -g '*.rs' a x.rs", "9:a"),
            some(&[("x.rs", 9, "a")])
        );
        assert_eq!(at("rg -tpy -n a x.rs", "9:a"), [], "an unknown option");
        assert_eq!(
            at("grep -n -e a -e b x.rs", "9:a"),
            some(&[("x.rs", 9, "a")])
        );
        assert_eq!(
            at("wc -l x.rs; rg -n a x.rs", "      12 x.rs\n9:a"),
            some(&[("x.rs", 9, "a")])
        );
        assert_eq!(
            shown("rg -n a lib", &lines("src/x.rs:9:a"), false).unidentified_files,
            Unidentified::Any("rg -n a lib".into()),
            "an unknown option makes the result uncertain"
        );
    }

    #[test]
    fn unattributable_output_is_unclear_rather_than_unseen() {
        for cmd in [
            "cd src && nl -ba a.rs",
            "nl -ba a.rs > b",
            "nl -ba $(ls)",
            "rg -on a a.rs",
            "rg -n --column a a.rs",
            "rg -n -r b a a.rs",
            "nl -ba 'a.rs",
            "nl -ba a.rs | sort",
            "rg -n a a.rs | head -c 12",
            "rg -n -U 'a\\nb' a.rs",
            "grep -zn a a.rs",
            "python3 show.py",
        ] {
            assert_eq!(
                shown(cmd, &lines("     1\tone\n1:one\na.rs:1:one"), false),
                Shown {
                    lines: vec![],
                    incomplete_lines: vec![],
                    unidentified_files: Unidentified::Any(cmd.to_string())
                },
                "{cmd}"
            );
        }
        assert_eq!(
            shown("cat a.rs", &lines("one"), false).unidentified_files,
            Unidentified::Files(HashSet::from(["a.rs".to_string()]))
        );
        assert_eq!(
            shown(
                "find . -name '*.rs' | sort | head -n 9",
                &lines("a.rs"),
                false
            )
            .unidentified_files,
            Unidentified::Nothing
        );
        assert!(matches!(
            shown("find . -exec cat {} +", &lines("one"), false).unidentified_files,
            Unidentified::Any(_)
        ));
    }

    #[test]
    fn implausible_line_numbers_are_ignored() {
        assert_eq!(
            all(
                "nl -ba a.rs | sed -n '9223372036854775808,9223372036854775809p'",
                "9223372036854775808\tone",
                false
            ),
            []
        );
        assert_eq!(number("0"), None);
        assert_eq!(number("+3"), None);
        let far = Seen::from([(MAX_LINE_NUMBER, "let end = of_everything();".to_string())]);
        assert_eq!(
            follow(&far, MAX_LINE_NUMBER, MAX_LINE_NUMBER, &lines(FILE)),
            CitationStatus::Changed
        );
        for number in [1 << 63, usize::MAX] {
            assert_eq!(
                follow(
                    &Seen::from([(number, FILE.to_string())]),
                    number,
                    number,
                    &lines(FILE)
                ),
                CitationStatus::Unsure
            );
            assert_eq!(
                whole(&format!("a.rs:{number}"), &lines("one\ntwo"), false).lines,
                []
            );
        }
        for argument in ["a.rs:20-10", "a.rs:20-20", "a.rs:0-3", "a.rs:20-"] {
            assert_eq!(
                whole(argument, &lines("one\ntwo"), false).lines,
                [],
                "{argument}"
            );
        }
        assert_eq!(
            whole("a.rs:20-21", &lines("one\ntwo"), false).lines,
            some(&[("a.rs", 20, "one"), ("a.rs", 21, "two")])
        );
    }
}
