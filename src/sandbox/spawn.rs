//! Starting and terminating sandboxed processes on macOS, including descriptors and process groups.

use super::{End, Finished, Output};
use crate::journal::Used;
use std::ffi::CString;
use std::fs::File;
use std::io::{Error, ErrorKind, Read};
use std::os::unix::io::{AsRawFd, FromRawFd};
use std::time::{Duration, Instant};

/// A descriptor that is closed when the value is dropped. A negative value is ignored, which lets
/// the owner move the descriptor out without closing it.
pub(crate) struct RawFdGuard(pub(crate) libc::c_int);

impl Drop for RawFdGuard {
    fn drop(&mut self) {
        if self.0 >= 0 {
            unsafe {
                libc::close(self.0);
            }
        }
    }
}

/// File actions for `posix_spawn`, destroyed when the value is dropped.
pub(crate) struct SpawnFileActions {
    pub(crate) raw: libc::posix_spawn_file_actions_t,
}

impl SpawnFileActions {
    pub(crate) fn new() -> Result<Self, String> {
        let mut raw: libc::posix_spawn_file_actions_t = std::ptr::null_mut();
        let rc = unsafe { libc::posix_spawn_file_actions_init(&mut raw) };
        if rc != 0 {
            return Err(format!(
                "posix_spawn_file_actions_init failed: {}",
                std::io::Error::from_raw_os_error(rc)
            ));
        }
        Ok(Self { raw })
    }
}

impl Drop for SpawnFileActions {
    fn drop(&mut self) {
        unsafe {
            libc::posix_spawn_file_actions_destroy(&mut self.raw);
        }
    }
}

/// Attributes for `posix_spawn`, destroyed when the value is dropped.
pub(crate) struct SpawnAttr {
    pub(crate) raw: libc::posix_spawnattr_t,
}

impl SpawnAttr {
    pub(crate) fn new() -> Result<Self, String> {
        let mut raw: libc::posix_spawnattr_t = std::ptr::null_mut();
        let rc = unsafe { libc::posix_spawnattr_init(&mut raw) };
        if rc != 0 {
            return Err(format!(
                "posix_spawnattr_init failed: {}",
                std::io::Error::from_raw_os_error(rc)
            ));
        }
        Ok(Self { raw })
    }
}

impl Drop for SpawnAttr {
    fn drop(&mut self) {
        unsafe {
            libc::posix_spawnattr_destroy(&mut self.raw);
        }
    }
}

/// Create a pipe whose descriptors are close-on-exec and at least 3, so that duplicating them onto
/// standard output or standard error never uses the same number for source and target.
pub(crate) fn create_cloexec_pipe_above_stdio() -> Result<(File, RawFdGuard), String> {
    let mut fds = [-1 as libc::c_int; 2];
    if unsafe { libc::pipe(fds.as_mut_ptr()) } != 0 {
        return Err(format!("pipe failed: {}", std::io::Error::last_os_error()));
    }
    let mut rd_guard = RawFdGuard(fds[0]);
    let mut wr_guard = RawFdGuard(fds[1]);

    for guard in [&mut rd_guard, &mut wr_guard] {
        if guard.0 <= 2 {
            let dup = unsafe { libc::fcntl(guard.0, libc::F_DUPFD_CLOEXEC, 3) };
            if dup < 0 {
                return Err(format!(
                    "fcntl(F_DUPFD_CLOEXEC) failed: {}",
                    std::io::Error::last_os_error()
                ));
            }
            unsafe {
                libc::close(guard.0);
            }
            guard.0 = dup;
        } else if unsafe { libc::fcntl(guard.0, libc::F_SETFD, libc::FD_CLOEXEC) } != 0 {
            return Err(format!(
                "fcntl(F_SETFD, FD_CLOEXEC) failed: {}",
                std::io::Error::last_os_error()
            ));
        }
    }

    let read_fd = rd_guard.0;
    rd_guard.0 = -1;
    let read_file = unsafe { File::from_raw_fd(read_fd) };
    Ok((read_file, wr_guard))
}

fn check(what: &str, rc: libc::c_int) -> Result<(), String> {
    match rc {
        0 => Ok(()),
        rc => Err(format!("{what} failed: {}", Error::from_raw_os_error(rc))),
    }
}

/// The arguments as C strings. A NUL byte is rejected, because it would truncate the argument.
fn c_strings(all: &[String]) -> Result<Vec<CString>, String> {
    all.iter()
        .map(|s| CString::new(s.as_str()).map_err(|_| "a NUL byte in a command".to_string()))
        .collect()
}

/// Spawn a confined child via `posix_spawn` with `stdin_fd`/`stdout_fd`/`stderr_fd` duplicated onto
/// descriptors 0/1/2, `POSIX_SPAWN_CLOEXEC_DEFAULT`, its own process group, default `SIGPIPE`, and
/// stripped Mach bootstrap, registered and exception ports, so that it has no launchd connection.
fn spawn_confined(
    what: &str,
    argv: &[String],
    env: &[String],
    folder: &str,
    stdio: [libc::c_int; 3],
) -> Result<libc::pid_t, String> {
    let (argv, env) = (c_strings(argv)?, c_strings(env)?);
    let folder = c_strings(&[folder.to_string()])?;
    let pointers = |all: &[CString]| -> Vec<*mut libc::c_char> {
        all.iter()
            .map(|s| s.as_ptr().cast_mut())
            .chain([std::ptr::null_mut()])
            .collect()
    };
    let mut actions = SpawnFileActions::new()?;
    let mut attr = SpawnAttr::new()?;
    let mut pid: libc::pid_t = 0;
    unsafe {
        let raw = &mut actions.raw;
        for (target, label) in [
            (0, "connect input"),
            (1, "connect output"),
            (2, "connect errors"),
        ] {
            check(
                label,
                libc::posix_spawn_file_actions_adddup2(raw, stdio[target], target as libc::c_int),
            )?;
        }
        check(
            "change the directory",
            libc::posix_spawn_file_actions_addchdir_np(raw, folder[0].as_ptr()),
        )?;
        // Rust ignores SIGPIPE and a child would inherit that disposition, which would make `yes |
        // head` fail.
        let mut signals: libc::sigset_t = std::mem::zeroed();
        libc::sigemptyset(&mut signals);
        check(
            "clear the signal mask",
            libc::posix_spawnattr_setsigmask(&mut attr.raw, &signals),
        )?;
        libc::sigaddset(&mut signals, libc::SIGPIPE);
        check(
            "reset SIGPIPE",
            libc::posix_spawnattr_setsigdefault(&mut attr.raw, &signals),
        )?;
        check(
            "set the process group",
            libc::posix_spawnattr_setpgroup(&mut attr.raw, 0),
        )?;
        const NONE: u32 = 0;
        const TASK_BOOTSTRAP_PORT: libc::c_int = 4;
        check(
            "remove the bootstrap port",
            posix_spawnattr_setspecialport_np(&mut attr.raw, NONE, TASK_BOOTSTRAP_PORT),
        )?;
        let mut none = [NONE; 3];
        check(
            "remove the registered ports",
            posix_spawnattr_set_registered_ports_np(
                &mut attr.raw,
                none.as_mut_ptr(),
                none.len() as u32,
            ),
        )?;
        // Every kind of exception, including resource limits and crash reports.
        const ALL_EXCEPTIONS: u32 = 0x3ffe;
        const EXCEPTION_DEFAULT: libc::c_int = 1;
        check(
            "remove the exception ports",
            posix_spawnattr_setexceptionports_np(
                &mut attr.raw,
                ALL_EXCEPTIONS,
                NONE,
                EXCEPTION_DEFAULT,
                0,
            ),
        )?;
        let flags = libc::POSIX_SPAWN_CLOEXEC_DEFAULT
            | libc::POSIX_SPAWN_SETPGROUP
            | libc::POSIX_SPAWN_SETSIGDEF
            | libc::POSIX_SPAWN_SETSIGMASK;
        check(
            "set spawn flags",
            libc::posix_spawnattr_setflags(&mut attr.raw, flags as libc::c_short),
        )?;
        let (argv, env) = (pointers(&argv), pointers(&env));
        check(
            what,
            libc::posix_spawn(
                &mut pid,
                argv[0],
                &actions.raw,
                &attr.raw,
                argv.as_ptr(),
                env.as_ptr(),
            ),
        )?;
    }
    Ok(pid)
}

/// Run a program in its own process group. Only three descriptors are open. Standard output and
/// standard error share one pipe. Standard input never provides data, but is closed if Skein exits.
/// Returns after all processes started by the command have ended.
///
/// The program has no connection to launchd. The sandbox can restrict which services launchd looks
/// up, but not other queries, and launchd discloses the environment of the user's jobs. A process
/// inherits the connection twice: as the bootstrap port and as one of the registered ports, which
/// `mach_ports_lookup` returns. The shell in `exec::START` also loses the registered ports when it
/// forks, but this is not documented. A process also inherits exception ports, which lead to the
/// crash reporter or a debugger, so they are removed too.
pub(crate) fn run_group(
    argv: &[String],
    env: &[String],
    folder: &str,
    limit: Duration,
    max_output: usize,
    cancelled: fn() -> bool,
    mark: &Mark,
) -> Result<Finished, String> {
    let (mut out, out_end) = create_cloexec_pipe_above_stdio()?;
    let (child_stdin, _held_open) = create_cloexec_pipe_above_stdio()?;
    if unsafe { libc::fcntl(out.as_raw_fd(), libc::F_SETFL, libc::O_NONBLOCK) } != 0 {
        return Err(format!(
            "make the pipe non-blocking: {}",
            Error::last_os_error()
        ));
    }
    let pid = spawn_confined(
        "start the command",
        argv,
        env,
        folder,
        [child_stdin.as_raw_fd(), out_end.0, out_end.0],
    )?;
    drop(out_end);
    let group = Group { pid };

    let mut output = Output::default();
    let watched = watch(&mut out, pid, limit, &mut output, max_output, cancelled);
    // Teardown order is load-bearing:
    // 1. `end_leader` stops the leader without reaping, so its PID cannot be recycled while peers
    //    are inspected.
    // 2. `mark.others` collects CPU and RSS from detached children before `group.kill` terminates
    //    them.
    // 3. `group.kill` kills the process group, then `group.reap` collects the leader's status and
    //    usage.
    // 4. `mark.end_all` kills any remaining processes carrying the session Mach mark.
    group.end_leader();
    let others = mark.others(pid);
    group.kill();
    let (status, own) = group.reap();
    let left = mark.end_all().err();
    let used = own
        .zip(others.ok())
        .map(|(own, (others, all))| add(&own, &others, all));
    // Read the output that is already available, without waiting for more.
    let mut chunk = [0u8; 65_536];
    for _ in 0..16 {
        match out.read(&mut chunk) {
            Ok(n) if n > 0 => output.push(&chunk[..n], max_output),
            Err(e) if e.kind() == ErrorKind::Interrupted => {}
            _ => break,
        }
    }
    let end = match watched? {
        Some(stopped) => stopped,
        None if libc::WIFEXITED(status) => End::Exited(libc::WEXITSTATUS(status)),
        None => End::Signalled(libc::WTERMSIG(status)),
    };
    Ok(Finished {
        end,
        output,
        left,
        used,
        kept: None,
    })
}

/// A child spawned via `posix_spawn` with its own process group, stripped Mach bootstrap,
/// registered and exception ports, `POSIX_SPAWN_CLOEXEC_DEFAULT`, and separate standard input,
/// output and error pipes.
pub(crate) struct ConfinedPipesChild {
    pub(crate) pid: libc::pid_t,
    pub(crate) stdin: Option<File>,
    pub(crate) stdout: Option<File>,
    pub(crate) stderr: Option<File>,
}

/// Spawn a confined program with separate standard input, output and error pipes, stripped Mach
/// ports (no launchd access), close-on-exec default, and its own process group.
pub(crate) fn spawn_confined_pipes(
    argv: &[String],
    env: &[String],
    folder: &str,
) -> Result<ConfinedPipesChild, String> {
    let (child_stdin, parent_stdin_fd) = create_cloexec_pipe_above_stdio()?;
    let (parent_stdout, child_stdout_fd) = create_cloexec_pipe_above_stdio()?;
    let (parent_stderr, child_stderr_fd) = create_cloexec_pipe_above_stdio()?;
    let pid = spawn_confined(
        "start external process",
        argv,
        env,
        folder,
        [
            child_stdin.as_raw_fd(),
            child_stdout_fd.0,
            child_stderr_fd.0,
        ],
    )?;
    drop(child_stdin);
    drop(child_stdout_fd);
    drop(child_stderr_fd);
    let parent_stdin_raw = parent_stdin_fd.0;
    std::mem::forget(parent_stdin_fd);
    let parent_stdin = unsafe { File::from_raw_fd(parent_stdin_raw) };
    Ok(ConfinedPipesChild {
        pid,
        stdin: Some(parent_stdin),
        stdout: Some(parent_stdout),
        stderr: Some(parent_stderr),
    })
}

extern "C" {
    /// Set a special port of the new process, such as the bootstrap port, to the given value. The
    /// value 0 leaves the process without that port.
    fn posix_spawnattr_setspecialport_np(
        attr: *mut libc::posix_spawnattr_t,
        port: u32,
        which: libc::c_int,
    ) -> libc::c_int;

    /// Set the port and behavior for the exceptions selected by `mask`.
    fn posix_spawnattr_setexceptionports_np(
        attr: *mut libc::posix_spawnattr_t,
        mask: u32,
        port: u32,
        behavior: libc::c_int,
        flavor: libc::c_int,
    ) -> libc::c_int;

    /// Set the ports that `mach_ports_lookup` returns in the new process. Apple does not document
    /// this function.
    fn posix_spawnattr_set_registered_ports_np(
        attr: *mut libc::posix_spawnattr_t,
        ports: *mut u32,
        count: u32,
    ) -> libc::c_int;

    /// Whether the sandbox of a process allows an operation: 0 if allowed, 1 if denied. Like the
    /// rest of the sandbox API, Apple does not document this function, but all major browsers use
    /// it.
    fn sandbox_check(
        pid: libc::pid_t,
        operation: *const libc::c_char,
        filter: libc::c_int,
        ...
    ) -> libc::c_int;
}

/// A unique service name that only the sandbox of one command is allowed to look up. A process can
/// leave its process group and session and change its environment, but it cannot leave its sandbox.
pub(crate) struct Mark {
    pub(crate) name: CString,
    /// A second name, which no sandbox allows.
    other: CString,
}

impl Mark {
    pub(crate) fn new() -> Result<Self, String> {
        let name = || {
            CString::new(format!("skein.{}", crate::durability::random_hex()?))
                .map_err(|e| e.to_string())
        };
        Ok(Self {
            name: name()?,
            other: name()?,
        })
    }

    /// Whether a process runs in this sandbox. The order of the two checks is important. If the
    /// second name is denied, the process is permanently sandboxed, and if the first name is then
    /// allowed, the sandbox is this one. In the reverse order, an unrelated process that enters its
    /// own sandbox between the two checks would give the same result.
    fn is_on(&self, pid: libc::pid_t) -> bool {
        const GLOBAL_NAME: libc::c_int = 2;
        const SANDBOX_CHECK_NO_REPORT: libc::c_int = 0x4000_0000;
        let asked = |name: &CString| unsafe {
            sandbox_check(
                pid,
                c"mach-lookup".as_ptr(),
                GLOBAL_NAME | SANDBOX_CHECK_NO_REPORT,
                name.as_ptr(),
            )
        };
        asked(&self.other) == 1 && asked(&self.name) == 0
    }

    /// The resource usage of processes that the leader did not wait for and that are therefore not
    /// included in its own usage. It has to be read before they are terminated. Also returns the
    /// number of these processes, including those that exited before their usage could be read.
    fn others(&self, leader: libc::pid_t) -> Result<(Vec<libc::rusage_info_v2>, usize), String> {
        let mut pids = own_processes()?;
        pids.retain(|&pid| pid != leader && self.is_on(pid));
        // Parents first, except after process IDs have wrapped around. A process that exits in the
        // meantime is then missed rather than counted twice.
        pids.sort_unstable();
        let read = |&pid: &libc::pid_t| unsafe {
            let mut usage: libc::rusage_info_v2 = std::mem::zeroed();
            (libc::proc_pid_rusage(pid, libc::RUSAGE_INFO_V2, (&raw mut usage).cast()) == 0)
                .then_some(usage)
        };
        Ok((pids.iter().filter_map(read).collect(), pids.len()))
    }

    /// Terminate all processes in this sandbox, repeating until none are left.
    pub(crate) fn end_all(&self) -> Result<(), String> {
        let until = Instant::now() + Duration::from_secs(5);
        // A process that forks and exits during the iteration can be missed, so require three
        // consecutive empty passes.
        let mut none = 0;
        while none < 3 {
            if Instant::now() > until {
                return Err("failed to terminate a process started by the command".to_string());
            }
            let ours: Vec<_> = own_processes()?
                .into_iter()
                .filter(|&p| self.is_on(p))
                .collect();
            none = if ours.is_empty() { none + 1 } else { 0 };
            for pid in &ours {
                unsafe { libc::kill(*pid, libc::SIGKILL) };
            }
            if !ours.is_empty() {
                // A process still exists for a short time after it was killed.
                std::thread::sleep(Duration::from_millis(1));
            }
        }
        Ok(())
    }
}

/// Add the resource usage of the leader, including processes it waited for, and that of all others.
/// One of the extra processes is normally the watchdog subshell of `macos::START`. If there are
/// more, peak memory usage is unknown.
fn add(own: &libc::rusage, others: &[libc::rusage_info_v2], all: usize) -> Used {
    let us = |t: libc::timeval| t.tv_sec as u64 * 1_000_000 + t.tv_usec as u64;
    #[allow(deprecated)] // The replacement would need another dependency.
    let (n, d) = unsafe {
        let mut base = libc::mach_timebase_info { numer: 0, denom: 0 };
        libc::mach_timebase_info(&mut base);
        (u64::from(base.numer), u64::from(base.denom).max(1))
    };
    let ticks =
        |of: fn(&libc::rusage_info_v2) -> u64| others.iter().map(of).sum::<u64>() * n / d / 1000;
    Used {
        user_us: us(own.ru_utime) + ticks(|u| u.ri_user_time + u.ri_child_user_time),
        system_us: us(own.ru_stime) + ticks(|u| u.ri_system_time + u.ri_child_system_time),
        // macOS reports bytes, other systems kilobytes.
        peak_rss_bytes: (all <= 1).then_some(own.ru_maxrss as u64),
    }
}

/// All processes of this user except the current one.
fn own_processes() -> Result<Vec<libc::pid_t>, String> {
    const OF_USER: u32 = 4;
    let list = |all: &mut [libc::pid_t]| {
        let room = std::mem::size_of_val(all) as libc::c_int;
        let to = if all.is_empty() {
            std::ptr::null_mut()
        } else {
            all.as_mut_ptr().cast()
        };
        match unsafe { libc::proc_listpids(OF_USER, libc::getuid(), to, room) } {
            n if n > 0 => Ok(n as usize / std::mem::size_of::<libc::pid_t>()),
            _ => Err(format!("list the processes: {}", Error::last_os_error())),
        }
    };
    // Allow for processes that start between the two calls.
    let mut all = vec![0; list(&mut [])? + 256];
    let count = list(&mut all)?;
    all.truncate(count);
    all.retain(|&pid| pid > 1 && pid != std::process::id() as libc::pid_t);
    Ok(all)
}

/// A running process group. The leader is not reaped until `reap`, so its process ID cannot be
/// reused.
struct Group {
    pid: libc::pid_t,
}

impl Group {
    /// Terminate the leader by process ID, because it may have left the group. From then on it
    /// cannot wait for other processes, so its resource usage is final. When a command is stopped,
    /// the rest of its group exits 2 to 3 ms later.
    fn end_leader(&self) {
        unsafe {
            libc::kill(self.pid, libc::SIGKILL);
            let mut info: libc::siginfo_t = std::mem::zeroed();
            let flags = libc::WEXITED | libc::WNOWAIT;
            while libc::waitid(libc::P_PID, self.pid as libc::id_t, &mut info, flags) < 0
                && Error::last_os_error().kind() == ErrorKind::Interrupted
            {}
        }
    }

    /// Terminate every process in the group.
    fn kill(&self) {
        unsafe { libc::kill(-self.pid, libc::SIGKILL) };
    }

    /// The exit status, and the resource usage of the leader and all processes it waited for, if
    /// available.
    fn reap(&self) -> (libc::c_int, Option<libc::rusage>) {
        let mut status = 0;
        let mut used: libc::rusage = unsafe { std::mem::zeroed() };
        loop {
            match unsafe { libc::wait4(self.pid, &mut status, 0, &mut used) } {
                -1 if Error::last_os_error().kind() == ErrorKind::Interrupted => {}
                -1 => return (status, None),
                _ => return (status, Some(used)),
            }
        }
    }
}

/// Collect output until the leader exits (`None`), the time limit is reached or the user stops the
/// command. Events are delivered by the kernel, without polling.
fn watch(
    out: &mut File,
    pid: libc::pid_t,
    limit: Duration,
    output: &mut Output,
    max_output: usize,
    cancelled: fn() -> bool,
) -> Result<Option<End>, String> {
    let queue = match unsafe { libc::kqueue() } {
        -1 => return Err(format!("kqueue: {}", Error::last_os_error())),
        fd => RawFdGuard(fd),
    };
    let deadline = Instant::now() + limit;
    let event = |ident: usize, filter: i16, flags: u16, fflags: u32| libc::kevent {
        ident,
        filter,
        flags,
        fflags,
        data: 0,
        udata: std::ptr::null_mut(),
    };
    let add = |e: libc::kevent| match unsafe {
        libc::kevent(queue.0, &e, 1, std::ptr::null_mut(), 0, std::ptr::null())
    } {
        0 => Ok(()),
        _ => Err(Error::last_os_error()),
    };
    let fd = out.as_raw_fd() as usize;
    let watching = |e: Error| format!("watch the command: {e}");
    for signal in [libc::SIGINT, libc::SIGTERM] {
        add(event(signal as usize, libc::EVFILT_SIGNAL, libc::EV_ADD, 0)).map_err(watching)?;
    }
    add(event(fd, libc::EVFILT_READ, libc::EV_ADD, 0)).map_err(watching)?;
    match add(event(
        pid as usize,
        libc::EVFILT_PROC,
        libc::EV_ADD,
        libc::NOTE_EXIT,
    )) {
        // The process has already exited.
        Err(e) if e.raw_os_error() == Some(libc::ESRCH) => return Ok(None),
        added => added.map_err(watching)?,
    }

    let mut chunk = [0u8; 65_536];
    loop {
        if cancelled() {
            return Ok(Some(End::Cancelled));
        }
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Ok(Some(End::TimedOut));
        }
        let wait = libc::timespec {
            tv_sec: left.as_secs() as libc::time_t,
            tv_nsec: left.subsec_nanos() as libc::c_long,
        };
        let mut got = event(0, 0, 0, 0);
        match unsafe { libc::kevent(queue.0, std::ptr::null(), 0, &mut got, 1, &wait) } {
            0 => continue,
            1 => {}
            _ => match Error::last_os_error() {
                e if e.kind() == ErrorKind::Interrupted => continue,
                e => return Err(watching(e)),
            },
        }
        match got.filter {
            libc::EVFILT_PROC => return Ok(None),
            libc::EVFILT_READ => match out.read(&mut chunk) {
                // The output was closed, but the command may still be running.
                Ok(0) => add(event(fd, libc::EVFILT_READ, libc::EV_DELETE, 0)).map_err(watching)?,
                Ok(n) => output.push(&chunk[..n], max_output),
                Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::Interrupted) => {}
                Err(e) => return Err(format!("read output: {e}")),
            },
            // kqueue reports the signal before the signal handler runs. Record the cancellation
            // directly instead of waiting for the handler to set the flag, then honour the caller's
            // cancellation predicate (some callers use a custom predicate in tests).
            libc::EVFILT_SIGNAL => {
                crate::interrupt::request_cancellation();
                if cancelled() {
                    return Ok(Some(End::Cancelled));
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::{Child, Command, Stdio};

    const CHILD: &str = "SKEIN_WATCH_TEST_CHILD";

    fn run_in_child(name: &str) {
        let exe = std::env::current_exe().expect("current test binary");
        let out = Command::new(exe)
            .args([
                "--exact",
                &format!("sandbox::spawn::tests::{name}"),
                "--nocapture",
            ])
            .env(CHILD, "1")
            .output()
            .expect("run child test");
        assert!(
            out.status.success(),
            "child {name} failed:\n{}\n{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
    }

    fn spawn_sleep(seconds: &str) -> (Child, File) {
        let mut fds = [0; 2];
        assert_eq!(unsafe { libc::pipe(fds.as_mut_ptr()) }, 0);
        let read = unsafe { File::from_raw_fd(fds[0]) };
        let write = unsafe { File::from_raw_fd(fds[1]) };
        let child = Command::new("/bin/sleep")
            .arg(seconds)
            .stdin(Stdio::null())
            .stdout(Stdio::from(write))
            .stderr(Stdio::null())
            .spawn()
            .expect("start sleep");
        (child, read)
    }

    fn spawn_ready_stream() -> (Child, File) {
        let mut fds = [0; 2];
        assert_eq!(unsafe { libc::pipe(fds.as_mut_ptr()) }, 0);
        let read = unsafe { File::from_raw_fd(fds[0]) };
        let write = unsafe { File::from_raw_fd(fds[1]) };
        let child = Command::new("/usr/bin/yes")
            .stdin(Stdio::null())
            .stdout(Stdio::from(write))
            .stderr(Stdio::null())
            .spawn()
            .expect("start output child");
        (child, read)
    }

    fn ignore_sigterm() {
        unsafe {
            libc::signal(libc::SIGTERM, libc::SIG_IGN);
        }
    }

    // DESIGN.md WORK-02
    #[test]
    fn signal_while_blocked_in_kevent_cancels_before_handler_runs() {
        if std::env::var_os(CHILD).is_none() {
            return run_in_child("signal_while_blocked_in_kevent_cancels_before_handler_runs");
        }
        ignore_sigterm();
        let (mut child, mut read) = spawn_sleep("5");
        let pid = child.id() as libc::pid_t;
        let sender = std::thread::spawn(|| {
            std::thread::sleep(Duration::from_millis(50));
            unsafe { libc::kill(libc::getpid(), libc::SIGTERM) };
        });
        let began = Instant::now();
        let mut output = Output::default();
        let got = watch(
            &mut read,
            pid,
            Duration::from_secs(5),
            &mut output,
            1024,
            crate::interrupt::is_cancelled,
        );
        let elapsed = began.elapsed();
        sender.join().unwrap();
        let _ = child.kill();
        let _ = child.wait();
        assert_eq!(got.unwrap(), Some(End::Cancelled));
        assert!(elapsed < Duration::from_secs(2), "{elapsed:?}");
    }

    // DESIGN.md WORK-02
    #[test]
    fn signal_before_entering_kevent_returns_cancelled_immediately() {
        if std::env::var_os(CHILD).is_none() {
            return run_in_child("signal_before_entering_kevent_returns_cancelled_immediately");
        }
        let (mut child, mut read) = spawn_sleep("5");
        let pid = child.id() as libc::pid_t;
        crate::interrupt::request_cancellation();
        let began = Instant::now();
        let mut output = Output::default();
        let got = watch(
            &mut read,
            pid,
            Duration::from_secs(5),
            &mut output,
            1024,
            crate::interrupt::is_cancelled,
        );
        let elapsed = began.elapsed();
        let _ = child.kill();
        let _ = child.wait();
        assert_eq!(got.unwrap(), Some(End::Cancelled));
        assert!(elapsed < Duration::from_secs(1), "{elapsed:?}");
    }

    // DESIGN.md WORK-02
    #[test]
    fn simultaneous_signal_and_readiness_events_cancel_without_hanging() {
        if std::env::var_os(CHILD).is_none() {
            return run_in_child("simultaneous_signal_and_readiness_events_cancel_without_hanging");
        }
        ignore_sigterm();
        let (mut child, mut read) = spawn_ready_stream();
        let pid = child.id() as libc::pid_t;
        let sender = std::thread::spawn(|| {
            std::thread::sleep(Duration::from_millis(50));
            unsafe { libc::kill(libc::getpid(), libc::SIGTERM) };
        });
        let began = Instant::now();
        let mut output = Output::default();
        let got = watch(
            &mut read,
            pid,
            Duration::from_secs(5),
            &mut output,
            1024,
            crate::interrupt::is_cancelled,
        );
        let elapsed = began.elapsed();
        sender.join().unwrap();
        let _ = child.kill();
        let _ = child.wait();
        assert_eq!(got.unwrap(), Some(End::Cancelled));
        assert!(elapsed < Duration::from_secs(2), "{elapsed:?}");
    }

    // DESIGN.md WORK-02
    #[test]
    fn repeated_signals_cancel_idempotently() {
        if std::env::var_os(CHILD).is_none() {
            return run_in_child("repeated_signals_cancel_idempotently");
        }
        ignore_sigterm();
        let (mut child, mut read) = spawn_sleep("5");
        let pid = child.id() as libc::pid_t;
        let sender = std::thread::spawn(|| {
            std::thread::sleep(Duration::from_millis(50));
            for _ in 0..3 {
                unsafe { libc::kill(libc::getpid(), libc::SIGTERM) };
            }
        });
        let mut output = Output::default();
        let first = watch(
            &mut read,
            pid,
            Duration::from_secs(5),
            &mut output,
            1024,
            crate::interrupt::is_cancelled,
        );
        sender.join().unwrap();
        assert_eq!(first.unwrap(), Some(End::Cancelled));
        let mut second_output = Output::default();
        let second = watch(
            &mut read,
            pid,
            Duration::from_secs(1),
            &mut second_output,
            1024,
            crate::interrupt::is_cancelled,
        );
        assert_eq!(second.unwrap(), Some(End::Cancelled));
        let _ = child.kill();
        let _ = child.wait();
    }
}
