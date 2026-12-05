use serde::{Deserialize, Serialize};
use std::path::PathBuf;

pub const COLORS: [&str; 10] = [
    "#FFFFFF", "#E11D1D", "#FF8A00", "#FFE000", "#22C55E", "#2F86FF", "#9B5CFF", "#7A4E24",
    "#9CA3AF", "#141821",
];

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct Tools {
    pub shape: String,
    pub pencil_width: u8,
    pub arrow_width: u8,
    /// The arrow tool draws a head; without it, a plain line.
    pub arrow_head: bool,
    pub rect_width: u8,
    pub text_size: u8,
}

impl Default for Tools {
    fn default() -> Self {
        Tools {
            shape: "rect".into(),
            pencil_width: 2,
            arrow_width: 2,
            arrow_head: true,
            rect_width: 2,
            text_size: 16,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct Config {
    pub color: String,
    pub save_dir: String,
    pub filename_prefix: String,
    pub autostart: bool,
    pub hotkey: String,
    pub copy_after_capture: bool,
    /// Draw the beam over the selection.
    pub beam: bool,
    pub tools: Tools,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            color: COLORS[1].into(),
            save_dir: "%USERPROFILE%\\Downloads".into(),
            filename_prefix: "luch".into(),
            autostart: true,
            hotkey: "PrintScreen".into(),
            copy_after_capture: false,
            beam: true,
            tools: Tools::default(),
        }
    }
}

impl Config {
    pub fn dir() -> PathBuf {
        let base = std::env::var_os("APPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."));
        base.join("Luch")
    }

    pub fn path() -> PathBuf {
        Self::dir().join("config.json")
    }

    /// Returns the config and a flag telling whether the file already existed.
    pub fn load() -> (Config, bool) {
        match std::fs::read_to_string(Self::path()) {
            Ok(text) => match serde_json::from_str::<Config>(&text) {
                Ok(cfg) => (cfg, true),
                Err(e) => {
                    crate::log::warn(&format!(
                        "config.json повреждён ({e}), беру значения по умолчанию"
                    ));
                    (Config::default(), true)
                }
            },
            Err(_) => (Config::default(), false),
        }
    }

    pub fn save(&self) -> Result<(), String> {
        let dir = Self::dir();
        std::fs::create_dir_all(&dir).map_err(|e| format!("{dir:?}: {e}"))?;
        let tmp = dir.join("config.json.tmp");
        let body = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        std::fs::write(&tmp, body).map_err(|e| format!("{tmp:?}: {e}"))?;
        std::fs::rename(&tmp, Self::path()).map_err(|e| format!("{e}"))
    }

    pub fn color_index(&self) -> usize {
        COLORS
            .iter()
            .position(|c| c.eq_ignore_ascii_case(&self.color))
            .unwrap_or(1)
    }

    pub fn color_argb(&self) -> u32 {
        0xFF00_0000 | parse_hex(COLORS[self.color_index()])
    }

    pub fn set_color_index(&mut self, idx: usize) {
        if idx < COLORS.len() {
            self.color = COLORS[idx].to_string();
        }
    }

    pub fn save_path(&self) -> PathBuf {
        expand_vars(&self.save_dir)
    }
}

pub fn parse_hex(s: &str) -> u32 {
    u32::from_str_radix(s.trim_start_matches('#'), 16).unwrap_or(0xE1_1D_1D)
}

pub fn expand_vars(raw: &str) -> PathBuf {
    let mut out = String::with_capacity(raw.len());
    let mut rest = raw;
    while let Some(start) = rest.find('%') {
        out.push_str(&rest[..start]);
        let tail = &rest[start + 1..];
        match tail.find('%') {
            Some(end) => {
                let name = &tail[..end];
                let value = std::env::var_os(name).map(|v| v.to_string_lossy().to_string());
                match value {
                    Some(v) => out.push_str(&v),
                    None => {
                        out.push('%');
                        out.push_str(name);
                        out.push('%');
                    }
                }
                rest = &tail[end + 1..];
            }
            None => {
                out.push_str(&rest[start..]);
                rest = "";
                break;
            }
        }
    }
    out.push_str(rest);
    PathBuf::from(out)
}
