// SPDX-License-Identifier: GPL-3.0-or-later
// Mirra by T7SEN (https://github.com/T7SEN). Attribution term: see NOTICE.

use super::*;
use mirra_core::exe_safety::{MAX_NAME_UNITS, PathRefusal};
use std::fs;
use tempfile::TempDir;

#[test]
fn accepts_plain_names() {
    for name in [
        "content/minecraft.exe",
        "gtfo/gtfo.exe",
        "win64\\game.exe",
        "overwatch.exe",
        "Bin/Game.EXE",
    ] {
        assert!(check_relative(name).is_ok(), "{name} should pass");
    }
    assert_eq!(
        check_relative("content/minecraft.exe").unwrap(),
        vec!["content".to_owned(), "minecraft.exe".to_owned()]
    );
}

#[test]
fn refuses_unsafe_names() {
    let long = format!("{}.exe", "a".repeat(MAX_NAME_UNITS - 3));
    assert_eq!(long.encode_utf16().count(), MAX_NAME_UNITS + 1);
    // A few of each kind; the core's own tests cover the rules in full.
    let cases = [
        "",
        "../x.exe",
        "C:\\x.exe",
        "x.exe/",
        "con.exe",
        "a\u{85}b.exe",
        "MIRRA-SELFTEST.EXE",
        "game.bat",
        ".exe",
        long.as_str(),
    ];
    for name in cases {
        assert!(check_relative(name).is_err(), "{name:?} should be refused");
    }
}

#[test]
fn reasons_come_from_the_core() {
    for (name, refusal) in [
        ("../x.exe", PathRefusal::DotSegment),
        ("C:\\x.exe", PathRefusal::ForbiddenChar(':')),
        ("\\x.exe", PathRefusal::Rooted),
        ("a\u{85}b.exe", PathRefusal::ControlChar),
        ("a/nul/b.exe", PathRefusal::DeviceName("nul".to_owned())),
    ] {
        assert_eq!(check_relative(name).unwrap_err(), refusal.to_string());
    }
    assert!(check_relative("game.bat").unwrap_err().contains(".exe"));
}

#[test]
fn every_reserved_name_is_refused() {
    for name in RESERVED {
        let err = check_relative(name).unwrap_err();
        assert!(err.contains("reserved"), "{name}: {err}");
        let upper = format!("bin/{}", name.to_uppercase());
        assert!(check_relative(&upper).is_err(), "{upper}");
    }
}

#[test]
fn agrees_with_the_core_on_usable_names() {
    // The spike must refuse exactly what the app refuses, whichever rule decides it.
    for name in [
        "content/minecraft.exe",
        "console.exe",
        "com10.exe",
        "game.bat",
        ".exe",
        "a/b./c.exe",
        "bin/Steam.exe",
        "con .exe",
        ">javaw.exe",
    ] {
        let exe = Executable {
            name: name.to_owned(),
            os: "win32".to_owned(),
            is_launcher: false,
        };
        assert_eq!(
            check_relative(name).is_ok(),
            exe_safety::is_usable(&exe),
            "{name}"
        );
    }
}

#[test]
fn app_id_rule() {
    assert!(is_app_id("1402418491272986635"));
    assert!(is_app_id("1"));
    assert!(is_app_id(&"9".repeat(20)));
    assert!(!is_app_id(""));
    assert!(!is_app_id(&"9".repeat(21)));
    assert!(!is_app_id("12a"));
    assert!(!is_app_id("-12"));
    assert!(!is_app_id("12\\..\\x"));
    assert!(!is_app_id("\u{661}\u{662}"));
}

#[test]
fn destination_joins_under_dev_root() {
    let tmp = TempDir::new().unwrap();
    let local = tmp.path();
    let dest = destination(local, "1402418491272986635", "content/minecraft.exe").unwrap();
    assert_eq!(
        dest,
        local
            .join("Mirra-dev")
            .join("data")
            .join("games")
            .join("1402418491272986635")
            .join("content")
            .join("minecraft.exe")
    );
    assert!(dest.starts_with(games_root(local).unwrap()));
}

#[test]
fn destination_refuses_bad_input() {
    let tmp = TempDir::new().unwrap();
    assert!(destination(tmp.path(), "12x", "game.exe").is_err());
    assert!(destination(tmp.path(), "12", "../game.exe").is_err());
    assert!(destination(Path::new("relative\\dir"), "12", "game.exe").is_err());
    assert!(games_root(Path::new("relative")).is_err());
}

#[test]
fn prepare_creates_folders_inside_root() {
    let tmp = TempDir::new().unwrap();
    let root = games_root(tmp.path()).unwrap();
    let dest = destination(tmp.path(), "356875221078245376", "win64/game.exe").unwrap();
    prepare_destination(&root, &dest).unwrap();
    assert!(dest.parent().unwrap().is_dir());
    assert!(!dest.exists());
}

#[test]
fn prepare_refuses_a_path_that_escapes() {
    let tmp = TempDir::new().unwrap();
    let root = games_root(tmp.path()).unwrap();
    let outside = tmp.path().join("outside");
    fs::create_dir_all(&outside).unwrap();
    let escaping = root
        .join("..")
        .join("..")
        .join("..")
        .join("outside")
        .join("new")
        .join("game.exe");
    let err = prepare_destination(&root, &escaping).unwrap_err();
    assert!(err.contains("outside the games root"), "{err}");
    assert!(is_empty(&outside));
    assert!(!root.exists());
}

#[test]
fn prepare_refuses_a_sibling_with_a_shared_prefix() {
    let tmp = TempDir::new().unwrap();
    let root = tmp.path().join("games");
    let sibling = tmp.path().join("games-evil").join("x").join("game.exe");
    let err = prepare_destination(&root, &sibling).unwrap_err();
    assert!(err.contains("outside the games root"), "{err}");
    assert!(!tmp.path().join("games-evil").exists());
    assert!(!root.exists());
}

#[test]
fn prepare_refuses_a_file_where_a_folder_goes() {
    let tmp = TempDir::new().unwrap();
    let root = games_root(tmp.path()).unwrap();
    fs::create_dir_all(&root).unwrap();
    fs::write(root.join("12"), b"x").unwrap();
    let dest = root.join("12").join("bin").join("game.exe");
    let err = prepare_destination(&root, &dest).unwrap_err();
    assert!(err.contains("is not a folder"), "{err}");
}

fn is_empty(folder: &Path) -> bool {
    fs::read_dir(folder).unwrap().next().is_none()
}

/// A junction needs no admin rights, unlike a directory symlink.
#[cfg(windows)]
fn make_junction(link: &Path, target: &Path) {
    let out = std::process::Command::new("cmd")
        .arg("/C")
        .arg("mklink")
        .arg("/J")
        .arg(link)
        .arg(target)
        .output()
        .unwrap();
    assert!(out.status.success(), "mklink /J failed: {out:?}");
    let meta = fs::symlink_metadata(link).unwrap();
    assert!(is_link_or_reparse(&meta));
}

#[cfg(windows)]
#[test]
fn prepare_refuses_a_junction_that_stays_inside_the_root() {
    // The canonical check alone would pass this one, so only the reparse check refuses it.
    let tmp = TempDir::new().unwrap();
    let root = games_root(tmp.path()).unwrap();
    let inner = root.join("inner");
    fs::create_dir_all(&inner).unwrap();
    let link = root.join("12");
    make_junction(&link, &inner);
    let dest = link.join("sub").join("game.exe");
    let err = prepare_destination(&root, &dest).unwrap_err();
    assert!(err.contains("link or a junction"), "{err}");
    assert!(is_empty(&inner));
    fs::remove_dir(&link).unwrap();
}

#[cfg(windows)]
#[test]
fn prepare_refuses_a_junction_out_of_the_root() {
    let tmp = TempDir::new().unwrap();
    let root = games_root(tmp.path()).unwrap();
    let outside = tmp.path().join("outside");
    fs::create_dir_all(root.join("12")).unwrap();
    fs::create_dir_all(&outside).unwrap();
    let link = root.join("12").join("bin");
    make_junction(&link, &outside);
    let dest = link.join("x").join("game.exe");
    let err = prepare_destination(&root, &dest).unwrap_err();
    assert!(err.contains("link or a junction"), "{err}");
    assert!(is_empty(&outside));
    fs::remove_dir(&link).unwrap();
}

#[cfg(windows)]
#[test]
fn prepare_refuses_a_directory_symlink() {
    let tmp = TempDir::new().unwrap();
    let root = games_root(tmp.path()).unwrap();
    let outside = tmp.path().join("outside");
    fs::create_dir_all(&root).unwrap();
    fs::create_dir_all(&outside).unwrap();
    let link = root.join("12");
    // Creating one needs admin rights or Developer Mode; without either there is nothing to test.
    if std::os::windows::fs::symlink_dir(&outside, &link).is_err() {
        return;
    }
    let err = prepare_destination(&root, &link.join("game.exe")).unwrap_err();
    assert!(err.contains("link or a junction"), "{err}");
    assert!(is_empty(&outside));
    fs::remove_dir(&link).unwrap();
}

#[test]
fn name_cap_counts_utf16_units() {
    // 98 emoji are 196 UTF-16 units; with ".exe" the name is exactly 200.
    let at_cap = format!("{}.exe", "\u{1F600}".repeat(98));
    assert_eq!(at_cap.encode_utf16().count(), MAX_NAME_UNITS);
    assert!(check_relative(&at_cap).is_ok());
    // One more emoji is 102 chars but 202 units, over the cap.
    let over = format!("{}.exe", "\u{1F600}".repeat(99));
    assert!(over.chars().count() < MAX_NAME_UNITS);
    assert!(check_relative(&over).unwrap_err().contains("UTF-16"));
}
