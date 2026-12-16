// SPDX-License-Identifier: GPL-3.0-or-later
// Mirra by T7SEN (https://github.com/T7SEN). Attribution term: see NOTICE.

#![no_std]
#![no_main]
#![windows_subsystem = "windows"]

mod gdi;
mod mem;
mod paint;
mod window;

use core::mem::MaybeUninit;
use mirra_stand_in::args::{self, Args};
use windows_sys::Win32::System::Environment::GetCommandLineW;
use windows_sys::Win32::System::Threading::ExitProcess;
use windows_sys::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext,
};

/// Windows limits a command line to 32,767 units plus its NUL, so a longer scan means a
/// missing terminator.
const CMDLINE_CAP: usize = 32_768;

// Too large for a stack frame under 4 KiB, the size above which the compiler emits a
// `__chkstk` probe that no runtime here provides.
static mut ARGS: MaybeUninit<Args> = MaybeUninit::uninit();

#[panic_handler]
fn on_panic(_: &core::panic::PanicInfo) -> ! {
    // SAFETY: ExitProcess takes any exit code and never returns.
    unsafe { ExitProcess(1) }
}

// Kept out of line so the parsed arguments never share a frame with the window code.
#[inline(never)]
fn load_args() -> &'static Args {
    // SAFETY: GetCommandLineW has no preconditions; it returns the process's own buffer, which
    // lives until exit, or null.
    let line = unsafe { GetCommandLineW() };
    let mut len = 0;
    // SAFETY: every unit read is before the first NUL, inside the buffer Windows owns.
    while !line.is_null() && len < CMDLINE_CAP && unsafe { *line.add(len) } != 0 {
        len += 1;
    }
    let units: &[u16] = if line.is_null() {
        &[]
    } else {
        // SAFETY: the scan above read `len` initialized units from `line`.
        unsafe { core::slice::from_raw_parts(line, len) }
    };
    let slot = (&raw mut ARGS).cast::<Args>();
    // SAFETY: the stand-in has one thread and this runs once, before anything reads ARGS.
    // Assigning through the pointer lets the call write into the static even without
    // optimization, where a `write(value)` call would hold extra copies on the stack.
    unsafe {
        *slot = args::parse(units);
        &*slot
    }
}

#[unsafe(no_mangle)]
pub extern "system" fn mainCRTStartup() -> ! {
    // SAFETY: called once before any window exists; on failure the window is drawn unscaled.
    unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
    let code = window::run(load_args());
    // SAFETY: ExitProcess takes any exit code and never returns.
    unsafe { ExitProcess(code) }
}
