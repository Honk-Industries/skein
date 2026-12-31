//! Native instruction loading from explicit, authorized files.
//!
//! User instructions come from `AGENTS.md` in the Skein configuration directory. Project
//! instructions come from `AGENTS.md` files in the thread's own directory and its readable
//! ancestors, up to the repository root or the edge of the thread's read view. Files are read
//! directly, without the command output limit, and their exact contents and provenance are
//! journaled before a request uses them.

use crate::durability::sha256_hex;
use crate::sandbox::plain_path;
use crate::terms::Terms;
use serde::{Deserialize, Serialize};
use std::ffi::CString;
use std::fs::{self, File};
use std::io::{self, ErrorKind, Read};
use std::os::fd::{AsRawFd, FromRawFd};
use std::os::unix::ffi::OsStrExt;
use std::path::{Component, Path, PathBuf};

/// The name of an instruction file in the user configuration directory and in project directories.
pub const FILE: &str = "AGENTS.md";
/// The largest single instruction file that Skein reads completely.
pub const MAX_FILE_BYTES: u64 = 256 * 1024;
/// The largest total of instruction files that Skein reads for one thread.
pub const MAX_TOTAL_BYTES: u64 = 1024 * 1024;

/// Where an instruction file came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InstructionSource {
    User,
    Project,
}

impl InstructionSource {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::User => "user",
            Self::Project => "project",
        }
    }
}

/// One complete instruction file, with the provenance needed to reproduce the request.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Instruction {
    pub source: InstructionSource,
    pub path: String,
    pub sha256: String,
    pub bytes: u64,
    pub text: String,
}

/// The code of an error in an instruction file. Only the user can correct the file, so another model
/// or role is not a remedy.
pub const REFUSED: &str = "invalid_instruction_file";

/// Load all authorized instruction files for a thread, in precedence order: the user file first,
/// then project files from the root towards the thread's directory. An online subagent gets no
/// instruction files because it has no access to the user's files.
pub fn load(config: &Path, terms: &Terms) -> Result<Vec<Instruction>, String> {
    load_all(config, terms).map_err(|error| format!("{REFUSED}: {error}"))
}

fn load_all(config: &Path, terms: &Terms) -> Result<Vec<Instruction>, String> {
    if terms.outside() {
        return Ok(Vec::new());
    }
    let mut all = Vec::new();
    let mut total = 0u64;
    let config_root = match config.canonicalize() {
        Ok(root) => Some(root),
        Err(e) if e.kind() == ErrorKind::NotFound => None,
        Err(e) => {
            return Err(format!(
                "configuration directory {} cannot be resolved: {e}",
                config.display()
            ))
        }
    };
    if let Some(root) = &config_root {
        let user = root.join(FILE);
        if let Some(instruction) =
            read_source(&user, InstructionSource::User, std::slice::from_ref(root))?
        {
            total = total.saturating_add(instruction.bytes);
            check_total(total, &instruction.path)?;
            all.push(instruction);
        }
    }
    if !terms.access.reads.is_empty() {
        let folder = Path::new(&terms.folder)
            .canonicalize()
            .map_err(|e| format!("directory {}: {e}", terms.folder))?;
        let mut reads: Vec<PathBuf> = Vec::new();
        for recorded in &terms.access.reads {
            let root = Path::new(recorded)
                .canonicalize()
                .map_err(|e| format!("authorized directory {recorded} cannot be resolved: {e}"))?;
            if !reads.contains(&root) {
                reads.push(root);
            }
        }
        let covered = |dir: &Path| reads.iter().any(|root| dir.starts_with(root));
        if covered(&folder) {
            let mut dirs = Vec::new();
            let mut at = folder.as_path();
            loop {
                if !covered(at) {
                    break;
                }
                dirs.push(at.to_path_buf());
                match fs::symlink_metadata(at.join(".git")) {
                    Ok(_) => break,
                    Err(e) if e.kind() == ErrorKind::NotFound => {}
                    Err(e) => {
                        return Err(format!("directory {}: {e}", at.display()));
                    }
                }
                match at.parent() {
                    Some(parent) if parent != at && covered(parent) => at = parent,
                    _ => break,
                }
            }
            dirs.reverse();
            for dir in dirs {
                let file = dir.join(FILE);
                if let Some(instruction) = read_source(&file, InstructionSource::Project, &reads)? {
                    total = total.saturating_add(instruction.bytes);
                    check_total(total, &instruction.path)?;
                    all.push(instruction);
                }
            }
        }
    }
    Ok(all)
}

fn check_total(total: u64, path: &str) -> Result<(), String> {
    if total > MAX_TOTAL_BYTES {
        return Err(format!(
            "instruction files exceed {MAX_TOTAL_BYTES} bytes in total (at {path}); shorten one of them"
        ));
    }
    Ok(())
}

/// Open one file below `root`, rejecting a symbolic link in any component. Each step uses
/// `openat` with `O_NOFOLLOW`, so an ancestor directory cannot be replaced with a symbolic link
/// between the authorization check and the read.
fn open_under(root: &Path, file: &Path) -> io::Result<File> {
    let relative = file.strip_prefix(root).map_err(|_| {
        io::Error::new(
            ErrorKind::InvalidInput,
            "instruction file is outside the authorized directory",
        )
    })?;
    // Open the canonical root component by component from `/`, with O_NOFOLLOW at every
    // component, so replacing an ancestor with a symbolic link cannot redirect the read.
    let slash = CString::new("/")?;
    let root_fd = unsafe {
        libc::open(
            slash.as_ptr(),
            libc::O_RDONLY | libc::O_DIRECTORY | libc::O_CLOEXEC,
        )
    };
    if root_fd == -1 {
        return Err(io::Error::last_os_error());
    }
    let mut at = unsafe { File::from_raw_fd(root_fd) };
    for component in root.components() {
        let Component::Normal(name) = component else {
            continue;
        };
        let name = CString::new(name.as_bytes())?;
        let fd = unsafe {
            libc::openat(
                at.as_raw_fd(),
                name.as_ptr(),
                libc::O_RDONLY | libc::O_DIRECTORY | libc::O_CLOEXEC | libc::O_NOFOLLOW,
            )
        };
        if fd == -1 {
            return Err(io::Error::last_os_error());
        }
        at = unsafe { File::from_raw_fd(fd) };
    }
    let mut steps = Vec::new();
    for component in relative.components() {
        match component {
            Component::Normal(name) => steps.push(name),
            Component::CurDir => {}
            _ => {
                return Err(io::Error::new(
                    ErrorKind::InvalidInput,
                    "instruction path is not below its authorized directory",
                ))
            }
        }
    }
    if steps.is_empty() {
        return Err(io::Error::new(
            ErrorKind::InvalidInput,
            "instruction path names no file",
        ));
    }
    for (index, step) in steps.iter().enumerate() {
        let name = CString::new(step.as_bytes())?;
        let last = index + 1 == steps.len();
        let mut how = libc::O_RDONLY | libc::O_NOFOLLOW | libc::O_CLOEXEC;
        if last {
            how |= libc::O_NONBLOCK;
        } else {
            how |= libc::O_DIRECTORY;
        }
        let fd = unsafe { libc::openat(at.as_raw_fd(), name.as_ptr(), how) };
        if fd == -1 {
            return Err(io::Error::last_os_error());
        }
        at = unsafe { File::from_raw_fd(fd) };
    }
    Ok(at)
}

/// Describe an instruction file that is a symbolic link, and how to replace it. Many repositories
/// link `AGENTS.md` to a file for another program. Exchanging the two keeps both names.
fn linked(file: &Path) -> String {
    let at = file.display();
    let Ok(target) = fs::read_link(file) else {
        return format!(
            "instruction file {at} is a symbolic link, which Skein doesn't follow; replace it with a regular file"
        );
    };
    let is_sibling = target.components().count() == 1
        && file
            .with_file_name(&target)
            .symlink_metadata()
            .is_ok_and(|metadata| metadata.is_file());
    let to = target.display();
    if is_sibling {
        format!(
            "instruction file {at} is a symbolic link to {to}, which Skein doesn't follow; to keep both names, make {FILE} the regular file and {to} the link"
        )
    } else {
        format!(
            "instruction file {at} is a symbolic link to {to}, which Skein doesn't follow; replace it with a regular file"
        )
    }
}

/// Read one instruction file completely. A symlink, a non-regular file, a path outside the
/// authorized directories, invalid UTF-8, or a file over the limit is refused.
fn read_source(
    file: &Path,
    source: InstructionSource,
    allowed: &[PathBuf],
) -> Result<Option<Instruction>, String> {
    let Some(root) = allowed
        .iter()
        .filter(|root| file.starts_with(root))
        .max_by_key(|root| root.components().count())
    else {
        return Err(format!(
            "instruction file {} is outside the authorized directories",
            file.display()
        ));
    };
    match fs::symlink_metadata(file) {
        Ok(metadata) if metadata.file_type().is_symlink() => return Err(linked(file)),
        Ok(metadata) if !metadata.is_file() => {
            return Err(format!(
                "instruction file {} is not a regular file; remove or rename it",
                file.display()
            ))
        }
        Ok(_) => {}
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(format!("instruction file {}: {e}", file.display())),
    }
    let plain = plain_path(file)?;
    let mut opened = match open_under(root, file) {
        Ok(opened) => opened,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
        Err(e)
            if [libc::ELOOP, libc::ENOTDIR, libc::EMLINK]
                .map(Some)
                .contains(&e.raw_os_error()) =>
        {
            return Err(format!(
                "the path of instruction file {plain} contains a symbolic link, which Skein doesn't follow; replace the link with the file or directory itself"
            ))
        }
        Err(e) => return Err(format!("instruction file {plain}: {e}")),
    };
    let metadata = opened
        .metadata()
        .map_err(|e| format!("instruction file {plain}: {e}"))?;
    if !metadata.is_file() {
        return Err(format!(
            "instruction file {plain} is not a regular file; remove or rename it"
        ));
    }
    if metadata.len() > MAX_FILE_BYTES {
        return Err(format!(
            "instruction file {plain} is {} bytes, larger than the {MAX_FILE_BYTES} byte limit; shorten it",
            metadata.len()
        ));
    }
    let mut bytes = Vec::new();
    opened
        .by_ref()
        .take(MAX_FILE_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| format!("instruction file {plain}: {e}"))?;
    if bytes.len() as u64 > MAX_FILE_BYTES {
        return Err(format!(
            "instruction file {plain} is larger than the {MAX_FILE_BYTES} byte limit; shorten it"
        ));
    }
    let text = String::from_utf8(bytes.clone())
        .map_err(|_| format!("instruction file {plain} is not valid UTF-8; save it as UTF-8"))?;
    if text.trim().is_empty() {
        return Ok(None);
    }
    Ok(Some(Instruction {
        source,
        path: plain,
        sha256: sha256_hex(&bytes),
        bytes: bytes.len() as u64,
        text,
    }))
}

/// The latest instruction snapshot recorded in a journal prefix, if any.
pub fn latest(records: &[crate::journal::Record]) -> Option<&[Instruction]> {
    records.iter().rev().find_map(|record| match record {
        crate::journal::Record::Instructions { instructions } => Some(instructions.as_slice()),
        _ => None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn temp(prefix: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "skein-{prefix}-{}-{}",
            std::process::id(),
            crate::durability::random_hex().unwrap()
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn open_under_rejects_a_symlinked_ancestor() {
        let dir = temp("instructions-ancestor");
        let root = dir.join("root");
        let outside = dir.join("outside");
        fs::create_dir_all(&root).unwrap();
        fs::create_dir_all(&outside).unwrap();
        fs::write(outside.join("AGENTS.md"), "SECRET").unwrap();
        std::os::unix::fs::symlink(&outside, root.join("link")).unwrap();
        let err = open_under(&root, &root.join("link/AGENTS.md")).unwrap_err();
        assert!(
            [libc::ELOOP, libc::ENOTDIR]
                .map(Some)
                .contains(&err.raw_os_error()),
            "{err:?}"
        );
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn open_under_rejects_a_replaced_ancestor() {
        let dir = temp("instructions-root-ancestor");
        let parent = dir.join("parent");
        let root = parent.join("root");
        let outside = dir.join("outside");
        fs::create_dir_all(&root).unwrap();
        fs::create_dir_all(&outside).unwrap();
        fs::write(outside.join("AGENTS.md"), "SECRET").unwrap();
        // The root was canonicalized while `parent` was a real directory.
        let canonical = root.canonicalize().unwrap();
        fs::rename(&parent, dir.join("moved")).unwrap();
        std::os::unix::fs::symlink(&outside, &parent).unwrap();
        let err = open_under(&canonical, &canonical.join("AGENTS.md")).unwrap_err();
        assert!(
            [libc::ELOOP, libc::ENOTDIR]
                .map(Some)
                .contains(&err.raw_os_error()),
            "{err:?}"
        );
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn load_rejects_an_unresolvable_authorized_root_and_configuration() {
        let dir = temp("instructions-unresolvable");
        let config = dir.join("config");
        let work = dir.join("work");
        fs::create_dir_all(&config).unwrap();
        fs::create_dir_all(&work).unwrap();
        let mut terms: Terms = serde_json::from_value(json!({
            "folder": work.to_str().unwrap(),
            "confirmed_providers_version": 2,
            "access": {
                "reads": [work.join("missing").to_str().unwrap()],
                "writes": [],
                "web": false,
                "search": null,
                "subagent_web": false,
                "subagent_search": null,
                "mcp": [],
                "tools": [],
                "subagent_models": [],
                "limits": {
                    "max_requests": 20,
                    "max_tool_calls": 40,
                    "max_wall_seconds": 600,
                    "max_subagent_requests": 100,
                    "max_searches": 40,
                    "max_subagent_concurrency": 8
                },
                "stop": {"warn_usd": "1.00", "stop_usd": "5.00"},
                "command_seconds": 60,
                "max_output_bytes": 16384
            },
            "route": {
                "name": "mock",
                "base_url": "http://127.0.0.1:9/v1",
                "model": "mock",
                "billing": "local",
                "settings": {}
            }
        }))
        .unwrap();
        let err = load(&config, &terms).unwrap_err();
        assert!(
            err.contains("authorized directory") && err.contains("cannot be resolved"),
            "{err}"
        );
        terms.access.reads = vec![work.to_str().unwrap().to_string()];
        let loop_a = dir.join("loop-a");
        let loop_b = dir.join("loop-b");
        std::os::unix::fs::symlink(&loop_b, &loop_a).unwrap();
        std::os::unix::fs::symlink(&loop_a, &loop_b).unwrap();
        terms.access.reads = vec![loop_a.to_str().unwrap().to_string()];
        let err = load(&config, &terms).unwrap_err();
        assert!(
            err.contains("authorized directory") && err.contains("cannot be resolved"),
            "{err}"
        );
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn load_canonicalizes_authorized_read_roots() {
        let dir = temp("instructions-root");
        let config = dir.join("config");
        let work = dir.join("work");
        fs::create_dir_all(&config).unwrap();
        fs::create_dir_all(&work).unwrap();
        fs::write(work.join("AGENTS.md"), "PROJECT RULE").unwrap();
        let link = dir.join("linked-work");
        std::os::unix::fs::symlink(&work, &link).unwrap();
        let terms: Terms = serde_json::from_value(json!({
            "folder": work.to_str().unwrap(),
            "confirmed_providers_version": 2,
            "access": {
                "reads": [link.to_str().unwrap()],
                "writes": [],
                "web": false,
                "search": null,
                "subagent_web": false,
                "subagent_search": null,
                "mcp": [],
                "tools": [],
                "subagent_models": [],
                "limits": {
                    "max_requests": 20,
                    "max_tool_calls": 40,
                    "max_wall_seconds": 600,
                    "max_subagent_requests": 100,
                    "max_searches": 40,
                    "max_subagent_concurrency": 8
                },
                "stop": {"warn_usd": "1.00", "stop_usd": "5.00"},
                "command_seconds": 60,
                "max_output_bytes": 16384
            },
            "route": {
                "name": "mock",
                "base_url": "http://127.0.0.1:9/v1",
                "model": "mock",
                "billing": "local",
                "settings": {}
            }
        }))
        .unwrap();
        let loaded = load(&config, &terms).unwrap();
        assert_eq!(loaded.len(), 1);
        assert_eq!(loaded[0].text, "PROJECT RULE");
        fs::remove_dir_all(&dir).unwrap();
    }
}
