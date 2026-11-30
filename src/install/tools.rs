//! wiztree, photoview, rust-settings, debloat, purge: small stand-alone tools, one exe each in its own Program Files folder.
use crate::*;

// ---------- wiztree, photoview, debloat: small stand-alone tools, one exe each in its own Program Files folder ----------

pub(crate) fn wz_dir() -> PathBuf {
    program_files().join("wiztree")
}

pub(crate) fn pv_dir() -> PathBuf {
    program_files().join("photoview")
}

pub(crate) fn rp_dir() -> PathBuf {
    program_files().join("rustpad")
}

pub(crate) fn st_dir() -> PathBuf {
    program_files().join("rust-settings")
}

pub(crate) fn rc_dir() -> PathBuf {
    program_files().join("rust-control")
}

pub(crate) fn pu_dir() -> PathBuf {
    program_files().join("purge")
}

pub(crate) fn db_dir() -> PathBuf {
    program_files().join("debloat")
}

/// Copies `exe` out of the payload into `dir` (an update: the running copy is killed first) and adds the Start Menu shortcut `lnk`.
pub(crate) fn tool_install(exe: &str, dir: &Path, lnk: Option<&str>) -> Result<(), String> {
    with_payload(&[exe], |d| {
        let _ = run("taskkill", &["/f", "/im", exe]);
        fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        let dst = dir.join(exe);
        put(&d.join(exe), &dst)?;
        if let Some(n) = lnk {
            soft(&tf!("ярлык «{n}» в меню Пуск не создан, поиск его не увидит", "Start menu shortcut '{n}' was not created, search will not find it", ja: "スタート メニューのショートカット '{n}' を作成できませんでした。検索で見つかりません", pt: "O atalho '{n}' do menu Iniciar não foi criado; a pesquisa não o encontrará", zh: "开始菜单快捷方式「{n}」未创建，搜索将找不到它"), shortcut(&start_lnk(n), &dst, ""));
        }
        Ok(())
    })
}

pub(crate) fn tool_remove(exe: &str, dir: &Path, lnk: Option<&str>) {
    if let Some(n) = lnk {
        let _ = fs::remove_file(start_lnk(n));
    }
    let _ = run("taskkill", &["/f", "/im", exe]);
    let _ = fs::remove_dir_all(dir);
}

pub(crate) fn st_install() -> Result<(), String> {
    tool_install("rust-settings.exe", &st_dir(), Some("WinRust Settings"))
}

pub(crate) fn st_uninstall() -> Result<(), String> {
    tool_remove("rust-settings.exe", &st_dir(), Some("WinRust Settings")); // also ends the night-light helper (same exe)
    // what the night-light switch left for the user: its autostart value and its setting
    let _ = run("reg", &["delete", r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run", "/v", "WinRustNightLight", "/f"]);
    let _ = run("reg", &["delete", r"HKCU\Software\WinRust\NightLight", "/f"]);
    Ok(())
}

pub(crate) fn wz_install() -> Result<(), String> {
    tool_install("wiztree.exe", &wz_dir(), Some("WinRust Disk"))
}

pub(crate) fn rc_install() -> Result<(), String> {
    tool_install("rust-control.exe", &rc_dir(), Some("WinRust Control Panel"))?;
    let exe = rc_dir().join("rust-control.exe");
    // Redirect control.exe via IFEO (reversible on uninstall) so launching Control Panel opens WinRust Control Panel
    run("reg", &["add", r"HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Image File Execution Options\control.exe", "/v", "Debugger", "/t", "REG_SZ", "/d", &format!("\"{}\"", exe.display()), "/f"])
}

pub(crate) fn rc_uninstall() -> Result<(), String> {
    let _ = run("reg", &["delete", r"HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Image File Execution Options\control.exe", "/v", "Debugger", "/f"]);
    tool_remove("rust-control.exe", &rc_dir(), Some("WinRust Control Panel"));
    Ok(())
}

pub(crate) fn wz_uninstall() -> Result<(), String> {
    tool_remove("wiztree.exe", &wz_dir(), Some("WinRust Disk"));
    Ok(())
}

pub(crate) const PV_EXTS: [&str; 11] = ["jpg", "jpeg", "jfif", "png", "bmp", "gif", "tif", "tiff", "webp", "heic", "avif"]; // keep in step with photoview's EXTS
pub(crate) const PV_PROG: &str = "WinRustPhoto";
pub(crate) const PV_APP: &str = "WinRust Photo Viewer";

/// "Open with" entry and a Default apps entry; the default itself stays the user's choice (Windows does not allow setting it from code).
pub(crate) fn pv_install() -> Result<(), String> {
    tool_install("photoview.exe", &pv_dir(), Some("Photo viewer"))?;
    let exe = pv_dir().join("photoview.exe").display().to_string().replace('\\', r"\\");
    let mut reg = format!(
        "Windows Registry Editor Version 5.00\r\n\r\n[HKEY_LOCAL_MACHINE\\SOFTWARE\\Classes\\{PV_PROG}]\r\n@=\"Picture\"\r\n\r\n[HKEY_LOCAL_MACHINE\\SOFTWARE\\Classes\\{PV_PROG}\\shell\\open\\command]\r\n@=\"\\\"{exe}\\\" \\\"%1\\\"\"\r\n\r\n\
         [HKEY_LOCAL_MACHINE\\SOFTWARE\\WinRust\\PhotoView\\Capabilities]\r\n\"ApplicationName\"=\"{PV_APP}\"\r\n\"ApplicationDescription\"=\"Fast picture viewer\"\r\n\r\n[HKEY_LOCAL_MACHINE\\SOFTWARE\\WinRust\\PhotoView\\Capabilities\\FileAssociations]\r\n"
    );
    for e in PV_EXTS {
        reg += &format!("\".{e}\"=\"{PV_PROG}\"\r\n");
    }
    reg += &format!("\r\n[HKEY_LOCAL_MACHINE\\SOFTWARE\\RegisteredApplications]\r\n\"{PV_APP}\"=\"SOFTWARE\\\\WinRust\\\\PhotoView\\\\Capabilities\"\r\n");
    for e in PV_EXTS {
        reg += &format!("\r\n[HKEY_LOCAL_MACHINE\\SOFTWARE\\Classes\\.{e}\\OpenWithProgids]\r\n\"{PV_PROG}\"=hex(0):\r\n");
    }
    // the .reg lives in Program Files (admin-only), not %TEMP%
    let f = pv_dir().join("register.reg");
    fs::write(&f, reg).map_err(|e| format!("{}: {e}", f.display()))?;
    let r = run("reg", &["import", &f.display().to_string()]);
    let _ = fs::remove_file(&f);
    r
}

pub(crate) fn pv_uninstall() -> Result<(), String> {
    for e in PV_EXTS {
        let _ = run("reg", &["delete", &format!(r"HKLM\SOFTWARE\Classes\.{e}\OpenWithProgids"), "/v", PV_PROG, "/f"]);
    }
    let _ = run("reg", &["delete", r"HKLM\SOFTWARE\RegisteredApplications", "/v", PV_APP, "/f"]);
    let _ = run("reg", &["delete", &format!(r"HKLM\SOFTWARE\Classes\{PV_PROG}"), "/f"]);
    let _ = run("reg", &["delete", r"HKLM\SOFTWARE\WinRust\PhotoView", "/f"]);
    tool_remove("photoview.exe", &pv_dir(), Some("Photo viewer"));
    Ok(())
}

pub(crate) const RP_EXTS: [&str; 16] = ["txt", "md", "log", "json", "toml", "ini", "cfg", "csv", "xml", "yaml", "yml", "rs", "py", "js", "ts", "ps1"];
pub(crate) const RP_PROG: &str = "WinRustPad";
pub(crate) const RP_APP: &str = "RustPad";

/// Installs RustPad to Program Files, adds a Start menu shortcut, sets it as the default Notepad & text/code handler.
pub(crate) fn rp_install() -> Result<(), String> {
    tool_install("rustpad.exe", &rp_dir(), Some("RustPad"))?;
    let exe = rp_dir().join("rustpad.exe").display().to_string().replace('\\', r"\\");
    let mut reg = format!(
        "Windows Registry Editor Version 5.00\r\n\r\n[HKEY_LOCAL_MACHINE\\SOFTWARE\\Classes\\{RP_PROG}]\r\n@=\"Text Document\"\r\n\r\n[HKEY_LOCAL_MACHINE\\SOFTWARE\\Classes\\{RP_PROG}\\DefaultIcon]\r\n@=\"\\\"{exe}\\\",0\"\r\n\r\n[HKEY_LOCAL_MACHINE\\SOFTWARE\\Classes\\{RP_PROG}\\shell\\open\\command]\r\n@=\"\\\"{exe}\\\" \\\"%1\\\"\"\r\n\r\n\
         [HKEY_LOCAL_MACHINE\\SOFTWARE\\WinRust\\RustPad\\Capabilities]\r\n\"ApplicationName\"=\"{RP_APP}\"\r\n\"ApplicationDescription\"=\"Ultra-lightweight Rust Notepad replacement\"\r\n\r\n[HKEY_LOCAL_MACHINE\\SOFTWARE\\WinRust\\RustPad\\Capabilities\\FileAssociations]\r\n"
    );
    for e in RP_EXTS {
        reg += &format!("\".{e}\"=\"{RP_PROG}\"\r\n");
    }
    reg += &format!("\r\n[HKEY_LOCAL_MACHINE\\SOFTWARE\\RegisteredApplications]\r\n\"{RP_APP}\"=\"SOFTWARE\\\\WinRust\\\\RustPad\\\\Capabilities\"\r\n");
    for e in RP_EXTS {
        reg += &format!("\r\n[HKEY_LOCAL_MACHINE\\SOFTWARE\\Classes\\.{e}\\OpenWithProgids]\r\n\"{RP_PROG}\"=hex(0):\r\n");
        reg += &format!("\r\n[HKEY_CURRENT_USER\\Software\\Classes\\.{e}]\r\n@=\"{RP_PROG}\"\r\n");
    }
    // Redirect notepad.exe via IFEO (reversible on uninstall) so double-clicking .txt or running notepad opens RustPad
    reg += &format!("\r\n[HKEY_LOCAL_MACHINE\\SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion\\Image File Execution Options\\notepad.exe]\r\n\"Debugger\"=\"\\\"{exe}\\\"\"\r\n");
    let f = rp_dir().join("register.reg");
    fs::write(&f, reg).map_err(|e| format!("{}: {e}", f.display()))?;
    let r = run("reg", &["import", &f.display().to_string()]);
    let _ = fs::remove_file(&f);
    r
}

pub(crate) fn rp_uninstall() -> Result<(), String> {
    let _ = run("reg", &["delete", r"HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Image File Execution Options\notepad.exe", "/v", "Debugger", "/f"]);
    for e in RP_EXTS {
        let _ = run("reg", &["delete", &format!(r"HKLM\SOFTWARE\Classes\.{e}\OpenWithProgids"), "/v", RP_PROG, "/f"]);
        let _ = run("reg", &["delete", &format!(r"HKCU\Software\Classes\.{e}"), "/ve", "/f"]);
    }
    let _ = run("reg", &["delete", r"HKLM\SOFTWARE\RegisteredApplications", "/v", RP_APP, "/f"]);
    let _ = run("reg", &["delete", &format!(r"HKLM\SOFTWARE\Classes\{RP_PROG}"), "/f"]);
    let _ = run("reg", &["delete", r"HKLM\SOFTWARE\WinRust\RustPad", "/f"]);
    tool_remove("rustpad.exe", &rp_dir(), Some("RustPad"));
    Ok(())
}

/// Installing = applying: debloat.exe --apply writes an undo file first, uninstalling plays it back.
pub(crate) fn db_install() -> Result<(), String> {
    tool_install("debloat.exe", &db_dir(), None)?;
    out(&db_dir().join("debloat.exe").display().to_string(), &["--apply"]).map(|_| ())
}

pub(crate) fn db_uninstall() -> Result<(), String> {
    let exe = db_dir().join("debloat.exe");
    if exe.is_file() {
        out(&exe.display().to_string(), &["--undo"])?; // on failure the exe and the undo file stay, so it can be repeated
    }
    tool_remove("debloat.exe", &db_dir(), None);
    Ok(())
}

/// Installing = removing: purge.exe --apply deletes the bundled apps and telemetry tasks FOR GOOD. Uninstalling only deletes
/// purge.exe itself; there is nothing to put back. OneDrive and Edge are not part of it (`purge.exe --apply --onedrive --edge`).
pub(crate) fn pu_install() -> Result<(), String> {
    tool_install("purge.exe", &pu_dir(), None)?;
    out(&pu_dir().join("purge.exe").display().to_string(), &["--apply"]).map(|_| ())
}

pub(crate) fn pu_uninstall() -> Result<(), String> {
    tool_remove("purge.exe", &pu_dir(), None);
    Ok(())
}
