// SPDX-License-Identifier: GPL-3.0-or-later
// Mirra by T7SEN (https://github.com/T7SEN). Attribution term: see NOTICE.

//! REQ-PROC-02: what `Tracker::open` does with the session file the last run left.

use std::time::SystemTime;

use mirra_core::process::SESSION_BAD_PATH;
use mirra_core::{Fs, FsError, cleanup_leftovers};

use super::*;

/// A file system that fails the calls a test names and passes the rest to a `MemFs`, for the
/// errors `MemFs` cannot produce.
struct FlakyFs {
    inner: MemFs,
    read_error: Option<FsError>,
    rename_error: Option<FsError>,
}

impl Fs for FlakyFs {
    fn read(&self, rel: &Path) -> Result<Vec<u8>, FsError> {
        match &self.read_error {
            Some(error) => Err(error.clone()),
            None => self.inner.read(rel),
        }
    }

    fn write_atomic(&self, rel: &Path, bytes: &[u8]) -> Result<(), FsError> {
        self.inner.write_atomic(rel, bytes)
    }

    fn modified(&self, rel: &Path) -> Option<SystemTime> {
        self.inner.modified(rel)
    }

    fn rename(&self, from: &Path, to: &Path) -> Result<(), FsError> {
        match &self.rename_error {
            Some(error) => Err(error.clone()),
            None => self.inner.rename(from, to),
        }
    }
}

/// REQ-PROC-02: of three leftovers, only the one whose PID and creation time match is stopped;
/// the reused PID and the gone one see no terminate call.
#[test]
fn startup_cleans_only_matching_leftovers() -> TestResult {
    let world = World::new();
    world.api.insert(100, 5);
    world.api.insert(200, 7);
    world.write_session(&[
        leftover(GAME_A, 100, 5),
        leftover(GAME_B, 200, 6),
        leftover(GAME_B, 300, 9),
    ])?;

    let (tracker, cleanup) = world.open()?;

    assert_eq!(cleanup.stopped, 1);
    assert_eq!(cleanup.not_ours, 1);
    assert_eq!(cleanup.already_gone, 1);
    assert!(cleanup.kept.is_empty());
    assert_eq!(cleanup.save_error, None);
    assert_eq!(world.api.terminates(), vec![100]);
    assert!(!world.api.is_running(100));
    assert!(world.api.is_running(200));
    assert_eq!(tracker.current(), None);
    assert_eq!(world.session()?, Vec::new());
    Ok(())
}

/// REQ-PROC-02: the leftovers are handled when the tracker opens, before any start, and the first
/// start does not list them again.
#[test]
fn open_cleans_before_first_start() -> TestResult {
    let world = World::new();
    world.api.insert(100, 5);
    world.write_session(&[leftover(GAME_A, 100, 5)])?;

    let (mut tracker, _) = world.open()?;
    assert_eq!(world.api.terminates(), vec![100]);
    assert!(world.api.spawns().is_empty());

    let running = world.start(&mut tracker, GAME_B)?;
    assert_eq!(world.api.terminates(), vec![100]);
    assert_eq!(world.session()?, vec![running]);
    Ok(())
}

/// REQ-PROC-02: a leftover whose terminate keeps failing stays in the session file through later
/// starts and stops, and the next startup tries it again.
#[test]
fn cleanup_keeps_entries_it_could_not_stop() -> TestResult {
    let world = World::new();
    world.api.insert(100, 5);
    let stuck = leftover(GAME_A, 100, 5);
    world.write_session(std::slice::from_ref(&stuck))?;
    world.api.set_fail_terminate(true);

    let (mut tracker, cleanup) = world.open()?;
    assert_eq!(cleanup.stopped, 0);
    assert_eq!(cleanup.kept, vec![stuck.clone()]);
    assert!(world.api.is_running(100));
    assert_eq!(world.session()?, vec![stuck.clone()]);

    let running = world.start(&mut tracker, GAME_B)?;
    assert_eq!(world.session()?, vec![stuck.clone(), running.clone()]);
    // The new stand-in exits by itself, so its stop needs no terminate call.
    world.api.exit(running.proc.pid);
    assert_eq!(tracker.stop(&world.env(), GAME_B)?, StopResult::AlreadyGone);
    assert_eq!(world.session()?, vec![stuck]);

    world.api.set_fail_terminate(false);
    let (_, cleanup) = world.open()?;
    assert_eq!(cleanup.stopped, 1);
    assert!(cleanup.kept.is_empty());
    assert!(!world.api.is_running(100));
    assert_eq!(world.session()?, Vec::new());
    Ok(())
}

/// REQ-PROC-02: a leftover whose process has exited counts as already gone, one Windows will not
/// open counts as not ours, and one whose check fails is kept, all without a terminate call.
#[test]
fn cleanup_counts_gone_and_keeps_failed_checks() -> TestResult {
    let world = World::new();
    world.api.insert(100, 5);
    world.api.insert(200, 7);
    world.api.deny(200);
    let checked = leftover(GAME_A, 100, 5);
    let session = [
        checked.clone(),
        leftover(GAME_B, 200, 7),
        leftover(GAME_B, 300, 9),
    ];
    world.api.set_fail_query(true);

    let cleanup = cleanup_leftovers(&world.api, &session);

    assert_eq!(cleanup.stopped, 0);
    assert_eq!(cleanup.already_gone, 1);
    assert_eq!(cleanup.not_ours, 1);
    assert_eq!(cleanup.kept, vec![checked.clone()]);
    assert!(world.api.terminates().is_empty());
    assert!(world.api.is_running(100));

    // An `open` that fails keeps the entry the same way, and the tracker lists it again.
    world.api.set_fail_query(false);
    world.api.set_fail_open(true);
    world.write_session(std::slice::from_ref(&checked))?;
    let (_, cleanup) = world.open()?;
    assert_eq!(cleanup.kept, vec![checked.clone()]);
    assert_eq!(cleanup.already_gone, 0);
    assert!(world.api.terminates().is_empty());
    assert_eq!(world.session()?, vec![checked]);
    Ok(())
}

/// REQ-PROC-02: a session file that does not parse is moved to `session.bad.json`, replacing an
/// older one, and counts as empty. Read and rename failures are reported, and a failed rewrite
/// still opens the tracker.
#[test]
fn corrupt_session_file_is_kept_aside() -> TestResult {
    let world = World::new();
    world
        .fs
        .insert(Path::new(SESSION_BAD_PATH), b"older", base_time());
    world
        .fs
        .insert(Path::new(SESSION_PATH), b"{not a list", base_time());

    let (tracker, cleanup) = world.open()?;

    assert_eq!(cleanup, Cleanup::default());
    assert_eq!(
        world.fs.contents(Path::new(SESSION_BAD_PATH)),
        Some(b"{not a list".to_vec())
    );
    assert_eq!(world.session()?, Vec::new());
    assert_eq!(tracker.current(), None);
    assert!(world.api.terminates().is_empty());

    // A read error other than a missing file is reported, and nothing is written over the file.
    let flaky = FlakyFs {
        inner: MemFs::new(base_time()),
        read_error: Some(FsError::Io("locked".to_owned())),
        rename_error: None,
    };
    let env = TrackerEnv {
        api: &world.api,
        fs: &flaky,
        clock: &world.clock,
    };
    let result = Tracker::open(&env, games_root());
    assert!(
        matches!(
            &result,
            Err(TrackerError::SessionUnreadable(FsError::Io(_)))
        ),
        "{result:?}"
    );
    assert_eq!(flaky.inner.write_count(), 0);

    // A corrupt file that cannot be moved aside is reported as such, never as unreadable, and
    // is not overwritten.
    let flaky = FlakyFs {
        inner: MemFs::new(base_time()),
        read_error: None,
        rename_error: Some(FsError::Io("in use".to_owned())),
    };
    flaky
        .inner
        .insert(Path::new(SESSION_PATH), b"garbage", base_time());
    let env = TrackerEnv {
        api: &world.api,
        fs: &flaky,
        clock: &world.clock,
    };
    let result = Tracker::open(&env, games_root());
    assert!(
        matches!(&result, Err(TrackerError::SessionSetAside(FsError::Io(_)))),
        "{result:?}"
    );
    assert_eq!(
        flaky.inner.contents(Path::new(SESSION_PATH)),
        Some(b"garbage".to_vec())
    );

    // A rewrite that fails goes into the cleanup, and the tracker still opens.
    let world = World::new();
    world.fs.set_fail_writes(true);
    let (_, cleanup) = world.open()?;
    assert!(
        matches!(cleanup.save_error, Some(FsError::Io(_))),
        "{cleanup:?}"
    );
    Ok(())
}
