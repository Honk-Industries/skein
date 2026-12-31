//! Command-line arguments and the table of subcommands.

use super::error::Fail;
use super::output;
use std::collections::{BTreeMap, HashSet};

pub(super) struct Command {
    pub(super) name: &'static str,
    /// The synopsis, as in the manual.
    pub(super) usage: &'static str,
    /// The accepted options. A trailing colon means the option takes a value; a plus means that it
    /// can be repeated. `--after`, `--told` and `--typed` are used by the application: `--after`
    /// prevents duplicate requests, `--told` identifies notices already shown to the user and
    /// `--typed` marks piped input as typed by the user.
    pub(super) options: &'static [&'static str],
    /// The operands, described as in the manual. A trailing `...` accepts any number.
    pub(super) takes: &'static [&'static str],
    /// How many of the trailing operands that `takes` names may be omitted.
    pub(super) optional_operands: usize,
    pub(super) run: fn(&Arguments) -> Result<i32, Fail>,
}

impl Command {
    pub(super) fn line(&self) -> String {
        format!("skein {} {}", self.name, self.usage)
            .trim_end()
            .to_string()
    }
}

pub(super) const COMMANDS: &[Command] = &[
    Command {
        name: "add",
        usage: "[-jl] [-n name] [-t tier] model[@provider][:effort]",
        options: &["-j", "-l", "-n:", "-t:"],
        takes: &["a model or a route"],
        optional_operands: 0,
        run: super::add::add,
    },
    Command {
        name: "answer",
        usage: "[-d] [-C dir] [--id id] [--choice n] [--accept-unknown-cost] thread [answer]",
        options: &[
            "-d",
            "-C:",
            "--id:",
            "--choice:",
            "--accept-unknown-cost",
            "--typed",
        ],
        takes: &["a thread", "an answer"],
        optional_operands: 1,
        run: super::ask::answer_question,
    },
    Command {
        name: "ask",
        usage: "[-d] [--clarify] [--delegate style] [-e effort] [-m route] [-n name] [-p picture] [-r role] [-w subagent] question",
        options: &[
            "-d",
            "--clarify",
            "--delegate:",
            "-e:",
            "-m:",
            "-n:",
            "-p+",
            "-r:",
            "-w+",
            "--after:",
            "--typed",
            "--provider+",
            "--accept-metered",
        ],
        takes: &["a question"],
        optional_operands: 0,
        run: super::ask::ask,
    },
    Command {
        name: "config",
        usage: "[--test-search service]",
        options: &["--test-search:"],
        takes: &[],
        optional_operands: 0,
        run: super::setup::config,
    },
    Command { name: "cost", usage: "[-j]", options: &["-j"], takes: &[], optional_operands: 0, run: super::cost::cost },
    Command {
        name: "delegate",
        usage: "[-j] [-r role] [thread [style]]",
        options: &["-j", "-r:"],
        takes: &["a thread", "a delegation style"],
        optional_operands: 2,
        run: super::ask::delegate,
    },
    Command { name: "diff", usage: "[-j] thread", options: &["-j"], takes: &["a thread"], optional_operands: 0, run: super::desk::diff },
    Command {
        name: "effort",
        usage: "[-r role] [thread [effort]]",
        options: &["-r:"],
        takes: &["a thread", "an effort"],
        optional_operands: 2,
        run: super::ask::effort,
    },
    Command {
        name: "fork",
        usage: "[-b message | -jl] thread",
        options: &["-b:", "-j", "-l"],
        takes: &["a thread"],
        optional_operands: 0,
        run: super::ask::fork,
    },
    Command {
        name: "list",
        usage: "[-aj] [thread]",
        options: &["-a", "-j"],
        takes: &["a thread"],
        optional_operands: 1,
        run: super::desk::list,
    },
    Command {
        name: "login",
        usage: "claude | chatgpt | openrouter | parallel",
        options: &[],
        takes: &["claude, chatgpt, openrouter or parallel"],
        optional_operands: 0,
        run: super::setup::login,
    },
    Command {
        name: "mcp",
        usage: "[-j] [list | show name | add [--approve] [--timeout s] [--env var] name command [arg...] | discover name | approve name | revoke name | rm name]",
        options: &["-j", "--approve", "--timeout:", "--about:", "--env+"],
        takes: &["an action", "..."],
        optional_operands: 2,
        run: super::mcp::mcp_command,
    },
    Command {
        name: "model",
        usage: "[-aj] [-e effort] [-r role] [--accept-metered] [--provider provider] [thread [route]]",
        options: &["-a", "-e:", "-j", "-r:", "--accept-metered", "--provider+"],
        takes: &["a thread", "a route"],
        optional_operands: 2,
        run: super::ask::model,
    },
    Command {
        name: "name",
        usage: "thread name",
        options: &[],
        takes: &["a thread", "a name"],
        optional_operands: 0,
        run: super::ask::name,
    },
    Command { name: "put-away", usage: "[-u] thread", options: &["-u"], takes: &["a thread"], optional_operands: 0, run: super::desk::put_away },
    Command { name: "refresh", usage: "[--models] [route]", options: &["--models"], takes: &["a route"], optional_operands: 1, run: super::add::refresh },
    Command {
        name: "reply",
        usage: "[-d] [--clarify] [--later] [--delegate style] [-C dir] [-e effort] [-m route] [-p picture] [-w subagent] [--accept-unknown-cost] thread question",
        options: &[
            "-d",
            "--clarify",
            "--later",
            "--delegate:",
            "-C:",
            "-e:",
            "-m:",
            "-p+",
            "-w+",
            "--accept-unknown-cost",
            "--accept-metered",
            "--after:",
            "--told+",
            "--typed",
            "--provider+",
        ],
        takes: &["a thread", "a question"],
        optional_operands: 0,
        run: super::ask::reply,
    },
    Command {
        name: "retry",
        usage: "[-d] [-C dir] [-e effort] [-m route] [--accept-unknown-cost] thread",
        options: &["-d", "-C:", "-e:", "-m:", "--accept-unknown-cost", "--accept-metered", "--after:", "--told+", "--provider+"],
        takes: &["a thread"],
        optional_operands: 0,
        run: super::ask::retry,
    },
    Command {
        name: "role",
        usage: "[-j] [-e] [-r role] [-s setting=value] [--accept-permissions] [--preview [--from role]] [role]",
        options: &["-e", "-j", "-r:", "-s+", "--accept-permissions", "--preview", "--from:"],
        takes: &["a role"],
        optional_operands: 1,
        run: super::roles::roles,
    },
    Command { name: "rm", usage: "thread", options: &[], takes: &["a thread"], optional_operands: 0, run: super::desk::rm },
    Command { name: "search", usage: "string", options: &[], takes: &["a string"], optional_operands: 0, run: super::desk::search },
    Command {
        name: "set",
        usage: "[-j] [--preview] [--after records] thread [setting=value...]",
        options: &["-j", "--preview", "--after:"],
        takes: &["a thread", "..."],
        optional_operands: 1,
        run: super::set::set,
    },
    Command { name: "shorten", usage: "thread", options: &[], takes: &["a thread"], optional_operands: 0, run: super::desk::shorten },
    Command {
        name: "show",
        usage: "[-fjl] thread [page]",
        options: &["-f", "-j", "-l", "--batch"],
        takes: &["a thread", "..."],
        optional_operands: 1,
        run: super::desk::show,
    },
    Command { name: "stats", usage: "[-j] [--delete-records]", options: &["-j", "--delete-records"], takes: &[], optional_operands: 0, run: super::stats::stats },
    Command { name: "stop", usage: "thread", options: &[], takes: &["a thread"], optional_operands: 0, run: super::desk::stop },
    Command {
        name: "tools",
        usage: "[-j] [list | show name | add [--approve] [--description text] [--schema json] [--timeout s] [--env var] name command [arg...] | approve name | revoke name | rm name]",
        options: &["-j", "--approve", "--description:", "--schema:", "--timeout:", "--env+"],
        takes: &["an action", "..."],
        optional_operands: 2,
        run: super::mcp::tools_command,
    },
    Command { name: "undo", usage: "[--change id] thread", options: &["--change:"], takes: &["a thread"], optional_operands: 0, run: super::desk::undo },
    Command {
        name: "unsend",
        usage: "thread",
        options: &["--note:"],
        takes: &["a thread"],
        optional_operands: 0,
        run: super::ask::unsend,
    },
];

/// The parsed options and operands of a command.
#[derive(Default)]
pub struct Arguments {
    flags: HashSet<String>,
    values: BTreeMap<String, Vec<String>>,
    pub operands: Vec<String>,
}

impl Arguments {
    pub fn has_flag(&self, option: &str) -> bool {
        self.flags.contains(option)
    }

    pub fn value(&self, option: &str) -> Option<&str> {
        self.values_of(option).first().map(String::as_str)
    }

    pub fn values_of(&self, option: &str) -> &[String] {
        self.values.get(option).map_or(&[], Vec::as_slice)
    }

    /// Parse arguments like getopt(3), except that options can follow operands. Arguments that
    /// begin with a dash are options, except for a single `-` and anything after `--`. This
    /// prevents a mistyped option from being sent to a model as part of a question.
    fn read(args: &[String], known: &[&str]) -> Result<Self, String> {
        let mut out = Self::default();
        let mut args = args.iter();
        while let Some(arg) = args.next() {
            if arg == "--" {
                out.operands.extend(args.by_ref().cloned());
            } else if arg.len() < 2 || !arg.starts_with('-') {
                out.operands.push(arg.clone());
            } else {
                // Either one long option, or a group of short ones, the last of which can have its
                // value attached.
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
                    out.flags.insert(name);
                    if rest.is_empty() {
                        break;
                    }
                }
            }
        }
        Ok(out)
    }
}

pub(super) fn usage() -> String {
    let all: String = COMMANDS
        .iter()
        .map(|c| format!("       {}\n", c.line()))
        .collect();
    format!("usage: skein [-hV] [--pets]\n{all}See skein(1).\n")
}

/// Check the operands against the synopsis of the command, then run it.
pub(super) fn command(c: &Command, args: &[String]) -> Result<i32, Fail> {
    let help = |error: String| Fail::from(error).hint(format!("skein {} -h", c.name));
    let arguments = Arguments::read(args, c.options).map_err(help)?;
    if arguments.has_flag("-h") || arguments.has_flag("--help") {
        return output::write_stdout(&format!("usage: {}\n", c.line()))
            .map(|()| 0)
            .map_err(Into::into);
    }
    let variadic = c.takes.last() == Some(&"...");
    let least = c.takes.len() - c.optional_operands;
    let too_many = !variadic && arguments.operands.len() > c.takes.len();
    if arguments.operands.len() < least || too_many {
        let takes = if arguments.operands.len() < least {
            &c.takes[..least]
        } else {
            c.takes
        };
        let takes = if takes.is_empty() {
            "nothing".to_string()
        } else {
            takes.join(" and ")
        };
        let quotes = if arguments.operands.len() > c.takes.len() && c.takes.contains(&"a question")
        {
            ", in quotes"
        } else {
            ""
        };
        return Err(help(format!("{} takes {takes}{quotes}", c.name)));
    }
    (c.run)(&arguments)
}

/// Suggest a command for a typing error or for a name used by other programs or the shell. A typed
/// word is corrected only when exactly one command is near it, so a suggestion is never a guess
/// between alternatives.
pub(super) fn suggested_command(word: &str) -> Option<&'static str> {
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
            let first = fits.next()?;
            return fits.next().is_none().then_some(first);
        }
    };
    Some(name)
}
