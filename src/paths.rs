//! Per-user configuration and state paths.

use std::path::PathBuf;

pub fn home() -> Result<PathBuf, String> {
    let home = std::env::var("HOME")
        .ok()
        .filter(|home| std::path::Path::new(home).is_absolute());
    Ok(PathBuf::from(home.ok_or("HOME is not set to a directory")?))
}

pub fn state_folder() -> Result<PathBuf, String> {
    Ok(home()?.join(".local/state/skein"))
}
