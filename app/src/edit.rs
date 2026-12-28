//! Opens a file at a line, or the text being written, in the user's editor.

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;
use std::process::Command;

/// The editor, determined as in Git: `$VISUAL`, `$EDITOR` or vi. The value can contain options, so it is
/// interpreted by a shell.
fn name() -> String {
    let set = |v| std::env::var(v).ok().filter(|e| !e.trim().is_empty());
    set("VISUAL")
        .or_else(|| set("EDITOR"))
        .unwrap_or_else(|| "vi".into())
}

/// The arguments that open a file at a line in this editor.
fn at(editor: &str, file: &str, line: usize) -> Vec<String> {
    let program = editor
        .split_whitespace()
        .next()
        .unwrap_or("")
        .rsplit('/')
        .next()
        .unwrap_or("");
    match program {
        "code" | "cursor" | "codium" | "windsurf" => vec!["-g".into(), format!("{file}:{line}")],
        "hx" | "helix" | "zed" | "subl" => vec![format!("{file}:{line}")],
        _ => vec![format!("+{line}"), file.into()],
    }
}

fn run(editor: &str, args: &[String]) -> Result<(), String> {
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
            "Editor {editor:?} not found. Set EDITOR to the one you use."
        )),
        _ => Err(format!(
            "{editor} exited with an error, so nothing was changed."
        )),
    }
}

pub fn open(file: &Path, line: usize) -> Result<(), String> {
    let editor = name();
    let file = file.to_str().ok_or("The file name is not valid UTF-8.")?;
    run(&editor, &at(&editor, file, line))
}

/// Edit a text and return the result. The temporary file is accessible only to the user and is deleted
/// afterwards.
pub fn write(text: &str) -> Result<String, String> {
    let file = std::env::temp_dir().join(format!("skein-{}.md", std::process::id()));
    let _ = fs::remove_file(&file);
    let failed = |e: std::io::Error| format!("{}: {e}", file.display());
    let made = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&file);
    made.and_then(|mut f| f.write_all(text.as_bytes()))
        .map_err(failed)?;
    let done = run(&name(), &[file.to_string_lossy().into_owned()]);
    let new = fs::read(&file).map_err(failed);
    let _ = fs::remove_file(&file);
    done?;
    Ok(String::from_utf8_lossy(&new?)
        .replace("\r\n", "\n")
        .trim_end()
        .to_string())
}

#[cfg(test)]
mod tests {
    #[test]
    fn line_number_is_passed_in_each_editors_syntax() {
        for (editor, args) in [
            ("vi", vec!["+7", "/a b.rs"]),
            ("/opt/bin/nvim -p", vec!["+7", "/a b.rs"]),
            ("code --wait", vec!["-g", "/a b.rs:7"]),
            ("hx", vec!["/a b.rs:7"]),
        ] {
            assert_eq!(super::at(editor, "/a b.rs", 7), args, "{editor}");
        }
    }
}
