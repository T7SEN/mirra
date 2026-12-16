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

/// REQ-SRCH-01: every lowercase letter that still has a case fold, the kind that once tripped an
/// assertion in the matcher, is searched for next to an accented query letter, which turns the
/// matcher's accent folding off. None panics, and each name is found by typing part of it.
#[test]
fn every_folding_lowercase_letter_is_safe() {
    use nucleo_matcher::chars::to_lower_case;

    let letters: Vec<char> = (0..=0x10_FFFF_u32)
        .filter_map(char::from_u32)
        .filter(|c| c.is_lowercase() && to_lower_case(*c) != *c)
        .collect();
    assert!(letters.contains(&'ς'), "{letters:?}");
    let id = |i: usize| 100 + u64::try_from(i).unwrap();
    let games: Vec<Game> = letters
        .iter()
        .enumerate()
        .map(|(i, c)| game(id(i), &format!("é{c}İ{c}"), &[]))
        .collect();
    let index = SearchIndex::new(&games);
    for (i, c) in letters.iter().enumerate() {
        for text in [format!("é{c}"), format!("{c}İ"), format!("é{c}İ{c}")] {
            let results = index.query(&text, games.len());
            assert!(results.contains(&id(i)), "{c:?} {text:?}");
        }
    }
}

/// REQ-SRCH-01: every letter that case folding or accent folding changes is found from a plain
/// query that follows it in a name, so the matcher keeps its accent folding on. `İ` is found by
/// typing `i`, with or without accents in the query.
#[test]
fn every_folding_letter_is_found_from_a_plain_query() {
    use nucleo_matcher::chars::{normalize, to_lower_case};

    let letters: Vec<char> = (0..=0x10_FFFF_u32)
        .filter_map(char::from_u32)
        .filter(|c| to_lower_case(*c) != *c || normalize(*c) != *c)
        .collect();
    let id = |i: usize| 100 + u64::try_from(i).unwrap();
    let plain = |c: char| to_lower_case(normalize(c));
    let games: Vec<Game> = letters
        .iter()
        .enumerate()
        .map(|(i, c)| game(id(i), &format!("{c}{}z", plain(*c)), &[]))
        .collect();
    let index = SearchIndex::new(&games);
    for (i, c) in letters.iter().enumerate() {
        let text = format!("{}z", plain(*c));
        let results = index.query(&text, games.len());
        assert!(results.contains(&id(i)), "{c:?} {text:?}");
    }

    // An accented query letter turns accent folding off, so only Mirra's own `İ` mapping lets
    // `i` find it then.
    let index = SearchIndex::new(&[game(50, "İstanbül", &[])]);
    for text in ["istanbul", "istanbül", "İSTANBÜL", "ISTANBÜL"] {
        assert_eq!(index.query(text, 10), vec![50], "{text:?}");
    }
}

/// REQ-SRCH-01: in a debug build, every real name with a letter outside ASCII is searched for
/// with parts of itself; a part with an accented letter turns the matcher's accent folding off.
/// None panics, and each name is found by typing all of it.
#[test]
fn bundled_names_with_special_letters_never_panic() {
    let games = bundled_games().unwrap();
    let index = SearchIndex::new(&games);
    let mut queries = 0;
    for game in games.iter().filter(|g| !g.name.is_ascii()) {
        let chars: Vec<char> = game.name.chars().collect();
        for len in [2, 3, chars.len()] {
            let text: String = chars.iter().take(len).collect();
            if text.trim().is_empty() {
                continue;
            }
            queries += 1;
            let results = index.query(&text, 50);
            if len == chars.len() {
                assert!(
                    index.query(&text, games.len()).contains(&game.id),
                    "{text:?}"
                );
            }
            assert!(results.len() <= 50);
        }
    }
    assert!(queries > 100, "{queries}");
}
