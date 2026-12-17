// SPDX-License-Identifier: GPL-3.0-or-later
// Mirra by T7SEN (https://github.com/T7SEN). Attribution term: see NOTICE.

use mirra_core::{RunConfig, ThemeChoice};

use super::model::*;
use crate::commands::tests::voice_problem;
use crate::state::{AppState, GameView, PhaseView, RunningView, SettingsView, VarietyView};

pub(crate) fn game(id: u64, name: &str) -> GameView {
    GameView {
        id: id.to_string(),
        name: name.to_string(),
        icon_url: None,
        pinned: false,
        played: false,
    }
}

pub(crate) fn running(name: &str, elapsed_secs: u64) -> RunningView {
    RunningView {
        game: game(1, name),
        started_at_ms: 0,
        elapsed_secs,
        from_variety: false,
    }
}

/// An idle state with the catalog loaded, a tracker and no recent games.
pub(crate) fn state() -> AppState {
    AppState {
        catalog_loading: false,
        catalog_count: 3,
        source: None,
        notices: Vec::new(),
        can_start: true,
        running: None,
        variety: None,
        settings: SettingsView {
            theme: ThemeChoice::System,
            launch_at_login: false,
            hotkey: None,
            library_max_minutes: 120,
            variety: RunConfig::default(),
            pinned: Vec::new(),
            recent: Vec::new(),
            baseline_games: 0,
            baseline_minutes: 0,
            tracked_minutes: 0,
            played_count: 0,
            onboarded: true,
        },
    }
}

fn run(phase: PhaseView, resume_offer: bool) -> VarietyView {
    VarietyView {
        config: RunConfig::default(),
        queue: vec![game(1, "Test Game")],
        finished: Vec::new(),
        phase,
        resume_offer,
    }
}

/// Each line as "<label> [on|off]", the submenu's games indented under it.
fn lines(entries: &[TrayEntry]) -> Vec<String> {
    let on = |enabled: bool| if enabled { "on" } else { "off" };
    let mut lines = Vec::new();
    for entry in entries {
        match entry {
            TrayEntry::Item(item) => lines.push(format!("{} [{}]", item.text, on(item.enabled))),
            TrayEntry::Submenu {
                text,
                enabled,
                items,
            } => {
                lines.push(format!("{text} [{}]", on(*enabled)));
                for item in items {
                    lines.push(format!("  {} [{}]", item.text, on(item.enabled)));
                }
            }
            TrayEntry::Separator => lines.push("-".into()),
        }
    }
    lines
}

#[test]
fn tray_menu_items_in_order() {
    let mut idle = state();
    idle.settings.recent = (1..=6)
        .map(|id| game(id, &format!("Test Game {id}")))
        .collect();
    assert_eq!(
        lines(&tray_menu_items(&idle)),
        [
            "Nothing playing [off]",
            "Stop [off]",
            "Recent games [on]",
            "  Test Game 1 [on]",
            "  Test Game 2 [on]",
            "  Test Game 3 [on]",
            "  Test Game 4 [on]",
            "  Test Game 5 [on]",
            "-",
            "Open Mirra [on]",
            "Quit [on]",
        ]
    );

    let mut playing = state();
    playing.running = Some(running("Test Game", 3723));
    playing.variety = Some(run(PhaseView::Idle, true));
    assert_eq!(
        lines(&tray_menu_items(&playing)),
        [
            "Now playing: Test Game (01:02:03) [off]",
            "Stop [on]",
            "Resume Variety run [on]",
            "Recent games [off]",
            "-",
            "Open Mirra [on]",
            "Quit [on]",
        ]
    );
}

#[test]
fn tray_menu_actions_and_ids_round_trip() {
    let mut s = state();
    s.settings.recent = vec![game(42, "Test Game")];
    s.variety = Some(run(PhaseView::Done, true));
    let mut actions = Vec::new();
    for entry in tray_menu_items(&s) {
        match entry {
            TrayEntry::Item(item) => actions.push(item.action),
            TrayEntry::Submenu { items, .. } => actions.extend(items.into_iter().map(|i| i.action)),
            TrayEntry::Separator => {}
        }
    }
    assert_eq!(
        actions,
        [
            None,
            Some(TrayAction::Stop),
            Some(TrayAction::Resume),
            Some(TrayAction::Play("42".into())),
            Some(TrayAction::Open),
            Some(TrayAction::Quit),
        ]
    );
    for action in actions.into_iter().flatten() {
        assert_eq!(TrayAction::from_menu_id(&action.menu_id()), Some(action));
    }
    assert_eq!(TrayAction::from_menu_id(NOW_PLAYING_ID), None);
    assert_eq!(TrayAction::from_menu_id(RECENT_ID), None);
    assert_eq!(TrayAction::from_menu_id(RECENT_PREFIX), None);
}

#[test]
fn tray_play_waits_while_a_run_plays_or_nothing_can_start() {
    let mut s = state();
    s.settings.recent = vec![game(7, "Test Game")];
    s.variety = Some(run(
        PhaseView::Gap {
            index: 0,
            left_ms: 10,
        },
        false,
    ));
    let entries = tray_menu_items(&s);
    // A run in a gap runs nothing, but Stop still pauses it.
    assert!(lines(&entries).contains(&"Stop [on]".to_string()));
    assert!(lines(&entries).contains(&"  Test Game [off]".to_string()));
    // No Resume item while the run moves and no offer waits.
    assert!(!lines(&entries).iter().any(|l| l.starts_with("Resume")));

    let mut no_tracker = state();
    no_tracker.can_start = false;
    no_tracker.settings.recent = vec![game(7, "Test Game")];
    no_tracker.variety = Some(run(PhaseView::Idle, true));
    let text = lines(&tray_menu_items(&no_tracker));
    assert!(text.contains(&"  Test Game [off]".to_string()));
    assert!(text.contains(&"Resume Variety run [off]".to_string()));
}

#[test]
fn tray_text_is_safe_for_the_menu() {
    assert_eq!(menu_text("Salt & Pepper"), "Salt && Pepper");
    assert_eq!(hms(0), "00:00:00");
    assert_eq!(hms(59), "00:00:59");
    assert_eq!(hms(360_000), "100:00:00");
    let long = "A".repeat(60);
    let text = now_playing_text(Some(&running(&long, 1)));
    assert_eq!(
        text,
        format!("Now playing: {}... (00:00:01)", "A".repeat(45))
    );
    // A name of exactly the limit stays whole, multi-byte letters included.
    let exact = "\u{e9}".repeat(NAME_LIMIT);
    assert_eq!(short_name(&exact), exact);
}

#[test]
fn tray_labels_pass_the_voice_rules() {
    let mut s = state();
    s.settings.recent = vec![game(7, "Test Game")];
    s.variety = Some(run(PhaseView::Idle, true));
    for label in lines(&tray_menu_items(&s)) {
        let label = label
            .trim()
            .trim_end_matches(" [on]")
            .trim_end_matches(" [off]");
        if label == "-" || label == "Test Game" {
            continue;
        }
        // Menu labels carry no closing period, so one is added for the shared check.
        assert_eq!(voice_problem(&format!("{label}.")), None, "{label}");
        // Sentence case: no capital after the first word, except the names Mirra and Variety.
        for word in label.split(' ').skip(1) {
            let first = word.chars().next().unwrap_or('a');
            assert!(
                !first.is_uppercase() || word == "Mirra" || word == "Variety",
                "{label}"
            );
        }
    }
}

#[test]
fn tray_rebuilds_only_when_the_shape_changes() {
    let mut a = state();
    a.running = Some(running("Test Game", 1));
    let mut b = a.clone();
    b.running = Some(running("Test Game", 2));
    assert_ne!(tray_menu_items(&a), tray_menu_items(&b));
    assert_eq!(
        menu_shape(&tray_menu_items(&a)),
        menu_shape(&tray_menu_items(&b))
    );
    // The catalog finishing its load fills Recent games, which needs a new menu.
    let mut loaded = a.clone();
    loaded.settings.recent = vec![game(9, "Test Game")];
    assert_ne!(
        menu_shape(&tray_menu_items(&a)),
        menu_shape(&tray_menu_items(&loaded))
    );
}

#[test]
fn tray_offers_resume_for_a_paused_run() {
    let mut s = state();
    s.variety = Some(run(
        PhaseView::Paused {
            inner: Box::new(PhaseView::Playing {
                index: 0,
                played_ms: 7_000,
            }),
        },
        false,
    ));
    let entries = tray_menu_items(&s);
    let text = lines(&entries);
    assert!(
        text.contains(&"Resume Variety run [on]".to_string()),
        "{text:?}"
    );
    // Nothing runs while paused, so Stop has nothing to do.
    assert!(text.contains(&"Stop [off]".to_string()), "{text:?}");

    s.can_start = false;
    let text = lines(&tray_menu_items(&s));
    assert!(
        text.contains(&"Resume Variety run [off]".to_string()),
        "{text:?}"
    );

    s.can_start = true;
    s.variety = Some(run(PhaseView::Done, false));
    let text = lines(&tray_menu_items(&s));
    assert!(!text.iter().any(|l| l.starts_with("Resume")), "{text:?}");
}
