// SPDX-License-Identifier: GPL-3.0-or-later
// Mirra by T7SEN (https://github.com/T7SEN). Attribution term: see NOTICE.

use std::fs;
use std::os::windows::fs::OpenOptionsExt;
use std::path::Path;
use std::process::{Command, Stdio};

use mirra_core::LaunchTarget;

use super::{Deleted, InstallError, STAND_IN, delete_games, install_stand_in};

type TestResult = Result<(), Box<dyn std::error::Error>>;

/// Only shares reading, so a rename or delete over the open file fails while it is held.
const FILE_SHARE_READ: u32 = 0x1;

/// The test stand-in name; no test copies anything under a real game's name.
const SELFTEST: &str = "mirra-selftest.exe";

fn target(rel_dir: &str) -> LaunchTarget {
    LaunchTarget {
        rel_dir: rel_dir.to_owned(),
        file_name: SELFTEST.to_owned(),
    }
}

/// A junction needs no admin rights, unlike a symbolic link.
fn junction(link: &Path, to: &Path) -> TestResult {
    let status = Command::new("cmd")
        .arg("/C")
        .arg("mklink")
        .arg("/J")
        .arg(link)
        .arg(to)
        .stdout(Stdio::null())
        .status()?;
    assert!(status.success(), "mklink /J failed: {status}");
    Ok(())
}

fn is_empty(dir: &Path) -> Result<bool, std::io::Error> {
    Ok(fs::read_dir(dir)?.next().is_none())
}

#[test]
fn embedded_stand_in_matches_build() -> TestResult {
    let built = fs::read(env!("MIRRA_STAND_IN_BUILT"))?;
    assert!(
        STAND_IN == built.as_slice(),
        "the embedded stand-in differs"
    );
    assert!(STAND_IN.len() <= 30_720, "{} bytes", STAND_IN.len());
    // The bytes must be the stand-in Mirra means to start, not just any file the build copied:
    // a 64-bit Windows GUI program, so no console window opens beside the game.
    let u16_at = |at: usize| -> Result<u16, String> {
        let bytes = STAND_IN.get(at..at + 2).ok_or(format!("no u16 at {at}"))?;
        Ok(u16::from_le_bytes([bytes[0], bytes[1]]))
    };
    assert!(STAND_IN.starts_with(b"MZ"), "no DOS header");
    let pe_bytes = STAND_IN.get(0x3C..0x40).ok_or("no PE offset")?;
    let pe = usize::try_from(u32::from_le_bytes([
        pe_bytes[0],
        pe_bytes[1],
        pe_bytes[2],
        pe_bytes[3],
    ]))?;
    assert_eq!(
        STAND_IN.get(pe..pe + 4),
        Some(&b"PE\0\0"[..]),
        "no PE signature"
    );
    assert_eq!(u16_at(pe + 4)?, 0x8664, "not x64");
    let optional = pe + 24;
    assert_eq!(u16_at(optional)?, 0x020B, "not PE32+");
    assert_eq!(u16_at(optional + 68)?, 2, "not the Windows GUI subsystem");
    Ok(())
}

#[test]
fn install_writes_then_reuses_matching_bytes() -> TestResult {
    let tmp = tempfile::tempdir()?;
    let games = tmp.path().join("games");
    fs::create_dir(&games)?;
    let bytes = b"MZ first copy";

    let dest = install_stand_in(&games, 42, &target(r"bin\x64"), bytes)?;
    let expected = fs::canonicalize(&games)?
        .join("42")
        .join("bin")
        .join("x64")
        .join(SELFTEST);
    assert_eq!(dest, expected);
    assert!(dest.is_absolute());
    assert_eq!(fs::read(&dest)?, bytes);

    // Held open with read sharing only, as Windows holds a running exe: a rewrite would fail,
    // so a second call that succeeds left the file alone.
    let held = fs::OpenOptions::new()
        .read(true)
        .share_mode(FILE_SHARE_READ)
        .open(&dest)?;
    let again = install_stand_in(&games, 42, &target(r"bin\x64"), bytes)?;
    assert_eq!(again, dest);
    drop(held);

    let folder = expected.parent().ok_or("no parent")?;
    assert_eq!(fs::read_dir(folder)?.count(), 1, "a temp file was left");
    Ok(())
}

#[test]
fn install_rewrites_when_bytes_differ() -> TestResult {
    let tmp = tempfile::tempdir()?;
    let games = tmp.path().join("games");
    fs::create_dir(&games)?;

    let dest = install_stand_in(&games, 7, &target(""), b"MZ old")?;
    // Same length, other bytes, so the size check alone cannot pass it.
    let dest2 = install_stand_in(&games, 7, &target(""), b"MZ new")?;
    assert_eq!(dest, dest2);
    assert_eq!(fs::read(&dest)?, b"MZ new");
    let dest3 = install_stand_in(&games, 7, &target(""), b"MZ longer copy")?;
    assert_eq!(fs::read(&dest3)?, b"MZ longer copy");

    // A temp file left by a failed write is replaced, not refused.
    let stale = dest.with_file_name(format!("{SELFTEST}.tmp"));
    fs::write(&stale, b"half")?;
    install_stand_in(&games, 7, &target(""), b"MZ again")?;
    assert_eq!(fs::read(&dest)?, b"MZ again");
    assert!(!stale.exists());
    Ok(())
}

#[test]
fn resolved_path_stays_in_games_root_on_disk() -> TestResult {
    let tmp = tempfile::tempdir()?;
    let games = tmp.path().join("games");
    let outside = tmp.path().join("outside");
    fs::create_dir(&games)?;
    fs::create_dir(&outside)?;

    // A junction at the game folder itself.
    junction(&games.join("100"), &outside)?;
    let first = install_stand_in(&games, 100, &target("bin"), b"MZ");
    assert!(matches!(first, Err(InstallError::Link(_))), "{first:?}");
    assert!(is_empty(&outside)?);

    // A junction deeper down, under a real game folder.
    fs::create_dir(games.join("200"))?;
    junction(&games.join("200").join("bin"), &outside)?;
    let deeper = install_stand_in(&games, 200, &target(r"bin\x64"), b"MZ");
    assert!(matches!(deeper, Err(InstallError::Link(_))), "{deeper:?}");
    assert!(is_empty(&outside)?);

    // A junction at the file name and at its temp file.
    fs::create_dir(games.join("300"))?;
    junction(&games.join("300").join(SELFTEST), &outside)?;
    let at_file = install_stand_in(&games, 300, &target(""), b"MZ");
    assert!(matches!(at_file, Err(InstallError::Link(_))), "{at_file:?}");
    fs::create_dir(games.join("400"))?;
    junction(&games.join("400").join(format!("{SELFTEST}.tmp")), &outside)?;
    let at_temp = install_stand_in(&games, 400, &target(""), b"MZ");
    assert!(matches!(at_temp, Err(InstallError::Link(_))), "{at_temp:?}");
    assert!(!games.join("400").join(SELFTEST).exists());
    assert!(is_empty(&outside)?);

    // A junction as the games root.
    let linked_root = tmp.path().join("linked-games");
    junction(&linked_root, &outside)?;
    let at_root = install_stand_in(&linked_root, 500, &target(""), b"MZ");
    assert!(matches!(at_root, Err(InstallError::Link(_))), "{at_root:?}");
    assert!(is_empty(&outside)?);

    // A hand-built target that tries to climb out never reaches the disk.
    let climb = install_stand_in(&games, 600, &target(r"..\..\outside"), b"MZ");
    assert!(matches!(climb, Err(InstallError::Unsafe)), "{climb:?}");
    assert!(!games.join("600").exists());
    assert!(is_empty(&outside)?);
    Ok(())
}

#[test]
fn install_refuses_file_where_folder_must_be() -> TestResult {
    let tmp = tempfile::tempdir()?;
    let games = tmp.path().join("games");
    fs::create_dir(&games)?;

    fs::write(games.join("11"), b"a file")?;
    let at_game = install_stand_in(&games, 11, &target("bin"), b"MZ");
    assert!(
        matches!(at_game, Err(InstallError::WrongKind(_))),
        "{at_game:?}"
    );

    fs::create_dir_all(games.join("12"))?;
    fs::write(games.join("12").join("bin"), b"a file")?;
    let deeper = install_stand_in(&games, 12, &target(r"bin\x64"), b"MZ");
    assert!(
        matches!(deeper, Err(InstallError::WrongKind(_))),
        "{deeper:?}"
    );

    // A folder where the stand-in goes.
    fs::create_dir_all(games.join("13").join(SELFTEST))?;
    let at_file = install_stand_in(&games, 13, &target(""), b"MZ");
    assert!(
        matches!(at_file, Err(InstallError::WrongKind(_))),
        "{at_file:?}"
    );

    let missing = install_stand_in(&tmp.path().join("nope"), 14, &target(""), b"MZ");
    assert!(
        matches!(missing, Err(InstallError::Io { .. })),
        "{missing:?}"
    );
    Ok(())
}

#[test]
fn delete_games_keeps_running_and_removes_the_rest() -> TestResult {
    let tmp = tempfile::tempdir()?;
    let games = tmp.path().join("games");
    let outside = tmp.path().join("outside");
    fs::create_dir(&games)?;
    fs::create_dir(&outside)?;
    fs::write(outside.join("keep-me.txt"), b"outside")?;

    install_stand_in(&games, 1, &target("bin"), b"MZ one")?;
    install_stand_in(&games, 2, &target(""), b"MZ two")?;
    install_stand_in(&games, 3, &target(""), b"MZ three")?;
    // A junction inside a game folder, and one standing as a game folder.
    junction(&games.join("3").join("inner"), &outside)?;
    junction(&games.join("4"), &outside)?;
    // Names Mirra never writes.
    fs::create_dir(games.join("notes"))?;
    fs::create_dir(games.join("+5"))?;
    fs::create_dir(games.join("007"))?;
    fs::write(games.join("99"), b"a numeric file")?;

    let done = delete_games(&games, &[2])?;
    assert_eq!(
        done,
        Deleted {
            removed: 3,
            kept: 1
        }
    );
    assert!(!games.join("1").exists());
    assert!(games.join("2").join(SELFTEST).is_file());
    assert!(fs::symlink_metadata(games.join("3")).is_err());
    assert!(fs::symlink_metadata(games.join("4")).is_err());
    assert_eq!(fs::read(outside.join("keep-me.txt"))?, b"outside");
    for left in ["notes", "+5", "007", "99"] {
        assert!(games.join(left).exists(), "{left} was removed");
    }

    assert_eq!(
        delete_games(&tmp.path().join("nope"), &[])?,
        Deleted::default()
    );
    Ok(())
}

#[test]
fn delete_games_refuses_a_linked_games_folder() -> TestResult {
    let tmp = tempfile::tempdir()?;
    let games = tmp.path().join("games");
    let elsewhere = tmp.path().join("elsewhere");
    fs::create_dir(&elsewhere)?;
    fs::create_dir(elsewhere.join("42"))?;
    junction(&games, &elsewhere)?;

    let result = delete_games(&games, &[]);
    assert!(matches!(result, Err(InstallError::Link(_))), "{result:?}");
    assert!(elsewhere.join("42").is_dir());

    let file_root = tmp.path().join("file-root");
    fs::write(&file_root, b"not a folder")?;
    let result = delete_games(&file_root, &[]);
    assert!(
        matches!(result, Err(InstallError::WrongKind(_))),
        "{result:?}"
    );
    assert_eq!(
        delete_games(&tmp.path().join("missing"), &[])?,
        Deleted::default()
    );
    Ok(())
}
