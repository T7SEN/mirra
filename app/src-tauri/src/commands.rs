// SPDX-License-Identifier: GPL-3.0-or-later
// Mirra by T7SEN (https://github.com/T7SEN). Attribution term: see NOTICE.

//! The commands the UI calls. Each runs on a worker thread, locks the state, calls the core and
//! maps the error through `copy.rs` (REQ-SHELL-11); the logic lives under state\. None of them
//! touches the network: downloads go to a background thread.

use std::time::SystemTime;

use mirra_core::RunConfig;
use tauri::{AppHandle, Emitter, Manager};

use crate::publish::publish;
use crate::state::{
    AppState, Core, GameView, HOTKEY_NOT_WORKING, Load, NoticeKind, OsSettings, RunningView,
    SettingsInput, Shared, ShellError, UiError, change_os_settings, hotkey_working, parse_hotkey,
    spawn_catalog_load, spawn_icon_fetch,
};

mod copy;
#[cfg(test)]
pub(crate) mod tests;

pub use copy::{startup_error_copy, ui_error};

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

/// Sends the full state to the window. A window that is not open has nothing to update, and
/// the next `get_state` brings it up to date. Only `publish` calls it, so states go out in order.
pub fn emit_app_state(app: &AppHandle, state: AppState) {
    let _ = app.emit(STATE_EVENT, state);
}

/// Runs a command's work on a blocking pool thread. Without this, Tauri runs a command on the
/// main thread, and a stop that waits for a slow stand-in, or a lock held by one, would freeze
/// the tray and the window.
async fn on_worker<T: Send + 'static>(
    app: AppHandle,
    work: impl FnOnce(&AppHandle, &Shared) -> Result<T, UiError> + Send + 'static,
) -> Result<T, UiError> {
    tauri::async_runtime::spawn_blocking(move || {
        let shared = app
            .try_state::<Shared>()
            .ok_or_else(|| ui_error(&ShellError::PluginMissing("state")))?;
        work(&app, &shared)
    })
    .await
    .map_err(|error| ui_error(&ShellError::Thread(error.to_string())))?
}

/// Locks, runs `f`, takes a snapshot while still locked, then publishes it after the lock is
/// gone. The state goes out even on an error, because a failed action can still change it (a
/// failed Variety start pauses the run). A success also clears a tray failure notice, which is
/// old news once an action works.
fn change<T>(
    app: &AppHandle,
    shared: &Shared,
    f: impl FnOnce(&mut Core, &mirra_core::TrackerEnv<'_>) -> Result<T, ShellError>,
) -> Result<T, UiError> {
    let (result, snapshot) = shared.with_core(|core, env| {
        let result = f(core, env);
        if result.is_ok() {
            core.clear_notices(NoticeKind::TrayFailed);
        }
        (result, core.snapshot(SystemTime::now()))
    });
    publish(app, snapshot);
    result.map_err(|error| ui_error(&error))
}

#[tauri::command]
pub async fn get_state(app: AppHandle) -> Result<AppState, UiError> {
    on_worker(app, |_, shared| {
        Ok(shared.lock().app_state(SystemTime::now()))
    })
    .await
}

#[tauri::command]
pub async fn search(app: AppHandle, text: String) -> Result<Vec<GameView>, UiError> {
    on_worker(app, move |_, shared| Ok(shared.lock().search(&text))).await
}

#[tauri::command]
pub async fn play(app: AppHandle, game_id: String) -> Result<RunningView, UiError> {
    on_worker(app, move |app, shared| {
        let outcome = change(app, shared, |core, env| core.play(env, &game_id))?;
        spawn_icon_fetch(app, outcome.icon_fetch.into_iter().collect());
        Ok(outcome.running)
    })
    .await
}

#[tauri::command]
pub async fn stop(app: AppHandle) -> Result<(), UiError> {
    on_worker(app, |app, shared| {
        change(app, shared, |core, env| core.stop(env))
    })
    .await
}

#[tauri::command]
pub async fn variety_start(app: AppHandle, config: RunConfig) -> Result<(), UiError> {
    on_worker(app, move |app, shared| {
        let fetches = change(app, shared, |core, env| core.variety_start(env, config))?;
        spawn_icon_fetch(app, fetches);
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn variety_pause(app: AppHandle) -> Result<(), UiError> {
    on_worker(app, |app, shared| {
        change(app, shared, |core, env| core.variety_pause(env))
    })
    .await
}

#[tauri::command]
pub async fn variety_resume(app: AppHandle) -> Result<(), UiError> {
    on_worker(app, |app, shared| {
        let fetches = change(app, shared, |core, env| core.variety_resume(env))?;
        spawn_icon_fetch(app, fetches);
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn variety_stop(app: AppHandle) -> Result<(), UiError> {
    on_worker(app, |app, shared| {
        change(app, shared, |core, env| core.variety_stop(env))
    })
    .await
}

#[tauri::command]
pub async fn set_settings(app: AppHandle, settings: SettingsInput) -> Result<(), UiError> {
    on_worker(app, move |app, shared| {
        save_settings(app, shared, &settings)
    })
    .await
}

/// Checks the input, applies the OS settings with no lock held (the hotkey call waits on the
/// main thread), then saves. A save that fails puts Windows back as it was, so nothing shows
/// as saved that is not.
fn save_settings(
    app: &AppHandle,
    shared: &Shared,
    settings: &SettingsInput,
) -> Result<(), UiError> {
    let from = {
        let core = shared.lock();
        core.check_settings_input(settings)
            .map_err(|error| ui_error(&error))?;
        OsSettings::of(&core.settings)
    };
    // The trimmed text, as registered and saved, so an undo unregisters the same shortcut.
    let to = OsSettings {
        launch_at_login: settings.launch_at_login,
        hotkey: parse_hotkey(settings.hotkey.as_deref()).map_err(|error| ui_error(&error))?,
    };
    change_os_settings(app, &from, &to).map_err(|error| ui_error(&error))?;
    let hotkey_ok = hotkey_working(app, to.hotkey.as_deref());
    let saved = change(app, shared, |core, env| {
        let result = core.apply_settings_input(env, settings);
        if result.is_ok() && hotkey_ok {
            core.clear_notice(NoticeKind::SettingsProblem, HOTKEY_NOT_WORKING);
        }
        result
    });
    if saved.is_err() {
        // The save error is the one to show; Windows is put back as well as it can be.
        let _ = change_os_settings(app, &to, &from);
    }
    saved
}

#[tauri::command]
pub async fn set_pinned(app: AppHandle, game_id: String, pinned: bool) -> Result<(), UiError> {
    on_worker(app, move |app, shared| {
        change(app, shared, |core, env| {
            core.set_pinned(env, &game_id, pinned)
        })
    })
    .await
}

#[tauri::command]
pub async fn delete_all_fakes(app: AppHandle) -> Result<u32, UiError> {
    on_worker(app, |app, shared| {
        change(app, shared, |core, env| core.delete_all_fakes(env))
    })
    .await
}

#[tauri::command]
pub async fn open_data_folder(app: AppHandle) -> Result<(), UiError> {
    on_worker(app, |_, shared| {
        let root = shared.lock().root.clone();
        tauri_plugin_opener::open_path(&root, None::<&str>)
            .map_err(|error| ui_error(&ShellError::OpenFolder(error.to_string())))
    })
    .await
}

#[tauri::command]
pub async fn refresh_catalog(app: AppHandle) -> Result<(), UiError> {
    on_worker(app, |app, _| {
        spawn_catalog_load(app.clone(), Load::AskDiscord).map_err(|error| ui_error(&error))
    })
    .await
}
