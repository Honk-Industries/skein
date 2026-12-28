//! The `skein` command: entry point. Argument parsing and dispatch are in `cli`.

mod cli;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    std::process::exit(cli::run(&args));
}
