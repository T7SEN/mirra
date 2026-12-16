// SPDX-License-Identifier: GPL-3.0-or-later
// Mirra by T7SEN (https://github.com/T7SEN). Attribution term: see NOTICE.

use super::*;
use tempfile::TempDir;

#[test]
fn quotes_like_the_windows_parser() {
    assert_eq!(quote_arg("plain"), "plain");
    assert_eq!(quote_arg(""), "\"\"");
    assert_eq!(quote_arg("Half-Life 2"), "\"Half-Life 2\"");
    assert_eq!(quote_arg("say \"hi\""), "\"say \\\"hi\\\"\"");
    assert_eq!(quote_arg("C:\\a b\\"), "\"C:\\a b\\\\\"");
    assert_eq!(quote_arg("C:\\no\\space"), "C:\\no\\space");
}

#[test]
fn command_line_has_title_and_minutes() {
    let line = command_line(Path::new("C:\\x y\\game.exe"), "Some Game", 2);
    assert_eq!(
        line,
        "\"C:\\x y\\game.exe\" --title \"Some Game\" --max-minutes 2"
    );
}

#[test]
fn install_writes_only_when_bytes_differ() {
    let tmp = TempDir::new().unwrap();
    let dest = tmp.path().join("game.exe");
    assert!(install(b"one", &dest).unwrap());
    assert!(!install(b"one", &dest).unwrap());
    assert!(install(b"two", &dest).unwrap());
    assert_eq!(fs::read(&dest).unwrap(), b"two");
    assert!(!tmp.path().join("game.exe.part").exists());
}

#[test]
fn install_replaces_a_stale_partial_file() {
    let tmp = TempDir::new().unwrap();
    let dest = tmp.path().join("game.exe");
    fs::write(tmp.path().join("game.exe.part"), b"stale").unwrap();
    assert!(install(b"one", &dest).unwrap());
    assert_eq!(fs::read(&dest).unwrap(), b"one");
    assert!(!tmp.path().join("game.exe.part").exists());
}

#[test]
fn install_refuses_a_folder_at_dest_or_the_partial_name() {
    let tmp = TempDir::new().unwrap();
    let dest = tmp.path().join("game.exe");
    fs::create_dir(&dest).unwrap();
    let err = install(b"one", &dest).unwrap_err();
    assert!(err.contains("not a regular file"), "{err}");

    let other = tmp.path().join("other.exe");
    fs::create_dir(tmp.path().join("other.exe.part")).unwrap();
    let err = install(b"one", &other).unwrap_err();
    assert!(err.contains("not a regular file"), "{err}");
    assert!(!other.exists());
}

/// A junction needs no admin rights, unlike a symlink.
#[cfg(windows)]
fn make_junction(link: &Path, target: &Path) {
    let out = Command::new("cmd")
        .arg("/C")
        .arg("mklink")
        .arg("/J")
        .arg(link)
        .arg(target)
        .output()
        .unwrap();
    assert!(out.status.success(), "mklink /J failed: {out:?}");
}

#[cfg(windows)]
#[test]
fn install_refuses_a_junction_at_dest() {
    let tmp = TempDir::new().unwrap();
    let target = tmp.path().join("target");
    fs::create_dir(&target).unwrap();
    let dest = tmp.path().join("game.exe");
    make_junction(&dest, &target);
    let err = install(b"one", &dest).unwrap_err();
    assert!(err.contains("link or a junction"), "{err}");
    assert!(fs::read_dir(&target).unwrap().next().is_none());
    fs::remove_dir(&dest).unwrap();
}

#[cfg(windows)]
#[test]
fn install_refuses_a_junction_at_the_partial_name() {
    let tmp = TempDir::new().unwrap();
    let target = tmp.path().join("target");
    fs::create_dir(&target).unwrap();
    let dest = tmp.path().join("game.exe");
    let partial = tmp.path().join("game.exe.part");
    make_junction(&partial, &target);
    let err = install(b"one", &dest).unwrap_err();
    assert!(err.contains("link or a junction"), "{err}");
    assert!(!dest.exists());
    assert!(fs::read_dir(&target).unwrap().next().is_none());
    fs::remove_dir(&partial).unwrap();
}

#[cfg(windows)]
#[test]
fn install_refuses_a_file_symlink_at_dest() {
    let tmp = TempDir::new().unwrap();
    let target = tmp.path().join("outside.exe");
    fs::write(&target, b"keep").unwrap();
    let dest = tmp.path().join("game.exe");
    // Creating one needs admin rights or Developer Mode; without either there is nothing to test.
    if std::os::windows::fs::symlink_file(&target, &dest).is_err() {
        return;
    }
    let err = install(b"one", &dest).unwrap_err();
    assert!(err.contains("link or a junction"), "{err}");
    assert_eq!(fs::read(&target).unwrap(), b"keep");
    fs::remove_file(&dest).unwrap();
}
