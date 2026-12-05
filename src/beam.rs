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

/// Below this many pixels a frame is painted on the calling thread: starting the
/// workers would cost more than they save.
const PARALLEL_MIN_PX: i64 = 150_000;

/// At most this many threads paint one frame.
const MAX_WORKERS: usize = 8;

fn workers() -> usize {
    static N: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
    *N.get_or_init(|| {
        std::thread::available_parallelism()
            .map_or(1, |n| n.get())
            .clamp(1, MAX_WORKERS)
    })
}

/// Paints the dimmed screen, the beam and the bright selection into `out` within
/// `rects`. All buffers are BGRA rows of `width` pixels.
///
/// A large frame is split into bands of rows, one per worker thread, balanced by the
/// pixels to paint; every pixel depends on its position only, so the result is the
/// same as on one thread.
pub fn paint(
    out: &mut [u8],
    base: &[u8],
    dim: &[u8],
    width: i32,
    rects: &[Rect],
    beam: Option<&Beam>,
    sel: Option<Rect>,
) {
    let total: i64 = rects.iter().map(|r| r.w as i64 * r.h as i64).sum();
    let threads = workers();
    let Some(span) = rows_of(rects).filter(|_| threads > 1 && total >= PARALLEL_MIN_PX) else {
        for r in rects {
            paint_area(out, 0, base, dim, width, *r, beam, sel);
        }
        return;
    };

    // pixels to paint per row, then band edges at equal shares of them
    let (y0, y1) = span;
    let mut per_row = vec![0i64; (y1 - y0) as usize];
    for r in rects {
        for n in &mut per_row[(r.y - y0) as usize..(r.y + r.h - y0) as usize] {
            *n += r.w as i64;
        }
    }
    let mut edges = vec![y0];
    let mut acc = 0i64;
    for (i, n) in per_row.iter().enumerate() {
        acc += n;
        if acc * threads as i64 >= total * edges.len() as i64 && edges.len() < threads {
            edges.push(y0 + i as i32 + 1);
        }
    }
    edges.push(y1);
    edges.dedup();

    let stride = width as usize * 4;
    let mut rest = &mut out[y0 as usize * stride..y1 as usize * stride];
    std::thread::scope(|scope| {
        for pair in edges.windows(2) {
            let (b0, b1) = (pair[0], pair[1]);
            let (band, tail) = std::mem::take(&mut rest).split_at_mut((b1 - b0) as usize * stride);
            rest = tail;
            let mut job = move || {
                for r in rects {
                    let top = r.y.max(b0);
                    let bottom = (r.y + r.h).min(b1);
                    if top < bottom {
                        let part = Rect {
                            y: top,
                            h: bottom - top,
                            ..*r
                        };
                        paint_area(band, b0, base, dim, width, part, beam, sel);
                    }
                }
            };
            // the last band runs here, the rest on workers
            if b1 == y1 {
                job();
            } else {
                scope.spawn(job);
            }
        }
    });
}

/// The rows `rects` cover: `top..bottom`.
fn rows_of(rects: &[Rect]) -> Option<(i32, i32)> {
    let top = rects.iter().map(|r| r.y).min()?;
    let bottom = rects.iter().map(|r| r.y + r.h).max()?;
    (top < bottom).then_some((top, bottom))
}

/// Paints one area; `out` holds the frame's rows from `oy` on.
#[allow(clippy::too_many_arguments)]
fn paint_area(
    out: &mut [u8],
    oy: i32,
    base: &[u8],
    dim: &[u8],
    width: i32,
    area: Rect,
    beam: Option<&Beam>,
    sel: Option<Rect>,
) {
    if area.w <= 0 || area.h <= 0 {
        return;
    }
    let stride = width as usize * 4;
    let (ax0, ax1) = (area.x as usize * 4, (area.x + area.w) as usize * 4);
    for y in area.y..area.y + area.h {
        let (row, orow) = (y as usize * stride, (y - oy) as usize * stride);
        out[orow + ax0..orow + ax1].copy_from_slice(&dim[row + ax0..row + ax1]);
    }

    if let Some(beam) = beam {
        paint_beam(out, oy, base, dim, width, area, beam, sel);
    }

    if let Some(s) = sel
        && let Some(r) = crate::app::intersect_rect(s, area)
    {
        let (x0, x1) = (r.x as usize * 4, (r.x + r.w) as usize * 4);
        for y in r.y..r.y + r.h {
            let (row, orow) = (y as usize * stride, (y - oy) as usize * stride);
            out[orow + x0..orow + x1].copy_from_slice(&base[row + x0..row + x1]);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn paint_beam(
    out: &mut [u8],
    oy: i32,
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
        let (row, orow) = (y as usize * stride, (y - oy) as usize * stride);
        for (p0, p1) in pieces {
            if p0 >= p1 {
                continue;
            }
            let (a, b) = (p0 as usize * 4, p1 as usize * 4);
            let dst = out[orow + a..orow + b].as_chunks_mut::<4>().0;
            let src_dim = dim[row + a..row + b].as_chunks::<4>().0;
            let src_base = base[row + a..row + b].as_chunks::<4>().0;
            // one grid cell at a time: the light steps by a constant inside it
            let mut x = p0;
            let mut k = 0usize;
            while x < p1 {
                let gx = x / GRID;
                let cell_end = ((gx + 1) * GRID).min(p1);
                let i = (gx - gx0) as usize;
                let (v0, v1) = (row_vals[i], row_vals[i + 1]);
                let step = (v1 - v0) / GRID;
                let n = (cell_end - x) as usize;
                if v0.max(v1) >> 8 > 0 {
                    let mut v = v0 + step * (x - gx * GRID);
                    for j in k..k + n {
                        let lv = v >> 8; // 0..256
                        v += step;
                        if lv <= 0 {
                            continue;
                        }
                        let m = (lv * reveal) >> 8;
                        let (o, d, bp) = (&mut dst[j], &src_dim[j], &src_base[j]);
                        for c in 0..3 {
                            let (d, bc) = (d[c] as i32, bp[c] as i32);
                            let px = d + (((bc - d) * m) >> 8) + ((lv * glow[c]) >> 8);
                            o[c] = px.clamp(0, 255) as u8;
                        }
                    }
                }
                k += n;
                x = cell_end;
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
    paint(&mut out, &base, &dim, w, &[full], beam.as_ref(), Some(sel));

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

    /// A noisy BGRA snapshot of `w` x `h` and its dimmed copy.
    fn snapshot(w: i32, h: i32) -> (Vec<u8>, Vec<u8>) {
        let mut s = 0x2545_F491_u32;
        let base: Vec<u8> = (0..w * h * 4)
            .map(|_| {
                s ^= s << 13;
                s ^= s >> 17;
                s ^= s << 5;
                s as u8
            })
            .collect();
        let mut dim = vec![0u8; base.len()];
        dim_into(&base, &mut dim);
        (base, dim)
    }

    /// Frames of a selection dragged across the screen: (selection, its beam).
    fn sweep(frames: i32) -> Vec<(Rect, Beam)> {
        let m = Metrics::new(144);
        (0..frames)
            .filter_map(|i| {
                let s = Rect {
                    x: 200 + i * 1800 / frames,
                    y: 500 + i * 600 / frames,
                    w: 520,
                    h: 340,
                };
                Beam::new(s, SCREEN, m).map(|b| (s, b))
            })
            .collect()
    }

    /// Frame time of the beam over the whole screen, release build:
    /// `cargo test --release beam_bench -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn beam_bench() {
        let (w, h) = (SCREEN.w, SCREEN.h);
        let (base, dim) = snapshot(w, h);
        let mut out = vec![0u8; base.len()];
        let frames = sweep(120);
        // the overlay repaints in bands of 16 rows: the whole screen, or the cone only
        let screen_bands: Vec<Rect> = (0..h)
            .step_by(16)
            .map(|y| Rect {
                x: 0,
                y,
                w,
                h: 16.min(h - y),
            })
            .collect();
        let cone_bands = |b: &Beam| -> Vec<Rect> {
            screen_bands
                .iter()
                .filter_map(|r| {
                    let spans = (r.y..r.y + r.h).filter_map(|y| b.span(y));
                    let (lo, hi) = spans.fold((i32::MAX, i32::MIN), |(lo, hi), (s0, s1)| {
                        (lo.min(s0), hi.max(s1))
                    });
                    (lo < hi).then_some(Rect {
                        x: lo,
                        w: hi - lo,
                        ..*r
                    })
                })
                .collect()
        };
        for (name, cone) in [("screen", false), ("cone", true)] {
            let mut times = Vec::new();
            let mut px = 0i64;
            for _ in 0..3 {
                for (s, b) in &frames {
                    let rects = if cone {
                        cone_bands(b)
                    } else {
                        screen_bands.clone()
                    };
                    px += rects.iter().map(|r| r.w as i64 * r.h as i64).sum::<i64>();
                    let t = std::time::Instant::now();
                    paint(&mut out, &base, &dim, w, &rects, Some(b), Some(*s));
                    times.push(t.elapsed().as_secs_f64() * 1000.0);
                }
            }
            let mpx = px as f64 / times.len() as f64 / 1e6;
            times.sort_by(f64::total_cmp);
            let avg = times.iter().sum::<f64>() / times.len() as f64;
            let p95 = times[times.len() * 95 / 100];
            println!("beam {name} {mpx:.2} Mpx: avg {avg:.2} ms, p95 {p95:.2} ms");
        }
    }

    /// The light blend as it was written first, pixel by pixel: the fast path must
    /// give the same bytes.
    fn reference(base: &[u8], dim: &[u8], w: i32, area: Rect, beam: &Beam, sel: Rect) -> Vec<u8> {
        let mut out = dim.to_vec();
        let l = &beam.look;
        let reveal = (l.reveal * 256.0) as i32;
        let glow = l.glow.map(|g| g as i32);
        let gs = |x: i32, y: i32| (beam.light(x as f32 + 0.5, y as f32 + 0.5) * 65536.0) as i32;
        for y in area.y..area.y + area.h {
            let Some((s0, s1)) = beam.span(y) else {
                continue;
            };
            let gy = y / GRID;
            let fy = y - gy * GRID;
            for x in s0.max(area.x)..s1.min(area.x + area.w) {
                if sel.x <= x && x < sel.x + sel.w && sel.y <= y && y < sel.y + sel.h {
                    continue;
                }
                let gx = x / GRID;
                let at = |gx: i32| {
                    let (t, b) = (gs(gx * GRID, gy * GRID), gs(gx * GRID, gy * GRID + GRID));
                    t + (b - t) / GRID * fy
                };
                let (v0, v1) = (at(gx), at(gx + 1));
                let lv = (v0 + (v1 - v0) / GRID * (x - gx * GRID)) >> 8;
                if lv <= 0 {
                    continue;
                }
                let m = (lv * reveal) >> 8;
                let o = (y * w + x) as usize * 4;
                for c in 0..3 {
                    let (d, bc) = (dim[o + c] as i32, base[o + c] as i32);
                    let px = d + (((bc - d) * m) >> 8) + ((lv * glow[c]) >> 8);
                    out[o + c] = px.clamp(0, 255) as u8;
                }
            }
        }
        for y in sel.y..sel.y + sel.h {
            let o = (y * w + sel.x) as usize * 4;
            let n = sel.w as usize * 4;
            out[o..o + n].copy_from_slice(&base[o..o + n]);
        }
        out
    }

    #[test]
    fn fast_parallel_paint_matches_the_reference() {
        let (w, h) = (SCREEN.w, SCREEN.h);
        let (base, dim) = snapshot(w, h);
        for (s, b) in sweep(5) {
            // ragged bands, some sharing rows, all over the screen: workers kick in
            let rects: Vec<Rect> = (0..h)
                .step_by(16)
                .flat_map(|y| {
                    let hh = 16.min(h - y);
                    [
                        Rect {
                            x: 0,
                            y,
                            w: w / 2 + 7,
                            h: hh,
                        },
                        Rect {
                            x: w / 2 - 5,
                            y,
                            w: w / 2 + 5,
                            h: hh,
                        },
                    ]
                })
                .collect();
            let mut out = vec![0u8; base.len()];
            paint(&mut out, &base, &dim, w, &rects, Some(&b), Some(s));
            assert!(out == reference(&base, &dim, w, SCREEN, &b, s), "{s:?}");
            // a small area stays on this thread
            let small = Rect {
                x: s.x - 40,
                y: s.y - 30,
                w: 90,
                h: 70,
            };
            let mut out = dim.clone();
            paint(&mut out, &base, &dim, w, &[small], Some(&b), Some(s));
            let want = reference(&base, &dim, w, small, &b, s);
            let row = |buf: &[u8], y: i32| {
                let o = (y * w + small.x) as usize * 4;
                buf[o..o + small.w as usize * 4].to_vec()
            };
            for y in small.y..small.y + small.h {
                assert_eq!(row(&out, y), row(&want, y), "row {y}");
            }
        }
    }
}
