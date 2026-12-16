// SPDX-License-Identifier: GPL-3.0-or-later
// Mirra by T7SEN (https://github.com/T7SEN). Attribution term: see NOTICE.

//! Path rules for executable names from Discord's list. A hostile or broken list must never
//! place a stand-in outside the games root, on a name Windows treats as a device, or under the
//! name of a program the user relies on.

use std::path::{Component, Path, PathBuf};

use crate::model::{Executable, Game, LaunchTarget};

/// The cap counts UTF-16 units, as Windows counts path lengths.
pub const MAX_NAME_UNITS: usize = 200;

/// File names that never become a stand-in, compared without case.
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

/// Characters Windows refuses in a file name. The colon also rules out drive letters and
/// alternate data streams.
const FORBIDDEN: &[char] = &['<', '>', ':', '"', '|', '?', '*'];

/// Windows opens these as devices whatever extension follows them.
const DEVICE_NAMES: &[&str] = &[
    "con",
    "prn",
    "aux",
    "nul",
    "com0",
    "com1",
    "com2",
    "com3",
    "com4",
    "com5",
    "com6",
    "com7",
    "com8",
    "com9",
    "com\u{b9}",
    "com\u{b2}",
    "com\u{b3}",
    "lpt0",
    "lpt1",
    "lpt2",
    "lpt3",
    "lpt4",
    "lpt5",
    "lpt6",
    "lpt7",
    "lpt8",
    "lpt9",
    "lpt\u{b9}",
    "lpt\u{b2}",
    "lpt\u{b3}",
    "conin$",
    "conout$",
];

const EXE_SUFFIX: &str = ".exe";

/// Why a name from Discord was refused. Shown only in developer output (xtask); the app maps it
/// to its own copy.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum PathRefusal {
    #[error("the name is empty")]
    Empty,
    #[error("the name is longer than {MAX_NAME_UNITS} UTF-16 units")]
    TooLong,
    #[error("the name starts with a separator")]
    Rooted,
    #[error("the name has an empty segment")]
    EmptySegment,
    #[error("the name has a \".\" or \"..\" segment")]
    DotSegment,
    #[error("a segment ends with a dot or a space")]
    TrailingDotOrSpace,
    #[error("the name holds the character {0:?}, which Windows refuses")]
    ForbiddenChar(char),
    #[error("the name holds a control character")]
    ControlChar,
    #[error("the segment {0:?} is a device name")]
    DeviceName(String),
}

/// Checks one relative executable name and splits it into folder and file name.
pub fn check_relative(name: &str) -> Result<LaunchTarget, PathRefusal> {
    if name.is_empty() {
        return Err(PathRefusal::Empty);
    }
    if name.encode_utf16().count() > MAX_NAME_UNITS {
        return Err(PathRefusal::TooLong);
    }
    if let Some(bad) = name.chars().find(|c| FORBIDDEN.contains(c)) {
        return Err(PathRefusal::ForbiddenChar(bad));
    }
    if name.chars().any(char::is_control) {
        return Err(PathRefusal::ControlChar);
    }

    let normalized = name.replace('/', "\\");
    if normalized.starts_with('\\') {
        return Err(PathRefusal::Rooted);
    }
    let segments: Vec<&str> = normalized.split('\\').collect();
    for segment in &segments {
        check_segment(segment)?;
    }

    match segments.split_last() {
        Some((file_name, dirs)) => Ok(LaunchTarget {
            rel_dir: dirs.join("\\"),
            file_name: (*file_name).to_owned(),
        }),
        None => Err(PathRefusal::Empty),
    }
}

fn check_segment(segment: &str) -> Result<(), PathRefusal> {
    if segment.is_empty() {
        return Err(PathRefusal::EmptySegment);
    }
    if segment == "." || segment == ".." {
        return Err(PathRefusal::DotSegment);
    }
    if segment.ends_with('.') || segment.ends_with(' ') {
        return Err(PathRefusal::TrailingDotOrSpace);
    }
    if is_device_name(segment) {
        return Err(PathRefusal::DeviceName(segment.to_owned()));
    }
    Ok(())
}

/// Windows reads the part before the first dot, trailing spaces dropped, as the device name.
fn is_device_name(segment: &str) -> bool {
    let stem = segment.split('.').next().unwrap_or(segment);
    let stem = stem.trim_end_matches(' ').to_lowercase();
    DEVICE_NAMES.contains(&stem.as_str())
}

pub fn is_safe_relative(name: &str) -> bool {
    check_relative(name).is_ok()
}

/// `win32`, not a launcher, a safe relative name, an `.exe` file (any case) that is not reserved.
pub fn is_usable(exe: &Executable) -> bool {
    if exe.os != "win32" || exe.is_launcher {
        return false;
    }
    match check_relative(&exe.name) {
        Ok(target) => is_usable_file_name(&target.file_name),
        Err(_) => false,
    }
}

fn is_usable_file_name(file_name: &str) -> bool {
    let has_exe_suffix = file_name.len() > EXE_SUFFIX.len()
        && file_name
            .get(file_name.len() - EXE_SUFFIX.len()..)
            .is_some_and(|suffix| suffix.eq_ignore_ascii_case(EXE_SUFFIX));
    // Full Unicode lowering may fold more names onto a reserved one than Windows would, which
    // refuses a little more, never less.
    has_exe_suffix && !RESERVED.contains(&file_name.to_lowercase().as_str())
}

/// The ordinal key the usable executables are sorted by: lowercase, with `/` separators.
fn sort_key(target: &LaunchTarget) -> String {
    let full = if target.rel_dir.is_empty() {
        target.file_name.clone()
    } else {
        format!("{}/{}", target.rel_dir.replace('\\', "/"), target.file_name)
    };
    full.to_lowercase()
}

/// Every usable executable of a game, in a fixed order that does not depend on Discord's order.
pub fn usable_executables(game: &Game) -> Vec<LaunchTarget> {
    let mut keyed: Vec<(String, LaunchTarget)> = game
        .executables
        .iter()
        .filter(|exe| is_usable(exe))
        .filter_map(|exe| check_relative(&exe.name).ok())
        .map(|target| (sort_key(&target), target))
        .collect();
    // Discord reorders executables between reads, so ties on the key break on the exact name;
    // otherwise the kept spelling of a duplicate would follow Discord's order.
    keyed.sort_by(|(key_a, a), (key_b, b)| {
        key_a
            .cmp(key_b)
            .then_with(|| a.rel_dir.cmp(&b.rel_dir))
            .then_with(|| a.file_name.cmp(&b.file_name))
    });
    keyed.dedup_by(|(later, _), (kept, _)| later == kept);
    keyed.into_iter().map(|(_, target)| target).collect()
}

pub fn pick_launch_executable(game: &Game) -> Option<LaunchTarget> {
    usable_executables(game).into_iter().next()
}

/// `games_root\<app_id>\<rel_dir>\<file_name>`, or `None` if the result could leave the root.
///
/// This is the lexical half of the check and touches no disk. Links and junctions can still
/// redirect a lexically safe path, so the shell canonicalizes the result against the canonical
/// games root before it writes anything.
pub fn game_path(games_root: &Path, app_id: u64, target: &LaunchTarget) -> Option<PathBuf> {
    // A hand-built target skips the parser, so its pieces are checked again as one name.
    let rel = if target.rel_dir.is_empty() {
        target.file_name.clone()
    } else {
        format!("{}\\{}", target.rel_dir, target.file_name)
    };
    let checked = check_relative(&rel).ok()?;

    let mut pieces: Vec<String> = vec![app_id.to_string()];
    if !checked.rel_dir.is_empty() {
        pieces.extend(checked.rel_dir.split('\\').map(str::to_owned));
    }
    pieces.push(checked.file_name);

    let mut path = games_root.to_path_buf();
    for piece in &pieces {
        let mut components = Path::new(piece).components();
        let only_normal =
            matches!(components.next(), Some(Component::Normal(_))) && components.next().is_none();
        if !only_normal {
            return None;
        }
        path.push(piece);
    }

    let added = path.strip_prefix(games_root).ok()?;
    let all_normal = added
        .components()
        .all(|component| matches!(component, Component::Normal(_)));
    (all_normal && added.components().count() == pieces.len()).then_some(path)
}
