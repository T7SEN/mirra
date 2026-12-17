// SPDX-License-Identifier: GPL-3.0-or-later
// Mirra by T7SEN (https://github.com/T7SEN). Attribution term: see NOTICE.

//! The only ways the core reaches the outside world. The shell implements these for Windows;
//! tests implement them in memory.

use std::path::Path;
use std::time::SystemTime;

/// Files under the data root. Every path is relative to that root.
pub trait Fs {
    fn read(&self, rel: &Path) -> Result<Vec<u8>, FsError>;
    /// Writes a temp file in the same folder, then renames it over the target, so a crash leaves
    /// the old file or the new one, never half of one.
    fn write_atomic(&self, rel: &Path, bytes: &[u8]) -> Result<(), FsError>;
    fn modified(&self, rel: &Path) -> Option<SystemTime>;
    fn rename(&self, from: &Path, to: &Path) -> Result<(), FsError>;
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum FsError {
    #[error("file not found")]
    NotFound,
    #[error("path is outside the data root")]
    OutsideRoot,
    #[error("file system error: {0}")]
    Io(String),
}

pub trait Clock {
    fn now(&self) -> SystemTime;
}

/// Reads Discord's detectable list. The shell's implementation talks to the one allowed URL.
pub trait Fetcher {
    fn fetch_detectable(&self) -> Result<Vec<u8>, FetchError>;
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum FetchError {
    #[error("no connection")]
    Offline,
    #[error("HTTP status {0}")]
    Http(u16),
    #[error("timed out")]
    Timeout,
    /// Discord answered, but the body passed the size cap, so none of it was kept (D-023).
    #[error("the answer passed the size cap")]
    TooLarge,
}
