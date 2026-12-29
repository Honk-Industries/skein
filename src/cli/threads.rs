//! Thread discovery and time formatting shared by CLI commands.

use super::error::Fail;
use super::paths::state_folder;
use skein::journal;
use skein::role::check_name;
use skein::subagents;
use skein::v1;
use std::fs;
use std::io::IsTerminal;
use std::path::{Path, PathBuf};

/// Whether standard input and output are attached to a terminal.
pub fn is_interactive() -> bool {
    std::io::stdin().is_terminal() && std::io::stdout().is_terminal()
}

#[derive(Clone)]
pub struct ThreadLocation {
    /// Empty for a thread without a role.
    pub role: String,
    /// For a subagent thread, the role directory of its lead (used for `lead_role:lead/subagent` resolution).
    pub lead_role: Option<String>,
    pub name: String,
    pub dir: PathBuf,
    /// The path, if the thread is stored outside the usual directory.
    pub path: Option<String>,
    /// Whether this is a subagent thread stored below its lead.
    pub subagent: bool,
    /// The directory of the lead, for a subagent thread.
    pub lead_dir: Option<PathBuf>,
}

/// Quote a thread argument for a shell if it contains special characters.
pub fn quote_argument(word: &str) -> String {
    let is_plain = |c: char| c.is_ascii_alphanumeric() || "/._:-".contains(c);
    if word.chars().all(is_plain) {
        word.to_string()
    } else {
        format!("'{}'", word.replace('\'', "'\\''"))
    }
}

impl ThreadLocation {
    /// Count top-level thread names once in O(N) so display-name formatting for N threads is O(N) instead of O(N^2).
    pub(super) fn top_name_counts(
        locations: &[ThreadLocation],
    ) -> std::collections::HashMap<&str, usize> {
        let mut counts = std::collections::HashMap::with_capacity(locations.len());
        for loc in locations {
            if !loc.subagent {
                *counts.entry(loc.name.as_str()).or_insert(0) += 1;
            }
        }
        counts
    }

    /// The name to display using a precomputed top-level name count map.
    pub(super) fn display_name_with_counts(
        &self,
        counts: &std::collections::HashMap<&str, usize>,
    ) -> String {
        let top = self.name.split('/').next().unwrap_or("");
        if counts.get(top).copied().unwrap_or(0) <= 1 {
            self.name.clone()
        } else {
            let prefix = self.lead_role.as_deref().unwrap_or(&self.role);
            format!("{prefix}:{}", self.name)
        }
    }

    /// The name to display. Threads in different roles can have the same name.
    pub(super) fn display_name_among(&self, locations: &[ThreadLocation]) -> String {
        let top = self.name.split('/').next().unwrap_or("");
        let mut same_name = 0;
        for other in locations {
            if other.name == top {
                same_name += 1;
            }
        }
        if same_name <= 1 {
            self.name.clone()
        } else {
            let prefix = self.lead_role.as_deref().unwrap_or(&self.role);
            format!("{prefix}:{}", self.name)
        }
    }

    pub fn display_name(&self) -> Result<String, String> {
        let locations = thread_locations()?;
        Ok(self.display_name_among(&locations))
    }

    /// Resolve the thread's unambiguous CLI argument (explicit path or display name among `locations`),
    /// quoting it for a shell if it contains special characters.
    pub fn resolve_thread_argument(&self, locations: &[ThreadLocation]) -> String {
        let word = match &self.path {
            Some(path) => path.clone(),
            None => self.display_name_among(locations),
        };
        quote_argument(&word)
    }

    /// The name as an argument for a command line.
    pub fn command_argument(&self) -> String {
        match &self.path {
            Some(_) => self.resolve_thread_argument(&[]),
            None => match thread_locations() {
                Ok(locations) => self.resolve_thread_argument(&locations),
                Err(_) => self.resolve_thread_argument(&[]),
            },
        }
    }
}

fn directory_names(dir: &Path) -> Result<Vec<String>, String> {
    let entries = match fs::read_dir(dir) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        other => other,
    };
    let entries = entries.map_err(|e| format!("{}: {e}", dir.display()))?;
    let mut names = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|e| format!("{}: {e}", dir.display()))?;
        // Use d_type from getdirentries (zero extra stat syscalls on APFS/macOS), falling back only for symlinks.
        let is_dir = match entry.file_type() {
            Ok(ft) if ft.is_dir() => true,
            Ok(ft) if ft.is_symlink() => entry.path().is_dir(),
            _ => false,
        };
        if !is_dir {
            continue;
        }
        let Some(name) = entry.file_name().into_string().ok() else {
            continue;
        };
        if check_name("name", &name).is_ok() {
            names.push(name);
        }
    }
    Ok(names)
}

/// All stored threads, each followed by its subagents, which are named `lead/subagent`. Directories without a
/// journal are skipped.
pub fn thread_locations() -> Result<Vec<ThreadLocation>, String> {
    let root = state_folder()?.join("threads");
    let mut locations = Vec::new();
    for role in directory_names(&root)? {
        let role_dir = root.join(&role);
        for name in directory_names(&role_dir)? {
            let dir = role_dir.join(&name);
            if !dir.join(journal::FILE).is_file() {
                continue;
            }
            locations.push(ThreadLocation {
                role: role.clone(),
                lead_role: None,
                name: name.clone(),
                dir: dir.clone(),
                path: None,
                subagent: false,
                lead_dir: None,
            });
            for subagent_dir in subagents::subagent_dirs(&dir) {
                if !subagent_dir.join(journal::FILE).is_file() {
                    continue;
                }
                let sub_name = subagent_dir
                    .file_name()
                    .map_or(String::new(), |n| n.to_string_lossy().into_owned());
                let sub_role = journal::read_role(&subagent_dir).unwrap_or_else(|| role.clone());
                locations.push(ThreadLocation {
                    role: sub_role,
                    lead_role: Some(role.clone()),
                    name: format!("{name}/{sub_name}"),
                    lead_dir: Some(dir.clone()),
                    dir: subagent_dir,
                    path: None,
                    subagent: true,
                });
            }
        }
    }
    Ok(locations)
}

/// Resolve an explicit directory path to a `ThreadLocation` in O(1) without scanning all stored threads.
fn find_thread_by_path(name: &str, not_found: &impl Fn() -> Fail) -> Result<ThreadLocation, Fail> {
    let dir = fs::canonicalize(name).map_err(|_| not_found())?;
    let threads_root = state_folder()?.join("threads");
    if let Ok(canon_root) = fs::canonicalize(&threads_root) {
        if let Ok(rel) = dir.strip_prefix(&canon_root) {
            if let Some(parts) = rel
                .components()
                .map(|c| c.as_os_str().to_str())
                .collect::<Option<Vec<&str>>>()
            {
                if dir.join(journal::FILE).is_file() {
                    match parts.as_slice() {
                        [role, thread_name]
                            if check_name("name", role).is_ok()
                                && check_name("name", thread_name).is_ok() =>
                        {
                            return Ok(ThreadLocation {
                                role: (*role).to_string(),
                                lead_role: None,
                                name: (*thread_name).to_string(),
                                dir: threads_root.join(role).join(thread_name),
                                path: None,
                                subagent: false,
                                lead_dir: None,
                            });
                        }
                        [lead_role, lead_name, "helpers", sub_name]
                            if check_name("name", lead_role).is_ok()
                                && check_name("name", lead_name).is_ok()
                                && check_name("name", sub_name).is_ok() =>
                        {
                            let lead_dir = threads_root.join(lead_role).join(lead_name);
                            if lead_dir.join(journal::FILE).is_file() {
                                let sub_dir = lead_dir.join("helpers").join(sub_name);
                                let sub_role = journal::read_role(&sub_dir)
                                    .unwrap_or_else(|| (*lead_role).to_string());
                                return Ok(ThreadLocation {
                                    role: sub_role,
                                    lead_role: Some((*lead_role).to_string()),
                                    name: format!("{lead_name}/{sub_name}"),
                                    dir: sub_dir,
                                    path: None,
                                    subagent: true,
                                    lead_dir: Some(lead_dir),
                                });
                            }
                        }
                        _ => {}
                    }
                }
            }
        }
    }
    if !dir.join(journal::FILE).is_file() && !v1::exists(&dir) {
        return Err(not_found());
    }
    let role = journal::read(&dir)
        .ok()
        .and_then(|(thread, _)| thread.role().map(str::to_string));
    let path = dir
        .to_str()
        .ok_or("the path of the thread is not valid UTF-8")?
        .to_string();
    let thread_name = match dir.file_name() {
        Some(file_name) => file_name.to_string_lossy().into_owned(),
        None => "thread".to_string(),
    };
    let lead_dir = subagents::lead(&dir).map(Path::to_path_buf);
    Ok(ThreadLocation {
        role: role.unwrap_or_default(),
        lead_role: None,
        name: thread_name,
        dir,
        path: Some(path),
        subagent: lead_dir.is_some(),
        lead_dir,
    })
}

/// Find a thread by name, by unambiguous prefix or by path. An ambiguous prefix is an error.
pub fn find_thread(name: &str) -> Result<ThreadLocation, Fail> {
    let not_found = || Fail::from(format!("thread {name:?} not found")).hint("skein list");
    if Path::new(name).is_absolute() {
        return find_thread_by_path(name, &not_found);
    }
    let locations = thread_locations()?;
    find_thread_in(name, &locations)
}

/// Find a thread within an already-enumerated `locations` slice (used by batch `skein show -j`).
pub fn find_thread_in(name: &str, locations: &[ThreadLocation]) -> Result<ThreadLocation, Fail> {
    let not_found = || Fail::from(format!("thread {name:?} not found")).hint("skein list");
    if Path::new(name).is_absolute() {
        return find_thread_by_path(name, &not_found);
    }
    let (role_filter, bare) = match name.split_once(':') {
        Some((role, bare)) => (Some(role), bare),
        None => (None, name),
    };
    let role_matches = |location: &ThreadLocation| {
        role_filter
            .is_none_or(|role| location.role == role || location.lead_role.as_deref() == Some(role))
    };

    let mut subagent_matches = false;
    for location in locations {
        if role_matches(location) && location.subagent && location.name.starts_with(bare) {
            subagent_matches = true;
            break;
        }
    }
    if name.contains('/') && !subagent_matches {
        return find_thread_by_path(name, &not_found);
    }
    if bare.is_empty() {
        return Err(not_found());
    }

    let wants_subagent = bare.contains('/');
    let mut narrowed = Vec::new();
    for location in locations {
        if role_matches(location)
            && location.subagent == wants_subagent
            && location.name.starts_with(bare)
        {
            narrowed.push(location);
        }
    }
    let mut exact = Vec::new();
    for &location in &narrowed {
        if location.name == bare {
            exact.push(location);
        }
    }
    let final_matches = if exact.is_empty() { narrowed } else { exact };
    match final_matches.len() {
        1 => Ok(final_matches[0].clone()),
        0 => Err(not_found()),
        _ => {
            let mut names = Vec::new();
            for location in &final_matches {
                names.push(location.display_name_among(locations));
            }
            names.sort();
            names.truncate(6);
            Err(
                Fail::from(format!("{name:?} is ambiguous: {}", names.join(", ")))
                    .hint("skein list"),
            )
        }
    }
}

pub use skein::frame::tail_problem;
pub use skein::time::{date_days_before, format_time, today_date};

/// The stored threads in the form used by the accounting scan.
pub fn thread_sites() -> Result<Vec<skein::accounting::ThreadSite>, String> {
    let locations = thread_locations()?;
    let counts = ThreadLocation::top_name_counts(&locations);
    let mut sites = Vec::with_capacity(locations.len());
    for location in &locations {
        let word = match &location.path {
            Some(path) => path.clone(),
            None => location.display_name_with_counts(&counts),
        };
        sites.push(skein::accounting::ThreadSite {
            dir: location.dir.clone(),
            command_name: quote_argument(&word),
            subagent: location.subagent,
            lead_dir: location.lead_dir.clone(),
        });
    }
    Ok(sites)
}
