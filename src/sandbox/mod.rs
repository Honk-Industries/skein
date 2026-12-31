//! Shell commands and their sandboxed execution.
//!
//! A view defines the directories a command may read and write. Commands run in a temporary
//! directory and have no network access. Platform-specific sandboxing is implemented in `macos`.

#![cfg_attr(not(target_os = "macos"), allow(dead_code))]

#[cfg(target_os = "macos")]
mod macos;
mod rules;
#[cfg(target_os = "macos")]
pub(crate) mod spawn;

pub use rules::is_hidden;

use self::rules::SKEIN_FOLDERS;
use crate::journal::Used;
use crate::run::ViewSettings;
use serde_json::{json, Value};
use std::collections::VecDeque;
use std::ffi::OsStr;
use std::fs;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Whether commands can be sandboxed on this system. If not, no commands are run.
pub const SANDBOX_AVAILABLE: bool = cfg!(target_os = "macos");
#[cfg(target_os = "macos")]
pub(crate) const SANDBOX_EXEC: &str = "/usr/bin/sandbox-exec";
const UNSUPPORTED: &str =
    "commands require macOS, because sandboxing is not implemented on this system. Only roles whose view is null can \
                        be used";

#[cfg(test)]
thread_local! {
    static TEST_SANDBOX_AVAILABLE: std::cell::RefCell<Option<bool>> =
        const { std::cell::RefCell::new(None) };
    static TEST_SANDBOX_EXEC: std::cell::RefCell<Option<String>> =
        const { std::cell::RefCell::new(None) };
}

#[cfg(test)]
pub(crate) struct TestSandboxGuard;

#[cfg(test)]
impl Drop for TestSandboxGuard {
    fn drop(&mut self) {
        TEST_SANDBOX_AVAILABLE.with(|slot| *slot.borrow_mut() = None);
        TEST_SANDBOX_EXEC.with(|slot| *slot.borrow_mut() = None);
    }
}

#[cfg(test)]
pub(crate) fn install_test_sandbox(
    available: Option<bool>,
    exec: Option<&str>,
) -> TestSandboxGuard {
    TEST_SANDBOX_AVAILABLE.with(|slot| *slot.borrow_mut() = available);
    TEST_SANDBOX_EXEC.with(|slot| *slot.borrow_mut() = exec.map(str::to_string));
    TestSandboxGuard
}

/// Path to the macOS Seatbelt launcher. Always `/usr/bin/sandbox-exec` in non-test builds.
pub(crate) fn sandbox_exec_path() -> String {
    #[cfg(test)]
    if let Some(path) = TEST_SANDBOX_EXEC.with(|slot| slot.borrow().clone()) {
        return path;
    }
    "/usr/bin/sandbox-exec".to_string()
}

/// Probe whether `exec` can actually initialize a macOS Seatbelt sandbox.
#[cfg(target_os = "macos")]
fn probe_sandbox_exec(exec: &str) -> bool {
    if !Path::new(exec).is_file() {
        return false;
    }
    std::process::Command::new(exec)
        .args(["-p", "(version 1)(allow default)", "--", "/usr/bin/true"])
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

/// Whether OS confinement is available on this system right now. Checks compile-time platform
/// support and verifies that the macOS Seatbelt launcher initializes before any model request is
/// sent (cached once per process for the production `/usr/bin/sandbox-exec` binary).
pub(crate) fn confinement_available() -> bool {
    #[cfg(test)]
    if let Some(avail) = TEST_SANDBOX_AVAILABLE.with(|slot| *slot.borrow()) {
        if !avail {
            return false;
        }
    }
    if !SANDBOX_AVAILABLE {
        return false;
    }
    #[cfg(target_os = "macos")]
    {
        #[cfg(test)]
        if let Some(path) = TEST_SANDBOX_EXEC.with(|slot| slot.borrow().clone()) {
            return probe_sandbox_exec(&path);
        }
        static PROBED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        *PROBED.get_or_init(|| probe_sandbox_exec(SANDBOX_EXEC))
    }
    #[cfg(not(target_os = "macos"))]
    {
        false
    }
}

/// A view whose directories have been validated.
#[derive(Debug, Clone)]
pub struct View {
    /// The canonical directories that commands can read.
    folders: Vec<String>,
    /// The directories in which commands can change files.
    writes: Vec<String>,
    /// Skein's own directories, which commands can never access.
    own: Vec<String>,
    /// Credential files. Any path that starts with one of these is inaccessible.
    keys: Vec<String>,
    timeout: Duration,
    max_output: usize,
    /// The lead already holds the lock on the directories, so this subagent does not acquire it.
    held: bool,
    /// The view contains only downloaded pages, and none of the user's files.
    pages: bool,
}

/// How a command ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum End {
    /// The exit status.
    Exited(i32),
    /// The signal that ended the process.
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
    /// The resource usage that the operating system reported.
    pub used: Option<Used>,
    /// The temporary directory, if it was kept because it contains a protected file or directory,
    /// or because its contents could not be checked.
    pub kept: Option<String>,
}

/// The beginning and end of a command's output. To see the omitted part, a read-only command can be
/// run again.
#[derive(Debug, Default)]
pub struct Output {
    head: Vec<u8>,
    tail: VecDeque<u8>,
    total: u64,
}

impl Output {
    /// Add bytes to the record of the output. Half of the room is kept for the beginning and half
    /// for the end, because a message that matters can appear at either.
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

    /// The number of bytes dropped from the middle of the output.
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

/// Skein's own directories, which commands can never access. A directory that does not exist yet is
/// recorded as it is named.
pub(super) fn own_places(homes: &[PathBuf]) -> Result<Vec<String>, String> {
    let all = homes.iter().flat_map(|h| SKEIN_FOLDERS.map(|o| h.join(o)));
    all.map(|o| plain_path(&o.canonicalize().unwrap_or(o)))
        .collect()
}

/// Why this directory cannot be part of any view, regardless of the role.
fn exclusion_reason(real: &Path, homes: &[PathBuf], own: &[String]) -> Option<&'static str> {
    if homes.iter().any(|h| h.starts_with(real)) {
        return Some("would expose the entire home directory");
    }
    own.iter()
        .any(|o| real.starts_with(o))
        .then_some("contains Skein's keys and threads")
}

/// Whether no view can include this directory. A directory whose real path cannot be resolved, such
/// as one that does not exist, is not excluded.
pub fn is_excluded(folder: &Path) -> bool {
    exclusion_reason_for(folder).is_some()
}

/// Why this directory cannot be part of any view, after resolving it to its real path.
pub fn exclusion_reason_for(folder: &Path) -> Option<&'static str> {
    let real = folder.canonicalize().ok()?;
    let homes = homes(std::env::var_os("HOME").as_deref()).ok()?;
    let own = own_places(&homes).ok()?;
    exclusion_reason(&real, &homes, &own)
}

impl View {
    /// Validate the directories of a view and resolve them to the paths the kernel checks. When
    /// `resolved` is set, a directory that no longer resolves to the recorded path rejects the
    /// view, so that nothing runs against a different directory than the user approved.
    pub fn open(cfg: &ViewSettings, credential_file: Option<&str>) -> Result<Self, String> {
        if !confinement_available() {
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
            // If a parent directory of a protected path were writable, a command could rename it
            // and access the path under its new name.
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

    /// Whether the lead already holds the lock on the writable directories.
    pub fn lead_holds_lock(&self) -> bool {
        self.held
    }

    /// The directories in which commands can change files.
    pub fn writes(&self) -> &[String] {
        &self.writes
    }

    /// The tool definition. `requests` is the limit for one turn. Models that are not told about it
    /// tend to use all requests for reading.
    pub fn tool_schema(&self, requests: u32) -> Value {
        let location = crate::prompts::tools::exec_local_location(
            &self.folders[0],
            &self.folders.join(", "),
            &self.describe_permissions(),
        );
        self.schema(requests, &location)
    }

    /// The tool definition for web subagents. It omits the path of the page directory, which
    /// changes every time and is irrelevant to the model.
    pub fn pages_schema(&self, requests: u32, scope: &str) -> Value {
        let location = crate::prompts::tools::exec_pages_location(scope, &PAGE_PROGRAMS.join(", "));
        self.schema(requests, &location)
    }

    fn describe_permissions(&self) -> String {
        match self.writes.as_slice() {
            // Otherwise the model only answers that it cannot change files, without mentioning that
            // another role can.
            [] => crate::prompts::tools::exec_read_only_permissions(),
            writable => crate::prompts::tools::exec_writable_permissions(&writable.join(", ")),
        }
    }

    fn schema(&self, requests: u32, location: &str) -> Value {
        let description =
            crate::prompts::tools::exec_tool_description(location, self.max_output, requests);
        json!({
            "type": "function",
            "function": {
                "name": "exec",
                "description": description,
                "parameters": {
                    "type": "object",
                    "additionalProperties": false,
                    "required": ["command"],
                    "properties": {"command": {"type": "string"}}
                }
            }
        })
    }
}

/// The programs that commands of a web subagent can run. Interpreters are excluded because they
/// could make arbitrary system calls.
pub(super) const PAGE_PROGRAMS: [&str; 20] = [
    "awk", "cat", "comm", "cut", "diff", "echo", "egrep", "fgrep", "grep", "head", "jq", "ls",
    "nl", "paste", "sed", "sort", "tail", "tr", "uniq", "wc",
];

/// The home directories that no view can include: the one in the user database and the one in
/// `HOME`. `HOME` can be set by anyone, so it must not replace the first.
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
pub(super) fn passwd() -> Result<(String, PathBuf), String> {
    // `getpwuid_r` writes into `pwd` and `buf`, both of which outlive the call. It reports `ERANGE`
    // when the entry does not fit, so the buffer grows until it does.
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

/// The path as the kernel checks it. `/System/Volumes/Data` is an alias for every user directory
/// that is not removed by canonicalization and would not match the sandbox rules.
pub(super) fn real_path(what: &str, path: &str) -> Result<PathBuf, String> {
    let real = fs::canonicalize(path).map_err(|e| format!("{what} {path:?}: {e}"))?;
    if real.starts_with("/System/Volumes") {
        return Err(format!("{what} {path:?}: use its canonical path"));
    }
    Ok(real)
}

/// The path as text that the sandbox rules can carry: UTF-8 without control characters, which could
/// change the meaning of the rule text.
pub(crate) fn plain_path(path: &Path) -> Result<String, String> {
    match path.to_str() {
        Some(p) if !p.bytes().any(|b| b.is_ascii_control()) => Ok(p.to_string()),
        _ => Err(format!("path {path:?} is not valid UTF-8")),
    }
}

/// A temporary directory for a single command, or for Claude Code.
pub(crate) struct PrivateFolder(pub(crate) PathBuf);

impl PrivateFolder {
    /// Create the directory with permissions that exclude every other user.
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

/// The base PATH for the commands that Skein starts, so that the programs a command finds do not
/// depend on the environment Skein was started with. Claude Code receives only the system
/// directories instead.
pub const COMMAND_PATH: &str =
    "/opt/homebrew/bin:/Library/Developer/CommandLineTools/usr/bin:/usr/bin:/bin:/usr/sbin:/sbin";

#[cfg(not(target_os = "macos"))]
impl View {
    pub fn run(&self, _: &str, _: Duration, _: fn() -> bool) -> Result<Finished, String> {
        Err(UNSUPPORTED.to_string())
    }

    pub(crate) fn mcp_sandbox_args(
        &self,
        _: &Path,
        _: &[String],
        _: &str,
    ) -> (String, Vec<String>) {
        (String::new(), Vec::new())
    }

    pub(crate) fn minimal_mcp_sandbox_args(
        _: &Path,
        _: &[String],
        _: &[String],
        _: &str,
    ) -> Result<(String, Vec<String>), String> {
        Ok((String::new(), Vec::new()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // DESIGN.md REQ-04
    #[test]
    fn unavailable_sandbox_rejects_view_before_sending() {
        let dir = PrivateFolder::new().unwrap();
        let cfg = ViewSettings {
            read: vec![dir.0.to_string_lossy().into_owned()],
            ..ViewSettings::default()
        };
        {
            let _guard = install_test_sandbox(Some(false), None);
            assert_eq!(View::open(&cfg, None).unwrap_err(), UNSUPPORTED);
        }
        #[cfg(target_os = "macos")]
        {
            let missing = dir.0.join("no-such-sandbox-exec");
            let _guard = install_test_sandbox(None, Some(missing.to_str().unwrap()));
            assert_eq!(View::open(&cfg, None).unwrap_err(), UNSUPPORTED);
        }
        #[cfg(target_os = "macos")]
        {
            use std::os::unix::fs::PermissionsExt;
            let probe = dir.0.join("failing-sandbox-exec");
            fs::write(
                &probe,
                "#!/bin/sh\necho 'sandbox_init failed' >&2\nexit 71\n",
            )
            .unwrap();
            fs::set_permissions(&probe, fs::Permissions::from_mode(0o755)).unwrap();
            let _guard = install_test_sandbox(None, Some(probe.to_str().unwrap()));
            assert_eq!(View::open(&cfg, None).unwrap_err(), UNSUPPORTED);
        }
    }

    #[cfg(not(target_os = "macos"))]
    #[test]
    fn commands_are_unavailable_off_macos() {
        let view = View {
            folders: Vec::new(),
            writes: Vec::new(),
            own: Vec::new(),
            keys: Vec::new(),
            timeout: Duration::from_secs(1),
            max_output: 4096,
            held: false,
            pages: false,
        };
        assert!(!SANDBOX_AVAILABLE);
        assert_eq!(
            view.run("true", Duration::from_secs(1), || false)
                .unwrap_err(),
            UNSUPPORTED
        );
    }
}
