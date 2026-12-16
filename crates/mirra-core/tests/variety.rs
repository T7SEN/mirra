// SPDX-License-Identifier: GPL-3.0-or-later
// Mirra by T7SEN (https://github.com/T7SEN). Attribution term: see NOTICE.

use std::collections::HashSet;
use std::error::Error;

use fastrand::Rng;
use mirra_core::variety::{MAX_TICK_MS, current_game, pause, resume};
use mirra_core::{Action, ConfigError, Executable, Game, Phase, Run, RunConfig, VarietyError};
use mirra_core::{plan, tick};

type TestResult = Result<(), Box<dyn Error>>;

const SEED: u64 = 0x5EED;
const SECOND_MS: u64 = 1_000;

fn win_game(id: u64) -> Game {
    Game {
        id,
        name: format!("Game {id}"),
        aliases: Vec::new(),
        icon_hash: None,
        executables: vec![Executable {
            name: "game.exe".to_owned(),
            os: "win32".to_owned(),
            is_launcher: false,
        }],
    }
}

fn games(ids: &[u64]) -> Vec<Game> {
    ids.iter().copied().map(win_game).collect()
}

fn config(count: u32, minutes: u32, gap_secs: u32) -> RunConfig {
    RunConfig {
        count,
        minutes,
        gap_secs,
        skip_played: true,
    }
}

fn plan_ids(ids: &[u64], played: &HashSet<u64>, cfg: RunConfig) -> Result<Run, VarietyError> {
    plan(&games(ids), played, cfg, &mut Rng::with_seed(SEED))
}

/// A planned run after its first tick, which starts the first game in the queue.
fn started(ids: &[u64], cfg: RunConfig) -> Result<(Run, Vec<u64>), Box<dyn Error>> {
    let mut run = plan_ids(ids, &HashSet::new(), cfg)?;
    let queue = run.queue.clone();
    let first = queue.first().copied().ok_or("the plan is empty")?;
    assert_eq!(
        tick(&mut run, SECOND_MS, false),
        vec![Action::Start(first), Action::Save]
    );
    assert_eq!(
        run.phase,
        Phase::Playing {
            index: 0,
            played_ms: 0
        }
    );
    assert!(run.live);
    Ok((run, queue))
}

/// Ticks `count` times by `ms`, returning what each tick asked for.
fn ticks(run: &mut Run, count: usize, ms: u64, alive: bool) -> Vec<Vec<Action>> {
    (0..count).map(|_| tick(run, ms, alive)).collect()
}

fn sorted(ids: &[u64]) -> Vec<u64> {
    let mut ids = ids.to_vec();
    ids.sort_unstable();
    ids
}

/// REQ-VAR-01: the plan holds each game once, leaves out played games when asked, keeps at most
/// `count`, and shuffles the same way for the same seed.
#[test]
fn plan_skips_played_and_is_distinct() -> TestResult {
    let ids = [1, 2, 2, 3, 4, 1, 5, 3];
    let played: HashSet<u64> = [2, 4].into_iter().collect();

    let run = plan_ids(&ids, &played, config(10, 1, 5))?;
    assert_eq!(sorted(&run.queue), vec![1, 3, 5]);
    assert_eq!(run.phase, Phase::Idle);
    assert!(run.finished.is_empty());
    assert_eq!(run.restarts, 0);
    assert!(!run.live);

    let mut keep_played = config(10, 1, 5);
    keep_played.skip_played = false;
    let run = plan_ids(&ids, &played, keep_played)?;
    assert_eq!(sorted(&run.queue), vec![1, 2, 3, 4, 5]);

    let run = plan_ids(&ids, &played, config(2, 1, 5))?;
    assert_eq!(run.queue.len(), 2);
    assert_ne!(run.queue.first(), run.queue.get(1));
    assert!(run.queue.iter().all(|id| [1, 3, 5].contains(id)));

    let many: Vec<u64> = (1..=50).collect();
    let once = plan_ids(&many, &HashSet::new(), config(50, 1, 5))?;
    let again = plan_ids(&many, &HashSet::new(), config(50, 1, 5))?;
    assert_eq!(once.queue, again.queue);
    assert_ne!(once.queue, many, "the queue is shuffled");
    assert_eq!(sorted(&once.queue), many);
    Ok(())
}

/// REQ-VAR-01: a plan with no game left, because all were played or none were given, is an
/// error, not an empty run.
#[test]
fn plan_with_nothing_left_is_an_error() -> TestResult {
    let played: HashSet<u64> = [1, 2, 3].into_iter().collect();
    assert_eq!(
        plan_ids(&[1, 2, 3, 2], &played, config(10, 1, 5)),
        Err(VarietyError::NothingToPlay)
    );
    assert_eq!(
        plan_ids(&[], &HashSet::new(), config(10, 1, 5)),
        Err(VarietyError::NothingToPlay)
    );
    // The config is checked first, so a bad value is named even when nothing is left.
    assert_eq!(
        plan_ids(&[], &HashSet::new(), config(0, 1, 5)),
        Err(VarietyError::Config(ConfigError::Count(0)))
    );
    Ok(())
}

/// REQ-VAR-06: each value outside its range is refused with that value, checked count first,
/// then minutes, then gap; the bounds themselves pass, and a partial file keeps the defaults.
#[test]
fn config_out_of_range_is_rejected() -> TestResult {
    let defaults = RunConfig::default();
    assert_eq!(defaults, config(100, 1, 5));
    assert!(defaults.skip_played);
    defaults.validate()?;

    for good in [
        config(1, 1, 0),
        config(500, 600, 3600),
        config(1, 600, 0),
        config(500, 1, 3600),
    ] {
        good.validate()?;
    }

    let rejected = [
        (config(0, 1, 5), ConfigError::Count(0)),
        (config(501, 1, 5), ConfigError::Count(501)),
        (config(100, 0, 5), ConfigError::Minutes(0)),
        (config(100, 601, 5), ConfigError::Minutes(601)),
        (config(100, 1, 3601), ConfigError::Gap(3601)),
        (config(0, 0, 3601), ConfigError::Count(0)),
        (config(100, 0, 3601), ConfigError::Minutes(0)),
    ];
    for (cfg, error) in rejected {
        assert_eq!(cfg.validate(), Err(error), "{cfg:?}");
        assert_eq!(
            plan_ids(&[1, 2], &HashSet::new(), cfg),
            Err(VarietyError::Config(error))
        );
    }

    let partial: RunConfig = serde_json::from_str(r#"{"count":3}"#)?;
    assert_eq!(partial, config(3, 1, 5));
    assert!(partial.skip_played);
    let empty: RunConfig = serde_json::from_str("{}")?;
    assert_eq!(empty, defaults);
    Ok(())
}

/// REQ-PROC-03: a Variety stand-in gets `--max-minutes` of its minutes plus one, saturating at
/// `u32::MAX` so a hand-edited file can never wrap the limit to 0.
#[test]
fn stand_in_limit_is_minutes_plus_one() -> TestResult {
    assert_eq!(RunConfig::default().stand_in_max_minutes(), 2);
    assert_eq!(config(100, 1, 5).stand_in_max_minutes(), 2);
    assert_eq!(config(100, 60, 5).stand_in_max_minutes(), 61);
    assert_eq!(config(100, 600, 5).stand_in_max_minutes(), 601);
    // Out of range, so never planned, but the limit still never wraps.
    assert_eq!(config(100, 0, 5).stand_in_max_minutes(), 1);
    assert_eq!(config(100, u32::MAX, 5).stand_in_max_minutes(), u32::MAX);
    Ok(())
}

#[path = "variety/flow.rs"]
mod flow;
#[path = "variety/resilience.rs"]
mod resilience;
#[path = "variety/start_error.rs"]
mod start_error;
