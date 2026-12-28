//! Runs the engine directly, for tests: one turn with one settings file, optionally killed or cancelled at a
//! given step. This program is not part of Skein and is never installed.
//!
//!   run --config FILE [--prompt TEXT] [--thread DIR | --no-store] [--op-id ID]
//!       [--crash-step STEP] [--cancel-at STEP]

use skein::engine::{execute, CancelBoundary, CrashStep, RunAction, RunOptions};
use skein::interrupt::install_signal_handlers;
use skein::run::RunConfig;
use std::path::{Path, PathBuf};

fn main() {
    if let Err(e) = run() {
        eprintln!("{e}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let value = |flag: &str| {
        args.iter()
            .position(|a| a == flag)
            .and_then(|i| args.get(i + 1))
            .map(String::as_str)
    };
    let prompt = value("--prompt");
    let go = prompt.map_or(RunAction::Resend, RunAction::Say);
    let cfg = RunConfig::load_from_path(Path::new(value("--config").ok_or("no --config")?))?;
    if cfg.tools_enabled() {
        install_signal_handlers();
    }
    let thread = value("--thread").map(Path::new);
    let home = std::env::var_os("HOME").map(PathBuf::from);
    let anchors = thread
        .map(|_| {
            home.map(|h| h.join(".local/state/skein/anchors"))
                .ok_or("HOME is not set")
        })
        .transpose()?;
    let op = value("--op-id").map_or_else(|| format!("op-{}", std::process::id()), str::to_string);
    let crash = CrashStep::parse(value("--crash-step").unwrap_or("none"))?;
    let cancel = CancelBoundary::parse(value("--cancel-at").unwrap_or("none"))?;
    let extras = RunOptions {
        anchors: anchors.as_deref(),
        ..RunOptions::default()
    };
    let outcome = execute(&cfg, &op, go, thread, crash, cancel, extras)?;
    println!(
        "{}",
        serde_json::to_string_pretty(&outcome).map_err(|e| e.to_string())?
    );
    Ok(())
}
