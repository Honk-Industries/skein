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
use std::fs::{self, OpenOptions};
use std::io::{ErrorKind, Read};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};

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

/// Load all authorized instruction files for a thread, in precedence order: the user file first,
/// then project files from the root towards the thread's directory. An online subagent gets no
/// instruction files because it has no access to the user's files.
pub fn load(config: &Path, terms: &Terms) -> Result<Vec<Instruction>, String> {
    if terms.outside() {
        return Ok(Vec::new());
    }
    let mut all = Vec::new();
    let mut total = 0u64;
    let config = config
        .canonicalize()
        .map_err(|e| format!("configuration directory {}: {e}", config.display()))?;
    let user = config.join(FILE);
    if let Some(instruction) = read_source(&user, InstructionSource::User, &[config])? {
        total = total.saturating_add(instruction.bytes);
        check_total(total, &instruction.path)?;
        all.push(instruction);
    }
    if !terms.access.reads.is_empty() {
        let folder = Path::new(&terms.folder)
            .canonicalize()
            .map_err(|e| format!("directory {}: {e}", terms.folder))?;
        let reads: Vec<PathBuf> = terms
            .access
            .reads
            .iter()
            .map(PathBuf::from)
            .collect();
        let covered = |dir: &Path| reads.iter().any(|root| dir.starts_with(root));
        if covered(&folder) {
            let mut dirs = Vec::new();
            let mut at = folder.as_path();
            loop {
                if !covered(at) {
                    break;
                }
                dirs.push(at.to_path_buf());
                if at.join(".git").exists() {
                    break;
                }
                match at.parent() {
                    Some(parent) if parent != at && covered(parent) => at = parent,
                    _ => break,
                }
            }
            dirs.reverse();
            for dir in dirs {
                let file = dir.join(FILE);
                if let Some(instruction) =
                    read_source(&file, InstructionSource::Project, &reads)?
                {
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
            "instruction files exceed {MAX_TOTAL_BYTES} bytes in total (at {path})"
        ));
    }
    Ok(())
}

/// Read one instruction file completely. A symlink, a non-regular file, a path outside the
/// authorized directories, invalid UTF-8, or a file over the limit is refused.
fn read_source(
    file: &Path,
    source: InstructionSource,
    allowed: &[PathBuf],
) -> Result<Option<Instruction>, String> {
    let metadata = match fs::symlink_metadata(file) {
        Ok(metadata) => metadata,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(format!("instruction file {}: {e}", file.display())),
    };
    if metadata.file_type().is_symlink() {
        return Err(format!(
            "instruction file {} is a symbolic link, which is not allowed",
            file.display()
        ));
    }
    if !metadata.is_file() {
        return Err(format!(
            "instruction file {} is not a regular file",
            file.display()
        ));
    }
    let canonical = file
        .canonicalize()
        .map_err(|e| format!("instruction file {}: {e}", file.display()))?;
    if !allowed.iter().any(|root| canonical.starts_with(root)) {
        return Err(format!(
            "instruction file {} is outside the authorized directories",
            file.display()
        ));
    }
    let plain = plain_path(&canonical)?;
    let mut opened = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(&canonical)
        .map_err(|e| format!("instruction file {plain}: {e}"))?;
    let metadata = opened
        .metadata()
        .map_err(|e| format!("instruction file {plain}: {e}"))?;
    if !metadata.is_file() {
        return Err(format!("instruction file {plain} is not a regular file"));
    }
    if metadata.len() > MAX_FILE_BYTES {
        return Err(format!(
            "instruction file {plain} is {} bytes, larger than the {MAX_FILE_BYTES} byte limit",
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
            "instruction file {plain} is larger than the {MAX_FILE_BYTES} byte limit"
        ));
    }
    let text = String::from_utf8(bytes.clone())
        .map_err(|_| format!("instruction file {plain} is not valid UTF-8"))?;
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
