// SPDX-License-Identifier: GPL-3.0-or-later
// Mirra by T7SEN (https://github.com/T7SEN). Attribution term: see NOTICE.

//! What the UI receives: search results, the catalog notices and their copy.

use mirra_core::{FsError, Notice, Source, TrackerError};

use super::super::NoticeKind;
use super::super::views::{
    RUN_NOT_CLEARED, RUN_NOT_SAVED, SEARCH_LIMIT, SESSION_NOT_SAVED, SETTINGS_NOT_SAVED,
    SETTINGS_PROBLEM, VARIETY_RESUME, catalog_notice_copy, session_problem_copy,
    stand_ins_kept_copy, variety_failed_copy,
};
use super::{Fixture, TestResult, test_catalog};
use crate::commands::tests::voice_problem;

#[test]
fn search_returns_views_with_string_ids() -> TestResult {
    let fixture = Fixture::new()?;
    let hits = fixture.core.search("self-test two");
    assert_eq!(hits.first().map(|game| game.id.as_str()), Some("102"));
    assert!(hits.len() <= SEARCH_LIMIT);
    Ok(())
}

#[test]
fn notice_copy_passes_voice_rules() -> TestResult {
    let mut copy = vec![
        SETTINGS_PROBLEM.to_string(),
        VARIETY_RESUME.to_string(),
        SETTINGS_NOT_SAVED.to_string(),
        RUN_NOT_SAVED.to_string(),
        RUN_NOT_CLEARED.to_string(),
        SESSION_NOT_SAVED.to_string(),
        stand_ins_kept_copy(1),
        stand_ins_kept_copy(3),
        // A neutral name: a real title can hold a banned word, as "Just Cause" does.
        variety_failed_copy("Self-test one"),
    ];
    for error in [
        TrackerError::SessionUnreadable(FsError::NotFound),
        TrackerError::SessionSetAside(FsError::NotFound),
    ] {
        copy.push(session_problem_copy(&error).to_string());
    }
    for source in [Source::Bundled, Source::Cache, Source::Discord] {
        for notice in [
            Notice::Offline,
            Notice::DiscordError(503),
            Notice::ListChanged,
        ] {
            copy.push(catalog_notice_copy(notice, source));
        }
    }
    for text in &copy {
        if let Some(problem) = voice_problem(text) {
            return Err(problem.into());
        }
    }
    assert_eq!(
        catalog_notice_copy(Notice::Offline, Source::Bundled),
        "You're offline. Mirra is using its built-in game list."
    );
    assert_eq!(
        catalog_notice_copy(Notice::ListChanged, Source::Cache),
        "Discord's game list changed. Mirra is using the last good copy."
    );
    assert_eq!(
        catalog_notice_copy(Notice::DiscordError(503), Source::Cache),
        "Discord didn't send its game list (error 503). Mirra is using the last good copy."
    );
    Ok(())
}

#[test]
fn empty_catalog_never_replaces_one_in_hand() -> TestResult {
    let mut fixture = Fixture::new()?;
    let mut empty = test_catalog();
    empty.games.clear();
    empty.notice = Some(Notice::ListChanged);
    fixture.core.set_catalog(empty);
    let state = fixture.core.app_state(std::time::SystemTime::now());
    assert_eq!(state.catalog_count, 3);
    assert!(fixture.has_notice(NoticeKind::ListChanged));
    Ok(())
}

#[test]
fn tray_failure_notice_shows_until_a_tray_action_works() -> TestResult {
    let mut fixture = Fixture::new()?;
    fixture.core.note_tray_result(Some("First failure.".into()));
    fixture
        .core
        .note_tray_result(Some("Second failure.".into()));
    let shown: Vec<_> = fixture
        .core
        .notices()
        .into_iter()
        .filter(|notice| notice.kind == NoticeKind::TrayFailed)
        .collect();
    assert_eq!(shown.len(), 1, "the newer failure replaces the older");
    assert_eq!(shown[0].message, "Second failure.");
    fixture.core.note_tray_result(None);
    assert!(!fixture.has_notice(NoticeKind::TrayFailed));
    Ok(())
}
