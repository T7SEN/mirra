// SPDX-License-Identifier: GPL-3.0-or-later
// Mirra by T7SEN (https://github.com/T7SEN). Attribution term: see NOTICE.

//! REQ-VAR-04: a start the tracker refused pauses the run instead of counting as a death.

use mirra_core::variety::start_failed;

use super::*;

/// REQ-VAR-04: a failed start pauses the run with its time and restart count kept and asks for a
/// save, never a stop; resume starts the same game again, and the restart is still there for a
/// real death. Outside `Playing` it changes nothing.
#[test]
fn failed_start_pauses_run() -> TestResult {
    let (mut run, queue) = started(&[10, 20], config(2, 1, 5))?;
    let &[a, _] = queue.as_slice() else {
        return Err("the plan should hold two games".into());
    };

    assert_eq!(start_failed(&mut run), vec![Action::Save]);
    let paused = Phase::Paused(Box::new(Phase::Playing {
        index: 0,
        played_ms: 0,
    }));
    assert_eq!(run.phase, paused);
    assert!(!run.live);
    assert_eq!(run.restarts, 0);
    assert_eq!(current_game(&run), Some(a));

    // The missing stand-in is not read as a death while paused.
    let while_paused = ticks(&mut run, 10, SECOND_MS, false);
    assert!(while_paused.iter().all(Vec::is_empty), "{while_paused:?}");
    assert_eq!(run.phase, paused);
    assert_eq!(run.restarts, 0);

    assert_eq!(resume(&mut run), vec![Action::Start(a), Action::Save]);
    assert!(run.live);
    ticks(&mut run, 3, SECOND_MS, true);
    assert_eq!(
        run.phase,
        Phase::Playing {
            index: 0,
            played_ms: 3_000
        }
    );

    // The failed start spent nothing, so a real death still gets its one restart.
    assert_eq!(
        tick(&mut run, SECOND_MS, false),
        vec![Action::Start(a), Action::Save]
    );
    assert_eq!(run.restarts, 1);

    // A restart the tracker refused pauses too, and the spent restart stays spent.
    assert_eq!(start_failed(&mut run), vec![Action::Save]);
    assert_eq!(
        run.phase,
        Phase::Paused(Box::new(Phase::Playing {
            index: 0,
            played_ms: 3_000
        }))
    );
    assert_eq!(run.restarts, 1);
    assert_eq!(resume(&mut run), vec![Action::Start(a), Action::Save]);
    assert_eq!(run.restarts, 1);
    assert!(tick(&mut run, SECOND_MS, true).is_empty());
    assert_eq!(
        run.phase,
        Phase::Playing {
            index: 0,
            played_ms: 4_000
        }
    );

    outside_play_changes_nothing()
}

/// `start_failed` in any phase but `Playing` leaves the run exactly as it was.
fn outside_play_changes_nothing() -> TestResult {
    let mut idle = plan_ids(&[10, 20], &HashSet::new(), config(2, 1, 5))?;
    let before = idle.clone();
    assert!(start_failed(&mut idle).is_empty());
    assert_eq!(idle, before);

    let (mut gap, _) = started(&[10, 20], config(2, 1, 5))?;
    ticks(&mut gap, 60, SECOND_MS, true);
    assert_eq!(
        gap.phase,
        Phase::Gap {
            index: 1,
            left_ms: 5_000
        }
    );
    let before = gap.clone();
    assert!(start_failed(&mut gap).is_empty());
    assert_eq!(gap, before);

    assert_eq!(pause(&mut gap), vec![Action::Save]);
    let before = gap.clone();
    assert!(start_failed(&mut gap).is_empty());
    assert_eq!(gap, before);

    let (mut done, _) = started(&[10], config(1, 1, 5))?;
    ticks(&mut done, 60, SECOND_MS, true);
    assert_eq!(done.phase, Phase::Done);
    let before = done.clone();
    assert!(start_failed(&mut done).is_empty());
    assert_eq!(done, before);

    let (mut failed, queue) = started(&[10], config(1, 1, 5))?;
    let &[a] = queue.as_slice() else {
        return Err("the plan should hold one game".into());
    };
    ticks(&mut failed, 2, SECOND_MS, false);
    assert_eq!(failed.phase, Phase::Failed { game_id: a });
    let before = failed.clone();
    assert!(start_failed(&mut failed).is_empty());
    assert_eq!(failed, before);
    Ok(())
}
