//! The `skein` command: argument parsing and dispatch. The commands are documented in `skein.1`.

mod add;
mod ask;
mod cost;
mod desk;
mod roles;
mod setup;
mod stats;
mod voice;

use ask::Fail;
use std::collections::{BTreeMap, HashSet};

struct Command {
    name: &'static str,
    /// The synopsis, as in the manual.
    usage: &'static str,
    /// The accepted options. A trailing colon means that the option takes a value; a plus means that it can
    /// be repeated. `--after`, `--told` and `--typed` are used by the application: they prevent duplicate
    /// requests, identify notices already shown to the user, and mark piped input as typed by the user.
    options: &'static [&'static str],
    takes: &'static [&'static str],
    optional_operands: usize,
    run: fn(&Given) -> Result<i32, Fail>,
}

impl Command {
    fn line(&self) -> String {
        format!("skein {} {}", self.name, self.usage)
            .trim_end()
            .to_string()
    }
}

const COMMANDS: &[Command] = &[
    Command {
        name: "add",
        usage: "[-jl] [-n name] [-r role] [-t tier] model[@provider][:effort]",
        options: &["-j", "-l", "-n:", "-r:", "-t:"],
        takes: &["a model or a route"],
        optional_operands: 0,
        run: add::add,
    },
    Command {
        name: "ask",
        usage: "[-d] [-e effort] [-m route] [-n name] [-p picture] [-r role] [-w subagent] question",
        options: &["-d", "-e:", "-m:", "-n:", "-p+", "-r:", "-w+", "--after:", "--typed"],
        takes: &["a question"],
        optional_operands: 0,
        run: ask::ask,
    },
    Command { name: "config", usage: "", options: &[], takes: &[], optional_operands: 0, run: setup::config },
    Command { name: "cost", usage: "[-j]", options: &["-j"], takes: &[], optional_operands: 0, run: cost::cost },
    Command { name: "diff", usage: "[-j] thread", options: &["-j"], takes: &["a thread"], optional_operands: 0, run: desk::diff },
    Command {
        name: "effort",
        usage: "[-r role] [thread [effort]]",
        options: &["-r:"],
        takes: &["a thread", "an effort"],
        optional_operands: 2,
        run: ask::effort,
    },
    Command {
        name: "fork",
        usage: "[-r role | -b message | -jl] thread",
        options: &["-b:", "-j", "-l", "-r:"],
        takes: &["a thread"],
        optional_operands: 0,
        run: ask::fork,
    },
    Command {
        name: "list",
        usage: "[-aj] [thread]",
        options: &["-a", "-j"],
        takes: &["a thread"],
        optional_operands: 1,
        run: desk::list,
    },
    Command {
        name: "login",
        usage: "claude | chatgpt | openrouter",
        options: &[],
        takes: &["claude, chatgpt or openrouter"],
        optional_operands: 0,
        run: setup::login,
    },
    Command {
        name: "model",
        usage: "[-aj] [-e effort] [-r role] [thread [route]]",
        options: &["-a", "-e:", "-j", "-r:"],
        takes: &["a thread", "a route"],
        optional_operands: 2,
        run: ask::model,
    },
    Command {
        name: "name",
        usage: "thread name",
        options: &[],
        takes: &["a thread", "a name"],
        optional_operands: 0,
        run: ask::name,
    },
    Command { name: "put-away", usage: "thread", options: &[], takes: &["a thread"], optional_operands: 0, run: desk::put_away },
    Command { name: "refresh", usage: "[--models] [route]", options: &["--models"], takes: &["a route"], optional_operands: 1, run: add::refresh },
    Command {
        name: "reply",
        usage: "[-d] [--later] [-C dir] [-e effort] [-m route] [-p picture] [-w subagent] [--accept-unknown-cost] thread question",
        options: &[
            "-d",
            "--later",
            "-C:",
            "-e:",
            "-m:",
            "-p+",
            "-w+",
            "--accept-unknown-cost",
            "--after:",
            "--told+",
            "--typed",
        ],
        takes: &["a thread", "a question"],
        optional_operands: 0,
        run: ask::reply,
    },
    Command {
        name: "retry",
        usage: "[-d] [-C dir] [-e effort] [-m route] [--accept-unknown-cost] thread",
        options: &["-d", "-C:", "-e:", "-m:", "--accept-unknown-cost", "--after:", "--told+"],
        takes: &["a thread"],
        optional_operands: 0,
        run: ask::retry,
    },
    Command {
        name: "role",
        usage: "[-j] [-e] [-r role] [-s setting=value] [role]",
        options: &["-e", "-j", "-r:", "-s+"],
        takes: &["a role"],
        optional_operands: 1,
        run: roles::roles,
    },
    Command { name: "rm", usage: "thread", options: &[], takes: &["a thread"], optional_operands: 0, run: desk::rm },
    Command { name: "search", usage: "string", options: &[], takes: &["a string"], optional_operands: 0, run: desk::search },
    Command { name: "shorten", usage: "thread", options: &[], takes: &["a thread"], optional_operands: 0, run: desk::shorten },
    Command {
        name: "show",
        usage: "[-fjl] thread [page]",
        options: &["-f", "-j", "-l"],
        takes: &["a thread", "a page"],
        optional_operands: 1,
        run: desk::show,
    },
    Command { name: "stats", usage: "[-j] [--delete-records]", options: &["-j", "--delete-records"], takes: &[], optional_operands: 0, run: stats::stats },
    Command { name: "stop", usage: "thread", options: &[], takes: &["a thread"], optional_operands: 0, run: desk::stop },
    Command { name: "undo", usage: "[--change id] thread", options: &["--change:"], takes: &["a thread"], optional_operands: 0, run: desk::undo },
    Command {
        name: "unsend",
        usage: "thread",
        options: &["--note:"],
        takes: &["a thread"],
        optional_operands: 0,
        run: ask::unsend,
    },
];

/// The parsed options and operands of a command.
#[derive(Default)]
pub struct Given {
    on: HashSet<String>,
    values: BTreeMap<String, Vec<String>>,
    pub operands: Vec<String>,
}

impl Given {
    pub fn has(&self, option: &str) -> bool {
        self.on.contains(option)
    }

    pub fn value(&self, option: &str) -> Option<&str> {
        self.all(option).first().map(String::as_str)
    }

    pub fn all(&self, option: &str) -> &[String] {
        self.values.get(option).map_or(&[], Vec::as_slice)
    }

    /// Parse arguments like getopt(3), except that options can follow operands. Arguments that begin with a
    /// dash are options, except for a single `-` and anything after `--`. This prevents a mistyped option
    /// from being sent to a model as part of a question.
    fn read(args: &[String], known: &[&str]) -> Result<Self, String> {
        let mut out = Self::default();
        let mut args = args.iter();
        while let Some(arg) = args.next() {
            if arg == "--" {
                out.operands.extend(args.by_ref().cloned());
            } else if arg.len() < 2 || !arg.starts_with('-') {
                out.operands.push(arg.clone());
            } else {
                // Either one long option, or a group of short ones, the last of which can have its value
                // attached.
                let mut rest = if arg.starts_with("--") { "" } else { &arg[1..] };
                loop {
                    let letter = rest.chars().next();
                    let name = letter.map_or_else(|| arg.clone(), |c| format!("-{c}"));
                    rest = &rest[letter.map_or(0, char::len_utf8)..];
                    let again = known.contains(&format!("{name}+").as_str());
                    if again || known.contains(&format!("{name}:").as_str()) {
                        let value = match rest {
                            "" => args
                                .next()
                                .filter(|v| v.len() < 2 || !v.starts_with('-'))
                                .cloned(),
                            _ => Some(rest.to_string()),
                        };
                        let value = value.ok_or_else(|| format!("option {name} needs a value"))?;
                        let all = out.values.entry(name.clone()).or_default();
                        all.push(value);
                        if all.len() > 1 && !again {
                            return Err(format!("option {name} can only be given once"));
                        }
                        break;
                    }
                    if !known.contains(&name.as_str()) && !["-h", "--help"].contains(&name.as_str())
                    {
                        return Err(format!("unknown option {arg}"));
                    }
                    out.on.insert(name);
                    if rest.is_empty() {
                        break;
                    }
                }
            }
        }
        Ok(out)
    }
}

fn usage() -> String {
    let all: String = COMMANDS
        .iter()
        .map(|c| format!("       {}\n", c.line()))
        .collect();
    format!("usage: skein [-hV]\n{all}See skein(1).\n")
}

fn command(c: &Command, args: &[String]) -> Result<i32, Fail> {
    let help = |error: String| Fail::from(error).hint(format!("skein {} -h", c.name));
    let given = Given::read(args, c.options).map_err(help)?;
    if given.has("-h") || given.has("--help") {
        return voice::say(&format!("usage: {}\n", c.line()))
            .map(|()| 0)
            .map_err(Into::into);
    }
    let least = c.takes.len() - c.optional_operands;
    if !(least..=c.takes.len()).contains(&given.operands.len()) {
        let takes = if given.operands.len() < least {
            &c.takes[..least]
        } else {
            c.takes
        };
        let takes = if takes.is_empty() {
            "nothing".to_string()
        } else {
            takes.join(" and ")
        };
        let quotes = if given.operands.len() > c.takes.len() && c.takes.contains(&"a question") {
            ", in quotes"
        } else {
            ""
        };
        return Err(help(format!("{} takes {takes}{quotes}", c.name)));
    }
    (c.run)(&given)
}

/// Suggest a command for a typing error or for a name used by other programs or the shell.
fn suggested_command(word: &str) -> Option<&'static str> {
    let name = match word {
        "agents" | "subagents" | "ls" | "ps" | "resume" | "sessions" | "status" | "threads" => {
            "list"
        }
        "cat" => "show",
        "clear" | "new" => "ask",
        "compact" => "shorten",
        "cp" => "fork",
        "delete" => "rm",
        "kill" => "stop",
        "mv" => "name",
        "permissions" => "role",
        "provider" => "model",
        "rename" => "name",
        "rewind" => "undo",
        "think" => "effort",
        "refs" | "sources" => "show",
        "context" | "tokens" => "cost",
        "usage" => "stats",
        _ => {
            // One letter added, missing or replaced, or two adjacent letters swapped.
            let near = |name: &str| {
                let (a, b) = (word.as_bytes(), name.as_bytes());
                let same = a.iter().zip(b).take_while(|(x, y)| x == y).count();
                let (x, y) = (&a[same..], &b[same..]);
                x.get(1..) == Some(y)
                    || y.get(1..) == Some(x)
                    || x.get(1..).is_some_and(|x| y.get(1..) == Some(x))
                    || matches!((x, y), ([p, q, r @ ..], [s, t, u @ ..]) if p == t && q == s && r == u)
            };
            let mut fits = COMMANDS
                .iter()
                .map(|c| c.name)
                .filter(|name| word.len() > 2 && near(name));
            return fits.next().filter(|_| fits.next().is_none());
        }
    };
    Some(name)
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let done = match args.first().map(String::as_str) {
        None if desk::is_for_a_person() => {
            setup::begin(&Given::default()).and_then(|()| desk::app(&[]))
        }
        None => Err(Fail::from("the application needs a terminal").hint("skein -h")),
        Some("-h" | "--help") => voice::say(&usage()).map(|()| 0).map_err(Into::into),
        Some("-V" | "--version") => voice::say(concat!("skein ", env!("CARGO_PKG_VERSION"), "\n"))
            .map(|()| 0)
            .map_err(Into::into),
        // Used by Skein to start a subagent. The job is read from standard input.
        // Leads that were started before an upgrade still use the earlier name.
        Some("--subagent" | "--helper") => ask::help(),
        Some(word) => match COMMANDS.iter().find(|c| c.name == word) {
            Some(c) => command(c, &args[1..]),
            None if word.starts_with('-') => {
                Err(Fail::from(format!("unknown option {word}")).hint("skein -h"))
            }
            None => {
                let meant = suggested_command(word)
                    .map_or("skein -h".into(), |name| format!("skein {name} -h"));
                Err(Fail::from(format!("unknown command {word:?}")).hint(meant))
            }
        },
    };
    std::process::exit(done.unwrap_or_else(|f| {
        f.report();
        f.code
    }));
}
