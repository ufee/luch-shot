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
    /// The steps' badge: `circle` or `square`.
    pub step_shape: String,
    /// How the mosaic hides an area: `pixel` blocks or a `blur`.
    pub mosaic: String,
}

impl Default for Tools {
    fn default() -> Self {
        Tools {
            shape: "rect".into(),
            pencil_width: 2,
            arrow_width: 3,
            arrow_head: true,
            rect_width: 3,
            text_size: 24,
            step_shape: "circle".into(),
            mosaic: "pixel".into(),
        }
    }
}

/// The config format written by this build; see `Config::migrate`.
const CONFIG_VERSION: u32 = 3;

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct Config {
    /// Format of the file; a file without it (0) predates the versions.
    #[serde(default)]
    pub version: u32,
    pub color: String,
    pub save_dir: String,
    pub filename_prefix: String,
    pub autostart: bool,
    pub hotkey: String,
    pub copy_after_capture: bool,
    /// Draw the beam over the selection.
    pub beam: bool,
    /// A tray notification after a copy to the clipboard.
    pub notify_copy: bool,
    pub tools: Tools,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            version: CONFIG_VERSION,
            color: COLORS[1].into(),
            save_dir: String::new(),
            filename_prefix: "luch".into(),
            autostart: true,
            hotkey: "PrintScreen".into(),
            copy_after_capture: false,
            beam: true,
            notify_copy: false,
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
            Ok(text) => match Self::parse(&text) {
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

    /// Reads a config file and brings it to the current format.
    fn parse(text: &str) -> Result<Config, serde_json::Error> {
        let mut cfg = serde_json::from_str::<Config>(text)?;
        cfg.migrate();
        Ok(cfg)
    }

    /// Moves an older file to the current format. The caller saves the result.
    fn migrate(&mut self) {
        if self.version < 1 {
            // v26.12.1 made the arrow and the rectangle thicker: the old default 2
            // becomes the new one, a width set by hand stays
            let defaults = Tools::default();
            for (width, new) in [
                (&mut self.tools.arrow_width, defaults.arrow_width),
                (&mut self.tools.rect_width, defaults.rect_width),
            ] {
                if *width == 2 {
                    *width = new;
                }
            }
        }
        if self.version < 2 && self.tools.text_size == 16 {
            // v26.12.3 made the medium text size the default: the old default moves to it
            self.tools.text_size = Tools::default().text_size;
        }
        if self.version < 3
            && self
                .save_dir
                .trim()
                .eq_ignore_ascii_case("%USERPROFILE%\\Downloads")
        {
            // the default save_dir is empty now: the system Downloads folder, which the
            // user may have moved to another drive; the old default moves to it
            self.save_dir.clear();
        }
        self.version = CONFIG_VERSION;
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_default_widths_move_to_the_new_ones() {
        let old = r#"{ "tools": { "arrow_width": 2, "rect_width": 2, "pencil_width": 2 } }"#;
        let cfg = Config::parse(old).unwrap();
        assert_eq!(cfg.version, CONFIG_VERSION);
        assert_eq!(cfg.tools.arrow_width, Tools::default().arrow_width);
        assert_eq!(cfg.tools.rect_width, Tools::default().rect_width);
        assert_eq!(cfg.tools.pencil_width, 2);
    }

    #[test]
    fn migration_keeps_widths_set_by_hand_and_runs_once() {
        let old = r#"{ "tools": { "arrow_width": 5, "rect_width": 1 } }"#;
        let cfg = Config::parse(old).unwrap();
        assert_eq!((cfg.tools.arrow_width, cfg.tools.rect_width), (5, 1));
        // a current file keeps a width of 2 the user picked after the migration
        let current = r#"{ "version": 2, "tools": { "arrow_width": 2, "rect_width": 2 } }"#;
        let cfg = Config::parse(current).unwrap();
        assert_eq!((cfg.tools.arrow_width, cfg.tools.rect_width), (2, 2));
    }

    #[test]
    fn old_default_text_size_moves_to_the_medium_one_once() {
        let old = r#"{ "version": 1, "tools": { "text_size": 16 } }"#;
        assert_eq!(Config::parse(old).unwrap().tools.text_size, 24);
        let by_hand = r#"{ "version": 1, "tools": { "text_size": 36 } }"#;
        assert_eq!(Config::parse(by_hand).unwrap().tools.text_size, 36);
        // the small size picked after the migration stays
        let current = r#"{ "version": 2, "tools": { "text_size": 16 } }"#;
        assert_eq!(Config::parse(current).unwrap().tools.text_size, 16);
    }

    #[test]
    fn old_default_downloads_folder_moves_to_the_system_one_once() {
        // the old default was written into every config; empty means the system
        // Downloads folder, which the user may have moved
        let old = r#"{ "version": 2, "save_dir": "%USERPROFILE%\\Downloads" }"#;
        let cfg = Config::parse(old).unwrap();
        assert_eq!(cfg.version, CONFIG_VERSION);
        assert!(cfg.save_dir.is_empty());
        // a folder set by hand stays
        let by_hand = r#"{ "version": 2, "save_dir": "D:\\Shots" }"#;
        assert_eq!(Config::parse(by_hand).unwrap().save_dir, "D:\\Shots");
        // a current file keeps the path picked after the migration
        let current = r#"{ "version": 3, "save_dir": "%USERPROFILE%\\Downloads" }"#;
        assert_eq!(
            Config::parse(current).unwrap().save_dir,
            "%USERPROFILE%\\Downloads"
        );
    }

    #[test]
    fn a_new_config_needs_no_migration() {
        let text = serde_json::to_string(&Config::default()).unwrap();
        let cfg = Config::parse(&text).unwrap();
        assert_eq!(cfg.version, CONFIG_VERSION);
        assert_eq!(cfg.tools.arrow_width, Tools::default().arrow_width);
        assert!(cfg.save_dir.is_empty());
    }

    #[test]
    fn a_tool_remembered_by_an_older_version_is_ignored() {
        // v26.12.1..v26.12.3 opened a new capture with the last tool; the key is gone now
        let old = r#"{ "version": 2, "tools": { "tool": "arrow", "arrow_width": 4 } }"#;
        let cfg = Config::parse(old).unwrap();
        assert_eq!(cfg.tools.arrow_width, 4);
        assert!(
            !serde_json::to_string(&cfg.tools)
                .unwrap()
                .contains("\"tool\"")
        );
    }
}
