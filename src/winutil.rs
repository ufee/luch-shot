use std::ffi::c_void;
use std::ptr::null_mut;

use windows::Win32::Foundation::RECT;
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CreateCompatibleDC, CreateDIBSection, DIB_RGB_COLORS,
    DeleteDC, DeleteObject, GetDC, GetMonitorInfoW, HBITMAP, HDC, HGDIOBJ,
    MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromRect, ReleaseDC, SelectObject,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetSystemMetrics, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN,
};
use windows::core::PCWSTR;

use crate::capture::Rect;

/// Null-terminated UTF-16 string for Win32.
pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

pub fn pcw(v: &[u16]) -> PCWSTR {
    PCWSTR(v.as_ptr())
}

/// Virtual screen bounds: x, y, width, height (physical pixels).
pub fn screen_bounds() -> (i32, i32, i32, i32) {
    unsafe {
        (
            GetSystemMetrics(SM_XVIRTUALSCREEN),
            GetSystemMetrics(SM_YVIRTUALSCREEN),
            GetSystemMetrics(SM_CXVIRTUALSCREEN).max(1),
            GetSystemMetrics(SM_CYVIRTUALSCREEN).max(1),
        )
    }
}

/// Bounds of the monitor that holds most of `r` (the nearest one if none does).
/// `r` and the result are relative to `origin`, the virtual screen's top left corner.
pub fn monitor_rect(r: Rect, origin: (i32, i32)) -> Option<Rect> {
    let (ox, oy) = origin;
    let probe = RECT {
        left: r.x + ox,
        top: r.y + oy,
        right: r.x + r.w.max(1) + ox,
        bottom: r.y + r.h.max(1) + oy,
    };
    unsafe {
        let mon = MonitorFromRect(&probe, MONITOR_DEFAULTTONEAREST);
        let mut info = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if !GetMonitorInfoW(mon, &mut info).as_bool() {
            return None;
        }
        let m = info.rcMonitor;
        Some(Rect {
            x: m.left - ox,
            y: m.top - oy,
            w: m.right - m.left,
            h: m.bottom - m.top,
        })
    }
}

/// 32-bit top-down DIB section: BGRA bytes, rows from top to bottom.
pub struct Dib {
    pub hdc: HDC,
    pub hbmp: HBITMAP,
    old: HGDIOBJ,
    pub bits: *mut u8,
    pub w: i32,
    pub h: i32,
    len: usize,
}

impl Dib {
    pub fn new(w: i32, h: i32) -> Option<Dib> {
        if w <= 0 || h <= 0 {
            return None;
        }
        unsafe {
            let mut bmi: BITMAPINFO = std::mem::zeroed();
            bmi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
            bmi.bmiHeader.biWidth = w;
            bmi.bmiHeader.biHeight = -h;
            bmi.bmiHeader.biPlanes = 1;
            bmi.bmiHeader.biBitCount = 32;
            bmi.bmiHeader.biCompression = BI_RGB.0;

            let screen = GetDC(None);
            let mut bits: *mut c_void = null_mut();
            let hbmp =
                CreateDIBSection(Some(screen), &bmi, DIB_RGB_COLORS, &mut bits, None, 0).ok()?;
            let hdc = CreateCompatibleDC(Some(screen));
            ReleaseDC(None, screen);
            if hdc.0.is_null() || bits.is_null() {
                return None;
            }
            let old = SelectObject(hdc, HGDIOBJ(hbmp.0));
            Some(Dib {
                hdc,
                hbmp,
                old,
                bits: bits as *mut u8,
                w,
                h,
                len: (w as usize) * (h as usize) * 4,
            })
        }
    }

    pub fn as_slice(&self) -> &[u8] {
        unsafe { std::slice::from_raw_parts(self.bits, self.len) }
    }

    pub fn as_mut_slice(&mut self) -> &mut [u8] {
        unsafe { std::slice::from_raw_parts_mut(self.bits, self.len) }
    }
}

impl Drop for Dib {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.hdc, self.old);
            let _ = DeleteObject(HGDIOBJ(self.hbmp.0));
            let _ = DeleteDC(self.hdc);
        }
    }
}
