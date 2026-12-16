// SPDX-License-Identifier: GPL-3.0-or-later
// Mirra by T7SEN (https://github.com/T7SEN). Attribution term: see NOTICE.

mod common;

use std::error::Error;
use std::path::{Path, PathBuf};

use common::{FakeClock, FakeProcessApi, MemFs, base_time};
use mirra_core::process::{SESSION_PATH, StartRequest};
use mirra_core::{
    Cleanup, Executable, Game, LaunchTarget, ProcError, ProcId, Running, Started, StopResult,
    Tracker, TrackerEnv, TrackerError,
};

type TestResult = Result<(), Box<dyn Error>>;

const GAME_A: u64 = 9_000_000_001;
const GAME_B: u64 = 9_000_000_002;
const TEST_STAND_IN: &str = "mirra-selftest.exe";
const TEST_TITLE: &str = "Mirra self-test";

fn game(id: u64) -> Game {
    Game {
        id,
        name: format!("Self-test game {id}"),
        aliases: Vec::new(),
        icon_hash: None,
        executables: vec![Executable {
            name: format!("bin/{TEST_STAND_IN}"),
            os: "win32".to_owned(),
            is_launcher: false,
        }],
    }
}

fn target() -> LaunchTarget {
    LaunchTarget {
        rel_dir: "bin".to_owned(),
        file_name: TEST_STAND_IN.to_owned(),
    }
}

fn games_root() -> PathBuf {
    PathBuf::from("C:\\data\\games")
}

/// A session entry as the last run left it.
fn leftover(game_id: u64, pid: u32, created: u64) -> Running {
    Running {
        game_id,
        proc: ProcId { pid, created },
        started_at: base_time(),
    }
}

/// The fakes one tracker talks to.
struct World {
    api: FakeProcessApi,
    fs: MemFs,
    clock: FakeClock,
}

impl World {
    fn new() -> Self {
        Self {
            api: FakeProcessApi::new(),
            fs: MemFs::new(base_time()),
            clock: FakeClock::new(base_time()),
        }
    }

    fn env(&self) -> TrackerEnv<'_> {
        TrackerEnv {
            api: &self.api,
            fs: &self.fs,
            clock: &self.clock,
        }
    }

    fn open(&self) -> Result<(Tracker, Cleanup), TrackerError> {
        Tracker::open(&self.env(), games_root())
    }

    /// Starts the test stand-in for `id` and keeps only the record it runs as.
    fn start(&self, tracker: &mut Tracker, id: u64) -> Result<Running, TrackerError> {
        self.start_reporting(tracker, id)
            .map(|started| started.running)
    }

    /// Starts the test stand-in for `id`, keeping what the start reports.
    fn start_reporting(&self, tracker: &mut Tracker, id: u64) -> Result<Started, TrackerError> {
        let game = game(id);
        let target = target();
        let req = StartRequest {
            game: &game,
            target: &target,
            title: TEST_TITLE,
            icon: None,
            max_minutes: 1,
        };
        tracker.start(&self.env(), &req)
    }

    /// The entries the session file holds now.
    fn session(&self) -> Result<Vec<Running>, Box<dyn Error>> {
        let bytes = self
            .fs
            .contents(Path::new(SESSION_PATH))
            .ok_or("no session file")?;
        Ok(serde_json::from_slice(&bytes)?)
    }

    /// Puts a session file in place, as the last run left it.
    fn write_session(&self, entries: &[Running]) -> TestResult {
        let bytes = serde_json::to_vec(entries)?;
        self.fs.insert(Path::new(SESSION_PATH), &bytes, base_time());
        Ok(())
    }
}

/// REQ-PROC-01: a stop whose PID and creation time match ends the process and clears the record.
#[test]
fn stop_kills_matching() -> TestResult {
    let world = World::new();
    let (mut tracker, _) = world.open()?;
    let running = world.start(&mut tracker, GAME_A)?;

    let result = tracker.stop(&world.env(), GAME_A)?;

    assert_eq!(result, StopResult::Stopped);
    assert_eq!(world.api.terminates(), vec![running.proc.pid]);
    assert!(!world.api.is_running(running.proc.pid));
    assert_eq!(tracker.current(), None);
    assert_eq!(world.session()?, Vec::new());
    Ok(())
}

/// REQ-PROC-01: when another program holds the PID now, the stop leaves it alone and never calls
/// terminate.
#[test]
fn stop_refuses_reused_pid() -> TestResult {
    let world = World::new();
    let (mut tracker, _) = world.open()?;
    let running = world.start(&mut tracker, GAME_A)?;
    world.api.exit(running.proc.pid);
    world
        .api
        .insert(running.proc.pid, running.proc.created + 99);

    let result = tracker.stop(&world.env(), GAME_A)?;

    assert_eq!(result, StopResult::NotOurs);
    assert!(world.api.terminates().is_empty());
    assert!(world.api.is_running(running.proc.pid));
    assert_eq!(tracker.current(), None);
    assert_eq!(world.session()?, Vec::new());
    Ok(())
}

/// REQ-PROC-01: a stand-in that already exited, or a game with no record, is `AlreadyGone`
/// without a terminate call.
#[test]
fn stop_gone_is_ok() -> TestResult {
    let world = World::new();
    let (mut tracker, _) = world.open()?;

    assert_eq!(tracker.stop(&world.env(), GAME_A)?, StopResult::AlreadyGone);
    assert!(world.api.spawns().is_empty());

    let running = world.start(&mut tracker, GAME_A)?;
    // A stop for another game does not touch the one running.
    assert_eq!(tracker.stop(&world.env(), GAME_B)?, StopResult::AlreadyGone);
    assert_eq!(tracker.current(), Some(&running));

    world.api.exit(running.proc.pid);
    assert_eq!(tracker.stop(&world.env(), GAME_A)?, StopResult::AlreadyGone);
    assert!(world.api.terminates().is_empty());
    assert_eq!(tracker.current(), None);
    assert_eq!(world.session()?, Vec::new());
    Ok(())
}

/// REQ-PROC-01: a terminate call that fails is an error, never a stop, and the record stays so a
/// later stop can try again.
#[test]
fn failed_terminate_is_an_error_and_keeps_record() -> TestResult {
    let world = World::new();
    let (mut tracker, _) = world.open()?;
    let running = world.start(&mut tracker, GAME_A)?;
    world.api.set_fail_terminate(true);

    let result = tracker.stop(&world.env(), GAME_A);

    assert!(
        matches!(result, Err(TrackerError::Proc(ProcError::Terminate(_)))),
        "{result:?}"
    );
    assert_eq!(tracker.current(), Some(&running));
    assert!(tracker.is_alive(&world.api, GAME_A)?);
    assert_eq!(world.session()?, vec![running.clone()]);

    world.api.set_fail_terminate(false);
    assert_eq!(tracker.stop(&world.env(), GAME_A)?, StopResult::Stopped);
    assert_eq!(tracker.current(), None);
    Ok(())
}

/// REQ-PROC-01: alive means the tracker holds the game and its PID still has the recorded
/// creation time.
#[test]
fn is_alive_needs_matching_creation_time() -> TestResult {
    let world = World::new();
    let (mut tracker, _) = world.open()?;
    assert!(!tracker.is_alive(&world.api, GAME_A)?);

    let running = world.start(&mut tracker, GAME_A)?;
    assert!(tracker.is_alive(&world.api, GAME_A)?);
    assert!(!tracker.is_alive(&world.api, GAME_B)?);

    world.api.exit(running.proc.pid);
    world.api.insert(running.proc.pid, running.proc.created + 1);
    assert!(!tracker.is_alive(&world.api, GAME_A)?);

    world.api.exit(running.proc.pid);
    assert!(!tracker.is_alive(&world.api, GAME_A)?);
    Ok(())
}

#[path = "process/checks.rs"]
mod checks;
#[path = "process/leftovers.rs"]
mod leftovers;
#[path = "process/session.rs"]
mod session;
#[path = "process/start.rs"]
mod start;
#[path = "process/startup.rs"]
mod startup;
#[path = "process/stop_all.rs"]
mod stop_all;
