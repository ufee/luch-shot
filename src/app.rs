use std::cell::{Cell, RefCell};

use windows::Win32::Foundation::{HINSTANCE, HWND};
use windows::Win32::Graphics::Gdi::{
    AlphaBlend, BeginPaint, BitBlt, EndPaint, InvalidateRect, BLENDFUNCTION, PAINTSTRUCT, SRCCOPY,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, RegisterHotKey, ReleaseCapture, SetActiveWindow, SetCapture, SetFocus,
    UnregisterHotKey,
    MOD_NOREPEAT, VK_CONTROL, VK_ESCAPE, VK_RETURN, VK_SNAPSHOT,
};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::{
    BringWindowToTop, CreateWindowExW, DestroyWindow, GetForegroundWindow, GetWindowThreadProcessId,
    KillTimer, SetForegroundWindow, SetTimer, ShowWindow, SW_SHOW,
    SW_SHOWNORMAL, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};

use crate::capture::{self, Frame, Rect};
use crate::config::Config;
use crate::log;
use crate::storage;
use crate::tray::{self, Tray};
use windows::Win32::UI::HiDpi::GetDpiForSystem;
use crate::ui::{self, Art, Icons, Metrics};
use crate::winutil::{pcw, wide, Dib};

pub const OVERLAY_CLASS: &str = "LuchOverlay";
pub const MAIN_CLASS: &str = "LuchMain";
pub const HOTKEY_ID: i32 = 1;
pub const TIMER_HOTKEY: usize = 1;
pub const TRAY_TIP: &str = "Luch — PrtScn: захват области";

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
    static BUSY: Cell<bool> = const { Cell::new(false) };
}

pub fn set_app(app: App) {
    APP.with(|slot| *slot.borrow_mut() = Some(app));
}

/// Доступ к состоянию приложения из оконных процедур.
/// Повторный вход (окно шлёт сообщение во время нашего же Win32-вызова) отбрасывается.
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
    Selected,
    Palette,
}

/// Световой луч: готовая полупрозрачная картинка (premultiplied ARGB) и её место на экране.
pub struct BeamLayer {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    pub dib: Dib,
}

// BGRA: тёплый свет RGB(255, 250, 240)
const BEAM_WARM: [f32; 3] = [240.0, 250.0, 255.0];
const BEAM_STRENGTH: f32 = 0.24;
const BEAM_REVEAL: f32 = 0.50;
const BEAM_SOFT: f32 = 0.45;

fn union_rect(a: Option<Rect>, b: Option<Rect>) -> Option<Rect> {
    match (a, b) {
        (Some(a), Some(b)) => {
            let x = a.x.min(b.x);
            let y = a.y.min(b.y);
            let right = (a.x + a.w).max(b.x + b.w);
            let bottom = (a.y + a.h).max(b.y + b.h);
            Some(Rect {
                x,
                y,
                w: right - x,
                h: bottom - y,
            })
        }
        (Some(a), None) => Some(a),
        (None, Some(b)) => Some(b),
        (None, None) => None,
    }
}

fn expand_rect(r: Option<Rect>) -> Option<Rect> {
    r.map(|r| Rect {
        x: r.x - 4,
        y: r.y - 4,
        w: r.w + 8,
        h: r.h + 8,
    })
}

fn intersect_rect(a: Rect, b: Rect) -> Option<Rect> {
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

fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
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
    pub m: Metrics,
    pub beam: Option<BeamLayer>,
    beam_sel: Option<Rect>,
    beam_at: Option<std::time::Instant>,
    beam_dirty: bool,
    dim_bg: Dib,
    prev_sel: Option<Rect>,
    prev_label: Option<Rect>,
    prev_beam: Option<Rect>,
    prev_mode: Mode,
    paint_max_ms: f32,
    panel_art: Option<(Option<usize>, u32, Art)>,
    palette_art: Option<(usize, Art)>,
    label_art: Option<(String, Art)>,
}

impl Overlay {
    fn open() -> Result<Overlay, String> {
        let (pixels, width, height) = capture::grab()?;
        let (vx, vy, _, _) = crate::winutil::screen_bounds();

        let mut base = Dib::new(width, height).ok_or("не удалось создать буфер снимка")?;
        base.set_pixels(&pixels);
        drop(pixels);

        let back = Dib::new(width, height).ok_or("не удалось создать буфер отрисовки")?;
        let mut dim = Dib::new(1, 1).ok_or("не удалось создать затемнение")?;
        // rgba(6, 8, 14) в BGRA
        dim.set_pixels(&[14, 8, 6, 255]);

        // готовый затемнённый фон: перерисовываем только изменившиеся области
        let dim_bg = Dib::new(width, height).ok_or("не удалось создать фон затемнения")?;
        unsafe {
            let _ = BitBlt(dim_bg.hdc, 0, 0, width, height, Some(base.hdc), 0, 0, SRCCOPY);
            let blend = BLENDFUNCTION {
                BlendOp: 0,
                BlendFlags: 0,
                SourceConstantAlpha: 158,
                AlphaFormat: 0,
            };
            let _ = AlphaBlend(
                dim_bg.hdc,
                0,
                0,
                width,
                height,
                dim.hdc,
                0,
                0,
                1,
                1,
                blend,
            );
        }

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
            m: Metrics::new(dpi),
            beam: None,
            beam_sel: None,
            beam_at: None,
            beam_dirty: false,
            dim_bg,
            prev_sel: None,
            prev_label: None,
            prev_beam: None,
            prev_mode: Mode::Armed,
            paint_max_ms: 0.0,
            panel_art: None,
            palette_art: None,
            label_art: None,
        })
    }

    fn invalidate(&self) {
        unsafe {
            let _ = InvalidateRect(Some(self.hwnd), None, false);
        }
    }

    fn begin_select(&mut self, x: i32, y: i32) {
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
        let r = Rect::from_points(self.anchor.0, self.anchor.1, x, y).clamp(self.width, self.height);
        self.sel = Some(r);
        self.maybe_rebuild_beam(false);
        self.invalidate();
    }

    /// Пересчёт луча ограничен по частоте: при быстрой протяжке он обновляется не чаще
    /// ~20 раз в секунду, на отпускании кнопки — всегда точно.
    fn maybe_rebuild_beam(&mut self, force: bool) {
        let sel = match self.sel {
            Some(sel) if sel.w >= 4 && sel.h >= 4 => sel,
            _ => {
                self.beam = None;
                self.beam_sel = None;
                self.beam_dirty = true;
                return;
            }
        };
        if !force {
            if self.beam_sel == Some(sel) {
                return;
            }
            if let Some(at) = self.beam_at {
                if at.elapsed().as_millis() < 45 {
                    return;
                }
            }
        }
        self.rebuild_beam();
        self.beam_dirty = true;
        self.beam_sel = Some(sel);
        self.beam_at = Some(std::time::Instant::now());
    }

    fn rebuild_beam(&mut self) {
        let sel = match self.sel {
            Some(sel) if sel.w >= 4 && sel.h >= 4 => sel,
            _ => {
                self.beam = None;
                return;
            }
        };
        let Some(img) = build_beam(self.base.as_slice(), self.width, self.height, sel, self.m)
        else {
            self.beam = None;
            return;
        };
        let Some(mut dib) = Dib::new(img.w, img.h) else {
            self.beam = None;
            return;
        };
        dib.set_pixels(&img.bgra);
        self.beam = Some(BeamLayer {
            x: img.x,
            y: img.y,
            w: img.w,
            h: img.h,
            dib,
        });
    }

    fn hit_panel(&self, x: i32, y: i32) -> Option<usize> {
        if !matches!(self.mode, Mode::Selected | Mode::Palette) {
            return None;
        }
        let (px, py) = self.panel_pos;
        if x < px || y < py || x >= px + self.m.panel_w() || y >= py + self.m.panel_h() {
            return None;
        }
        let (lx, ly) = (x - px, y - py);
        for i in 0..9 {
            let (bx, by, bw, bh) = ui::panel_button_rect(self.m, i);
            if lx >= bx && ly >= by && lx < bx + bw && ly < by + bh {
                return Some(i);
            }
        }
        None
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

    fn ensure_panel(&mut self, icons: &Icons, color: u32) {
        let key = (self.hover, color);
        let stale = match &self.panel_art {
            Some((h, c, _)) => (*h, *c) != key,
            None => true,
        };
        if stale {
            self.panel_art = Some((
                key.0,
                key.1,
                ui::render_panel(icons, key.0, key.1, self.m),
            ));
        }
    }

    fn ensure_palette(&mut self, selected: usize) {
        let key = (selected, self.swatch_hover);
        let stale = match &self.palette_art {
            Some((_, _)) => false,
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

    /// Рисует кадр и возвращает область, которую нужно перенести на экран.
    fn compose(&mut self, icons: &Icons, color: u32, selected: usize) -> Rect {
        let full = Rect {
            x: 0,
            y: 0,
            w: self.width,
            h: self.height,
        };

        // метка размера
        let mut label_rect: Option<Rect> = None;
        if let Some(r) = self.sel {
            if r.w > 0 && r.h > 0 {
                let text = format!("{} × {}", r.w, r.h);
                self.ensure_label(&text);
                if let Some((_, art)) = &self.label_art {
                    let lx = r.x.clamp(0, (self.width - art.w).max(0));
                    let ly = (r.y - art.h - self.m.px(6.0)).clamp(0, (self.height - art.h).max(0));
                    label_rect = Some(Rect {
                        x: lx,
                        y: ly,
                        w: art.w,
                        h: art.h,
                    });
                }
            }
        }

        let beam_box = self.beam.as_ref().map(|b| Rect {
            x: b.x,
            y: b.y,
            w: b.w,
            h: b.h,
        });

        // при протяжке перерисовываем только изменившиеся куски
        let region = if self.mode == Mode::Selecting && self.prev_mode == Mode::Selecting {
            let mut acc = union_rect(expand_rect(self.sel), expand_rect(label_rect));
            acc = union_rect(acc, expand_rect(self.prev_sel));
            acc = union_rect(acc, expand_rect(self.prev_label));
            if self.beam_dirty {
                acc = union_rect(acc, expand_rect(beam_box));
                acc = union_rect(acc, expand_rect(self.prev_beam));
            }
            intersect_rect(acc.unwrap_or(full), full).unwrap_or(full)
        } else {
            full
        };
        self.beam_dirty = false;

        unsafe {
            let _ = BitBlt(
                self.back.hdc,
                region.x,
                region.y,
                region.w,
                region.h,
                Some(self.dim_bg.hdc),
                region.x,
                region.y,
                SRCCOPY,
            );

            if let Some(beam) = &self.beam {
                let box_ = Rect {
                    x: beam.x,
                    y: beam.y,
                    w: beam.w,
                    h: beam.h,
                };
                if let Some(rc) = intersect_rect(box_, region) {
                    let _ = BitBlt(
                        self.back.hdc,
                        rc.x,
                        rc.y,
                        rc.w,
                        rc.h,
                        Some(beam.dib.hdc),
                        rc.x - beam.x,
                        rc.y - beam.y,
                        SRCCOPY,
                    );
                }
            }

            if let Some(r) = self.sel {
                if let Some(rc) = intersect_rect(r, region) {
                    let _ = BitBlt(
                        self.back.hdc,
                        rc.x,
                        rc.y,
                        rc.w,
                        rc.h,
                        Some(self.base.hdc),
                        rc.x,
                        rc.y,
                        SRCCOPY,
                    );
                }
            }

            if let Some(g) = ui::Canvas::from_hdc(self.back.hdc) {
                if let Some(r) = self.sel {
                    if r.w > 0 && r.h > 0 {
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
                }

                if matches!(self.mode, Mode::Selected | Mode::Palette) {
                    self.ensure_panel(icons, color);
                    if let Some((_, _, art)) = &self.panel_art {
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
                }
            }
        }

        self.prev_sel = self.sel;
        self.prev_label = label_rect;
        self.prev_beam = beam_box;
        self.prev_mode = self.mode;
        region
    }
}

enum Action {
    Copy,
    Save,
    Cancel,
    TogglePalette,
    Pick(usize),
}

fn panel_action(index: usize) -> Option<Action> {
    match index {
        4 => Some(Action::TogglePalette),
        6 => Some(Action::Save),
        7 => Some(Action::Copy),
        8 => Some(Action::Cancel),
        _ => None,
    }
}

fn panel_position(sel: Rect, screen_w: i32, screen_h: i32, m: Metrics) -> (i32, i32) {
    let (pw, ph) = (m.panel_w(), m.panel_h());
    let gap = m.px(6.0);
    let px = (sel.x + sel.w - pw).clamp(0, (screen_w - pw).max(0));
    let mut py = sel.y + sel.h + gap;
    if py + ph > screen_h {
        py = sel.y - ph - gap;
    }
    py = py.clamp(0, (screen_h - ph).max(0));
    (px, py)
}

fn palette_position(
    panel: (i32, i32),
    sel: Rect,
    screen_w: i32,
    screen_h: i32,
    m: Metrics,
) -> (i32, i32) {
    let (w, h) = (m.pal_w(), m.pal_h());

    // по центру над кнопкой выбора цвета
    let (bx, _, bw, _) = ui::panel_button_rect(m, 4);
    let center = panel.0 + bx + bw / 2;
    let x = (center - w / 2).clamp(0, (screen_w - w).max(0));

    // нижний край палитры — ровно по нижней границе выделения
    let y = (sel.y + sel.h - h).clamp(0, (screen_h - h).max(0));
    (x, y)
}

pub struct App {
    pub cfg: Config,
    pub hwnd: HWND,
    pub overlay: Option<Overlay>,
    pub icons: Icons,
    pub tray: Tray,
    pub tray_msg: u32,
    pub hotkey_ok: bool,
    #[allow(dead_code)]
    gp: ui::GdiPlus,
}

impl App {
    pub fn new(
        cfg: Config,
        hwnd: HWND,
        icons: Icons,
        tray: Tray,
        gp: ui::GdiPlus,
        tray_msg: u32,
    ) -> App {
        App {
            cfg,
            hwnd,
            overlay: None,
            icons,
            tray,
            tray_msg,
            hotkey_ok: false,
            gp,
        }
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
            match RegisterHotKey(Some(self.hwnd), HOTKEY_ID, MOD_NOREPEAT, VK_SNAPSHOT.0 as u32) {
                Ok(()) => {
                    self.hotkey_ok = true;
                    let _ = KillTimer(Some(self.hwnd), TIMER_HOTKEY);
                    log::info("PrtScn зарегистрирован");
                    true
                }
                Err(e) => {
                    self.hotkey_ok = false;
                    log::warn(&format!("не удалось занять PrtScn: {e}"));
                    tray::balloon(
                        self.hwnd,
                        "Luch",
                        "Printscreen занят другой программой (например, Flameshot). Закройте её — попробую снова через минуту.",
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
        match Overlay::open() {
            Ok(overlay) => {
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
                tray::balloon(
                    self.hwnd,
                    "Luch",
                    &format!("Не удалось захватить экран: {e}"),
                    true,
                );
            }
        }
    }

    fn close_overlay(&mut self) {
        if let Some(overlay) = self.overlay.take() {
            if overlay.paint_max_ms > 0.0 {
                log::info(&format!(
                    "кадр: макс {:.1} мс",
                    overlay.paint_max_ms
                ));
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
            Mode::Selected | Mode::Palette => overlay.sel,
            _ => None,
        }
    }

    pub fn copy_selection(&mut self) {
        let Some(overlay) = self.overlay.as_ref() else { return };
        let Some(sel) = overlay.sel else { return };
        if sel.is_empty() {
            return;
        }
        let frame = Frame {
            width: overlay.base.w,
            height: overlay.base.h,
            bgra: overlay.base.as_slice(),
        };
        let result = crate::clipboard::copy(&frame, sel);
        match result {
            Ok(()) => {
                log::info(&format!("скопировано {}×{}", sel.w, sel.h));
                self.close_overlay();
            }
            Err(e) => {
                log::error(&format!("буфер обмена: {e}"));
                tray::balloon(
                    self.hwnd,
                    "Luch",
                    &format!("Не удалось скопировать: {e}"),
                    true,
                );
            }
        }
    }

    pub fn save_selection(&mut self) {
        let Some(overlay) = self.overlay.as_ref() else { return };
        let Some(sel) = overlay.sel else { return };
        if sel.is_empty() {
            return;
        }
        let frame = Frame {
            width: overlay.base.w,
            height: overlay.base.h,
            bgra: overlay.base.as_slice(),
        };
        let dir = if self.cfg.save_dir.trim().is_empty() {
            storage::downloads_dir()
        } else {
            self.cfg.save_path()
        };
        let result = storage::save_png(&frame, sel, &dir, &self.cfg.filename_prefix);
        match result {
            Ok(path) => {
                log::info(&format!("сохранено: {}", path.display()));
                let name = path
                    .file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_default();
                tray::balloon(self.hwnd, "Luch", &format!("Сохранено: {name}"), false);
                self.close_overlay();
            }
            Err(e) => {
                log::error(&format!("сохранение: {e}"));
                tray::balloon(
                    self.hwnd,
                    "Luch",
                    &format!("Не удалось сохранить: {e}"),
                    true,
                );
            }
        }
    }

    fn pick_color(&mut self, index: usize) {
        self.cfg.set_color_index(index);
        if let Err(e) = self.cfg.save() {
            log::warn(&format!("конфиг: {e}"));
        }
        if let Some(overlay) = self.overlay.as_mut() {
            overlay.mode = Mode::Selected;
            overlay.swatch_hover = None;
            overlay.invalidate();
        }
    }

    pub fn toggle_palette(&mut self) {
        let Some(overlay) = self.overlay.as_mut() else { return };
        match overlay.mode {
            Mode::Palette => overlay.mode = Mode::Selected,
            Mode::Selected => {
                overlay.mode = Mode::Palette;
                overlay.swatch_hover = None;
                if let Some(sel) = overlay.sel {
                    overlay.palette_pos = palette_position(
                        overlay.panel_pos,
                        sel,
                        overlay.width,
                        overlay.height,
                        overlay.m,
                    );
                }
            }
            _ => {}
        }
        overlay.invalidate();
    }

    pub fn cursor_is_pointer(&self, x: i32, y: i32) -> bool {
        let Some(overlay) = self.overlay.as_ref() else {
            return false;
        };
        match overlay.mode {
            Mode::Selected | Mode::Palette => {
                if let Some(index) = overlay.hit_panel(x, y) {
                    // инструменты этапа 2 и «отменить» пока неактивны
                    return matches!(index, 4 | 6 | 7 | 8);
                }
                overlay.mode == Mode::Palette && overlay.hit_palette(x, y).is_some()
            }
            _ => false,
        }
    }

    pub fn on_mouse_move(&mut self, x: i32, y: i32) {
        let Some(overlay) = self.overlay.as_mut() else { return };
        match overlay.mode {
            Mode::Selecting => overlay.update_select(x, y),
            Mode::Selected => {
                let hover = overlay.hit_panel(x, y);
                if hover != overlay.hover {
                    overlay.hover = hover;
                    overlay.invalidate();
                }
            }
            Mode::Palette => {
                let hover = overlay.hit_palette(x, y);
                if hover != overlay.swatch_hover {
                    overlay.swatch_hover = hover;
                    overlay.palette_art = None;
                    overlay.invalidate();
                }
            }
            Mode::Armed => {}
        }
    }

    pub fn on_lbutton_down(&mut self, x: i32, y: i32) {
        let action = {
            let Some(overlay) = self.overlay.as_mut() else { return };
            if overlay.mode == Mode::Palette {
                if let Some(index) = overlay.hit_palette(x, y) {
                    Some(Action::Pick(index))
                } else if let Some(index) = overlay.hit_panel(x, y) {
                    // клик по панели: палитра закрывается, кнопка срабатывает.
                    // повторный клик по свотчу — только закрытие.
                    overlay.mode = Mode::Selected;
                    overlay.swatch_hover = None;
                    overlay.invalidate();
                    if index == 4 {
                        None
                    } else {
                        panel_action(index)
                    }
                } else {
                    // клик мимо палитры закрывает её, выделение не начинается
                    overlay.mode = Mode::Selected;
                    overlay.swatch_hover = None;
                    overlay.invalidate();
                    None
                }
            } else if overlay.mode == Mode::Selected {
                match overlay.hit_panel(x, y).and_then(panel_action) {
                    Some(a) => Some(a),
                    None => {
                        overlay.begin_select(x, y);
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
            None => {}
        }
    }

    pub fn on_lbutton_up(&mut self, _x: i32, _y: i32) {
        let mut cancel = false;
        if let Some(overlay) = self.overlay.as_mut() {
            if overlay.mode == Mode::Selecting {
                unsafe {
                    let _ = ReleaseCapture();
                }
                match overlay.sel {
                    Some(sel) if !sel.is_empty() => {
                        overlay.mode = Mode::Selected;
                        overlay.hover = None;
                        overlay.panel_pos =
                            panel_position(sel, overlay.width, overlay.height, overlay.m);
                        overlay.palette_pos = palette_position(
                            overlay.panel_pos,
                            sel,
                            overlay.width,
                            overlay.height,
                            overlay.m,
                        );
                        overlay.panel_art = None;
                        overlay.maybe_rebuild_beam(true);
                        overlay.invalidate();
                        log::info(&format!("выделено {}×{}", sel.w, sel.h));
                    }
                    _ => cancel = true,
                }
            }
        }
        if cancel {
            self.cancel("слишком маленькое выделение");
        }
    }

    pub fn on_right_click(&mut self) {
        self.cancel("правый клик");
    }

    pub fn on_key(&mut self, vk: u32) {
        let ctrl = unsafe { GetKeyState(VK_CONTROL.0 as i32) } < 0;
        match vk {
            v if v == VK_ESCAPE.0 as u32 => {
                let palette_open = matches!(
                    self.overlay.as_ref().map(|o| o.mode),
                    Some(Mode::Palette)
                );
                if palette_open {
                    self.toggle_palette();
                } else {
                    self.cancel("Esc");
                }
            }
            v if v == VK_RETURN.0 as u32 => {
                if self.selection().map(|r| !r.is_empty()).unwrap_or(false) {
                    self.copy_selection();
                }
            }
            v if v == b'S' as u32 && ctrl => self.save_selection(),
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
        let icons = &self.icons;
        let Some(overlay) = self.overlay.as_mut() else {
            return;
        };
        let region = overlay.compose(icons, color, selected);
        unsafe {
            let mut paint = PAINTSTRUCT::default();
            let dc = BeginPaint(hwnd, &mut paint);
            let _ = BitBlt(
                dc,
                region.x,
                region.y,
                region.w,
                region.h,
                Some(overlay.back.hdc),
                region.x,
                region.y,
                SRCCOPY,
            );
            let _ = EndPaint(hwnd, &paint);
        }
        let ms = started.elapsed().as_secs_f32() * 1000.0;
        if ms > overlay.paint_max_ms {
            overlay.paint_max_ms = ms;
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
                tray::balloon(self.hwnd, "Luch", text, false);
            }
            Err(e) => {
                log::error(&format!("автозапуск: {e}"));
                tray::balloon(self.hwnd, "Luch", &format!("Автозапуск: {e}"), true);
            }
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
        // Буферы и GDI+-объекты должны умереть до остановки GDI+.
        self.overlay = None;
        self.icons.clear();
    }
}

/// Забирает фокус у текущего окна: без этого клавиши уходят в прежнее приложение,
/// а панель задач остаётся поверх оверлея. Смена фокуса без свежего ввода пользователя
/// блокируется системой, поэтому на миг «нажимаем» Alt — это разрешённый способ.
unsafe fn force_foreground(hwnd: HWND) {
    use windows::Win32::System::Threading::{AttachThreadInput, GetCurrentThreadId};
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        keybd_event, KEYBD_EVENT_FLAGS, KEYEVENTF_KEYUP, VK_MENU,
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

fn create_overlay_window(x: i32, y: i32, w: i32, h: i32) -> Result<HWND, String> {    unsafe {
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

/// Готовая картинка луча: пиксели уже затемнены и подсвечены, копируются в буфер.
pub struct BeamImage {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    pub bgra: Vec<u8>,
}

/// Узкий луч из ближайшего верхнего угла экрана: входит в кадр, идёт к выделению,
/// частично раскрывает затемнение и гаснет сразу за серединой выделения.
pub fn build_beam(
    base: &[u8],
    width: i32,
    height: i32,
    sel: Rect,
    m: Metrics,
) -> Option<BeamImage> {
    if sel.w < 4 || sel.h < 4 || width <= 0 || height <= 0 {
        return None;
    }
    if base.len() < (width as usize) * (height as usize) * 4 {
        return None;
    }

    let cx = sel.x as f32 + sel.w as f32 / 2.0;
    let cy = sel.y as f32 + sel.h as f32 / 2.0;

    // источник — дальний верхний угол: луч идёт через весь кадр к выделению
    let from_left = cx >= width as f32 / 2.0;
    let ox = if from_left {
        -m.f(110.0)
    } else {
        width as f32 + m.f(110.0)
    };
    let oy = -m.f(90.0);

    let dx = cx - ox;
    let dy = cy - oy;
    let len = (dx * dx + dy * dy).sqrt();
    if len < 1.0 {
        return None;
    }
    let (ux, uy) = (dx / len, dy / len);

    let w0 = m.f(26.0);
    let w1 = m.f(64.0);
    let spill = 1.045f32;

    // габариты: источник и сечение луча при t = spill
    let (mut minx, mut maxx) = (ox, ox);
    let (mut miny, mut maxy) = (oy, oy);
    for t in [0.0f32, 0.25, 0.5, 0.75, 1.0, spill] {
        let half = w0 + (w1 - w0) * t.min(1.2);
        let px = ox + ux * len * t;
        let py = oy + uy * len * t;
        let (nx, ny) = (-uy, ux);
        for s in [-1.0f32, 1.0] {
            minx = minx.min(px + nx * half * s);
            maxx = maxx.max(px + nx * half * s);
            miny = miny.min(py + ny * half * s);
            maxy = maxy.max(py + ny * half * s);
        }
    }

    let x0 = (minx.floor() as i32).max(0);
    let y0 = (miny.floor() as i32).max(0);
    let x1 = (maxx.ceil() as i32).min(width);
    let y1 = (maxy.ceil() as i32).min(height);
    let (bw, bh) = (x1 - x0, y1 - y0);
    if bw <= 0 || bh <= 0 {
        return None;
    }

    let mut bgra = vec![0u8; (bw * bh * 4) as usize];
    let tint = [14.0f32, 8.0, 6.0]; // BGRA затемнения
    let dim_alpha = 0.62f32;

    for row in 0..bh {
        let py = (y0 + row) as f32 + 0.5;
        let dy_row = py - oy;
        for col in 0..bw {
            let px = (x0 + col) as f32 + 0.5;
            let dx_col = px - ox;

            let t = (dx_col * ux + dy_row * uy) / len;
            let lat = (-dx_col * uy + dy_row * ux).abs();
            let tc = t.min(1.2);
            let half = w0 + (w1 - w0) * tc;
            let q = (lat / half).clamp(0.0, 1.0);

            let body = 1.0 - smoothstep(1.0 - BEAM_SOFT, 1.0, q);
            let fade = if t < 0.0 || t > spill {
                0.0
            } else {
                smoothstep(0.0, 0.12, t) * (1.0 - smoothstep(1.0, spill, t))
            };
            let a = (body * fade * (0.45 + 0.55 * tc)).clamp(0.0, 1.0);

            let si = (((y0 + row) * width + (x0 + col)) * 4) as usize;
            let di = ((row * bw + col) * 4) as usize;
            if a <= 0.002 {
                // без луча пиксель равен обычному затемнению
                let a0 = dim_alpha;
                for ch in 0..3 {
                    bgra[di + ch] =
                        (base[si + ch] as f32 * (1.0 - a0) + tint[ch] * a0).min(255.0) as u8;
                }
                bgra[di + 3] = 255;
                continue;
            }

            let a_eff = (dim_alpha * (1.0 - a * BEAM_REVEAL)).clamp(0.0, 1.0);
            for ch in 0..3 {
                let c = base[si + ch] as f32 * (1.0 - a_eff)
                    + tint[ch] * a_eff
                    + a * BEAM_STRENGTH * BEAM_WARM[ch];
                bgra[di + ch] = c.min(255.0) as u8;
            }
            bgra[di + 3] = 255;
        }
    }

    Some(BeamImage {
        x: x0,
        y: y0,
        w: bw,
        h: bh,
        bgra,
    })
}

/// Офлайн-проверка луча: берём PNG-снимок экрана и рисуем оверлей в файл.
pub fn preview_beam(src: &std::path::Path, dst: &std::path::Path) -> bool {
    let Ok(img) = image::open(src) else {
        return false;
    };
    let rgba = img.to_rgba8();
    let (w, h) = (rgba.width() as i32, rgba.height() as i32);
    let mut bgra = vec![0u8; (w * h * 4) as usize];
    for (i, px) in rgba.pixels().enumerate() {
        bgra[i * 4] = px[2];
        bgra[i * 4 + 1] = px[1];
        bgra[i * 4 + 2] = px[0];
        bgra[i * 4 + 3] = 255;
    }

    let sel = Rect {
        x: (w as f32 * 0.12) as i32,
        y: (h as f32 * 0.38) as i32,
        w: (w as f32 * 0.46) as i32,
        h: (h as f32 * 0.30) as i32,
    };
    let m = Metrics::new(144);
    let Some(beam) = build_beam(&bgra, w, h, sel, m) else {
        return false;
    };

    // затемнение всего экрана
    let mut out = bgra.clone();
    for px in out.chunks_mut(4) {
        let b = px[0] as f32 * 0.38 + 14.0 * 0.62;
        let g = px[1] as f32 * 0.38 + 8.0 * 0.62;
        let r = px[2] as f32 * 0.38 + 6.0 * 0.62;
        px[0] = b.min(255.0) as u8;
        px[1] = g.min(255.0) as u8;
        px[2] = r.min(255.0) as u8;
    }

    // луч
    for row in 0..beam.h {
        let di = (((beam.y + row) * w + beam.x) * 4) as usize;
        let si = ((row * beam.w) * 4) as usize;
        let n = (beam.w * 4) as usize;
        out[di..di + n].copy_from_slice(&beam.bgra[si..si + n]);
    }

    // яркое выделение и рамка
    for row in 0..sel.h {
        let di = (((sel.y + row) * w + sel.x) * 4) as usize;
        let si = (((sel.y + row) * w + sel.x) * 4) as usize;
        out[di..di + (sel.w * 4) as usize].copy_from_slice(&bgra[si..si + (sel.w * 4) as usize]);
    }
    let border = [255u8, 255, 255];
    for t in 0..2 {
        let (y_top, y_bot) = (sel.y + t, sel.y + sel.h - 1 - t);
        for col in 0..sel.w {
            let x = sel.x + col;
            let di = ((y_top * w + x) * 4) as usize;
            out[di..di + 3].copy_from_slice(&border);
            let di = ((y_bot * w + x) * 4) as usize;
            out[di..di + 3].copy_from_slice(&border);
        }
        let (x_left, x_right) = (sel.x + t, sel.x + sel.w - 1 - t);
        for row in 0..sel.h {
            let y = sel.y + row;
            let di = ((y * w + x_left) * 4) as usize;
            out[di..di + 3].copy_from_slice(&border);
            let di = ((y * w + x_right) * 4) as usize;
            out[di..di + 3].copy_from_slice(&border);
        }
    }

    let mut rgba_out = vec![0u8; out.len()];
    for (i, px) in out.chunks(4).enumerate() {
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




