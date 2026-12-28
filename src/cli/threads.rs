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

impl ThreadLocation {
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
        let is_plain = |c: char| c.is_ascii_alphanumeric() || "/._:-".contains(c);
        if word.chars().all(is_plain) {
            word
        } else {
            format!("'{}'", word.replace('\'', "'\\''"))
        }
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
        let path = entry.path();
        if !path.is_dir() {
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
                name,
                dir: dir.clone(),
                path: None,
                subagent: false,
                lead_dir: None,
            });
            for subagent_dir in subagents::subagent_dirs(&dir) {
                if !subagent_dir.join(journal::FILE).is_file() {
                    continue;
                }
                let sub_role = journal::read_role(&subagent_dir).unwrap_or_else(|| role.clone());
                locations.push(ThreadLocation {
                    role: sub_role,
                    lead_role: Some(role.clone()),
                    name: subagents::qualified_name(&subagent_dir),
                    lead_dir: subagents::lead(&subagent_dir).map(Path::to_path_buf),
                    dir: subagent_dir,
                    path: None,
                    subagent: true,
                });
            }
        }
    }
    Ok(locations)
}

/// Find a thread by name, by unambiguous prefix or by path. An ambiguous prefix is an error.
pub fn find_thread(name: &str) -> Result<ThreadLocation, Fail> {
    let not_found = || Fail::from(format!("thread {name:?} not found")).hint("skein list");
    let locations = thread_locations()?;
    let mut matches = locations.clone();
    let (role_filter, bare) = match name.split_once(':') {
        Some((role, bare)) => (Some(role), bare),
        None => (None, name),
    };
    let role_matches = |location: &ThreadLocation| {
        role_filter
            .is_none_or(|role| location.role == role || location.lead_role.as_deref() == Some(role))
    };

    let mut subagent_matches = false;
    for location in &matches {
        if role_matches(location) && location.subagent && location.name.starts_with(bare) {
            subagent_matches = true;
            break;
        }
    }
    if name.contains('/') && !subagent_matches {
        let dir = fs::canonicalize(name).map_err(|_| not_found())?;
        for (index, location) in matches.iter().enumerate() {
            if fs::canonicalize(&location.dir).is_ok_and(|candidate| candidate == dir) {
                return Ok(matches.swap_remove(index));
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
        let name = match dir.file_name() {
            Some(file_name) => file_name.to_string_lossy().into_owned(),
            None => "thread".to_string(),
        };
        let lead_dir = subagents::lead(&dir).map(Path::to_path_buf);
        return Ok(ThreadLocation {
            role: role.unwrap_or_default(),
            lead_role: None,
            name,
            dir,
            path: Some(path),
            subagent: lead_dir.is_some(),
            lead_dir,
        });
    }
    if bare.is_empty() {
        return Err(not_found());
    }

    let wants_subagent = bare.contains('/');
    let mut narrowed = Vec::new();
    for location in matches {
        if role_matches(&location)
            && location.subagent == wants_subagent
            && location.name.starts_with(bare)
        {
            narrowed.push(location);
        }
    }
    let mut exact = Vec::new();
    for location in &narrowed {
        if location.name == bare {
            exact.push(location.clone());
        }
    }
    let final_matches = if exact.is_empty() { narrowed } else { exact };
    match final_matches.len() {
        1 => Ok(final_matches.into_iter().next().expect("length checked")),
        0 => Err(not_found()),
        _ => {
            let mut names = Vec::new();
            for location in &final_matches {
                names.push(location.display_name_among(&locations));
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
    let mut sites = Vec::with_capacity(locations.len());
    for location in &locations {
        sites.push(skein::accounting::ThreadSite {
            dir: location.dir.clone(),
            command_name: location.resolve_thread_argument(&locations),
            subagent: location.subagent,
            lead_dir: location.lead_dir.clone(),
        });
    }
    Ok(sites)
}
