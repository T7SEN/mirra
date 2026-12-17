// SPDX-License-Identifier: GPL-3.0-or-later
// Mirra by T7SEN (https://github.com/T7SEN). Attribution term: see NOTICE.

#![forbid(unsafe_code)]
//! Platform-neutral logic for Mirra. Everything here reaches the outside world only through
//! traits, so every rule can be tested on any OS.

pub mod badges;
pub mod catalog;
pub mod exe_safety;
pub mod gamelist;
pub mod model;
pub mod process;
pub mod search;
pub mod store;
pub mod traits;
pub mod variety;

pub use catalog::{Catalog, Notice, Source, load_catalog, refresh_catalog};
pub use exe_safety::{is_safe_relative, pick_launch_executable};
pub use gamelist::{ListError, parse_detectable};
pub use model::{Executable, Game, LaunchTarget};
pub use process::{
    Cleanup, Opened, ProcError, ProcHandle, ProcId, ProcessApi, Running, StartRequest, Started,
    StopResult, Tracker, TrackerEnv, TrackerError, cleanup_leftovers,
};
pub use search::SearchIndex;
pub use store::{DiskFs, Settings, StoreError, ThemeChoice, load_settings, save_settings};
pub use traits::{Clock, FetchError, Fetcher, Fs, FsError};
pub use variety::{Action, ConfigError, Phase, Run, RunConfig, VarietyError, plan, tick};
