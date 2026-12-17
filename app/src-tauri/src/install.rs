// SPDX-License-Identifier: GPL-3.0-or-later
// Mirra by T7SEN (https://github.com/T7SEN). Attribution term: see NOTICE.

//! Writes the embedded stand-in to a game's path under `data\games\` and deletes stand-ins.
//! The disk half of REQ-SAFE-04 lives here: the core checks a path by its parts, and this file
//! walks it on disk, refusing links and junctions, before anything is created.

use std::fs::{self, OpenOptions};
use std::io::{ErrorKind, Write};
use std::path::{Component, Path, PathBuf};

use mirra_core::LaunchTarget;
use mirra_core::exe_safety::game_path;

use crate::paths::is_reparse_point;

/// The release stand-in, built by build.rs (REQ-STAND-07).
pub static STAND_IN: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/mirra-stand-in.exe"));

/// Windows sets this attribute on folders, links to folders and junctions included.
const FILE_ATTRIBUTE_DIRECTORY: u32 = 0x10;

#[derive(Debug, thiserror::Error)]
pub enum InstallError {
    /// The joined path leaves the games root or fails the core's checks.
    #[error("the game path is not safe")]
    Unsafe,
    /// A folder or file on the way is a link, a junction or another reparse point.
    #[error("a link or junction is in the way: {0}")]
    Link(PathBuf),
    /// Something that must be a folder is a file, or the other way round.
    #[error("unexpected kind of file at {0}")]
    WrongKind(PathBuf),
    #[error("disk error at {path}: {source}")]
    Io {
        path: PathBuf,
        source: std::io::Error,
    },
}

fn io(path: &Path) -> impl FnOnce(std::io::Error) -> InstallError + '_ {
    move |source| InstallError::Io {
        path: path.to_path_buf(),
        source,
    }
}

/// Puts `bytes` at `games_root\<app_id>\<rel_dir>\<file_name>` and returns that absolute path.
/// `games_root` must exist. Each folder is checked or created one at a time from the canonical
/// games root; a link, a junction or a non-folder stops the walk before anything is created. The
/// file is written (temp file in the same folder, then rename) only when it is missing or its
/// bytes differ, so a running copy, which Windows keeps locked, is left as it is.
///
/// The returned path is built on the canonical games root, so on Windows it carries the `\\?\`
/// prefix and differs as text from the core's lexical `game_path`; both name the same file.
pub fn install_stand_in(
    games_root: &Path,
    app_id: u64,
    target: &LaunchTarget,
    bytes: &[u8],
) -> Result<PathBuf, InstallError> {
    let lexical = game_path(games_root, app_id, target).ok_or(InstallError::Unsafe)?;
    let mut segments = Vec::new();
    let relative = lexical
        .strip_prefix(games_root)
        .map_err(|_| InstallError::Unsafe)?;
    for component in relative.components() {
        match component {
            Component::Normal(segment) => segments.push(segment.to_os_string()),
            _ => return Err(InstallError::Unsafe),
        }
    }
    let file_name = segments.pop().ok_or(InstallError::Unsafe)?;

    // A junction at the games root itself would move every copy outside the data root, and the
    // canonical root below would follow it without a word.
    let root_meta = fs::symlink_metadata(games_root).map_err(io(games_root))?;
    if is_reparse_point(&root_meta) {
        return Err(InstallError::Link(games_root.to_path_buf()));
    }
    if !root_meta.is_dir() {
        return Err(InstallError::WrongKind(games_root.to_path_buf()));
    }
    let root = fs::canonicalize(games_root).map_err(io(games_root))?;

    let mut folder = root.clone();
    for segment in &segments {
        folder = enter_folder(&folder.join(segment), &root)?;
    }

    let dest = folder.join(&file_name);
    if !dest.starts_with(&root) {
        return Err(InstallError::Unsafe);
    }
    if !needs_write(&dest, bytes)? {
        return Ok(dest);
    }

    let mut temp_name = file_name;
    temp_name.push(".tmp");
    let temp = folder.join(temp_name);
    clear_stale_temp(&temp)?;
    write_new(&temp, bytes)?;
    fs::rename(&temp, &dest).map_err(|source| {
        let _ = fs::remove_file(&temp);
        InstallError::Io {
            path: dest.clone(),
            source,
        }
    })?;
    Ok(dest)
}

/// Checks `next`, creating it first when missing, and returns its canonical path. Each level is
/// checked before the next is made, so nothing is ever created through a link.
fn enter_folder(next: &Path, root: &Path) -> Result<PathBuf, InstallError> {
    let meta = match fs::symlink_metadata(next) {
        Ok(meta) => meta,
        Err(e) if e.kind() == ErrorKind::NotFound => {
            match fs::create_dir(next) {
                Ok(()) => {}
                // Made by someone else since the check; it is checked like any other folder.
                Err(e) if e.kind() == ErrorKind::AlreadyExists => {}
                Err(source) => return Err(io(next)(source)),
            }
            fs::symlink_metadata(next).map_err(io(next))?
        }
        Err(source) => return Err(io(next)(source)),
    };
    // Reparse first: a junction's metadata is not a folder, and it must read as a link.
    if is_reparse_point(&meta) {
        return Err(InstallError::Link(next.to_path_buf()));
    }
    if !meta.is_dir() {
        return Err(InstallError::WrongKind(next.to_path_buf()));
    }
    let resolved = fs::canonicalize(next).map_err(io(next))?;
    if !resolved.starts_with(root) {
        return Err(InstallError::Unsafe);
    }
    Ok(resolved)
}

/// Whether `dest` is missing or holds other bytes. Refuses a link or a folder at `dest`, so the
/// read never follows one out of the games root.
fn needs_write(dest: &Path, bytes: &[u8]) -> Result<bool, InstallError> {
    match fs::symlink_metadata(dest) {
        Ok(meta) if is_reparse_point(&meta) => Err(InstallError::Link(dest.to_path_buf())),
        Ok(meta) if !meta.is_file() => Err(InstallError::WrongKind(dest.to_path_buf())),
        Ok(meta) => {
            if usize::try_from(meta.len()).ok() != Some(bytes.len()) {
                return Ok(true);
            }
            let existing = fs::read(dest).map_err(io(dest))?;
            Ok(existing != bytes)
        }
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(true),
        Err(source) => Err(io(dest)(source)),
    }
}

/// Removes a temp file left by an earlier failed write. Refuses a link or a folder there.
fn clear_stale_temp(temp: &Path) -> Result<(), InstallError> {
    match fs::symlink_metadata(temp) {
        Ok(meta) if is_reparse_point(&meta) => Err(InstallError::Link(temp.to_path_buf())),
        Ok(meta) if !meta.is_file() => Err(InstallError::WrongKind(temp.to_path_buf())),
        Ok(_) => fs::remove_file(temp).map_err(io(temp)),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(()),
        Err(source) => Err(io(temp)(source)),
    }
}

/// Writes `bytes` to a new file at `temp` and flushes it to disk.
fn write_new(temp: &Path, bytes: &[u8]) -> Result<(), InstallError> {
    // create_new fails on anything that appeared at the name since the check, a link included.
    let written = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(temp)
        .and_then(|mut file| {
            file.write_all(bytes)?;
            file.sync_all()
        });
    written.map_err(|source| {
        // Whatever appeared under the name is not this write's to remove.
        if source.kind() != ErrorKind::AlreadyExists {
            let _ = fs::remove_file(temp);
        }
        InstallError::Io {
            path: temp.to_path_buf(),
            source,
        }
    })
}

/// What `delete_games` did.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Deleted {
    /// Game folders removed.
    pub removed: u32,
    /// Game folders left because their id is in `keep`.
    pub kept: u32,
}

/// Removes every `games_root\<app_id>` folder whose id is not in `keep` (the stand-ins still
/// running). A link or junction inside is removed as a link, never followed.
///
/// Only names Mirra writes count as game folders: the id in plain digits, as `u64` prints it,
/// so `+5` or `007` are left alone. A failure on one folder does not stop the others; the first
/// failure is returned once every folder was tried.
pub fn delete_games(games_root: &Path, keep: &[u64]) -> Result<Deleted, InstallError> {
    use std::os::windows::fs::MetadataExt;

    // A link put in place of the games folder would send the delete somewhere else.
    match fs::symlink_metadata(games_root) {
        Ok(meta) if is_reparse_point(&meta) => {
            return Err(InstallError::Link(games_root.to_path_buf()));
        }
        Ok(meta) if !meta.is_dir() => {
            return Err(InstallError::WrongKind(games_root.to_path_buf()));
        }
        Ok(_) => {}
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Deleted::default()),
        Err(source) => return Err(io(games_root)(source)),
    }
    let entries = match fs::read_dir(games_root) {
        Ok(entries) => entries,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Deleted::default()),
        Err(source) => return Err(io(games_root)(source)),
    };
    let mut done = Deleted::default();
    let mut first_error = None;
    for entry in entries {
        let entry = match entry {
            Ok(entry) => entry,
            Err(source) => {
                first_error.get_or_insert(io(games_root)(source));
                continue;
            }
        };
        let Some(id) = game_id(&entry.file_name()) else {
            continue;
        };
        let path = entry.path();
        let meta = match fs::symlink_metadata(&path) {
            Ok(meta) => meta,
            Err(source) => {
                first_error.get_or_insert(io(&path)(source));
                continue;
            }
        };
        let is_link = is_reparse_point(&meta);
        let is_folder = meta.file_attributes() & FILE_ATTRIBUTE_DIRECTORY != 0;
        if !is_folder {
            continue;
        }
        if keep.contains(&id) {
            done.kept += 1;
            continue;
        }
        // remove_dir on a link removes the link alone; remove_dir_all does not follow links
        // or junctions inside the folder.
        let removed = if is_link {
            fs::remove_dir(&path)
        } else {
            fs::remove_dir_all(&path)
        };
        match removed {
            Ok(()) => done.removed += 1,
            Err(source) => {
                first_error.get_or_insert(io(&path)(source));
            }
        }
    }
    match first_error {
        Some(error) => Err(error),
        None => Ok(done),
    }
}

/// The app id a folder name stands for, when the name is one Mirra would write.
fn game_id(name: &std::ffi::OsStr) -> Option<u64> {
    let name = name.to_str()?;
    let id = name.parse::<u64>().ok()?;
    (id.to_string() == name).then_some(id)
}

#[cfg(test)]
#[path = "install_tests.rs"]
mod tests;
