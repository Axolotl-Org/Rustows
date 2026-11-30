#![windows_subsystem = "windows"]

mod config;
mod editor;
mod file_io;
mod theme;
mod ui;

use std::path::{Path, PathBuf};
use std::ptr::{null, null_mut};

use windows_sys::Win32::Foundation::{
    GetLastError, HINSTANCE, HWND, LPARAM, LRESULT, RECT, WPARAM,
};
use windows_sys::Win32::Graphics::Gdi::{
    BeginPaint, CreateSolidBrush, DeleteObject, EndPaint, GetDC, InvalidateRect, ReleaseDC,
    SetBkColor, SetTextColor, HBRUSH, HFONT, PAINTSTRUCT,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::SystemInformation::GetLocalTime;
use windows_sys::Win32::UI::Controls::{NMHDR, WM_MOUSELEAVE};
use windows_sys::Win32::UI::HiDpi::{
    GetDpiForWindow, SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetFocus, GetKeyState, SetFocus, TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT, VK_CONTROL,
    VK_ESCAPE, VK_F3, VK_F5, VK_OEM_MINUS, VK_OEM_PLUS, VK_RETURN, VK_SHIFT,
};
use windows_sys::Win32::UI::Shell::{DragAcceptFiles, DragFinish, DragQueryFileW, HDROP};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, GetClientRect, GetMessageW,
    GetSystemMetrics, GetWindowLongPtrW, GetWindowRect, GetWindowTextLengthW, GetWindowTextW,
    LoadCursorW, LoadImageW, MessageBoxW, MoveWindow, PostQuitMessage, RegisterClassExW,
    SendMessageW, SetCursor, SetWindowLongPtrW, SetWindowPos, SetWindowTextW, ShowWindow,
    TranslateMessage, CS_HREDRAW, CS_VREDRAW, CW_USEDEFAULT, EN_CHANGE, ES_AUTOHSCROLL,
    GWLP_USERDATA, IDC_ARROW, IDC_HAND, IDCANCEL, IDNO, IDYES, IMAGE_ICON, LR_DEFAULTCOLOR,
    MB_ICONWARNING, MB_YESNOCANCEL, MSG, SM_CXICON, SM_CXSMICON, SM_CYICON, SM_CYSMICON,
    SWP_NOACTIVATE, SWP_NOZORDER, SW_HIDE, SW_SHOW, WM_CLOSE, WM_COMMAND, WM_CREATE,
    WM_CTLCOLOREDIT, WM_DESTROY, WM_DPICHANGED, WM_DROPFILES, WM_ERASEBKGND, WM_KEYDOWN,
    WM_LBUTTONDOWN, WM_MOUSEMOVE, WM_NOTIFY, WM_PAINT, WM_SETCURSOR, WM_SETFONT, WM_SIZE,
    WNDCLASSEXW, WS_BORDER, WS_CHILD, WS_CLIPCHILDREN, WS_OVERLAPPEDWINDOW, WS_TABSTOP, WS_VISIBLE,
};

use config::AppConfig;
use editor::{to_wide, Editor, EN_SELCHANGE, ID_EDITOR};
use file_io::{Encoding, LineEnding};
use theme::ThemeId;
use ui::{
    apply_dwm_theme, compute_layout, create_ui_font, create_ui_font_medium, hit_test_buttons,
    paint_chrome, scale, ButtonAction, ChromeLayout,
};

const ID_FIND_INPUT: usize = 2001;
const ID_REPLACE_INPUT: usize = 2002;
const EM_SETCUEBANNER: u32 = 0x1501;

struct AppState {
    hwnd: HWND,
    editor: Editor,
    find_input: HWND,
    replace_input: HWND,

    config: AppConfig,
    dpi: u32,
    ui_font: HFONT,
    status_font: HFONT,
    input_brush: HBRUSH,

    current_file: Option<PathBuf>,
    encoding: Encoding,
    line_ending: LineEnding,
    modified: bool,

    find_open: bool,
    replace_open: bool,
    hovered: Option<ButtonAction>,
    tracking_mouse: bool,
    layout: ChromeLayout,
    find_status: Option<String>,
}

impl AppState {
    fn new(hwnd: HWND, hinstance: HINSTANCE, config: AppConfig) -> Self {
        let dpi = unsafe {
            let d = GetDpiForWindow(hwnd);
            if d == 0 { 96 } else { d }
        };
        let editor = Editor::create(hwnd, hinstance as isize);
        let ui_font = create_ui_font_medium(dpi, 9);
        let status_font = create_ui_font(dpi, 9, false);

        let palette = config.theme.palette();
        let input_brush = unsafe { CreateSolidBrush(palette.input_bg) };

        let edit_class = to_wide("EDIT");
        let input_style = WS_CHILD | WS_BORDER | WS_TABSTOP | (ES_AUTOHSCROLL as u32);
        let find_input = unsafe {
            let h = CreateWindowExW(
                0,
                edit_class.as_ptr(),
                null(),
                input_style,
                0,
                0,
                100,
                24,
                hwnd,
                ID_FIND_INPUT as _,
                hinstance,
                null(),
            );
            SendMessageW(h, WM_SETFONT, ui_font as WPARAM, 1);
            let cue = to_wide("Find...");
            SendMessageW(h, EM_SETCUEBANNER, 1, cue.as_ptr() as LPARAM);
            h
        };
        let replace_input = unsafe {
            let h = CreateWindowExW(
                0,
                edit_class.as_ptr(),
                null(),
                input_style,
                0,
                0,
                100,
                24,
                hwnd,
                ID_REPLACE_INPUT as _,
                hinstance,
                null(),
            );
            SendMessageW(h, WM_SETFONT, ui_font as WPARAM, 1);
            let cue = to_wide("Replace with...");
            SendMessageW(h, EM_SETCUEBANNER, 1, cue.as_ptr() as LPARAM);
            h
        };

        let empty_layout = ChromeLayout {
            topbar_h: scale(38, dpi),
            findbar_h: 0,
            statusbar_h: scale(26, dpi),
            buttons: Vec::new(),
            find_input_rect: RECT {
                left: 0,
                top: 0,
                right: 0,
                bottom: 0,
            },
            replace_input_rect: RECT {
                left: 0,
                top: 0,
                right: 0,
                bottom: 0,
            },
        };

        let mut state = Self {
            hwnd,
            editor,
            find_input,
            replace_input,
            config,
            dpi,
            ui_font,
            status_font,
            input_brush,
            current_file: None,
            encoding: Encoding::Utf8,
            line_ending: LineEnding::Crlf,
            modified: false,
            find_open: false,
            replace_open: false,
            hovered: None,
            tracking_mouse: false,
            layout: empty_layout,
            find_status: None,
        };

        state.editor.set_word_wrap(state.config.word_wrap);
        state.apply_theme();
        state.update_title();
        state
    }

    fn apply_theme(&mut self) {
        let palette = self.config.theme.palette();
        apply_dwm_theme(self.hwnd, palette);
        self.editor.apply_theme(palette, self.config.font_size_pt);
        unsafe {
            if !self.input_brush.is_null() {
                DeleteObject(self.input_brush);
            }
            self.input_brush = CreateSolidBrush(palette.input_bg);
            InvalidateRect(self.find_input, null(), 1);
            InvalidateRect(self.replace_input, null(), 1);
            InvalidateRect(self.hwnd, null(), 0);
        }
        self.relayout();
    }

    fn set_theme(&mut self, theme: ThemeId) {
        if self.config.theme != theme {
            self.config.theme = theme;
            self.config.save();
            self.apply_theme();
        }
    }

    fn toggle_word_wrap(&mut self) {
        self.config.word_wrap = !self.config.word_wrap;
        self.editor.set_word_wrap(self.config.word_wrap);
        self.config.save();
        self.relayout();
        self.repaint();
    }

    fn toggle_status_bar(&mut self) {
        self.config.show_status_bar = !self.config.show_status_bar;
        self.config.save();
        self.relayout();
        self.repaint();
    }

    fn adjust_font_size(&mut self, delta: i32) {
        let new_size = (self.config.font_size_pt + delta).clamp(7, 48);
        if new_size != self.config.font_size_pt {
            self.config.font_size_pt = new_size;
            self.config.save();
            self.editor
                .apply_theme(self.config.theme.palette(), self.config.font_size_pt);
            self.repaint();
        }
    }

    fn reset_font_size(&mut self) {
        self.config.font_size_pt = 11;
        self.config.save();
        self.editor
            .apply_theme(self.config.theme.palette(), self.config.font_size_pt);
        self.repaint();
    }

    fn rebuild_fonts(&mut self) {
        unsafe {
            if !self.ui_font.is_null() {
                DeleteObject(self.ui_font);
            }
            if !self.status_font.is_null() {
                DeleteObject(self.status_font);
            }
            self.ui_font = create_ui_font_medium(self.dpi, 9);
            self.status_font = create_ui_font(self.dpi, 9, false);
            SendMessageW(self.find_input, WM_SETFONT, self.ui_font as WPARAM, 1);
            SendMessageW(self.replace_input, WM_SETFONT, self.ui_font as WPARAM, 1);
        }
    }

    fn relayout(&mut self) {
        unsafe {
            let mut rc = RECT {
                left: 0,
                top: 0,
                right: 0,
                bottom: 0,
            };
            GetClientRect(self.hwnd, &mut rc);
            let w = rc.right - rc.left;
            let h = rc.bottom - rc.top;
            if w <= 0 || h <= 0 {
                return;
            }

            let hdc = GetDC(self.hwnd);
            self.layout = compute_layout(
                w,
                h,
                self.dpi,
                hdc,
                self.ui_font,
                self.config.theme,
                self.config.word_wrap,
                self.find_open,
                self.replace_open,
                self.config.show_status_bar,
            );
            ReleaseDC(self.hwnd, hdc);

            let top_total = self.layout.topbar_h + self.layout.findbar_h;
            let editor_h = (h - top_total - self.layout.statusbar_h).max(0);
            self.editor.resize(0, top_total, w, editor_h, self.dpi);

            if self.find_open {
                let fr = self.layout.find_input_rect;
                MoveWindow(
                    self.find_input,
                    fr.left,
                    fr.top,
                    (fr.right - fr.left).max(0),
                    (fr.bottom - fr.top).max(0),
                    1,
                );
                ShowWindow(self.find_input, SW_SHOW);
            } else {
                ShowWindow(self.find_input, SW_HIDE);
            }

            if self.find_open && self.replace_open {
                let rr = self.layout.replace_input_rect;
                MoveWindow(
                    self.replace_input,
                    rr.left,
                    rr.top,
                    (rr.right - rr.left).max(0),
                    (rr.bottom - rr.top).max(0),
                    1,
                );
                ShowWindow(self.replace_input, SW_SHOW);
            } else {
                ShowWindow(self.replace_input, SW_HIDE);
            }
        }
    }

    fn repaint(&self) {
        unsafe {
            InvalidateRect(self.hwnd, null(), 0);
        }
    }

    fn update_title(&self) {
        let name = self
            .current_file
            .as_ref()
            .and_then(|p| p.file_name())
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| "Untitled".to_string());
        let star = if self.modified { "*" } else { "" };
        let title = to_wide(&format!("{star}{name} — RustPad"));
        unsafe {
            SetWindowTextW(self.hwnd, title.as_ptr());
        }
    }

    fn prompt_save_if_needed(&mut self) -> bool {
        if !self.modified {
            return true;
        }
        let name = self
            .current_file
            .as_ref()
            .and_then(|p| p.file_name())
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| "Untitled".to_string());
        let msg = to_wide(&format!("Save changes to {name}?"));
        let caption = to_wide("RustPad");
        let res = unsafe {
            MessageBoxW(
                self.hwnd,
                msg.as_ptr(),
                caption.as_ptr(),
                MB_YESNOCANCEL | MB_ICONWARNING,
            )
        };
        match res {
            IDYES => self.save_file(false),
            IDNO => true,
            IDCANCEL | _ => false,
        }
    }

    fn new_file(&mut self) {
        if !self.prompt_save_if_needed() {
            return;
        }
        self.current_file = None;
        self.encoding = Encoding::Utf8;
        self.line_ending = LineEnding::Crlf;
        self.modified = false;
        self.editor
            .set_text("", self.config.theme.palette(), self.config.font_size_pt);
        self.update_title();
        self.repaint();
        self.editor.focus();
    }

    fn open_path(&mut self, path: PathBuf) {
        if !path.exists() {
            // Match Windows Notepad behavior: allow opening a not-yet-created path
            self.current_file = Some(path);
            self.encoding = Encoding::Utf8;
            self.line_ending = LineEnding::Crlf;
            self.modified = false;
            self.editor
                .set_text("", self.config.theme.palette(), self.config.font_size_pt);
            self.update_title();
            self.repaint();
            return;
        }

        match file_io::read_file_text(&path) {
            Ok(loaded) => {
                self.current_file = Some(path);
                self.encoding = loaded.encoding;
                self.line_ending = loaded.line_ending;
                self.modified = false;
                self.editor.set_text(
                    &loaded.text,
                    self.config.theme.palette(),
                    self.config.font_size_pt,
                );
                self.update_title();
                self.repaint();
            }
            Err(e) => {
                let msg = to_wide(&format!("Could not open file:\n{e}"));
                let cap = to_wide("RustPad");
                unsafe {
                    MessageBoxW(self.hwnd, msg.as_ptr(), cap.as_ptr(), MB_ICONWARNING);
                }
            }
        }
    }

    fn open_file_dialog(&mut self) {
        if !self.prompt_save_if_needed() {
            return;
        }
        if let Some(path) = file_io::open_file_dialog(self.hwnd) {
            self.open_path(path);
        }
        self.editor.focus();
    }

    fn save_file(&mut self, save_as: bool) -> bool {
        let target = if save_as || self.current_file.is_none() {
            match file_io::save_file_dialog(self.hwnd, self.current_file.as_deref()) {
                Some(p) => p,
                None => return false,
            }
        } else {
            self.current_file.clone().unwrap()
        };

        let text = self.editor.get_text();
        match file_io::write_file_text(&target, &text, self.encoding, self.line_ending) {
            Ok(()) => {
                self.current_file = Some(target);
                self.editor.set_modified(false);
                self.modified = false;
                self.update_title();
                self.repaint();
                true
            }
            Err(e) => {
                let msg = to_wide(&format!("Could not save file:\n{e}"));
                let cap = to_wide("RustPad");
                unsafe {
                    MessageBoxW(self.hwnd, msg.as_ptr(), cap.as_ptr(), MB_ICONWARNING);
                }
                false
            }
        }
    }

    fn open_find_bar(&mut self, with_replace: bool) {
        self.find_open = true;
        self.replace_open = with_replace;
        self.find_status = None;
        self.relayout();
        self.repaint();
        unsafe {
            SetFocus(self.find_input);
            SendMessageW(self.find_input, 0x00B1 /* EM_SETSEL */, 0, -1);
        }
    }

    fn close_find_bar(&mut self) {
        if self.find_open {
            self.find_open = false;
            self.replace_open = false;
            self.find_status = None;
            self.relayout();
            self.repaint();
            self.editor.focus();
        }
    }

    fn get_control_text(hwnd: HWND) -> String {
        unsafe {
            let len = GetWindowTextLengthW(hwnd);
            if len <= 0 {
                return String::new();
            }
            let mut buf = vec![0u16; (len as usize) + 1];
            let copied = GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32);
            String::from_utf16_lossy(&buf[..copied.max(0) as usize])
        }
    }

    fn do_find(&mut self, forward: bool) {
        let query = Self::get_control_text(self.find_input);
        if query.is_empty() {
            return;
        }
        if self.editor.find(&query, forward) {
            self.find_status = None;
        } else {
            self.find_status = Some("Not found".to_string());
        }
        self.repaint();
    }

    fn do_replace_one(&mut self) {
        let query = Self::get_control_text(self.find_input);
        let repl = Self::get_control_text(self.replace_input);
        if query.is_empty() {
            return;
        }
        if self.editor.replace_current(&query, &repl) {
            self.find_status = None;
        } else {
            self.find_status = Some("No more matches".to_string());
        }
        self.repaint();
    }

    fn do_replace_all(&mut self) {
        let query = Self::get_control_text(self.find_input);
        let repl = Self::get_control_text(self.replace_input);
        if query.is_empty() {
            return;
        }
        let count = self.editor.replace_all(
            &query,
            &repl,
            self.config.theme.palette(),
            self.config.font_size_pt,
        );
        self.find_status = Some(format!("Replaced {count}"));
        if count > 0 {
            self.modified = true;
            self.update_title();
        }
        self.repaint();
    }

    fn insert_datetime(&mut self) {
        unsafe {
            let mut st = std::mem::zeroed();
            GetLocalTime(&mut st);
            let stamp = format!(
                "{:04}-{:02}-{:02} {:02}:{:02}",
                st.wYear, st.wMonth, st.wDay, st.wHour, st.wMinute
            );
            self.editor.insert_text_at_caret(&stamp);
        }
    }

    fn spawn_new_window() {
        if let Ok(exe) = std::env::current_exe() {
            let _ = std::process::Command::new(exe).spawn();
        }
    }

    fn handle_button(&mut self, action: ButtonAction) {
        match action {
            ButtonAction::New => self.new_file(),
            ButtonAction::Open => self.open_file_dialog(),
            ButtonAction::Save => {
                self.save_file(false);
                self.editor.focus();
            }
            ButtonAction::Find => {
                if self.find_open {
                    self.close_find_bar();
                } else {
                    self.open_find_bar(false);
                }
            }
            ButtonAction::WordWrap => {
                self.toggle_word_wrap();
                self.editor.focus();
            }
            ButtonAction::Theme(tid) => {
                self.set_theme(tid);
                self.editor.focus();
            }
            ButtonAction::FindPrev => self.do_find(false),
            ButtonAction::FindNext => self.do_find(true),
            ButtonAction::ReplaceOne => self.do_replace_one(),
            ButtonAction::ReplaceAll => self.do_replace_all(),
            ButtonAction::CloseFind => self.close_find_bar(),
        }
    }

    fn save_window_size(&mut self) {
        unsafe {
            let mut rc = RECT {
                left: 0,
                top: 0,
                right: 0,
                bottom: 0,
            };
            if GetWindowRect(self.hwnd, &mut rc) != 0 {
                let w = ((rc.right - rc.left) * 96) / self.dpi as i32;
                let h = ((rc.bottom - rc.top) * 96) / self.dpi as i32;
                if w >= 420 && h >= 300 {
                    self.config.width = w;
                    self.config.height = h;
                    self.config.save();
                }
            }
        }
    }
}

impl Drop for AppState {
    fn drop(&mut self) {
        unsafe {
            if !self.ui_font.is_null() {
                DeleteObject(self.ui_font);
            }
            if !self.status_font.is_null() {
                DeleteObject(self.status_font);
            }
            if !self.input_brush.is_null() {
                DeleteObject(self.input_brush);
            }
        }
        self.editor.destroy();
    }
}

unsafe fn get_state<'a>(hwnd: HWND) -> Option<&'a mut AppState> {
    let ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *mut AppState;
    if ptr.is_null() {
        None
    } else {
        Some(unsafe { &mut *ptr })
    }
}

unsafe extern "system" fn wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_CREATE => {
            unsafe { DragAcceptFiles(hwnd, 1) };
            0
        }
        WM_ERASEBKGND => 1, // Handled cleanly via double-buffered paint + child editor
        WM_SIZE => {
            if let Some(state) = unsafe { get_state(hwnd) } {
                state.relayout();
                state.repaint();
            }
            0
        }
        WM_DPICHANGED => {
            if let Some(state) = unsafe { get_state(hwnd) } {
                state.dpi = (wparam & 0xFFFF) as u32;
                state.rebuild_fonts();
                let suggested = unsafe { &*(lparam as *const RECT) };
                unsafe {
                    SetWindowPos(
                        hwnd,
                        null_mut(),
                        suggested.left,
                        suggested.top,
                        suggested.right - suggested.left,
                        suggested.bottom - suggested.top,
                        SWP_NOZORDER | SWP_NOACTIVATE,
                    );
                }
                state.relayout();
                state.repaint();
            }
            0
        }
        WM_PAINT => {
            let mut ps: PAINTSTRUCT = unsafe { std::mem::zeroed() };
            let hdc = unsafe { BeginPaint(hwnd, &mut ps) };
            if let Some(state) = unsafe { get_state(hwnd) } {
                let mut rc = RECT {
                    left: 0,
                    top: 0,
                    right: 0,
                    bottom: 0,
                };
                unsafe { GetClientRect(hwnd, &mut rc) };
                let (ln, col, lines, chars) = state.editor.cursor_stats();
                let left_text = if let Some(ref msg) = state.find_status {
                    format!("Ln {ln}, Col {col}   ·   {lines} lines   ·   {chars} chars   ·   {msg}")
                } else {
                    format!("Ln {ln}, Col {col}   ·   {lines} lines   ·   {chars} chars")
                };
                let right_text = format!(
                    "{}   ·   {}   ·   {} pt   ·   {}",
                    state.encoding.label(),
                    state.line_ending.label(),
                    state.config.font_size_pt,
                    state.config.theme.label()
                );

                paint_chrome(
                    hdc,
                    rc.right - rc.left,
                    rc.bottom - rc.top,
                    state.dpi,
                    state.config.theme.palette(),
                    state.ui_font,
                    state.status_font,
                    &state.layout,
                    state.hovered,
                    &left_text,
                    &right_text,
                );
            }
            unsafe { EndPaint(hwnd, &ps) };
            0
        }
        WM_MOUSEMOVE => {
            if let Some(state) = unsafe { get_state(hwnd) } {
                let x = (lparam & 0xFFFF) as i16 as i32;
                let y = ((lparam >> 16) & 0xFFFF) as i16 as i32;
                let hit = hit_test_buttons(&state.layout.buttons, x, y);
                if hit != state.hovered {
                    state.hovered = hit;
                    state.repaint();
                }
                if !state.tracking_mouse {
                    let mut tme = TRACKMOUSEEVENT {
                        cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                        dwFlags: TME_LEAVE,
                        hwndTrack: hwnd,
                        dwHoverTime: 0,
                    };
                    unsafe { TrackMouseEvent(&mut tme) };
                    state.tracking_mouse = true;
                }
            }
            0
        }
        WM_MOUSELEAVE => {
            if let Some(state) = unsafe { get_state(hwnd) } {
                state.tracking_mouse = false;
                if state.hovered.is_some() {
                    state.hovered = None;
                    state.repaint();
                }
            }
            0
        }
        WM_SETCURSOR => {
            let hit_code = (lparam & 0xFFFF) as u16;
            if hit_code == 1 /* HTCLIENT */ {
                if let Some(state) = unsafe { get_state(hwnd) } {
                    if state.hovered.is_some() {
                        unsafe { SetCursor(LoadCursorW(null_mut(), IDC_HAND)) };
                        return 1;
                    }
                }
            }
            unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
        }
        WM_LBUTTONDOWN => {
            if let Some(state) = unsafe { get_state(hwnd) } {
                let x = (lparam & 0xFFFF) as i16 as i32;
                let y = ((lparam >> 16) & 0xFFFF) as i16 as i32;
                if let Some(action) = hit_test_buttons(&state.layout.buttons, x, y) {
                    state.handle_button(action);
                }
            }
            0
        }
        WM_CTLCOLOREDIT => {
            if let Some(state) = unsafe { get_state(hwnd) } {
                let ctrl = lparam as HWND;
                if ctrl == state.find_input || ctrl == state.replace_input {
                    let hdc = wparam as windows_sys::Win32::Graphics::Gdi::HDC;
                    let palette = state.config.theme.palette();
                    unsafe {
                        SetTextColor(hdc, palette.editor_fg);
                        SetBkColor(hdc, palette.input_bg);
                    }
                    return state.input_brush as LRESULT;
                }
            }
            unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
        }
        WM_COMMAND => {
            let id = (wparam & 0xFFFF) as usize;
            let code = ((wparam >> 16) & 0xFFFF) as u32;
            if id == ID_EDITOR && code == EN_CHANGE {
                if let Some(state) = unsafe { get_state(hwnd) } {
                    let now_mod = state.editor.is_modified();
                    if now_mod != state.modified {
                        state.modified = now_mod;
                        state.update_title();
                    }
                    state.repaint();
                }
            }
            0
        }
        WM_NOTIFY => {
            let nmhdr = unsafe { &*(lparam as *const NMHDR) };
            if nmhdr.idFrom == ID_EDITOR && nmhdr.code == EN_SELCHANGE {
                if let Some(state) = unsafe { get_state(hwnd) } {
                    state.repaint();
                }
            }
            0
        }
        WM_DROPFILES => {
            let hdrop = wparam as HDROP;
            let mut buf = vec![0u16; 1024];
            let len = unsafe { DragQueryFileW(hdrop, 0, buf.as_mut_ptr(), buf.len() as u32) };
            unsafe { DragFinish(hdrop) };
            if len > 0 {
                let path = PathBuf::from(String::from_utf16_lossy(&buf[..len as usize]));
                if let Some(state) = unsafe { get_state(hwnd) } {
                    if state.prompt_save_if_needed() {
                        state.open_path(path);
                    }
                }
            }
            0
        }
        WM_CLOSE => {
            if let Some(state) = unsafe { get_state(hwnd) } {
                if !state.prompt_save_if_needed() {
                    return 0;
                }
                state.save_window_size();
            }
            unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
        }
        WM_DESTROY => {
            let ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *mut AppState;
            if !ptr.is_null() {
                unsafe {
                    SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
                    drop(Box::from_raw(ptr));
                }
            }
            unsafe { PostQuitMessage(0) };
            0
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

fn is_key_down(vk: u16) -> bool {
    unsafe { (GetKeyState(vk as i32) as u16 & 0x8000) != 0 }
}

fn handle_shortcut(hwnd: HWND, msg: &MSG) -> bool {
    if msg.message != WM_KEYDOWN {
        return false;
    }
    let Some(state) = (unsafe { get_state(hwnd) }) else {
        return false;
    };

    let vk = msg.wParam as u16;
    let ctrl = is_key_down(VK_CONTROL);
    let shift = is_key_down(VK_SHIFT);
    let focused = unsafe { GetFocus() };

    // Keys inside Find / Replace inputs
    if focused == state.find_input || focused == state.replace_input {
        if vk == VK_ESCAPE {
            state.close_find_bar();
            return true;
        }
        if vk == VK_RETURN {
            if focused == state.find_input {
                state.do_find(!shift);
            } else {
                state.do_replace_one();
            }
            return true;
        }
    }

    if vk == VK_ESCAPE && state.find_open {
        state.close_find_bar();
        return true;
    }

    if vk == VK_F3 {
        if state.find_open {
            state.do_find(!shift);
        } else {
            state.open_find_bar(false);
        }
        return true;
    }

    if vk == VK_F5 && !ctrl {
        state.insert_datetime();
        return true;
    }

    if ctrl {
        match vk {
            0x4E => {
                // Ctrl+N / Ctrl+Shift+N
                if shift {
                    AppState::spawn_new_window();
                } else {
                    state.new_file();
                }
                return true;
            }
            0x4F => {
                // Ctrl+O
                state.open_file_dialog();
                return true;
            }
            0x53 => {
                // Ctrl+S / Ctrl+Shift+S
                state.save_file(shift);
                return true;
            }
            0x46 => {
                // Ctrl+F
                state.open_find_bar(false);
                return true;
            }
            0x48 => {
                // Ctrl+H
                state.open_find_bar(true);
                return true;
            }
            0x57 => {
                // Ctrl+W -> Word Wrap
                state.toggle_word_wrap();
                return true;
            }
            0x54 => {
                // Ctrl+T -> Cycle Theme
                let next = state.config.theme.next();
                state.set_theme(next);
                return true;
            }
            0x42 => {
                // Ctrl+B -> Toggle Status Bar
                state.toggle_status_bar();
                return true;
            }
            v if v == VK_OEM_PLUS || v == 0x6B => {
                // Ctrl++
                state.adjust_font_size(1);
                return true;
            }
            v if v == VK_OEM_MINUS || v == 0x6D => {
                // Ctrl+-
                state.adjust_font_size(-1);
                return true;
            }
            0x30 | 0x60 => {
                // Ctrl+0
                state.reset_font_size();
                return true;
            }
            _ => {}
        }
    }

    false
}

fn parse_cli_file() -> Option<PathBuf> {
    // Support standard `rustpad.exe <file>` AND Windows IFEO replacement
    // (where Windows invokes `rustpad.exe "C:\Windows\System32\notepad.exe" "<file>"`).
    for arg in std::env::args_os().skip(1) {
        let s = arg.to_string_lossy();
        let trimmed = s.trim_matches('"');
        if trimmed.is_empty() {
            continue;
        }
        // Skip legacy Notepad flags like /A, /W, /P
        if trimmed.starts_with('/') && trimmed.len() <= 3 {
            continue;
        }
        // Skip notepad.exe when invoked via Image File Execution Options
        let lower = trimmed.to_ascii_lowercase();
        if lower == "notepad" || lower == "notepad.exe" || lower.ends_with("\\notepad.exe") {
            continue;
        }
        return Some(Path::new(trimmed).to_path_buf());
    }
    None
}

fn main() {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);

        let hinstance = GetModuleHandleW(null());
        let class_name = to_wide("RustPadMainWindow");

        let icon_big = LoadImageW(
            hinstance,
            1usize as *const u16,
            IMAGE_ICON,
            GetSystemMetrics(SM_CXICON),
            GetSystemMetrics(SM_CYICON),
            LR_DEFAULTCOLOR,
        );
        let icon_small = LoadImageW(
            hinstance,
            1usize as *const u16,
            IMAGE_ICON,
            GetSystemMetrics(SM_CXSMICON),
            GetSystemMetrics(SM_CYSMICON),
            LR_DEFAULTCOLOR,
        );

        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(wnd_proc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: hinstance,
            hIcon: icon_big,
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            hbrBackground: null_mut(),
            lpszMenuName: null(),
            lpszClassName: class_name.as_ptr(),
            hIconSm: icon_small,
        };

        if RegisterClassExW(&wc) == 0 {
            let _ = GetLastError();
            return;
        }

        let config = AppConfig::load();
        let title = to_wide("Untitled — RustPad");

        let hwnd = CreateWindowExW(
            0,
            class_name.as_ptr(),
            title.as_ptr(),
            WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN | WS_VISIBLE,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            config.width,
            config.height,
            null_mut(),
            null_mut(),
            hinstance,
            null(),
        );
        if hwnd.is_null() {
            return;
        }

        let mut state = Box::new(AppState::new(hwnd, hinstance, config));

        // Scale initial window size to monitor DPI
        let init_w = scale(state.config.width, state.dpi);
        let init_h = scale(state.config.height, state.dpi);
        SetWindowPos(
            hwnd,
            null_mut(),
            0,
            0,
            init_w,
            init_h,
            SWP_NOZORDER | SWP_NOACTIVATE | 0x0002 /* SWP_NOMOVE */,
        );

        if let Some(path) = parse_cli_file() {
            state.open_path(path);
        }

        state.relayout();
        state.editor.focus();

        let state_ptr = Box::into_raw(state);
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, state_ptr as isize);

        ShowWindow(hwnd, SW_SHOW);

        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            if handle_shortcut(hwnd, &msg) {
                continue;
            }
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}
