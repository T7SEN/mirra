// SPDX-License-Identifier: GPL-3.0-or-later
// Mirra by T7SEN (https://github.com/T7SEN). Attribution term: see NOTICE.

//! The Variety run as pure functions over `Run`, so every rule is testable without a clock or a
//! process. The shell owns the timer and carries out the actions `tick` returns.

use std::collections::HashSet;
use std::ops::RangeInclusive;

use serde::{Deserialize, Serialize};

use crate::model::Game;

mod tick;

pub use tick::{pause, resume, start_failed, tick};

/// How many games one run may hold.
pub const COUNT_RANGE: RangeInclusive<u32> = 1..=500;
/// Minutes each game plays; 0 is refused because it would finish a game on its first tick.
pub const MINUTES_RANGE: RangeInclusive<u32> = 1..=600;
/// Seconds between games; 0 starts the next game on the tick that finishes one.
pub const GAP_RANGE: RangeInclusive<u32> = 0..=3600;
/// The most one tick may count, so sleep, hibernation or a clock change never counts as play.
pub const MAX_TICK_MS: u64 = 5_000;
const MINUTE_MS: u64 = 60_000;

/// What the user set for a run; a missing field reads as its default so older files still load.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct RunConfig {
    /// The most games the run plays, within `COUNT_RANGE`.
    pub count: u32,
    /// Minutes of counted play per game, within `MINUTES_RANGE`.
    pub minutes: u32,
    /// Seconds of wait between games, within `GAP_RANGE`.
    pub gap_secs: u32,
    /// Leaves out games already in `played`, so a run adds games not played before.
    pub skip_played: bool,
}

impl Default for RunConfig {
    fn default() -> Self {
        Self {
            count: 100,
            minutes: 1,
            gap_secs: 5,
            skip_played: true,
        }
    }
}

impl RunConfig {
    /// Out-of-range values are refused, not clamped, so the UI can say which one is wrong.
    pub fn validate(&self) -> Result<(), ConfigError> {
        if !COUNT_RANGE.contains(&self.count) {
            return Err(ConfigError::Count(self.count));
        }
        if !MINUTES_RANGE.contains(&self.minutes) {
            return Err(ConfigError::Minutes(self.minutes));
        }
        if !GAP_RANGE.contains(&self.gap_secs) {
            return Err(ConfigError::Gap(self.gap_secs));
        }
        Ok(())
    }

    /// The `--max-minutes` a Variety stand-in gets: one minute past its play time, so the run
    /// stops it on time while a stand-in left behind by a crash still closes itself soon after.
    /// Saturates, so a hand-edited file can never wrap the limit to 0.
    pub fn stand_in_max_minutes(&self) -> u32 {
        self.minutes.saturating_add(1)
    }

    fn play_ms(&self) -> u64 {
        u64::from(self.minutes).saturating_mul(MINUTE_MS)
    }

    fn gap_ms(&self) -> u64 {
        u64::from(self.gap_secs).saturating_mul(1_000)
    }
}

/// The first setting outside its range, with the value given, so the UI can name it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum ConfigError {
    /// `count` is outside `COUNT_RANGE`.
    #[error("count {0} is outside 1 to 500")]
    Count(u32),
    /// `minutes` is outside `MINUTES_RANGE`.
    #[error("minutes {0} is outside 1 to 600")]
    Minutes(u32),
    /// `gap_secs` is outside `GAP_RANGE`.
    #[error("gap {0} s is outside 0 to 3600")]
    Gap(u32),
}

/// Why `plan` made no run.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum VarietyError {
    /// A setting is out of range; checked first, so the user fixes it before anything else.
    #[error(transparent)]
    Config(#[from] ConfigError),
    /// Every game was filtered out (all played, or no games given).
    #[error("no game is left to play")]
    NothingToPlay,
}

/// Where a run stands. Saved with the run, so a restart or reboot picks up the same step.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Phase {
    /// Planned, not started. The first tick starts `queue[0]`.
    Idle,
    /// `queue[index]` runs; `played_ms` is the time counted for it so far.
    Playing {
        /// Position of the current game in `queue`.
        index: usize,
        /// Counted play, kept across pauses and restarts so no time is lost or counted twice.
        played_ms: u64,
    },
    /// Waiting before `queue[index]`, the next game to start.
    Gap {
        /// Position of the next game in `queue`.
        index: usize,
        /// Wait still owed; kept across pauses so a pause never shortens the gap.
        left_ms: u64,
    },
    /// Paused from `Playing` or `Gap`. Its stand-in was stopped, or never started.
    Paused(Box<Phase>),
    /// Every game in the queue played its minutes.
    Done,
    /// The game's stand-in died twice; the shell writes the message from the game's name.
    Failed {
        /// The game whose stand-in died, so the shell can name it.
        game_id: u64,
    },
}

/// One Variety run, as saved to `variety.json`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Run {
    /// The settings the run was planned with.
    pub config: RunConfig,
    /// Game ids in play order, fixed at plan time so a resumed run keeps its order.
    pub queue: Vec<u64>,
    /// Games that played their full minutes, for the punch card.
    pub finished: Vec<u64>,
    /// Where the run stands.
    pub phase: Phase,
    /// Restarts spent on the current game: at most one, back to 0 when the next game starts.
    #[serde(default)]
    pub restarts: u8,
    /// True once this process started the current game's stand-in. Never saved, so a run loaded
    /// after a restart or reboot starts its game again on the next tick without spending the
    /// restart.
    #[serde(skip)]
    pub live: bool,
}

/// What the shell must do after a call; the core never touches a process or a file itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    /// Start this game's stand-in through the tracker. On an error the shell calls
    /// `start_failed`, so the error is never read as the stand-in dying.
    Start(u64),
    /// Stop this game's stand-in through the tracker.
    Stop(u64),
    /// The game played its full minutes: the shell adds it to `played` and its minutes to
    /// `tracked_minutes`.
    Finished(u64),
    /// Write the run to `variety.json`: on every phase change, and after every full minute of
    /// counted play so a crash loses at most a minute.
    Save,
}

/// Picks up to `cfg.count` distinct games in shuffled order, leaving out played ones when
/// `cfg.skip_played` is on. The run starts in `Idle`.
pub fn plan(
    games: &[Game],
    played: &HashSet<u64>,
    cfg: RunConfig,
    shuffle: &mut fastrand::Rng,
) -> Result<Run, VarietyError> {
    cfg.validate()?;
    let mut seen = HashSet::new();
    let mut queue: Vec<u64> = games
        .iter()
        .map(|game| game.id)
        .filter(|id| seen.insert(*id))
        .filter(|id| !(cfg.skip_played && played.contains(id)))
        .collect();
    if queue.is_empty() {
        return Err(VarietyError::NothingToPlay);
    }
    shuffle.shuffle(&mut queue);
    // A u32 count always fits usize on the 64-bit targets Mirra builds for; saturate otherwise.
    queue.truncate(usize::try_from(cfg.count).unwrap_or(usize::MAX));
    Ok(Run {
        config: cfg,
        queue,
        finished: Vec::new(),
        phase: Phase::Idle,
        restarts: 0,
        live: false,
    })
}

impl Run {
    /// True when a saved run is safe to resume: the finished games are the queue up to the
    /// current one, the queue holds no repeat, a game still playing has time left, a pause holds
    /// a playing game or a gap, and a gap never owes more than the configured wait. Every run the
    /// run functions produce passes. A hand-edited file that fails, such as one whose current game
    /// already finished, could start a finished game again or count its minutes twice.
    pub fn phase_is_consistent(&self) -> bool {
        let mut seen = HashSet::new();
        if !self.queue.iter().all(|&id| seen.insert(id)) {
            return false;
        }
        let done_before = |index: usize| self.queue.get(..index) == Some(self.finished.as_slice());
        let playing =
            |index: usize, played_ms: u64| done_before(index) && played_ms < self.config.play_ms();
        let gap =
            |index: usize, left_ms: u64| done_before(index) && left_ms <= self.config.gap_ms();
        match &self.phase {
            Phase::Idle => self.finished.is_empty(),
            Phase::Playing { index, played_ms } => playing(*index, *played_ms),
            Phase::Gap { index, left_ms } => gap(*index, *left_ms),
            Phase::Paused(inner) => match inner.as_ref() {
                Phase::Playing { index, played_ms } => playing(*index, *played_ms),
                Phase::Gap { index, left_ms } => gap(*index, *left_ms),
                Phase::Idle | Phase::Paused(_) | Phase::Done | Phase::Failed { .. } => false,
            },
            Phase::Done => self.finished == self.queue,
            Phase::Failed { game_id } => {
                let index = self.finished.len();
                done_before(index) && self.queue.get(index) == Some(game_id)
            }
        }
    }
}

/// The game the run is playing or paused on, if any.
pub fn current_game(run: &Run) -> Option<u64> {
    let index = match &run.phase {
        Phase::Playing { index, .. } => *index,
        Phase::Paused(inner) => match inner.as_ref() {
            Phase::Playing { index, .. } => *index,
            _ => return None,
        },
        _ => return None,
    };
    run.queue.get(index).copied()
}
