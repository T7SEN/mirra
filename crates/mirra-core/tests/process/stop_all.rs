// SPDX-License-Identifier: GPL-3.0-or-later
// Mirra by T7SEN (https://github.com/T7SEN). Attribution term: see NOTICE.

//! REQ-PROC-02 and REQ-PROC-05: stopping every stand-in before the copies are deleted.

use mirra_core::FsError;

use super::*;

/// REQ-PROC-02: stop_all stops the current stand-in and every leftover on a PID and creation time
/// match, leaves a reused PID alone, keeps a leftover whose terminate failed, and saves once.
#[test]
fn stop_all_stops_current_and_leftovers() -> TestResult {
    let world = World::new();
    let kept = vec![
        leftover(GAME_A, 100, 5),
        leftover(GAME_A, 200, 6),
        leftover(GAME_A, 300, 7),
        leftover(GAME_A, 400, 8),
    ];
    for entry in &kept {
        world.api.insert(entry.proc.pid, entry.proc.created);
    }
    world.write_session(&kept)?;
    world.api.set_fail_terminate(true);
    let (mut tracker, _) = world.open()?;
    let running = world.start(&mut tracker, GAME_B)?;
    // The start's retry failed too, so the leftovers are still listed beside the new stand-in.
    assert_eq!(tracker.leftovers(), kept.as_slice());

    world.api.set_fail_terminate(false);
    world.api.exit(200);
    world.api.exit(300);
    world.api.insert(300, 70);
    world.api.stick(400);
    let writes = world.fs.write_count();

    let cleanup = tracker.stop_all(&world.env());

    let stuck = leftover(GAME_A, 400, 8);
    assert_eq!(
        cleanup,
        Cleanup {
            stopped: 2,
            already_gone: 1,
            not_ours: 1,
            kept: vec![stuck.clone()],
            save_error: None,
        }
    );
    assert!(!world.api.is_running(100));
    assert!(!world.api.is_running(running.proc.pid));
    assert!(world.api.is_running(300));
    assert!(world.api.is_running(400));
    assert_eq!(tracker.current(), None);
    assert_eq!(tracker.leftovers(), &[stuck.clone()][..]);
    assert_eq!(world.fs.write_count(), writes + 1);
    assert_eq!(world.session()?, vec![stuck]);
    Ok(())
}

/// REQ-PROC-05: a current stand-in whose terminate fails stays the current one and is listed in
/// `kept`, and a save that fails after the stops is reported next to their counts.
#[test]
fn stop_all_reports_failed_stop_and_save() -> TestResult {
    let world = World::new();
    let (mut tracker, _) = world.open()?;
    let running = world.start(&mut tracker, GAME_A)?;
    world.api.stick(running.proc.pid);

    let cleanup = tracker.stop_all(&world.env());

    assert_eq!(
        cleanup,
        Cleanup {
            kept: vec![running.clone()],
            ..Cleanup::default()
        }
    );
    assert_eq!(tracker.current(), Some(&running));
    assert!(world.api.is_running(running.proc.pid));
    assert_eq!(world.session()?, vec![running]);

    let world = World::new();
    let (mut tracker, _) = world.open()?;
    let running = world.start(&mut tracker, GAME_A)?;
    world.fs.set_fail_writes(true);

    let cleanup = tracker.stop_all(&world.env());

    assert_eq!(cleanup.stopped, 1);
    assert!(
        matches!(cleanup.save_error, Some(FsError::Io(_))),
        "{cleanup:?}"
    );
    assert_eq!(tracker.current(), None);
    assert!(!world.api.is_running(running.proc.pid));
    assert_eq!(world.session()?, vec![running]);
    Ok(())
}
