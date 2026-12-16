// SPDX-License-Identifier: GPL-3.0-or-later
// Mirra by T7SEN (https://github.com/T7SEN). Attribution term: see NOTICE.

//! REQ-VAR-02 and REQ-VAR-03: the order of a run, and which time counts as play.

use super::*;

/// REQ-VAR-02: a game plays its full minutes, the gap waits its seconds, then the next game starts.
#[test]
fn plays_then_gaps_then_next() -> TestResult {
    let (mut run, queue) = started(&[10, 20], config(2, 1, 5))?;
    let &[a, b] = queue.as_slice() else {
        return Err("the plan should hold two games".into());
    };
    assert_eq!(current_game(&run), Some(a));

    let before_end = ticks(&mut run, 59, SECOND_MS, true);
    assert!(before_end.iter().all(Vec::is_empty), "{before_end:?}");
    assert_eq!(
        run.phase,
        Phase::Playing {
            index: 0,
            played_ms: 59_000
        }
    );

    assert_eq!(
        tick(&mut run, SECOND_MS, true),
        vec![Action::Stop(a), Action::Finished(a), Action::Save]
    );
    assert_eq!(
        run.phase,
        Phase::Gap {
            index: 1,
            left_ms: 5_000
        }
    );
    assert_eq!(run.finished, vec![a]);
    assert!(!run.live);
    assert_eq!(current_game(&run), None);

    let in_gap = ticks(&mut run, 4, SECOND_MS, false);
    assert!(in_gap.iter().all(Vec::is_empty), "{in_gap:?}");
    assert_eq!(
        run.phase,
        Phase::Gap {
            index: 1,
            left_ms: 1_000
        }
    );

    assert_eq!(
        tick(&mut run, SECOND_MS, false),
        vec![Action::Start(b), Action::Save]
    );
    assert_eq!(
        run.phase,
        Phase::Playing {
            index: 1,
            played_ms: 0
        }
    );
    assert_eq!(run.restarts, 0);
    assert!(run.live);
    assert_eq!(current_game(&run), Some(b));
    Ok(())
}

/// REQ-VAR-02: with no gap, the tick that finishes one game starts the next.
#[test]
fn zero_gap_starts_next_at_once() -> TestResult {
    let (mut run, queue) = started(&[10, 20], config(2, 1, 0))?;
    let &[a, b] = queue.as_slice() else {
        return Err("the plan should hold two games".into());
    };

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
    assert_eq!(
        run.phase,
        Phase::Playing {
            index: 1,
            played_ms: 0
        }
    );
    assert_eq!(run.finished, vec![a]);
    assert!(run.live);
    Ok(())
}

/// REQ-VAR-02: the last game leads to `Done` without a gap, and a done run asks for nothing more.
#[test]
fn done_after_last() -> TestResult {
    let (mut run, queue) = started(&[10, 20], config(2, 1, 5))?;
    let &[a, b] = queue.as_slice() else {
        return Err("the plan should hold two games".into());
    };
    ticks(&mut run, 60, SECOND_MS, true);
    ticks(&mut run, 5, SECOND_MS, false);
    assert_eq!(
        run.phase,
        Phase::Playing {
            index: 1,
            played_ms: 0
        }
    );

    let actions = ticks(&mut run, 60, SECOND_MS, true);
    assert_eq!(
        actions.last(),
        Some(&vec![Action::Stop(b), Action::Finished(b), Action::Save])
    );
    assert_eq!(run.phase, Phase::Done);
    assert_eq!(run.finished, vec![a, b]);
    assert!(!run.live);
    assert_eq!(current_game(&run), None);

    let after = run.clone();
    assert!(tick(&mut run, SECOND_MS, true).is_empty());
    assert!(tick(&mut run, SECOND_MS, false).is_empty());
    assert!(pause(&mut run).is_empty());
    assert!(resume(&mut run).is_empty());
    assert_eq!(run, after);
    Ok(())
}

/// REQ-VAR-03: a tick after sleep or a clock change counts at most 5,000 ms, while playing and in
/// a gap.
#[test]
fn clock_jump_does_not_count_as_play() -> TestResult {
    let (mut run, _) = started(&[10, 20], config(2, 1, 30))?;

    assert!(tick(&mut run, 3_600_000, true).is_empty());
    assert_eq!(
        run.phase,
        Phase::Playing {
            index: 0,
            played_ms: 5_000
        }
    );
    assert!(tick(&mut run, u64::MAX, true).is_empty());
    assert_eq!(
        run.phase,
        Phase::Playing {
            index: 0,
            played_ms: 10_000
        }
    );

    ticks(&mut run, 50, SECOND_MS, true);
    assert_eq!(
        run.phase,
        Phase::Gap {
            index: 1,
            left_ms: 30_000
        }
    );
    assert!(tick(&mut run, 3_600_000, false).is_empty());
    assert_eq!(
        run.phase,
        Phase::Gap {
            index: 1,
            left_ms: 25_000
        }
    );
    Ok(())
}

/// REQ-VAR-03: pausing stops the stand-in, and no time passes while paused, in play or in a gap.
#[test]
fn paused_time_not_counted() -> TestResult {
    let (mut run, queue) = started(&[10, 20], config(2, 1, 5))?;
    let &[a, _] = queue.as_slice() else {
        return Err("the plan should hold two games".into());
    };
    ticks(&mut run, 10, SECOND_MS, true);

    assert_eq!(pause(&mut run), vec![Action::Stop(a), Action::Save]);
    let paused = Phase::Paused(Box::new(Phase::Playing {
        index: 0,
        played_ms: 10_000,
    }));
    assert_eq!(run.phase, paused);
    assert!(!run.live);
    assert_eq!(current_game(&run), Some(a));
    assert!(pause(&mut run).is_empty(), "a second pause changes nothing");

    let while_paused = ticks(&mut run, 100, MAX_TICK_MS, true);
    assert!(while_paused.iter().all(Vec::is_empty), "{while_paused:?}");
    assert_eq!(run.phase, paused);

    assert_eq!(resume(&mut run), vec![Action::Start(a), Action::Save]);
    assert_eq!(
        run.phase,
        Phase::Playing {
            index: 0,
            played_ms: 10_000
        }
    );
    assert!(run.live);
    assert!(tick(&mut run, SECOND_MS, true).is_empty());
    assert_eq!(
        run.phase,
        Phase::Playing {
            index: 0,
            played_ms: 11_000
        }
    );

    ticks(&mut run, 49, SECOND_MS, true);
    ticks(&mut run, 2, SECOND_MS, false);
    assert_eq!(
        run.phase,
        Phase::Gap {
            index: 1,
            left_ms: 3_000
        }
    );
    assert_eq!(pause(&mut run), vec![Action::Save]);
    let paused_gap = Phase::Paused(Box::new(Phase::Gap {
        index: 1,
        left_ms: 3_000,
    }));
    assert_eq!(run.phase, paused_gap);
    assert_eq!(current_game(&run), None);
    ticks(&mut run, 100, MAX_TICK_MS, false);
    assert_eq!(run.phase, paused_gap);

    assert_eq!(resume(&mut run), vec![Action::Save]);
    assert_eq!(
        run.phase,
        Phase::Gap {
            index: 1,
            left_ms: 3_000
        }
    );
    assert!(!run.live);
    assert!(
        resume(&mut run).is_empty(),
        "resume outside a pause changes nothing"
    );
    Ok(())
}
