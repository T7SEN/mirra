// SPDX-License-Identifier: GPL-3.0-or-later
// Mirra by T7SEN (https://github.com/T7SEN). Attribution term: see NOTICE.

//! The tracker itself and its session file. Every stop goes through `stop_matching`, so the PID
//! and creation time rule holds for the running game and for the leftovers alike.

use std::path::{Path, PathBuf};

use super::{
    Cleanup, Opened, ProcError, ProcessApi, Running, SESSION_BAD_PATH, SESSION_PATH, StartRequest,
    Started, StopResult, TrackerEnv, TrackerError, cleanup_leftovers, stand_in_args, stop_matching,
};
use crate::traits::{Fs, FsError};

/// Tracks the one stand-in Mirra runs at a time.
#[derive(Debug)]
pub struct Tracker {
    games_root: PathBuf,
    current: Option<Running>,
    leftovers: Vec<Running>,
}

fn encode_session(entries: &[&Running]) -> Result<Vec<u8>, FsError> {
    serde_json::to_vec(entries).map_err(|e| FsError::Io(e.to_string()))
}

/// Reads the last session. A file that does not parse is moved aside so it is never lost, and
/// counts as empty.
fn read_session(fs: &dyn Fs) -> Result<Vec<Running>, TrackerError> {
    let bytes = match fs.read(Path::new(SESSION_PATH)) {
        Ok(bytes) => bytes,
        Err(FsError::NotFound) => return Ok(Vec::new()),
        Err(e) => return Err(TrackerError::SessionUnreadable(e)),
    };
    match serde_json::from_slice::<Vec<Running>>(&bytes) {
        Ok(entries) => Ok(entries),
        Err(_) => {
            fs.rename(Path::new(SESSION_PATH), Path::new(SESSION_BAD_PATH))
                .map_err(TrackerError::SessionSetAside)?;
            Ok(Vec::new())
        }
    }
}

impl Tracker {
    /// The only way to get a tracker, so no start can rewrite the session file before the
    /// leftovers in it were handled. Reads `session.json` (missing means empty; a file that does
    /// not parse is renamed to `session.bad.json` and counts as empty), runs
    /// `cleanup_leftovers`, keeps the entries it could not stop and rewrites the file.
    /// `games_root` is the absolute `data\games` folder.
    pub fn open(
        env: &TrackerEnv<'_>,
        games_root: PathBuf,
    ) -> Result<(Tracker, Cleanup), TrackerError> {
        let session = read_session(env.fs)?;
        let mut cleanup = cleanup_leftovers(env.api, &session);
        let tracker = Tracker {
            games_root,
            current: None,
            leftovers: cleanup.kept.clone(),
        };
        // The tracker is still usable without the rewrite: the stale entries fail the creation
        // time check at the next startup, so the caller only needs to hear about it.
        cleanup.save_error = tracker.save(env.fs).err();
        Ok((tracker, cleanup))
    }

    /// The leftovers stay listed next to the current stand-in, so a crash before they are
    /// stopped still leaves the next startup a record of every process Mirra may have left.
    fn save(&self, fs: &dyn Fs) -> Result<(), FsError> {
        let entries: Vec<&Running> = self.leftovers.iter().chain(self.current.as_ref()).collect();
        let bytes = encode_session(&entries)?;
        fs.write_atomic(Path::new(SESSION_PATH), &bytes)
    }

    /// The caller saves afterwards, because a start writes the file once for the stop and the
    /// spawn together. On an error the record stays, since the process may still be running.
    fn stop_current(&mut self, api: &dyn ProcessApi) -> Result<StopResult, ProcError> {
        let Some(running) = &self.current else {
            return Ok(StopResult::AlreadyGone);
        };
        let result = stop_matching(api, running.proc)?;
        self.current = None;
        Ok(result)
    }

    /// Tries the leftovers again with the startup's own rules. An entry leaves only on an answer;
    /// one whose check or terminate failed stays for the next start, and never holds up this
    /// one, because it still exits by itself at its `--max-minutes`.
    fn retry_leftovers(&mut self, api: &dyn ProcessApi) -> Cleanup {
        let retried = cleanup_leftovers(api, &self.leftovers);
        self.leftovers.clone_from(&retried.kept);
        retried
    }

    /// Starts a stand-in for `req.game`. A game already running is stopped first; if that stop
    /// fails, nothing new starts. The leftovers the startup could not stop are then tried again,
    /// and the start goes ahead whatever they do. The exe path comes from `game_path` under the
    /// games root; installing the stand-in copy there is the shell's job. If the session file
    /// cannot be saved after the spawn, the new stand-in is stopped again and the error says
    /// whether that worked.
    pub fn start(
        &mut self,
        env: &TrackerEnv<'_>,
        req: &StartRequest<'_>,
    ) -> Result<Started, TrackerError> {
        // The path is checked before the running game is stopped, so a request that cannot start
        // leaves everything as it was.
        let exe = crate::exe_safety::game_path(&self.games_root, req.game.id, req.target)
            .ok_or(TrackerError::UnsafePath)?;
        let cwd = exe.parent().ok_or(TrackerError::UnsafePath)?.to_path_buf();

        let had_previous = self.current.is_some();
        self.stop_current(env.api)
            .map_err(TrackerError::PreviousNotStopped)?;
        let retried = self.retry_leftovers(env.api);
        let leftovers_changed = retried.stopped + retried.already_gone + retried.not_ours > 0;

        let args = stand_in_args(req.title, req.icon, req.max_minutes);
        let proc = match env.api.spawn(&exe, &args, &cwd) {
            Ok(proc) => proc,
            Err(e) => {
                if had_previous || leftovers_changed {
                    // The spawn error is the one to report. A file that still lists a stopped
                    // process is harmless: its creation time no longer matches at the next
                    // startup.
                    let _ = self.save(env.fs);
                }
                return Err(TrackerError::Proc(e));
            }
        };

        let running = Running {
            game_id: req.game.id,
            proc,
            started_at: env.clock.now(),
        };
        self.current = Some(running.clone());
        if let Err(error) = self.save(env.fs) {
            // A stand-in the session file does not list would survive a crash unseen, so it is
            // stopped again; the record stays only while it may still be running.
            let found = self.stop_current(env.api).ok();
            return Err(TrackerError::SessionNotSaved {
                still_running: found.is_none(),
                found,
                error,
            });
        }
        Ok(Started { running, retried })
    }

    /// Stops the stand-in of `game_id` after a PID and creation time match. A failed check or
    /// terminate keeps the record, returns the error and leaves the session file as it was.
    /// `SessionNotSaved` says what the stop found in `found`, and only the file write failed.
    pub fn stop(&mut self, env: &TrackerEnv<'_>, game_id: u64) -> Result<StopResult, TrackerError> {
        if !self.holds(game_id) {
            return Ok(StopResult::AlreadyGone);
        }
        let result = self.stop_current(env.api)?;
        if let Err(error) = self.save(env.fs) {
            return Err(TrackerError::SessionNotSaved {
                still_running: self.holds(game_id),
                found: Some(result),
                error,
            });
        }
        Ok(result)
    }

    /// True only when the tracker holds a record for `game_id` and the process holding its PID
    /// has the recorded creation time. An error means the check could not be made; the record
    /// stays either way.
    pub fn is_alive(&self, api: &dyn ProcessApi, game_id: u64) -> Result<bool, ProcError> {
        let Some(running) = self.current.as_ref().filter(|r| r.game_id == game_id) else {
            return Ok(false);
        };
        match api.open(running.proc.pid)? {
            Opened::Gone | Opened::Denied => Ok(false),
            Opened::Open(handle) => Ok(handle.creation_time()? == running.proc.created),
        }
    }

    fn holds(&self, game_id: u64) -> bool {
        self.current
            .as_ref()
            .is_some_and(|running| running.game_id == game_id)
    }

    /// Stops the current stand-in and every leftover, each only on a PID and creation time
    /// match, then saves once. The shell calls it before deleting the stand-in copies, because a
    /// running copy keeps its file locked. Every entry is counted, a failed one included: one
    /// whose check or terminate failed is listed in `kept` and stays in the tracker, and a failed
    /// save is in `save_error`.
    pub fn stop_all(&mut self, env: &TrackerEnv<'_>) -> Cleanup {
        let mut cleanup = cleanup_leftovers(env.api, &self.leftovers);
        self.leftovers.clone_from(&cleanup.kept);
        if let Some(running) = self.current.clone() {
            cleanup.record(&running, self.stop_current(env.api));
        }
        cleanup.save_error = self.save(env.fs).err();
        cleanup
    }

    /// The stand-ins a startup or start could not stop yet, as the session file lists them, so
    /// the shell can log them after any call, a failed one included.
    pub fn leftovers(&self) -> &[Running] {
        &self.leftovers
    }

    /// The stand-in running now, if any.
    pub fn current(&self) -> Option<&Running> {
        self.current.as_ref()
    }
}
