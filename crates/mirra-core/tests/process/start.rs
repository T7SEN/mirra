// SPDX-License-Identifier: GPL-3.0-or-later
// Mirra by T7SEN (https://github.com/T7SEN). Attribution term: see NOTICE.

//! REQ-PROC-03 and 04: starting a stand-in, one game at a time.

use std::ffi::OsString;

use crate::common::hours;
use mirra_core::RunConfig;
use mirra_core::process::{LIBRARY_DEFAULT_MAX_MINUTES, stand_in_args};

use super::*;

fn os(text: &str) -> OsString {
    OsString::from(text)
}

/// REQ-PROC-03: the stand-in gets its title, icon and time limit as separate arguments, and runs
/// from its own folder under the games root. A target that is not safe starts nothing.
#[test]
fn start_passes_args() -> TestResult {
    let world = World::new();
    world.clock.set(base_time() + hours(2));
    let (mut tracker, _) = world.open()?;
    let first = game(GAME_A);
    let target = target();
    let icon = PathBuf::from("C:\\data\\icons\\9000000001.png");
    // Spaces, quotes and a leading `--` stay inside the one title argument.
    let title = "-- Mirra \"self\" test";
    let req = StartRequest {
        game: &first,
        target: &target,
        title,
        icon: Some(&icon),
        max_minutes: 61,
    };

    let running = tracker.start(&world.env(), &req)?.running;

    let spawns = world.api.spawns();
    let [call] = spawns.as_slice() else {
        return Err(format!("expected one spawn, got {spawns:?}").into());
    };
    let expected_exe = games_root()
        .join(GAME_A.to_string())
        .join("bin")
        .join(TEST_STAND_IN);
    assert_eq!(call.exe, expected_exe);
    assert_eq!(Some(call.cwd.as_path()), call.exe.parent());
    assert_eq!(
        call.args,
        vec![
            os("--title"),
            os(title),
            os("--icon"),
            icon.clone().into_os_string(),
            os("--max-minutes"),
            os("61"),
        ]
    );
    assert_eq!(running.game_id, GAME_A);
    assert_eq!(running.started_at, base_time() + hours(2));
    assert_eq!(tracker.current(), Some(&running));

    // Without an icon the flag is left out; a Library start uses the default limit.
    assert_eq!(
        stand_in_args(TEST_TITLE, None, LIBRARY_DEFAULT_MAX_MINUTES),
        vec![
            os("--title"),
            os(TEST_TITLE),
            os("--max-minutes"),
            os("720")
        ]
    );

    // An unsafe target is refused before the running game is touched.
    let other = game(GAME_B);
    let hostile = LaunchTarget {
        rel_dir: "..".to_owned(),
        file_name: "x.exe".to_owned(),
    };
    let req = StartRequest {
        game: &other,
        target: &hostile,
        title: TEST_TITLE,
        icon: None,
        max_minutes: 1,
    };
    let result = tracker.start(&world.env(), &req);
    assert!(
        matches!(result, Err(TrackerError::UnsafePath)),
        "{result:?}"
    );
    assert_eq!(world.api.spawns().len(), 1);
    assert!(world.api.terminates().is_empty());
    assert_eq!(tracker.current(), Some(&running));
    Ok(())
}

/// REQ-PROC-04: starting a second game stops the first, and the tracker holds only the second.
#[test]
fn one_game_at_a_time() -> TestResult {
    let world = World::new();
    let (mut tracker, _) = world.open()?;
    let first = world.start(&mut tracker, GAME_A)?;

    let second = world.start(&mut tracker, GAME_B)?;

    assert_eq!(world.api.terminates(), vec![first.proc.pid]);
    assert!(!world.api.is_running(first.proc.pid));
    assert!(world.api.is_running(second.proc.pid));
    assert_eq!(tracker.current(), Some(&second));
    assert!(!tracker.is_alive(&world.api, GAME_A)?);
    assert_eq!(world.session()?, vec![second.clone()]);

    // A first game that already exited needs no terminate call.
    world.api.exit(second.proc.pid);
    let third = world.start(&mut tracker, GAME_A)?;
    assert_eq!(world.api.terminates(), vec![first.proc.pid]);
    assert_eq!(tracker.current(), Some(&third));
    assert_eq!(world.session()?, vec![third]);
    Ok(())
}

/// REQ-PROC-04: when the running game cannot be stopped, nothing new starts and the first game
/// stays recorded.
#[test]
fn failed_first_stop_blocks_second_start() -> TestResult {
    let world = World::new();
    let (mut tracker, _) = world.open()?;
    let first = world.start(&mut tracker, GAME_A)?;
    world.api.set_fail_terminate(true);
    let after_start = world.fs.write_count();

    let result = world.start(&mut tracker, GAME_B);

    assert!(
        matches!(
            result,
            Err(TrackerError::PreviousNotStopped(ProcError::Terminate(_)))
        ),
        "{result:?}"
    );
    assert_eq!(world.api.spawns().len(), 1);
    assert_eq!(tracker.current(), Some(&first));
    assert!(tracker.is_alive(&world.api, GAME_A)?);
    assert_eq!(world.fs.write_count(), after_start);
    assert_eq!(world.session()?, vec![first]);
    Ok(())
}

/// REQ-PROC-04: when the running game's PID belongs to another program by now, the start goes
/// ahead and that program is never terminated.
#[test]
fn start_leaves_reused_pid_alone() -> TestResult {
    let world = World::new();
    let (mut tracker, _) = world.open()?;
    let first = world.start(&mut tracker, GAME_A)?;
    world.api.exit(first.proc.pid);
    world.api.insert(first.proc.pid, first.proc.created + 99);

    let second = world.start(&mut tracker, GAME_B)?;

    assert!(world.api.terminates().is_empty());
    assert!(world.api.is_running(first.proc.pid));
    assert_eq!(world.api.spawns().len(), 2);
    assert_eq!(tracker.current(), Some(&second));
    assert_eq!(world.session()?, vec![second]);
    Ok(())
}

/// REQ-PROC-04: when the running game cannot be checked, the start is refused before any spawn,
/// and the first game stays recorded.
#[test]
fn failed_check_blocks_next_start() -> TestResult {
    let world = World::new();
    let (mut tracker, _) = world.open()?;
    let first = world.start(&mut tracker, GAME_A)?;
    let after_start = world.fs.write_count();
    world.api.set_fail_open(true);

    let result = world.start(&mut tracker, GAME_B);

    assert!(
        matches!(
            result,
            Err(TrackerError::PreviousNotStopped(ProcError::Query(_)))
        ),
        "{result:?}"
    );
    assert_eq!(world.api.spawns().len(), 1);
    assert!(world.api.terminates().is_empty());
    assert!(world.api.is_running(first.proc.pid));
    assert_eq!(tracker.current(), Some(&first));
    assert_eq!(world.fs.write_count(), after_start);
    Ok(())
}

fn variety_config(minutes: u32) -> RunConfig {
    RunConfig {
        minutes,
        ..RunConfig::default()
    }
}

/// REQ-PROC-03: a Variety stand-in gets `--max-minutes` of its minutes plus one, saturating at
/// `u32::MAX` so a hand-edited file can never wrap the limit to 0.
#[test]
fn stand_in_limit_is_minutes_plus_one() -> TestResult {
    assert_eq!(RunConfig::default().stand_in_max_minutes(), 2);
    assert_eq!(variety_config(1).stand_in_max_minutes(), 2);
    assert_eq!(variety_config(60).stand_in_max_minutes(), 61);
    assert_eq!(variety_config(600).stand_in_max_minutes(), 601);
    // Out of range, so never planned, but the limit still never wraps.
    assert_eq!(variety_config(0).stand_in_max_minutes(), 1);
    assert_eq!(variety_config(u32::MAX).stand_in_max_minutes(), u32::MAX);
    Ok(())
}
