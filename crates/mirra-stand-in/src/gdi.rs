// SPDX-License-Identifier: GPL-3.0-or-later
// Mirra by T7SEN (https://github.com/T7SEN). Attribution term: see NOTICE.

//! Plain GDI drawing, kept apart from GDI+ because it runs only when GDI+ will not start.

use crate::paint::layout;
use crate::window::{
    ACCENT, BASE, COLORS, DOT, F_BODY, F_LETTER, F_ROW, F_TITLE, GAP, LINE, MUTED, NOTE, OK, PAD,
    ROW_H, SURFACE, TEXT, TILE, Ui, letter, scale, title,
};
use core::ptr::null_mut;
use mirra_stand_in::args::Args;
use windows_sys::Win32::Foundation::RECT;
use windows_sys::Win32::Graphics::Gdi as gdi;
use windows_sys::core::{PCWSTR, w};

const fn colorref(rgb: u32) -> u32 {
    (rgb & 0xFF) << 16 | (rgb & 0xFF00) | rgb >> 16
}

pub(crate) fn start(ui: &mut Ui) {
    for (b, c) in ui.gdi_brush.iter_mut().zip(COLORS) {
        // SAFETY: CreateSolidBrush takes any color and returns null on failure.
        *b = unsafe { gdi::CreateSolidBrush(colorref(c)) };
    }
}

pub(crate) fn font(px: i32, bold: bool, dpi: u32) -> gdi::HFONT {
    let weight = if bold {
        gdi::FW_SEMIBOLD
    } else {
        gdi::FW_NORMAL
    };
    // SAFETY: GDI copies the face name, and returns null on failure.
    unsafe {
        gdi::CreateFontW(
            -scale(px, dpi),
            0,
            0,
            0,
            weight as i32,
            0,
            0,
            0,
            gdi::DEFAULT_CHARSET.into(),
            gdi::OUT_DEFAULT_PRECIS.into(),
            gdi::CLIP_DEFAULT_PRECIS.into(),
            gdi::CLEARTYPE_QUALITY.into(),
            gdi::DEFAULT_PITCH.into(),
            w!("Segoe UI"),
        )
    }
}

pub(crate) unsafe fn release_fonts(ui: &mut Ui) {
    // SAFETY: each non-null slot holds a font this module created and no live DC selects.
    unsafe {
        for g in &mut ui.gdi_font {
            if !g.is_null() {
                gdi::DeleteObject(*g);
                *g = null_mut();
            }
        }
    }
}

pub(crate) unsafe fn finish(ui: &Ui) {
    // SAFETY: each slot holds a brush this module created, or null, which DeleteObject rejects.
    unsafe {
        for b in ui.gdi_brush {
            gdi::DeleteObject(b);
        }
    }
}

pub(crate) unsafe fn draw_gdi(ui: &Ui, args: &Args, dc: gdi::HDC, rc: &RECT, dpi: u32) {
    let px = |v: i32| scale(v, dpi);
    let s = dpi as f32 / 96.0;
    // Without GDI+ there is no measuring pass, so the block assumes two title and three body lines.
    let at = layout(s, rc.bottom, 54.0 * s, 54.0 * s);
    let (top, row, body) = (at.top as i32, at.row as i32, at.body as i32);
    let (x, right) = (px(PAD + TILE + GAP), rc.right - px(PAD));
    let tile = RECT {
        left: px(PAD),
        top,
        right: px(PAD + TILE),
        bottom: top + px(TILE),
    };
    let inner = RECT {
        left: tile.left + px(1),
        top: top + px(1),
        right: tile.right - px(1),
        bottom: tile.bottom - px(1),
    };
    let dot = RECT {
        left: x,
        top: row + px((ROW_H - DOT) / 2),
        right: x + px(DOT),
        bottom: row + px((ROW_H + DOT) / 2),
    };
    let (text, len) = title(args);
    let (ch, n) = letter(args);
    let wrap = gdi::DT_WORDBREAK;
    // SAFETY: dc is the paint target for this call; every rect and string is live.
    unsafe {
        gdi::FillRect(dc, rc, ui.gdi_brush[BASE]);
        gdi::FillRect(dc, &tile, ui.gdi_brush[LINE]);
        gdi::FillRect(dc, &inner, ui.gdi_brush[SURFACE]);
        gdi::FillRect(dc, &dot, ui.gdi_brush[OK]);
        gdi::SetBkMode(dc, gdi::TRANSPARENT as i32);
        let one = gdi::DT_CENTER | gdi::DT_VCENTER | gdi::DT_SINGLELINE;
        put(
            dc,
            ui.gdi_font[F_LETTER],
            COLORS[ACCENT],
            ch.as_ptr(),
            n,
            tile,
            one,
        );
        let title_rect = RECT {
            left: x,
            top,
            right,
            bottom: top + px(54),
        };
        put(
            dc,
            ui.gdi_font[F_TITLE],
            COLORS[TEXT],
            text,
            len,
            title_rect,
            wrap | gdi::DT_END_ELLIPSIS,
        );
        let status = RECT {
            left: x + px(DOT * 2),
            top: row,
            right,
            bottom: row + px(ROW_H),
        };
        put(
            dc,
            ui.gdi_font[F_ROW],
            COLORS[TEXT],
            w!("Running"),
            -1,
            status,
            gdi::DT_SINGLELINE | gdi::DT_VCENTER,
        );
        put(
            dc,
            ui.gdi_font[F_BODY],
            COLORS[MUTED],
            NOTE,
            -1,
            RECT {
                left: x,
                top: body,
                right,
                bottom: rc.bottom,
            },
            wrap,
        );
    }
}

unsafe fn put(
    dc: gdi::HDC,
    font: gdi::HFONT,
    rgb: u32,
    text: PCWSTR,
    len: i32,
    mut r: RECT,
    flags: u32,
) {
    // SAFETY: the caller passes a live DC and a string of `len` units, or NUL-terminated for -1.
    unsafe {
        gdi::SelectObject(dc, font);
        gdi::SetTextColor(dc, colorref(rgb));
        gdi::DrawTextW(dc, text, len, &mut r, flags | gdi::DT_NOPREFIX);
    }
}
