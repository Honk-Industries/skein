//! Messages sent to a thread while it is working. Only the worker writes to the journal, so each
//! message is stored in a separate file until the worker reads it between two steps.
//!
//! No lock is needed. After storing a message, the sender checks whether a worker still exists, and
//! the worker checks for messages once more after releasing the thread. Either the sender finds
//! that no worker remains, or the worker finds the message. A message is claimed by renaming its
//! file, which only one process can do, so it is either read or withdrawn.

use crate::durability::{plain_file, random_hex};
use crate::journal::{Speaker, Thread};
use crate::picture::Picture;
use serde::{Deserialize, Serialize};
use std::fs::{self, DirBuilder, OpenOptions};
use std::io::{ErrorKind, Write};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Note {
    /// The name of the file, which sorts by time.
    #[serde(skip_deserializing, default)]
    pub id: String,
    pub text: String,
    /// Deliver after the current turn. Otherwise, before the next step.
    pub later: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by: Option<Speaker>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub piped: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pictures: Vec<Picture>,
    /// The number of records in the thread when the message was sent, if known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<u64>,
    /// The number of records in the thread when the message was queued. It determines the access
    /// under which the user queued the message. Version 0.6.0 did not store it. Such a message is not
    /// delivered, because that access is then unknown.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seen: Option<u64>,
}

/// The extension of a message that a worker has claimed.
const TAKEN: &str = "taken";

fn folder(dir: &Path) -> PathBuf {
    dir.join("notes")
}

fn bad(e: std::io::Error) -> String {
    format!("notes: {e}")
}

/// Store a message and return its ID.
pub fn leave(dir: &Path, note: &Note) -> Result<String, String> {
    let to = folder(dir);
    DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(&to)
        .map_err(bad)?;
    let id = format!(
        "{:013}-{}",
        UNIX_EPOCH.elapsed().map_or(0, |d| d.as_millis()),
        random_hex()?
    );
    let part = to.join(format!("{id}.part"));
    // The message becomes visible only when the complete file is renamed, so a reader never sees a
    // partial message.
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&part)
        .map_err(bad)?;
    file.write_all(
        serde_json::to_string(note)
            .map_err(|e| e.to_string())?
            .as_bytes(),
    )
    .map_err(bad)?;
    fs::rename(&part, to.join(&id)).map_err(bad)?;
    Ok(id)
}

fn names(dir: &Path) -> Vec<String> {
    let all = fs::read_dir(folder(dir)).into_iter().flatten().flatten();
    let mut all: Vec<String> = all
        .filter_map(|e| e.file_name().into_string().ok())
        .collect();
    all.sort();
    all
}

/// The unread messages, oldest first. `idle` is the thread when no process is working on it. In
/// that case the result also includes messages that a crashed worker claimed but did not record.
pub fn waiting(dir: &Path, idle: Option<&Thread>) -> Vec<Note> {
    let read = |name: String| {
        let id = match (name.strip_suffix(".taken"), idle) {
            (Some(id), Some(t)) if !t.has_note(id) => id.to_string(),
            _ if name.contains('.') => return None,
            _ => name.clone(),
        };
        let raw = plain_file(&folder(dir).join(name), OpenOptions::new().read(true)).ok()?;
        let note: Note = serde_json::from_reader(raw).ok()?;
        Some(Note { id, ..note })
    };
    names(dir).into_iter().filter_map(read).collect()
}

/// Withdraw a message. Returns `false` if a worker has already claimed it.
pub fn take_back(dir: &Path, id: &str) -> Result<bool, String> {
    match fs::remove_file(folder(dir).join(id)) {
        Ok(()) => Ok(true),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(false),
        Err(e) => Err(bad(e)),
    }
}

/// Claim the next message for the worker. When `done` is true, messages to be delivered after the
/// turn are included as well. Call `forget` once the claimed message has been recorded.
pub fn take(dir: &Path, done: bool, t: &Thread) -> Result<Option<Note>, String> {
    recover(dir, t)?;
    let at = folder(dir);
    let mut all = waiting(dir, None);
    // Messages for the current turn come before those for later.
    all.sort_by_key(|n| n.later);
    for note in all.into_iter().filter(|n| done || !n.later) {
        match fs::rename(at.join(&note.id), at.join(&note.id).with_extension(TAKEN)) {
            Ok(()) => return Ok(Some(note)),
            Err(e) if e.kind() == ErrorKind::NotFound => {}
            Err(e) => return Err(bad(e)),
        }
    }
    Ok(None)
}

/// After a crash, make claimed messages that were not recorded available again. The caller must
/// hold the thread's lock.
pub fn recover(dir: &Path, t: &Thread) -> Result<(), String> {
    let at = folder(dir);
    for name in names(dir) {
        if let Some(id) = name.strip_suffix(".taken") {
            if t.has_note(id) {
                fs::remove_file(at.join(&name))
            } else {
                fs::rename(at.join(&name), at.join(id))
            }
            .map_err(bad)?;
        }
    }
    Ok(())
}

pub fn forget(dir: &Path, id: &str) {
    // If this fails, the next reader detects that the message was already recorded.
    let _ = fs::remove_file(folder(dir).join(id).with_extension(TAKEN));
}
