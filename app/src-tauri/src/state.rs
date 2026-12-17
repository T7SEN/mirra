// SPDX-License-Identifier: GPL-3.0-or-later
// Mirra by T7SEN (https://github.com/T7SEN). Attribution term: see NOTICE.

//! The shell's state and the shapes the UI receives. IPC field names are snake_case, as in
//! Rust and the stored files, and every Discord id travels as a string, because a u64 does
//! not fit a JavaScript number. The logic sits in the files under `state\`, one per area, and
//! every `Core` method takes the tracker environment, so tests run it with a fake process API.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::SystemTime;

use mirra_core::{
    Catalog, Clock, DiskFs, Run, RunConfig, SearchIndex, Settings, ThemeChoice, Tracker,
    TrackerEnv, TrackerError,
};
use serde::{Deserialize, Serialize};

use crate::win_process::WinProcessApi;

mod background;
mod error;
mod library;
mod open;
mod os;
mod settings;
#[cfg(test)]
mod tests;
mod variety_driver;
mod views;

pub use background::{Load, spawn_catalog_load, spawn_icon_fetch};
pub use error::ShellError;
pub use library::IconFetch;
pub use os::{OsSettings, apply_os_settings, change_os_settings, hotkey_working};
pub use settings::parse_hotkey;
pub(crate) use views::HOTKEY_NOT_WORKING;

/// The clock the tracker stamps start times with.
#[derive(Clone, Copy, Debug, Default)]
pub struct SystemClock;

impl Clock for SystemClock {
    fn now(&self) -> SystemTime {
        SystemTime::now()
    }
}

/// What every command returns on failure. `message` is user-facing copy, built in one place
/// in commands.rs (REQ-SHELL-11).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct UiError {
    pub message: String,
}

/// One game in a list: search results, Pinned, Recent and the Variety queue.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct GameView {
    pub id: String,
    pub name: String,
    /// Discord's CDN URL for the icon, or none.
    pub icon_url: Option<String>,
    pub pinned: bool,
    /// A Variety run finished it before.
    pub played: bool,
}

/// The game a stand-in shows now.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct RunningView {
    pub game: GameView,
    /// Unix time in milliseconds when the stand-in started.
    pub started_at_ms: u64,
    pub elapsed_secs: u64,
    /// True when a Variety run started it.
    pub from_variety: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SourceView {
    Cache,
    Discord,
    Bundled,
}

/// The kind of a notice, so the UI can pick where to show it; the text is in `message`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum NoticeKind {
    Offline,
    DiscordError,
    ListChanged,
    /// session.json could not be read or set aside; Play and Variety are off.
    SessionProblem,
    /// settings.json could not be read; defaults are in use and saving is off.
    SettingsProblem,
    /// variety.json could not be read; Variety is off and the file is kept.
    RunProblem,
    /// A saved Variety run is waiting for Resume or Stop.
    VarietyResume,
    /// The last Variety run ended because a stand-in stopped by itself twice.
    VarietyFailed,
    /// Delete all fake games left the folders of stand-ins it could not stop.
    StandInsKept,
    /// A file Mirra keeps (settings, the run, the session) could not be saved.
    SaveFailed,
    /// A tray action failed; the tray has no place to say so, so the window shows it.
    TrayFailed,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct NoticeView {
    pub kind: NoticeKind,
    pub message: String,
}

/// `Phase` with ids as strings and the failed game's name.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum PhaseView {
    Idle,
    Playing { index: usize, played_ms: u64 },
    Gap { index: usize, left_ms: u64 },
    Paused { inner: Box<PhaseView> },
    Done,
    Failed { game_id: String, name: String },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct VarietyView {
    pub config: RunConfig,
    pub queue: Vec<GameView>,
    /// Ids of the games in `queue` that played their full minutes.
    pub finished: Vec<String>,
    pub phase: PhaseView,
    /// Loaded after a restart and not yet resumed or stopped.
    pub resume_offer: bool,
}

/// Settings as the UI reads them: the id lists become games, `played` becomes a count.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct SettingsView {
    pub theme: ThemeChoice,
    pub launch_at_login: bool,
    pub hotkey: Option<String>,
    pub library_max_minutes: u32,
    pub variety: RunConfig,
    pub pinned: Vec<GameView>,
    pub recent: Vec<GameView>,
    pub baseline_games: u32,
    pub baseline_minutes: u64,
    pub tracked_minutes: u64,
    pub played_count: usize,
    pub onboarded: bool,
}

/// What `set_settings` takes: the fields the user edits. Pins go through `set_pinned`; the
/// recent, played and tracked figures belong to the shell, so the UI cannot overwrite them.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct SettingsInput {
    pub theme: ThemeChoice,
    pub launch_at_login: bool,
    pub hotkey: Option<String>,
    pub library_max_minutes: u32,
    pub variety: RunConfig,
    pub baseline_games: u32,
    pub baseline_minutes: u64,
    pub onboarded: bool,
}

/// The whole state, sent by `get_state` and with every `state-changed` event.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct AppState {
    /// True until the first catalog load finishes.
    pub catalog_loading: bool,
    pub catalog_count: usize,
    pub source: Option<SourceView>,
    pub notices: Vec<NoticeView>,
    /// False while no tracker exists (session.json unreadable), so Play and Variety are off.
    pub can_start: bool,
    pub running: Option<RunningView>,
    pub variety: Option<VarietyView>,
    pub settings: SettingsView,
}

/// The loaded catalog with its search index and an id lookup.
pub struct LoadedCatalog {
    pub catalog: Catalog,
    pub index: SearchIndex,
    pub by_id: HashMap<u64, usize>,
}

/// Everything behind the one lock. Locked briefly, never across a network call or a sleep.
pub struct Core {
    /// The one `DiskFs` over the data root; clones share its write lock.
    pub fs: DiskFs,
    pub root: PathBuf,
    pub games_root: PathBuf,
    /// `None` when session.json could not be read or set aside; `tracker_problem` says why.
    pub tracker: Option<Tracker>,
    pub tracker_problem: Option<TrackerError>,
    pub catalog: Option<LoadedCatalog>,
    pub catalog_loading: bool,
    /// A catalog load thread is running, so a refresh does not start a second one.
    pub catalog_fetching: bool,
    pub settings: Settings,
    /// True when settings.json could not be read, so saving stays off and the file is kept.
    pub settings_unreadable: bool,
    pub run: Option<Run>,
    /// True when variety.json could not be read, so Variety stays off and the file is never
    /// written over.
    pub run_unreadable: bool,
    /// A run loaded from variety.json at start, waiting for Resume or Stop.
    pub resume_offer: bool,
    /// Notices raised by an action (a partial delete, a failed save), shown until the next
    /// action of the same kind succeeds.
    pub notices: Vec<NoticeView>,
    /// Counts the snapshots taken, so `publish` can drop one that a newer one overtook.
    pub state_seq: u64,
    /// Set by `quit`. An action that was waiting for the lock when the shutdown took it must
    /// not start a game after it, or that stand-in would outlive Mirra.
    pub quitting: bool,
}

/// The state as it was at one moment under the lock, numbered in the order the lock was taken.
pub struct Snapshot {
    pub seq: u64,
    pub state: AppState,
}

/// The managed state: the lock plus the stateless process API and clock.
pub struct Shared {
    pub core: Mutex<Core>,
    pub api: WinProcessApi,
    pub clock: SystemClock,
}

impl Shared {
    pub fn new(core: Core) -> Shared {
        Shared {
            core: Mutex::new(core),
            api: WinProcessApi,
            clock: SystemClock,
        }
    }

    /// The process aborts on a panic, so a poisoned lock cannot outlive one; taking it anyway
    /// keeps this a plain call with no error path.
    pub fn lock(&self) -> MutexGuard<'_, Core> {
        self.core.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Locks the core and runs `f` with the tracker environment. The environment's `fs` is a
    /// clone of `core.fs`, which shares its write lock, because `core` is borrowed mutably.
    /// Never call a plugin that dispatches to the main thread (the hotkey) inside `f`: a
    /// background thread holding this lock would wait on a main thread waiting for the lock.
    pub fn with_core<T>(&self, f: impl FnOnce(&mut Core, &TrackerEnv<'_>) -> T) -> T {
        let mut core = self.lock();
        let fs = core.fs.clone();
        let env = TrackerEnv {
            api: &self.api,
            fs: &fs,
            clock: &self.clock,
        };
        f(&mut core, &env)
    }
}
