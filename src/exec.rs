//! Shell commands that run inside a view.
//!
//! The view is the permission: a command can do anything the operating system allows. The sandbox allows it
//! to read the directories in the view and the system's programs, and to write to a temporary directory that
//! is deleted afterwards. It has no access to the network, to the rest of the home directory or to API keys.
//! If the view allows it, a command can also change files in a directory; `changes` records these changes.
//!
//! Known limitations, all on macOS:
//! - Commands can list the user's other processes, but can't read their arguments or environment.
//! - Commands have no connection to launchd or to system services (`spawn::run_group`). Only `$USER` contains
//!   the user's name: `whoami` and `ls -l` print the numeric ID, and programs that need more, such as
//!   `ssh-keygen`, fail.
//! - If Skein is killed with SIGKILL, a process continues to run if it left the process group of its command
//!   or killed the watchdog process first. It remains sandboxed. The CPU time limit applies to each process, so
//!   a process that starts others can exceed it in total.
//! - If Skein is killed with SIGKILL, the command is terminated too, but its temporary directory remains
//!   until macOS cleans it up.
//! - Files that contain secrets are recognized only by name (`secret_rules`). A key in any other file can be read,
//!   and so can one that was committed, through Git.
//! - The computer name, user name, main volume and installed software are visible.
//! - Programs that require `/tmp` fail. This includes Apple's `diff` when it compares a pipe.

#![cfg_attr(not(target_os = "macos"), allow(dead_code))]

use crate::config::ViewConfig;
use crate::journal::Used;
#[cfg(target_os = "macos")]
use crate::spawn::Mark;
use serde_json::{json, Value};
use std::collections::VecDeque;
use std::ffi::OsStr;
use std::fs;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Whether commands can be sandboxed on this system. If not, no commands are run.
pub const SANDBOX_AVAILABLE: bool = cfg!(target_os = "macos");
const UNSUPPORTED: &str =
    "commands require macOS, because sandboxing is not implemented on this system. Only roles whose view is null can \
                        be used";

/// A view whose directories have been validated.
#[derive(Debug, Clone)]
pub struct View {
    folders: Vec<String>,
    /// The directories in which commands can change files.
    writes: Vec<String>,
    /// Skein's own directories, which commands can never access.
    own: Vec<String>,
    /// Credential files. Any path that starts with one of these is inaccessible.
    keys: Vec<String>,
    timeout: Duration,
    max_output: usize,
    /// The lead already holds the lock on the directories, so this subagent doesn't acquire it.
    held: bool,
    /// The view contains only downloaded pages, and none of the user's files.
    pages: bool,
}

/// How a command ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum End {
    Exited(i32),
    Signalled(i32),
    TimedOut,
    Cancelled,
}

#[derive(Debug)]
pub struct Finished {
    pub end: End,
    pub output: Output,
    /// Why a process started by the command may still be running, if so.
    pub left: Option<String>,
    pub used: Option<Used>,
    /// The temporary directory, if it was kept because it contains a protected file or directory, or because
    /// its contents could not be checked.
    pub kept: Option<String>,
}

/// The beginning and end of a command's output. To see the omitted part, a read-only command can be run
/// again.
#[derive(Debug, Default)]
pub struct Output {
    head: Vec<u8>,
    tail: VecDeque<u8>,
    total: u64,
}

impl Output {
    pub(crate) fn push(&mut self, bytes: &[u8], max: usize) {
        self.total += bytes.len() as u64;
        let (first, rest) =
            bytes.split_at(bytes.len().min((max / 2).saturating_sub(self.head.len())));
        self.head.extend_from_slice(first);
        self.tail
            .extend(&rest[rest.len().saturating_sub(max - max / 2)..]);
        self.tail
            .drain(..self.tail.len().saturating_sub(max - max / 2));
    }

    pub fn omitted(&self) -> u64 {
        self.total - (self.head.len() + self.tail.len()) as u64
    }

    pub fn text(&self) -> String {
        let mut all = self.head.clone();
        if self.omitted() > 0 {
            all.extend(format!("\n[{} bytes omitted]\n", self.omitted()).bytes());
        }
        all.extend(&self.tail);
        String::from_utf8_lossy(&all).into_owned()
    }
}

/// Skein's own directories, which commands can never access.
fn own_places(homes: &[PathBuf]) -> Result<Vec<String>, String> {
    let all = homes.iter().flat_map(|h| SKEIN_FOLDERS.map(|o| h.join(o)));
    all.map(|o| plain_path(&o.canonicalize().unwrap_or(o)))
        .collect()
}

/// Why this directory can't be part of any view, regardless of the role.
fn exclusion_reason(real: &Path, homes: &[PathBuf], own: &[String]) -> Option<&'static str> {
    if homes.iter().any(|h| h.starts_with(real)) {
        return Some("would expose the entire home directory");
    }
    own.iter()
        .any(|o| real.starts_with(o))
        .then_some("contains Skein's keys and threads")
}

pub fn is_excluded(folder: &Path) -> bool {
    let homes = homes(std::env::var_os("HOME").as_deref()).unwrap_or_default();
    let own = own_places(&homes).unwrap_or_default();
    folder
        .canonicalize()
        .is_ok_and(|real| exclusion_reason(&real, &homes, &own).is_some())
}

impl View {
    pub fn open(cfg: &ViewConfig, credential_file: Option<&str>) -> Result<Self, String> {
        if !SANDBOX_AVAILABLE {
            return Err(UNSUPPORTED.to_string());
        }
        let homes = homes(std::env::var_os("HOME").as_deref())?;
        let own = own_places(&homes)?;
        let mut folders = Vec::new();
        for folder in &cfg.read {
            let real = real_path("view directory", folder)?;
            if !real.is_dir() {
                return Err(format!("view directory {folder:?} is not a directory"));
            }
            if cfg.resolved && plain_path(&real)? != *folder {
                return Err(format!(
                    "view directory {folder:?} was redirected to {} in the meantime; nothing was run",
                    real.display()
                ));
            }
            if let Some(why) = exclusion_reason(&real, &homes, &own) {
                return Err(format!("view directory {folder:?} {why}"));
            }
            folders.push(plain_path(&real)?);
        }
        let mut keys = Vec::new();
        if let Some(file) = credential_file {
            keys.push(plain_path(&real_path("credential_file", file)?)?);
        }
        // Credential files of unused routes may be missing.
        for file in cfg.keys.iter().filter(|f| Path::new(f).exists()) {
            keys.push(plain_path(&real_path("credential_file", file)?)?);
        }
        let mut writes = Vec::new();
        for folder in &cfg.write {
            let real = real_path("view directory", folder)?;
            if !real.is_dir() || !folders.iter().any(|f| real.starts_with(f)) {
                return Err(format!(
                    "view.write: {folder:?} is not inside a directory listed in view.read"
                ));
            }
            if cfg.resolved && plain_path(&real)? != *folder {
                return Err(format!(
                    "view directory {folder:?} was redirected in the meantime; nothing was run"
                ));
            }
            // If a parent directory of a protected path were writable, a command could rename it and access
            // the path under its new name.
            if let Some(p) = own
                .iter()
                .chain(&keys)
                .find(|p| Path::new(p).starts_with(&real))
            {
                return Err(format!(
                    "view.write: {folder:?} contains {p}, which commands must not access"
                ));
            }
            writes.push(plain_path(&real)?);
        }
        Ok(Self {
            folders,
            writes,
            own,
            keys,
            timeout: Duration::from_secs(cfg.timeout_seconds),
            max_output: cfg.max_output_bytes,
            held: cfg.held,
            pages: cfg.pages,
        })
    }

    pub fn lead_holds_lock(&self) -> bool {
        self.held
    }

    /// The directories in which commands can change files.
    pub fn writes(&self) -> &[String] {
        &self.writes
    }

    /// The tool definition. `requests` is the limit for one turn. Models that aren't told about it tend to
    /// use all requests for reading.
    pub fn tool_schema(&self, requests: u32) -> Value {
        self.schema(
            requests,
            &format!(
                "in {}. Readable folders: {}. {}",
                self.folders[0],
                self.folders.join(", "),
                self.describe_permissions()
            ),
        )
    }

    /// The tool definition for web subagents. It omits the path of the page directory, which changes every time
    /// and is irrelevant to the model.
    pub fn pages_schema(&self, requests: u32, what: &str) -> Value {
        let there = format!(
            "in the folder of {what}. Beside them there is nothing to read, nothing \
             can be changed, commands have no network, and there are no programs but {}",
            PAGE_PROGRAMS.join(", ")
        );
        self.schema(requests, &there)
    }

    fn describe_permissions(&self) -> String {
        match self.writes.as_slice() {
            // Otherwise the model only answers that it can't change files, without mentioning that another
            // role can.
            [] => "Nothing there can be changed and there is no network. If the user asks for a change, say what it \
                   would be, and that they can go on in a role that may make it: /role lists them"
                .to_string(),
            some => format!(
                "Files in {} can be changed, for example with git apply, perl -pi or a here-document. Each change is \
                 kept and shown to the user, who can undo it. Nothing else can be changed, and neither can .git or \
                 the settings of editors and agents. There is no network",
                some.join(", ")
            ),
        }
    }

    fn schema(&self, requests: u32, place: &str) -> Value {
        json!({
            "type": "function",
            "function": {
                "name": "exec",
                "description": format!(
                    "Run a shell command (sh, with [[ ]] and <( )) {place}. $TMPDIR is writable and deleted afterwards. \
                     If the output is longer than {} bytes, its middle is omitted, and omitted_bytes gives the \
                     number of omitted bytes. You have not seen that part: read it in smaller pieces before you make \
                     any statement about its content. One turn has {requests} requests, and the last one is reserved \
                     for your answer: put commands that do not depend on each other into one reply. A message from \
                     Skein tells you when to answer.",
                    self.max_output
                ),
                "parameters": {
                    "type": "object",
                    "additionalProperties": false,
                    "required": ["command"],
                    "properties": {"command": {"type": "string"}}
                }
            }
        })
    }

    /// Directory names are passed as parameters and never inserted into the text of the profile. Cloning a
    /// directory would include protected files, because the sandbox checks only the directory itself, so it
    /// is denied. Cloning a single file is checked like reading it and is allowed, because many programs copy
    /// files this way.
    fn profile(&self) -> String {
        let params =
            |f: &dyn Fn(usize) -> String| -> String { (0..self.folders.len()).map(f).collect() };
        let folders = params(&|i| format!(" (subpath (param \"FOLDER{i}\"))"));
        let parents = params(&|i| format!(" (path-ancestors (param \"FOLDER{i}\"))"));
        let changes = match self.writes.len() {
            0 => String::new(),
            n => {
                let all: String = (0..n)
                    .map(|i| format!(" (subpath (param \"WRITE{i}\"))"))
                    .collect();
                // The directory itself can't be moved or deleted, which also protects the paths denied inside
                // it.
                let itself = all.replace("(subpath ", "(literal ");
                format!(
                    "(allow file-write*{all})\n(deny file-write-unlink{itself})\n{PROTECTED_FILES}"
                )
            }
        };
        let own: String = (0..self.own.len())
            .map(|i| format!(" (subpath (param \"OWN{i}\"))"))
            .collect();
        let (git_config, secrets) = (git_config_rule(), secret_rules());
        let keys: String = (0..self.keys.len())
            .map(|i| format!(" (prefix (param \"KEY{i}\"))"))
            .collect();
        format!(
            r#"{BASE}
(allow file-read-metadata file-test-existence{parents} (path-ancestors (param "TMP")))
(allow file-read* file-test-existence{folders})
{git_config}
(allow file-read* file-test-existence file-write* (subpath (param "TMP")))
{changes}
(allow mach-lookup (global-name (param "MARK")))
(deny file-write-flags file-write-setugid)
(deny file-clone (vnode-type DIRECTORY))
{secrets}
(deny file-read* file-test-existence file-write*{own}{keys})
{}
"#,
            if self.pages {
                for_pages()
            } else {
                String::new()
            }
        )
    }
}

/// The home directories that no view can include: the one in the user database and the one in `HOME`. `HOME`
/// can be set by anyone, so it must not replace the first.
pub fn homes(named: Option<&OsStr>) -> Result<[PathBuf; 2], String> {
    let own = passwd()?.1;
    let named = named
        .filter(|h| !h.is_empty())
        .map_or_else(|| own.clone(), PathBuf::from);
    let real = |what: &str, home: PathBuf| {
        let has_parent_component = home
            .components()
            .any(|c| c == std::path::Component::ParentDir);
        if !home.is_absolute() || has_parent_component || plain_path(&home).is_err() {
            return Err(format!("{what} is not a valid path: {home:?}"));
        }
        Ok(home.canonicalize().unwrap_or(home))
    };
    Ok([
        real("the home directory in the user database", own)?,
        real("HOME", named)?,
    ])
}

/// The name and the home directory of the user, from the user database.
fn passwd() -> Result<(String, PathBuf), String> {
    let mut buf = vec![0u8; 16_384];
    loop {
        let mut pwd: libc::passwd = unsafe { std::mem::zeroed() };
        let mut found: *mut libc::passwd = std::ptr::null_mut();
        let rc = unsafe {
            libc::getpwuid_r(
                libc::getuid(),
                &mut pwd,
                buf.as_mut_ptr().cast(),
                buf.len(),
                &mut found,
            )
        };
        match rc {
            0 if !found.is_null() && !pwd.pw_dir.is_null() && !pwd.pw_name.is_null() => {
                let text = |p| unsafe { std::ffi::CStr::from_ptr(p) };
                let name = text(pwd.pw_name).to_string_lossy().into_owned();
                return Ok((
                    name,
                    PathBuf::from(OsStr::from_bytes(text(pwd.pw_dir).to_bytes())),
                ));
            }
            0 => return Err("the user database has no home directory for this user".to_string()),
            libc::EINTR => {}
            libc::ERANGE if buf.len() < 1_048_576 => buf.resize(buf.len() * 2, 0),
            _ => {
                return Err(format!(
                    "home directory in the user database: {}",
                    std::io::Error::from_raw_os_error(rc)
                ))
            }
        }
    }
}

/// The path as the kernel checks it. `/System/Volumes/Data` is an alias for every user directory that isn't
/// removed by canonicalization and wouldn't match the sandbox rules.
fn real_path(what: &str, path: &str) -> Result<PathBuf, String> {
    let real = fs::canonicalize(path).map_err(|e| format!("{what} {path:?}: {e}"))?;
    if real.starts_with("/System/Volumes") {
        return Err(format!("{what} {path:?}: use its canonical path"));
    }
    Ok(real)
}

pub(crate) fn plain_path(path: &Path) -> Result<String, String> {
    match path.to_str() {
        Some(p) if !p.bytes().any(|b| b.is_ascii_control()) => Ok(p.to_string()),
        _ => Err(format!("path {path:?} is not valid UTF-8")),
    }
}

/// Deny everything, then allow what programs need. Apple's `system.sb` is not imported, because it allows
/// access to services such as preferences, and a later general `deny` doesn't override an earlier specific
/// `allow`.
///
/// Two rules together prevent commands from reading the arguments and environment of processes outside their
/// sandbox, including Skein's own: macOS returns them if either operation is allowed.
const BASE: &str = r#"(version 1)
(deny default)
(deny file-test-existence)
(import "dyld-support.sb")
(allow syscall*)
(deny syscall-unix (syscall-number SYS_getfsstat SYS_getfsstat64))
(allow sysctl-read)
(deny sysctl-read (sysctl-name-prefix "kern.procargs"))
(deny process-info-pidinfo (target others))
(allow process-fork process-exec file-map-executable)
(allow signal (target same-sandbox))
(allow file-read* file-test-existence file-write-data
  (literal "/dev/null") (literal "/dev/zero") (subpath "/dev/fd")
  (literal "/dev/stdin") (literal "/dev/stdout") (literal "/dev/stderr"))
(allow file-read* file-test-existence
  (literal "/") (literal "/dev/random") (literal "/dev/urandom")
  (subpath "/bin") (subpath "/sbin") (subpath "/usr") (subpath "/System") (subpath "/Library/Apple")
  (subpath "/Library/Developer") (subpath "/Applications/Xcode.app")
  (subpath "/opt/homebrew/bin") (subpath "/opt/homebrew/sbin") (subpath "/opt/homebrew/opt")
  (subpath "/opt/homebrew/lib") (subpath "/opt/homebrew/libexec") (subpath "/opt/homebrew/share")
  (subpath "/opt/homebrew/include") (subpath "/opt/homebrew/Cellar")
  (subpath "/etc") (subpath "/private/etc") (subpath "/private/var/select") (subpath "/private/var/db/timezone")
  (literal "/private/var/db/xcode_select_link") (subpath "/private/var/db/dyld"))
(deny file-read* file-test-existence (subpath "/System/Volumes/Data"))
(allow file-read-metadata file-test-existence
  (literal "/tmp") (literal "/var") (literal "/dev") (literal "/opt")
  (literal "/opt/homebrew") (literal "/Applications") (literal "/Library") (literal "/private/var/db"))
"#;

/// The programs that commands of a web subagent can run. Interpreters are excluded because they could
/// make arbitrary system calls.
const PAGE_PROGRAMS: [&str; 20] = [
    "awk", "cat", "comm", "cut", "diff", "echo", "egrep", "fgrep", "grep", "head", "jq", "ls",
    "nl", "paste", "sed", "sort", "tail", "tr", "uniq", "wc",
];

/// The sandbox profile for web subagents, whose behavior may be influenced by an untrusted page. They can't
/// determine the user's name, the computer's name or the installed software.
fn for_pages() -> String {
    let mine = ["/bin/sh", "/bin/bash", "/bin/zsh"]
        .map(String::from)
        .into_iter();
    let all = mine.chain(
        PAGE_PROGRAMS
            .iter()
            .flat_map(|r| [format!("/bin/{r}"), format!("/usr/bin/{r}")]),
    );
    let all: String = all.map(|p| format!(" (literal \"{p}\")")).collect();
    format!(
        r#"(deny process-exec)
(allow process-exec{all})
(deny sysctl-read)
(allow sysctl-read (sysctl-name-prefix "hw.") (sysctl-name "kern.argmax"))
(deny process-info*)
(allow process-info* (target self))
(deny file-read-data (subpath "/private/etc") (subpath "/opt") (subpath "/usr/local") (subpath "/Applications")
  (subpath "/Library"))"#
    )
}

/// Skein's directories within the home directory: settings, including keys, and threads.
const SKEIN_FOLDERS: [&str; 2] = [".config/skein", ".local/state/skein"];

/// Files that programs outside the sandbox execute or trust automatically: Git, hooks, editors and agents.
/// Writing to them would allow a command to escape the sandbox. Any directory that contains `HEAD` can be a
/// repository. `.docker` and `.cargo` contain secrets that would become readable if the directory were
/// renamed. The rules also apply to the temporary directory, because files could be created there and moved.
const PROTECTED_FILES: &str = r#"(deny file-write*
  (regex #"\.[gG][iI][tT](/|$)")
  (regex #"/[hH][eE][aA][dD]$")
  (regex #"/\.[cC][aA][rR][gG][oO]$")
  (regex #"/\.([hH][uU][sS][kK][yY]|[gG][iI][tT][hH][oO][oO][kK][sS]|[cC][lL][aA][uU][dD][eE]|[cC][oO][dD][eE][xX]|[sS][kK][eE][iI][nN]|[aA][gG][eE][nN][tT][sS]|[cC][uU][rR][sS][oO][rR]|[gG][eE][mM][iI][nN][iI]|[vV][sS][cC][oO][dD][eE]|[iI][dD][eE][aA]|[zZ][eE][dD]|[dD][eE][vV][cC][oO][nN][tT][aA][iI][nN][eE][rR]|[dD][oO][cC][kK][eE][rR]|[mM][cC][pP]\.[jJ][sS][oO][nN])(/|$)"))"#;

/// Whether a file or directory with this name is protected. Must include every name in `PROTECTED_FILES` and
/// `secret_rules`, which are the rules for the sandbox.
fn is_protected(name: &str) -> bool {
    const NAMES: [&str; 16] = [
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
    let name = name.to_lowercase();
    is_secret(&name) || name.ends_with(".git") || NAMES.contains(&name.as_str())
}

/// Files that conventionally contain secrets, in any directory, without the period at the beginning. Every other
/// file whose name begins with one of these names, followed by anything but a letter, is also hidden, because it
/// is probably a copy or a variant, such as `.env.local`, `.env~` or `id_rsa_work`. These lists determine both
/// the rules for the sandbox and `is_hidden`. They are described in the README. Shared beginnings are not
/// repeated, because this makes the sandbox noticeably faster.
const SECRET_FILES: [&str; 8] = [
    "env",
    "envrc",
    "netrc",
    "npmrc",
    "pypirc",
    "pgpass",
    "git-credentials",
    "credentials.json",
];
/// The same for private SSH keys, without `id_`. The public keys, which end in `.pub`, can be read.
const SECRET_KEYS: [&str; 4] = ["rsa", "dsa", "ecdsa", "ed25519"];
/// Directories and extensions that indicate secrets, without the period. Many harmless names begin with these,
/// such as `.aws-sam` or `api.key.ts`, so further names are hidden only if they are marked as a copy
/// (`COPY_MARKS`). `Keychains` is treated like these directories.
const SECRET_FOLDERS: [&str; 5] = ["ssh", "aws", "gnupg", "hermes", "kube"];
const SECRET_EXTENSIONS: [&str; 4] = ["pem", "key", "p12", "pfx"];
/// How people and programs mark a copy, after a separator: `server.key.bak`, `.ssh-old`, `server.pem copy`.
/// A digit, `~` and `#` count as well.
const COPY_MARKS: [&str; 15] = [
    "bak", "backup", "old", "orig", "original", "copy", "save", "saved", "prev", "previous", "tmp",
    "temp", "swp", "swo", "swn",
];

/// A regular expression that matches these texts in upper and lower case. The sandbox has no option for this.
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

fn begins_no_word(rest: &str) -> bool {
    !rest.starts_with(|c: char| c.is_ascii_alphabetic())
}

/// Editors put these characters before the name of a temporary copy: `.id_rsa.swp`, `#.env#`.
const EDITOR_PREFIXES: [char; 2] = ['.', '#'];

fn is_secret_key(name: &str) -> bool {
    let name = name.to_lowercase();
    let key = name.trim_start_matches(EDITOR_PREFIXES).strip_prefix("id_");
    key.is_some_and(|key| {
        SECRET_KEYS
            .iter()
            .any(|k| key.strip_prefix(k).is_some_and(begins_no_word))
    })
}

fn is_public_key(name: &str) -> bool {
    is_secret_key(name) && name.to_lowercase().ends_with(".pub")
}

/// Whether a file or directory with this name is assumed to contain a secret. It also includes all of
/// `.docker`, of which the sandbox hides only `config.json`.
fn is_secret(name: &str) -> bool {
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

/// Whether Skein must not copy, store or name this file, because its name or that of a parent directory
/// indicates a secret. This includes every file that `secret_rules` hides from commands.
pub fn is_hidden(path: &Path) -> bool {
    let names: Vec<String> = path
        .iter()
        .map(|n| n.to_string_lossy().to_lowercase())
        .collect();
    let of_cargo = |pair: &[String]| {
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

/// Whether a directory contains a protected file, which a command can only have moved there, not created.
fn contains_protected(folder: &Path) -> bool {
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

/// The names of branches in a Git repository, which are also file names: `.git/refs/heads/fix/id_rsa-support`. If
/// one were hidden, Git would report a wrong state. Commands can't write to `.git`, and so can't move files there.
fn git_refs() -> String {
    let (git, modules, refs) = (
        any_case(&["git"]),
        any_case(&["modules"]),
        any_case(&["refs", "logs"]),
    );
    format!(r##"(regex #"/\.{git}/({modules}/.*/)?{refs}/")"##)
}

/// Deny access to files with secrets. The exemption for public keys doesn't apply to directories, or the content
/// of one could be read after renaming it.
fn secret_rules() -> String {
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

/// Git configuration can contain an access token in a URL. If access were denied with a permission error,
/// every Git command would fail. With ENOENT, Git continues without the file. The temporary directory is
/// exempt.
fn git_config_rule() -> String {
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

/// A temporary directory for a single command, or for Claude Code.
pub(crate) struct PrivateFolder(pub(crate) PathBuf);

impl PrivateFolder {
    pub(crate) fn new() -> Result<Self, String> {
        use std::os::unix::fs::DirBuilderExt;
        let base = fs::canonicalize(std::env::temp_dir())
            .map_err(|e| format!("temporary directory: {e}"))?;
        let path = base.join(format!("skein-{}", crate::durability::random_hex()?));
        fs::DirBuilder::new()
            .mode(0o700)
            .create(&path)
            .map_err(|e| format!("create temporary directory: {e}"))?;
        Ok(Self(path))
    }
}

impl Drop for PrivateFolder {
    fn drop(&mut self) {
        // A command can remove the permission to delete files.
        if fs::remove_dir_all(&self.0).is_err() {
            unlock(&self.0);
            let _ = fs::remove_dir_all(&self.0);
        }
    }
}

/// Restore write permission on this directory and all its subdirectories. Never follows symlinks.
fn unlock(folder: &Path) {
    use std::os::unix::fs::PermissionsExt;
    let _ = fs::set_permissions(folder, fs::Permissions::from_mode(0o700));
    for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
        if entry.file_type().is_ok_and(|t| t.is_dir()) {
            unlock(&entry.path());
        }
    }
}

/// The wrapper that starts each command, already sandboxed. Its standard input is a pipe that Skein keeps
/// open. If Skein dies, a watchdog process detects that the pipe was closed and kills the process group.
/// Signals are ignored in the watchdog, so that a command that signals its own group, for example with `kill
/// 0`, doesn't terminate it.
///
/// The wrapper then limits CPU time and file size and executes the command. CPU time is summed over all
/// threads, so the limit is what all cores together can provide in the time allowed. Only a process that
/// outlives its command can reach it.
///
/// The command itself doesn't run in `/bin/sh`, because Apple's version writes here-documents outside
/// `$TMPDIR`. With `sh`, `-f` would disable globbing instead of skipping startup files.
///
/// The `trap` prevents zsh from replacing itself with the last program of the command. macOS would then
/// discard the resource usage of the processes zsh had waited for, and `make && ls` would appear to have used
/// nothing.
#[cfg(target_os = "macos")]
const START: &str = "s='HUP INT QUIT ABRT PIPE ALRM TERM XCPU VTALRM PROF USR1 USR2'; trap '' $s; \
                     { read -r _; kill -9 0; } <&0 >&- 2>&- & trap - $s; ulimit -c 0 -f 131072 -t \"$1\" && exec /bin/zsh --emulate sh -o no_rcs -c \"trap : EXIT; $2\" </dev/null";

pub const PATH: &str =
    "/opt/homebrew/bin:/Library/Developer/CommandLineTools/usr/bin:/usr/bin:/bin:/usr/sbin:/sbin";
/// Where Apple's compiler and `make` look for tools. They would otherwise query a service that is not
/// accessible.
#[cfg(target_os = "macos")]
const SDK: &str = "/Library/Developer/CommandLineTools/SDKs/MacOSX.sdk";

#[cfg(target_os = "macos")]
impl View {
    /// The directories in the user's `PATH` that are inside the view, each followed by `:`.
    fn programs(&self) -> String {
        let path = std::env::var_os("PATH").unwrap_or_default();
        let real = std::env::split_paths(&path)
            .filter(|p| p.is_absolute())
            .filter_map(|p| plain_path(&p.canonicalize().ok()?).ok());
        real.filter(|p| {
            !p.contains(':') && self.folders.iter().any(|f| Path::new(p).starts_with(f))
        })
        .map(|p| p + ":")
        .collect()
    }

    /// Run one command until it exits, reaches its timeout or is cancelled with Ctrl-C. On return, all
    /// processes it started have been terminated, unless `left` explains why not.
    pub fn run(
        &self,
        command: &str,
        limit: Duration,
        cancelled: fn() -> bool,
    ) -> Result<Finished, String> {
        let tmp = PrivateFolder::new()?;
        let tmp_path = plain_path(&tmp.0)?;
        let limit = limit.min(self.timeout);
        let mut argv = vec![
            "/usr/bin/sandbox-exec".to_string(),
            "-p".into(),
            self.profile(),
        ];
        let mut define =
            |name: String, value: &str| argv.extend(["-D".into(), format!("{name}={value}")]);
        for (i, folder) in self.folders.iter().enumerate() {
            define(format!("FOLDER{i}"), folder);
        }
        for (i, folder) in self.writes.iter().enumerate() {
            define(format!("WRITE{i}"), folder);
        }
        for (i, folder) in self.own.iter().enumerate() {
            define(format!("OWN{i}"), folder);
        }
        define("TMP".into(), &tmp_path);
        let mark = Mark::new()?;
        define(
            "MARK".into(),
            mark.name.to_str().map_err(|e| e.to_string())?,
        );
        for (i, file) in self.keys.iter().enumerate() {
            define(format!("KEY{i}"), file);
        }
        argv.extend(["--", "/bin/sh", "-c", START, "sh"].map(String::from));
        let cores = std::thread::available_parallelism().map_or(1, |n| n.get() as u64);
        argv.extend([
            (limit.as_secs().max(1) * cores).to_string(),
            command.to_string(),
        ]);
        let mut env = vec![
            if self.pages {
                "PATH=/usr/bin:/bin".into()
            } else {
                format!("PATH={}{PATH}", self.programs())
            },
            format!("HOME={tmp_path}"),
            format!("TMPDIR={tmp_path}"),
            format!("TMPPREFIX={tmp_path}/zsh"),
            "LC_ALL=en_US.UTF-8".into(),
            "TERM=dumb".into(),
            "PAGER=cat".into(),
            "GIT_PAGER=cat".into(),
            "GIT_OPTIONAL_LOCKS=0".into(),
        ];
        // The user database can't be queried. A web subagent must not learn the name.
        if !self.pages {
            env.push(format!("USER={}", passwd()?.0));
        }
        if Path::new(SDK).is_dir() {
            env.push(format!("SDKROOT={SDK}"));
            env.extend(
                SDK.split_once("/SDKs/")
                    .map(|(tools, _)| format!("DEVELOPER_DIR={tools}")),
            );
        }
        // Use the actual location, or everything would be rebuilt for each command.
        if let Some(home) = self
            .folders
            .iter()
            .find_map(|f| Path::new(f).ancestors().find(|a| a.ends_with(".cargo")))
        {
            env.extend([
                format!("CARGO_HOME={}", home.display()),
                "CARGO_NET_OFFLINE=true".into(),
            ]);
        }
        let mut done = crate::spawn::run_group(
            &argv,
            &env,
            &self.folders[0],
            limit,
            self.max_output,
            cancelled,
            &mark,
        )?;
        // A command moved one of the user's protected files here. It would be deleted together with this
        // directory.
        if !self.writes.is_empty() && contains_protected(&tmp.0) {
            done.kept = Some(tmp_path);
            std::mem::forget(tmp);
        }
        Ok(done)
    }
}

#[cfg(not(target_os = "macos"))]
impl View {
    pub fn run(&self, _: &str, _: Duration, _: fn() -> bool) -> Result<Finished, String> {
        Err(UNSUPPORTED.to_string())
    }
}
