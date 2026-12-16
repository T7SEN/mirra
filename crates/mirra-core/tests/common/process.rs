// SPDX-License-Identifier: GPL-3.0-or-later
// Mirra by T7SEN (https://github.com/T7SEN). Attribution term: see NOTICE.

//! A fake process table for the tracker tests. It starts nothing real.

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::ffi::OsString;
use std::path::{Path, PathBuf};

use mirra_core::{Opened, ProcError, ProcHandle, ProcId, ProcessApi};

/// One recorded `spawn` call.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SpawnCall {
    pub exe: PathBuf,
    pub args: Vec<OsString>,
    pub cwd: PathBuf,
}

/// A table of `pid -> created`. Every `spawn`, `open` and `terminate` call is logged, so a test
/// can assert that `terminate` never ran on a mismatch.
pub struct FakeProcessApi {
    table: RefCell<HashMap<u32, u64>>,
    denied: RefCell<HashSet<u32>>,
    next_pid: Cell<u32>,
    next_created: Cell<u64>,
    spawns: RefCell<Vec<SpawnCall>>,
    opens: RefCell<Vec<u32>>,
    terminates: RefCell<Vec<u32>>,
    fail_spawn: Cell<bool>,
    fail_open: Cell<bool>,
    fail_query: Cell<bool>,
    fail_terminate: Cell<bool>,
    stuck: RefCell<HashSet<u32>>,
}

impl FakeProcessApi {
    pub fn new() -> Self {
        Self {
            table: RefCell::new(HashMap::new()),
            denied: RefCell::new(HashSet::new()),
            next_pid: Cell::new(1_000),
            next_created: Cell::new(133_000_000_000_000_000),
            spawns: RefCell::new(Vec::new()),
            opens: RefCell::new(Vec::new()),
            terminates: RefCell::new(Vec::new()),
            fail_spawn: Cell::new(false),
            fail_open: Cell::new(false),
            fail_query: Cell::new(false),
            fail_terminate: Cell::new(false),
            stuck: RefCell::new(HashSet::new()),
        }
    }

    /// A process the test puts in the table: a leftover, or another program on a reused PID.
    pub fn insert(&self, pid: u32, created: u64) {
        self.table.borrow_mut().insert(pid, created);
    }

    /// The process holding `pid` exits by itself.
    pub fn exit(&self, pid: u32) {
        self.table.borrow_mut().remove(&pid);
    }

    /// A process the fake refuses to open, as Windows does for another user's process.
    pub fn deny(&self, pid: u32) {
        self.denied.borrow_mut().insert(pid);
    }

    pub fn is_running(&self, pid: u32) -> bool {
        self.table.borrow().contains_key(&pid)
    }

    pub fn set_fail_spawn(&self, fail: bool) {
        self.fail_spawn.set(fail);
    }

    /// Makes every later `open` fail, as when the check itself cannot be made.
    pub fn set_fail_open(&self, fail: bool) {
        self.fail_open.set(fail);
    }

    /// Makes every later creation time read through a handle fail.
    pub fn set_fail_query(&self, fail: bool) {
        self.fail_query.set(fail);
    }

    /// Makes every later `terminate` fail and leave the process running.
    pub fn set_fail_terminate(&self, fail: bool) {
        self.fail_terminate.set(fail);
    }

    /// Makes `terminate` fail for `pid` alone, so one test can mix stops that work with one that
    /// does not.
    pub fn stick(&self, pid: u32) {
        self.stuck.borrow_mut().insert(pid);
    }

    pub fn spawns(&self) -> Vec<SpawnCall> {
        self.spawns.borrow().clone()
    }

    /// PIDs passed to `open`, failed calls included.
    pub fn opens(&self) -> Vec<u32> {
        self.opens.borrow().clone()
    }

    /// PIDs passed to `terminate`, failed calls included.
    pub fn terminates(&self) -> Vec<u32> {
        self.terminates.borrow().clone()
    }
}

impl Default for FakeProcessApi {
    fn default() -> Self {
        Self::new()
    }
}

struct FakeHandle<'a> {
    api: &'a FakeProcessApi,
    pid: u32,
    created: u64,
}

impl ProcHandle for FakeHandle<'_> {
    fn creation_time(&self) -> Result<u64, ProcError> {
        if self.api.fail_query.get() {
            return Err(ProcError::Query("query refused by the test".to_owned()));
        }
        Ok(self.created)
    }

    fn terminate(&self) -> Result<(), ProcError> {
        self.api.terminates.borrow_mut().push(self.pid);
        if self.api.fail_terminate.get() || self.api.stuck.borrow().contains(&self.pid) {
            return Err(ProcError::Terminate(
                "terminate refused by the test".to_owned(),
            ));
        }
        let mut table = self.api.table.borrow_mut();
        // The handle holds this process, so only an entry with the same creation time is ended.
        if table.get(&self.pid) == Some(&self.created) {
            table.remove(&self.pid);
        }
        Ok(())
    }
}

impl ProcessApi for FakeProcessApi {
    fn spawn(&self, exe: &Path, args: &[OsString], cwd: &Path) -> Result<ProcId, ProcError> {
        self.spawns.borrow_mut().push(SpawnCall {
            exe: exe.to_path_buf(),
            args: args.to_vec(),
            cwd: cwd.to_path_buf(),
        });
        if self.fail_spawn.get() {
            return Err(ProcError::Spawn("spawn refused by the test".to_owned()));
        }
        let pid = self.next_pid.get();
        let created = self.next_created.get();
        self.next_pid.set(pid + 4);
        self.next_created.set(created + 1);
        self.table.borrow_mut().insert(pid, created);
        Ok(ProcId { pid, created })
    }

    fn open(&self, pid: u32) -> Result<Opened<'_>, ProcError> {
        self.opens.borrow_mut().push(pid);
        if self.fail_open.get() {
            return Err(ProcError::Query("open refused by the test".to_owned()));
        }
        if self.denied.borrow().contains(&pid) {
            return Ok(Opened::Denied);
        }
        Ok(match self.table.borrow().get(&pid) {
            Some(&created) => Opened::Open(Box::new(FakeHandle {
                api: self,
                pid,
                created,
            })),
            None => Opened::Gone,
        })
    }
}
