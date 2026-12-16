// SPDX-License-Identifier: GPL-3.0-or-later
// Mirra by T7SEN (https://github.com/T7SEN). Attribution term: see NOTICE.

//! The process tracker. Mirra stops a process only when its PID and its creation time both match
//! a record the tracker made, so a PID that Windows handed to another program is never touched.

use std::ffi::OsString;
use std::path::Path;
use std::time::SystemTime;

use serde::{Deserialize, Serialize};

use crate::model::{Game, LaunchTarget};
use crate::traits::{Clock, Fs, FsError};

mod tracker;

pub use tracker::Tracker;

/// Running stand-ins, rewritten after every start and stop.
pub const SESSION_PATH: &str = "session.json";
/// Where a session file that does not parse is moved, replacing an older one.
pub const SESSION_BAD_PATH: &str = "session.bad.json";
/// `--max-minutes` for a Library start when the settings hold no other limit.
pub const LIBRARY_DEFAULT_MAX_MINUTES: u32 = 720;

/// A process as Windows names it. `created` is the FILETIME from `GetProcessTimes`, which a
/// reused PID does not share.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ProcId {
    /// The PID, which Windows may give to another process once this one exits.
    pub pid: u32,
    /// The creation time, which tells this process apart from a later one on the same PID.
    pub created: u64,
}

/// The operating system's process calls. The shell implements it with Win32; tests use a fake.
pub trait ProcessApi {
    /// Starts `exe` (an absolute path to the stand-in copy, already installed by the shell) with
    /// `args` as separate arguments, in the working folder `cwd` (the folder holding `exe`).
    fn spawn(&self, exe: &Path, args: &[OsString], cwd: &Path) -> Result<ProcId, ProcError>;
    /// Opens the process holding `pid` now. Windows never gives a PID to another process while a
    /// handle to the first one is open, so the creation time read through the handle and the
    /// terminate call through it reach the same process. An error means the check could not be
    /// made, which is never read as gone.
    fn open(&self, pid: u32) -> Result<Opened<'_>, ProcError>;
}

/// An open process. Dropping it closes the handle.
pub trait ProcHandle {
    /// The creation time of the process this handle holds, to compare with a record.
    fn creation_time(&self) -> Result<u64, ProcError>;
    /// Ends the process this handle holds; only `stop_matching` calls it, after a match.
    fn terminate(&self) -> Result<(), ProcError>;
}

/// What `ProcessApi::open` found at a PID.
pub enum Opened<'a> {
    /// No process holds the PID, or the one there has already exited.
    Gone,
    /// A process holds the PID but Windows refused to open it. Stand-ins run as the same user
    /// as Mirra, so Mirra opens its own, unless that one runs at a higher integrity level (a
    /// Mirra once run as administrator). Either way it is left alone, and a stand-in that is
    /// still Mirra's exits by itself at its `--max-minutes`.
    Denied,
    /// A handle to the process holding the PID, kept open while it is checked and ended.
    Open(Box<dyn ProcHandle + 'a>),
}

/// A process call that failed. Each kind gets its own message in the shell, because a failed
/// check, a failed start and a failed stop ask the user for different things.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum ProcError {
    /// The stand-in could not be started.
    #[error("could not start the process: {0}")]
    Spawn(String),
    /// The process could not be opened or its creation time read, so nobody knows if it runs.
    #[error("could not check the process: {0}")]
    Query(String),
    /// The terminate call failed and the process may still be running.
    #[error("could not stop the process: {0}")]
    Terminate(String),
}

/// One stand-in the tracker started. The session file holds a list of these.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Running {
    /// The Discord id of the game the stand-in shows.
    pub game_id: u64,
    /// The process the tracker may later stop, and only that one.
    pub proc: ProcId,
    /// When the stand-in started, from the tracker's clock.
    pub started_at: SystemTime,
}

/// What a stop found. A stop whose check or terminate call failed is an error, never one of these.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StopResult {
    /// The PID and creation time matched and the process was ended.
    Stopped,
    /// No process holds the PID any more, or the tracker has no record for the game.
    AlreadyGone,
    /// Another process holds the PID now. It was left alone.
    NotOurs,
}

/// A tracker call that failed. Each variant says what is still running, so the shell never
/// shows a failed stop as stopped or a failed save as saved.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum TrackerError {
    /// The game's launch target does not resolve to a path inside the games root.
    #[error("the game has no safe path for a stand-in")]
    UnsafePath,
    /// A spawn, check or terminate call failed; a record it was about is kept.
    #[error(transparent)]
    Proc(#[from] ProcError),
    /// Starting a game first stops the one running, and that stop failed, so nothing new was
    /// started.
    #[error("the running game could not be stopped: {0}")]
    PreviousNotStopped(ProcError),
    /// The session file could not be read for a reason other than a missing file. No tracker
    /// exists then, and the file is left as it was.
    #[error("the session file could not be read: {0}")]
    SessionUnreadable(FsError),
    /// The session file was read but does not parse, and renaming it to `session.bad.json`
    /// failed. No tracker exists then, and the file is left in place, never overwritten.
    #[error("the damaged session file could not be set aside: {0}")]
    SessionSetAside(FsError),
    /// The session file could not be written. `still_running` says whether the stand-in the
    /// call was about is running now.
    #[error("the session file could not be saved: {error}")]
    SessionNotSaved {
        /// True while the tracker still holds a record for the stand-in the call was about.
        still_running: bool,
        /// What stopping that stand-in found, so the shell can say "stopped" or "already gone"
        /// next to the failed save: the stop of `Tracker::stop`, or after a start the stop of the
        /// new stand-in. `None` when that stop failed.
        found: Option<StopResult>,
        /// Why the write failed.
        error: FsError,
    },
}

/// The outside world a tracker call needs.
#[derive(Clone, Copy)]
pub struct TrackerEnv<'a> {
    /// Starts, checks and ends processes.
    pub api: &'a dyn ProcessApi,
    /// Holds the session file, under the data root.
    pub fs: &'a dyn Fs,
    /// Stamps the start time of each stand-in.
    pub clock: &'a dyn Clock,
}

/// One Library or Variety start.
#[derive(Clone, Copy, Debug)]
pub struct StartRequest<'a> {
    /// The game to show; its id names the folder under the games root.
    pub game: &'a Game,
    /// The checked folder and file name the stand-in copy runs as.
    pub target: &'a LaunchTarget,
    /// The game name for the stand-in window, passed as one argument whatever it holds.
    pub title: &'a str,
    /// An absolute path to the icon PNG under `data\icons\`, when one is cached.
    pub icon: Option<&'a Path>,
    /// Variety: minutes + 1. Library: the settings' limit, 720 by default.
    pub max_minutes: u32,
}

/// A start that went through: the stand-in now running, and what the retry of the leftovers
/// found on the way, so the shell can log leftovers it could still not stop.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Started {
    /// The stand-in the start launched, as the session file lists it.
    pub running: Running,
    /// The leftovers tried again before the spawn. Its `save_error` is always `None`, because a
    /// failed save fails the start instead.
    pub retried: Cleanup,
}

/// What a cleanup did with the entries of a session list.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Cleanup {
    /// Entries whose PID and creation time matched and that were ended.
    pub stopped: usize,
    /// Entries whose process had already exited.
    pub already_gone: usize,
    /// Entries whose PID another process holds now, left alone.
    pub not_ours: usize,
    /// Entries whose check or terminate call failed. They stay in the session file, so the next
    /// start tries again; each still exits by itself at its `--max-minutes`. After `stop_all` a
    /// current stand-in listed here stays current, and a start stops it first as usual.
    pub kept: Vec<Running>,
    /// Set when the session file could not be rewritten after the cleanup.
    pub save_error: Option<FsError>,
}

/// The one place a PID is checked before it is ended: the creation time is read and the process
/// ended through one handle, so a PID reused in between cannot be reached.
fn stop_matching(api: &dyn ProcessApi, proc: ProcId) -> Result<StopResult, ProcError> {
    match api.open(proc.pid)? {
        Opened::Gone => Ok(StopResult::AlreadyGone),
        Opened::Denied => Ok(StopResult::NotOurs),
        Opened::Open(handle) => {
            if handle.creation_time()? != proc.created {
                return Ok(StopResult::NotOurs);
            }
            handle.terminate()?;
            Ok(StopResult::Stopped)
        }
    }
}

impl Cleanup {
    /// Counts what one stop found; an entry whose stop failed is kept, so it is tried again.
    fn record(&mut self, entry: &Running, result: Result<StopResult, ProcError>) {
        match result {
            Ok(StopResult::Stopped) => self.stopped += 1,
            Ok(StopResult::AlreadyGone) => self.already_gone += 1,
            Ok(StopResult::NotOurs) => self.not_ours += 1,
            Err(_) => self.kept.push(entry.clone()),
        }
    }
}

/// Stops each entry whose PID and creation time still match, and only those.
pub fn cleanup_leftovers(api: &dyn ProcessApi, session: &[Running]) -> Cleanup {
    let mut cleanup = Cleanup::default();
    for entry in session {
        cleanup.record(entry, stop_matching(api, entry.proc));
    }
    cleanup
}

/// The arguments for a stand-in, one `OsString` each: `--title <title>`, then `--icon <path>`
/// when there is an icon, then `--max-minutes <n>`.
pub fn stand_in_args(title: &str, icon: Option<&Path>, max_minutes: u32) -> Vec<OsString> {
    let mut args = vec![OsString::from("--title"), OsString::from(title)];
    if let Some(icon) = icon {
        // The path goes through as the OS string it is, so no name is mangled on the way.
        args.push(OsString::from("--icon"));
        args.push(icon.as_os_str().to_owned());
    }
    args.push(OsString::from("--max-minutes"));
    args.push(OsString::from(max_minutes.to_string()));
    args
}
