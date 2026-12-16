// SPDX-License-Identifier: GPL-3.0-or-later
// Mirra by T7SEN (https://github.com/T7SEN). Attribution term: see NOTICE.

//! Where the spike may write a stand-in. The name rules come from mirra-core's exe_safety, so the
//! spike refuses exactly what the app refuses; this file keeps the disk checks the spike needs
//! on top of them: the debug games root, links and junctions, and folders that resolve outside
//! the root.

use std::fs::{self, Metadata};
use std::io::ErrorKind;
use std::path::{Component, Path, PathBuf};

use mirra_core::Executable;
use mirra_core::exe_safety::{self, RESERVED};

/// Checks a relative executable path and returns its segments, separators normalized to `\`.
pub fn check_relative(name: &str) -> Result<Vec<String>, String> {
    let target = exe_safety::check_relative(name).map_err(|why| why.to_string())?;
    let file = target.file_name.to_lowercase();
    if RESERVED.contains(&file.as_str()) {
        return Err(format!("{file} is a reserved name"));
    }
    // The core keeps its suffix rule private; asking it about a plain win32 executable applies
    // that rule as it is, so the two can never drift apart.
    let exe = Executable {
        name: name.to_owned(),
        os: "win32".to_owned(),
        is_launcher: false,
    };
    if !exe_safety::is_usable(&exe) {
        return Err("the file name does not end in .exe".to_owned());
    }

    let mut segments: Vec<String> = if target.rel_dir.is_empty() {
        Vec::new()
    } else {
        target.rel_dir.split('\\').map(str::to_owned).collect()
    };
    segments.push(target.file_name);
    Ok(segments)
}

/// A Discord application id: ASCII digits only, 1 to 20 of them.
pub fn is_app_id(id: &str) -> bool {
    (1..=20).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_digit())
}

/// The spike always writes under the debug data root, never the release one.
pub fn games_root(local_app_data: &Path) -> Result<PathBuf, String> {
    if !local_app_data.is_absolute() {
        return Err(format!(
            "LOCALAPPDATA is not an absolute path: {}",
            local_app_data.display()
        ));
    }
    Ok(local_app_data.join("Mirra-dev").join("data").join("games"))
}

/// `<games root>\<appId>\<relative path>`, after the id and the path pass their rules.
pub fn destination(local_app_data: &Path, app_id: &str, rel: &str) -> Result<PathBuf, String> {
    if !is_app_id(app_id) {
        return Err(format!("the app id {app_id:?} is not 1 to 20 digits"));
    }
    let segments = check_relative(rel).map_err(|why| format!("{rel:?}: {why}"))?;
    let mut path = games_root(local_app_data)?.join(app_id);
    for segment in segments {
        path.push(segment);
    }
    Ok(path)
}

/// Windows marks junctions, symlinks and other redirections with this file attribute.
#[cfg(windows)]
const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;

/// Whether a `symlink_metadata` result is a link or any reparse point, junctions included.
pub fn is_link_or_reparse(meta: &Metadata) -> bool {
    meta.file_type().is_symlink() || has_reparse_attribute(meta)
}

#[cfg(windows)]
fn has_reparse_attribute(meta: &Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
}

#[cfg(not(windows))]
fn has_reparse_attribute(_meta: &Metadata) -> bool {
    false
}

/// Refuses a folder that is a link, a reparse point or not a folder, or whose canonical path
/// leaves the canonical root. Returns the canonical folder.
fn check_folder(folder: &Path, root: &Path) -> Result<PathBuf, String> {
    let meta = fs::symlink_metadata(folder)
        .map_err(|e| format!("could not read {}: {e}", folder.display()))?;
    if is_link_or_reparse(&meta) {
        return Err(format!(
            "refused: {} is a link or a junction",
            folder.display()
        ));
    }
    if !meta.is_dir() {
        return Err(format!("refused: {} is not a folder", folder.display()));
    }
    let resolved = fs::canonicalize(folder)
        .map_err(|e| format!("could not resolve {}: {e}", folder.display()))?;
    if !resolved.starts_with(root) {
        return Err(format!(
            "refused: {} resolves outside the games root {}",
            folder.display(),
            root.display()
        ));
    }
    Ok(resolved)
}

/// Creates the destination folder one level at a time under the games root. Each level is
/// checked before the next is made, so a junction or link already in the tree is refused before
/// any folder is created through it, and nothing is created outside the root.
pub fn prepare_destination(games_root: &Path, dest: &Path) -> Result<(), String> {
    let parent = dest
        .parent()
        .ok_or_else(|| format!("{} has no parent folder", dest.display()))?;
    let relative = parent.strip_prefix(games_root).map_err(|_| {
        format!(
            "refused: {} is outside the games root {}",
            parent.display(),
            games_root.display()
        )
    })?;
    let mut segments = Vec::new();
    for component in relative.components() {
        match component {
            Component::Normal(segment) => segments.push(segment),
            _ => {
                return Err(format!(
                    "refused: {} is outside the games root {}",
                    parent.display(),
                    games_root.display()
                ));
            }
        }
    }

    fs::create_dir_all(games_root)
        .map_err(|e| format!("could not create {}: {e}", games_root.display()))?;
    let root = fs::canonicalize(games_root)
        .map_err(|e| format!("could not resolve {}: {e}", games_root.display()))?;

    let mut current = root.clone();
    for segment in segments {
        let next = current.join(segment);
        match fs::symlink_metadata(&next) {
            Ok(_) => {}
            Err(e) if e.kind() == ErrorKind::NotFound => {
                fs::create_dir(&next)
                    .map_err(|e| format!("could not create {}: {e}", next.display()))?;
            }
            Err(e) => return Err(format!("could not read {}: {e}", next.display())),
        }
        current = check_folder(&next, &root)?;
    }
    Ok(())
}

#[cfg(test)]
#[path = "pathcheck_tests.rs"]
mod tests;
