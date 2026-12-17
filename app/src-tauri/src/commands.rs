// SPDX-License-Identifier: GPL-3.0-or-later
// Mirra by T7SEN (https://github.com/T7SEN). Attribution term: see NOTICE.

//! The commands the UI calls and the one place core
//! errors become user-facing copy (REQ-SHELL-11). Each command locks the state, calls the core
//! and maps the error; the logic lives under state\. Commands without `async` run on the main
//! thread, so none of them touches the network: downloads go to a background thread.

use std::time::SystemTime;

use mirra_core::{ConfigError, ProcError, RunConfig, StoreError, TrackerError, VarietyError};
use tauri::{AppHandle, Emitter, State};

use crate::install::InstallError;
use crate::state::{
    AppState, Core, GameView, HOTKEY_NOT_WORKING, Load, NoticeKind, OsSettings, RunningView,
    SettingsInput, Shared, ShellError, UiError, change_os_settings, hotkey_working, parse_hotkey,
    spawn_catalog_load, spawn_icon_fetch,
};

#[cfg(test)]
pub(crate) mod tests;

/// The one event the UI listens to (REQ-SHELL-04).
pub const STATE_EVENT: &str = "state-changed";

/// Every command, in the order of the reference table. `ipc_command_list_matches_shell` checks
/// it against the handler list in main.rs and, from P5, against ipc.ts.
#[cfg(test)]
pub const COMMANDS: &[&str] = &[
    "get_state",
    "search",
    "play",
    "stop",
    "variety_start",
    "variety_pause",
    "variety_resume",
    "variety_stop",
    "set_settings",
    "set_pinned",
    "delete_all_fakes",
    "open_data_folder",
    "refresh_catalog",
];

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

/// Sends the full state to the window. A window that is not open has nothing to update, and
/// the next `get_state` brings it up to date.
pub fn emit_app_state(app: &AppHandle, state: AppState) {
    let _ = app.emit(STATE_EVENT, state);
}

/// Locks, runs `f`, takes the state while still locked, then emits it after the lock is gone.
/// The state goes out even on an error, because a failed action can still change it (a failed
/// Variety start pauses the run).
fn change<T>(
    app: &AppHandle,
    shared: &Shared,
    f: impl FnOnce(&mut Core, &mirra_core::TrackerEnv<'_>) -> Result<T, ShellError>,
) -> Result<T, UiError> {
    let (result, state) = shared.with_core(|core, env| {
        let result = f(core, env);
        (result, core.app_state(SystemTime::now()))
    });
    emit_app_state(app, state);
    result.map_err(|error| ui_error(&error))
}

#[tauri::command]
pub fn get_state(shared: State<'_, Shared>) -> Result<AppState, UiError> {
    Ok(shared.lock().app_state(SystemTime::now()))
}

#[tauri::command]
pub fn search(shared: State<'_, Shared>, text: String) -> Result<Vec<GameView>, UiError> {
    Ok(shared.lock().search(&text))
}

#[tauri::command]
pub fn play(
    app: AppHandle,
    shared: State<'_, Shared>,
    game_id: String,
) -> Result<RunningView, UiError> {
    let outcome = change(&app, &shared, |core, env| core.play(env, &game_id))?;
    spawn_icon_fetch(&app, outcome.icon_fetch.into_iter().collect());
    Ok(outcome.running)
}

#[tauri::command]
pub fn stop(app: AppHandle, shared: State<'_, Shared>) -> Result<(), UiError> {
    change(&app, &shared, |core, env| core.stop(env))
}

#[tauri::command]
pub fn variety_start(
    app: AppHandle,
    shared: State<'_, Shared>,
    config: RunConfig,
) -> Result<(), UiError> {
    let fetches = change(&app, &shared, |core, env| core.variety_start(env, config))?;
    spawn_icon_fetch(&app, fetches);
    Ok(())
}

#[tauri::command]
pub fn variety_pause(app: AppHandle, shared: State<'_, Shared>) -> Result<(), UiError> {
    change(&app, &shared, |core, env| core.variety_pause(env))
}

#[tauri::command]
pub fn variety_resume(app: AppHandle, shared: State<'_, Shared>) -> Result<(), UiError> {
    let fetches = change(&app, &shared, |core, env| core.variety_resume(env))?;
    spawn_icon_fetch(&app, fetches);
    Ok(())
}

#[tauri::command]
pub fn variety_stop(app: AppHandle, shared: State<'_, Shared>) -> Result<(), UiError> {
    change(&app, &shared, |core, env| core.variety_stop(env))
}

/// Checks the input, applies the OS settings with no lock held (the hotkey call waits on the
/// main thread), then saves. A save that fails puts Windows back as it was, so nothing shows
/// as saved that is not.
#[tauri::command]
pub fn set_settings(
    app: AppHandle,
    shared: State<'_, Shared>,
    settings: SettingsInput,
) -> Result<(), UiError> {
    let from = {
        let core = shared.lock();
        core.check_settings_input(&settings)
            .map_err(|error| ui_error(&error))?;
        OsSettings::of(&core.settings)
    };
    // The trimmed text, as registered and saved, so an undo unregisters the same shortcut.
    let to = OsSettings {
        launch_at_login: settings.launch_at_login,
        hotkey: parse_hotkey(settings.hotkey.as_deref()).map_err(|error| ui_error(&error))?,
    };
    change_os_settings(&app, &from, &to).map_err(|error| ui_error(&error))?;
    let hotkey_ok = hotkey_working(&app, to.hotkey.as_deref());
    let saved = change(&app, &shared, |core, env| {
        let result = core.apply_settings_input(env, &settings);
        if result.is_ok() && hotkey_ok {
            core.clear_notice(NoticeKind::SettingsProblem, HOTKEY_NOT_WORKING);
        }
        result
    });
    if saved.is_err() {
        // The save error is the one to show; Windows is put back as well as it can be.
        let _ = change_os_settings(&app, &to, &from);
    }
    saved
}

#[tauri::command]
pub fn set_pinned(
    app: AppHandle,
    shared: State<'_, Shared>,
    game_id: String,
    pinned: bool,
) -> Result<(), UiError> {
    change(&app, &shared, |core, env| {
        core.set_pinned(env, &game_id, pinned)
    })
}

#[tauri::command]
pub fn delete_all_fakes(app: AppHandle, shared: State<'_, Shared>) -> Result<u32, UiError> {
    change(&app, &shared, |core, env| core.delete_all_fakes(env))
}

#[tauri::command]
pub fn open_data_folder(shared: State<'_, Shared>) -> Result<(), UiError> {
    let root = shared.lock().root.clone();
    tauri_plugin_opener::open_path(&root, None::<&str>)
        .map_err(|error| ui_error(&ShellError::OpenFolder(error.to_string())))
}

#[tauri::command]
pub fn refresh_catalog(app: AppHandle) -> Result<(), UiError> {
    spawn_catalog_load(app, Load::AskDiscord).map_err(|error| ui_error(&error))
}
