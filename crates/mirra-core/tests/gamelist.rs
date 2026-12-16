// SPDX-License-Identifier: GPL-3.0-or-later
// Mirra by T7SEN (https://github.com/T7SEN). Attribution term: see NOTICE.

use mirra_core::gamelist::{ListError, is_valid_icon_hash, parse_detectable, parse_entry};
use mirra_core::{Executable, Game};
use serde_json::{Value, json};

const OVERWATCH: &str = r#"{"id":"356875221078245376","name":"Overwatch","executables":[{"is_launcher":false,"name":"overwatch.exe","os":"win32"}],"icon_hash":"d20f9f39f2eec584dcdbc7b206786124","aliases":[]}"#;

fn good(id: &str, name: &str) -> Value {
    json!({
        "id": id,
        "name": name,
        "executables": [{"is_launcher": false, "name": "game.exe", "os": "win32"}],
        "aliases": [],
    })
}

fn parse_value(value: &Value) -> Result<Vec<Game>, ListError> {
    parse_detectable(value.to_string().as_bytes())
}

fn ids(games: &[Game]) -> Vec<u64> {
    games.iter().map(|g| g.id).collect()
}

/// REQ-LIST-01: a real entry keeps its id, executables and icon hash.
#[test]
fn parses_real_entry() {
    let list = format!("[{OVERWATCH}]");
    let games = parse_detectable(list.as_bytes()).unwrap();
    assert_eq!(games.len(), 1);
    let game = &games[0];
    assert_eq!(game.id, 356_875_221_078_245_376);
    assert_eq!(game.name, "Overwatch");
    assert!(game.aliases.is_empty());
    assert_eq!(
        game.icon_hash.as_deref(),
        Some("d20f9f39f2eec584dcdbc7b206786124")
    );
    assert_eq!(
        game.executables,
        vec![Executable {
            name: "overwatch.exe".to_owned(),
            os: "win32".to_owned(),
            is_launcher: false,
        }]
    );

    // Aliases keep their strings and skip the rest; a missing `is_launcher` means false.
    let entry = json!({
        "id": "12",
        "name": "  Spaced name ",
        "aliases": ["One", 2, null, "Two"],
        "executables": [{"name": "a.exe", "os": "win32"}],
    });
    let game = parse_entry(&entry).unwrap();
    assert_eq!(game.name, "  Spaced name ");
    assert_eq!(game.aliases, vec!["One".to_owned(), "Two".to_owned()]);
    assert!(!game.executables[0].is_launcher);
    assert_eq!(game.icon_hash, None);
}

/// REQ-LIST-01: malformed entries are skipped one by one; the good ones stay.
#[test]
fn skips_malformed_entries() {
    let list = json!([
        good("1", "First"),
        {"id": 2, "name": "Numeric id", "executables": [{"name": "a.exe", "os": "win32"}]},
        {"id": "3", "executables": [{"name": "a.exe", "os": "win32"}]},
        {"id": "4", "name": "Not an array", "executables": {"name": "a.exe", "os": "win32"}},
        "not an object",
        42,
        null,
        {"id": "", "name": "Empty id", "executables": [{"name": "a.exe", "os": "win32"}]},
        {"id": "0", "name": "Zero id", "executables": [{"name": "a.exe", "os": "win32"}]},
        {"id": "+7", "name": "Signed id", "executables": [{"name": "a.exe", "os": "win32"}]},
        {"id": "99999999999999999999", "name": "Too big", "executables": [{"name": "a.exe", "os": "win32"}]},
        {"id": "8", "name": "   ", "executables": [{"name": "a.exe", "os": "win32"}]},
        {"id": "9", "name": 9, "executables": [{"name": "a.exe", "os": "win32"}]},
        good("10", "Tenth"),
        good("1", "Duplicate of first"),
    ]);
    let games = parse_value(&list).unwrap();
    assert_eq!(ids(&games), vec![1, 10]);
    // A repeated id gives one game, picked by content rather than position (see
    // duplicate_id_pick_ignores_entry_order): "Duplicate of first" sorts before "First".
    assert_eq!(games[0].name, "Duplicate of first");

    assert_eq!(parse_entry(&json!({"id": 2, "name": "x"})), None);
    assert_eq!(parse_entry(&json!("text")), None);

    // A bad executable is dropped on its own, not with its entry.
    let entry = json!({
        "id": "11",
        "name": "Mixed",
        "executables": [
            {"name": 5, "os": "win32"},
            {"name": "b.exe"},
            {"name": "c.exe", "os": "win32", "is_launcher": "no"},
            "d.exe",
            {"name": "e.exe", "os": "win32", "is_launcher": true},
            {"name": "f.exe", "os": "win32"},
        ],
    });
    let game = parse_entry(&entry).unwrap();
    let names: Vec<&str> = game.executables.iter().map(|e| e.name.as_str()).collect();
    assert_eq!(names, vec!["e.exe", "f.exe"]);

    // Missing or null executables leave the entry valid but without a launch target.
    let bare = parse_entry(&json!({"id": "12", "name": "Bare", "executables": null})).unwrap();
    assert!(bare.executables.is_empty());
    assert!(parse_entry(&json!({"id": "13", "name": "Bare"})).is_some());
}

/// REQ-LIST-01: a top level that is not an array is refused.
#[test]
fn rejects_non_array() {
    assert_eq!(parse_detectable(br#"{"x":1}"#), Err(ListError::NotArray));
    assert_eq!(parse_detectable(b"\"text\""), Err(ListError::NotArray));
    assert_eq!(parse_detectable(b"null"), Err(ListError::NotArray));
}

/// REQ-LIST-01: bytes that are not JSON are refused.
#[test]
fn rejects_garbage() {
    let html = b"<!DOCTYPE html><html><body>Service unavailable</body></html>";
    assert_eq!(parse_detectable(html), Err(ListError::NotJson));
    assert_eq!(parse_detectable(b""), Err(ListError::NotJson));
    assert_eq!(parse_detectable(b"[{\"id\":"), Err(ListError::NotJson));
}

/// REQ-LIST-01: a list with nothing to launch is an error, never an empty library.
#[test]
fn empty_list_is_error() {
    assert_eq!(parse_detectable(b"[]"), Err(ListError::NoLaunchableGames));
    let unusable = json!([
        {"id": "1", "name": "Launcher only", "executables": [{"name": "l.exe", "os": "win32", "is_launcher": true}]},
        {"id": "2", "name": "Mac only", "executables": [{"name": "game", "os": "darwin", "is_launcher": false}]},
        {"id": "3", "name": "No executables"},
        {"id": "4", "name": "Unsafe", "executables": [{"name": "../x.exe", "os": "win32"}]},
        "junk",
    ]);
    assert_eq!(parse_value(&unusable), Err(ListError::NoLaunchableGames));
}

/// REQ-LIST-01: two entries with one id give the same game whichever comes first, and however
/// their executables and aliases are ordered.
#[test]
fn duplicate_id_pick_ignores_entry_order() {
    let exe = |name: &str| json!({"is_launcher": false, "name": name, "os": "win32"});
    // Id 30 differs only in aliases. Sorted, ["A", "B"] comes before ["A", "C"]; as written,
    // ["B", "A"] would lose to it.
    let alias_win =
        json!({"id": "30", "name": "Twin", "aliases": ["B", "A"], "executables": [exe("t.exe")]});
    let alias_lose =
        json!({"id": "30", "name": "Twin", "aliases": ["A", "C"], "executables": [exe("t.exe")]});
    // Id 31 differs only in executables. Sorted, a/one.exe comes before m/three.exe; as written,
    // z/two.exe would lose to it.
    let exe_win =
        json!({"id": "31", "name": "Pair", "executables": [exe("z/two.exe"), exe("a/one.exe")]});
    let exe_lose = json!({"id": "31", "name": "Pair", "executables": [exe("m/three.exe")]});

    let first = parse_value(&json!([alias_lose, alias_win, exe_lose, exe_win])).unwrap();
    let second = parse_value(&json!([exe_win, exe_lose, alias_win, alias_lose])).unwrap();
    for games in [&first, &second] {
        assert_eq!(games.len(), 2);
        let twin = games.iter().find(|g| g.id == 30).unwrap();
        assert_eq!(twin.aliases, vec!["B", "A"]);
        let pair = games.iter().find(|g| g.id == 31).unwrap();
        assert_eq!(pair.executables.len(), 2);
    }
    // Each id keeps the place where it first appears.
    assert_eq!(ids(&first), vec![30, 31]);
    assert_eq!(ids(&second), vec![31, 30]);
}

/// REQ-LIST-05: executables with an `arguments` field are skipped in v1.
#[test]
fn skips_executables_with_arguments() {
    let list = json!([
        {
            "id": "1",
            "name": "Arguments only",
            "executables": [{"name": "game.exe", "os": "win32", "is_launcher": false, "arguments": "-mode"}],
        },
        {
            "id": "2",
            "name": "Arguments and plain",
            "executables": [
                {"name": "game.exe", "os": "win32", "is_launcher": false, "arguments": "-mode"},
                {"name": "plain.exe", "os": "win32", "is_launcher": false},
            ],
        },
        {
            "id": "3",
            "name": "Null arguments",
            "executables": [{"name": "nullargs.exe", "os": "win32", "arguments": null}],
        },
    ]);
    let games = parse_value(&list).unwrap();
    assert_eq!(ids(&games), vec![2, 3]);
    let names: Vec<&str> = games[0]
        .executables
        .iter()
        .map(|e| e.name.as_str())
        .collect();
    assert_eq!(names, vec!["plain.exe"]);
    assert_eq!(games[1].executables.len(), 1);
}

/// REQ-ICON-01: icon hashes match `^(a_)?[0-9a-f]{1,64}$`; a bad one is dropped, not the game.
#[test]
fn icon_hash_validation() {
    for hash in [
        "d20f9f39f2eec584dcdbc7b206786124",
        "a_d20f9f39f2eec584dcdbc7b206786124",
        "0",
        "a",
        "a_0",
        &"f".repeat(64),
        &format!("a_{}", "0".repeat(64)),
    ] {
        assert!(is_valid_icon_hash(hash), "refused {hash:?}");
    }
    for hash in [
        "D20F9F39F2EEC584DCDBC7B206786124",
        "a_ABC",
        "A_abc",
        &"f".repeat(65),
        &format!("a_{}", "0".repeat(65)),
        "",
        "a_",
        "a_a_1",
        "../../etc/passwd",
        "abc/def",
        "abc.png",
        "abg",
        " abc",
    ] {
        assert!(!is_valid_icon_hash(hash), "accepted {hash:?}");
    }

    let entry = json!({
        "id": "5",
        "name": "Bad hash",
        "icon_hash": "../icon",
        "executables": [{"name": "game.exe", "os": "win32"}],
    });
    let game = parse_entry(&entry).unwrap();
    assert_eq!(game.icon_hash, None);
    let numeric = json!({"id": "6", "name": "Numeric hash", "icon_hash": 123});
    assert_eq!(parse_entry(&numeric).unwrap().icon_hash, None);
}
