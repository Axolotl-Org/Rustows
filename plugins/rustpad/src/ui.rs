use std::ffi::c_void;

use windows_sys::Win32::Foundation::{HWND, RECT};
use windows_sys::Win32::Graphics::Dwm::DwmSetWindowAttribute;
use windows_sys::Win32::Graphics::Gdi::{
    BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, CreateFontW, CreatePen, CreateSolidBrush,
    DeleteDC, DeleteObject, DrawTextW, Ellipse, FillRect, GetTextExtentPoint32W, LineTo, MoveToEx,
    RoundRect, SelectObject, SetBkMode, SetTextColor, CLEARTYPE_QUALITY, DEFAULT_CHARSET,
    DEFAULT_PITCH, DT_CENTER, DT_LEFT, DT_RIGHT, DT_SINGLELINE, DT_VCENTER, FF_SWISS,
    FW_MEDIUM, FW_NORMAL, FW_SEMIBOLD, HFONT, NULL_PEN, OUT_DEFAULT_PRECIS, PS_SOLID, SRCCOPY,
    TRANSPARENT, GetStockObject,
};

use crate::editor::to_wide;
use crate::theme::{ThemeId, ThemePalette};

// Windows 11 DWM attributes
const DWMWA_USE_IMMERSIVE_DARK_MODE: u32 = 20;
const DWMWA_BORDER_COLOR: u32 = 34;
const DWMWA_CAPTION_COLOR: u32 = 35;
const DWMWA_TEXT_COLOR: u32 = 36;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ButtonAction {
    New,
    Open,
    Save,
    Find,
    WordWrap,
    Theme(ThemeId),
    FindPrev,
    FindNext,
    ReplaceOne,
    ReplaceAll,
    CloseFind,
}

#[derive(Clone, Copy)]
pub struct UiButton {
    pub rect: RECT,
    pub action: ButtonAction,
    pub label: &'static str,
    pub active: bool,
    pub swatch: Option<u32>,
}

pub fn scale(px: i32, dpi: u32) -> i32 {
    (px * dpi as i32 + 48) / 96
}

pub fn apply_dwm_theme(hwnd: HWND, palette: ThemePalette) {
    unsafe {
        let dark: u32 = if palette.is_dark { 1 } else { 0 };
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            &dark as *const u32 as *const c_void,
            std::mem::size_of::<u32>() as u32,
        );
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_CAPTION_COLOR,
            &palette.caption_bg as *const u32 as *const c_void,
            std::mem::size_of::<u32>() as u32,
        );
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_TEXT_COLOR,
            &palette.caption_text as *const u32 as *const c_void,
            std::mem::size_of::<u32>() as u32,
        );
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_BORDER_COLOR,
            &palette.border as *const u32 as *const c_void,
            std::mem::size_of::<u32>() as u32,
        );
    }
}

pub fn create_ui_font(dpi: u32, pt: i32, bold: bool) -> HFONT {
    unsafe {
        let height = -((pt * dpi as i32 + 36) / 72);
        let face = to_wide("Segoe UI");
        CreateFontW(
            height,
            0,
            0,
            0,
            if bold { FW_SEMIBOLD as i32 } else { FW_NORMAL as i32 },
            0,
            0,
            0,
            DEFAULT_CHARSET as u32,
            OUT_DEFAULT_PRECIS as u32,
            0,
            CLEARTYPE_QUALITY as u32,
            (DEFAULT_PITCH | FF_SWISS) as u32,
            face.as_ptr(),
        )
    }
}

pub fn create_ui_font_medium(dpi: u32, pt: i32) -> HFONT {
    unsafe {
        let height = -((pt * dpi as i32 + 36) / 72);
        let face = to_wide("Segoe UI");
        CreateFontW(
            height,
            0,
            0,
            0,
            FW_MEDIUM as i32,
            0,
            0,
            0,
            DEFAULT_CHARSET as u32,
            OUT_DEFAULT_PRECIS as u32,
            0,
            CLEARTYPE_QUALITY as u32,
            (DEFAULT_PITCH | FF_SWISS) as u32,
            face.as_ptr(),
        )
    }
}

fn measure_text(hdc: windows_sys::Win32::Graphics::Gdi::HDC, text: &str) -> i32 {
    unsafe {
        let wide: Vec<u16> = text.encode_utf16().collect();
        let mut sz = windows_sys::Win32::Foundation::SIZE { cx: 0, cy: 0 };
        GetTextExtentPoint32W(hdc, wide.as_ptr(), wide.len() as i32, &mut sz);
        sz.cx
    }
}

pub struct ChromeLayout {
    pub topbar_h: i32,
    pub findbar_h: i32,
    pub statusbar_h: i32,
    pub buttons: Vec<UiButton>,
    pub find_input_rect: RECT,
    pub replace_input_rect: RECT,
}

pub fn compute_layout(
    client_w: i32,
    client_h: i32,
    dpi: u32,
    hdc: windows_sys::Win32::Graphics::Gdi::HDC,
    ui_font: HFONT,
    active_theme: ThemeId,
    word_wrap: bool,
    find_open: bool,
    replace_open: bool,
    show_status_bar: bool,
) -> ChromeLayout {
    let topbar_h = scale(38, dpi);
    let findbar_h = if find_open { scale(38, dpi) } else { 0 };
    let statusbar_h = if show_status_bar { scale(26, dpi) } else { 0 };
    let _ = client_h;

    let mut buttons = Vec::with_capacity(16);
    let mut find_input_rect = RECT {
        left: 0,
        top: 0,
        right: 0,
        bottom: 0,
    };
    let mut replace_input_rect = RECT {
        left: 0,
        top: 0,
        right: 0,
        bottom: 0,
    };

    unsafe {
        let old_font = SelectObject(hdc, ui_font);

        let pad_x = scale(12, dpi);
        let btn_h = scale(26, dpi);
        let btn_y = (topbar_h - btn_h) / 2;
        let gap = scale(4, dpi);
        let pill_pad = scale(10, dpi);

        // Right-aligned theme toggle pills (always prioritized so they stay visible)
        let mut right_x = client_w - pad_x;
        let swatch_extra = scale(13, dpi);
        let mut theme_buttons = Vec::with_capacity(ThemeId::ALL.len());
        for &tid in ThemeId::ALL.iter().rev() {
            let tw = measure_text(hdc, tid.label());
            let bw = tw + pill_pad * 2 + swatch_extra;
            let rect = RECT {
                left: right_x - bw,
                top: btn_y,
                right: right_x,
                bottom: btn_y + btn_h,
            };
            theme_buttons.push(UiButton {
                rect,
                action: ButtonAction::Theme(tid),
                label: tid.label(),
                active: tid == active_theme,
                swatch: Some(tid.palette().swatch),
            });
            right_x -= bw + gap;
        }
        theme_buttons.reverse();

        // Left-aligned minimal action buttons (after subtle RustPad brand mark)
        let brand_w = scale(24, dpi);
        let left_limit = right_x - scale(12, dpi);
        let left_items = [
            (ButtonAction::New, "New", false),
            (ButtonAction::Open, "Open", false),
            (ButtonAction::Save, "Save", false),
            (ButtonAction::Find, "Find", find_open),
            (ButtonAction::WordWrap, "Wrap", word_wrap),
        ];

        let mut x = pad_x + brand_w;
        for (action, label, active) in left_items {
            let tw = measure_text(hdc, label);
            let bw = tw + pill_pad * 2;
            if x + bw > left_limit {
                break;
            }
            buttons.push(UiButton {
                rect: RECT {
                    left: x,
                    top: btn_y,
                    right: x + bw,
                    bottom: btn_y + btn_h,
                },
                action,
                label,
                active,
                swatch: None,
            });
            x += bw + gap;
        }

        buttons.extend(theme_buttons);

        // Inline Find / Replace bar layout
        if find_open {
            let fy = topbar_h + (findbar_h - btn_h) / 2;
            let mut fx = pad_x;
            let input_w = if replace_open {
                scale(175, dpi).min((client_w - scale(340, dpi)).max(scale(100, dpi)))
            } else {
                scale(240, dpi).min((client_w - scale(210, dpi)).max(scale(110, dpi)))
            };

            find_input_rect = RECT {
                left: fx,
                top: fy,
                right: fx + input_w,
                bottom: fy + btn_h,
            };
            fx += input_w + scale(6, dpi);

            if replace_open {
                replace_input_rect = RECT {
                    left: fx,
                    top: fy,
                    right: fx + input_w,
                    bottom: fy + btn_h,
                };
                fx += input_w + scale(6, dpi);
            }

            let find_btns: &[(ButtonAction, &str)] = if replace_open {
                &[
                    (ButtonAction::FindPrev, "Prev"),
                    (ButtonAction::FindNext, "Next"),
                    (ButtonAction::ReplaceOne, "Replace"),
                    (ButtonAction::ReplaceAll, "All"),
                ]
            } else {
                &[
                    (ButtonAction::FindPrev, "Prev"),
                    (ButtonAction::FindNext, "Next"),
                ]
            };

            for &(action, label) in find_btns {
                let tw = measure_text(hdc, label);
                let bw = tw + scale(16, dpi);
                buttons.push(UiButton {
                    rect: RECT {
                        left: fx,
                        top: fy,
                        right: fx + bw,
                        bottom: fy + btn_h,
                    },
                    action,
                    label,
                    active: false,
                    swatch: None,
                });
                fx += bw + gap;
            }

            // Close button pinned to right edge of find bar
            let close_w = scale(26, dpi);
            buttons.push(UiButton {
                rect: RECT {
                    left: client_w - pad_x - close_w,
                    top: fy,
                    right: client_w - pad_x,
                    bottom: fy + btn_h,
                },
                action: ButtonAction::CloseFind,
                label: "×",
                active: false,
                swatch: None,
            });
        }

        SelectObject(hdc, old_font);
    }

    ChromeLayout {
        topbar_h,
        findbar_h,
        statusbar_h,
        buttons,
        find_input_rect,
        replace_input_rect,
    }
}

pub fn hit_test_buttons(buttons: &[UiButton], x: i32, y: i32) -> Option<ButtonAction> {
    for b in buttons {
        if x >= b.rect.left && x < b.rect.right && y >= b.rect.top && y < b.rect.bottom {
            return Some(b.action);
        }
    }
    None
}

fn draw_button(
    hdc: windows_sys::Win32::Graphics::Gdi::HDC,
    btn: &UiButton,
    hovered: bool,
    palette: ThemePalette,
    dpi: u32,
) {
    unsafe {
        let radius = scale(12, dpi);
        if btn.active || hovered {
            let bg = if btn.active {
                palette.btn_active_bg
            } else {
                palette.btn_hover
            };
            let brush = CreateSolidBrush(bg);
            let old_brush = SelectObject(hdc, brush);
            let old_pen = SelectObject(hdc, GetStockObject(NULL_PEN));
            RoundRect(
                hdc,
                btn.rect.left,
                btn.rect.top,
                btn.rect.right,
                btn.rect.bottom,
                radius,
                radius,
            );
            SelectObject(hdc, old_brush);
            SelectObject(hdc, old_pen);
            DeleteObject(brush);
        }

        let fg = if btn.active {
            palette.btn_active_fg
        } else {
            palette.ui_fg
        };
        SetTextColor(hdc, fg);

        let mut text_rc = btn.rect;
        if let Some(swatch) = btn.swatch {
            let dot = scale(8, dpi);
            let dx = btn.rect.left + scale(9, dpi);
            let dy = btn.rect.top + (btn.rect.bottom - btn.rect.top - dot) / 2;
            let dot_brush = CreateSolidBrush(swatch);
            let dot_pen = CreatePen(PS_SOLID as i32, 1, palette.border);
            let old_b = SelectObject(hdc, dot_brush);
            let old_p = SelectObject(hdc, dot_pen);
            Ellipse(hdc, dx, dy, dx + dot, dy + dot);
            SelectObject(hdc, old_b);
            SelectObject(hdc, old_p);
            DeleteObject(dot_brush);
            DeleteObject(dot_pen);

            text_rc.left = dx + dot + scale(5, dpi);
            let wide: Vec<u16> = btn.label.encode_utf16().collect();
            DrawTextW(
                hdc,
                wide.as_ptr(),
                wide.len() as i32,
                &mut text_rc,
                DT_LEFT | DT_VCENTER | DT_SINGLELINE,
            );
        } else {
            let wide: Vec<u16> = btn.label.encode_utf16().collect();
            DrawTextW(
                hdc,
                wide.as_ptr(),
                wide.len() as i32,
                &mut text_rc,
                DT_CENTER | DT_VCENTER | DT_SINGLELINE,
            );
        }
    }
}

pub fn paint_chrome(
    hdc: windows_sys::Win32::Graphics::Gdi::HDC,
    client_w: i32,
    client_h: i32,
    dpi: u32,
    palette: ThemePalette,
    ui_font: HFONT,
    status_font: HFONT,
    layout: &ChromeLayout,
    hovered: Option<ButtonAction>,
    status_left: &str,
    status_right: &str,
) {
    if client_w <= 0 || client_h <= 0 {
        return;
    }

    unsafe {
        // 1. Paint Top Bar + Find Bar (double-buffered strip)
        let header_h = layout.topbar_h + layout.findbar_h;
        if header_h > 0 {
            let mem_dc = CreateCompatibleDC(hdc);
            let bmp = CreateCompatibleBitmap(hdc, client_w, header_h);
            let old_bmp = SelectObject(mem_dc, bmp);

            let bg_brush = CreateSolidBrush(palette.chrome_bg);
            let full_rc = RECT {
                left: 0,
                top: 0,
                right: client_w,
                bottom: header_h,
            };
            FillRect(mem_dc, &full_rc, bg_brush);
            DeleteObject(bg_brush);

            SetBkMode(mem_dc, TRANSPARENT as i32);
            let old_font = SelectObject(mem_dc, ui_font);

            // Minimal RustPad brand mark (mini notepad badge with Rust-orange spine)
            let mark_x = scale(12, dpi);
            let mark_w = scale(13, dpi);
            let mark_h = scale(16, dpi);
            let mark_y = (layout.topbar_h - mark_h) / 2;
            let spine_w = scale(4, dpi).max(3);
            let page_rc = RECT {
                left: mark_x,
                top: mark_y,
                right: mark_x + mark_w,
                bottom: mark_y + mark_h,
            };
            let spine_rc = RECT {
                left: mark_x,
                top: mark_y,
                right: mark_x + spine_w,
                bottom: mark_y + mark_h,
            };
            let page_brush = CreateSolidBrush(if palette.is_dark {
                crate::theme::rgb(0xF4, 0xF4, 0xF5)
            } else {
                crate::theme::rgb(0x27, 0x27, 0x2A)
            });
            let rust_brush = CreateSolidBrush(crate::theme::rgb(0xEA, 0x58, 0x0C));
            FillRect(mem_dc, &page_rc, page_brush);
            FillRect(mem_dc, &spine_rc, rust_brush);
            DeleteObject(page_brush);
            DeleteObject(rust_brush);

            // Subtle vertical divider after brand mark
            let div_x = mark_x + mark_w + scale(6, dpi);
            let div_pen = CreatePen(PS_SOLID as i32, 1, palette.border);
            let old_div_pen = SelectObject(mem_dc, div_pen);
            MoveToEx(mem_dc, div_x, mark_y, std::ptr::null_mut());
            LineTo(mem_dc, div_x, mark_y + mark_h);
            SelectObject(mem_dc, old_div_pen);
            DeleteObject(div_pen);

            for btn in &layout.buttons {
                draw_button(mem_dc, btn, hovered == Some(btn.action), palette, dpi);
            }

            // Subtle hairline border below topbar (and below findbar if open)
            let pen = CreatePen(PS_SOLID as i32, 1, palette.border);
            let old_pen = SelectObject(mem_dc, pen);
            MoveToEx(mem_dc, 0, layout.topbar_h - 1, std::ptr::null_mut());
            LineTo(mem_dc, client_w, layout.topbar_h - 1);
            if layout.findbar_h > 0 {
                MoveToEx(mem_dc, 0, header_h - 1, std::ptr::null_mut());
                LineTo(mem_dc, client_w, header_h - 1);
            }
            SelectObject(mem_dc, old_pen);
            DeleteObject(pen);

            SelectObject(mem_dc, old_font);
            BitBlt(hdc, 0, 0, client_w, header_h, mem_dc, 0, 0, SRCCOPY);
            SelectObject(mem_dc, old_bmp);
            DeleteObject(bmp);
            DeleteDC(mem_dc);
        }

        // 2. Paint Status Bar (double-buffered strip at bottom)
        if layout.statusbar_h > 0 && client_h > layout.statusbar_h {
            let sh = layout.statusbar_h;
            let sy = client_h - sh;

            let mem_dc = CreateCompatibleDC(hdc);
            let bmp = CreateCompatibleBitmap(hdc, client_w, sh);
            let old_bmp = SelectObject(mem_dc, bmp);

            let bg_brush = CreateSolidBrush(palette.chrome_bg);
            let rc = RECT {
                left: 0,
                top: 0,
                right: client_w,
                bottom: sh,
            };
            FillRect(mem_dc, &rc, bg_brush);
            DeleteObject(bg_brush);

            let pen = CreatePen(PS_SOLID as i32, 1, palette.border);
            let old_pen = SelectObject(mem_dc, pen);
            MoveToEx(mem_dc, 0, 0, std::ptr::null_mut());
            LineTo(mem_dc, client_w, 0);
            SelectObject(mem_dc, old_pen);
            DeleteObject(pen);

            SetBkMode(mem_dc, TRANSPARENT as i32);
            SetTextColor(mem_dc, palette.ui_muted);
            let old_font = SelectObject(mem_dc, status_font);

            let pad = scale(14, dpi);
            let mut left_rc = RECT {
                left: pad,
                top: 1,
                right: client_w - pad,
                bottom: sh,
            };
            let left_w: Vec<u16> = status_left.encode_utf16().collect();
            DrawTextW(
                mem_dc,
                left_w.as_ptr(),
                left_w.len() as i32,
                &mut left_rc,
                DT_LEFT | DT_VCENTER | DT_SINGLELINE,
            );

            let mut right_rc = RECT {
                left: pad,
                top: 1,
                right: client_w - pad,
                bottom: sh,
            };
            let right_w: Vec<u16> = status_right.encode_utf16().collect();
            DrawTextW(
                mem_dc,
                right_w.as_ptr(),
                right_w.len() as i32,
                &mut right_rc,
                DT_RIGHT | DT_VCENTER | DT_SINGLELINE,
            );

            SelectObject(mem_dc, old_font);
            BitBlt(hdc, 0, sy, client_w, sh, mem_dc, 0, 0, SRCCOPY);
            SelectObject(mem_dc, old_bmp);
            DeleteObject(bmp);
            DeleteDC(mem_dc);
        }
    }
}
