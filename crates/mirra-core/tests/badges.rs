// SPDX-License-Identifier: GPL-3.0-or-later
// Mirra by T7SEN (https://github.com/T7SEN). Attribution term: see NOTICE.

use mirra_core::badges::{TIME, Tier, VARIETY, game_time_hours, game_variety, progress};

fn index_of(tiers: &[Tier], name: &str) -> Option<usize> {
    tiers.iter().position(|tier| tier.name == name)
}

fn assert_ladder(tiers: &[Tier], expected: &[(&str, u32)]) {
    let actual: Vec<(&str, u32)> = tiers.iter().map(|tier| (tier.name, tier.at)).collect();
    assert_eq!(actual, expected);
    assert!(
        tiers.windows(2).all(|pair| pair[0].at < pair[1].at),
        "ladder must be strictly increasing"
    );
}

/// REQ-BADGE-01: below the first level there is no current level.
#[test]
fn zero_has_no_level() {
    let p = progress(&VARIETY, 0);
    assert_eq!(p.current, None);
    assert_eq!(p.next, index_of(&VARIETY, "Sampler"));
    assert_eq!(p.remaining, 2);
    assert_eq!(p.fraction, 0.0);

    let empty = progress(&[], 7);
    assert_eq!(empty.current, None);
    assert_eq!(empty.next, None);
    assert_eq!(empty.remaining, 0);
    assert_eq!(empty.fraction, 0.0);
}

/// REQ-BADGE-01: progress between two levels.
#[test]
fn between_levels() {
    let p = progress(&VARIETY, 12);
    assert_eq!(p.current, index_of(&VARIETY, "Enthusiast"));
    assert_eq!(p.next, index_of(&VARIETY, "Ranger"));
    assert_eq!(p.remaining, 3);
    assert!(
        (p.fraction - 0.4).abs() < 1e-6,
        "fraction was {}",
        p.fraction
    );

    let exact = progress(&VARIETY, 10);
    assert_eq!(exact.current, index_of(&VARIETY, "Enthusiast"));
    assert_eq!(exact.remaining, 5);
    assert_eq!(exact.fraction, 0.0);

    let below_first = progress(&TIME, 0);
    assert_eq!(below_first.next, index_of(&TIME, "Casual"));
    assert_eq!(below_first.remaining, 1);
}

/// REQ-BADGE-01: past the last level, nothing is left.
#[test]
fn top_level() {
    let p = progress(&VARIETY, 150);
    assert_eq!(p.current, index_of(&VARIETY, "Universalist"));
    assert_eq!(p.next, None);
    assert_eq!(p.remaining, 0);
    assert_eq!(p.fraction, 1.0);

    let max = progress(&TIME, u32::MAX);
    assert_eq!(max.current, index_of(&TIME, "Eternal"));
    assert_eq!(max.next, None);
    assert_eq!(max.fraction, 1.0);
}

/// REQ-BADGE-01: both ladders hold the community figures exactly.
#[test]
fn time_thresholds_match_brief() {
    assert_ladder(
        &VARIETY,
        &[
            ("Sampler", 2),
            ("Dabbler", 5),
            ("Enthusiast", 10),
            ("Ranger", 15),
            ("Explorer", 20),
            ("Adventurer", 30),
            ("Voyager", 40),
            ("Maverick", 60),
            ("Polymath", 80),
            ("Universalist", 100),
        ],
    );
    assert_ladder(
        &TIME,
        &[
            ("Casual", 1),
            ("Recreational", 5),
            ("Dedicated", 20),
            ("Committed", 75),
            ("Serious", 150),
            ("Devoted", 300),
            ("Seasoned", 500),
            ("Ironclad", 1000),
            ("Unshakeable", 2000),
            ("Eternal", 5000),
        ],
    );
}

/// REQ-BADGE-02: game time counts whole hours and never overflows.
#[test]
fn game_time_uses_whole_hours() {
    assert_eq!(game_time_hours(0, 119), 1);
    assert_eq!(game_time_hours(60, 59), 1);
    assert_eq!(game_time_hours(0, 59), 0);
    assert_eq!(game_time_hours(60, 60), 2);
    assert_eq!(game_time_hours(u64::MAX, u64::MAX), u32::MAX);
    assert_eq!(game_time_hours(u64::MAX, 0), u32::MAX);
}

/// REQ-BADGE-02: variety counts each game once.
#[test]
fn variety_counts_distinct_games() {
    assert_eq!(game_variety(3, &[1, 2, 2, 3]), 6);
    assert_eq!(game_variety(0, &[]), 0);
    assert_eq!(game_variety(u32::MAX, &[1, 2]), u32::MAX);
}
