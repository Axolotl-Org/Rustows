use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::UI::Controls::Dialogs::{
    GetOpenFileNameW, GetSaveFileNameW, OFN_EXPLORER, OFN_FILEMUSTEXIST, OFN_HIDEREADONLY,
    OFN_OVERWRITEPROMPT, OFN_PATHMUSTEXIST, OPENFILENAMEW,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Encoding {
    Utf8,
    Utf8Bom,
    Utf16Le,
    Utf16Be,
}

impl Encoding {
    pub const fn label(self) -> &'static str {
        match self {
            Encoding::Utf8 => "UTF-8",
            Encoding::Utf8Bom => "UTF-8 BOM",
            Encoding::Utf16Le => "UTF-16 LE",
            Encoding::Utf16Be => "UTF-16 BE",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineEnding {
    Crlf,
    Lf,
}

impl LineEnding {
    pub const fn label(self) -> &'static str {
        match self {
            LineEnding::Crlf => "CRLF",
            LineEnding::Lf => "LF",
        }
    }
}

pub struct LoadedFile {
    pub text: String,
    pub encoding: Encoding,
    pub line_ending: LineEnding,
}

pub fn read_file_text(path: &Path) -> io::Result<LoadedFile> {
    let bytes = fs::read(path)?;

    let (raw_text, encoding) = if bytes.starts_with(&[0xEF, 0xBB, 0xBF]) {
        (
            String::from_utf8_lossy(&bytes[3..]).into_owned(),
            Encoding::Utf8Bom,
        )
    } else if bytes.starts_with(&[0xFF, 0xFE]) && bytes.len() >= 2 {
        let u16s: Vec<u16> = bytes[2..]
            .chunks_exact(2)
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .collect();
        (String::from_utf16_lossy(&u16s), Encoding::Utf16Le)
    } else if bytes.starts_with(&[0xFE, 0xFF]) && bytes.len() >= 2 {
        let u16s: Vec<u16> = bytes[2..]
            .chunks_exact(2)
            .map(|c| u16::from_be_bytes([c[0], c[1]]))
            .collect();
        (String::from_utf16_lossy(&u16s), Encoding::Utf16Be)
    } else {
        (String::from_utf8_lossy(&bytes).into_owned(), Encoding::Utf8)
    };

    let line_ending = if raw_text.contains("\r\n") {
        LineEnding::Crlf
    } else if raw_text.contains('\n') {
        LineEnding::Lf
    } else {
        LineEnding::Crlf
    };

    // RichEdit prefers \r\n internally; normalize lone \n to \r\n for display.
    let mut normalized = String::with_capacity(raw_text.len());
    let mut prev_cr = false;
    for ch in raw_text.chars() {
        if ch == '\n' && !prev_cr {
            normalized.push('\r');
        }
        normalized.push(ch);
        prev_cr = ch == '\r';
    }

    Ok(LoadedFile {
        text: normalized,
        encoding,
        line_ending,
    })
}

pub fn write_file_text(
    path: &Path,
    text: &str,
    encoding: Encoding,
    line_ending: LineEnding,
) -> io::Result<()> {
    // RichEdit may return \r\n or \r; normalize to target line ending.
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '\r' {
            if chars.peek() == Some(&'\n') {
                chars.next();
            }
            match line_ending {
                LineEnding::Crlf => out.push_str("\r\n"),
                LineEnding::Lf => out.push('\n'),
            }
        } else if ch == '\n' {
            match line_ending {
                LineEnding::Crlf => out.push_str("\r\n"),
                LineEnding::Lf => out.push('\n'),
            }
        } else {
            out.push(ch);
        }
    }

    let bytes: Vec<u8> = match encoding {
        Encoding::Utf8 => out.into_bytes(),
        Encoding::Utf8Bom => {
            let mut v = Vec::with_capacity(out.len() + 3);
            v.extend_from_slice(&[0xEF, 0xBB, 0xBF]);
            v.extend_from_slice(out.as_bytes());
            v
        }
        Encoding::Utf16Le => {
            let mut v = Vec::with_capacity(out.len() * 2 + 2);
            v.extend_from_slice(&[0xFF, 0xFE]);
            for u in out.encode_utf16() {
                v.extend_from_slice(&u.to_le_bytes());
            }
            v
        }
        Encoding::Utf16Be => {
            let mut v = Vec::with_capacity(out.len() * 2 + 2);
            v.extend_from_slice(&[0xFE, 0xFF]);
            for u in out.encode_utf16() {
                v.extend_from_slice(&u.to_be_bytes());
            }
            v
        }
    };

    fs::write(path, bytes)
}

fn filter_utf16() -> Vec<u16> {
    let s = "Text Documents (*.txt)\0*.txt\0Markdown & Code (*.md;*.rs;*.json;*.toml;*.log;*.ini;*.cfg)\0*.md;*.rs;*.json;*.toml;*.log;*.ini;*.cfg\0All Files (*.*)\0*.*\0\0";
    s.encode_utf16().collect()
}

pub fn open_file_dialog(hwnd: HWND) -> Option<PathBuf> {
    let mut buf = vec![0u16; 4096];
    let filter = filter_utf16();

    let mut ofn: OPENFILENAMEW = unsafe { std::mem::zeroed() };
    ofn.lStructSize = std::mem::size_of::<OPENFILENAMEW>() as u32;
    ofn.hwndOwner = hwnd;
    ofn.lpstrFilter = filter.as_ptr();
    ofn.nFilterIndex = 3; // Default to All Files so any file is visible immediately
    ofn.lpstrFile = buf.as_mut_ptr();
    ofn.nMaxFile = buf.len() as u32;
    ofn.Flags = OFN_EXPLORER | OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_HIDEREADONLY;

    let ok = unsafe { GetOpenFileNameW(&mut ofn) };
    if ok != 0 {
        let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        let s = String::from_utf16_lossy(&buf[..len]);
        Some(PathBuf::from(s))
    } else {
        None
    }
}

pub fn save_file_dialog(hwnd: HWND, current: Option<&Path>) -> Option<PathBuf> {
    let mut buf = vec![0u16; 4096];
    if let Some(p) = current {
        let wide: Vec<u16> = p.to_string_lossy().encode_utf16().collect();
        let copy_len = wide.len().min(buf.len() - 1);
        buf[..copy_len].copy_from_slice(&wide[..copy_len]);
    }
    let filter = filter_utf16();
    let def_ext: Vec<u16> = "txt\0".encode_utf16().collect();

    let mut ofn: OPENFILENAMEW = unsafe { std::mem::zeroed() };
    ofn.lStructSize = std::mem::size_of::<OPENFILENAMEW>() as u32;
    ofn.hwndOwner = hwnd;
    ofn.lpstrFilter = filter.as_ptr();
    ofn.nFilterIndex = 1;
    ofn.lpstrFile = buf.as_mut_ptr();
    ofn.nMaxFile = buf.len() as u32;
    ofn.lpstrDefExt = def_ext.as_ptr();
    ofn.Flags = OFN_EXPLORER | OFN_PATHMUSTEXIST | OFN_OVERWRITEPROMPT;

    let ok = unsafe { GetSaveFileNameW(&mut ofn) };
    if ok != 0 {
        let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        let s = String::from_utf16_lossy(&buf[..len]);
        Some(PathBuf::from(s))
    } else {
        None
    }
}
