// SPDX-License-Identifier: GPL-3.0-or-later
// Mirra by T7SEN (https://github.com/T7SEN). Attribution term: see NOTICE.

//! Files under the data root: the disk implementation of `Fs`, the settings and the saved
//! Variety run. A file that does not parse is renamed aside, never deleted.

mod disk;

use std::collections::HashSet;
use std::path::Path;

use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;

use crate::process::LIBRARY_DEFAULT_MAX_MINUTES;
use crate::traits::{Fs, FsError};
use crate::variety::{Run, RunConfig};

pub use disk::DiskFs;

/// Where the settings live, relative to the data root.
pub const SETTINGS_PATH: &str = "settings.json";
/// Where a settings file that does not parse is kept for a look later.
pub const SETTINGS_BAD_PATH: &str = "settings.bad.json";
/// Where the Variety run in progress is saved, relative to the data root.
pub const VARIETY_PATH: &str = "variety.json";
/// Where a run file that does not parse, holds a config out of range, or has a shape
/// `Run::phase_is_consistent` refuses, is kept.
pub const VARIETY_BAD_PATH: &str = "variety.bad.json";
/// How many recent games `push_recent` keeps.
pub const RECENT_LIMIT: usize = 5;

/// The theme the user picked, by name; `System` until they pick one.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ThemeChoice {
    /// Follows Windows: Daylight in light mode, Mirage in dark mode.
    #[default]
    System,
    /// The default dark theme, with a violet accent.
    Mirage,
    /// The light theme.
    Daylight,
    /// True black, for OLED screens.
    Oled,
    /// Dark, with a rose accent.
    Dusk,
    /// Dark, with a teal accent.
    Aurora,
}

/// A missing field takes its default, so an older or newer file still loads. Two fields that
/// only steer behavior also take their default when their value does not fit: a theme value
/// that names no known theme, and a Library limit of 0. Repeats in the id lists are dropped and
/// `recent` is cut to five. Any other value that does not fit sets the whole file aside, so a
/// damaged list of played or recent games is kept in `settings.bad.json`, never dropped.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// The theme the window draws with.
    #[serde(deserialize_with = "theme_or_system")]
    pub theme: ThemeChoice,
    /// Start Mirra with Windows; off until the user turns it on.
    pub launch_at_login: bool,
    /// The global shortcut, if the user set one; none by default.
    pub hotkey: Option<String>,
    /// The `--max-minutes` a Library stand-in gets, so one left running still ends.
    #[serde(deserialize_with = "library_limit")]
    pub library_max_minutes: u32,
    /// The Variety settings the next run starts from.
    pub variety: RunConfig,
    /// Ids of games the user pinned.
    pub pinned: Vec<u64>,
    /// Newest first, at most `RECENT_LIMIT`.
    pub recent: Vec<u64>,
    /// The game count the user read from Discord, which badge progress counts on from.
    pub baseline_games: u32,
    /// The minutes the user read from Discord, which badge progress counts on from.
    pub baseline_minutes: u64,
    /// Minutes of finished Variety games, added to the baseline.
    pub tracked_minutes: u64,
    /// Distinct ids of games a Variety run finished.
    pub played: Vec<u64>,
    /// The first-run steps were finished, so they are not shown again.
    pub onboarded: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: ThemeChoice::System,
            launch_at_login: false,
            hotkey: None,
            library_max_minutes: LIBRARY_DEFAULT_MAX_MINUTES,
            variety: RunConfig::default(),
            pinned: Vec::new(),
            recent: Vec::new(),
            baseline_games: 0,
            baseline_minutes: 0,
            tracked_minutes: 0,
            played: Vec::new(),
            onboarded: false,
        }
    }
}

/// Only a name is passed on, because serde would also take `{"dusk": null}` as a theme. A name
/// this version does not know, such as one from a newer version, reads as `System`.
fn theme_or_system<'de, D: Deserializer<'de>>(deserializer: D) -> Result<ThemeChoice, D::Error> {
    Ok(match Value::deserialize(deserializer)? {
        Value::String(name) => serde_json::from_value(Value::String(name)).unwrap_or_default(),
        _ => ThemeChoice::System,
    })
}

/// The stand-in reads a limit of 0 as one minute, so every Library game would close within a
/// minute; 0 reads as the default instead.
fn library_limit<'de, D: Deserializer<'de>>(deserializer: D) -> Result<u32, D::Error> {
    let minutes = u32::deserialize(deserializer)?;
    Ok(if minutes == 0 {
        LIBRARY_DEFAULT_MAX_MINUTES
    } else {
        minutes
    })
}

/// Why a settings or run file could not be loaded or saved.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum StoreError {
    /// A read failed for a reason other than a missing file. Nothing was replaced.
    #[error("could not read the file: {0}")]
    Read(FsError),
    /// The write failed, and the file saved before it is still in place.
    #[error("could not write the file: {0}")]
    Write(FsError),
    /// A file that does not parse could not be renamed aside, so it was left in place.
    #[error("could not move the damaged file aside: {0}")]
    SetAside(FsError),
    /// The data could not be turned into JSON, so nothing was written.
    #[error("could not encode the data: {0}")]
    Encode(String),
}

/// Missing: defaults. Not a JSON object, or a value that does not fit its field (other than the
/// theme and the Library limit): renamed to `settings.bad.json` (replacing an older one), then
/// defaults. Any other read error is returned, so a later save never overwrites a
/// file Mirra could not read.
pub fn load_settings(fs: &dyn Fs) -> Result<Settings, StoreError> {
    Ok(load_json(fs, SETTINGS_PATH, SETTINGS_BAD_PATH, parse_settings)?.unwrap_or_default())
}

/// Saves the settings atomically, so a crash leaves the old file or the new one.
pub fn save_settings(fs: &dyn Fs, settings: &Settings) -> Result<(), StoreError> {
    save_json(fs, SETTINGS_PATH, settings)
}

/// Moves `game_id` to the front of `recent`, without repeats, keeping the five newest.
pub fn push_recent(settings: &mut Settings, game_id: u64) {
    settings.recent.retain(|&id| id != game_id);
    settings.recent.insert(0, game_id);
    settings.recent.truncate(RECENT_LIMIT);
}

/// Adds a finished Variety game to `played` (once) and its minutes to `tracked_minutes`.
pub fn record_finished(settings: &mut Settings, game_id: u64, minutes: u32) {
    if !settings.played.contains(&game_id) {
        settings.played.push(game_id);
    }
    settings.tracked_minutes = settings.tracked_minutes.saturating_add(u64::from(minutes));
}

/// The saved run. Missing, or cleared by `clear_run`: `None`. Does not parse, holds a config
/// `RunConfig::validate` refuses, or a phase `Run::phase_is_consistent` refuses: renamed to
/// `variety.bad.json`, then `None`. Any other read error is returned.
pub fn load_run(fs: &dyn Fs) -> Result<Option<Run>, StoreError> {
    let saved = load_json(fs, VARIETY_PATH, VARIETY_BAD_PATH, parse_run)?;
    Ok(saved.flatten())
}

/// Saves the run atomically, so a crash during a save never loses the run.
pub fn save_run(fs: &dyn Fs, run: &Run) -> Result<(), StoreError> {
    save_json(fs, VARIETY_PATH, run)
}

/// Ends the saved run by writing `null`, because `Fs` has no delete; `load_run` reads it as
/// `None`.
pub fn clear_run(fs: &dyn Fs) -> Result<(), StoreError> {
    fs.write_atomic(Path::new(VARIETY_PATH), b"null")
        .map_err(StoreError::Write)
}

/// Only an object is read as settings, because serde would fill the fields of an array by
/// position. Repeats in the id lists are dropped and `recent` is cut to `RECENT_LIMIT`, as the
/// functions that fill them would have done, so a hand-edited list never shows a game twice.
fn parse_settings(bytes: &[u8]) -> Option<Settings> {
    let fields: serde_json::Map<String, Value> = serde_json::from_slice(bytes).ok()?;
    let mut settings: Settings = serde_json::from_value(Value::Object(fields)).ok()?;
    for ids in [
        &mut settings.pinned,
        &mut settings.recent,
        &mut settings.played,
    ] {
        let mut seen = HashSet::new();
        ids.retain(|&id| seen.insert(id));
    }
    settings.recent.truncate(RECENT_LIMIT);
    Some(settings)
}

/// A hand-edited or damaged file can hold a config `plan` would refuse, such as 0 minutes, or a
/// shape no run function makes, such as a current game that already finished, and the run must
/// not resume on either.
fn parse_run(bytes: &[u8]) -> Option<Option<Run>> {
    match serde_json::from_slice::<Option<Run>>(bytes).ok()? {
        Some(run) if run.config.validate().is_err() || !run.phase_is_consistent() => None,
        saved => Some(saved),
    }
}

/// `None` when the file is missing or was set aside because `parse` refused it. The damaged
/// copy is kept, so whatever was in it can still be looked at.
fn load_json<T>(
    fs: &dyn Fs,
    path: &str,
    bad_path: &str,
    parse: fn(&[u8]) -> Option<T>,
) -> Result<Option<T>, StoreError> {
    match fs.read(Path::new(path)) {
        Ok(bytes) => match parse(&bytes) {
            Some(value) => Ok(Some(value)),
            None => {
                fs.rename(Path::new(path), Path::new(bad_path))
                    .map_err(StoreError::SetAside)?;
                Ok(None)
            }
        },
        Err(FsError::NotFound) => Ok(None),
        Err(error) => Err(StoreError::Read(error)),
    }
}

fn save_json<T: Serialize>(fs: &dyn Fs, path: &str, value: &T) -> Result<(), StoreError> {
    let bytes =
        serde_json::to_vec_pretty(value).map_err(|error| StoreError::Encode(error.to_string()))?;
    fs.write_atomic(Path::new(path), &bytes)
        .map_err(StoreError::Write)
}
