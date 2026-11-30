/// Win32 COLORREF helper (0x00BBGGRR).
pub const fn rgb(r: u8, g: u8, b: u8) -> u32 {
    (r as u32) | ((g as u32) << 8) | ((b as u32) << 16)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThemeId {
    Light,
    Dark,
    Amoled,
    Sepia,
    Nord,
}

impl ThemeId {
    pub const ALL: [ThemeId; 5] = [
        ThemeId::Light,
        ThemeId::Dark,
        ThemeId::Amoled,
        ThemeId::Sepia,
        ThemeId::Nord,
    ];

    pub const fn as_str(self) -> &'static str {
        match self {
            ThemeId::Light => "light",
            ThemeId::Dark => "dark",
            ThemeId::Amoled => "amoled",
            ThemeId::Sepia => "sepia",
            ThemeId::Nord => "nord",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            ThemeId::Light => "Light",
            ThemeId::Dark => "Dark",
            ThemeId::Amoled => "AMOLED",
            ThemeId::Sepia => "Sepia",
            ThemeId::Nord => "Nord",
        }
    }

    pub fn from_str(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "light" => Some(ThemeId::Light),
            "dark" => Some(ThemeId::Dark),
            "amoled" | "black" | "oled" => Some(ThemeId::Amoled),
            "sepia" | "warm" => Some(ThemeId::Sepia),
            "nord" => Some(ThemeId::Nord),
            _ => None,
        }
    }

    pub const fn next(self) -> Self {
        match self {
            ThemeId::Light => ThemeId::Dark,
            ThemeId::Dark => ThemeId::Amoled,
            ThemeId::Amoled => ThemeId::Sepia,
            ThemeId::Sepia => ThemeId::Nord,
            ThemeId::Nord => ThemeId::Light,
        }
    }

    pub const fn palette(self) -> ThemePalette {
        match self {
            ThemeId::Light => ThemePalette {
                is_dark: false,
                caption_bg: rgb(0xF6, 0xF6, 0xF7),
                caption_text: rgb(0x18, 0x18, 0x1B),
                chrome_bg: rgb(0xF6, 0xF6, 0xF7),
                editor_bg: rgb(0xFF, 0xFF, 0xFF),
                editor_fg: rgb(0x18, 0x18, 0x1B),
                ui_fg: rgb(0x3F, 0x3F, 0x46),
                ui_muted: rgb(0x71, 0x71, 0x7A),
                border: rgb(0xE4, 0xE4, 0xE7),
                btn_hover: rgb(0xE4, 0xE4, 0xE7),
                btn_active_bg: rgb(0x18, 0x18, 0x1B),
                btn_active_fg: rgb(0xFF, 0xFF, 0xFF),
                input_bg: rgb(0xFF, 0xFF, 0xFF),
                swatch: rgb(0xFF, 0xFF, 0xFF),
            },
            ThemeId::Dark => ThemePalette {
                is_dark: true,
                caption_bg: rgb(0x11, 0x11, 0x13),
                caption_text: rgb(0xE4, 0xE4, 0xE7),
                chrome_bg: rgb(0x11, 0x11, 0x13),
                editor_bg: rgb(0x18, 0x18, 0x1B),
                editor_fg: rgb(0xE4, 0xE4, 0xE7),
                ui_fg: rgb(0xD4, 0xD4, 0xD8),
                ui_muted: rgb(0x71, 0x71, 0x7A),
                border: rgb(0x27, 0x27, 0x2A),
                btn_hover: rgb(0x27, 0x27, 0x2A),
                btn_active_bg: rgb(0x3B, 0x82, 0xF6),
                btn_active_fg: rgb(0xFF, 0xFF, 0xFF),
                input_bg: rgb(0x1F, 0x1F, 0x23),
                swatch: rgb(0x27, 0x27, 0x2A),
            },
            ThemeId::Amoled => ThemePalette {
                is_dark: true,
                caption_bg: rgb(0x00, 0x00, 0x00),
                caption_text: rgb(0xF4, 0xF4, 0xF5),
                chrome_bg: rgb(0x00, 0x00, 0x00),
                editor_bg: rgb(0x00, 0x00, 0x00),
                editor_fg: rgb(0xF4, 0xF4, 0xF5),
                ui_fg: rgb(0xD4, 0xD4, 0xD8),
                ui_muted: rgb(0x63, 0x63, 0x6E),
                border: rgb(0x1C, 0x1C, 0x1F),
                btn_hover: rgb(0x18, 0x18, 0x1B),
                btn_active_bg: rgb(0xF4, 0xF4, 0xF5),
                btn_active_fg: rgb(0x00, 0x00, 0x00),
                input_bg: rgb(0x0C, 0x0C, 0x0E),
                swatch: rgb(0x00, 0x00, 0x00),
            },
            ThemeId::Sepia => ThemePalette {
                is_dark: false,
                caption_bg: rgb(0xEB, 0xE3, 0xD2),
                caption_text: rgb(0x3B, 0x31, 0x26),
                chrome_bg: rgb(0xEB, 0xE3, 0xD2),
                editor_bg: rgb(0xF5, 0xEF, 0xE2),
                editor_fg: rgb(0x3B, 0x31, 0x26),
                ui_fg: rgb(0x57, 0x49, 0x3A),
                ui_muted: rgb(0x8C, 0x7B, 0x66),
                border: rgb(0xDD, 0xD3, 0xBE),
                btn_hover: rgb(0xDF, 0xD5, 0xC0),
                btn_active_bg: rgb(0x8A, 0x5A, 0x2B),
                btn_active_fg: rgb(0xFD, 0xFA, 0xF5),
                input_bg: rgb(0xFA, 0xF6, 0xEC),
                swatch: rgb(0xE8, 0xD8, 0xB8),
            },
            ThemeId::Nord => ThemePalette {
                is_dark: true,
                caption_bg: rgb(0x24, 0x29, 0x33),
                caption_text: rgb(0xEC, 0xEF, 0xF4),
                chrome_bg: rgb(0x24, 0x29, 0x33),
                editor_bg: rgb(0x2E, 0x34, 0x40),
                editor_fg: rgb(0xEC, 0xEF, 0xF4),
                ui_fg: rgb(0xD8, 0xDE, 0xE9),
                ui_muted: rgb(0x7B, 0x88, 0xA1),
                border: rgb(0x3B, 0x42, 0x52),
                btn_hover: rgb(0x3B, 0x42, 0x52),
                btn_active_bg: rgb(0x88, 0xC0, 0xD0),
                btn_active_fg: rgb(0x1E, 0x22, 0x2A),
                input_bg: rgb(0x3B, 0x42, 0x52),
                swatch: rgb(0x5E, 0x81, 0xAC),
            },
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct ThemePalette {
    pub is_dark: bool,
    pub caption_bg: u32,
    pub caption_text: u32,
    pub chrome_bg: u32,
    pub editor_bg: u32,
    pub editor_fg: u32,
    pub ui_fg: u32,
    pub ui_muted: u32,
    pub border: u32,
    pub btn_hover: u32,
    pub btn_active_bg: u32,
    pub btn_active_fg: u32,
    pub input_bg: u32,
    pub swatch: u32,
}
