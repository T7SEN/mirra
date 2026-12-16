// SPDX-License-Identifier: GPL-3.0-or-later
// Mirra by T7SEN (https://github.com/T7SEN). Attribution term: see NOTICE.

//! Badge ladders and the progress toward the next level.
//!
//! Discord publishes no thresholds, tier names or tier count for the Game Variety and Game
//! Time badges. The two ladders here are community figures from an earlier open-source app.
//! They are checked against Discord's badge pages before release `[CONFIRM]`, and the UI labels
//! them as community figures.

use std::collections::HashSet;

/// One level of a badge ladder: its name and the value that reaches it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tier {
    pub name: &'static str,
    pub at: u32,
}

/// Game Variety levels, counted in distinct games.
///
/// Community figures taken from an earlier open-source app, not published by Discord.
pub const VARIETY: [Tier; 10] = [
    Tier {
        name: "Sampler",
        at: 2,
    },
    Tier {
        name: "Dabbler",
        at: 5,
    },
    Tier {
        name: "Enthusiast",
        at: 10,
    },
    Tier {
        name: "Ranger",
        at: 15,
    },
    Tier {
        name: "Explorer",
        at: 20,
    },
    Tier {
        name: "Adventurer",
        at: 30,
    },
    Tier {
        name: "Voyager",
        at: 40,
    },
    Tier {
        name: "Maverick",
        at: 60,
    },
    Tier {
        name: "Polymath",
        at: 80,
    },
    Tier {
        name: "Universalist",
        at: 100,
    },
];

/// Game Time levels, counted in whole hours.
///
/// Community figures taken from an earlier open-source app, not published by Discord.
pub const TIME: [Tier; 10] = [
    Tier {
        name: "Casual",
        at: 1,
    },
    Tier {
        name: "Recreational",
        at: 5,
    },
    Tier {
        name: "Dedicated",
        at: 20,
    },
    Tier {
        name: "Committed",
        at: 75,
    },
    Tier {
        name: "Serious",
        at: 150,
    },
    Tier {
        name: "Devoted",
        at: 300,
    },
    Tier {
        name: "Seasoned",
        at: 500,
    },
    Tier {
        name: "Ironclad",
        at: 1000,
    },
    Tier {
        name: "Unshakeable",
        at: 2000,
    },
    Tier {
        name: "Eternal",
        at: 5000,
    },
];

/// Where a value sits on a ladder. `current` and `next` are indexes into the ladder.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Progress {
    pub current: Option<usize>,
    pub next: Option<usize>,
    /// Units still needed for `next`; 0 at the top.
    pub remaining: u32,
    /// Share of the way from `current` (or zero) to `next`, in 0.0 to 1.0; 1.0 at the top.
    pub fraction: f32,
}

/// Places `value` on `tiers`, which are expected in increasing order of `at`.
pub fn progress(tiers: &[Tier], value: u32) -> Progress {
    if tiers.is_empty() {
        return Progress {
            current: None,
            next: None,
            remaining: 0,
            fraction: 0.0,
        };
    }

    let current = tiers.iter().rposition(|tier| tier.at <= value);
    let next_index = current.map_or(0, |index| index.saturating_add(1));

    let Some(next_tier) = tiers.get(next_index) else {
        return Progress {
            current,
            next: None,
            remaining: 0,
            fraction: 1.0,
        };
    };

    let current_at = current
        .and_then(|index| tiers.get(index))
        .map_or(0, |tier| tier.at);
    let span = next_tier.at.saturating_sub(current_at);
    let gained = value.saturating_sub(current_at);
    // A ladder out of order could give a zero span; treat that as no progress, never a NaN.
    let fraction = if span == 0 {
        0.0
    } else {
        (f64::from(gained) / f64::from(span)).clamp(0.0, 1.0) as f32
    };

    Progress {
        current,
        next: Some(next_index),
        remaining: next_tier.at.saturating_sub(value),
        fraction,
    }
}

/// Whole hours of (baseline minutes + tracked minutes).
pub fn game_time_hours(baseline_minutes: u64, tracked_minutes: u64) -> u32 {
    let hours = baseline_minutes.saturating_add(tracked_minutes) / 60;
    u32::try_from(hours).unwrap_or(u32::MAX)
}

/// Baseline games plus the distinct games played through Mirra.
pub fn game_variety(baseline_games: u32, played: &[u64]) -> u32 {
    let distinct = played.iter().collect::<HashSet<_>>().len();
    baseline_games.saturating_add(u32::try_from(distinct).unwrap_or(u32::MAX))
}
