// SPDX-License-Identifier: GPL-3.0-or-later
// Mirra by T7SEN (https://github.com/T7SEN). Attribution term: see NOTICE.

mod common;

use std::cell::Cell;
use std::error::Error;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use common::{MemFs, base_time, temp_name};
use mirra_core::store::{
    DiskFs, RECENT_LIMIT, SETTINGS_BAD_PATH, SETTINGS_PATH, Settings, StoreError, ThemeChoice,
    VARIETY_BAD_PATH, VARIETY_PATH, clear_run, load_run, load_settings, push_recent,
    record_finished, save_run, save_settings,
};
use mirra_core::variety::{Phase, Run, RunConfig};
use mirra_core::{Fs, FsError};

type TestResult = Result<(), Box<dyn Error>>;

fn settings_path() -> &'static Path {
    Path::new(SETTINGS_PATH)
}

fn bad_settings_path() -> &'static Path {
    Path::new(SETTINGS_BAD_PATH)
}

/// A data root one folder below the temp folder, so a test can check nothing landed beside it.
fn disk_fs() -> Result<(tempfile::TempDir, DiskFs), std::io::Error> {
    let dir = tempfile::tempdir()?;
    let fs = DiskFs::new(dir.path().join("data"));
    Ok((dir, fs))
}

/// Settings with every field moved off its default.
fn custom_settings() -> Settings {
    Settings {
        theme: ThemeChoice::Aurora,
        launch_at_login: true,
        hotkey: Some("Ctrl+Alt+M".to_owned()),
        library_max_minutes: 90,
        variety: RunConfig {
            count: 12,
            minutes: 3,
            gap_secs: 30,
            skip_played: false,
        },
        pinned: vec![356_875_221_078_245_376, 7],
        recent: vec![4, 3, 2],
        baseline_games: 41,
        baseline_minutes: 12_345,
        tracked_minutes: 67,
        played: vec![9, 8],
        onboarded: true,
    }
}

/// An `Fs` with one scripted answer for reads and one for renames, counting every rename and
/// write so a test can show nothing was replaced.
struct ScriptedFs {
    read: Result<Vec<u8>, FsError>,
    rename: Result<(), FsError>,
    renames: Cell<usize>,
    writes: Cell<usize>,
}

impl ScriptedFs {
    fn new(read: Result<Vec<u8>, FsError>, rename: Result<(), FsError>) -> Self {
        Self {
            read,
            rename,
            renames: Cell::new(0),
            writes: Cell::new(0),
        }
    }
}

impl Fs for ScriptedFs {
    fn read(&self, _rel: &Path) -> Result<Vec<u8>, FsError> {
        self.read.clone()
    }

    fn write_atomic(&self, _rel: &Path, _bytes: &[u8]) -> Result<(), FsError> {
        self.writes.set(self.writes.get() + 1);
        Ok(())
    }

    fn modified(&self, _rel: &Path) -> Option<SystemTime> {
        None
    }

    fn rename(&self, _from: &Path, _to: &Path) -> Result<(), FsError> {
        self.renames.set(self.renames.get() + 1);
        self.rename.clone()
    }
}

/// REQ-STORE-02: no settings file yet gives the defaults, on disk as in memory, and writes
/// nothing.
#[test]
fn defaults_when_missing() -> TestResult {
    let fs = MemFs::new(base_time());
    assert_eq!(load_settings(&fs)?, Settings::default());
    assert_eq!(fs.write_count(), 0);
    assert!(fs.paths().is_empty());

    let defaults = Settings::default();
    assert_eq!(defaults.theme, ThemeChoice::System);
    assert_eq!(defaults.library_max_minutes, 720);
    assert_eq!(defaults.variety, RunConfig::default());
    assert!(defaults.recent.is_empty() && defaults.played.is_empty());
    assert!(!defaults.onboarded && !defaults.launch_at_login);

    let (dir, disk) = disk_fs()?;
    assert_eq!(disk.read(settings_path()), Err(FsError::NotFound));
    assert_eq!(load_settings(&disk)?, Settings::default());
    assert_eq!(std::fs::read_dir(dir.path())?.count(), 0);
    Ok(())
}

/// REQ-STORE-02: a settings file that does not parse is renamed to settings.bad.json, replacing
/// an older one, and the defaults load.
#[test]
fn corrupt_file_is_kept_aside() -> TestResult {
    let (_dir, disk) = disk_fs()?;
    let settings_file = disk.resolve(settings_path())?;
    let bad_file = disk.resolve(bad_settings_path())?;
    disk.write_atomic(bad_settings_path(), b"an older damaged copy")?;
    disk.write_atomic(settings_path(), b"{\"theme\": \"dusk\",")?;

    assert_eq!(load_settings(&disk)?, Settings::default());
    assert_eq!(std::fs::read(&bad_file)?, b"{\"theme\": \"dusk\",");
    assert!(!settings_file.exists());
    // The set-aside copy survives the next load and save.
    assert_eq!(load_settings(&disk)?, Settings::default());
    save_settings(&disk, &custom_settings())?;
    assert_eq!(std::fs::read(&bad_file)?, b"{\"theme\": \"dusk\",");

    let fs = MemFs::new(base_time());
    // Not an object: an array would otherwise fill the fields by position.
    for damaged in [
        &b""[..],
        b"null",
        b"[1,2]",
        b"[]",
        b"[\"dusk\"]",
        b"\"dusk\"",
        b"5",
    ] {
        fs.insert(settings_path(), damaged, base_time());
        assert_eq!(load_settings(&fs)?, Settings::default());
        assert_eq!(fs.contents(bad_settings_path()), Some(damaged.to_vec()));
        assert!(!fs.exists(settings_path()));
    }
    assert_eq!(fs.write_count(), 0);

    let stuck = ScriptedFs::new(
        Ok(b"{".to_vec()),
        Err(FsError::Io("the file is in use".to_owned())),
    );
    assert_eq!(
        load_settings(&stuck),
        Err(StoreError::SetAside(FsError::Io(
            "the file is in use".to_owned()
        )))
    );
    assert_eq!(stuck.writes.get(), 0);
    Ok(())
}

/// REQ-STORE-02: every field saved comes back unchanged, and a failed save leaves the saved file
/// as it was.
#[test]
fn round_trip() -> TestResult {
    let fs = MemFs::new(base_time());
    let settings = custom_settings();
    save_settings(&fs, &settings)?;
    assert_eq!(load_settings(&fs)?, settings);
    // One write, to the settings file only, and the load wrote and renamed nothing.
    assert_eq!(fs.write_count(), 1);
    assert_eq!(fs.paths(), vec![PathBuf::from(SETTINGS_PATH)]);

    let (_dir, disk) = disk_fs()?;
    save_settings(&disk, &settings)?;
    assert_eq!(load_settings(&disk)?, settings);
    save_settings(&disk, &Settings::default())?;
    assert_eq!(load_settings(&disk)?, Settings::default());

    fs.set_fail_writes(true);
    let mut changed = settings.clone();
    changed.theme = ThemeChoice::Oled;
    assert!(matches!(
        save_settings(&fs, &changed),
        Err(StoreError::Write(FsError::Io(_)))
    ));
    assert_eq!(load_settings(&fs)?, settings);
    Ok(())
}

/// REQ-STORE-02: a read that fails for a reason other than a missing file is reported, and
/// nothing is renamed or written, so a later save cannot overwrite a file Mirra could not read.
#[test]
fn read_error_is_reported_not_defaulted() -> TestResult {
    let error = FsError::Io("access is denied".to_owned());
    let fs = ScriptedFs::new(Err(error.clone()), Ok(()));

    assert_eq!(load_settings(&fs), Err(StoreError::Read(error.clone())));
    assert_eq!(load_run(&fs), Err(StoreError::Read(error)));
    assert_eq!(fs.renames.get(), 0);
    assert_eq!(fs.writes.get(), 0);
    Ok(())
}

/// REQ-STORE-03: recent games keep the five newest, newest first, and a repeat moves to the
/// front instead of appearing twice.
#[test]
fn recent_keeps_five_newest() -> TestResult {
    let mut settings = Settings::default();
    for id in 1..=7 {
        push_recent(&mut settings, id);
    }
    assert_eq!(settings.recent, vec![7, 6, 5, 4, 3]);
    assert_eq!(settings.recent.len(), RECENT_LIMIT);

    push_recent(&mut settings, 4);
    assert_eq!(settings.recent, vec![4, 7, 6, 5, 3]);
    push_recent(&mut settings, 4);
    assert_eq!(settings.recent, vec![4, 7, 6, 5, 3]);
    push_recent(&mut settings, 1);
    assert_eq!(settings.recent, vec![1, 4, 7, 6, 5]);
    Ok(())
}

/// REQ-STORE-03: a game a Variety run finishes twice is counted once in played, while every
/// finish adds its minutes.
#[test]
fn played_stays_distinct() -> TestResult {
    let mut settings = Settings::default();
    record_finished(&mut settings, 10, 1);
    record_finished(&mut settings, 11, 2);
    record_finished(&mut settings, 10, 3);
    assert_eq!(settings.played, vec![10, 11]);
    assert_eq!(settings.tracked_minutes, 6);

    settings.tracked_minutes = u64::MAX - 1;
    record_finished(&mut settings, 12, 600);
    assert_eq!(settings.tracked_minutes, u64::MAX);
    assert_eq!(settings.played, vec![10, 11, 12]);
    Ok(())
}

#[path = "store/disk.rs"]
mod disk;
#[path = "store/fields.rs"]
mod fields;
#[path = "store/run.rs"]
mod run;
#[path = "store/run_shape.rs"]
mod run_shape;
