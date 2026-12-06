#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#![allow(unsafe_op_in_unsafe_fn)]

mod app;
mod autostart;
mod beam;
mod capture;
mod clipboard;
mod config;
mod draw;
mod log;
mod storage;
mod tray;
mod ui;
mod winutil;

use std::sync::OnceLock;
use std::sync::atomic::{AtomicIsize, Ordering};

use windows::Win32::Foundation::{
    ERROR_ALREADY_EXISTS, GetLastError, HINSTANCE, HWND, LPARAM, LRESULT, POINT, WPARAM,
};
use windows::Win32::Graphics::Gdi::{HBRUSH, ScreenToClient};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyMenu, DestroyWindow,
    DispatchMessageW, GetCursorPos, GetMessageW, HCURSOR, HICON, IDC_ARROW, IDC_CROSS, IDC_HAND,
    IDC_IBEAM, IDC_SIZEALL, IDC_SIZENESW, IDC_SIZENS, IDC_SIZENWSE, IDC_SIZEWE, LoadCursorW,
    MB_ICONINFORMATION, MB_OK, MB_TOPMOST, MENU_ITEM_FLAGS, MF_CHECKED, MF_SEPARATOR, MF_STRING,
    MSG, MessageBoxW, PostMessageW, PostQuitMessage, RegisterClassW, RegisterWindowMessageW,
    SetCursor, SetForegroundWindow, TPM_RETURNCMD, TPM_RIGHTBUTTON, TrackPopupMenu,
    TranslateMessage, WM_APP, WM_CHAR, WM_DESTROY, WM_DISPLAYCHANGE, WM_ERASEBKGND, WM_HOTKEY,
    WM_KEYDOWN, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_NULL, WM_PAINT, WM_RBUTTONDOWN,
    WM_SETCURSOR, WM_TIMER, WNDCLASS_STYLES, WNDCLASSW, WS_EX_TOOLWINDOW, WS_POPUP,
};
use windows::core::{PCWSTR, w};

use crate::winutil::{pcw, wide};

const WM_TRAY: u32 = WM_APP + 20;
const WM_APP_CAPTURE: u32 = WM_APP + 1;
const WM_APP_COPY: u32 = WM_APP + 2;
const WM_APP_SAVE: u32 = WM_APP + 3;
const WM_APP_CANCEL: u32 = WM_APP + 4;
const WM_APP_OPEN_FOLDER: u32 = WM_APP + 5;
const WM_APP_TOGGLE_AUTOSTART: u32 = WM_APP + 6;
const WM_APP_EXIT: u32 = WM_APP + 7;
const WM_APP_MENU: u32 = WM_APP + 8;
const WM_APP_TOGGLE_BEAM: u32 = WM_APP + 9;
const WM_APP_TOGGLE_NOTIFY_COPY: u32 = WM_APP + 10;

const MENU_CAPTURE: usize = 1001;
const MENU_FOLDER: usize = 1002;
const MENU_AUTOSTART: usize = 1003;
const MENU_EXIT: usize = 1004;
const MENU_BEAM: usize = 1005;
const MENU_NOTIFY_COPY: usize = 1006;

static TASKBAR_CREATED: OnceLock<u32> = OnceLock::new();
static SINGLE_INSTANCE: AtomicIsize = AtomicIsize::new(0);

fn main() {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }

    let args: Vec<String> = std::env::args().collect();

    if args.iter().any(|a| a == "--preview") {
        let ok = ui::preview(std::path::Path::new("panel-preview.png"));
        std::process::exit(if ok { 0 } else { 1 });
    }

    if let Some(pos) = args.iter().position(|a| a == "--beam-preview") {
        let src = args.get(pos + 1).map(std::path::PathBuf::from);
        let dst = args.get(pos + 2).map(std::path::PathBuf::from);
        let ok = match (src, dst) {
            (Some(src), Some(dst)) => beam::preview(&src, &dst, beam::LOOK),
            _ => false,
        };
        std::process::exit(if ok { 0 } else { 1 });
    }

    let log_path = log::init();
    log::info(&format!("Luch стартует, лог: {}", log_path.display()));

    unsafe {
        match CreateMutexW(None, false, w!("Local\\Luch.SingleInstance")) {
            Ok(handle) => {
                if GetLastError() == ERROR_ALREADY_EXISTS {
                    log::warn("второй экземпляр — выхожу");
                    let _ = MessageBoxW(
                        None,
                        w!("Luch уже запущен. Значок — в трее, PrtScn открывает захват."),
                        w!("Luch"),
                        MB_OK | MB_ICONINFORMATION | MB_TOPMOST,
                    );
                    return;
                }
                SINGLE_INSTANCE.store(handle.0 as isize, Ordering::SeqCst);
            }
            Err(e) => log::error(&format!("mutex: {e}")),
        }
    }

    // autostart is turned on once, on the first run; later the user's choice stands
    let (mut cfg, existed) = config::Config::load();
    if !existed && !args.iter().any(|a| a == "--autostart") && autostart::set_enabled(true).is_ok()
    {
        cfg.autostart = true;
    }
    if args.iter().any(|a| a == "--register-autostart") {
        cfg.autostart = true;
        let _ = autostart::set_enabled(true);
    }
    if let Err(e) = cfg.save() {
        log::warn(&format!("конфиг: {e}"));
    }

    register_classes();

    let Some(gp) = ui::keep_gdiplus_alive() else {
        log::error("GDI+ не запустился");
        return;
    };

    let hwnd = create_main_window();
    if hwnd.0.is_null() {
        log::error("не удалось создать главное окно");
        return;
    }

    let Some(icon) = tray::tray_icon() else {
        log::error("не удалось создать иконку трея");
        return;
    };
    let tray = tray::Tray { hwnd, icon };
    if !tray::Tray::add(hwnd, icon, app::TRAY_TIP, WM_TRAY) {
        log::warn("значок в трее не добавлен");
    }

    app::set_app(app::App::new(cfg, hwnd, tray, gp, WM_TRAY));
    app::with_app(|a| a.startup());

    if args.iter().any(|a| a == "--capture") {
        unsafe {
            let _ = PostMessageW(Some(hwnd), WM_APP_CAPTURE, WPARAM(0), LPARAM(0));
        }
    }

    message_loop();
}

fn message_loop() {
    unsafe {
        let mut msg = MSG::default();
        loop {
            let ret = GetMessageW(&mut msg, None, 0, 0);
            if ret.0 <= 0 {
                break;
            }
            let _ = TranslateMessage(&msg);
            let _ = DispatchMessageW(&msg);
        }
    }
}

fn register_classes() {
    unsafe {
        let hinst = GetModuleHandleW(None).unwrap_or_default();

        TASKBAR_CREATED.get_or_init(|| RegisterWindowMessageW(w!("TaskbarCreated")));

        let overlay = wide(app::OVERLAY_CLASS);
        let wc = WNDCLASSW {
            style: WNDCLASS_STYLES(0),
            lpfnWndProc: Some(overlay_proc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: HINSTANCE(hinst.0),
            hIcon: HICON::default(),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            hbrBackground: HBRUSH::default(),
            lpszMenuName: PCWSTR::null(),
            lpszClassName: pcw(&overlay),
        };
        RegisterClassW(&wc);

        let main_class = wide(app::MAIN_CLASS);
        let wc = WNDCLASSW {
            style: WNDCLASS_STYLES(0),
            lpfnWndProc: Some(main_proc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: HINSTANCE(hinst.0),
            hIcon: HICON::default(),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            hbrBackground: HBRUSH::default(),
            lpszMenuName: PCWSTR::null(),
            lpszClassName: pcw(&main_class),
        };
        RegisterClassW(&wc);
    }
}

fn create_main_window() -> HWND {
    unsafe {
        let hinst = GetModuleHandleW(None).unwrap_or_default();
        let class = wide(app::MAIN_CLASS);
        let title = wide("Luch");
        CreateWindowExW(
            WS_EX_TOOLWINDOW,
            pcw(&class),
            pcw(&title),
            WS_POPUP,
            0,
            0,
            0,
            0,
            None,
            None,
            Some(HINSTANCE(hinst.0)),
            None,
        )
        .unwrap_or_default()
    }
}

unsafe extern "system" fn main_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if TASKBAR_CREATED.get().copied() == Some(msg) {
        app::with_app(|a| a.on_taskbar_created());
        return LRESULT(0);
    }

    match msg {
        WM_HOTKEY => {
            app::with_app(|a| a.start_capture());
            LRESULT(0)
        }
        WM_APP_CAPTURE => {
            app::with_app(|a| a.start_capture());
            LRESULT(0)
        }
        WM_APP_COPY => {
            app::with_app(|a| a.copy_selection());
            LRESULT(0)
        }
        WM_APP_SAVE => {
            app::with_app(|a| a.save_selection());
            LRESULT(0)
        }
        WM_APP_CANCEL => {
            app::with_app(|a| a.cancel("команда отмены"));
            LRESULT(0)
        }
        WM_APP_OPEN_FOLDER => {
            app::with_app(|a| a.open_save_dir());
            LRESULT(0)
        }
        WM_APP_TOGGLE_AUTOSTART => {
            app::with_app(|a| a.toggle_autostart());
            LRESULT(0)
        }
        WM_APP_TOGGLE_BEAM => {
            app::with_app(|a| a.toggle_beam());
            LRESULT(0)
        }
        WM_APP_TOGGLE_NOTIFY_COPY => {
            app::with_app(|a| a.toggle_notify_copy());
            LRESULT(0)
        }
        WM_APP_MENU => {
            show_menu(hwnd);
            LRESULT(0)
        }
        WM_APP_EXIT => {
            app::with_app(|a| a.shutdown());
            let _ = DestroyWindow(hwnd);
            LRESULT(0)
        }
        WM_TIMER => {
            if wp.0 == app::TIMER_HOTKEY {
                app::with_app(|a| a.retry_hotkey());
            }
            LRESULT(0)
        }
        WM_TRAY => {
            let mouse = (lp.0 & 0xFFFF) as u32;
            match mouse {
                0x0202 => {
                    // WM_LBUTTONUP — single click on the icon
                    let _ = PostMessageW(Some(hwnd), WM_APP_CAPTURE, WPARAM(0), LPARAM(0));
                }
                0x0205 => {
                    // WM_RBUTTONUP
                    let _ = PostMessageW(Some(hwnd), WM_APP_MENU, WPARAM(0), LPARAM(0));
                }
                0x0203 => {
                    // WM_LBUTTONDBLCLK
                    let _ = PostMessageW(Some(hwnd), WM_APP_CAPTURE, WPARAM(0), LPARAM(0));
                }
                0x0405 => {
                    // NIN_BALLOONUSERCLICK
                    app::with_app(|a| a.on_balloon_click());
                }
                0x0403 | 0x0404 => {
                    // NIN_BALLOONHIDE, NIN_BALLOONTIMEOUT
                    app::with_app(|a| a.on_balloon_gone());
                }
                _ => {}
            }
            LRESULT(0)
        }
        WM_DISPLAYCHANGE => {
            app::with_app(|a| a.cancel("изменились параметры экрана"));
            LRESULT(0)
        }
        WM_DESTROY => {
            PostQuitMessage(0);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

unsafe extern "system" fn overlay_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_PAINT => {
            app::with_app(|a| a.paint(hwnd));
            LRESULT(0)
        }
        WM_ERASEBKGND => LRESULT(1),
        WM_TIMER => {
            if wp.0 == app::TIMER_TIP {
                app::with_app(|a| a.on_tip_timer());
            }
            LRESULT(0)
        }
        WM_MOUSEMOVE => {
            let (x, y) = point_from(lp);
            app::with_app(|a| a.on_mouse_move(x, y));
            LRESULT(0)
        }
        WM_LBUTTONDOWN => {
            let (x, y) = point_from(lp);
            app::with_app(|a| a.on_lbutton_down(x, y));
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            let (x, y) = point_from(lp);
            app::with_app(|a| a.on_lbutton_up(x, y));
            LRESULT(0)
        }
        WM_RBUTTONDOWN => {
            let (x, y) = point_from(lp);
            app::with_app(|a| a.on_right_click(x, y));
            LRESULT(0)
        }
        WM_KEYDOWN => {
            app::with_app(|a| a.on_key(wp.0 as u32));
            LRESULT(0)
        }
        WM_CHAR => {
            app::with_app(|a| a.on_char(wp.0 as u16));
            LRESULT(0)
        }
        WM_SETCURSOR => {
            update_cursor(hwnd);
            LRESULT(1)
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

fn point_from(lp: LPARAM) -> (i32, i32) {
    let x = (lp.0 & 0xFFFF) as u16 as i16 as i32;
    let y = ((lp.0 >> 16) & 0xFFFF) as u16 as i16 as i32;
    (x, y)
}

/// System cursors as raw handles, in the order of `app::Cursor`.
static CURSORS: OnceLock<[isize; 9]> = OnceLock::new();

/// Sets the cursor the app picks for the point under the mouse.
fn update_cursor(hwnd: HWND) {
    unsafe {
        let mut pt = POINT::default();
        let _ = GetCursorPos(&mut pt);
        let _ = ScreenToClient(hwnd, &mut pt);
        let cursor = app::with_app(|a| a.cursor_at(pt.x, pt.y)).unwrap_or(app::Cursor::Arrow);

        let cursors = CURSORS.get_or_init(|| {
            [
                IDC_ARROW,
                IDC_SIZEALL,
                IDC_HAND,
                IDC_SIZEWE,
                IDC_SIZENS,
                IDC_SIZENWSE,
                IDC_SIZENESW,
                IDC_CROSS,
                IDC_IBEAM,
            ]
            .map(|id| LoadCursorW(None, id).map(|c| c.0 as isize).unwrap_or(0))
        });
        let handle = match cursor {
            app::Cursor::Arrow => cursors[0],
            app::Cursor::Move => cursors[1],
            app::Cursor::Hand => cursors[2],
            app::Cursor::SizeWE => cursors[3],
            app::Cursor::SizeNS => cursors[4],
            app::Cursor::SizeNWSE => cursors[5],
            app::Cursor::SizeNESW => cursors[6],
            app::Cursor::Cross => cursors[7],
            app::Cursor::Text => cursors[8],
        };
        if handle != 0 {
            SetCursor(Some(HCURSOR(handle as *mut std::ffi::c_void)));
        }
    }
}

fn show_menu(hwnd: HWND) {
    let (autostart, beam, notify_copy) =
        app::with_app(|a| (a.cfg.autostart, a.cfg.beam, a.cfg.notify_copy))
            .unwrap_or((false, true, false));
    let check = |on: bool| -> MENU_ITEM_FLAGS {
        if on {
            MF_STRING | MF_CHECKED
        } else {
            MF_STRING
        }
    };
    unsafe {
        let Ok(menu) = CreatePopupMenu() else { return };
        let _ = AppendMenuW(menu, MF_STRING, MENU_CAPTURE, w!("Захват области"));
        let _ = AppendMenuW(menu, MF_STRING, MENU_FOLDER, w!("Папка сохранений"));
        let _ = AppendMenuW(menu, check(beam), MENU_BEAM, w!("Показывать луч"));
        let _ = AppendMenuW(
            menu,
            check(notify_copy),
            MENU_NOTIFY_COPY,
            w!("Уведомлять при копировании"),
        );
        let _ = AppendMenuW(
            menu,
            check(autostart),
            MENU_AUTOSTART,
            w!("Запускать при старте"),
        );
        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
        let _ = AppendMenuW(menu, MF_STRING, MENU_EXIT, w!("Выход"));

        let mut pt = POINT::default();
        let _ = GetCursorPos(&mut pt);
        let _ = SetForegroundWindow(hwnd);
        let cmd = TrackPopupMenu(
            menu,
            TPM_RETURNCMD | TPM_RIGHTBUTTON,
            pt.x,
            pt.y,
            None,
            hwnd,
            None,
        )
        .0 as u32;
        let _ = DestroyMenu(menu);
        let _ = PostMessageW(Some(hwnd), WM_NULL, WPARAM(0), LPARAM(0));

        match cmd as usize {
            MENU_CAPTURE => {
                let _ = PostMessageW(Some(hwnd), WM_APP_CAPTURE, WPARAM(0), LPARAM(0));
            }
            MENU_FOLDER => {
                let _ = PostMessageW(Some(hwnd), WM_APP_OPEN_FOLDER, WPARAM(0), LPARAM(0));
            }
            MENU_AUTOSTART => {
                let _ = PostMessageW(Some(hwnd), WM_APP_TOGGLE_AUTOSTART, WPARAM(0), LPARAM(0));
            }
            MENU_BEAM => {
                let _ = PostMessageW(Some(hwnd), WM_APP_TOGGLE_BEAM, WPARAM(0), LPARAM(0));
            }
            MENU_NOTIFY_COPY => {
                let _ = PostMessageW(Some(hwnd), WM_APP_TOGGLE_NOTIFY_COPY, WPARAM(0), LPARAM(0));
            }
            MENU_EXIT => {
                let _ = PostMessageW(Some(hwnd), WM_APP_EXIT, WPARAM(0), LPARAM(0));
            }
            _ => {}
        }
    }
}
