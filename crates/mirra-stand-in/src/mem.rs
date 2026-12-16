// SPDX-License-Identifier: GPL-3.0-or-later
// Mirra by T7SEN (https://github.com/T7SEN). Attribution term: see NOTICE.

//! The runtime symbols the compiler expects from a C runtime, which this binary does not link.
//!
//! The copy and fill bodies are inline assembly because LLVM turns a plain byte loop named
//! `memcpy` back into a call to `memcpy`, which would recurse forever. Assembly and volatile
//! reads are opaque to that rewrite.

use core::arch::asm;
use core::ffi::{c_int, c_void};
use core::ptr::read_volatile;

/// Copies `n` bytes from the lowest address up, one byte at a time in address order.
///
/// # Safety
/// Both ranges are valid for `n` bytes. They may overlap only when `dest` is at or below `src`:
/// each source byte is then read before the copy writes to its address.
#[inline(always)]
unsafe fn copy_forward(dest: *mut c_void, src: *const c_void, n: usize) {
    // SAFETY: the caller guarantees both ranges hold `n` bytes and that any overlap has `dest`
    // at or below `src`; the Windows x64 ABI clears the direction flag on entry, so `rep movsb`
    // walks upward in byte order.
    unsafe {
        asm!(
            "rep movsb",
            inout("rcx") n => _,
            inout("rdi") dest => _,
            inout("rsi") src => _,
            options(nostack, preserves_flags)
        );
    }
}

/// # Safety
/// Both ranges are valid for `n` bytes and do not overlap.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn memcpy(dest: *mut c_void, src: *const c_void, n: usize) -> *mut c_void {
    // SAFETY: the caller guarantees both ranges hold `n` bytes and do not overlap, which is
    // stricter than what `copy_forward` asks for.
    unsafe { copy_forward(dest, src, n) };
    dest
}

/// # Safety
/// Both ranges are valid for `n` bytes; they may overlap.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn memmove(dest: *mut c_void, src: *const c_void, n: usize) -> *mut c_void {
    let (d, s) = (dest as usize, src as usize);
    if d <= s || d >= s.wrapping_add(n) {
        // SAFETY: the caller guarantees both ranges hold `n` bytes. Either `dest` is at or below
        // `src`, which `copy_forward` allows, or `dest` starts past the end of `src`, so the
        // ranges do not overlap at all.
        unsafe { copy_forward(dest, src, n) };
        return dest;
    }
    if n == 0 {
        return dest;
    }
    // SAFETY: dest overlaps the tail of src, so the copy runs from the last byte down. The
    // direction flag is set only for this instruction and cleared again, as the ABI requires.
    unsafe {
        asm!(
            "std",
            "rep movsb",
            "cld",
            inout("rcx") n => _,
            inout("rdi") d + n - 1 => _,
            inout("rsi") s + n - 1 => _,
            options(nostack)
        );
    }
    dest
}

/// # Safety
/// `dest` is valid for `n` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn memset(dest: *mut c_void, c: c_int, n: usize) -> *mut c_void {
    // SAFETY: the caller guarantees `dest` holds `n` bytes; C stores the value as unsigned char.
    unsafe {
        asm!(
            "rep stosb",
            inout("rcx") n => _,
            inout("rdi") dest => _,
            in("al") c as u8,
            options(nostack, preserves_flags)
        );
    }
    dest
}

/// # Safety
/// Both ranges are valid for `n` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn memcmp(a: *const c_void, b: *const c_void, n: usize) -> c_int {
    let (a, b) = (a.cast::<u8>(), b.cast::<u8>());
    let mut i = 0;
    while i < n {
        // SAFETY: `i < n` and the caller guarantees both ranges hold `n` bytes.
        let (x, y) = unsafe { (read_volatile(a.add(i)), read_volatile(b.add(i))) };
        if x != y {
            return c_int::from(x) - c_int::from(y);
        }
        i += 1;
    }
    0
}

/// The MSVC linker asks for this marker whenever floating point is used; the C runtime
/// normally defines it.
#[unsafe(no_mangle)]
#[allow(non_upper_case_globals)]
pub static _fltused: i32 = 0;

/// The prebuilt core library carries unwind tables that name the C++ frame handler. Release
/// builds drop them through LTO; unoptimized builds still reference the symbol.
///
/// Returning 1 (ExceptionContinueSearch) is safe: with `panic = "abort"` no Rust frame ever
/// unwinds, and continue-search tells Windows no handler lives in that frame.
#[cfg(debug_assertions)]
#[unsafe(no_mangle)]
pub extern "C" fn __CxxFrameHandler3(
    _record: *mut c_void,
    _frame: *mut c_void,
    _context: *mut c_void,
    _dispatcher: *mut c_void,
) -> c_int {
    1
}
