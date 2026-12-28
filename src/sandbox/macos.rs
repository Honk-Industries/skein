//! macOS sandbox profile generation and command execution.

use super::rules::{git_config_rule, protected_files_rule, secret_rules};
use super::spawn::{self, Mark};
use super::{passwd, plain_path, Finished, View, COMMAND_PATH, PAGE_PROGRAMS};
use std::path::Path;
use std::time::Duration;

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

impl View {
    /// Directory names are passed as parameters and never inserted into the text of the profile. Cloning a
    /// directory would include protected files, because the sandbox checks only the directory itself, so it
    /// is denied. Cloning a single file is checked like reading it and is allowed, because many programs copy
    /// files this way.
    fn profile(&self) -> String {
        let mut folders = String::new();
        for index in 0..self.folders.len() {
            folders.push_str(&format!(" (subpath (param \"FOLDER{index}\"))"));
        }
        let mut parents = String::new();
        for index in 0..self.folders.len() {
            parents.push_str(&format!(" (path-ancestors (param \"FOLDER{index}\"))"));
        }
        let changes = match self.writes.len() {
            0 => String::new(),
            count => {
                let mut all = String::new();
                for index in 0..count {
                    all.push_str(&format!(" (subpath (param \"WRITE{index}\"))"));
                }
                let itself = all.replace("(subpath ", "(literal ");
                let protected = protected_files_rule();
                format!("(allow file-write*{all})\n(deny file-write-unlink{itself})\n{protected}")
            }
        };
        let mut own = String::new();
        for index in 0..self.own.len() {
            own.push_str(&format!(" (subpath (param \"OWN{index}\"))"));
        }
        let git_config = git_config_rule();
        let secrets = secret_rules();
        let mut keys = String::new();
        for index in 0..self.keys.len() {
            keys.push_str(&format!(" (prefix (param \"KEY{index}\"))"));
        }
        let page_rules = if self.pages {
            for_pages()
        } else {
            String::new()
        };
        // Seatbelt evaluates rules in order with last-match precedence. Do not reorder these sections:
        // 1. `{git_config}` must sit between `{folders}` and `TMP` so `TMP` stays exempt from the ENOENT deny.
        // 2. `{secrets}` and `(deny ... {own}{keys})` must follow `{folders}`, `TMP`, and `{changes}` so
        //    protected files and Skein directories override every read/write grant above.
        // 3. `{page_rules}` must come last so web-subagent binary restrictions override `BASE`.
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
{page_rules}
"#
        )
    }

    /// Build a Seatbelt profile and `-D KEY=VALUE` parameter bindings for an external stdio MCP server
    /// or custom executable tool running under this `View`. Never interpolates paths into profile text.
    /// Denies network, secrets, credential files, and Skein's own directories while permitting read-only
    /// access to the authorized view and to any explicit executable/script literals in `extra_read_files`.
    pub(crate) fn mcp_sandbox_args(
        &self,
        temp_dir: &Path,
        extra_read_files: &[String],
        mark_name: &str,
    ) -> (String, Vec<String>) {
        let mut params = Vec::new();
        let mut folders = String::new();
        let mut parents = String::new();
        for (index, folder) in self.folders.iter().enumerate() {
            folders.push_str(&format!(" (subpath (param \"FOLDER{index}\"))"));
            parents.push_str(&format!(" (path-ancestors (param \"FOLDER{index}\"))"));
            params.push(format!("FOLDER{index}={folder}"));
        }
        let mut extras = String::new();
        for (index, file) in extra_read_files.iter().enumerate() {
            extras.push_str(&format!(" (literal (param \"EXTRA{index}\"))"));
            parents.push_str(&format!(" (path-ancestors (param \"EXTRA{index}\"))"));
            params.push(format!("EXTRA{index}={file}"));
        }
        let mut own = String::new();
        for (index, dir) in self.own.iter().enumerate() {
            own.push_str(&format!(" (subpath (param \"OWN{index}\"))"));
            params.push(format!("OWN{index}={dir}"));
        }
        let mut keys = String::new();
        for (index, file) in self.keys.iter().enumerate() {
            keys.push_str(&format!(" (prefix (param \"KEY{index}\"))"));
            params.push(format!("KEY{index}={file}"));
        }
        params.push(format!("TMP={}", temp_dir.display()));
        params.push(format!("MARK={mark_name}"));
        let git_config = git_config_rule();
        let secrets = secret_rules();
        let extra_rule = if extras.is_empty() {
            String::new()
        } else {
            format!("(allow file-read* file-test-existence{extras})")
        };
        let folder_rule = if folders.is_empty() {
            String::new()
        } else {
            format!("(allow file-read* file-test-existence{folders})")
        };
        let profile = format!(
            r#"{BASE}
(allow file-read-metadata file-test-existence{parents} (path-ancestors (param "TMP")))
{folder_rule}
{extra_rule}
{git_config}
(allow file-read* file-test-existence file-write* (subpath (param "TMP")))
(allow mach-lookup (global-name (param "MARK")))
(deny file-write-flags file-write-setugid)
(deny file-clone (vnode-type DIRECTORY))
{secrets}
(deny file-read* file-test-existence file-write*{own}{keys})
"#
        );
        (profile, params)
    }

    /// Minimal Seatbelt profile for on-demand MCP discovery or non-file roles: no view directories,
    /// no network, no access to Skein directories, configured route credential files, or secrets,
    /// writable private `$TMPDIR` only.
    pub(crate) fn minimal_mcp_sandbox_args(
        temp_dir: &Path,
        extra_read_files: &[String],
        credential_files: &[String],
        mark_name: &str,
    ) -> Result<(String, Vec<String>), String> {
        let homes = super::homes(std::env::var_os("HOME").as_deref())?;
        let own = super::own_places(&homes)?;
        let mut keys = Vec::new();
        for file in credential_files {
            if Path::new(file).exists() {
                if let Ok(real) = super::real_path("credential_file", file) {
                    if let Ok(plain) = plain_path(&real) {
                        keys.push(plain);
                    }
                }
            }
        }
        let empty = View {
            folders: Vec::new(),
            writes: Vec::new(),
            own,
            keys,
            timeout: Duration::from_secs(30),
            max_output: 16_384,
            held: false,
            pages: false,
        };
        Ok(empty.mcp_sandbox_args(temp_dir, extra_read_files, mark_name))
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
const START: &str = "s='HUP INT QUIT ABRT PIPE ALRM TERM XCPU VTALRM PROF USR1 USR2'; trap '' $s; \
                     { read -r _; kill -9 0; } <&0 >&- 2>&- & trap - $s; ulimit -c 0 -f 131072 -t \"$1\" && exec /bin/zsh --emulate sh -o no_rcs -c \"trap : EXIT; $2\" </dev/null";

/// Where Apple's compiler and `make` look for tools. They would otherwise query a service that is not
/// accessible.
const SDK: &str = "/Library/Developer/CommandLineTools/SDKs/MacOSX.sdk";

impl View {
    /// The directories in the user's `PATH` that are inside the view, each followed by `:`.
    fn programs(&self) -> String {
        let path = std::env::var_os("PATH").unwrap_or_default();
        let mut result = String::new();
        for directory in std::env::split_paths(&path) {
            if !directory.is_absolute() {
                continue;
            }
            let Ok(real) = directory.canonicalize() else {
                continue;
            };
            let Ok(plain) = plain_path(&real) else {
                continue;
            };
            if plain.contains(':') {
                continue;
            }
            if self
                .folders
                .iter()
                .any(|folder| Path::new(&plain).starts_with(folder))
            {
                result.push_str(&plain);
                result.push(':');
            }
        }
        result
    }

    /// Run one command until it exits, reaches its timeout or is cancelled with Ctrl-C. On return, all
    /// processes it started have been terminated, unless `left` explains why not.
    pub fn run(
        &self,
        command: &str,
        limit: Duration,
        cancelled: fn() -> bool,
    ) -> Result<Finished, String> {
        let tmp = crate::sandbox::PrivateFolder::new()?;
        let tmp_path = plain_path(&tmp.0)?;
        let limit = limit.min(self.timeout);
        let mut argv = vec![
            "/usr/bin/sandbox-exec".to_string(),
            "-p".into(),
            self.profile(),
        ];
        let mut define = |name: String, value: &str| {
            argv.push("-D".into());
            argv.push(format!("{name}={value}"));
        };
        for (index, folder) in self.folders.iter().enumerate() {
            define(format!("FOLDER{index}"), folder);
        }
        for (index, folder) in self.writes.iter().enumerate() {
            define(format!("WRITE{index}"), folder);
        }
        for (index, folder) in self.own.iter().enumerate() {
            define(format!("OWN{index}"), folder);
        }
        define("TMP".into(), &tmp_path);
        let mark = Mark::new()?;
        define(
            "MARK".into(),
            mark.name.to_str().map_err(|e| e.to_string())?,
        );
        for (index, file) in self.keys.iter().enumerate() {
            define(format!("KEY{index}"), file);
        }
        argv.extend(["--", "/bin/sh", "-c", START, "sh"].map(String::from));
        let cores = std::thread::available_parallelism().map_or(1, |n| n.get() as u64);
        argv.push((limit.as_secs().max(1) * cores).to_string());
        argv.push(command.to_string());
        let mut env = vec![
            if self.pages {
                "PATH=/usr/bin:/bin".into()
            } else {
                format!("PATH={}{COMMAND_PATH}", self.programs())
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
            if let Some((tools, _)) = SDK.split_once("/SDKs/") {
                env.push(format!("DEVELOPER_DIR={tools}"));
            }
        }
        // Use the actual location, or everything would be rebuilt for each command.
        if let Some(home) = self
            .folders
            .iter()
            .find_map(|f| Path::new(f).ancestors().find(|a| a.ends_with(".cargo")))
        {
            env.push(format!("CARGO_HOME={}", home.display()));
            env.push("CARGO_NET_OFFLINE=true".into());
        }
        let mut done = spawn::run_group(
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
        if !self.writes.is_empty() && super::rules::contains_protected(&tmp.0) {
            done.kept = Some(tmp_path);
            std::mem::forget(tmp);
        }
        Ok(done)
    }
}
