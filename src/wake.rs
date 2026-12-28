//! Waits for events: a process exits, a file changes, a signal arrives, or standard output is closed by its
//! reader. Uses kqueue or epoll, without polling.

use std::fs::File;
use std::io::{self, Error, ErrorKind};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::time::Duration;

/// The reason for waking. A timeout is reported as an empty list. A signal is reported as `Signal` by kqueue.
/// With epoll, it only ends the wait early.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WakeReason {
    ProcessExited,
    FileChanged,
    Signal,
    /// Standard output was closed by its reader.
    OutputClosed,
}

fn wait_error(e: Error) -> String {
    format!("follow the thread: {e}")
}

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

    pub struct Queue(OwnedFd);

    impl Queue {
        pub fn new() -> Result<Self, String> {
            let queue = owned_fd(unsafe { libc::kqueue() })?;
            unsafe { libc::fcntl(queue.as_raw_fd(), libc::F_SETFD, libc::FD_CLOEXEC) };
            Ok(Self(queue))
        }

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
            existed(self.add(pid as usize, libc::EVFILT_PROC, libc::NOTE_EXIT))
        }

        /// The file must stay open.
        pub fn file(&mut self, f: &File) -> Result<(), String> {
            self.add(
                f.as_raw_fd() as usize,
                libc::EVFILT_VNODE,
                libc::NOTE_WRITE | libc::NOTE_EXTEND,
            )
            .map_err(wait_error)
        }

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
                libc::EVFILT_PROC => Some(WakeReason::ProcessExited),
                libc::EVFILT_VNODE => Some(WakeReason::FileChanged),
                libc::EVFILT_SIGNAL => Some(WakeReason::Signal),
                _ => (event.flags & libc::EV_EOF != 0).then_some(WakeReason::OutputClosed),
            };
            Ok(got[..count].iter().filter_map(what).collect())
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
        signals: bool,
    }

    impl Queue {
        pub fn new() -> Result<Self, String> {
            let queue = owned_fd(unsafe { libc::epoll_create1(libc::EPOLL_CLOEXEC) })?;
            Ok(Self {
                queue,
                held: Vec::new(),
                signals: false,
            })
        }

        fn add(
            &self,
            fd: libc::c_int,
            events: libc::c_int,
            what: WakeReason,
        ) -> Result<(), String> {
            // Edge-triggered. Otherwise, a file that has grown once would wake every later wait immediately.
            let mut event = libc::epoll_event {
                events: (events | libc::EPOLLET) as u32,
                u64: what as u64,
            };
            match unsafe {
                libc::epoll_ctl(self.queue.as_raw_fd(), libc::EPOLL_CTL_ADD, fd, &mut event)
            } {
                0 => Ok(()),
                _ => Err(wait_error(Error::last_os_error())),
            }
        }

        /// Returns `false` if the process no longer exists, and an error if the kernel doesn't support
        /// `pidfd_open`.
        pub fn process(&mut self, pid: libc::pid_t) -> Result<bool, String> {
            let end = match unsafe { libc::syscall(libc::SYS_pidfd_open, pid, 0) } as libc::c_int {
                -1 => return existed(Err(Error::last_os_error())),
                fd => unsafe { OwnedFd::from_raw_fd(fd) },
            };
            self.add(end.as_raw_fd(), libc::EPOLLIN, WakeReason::ProcessExited)?;
            self.held.push(end);
            Ok(true)
        }

        /// The file must stay open.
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
            self.add(news.as_raw_fd(), libc::EPOLLIN, WakeReason::FileChanged)?;
            self.held.push(news);
            Ok(())
        }

        pub fn signals(&mut self) -> Result<(), String> {
            self.signals = true;
            Ok(())
        }

        /// Standard output, which is a pipe.
        pub fn output(&mut self) -> Result<(), String> {
            self.add(1, 0, WakeReason::OutputClosed)
        }

        pub fn wait(&self, timeout: Option<Duration>) -> Result<Vec<WakeReason>, String> {
            // A signal interrupts a wait in progress, but not one that hasn't started. If the caller handles
            // signals, the wait is therefore limited to one second.
            let timeout = if self.signals {
                Some(timeout.unwrap_or(Duration::MAX).min(Duration::from_secs(1)))
            } else {
                timeout
            };
            // Round up. Otherwise, waits of less than a millisecond would return immediately and be repeated
            // in a busy loop.
            let time = timeout.map_or(-1, |duration| {
                duration.as_micros().div_ceil(1000).min(i32::MAX as u128) as libc::c_int
            });
            let mut got: [libc::epoll_event; 8] = unsafe { std::mem::zeroed() };
            let count = ready_count(unsafe {
                libc::epoll_wait(self.queue.as_raw_fd(), got.as_mut_ptr(), 8, time)
            })?;
            let what = |event: &libc::epoll_event| {
                let is = event.u64;
                [
                    WakeReason::ProcessExited,
                    WakeReason::FileChanged,
                    WakeReason::Signal,
                    WakeReason::OutputClosed,
                ]
                .into_iter()
                .find(|w| *w as u64 == is)
            };
            Ok(got[..count].iter().filter_map(what).collect())
        }
    }
}

pub use system::Queue;
