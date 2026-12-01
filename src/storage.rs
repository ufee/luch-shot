use std::path::{Path, PathBuf};

use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::UI::Shell::{FOLDERID_Downloads, KF_FLAG_DEFAULT, SHGetKnownFolderPath};
use windows::core::PWSTR;

use crate::capture::{Frame, Rect};

/// Папка «Загрузки» из системы; при ошибке — %USERPROFILE%\Downloads.
pub fn downloads_dir() -> PathBuf {
    unsafe {
        if let Ok(pw) = SHGetKnownFolderPath(&FOLDERID_Downloads, KF_FLAG_DEFAULT, None) {
            let text = pwstr_to_string(pw);
            CoTaskMemFree(Some(pw.0 as *const _));
            if let Some(t) = text
                && !t.is_empty()
            {
                return PathBuf::from(t);
            }
        }
    }
    let home = std::env::var_os("USERPROFILE")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    home.join("Downloads")
}

fn pwstr_to_string(pw: PWSTR) -> Option<String> {
    if pw.0.is_null() {
        return None;
    }
    unsafe {
        let mut len = 0usize;
        while *pw.0.add(len) != 0 {
            len += 1;
        }
        Some(String::from_utf16_lossy(std::slice::from_raw_parts(
            pw.0, len,
        )))
    }
}

/// Сохраняет PNG: `<prefix>_ГГГГ-ММ-ДД_ЧЧ-ММ-СС.png`, при совпадении — `-1`, `-2`, ...
pub fn save_png(frame: &Frame, area: Rect, dir: &Path, prefix: &str) -> Result<PathBuf, String> {
    let png = frame.png(area)?;
    std::fs::create_dir_all(dir).map_err(|e| format!("{dir:?}: {e}"))?;

    let prefix = if prefix.trim().is_empty() {
        "luch"
    } else {
        prefix.trim()
    };
    let stem = format!("{prefix}_{}", crate::log::file_stamp());
    let mut path = dir.join(format!("{stem}.png"));
    let mut n = 1;
    while path.exists() {
        path = dir.join(format!("{stem}-{n}.png"));
        n += 1;
        if n > 999 {
            return Err("слишком много файлов с таким именем".into());
        }
    }
    std::fs::write(&path, png).map_err(|e| format!("{path:?}: {e}"))?;
    Ok(path)
}
