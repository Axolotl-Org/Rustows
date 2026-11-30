use std::ptr::{null, null_mut};

use windows_sys::Win32::Foundation::{HWND, LPARAM, RECT, WPARAM};
use windows_sys::Win32::System::LibraryLoader::LoadLibraryW;
use windows_sys::Win32::UI::Controls::{
    SetWindowTheme, EM_GETLINECOUNT, EM_GETMODIFY, EM_LINEFROMCHAR, EM_LINEINDEX, EM_REPLACESEL,
    EM_SCROLLCARET, EM_SETMODIFY, EM_SETRECT,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::SetFocus;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DestroyWindow, GetWindowLongPtrW, MoveWindow, SendMessageW, SetWindowTextW,
    ES_AUTOHSCROLL, ES_AUTOVSCROLL, ES_MULTILINE, ES_NOHIDESEL, ES_WANTRETURN, GWL_EXSTYLE,
    WS_CHILD, WS_HSCROLL, WS_VISIBLE, WS_VSCROLL,
};

// RichEdit 4.1 (MSFTEDIT) Win32 constants & ABI-exact structs
const WM_USER: u32 = 0x0400;
const EM_EXGETSEL: u32 = WM_USER + 52;
const EM_EXLIMITTEXT: u32 = WM_USER + 53;
const EM_EXSETSEL: u32 = WM_USER + 55;
const EM_SETBKGNDCOLOR: u32 = WM_USER + 67;
const EM_SETCHARFORMAT: u32 = WM_USER + 68;
const EM_SETEVENTMASK: u32 = WM_USER + 69;
const EM_SETTARGETDEVICE: u32 = WM_USER + 72;
const EM_SETTEXTMODE: u32 = WM_USER + 89;
const EM_GETTEXTEX: u32 = WM_USER + 94;
const EM_GETTEXTLENGTHEX: u32 = WM_USER + 95;

const TM_PLAINTEXT: u32 = 1;
const ENM_CHANGE: u32 = 0x0000_0001;
const ENM_SELCHANGE: u32 = 0x0008_0000;
pub const EN_SELCHANGE: u32 = 0x0702;

const SCF_DEFAULT: u32 = 0x0000;
const SCF_ALL: u32 = 0x0004;
const CFM_FACE: u32 = 0x2000_0000;
const CFM_SIZE: u32 = 0x8000_0000;
const CFM_COLOR: u32 = 0x4000_0000;

const GTL_DEFAULT: u32 = 0;
const GTL_NUMCHARS: u32 = 8;

#[allow(non_snake_case)]
#[repr(C)]
struct CHARRANGE {
    cpMin: i32,
    cpMax: i32,
}

#[allow(non_snake_case)]
#[repr(C)]
struct CHARFORMAT2W {
    cbSize: u32,
    dwMask: u32,
    dwEffects: u32,
    yHeight: i32,
    yOffset: i32,
    crTextColor: u32,
    bCharSet: u8,
    bPitchAndFamily: u8,
    szFaceName: [u16; 32],
    wWeight: u16,
    sSpacing: i16,
    crBackColor: u32,
    lcid: u32,
    dwCookie: u32,
    sStyle: i16,
    wKerning: u16,
    bUnderlineType: u8,
    bAnimation: u8,
    bRevAuthor: u8,
    bUnderlineColor: u8,
}

#[repr(C)]
struct GETTEXTLENGTHEX {
    flags: u32,
    codepage: u32,
}

#[allow(non_snake_case)]
#[repr(C)]
struct GETTEXTEX {
    cb: u32,
    flags: u32,
    codepage: u32,
    lpDefaultChar: *const u8,
    lpUsedDefChar: *mut i32,
}

use crate::theme::ThemePalette;

pub const ID_EDITOR: usize = 1001;

pub fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

pub struct Editor {
    pub hwnd: HWND,
}

impl Editor {
    pub fn create(parent: HWND, hinstance: isize) -> Self {
        unsafe {
            let dll = to_wide("msftedit.dll");
            LoadLibraryW(dll.as_ptr());

            let class_name = to_wide("RICHEDIT50W");
            let style = WS_CHILD
                | WS_VISIBLE
                | WS_VSCROLL
                | WS_HSCROLL
                | (ES_MULTILINE as u32)
                | (ES_AUTOVSCROLL as u32)
                | (ES_AUTOHSCROLL as u32)
                | (ES_WANTRETURN as u32)
                | (ES_NOHIDESEL as u32);

            let hwnd = CreateWindowExW(
                0,
                class_name.as_ptr(),
                null(),
                style,
                0,
                0,
                100,
                100,
                parent,
                ID_EDITOR as _,
                hinstance as _,
                null(),
            );

            // Plain text mode only (no rich formatting paste)
            SendMessageW(hwnd, EM_SETTEXTMODE, TM_PLAINTEXT as WPARAM, 0);
            // Allow huge files (~2GB theoretical limit)
            SendMessageW(hwnd, EM_EXLIMITTEXT, 0, 0x7FFF_FFFE);
            // Listen for text change & selection/caret movement
            SendMessageW(
                hwnd,
                EM_SETEVENTMASK,
                0,
                (ENM_CHANGE | ENM_SELCHANGE) as LPARAM,
            );

            let _ = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
            Self { hwnd }
        }
    }

    pub fn focus(&self) {
        unsafe {
            SetFocus(self.hwnd);
        }
    }

    pub fn resize(&self, x: i32, y: i32, w: i32, h: i32, dpi: u32) {
        unsafe {
            MoveWindow(self.hwnd, x, y, w.max(0), h.max(0), 1);

            let pad_x = ((22 * dpi) / 96) as i32;
            let pad_y = ((14 * dpi) / 96) as i32;
            let rc = RECT {
                left: pad_x,
                top: pad_y,
                right: (w - pad_x).max(pad_x + 10),
                bottom: (h - pad_y).max(pad_y + 10),
            };
            SendMessageW(self.hwnd, EM_SETRECT, 0, &rc as *const RECT as LPARAM);
        }
    }

    pub fn set_word_wrap(&self, wrap: bool) {
        unsafe {
            SendMessageW(self.hwnd, EM_SETTARGETDEVICE, 0, if wrap { 0 } else { 1 });
        }
    }

    pub fn apply_theme(&self, palette: ThemePalette, font_size_pt: i32) {
        unsafe {
            // Editor background
            SendMessageW(self.hwnd, EM_SETBKGNDCOLOR, 0, palette.editor_bg as LPARAM);

            // Native Windows 11 dark/light scrollbars
            let theme_name = if palette.is_dark {
                to_wide("DarkMode_Explorer")
            } else {
                to_wide("Explorer")
            };
            SetWindowTheme(self.hwnd, theme_name.as_ptr(), null());

            // Font & foreground text color
            let mut cf: CHARFORMAT2W = std::mem::zeroed();
            cf.cbSize = std::mem::size_of::<CHARFORMAT2W>() as u32;
            cf.dwMask = CFM_COLOR | CFM_FACE | CFM_SIZE;
            cf.dwEffects = 0;
            cf.yHeight = font_size_pt * 20; // twips (1 pt = 20 twips)
            cf.crTextColor = palette.editor_fg;

            let face = to_wide("Consolas");
            let copy_len = face.len().min(cf.szFaceName.len());
            cf.szFaceName[..copy_len].copy_from_slice(&face[..copy_len]);

            // Preserve modified flag since SCF_ALL can mark RichEdit dirty
            let was_modified = self.is_modified();
            SendMessageW(
                self.hwnd,
                EM_SETCHARFORMAT,
                SCF_DEFAULT as WPARAM,
                &cf as *const CHARFORMAT2W as LPARAM,
            );
            SendMessageW(
                self.hwnd,
                EM_SETCHARFORMAT,
                SCF_ALL as WPARAM,
                &cf as *const CHARFORMAT2W as LPARAM,
            );
            self.set_modified(was_modified);
        }
    }

    pub fn set_text(&self, text: &str, palette: ThemePalette, font_size_pt: i32) {
        unsafe {
            let wide = to_wide(text);
            SetWindowTextW(self.hwnd, wide.as_ptr());
            self.set_modified(false);
            self.apply_theme(palette, font_size_pt);
            // Reset cursor to start
            let cr = CHARRANGE { cpMin: 0, cpMax: 0 };
            SendMessageW(self.hwnd, EM_EXSETSEL, 0, &cr as *const CHARRANGE as LPARAM);
        }
    }

    pub fn get_text(&self) -> String {
        unsafe {
            let gtl = GETTEXTLENGTHEX {
                flags: GTL_DEFAULT | GTL_NUMCHARS,
                codepage: 1200, // UTF-16
            };
            let len = SendMessageW(
                self.hwnd,
                EM_GETTEXTLENGTHEX,
                &gtl as *const GETTEXTLENGTHEX as WPARAM,
                0,
            );
            if len <= 0 {
                return String::new();
            }
            let cap = (len as usize) + 2;
            let mut buf = vec![0u16; cap];
            let gt = GETTEXTEX {
                cb: (cap * 2) as u32,
                flags: 0,
                codepage: 1200,
                lpDefaultChar: null(),
                lpUsedDefChar: null_mut(),
            };
            let copied = SendMessageW(
                self.hwnd,
                EM_GETTEXTEX,
                &gt as *const GETTEXTEX as WPARAM,
                buf.as_mut_ptr() as LPARAM,
            );
            let actual = (copied.max(0) as usize).min(buf.len());
            String::from_utf16_lossy(&buf[..actual])
        }
    }

    pub fn is_modified(&self) -> bool {
        unsafe { SendMessageW(self.hwnd, EM_GETMODIFY, 0, 0) != 0 }
    }

    pub fn set_modified(&self, modified: bool) {
        unsafe {
            SendMessageW(self.hwnd, EM_SETMODIFY, if modified { 1 } else { 0 }, 0);
        }
    }

    pub fn insert_text_at_caret(&self, text: &str) {
        unsafe {
            let wide = to_wide(text);
            SendMessageW(self.hwnd, EM_REPLACESEL, 1, wide.as_ptr() as LPARAM);
        }
    }

    pub fn get_selection(&self) -> (i32, i32) {
        unsafe {
            let mut cr = CHARRANGE { cpMin: 0, cpMax: 0 };
            SendMessageW(
                self.hwnd,
                EM_EXGETSEL,
                0,
                &mut cr as *mut CHARRANGE as LPARAM,
            );
            (cr.cpMin, cr.cpMax)
        }
    }

    pub fn set_selection(&self, start: i32, end: i32) {
        unsafe {
            let cr = CHARRANGE {
                cpMin: start,
                cpMax: end,
            };
            SendMessageW(self.hwnd, EM_EXSETSEL, 0, &cr as *const CHARRANGE as LPARAM);
            SendMessageW(self.hwnd, EM_SCROLLCARET, 0, 0);
        }
    }

    pub fn cursor_stats(&self) -> (usize, usize, usize, usize) {
        unsafe {
            let (_, end) = self.get_selection();
            let line = SendMessageW(self.hwnd, EM_LINEFROMCHAR, end as WPARAM, 0).max(0) as usize;
            let line_start =
                SendMessageW(self.hwnd, EM_LINEINDEX, line as WPARAM, 0).max(0) as i32;
            let col = (end - line_start).max(0) as usize;
            let line_count = SendMessageW(self.hwnd, EM_GETLINECOUNT, 0, 0).max(1) as usize;

            let gtl = GETTEXTLENGTHEX {
                flags: GTL_DEFAULT | GTL_NUMCHARS,
                codepage: 1200,
            };
            let char_count = SendMessageW(
                self.hwnd,
                EM_GETTEXTLENGTHEX,
                &gtl as *const GETTEXTLENGTHEX as WPARAM,
                0,
            )
            .max(0) as usize;

            (line + 1, col + 1, line_count, char_count)
        }
    }

    /// Case-insensitive search using UTF-16 code-unit offsets (matching RichEdit's CHARRANGE).
    pub fn find(&self, query: &str, forward: bool) -> bool {
        if query.is_empty() {
            return false;
        }
        let text = self.get_text();
        let hay_u16: Vec<u16> = text
            .encode_utf16()
            .map(|c| {
                if (b'A' as u16..=b'Z' as u16).contains(&c) {
                    c + 32
                } else {
                    c
                }
            })
            .collect();
        let needle_u16: Vec<u16> = query
            .encode_utf16()
            .map(|c| {
                if (b'A' as u16..=b'Z' as u16).contains(&c) {
                    c + 32
                } else {
                    c
                }
            })
            .collect();

        if needle_u16.is_empty() || needle_u16.len() > hay_u16.len() {
            return false;
        }

        let (sel_start, sel_end) = self.get_selection();
        let nlen = needle_u16.len();

        let found_pos = if forward {
            let start = (sel_end.max(0) as usize).min(hay_u16.len());
            hay_u16[start..]
                .windows(nlen)
                .position(|w| w == needle_u16.as_slice())
                .map(|p| start + p)
                .or_else(|| {
                    // Wrap around from top
                    hay_u16
                        .windows(nlen)
                        .position(|w| w == needle_u16.as_slice())
                })
        } else {
            let limit = (sel_start.max(0) as usize).min(hay_u16.len());
            let before = if limit >= nlen {
                hay_u16[..limit]
                    .windows(nlen)
                    .rposition(|w| w == needle_u16.as_slice())
            } else {
                None
            };
            before.or_else(|| {
                // Wrap around from bottom
                hay_u16
                    .windows(nlen)
                    .rposition(|w| w == needle_u16.as_slice())
            })
        };

        if let Some(pos) = found_pos {
            self.set_selection(pos as i32, (pos + nlen) as i32);
            true
        } else {
            false
        }
    }

    pub fn replace_current(&self, query: &str, replacement: &str) -> bool {
        if query.is_empty() {
            return false;
        }
        let (s, e) = self.get_selection();
        let text = self.get_text();
        let u16s: Vec<u16> = text.encode_utf16().collect();
        let s_idx = (s.max(0) as usize).min(u16s.len());
        let e_idx = (e.max(0) as usize).min(u16s.len());
        if e_idx > s_idx {
            let selected = String::from_utf16_lossy(&u16s[s_idx..e_idx]);
            if selected.eq_ignore_ascii_case(query) {
                self.insert_text_at_caret(replacement);
            }
        }
        self.find(query, true)
    }

    pub fn replace_all(
        &self,
        query: &str,
        replacement: &str,
        palette: ThemePalette,
        font_size_pt: i32,
    ) -> usize {
        if query.is_empty() {
            return 0;
        }
        let text = self.get_text();
        let lower_text = text.to_lowercase();
        let lower_query = query.to_lowercase();
        if lower_query.is_empty() {
            return 0;
        }

        // Only safe for ASCII/same-length case folding; do char-safe search if lengths match,
        // otherwise fallback to exact match.
        let mut count = 0usize;
        if lower_text.len() == text.len() {
            let mut result = String::with_capacity(text.len());
            let mut last = 0usize;
            for (idx, _) in lower_text.match_indices(&lower_query) {
                result.push_str(&text[last..idx]);
                result.push_str(replacement);
                last = idx + lower_query.len();
                count += 1;
            }
            if count > 0 {
                result.push_str(&text[last..]);
                self.set_text(&result, palette, font_size_pt);
                self.set_modified(true);
            }
        } else {
            count = text.matches(query).count();
            if count > 0 {
                let result = text.replace(query, replacement);
                self.set_text(&result, palette, font_size_pt);
                self.set_modified(true);
            }
        }
        count
    }

    pub fn destroy(&self) {
        unsafe {
            if !self.hwnd.is_null() {
                DestroyWindow(self.hwnd);
            }
        }
    }
}
