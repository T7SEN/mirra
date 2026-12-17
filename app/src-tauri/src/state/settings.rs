// SPDX-License-Identifier: GPL-3.0-or-later
// Mirra by T7SEN (https://github.com/T7SEN). Attribution term: see NOTICE.

//! The settings half that touches no OS setting: checking what the UI sends, pins, and the one
//! save path every change goes through, which stays off while settings.json was unreadable at
//! start, so Mirra never overwrites a file it could not read.

use std::str::FromStr;

use mirra_core::{Fs, Settings, TrackerEnv, save_settings};
use tauri_plugin_global_shortcut::{Modifiers, Shortcut};

use super::views::SETTINGS_NOT_SAVED;
use super::{Core, NoticeKind, SettingsInput, ShellError};

/// Longer than any real accelerator; keeps a pasted wall of text out of the settings file.
const HOTKEY_MAX_CHARS: usize = 64;

/// The hotkey as it is saved: trimmed, `None` for empty, and refused unless the shortcut parser
/// reads it and it holds Ctrl, Alt or the Windows key. Checked before anything is registered or saved.
pub fn parse_hotkey(text: Option<&str>) -> Result<Option<String>, ShellError> {
    let Some(text) = text.map(str::trim).filter(|text| !text.is_empty()) else {
        return Ok(None);
    };
    if text.chars().count() > HOTKEY_MAX_CHARS {
        return Err(ShellError::HotkeyInvalid("too long".to_string()));
    }
    let shortcut =
        Shortcut::from_str(text).map_err(|error| ShellError::HotkeyInvalid(error.to_string()))?;
    if !shortcut
        .mods
        .intersects(Modifiers::CONTROL | Modifiers::ALT | Modifiers::SUPER)
    {
        return Err(ShellError::HotkeyNeedsModifier);
    }
    Ok(Some(text.to_string()))
}

fn parse_id(game_id: &str) -> Result<u64, ShellError> {
    game_id.trim().parse().map_err(|_| ShellError::UnknownGame)
}

impl Core {
    pub(crate) fn parse_game_id(game_id: &str) -> Result<u64, ShellError> {
        parse_id(game_id)
    }

    /// Saves the settings in hand for a change that already happened (a game played, a run
    /// planned, a game finished). A failure raises a `SaveFailed` notice instead of an error,
    /// because the change itself went through; it is never shown as saved.
    pub(crate) fn save_settings_or_notice(&mut self, fs: &dyn Fs) {
        if self.settings_unreadable {
            return;
        }
        match save_settings(fs, &self.settings) {
            Ok(()) => self.clear_notice(NoticeKind::SaveFailed, SETTINGS_NOT_SAVED),
            Err(_) => self.raise_notice(NoticeKind::SaveFailed, SETTINGS_NOT_SAVED.to_string()),
        }
    }

    /// Saves `next` and only then puts it in hand, so a failed save leaves the old settings
    /// both on disk and on screen.
    fn commit_settings(&mut self, fs: &dyn Fs, next: Settings) -> Result<(), ShellError> {
        if self.settings_unreadable {
            return Err(ShellError::SettingsUnreadable);
        }
        save_settings(fs, &next)?;
        self.settings = next;
        self.clear_notice(NoticeKind::SaveFailed, SETTINGS_NOT_SAVED);
        Ok(())
    }

    /// Everything `set_settings` refuses before it touches an OS setting.
    pub fn check_settings_input(&self, input: &SettingsInput) -> Result<(), ShellError> {
        if self.settings_unreadable {
            return Err(ShellError::SettingsUnreadable);
        }
        input.variety.validate()?;
        if input.library_max_minutes == 0 {
            return Err(ShellError::LibraryLimit);
        }
        parse_hotkey(input.hotkey.as_deref())?;
        Ok(())
    }

    /// Saves the fields the user edits. The caller applied the OS settings first and undoes
    /// them when this fails.
    pub fn apply_settings_input(
        &mut self,
        env: &TrackerEnv<'_>,
        input: &SettingsInput,
    ) -> Result<(), ShellError> {
        self.check_settings_input(input)?;
        let next = Settings {
            theme: input.theme,
            launch_at_login: input.launch_at_login,
            hotkey: parse_hotkey(input.hotkey.as_deref())?,
            library_max_minutes: input.library_max_minutes,
            variety: input.variety,
            baseline_games: input.baseline_games,
            baseline_minutes: input.baseline_minutes,
            onboarded: input.onboarded,
            ..self.settings.clone()
        };
        self.commit_settings(env.fs, next)
    }

    /// Pins or unpins a game; pinning one already pinned changes nothing.
    pub fn set_pinned(
        &mut self,
        env: &TrackerEnv<'_>,
        game_id: &str,
        pinned: bool,
    ) -> Result<(), ShellError> {
        let id = parse_id(game_id)?;
        let mut next = self.settings.clone();
        next.pinned.retain(|&pin| pin != id);
        if pinned {
            next.pinned.push(id);
        }
        if next.pinned == self.settings.pinned {
            return Ok(());
        }
        self.commit_settings(env.fs, next)
    }
}
