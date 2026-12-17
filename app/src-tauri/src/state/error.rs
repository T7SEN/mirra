// SPDX-License-Identifier: GPL-3.0-or-later
// Mirra by T7SEN (https://github.com/T7SEN). Attribution term: see NOTICE.

//! Every way a shell action fails. The text of each variant is for the log only; the user sees
//! the copy `commands::ui_error` writes for it.

use mirra_core::{ConfigError, StoreError, TrackerError, VarietyError};

use crate::install::InstallError;

#[derive(Debug, thiserror::Error)]
pub enum ShellError {
    #[error(transparent)]
    Tracker(#[from] TrackerError),
    #[error(transparent)]
    Store(#[from] StoreError),
    #[error(transparent)]
    Variety(#[from] VarietyError),
    #[error(transparent)]
    Config(#[from] ConfigError),
    #[error(transparent)]
    Install(#[from] InstallError),
    /// Deleting the fake games stopped part way, most often on a copy still in use.
    #[error("delete all fake games stopped part way: {0}")]
    DeleteIncomplete(InstallError),
    /// session.json could not be read or set aside at start, so no tracker exists.
    #[error("no tracker: the session file was not usable at start")]
    NoTracker,
    /// An action that starts a game, after the shutdown ran: Mirra is exiting.
    #[error("Mirra is exiting")]
    Quitting,
    /// Play, or a second run, while a Variety run is playing.
    #[error("a Variety run is playing")]
    VarietyPlaying,
    /// The id does not parse or names no game in the catalog. The id stays out of the text,
    /// because the log never holds which games were played.
    #[error("no such game in the catalog")]
    UnknownGame,
    /// variety.json could not be read at start; a new run would write over it.
    #[error("the saved Variety run could not be read")]
    RunUnreadable,
    #[error("the catalog is still loading")]
    CatalogLoading,
    /// The game has no executable that passes the path rules.
    #[error("the game has no safe launch executable")]
    UnsafeGame,
    /// The PID now belongs to another process, which was left alone.
    #[error("the process at the recorded PID is not one Mirra started")]
    NotOurs,
    /// settings.json could not be read at start, so saving stays off and the file is kept.
    #[error("settings.json was unreadable at start, so saving is off")]
    SettingsUnreadable,
    #[error("the Library time limit must be at least 1 minute")]
    LibraryLimit,
    #[error("the hotkey does not parse: {0}")]
    HotkeyInvalid(String),
    /// A shortcut without Ctrl, Alt or the Windows key would take that key from every app.
    #[error("the hotkey has no Ctrl, Alt or Windows key")]
    HotkeyNeedsModifier,
    #[error("the hotkey could not be registered: {0}")]
    HotkeyTaken(String),
    #[error("launch with Windows could not be changed: {0}")]
    Autostart(String),
    #[error("the data folder could not be opened: {0}")]
    OpenFolder(String),
    #[error("a background thread could not be started: {0}")]
    Thread(String),
    /// A plugin the shell drives was not registered in main.rs.
    #[error("the {0} plugin is not registered")]
    PluginMissing(&'static str),
}
