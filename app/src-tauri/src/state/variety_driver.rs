// SPDX-License-Identifier: GPL-3.0-or-later
// Mirra by T7SEN (https://github.com/T7SEN). Attribution term: see NOTICE.

//! The Variety run as the shell carries it out: the
//! core's pure functions decide, and this file starts and stops stand-ins, records finished
//! games and saves the run, in the order the actions come.

use std::collections::HashSet;

use mirra_core::store::{clear_run, record_finished, save_run};
use mirra_core::variety::{self, current_game};
use mirra_core::{Action, Fs, Phase, RunConfig, StopResult, TrackerEnv, TrackerError};

use super::views::{RUN_NOT_CLEARED, RUN_NOT_SAVED, RUN_START_FAILED};
use super::{Core, IconFetch, NoticeKind, ShellError};

/// What one tick did.
#[derive(Debug, Default)]
pub struct TickReport {
    /// The run moved, so the state is worth emitting.
    pub changed: bool,
    /// Pass to `spawn_icon_fetch`.
    pub icon_fetches: Vec<IconFetch>,
    /// For the log. A failed start already paused the run; a failed check skipped the tick.
    pub errors: Vec<ShellError>,
}

impl TickReport {
    /// The first error, for a command that shows one; the icons still go to the caller.
    pub fn into_result(self) -> Result<Vec<IconFetch>, ShellError> {
        match self.errors.into_iter().next() {
            Some(error) => Err(error),
            None => Ok(self.icon_fetches),
        }
    }
}

impl Core {
    pub(crate) fn save_run_or_notice(&mut self, fs: &dyn Fs) {
        let Some(run) = self.run.as_ref() else {
            return;
        };
        match save_run(fs, run) {
            Ok(()) => self.clear_notice(NoticeKind::SaveFailed, RUN_NOT_SAVED),
            Err(_) => self.raise_notice(NoticeKind::SaveFailed, RUN_NOT_SAVED.to_string()),
        }
    }

    fn stop_game(&mut self, env: &TrackerEnv<'_>, id: u64) -> Result<(), ShellError> {
        let Some(tracker) = self.tracker.as_mut() else {
            return Ok(());
        };
        match tracker.stop(env, id)? {
            StopResult::NotOurs => Err(ShellError::NotOurs),
            StopResult::Stopped | StopResult::AlreadyGone => Ok(()),
        }
    }

    /// Carries out `actions` in order. A `Start` that fails in any way (no catalog, no safe
    /// path, the install, the tracker) pauses the run through `start_failed`, whose `Save`
    /// replaces the actions left, and a stand-in the failed save left running is stopped, so a
    /// paused run leaves none behind. A failed stop is reported and the list goes on.
    fn carry_out(&mut self, env: &TrackerEnv<'_>, actions: Vec<Action>, report: &mut TickReport) {
        for action in actions {
            match action {
                Action::Start(id) => {
                    let Some(max_minutes) = self
                        .run
                        .as_ref()
                        .map(|run| run.config.stand_in_max_minutes())
                    else {
                        return;
                    };
                    match self.start_game(env, id, max_minutes) {
                        Ok((_, fetch)) => {
                            self.clear_notice(NoticeKind::VarietyFailed, RUN_START_FAILED);
                            report.icon_fetches.extend(fetch);
                        }
                        Err(error) => {
                            self.start_failed(env, id, error, report);
                            return;
                        }
                    }
                }
                Action::Stop(id) => {
                    if let Err(error) = self.stop_game(env, id) {
                        report.errors.push(error);
                    }
                }
                Action::Finished(id) => {
                    let Some(minutes) = self.run.as_ref().map(|run| run.config.minutes) else {
                        continue;
                    };
                    record_finished(&mut self.settings, id, minutes);
                    self.save_settings_or_notice(env.fs);
                }
                Action::Save => self.save_run_or_notice(env.fs),
            }
        }
    }

    fn start_failed(
        &mut self,
        env: &TrackerEnv<'_>,
        id: u64,
        error: ShellError,
        report: &mut TickReport,
    ) {
        let still_running = matches!(
            error,
            ShellError::Tracker(TrackerError::SessionNotSaved {
                still_running: true,
                ..
            })
        );
        report.errors.push(error);
        // A tick has no window to answer, so the paused run says why on screen; the cause
        // goes to the log.
        self.raise_notice(NoticeKind::VarietyFailed, RUN_START_FAILED.to_string());
        let follow = self.run.as_mut().map(variety::start_failed);
        for action in follow.into_iter().flatten() {
            if action == Action::Save {
                self.save_run_or_notice(env.fs);
            }
        }
        if still_running && let Err(error) = self.stop_game(env, id) {
            report.errors.push(error);
        }
    }

    /// Pauses the run and carries out its stop, for Pause, Stop, delete and quit.
    pub(crate) fn pause_run(&mut self, env: &TrackerEnv<'_>) -> Result<(), ShellError> {
        let Some(run) = self.run.as_mut() else {
            return Ok(());
        };
        let actions = variety::pause(run);
        let mut report = TickReport::default();
        self.carry_out(env, actions, &mut report);
        report.into_result().map(|_| ())
    }

    /// One step of the driver, with the monotonic time since the last step. Does nothing while
    /// the run waits on the resume offer, while the catalog loads (nothing can start yet, and a
    /// failed start would pause the run for no fault of its own), and when the stand-in could
    /// not be checked: no time counts then and no restart is spent.
    pub fn tick(&mut self, env: &TrackerEnv<'_>, elapsed_ms: u64) -> TickReport {
        let mut report = TickReport::default();
        if self.quitting {
            return report;
        }
        self.drop_closed_library_game(env, &mut report);
        if self.resume_offer || self.catalog.is_none() {
            return report;
        }
        let (Some(tracker), Some(run)) = (self.tracker.as_ref(), self.run.as_mut()) else {
            return report;
        };
        if !matches!(
            run.phase,
            Phase::Idle | Phase::Playing { .. } | Phase::Gap { .. }
        ) {
            return report;
        }
        let alive = match current_game(run) {
            Some(id) if run.live => match tracker.is_alive(env.api, id) {
                Ok(alive) => alive,
                Err(error) => {
                    report.errors.push(TrackerError::Proc(error).into());
                    return report;
                }
            },
            _ => false,
        };
        let before = run.clone();
        let actions = variety::tick(run, elapsed_ms, alive);
        report.changed = !actions.is_empty() || *run != before;
        self.carry_out(env, actions, &mut report);
        report
    }

    /// A Library stand-in exits by itself at its time limit, so each tick checks it and drops
    /// its record once it is gone; until then the UI and the tray would show it as playing. The
    /// run's own game is checked by the run's tick instead.
    fn drop_closed_library_game(&mut self, env: &TrackerEnv<'_>, report: &mut TickReport) {
        let Some(tracker) = self.tracker.as_mut() else {
            return;
        };
        let Some(id) = tracker.current().map(|running| running.game_id) else {
            return;
        };
        if self.run_owns(id) {
            return;
        }
        let Some(tracker) = self.tracker.as_mut() else {
            return;
        };
        match tracker.is_alive(env.api, id) {
            Ok(true) => {}
            Ok(false) => {
                match tracker.stop(env, id) {
                    Ok(_) => {}
                    Err(error) => report.errors.push(error.into()),
                }
                report.changed = true;
            }
            Err(error) => report.errors.push(TrackerError::Proc(error).into()),
        }
    }

    /// Plans a run over the catalog and starts its first game at once, so a start error shows
    /// now. A paused or finished run is replaced; a playing one must be paused or stopped first.
    pub fn variety_start(
        &mut self,
        env: &TrackerEnv<'_>,
        config: RunConfig,
    ) -> Result<Vec<IconFetch>, ShellError> {
        if self.quitting {
            return Err(ShellError::Quitting);
        }
        if self.tracker.is_none() {
            return Err(ShellError::NoTracker);
        }
        if self.run_unreadable {
            return Err(ShellError::RunUnreadable);
        }
        if self.run_is_playing() {
            return Err(ShellError::VarietyPlaying);
        }
        let loaded = self.catalog.as_ref().ok_or(ShellError::CatalogLoading)?;
        let played: HashSet<u64> = self.settings.played.iter().copied().collect();
        let run = variety::plan(
            &loaded.catalog.games,
            &played,
            config,
            &mut fastrand::Rng::new(),
        )?;
        self.settings.variety = config;
        self.save_settings_or_notice(env.fs);
        self.run = Some(run);
        self.resume_offer = false;
        self.save_run_or_notice(env.fs);
        self.tick(env, 0).into_result()
    }

    /// Pauses a playing run; anything else is left as it is.
    pub fn variety_pause(&mut self, env: &TrackerEnv<'_>) -> Result<(), ShellError> {
        self.pause_run(env)
    }

    /// Resumes a paused run, or answers the resume offer. A run offered after a crash is still
    /// playing on disk; with `live` unset, its first tick starts the game without spending the
    /// restart.
    pub fn variety_resume(&mut self, env: &TrackerEnv<'_>) -> Result<Vec<IconFetch>, ShellError> {
        if self.quitting {
            return Err(ShellError::Quitting);
        }
        if self.tracker.is_none() {
            return Err(ShellError::NoTracker);
        }
        if self.catalog.is_none() {
            return Err(ShellError::CatalogLoading);
        }
        self.resume_offer = false;
        if self.run.is_none() {
            return Ok(Vec::new());
        }
        // The run takes over: a Library game started while it was paused stops, or a resume
        // into a gap would leave it running beside the run.
        let library = self
            .tracker
            .as_ref()
            .and_then(|tracker| tracker.current())
            .map(|running| running.game_id);
        if let Some(id) = library
            && !self.run_owns(id)
        {
            self.stop_game(env, id)?;
        }
        let Some(run) = self.run.as_mut() else {
            return Ok(Vec::new());
        };
        if matches!(run.phase, Phase::Paused(_)) {
            let actions = variety::resume(run);
            let mut report = TickReport::default();
            self.carry_out(env, actions, &mut report);
            return report.into_result();
        }
        self.tick(env, 0).into_result()
    }

    /// Ends the run: its stand-in stops and variety.json is cleared.
    pub fn variety_stop(&mut self, env: &TrackerEnv<'_>) -> Result<(), ShellError> {
        self.resume_offer = false;
        let Some(run) = self.run.take() else {
            return Ok(());
        };
        let stopped = match current_game(&run) {
            Some(id) if run.live => self.stop_game(env, id),
            _ => Ok(()),
        };
        // The run is gone either way, so its notices go too.
        self.clear_notice(NoticeKind::SaveFailed, RUN_NOT_SAVED);
        self.clear_notice(NoticeKind::VarietyFailed, RUN_START_FAILED);
        match clear_run(env.fs) {
            Ok(()) => self.clear_notice(NoticeKind::SaveFailed, RUN_NOT_CLEARED),
            Err(_) => self.raise_notice(NoticeKind::SaveFailed, RUN_NOT_CLEARED.to_string()),
        }
        stopped
    }
}
