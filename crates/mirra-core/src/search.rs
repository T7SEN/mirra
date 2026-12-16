// SPDX-License-Identifier: GPL-3.0-or-later
// Mirra by T7SEN (https://github.com/T7SEN). Attribution term: see NOTICE.

//! Fuzzy search over game names and aliases. The index converts every name once, so a query
//! only matches and ranks.

use std::cmp::Ordering;

use nucleo_matcher::chars::to_lower_case;
use nucleo_matcher::pattern::{AtomKind, CaseMatching, Normalization, Pattern};
use nucleo_matcher::{Config, Matcher, Utf32String};

use crate::model::Game;

struct Entry {
    id: u64,
    name: String,
    name_chars: usize,
    /// The name first, then each alias, through `fold`, for the exact-match check.
    folded: Vec<String>,
    /// The same names through `prepare`, in the matcher's form. They keep their case, which the
    /// matcher reads to score a capital inside a name as the start of a word.
    haystacks: Vec<Utf32String>,
}

/// Gets one char ready for the matcher and keeps its case. The matcher folds case in two places
/// that disagree: its prefilter folds every char, its scorer only chars it sees as capitals. A
/// lowercase letter that still has a fold, such as final sigma `ς`, would pass one and fail the
/// other, and in a debug build that trips an assertion inside the matcher. Folding those
/// letters here leaves only chars both places treat alike. `İ` becomes a plain `I`, so it
/// matches `i` and still reads as a capital.
fn prepare(c: char) -> char {
    match c {
        'İ' => 'I',
        c if c.is_lowercase() => to_lower_case(c),
        c => c,
    }
}

/// Case-free form of a name or a query for the exact-match check, folded the way the matcher
/// folds, so an exact hit and a fuzzy hit never disagree about case.
fn fold(text: &str) -> String {
    text.chars().map(|c| to_lower_case(prepare(c))).collect()
}

struct Hit<'a> {
    exact: bool,
    score: u32,
    entry: &'a Entry,
}

pub struct SearchIndex {
    entries: Vec<Entry>,
}

impl SearchIndex {
    pub fn new(games: &[Game]) -> SearchIndex {
        let entries = games
            .iter()
            .map(|game| {
                let texts = || std::iter::once(&game.name).chain(game.aliases.iter());
                let folded: Vec<String> = texts().map(|t| fold(t)).collect();
                let haystacks = texts()
                    .map(|t| Utf32String::from(t.chars().map(prepare).collect::<String>().as_str()))
                    .collect();
                Entry {
                    id: game.id,
                    name: game.name.clone(),
                    name_chars: game.name.chars().count(),
                    folded,
                    haystacks,
                }
            })
            .collect();
        SearchIndex { entries }
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Game ids, best first, matching names and aliases. Empty text returns nothing.
    pub fn query(&self, text: &str, limit: usize) -> Vec<u64> {
        let text = text.trim();
        if text.is_empty() || limit == 0 {
            return Vec::new();
        }
        let folded_text = fold(text);
        let prepared_text: String = text.chars().map(prepare).collect();
        // `Pattern::new` rather than `Pattern::parse`: a game name may start with `!` or end
        // with `$`, and typing it must find the game, not exclude it. The matcher ignores case
        // itself, so the names keep theirs (see `prepare`).
        let pattern = Pattern::new(
            &prepared_text,
            CaseMatching::Ignore,
            Normalization::Smart,
            AtomKind::Fuzzy,
        );
        // An empty pattern scores every haystack, which would return the whole list.
        if pattern.atoms.is_empty() {
            return Vec::new();
        }
        let mut config = Config::DEFAULT;
        // People type the start of a title, so an early match should edge out a late one.
        config.prefer_prefix = true;
        let mut matcher = Matcher::new(config);

        let mut hits: Vec<Hit<'_>> = self
            .entries
            .iter()
            .filter_map(|entry| {
                let exact = entry.folded.contains(&folded_text);
                let score = entry
                    .haystacks
                    .iter()
                    .filter_map(|h| pattern.score(h.slice(..), &mut matcher))
                    .max();
                match (exact, score) {
                    (false, None) => None,
                    (_, score) => Some(Hit {
                        exact,
                        score: score.unwrap_or(0),
                        entry,
                    }),
                }
            })
            .collect();

        // Ranking everything is wasted work when one letter matches thousands of games.
        if hits.len() > limit {
            hits.select_nth_unstable_by(limit - 1, rank);
            hits.truncate(limit);
        }
        hits.sort_unstable_by(rank);
        hits.into_iter().map(|hit| hit.entry.id).collect()
    }
}

fn rank(a: &Hit<'_>, b: &Hit<'_>) -> Ordering {
    b.exact
        .cmp(&a.exact)
        .then_with(|| b.score.cmp(&a.score))
        .then_with(|| a.entry.name_chars.cmp(&b.entry.name_chars))
        .then_with(|| a.entry.name.cmp(&b.entry.name))
        .then_with(|| a.entry.id.cmp(&b.entry.id))
}
