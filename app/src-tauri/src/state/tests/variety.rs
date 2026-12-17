// SPDX-License-Identifier: GPL-3.0-or-later
// Mirra by T7SEN (https://github.com/T7SEN). Attribution term: see NOTICE.

//! The Variety run as the shell carries it out, over the fake process API.

use mirra_core::store::load_run;
use mirra_core::{Phase, ProcError, RunConfig, TrackerError, load_settings};

use super::super::views::variety_failed_copy;
use super::super::{Core, NoticeKind, ShellError, SystemClock};
use super::{FakeApi, Fixture, TestResult};

const TWO_QUICK_GAMES: RunConfig = RunConfig {
    count: 2,
    minutes: 1,
    gap_secs: 0,
    skip_played: false,
};

fn queue(fixture: &Fixture) -> Result<(u64, u64), String> {
    let run = fixture.core.run.as_ref().ok_or("no run")?;
    match run.queue.as_slice() {
        [first, second] => Ok((*first, *second)),
        other => Err(format!("unexpected queue {other:?}")),
    }
}

#[test]
fn variety_actions_run_in_order_and_a_failed_start_pauses() -> TestResult {
    let mut fixture = Fixture::new()?;
    fixture.act(|core, env| core.variety_start(env, TWO_QUICK_GAMES))?;
    let (first, second) = queue(&fixture)?;
    let (playing, pid) = fixture.current().ok_or("nothing running")?;
    assert_eq!(playing, first);

    for _ in 0..11 {
        let report = fixture.act(|core, env| core.tick(env, 5_000));
        assert!(report.errors.is_empty(), "{:?}", report.errors);
    }
    // The twelfth tick finishes the first game: Stop, Finished, Start (refused), Save.
    fixture.api.fail_spawn(true);
    let report = fixture.act(|core, env| core.tick(env, 5_000));
    assert!(
        matches!(
            report.errors.as_slice(),
            [ShellError::Tracker(TrackerError::Proc(ProcError::Spawn(_)))]
        ),
        "{:?}",
        report.errors
    );
    // The actions before the Start were carried out.
    assert_eq!(fixture.api.terminated(), vec![pid]);
    assert_eq!(fixture.core.settings.played, vec![first]);
    assert_eq!(fixture.core.settings.tracked_minutes, 1);
    // The run paused on the second game with its restart unspent, and was saved that way.
    let run = fixture.core.run.as_ref().ok_or("no run")?;
    let paused = Phase::Paused(Box::new(Phase::Playing {
        index: 1,
        played_ms: 0,
    }));
    assert_eq!(run.phase, paused);
    assert_eq!(run.finished, vec![first]);
    assert_eq!(run.restarts, 0);
    assert_eq!(fixture.current(), None);
    let saved = load_run(&fixture.core.fs)?.ok_or("no saved run")?;
    assert_eq!(saved.phase, paused);
    assert_eq!(load_settings(&fixture.core.fs)?.played, vec![first]);
    assert_eq!(fixture.api.spawn_calls(), 2);
    assert!(fixture.has_notice(NoticeKind::VarietyFailed));

    // Once the cause is gone, Resume starts the second game.
    fixture.api.fail_spawn(false);
    fixture.act(|core, env| core.variety_resume(env))?;
    assert_eq!(fixture.current().map(|(id, _)| id), Some(second));
    assert!(!fixture.has_notice(NoticeKind::VarietyFailed));
    Ok(())
}

#[test]
fn play_is_refused_while_a_run_plays() -> TestResult {
    let mut fixture = Fixture::new()?;
    fixture.act(|core, env| core.variety_start(env, TWO_QUICK_GAMES))?;
    let play = fixture.act(|core, env| core.play(env, "103"));
    assert!(matches!(play, Err(ShellError::VarietyPlaying)), "{play:?}");
    assert_eq!(fixture.api.spawn_calls(), 1);

    fixture.act(|core, env| core.variety_pause(env))?;
    let outcome = fixture.act(|core, env| core.play(env, "103"))?;
    assert_eq!(outcome.running.game.id, "103");
    Ok(())
}

#[test]
fn stop_pauses_a_live_run() -> TestResult {
    let mut fixture = Fixture::new()?;
    fixture.act(|core, env| core.variety_start(env, TWO_QUICK_GAMES))?;
    let (_, pid) = fixture.current().ok_or("nothing running")?;
    fixture.act(|core, env| core.stop(env))?;
    assert_eq!(fixture.api.terminated(), vec![pid]);
    let run = fixture.core.run.as_ref().ok_or("no run")?;
    assert!(matches!(run.phase, Phase::Paused(_)), "{:?}", run.phase);
    // Paused, so ticks neither count time nor start anything.
    let report = fixture.act(|core, env| core.tick(env, 5_000));
    assert!(!report.changed);
    assert_eq!(fixture.api.spawn_calls(), 1);
    Ok(())
}

#[test]
fn quit_pauses_a_live_run_and_the_next_start_offers_it() -> TestResult {
    let mut fixture = Fixture::new()?;
    fixture.act(|core, env| core.variety_start(env, TWO_QUICK_GAMES))?;
    let (_, pid) = fixture.current().ok_or("nothing running")?;
    fixture.act(|core, env| core.tick(env, 5_000));
    let report = fixture.act(|core, env| core.quit(env));
    assert!(report.errors.is_empty(), "{:?}", report.errors);
    assert_eq!(fixture.api.terminated(), vec![pid]);
    assert_eq!(fixture.current(), None);
    let saved = load_run(&fixture.core.fs)?.ok_or("no saved run")?;
    assert_eq!(
        saved.phase,
        Phase::Paused(Box::new(Phase::Playing {
            index: 0,
            played_ms: 5_000
        }))
    );

    let api = FakeApi::default();
    let (mut core, _) = Core::open(fixture.root.clone(), &api, &SystemClock);
    core.set_catalog(super::test_catalog());
    assert!(core.resume_offer);
    assert!(
        core.notices()
            .iter()
            .any(|notice| notice.kind == NoticeKind::VarietyResume)
    );
    let fs = core.fs.clone();
    let env = mirra_core::TrackerEnv {
        api: &api,
        fs: &fs,
        clock: &SystemClock,
    };
    // The offer waits for an answer: no tick starts anything.
    assert!(!core.tick(&env, 5_000).changed);
    assert_eq!(api.spawn_calls(), 0);
    core.variety_resume(&env)?;
    assert!(!core.resume_offer);
    assert_eq!(api.spawn_calls(), 1);
    let run = core.run.as_ref().ok_or("no run")?;
    assert_eq!(run.restarts, 0);
    assert_eq!(
        run.phase,
        Phase::Playing {
            index: 0,
            played_ms: 5_000
        }
    );
    Ok(())
}

#[test]
fn dead_stand_in_restarts_once_then_the_run_fails_by_name() -> TestResult {
    let mut fixture = Fixture::new()?;
    fixture.act(|core, env| core.variety_start(env, TWO_QUICK_GAMES))?;
    let (first, _) = queue(&fixture)?;
    let (_, pid) = fixture.current().ok_or("nothing running")?;
    fixture.api.kill(pid);
    fixture.act(|core, env| core.tick(env, 1_000));
    assert_eq!(fixture.api.spawn_calls(), 2);
    let (_, second_pid) = fixture.current().ok_or("not restarted")?;
    fixture.api.kill(second_pid);
    fixture.act(|core, env| core.tick(env, 1_000));
    assert_eq!(fixture.api.spawn_calls(), 2);
    let run = fixture.core.run.as_ref().ok_or("no run")?;
    assert_eq!(run.phase, Phase::Failed { game_id: first });
    let name = fixture.core.game_name(first);
    assert!(fixture.core.notices().iter().any(|notice| {
        notice.kind == NoticeKind::VarietyFailed && notice.message == variety_failed_copy(&name)
    }));
    Ok(())
}

#[test]
fn unsaved_session_at_a_variety_start_pauses_with_nothing_running() -> TestResult {
    let mut fixture = Fixture::new()?;
    // A folder where session.json goes makes every session write fail.
    std::fs::create_dir(fixture.root.join("session.json.tmp"))?;
    let start = fixture.act(|core, env| core.variety_start(env, TWO_QUICK_GAMES));
    assert!(
        matches!(
            start,
            Err(ShellError::Tracker(TrackerError::SessionNotSaved {
                still_running: false,
                ..
            }))
        ),
        "{start:?}"
    );
    assert_eq!(fixture.current(), None);
    let run = fixture.core.run.as_ref().ok_or("no run")?;
    assert!(matches!(run.phase, Phase::Paused(_)), "{:?}", run.phase);
    Ok(())
}

#[test]
fn variety_stop_ends_the_run_and_clears_the_file() -> TestResult {
    let mut fixture = Fixture::new()?;
    fixture.act(|core, env| core.variety_start(env, TWO_QUICK_GAMES))?;
    let (_, pid) = fixture.current().ok_or("nothing running")?;
    fixture.act(|core, env| core.variety_stop(env))?;
    assert_eq!(fixture.api.terminated(), vec![pid]);
    assert!(fixture.core.run.is_none());
    assert!(load_run(&fixture.core.fs)?.is_none());
    Ok(())
}

#[test]
fn resume_into_a_gap_stops_a_library_game_and_stop_ends_one() -> TestResult {
    let gap_run = RunConfig {
        gap_secs: 60,
        ..TWO_QUICK_GAMES
    };
    let mut fixture = Fixture::new()?;
    fixture.act(|core, env| core.variety_start(env, gap_run))?;
    let (first, _) = queue(&fixture)?;
    for _ in 0..12 {
        fixture.act(|core, env| core.tick(env, 5_000));
    }
    let run = fixture.core.run.as_ref().ok_or("no run")?;
    assert!(matches!(run.phase, Phase::Gap { .. }), "{:?}", run.phase);
    assert_eq!(fixture.current(), None);

    // Paused in the gap, a Library game is allowed.
    fixture.act(|core, env| core.variety_pause(env))?;
    fixture.act(|core, env| core.play(env, &first.to_string()))?;
    let (_, library_pid) = fixture.current().ok_or("nothing running")?;

    // Resume takes over: the run goes back to its gap and the Library game stops.
    fixture.act(|core, env| core.variety_resume(env))?;
    let run = fixture.core.run.as_ref().ok_or("no run")?;
    assert!(matches!(run.phase, Phase::Gap { .. }), "{:?}", run.phase);
    assert_eq!(fixture.current(), None);
    assert!(fixture.api.terminated().contains(&library_pid));

    // Stop during the gap pauses the run and leaves nothing running.
    fixture.act(|core, env| core.stop(env))?;
    let run = fixture.core.run.as_ref().ok_or("no run")?;
    assert!(matches!(run.phase, Phase::Paused(_)), "{:?}", run.phase);
    assert_eq!(fixture.current(), None);
    Ok(())
}

#[test]
fn unreadable_run_file_turns_variety_off_and_is_kept() -> TestResult {
    // A folder where the file should be: the read fails without being a missing file.
    let mut fixture = Fixture::with_files(|root| std::fs::create_dir(root.join("variety.json")))?;
    assert!(fixture.report.run_error.is_some());
    assert!(fixture.has_notice(NoticeKind::RunProblem));
    let start = fixture.act(|core, env| core.variety_start(env, TWO_QUICK_GAMES));
    assert!(matches!(start, Err(ShellError::RunUnreadable)), "{start:?}");
    assert!(fixture.root.join("variety.json").is_dir());
    assert!(fixture.api.spawned().is_empty());
    // Library play still works.
    fixture.act(|core, env| core.play(env, "101"))?;
    Ok(())
}
