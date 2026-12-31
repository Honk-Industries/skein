//! The `skein` command line: argument parsing and dispatch.

pub mod add;
pub mod args;
pub mod ask;
pub mod cost;
pub mod desk;
pub mod error;
pub mod files;
pub mod mcp;
pub mod output;
pub mod paths;
pub mod prompt;
pub mod roles;
pub mod routes;
pub mod set;
pub mod setup;
pub mod stats;
pub mod threads;

use args::{command, suggested_command, Arguments, COMMANDS};
use error::Fail;

pub fn run(args: &[String]) -> i32 {
    let done = match args.first().map(String::as_str) {
        Some("--pets") if args.len() > 1 => {
            Err(Fail::from("--pets can't be combined with a command").hint("skein --pets"))
        }
        None | Some("--pets") if threads::is_interactive() => {
            let options: Vec<&str> = args.iter().map(String::as_str).collect();
            setup::begin(&Arguments::default())
                .and_then(|printed_setup| desk::app(&options, printed_setup))
        }
        None | Some("--pets") => {
            Err(Fail::from("the application needs a terminal").hint("skein -h"))
        }
        Some("-h" | "--help") => output::write_stdout(&args::usage())
            .map(|()| 0)
            .map_err(Into::into),
        Some("-V" | "--version") => {
            output::write_stdout(concat!("skein ", env!("CARGO_PKG_VERSION"), "\n"))
                .map(|()| 0)
                .map_err(Into::into)
        }
        // Used by Skein to start a subagent. The job is read from standard input.
        // Leads that were started before an upgrade still use the earlier name.
        Some("--subagent" | "--helper") => ask::run_subagent(),
        // Used by Skein to run a detached turn in a fresh process. The job is read from standard
        // input.
        Some("--worker") => ask::run_worker(),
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
    done.unwrap_or_else(|f| {
        f.report();
        f.code
    })
}
