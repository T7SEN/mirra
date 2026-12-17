// SPDX-License-Identifier: GPL-3.0-or-later
// Mirra by T7SEN (https://github.com/T7SEN). Attribution term: see NOTICE.

//! The shell's logic over a real `DiskFs` in a temp folder and a fake process API, so no test
//! starts a process or opens a socket. The fake API never runs the copies the tests write.
//! `mirra-selftest.exe` itself is on the core's reserved list, so it can never pass the path
//! rules a game goes through; the test games use another made-up name, which
//! `test_game_names_are_not_in_the_bundled_list` keeps out of Discord's list.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::error::Error;
use std::ffi::OsString;
use std::path::{Path, PathBuf};

use mirra_core::{
    Catalog, Executable, Game, Opened, ProcError, ProcHandle, ProcId, ProcessApi, Settings, Source,
    TrackerEnv,
};
use tempfile::TempDir;

use super::open::StartupReport;
use super::{Core, NoticeKind, ShellError, SystemClock, parse_hotkey};
use crate::paths::GAMES_DIR;

mod library;
mod variety;
mod views;

type TestResult = Result<(), Box<dyn Error>>;

/// The folder and file every test game's stand-in copy is written as.
const TEST_DIR: &str = "mirra-test";
const TEST_EXE: &str = "mirra-shell-test.exe";
const GAME_IDS: [u64; 3] = [101, 102, 103];

#[derive(Default)]
struct Procs {
    next_pid: u32,
    /// PID to creation time, for every process that runs now.
    running: HashMap<u32, u64>,
    spawned: Vec<PathBuf>,
    spawn_calls: usize,
    terminated: Vec<u32>,
    fail_spawn: bool,
    stuck: HashSet<u32>,
}

/// A process table in memory: spawn adds a row, terminate removes it.
#[derive(Default)]
struct FakeApi {
    procs: RefCell<Procs>,
}

impl FakeApi {
    fn fail_spawn(&self, fail: bool) {
        self.procs.borrow_mut().fail_spawn = fail;
    }
    /// Terminate fails for this PID from now on.
    fn stick(&self, pid: u32) {
        self.procs.borrow_mut().stuck.insert(pid);
    }
    /// Another program now holds the PID, with another creation time.
    fn reuse(&self, pid: u32) {
        if let Some(created) = self.procs.borrow_mut().running.get_mut(&pid) {
            *created += 1;
        }
    }
    /// The process exits by itself.
    fn kill(&self, pid: u32) {
        self.procs.borrow_mut().running.remove(&pid);
    }
    fn terminated(&self) -> Vec<u32> {
        self.procs.borrow().terminated.clone()
    }
    fn spawn_calls(&self) -> usize {
        self.procs.borrow().spawn_calls
    }
    fn spawned(&self) -> Vec<PathBuf> {
        self.procs.borrow().spawned.clone()
    }
}

struct FakeHandle<'a> {
    api: &'a FakeApi,
    pid: u32,
    created: u64,
}

impl ProcHandle for FakeHandle<'_> {
    fn creation_time(&self) -> Result<u64, ProcError> {
        Ok(self.created)
    }

    fn terminate(&self) -> Result<(), ProcError> {
        let mut procs = self.api.procs.borrow_mut();
        if procs.stuck.contains(&self.pid) {
            return Err(ProcError::Terminate("stuck".into()));
        }
        procs.running.remove(&self.pid);
        procs.terminated.push(self.pid);
        Ok(())
    }
}

impl ProcessApi for FakeApi {
    fn spawn(&self, exe: &Path, _args: &[OsString], _cwd: &Path) -> Result<ProcId, ProcError> {
        let mut procs = self.procs.borrow_mut();
        procs.spawn_calls += 1;
        if procs.fail_spawn {
            return Err(ProcError::Spawn("refused".into()));
        }
        procs.next_pid += 4;
        let pid = 1000 + procs.next_pid;
        let created = u64::from(pid) * 7;
        procs.running.insert(pid, created);
        procs.spawned.push(exe.to_path_buf());
        Ok(ProcId { pid, created })
    }

    fn open(&self, pid: u32) -> Result<Opened<'_>, ProcError> {
        let created = self.procs.borrow().running.get(&pid).copied();
        Ok(match created {
            None => Opened::Gone,
            Some(created) => Opened::Open(Box::new(FakeHandle {
                api: self,
                pid,
                created,
            })),
        })
    }
}

fn test_catalog() -> Catalog {
    let names = ["Self-test one", "Self-test two", "Self-test three"];
    let games = GAME_IDS
        .iter()
        .zip(names)
        .map(|(&id, name)| Game {
            id,
            name: name.to_string(),
            aliases: Vec::new(),
            icon_hash: None,
            executables: vec![Executable {
                name: format!("{TEST_DIR}/{TEST_EXE}"),
                os: "win32".to_string(),
                is_launcher: false,
            }],
        })
        .collect();
    Catalog {
        games,
        source: Source::Bundled,
        notice: None,
    }
}

struct Fixture {
    _dir: TempDir,
    root: PathBuf,
    api: FakeApi,
    core: Core,
    report: StartupReport,
}

impl Fixture {
    fn new() -> Result<Fixture, Box<dyn Error>> {
        Fixture::with_files(|_| Ok(()))
    }

    /// `setup` prepares the data root before `Core::open` reads it.
    fn with_files(
        setup: impl FnOnce(&Path) -> std::io::Result<()>,
    ) -> Result<Fixture, Box<dyn Error>> {
        let dir = tempfile::tempdir()?;
        let root = dir.path().join("data");
        std::fs::create_dir_all(root.join(GAMES_DIR))?;
        setup(&root)?;
        let api = FakeApi::default();
        let (mut core, report) = Core::open(root.clone(), &api, &SystemClock);
        core.set_catalog(test_catalog());
        Ok(Fixture {
            _dir: dir,
            root,
            api,
            core,
            report,
        })
    }

    fn act<T>(&mut self, f: impl FnOnce(&mut Core, &TrackerEnv<'_>) -> T) -> T {
        let fs = self.core.fs.clone();
        let env = TrackerEnv {
            api: &self.api,
            fs: &fs,
            clock: &SystemClock,
        };
        f(&mut self.core, &env)
    }

    fn current(&self) -> Option<(u64, u32)> {
        let running = self.core.tracker.as_ref()?.current()?;
        Some((running.game_id, running.proc.pid))
    }

    fn has_notice(&self, kind: NoticeKind) -> bool {
        self.core.notices().iter().any(|notice| notice.kind == kind)
    }
}

fn test_copy(fixture: &Fixture, id: &str) -> PathBuf {
    fixture
        .root
        .join(GAMES_DIR)
        .join(id)
        .join(TEST_DIR)
        .join(TEST_EXE)
}

#[test]
fn test_game_names_are_not_in_the_bundled_list() -> TestResult {
    let games = mirra_core::catalog::bundled_games()?;
    assert!(games.len() > 1000);
    let clash = games.iter().find(|game| {
        game.executables.iter().any(|exe| {
            let name = exe.name.replace('\\', "/").to_lowercase();
            name.ends_with(TEST_EXE) || name.contains(TEST_DIR)
        })
    });
    assert!(clash.is_none(), "{clash:?}");
    Ok(())
}

#[test]
fn settings_defaults_off() -> TestResult {
    let defaults = Settings::default();
    assert!(!defaults.launch_at_login);
    assert_eq!(defaults.hotkey, None);
    let fixture = Fixture::new()?;
    let state = fixture.core.app_state(std::time::SystemTime::now());
    assert!(!state.settings.launch_at_login);
    assert_eq!(state.settings.hotkey, None);
    assert!(!fixture.core.settings_unreadable);
    Ok(())
}

#[test]
fn hotkey_text_is_checked_before_use() -> TestResult {
    assert_eq!(parse_hotkey(None)?, None);
    assert_eq!(parse_hotkey(Some("   "))?, None);
    assert_eq!(
        parse_hotkey(Some(" Ctrl+Alt+M "))?,
        Some("Ctrl+Alt+M".to_string())
    );
    assert!(parse_hotkey(Some("Ctrl+Nonsense+")).is_err());
    // A bare key, or Shift alone, would take the key from every other app.
    for bare in ["M", "F5", "Shift+M"] {
        assert!(
            matches!(
                parse_hotkey(Some(bare)),
                Err(ShellError::HotkeyNeedsModifier)
            ),
            "{bare}"
        );
    }
    assert!(parse_hotkey(Some("Shift+Alt+F5"))?.is_some());
    assert!(parse_hotkey(Some(&"Ctrl+".repeat(40))).is_err());
    Ok(())
}
