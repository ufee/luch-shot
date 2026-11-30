use std::ptr::null_mut;

use windows::core::BOOL;
use windows::Win32::Graphics::Gdi::HDC;
use windows::Win32::Graphics::GdiPlus::{
    GdipAddPathArc, GdipClosePathFigure, GdipCreateBitmapFromScan0, GdipCreateFont,
    GdipCreateFontFamilyFromName, GdipCreateFromHDC, GdipCreatePath, GdipCreatePen1,
    GdipCreateSolidFill, GdipCreateStringFormat, GdipDeleteBrush, GdipDeleteFont,
    GdipDeleteFontFamily, GdipDeleteGraphics, GdipDeletePath, GdipDeletePen, GdipDeleteStringFormat,
    GdipDisposeImage, GdipDrawImageRectI, GdipDrawPath, GdipDrawString, GdipFillPath,
    GdipGetImageGraphicsContext, GdipMeasureString, GdipSetCompositingMode,
    GdipSetInterpolationMode, GdipSetPixelOffsetMode, GdipSetSmoothingMode,
    GdipSetStringFormatAlign, GdipSetStringFormatFlags, GdipSetStringFormatLineAlign,
    GdipSetTextRenderingHint, GdiplusShutdown, GdiplusStartup, GdiplusStartupInput,
    GdiplusStartupOutput, CompositingModeSourceOver, FillModeAlternate,
    InterpolationModeHighQualityBicubic, PixelOffsetModeHighQuality, RectF, SmoothingModeAntiAlias,
    StringAlignmentNear, StringFormatFlagsNoWrap, TextRenderingHintAntiAlias, UnitPixel, GpBitmap,
    GpBrush, GpFont, GpFontFamily, GpGraphics, GpPath, GpPen, GpSolidFill, GpStringFormat,
};
use windows::core::PCWSTR;

use crate::winutil::{pcw, wide};

/// PixelFormat32bppARGB
const FMT_ARGB: i32 = 0x0026_200A;

/// Геометрия макета задана в логических пикселях (96 DPI) и умножается на масштаб экрана.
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

    // панель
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
        self.f(17.0)
    }
    pub fn btn_radius(&self) -> f32 {
        self.f(7.0)
    }
    pub fn swatch_radius(&self) -> f32 {
        self.f(5.0)
    }
    pub fn panel_margin(&self) -> i32 {
        self.px(48.0)
    }
    pub fn panel_w(&self) -> i32 {
        self.pad() * 2 + self.btn() * 8 + self.swatch() + self.gap() * 8
    }

    // палитра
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
        self.f(13.0)
    }
    pub fn pal_margin(&self) -> i32 {
        self.px(56.0)
    }
    pub fn pal_w(&self) -> i32 {
        self.pal_pad() * 2 + self.pal_cell() * 5 + self.pal_gap() * 4
    }
    pub fn pal_h(&self) -> i32 {
        self.pal_pad() * 2 + self.pal_cell() * 2 + self.pal_gap()
    }

    // прочее
    pub fn stroke(&self) -> f32 {
        self.f(1.0).max(1.0)
    }
    pub fn label_font(&self) -> f32 {
        self.f(10.0)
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
pub const BORDER: u32 = 0x99FF_FFFF;

/// Прямоугольник кнопки панели внутри панели (x, y, w, h).
pub fn panel_button_rect(m: Metrics, i: usize) -> (i32, i32, i32, i32) {
    let mut x = m.pad();
    for k in 0..=i {
        if k == i {
            return if i == 4 {
                (x, (m.panel_h() - m.swatch()) / 2, m.swatch(), m.swatch())
            } else {
                (x, (m.panel_h() - m.btn()) / 2, m.btn(), m.btn())
            };
        }
        x += if k == 4 { m.swatch() } else { m.btn() } + m.gap();
    }
    (0, 0, 0, 0)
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

/// Растровая поверхность ARGB (straight alpha), на которой рисует GDI+.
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

    pub fn from_bgra(w: i32, h: i32, buf: Vec<u8>) -> Art {
        assert!(buf.len() >= (w * h * 4) as usize);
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
        let status =
            GdipCreateBitmapFromScan0(w, h, w * 4, FMT_ARGB, Some(buf.as_ptr()), &mut bmp);
        if status.0 != 0 {
            null_mut()
        } else {
            bmp
        }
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
            let _ = GdipSetTextRenderingHint(g, TextRenderingHintAntiAlias);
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

    fn stroke_path(&self, path: *mut GpPath, argb: u32, width: f32) {
        unsafe {
            let mut pen: *mut GpPen = null_mut();
            if GdipCreatePen1(argb, width, UnitPixel, &mut pen).0 == 0 {
                let _ = GdipDrawPath(self.g, pen, path);
                let _ = GdipDeletePen(pen);
            }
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

    pub fn text(&self, text: &str, x: f32, y: f32, size_px: f32, bold: bool, argb: u32) -> (f32, f32) {
        let mut size = (0.0f32, 0.0f32);
        unsafe {
            let name = wide("Segoe UI");
            let mut family: *mut GpFontFamily = null_mut();
            if GdipCreateFontFamilyFromName(pcw(&name), null_mut(), &mut family).0 != 0 {
                return size;
            }
            let mut font: *mut GpFont = null_mut();
            let style = if bold { 1 } else { 0 };
            if GdipCreateFont(family, size_px, style, UnitPixel, &mut font).0 != 0 {
                let _ = GdipDeleteFontFamily(family);
                return size;
            }

            let mut format: *mut GpStringFormat = null_mut();
            let _ = GdipCreateStringFormat(0, 0, &mut format);
            if !format.is_null() {
                let _ = GdipSetStringFormatFlags(format, StringFormatFlagsNoWrap.0);
                let _ = GdipSetStringFormatAlign(format, StringAlignmentNear);
                let _ = GdipSetStringFormatLineAlign(format, StringAlignmentNear);
            }

            let layout = RectF {
                X: x,
                Y: y,
                Width: 4096.0,
                Height: 512.0,
            };
            let mut bbox = RectF::default();
            let mut fitted = 0i32;
            let mut lines = 0i32;
            let wtext = wide(text);
            if GdipMeasureString(
                self.g,
                pcw(&wtext),
                -1,
                font,
                &layout,
                format,
                &mut bbox,
                &mut fitted,
                &mut lines,
            )
            .0 == 0
            {
                size = (bbox.Width, bbox.Height);
            }

            let mut brush: *mut GpSolidFill = null_mut();
            if GdipCreateSolidFill(argb, &mut brush).0 == 0 {
                let _ = GdipDrawString(
                    self.g,
                    pcw(&wtext),
                    -1,
                    font,
                    &layout,
                    format,
                    brush as *const GpBrush,
                );
                let _ = GdipDeleteBrush(brush as *mut GpBrush);
            }

            if !format.is_null() {
                let _ = GdipDeleteStringFormat(format);
            }
            let _ = GdipDeleteFont(font);
            let _ = GdipDeleteFontFamily(family);
        }
        size
    }
}

impl Drop for Canvas {
    fn drop(&mut self) {
        unsafe {
            let _ = GdipDeleteGraphics(self.g);
        }
    }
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

// --- атлас иконок ---

pub const ICON_COUNT: usize = 8;
const ICON_SRC: i32 = 64;

pub struct Icons {
    cells: Vec<Art>,
}

impl Icons {
    pub fn load() -> Option<Icons> {
        let bytes = include_bytes!("../assets/icons.png");
        let img = image::load_from_memory(bytes).ok()?.to_rgba8();
        let mut cells = Vec::with_capacity(ICON_COUNT);
        for i in 0..ICON_COUNT {
            let x0 = (i as i32 * ICON_SRC) as u32;
            let mut buf = vec![0u8; (ICON_SRC * ICON_SRC * 4) as usize];
            for row in 0..ICON_SRC as u32 {
                for col in 0..ICON_SRC as u32 {
                    let px = img.get_pixel(x0 + col, row);
                    let idx = ((row * ICON_SRC as u32 + col) * 4) as usize;
                    buf[idx] = px[2];
                    buf[idx + 1] = px[1];
                    buf[idx + 2] = px[0];
                    buf[idx + 3] = px[3];
                }
            }
            cells.push(Art::from_bgra(ICON_SRC, ICON_SRC, buf));
        }
        Some(Icons { cells })
    }

    pub fn get(&self, index: usize) -> *mut GpBitmap {
        self.cells.get(index).map(|a| a.bmp).unwrap_or(null_mut())
    }

    /// Освобождает GDI+-ресурсы до остановки GDI+.
    pub fn clear(&mut self) {
        self.cells.clear();
    }
}

fn icon_index(button: usize) -> usize {
    match button {
        0 => 0, // arrow
        1 => 1, // pen
        2 => 2, // rect
        3 => 3, // text
        5 => 4, // undo
        6 => 5, // save
        7 => 6, // copy
        8 => 7, // close
        _ => 0,
    }
}

pub fn render_panel(icons: &Icons, hover: Option<usize>, color: u32, m: Metrics) -> Art {
    let margin = m.panel_margin();
    let (pw, ph) = (m.panel_w(), m.panel_h());
    let art = Art::new(pw + margin * 2, ph + margin * 2);
    let Some(g) = art.graphics() else { return art };

    let ox = margin as f32;
    let oy = margin as f32;
    let radius = m.panel_radius();
    let shadow_offset = m.f(12.0);

    for i in (0..18).rev() {
        let e = m.f(i as f32 * 1.35) + m.f(2.0);
        let t = 1.0 - i as f32 / 18.0;
        let alpha = (t.powi(2) * 0.085 * 255.0) as u32;
        g.fill_round(
            ox - e,
            oy - e + shadow_offset,
            pw as f32 + e * 2.0,
            ph as f32 + e * 2.0,
            radius + e,
            alpha << 24,
        );
    }

    g.fill_round(ox, oy, pw as f32, ph as f32, radius, BG);

    for i in 0..9usize {
        let (bx, by, bw, bh) = panel_button_rect(m, i);
        let x = ox + bx as f32;
        let y = oy + by as f32;
        if i == 4 {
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
            if hover == Some(i) {
                g.fill_round(x, y, bw as f32, bh as f32, m.btn_radius(), HOVER);
            }
            let icon = icons.get(icon_index(i));
            let inset = (m.btn() - m.icon()) / 2;
            g.draw_image(icon, x as i32 + inset, y as i32 + inset, m.icon(), m.icon());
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

    for i in (0..22).rev() {
        let e = m.f(i as f32 * 1.6) + m.f(2.0);
        let t = 1.0 - i as f32 / 22.0;
        let alpha = (t.powi(2) * 0.085 * 255.0) as u32;
        g.fill_round(
            ox - e,
            oy - e + m.f(18.0),
            pw as f32 + e * 2.0,
            ph as f32 + e * 2.0,
            radius + e,
            alpha << 24,
        );
    }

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
        g.fill_round(x, y, cw as f32, ch as f32, m.swatch_radius(), color_argb(hex));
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

/// Плашка с размером выделения: `Ш × В`.
pub fn render_label(text: &str, m: Metrics) -> Art {
    let font = m.label_font();
    let probe = Art::new(m.px(360.0), m.px(60.0));
    let (tw, th) = probe
        .graphics()
        .map(|g| g.text(text, 0.0, 0.0, font, true, 0xFFFF_FFFF))
        .unwrap_or((m.f(40.0), m.f(13.0)));

    let w = tw.ceil() as i32 + m.label_pad_x() * 2;
    let h = th.ceil() as i32 + m.label_pad_y() * 2;
    let art = Art::new(w.max(m.px(12.0)), h.max(m.px(12.0)));
    if let Some(g) = art.graphics() {
        g.fill_round(
            0.0,
            0.0,
            w as f32,
            h as f32,
            m.label_radius(),
            0xEB10_1219,
        );
        g.text(
            text,
            m.label_pad_x() as f32,
            m.label_pad_y() as f32,
            font,
            true,
            0xFFFF_FFFF,
        );
    }
    art
}

/// Отладочная отрисовка панели и палитры в PNG (режим `--preview`).
pub fn preview(path: &std::path::Path) -> bool {
    let _gp = match GdiPlus::init() {
        Some(g) => g,
        None => return false,
    };
    let Some(icons) = Icons::load() else {
        return false;
    };
    let m = Metrics::new(96);
    let panel = render_panel(&icons, Some(7), color_argb("#E11D1D"), m);
    let palette = render_palette(1, Some(3), m);
    let label = render_label("660 × 372", m);

    let w = 1000i32;
    let h = 420i32;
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
                // GDI+ пишет ARGB, в памяти это BGRA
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

/// Держит GDI+ живым на время работы программы.
pub fn keep_gdiplus_alive() -> Option<GdiPlus> {
    GdiPlus::init()
}

#[allow(dead_code)]
fn _unused(_: PCWSTR) {}
