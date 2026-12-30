//! Converts a web page to text, including headings, tables and code. Pages are untrusted, so
//! nothing in them is executed or fetched. Scripts, styles, comments and elements hidden by the
//! page's own markup are omitted. Elements hidden only by a style sheet cannot be detected.
//!
//! The HTML is parsed by `html5gum`. This module decides how the elements are represented as text.

use crate::web::Links;
use html5gum::{State, Token, Tokenizer};
use std::collections::HashMap;

/// The text of a page, in the form that a model receives.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Text {
    /// The title of the page, if it has one.
    pub title: Option<String>,
    pub text: String,
    /// The text outside the main part, as marked by the page itself.
    pub rest: String,
    /// The text of each link, by its number.
    pub labels: Vec<(usize, String)>,
    /// The number of elements that the page's markup hides.
    pub hidden: u32,
    /// The number of bytes of data that only scripts would display.
    pub for_scripts: usize,
}

/// The delimiters of a link number. They are removed from page content, so a page cannot forge one.
pub const MARKS: [char; 2] = ['⟦', '⟧'];

/// Remove characters that are invisible to people but not to a model, and those that could imitate
/// a link number.
pub(crate) fn plain(c: char) -> Option<char> {
    match c {
        '\n' | '\t' => Some(c),
        '⟦' => Some('['),
        '⟧' => Some(']'),
        '\u{ad}'
        | '\u{34f}'
        | '\u{61c}'
        | '\u{115f}'
        | '\u{1160}'
        | '\u{17b4}'
        | '\u{17b5}'
        | '\u{180b}'..='\u{180f}' => None,
        '\u{200b}'..='\u{200f}'
        | '\u{202a}'..='\u{202e}'
        | '\u{2060}'..='\u{206f}'
        | '\u{3164}'
        | '\u{feff}' => None,
        '\u{fe00}'..='\u{fe0f}'
        | '\u{ffa0}'
        | '\u{fff0}'..='\u{fffb}'
        | '\u{e0000}'..='\u{e0fff}' => None,
        c if c.is_control() => None,
        c => Some(c),
    }
}

/// The separation between two blocks of text.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
enum Gap {
    #[default]
    None,
    Space,
    Line,
    Paragraph,
}

/// The text as it is built, with the state that the element handlers share.
#[derive(Default)]
struct Out {
    text: String,
    /// The separator and the prefix to insert before the next word.
    gap: Gap,
    /// A prefix such as a heading mark or a list bullet, written with the next text.
    front: String,
    /// The number of enclosing `pre` elements.
    pre: usize,
    /// The enclosing tables.
    tables: Vec<Table>,
    repeated_bytes: usize,
    /// The number of enclosing lists.
    lists: usize,
    /// Code has just started. A line break here is not part of it.
    code_starts: bool,
    /// Superscript or subscript text has just started. A footnote reference must not be mistaken
    /// for a digit of the preceding number.
    script_mark: Option<char>,
    /// The number has been marked as superscript or subscript, so a digit that follows belongs to a
    /// different number.
    marked: bool,
    number_ended: bool,
}

/// The state of one table.
#[derive(Default)]
struct Table {
    in_cell: bool,
    /// The number of the column that comes next.
    col: usize,
    /// The current cell: its start, and the number of rows and columns it spans.
    cell: Option<(usize, usize, usize)>,
    /// Cells that extend into following rows: column, remaining rows and text.
    down: Vec<(usize, usize, String)>,
}

/// Without a limit, repeated cells could make a small page exhaust the memory.
const MAX_REPEATED_BYTES: usize = 200_000;

impl Out {
    /// Whether the text is inside a table cell.
    fn in_cell(&self) -> bool {
        self.tables.last().is_some_and(|t| t.in_cell)
    }

    /// End the current row and start another.
    fn row(&mut self) {
        self.end_cell();
        if self.tables.last().is_some_and(|t| t.col > 0) {
            self.repeat_cells_from_above();
        }
        self.tables
            .last_mut()
            .into_iter()
            .for_each(|t| (t.in_cell, t.col) = (false, 0));
        self.front.clear();
        self.separate(Gap::Line);
    }

    /// Start a cell, preceded by the column separator.
    fn next_cell(&mut self) {
        let Some(t) = self.tables.last_mut() else {
            return;
        };
        let first = !std::mem::replace(&mut t.in_cell, true);
        self.gap = self.gap.max(if first { Gap::Line } else { Gap::Space });
        self.front.push_str("| ");
    }

    /// Repeat a cell that spans several rows or columns in each of them. Otherwise, the cells to
    /// its right would appear in the wrong column, and a row read in isolation would lack context.
    fn repeat_cell(&mut self, words: &str) {
        self.next_cell();
        self.repeated_bytes += words.len() + 3;
        if !words.is_empty() && self.repeated_bytes < MAX_REPEATED_BYTES {
            self.write_gap();
            self.text.push_str(words);
        }
    }

    /// Insert the cells that extend from earlier rows into this one.
    fn repeat_cells_from_above(&mut self) {
        while self.repeated_bytes < MAX_REPEATED_BYTES {
            let Some(t) = self.tables.last_mut() else {
                return;
            };
            let Some(at) = t.down.iter().position(|d| d.0 == t.col) else {
                return;
            };
            t.col += 1;
            t.down[at].1 -= 1;
            let words = if t.down[at].1 == 0 {
                t.down.swap_remove(at).2
            } else {
                t.down[at].2.clone()
            };
            self.repeat_cell(&words);
        }
    }

    /// Start a cell that spans these numbers of rows and columns.
    fn begin_cell(&mut self, rows: usize, cols: usize) {
        self.end_cell();
        self.repeat_cells_from_above();
        self.next_cell();
        let at = self.text.len();
        self.tables
            .last_mut()
            .into_iter()
            .for_each(|t| t.cell = Some((at, rows.clamp(1, 200), cols.clamp(1, 20))));
    }

    /// End the current cell and remember the rows that it spans.
    fn end_cell(&mut self) {
        let Some(t) = self.tables.last_mut() else {
            return;
        };
        let Some((from, rows, cols)) = t.cell.take() else {
            return;
        };
        let col = t.col;
        t.col += cols;
        if rows == 1 && cols == 1 {
            return;
        }
        let said = self
            .text
            .get(from..)
            .unwrap_or("")
            .trim()
            .trim_start_matches("| ");
        // Long text is not repeated but replaced by a ditto mark.
        let said = if said.len() > 80 || said.contains('\n') {
            "″".to_string()
        } else {
            said.to_string()
        };
        if rows > 1 && t.down.len() + cols <= 40 {
            t.down
                .extend((col..col + cols).map(|c| (c, rows - 1, said.clone())));
        }
        // In the first column, a cell that spans columns is a heading for the row.
        for _ in 1..if col == 0 { 1 } else { cols } {
            self.repeat_cell(&said);
        }
    }

    /// Separate the next block from the previous one, unless a list item or cell prefix is pending.
    fn separate(&mut self, by: Gap) {
        if !self.front.is_empty() && self.gap != Gap::None {
            // The first block in a list item or a cell starts on the same line.
            return;
        }
        let in_cell = self.in_cell();
        self.gap = self.gap.max(if in_cell { Gap::Space } else { by });
    }

    /// Write the separator and the prefix that are pending.
    fn write_gap(&mut self) {
        let gap = std::mem::take(&mut self.gap);
        if !self.text.is_empty() {
            self.text.push_str(match gap {
                Gap::None => "",
                Gap::Space => " ",
                Gap::Line => "\n",
                Gap::Paragraph => "\n\n",
            });
        }
        self.text.push_str(&std::mem::take(&mut self.front));
    }

    /// Add text, applying the pending separation and any superscript or subscript mark.
    fn push_text(&mut self, words: &str) {
        for character in words.chars().filter_map(plain) {
            if std::mem::take(&mut self.code_starts) && character == '\n' {
                continue;
            }
            if self.pre == 0 && character.is_whitespace() {
                self.gap = self.gap.max(Gap::Space);
            } else {
                if self.gap != Gap::None || !self.front.is_empty() {
                    self.write_gap();
                }
                if std::mem::take(&mut self.number_ended) && character.is_ascii_digit() {
                    self.text.push(' ');
                }
                if let Some(mark) = self.script_mark.take() {
                    let last = self.text.chars().next_back();
                    let is_part =
                        character.is_alphanumeric() || mark == '^' && "+-−".contains(character);
                    if is_part
                        && last.is_some_and(|last| {
                            last.is_ascii_digit() || mark == '^' && last.is_alphanumeric()
                        })
                    {
                        self.text.push(mark);
                        self.marked = true;
                    }
                }
                self.text.push(character);
            }
        }
    }
}

/// Whether an element is hidden by its own attributes. Style sheets are not evaluated.
fn is_hidden(name: &str, attr: &dyn Fn(&str) -> Option<String>) -> bool {
    let styled = |style: String| {
        style
            .to_ascii_lowercase()
            .split(';')
            .filter_map(|declaration| declaration.split_once(':'))
            .any(|(property, value)| {
                let value = value.trim().trim_end_matches("!important").trim();
                let digits = value.trim_end_matches(|character: char| {
                    character.is_ascii_alphabetic() || character == '%'
                });
                match property.trim() {
                    "display" => value == "none",
                    "visibility" => value == "hidden" || value == "collapse",
                    "opacity" | "font-size" => {
                        digits.parse::<f32>().is_ok_and(|number| number == 0.0)
                    }
                    _ => false,
                }
            })
    };
    attr("hidden").is_some()
        || attr("style").is_some_and(styled)
        || (name == "dialog" && attr("open").is_none())
}

/// Elements of a formula whose structure affects its meaning. As plain text, they would be misread:
/// one half would become twelve.
const MATH: [&str; 11] = [
    "mfrac",
    "mover",
    "mroot",
    "msqrt",
    "msub",
    "msubsup",
    "msup",
    "munder",
    "munderover",
    "mmultiscripts",
    "mtable",
];

/// Void elements, which have no content and no end tag.
const EMPTY: [&str; 14] = [
    "area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "param", "source",
    "track", "wbr",
];
/// Elements without readable content.
const SKIPPED: [&str; 20] = [
    "annotation",
    "annotation-xml",
    "script",
    "style",
    "textarea",
    "iframe",
    "xmp",
    "noembed",
    "noframes",
    "svg",
    "template",
    "select",
    "datalist",
    "object",
    "video",
    "audio",
    "canvas",
    "map",
    "applet",
    "plaintext",
];
/// Elements that are closed implicitly by the next one of the same kind.
const OPEN_ENDED: [&str; 10] = [
    "p", "li", "td", "th", "tr", "dt", "dd", "option", "tbody", "thead",
];
/// Elements that start a new block of text.
const BLOCKS: [&str; 32] = [
    "address",
    "article",
    "aside",
    "blockquote",
    "body",
    "center",
    "dd",
    "details",
    "div",
    "dl",
    "dt",
    "fieldset",
    "figcaption",
    "figure",
    "footer",
    "form",
    "header",
    "legend",
    "main",
    "nav",
    "ol",
    "p",
    "section",
    "summary",
    "table",
    "tbody",
    "tfoot",
    "thead",
    "tr",
    "ul",
    "caption",
    "hgroup",
];

/// The state of one conversion.
struct Render<'a> {
    links: &'a mut Links,
    out: Out,
    done: Text,
    /// The open elements within an element that is being omitted, starting with that element.
    skipped: Vec<String>,
    /// The number of enclosing elements for each of the `BLOCKS`.
    around: [u32; BLOCKS.len()],
    /// Whether the title is being read.
    in_title: bool,
    /// Whether the text is inside a formula.
    in_math: bool,
    /// The current link and its start.
    link: Option<(String, usize)>,
    /// The start and end of the main part, as marked by the page.
    main: (Option<usize>, Option<usize>),
}

impl<'a> Render<'a> {
    fn new(links: &'a mut Links) -> Self {
        let (out, done) = (Out::default(), Text::default());
        Self {
            links,
            out,
            done,
            skipped: Vec::new(),
            around: [0; BLOCKS.len()],
            in_title: false,
            in_math: false,
            link: None,
            main: (None, None),
        }
    }

    /// Add text to the title or the body, unless the current element is omitted.
    fn push_text(&mut self, words: &str) {
        if self.in_title {
            self.done
                .title
                .get_or_insert_default()
                .extend(words.chars().filter_map(plain));
        } else if self.skipped.is_empty() {
            self.out.push_text(words);
        }
    }

    /// Whether a tag is still part of the omitted element.
    fn is_skipped(&mut self, name: &str, closes: bool) -> bool {
        let open = &mut self.skipped;
        let Some(first) = open.first() else {
            return false;
        };
        if closes {
            let last = open.iter().rposition(|n| n == name);
            // An element without an end tag ends with its parent. An end tag without a start tag is
            // ignored.
            let around = BLOCKS
                .iter()
                .position(|b| *b == name)
                .is_some_and(|i| self.around[i] > 0);
            let ends =
                last.is_none() && around && (name != "p" || !BLOCKS.contains(&first.as_str()));
            open.truncate(if ends { 0 } else { last.unwrap_or(open.len()) });
            return !ends;
        }
        if EMPTY.contains(&name) {
            return true;
        }
        let ends = |last: &String| {
            OPEN_ENDED.contains(&name) && last == name || last == "p" && BLOCKS.contains(&name)
        };
        if open.last().is_some_and(ends) {
            open.pop();
            if open.is_empty() {
                return false;
            }
        }
        // Legitimate pages do not nest more deeply. Elements beyond the limit end with their
        // parent.
        if open.len() < 512 {
            open.push(name.to_string());
        }
        true
    }

    /// Number the link that just ended and record its label.
    fn end_link(&mut self) {
        let Some((href, from)) = self.link.take() else {
            return;
        };
        let label = self
            .out
            .text
            .get(from..)
            .unwrap_or("")
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        if label.is_empty() {
            return;
        }
        let Some(n) = self.links.number(&href) else {
            return;
        };
        if self.out.pre == 0 {
            self.out
                .text
                .push_str(&format!("{}{n}{}", MARKS[0], MARKS[1]));
        }
        self.done.labels.push((n, label));
    }

    /// Handle a start tag. Omitted elements are recognized first, so that nothing inside them is
    /// processed.
    fn open(&mut self, name: &str, attr: &dyn Fn(&str) -> Option<String>) {
        if self.is_skipped(name, false) {
            return;
        }
        if name == "math" {
            // The text alternative of a formula is more accurate than its elements in sequence.
            if let Some(short) = attr("alttext").filter(|_| attr("hidden").is_none()) {
                self.out.push_text(&format!(" {short} "));
                self.skipped.push(name.to_string());
                return;
            }
            self.in_math = true;
        }
        let hides = is_hidden(name, attr);
        if (hides || SKIPPED.contains(&name)) && !EMPTY.contains(&name) {
            self.done.hidden += u32::from(hides);
            self.skipped.push(name.to_string());
            return;
        }
        if let Some(i) = BLOCKS.iter().position(|b| *b == name) {
            self.around[i] += 1;
        }
        let out = &mut self.out;
        match name {
            "title" => self.in_title = self.done.title.is_none(),
            "base" => attr("href").iter().for_each(|h| self.links.based_on(h)),
            "a" => {
                // Links cannot be nested.
                self.end_link();
                self.link = attr("href").map(|h| (h, self.out.text.len()));
            }
            "br" if out.pre > 0 => out.push_text("\n"),
            "h1" | "h2" | "h3" | "h4" | "h5" | "h6" if !out.in_cell() => {
                out.separate(Gap::Paragraph);
                out.front = "#".repeat(usize::from(name.as_bytes()[1] - b'0')) + " ";
            }
            "pre" | "listing" => {
                out.separate(Gap::Line);
                out.pre += 1;
                if out.pre == 1 {
                    out.front.push_str("```\n");
                    out.code_starts = true;
                }
            }
            // Mark deleted text, because it is no longer valid.
            "del" | "s" | "strike" if out.pre == 0 => out.front.push_str("~~"),
            "sup" => out.script_mark = Some('^'),
            "sub" => out.script_mark = Some('_'),
            "table" => {
                out.separate(Gap::Paragraph);
                out.tables.push(Table::default());
            }
            "tr" => out.row(),
            "td" | "th" => {
                let span = |n: &str| attr(n).and_then(|v| v.trim().parse().ok()).unwrap_or(1);
                out.begin_cell(span("rowspan"), span("colspan"));
            }
            "ul" | "ol" => {
                out.lists += 1;
                out.separate(Gap::Line);
            }
            "li" if out.in_cell() => {
                out.separate(Gap::Space);
                out.front.push_str("- ");
            }
            "li" => {
                out.separate(Gap::Line);
                out.front = "  ".repeat(out.lists.saturating_sub(1).min(8)) + "- ";
            }
            "img" => {
                let alt = attr("alt").unwrap_or_default();
                let alt = alt.split_whitespace().collect::<Vec<_>>().join(" ");
                if !alt.is_empty() {
                    out.push_text(&format!(
                        "[picture: {}]",
                        alt.chars().take(300).collect::<String>()
                    ));
                }
            }
            "mn" | "mi" | "mo" | "mtext" if self.in_math => out.gap = out.gap.max(Gap::Space),
            _ if self.in_math && MATH.contains(&name) => {
                out.push_text(&format!(" {}(", &name[1..]))
            }
            "main" => {
                out.separate(Gap::Paragraph);
                self.main.0 = self.main.0.or(Some(out.text.len()));
            }
            _ => self.between(name),
        }
    }

    /// Handle an end tag.
    fn close(&mut self, name: &str) {
        if self.is_skipped(name, true) {
            return;
        }
        if let Some(i) = BLOCKS.iter().position(|b| *b == name) {
            self.around[i] = self.around[i].saturating_sub(1);
        }
        let out = &mut self.out;
        match name {
            "title" => self.in_title = false,
            "a" => self.end_link(),
            "h1" | "h2" | "h3" | "h4" | "h5" | "h6" if !out.in_cell() => {
                out.front.clear();
                out.separate(Gap::Paragraph);
            }
            "pre" | "listing" if out.pre > 0 => {
                out.pre -= 1;
                if out.pre == 0 {
                    if out.front.is_empty() {
                        let ends = out.text.trim_end_matches('\n').len();
                        out.text.truncate(ends);
                        out.text.push_str("\n```");
                    }
                    out.front.clear();
                    out.gap = Gap::Line;
                }
            }
            "del" | "s" | "strike" if out.pre == 0 => match out.front.ends_with("~~") {
                true => out.front.truncate(out.front.len() - 2),
                false => out.text.push_str("~~"),
            },
            "sup" | "sub" => {
                out.script_mark = None;
                out.number_ended = std::mem::take(&mut out.marked);
            }
            "math" => self.in_math = false,
            _ if self.in_math && MATH.contains(&name) => out.push_text(")"),
            "td" | "th" => out.end_cell(),
            "table" => {
                out.row();
                out.tables.pop();
                out.front.clear();
                out.separate(Gap::Paragraph);
            }
            "tr" => out.row(),
            "ul" | "ol" => {
                out.lists = out.lists.saturating_sub(1);
                out.separate(Gap::Line);
            }
            "main" => {
                self.main.1 = Some(out.text.len());
                out.separate(Gap::Paragraph);
            }
            _ => self.between(name),
        }
    }

    /// Add the separation that an element causes between blocks.
    fn between(&mut self, name: &str) {
        match name {
            "p" | "blockquote" | "dl" | "details" | "figure" | "hr" => {
                self.out.separate(Gap::Paragraph)
            }
            "br" => self.out.separate(Gap::Line),
            _ if BLOCKS.contains(&name) => self.out.separate(Gap::Line),
            _ => {}
        }
    }

    /// Finish the conversion: separate the main part and remove an empty title.
    fn end(mut self) -> Text {
        self.end_link();
        let (whole, mut done) = (self.out.text, self.done);
        let main = self
            .main
            .0
            .map(|from| from..self.main.1.unwrap_or(whole.len()).max(from));
        // A main part with very little text is probably filled by a script.
        let says =
            |part: &str| part.trim().len() > 200 || part.trim().len() * 2 > whole.trim().len();
        match main.filter(|m| whole.get(m.clone()).is_some_and(says)) {
            Some(main) => {
                done.rest = [whole[..main.start].trim(), whole[main.end..].trim()]
                    .join("\n\n")
                    .trim()
                    .to_string();
                done.text = whole[main].trim().to_string();
            }
            None => done.text = whole.trim().to_string(),
        }
        let title = done
            .title
            .map(|t| t.split_whitespace().collect::<Vec<_>>().join(" "));
        done.title = title.filter(|t| !t.is_empty());
        done
    }
}

/// Convert an HTML page. To use a different converter, replace this function. Its input consists of
/// bytes that have already been fetched, and the only link numbers in its output are those assigned
/// by `links`.
pub fn html(page: &str, links: &mut Links) -> Text {
    // The parser reports each of these characters as an error, so a page consisting only of them
    // would exhaust the memory.
    let is_valid = |c: &char| {
        let is_none = ('\u{fdd0}'..='\u{fdef}').contains(c) || *c as u32 & 0xfffe == 0xfffe;
        matches!(c, '\n' | '\t' | '\r') || !(c.is_control() || is_none)
    };
    let page: String = page.chars().filter(is_valid).collect();
    let mut parts = Tokenizer::new(&page);
    let mut render = Render::new(links);
    let mut is_data = false;
    while let Some(Ok(token)) = parts.next() {
        match token {
            Token::StartTag(tag) => {
                let name = String::from_utf8_lossy(&tag.name);
                parts.set_state(match &*name {
                    "script" => State::ScriptData,
                    "title" | "textarea" => State::RcData,
                    "style" | "iframe" | "xmp" | "noembed" | "noframes" => State::RawText,
                    "plaintext" => State::PlainText,
                    _ => State::Data,
                });
                let attr = |n: &str| {
                    tag.attributes
                        .get(n.as_bytes())
                        .map(|v| String::from_utf8_lossy(v).into_owned())
                };
                is_data = name == "script"
                    && attr("type").is_some_and(|t| t.trim() == "application/json");
                render.open(&name, &attr);
            }
            Token::EndTag(tag) => {
                is_data = false;
                render.close(&String::from_utf8_lossy(&tag.name));
            }
            Token::String(words) if is_data => render.done.for_scripts += words.len(),
            Token::String(words) => render.push_text(&String::from_utf8_lossy(&words)),
            _ => {}
        }
    }
    render.end()
}

/// Other text formats are left unchanged, except that links are numbered.
pub fn other(page: &str, links: &mut Links) -> Text {
    let text: String = page.chars().filter_map(plain).collect();
    let mut labels = Vec::new();
    // A page could consist entirely of the beginnings of links, so the search for each is limited.
    let near = |from: usize, to: usize| {
        let from = (from..=to)
            .find(|i| text.is_char_boundary(*i))
            .unwrap_or(to);
        let to = (from..=to)
            .rev()
            .find(|i| text.is_char_boundary(*i))
            .unwrap_or(from);
        &text[from..to]
    };
    for (at, _) in text.match_indices("](").take(20_000) {
        let to = near(at + 2, text.len().min(at + 2002))
            .split([')', ' ', '\n'])
            .next()
            .unwrap_or("");
        let label = near(at.saturating_sub(200), at)
            .rsplit(['[', '\n'])
            .next()
            .unwrap_or("");
        labels.extend(links.number(to).map(|n| (n, label.to_string())));
    }
    for address in crate::web::written(&text) {
        labels.extend(links.number(address.as_str()).map(|n| (n, String::new())));
    }
    Text {
        text: text.trim_end().to_string(),
        labels,
        ..Text::default()
    }
}

// ---- excerpts ----

/// The headings of a page with their line numbers. If there are many, only the highest levels are
/// included.
pub fn outline(text: &str) -> String {
    const MAX_HEADINGS: usize = 40;
    let mut in_code = false;
    let mut all = Vec::new();
    for (i, line) in text.lines().enumerate() {
        in_code ^= line.starts_with("```");
        let rank = line.bytes().take_while(|b| *b == b'#').count();
        if !in_code && (1..=6).contains(&rank) && line.as_bytes().get(rank) == Some(&b' ') {
            all.push((i + 1, rank, line));
        }
    }
    let rank = (1..=6)
        .rev()
        .find(|r| all.iter().filter(|h| h.1 <= *r).count() <= MAX_HEADINGS)
        .unwrap_or(1);
    let shown: Vec<_> = all
        .iter()
        .filter(|h| h.1 <= rank)
        .take(MAX_HEADINGS)
        .collect();
    let mut out: Vec<String> = shown
        .iter()
        .map(|(n, _, line)| format!("{n}: {}", cut(line, 120)))
        .collect();
    if shown.len() < all.len() {
        out.push(format!("({} more: grep -n '^#')", all.len() - shown.len()));
    }
    out.join("\n")
}

/// Shorten the text to this many characters, with an ellipsis.
fn cut(s: &str, most: usize) -> String {
    match s.char_indices().nth(most) {
        Some((at, _)) => format!("{}…", &s[..at]),
        None => s.to_string(),
    }
}

/// The words that a search can use, without the most common ones.
fn words(s: &str) -> impl Iterator<Item = String> + '_ {
    const COMMON: [&str; 30] = [
        "the", "an", "of", "to", "is", "in", "on", "for", "and", "or", "what", "which", "how",
        "does", "do", "by", "when", "it", "be", "at", "with", "from", "not", "are", "that", "this",
        "as", "find", "page", "all",
    ];
    // Chinese, Japanese and Thai are written without spaces, so each pair of characters is treated
    // as a word.
    let is_dense = |c: char| matches!(c, '\u{e00}'..='\u{eff}' | '\u{2e80}'..='\u{9fff}' | '\u{20000}'..='\u{3ffff}');
    let all = s
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| w.len() > 1)
        .map(str::to_lowercase);
    all.filter(|w| !COMMON.contains(&w.as_str()))
        .flat_map(move |w| match w.chars().any(is_dense) {
            true => {
                let signs: Vec<char> = w.chars().collect();
                signs
                    .windows(2.min(signs.len()))
                    .map(|two| two.iter().collect())
                    .collect()
            }
            false => vec![w],
        })
}

/// The excerpts most relevant to these words, in their original order and with line numbers, like
/// the output of `grep -n`. Relevance is based on word frequency only: rare words have a higher
/// weight than common ones.
pub fn passages(text: &str, wanted: &str, room: usize) -> String {
    const PART: usize = 500;
    // Split long lines, so that one of them cannot use up the available space.
    let mut pieces: Vec<(usize, &str)> = Vec::new();
    for (i, line) in text.lines().enumerate() {
        let mut rest = line;
        while let Some((at, _)) = rest.char_indices().nth(PART) {
            pieces.push((i + 1, &rest[..at]));
            rest = &rest[at..];
        }
        pieces.push((i + 1, rest));
    }
    let mut parts: Vec<Vec<(usize, &str)>> = Vec::new();
    let mut size = PART;
    for piece in pieces.into_iter().filter(|p| !p.1.trim().is_empty()) {
        if size >= PART || piece.1.starts_with("# ") || piece.1.starts_with("## ") {
            parts.push(Vec::new());
            size = 0;
        }
        size += piece.1.len() + 1;
        parts.last_mut().into_iter().for_each(|p| p.push(piece));
    }
    let shown = |part: &[(usize, &str)]| {
        part.iter()
            .map(|(number, line)| format!("{number}: {line}\n"))
            .collect::<String>()
    };
    let mut whole = String::new();
    for part in &parts {
        whole.push_str(&shown(part));
    }
    if whole.len() <= room {
        return whole.trim_end().to_string();
    }
    let counts = |part: &Vec<(usize, &str)>| {
        let mut counts: HashMap<String, f64> = HashMap::new();
        for (_, line) in part {
            for word in words(line) {
                *counts.entry(word).or_default() += 1.0;
            }
        }
        counts
    };
    let counted: Vec<_> = parts.iter().map(counts).collect();
    let many = counted.len() as f64;
    let mean = counted
        .iter()
        .map(|counts| counts.values().sum::<f64>())
        .sum::<f64>()
        / many;
    let mut wanted: Vec<String> = words(wanted).collect();
    wanted.sort();
    wanted.dedup();
    let mut weights: Vec<(String, f64)> = Vec::new();
    for word in wanted {
        let has = counted
            .iter()
            .filter(|counts| counts.contains_key(&word))
            .count() as f64;
        let weight = (1.0 + (many - has + 0.5) / (has + 0.5)).ln();
        weights.push((word, weight));
    }
    let score = |counts: &HashMap<String, f64>| -> f64 {
        let long = 1.2 * (0.25 + 0.75 * counts.values().sum::<f64>() / mean.max(1.0));
        let mut score = 0.0;
        for (word, weight) in &weights {
            if let Some(count) = counts.get(word) {
                score += weight * count * 2.2 / (count + long);
            }
        }
        score
    };
    let mut order: Vec<(usize, f64)> = Vec::new();
    for (index, counts) in counted.iter().enumerate() {
        let value = score(counts);
        if value > 0.0 {
            order.push((index, value));
        }
    }
    order.sort_by(|first, second| second.1.total_cmp(&first.1));
    if order.is_empty() {
        // If nothing matches, show the beginning.
        order = (0..parts.len()).map(|index| (index, 0.0)).collect();
    }
    let (mut chosen, mut used) = (Vec::new(), 0);
    for (index, _) in order {
        let len = shown(&parts[index]).len();
        if used + len <= room {
            used += len;
            chosen.push(index);
        } else if used * 5 >= room * 4 {
            break;
        }
    }
    chosen.sort_unstable();
    let mut out = String::new();
    let mut last = None;
    for index in chosen {
        if last.is_some_and(|last| last + 1 != index) {
            out.push_str("…\n");
        }
        out.push_str(&shown(&parts[index]));
        last = Some(index);
    }
    out.trim_end().to_string()
}
