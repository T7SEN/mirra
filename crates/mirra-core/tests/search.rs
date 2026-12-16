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

/// REQ-SRCH-01: `!`, `^`, `'` and `$` are plain characters, not search syntax. They never invert
/// or anchor a query, never panic, and a name that holds them is found by typing them.
#[test]
fn special_characters_are_plain_text() {
    let index = SearchIndex::new(&sample());

    let results = index.query("!bang", 10);
    assert_eq!(results.first(), Some(&BANG), "{results:?}");
    assert_eq!(index.query("!Bang", 10).first(), Some(&BANG));

    // As syntax, `!elden` would return every game without "elden" in it.
    for text in [
        "!elden", "^elden", "'elden", "elden$", "!", "^", "$", "'", "\\", "\\ ", "!^$'",
    ] {
        let results = index.query(text, 10);
        for id in [MINECRAFT, GTA_V, DIGGER, GOLDEN_RING, NIGHTREIGN] {
            assert!(!results.contains(&id), "{text:?} gave {results:?}");
        }
    }

    // A plain-text `^` matches only a name that holds one.
    let games = vec![game(20, "^elden", &[]), game(ELDEN_RING, "Elden Ring", &[])];
    let index = SearchIndex::new(&games);
    assert_eq!(index.query("^elden", 10), vec![20]);
    assert_eq!(index.query("elden", 10).len(), 2);

    // A folded lowercase letter in the name next to a normalized letter in the query once
    // tripped a debug assertion in the matcher. Sigma in any form matches the others.
    let games = vec![game(30, "ςΣİ", &[]), game(31, "xς Σİ", &[])];
    let index = SearchIndex::new(&games);
    let results = index.query("ςİ", 10);
    assert!(results.contains(&30), "{results:?}");
    assert!(results.contains(&31), "{results:?}");

    // Letters whose case forms differ in length or fold unevenly must never panic, so random
    // names and queries built from them run in a debug build too. A fixed seed keeps a failure
    // reproducible.
    const POOL: &[char] = &[
        'İ', 'ı', 'I', 'i', 'Σ', 'σ', 'ς', 'ß', 'ẞ', 'ﬁ', 'Ǆ', 'ǅ', 'ǆ', 'ΐ', 'ü', 'Ü', 'a', 'A',
        ' ', 'ſ', 'µ',
    ];
    let mut state: u64 = 0x9E37_79B9_7F4A_7C15;
    let mut next = move || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state
    };
    fn word(next: &mut impl FnMut() -> u64) -> String {
        let len = next() % 7;
        (0..len)
            .map(|_| {
                let pick = usize::try_from(next() % POOL.len() as u64).unwrap_or(0);
                POOL.get(pick).copied().unwrap_or('a')
            })
            .collect()
    }
    for _ in 0..20_000 {
        let name = word(&mut next);
        let alias = word(&mut next);
        let text = word(&mut next);
        let index = SearchIndex::new(&[game(40, &name, &[&alias])]);
        let results = index.query(&text, 10);
        assert!(
            results.len() <= 1,
            "{name:?} {alias:?} {text:?} gave {results:?}"
        );
    }
}

const PREFIXES: &[&str] = &[
    "e",
    "el",
    "eld",
    "elde",
    "elden",
    "elden r",
    "elden ring",
    "m",
    "mi",
    "min",
    "mine",
    "minec",
    "minecr",
    "minecraft",
    "f",
    "fo",
    "for",
    "fort",
    "fortn",
    "fortnite",
    "c",
    "ca",
    "cal",
    "call",
    "call ",
    "call o",
    "call of",
    "call of d",
    "call of duty",
    "t",
    "th",
    "the",
    "the ",
    "the w",
    "the wi",
    "the witcher",
    "zz",
    "xq",
    "a",
    "b",
    "d",
    "g",
    "h",
    "i",
    "j",
    "k",
    "l",
    "n",
    "o",
    "p",
    "q",
    "r",
    "s",
    "u",
    "v",
    "w",
    "x",
    "y",
    "z",
    "gr",
    "gra",
    "gran",
    "grand",
    "grand t",
    "gta",
    "gta v",
    "co",
    "cou",
    "coun",
    "counter",
    "counter-s",
    "counter-strike",
    "ap",
    "ape",
    "apex",
    "apex l",
    "val",
    "valo",
    "valorant",
    "le",
    "lea",
    "leag",
    "league of",
    "ro",
    "rob",
    "roblox",
    "ov",
    "over",
    "overwatch",
    "de",
    "des",
    "dest",
    "destiny",
    "st",
    "sta",
    "star",
    "stardew",
    "ter",
    "terr",
    "terraria",
    "1",
    "2",
    "20",
    "2077",
    "cy",
    "cyb",
    "cyber",
    "cyberpunk",
];

/// REQ-SRCH-02: every keystroke on the bundled list answers in 5 ms or less.
#[test]
#[ignore = "release-only timing; run in the gate with --release -- --ignored"]
fn fast_on_bundled() {
    let games = match bundled_games() {
        Ok(games) => games,
        Err(err) => panic!("the bundled snapshot did not load: {err}"),
    };
    assert!(games.len() > 5_000, "only {} bundled games", games.len());
    let index = SearchIndex::new(&games);

    let mut times: Vec<Duration> = PREFIXES
        .iter()
        .cycle()
        .take(200)
        .map(|text| {
            let start = Instant::now();
            let results = index.query(text, 50);
            let elapsed = start.elapsed();
            assert!(results.len() <= 50);
            elapsed
        })
        .collect();
    times.sort_unstable();
    let max = times.last().copied().unwrap_or_default();
    let median = times.get(times.len() / 2).copied().unwrap_or_default();
    println!(
        "search over {} games, {} queries: max {max:?}, median {median:?}",
        games.len(),
        times.len()
    );
    let budget = Duration::from_millis(5);
    assert!(max <= budget, "slowest query took {max:?}");
    assert!(median <= budget, "median query took {median:?}");
}
