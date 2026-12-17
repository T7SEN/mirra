// SPDX-License-Identifier: GPL-3.0-or-later
// Mirra by T7SEN (https://github.com/T7SEN). Attribution term: see NOTICE.

//! Windows-only tests of the process API. Every process they start is the self-test stand-in,
//! copied into a temp folder as `mirra-selftest.exe` and stopped by PID and creation time.

use std::error::Error;
use std::ffi::OsString;
use std::os::windows::ffi::OsStrExt;
use std::path::Path;
use std::time::SystemTime;

use mirra_core::process::stand_in_args;
use mirra_core::{Opened, ProcError, ProcId, ProcessApi, Running, cleanup_leftovers};
use tempfile::TempDir;

use super::{WinProcessApi, command_line};
use crate::install::STAND_IN;

type TestResult = Result<(), Box<dyn Error>>;

const SELFTEST_EXE: &str = "mirra-selftest.exe";
const SELFTEST_TITLE: &str = "Mirra self-test";

fn record(proc: ProcId) -> Running {
    Running {
        game_id: 0,
        proc,
        started_at: SystemTime::now(),
    }
}

/// A started self-test stand-in, stopped by PID and creation time when the test ends, a failed
/// test included. Declared after its `TempDir`, so it drops first and the exe is free to delete.
struct SelfTest {
    proc: ProcId,
}

impl Drop for SelfTest {
    fn drop(&mut self) {
        let _ = cleanup_leftovers(&WinProcessApi, &[record(self.proc)]);
    }
}

fn start_selftest(dir: &TempDir) -> Result<SelfTest, Box<dyn Error>> {
    let exe = dir.path().join(SELFTEST_EXE);
    std::fs::write(&exe, STAND_IN)?;
    let args = stand_in_args(SELFTEST_TITLE, None, 1);
    let proc = WinProcessApi.spawn(&exe, &args, dir.path())?;
    eprintln!("started {SELFTEST_EXE}, PID {}", proc.pid);
    Ok(SelfTest { proc })
}

/// What `open` found, with the handle already closed, so tests can compare it.
#[derive(Debug, PartialEq, Eq)]
enum Found {
    Gone,
    Denied,
    Running(u64),
}

fn look(pid: u32) -> Result<Found, ProcError> {
    Ok(match WinProcessApi.open(pid)? {
        Opened::Gone => Found::Gone,
        Opened::Denied => Found::Denied,
        Opened::Open(handle) => Found::Running(handle.creation_time()?),
    })
}

#[test]
fn spawn_and_stop_real_process() -> TestResult {
    let dir = tempfile::tempdir()?;
    let started = start_selftest(&dir)?;
    let proc = started.proc;

    let before = look(proc.pid)?;
    let (matched, while_held) = match WinProcessApi.open(proc.pid)? {
        Opened::Open(handle) => {
            let matched = handle.creation_time()? == proc.created;
            if matched {
                handle.terminate()?;
            }
            // This handle keeps the exited process object alive, so the next open reaches it
            // and must read it as gone from its signaled state.
            (matched, look(proc.pid)?)
        }
        Opened::Gone | Opened::Denied => {
            return Err("the self-test stand-in could not be opened".into());
        }
    };
    let after = look(proc.pid)?;
    drop(started);

    assert_eq!(before, Found::Running(proc.created));
    assert!(
        matched,
        "a fresh open reads the creation time spawn returned"
    );
    assert_eq!(while_held, Found::Gone);
    assert_eq!(after, Found::Gone);
    Ok(())
}

#[test]
fn stop_refuses_foreign_process() -> TestResult {
    let dir = tempfile::tempdir()?;
    let started = start_selftest(&dir)?;
    let proc = started.proc;

    let foreign = ProcId {
        pid: proc.pid,
        created: proc.created.wrapping_add(1),
    };
    let refused = cleanup_leftovers(&WinProcessApi, &[record(foreign)]);
    let after_refusal = look(proc.pid)?;
    let stopped = cleanup_leftovers(&WinProcessApi, &[record(proc)]);
    let after_stop = look(proc.pid)?;
    drop(started);

    assert_eq!(refused.not_ours, 1);
    assert_eq!(refused.stopped, 0);
    assert!(refused.kept.is_empty());
    assert_eq!(after_refusal, Found::Running(proc.created));
    assert_eq!(stopped.stopped, 1);
    assert!(stopped.kept.is_empty());
    assert_eq!(after_stop, Found::Gone);
    Ok(())
}

#[test]
fn start_passes_args() -> TestResult {
    let exe = Path::new(r"C:\Program Files\Mirra Test\mirra-selftest.exe");
    let icon = Path::new(r"E:\Profiles\Some One\AppData\Local\Mirra\data\icons\123 456.png");
    let titles = [
        SELFTEST_TITLE,
        r#"Say "hi" twice"#,
        r#"one\"two"#,
        r#"two\\"three"#,
        r"ends in a backslash\",
        r"ends in two\\",
        r"a\b\\c",
        "tab\tand  two spaces",
        "Pok\u{e9}mon \u{30b2}\u{30fc}\u{30e0} \u{1f3ae}",
        r#"""#,
        r#"\""#,
        "--icon",
    ];
    for title in titles {
        for (icon, minutes) in [(None, 1), (Some(icon), 720), (Some(icon), u32::MAX)] {
            let line = command_line(exe, &stand_in_args(title, icon, minutes));
            assert_eq!(line.last(), Some(&0), "the line is NUL-terminated");
            let parsed = mirra_stand_in::args::parse(&line);

            let want_title: Vec<u16> = title.encode_utf16().collect();
            assert_eq!(
                parsed.title.get(..parsed.title_len),
                Some(want_title.as_slice()),
                "title {title:?}"
            );
            let want_icon: Vec<u16> = icon
                .map(|path| path.as_os_str().encode_wide().collect())
                .unwrap_or_default();
            assert_eq!(
                parsed.icon.get(..parsed.icon_len),
                Some(want_icon.as_slice()),
                "icon with title {title:?}"
            );
            assert_eq!(parsed.max_minutes, minutes, "minutes with title {title:?}");
        }
    }
    Ok(())
}

#[test]
fn spawn_refuses_what_a_command_line_cannot_carry() -> TestResult {
    let dir = tempfile::tempdir()?;
    // Nothing is written to this path: every call below is refused before CreateProcessW.
    let exe = dir.path().join(SELFTEST_EXE);
    let with_nul = vec![OsString::from("--title"), OsString::from("a\0b")];
    let quoted = dir.path().join("a\"b.exe");
    let cases = [
        WinProcessApi.spawn(&exe, &with_nul, dir.path()),
        WinProcessApi.spawn(&quoted, &[], dir.path()),
        WinProcessApi.spawn(&exe, &[OsString::from("x".repeat(40_000))], dir.path()),
    ];
    for result in cases {
        assert!(
            matches!(result, Err(ProcError::Spawn(_))),
            "refused: {result:?}"
        );
    }
    Ok(())
}
