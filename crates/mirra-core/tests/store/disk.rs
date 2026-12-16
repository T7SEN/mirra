// SPDX-License-Identifier: GPL-3.0-or-later
// Mirra by T7SEN (https://github.com/T7SEN). Attribution term: see NOTICE.

//! REQ-STORE-01 and REQ-STORE-04: `DiskFs` on a real temp folder.

use mirra_core::catalog::{CACHE_BAD_PATH, CACHE_PATH};
use mirra_core::process::{SESSION_BAD_PATH, SESSION_PATH};

use super::*;

/// Names in `folder` that end in `.tmp`.
fn temp_files(folder: &Path) -> Result<Vec<PathBuf>, std::io::Error> {
    let mut found = Vec::new();
    for entry in std::fs::read_dir(folder)? {
        let path = entry?.path();
        if path.extension().is_some_and(|ext| ext == "tmp") {
            found.push(path);
        }
    }
    Ok(found)
}

/// REQ-STORE-01: the target holds the new bytes and no temp file stays behind, for a new file in
/// a new folder and for a file written over.
#[test]
fn atomic_write_leaves_no_temp() -> TestResult {
    let (_dir, fs) = disk_fs()?;
    let nested = Path::new("cache/games.postcard");

    fs.write_atomic(settings_path(), b"first")?;
    fs.write_atomic(nested, b"cached")?;
    assert_eq!(std::fs::read(fs.resolve(settings_path())?)?, b"first");
    assert_eq!(fs.read(nested)?, b"cached");
    assert!(fs.modified(settings_path()).is_some());
    assert!(temp_files(fs.root())?.is_empty());
    assert!(temp_files(&fs.root().join("cache"))?.is_empty());

    fs.write_atomic(settings_path(), b"second, and longer than the first")?;
    assert_eq!(
        fs.read(settings_path())?,
        b"second, and longer than the first"
    );
    fs.write_atomic(settings_path(), b"3")?;
    assert_eq!(fs.read(settings_path())?, b"3");
    assert!(temp_files(fs.root())?.is_empty());

    // A folder in the target's place makes the rename fail after the temp file exists.
    let blocked = Path::new("blocked.json");
    std::fs::create_dir(fs.resolve(blocked)?)?;
    assert!(matches!(
        fs.write_atomic(blocked, b"never lands"),
        Err(FsError::Io(_))
    ));
    assert!(fs.resolve(blocked)?.is_dir());
    assert!(temp_files(fs.root())?.is_empty());
    Ok(())
}

/// REQ-STORE-01: a temp file left by a crash is truncated and used, never appended to.
#[test]
fn stale_temp_is_replaced() -> TestResult {
    let (_dir, fs) = disk_fs()?;
    let stale = fs.resolve(&temp_name(settings_path()))?;
    std::fs::create_dir_all(fs.root())?;
    std::fs::write(
        &stale,
        b"stale bytes from a crash, longer than the new ones",
    )?;

    fs.write_atomic(settings_path(), b"new")?;
    assert_eq!(fs.read(settings_path())?, b"new");
    assert!(!stale.exists());

    fs.write_atomic(settings_path(), b"newer")?;
    assert_eq!(fs.read(settings_path())?, b"newer");
    assert!(temp_files(fs.root())?.is_empty());
    Ok(())
}

/// REQ-STORE-01: two threads saving the same file at once never share a temp file, so the file
/// always holds one whole payload and no temp file stays behind.
#[test]
fn concurrent_writes_leave_one_whole_file() -> TestResult {
    fn shared_across_threads<T: Send + Sync>(_: &T) {}

    let (_dir, fs) = disk_fs()?;
    shared_across_threads(&fs);
    // Different lengths as well as different bytes, so a mix of the two cannot pass as either.
    let first = vec![b'a'; 4_096];
    let second = vec![b'b'; 6_000];
    let writer = |payload: &[u8]| -> Result<(), FsError> {
        for _ in 0..50 {
            fs.write_atomic(settings_path(), payload)?;
        }
        Ok(())
    };

    std::thread::scope(|scope| -> TestResult {
        let one = scope.spawn(|| writer(&first));
        let two = scope.spawn(|| writer(&second));
        one.join().map_err(|_| "the first writer stopped early")??;
        two.join()
            .map_err(|_| "the second writer stopped early")??;
        Ok(())
    })?;

    let saved = fs.read(settings_path())?;
    assert!(saved == first || saved == second, "{} bytes", saved.len());
    assert!(temp_files(fs.root())?.is_empty());
    Ok(())
}

/// REQ-STORE-04: anything but plain names is refused before any file is touched, and every path
/// the core uses resolves under the data root.
#[test]
fn every_path_is_under_data_root() -> TestResult {
    let (dir, fs) = disk_fs()?;
    let root = fs.root().to_path_buf();

    // `/` is a separator everywhere; `\` and drive prefixes only on Windows.
    let mut refused = vec!["", "../x", "a/../../x", "/x", "./x"];
    if cfg!(windows) {
        refused.extend([
            "..\\x",
            "a\\..\\..\\x",
            "C:\\x",
            "C:x",
            "\\x",
            ".\\x",
            "\\\\?\\C:\\x",
        ]);
    }
    for rel in refused {
        let rel = Path::new(rel);
        // Checked before any write, so a broken resolve fails here instead of writing outside.
        assert_eq!(fs.resolve(rel), Err(FsError::OutsideRoot), "{rel:?}");
        assert_eq!(fs.write_atomic(rel, b"x"), Err(FsError::OutsideRoot));
        assert_eq!(fs.read(rel), Err(FsError::OutsideRoot));
        assert_eq!(fs.modified(rel), None);
        assert_eq!(fs.rename(rel, settings_path()), Err(FsError::OutsideRoot));
        assert_eq!(fs.rename(settings_path(), rel), Err(FsError::OutsideRoot));
    }
    assert_eq!(std::fs::read_dir(dir.path())?.count(), 0);

    let accepted = if cfg!(windows) {
        "cache\\games.postcard"
    } else {
        "cache/games.postcard"
    };
    assert_eq!(
        fs.resolve(Path::new(accepted))?,
        root.join("cache").join("games.postcard")
    );

    let constants = [
        SETTINGS_PATH,
        SETTINGS_BAD_PATH,
        VARIETY_PATH,
        VARIETY_BAD_PATH,
        SESSION_PATH,
        SESSION_BAD_PATH,
        CACHE_PATH,
        CACHE_BAD_PATH,
    ];
    for rel in constants {
        let full = fs.resolve(Path::new(rel))?;
        assert!(full.starts_with(&root), "{rel} resolved to {full:?}");
        assert_ne!(full, root);
        let temp = fs.resolve(&temp_name(Path::new(rel)))?;
        assert!(temp.starts_with(&root), "{rel} temp resolved to {temp:?}");
        assert_eq!(temp.parent(), full.parent());
    }
    Ok(())
}
