//! Editor, diff, and search tool invocation helpers for `$VISUAL`, `$EDITOR`, and BBEdit tools.
//!
//! Shared between the CLI (role/config editing) and the terminal application (source lines, diffs,
//! and message drafts) so both handle GUI wait flags and BBEdit (`bbedit`, `bbdiff`, `bbfind`)
//! consistently.

use std::path::{Path, PathBuf};

/// Resolve the user's preferred editor in the same order as Git: `$VISUAL`, `$EDITOR`, or `vi`.
pub fn configured_editor() -> String {
    let from_env = |key: &str| std::env::var(key).ok().filter(|v| !v.trim().is_empty());
    from_env("VISUAL")
        .or_else(|| from_env("EDITOR"))
        .unwrap_or_else(|| "vi".into())
}

/// Basename of the editor executable from a shell command string, for example
/// `"/usr/local/bin/bbedit -w"` gives `"bbedit"`.
pub fn editor_program(editor: &str) -> &str {
    let first = editor.split_whitespace().next().unwrap_or("");
    let stripped = first.trim_matches(['"', '\'']);
    stripped.rsplit('/').next().unwrap_or(stripped)
}

/// Whether the configured editor is BBEdit (`bbedit`).
pub fn is_bbedit(editor: &str) -> bool {
    editor_program(editor) == "bbedit"
}

fn has_flag(editor: &str, short: &str, long: &str) -> bool {
    editor
        .split_whitespace()
        .skip(1)
        .any(|arg| arg == short || arg == long)
}

fn has_single_flag(editor: &str, flag: &str) -> bool {
    editor.split_whitespace().skip(1).any(|arg| arg == flag)
}

/// Arguments that open `file` at `line` in `editor`.
pub fn source_line_args(editor: &str, file: &str, line: usize) -> Vec<String> {
    let line = line.max(1);
    match editor_program(editor) {
        "bbedit" => vec![format!("+{line}"), file.into()],
        "code" | "cursor" | "codium" | "windsurf" => {
            vec!["-g".into(), format!("{file}:{line}")]
        }
        "hx" | "helix" | "zed" | "subl" => vec![format!("{file}:{line}")],
        _ => vec![format!("+{line}"), file.into()],
    }
}

/// Arguments that open `file` in `editor` and block until the user finishes editing, for drafts and
/// configuration files.
pub fn blocking_edit_args(editor: &str, file: &str) -> Vec<String> {
    let mut args = Vec::new();
    match editor_program(editor) {
        "bbedit" => {
            if !has_flag(editor, "-w", "--wait") {
                args.push("--wait".into());
            }
            if !has_single_flag(editor, "--resume") {
                args.push("--resume".into());
            }
        }
        "code" | "cursor" | "codium" | "windsurf" | "zed" | "subl" | "mate"
            if !has_flag(editor, "-w", "--wait") =>
        {
            args.push("--wait".into());
        }
        _ => {}
    }
    args.push(file.into());
    args
}

/// Locate an optional command strictly in trusted system or Homebrew directories, never in `./` or
/// a project directory, so that a file in the working directory cannot shadow a system program.
pub fn find_trusted_binary(name: &str) -> Option<PathBuf> {
    if name.is_empty() || name.contains('/') {
        return None;
    }
    const TRUSTED_DIRS: &[&str] = &[
        "/opt/homebrew/bin",
        "/usr/local/bin",
        "/Library/Developer/CommandLineTools/usr/bin",
        "/usr/bin",
        "/bin",
    ];
    for dir in TRUSTED_DIRS {
        let candidate = Path::new(dir).join(name);
        if is_executable_file(&candidate) {
            return Some(candidate);
        }
    }
    None
}

fn is_executable_file(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    match std::fs::metadata(path) {
        Ok(meta) => meta.is_file() && (meta.permissions().mode() & 0o111 != 0),
        Err(_) => false,
    }
}

/// Arguments that open a two-file diff in `bbdiff` and block until the user closes it.
pub fn bbdiff_args(left: &str, right: &str) -> Vec<String> {
    vec![
        "--wait".into(),
        "--resume".into(),
        left.into(),
        right.into(),
    ]
}

/// Command and arguments for a non-interactive text search, preferring `bbfind`, then `rg`, then
/// portable `grep`. Only the `rg` form limits the number and width of matching lines.
pub fn bounded_search_command(
    query: &str,
    dir: &str,
    prefer_bbfind: bool,
) -> (String, Vec<String>) {
    if prefer_bbfind && find_trusted_binary("bbfind").is_some() {
        return (
            "bbfind".into(),
            vec!["-S".into(), "--".into(), query.into(), dir.into()],
        );
    }
    if find_trusted_binary("rg").is_some() {
        return (
            "rg".into(),
            vec![
                "--no-heading".into(),
                "--line-number".into(),
                "--max-count".into(),
                "200".into(),
                "--max-columns".into(),
                "240".into(),
                "--".into(),
                query.into(),
                dir.into(),
            ],
        );
    }
    (
        "grep".into(),
        vec!["-rn".into(), "--".into(), query.into(), dir.into()],
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn source_line_args_match_each_editor_including_bbedit() {
        assert_eq!(source_line_args("vi", "/a b.rs", 7), vec!["+7", "/a b.rs"]);
        assert_eq!(
            source_line_args("/opt/bin/nvim -p", "/a b.rs", 7),
            vec!["+7", "/a b.rs"]
        );
        assert_eq!(
            source_line_args("code --wait", "/a b.rs", 7),
            vec!["-g", "/a b.rs:7"]
        );
        assert_eq!(source_line_args("hx", "/a b.rs", 7), vec!["/a b.rs:7"]);
        assert_eq!(
            source_line_args("bbedit", "/a b.rs", 7),
            vec!["+7", "/a b.rs"]
        );
        assert_eq!(
            source_line_args("/usr/local/bin/bbedit --resume", "/a b.rs", 7),
            vec!["+7", "/a b.rs"]
        );
    }

    #[test]
    fn blocking_edit_args_add_wait_without_duplicating_flags() {
        assert_eq!(
            blocking_edit_args("bbedit", "/tmp/draft.md"),
            vec!["--wait", "--resume", "/tmp/draft.md"]
        );
        assert_eq!(
            blocking_edit_args("bbedit -w --resume", "/tmp/draft.md"),
            vec!["/tmp/draft.md"]
        );
        assert_eq!(
            blocking_edit_args("code", "/tmp/draft.md"),
            vec!["--wait", "/tmp/draft.md"]
        );
        assert_eq!(
            blocking_edit_args("code --wait", "/tmp/draft.md"),
            vec!["/tmp/draft.md"]
        );
        assert_eq!(
            blocking_edit_args("nvim", "/tmp/draft.md"),
            vec!["/tmp/draft.md"]
        );
    }

    #[test]
    fn bbdiff_args_block_and_resume_terminal() {
        assert_eq!(
            bbdiff_args("/tmp/before", "/tmp/after"),
            vec!["--wait", "--resume", "/tmp/before", "/tmp/after"]
        );
    }
}
