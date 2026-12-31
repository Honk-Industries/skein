//! Terminal output of `skein ask` and related commands. The answer is written to standard output,
//! everything else to standard error. Control characters are removed from text that comes from a
//! model or a program. In a terminal, Skein's own lines are dimmed. Because sanitized text cannot
//! change its style, it cannot imitate Skein's own lines.

use skein::config::Billing;
use skein::context::Context;
use skein::engine::counted;
use skein::events::{ChangedFile, Event, Failure, Reason};
use skein::role::{outside, reach, ON_THE_WEB};
use skein::spend::Spend;
use skein::terms::{Route, Terms};
use std::io::{IsTerminal, Write};
use std::path::Path;

use skein_shared::text::{display_width, truncate_width};
pub use skein_shared::text::{sanitize_text, single_line};

/// The first line of a text, shortened.
fn line(text: &str) -> String {
    let text = text.trim();
    let first = text.lines().next().unwrap_or("");
    let short: String = single_line(first).chars().take(100).collect();
    let cut = short.len() < single_line(text).len();
    short + if cut { " …" } else { "" }
}

/// One line of text, shortened to a display width while preserving its spacing.
fn clip_line(text: &str, max: usize) -> String {
    let clean = text.trim_end();
    if display_width(clean) <= max {
        return clean.to_string();
    }
    truncate_width(clean, max)
}

/// Format an exec command for display, preserving multiple lines so shell syntax stays readable.
fn format_exec_command(text: &str) -> Vec<String> {
    let without_cr = text.replace('\r', "");
    let cleaned = sanitize_text(&without_cr).replace('\t', "    ");
    let mut lines: Vec<String> = cleaned.split('\n').map(str::to_string).collect();
    while lines.last().is_some_and(String::is_empty) {
        lines.pop();
    }
    if lines.is_empty() {
        return vec!["$ ".to_string()];
    }
    if lines.len() == 1 {
        return vec![format!("$ {}", clip_line(&lines[0], 100))];
    }
    let mut out = Vec::new();
    out.push(format!("$ {}", clip_line(&lines[0], 100)));
    let shown = lines.len().min(4);
    for line in &lines[1..shown] {
        out.push(format!("  {}", clip_line(line, 100)));
    }
    if lines.len() > 4 {
        out.push(format!("  … (+{} more lines)", lines.len() - 4));
    }
    out
}

/// Print one of Skein's own lines.
pub fn write_stderr(text: &str) {
    if std::io::stderr().is_terminal() {
        eprintln!("\x1b[2m{text}\x1b[0m");
    } else {
        eprintln!("{text}");
    }
}

/// Describe files that undo cannot restore if the next command changes them.
fn not_copied(files: u64, bytes: u64) -> String {
    format!(
        "undo can't restore {} ({} MB) if this command changes {}: from this volume, Skein copies at most 1 GB for \
         a turn, and no file that is larger than 64 MB or is being modified",
        counted(files, "file"),
        bytes.div_ceil(1 << 20),
        if files == 1 { "it" } else { "them" }
    )
}

/// Print an answer. A closed pipe is not an error, because the answer is stored in the thread.
pub fn write_stdout(text: &str) -> Result<(), String> {
    let mut out = std::io::stdout().lock();
    match out.write_all(text.as_bytes()).and_then(|()| out.flush()) {
        Err(e) if e.kind() != std::io::ErrorKind::BrokenPipe => {
            Err(format!("standard output: {e}"))
        }
        _ => Ok(()),
    }
}

/// A sum of values that may be missing from some responses.
#[derive(Default)]
struct Count {
    sum: u64,
    known: bool,
    missing: bool,
}

impl Count {
    fn add(&mut self, n: Option<u64>) {
        self.sum = self.sum.saturating_add(n.unwrap_or(0));
        self.known |= n.is_some();
        self.missing |= n.is_none();
    }

    fn show(&self) -> String {
        match (self.known, self.missing) {
            (true, false) => self.sum.to_string(),
            (true, true) => format!("at least {}", self.sum),
            (false, _) => "unknown".to_string(),
        }
    }
}

/// The result of a run.
#[derive(Clone, PartialEq)]
pub enum CommandEnding {
    Finished,
    NeedsAnswer(String),
    Failed(String, Option<Failure>),
    Stopped(Reason, String, Option<Failure>),
}

impl CommandEnding {
    /// Keep the most recent result until another question is asked.
    pub fn update(last: &mut Option<Self>, e: &Event) {
        *last = match e {
            Event::Said { .. } | Event::Answered { .. } => None,
            Event::Finished => Some(Self::Finished),
            Event::Ask { id, .. } => Some(Self::NeedsAnswer(id.to_string())),
            Event::Failed { why, failure, .. } => {
                Some(Self::Failed(why.to_string(), failure.clone()))
            }
            Event::Stopped {
                reason,
                why,
                failure,
                ..
            } => Some(Self::Stopped(*reason, why.to_string(), failure.clone())),
            _ => return,
        };
    }

    pub fn code(&self) -> i32 {
        match self {
            Self::Finished | Self::NeedsAnswer(_) => 0,
            Self::Stopped(Reason::Owner, _, _) => 130,
            _ => 1,
        }
    }
}

#[derive(Default)]
pub struct TerminalOutput {
    /// Whether the answer is displayed while it is being received.
    live: bool,
    requests: u32,
    input: Count,
    cached: Count,
    output: Count,
    /// The current command, as displayed.
    command: Vec<String>,
    /// The model's most recent text, until it is known whether it is the answer.
    words: String,
    /// The part of `words` that has already been displayed.
    shown: String,
    pub ending: Option<CommandEnding>,
    pub failed: Option<String>,
    /// The context size of the model and the context usage of the thread.
    limit: Option<u64>,
    context: Option<Context>,
    warned: bool,
    /// The last reported deviation of the provider from the request.
    differs: Option<String>,
    /// The name of the thread, which is the prefix of its subagents' names.
    thread: String,
}

impl TerminalOutput {
    pub fn new(limit: Option<u64>, thread: &str) -> Self {
        Self {
            live: std::io::stdout().is_terminal(),
            limit,
            thread: thread.to_string(),
            ..Self::default()
        }
    }

    /// Print a context warning once, as soon as it applies.
    pub fn warn_about_context(&mut self, context: Context) {
        self.context = Some(context);
        let Some(why) = context.warning(self.limit) else {
            return;
        };
        if !std::mem::replace(&mut self.warned, true) {
            write_stderr(&format!(
                "  {}. {why}. To free up context: skein shorten",
                context.words(self.limit)
            ));
        }
    }

    /// Text that is still being received.
    pub fn partial(&mut self, text: &str) {
        if self.live {
            self.put(&sanitize_text(text));
            self.shown += text;
        }
    }

    /// The name of a subagent, as an argument for a command line.
    fn named(&self, subagent: &str) -> String {
        if self.thread.is_empty() {
            line(subagent)
        } else {
            format!("{}/{}", self.thread, line(subagent))
        }
    }

    fn put(&mut self, text: &str) {
        if let Err(e) = write_stdout(text) {
            self.failed.get_or_insert(e);
        }
    }

    /// The text is complete. If part of it has been displayed, print only the rest.
    fn finish_text(&mut self) {
        let (words, shown) = (
            std::mem::take(&mut self.words),
            std::mem::take(&mut self.shown),
        );
        match words.strip_prefix(shown.as_str()) {
            Some(rest) if !shown.is_empty() => {
                self.put(&format!("{}\n", sanitize_text(rest.trim_end())))
            }
            _ => {
                let gap = if shown.is_empty() { "" } else { "\n" };
                self.put(&format!("{gap}{}\n", sanitize_text(words.trim_end())));
            }
        }
    }

    pub fn event(&mut self, e: &Event) {
        CommandEnding::update(&mut self.ending, e);
        match e {
            Event::Tool {
                name,
                argument,
                subagents,
                ..
            } => {
                // Text that accompanies a tool call.
                if !self.shown.is_empty() {
                    self.finish_text();
                } else if !self.words.trim().is_empty() {
                    // This is not one of Skein's own lines, so it is labeled and not dimmed.
                    eprintln!("  model: {}", line(&self.words));
                }
                self.words.clear();
                if *name == "exec" {
                    self.command = format_exec_command(argument.as_deref().unwrap_or(""));
                } else {
                    let what = argument.as_deref().map(line).unwrap_or_default();
                    self.command = vec![format!("> {} {what}", line(name))];
                }
                if !subagents.is_empty() {
                    // Print the names, so that the user can view or stop a subagent while it is
                    // working.
                    self.command.clear();
                    for subagent in subagents {
                        write_stderr(&format!(
                            "> {}  {}",
                            self.named(&subagent.name),
                            line(&subagent.task)
                        ));
                    }
                }
            }
            Event::ToolEnd { ms, subagents, .. } if !subagents.is_empty() => {
                for subagent in subagents.iter().map(|entry| &entry.back) {
                    let why = subagent
                        .why
                        .as_ref()
                        .map_or(String::new(), |w| format!(": {}", line(w)));
                    let took = match subagent.requests {
                        0 => String::new(),
                        n => format!(
                            " · {} · {} · {}",
                            line(&subagent.model),
                            counted(n.into(), "request"),
                            line(&subagent.cost)
                        ),
                    };
                    let duration = match subagent.duration_ms {
                        Some(ms) if ms >= 1000 => format!(" · {:.1} s", ms as f64 / 1000.0),
                        Some(ms) => format!(" · {ms} ms"),
                        None => String::new(),
                    };
                    write_stderr(&format!(
                        "    {} {}{why}{took}{duration}",
                        self.named(&subagent.name),
                        line(&subagent.state)
                    ));
                    subagent
                        .searched
                        .iter()
                        .for_each(|s| write_stderr(&format!("      searched {}", line(s))));
                }
                write_stderr(&format!("    {:.1} s total", *ms as f64 / 1000.0));
            }
            Event::ToolEnd {
                ms,
                end,
                omitted_bytes,
                used,
                ..
            } => {
                let cut = match omitted_bytes {
                    0 => String::new(),
                    n => format!(", output truncated for the model: {n} bytes omitted"),
                };
                // Print CPU usage only when it is significant. The events record every measurement.
                let cost = used
                    .filter(|u| u.cpu_ms() >= 1000)
                    .map_or(String::new(), |u| {
                        let peak = u.peak_rss_bytes.map_or(String::new(), |b| {
                            format!(", {} MB of memory", b / 1_000_000)
                        });
                        format!(", {:.1} s CPU time{peak}", u.cpu_ms() as f64 / 1000.0)
                    });
                self.name_command();
                write_stderr(&format!("    {}{cut}  {ms} ms{cost}", line(end)));
            }
            Event::Reply {
                text,
                tokens_in,
                tokens_cached,
                tokens_out,
                context_measured,
                context_estimated,
                differs,
                ..
            } => {
                if let Some(d) = differs.as_ref().filter(|_| self.differs != *differs) {
                    write_stderr(&format!("  {}", single_line(d)));
                }
                self.differs.clone_from(differs);
                self.warn_about_context(Context {
                    measured: *context_measured,
                    estimated: *context_estimated,
                    ..Context::default()
                });
                self.requests += 1;
                self.input.add(*tokens_in);
                self.cached.add(*tokens_cached);
                self.output.add(*tokens_out);
                self.words = text.to_string();
            }
            Event::NotCopied { files, bytes } => {
                self.name_command();
                write_stderr(&format!("    {}", not_copied(*files, *bytes)));
            }
            Event::Changed {
                files,
                doubt,
                ignored,
                lost,
                ..
            } => {
                const MAX_FILES_SHOWN: usize = 20;
                self.name_command();
                let here = std::env::current_dir().unwrap_or_default();
                files
                    .iter()
                    .take(MAX_FILES_SHOWN)
                    .for_each(|f| write_stderr(&format!("    {}", change(f, &here))));
                if files.len() > MAX_FILES_SHOWN {
                    write_stderr(&format!(
                        "    and {} more: skein diff",
                        counted((files.len() - MAX_FILES_SHOWN) as u64, "file")
                    ));
                }
                if !ignored.is_empty() {
                    write_stderr(&format!(
                        "    created but not tracked: {}",
                        line(&below(ignored, &here))
                    ));
                }
                if !lost.is_empty() {
                    write_stderr(&format!(
                        "    deleted but not tracked: {}",
                        line(&below(lost, &here))
                    ));
                }
                if let Some(doubt) = doubt {
                    write_stderr(&format!("  {}", single_line(doubt)));
                }
            }
            // The queries are printed with the call, and the number of searches at the end.
            Event::Instructions { instructions } => {
                for instruction in *instructions {
                    write_stderr(&format!(
                        "  instructions: {} ({} bytes, sha256 {})",
                        line(&instruction.path),
                        instruction.bytes,
                        &instruction.sha256[..instruction.sha256.len().min(12)]
                    ));
                }
            }
            Event::Search { .. } => {}
            Event::Undone { .. } | Event::Shortened { kept_tokens: None } => {}
            Event::Shortened { .. } => {
                write_stderr("  older command output is no longer sent, to free up context")
            }
            Event::Renewed => write_stderr("  ChatGPT sign-in renewed"),
            Event::Busy { why, seconds } => write_stderr(&format!(
                "  the provider is busy, {}; retrying in {seconds} s",
                single_line(why)
            )),
            Event::Finished => self.finish_text(),
            Event::Ask {
                id,
                kind,
                title,
                facts,
                choices,
                waits,
            } => {
                self.finish_text();
                let label = match kind {
                    skein::journal::AskKind::Choice => "question",
                    skein::journal::AskKind::Permission => "permission request",
                };
                write_stderr(&format!("? {label} ({id}): {}", single_line(title)));
                for (key, value) in *facts {
                    write_stderr(&format!("  {}: {}", single_line(key), single_line(value)));
                }
                for (index, (choice_name, description)) in choices.iter().enumerate() {
                    if description.is_empty() {
                        write_stderr(&format!("  {}. {}", index + 1, single_line(choice_name)));
                    } else {
                        write_stderr(&format!(
                            "  {}. {} — {}",
                            index + 1,
                            single_line(choice_name),
                            single_line(description)
                        ));
                    }
                }
                if !waits.is_empty() {
                    write_stderr(&format!("  {}", single_line(waits)));
                }
            }
            Event::Answered { text, granted, .. } => {
                write_stderr(&format!("  answered: {}", single_line(text)));
                if let Some(grant) = granted {
                    write_stderr(&format!("  allowed: {}", single_line(grant)));
                }
            }
            Event::Withdrawn { why, .. } => {
                write_stderr(&format!("  question withdrawn: {}", single_line(why)));
            }
            Event::Failed { .. } | Event::Stopped { .. } => self.broke(),
            Event::Said { .. }
            | Event::Began { .. }
            | Event::Terms { .. }
            | Event::Model { .. }
            | Event::Request { .. }
            | Event::Lost { .. } => {}
        }
    }

    /// Print the command above its result.
    fn name_command(&mut self) {
        for line in std::mem::take(&mut self.command) {
            write_stderr(&line);
        }
    }

    /// Report an interrupted response, so that partial text is not mistaken for an answer.
    fn broke(&mut self) {
        if !std::mem::take(&mut self.shown).is_empty() {
            self.put("\n");
            write_stderr("  … the response was interrupted here. This is not an answer.");
        }
        self.words.clear();
    }

    /// The usage of this run and the total cost of the thread.
    pub fn footer(
        &self,
        terms: Option<&Terms>,
        spend: Option<Spend>,
        seconds: f32,
    ) -> Option<String> {
        if self.requests == 0 {
            return None;
        }
        let mut out = format!(
            "{} · tokens in: {}",
            counted(self.requests.into(), "request"),
            self.input.show()
        );
        let known = !self.input.missing && !self.cached.missing && self.input.sum > 0;
        if let Some(all) = self.cached.sum.checked_mul(100).filter(|_| known) {
            out += &format!(" ({}% cached)", all / self.input.sum);
        }
        out += &format!(", out: {} · {seconds:.1} s", self.output.show());
        if terms.is_some_and(|t| t.route.billing == Billing::Subscription) {
            out += " · subscription usage: unknown";
        }
        match spend {
            None => out += " · cost so far: unknown",
            // The cost of a thread is still shown after switching to a subscription or local route.
            Some(s) if terms.is_some_and(|t| t.route.spends_money()) || !s.is_nothing() => {
                out += &format!(" · this thread cost {}", s.settled);
                if s.unknown > 0 {
                    out += &format!(
                        ", and {} at unknown cost",
                        counted(s.unknown.into(), "request")
                    );
                    if let Ok(Some(e)) = s.estimate() {
                        out += &format!(", estimated at {e}, which is not an upper bound");
                    }
                }
                if s.searches > 0 {
                    out += &format!(", and {}", s.searched_for());
                }
            }
            Some(_) => {}
        }
        if let Some(c) = self.context {
            out += &format!(" · {}", c.words(self.limit));
        }
        Some(out)
    }
}

/// Describe a route: model, provider, effort and billing.
pub fn route(r: &Route) -> String {
    let payer = match r.billing {
        Billing::Subscription => r.plan(),
        Billing::Metered => "metered",
        Billing::Local => "local",
    };
    let pinned = if r.effort_pinned { ", pinned" } else { "" };
    let effort = r
        .effort
        .as_ref()
        .map_or(String::new(), |e| format!(" · effort {e}{pinned}"));
    let tier = r
        .tier
        .as_ref()
        .map_or(String::new(), |t| format!(" · {t} tier"));
    format!("{} · {}{effort}{tier} · {payer}", r.model, r.provider())
}

/// The first few paths, relative to a directory.
pub fn below(paths: &[String], folder: &Path) -> String {
    let short = |p: &String| {
        Path::new(p)
            .strip_prefix(folder)
            .unwrap_or(Path::new(p))
            .to_string_lossy()
            .into_owned()
    };
    let some = paths
        .iter()
        .take(6)
        .map(short)
        .collect::<Vec<_>>()
        .join(", ");
    match paths.len().saturating_sub(6) {
        0 => some,
        more => format!("{some} and {more} more"),
    }
}

/// Describe a changed file, with its path relative to `folder`.
pub fn change(f: &ChangedFile, folder: &Path) -> String {
    let path = Path::new(f.path)
        .strip_prefix(folder)
        .unwrap_or(Path::new(f.path));
    let lines = [('+', f.added), ('-', f.removed)]
        .into_iter()
        .filter(|l| l.1 > 0);
    let lines: String = lines.map(|(sign, n)| format!(" {sign}{n}")).collect();
    format!("{} {}{lines}", f.how, line(&path.to_string_lossy()))
}

/// The first line of a thread's output: its role, route, what commands can reach and its name.
pub fn header(role: &str, terms: &Terms, name: &str) -> String {
    let sees = match &terms.view_notice {
        Some(notice) => notice.clone(),
        None => match &terms.access.search {
            Some(s) => outside(terms.access.web, &s.recipient()),
            None if terms.access.web => ON_THE_WEB.into(),
            None => reach(&terms.access.reads, &terms.access.writes),
        },
    };
    single_line(&format!(
        "{role} · {} · {sees} · thread {name}",
        route(&terms.route)
    ))
}
