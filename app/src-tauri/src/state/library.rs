// SPDX-License-Identifier: GPL-3.0-or-later
// Mirra by T7SEN (https://github.com/T7SEN). Attribution term: see NOTICE.

//! Library play and stop, deleting the fake games, and quitting. Every stand-in starts through
//! `start_game`, so a Library start and a Variety start pass the same path checks.

use std::time::SystemTime;

use mirra_core::store::push_recent;
use mirra_core::variety::current_game;
use mirra_core::{Phase, StartRequest, Started, StopResult, TrackerEnv, pick_launch_executable};

use super::views::{SESSION_NOT_SAVED, stand_ins_kept_copy};
use super::{Core, NoticeKind, RunningView, ShellError};
use crate::icons::cached_icon;
use crate::install::{STAND_IN, delete_games, install_stand_in};

/// An icon to download on a background thread for the next start; this one went without.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IconFetch {
    pub app_id: u64,
    pub hash: String,
}

/// What a Library start did.
#[derive(Debug)]
pub struct PlayOutcome {
    pub running: RunningView,
    /// Pass to `spawn_icon_fetch`.
    pub icon_fetch: Option<IconFetch>,
}

/// What `quit` could not do, for the log; Mirra exits either way.
#[derive(Debug, Default)]
pub struct QuitReport {
    pub errors: Vec<ShellError>,
}

impl Core {
    /// True while a run moves on by itself: planned, playing or in a gap, and not waiting on
    /// the resume offer. Play is refused then, because a Library start would stop the run's
    /// stand-in and its next tick would spend the restart.
    pub(crate) fn run_is_playing(&self) -> bool {
        !self.resume_offer
            && self.run.as_ref().is_some_and(|run| {
                matches!(
                    run.phase,
                    Phase::Idle | Phase::Playing { .. } | Phase::Gap { .. }
                )
            })
    }

    /// Writes the stand-in under `data\games\` and starts it. The icon goes along only when it
    /// is already cached; otherwise the start goes ahead without it and the caller downloads it
    /// for next time, so no start waits on the network.
    pub(crate) fn start_game(
        &mut self,
        env: &TrackerEnv<'_>,
        id: u64,
        max_minutes: u32,
    ) -> Result<(Started, Option<IconFetch>), ShellError> {
        let loaded = self.catalog.as_ref().ok_or(ShellError::CatalogLoading)?;
        let game = loaded
            .by_id
            .get(&id)
            .and_then(|&position| loaded.catalog.games.get(position))
            .ok_or(ShellError::UnknownGame)?;
        let target = pick_launch_executable(game).ok_or(ShellError::UnsafeGame)?;
        let tracker = self.tracker.as_mut().ok_or(ShellError::NoTracker)?;
        install_stand_in(&self.games_root, id, &target, STAND_IN)?;
        let icon = cached_icon(env.fs, &self.root, id);
        let started = tracker.start(
            env,
            &StartRequest {
                game,
                target: &target,
                title: &game.name,
                icon: icon.as_deref(),
                max_minutes,
            },
        )?;
        let fetch = match (&icon, &game.icon_hash) {
            (None, Some(hash)) => Some(IconFetch {
                app_id: id,
                hash: hash.clone(),
            }),
            _ => None,
        };
        Ok((started, fetch))
    }

    /// Starts a Library game, stopping the one running. Refused while a Variety run plays, and
    /// while no tracker exists.
    pub fn play(&mut self, env: &TrackerEnv<'_>, game_id: &str) -> Result<PlayOutcome, ShellError> {
        if self.quitting {
            return Err(ShellError::Quitting);
        }
        if self.run_is_playing() {
            return Err(ShellError::VarietyPlaying);
        }
        if self.tracker.is_none() {
            return Err(ShellError::NoTracker);
        }
        let id = Core::parse_game_id(game_id)?;
        let max_minutes = self.settings.library_max_minutes;
        // The leftovers the start retried stay readable through `Tracker::leftovers`.
        let (_, icon_fetch) = self.start_game(env, id, max_minutes)?;

        push_recent(&mut self.settings, id);
        self.save_settings_or_notice(env.fs);
        let running = self
            .running_view(SystemTime::now())
            .ok_or(ShellError::UnknownGame)?;
        Ok(PlayOutcome {
            running,
            icon_fetch,
        })
    }

    /// True when `id` is the game the run has running now.
    pub(crate) fn run_owns(&self, id: u64) -> bool {
        self.run
            .as_ref()
            .is_some_and(|run| run.live && current_game(run) == Some(id))
    }

    /// Stops what runs. A live Variety run is paused first, so it does not start its game again
    /// on the next tick; Resume picks it up with its time kept. A Library game still running
    /// after that (one started while the run was paused, now in its gap) stops too.
    pub fn stop(&mut self, env: &TrackerEnv<'_>) -> Result<(), ShellError> {
        if self.run_is_playing() {
            self.pause_run(env)?;
        }
        let Some(tracker) = self.tracker.as_mut() else {
            return Ok(());
        };
        let Some(id) = tracker.current().map(|running| running.game_id) else {
            return Ok(());
        };
        match tracker.stop(env, id)? {
            StopResult::NotOurs => Err(ShellError::NotOurs),
            StopResult::Stopped | StopResult::AlreadyGone => Ok(()),
        }
    }

    /// Stops every stand-in, then deletes every game folder except those of stand-ins that
    /// could not be stopped (a running copy keeps its file locked). Returns the folders removed.
    pub fn delete_all_fakes(&mut self, env: &TrackerEnv<'_>) -> Result<u32, ShellError> {
        if self.tracker.is_none() {
            return Err(ShellError::NoTracker);
        }
        // Paused first, so the run's next tick does not read its stopped stand-in as a death.
        // Its result adds nothing: a stand-in the pause could not stop fails `stop_all` too and
        // is kept below, and a failed run save raises its own notice.
        if self.run_is_playing() {
            let _ = self.pause_run(env);
        }
        let Some(tracker) = self.tracker.as_mut() else {
            return Err(ShellError::NoTracker);
        };
        let cleanup = tracker.stop_all(env);
        let mut keep: Vec<u64> = tracker
            .leftovers()
            .iter()
            .chain(tracker.current())
            .chain(cleanup.kept.iter())
            .map(|running| running.game_id)
            .collect();
        keep.sort_unstable();
        keep.dedup();

        if cleanup.save_error.is_some() {
            self.raise_notice(NoticeKind::SaveFailed, SESSION_NOT_SAVED.to_string());
        } else {
            self.clear_notice(NoticeKind::SaveFailed, SESSION_NOT_SAVED);
        }
        self.clear_notices(NoticeKind::StandInsKept);
        if !keep.is_empty() {
            self.raise_notice(NoticeKind::StandInsKept, stand_ins_kept_copy(keep.len()));
        }

        // Its own error, because a folder that would not go is most often a copy still in use,
        // which waiting fixes, and the data folder is fine.
        let deleted =
            delete_games(&self.games_root, &keep).map_err(ShellError::DeleteIncomplete)?;
        Ok(deleted.removed)
    }

    /// Before exit (REQ-SHELL-12): pauses and saves a run that is playing, so the next start
    /// offers to resume it, then stops the stand-in still running.
    pub fn quit(&mut self, env: &TrackerEnv<'_>) -> QuitReport {
        self.quitting = true;
        let mut report = QuitReport::default();
        if self.run_is_playing()
            && let Err(error) = self.pause_run(env)
        {
            report.errors.push(error);
        }
        if let Some(tracker) = self.tracker.as_mut()
            && let Some(id) = tracker.current().map(|running| running.game_id)
        {
            match tracker.stop(env, id) {
                Ok(StopResult::NotOurs) => report.errors.push(ShellError::NotOurs),
                Ok(StopResult::Stopped | StopResult::AlreadyGone) => {}
                Err(error) => report.errors.push(error.into()),
            }
        }
        report
    }
}
