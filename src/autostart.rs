use std::path::PathBuf;

use windows::Win32::System::Registry::{
    HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_SZ, RegDeleteKeyValueW, RegGetValueW, RegSetKeyValueW,
};

use crate::winutil::{pcw, wide};

const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const VALUE_NAME: &str = "Luch";

pub fn exe_path() -> Option<PathBuf> {
    std::env::current_exe().ok()
}

pub fn command_line() -> Option<String> {
    let exe = exe_path()?;
    Some(format!("\"{}\" --autostart", exe.display()))
}

pub fn is_enabled() -> bool {
    unsafe {
        let key = wide(RUN_KEY);
        let value = wide(VALUE_NAME);
        RegGetValueW(
            HKEY_CURRENT_USER,
            pcw(&key),
            pcw(&value),
            RRF_RT_REG_SZ,
            None,
            None,
            None,
        )
        .ok()
        .is_ok()
    }
}

pub fn set_enabled(on: bool) -> Result<(), String> {
    unsafe {
        let key = wide(RUN_KEY);
        let value = wide(VALUE_NAME);

        if on {
            let Some(cmd) = command_line() else {
                return Err("не удалось определить путь к exe".into());
            };
            let data = wide(&cmd);
            let bytes = (data.len() * 2) as u32;
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                pcw(&key),
                pcw(&value),
                REG_SZ.0,
                Some(data.as_ptr() as *const core::ffi::c_void),
                bytes,
            )
            .ok()
            .map_err(|e| format!("RegSetKeyValueW: {e}"))
        } else {
            let err = RegDeleteKeyValueW(HKEY_CURRENT_USER, pcw(&key), pcw(&value));
            // 2 = ERROR_FILE_NOT_FOUND: the value is already absent
            match err.0 {
                0 | 2 => Ok(()),
                _ => Err(format!("RegDeleteKeyValueW: {err:?}")),
            }
        }
    }
}
