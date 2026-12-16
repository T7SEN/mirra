// SPDX-License-Identifier: GPL-3.0-or-later
// Mirra by T7SEN (https://github.com/T7SEN). Attribution term: see NOTICE.

//! REQ-PROC-01: a process Windows will not open is someone else's, and a check that could not be
//! made is an error that keeps the record, never a sign the process is gone.

use super::*;

/// REQ-PROC-01: a PID Windows refuses to open belongs to another user's process, so the stop
/// calls it `NotOurs`, never terminates it, and clears the record.
#[test]
fn denied_process_is_not_ours() -> TestResult {
    let world = World::new();
    let (mut tracker, _) = world.open()?;
    let running = world.start(&mut tracker, GAME_A)?;
    world.api.deny(running.proc.pid);
    let after_start = world.fs.write_count();

    let result = tracker.stop(&world.env(), GAME_A)?;

    assert_eq!(result, StopResult::NotOurs);
    assert!(world.api.terminates().is_empty());
    assert!(world.api.is_running(running.proc.pid));
    assert_eq!(tracker.current(), None);
    assert_eq!(world.fs.write_count(), after_start + 1);
    assert_eq!(world.session()?, Vec::new());
    Ok(())
}

/// REQ-PROC-01: when the process cannot be opened, or its creation time cannot be read, the stop
/// is a `Query` error: the record stays, terminate is never called and the file is not rewritten.
#[test]
fn failed_check_keeps_record() -> TestResult {
    let world = World::new();
    let (mut tracker, _) = world.open()?;
    let running = world.start(&mut tracker, GAME_A)?;
    let after_start = world.fs.write_count();

    world.api.set_fail_open(true);
    let result = tracker.stop(&world.env(), GAME_A);
    assert!(
        matches!(result, Err(TrackerError::Proc(ProcError::Query(_)))),
        "{result:?}"
    );
    assert_eq!(tracker.current(), Some(&running));

    world.api.set_fail_open(false);
    world.api.set_fail_query(true);
    let result = tracker.stop(&world.env(), GAME_A);
    assert!(
        matches!(result, Err(TrackerError::Proc(ProcError::Query(_)))),
        "{result:?}"
    );
    assert_eq!(tracker.current(), Some(&running));

    assert!(world.api.terminates().is_empty());
    assert!(world.api.is_running(running.proc.pid));
    assert_eq!(world.fs.write_count(), after_start);
    assert_eq!(world.session()?, vec![running.clone()]);

    // Once the check works again, the kept record is enough to stop the stand-in.
    world.api.set_fail_query(false);
    assert_eq!(tracker.stop(&world.env(), GAME_A)?, StopResult::Stopped);
    assert!(!world.api.is_running(running.proc.pid));
    Ok(())
}

/// REQ-PROC-01: `is_alive` reports a check it could not make as an error, not as a dead stand-in,
/// and keeps the record.
#[test]
fn is_alive_reports_failed_check() -> TestResult {
    let world = World::new();
    let (mut tracker, _) = world.open()?;
    let running = world.start(&mut tracker, GAME_A)?;

    world.api.set_fail_open(true);
    let result = tracker.is_alive(&world.api, GAME_A);
    assert!(matches!(result, Err(ProcError::Query(_))), "{result:?}");
    // A game the tracker does not hold needs no check, so it is not alive whatever the API says.
    assert!(!tracker.is_alive(&world.api, GAME_B)?);

    world.api.set_fail_open(false);
    world.api.set_fail_query(true);
    let result = tracker.is_alive(&world.api, GAME_A);
    assert!(matches!(result, Err(ProcError::Query(_))), "{result:?}");

    world.api.set_fail_query(false);
    assert_eq!(tracker.current(), Some(&running));
    assert!(tracker.is_alive(&world.api, GAME_A)?);
    Ok(())
}
