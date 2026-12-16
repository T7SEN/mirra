// SPDX-License-Identifier: GPL-3.0-or-later
// Mirra by T7SEN (https://github.com/T7SEN). Attribution term: see NOTICE.

//! REQ-STORE-02, field by field: a missing field, an unknown theme or a Library limit of 0 gives
//! that field its default and keeps the others; any other value that does not fit sets the file
//! aside.

use super::*;

/// Loads `json` as the settings file and checks it was read, not set aside or rewritten.
fn load_kept(json: &str) -> Result<Settings, Box<dyn Error>> {
    let fs = MemFs::new(base_time());
    fs.insert(settings_path(), json.as_bytes(), base_time());
    let loaded = load_settings(&fs)?;
    assert!(!fs.exists(bad_settings_path()), "{json} was set aside");
    assert!(fs.exists(settings_path()));
    assert_eq!(fs.write_count(), 0);
    Ok(loaded)
}

/// REQ-STORE-02: a file with only some fields, or with a field this version does not know, keeps
/// the defaults for everything it leaves out.
#[test]
fn partial_file_keeps_other_defaults() -> TestResult {
    let loaded = load_kept(r#"{"variety":{"count":3},"theme":"dusk"}"#)?;
    let expected = Settings {
        theme: ThemeChoice::Dusk,
        variety: RunConfig {
            count: 3,
            ..RunConfig::default()
        },
        ..Settings::default()
    };
    assert_eq!(loaded, expected);
    assert_eq!(loaded.variety.minutes, 1);
    assert_eq!(loaded.variety.gap_secs, 5);
    assert!(loaded.variety.skip_played);

    let loaded = load_kept(r#"{"onboarded":true,"a_later_field":[1,2,3]}"#)?;
    assert_eq!(
        loaded,
        Settings {
            onboarded: true,
            ..Settings::default()
        }
    );

    // A wrong type in a list or count sets the whole file aside, so no played game is lost.
    for damaged in [
        &br#"{"onboarded":"yes","baseline_games":41}"#[..],
        br#"{"played":[1,"2"],"baseline_games":41}"#,
        br#"{"library_max_minutes":"long","recent":[4]}"#,
    ] {
        let fs = MemFs::new(base_time());
        fs.insert(settings_path(), damaged, base_time());
        assert_eq!(load_settings(&fs)?, Settings::default());
        assert_eq!(fs.contents(bad_settings_path()), Some(damaged.to_vec()));
    }
    Ok(())
}

/// REQ-STORE-02: a theme this version does not know, or a value that is not a theme name, reads
/// as System, and every other field in the file is kept.
#[test]
fn unknown_theme_reads_as_system() -> TestResult {
    let others = Settings {
        onboarded: true,
        baseline_games: 41,
        played: vec![9, 8],
        library_max_minutes: 90,
        ..Settings::default()
    };
    for theme in [
        r#""neon""#,
        r#""Dusk""#,
        r#""""#,
        "5",
        "true",
        "null",
        r#"["dusk"]"#,
        r#"{"dusk":null}"#,
    ] {
        let json = format!(
            r#"{{"theme":{theme},"onboarded":true,"baseline_games":41,"played":[9,8],"library_max_minutes":90}}"#
        );
        assert_eq!(load_kept(&json)?, others, "theme {theme}");
    }

    let known = load_kept(r#"{"theme":"aurora","onboarded":true}"#)?;
    assert_eq!(known.theme, ThemeChoice::Aurora);
    assert!(known.onboarded);
    Ok(())
}

/// REQ-STORE-02: a Library limit of 0 reads as the default, because the stand-in would read it as
/// one minute, and every other field in the file is kept.
#[test]
fn zero_library_limit_reads_as_default() -> TestResult {
    let others = Settings {
        theme: ThemeChoice::Dusk,
        tracked_minutes: 67,
        recent: vec![4, 3, 2],
        ..Settings::default()
    };
    assert_eq!(others.library_max_minutes, 720);
    let loaded = load_kept(
        r#"{"library_max_minutes":0,"theme":"dusk","tracked_minutes":67,"recent":[4,3,2]}"#,
    )?;
    assert_eq!(loaded, others);

    for (limit, expected) in [("1", 1), ("4294967295", u32::MAX)] {
        let json = format!(r#"{{"library_max_minutes":{limit},"theme":"dusk"}}"#);
        let loaded = load_kept(&json)?;
        assert_eq!(loaded.library_max_minutes, expected);
        assert_eq!(loaded.theme, ThemeChoice::Dusk);
    }
    Ok(())
}

/// REQ-STORE-02: repeats in the pinned, recent and played lists are dropped on load, first copy
/// kept, and a recent list longer than five keeps its five newest, as `push_recent` would have.
#[test]
fn repeated_ids_are_dropped_on_load() -> TestResult {
    let loaded =
        load_kept(r#"{"pinned":[7,7,8],"recent":[1,2,1,3,4,5,6,7],"played":[10,11,10,12,11]}"#)?;
    assert_eq!(loaded.pinned, vec![7, 8]);
    assert_eq!(loaded.recent, vec![1, 2, 3, 4, 5]);
    assert_eq!(loaded.played, vec![10, 11, 12]);
    Ok(())
}
