// SPDX-License-Identifier: GPL-3.0-or-later
// Mirra by T7SEN (https://github.com/T7SEN). Attribution term: see NOTICE.

//! The two settings Windows holds: launch with Windows (the HKCU Run value) and the global
//! hotkey (REQ-SHELL-06). Both are off until the user turns them on.
//!
//! Call these on the main thread, or on any thread that holds no `Core` lock: registering a
//! hotkey runs on the main thread and waits for it, and a main thread waiting for the lock
//! would never get to it.

use mirra_core::Settings;
use tauri::{AppHandle, Manager};
use tauri_plugin_autostart::AutoLaunchManager;
use tauri_plugin_global_shortcut::{GlobalShortcut, ShortcutState};

use super::ShellError;
use super::settings::parse_hotkey;

/// The OS half of the settings, compared before and after a change.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OsSettings {
    pub launch_at_login: bool,
    pub hotkey: Option<String>,
}

impl OsSettings {
    pub fn of(settings: &Settings) -> OsSettings {
        OsSettings {
            launch_at_login: settings.launch_at_login,
            hotkey: settings.hotkey.clone(),
        }
    }
}

fn set_autostart(app: &AppHandle, on: bool) -> Result<(), ShellError> {
    let manager = app
        .try_state::<AutoLaunchManager>()
        .ok_or(ShellError::PluginMissing("autostart"))?;
    let result = if on {
        manager.enable()
    } else {
        manager.disable()
    };
    result.map_err(|error| ShellError::Autostart(error.to_string()))
}

/// Registers `hotkey` with a handler that opens the window, so main.rs needs no global handler.
fn register_hotkey(app: &AppHandle, hotkey: &str) -> Result<(), ShellError> {
    let shortcuts = app
        .try_state::<GlobalShortcut<tauri::Wry>>()
        .ok_or(ShellError::PluginMissing("global shortcut"))?;
    shortcuts
        .on_shortcut(hotkey, |app, _shortcut, event| {
            // Open on the press only; the release would open it a second time.
            if event.state == ShortcutState::Pressed && crate::open_window(app).is_err() {
                // Nothing to show; the hotkey works again on the next press.
            }
        })
        .map_err(|error| ShellError::HotkeyTaken(error.to_string()))
}

/// True when there is no hotkey or Windows has it registered for Mirra now.
pub fn hotkey_working(app: &AppHandle, hotkey: Option<&str>) -> bool {
    let Some(hotkey) = hotkey else {
        return true;
    };
    app.try_state::<GlobalShortcut<tauri::Wry>>()
        .is_some_and(|shortcuts| shortcuts.is_registered(hotkey))
}

fn unregister_hotkey(app: &AppHandle, hotkey: &str) {
    if let Some(shortcuts) = app.try_state::<GlobalShortcut<tauri::Wry>>() {
        // One that was never registered (it failed at startup) has nothing to remove.
        let _ = shortcuts.unregister(hotkey);
    }
}

/// Swaps `from` for `to`. When `to` cannot be registered, `from` is registered again, so a
/// failed change leaves the old hotkey working.
fn swap_hotkey(app: &AppHandle, from: Option<&str>, to: Option<&str>) -> Result<(), ShellError> {
    if let Some(old) = from {
        unregister_hotkey(app, old);
    }
    let Some(new) = to else {
        return Ok(());
    };
    if let Err(error) = register_hotkey(app, new) {
        if let Some(old) = from {
            let _ = register_hotkey(app, old);
        }
        return Err(error);
    }
    Ok(())
}

/// Moves Windows from `from` to `to`, touching only what differs or does not work. On a failure nothing stays
/// changed, so `set_settings` saves nothing and the screen still matches Windows. Call it again
/// with the two swapped to undo a change whose save then failed.
pub fn change_os_settings(
    app: &AppHandle,
    from: &OsSettings,
    to: &OsSettings,
) -> Result<(), ShellError> {
    let to_hotkey = parse_hotkey(to.hotkey.as_deref())?;
    let autostart_changed = from.launch_at_login != to.launch_at_login;
    if autostart_changed {
        set_autostart(app, to.launch_at_login)?;
    }
    if from.hotkey == to_hotkey {
        // An unchanged hotkey Windows refused at start is tried again. Another failure is not
        // this change's error, so the rest of the settings still save and the notice stays.
        if let Some(hotkey) = to_hotkey.as_deref()
            && !hotkey_working(app, Some(hotkey))
        {
            let _ = register_hotkey(app, hotkey);
        }
    } else if let Err(error) = swap_hotkey(app, from.hotkey.as_deref(), to_hotkey.as_deref()) {
        if autostart_changed {
            let _ = set_autostart(app, from.launch_at_login);
        }
        return Err(error);
    }
    Ok(())
}

/// At startup: registers the saved hotkey, and renews the Run value when launch with Windows is
/// on, so a moved Mirra.exe still starts. A setting that is off is never applied here: with
/// unreadable settings the defaults are in use, and they must not turn off what the user set.
/// Returns the first failure, for the log.
pub fn apply_os_settings(app: &AppHandle, settings: &Settings) -> Result<(), ShellError> {
    let hotkey = parse_hotkey(settings.hotkey.as_deref()).and_then(|hotkey| match hotkey {
        Some(hotkey) => register_hotkey(app, &hotkey),
        None => Ok(()),
    });
    let autostart = if settings.launch_at_login {
        set_autostart(app, true)
    } else {
        Ok(())
    };
    hotkey.and(autostart)
}
