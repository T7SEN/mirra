// SPDX-License-Identifier: GPL-3.0-or-later
// Mirra by T7SEN (https://github.com/T7SEN). Attribution term: see NOTICE.

//! GDI+ objects and drawing. The objects live in the window state from start to exit, so a
//! paint only builds what changes with the dpi.

use crate::gdi as fallback;
use crate::window::{
    ACCENT, BASE, COLORS, DOT, FONTS, GAP, LINE, MUTED, NOTE, OK, PAD, RADIUS, ROW_GAP, ROW_H,
    SURFACE, TEXT, TILE, TITLE_GAP, Ui, letter, title,
};
use core::ptr::null_mut;
use mirra_stand_in::args::Args;
use windows_sys::Win32::Foundation::RECT;
use windows_sys::Win32::Graphics::Gdi as gdi;
use windows_sys::Win32::Graphics::GdiPlus as gp;
use windows_sys::core::w;

const fn argb(rgb: u32) -> u32 {
    0xFF00_0000 | rgb
}

pub(crate) unsafe fn start(ui: &mut Ui) {
    let input = gp::GdiplusStartupInput {
        GdiplusVersion: 1,
        ..Default::default()
    };
    // SAFETY: the output may be null when GDI+ runs its own background thread.
    unsafe {
        ui.plus = gp::GdiplusStartup(&mut ui.token, &input, null_mut()) == gp::Ok;
        if !ui.plus {
            fallback::start(ui);
            return;
        }
        for (b, c) in ui.brush.iter_mut().zip(COLORS) {
            gp::GdipCreateSolidFill(argb(c), b);
        }
        let mut typographic = null_mut();
        gp::GdipStringFormatGetGenericTypographic(&mut typographic);
        for f in &mut ui.fmt {
            gp::GdipCloneStringFormat(typographic, f);
        }
        let [title, _, center, row] = ui.fmt;
        gp::GdipSetStringFormatTrimming(title, gp::StringTrimmingEllipsisWord);
        for f in [center, row] {
            gp::GdipSetStringFormatFlags(f, gp::StringFormatFlagsNoWrap);
            gp::GdipSetStringFormatLineAlign(f, gp::StringAlignmentCenter);
        }
        gp::GdipSetStringFormatAlign(center, gp::StringAlignmentCenter);
        let mut regular = null_mut();
        if gp::GdipCreateFontFamilyFromName(w!("Segoe UI"), null_mut(), &mut regular) != gp::Ok {
            gp::GdipGetGenericFontFamilySansSerif(&mut regular);
        }
        let mut semibold = null_mut();
        if gp::GdipCreateFontFamilyFromName(w!("Segoe UI Semibold"), null_mut(), &mut semibold)
            != gp::Ok
        {
            semibold = regular;
        }
        ui.family = [semibold, regular];
        let Some(args) = ui.args else { return };
        if args.icon_len == 0
            || gp::GdipCreateBitmapFromFile(args.icon.as_ptr(), &mut ui.icon) != gp::Ok
        {
            return;
        }
        let (mut iw, mut ih) = (0, 0);
        gp::GdipGetImageWidth(ui.icon.cast(), &mut iw);
        gp::GdipGetImageHeight(ui.icon.cast(), &mut ih);
        if iw > 0 && ih > 0 {
            (ui.icon_w, ui.icon_h) = (iw as f32, ih as f32);
            // Mirrored edges give bicubic sampling real pixels at the border, where a clamp to
            // transparent would leave a soft rim inside the rounded tile.
            gp::GdipCreateTexture(ui.icon.cast(), gp::WrapModeTileFlipXY, &mut ui.texture);
        }
    }
}

// Fonts are built lazily at paint time, so the first paint and WM_DPICHANGED share one path.
pub(crate) unsafe fn prepare(ui: &mut Ui, dpi: u32) {
    if ui.dpi == dpi {
        return;
    }
    // SAFETY: each font was created here or by the GDI module and is not selected into a live DC.
    unsafe { release_fonts(ui) };
    let s = dpi as f32 / 96.0;
    let [semibold, regular] = ui.family;
    for ((f, g), (px, bold)) in ui.font.iter_mut().zip(ui.gdi_font.iter_mut()).zip(FONTS) {
        // SAFETY: the family and out pointers are live.
        unsafe {
            if ui.plus {
                let family = if bold { semibold } else { regular };
                gp::GdipCreateFont(
                    family,
                    px as f32 * s,
                    gp::FontStyleRegular,
                    gp::UnitPixel,
                    f,
                );
            } else {
                *g = fallback::font(px, bold, dpi);
            }
        }
    }
    ui.dpi = dpi;
}

unsafe fn release_fonts(ui: &mut Ui) {
    // SAFETY: each non-null slot holds a font this module created; GDI+ fonts exist only
    // while GDI+ runs, so the GDI path never calls into it.
    unsafe {
        for f in &mut ui.font {
            if !f.is_null() {
                gp::GdipDeleteFont(*f);
                *f = null_mut();
            }
        }
        fallback::release_fonts(ui);
    }
}

pub(crate) unsafe fn finish(ui: &mut Ui) {
    // SAFETY: every object below was created by this module or the GDI one, and GDI+ is shut
    // down last.
    unsafe {
        release_fonts(ui);
        fallback::finish(ui);
        if !ui.plus {
            return;
        }
        for b in ui.brush {
            gp::GdipDeleteBrush(b.cast());
        }
        for f in ui.fmt {
            gp::GdipDeleteStringFormat(f);
        }
        let [semibold, regular] = ui.family;
        if semibold != regular {
            gp::GdipDeleteFontFamily(semibold);
        }
        gp::GdipDeleteFontFamily(regular);
        gp::GdipDeleteBrush(ui.texture.cast());
        gp::GdipDisposeImage(ui.icon.cast());
        gp::GdiplusShutdown(ui.token);
    }
}

pub(crate) struct Layout {
    pub(crate) top: f32,
    pub(crate) row: f32,
    pub(crate) body: f32,
}

pub(crate) fn layout(s: f32, height: i32, title_h: f32, body_h: f32) -> Layout {
    let text_h = title_h + (TITLE_GAP + ROW_H + ROW_GAP) as f32 * s + body_h;
    let tile = TILE as f32 * s;
    let block = if text_h > tile { text_h } else { tile };
    // Whole pixels keep the tile edges and the status dot sharp.
    let top = ((height as f32 - block) / 2.0) as i32 as f32;
    let row = top + title_h + TITLE_GAP as f32 * s;
    Layout {
        top,
        row,
        body: row + (ROW_H + ROW_GAP) as f32 * s,
    }
}

unsafe fn rounded(x: f32, y: f32, size: f32, r: f32) -> *mut gp::GpPath {
    let mut p = null_mut();
    let (d, far) = (r * 2.0, size - r * 2.0);
    // SAFETY: `p` is a live local; GDI+ rejects a null path in the calls that follow.
    unsafe {
        gp::GdipCreatePath(gp::FillModeAlternate, &mut p);
        gp::GdipAddPathArc(p, x, y, d, d, 180.0, 90.0);
        gp::GdipAddPathArc(p, x + far, y, d, d, 270.0, 90.0);
        gp::GdipAddPathArc(p, x + far, y + far, d, d, 0.0, 90.0);
        gp::GdipAddPathArc(p, x, y + far, d, d, 90.0, 90.0);
        gp::GdipClosePathFigure(p);
    }
    p
}

pub(crate) unsafe fn draw_plus(ui: &Ui, args: &Args, dc: gdi::HDC, rc: &RECT, dpi: u32) {
    let mut g = null_mut();
    // SAFETY: dc is the paint target for this call; every object comes from the state.
    unsafe {
        if gp::GdipCreateFromHDC(dc, &mut g) != gp::Ok {
            return;
        }
        gp::GdipSetSmoothingMode(g, gp::SmoothingModeAntiAlias);
        gp::GdipSetTextRenderingHint(g, gp::TextRenderingHintClearTypeGridFit);
        gp::GdipSetInterpolationMode(g, gp::InterpolationModeHighQualityBicubic);
        gp::GdipSetPixelOffsetMode(g, gp::PixelOffsetModeHalf);
        let brush = |i: usize| ui.brush[i].cast::<gp::GpBrush>();
        let [f_title, f_letter, f_row, f_body] = ui.font;
        let [fmt_title, fmt_body, fmt_center, fmt_row] = ui.fmt;
        gp::GdipFillRectangleI(g, brush(BASE), 0, 0, rc.right, rc.bottom);

        let s = dpi as f32 / 96.0;
        let (text, len) = title(args);
        let x = (PAD + TILE + GAP) as f32 * s;
        let width = rc.right as f32 - x - PAD as f32 * s;
        let mut line = 0.0;
        gp::GdipGetFontHeight(f_title, g, &mut line);
        let mut title_box = gp::RectF {
            X: x,
            Y: 0.0,
            Width: width,
            Height: line * 2.0 + 1.0,
        };
        let mut body_box = gp::RectF {
            X: x,
            Y: 0.0,
            Width: width,
            Height: rc.bottom as f32,
        };
        let mut fit = gp::RectF::default();
        gp::GdipMeasureString(
            g,
            text,
            len,
            f_title,
            &title_box,
            fmt_title,
            &mut fit,
            null_mut(),
            null_mut(),
        );
        let title_h = fit.Height;
        gp::GdipMeasureString(
            g,
            NOTE,
            -1,
            f_body,
            &body_box,
            fmt_body,
            &mut fit,
            null_mut(),
            null_mut(),
        );
        let at = layout(s, rc.bottom, title_h, fit.Height);

        let (pad, tile) = (PAD as f32 * s, TILE as f32 * s);
        let outer = rounded(pad, at.top, tile, RADIUS as f32 * s);
        if ui.texture.is_null() {
            // A Line fill under a Surface fill one pixel smaller draws the border without a pen.
            gp::GdipFillPath(g, brush(LINE), outer);
            let inner = rounded(pad + s, at.top + s, tile - s * 2.0, (RADIUS - 1) as f32 * s);
            gp::GdipFillPath(g, brush(SURFACE), inner);
            gp::GdipDeletePath(inner);
            let (ch, n) = letter(args);
            let cell = gp::RectF {
                X: pad,
                Y: at.top,
                Width: tile,
                Height: tile,
            };
            gp::GdipDrawString(
                g,
                ch.as_ptr(),
                n,
                f_letter,
                &cell,
                fmt_center,
                brush(ACCENT),
            );
        } else {
            // Filling the path with the image keeps the rounded corners anti-aliased.
            gp::GdipResetTextureTransform(ui.texture);
            gp::GdipScaleTextureTransform(
                ui.texture,
                tile / ui.icon_w,
                tile / ui.icon_h,
                gp::MatrixOrderAppend,
            );
            gp::GdipTranslateTextureTransform(ui.texture, pad, at.top, gp::MatrixOrderAppend);
            gp::GdipFillPath(g, ui.texture.cast(), outer);
        }
        gp::GdipDeletePath(outer);

        title_box.Y = at.top;
        gp::GdipDrawString(g, text, len, f_title, &title_box, fmt_title, brush(TEXT));
        let dot = DOT as f32 * s;
        gp::GdipFillEllipse(
            g,
            brush(OK),
            x,
            at.row + (ROW_H - DOT) as f32 * s / 2.0,
            dot,
            dot,
        );
        let status = gp::RectF {
            X: x + dot * 2.0,
            Y: at.row,
            Width: width,
            Height: ROW_H as f32 * s,
        };
        gp::GdipDrawString(g, w!("Running"), -1, f_row, &status, fmt_row, brush(TEXT));
        body_box.Y = at.body;
        gp::GdipDrawString(g, NOTE, -1, f_body, &body_box, fmt_body, brush(MUTED));
        gp::GdipDeleteGraphics(g);
    }
}
