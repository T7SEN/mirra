// SPDX-License-Identifier: GPL-3.0-or-later
// Mirra by T7SEN (https://github.com/T7SEN). Attribution term: see NOTICE.

use super::*;
use serde_json::json;
use tempfile::TempDir;

/// Six entries, three of which survive the trim. Minecraft lists the same path twice in two
/// spellings, and its executables are out of order.
fn fixture() -> Value {
    json!([
        {"id": "10", "name": "Minecraft", "aliases": ["MC"], "icon_hash": "a_0f9e", "executables": [
            {"is_launcher": false, "name": "minecraft/runtime/bin/javaw.exe", "os": "win32"},
            {"arguments": "net.minecraft.client.main.Main", "is_launcher": false, "name": ">javaw.exe", "os": "win32"},
            {"is_launcher": false, "name": "content/minecraft.exe", "os": "win32"},
            {"is_launcher": false, "name": ">java", "os": "darwin"},
            {"is_launcher": false, "name": "minecraft.windows.exe", "os": "win32"},
            {"is_launcher": false, "name": "Content\\Minecraft.exe", "os": "win32"}
        ]},
        {"id": "9", "name": "Bad Icon", "icon_hash": "NOT-HEX", "executables": [
            {"is_launcher": false, "name": "bad/icon.exe", "os": "win32"}
        ]},
        {"id": "11", "name": "Needs Arguments", "executables": [
            {"arguments": "-x", "is_launcher": false, "name": "args.exe", "os": "win32"}
        ]},
        {"id": "12", "name": "Launcher Only", "executables": [
            {"is_launcher": true, "name": "launcher.exe", "os": "win32"}
        ]},
        {"id": "13", "name": "Reserved", "executables": [
            {"is_launcher": false, "name": "bin/steam.exe", "os": "win32"}
        ]},
        {"id": "14", "name": "Self Test", "executables": [
            {"is_launcher": false, "name": "selftest/game.exe", "os": "win32"}
        ]}
    ])
}

fn bytes(value: &Value) -> Vec<u8> {
    serde_json::to_vec(value).unwrap()
}

/// The same list in another order: entries reversed and rotated, each executable and alias list
/// reversed.
fn shuffled(value: &Value) -> Value {
    let mut entries = value.as_array().unwrap().clone();
    entries.reverse();
    entries.rotate_left(2);
    for entry in &mut entries {
        entry["executables"].as_array_mut().unwrap().reverse();
        if let Some(aliases) = entry.get_mut("aliases").and_then(Value::as_array_mut) {
            aliases.reverse();
        }
    }
    Value::Array(entries)
}

const EXPECTED_JSON: &str = concat!(
    r#"[{"id":"9","name":"Bad Icon","aliases":[],"executables":["#,
    r#"{"name":"bad/icon.exe","os":"win32","is_launcher":false}]},"#,
    r#"{"id":"10","name":"Minecraft","aliases":["MC"],"icon_hash":"a_0f9e","executables":["#,
    r#"{"name":"Content/Minecraft.exe","os":"win32","is_launcher":false},"#,
    r#"{"name":"minecraft.windows.exe","os":"win32","is_launcher":false},"#,
    r#"{"name":"minecraft/runtime/bin/javaw.exe","os":"win32","is_launcher":false}]},"#,
    r#"{"id":"14","name":"Self Test","aliases":[],"executables":["#,
    r#"{"name":"selftest/game.exe","os":"win32","is_launcher":false}]}]"#,
);

#[test]
fn json_round_trips_to_the_trimmed_games() {
    let input = bytes(&fixture());
    let snapshot = build(&input, 2).unwrap();
    let expected = trim(parse_detectable(&input).unwrap());
    assert_eq!(parse_detectable(&snapshot.json).unwrap(), expected);
    let ids: Vec<u64> = expected.iter().map(|game| game.id).collect();
    assert_eq!(ids, vec![9, 10, 14]);
    assert_eq!(snapshot.entries, 6);
    assert_eq!(snapshot.games, 3);
    assert_eq!(snapshot.executables, 5);
    assert_eq!(snapshot.selftest_hits, 0);
}

#[test]
fn output_ignores_entry_and_executable_order() {
    let original = build(&bytes(&fixture()), 2).unwrap();
    let reordered = build(&bytes(&shuffled(&fixture())), 2).unwrap();
    assert_eq!(original.json, reordered.json);
    assert_eq!(original.compressed, reordered.compressed);

    // Two entries share id 20. The shuffle swaps them and reverses the first one's executables,
    // so neither list order nor a plain text compare could pick the same winner both times.
    let mut entries = fixture().as_array().unwrap().clone();
    entries.insert(
        0,
        json!({"id": "20", "name": "Twin", "executables": [
            {"is_launcher": false, "name": "m/three.exe", "os": "win32"}
        ]}),
    );
    entries.insert(
        1,
        json!({"id": "20", "name": "Twin", "executables": [
            {"is_launcher": false, "name": "a/one.exe", "os": "win32"},
            {"is_launcher": false, "name": "z/two.exe", "os": "win32"}
        ]}),
    );
    entries.push(
        json!({"id": "21", "name": "Aliased", "aliases": ["Zeta", "alpha", "Zeta", "Alpha"],
        "executables": [{"is_launcher": false, "name": "aliased/game.exe", "os": "win32"}]}),
    );
    let extended = Value::Array(entries);
    let original = build(&bytes(&extended), 4).unwrap();
    let reordered = build(&bytes(&shuffled(&extended)), 4).unwrap();
    assert_eq!(original.games, 5);
    assert_eq!(original.json, reordered.json);
    assert_eq!(original.compressed, reordered.compressed);
    let text = String::from_utf8(original.json).unwrap();
    assert!(
        text.contains(concat!(
            r#"{"id":"20","name":"Twin","aliases":[],"executables":["#,
            r#"{"name":"a/one.exe","os":"win32","is_launcher":false},"#,
            r#"{"name":"z/two.exe","os":"win32","is_launcher":false}]}"#,
        )),
        "{text}"
    );
    assert!(
        text.contains(r#""name":"Aliased","aliases":["Alpha","Zeta","alpha"],"#),
        "{text}"
    );
}

#[test]
fn keys_follow_discord_order_and_skip_a_missing_icon() {
    let snapshot = build(&bytes(&fixture()), 2).unwrap();
    assert_eq!(String::from_utf8(snapshot.json).unwrap(), EXPECTED_JSON);
}

#[test]
fn refuses_fewer_games_than_the_floor() {
    assert_eq!(MIN_GAMES, 5_000);
    let input = bytes(&fixture());
    let err = build(&input, 3).unwrap_err();
    assert!(err.contains("not more than 3"), "{err}");
    assert!(build(&input, 4).is_err());
    assert!(build(&input, 2).is_ok());
    assert!(check(&[], 0).is_err());
    assert!(check(&[], MIN_GAMES).is_err());
    assert!(build(b"{}", 0).is_err());
    assert!(build(b"[]", 0).is_err());
    assert!(build(b"not json", 0).is_err());
}

#[test]
fn refuses_a_selftest_executable() {
    let game = Game {
        id: 1,
        name: "Planted".to_owned(),
        aliases: Vec::new(),
        icon_hash: None,
        executables: vec![Executable {
            name: "bin\\Mirra-SelfTest.exe".to_owned(),
            os: "win32".to_owned(),
            is_launcher: false,
        }],
    };
    let err = check(&[game], 0).unwrap_err();
    assert!(err.contains(SELFTEST_NAME), "{err}");

    // A raw hit in any folder, case or os fails the build, though the trim would drop it.
    let mut planted = fixture();
    planted[5]["executables"]
        .as_array_mut()
        .unwrap()
        .push(json!({"is_launcher": false, "name": "Tools/MIRRA-SELFTEST.EXE", "os": "win32"}));
    let one = bytes(&planted);
    let err = build(&one, 0).unwrap_err();
    assert!(err.contains("1 executable in the list"), "{err}");
    assert!(err.contains(SELFTEST_NAME), "{err}");
    assert!(check(&trim(parse_detectable(&one).unwrap()), 0).is_ok());
    planted[2]["executables"]
        .as_array_mut()
        .unwrap()
        .push(json!({"is_launcher": false, "name": "mac\\Mirra-SelfTest.exe", "os": "darwin"}));
    let err = build(&bytes(&planted), 0).unwrap_err();
    assert!(err.contains("2 executables in the list"), "{err}");
    assert_eq!(selftest_hits(planted.as_array().unwrap()), 2);
    assert!(is_selftest_name("MIRRA-SELFTEST.EXE"));
    assert!(is_selftest_name("a/b/mirra-selftest.exe"));
    assert!(!is_selftest_name("mirra-selftest.exe.bak"));
    assert!(!is_selftest_name("not-mirra-selftest.exe"));
}

#[test]
fn compression_round_trips() {
    let snapshot = build(&bytes(&fixture()), 2).unwrap();
    let restored = zstd::decode_all(snapshot.compressed.as_slice()).unwrap();
    assert_eq!(restored, snapshot.json);
}

#[test]
fn write_replaces_the_file_through_a_temp() {
    let tmp = TempDir::new().unwrap();
    let path = tmp.path().join("assets").join("gamelist.json.zst");
    write_atomic(&path, b"first").unwrap();
    write_atomic(&path, b"second").unwrap();
    assert_eq!(fs::read(&path).unwrap(), b"second");
    let names: Vec<_> = fs::read_dir(path.parent().unwrap())
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect();
    assert_eq!(names, vec![std::ffi::OsString::from("gamelist.json.zst")]);
}

#[test]
fn output_path_is_under_core_assets() {
    let root = Path::new("C:\\repo");
    assert_eq!(
        output_path(root),
        root.join("crates\\mirra-core\\assets\\gamelist.json.zst")
    );
}
