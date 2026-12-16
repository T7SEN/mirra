// SPDX-License-Identifier: GPL-3.0-or-later
// Mirra by T7SEN (https://github.com/T7SEN). Attribution term: see NOTICE.

use super::*;
use serde_json::json;
use std::io;

const MINECRAFT: &str = r#"{"id":"1402418491272986635","name":"Minecraft","executables":[{"is_launcher":false,"name":"content/minecraft.exe","os":"win32"},{"arguments":"net.minecraft.client.main.Main","is_launcher":false,"name":">javaw.exe","os":"win32"},{"is_launcher":false,"name":"minecraft/runtime/jre-x64/1.8.0_25/bin/javaw.exe","os":"win32"},{"arguments":"net.minecraft.client.main.Main","is_launcher":false,"name":">java","os":"darwin"},{"is_launcher":false,"name":"minecraft.windows.exe","os":"win32"}]}"#;

fn fixture_list() -> Vec<Value> {
    vec![
        serde_json::from_str(MINECRAFT).unwrap(),
        json!({"id": "356875221078245376", "name": "Overwatch", "executables": []}),
        json!({"id": "1", "name": "Portal", "executables": []}),
        json!({"id": "2", "name": "portal ", "executables": []}),
        json!({"id": "3", "name": "Portal 2", "executables": []}),
        json!({"id": "4", "name": "Minecraft Dungeons", "executables": []}),
    ]
}

#[test]
fn refuses_other_urls_before_any_request() {
    for url in [
        "https://example.com/api/applications/detectable",
        "http://discord.com/api/applications/detectable",
        "https://discord.com/api/applications/detectable?x=1",
        "https://cdn.discordapp.com/app-icons/1/2.png",
    ] {
        let err = fetch(url).unwrap_err();
        assert!(err.starts_with("refused:"), "{err}");
    }
}

#[test]
fn body_cap_fails_just_over_the_limit() {
    let over = io::repeat(b'x').take(BODY_CAP_BYTES + 1);
    assert!(read_capped(over, BODY_CAP_BYTES).is_err());
    let exact = io::repeat(b'x').take(BODY_CAP_BYTES);
    assert_eq!(
        read_capped(exact, BODY_CAP_BYTES).unwrap().len() as u64,
        BODY_CAP_BYTES
    );
}

#[test]
fn parse_needs_a_top_level_array() {
    assert_eq!(parse_list(b"[{\"id\":\"1\"}]").unwrap().len(), 1);
    assert!(parse_list(b"{\"id\":\"1\"}").is_err());
    assert!(parse_list(b"not json").is_err());
}

#[test]
fn resolves_exact_name() {
    let list = fixture_list();
    let entry = resolve(&list, "Overwatch", None).unwrap();
    assert_eq!(entry_id(entry), "356875221078245376");
}

#[test]
fn resolves_case_insensitive_and_trimmed() {
    let list = fixture_list();
    let entry = resolve(&list, "  mINECRAFT ", None).unwrap();
    assert_eq!(entry_id(entry), "1402418491272986635");
}

#[test]
fn ambiguous_name_asks_for_id() {
    let list = fixture_list();
    let err = resolve(&list, "portal", None).unwrap_err();
    assert_eq!(
        err,
        ResolveError::Ambiguous {
            query: "portal".to_owned(),
            matches: vec![
                ("1".to_owned(), "Portal".to_owned()),
                ("2".to_owned(), "portal".to_owned())
            ],
        }
    );
    assert!(err.to_string().contains("--id"));
    assert_eq!(entry_id(resolve(&list, "Portal", Some("2")).unwrap()), "2");
}

#[test]
fn id_must_also_match_the_name() {
    let list = fixture_list();
    let err = resolve(&list, "Portal", Some("3")).unwrap_err();
    assert!(matches!(err, ResolveError::IdMismatch { .. }));
    assert!(resolve(&list, "Portal", Some("999")).is_err());
}

#[test]
fn no_match_lists_similar_names() {
    let list = fixture_list();
    match resolve(&list, "craft", None).unwrap_err() {
        ResolveError::NoMatch { similar, .. } => assert_eq!(
            similar,
            vec![
                ("1402418491272986635".to_owned(), "Minecraft".to_owned()),
                ("4".to_owned(), "Minecraft Dungeons".to_owned())
            ]
        ),
        other => panic!("unexpected {other:?}"),
    }
    let many: Vec<Value> = (0..9)
        .map(|i| json!({"id": i.to_string(), "name": format!("Game {i}")}))
        .collect();
    match resolve(&many, "game", None).unwrap_err() {
        ResolveError::NoMatch { similar, .. } => assert_eq!(similar.len(), 5),
        other => panic!("unexpected {other:?}"),
    }
    assert_eq!(
        resolve(&list, "   ", None).unwrap_err(),
        ResolveError::EmptyQuery
    );
}

#[test]
fn picks_minecraft_content_exe() {
    let mut entry: Value = serde_json::from_str(MINECRAFT).unwrap();
    assert_eq!(pick_executable(&entry).unwrap(), "content/minecraft.exe");
    // The pick follows the core's sorted order, so Discord reordering the list changes nothing.
    entry["executables"].as_array_mut().unwrap().reverse();
    assert_eq!(pick_executable(&entry).unwrap(), "content/minecraft.exe");
}

#[test]
fn pick_keeps_discord_spelling() {
    let entry = json!({"id": "5", "name": "Fixture", "executables": [
        {"is_launcher": false, "name": "Win64\\Game.exe", "os": "win32"}
    ]});
    assert_eq!(pick_executable(&entry).unwrap(), "Win64\\Game.exe");
    assert_eq!(
        pick_named(&entry, "win64/game.exe").unwrap(),
        "Win64\\Game.exe"
    );
}

#[test]
fn skips_launcher_darwin_and_arguments_first() {
    let entry = json!({"id": "5", "name": "Fixture", "executables": [
        {"is_launcher": true, "name": "launcher.exe", "os": "win32"},
        {"is_launcher": false, "name": "game.exe", "os": "darwin"},
        {"arguments": "-x", "is_launcher": false, "name": "bin/game.exe", "os": "win32"},
        {"is_launcher": false, "name": "win64/game.exe", "os": "win32"}
    ]});
    assert_eq!(pick_executable(&entry).unwrap(), "win64/game.exe");
}

#[test]
fn reports_why_nothing_qualifies() {
    let entry = json!({"id": "6", "name": "Nothing", "executables": [
        {"is_launcher": true, "name": "launcher.exe", "os": "win32"},
        {"is_launcher": false, "name": "game", "os": "linux"},
        {"arguments": "-x", "is_launcher": false, "name": "a.exe", "os": "win32"},
        {"is_launcher": false, "name": "../escape.exe", "os": "win32"},
        {"is_launcher": false, "name": "steam.exe", "os": "win32"}
    ]});
    let reasons = pick_executable(&entry).unwrap_err();
    assert_eq!(reasons.len(), 5);
    assert!(reasons[0].contains("launcher"));
    assert!(reasons[1].contains("linux"));
    assert!(reasons[2].contains("arguments"));
    assert!(reasons[3].contains("\"..\""), "{}", reasons[3]);
    assert!(reasons[4].contains("reserved"));
    assert_eq!(
        pick_executable(&json!({"id": "7", "name": "Empty"})).unwrap_err(),
        vec!["the entry lists no executables".to_owned()]
    );
    let malformed = pick_executable(&json!({"id": "8", "executables": []})).unwrap_err();
    assert!(malformed[0].contains("malformed"), "{malformed:?}");
}

#[test]
fn null_arguments_count_as_none() {
    // The core reads `"arguments": null` as no arguments, and the pick agrees with it.
    let entry = json!({"id": "6", "name": "Null", "executables": [
        {"arguments": null, "is_launcher": false, "name": "a.exe", "os": "win32"}
    ]});
    assert_eq!(pick_executable(&entry).unwrap(), "a.exe");
}

#[test]
fn pick_named_finds_a_later_executable() {
    let entry: Value = serde_json::from_str(MINECRAFT).unwrap();
    assert_eq!(
        pick_named(
            &entry,
            "Minecraft\\Runtime\\jre-x64\\1.8.0_25\\bin\\javaw.exe"
        )
        .unwrap(),
        "minecraft/runtime/jre-x64/1.8.0_25/bin/javaw.exe"
    );
    assert_eq!(
        pick_named(&entry, "content/minecraft.exe").unwrap(),
        "content/minecraft.exe"
    );
}

#[test]
fn pick_named_refuses_unusable_and_unknown_names() {
    let entry: Value = serde_json::from_str(MINECRAFT).unwrap();
    let reasons = pick_named(&entry, ">javaw.exe").unwrap_err();
    assert!(reasons[0].contains("arguments"));
    let reasons = pick_named(&entry, "other.exe").unwrap_err();
    assert!(reasons[0].contains("no executable named"));
    assert_eq!(reasons.len(), 6);
}
