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

/// REQ-SAFE-02: only non-launcher win32 executables are usable.
#[test]
fn skips_launcher_and_non_windows() {
    assert!(is_usable(&win("game.exe")));
    assert!(!is_usable(&exe("game.exe", "win32", true)));
    assert!(!is_usable(&exe("game.exe", "darwin", false)));
    assert!(!is_usable(&exe("game.exe", "linux", false)));
    assert!(!is_usable(&exe("game.exe", "Win32", false)));
    assert!(!is_usable(&win("../game.exe")));

    let only_unusable = game(vec![
        exe("launcher.exe", "win32", true),
        exe("game", "darwin", false),
    ]);
    assert_eq!(pick_launch_executable(&only_unusable), None);
}

/// REQ-SAFE-02: reserved names never become a stand-in, whatever their case or folder.
#[test]
fn refuses_reserved() {
    for name in [
        "Discord.exe",
        "steam/steam.exe",
        "MIRRA-SELFTEST.EXE",
        "bin\\Explorer.EXE",
        "battle.net.exe",
    ] {
        assert!(!is_usable(&win(name)), "used reserved {name:?}");
    }
    assert!(is_usable(&win("steam/game.exe")));
}

/// REQ-SAFE-02: the file must end in `.exe`, in any case, with a name before it.
#[test]
fn requires_exe_suffix() {
    for name in [
        "game.bat",
        "game",
        ".exe",
        "game.exe.txt",
        "bin/.exe",
        "game.ex",
    ] {
        assert!(!is_usable(&win(name)), "used {name:?}");
    }
    for name in ["GAME.EXE", "Game.Exe", "x.exe", "bin/game.exe"] {
        assert!(is_usable(&win(name)), "refused {name:?}");
    }
}

/// Every order of the items, by swapping in place, so the test needs no permutation crate.
fn permutations(items: &[Executable]) -> Vec<Vec<Executable>> {
    fn heap(k: usize, items: &mut [Executable], out: &mut Vec<Vec<Executable>>) {
        if k <= 1 {
            out.push(items.to_vec());
            return;
        }
        for i in 0..k {
            heap(k - 1, items, out);
            let j = if k.is_multiple_of(2) { i } else { 0 };
            items.swap(j, k - 1);
        }
    }
    let mut work = items.to_vec();
    let mut out = Vec::new();
    heap(work.len(), &mut work, &mut out);
    out
}

/// REQ-SAFE-02: Discord reorders executables between reads; the pick must not follow it.
#[test]
fn pick_ignores_executable_order() {
    let all = [
        win("content/minecraft.exe"),
        win("minecraft/runtime/jre-x64/1.8.0_25/bin/javaw.exe"),
        win("minecraft.windows.exe"),
        exe("minecraftlauncher.exe", "win32", true),
        exe("minecraft", "darwin", false),
    ];
    let orders = permutations(&all);
    assert_eq!(orders.len(), 120);

    let expected_all = usable_executables(&game(all.to_vec()));
    assert_eq!(expected_all.len(), 3);
    for order in orders {
        let g = game(order);
        assert_eq!(
            pick_launch_executable(&g),
            Some(target("content", "minecraft.exe"))
        );
        assert_eq!(usable_executables(&g), expected_all);
    }

    // Duplicates under the sort key collapse to one, and the spelling kept does not depend on
    // the input order either.
    let a = game(vec![win("Bin/Game.exe"), win("bin\\game.exe")]);
    let b = game(vec![win("bin/game.exe"), win("Bin\\Game.exe")]);
    assert_eq!(usable_executables(&a).len(), 1);
    assert_eq!(usable_executables(&a), usable_executables(&b));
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

/// Segments the rules accept, so that many generated names reach the oracle.
const PLAIN: &[&str] = &[
    "game",
    "win64",
    "Bin",
    "play.exe",
    "a.b",
    "lead space",
    "\u{e9}",
    "\u{65e5}\u{672c}",
    "\u{1f600}",
    "abcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyz",
];

/// Segments that alone make a name unsafe.
const HOSTILE: &[&str] = &[
    ".",
    "..",
    "",
    "con",
    "nul.txt",
    "com1",
    " ",
    "trail ",
    "dot.",
    "...",
    "a:b",
    "x*",
    "q?",
    "tab\t",
    "conin$",
    "lpt\u{b2}",
];

fn fixed_piece() -> impl Strategy<Value = String> {
    prop_oneof![
        3 => prop::sample::select(PLAIN).prop_map(String::from),
        1 => prop::sample::select(HOSTILE).prop_map(String::from),
    ]
}

/// Joins pieces with either separator behind an optional prefix that would root the name.
fn joined(piece: impl Strategy<Value = String>) -> impl Strategy<Value = String> {
    let segment = (piece, prop::sample::select(&["/", "\\"][..]));
    let prefix = prop_oneof![
        3 => Just(""),
        1 => prop::sample::select(&["/", "\\", "C:", "C:\\"][..]),
    ];
    (prefix, prop::collection::vec(segment, 1..=6)).prop_map(|(prefix, parts)| {
        let mut name = prefix.to_owned();
        for (i, (segment, separator)) in parts.iter().enumerate() {
            if i > 0 {
                name.push_str(separator);
            }
            name.push_str(segment);
        }
        name
    })
}

/// The fixed pools reach the oracle often; arbitrary text covers what the pools never spell.
fn name_strategy() -> impl Strategy<Value = String> {
    let free = prop_oneof![
        2 => "\\PC{0,12}",
        1 => any::<char>().prop_map(String::from),
        1 => fixed_piece(),
    ];
    prop_oneof![joined(fixed_piece()), joined(free)]
}

proptest! {
    #![proptest_config(ProptestConfig {
        failure_persistence: None,
        cases: 2048,
        ..ProptestConfig::default()
    })]

    /// REQ-SAFE-03: no accepted name can resolve outside the games root.
    #[test]
    fn prop_accepted_paths_stay_inside_root(name in name_strategy()) {
        let root = Path::new("C:\\data\\games");
        if let Ok(t) = check_relative(&name) {
            let path = game_path(root, 42, &t);
            prop_assert!(path.is_some(), "no path for accepted {:?}", name);
            let path = path.unwrap_or_default();
            prop_assert!(path.starts_with(root));
            let added = path.strip_prefix(root);
            prop_assert!(added.is_ok());
            let added = added.unwrap_or(Path::new(""));
            prop_assert!(added.components().count() >= 2);
            for component in added.components() {
                match component {
                    Component::Normal(part) => {
                        prop_assert!(part != "." && part != "..", "dot part in {:?}", name);
                    }
                    other => prop_assert!(false, "{:?} in {:?}", other, name),
                }
            }
        }
    }
}
