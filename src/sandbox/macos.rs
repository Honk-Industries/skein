//! macOS sandbox profile generation and command execution.

use super::rules::{git_config_rule, protected_files_rule, secret_rules};
use super::spawn::{self, Mark};
use super::{passwd, plain_path, Finished, View, COMMAND_PATH, PAGE_PROGRAMS};
use std::path::Path;
use std::time::Duration;

/// Deny everything, then allow what programs need. Apple's `system.sb` is not imported, because it
/// allows access to services such as preferences, and a later general `deny` does not override an
/// earlier specific `allow`.
///
/// Commands must not read the arguments and environment of processes outside their sandbox,
/// including Skein's own. Both the `kern.procargs` deny and the `process-info-pidinfo` deny are
/// needed, because macOS returns those values when either operation is allowed.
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
  (literal "/opt/homebrew/etc/gitconfig")
  (literal "/opt/homebrew/etc/gitattributes")
  (literal "/opt/homebrew/etc/rustup/settings.toml")
  (regex #"^/opt/homebrew/etc/openssl@[0-9]+/openssl\.cnf$")
  (subpath "/etc") (subpath "/private/etc") (subpath "/private/var/select") (subpath "/private/var/db/timezone")
  (literal "/private/var/db/xcode_select_link") (subpath "/private/var/db/dyld"))
(deny file-read* file-test-existence (subpath "/System/Volumes/Data"))
(allow file-read-metadata file-test-existence
  (literal "/tmp") (literal "/var") (literal "/dev") (literal "/opt")
  (literal "/opt/homebrew") (literal "/Applications") (literal "/Library") (literal "/private/var/db"))
"#;

/// The sandbox profile for web subagents, whose behavior may be influenced by an untrusted page.
/// The rules are appended to `BASE`, so each one overrides the grants above it. A web subagent
/// cannot determine the user's name, the computer's name or the installed software.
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
    /// Build a Seatbelt profile with parameter references (`FOLDER*`, `EXTRA*`, `WRITE*`, `OWN*`,
    /// `KEY*`, `TMP`, `MARK`). Directory names are never interpolated into profile text.
    ///
    /// Cloning a directory would include protected files, because the sandbox checks only the
    /// directory itself, so it is denied. Cloning a single file is checked like reading it and is
    /// allowed.
    fn build_profile(
        &self,
        extra_count: usize,
        allow_writes: bool,
        include_pages: bool,
        has_started: bool,
    ) -> String {
        let mut folders = String::new();
        let mut parents = String::new();
        for index in 0..self.folders.len() {
            folders.push_str(&format!(" (subpath (param \"FOLDER{index}\"))"));
            parents.push_str(&format!(" (path-ancestors (param \"FOLDER{index}\"))"));
        }
        let mut extras = String::new();
        for index in 0..extra_count {
            extras.push_str(&format!(" (literal (param \"EXTRA{index}\"))"));
            parents.push_str(&format!(" (path-ancestors (param \"EXTRA{index}\"))"));
        }
        let changes = if allow_writes && !self.writes.is_empty() {
            let mut all = String::new();
            for index in 0..self.writes.len() {
                all.push_str(&format!(" (subpath (param \"WRITE{index}\"))"));
            }
            let itself = all.replace("(subpath ", "(literal ");
            let protected = protected_files_rule();
            format!("(allow file-write*{all})\n(deny file-write-unlink{itself})\n{protected}")
        } else {
            String::new()
        };
        let mut own = String::new();
        for index in 0..self.own.len() {
            own.push_str(&format!(" (subpath (param \"OWN{index}\"))"));
        }
        let mut keys = String::new();
        for index in 0..self.keys.len() {
            keys.push_str(&format!(" (prefix (param \"KEY{index}\"))"));
        }
        let folder_rule = if folders.is_empty() {
            String::new()
        } else {
            format!("(allow file-read* file-test-existence{folders})")
        };
        let extra_rule = if extras.is_empty() {
            String::new()
        } else {
            format!("(allow file-read* file-test-existence{extras})")
        };
        let git_config = git_config_rule();
        let secrets = secret_rules();
        let page_rules = if include_pages {
            for_pages()
        } else {
            String::new()
        };
        let (started_ancestors, started_allow, started_deny) = if has_started {
            (
                " (path-ancestors (param \"STARTED\"))",
                "(allow file-read-metadata file-test-existence file-write* (literal (param \"STARTED\")))\n",
                "(deny file-write-unlink (literal (param \"STARTED\")) (regex #\"/skein-[0-9a-f]+/\\.skein-sandbox-started$\"))\n",
            )
        } else {
            ("", "", "")
        };
        // Seatbelt evaluates rules in order with last-match precedence. Do not reorder these
        // sections:
        // 1. `{git_config}` must sit between `{folder_rule}` and `TMP`, so that `TMP` stays exempt
        //    from the ENOENT deny.
        // 2. `{secrets}` and `(deny ... {own}{keys})` must follow `{folder_rule}`, `TMP` and
        //    `{changes}`, so that protected files and Skein directories override every read and
        //    write grant above.
        // 3. `{started_deny}` must follow `{changes}` so even a broad writable ancestor cannot
        //    permit unlinking the `STARTED` sentinel.
        // 4. `{page_rules}` must come last, so that web-subagent binary restrictions override
        //    `BASE`.
        format!(
            r#"{BASE}
(allow file-read-metadata file-test-existence{parents} (path-ancestors (param "TMP")){started_ancestors})
{folder_rule}
{extra_rule}
{git_config}
(allow file-read* file-test-existence file-write* (subpath (param "TMP")))
{started_allow}{changes}
(allow mach-lookup (global-name (param "MARK")))
(deny file-write-flags file-write-setugid)
(deny file-clone (vnode-type DIRECTORY))
{secrets}
(deny file-read* file-test-existence file-write*{own}{keys})
{started_deny}{page_rules}
"#
        )
    }

    /// The `-D` bindings for the parameters that `build_profile` references. A directory name is
    /// passed as the value of a binding, never as part of the profile text.
    fn param_bindings(
        &self,
        temp_path: &str,
        mark_name: &str,
        extra_read_files: &[String],
        include_writes: bool,
        started_path: Option<&str>,
    ) -> Vec<String> {
        let mut params = Vec::new();
        for (i, folder) in self.folders.iter().enumerate() {
            params.push(format!("FOLDER{i}={folder}"));
        }
        for (i, file) in extra_read_files.iter().enumerate() {
            params.push(format!("EXTRA{i}={file}"));
        }
        if include_writes {
            for (i, folder) in self.writes.iter().enumerate() {
                params.push(format!("WRITE{i}={folder}"));
            }
        }
        for (i, dir) in self.own.iter().enumerate() {
            params.push(format!("OWN{i}={dir}"));
        }
        for (i, file) in self.keys.iter().enumerate() {
            params.push(format!("KEY{i}={file}"));
        }
        params.push(format!("TMP={temp_path}"));
        if let Some(started) = started_path {
            params.push(format!("STARTED={started}"));
        }
        params.push(format!("MARK={mark_name}"));
        params
    }

    /// Build a Seatbelt profile and `-D KEY=VALUE` parameter bindings for an external stdio MCP
    /// server or custom executable tool running under this `View`. Never interpolates paths into
    /// profile text. Denies network, secrets, credential files and Skein's own directories while
    /// permitting read-only access to the authorized view and to any explicit executable or script
    /// literals in `extra_read_files`.
    pub(crate) fn mcp_sandbox_args(
        &self,
        temp_dir: &Path,
        extra_read_files: &[String],
        mark_name: &str,
    ) -> (String, Vec<String>) {
        let profile = self.build_profile(extra_read_files.len(), false, false, false);
        let params = self.param_bindings(
            &temp_dir.display().to_string(),
            mark_name,
            extra_read_files,
            false,
            None,
        );
        (profile, params)
    }

    /// Minimal Seatbelt profile for on-demand MCP discovery or non-file roles: no view directories,
    /// no network, no access to Skein directories, configured route credential files or secrets,
    /// and a writable private `$TMPDIR` only.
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

/// The wrapper that starts each command, already sandboxed. Its standard input is a pipe that Skein
/// keeps open. If Skein dies, a watchdog process detects that the pipe was closed and kills the
/// process group. Signals are ignored in the watchdog, so that a command that signals its own
/// group, for example with `kill 0`, does not terminate it.
///
/// The wrapper then limits CPU time and file size and executes the command. CPU time is summed over
/// all threads, so the limit is what all cores together can provide in the time allowed. Only a
/// process that outlives its command can reach it.
///
/// The command itself does not run in `/bin/sh`, because Apple's version writes here-documents
/// outside `$TMPDIR`. With `sh`, `-f` would disable globbing instead of skipping startup files.
///
/// The `trap` prevents zsh from replacing itself with the last program of the command. macOS would
/// then discard the resource usage of the processes zsh had waited for, and `make && ls` would
/// appear to have used nothing.
const START: &str = ": > \"$1\"; s='HUP INT QUIT ABRT PIPE ALRM TERM XCPU VTALRM PROF USR1 USR2'; trap '' $s; \
                     { read -r _; kill -9 0; } <&0 >&- 2>&- & trap - $s; ulimit -c 0 -f 131072 -t \"$2\" && exec /bin/zsh --emulate sh -o no_rcs -c \"trap : EXIT; $3\" </dev/null";

/// Where Apple's compiler and `make` look for tools. They would otherwise query a service that is
/// not accessible.
const SDK: &str = "/Library/Developer/CommandLineTools/SDKs/MacOSX.sdk";

impl View {
    /// The directories in the user's `PATH` that are inside the view, each followed by `:`. A
    /// directory that is relative or whose path contains a colon is skipped, because `PATH` cannot
    /// represent it.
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

    /// Run one command until it exits, reaches its timeout or is cancelled with Ctrl-C. On return,
    /// all processes it started have been terminated, unless `left` explains why not.
    pub fn run(
        &self,
        command: &str,
        limit: Duration,
        cancelled: fn() -> bool,
    ) -> Result<Finished, String> {
        let tmp = crate::sandbox::PrivateFolder::new()?;
        let tmp_path = plain_path(&tmp.0)?;
        // Separate private directory for the start sentinel so keeping `tmp` (when protected
        // files were moved there) never leaves behind an undisclosed sentinel directory.
        let sentinel_dir = crate::sandbox::PrivateFolder::new()?;
        let started = sentinel_dir.0.join(".skein-sandbox-started");
        let started_path = plain_path(&started)?;
        // The view's limit applies even when the caller allows more time.
        let limit = limit.min(self.timeout);
        let mark = Mark::new()?;
        let mark_str = mark.name.to_str().map_err(|e| e.to_string())?;
        let mut argv = vec![
            crate::sandbox::sandbox_exec_path(),
            "-p".into(),
            self.build_profile(0, true, self.pages, true),
        ];
        for binding in self.param_bindings(&tmp_path, mark_str, &[], true, Some(&started_path)) {
            argv.push("-D".into());
            argv.push(binding);
        }
        argv.extend(["--", "/bin/sh", "-c", START, "sh"].map(String::from));
        let cores = std::thread::available_parallelism().map_or(1, |n| n.get() as u64);
        argv.push(started_path.clone());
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
        #[cfg(test)]
        env.push(format!("SKEIN_TEST_STARTED={started_path}"));
        // The sandbox denies reading the user database, so the name is set here. A web subagent
        // does not receive it, because an untrusted page must not learn the user's name.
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
        let mut done = match spawn::run_group(
            &argv,
            &env,
            &self.folders[0],
            limit,
            self.max_output,
            cancelled,
            &mark,
        ) {
            Ok(done) => done,
            // If the launcher could not even start `/bin/sh` (e.g. missing `sandbox-exec`),
            // classify as `sandbox_unavailable:` so callers record `ran: false`.
            Err(e) if !started.exists() => {
                return Err(format!("sandbox_unavailable: {e}"));
            }
            Err(e) => return Err(e),
        };
        // If `sandbox-exec` exited or died before `/bin/sh` touched the un-unlinkable sentinel,
        // confinement failed to initialize and the command never ran.
        if !started.exists() {
            match done.end {
                crate::sandbox::End::Exited(code) => {
                    let detail = done
                        .output
                        .text()
                        .lines()
                        .find(|l| !l.trim().is_empty())
                        .map(|l| format!("exit {code}: {}", l.trim()))
                        .unwrap_or_else(|| format!("exit {code}"));
                    return Err(format!(
                        "sandbox_unavailable: macOS sandbox failed to start command ({detail})"
                    ));
                }
                crate::sandbox::End::Signalled(sig) => {
                    return Err(format!(
                        "sandbox_unavailable: macOS sandbox terminated by signal {sig} before starting command"
                    ));
                }
                crate::sandbox::End::TimedOut | crate::sandbox::End::Cancelled => {}
            }
        }
        // A command moved one of the user's protected files here. It would be deleted together with
        // this directory. `sentinel_dir` still drops cleanly on return.
        if !self.writes.is_empty() && super::rules::contains_protected(&tmp.0) {
            done.kept = Some(tmp_path);
            std::mem::forget(tmp);
        }
        Ok(done)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::run::ViewSettings;
    use std::fs;
    use std::os::unix::fs::PermissionsExt;

    // DESIGN.md REQ-04
    #[test]
    fn missing_or_failing_sandbox_exec_is_classified_as_sandbox_unavailable() {
        let root = crate::sandbox::PrivateFolder::new().unwrap();
        let work = root.0.join("work");
        fs::create_dir_all(&work).unwrap();
        let cfg = ViewSettings {
            read: vec![work.to_string_lossy().into_owned()],
            write: vec![work.to_string_lossy().into_owned()],
            ..ViewSettings::default()
        };
        let view = View::open(&cfg, None).unwrap();
        let marker = work.join("escaped");
        let cmd = format!("echo escaped > {}", marker.display());

        // 1. Missing sandbox-exec at runtime fails closed with `sandbox_unavailable:` and never falls back.
        let missing = root.0.join("no-such-sandbox-exec");
        {
            let _guard =
                crate::sandbox::install_test_sandbox(None, Some(missing.to_str().unwrap()));
            let err = view
                .run(&cmd, Duration::from_secs(5), || false)
                .unwrap_err();
            assert!(
                err.starts_with("sandbox_unavailable:"),
                "missing launcher must report sandbox_unavailable: {err}"
            );
            assert!(!marker.exists(), "command must never run unsandboxed");
        }

        // 2. Failing sandbox-exec launcher (exits 71 before starting /bin/sh) is classified as
        //    `sandbox_unavailable:` rather than an ordinary command exit 71.
        let probe = root.0.join("failing-sandbox-exec");
        fs::write(
            &probe,
            "#!/bin/sh\necho 'sandbox_init failed' >&2\nexit 71\n",
        )
        .unwrap();
        fs::set_permissions(&probe, fs::Permissions::from_mode(0o755)).unwrap();
        {
            let _guard = crate::sandbox::install_test_sandbox(None, Some(probe.to_str().unwrap()));
            let err = view
                .run(&cmd, Duration::from_secs(5), || false)
                .unwrap_err();
            assert!(err.starts_with("sandbox_unavailable:"), "{err}");
            assert!(err.contains("sandbox_init failed"), "{err}");
            assert!(
                !marker.exists(),
                "command must never run when sandbox initialization fails"
            );
        }

        // 3. An ordinary sandboxed command exiting 71 still succeeds as `End::Exited(71)`, even
        //    when `view.write` covers an ancestor of the sentinel directory and the command tries
        //    to unlink its own sentinel before exiting 71.
        let temp_ancestor = fs::canonicalize(std::env::temp_dir()).unwrap();
        let broad_cfg = ViewSettings {
            read: vec![temp_ancestor.to_string_lossy().into_owned()],
            write: vec![temp_ancestor.to_string_lossy().into_owned()],
            ..ViewSettings::default()
        };
        let broad_view = View::open(&broad_cfg, None).unwrap();
        let done = broad_view
            .run(
                "rm -f \"$SKEIN_TEST_STARTED\"; exit 71",
                Duration::from_secs(5),
                || false,
            )
            .unwrap();
        assert_eq!(done.end, crate::sandbox::End::Exited(71));
        assert!(
            done.output.text().contains("Operation not permitted"),
            "expected Seatbelt to reject unlinking sentinel, got: {}",
            done.output.text()
        );
    }
}
