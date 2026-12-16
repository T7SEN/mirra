// SPDX-License-Identifier: GPL-3.0-or-later
// Mirra by T7SEN (https://github.com/T7SEN). Attribution term: see NOTICE.

//! REQ-PROC-05: when the session file is written, and what a failed write or spawn leaves.

use mirra_core::FsError;

use super::*;

/// REQ-PROC-05: the session file is rewritten after every start and every stop.
#[test]
fn session_file_written_on_start_and_stop() -> TestResult {
    let world = World::new();
    let (mut tracker, _) = world.open()?;
    let after_open = world.fs.write_count();

    let running = world.start(&mut tracker, GAME_A)?;
    assert_eq!(world.fs.write_count(), after_open + 1);
    assert_eq!(world.session()?, vec![running]);

    tracker.stop(&world.env(), GAME_A)?;
    assert_eq!(world.fs.write_count(), after_open + 2);
    assert_eq!(world.session()?, Vec::new());

    // A stop whose save fails says so, and the stand-in is still stopped.
    let running = world.start(&mut tracker, GAME_A)?;
    assert_eq!(world.fs.write_count(), after_open + 3);
    world.fs.set_fail_writes(true);
    let result = tracker.stop(&world.env(), GAME_A);
    assert!(
        matches!(
            result,
            Err(TrackerError::SessionNotSaved {
                still_running: false,
                found: Some(StopResult::Stopped),
                ..
            })
        ),
        "{result:?}"
    );
    assert_eq!(world.fs.write_count(), after_open + 4);
    assert!(!world.api.is_running(running.proc.pid));
    assert_eq!(tracker.current(), None);
    assert_eq!(world.session()?, vec![running]);
    Ok(())
}

/// REQ-PROC-05: when the session file cannot be saved after a start, the new stand-in is stopped
/// again, and the error says whether it is still running.
#[test]
fn unsaved_session_stops_new_stand_in() -> TestResult {
    let world = World::new();
    let (mut tracker, _) = world.open()?;
    world.fs.set_fail_writes(true);

    let result = world.start(&mut tracker, GAME_A);

    assert!(
        matches!(
            result,
            Err(TrackerError::SessionNotSaved {
                still_running: false,
                found: Some(StopResult::Stopped),
                error: FsError::Io(_),
            })
        ),
        "{result:?}"
    );
    let spawns = world.api.spawns().len();
    let terminates = world.api.terminates();
    assert_eq!(spawns, 1);
    let [pid] = terminates.as_slice() else {
        return Err(format!("expected one terminate, got {terminates:?}").into());
    };
    assert!(!world.api.is_running(*pid));
    assert_eq!(tracker.current(), None);

    // When the stop fails too, the record stays so a later stop can try again.
    let world = World::new();
    let (mut tracker, _) = world.open()?;
    world.fs.set_fail_writes(true);
    world.api.set_fail_terminate(true);

    let result = world.start(&mut tracker, GAME_A);

    assert!(
        matches!(
            result,
            Err(TrackerError::SessionNotSaved {
                still_running: true,
                found: None,
                ..
            })
        ),
        "{result:?}"
    );
    let running = tracker.current().ok_or("the record was dropped")?;
    assert_eq!(running.game_id, GAME_A);
    assert!(world.api.is_running(running.proc.pid));
    assert!(tracker.is_alive(&world.api, GAME_A)?);
    Ok(())
}

/// REQ-PROC-05: a spawn that fails with nothing running and no leftover changes nothing, so the
/// session file is not written.
#[test]
fn failed_spawn_without_previous_writes_nothing() -> TestResult {
    let world = World::new();
    let (mut tracker, _) = world.open()?;
    let after_open = world.fs.write_count();
    world.api.set_fail_spawn(true);

    let result = world.start(&mut tracker, GAME_A);

    assert!(
        matches!(result, Err(TrackerError::Proc(ProcError::Spawn(_)))),
        "{result:?}"
    );
    assert_eq!(world.fs.write_count(), after_open);
    assert_eq!(tracker.current(), None);
    Ok(())
}

/// REQ-PROC-05: a spawn that fails after the running game was stopped still rewrites the session
/// file, so it no longer lists the stopped game.
#[test]
fn failed_spawn_after_stop_rewrites_session() -> TestResult {
    let world = World::new();
    let (mut tracker, _) = world.open()?;
    let first = world.start(&mut tracker, GAME_A)?;
    let after_start = world.fs.write_count();
    world.api.set_fail_spawn(true);

    let result = world.start(&mut tracker, GAME_B);

    assert!(
        matches!(result, Err(TrackerError::Proc(ProcError::Spawn(_)))),
        "{result:?}"
    );
    assert_eq!(world.api.terminates(), vec![first.proc.pid]);
    assert!(!world.api.is_running(first.proc.pid));
    assert_eq!(tracker.current(), None);
    assert_eq!(world.fs.write_count(), after_start + 1);
    assert_eq!(world.session()?, Vec::new());

    // When that rewrite fails too, the spawn error is still the one reported.
    world.api.set_fail_spawn(false);
    world.start(&mut tracker, GAME_A)?;
    world.api.set_fail_spawn(true);
    world.fs.set_fail_writes(true);
    let result = world.start(&mut tracker, GAME_B);
    assert!(
        matches!(result, Err(TrackerError::Proc(ProcError::Spawn(_)))),
        "{result:?}"
    );
    assert_eq!(tracker.current(), None);
    Ok(())
}

/// REQ-PROC-05: switching games when the save fails stops the old stand-in and then the new one,
/// and the error says nothing is left running.
#[test]
fn failed_save_after_switch_stops_new_stand_in() -> TestResult {
    let world = World::new();
    let (mut tracker, _) = world.open()?;
    let first = world.start(&mut tracker, GAME_A)?;
    world.fs.set_fail_writes(true);

    let result = world.start(&mut tracker, GAME_B);

    assert!(
        matches!(
            result,
            Err(TrackerError::SessionNotSaved {
                still_running: false,
                ..
            })
        ),
        "{result:?}"
    );
    let spawns = world.api.spawns();
    assert_eq!(spawns.len(), 2);
    let terminates = world.api.terminates();
    let [old, new] = terminates.as_slice() else {
        return Err(format!("expected two terminates, got {terminates:?}").into());
    };
    assert_eq!(*old, first.proc.pid);
    assert_ne!(*new, first.proc.pid);
    assert!(!world.api.is_running(*old));
    assert!(!world.api.is_running(*new));
    assert_eq!(tracker.current(), None);
    Ok(())
}

/// REQ-PROC-05: a stop whose terminate call fails leaves the session file as it was.
#[test]
fn failed_terminate_in_stop_leaves_file_alone() -> TestResult {
    let world = World::new();
    let (mut tracker, _) = world.open()?;
    let running = world.start(&mut tracker, GAME_A)?;
    let after_start = world.fs.write_count();
    world.api.set_fail_terminate(true);

    let result = tracker.stop(&world.env(), GAME_A);

    assert!(
        matches!(result, Err(TrackerError::Proc(ProcError::Terminate(_)))),
        "{result:?}"
    );
    assert_eq!(world.fs.write_count(), after_start);
    assert_eq!(tracker.current(), Some(&running));
    Ok(())
}

/// REQ-PROC-05: a stop whose save fails still says what it found, so the shell can tell a stand-in
/// it ended from one that was already gone or whose PID another program holds now.
#[test]
fn failed_stop_save_says_what_it_found() -> TestResult {
    let world = World::new();
    let (mut tracker, _) = world.open()?;

    let running = world.start(&mut tracker, GAME_A)?;
    world.api.exit(running.proc.pid);
    world.fs.set_fail_writes(true);
    let result = tracker.stop(&world.env(), GAME_A);
    assert!(
        matches!(
            result,
            Err(TrackerError::SessionNotSaved {
                still_running: false,
                found: Some(StopResult::AlreadyGone),
                ..
            })
        ),
        "{result:?}"
    );

    world.fs.set_fail_writes(false);
    let running = world.start(&mut tracker, GAME_A)?;
    world.api.exit(running.proc.pid);
    world.api.insert(running.proc.pid, running.proc.created + 1);
    world.fs.set_fail_writes(true);
    let result = tracker.stop(&world.env(), GAME_A);
    assert!(
        matches!(
            result,
            Err(TrackerError::SessionNotSaved {
                still_running: false,
                found: Some(StopResult::NotOurs),
                ..
            })
        ),
        "{result:?}"
    );
    assert!(world.api.is_running(running.proc.pid));
    assert!(world.api.terminates().is_empty());
    Ok(())
}
