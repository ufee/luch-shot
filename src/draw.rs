//! Drawing over the selection: tools and the shapes they leave, in overlay pixels.

use crate::capture::Rect;
use crate::ui::Canvas;

/// A stroke width from the config (`tools.*_width`), in logical pixels: a broken
/// value stays drawable.
pub fn stroke_width(config: u8) -> f32 {
    f32::from(config.clamp(1, 16))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    Arrow,
}

impl Tool {
    /// The panel button of the tool.
    pub fn button(self) -> usize {
        match self {
            Tool::Arrow => 0,
        }
    }

    pub fn from_button(index: usize) -> Option<Tool> {
        match index {
            0 => Some(Tool::Arrow),
            _ => None,
        }
    }
}

type Pt = (f32, f32);

/// Arrow head length and half its width, in stroke widths.
const HEAD_LEN: f32 = 6.0;
const HEAD_HALF: f32 = 3.2;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shape {
    /// A line from `from` with a filled head at `to`.
    Arrow {
        from: Pt,
        to: Pt,
        color: u32,
        width: f32,
    },
}

/// Where an arrow is drawn: the shaft and the head triangle (tip, left, right).
#[derive(Clone, Copy, Debug, PartialEq)]
struct ArrowGeom {
    shaft: (Pt, Pt),
    head: [Pt; 3],
    /// Width of the outline that rounds the head's corners.
    round: f32,
}

fn arrow_geom(from: Pt, to: Pt, width: f32) -> Option<ArrowGeom> {
    let (dx, dy) = (to.0 - from.0, to.1 - from.1);
    let len = dx.hypot(dy);
    if len < 1.0 {
        return None;
    }
    let (ux, uy) = (dx / len, dy / len);
    // a short arrow gets a smaller head, so it stays an arrow and not a triangle
    let k = (len * 0.6 / (width * HEAD_LEN)).min(1.0);
    let (head_len, half) = (width * HEAD_LEN * k, width * HEAD_HALF * k);
    let round = width * 0.5 * k;
    // the rounding outline grows the head by round / 2: keep the tip on the cursor
    let tip = (to.0 - ux * round / 2.0, to.1 - uy * round / 2.0);
    let base = (tip.0 - ux * head_len, tip.1 - uy * head_len);
    let (nx, ny) = (-uy * half, ux * half);
    // the shaft goes into the head, so no seam shows between them
    let shaft_end = (base.0 + ux * head_len * 0.3, base.1 + uy * head_len * 0.3);
    Some(ArrowGeom {
        shaft: (from, shaft_end),
        head: [tip, (base.0 + nx, base.1 + ny), (base.0 - nx, base.1 - ny)],
        round,
    })
}

impl Shape {
    pub fn arrow(from: Pt, to: Pt, color: u32, width: f32) -> Shape {
        Shape::Arrow {
            from,
            to,
            color,
            width,
        }
    }

    /// Moves the dragged end of the shape.
    pub fn drag_to(&mut self, p: Pt) {
        match self {
            Shape::Arrow { to, .. } => *to = p,
        }
    }

    /// Long enough to keep: a click without a drag leaves nothing.
    pub fn is_visible(&self) -> bool {
        match *self {
            Shape::Arrow {
                from, to, width, ..
            } => (to.0 - from.0).hypot(to.1 - from.1) >= width * 3.0,
        }
    }

    /// The pixels the shape may touch, antialiasing included.
    pub fn bounds(&self) -> Rect {
        match *self {
            Shape::Arrow {
                from, to, width, ..
            } => {
                let (x0, y0) = (from.0.min(to.0), from.1.min(to.1));
                let (x1, y1) = (from.0.max(to.0), from.1.max(to.1));
                // the head spreads sideways of the end point, its outline a bit further
                let pad = width * (HEAD_HALF + 0.5) + 2.0;
                let (x0, y0) = ((x0 - pad).floor() as i32, (y0 - pad).floor() as i32);
                let (x1, y1) = ((x1 + pad).ceil() as i32, (y1 + pad).ceil() as i32);
                Rect::from_points(x0, y0, x1, y1)
            }
        }
    }

    /// Draws the shape shifted by `(dx, dy)`.
    pub fn paint(&self, g: &Canvas, dx: f32, dy: f32) {
        match *self {
            Shape::Arrow {
                from,
                to,
                color,
                width,
            } => {
                let Some(a) = arrow_geom(from, to, width) else {
                    return;
                };
                let at = |p: Pt| (p.0 + dx, p.1 + dy);
                let (s0, s1) = (at(a.shaft.0), at(a.shaft.1));
                g.line(s0.0, s0.1, s1.0, s1.1, color, width);
                g.fill_polygon(&a.head.map(at), color, a.round);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn inside(r: Rect, p: Pt) -> bool {
        p.0 >= r.x as f32
            && p.1 >= r.y as f32
            && p.0 <= (r.x + r.w) as f32
            && p.1 <= (r.y + r.h) as f32
    }

    #[test]
    fn arrow_head_points_at_the_end_and_fits_the_bounds() {
        for (from, to) in [
            ((10.0, 10.0), (200.0, 120.0)),
            ((300.0, 40.0), (20.0, 40.0)),
            ((50.0, 300.0), (50.0, 10.0)),
            ((0.0, 0.0), (7.0, 5.0)),
        ] {
            let width = 4.5;
            let a = arrow_geom(from, to, width).unwrap();
            let tip = a.head[0];
            assert!(
                (tip.0 - to.0).hypot(tip.1 - to.1) <= width,
                "tip near the cursor"
            );
            let r = Shape::arrow(from, to, 0, width).bounds();
            for p in a.head.into_iter().chain([a.shaft.0, a.shaft.1]) {
                // the outline and the caps reach half a stroke further
                let pad = width / 2.0;
                for q in [(p.0 - pad, p.1 - pad), (p.0 + pad, p.1 + pad)] {
                    assert!(inside(r, q), "{q:?} in {r:?}");
                }
            }
        }
    }

    #[test]
    fn short_arrow_keeps_its_head_inside_the_line() {
        let (from, to) = ((0.0, 0.0), (10.0, 0.0));
        let a = arrow_geom(from, to, 3.0).unwrap();
        let base_x = (a.head[1].0 + a.head[2].0) / 2.0;
        assert!(base_x > from.0, "the head does not overshoot the start");
        assert!(a.shaft.1.0 <= a.head[0].0);
    }

    #[test]
    fn a_click_leaves_no_arrow() {
        assert!(!Shape::arrow((5.0, 5.0), (6.0, 6.0), 0, 3.0).is_visible());
        assert!(Shape::arrow((5.0, 5.0), (25.0, 5.0), 0, 3.0).is_visible());
        assert!(arrow_geom((1.0, 1.0), (1.0, 1.0), 3.0).is_none());
    }

    #[test]
    fn tools_map_to_panel_buttons() {
        assert_eq!(Tool::from_button(Tool::Arrow.button()), Some(Tool::Arrow));
        assert_eq!(Tool::from_button(4), None);
    }
}
