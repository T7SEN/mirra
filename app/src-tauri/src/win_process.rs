// SPDX-License-Identifier: GPL-3.0-or-later
// Mirra by T7SEN (https://github.com/T7SEN). Attribution term: see NOTICE.

//! `ProcessApi` on Windows (REQ-SHELL-07): `CreateProcessW` to start a stand-in,
//! `GetProcessTimes` for its creation time, `TerminateProcess` only through the handle the
//! tracker checked. Also the startup error box, so the shell's unsafe code stays in this file.

use std::ffi::{OsStr, OsString};
use std::io;
use std::os::windows::ffi::OsStrExt;
use std::path::Path;
use std::ptr::{null, null_mut};

use mirra_core::{Opened, ProcError, ProcHandle, ProcId, ProcessApi};
use windows_sys::Win32::Foundation::{
    CloseHandle, ERROR_ACCESS_DENIED, ERROR_INVALID_PARAMETER, FILETIME, HANDLE, WAIT_OBJECT_0,
    WAIT_TIMEOUT,
};
use windows_sys::Win32::System::Threading::{
    CreateProcessW, GetCurrentProcess, GetProcessTimes, OpenProcess, PROCESS_INFORMATION,
    PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE, PROCESS_TERMINATE, STARTUPINFOW,
    TerminateProcess, WaitForSingleObject,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    MB_ICONERROR, MB_OK, MB_SETFOREGROUND, MessageBoxW,
};

const QUOTE: u16 = b'"' as u16;
const BACKSLASH: u16 = b'\\' as u16;
const SPACE: u16 = b' ' as u16;
/// `CreateProcessW` takes at most this many UTF-16 units of command line, the NUL included.
const MAX_COMMAND_LINE: usize = 32_767;
/// `TerminateProcess` returns before the process is gone; a stop waits this long so the copy's
/// file is unlocked again before the shell may delete it.
const TERMINATE_WAIT_MS: u32 = 5_000;
/// The exit code a stopped stand-in reports.
const STOPPED_EXIT_CODE: u32 = 1;

/// The Windows process API. Holds nothing; every call opens and closes its own handles.
#[derive(Clone, Copy, Debug, Default)]
pub struct WinProcessApi;

/// A process or thread handle that is closed when it goes out of scope, so every return path
/// closes it. Never holds the `GetCurrentProcess` pseudo handle.
struct OwnedHandle(HANDLE);

impl Drop for OwnedHandle {
    fn drop(&mut self) {
        // SAFETY: the handle came from a successful CreateProcessW or OpenProcess, is owned by
        // this guard alone and is closed exactly once, here.
        let _ = unsafe { CloseHandle(self.0) };
    }
}

impl OwnedHandle {
    /// Waits up to `ms` for the process to exit; `WAIT_OBJECT_0` means it has.
    fn wait(&self, ms: u32) -> u32 {
        // SAFETY: the handle is live and was opened with SYNCHRONIZE access, or came from
        // CreateProcessW, which grants full access.
        unsafe { WaitForSingleObject(self.0, ms) }
    }
}

/// An open process, checked and ended through the one handle `open` returned.
struct WinProcHandle(OwnedHandle);

impl ProcHandle for WinProcHandle {
    fn creation_time(&self) -> Result<u64, ProcError> {
        creation_time_of(self.0.0).map_err(|e| ProcError::Query(e.to_string()))
    }

    fn terminate(&self) -> Result<(), ProcError> {
        // SAFETY: the handle is live and was opened with PROCESS_TERMINATE access.
        let ok = unsafe { TerminateProcess(self.0.0, STOPPED_EXIT_CODE) };
        if ok == 0 {
            let error = io::Error::last_os_error();
            // A process already on its way out refuses TerminateProcess; once it has exited, the
            // stop got what it asked for.
            if self.0.wait(0) == WAIT_OBJECT_0 {
                return Ok(());
            }
            return Err(ProcError::Terminate(error.to_string()));
        }
        // The terminate call went through, so a slow exit is still a stop; the copy stays locked
        // a little longer at worst.
        let _ = self.0.wait(TERMINATE_WAIT_MS);
        Ok(())
    }
}

fn filetime_to_u64(time: FILETIME) -> u64 {
    (u64::from(time.dwHighDateTime) << 32) | u64::from(time.dwLowDateTime)
}

/// The creation time of the process `handle` holds, as the FILETIME the tracker records.
fn creation_time_of(handle: HANDLE) -> io::Result<u64> {
    let mut created = FILETIME::default();
    let mut exited = FILETIME::default();
    let mut kernel = FILETIME::default();
    let mut user = FILETIME::default();
    // SAFETY: the four pointers are to live local FILETIMEs; an invalid handle only makes the
    // call fail, which is checked below.
    let ok = unsafe { GetProcessTimes(handle, &mut created, &mut exited, &mut kernel, &mut user) };
    if ok == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(filetime_to_u64(created))
}

/// The creation time of Mirra's own process, for the startup time in the log.
pub fn current_process_created() -> Option<u64> {
    // SAFETY: GetCurrentProcess has no preconditions; its pseudo handle needs no closing.
    let me = unsafe { GetCurrentProcess() };
    creation_time_of(me).ok()
}

/// `value` as a NUL-terminated UTF-16 string. A NUL inside would cut it short, so it is refused.
/// An error box with an OK button, for a failure before Mirra has a tray or a window. Waits
/// until the user closes it.
pub fn error_box(title: &str, text: &str) {
    let title = nul_terminated(title);
    let text = nul_terminated(text);
    // SAFETY: both pointers point to NUL-terminated UTF-16 buffers that live past the call, and
    // a null owner window is allowed.
    unsafe {
        MessageBoxW(
            null_mut(),
            text.as_ptr(),
            title.as_ptr(),
            MB_OK | MB_ICONERROR | MB_SETFOREGROUND,
        );
    }
}

/// UTF-16 with a closing NUL. An inner NUL only cuts the text short, which is harmless here.
fn nul_terminated(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

fn to_wide(value: &OsStr, what: &str) -> Result<Vec<u16>, ProcError> {
    let mut wide: Vec<u16> = value.encode_wide().collect();
    if wide.contains(&0) {
        return Err(ProcError::Spawn(format!(
            "the {what} holds a NUL character"
        )));
    }
    wide.push(0);
    Ok(wide)
}

/// Appends `arg` in quotes with the C runtime's rules: backslashes count only before a quote,
/// where they are doubled and the quote is escaped.
fn push_quoted(line: &mut Vec<u16>, arg: &OsStr) {
    line.push(QUOTE);
    let mut backslashes = 0;
    for unit in arg.encode_wide() {
        if unit == BACKSLASH {
            backslashes += 1;
            continue;
        }
        let run = if unit == QUOTE {
            backslashes * 2 + 1
        } else {
            backslashes
        };
        line.extend(std::iter::repeat_n(BACKSLASH, run));
        backslashes = 0;
        line.push(unit);
    }
    // Doubled, so the closing quote still ends the argument.
    line.extend(std::iter::repeat_n(BACKSLASH, backslashes * 2));
    line.push(QUOTE);
}

/// The command line for `exe` and `args`, NUL-terminated, as `CreateProcessW` takes it. The
/// program name is quoted without escapes, because Windows reads it up to the next quote; every
/// argument is quoted, an empty one included. `spawn` refuses a NUL anywhere and a quote in
/// `exe` before it calls this, since neither survives a command line.
pub fn command_line(exe: &Path, args: &[OsString]) -> Vec<u16> {
    let mut line = vec![QUOTE];
    line.extend(exe.as_os_str().encode_wide());
    line.push(QUOTE);
    for arg in args {
        line.push(SPACE);
        push_quoted(&mut line, arg);
    }
    line.push(0);
    line
}

/// Opens `pid` with the rights a check and a stop need, or returns the OS error.
fn open_process(pid: u32) -> io::Result<OwnedHandle> {
    let access = PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_TERMINATE | PROCESS_SYNCHRONIZE;
    // SAFETY: OpenProcess takes plain values; a failure returns null, checked below.
    let handle = unsafe { OpenProcess(access, 0, pid) };
    if handle.is_null() {
        return Err(io::Error::last_os_error());
    }
    Ok(OwnedHandle(handle))
}

/// Win32 error codes are u32 and `raw_os_error` gives i32; the codes compared here are small.
fn is_os_error(error: &io::Error, code: u32) -> bool {
    error
        .raw_os_error()
        .is_some_and(|raw| u32::try_from(raw).is_ok_and(|raw| raw == code))
}

impl ProcessApi for WinProcessApi {
    fn spawn(&self, exe: &Path, args: &[OsString], cwd: &Path) -> Result<ProcId, ProcError> {
        let application = to_wide(exe.as_os_str(), "program path")?;
        let directory = to_wide(cwd.as_os_str(), "working folder")?;
        if application.contains(&QUOTE) {
            return Err(ProcError::Spawn("the program path holds a quote".into()));
        }
        for arg in args {
            to_wide(arg, "argument list")?;
        }
        let mut line = command_line(exe, args);
        if line.len() > MAX_COMMAND_LINE {
            return Err(ProcError::Spawn("the command line is too long".into()));
        }

        let startup = STARTUPINFOW {
            cb: size_of::<STARTUPINFOW>() as u32,
            ..Default::default()
        };
        let mut info = PROCESS_INFORMATION::default();
        // SAFETY: `application` and `directory` are NUL-terminated and outlive the call; `line`
        // is a mutable NUL-terminated buffer, which CreateProcessW may write to; `startup` and
        // `info` are live locals of the expected types. Null attributes and environment mean
        // the defaults, and no handle is inherited. The application name is given, so nothing
        // is searched for on the path.
        let ok = unsafe {
            CreateProcessW(
                application.as_ptr(),
                line.as_mut_ptr(),
                null(),
                null(),
                0,
                0,
                null(),
                directory.as_ptr(),
                &startup,
                &mut info,
            )
        };
        if ok == 0 {
            return Err(ProcError::Spawn(io::Error::last_os_error().to_string()));
        }
        let process = OwnedHandle(info.hProcess);
        drop(OwnedHandle(info.hThread));

        match creation_time_of(process.0) {
            Ok(created) => Ok(ProcId {
                pid: info.dwProcessId,
                created,
            }),
            Err(error) => {
                // Without a creation time the tracker could never stop it, so it is ended now,
                // through the handle CreateProcessW gave, which can only hold this process.
                // SAFETY: the handle is live and has full access to the process just created.
                let _ = unsafe { TerminateProcess(process.0, STOPPED_EXIT_CODE) };
                Err(ProcError::Spawn(error.to_string()))
            }
        }
    }

    fn open(&self, pid: u32) -> Result<Opened<'_>, ProcError> {
        let handle = match open_process(pid) {
            Ok(handle) => handle,
            Err(e) if is_os_error(&e, ERROR_INVALID_PARAMETER) => return Ok(Opened::Gone),
            Err(e) if is_os_error(&e, ERROR_ACCESS_DENIED) => return Ok(Opened::Denied),
            Err(e) => return Err(ProcError::Query(e.to_string())),
        };
        // Another program may keep an exited process open, so the PID alone says nothing.
        match handle.wait(0) {
            WAIT_TIMEOUT => Ok(Opened::Open(Box::new(WinProcHandle(handle)))),
            WAIT_OBJECT_0 => Ok(Opened::Gone),
            _ => Err(ProcError::Query(io::Error::last_os_error().to_string())),
        }
    }
}

#[cfg(all(test, windows))]
#[path = "win_process_tests.rs"]
mod tests;
