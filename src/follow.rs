//! Threads that keep working after their window is closed: following a thread that another process
//! works on, reading the response while it is being received, and stopping the work.
//!
//! Besides the journal, each thread has a file `live`. The worker holds a lock on it while it is
//! working, and the operating system reports which process holds the lock, so no process ID is ever
//! stored that could become stale. The file contains the response currently being received, which
//! is not yet part of the journal. The work is stopped by sending SIGTERM to that process.
//! Followers do not poll; the operating system wakes them.

use crate::credential::begun;
use crate::durability::{held_here, hold_path, holder, own_file, plain_file, PosixLock};
use crate::events::{Event, EventBuilder, Failure};
use crate::frame::Tail;
use crate::interrupt::is_cancelled;
use crate::journal::{self, Reader, Thread};
use crate::provider::Api;
pub use crate::wake::ProcessExit;
use crate::wake::{Queue, WakeReason};
use serde_json::Value;
use skein_shared::text::sanitize_text;
use std::fs::{File, OpenOptions};
use std::io::{Read, Write};
use std::os::fd::AsRawFd;
use std::os::unix::fs::{FileExt, OpenOptionsExt};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const LIVE: &str = "live";
/// Private, ephemeral diagnostic capture for an active detached worker (mode 0600).
/// Truncated on worker start, removed on clean exit, retained only on abnormal termination.
pub const WORKER_ERR: &str = "worker.err";
/// Maximum bytes read from `worker.err` when reporting abnormal worker termination.
const MAX_WORKER_ERR_BYTES: u64 = 4096;
const MIN_UPDATE_INTERVAL: Duration = Duration::from_millis(40);

// ---- the response being received ----

/// Acquire the lock that identifies the worker. It is acquired before the journal is opened for
/// writing and released afterwards, so that a writer that can be stopped can always be identified.
/// Closing *any* descriptor of this file in the process releases the lock, so the file is opened
/// only here, shared, and never opened or duplicated again.
fn attend_mode(dir: &Path, briefly: bool) -> Result<Arc<PosixLock>, String> {
    let open = || {
        let lock = hold_path(
            &dir.join(LIVE),
            OpenOptions::new()
                .read(true)
                .append(true)
                .create(true)
                .mode(0o600),
            briefly,
        )?;
        lock.set_len(0)?;
        if briefly {
            (&*lock).write_all(BRIEFLY)?;
        }
        Ok(lock)
    };
    open()
        .map(Arc::new)
        .map_err(|e: std::io::Error| match e.raw_os_error() {
            Some(libc::EAGAIN | libc::EACCES) => journal::OTHER_WRITER.to_string(),
            _ => format!("live_not_writable: {LIVE}: {e}"),
        })
}

/// Acquire the lock that identifies this process as the worker.
pub fn attend(dir: &Path) -> Result<Arc<PosixLock>, String> {
    attend_mode(dir, false)
}

/// Like `attend`, for a brief change during which no messages are read. This is noted in the file.
pub fn attend_briefly(dir: &Path) -> Result<Arc<PosixLock>, String> {
    attend_mode(dir, true)
}

/// The content of the `live` file while that lock is held only briefly.
const BRIEFLY: &[u8] = b"-";

/// Whether there is a worker that will still check for messages.
pub fn reads_notes(dir: &Path) -> bool {
    let path = dir.join(LIVE);
    // Never open/close a `live` file locked by this process (would drop POSIX fcntl lock).
    if let Some(briefly) = held_here(&path) {
        return !briefly;
    }
    let briefly = || std::fs::read(&path).is_ok_and(|b| b == BRIEFLY);
    matches!(worker(dir), Ok(Some(_))) && !briefly()
}

/// Whether a process is working on a thread. The lock is held between turns, even while nothing is
/// written to the journal.
pub fn at_work(dir: &Path) -> Result<bool, String> {
    Ok(journal::in_use(dir)? || matches!(worker(dir), Ok(Some(_))))
}

/// The process that is working on a thread and can be stopped.
pub fn worker(dir: &Path) -> Result<Option<libc::pid_t>, String> {
    holder(&dir.join(LIVE))
        .map_err(|e| format!("can't determine which process is working on the thread: {LIVE}: {e}"))
}

/// Redirect the active worker's standard error to a private `0o600` file inside the thread
/// directory. Must only be called while the worker holds the thread's `live` lock.
pub fn open_worker_stderr(dir: &Path) -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt;
    let file = own_file(
        &dir.join(WORKER_ERR),
        OpenOptions::new().write(true).create(true).mode(0o600),
    )
    .map_err(|e| format!("{WORKER_ERR}: {e}"))?;
    let _ = file.set_permissions(std::fs::Permissions::from_mode(0o600));
    file.set_len(0).map_err(|e| format!("{WORKER_ERR}: {e}"))?;
    if unsafe { libc::dup2(file.as_raw_fd(), 2) } < 0 {
        return Err(format!("{WORKER_ERR}: {}", std::io::Error::last_os_error()));
    }
    if file.as_raw_fd() <= 2 {
        std::mem::forget(file);
    }
    Ok(())
}

/// Restore standard error to `/dev/null` and delete `worker.err` after clean worker execution.
/// Must only be called while the worker still holds the thread's `live` lock.
pub fn clear_worker_stderr(dir: &Path) {
    if let Ok(null) = OpenOptions::new().read(true).write(true).open("/dev/null") {
        let _ = unsafe { libc::dup2(null.as_raw_fd(), 2) };
        if null.as_raw_fd() <= 2 {
            std::mem::forget(null);
        }
    }
    let _ = std::fs::remove_file(dir.join(WORKER_ERR));
}

/// Read bounded, sanitized diagnostic text from `worker.err`, if present and non-empty.
pub fn read_worker_stderr(dir: &Path) -> Option<String> {
    let file = plain_file(&dir.join(WORKER_ERR), OpenOptions::new().read(true)).ok()?;
    let mut raw = Vec::new();
    file.take(MAX_WORKER_ERR_BYTES + 1)
        .read_to_end(&mut raw)
        .ok()?;
    let truncated = raw.len() as u64 > MAX_WORKER_ERR_BYTES;
    if truncated {
        raw.truncate(MAX_WORKER_ERR_BYTES as usize);
    }
    let text = String::from_utf8_lossy(&raw);
    let cleaned = sanitize_text(text.trim());
    if cleaned.is_empty() {
        return None;
    }
    if truncated {
        Some(format!("{cleaned}\n… (truncated)"))
    } else {
        Some(cleaned)
    }
}

/// Receives a response while it is streamed. Failing to write it to the file does not affect the
/// work.
pub struct Live {
    file: Option<Arc<PosixLock>>,
    /// The text received so far. Also used if the rest is abandoned.
    text: Arc<Mutex<String>>,
    /// The provider's API key must never be written to a file. Text that could be the beginning of
    /// the key is held back.
    key: Option<String>,
    written: usize,
    api: Api,
}

impl Live {
    /// `file` is `None` if the work cannot be followed by other processes.
    pub fn begin(file: Option<&Arc<PosixLock>>, effect: &str, key: Option<&str>, api: Api) -> Self {
        let mut live_file = None;
        if let Some(handle) = file {
            let cleared = handle.set_len(0);
            let wrote = cleared.and_then(|()| writeln!(&***handle, "{effect}"));
            if wrote.is_ok() {
                live_file = Some(Arc::clone(handle));
            }
        }
        Self {
            file: live_file,
            text: Arc::default(),
            key: key.filter(|k| !k.is_empty()).map(str::to_string),
            written: 0,
            api,
        }
    }

    /// The text received so far, for the caller to read.
    pub fn text(&self) -> Arc<Mutex<String>> {
        Arc::clone(&self.text)
    }

    /// Add the text of one streamed line.
    pub fn process_line(&mut self, line: &[u8]) {
        let Some(data) = std::str::from_utf8(line)
            .ok()
            .and_then(|l| l.trim().strip_prefix("data:"))
        else {
            return;
        };
        let wanted = match self.api {
            Api::Chat => data.contains("\"content\""),
            Api::Responses => {
                data.contains("response.output_text.delta")
                    || data.contains("response.output_item.added")
            }
            Api::ClaudeCode => data.contains("\"text\""),
        };
        let Some(v) = wanted
            .then(|| serde_json::from_str::<Value>(data).ok())
            .flatten()
        else {
            return;
        };
        let mut text = self.text.lock().unwrap_or_else(|e| e.into_inner());
        match self.api {
            Api::Chat => text.push_str(
                v["choices"][0]["delta"]["content"]
                    .as_str()
                    .unwrap_or_default(),
            ),
            Api::Responses if v["type"] == "response.output_text.delta" => {
                text.push_str(v["delta"].as_str().unwrap_or_default())
            }
            // Separate a second message, as in the recorded response.
            Api::Responses if v["item"]["type"] == "message" && !text.is_empty() => {
                text.push_str("\n\n")
            }
            Api::Responses => {}
            Api::ClaudeCode if v["content_block"]["type"] == "text" && !text.is_empty() => {
                text.push_str("\n\n")
            }
            Api::ClaudeCode => text.push_str(v["delta"]["text"].as_str().unwrap_or_default()),
        }
        if self.file.is_none() {
            return;
        }
        let end = match &self.key {
            Some(key) => {
                // Only scan the newly appended tail plus `key.len()` overlap so streaming stays
                // O(N).
                let start = self.written.saturating_sub(key.len());
                let key_bytes = key.as_bytes();
                if text.as_bytes()[start..]
                    .windows(key_bytes.len())
                    .any(|w| w == key_bytes)
                {
                    self.file = None;
                    return;
                }
                text.len() - begun(&text, key)
            }
            None => text.len(),
        };
        // After a stop request, the rest is no longer needed, and the file may already belong to
        // another response.
        if let Some(f) = self
            .file
            .as_ref()
            .filter(|_| end > self.written && !is_cancelled())
        {
            if (&***f)
                .write_all(&text.as_bytes()[self.written..end])
                .is_err()
            {
                self.file = None;
            }
            self.written = end;
        }
    }

    /// Clear the file. The response has been recorded or never will be.
    pub fn end(file: Option<&Arc<PosixLock>>) {
        if let Some(f) = file {
            let _ = f.set_len(0);
        }
    }
}

/// How much of the current response has been passed on.
#[derive(Default)]
struct Partial {
    effect: String,
    header_end: usize,
    told: usize,
}

impl Partial {
    /// New text, if it belongs to a request that is still open. Verifies the effect header and
    /// reads only newly appended bytes when the response continues, avoiding O(N^2) re-reads during
    /// long streams.
    fn new_text(&mut self, live: &File, open: impl Fn(&str) -> bool) -> Option<(&str, String)> {
        let len = live.metadata().ok()?.len() as usize;
        if len == 0 {
            return None;
        }
        // Check the effect header first (at most 256 bytes); a new request replaces the file from
        // offset 0.
        let mut head = [0u8; 256];
        let head_n = live.read_at(&mut head, 0).ok()?;
        let end = head[..head_n].iter().position(|&b| b == b'\n')?;
        let effect = std::str::from_utf8(&head[..end])
            .ok()
            .filter(|id| open(id))?;
        let body_start = end + 1;
        if effect != self.effect || self.header_end != body_start || len < body_start + self.told {
            self.effect = effect.to_string();
            self.header_end = body_start;
            self.told = 0;
        }
        let read_from = self.header_end + self.told;
        if len <= read_from {
            return None;
        }
        let mut delta = vec![0u8; len - read_from];
        let count = live.read_at(&mut delta, read_from as u64).ok()?;
        delta.truncate(count);
        // Re-check the effect header after reading the delta so a concurrent request switch cannot
        // pair an earlier effect ID with bytes from a newer response.
        let mut head2 = [0u8; 256];
        let head2_n = live.read_at(&mut head2, 0).ok()?;
        if head2_n < body_start || head2[..body_start] != head[..body_start] {
            return None;
        }
        // The last UTF-8 character may be incomplete.
        let whole = std::str::from_utf8(&delta).map_or_else(|e| e.valid_up_to(), str::len);
        if whole == 0 {
            return None;
        }
        let new = String::from_utf8(delta[..whole].to_vec()).ok()?;
        self.told += whole;
        Some((&self.effect, new))
    }
}

// ---- following ----

/// What a follower receives.
pub enum FollowUpdate<'a> {
    /// `seq` is the record from which the event was derived. `None` if the event describes the
    /// current state and is not recorded.
    Event {
        seq: Option<u64>,
        at: Option<u64>,
        event: Event<'a>,
    },
    /// More text of the response to this request, which may never be recorded.
    Partial { id: &'a str, text: &'a str },
    /// All events so far have been reported. `working` is an error if this cannot be determined.
    State {
        working: Result<bool, String>,
        tail: Result<Tail, String>,
        /// Kernel exit status of the watched worker, when observed via `kqueue`.
        process_exit: Option<ProcessExit>,
    },
}

/// Receives what a follower reports.
pub trait Listener {
    /// Receive one update.
    fn receive(&mut self, thread: &Thread, news: FollowUpdate) -> Result<(), String>;
    /// Called before each wait. Return `false` to stop following.
    fn before_wait(&mut self) -> bool {
        true
    }
}

/// Report everything after record `after`. With `on`, continue until the thread is idle.
pub fn follow(dir: &Path, after: u64, on: bool, listener: &mut dyn Listener) -> Result<(), String> {
    let mut waiter = if on { Some(Waiter::new(dir)?) } else { None };
    let (mut reader, mut teller, mut partial) = (
        Reader::new(dir),
        EventBuilder::default(),
        Partial::default(),
    );
    let (mut told, mut stated) = (0, false);
    loop {
        // The order ensures that nothing is missed: later changes wake the waiter, and if no
        // process holds the thread now, everything it wrote is read below.
        if let Some(watcher) = &mut waiter {
            watcher.update_watches(dir)?;
        }
        let working = at_work(dir);
        let tail = reader.more();
        let thread = &reader.thread;
        for (index, record) in thread.records.iter().enumerate().skip(told) {
            let seq = index as u64 + 1;
            for event in teller.events_of(record) {
                if seq > after {
                    listener.receive(
                        thread,
                        FollowUpdate::Event {
                            seq: Some(seq),
                            at: thread.times[index],
                            event,
                        },
                    )?;
                }
            }
        }
        let new = thread.records.len() > told;
        told = thread.records.len();
        if new && working == Ok(false) && tail == Ok(Tail::Clean) {
            // Reporting can take a long time if the reader is slow, so work may have started in the
            // meantime.
            continue;
        }
        let is_readable = matches!(tail, Ok(Tail::Clean | Tail::Torn { .. }));
        let some = match waiter
            .as_ref()
            .and_then(|watcher| watcher.live.as_ref())
            .filter(|_| working == Ok(true) && is_readable)
        {
            Some(live) => partial.new_text(live, |id| teller.is_open(id)),
            None => None,
        };
        if let Some((id, text)) = &some {
            listener.receive(thread, FollowUpdate::Partial { id, text })?;
        }
        let Some(watcher) = waiter
            .as_mut()
            .filter(|_| working == Ok(true) && is_readable)
        else {
            if working == Ok(false) {
                if let Some(watcher) = waiter.as_mut() {
                    watcher.drain_exit();
                }
            }
            let process_exit = waiter.as_ref().and_then(|w| w.last_exit);
            if working == Ok(false) {
                let events = if teller.would_break_off() {
                    let failure = Failure::from_process(process_exit, read_worker_stderr(dir));
                    teller.rest_with_failure(failure)
                } else {
                    teller.rest()
                };
                for event in events {
                    listener.receive(
                        thread,
                        FollowUpdate::Event {
                            seq: None,
                            at: None,
                            event,
                        },
                    )?;
                }
            }
            return listener.receive(
                thread,
                FollowUpdate::State {
                    working,
                    tail,
                    process_exit,
                },
            );
        };
        if !stated {
            listener.receive(
                thread,
                FollowUpdate::State {
                    working,
                    tail,
                    process_exit: None,
                },
            )?;
            stated = true;
        }
        if !listener.before_wait() {
            return Ok(());
        }
        let began = Instant::now();
        if !watcher.wait()? {
            return Ok(());
        }
        if some.is_some() {
            std::thread::sleep(MIN_UPDATE_INTERVAL.saturating_sub(began.elapsed()));
        }
    }
}

// ---- stopping ----

/// Waits for a process to exit.
pub struct Ending(Queue);

impl Ending {
    /// Returns `false` if the process is still running after this time.
    pub fn wait(&self, most: Duration) -> Result<bool, String> {
        let until = Instant::now() + most;
        loop {
            let left = until.saturating_duration_since(Instant::now());
            if self
                .0
                .wait(Some(left))?
                .iter()
                .any(|r| matches!(r, WakeReason::ProcessExited(_)))
            {
                return Ok(true);
            }
            if left.is_zero() {
                return Ok(false);
            }
        }
    }
}

/// Ask the process working on a thread to stop. Returns `None` if the thread is idle. Only the
/// process found first is stopped, never one that starts later.
pub fn ask_to_stop(dir: &Path) -> Result<Option<Ending>, String> {
    let Some(pid) = worker(dir)? else {
        // The writer cannot be identified, unless it has just started.
        return match journal::in_use(dir)? && worker(dir)?.is_none() {
            true => {
                Err("the thread is in use by a process that can't be stopped from here".to_string())
            }
            false => Ok(None),
        };
    };
    // Watch the process, then verify that it is still the worker. From then on, its ID cannot be
    // reused without being noticed.
    let mut queue = Queue::new()?;
    let there = queue.process(pid)?;
    if !there || worker(dir)? != Some(pid) {
        return Ok(None);
    }
    match unsafe { libc::kill(pid, libc::SIGTERM) } {
        0 => Ok(Some(Ending(queue))),
        _ => Err(format!(
            "failed to stop the process: {}",
            std::io::Error::last_os_error()
        )),
    }
}

/// Whether a lead exited, so that its subagent stops for that reason rather than because the user
/// asked.
static LEAD_EXITED: AtomicBool = AtomicBool::new(false);

/// Whether the subagent was stopped because its lead exited, and not by the user.
pub fn was_lead_lost() -> bool {
    LEAD_EXITED.load(Ordering::SeqCst)
}

/// Stop this process, as if requested by the user, when its parent process `parent` exits.
pub fn end_with(parent: u32) -> Result<(), String> {
    let mut queue = Queue::new()?;
    let there = queue.process(parent as libc::pid_t)?;
    // If the parent exited before it was watched, this process already has a different parent.
    if !there || unsafe { libc::getppid() }.unsigned_abs() != parent {
        return Err("the lead of this subagent is no longer running".into());
    }
    std::thread::spawn(move || {
        while !queue.wait(None).is_ok_and(|got| {
            got.iter()
                .any(|r| matches!(r, WakeReason::ProcessExited(_)))
        }) {}
        LEAD_EXITED.store(true, Ordering::SeqCst);
        unsafe { libc::kill(libc::getpid(), libc::SIGTERM) };
    });
    Ok(())
}

// ---- waiting for changes ----

/// Sleeps until the thread's journal or live text changes, its worker exits, Ctrl-C is pressed or
/// standard output is closed.
struct Waiter {
    queue: Queue,
    /// Watched files have to stay open.
    _journal: File,
    live: Option<File>,
    worker: Option<libc::pid_t>,
    last_exit: Option<ProcessExit>,
}

impl Waiter {
    /// Prepare the watcher for a thread's journal.
    fn new(dir: &Path) -> Result<Self, String> {
        let mut queue = Queue::new()?;
        let journal = plain_file(&dir.join(journal::FILE), OpenOptions::new().read(true))
            .map_err(|e| format!("follow the thread: {e}"))?;
        queue.file(&journal)?;
        queue.signals()?;
        let pipe = unsafe {
            let mut metadata: libc::stat = std::mem::zeroed();
            libc::fstat(1, &mut metadata) == 0 && metadata.st_mode & libc::S_IFMT == libc::S_IFIFO
        };
        if pipe {
            queue.output()?;
        }
        Ok(Self {
            queue,
            _journal: journal,
            live: None,
            worker: None,
            last_exit: None,
        })
    }

    /// Watch files and processes that appeared since the last call.
    fn update_watches(&mut self, dir: &Path) -> Result<(), String> {
        if self.live.is_none() {
            self.live = own_file(&dir.join(LIVE), OpenOptions::new().read(true)).ok();
            if let Some(f) = &self.live {
                self.queue.file(f)?;
            }
        }
        // Following does not require the process ID. Without it, `wait` uses a timeout.
        let worker = worker(dir).unwrap_or(None);
        if worker != self.worker {
            if self.worker.is_some() && worker.is_none() {
                // Drain any queued `NOTE_EXITSTATUS` before clearing `self.worker`.
                self.drain_exit();
            }
            if worker.is_some() {
                // A new worker started; never carry an earlier worker's exit status forward.
                self.last_exit = None;
            }
            // If the process has already exited, no event will be reported, so clear `self.worker`
            // and let the fallback timeout re-check.
            self.worker = match worker {
                Some(pid) if self.queue.process(pid) == Ok(true) => Some(pid),
                _ => None,
            };
        }
        Ok(())
    }

    /// Remember the exit status of a watched process.
    fn record_reasons(&mut self, reasons: &[WakeReason]) {
        for reason in reasons {
            if let WakeReason::ProcessExited(Some(exit)) = reason {
                self.last_exit = Some(*exit);
            }
        }
    }

    /// Perform one non-blocking poll to collect any `NOTE_EXITSTATUS` event already queued in
    /// `kqueue`.
    fn drain_exit(&mut self) {
        if self.last_exit.is_none() {
            if let Ok(reasons) = self.queue.wait(Some(Duration::ZERO)) {
                self.record_reasons(&reasons);
            }
        }
    }

    /// Returns `false` if standard output was closed.
    fn wait(&mut self) -> Result<bool, String> {
        // Without a process to watch, its exit would not be noticed.
        let timeout = self.worker.is_none().then_some(Duration::from_secs(1));
        let reasons = self.queue.wait(timeout)?;
        self.record_reasons(&reasons);
        Ok(!reasons.contains(&WakeReason::OutputClosed))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn in_process_worker_checks_preserve_posix_fcntl_lock() {
        let dir = std::env::temp_dir().join(format!(
            "skein-fcntl-lock-test-{}",
            crate::durability::random_hex().unwrap()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let held = attend(&dir).unwrap();
        let own_pid = std::process::id() as libc::pid_t;

        // Calling worker(), at_work(), reads_notes(), or re-entrant attend() from the locking
        // process must not open/close `live` or drop the POSIX fcntl lock.
        assert_eq!(worker(&dir).unwrap(), Some(own_pid));
        assert!(at_work(&dir).unwrap());
        assert!(reads_notes(&dir));
        assert_eq!(attend(&dir).unwrap_err(), journal::OTHER_WRITER);

        // Verify from a separate child process that the OS still sees our exclusive lock.
        let live_path = dir.join(LIVE);
        let child_can_lock = || {
            std::process::Command::new("/usr/bin/python3")
                .args([
                    "-c",
                    "import fcntl, os, sys; fd = os.open(sys.argv[1], os.O_RDWR); \
                     fcntl.lockf(fd, fcntl.LOCK_EX | fcntl.LOCK_NB)",
                ])
                .arg(&live_path)
                .stderr(std::process::Stdio::null())
                .status()
                .unwrap()
                .success()
        };
        assert!(
            !child_can_lock(),
            "child process unexpectedly acquired fcntl lock after in-process checks"
        );

        drop(held);
        assert_eq!(worker(&dir).unwrap(), None);

        // `attend_briefly()` must report `reads_notes() == false` while holding the OS lock.
        let brief = attend_briefly(&dir).unwrap();
        assert_eq!(worker(&dir).unwrap(), Some(own_pid));
        assert!(!reads_notes(&dir));
        assert!(!child_can_lock());
        drop(brief);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
