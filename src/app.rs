use std::cell::{Cell, RefCell};

use windows::Win32::Foundation::{HINSTANCE, HWND, RECT};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, BitBlt, DeleteObject, EndPaint, ExtCreateRegion, GdiFlush, HRGN, InvalidateRect,
    PAINTSTRUCT, RDH_RECTANGLES, RGNDATA, RGNDATAHEADER, SRCCOPY, SelectClipRgn,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, MOD_NOREPEAT, RegisterHotKey, ReleaseCapture, SetActiveWindow, SetCapture,
    SetFocus, UnregisterHotKey, VK_CONTROL, VK_ESCAPE, VK_RETURN, VK_SNAPSHOT,
};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::{
    BringWindowToTop, CreateWindowExW, DestroyWindow, GetForegroundWindow,
    GetWindowThreadProcessId, KillTimer, SW_SHOW, SW_SHOWNORMAL, SetForegroundWindow, SetTimer,
    ShowWindow, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};

use crate::beam::{self, Beam};
use crate::capture::{self, Frame, Rect};
use crate::config::{Config, Tools};
use crate::draw::{self, Outline, Shape, Tool, Variant};
use crate::log;
use crate::storage;
use crate::tray::{self, Tray};
use crate::ui::{self, Art, Metrics};
use crate::winutil::{Dib, pcw, wide};
use windows::Win32::UI::HiDpi::GetDpiForSystem;

/// What the panel picture was drawn for: hover, active tool button, color, look.
type PanelKey = (Option<usize>, Option<usize>, u32, ui::PanelLook);

pub const OVERLAY_CLASS: &str = "LuchOverlay";
pub const MAIN_CLASS: &str = "LuchMain";
pub const HOTKEY_ID: i32 = 1;
pub const TIMER_HOTKEY: usize = 1;
/// The overlay's timer that shows the tooltip of the hovered button.
pub const TIMER_TIP: usize = 2;
/// How long the mouse rests on a button before its tooltip shows.
const TIP_DELAY_MS: u32 = 450;
/// A tooltip that just hid shows the next one at once within this time.
const TIP_FOLLOW: std::time::Duration = std::time::Duration::from_millis(400);
pub const TRAY_TIP: &str = "Luch — PrtScn: захват области";

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
    static BUSY: Cell<bool> = const { Cell::new(false) };
}

pub fn set_app(app: App) {
    APP.with(|slot| *slot.borrow_mut() = Some(app));
}

/// Access to the application state from window procedures.
/// Re-entry (the window sends a message during our own Win32 call) is dropped.
pub fn with_app<R>(f: impl FnOnce(&mut App) -> R) -> Option<R> {
    if BUSY.with(|b| b.get()) {
        return None;
    }
    BUSY.with(|b| b.set(true));
    let result = APP.with(|slot| {
        let mut guard = slot.try_borrow_mut().ok()?;
        let app = guard.as_mut()?;
        Some(f(app))
    });
    BUSY.with(|b| b.set(false));
    result
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    Armed,
    Selecting,
    /// Dragging the selection by its inside.
    Moving,
    /// Dragging an edge or a corner of the selection.
    Resizing,
    /// Dragging a shape of the active tool inside the selection.
    Drawing,
    /// Dragging the text being typed.
    MovingText,
    Selected,
    Palette,
    /// The options popover of a tool is open (a right click on its panel button).
    Options,
}

impl Mode {
    /// The panel is up and takes clicks: a popover may hang next to it.
    fn panel_ready(self) -> bool {
        matches!(self, Mode::Selected | Mode::Palette | Mode::Options)
    }
}

/// The mouse cursor over the overlay.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Cursor {
    Arrow,
    Move,
    Hand,
    /// Left or right edge.
    SizeWE,
    /// Top or bottom edge.
    SizeNS,
    /// Top left or bottom right corner.
    SizeNWSE,
    /// Top right or bottom left corner.
    SizeNESW,
    /// Drawing with a tool.
    Cross,
    /// Placing text.
    Text,
}

fn contains(r: Rect, x: i32, y: i32) -> bool {
    x >= r.x && y >= r.y && x < r.x + r.w && y < r.y + r.h
}

/// Selection edges that follow the mouse while resizing.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Edges {
    pub left: bool,
    pub top: bool,
    pub right: bool,
    pub bottom: bool,
}

impl Edges {
    fn cursor(self) -> Cursor {
        match (self.left, self.top, self.right, self.bottom) {
            (true, true, _, _) | (_, _, true, true) => Cursor::SizeNWSE,
            (_, true, true, _) | (true, _, _, true) => Cursor::SizeNESW,
            (true, _, _, _) | (_, _, true, _) => Cursor::SizeWE,
            _ => Cursor::SizeNS,
        }
    }
}

/// The edges a press at `(x, y)` grabs: within `grip` of an edge on either side,
/// corners first. Inside a small selection the grip shrinks so its middle still moves it.
fn edges_at(sel: Rect, x: i32, y: i32, grip: i32) -> Option<Edges> {
    if sel.w <= 0 || sel.h <= 0 || !contains(grow(sel, grip), x, y) {
        return None;
    }
    let (gx, gy) = (grip.min(sel.w / 4), grip.min(sel.h / 4));
    let edges = Edges {
        left: x < sel.x + gx,
        top: y < sel.y + gy,
        right: x >= sel.x + sel.w - gx,
        bottom: y >= sel.y + sel.h - gy,
    };
    (edges != Edges::default()).then_some(edges)
}

/// `from` with the grabbed `edges` shifted by `(dx, dy)` and kept inside `w × h`;
/// an edge dragged past the opposite one flips the selection.
fn resized(from: Rect, edges: Edges, dx: i32, dy: i32, w: i32, h: i32) -> Rect {
    let (mut x0, mut y0) = (from.x, from.y);
    let (mut x1, mut y1) = (from.x + from.w, from.y + from.h);
    if edges.left {
        x0 = (x0 + dx).clamp(0, w);
    }
    if edges.right {
        x1 = (x1 + dx).clamp(0, w);
    }
    if edges.top {
        y0 = (y0 + dy).clamp(0, h);
    }
    if edges.bottom {
        y1 = (y1 + dy).clamp(0, h);
    }
    Rect::from_points(x0, y0, x1, y1)
}

/// What a tooltip belongs to: a panel button or a variant of the open popover.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum TipAt {
    Panel(usize),
    Variant(usize),
}

/// A tooltip on the screen.
struct Tip {
    at: TipAt,
    rect: Rect,
    art: Art,
}

/// What the screen shows: the selection, its beam and its size label.
#[derive(Clone, Copy, Default)]
struct Shown {
    sel: Option<Rect>,
    beam: Option<Beam>,
    label: Option<Rect>,
}

/// While dragging, changes are tracked in bands of this many rows.
const BAND: i32 = 16;
/// Margin around the selection edge that the border and antialiasing touch.
const EDGE_PAD: i32 = 4;

fn grow(r: Rect, by: i32) -> Rect {
    Rect {
        x: r.x - by,
        y: r.y - by,
        w: r.w + by * 2,
        h: r.h + by * 2,
    }
}

/// Adds `[a, b)` to a set of intervals.
fn add_span(spans: &mut Vec<(i32, i32)>, a: i32, b: i32) {
    if a < b {
        spans.push((a, b));
    }
}

/// Sorts and merges overlapping or touching intervals.
fn merge_spans(spans: &mut Vec<(i32, i32)>) {
    spans.sort_unstable();
    let mut out: Vec<(i32, i32)> = Vec::with_capacity(spans.len());
    for &(a, b) in spans.iter() {
        match out.last_mut() {
            Some(last) if a <= last.1 => last.1 = last.1.max(b),
            _ => out.push((a, b)),
        }
    }
    *spans = out;
}

/// Removes `[a, b)` from a set of intervals.
fn cut_span(spans: &mut Vec<(i32, i32)>, a: i32, b: i32) {
    let mut out = Vec::with_capacity(spans.len() + 1);
    for &(s, e) in spans.iter() {
        if e <= a || s >= b {
            out.push((s, e));
        } else {
            if s < a {
                out.push((s, a));
            }
            if e > b {
                out.push((b, e));
            }
        }
    }
    *spans = out;
}

/// A GDI region from a list of rectangles; the caller deletes it.
fn region(rects: &[Rect]) -> HRGN {
    // RGNDATAHEADER is 32 bytes: exactly two RECTs
    let mut buf = vec![RECT::default(); rects.len() + 2];
    let mut bound = RECT {
        left: i32::MAX,
        top: i32::MAX,
        right: i32::MIN,
        bottom: i32::MIN,
    };
    for (i, r) in rects.iter().enumerate() {
        let rc = RECT {
            left: r.x,
            top: r.y,
            right: r.x + r.w,
            bottom: r.y + r.h,
        };
        bound.left = bound.left.min(rc.left);
        bound.top = bound.top.min(rc.top);
        bound.right = bound.right.max(rc.right);
        bound.bottom = bound.bottom.max(rc.bottom);
        buf[i + 2] = rc;
    }
    let header = RGNDATAHEADER {
        dwSize: std::mem::size_of::<RGNDATAHEADER>() as u32,
        iType: RDH_RECTANGLES,
        nCount: rects.len() as u32,
        nRgnSize: (rects.len() * std::mem::size_of::<RECT>()) as u32,
        rcBound: bound,
    };
    unsafe {
        std::ptr::write_unaligned(buf.as_mut_ptr() as *mut RGNDATAHEADER, header);
        ExtCreateRegion(
            None,
            (buf.len() * std::mem::size_of::<RECT>()) as u32,
            buf.as_ptr() as *const RGNDATA,
        )
    }
}

fn bounds(rects: &[Rect]) -> Option<Rect> {
    let x0 = rects.iter().map(|r| r.x).min()?;
    let y0 = rects.iter().map(|r| r.y).min()?;
    let x1 = rects.iter().map(|r| r.x + r.w).max()?;
    let y1 = rects.iter().map(|r| r.y + r.h).max()?;
    Some(Rect {
        x: x0,
        y: y0,
        w: x1 - x0,
        h: y1 - y0,
    })
}

pub fn intersect_rect(a: Rect, b: Rect) -> Option<Rect> {
    let x = a.x.max(b.x);
    let y = a.y.max(b.y);
    let right = (a.x + a.w).min(b.x + b.w);
    let bottom = (a.y + a.h).min(b.y + b.h);
    if right <= x || bottom <= y {
        None
    } else {
        Some(Rect {
            x,
            y,
            w: right - x,
            h: bottom - y,
        })
    }
}

/// Overlay timings, written to the log when the overlay closes.
struct Perf {
    started: std::time::Instant,
    grab_ms: f32,
    shown_ms: Option<f32>,
    paint_ms: Vec<f32>,
    beam_ms: Vec<f32>,
    drag_gap_ms: Vec<f32>,
    drag_px: u64,
    last_drag_paint: Option<std::time::Instant>,
}

impl Perf {
    fn new(started: std::time::Instant, grab_ms: f32) -> Perf {
        Perf {
            started,
            grab_ms,
            shown_ms: None,
            paint_ms: Vec::new(),
            beam_ms: Vec::new(),
            drag_gap_ms: Vec::new(),
            drag_px: 0,
            last_drag_paint: None,
        }
    }

    /// "n, avg, p95, max" of a sample set.
    fn summary(v: &[f32]) -> String {
        if v.is_empty() {
            return "0".to_string();
        }
        let mut s = v.to_vec();
        s.sort_by(f32::total_cmp);
        let avg = s.iter().sum::<f32>() / s.len() as f32;
        let p95 = s[((s.len() - 1) as f32 * 0.95) as usize];
        format!(
            "{} шт, сред {avg:.2}, p95 {p95:.2}, макс {:.2} мс",
            s.len(),
            s[s.len() - 1]
        )
    }

    fn report(&self) -> String {
        let drag_frames = self.drag_gap_ms.len() as u64 + 1;
        format!(
            "кадр: {}; интервал при выделении: {}; перерисовка при выделении: {:.2} Мпикс/кадр; луч: {}",
            Self::summary(&self.paint_ms),
            Self::summary(&self.drag_gap_ms),
            self.drag_px as f64 / drag_frames as f64 / 1e6,
            Self::summary(&self.beam_ms),
        )
    }
}

fn ms_since(t: std::time::Instant) -> f32 {
    t.elapsed().as_secs_f32() * 1000.0
}

pub struct Overlay {
    pub hwnd: HWND,
    pub width: i32,
    pub height: i32,
    pub base: Dib,
    pub back: Dib,
    pub mode: Mode,
    pub anchor: (i32, i32),
    pub sel: Option<Rect>,
    pub hover: Option<usize>,
    pub swatch_hover: Option<usize>,
    pub panel_pos: (i32, i32),
    pub palette_pos: (i32, i32),
    /// The tool whose options popover is open (`Mode::Options`), where it is and the
    /// variant under the mouse.
    options_tool: Tool,
    options_pos: (i32, i32),
    option_hover: Option<usize>,
    pub m: Metrics,
    /// Draw the beam (the `beam` config key).
    beam_on: bool,
    /// Edges being dragged and the selection before the drag (`Mode::Resizing`).
    edges: Edges,
    resize_from: Rect,
    /// Top left corner of the virtual screen: overlay coordinates are relative to it.
    origin: (i32, i32),
    dim_bg: Dib,
    /// What the back buffer shows now.
    shown: Shown,
    /// Repaint everything on the next frame.
    full: bool,
    /// Extra areas to repaint on the next frame (panel, palette).
    marks: Vec<Rect>,
    perf: Perf,
    /// The drawing tool selected on the panel.
    tool: Option<Tool>,
    /// Finished shapes, oldest first; "undo" takes the last one.
    shapes: Vec<Shape>,
    /// The shape being dragged (`Mode::Drawing`).
    draft: Option<Shape>,
    /// The text being typed; it joins `shapes` when typing ends.
    typing: Option<Shape>,
    /// The first half of a UTF-16 surrogate pair from WM_CHAR.
    surrogate: Option<u16>,
    panel_art: Option<(PanelKey, Art)>,
    palette_art: Option<(usize, Art)>,
    options_art: Option<(Tool, usize, Option<usize>, Art)>,
    label_art: Option<(String, Art)>,
    /// The tooltip shown, the button its timer waits for, the button clicked (no tip
    /// until the mouse leaves it) and when a tip last hid.
    tip: Option<Tip>,
    tip_wait: Option<TipAt>,
    tip_done: Option<TipAt>,
    tip_hidden: Option<std::time::Instant>,
}

impl Overlay {
    fn open(started: std::time::Instant, beam_on: bool) -> Result<Overlay, String> {
        let base = capture::grab()?;
        let (width, height) = (base.w, base.h);
        let grab_ms = ms_since(started);
        let (vx, vy, _, _) = crate::winutil::screen_bounds();

        let back = Dib::new(width, height).ok_or("не удалось создать буфер отрисовки")?;
        // ready-made dimmed background: only the changed regions are redrawn
        let mut dim_bg = Dib::new(width, height).ok_or("не удалось создать фон затемнения")?;
        beam::dim_into(base.as_slice(), dim_bg.as_mut_slice());

        let hwnd = create_overlay_window(vx, vy, width, height)?;
        let dpi = unsafe { GetDpiForSystem() };

        Ok(Overlay {
            hwnd,
            width,
            height,
            base,
            back,
            mode: Mode::Armed,
            anchor: (0, 0),
            sel: None,
            hover: None,
            swatch_hover: None,
            panel_pos: (0, 0),
            palette_pos: (0, 0),
            options_tool: Tool::Arrow,
            options_pos: (0, 0),
            option_hover: None,
            m: Metrics::new(dpi),
            beam_on,
            edges: Edges::default(),
            resize_from: Rect::default(),
            origin: (vx, vy),
            dim_bg,
            shown: Shown::default(),
            full: true,
            marks: Vec::new(),
            perf: Perf::new(started, grab_ms),
            tool: None,
            shapes: Vec::new(),
            draft: None,
            typing: None,
            surrogate: None,
            panel_art: None,
            palette_art: None,
            options_art: None,
            label_art: None,
            tip: None,
            tip_wait: None,
            tip_done: None,
            tip_hidden: None,
        })
    }

    /// The button under the mouse that may show a tooltip.
    fn tip_target(&self) -> Option<TipAt> {
        match self.mode {
            Mode::Selected => self.hover.map(TipAt::Panel),
            Mode::Options => self.option_hover.map(TipAt::Variant),
            _ => None,
        }
    }

    /// Follows the hovered button: the tooltip waits a moment on a new one, moves at once
    /// between neighbors and hides off the buttons.
    fn sync_tip(&mut self) {
        let target = self.tip_target();
        if self.tip_done.is_some() {
            if self.tip_done == target {
                return;
            }
            self.tip_done = None;
        }
        if self.tip.as_ref().map(|t| t.at) == target
            || (self.tip.is_none() && self.tip_wait == target)
        {
            return;
        }
        let shown = self.tip.is_some() || self.tip_hidden.is_some_and(|t| t.elapsed() < TIP_FOLLOW);
        self.hide_tip();
        match target {
            Some(at) if shown => self.show_tip(at),
            Some(at) => {
                self.tip_wait = Some(at);
                unsafe {
                    SetTimer(Some(self.hwnd), TIMER_TIP, TIP_DELAY_MS, None);
                }
            }
            None => {}
        }
    }

    /// Hides the tooltip and stops its timer.
    fn hide_tip(&mut self) {
        if self.tip_wait.take().is_some() {
            unsafe {
                let _ = KillTimer(Some(self.hwnd), TIMER_TIP);
            }
        }
        if let Some(tip) = self.tip.take() {
            self.marks.push(tip.rect);
            self.tip_hidden = Some(std::time::Instant::now());
            self.invalidate();
        }
    }

    /// A click or a key hides the tooltip until the mouse leaves the button.
    fn drop_tip(&mut self) {
        self.tip_done = self.tip_target();
        self.hide_tip();
        self.tip_hidden = None;
    }

    /// The tooltip timer fired: shows the tip if the mouse still rests on its button.
    fn on_tip_timer(&mut self) {
        let wait = self.tip_wait.take();
        unsafe {
            let _ = KillTimer(Some(self.hwnd), TIMER_TIP);
        }
        if let Some(at) = wait
            && self.tip_target() == Some(at)
        {
            self.show_tip(at);
        }
    }

    fn show_tip(&mut self, at: TipAt) {
        let Some(sel) = self.sel else { return };
        let (text, button, away_up) = match at {
            TipAt::Panel(i) => {
                let text = match Tool::from_button(i) {
                    Some(tool) => format!("{} · ПКМ — варианты", tool.label()),
                    None => match i {
                        ui::BTN_COLOR => "Цвет  1–0".into(),
                        ui::BTN_UNDO => "Отменить  Ctrl+Z".into(),
                        ui::BTN_SAVE => "Сохранить  Ctrl+S".into(),
                        ui::BTN_COPY => "Копировать  Enter".into(),
                        ui::BTN_CLOSE => "Закрыть  Esc".into(),
                        _ => return,
                    },
                };
                let (bx, by, bw, bh) = ui::panel_button_rect(self.m, i);
                let (px, py) = self.panel_pos;
                let button = Rect {
                    x: px + bx,
                    y: py + by,
                    w: bw,
                    h: bh,
                };
                // away from the selection: under a panel below it, over a panel above it
                (text, button, py + self.m.panel_h() <= sel.y)
            }
            TipAt::Variant(i) => {
                let Some(variant) = self.options_tool.variants().get(i) else {
                    return;
                };
                let (bx, by, bw, bh) = ui::options_button_rect(self.m, i);
                let r = self.options_rect();
                let button = Rect {
                    x: r.x + bx,
                    y: r.y + by,
                    w: bw,
                    h: bh,
                };
                // away from the panel
                (variant.label().to_string(), button, r.y < self.panel_pos.1)
            }
        };
        let art = ui::render_label(&text, self.m);
        let screen = self.screen_of(sel);
        let gap = self.m.px(8.0);
        let (x, y) = tip_position(button, (art.w, art.h), away_up, gap, screen);
        let rect = Rect {
            x,
            y,
            w: art.w,
            h: art.h,
        };
        self.marks.push(rect);
        self.tip = Some(Tip { at, rect, art });
        self.invalidate();
    }

    /// Starts dragging the text being typed by the point `(x, y)` on it.
    fn begin_move_text(&mut self, x: i32, y: i32) {
        let Some(at) = self.typing.as_ref().and_then(Shape::text_at) else {
            return;
        };
        self.mode = Mode::MovingText;
        self.anchor = (x - at.0 as i32, y - at.1 as i32);
        self.hover = None;
        self.mark_ui();
        unsafe {
            SetCapture(self.hwnd);
        }
    }

    /// Moves the text being typed after the mouse; its grab point stays in the selection.
    fn update_move_text(&mut self, x: i32, y: i32) {
        let (Some(sel), Some(shape)) = (self.sel, self.typing.as_mut()) else {
            return;
        };
        let x = x.clamp(sel.x, sel.x + sel.w - 1);
        let y = y.clamp(sel.y, sel.y + sel.h - 1);
        let at = ((x - self.anchor.0) as f32, (y - self.anchor.1) as f32);
        if shape.text_at() == Some(at) {
            return;
        }
        let before = shape.bounds();
        shape.set_text_at(at);
        self.marks.extend([before, shape.bounds()]);
        self.invalidate();
    }

    /// The point is on the text being typed.
    fn on_typing(&self, x: i32, y: i32) -> bool {
        self.typing
            .as_ref()
            .is_some_and(|t| contains(t.bounds(), x, y))
    }

    fn invalidate(&self) {
        unsafe {
            let _ = InvalidateRect(Some(self.hwnd), None, false);
        }
    }

    /// Repaints the panel and the palette areas (their content or visibility changed).
    fn mark_ui(&mut self) {
        let pm = self.m.panel_margin();
        let (px, py) = self.panel_pos;
        self.marks.push(Rect {
            x: px - pm,
            y: py - pm,
            w: self.m.panel_w() + pm * 2,
            h: self.m.panel_h() + pm * 2,
        });
        let am = self.m.pal_margin();
        let (ax, ay) = self.palette_pos;
        self.marks.push(Rect {
            x: ax - am,
            y: ay - am,
            w: self.m.pal_w() + am * 2,
            h: self.m.pal_h() + am * 2,
        });
        let r = self.options_rect();
        self.marks.push(grow(r, pm));
        self.invalidate();
    }

    /// The options popover of `options_tool`, at `options_pos`.
    fn options_rect(&self) -> Rect {
        let (x, y) = self.options_pos;
        Rect {
            x,
            y,
            w: self.m.opt_w(self.options_tool.variants().len()),
            h: self.m.panel_h(),
        }
    }

    /// Closes the open palette or options popover.
    fn close_popup(&mut self) {
        self.mode = Mode::Selected;
        self.swatch_hover = None;
        self.option_hover = None;
        self.mark_ui();
    }

    fn begin_select(&mut self, x: i32, y: i32) {
        if self.mode.panel_ready() {
            self.mark_ui();
        }
        // a new selection starts a new picture
        for shape in self.shapes.drain(..).chain(self.typing.take()) {
            self.marks.push(shape.bounds());
        }
        self.mode = Mode::Selecting;
        self.anchor = (x, y);
        self.sel = Some(Rect { x, y, w: 0, h: 0 });
        self.hover = None;
        unsafe {
            SetCapture(self.hwnd);
        }
        self.invalidate();
    }

    fn update_select(&mut self, x: i32, y: i32) {
        let r =
            Rect::from_points(self.anchor.0, self.anchor.1, x, y).clamp(self.width, self.height);
        if self.sel != Some(r) {
            self.sel = Some(r);
            self.invalidate();
        }
    }

    /// Starts dragging the selection; `anchor` keeps the grab point inside it.
    fn begin_move(&mut self, x: i32, y: i32, sel: Rect) {
        self.mark_ui();
        self.mode = Mode::Moving;
        self.anchor = (x - sel.x, y - sel.y);
        self.hover = None;
        self.swatch_hover = None;
        self.option_hover = None;
        unsafe {
            SetCapture(self.hwnd);
        }
    }

    fn update_move(&mut self, x: i32, y: i32) {
        let Some(sel) = self.sel else { return };
        let r = Rect {
            x: (x - self.anchor.0).clamp(0, (self.width - sel.w).max(0)),
            y: (y - self.anchor.1).clamp(0, (self.height - sel.h).max(0)),
            ..sel
        };
        if r != sel {
            self.sel = Some(r);
            self.invalidate();
        }
    }

    /// How far from an edge, on either side, a press still grabs it.
    fn grip(&self) -> i32 {
        self.m.px(6.0)
    }

    /// The edges of the finished selection under the point, if any.
    fn edges_at(&self, x: i32, y: i32) -> Option<Edges> {
        edges_at(self.sel?, x, y, self.grip())
    }

    /// Starts dragging the `edges` of the selection from the point `(x, y)`.
    fn begin_resize(&mut self, x: i32, y: i32, sel: Rect, edges: Edges) {
        self.mark_ui();
        self.mode = Mode::Resizing;
        self.anchor = (x, y);
        self.edges = edges;
        self.resize_from = sel;
        self.hover = None;
        self.swatch_hover = None;
        self.option_hover = None;
        unsafe {
            SetCapture(self.hwnd);
        }
    }

    fn update_resize(&mut self, x: i32, y: i32) {
        let r = resized(
            self.resize_from,
            self.edges,
            x - self.anchor.0,
            y - self.anchor.1,
            self.width,
            self.height,
        );
        if self.sel != Some(r) {
            self.sel = Some(r);
            self.invalidate();
        }
    }

    /// Starts a shape of the active tool at `(x, y)`, on the pixel's center.
    fn begin_draw(&mut self, x: i32, y: i32, tool: Tool, color: u32, tools: &Tools) {
        if self.hover.take().is_some() {
            self.mark_ui();
        }
        let p = (x as f32 + 0.5, y as f32 + 0.5);
        let width = |config: u8| self.m.f(draw::stroke_width(config));
        self.draft = Some(match tool {
            Tool::Arrow => Shape::arrow(p, p, color, width(tools.arrow_width), tools.arrow_head),
            Tool::Pen => Shape::pen(p, color, width(tools.pencil_width)),
            Tool::Rect => Shape::frame(
                p,
                p,
                Outline::from_config(&tools.shape),
                color,
                width(tools.rect_width),
            ),
            Tool::Text => {
                self.begin_text(x, y, color, tools);
                return;
            }
            Tool::Steps => {
                self.place_step(p, color, draw::square_steps(tools));
                return;
            }
            Tool::Mosaic => Shape::mosaic(
                p,
                self.m.px(draw::MOSAIC_BLOCK),
                self.m.f(draw::MOSAIC_MIN),
                draw::blur_mosaic(tools),
            ),
        });
        self.mode = Mode::Drawing;
        unsafe {
            SetCapture(self.hwnd);
        }
    }

    fn update_draw(&mut self, x: i32, y: i32) {
        let Some(shape) = self.draft.as_mut() else {
            return;
        };
        let before = self.marks.len();
        shape.drag_to((x as f32 + 0.5, y as f32 + 0.5), &mut self.marks);
        // a mosaic takes the colors of the blocks it newly covers
        shape.sample(self.base.as_slice(), self.base.w, self.base.h);
        if self.marks.len() != before {
            self.invalidate();
        }
    }

    /// Puts the next step number at `p`: one more than the steps already drawn, so
    /// undo takes the count back.
    fn place_step(&mut self, p: draw::Pt, color: u32, square: bool) {
        self.commit_text();
        let steps = self
            .shapes
            .iter()
            .filter(|s| matches!(s, Shape::Step { .. }))
            .count();
        let d = self.m.f(draw::STEP_DIAMETER);
        let shape = Shape::step(p, steps as u32 + 1, color, d, square);
        self.marks.push(shape.bounds());
        self.shapes.push(shape);
        self.invalidate();
    }

    /// Ends the text being typed and starts a new one with the caret at `(x, y)`.
    fn begin_text(&mut self, x: i32, y: i32, color: u32, tools: &Tools) {
        self.commit_text();
        let size = self.m.f(draw::text_size(tools.text_size));
        let mut shape = Shape::text((x as f32, y as f32), color, size);
        // the caret is centered on the click
        if let Some((_, _, _, h)) = shape.caret() {
            shape = Shape::text((x as f32, (y as f32 - h / 2.0).round()), color, size);
        }
        self.marks.push(shape.bounds());
        self.typing = Some(shape);
        self.invalidate();
    }

    /// Keeps the text being typed as a shape, unless it is blank.
    fn commit_text(&mut self) {
        self.surrogate = None;
        if let Some(shape) = self.typing.take() {
            self.marks.push(shape.bounds());
            if shape.is_visible() {
                self.shapes.push(shape);
            }
            self.invalidate();
        }
    }

    /// Changes the text being typed. Returns false when no text is being typed.
    fn edit_text(&mut self, f: impl FnOnce(&mut String)) -> bool {
        let Some(shape) = self.typing.as_mut() else {
            return false;
        };
        let mut text = shape.text_value().unwrap_or_default().to_owned();
        f(&mut text);
        let before = shape.bounds();
        shape.set_text(text);
        let after = shape.bounds();
        self.marks.extend([before, after]);
        self.invalidate();
        true
    }

    /// Types one UTF-16 unit from WM_CHAR into the text.
    fn type_unit(&mut self, unit: u16) {
        if self.typing.is_none() {
            return;
        }
        let ch = match unit {
            0xD800..=0xDBFF => {
                self.surrogate = Some(unit);
                return;
            }
            0xDC00..=0xDFFF => {
                let Some(high) = self.surrogate.take() else {
                    return;
                };
                char::decode_utf16([high, unit]).next().and_then(Result::ok)
            }
            // Backspace takes the last character
            0x08 => {
                self.edit_text(|t| {
                    t.pop();
                });
                return;
            }
            0x0D => Some('\n'),
            // other control characters (Tab, Esc, Ctrl+letter) are not text
            0..0x20 | 0x7F => None,
            u => char::from_u32(u32::from(u)),
        };
        self.surrogate = None;
        if let Some(ch) = ch {
            self.edit_text(|t| t.push(ch));
        }
    }

    /// Keeps the dragged shape, unless it was only a click.
    fn end_draw(&mut self) {
        if let Some(shape) = self.draft.take() {
            self.marks.push(shape.bounds());
            if shape.is_visible() {
                self.shapes.push(shape);
            }
        }
        self.mode = Mode::Selected;
        self.invalidate();
    }

    /// Removes the text being typed, otherwise the last shape. Returns false if there
    /// was none.
    fn undo(&mut self) -> bool {
        self.surrogate = None;
        let Some(shape) = self.typing.take().or_else(|| self.shapes.pop()) else {
            return false;
        };
        self.marks.push(shape.bounds());
        self.invalidate();
        true
    }

    /// The selection with the shapes drawn over it, or None when there are no shapes
    /// and the snapshot itself is the picture.
    fn flatten(&self, sel: Rect) -> Result<Option<Dib>, String> {
        if self.shapes.is_empty() {
            return Ok(None);
        }
        let mut dib = Dib::new(sel.w, sel.h).ok_or("не удалось создать буфер снимка")?;
        let (stride, row) = (self.width as usize * 4, sel.w as usize * 4);
        let src = self.base.as_slice();
        let dst = dib.as_mut_slice();
        for y in 0..sel.h as usize {
            let s = (sel.y as usize + y) * stride + sel.x as usize * 4;
            dst[y * row..(y + 1) * row].copy_from_slice(&src[s..s + row]);
        }
        {
            let g = ui::Canvas::from_hdc(dib.hdc).ok_or("GDI+ недоступен")?;
            for shape in &self.shapes {
                shape.paint(&g, -sel.x as f32, -sel.y as f32);
            }
        }
        unsafe {
            let _ = GdiFlush();
        }
        Ok(Some(dib))
    }

    /// A press on an edge resizes the selection, inside it moves it.
    /// Returns false if the point is off the selection.
    fn grab_selection(&mut self, x: i32, y: i32) -> bool {
        let Some(sel) = self.sel else { return false };
        if let Some(edges) = self.edges_at(x, y) {
            self.begin_resize(x, y, sel, edges);
        } else if contains(sel, x, y) {
            self.begin_move(x, y, sel);
        } else {
            return false;
        }
        true
    }

    fn hit_panel(&self, x: i32, y: i32) -> Option<usize> {
        if !self.mode.panel_ready() {
            return None;
        }
        let (px, py) = self.panel_pos;
        if x < px || y < py || x >= px + self.m.panel_w() || y >= py + self.m.panel_h() {
            return None;
        }
        let (lx, ly) = (x - px, y - py);
        for i in 0..ui::PANEL_BUTTONS {
            let (bx, by, bw, bh) = ui::panel_button_rect(self.m, i);
            if lx >= bx && ly >= by && lx < bx + bw && ly < by + bh {
                return Some(i);
            }
        }
        None
    }

    /// The point is over the panel or the open palette or popover, buttons or not.
    fn on_ui(&self, x: i32, y: i32) -> bool {
        if !self.mode.panel_ready() {
            return false;
        }
        if self.mode == Mode::Options && contains(self.options_rect(), x, y) {
            return true;
        }
        let (px, py) = self.panel_pos;
        let panel = Rect {
            x: px,
            y: py,
            w: self.m.panel_w(),
            h: self.m.panel_h(),
        };
        let (ax, ay) = self.palette_pos;
        let palette = Rect {
            x: ax,
            y: ay,
            w: self.m.pal_w(),
            h: self.m.pal_h(),
        };
        contains(panel, x, y) || (self.mode == Mode::Palette && contains(palette, x, y))
    }

    fn hit_palette(&self, x: i32, y: i32) -> Option<usize> {
        if self.mode != Mode::Palette {
            return None;
        }
        let (px, py) = self.palette_pos;
        if x < px || y < py || x >= px + self.m.pal_w() || y >= py + self.m.pal_h() {
            return None;
        }
        for i in 0..10 {
            let (cx, cy, cw, ch) = ui::palette_cell_rect(self.m, i);
            if x - px >= cx && y - py >= cy && x - px < cx + cw && y - py < cy + ch {
                return Some(i);
            }
        }
        None
    }

    /// The variant button of the open options popover under the point.
    fn hit_options(&self, x: i32, y: i32) -> Option<usize> {
        if self.mode != Mode::Options {
            return None;
        }
        let r = self.options_rect();
        if !contains(r, x, y) {
            return None;
        }
        (0..self.options_tool.variants().len()).find(|&i| {
            let (bx, by, bw, bh) = ui::options_button_rect(self.m, i);
            contains(
                Rect {
                    x: r.x + bx,
                    y: r.y + by,
                    w: bw,
                    h: bh,
                },
                x,
                y,
            )
        })
    }

    fn ensure_options(&mut self, tools: &Tools) {
        let tool = self.options_tool;
        let key = (tool, tool.variant_index(tools), self.option_hover);
        let stale = match &self.options_art {
            Some((t, a, h, _)) => (*t, *a, *h) != key,
            None => true,
        };
        if stale {
            let art = ui::render_options(tool.variants(), key.1, key.2, self.m);
            self.options_art = Some((key.0, key.1, key.2, art));
        }
    }

    fn ensure_panel(&mut self, color: u32, tools: &Tools) {
        let key = (
            self.hover,
            self.tool.map(Tool::button),
            color,
            ui::PanelLook::new(tools),
        );
        let stale = match &self.panel_art {
            Some((k, _)) => *k != key,
            None => true,
        };
        if stale {
            let art = ui::render_panel(key.0, key.1, key.2, key.3, self.m);
            self.panel_art = Some((key, art));
        }
    }

    fn ensure_palette(&mut self, selected: usize) {
        let key = (selected, self.swatch_hover);
        let stale = match &self.palette_art {
            Some((s, _)) => *s != selected,
            None => true,
        };
        if stale {
            self.palette_art = Some((key.0, ui::render_palette(key.0, key.1, self.m)));
        }
    }

    fn ensure_label(&mut self, text: &str) {
        let stale = match &self.label_art {
            Some((t, _)) => t != text,
            None => true,
        };
        if stale {
            self.label_art = Some((text.to_string(), ui::render_label(text, self.m)));
        }
    }

    /// The monitor that holds most of `r`, in overlay coordinates: the overlay spans all
    /// monitors, but the beam, the label and the panel belong to this one.
    fn screen_of(&self, r: Rect) -> Rect {
        let full = Rect {
            x: 0,
            y: 0,
            w: self.width,
            h: self.height,
        };
        crate::winutil::monitor_rect(r, self.origin)
            .and_then(|m| intersect_rect(m, full))
            .unwrap_or(full)
    }

    /// Draws the frame and returns the areas that must be copied to the screen.
    fn compose(&mut self, color: u32, selected: usize, tools: &Tools) -> Vec<Rect> {
        let full = Rect {
            x: 0,
            y: 0,
            w: self.width,
            h: self.height,
        };

        let sel = self.sel.filter(|r| r.w > 0 && r.h > 0);
        // the beam and the label stay on the selection's own monitor
        let screen = sel.map(|s| self.screen_of(s));

        // size label
        let mut label_rect: Option<Rect> = None;
        if let (Some(r), Some(screen)) = (sel, screen) {
            let text = format!("{} × {}", r.w, r.h);
            self.ensure_label(&text);
            if let Some((_, art)) = &self.label_art {
                let (x, y) = label_position(r, (art.w, art.h), screen, self.m.px(6.0));
                label_rect = Some(Rect {
                    x,
                    y,
                    w: art.w,
                    h: art.h,
                });
            }
        }
        // a tooltip whose button lost the mouse (a mode change, a drag) goes away
        if self
            .tip
            .as_ref()
            .is_some_and(|t| Some(t.at) != self.tip_target())
        {
            self.hide_tip();
        }

        let now = Shown {
            sel,
            beam: sel
                .zip(screen)
                .filter(|_| self.beam_on)
                .and_then(|(s, screen)| Beam::new(s, screen, self.m)),
            label: label_rect,
        };

        let mut dirty = if self.full {
            vec![full]
        } else {
            let mut d = self.changes(&self.shown, &now);
            d.extend(self.marks.iter().filter_map(|&r| intersect_rect(r, full)));
            d
        };
        self.full = false;
        self.marks.clear();
        self.shown = now;
        dirty.retain(|r| r.w > 0 && r.h > 0);
        if dirty.is_empty() {
            return Vec::new();
        }

        let started = std::time::Instant::now();
        unsafe {
            // GDI may still hold queued drawing on the back buffer
            let _ = GdiFlush();
        }
        let width = self.width;
        beam::paint(
            self.back.as_mut_slice(),
            self.base.as_slice(),
            self.dim_bg.as_slice(),
            width,
            &dirty,
            now.beam.as_ref(),
            sel,
        );
        if now.beam.is_some() {
            self.perf.beam_ms.push(ms_since(started));
        }

        let rgn = region(&dirty);
        unsafe {
            if let Some(g) = ui::Canvas::from_hdc(self.back.hdc) {
                // the layers are drawn only over the repainted areas
                g.clip(rgn);
                // shapes, under the border and the layers, cut to the selection
                if let Some(s) = sel
                    && (!self.shapes.is_empty() || self.draft.is_some() || self.typing.is_some())
                {
                    let inside: Vec<Rect> =
                        dirty.iter().filter_map(|&r| intersect_rect(r, s)).collect();
                    if !inside.is_empty() {
                        let cut = region(&inside);
                        g.clip(cut);
                        // a shape away from every repainted area draws nothing: skip it
                        // (text and long strokes cost the most to lay out)
                        for shape in self.shapes.iter().chain(&self.draft).chain(&self.typing) {
                            let b = shape.bounds();
                            if inside.iter().any(|&r| intersect_rect(r, b).is_some()) {
                                shape.paint(&g, 0.0, 0.0);
                            }
                        }
                        if let Some((x, y, w, h)) = self.typing.as_ref().and_then(Shape::caret) {
                            g.fill_rect(x.round(), y.round(), w, h.round(), color);
                        }
                        g.clip(rgn);
                        let _ = DeleteObject(cut.into());
                    }
                }
                if let Some(r) = self.sel
                    && r.w > 0
                    && r.h > 0
                {
                    let stroke = self.m.stroke();
                    g.stroke_rect(
                        r.x as f32 + stroke / 2.0,
                        r.y as f32 + stroke / 2.0,
                        r.w as f32 - stroke,
                        r.h as f32 - stroke,
                        ui::BORDER,
                        stroke,
                    );
                    if let (Some(lr), Some((_, art))) = (label_rect, &self.label_art) {
                        g.draw_image(art.bmp, lr.x, lr.y, art.w, art.h);
                    }
                }

                if self.mode.panel_ready() || matches!(self.mode, Mode::Drawing | Mode::MovingText)
                {
                    self.ensure_panel(color, tools);
                    if let Some((_, art)) = &self.panel_art {
                        let (px, py) = self.panel_pos;
                        let margin = self.m.panel_margin();
                        g.draw_image(art.bmp, px - margin, py - margin, art.w, art.h);
                    }
                    if self.mode == Mode::Palette {
                        self.ensure_palette(selected);
                        if let Some((_, art)) = &self.palette_art {
                            let (px, py) = self.palette_pos;
                            let margin = self.m.pal_margin();
                            g.draw_image(art.bmp, px - margin, py - margin, art.w, art.h);
                        }
                    }
                    if self.mode == Mode::Options {
                        self.ensure_options(tools);
                        if let Some((_, _, _, art)) = &self.options_art {
                            let (px, py) = self.options_pos;
                            let margin = self.m.panel_margin();
                            g.draw_image(art.bmp, px - margin, py - margin, art.w, art.h);
                        }
                    }
                }
                if let Some(tip) = &self.tip {
                    let r = tip.rect;
                    g.draw_image(tip.art.bmp, r.x, r.y, r.w, r.h);
                }
            }
            let _ = DeleteObject(rgn.into());
        }
        dirty
    }

    /// Areas that differ between two frames. The selection interior that both frames
    /// share is skipped: it shows the same snapshot pixels.
    fn changes(&self, a: &Shown, b: &Shown) -> Vec<Rect> {
        if a.sel == b.sel && a.label == b.label {
            return Vec::new();
        }
        let keep = match (a.sel, b.sel) {
            (Some(p), Some(q)) => intersect_rect(grow(p, -EDGE_PAD), grow(q, -EDGE_PAD)),
            _ => None,
        };
        let mut rects = Vec::new();
        let mut spans: Vec<(i32, i32)> = Vec::new();
        for y0 in (0..self.height).step_by(BAND as usize) {
            let y1 = (y0 + BAND).min(self.height);
            spans.clear();
            for s in [a, b] {
                if let Some(beam) = &s.beam {
                    let (mut lo, mut hi) = (i32::MAX, i32::MIN);
                    for y in y0..y1 {
                        if let Some((s0, s1)) = beam.span(y) {
                            lo = lo.min(s0);
                            hi = hi.max(s1);
                        }
                    }
                    add_span(&mut spans, lo, hi);
                }
                if let Some(r) = s.sel.map(|r| grow(r, EDGE_PAD))
                    && r.y < y1
                    && r.y + r.h > y0
                {
                    add_span(&mut spans, r.x, r.x + r.w);
                }
            }
            if let Some(k) = keep
                && k.y <= y0
                && k.y + k.h >= y1
            {
                cut_span(&mut spans, k.x, k.x + k.w);
            }
            for s in [a, b] {
                if let Some(r) = s.label.map(|r| grow(r, 1))
                    && r.y < y1
                    && r.y + r.h > y0
                {
                    add_span(&mut spans, r.x, r.x + r.w);
                }
            }
            merge_spans(&mut spans);
            for &(x0, x1) in &spans {
                let (x0, x1) = (x0.max(0), x1.min(self.width));
                if x0 < x1 {
                    rects.push(Rect {
                        x: x0,
                        y: y0,
                        w: x1 - x0,
                        h: y1 - y0,
                    });
                }
            }
        }
        rects
    }
}

enum Action {
    Copy,
    Save,
    Cancel,
    TogglePalette,
    Pick(usize),
    Tool(Tool),
    /// A variant in the open options popover.
    Variant(usize),
    Undo,
}

fn panel_action(index: usize) -> Option<Action> {
    if let Some(tool) = Tool::from_button(index) {
        return Some(Action::Tool(tool));
    }
    match index {
        ui::BTN_COLOR => Some(Action::TogglePalette),
        ui::BTN_UNDO => Some(Action::Undo),
        ui::BTN_SAVE => Some(Action::Save),
        ui::BTN_COPY => Some(Action::Copy),
        ui::BTN_CLOSE => Some(Action::Cancel),
        _ => None,
    }
}

/// Keeps `v..v + len` inside `lo..lo + span` (pinned to `lo` if it does not fit).
fn fit(v: i32, len: i32, lo: i32, span: i32) -> i32 {
    v.clamp(lo, (lo + span - len).max(lo))
}

/// The panel under the selection, or above it if there is no room on its monitor `screen`.
fn panel_position(sel: Rect, screen: Rect, m: Metrics) -> (i32, i32) {
    let (pw, ph) = (m.panel_w(), m.panel_h());
    let gap = m.px(6.0);
    let px = fit(sel.x + sel.w - pw, pw, screen.x, screen.w);
    let mut py = sel.y + sel.h + gap;
    if py + ph > screen.y + screen.h {
        py = sel.y - ph - gap;
    }
    (px, fit(py, ph, screen.y, screen.h))
}

/// The size label of `sel`, `size` big: above the selection, else to its left, else to
/// its right, and only when none fits on its monitor `screen`, inside its top left corner.
fn label_position(sel: Rect, (w, h): (i32, i32), screen: Rect, gap: i32) -> (i32, i32) {
    let (right, bottom) = (screen.x + screen.w, screen.y + screen.h);
    let beside_y = fit(sel.y, h, screen.y, screen.h);
    if sel.y - gap - h >= screen.y {
        (fit(sel.x, w, screen.x, screen.w), sel.y - gap - h)
    } else if sel.x - gap - w >= screen.x {
        (sel.x - gap - w, beside_y)
    } else if sel.x + sel.w + gap + w <= right {
        (sel.x + sel.w + gap, beside_y)
    } else {
        (
            fit(sel.x + gap, w, screen.x, right - screen.x),
            fit(sel.y + gap, h, screen.y, bottom - screen.y),
        )
    }
}

/// A tooltip of `size` centered on `button`, `gap` above it when `up`, else below; it
/// flips if it does not fit on the monitor `screen`.
fn tip_position(button: Rect, (w, h): (i32, i32), up: bool, gap: i32, screen: Rect) -> (i32, i32) {
    let x = fit(button.x + (button.w - w) / 2, w, screen.x, screen.w);
    let above = button.y - gap - h;
    let below = button.y + button.h + gap;
    let fits = |y: i32| y >= screen.y && y + h <= screen.y + screen.h;
    let (first, second) = if up { (above, below) } else { (below, above) };
    let y = if fits(first) || !fits(second) {
        first
    } else {
        second
    };
    (x, fit(y, h, screen.y, screen.h))
}

fn palette_position(panel: (i32, i32), sel: Rect, screen: Rect, m: Metrics) -> (i32, i32) {
    let size = (m.pal_w(), m.pal_h());
    popup_position(panel, ui::BTN_COLOR, size, m.px(6.0), sel, screen, m)
}

/// The options popover of `tool`, over its panel button like the palette.
fn options_position(
    tool: Tool,
    panel: (i32, i32),
    sel: Rect,
    screen: Rect,
    m: Metrics,
) -> (i32, i32) {
    let size = (m.opt_w(tool.variants().len()), m.panel_h());
    popup_position(panel, tool.button(), size, m.px(8.0), sel, screen, m)
}

/// A popup of `size` centered over panel button `button`, `gap` away from the panel.
fn popup_position(
    panel: (i32, i32),
    button: usize,
    (w, h): (i32, i32),
    gap: i32,
    sel: Rect,
    screen: Rect,
    m: Metrics,
) -> (i32, i32) {
    let (bx, _, bw, _) = ui::panel_button_rect(m, button);
    let center = panel.0 + bx + bw / 2;
    let x = fit(center - w / 2, w, screen.x, screen.w);

    // next to the panel, on the selection's side: above a panel under the selection
    // (bottom edges match), below a panel above it (top edges match); flips if it
    // does not fit on the monitor
    let above = panel.1 - gap - h;
    let below = panel.1 + m.panel_h() + gap;
    let (first, second) = if panel.1 + m.panel_h() <= sel.y {
        (below, above)
    } else {
        (above, below)
    };
    let fits = |y: i32| y >= screen.y && y + h <= screen.y + screen.h;
    let y = if fits(first) || !fits(second) {
        first
    } else {
        second
    };
    (x, fit(y, h, screen.y, screen.h))
}

pub struct App {
    pub cfg: Config,
    pub hwnd: HWND,
    pub overlay: Option<Overlay>,
    pub tray: Tray,
    pub tray_msg: u32,
    pub hotkey_ok: bool,
    /// The file the last tray notification announced: a click on it shows the file.
    saved: Option<std::path::PathBuf>,
    #[allow(dead_code)]
    gp: ui::GdiPlus,
}

impl App {
    pub fn new(cfg: Config, hwnd: HWND, tray: Tray, gp: ui::GdiPlus, tray_msg: u32) -> App {
        App {
            cfg,
            hwnd,
            overlay: None,
            tray,
            tray_msg,
            hotkey_ok: false,
            saved: None,
            gp,
        }
    }

    /// A tray notification; it replaces the one shown, so a click no longer opens a file.
    fn notify(&mut self, text: &str, warning: bool) {
        self.saved = None;
        tray::balloon(self.hwnd, "Luch", text, warning);
    }

    /// A click on the tray notification: after a save, Explorer shows the file.
    pub fn on_balloon_click(&mut self) {
        let Some(path) = self.saved.take() else {
            return;
        };
        let exe = wide("explorer.exe");
        let args = wide(&format!("/select,\"{}\"", path.display()));
        unsafe {
            ShellExecuteW(
                None,
                windows::core::PCWSTR::null(),
                pcw(&exe),
                pcw(&args),
                windows::core::PCWSTR::null(),
                SW_SHOWNORMAL,
            );
        }
    }

    /// The tray notification went away unclicked.
    pub fn on_balloon_gone(&mut self) {
        self.saved = None;
    }

    pub fn startup(&mut self) {
        if let Err(e) = crate::autostart::set_enabled(self.cfg.autostart) {
            log::warn(&format!("автозапуск: {e}"));
        }
        self.register_hotkey();
        log::info("Luch запущен");
    }

    pub fn register_hotkey(&mut self) -> bool {
        unsafe {
            let _ = UnregisterHotKey(Some(self.hwnd), HOTKEY_ID);
            match RegisterHotKey(
                Some(self.hwnd),
                HOTKEY_ID,
                MOD_NOREPEAT,
                VK_SNAPSHOT.0 as u32,
            ) {
                Ok(()) => {
                    self.hotkey_ok = true;
                    let _ = KillTimer(Some(self.hwnd), TIMER_HOTKEY);
                    log::info("PrtScn зарегистрирован");
                    true
                }
                Err(e) => {
                    self.hotkey_ok = false;
                    log::warn(&format!("не удалось занять PrtScn: {e}"));
                    self.notify("Printscreen занят другой программой (например, Flameshot). Закройте её — попробую снова через минуту.",
                        true,
                    );
                    SetTimer(Some(self.hwnd), TIMER_HOTKEY, 60_000, None);
                    false
                }
            }
        }
    }

    pub fn retry_hotkey(&mut self) {
        if !self.hotkey_ok {
            self.register_hotkey();
        }
    }

    pub fn on_taskbar_created(&mut self) {
        let _ = Tray::add(self.hwnd, self.tray.icon, TRAY_TIP, self.tray_msg);
        self.register_hotkey();
    }

    pub fn start_capture(&mut self) {
        if self.overlay.is_some() {
            return;
        }
        match Overlay::open(std::time::Instant::now(), self.cfg.beam) {
            Ok(mut overlay) => {
                overlay.tool = Tool::from_config(&self.cfg.tools.tool);
                let hwnd = overlay.hwnd;
                self.overlay = Some(overlay);
                unsafe {
                    let _ = ShowWindow(hwnd, SW_SHOW);
                    force_foreground(hwnd);
                }
                log::info("оверлей открыт");
            }
            Err(e) => {
                log::error(&format!("захват не удался: {e}"));
                self.notify(&format!("Не удалось захватить экран: {e}"), true);
            }
        }
    }

    fn close_overlay(&mut self) {
        if let Some(overlay) = self.overlay.take() {
            if !overlay.perf.paint_ms.is_empty() {
                log::info(&overlay.perf.report());
            }
            unsafe {
                let _ = DestroyWindow(overlay.hwnd);
            }
        }
    }

    pub fn cancel(&mut self, why: &str) {
        if self.overlay.is_some() {
            log::info(&format!("захват отменён: {why}"));
            self.close_overlay();
        }
    }

    pub fn selection(&self) -> Option<Rect> {
        let overlay = self.overlay.as_ref()?;
        match overlay.mode {
            m if m.panel_ready() => overlay.sel,
            _ => None,
        }
    }

    /// Runs `f` on the picture of the selection: the snapshot with the shapes over it.
    fn with_picture<R>(
        overlay: &Overlay,
        sel: Rect,
        f: impl FnOnce(&Frame, Rect) -> Result<R, String>,
    ) -> Result<R, String> {
        match overlay.flatten(sel)? {
            Some(dib) => {
                let frame = Frame {
                    width: dib.w,
                    height: dib.h,
                    bgra: dib.as_slice(),
                };
                f(&frame, Rect { x: 0, y: 0, ..sel })
            }
            None => {
                let frame = Frame {
                    width: overlay.base.w,
                    height: overlay.base.h,
                    bgra: overlay.base.as_slice(),
                };
                f(&frame, sel)
            }
        }
    }

    pub fn copy_selection(&mut self) {
        self.commit_text();
        let Some(overlay) = self.overlay.as_ref() else {
            return;
        };
        let Some(sel) = overlay.sel else { return };
        if sel.is_empty() {
            return;
        }
        let result = Self::with_picture(overlay, sel, crate::clipboard::copy);
        match result {
            Ok(()) => {
                log::info(&format!("скопировано {}×{}", sel.w, sel.h));
                self.close_overlay();
                if self.cfg.notify_copy {
                    self.notify("Скопировано в буфер обмена", false);
                }
            }
            Err(e) => {
                log::error(&format!("буфер обмена: {e}"));
                self.notify(&format!("Не удалось скопировать: {e}"), true);
            }
        }
    }

    pub fn save_selection(&mut self) {
        self.commit_text();
        let Some(overlay) = self.overlay.as_ref() else {
            return;
        };
        let Some(sel) = overlay.sel else { return };
        if sel.is_empty() {
            return;
        }
        let dir = if self.cfg.save_dir.trim().is_empty() {
            storage::downloads_dir()
        } else {
            self.cfg.save_path()
        };
        let prefix = &self.cfg.filename_prefix;
        let result = Self::with_picture(overlay, sel, |frame, area| {
            storage::save_png(frame, area, &dir, prefix)
        });
        match result {
            Ok(path) => {
                log::info(&format!("сохранено: {}", path.display()));
                let name = path
                    .file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_default();
                self.notify(
                    &format!("Сохранено: {name}\nНажмите, чтобы показать в папке"),
                    false,
                );
                self.saved = Some(path);
                self.close_overlay();
            }
            Err(e) => {
                log::error(&format!("сохранение: {e}"));
                self.notify(&format!("Не удалось сохранить: {e}"), true);
            }
        }
    }

    fn pick_color(&mut self, index: usize) {
        self.cfg.set_color_index(index);
        if let Err(e) = self.cfg.save() {
            log::warn(&format!("конфиг: {e}"));
        }
        let color = self.cfg.color_argb();
        if let Some(overlay) = self.overlay.as_mut() {
            overlay.mode = Mode::Selected;
            overlay.swatch_hover = None;
            // the text being typed takes the new color
            if let Some(shape) = overlay.typing.as_mut() {
                shape.set_color(color);
                overlay.marks.push(shape.bounds());
            }
            overlay.mark_ui();
        }
    }

    /// Ends typing: the text becomes a shape.
    fn commit_text(&mut self) {
        if let Some(overlay) = self.overlay.as_mut() {
            overlay.commit_text();
        }
    }

    /// Text typed into the overlay (WM_CHAR), one UTF-16 unit.
    pub fn on_char(&mut self, unit: u16) {
        if let Some(overlay) = self.overlay.as_mut()
            && matches!(overlay.mode, Mode::Selected | Mode::Palette)
        {
            overlay.type_unit(unit);
        }
    }

    fn is_typing(&self) -> bool {
        self.overlay.as_ref().is_some_and(|o| o.typing.is_some())
    }

    pub fn toggle_palette(&mut self) {
        let Some(overlay) = self.overlay.as_mut() else {
            return;
        };
        match overlay.mode {
            Mode::Palette => overlay.mode = Mode::Selected,
            Mode::Selected | Mode::Options => {
                overlay.mode = Mode::Palette;
                overlay.option_hover = None;
                overlay.swatch_hover = None;
                if let Some(sel) = overlay.sel {
                    let screen = overlay.screen_of(sel);
                    overlay.palette_pos =
                        palette_position(overlay.panel_pos, sel, screen, overlay.m);
                }
            }
            _ => {}
        }
        overlay.mark_ui();
    }

    /// Opens the options popover of `tool`, or closes it if it is already open.
    fn toggle_options(&mut self, tool: Tool) {
        let Some(overlay) = self.overlay.as_mut() else {
            return;
        };
        if overlay.mode == Mode::Options && overlay.options_tool == tool {
            overlay.close_popup();
            return;
        }
        let Some(sel) = overlay.sel else { return };
        // the old popover (or palette) area is repainted away
        overlay.mark_ui();
        let screen = overlay.screen_of(sel);
        overlay.mode = Mode::Options;
        overlay.options_tool = tool;
        overlay.options_pos = options_position(tool, overlay.panel_pos, sel, screen, overlay.m);
        overlay.swatch_hover = None;
        overlay.option_hover = None;
        overlay.hover = None;
        overlay.mark_ui();
    }

    /// Applies a variant of the open popover's tool, remembers it and takes the tool.
    fn pick_variant(&mut self, index: usize) {
        let Some(overlay) = self.overlay.as_mut() else {
            return;
        };
        let tool = overlay.options_tool;
        if let Some(variant) = tool.variants().get(index) {
            variant.apply(&mut self.cfg.tools);
            self.cfg.tools.tool = tool.config_name().into();
            if let Err(e) = self.cfg.save() {
                log::warn(&format!("конфиг: {e}"));
            }
            log::info(&format!("{tool:?}: вариант {variant:?}"));
            // the text being typed takes the new size at once
            if let Variant::Text(size) = *variant
                && let Some(shape) = overlay.typing.as_mut()
            {
                overlay.marks.push(shape.bounds());
                shape.set_text_size(overlay.m.f(draw::text_size(size)));
                overlay.marks.push(shape.bounds());
            }
        }
        overlay.tool = Some(tool);
        overlay.close_popup();
    }

    /// Selects the tool, or puts it down if it is already selected.
    fn toggle_tool(&mut self, tool: Tool) {
        let Some(overlay) = self.overlay.as_mut() else {
            return;
        };
        overlay.commit_text();
        overlay.tool = (overlay.tool != Some(tool)).then_some(tool);
        overlay.mark_ui();
        // the next capture starts with the same tool, or with none
        self.cfg.tools.tool = overlay.tool.map_or("", Tool::config_name).into();
        if let Err(e) = self.cfg.save() {
            log::warn(&format!("конфиг: {e}"));
        }
    }

    /// Removes the last shape (the "undo" button, Ctrl+Z).
    pub fn undo(&mut self) {
        if let Some(overlay) = self.overlay.as_mut()
            && overlay.mode.panel_ready()
            && overlay.undo()
        {
            log::info("рисование: отменена последняя фигура");
        }
    }

    /// A hand over active buttons and swatches, a crosshair where the tool draws (an
    /// I-beam for text), resize arrows on the selection edges, a move cursor inside the
    /// selection, an arrow everywhere else.
    pub fn cursor_at(&self, x: i32, y: i32) -> Cursor {
        let Some(overlay) = self.overlay.as_ref() else {
            return Cursor::Arrow;
        };
        match overlay.mode {
            Mode::Moving | Mode::MovingText => Cursor::Move,
            Mode::Resizing => overlay.edges.cursor(),
            Mode::Drawing => Cursor::Cross,
            Mode::Selected | Mode::Palette | Mode::Options => {
                if overlay.hit_palette(x, y).is_some() || overlay.hit_options(x, y).is_some() {
                    return Cursor::Hand;
                }
                if let Some(index) = overlay.hit_panel(x, y) {
                    let active = match index {
                        ui::BTN_UNDO => !overlay.shapes.is_empty() || overlay.typing.is_some(),
                        i => i < ui::PANEL_BUTTONS,
                    };
                    return if active { Cursor::Hand } else { Cursor::Arrow };
                }
                if overlay.on_ui(x, y) {
                    return Cursor::Arrow;
                }
                // the text being typed is dragged by itself
                if overlay.mode == Mode::Selected && overlay.on_typing(x, y) {
                    return Cursor::Move;
                }
                if overlay.mode == Mode::Selected
                    && let Some(tool) = overlay.tool
                    && overlay.sel.is_some_and(|s| contains(s, x, y))
                {
                    return if tool == Tool::Text {
                        Cursor::Text
                    } else {
                        Cursor::Cross
                    };
                }
                if let Some(edges) = overlay.edges_at(x, y) {
                    return edges.cursor();
                }
                match overlay.sel {
                    Some(sel) if contains(sel, x, y) => Cursor::Move,
                    _ => Cursor::Arrow,
                }
            }
            Mode::Armed | Mode::Selecting => Cursor::Arrow,
        }
    }

    pub fn on_mouse_move(&mut self, x: i32, y: i32) {
        let Some(overlay) = self.overlay.as_mut() else {
            return;
        };
        match overlay.mode {
            Mode::Selecting => overlay.update_select(x, y),
            Mode::Moving => overlay.update_move(x, y),
            Mode::Resizing => overlay.update_resize(x, y),
            Mode::Drawing => overlay.update_draw(x, y),
            Mode::MovingText => overlay.update_move_text(x, y),
            Mode::Selected => {
                let hover = overlay.hit_panel(x, y);
                if hover != overlay.hover {
                    overlay.hover = hover;
                    overlay.mark_ui();
                }
            }
            Mode::Palette => {
                let hover = overlay.hit_palette(x, y);
                if hover != overlay.swatch_hover {
                    overlay.swatch_hover = hover;
                    overlay.palette_art = None;
                    overlay.mark_ui();
                }
            }
            Mode::Options => {
                let hover = overlay.hit_options(x, y);
                if hover != overlay.option_hover {
                    overlay.option_hover = hover;
                    overlay.mark_ui();
                }
            }
            Mode::Armed => {}
        }
        overlay.sync_tip();
    }

    pub fn on_lbutton_down(&mut self, x: i32, y: i32) {
        let color = self.cfg.color_argb();
        let action = {
            let Some(overlay) = self.overlay.as_mut() else {
                return;
            };
            overlay.drop_tip();
            if matches!(overlay.mode, Mode::Palette | Mode::Options) {
                if let Some(index) = overlay.hit_palette(x, y) {
                    Some(Action::Pick(index))
                } else if let Some(index) = overlay.hit_options(x, y) {
                    Some(Action::Variant(index))
                } else if let Some(index) = overlay.hit_panel(x, y) {
                    // click on the panel: the popup closes, the button fires.
                    // a repeated click on the swatch only closes the palette.
                    let palette = overlay.mode == Mode::Palette;
                    overlay.close_popup();
                    if palette && index == ui::BTN_COLOR {
                        None
                    } else {
                        panel_action(index)
                    }
                } else {
                    // a click outside the popup closes it; no selection starts,
                    // but a press on the selection moves or resizes it
                    overlay.swatch_hover = None;
                    overlay.option_hover = None;
                    if overlay.on_ui(x, y) || !overlay.grab_selection(x, y) {
                        overlay.close_popup();
                    }
                    None
                }
            } else if overlay.mode == Mode::Selected {
                match overlay.hit_panel(x, y).and_then(panel_action) {
                    Some(a) => Some(a),
                    None if overlay.on_ui(x, y) => None,
                    None if overlay.on_typing(x, y) => {
                        overlay.begin_move_text(x, y);
                        None
                    }
                    None => {
                        // with a tool, the inside of the selection is for drawing and a
                        // press outside it starts no new selection, so the shapes stay;
                        // the edges still resize it from outside
                        match overlay.tool {
                            Some(tool) if overlay.sel.is_some_and(|s| contains(s, x, y)) => {
                                overlay.begin_draw(x, y, tool, color, &self.cfg.tools);
                            }
                            Some(_) => {
                                overlay.grab_selection(x, y);
                            }
                            None => {
                                if !overlay.grab_selection(x, y) {
                                    overlay.begin_select(x, y);
                                }
                            }
                        }
                        None
                    }
                }
            } else {
                overlay.begin_select(x, y);
                None
            }
        };

        match action {
            Some(Action::Copy) => self.copy_selection(),
            Some(Action::Save) => self.save_selection(),
            Some(Action::Cancel) => self.cancel("кнопка закрыть"),
            Some(Action::TogglePalette) => self.toggle_palette(),
            Some(Action::Pick(index)) => self.pick_color(index),
            Some(Action::Tool(tool)) => self.toggle_tool(tool),
            Some(Action::Variant(index)) => self.pick_variant(index),
            Some(Action::Undo) => self.undo(),
            None => {}
        }
    }

    pub fn on_lbutton_up(&mut self, _x: i32, _y: i32) {
        if let Some(overlay) = self.overlay.as_mut()
            && overlay.mode == Mode::Drawing
        {
            unsafe {
                let _ = ReleaseCapture();
            }
            overlay.end_draw();
            return;
        }
        if let Some(overlay) = self.overlay.as_mut()
            && overlay.mode == Mode::MovingText
        {
            unsafe {
                let _ = ReleaseCapture();
            }
            overlay.mode = Mode::Selected;
            overlay.mark_ui();
            return;
        }
        let mut cancel = false;
        if let Some(overlay) = self.overlay.as_mut()
            && matches!(
                overlay.mode,
                Mode::Selecting | Mode::Moving | Mode::Resizing
            )
        {
            unsafe {
                let _ = ReleaseCapture();
            }
            // a resize that squeezes the selection below the minimum is undone, not a cancel
            if overlay.mode == Mode::Resizing && overlay.sel.is_none_or(|s| s.is_empty()) {
                overlay.sel = Some(overlay.resize_from);
                overlay.invalidate();
            }
            match overlay.sel {
                Some(sel) if !sel.is_empty() => {
                    overlay.mode = Mode::Selected;
                    overlay.hover = None;
                    let screen = overlay.screen_of(sel);
                    overlay.panel_pos = panel_position(sel, screen, overlay.m);
                    overlay.palette_pos =
                        palette_position(overlay.panel_pos, sel, screen, overlay.m);
                    overlay.panel_art = None;
                    overlay.mark_ui();
                    log::info(&format!("выделено {}×{}", sel.w, sel.h));
                }
                _ => cancel = true,
            }
        }
        if cancel {
            self.cancel("слишком маленькое выделение");
        }
    }

    /// A right click on a tool's panel button opens its options; with a popup open, a
    /// right click elsewhere closes it; otherwise it cancels the capture.
    pub fn on_right_click(&mut self, x: i32, y: i32) {
        if let Some(overlay) = self.overlay.as_mut() {
            overlay.drop_tip();
        }
        if let Some(overlay) = self.overlay.as_mut()
            && overlay.mode.panel_ready()
        {
            if let Some(index) = overlay.hit_panel(x, y) {
                if let Some(tool) = Tool::from_button(index)
                    && !tool.variants().is_empty()
                {
                    self.toggle_options(tool);
                }
                return;
            }
            if overlay.mode != Mode::Selected {
                overlay.close_popup();
                return;
            }
        }
        self.cancel("правый клик");
    }

    pub fn on_key(&mut self, vk: u32) {
        if let Some(overlay) = self.overlay.as_mut() {
            overlay.drop_tip();
        }
        let ctrl = unsafe { GetKeyState(VK_CONTROL.0 as i32) } < 0;
        // while typing, Enter and the digits are text (WM_CHAR); Ctrl+Enter still copies
        let typing = self.is_typing();
        match vk {
            v if v == VK_ESCAPE.0 as u32 => {
                // an open popup closes first, the text being typed stays
                if let Some(overlay) = self.overlay.as_mut()
                    && matches!(overlay.mode, Mode::Palette | Mode::Options)
                {
                    overlay.close_popup();
                } else if typing {
                    self.commit_text();
                } else {
                    self.cancel("Esc");
                }
            }
            _ if typing && !ctrl => {}
            v if v == VK_RETURN.0 as u32 => {
                if self.selection().map(|r| !r.is_empty()).unwrap_or(false) {
                    self.copy_selection();
                }
            }
            v if v == b'S' as u32 && ctrl => self.save_selection(),
            v if v == b'Z' as u32 && ctrl => self.undo(),
            0x31..=0x39 => {
                let index = (vk - 0x31) as usize;
                self.pick_color(index);
            }
            0x30 => self.pick_color(9),
            _ => {}
        }
    }

    pub fn paint(&mut self, hwnd: HWND) {
        let started = std::time::Instant::now();
        let color = self.cfg.color_argb();
        let selected = self.cfg.color_index();
        let Some(overlay) = self.overlay.as_mut() else {
            return;
        };
        let dirty = overlay.compose(color, selected, &self.cfg.tools);
        let mut drawn = 0u64;
        unsafe {
            let mut paint = PAINTSTRUCT::default();
            let dc = BeginPaint(hwnd, &mut paint);
            // the back buffer always holds the whole frame: copy what changed, or what
            // the system asks for when nothing did
            let rc = paint.rcPaint;
            let area = if dirty.is_empty() {
                Rect {
                    x: rc.left,
                    y: rc.top,
                    w: rc.right - rc.left,
                    h: rc.bottom - rc.top,
                }
            } else {
                let rgn = region(&dirty);
                SelectClipRgn(dc, Some(rgn));
                let _ = DeleteObject(rgn.into());
                drawn = dirty.iter().map(|r| r.w as u64 * r.h as u64).sum();
                bounds(&dirty).unwrap_or_default()
            };
            let _ = BitBlt(
                dc,
                area.x,
                area.y,
                area.w,
                area.h,
                Some(overlay.back.hdc),
                area.x,
                area.y,
                SRCCOPY,
            );
            let _ = EndPaint(hwnd, &paint);
        }
        let perf = &mut overlay.perf;
        perf.paint_ms.push(ms_since(started));
        if matches!(
            overlay.mode,
            Mode::Selecting | Mode::Moving | Mode::Resizing | Mode::Drawing | Mode::MovingText
        ) {
            let now = std::time::Instant::now();
            if let Some(last) = perf.last_drag_paint {
                perf.drag_gap_ms.push((now - last).as_secs_f32() * 1000.0);
                perf.drag_px += drawn;
            }
            perf.last_drag_paint = Some(now);
        } else {
            perf.last_drag_paint = None;
        }
        if perf.shown_ms.is_none() {
            let shown = ms_since(perf.started);
            perf.shown_ms = Some(shown);
            log::info(&format!(
                "оверлей показан за {shown:.1} мс (снимок {:.1} мс)",
                perf.grab_ms
            ));
        }
    }

    pub fn open_save_dir(&self) {
        let dir = if self.cfg.save_dir.trim().is_empty() {
            storage::downloads_dir()
        } else {
            self.cfg.save_path()
        };
        let _ = std::fs::create_dir_all(&dir);
        let op = wide("open");
        let path = wide(&dir.to_string_lossy());
        unsafe {
            ShellExecuteW(
                None,
                pcw(&op),
                pcw(&path),
                windows::core::PCWSTR::null(),
                windows::core::PCWSTR::null(),
                SW_SHOWNORMAL,
            );
        }
    }

    pub fn toggle_autostart(&mut self) {
        let want = !crate::autostart::is_enabled();
        match crate::autostart::set_enabled(want) {
            Ok(()) => {
                self.cfg.autostart = want;
                if let Err(e) = self.cfg.save() {
                    log::warn(&format!("конфиг: {e}"));
                }
                let text = if want {
                    "Автозапуск включён"
                } else {
                    "Автозапуск выключен"
                };
                log::info(text);
                self.notify(text, false);
            }
            Err(e) => {
                log::error(&format!("автозапуск: {e}"));
                self.notify(&format!("Автозапуск: {e}"), true);
            }
        }
    }

    /// Turns the beam on or off; applies from the next capture.
    pub fn toggle_beam(&mut self) {
        self.cfg.beam = !self.cfg.beam;
        if let Err(e) = self.cfg.save() {
            log::warn(&format!("конфиг: {e}"));
        }
        log::info(if self.cfg.beam {
            "луч включён"
        } else {
            "луч выключен"
        });
    }

    /// Turns the notification after a copy on or off.
    pub fn toggle_notify_copy(&mut self) {
        self.cfg.notify_copy = !self.cfg.notify_copy;
        if let Err(e) = self.cfg.save() {
            log::warn(&format!("конфиг: {e}"));
        }
        log::info(if self.cfg.notify_copy {
            "уведомление о копировании включено"
        } else {
            "уведомление о копировании выключено"
        });
    }

    /// The overlay's tooltip timer fired.
    pub fn on_tip_timer(&mut self) {
        if let Some(overlay) = self.overlay.as_mut() {
            overlay.on_tip_timer();
        }
    }

    pub fn shutdown(&mut self) {
        unsafe {
            let _ = UnregisterHotKey(Some(self.hwnd), HOTKEY_ID);
        }
        self.close_overlay();
        self.tray.remove();
        log::info("выход");
    }
}

impl Drop for App {
    fn drop(&mut self) {
        // Buffers and GDI+ objects must be dropped before GDI+ is shut down.
        self.overlay = None;
    }
}

/// Takes focus from the current window: without it, keys go to the previous app
/// and the taskbar stays on top of the overlay. The system blocks focus changes without
/// fresh user input, so we briefly "press" Alt — that is an allowed workaround.
unsafe fn force_foreground(hwnd: HWND) {
    use windows::Win32::System::Threading::{AttachThreadInput, GetCurrentThreadId};
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        KEYBD_EVENT_FLAGS, KEYEVENTF_KEYUP, VK_MENU, keybd_event,
    };

    if GetForegroundWindow() == hwnd {
        let _ = SetFocus(Some(hwnd));
        return;
    }

    let me = GetCurrentThreadId();
    let fg_thread = GetWindowThreadProcessId(GetForegroundWindow(), None);
    if fg_thread != 0 && fg_thread != me {
        let _ = AttachThreadInput(me, fg_thread, true);
        let _ = SetForegroundWindow(hwnd);
        let _ = AttachThreadInput(me, fg_thread, false);
    } else {
        let _ = SetForegroundWindow(hwnd);
    }

    if GetForegroundWindow() != hwnd {
        keybd_event(VK_MENU.0 as u8, 0, KEYBD_EVENT_FLAGS(0), 0);
        let _ = SetForegroundWindow(hwnd);
        keybd_event(VK_MENU.0 as u8, 0, KEYEVENTF_KEYUP, 0);
    }

    let _ = BringWindowToTop(hwnd);
    let _ = SetActiveWindow(hwnd);
    let _ = SetFocus(Some(hwnd));
}

fn create_overlay_window(x: i32, y: i32, w: i32, h: i32) -> Result<HWND, String> {
    unsafe {
        let hinst = GetModuleHandleW(None).map_err(|e| format!("GetModuleHandleW: {e}"))?;
        let class = wide(OVERLAY_CLASS);
        let title = wide("Luch");
        CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
            pcw(&class),
            pcw(&title),
            WS_POPUP,
            x,
            y,
            w,
            h,
            None,
            None,
            Some(HINSTANCE(hinst.0)),
            None,
        )
        .map_err(|e| format!("CreateWindowExW: {e}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SEL: Rect = Rect {
        x: 100,
        y: 100,
        w: 200,
        h: 100,
    };

    #[test]
    fn edges_and_corners_are_grabbed_on_both_sides() {
        let e = |x, y| edges_at(SEL, x, y, 6);
        // inside and far outside: no edge
        assert_eq!(e(200, 150), None);
        assert_eq!(e(90, 150), None);
        // left edge just outside and just inside
        let left = Some(Edges {
            left: true,
            ..Edges::default()
        });
        assert_eq!(e(95, 150), left);
        assert_eq!(e(105, 150), left);
        // bottom right corner
        let corner = Edges {
            right: true,
            bottom: true,
            ..Edges::default()
        };
        assert_eq!(e(302, 203), Some(corner));
        assert_eq!(corner.cursor(), Cursor::SizeNWSE);
        assert_eq!(e(298, 100).map(Edges::cursor), Some(Cursor::SizeNESW));
        assert_eq!(e(200, 99).map(Edges::cursor), Some(Cursor::SizeNS));
    }

    #[test]
    fn small_selection_keeps_its_middle_for_moving() {
        let sel = Rect {
            x: 10,
            y: 10,
            w: 12,
            h: 12,
        };
        assert_eq!(edges_at(sel, 16, 16, 6), None);
        assert!(edges_at(sel, 10, 16, 6).is_some());
        assert!(edges_at(sel, 21, 16, 6).is_some());
    }

    #[test]
    fn resize_moves_only_the_grabbed_edges() {
        let right = Edges {
            right: true,
            ..Edges::default()
        };
        assert_eq!(
            resized(SEL, right, 50, 30, 1000, 1000),
            Rect { w: 250, ..SEL }
        );
        let top_left = Edges {
            left: true,
            top: true,
            ..Edges::default()
        };
        assert_eq!(
            resized(SEL, top_left, -20, 10, 1000, 1000),
            Rect {
                x: 80,
                y: 110,
                w: 220,
                h: 90
            }
        );
    }

    #[test]
    fn resize_flips_past_the_opposite_edge_and_stays_on_screen() {
        let left = Edges {
            left: true,
            ..Edges::default()
        };
        // the left edge dragged 50 px past the right one
        assert_eq!(
            resized(SEL, left, 250, 0, 1000, 1000),
            Rect {
                x: 300,
                y: 100,
                w: 50,
                h: 100
            }
        );
        let bottom = Edges {
            bottom: true,
            ..Edges::default()
        };
        assert_eq!(
            resized(SEL, bottom, 0, 5000, 1000, 600),
            Rect { h: 500, ..SEL }
        );
    }

    #[test]
    fn panel_stays_on_the_selection_monitor() {
        let m = Metrics::new(144);
        // the right monitor is shorter than the overlay: 1920 x 1080 at (2520, 0)
        let screen = Rect {
            x: 2520,
            y: 0,
            w: 1920,
            h: 1080,
        };
        // a selection down to the monitor's bottom edge: the panel goes above it
        let sel = Rect {
            x: 2600,
            y: 600,
            w: 400,
            h: 470,
        };
        let (px, py) = panel_position(sel, screen, m);
        assert!(px >= screen.x && px + m.panel_w() <= screen.x + screen.w);
        assert!(py + m.panel_h() <= sel.y);
        let (ax, ay) = palette_position((px, py), sel, screen, m);
        assert!(ax >= screen.x && ay + m.pal_h() <= screen.y + screen.h);
        // the palette hangs right under the panel, its top on the selection's top
        assert_eq!(ay, sel.y);
    }

    #[test]
    fn size_label_goes_above_then_left_then_right_then_inside() {
        // a monitor right of the primary one
        let screen = Rect {
            x: 1920,
            y: 0,
            w: 1920,
            h: 1080,
        };
        let (size, gap) = ((80, 24), 6);
        let sel = |x, y, w, h| Rect { x, y, w, h };
        // room above
        let r = sel(2200, 300, 400, 200);
        assert_eq!(label_position(r, size, screen, gap), (2200, 300 - 6 - 24));
        // at the top edge: to the left, its top on the selection's top
        let r = sel(2200, 0, 400, 200);
        assert_eq!(label_position(r, size, screen, gap), (2200 - 6 - 80, 0));
        // at the top left corner: to the right
        let r = sel(1920, 10, 400, 200);
        assert_eq!(label_position(r, size, screen, gap), (1920 + 400 + 6, 10));
        // the whole monitor: inside the top left corner
        assert_eq!(label_position(screen, size, screen, gap), (1920 + 6, 6));
        // the label beside a selection that sticks out below stays on the monitor
        let r = sel(2200, 5, 400, 1075);
        let (_, y) = label_position(r, size, screen, gap);
        assert!(y >= 0 && y + 24 <= 1080);
    }

    #[test]
    fn tooltip_hangs_away_and_flips_at_the_edge() {
        let screen = Rect {
            x: 0,
            y: 0,
            w: 1920,
            h: 1080,
        };
        let button = Rect {
            x: 100,
            y: 500,
            w: 30,
            h: 30,
        };
        // centered on the button, on the asked side
        assert_eq!(tip_position(button, (60, 20), false, 8, screen), (85, 538));
        assert_eq!(tip_position(button, (60, 20), true, 8, screen), (85, 472));
        // no room below: above; pinned to the screen's left edge
        let low = Rect {
            x: 0,
            y: 1050,
            ..button
        };
        assert_eq!(tip_position(low, (60, 20), false, 8, screen), (0, 1022));
    }

    #[test]
    fn palette_sits_next_to_the_panel() {
        let m = Metrics::new(96);
        let screen = Rect {
            x: 0,
            y: 0,
            w: 1920,
            h: 1080,
        };
        let gap = m.px(6.0);

        // panel under the selection: the palette above the panel
        let sel = Rect {
            x: 400,
            y: 200,
            w: 600,
            h: 400,
        };
        let (px, py) = panel_position(sel, screen, m);
        let (_, ay) = palette_position((px, py), sel, screen, m);
        assert_eq!(ay + m.pal_h(), sel.y + sel.h);
        assert_eq!(ay + m.pal_h() + gap, py);

        // full-screen selection: the panel is pinned to the top inside it, the palette below
        let (px, py) = panel_position(screen, screen, m);
        assert_eq!(py, screen.y);
        let (_, ay) = palette_position((px, py), screen, screen, m);
        assert_eq!(ay, py + m.panel_h() + gap);
    }

    #[test]
    fn panel_and_palette_fit_at_the_screen_edges() {
        // a small screen at 150%: the 11-button panel is far wider than a small selection
        let m = Metrics::new(144);
        let screen = Rect {
            x: 1280,
            y: 0,
            w: 1024,
            h: 768,
        };
        let (bx, _, bw, _) = ui::panel_button_rect(m, ui::BTN_COLOR);
        for x in [screen.x, screen.x + screen.w - 40] {
            let sel = Rect {
                x,
                y: 100,
                w: 40,
                h: 40,
            };
            let (px, py) = panel_position(sel, screen, m);
            assert!(
                px >= screen.x && px + m.panel_w() <= screen.x + screen.w,
                "{x}"
            );
            let (ax, ay) = palette_position((px, py), sel, screen, m);
            assert!(
                ax >= screen.x && ax + m.pal_w() <= screen.x + screen.w,
                "{x}"
            );
            assert!(ay + m.pal_h() <= py, "{x}: the palette above the panel");
            // the palette is over the color button, unless the screen edge pushes it
            let swatch = px + bx + bw / 2;
            assert!(ax <= swatch && swatch <= ax + m.pal_w(), "{x}");
        }
        assert!(matches!(
            panel_action(ui::BTN_COLOR),
            Some(Action::TogglePalette)
        ));
        assert!(matches!(panel_action(ui::BTN_CLOSE), Some(Action::Cancel)));
        assert!(panel_action(ui::PANEL_BUTTONS).is_none());
    }

    #[test]
    fn tool_options_hang_over_their_button() {
        let screen = Rect {
            x: -1920,
            y: 0,
            w: 1920,
            h: 1080,
        };
        let tool = Tool::Arrow;
        for dpi in [96, 144] {
            let m = Metrics::new(dpi);
            let (w, h, gap) = (m.opt_w(tool.variants().len()), m.panel_h(), m.px(8.0));
            let (bx, _, bw, _) = ui::panel_button_rect(m, tool.button());
            let center = |x: i32| x + w / 2;

            // panel under the selection: the popover above it, centered on the button
            let sel = Rect {
                x: -1400,
                y: 300,
                w: 700,
                h: 400,
            };
            let (px, py) = panel_position(sel, screen, m);
            let (ox, oy) = options_position(tool, (px, py), sel, screen, m);
            assert_eq!(oy + h + gap, py);
            assert!((center(ox) - (px + bx + bw / 2)).abs() <= 1);

            // selection down to the screen's bottom: the panel above it, the popover
            // below the panel, inside the selection
            let sel = Rect { h: 780, ..sel };
            let (px, py) = panel_position(sel, screen, m);
            assert!(py + m.panel_h() <= sel.y);
            let (_, oy) = options_position(tool, (px, py), sel, screen, m);
            assert_eq!(oy, py + m.panel_h() + gap);

            // full-screen selection: the panel pinned to the top, the popover below it
            let (px, py) = panel_position(screen, screen, m);
            let (_, oy) = options_position(tool, (px, py), screen, screen, m);
            assert_eq!(oy, py + m.panel_h() + gap);

            // a selection at the left edge: the popover stays on the monitor
            let sel = Rect {
                x: screen.x,
                y: 300,
                w: 120,
                h: 200,
            };
            let (px, py) = panel_position(sel, screen, m);
            let (ox, _) = options_position(tool, (px, py), sel, screen, m);
            assert!(ox >= screen.x && ox + w <= screen.x + screen.w);
        }
    }
}
