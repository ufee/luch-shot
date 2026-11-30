use std::time::Duration;

use windows::Win32::Foundation::HANDLE;
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, OpenClipboard, RegisterClipboardFormatW, SetClipboardData,
};
use windows::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};
use windows::Win32::System::Ole::CF_DIB;

use crate::capture::{Frame, Rect};
use crate::winutil::{pcw, wide};

/// Кладёт область в буфер как CF_DIB и PNG. Повторяет попытки, если буфер занят.
pub fn copy(frame: &Frame, area: Rect) -> Result<(), String> {
    let dib = frame.dib(area);
    let png = frame.png(area)?;

    unsafe {
        let mut opened = false;
        for _ in 0..3 {
            if OpenClipboard(None).is_ok() {
                opened = true;
                break;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        if !opened {
            return Err("буфер обмена занят другой программой".into());
        }

        let mut result = Ok(());
        if EmptyClipboard().is_err() {
            result = Err("не удалось очистить буфер обмена".to_string());
        } else if let Err(e) = set_bytes(CF_DIB.0 as u32, &dib) {
            result = Err(e);
        } else {
            let name = wide("PNG");
            let fmt = RegisterClipboardFormatW(pcw(&name));
            if fmt != 0 {
                let _ = set_bytes(fmt, &png);
            }
        }
        let _ = CloseClipboard();
        result
    }
}

unsafe fn set_bytes(format: u32, data: &[u8]) -> Result<(), String> {
    let hmem = GlobalAlloc(GMEM_MOVEABLE, data.len()).map_err(|e| format!("GlobalAlloc: {e}"))?;
    let ptr = GlobalLock(hmem);
    if ptr.is_null() {
        return Err("GlobalLock вернул null".into());
    }
    std::ptr::copy_nonoverlapping(data.as_ptr(), ptr as *mut u8, data.len());
    let _ = GlobalUnlock(hmem);
    SetClipboardData(format, Some(HANDLE(hmem.0)))
        .map_err(|e| format!("SetClipboardData: {e}"))?;
    Ok(())
}
