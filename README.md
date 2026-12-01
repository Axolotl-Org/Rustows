# WinRust Plus

Windows tools rebuilt in Rust, all in one optional installer. Choose the apps you want and leave out the ones you don't.

WinRust Plus includes a taskbar, file manager, file search, Task Manager, settings, a photo viewer, disk tools, RustPad, and a dark-mode Control Panel. I've also added taskbar transparency controls and changes to process grouping and memory use in Task Manager.

## Apps

| Component | What it does |
| --- | --- |
| rust-search | Searches files on NTFS drives |
| rtaskmgr-win32 | Task Manager with grouped processes and memory improvements |
| topbar | Replacement taskbar with transparency and adjustable controls |
| rust-explorer | File manager and desktop replacement |
| wiztree | Visual disk usage |
| photoview | Photo viewer |
| rustpad | Text editor |
| rust-settings | Windows settings |
| rust-control | Dark-mode Control Panel |

The custom installer lets you select components individually. **Debloat** and **purge** are separate optional extras; review what they change before running them. Purge removes apps permanently.

## Install

Download the installer from this repository's [Releases](https://github.com/admissble/WinRust/releases), run it, and select the components you want. Some components change Windows defaults or replace parts of the shell, so read the installer's descriptions before applying them.

## Building

This is a Rust workspace for Windows. To build the installer and bundled apps, run:

```powershell
powershell -ExecutionPolicy Bypass -File scripts\build-all.ps1
