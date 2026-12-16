// SPDX-License-Identifier: GPL-3.0-or-later
// Mirra by T7SEN (https://github.com/T7SEN). Attribution term: see NOTICE.

//! The stand-in's one window. GDI+ draws it; plain GDI takes over when GDI+ will not start,
//! so the window still shows. The GDI+ flat API rejects null objects with an error status
//! instead of crashing, so a missing font or brush costs one element, never the process.

use crate::gdi::draw_gdi;
use crate::paint::{draw_plus, finish, prepare, start};
use core::cell::UnsafeCell;
use core::ptr::{null, null_mut};
use mirra_stand_in::args::{Args, timer_ms};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Dwm::{DWMWA_USE_IMMERSIVE_DARK_MODE, DwmSetWindowAttribute};
use windows_sys::Win32::Graphics::Gdi as gdi;
use windows_sys::Win32::Graphics::GdiPlus as gp;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::HiDpi::{AdjustWindowRectExForDpi, GetDpiForWindow};
use windows_sys::Win32::UI::WindowsAndMessaging as wm;
use windows_sys::core::{BOOL, PCWSTR, w};

const STYLE: wm::WINDOW_STYLE =
    wm::WS_OVERLAPPED | wm::WS_CAPTION | wm::WS_SYSMENU | wm::WS_MINIMIZEBOX;
const TIMER_ID: usize = 1;
/// The dark title bar switch on Windows 10 1809 to 1909; 20H1 moved it to attribute 20.
const DWMWA_USE_IMMERSIVE_DARK_MODE_BEFORE_20H1: u32 = 19;

// Logical pixels at 96 dpi; every one is scaled by dpi / 96.
const WIDTH: i32 = 460;
const HEIGHT: i32 = 326;
pub(crate) const PAD: i32 = 32;
pub(crate) const TILE: i32 = 72;
pub(crate) const RADIUS: i32 = 16;
pub(crate) const GAP: i32 = 20;
pub(crate) const DOT: i32 = 8;
pub(crate) const ROW_H: i32 = 20;
pub(crate) const TITLE_GAP: i32 = 10;
pub(crate) const ROW_GAP: i32 = 12;

// Mirage theme as 0xRRGGBB; GDI+ and GDI each convert from this one table.
pub(crate) const COLORS: [u32; 7] = [
    0x0E0F17, 0x171927, 0x262940, 0xECECF6, 0x8A8DA8, 0x8B7CFF, 0x5EE3B1,
];
pub(crate) const BASE: usize = 0;
pub(crate) const SURFACE: usize = 1;
pub(crate) const LINE: usize = 2;
pub(crate) const TEXT: usize = 3;
pub(crate) const MUTED: usize = 4;
pub(crate) const ACCENT: usize = 5;
pub(crate) const OK: usize = 6;

// Font slots as (logical px, semibold).
pub(crate) const FONTS: [(i32, bool); 4] = [(20, true), (30, true), (14, false), (13, false)];
pub(crate) const F_TITLE: usize = 0;
pub(crate) const F_LETTER: usize = 1;
pub(crate) const F_ROW: usize = 2;
pub(crate) const F_BODY: usize = 3;

pub(crate) const NOTE: PCWSTR =
    w!("Part of Mirra. It stays open so Discord shows you as playing, and does nothing else.");

/// The window's dpi, or 96 if Windows cannot say, so nothing is drawn at zero size.
fn dpi_of(hwnd: HWND) -> u32 {
    // SAFETY: GetDpiForWindow returns 0 for an invalid window and has no other failure.
    match unsafe { GetDpiForWindow(hwnd) } {
        0 => 96,
        dpi => dpi,
    }
}

pub(crate) const fn scale(v: i32, dpi: u32) -> i32 {
    (v * dpi as i32 + 48) / 96
}

pub(crate) struct Ui {
    pub(crate) args: Option<&'static Args>,
    pub(crate) token: usize,
    pub(crate) plus: bool,
    pub(crate) dpi: u32,
    pub(crate) brush: [*mut gp::GpSolidFill; 7],
    // Title, body, centered letter, and the vertically centered status row.
    pub(crate) fmt: [*mut gp::GpStringFormat; 4],
    // Semibold, regular; the same pointer twice when no semibold face exists.
    pub(crate) family: [*mut gp::GpFontFamily; 2],
    pub(crate) icon: *mut gp::GpBitmap,
    pub(crate) texture: *mut gp::GpTexture,
    pub(crate) icon_w: f32,
    pub(crate) icon_h: f32,
    pub(crate) font: [*mut gp::GpFont; 4],
    pub(crate) gdi_brush: [gdi::HBRUSH; 7],
    pub(crate) gdi_font: [gdi::HFONT; 4],
}

struct Global(UnsafeCell<Ui>);

// SAFETY: the stand-in has one thread, and each handler holds the state only while it runs.
unsafe impl Sync for Global {}

static UI: Global = Global(UnsafeCell::new(Ui {
    args: None,
    token: 0,
    plus: false,
    dpi: 0,
    brush: [null_mut(); 7],
    fmt: [null_mut(); 4],
    family: [null_mut(); 2],
    icon: null_mut(),
    texture: null_mut(),
    icon_w: 0.0,
    icon_h: 0.0,
    font: [null_mut(); 4],
    gdi_brush: [null_mut(); 7],
    gdi_font: [null_mut(); 4],
}));

pub(crate) fn title(args: &Args) -> (PCWSTR, i32) {
    if args.title_len == 0 {
        (w!("Mirra"), 5)
    } else {
        (args.title.as_ptr(), args.title_len as i32)
    }
}

/// The tile letter, kept whole when the title starts with a surrogate pair.
pub(crate) fn letter(args: &Args) -> ([u16; 2], i32) {
    if args.title_len == 0 {
        return ([u16::from(b'M'), 0], 1);
    }
    let [a, b] = [args.title[0], args.title[1]];
    if (0xD800..0xDC00).contains(&a) && args.title_len > 1 {
        ([a, b], 2)
    } else {
        ([a, 0], 1)
    }
}

/// Shows the window until it closes. Returns the process exit code: 0 after a normal close,
/// 1 when the window or its timer could not be created, so a failed start is not read as
/// a clean exit.
pub fn run(args: &'static Args) -> u32 {
    // SAFETY: no window exists yet, so nothing else reaches the state.
    let ui = unsafe { &mut *UI.0.get() };
    ui.args = Some(args);
    // SAFETY: every pointer passed is a live local or a field of the static state.
    unsafe { start(ui) };
    let mut code = 1;
    let hwnd = create(title(args).0);
    if !hwnd.is_null() {
        // SAFETY: hwnd is this thread's window; MSG is a live local.
        unsafe {
            // Without its timer the stand-in could outlive the limit Mirra set, so it closes.
            if wm::SetTimer(hwnd, TIMER_ID, timer_ms(args.max_minutes), None) == 0 {
                wm::DestroyWindow(hwnd);
            } else {
                code = 0;
            }
            let mut msg = wm::MSG::default();
            while wm::GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
                wm::TranslateMessage(&msg);
                wm::DispatchMessageW(&msg);
            }
        }
    }
    // SAFETY: the window is gone, so the state is free again.
    unsafe { finish(&mut *UI.0.get()) };
    code
}

fn create(title: PCWSTR) -> HWND {
    let class = w!("MirraStandIn");
    // SAFETY: every pointer passed is a live local, a static string or null where allowed.
    unsafe {
        let instance = GetModuleHandleW(null());
        let wc = wm::WNDCLASSEXW {
            cbSize: size_of::<wm::WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(proc),
            hInstance: instance,
            hCursor: wm::LoadCursorW(null_mut(), wm::IDC_ARROW),
            lpszClassName: class,
            ..Default::default()
        };
        if wm::RegisterClassExW(&wc) == 0 {
            return null_mut();
        }
        let d = wm::CW_USEDEFAULT;
        let hwnd = wm::CreateWindowExW(
            0,
            class,
            title,
            STYLE,
            d,
            d,
            d,
            d,
            null_mut(),
            null_mut(),
            instance,
            null(),
        );
        if hwnd.is_null() {
            return hwnd;
        }
        let dark: BOOL = 1;
        let set_dark = |attribute: u32| {
            DwmSetWindowAttribute(
                hwnd,
                attribute,
                (&raw const dark).cast(),
                size_of::<BOOL>() as u32,
            )
        };
        // Windows 10 builds before 20H1 know the same switch only under its older number.
        if set_dark(DWMWA_USE_IMMERSIVE_DARK_MODE as u32) != 0 {
            set_dark(DWMWA_USE_IMMERSIVE_DARK_MODE_BEFORE_20H1);
        }
        place(hwnd);
        // SW_SHOWDEFAULT honors the show state Mirra passes in STARTUPINFO.
        wm::ShowWindow(hwnd, wm::SW_SHOWDEFAULT);
        gdi::UpdateWindow(hwnd);
        hwnd
    }
}

// The dpi is known only once the window exists, so it is created hidden and sized here.
unsafe fn place(hwnd: HWND) {
    // SAFETY: hwnd is this thread's window; the RECT and MONITORINFO are live locals.
    unsafe {
        let dpi = dpi_of(hwnd);
        let mut r = RECT {
            left: 0,
            top: 0,
            right: scale(WIDTH, dpi),
            bottom: scale(HEIGHT, dpi),
        };
        AdjustWindowRectExForDpi(&mut r, STYLE, 0, 0, dpi);
        let (w, h) = (r.right - r.left, r.bottom - r.top);
        let mut info = gdi::MONITORINFO {
            cbSize: size_of::<gdi::MONITORINFO>() as u32,
            ..Default::default()
        };
        let monitor = gdi::MonitorFromWindow(hwnd, gdi::MONITOR_DEFAULTTONEAREST);
        let mut flags = wm::SWP_NOZORDER | wm::SWP_NOACTIVATE;
        if gdi::GetMonitorInfoW(monitor, &mut info) == 0 {
            flags |= wm::SWP_NOMOVE;
        }
        let a = info.rcWork;
        let (x, y) = (
            a.left + (a.right - a.left - w) / 2,
            a.top + (a.bottom - a.top - h) / 2,
        );
        wm::SetWindowPos(hwnd, null_mut(), x, y, w, h, flags);
    }
}

unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    // SAFETY: Windows calls this on the window's own thread with arguments valid for `msg`.
    unsafe {
        match msg {
            wm::WM_PAINT => paint(hwnd),
            wm::WM_ERASEBKGND => return 1,
            wm::WM_DPICHANGED => {
                // For this message, lparam points to the window rect Windows suggests.
                let r = &*(lparam as *const RECT);
                let flags = wm::SWP_NOZORDER | wm::SWP_NOACTIVATE;
                wm::SetWindowPos(
                    hwnd,
                    null_mut(),
                    r.left,
                    r.top,
                    r.right - r.left,
                    r.bottom - r.top,
                    flags,
                );
                gdi::InvalidateRect(hwnd, null(), 0);
            }
            wm::WM_TIMER if wparam == TIMER_ID => {
                wm::DestroyWindow(hwnd);
            }
            wm::WM_DESTROY => wm::PostQuitMessage(0),
            _ => return wm::DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }
    0
}

unsafe fn paint(hwnd: HWND) {
    // SAFETY: hwnd is this thread's window; the DC, bitmap and structs live for this call.
    unsafe {
        let mut ps = gdi::PAINTSTRUCT::default();
        let dc = gdi::BeginPaint(hwnd, &mut ps);
        let mut rc = RECT::default();
        wm::GetClientRect(hwnd, &mut rc);
        let mem = gdi::CreateCompatibleDC(dc);
        let bmp = gdi::CreateCompatibleBitmap(dc, rc.right, rc.bottom);
        let buffered = !mem.is_null() && !bmp.is_null();
        let target = if buffered { mem } else { dc };
        if buffered {
            gdi::SelectObject(mem, bmp);
        }
        let ui = &mut *UI.0.get();
        let dpi = dpi_of(hwnd);
        prepare(ui, dpi);
        if let Some(args) = ui.args {
            if ui.plus {
                draw_plus(ui, args, target, &rc, dpi)
            } else {
                draw_gdi(ui, args, target, &rc, dpi)
            }
        }
        if buffered {
            gdi::BitBlt(dc, 0, 0, rc.right, rc.bottom, mem, 0, 0, gdi::SRCCOPY);
        }
        gdi::DeleteDC(mem);
        gdi::DeleteObject(bmp);
        gdi::EndPaint(hwnd, &ps);
    }
}
