// SPDX-License-Identifier: GPL-3.0-or-later
// Mirra by T7SEN (https://github.com/T7SEN). Attribution term: see NOTICE.

//! Picks the game list to show: a fresh cache, then Discord, then a stale cache, then the
//! snapshot built into the binary. Bad data from Discord, a list much shorter than the one in
//! hand, or a damaged cache never replaces a good list, and every fallback carries a notice
//! saying why.

use std::collections::HashSet;
use std::path::Path;
use std::time::Duration;

use crate::exe_safety::pick_launch_executable;
use crate::gamelist::{ListError, is_valid_icon_hash, parse_detectable};
use crate::model::Game;
use crate::traits::{Clock, FetchError, Fetcher, Fs};

/// Relative to the data root.
pub const CACHE_PATH: &str = "cache/games.postcard";
pub const CACHE_BAD_PATH: &str = "cache/games.bad.postcard";
pub const CACHE_MAX_AGE: Duration = Duration::from_secs(24 * 60 * 60);

const BUNDLED_SNAPSHOT: &[u8] = include_bytes!("../assets/gamelist.json.zst");

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    Cache,
    Discord,
    Bundled,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Notice {
    /// No connection, or Discord did not answer in time.
    Offline,
    /// Discord answered with this HTTP error status, so the user is online (D-019).
    DiscordError(u16),
    ListChanged,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Catalog {
    pub games: Vec<Game>,
    pub source: Source,
    pub notice: Option<Notice>,
}

/// Cache younger than a day, then Discord, then the copy in hand. Never fails.
pub fn load_catalog(fs: &dyn Fs, fetcher: &dyn Fetcher, clock: &dyn Clock) -> Catalog {
    load(fs, fetcher, Some(clock))
}

/// Discord whatever the cache's age, then the copy in hand, for a refresh the user asks for.
/// The same checks guard the cache as in `load_catalog`. Never fails.
pub fn refresh_catalog(fs: &dyn Fs, fetcher: &dyn Fetcher) -> Catalog {
    load(fs, fetcher, None)
}

/// With a clock, a fresh cache is used without asking Discord.
fn load(fs: &dyn Fs, fetcher: &dyn Fetcher, fresh_after: Option<&dyn Clock>) -> Catalog {
    let cache_path = Path::new(CACHE_PATH);
    let cached = match read_cache(fs, cache_path) {
        Some(games) if fresh_after.is_some_and(|clock| is_fresh(fs, clock, cache_path)) => {
            return Catalog {
                games,
                source: Source::Cache,
                notice: None,
            };
        }
        other => other,
    };

    // The snapshot is decoded only past the fresh-cache return, and at most once.
    let in_hand = match cached {
        Some(games) => (games, Source::Cache),
        None => (bundled_games().unwrap_or_default(), Source::Bundled),
    };

    let bytes = match fetcher.fetch_detectable() {
        Ok(bytes) => bytes,
        Err(error) => return fallback(in_hand, notice_for(&error)),
    };
    let Ok(games) = parse_detectable(&bytes) else {
        return fallback(in_hand, Notice::ListChanged);
    };
    if is_shrunken(games.len(), in_hand.0.len()) {
        return fallback(in_hand, Notice::ListChanged);
    }

    save_cache(fs, cache_path, &games);
    Catalog {
        games,
        source: Source::Discord,
        notice: None,
    }
}

/// The snapshot built into the binary, decompressed and parsed.
pub fn bundled_games() -> Result<Vec<Game>, ListError> {
    let json = zstd::decode_all(BUNDLED_SNAPSHOT).map_err(|_| ListError::NotJson)?;
    parse_detectable(&json)
}

/// An HTTP status means Discord was reached, so it is never reported as offline (D-019). A
/// body past the size cap is a list Mirra cannot use, so it reads as a changed list (D-023).
fn notice_for(error: &FetchError) -> Notice {
    match error {
        FetchError::Http(status) => Notice::DiscordError(*status),
        FetchError::Offline | FetchError::Timeout => Notice::Offline,
        FetchError::TooLarge => Notice::ListChanged,
    }
}

/// D-020: exactly half still passes, which leaves room for Discord to drop entries.
fn is_shrunken(new_count: usize, reference_count: usize) -> bool {
    new_count.saturating_mul(2) < reference_count
}

/// The cached games, or `None` when there is no usable cache. A damaged file is moved aside
/// rather than deleted, so it can still be inspected after the next good write replaces it.
fn read_cache(fs: &dyn Fs, cache_path: &Path) -> Option<Vec<Game>> {
    let bytes = fs.read(cache_path).ok()?;
    let games = postcard::from_bytes::<Vec<Game>>(&bytes)
        .map(revalidate)
        .unwrap_or_default();
    if games.is_empty() {
        // A failed rename leaves the file where it is; the next good list overwrites it.
        let _ = fs.rename(cache_path, Path::new(CACHE_BAD_PATH));
        return None;
    }
    Some(games)
}

/// The cache is a file anything on the machine can change, so its games pass the same checks
/// as Discord's list before they are trusted, in the parser's order.
fn revalidate(games: Vec<Game>) -> Vec<Game> {
    let mut seen = HashSet::new();
    games
        .into_iter()
        .filter(|game| game.id != 0 && !game.name.trim().is_empty())
        .filter(|game| pick_launch_executable(game).is_some())
        .filter(|game| seen.insert(game.id))
        .map(|mut game| {
            if game
                .icon_hash
                .as_deref()
                .is_some_and(|hash| !is_valid_icon_hash(hash))
            {
                game.icon_hash = None;
            }
            game
        })
        .collect()
}

/// A modified time in the future counts as stale, so a clock set back cannot freeze an old list
/// in place.
fn is_fresh(fs: &dyn Fs, clock: &dyn Clock, cache_path: &Path) -> bool {
    let Some(modified) = fs.modified(cache_path) else {
        return false;
    };
    clock
        .now()
        .duration_since(modified)
        .is_ok_and(|age| age < CACHE_MAX_AGE)
}

/// A failed save costs only the next start's network read; the list in hand is still good.
fn save_cache(fs: &dyn Fs, cache_path: &Path, games: &[Game]) {
    if let Ok(bytes) = postcard::to_allocvec(games) {
        let _ = fs.write_atomic(cache_path, &bytes);
    }
}

/// Any valid cache beats the snapshot, because it is the newest list Discord sent. The
/// snapshot cannot fail to load in a tested build; an empty list still keeps the notice, so the
/// cause stays visible.
fn fallback((games, source): (Vec<Game>, Source), notice: Notice) -> Catalog {
    Catalog {
        games,
        source,
        notice: Some(notice),
    }
}
