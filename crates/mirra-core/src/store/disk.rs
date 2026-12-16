// SPDX-License-Identifier: GPL-3.0-or-later
// Mirra by T7SEN (https://github.com/T7SEN). Attribution term: see NOTICE.

//! `Fs` on the real disk.

use std::ffi::OsString;
use std::fs::File;
use std::io::{self, Write};
use std::path::{Component, Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::SystemTime;

use crate::traits::{Fs, FsError};

/// `Fs` on the real disk, rooted at the data folder. Only paths made of plain names are
/// accepted, so nothing is read or written outside the root by a lexical check. Links and
/// junctions under the root are left to the shell, which can check them on disk, as for game
/// paths.
///
/// Every write takes one lock, shared by clones, because each file has a single temp name and
/// two writers sharing it could rename a mix of both over the target. A second `DiskFs::new`
/// on the same root has its own lock, so the shell keeps one and clones it.
#[derive(Clone, Debug)]
pub struct DiskFs {
    root: PathBuf,
    write_lock: Arc<Mutex<()>>,
}

impl DiskFs {
    /// A store rooted at `root`; nothing is created until the first write.
    pub fn new(root: PathBuf) -> DiskFs {
        DiskFs {
            root,
            write_lock: Arc::new(Mutex::new(())),
        }
    }

    /// The data folder every relative path is joined to.
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Joins `rel` to the root. Refuses an empty path and any component that is not a plain
    /// name (a drive, a root, `.` or `..`) with `FsError::OutsideRoot`.
    pub fn resolve(&self, rel: &Path) -> Result<PathBuf, FsError> {
        // Pushing name by name keeps one separator style, whether a constant uses `/` or `\`.
        let mut full = self.root.clone();
        let mut names = 0_usize;
        for component in rel.components() {
            match component {
                Component::Normal(name) => {
                    full.push(name);
                    names += 1;
                }
                Component::Prefix(_)
                | Component::RootDir
                | Component::CurDir
                | Component::ParentDir => return Err(FsError::OutsideRoot),
            }
        }
        if names == 0 {
            return Err(FsError::OutsideRoot);
        }
        Ok(full)
    }
}

/// A missing file stays distinct from every other failure, so callers can tell "not there yet"
/// from "there but unreadable".
fn io_error(error: &io::Error) -> FsError {
    if error.kind() == io::ErrorKind::NotFound {
        FsError::NotFound
    } else {
        FsError::Io(error.to_string())
    }
}

/// Takes the file by value so it is closed before this returns, and the rename and the cleanup
/// never meet an open handle.
fn write_and_sync(mut file: File, bytes: &[u8]) -> io::Result<()> {
    file.write_all(bytes)?;
    file.sync_all()
}

fn create_parent(path: &Path) -> Result<(), FsError> {
    match path.parent() {
        Some(parent) => {
            std::fs::create_dir_all(parent).map_err(|error| FsError::Io(error.to_string()))
        }
        None => Ok(()),
    }
}

impl Fs for DiskFs {
    fn read(&self, rel: &Path) -> Result<Vec<u8>, FsError> {
        let path = self.resolve(rel)?;
        std::fs::read(path).map_err(|error| io_error(&error))
    }

    /// The temp file sits in the target's folder because a rename across volumes is a copy, and
    /// a crash during a copy could leave half a file. A stale temp file from a crash is
    /// truncated, never appended to.
    fn write_atomic(&self, rel: &Path, bytes: &[u8]) -> Result<(), FsError> {
        let target = self.resolve(rel)?;
        let mut temp_name = target
            .file_name()
            .map(OsString::from)
            .ok_or(FsError::OutsideRoot)?;
        temp_name.push(".tmp");
        let temp = target.with_file_name(temp_name);
        // A writer that panicked left no state behind the lock, only possibly a temp file that
        // the next write truncates, so a poisoned lock is safe to take.
        let _guard = self
            .write_lock
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        create_parent(&target)?;
        // A temp file that could not be opened is not ours to remove.
        let file = File::create(&temp).map_err(|error| FsError::Io(error.to_string()))?;
        // On Windows `rename` replaces an existing target, so the old file stays until the new
        // one is whole.
        let written = write_and_sync(file, bytes).and_then(|()| std::fs::rename(&temp, &target));
        if let Err(error) = written {
            // Still under the lock, so this never removes another writer's temp file. The write
            // already failed; a temp file that cannot be removed changes nothing the caller can
            // act on, and the next write truncates it.
            let _ = std::fs::remove_file(&temp);
            return Err(FsError::Io(error.to_string()));
        }
        Ok(())
    }

    fn modified(&self, rel: &Path) -> Option<SystemTime> {
        let path = self.resolve(rel).ok()?;
        std::fs::metadata(path).ok()?.modified().ok()
    }

    fn rename(&self, from: &Path, to: &Path) -> Result<(), FsError> {
        let source = self.resolve(from)?;
        let target = self.resolve(to)?;
        create_parent(&target)?;
        std::fs::rename(source, target).map_err(|error| io_error(&error))
    }
}
