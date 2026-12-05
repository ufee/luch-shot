use std::mem::size_of;
use std::ptr::null_mut;

use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CreateBitmap, CreateDIBSection, DIB_RGB_COLORS,
    DeleteObject, GetDC, HGDIOBJ, ReleaseDC,
};
use windows::Win32::UI::HiDpi::{GetDpiForSystem, GetSystemMetricsForDpi};
use windows::Win32::UI::Shell::{
    NIF_ICON, NIF_INFO, NIF_MESSAGE, NIF_TIP, NIIF_INFO, NIIF_WARNING, NIM_ADD, NIM_DELETE,
    NIM_MODIFY, NOTIFYICONDATAW, Shell_NotifyIconW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateIconIndirect, DestroyIcon, HICON, ICONINFO, SM_CXSMICON,
};

use crate::winutil::wide;

pub const TRAY_ID: u32 = 1;

/// Tray icons drawn for each size on its own pixel grid (`scripts/logo_final.py`),
/// ascending: 100% … 300% of the 16 px small icon.
const TRAY_ICONS: [(i32, &[u8]); 7] = [
    (16, include_bytes!("../assets/luch-16.png")),
    (20, include_bytes!("../assets/luch-20.png")),
    (24, include_bytes!("../assets/luch-24.png")),
    (28, include_bytes!("../assets/luch-28.png")),
    (32, include_bytes!("../assets/luch-32.png")),
    (40, include_bytes!("../assets/luch-40.png")),
    (48, include_bytes!("../assets/luch-48.png")),
];

/// The drawn size the shell shows unscaled: the smallest one that covers `want` px,
/// so an in-between scale is only ever scaled down.
fn tray_png(want: i32) -> &'static [u8] {
    TRAY_ICONS
        .iter()
        .find(|(size, _)| *size >= want)
        .unwrap_or(&TRAY_ICONS[TRAY_ICONS.len() - 1])
        .1
}

/// Tray icon for the system scale, so the shell does not resample a 32 px one into a blur.
pub fn tray_icon() -> Option<HICON> {
    let want = unsafe { GetSystemMetricsForDpi(SM_CXSMICON, GetDpiForSystem()) };
    icon_from_png(tray_png(want))
}

/// Application icon from PNG (32-bit, alpha).
pub fn icon_from_png(bytes: &[u8]) -> Option<HICON> {
    let img = image::load_from_memory(bytes).ok()?.to_rgba8();
    let (w, h) = (img.width() as i32, img.height() as i32);
    if w <= 0 || h <= 0 {
        return None;
    }
    unsafe {
        let mut bmi: BITMAPINFO = std::mem::zeroed();
        bmi.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
        bmi.bmiHeader.biWidth = w;
        bmi.bmiHeader.biHeight = -h;
        bmi.bmiHeader.biPlanes = 1;
        bmi.bmiHeader.biBitCount = 32;
        bmi.bmiHeader.biCompression = BI_RGB.0;

        let screen = GetDC(None);
        let mut bits: *mut std::ffi::c_void = null_mut();
        let hbmp = CreateDIBSection(Some(screen), &bmi, DIB_RGB_COLORS, &mut bits, None, 0).ok()?;
        ReleaseDC(None, screen);
        if bits.is_null() {
            return None;
        }

        let dst = std::slice::from_raw_parts_mut(bits as *mut u8, (w * h * 4) as usize);
        for (i, px) in img.pixels().enumerate() {
            dst[i * 4] = px[2];
            dst[i * 4 + 1] = px[1];
            dst[i * 4 + 2] = px[0];
            dst[i * 4 + 3] = px[3];
        }

        let mask = CreateBitmap(w, h, 1, 1, None);
        let info = ICONINFO {
            fIcon: windows::core::BOOL(1),
            xHotspot: 0,
            yHotspot: 0,
            hbmMask: mask,
            hbmColor: hbmp,
        };
        let icon = CreateIconIndirect(&info).ok();
        let _ = DeleteObject(HGDIOBJ(hbmp.0));
        let _ = DeleteObject(HGDIOBJ(mask.0));
        icon
    }
}

pub struct Tray {
    pub hwnd: HWND,
    pub icon: HICON,
}

impl Tray {
    pub fn add(hwnd: HWND, icon: HICON, tip: &str, callback_msg: u32) -> bool {
        let mut nid = base_nid(hwnd, icon, callback_msg);
        copy_utf16(&mut nid.szTip, tip);
        unsafe { Shell_NotifyIconW(NIM_ADD, &nid).as_bool() }
    }

    pub fn remove(&self) {
        let nid = base_nid(self.hwnd, self.icon, 0);
        unsafe {
            let _ = Shell_NotifyIconW(NIM_DELETE, &nid);
            let _ = DestroyIcon(self.icon);
        }
    }
}

/// Balloon notification from the tray icon.
pub fn balloon(hwnd: HWND, title: &str, text: &str, warning: bool) {
    if text.trim().is_empty() {
        return;
    }
    let mut nid = base_nid(hwnd, HICON::default(), 0);
    nid.uFlags = NIF_INFO;
    nid.dwInfoFlags = if warning { NIIF_WARNING } else { NIIF_INFO };
    copy_utf16(&mut nid.szInfoTitle, title);
    copy_utf16(&mut nid.szInfo, text);
    unsafe {
        let _ = Shell_NotifyIconW(NIM_MODIFY, &nid);
    }
}

fn base_nid(hwnd: HWND, icon: HICON, callback_msg: u32) -> NOTIFYICONDATAW {
    let mut nid: NOTIFYICONDATAW = unsafe { std::mem::zeroed() };
    nid.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
    nid.hWnd = hwnd;
    nid.uID = TRAY_ID;
    nid.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP;
    nid.uCallbackMessage = callback_msg;
    nid.hIcon = icon;
    nid
}

fn copy_utf16(dst: &mut [u16], text: &str) {
    let src = wide(text);
    let n = src.len().saturating_sub(1).min(dst.len().saturating_sub(1));
    dst[..n].copy_from_slice(&src[..n]);
    dst[n] = 0;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn width(png: &[u8]) -> u32 {
        image::load_from_memory(png).unwrap().width()
    }

    #[test]
    fn tray_png_covers_the_scale() {
        // 100%, 125%, 150%, 175%, 200%, 225% (36 → 40), 300%, beyond the largest
        let cases = [
            (16, 16),
            (20, 20),
            (24, 24),
            (28, 28),
            (32, 32),
            (36, 40),
            (48, 48),
            (64, 48),
        ];
        for (want, got) in cases {
            assert_eq!(width(tray_png(want)), got, "want {want}");
        }
    }

    #[test]
    fn tray_icons_are_their_declared_size() {
        for (size, png) in TRAY_ICONS {
            assert_eq!(width(png), size as u32);
        }
    }
}
