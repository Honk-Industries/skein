//! One framing format for every append-only log: the journal and v1 threads.
//!
//! ```text
//! MAGIC seq [meta...] payload_len prev_sha sha\n
//! payload\n
//! END sha\n
//! ```
//!
//! `sha` covers `MAGIC|seq|[meta|...]prev_sha|payload`, so frames form a hash chain.
//! A tail that could be an interrupted append is `Torn`. Anything else is `Corrupt`.

use crate::durability::{durable_sync_dir, durable_sync_file, own_file};
use sha2::{Digest, Sha256};
use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;

/// The hash that precedes the first frame.
pub const GENESIS: &str = "0000000000000000000000000000000000000000000000000000000000000000";

/// The magic string and the metadata checks of one log format.
pub struct Layout {
    /// The word that starts each frame header.
    pub magic: &'static str,
    /// A check for each metadata field. The flag is true if the field was truncated together with
    /// the header.
    pub meta: &'static [fn(&str, bool) -> bool],
}

/// One intact frame of a log.
#[derive(Debug)]
pub struct Frame<'a> {
    /// The position in the log, starting at 1.
    pub seq: u64,
    pub meta: Vec<&'a str>,
    /// The stored bytes.
    pub payload: &'a [u8],
    /// The hash of this frame, which the next frame names as its predecessor.
    pub sha: &'a str,
}

/// How a log ends.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Tail {
    /// Every frame is intact.
    Clean,
    /// The last frame is incomplete, which an interrupted append explains.
    Torn { offset: u64, detail: String },
    /// A frame is damaged.
    Corrupt { offset: u64, detail: String },
}

/// The hash of one frame, as 64 ASCII hex bytes, computed without allocating.
fn digest_bytes(layout: &Layout, seq: u64, meta: &[&str], prev: &str, payload: &[u8]) -> [u8; 64] {
    let mut seq_buf = [0u8; 20];
    let seq_bytes = format_u64(seq, &mut seq_buf);
    let mut hasher = Sha256::new();
    hasher.update(layout.magic.as_bytes());
    hasher.update(b"|");
    hasher.update(seq_bytes);
    hasher.update(b"|");
    for part in meta {
        hasher.update(part.as_bytes());
        hasher.update(b"|");
    }
    hasher.update(prev.as_bytes());
    hasher.update(b"|");
    hasher.update(payload);
    let raw = hasher.finalize();
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = [0u8; 64];
    for (i, &b) in raw.iter().enumerate() {
        out[i * 2] = HEX[(b >> 4) as usize];
        out[i * 2 + 1] = HEX[(b & 0x0f) as usize];
    }
    out
}

/// Format the sequence number in the tail of the buffer, without allocating.
fn format_u64(mut n: u64, buf: &mut [u8; 20]) -> &[u8] {
    if n == 0 {
        buf[19] = b'0';
        return &buf[19..];
    }
    let mut i = 20;
    while n > 0 {
        i -= 1;
        buf[i] = b'0' + (n % 10) as u8;
        n /= 10;
    }
    &buf[i..]
}

fn digest(layout: &Layout, seq: u64, meta: &[&str], prev: &str, payload: &[u8]) -> String {
    let bytes = digest_bytes(layout, seq, meta, prev, payload);
    // `bytes` contains only ASCII hex characters.
    String::from_utf8(bytes.to_vec()).expect("hex is valid UTF-8")
}

/// Whether a frame header is valid, allowing its last token to be incomplete if `torn`.
fn header_ok(layout: &Layout, header: &str, seq: u64, prev: &str, torn: bool) -> bool {
    if header
        .bytes()
        .any(|b| !b.is_ascii() || b.is_ascii_control())
    {
        return false;
    }
    let tokens: Vec<&str> = header.split(' ').collect();
    let meta_end = 2 + layout.meta.len();
    let full = meta_end + 3;
    if tokens.len() > full || (!torn && tokens.len() != full) {
        return false;
    }
    let digits = |t: &str| !t.is_empty() && t.bytes().all(|b| b.is_ascii_digit());
    tokens.iter().enumerate().all(|(i, t)| {
        let partial = torn && i + 1 == tokens.len();
        let is = |want: &str| {
            if partial {
                want.starts_with(t)
            } else {
                want == *t
            }
        };
        match i {
            0 => !t.is_empty() && is(layout.magic),
            _ if partial && t.is_empty() => true,
            1 => is(&seq.to_string()),
            _ if i < meta_end => layout.meta[i - 2](t, partial),
            _ if i == meta_end => digits(t) && t.parse::<usize>().is_ok(),
            _ if i == meta_end + 1 => is(prev),
            _ => {
                t.bytes().all(|b| b.is_ascii_hexdigit())
                    && (t.len() == 64 || (partial && t.len() < 64))
            }
        }
    })
}

/// Read one frame at `at`, or say why the rest of the log cannot be read.
fn read_frame<'a>(
    layout: &Layout,
    raw: &'a [u8],
    at: usize,
    seq: u64,
    prev: &str,
) -> Result<(Frame<'a>, usize), Tail> {
    let corrupt = |why: &str| Tail::Corrupt {
        offset: at as u64,
        detail: format!("{why} at seq {seq}, offset {at}"),
    };
    let torn = || Tail::Torn {
        offset: at as u64,
        detail: format!("incomplete record at seq {seq}, offset {at}"),
    };
    let rest = &raw[at..];
    let Some(nl) = rest.iter().position(|&b| b == b'\n') else {
        return Err(match std::str::from_utf8(rest) {
            Ok(h) if header_ok(layout, h, seq, prev, true) => torn(),
            _ => corrupt("malformed header"),
        });
    };
    let header = std::str::from_utf8(&rest[..nl]).map_err(|_| corrupt("non-UTF-8 header"))?;
    // Fast-path exact header validation for the common zero-meta layout (`HJNL2`) without Vec
    // allocations.
    let (meta, len, sha): (Vec<&str>, usize, &str) = if layout.meta.is_empty() {
        if header
            .bytes()
            .any(|b| !b.is_ascii() || b.is_ascii_control())
        {
            return Err(corrupt("bad header"));
        }
        let mut parts = header.split(' ');
        let (Some(m), Some(s), Some(l), Some(p), Some(h), None) = (
            parts.next(),
            parts.next(),
            parts.next(),
            parts.next(),
            parts.next(),
            parts.next(),
        ) else {
            return Err(corrupt("bad header"));
        };
        let mut seq_buf = [0u8; 20];
        let seq_bytes = format_u64(seq, &mut seq_buf);
        if m != layout.magic
            || s.as_bytes() != seq_bytes
            || p != prev
            || h.len() != 64
            || !h.bytes().all(|b| b.is_ascii_hexdigit())
            || l.is_empty()
            || !l.bytes().all(|b| b.is_ascii_digit())
        {
            return Err(corrupt("bad header"));
        }
        let len: usize = l.parse().map_err(|_| corrupt("bad length"))?;
        (Vec::new(), len, h)
    } else {
        if !header_ok(layout, header, seq, prev, false) {
            return Err(corrupt("bad header"));
        }
        let tokens: Vec<&str> = header.split(' ').collect();
        let meta_end = 2 + layout.meta.len();
        let meta = tokens[2..meta_end].to_vec();
        let len: usize = tokens[meta_end]
            .parse()
            .map_err(|_| corrupt("bad length"))?;
        let sha = tokens[meta_end + 2];
        (meta, len, sha)
    };
    let start = at + nl + 1;
    let trailer_len = 5 + sha.len() + 1; // "\nEND " + sha + "\n"
    let (body_end, end) = start
        .checked_add(len)
        .and_then(|b| b.checked_add(trailer_len).map(|e| (b, e)))
        .ok_or_else(|| corrupt("length overflow"))?;

    if end > raw.len() {
        let trailer = format!("\nEND {sha}\n");
        if body_end >= raw.len() {
            // An intact trailer contradicts a torn payload. Never discard this record,
            // or later ones, because of a damaged length alone.
            let marker = &trailer.as_bytes()[1..];
            if raw[start..].windows(marker.len()).any(|w| w == marker) {
                return Err(corrupt("length contradicts a complete trailer"));
            }
        } else if !trailer.as_bytes().starts_with(&raw[body_end..])
            || digest_bytes(layout, seq, &meta, prev, &raw[start..body_end]) != sha.as_bytes()
        {
            return Err(corrupt("damaged record before an unfinished trailer"));
        }
        return Err(torn());
    }
    let payload = &raw[start..body_end];
    let tail_slice = &raw[body_end..end];
    if !tail_slice.starts_with(b"\nEND ")
        || &tail_slice[5..5 + sha.len()] != sha.as_bytes()
        || tail_slice[5 + sha.len()] != b'\n'
    {
        return Err(corrupt("trailer mismatch"));
    }
    if digest_bytes(layout, seq, &meta, prev, payload) != sha.as_bytes() {
        return Err(corrupt("SHA-256 mismatch"));
    }
    Ok((
        Frame {
            seq,
            meta,
            payload,
            sha,
        },
        end,
    ))
}

/// Every intact frame, and how the log ends.
pub fn parse<'a>(layout: &Layout, raw: &'a [u8]) -> (Vec<Frame<'a>>, Tail) {
    let (frames, _, tail) = parse_after(layout, raw, 0, GENESIS);
    (frames, tail)
}

/// Like `parse`, for the data that follows frame number `seq` with hash `sha`. Also returns the
/// total length of the intact frames. Offsets in the tail are relative to the start of `raw`.
pub fn parse_after<'a>(
    layout: &Layout,
    raw: &'a [u8],
    seq: u64,
    sha: &str,
) -> (Vec<Frame<'a>>, usize, Tail) {
    let mut frames: Vec<Frame<'a>> = Vec::new();
    let mut at = 0;
    while at < raw.len() {
        let prev = frames.last().map_or(sha, |f| f.sha);
        match read_frame(layout, raw, at, seq + frames.len() as u64 + 1, prev) {
            Ok((frame, end)) => {
                frames.push(frame);
                at = end;
            }
            Err(tail) => return (frames, at, tail),
        }
    }
    (frames, at, Tail::Clean)
}

/// An open log positioned after its last intact frame. The caller holds the lock.
pub struct Log {
    file: File,
    layout: &'static Layout,
    seq: u64,
    sha: String,
    failed: bool,
    /// Don't synchronize after each record. Used only while copying a thread, because an incomplete
    /// copy can be created again. Records are not durable until `sync` is called.
    pub defer_sync: bool,
}

impl Log {
    /// Open for appending after `last`, the final intact frame. Creates a missing file durably.
    pub fn attach(
        path: &Path,
        layout: &'static Layout,
        last: Option<(u64, String)>,
    ) -> Result<Self, String> {
        let fresh = !path.exists();
        let file = own_file(
            path,
            OpenOptions::new().create(true).append(true).mode(0o600),
        )
        .map_err(|e| format!("open {}: {e}", path.display()))?;
        if fresh {
            durable_sync_file(&file).map_err(|e| format!("sync new log: {e}"))?;
            if let Some(dir) = path.parent() {
                durable_sync_dir(dir).map_err(|e| format!("sync log directory: {e}"))?;
            }
        }
        let (seq, sha) = last.unwrap_or((0, GENESIS.to_string()));
        Ok(Self {
            file,
            layout,
            seq,
            sha,
            failed: false,
            defer_sync: false,
        })
    }

    /// Append one frame, synchronize it unless `defer_sync` is set, and return its hash. After a
    /// failure, the end of the log is in an unknown state, so all further calls return an error.
    pub fn append(&mut self, payload: &[u8]) -> Result<&str, String> {
        if self.failed {
            return Err("log refuses appends after a failed write".to_string());
        }
        let seq = self.seq + 1;
        let sha = digest(self.layout, seq, &[], &self.sha, payload);
        let header = format!(
            "{} {seq} {} {} {sha}\n",
            self.layout.magic,
            payload.len(),
            self.sha
        );
        let trailer = format!("\nEND {sha}\n");
        let mut frame = Vec::with_capacity(header.len() + payload.len() + trailer.len());
        frame.extend_from_slice(header.as_bytes());
        frame.extend_from_slice(payload);
        frame.extend_from_slice(trailer.as_bytes());
        // Mark the log as failed before writing, so that a partial frame is never followed by
        // another.
        self.failed = true;
        self.file
            .write_all(&frame)
            .map_err(|e| format!("write record: {e}"))?;
        if !self.defer_sync {
            self.sync()?;
        }
        self.failed = false;
        self.seq = seq;
        self.sha = sha;
        Ok(&self.sha)
    }

    pub fn sync(&self) -> Result<(), String> {
        durable_sync_file(&self.file).map_err(|e| format!("sync log: {e}"))
    }
}

/// Remove an incomplete last record and return the number of bytes removed. Fails if the log is
/// corrupt.
pub fn repair_torn_tail(path: &Path, layout: &Layout) -> Result<u64, String> {
    let raw = fs::read(path).map_err(|e| format!("read {}: {e}", path.display()))?;
    match parse(layout, &raw).1 {
        Tail::Clean => Ok(0),
        Tail::Corrupt { detail, .. } => Err(format!("refused_corruption: {detail}")),
        Tail::Torn { offset, .. } => {
            let file = own_file(path, OpenOptions::new().write(true))
                .map_err(|error| format!("open for repair: {error}"))?;
            file.set_len(offset)
                .map_err(|error| format!("truncate: {error}"))?;
            durable_sync_file(&file).map_err(|error| format!("sync repaired log: {error}"))?;
            Ok(raw.len() as u64 - offset)
        }
    }
}

/// Why only the first part of a log could be read.
pub fn tail_problem(tail: &Tail) -> Option<String> {
    match tail {
        Tail::Clean => None,
        Tail::Torn { detail, .. } | Tail::Corrupt { detail, .. } => Some(detail.clone()),
    }
}
