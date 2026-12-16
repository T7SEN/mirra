// SPDX-License-Identifier: GPL-3.0-or-later
// Mirra by T7SEN (https://github.com/T7SEN). Attribution term: see NOTICE.

//! REQ-PROC-02: each start tries again the leftovers the startup could not stop, and goes ahead
//! whatever they do.

use super::*;

/// REQ-PROC-02: leftovers the startup kept are tried again at the next start. One that matches is
/// stopped, one that exited or whose PID another program holds now is dropped untouched, and the
/// session file written after the start lists only the new stand-in.
#[test]
fn kept_leftover_is_retried_on_start() -> TestResult {
    let world = World::new();
    world.api.insert(100, 5);
    world.api.insert(200, 6);
    world.api.insert(300, 7);
    let kept = vec![
        leftover(GAME_A, 100, 5),
        leftover(GAME_A, 200, 6),
        leftover(GAME_A, 300, 7),
    ];
    world.write_session(&kept)?;
    world.api.set_fail_terminate(true);
    let (mut tracker, cleanup) = world.open()?;
    assert_eq!(cleanup.kept, kept);
    assert_eq!(world.api.terminates(), vec![100, 200, 300]);

    world.api.set_fail_terminate(false);
    world.api.exit(200);
    world.api.exit(300);
    world.api.insert(300, 70);

    let started = world.start_reporting(&mut tracker, GAME_B)?;
    let running = started.running;

    assert_eq!(world.api.terminates(), vec![100, 200, 300, 100]);
    // The start reports what the retry found, so the shell can log it.
    assert_eq!(
        started.retried,
        Cleanup {
            stopped: 1,
            already_gone: 1,
            not_ours: 1,
            kept: Vec::new(),
            save_error: None,
        }
    );
    assert!(!world.api.is_running(100));
    assert!(world.api.is_running(300));
    assert_eq!(world.api.spawns().len(), 1);
    assert_eq!(world.session()?, vec![running.clone()]);

    // The next start finds no leftover left to try.
    let opens_before = world.api.opens().len();
    let next = world.start(&mut tracker, GAME_A)?;
    let opens = world.api.opens();
    assert_eq!(opens.get(opens_before..), Some(&[running.proc.pid][..]));
    assert_eq!(world.session()?, vec![next]);
    Ok(())
}

/// REQ-PROC-02: a leftover that still cannot be stopped never blocks the start. It stays in the
/// session file next to the new stand-in, so the next start or startup tries it again.
#[test]
fn failed_retry_does_not_block_start() -> TestResult {
    let world = World::new();
    world.api.insert(100, 5);
    let stuck = leftover(GAME_A, 100, 5);
    world.write_session(std::slice::from_ref(&stuck))?;
    world.api.set_fail_terminate(true);
    let (mut tracker, _) = world.open()?;

    let running = world.start(&mut tracker, GAME_B)?;

    assert_eq!(world.api.terminates(), vec![100, 100]);
    assert!(world.api.is_running(100));
    assert!(world.api.is_running(running.proc.pid));
    assert_eq!(tracker.current(), Some(&running));
    assert_eq!(world.session()?, vec![stuck.clone(), running.clone()]);

    // A failed check keeps it the same way, and the start still goes ahead.
    world.api.set_fail_terminate(false);
    world.api.exit(running.proc.pid);
    world.api.set_fail_query(true);
    let next = world.start(&mut tracker, GAME_A)?;
    assert!(world.api.is_running(100));
    assert_eq!(world.api.terminates(), vec![100, 100]);
    assert_eq!(world.session()?, vec![stuck, next]);
    Ok(())
}

/// REQ-PROC-02: a leftover stopped on the way to a spawn that fails still leaves the session file,
/// even with no game running before.
#[test]
fn retried_leftover_leaves_file_when_spawn_fails() -> TestResult {
    let world = World::new();
    world.api.insert(100, 5);
    world.write_session(&[leftover(GAME_A, 100, 5)])?;
    world.api.set_fail_terminate(true);
    let (mut tracker, _) = world.open()?;
    let after_open = world.fs.write_count();
    world.api.set_fail_terminate(false);
    world.api.set_fail_spawn(true);

    let result = world.start(&mut tracker, GAME_B);

    assert!(
        matches!(result, Err(TrackerError::Proc(ProcError::Spawn(_)))),
        "{result:?}"
    );
    assert!(!world.api.is_running(100));
    assert_eq!(world.fs.write_count(), after_open + 1);
    assert_eq!(world.session()?, Vec::new());
    Ok(())
}
