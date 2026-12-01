use windows::Win32::Graphics::Gdi::{BitBlt, GetDC, ReleaseDC, SRCCOPY};

use crate::winutil::{Dib, screen_bounds};

/// Minimum selection size; anything smaller counts as a cancel.
pub const MIN_SELECTION: i32 = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Rect {
    pub fn from_points(x0: i32, y0: i32, x1: i32, y1: i32) -> Rect {
        Rect {
            x: x0.min(x1),
            y: y0.min(y1),
            w: (x1 - x0).abs(),
            h: (y1 - y0).abs(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.w < MIN_SELECTION || self.h < MIN_SELECTION
    }

    pub fn clamp(&self, max_w: i32, max_h: i32) -> Rect {
        let x = self.x.clamp(0, (max_w - 1).max(0));
        let y = self.y.clamp(0, (max_h - 1).max(0));
        let w = self.w.clamp(0, max_w - x);
        let h = self.h.clamp(0, max_h - y);
        Rect { x, y, w, h }
    }
}

/// Virtual screen snapshot: BGRA, rows from top to bottom.
pub fn grab() -> Result<(Vec<u8>, i32, i32), String> {
    let (vx, vy, w, h) = screen_bounds();
    let dib = Dib::new(w, h).ok_or_else(|| "не удалось создать DIB под снимок".to_string())?;
    unsafe {
        let screen = GetDC(None);
        let res = BitBlt(dib.hdc, 0, 0, w, h, Some(screen), vx, vy, SRCCOPY);
        ReleaseDC(None, screen);
        res.map_err(|e| format!("BitBlt: {e}"))?;
    }
    Ok((dib.as_slice().to_vec(), w, h))
}

/// Reference to the frame pixels (no copy).
#[derive(Clone, Copy)]
pub struct Frame<'a> {
    pub width: i32,
    pub height: i32,
    pub bgra: &'a [u8],
}

impl Frame<'_> {
    /// RGBA buffer of the region for PNG.
    pub fn crop_rgba(&self, area: Rect) -> (Vec<u8>, i32, i32) {
        let r = area.clamp(self.width, self.height);
        let (w, h) = (r.w.max(1), r.h.max(1));
        let mut out = vec![0u8; (w * h * 4) as usize];
        for row in 0..h {
            let src_row = (((r.y + row) * self.width + r.x) * 4) as usize;
            let dst_row = (row * w * 4) as usize;
            for col in 0..w {
                let s = src_row + (col * 4) as usize;
                let d = dst_row + (col * 4) as usize;
                out[d] = self.bgra[s + 2];
                out[d + 1] = self.bgra[s + 1];
                out[d + 2] = self.bgra[s];
                out[d + 3] = 0xFF;
            }
        }
        (out, w, h)
    }

    pub fn png(&self, area: Rect) -> Result<Vec<u8>, String> {
        use image::ImageEncoder;

        let (rgba, w, h) = self.crop_rgba(area);
        let mut buf: Vec<u8> = Vec::new();
        let encoder = image::codecs::png::PngEncoder::new(&mut buf);
        encoder
            .write_image(&rgba, w as u32, h as u32, image::ExtendedColorType::Rgba8)
            .map_err(|e| format!("PNG: {e}"))?;
        Ok(buf)
    }

    /// DIB without a file header (CF_DIB): 32-bit, bottom-up.
    pub fn dib(&self, area: Rect) -> Vec<u8> {
        let r = area.clamp(self.width, self.height);
        let (w, h) = (r.w.max(1), r.h.max(1));
        let mut out = vec![0u8; 40 + (w * h * 4) as usize];

        out[0..4].copy_from_slice(&40u32.to_le_bytes());
        out[4..8].copy_from_slice(&w.to_le_bytes());
        out[8..12].copy_from_slice(&h.to_le_bytes());
        out[12..14].copy_from_slice(&1u16.to_le_bytes());
        out[14..16].copy_from_slice(&32u16.to_le_bytes());
        out[16..20].copy_from_slice(&0u32.to_le_bytes());
        out[20..24].copy_from_slice(&((w * h * 4) as u32).to_le_bytes());

        for row in 0..h {
            let src_y = h - 1 - row;
            let src = (((r.y + src_y) * self.width + r.x) * 4) as usize;
            let dst = 40 + (row * w * 4) as usize;
            out[dst..dst + (w * 4) as usize]
                .copy_from_slice(&self.bgra[src..src + (w * 4) as usize]);
        }
        out
    }
}
