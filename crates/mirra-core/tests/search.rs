// SPDX-License-Identifier: GPL-3.0-or-later
// Mirra by T7SEN (https://github.com/T7SEN). Attribution term: see NOTICE.

use std::time::{Duration, Instant};

use mirra_core::catalog::bundled_games;
use mirra_core::{Executable, Game, SearchIndex};

fn game(id: u64, name: &str, aliases: &[&str]) -> Game {
    Game {
        id,
        name: name.to_owned(),
        aliases: aliases.iter().map(|a| (*a).to_owned()).collect(),
        icon_hash: None,
        executables: vec![Executable {
            name: "game.exe".to_owned(),
            os: "win32".to_owned(),
            is_launcher: false,
        }],
    }
}

const ELDEN_RING: u64 = 1;
const NIGHTREIGN: u64 = 2;
const GOLDEN_RING: u64 = 3;
const MINECRAFT: u64 = 4;
const GTA_V: u64 = 5;
const BANG: u64 = 6;
const DIGGER: u64 = 7;

fn sample() -> Vec<Game> {
    vec![
        game(NIGHTREIGN, "Elden Ring Nightreign", &[]),
        game(GOLDEN_RING, "Golden Ring", &[]),
        game(ELDEN_RING, "Elden Ring", &[]),
        game(MINECRAFT, "Minecraft", &["Minecraft Java Edition"]),
        game(GTA_V, "Grand Theft Auto V", &["GTA V", "GTA5"]),
        game(BANG, "!Bang", &[]),
        game(DIGGER, "Deep Rock Galactic", &["drg"]),
    ]
}

fn position(results: &[u64], id: u64) -> Option<usize> {
    results.iter().position(|r| *r == id)
}

/// REQ-SRCH-01: the whole name typed exactly ranks that game first, ahead of longer names that
/// contain it and names that only look alike; an alias typed exactly also wins outright.
#[test]
fn exact_name_ranks_first() {
    let index = SearchIndex::new(&sample());
    let results = index.query("elden ring", 10);
    assert_eq!(results.first(), Some(&ELDEN_RING), "{results:?}");
    let night = position(&results, NIGHTREIGN);
    assert!(night.is_some_and(|p| p > 0), "{results:?}");
    if let Some(golden) = position(&results, GOLDEN_RING) {
        assert!(golden > 0, "{results:?}");
    }

    // Case and surrounding spaces do not matter.
    assert_eq!(index.query("  ELDEN RING ", 10).first(), Some(&ELDEN_RING));

    // "Rex" matches "re" as well as the alias does and has the shorter name, so only the exact
    // alias puts the longer title first.
    let games = vec![game(10, "Rex", &[]), game(11, "Resident Evil 2", &["RE"])];
    let index = SearchIndex::new(&games);
    let results = index.query("re", 10);
    assert_eq!(results, vec![11, 10]);
}

/// REQ-SRCH-01: a game is found through an alias whose letters are not in its name.
#[test]
fn alias_matches() {
    let index = SearchIndex::new(&sample());
    let results = index.query("drg", 10);
    assert_eq!(results.first(), Some(&DIGGER), "{results:?}");

    let results = index.query("gta5", 10);
    assert_eq!(results.first(), Some(&GTA_V), "{results:?}");
    assert!(!results.contains(&MINECRAFT), "{results:?}");
}

/// REQ-SRCH-01: a prefix with a missing letter still finds the game.
#[test]
fn typo_tolerant_prefix() {
    let index = SearchIndex::new(&sample());
    let results = index.query("eldn", 10);
    assert!(results.contains(&ELDEN_RING), "{results:?}");
    assert!(!results.contains(&MINECRAFT), "{results:?}");

    let results = index.query("minec", 10);
    assert_eq!(results.first(), Some(&MINECRAFT), "{results:?}");
}

/// REQ-SRCH-01: never more ids than asked for, and nothing for empty text or a zero limit.
#[test]
fn limit_respected() {
    let games: Vec<Game> = (0..500)
        .map(|i| game(1_000 + i, &format!("Game number {i}"), &[]))
        .collect();
    let index = SearchIndex::new(&games);
    assert_eq!(index.len(), 500);
    assert!(!index.is_empty());

    for limit in [1, 7, 50, 499, 500, 501] {
        let results = index.query("game", limit);
        assert_eq!(results.len(), limit.min(500), "limit {limit}");
    }
    assert!(index.query("game", 0).is_empty());
    assert!(index.query("", 10).is_empty());
    assert!(index.query("   \t ", 10).is_empty());

    // The cut keeps the best hits: the full ranking starts with the same ids.
    let all = index.query("game number 4", 500);
    let some = index.query("game number 4", 5);
    assert_eq!(&all[..5], &some[..]);

    let empty = SearchIndex::new(&[]);
    assert!(empty.is_empty());
    assert_eq!(empty.len(), 0);
    assert!(empty.query("game", 10).is_empty());
}

/// REQ-SRCH-01: a match at a capital inside a name, as in StarCraft, counts as a word start and
/// ranks ahead of the same letters in the middle of a word. Case still never stops a match.
#[test]
fn camel_case_word_start_ranks_higher() {
    const STARCRAFT: u64 = 20;
    const DAWNCRAFT: u64 = 21;
    // Same length and the same match position, so without the word-start bonus the names would
    // tie and Dawncraft would win on alphabetical order.
    let index = SearchIndex::new(&[
        game(DAWNCRAFT, "Dawncraft", &[]),
        game(STARCRAFT, "StarCraft", &[]),
    ]);
    for query in ["craft", "CRAFT", "Craft"] {
        let results = index.query(query, 10);
        assert_eq!(results, vec![STARCRAFT, DAWNCRAFT], "{query:?}");
    }
    assert_eq!(index.query("starcraft", 10).first(), Some(&STARCRAFT));
    assert_eq!(index.query("DAWNCRAFT", 10).first(), Some(&DAWNCRAFT));
}

#[path = "search/special.rs"]
mod special;
#[path = "search/timing.rs"]
mod timing;
