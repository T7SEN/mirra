// SPDX-License-Identifier: GPL-3.0-or-later
// Mirra by T7SEN (https://github.com/T7SEN). Attribution term: see NOTICE.

use std::path::{Component, Path, PathBuf};

use mirra_core::exe_safety::{
    PathRefusal, check_relative, game_path, is_safe_relative, is_usable, pick_launch_executable,
    usable_executables,
};
use mirra_core::{Executable, Game, LaunchTarget};
use proptest::prelude::*;

fn exe(name: &str, os: &str, is_launcher: bool) -> Executable {
    Executable {
        name: name.to_owned(),
        os: os.to_owned(),
        is_launcher,
    }
}

fn win(name: &str) -> Executable {
    exe(name, "win32", false)
}

fn game(executables: Vec<Executable>) -> Game {
    Game {
        id: 1_402_418_491_272_986_635,
        name: "Minecraft".to_owned(),
        aliases: Vec::new(),
        icon_hash: None,
        executables,
    }
}

fn target(rel_dir: &str, file_name: &str) -> LaunchTarget {
    LaunchTarget {
        rel_dir: rel_dir.to_owned(),
        file_name: file_name.to_owned(),
    }
}

/// REQ-SAFE-01: plain relative names are accepted and split into folder and file.
#[test]
fn accepts_plain() {
    assert_eq!(
        check_relative("gtfo/gtfo.exe"),
        Ok(target("gtfo", "gtfo.exe"))
    );
    assert_eq!(
        check_relative("win64\\game.exe"),
        Ok(target("win64", "game.exe"))
    );
    assert_eq!(
        check_relative("a/b\\c/game.exe"),
        Ok(target("a\\b\\c", "game.exe"))
    );
    assert_eq!(
        check_relative("overwatch.exe"),
        Ok(target("", "overwatch.exe"))
    );

    let exactly_200 = format!("{}.exe", "a".repeat(196));
    assert_eq!(exactly_200.encode_utf16().count(), 200);
    assert!(is_safe_relative(&exactly_200));
}

/// REQ-SAFE-01: names that could leave the folder, or that Windows would read otherwise.
#[test]
fn refuses_escape() {
    let refused = [
        "..",
        "../x.exe",
        "a/../b.exe",
        "/abs.exe",
        "\\abs.exe",
        "C:\\x.exe",
        "C:x.exe",
        "a//b.exe",
        "a/",
        "./x.exe",
        "\\\\server\\share\\x.exe",
        "",
        "x\u{0}.exe",
        "x\u{1b}.exe",
        "a<b.exe",
        "a|b.exe",
        "a?.exe",
        "a*.exe",
        "a\".exe",
    ];
    for name in refused {
        assert!(check_relative(name).is_err(), "accepted {name:?}");
    }
    assert_eq!(check_relative(""), Err(PathRefusal::Empty));
    assert_eq!(check_relative("/abs.exe"), Err(PathRefusal::Rooted));
    assert_eq!(check_relative("a//b.exe"), Err(PathRefusal::EmptySegment));
    assert_eq!(check_relative("../x.exe"), Err(PathRefusal::DotSegment));
    assert_eq!(
        check_relative("C:\\x.exe"),
        Err(PathRefusal::ForbiddenChar(':'))
    );
    assert_eq!(check_relative("x\u{7}.exe"), Err(PathRefusal::ControlChar));

    let units_201 = format!("{}.exe", "a".repeat(197));
    assert_eq!(units_201.encode_utf16().count(), 201);
    assert_eq!(check_relative(&units_201), Err(PathRefusal::TooLong));

    // 200 characters but 201 units: the emoji sits outside the Basic Multilingual Plane.
    let emoji = format!("{}\u{1f600}.exe", "a".repeat(195));
    assert_eq!(emoji.chars().count(), 200);
    assert_eq!(emoji.encode_utf16().count(), 201);
    assert_eq!(check_relative(&emoji), Err(PathRefusal::TooLong));
}

/// REQ-SAFE-01: Windows device names, in any case, with or without an extension.
#[test]
fn refuses_devices() {
    let refused = [
        "con.exe",
        "CON",
        "folder/NUL.exe",
        "COM1.txt/x.exe",
        "com0.exe",
        "Lpt9.exe",
        "lpt\u{b9}.exe",
        "COM\u{b3}.exe",
        "conin$.exe",
        "CONOUT$",
        "aux .exe",
        "prn.tar.gz",
    ];
    for name in refused {
        assert!(
            matches!(check_relative(name), Err(PathRefusal::DeviceName(_))),
            "did not refuse {name:?} as a device"
        );
    }
    for name in [
        "console.exe",
        "com10.exe",
        "lpt.exe",
        "nul_game.exe",
        "acon.exe",
    ] {
        assert!(is_safe_relative(name), "refused {name:?}");
    }
}

/// REQ-SAFE-01: a segment ending in a dot or a space is refused.
#[test]
fn refuses_trailing_dot() {
    for name in [
        "trailing./x.exe",
        "space /x.exe",
        "x.exe.",
        "x.exe ",
        "a/b./c.exe",
    ] {
        assert_eq!(
            check_relative(name),
            Err(PathRefusal::TrailingDotOrSpace),
            "for {name:?}"
        );
    }
}

/// REQ-SAFE-04: the joined path stays under the games root.
#[test]
fn resolved_path_stays_in_games_root() {
    let root = Path::new("C:\\data\\games");
    let path = game_path(root, 42, &target("gtfo\\bin", "gtfo.exe"));
    let expected: PathBuf = ["C:\\data\\games", "42", "gtfo", "bin", "gtfo.exe"]
        .iter()
        .collect();
    assert_eq!(path, Some(expected));
    assert_eq!(
        game_path(root, 7, &target("", "game.exe")),
        Some(root.join("7").join("game.exe"))
    );

    let hostile = [
        target("..", "x.exe"),
        target("a\\..", "x.exe"),
        target("", ".."),
        target("\\abs", "x.exe"),
        target("C:\\", "x.exe"),
        target("a", "C:x.exe"),
        target("", "\\x.exe"),
        target("a/../..", "x.exe"),
        target("", ""),
        target("con", "x.exe"),
    ];
    for t in hostile {
        assert_eq!(game_path(root, 42, &t), None, "accepted {t:?}");
    }
}

#[path = "exe_safety/generated.rs"]
mod generated;
#[path = "exe_safety/pick.rs"]
mod pick;
