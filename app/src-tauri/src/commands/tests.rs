// SPDX-License-Identifier: GPL-3.0-or-later
// Mirra by T7SEN (https://github.com/T7SEN). Attribution term: see NOTICE.

use std::error::Error;
use std::path::PathBuf;

use mirra_core::{
    ConfigError, FsError, ProcError, StopResult, StoreError, TrackerError, VarietyError,
};

use super::{COMMANDS, startup_error_copy, ui_error};
use crate::install::InstallError;
use crate::paths::PathError;
use crate::state::ShellError;

type TestResult = Result<(), Box<dyn Error>>;

/// The voice rules for copy: no banned word, no em or en dash, and a sentence that ends with
/// a period.
const BANNED: &[&str] = &[
    "please",
    "successfully",
    "seamless",
    "effortless",
    "powerful",
    "leverage",
    "unlock",
    "elevate",
    "supercharge",
    "game-changer",
    "cutting-edge",
    "revolutionary",
    "delve",
    "simply",
    "just",
];

pub(crate) fn voice_problem(text: &str) -> Option<String> {
    if text.trim().is_empty() {
        return Some("empty".into());
    }
    if text.contains('\u{2014}') || text.contains('\u{2013}') {
        return Some(format!("dash in {text:?}"));
    }
    if !text.ends_with('.') {
        return Some(format!("no closing period in {text:?}"));
    }
    if text.contains('!') {
        return Some(format!("exclamation mark in {text:?}"));
    }
    let lower = text.to_lowercase();
    let words: Vec<&str> = lower
        .split(|c: char| !(c.is_alphanumeric() || c == '-'))
        .collect();
    BANNED
        .iter()
        .find(|banned| words.contains(banned))
        .map(|banned| format!("banned word {banned:?} in {text:?}"))
}

fn fs_errors() -> Vec<FsError> {
    vec![
        FsError::NotFound,
        FsError::OutsideRoot,
        FsError::Io("x".into()),
    ]
}

fn proc_errors() -> Vec<ProcError> {
    vec![
        ProcError::Spawn("x".into()),
        ProcError::Query("x".into()),
        ProcError::Terminate("x".into()),
    ]
}

fn config_errors() -> Vec<ConfigError> {
    vec![
        ConfigError::Count(0),
        ConfigError::Minutes(0),
        ConfigError::Gap(4000),
    ]
}

/// Every variant the shell can return, with every inner variant that changes the copy.
fn every_error() -> Vec<ShellError> {
    let mut all = Vec::new();
    all.push(ShellError::Tracker(TrackerError::UnsafePath));
    for proc in proc_errors() {
        all.push(ShellError::Tracker(TrackerError::Proc(proc.clone())));
        all.push(ShellError::Tracker(TrackerError::PreviousNotStopped(proc)));
    }
    for fs in fs_errors() {
        all.push(ShellError::Tracker(TrackerError::SessionUnreadable(
            fs.clone(),
        )));
        all.push(ShellError::Tracker(TrackerError::SessionSetAside(
            fs.clone(),
        )));
        for still_running in [true, false] {
            for found in [
                None,
                Some(StopResult::Stopped),
                Some(StopResult::AlreadyGone),
                Some(StopResult::NotOurs),
            ] {
                all.push(ShellError::Tracker(TrackerError::SessionNotSaved {
                    still_running,
                    found,
                    error: fs.clone(),
                }));
            }
        }
        all.push(ShellError::Store(StoreError::Read(fs.clone())));
        all.push(ShellError::Store(StoreError::Write(fs.clone())));
        all.push(ShellError::Store(StoreError::SetAside(fs)));
    }
    all.push(ShellError::Store(StoreError::Encode("x".into())));
    for config in config_errors() {
        all.push(ShellError::Variety(VarietyError::Config(config)));
        all.push(ShellError::Config(config));
    }
    all.push(ShellError::Variety(VarietyError::NothingToPlay));
    all.push(ShellError::Install(InstallError::Unsafe));
    all.push(ShellError::Install(InstallError::Link(PathBuf::from("x"))));
    all.push(ShellError::Install(InstallError::WrongKind(PathBuf::from(
        "x",
    ))));
    all.push(ShellError::Install(InstallError::Io {
        path: PathBuf::from("x"),
        source: std::io::Error::other("x"),
    }));
    all.push(ShellError::DeleteIncomplete(InstallError::Io {
        path: PathBuf::from("x"),
        source: std::io::Error::other("x"),
    }));
    all.extend([
        ShellError::NoTracker,
        ShellError::Quitting,
        ShellError::VarietyPlaying,
        ShellError::UnknownGame,
        ShellError::RunUnreadable,
        ShellError::CatalogLoading,
        ShellError::UnsafeGame,
        ShellError::NotOurs,
        ShellError::SettingsUnreadable,
        ShellError::LibraryLimit,
        ShellError::HotkeyInvalid("x".into()),
        ShellError::HotkeyNeedsModifier,
        ShellError::HotkeyTaken("x".into()),
        ShellError::Autostart("x".into()),
        ShellError::OpenFolder("x".into()),
        ShellError::Thread("x".into()),
        ShellError::PluginMissing("x"),
    ]);
    all
}

#[test]
fn every_error_maps_to_copy() -> TestResult {
    let all = every_error();
    assert!(all.len() > 50, "the list lost variants: {}", all.len());
    for error in &all {
        let copy = ui_error(error).message;
        if let Some(problem) = voice_problem(&copy) {
            return Err(format!("{error:?}: {problem}").into());
        }
        // Inner error text and paths stay in the log, never on screen.
        assert!(!copy.contains("\"x\"") && !copy.ends_with(" x."), "{copy}");
    }
    // The fixed copy, word for word.
    assert_eq!(
        ui_error(&ShellError::NotOurs).message,
        "That process isn't one Mirra started, so Mirra left it alone."
    );
    assert_eq!(
        ui_error(&ShellError::UnsafeGame).message,
        "This game can't be shown safely, so Mirra skips it."
    );
    assert_eq!(
        ui_error(&ShellError::VarietyPlaying).message,
        "A Variety run is playing. Pause or stop it first."
    );
    assert_eq!(
        ui_error(&ShellError::Store(StoreError::Write(FsError::NotFound))).message,
        "Mirra couldn't save your settings. Check that the data folder isn't read-only, then try \
         again."
    );
    Ok(())
}

#[test]
fn voice_check_catches_what_it_should() {
    assert!(voice_problem("Just do it.").is_some());
    assert!(voice_problem("Done \u{2014} next.").is_some());
    assert!(voice_problem("No period").is_some());
    assert!(voice_problem("Read-only folders stay as they are.").is_none());
}

/// The `commands::<name>` entries of `generate_handler!` in main.rs, in order.
fn handler_names(main_rs: &str) -> Option<Vec<String>> {
    let start = main_rs.find("generate_handler![")? + "generate_handler![".len();
    let end = start + main_rs.get(start..)?.find(']')?;
    Some(
        main_rs
            .get(start..end)?
            .split(',')
            .map(str::trim)
            .filter_map(|entry| entry.strip_prefix("commands::"))
            .map(str::to_string)
            .collect(),
    )
}

#[test]
fn ipc_command_list_matches_shell() -> TestResult {
    let names =
        handler_names(include_str!("../main.rs")).ok_or("no generate_handler! in main.rs")?;
    assert_eq!(names, COMMANDS);
    Ok(())
}

#[test]
fn startup_error_box_names_the_path_and_passes_voice_rules() -> TestResult {
    let path = PathBuf::from(r"E:\Profiles\someone\Mirra\data\logs");
    let all = [
        PathError::NoLocalAppData,
        PathError::Create {
            path: path.clone(),
            source: std::io::Error::from(std::io::ErrorKind::PermissionDenied),
        },
        PathError::Link(path.clone()),
        PathError::NotAFolder(path.clone()),
    ];
    for error in &all {
        let copy = startup_error_copy(error);
        if let Some(problem) = voice_problem(&copy) {
            return Err(format!("{error:?}: {problem}").into());
        }
        assert!(copy.contains("start Mirra again"), "{copy}");
        if !matches!(error, PathError::NoLocalAppData) {
            assert!(
                copy.contains(r"E:\Profiles\someone\Mirra\data\logs"),
                "{copy}"
            );
        }
    }
    Ok(())
}
