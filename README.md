<div align="center">

<img src="assets/winrust-plus-logo.png" alt="WinRust Plus" width="190">

# WinRust Plus

**Windows, with less in the way.**

The taskbar, file manager, search, Task Manager and more, rebuilt in Rust. Choose what you install and make the desktop your own.

[![Release](https://img.shields.io/github/v/release/admissble/WinRust-Plus?style=for-the-badge&label=release&color=eeeeee&labelColor=181818)](https://github.com/admissble/WinRust-Plus/releases)
[![Downloads](https://img.shields.io/github/downloads/admissble/WinRust-Plus/total?style=for-the-badge&label=downloads&color=eeeeee&labelColor=181818)](https://github.com/admissble/WinRust-Plus/releases)
[![Build](https://img.shields.io/github/actions/workflow/status/admissble/WinRust-Plus/build.yml?branch=main&style=for-the-badge&label=build&color=eeeeee&labelColor=181818)](https://github.com/admissble/WinRust-Plus/actions)

![Windows](https://img.shields.io/badge/Windows-10%20%2F%2011-222222?style=flat-square)
![Rust](https://img.shields.io/badge/Built%20with-Rust-222222?style=flat-square)
![License](https://img.shields.io/badge/License-MIT%20%2F%20Apache--2.0-222222?style=flat-square)

[Download](https://github.com/admissble/WinRust-Plus/releases) · [Install](#install) · [What's inside](#whats-included) · [Source](#build-from-source)

</div>

---

## A desktop that feels like yours

WinRust Plus brings a taskbar, file manager, search, Task Manager, and everyday utilities together in one installer. The suite includes RustPad and Rust Control, along with taskbar transparency controls and updates to process grouping and memory use in Task Manager.

The custom installer lets you choose each component. You can start with a single app and add more later.

## Memory usage

![Task Manager showing WinRust Plus processes using 27.1 MB of memory](docs/screenshots/ram-usage.png)

In this Task Manager capture, the seven WinRust Plus processes shown use **27.1 MB combined**. Memory use will vary with your setup and which components are running.

## What's included

| Component | What it does |
| --- | --- |
| **rust-search** | Search files on NTFS drives. |
| **rtaskmgr-win32** | Manage processes with grouping and memory-focused improvements. |
| **topbar** | Replace the taskbar and adjust its look, including transparency. |
| **rust-explorer** | Browse and manage files with a replacement desktop shell. |
| **wiztree** | See where your disk space goes. |
| **photoview** | Open images in a lightweight viewer. |
| **rustpad** | Edit text in a focused, lightweight app. |
| **rust-settings** | Access common Windows settings. |
| **rust-control** | Use a dark-mode Control Panel. |

**Optional extras:** `debloat` changes selected Windows settings and services; `purge` removes bundled apps. Review the installer choices before using either. Purge is permanent.

## Install

1. Download the latest installer from [Releases](https://github.com/admissble/WinRust-Plus/releases).
2. Run it as administrator.
3. Choose the components you want in Custom installation and review the changes before installing.

Some components replace Windows shell features or change system settings. If you are testing the full shell replacement for the first time, make a restore point beforehand.

## Build from source

On Windows x64, install the Rust MSVC toolchain, then run from the repository root:

```powershell
powershell -ExecutionPolicy Bypass -File scripts\build-all.ps1
```

## Origins

WinRust Plus builds on [WinRust by Lemxy](https://github.com/Lemxy/WinRust). Thanks to Lemxy and the original contributors for the foundation of this project. This repository has its own additions and is maintained independently.

## License

Licensed under [MIT](LICENSE-MIT) or [Apache 2.0](LICENSE-APACHE), at your option.
