//! Waits for events: a process exits, a file changes, a signal arrives, or standard output is
//! closed by its reader. Uses kqueue or epoll, without polling.

use std::fs::File;
use std::io::{self, Error, ErrorKind};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::time::Duration;

/// How a watched process terminated, as reported by the operating system (`wait(2)` status).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProcessExit {
    /// Exited normally with an exit code.
    Exited(i32),
    /// Terminated by a signal (signal number).
    Signaled(i32),
}

impl ProcessExit {
    /// Decode a POSIX `wait(2)` status word into an exit code or terminating signal. `None` if the
    /// process stopped or continued.
    pub fn from_wait_status(status: libc::c_int) -> Option<Self> {
        if libc::WIFSIGNALED(status) {
            Some(Self::Signaled(libc::WTERMSIG(status)))
        } else if libc::WIFEXITED(status) {
            Some(Self::Exited(libc::WEXITSTATUS(status)))
        } else {
            None
        }
    }

    /// Standard POSIX signal name for common terminating signals.
    pub fn signal_name(sig: i32) -> Option<&'static str> {
        match sig {
            libc::SIGHUP => Some("SIGHUP"),
            libc::SIGINT => Some("SIGINT"),
            libc::SIGQUIT => Some("SIGQUIT"),
            libc::SIGILL => Some("SIGILL"),
            libc::SIGTRAP => Some("SIGTRAP"),
            libc::SIGABRT => Some("SIGABRT"),
            libc::SIGBUS => Some("SIGBUS"),
            libc::SIGFPE => Some("SIGFPE"),
            libc::SIGKILL => Some("SIGKILL"),
            libc::SIGSEGV => Some("SIGSEGV"),
            libc::SIGSYS => Some("SIGSYS"),
            libc::SIGPIPE => Some("SIGPIPE"),
            libc::SIGALRM => Some("SIGALRM"),
            libc::SIGTERM => Some("SIGTERM"),
            _ => None,
        }
    }

    /// Human-readable description of the process termination.
    pub fn describe(self) -> String {
        match self {
            Self::Signaled(sig) => match Self::signal_name(sig) {
                Some(name) => format!("Worker terminated: {name} ({sig})"),
                None => format!("Worker terminated: signal {sig}"),
            },
            Self::Exited(code) => format!("Worker exited with status {code}"),
        }
    }
}

/// The reason for waking. A timeout is reported as an empty list. A signal is reported as `Signal`
/// by kqueue. With epoll, it only ends the wait early.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WakeReason {
    /// The watched process exited. On macOS/FreeBSD, `Some(ProcessExit)` carries the kernel wait
    /// status.
    ProcessExited(Option<ProcessExit>),
    FileChanged,
    Signal,
    /// Standard output was closed by its reader.
    OutputClosed,
}

/// The error for a failure to watch events, which the user sees as a failure to follow the thread.
fn wait_error(e: Error) -> String {
    format!("follow the thread: {e}")
}

/// The file descriptor from a system call, closed when the value is dropped. A negative value is an
/// error.
fn owned_fd(fd: libc::c_int) -> Result<OwnedFd, String> {
    match fd {
        -1 => Err(wait_error(Error::last_os_error())),
        fd => Ok(unsafe { OwnedFd::from_raw_fd(fd) }),
    }
}

/// Whether the process existed when it was added.
fn existed(added: io::Result<()>) -> Result<bool, String> {
    match added {
        Ok(()) => Ok(true),
        Err(e) if e.raw_os_error() == Some(libc::ESRCH) => Ok(false),
        Err(e) => Err(wait_error(e)),
    }
}

/// The number of events returned by a wait, or 0 if it was interrupted by a signal.
fn ready_count(n: libc::c_int) -> Result<usize, String> {
    match n {
        n if n >= 0 => Ok(n as usize),
        _ => match Error::last_os_error() {
            e if e.kind() == ErrorKind::Interrupted => Ok(0),
            e => Err(wait_error(e)),
        },
    }
}

#[cfg(any(target_os = "macos", target_os = "freebsd"))]
mod system {
    use super::*;

    /// The event queue of the operating system.
    pub struct Queue(OwnedFd);

    impl Queue {
        /// Create a queue whose descriptors do not pass to a child process.
        pub fn new() -> Result<Self, String> {
            let queue = owned_fd(unsafe { libc::kqueue() })?;
            unsafe { libc::fcntl(queue.as_raw_fd(), libc::F_SETFD, libc::FD_CLOEXEC) };
            Ok(Self(queue))
        }

        /// Watch this event. `EV_CLEAR` reports each change once, so the caller must collect the
        /// state that the event indicates.
        fn add(&self, ident: usize, filter: i16, fflags: u32) -> io::Result<()> {
            let mut event: libc::kevent = unsafe { std::mem::zeroed() };
            (event.ident, event.filter, event.flags, event.fflags) =
                (ident, filter, libc::EV_ADD | libc::EV_CLEAR, fflags);
            match unsafe {
                libc::kevent(
                    self.0.as_raw_fd(),
                    &event,
                    1,
                    std::ptr::null_mut(),
                    0,
                    std::ptr::null(),
                )
            } {
                0 => Ok(()),
                _ => Err(Error::last_os_error()),
            }
        }

        /// Returns `false` if the process no longer exists.
        pub fn process(&mut self, pid: libc::pid_t) -> Result<bool, String> {
            #[cfg(target_os = "macos")]
            {
                let res = self.add(
                    pid as usize,
                    libc::EVFILT_PROC,
                    libc::NOTE_EXIT | libc::NOTE_EXITSTATUS,
                );
                match res {
                    Err(ref e) if matches!(e.raw_os_error(), Some(libc::EACCES | libc::EPERM)) => {
                        // Watching another user's PID (for example PID 1) may disallow
                        // NOTE_EXITSTATUS; fall back to plain NOTE_EXIT so caller liveness checks
                        // keep working.
                        existed(self.add(pid as usize, libc::EVFILT_PROC, libc::NOTE_EXIT))
                    }
                    other => existed(other),
                }
            }
            #[cfg(target_os = "freebsd")]
            {
                existed(self.add(pid as usize, libc::EVFILT_PROC, libc::NOTE_EXIT))
            }
        }

        /// Watch a file for writes. The file must stay open while it is watched.
        pub fn file(&mut self, f: &File) -> Result<(), String> {
            self.add(
                f.as_raw_fd() as usize,
                libc::EVFILT_VNODE,
                libc::NOTE_WRITE | libc::NOTE_EXTEND,
            )
            .map_err(wait_error)
        }

        /// Watch for the signals that stop a thread.
        pub fn signals(&mut self) -> Result<(), String> {
            let one = |s: &libc::c_int| {
                self.add(*s as usize, libc::EVFILT_SIGNAL, 0)
                    .map_err(wait_error)
            };
            [libc::SIGINT, libc::SIGTERM].iter().try_for_each(one)
        }

        /// Standard output, which is a pipe.
        pub fn output(&mut self) -> Result<(), String> {
            self.add(1, libc::EVFILT_WRITE, 0).map_err(wait_error)
        }

        /// Wait for events for up to `timeout`, or indefinitely when it is `None`.
        pub fn wait(&self, timeout: Option<Duration>) -> Result<Vec<WakeReason>, String> {
            let time = timeout.map(|duration| libc::timespec {
                tv_sec: duration.as_secs() as libc::time_t,
                tv_nsec: duration.subsec_nanos() as libc::c_long,
            });
            let time = time
                .as_ref()
                .map_or(std::ptr::null(), |time| time as *const libc::timespec);
            let mut got: [libc::kevent; 8] = unsafe { std::mem::zeroed() };
            let count = ready_count(unsafe {
                libc::kevent(
                    self.0.as_raw_fd(),
                    std::ptr::null(),
                    0,
                    got.as_mut_ptr(),
                    8,
                    time,
                )
            })?;
            let what = |event: &libc::kevent| match event.filter {
                libc::EVFILT_PROC => {
                    #[cfg(target_os = "macos")]
                    let has_status = event.fflags & libc::NOTE_EXITSTATUS != 0;
                    #[cfg(target_os = "freebsd")]
                    let has_status = event.fflags & libc::NOTE_EXIT != 0;
                    let exit = if has_status {
                        ProcessExit::from_wait_status(event.data as libc::c_int)
                    } else {
                        None
                    };
                    Some(WakeReason::ProcessExited(exit))
                }
                libc::EVFILT_VNODE => Some(WakeReason::FileChanged),
                libc::EVFILT_SIGNAL => Some(WakeReason::Signal),
                _ => (event.flags & libc::EV_EOF != 0).then_some(WakeReason::OutputClosed),
            };
            let mut reasons = Vec::with_capacity(count);
            for event in &got[..count] {
                if event.filter == libc::EVFILT_SIGNAL {
                    crate::interrupt::request_cancellation();
                }
                if let Some(reason) = what(event) {
                    reasons.push(reason);
                }
            }
            Ok(reasons)
        }
    }
}

#[cfg(target_os = "linux")]
mod system {
    use super::*;

    pub struct Queue {
        queue: OwnedFd,
        /// Descriptors that have to stay open while they are being watched.
        held: Vec<OwnedFd>,
        /// Non-blocking inotify descriptors whose queued events must be drained on wake.
        inotify_fds: Vec<OwnedFd>,
        signals: bool,
    }

    impl Queue {
        pub fn new() -> Result<Self, String> {
            let queue = owned_fd(unsafe { libc::epoll_create1(libc::EPOLL_CLOEXEC) })?;
            Ok(Self {
                queue,
                held: Vec::new(),
                inotify_fds: Vec::new(),
                signals: false,
            })
        }

        fn add(&self, fd: libc::c_int, events: libc::c_int, what: u64) -> Result<(), String> {
            // Edge-triggered. Otherwise, a file that has grown once would wake every later wait
            // immediately.
            let mut event = libc::epoll_event {
                events: (events | libc::EPOLLET) as u32,
                u64: what,
            };
            match unsafe {
                libc::epoll_ctl(self.queue.as_raw_fd(), libc::EPOLL_CTL_ADD, fd, &mut event)
            } {
                0 => Ok(()),
                _ => Err(wait_error(Error::last_os_error())),
            }
        }

        /// Returns `false` if the process no longer exists, and an error if the kernel does not
        /// support `pidfd_open`.
        pub fn process(&mut self, pid: libc::pid_t) -> Result<bool, String> {
            let end = match unsafe { libc::syscall(libc::SYS_pidfd_open, pid, 0) } as libc::c_int {
                -1 => return existed(Err(Error::last_os_error())),
                fd => unsafe { OwnedFd::from_raw_fd(fd) },
            };
            self.add(end.as_raw_fd(), libc::EPOLLIN, 0)?;
            self.held.push(end);
            Ok(true)
        }

        /// Watch a file for writes. The file must stay open while it is watched.
        pub fn file(&mut self, f: &File) -> Result<(), String> {
            let news =
                owned_fd(unsafe { libc::inotify_init1(libc::IN_CLOEXEC | libc::IN_NONBLOCK) })?;
            let name = std::ffi::CString::new(format!("/proc/self/fd/{}", f.as_raw_fd()))
                .map_err(|e| e.to_string())?;
            if unsafe { libc::inotify_add_watch(news.as_raw_fd(), name.as_ptr(), libc::IN_MODIFY) }
                == -1
            {
                return Err(wait_error(Error::last_os_error()));
            }
            self.add(news.as_raw_fd(), libc::EPOLLIN, 1)?;
            self.inotify_fds.push(news);
            Ok(())
        }

        /// Watch for the signals that stop a thread. epoll cannot watch signals, so a wait is
        /// limited in time instead.
        pub fn signals(&mut self) -> Result<(), String> {
            self.signals = true;
            Ok(())
        }

        /// Standard output, which is a pipe.
        pub fn output(&mut self) -> Result<(), String> {
            self.add(1, 0, 3)
        }

        /// Wait for events for up to `timeout`, or indefinitely when it is `None`.
        pub fn wait(&self, timeout: Option<Duration>) -> Result<Vec<WakeReason>, String> {
            // A signal interrupts a wait in progress, but not one that has not started. If the
            // caller handles signals, the wait is therefore limited to one second.
            let timeout = if self.signals {
                Some(timeout.unwrap_or(Duration::MAX).min(Duration::from_secs(1)))
            } else {
                timeout
            };
            // Round up. Otherwise, waits of less than a millisecond would return immediately and be
            // repeated in a busy loop.
            let time = timeout.map_or(-1, |duration| {
                duration.as_micros().div_ceil(1000).min(i32::MAX as u128) as libc::c_int
            });
            let mut got: [libc::epoll_event; 8] = unsafe { std::mem::zeroed() };
            let count = ready_count(unsafe {
                libc::epoll_wait(self.queue.as_raw_fd(), got.as_mut_ptr(), 8, time)
            })?;
            let mut reasons = Vec::with_capacity(count);
            let mut drain_inotify = false;
            for event in &got[..count] {
                // The values come from the `what` argument of `add`.
                match event.u64 {
                    0 => reasons.push(WakeReason::ProcessExited(None)),
                    1 => {
                        drain_inotify = true;
                        reasons.push(WakeReason::FileChanged);
                    }
                    2 => reasons.push(WakeReason::Signal),
                    3 => reasons.push(WakeReason::OutputClosed),
                    _ => {}
                }
            }
            if drain_inotify {
                let mut buf = [0u8; 4096];
                for fd in &self.inotify_fds {
                    loop {
                        let n = unsafe {
                            libc::read(fd.as_raw_fd(), buf.as_mut_ptr().cast(), buf.len())
                        };
                        if n > 0 {
                            continue;
                        }
                        if n < 0 && Error::last_os_error().kind() == ErrorKind::Interrupted {
                            continue;
                        }
                        break;
                    }
                }
            }
            Ok(reasons)
        }
    }
}

pub use system::Queue;

#[cfg(all(test, target_os = "macos"))]
mod tests {
    use super::*;
    use std::process::Command;

    #[test]
    fn kqueue_reports_exit_code_and_terminating_signal() {
        // Exit code case.
        let mut child = Command::new("/bin/sh")
            .args(["-c", "sleep 0.05; exit 42"])
            .spawn()
            .unwrap();
        let mut queue = Queue::new().unwrap();
        assert!(queue.process(child.id() as libc::pid_t).unwrap());
        let reasons = queue.wait(Some(Duration::from_secs(5))).unwrap();
        let _ = child.wait();
        assert!(
            reasons.contains(&WakeReason::ProcessExited(Some(ProcessExit::Exited(42)))),
            "expected Exited(42), got {reasons:?}"
        );

        // Terminating signal case (SIGKILL).
        let mut child = Command::new("/bin/sleep").arg("30").spawn().unwrap();
        let mut queue = Queue::new().unwrap();
        assert!(queue.process(child.id() as libc::pid_t).unwrap());
        unsafe { libc::kill(child.id() as libc::pid_t, libc::SIGKILL) };
        let reasons = queue.wait(Some(Duration::from_secs(5))).unwrap();
        let _ = child.wait();
        assert!(
            reasons.contains(&WakeReason::ProcessExited(Some(ProcessExit::Signaled(
                libc::SIGKILL
            )))),
            "expected Signaled(SIGKILL), got {reasons:?}"
        );
    }

    const CHILD: &str = "SKEIN_WAKE_TEST_CHILD";

    // DESIGN.md WORK-02
    #[test]
    fn kqueue_signal_event_marks_cancellation_before_handler() {
        if std::env::var_os(CHILD).is_none() {
            let exe = std::env::current_exe().expect("current test binary");
            let out = std::process::Command::new(exe)
                .args([
                    "--exact",
                    "wake::tests::kqueue_signal_event_marks_cancellation_before_handler",
                    "--nocapture",
                ])
                .env(CHILD, "1")
                .output()
                .expect("run child test");
            assert!(
                out.status.success(),
                "child failed:\n{}\n{}",
                String::from_utf8_lossy(&out.stdout),
                String::from_utf8_lossy(&out.stderr)
            );
            return;
        }
        unsafe { libc::signal(libc::SIGTERM, libc::SIG_IGN) };
        let mut queue = Queue::new().unwrap();
        queue.signals().unwrap();
        let sender = std::thread::spawn(|| {
            std::thread::sleep(Duration::from_millis(50));
            unsafe { libc::kill(libc::getpid(), libc::SIGTERM) };
        });
        let reasons = queue.wait(Some(Duration::from_secs(2))).unwrap();
        sender.join().unwrap();
        assert!(reasons.contains(&WakeReason::Signal), "{reasons:?}");
        assert!(crate::interrupt::is_cancelled());
    }
}
