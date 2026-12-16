// SPDX-License-Identifier: GPL-3.0-or-later
// Mirra by T7SEN (https://github.com/T7SEN). Attribution term: see NOTICE.

//! In-memory fakes for the core traits, shared by the integration tests. Each test file uses
//! only some of them, so unused ones are allowed.

#![allow(dead_code)]

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, VecDeque};
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use mirra_core::catalog::CACHE_PATH;
use mirra_core::{Clock, FetchError, Fetcher, Fs, FsError, Game};

mod process;

// Test files that start no process do not use these.
#[allow(unused_imports)]
pub use process::{FakeProcessApi, SpawnCall};

/// A fixed starting point, so no test depends on the real clock.
pub fn base_time() -> SystemTime {
    SystemTime::UNIX_EPOCH + Duration::from_secs(1_800_000_000)
}

pub fn hours(count: u64) -> Duration {
    Duration::from_secs(count * 60 * 60)
}

/// A list in Discord's shape holding `count` launchable games, with ids from `first_id` up.
pub fn numbered_list(first_id: u64, count: u64) -> Vec<u8> {
    let entries: Vec<String> = (first_id..first_id + count)
        .map(|id| {
            format!(
                r#"{{"id":"{id}","name":"Game {id}","executables":[{{"is_launcher":false,"name":"game{id}.exe","os":"win32"}}],"aliases":[]}}"#
            )
        })
        .collect();
    format!("[{}]", entries.join(",")).into_bytes()
}

/// A file system whose cache holds `games`, written `age` before `base_time`, and the bytes it
/// holds.
pub fn fs_with_games(games: &[Game], age: Duration) -> Result<(MemFs, Vec<u8>), postcard::Error> {
    let fs = MemFs::new(base_time());
    let bytes = postcard::to_allocvec(games)?;
    fs.insert(Path::new(CACHE_PATH), &bytes, base_time() - age);
    Ok((fs, bytes))
}

/// Files with contents and modified times. `write_atomic` goes through a `<path>.tmp` entry the
/// way the real one does, and logs it, so a test can check the temp file did not stay behind.
pub struct MemFs {
    files: RefCell<HashMap<PathBuf, (Vec<u8>, SystemTime)>>,
    temp_log: RefCell<Vec<PathBuf>>,
    now: Cell<SystemTime>,
    writes: Cell<usize>,
    fail_writes: Cell<bool>,
}

impl MemFs {
    pub fn new(now: SystemTime) -> Self {
        Self {
            files: RefCell::new(HashMap::new()),
            temp_log: RefCell::new(Vec::new()),
            now: Cell::new(now),
            writes: Cell::new(0),
            fail_writes: Cell::new(false),
        }
    }

    /// The modified time the next `write_atomic` stamps on its file.
    pub fn set_now(&self, now: SystemTime) {
        self.now.set(now);
    }

    /// Makes every later `write_atomic` fail without touching any file.
    pub fn set_fail_writes(&self, fail: bool) {
        self.fail_writes.set(fail);
    }

    pub fn insert(&self, rel: &Path, bytes: &[u8], modified: SystemTime) {
        self.files
            .borrow_mut()
            .insert(rel.to_path_buf(), (bytes.to_vec(), modified));
    }

    pub fn contents(&self, rel: &Path) -> Option<Vec<u8>> {
        self.files.borrow().get(rel).map(|(bytes, _)| bytes.clone())
    }

    pub fn exists(&self, rel: &Path) -> bool {
        self.files.borrow().contains_key(rel)
    }

    pub fn paths(&self) -> Vec<PathBuf> {
        self.files.borrow().keys().cloned().collect()
    }

    /// Every temp name `write_atomic` wrote, in order.
    pub fn temp_names(&self) -> Vec<PathBuf> {
        self.temp_log.borrow().clone()
    }

    /// Calls to `write_atomic`, failed ones included.
    pub fn write_count(&self) -> usize {
        self.writes.get()
    }
}

pub fn temp_name(rel: &Path) -> PathBuf {
    let mut name = OsString::from(rel.as_os_str());
    name.push(".tmp");
    PathBuf::from(name)
}

impl Fs for MemFs {
    fn read(&self, rel: &Path) -> Result<Vec<u8>, FsError> {
        self.contents(rel).ok_or(FsError::NotFound)
    }

    fn write_atomic(&self, rel: &Path, bytes: &[u8]) -> Result<(), FsError> {
        self.writes.set(self.writes.get() + 1);
        if self.fail_writes.get() {
            return Err(FsError::Io("write refused by the test".to_owned()));
        }
        let temp = temp_name(rel);
        let now = self.now.get();
        let mut files = self.files.borrow_mut();
        files.insert(temp.clone(), (bytes.to_vec(), now));
        self.temp_log.borrow_mut().push(temp.clone());
        if let Some(entry) = files.remove(&temp) {
            files.insert(rel.to_path_buf(), entry);
        }
        Ok(())
    }

    fn modified(&self, rel: &Path) -> Option<SystemTime> {
        self.files.borrow().get(rel).map(|(_, modified)| *modified)
    }

    fn rename(&self, from: &Path, to: &Path) -> Result<(), FsError> {
        let mut files = self.files.borrow_mut();
        let entry = files.remove(from).ok_or(FsError::NotFound)?;
        files.insert(to.to_path_buf(), entry);
        Ok(())
    }
}

/// Answers each call with the next scripted result, then `Offline` once the script runs out.
pub struct FakeFetcher {
    results: RefCell<VecDeque<Result<Vec<u8>, FetchError>>>,
    calls: Cell<usize>,
}

impl FakeFetcher {
    pub fn new(results: Vec<Result<Vec<u8>, FetchError>>) -> Self {
        Self {
            results: RefCell::new(results.into()),
            calls: Cell::new(0),
        }
    }

    pub fn offline() -> Self {
        Self::new(Vec::new())
    }

    pub fn returning(bytes: &[u8]) -> Self {
        Self::new(vec![Ok(bytes.to_vec())])
    }

    pub fn calls(&self) -> usize {
        self.calls.get()
    }
}

impl Fetcher for FakeFetcher {
    fn fetch_detectable(&self) -> Result<Vec<u8>, FetchError> {
        self.calls.set(self.calls.get() + 1);
        self.results
            .borrow_mut()
            .pop_front()
            .unwrap_or(Err(FetchError::Offline))
    }
}

/// Fails the test if the network is touched at all.
pub struct PanicFetcher;

impl Fetcher for PanicFetcher {
    #[allow(
        clippy::panic,
        reason = "a call is exactly the failure this fake exists to report"
    )]
    fn fetch_detectable(&self) -> Result<Vec<u8>, FetchError> {
        panic!("the fetcher was called");
    }
}

pub struct FakeClock {
    now: Cell<SystemTime>,
}

impl FakeClock {
    pub fn new(now: SystemTime) -> Self {
        Self {
            now: Cell::new(now),
        }
    }

    pub fn set(&self, now: SystemTime) {
        self.now.set(now);
    }
}

impl Clock for FakeClock {
    fn now(&self) -> SystemTime {
        self.now.get()
    }
}
