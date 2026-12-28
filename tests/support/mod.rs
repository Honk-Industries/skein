//! Helpers shared by integration tests. Nothing here talks to the network or spends money.

#![allow(dead_code)]

use skein::engine::{execute, CancelBoundary, CrashStep, RunAction, RunOptions, RunOutcome};
use skein::run::RunConfig;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

/// A unique temporary directory. The caller removes it when the test ends.
pub fn temp_dir(prefix: &str) -> PathBuf {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let sequence = NEXT.fetch_add(1, Ordering::SeqCst);
    let path =
        std::env::temp_dir().join(format!("skein-{prefix}-{}-{sequence}", std::process::id()));
    fs::create_dir_all(&path).unwrap();
    path.canonicalize().unwrap()
}

/// Run the engine like the program does, with anchors next to the thread. A test that restores a thread and
/// deletes that directory simulates a different computer.
pub fn execute_run(
    cfg: &RunConfig,
    op_id: &str,
    action: RunAction,
    thread: Option<&Path>,
    crash: CrashStep,
    cancel: CancelBoundary,
) -> Result<RunOutcome, String> {
    let anchors = thread.map(|thread| thread.with_extension("anchors"));
    let extras = RunOptions {
        anchors: anchors.as_deref(),
        ..RunOptions::default()
    };
    execute(cfg, op_id, action, thread, crash, cancel, extras)
}
