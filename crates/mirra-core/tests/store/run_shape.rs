// SPDX-License-Identifier: GPL-3.0-or-later
// Mirra by T7SEN (https://github.com/T7SEN). Attribution term: see NOTICE.

//! REQ-VAR-05, the phase part: a saved run loads back in every phase the run functions make, and
//! is set aside in a phase none of them makes.

use mirra_core::variety::{MAX_TICK_MS, pause, resume, start_failed, tick};

use super::*;

/// One minute per game and a 5 second gap, so a few ticks reach every phase.
fn fresh_run() -> Run {
    Run {
        config: RunConfig {
            count: 2,
            minutes: 1,
            gap_secs: 5,
            skip_played: true,
        },
        queue: vec![101, 102],
        finished: Vec::new(),
        phase: Phase::Idle,
        restarts: 0,
        live: false,
    }
}

/// Saves `run` and checks the same run loads back, apart from the live flag, which is never
/// saved.
fn assert_loads_back(fs: &MemFs, run: &Run) -> TestResult {
    save_run(fs, run)?;
    let expected = Run {
        live: false,
        ..run.clone()
    };
    assert_eq!(load_run(fs)?, Some(expected), "{:?}", run.phase);
    assert!(!fs.exists(Path::new(VARIETY_BAD_PATH)));
    Ok(())
}

/// Ticks until `done` holds, checking the saved run after every step.
fn tick_until(fs: &MemFs, run: &mut Run, alive: bool, done: fn(&Phase) -> bool) -> TestResult {
    for _ in 0..40 {
        if done(&run.phase) {
            return Ok(());
        }
        tick(run, MAX_TICK_MS, alive);
        assert_loads_back(fs, run)?;
    }
    Err(format!("the run never left {:?}", run.phase).into())
}

/// REQ-VAR-05: every phase a run reaches through tick, pause, resume and start_failed, saved at
/// each step, loads back as the same run.
#[test]
fn every_reachable_phase_loads_back() -> TestResult {
    let fs = MemFs::new(base_time());
    let mut run = fresh_run();
    assert_loads_back(&fs, &run)?;

    tick(&mut run, 0, false);
    assert_loads_back(&fs, &run)?;
    tick(&mut run, MAX_TICK_MS, true);
    assert_loads_back(&fs, &run)?;
    pause(&mut run);
    assert_loads_back(&fs, &run)?;
    resume(&mut run);
    assert_loads_back(&fs, &run)?;
    start_failed(&mut run);
    assert_loads_back(&fs, &run)?;
    resume(&mut run);
    tick(&mut run, 0, false);
    assert_loads_back(&fs, &run)?;

    // The gap starts at its full length, the edge the shape check must still accept.
    tick_until(&fs, &mut run, true, |phase| {
        matches!(phase, Phase::Gap { .. })
    })?;
    assert_eq!(
        run.phase,
        Phase::Gap {
            index: 1,
            left_ms: 5_000
        }
    );
    pause(&mut run);
    assert_loads_back(&fs, &run)?;
    resume(&mut run);
    assert_loads_back(&fs, &run)?;
    tick_until(&fs, &mut run, true, |phase| *phase == Phase::Done)?;

    // A stand-in that dies twice ends the run as Failed.
    let mut run = fresh_run();
    tick(&mut run, 0, false);
    tick_until(&fs, &mut run, false, |phase| {
        matches!(phase, Phase::Failed { .. })
    })?;
    assert_eq!(run.phase, Phase::Failed { game_id: 101 });
    Ok(())
}

/// REQ-VAR-05: a run file that could start a finished game again or count its minutes twice,
/// such as one whose current game already finished, is renamed to variety.bad.json and no run
/// loads; so is one in a shape no run function makes, such as a pause around a finished run or a
/// gap longer than the configured wait.
#[test]
fn run_with_impossible_phase_is_kept_aside() -> TestResult {
    let gap = |index, left_ms| Phase::Gap { index, left_ms };
    let playing = |index, played_ms| Phase::Playing { index, played_ms };
    let paused = |phase| Phase::Paused(Box::new(phase));
    let with_finished = |phase, finished: &[u64]| Run {
        phase,
        finished: finished.to_vec(),
        ..fresh_run()
    };
    // Each of these would start a finished game again or credit minutes never played. The
    // `[102]` cases have the right length and the wrong games, so a check that compares only
    // lengths fails them.
    let replays = [
        with_finished(Phase::Idle, &[101]),
        with_finished(playing(0, 0), &[101]),
        with_finished(paused(playing(0, 0)), &[101]),
        with_finished(gap(0, 1), &[101]),
        with_finished(paused(gap(0, 1)), &[101]),
        with_finished(playing(1, 0), &[102]),
        with_finished(paused(playing(1, 0)), &[102]),
        with_finished(gap(1, 1), &[102]),
        with_finished(playing(0, 60_000), &[]),
        with_finished(paused(playing(0, 60_000)), &[]),
        Run {
            queue: vec![101, 101],
            ..fresh_run()
        },
    ];
    let mut no_gap = fresh_run();
    no_gap.config.gap_secs = 0;
    no_gap.phase = gap(0, 1);
    // No run function makes these; the end states among them replay nothing, but a file holding
    // one is damaged.
    let impossible = [
        with_finished(playing(1, 0), &[]),
        with_finished(playing(5, 0), &[101, 102]),
        with_finished(Phase::Done, &[101]),
        with_finished(Phase::Failed { game_id: 101 }, &[101]),
        with_finished(Phase::Failed { game_id: 102 }, &[102]),
        with_finished(Phase::Failed { game_id: 999 }, &[]),
        with_finished(paused(Phase::Done), &[101, 102]),
        with_finished(paused(Phase::Idle), &[]),
        with_finished(paused(Phase::Failed { game_id: 101 }), &[]),
        with_finished(paused(paused(playing(0, 0))), &[]),
        with_finished(gap(0, 5_001), &[]),
        with_finished(paused(gap(0, 5_001)), &[]),
        with_finished(gap(0, u64::MAX), &[]),
        no_gap,
    ];
    for run in replays.into_iter().chain(impossible) {
        let probe = MemFs::new(base_time());
        save_run(&probe, &run)?;
        let bytes = probe
            .contents(Path::new(VARIETY_PATH))
            .ok_or("save_run wrote no file")?;
        let fs = MemFs::new(base_time());
        fs.insert(Path::new(VARIETY_PATH), &bytes, base_time());
        assert_eq!(load_run(&fs)?, None, "{:?} {:?}", run.phase, run.finished);
        assert_eq!(fs.contents(Path::new(VARIETY_BAD_PATH)), Some(bytes));
        assert!(!fs.exists(Path::new(VARIETY_PATH)));
    }
    Ok(())
}
