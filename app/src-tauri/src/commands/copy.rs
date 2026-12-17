// SPDX-License-Identifier: GPL-3.0-or-later
// Mirra by T7SEN (https://github.com/T7SEN). Attribution term: see NOTICE.

//! The one place core errors become user-facing copy (REQ-SHELL-11).

use mirra_core::{ConfigError, ProcError, StoreError, TrackerError, VarietyError};

use crate::install::InstallError;
use crate::paths::PathError;
use crate::state::{ShellError, UiError};

const CHECK_FOLDER: &str = "Check that the data folder isn't read-only, then try again.";

fn tracker_copy(error: &TrackerError) -> String {
    match error {
        TrackerError::UnsafePath => "This game can't be shown safely, so Mirra skips it.".into(),
        TrackerError::Proc(ProcError::Spawn(_)) => "Mirra couldn't start the fake game. Try \
            again, and if it keeps failing, check that your antivirus isn't blocking Mirra."
            .into(),
        TrackerError::Proc(ProcError::Query(_)) => "Mirra couldn't check whether the game is \
            still running, so it left it alone. Try again in a moment."
            .into(),
        TrackerError::Proc(ProcError::Terminate(_)) => "Mirra couldn't stop the game. Try \
            again in a moment; it also closes by itself later."
            .into(),
        TrackerError::PreviousNotStopped(_) => "Mirra couldn't stop the game that's running, \
            so it didn't start a new one. Try again in a moment."
            .into(),
        TrackerError::SessionUnreadable(_) | TrackerError::SessionSetAside(_) => {
            no_tracker_copy().into()
        }
        TrackerError::SessionNotSaved {
            still_running: true,
            ..
        } => format!(
            "Mirra couldn't save its record of running games, and the game is still running. \
             It closes by itself later. {CHECK_FOLDER}"
        ),
        TrackerError::SessionNotSaved {
            still_running: false,
            ..
        } => format!(
            "Mirra couldn't save its record of running games, so no game is running now. \
             {CHECK_FOLDER}"
        ),
    }
}

fn store_copy(error: &StoreError) -> String {
    match error {
        StoreError::Read(_) | StoreError::SetAside(_) => "Mirra couldn't read your settings. \
            Check that the data folder isn't read-only, then restart Mirra."
            .into(),
        StoreError::Write(_) => format!("Mirra couldn't save your settings. {CHECK_FOLDER}"),
        StoreError::Encode(_) => "Mirra couldn't save your settings. Try again, and restart \
            Mirra if it keeps failing."
            .into(),
    }
}

fn config_copy(error: &ConfigError) -> &'static str {
    match error {
        ConfigError::Count(_) => {
            "The number of games must be 1 to 500. Change it, then start again."
        }
        ConfigError::Minutes(_) => {
            "Minutes per game must be 1 to 600. Change it, then start again."
        }
        ConfigError::Gap(_) => "The gap must be 0 to 3600 seconds. Change it, then start again.",
    }
}

fn install_copy(error: &InstallError) -> String {
    match error {
        InstallError::Unsafe => "This game can't be shown safely, so Mirra skips it.".into(),
        InstallError::Link(_) => "A link or junction sits inside Mirra's games folder, so Mirra \
            left it alone. Remove it from the data folder, then try again."
            .into(),
        InstallError::WrongKind(_) => "A file in Mirra's games folder is in the way. Delete all \
            fake games in Settings, then try again."
            .into(),
        InstallError::Io { .. } => {
            format!("Mirra couldn't change its games folder. {CHECK_FOLDER}")
        }
    }
}

fn no_tracker_copy() -> &'static str {
    "Play and Variety are off because Mirra couldn't read its record of running games. Restart \
     Mirra."
}

/// The user-facing copy for every failure: what
/// happened, then what to do. No inner error text or path reaches the screen; the log keeps
/// those. Every match is exhaustive, so a new variant cannot compile without its copy.
pub fn ui_error(error: &ShellError) -> UiError {
    let message: String = match error {
        ShellError::Tracker(error) => tracker_copy(error),
        ShellError::Store(error) => store_copy(error),
        ShellError::Variety(VarietyError::Config(error)) | ShellError::Config(error) => {
            config_copy(error).into()
        }
        ShellError::Variety(VarietyError::NothingToPlay) => "Every game was played already, so \
            the run has nothing to show. Turn off skipping played games, then start again."
            .into(),
        ShellError::Install(error) => install_copy(error),
        ShellError::DeleteIncomplete(_) => "Mirra couldn't delete every fake game, because \
            some may still be in use. Wait a moment, then delete again."
            .into(),
        ShellError::NoTracker => no_tracker_copy().into(),
        ShellError::Quitting => "Mirra is closing, so it didn't start that.".into(),
        ShellError::VarietyPlaying => "A Variety run is playing. Pause or stop it first.".into(),
        ShellError::UnknownGame => {
            "Mirra couldn't find that game in the list. Search for it again.".into()
        }
        ShellError::RunUnreadable => "Variety is off because Mirra couldn't read its saved \
            run. Check that the data folder isn't read-only, then restart Mirra."
            .into(),
        ShellError::CatalogLoading => {
            "The game list is still loading. Try again in a moment.".into()
        }
        ShellError::UnsafeGame => "This game can't be shown safely, so Mirra skips it.".into(),
        ShellError::NotOurs => {
            "That process isn't one Mirra started, so Mirra left it alone.".into()
        }
        ShellError::SettingsUnreadable => "Mirra couldn't read your settings, so it won't save \
            changes. Check that the data folder isn't read-only, then restart Mirra."
            .into(),
        ShellError::LibraryLimit => {
            "The time limit must be at least 1 minute. Change it, then save again.".into()
        }
        ShellError::HotkeyInvalid(_) => "Mirra doesn't recognize that shortcut. Use a key with \
            Ctrl, Alt or Shift, such as Ctrl+Alt+M."
            .into(),
        ShellError::HotkeyNeedsModifier => "That shortcut needs Ctrl, Alt or the Windows key, so \
            it doesn't take the key from other apps. Try one such as Ctrl+Alt+M."
            .into(),
        ShellError::HotkeyTaken(_) => "Windows didn't accept that shortcut, which often means \
            another app uses it. Pick a different one, then save again."
            .into(),
        ShellError::Autostart(_) => "Mirra couldn't change whether it launches with Windows. \
            Try again in a moment."
            .into(),
        ShellError::OpenFolder(_) => {
            "Mirra couldn't open the data folder. Try again in a moment.".into()
        }
        ShellError::Thread(_) | ShellError::PluginMissing(_) => {
            "Mirra couldn't do that right now. Restart Mirra, then try again.".into()
        }
    };
    UiError { message }
}

/// The error box text when Mirra cannot set up its data folder at start, before it has a tray
/// or a window. The path is the user's own, shown only on their screen.
pub fn startup_error_copy(error: &PathError) -> String {
    match error {
        PathError::NoLocalAppData => "Windows didn't give Mirra a local app data folder, so it \
            can't start. Sign out of Windows and back in, then start Mirra again."
            .into(),
        PathError::Create { path, .. } => format!(
            "Mirra couldn't create its data folder, so it can't start. Check that {} isn't \
             read-only and the drive has free space, then start Mirra again.",
            path.display()
        ),
        PathError::Link(path) => format!(
            "Mirra found a link or junction at {}, inside its data folder, and doesn't write \
             through those. Remove it, then start Mirra again.",
            path.display()
        ),
        PathError::NotAFolder(path) => format!(
            "Mirra found a file at {}, where its data folder needs a folder. Move the file \
             away, then start Mirra again.",
            path.display()
        ),
    }
}
