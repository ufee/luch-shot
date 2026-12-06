use std::ptr::null_mut;

use windows::Win32::Foundation::{COLORREF, RECT, SIZE};
use windows::Win32::Graphics::Gdi::{
    CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS, CreateFontW, CreateSolidBrush, DEFAULT_CHARSET,
    DeleteObject, FW_BOLD, FillRect, GdiFlush, GetTextExtentPoint32W, HFONT, HGDIOBJ,
    OUT_TT_PRECIS, SelectObject, SetBkMode, SetTextColor, TRANSPARENT, TextOutW,
};
use windows::Win32::Graphics::Gdi::{HDC, HRGN};
use windows::Win32::Graphics::GdiPlus::{
    CombineModeIntersect, GdipCreateImageAttributes, GdipCreateMatrix2, GdipDeleteMatrix,
    GdipDisposeImageAttributes, GdipDrawImageRect, GdipDrawImageRectRect, GdipGetPathWorldBounds,
    GdipRestoreGraphics, GdipSaveGraphics, GdipSetClipRect, GdipSetImageAttributesWrapMode,
    GdipTransformPath, GpImageAttributes, InterpolationModeNearestNeighbor, LineJoinMiter, Matrix,
    PixelOffsetModeHalf, WrapModeTileFlipXY,
};
use windows::Win32::Graphics::GdiPlus::{
    CombineModeReplace, CompositingModeSourceOver, FillModeAlternate, FillModeWinding,
    FontStyleBold, FontStyleRegular, GdipAddPathArc, GdipAddPathEllipse, GdipAddPathLine,
    GdipAddPathLine2, GdipAddPathString, GdipCloneStringFormat, GdipClosePathFigure,
    GdipCreateBitmapFromScan0, GdipCreateFont, GdipCreateFontFamilyFromName, GdipCreateFromHDC,
    GdipCreatePath, GdipCreatePen1, GdipCreateSolidFill, GdipDeleteBrush, GdipDeleteFont,
    GdipDeleteFontFamily, GdipDeleteGraphics, GdipDeletePath, GdipDeletePen,
    GdipDeleteStringFormat, GdipDisposeImage, GdipDrawImageRectI, GdipDrawPath, GdipFillPath,
    GdipGetImageGraphicsContext, GdipMeasureString, GdipSetClipHrgn, GdipSetCompositingMode,
    GdipSetInterpolationMode, GdipSetPenEndCap, GdipSetPenLineJoin, GdipSetPenStartCap,
    GdipSetPixelOffsetMode, GdipSetSmoothingMode, GdipSetStringFormatFlags, GdipStartPathFigure,
    GdipStringFormatGetGenericTypographic, GdiplusShutdown, GdiplusStartup, GdiplusStartupInput,
    GdiplusStartupOutput, GpBitmap, GpBrush, GpFont, GpFontFamily, GpGraphics, GpPath, GpPen,
    GpSolidFill, GpStringFormat, InterpolationModeHighQualityBicubic, LineCapRound, LineJoinRound,
    PixelOffsetModeHighQuality, PointF, RectF, SmoothingModeAntiAlias,
    StringFormatFlagsMeasureTrailingSpaces, StringFormatFlagsNoClip, UnitPixel,
};
use windows::core::BOOL;
use windows::core::PCWSTR;

use crate::draw::{Outline, Tool, Variant};
use crate::winutil::{Dib, pcw, wide};

/// PixelFormat32bppARGB
const FMT_ARGB: i32 = 0x0026_200A;

/// Layout geometry is defined in logical pixels (96 DPI) and multiplied by the screen scale.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Metrics {
    pub scale: f32,
}

impl Metrics {
    pub fn new(dpi: u32) -> Metrics {
        let scale = (dpi as f32 / 96.0).clamp(1.0, 3.0);
        Metrics { scale }
    }

    pub fn px(&self, logical: f32) -> i32 {
        (logical * self.scale).round() as i32
    }

    pub fn f(&self, logical: f32) -> f32 {
        logical * self.scale
    }

    // panel
    pub fn panel_h(&self) -> i32 {
        self.px(34.0)
    }
    pub fn btn(&self) -> i32 {
        self.px(26.0)
    }
    pub fn swatch(&self) -> i32 {
        self.px(18.0)
    }
    pub fn gap(&self) -> i32 {
        self.px(8.0)
    }
    pub fn pad(&self) -> i32 {
        self.px(6.0)
    }
    pub fn icon(&self) -> i32 {
        self.px(16.0)
    }
    pub fn panel_radius(&self) -> f32 {
        self.f(4.0)
    }
    pub fn btn_radius(&self) -> f32 {
        self.f(7.0)
    }
    pub fn swatch_radius(&self) -> f32 {
        self.f(5.0)
    }
    pub fn panel_margin(&self) -> i32 {
        self.px(4.0)
    }
    pub fn panel_w(&self) -> i32 {
        let n = PANEL_BUTTONS as i32;
        self.pad() * 2 + self.btn() * (n - 1) + self.swatch() + self.gap() * (n - 1)
    }

    // palette
    pub fn pal_cell(&self) -> i32 {
        self.px(24.0)
    }
    pub fn pal_gap(&self) -> i32 {
        self.px(7.0)
    }
    pub fn pal_pad(&self) -> i32 {
        self.px(9.0)
    }
    pub fn pal_radius(&self) -> f32 {
        self.f(4.0)
    }
    pub fn pal_margin(&self) -> i32 {
        self.px(4.0)
    }
    pub fn pal_w(&self) -> i32 {
        self.pal_pad() * 2 + self.pal_cell() * 5 + self.pal_gap() * 4
    }
    pub fn pal_h(&self) -> i32 {
        self.pal_pad() * 2 + self.pal_cell() * 2 + self.pal_gap()
    }

    // tool options popover: as tall as the panel, with its buttons
    pub fn opt_gap(&self) -> i32 {
        self.px(6.0)
    }
    pub fn opt_radius(&self) -> f32 {
        self.f(17.0)
    }
    pub fn opt_w(&self, buttons: usize) -> i32 {
        let n = buttons.max(1) as i32;
        self.pad() * 2 + self.btn() * n + self.opt_gap() * (n - 1)
    }

    // other
    pub fn stroke(&self) -> f32 {
        self.f(1.0).max(1.0)
    }
    pub fn label_font(&self) -> f32 {
        self.f(11.0)
    }
    pub fn label_pad_x(&self) -> i32 {
        self.px(7.0)
    }
    pub fn label_pad_y(&self) -> i32 {
        self.px(3.0)
    }
    pub fn label_radius(&self) -> f32 {
        self.f(5.0)
    }
}

pub const BG: u32 = 0xFF15_161E;
pub const HOVER: u32 = 0x1AFF_FFFF;
/// The selected drawing tool: a bit brighter than hover.
pub const ACTIVE: u32 = 0x2EFF_FFFF;
pub const BORDER: u32 = 0x99FF_FFFF;

/// The panel buttons: the drawing tools (`Tool::button`), then these.
pub const BTN_COLOR: usize = 6;
pub const BTN_UNDO: usize = 7;
pub const BTN_SAVE: usize = 8;
pub const BTN_COPY: usize = 9;
pub const BTN_CLOSE: usize = 10;
pub const PANEL_BUTTONS: usize = 11;

/// Rectangle of a panel button within the panel (x, y, w, h).
pub fn panel_button_rect(m: Metrics, i: usize) -> (i32, i32, i32, i32) {
    let mut x = m.pad();
    for k in 0..=i {
        if k == i {
            return if i == BTN_COLOR {
                (x, (m.panel_h() - m.swatch()) / 2, m.swatch(), m.swatch())
            } else {
                (x, (m.panel_h() - m.btn()) / 2, m.btn(), m.btn())
            };
        }
        x += if k == BTN_COLOR { m.swatch() } else { m.btn() } + m.gap();
    }
    (0, 0, 0, 0)
}

/// Rectangle of a button within the tool options popover (x, y, w, h).
pub fn options_button_rect(m: Metrics, i: usize) -> (i32, i32, i32, i32) {
    (
        m.pad() + i as i32 * (m.btn() + m.opt_gap()),
        (m.panel_h() - m.btn()) / 2,
        m.btn(),
        m.btn(),
    )
}

pub fn palette_cell_rect(m: Metrics, i: usize) -> (i32, i32, i32, i32) {
    let col = (i % 5) as i32;
    let row = (i / 5) as i32;
    (
        m.pal_pad() + col * (m.pal_cell() + m.pal_gap()),
        m.pal_pad() + row * (m.pal_cell() + m.pal_gap()),
        m.pal_cell(),
        m.pal_cell(),
    )
}

pub fn color_argb(hex: &str) -> u32 {
    0xFF00_0000 | crate::config::parse_hex(hex)
}

pub struct GdiPlus(usize);

impl GdiPlus {
    pub fn init() -> Option<GdiPlus> {
        unsafe {
            let input = GdiplusStartupInput {
                GdiplusVersion: 1,
                DebugEventCallback: 0,
                SuppressBackgroundThread: BOOL(0),
                SuppressExternalCodecs: BOOL(0),
            };
            let mut output = GdiplusStartupOutput::default();
            let mut token = 0usize;
            let status = GdiplusStartup(&mut token, &input, &mut output);
            if status.0 != 0 {
                return None;
            }
            Some(GdiPlus(token))
        }
    }
}

impl Drop for GdiPlus {
    fn drop(&mut self) {
        unsafe { GdiplusShutdown(self.0) }
    }
}

/// ARGB raster surface (straight alpha) that GDI+ draws on.
pub struct Art {
    pub bmp: *mut GpBitmap,
    pub buf: Vec<u8>,
    pub w: i32,
    pub h: i32,
}

impl Art {
    pub fn new(w: i32, h: i32) -> Art {
        assert!(w > 0 && h > 0);
        let buf = vec![0u8; (w * h * 4) as usize];
        let bmp = create_bitmap(&buf, w, h);
        Art { bmp, buf, w, h }
    }

    pub fn graphics(&self) -> Option<Canvas> {
        if self.bmp.is_null() {
            return None;
        }
        unsafe {
            let mut g: *mut GpGraphics = null_mut();
            if GdipGetImageGraphicsContext(self.bmp as *mut _, &mut g).0 != 0 {
                return None;
            }
            Some(Canvas::configure(g))
        }
    }
}

fn create_bitmap(buf: &[u8], w: i32, h: i32) -> *mut GpBitmap {
    unsafe {
        let mut bmp: *mut GpBitmap = null_mut();
        let status = GdipCreateBitmapFromScan0(w, h, w * 4, FMT_ARGB, Some(buf.as_ptr()), &mut bmp);
        if status.0 != 0 { null_mut() } else { bmp }
    }
}

impl Drop for Art {
    fn drop(&mut self) {
        if !self.bmp.is_null() {
            unsafe {
                let _ = GdipDisposeImage(self.bmp as *mut _);
            }
        }
    }
}

pub struct Canvas {
    g: *mut GpGraphics,
}

impl Canvas {
    pub fn from_hdc(hdc: HDC) -> Option<Canvas> {
        unsafe {
            let mut g: *mut GpGraphics = null_mut();
            if GdipCreateFromHDC(hdc, &mut g).0 != 0 {
                return None;
            }
            Some(Canvas::configure(g))
        }
    }

    fn configure(g: *mut GpGraphics) -> Canvas {
        unsafe {
            let _ = GdipSetSmoothingMode(g, SmoothingModeAntiAlias);
            let _ = GdipSetPixelOffsetMode(g, PixelOffsetModeHighQuality);
            let _ = GdipSetCompositingMode(g, CompositingModeSourceOver);
            let _ = GdipSetInterpolationMode(g, InterpolationModeHighQualityBicubic);
        }
        Canvas { g }
    }

    pub fn fill_round(&self, x: f32, y: f32, w: f32, h: f32, r: f32, argb: u32) {
        unsafe {
            let mut path: *mut GpPath = null_mut();
            if GdipCreatePath(FillModeAlternate, &mut path).0 != 0 {
                return;
            }
            add_round_rect(path, x, y, w, h, r);
            let mut brush: *mut GpSolidFill = null_mut();
            if GdipCreateSolidFill(argb, &mut brush).0 == 0 {
                let _ = GdipFillPath(self.g, brush as *mut GpBrush, path);
                let _ = GdipDeleteBrush(brush as *mut GpBrush);
            }
            let _ = GdipDeletePath(path);
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn stroke_round(&self, x: f32, y: f32, w: f32, h: f32, r: f32, argb: u32, width: f32) {
        unsafe {
            let mut path: *mut GpPath = null_mut();
            if GdipCreatePath(FillModeAlternate, &mut path).0 != 0 {
                return;
            }
            add_round_rect(path, x, y, w, h, r);
            self.stroke_path(path, argb, width);
            let _ = GdipDeletePath(path);
        }
    }

    pub fn fill_rect(&self, x: f32, y: f32, w: f32, h: f32, argb: u32) {
        unsafe {
            let mut path: *mut GpPath = null_mut();
            if GdipCreatePath(FillModeAlternate, &mut path).0 != 0 {
                return;
            }
            add_rect(path, x, y, w, h);
            let mut brush: *mut GpSolidFill = null_mut();
            if GdipCreateSolidFill(argb, &mut brush).0 == 0 {
                let _ = GdipFillPath(self.g, brush as *mut GpBrush, path);
                let _ = GdipDeleteBrush(brush as *mut GpBrush);
            }
            let _ = GdipDeletePath(path);
        }
    }

    pub fn stroke_rect(&self, x: f32, y: f32, w: f32, h: f32, argb: u32, width: f32) {
        unsafe {
            let mut path: *mut GpPath = null_mut();
            if GdipCreatePath(FillModeAlternate, &mut path).0 != 0 {
                return;
            }
            add_rect(path, x, y, w, h);
            self.stroke_path(path, argb, width);
            let _ = GdipDeletePath(path);
        }
    }

    /// A straight line with round caps.
    #[allow(clippy::too_many_arguments)]
    pub fn line(&self, x0: f32, y0: f32, x1: f32, y1: f32, argb: u32, width: f32) {
        unsafe {
            let mut path: *mut GpPath = null_mut();
            if GdipCreatePath(FillModeAlternate, &mut path).0 != 0 {
                return;
            }
            let _ = GdipAddPathLine(path, x0, y0, x1, y1);
            self.stroke_icon(path, argb, width);
            let _ = GdipDeletePath(path);
        }
    }

    /// A freehand line through the points, with round caps and joins.
    pub fn polyline(&self, pts: &[(f32, f32)], argb: u32, width: f32) {
        if pts.len() < 2 {
            return;
        }
        let pts: Vec<PointF> = pts.iter().map(|&(x, y)| PointF { X: x, Y: y }).collect();
        unsafe {
            let mut path: *mut GpPath = null_mut();
            if GdipCreatePath(FillModeAlternate, &mut path).0 != 0 {
                return;
            }
            let _ = GdipAddPathLine2(path, pts.as_ptr(), pts.len() as i32);
            self.stroke_icon(path, argb, width);
            let _ = GdipDeletePath(path);
        }
    }

    pub fn stroke_ellipse(&self, x: f32, y: f32, w: f32, h: f32, argb: u32, width: f32) {
        unsafe {
            let mut path: *mut GpPath = null_mut();
            if GdipCreatePath(FillModeAlternate, &mut path).0 != 0 {
                return;
            }
            let _ = GdipAddPathEllipse(path, x, y, w, h);
            self.stroke_path(path, argb, width);
            let _ = GdipDeletePath(path);
        }
    }

    /// Lines of text as filled glyph outlines, the first line's top left at `(x, y)`:
    /// antialiased like the other shapes on any surface, the same on screen and in the file.
    pub fn fill_text(&self, text: &str, x: f32, y: f32, size: f32, line_h: f32, argb: u32) {
        let Some(font) = TextFont::new(size) else {
            return;
        };
        unsafe {
            let mut path: *mut GpPath = null_mut();
            if GdipCreatePath(FillModeWinding, &mut path).0 != 0 {
                return;
            }
            for (i, line) in text.split('\n').enumerate() {
                if line.is_empty() {
                    continue;
                }
                let s = wide(line);
                let rect = RectF {
                    X: x,
                    Y: y + i as f32 * line_h,
                    Width: 0.0,
                    Height: 0.0,
                };
                let _ = GdipAddPathString(
                    path,
                    pcw(&s),
                    s.len() as i32 - 1,
                    font.family,
                    FontStyleRegular.0,
                    size,
                    &rect,
                    font.format,
                );
            }
            let mut brush: *mut GpSolidFill = null_mut();
            if GdipCreateSolidFill(argb, &mut brush).0 == 0 {
                let _ = GdipFillPath(self.g, brush as *mut GpBrush, path);
                let _ = GdipDeleteBrush(brush as *mut GpBrush);
            }
            let _ = GdipDeletePath(path);
        }
    }

    /// A filled polygon; its corners are rounded by an outline `round` px wide.
    pub fn fill_polygon(&self, pts: &[(f32, f32)], argb: u32, round: f32) {
        if pts.len() < 3 {
            return;
        }
        unsafe {
            let mut path: *mut GpPath = null_mut();
            if GdipCreatePath(FillModeAlternate, &mut path).0 != 0 {
                return;
            }
            for pair in pts.windows(2) {
                let _ = GdipAddPathLine(path, pair[0].0, pair[0].1, pair[1].0, pair[1].1);
            }
            let _ = GdipClosePathFigure(path);
            let mut brush: *mut GpSolidFill = null_mut();
            if GdipCreateSolidFill(argb, &mut brush).0 == 0 {
                let _ = GdipFillPath(self.g, brush as *mut GpBrush, path);
                let _ = GdipDeleteBrush(brush as *mut GpBrush);
            }
            if round > 0.0 {
                self.stroke_icon(path, argb, round);
            }
            let _ = GdipDeletePath(path);
        }
    }

    /// Icon stroke with round caps and joins.
    fn stroke_icon(&self, path: *mut GpPath, argb: u32, width: f32) {
        unsafe {
            let mut pen: *mut GpPen = null_mut();
            if GdipCreatePen1(argb, width, UnitPixel, &mut pen).0 == 0 {
                let _ = GdipSetPenStartCap(pen, LineCapRound);
                let _ = GdipSetPenEndCap(pen, LineCapRound);
                let _ = GdipSetPenLineJoin(pen, LineJoinRound);
                let _ = GdipDrawPath(self.g, pen, path);
                let _ = GdipDeletePen(pen);
            }
        }
    }

    /// Icon stroke with square corners: round caps, mitered joins.
    fn stroke_sharp(&self, path: *mut GpPath, argb: u32, width: f32) {
        unsafe {
            let mut pen: *mut GpPen = null_mut();
            if GdipCreatePen1(argb, width, UnitPixel, &mut pen).0 == 0 {
                let _ = GdipSetPenStartCap(pen, LineCapRound);
                let _ = GdipSetPenEndCap(pen, LineCapRound);
                let _ = GdipSetPenLineJoin(pen, LineJoinMiter);
                let _ = GdipDrawPath(self.g, pen, path);
                let _ = GdipDeletePen(pen);
            }
        }
    }

    fn stroke_path(&self, path: *mut GpPath, argb: u32, width: f32) {
        unsafe {
            let mut pen: *mut GpPen = null_mut();
            if GdipCreatePen1(argb, width, UnitPixel, &mut pen).0 == 0 {
                let _ = GdipDrawPath(self.g, pen, path);
                let _ = GdipDeletePen(pen);
            }
        }
    }

    /// Limits further drawing to a GDI region (the region is copied).
    pub fn clip(&self, rgn: HRGN) {
        unsafe {
            let _ = GdipSetClipHrgn(self.g, rgn, CombineModeReplace);
        }
    }

    pub fn draw_image(&self, image: *mut GpBitmap, x: i32, y: i32, w: i32, h: i32) {
        if image.is_null() {
            return;
        }
        unsafe {
            let _ = GdipDrawImageRectI(self.g, image as *mut _, x, y, w, h);
        }
    }

    pub fn fill_ellipse(&self, x: f32, y: f32, w: f32, h: f32, argb: u32) {
        unsafe {
            let mut path: *mut GpPath = null_mut();
            if GdipCreatePath(FillModeAlternate, &mut path).0 != 0 {
                return;
            }
            let _ = GdipAddPathEllipse(path, x, y, w, h);
            let mut brush: *mut GpSolidFill = null_mut();
            if GdipCreateSolidFill(argb, &mut brush).0 == 0 {
                let _ = GdipFillPath(self.g, brush as *mut GpBrush, path);
                let _ = GdipDeleteBrush(brush as *mut GpBrush);
            }
            let _ = GdipDeletePath(path);
        }
    }

    /// A one-line bold label whose ink is centered on `(cx, cy)`: digits sit in the
    /// middle of a circle whatever the font's ascent and descent.
    pub fn fill_centered(&self, text: &str, cx: f32, cy: f32, size: f32, argb: u32) {
        let Some(font) = TextFont::new(size) else {
            return;
        };
        let s = wide(text);
        unsafe {
            let mut path: *mut GpPath = null_mut();
            if GdipCreatePath(FillModeWinding, &mut path).0 != 0 {
                return;
            }
            let _ = GdipAddPathString(
                path,
                pcw(&s),
                s.len() as i32 - 1,
                font.family,
                FontStyleBold.0,
                size,
                &RectF::default(),
                font.format,
            );
            let mut ink = RectF::default();
            let mut shift: *mut Matrix = null_mut();
            if GdipGetPathWorldBounds(path, &mut ink, null_mut(), null_mut()).0 == 0
                && GdipCreateMatrix2(
                    1.0,
                    0.0,
                    0.0,
                    1.0,
                    cx - ink.X - ink.Width / 2.0,
                    cy - ink.Y - ink.Height / 2.0,
                    &mut shift,
                )
                .0 == 0
            {
                let _ = GdipTransformPath(path, shift);
                let _ = GdipDeleteMatrix(shift);
                let mut brush: *mut GpSolidFill = null_mut();
                if GdipCreateSolidFill(argb, &mut brush).0 == 0 {
                    let _ = GdipFillPath(self.g, brush as *mut GpBrush, path);
                    let _ = GdipDeleteBrush(brush as *mut GpBrush);
                }
            }
            let _ = GdipDeletePath(path);
        }
    }

    /// A grid of `cols` × `rows` cells, each `block` px square, from `(x, y)`, cut to the
    /// box `clip` (x, y, w, h): the mosaic, its blocks crisp at any size, or blended
    /// into a blur when `smooth`.
    pub fn draw_cells(
        &self,
        cells: &[u32],
        (cols, rows): (i32, i32),
        (x, y): (f32, f32),
        block: f32,
        clip: (f32, f32, f32, f32),
        smooth: bool,
    ) {
        if cols <= 0 || rows <= 0 || cells.len() != (cols * rows) as usize {
            return;
        }
        unsafe {
            let mut bmp: *mut GpBitmap = null_mut();
            let bits = cells.as_ptr() as *const u8;
            if GdipCreateBitmapFromScan0(cols, rows, cols * 4, FMT_ARGB, Some(bits), &mut bmp).0
                != 0
            {
                return;
            }
            let mut state = 0u32;
            let _ = GdipSaveGraphics(self.g, &mut state);
            let _ = GdipSetClipRect(self.g, clip.0, clip.1, clip.2, clip.3, CombineModeIntersect);
            let _ = GdipSetPixelOffsetMode(self.g, PixelOffsetModeHalf);
            let (w, h) = (cols as f32 * block, rows as f32 * block);
            if smooth {
                let _ = GdipSetInterpolationMode(self.g, InterpolationModeHighQualityBicubic);
                // the edge cells repeat past the grid: without it the blend fades to
                // transparent there and lets the original show through
                let mut attrs: *mut GpImageAttributes = null_mut();
                if GdipCreateImageAttributes(&mut attrs).0 == 0 {
                    let _ = GdipSetImageAttributesWrapMode(attrs, WrapModeTileFlipXY, 0, false);
                    let (cw, ch) = (cols as f32, rows as f32);
                    let _ = GdipDrawImageRectRect(
                        self.g,
                        bmp as *mut _,
                        x,
                        y,
                        w,
                        h,
                        0.0,
                        0.0,
                        cw,
                        ch,
                        UnitPixel,
                        attrs,
                        0,
                        null_mut(),
                    );
                    let _ = GdipDisposeImageAttributes(attrs);
                }
            } else {
                let _ = GdipSetInterpolationMode(self.g, InterpolationModeNearestNeighbor);
                let _ = GdipDrawImageRect(self.g, bmp as *mut _, x, y, w, h);
            }
            let _ = GdipRestoreGraphics(self.g, state);
            let _ = GdipDisposeImage(bmp as *mut _);
        }
    }
}

impl Drop for Canvas {
    fn drop(&mut self) {
        unsafe {
            let _ = GdipDeleteGraphics(self.g);
        }
    }
}

// --- text shapes ---

const TEXT_FONT: &str = "Segoe UI";

/// The font of the text tool and the typographic layout it is measured and drawn with.
struct TextFont {
    family: *mut GpFontFamily,
    font: *mut GpFont,
    format: *mut GpStringFormat,
}

impl TextFont {
    fn new(size: f32) -> Option<TextFont> {
        let mut f = TextFont {
            family: null_mut(),
            font: null_mut(),
            format: null_mut(),
        };
        unsafe {
            let name = wide(TEXT_FONT);
            if GdipCreateFontFamilyFromName(pcw(&name), null_mut(), &mut f.family).0 != 0 {
                return None;
            }
            if GdipCreateFont(f.family, size, FontStyleRegular.0, UnitPixel, &mut f.font).0 != 0 {
                return None;
            }
            // the generic typographic format is shared: change a copy of it
            let mut generic: *mut GpStringFormat = null_mut();
            if GdipStringFormatGetGenericTypographic(&mut generic).0 != 0
                || GdipCloneStringFormat(generic, &mut f.format).0 != 0
            {
                return None;
            }
            // trailing spaces count, so the caret moves on a space
            let _ = GdipSetStringFormatFlags(
                f.format,
                StringFormatFlagsNoClip.0 | StringFormatFlagsMeasureTrailingSpaces.0,
            );
        }
        Some(f)
    }

    fn width(&self, g: *mut GpGraphics, line: &str) -> f32 {
        if line.is_empty() {
            return 0.0;
        }
        let s = wide(line);
        let layout = RectF::default();
        let mut bbox = RectF::default();
        unsafe {
            let status = GdipMeasureString(
                g,
                pcw(&s),
                s.len() as i32 - 1,
                self.font,
                &layout,
                self.format,
                &mut bbox,
                null_mut(),
                null_mut(),
            );
            if status.0 != 0 { 0.0 } else { bbox.Width }
        }
    }
}

impl Drop for TextFont {
    fn drop(&mut self) {
        unsafe {
            if !self.format.is_null() {
                let _ = GdipDeleteStringFormat(self.format);
            }
            if !self.font.is_null() {
                let _ = GdipDeleteFont(self.font);
            }
            if !self.family.is_null() {
                let _ = GdipDeleteFontFamily(self.family);
            }
        }
    }
}

/// The advance of each line of `text` and the line height, for the text tool's font
/// at `size` px. None if GDI+ is not running.
pub fn measure_lines(text: &str, size: f32) -> Option<crate::draw::TextLayout> {
    let font = TextFont::new(size)?;
    let art = Art::new(1, 1);
    let g = art.graphics()?;
    // a line of capitals and descenders gives the full line height
    let s = wide("Ag");
    let layout = RectF::default();
    let mut bbox = RectF::default();
    let line_h = unsafe {
        let status = GdipMeasureString(
            g.g,
            pcw(&s),
            2,
            font.font,
            &layout,
            font.format,
            &mut bbox,
            null_mut(),
            null_mut(),
        );
        if status.0 != 0 || bbox.Height <= 0.0 {
            return None;
        }
        bbox.Height
    };
    let widths = text.split('\n').map(|l| font.width(g.g, l)).collect();
    Some(crate::draw::TextLayout { widths, line_h })
}

unsafe fn add_round_rect(path: *mut GpPath, x: f32, y: f32, w: f32, h: f32, r: f32) {
    let r = r.min(w / 2.0).min(h / 2.0).max(0.0);
    let d = r * 2.0;
    let _ = GdipAddPathArc(path, x, y, d, d, 180.0, 90.0);
    let _ = GdipAddPathArc(path, x + w - d, y, d, d, 270.0, 90.0);
    let _ = GdipAddPathArc(path, x + w - d, y + h - d, d, d, 0.0, 90.0);
    let _ = GdipAddPathArc(path, x, y + h - d, d, d, 90.0, 90.0);
    let _ = GdipClosePathFigure(path);
}

unsafe fn add_rect(path: *mut GpPath, x: f32, y: f32, w: f32, h: f32) {
    let _ = windows::Win32::Graphics::GdiPlus::GdipAddPathRectangle(path, x, y, w, h);
}

// --- panel icons ---

const ICON_COLOR: u32 = 0xFFF0_F3F8;

/// Pixel-snapped stroke path for the panel icons.
///
/// Icons are drawn on a 16-unit grid (one unit = one logical pixel) with a 2-unit stroke,
/// coordinates given as stroke centers on grid lines. Each coordinate snaps to the device
/// grid for the actual stroke width (`round(2 * scale)` px): on a pixel center for an odd
/// width, on a pixel edge for an even one, keeping horizontal and vertical strokes on whole
/// pixels at any DPI. Strokes span `3..13` or `2..14`, so the ink is 12 or 14 px wide,
/// symmetric about the grid center: even sizes center exactly in the even-sized button.
struct IconPath {
    path: *mut GpPath,
    ox: f32,
    oy: f32,
    scale: f32,
    half: f32,
    /// Snap each point to the pixel grid; off for all-diagonal icons, where snapping
    /// points one by one only skews the lines.
    snap: bool,
    last: (f32, f32),
}

impl IconPath {
    fn new(ox: f32, oy: f32, scale: f32, width: f32) -> Option<IconPath> {
        let mut path: *mut GpPath = null_mut();
        if unsafe { GdipCreatePath(FillModeAlternate, &mut path) }.0 != 0 {
            return None;
        }
        Some(IconPath {
            path,
            ox,
            oy,
            scale,
            half: width / 2.0,
            snap: true,
            last: (0.0, 0.0),
        })
    }

    /// Keeps the exact geometry: points are scaled, not snapped.
    fn unsnapped(mut self) -> Self {
        self.snap = false;
        self
    }

    /// Device coordinate of a grid coordinate: the stroke's near edge lands on a whole pixel.
    fn snap(&self, c: f32) -> f32 {
        if !self.snap {
            return c * self.scale;
        }
        (c * self.scale - self.half).round() + self.half
    }

    fn pt(&self, x: f32, y: f32) -> (f32, f32) {
        (self.ox + self.snap(x), self.oy + self.snap(y))
    }

    /// Starts a new open figure at a grid point.
    fn m(&mut self, x: f32, y: f32) -> &mut Self {
        unsafe {
            let _ = GdipStartPathFigure(self.path);
        }
        self.last = self.pt(x, y);
        self
    }

    fn l(&mut self, x: f32, y: f32) -> &mut Self {
        let p = self.pt(x, y);
        unsafe {
            let _ = GdipAddPathLine(self.path, self.last.0, self.last.1, p.0, p.1);
        }
        self.last = p;
        self
    }

    /// Line from the current point to the start of an elliptic arc inside the box between
    /// two grid points, then the arc (angles clockwise from +x, in degrees).
    fn arc(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, start: f32, sweep: f32) -> &mut Self {
        let (ax, ay) = self.pt(x0, y0);
        let (bx, by) = self.pt(x1, y1);
        let (w, h) = (bx - ax, by - ay);
        let at = |deg: f32| {
            let a = deg.to_radians();
            (
                ax + w / 2.0 * (1.0 + a.cos()),
                ay + h / 2.0 * (1.0 + a.sin()),
            )
        };
        let from = at(start);
        unsafe {
            let _ = GdipAddPathLine(self.path, self.last.0, self.last.1, from.0, from.1);
            let _ = GdipAddPathArc(self.path, ax, ay, w, h, start, sweep);
        }
        self.last = at(start + sweep);
        self
    }

    /// Closed rounded rectangle between two grid points.
    fn round_rect(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, r: f32) -> &mut Self {
        unsafe {
            let _ = GdipStartPathFigure(self.path);
        }
        let (ax, ay) = self.pt(x0, y0);
        let (bx, by) = self.pt(x1, y1);
        unsafe {
            add_round_rect(self.path, ax, ay, bx - ax, by - ay, r * self.scale);
        }
        self
    }

    fn close(&mut self) -> &mut Self {
        unsafe {
            let _ = GdipClosePathFigure(self.path);
        }
        self
    }
}

impl Drop for IconPath {
    fn drop(&mut self) {
        unsafe {
            let _ = GdipDeletePath(self.path);
        }
    }
}

/// What the panel's tool buttons show: the variant each tool draws now, by button.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PanelLook(pub [Variant; Tool::ALL.len()]);

impl PanelLook {
    pub fn new(tools: &crate::config::Tools) -> PanelLook {
        PanelLook(Tool::ALL.map(|t| {
            let variants = t.variants();
            variants[t.variant_index(tools).min(variants.len() - 1)]
        }))
    }
}

/// A stroke width step as an icon stroke in grid units: thin, medium or thick.
fn width_stroke(width: u8) -> f32 {
    match width {
        0..=3 => 1.0,
        4..=5 => 2.0,
        _ => 3.0,
    }
}

/// The height and half width of the "T" for the small, medium and large text sizes:
/// the popover spreads them wide, the panel keeps even the small one a readable letter.
const TEXT_STEPS_POPOVER: [(f32, f32); 3] = [(6.0, 2.5), (8.0, 3.25), (10.0, 4.0)];
const TEXT_STEPS_PANEL: [(f32, f32); 3] = [(7.0, 3.0), (8.5, 3.5), (10.0, 4.0)];

/// A "T" centered in the icon box, as tall as the text size step.
fn add_text(p: &mut IconPath, size: u8, steps: [(f32, f32); 3]) {
    let (height, half) = match size {
        0..=16 => steps[0],
        17..=24 => steps[1],
        _ => steps[2],
    };
    let (top, bottom) = (8.0 - height / 2.0, 8.0 + height / 2.0);
    p.m(8.0 - half, top).l(8.0 + half, top);
    p.m(8.0, top).l(8.0, bottom);
}

/// An outline on the icon grid, as the rectangle tool draws it.
fn add_outline(p: &mut IconPath, kind: Outline) {
    match kind {
        Outline::Rect => {
            p.m(2.0, 3.0)
                .l(14.0, 3.0)
                .l(14.0, 13.0)
                .l(2.0, 13.0)
                .close();
        }
        Outline::Round => {
            p.round_rect(2.0, 3.0, 14.0, 13.0, 4.0);
        }
        Outline::Ellipse => {
            p.m(14.0, 8.0).arc(2.0, 3.0, 14.0, 13.0, 0.0, 360.0);
        }
    }
}

/// An arrow, or a plain line without the head, on the icon grid. The head is a filled
/// triangle like the drawn arrow's, a bit longer for a bolder `stroke` (grid units); its
/// path must be unsnapped for the shaft to meet the head.
fn add_arrow(g: &Canvas, p: &mut IconPath, head: bool, stroke: f32) {
    let (from, tip) = ((3.0, 13.0), (13.0, 3.0));
    if !head {
        p.m(from.0, from.1).l(tip.0, tip.1);
        return;
    }
    let u = std::f32::consts::FRAC_1_SQRT_2;
    let len = 5.5 + stroke * 0.5;
    let half = len * 0.55;
    // along the shaft (u, -u), across it (u, u)
    let base = (tip.0 - u * len, tip.1 + u * len);
    let n = (u * half, u * half);
    // the shaft goes into the head, so no seam shows between them
    let end = (base.0 + u * len * 0.3, base.1 - u * len * 0.3);
    p.m(from.0, from.1).l(end.0, end.1);
    let corners = [
        tip,
        (base.0 + n.0, base.1 + n.1),
        (base.0 - n.0, base.1 - n.1),
    ];
    g.fill_polygon(&corners.map(|(gx, gy)| p.pt(gx, gy)), ICON_COLOR, p.scale);
}

/// Draws the icon of panel button `button` into a 16-logical-px box at (x, y); the tool
/// buttons show the variant in `look`.
fn draw_icon(g: &Canvas, button: usize, look: PanelLook, x: i32, y: i32, m: Metrics) {
    match look.0.get(button) {
        Some(&variant) => draw_tool_icon(g, variant, x, y, m, true),
        None => draw_action_icon(g, button, x, y, m),
    }
}

/// Draws a tool's icon in the look of `variant` into a 16-logical-px box at (x, y): on
/// its `panel` button, or as an option in its popover, where widths show as a thin,
/// medium or thick stroke.
fn draw_tool_icon(g: &Canvas, variant: Variant, x: i32, y: i32, m: Metrics, panel: bool) {
    let stroke = match variant {
        // a thick arrow gets a bolder panel icon
        Variant::Arrow { width, .. } if panel => 1.0 + width_stroke(width),
        Variant::Arrow { width, .. } | Variant::Pen(width) if !panel => width_stroke(width),
        _ => 2.0,
    };
    let width = (stroke * m.scale).round().max(1.0);
    let Some(p) = IconPath::new(x as f32, y as f32, m.scale, width) else {
        return;
    };
    // diagonals: snapped points would skew the pen's body and the arrow's head
    let mut p = match variant {
        Variant::Arrow { head: true, .. } => p.unsnapped(),
        Variant::Pen(_) if panel => p.unsnapped(),
        _ => p,
    };
    let mut sharp = false;
    match variant {
        Variant::Arrow { head, .. } => add_arrow(g, &mut p, head, stroke),
        // pen: a body 3 units wide, the tip on its axis, a ferrule below the top, and
        // the line it draws, as thick as the width step
        Variant::Pen(line) if panel => {
            p.m(2.0, 14.0)
                .l(6.0, 13.0)
                .l(14.0, 5.0)
                .l(11.0, 2.0)
                .l(3.0, 10.0)
                .close();
            p.m(9.0, 4.0).l(12.0, 7.0);
            let line_w = (width_stroke(line) * m.scale).round().max(1.0);
            if let Some(mut l) = IconPath::new(x as f32, y as f32, m.scale, line_w) {
                l.m(9.0, 14.0).l(14.0, 14.0);
                g.stroke_icon(l.path, ICON_COLOR, line_w);
            }
        }
        Variant::Pen(_) => add_arrow(g, &mut p, false, stroke),
        Variant::Rect(kind) => {
            // the plain rectangle keeps sharp corners, as it is drawn
            sharp = kind == Outline::Rect;
            add_outline(&mut p, kind);
        }
        Variant::Text(size) => {
            let steps = if panel {
                TEXT_STEPS_PANEL
            } else {
                TEXT_STEPS_POPOVER
            };
            add_text(&mut p, size, steps);
        }
        // steps: a "1" in a circle or a square, its stem on the axis
        Variant::Step { square } => {
            if square {
                p.round_rect(2.0, 2.0, 14.0, 14.0, 3.0);
            } else {
                p.m(14.0, 8.0).arc(2.0, 2.0, 14.0, 14.0, 0.0, 360.0);
            }
            p.m(6.0, 6.5).l(8.0, 5.0).l(8.0, 11.0);
        }
        // mosaic: a square with two opposite cells filled; the blur, a soft dot in it
        Variant::Mosaic { blur } => {
            p.round_rect(2.0, 2.0, 14.0, 14.0, 2.0);
            let (ox, oy, s) = (x as f32, y as f32, m.scale);
            if blur {
                for (r, alpha) in [(4.5f32, 0x38u32), (3.5, 0x70), (2.5, 0xFF)] {
                    let (at, d) = ((8.0 - r) * s, 2.0 * r * s);
                    let argb = alpha << 24 | (ICON_COLOR & 0xFF_FFFF);
                    g.fill_ellipse(ox + at, oy + at, d, d, argb);
                }
            } else {
                g.fill_rect(ox + 2.0 * s, oy + 2.0 * s, 6.0 * s, 6.0 * s, ICON_COLOR);
                g.fill_rect(ox + 8.0 * s, oy + 8.0 * s, 6.0 * s, 6.0 * s, ICON_COLOR);
            }
        }
    }
    if sharp {
        g.stroke_sharp(p.path, ICON_COLOR, width);
    } else {
        g.stroke_icon(p.path, ICON_COLOR, width);
    }
}

/// Draws the icon of an action button (undo, save, copy, close).
fn draw_action_icon(g: &Canvas, button: usize, x: i32, y: i32, m: Metrics) {
    let width = (2.0 * m.scale).round();
    let Some(mut p) = IconPath::new(x as f32, y as f32, m.scale, width) else {
        return;
    };
    match button {
        // undo
        BTN_UNDO => {
            p.m(5.0, 8.0).l(2.0, 5.0).l(5.0, 2.0);
            p.m(2.0, 5.0)
                .arc(5.0, 5.0, 14.0, 14.0, 270.0, 180.0)
                .l(6.0, 14.0);
        }
        // save
        BTN_SAVE => {
            p.m(8.0, 2.0).l(8.0, 10.0);
            p.m(5.0, 7.0).l(8.0, 10.0).l(11.0, 7.0);
            p.m(4.0, 12.0)
                .arc(4.0, 12.0, 6.0, 14.0, 180.0, -90.0)
                .arc(10.0, 12.0, 12.0, 14.0, 90.0, -90.0)
                .l(12.0, 12.0);
        }
        // copy
        BTN_COPY => {
            p.round_rect(7.0, 7.0, 14.0, 14.0, 1.5);
            p.m(2.0, 11.0)
                .arc(2.0, 2.0, 5.0, 5.0, 180.0, 90.0)
                .l(11.0, 2.0);
        }
        // close
        BTN_CLOSE => {
            p.m(3.0, 3.0).l(13.0, 13.0);
            p.m(13.0, 3.0).l(3.0, 13.0);
        }
        _ => return,
    }
    g.stroke_icon(p.path, ICON_COLOR, width);
}

/// The options popover of a tool: a button per variant, `active` highlighted.
pub fn render_options(
    variants: &[Variant],
    active: usize,
    hover: Option<usize>,
    m: Metrics,
) -> Art {
    let margin = m.panel_margin();
    let (w, h) = (m.opt_w(variants.len()), m.panel_h());
    let art = Art::new(w + margin * 2, h + margin * 2);
    let Some(g) = art.graphics() else { return art };

    let (ox, oy) = (margin as f32, margin as f32);
    g.fill_round(ox, oy, w as f32, h as f32, m.opt_radius(), BG);
    for (i, &variant) in variants.iter().enumerate() {
        let (bx, by, bw, bh) = options_button_rect(m, i);
        let (x, y) = (ox + bx as f32, oy + by as f32);
        if active == i {
            g.fill_round(x, y, bw as f32, bh as f32, m.btn_radius(), ACTIVE);
        } else if hover == Some(i) {
            g.fill_round(x, y, bw as f32, bh as f32, m.btn_radius(), HOVER);
        }
        let inset = (m.btn() - m.icon()) / 2;
        draw_tool_icon(&g, variant, x as i32 + inset, y as i32 + inset, m, false);
    }
    art
}

/// `active` is the button of the selected drawing tool: it stays highlighted.
pub fn render_panel(
    hover: Option<usize>,
    active: Option<usize>,
    color: u32,
    look: PanelLook,
    m: Metrics,
) -> Art {
    let margin = m.panel_margin();
    let (pw, ph) = (m.panel_w(), m.panel_h());
    let art = Art::new(pw + margin * 2, ph + margin * 2);
    let Some(g) = art.graphics() else { return art };

    let ox = margin as f32;
    let oy = margin as f32;
    let radius = m.panel_radius();
    g.fill_round(ox, oy, pw as f32, ph as f32, radius, BG);

    for i in 0..PANEL_BUTTONS {
        let (bx, by, bw, bh) = panel_button_rect(m, i);
        let x = ox + bx as f32;
        let y = oy + by as f32;
        if i == BTN_COLOR {
            g.fill_round(x, y, bw as f32, bh as f32, m.swatch_radius(), color);
            g.stroke_round(
                x + m.f(0.75),
                y + m.f(0.75),
                bw as f32 - m.f(1.5),
                bh as f32 - m.f(1.5),
                m.swatch_radius() - m.f(0.75),
                0x47FF_FFFF,
                m.f(1.5),
            );
        } else {
            if active == Some(i) {
                g.fill_round(x, y, bw as f32, bh as f32, m.btn_radius(), ACTIVE);
            } else if hover == Some(i) {
                g.fill_round(x, y, bw as f32, bh as f32, m.btn_radius(), HOVER);
            }
            let inset = (m.btn() - m.icon()) / 2;
            draw_icon(&g, i, look, x as i32 + inset, y as i32 + inset, m);
        }
    }

    art
}

pub fn render_palette(selected: usize, hover: Option<usize>, m: Metrics) -> Art {
    let margin = m.pal_margin();
    let (pw, ph) = (m.pal_w(), m.pal_h());
    let art = Art::new(pw + margin * 2, ph + margin * 2);
    let Some(g) = art.graphics() else { return art };

    let ox = margin as f32;
    let oy = margin as f32;
    let radius = m.pal_radius();

    g.fill_round(ox, oy, pw as f32, ph as f32, radius, BG);

    for i in 0..10usize {
        let (cx, cy, cw, ch) = palette_cell_rect(m, i);
        let x = ox + cx as f32;
        let y = oy + cy as f32;
        if hover == Some(i) {
            g.fill_round(
                x - m.f(3.0),
                y - m.f(3.0),
                cw as f32 + m.f(6.0),
                ch as f32 + m.f(6.0),
                m.f(10.0),
                HOVER,
            );
        }
        if i == selected {
            g.fill_round(
                x - m.f(4.0),
                y - m.f(4.0),
                cw as f32 + m.f(8.0),
                ch as f32 + m.f(8.0),
                m.f(11.0),
                0x2EFF_FFFF,
            );
            g.fill_round(
                x - m.f(2.0),
                y - m.f(2.0),
                cw as f32 + m.f(4.0),
                ch as f32 + m.f(4.0),
                m.f(9.0),
                0xFFFF_FFFF,
            );
        }
        let hex = crate::config::COLORS[i];
        g.fill_round(
            x,
            y,
            cw as f32,
            ch as f32,
            m.swatch_radius(),
            color_argb(hex),
        );
        g.stroke_round(
            x + m.f(0.5),
            y + m.f(0.5),
            cw as f32 - m.f(1.0),
            ch as f32 - m.f(1.0),
            m.swatch_radius() - m.f(0.5),
            0x24FF_FFFF,
            m.f(1.0),
        );
    }

    art
}

/// Opaque, so the badge text can use ClearType like the rest of the desktop.
const LABEL_BG: u32 = 0xFF10_1219;

/// ClearType text drawn by GDI, the same renderer as the rest of the desktop.
/// GDI+ draws ClearType only on surfaces it can't share with us, and grayscale
/// antialiasing looks blurry next to system text.
struct GdiText {
    font: HFONT,
    text: Vec<u16>,
}

impl GdiText {
    fn new(text: &str, px: i32) -> Option<GdiText> {
        let face = wide("Segoe UI");
        let font = unsafe {
            CreateFontW(
                -px,
                0,
                0,
                0,
                FW_BOLD.0 as i32,
                0,
                0,
                0,
                DEFAULT_CHARSET,
                OUT_TT_PRECIS,
                CLIP_DEFAULT_PRECIS,
                CLEARTYPE_QUALITY,
                0,
                pcw(&face),
            )
        };
        (!font.is_invalid()).then(|| GdiText {
            font,
            text: text.encode_utf16().collect(),
        })
    }

    /// Opaque `bg` (ARGB) surface with the text at (x, y); returns it and the text's advance box.
    fn draw(&self, w: i32, h: i32, x: i32, y: i32, bg: u32) -> Option<(Dib, (i32, i32))> {
        let dib = Dib::new(w, h)?;
        let mut size = SIZE::default();
        unsafe {
            let brush = CreateSolidBrush(colorref(bg));
            let rect = RECT {
                left: 0,
                top: 0,
                right: w,
                bottom: h,
            };
            FillRect(dib.hdc, &rect, brush);
            let _ = DeleteObject(HGDIOBJ(brush.0));
            let old = SelectObject(dib.hdc, HGDIOBJ(self.font.0));
            SetBkMode(dib.hdc, TRANSPARENT);
            SetTextColor(dib.hdc, COLORREF(0x00FF_FFFF));
            let _ = GetTextExtentPoint32W(dib.hdc, &self.text, &mut size);
            let _ = TextOutW(dib.hdc, x, y, &self.text);
            SelectObject(dib.hdc, old);
            let _ = GdiFlush();
        }
        Some((dib, (size.cx, size.cy)))
    }
}

impl Drop for GdiText {
    fn drop(&mut self) {
        unsafe {
            let _ = DeleteObject(HGDIOBJ(self.font.0));
        }
    }
}

/// ARGB → GDI COLORREF (0x00BBGGRR).
fn colorref(argb: u32) -> COLORREF {
    let [b, g, r, _] = argb.to_le_bytes();
    COLORREF(u32::from_le_bytes([r, g, b, 0]))
}

/// Selection size badge: `W × H`.
pub fn render_label(text: &str, m: Metrics) -> Art {
    let fallback = || Art::new(m.px(12.0), m.px(12.0));
    let Some(gdi) = GdiText::new(text, m.label_font().round() as i32) else {
        return fallback();
    };
    // The layout box of a font is not symmetric around the glyphs (Segoe UI has more room
    // above the digits than below), so the text is centered by its actual ink. Hinted text
    // is identical under whole-pixel shifts, so the probe's ink box is exact.
    let origin = m.px(8.0);
    let Some((probe, (tw, th))) = gdi.draw(m.px(360.0), m.px(60.0), origin, origin, LABEL_BG)
    else {
        return fallback();
    };
    let ink = ink_box(probe.as_slice(), probe.w, probe.h, LABEL_BG);

    let mut w = (tw + m.label_pad_x() * 2).max(m.px(12.0));
    let mut h = (th + m.label_pad_y() * 2).max(m.px(12.0));
    // An odd free space can't be split evenly: grow the badge by a pixel instead.
    if let Some((x0, y0, x1, y1)) = ink {
        w += (w - (x1 - x0)) % 2;
        h += (h - (y1 - y0)) % 2;
    }
    let (tx, ty) = match ink {
        Some((x0, y0, x1, y1)) => (
            (w - (x1 - x0)) / 2 - (x0 - origin),
            (h - (y1 - y0)) / 2 - (y0 - origin),
        ),
        None => (m.label_pad_x(), m.label_pad_y()),
    };
    // Text colors from the opaque surface under the alpha of the rounded badge.
    let Some((face, _)) = gdi.draw(w, h, tx, ty, LABEL_BG) else {
        return fallback();
    };
    let mut art = Art::new(w, h);
    if let Some(g) = art.graphics() {
        g.fill_round(0.0, 0.0, w as f32, h as f32, m.label_radius(), LABEL_BG);
    }
    let (dst, _) = art.buf.as_chunks_mut::<4>();
    let (src, _) = face.as_slice().as_chunks::<4>();
    for (d, s) in dst.iter_mut().zip(src) {
        d[..3].copy_from_slice(&s[..3]);
    }
    art
}

/// Bounding box of the pixels of a BGRA buffer that differ from the background `bg` (ARGB):
/// (x0, y0, x1, y1), exclusive end.
fn ink_box(buf: &[u8], w: i32, h: i32, bg: u32) -> Option<(i32, i32, i32, i32)> {
    let bg = bg.to_le_bytes(); // ARGB in memory: B, G, R, A
    let (mut x0, mut y0, mut x1, mut y1) = (i32::MAX, i32::MAX, i32::MIN, i32::MIN);
    for y in 0..h {
        for x in 0..w {
            let i = ((y * w + x) * 4) as usize;
            if buf[i..i + 3] != bg[..3] {
                x0 = x0.min(x);
                y0 = y0.min(y);
                x1 = x1.max(x + 1);
                y1 = y1.max(y + 1);
            }
        }
    }
    (x1 > x0).then_some((x0, y0, x1, y1))
}

/// Debug rendering of the panel and palette to PNG (`--preview` mode).
pub fn preview(path: &std::path::Path) -> bool {
    let _gp = match GdiPlus::init() {
        Some(g) => g,
        None => return false,
    };
    // the tool buttons follow the variant: the default, then the other looks
    let look = PanelLook::new(&crate::config::Tools::default());
    let medium = PanelLook([
        Variant::Arrow {
            head: false,
            width: 3,
        },
        Variant::Pen(4),
        Variant::Rect(Outline::Ellipse),
        Variant::Step { square: true },
        Variant::Mosaic { blur: true },
        Variant::Text(16),
    ]);
    let large = PanelLook([
        Variant::Arrow {
            head: true,
            width: 4,
        },
        Variant::Pen(8),
        Variant::Rect(Outline::Round),
        Variant::Step { square: false },
        Variant::Mosaic { blur: false },
        Variant::Text(36),
    ]);
    let m = Metrics::new(96);
    let panel = render_panel(Some(BTN_COPY), Some(0), color_argb("#E11D1D"), look, m);
    let palette = render_palette(1, Some(3), m);
    let label = render_label("660 × 372", m);

    let w = 1100i32;
    let h = 900i32;
    let mut out = vec![0u8; (w * h * 4) as usize];
    for px in out.chunks_mut(4) {
        px[0] = 0x2A;
        px[1] = 0x2E;
        px[2] = 0x36;
        px[3] = 0xFF;
    }

    let mut blit = |art: &Art, dx: i32, dy: i32| {
        for row in 0..art.h {
            let ty = dy + row;
            if ty < 0 || ty >= h {
                continue;
            }
            for col in 0..art.w {
                let tx = dx + col;
                if tx < 0 || tx >= w {
                    continue;
                }
                let si = ((row * art.w + col) * 4) as usize;
                let a = art.buf[si + 3] as u32;
                if a == 0 {
                    continue;
                }
                let di = ((ty * w + tx) * 4) as usize;
                // GDI+ writes ARGB, which is BGRA in memory
                for c in 0..3 {
                    out[di + c] = ((art.buf[si + (2 - c)] as u32 * a
                        + out[di + c] as u32 * (255 - a))
                        / 255) as u8;
                }
            }
        }
    };

    blit(&label, 40, 20);
    blit(&panel, 40, 60);
    blit(&palette, 460, 40);
    // HiDPI: the icons must stay on whole pixels at fractional scales too
    blit(
        &render_panel(
            None,
            Some(0),
            color_argb("#E11D1D"),
            medium,
            Metrics::new(144),
        ),
        40,
        190,
    );
    blit(
        &render_panel(None, None, color_argb("#E11D1D"), large, Metrics::new(192)),
        40,
        270,
    );

    // the options of every tool, a hovered one too; the arrow's at 150%
    let tools = Tool::ALL;
    for (row, tool) in tools.into_iter().enumerate() {
        let art = render_options(tool.variants(), row % 3, Some(2 - row % 3), m);
        blit(&art, 820, 40 + row as i32 * 52);
    }
    let variants = Tool::Arrow.variants();
    blit(
        &render_options(variants, 3, None, Metrics::new(144)),
        820,
        352,
    );

    // every arrow variant, at 100% and 150%
    let styles = Art::new(380, 200);
    if let Some(g) = styles.graphics() {
        for (i, v) in variants.iter().enumerate() {
            let mut tools = crate::config::Tools::default();
            v.apply(&mut tools);
            for (j, dpi) in [96u32, 144].into_iter().enumerate() {
                let width = Metrics::new(dpi).f(crate::draw::stroke_width(tools.arrow_width));
                let x = 20.0 + i as f32 * 90.0;
                let y = 20.0 + j as f32 * 95.0;
                crate::draw::Shape::arrow(
                    (x, y + 75.0),
                    (x + 65.0, y),
                    color_argb("#E11D1D"),
                    width,
                    tools.arrow_head,
                )
                .paint(&g, 0.0, 0.0);
            }
        }
    }
    blit(&styles, 40, 680);

    // arrows: directions, a short one, a HiDPI one
    let arrows = Art::new(500, 200);
    if let Some(g) = arrows.graphics() {
        let red = color_argb("#E11D1D");
        let shapes = [
            ((20.0, 20.0), (180.0, 100.0), red, 100),
            ((240.0, 160.0), (240.0, 30.0), color_argb("#FFE000"), 100),
            ((300.0, 40.0), (318.0, 52.0), red, 100),
            ((480.0, 180.0), (340.0, 60.0), color_argb("#2F86FF"), 150),
            ((30.0, 180.0), (200.0, 170.0), color_argb("#FFFFFF"), 200),
        ];
        for (from, to, color, dpi) in shapes {
            let config = crate::config::Tools::default().arrow_width;
            let width = Metrics::new(dpi * 96 / 100).f(crate::draw::stroke_width(config));
            crate::draw::Shape::arrow(from, to, color, width, true).paint(&g, 0.0, 0.0);
        }
    }
    blit(&arrows, 40, 460);

    // pen, the three outlines, text with the caret
    let shapes = Art::new(420, 200);
    if let Some(g) = shapes.graphics() {
        use crate::draw::{Outline, Shape};
        let tools = crate::config::Tools::default();
        let width = crate::draw::stroke_width(tools.rect_width);
        let mut pen = Shape::pen((20.0, 150.0), color_argb("#22C55E"), width);
        let mut dirty = Vec::new();
        for i in 1..=60 {
            let t = i as f32 / 60.0;
            let p = (20.0 + t * 120.0, 150.0 - (t * 9.0).sin() * 25.0 - t * 40.0);
            pen.drag_to(p, &mut dirty);
        }
        pen.paint(&g, 0.0, 0.0);
        for (i, kind) in [Outline::Rect, Outline::Round, Outline::Ellipse]
            .into_iter()
            .enumerate()
        {
            let x = 170.0 + i as f32 * 80.0;
            Shape::frame(
                (x, 20.0),
                (x + 64.0, 70.0),
                kind,
                color_argb("#E11D1D"),
                width,
            )
            .paint(&g, 0.0, 0.0);
        }
        let size = crate::draw::text_size(tools.text_size);
        let mut text = Shape::text((170.0, 100.0), color_argb("#FFE000"), size);
        text.set_text("Текст, Ag 123\nвторая строка ".into());
        text.paint(&g, 0.0, 0.0);
        if let Some((x, y, w, h)) = text.caret() {
            g.fill_rect(x.round(), y.round(), w, h.round(), color_argb("#FFE000"));
        }
    }
    blit(&shapes, 560, 460);

    // steps on every kind of color, at 100% and 150%; a mosaic over a text
    let marks = Art::new(540, 200);
    if let Some(g) = marks.graphics() {
        use crate::draw::{STEP_DIAMETER, Shape};
        let colors = ["#E11D1D", "#FFE000", "#FFFFFF", "#2F86FF", "#111111"];
        for (i, color) in colors.into_iter().enumerate() {
            for (j, dpi) in [96u32, 144].into_iter().enumerate() {
                let d = Metrics::new(dpi).f(STEP_DIAMETER);
                let at = (30.0 + i as f32 * 48.0, 30.0 + j as f32 * 50.0);
                let n = [1, 2, 3, 12, 7][i];
                Shape::step(at, n, color_argb(color), d, j == 1).paint(&g, 0.0, 0.0);
            }
        }
        g.fill_rect(260.0, 10.0, 270.0, 180.0, color_argb("#F4F5F7"));
        let ink = color_argb("#1F2430");
        for (k, line) in ["Логин: admin", "Пароль: hunter2", "Токен: 7f3a9c"]
            .into_iter()
            .enumerate()
        {
            let y = 24.0 + k as f32 * 52.0;
            g.fill_text(line, 276.0, y, 22.0, 30.0, ink);
        }
    }
    let base = marks.buf.clone();
    if let Some(g) = marks.graphics() {
        use crate::draw::{MOSAIC_BLOCK, MOSAIC_MIN, Shape};
        let mut dirty = Vec::new();
        for (k, dpi) in [96u32, 144].into_iter().enumerate() {
            let y = 72.0 + k as f32 * 52.0;
            let block = Metrics::new(dpi).px(MOSAIC_BLOCK);
            let mut mosaic =
                Shape::mosaic((370.0, y), block, Metrics::new(dpi).f(MOSAIC_MIN), k == 1);
            mosaic.drag_to((500.0, y + 36.0), &mut dirty);
            mosaic.sample(&base, marks.w, marks.h);
            mosaic.paint(&g, 0.0, 0.0);
        }
    }
    blit(&marks, 440, 680);

    let img = image::RgbaImage::from_raw(w as u32, h as u32, out).unwrap();
    image::save_buffer(
        path,
        img.as_raw(),
        w as u32,
        h as u32,
        image::ExtendedColorType::Rgba8,
    )
    .is_ok()
}

/// Keeps GDI+ alive for the lifetime of the program.
pub fn keep_gdiplus_alive() -> Option<GdiPlus> {
    GdiPlus::init()
}

#[allow(dead_code)]
fn _unused(_: PCWSTR) {}
