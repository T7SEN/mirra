// SPDX-License-Identifier: GPL-3.0-or-later
// Mirra by T7SEN (https://github.com/T7SEN). Attribution term: see NOTICE.

//! A strict, temporary rule set for executable names from Discord. mirra-core's exe_safety
//! replaces it in P2; until then the spike must refuse anything that could leave the games root
//! or land on a name Windows or Mirra treats as special.

use std::fs::{self, Metadata};
use std::io::ErrorKind;
use std::path::{Component, Path, PathBuf};

// The app's path rules cap a name at 200 characters; the spike refuses what the app would refuse.
// The cap counts UTF-16 units, as Windows counts path lengths, so a character outside the Basic
// Multilingual Plane counts twice.
pub const MAX_NAME_UNITS: usize = 200;

/// Names that must never become a stand-in: Discord, Windows, browsers, launchers and Mirra's own.
pub const RESERVED: &[&str] = &[
    "discord.exe",
    "discordptb.exe",
    "discordcanary.exe",
    "update.exe",
    "explorer.exe",
    "svchost.exe",
    "csrss.exe",
    "winlogon.exe",
    "lsass.exe",
    "services.exe",
    "taskmgr.exe",
    "cmd.exe",
    "powershell.exe",
    "pwsh.exe",
    "conhost.exe",
    "dwm.exe",
    "rundll32.exe",
    "chrome.exe",
    "msedge.exe",
    "firefox.exe",
    "opera.exe",
    "brave.exe",
    "steam.exe",
    "steamwebhelper.exe",
    "epicgameslauncher.exe",
    "battle.net.exe",
    "obs64.exe",
    "obs32.exe",
    "spotify.exe",
    "code.exe",
    "notepad.exe",
    "mirra.exe",
    "mirra-stand-in.exe",
    "mirra-selftest.exe",
];

const FORBIDDEN: &[char] = &[':', '<', '>', '"', '|', '?', '*'];

/// Checks a relative executable path and returns its segments, separators normalized to `\`.
pub fn check_relative(name: &str) -> Result<Vec<String>, String> {
    let normalized = name.replace('/', "\\");
    if normalized.is_empty() {
        return Err("the name is empty".to_owned());
    }
    if normalized.encode_utf16().count() > MAX_NAME_UNITS {
        return Err(format!(
            "the name is longer than {MAX_NAME_UNITS} UTF-16 units"
        ));
    }
    if normalized.starts_with('\\') || normalized.ends_with('\\') {
        return Err("the name starts or ends with a separator".to_owned());
    }
    if let Some(bad) = normalized
        .chars()
        .find(|c| FORBIDDEN.contains(c) || c.is_control())
    {
        return Err(format!(
            "the name holds a character Windows refuses ({bad:?})"
        ));
    }

    let segments: Vec<String> = normalized.split('\\').map(str::to_owned).collect();
    for segment in &segments {
        if segment.is_empty() || segment == "." || segment == ".." {
            return Err("the name has an empty, \".\" or \"..\" segment".to_owned());
        }
        if segment.ends_with(' ') || segment.ends_with('.') {
            return Err(format!("the segment {segment:?} ends in a space or a dot"));
        }
        if is_device_stem(segment) {
            return Err(format!("the segment {segment:?} is a DOS device name"));
        }
    }

    let file = segments
        .last()
        .map(|s| s.to_lowercase())
        .unwrap_or_default();
    if file.len() <= ".exe".len() || !file.ends_with(".exe") {
        return Err("the file name does not end in .exe".to_owned());
    }
    if RESERVED.contains(&file.as_str()) {
        return Err(format!("{file} is a reserved name"));
    }
    Ok(segments)
}

/// Windows reads the part before the first dot, trailing spaces dropped, as the device name.
fn is_device_stem(segment: &str) -> bool {
    let stem = segment
        .split('.')
        .next()
        .unwrap_or_default()
        .trim_end_matches(' ');
    let upper = stem.to_uppercase();
    if matches!(upper.as_str(), "CON" | "PRN" | "AUX" | "NUL") {
        return true;
    }
    let mut chars = upper.chars();
    let prefix: String = chars.by_ref().take(3).collect();
    let rest: Vec<char> = chars.collect();
    (prefix == "COM" || prefix == "LPT")
        && matches!(rest.as_slice(), [d] if d.is_ascii_digit() || matches!(d, '¹' | '²' | '³'))
}

/// A Discord application id: ASCII digits only, 1 to 20 of them.
pub fn is_app_id(id: &str) -> bool {
    (1..=20).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_digit())
}

/// The spike always writes under the debug data root, never the release one.
pub fn games_root(local_app_data: &Path) -> Result<PathBuf, String> {
    if !local_app_data.is_absolute() {
        return Err(format!(
            "LOCALAPPDATA is not an absolute path: {}",
            local_app_data.display()
        ));
    }
    Ok(local_app_data.join("Mirra-dev").join("data").join("games"))
}

/// `<games root>\<appId>\<relative path>`, after the id and the path pass their rules.
pub fn destination(local_app_data: &Path, app_id: &str, rel: &str) -> Result<PathBuf, String> {
    if !is_app_id(app_id) {
        return Err(format!("the app id {app_id:?} is not 1 to 20 digits"));
    }
    let segments = check_relative(rel).map_err(|why| format!("{rel:?}: {why}"))?;
    let mut path = games_root(local_app_data)?.join(app_id);
    for segment in segments {
        path.push(segment);
    }
    Ok(path)
}

/// Windows marks junctions, symlinks and other redirections with this file attribute.
#[cfg(windows)]
const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;

/// Whether a `symlink_metadata` result is a link or any reparse point, junctions included.
pub fn is_link_or_reparse(meta: &Metadata) -> bool {
    meta.file_type().is_symlink() || has_reparse_attribute(meta)
}

#[cfg(windows)]
fn has_reparse_attribute(meta: &Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
}

#[cfg(not(windows))]
fn has_reparse_attribute(_meta: &Metadata) -> bool {
    false
}

/// Refuses a folder that is a link, a reparse point or not a folder, or whose canonical path
/// leaves the canonical root. Returns the canonical folder.
fn check_folder(folder: &Path, root: &Path) -> Result<PathBuf, String> {
    let meta = fs::symlink_metadata(folder)
        .map_err(|e| format!("could not read {}: {e}", folder.display()))?;
    if is_link_or_reparse(&meta) {
        return Err(format!(
            "refused: {} is a link or a junction",
            folder.display()
        ));
    }
    if !meta.is_dir() {
        return Err(format!("refused: {} is not a folder", folder.display()));
    }
    let resolved = fs::canonicalize(folder)
        .map_err(|e| format!("could not resolve {}: {e}", folder.display()))?;
    if !resolved.starts_with(root) {
        return Err(format!(
            "refused: {} resolves outside the games root {}",
            folder.display(),
            root.display()
        ));
    }
    Ok(resolved)
}

/// Creates the destination folder one level at a time under the games root. Each level is
/// checked before the next is made, so a junction or link already in the tree is refused before
/// any folder is created through it, and nothing is created outside the root.
pub fn prepare_destination(games_root: &Path, dest: &Path) -> Result<(), String> {
    let parent = dest
        .parent()
        .ok_or_else(|| format!("{} has no parent folder", dest.display()))?;
    let relative = parent.strip_prefix(games_root).map_err(|_| {
        format!(
            "refused: {} is outside the games root {}",
            parent.display(),
            games_root.display()
        )
    })?;
    let mut segments = Vec::new();
    for component in relative.components() {
        match component {
            Component::Normal(segment) => segments.push(segment),
            _ => {
                return Err(format!(
                    "refused: {} is outside the games root {}",
                    parent.display(),
                    games_root.display()
                ));
            }
        }
    }

    fs::create_dir_all(games_root)
        .map_err(|e| format!("could not create {}: {e}", games_root.display()))?;
    let root = fs::canonicalize(games_root)
        .map_err(|e| format!("could not resolve {}: {e}", games_root.display()))?;

    let mut current = root.clone();
    for segment in segments {
        let next = current.join(segment);
        match fs::symlink_metadata(&next) {
            Ok(_) => {}
            Err(e) if e.kind() == ErrorKind::NotFound => {
                fs::create_dir(&next)
                    .map_err(|e| format!("could not create {}: {e}", next.display()))?;
            }
            Err(e) => return Err(format!("could not read {}: {e}", next.display())),
        }
        current = check_folder(&next, &root)?;
    }
    Ok(())
}

#[cfg(test)]
#[path = "pathcheck_tests.rs"]
mod tests;
