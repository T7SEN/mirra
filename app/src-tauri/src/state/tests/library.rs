// SPDX-License-Identifier: GPL-3.0-or-later
// Mirra by T7SEN (https://github.com/T7SEN). Attribution term: see NOTICE.

//! Library play and stop, delete, quit, and the startup problems that turn them off.

use mirra_core::TrackerError;

use super::super::views::{SETTINGS_NOT_SAVED, stand_ins_kept_copy};
use super::super::{NoticeKind, ShellError};
use super::{Fixture, TEST_EXE, TestResult, test_copy};
use crate::paths::GAMES_DIR;

#[test]
fn play_installs_test_stand_in_and_records_recent() -> TestResult {
    let mut fixture = Fixture::new()?;
    let outcome = fixture.act(|core, env| core.play(env, "102"))?;
    assert_eq!(outcome.running.game.id, "102");
    assert!(!outcome.running.from_variety);
    let spawned = fixture.api.spawned();
    assert_eq!(spawned.len(), 1);
    let exe = spawned.first().ok_or("nothing spawned")?;
    assert_eq!(exe.file_name(), Some(TEST_EXE.as_ref()));
    assert!(test_copy(&fixture, "102").is_file());
    assert_eq!(fixture.core.settings.recent, vec![102]);
    let saved = std::fs::read_to_string(fixture.root.join("settings.json"))?;
    assert!(saved.contains("102"));
    Ok(())
}

#[test]
fn library_game_that_closes_by_itself_stops_showing() -> TestResult {
    let mut fixture = Fixture::new()?;
    fixture.act(|core, env| core.play(env, "101"))?;
    let (_, pid) = fixture.current().ok_or("nothing running")?;
    let report = fixture.act(|core, env| core.tick(env, 1_000));
    assert!(!report.changed);
    assert!(fixture.current().is_some());

    fixture.api.kill(pid);
    let report = fixture.act(|core, env| core.tick(env, 1_000));
    assert!(report.changed);
    assert!(report.errors.is_empty(), "{:?}", report.errors);
    assert_eq!(fixture.current(), None);
    assert!(fixture.api.terminated().is_empty());
    Ok(())
}

#[test]
fn library_record_goes_when_its_pid_now_belongs_to_another_program() -> TestResult {
    let mut fixture = Fixture::new()?;
    fixture.act(|core, env| core.play(env, "101"))?;
    let (_, pid) = fixture.current().ok_or("nothing running")?;
    // The stand-in exited and Windows gave its PID to another program.
    fixture.api.reuse(pid);
    let report = fixture.act(|core, env| core.tick(env, 1_000));
    assert!(report.changed);
    assert_eq!(fixture.current(), None);
    assert!(fixture.api.terminated().is_empty());
    Ok(())
}

#[test]
fn quit_stops_running() -> TestResult {
    let mut fixture = Fixture::new()?;
    fixture.act(|core, env| core.play(env, "101"))?;
    let (_, pid) = fixture.current().ok_or("nothing running")?;
    let report = fixture.act(|core, env| core.quit(env));
    assert!(report.errors.is_empty(), "{:?}", report.errors);
    assert_eq!(fixture.current(), None);
    assert_eq!(fixture.api.terminated(), vec![pid]);
    Ok(())
}

#[test]
fn stop_of_foreign_process_is_refused() -> TestResult {
    let mut fixture = Fixture::new()?;
    fixture.act(|core, env| core.play(env, "101"))?;
    let (_, pid) = fixture.current().ok_or("nothing running")?;
    fixture.api.reuse(pid);
    let result = fixture.act(|core, env| core.stop(env));
    assert!(matches!(result, Err(ShellError::NotOurs)), "{result:?}");
    assert!(fixture.api.terminated().is_empty());
    Ok(())
}

#[test]
fn stop_of_a_game_already_gone_is_fine() -> TestResult {
    let mut fixture = Fixture::new()?;
    fixture.act(|core, env| core.play(env, "101"))?;
    let (_, pid) = fixture.current().ok_or("nothing running")?;
    fixture.api.kill(pid);
    fixture.act(|core, env| core.stop(env))?;
    assert_eq!(fixture.current(), None);
    Ok(())
}

#[test]
fn delete_keeps_the_folders_of_running_stand_ins() -> TestResult {
    let mut fixture = Fixture::new()?;
    fixture.act(|core, env| core.play(env, "102"))?;
    fixture.act(|core, env| core.play(env, "101"))?;
    let (_, pid) = fixture.current().ok_or("nothing running")?;
    fixture.api.stick(pid);
    let removed = fixture.act(|core, env| core.delete_all_fakes(env))?;
    assert_eq!(removed, 1);
    assert!(test_copy(&fixture, "101").is_file());
    assert!(!fixture.root.join(GAMES_DIR).join("102").exists());
    let kept: Vec<_> = fixture
        .core
        .notices()
        .into_iter()
        .filter(|notice| notice.kind == NoticeKind::StandInsKept)
        .collect();
    assert_eq!(kept.len(), 1);
    assert_eq!(
        kept.first().map(|notice| notice.message.clone()),
        Some(stand_ins_kept_copy(1))
    );
    Ok(())
}

#[test]
fn delete_with_nothing_running_removes_every_folder() -> TestResult {
    let mut fixture = Fixture::new()?;
    fixture.act(|core, env| core.play(env, "102"))?;
    fixture.act(|core, env| core.play(env, "101"))?;
    let removed = fixture.act(|core, env| core.delete_all_fakes(env))?;
    assert_eq!(removed, 2);
    assert_eq!(fixture.current(), None);
    assert!(!fixture.has_notice(NoticeKind::StandInsKept));
    Ok(())
}

#[test]
fn session_problem_blocks_play() -> TestResult {
    // A folder where the file should be: the read fails without being a missing file.
    let mut fixture = Fixture::with_files(|root| std::fs::create_dir(root.join("session.json")))?;
    assert!(matches!(
        fixture.report.tracker_error,
        Some(TrackerError::SessionUnreadable(_))
    ));
    let state = fixture.core.app_state(std::time::SystemTime::now());
    assert!(!state.can_start);
    assert!(fixture.has_notice(NoticeKind::SessionProblem));
    let play = fixture.act(|core, env| core.play(env, "101"));
    assert!(matches!(play, Err(ShellError::NoTracker)), "{play:?}");
    let start = fixture.act(|core, env| core.variety_start(env, Default::default()));
    assert!(matches!(start, Err(ShellError::NoTracker)), "{start:?}");
    assert!(fixture.api.spawned().is_empty());
    Ok(())
}

#[test]
fn unreadable_settings_keep_the_file_and_refuse_saves() -> TestResult {
    let mut fixture = Fixture::with_files(|root| std::fs::create_dir(root.join("settings.json")))?;
    assert!(fixture.core.settings_unreadable);
    assert!(fixture.has_notice(NoticeKind::SettingsProblem));
    let pin = fixture.act(|core, env| core.set_pinned(env, "101", true));
    assert!(
        matches!(pin, Err(ShellError::SettingsUnreadable)),
        "{pin:?}"
    );
    // Play still works; only its save is skipped.
    fixture.act(|core, env| core.play(env, "101"))?;
    assert!(fixture.root.join("settings.json").is_dir());
    Ok(())
}

#[test]
fn failed_settings_save_raises_a_notice_and_keeps_the_old_pins() -> TestResult {
    let mut fixture = Fixture::new()?;
    std::fs::create_dir(fixture.root.join("settings.json"))?;
    let pin = fixture.act(|core, env| core.set_pinned(env, "101", true));
    assert!(matches!(pin, Err(ShellError::Store(_))), "{pin:?}");
    assert!(fixture.core.settings.pinned.is_empty());
    fixture.act(|core, env| core.play(env, "101"))?;
    let notices = fixture.core.notices();
    assert!(notices.iter().any(
        |notice| notice.kind == NoticeKind::SaveFailed && notice.message == SETTINGS_NOT_SAVED
    ));
    Ok(())
}

#[test]
fn unknown_and_bad_ids_are_refused() -> TestResult {
    let mut fixture = Fixture::new()?;
    for id in ["999", "not a number", ""] {
        let play = fixture.act(|core, env| core.play(env, id));
        assert!(matches!(play, Err(ShellError::UnknownGame)), "{play:?}");
    }
    assert_eq!(fixture.api.spawn_calls(), 0);
    Ok(())
}

#[test]
fn nothing_starts_after_quit() -> TestResult {
    let mut fixture = Fixture::new()?;
    fixture.act(|core, env| core.variety_start(env, TWO_QUICK_GAMES_FOR_QUIT))?;
    fixture.act(|core, env| core.quit(env));
    let spawned = fixture.api.spawn_calls();
    // Actions that were waiting for the lock when the shutdown took it.
    let play = fixture.act(|core, env| core.play(env, "101"));
    assert!(matches!(play, Err(ShellError::Quitting)), "{play:?}");
    let resume = fixture.act(|core, env| core.variety_resume(env));
    assert!(matches!(resume, Err(ShellError::Quitting)), "{resume:?}");
    let start = fixture.act(|core, env| core.variety_start(env, TWO_QUICK_GAMES_FOR_QUIT));
    assert!(matches!(start, Err(ShellError::Quitting)), "{start:?}");
    let report = fixture.act(|core, env| core.tick(env, 5_000));
    assert!(!report.changed);
    assert_eq!(fixture.api.spawn_calls(), spawned);
    assert_eq!(fixture.current(), None);
    Ok(())
}

const TWO_QUICK_GAMES_FOR_QUIT: mirra_core::RunConfig = mirra_core::RunConfig {
    count: 2,
    minutes: 1,
    gap_secs: 0,
    skip_played: false,
};
