//! Records the changes made by commands, so that they can be displayed and undone.
//!
//! Before the first command of a turn that can change files, every file it could change is copied.
//! On APFS, this takes very little time and no additional space. If the files are on another
//! volume, the copies need space, so their size is limited, and the remaining files cannot be
//! restored. Differences found after a command are stored in the thread, with the contents before
//! and after. What can be changed is determined only by the sandbox (`sandbox`), not by this
//! module.
//!
//! Not covered: files ignored by Git, files whose names mark them as secret, and empty directories.
//! Threads take turns running commands in a directory, so their changes are kept apart. Changes
//! made by other programs while a command is running are attributed to the command.

use crate::durability::{
    durable_sync_dir, random_hex, sha256_hex, stage_blob, verify_blob_readonly, ExclusiveLock,
};
use crate::interrupt::is_cancelled;
use crate::journal::{Journal, Outcome, Record, Speaker, FILE};
use crate::provider::ReplyStatus;
use crate::run::ViewSettings;
use crate::sandbox::{is_hidden, End, View, COMMAND_PATH};
use crate::subagents;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::ffi::OsString;
use std::fs;
use std::io;
#[cfg(target_os = "macos")]
use std::os::fd::AsRawFd;
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::os::unix::fs::{symlink, DirBuilderExt, DirEntryExt, MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// The directory for a turn's copies, inside the thread's directory. Deleted after the turn, unless
/// Skein was killed.
const COPIES: &str = "before";
const LIST: &str = "list.json";
/// Larger files are not stored and cannot be restored. Commands cannot write files of this size.
const MAX_STORED_BYTES: u64 = 64 << 20;
/// The maximum total size of a turn's copies that take up space. Clones do not count.
const MAX_COPIED_BYTES: u64 = 1 << 30;
/// The maximum number of files Skein lists outside a Git repository, where there is no way to tell
/// which files matter.
const MAX_FILES_WITHOUT_GIT: usize = 20_000;
/// The maximum size in bytes of one recorded patch, and of all patches of one command.
const MAX_PATCH_BYTES: usize = 64 << 10;
const MAX_PATCHES_BYTES: usize = 1 << 20;
/// Larger files are compared only on request, because it takes too long.
const MAX_COMPARED_BYTES: u64 = 8 << 20;
/// Appended to a patch that is truncated.
const MORE: &str = "(truncated; see skein diff)\n";
/// The file type of a symbolic link.
const LINK: u32 = libc::S_IFLNK as u32;

/// The previous state of a file. For a symlink, the content is its target.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SavedFile {
    /// `None` if the file was too large, was not copied or could not be read.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub blob: Option<String>,
    pub len: u64,
    /// File type and permissions.
    pub mode: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Change {
    pub path: String,
    /// `None` if the file did not exist.
    pub before: Option<SavedFile>,
    pub after: Option<SavedFile>,
    /// Lines added by the change.
    pub added: u64,
    /// Lines removed by the change.
    pub removed: u64,
    /// The output of `diff -u` up to a size limit, so that the change can be displayed from the
    /// journal alone.
    pub patch: String,
}

/// Metadata used to detect modified files. Programs cannot set the last field.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Stamp {
    ino: u64,
    len: u64,
    mode: u32,
    changed: (i64, i64),
}

/// Looks up files by their names as stored on disk. Several spellings can refer to the same file if
/// they differ in case or Unicode normalization.
struct Disk {
    /// Symlinks below these directories are not followed.
    folders: Vec<PathBuf>,
    /// The entries of each directory read so far. `None` if the path is not a directory.
    known: HashMap<PathBuf, Option<HashMap<OsString, u64>>>,
}

impl Disk {
    fn new(folders: &[String]) -> Self {
        Self {
            folders: folders.iter().map(PathBuf::from).collect(),
            known: HashMap::new(),
        }
    }

    fn names(&mut self, folder: &Path) -> io::Result<Option<&HashMap<OsString, u64>>> {
        if !self.known.contains_key(folder) {
            let is_folder =
                none_if_unresolvable(fs::symlink_metadata(folder))?.is_some_and(|m| m.is_dir());
            let names = match is_folder {
                true => Some(
                    fs::read_dir(folder)?
                        .map(|e| e.map(|e| (e.file_name(), e.ino())))
                        .collect::<Result<_, _>>()?,
                ),
                false => None,
            };
            self.known.insert(folder.to_path_buf(), names);
        }
        Ok(self.known[folder].as_ref())
    }

    /// The path as spelled on disk. `None` if it does not exist or contains a symlink.
    fn spelled(&mut self, path: &Path) -> io::Result<Option<PathBuf>> {
        if self.folders.iter().any(|f| f == path) {
            return Ok(Some(path.to_path_buf()));
        }
        let (Some(parent), Some(name)) = (path.parent(), path.file_name()) else {
            return Ok(None);
        };
        let Some(parent) = self.spelled(parent)? else {
            return Ok(None);
        };
        let Some(names) = self.names(&parent)? else {
            return Ok(None);
        };
        if names.contains_key(name) {
            return Ok(Some(parent.join(name)));
        }
        let Some(m) = none_if_unresolvable(fs::symlink_metadata(parent.join(name)))? else {
            return Ok(None);
        };
        Ok(names
            .iter()
            .find(|(_, ino)| **ino == m.ino())
            .map(|(n, _)| parent.join(n)))
    }
}

/// Convert errors that mean that a path does not lead to a file to `None`: it does not exist, a
/// component is not a directory, or its symlinks form a loop.
fn none_if_unresolvable<T>(got: io::Result<T>) -> io::Result<Option<T>> {
    match got {
        Err(e)
            if matches!(
                e.raw_os_error(),
                Some(libc::ENOENT | libc::ENOTDIR | libc::ELOOP)
            ) =>
        {
            Ok(None)
        }
        got => got.map(Some),
    }
}

impl Stamp {
    /// The state of a regular file or symlink with exactly this name. Returns an error if it cannot
    /// be determined.
    fn of(path: &str, disk: &mut Disk) -> io::Result<Option<Self>> {
        if disk
            .spelled(Path::new(path))?
            .is_none_or(|p| p != Path::new(path))
        {
            return Ok(None);
        }
        Self::at(path)
    }

    /// The state of whatever the system finds at this path, regardless of spelling.
    fn at(path: &str) -> io::Result<Option<Self>> {
        let Some(m) = none_if_unresolvable(fs::symlink_metadata(path))? else {
            return Ok(None);
        };
        let kind = m.file_type();
        Ok((kind.is_file() || kind.is_symlink()).then(|| Self {
            ino: m.ino(),
            len: m.len(),
            mode: m.mode(),
            changed: (m.ctime(), m.ctime_nsec()),
        }))
    }

    fn is_link(&self) -> bool {
        self.mode & libc::S_IFMT as u32 == LINK
    }

    fn content(&self, path: &Path) -> Option<Vec<u8>> {
        match self.is_link() {
            true => fs::read_link(path)
                .ok()
                .map(|l| l.into_os_string().into_vec()),
            false if self.len > MAX_STORED_BYTES => None,
            false => fs::read(path).ok(),
        }
    }
}

#[derive(Default, Serialize, Deserialize)]
struct List {
    /// The directories in which commands can change files.
    folders: Vec<String>,
    /// Each file, with the number of its copy.
    files: BTreeMap<String, (Stamp, u64)>,
    /// The number of the next copy.
    next: u64,
    /// Files that are ignored by Git or can be regenerated. A directory that contains nothing else
    /// is listed as one entry ending in `/`.
    ignored: BTreeSet<String>,
}

/// The state of all files before the next command.
pub struct Before {
    thread: PathBuf,
    list: List,
    /// A reader for the directories, used to list files and to run `git ls-files`.
    view: View,
    /// The sizes of the copies that take up space, by their number.
    copied: BTreeMap<u64, u64>,
    /// Files that cannot be restored, because there was no space for a copy. They have been
    /// reported.
    not_copied: BTreeSet<String>,
}

/// Files that could not be copied before a command.
#[derive(Default)]
struct NotCopied {
    /// The number of files.
    files: u64,
    /// Their total size in bytes.
    bytes: u64,
}

impl Drop for Before {
    fn drop(&mut self) {
        // The copies belong to one run of a turn. When they are dropped, the turn has ended, or an
        // error discarded the state that refers to them.
        let copies: Vec<u64> = self.list.files.values().map(|f| f.1).collect();
        let _ = in_parallel(&copies, |number| {
            let _ = fs::remove_file(self.copy(*number));
            Ok(())
        });
        let _ = fs::remove_dir_all(self.thread.join(COPIES));
    }
}

/// A read-only view for listing files.
fn reader(folders: &[String]) -> Result<View, String> {
    let settings = ViewSettings {
        read: folders.to_vec(),
        write: Vec::new(),
        timeout_seconds: 60,
        max_output_bytes: 256 << 20,
        resolved: true,
        keys: Vec::new(),
        held: false,
        pages: false,
    };
    View::open(&settings, None)
}

/// For small files, most of the time is spent waiting for the disk, so up to four threads work in
/// parallel. Small batches run directly on the current thread to avoid needless thread-creation
/// overhead.
fn in_parallel<T: Sync, R: Send>(
    all: &[T],
    work: impl Fn(&T) -> Result<R, String> + Sync,
) -> Result<Vec<R>, String> {
    const MIN_PER_THREAD: usize = 64;
    if all.len() <= MIN_PER_THREAD {
        return all.iter().map(work).collect();
    }
    let share = all.len().div_ceil(4).max(MIN_PER_THREAD);
    let done: Result<Vec<Vec<R>>, String> = std::thread::scope(|s| {
        let work = &work;
        let workers: Vec<_> = all
            .chunks(share)
            .map(|some| s.spawn(move || some.iter().map(work).collect()))
            .collect();
        workers
            .into_iter()
            .map(|h| {
                h.join()
                    .unwrap_or_else(|_| Err("a copy operation did not complete".into()))
            })
            .collect()
    });
    Ok(done?.into_iter().flatten().collect())
}

/// A cancellation check that never cancels.
fn never() -> bool {
    false
}

/// The changes made by a command, why they may be incomplete, and the untracked files it created
/// and deleted.
struct Found {
    files: Vec<Change>,
    doubt: Option<String>,
    ignored: Vec<String>,
    lost: Vec<String>,
}

/// Whether `folder` has a `.git` entry inside `roots` (or an unreadable/broken `.git` that must
/// fail closed). Returns `false` only on positive evidence of no in-view repository: every
/// ancestor inside `roots` lacks `.git`, contains only an empty `.git` directory, or has a valid
/// worktree/submodule `gitdir:` pointer to a repository directory (containing `HEAD`) outside
/// `roots`.
fn has_git_in_view(folder: &Path, roots: &[String]) -> bool {
    let in_roots = |p: &Path| roots.iter().any(|root| p.starts_with(root));
    for dir in folder.ancestors().take_while(|d| in_roots(d)) {
        let dot_git = dir.join(".git");
        let meta = match dot_git.symlink_metadata() {
            Ok(meta) => meta,
            Err(e)
                if e.kind() == io::ErrorKind::NotFound
                    || e.raw_os_error() == Some(libc::ENOTDIR) =>
            {
                continue;
            }
            // Any other error, for example EACCES, cannot be treated as a non-repository: fail
            // closed.
            Err(_) => return true,
        };
        if meta.file_type().is_dir() {
            // An empty `.git` directory is not a repository; a non-empty or unreadable one must
            // go through Git so corrupt repositories fail closed.
            if fs::read_dir(&dot_git).is_ok_and(|mut entries| entries.next().is_none()) {
                continue;
            }
        } else if meta.file_type().is_file() {
            if let Ok(content) = fs::read_to_string(&dot_git) {
                if let Some(raw) = content
                    .lines()
                    .next()
                    .and_then(|l| l.strip_prefix("gitdir:"))
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                {
                    if let Ok(canon) = fs::canonicalize(dir.join(raw)) {
                        if !in_roots(&canon) && canon.join("HEAD").is_file() {
                            return false;
                        }
                    }
                }
            }
        }
        return true;
    }
    false
}

/// Extract a concise diagnostic line from failed `git ls-files` / `cd` output, looking only after
/// `marker` when present so filenames containing newlines are never mistaken for stderr.
fn git_error_detail<'a>(text: &'a str, marker: &str) -> Option<&'a str> {
    let section = match text.rsplit_once(marker) {
        Some((_, after)) => after,
        None => text,
    };
    let mut first = None;
    for line in section.lines().map(str::trim) {
        if line.is_empty() || line.contains('\0') {
            continue;
        }
        if line.starts_with("fatal:") || line.starts_with("error:") {
            return Some(line);
        }
        if first.is_none() {
            first = Some(line);
        }
    }
    first
}

fn spelled_string(disk: &mut Disk, path: PathBuf) -> Result<String, String> {
    let real = disk
        .spelled(&path)
        .map_err(|e| format!("{}: {e}", path.display()))?
        .unwrap_or(path);
    Ok(real.to_string_lossy().trim_end_matches('/').to_string())
}

/// Walk a non-Git directory directly in Rust, skipping `.git` and hidden/secret entries,
/// detecting `CACHEDIR.TAG` regenerable directories, and enforcing `MAX_FILES_WITHOUT_GIT`
/// without spawning `find` or `git`.
fn walk_plain_dir(
    root: &Path,
    tracked: &BTreeMap<String, (Stamp, u64)>,
    disk: &mut Disk,
    files: &mut BTreeSet<String>,
    ignored: &mut BTreeSet<String>,
) -> Result<(), String> {
    let root_str = root.to_string_lossy();
    let mut stack = vec![root.to_path_buf()];
    let mut count = 0usize;
    while let Some(dir) = stack.pop() {
        let entries = match fs::read_dir(&dir) {
            Ok(entries) => entries,
            // A subdirectory that cannot be listed is skipped; the root must be listable.
            Err(_) if dir == root => return Err(format!("can't list the files in {root_str}")),
            Err(_) => continue,
        };
        let mut subdirs = Vec::new();
        let mut dir_files = Vec::new();
        let mut has_cache_tag = false;
        for entry in entries.flatten() {
            let name = entry.file_name();
            if name == ".git" {
                continue;
            }
            let Ok(ft) = entry.file_type() else {
                continue;
            };
            let path = entry.path();
            if is_hidden(&path) {
                continue;
            }
            if ft.is_dir() {
                subdirs.push(path);
            } else if ft.is_file() || ft.is_symlink() {
                if name == "CACHEDIR.TAG" && dir != root {
                    has_cache_tag = true;
                }
                dir_files.push(path);
            }
        }
        // Outside a repository, `CACHEDIR.TAG` marks a directory as regenerable unless files inside
        // it are already tracked (preventing a command from hiding changes to tracked files).
        if has_cache_tag {
            let dir_prefix = format!("{}/", spelled_string(disk, dir)?);
            let already_followed = tracked
                .range(dir_prefix.clone()..)
                .next()
                .is_some_and(|known| known.0.starts_with(&dir_prefix));
            if !already_followed {
                ignored.insert(dir_prefix);
                continue;
            }
        }
        for path in dir_files {
            files.insert(spelled_string(disk, path)?);
            count += 1;
            if count > MAX_FILES_WITHOUT_GIT {
                return Err(format!(
                    "{root_str} is not a Git repository and contains more than {MAX_FILES_WITHOUT_GIT} files"
                ));
            }
        }
        stack.extend(subdirs);
    }
    Ok(())
}

impl Before {
    fn with(thread: PathBuf, list: List, view: View) -> Self {
        Self {
            thread,
            list,
            view,
            copied: BTreeMap::new(),
            not_copied: BTreeSet::new(),
        }
    }

    /// Prepare to record the state of the files that commands can change. `update_copies` makes the
    /// copies.
    fn take(thread: &Path, folders: &[String]) -> Result<Self, String> {
        let view = reader(folders)?;
        let copies = thread.join(COPIES);
        let bad = |e: std::io::Error| format!("{}: {e}", copies.display());
        fs::DirBuilder::new()
            .mode(0o700)
            .create(&copies)
            .map_err(bad)?;
        let list = List {
            folders: folders.to_vec(),
            ..List::default()
        };
        Ok(Self::with(thread.to_path_buf(), list, view))
    }

    /// All files that a command could change: those that Git tracks or would add, or all files
    /// outside a repository. Also returns the files ignored by Git.
    fn files(&self, disk: &mut Disk) -> Result<(BTreeSet<String>, BTreeSet<String>), String> {
        const ERR_MARK: &str = "---SKEIN-GIT-ERR---";
        const GIT_LIST: &str =
            "{ (LC_ALL=C git ls-files -coz --exclude-standard 2>\"$TMPDIR/git.err\" && printf '//\\0' && \
             LC_ALL=C git ls-files -oiz --exclude-standard --directory 2>>\"$TMPDIR/git.err\") || \
             { rc=$?; printf '\\n---SKEIN-GIT-ERR---\\n'; [ -s \"$TMPDIR/git.err\" ] && cat \"$TMPDIR/git.err\"; exit $rc; }; }";
        let (mut files, mut ignored) = (BTreeSet::new(), BTreeSet::new());
        let mut folders = self.list.folders.clone();
        while let Some(folder) = folders.pop() {
            if !has_git_in_view(Path::new(&folder), &self.list.folders) {
                walk_plain_dir(
                    Path::new(&folder),
                    &self.list.files,
                    disk,
                    &mut files,
                    &mut ignored,
                )?;
                continue;
            }
            let quoted = folder.replace('\'', "'\\''");
            let done = self.view.run(
                &format!("PATH={COMMAND_PATH}; cd -- '{quoted}' && {GIT_LIST}"),
                Duration::from_secs(60),
                never,
            )?;
            if done.output.omitted() > 0 {
                return Err(format!(
                    "can't list the files in {folder}: file list exceeded output limit"
                ));
            }
            match done.end {
                End::Exited(0) => {}
                End::TimedOut => {
                    return Err(format!("can't list the files in {folder}: timed out"));
                }
                End::Cancelled => {
                    return Err(format!("can't list the files in {folder}: cancelled"));
                }
                End::Signalled(sig) => {
                    return Err(format!(
                        "can't list the files in {folder}: terminated by signal {sig}"
                    ));
                }
                End::Exited(_) => {
                    let text = done.output.text();
                    return Err(match git_error_detail(&text, ERR_MARK) {
                        Some(msg) => format!("can't list the files in {folder}: {msg}"),
                        None => format!("can't list the files in {folder}"),
                    });
                }
            }
            let text = done.output.text();
            let mut is_ignored = false;
            for name in text.split_terminator('\0') {
                if name == "//" {
                    is_ignored = true;
                    continue;
                }
                let path = Path::new(&folder).join(name.strip_prefix("./").unwrap_or(name));
                // `.gitignore` files are never ignored. Otherwise a file could hide itself and
                // other new files.
                if is_ignored && !path.ends_with(".gitignore") {
                    ignored.insert(path.to_string_lossy().into_owned());
                    continue;
                }
                let is_folder = fs::symlink_metadata(&path).is_ok_and(|m| m.is_dir());
                let real = spelled_string(disk, path)?;
                // A nested repository is listed as a directory.
                if is_folder {
                    folders.push(real);
                } else {
                    files.insert(real);
                }
            }
        }
        files.extend(self.list.files.keys().cloned());
        // An ignored directory covers everything inside it.
        remove_covered_ignored(&mut ignored);
        files.retain(|f| !is_hidden(Path::new(f)));
        Ok((files, ignored))
    }

    fn copy(&self, number: u64) -> PathBuf {
        self.thread.join(COPIES).join(number.to_string())
    }

    /// Copy files that are new or have changed since the last check. Returns the files that could
    /// not be copied and have not been reported yet.
    fn update_copies(&mut self) -> Result<NotCopied, String> {
        let mut disk = Disk::new(&self.list.folders);
        let (files, ignored) = self.files(&mut disk)?;
        // The list is written even when it is empty, because without it new files cannot be
        // identified after Skein was killed.
        let file = self.thread.join(COPIES).join(LIST);
        let mut news = self.list.ignored != ignored || !file.exists();
        self.list.ignored = ignored;
        let mut new = Vec::new();
        for path in files {
            // A file that cannot be inspected is treated as unknown.
            let now = Stamp::of(&path, &mut disk).unwrap_or(None);
            let old = self.list.files.get(&path);
            if old.map(|o| &o.0) == now.as_ref() {
                continue;
            }
            if let Some((_, number)) = old {
                let _ = fs::remove_file(self.copy(*number));
                self.copied.remove(number);
            }
            news = true;
            self.list.files.remove(&path);
            if now.is_some() {
                new.push((path, self.list.next));
                self.list.next += 1;
            }
        }
        let cloned = in_parallel(&new, |(path, number)| {
            self.copy_one(path, *number, clone_file)
        })?;
        let mut rest = Vec::new();
        for ((path, number), made) in new.into_iter().zip(cloned) {
            match made {
                None => {}
                Some((stamp, true)) => drop(self.list.files.insert(path, (stamp, number))),
                Some((stamp, false)) => rest.push((stamp.len, path, stamp, number)),
            }
        }
        let mut missing = NotCopied::default();
        let mut report = |reported: &mut BTreeSet<String>, path: &str, len: u64| {
            if reported.insert(path.to_string()) {
                missing.files += 1;
                missing.bytes += len;
            }
        };
        // Copy as many files as possible: smaller files first, and by name where sizes are equal.
        rest.sort_by(|a, b| (a.0, &a.1).cmp(&(b.0, &b.1)));
        let mut used: u64 = self.copied.values().sum();
        let mut fitting = Vec::new();
        for (len, path, stamp, number) in rest {
            if len <= MAX_STORED_BYTES && used + len <= MAX_COPIED_BYTES {
                used += len;
                self.copied.insert(number, len);
                fitting.push((path, number));
                continue;
            }
            report(&mut self.not_copied, &path, len);
            self.list.files.insert(path, (stamp, number));
        }
        let made = in_parallel(&fitting, |(path, number)| self.copy_stable(path, *number))?;
        for ((path, number), made) in fitting.into_iter().zip(made) {
            let Some((stamp, copied)) = made else {
                self.copied.remove(&number);
                continue;
            };
            if copied {
                self.copied.insert(number, stamp.len);
                self.not_copied.remove(&path);
            } else {
                self.copied.remove(&number);
                report(&mut self.not_copied, &path, stamp.len);
            }
            self.list.files.insert(path, (stamp, number));
        }
        if news {
            let list = serde_json::to_vec(&self.list).map_err(|e| e.to_string())?;
            let new = file.with_extension("new");
            fs::write(&new, list)
                .and_then(|()| fs::rename(&new, &file))
                .map_err(|e| format!("{LIST}: {e}"))?;
        }
        Ok(missing)
    }

    /// Read the metadata immediately before copying, so that later changes by the user are
    /// detected. Returns `None` if the file no longer exists, such as an editor's temporary file,
    /// and otherwise whether it was copied. `copy` returns this for a regular file.
    fn copy_one(
        &self,
        path: &str,
        number: u64,
        copy: impl Fn(&str, &Path) -> io::Result<bool>,
    ) -> Result<Option<(Stamp, bool)>, String> {
        let bad = |e: io::Error| format!("can't copy {path}: {e}");
        let Some(now) = Stamp::at(path).map_err(bad)? else {
            return Ok(None);
        };
        let to = self.copy(number);
        let made = match now.is_link() {
            true => fs::read_link(path)
                .and_then(|l| symlink(l, &to))
                .map(|()| true),
            false => copy(path, &to),
        };
        match made {
            // Commands cannot read the file either, but they could replace it.
            Err(e) if e.kind() == io::ErrorKind::PermissionDenied => Ok(Some((now, true))),
            other => Ok(none_if_unresolvable(other)
                .map_err(bad)?
                .map(|copied| (now, copied))),
        }
    }

    /// Copy the contents of a file. Unlike cloning, this takes time, and a copy made while another
    /// program writes to the file can be a mixture of two states. It is therefore used only if the
    /// file did not change in the meantime.
    fn copy_stable(&self, path: &str, number: u64) -> Result<Option<(Stamp, bool)>, String> {
        const MAX_ATTEMPTS: usize = 3;
        let mut last = None;
        for _ in 0..MAX_ATTEMPTS {
            let made = self.copy_one(path, number, |from, to| fs::copy(from, to).map(|_| true))?;
            let Some((stamp, _)) = made else {
                return Ok(None);
            };
            let now = Stamp::at(path).map_err(|e| format!("can't copy {path}: {e}"))?;
            if now.as_ref() == Some(&stamp) && stamp.len <= MAX_STORED_BYTES {
                return Ok(Some((stamp, true)));
            }
            let _ = fs::remove_file(self.copy(number));
            last = Some((stamp, false));
        }
        Ok(last)
    }

    /// The changes since the last check, why they may be incomplete, and new files ignored by Git.
    /// `until` limits this to files modified up to that time, in seconds since 1970.
    fn changes(&self, until: Option<i64>) -> Result<Found, String> {
        let (mut out, mut doubt, mut room) = (Vec::new(), None, MAX_PATCHES_BYTES);
        let mut disk = Disk::new(&self.list.folders);
        let (files, ignored) = self.files(&mut disk)?;
        for path in files {
            let old = self.list.files.get(&path);
            // The file already existed and is no longer ignored, so it was not created by the
            // command.
            let was_ignored =
                |i: &String| path == *i || i.ends_with('/') && path.starts_with(i.as_str());
            if old.is_none() && self.list.ignored.iter().any(was_ignored) {
                continue;
            }
            let now = match Stamp::of(&path, &mut disk) {
                Ok(now) => now,
                Err(e) => {
                    doubt = old.map(|_| format!("can't read {path}: {e}")).or(doubt);
                    continue;
                }
            };
            let late = |s: &Stamp| until.is_some_and(|u| s.changed.0 > u);
            if old.map(|o| &o.0) == now.as_ref() || now.as_ref().is_some_and(late) {
                continue;
            }
            let was = old.map(|(s, number)| (s, s.content(&self.copy(*number))));
            let is = now.as_ref().map(|s| (s, s.content(Path::new(&path))));
            if let (Some((a, Some(x))), Some((b, Some(y)))) = (&was, &is) {
                if a.mode == b.mode && x == y {
                    continue;
                }
            }
            let keep =
                |of: Option<(&Stamp, Option<Vec<u8>>)>| -> Result<Option<SavedFile>, String> {
                    let Some((stamp, content)) = of else {
                        return Ok(None);
                    };
                    let kept = content.map(|c| stage_blob(&self.thread, &c)).transpose();
                    let kept = kept.map_err(|e| format!("can't store {path}: {e}"))?;
                    let len = kept.as_ref().map_or(stamp.len, |k| k.1);
                    Ok(Some(SavedFile {
                        blob: kept.map(|k| k.0),
                        len,
                        mode: stamp.mode,
                    }))
                };
            let (before, after) = (keep(was)?, keep(is)?);
            let mut change = Change {
                path,
                before,
                after,
                added: 0,
                removed: 0,
                patch: String::new(),
            };
            let long = [&change.before, &change.after]
                .into_iter()
                .flatten()
                .any(|k| k.len > MAX_COMPARED_BYTES);
            if long || room == 0 {
                change.patch = MORE.into();
                out.push(change);
                continue;
            }
            // Skip the two header lines that contain the file names.
            for line in change.unified(&self.thread, "").lines().skip(2) {
                change.added += u64::from(line.starts_with('+'));
                change.removed += u64::from(line.starts_with('-'));
                if change.patch.len() + line.len() < MAX_PATCH_BYTES.min(room) {
                    change.patch += &format!("{line}\n");
                } else if !change.patch.ends_with(MORE) {
                    change.patch += MORE;
                }
            }
            room = room.saturating_sub(change.patch.len());
            out.push(change);
        }
        // The directory does not exist if no content has been stored in this thread.
        if out
            .iter()
            .flat_map(|c| [&c.before, &c.after])
            .flatten()
            .any(|k| k.blob.is_some())
        {
            durable_sync_dir(&self.thread.join("blobs"))
                .map_err(|e| format!("can't store the changes: {e}"))?;
        }
        // A path that is tracked, or a directory that contains a tracked file, already existed.
        // Git writes a slash after the name of a directory.
        let known = |new: &String| {
            let next = self.list.files.range(new.clone()..).next();
            next.is_some_and(|f| f.0 == new || (new.ends_with('/') && f.0.starts_with(new)))
        };
        let mut new: Vec<String> = ignored
            .into_iter()
            .filter(|i| !self.list.ignored.contains(i) && !known(i))
            .collect();
        new.retain(|i| !is_hidden(Path::new(i)));
        let is_gone = |i: &&String| {
            none_if_unresolvable(fs::symlink_metadata(i.trim_end_matches('/')))
                .is_ok_and(|m| m.is_none())
        };
        let lost = self.list.ignored.iter().filter(is_gone).cloned().collect();
        Ok(Found {
            files: out,
            doubt,
            ignored: new,
            lost,
        })
    }
}

/// Copy a file without using additional space. Returns `false` if this is not possible between
/// these locations.
#[cfg(target_os = "macos")]
fn clone_file(from: &str, to: &Path) -> io::Result<bool> {
    let file = fs::File::open(from)?;
    let to = std::ffi::CString::new(to.as_os_str().as_bytes())?;
    if unsafe { libc::fclonefileat(file.as_raw_fd(), libc::AT_FDCWD, to.as_ptr(), 0) } == 0 {
        return Ok(true);
    }
    match io::Error::last_os_error() {
        e if matches!(e.raw_os_error(), Some(libc::EXDEV | libc::ENOTSUP)) => Ok(false),
        e => Err(e),
    }
}

#[cfg(not(target_os = "macos"))]
fn clone_file(_: &str, _: &Path) -> io::Result<bool> {
    Ok(false)
}

/// The output of `diff -u` for a file that was created or deleted.
fn whole(sign: char, text: &[u8]) -> Option<String> {
    let text = std::str::from_utf8(text)
        .ok()
        .filter(|t| !t.is_empty() && !t.contains('\0'))?;
    let lines: Vec<&str> = text.split_terminator('\n').collect();
    let range = if lines.len() == 1 {
        "1".into()
    } else {
        format!("1,{}", lines.len())
    };
    let mut out = if sign == '+' {
        format!("@@ -0,0 +{range} @@\n")
    } else {
        format!("@@ -{range} +0,0 @@\n")
    };
    lines.iter().for_each(|l| out += &format!("{sign}{l}\n"));
    if !text.ends_with('\n') {
        out += "\\ No newline at end of file\n";
    }
    Some(out)
}

impl SavedFile {
    /// The stored content, if it was kept and is intact.
    fn read(&self, thread: &Path) -> Option<Vec<u8>> {
        verify_blob_readonly(thread, self.blob.as_ref()?, self.len).ok()
    }
}

impl Change {
    /// Why undo cannot restore the file, if its earlier content is unknown.
    fn why_not_restorable(&self) -> Option<&'static str> {
        match &self.before {
            Some(k) if k.blob.is_none() && k.len > MAX_STORED_BYTES => {
                Some("was too large to be stored")
            }
            Some(k) if k.blob.is_none() => Some("could not be copied before the command"),
            _ => None,
        }
    }

    /// A patch in the format of `diff -u`, with the path relative to `folder`.
    pub fn unified(&self, thread: &Path, folder: &str) -> String {
        // A line break in the file name would add lines to the patch.
        let name =
            relative_path(&self.path, Path::new(folder)).replace(|c: char| c.is_control(), "?");
        let name = name.trim_start_matches('/');
        let side = |k: &Option<SavedFile>, s: &str| {
            k.as_ref()
                .map_or("/dev/null".to_string(), |_| format!("{s}/{name}"))
        };
        let (a, b) = (side(&self.before, "a"), side(&self.after, "b"));
        let file = |k: &Option<SavedFile>| match k {
            None => Some(PathBuf::from("/dev/null")),
            Some(k) => k.blob.as_ref().map(|b| thread.join("blobs").join(b)),
        };
        let text = match (&self.before, &self.after) {
            (None, Some(k)) => k.read(thread).and_then(|t| whole('+', &t)),
            (Some(k), None) => k.read(thread).and_then(|t| whole('-', &t)),
            _ => None,
        };
        if let Some(text) = text {
            return format!("--- {a}\n+++ {b}\n{text}");
        }
        if let (Some(from), Some(to)) = (file(&self.before), file(&self.after)) {
            let mut diff = Command::new("/usr/bin/diff");
            let done = diff
                .args(["-u", "-L", &a, "-L", &b])
                .args([from, to])
                .stdin(Stdio::null())
                .output();
            let out = done
                .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
                .unwrap_or_default();
            if out.starts_with("--- ") {
                return out;
            }
        }
        let what = match (&self.before, &self.after) {
            (None, _) => "empty or binary",
            (Some(k), _) if k.blob.is_none() => "its earlier content was not stored",
            (_, None) => "was empty or binary",
            (Some(x), Some(y)) if x.blob == y.blob && x.blob.is_some() => "permissions changed",
            _ => "binary or too large to display",
        };
        format!("--- {a}\n+++ {b}\n{what}\n")
    }
}

/// A path relative to a directory.
fn relative_path(path: &str, folder: &Path) -> String {
    Path::new(path)
        .strip_prefix(folder)
        .unwrap_or(Path::new(path))
        .to_string_lossy()
        .into_owned()
}

/// Threads that change files in the same directory, or in one of its subdirectories, take turns.
/// The directory itself is locked exclusively and its parents are locked shared. Returns `None` if
/// another thread still holds a conflicting lock at the time `until`.
fn lock_folders(
    folders: &[String],
    until: Option<Instant>,
) -> Result<Option<Vec<ExclusiveLock>>, String> {
    let mut all: BTreeMap<&Path, bool> = BTreeMap::new();
    for folder in folders {
        for up in Path::new(folder).ancestors().skip(1) {
            all.entry(up).or_insert(false);
        }
        all.insert(Path::new(folder), true);
    }
    // Always lock in the same order to prevent deadlocks.
    let mut held = Vec::new();
    for (folder, alone) in all {
        loop {
            match ExclusiveLock::try_folder(folder, alone) {
                Ok(Some(lock)) => break held.push(lock),
                Ok(None) if until.is_none_or(|u| Instant::now() >= u) || is_cancelled() => {
                    return Ok(None)
                }
                Ok(None) => std::thread::sleep(Duration::from_millis(50)),
                // A directory that the user cannot read is not one where the user works.
                Err(_) if !alone => break,
                Err(e) => return Err(format!("{}: {e}", folder.display())),
            }
        }
    }
    Ok(Some(held))
}

/// Run a command and record the changes it made.
pub fn run_and_record<T>(
    before: &mut Option<Before>,
    view: &View,
    journal: &mut Journal,
    id: &str,
    wall: Duration,
    run: impl FnOnce() -> (T, Option<String>),
) -> Result<(T, Option<String>), String> {
    if view.writes().is_empty() {
        return Ok((run().0, None));
    }
    let turn = if view.lead_holds_lock() {
        Ok(Some(Vec::new()))
    } else {
        lock_folders(view.writes(), Some(Instant::now() + wall))
    };
    let _held = match turn? {
        Some(held) => held,
        // The command detects the cancellation itself and does not run.
        None if is_cancelled() => return Ok((run().0, None)),
        None => {
            return Err(
                "timed out waiting for another thread that is changing files in this directory"
                    .into(),
            )
        }
    };
    let before_state = match before {
        Some(state) => state,
        None => {
            let thread = journal
                .dir()
                .ok_or("changing files requires a stored thread")?;
            before.insert(Before::take(thread, view.writes())?)
        }
    };
    // After an error, the next command starts over and reports all files again. The changes of the
    // commands so far are already recorded.
    let NotCopied { files, bytes } = before_state
        .update_copies()
        .inspect_err(|_| *before = None)?;
    if files > 0 {
        journal.append(Record::NotCopied { files, bytes })?;
    }
    // Used for recovery if Skein is killed: the command starts now, not when it was requested.
    if let Some(list_file) = journal
        .dir()
        .map(|d| d.join(COPIES).join(LIST))
        .and_then(|l| fs::File::options().write(true).open(l).ok())
    {
        let _ = list_file.set_modified(std::time::SystemTime::now());
    }
    let (done, doubt) = run();
    // The command has run, so errors from here on do not affect its result.
    let trouble = before
        .as_ref()
        .map_or(Ok(()), |b| record(b, journal, id.to_string(), None, doubt));
    Ok((
        done,
        trouble.err().map(|e| format!("changes_not_kept: {e}")),
    ))
}

/// Record the changes since the last check, or why they are unknown.
fn record(
    b: &Before,
    journal: &mut Journal,
    id: String,
    until: Option<i64>,
    doubt: Option<String>,
) -> Result<(), String> {
    match b.changes(until) {
        Ok(Found {
            files,
            doubt: unsure,
            ignored,
            lost,
        }) => match doubt.or(unsure) {
            None if files.is_empty() && ignored.is_empty() && lost.is_empty() => Ok(()),
            // Skein was killed, but nothing has changed.
            Some(_) if until.is_some() && files.is_empty() => Ok(()),
            doubt => journal.append(Record::Changed {
                id,
                files,
                doubt,
                ignored,
                lost,
            }),
        },
        Err(e) => {
            let doubt = Some(format!("can't determine what a command changed: {e}"));
            journal
                .append(Record::Changed {
                    id,
                    files: Vec::new(),
                    doubt,
                    ignored: Vec::new(),
                    lost: Vec::new(),
                })
                .and(Err(e))
        }
    }
}

/// If Skein was killed during a command, record what the command had changed.
pub fn recover(journal: &mut Journal) -> Result<(), String> {
    const KILLED: &str =
        "Skein was killed while a command was running, so changes made shortly afterwards may not be its own";
    let Some(thread) = journal.dir().map(Path::to_path_buf) else {
        return Ok(());
    };
    let copies = thread.join(COPIES);
    if fs::symlink_metadata(&copies).is_err() {
        return Ok(());
    }
    let list = fs::read(copies.join(LIST))
        .ok()
        .and_then(|l| serde_json::from_slice::<List>(&l).ok());
    let known = |id: &str| {
        journal
            .thread()
            .records
            .iter()
            .any(|r| matches!(r, Record::Changed { id: i, .. } if i == id))
    };
    let open = journal.thread().open_command().filter(|(id, _)| !known(id));
    if let (Some(list), Some((id, at))) = (list, open) {
        // A command runs for at most ten minutes, but may have waited for the directory first. A
        // subagent is active as long as it writes to its journal.
        let written = |f: &Path| fs::metadata(f).map_or(0, |m| m.mtime());
        let of_subagents = subagents::subagent_dirs(&thread)
            .into_iter()
            .map(|h| written(&h.join(FILE)));
        let last = of_subagents.fold(written(&copies.join(LIST)), i64::max);
        let until = Some(at.map_or(i64::MAX, |ms| last.max((ms / 1000) as i64) + 600));
        match reader(&list.folders) {
            // If the comparison fails, `record` stores that the changes are unknown, and the thread
            // can continue.
            Ok(view) => drop(record(
                &Before::with(thread, list, view),
                journal,
                id,
                until,
                Some(KILLED.into()),
            )),
            Err(e) => journal.append(Record::Changed {
                id,
                files: Vec::new(),
                doubt: Some(format!("{KILLED}: {e}")),
                ignored: Vec::new(),
                lost: Vec::new(),
            })?,
        }
    }
    match fs::remove_dir_all(&copies) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => Err(format!("{}: {e}", copies.display())),
        _ => Ok(()),
    }
}

/// The changes made by one turn.
#[derive(Default)]
pub struct Work {
    /// The beginning of the message that started the turn.
    pub asked: String,
    /// The turn was requested by the lead of this subagent, not by the user.
    pub for_lead: bool,
    /// The commands that changed something.
    pub commands: Vec<String>,
    /// Each file once, with its state before the first and after the last change.
    pub files: Vec<Change>,
    /// Why the list may be incomplete or include changes made by something else.
    pub doubt: Option<String>,
    /// Files ignored by Git that the commands created. Undo leaves them in place.
    pub ignored: Vec<String>,
    /// Files ignored by Git that the commands deleted. Undo cannot restore them.
    pub lost: Vec<String>,
    /// Why a later turn may also have changed something, if its changes are unknown.
    pub later: Option<String>,
    /// The directories that the commands could change, regardless of the thread's current
    /// permissions.
    pub writes: Vec<String>,
    /// The turn was undone.
    pub undone: bool,
}

/// The beginning of a text, up to a maximum length.
fn first_words(text: &str) -> String {
    let mut out = String::new();
    for word in text.split_whitespace() {
        if out.chars().count() + word.chars().count() > 27 {
            // A longer word is a path or an address.
            let begin = if out.is_empty() {
                word.chars().take(27).collect()
            } else {
                String::new()
            };
            return out + &begin + " …";
        }
        out += if out.is_empty() { "" } else { " " };
        out += word;
    }
    out
}

/// The last turn that changed anything and was not undone. If there is none, the turn that was
/// undone last. `folder`: the thread's directory.
pub fn last_changes(records: &[Record], folder: &Path) -> Option<Work> {
    #[derive(Default)]
    struct Turn<'a> {
        asked: &'a str,
        for_lead: bool,
        commands: Vec<String>,
        files: BTreeMap<&'a str, Change>,
        doubt: Option<String>,
        ignored: Vec<String>,
        lost: Vec<String>,
        writes: Vec<String>,
    }
    let mut writes: &[String] = &[];
    let is_empty = |t: &Turn| t.files.is_empty();
    let (mut turns, mut undone) = (vec![Turn::default()], None);
    let mut answered = false;
    for record in records {
        match record {
            Record::Receipt {
                outcome: Outcome::Model(reply),
                ..
            } => {
                answered = reply.status == ReplyStatus::Completed && reply.tool_calls.is_empty();
            }
            // Messages sent while the thread is working belong to the same turn.
            Record::Say { note, text, by, .. } if note.is_none() || answered => {
                turns.push(Turn {
                    asked: text,
                    for_lead: *by == Some(Speaker::Lead),
                    ..Turn::default()
                });
            }
            Record::Terms(terms) => writes = &terms.access.writes,
            Record::Changed {
                id,
                files,
                doubt,
                ignored,
                lost,
            } => {
                let Some(turn) = turns.last_mut() else {
                    continue;
                };
                turn.commands.push(id.clone());
                let new: Vec<String> = writes
                    .iter()
                    .filter(|write| !turn.writes.contains(write))
                    .cloned()
                    .collect();
                turn.writes.extend(new);
                turn.ignored.extend_from_slice(ignored);
                turn.lost.extend_from_slice(lost);
                turn.doubt = turn.doubt.take().or(doubt.clone());
                for file in files {
                    let known = turn.files.entry(&file.path).or_insert_with(|| Change {
                        added: 0,
                        removed: 0,
                        patch: String::new(),
                        after: file.before.clone(),
                        ..file.clone()
                    });
                    // The user may have changed the file between two commands, and these changes
                    // must not be lost.
                    if known.after != file.before {
                        let name = relative_path(&file.path, folder);
                        let what = match &file.before {
                            Some(SavedFile { blob: None, .. }) => {
                                format!(
                                    "{name} was not copied between two commands that changed it"
                                )
                            }
                            _ => format!(
                                "{name} was also modified by something else in the meantime"
                            ),
                        };
                        turn.doubt.get_or_insert(what);
                    }
                    known.after.clone_from(&file.after);
                    known.added += file.added;
                    known.removed += file.removed;
                }
                // A file that ends up in its original state counts as unchanged, if both states are
                // known.
                turn.files.retain(|_, change| {
                    change.before != change.after || change.why_not_restorable().is_some()
                });
            }
            Record::Undone { .. } => {
                while let Some(turn) = turns.pop() {
                    if !is_empty(&turn) {
                        undone = Some(turn);
                        break;
                    }
                }
                turns.push(Turn::default());
            }
            _ => {}
        }
    }
    let later = turns
        .iter()
        .rev()
        .take_while(|t| is_empty(t))
        .find_map(|t| t.doubt.clone());
    let left = turns.into_iter().rev().find(|t| !is_empty(t));
    let is_undone = left.is_none();
    left.or(undone).map(|t| Work {
        asked: first_words(t.asked),
        for_lead: t.for_lead,
        commands: t.commands,
        files: t.files.into_values().collect(),
        doubt: t.doubt,
        ignored: t.ignored,
        lost: t.lost,
        later,
        writes: t.writes,
        undone: is_undone,
    })
}

/// The current state of a file, compared with the result of a turn.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Now {
    AsBefore,
    AsAfter,
    /// The path is now a directory.
    Folder,
    Other,
}

/// Whether the file is now as it was before the change, as it was after, or something else, and its
/// current stamp.
fn now(c: &Change, disk: &mut Disk) -> io::Result<(Now, Option<Stamp>)> {
    let now = Stamp::of(&c.path, disk)?;
    let other = now.is_none()
        && disk
            .spelled(Path::new(&c.path))?
            .is_some_and(|p| p == Path::new(&c.path));
    let digest = now
        .as_ref()
        .and_then(|s| s.content(Path::new(&c.path)))
        .map(|b| sha256_hex(&b));
    let is = |k: &Option<SavedFile>| match (k, &now) {
        (None, None) => !other,
        (Some(k), Some(s)) => k.mode == s.mode && k.blob.is_some() && k.blob == digest,
        _ => false,
    };
    let how = match () {
        () if is(&c.before) => Now::AsBefore,
        () if is(&c.after) => Now::AsAfter,
        () if other => Now::Folder,
        () => Now::Other,
    };
    Ok((how, now))
}

impl Work {
    /// The first file whose earlier content is unknown, and why.
    fn not_restorable(&self, folder: &Path) -> Option<String> {
        self.files.iter().find_map(|c| {
            Some(format!(
                "{} {}",
                relative_path(&c.path, folder),
                c.why_not_restorable()?
            ))
        })
    }

    /// Identifies the change, so that undo can be limited to the change that the user has seen.
    pub fn id(&self) -> &str {
        self.commands.last().map_or("", String::as_str)
    }

    /// Whether undo is possible, and whether the changes are still in place, based on the current
    /// files and not on the journal.
    pub fn undo_status(&self, folder: &Path) -> (bool, String) {
        let (mut back, mut other) = (Vec::new(), Vec::new());
        let mut disk = Disk::new(&self.writes);
        for change in &self.files {
            match now(change, &mut disk) {
                Ok((Now::AsBefore, _)) => back.push(relative_path(&change.path, folder)),
                Ok((Now::AsAfter, _)) => {}
                _ => other.push(relative_path(&change.path, folder)),
            }
        }
        let all_back = back.len() == self.files.len();
        if self.undone {
            let state = match all_back {
                true => "undone: the files are in their previous state",
                false => "undone, but the files have been modified since",
            };
            return (false, state.into());
        }
        let obstacle = self
            .doubt
            .clone()
            .or_else(|| self.not_restorable(folder))
            .or_else(|| self.for_lead.then(|| FOR_LEAD.to_string()));
        if let Some(why) = obstacle {
            return (false, format!("undo is not possible: {why}"));
        }
        if all_back {
            let state = "no longer in place: the files are already in their previous state, so undo only marks the change as undone";
            return (true, state.into());
        }
        if !other.is_empty() {
            let files = other.join(", ");
            let state = "undo is not possible, because these files have been modified since";
            return (false, format!("{state}: {files}"));
        }
        let state = match back.is_empty() {
            true => "in place: undo can revert all of it".to_string(),
            false => format!(
                "in place, except for files that are already in their previous state: {}",
                back.join(", ")
            ),
        };
        (true, state)
    }
}

pub const FOR_LEAD: &str =
    "changes that a subagent made for its lead can only be undone in the lead's thread";

/// Restore the files to their state before the last turn that changed any. Nothing is changed
/// unless all files are still as the turn left them and no other process is known to have modified
/// them. If interrupted, undo can be repeated: files that were already restored are skipped, and it
/// is recorded only after all files have been restored. `change`: the change that the user has
/// seen, if any other must not be undone. Returns the result for each file.
pub fn undo(journal: &mut Journal, change: Option<&str>) -> Result<(Work, Vec<String>), String> {
    recover(journal)?;
    let thread = journal
        .dir()
        .ok_or("this thread is not stored")?
        .to_path_buf();
    let folder = journal
        .thread()
        .terms()
        .map_or(PathBuf::new(), |t| PathBuf::from(&t.folder));
    let work = last_changes(&journal.thread().records, &folder).filter(|w| !w.undone);
    let work = work.ok_or("there are no changes left to undo in this thread")?;
    if change.is_some_and(|id| id != work.id()) {
        return Err(
            "nothing was undone: this is no longer the last change of the thread; look at it again"
                .into(),
        );
    }
    if work.for_lead {
        // Changes that a subagent made for its lead are recorded in the lead's thread too, and its
        // model has to be informed.
        return Err(FOR_LEAD.into());
    }
    let refuse = |why: String| Err(format!("nothing was undone: {why}"));
    let Some(_held) = lock_folders(&work.writes, None)? else {
        return refuse("another thread is changing files in this directory; try again when its command is done".into());
    };
    if let Some(why) = work.not_restorable(&folder) {
        return refuse(why);
    }
    let (mut back, mut todo) = (Vec::new(), Vec::new());
    let mut done = Vec::new();
    let mut disk = Disk::new(&work.writes);
    for change in &work.files {
        let name = relative_path(&change.path, &folder);
        let now = match now(change, &mut disk) {
            Err(error) => return refuse(format!("{name}: {error}")),
            Ok((Now::Folder, _)) => {
                return refuse(format!(
                    "{name} is now a directory; move it away and try again"
                ))
            }
            Ok((Now::Other, _)) => return refuse(format!("{name} has been modified since")),
            Ok((Now::AsBefore, _)) => {
                done.push(format!("already in previous state: {name}"));
                back.push(name);
                continue;
            }
            Ok((Now::AsAfter, now)) => now,
        };
        let content = match &change.before {
            None => None,
            Some(SavedFile {
                blob: Some(blob),
                len,
                ..
            }) => Some(verify_blob_readonly(&thread, blob, *len)?),
            Some(_) => return refuse(format!("the earlier content of {name} was not stored")),
        };
        todo.push((name, change, now, content));
    }
    if let Some(doubt) = work.doubt.as_ref().filter(|_| !todo.is_empty()) {
        return refuse(doubt.clone());
    }
    // Delete files first. On a case-insensitive file system, two names that differ only in case
    // refer to the same file.
    todo.sort_by_key(|t| t.3.is_some());
    let mut left = todo.into_iter();
    while let Some((name, c, was, content)) = left.next() {
        let what = if content.is_some() {
            "restored"
        } else {
            "removed"
        };
        // Check the file once more immediately before changing it.
        let result = match Stamp::at(&c.path) {
            Ok(now) if now == was => restore_file(c, content).map_err(|e| e.to_string()),
            Ok(_) => Err("it was modified just now".to_string()),
            Err(e) => Err(e.to_string()),
        };
        if let Err(e) = result {
            if back.is_empty() {
                return refuse(format!("{name}: {e}"));
            }
            let rest: Vec<_> = std::iter::once(name.clone())
                .chain(left.map(|l| l.0))
                .collect();
            return Err(format!(
                "undo is incomplete. {name}: {e}. Restored: {}. Remaining: {}. Run undo again to continue",
                back.join(", "),
                rest.join(", ")
            ));
        }
        done.push(format!("{what} {name}"));
        back.push(name);
    }
    let files = work.files.iter().map(|c| c.path.clone()).collect();
    journal.append(Record::Undone {
        files,
        asked: work.asked.clone(),
        commands: work.commands.clone(),
    })?;
    Ok((work, done))
}

/// Write the file as it was, or remove it if it did not exist then.
fn restore_file(c: &Change, content: Option<Vec<u8>>) -> io::Result<()> {
    let path = Path::new(&c.path);
    let (Some(kept), Some(content)) = (&c.before, content) else {
        return fs::remove_file(path);
    };
    let parent = path.parent().ok_or(io::ErrorKind::InvalidInput)?;
    fs::create_dir_all(parent)?;
    if parent.canonicalize()? != parent {
        return Err(io::Error::other(
            "a symbolic link now points to another directory",
        ));
    }
    let new = parent.join(format!(
        ".skein-{}",
        random_hex().map_err(io::Error::other)?
    ));
    let made = match kept.mode & libc::S_IFMT as u32 == LINK {
        true => symlink(std::ffi::OsStr::from_bytes(&content), &new),
        false => fs::write(&new, content).and_then(|()| {
            fs::set_permissions(&new, fs::Permissions::from_mode(kept.mode & 0o777))
        }),
    };
    made.and_then(|()| fs::rename(&new, path))
        .inspect_err(|_| drop(fs::remove_file(&new)))
}

/// Remove ignored paths covered by an ignored directory. Compares each path with the ignored
/// directories that are prefixes of it, so the work is proportional to the total path length
/// rather than to the product of the two sets.
fn remove_covered_ignored(ignored: &mut BTreeSet<String>) {
    let folders: std::collections::HashSet<&str> = ignored
        .iter()
        .filter(|path| path.ends_with('/'))
        .map(String::as_str)
        .collect();
    let covered: Vec<String> = ignored
        .iter()
        .filter(|path| {
            path.char_indices()
                .filter(|(_, c)| *c == '/')
                .any(|(slash, _)| {
                    let prefix = &path[..=slash];
                    prefix != path.as_str() && folders.contains(prefix)
                })
        })
        .cloned()
        .collect();
    for path in covered {
        ignored.remove(&path);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ignored_folders_cover_only_their_descendants() {
        let mut ignored: BTreeSet<String> = [
            "build/",
            "build/out.o",
            "build/deep/file",
            "other/",
            "other/file",
            "build",
            "root.txt",
        ]
        .into_iter()
        .map(str::to_string)
        .collect();
        remove_covered_ignored(&mut ignored);
        let left: Vec<&str> = ignored.iter().map(String::as_str).collect();
        assert_eq!(left, ["build", "build/", "other/", "root.txt"]);
    }

    #[test]
    fn git_error_detail_prefers_fatal_after_marker_and_ignores_filenames() {
        let marker = "---SKEIN-GIT-ERR---";
        // Filename with embedded newline before the marker must never be reported as stderr.
        let output = "bad\nname\0//\0\n---SKEIN-GIT-ERR---\nfatal: detected dubious ownership\nhint: run git config\n";
        assert_eq!(
            git_error_detail(output, marker),
            Some("fatal: detected dubious ownership")
        );
        // Empty stderr after marker returns None rather than scraping filenames before the marker.
        assert_eq!(
            git_error_detail("a\nb\0\n---SKEIN-GIT-ERR---\n", marker),
            None
        );
        // `cd` failure without marker reports the shell diagnostic directly.
        assert_eq!(
            git_error_detail("cd: no such file or directory: /missing\n", marker),
            Some("cd: no such file or directory: /missing")
        );
    }
}
