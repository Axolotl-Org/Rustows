#![windows_subsystem = "windows"]
//! WinRust Control Panel: native dark-mode Win32 Control Panel with live search,
//! built-in Power Plan switcher, Mouse Speed & Pointer Precision controls,
//! native dark-mode Programs & Features uninstaller, and one-click access to all classic applets.

use std::{
    cell::{Cell, RefCell},
    mem::{size_of, zeroed},
    os::windows::process::CommandExt,
    process::Command,
    ptr::{null, null_mut},
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::{
        Dwm::DwmSetWindowAttribute,
        Gdi::*,
        GdiPlus::{
            FillModeAlternate, GdipAddPathArc, GdipClosePathFigure, GdipCreateFromHDC, GdipCreatePath,
            GdipCreateSolidFill, GdipDeleteBrush, GdipDeleteGraphics, GdipDeletePath, GdipFillPath,
            GdipSetPixelOffsetMode, GdipSetSmoothingMode, GdiplusStartup, GdiplusStartupInput, GpBrush,
            GpGraphics, GpPath, GpSolidFill, PixelOffsetModeHalf, SmoothingModeAntiAlias,
        },
    },
    System::{
        LibraryLoader::GetModuleHandleW,
        Registry::*,
        SystemInformation::{GetTickCount64, GlobalMemoryStatusEx, MEMORYSTATUSEX},
    },
    UI::{
        HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForWindow, SetProcessDpiAwarenessContext},
        Input::KeyboardAndMouse::*,
        Shell::ShellExecuteW,
        WindowsAndMessaging::*,
    },
};

const NO_WINDOW: u32 = 0x0800_0000;
const WM_MOUSELEAVE: u32 = 0x02A3;
const DWMWA_USE_IMMERSIVE_DARK_MODE: u32 = 20;
const SPI_GETMOUSESPEED: u32 = 0x0070;
const SPI_SETMOUSESPEED: u32 = 0x0071;
const SPI_GETMOUSE: u32 = 0x0003;
const SPI_SETMOUSE: u32 = 0x0004;

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

fn rgb(r: u8, g: u8, b: u8) -> u32 {
    (r as u32) | ((g as u32) << 8) | ((b as u32) << 16)
}

fn mix(a: u32, b: u32, t: f32) -> u32 {
    let ch = |s: u32| {
        let (x, y) = (((a >> s) & 255) as f32, ((b >> s) & 255) as f32);
        (x + (y - x) * t).clamp(0.0, 255.0) as u32
    };
    ch(0) | (ch(8) << 8) | (ch(16) << 16)
}

fn argb(c: u32, a: u8) -> u32 {
    let (r, g, b) = (c & 255, (c >> 8) & 255, (c >> 16) & 255);
    ((a as u32) << 24) | (r << 16) | (g << 8) | b
}

#[derive(Clone, Copy)]
struct Pal {
    bg: u32,
    side: u32,
    card: u32,
    hover: u32,
    line: u32,
    accent: u32,
    text: u32,
    dim: u32,
    danger: u32,
    good: u32,
}

fn pal() -> Pal {
    let st = winrust_common::style::pal();
    // Always dark, sleek, high-contrast Control Panel palette inheriting the user's WinRust accent color
    Pal {
        bg: rgb(18, 18, 22),
        side: rgb(14, 14, 18),
        card: rgb(28, 28, 34),
        hover: rgb(40, 40, 48),
        line: rgb(48, 48, 58),
        accent: st.accent,
        text: rgb(242, 244, 248),
        dim: rgb(156, 162, 174),
        danger: rgb(232, 74, 82),
        good: rgb(62, 198, 122),
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Page {
    Overview = 0,
    System = 1,
    Network = 2,
    Hardware = 3,
    Programs = 4,
    Users = 5,
    Appearance = 6,
}

const PAGES: [(Page, &str, &str); 7] = [
    (Page::Overview, "\u{E80F}", "Overview"),
    (Page::System, "\u{E7F4}", "System & Security"),
    (Page::Network, "\u{E774}", "Network & Internet"),
    (Page::Hardware, "\u{E7F3}", "Hardware & Sound"),
    (Page::Programs, "\u{E74C}", "Programs"),
    (Page::Users, "\u{E77B}", "User Accounts"),
    (Page::Appearance, "\u{E790}", "Clock & Appearance"),
];

#[derive(Clone, Copy)]
enum AppletKind {
    Shell(&'static str, &'static str),
    FlushDns,
    RenewIp,
    WinRustSettings,
}

#[derive(Clone, Copy)]
struct Applet {
    page: Page,
    glyph: &'static str,
    title: &'static str,
    desc: &'static str,
    action: AppletKind,
}

const APPLETS: &[Applet] = &[
    // System & Security
    Applet { page: Page::System, glyph: "\u{E83D}", title: "Windows Defender Firewall", desc: "Inbound/outbound rules and network protection", action: AppletKind::Shell("control.exe", "firewall.cpl") },
    Applet { page: Page::System, glyph: "\u{E7F4}", title: "System Properties", desc: "Computer name, performance, environment variables", action: AppletKind::Shell("control.exe", "sysdm.cpl") },
    Applet { page: Page::System, glyph: "\u{E777}", title: "System Restore", desc: "Create or restore Windows restore points", action: AppletKind::Shell("rstrui.exe", "") },
    Applet { page: Page::System, glyph: "\u{E945}", title: "Power Options (Classic)", desc: "Advanced sleep, hibernate & PCIe power settings", action: AppletKind::Shell("control.exe", "powercfg.cpl") },
    Applet { page: Page::System, glyph: "\u{E713}", title: "Services", desc: "Start, stop, and configure Windows services", action: AppletKind::Shell("services.msc", "") },
    Applet { page: Page::System, glyph: "\u{EDA2}", title: "Disk Management", desc: "Partitions, drive letters, and disk formatting", action: AppletKind::Shell("diskmgmt.msc", "") },
    Applet { page: Page::System, glyph: "\u{E9F9}", title: "Event Viewer", desc: "Inspect system, security, and application logs", action: AppletKind::Shell("eventvwr.msc", "") },
    Applet { page: Page::System, glyph: "\u{E823}", title: "Task Scheduler", desc: "Manage scheduled boot and background tasks", action: AppletKind::Shell("taskschd.msc", "") },
    Applet { page: Page::System, glyph: "\u{E756}", title: "Registry Editor", desc: "Edit Windows registry keys directly", action: AppletKind::Shell("regedit.exe", "") },

    // Network & Internet
    Applet { page: Page::Network, glyph: "\u{E839}", title: "Network Connections", desc: "Ethernet, Wi-Fi adapters, DNS & IPv4/IPv6", action: AppletKind::Shell("control.exe", "ncpa.cpl") },
    Applet { page: Page::Network, glyph: "\u{E774}", title: "Internet Options", desc: "Proxy settings, certificates, and security zones", action: AppletKind::Shell("control.exe", "inetcpl.cpl") },
    Applet { page: Page::Network, glyph: "\u{E72C}", title: "Flush DNS Cache", desc: "Clear local DNS resolver cache immediately", action: AppletKind::FlushDns },
    Applet { page: Page::Network, glyph: "\u{E895}", title: "Renew IP Address", desc: "Release and renew DHCP lease on all adapters", action: AppletKind::RenewIp },

    // Hardware & Sound
    Applet { page: Page::Hardware, glyph: "\u{E767}", title: "Sound Devices (Classic)", desc: "Playback, recording, sample rate & spatial audio", action: AppletKind::Shell("control.exe", "mmsys.cpl") },
    Applet { page: Page::Hardware, glyph: "\u{E962}", title: "Mouse Properties", desc: "Pointers, wheel scroll lines, double-click speed", action: AppletKind::Shell("control.exe", "main.cpl") },
    Applet { page: Page::Hardware, glyph: "\u{E765}", title: "Keyboard Properties", desc: "Repeat delay, repeat rate, cursor blink rate", action: AppletKind::Shell("control.exe", "keyboard") },
    Applet { page: Page::Hardware, glyph: "\u{E950}", title: "Device Manager", desc: "Drivers, USB controllers, GPUs, and hardware IDs", action: AppletKind::Shell("devmgmt.msc", "") },
    Applet { page: Page::Hardware, glyph: "\u{E749}", title: "Devices & Printers", desc: "Manage connected peripherals and printers", action: AppletKind::Shell("control.exe", "printers") },
    Applet { page: Page::Hardware, glyph: "\u{E790}", title: "Color Management", desc: "ICC monitor color profiles and calibration", action: AppletKind::Shell("colorcpl.exe", "") },

    // Programs (quick tools above native installed apps list)
    Applet { page: Page::Programs, glyph: "\u{E74C}", title: "Classic Programs & Features", desc: "Open legacy appwiz.cpl uninstaller", action: AppletKind::Shell("control.exe", "appwiz.cpl") },
    Applet { page: Page::Programs, glyph: "\u{E74D}", title: "Turn Windows Features On/Off", desc: "Hyper-V, WSL, .NET Framework, sandbox features", action: AppletKind::Shell("optionalfeatures.exe", "") },

    // User Accounts
    Applet { page: Page::Users, glyph: "\u{E77B}", title: "User Accounts (netplwiz)", desc: "Manage local accounts, passwords, and auto-logon", action: AppletKind::Shell("netplwiz.exe", "") },
    Applet { page: Page::Users, glyph: "\u{E8D7}", title: "Credential Manager", desc: "Saved Windows & web login credentials", action: AppletKind::Shell("control.exe", "/name Microsoft.CredentialManager") },
    Applet { page: Page::Users, glyph: "\u{EA18}", title: "UAC Settings", desc: "Adjust User Account Control prompt level", action: AppletKind::Shell("UserAccountControlSettings.exe", "") },
    Applet { page: Page::Users, glyph: "\u{E716}", title: "Local Users & Groups", desc: "Advanced user group memberships (Administrators)", action: AppletKind::Shell("lusrmgr.msc", "") },

    // Clock & Appearance
    Applet { page: Page::Appearance, glyph: "\u{E823}", title: "Date and Time", desc: "Time zone, internet time sync, additional clocks", action: AppletKind::Shell("control.exe", "timedate.cpl") },
    Applet { page: Page::Appearance, glyph: "\u{E909}", title: "Region & Formats", desc: "Date/currency format and system locale", action: AppletKind::Shell("control.exe", "intl.cpl") },
    Applet { page: Page::Appearance, glyph: "\u{E8D2}", title: "Fonts", desc: "Browse, preview, and install system fonts", action: AppletKind::Shell("control.exe", "fonts") },
    Applet { page: Page::Appearance, glyph: "\u{E8D3}", title: "ClearType Text Tuner", desc: "Fine-tune subpixel font smoothing", action: AppletKind::Shell("cttune.exe", "") },
    Applet { page: Page::Appearance, glyph: "\u{E713}", title: "WinRust Settings", desc: "Display, audio, themes, and WinRust options", action: AppletKind::WinRustSettings },
];

#[derive(Clone)]
struct PowerPlan {
    guid: String,
    name: String,
    active: bool,
}

#[derive(Clone)]
struct InstalledApp {
    name: String,
    publisher: String,
    version: String,
    uninstall: String,
}

#[derive(Clone)]
enum Hit {
    Nav(usize),
    CatCard(Page),
    Applet(usize),
    PowerPlan(usize),
    MouseSlider(RECT),
    MouseAccel,
    UninstallApp(usize),
}

struct State {
    page: Page,
    scale: f32,
    scroll: i32,
    max_scroll: i32,
    query: String,
    search_focus: bool,
    hot: i32,
    hits: Vec<(RECT, Hit)>,
    drag_mouse_slider: Option<RECT>,
    mouse_speed: i32,
    mouse_accel: bool,
    plans: Vec<PowerPlan>,
    apps: Vec<InstalledApp>,
    apps_loaded: bool,
    sys_summary: String,
    toast: Option<(String, u64)>,
}

thread_local! {
    static ST: RefCell<State> = RefCell::new(State {
        page: Page::Overview,
        scale: 1.0,
        scroll: 0,
        max_scroll: 0,
        query: String::new(),
        search_focus: false,
        hot: -1,
        hits: Vec::new(),
        drag_mouse_slider: None,
        mouse_speed: 10,
        mouse_accel: false,
        plans: Vec::new(),
        apps: Vec::new(),
        apps_loaded: false,
        sys_summary: String::new(),
        toast: None,
    });
    static MAIN_HWND: Cell<HWND> = const { Cell::new(null_mut()) };
}

fn sc(v: i32) -> i32 {
    ST.with_borrow(|s| (v as f32 * s.scale).round() as i32)
}

unsafe fn now_ms() -> u64 {
    GetTickCount64()
}

fn set_toast(msg: impl Into<String>) {
    let m = msg.into();
    ST.with_borrow_mut(|s| s.toast = Some((m, unsafe { now_ms() })));
    let hw = MAIN_HWND.get();
    if !hw.is_null() {
        unsafe {
            SetTimer(hw, 1, 2400, None);
            InvalidateRect(hw, null(), 0);
        }
    }
}

unsafe fn read_mouse_settings() -> (i32, bool) {
    let mut speed: i32 = 10;
    SystemParametersInfoW(SPI_GETMOUSESPEED, 0, &mut speed as *mut _ as *mut _, 0);
    let mut params = [0i32; 3];
    SystemParametersInfoW(SPI_GETMOUSE, 0, params.as_mut_ptr() as *mut _, 0);
    (speed.clamp(1, 20), params[2] != 0)
}

unsafe fn set_mouse_speed(speed: i32) {
    let sp = speed.clamp(1, 20);
    SystemParametersInfoW(SPI_SETMOUSESPEED, 0, sp as usize as *mut _, SPIF_UPDATEINIFILE | SPIF_SENDCHANGE);
}

unsafe fn set_mouse_accel(on: bool) {
    let mut params = if on { [6i32, 10, 1] } else { [0i32, 0, 0] };
    SystemParametersInfoW(SPI_SETMOUSE, 0, params.as_mut_ptr() as *mut _, SPIF_UPDATEINIFILE | SPIF_SENDCHANGE);
}

fn load_power_plans() -> Vec<PowerPlan> {
    let Ok(out) = Command::new("powercfg.exe").arg("/list").creation_flags(NO_WINDOW).output() else {
        return vec![];
    };
    let text = String::from_utf8_lossy(&out.stdout);
    let mut plans = Vec::new();
    for line in text.lines() {
        let Some(gi) = line.find("GUID:") else { continue };
        let rest = line[gi + 5..].trim();
        let Some(sp) = rest.find(' ') else { continue };
        let guid = rest[..sp].trim().to_string();
        let active = line.trim_end().ends_with('*');
        let name = if let (Some(l), Some(r)) = (rest.find('('), rest.rfind(')')) {
            rest[l + 1..r].trim().to_string()
        } else {
            guid.clone()
        };
        plans.push(PowerPlan { guid, name, active });
    }
    plans
}

fn load_sys_summary() -> String {
    let host = std::env::var("COMPUTERNAME").unwrap_or_else(|_| "PC".into());
    let mut mem: MEMORYSTATUSEX = unsafe { zeroed() };
    mem.dwLength = size_of::<MEMORYSTATUSEX>() as u32;
    let ram_gb = if unsafe { GlobalMemoryStatusEx(&mut mem) } != 0 {
        mem.ullTotalPhys as f64 / 1_073_741_824.0
    } else {
        0.0
    };
    let cpu = reg_str(HKEY_LOCAL_MACHINE, r"HARDWARE\DESCRIPTION\System\CentralProcessor\0", "ProcessorNameString")
        .unwrap_or_else(|| "Windows x64".into())
        .trim()
        .to_string();
    format!("{host}  •  {cpu}  •  {ram_gb:.1} GB RAM")
}

fn reg_str(root: HKEY, sub: &str, name: &str) -> Option<String> {
    unsafe {
        let mut hk: HKEY = null_mut();
        if RegOpenKeyExW(root, wide(sub).as_ptr(), 0, KEY_READ, &mut hk) != 0 {
            return None;
        }
        let mut ty = 0u32;
        let mut len = 0u32;
        let wn = wide(name);
        if RegQueryValueExW(hk, wn.as_ptr(), null(), &mut ty, null_mut(), &mut len) != 0 || len == 0 || (ty != REG_SZ && ty != REG_EXPAND_SZ) {
            RegCloseKey(hk);
            return None;
        }
        let mut buf = vec![0u16; (len as usize / 2) + 1];
        let ok = RegQueryValueExW(hk, wn.as_ptr(), null(), &mut ty, buf.as_mut_ptr() as *mut u8, &mut len) == 0;
        RegCloseKey(hk);
        if !ok {
            return None;
        }
        let n = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        Some(String::from_utf16_lossy(&buf[..n]))
    }
}

fn load_installed_apps() -> Vec<InstalledApp> {
    let mut out = Vec::new();
    let roots = [
        (HKEY_LOCAL_MACHINE, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall"),
        (HKEY_LOCAL_MACHINE, r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall"),
        (HKEY_CURRENT_USER, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall"),
    ];
    for (root, path) in roots {
        unsafe {
            let mut hk: HKEY = null_mut();
            if RegOpenKeyExW(root, wide(path).as_ptr(), 0, KEY_READ, &mut hk) != 0 {
                continue;
            }
            let mut idx = 0u32;
            let mut name_buf = [0u16; 256];
            loop {
                let mut nlen = name_buf.len() as u32;
                if RegEnumKeyExW(hk, idx, name_buf.as_mut_ptr(), &mut nlen, null_mut(), null_mut(), null_mut(), null_mut()) != 0 {
                    break;
                }
                idx += 1;
                let sub_name = String::from_utf16_lossy(&name_buf[..nlen as usize]);
                let full = format!("{path}\\{sub_name}");
                let Some(dname) = reg_str(root, &full, "DisplayName").filter(|s| !s.trim().is_empty()) else {
                    continue;
                };
                let Some(uninst) = reg_str(root, &full, "UninstallString").filter(|s| !s.trim().is_empty()) else {
                    continue;
                };
                if out.iter().any(|a: &InstalledApp| a.name.eq_ignore_ascii_case(&dname)) {
                    continue;
                }
                let publisher = reg_str(root, &full, "Publisher").unwrap_or_default();
                let version = reg_str(root, &full, "DisplayVersion").unwrap_or_default();
                out.push(InstalledApp { name: dname, publisher, version, uninstall: uninst });
            }
            RegCloseKey(hk);
        }
    }
    out.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    out
}

unsafe fn run_applet(kind: AppletKind) {
    match kind {
        AppletKind::Shell(exe, args) => {
            if exe.eq_ignore_ascii_case("control.exe") && args.to_ascii_lowercase().ends_with(".cpl") {
                let _ = Command::new("rundll32.exe").args(["shell32.dll,Control_RunDLL", args]).spawn();
            } else if exe.eq_ignore_ascii_case("control.exe") && args.eq_ignore_ascii_case("keyboard") {
                let _ = Command::new("rundll32.exe").args(["shell32.dll,Control_RunDLL", "main.cpl,@1"]).spawn();
            } else if exe.eq_ignore_ascii_case("control.exe") && args.eq_ignore_ascii_case("printers") {
                let _ = Command::new("explorer.exe").arg("shell:::{A8A91A66-3A7D-4424-8D24-04E180695C7A}").spawn();
            } else if exe.eq_ignore_ascii_case("control.exe") && args.eq_ignore_ascii_case("fonts") {
                let _ = Command::new("explorer.exe").arg("shell:Fonts").spawn();
            } else if exe.eq_ignore_ascii_case("control.exe") && args.contains("CredentialManager") {
                let _ = Command::new("rundll32.exe").args(["keymgr.dll,KRShowKeyMgr"]).spawn();
            } else {
                ShellExecuteW(null_mut(), wide("open").as_ptr(), wide(exe).as_ptr(), if args.is_empty() { null() } else { wide(args).as_ptr() }, null(), SW_SHOWNORMAL);
            }
        }
        AppletKind::FlushDns => {
            let ok = Command::new("ipconfig.exe").arg("/flushdns").creation_flags(NO_WINDOW).status().is_ok_and(|s| s.success());
            set_toast(if ok { "DNS cache flushed" } else { "Failed to flush DNS cache" });
        }
        AppletKind::RenewIp => {
            set_toast("Renewing IP address…");
            std::thread::spawn(|| {
                let _ = Command::new("ipconfig.exe").arg("/release").creation_flags(NO_WINDOW).status();
                let _ = Command::new("ipconfig.exe").arg("/renew").creation_flags(NO_WINDOW).status();
            });
        }
        AppletKind::WinRustSettings => {
            let p = std::env::var_os("ProgramFiles")
                .map(|pf| std::path::PathBuf::from(pf).join(r"rust-settings\rust-settings.exe"))
                .filter(|p| p.is_file());
            if let Some(exe) = p {
                let _ = Command::new(exe).spawn();
            } else {
                ShellExecuteW(null_mut(), wide("open").as_ptr(), wide("ms-settings:").as_ptr(), null(), null(), SW_SHOWNORMAL);
            }
        }
    }
}

unsafe fn fill_round(dc: HDC, r: RECT, color: u32, rad: i32) {
    let w = (r.right - r.left) as f32;
    let h = (r.bottom - r.top) as f32;
    if w <= 0.0 || h <= 0.0 {
        return;
    }
    if rad <= 0 {
        let br = CreateSolidBrush(color);
        FillRect(dc, &r, br);
        DeleteObject(br);
        return;
    }
    let d = (rad as f32 * 2.0).min(w).min(h);
    let mut g: *mut GpGraphics = null_mut();
    let mut path: *mut GpPath = null_mut();
    let mut br: *mut GpSolidFill = null_mut();
    GdipCreateFromHDC(dc, &mut g);
    GdipSetSmoothingMode(g, SmoothingModeAntiAlias);
    GdipSetPixelOffsetMode(g, PixelOffsetModeHalf);
    GdipCreatePath(FillModeAlternate, &mut path);
    let (x, y) = (r.left as f32, r.top as f32);
    GdipAddPathArc(path, x, y, d, d, 180.0, 90.0);
    GdipAddPathArc(path, x + w - d, y, d, d, 270.0, 90.0);
    GdipAddPathArc(path, x + w - d, y + h - d, d, d, 0.0, 90.0);
    GdipAddPathArc(path, x, y + h - d, d, d, 90.0, 90.0);
    GdipClosePathFigure(path);
    GdipCreateSolidFill(argb(color, 255), &mut br);
    GdipFillPath(g, br as *mut GpBrush, path);
    GdipDeleteBrush(br as *mut GpBrush);
    GdipDeletePath(path);
    GdipDeleteGraphics(g);
}

unsafe fn draw_text(dc: HDC, s: &str, mut r: RECT, color: u32, flags: u32) {
    SetTextColor(dc, color);
    let w = wide(s);
    DrawTextW(dc, w.as_ptr(), w.len() as i32 - 1, &mut r, flags | DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS | DT_NOPREFIX);
}

unsafe fn make_font(px: i32, weight: i32, face: &str) -> HFONT {
    CreateFontW(-sc(px), 0, 0, 0, weight, 0, 0, 0, 1, 0, 0, 5, 0, wide(face).as_ptr())
}

unsafe fn paint(hwnd: HWND) {
    let mut ps: PAINTSTRUCT = zeroed();
    let wdc = BeginPaint(hwnd, &mut ps);
    let mut cr: RECT = zeroed();
    GetClientRect(hwnd, &mut cr);
    let (cw, ch) = (cr.right, cr.bottom);
    if cw <= 0 || ch <= 0 {
        EndPaint(hwnd, &ps);
        return;
    }

    let dc = CreateCompatibleDC(wdc);
    let bmp = CreateCompatibleBitmap(wdc, cw, ch);
    let old = SelectObject(dc, bmp);
    SetBkMode(dc, TRANSPARENT as i32);

    let p = pal();
    fill_round(dc, cr, p.bg, 0);

    let f_title = make_font(22, 600, "Segoe UI");
    let f_head = make_font(15, 600, "Segoe UI");
    let f_body = make_font(13, 400, "Segoe UI");
    let f_small = make_font(12, 400, "Segoe UI");
    let f_glyph = make_font(18, 400, "Segoe MDL2 Assets");
    let f_glyph_sm = make_font(15, 400, "Segoe MDL2 Assets");
    let old_f = SelectObject(dc, f_body);

    let side_w = sc(224);
    fill_round(dc, RECT { left: 0, top: 0, right: side_w, bottom: ch }, p.side, 0);
    fill_round(dc, RECT { left: side_w, top: 0, right: side_w + 1, bottom: ch }, p.line, 0);

    let mut new_hits: Vec<(RECT, Hit)> = Vec::new();
    let (page, scroll, hot, query, search_focus, mouse_speed, mouse_accel, plans, apps, sys_summary, toast) = ST.with_borrow(|s| {
        (s.page, s.scroll, s.hot, s.query.clone(), s.search_focus, s.mouse_speed, s.mouse_accel, s.plans.clone(), s.apps.clone(), s.sys_summary.clone(), s.toast.clone())
    });

    // Sidebar header
    SelectObject(dc, f_glyph);
    draw_text(dc, "\u{E713}", RECT { left: sc(18), top: sc(18), right: sc(44), bottom: sc(48) }, p.accent, DT_CENTER);
    SelectObject(dc, f_head);
    draw_text(dc, "Control Panel", RECT { left: sc(48), top: sc(18), right: side_w - sc(12), bottom: sc(48) }, p.text, DT_LEFT);

    // Sidebar nav items
    for (idx, &(pg, glyph, label)) in PAGES.iter().enumerate() {
        let y = sc(66) + idx as i32 * sc(40);
        let r = RECT { left: sc(10), top: y, right: side_w - sc(10), bottom: y + sc(34) };
        let hi = new_hits.len() as i32;
        let sel = page == pg && query.is_empty();
        if sel {
            fill_round(dc, r, mix(p.card, p.accent, 0.16), sc(8));
            fill_round(dc, RECT { left: r.left, top: r.top + sc(7), right: r.left + sc(3), bottom: r.bottom - sc(7) }, p.accent, sc(2));
        } else if hot == hi {
            fill_round(dc, r, p.hover, sc(8));
        }
        SelectObject(dc, f_glyph_sm);
        draw_text(dc, glyph, RECT { left: r.left + sc(10), top: r.top, right: r.left + sc(34), bottom: r.bottom }, if sel { p.accent } else { p.dim }, DT_CENTER);
        SelectObject(dc, f_body);
        draw_text(dc, label, RECT { left: r.left + sc(38), top: r.top, right: r.right - sc(8), bottom: r.bottom }, if sel { p.text } else { mix(p.dim, p.text, 0.65) }, DT_LEFT);
        new_hits.push((r, Hit::Nav(idx)));
    }

    // Main content header + search box
    let ml = side_w + sc(28);
    let mr = cw - sc(28);
    let top_bar_h = sc(76);
    let title_str = if !query.is_empty() {
        "Search Results"
    } else {
        PAGES.iter().find(|x| x.0 == page).map_or("Control Panel", |x| x.2)
    };
    SelectObject(dc, f_title);
    draw_text(dc, title_str, RECT { left: ml, top: sc(18), right: mr - sc(260), bottom: sc(52) }, p.text, DT_LEFT);

    // Search pill on top-right
    let sr = RECT { left: (mr - sc(250)).max(ml + sc(180)), top: sc(20), right: mr, bottom: sc(54) };
    fill_round(dc, sr, p.card, sc(8));
    if search_focus || !query.is_empty() {
        fill_round(dc, RECT { left: sr.left + sc(8), top: sr.bottom - sc(2), right: sr.right - sc(8), bottom: sr.bottom }, p.accent, sc(1));
    }
    SelectObject(dc, f_glyph_sm);
    draw_text(dc, "\u{E721}", RECT { left: sr.left + sc(8), top: sr.top, right: sr.left + sc(32), bottom: sr.bottom }, p.dim, DT_CENTER);
    SelectObject(dc, f_body);
    let q_disp = if query.is_empty() { "Type to search settings…" } else { &query };
    draw_text(dc, q_disp, RECT { left: sr.left + sc(34), top: sr.top, right: sr.right - sc(10), bottom: sr.bottom }, if query.is_empty() { p.dim } else { p.text }, DT_LEFT);

    // Clip scrollable body
    let body_r = RECT { left: side_w + 1, top: top_bar_h, right: cw, bottom: ch };
    let clip = CreateRectRgn(body_r.left, body_r.top, body_r.right, body_r.bottom);
    SelectClipRgn(dc, clip);

    let mut y = top_bar_h - scroll;
    let content_w = (mr - ml).max(sc(300));
    let q_low = query.to_lowercase();

    // Helper to draw a 2-column grid of applets
    let draw_applets = |dc: HDC, y: &mut i32, list: &[(usize, &Applet)], hits: &mut Vec<(RECT, Hit)>| {
        let gap = sc(12);
        let cols = if content_w >= sc(560) { 2 } else { 1 };
        let card_w = (content_w - gap * (cols - 1)) / cols;
        let card_h = sc(72);
        for (i, &(orig_idx, ap)) in list.iter().enumerate() {
            let col = (i as i32) % cols;
            let row = (i as i32) / cols;
            let cx = ml + col * (card_w + gap);
            let cy = *y + row * (card_h + gap);
            let r = RECT { left: cx, top: cy, right: cx + card_w, bottom: cy + card_h };
            let hi = hits.len() as i32;
            let is_hot = hot == hi;
            fill_round(dc, r, if is_hot { p.hover } else { p.card }, sc(10));
            let icon_tile = RECT { left: r.left + sc(14), top: r.top + sc(16), right: r.left + sc(54), bottom: r.top + sc(56) };
            fill_round(dc, icon_tile, mix(p.bg, p.accent, 0.16), sc(8));
            SelectObject(dc, f_glyph);
            draw_text(dc, ap.glyph, icon_tile, p.accent, DT_CENTER);
            SelectObject(dc, f_head);
            draw_text(dc, ap.title, RECT { left: r.left + sc(66), top: r.top + sc(12), right: r.right - sc(12), bottom: r.top + sc(36) }, p.text, DT_LEFT);
            SelectObject(dc, f_small);
            draw_text(dc, ap.desc, RECT { left: r.left + sc(66), top: r.top + sc(36), right: r.right - sc(12), bottom: r.top + sc(58) }, p.dim, DT_LEFT);
            hits.push((r, Hit::Applet(orig_idx)));
        }
        let rows = (list.len() as i32 + cols - 1) / cols;
        if rows > 0 {
            *y += rows * (card_h + gap) + sc(6);
        }
    };

    if !q_low.is_empty() {
        let matched: Vec<(usize, &Applet)> = APPLETS
            .iter()
            .enumerate()
            .filter(|(_, a)| a.title.to_lowercase().contains(&q_low) || a.desc.to_lowercase().contains(&q_low))
            .collect();
        if !matched.is_empty() {
            draw_applets(dc, &mut y, &matched, &mut new_hits);
        }
        // Also search installed apps if loaded
        let matched_apps: Vec<(usize, &InstalledApp)> = apps
            .iter()
            .enumerate()
            .filter(|(_, a)| a.name.to_lowercase().contains(&q_low) || a.publisher.to_lowercase().contains(&q_low))
            .take(30)
            .collect();
        if !matched_apps.is_empty() {
            SelectObject(dc, f_head);
            draw_text(dc, "Installed Programs", RECT { left: ml, top: y, right: mr, bottom: y + sc(26) }, p.dim, DT_LEFT);
            y += sc(30);
            for (idx, app) in matched_apps {
                let r = RECT { left: ml, top: y, right: mr, bottom: y + sc(48) };
                fill_round(dc, r, p.card, sc(8));
                SelectObject(dc, f_body);
                draw_text(dc, &app.name, RECT { left: r.left + sc(14), top: r.top + sc(4), right: r.right - sc(120), bottom: r.top + sc(26) }, p.text, DT_LEFT);
                SelectObject(dc, f_small);
                let sub = if app.version.is_empty() { app.publisher.clone() } else { format!("{}  •  {}", app.publisher, app.version) };
                draw_text(dc, &sub, RECT { left: r.left + sc(14), top: r.top + sc(24), right: r.right - sc(120), bottom: r.bottom - sc(4) }, p.dim, DT_LEFT);
                let br = RECT { left: r.right - sc(98), top: r.top + sc(10), right: r.right - sc(12), bottom: r.bottom - sc(10) };
                let hi = new_hits.len() as i32;
                fill_round(dc, br, if hot == hi { p.danger } else { mix(p.card, p.danger, 0.25) }, sc(6));
                SelectObject(dc, f_small);
                draw_text(dc, "Uninstall", br, p.text, DT_CENTER);
                new_hits.push((br, Hit::UninstallApp(idx)));
                y += sc(54);
            }
        }
        if matched.is_empty() && apps.iter().all(|a| !a.name.to_lowercase().contains(&q_low)) {
            SelectObject(dc, f_body);
            draw_text(dc, "No matching Control Panel items found.", RECT { left: ml, top: y + sc(12), right: mr, bottom: y + sc(40) }, p.dim, DT_LEFT);
        }
    } else {
        match page {
            Page::Overview => {
                // System summary banner
                let ban = RECT { left: ml, top: y, right: mr, bottom: y + sc(48) };
                fill_round(dc, ban, mix(p.card, p.accent, 0.08), sc(10));
                SelectObject(dc, f_glyph_sm);
                draw_text(dc, "\u{E7F4}", RECT { left: ban.left + sc(14), top: ban.top, right: ban.left + sc(38), bottom: ban.bottom }, p.accent, DT_CENTER);
                SelectObject(dc, f_body);
                draw_text(dc, &sys_summary, RECT { left: ban.left + sc(44), top: ban.top, right: ban.right - sc(14), bottom: ban.bottom }, p.text, DT_LEFT);
                y += sc(64);

                // Category cards (2-col grid)
                let cats = [
                    (Page::System, "\u{E7F4}", "System & Security", "Power plans, Firewall, Services, Disks, Restore"),
                    (Page::Network, "\u{E774}", "Network & Internet", "Adapters, DNS flush, IP renew, Proxy options"),
                    (Page::Hardware, "\u{E7F3}", "Hardware & Sound", "Mouse speed, Sound devices, Device Manager"),
                    (Page::Programs, "\u{E74C}", "Programs & Features", "Dark-mode app uninstaller & Windows features"),
                    (Page::Users, "\u{E77B}", "User Accounts", "Accounts, Credential Manager, UAC settings"),
                    (Page::Appearance, "\u{E790}", "Clock & Appearance", "Date & time, Region, Fonts, ClearType, Themes"),
                ];
                let gap = sc(14);
                let cols = if content_w >= sc(560) { 2 } else { 1 };
                let cw_card = (content_w - gap * (cols - 1)) / cols;
                let ch_card = sc(84);
                for (i, &(pg, glyph, title, desc)) in cats.iter().enumerate() {
                    let cx = ml + (i as i32 % cols) * (cw_card + gap);
                    let cy = y + (i as i32 / cols) * (ch_card + gap);
                    let r = RECT { left: cx, top: cy, right: cx + cw_card, bottom: cy + ch_card };
                    let hi = new_hits.len() as i32;
                    fill_round(dc, r, if hot == hi { p.hover } else { p.card }, sc(12));
                    let tile = RECT { left: r.left + sc(16), top: r.top + sc(20), right: r.left + sc(60), bottom: r.top + sc(64) };
                    fill_round(dc, tile, mix(p.bg, p.accent, 0.18), sc(10));
                    SelectObject(dc, f_glyph);
                    draw_text(dc, glyph, tile, p.accent, DT_CENTER);
                    SelectObject(dc, f_head);
                    draw_text(dc, title, RECT { left: r.left + sc(74), top: r.top + sc(16), right: r.right - sc(14), bottom: r.top + sc(42) }, p.text, DT_LEFT);
                    SelectObject(dc, f_small);
                    draw_text(dc, desc, RECT { left: r.left + sc(74), top: r.top + sc(42), right: r.right - sc(14), bottom: r.top + sc(66) }, p.dim, DT_LEFT);
                    new_hits.push((r, Hit::CatCard(pg)));
                }
                let rows = (cats.len() as i32 + cols - 1) / cols;
                y += rows * (ch_card + gap);
            }
            Page::System => {
                // Built-in Power Plan switcher card
                if !plans.is_empty() {
                    SelectObject(dc, f_head);
                    draw_text(dc, "Power Plan", RECT { left: ml, top: y, right: mr, bottom: y + sc(24) }, p.dim, DT_LEFT);
                    y += sc(28);
                    let gap = sc(10);
                    let cols = (plans.len() as i32).clamp(1, 3);
                    let pw = (content_w - gap * (cols - 1)) / cols;
                    for (i, pl) in plans.iter().enumerate() {
                        let col = (i as i32) % cols;
                        let row = (i as i32) / cols;
                        let r = RECT { left: ml + col * (pw + gap), top: y + row * sc(52), right: ml + col * (pw + gap) + pw, bottom: y + row * sc(52) + sc(42) };
                        let hi = new_hits.len() as i32;
                        let bg = if pl.active { mix(p.card, p.accent, 0.28) } else if hot == hi { p.hover } else { p.card };
                        fill_round(dc, r, bg, sc(8));
                        if pl.active {
                            fill_round(dc, RECT { left: r.left + sc(10), top: r.top + sc(16), right: r.left + sc(20), bottom: r.top + sc(26) }, p.accent, sc(10));
                        }
                        SelectObject(dc, f_body);
                        draw_text(dc, &pl.name, RECT { left: r.left + if pl.active { sc(28) } else { sc(14) }, top: r.top, right: r.right - sc(10), bottom: r.bottom }, p.text, DT_LEFT);
                        new_hits.push((r, Hit::PowerPlan(i)));
                    }
                    let rows = (plans.len() as i32 + cols - 1) / cols;
                    y += rows * sc(52) + sc(10);
                }
                let list: Vec<(usize, &Applet)> = APPLETS.iter().enumerate().filter(|(_, a)| a.page == Page::System).collect();
                draw_applets(dc, &mut y, &list, &mut new_hits);
            }
            Page::Hardware => {
                // Built-in Mouse Speed slider & Pointer Precision toggle
                let card = RECT { left: ml, top: y, right: mr, bottom: y + sc(104) };
                fill_round(dc, card, p.card, sc(10));
                SelectObject(dc, f_head);
                draw_text(dc, "Mouse Sensitivity", RECT { left: card.left + sc(16), top: card.top + sc(10), right: card.right - sc(100), bottom: card.top + sc(32) }, p.text, DT_LEFT);
                SelectObject(dc, f_body);
                draw_text(dc, &format!("{mouse_speed} / 20"), RECT { left: card.right - sc(90), top: card.top + sc(10), right: card.right - sc(16), bottom: card.top + sc(32) }, p.accent, DT_RIGHT);

                let track = RECT { left: card.left + sc(16), top: card.top + sc(42), right: card.right - sc(16), bottom: card.top + sc(56) };
                let ty = (track.top + track.bottom) / 2;
                let frac = ((mouse_speed - 1) as f32 / 19.0).clamp(0.0, 1.0);
                let kx = track.left + ((track.right - track.left) as f32 * frac) as i32;
                fill_round(dc, RECT { left: track.left, top: ty - sc(2), right: track.right, bottom: ty + sc(2) }, p.line, sc(4));
                fill_round(dc, RECT { left: track.left, top: ty - sc(2), right: kx.max(track.left + sc(4)), bottom: ty + sc(2) }, p.accent, sc(4));
                let kr = sc(7);
                fill_round(dc, RECT { left: kx - kr, top: ty - kr, right: kx + kr, bottom: ty + kr }, p.text, kr * 2);
                fill_round(dc, RECT { left: kx - kr + sc(2), top: ty - kr + sc(2), right: kx + kr - sc(2), bottom: ty + kr - sc(2) }, p.accent, kr * 2);
                new_hits.push((track, Hit::MouseSlider(track)));

                // Pointer precision toggle row
                let tr = RECT { left: card.left + sc(10), top: card.top + sc(64), right: card.right - sc(10), bottom: card.bottom - sc(8) };
                let hi = new_hits.len() as i32;
                if hot == hi {
                    fill_round(dc, tr, p.hover, sc(6));
                }
                SelectObject(dc, f_body);
                draw_text(dc, "Enhance pointer precision (mouse acceleration)", RECT { left: tr.left + sc(8), top: tr.top, right: tr.right - sc(70), bottom: tr.bottom }, p.text, DT_LEFT);
                let pill = RECT { left: tr.right - sc(48), top: tr.top + sc(5), right: tr.right - sc(8), bottom: tr.bottom - sc(5) };
                fill_round(dc, pill, if mouse_accel { p.accent } else { p.line }, sc(20));
                let kd = (pill.bottom - pill.top) - sc(6);
                let knob_x = if mouse_accel { pill.right - kd - sc(3) } else { pill.left + sc(3) };
                fill_round(dc, RECT { left: knob_x, top: pill.top + sc(3), right: knob_x + kd, bottom: pill.top + sc(3) + kd }, p.text, kd);
                new_hits.push((tr, Hit::MouseAccel));
                y += sc(118);

                let list: Vec<(usize, &Applet)> = APPLETS.iter().enumerate().filter(|(_, a)| a.page == Page::Hardware).collect();
                draw_applets(dc, &mut y, &list, &mut new_hits);
            }
            Page::Programs => {
                let list: Vec<(usize, &Applet)> = APPLETS.iter().enumerate().filter(|(_, a)| a.page == Page::Programs).collect();
                draw_applets(dc, &mut y, &list, &mut new_hits);
                SelectObject(dc, f_head);
                draw_text(dc, &format!("Installed Programs ({})", apps.len()), RECT { left: ml, top: y, right: mr, bottom: y + sc(26) }, p.dim, DT_LEFT);
                y += sc(32);
                for (idx, app) in apps.iter().enumerate() {
                    if y + sc(52) >= top_bar_h && y <= ch {
                        let r = RECT { left: ml, top: y, right: mr, bottom: y + sc(48) };
                        fill_round(dc, r, p.card, sc(8));
                        SelectObject(dc, f_body);
                        draw_text(dc, &app.name, RECT { left: r.left + sc(14), top: r.top + sc(4), right: r.right - sc(118), bottom: r.top + sc(26) }, p.text, DT_LEFT);
                        SelectObject(dc, f_small);
                        let sub = if app.version.is_empty() { app.publisher.clone() } else if app.publisher.is_empty() { app.version.clone() } else { format!("{}  •  {}", app.publisher, app.version) };
                        draw_text(dc, &sub, RECT { left: r.left + sc(14), top: r.top + sc(24), right: r.right - sc(118), bottom: r.bottom - sc(4) }, p.dim, DT_LEFT);
                        let br = RECT { left: r.right - sc(98), top: r.top + sc(10), right: r.right - sc(12), bottom: r.bottom - sc(10) };
                        let hi = new_hits.len() as i32;
                        fill_round(dc, br, if hot == hi { p.danger } else { mix(p.card, p.danger, 0.25) }, sc(6));
                        SelectObject(dc, f_small);
                        draw_text(dc, "Uninstall", br, p.text, DT_CENTER);
                        new_hits.push((br, Hit::UninstallApp(idx)));
                    }
                    y += sc(54);
                }
            }
            _ => {
                let list: Vec<(usize, &Applet)> = APPLETS.iter().enumerate().filter(|(_, a)| a.page == page).collect();
                draw_applets(dc, &mut y, &list, &mut new_hits);
            }
        }
    }

    SelectClipRgn(dc, null_mut());
    DeleteObject(clip);

    let total_h = (y + scroll) - top_bar_h + sc(24);
    let max_scroll = (total_h - (ch - top_bar_h)).max(0);
    ST.with_borrow_mut(|s| {
        s.hits = new_hits;
        s.max_scroll = max_scroll;
        if s.scroll > max_scroll {
            s.scroll = max_scroll;
        }
    });

    // Toast notification
    if let Some((msg, t0)) = toast {
        if now_ms().saturating_sub(t0) < 2300 {
            let tw = sc(260);
            let tr = RECT { left: cw - tw - sc(24), top: ch - sc(54), right: cw - sc(24), bottom: ch - sc(18) };
            fill_round(dc, tr, mix(p.card, p.good, 0.25), sc(8));
            SelectObject(dc, f_body);
            draw_text(dc, &msg, tr, p.text, DT_CENTER);
        }
    }

    BitBlt(wdc, 0, 0, cw, ch, dc, 0, 0, SRCCOPY);
    SelectObject(dc, old_f);
    for f in [f_title, f_head, f_body, f_small, f_glyph, f_glyph_sm] {
        DeleteObject(f);
    }
    SelectObject(dc, old);
    DeleteObject(bmp);
    DeleteDC(dc);
    EndPaint(hwnd, &ps);
}

unsafe fn update_mouse_slider(x: i32, track: RECT) {
    let frac = ((x - track.left) as f32 / (track.right - track.left).max(1) as f32).clamp(0.0, 1.0);
    let sp = 1 + (frac * 19.0).round() as i32;
    let changed = ST.with_borrow_mut(|s| {
        if s.mouse_speed != sp {
            s.mouse_speed = sp;
            true
        } else {
            false
        }
    });
    if changed {
        set_mouse_speed(sp);
        InvalidateRect(MAIN_HWND.get(), null(), 0);
    }
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_PAINT => paint(hwnd),
        WM_ERASEBKGND => return 1,
        WM_SIZE => {
            InvalidateRect(hwnd, null(), 0);
        }
        WM_DPICHANGED => {
            let dpi = (wp & 0xFFFF) as f32;
            ST.with_borrow_mut(|s| s.scale = (dpi / 96.0).max(1.0));
            let r = &*(lp as *const RECT);
            SetWindowPos(hwnd, null_mut(), r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE);
            InvalidateRect(hwnd, null(), 0);
        }
        WM_TIMER if wp == 1 => {
            KillTimer(hwnd, 1);
            ST.with_borrow_mut(|s| s.toast = None);
            InvalidateRect(hwnd, null(), 0);
        }
        WM_MOUSEWHEEL => {
            let delta = ((wp >> 16) as i16) as i32;
            ST.with_borrow_mut(|s| {
                s.scroll = (s.scroll - delta / 2).clamp(0, s.max_scroll);
            });
            InvalidateRect(hwnd, null(), 0);
        }
        WM_MOUSEMOVE => {
            let x = (lp & 0xFFFF) as i16 as i32;
            let y = (lp >> 16) as i16 as i32;
            let drag = ST.with_borrow(|s| s.drag_mouse_slider);
            if let Some(track) = drag {
                update_mouse_slider(x, track);
                return 0;
            }
            let mut tme = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: hwnd, dwHoverTime: 0 };
            TrackMouseEvent(&mut tme);
            let now = ST.with_borrow(|s| {
                s.hits.iter().position(|(r, _)| x >= r.left && x < r.right && y >= r.top && y < r.bottom).map_or(-1, |i| i as i32)
            });
            let changed = ST.with_borrow_mut(|s| {
                if s.hot != now { s.hot = now; true } else { false }
            });
            if changed {
                InvalidateRect(hwnd, null(), 0);
            }
        }
        WM_MOUSELEAVE => {
            ST.with_borrow_mut(|s| s.hot = -1);
            InvalidateRect(hwnd, null(), 0);
        }
        WM_LBUTTONDOWN => {
            let x = (lp & 0xFFFF) as i16 as i32;
            let y = (lp >> 16) as i16 as i32;
            let clicked = ST.with_borrow(|s| {
                s.hits.iter().find(|(r, _)| x >= r.left && x < r.right && y >= r.top && y < r.bottom).map(|(_, h)| h.clone())
            });
            if let Some(hit) = clicked {
                match hit {
                    Hit::Nav(idx) => {
                        let pg = PAGES[idx].0;
                        let need_apps = pg == Page::Programs && ST.with_borrow(|s| !s.apps_loaded);
                        if need_apps {
                            let loaded = load_installed_apps();
                            ST.with_borrow_mut(|s| { s.apps = loaded; s.apps_loaded = true; });
                        }
                        ST.with_borrow_mut(|s| { s.page = pg; s.query.clear(); s.scroll = 0; s.hot = -1; });
                    }
                    Hit::CatCard(pg) => {
                        let need_apps = pg == Page::Programs && ST.with_borrow(|s| !s.apps_loaded);
                        if need_apps {
                            let loaded = load_installed_apps();
                            ST.with_borrow_mut(|s| { s.apps = loaded; s.apps_loaded = true; });
                        }
                        ST.with_borrow_mut(|s| { s.page = pg; s.scroll = 0; s.hot = -1; });
                    }
                    Hit::Applet(i) => run_applet(APPLETS[i].action),
                    Hit::PowerPlan(i) => {
                        if let Some(pl) = ST.with_borrow(|s| s.plans.get(i).cloned()) {
                            let _ = Command::new("powercfg.exe").args(["/setactive", &pl.guid]).creation_flags(NO_WINDOW).status();
                            let refreshed = load_power_plans();
                            ST.with_borrow_mut(|s| s.plans = refreshed);
                            set_toast(format!("Power plan: {}", pl.name));
                        }
                    }
                    Hit::MouseSlider(track) => {
                        ST.with_borrow_mut(|s| s.drag_mouse_slider = Some(track));
                        SetCapture(hwnd);
                        update_mouse_slider(x, track);
                    }
                    Hit::MouseAccel => {
                        let next = ST.with_borrow_mut(|s| { s.mouse_accel = !s.mouse_accel; s.mouse_accel });
                        set_mouse_accel(next);
                        set_toast(if next { "Pointer precision enabled" } else { "Pointer precision disabled" });
                    }
                    Hit::UninstallApp(i) => {
                        if let Some(cmd) = ST.with_borrow(|s| s.apps.get(i).map(|a| a.uninstall.clone())) {
                            let _ = Command::new("cmd.exe").args(["/c", &cmd]).creation_flags(NO_WINDOW).spawn();
                            set_toast("Launched uninstaller");
                        }
                    }
                }
                InvalidateRect(hwnd, null(), 0);
            }
        }
        WM_LBUTTONUP => {
            if ST.with_borrow_mut(|s| s.drag_mouse_slider.take()).is_some() {
                ReleaseCapture();
            }
        }
        WM_CHAR => {
            let ch = wp as u32;
            let need_apps = ST.with_borrow(|s| !s.apps_loaded);
            if need_apps && ch >= 32 {
                let loaded = load_installed_apps();
                ST.with_borrow_mut(|s| { s.apps = loaded; s.apps_loaded = true; });
            }
            ST.with_borrow_mut(|s| {
                s.search_focus = true;
                if ch == 8 {
                    s.query.pop();
                } else if ch == 27 {
                    s.query.clear();
                    s.search_focus = false;
                } else if ch >= 32 {
                    if let Some(c) = char::from_u32(ch) {
                        s.query.push(c);
                    }
                }
                s.scroll = 0;
            });
            InvalidateRect(hwnd, null(), 0);
        }
        WM_DESTROY => PostQuitMessage(0),
        _ => return DefWindowProcW(hwnd, msg, wp, lp),
    }
    0
}

fn main() {
    // Handle IFEO control.exe redirection: if invoked with a specific .cpl / sub-applet argument,
    // forward directly via rundll32/explorer so sub-applets still open without looping.
    let extra: Vec<String> = std::env::args()
        .skip(1)
        .filter(|a| {
            let l = a.trim_matches('"').to_ascii_lowercase();
            !(l == "control" || l == "control.exe" || l.ends_with("\\control.exe"))
        })
        .collect();
    if !extra.is_empty() {
        let joined = extra.join(" ");
        let low = joined.to_ascii_lowercase();
        if low.ends_with(".cpl") || low.contains(".cpl,") {
            let _ = Command::new("rundll32.exe").args(["shell32.dll,Control_RunDLL", &joined]).spawn();
            return;
        } else if low == "keyboard" {
            let _ = Command::new("rundll32.exe").args(["shell32.dll,Control_RunDLL", "main.cpl,@1"]).spawn();
            return;
        } else if low == "printers" {
            let _ = Command::new("explorer.exe").arg("shell:::{A8A91A66-3A7D-4424-8D24-04E180695C7A}").spawn();
            return;
        } else if low == "fonts" {
            let _ = Command::new("explorer.exe").arg("shell:Fonts").spawn();
            return;
        } else if low.contains("credentialmanager") {
            let _ = Command::new("rundll32.exe").args(["keymgr.dll,KRShowKeyMgr"]).spawn();
            return;
        }
    }

    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let mut tok = 0usize;
        let inp = GdiplusStartupInput { GdiplusVersion: 1, ..zeroed() };
        GdiplusStartup(&mut tok, &inp, null_mut());

        let (ms, ma) = read_mouse_settings();
        let plans = load_power_plans();
        let summary = load_sys_summary();
        ST.with_borrow_mut(|s| {
            s.mouse_speed = ms;
            s.mouse_accel = ma;
            s.plans = plans;
            s.sys_summary = summary;
        });

        let hi = GetModuleHandleW(null());
        let cls = wide("WinRustControlPanel");
        let wc = WNDCLASSW {
            lpfnWndProc: Some(wndproc),
            hInstance: hi,
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            hIcon: LoadIconW(hi, 1 as *const u16),
            lpszClassName: cls.as_ptr(),
            ..zeroed()
        };
        RegisterClassW(&wc);

        let hwnd = CreateWindowExW(
            0,
            cls.as_ptr(),
            wide("WinRust Control Panel").as_ptr(),
            WS_OVERLAPPEDWINDOW | WS_VISIBLE,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            980,
            660,
            null_mut(),
            null_mut(),
            hi,
            null(),
        );
        MAIN_HWND.set(hwnd);
        let dark: i32 = 1;
        DwmSetWindowAttribute(hwnd, DWMWA_USE_IMMERSIVE_DARK_MODE, &dark as *const _ as *const _, size_of::<i32>() as u32);
        let dpi = GetDpiForWindow(hwnd) as f32;
        ST.with_borrow_mut(|s| s.scale = (dpi / 96.0).max(1.0));
        InvalidateRect(hwnd, null(), 0);
        winrust_common::mem::trim_self();

        let mut msg: MSG = zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}
