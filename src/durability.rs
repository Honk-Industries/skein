//! Durable writes, file locks, and content-addressed storage of blobs.
//!
//! `fcntl(F_FULLFSYNC)` on macOS and `fsync(2)` elsewhere ask the operating system to write data to
//! permanent storage. The tests with `SIGKILL` verify atomic writes and recovery from incomplete
//! ones with respect to the page cache. They do not verify behavior after a power failure. FreeBSD
//! with ZFS has not been tested.

use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::ops::Deref;
use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
use std::os::unix::io::AsRawFd;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};
use std::sync::{Mutex, Once};

/// How a directory was synchronized, for platforms that offer more than one method.
#[allow(dead_code)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DirSyncOutcome {
    /// `F_FULLFSYNC` succeeded.
    FullFsync,
    /// `F_FULLFSYNC` is not supported here, so `fsync` was used.
    FsyncFallback,
    /// `fsync` was used.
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
        // Not every file system supports `F_FULLFSYNC` on a directory.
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

/// Open a file only if it is a regular file. A symbolic link could lead elsewhere, and opening a
/// named pipe would block.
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

/// Like `plain_file`, for files that are written or locked. The file must not have additional hard
/// links, because another process could then lock or modify it through a different path.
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

/// Whether a process holds the `flock` of a file, without acquiring the lock or creating the file.
/// A file that does not exist is not locked. An error means that the state cannot be determined. On
/// macOS and FreeBSD, `fcntl` can detect a `flock` held by another process (flock(2), NOTES).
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

/// Inodes (`(dev, ino) -> (owner_fd, briefly, extra descriptors)`) currently locked with POSIX
/// `fcntl(F_SETLK)` by this process. Serializes in-process lock acquisition, drop, and `holder()`
/// checks via `symlink_metadata()` before opening any path so this process never drops its own
/// POSIX lock.
type HeldPosixLock = (libc::c_int, bool, Vec<File>);
static HELD_POSIX_LOCKS: Mutex<BTreeMap<(u64, u64), HeldPosixLock>> = Mutex::new(BTreeMap::new());

/// A file held under a process-scoped POSIX `fcntl(F_SETLK)` write lock.
#[derive(Debug)]
pub struct PosixLock {
    file: Option<File>,
    id: (u64, u64),
    path: PathBuf,
}

impl PosixLock {
    /// The path of another file in the directory of the locked one. `None` if the locked file is no
    /// longer at its path, because the directory may then belong to something else.
    pub fn sibling(&self, name: &str) -> Option<PathBuf> {
        (path_id(&self.path) == Some(self.id)).then(|| self.path.with_file_name(name))
    }
}

impl Deref for PosixLock {
    type Target = File;
    fn deref(&self) -> &File {
        self.file
            .as_ref()
            .expect("PosixLock descriptor is only taken in Drop")
    }
}

impl Drop for PosixLock {
    fn drop(&mut self) {
        let mut held = HELD_POSIX_LOCKS.lock().unwrap_or_else(|e| e.into_inner());
        // Close the descriptors while holding `HELD_POSIX_LOCKS` so another thread cannot acquire
        // a lock on the same inode before `close()` runs (which would drop its POSIX record lock).
        if let Some((_, _, extras)) = held.remove(&self.id) {
            drop(self.file.take());
            drop(extras);
        } else {
            drop(self.file.take());
        }
    }
}

/// The device and inode of a path, without following a symbolic link. The pair identifies the file
/// itself, which a rename or a second name does not change.
fn path_id(path: &Path) -> Option<(u64, u64)> {
    fs::symlink_metadata(path).ok().map(|m| (m.dev(), m.ino()))
}

/// Whether this process holds a POSIX `fcntl(F_SETLK)` lock on `path`, and whether it holds the
/// lock only briefly.
pub fn held_here(path: &Path) -> Option<bool> {
    let id = path_id(path)?;
    HELD_POSIX_LOCKS
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .get(&id)
        .map(|entry| entry.1)
}

/// Open `path` and acquire its POSIX `fcntl(F_SETLK)` lock, rejecting re-entrant acquisition.
pub fn hold_path(path: &Path, how: &mut OpenOptions, briefly: bool) -> io::Result<PosixLock> {
    let mut held = HELD_POSIX_LOCKS.lock().unwrap_or_else(|e| e.into_inner());
    if path_id(path).is_some_and(|id| held.contains_key(&id)) {
        return Err(io::Error::from_raw_os_error(libc::EAGAIN));
    }
    let file = own_file(path, how)?;
    let meta = file.metadata()?;
    let id = (meta.dev(), meta.ino());
    if let Some(entry) = held.get_mut(&id) {
        // Closing `file` would drop every POSIX record lock this process holds on `id`. Retain the
        // probe descriptor until the existing lock is released instead.
        entry.2.push(file);
        return Err(io::Error::from_raw_os_error(libc::EAGAIN));
    }
    let fd = file.as_raw_fd();
    if unsafe { libc::fcntl(fd, libc::F_SETLK, &whole()) } != 0 {
        return Err(io::Error::last_os_error());
    }
    held.insert(id, (fd, briefly, Vec::new()));
    Ok(PosixLock {
        file: Some(file),
        id,
        path: path.to_path_buf(),
    })
}

/// The process holding the `fcntl` lock on `path`. Safe to call from the locking process itself.
pub fn holder(path: &Path) -> io::Result<Option<libc::pid_t>> {
    let held = HELD_POSIX_LOCKS.lock().unwrap_or_else(|e| e.into_inner());
    if path_id(path).is_some_and(|id| held.contains_key(&id)) {
        return Ok(Some(std::process::id() as libc::pid_t));
    }
    Ok(conflicting_lock(path, own_file)?
        .map(|lock| lock.l_pid)
        .filter(|&pid| pid > 0))
}

/// On Linux, `flock` and POSIX locks are independent, so both are detected by reading
/// `/proc/locks`.
#[cfg(target_os = "linux")]
pub fn is_locked(path: &Path) -> io::Result<bool> {
    let file = match plain_file(path, OpenOptions::new().read(true)) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(false),
        other => other?,
    };
    let metadata = file.metadata()?;
    listed(
        &fs::read_to_string("/proc/locks")?,
        libc::major(metadata.dev()),
        libc::minor(metadata.dev()),
        metadata.ino(),
    )
}

/// Parse a line such as `1: FLOCK ADVISORY WRITE 1234 08:01:5678 0 EOF` or
/// `2: POSIX ADVISORY WRITE 1234 08:01:5678 0 EOF`. Some file systems report a different device
/// here than `stat` does, so a matching inode on another device is an error, not a match.
#[cfg(any(test, target_os = "linux"))]
fn listed(locks: &str, major: u32, minor: u32, inode: u64) -> io::Result<bool> {
    let mut elsewhere = false;
    for line in locks
        .lines()
        .filter(|l| l.contains(" FLOCK ") || l.contains(" POSIX "))
    {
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

/// Descriptors held under `flock` by this process. A forked child closes its copies so it cannot
/// keep a lock after the parent releases it. The fixed array and spin lock avoid allocation and
/// poisoned mutexes during `fork`.
static HELD_FLOCK_FDS: [AtomicI32; 1024] = [const { AtomicI32::new(-1) }; 1024];
static FLOCK_SPIN: AtomicBool = AtomicBool::new(false);
static FLOCK_ATFORK: Once = Once::new();

fn lock_flock_registry() {
    while FLOCK_SPIN
        .compare_exchange(false, true, Ordering::Acquire, Ordering::Relaxed)
        .is_err()
    {
        std::hint::spin_loop();
    }
}

fn unlock_flock_registry() {
    FLOCK_SPIN.store(false, Ordering::Release);
}

fn untrack_flock_locked(fd: libc::c_int) {
    for slot in &HELD_FLOCK_FDS {
        let _ = slot.compare_exchange(fd, -1, Ordering::AcqRel, Ordering::Relaxed);
    }
}

unsafe extern "C" fn prepare_flock_fork() {
    lock_flock_registry();
}

unsafe extern "C" fn parent_flock_fork() {
    unlock_flock_registry();
}

unsafe extern "C" fn child_flock_fork() {
    for slot in &HELD_FLOCK_FDS {
        let fd = slot.swap(-1, Ordering::Relaxed);
        if fd >= 0 {
            libc::close(fd);
        }
    }
    unlock_flock_registry();
}

fn track_flock(fd: libc::c_int) {
    FLOCK_ATFORK.call_once(|| unsafe {
        libc::pthread_atfork(
            Some(prepare_flock_fork),
            Some(parent_flock_fork),
            Some(child_flock_fork),
        );
    });
    lock_flock_registry();
    let mut stored = false;
    for slot in &HELD_FLOCK_FDS {
        if slot
            .compare_exchange(-1, fd, Ordering::AcqRel, Ordering::Relaxed)
            .is_ok()
        {
            stored = true;
            break;
        }
    }
    unlock_flock_registry();
    assert!(stored, "too many held flock descriptors");
}

/// An exclusive file lock (`flock`), held for the duration of an operation.
pub struct ExclusiveLock {
    _file: Option<File>,
}

impl Drop for ExclusiveLock {
    fn drop(&mut self) {
        lock_flock_registry();
        if let Some(file) = self._file.take() {
            untrack_flock_locked(file.as_raw_fd());
            drop(file);
        }
        unlock_flock_registry();
    }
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

    /// Lock a directory itself, without writing to it. `alone`: request an exclusive lock instead
    /// of a shared one. Returns `None` if another process holds a conflicting lock.
    pub fn try_folder(folder: &Path, alone: bool) -> io::Result<Option<Self>> {
        let file = File::open(folder)?;
        let how = if alone { libc::LOCK_EX } else { libc::LOCK_SH };
        track_flock(file.as_raw_fd());
        match unsafe { libc::flock(file.as_raw_fd(), how | libc::LOCK_NB) } {
            0 => Ok(Some(Self { _file: Some(file) })),
            _ => {
                let error = io::Error::last_os_error();
                lock_flock_registry();
                untrack_flock_locked(file.as_raw_fd());
                unlock_flock_registry();
                match error {
                    e if e.raw_os_error() == Some(libc::EWOULDBLOCK) => Ok(None),
                    e => Err(e),
                }
            }
        }
    }

    /// Whether the locked file is still the one at this path.
    pub fn is(&self, path: &Path) -> bool {
        let same = |a: fs::Metadata, b: fs::Metadata| (a.dev(), a.ino()) == (b.dev(), b.ino());
        self._file.as_ref().is_some_and(|file| {
            file.metadata()
                .is_ok_and(|a| fs::symlink_metadata(path).is_ok_and(|b| same(a, b)))
        })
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
        track_flock(file.as_raw_fd());
        match unsafe { libc::flock(file.as_raw_fd(), how) } {
            0 => Ok(Self { _file: Some(file) }),
            _ => {
                let error = io::Error::last_os_error();
                lock_flock_registry();
                untrack_flock_locked(file.as_raw_fd());
                unlock_flock_registry();
                Err(error)
            }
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

/// The SHA-256 digest of the bytes, in lowercase hexadecimal.
pub fn sha256_hex(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    hex_encode(&hasher.finalize())
}

/// Bytes in lowercase hexadecimal.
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

/// Store a blob under its digest, durably and before any record refers to it: write a temporary
/// file, synchronize it, verify the digest, rename it and synchronize the directory.
pub fn publish_blob(base_dir: &Path, bytes: &[u8]) -> io::Result<(String, u64)> {
    let blob = store_blob(base_dir, bytes, durable_sync_file)?;
    durable_sync_dir(&base_dir.join("blobs"))?;
    Ok(blob)
}

/// Store one of several blobs. They are durable after a single `durable_sync_dir` of their
/// directory.
pub fn stage_blob(base_dir: &Path, bytes: &[u8]) -> io::Result<(String, u64)> {
    store_blob(base_dir, bytes, |file| {
        match unsafe { libc::fsync(file.as_raw_fd()) } {
            0 => Ok(()),
            _ => Err(io::Error::last_os_error()),
        }
    })
}

/// Write a blob under its digest. The caller decides when the file and its directory are durable.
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
    use super::{listed, random_hex, ExclusiveLock};

    struct ChildGuard(libc::pid_t);

    impl Drop for ChildGuard {
        fn drop(&mut self) {
            unsafe {
                libc::kill(self.0, libc::SIGKILL);
                libc::waitpid(self.0, std::ptr::null_mut(), 0);
            }
        }
    }

    #[test]
    fn lock_listing_matches_device_and_inode() {
        let list = "1: POSIX  ADVISORY  WRITE 11 08:01:77 0 EOF\n2: FLOCK  ADVISORY  WRITE 12 fd:0a:5678 0 EOF\n3: OFDLCK ADVISORY WRITE 13 08:01:88 0 EOF\n";
        assert!(listed(list, 0x08, 0x01, 77).unwrap());
        assert!(listed(list, 0xfd, 0x0a, 5678).unwrap());
        assert!(
            !listed(list, 0x08, 0x01, 88).unwrap(),
            "a different type of lock"
        );
        assert!(!listed(list, 0xfd, 0x0a, 567).unwrap());
        assert!(
            listed(list, 0x08, 0x01, 5678).is_err(),
            "the state can't be determined"
        );
    }

    #[test]
    fn exclusive_lock_is_closed_in_a_forked_child() {
        let path = std::env::temp_dir().join(format!(
            "skein-flock-{}-{}",
            std::process::id(),
            random_hex().unwrap()
        ));
        let held = ExclusiveLock::try_acquire(&path).unwrap().unwrap();
        let child = unsafe { libc::fork() };
        assert!(child >= 0, "fork failed");
        if child == 0 {
            loop {
                unsafe { libc::pause() };
            }
        }
        let guard = ChildGuard(child);
        let c_path = std::ffi::CString::new(path.to_str().unwrap()).unwrap();
        drop(held);
        let probe = unsafe { libc::fork() };
        assert!(probe >= 0, "fork failed");
        if probe == 0 {
            let fd = unsafe { libc::open(c_path.as_ptr(), libc::O_RDWR) };
            if fd < 0 {
                unsafe { libc::_exit(2) };
            }
            let rc = unsafe { libc::flock(fd, libc::LOCK_EX | libc::LOCK_NB) };
            unsafe { libc::_exit(if rc == 0 { 0 } else { 1 }) };
        }
        let mut status = 0;
        assert_eq!(unsafe { libc::waitpid(probe, &mut status, 0) }, probe);
        assert!(
            libc::WIFEXITED(status) && libc::WEXITSTATUS(status) == 0,
            "another process could not acquire the released flock: status {status}"
        );
        drop(guard);
        let _ = std::fs::remove_file(path);
    }
}
