// SPDX-License-Identifier: GPL-3.0-or-later
// Mirra by T7SEN (https://github.com/T7SEN). Attribution term: see NOTICE.

//! The tray menu as data, built from the state alone, so its order, labels and ids are tested
//! without a window or a main thread.

use crate::state::{AppState, PhaseView, RunningView};

pub const NOW_PLAYING_ID: &str = "now_playing";
const STOP_ID: &str = "stop";
const RESUME_ID: &str = "resume";
pub const RECENT_ID: &str = "recent";
pub const RECENT_PREFIX: &str = "recent:";
const OPEN_ID: &str = "open";
const QUIT_ID: &str = "quit";
/// The most recent games the submenu lists.
const RECENT_SHOWN: usize = 5;
/// Longer names are cut, so one long title cannot widen the whole menu.
pub const NAME_LIMIT: usize = 48;

/// What a menu item does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TrayAction {
    Stop,
    Resume,
    /// Plays the game with this id, as the Library does.
    Play(String),
    Open,
    Quit,
}

impl TrayAction {
    pub fn menu_id(&self) -> String {
        match self {
            TrayAction::Stop => STOP_ID.into(),
            TrayAction::Resume => RESUME_ID.into(),
            TrayAction::Play(id) => format!("{RECENT_PREFIX}{id}"),
            TrayAction::Open => OPEN_ID.into(),
            TrayAction::Quit => QUIT_ID.into(),
        }
    }

    pub fn from_menu_id(id: &str) -> Option<TrayAction> {
        match id {
            STOP_ID => Some(TrayAction::Stop),
            RESUME_ID => Some(TrayAction::Resume),
            OPEN_ID => Some(TrayAction::Open),
            QUIT_ID => Some(TrayAction::Quit),
            _ => id
                .strip_prefix(RECENT_PREFIX)
                .filter(|game| !game.is_empty())
                .map(|game| TrayAction::Play(game.to_string())),
        }
    }
}

/// One clickable line. `action` is `None` only for Now playing, which does nothing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrayItem {
    pub action: Option<TrayAction>,
    pub text: String,
    pub enabled: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TrayEntry {
    Item(TrayItem),
    Submenu {
        text: String,
        enabled: bool,
        items: Vec<TrayItem>,
    },
    Separator,
}

/// `HH:MM:SS`, with hours past 99 written out in full.
pub fn hms(secs: u64) -> String {
    format!("{:02}:{:02}:{:02}", secs / 3600, secs / 60 % 60, secs % 60)
}

pub fn short_name(name: &str) -> String {
    if name.chars().count() <= NAME_LIMIT {
        return name.to_string();
    }
    let cut: String = name.chars().take(NAME_LIMIT - 3).collect();
    format!("{}...", cut.trim_end())
}

pub fn now_playing_text(running: Option<&RunningView>) -> String {
    match running {
        Some(running) => format!(
            "Now playing: {} ({})",
            short_name(&running.game.name),
            hms(running.elapsed_secs)
        ),
        None => "Nothing playing".into(),
    }
}

/// A run that moves on by itself: Play is refused then, and Stop pauses it.
fn run_moving(state: &AppState) -> bool {
    state.variety.as_ref().is_some_and(|run| {
        !run.resume_offer
            && matches!(
                run.phase,
                PhaseView::Idle | PhaseView::Playing { .. } | PhaseView::Gap { .. }
            )
    })
}

fn item(action: Option<TrayAction>, text: impl Into<String>, enabled: bool) -> TrayEntry {
    TrayEntry::Item(TrayItem {
        action,
        text: text.into(),
        enabled,
    })
}

/// The menu, top to bottom: Now playing, Stop, Resume Variety run (while the resume offer
/// waits or the run is paused), Recent games, Open Mirra, Quit.
pub fn tray_menu_items(state: &AppState) -> Vec<TrayEntry> {
    let moving = run_moving(state);
    let mut entries = vec![
        item(None, now_playing_text(state.running.as_ref()), false),
        item(
            Some(TrayAction::Stop),
            "Stop",
            state.running.is_some() || moving,
        ),
    ];
    // A tray Stop pauses a run, so the tray offers Resume for a paused run too, not only the
    // offer after a restart.
    if state
        .variety
        .as_ref()
        .is_some_and(|run| run.resume_offer || matches!(run.phase, PhaseView::Paused { .. }))
    {
        entries.push(item(
            Some(TrayAction::Resume),
            "Resume Variety run",
            state.can_start && !state.catalog_loading,
        ));
    }
    let recent: Vec<TrayItem> = state
        .settings
        .recent
        .iter()
        .take(RECENT_SHOWN)
        .map(|game| TrayItem {
            action: Some(TrayAction::Play(game.id.clone())),
            text: short_name(&game.name),
            enabled: state.can_start && !moving,
        })
        .collect();
    entries.push(TrayEntry::Submenu {
        text: "Recent games".into(),
        enabled: !recent.is_empty(),
        items: recent,
    });
    entries.push(TrayEntry::Separator);
    entries.push(item(Some(TrayAction::Open), "Open Mirra", true));
    entries.push(item(Some(TrayAction::Quit), "Quit", true));
    entries
}

/// The entries with Now playing's text left out: the menu is rebuilt only when this changes,
/// and the text alone is updated every second.
pub fn menu_shape(entries: &[TrayEntry]) -> Vec<TrayEntry> {
    entries
        .iter()
        .map(|entry| match entry {
            TrayEntry::Item(item) if item.action.is_none() => TrayEntry::Item(TrayItem {
                text: String::new(),
                ..item.clone()
            }),
            other => other.clone(),
        })
        .collect()
}

/// Windows reads `&` in menu text as a mnemonic marker; `&&` shows one `&`.
pub fn menu_text(text: &str) -> String {
    text.replace('&', "&&")
}
