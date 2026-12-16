// SPDX-License-Identifier: GPL-3.0-or-later
// Mirra by T7SEN (https://github.com/T7SEN). Attribution term: see NOTICE.

//! REQ-SRCH-01: search syntax characters are plain text.

use super::*;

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
