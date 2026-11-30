# RustPad

An ultra-lightweight, minimalistic Windows Notepad replacement written in pure Rust using native Win32 (`windows-sys` + `RichEdit50W` + Windows 11 DWM).

## Highlights

- **Ultra-low RAM usage** — Pure native Win32/GDI with no Electron, WebView2, or GPU framework overhead (~4–8 MB working set).
- **One-click Theme Toggle Buttons** — Instant switching right in the minimal top bar (plus `Ctrl+T` to cycle):
  - **Light** — Clean white paper
  - **Dark** — Modern dark zinc
  - **AMOLED** — True `#000000` pitch black (including Windows 11 title bar & dark scrollbars)
  - **Sepia** — Warm eye-care paper
  - **Nord** — Cool arctic blue-grey
- **Minimalistic / Clean UI** — Cohesive DWM-themed title bar, rounded pill toggles, generous editor padding, inline Find & Replace bar, and optional minimal status bar.
- **Drop-in Notepad Replacement** — Supports CLI file opening, drag-and-drop, UTF-8 / UTF-8 BOM / UTF-16 LE & BE, CRLF / LF preservation, multi-level Undo/Redo, and Windows IFEO `notepad.exe` redirection.

## Shortcuts

| Shortcut | Action |
|---|---|
| `Ctrl+N` / `Ctrl+Shift+N` | New file / New window |
| `Ctrl+O` | Open file |
| `Ctrl+S` / `Ctrl+Shift+S` | Save / Save As |
| `Ctrl+F` / `Ctrl+H` | Inline Find / Replace |
| `F3` / `Shift+F3` | Find Next / Previous |
| `Ctrl+T` | Cycle Theme |
| `Ctrl+W` | Toggle Word Wrap |
| `Ctrl+B` | Toggle Status Bar (Zen mode) |
| `Ctrl++` / `Ctrl+-` / `Ctrl+0` | Font size zoom in / out / reset |
| `F5` | Insert date & time |
| `Esc` | Close Find/Replace bar |

## Build & Run

```powershell
cargo build --release
.\target\release\rustpad.exe
```

## Replace Windows Notepad

```powershell
# User-level install + "Edit with RustPad" context menu + .txt association:
.\scripts\replace-notepad.ps1

# Full system-wide notepad.exe replacement (run PowerShell as Administrator):
.\scripts\replace-notepad.ps1 -SystemWide

# Revert back to default Windows Notepad anytime:
.\scripts\restore-notepad.ps1
```
