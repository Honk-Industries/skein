//! Opens a file at a line, a diff, or the text being written in the user's editor (`$VISUAL`,
//! `$EDITOR`, `bbedit`, `bbdiff`).
//!
//! Callers must invoke these functions inside `Term::suspend_for` so raw mode is disabled while the
//! editor owns the terminal. `SIGINT` and `SIGQUIT` are ignored while waiting for the child editor
//! process and restored immediately afterwards. On editor failure, draft edits are preserved rather
//! than silently deleted.

use skein_shared::editor::{
    bbdiff_args, blocking_edit_args, configured_editor, find_trusted_binary, is_bbedit,
    source_line_args,
};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

static DRAFT_SEQ: AtomicU64 = AtomicU64::new(0);

/// Run the editor through `/bin/sh`, so that a configured command such as `code --wait` works. The
/// paths are passed as positional parameters and not interpolated into the command, so a file name
/// cannot change which command runs.
fn run_shell_editor(editor: &str, args: &[String]) -> Result<(), String> {
    let mut child = Command::new("/bin/sh")
        .args(["-c", &format!("{editor} \"$@\""), "sh"])
        .args(args)
        .spawn()
        .map_err(|e| format!("Failed to start the editor {editor:?}: {e}"))?;
    // Ignore Ctrl-C while the editor is running, because it is intended for the editor.
    let (int, quit) = unsafe {
        (
            libc::signal(libc::SIGINT, libc::SIG_IGN),
            libc::signal(libc::SIGQUIT, libc::SIG_IGN),
        )
    };
    let done = child.wait();
    unsafe {
        libc::signal(libc::SIGINT, int);
        libc::signal(libc::SIGQUIT, quit);
    }
    match done.map(|s| s.code()) {
        Ok(Some(0)) => Ok(()),
        Ok(Some(127)) => Err(format!(
            "Editor {editor:?} not found. Set VISUAL or EDITOR to the one you use."
        )),
        _ => Err(format!(
            "{editor} exited with an error, so your previous draft was kept."
        )),
    }
}

/// Open `file` at `line` in the user's configured editor.
pub fn open(file: &Path, line: usize) -> Result<(), String> {
    let editor = configured_editor();
    let file = file.to_str().ok_or("The file name is not valid UTF-8.")?;
    run_shell_editor(&editor, &source_line_args(&editor, file, line))
}

/// Create a temporary file that only the user can read. The name contains the process ID and a
/// counter, so concurrent drafts cannot overwrite each other.
fn create_private_temp(prefix: &str, ext: &str, content: &str) -> Result<PathBuf, String> {
    let seq = DRAFT_SEQ.fetch_add(1, Ordering::Relaxed);
    let file = std::env::temp_dir().join(format!("{prefix}-{}-{seq}.{ext}", std::process::id()));
    // Remove a file left behind by an interrupted run with the same process ID, because
    // `create_new` fails if the name exists.
    let _ = fs::remove_file(&file);
    let failed = |e: std::io::Error| format!("{}: {e}", file.display());
    OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&file)
        .and_then(|mut f| f.write_all(content.as_bytes()))
        .map_err(failed)?;
    Ok(file)
}

/// Edit a draft in the user's editor and return the updated text.
///
/// The temporary file is created with mode `0o600`. If the editor exits with an error after the
/// user modified the temporary file, the recovery file is preserved on disk and its path is
/// reported in the error message so that no edits are lost. Otherwise the temporary file is removed
/// and the caller keeps the original draft intact.
pub fn write(text: &str) -> Result<String, String> {
    write_with_editor(&configured_editor(), text)
}

fn write_with_editor(editor: &str, text: &str) -> Result<String, String> {
    let file = create_private_temp("skein-draft", "md", text)?;
    let path_str = file.to_string_lossy().into_owned();
    let args = blocking_edit_args(editor, &path_str);
    let done = run_shell_editor(editor, &args);
    let read_result = fs::read(&file).map(|bytes| {
        String::from_utf8_lossy(&bytes)
            .replace("\r\n", "\n")
            .trim_end()
            .to_string()
    });
    match done {
        Ok(()) => match read_result {
            Ok(updated) => {
                let _ = fs::remove_file(&file);
                Ok(updated)
            }
            Err(read_err) => Err(format!(
                "Failed to read edited draft from {}: {read_err}. Your previous draft was kept.",
                file.display()
            )),
        },
        Err(error) => {
            let modified = read_result
                .as_deref()
                .ok()
                .is_some_and(|updated| updated != text.trim_end());
            if modified {
                Err(format!(
                    "{error} Edited draft was preserved at {}.",
                    file.display()
                ))
            } else {
                let _ = fs::remove_file(&file);
                Err(error)
            }
        }
    }
}

/// Open a unified diff patch in `bbedit` / `$VISUAL` / `$EDITOR`. The temporary file is removed
/// before this returns, so the editor cannot keep using it.
pub fn open_diff_patch(patch: &str) -> Result<(), String> {
    let editor = configured_editor();
    let file = create_private_temp("skein-diff", "diff", patch)?;
    let path_str = file.to_string_lossy().into_owned();
    let args = blocking_edit_args(&editor, &path_str);
    let result = run_shell_editor(&editor, &args);
    let _ = fs::remove_file(&file);
    result
}

/// Compare two files using `bbdiff` when BBEdit is configured and `bbdiff` is installed, falling
/// back to opening the second file in the configured editor.
pub fn open_two_file_diff(left: &Path, right: &Path) -> Result<(), String> {
    let editor = configured_editor();
    let left_s = left.to_str().ok_or("Left file path is not valid UTF-8.")?;
    let right_s = right
        .to_str()
        .ok_or("Right file path is not valid UTF-8.")?;
    if is_bbedit(&editor) {
        if let Some(bbdiff) = find_trusted_binary("bbdiff") {
            let bbdiff_str = bbdiff.to_string_lossy();
            return run_shell_editor(&bbdiff_str, &bbdiff_args(left_s, right_s));
        }
    }
    open(right, 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn line_number_is_passed_in_each_editors_syntax() {
        for (editor, args) in [
            ("vi", vec!["+7", "/a b.rs"]),
            ("/opt/bin/nvim -p", vec!["+7", "/a b.rs"]),
            ("code --wait", vec!["-g", "/a b.rs:7"]),
            ("hx", vec!["/a b.rs:7"]),
            ("bbedit", vec!["+7", "/a b.rs"]),
        ] {
            assert_eq!(source_line_args(editor, "/a b.rs", 7), args, "{editor}");
        }
    }

    // DESIGN.md WORK-03
    #[test]
    fn failed_editor_preserves_modified_draft_and_cleans_unmodified_temp() {
        // The editor exits non-zero without changing the file: the temporary file is removed and an
        // error is returned.
        let unchanged = write_with_editor("false", "original draft");
        assert!(unchanged.is_err());
        assert!(!unchanged.unwrap_err().contains("preserved at"));

        // The editor modifies the file and then exits non-zero: the modified draft is preserved on
        // disk.
        let modified = write_with_editor(
            "sh -c 'printf \"edited draft\" > \"$1\"; exit 1' _",
            "original draft",
        );
        let err = modified.unwrap_err();
        assert!(
            err.contains("preserved at "),
            "expected recovery path: {err}"
        );
        let path_part = err
            .split("preserved at ")
            .nth(1)
            .unwrap()
            .trim_end_matches('.');
        let recovered = fs::read_to_string(path_part).unwrap();
        assert_eq!(recovered, "edited draft");
        let _ = fs::remove_file(path_part);
    }
}
