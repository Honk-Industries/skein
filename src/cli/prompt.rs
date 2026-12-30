//! Interactive confirmation and secret input.

use super::error::Fail;
use super::output::write_stdout;
use super::threads::is_interactive;
use std::io::{BufRead, IsTerminal};

/// Ask for confirmation. Only an explicit yes counts, and input typed before the question was shown
/// is discarded. Without a terminal, the answer is no.
pub(crate) fn ask_to_confirm(question: &str) -> Result<bool, Fail> {
    if !is_interactive() {
        return Ok(false);
    }
    // SAFETY: `is_interactive` has established that standard input is a terminal, and `tcflush`
    // requires only an open descriptor. Its result is ignored, because input typed before the
    // question was shown is discarded whether or not the flush succeeds.
    unsafe { libc::tcflush(0, libc::TCIFLUSH) };
    write_stdout(&format!("{question} [y/N] "))?;
    let mut line = Vec::new();
    std::io::stdin()
        .lock()
        .read_until(b'\n', &mut line)
        .map_err(|e| format!("standard input: {e}"))?;
    Ok(matches!(
        line.to_ascii_lowercase().as_slice(),
        b"y\n" | b"yes\n"
    ))
}

/// Read a key from the terminal without echo, or from a pipe.
pub(crate) fn read_secret(prompt: &str) -> Result<String, Fail> {
    let mut line = String::new();
    if !std::io::stdin().is_terminal() {
        std::io::stdin()
            .read_line(&mut line)
            .map_err(|e| format!("standard input: {e}"))?;
        return Ok(line.trim().to_string());
    }
    hidden(prompt)
}

/// Read a line without echo. Ctrl-C restores the terminal settings.
#[cfg(not(target_os = "linux"))]
fn hidden(prompt: &str) -> Result<String, Fail> {
    extern "C" {
        fn readpassphrase(
            prompt: *const libc::c_char,
            buf: *mut libc::c_char,
            len: usize,
            flags: libc::c_int,
        ) -> *mut libc::c_char;
    }
    let prompt = std::ffi::CString::new(prompt).map_err(|e| e.to_string())?;
    let mut buf = vec![0u8; 1024];
    if unsafe { readpassphrase(prompt.as_ptr(), buf.as_mut_ptr().cast(), buf.len(), 0) }.is_null() {
        return Err(format!("read the key: {}", std::io::Error::last_os_error()).into());
    }
    let text = std::ffi::CStr::from_bytes_until_nul(&buf).map_err(|e| e.to_string())?;
    Ok(text
        .to_str()
        .map_err(|_| "this is not a valid key")?
        .trim()
        .to_string())
}

/// Read a line from the terminal without echo, on systems that lack `readpassphrase`. Ctrl-C ends
/// the input like Enter, and other signals are blocked until echo has been restored.
#[cfg(target_os = "linux")]
fn hidden(prompt: &str) -> Result<String, Fail> {
    let bad = |e: std::io::Error| Fail::from(format!("read the key: {e}"));
    const CTRL_C: u8 = 3;
    let (mut was, mut blocked): (libc::termios, libc::sigset_t) = unsafe { std::mem::zeroed() };
    if unsafe { libc::tcgetattr(0, &mut was) } != 0 {
        return Err(bad(std::io::Error::last_os_error()));
    }
    let mut quiet = was;
    quiet.c_lflag &= !(libc::ECHO | libc::ISIG);
    quiet.c_cc[libc::VEOL] = CTRL_C;
    let mut buf = [0u8; 1024];
    let read = unsafe {
        let mut all: libc::sigset_t = std::mem::zeroed();
        libc::sigfillset(&mut all);
        libc::sigprocmask(libc::SIG_BLOCK, &all, &mut blocked);
        let mut count = libc::tcsetattr(0, libc::TCSAFLUSH, &quiet) as isize;
        if count == 0 {
            eprint!("{prompt}");
            count = libc::read(0, buf.as_mut_ptr().cast(), buf.len());
        }
        let read = if count < 0 {
            Err(std::io::Error::last_os_error())
        } else {
            Ok(count as usize)
        };
        libc::tcsetattr(0, libc::TCSAFLUSH, &was);
        eprintln!();
        libc::sigprocmask(libc::SIG_SETMASK, &blocked, std::ptr::null_mut());
        read
    };
    let line = std::str::from_utf8(&buf[..read.map_err(bad)?])
        .map_err(|_| "this is not a valid key")?
        .trim();
    match line.bytes().any(|b| b.is_ascii_control()) {
        true => Err("nothing was saved".into()),
        false => Ok(line.to_string()),
    }
}
