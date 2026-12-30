//! Reading and writing settings files in the user's configuration directory.

use super::error::Fail;
use super::output::write_stdout;
use serde_json::value::RawValue;
use serde_json::Value;
use skein::durability::random_hex;
use skein::role::short;
use std::collections::BTreeMap;
use std::fs;
use std::io::Write;
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::Path;

/// The names of all roles or routes in a directory.
pub fn names(folder: &Path) -> Vec<String> {
    let files = fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path());
    let json = files.filter(|p| p.extension().is_some_and(|e| e == "json"));
    let mut names: Vec<String> = json
        .filter_map(|p| Some(p.file_stem()?.to_str()?.to_string()))
        .collect();
    names.sort();
    names
}

/// Write a settings file atomically, by creating a temporary file and renaming it. `before` is the
/// previous content on which the change is based. If it is `None`, the file must not exist yet.
pub fn save(file: &Path, text: &str, before: Option<&str>) -> Result<(), Fail> {
    let bad = |e: std::io::Error| Fail::from(format!("{}: {e}", short(file)));
    // Preserve symlinks: the target is replaced and keeps its permissions. If the user cannot write
    // to the target, the change fails.
    let to = if before.is_some() {
        file.canonicalize().map_err(bad)?
    } else {
        file.to_path_buf()
    };
    let old = before.map(|_| {
        fs::OpenOptions::new()
            .write(true)
            .open(&to)
            .and_then(|f| f.metadata())
    });
    let old = old.transpose().map_err(bad)?;
    let name = to.file_name().unwrap_or_default().to_string_lossy();
    let part = to.with_file_name(format!(".{name}.{}.part", random_hex()?));
    let written = || {
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&part)?;
        if let Some(old) = &old {
            file.set_permissions(old.permissions())?;
        }
        file.write_all(text.as_bytes())?;
        file.sync_all()
    };
    let moved = || match before {
        Some(before) if fs::read_to_string(&to).map_err(bad)? != before => Err(format!(
            "{} was modified by another process, so nothing was written; try again",
            short(file)
        )
        .into()),
        Some(_) => fs::rename(&part, &to).map_err(bad),
        // Unlike a rename, this fails if the file already exists.
        None => fs::hard_link(&part, &to).map_err(bad),
    };
    let done = written().map_err(bad).and_then(|()| moved());
    let _ = fs::remove_file(&part);
    done
}

/// Create a settings file. Never replaces an existing one.
pub fn write_new(config: &Path, file: &str, content: &Value) -> Result<(), Fail> {
    let text = serde_json::to_string_pretty(content).map_err(|e| e.to_string())?;
    if config.join(file).symlink_metadata().is_ok() {
        return Ok(());
    }
    if let Err(e) = save(&config.join(file), &format!("{text}\n"), None) {
        // Another process may have created the file at the same time.
        return if config.join(file).symlink_metadata().is_ok() {
            Ok(())
        } else {
            Err(e)
        };
    }
    write_stdout(&format!("new: {}\n", short(&config.join(file)))).map_err(Fail::from)
}

/// Create a directory that only the user can access.
pub fn private_folder(folder: &Path) -> Result<(), Fail> {
    let made = fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(folder);
    made.map_err(|e| format!("create {}: {e}", folder.display()).into())
}

/// Replace or add one value in the text of a settings file, leaving everything else unchanged.
///
/// The existing value is borrowed as `&RawValue`, so that its byte offset in `text` can be computed
/// without re-serializing the file. The edited text must parse back to the exact expected JSON
/// object before it is returned. The offsets are valid only because the borrowed values point into
/// `text` itself.
pub fn with_value(text: &str, name: &str, new: &Value) -> Option<String> {
    let all: BTreeMap<String, &RawValue> = serde_json::from_str(text).ok()?;
    let words = serde_json::to_string_pretty(new)
        .ok()?
        .replace('\n', "\n  ");
    let changed = match all.get(name) {
        Some(old) => {
            let at = old.get().as_ptr() as usize - text.as_ptr() as usize;
            format!("{}{words}{}", &text[..at], &text[at + old.get().len()..])
        }
        None => text.replacen('{', &format!("{{\n  \"{name}\": {words},"), 1),
    };
    let mut wanted: Value = serde_json::from_str(text).ok()?;
    wanted[name] = new.clone();
    (serde_json::from_str::<Value>(&changed).ok()? == wanted).then_some(changed)
}

/// Remove one value from the text of a settings file, leaving everything else unchanged.
///
/// Uses the byte offsets of the borrowed values within `text` and verifies the result by a JSON
/// round-trip, in the same way as `with_value`.
pub fn without_value(text: &str, name: &str) -> Option<String> {
    let all: BTreeMap<String, &RawValue> = serde_json::from_str(text).ok()?;
    let Some(old) = all.get(name) else {
        return Some(text.to_string());
    };
    let start = old.get().as_ptr() as usize - text.as_ptr() as usize;
    let end = start + old.get().len();
    let key = text[..start].rfind(&format!("\"{name}\""))?;
    let after = text[end..].trim_start();
    let changed = match after.strip_prefix(',') {
        Some(rest) => format!("{}{}", &text[..key], rest.trim_start()),
        None => {
            let before = text[..key].trim_end();
            let before = before.strip_suffix(',').unwrap_or(before);
            format!("{before}{}", &text[end..])
        }
    };
    let mut wanted: Value = serde_json::from_str(text).ok()?;
    wanted.as_object_mut()?.remove(name);
    (serde_json::from_str::<Value>(&changed).ok()? == wanted).then_some(changed)
}

/// Change a settings file, if it has not been modified in the meantime.
pub fn change(file: &Path, before: &str, after: Option<String>, by_hand: &str) -> Result<(), Fail> {
    let after = after.ok_or_else(|| format!("{by_hand} yourself: {}", short(file)))?;
    save(file, &after, Some(before))
}
