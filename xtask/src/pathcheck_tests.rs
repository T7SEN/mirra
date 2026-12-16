// SPDX-License-Identifier: GPL-3.0-or-later
// Mirra by T7SEN (https://github.com/T7SEN). Attribution term: see NOTICE.

use super::*;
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
    let cases = [
        "",
        "..\\x.exe",
        "../x.exe",
        "C:\\x.exe",
        "\\x.exe",
        "/x.exe",
        "x.exe\\",
        "x.exe/",
        "a//b.exe",
        "a/./b.exe",
        "a/../b.exe",
        "con.exe",
        "CON",
        "a/nul/b.exe",
        "COM1.txt.exe",
        "lpt9.exe",
        "com\u{b9}.exe",
        "con .exe",
        ">javaw.exe",
        "a:b.exe",
        "a<b.exe",
        "a|b.exe",
        "a?b.exe",
        "a*b.exe",
        "a\"b.exe",
        "a\u{1}b.exe",
        "a\u{7f}b.exe",
        "a\u{85}b.exe",
        "discord.exe",
        "MIRRA-SELFTEST.EXE",
        "bin/Steam.exe",
        "game.bat",
        "game",
        ".exe",
        "a/b./c.exe",
        "a/b /c.exe",
        "game.exe.",
        long.as_str(),
    ];
    for name in cases {
        assert!(check_relative(name).is_err(), "{name:?} should be refused");
    }
}

#[test]
fn device_rule_leaves_similar_names_alone() {
    for name in [
        "console.exe",
        "com10.exe",
        "lpt.exe",
        "nully/b.exe",
        "auxiliary.exe",
    ] {
        assert!(check_relative(name).is_ok(), "{name} should pass");
    }
}

#[test]
fn reserved_list_is_lowercase_and_complete() {
    assert_eq!(RESERVED.len(), 34);
    for name in RESERVED {
        assert_eq!(*name, name.to_lowercase());
        assert!(name.ends_with(".exe"));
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
