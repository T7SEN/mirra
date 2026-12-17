// SPDX-License-Identifier: GPL-3.0-or-later
// Mirra by T7SEN (https://github.com/T7SEN). Attribution term: see NOTICE.

//! What the UI receives: the views built from the core, and the notices with their copy.
//! Notices that follow from the state (the list's
//! source, the session file, the settings file, the run) are built here each time; only those
//! an action raised sit in `Core::notices`.

use std::time::{SystemTime, UNIX_EPOCH};

use mirra_core::variety::current_game;
use mirra_core::{Game, Notice, Phase, Source, TrackerError};

use super::{
    AppState, Core, GameView, NoticeKind, NoticeView, PhaseView, RunningView, SettingsView,
    Snapshot, SourceView, VarietyView,
};

/// The most results `search` returns.
pub const SEARCH_LIMIT: usize = 50;

/// Shown for an id the catalog does not hold (still loading, or gone from a newer list).
const UNKNOWN_GAME: &str = "Unknown game";

pub(crate) const SETTINGS_PROBLEM: &str = "Mirra couldn't read your settings, so it's using the \
    defaults and won't save changes. Check that the data folder isn't read-only, then restart \
    Mirra.";
pub(crate) const RUN_PROBLEM: &str = "Mirra couldn't read the saved Variety run, so Variety is \
    off and the file is kept. Check that the data folder isn't read-only, then restart Mirra.";
pub(crate) const VARIETY_RESUME: &str =
    "A Variety run was still going when Mirra closed. Resume it or stop it.";
/// The fixed copy for a failed settings save.
pub(crate) const SETTINGS_NOT_SAVED: &str = "Mirra couldn't save your settings. Check that the \
    data folder isn't read-only, then try again.";
pub(crate) const RUN_NOT_SAVED: &str = "Mirra couldn't save the Variety run, so a restart may \
    lose its progress. Check that the data folder isn't read-only.";
pub(crate) const RUN_NOT_CLEARED: &str = "Mirra couldn't clear the Variety run, so it may be \
    offered again after a restart. Check that the data folder isn't read-only.";
pub(crate) const RUN_START_FAILED: &str = "The Variety run is paused because Mirra couldn't \
    start its next game. Resume it to try again.";
pub(crate) const HOTKEY_NOT_WORKING: &str = "Windows didn't accept your Mirra shortcut, which \
    often means another app uses it. Pick a different one in Settings.";
pub(crate) const SESSION_NOT_SAVED: &str = "Mirra couldn't save its record of running games. \
    Check that the data folder isn't read-only.";

/// The catalog notice, worded by where the list in hand came from.
pub(crate) fn catalog_notice_copy(notice: Notice, source: Source) -> String {
    let fallback = match source {
        Source::Bundled => "Mirra is using its built-in game list.",
        Source::Cache | Source::Discord => "Mirra is using the last good copy.",
    };
    match notice {
        Notice::Offline => format!("You're offline. {fallback}"),
        Notice::DiscordError(code) => {
            format!("Discord didn't send its game list (error {code}). {fallback}")
        }
        Notice::ListChanged => format!("Discord's game list changed. {fallback}"),
    }
}

/// The way out for a session file Mirra could not use: a restart often clears a passing read
/// error; moving the file lets the next start begin with an empty session.
pub(crate) fn session_problem_copy(error: &TrackerError) -> &'static str {
    match error {
        TrackerError::SessionSetAside(_) => {
            "Mirra's record of running games is damaged, so Play and Variety are off. Restart \
             Mirra, and if this happens again, move session.json out of the data folder."
        }
        _ => {
            "Mirra couldn't read its record of running games, so Play and Variety are off. \
             Restart Mirra, and if this happens again, move session.json out of the data folder."
        }
    }
}

pub(crate) fn variety_failed_copy(name: &str) -> String {
    format!("{name} stopped by itself. The run ended; start it again to continue.")
}

pub(crate) fn stand_ins_kept_copy(count: usize) -> String {
    if count == 1 {
        "Mirra couldn't stop 1 fake game, so its folder stayed. It closes by itself later; \
         delete again after that."
            .to_string()
    } else {
        format!(
            "Mirra couldn't stop {count} fake games, so their folders stayed. They close by \
             themselves later; delete again after that."
        )
    }
}

fn unix_ms(time: SystemTime) -> u64 {
    time.duration_since(UNIX_EPOCH)
        .map(|d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
        .unwrap_or(0)
}

impl Core {
    pub(crate) fn game(&self, id: u64) -> Option<&Game> {
        let loaded = self.catalog.as_ref()?;
        let position = *loaded.by_id.get(&id)?;
        loaded.catalog.games.get(position)
    }

    /// The view of a game in the catalog, or `None` while the catalog does not hold it.
    pub fn game_view(&self, id: u64) -> Option<GameView> {
        self.game(id).map(|game| self.view_of(game))
    }

    fn view_of(&self, game: &Game) -> GameView {
        GameView {
            id: game.id.to_string(),
            name: game.name.clone(),
            icon_url: game
                .icon_hash
                .as_deref()
                .and_then(|hash| crate::icons::icon_url(game.id, hash)),
            pinned: self.settings.pinned.contains(&game.id),
            played: self.settings.played.contains(&game.id),
        }
    }

    /// A game that must show even when the catalog does not hold it, such as the one running.
    fn view_or_placeholder(&self, id: u64) -> GameView {
        self.game_view(id).unwrap_or_else(|| GameView {
            id: id.to_string(),
            name: UNKNOWN_GAME.to_string(),
            icon_url: None,
            pinned: self.settings.pinned.contains(&id),
            played: self.settings.played.contains(&id),
        })
    }

    pub(crate) fn game_name(&self, id: u64) -> String {
        self.game(id)
            .map_or_else(|| UNKNOWN_GAME.to_string(), |game| game.name.clone())
    }

    /// At most `SEARCH_LIMIT` games, best first; nothing while the catalog loads.
    pub fn search(&self, text: &str) -> Vec<GameView> {
        let Some(loaded) = self.catalog.as_ref() else {
            return Vec::new();
        };
        loaded
            .index
            .query(text, SEARCH_LIMIT)
            .into_iter()
            .filter_map(|id| self.game_view(id))
            .collect()
    }

    /// The stand-in running now, with its time so far measured against `now`.
    pub fn running_view(&self, now: SystemTime) -> Option<RunningView> {
        let running = self.tracker.as_ref()?.current()?;
        let from_variety = self
            .run
            .as_ref()
            .is_some_and(|run| run.live && current_game(run) == Some(running.game_id));
        Some(RunningView {
            game: self.view_or_placeholder(running.game_id),
            started_at_ms: unix_ms(running.started_at),
            elapsed_secs: now
                .duration_since(running.started_at)
                .map_or(0, |elapsed| elapsed.as_secs()),
            from_variety,
        })
    }

    fn phase_view(&self, phase: &Phase) -> PhaseView {
        match phase {
            Phase::Idle => PhaseView::Idle,
            Phase::Playing { index, played_ms } => PhaseView::Playing {
                index: *index,
                played_ms: *played_ms,
            },
            Phase::Gap { index, left_ms } => PhaseView::Gap {
                index: *index,
                left_ms: *left_ms,
            },
            Phase::Paused(inner) => PhaseView::Paused {
                inner: Box::new(self.phase_view(inner)),
            },
            Phase::Done => PhaseView::Done,
            Phase::Failed { game_id } => PhaseView::Failed {
                game_id: game_id.to_string(),
                name: self.game_name(*game_id),
            },
        }
    }

    fn variety_view(&self) -> Option<VarietyView> {
        let run = self.run.as_ref()?;
        Some(VarietyView {
            config: run.config,
            queue: run
                .queue
                .iter()
                .map(|&id| self.view_or_placeholder(id))
                .collect(),
            finished: run.finished.iter().map(u64::to_string).collect(),
            phase: self.phase_view(&run.phase),
            resume_offer: self.resume_offer,
        })
    }

    fn settings_view(&self) -> SettingsView {
        let s = &self.settings;
        let games = |ids: &[u64]| ids.iter().filter_map(|&id| self.game_view(id)).collect();
        SettingsView {
            theme: s.theme,
            launch_at_login: s.launch_at_login,
            hotkey: s.hotkey.clone(),
            library_max_minutes: s.library_max_minutes,
            variety: s.variety,
            pinned: games(&s.pinned),
            recent: games(&s.recent),
            baseline_games: s.baseline_games,
            baseline_minutes: s.baseline_minutes,
            tracked_minutes: s.tracked_minutes,
            played_count: s.played.len(),
            onboarded: s.onboarded,
        }
    }

    /// Every notice to show, the ones that follow from the state first.
    pub fn notices(&self) -> Vec<NoticeView> {
        let mut notices = Vec::new();
        let mut push = |kind, message: String| notices.push(NoticeView { kind, message });
        if let Some(loaded) = &self.catalog
            && let Some(notice) = loaded.catalog.notice
        {
            let kind = match notice {
                Notice::Offline => NoticeKind::Offline,
                Notice::DiscordError(_) => NoticeKind::DiscordError,
                Notice::ListChanged => NoticeKind::ListChanged,
            };
            push(kind, catalog_notice_copy(notice, loaded.catalog.source));
        }
        if let Some(error) = &self.tracker_problem {
            push(
                NoticeKind::SessionProblem,
                session_problem_copy(error).to_string(),
            );
        }
        if self.settings_unreadable {
            push(NoticeKind::SettingsProblem, SETTINGS_PROBLEM.to_string());
        }
        if self.run_unreadable {
            push(NoticeKind::RunProblem, RUN_PROBLEM.to_string());
        }
        if self.resume_offer {
            push(NoticeKind::VarietyResume, VARIETY_RESUME.to_string());
        }
        if let Some(Phase::Failed { game_id }) = self.run.as_ref().map(|run| &run.phase) {
            push(
                NoticeKind::VarietyFailed,
                variety_failed_copy(&self.game_name(*game_id)),
            );
        }
        notices.extend(self.notices.iter().cloned());
        notices
    }

    /// The whole state for `get_state` and every `state-changed` event.
    /// The state for `publish`. Taken under the lock, so the numbers follow the lock's order.
    pub fn snapshot(&mut self, now: SystemTime) -> Snapshot {
        self.state_seq = self.state_seq.saturating_add(1);
        Snapshot {
            seq: self.state_seq,
            state: self.app_state(now),
        }
    }

    pub fn app_state(&self, now: SystemTime) -> AppState {
        AppState {
            catalog_loading: self.catalog_loading,
            catalog_count: self
                .catalog
                .as_ref()
                .map_or(0, |loaded| loaded.catalog.games.len()),
            source: self
                .catalog
                .as_ref()
                .map(|loaded| match loaded.catalog.source {
                    Source::Cache => SourceView::Cache,
                    Source::Discord => SourceView::Discord,
                    Source::Bundled => SourceView::Bundled,
                }),
            notices: self.notices(),
            can_start: self.tracker.is_some(),
            running: self.running_view(now),
            variety: self.variety_view(),
            settings: self.settings_view(),
        }
    }

    /// Shows `message` under `kind`, once.
    pub(crate) fn raise_notice(&mut self, kind: NoticeKind, message: String) {
        if !self
            .notices
            .iter()
            .any(|n| n.kind == kind && n.message == message)
        {
            self.notices.push(NoticeView { kind, message });
        }
    }

    /// Clears the notice once the action that raised it works again. Matching the text as well
    /// keeps a failed run save on screen when a settings save works.
    pub(crate) fn clear_notice(&mut self, kind: NoticeKind, message: &str) {
        self.notices
            .retain(|n| !(n.kind == kind && n.message == message));
    }

    /// Drops every notice of `kind`, for one whose text carries a count.
    pub(crate) fn clear_notices(&mut self, kind: NoticeKind) {
        self.notices.retain(|n| n.kind != kind);
    }

    /// After a tray action: its failure copy replaces any earlier one, and a success clears it.
    pub(crate) fn note_tray_result(&mut self, failure: Option<String>) {
        self.clear_notices(NoticeKind::TrayFailed);
        if let Some(message) = failure {
            self.raise_notice(NoticeKind::TrayFailed, message);
        }
    }
}
