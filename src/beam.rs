//! The light beam: a soft cone of light from the far top corner of the screen that opens
//! up to the selection, like a projector aimed at it.
//!
//! The cone is the convex hull of the source point and the selection: its two edges are
//! the tangents from the source to the outer selection corners. The light is sampled on a
//! coarse grid, interpolated per pixel and blended in integer math straight into the frame,
//! so a frame costs only the pixels that actually changed.

use crate::capture::Rect;
use crate::ui::Metrics;

/// Dimming: `base * (1 - a) + tint * a` with `a = DIM_ALPHA / 256` (≈ 0.62).
pub const DIM_ALPHA: i32 = 159;
/// rgb(6, 8, 14) as BGR.
pub const DIM_TINT: [i32; 3] = [14, 8, 6];

/// The light is sampled every `GRID` pixels and interpolated in between.
const GRID: i32 = 4;

/// How the light looks.
#[derive(Clone, Copy, Debug)]
pub struct Look {
    /// Share of the dimming the light lifts at full strength.
    pub reveal: f32,
    /// Warm light added on top at full strength, BGR.
    pub glow: [f32; 3],
    /// Edge softness at the source, logical px.
    pub soft0: f32,
    /// Edge softness growth per pixel of distance from the source (penumbra).
    pub soft_k: f32,
    /// Strength near the source and at the selection; the light ramps between them.
    pub near: f32,
    pub far: f32,
    /// Extra brightness along the middle of the cone, 0..1.
    pub core: f32,
}

pub const LOOK: Look = Look {
    reveal: 0.52,
    glow: [10.0, 15.0, 20.0],
    soft0: 2.0,
    soft_k: 0.035,
    near: 0.30,
    far: 1.0,
    core: 0.30,
};

#[derive(Clone, Copy, Debug)]
struct Line {
    nx: f32,
    ny: f32,
    c: f32,
}

impl Line {
    /// The line through `(sx, sy)` along `(dx, dy)`, positive on the side of `(px, py)`.
    fn through(sx: f32, sy: f32, dx: f32, dy: f32, px: f32, py: f32) -> Line {
        let len = (dx * dx + dy * dy).sqrt().max(1e-6);
        let (mut nx, mut ny) = (-dy / len, dx / len);
        if nx * (px - sx) + ny * (py - sy) < 0.0 {
            nx = -nx;
            ny = -ny;
        }
        Line {
            nx,
            ny,
            c: -(nx * sx + ny * sy),
        }
    }

    fn at(&self, x: f32, y: f32) -> f32 {
        self.nx * x + self.ny * y + self.c
    }
}

/// Beam geometry for one selection.
#[derive(Clone, Copy, Debug)]
pub struct Beam {
    look: Look,
    sx: f32,
    sy: f32,
    ux: f32,
    uy: f32,
    /// Axial distance from the source to the selection centre.
    reach: f32,
    edges: [Line; 2],
    soft0: f32,
    soft_k: f32,
    /// How far the soft edge spills outside the cone, at most.
    spill: f32,
    /// The hull ends at the far sides of the selection and never leaves its monitor:
    /// light only in `clip_x0..clip_x1` and in rows `clip_y0..clip_y1`.
    clip_x0: i32,
    clip_x1: i32,
    clip_y0: i32,
    clip_y1: i32,
}

/// Soft edge: the share of `w` that lies outside the geometric edge.
const EDGE_OUT: f32 = 0.4;

fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

impl Beam {
    /// `screen` is the monitor the selection is on, in overlay coordinates: the overlay
    /// spans all monitors, but the light comes from the corner of this one.
    pub fn new(sel: Rect, screen: Rect, m: Metrics) -> Option<Beam> {
        Beam::with_look(sel, screen, m, LOOK)
    }

    pub fn with_look(sel: Rect, screen: Rect, m: Metrics, look: Look) -> Option<Beam> {
        if sel.w < 4 || sel.h < 4 || screen.w <= 0 || screen.h <= 0 {
            return None;
        }
        let cx = sel.x as f32 + sel.w as f32 / 2.0;
        let cy = sel.y as f32 + sel.h as f32 / 2.0;
        let (left, right) = (screen.x, screen.x + screen.w);

        // the far top corner of the monitor, just off its edge
        let off = m.f(6.0);
        let sx = if cx >= left as f32 + screen.w as f32 / 2.0 {
            left as f32 - off
        } else {
            right as f32 + off
        };
        let sy = screen.y as f32 - off;

        let (dx, dy) = (cx - sx, cy - sy);
        let reach = (dx * dx + dy * dy).sqrt();
        if reach < 1.0 {
            return None;
        }
        let (ux, uy) = (dx / reach, dy / reach);

        // tangent corners: the smallest and the largest angle from the axis
        let corners = [
            (sel.x as f32, sel.y as f32),
            ((sel.x + sel.w) as f32, sel.y as f32),
            (sel.x as f32, (sel.y + sel.h) as f32),
            ((sel.x + sel.w) as f32, (sel.y + sel.h) as f32),
        ];
        let angle = |(px, py): (f32, f32)| {
            let (rx, ry) = (px - sx, py - sy);
            (ux * ry - uy * rx).atan2(ux * rx + uy * ry)
        };
        let mut lo = corners[0];
        let mut hi = corners[0];
        let mut a_max = 0.0f32;
        for &p in &corners {
            if angle(p) < angle(lo) {
                lo = p;
            }
            if angle(p) > angle(hi) {
                hi = p;
            }
            a_max = a_max.max((p.0 - sx) * ux + (p.1 - sy) * uy);
        }
        let edges = [
            Line::through(sx, sy, lo.0 - sx, lo.1 - sy, cx, cy),
            Line::through(sx, sy, hi.0 - sx, hi.1 - sy, cx, cy),
        ];

        let soft0 = m.f(look.soft0);
        let soft_k = look.soft_k;
        let (clip_x0, clip_x1) = if sx < sel.x as f32 {
            (left, (sel.x + sel.w).min(right))
        } else {
            (sel.x.max(left), right)
        };
        Some(Beam {
            look,
            sx,
            sy,
            ux,
            uy,
            reach,
            edges,
            soft0,
            soft_k,
            spill: EDGE_OUT * (soft0 + soft_k * a_max) + 1.0,
            clip_x0,
            clip_x1,
            clip_y0: screen.y,
            clip_y1: (sel.y + sel.h).min(screen.y + screen.h),
        })
    }

    /// Light rows: `top()..bottom()`.
    pub fn top(&self) -> i32 {
        self.clip_y0
    }

    pub fn bottom(&self) -> i32 {
        self.clip_y1
    }

    /// Columns of row `y` the light may touch, `x0..x1`.
    pub fn span(&self, y: i32) -> Option<(i32, i32)> {
        if y < self.clip_y0 || y >= self.clip_y1 {
            return None;
        }
        let yc = y as f32 + 0.5;
        let (mut lo, mut hi) = (self.clip_x0 as f32, self.clip_x1 as f32);
        for e in &self.edges {
            // nx * x + k >= 0
            let k = e.ny * yc + e.c + self.spill;
            if e.nx > 1e-6 {
                lo = lo.max(-k / e.nx - 1.0);
            } else if e.nx < -1e-6 {
                hi = hi.min(-k / e.nx + 1.0);
            } else if k < 0.0 {
                return None;
            }
        }
        let x0 = (lo.floor() as i32).max(self.clip_x0);
        let x1 = (hi.ceil() as i32).min(self.clip_x1);
        (x0 < x1).then_some((x0, x1))
    }

    /// Light strength at a point, 0..1.
    fn light(&self, x: f32, y: f32) -> f32 {
        let a = (x - self.sx) * self.ux + (y - self.sy) * self.uy;
        if a <= 0.0 {
            return 0.0;
        }
        let w = self.soft0 + self.soft_k * a;
        let d1 = self.edges[0].at(x, y);
        let d2 = self.edges[1].at(x, y);
        let out = -EDGE_OUT * w;
        if d1 <= out || d2 <= out {
            return 0.0;
        }
        let l = &self.look;
        let edge = smoothstep(out, w + out, d1) * smoothstep(out, w + out, d2);

        // brighter along the middle of the cone
        let (p, q) = (d1.max(0.0), d2.max(0.0));
        let lat = if p + q > 0.0 {
            (4.0 * p * q / ((p + q) * (p + q))).sqrt()
        } else {
            0.0
        };
        let core = 1.0 - l.core + l.core * lat;

        // fades in off the corner and grows towards the selection
        let t = a / self.reach;
        let level = smoothstep(0.0, 0.18, t) * (l.near + (l.far - l.near) * t.min(1.0));

        (edge * core * level).clamp(0.0, 1.0)
    }
}

/// Paints the dimmed screen, the beam and the bright selection into `out` within `area`.
/// All buffers are BGRA rows of `width` pixels.
pub fn paint(
    out: &mut [u8],
    base: &[u8],
    dim: &[u8],
    width: i32,
    area: Rect,
    beam: Option<&Beam>,
    sel: Option<Rect>,
) {
    let stride = width as usize * 4;
    let (ax0, ax1) = (area.x, area.x + area.w);
    for y in area.y..area.y + area.h {
        let row = y as usize * stride;
        let (a, b) = (row + ax0 as usize * 4, row + ax1 as usize * 4);
        out[a..b].copy_from_slice(&dim[a..b]);
    }

    if let Some(beam) = beam {
        paint_beam(out, base, dim, width, area, beam, sel);
    }

    if let Some(s) = sel
        && let Some(r) = crate::app::intersect_rect(s, area)
    {
        for y in r.y..r.y + r.h {
            let row = y as usize * stride;
            let (a, b) = (row + r.x as usize * 4, row + (r.x + r.w) as usize * 4);
            out[a..b].copy_from_slice(&base[a..b]);
        }
    }
}

fn paint_beam(
    out: &mut [u8],
    base: &[u8],
    dim: &[u8],
    width: i32,
    area: Rect,
    beam: &Beam,
    sel: Option<Rect>,
) {
    let y0 = area.y.max(beam.top());
    let y1 = (area.y + area.h).min(beam.bottom());
    if y0 >= y1 {
        return;
    }
    let stride = width as usize * 4;
    let l = &beam.look;
    let reveal = (l.reveal * 256.0) as i32;
    // glow is in 0..255 colour units per full light (lv = 256)
    let glow = l.glow.map(|g| g as i32);

    // grid samples covering the area
    let gx0 = area.x / GRID;
    let gx1 = (area.x + area.w - 1) / GRID + 1;
    let gy0 = y0 / GRID;
    let gy1 = (y1 - 1) / GRID + 1;
    let cols = (gx1 - gx0 + 1) as usize;
    let mut grid = vec![0i32; cols * (gy1 - gy0 + 1) as usize];
    for gy in gy0..=gy1 {
        let yc = (gy * GRID) as f32 + 0.5;
        // only the columns the light can reach in the rows this grid line serves
        let mut lo = i32::MAX;
        let mut hi = i32::MIN;
        for y in [gy * GRID - GRID, gy * GRID, gy * GRID + GRID] {
            if let Some((s0, s1)) = beam.span(y.clamp(beam.top(), beam.bottom() - 1)) {
                lo = lo.min(s0);
                hi = hi.max(s1);
            }
        }
        if lo >= hi {
            continue;
        }
        let c0 = (lo / GRID - 1).max(gx0);
        let c1 = (hi / GRID + 1).min(gx1);
        let line = (gy - gy0) as usize * cols;
        for gx in c0..=c1 {
            let v = beam.light((gx * GRID) as f32 + 0.5, yc);
            grid[line + (gx - gx0) as usize] = (v * 65536.0) as i32;
        }
    }

    let mut row_vals = vec![0i32; cols];
    for y in y0..y1 {
        let Some((s0, s1)) = beam.span(y) else {
            continue;
        };
        let s0 = s0.max(area.x);
        let s1 = s1.min(area.x + area.w);
        if s0 >= s1 {
            continue;
        }
        // vertical interpolation of the two grid lines around this row
        let gy = y / GRID;
        let fy = y - gy * GRID;
        let top = (gy - gy0) as usize * cols;
        let bot = top + cols;
        for (i, v) in row_vals.iter_mut().enumerate() {
            let (t, b) = (grid[top + i], grid[bot + i]);
            *v = t + (b - t) / GRID * fy;
        }

        // the selection hides the light under it
        let pieces = match sel {
            Some(s) if y >= s.y && y < s.y + s.h => [(s0, s1.min(s.x)), (s0.max(s.x + s.w), s1)],
            _ => [(s0, s1), (0, 0)],
        };
        let row = y as usize * stride;
        for (p0, p1) in pieces {
            for x in p0..p1 {
                let gx = x / GRID;
                let i = (gx - gx0) as usize;
                let (v0, v1) = (row_vals[i], row_vals[i + 1]);
                let v = v0 + (v1 - v0) / GRID * (x - gx * GRID);
                let lv = v >> 8; // 0..256
                if lv <= 0 {
                    continue;
                }
                let m = (lv * reveal) >> 8;
                let o = row + x as usize * 4;
                for c in 0..3 {
                    let d = dim[o + c] as i32;
                    let bc = base[o + c] as i32;
                    let px = d + (((bc - d) * m) >> 8) + ((lv * glow[c]) >> 8);
                    out[o + c] = px.clamp(0, 255) as u8;
                }
            }
        }
    }
}

/// Dims a whole snapshot: `base * (1 - a) + tint * a`.
pub fn dim_into(base: &[u8], dim: &mut [u8]) {
    let keep = 256 - DIM_ALPHA;
    let tint = DIM_TINT.map(|t| t * DIM_ALPHA);
    for (d, b) in dim
        .as_chunks_mut::<4>()
        .0
        .iter_mut()
        .zip(base.as_chunks::<4>().0)
    {
        d[0] = ((b[0] as i32 * keep + tint[0]) >> 8) as u8;
        d[1] = ((b[1] as i32 * keep + tint[1]) >> 8) as u8;
        d[2] = ((b[2] as i32 * keep + tint[2]) >> 8) as u8;
        d[3] = 255;
    }
}

/// Offline beam check: takes a PNG screen snapshot and draws the overlay to a file.
pub fn preview(src: &std::path::Path, dst: &std::path::Path, look: Look) -> bool {
    let Ok(img) = image::open(src) else {
        return false;
    };
    let rgba = img.to_rgba8();
    let (w, h) = (rgba.width() as i32, rgba.height() as i32);
    let mut base = vec![0u8; (w * h * 4) as usize];
    for (i, px) in rgba.pixels().enumerate() {
        base[i * 4] = px[2];
        base[i * 4 + 1] = px[1];
        base[i * 4 + 2] = px[0];
        base[i * 4 + 3] = 255;
    }
    let mut dim = vec![0u8; base.len()];
    dim_into(&base, &mut dim);

    let sel = Rect {
        x: (w as f32 * 0.12) as i32,
        y: (h as f32 * 0.38) as i32,
        w: (w as f32 * 0.46) as i32,
        h: (h as f32 * 0.30) as i32,
    };
    let m = Metrics::new(144);
    let full = Rect { x: 0, y: 0, w, h };
    let beam = Beam::with_look(sel, full, m, look);
    let mut out = vec![0u8; base.len()];
    paint(&mut out, &base, &dim, w, full, beam.as_ref(), Some(sel));

    // the selection border: white at 60%
    let stroke = m.stroke().round() as i32;
    for y in sel.y..sel.y + sel.h {
        for x in sel.x..sel.x + sel.w {
            let edge = y < sel.y + stroke
                || y >= sel.y + sel.h - stroke
                || x < sel.x + stroke
                || x >= sel.x + sel.w - stroke;
            if edge {
                let o = ((y * w + x) * 4) as usize;
                for c in 0..3 {
                    out[o + c] = ((out[o + c] as u32 * 102 + 255 * 153) / 255) as u8;
                }
            }
        }
    }

    let mut rgba_out = vec![0u8; out.len()];
    for (i, px) in out.as_chunks::<4>().0.iter().enumerate() {
        rgba_out[i * 4] = px[2];
        rgba_out[i * 4 + 1] = px[1];
        rgba_out[i * 4 + 2] = px[0];
        rgba_out[i * 4 + 3] = 255;
    }
    image::save_buffer(
        dst,
        &rgba_out,
        w as u32,
        h as u32,
        image::ExtendedColorType::Rgba8,
    )
    .is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sel() -> Rect {
        Rect {
            x: 300,
            y: 640,
            w: 1160,
            h: 500,
        }
    }

    const SCREEN: Rect = Rect {
        x: 0,
        y: 0,
        w: 2520,
        h: 1680,
    };

    #[test]
    fn source_is_the_far_top_corner() {
        let m = Metrics::new(144);
        let b = Beam::new(sel(), SCREEN, m).unwrap();
        assert!(b.sx > 2520.0 && b.sy < 0.0);
        let right = Rect { x: 1800, ..sel() };
        let b = Beam::new(right.clamp(2520, 1680), SCREEN, m).unwrap();
        assert!(b.sx < 0.0);
    }

    #[test]
    fn source_stays_on_the_selection_monitor() {
        // two monitors side by side: 2520 px on the left, 1920 x 1080 on the right, lower
        let m = Metrics::new(144);
        let left = SCREEN;
        let right = Rect {
            x: 2520,
            y: 300,
            w: 1920,
            h: 1080,
        };
        // a selection on the left half of the left monitor: the source is its top right
        // corner, not the far edge of the right monitor
        let b = Beam::new(sel(), left, m).unwrap();
        assert!(b.sx > 2520.0 && b.sx < 2540.0);
        assert!(b.span(700).unwrap().1 <= 2520);
        // a selection on the right monitor: light only on it
        let s = Rect {
            x: 2700,
            y: 800,
            w: 600,
            h: 300,
        };
        let b = Beam::new(s, right, m).unwrap();
        assert!(b.sx > 4440.0 && b.sy < 300.0 && b.sy > 280.0);
        assert!(b.span(200).is_none());
        assert!(b.span(900).unwrap().0 >= 2700);
    }

    #[test]
    fn light_stays_inside_the_cone() {
        let m = Metrics::new(144);
        let b = Beam::new(sel(), SCREEN, m).unwrap();
        // along the axis, near the selection: lit
        assert!(b.light(1500.0, 600.0) > 0.3);
        // far outside the cone: dark
        assert_eq!(b.light(200.0, 200.0), 0.0);
        assert_eq!(b.light(2400.0, 1400.0), 0.0);
        // no light below the selection or left of it
        assert!(b.span(1200).is_none());
        let (x0, _) = b.span(700).unwrap();
        assert!(x0 >= 300);
    }

    #[test]
    fn tiny_selection_has_no_beam() {
        let m = Metrics::new(144);
        let r = Rect {
            x: 10,
            y: 10,
            w: 3,
            h: 50,
        };
        assert!(Beam::new(r, SCREEN, m).is_none());
    }
}
