use std::fs;
use std::path::PathBuf;

use crate::theme::ThemeId;

#[derive(Debug, Clone)]
pub struct AppConfig {
    pub theme: ThemeId,
    pub font_size_pt: i32,
    pub word_wrap: bool,
    pub show_status_bar: bool,
    pub width: i32,
    pub height: i32,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            theme: ThemeId::Dark,
            font_size_pt: 11,
            word_wrap: true,
            show_status_bar: true,
            width: 960,
            height: 660,
        }
    }
}

impl AppConfig {
    fn path() -> Option<PathBuf> {
        let appdata = std::env::var_os("APPDATA")?;
        Some(PathBuf::from(appdata).join("RustPad").join("config.ini"))
    }

    pub fn load() -> Self {
        let mut cfg = Self::default();
        let Some(path) = Self::path() else {
            return cfg;
        };
        let Ok(content) = fs::read_to_string(&path) else {
            return cfg;
        };

        for line in content.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') || line.starts_with(';') {
                continue;
            }
            let Some((k, v)) = line.split_once('=') else {
                continue;
            };
            let k = k.trim();
            let v = v.trim();
            match k {
                "theme" => {
                    if let Some(t) = ThemeId::from_str(v) {
                        cfg.theme = t;
                    }
                }
                "font_size_pt" => {
                    if let Ok(n) = v.parse::<i32>() {
                        cfg.font_size_pt = n.clamp(7, 48);
                    }
                }
                "word_wrap" => {
                    cfg.word_wrap = matches!(v, "1" | "true" | "yes");
                }
                "show_status_bar" => {
                    cfg.show_status_bar = matches!(v, "1" | "true" | "yes");
                }
                "width" => {
                    if let Ok(n) = v.parse::<i32>() {
                        cfg.width = n.clamp(420, 3840);
                    }
                }
                "height" => {
                    if let Ok(n) = v.parse::<i32>() {
                        cfg.height = n.clamp(300, 2160);
                    }
                }
                _ => {}
            }
        }
        cfg
    }

    pub fn save(&self) {
        let Some(path) = Self::path() else {
            return;
        };
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let body = format!(
            "theme={}\nfont_size_pt={}\nword_wrap={}\nshow_status_bar={}\nwidth={}\nheight={}\n",
            self.theme.as_str(),
            self.font_size_pt,
            if self.word_wrap { "true" } else { "false" },
            if self.show_status_bar { "true" } else { "false" },
            self.width,
            self.height,
        );
        let _ = fs::write(path, body);
    }
}
