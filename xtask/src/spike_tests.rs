// SPDX-License-Identifier: GPL-3.0-or-later
// Mirra by T7SEN (https://github.com/T7SEN). Attribution term: see NOTICE.

use super::*;
use serde_json::json;
use tempfile::TempDir;

fn strings(args: &[&str]) -> Vec<String> {
    args.iter().map(|s| (*s).to_owned()).collect()
}

#[test]
fn parses_defaults() {
    let args = parse_args(&strings(&["--game", "Overwatch"])).unwrap();
    assert_eq!(
        args,
        SpikeArgs {
            game: "Overwatch".to_owned(),
            id: None,
            exe: None,
            minutes: 2,
            dry_run: false,
        }
    );
}

#[test]
fn parses_every_flag() {
    let args = parse_args(&strings(&[
        "--dry-run",
        "--minutes",
        "10",
        "--id",
        "356875221078245376",
        "--game",
        "Overwatch",
    ]))
    .unwrap();
    assert_eq!(args.minutes, 10);
    assert_eq!(args.id.as_deref(), Some("356875221078245376"));
    assert!(args.dry_run);
}

#[test]
fn minutes_must_be_1_to_10() {
    for good in ["1", "5", "10", "01"] {
        assert!(
            parse_args(&strings(&["--game", "x", "--minutes", good])).is_ok(),
            "{good}"
        );
    }
    for bad in ["0", "11", "-1", "+5", "2.5", "", "abc", "100", " 2"] {
        assert!(
            parse_args(&strings(&["--game", "x", "--minutes", bad])).is_err(),
            "{bad:?}"
        );
    }
}

#[test]
fn refuses_bad_arguments() {
    for args in [
        vec![],
        vec!["--game"],
        vec!["--game", "  "],
        vec!["--game", "a", "--game", "b"],
        vec!["--game", "a", "--dry-run", "--dry-run"],
        vec!["--game", "a", "--id", "12x"],
        vec!["--game", "a", "--minutes"],
        vec!["--game", "a", "--exe", " "],
        vec!["--game", "a", "--exe", "x.exe", "--exe", "y.exe"],
        vec!["--game", "a", "--verbose"],
        vec!["Overwatch"],
    ] {
        assert!(parse_args(&strings(&args)).is_err(), "{args:?}");
    }
}

#[test]
fn plan_resolves_picks_and_joins() {
    let tmp = TempDir::new().unwrap();
    let entries = vec![
        json!({"id": "1402418491272986635", "name": "Minecraft", "executables": [
            {"is_launcher": false, "name": "content/minecraft.exe", "os": "win32"}
        ]}),
    ];
    let args = parse_args(&strings(&["--game", "minecraft", "--dry-run"])).unwrap();
    let plan = plan(&entries, &args, tmp.path()).unwrap();
    assert_eq!(plan.id, "1402418491272986635");
    assert_eq!(plan.name, "Minecraft");
    assert_eq!(plan.executable, "content/minecraft.exe");
    assert_eq!(
        plan.dest,
        tmp.path()
            .join("Mirra-dev\\data\\games\\1402418491272986635\\content\\minecraft.exe")
    );
    assert!(!tmp.path().join("Mirra-dev").exists());
}

#[test]
fn plan_refuses_a_bad_entry_id() {
    let tmp = TempDir::new().unwrap();
    let entries = vec![json!({"id": "..\\..", "name": "Bad", "executables": [
        {"is_launcher": false, "name": "bad.exe", "os": "win32"}
    ]})];
    let args = parse_args(&strings(&["--game", "Bad"])).unwrap();
    assert!(plan(&entries, &args, tmp.path()).is_err());
}

#[test]
fn plan_explains_when_nothing_qualifies() {
    let tmp = TempDir::new().unwrap();
    let entries = vec![json!({"id": "9", "name": "Launcher Only", "executables": [
        {"is_launcher": true, "name": "launcher.exe", "os": "win32"}
    ]})];
    let args = parse_args(&strings(&["--game", "Launcher Only"])).unwrap();
    let err = plan(&entries, &args, tmp.path()).unwrap_err();
    assert!(err.contains("launcher"), "{err}");
}

#[test]
fn plan_uses_the_named_executable() {
    let tmp = TempDir::new().unwrap();
    let entries = vec![
        json!({"id": "1402418491272986635", "name": "Minecraft", "executables": [
            {"is_launcher": false, "name": "minecraft/runtime/bin/javaw.exe", "os": "win32"},
            {"is_launcher": false, "name": "content/minecraft.exe", "os": "win32"}
        ]}),
    ];
    let args = parse_args(&strings(&[
        "--game",
        "Minecraft",
        "--exe",
        "content/minecraft.exe",
    ]))
    .unwrap();
    assert_eq!(args.exe.as_deref(), Some("content/minecraft.exe"));
    let plan = plan(&entries, &args, tmp.path()).unwrap();
    assert_eq!(plan.executable, "content/minecraft.exe");
    assert!(plan.dest.ends_with("content\\minecraft.exe"));
}
