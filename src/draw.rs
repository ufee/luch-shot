//! Drawing over the selection: tools and the shapes they leave, in overlay pixels.

use crate::capture::Rect;
use crate::config::Tools;
use crate::ui::{self, Canvas};

/// A stroke width from the config (`tools.*_width`), in logical pixels: a broken
/// value stays drawable.
pub fn stroke_width(config: u8) -> f32 {
    f32::from(config.clamp(1, 16))
}

/// A text size from the config (`tools.text_size`), in logical pixels.
pub fn text_size(config: u8) -> f32 {
    f32::from(config.clamp(8, 96))
}

/// The variants of each tool's options popover, in their order there.
const ARROW_VARIANTS: [Variant; 4] = [
    Variant::Arrow {
        head: true,
        width: 3,
    },
    Variant::Arrow {
        head: true,
        width: 4,
    },
    Variant::Arrow {
        head: false,
        width: 3,
    },
    Variant::Arrow {
        head: false,
        width: 4,
    },
];
const PEN_VARIANTS: [Variant; 3] = [Variant::Pen(2), Variant::Pen(4), Variant::Pen(8)];
const RECT_VARIANTS: [Variant; 3] = [
    Variant::Rect(Outline::Rect),
    Variant::Rect(Outline::Round),
    Variant::Rect(Outline::Ellipse),
];
const TEXT_VARIANTS: [Variant; 3] = [Variant::Text(16), Variant::Text(24), Variant::Text(36)];
const STEP_VARIANTS: [Variant; 2] = [
    Variant::Step { square: false },
    Variant::Step { square: true },
];
const MOSAIC_VARIANTS: [Variant; 2] = [
    Variant::Mosaic { blur: false },
    Variant::Mosaic { blur: true },
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    Arrow,
    Pen,
    Rect,
    /// Numbered badges, 1, 2, 3... in the order of the clicks.
    Steps,
    /// Hides an area under coarse blocks of its average colors, or under a blur.
    Mosaic,
    Text,
}

impl Tool {
    /// Every tool, in the order of its panel button: text sits next to the color.
    pub const ALL: [Tool; 6] = [
        Tool::Arrow,
        Tool::Pen,
        Tool::Rect,
        Tool::Steps,
        Tool::Mosaic,
        Tool::Text,
    ];

    /// The panel button of the tool.
    pub fn button(self) -> usize {
        match self {
            Tool::Arrow => 0,
            Tool::Pen => 1,
            Tool::Rect => 2,
            Tool::Steps => 3,
            Tool::Mosaic => 4,
            Tool::Text => 5,
        }
    }

    /// The tool's name in its panel tooltip.
    pub fn label(self) -> &'static str {
        match self {
            Tool::Arrow => "Стрелка",
            Tool::Pen => "Карандаш",
            Tool::Rect => "Рамка",
            Tool::Steps => "Нумерация",
            Tool::Mosaic => "Пикселизация",
            Tool::Text => "Текст",
        }
    }

    /// The `tools.tool` value of the tool.
    pub fn config_name(self) -> &'static str {
        match self {
            Tool::Arrow => "arrow",
            Tool::Pen => "pen",
            Tool::Rect => "rect",
            Tool::Text => "text",
            Tool::Steps => "steps",
            Tool::Mosaic => "mosaic",
        }
    }

    /// The tool a `tools.tool` value names; empty or unknown: none.
    pub fn from_config(value: &str) -> Option<Tool> {
        let value = value.trim();
        Tool::ALL
            .into_iter()
            .find(|t| t.config_name().eq_ignore_ascii_case(value))
    }

    pub fn from_button(index: usize) -> Option<Tool> {
        Tool::ALL.into_iter().find(|t| t.button() == index)
    }

    /// The variants offered by the tool's options popover, in their order there; a tool
    /// without variants has no popover.
    pub fn variants(self) -> &'static [Variant] {
        match self {
            Tool::Arrow => &ARROW_VARIANTS,
            Tool::Pen => &PEN_VARIANTS,
            Tool::Rect => &RECT_VARIANTS,
            Tool::Text => &TEXT_VARIANTS,
            Tool::Steps => &STEP_VARIANTS,
            Tool::Mosaic => &MOSAIC_VARIANTS,
        }
    }

    /// The index of the variant the config holds; a size set by hand goes to the
    /// nearest one.
    pub fn variant_index(self, tools: &Tools) -> usize {
        let off = |step: u8, value: u8| u32::from(step.abs_diff(value));
        let distance = |v: &Variant| match *v {
            Variant::Arrow { head, width } => {
                u32::from(head != tools.arrow_head) * 1000 + off(width, tools.arrow_width)
            }
            Variant::Pen(width) => off(width, tools.pencil_width),
            Variant::Rect(kind) => u32::from(kind != Outline::from_config(&tools.shape)),
            Variant::Text(size) => off(size, tools.text_size),
            Variant::Step { square } => u32::from(square != square_steps(tools)),
            Variant::Mosaic { blur } => u32::from(blur != blur_mosaic(tools)),
        };
        let variants = self.variants();
        (0..variants.len())
            .min_by_key(|&i| distance(&variants[i]))
            .unwrap_or(0)
    }
}

/// A look of a tool, picked in its options popover; sizes in logical pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Variant {
    /// An arrow, or a plain line without the head.
    Arrow { head: bool, width: u8 },
    /// The pen's width.
    Pen(u8),
    /// The rectangle tool's outline.
    Rect(Outline),
    /// The text size.
    Text(u8),
    /// The steps' badge: a circle or a square.
    Step { square: bool },
    /// The mosaic's look: blocks or a blur.
    Mosaic { blur: bool },
}

impl Variant {
    /// Stores the variant in the config.
    pub fn apply(self, tools: &mut Tools) {
        match self {
            Variant::Arrow { head, width } => {
                tools.arrow_head = head;
                tools.arrow_width = width;
            }
            Variant::Pen(width) => tools.pencil_width = width,
            Variant::Rect(kind) => tools.shape = kind.config_name().into(),
            Variant::Text(size) => tools.text_size = size,
            Variant::Step { square } => {
                tools.step_shape = if square { "square" } else { "circle" }.into();
            }
            Variant::Mosaic { blur } => {
                tools.mosaic = if blur { "blur" } else { "pixel" }.into();
            }
        }
    }

    /// The variant's name in its tooltip.
    pub fn label(self) -> &'static str {
        match self {
            Variant::Arrow { head: true, width } if width <= 3 => "Стрелка",
            Variant::Arrow { head: true, .. } => "Толстая стрелка",
            Variant::Arrow { width, .. } if width <= 3 => "Линия",
            Variant::Arrow { .. } => "Толстая линия",
            Variant::Pen(0..=2) => "Тонкий",
            Variant::Pen(3..=5) => "Средний",
            Variant::Pen(_) => "Толстый",
            Variant::Rect(Outline::Rect) => "Прямоугольник",
            Variant::Rect(Outline::Round) => "Скруглённый",
            Variant::Rect(Outline::Ellipse) => "Эллипс",
            Variant::Text(0..=16) => "Мелкий",
            Variant::Text(17..=24) => "Средний",
            Variant::Text(_) => "Крупный",
            Variant::Step { square: false } => "В кружках",
            Variant::Step { square: true } => "В квадратах",
            Variant::Mosaic { blur: false } => "Пиксели",
            Variant::Mosaic { blur: true } => "Размытие",
        }
    }
}

/// The steps are drawn in squares (`tools.step_shape`); anything else: circles.
pub fn square_steps(tools: &Tools) -> bool {
    tools.step_shape.trim().eq_ignore_ascii_case("square")
}

/// The mosaic blurs (`tools.mosaic`); anything else: blocks.
pub fn blur_mosaic(tools: &Tools) -> bool {
    tools.mosaic.trim().eq_ignore_ascii_case("blur")
}

/// The outline the rectangle tool draws (`tools.shape`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outline {
    Rect,
    Ellipse,
    Round,
}

impl Outline {
    /// An unknown value falls back to the plain rectangle.
    pub fn from_config(value: &str) -> Outline {
        match value.trim().to_ascii_lowercase().as_str() {
            "ellipse" => Outline::Ellipse,
            "round" | "rounded" => Outline::Round,
            _ => Outline::Rect,
        }
    }

    /// The `tools.shape` value of the outline.
    pub fn config_name(self) -> &'static str {
        match self {
            Outline::Rect => "rect",
            Outline::Ellipse => "ellipse",
            Outline::Round => "round",
        }
    }
}

pub type Pt = (f32, f32);

/// Arrow head length and half its width, in head units (see `head_unit`).
const HEAD_LEN: f32 = 6.0;
const HEAD_HALF: f32 = 3.2;

/// The head unit per pixel of stroke width.
const HEAD_SCALE: f32 = 0.87;

/// The size unit of an arrow head: in step with the stroke width, so the thin arrow
/// gets a smaller head than the thick one and both scale with the DPI.
fn head_unit(width: f32) -> f32 {
    width * HEAD_SCALE
}

/// Corner radius of the rounded rectangle, in stroke widths.
const ROUND_RADIUS: f32 = 4.0;

/// Text lines as measured by the font: the advance of each line and the line height.
#[derive(Clone, Debug, PartialEq)]
pub struct TextLayout {
    pub widths: Vec<f32>,
    pub line_h: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Shape {
    /// A line from `from` to `to`, with a filled head at `to` if `head`.
    Arrow {
        from: Pt,
        to: Pt,
        color: u32,
        width: f32,
        head: bool,
    },
    /// A freehand line through `points`; `lo` and `hi` are their bounding box.
    Pen {
        points: Vec<Pt>,
        lo: Pt,
        hi: Pt,
        color: u32,
        width: f32,
    },
    /// An outline in the box between two corners.
    Frame {
        from: Pt,
        to: Pt,
        kind: Outline,
        color: u32,
        width: f32,
    },
    /// Lines of text with the top left corner at `at`; `size` is the em size.
    Text {
        at: Pt,
        text: String,
        layout: TextLayout,
        color: u32,
        size: f32,
    },
    /// A filled circle (or a rounded square) `diameter` wide centered on `at`, with the
    /// number `n` in it.
    Step {
        at: Pt,
        n: u32,
        color: u32,
        diameter: f32,
        square: bool,
    },
    /// The box between two corners under a mosaic, at least `min` px on each side. The
    /// blocks lie on a screen-wide grid of `block` px; `cells` holds the average colors
    /// of the `cols` × `rows` blocks from block `(col, row)` that the box touches. With
    /// `blur`, the blocks are drawn smoothly blended into each other.
    Mosaic {
        from: Pt,
        to: Pt,
        min: f32,
        blur: bool,
        block: i32,
        col: i32,
        row: i32,
        cols: i32,
        rows: i32,
        cells: Vec<u32>,
    },
}

/// The diameter of a step circle and its number's size, in logical pixels.
pub const STEP_DIAMETER: f32 = 26.0;
const STEP_TEXT: f32 = 0.58;

/// Corner radius of a square step, in diameters.
const STEP_SQUARE_RADIUS: f32 = 0.22;

/// The side of a mosaic block, in logical pixels: coarse enough that text under it
/// cannot be read back.
pub const MOSAIC_BLOCK: f32 = 10.0;

/// The narrowest side of a mosaic, in logical pixels: a drag along a line of text
/// covers the whole line, not a sliver under the cursor.
pub const MOSAIC_MIN: f32 = 24.0;

/// The number on a step circle: white, dark on light colors (white, yellow, gray).
fn step_ink(color: u32) -> u32 {
    let (r, g, b) = ((color >> 16) & 0xFF, (color >> 8) & 0xFF, color & 0xFF);
    if r * 299 + g * 587 + b * 114 > 160_000 {
        0xFF14_1821
    } else {
        0xFFFF_FFFF
    }
}

/// The whole pixels the mosaic box covers: x0, y0, x1, y1. A side shorter than `min`
/// grows to it around its middle.
fn mosaic_box(from: Pt, to: Pt, min: f32) -> (i32, i32, i32, i32) {
    let (mut lo, mut hi) = span(from, to);
    for (a, b) in [(&mut lo.0, &mut hi.0), (&mut lo.1, &mut hi.1)] {
        if *b - *a < min {
            let mid = (*a + *b) / 2.0;
            (*a, *b) = (mid - min / 2.0, mid + min / 2.0);
        }
    }
    (
        lo.0.floor() as i32,
        lo.1.floor() as i32,
        hi.0.ceil() as i32,
        hi.1.ceil() as i32,
    )
}

/// The average color of each `block` px square of a BGRA image `width` px wide over
/// the blocks `col..col + cols`, `row..row + rows`, as opaque ARGB; the parts of a
/// block past the image edge do not count.
fn block_colors(
    pixels: &[u8],
    width: i32,
    height: i32,
    block: i32,
    (col, row, cols, rows): (i32, i32, i32, i32),
) -> Vec<u32> {
    let mut cells = Vec::with_capacity((cols.max(0) * rows.max(0)) as usize);
    for r in row..row + rows {
        let (y0, y1) = ((r * block).max(0), ((r + 1) * block).min(height));
        for c in col..col + cols {
            let (x0, x1) = ((c * block).max(0), ((c + 1) * block).min(width));
            let mut sum = [0u64; 3];
            let mut n = 0u64;
            for y in y0..y1 {
                let start = (y * width + x0) as usize * 4;
                let end = (y * width + x1) as usize * 4;
                let Some(line) = pixels.get(start..end) else {
                    continue;
                };
                for px in line.as_chunks::<4>().0 {
                    sum[0] += u64::from(px[0]);
                    sum[1] += u64::from(px[1]);
                    sum[2] += u64::from(px[2]);
                    n += 1;
                }
            }
            let avg = |s: u64| s.checked_div(n).unwrap_or(0) as u32;
            cells.push(0xFF00_0000 | avg(sum[2]) << 16 | avg(sum[1]) << 8 | avg(sum[0]));
        }
    }
    cells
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
    let unit = head_unit(width);
    let k = (len * 0.6 / (unit * HEAD_LEN)).min(1.0);
    let (head_len, half) = (unit * HEAD_LEN * k, unit * HEAD_HALF * k);
    let round = unit * 0.5 * k;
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

/// The whole pixels around the box `lo..hi` grown by `pad`.
fn box_bounds(lo: Pt, hi: Pt, pad: f32) -> Rect {
    let (x0, y0) = ((lo.0 - pad).floor() as i32, (lo.1 - pad).floor() as i32);
    let (x1, y1) = ((hi.0 + pad).ceil() as i32, (hi.1 + pad).ceil() as i32);
    Rect::from_points(x0, y0, x1, y1)
}

fn span(a: Pt, b: Pt) -> (Pt, Pt) {
    ((a.0.min(b.0), a.1.min(b.1)), (a.0.max(b.0), a.1.max(b.1)))
}

/// The box between two corners: x, y, width, height.
fn frame_box(from: Pt, to: Pt) -> (f32, f32, f32, f32) {
    let (lo, hi) = span(from, to);
    (lo.0, lo.1, hi.0 - lo.0, hi.1 - lo.1)
}

impl Shape {
    pub fn arrow(from: Pt, to: Pt, color: u32, width: f32, head: bool) -> Shape {
        Shape::Arrow {
            from,
            to,
            color,
            width,
            head,
        }
    }

    pub fn pen(at: Pt, color: u32, width: f32) -> Shape {
        Shape::Pen {
            points: vec![at],
            lo: at,
            hi: at,
            color,
            width,
        }
    }

    pub fn frame(from: Pt, to: Pt, kind: Outline, color: u32, width: f32) -> Shape {
        Shape::Frame {
            from,
            to,
            kind,
            color,
            width,
        }
    }

    /// An empty text at `at`, measured by the font.
    pub fn text(at: Pt, color: u32, size: f32) -> Shape {
        let mut shape = Shape::Text {
            at,
            text: String::new(),
            layout: TextLayout {
                widths: vec![0.0],
                line_h: size * 1.33,
            },
            color,
            size,
        };
        shape.set_text(String::new());
        shape
    }

    /// Step number `n`, a circle (or a square) `diameter` wide centered on `at`.
    pub fn step(at: Pt, n: u32, color: u32, diameter: f32, square: bool) -> Shape {
        Shape::Step {
            at,
            n,
            color,
            diameter,
            square,
        }
    }

    /// An empty mosaic at `at` with blocks of `block` px, at least `min` px on a side;
    /// `sample` fills it.
    pub fn mosaic(at: Pt, block: i32, min: f32, blur: bool) -> Shape {
        Shape::Mosaic {
            from: at,
            to: at,
            min,
            blur,
            block: block.max(1),
            col: 0,
            row: 0,
            cols: 0,
            rows: 0,
            cells: Vec::new(),
        }
    }

    /// Averages the blocks a mosaic covers from the BGRA image `width` × `height` it
    /// lies on; blocks it already holds are kept. False: nothing changed.
    pub fn sample(&mut self, pixels: &[u8], width: i32, height: i32) -> bool {
        let Shape::Mosaic {
            from,
            to,
            min,
            block,
            col,
            row,
            cols,
            rows,
            cells,
            ..
        } = self
        else {
            return false;
        };
        let b = *block;
        let (x0, y0, x1, y1) = mosaic_box(*from, *to, *min);
        let (x0, y0) = (x0.clamp(0, width), y0.clamp(0, height));
        let (x1, y1) = (x1.clamp(x0, width), y1.clamp(y0, height));
        let grid = if x1 > x0 && y1 > y0 {
            let (c0, r0) = (x0.div_euclid(b), y0.div_euclid(b));
            let (c1, r1) = ((x1 - 1).div_euclid(b) + 1, (y1 - 1).div_euclid(b) + 1);
            (c0, r0, c1 - c0, r1 - r0)
        } else {
            (0, 0, 0, 0)
        };
        if grid == (*col, *row, *cols, *rows) {
            return false;
        }
        let (c0, r0, nc, nr) = grid;
        let mut next = Vec::with_capacity((nc * nr) as usize);
        for r in r0..r0 + nr {
            for c in c0..c0 + nc {
                let kept = (c - *col, r - *row);
                if (0..*cols).contains(&kept.0) && (0..*rows).contains(&kept.1) {
                    next.push(cells[(kept.1 * *cols + kept.0) as usize]);
                } else {
                    next.extend(block_colors(pixels, width, height, b, (c, r, 1, 1)));
                }
            }
        }
        (*col, *row, *cols, *rows) = grid;
        *cells = next;
        true
    }

    /// Replaces the text of a text shape and measures it again.
    pub fn set_text(&mut self, value: String) {
        if let Shape::Text {
            text, layout, size, ..
        } = self
        {
            if let Some(measured) = ui::measure_lines(&value, *size) {
                *layout = measured;
            } else {
                // no GDI+: a rough guess keeps the bounds sane
                *layout = TextLayout {
                    widths: value
                        .split('\n')
                        .map(|l| l.chars().count() as f32 * *size * 0.55)
                        .collect(),
                    line_h: *size * 1.33,
                };
            }
            *text = value;
        }
    }

    /// Changes the size of a text shape, keeping the middle of its first line in place.
    pub fn set_text_size(&mut self, value: f32) {
        let (old_h, text) = match self {
            Shape::Text {
                size, layout, text, ..
            } => {
                *size = value;
                (layout.line_h, std::mem::take(text))
            }
            _ => return,
        };
        self.set_text(text);
        if let Shape::Text { at, layout, .. } = self {
            at.1 = (at.1 + (old_h - layout.line_h) / 2.0).round();
        }
    }

    /// The text of a text shape.
    pub fn text_value(&self) -> Option<&str> {
        match self {
            Shape::Text { text, .. } => Some(text),
            _ => None,
        }
    }

    /// The top left corner of a text shape.
    pub fn text_at(&self) -> Option<Pt> {
        match self {
            Shape::Text { at, .. } => Some(*at),
            _ => None,
        }
    }

    /// Moves a text shape to the top left corner `p`, on whole pixels so the glyphs
    /// stay crisp.
    pub fn set_text_at(&mut self, p: Pt) {
        if let Shape::Text { at, .. } = self {
            *at = (p.0.round(), p.1.round());
        }
    }

    pub fn set_color(&mut self, value: u32) {
        match self {
            Shape::Arrow { color, .. }
            | Shape::Pen { color, .. }
            | Shape::Frame { color, .. }
            | Shape::Text { color, .. }
            | Shape::Step { color, .. } => *color = value,
            // the mosaic takes its colors from the screen
            Shape::Mosaic { .. } => {}
        }
    }

    /// Moves the dragged end of the shape; `dirty` gets the areas to repaint.
    pub fn drag_to(&mut self, p: Pt, dirty: &mut Vec<Rect>) {
        if let Shape::Pen {
            points,
            lo,
            hi,
            width,
            ..
        } = self
        {
            let last = *points.last().unwrap_or(&p);
            // the mouse reports every pixel: skip the ones that add nothing
            if (p.0 - last.0).hypot(p.1 - last.1) < 1.0 {
                return;
            }
            points.push(p);
            (*lo, *hi) = (
                (lo.0.min(p.0), lo.1.min(p.1)),
                (hi.0.max(p.0), hi.1.max(p.1)),
            );
            // only the new segment changes; its round join reaches back half a width
            let (a, b) = span(last, p);
            dirty.push(box_bounds(a, b, *width + 2.0));
            return;
        }
        dirty.push(self.bounds());
        match self {
            Shape::Arrow { to, .. } | Shape::Frame { to, .. } | Shape::Mosaic { to, .. } => *to = p,
            Shape::Pen { .. } | Shape::Text { .. } | Shape::Step { .. } => {}
        }
        dirty.push(self.bounds());
    }

    /// Big enough to keep: a click without a drag leaves nothing.
    pub fn is_visible(&self) -> bool {
        match self {
            Shape::Arrow {
                from, to, width, ..
            } => (to.0 - from.0).hypot(to.1 - from.1) >= width * 3.0,
            Shape::Pen { lo, hi, width, .. } => (hi.0 - lo.0).max(hi.1 - lo.1) >= *width,
            Shape::Frame {
                from, to, width, ..
            } => {
                let (_, _, w, h) = frame_box(*from, *to);
                w >= width * 2.0 && h >= width * 2.0
            }
            Shape::Text { text, .. } => !text.trim().is_empty(),
            Shape::Step { .. } => true,
            // a drag along a line is enough: the box grows to its minimum around it
            Shape::Mosaic { from, to, .. } => {
                let (_, _, w, h) = frame_box(*from, *to);
                w.max(h) >= 3.0
            }
        }
    }

    /// The pixels the shape may touch, antialiasing included.
    pub fn bounds(&self) -> Rect {
        match self {
            Shape::Arrow {
                from, to, width, ..
            } => {
                let (lo, hi) = span(*from, *to);
                // the head spreads sideways of the end point, its outline a bit further
                let unit = head_unit(*width);
                box_bounds(lo, hi, unit * (HEAD_HALF + 0.5) + width / 2.0 + 2.0)
            }
            Shape::Pen { lo, hi, width, .. } => box_bounds(*lo, *hi, width / 2.0 + 2.0),
            Shape::Frame {
                from, to, width, ..
            } => {
                let (lo, hi) = span(*from, *to);
                // a mitred corner sticks out by width / 2 * sqrt(2)
                box_bounds(lo, hi, width * 0.75 + 2.0)
            }
            Shape::Text {
                at, layout, size, ..
            } => {
                let (w, h) = text_extent(layout);
                // glyphs overhang their advance a little; the caret sits past the end
                let pad = size * 0.25 + 2.0;
                box_bounds(*at, (at.0 + w + caret_width(*size) + 1.0, at.1 + h), pad)
            }
            Shape::Step { at, diameter, .. } => box_bounds(*at, *at, diameter / 2.0 + 2.0),
            Shape::Mosaic { from, to, min, .. } => {
                let (x0, y0, x1, y1) = mosaic_box(*from, *to, *min);
                Rect::from_points(x0 - 1, y0 - 1, x1 + 1, y1 + 1)
            }
        }
    }

    /// The caret after the last character of a text shape: top left, width, height.
    pub fn caret(&self) -> Option<(f32, f32, f32, f32)> {
        match self {
            Shape::Text {
                at, layout, size, ..
            } => {
                let row = layout.widths.len().saturating_sub(1);
                let x = at.0 + layout.widths.last().copied().unwrap_or(0.0) + 1.0;
                let y = at.1 + row as f32 * layout.line_h;
                Some((x, y, caret_width(*size), layout.line_h))
            }
            _ => None,
        }
    }

    /// Draws the shape shifted by `(dx, dy)`.
    pub fn paint(&self, g: &Canvas, dx: f32, dy: f32) {
        let at = |p: Pt| (p.0 + dx, p.1 + dy);
        match self {
            Shape::Arrow {
                from,
                to,
                color,
                width,
                head,
            } => {
                if !head {
                    let (s0, s1) = (at(*from), at(*to));
                    g.line(s0.0, s0.1, s1.0, s1.1, *color, *width);
                    return;
                }
                let Some(a) = arrow_geom(*from, *to, *width) else {
                    return;
                };
                let (s0, s1) = (at(a.shaft.0), at(a.shaft.1));
                g.line(s0.0, s0.1, s1.0, s1.1, *color, *width);
                g.fill_polygon(&a.head.map(at), *color, a.round);
            }
            Shape::Pen {
                points,
                color,
                width,
                ..
            } => {
                let pts: Vec<Pt> = points.iter().map(|&p| at(p)).collect();
                g.polyline(&pts, *color, *width);
            }
            Shape::Frame {
                from,
                to,
                kind,
                color,
                width,
            } => {
                let (x, y, w, h) = frame_box(at(*from), at(*to));
                match kind {
                    Outline::Rect => g.stroke_rect(x, y, w, h, *color, *width),
                    Outline::Ellipse => g.stroke_ellipse(x, y, w, h, *color, *width),
                    Outline::Round => {
                        g.stroke_round(x, y, w, h, width * ROUND_RADIUS, *color, *width)
                    }
                }
            }
            Shape::Text {
                at: origin,
                text,
                layout,
                color,
                size,
            } => {
                let (x, y) = at(*origin);
                g.fill_text(text, x, y, *size, layout.line_h, *color);
            }
            Shape::Step {
                at: center,
                n,
                color,
                diameter,
                square,
            } => {
                let (cx, cy) = at(*center);
                let (r, d) = (diameter / 2.0, *diameter);
                if *square {
                    g.fill_round(cx - r, cy - r, d, d, d * STEP_SQUARE_RADIUS, *color);
                } else {
                    g.fill_ellipse(cx - r, cy - r, d, d, *color);
                }
                let label = n.to_string();
                // two and more digits get smaller to stay inside the circle
                let size = diameter * STEP_TEXT * if label.len() > 1 { 0.8 } else { 1.0 };
                g.fill_centered(&label, cx, cy, size, step_ink(*color));
            }
            Shape::Mosaic {
                from,
                to,
                min,
                blur,
                block,
                col,
                row,
                cols,
                rows,
                cells,
            } => {
                let (x0, y0, x1, y1) = mosaic_box(*from, *to, *min);
                let b = *block as f32;
                g.draw_cells(
                    cells,
                    (*cols, *rows),
                    (*col as f32 * b + dx, *row as f32 * b + dy),
                    b,
                    (
                        x0 as f32 + dx,
                        y0 as f32 + dy,
                        (x1 - x0) as f32,
                        (y1 - y0) as f32,
                    ),
                    *blur,
                );
            }
        }
    }
}

fn text_extent(layout: &TextLayout) -> (f32, f32) {
    let w = layout.widths.iter().copied().fold(0.0, f32::max);
    (w, layout.widths.len().max(1) as f32 * layout.line_h)
}

fn caret_width(size: f32) -> f32 {
    (size / 14.0).max(1.0).round()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A busy drawing: a long freehand stroke, arrows, frames and captions.
    fn scene() -> Vec<Shape> {
        let mut seed = 0x9E37_79B9u32;
        let mut rnd = move || {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            (seed % 1000) as f32 / 1000.0
        };
        let mut shapes = Vec::new();
        let mut pen = Shape::pen((1200.0, 800.0), 0xFFE1_1D1D, 4.0);
        let (mut x, mut y, mut dx, mut dy) = (1200.0f32, 800.0f32, 3.0f32, 0.0f32);
        let mut marks = Vec::new();
        for _ in 0..3000 {
            dx = (dx + rnd() - 0.5).clamp(-4.0, 4.0);
            dy = (dy + rnd() - 0.5).clamp(-4.0, 4.0);
            x = (x + dx).clamp(100.0, 2400.0);
            y = (y + dy).clamp(100.0, 1500.0);
            pen.drag_to((x, y), &mut marks);
        }
        shapes.push(pen);
        for i in 0..20 {
            let (x, y) = (100.0 + rnd() * 2200.0, 100.0 + rnd() * 1300.0);
            shapes.push(Shape::arrow(
                (x, y),
                (x + 150.0, y + 80.0),
                0xFF22_C55E,
                3.0,
                i % 2 == 0,
            ));
            shapes.push(Shape::frame(
                (x, y),
                (x + 200.0, y + 120.0),
                [Outline::Rect, Outline::Round, Outline::Ellipse][i % 3],
                0xFF2F_86FF,
                3.0,
            ));
            let mut text = Shape::text((x, y + 140.0), 0xFF14_1821, 24.0);
            text.set_text("Caption with a few words".into());
            shapes.push(text);
        }
        shapes
    }

    /// Time of one overlay frame spent on shapes, the pen growing by a segment.
    /// `cargo test --release shapes_bench -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn shapes_bench() {
        use windows::Win32::Graphics::Gdi::{CreateRectRgn, DeleteObject};
        let _gdi = ui::GdiPlus::init().unwrap();
        let dib = crate::winutil::Dib::new(2520, 1680).unwrap();
        let g = Canvas::from_hdc(dib.hdc).unwrap();
        let shapes = scene();
        let rgn = unsafe { CreateRectRgn(1190, 790, 1210, 810) };
        g.clip(rgn);
        type Kind = (&'static str, fn(&Shape) -> bool);
        let kinds: [Kind; 5] = [
            ("all", |_| true),
            ("pen", |s| matches!(s, Shape::Pen { .. })),
            ("arrow", |s| matches!(s, Shape::Arrow { .. })),
            ("frame", |s| matches!(s, Shape::Frame { .. })),
            ("text", |s| matches!(s, Shape::Text { .. })),
        ];
        let area = Rect {
            x: 1190,
            y: 790,
            w: 20,
            h: 20,
        };
        let near = |s: &Shape| crate::app::intersect_rect(s.bounds(), area).is_some();
        let culled: Vec<&Shape> = shapes.iter().filter(|s| near(s)).collect();
        let sets = kinds
            .into_iter()
            .map(|(name, keep)| (name, shapes.iter().filter(|s| keep(s)).collect()))
            .chain([("culled", culled)]);
        for (name, picked) in sets {
            let picked: Vec<&Shape> = picked;
            let mut ms = Vec::new();
            for _ in 0..60 {
                let t = std::time::Instant::now();
                for s in &picked {
                    s.paint(&g, 0.0, 0.0);
                }
                let _ = unsafe { windows::Win32::Graphics::Gdi::GdiFlush() };
                ms.push(t.elapsed().as_secs_f32() * 1000.0);
            }
            ms.sort_by(f32::total_cmp);
            let avg = ms.iter().sum::<f32>() / ms.len() as f32;
            println!(
                "shapes {name} {}: avg {avg:.2} ms, p95 {:.2} ms",
                picked.len(),
                ms[ms.len() * 95 / 100]
            );
        }
        unsafe {
            let _ = DeleteObject(rgn.into());
        }
    }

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
            let r = Shape::arrow(from, to, 0, width, true).bounds();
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
        for head in [true, false] {
            assert!(!Shape::arrow((5.0, 5.0), (6.0, 6.0), 0, 3.0, head).is_visible());
            assert!(Shape::arrow((5.0, 5.0), (25.0, 5.0), 0, 3.0, head).is_visible());
        }
        assert!(arrow_geom((1.0, 1.0), (1.0, 1.0), 3.0).is_none());
    }

    #[test]
    fn variants_round_trip_through_the_config() {
        for tool in Tool::ALL {
            let mut tools = Tools::default();
            // the medium text size is the default, every other tool starts first
            let default = if tool == Tool::Text { 1 } else { 0 };
            assert_eq!(tool.variant_index(&tools), default, "{tool:?}: the default");
            for (i, v) in tool.variants().iter().enumerate() {
                assert!(!v.label().is_empty());
                v.apply(&mut tools);
                assert_eq!(tool.variant_index(&tools), i, "{tool:?}: {v:?}");
            }
        }
        // a size set by hand picks the nearest step, the arrow keeps its head
        let mut tools = Tools {
            arrow_head: false,
            arrow_width: 9,
            pencil_width: 5,
            shape: "rounded".into(),
            text_size: 30,
            ..Tools::default()
        };
        assert_eq!(Tool::Arrow.variant_index(&tools), 3);
        assert_eq!(Tool::Pen.variant_index(&tools), 1);
        assert_eq!(Tool::Rect.variant_index(&tools), 1);
        assert_eq!(Tool::Text.variant_index(&tools), 1);
        tools.arrow_width = 1;
        assert_eq!(Tool::Arrow.variant_index(&tools), 2);
        Variant::Rect(Outline::Ellipse).apply(&mut tools);
        assert_eq!(Outline::from_config(&tools.shape), Outline::Ellipse);
        // an unknown look falls back to the first variant
        tools.step_shape = "hexagon".into();
        tools.mosaic = " Blur ".into();
        assert_eq!(Tool::Steps.variant_index(&tools), 0);
        assert_eq!(Tool::Mosaic.variant_index(&tools), 1);
    }

    #[test]
    fn thin_arrow_gets_a_smaller_head() {
        let len = |w: f32| {
            let a = arrow_geom((0.0, 0.0), (300.0, 0.0), w).unwrap();
            a.head[0].0 - (a.head[1].0 + a.head[2].0) / 2.0
        };
        assert!(len(3.0) < len(4.0) * 0.8);
        // the head scales with the DPI
        assert!((len(6.0) - len(3.0) * 2.0).abs() < 0.01);
    }

    #[test]
    fn text_moves_on_whole_pixels() {
        let mut shape = Shape::text((10.0, 20.0), 0, 16.0);
        shape.set_text("ab".into());
        shape.set_text_at((40.4, 7.6));
        assert_eq!(shape.text_at(), Some((40.0, 8.0)));
        assert_eq!(shape.text_value(), Some("ab"));
        assert!(inside(shape.bounds(), (40.0, 8.0)));
        let mut arrow = Shape::arrow((0.0, 0.0), (9.0, 9.0), 0, 3.0, true);
        arrow.set_text_at((5.0, 5.0));
        assert_eq!(arrow.text_at(), None);
    }

    #[test]
    fn text_size_change_keeps_the_text_and_its_first_line() {
        let mut shape = Shape::text((10.0, 100.0), 0, 16.0);
        shape.set_text("ab\ncd".into());
        let mid = |s: &Shape| match s {
            Shape::Text { at, layout, .. } => at.1 + layout.line_h / 2.0,
            _ => unreachable!(),
        };
        let before = mid(&shape);
        shape.set_text_size(36.0);
        assert_eq!(shape.text_value(), Some("ab\ncd"));
        assert!((mid(&shape) - before).abs() <= 1.0);
        assert!(matches!(shape, Shape::Text { size, .. } if size == 36.0));
    }

    #[test]
    fn remembered_tool_round_trips_through_the_config() {
        for tool in Tool::ALL {
            assert_eq!(Tool::from_config(tool.config_name()), Some(tool));
        }
        assert_eq!(Tool::from_config(" Pen "), Some(Tool::Pen));
        assert_eq!(Tool::from_config("Mosaic"), Some(Tool::Mosaic));
        assert_eq!(Tool::from_config(""), None);
        assert_eq!(Tool::from_config("brush"), None);
    }

    #[test]
    fn tools_map_to_panel_buttons() {
        for (i, tool) in Tool::ALL.into_iter().enumerate() {
            assert_eq!(tool.button(), i);
            assert_eq!(Tool::from_button(i), Some(tool));
        }
        // the buttons after the tools are actions
        assert_eq!(Tool::ALL.len(), ui::BTN_COLOR);
        assert_eq!(Tool::from_button(ui::BTN_COLOR), None);
        // text sits right before the color
        assert_eq!(Tool::Text.button() + 1, ui::BTN_COLOR);
        for tool in Tool::ALL {
            assert!(!tool.variants().is_empty(), "{tool:?} has options");
            assert!(!tool.label().is_empty());
        }
    }

    /// A BGRA image `w` × `h` whose pixel is `f(x, y)` as 0xRRGGBB.
    fn image(w: i32, h: i32, f: impl Fn(i32, i32) -> u32) -> Vec<u8> {
        let mut px = Vec::with_capacity((w * h * 4) as usize);
        for y in 0..h {
            for x in 0..w {
                let c = f(x, y);
                px.extend([c as u8, (c >> 8) as u8, (c >> 16) as u8, 0xFF]);
            }
        }
        px
    }

    fn mosaic_grid(s: &Shape) -> (i32, i32, i32, i32, &[u32]) {
        match s {
            Shape::Mosaic {
                col,
                row,
                cols,
                rows,
                cells,
                ..
            } => (*col, *row, *cols, *rows, cells),
            _ => unreachable!(),
        }
    }

    #[test]
    fn mosaic_averages_whole_blocks_on_a_fixed_grid() {
        // left half black, right half white, cut through the middle of a block
        let (w, h) = (40, 30);
        let px = image(w, h, |x, _| if x < 15 { 0 } else { 0xFF_FFFF });
        let mut m = Shape::mosaic((12.0, 3.0), 10, 0.0, false);
        assert!(!m.is_visible(), "a click hides nothing");
        let mut dirty = Vec::new();
        m.drag_to((27.5, 14.0), &mut dirty);
        assert!(m.is_visible());
        assert!(m.sample(&px, w, h));
        assert!(!m.sample(&px, w, h), "same blocks: nothing to redo");
        let (col, row, cols, rows, cells) = mosaic_grid(&m);
        assert_eq!((col, row, cols, rows), (1, 0, 2, 2));
        // the block over the edge is the average of the whole block, not of the box
        assert_eq!(cells[0], 0xFF7F_7F7F);
        assert_eq!(cells[1], 0xFFFF_FFFF);
        assert!(inside(m.bounds(), (11.0, 2.0)) && inside(m.bounds(), (28.0, 15.0)));
    }

    #[test]
    fn mosaic_keeps_sampled_blocks_and_stays_on_the_image() {
        let (w, h) = (25, 25);
        let px = image(w, h, |x, y| (x * 10 + y) as u32);
        let mut m = Shape::mosaic((22.0, 22.0), 10, 0.0, false);
        let mut dirty = Vec::new();
        m.drag_to((15.0, 15.0), &mut dirty);
        m.sample(&px, w, h);
        let (col, row, cols, rows, _) = mosaic_grid(&m);
        assert_eq!((col, row, cols, rows), (1, 1, 2, 2));
        let before = mosaic_grid(&m).4.to_vec();
        // dragging past the edge adds no blocks off the image
        m.drag_to((-40.0, -40.0), &mut dirty);
        assert!(m.sample(&px, w, h));
        let (col, row, cols, rows, cells) = mosaic_grid(&m);
        assert_eq!((col, row, cols, rows), (0, 0, 3, 3));
        assert_eq!(cells[4], before[0], "block (1, 1) is kept");
        // the last block is cut by the image edge: 5 × 5 pixels count
        let corner = image(5, 5, |x, y| ((x + 20) * 10 + y + 20) as u32);
        assert_eq!(
            cells[8],
            block_colors(&corner, 5, 5, 5, (0, 0, 1, 1))[0],
            "the edge block averages only what lies on the image"
        );
        // off the image there is nothing to sample
        let mut off = Shape::mosaic((-30.0, -30.0), 10, 0.0, false);
        off.drag_to((-5.0, -5.0), &mut dirty);
        off.sample(&px, w, h);
        assert_eq!(mosaic_grid(&off).2, 0);
    }

    #[test]
    fn mosaic_dragged_along_a_line_covers_its_height() {
        let (w, h) = (200, 100);
        let px = image(w, h, |x, y| (x + y) as u32);
        let mut m = Shape::mosaic((20.0, 50.0), 10, 24.0, false);
        let mut dirty = Vec::new();
        m.drag_to((150.0, 52.0), &mut dirty);
        assert!(m.is_visible(), "a flat drag is a mosaic");
        m.sample(&px, w, h);
        let r = m.bounds();
        // 24 px around the line's middle, the length as dragged
        assert!(inside(r, (20.0, 39.0)) && inside(r, (150.0, 63.0)), "{r:?}");
        assert!(
            !inside(r, (20.0, 36.0)) && !inside(r, (152.0, 50.0)),
            "{r:?}"
        );
        let (_, row, _, rows, _) = mosaic_grid(&m);
        assert_eq!((row, rows), (3, 4), "rows 39..63");
        // a box larger than the minimum keeps its corners
        let mut big = Shape::mosaic((20.0, 20.0), 10, 24.0, true);
        big.drag_to((80.0, 70.0), &mut dirty);
        assert!(!inside(big.bounds(), (20.0, 72.0)));
    }

    #[test]
    fn step_number_is_readable_on_any_color() {
        assert_eq!(step_ink(0xFFFF_FFFF), 0xFF14_1821, "white");
        assert_eq!(step_ink(0xFFFF_D400), 0xFF14_1821, "yellow");
        assert_eq!(step_ink(0xFFE5_3935), 0xFFFF_FFFF, "red");
        assert_eq!(step_ink(0xFF1E_88E5), 0xFFFF_FFFF, "blue");
        assert_eq!(step_ink(0xFF00_0000), 0xFFFF_FFFF, "black");
        let s = Shape::step((40.0, 40.0), 3, 0xFFE5_3935, STEP_DIAMETER, false);
        assert!(s.is_visible());
        let r = s.bounds();
        assert!(inside(r, (27.0, 27.0)) && inside(r, (53.0, 53.0)));
        let square = Shape::step((40.0, 40.0), 3, 0xFFE5_3935, STEP_DIAMETER, true);
        assert_eq!(square.bounds(), r, "a square step is as large as a circle");
    }

    #[test]
    fn pen_grows_its_bounds_and_repaints_only_the_new_segment() {
        let mut pen = Shape::pen((50.0, 50.0), 0, 4.0);
        assert!(!pen.is_visible(), "a click draws nothing");
        let mut dirty = Vec::new();
        pen.drag_to((50.4, 50.3), &mut dirty);
        assert!(dirty.is_empty(), "sub-pixel moves are skipped");
        for p in [(80.0, 20.0), (10.0, 90.0), (120.0, 60.0)] {
            dirty.clear();
            pen.drag_to(p, &mut dirty);
            assert_eq!(dirty.len(), 1);
            assert!(inside(dirty[0], (p.0 + 2.0, p.1 + 2.0)));
            assert!(inside(pen.bounds(), (p.0 + 2.0, p.1 - 2.0)));
        }
        assert!(pen.is_visible());
        let r = pen.bounds();
        assert!(r.x <= 8 && r.y <= 18 && r.x + r.w >= 122 && r.y + r.h >= 92);
    }

    #[test]
    fn frame_covers_both_corners_in_any_direction() {
        let width = 3.0;
        for (from, to) in [((10.0, 10.0), (90.0, 60.0)), ((90.0, 60.0), (10.0, 10.0))] {
            let mut f = Shape::frame(from, from, Outline::Rect, 0, width);
            let mut dirty = Vec::new();
            f.drag_to(to, &mut dirty);
            assert_eq!(dirty.len(), 2, "old and new bounds");
            let r = f.bounds();
            for p in [from, to] {
                for q in [(p.0 - width, p.1 - width), (p.0 + width, p.1 + width)] {
                    assert!(inside(r, q), "{q:?} in {r:?}");
                }
            }
            assert!(f.is_visible());
        }
        assert!(!Shape::frame((0.0, 0.0), (40.0, 4.0), Outline::Rect, 0, 3.0).is_visible());
    }

    #[test]
    fn frame_kind_from_config() {
        assert_eq!(Outline::from_config("rect"), Outline::Rect);
        assert_eq!(Outline::from_config("Ellipse"), Outline::Ellipse);
        assert_eq!(Outline::from_config("round"), Outline::Round);
        assert_eq!(Outline::from_config("rounded"), Outline::Round);
        assert_eq!(Outline::from_config("hexagon"), Outline::Rect);
    }

    #[test]
    fn text_bounds_hold_every_line_and_the_caret() {
        let shape = Shape::Text {
            at: (100.0, 40.0),
            text: "ab\nlonger\n".into(),
            layout: TextLayout {
                widths: vec![20.0, 60.0, 0.0],
                line_h: 21.0,
            },
            color: 0,
            size: 16.0,
        };
        let r = shape.bounds();
        assert!(inside(r, (100.0, 40.0)) && inside(r, (160.0, 40.0 + 63.0)));
        let (cx, cy, cw, ch) = shape.caret().unwrap();
        assert_eq!(
            (cx, cy),
            (101.0, 82.0),
            "the caret starts the empty last line"
        );
        assert!(inside(r, (cx + cw, cy + ch)));
        assert!(shape.is_visible());
        let mut blank = shape;
        if let Shape::Text { text, .. } = &mut blank {
            *text = " \n ".into();
        }
        assert!(!blank.is_visible(), "blank text is dropped");
    }

    #[test]
    fn config_sizes_stay_drawable() {
        assert_eq!(stroke_width(0), 1.0);
        assert_eq!(stroke_width(200), 16.0);
        assert_eq!(text_size(0), 8.0);
        assert_eq!(text_size(16), 16.0);
        assert_eq!(text_size(255), 96.0);
    }
}
