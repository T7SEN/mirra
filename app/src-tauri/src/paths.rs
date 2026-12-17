// SPDX-License-Identifier: GPL-3.0-or-later
// Mirra by T7SEN (https://github.com/T7SEN). Attribution term: see NOTICE.

//! Where Mirra keeps its files. Release builds use `%LOCALAPPDATA%\Mirra\data\`; debug builds
//! and the memory spike use `%LOCALAPPDATA%\Mirra-dev\data\`, so they never share a data root.

use std::fs::Metadata;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

/// The folder under `%LOCALAPPDATA%` that holds the data root.
#[cfg(not(any(debug_assertions, feature = "spike")))]
pub const APP_FOLDER: &str = "Mirra";
#[cfg(any(debug_assertions, feature = "spike"))]
pub const APP_FOLDER: &str = "Mirra-dev";

/// Folders under the data root, each relative to it.
pub const GAMES_DIR: &str = "games";
pub const ICONS_DIR: &str = "icons";
pub const LOGS_DIR: &str = "logs";
pub const CACHE_DIR: &str = "cache";
pub const WEBVIEW_DIR: &str = "webview";

/// Windows marks junctions, symlinks and other redirections with this file attribute.
const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;

#[derive(Debug, thiserror::Error)]
pub enum PathError {
    #[error("LOCALAPPDATA is not set")]
    NoLocalAppData,
    #[error("could not create {path}: {source}")]
    Create {
        path: PathBuf,
        source: std::io::Error,
    },
    /// A folder of the layout is a link or junction, which could send writes outside the root.
    #[error("a link or junction is in the way: {0}")]
    Link(PathBuf),
    /// A folder of the layout exists as a file.
    #[error("not a folder: {0}")]
    NotAFolder(PathBuf),
}

/// `%LOCALAPPDATA%\<APP_FOLDER>\data`.
pub fn data_root() -> Result<PathBuf, PathError> {
    let local = std::env::var_os("LOCALAPPDATA").ok_or(PathError::NoLocalAppData)?;
    Ok(PathBuf::from(local).join(APP_FOLDER).join("data"))
}

/// `<root>\games`, the folder every stand-in copy lives under.
pub fn games_root(root: &Path) -> PathBuf {
    root.join(GAMES_DIR)
}

/// Whether `symlink_metadata` describes a link, a junction or any other reparse point.
pub fn is_reparse_point(meta: &Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    meta.file_type().is_symlink() || meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
}

/// Creates the data root and its folders if missing. Each folder must end up a real folder:
/// a link or junction there would carry later writes outside the data root.
pub fn ensure_layout(root: &Path) -> Result<(), PathError> {
    std::fs::create_dir_all(root).map_err(|source| PathError::Create {
        path: root.to_path_buf(),
        source,
    })?;
    for dir in [GAMES_DIR, ICONS_DIR, LOGS_DIR, CACHE_DIR, WEBVIEW_DIR] {
        let path = root.join(dir);
        let meta = match std::fs::symlink_metadata(&path) {
            Ok(meta) => meta,
            Err(e) if e.kind() == ErrorKind::NotFound => {
                match std::fs::create_dir(&path) {
                    Ok(()) => {}
                    // Another writer made it between the check and the create; it is checked
                    // below like any folder that was already there.
                    Err(e) if e.kind() == ErrorKind::AlreadyExists => {}
                    Err(source) => return Err(PathError::Create { path, source }),
                }
                std::fs::symlink_metadata(&path).map_err(|source| PathError::Create {
                    path: path.clone(),
                    source,
                })?
            }
            Err(source) => return Err(PathError::Create { path, source }),
        };
        if is_reparse_point(&meta) {
            return Err(PathError::Link(path));
        }
        if !meta.is_dir() {
            return Err(PathError::NotAFolder(path));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    type TestResult = Result<(), Box<dyn std::error::Error>>;

    #[test]
    fn ensure_layout_creates_every_folder() -> TestResult {
        let tmp = tempfile::tempdir()?;
        let root = tmp.path().join("Mirra-dev").join("data");
        ensure_layout(&root)?;
        for dir in [GAMES_DIR, ICONS_DIR, LOGS_DIR, CACHE_DIR, WEBVIEW_DIR] {
            assert!(root.join(dir).is_dir(), "{dir} is missing");
        }
        // A second run over a finished layout changes nothing and succeeds.
        ensure_layout(&root)?;
        assert_eq!(games_root(&root), root.join("games"));
        Ok(())
    }

    #[test]
    fn ensure_layout_refuses_a_file_where_a_folder_goes() -> TestResult {
        let tmp = tempfile::tempdir()?;
        let root = tmp.path().join("data");
        std::fs::create_dir_all(&root)?;
        std::fs::write(root.join(GAMES_DIR), b"not a folder")?;
        assert!(matches!(
            ensure_layout(&root),
            Err(PathError::NotAFolder(_))
        ));
        Ok(())
    }

    #[test]
    fn ensure_layout_refuses_a_junction() -> TestResult {
        let tmp = tempfile::tempdir()?;
        let root = tmp.path().join("data");
        let outside = tmp.path().join("outside");
        std::fs::create_dir_all(&root)?;
        std::fs::create_dir_all(&outside)?;
        let link = root.join(GAMES_DIR);
        let status = std::process::Command::new("cmd")
            .arg("/C")
            .arg("mklink")
            .arg("/J")
            .arg(&link)
            .arg(&outside)
            .stdout(std::process::Stdio::null())
            .status()?;
        assert!(status.success(), "mklink /J failed: {status}");
        assert!(matches!(ensure_layout(&root), Err(PathError::Link(_))));
        assert_eq!(std::fs::read_dir(&outside)?.count(), 0);
        Ok(())
    }
}
