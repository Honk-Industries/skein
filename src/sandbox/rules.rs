//! Rules for files that commands must not change or read.

use std::fs;
use std::path::Path;

/// Skein's directories within the home directory: settings, including keys, and threads.
pub(super) const SKEIN_FOLDERS: [&str; 2] = [".config/skein", ".local/state/skein"];

/// Names of files and directories that programs outside the sandbox execute or trust automatically.
/// Writing to them would allow a command to escape the sandbox. `.docker` and `.cargo` contain
/// secrets that would become readable if the directory were renamed. The rules also apply to the
/// temporary directory, because files could be created there and moved.
const PROTECTED_NAMES: [&str; 16] = [
    "head",
    ".cargo",
    ".husky",
    ".githooks",
    ".claude",
    ".codex",
    ".skein",
    ".agents",
    ".cursor",
    ".gemini",
    ".vscode",
    ".idea",
    ".zed",
    ".devcontainer",
    ".docker",
    ".mcp.json",
];

/// The sandbox rule for protected files. Generated from `PROTECTED_NAMES` so that the sandbox and
/// Skein's own checks cannot diverge.
///
/// The rule denies writes in three shapes: any `.git` directory, a path that ends in `head` or
/// `.cargo`, and a directory whose name appears in `PROTECTED_NAMES`. `.cargo` is matched only as a
/// name of its own, because a command must be able to build inside the directory while the
/// directory itself must not be renamed.
pub(super) fn protected_files_rule() -> String {
    let mut rules = String::from("(deny file-write*\n");
    rules.push_str(&format!("  (regex #\"\\.{}(/|$)\")\n", any_case(&["git"])));
    rules.push_str(&format!("  (regex #\"/{}$\")\n", any_case(&["head"])));
    rules.push_str(&format!("  (regex #\"/\\.{}$\")\n", any_case(&["cargo"])));
    rules.push_str(&format!(
        "  (regex #\"/{}$\")\n",
        any_case(&["AGENTS.md"])
    ));
    let mut directories = Vec::new();
    for name in PROTECTED_NAMES {
        let Some(directory) = name.strip_prefix('.') else {
            continue;
        };
        if directory != "cargo" {
            directories.push(directory);
        }
    }
    rules.push_str(&format!(
        "  (regex #\"/\\.{}(/|$)\"))",
        any_case(&directories)
    ));
    rules
}

/// Whether a file or directory with this name is protected. Uses the same names as
/// `protected_files_rule`.
pub(super) fn is_protected(name: &str) -> bool {
    let name = name.to_lowercase();
    if is_secret(&name) || name.ends_with(".git") || name == "agents.md" {
        return true;
    }
    PROTECTED_NAMES.contains(&name.as_str())
}

/// Files that conventionally contain secrets, in any directory, without the period at the
/// beginning. Every other file whose name begins with one of these names, followed by anything but
/// a letter, is also hidden, because it is probably a copy or a variant, such as `.env.local`,
/// `.env~` or `id_rsa_work`. These lists determine both the rules for the sandbox and `is_hidden`.
/// The manual and `docs/design/security.md` describe the rules and their gaps. Shared beginnings
/// are not repeated, because this makes the sandbox noticeably faster.
pub(super) const SECRET_FILES: [&str; 8] = [
    "env",
    "envrc",
    "netrc",
    "npmrc",
    "pypirc",
    "pgpass",
    "git-credentials",
    "credentials.json",
];
/// Private SSH keys are listed without `id_`. The public keys, which end in `.pub`, can be read.
const SECRET_KEYS: [&str; 4] = ["rsa", "dsa", "ecdsa", "ed25519"];
/// Directories and extensions that indicate secrets, without the period. Many harmless names begin
/// with these, such as `.aws-sam` or `api.key.ts`, so further names are hidden only if they are
/// marked as a copy (`COPY_MARKS`). `Keychains` is treated like these directories.
const SECRET_FOLDERS: [&str; 5] = ["ssh", "aws", "gnupg", "hermes", "kube"];
const SECRET_EXTENSIONS: [&str; 4] = ["pem", "key", "p12", "pfx"];
/// How people and programs mark a copy, after a separator: `server.key.bak`, `.ssh-old`,
/// `server.pem copy`. A digit, `~` and `#` count as well.
const COPY_MARKS: [&str; 15] = [
    "bak", "backup", "old", "orig", "original", "copy", "save", "saved", "prev", "previous", "tmp",
    "temp", "swp", "swo", "swn",
];

/// A regular expression that matches these texts in upper and lower case. The sandbox has no option
/// for this.
fn any_case(texts: &[&str]) -> String {
    let one = |text: &&str| -> String {
        text.chars()
            .map(|c| match c {
                c if c.is_ascii_alphabetic() => format!("[{c}{}]", c.to_ascii_uppercase()),
                '.' => "\\.".into(),
                c => c.into(),
            })
            .collect()
    };
    format!("({})", texts.iter().map(one).collect::<Vec<_>>().join("|"))
}

/// The end of a name that is complete or marked as a copy, as a regular expression. See `is_copy`.
fn copy_pattern() -> String {
    format!(
        "(([-._ ]?[~#]|[-._ ]({}|[0-9]))([^a-zA-Z/][^/]*)?)?",
        any_case(&COPY_MARKS)
    )
}

/// Whether the rest of a name, after a name that indicates a secret, is empty or marks a copy.
fn is_copy(rest: &str) -> bool {
    let marked = rest.strip_prefix(['-', '.', '_', ' ']);
    let after = marked.unwrap_or(rest).strip_prefix(['~', '#']).or_else(|| {
        let marked = marked?;
        let word = COPY_MARKS
            .iter()
            .filter_map(|mark| marked.strip_prefix(mark))
            .find(|rest| begins_no_word(rest));
        word.or_else(|| marked.strip_prefix(|c: char| c.is_ascii_digit()))
    });
    rest.is_empty() || after.is_some_and(begins_no_word)
}

/// Whether the text does not continue with a letter, which ends a name that indicates a secret. A
/// continuation would make the name a different one: `envoy` is not `.env`.
fn begins_no_word(rest: &str) -> bool {
    !rest.starts_with(|c: char| c.is_ascii_alphabetic())
}

/// Editors put these characters before the name of a temporary copy: `.id_rsa.swp`, `#.env#`.
const EDITOR_PREFIXES: [char; 2] = ['.', '#'];

/// Whether the name is that of a private SSH key, with any editor prefix.
fn is_secret_key(name: &str) -> bool {
    let name = name.to_lowercase();
    let key = name.trim_start_matches(EDITOR_PREFIXES).strip_prefix("id_");
    key.is_some_and(|key| {
        SECRET_KEYS
            .iter()
            .any(|k| key.strip_prefix(k).is_some_and(begins_no_word))
    })
}

/// Whether the name is that of the public half of an SSH key pair, which reveals nothing and can be
/// read.
fn is_public_key(name: &str) -> bool {
    is_secret_key(name) && name.to_lowercase().ends_with(".pub")
}

/// Whether a file or directory with this name is assumed to contain a secret. It also includes all
/// of `.docker`, of which the sandbox hides only `config.json`.
pub(super) fn is_secret(name: &str) -> bool {
    let name = name.to_lowercase();
    let begins_with = |names: &[&str], ends: fn(&str) -> bool, text: &str| {
        names
            .iter()
            .any(|name| text.strip_prefix(name).is_some_and(ends))
    };
    let bare = name.trim_start_matches(EDITOR_PREFIXES);
    let has_period = name[..name.len() - bare.len()].ends_with('.');
    let folder = name.strip_prefix('.');
    name == ".docker"
        || (has_period && begins_with(&SECRET_FILES, begins_no_word, bare))
        || folder.is_some_and(|folder| begins_with(&SECRET_FOLDERS, is_copy, folder))
        || begins_with(&["keychains"], is_copy, &name)
        || name
            .match_indices('.')
            .any(|(at, _)| begins_with(&SECRET_EXTENSIONS, is_copy, &name[at + 1..]))
        || (is_secret_key(&name) && !is_public_key(&name))
}

/// Whether Skein must not copy, store or name this file, because its name or that of a parent
/// directory indicates a secret. This includes every file that `secret_rules` hides from commands.
pub fn is_hidden(path: &Path) -> bool {
    let names: Vec<String> = path
        .iter()
        .map(|n| n.to_string_lossy().to_lowercase())
        .collect();
    let of_cargo = |pair: &[String]| {
        // The sandbox hides only the credential files in `.cargo`, so the rest of the directory
        // stays usable. Skein must not store them either.
        let is_credentials = |file: &str| pair[1].strip_prefix(file).is_some_and(is_copy);
        pair[0] == ".cargo"
            && ["credentials", "credentials.toml"]
                .into_iter()
                .any(is_credentials)
    };
    let folders = &names[..names.len().saturating_sub(1)];
    names.iter().any(|name| is_secret(name))
        || folders.iter().any(|name| is_secret_key(name))
        || names.windows(2).any(of_cargo)
}

/// Whether a directory contains a protected file, which a command can only have moved there, not
/// created.
pub(super) fn contains_protected(folder: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    let open = fs::read_dir(folder).or_else(|_| {
        // A command can remove the permission to list a directory.
        fs::set_permissions(folder, fs::Permissions::from_mode(0o700))?;
        fs::read_dir(folder)
    });
    let Ok(entries) = open else { return true };
    entries.flatten().any(|e| {
        is_protected(&e.file_name().to_string_lossy())
            || e.file_type().is_ok_and(|t| t.is_dir()) && contains_protected(&e.path())
    })
}

/// The names of branches in a Git repository, which are also file names:
/// `.git/refs/heads/fix/id_rsa-support`. If one were hidden, Git would report a wrong state.
/// Commands cannot write to `.git`, so they cannot move files there.
pub(super) fn git_refs() -> String {
    let (git, modules, refs) = (
        any_case(&["git"]),
        any_case(&["modules"]),
        any_case(&["refs", "logs"]),
    );
    format!(r##"(regex #"/\.{git}/({modules}/.*/)?{refs}/")"##)
}

/// Deny access to files with secrets. The exemption for public keys does not apply to directories,
/// because the content of one could otherwise be read after renaming it.
pub(super) fn secret_rules() -> String {
    let (files, keys, copy, refs) = (
        any_case(&SECRET_FILES),
        any_case(&SECRET_KEYS),
        copy_pattern(),
        git_refs(),
    );
    let (folders, extensions) = (any_case(&SECRET_FOLDERS), any_case(&SECRET_EXTENSIONS));
    let (id, public, keychains) = (
        any_case(&["id_"]),
        any_case(&["pub"]),
        any_case(&["keychains"]),
    );
    let others = any_case(&[
        "docker/config.json",
        "cargo/credentials",
        "cargo/credentials.toml",
    ]);
    format!(
        r##"(deny file-read* file-test-existence file-write*
  (subpath "/Library/Keychains")
  (require-all (require-any
    (regex #"/[.#]*\.{files}([^a-zA-Z/][^/]*)?(/|$)")
    (regex #"/[.#]*{id}{keys}([^a-zA-Z/][^/]*)?/")
    (require-all (regex #"/[.#]*{id}{keys}([^a-zA-Z/][^/]*)?$")
      (require-any (vnode-type DIRECTORY) (require-not (regex #"\.{public}$"))))
    (regex #"/(\.{folders}|{keychains}){copy}(/|$)")
    (regex #"\.{extensions}{copy}(/|$)")
    (regex #"/\.{others}{copy}(/|$)")) (require-not {refs})))"##
    )
}

/// Git configuration can contain an access token in a URL. If access were denied with a permission
/// error, every Git command would fail. With ENOENT, Git continues without the file. The temporary
/// directory is exempt.
pub(super) fn git_config_rule() -> String {
    let (git, modules, config) = (
        any_case(&["git"]),
        any_case(&["modules"]),
        any_case(&["config"]),
    );
    let (others, copy, refs) = (any_case(&["lock", "worktree"]), copy_pattern(), git_refs());
    format!(
        r##"(deny (with errno ENOENT) file-read* file-test-existence
  (require-all (regex #"/\.{git}/({modules}/.*/)?{config}(\.{others}|{copy})$") (require-not {refs})))"##
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    // DESIGN.md CMD-04
    #[test]
    fn protected_names_and_git_suffixes_are_recognized() {
        for name in PROTECTED_NAMES {
            assert!(is_protected(name), "protected name {name}");
            assert!(
                is_protected(&name.to_uppercase()),
                "protected name in another case {name}"
            );
        }
        for name in ["x.git", "X.GIT", ".git", "repo.git"] {
            assert!(is_protected(name), "Git suffix {name}");
        }
        for name in ["git", "head.txt", ".cargo2", ".vscode-old", "mcp.json"] {
            assert!(!is_protected(name), "ordinary name {name}");
        }
        for name in ["AGENTS.md", "agents.md", "Agents.MD"] {
            assert!(is_protected(name), "instruction file {name}");
        }
    }
}
