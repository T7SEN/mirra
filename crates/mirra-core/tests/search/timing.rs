// SPDX-License-Identifier: GPL-3.0-or-later
// Mirra by T7SEN (https://github.com/T7SEN). Attribution term: see NOTICE.

//! REQ-SRCH-02: the per-keystroke time limit on the bundled list.

use super::*;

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
