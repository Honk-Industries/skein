//! Cancellation by signals, and requests that can be abandoned when they are canceled.

use crate::credential::begun;
use crate::events::plain;
use crate::follow::Live;
use crate::money::PicoUsd;
use crate::provider::{dispatch, unknown_cost, Api, ModelReply, ReplyStatus};
use crate::run::RunConfig;
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};
use std::time::{Duration, Instant};

static CANCEL_REQUESTED: AtomicBool = AtomicBool::new(false);
/// Whether the signal handler has already seen a signal, for the second Ctrl-C rule.
static HANDLER_SEEN: AtomicBool = AtomicBool::new(false);
/// Both ends of a pipe used to interrupt waiting for a response. The pipe is created once and never
/// closed, so that a late signal cannot write to a different file.
static WAKE: [AtomicI32; 2] = [AtomicI32::new(-1), AtomicI32::new(-1)];
/// Dedicated pipe written only on SIGINT/SIGTERM cancellation so callers (such as DNS-SD `poll`)
/// never wake spuriously on normal thread-completion `wake()` events.
#[cfg(target_os = "macos")]
static CANCEL_PIPE: [AtomicI32; 2] = [AtomicI32::new(-1), AtomicI32::new(-1)];

/// Wake anyone waiting for events.
pub(crate) fn wake() {
    let fd = WAKE[1].load(Ordering::SeqCst);
    if fd >= 0 {
        unsafe { libc::write(fd, b"!".as_ptr().cast(), 1) };
    }
}

/// Read end of a cancel-only pipe that becomes readable only when `SIGINT`/`SIGTERM` is received.
#[cfg(target_os = "macos")]
pub(crate) fn cancel_fd() -> libc::c_int {
    let _ = init_pipe(&CANCEL_PIPE);
    CANCEL_PIPE[0].load(Ordering::SeqCst)
}

/// The first signal requests cancellation at the next safe point. A second Ctrl-C terminates the
/// process immediately, and the result of the interrupted step is then recorded as unknown.
/// Repeated SIGTERM has no additional effect, because it can be sent by two windows that stop the
/// same thread.
extern "C" fn handle_cancel_signal(sig: libc::c_int) {
    if HANDLER_SEEN.swap(true, Ordering::SeqCst) && sig == libc::SIGINT {
        unsafe { libc::_exit(128 + sig) };
    }
    request_cancellation();
}

fn notify_cancellation() {
    #[cfg(target_os = "macos")]
    {
        let fd = CANCEL_PIPE[1].load(Ordering::SeqCst);
        if fd >= 0 {
            unsafe { libc::write(fd, b"!".as_ptr().cast(), 1) };
        }
    }
    wake();
}

/// Record a cancellation request. Both the signal handler and kqueue signal watchers call this;
/// either event source is sufficient, and repeated calls are harmless.
pub(crate) fn request_cancellation() {
    CANCEL_REQUESTED.store(true, Ordering::SeqCst);
    notify_cancellation();
}

/// Install handlers for SIGINT and SIGTERM. SA_RESTART allows journal writes in progress to finish.
pub fn install_signal_handlers() {
    unsafe {
        let mut sa: libc::sigaction = std::mem::zeroed();
        sa.sa_sigaction = handle_cancel_signal as *const () as usize;
        sa.sa_flags = libc::SA_RESTART;
        libc::sigemptyset(&mut sa.sa_mask);
        let _ = libc::sigaction(libc::SIGINT, &sa, std::ptr::null_mut());
        let _ = libc::sigaction(libc::SIGTERM, &sa, std::ptr::null_mut());
    }
}

/// Whether a signal asked for cancellation.
pub fn is_cancelled() -> bool {
    CANCEL_REQUESTED.load(Ordering::SeqCst)
}

/// Create a non-blocking `FD_CLOEXEC` self-pipe once if it does not exist yet.
fn init_pipe(pair: &[AtomicI32; 2]) -> Result<(), String> {
    if pair[0].load(Ordering::SeqCst) >= 0 {
        return Ok(());
    }
    let mut fds = [0; 2];
    if unsafe { libc::pipe(fds.as_mut_ptr()) } != 0 {
        return Err(format!(
            "failed to create a pipe: {}",
            std::io::Error::last_os_error()
        ));
    }
    for fd in fds {
        unsafe {
            libc::fcntl(fd, libc::F_SETFD, libc::FD_CLOEXEC);
            libc::fcntl(fd, libc::F_SETFL, libc::O_NONBLOCK);
        }
    }
    if pair[0]
        .compare_exchange(-1, fds[0], Ordering::SeqCst, Ordering::SeqCst)
        .is_ok()
    {
        pair[1].store(fds[1], Ordering::SeqCst);
    } else {
        unsafe {
            libc::close(fds[0]);
            libc::close(fds[1]);
        }
    }
    Ok(())
}

/// Create the pipe if it does not exist yet.
fn prepare() -> Result<(), String> {
    init_pipe(&WAKE)
}

/// Wait up to `ms` milliseconds for a wake-up, then clear the pipe.
fn wait(ms: libc::c_int) {
    let fd = WAKE[0].load(Ordering::SeqCst);
    let mut poll = libc::pollfd {
        fd,
        events: libc::POLLIN,
        revents: 0,
    };
    unsafe {
        libc::poll(&mut poll, 1, ms);
        let mut taken = [0u8; 16];
        libc::read(fd, taken.as_mut_ptr().cast(), taken.len());
    }
}

/// Sleep until woken, including by a signal, or until the time has elapsed. Callers have to check
/// their condition first, because events before the pipe was created do not wake the process.
pub(crate) fn sleep(longest: Duration) -> Result<(), String> {
    if WAKE[0].load(Ordering::SeqCst) < 0 {
        return prepare();
    }
    wait(longest.as_millis().clamp(1, 60_000) as libc::c_int);
    Ok(())
}

/// Run a function in a separate thread, and wait for it until the time limit is reached or the user
/// cancels. In that case, it continues to run and its result is discarded.
pub(crate) fn run_cancellable<T: Send + 'static>(
    work: impl FnOnce() -> T + Send + 'static,
    longest: Duration,
) -> Result<T, String> {
    prepare()?;
    let until = Instant::now() + longest;
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(work());
        wake();
    });
    loop {
        match rx.try_recv() {
            Ok(done) => return Ok(done),
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                return Err("the operation ended without a result".into())
            }
            Err(_) if is_cancelled() => return Err("stopped_by_owner: you stopped it".into()),
            Err(_) => {}
        }
        let left = until.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Err("timed_out: stopped at its time limit".into());
        }
        sleep(left)?;
    }
}

/// Send a request and wait for the response. If the user cancels, the rest of the response is not
/// awaited: the part received so far is kept, and the request counts as sent.
pub(crate) fn send_cancellable(
    cfg: &RunConfig,
    api_key: Option<&str>,
    session: &str,
    body: Vec<u8>,
    sane: Option<PicoUsd>,
    timeout: Duration,
    mut live: Live,
) -> ModelReply {
    // The request has just been recorded, which takes some time, so check for cancellation again.
    if is_cancelled() {
        return ModelReply::not_sent(
            "stopped_by_owner: you stopped it before anything was sent".to_string(),
        );
    }
    if let Err(e) = prepare() {
        return ModelReply::not_sent(format!("nothing was sent: {e}"));
    }
    let (so_far, reasoning) = (live.text(), live.reasoning());
    let (tx, rx) = std::sync::mpsc::channel();
    let (route, key, session) = (
        cfg.route.clone(),
        api_key.map(str::to_string),
        session.to_string(),
    );
    std::thread::spawn(move || {
        let _ = tx.send(dispatch(
            &route,
            key.as_deref(),
            &session,
            &body,
            sane,
            timeout,
            &mut |l| live.process_line(l),
        ));
        wake();
    });
    loop {
        match rx.try_recv() {
            Ok(reply) => return reply,
            Err(std::sync::mpsc::TryRecvError::Empty) => {}
            Err(e) => {
                let error = format!("failed to read the response: {e}");
                return ModelReply::without_reply(
                    ReplyStatus::NoReply,
                    unknown_cost(Api::of(&cfg.route), &error),
                    error,
                );
            }
        }
        if is_cancelled() {
            let error = "stopped_by_owner: you stopped it while the response was being received"
                .to_string();
            let mut reply = ModelReply::without_reply(
                ReplyStatus::Incomplete,
                unknown_cost(Api::of(&cfg.route), plain(&error)),
                error,
            );
            reply.text = so_far.lock().map(|t| t.clone()).unwrap_or_default();
            // The response may have been interrupted in the middle of the key.
            let safe_length = |text: &str| match api_key.filter(|k| !k.is_empty()) {
                Some(key) if text.contains(key) => 0,
                Some(key) => text.len() - begun(text, key),
                None => text.len(),
            };
            reply.text.truncate(safe_length(&reply.text));
            if let Ok(reasoning) = reasoning.lock() {
                let length = safe_length(&reasoning.text);
                reply.items.extend(reasoning.interrupted(length));
            }
            return reply;
        }
        wait(-1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // DESIGN.md WORK-02
    #[test]
    fn watched_signal_marks_cancellation_without_handler() {
        if std::env::var_os("SKEIN_INTERRUPT_TEST_CHILD").is_none() {
            let exe = std::env::current_exe().expect("current test binary");
            let out = std::process::Command::new(exe)
                .args([
                    "--exact",
                    "interrupt::tests::watched_signal_marks_cancellation_without_handler",
                    "--nocapture",
                ])
                .env("SKEIN_INTERRUPT_TEST_CHILD", "1")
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
        request_cancellation();
        assert!(is_cancelled());
    }
}
