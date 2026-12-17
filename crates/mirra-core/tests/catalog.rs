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
    refresh_catalog,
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

/// REQ-LIST-02: a refresh asks Discord even while the cache is fresh, and keeps the cache when
/// Discord fails.
#[test]
fn refresh_asks_discord_even_with_a_fresh_cache() {
    let (fs, _) = fs_with_cache(hours(1)).unwrap();
    let fetcher = FakeFetcher::returning(&discord_list());
    let catalog = refresh_catalog(&fs, &fetcher);
    let fresh = parse_detectable(&discord_list()).unwrap();
    assert_eq!(catalog.source, Source::Discord);
    assert_eq!(catalog.games, fresh);
    assert_eq!(fetcher.calls(), 1);
    assert_eq!(cache_contents(&fs), Some(fresh));

    let (fs, bytes) = fs_with_cache(hours(1)).unwrap();
    let catalog = refresh_catalog(&fs, &FakeFetcher::offline());
    assert_eq!(catalog.source, Source::Cache);
    assert_eq!(catalog.notice, Some(Notice::Offline));
    assert_eq!(catalog.games, cached_games());
    assert_eq!(fs.contents(cache_path()), Some(bytes));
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
    // while a timeout or no connection says offline (D-019), and a body past the size cap says
    // the list changed (D-023).
    let bundled = bundled_games().unwrap();
    for (error, notice) in [
        (FetchError::Http(503), Notice::DiscordError(503)),
        (FetchError::Timeout, Notice::Offline),
        (FetchError::Offline, Notice::Offline),
        (FetchError::TooLarge, Notice::ListChanged),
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

#[path = "catalog/guards.rs"]
mod guards;
