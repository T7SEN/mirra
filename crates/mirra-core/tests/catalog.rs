// SPDX-License-Identifier: GPL-3.0-or-later
// Mirra by T7SEN (https://github.com/T7SEN). Attribution term: see NOTICE.

mod common;

use std::path::Path;
use std::time::Duration;

use common::{
    FakeClock, FakeFetcher, MemFs, PanicFetcher, base_time, fs_with_games, hours, numbered_list,
    temp_name,
};
use mirra_core::catalog::{CACHE_BAD_PATH, CACHE_MAX_AGE, CACHE_PATH, bundled_games};
use mirra_core::{
    Executable, FetchError, Fs, Game, Notice, Source, load_catalog, parse_detectable,
};

const OVERWATCH: &str = r#"{"id":"356875221078245376","name":"Overwatch","executables":[{"is_launcher":false,"name":"overwatch.exe","os":"win32"}],"icon_hash":"d20f9f39f2eec584dcdbc7b206786124","aliases":[]}"#;

const SECOND: &str = r#"{"id":"444","name":"Second Game","executables":[{"is_launcher":false,"name":"bin/second.exe","os":"win32"}],"aliases":[]}"#;

const LAUNCHERS_ONLY: &str = r#"[
    {"id":"333","name":"Launcher","executables":[{"is_launcher":true,"name":"launcher.exe","os":"win32"}],"aliases":[]}
]"#;

const TEST_STAND_IN: &str = "mirra-selftest.exe";

fn cache_path() -> &'static Path {
    Path::new(CACHE_PATH)
}

fn discord_list() -> Vec<u8> {
    format!("[{OVERWATCH},{SECOND}]").into_bytes()
}

fn win_game(id: u64, name: &str, exe: &str) -> Game {
    Game {
        id,
        name: name.to_owned(),
        aliases: Vec::new(),
        icon_hash: None,
        executables: vec![Executable {
            name: exe.to_owned(),
            os: "win32".to_owned(),
            is_launcher: false,
        }],
    }
}

fn cached_games() -> Vec<Game> {
    vec![
        win_game(111, "Cached One", "one.exe"),
        win_game(222, "Cached Two", "bin/two.exe"),
    ]
}

fn encode(games: &[Game]) -> Result<Vec<u8>, postcard::Error> {
    postcard::to_allocvec(games)
}

/// The games the cache file holds now, or `None` when it is missing or does not decode.
fn cache_contents(fs: &MemFs) -> Option<Vec<Game>> {
    let bytes = fs.contents(cache_path())?;
    postcard::from_bytes(&bytes).ok()
}

/// A file system whose cache of `cached_games` was written `age` before the clock's now.
fn fs_with_cache(age: Duration) -> Result<(MemFs, Vec<u8>), postcard::Error> {
    fs_with_games(&cached_games(), age)
}

/// REQ-LIST-02: a cache younger than a day is used as it is, and the network is never read.
#[test]
fn fresh_cache_skips_network() {
    let (fs, bytes) = fs_with_cache(hours(1)).unwrap();
    let catalog = load_catalog(&fs, &PanicFetcher, &FakeClock::new(base_time()));

    assert_eq!(catalog.source, Source::Cache);
    assert_eq!(catalog.notice, None);
    assert_eq!(catalog.games, cached_games());
    assert_eq!(fs.contents(cache_path()), Some(bytes));
    assert_eq!(fs.write_count(), 0);
}

/// REQ-LIST-02: a stale cache is replaced by Discord's list, and kept when Discord fails.
#[test]
fn stale_cache_refreshes_from_discord() {
    let (fs, _) = fs_with_cache(hours(25)).unwrap();
    let fetcher = FakeFetcher::returning(&discord_list());
    let catalog = load_catalog(&fs, &fetcher, &FakeClock::new(base_time()));

    let fresh = parse_detectable(&discord_list()).unwrap();
    assert_eq!(catalog.source, Source::Discord);
    assert_eq!(catalog.notice, None);
    assert_eq!(catalog.games, fresh);
    assert_eq!(fetcher.calls(), 1);
    assert_eq!(cache_contents(&fs), Some(fresh.clone()));
    assert_eq!(fs.write_count(), 1);
    assert_eq!(fs.temp_names(), vec![temp_name(cache_path())]);
    assert!(
        !fs.exists(&temp_name(cache_path())),
        "temp file left behind"
    );
    assert_eq!(fs.modified(cache_path()), Some(base_time()));

    // Exactly a day old is already stale.
    let (fs, _) = fs_with_cache(CACHE_MAX_AGE).unwrap();
    let fetcher = FakeFetcher::returning(&discord_list());
    let catalog = load_catalog(&fs, &fetcher, &FakeClock::new(base_time()));
    assert_eq!(catalog.source, Source::Discord);
    assert_eq!(fetcher.calls(), 1);

    // A modified time in the future is stale, so a clock change cannot freeze the cache.
    let fs = MemFs::new(base_time());
    fs.insert(
        cache_path(),
        &encode(&cached_games()).unwrap(),
        base_time() + hours(1),
    );
    let fetcher = FakeFetcher::returning(&discord_list());
    let catalog = load_catalog(&fs, &fetcher, &FakeClock::new(base_time()));
    assert_eq!(catalog.source, Source::Discord);
    assert_eq!(catalog.games, fresh);
    assert_eq!(fetcher.calls(), 1);

    // A failed read keeps the copy in hand: an HTTP status says Discord answered with an error,
    // while a timeout or no connection says offline (D-019).
    let bundled = bundled_games().unwrap();
    for (error, notice) in [
        (FetchError::Http(503), Notice::DiscordError(503)),
        (FetchError::Timeout, Notice::Offline),
        (FetchError::Offline, Notice::Offline),
    ] {
        let (fs, bytes) = fs_with_cache(hours(25)).unwrap();
        let fetcher = FakeFetcher::new(vec![Err(error.clone())]);
        let catalog = load_catalog(&fs, &fetcher, &FakeClock::new(base_time()));
        assert_eq!(catalog.source, Source::Cache);
        assert_eq!(catalog.notice, Some(notice));
        assert_eq!(catalog.games, cached_games());
        assert_eq!(fs.contents(cache_path()), Some(bytes));
        assert_eq!(fs.write_count(), 0);

        let fs = MemFs::new(base_time());
        let fetcher = FakeFetcher::new(vec![Err(error)]);
        let catalog = load_catalog(&fs, &fetcher, &FakeClock::new(base_time()));
        assert_eq!(catalog.source, Source::Bundled);
        assert_eq!(catalog.notice, Some(notice));
        assert_eq!(catalog.games, bundled);
        assert_eq!(fs.write_count(), 0);
        assert!(fs.paths().is_empty());
    }

    // A failed cache write still shows Discord's list.
    let (fs, bytes) = fs_with_cache(hours(25)).unwrap();
    fs.set_fail_writes(true);
    let fetcher = FakeFetcher::returning(&discord_list());
    let catalog = load_catalog(&fs, &fetcher, &FakeClock::new(base_time()));
    assert_eq!(catalog.source, Source::Discord);
    assert_eq!(catalog.notice, None);
    assert_eq!(catalog.games, fresh);
    assert_eq!(fs.write_count(), 1);
    assert_eq!(fs.contents(cache_path()), Some(bytes));
}

/// REQ-LIST-02: with no cache and no network, the bundled snapshot fills the library.
#[test]
fn offline_first_run_uses_bundled() {
    let fs = MemFs::new(base_time());
    let fetcher = FakeFetcher::offline();
    let catalog = load_catalog(&fs, &fetcher, &FakeClock::new(base_time()));

    assert_eq!(catalog.source, Source::Bundled);
    assert_eq!(catalog.notice, Some(Notice::Offline));
    assert!(catalog.games.len() > 5_000, "{} games", catalog.games.len());
    assert_eq!(catalog.games, bundled_games().unwrap());
    assert_eq!(fetcher.calls(), 1);
    assert_eq!(fs.write_count(), 0);
    assert!(fs.paths().is_empty());
}

/// REQ-LIST-03: a list in a shape the parser does not know keeps the cache and flags the change.
#[test]
fn changed_schema_keeps_cache_and_flags_it() {
    for changed in [&br#"{"x":1}"#[..], b"<html>maintenance</html>"] {
        let (fs, bytes) = fs_with_cache(hours(25)).unwrap();
        let modified = fs.modified(cache_path());
        let fetcher = FakeFetcher::returning(changed);
        let catalog = load_catalog(&fs, &fetcher, &FakeClock::new(base_time()));

        assert_eq!(catalog.source, Source::Cache);
        assert_eq!(catalog.notice, Some(Notice::ListChanged));
        assert_eq!(catalog.games, cached_games());
        assert_eq!(fs.contents(cache_path()), Some(bytes));
        assert_eq!(fs.modified(cache_path()), modified);
        assert_eq!(fs.write_count(), 0);
    }

    // With no cache the snapshot is used, and the change is still flagged.
    let fs = MemFs::new(base_time());
    let fetcher = FakeFetcher::returning(br#"{"x":1}"#);
    let catalog = load_catalog(&fs, &fetcher, &FakeClock::new(base_time()));
    assert_eq!(catalog.source, Source::Bundled);
    assert_eq!(catalog.notice, Some(Notice::ListChanged));
    assert!(catalog.games.len() > 5_000);
    assert_eq!(fs.write_count(), 0);
    assert!(!fs.exists(cache_path()));
}

/// REQ-LIST-03: an empty list, or one with nothing launchable, never replaces a good cache.
#[test]
fn empty_discord_list_never_overwrites_cache() {
    let (fs, bytes) = fs_with_cache(hours(25)).unwrap();
    let fetcher = FakeFetcher::new(vec![
        Ok(b"[]".to_vec()),
        Ok(LAUNCHERS_ONLY.as_bytes().to_vec()),
    ]);
    let clock = FakeClock::new(base_time());

    for _ in 0..2 {
        let catalog = load_catalog(&fs, &fetcher, &clock);
        assert_eq!(catalog.source, Source::Cache);
        assert_eq!(catalog.notice, Some(Notice::ListChanged));
        assert_eq!(catalog.games, cached_games());
        assert_eq!(fs.contents(cache_path()), Some(bytes.clone()));
    }
    assert_eq!(fetcher.calls(), 2);
    assert_eq!(fs.write_count(), 0);
}

/// REQ-LIST-03: a cache that does not decode, or decodes to no valid games, is moved aside
/// unchanged; a valid cache keeps only the games that pass the parser's checks.
#[test]
fn corrupt_cache_is_renamed_aside() {
    let garbage = vec![0xFF; 16];
    let bad_path = Path::new(CACHE_BAD_PATH);

    // Even a fresh modified time does not make a damaged file usable. With no valid cache the
    // snapshot sets the floor (D-020), so Discord's list must hold at least half as many games.
    let floor = u64::try_from(bundled_games().unwrap().len().div_ceil(2)).unwrap();
    let big_list = numbered_list(1, floor);
    let fs = MemFs::new(base_time());
    fs.insert(cache_path(), &garbage, base_time() - hours(1));
    let fetcher = FakeFetcher::returning(&big_list);
    let catalog = load_catalog(&fs, &fetcher, &FakeClock::new(base_time()));
    assert_eq!(catalog.source, Source::Discord);
    assert_eq!(catalog.notice, None);
    assert_eq!(fs.contents(bad_path), Some(garbage.clone()));
    assert_eq!(
        cache_contents(&fs),
        Some(parse_detectable(&big_list).unwrap())
    );

    // Offline, the snapshot stands in, and the damaged file is still kept aside.
    let fs = MemFs::new(base_time());
    fs.insert(cache_path(), &garbage, base_time() - hours(25));
    let catalog = load_catalog(&fs, &FakeFetcher::offline(), &FakeClock::new(base_time()));
    assert_eq!(catalog.source, Source::Bundled);
    assert_eq!(catalog.notice, Some(Notice::Offline));
    assert!(catalog.games.len() > 5_000);
    assert_eq!(fs.contents(bad_path), Some(garbage));
    assert!(!fs.exists(cache_path()));

    // A well-formed but empty list counts as damaged too.
    let empty = encode(&[]).unwrap();
    let fs = MemFs::new(base_time());
    fs.insert(cache_path(), &empty, base_time() - hours(1));
    let catalog = load_catalog(&fs, &FakeFetcher::offline(), &FakeClock::new(base_time()));
    assert_eq!(catalog.source, Source::Bundled);
    assert_eq!(catalog.notice, Some(Notice::Offline));
    assert_eq!(fs.contents(bad_path), Some(empty));

    // A cache that decodes but holds only games the parser would refuse counts as damaged too.
    let mut no_id = win_game(0, "No Id", "noid.exe");
    no_id.icon_hash = Some("abc".to_owned());
    let mut launcher = win_game(555, "Launcher", "launcher.exe");
    launcher.executables[0].is_launcher = true;
    let invalid = vec![no_id, win_game(666, "   ", "blank.exe"), launcher];
    let (fs, bytes) = fs_with_games(&invalid, hours(1)).unwrap();
    let catalog = load_catalog(&fs, &FakeFetcher::offline(), &FakeClock::new(base_time()));
    assert_eq!(catalog.source, Source::Bundled);
    assert_eq!(catalog.notice, Some(Notice::Offline));
    assert_eq!(fs.contents(bad_path), Some(bytes));
    assert!(!fs.exists(cache_path()));

    // One bad game among good ones costs only that game, and a bad icon hash only the hash.
    let mut good = cached_games();
    good[0].icon_hash = Some("ABC-not-hex".to_owned());
    good[1].icon_hash = Some("a_0f9e".to_owned());
    let mut stored = good.clone();
    stored.insert(1, win_game(0, "No Id", "noid.exe"));
    stored.push(win_game(111, "Duplicate", "dup.exe"));
    let (fs, bytes) = fs_with_games(&stored, hours(1)).unwrap();
    let catalog = load_catalog(&fs, &PanicFetcher, &FakeClock::new(base_time()));
    good[0].icon_hash = None;
    assert_eq!(catalog.source, Source::Cache);
    assert_eq!(catalog.notice, None);
    assert_eq!(catalog.games, good);
    assert_eq!(fs.contents(cache_path()), Some(bytes));
    assert!(!fs.exists(bad_path));
    assert_eq!(fs.write_count(), 0);
}

/// REQ-LIST-03: a list less than half the size of the copy in hand keeps that copy and flags the
/// change; exactly half is accepted.
#[test]
fn shrunken_list_keeps_cache_and_flags_it() {
    let stale: Vec<Game> = parse_detectable(&numbered_list(100, 10)).unwrap();

    let (fs, bytes) = fs_with_games(&stale, hours(25)).unwrap();
    let fetcher = FakeFetcher::returning(&numbered_list(1, 4));
    let catalog = load_catalog(&fs, &fetcher, &FakeClock::new(base_time()));
    assert_eq!(catalog.source, Source::Cache);
    assert_eq!(catalog.notice, Some(Notice::ListChanged));
    assert_eq!(catalog.games, stale);
    assert_eq!(fs.contents(cache_path()), Some(bytes));
    assert_eq!(fs.write_count(), 0);

    let half = numbered_list(1, 5);
    let (fs, _) = fs_with_games(&stale, hours(25)).unwrap();
    let catalog = load_catalog(
        &fs,
        &FakeFetcher::returning(&half),
        &FakeClock::new(base_time()),
    );
    let fresh = parse_detectable(&half).unwrap();
    assert_eq!(catalog.source, Source::Discord);
    assert_eq!(catalog.notice, None);
    assert_eq!(catalog.games, fresh);
    assert_eq!(cache_contents(&fs), Some(fresh));
    assert_eq!(fs.write_count(), 1);

    // With no cache the snapshot is the copy in hand and sets the floor.
    let fs = MemFs::new(base_time());
    let fetcher = FakeFetcher::returning(&numbered_list(1, 3));
    let catalog = load_catalog(&fs, &fetcher, &FakeClock::new(base_time()));
    assert_eq!(catalog.source, Source::Bundled);
    assert_eq!(catalog.notice, Some(Notice::ListChanged));
    assert_eq!(catalog.games, bundled_games().unwrap());
    assert_eq!(fs.write_count(), 0);
    assert!(!fs.exists(cache_path()));
}

/// REQ-LIST-04: the bundled snapshot parses, and every game in it can be launched.
#[test]
fn bundled_snapshot_parses() {
    let games = bundled_games().unwrap();
    assert!(games.len() > 5_000, "only {} bundled games", games.len());
    for game in &games {
        assert!(game.id > 0, "game {:?} has id 0", game.name);
        assert!(
            mirra_core::pick_launch_executable(game).is_some(),
            "game {} has no usable executable",
            game.id
        );
    }
}

/// Guards the test stand-in name: if Discord ever lists it, a self-test would show as a game.
#[test]
fn test_name_not_in_detectable_list() {
    let games = bundled_games().unwrap();
    for game in &games {
        for exe in &game.executables {
            let file_name = exe.name.rsplit(['/', '\\']).next().unwrap_or(&exe.name);
            assert!(
                !file_name.eq_ignore_ascii_case(TEST_STAND_IN),
                "game {} lists {}",
                game.id,
                exe.name
            );
        }
    }
}
