//! Per-user configuration and state paths.

use std::path::PathBuf;

/// The user's home directory. `HOME` must name a directory with an absolute path. A relative or
/// missing value is rejected instead of being resolved against the current directory.
pub fn home() -> Result<PathBuf, String> {
    let home = std::env::var("HOME")
        .ok()
        .filter(|home| std::path::Path::new(home).is_absolute());
    Ok(PathBuf::from(home.ok_or("HOME is not set to a directory")?))
}

/// The directory that holds Skein's threads and other state for the current user.
pub fn state_folder() -> Result<PathBuf, String> {
    Ok(home()?.join(".local/state/skein"))
}
