// SPDX-License-Identifier: GPL-3.0-or-later
// Mirra by T7SEN (https://github.com/T7SEN). Attribution term: see NOTICE.

//! Mirra's small log, `data\logs\mirra.log`: the startup time, the startup cleanup and errors,
//! never game history. Lines are appended rather than written atomically, because a lost last
//! line costs nothing and a rewrite per line would cost a full copy. Past `LOG_CAP` the file
//! becomes `mirra.old.log`, so the two together stay near 2 MiB.

use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock, PoisonError};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::paths::LOGS_DIR;

pub const LOG_FILE: &str = "mirra.log";
pub const OLD_LOG_FILE: &str = "mirra.old.log";
pub const LOG_CAP: u64 = 1024 * 1024;

/// 100 ns ticks from 1601-01-01, where FILETIME counts from, to the Unix epoch.
const FILETIME_UNIX_OFFSET: u64 = 116_444_736_000_000_000;

struct Logger {
    dir: PathBuf,
    /// Text that names the user (their profile path), and what replaces it in a line.
    hidden: Vec<(String, &'static str)>,
    /// Two threads appending at once could interleave a rotation with a write.
    write: Mutex<()>,
}

static LOGGER: OnceLock<Logger> = OnceLock::new();

/// The prefixes `scrub` hides: the data root first, because it sits inside the profile.
pub fn hidden_prefixes(root: &Path, profile: Option<&str>) -> Vec<(String, &'static str)> {
    let mut hidden = vec![(root.display().to_string(), "<data>")];
    if let Some(profile) = profile.filter(|p| !p.is_empty()) {
        hidden.push((profile.to_string(), "<home>"));
    }
    hidden
}

/// One line with no path that names the user or a game: an error's text can carry a full
/// path, and the log is meant to be safe to paste into an issue.
pub fn scrub(text: &str, hidden: &[(String, &'static str)]) -> String {
    let mut line = text.replace(['\r', '\n'], " ");
    for (prefix, label) in hidden {
        line = line.replace(prefix.as_str(), label);
    }
    hide_games(&line)
}

/// A path under `<data>\games\` names the game by its id and executable, which is game
/// history, so the rest of the path goes, up to the quote or `": "` that ends it.
fn hide_games(line: &str) -> String {
    const GAMES: &str = "<data>\\games\\";
    let mut out = String::with_capacity(line.len());
    let mut rest = line;
    while let Some(at) = rest.find(GAMES) {
        let (head, tail) = rest.split_at(at + GAMES.len());
        out.push_str(head);
        out.push_str("<game>");
        let end = [tail.find('"'), tail.find('\''), tail.find(": ")]
            .into_iter()
            .flatten()
            .min()
            .unwrap_or(tail.len());
        rest = tail.split_at(end).1;
    }
    out.push_str(rest);
    out
}

/// Appends `line` to `dir\mirra.log`, first renaming a file that would pass `cap` to
/// `mirra.old.log`, which replaces the older one.
pub fn append_capped(dir: &Path, line: &str, cap: u64) -> io::Result<()> {
    let path = dir.join(LOG_FILE);
    let size = fs::metadata(&path).map_or(0, |meta| meta.len());
    let adding = u64::try_from(line.len())
        .unwrap_or(u64::MAX)
        .saturating_add(1);
    if size > 0 && size.saturating_add(adding) > cap {
        fs::rename(&path, dir.join(OLD_LOG_FILE))?;
    }
    let mut file = OpenOptions::new().create(true).append(true).open(&path)?;
    writeln!(file, "{line}")
}

/// Starts logging into `root\logs`. A second call keeps the first root.
pub fn init(root: &Path) {
    let profile = std::env::var("USERPROFILE").ok();
    let _ = LOGGER.set(Logger {
        dir: root.join(LOGS_DIR),
        hidden: hidden_prefixes(root, profile.as_deref()),
        write: Mutex::new(()),
    });
}

fn unix_secs(now: SystemTime) -> u64 {
    now.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// Appends one line, stamped with Unix seconds. A log that cannot be written is skipped: the
/// log must never be the reason Mirra stops.
pub fn line(text: &str) {
    let Some(logger) = LOGGER.get() else {
        return;
    };
    let _write = logger.write.lock().unwrap_or_else(PoisonError::into_inner);
    let stamped = format!(
        "{} {}",
        unix_secs(SystemTime::now()),
        scrub(text, &logger.hidden)
    );
    let _ = append_capped(&logger.dir, &stamped, LOG_CAP);
}

/// Logs a failure with what Mirra was doing when it happened.
pub fn error(context: &str, error: &dyn std::fmt::Display) {
    line(&format!("error {context}: {error}"));
}

/// Milliseconds from the process's creation (a FILETIME, as `GetProcessTimes` gives it) to
/// `now`, for the `startup_ms` line. `None` when the clock reads before either point.
pub fn startup_ms(created: u64, now: SystemTime) -> Option<u64> {
    let since_unix = now.duration_since(UNIX_EPOCH).ok()?;
    let ticks = u64::try_from(since_unix.as_nanos() / 100)
        .ok()?
        .checked_add(FILETIME_UNIX_OFFSET)?;
    Some(ticks.checked_sub(created)? / 10_000)
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    type TestResult = Result<(), Box<dyn std::error::Error>>;

    #[test]
    fn log_rotates_past_the_cap() -> TestResult {
        let tmp = tempfile::tempdir()?;
        let dir = tmp.path();
        append_capped(dir, "first", 18)?;
        append_capped(dir, "second", 18)?;
        assert_eq!(fs::read_to_string(dir.join(LOG_FILE))?, "first\nsecond\n");
        // 13 bytes held, 6 more would pass 18: the file moves aside and starts again.
        append_capped(dir, "third", 18)?;
        assert_eq!(fs::read_to_string(dir.join(LOG_FILE))?, "third\n");
        assert_eq!(
            fs::read_to_string(dir.join(OLD_LOG_FILE))?,
            "first\nsecond\n"
        );
        // A second rotation replaces the old file rather than failing on it.
        append_capped(dir, "fourth-line-long", 18)?;
        assert_eq!(fs::read_to_string(dir.join(OLD_LOG_FILE))?, "third\n");
        assert_eq!(
            fs::read_to_string(dir.join(LOG_FILE))?,
            "fourth-line-long\n"
        );
        Ok(())
    }

    #[test]
    fn log_hides_the_user_paths() {
        let root = Path::new(r"E:\Profiles\someone\AppData\Local\Mirra-dev\data");
        let hidden = hidden_prefixes(root, Some(r"E:\Profiles\someone"));
        let line = scrub(
            "could not write E:\\Profiles\\someone\\AppData\\Local\\Mirra-dev\\data\\settings.json\r\n\
             and E:\\Profiles\\someone\\Desktop",
            &hidden,
        );
        assert_eq!(
            line,
            r"could not write <data>\settings.json  and <home>\Desktop"
        );
        assert!(!line.contains("someone"));
        // A stand-in's path names the game, so everything after games\ goes.
        let line = scrub(
            "could not create \"E:\\Profiles\\someone\\AppData\\Local\\Mirra-dev\\data\\games\\42\\My Game\\x.exe\": denied; \
             E:\\Profiles\\someone\\AppData\\Local\\Mirra-dev\\data\\games\\7\\y.exe: busy",
            &hidden,
        );
        assert_eq!(
            line,
            r#"could not create "<data>\games\<game>": denied; <data>\games\<game>: busy"#
        );
        // No profile known: the data root is still hidden.
        assert_eq!(hidden_prefixes(root, Some("")).len(), 1);
    }

    #[test]
    fn startup_ms_counts_from_the_process_start() -> TestResult {
        let now = UNIX_EPOCH + Duration::from_secs(1_800_000_000);
        let now_ticks = 1_800_000_000 * 10_000_000 + FILETIME_UNIX_OFFSET;
        // Created 0.25 s before now.
        assert_eq!(startup_ms(now_ticks - 2_500_000, now), Some(250));
        assert_eq!(startup_ms(now_ticks, now), Some(0));
        // A creation time after now is a clock change, not a negative startup.
        assert_eq!(startup_ms(now_ticks + 1, now), None);
        assert_eq!(startup_ms(0, UNIX_EPOCH - Duration::from_secs(1)), None);
        Ok(())
    }
}
