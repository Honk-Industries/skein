//! Terminal handling: raw mode, which is always restored, keyboard input, the alternate screen, and
//! a small area below the terminal's scrollback that is updated in place. Uses only libc and
//! no timers.

use crate::text::{fit, row_width, Row, TextStyle};
use std::collections::VecDeque;
use std::io::Write;
use std::os::fd::RawFd;
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};

// Process-wide terminal state: only one `Term` instance exists per process. `SAVED` is written once
// during `Term::open` before raw mode or panic/signal hooks are installed, and read on shutdown or
// panic. `on_signal` performs only async-signal-safe atomic stores and a single-byte
// self-pipe write.
static PIPE: AtomicI32 = AtomicI32::new(-1);
static RESIZED: AtomicBool = AtomicBool::new(false);
static WAKE_PENDING: AtomicBool = AtomicBool::new(false);
static ENDED: AtomicBool = AtomicBool::new(false);
static mut SAVED: Option<libc::termios> = None;

/// Disable bracketed paste, show the cursor, reset key modes and end a synchronized update.
const UNDO: &str = "\x1b[?2026l\x1b[?2004l\x1b[?25h\x1b[0m";

extern "C" fn on_signal(sig: libc::c_int) {
    if sig == libc::SIGWINCH {
        RESIZED.store(true, Ordering::SeqCst);
    } else {
        ENDED.store(true, Ordering::SeqCst);
    }
    unsafe { libc::write(PIPE.load(Ordering::SeqCst), b"!".as_ptr().cast(), 1) };
}

/// Called from another thread when there is new data. Repeated calls have no effect until the first
/// has been processed, because the pipe could otherwise fill up.
pub fn request_wake() {
    if !WAKE_PENDING.swap(true, Ordering::SeqCst) {
        unsafe { libc::write(PIPE.load(Ordering::SeqCst), b"!".as_ptr().cast(), 1) };
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Key {
    Text(String),
    Paste(String),
    Enter,
    NewLine,
    Tab,
    BackTab,
    Esc,
    Up,
    Down,
    Left,
    Right,
    Home,
    End,
    PageUp,
    PageDown,
    Backspace,
    Delete,
    /// Word movement, as in a shell.
    WordLeft,
    WordRight,
    CutWordLeft,
    CutWordRight,
    Ctrl(char),
    Alt(char),
}

pub enum Wake {
    Key(Key),
    Resize,
    /// The state has changed, because of this or another process.
    World,
    Time,
    End,
}

pub struct Term {
    pub look: TextStyle,
    pub w: usize,
    pub h: usize,
    alt: bool,
    /// The alternate screen as last drawn.
    shown: Vec<String>,
    /// The widths of the updated rows on the screen, and the row that contains the cursor.
    live: Vec<usize>,
    live_text: Vec<String>,
    live_at: usize,
    cursor: (usize, usize),
    /// The number of screen rows above the updated ones, if known. It determines the space needed
    /// to keep the input line at the bottom.
    above: Option<usize>,
    /// Requests for the cursor position that have no reply yet: the row of the cursor within the
    /// updated rows, or `None` if they have moved since.
    position_requests: VecDeque<Option<usize>>,
    /// Whether the window was resized since the position was last known.
    was_resized: bool,
    /// After resizing, the printed lines are no longer visible, only the updated rows.
    pub content_hidden: bool,
    input: Vec<u8>,
    pasting: Option<Vec<u8>>,
    pipe: RawFd,
    watch: RawFd,
    out: String,
    #[cfg(test)]
    pub(crate) captured: String,
    /// The number of keys in the last read. Manual typing produces one at a time.
    taken: usize,
    pub burst: bool,
    open: bool,
}

fn raw(on: bool) {
    unsafe {
        let saved = &raw const SAVED;
        let Some(old) = (*saved).as_ref() else { return };
        let mut settings = *old;
        if on {
            libc::cfmakeraw(&mut settings);
            settings.c_oflag |= libc::OPOST | libc::ONLCR;
        }
        libc::tcsetattr(0, libc::TCSADRAIN, &settings);
    }
}

fn write(text: &str) {
    let mut output = std::io::stdout().lock();
    let _ = output.write_all(text.as_bytes());
    let _ = output.flush();
}

impl Term {
    pub fn open(log: Option<&Path>) -> Result<Self, String> {
        unsafe {
            if libc::isatty(0) == 0 || libc::isatty(1) == 0 {
                return Err("the application requires a terminal".into());
            }
            let mut settings: libc::termios = std::mem::zeroed();
            if libc::tcgetattr(0, &mut settings) != 0 {
                return Err("failed to read the terminal settings".into());
            }
            SAVED = Some(settings);
            let mut descriptors = [0; 2];
            if libc::pipe(descriptors.as_mut_ptr()) != 0 {
                return Err("failed to create a pipe".into());
            }
            for descriptor in descriptors {
                libc::fcntl(descriptor, libc::F_SETFL, libc::O_NONBLOCK);
                libc::fcntl(descriptor, libc::F_SETFD, libc::FD_CLOEXEC);
            }
            PIPE.store(descriptors[1], Ordering::SeqCst);
            for sig in [libc::SIGWINCH, libc::SIGTERM, libc::SIGHUP, libc::SIGINT] {
                let mut sa: libc::sigaction = std::mem::zeroed();
                sa.sa_sigaction = on_signal as extern "C" fn(libc::c_int) as usize;
                libc::sigaction(sig, &sa, std::ptr::null_mut());
            }
            let hook = std::panic::take_hook();
            std::panic::set_hook(Box::new(move |p| {
                write(&format!("\x1b[?1049l{UNDO}\r\n"));
                raw(false);
                hook(p);
            }));
            let keep_screen = std::env::var_os("SKEIN_KEEP_SCREEN").is_some();
            let mut term = Self {
                look: TextStyle::detect(true),
                w: 80,
                h: 24,
                alt: false,
                shown: Vec::new(),
                live: Vec::new(),
                live_text: Vec::new(),
                live_at: 0,
                cursor: (0, 0),
                above: if keep_screen { None } else { Some(0) },
                position_requests: VecDeque::new(),
                was_resized: false,
                content_hidden: false,
                input: Vec::new(),
                pasting: None,
                pipe: descriptors[0],
                watch: log.map_or(Ok(-1), watch)?,
                out: String::new(),
                #[cfg(test)]
                captured: String::new(),
                taken: 0,
                burst: false,
                open: true,
            };
            term.measure();
            raw(true);
            term.typed_ahead();
            if keep_screen {
                write("\x1b[?2004h");
            } else {
                // Clear the visible viewport (without erasing prior scrollback) and home the cursor
                // so Skein starts at the top row and fills the screen instead of starting below
                // prior shell output.
                write("\x1b[2J\x1b[H\x1b[?2004h");
            }
            Ok(term)
        }
    }

    fn measure(&mut self) {
        unsafe {
            let mut ws: libc::winsize = std::mem::zeroed();
            if libc::ioctl(1, libc::TIOCGWINSZ, &mut ws) == 0 && ws.ws_col > 0 {
                self.w = ws.ws_col as usize;
                self.h = (ws.ws_row as usize).max(4);
            }
        }
    }

    /// Restore the terminal cleanly. Ordering matters: leave the alternate screen and erase the
    /// live area while still in raw mode, flush `UNDO`, and drain pending cursor-position replies
    /// (`\x1b[6n]`) *before* calling `raw(false)`, otherwise late DSR replies would echo into the
    /// user's shell.
    pub fn close(&mut self) {
        if !std::mem::take(&mut self.open) {
            return;
        }
        self.leave_alt();
        self.erase_live();
        self.out += UNDO;
        self.flush();
        self.await_position();
        raw(false);
    }

    /// Ctrl-Z: suspend the process until the shell resumes it.
    pub fn suspend(&mut self) {
        self.suspend_for(|| unsafe { libc::raise(libc::SIGSTOP) });
    }

    /// Restore the terminal while another program uses it.
    pub fn suspend_for<T>(&mut self, other: impl FnOnce() -> T) -> T {
        let alt = self.alt;
        self.close();
        let out = other();
        self.open = true;
        raw(true);
        self.typed_ahead();
        self.measure();
        self.moved();
        self.out += "\x1b[?2004h";
        if alt {
            self.enter_alt();
        }
        self.flush();
        out
    }

    /// Wait briefly for outstanding replies of the terminal, so that they do not appear in the
    /// shell. Other input is kept for the application.
    fn await_position(&mut self) {
        while !self.position_requests.is_empty() {
            let mut poll = libc::pollfd {
                fd: 0,
                events: libc::POLLIN,
                revents: 0,
            };
            if unsafe { libc::poll(&raw mut poll, 1, 100) } < 1 {
                return;
            }
            let mut buf = [0u8; 256];
            let count = unsafe { libc::read(0, buf.as_mut_ptr().cast(), buf.len()) };
            if count <= 0 {
                return;
            }
            take_position_replies(
                &buf[..count as usize],
                &mut self.position_requests,
                &mut self.input,
            );
        }
    }

    /// The position of the updated rows on the screen is no longer known.
    fn moved(&mut self) {
        self.above = None;
        for request in &mut self.position_requests {
            *request = None;
        }
    }

    /// The terminal reported the row of the cursor, counted from 1.
    fn position_received(&mut self, row: usize) {
        if let Some(Some(at)) = self.position_requests.pop_front() {
            self.above = Some(row.saturating_sub(1 + at));
            self.content_hidden = self.was_resized && self.above == Some(0);
            self.was_resized = false;
        }
    }

    /// Process input typed before raw mode was enabled. In this input, Enter is a line feed, which
    /// corresponds to Ctrl-J here. Multiple lines are treated as pasted text and not
    /// sent automatically.
    fn typed_ahead(&mut self) {
        let mut poll = libc::pollfd {
            fd: 0,
            events: libc::POLLIN,
            revents: 0,
        };
        if unsafe { libc::poll(&raw mut poll, 1, 0) } < 1 {
            return;
        }
        let mut buf = [0u8; 4096];
        let count = unsafe { libc::read(0, buf.as_mut_ptr().cast(), buf.len()) };
        let typed = &mut buf[..count.max(0) as usize];
        if typed
            .iter()
            .position(|byte| *byte == b'\n')
            .is_some_and(|index| index + 1 == typed.len())
        {
            typed[count as usize - 1] = b'\r';
        }
        self.input.extend_from_slice(typed);
    }

    pub fn flush(&mut self) {
        if !self.out.is_empty() {
            if self.pipe >= 0 {
                write(&self.out);
            } else {
                #[cfg(test)]
                self.captured.push_str(&self.out);
            }
            self.out.clear();
        }
    }

    #[cfg(test)]
    pub(crate) fn headless(w: usize, h: usize) -> Self {
        Self {
            look: TextStyle::detect(false),
            w,
            h,
            alt: false,
            shown: Vec::new(),
            live: Vec::new(),
            live_text: Vec::new(),
            live_at: 0,
            cursor: (0, 0),
            above: Some(0),
            position_requests: VecDeque::new(),
            was_resized: false,
            content_hidden: false,
            input: Vec::new(),
            pasting: None,
            pipe: -1,
            watch: -1,
            out: String::new(),
            captured: String::new(),
            taken: 0,
            burst: false,
            open: false,
        }
    }

    #[cfg(test)]
    pub(crate) fn set_size(&mut self, w: usize, h: usize) {
        self.w = w;
        self.h = h;
        self.shown.clear();
        self.live.clear();
        self.live_text.clear();
        self.live_at = 0;
        self.was_resized = true;
    }

    #[cfg(test)]
    pub(crate) fn is_alt(&self) -> bool {
        self.alt
    }

    #[cfg(test)]
    pub(crate) fn screen_text(&self) -> String {
        let rows = if self.alt {
            &self.shown
        } else {
            &self.live_text
        };
        rows.iter()
            .map(|r| strip_sgr(r))
            .collect::<Vec<_>>()
            .join("\n")
    }

    pub fn bell(&mut self) {
        self.out.push('\x07');
    }

    pub fn title(&mut self, text: &str) {
        self.out += &format!("\x1b]2;{text}\x07");
    }

    // ---- waiting ----

    /// Sleep until an event occurs. `ms`: the time until the next scheduled one.
    pub fn wait(&mut self, ms: Option<u64>) -> Wake {
        let known = self.above;
        loop {
            if let Some(k) = self.take_key(false) {
                self.taken += 1;
                self.burst = self.taken > 1;
                return Wake::Key(k);
            }
            if self.above != known {
                return Wake::Time;
            }
            if ENDED.load(Ordering::SeqCst) {
                return Wake::End;
            }
            if RESIZED.swap(false, Ordering::SeqCst) {
                return Wake::Resize;
            }
            if WAKE_PENDING.swap(false, Ordering::SeqCst) {
                return Wake::World;
            }
            // A single escape byte is a key press only if no other bytes follow shortly.
            let unfinished = !self.input.is_empty();
            let timeout = if unfinished {
                40
            } else {
                ms.map_or(-1, |milliseconds| milliseconds.min(i32::MAX as u64) as i32)
            };
            let mut polls = [0, self.pipe, self.watch].map(|fd| libc::pollfd {
                fd,
                events: libc::POLLIN,
                revents: 0,
            });
            let count = unsafe { libc::poll(polls.as_mut_ptr(), 3, timeout) };
            if count < 0 {
                continue;
            }
            if count == 0 {
                match unfinished {
                    true => match self.take_key(true) {
                        Some(key) => return Wake::Key(key),
                        None => continue,
                    },
                    false => return Wake::Time,
                }
            }
            let mut buf = [0u8; 4096];
            if polls[1].revents != 0 {
                unsafe { libc::read(self.pipe, buf.as_mut_ptr().cast(), 64) };
            }
            if polls[0].revents != 0 {
                let count = unsafe { libc::read(0, buf.as_mut_ptr().cast(), buf.len()) };
                if count <= 0 {
                    return Wake::End;
                }
                self.input.extend_from_slice(&buf[..count as usize]);
                self.taken = 0;
                continue;
            }
            if polls[2].revents != 0 {
                drain(self.watch);
                return Wake::World;
            }
        }
    }

    fn take_key(&mut self, give_up: bool) -> Option<Key> {
        const STOP: &[u8] = b"\x1b[201~";
        if let Some(mut got) = self.pasting.take() {
            let scanned = got.len();
            got.append(&mut self.input);
            // The old buffer had no complete terminator, so a new one starts in the overlap or in
            // the bytes appended since the last scan.
            let from = scanned.saturating_sub(STOP.len() - 1);
            let found = got
                .get(from..)
                .and_then(|tail| tail.windows(STOP.len()).position(|window| window == STOP))
                .map(|offset| from + offset);
            if let Some(index) = found {
                self.input = got.split_off(index + STOP.len());
                got.truncate(index);
                let text = String::from_utf8_lossy(&got)
                    .replace("\r\n", "\n")
                    .replace('\r', "\n");
                return Some(Key::Paste(text));
            }
            self.pasting = Some(got);
            return None;
        }
        let byte = *self.input.first()?;
        let (key, used) = match byte {
            b'\r' => (Some(Key::Enter), 1),
            b'\n' => (Some(Key::NewLine), 1),
            b'\t' => (Some(Key::Tab), 1),
            0x7f | 0x08 => (Some(Key::Backspace), 1),
            0x1b => match self.escape(give_up) {
                Some(escape_result) => escape_result,
                None if self.pasting.is_some() => return self.take_key(false),
                None => return None,
            },
            0..=0x1f => (Some(Key::Ctrl((byte + 0x60) as char)), 1),
            _ => {
                let end = self
                    .input
                    .iter()
                    .position(|byte| *byte < 0x20 || *byte == 0x7f)
                    .unwrap_or(self.input.len());
                match std::str::from_utf8(&self.input[..end]) {
                    Ok(text) => (Some(Key::Text(text.to_string())), end),
                    Err(error) if error.valid_up_to() > 0 => {
                        let count = error.valid_up_to();
                        (
                            Some(Key::Text(
                                String::from_utf8_lossy(&self.input[..count]).into_owned(),
                            )),
                            count,
                        )
                    }
                    // The rest of the character has not arrived yet.
                    Err(error) if error.error_len().is_none() && !give_up => return None,
                    Err(_) => (None, 1),
                }
            }
        };
        self.input.drain(..used);
        key.or_else(|| self.take_key(give_up))
    }

    fn escape(&mut self, give_up: bool) -> Option<(Option<Key>, usize)> {
        let input = &self.input;
        if input.len() == 1 {
            return give_up.then_some((Some(Key::Esc), 1));
        }
        match input[1] {
            b'\r' | b'\n' => Some((Some(Key::NewLine), 2)),
            0x1b => Some((Some(Key::Esc), 1)),
            b'[' | b'O' => {
                let end = input[2..].iter().position(|b| (0x40..=0x7e).contains(b));
                let Some(end) = end.map(|e| e + 2) else {
                    return give_up.then_some((None, input.len()));
                };
                let key = match (&input[2..end], input[end]) {
                    (b"200", b'~') => {
                        self.input.drain(..=end);
                        self.pasting = Some(Vec::new());
                        return None;
                    }
                    // Modified Enter via Kitty CSI-u or xterm modifyOtherKeys inserts a newline.
                    (b"13;2" | b"13;3" | b"13;5", b'u')
                    | (b"27;2;13" | b"27;3;13" | b"27;5;13", b'~') => Some(Key::NewLine),
                    // With Alt or Ctrl.
                    (b"1;3" | b"1;5", b'D') => Some(Key::WordLeft),
                    (b"1;3" | b"1;5", b'C') => Some(Key::WordRight),
                    (_, b'A') => Some(Key::Up),
                    (_, b'B') => Some(Key::Down),
                    (_, b'C') => Some(Key::Right),
                    (_, b'D') => Some(Key::Left),
                    (_, b'Z') => Some(Key::BackTab),
                    (_, b'H') | (b"1" | b"7", b'~') => Some(Key::Home),
                    (_, b'F') | (b"4" | b"8", b'~') => Some(Key::End),
                    (b"3", b'~') => Some(Key::Delete),
                    (b"5", b'~') => Some(Key::PageUp),
                    (b"6", b'~') => Some(Key::PageDown),
                    (at, b'R') if !self.position_requests.is_empty() => {
                        let row = std::str::from_utf8(at)
                            .ok()
                            .and_then(|text| text.split_once(';'));
                        let row = row.and_then(|(row, _)| row.parse().ok());
                        self.position_received(row.unwrap_or(1));
                        None
                    }
                    _ => None,
                };
                Some((key, end + 1))
            }
            b'b' => Some((Some(Key::WordLeft), 2)),
            b'f' => Some((Some(Key::WordRight), 2)),
            b'd' => Some((Some(Key::CutWordRight), 2)),
            b'm' => Some((Some(Key::Alt('m')), 2)),
            b'e' => Some((Some(Key::Alt('e')), 2)),
            b'r' => Some((Some(Key::Alt('r')), 2)),
            0x7f | 0x08 => Some((Some(Key::CutWordLeft), 2)),
            // Alt with a different letter is not used.
            _ => Some((None, 2)),
        }
    }

    pub fn resized(&mut self) {
        // While the user drags the edge of the window, its size changes many times.
        for _ in 0..20 {
            std::thread::sleep(std::time::Duration::from_millis(60));
            if !RESIZED.swap(false, Ordering::SeqCst) {
                break;
            }
        }
        let old = self.w;
        self.measure();
        self.moved();
        self.was_resized = true;
        self.shown.clear();
        if self.alt {
            self.out += "\x1b[2J";
        } else if self.w != old && !self.live.is_empty() {
            // The terminal has already rewrapped the previous rows. Move up by the number of rows
            // they occupy now.
            let rows = |n: usize| n.max(1).div_ceil(self.w);
            let above: usize = self.live[..self.cursor.0].iter().map(|&n| rows(n)).sum();
            self.live_at = above + self.cursor.1 / self.w;
            self.live_text.clear();
        }
    }

    // ---- alternate screen ----

    pub fn enter_alt(&mut self) {
        if !self.alt {
            self.erase_live();
            self.out += "\x1b[?1049h\x1b[2J";
            self.alt = true;
            self.shown.clear();
        }
    }

    pub fn leave_alt(&mut self) {
        if self.alt {
            self.out += "\x1b[?1049l";
            self.alt = false;
            self.shown.clear();
        }
    }

    /// Draw only the lines that have changed.
    pub fn draw(&mut self, rows: &[Row], cursor: (usize, usize)) {
        self.enter_alt();
        let new: Vec<String> = (0..self.h)
            .map(|i| {
                rows.get(i)
                    .map_or(String::new(), |r| self.look.paint(&fit(r, self.w)))
            })
            .collect();
        // Nothing visible has changed.
        if self.shown == new && self.cursor == cursor {
            self.flush();
            return;
        }
        self.out += "\x1b[?2026h\x1b[?25l";
        for (i, line) in new.iter().enumerate() {
            if self.shown.get(i) != Some(line) {
                self.out += &format!("\x1b[{};1H\x1b[2K{line}", i + 1);
            }
        }
        self.shown = new;
        self.cursor = cursor;
        self.out += &format!(
            "\x1b[{};{}H\x1b[?25h\x1b[?2026l",
            cursor.0 + 1,
            cursor.1 + 1
        );
        self.flush();
    }

    // ---- below the scrollback ----

    fn go_to_live_top(&mut self) {
        if self.live_at > 0 {
            self.out += &format!("\x1b[{}A", self.live_at);
        }
        self.out.push('\r');
    }

    pub fn erase_live(&mut self) {
        if !self.live.is_empty() {
            self.go_to_live_top();
            // If the first output is in the top left corner, tmux interprets it as clearing the
            // screen and saves a copy.
            self.out += " \x1b[J\r\x1b[K";
            self.live.clear();
            self.live_text.clear();
            self.live_at = 0;
        }
    }

    /// Append completed lines to the scrollback permanently and redraw the updated rows below them.
    /// The last `bottom` rows are placed at the bottom of the window. The space above them is part
    /// of the updated rows, so it reaches the scrollback only if the window is made smaller.
    pub fn print(
        &mut self,
        lines: &[Row],
        live: &[Row],
        bottom: usize,
        mut cursor: (usize, usize),
    ) {
        self.leave_alt();
        let mut live: Vec<Row> = live.iter().map(|r| fit(r, self.w)).collect();
        if let Some(above) = self.above {
            let used = above + lines.len() + live.len();
            let space = self.h.saturating_sub(used);
            let at = live.len().saturating_sub(bottom);
            live.splice(at..at, std::iter::repeat_n(Row::new(), space));
            if cursor.0 >= at {
                cursor.0 += space;
            }
            // If there is not enough space, the terminal scrolls.
            self.above = Some(self.h.saturating_sub(live.len()).min(above + lines.len()));
        }
        let text: Vec<String> = live.iter().map(|row| self.look.paint(row)).collect();
        if lines.is_empty() && text == self.live_text && cursor == self.cursor {
            self.flush();
            return;
        }
        // Wrap redraws in synchronized-update (DEC 2026) with the cursor hidden; if lines are
        // appended or the live height changed, invalidate any in-flight DSR (`\x1b[6n]`) queries
        // before moving the cursor so stale replies cannot miscompute `above`.
        self.out += "\x1b[?2026h\x1b[?25l";
        if lines.is_empty() && self.live_text.len() == text.len() {
            // The layout is unchanged, so update only rows that have changed.
            self.go_to_live_top();
            for (i, t) in text.iter().enumerate() {
                if i > 0 {
                    self.out += "\r\n";
                }
                if self.live_text[i] != *t {
                    self.out += &format!("\x1b[2K{t}");
                }
            }
        } else {
            // A reply to an earlier request no longer applies.
            for request in &mut self.position_requests {
                *request = None;
            }
            self.erase_live();
            for line in lines {
                let painted = self.look.paint(line);
                self.out += &painted;
                self.out += "\r\n";
            }
            self.out += &text.join("\r\n");
        }
        let cursor = (
            cursor.0.min(text.len().saturating_sub(1)),
            cursor.1.min(self.w.saturating_sub(1)),
        );
        let up = text.len().saturating_sub(1 + cursor.0);
        if up > 0 {
            self.out += &format!("\x1b[{up}A");
        }
        self.out.push('\r');
        if cursor.1 > 0 {
            self.out += &format!("\x1b[{}C", cursor.1);
        }
        self.out += "\x1b[?25h\x1b[?2026l";
        self.live = live.iter().map(row_width).collect();
        self.live_text = text;
        self.live_at = cursor.0;
        self.cursor = cursor;
        if self.above.is_none() && !self.position_requests.iter().any(Option::is_some) {
            // A terminal that never replies gets only a few requests.
            if self.position_requests.len() < 4 {
                self.out += "\x1b[6n";
                self.position_requests.push_back(Some(cursor.0));
            }
        }
        self.flush();
    }
}

/// Remove replies to cursor position requests from `received_bytes`, keeping all other
/// input unchanged.
fn take_position_replies(
    received_bytes: &[u8],
    position_requests: &mut VecDeque<Option<usize>>,
    input: &mut Vec<u8>,
) {
    let mut remaining_bytes = received_bytes;
    while let Some(escape_offset) = remaining_bytes.windows(2).position(|w| w == b"\x1b[") {
        input.extend_from_slice(&remaining_bytes[..escape_offset]);
        let bytes_after_escape = &remaining_bytes[escape_offset + 2..];
        let mut reply_end = None;
        for (offset, &byte) in bytes_after_escape.iter().enumerate() {
            if byte == b'R' {
                let body = &bytes_after_escape[..offset];
                if !body.is_empty()
                    && body.contains(&b';')
                    && body.iter().all(|b| b.is_ascii_digit() || *b == b';')
                {
                    reply_end = Some(offset);
                }
                break;
            }
            if !(byte.is_ascii_digit() || byte == b';') {
                break;
            }
        }
        if let Some(end) = reply_end {
            position_requests.pop_front();
            remaining_bytes = &bytes_after_escape[end + 1..];
        } else {
            input.extend_from_slice(b"\x1b[");
            remaining_bytes = bytes_after_escape;
        }
    }
    input.extend_from_slice(remaining_bytes);
}

/// Restore the terminal even after an error.
impl Drop for Term {
    fn drop(&mut self) {
        self.close();
    }
}

/// A descriptor that becomes readable when the file grows, without polling.
#[cfg(any(target_os = "macos", target_os = "freebsd"))]
pub fn watch(path: &Path) -> Result<RawFd, String> {
    use std::os::fd::IntoRawFd;
    let file = std::fs::File::open(path)
        .map_err(|e| format!("{}: {e}", path.display()))?
        .into_raw_fd();
    unsafe {
        let kq = libc::kqueue();
        let mut ev: libc::kevent = std::mem::zeroed();
        ev.ident = file as usize;
        ev.filter = libc::EVFILT_VNODE;
        ev.flags = libc::EV_ADD | libc::EV_CLEAR;
        ev.fflags = libc::NOTE_WRITE | libc::NOTE_EXTEND;
        if kq < 0 || libc::kevent(kq, &ev, 1, std::ptr::null_mut(), 0, std::ptr::null()) != 0 {
            return Err("failed to watch for changes".into());
        }
        Ok(kq)
    }
}

#[cfg(any(target_os = "macos", target_os = "freebsd"))]
pub fn drain(kq: RawFd) {
    unsafe {
        let mut ev: libc::kevent = std::mem::zeroed();
        let now: libc::timespec = std::mem::zeroed();
        while libc::kevent(kq, std::ptr::null(), 0, &mut ev, 1, &now) > 0 {}
    }
}

#[cfg(target_os = "linux")]
pub fn watch(path: &Path) -> Result<RawFd, String> {
    use std::os::unix::ffi::OsStrExt;
    let name = std::ffi::CString::new(path.as_os_str().as_bytes()).map_err(|e| e.to_string())?;
    unsafe {
        let fd = libc::inotify_init1(libc::IN_NONBLOCK | libc::IN_CLOEXEC);
        if fd < 0 || libc::inotify_add_watch(fd, name.as_ptr(), libc::IN_MODIFY) < 0 {
            return Err("failed to watch for changes".into());
        }
        Ok(fd)
    }
}

#[cfg(target_os = "linux")]
pub fn drain(fd: RawFd) {
    let mut buf = [0u8; 4096];
    while unsafe { libc::read(fd, buf.as_mut_ptr().cast(), buf.len()) } > 0 {}
}

#[cfg(test)]
fn strip_sgr(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == 0x1b && bytes.get(i + 1) == Some(&b'[') {
            i += 2;
            while i < bytes.len() && !(0x40..=0x7e).contains(&bytes[i]) {
                i += 1;
            }
            if i < bytes.len() {
                i += 1;
            }
            continue;
        }
        let ch = s[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn awaiting_a_cursor_reply_keeps_typed_input() {
        let mut pending = VecDeque::from([Some(0), Some(1)]);
        let mut input = b"before".to_vec();
        take_position_replies(
            b"typed\x1b[2;5R more \x1b[A\x1b[3;1Rafter",
            &mut pending,
            &mut input,
        );
        assert!(pending.is_empty());
        assert_eq!(input, b"beforetyped more \x1b[Aafter");
    }

    #[test]
    fn escape_parses_shift_enter_backtab_and_alt_shortcuts() {
        let parse = |seq: &[u8]| {
            let mut term = Term {
                look: TextStyle::detect(false),
                w: 80,
                h: 24,
                alt: false,
                shown: Vec::new(),
                live: Vec::new(),
                live_text: Vec::new(),
                live_at: 0,
                cursor: (0, 0),
                above: Some(0),
                position_requests: VecDeque::new(),
                was_resized: false,
                content_hidden: false,
                input: seq.to_vec(),
                pasting: None,
                pipe: -1,
                watch: -1,
                out: String::new(),
                #[cfg(test)]
                captured: String::new(),
                taken: 0,
                burst: false,
                open: false,
            };
            term.take_key(true)
        };
        assert_eq!(parse(b"\x1b[13;2u"), Some(Key::NewLine));
        assert_eq!(parse(b"\x1b[27;2;13~"), Some(Key::NewLine));
        assert_eq!(parse(b"\x1b\r"), Some(Key::NewLine));
        assert_eq!(parse(b"\x1b[Z"), Some(Key::BackTab));
        assert_eq!(parse(b"\x1bm"), Some(Key::Alt('m')));
        assert_eq!(parse(b"\x1be"), Some(Key::Alt('e')));
        assert_eq!(parse(b"\x1br"), Some(Key::Alt('r')));
    }

    fn test_term(input: Vec<u8>) -> Term {
        Term {
            look: TextStyle::detect(false),
            w: 80,
            h: 24,
            alt: false,
            shown: Vec::new(),
            live: Vec::new(),
            live_text: Vec::new(),
            live_at: 0,
            cursor: (0, 0),
            above: Some(0),
            position_requests: VecDeque::new(),
            was_resized: false,
            content_hidden: false,
            input,
            pasting: None,
            pipe: -1,
            watch: -1,
            out: String::new(),
            captured: String::new(),
            taken: 0,
            burst: false,
            open: false,
        }
    }

    fn reference_paste(chunks: &[Vec<u8>]) -> Option<(String, Vec<u8>)> {
        const STOP: &[u8] = b"\x1b[201~";
        let mut pasting = Some(Vec::new());
        let mut input = Vec::new();
        for chunk in chunks {
            input.extend_from_slice(chunk);
            if let Some(mut got) = pasting.take() {
                got.append(&mut input);
                if let Some(index) = got.windows(STOP.len()).position(|window| window == STOP) {
                    input = got.split_off(index + STOP.len());
                    got.truncate(index);
                    let text = String::from_utf8_lossy(&got)
                        .replace("\r\n", "\n")
                        .replace('\r', "\n");
                    return Some((text, input));
                }
                pasting = Some(got);
            }
        }
        None
    }

    fn parsed_paste(chunks: &[Vec<u8>]) -> Option<(String, Vec<u8>)> {
        let mut term = test_term(b"\x1b[200~".to_vec());
        assert_eq!(term.take_key(false), None);
        for chunk in chunks {
            term.input.extend_from_slice(chunk);
            if let Some(Key::Paste(text)) = term.take_key(false) {
                return Some((text, term.input.clone()));
            }
        }
        None
    }

    #[test]
    fn bracketed_paste_matches_full_rescan_for_split_terminators_and_invalid_utf8() {
        let contents: &[&[u8]] = &[
            b"hello",
            b"one\r\ntwo\rthree\n",
            b"a\x1b[201b",
            b"before\xff\xfeafter\xe2\x82",
            b"\x1b[201",
            &[0xff; 32],
        ];
        for content in contents {
            let mut full = content.to_vec();
            full.extend_from_slice(b"\x1b[201~");
            let mut trailing = b"\x1b[Aabc".to_vec();
            full.append(&mut trailing);
            let chunks = vec![full.clone()];
            assert_eq!(
                parsed_paste(&chunks),
                reference_paste(&chunks),
                "whole buffer content={content:?}"
            );
            for split in 0..=full.len() {
                let chunks = vec![full[..split].to_vec(), full[split..].to_vec()];
                assert_eq!(
                    parsed_paste(&chunks),
                    reference_paste(&chunks),
                    "split={split} content={content:?}"
                );
            }
            let chunks: Vec<Vec<u8>> = full.iter().map(|&byte| vec![byte]).collect();
            assert_eq!(
                parsed_paste(&chunks),
                reference_paste(&chunks),
                "byte chunks content={content:?}"
            );
        }
    }

    #[test]
    fn bracketed_paste_leaves_trailing_keys_and_parses_them_after_paste() {
        let mut term = test_term(b"\x1b[200~hi\x1b[201~\x1b[Aabc".to_vec());
        assert_eq!(term.take_key(false), Some(Key::Paste("hi".into())));
        assert_eq!(term.take_key(true), Some(Key::Up));
        assert_eq!(term.take_key(true), Some(Key::Text("abc".into())));
        let mut term = test_term(b"\x1b[200~hi\x1b[201~".to_vec());
        assert_eq!(term.take_key(false), Some(Key::Paste("hi".into())));
        term.input.extend_from_slice(b"\x1b[");
        assert_eq!(term.take_key(false), None);
        term.input.extend_from_slice(b"A");
        assert_eq!(term.take_key(true), Some(Key::Up));
    }

    #[test]
    fn bracketed_paste_handles_large_input_in_chunks() {
        let total = 256 * 1024;
        let mut term = test_term(b"\x1b[200~".to_vec());
        assert_eq!(term.take_key(false), None);
        let chunk = vec![b'a'; 4096];
        let mut written = 0;
        while written < total {
            let take = (total - written).min(chunk.len());
            term.input.extend_from_slice(&chunk[..take]);
            written += take;
            assert_eq!(term.take_key(false), None);
        }
        term.input.extend_from_slice(b"\x1b[201~");
        match term.take_key(false) {
            Some(Key::Paste(text)) => assert_eq!(text.len(), total),
            other => panic!("unexpected {other:?}"),
        }
    }
}
