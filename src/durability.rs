//! Durable writes, file locks, and content-addressed storage of blobs.
//!
//! `fcntl(F_FULLFSYNC)` on macOS and `fsync(2)` elsewhere ask the operating system to write data to permanent
//! storage. The tests with `SIGKILL` verify atomic writes and recovery from incomplete ones with respect to
//! the page cache. They don't verify behavior after a power failure. FreeBSD with ZFS has not been tested.

use sha2::{Digest, Sha256};
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::ops::Deref;
use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
use std::os::unix::io::AsRawFd;
use std::path::Path;
use std::sync::Mutex;

#[allow(dead_code)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DirSyncOutcome {
    FullFsync,
    FsyncFallback,
    Fsync,
}

/// Synchronize a file using the strongest method available on the platform.
pub fn durable_sync_file(file: &File) -> io::Result<()> {
    #[cfg(target_os = "macos")]
    {
        let fd = file.as_raw_fd();
        let rc = unsafe { libc::fcntl(fd, libc::F_FULLFSYNC) };
        if rc == -1 {
            return Err(io::Error::last_os_error());
        }
        Ok(())
    }
    #[cfg(not(target_os = "macos"))]
    {
        file.sync_all()
    }
}

/// Synchronize a directory after a file was created, renamed or deleted.
pub fn durable_sync_dir(dir: &Path) -> io::Result<DirSyncOutcome> {
    let directory = File::open(dir)?;
    #[cfg(target_os = "macos")]
    {
        let fd = directory.as_raw_fd();
        let result = unsafe { libc::fcntl(fd, libc::F_FULLFSYNC) };
        if result == 0 {
            return Ok(DirSyncOutcome::FullFsync);
        }
        let error = io::Error::last_os_error();
        let raw = error.raw_os_error().unwrap_or(0);
        if raw == libc::ENOTSUP || raw == libc::EINVAL || raw == libc::ENOTTY {
            directory.sync_all()?;
            return Ok(DirSyncOutcome::FsyncFallback);
        }
        Err(error)
    }
    #[cfg(not(target_os = "macos"))]
    {
        directory.sync_all()?;
        Ok(DirSyncOutcome::Fsync)
    }
}

/// Open a file only if it is a regular file. A symbolic link could lead elsewhere, and opening a named pipe
/// would block.
pub fn plain_file(path: &Path, how: &mut OpenOptions) -> io::Result<File> {
    open_plain(path, how).map(|(file, _)| file)
}

fn open_plain(path: &Path, how: &mut OpenOptions) -> io::Result<(File, fs::Metadata)> {
    let file = how
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(path)?;
    let metadata = file.metadata()?;
    if metadata.is_file() {
        Ok((file, metadata))
    } else {
        Err(io::Error::other("not a regular file"))
    }
}

/// Like `plain_file`, for files that are written or locked. The file must not have additional hard links,
/// because another process could then lock or modify it through a different path.
pub fn own_file(path: &Path, how: &mut OpenOptions) -> io::Result<File> {
    let (file, metadata) = open_plain(path, how)?;
    if metadata.nlink() <= 1 && metadata.uid() == unsafe { libc::geteuid() } {
        Ok(file)
    } else {
        Err(io::Error::other(
            "the file has additional hard links or belongs to another user",
        ))
    }
}

/// Whether a process holds the `flock` of a file, without acquiring the lock or creating the file. A file
/// that doesn't exist isn't locked. An error means that the state can't be determined. On macOS and FreeBSD,
/// `fcntl` can detect a `flock` held by another process (flock(2), NOTES).
#[cfg(not(target_os = "linux"))]
pub fn is_locked(path: &Path) -> io::Result<bool> {
    conflicting_lock(path, plain_file).map(|l| l.is_some())
}

/// An exclusive lock on the entire file.
fn whole() -> libc::flock {
    let mut all: libc::flock = unsafe { std::mem::zeroed() };
    all.l_type = libc::F_WRLCK as libc::c_short;
    all.l_whence = libc::SEEK_SET as libc::c_short;
    all
}

/// The lock that prevents this process from locking a file, if any.
fn conflicting_lock(
    path: &Path,
    open: fn(&Path, &mut OpenOptions) -> io::Result<File>,
) -> io::Result<Option<libc::flock>> {
    let file = match open(path, OpenOptions::new().read(true)) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        other => other?,
    };
    let mut ask = whole();
    match unsafe { libc::fcntl(file.as_raw_fd(), libc::F_GETLK, &mut ask) } {
        0 => Ok(Some(ask).filter(|l| l.l_type != libc::F_UNLCK as libc::c_short)),
        _ => Err(io::Error::last_os_error()),
    }
}

/// Inodes (`(dev, ino, briefly)`) currently locked with POSIX `fcntl(F_SETLK)` by this process.
/// Because POSIX record locks are silently dropped if the same process opens and closes any
/// descriptor to the same inode, all in-process lock acquisitions and `holder()` checks serialize
/// on this registry and inspect `symlink_metadata()` before opening a path.
static HELD_POSIX_LOCKS: Mutex<Vec<(u64, u64, bool)>> = Mutex::new(Vec::new());

/// A file held under a process-scoped POSIX `fcntl(F_SETLK)` write lock.
/// Derefs to `File` and unregisters its `(dev, ino)` before closing the descriptor.
#[derive(Debug)]
pub struct PosixLock {
    file: File,
    id: (u64, u64),
}

impl Deref for PosixLock {
    type Target = File;
    fn deref(&self) -> &File {
        &self.file
    }
}

impl Drop for PosixLock {
    fn drop(&mut self) {
        let mut held = HELD_POSIX_LOCKS.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(pos) = held.iter().position(|&(dev, ino, _)| (dev, ino) == self.id) {
            held.swap_remove(pos);
        }
    }
}

/// If this process currently holds a POSIX `fcntl(F_SETLK)` lock on `path`, returns `Some(briefly)`
/// checked via `lstat` without opening or closing any file descriptor.
pub fn held_here(path: &Path) -> Option<bool> {
    let meta = fs::symlink_metadata(path).ok()?;
    let id = (meta.dev(), meta.ino());
    HELD_POSIX_LOCKS
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .iter()
        .find(|&&(dev, ino, _)| (dev, ino) == id)
        .map(|&(_, _, briefly)| briefly)
}

/// Open `path` and acquire its POSIX `fcntl(F_SETLK)` lock under `HELD_POSIX_LOCKS`, rejecting
/// re-entrant acquisition before opening so this process can never open-and-close its own locked
/// inode (which would silently release the POSIX lock).
pub fn hold_path(path: &Path, how: &mut OpenOptions, briefly: bool) -> io::Result<PosixLock> {
    let mut held = HELD_POSIX_LOCKS.lock().unwrap_or_else(|e| e.into_inner());
    if let Ok(meta) = fs::symlink_metadata(path) {
        let id = (meta.dev(), meta.ino());
        if held.iter().any(|&(dev, ino, _)| (dev, ino) == id) {
            return Err(io::Error::from_raw_os_error(libc::EAGAIN));
        }
    }
    let file = own_file(path, how)?;
    let meta = file.metadata()?;
    let id = (meta.dev(), meta.ino());
    if held.iter().any(|&(dev, ino, _)| (dev, ino) == id) {
        return Err(io::Error::from_raw_os_error(libc::EAGAIN));
    }
    match unsafe { libc::fcntl(file.as_raw_fd(), libc::F_SETLK, &whole()) } {
        0 => {
            held.push((id.0, id.1, briefly));
            Ok(PosixLock { file, id })
        }
        _ => Err(io::Error::last_os_error()),
    }
}

/// The process that acquired the lock with `hold_path`. Safe to call even from the locking process
/// itself: if this process holds `path`, returns `Some(own_pid)` without opening or closing the file.
pub fn holder(path: &Path) -> io::Result<Option<libc::pid_t>> {
    let held = HELD_POSIX_LOCKS.lock().unwrap_or_else(|e| e.into_inner());
    if let Ok(meta) = fs::symlink_metadata(path) {
        let id = (meta.dev(), meta.ino());
        if held.iter().any(|&(dev, ino, _)| (dev, ino) == id) {
            return Ok(Some(std::process::id() as libc::pid_t));
        }
    }
    Ok(conflicting_lock(path, own_file)?
        .map(|lock| lock.l_pid)
        .filter(|&pid| pid > 0))
}

/// On Linux, the two types of locks are independent, but both are listed in `/proc/locks`.
#[cfg(target_os = "linux")]
pub fn is_locked(path: &Path) -> io::Result<bool> {
    let metadata = match fs::metadata(path) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(false),
        other => other?,
    };
    listed(
        &fs::read_to_string("/proc/locks")?,
        libc::major(metadata.dev()),
        libc::minor(metadata.dev()),
        metadata.ino(),
    )
}

/// Parse a line such as `1: FLOCK  ADVISORY  WRITE 1234 08:01:5678 0 EOF`. Some file systems report a
/// different device here than `stat` does, so a matching inode on another device is an error, not a match.
#[cfg(any(test, target_os = "linux"))]
fn listed(locks: &str, major: u32, minor: u32, inode: u64) -> io::Result<bool> {
    let mut elsewhere = false;
    for line in locks.lines().filter(|l| l.contains(" FLOCK ")) {
        let Some(file) = line
            .split_whitespace()
            .find(|w| w.matches(':').count() == 2)
        else {
            continue;
        };
        let mut parts = file.split(':');
        let device =
            [parts.next(), parts.next()].map(|p| p.and_then(|p| u32::from_str_radix(p, 16).ok()));
        if parts.next().and_then(|p| p.parse().ok()) == Some(inode) {
            if device == [Some(major), Some(minor)] {
                return Ok(true);
            }
            elsewhere = true;
        }
    }
    if elsewhere {
        Err(io::Error::other(
            "a lock is listed for this inode on a different device",
        ))
    } else {
        Ok(false)
    }
}

/// An exclusive file lock (`flock`), held for the duration of an operation.
pub struct ExclusiveLock {
    _file: File,
}

impl ExclusiveLock {
    /// Returns `None` if another process holds the lock.
    pub fn try_acquire(lock_path: &Path) -> io::Result<Option<Self>> {
        match Self::lock(lock_path, libc::LOCK_EX | libc::LOCK_NB) {
            Ok(held) => Ok(Some(held)),
            Err(e) if e.raw_os_error() == Some(libc::EWOULDBLOCK) => Ok(None),
            Err(e) => Err(e),
        }
    }

    /// Wait for the lock. Use only if the holder's work is limited in time.
    pub fn acquire(lock_path: &Path) -> io::Result<Self> {
        Self::lock(lock_path, libc::LOCK_EX)
    }

    /// Lock a directory itself, without writing to it. `alone`: request an exclusive lock instead of a shared
    /// one. Returns `None` if another process holds a conflicting lock.
    pub fn try_folder(folder: &Path, alone: bool) -> io::Result<Option<Self>> {
        let file = File::open(folder)?;
        let how = if alone { libc::LOCK_EX } else { libc::LOCK_SH };
        match unsafe { libc::flock(file.as_raw_fd(), how | libc::LOCK_NB) } {
            0 => Ok(Some(Self { _file: file })),
            _ => match io::Error::last_os_error() {
                e if e.raw_os_error() == Some(libc::EWOULDBLOCK) => Ok(None),
                e => Err(e),
            },
        }
    }

    /// Whether the locked file is still the one at this path.
    pub fn is(&self, path: &Path) -> bool {
        let same = |a: fs::Metadata, b: fs::Metadata| (a.dev(), a.ino()) == (b.dev(), b.ino());
        self._file
            .metadata()
            .is_ok_and(|a| fs::symlink_metadata(path).is_ok_and(|b| same(a, b)))
    }

    fn lock(lock_path: &Path, how: libc::c_int) -> io::Result<Self> {
        if let Some(parent) = lock_path.parent() {
            fs::create_dir_all(parent)?;
        }
        let file = own_file(
            lock_path,
            OpenOptions::new()
                .create(true)
                .truncate(false)
                .read(true)
                .write(true),
        )?;
        match unsafe { libc::flock(file.as_raw_fd(), how) } {
            0 => Ok(Self { _file: file }),
            _ => Err(io::Error::last_os_error()),
        }
    }
}

/// Terminate the current process with `SIGKILL`. Used only for fault injection in tests.
pub fn trigger_sigkill() -> ! {
    unsafe {
        libc::kill(libc::getpid(), libc::SIGKILL);
    }
    std::process::abort()
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    hex_encode(&hasher.finalize())
}

pub fn hex_encode(bytes: &[u8]) -> String {
    const LUT: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &byte in bytes {
        out.push(LUT[(byte >> 4) as usize] as char);
        out.push(LUT[(byte & 0x0f) as usize] as char);
    }
    out
}

/// 16 random bytes in hexadecimal.
pub fn random_hex() -> Result<String, String> {
    let mut bytes = [0u8; 16];
    if unsafe { libc::getentropy(bytes.as_mut_ptr().cast(), bytes.len()) } != 0 {
        return Err(format!("getentropy: {}", io::Error::last_os_error()));
    }
    Ok(hex_encode(&bytes))
}

/// Store a blob under its digest, durably and before any record refers to it: write a temporary file,
/// synchronize it, verify the digest, rename it and synchronize the directory.
pub fn publish_blob(base_dir: &Path, bytes: &[u8]) -> io::Result<(String, u64)> {
    let blob = store_blob(base_dir, bytes, durable_sync_file)?;
    durable_sync_dir(&base_dir.join("blobs"))?;
    Ok(blob)
}

/// Store one of several blobs. They are durable after a single `durable_sync_dir` of their directory.
pub fn stage_blob(base_dir: &Path, bytes: &[u8]) -> io::Result<(String, u64)> {
    store_blob(base_dir, bytes, |file| {
        match unsafe { libc::fsync(file.as_raw_fd()) } {
            0 => Ok(()),
            _ => Err(io::Error::last_os_error()),
        }
    })
}

fn store_blob(
    base_dir: &Path,
    bytes: &[u8],
    sync: fn(&File) -> io::Result<()>,
) -> io::Result<(String, u64)> {
    let blobs_dir = base_dir.join("blobs");
    fs::create_dir_all(&blobs_dir)?;
    if !fs::symlink_metadata(&blobs_dir)?.is_dir() {
        return Err(io::Error::other("blobs is not a directory"));
    }
    let digest = sha256_hex(bytes);
    let final_path = blobs_dir.join(&digest);

    if final_path.exists() {
        let mut existing = Vec::new();
        plain_file(&final_path, OpenOptions::new().read(true))?.read_to_end(&mut existing)?;
        if sha256_hex(&existing) != digest {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!("corrupted existing blob at {}", final_path.display()),
            ));
        }
        return Ok((digest, bytes.len() as u64));
    }

    let tmp_name = format!(".tmp.{}.{}", std::process::id(), &digest[..16]);
    let tmp_path = blobs_dir.join(tmp_name);
    {
        let mut file = plain_file(
            &tmp_path,
            OpenOptions::new()
                .create(true)
                .truncate(true)
                .write(true)
                .mode(0o600),
        )?;
        file.write_all(bytes)?;
        sync(&file)?;
    }

    let check_bytes = fs::read(&tmp_path)?;
    if sha256_hex(&check_bytes) != digest {
        let _ = fs::remove_file(&tmp_path);
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "staged blob digest mismatch before rename",
        ));
    }

    fs::rename(&tmp_path, &final_path)?;
    Ok((digest, bytes.len() as u64))
}

/// Read a blob and verify its length and digest, without modifying anything.
pub fn verify_blob_readonly(
    base_dir: &Path,
    expected_sha: &str,
    expected_len: u64,
) -> Result<Vec<u8>, String> {
    if expected_sha.len() != 64 || !expected_sha.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(format!("invalid blob sha256: {expected_sha:?}"));
    }
    let path = base_dir.join("blobs").join(expected_sha);
    let file = plain_file(&path, OpenOptions::new().read(true))
        .map_err(|error| format!("dangling blob {expected_sha}: {error}"))?;
    let mut buf = Vec::new();
    file.take(expected_len.saturating_add(1))
        .read_to_end(&mut buf)
        .map_err(|e| format!("read blob {expected_sha}: {e}"))?;
    if buf.len() as u64 != expected_len {
        return Err(format!(
            "blob length mismatch for {expected_sha}: expected {expected_len}, got {}{}",
            buf.len(),
            if buf.len() as u64 > expected_len {
                " or more"
            } else {
                ""
            }
        ));
    }
    let actual = sha256_hex(&buf);
    if actual != expected_sha {
        return Err(format!(
            "blob digest mismatch: expected {expected_sha}, got {actual}"
        ));
    }
    Ok(buf)
}

#[cfg(test)]
mod tests {
    use super::listed;

    #[test]
    fn lock_listing_matches_device_and_inode() {
        let list = "1: POSIX  ADVISORY  WRITE 11 08:01:77 0 EOF\n2: FLOCK  ADVISORY  WRITE 12 fd:0a:5678 0 EOF\n";
        assert!(listed(list, 0xfd, 0x0a, 5678).unwrap());
        assert!(
            !listed(list, 0x08, 0x01, 77).unwrap(),
            "a different type of lock"
        );
        assert!(!listed(list, 0xfd, 0x0a, 567).unwrap());
        assert!(
            listed(list, 0x08, 0x01, 5678).is_err(),
            "the state can't be determined"
        );
    }
}
