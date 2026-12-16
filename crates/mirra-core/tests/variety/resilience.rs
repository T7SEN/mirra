// SPDX-License-Identifier: GPL-3.0-or-later
// Mirra by T7SEN (https://github.com/T7SEN). Attribution term: see NOTICE.

//! REQ-VAR-04 and REQ-VAR-05: dead stand-ins, restarts, pauses and saves.

use super::*;

/// REQ-VAR-04: a stand-in that dies is started again once with its time kept; a second death
/// stops the run as `Failed`, naming the game.
#[test]
fn dead_stand_in_restarts_once_then_fails() -> TestResult {
    let (mut run, queue) = started(&[10, 20], config(2, 1, 5))?;
    let &[a, _] = queue.as_slice() else {
        return Err("the plan should hold two games".into());
    };
    ticks(&mut run, 3, SECOND_MS, true);

    assert_eq!(
        tick(&mut run, SECOND_MS, false),
        vec![Action::Start(a), Action::Save]
    );
    assert_eq!(run.restarts, 1);
    assert_eq!(
        run.phase,
        Phase::Playing {
            index: 0,
            played_ms: 3_000
        }
    );
    assert!(run.live);

    assert!(tick(&mut run, SECOND_MS, true).is_empty());
    assert_eq!(
        run.phase,
        Phase::Playing {
            index: 0,
            played_ms: 4_000
        }
    );

    assert_eq!(
        tick(&mut run, SECOND_MS, false),
        vec![Action::Stop(a), Action::Save]
    );
    assert_eq!(run.phase, Phase::Failed { game_id: a });
    assert!(!run.live);
    assert!(run.finished.is_empty());
    assert_eq!(current_game(&run), None);

    let failed = run.clone();
    assert!(tick(&mut run, SECOND_MS, true).is_empty());
    assert!(pause(&mut run).is_empty());
    assert!(resume(&mut run).is_empty());
    assert_eq!(run, failed);
    Ok(())
}

/// REQ-VAR-04: the restart is per game, so the next game may be restarted once again.
#[test]
fn restart_budget_resets_for_next_game() -> TestResult {
    let (mut run, queue) = started(&[10, 20], config(2, 1, 0))?;
    let &[a, b] = queue.as_slice() else {
        return Err("the plan should hold two games".into());
    };
    assert_eq!(
        tick(&mut run, SECOND_MS, false),
        vec![Action::Start(a), Action::Save]
    );
    assert_eq!(run.restarts, 1);

    let actions = ticks(&mut run, 60, SECOND_MS, true);
    assert_eq!(
        actions.last(),
        Some(&vec![
            Action::Stop(a),
            Action::Finished(a),
            Action::Start(b),
            Action::Save
        ])
    );
    assert_eq!(run.restarts, 0);

    assert_eq!(
        tick(&mut run, SECOND_MS, false),
        vec![Action::Start(b), Action::Save]
    );
    assert_eq!(run.restarts, 1);
    assert_eq!(
        run.phase,
        Phase::Playing {
            index: 1,
            played_ms: 0
        }
    );
    Ok(())
}

/// REQ-VAR-05: a run saved mid-game and loaded by a new process starts the same game again on
/// its next tick, with its counted time and its restart count kept.
#[test]
fn resume_after_restart() -> TestResult {
    let (mut run, queue) = started(&[10, 20], config(2, 1, 5))?;
    let &[a, _] = queue.as_slice() else {
        return Err("the plan should hold two games".into());
    };
    tick(&mut run, SECOND_MS, false);
    ticks(&mut run, 30, SECOND_MS, true);
    assert_eq!(run.restarts, 1);
    assert_eq!(
        run.phase,
        Phase::Playing {
            index: 0,
            played_ms: 30_000
        }
    );

    let saved = serde_json::to_string(&run)?;
    assert!(!saved.contains("live"), "{saved}");
    let mut loaded: Run = serde_json::from_str(&saved)?;
    assert!(!loaded.live);
    let mut expected = run.clone();
    expected.live = false;
    assert_eq!(loaded, expected);

    // The stand-in from before is gone, which is not a death: no restart is spent.
    assert_eq!(tick(&mut loaded, SECOND_MS, false), vec![Action::Start(a)]);
    assert!(loaded.live);
    assert_eq!(loaded.restarts, 1);
    assert_eq!(
        loaded.phase,
        Phase::Playing {
            index: 0,
            played_ms: 30_000
        }
    );

    assert!(tick(&mut loaded, SECOND_MS, true).is_empty());
    assert_eq!(
        loaded.phase,
        Phase::Playing {
            index: 0,
            played_ms: 31_000
        }
    );
    Ok(())
}

/// REQ-VAR-05: pause and resume do not spend the restart, so a game that dies after a resume is
/// still restarted once.
#[test]
fn resume_after_pause_keeps_restart() -> TestResult {
    let (mut run, queue) = started(&[10, 20], config(2, 1, 5))?;
    let &[a, _] = queue.as_slice() else {
        return Err("the plan should hold two games".into());
    };
    ticks(&mut run, 5, SECOND_MS, true);

    assert_eq!(pause(&mut run), vec![Action::Stop(a), Action::Save]);
    assert_eq!(resume(&mut run), vec![Action::Start(a), Action::Save]);
    assert_eq!(run.restarts, 0);
    assert_eq!(
        run.phase,
        Phase::Playing {
            index: 0,
            played_ms: 5_000
        }
    );

    assert_eq!(
        tick(&mut run, SECOND_MS, false),
        vec![Action::Start(a), Action::Save]
    );
    assert_eq!(run.restarts, 1);
    assert_eq!(
        run.phase,
        Phase::Playing {
            index: 0,
            played_ms: 5_000
        }
    );

    assert_eq!(pause(&mut run), vec![Action::Stop(a), Action::Save]);
    assert_eq!(resume(&mut run), vec![Action::Start(a), Action::Save]);
    assert_eq!(run.restarts, 1, "a spent restart stays spent");
    Ok(())
}

/// REQ-VAR-05: a long game asks for a save after every full minute of counted play, whatever the
/// tick length, and once more when it ends.
#[test]
fn long_play_saves_every_minute() -> TestResult {
    let (mut run, queue) = started(&[10, 20], config(2, 3, 5))?;
    let &[a, _] = queue.as_slice() else {
        return Err("the plan should hold two games".into());
    };

    let actions = ticks(&mut run, 180, SECOND_MS, true);
    let saves: Vec<usize> = actions
        .iter()
        .enumerate()
        .filter(|(_, step)| step.contains(&Action::Save))
        .map(|(at, _)| at + 1)
        .collect();
    assert_eq!(saves, vec![60, 120, 180]);
    assert_eq!(actions.get(59), Some(&vec![Action::Save]));
    assert_eq!(actions.get(119), Some(&vec![Action::Save]));
    assert_eq!(
        actions.last(),
        Some(&vec![Action::Stop(a), Action::Finished(a), Action::Save])
    );

    // Ticks that step over a minute boundary still save once for it.
    let (mut run, _) = started(&[10, 20], config(2, 3, 5))?;
    assert!(tick(&mut run, 2_500, true).is_empty());
    let actions = ticks(&mut run, 24, MAX_TICK_MS, true);
    let saves: Vec<usize> = actions
        .iter()
        .enumerate()
        .filter(|(_, step)| step.contains(&Action::Save))
        .map(|(at, _)| at + 1)
        .collect();
    assert_eq!(saves, vec![12, 24]);
    assert_eq!(
        run.phase,
        Phase::Playing {
            index: 0,
            played_ms: 122_500
        }
    );
    Ok(())
}
