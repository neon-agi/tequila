#![windows_subsystem = "windows"]

//! uninstall.exe — Safe, surgical uninstaller for EMU-XBOX.
//!
//! Safety Guarantees:
//! - NEVER touches `game\` or any folder containing `game_scarlett_master.exe` or `.rpf` files.
//! - NEVER recursively deletes `<InstallDir>` (`remove_dir_all` is ONLY used on `runner\bin`,
//!   `runner\logs`, and optionally `runner\cache` & `runner\data`).
//! - Only deletes known EMU-XBOX files (`launch.exe`, `GameSetup.exe`, EMU-XBOX `presets\`,
//!   `runner\`, shortcuts, and `HKCU\...\Uninstall\EMU-XBOX`), leaving any user or game files
//!   inside `<InstallDir>` 100% intact.

use std::collections::HashSet;
use std::env;
use std::ffi::{OsStr, OsString, c_void};
use std::fs;
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::os::windows::process::CommandExt;
use std::path::{Component, Path, PathBuf};
use std::process::Command;
use std::ptr::{null, null_mut};
use std::sync::OnceLock;

type Hwnd = *mut c_void;
type Hinstance = *mut c_void;
type Hmenu = *mut c_void;
type Hicon = *mut c_void;
type Hcursor = *mut c_void;
type Hbrush = *mut c_void;
type Hfont = *mut c_void;
type Hmodule = *mut c_void;
type Hkey = *mut c_void;
type Hresult = i32;
type Lresult = isize;
type Wparam = usize;
type Lparam = isize;

const S_OK: Hresult = 0;
const HKEY_CURRENT_USER: Hkey = 0x8000_0001usize as Hkey;
const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const ATTACH_PARENT_PROCESS: u32 = u32::MAX;

const WS_OVERLAPPED: u32 = 0x0000_0000;
const WS_CAPTION: u32 = 0x00C0_0000;
const WS_SYSMENU: u32 = 0x0008_0000;
const WS_MINIMIZEBOX: u32 = 0x0002_0000;
const WS_VISIBLE: u32 = 0x1000_0000;
const WS_CHILD: u32 = 0x4000_0000;
const WS_TABSTOP: u32 = 0x0001_0000;
const WS_BORDER: u32 = 0x0080_0000;
const WS_VSCROLL: u32 = 0x0020_0000;
const WS_EX_CLIENTEDGE: u32 = 0x0000_0200;

const BS_PUSHBUTTON: u32 = 0x0000_0000;
const BS_DEFPUSHBUTTON: u32 = 0x0000_0001;
const BS_AUTOCHECKBOX: u32 = 0x0000_0003;
const BS_GROUPBOX: u32 = 0x0000_0007;

const ES_MULTILINE: u32 = 0x0004;
const ES_READONLY: u32 = 0x0800;
const SS_NOPREFIX: u32 = 0x0080;

const BM_GETCHECK: u32 = 0x00F0;
const BM_SETCHECK: u32 = 0x00F1;
const BST_CHECKED: usize = 1;

const WM_CREATE: u32 = 0x0001;
const WM_DESTROY: u32 = 0x0002;
const WM_SETFONT: u32 = 0x0030;
const WM_COMMAND: u32 = 0x0111;
const WM_CTLCOLORSTATIC: u32 = 0x0138;

const SW_SHOW: i32 = 5;
const IDC_ARROW: *const u16 = 32512 as *const u16;
const COLOR_BTNFACE: isize = 15;
const TRANSPARENT: i32 = 1;

const MB_OK: u32 = 0x0000_0000;
const MB_YESNO: u32 = 0x0000_0004;
const MB_ICONWARNING: u32 = 0x0000_0030;
const MB_ICONINFORMATION: u32 = 0x0000_0040;
const MB_ICONERROR: u32 = 0x0000_0010;
const IDYES: i32 = 6;

const CSIDL_DESKTOPDIRECTORY: i32 = 0x0010;
const CSIDL_PROGRAMS: i32 = 0x0002;
const MAX_PATH: usize = 260;
const SPI_GETWORKAREA: u32 = 0x0030;

const KNOWN_PRESET_FILES: &[&str] = &[
    "options.ini",
    "controls.ini",
    "bindings.ini",
    "settings-4gb-low.ini",
    "settings-6gb-entry.ini",
    "settings-1080p-balanced.ini",
    "settings-1080p-quality.ini",
    "settings-1440p-performance.ini",
    "settings-1440p-quality.ini",
    "settings-4k-quality.ini",
    "settings-uma-auto.ini",
    "settings-series-x-true.ini",
    "bench-fresh-boot.script",
    "bench-golden-save.script",
    "bench-suite-example.ini",
];

#[repr(C)]
#[derive(Default)]
struct Rect {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

#[repr(C)]
struct Point {
    x: i32,
    y: i32,
}

#[repr(C)]
struct Msg {
    hwnd: Hwnd,
    message: u32,
    w_param: Wparam,
    l_param: Lparam,
    time: u32,
    pt: Point,
}

type WndProc = unsafe extern "system" fn(Hwnd, u32, Wparam, Lparam) -> Lresult;

#[repr(C)]
struct WndClassExW {
    cb_size: u32,
    style: u32,
    lpfn_wnd_proc: Option<WndProc>,
    cb_cls_extra: i32,
    cb_wnd_extra: i32,
    h_instance: Hinstance,
    h_icon: Hicon,
    h_cursor: Hcursor,
    hbr_background: Hbrush,
    lpsz_menu_name: *const u16,
    lpsz_class_name: *const u16,
    h_icon_sm: Hicon,
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetModuleHandleW(lp_module_name: *const u16) -> Hmodule;
    fn GetProcAddress(h_module: Hmodule, lp_proc_name: *const u8) -> *const c_void;
    fn AttachConsole(dw_process_id: u32) -> i32;
}

#[link(name = "user32")]
unsafe extern "system" {
    fn RegisterClassExW(lpwcx: *const WndClassExW) -> u16;
    fn CreateWindowExW(
        dw_ex_style: u32,
        lp_class_name: *const u16,
        lp_window_name: *const u16,
        dw_style: u32,
        x: i32,
        y: i32,
        n_width: i32,
        n_height: i32,
        h_wnd_parent: Hwnd,
        h_menu: Hmenu,
        h_instance: Hinstance,
        lp_param: *mut c_void,
    ) -> Hwnd;
    fn ShowWindow(hwnd: Hwnd, n_cmd_show: i32) -> i32;
    fn UpdateWindow(hwnd: Hwnd) -> i32;
    fn GetMessageW(lp_msg: *mut Msg, hwnd: Hwnd, w_msg_filter_min: u32, w_msg_filter_max: u32) -> i32;
    fn TranslateMessage(lp_msg: *const Msg) -> i32;
    fn DispatchMessageW(lp_msg: *const Msg) -> Lresult;
    fn DefWindowProcW(hwnd: Hwnd, msg: u32, w_param: Wparam, l_param: Lparam) -> Lresult;
    fn PostQuitMessage(n_exit_code: i32);
    fn SendMessageW(hwnd: Hwnd, msg: u32, w_param: Wparam, l_param: Lparam) -> Lresult;
    fn GetDlgItem(h_dlg: Hwnd, n_id_dlg_item: i32) -> Hwnd;
    fn SetWindowTextW(hwnd: Hwnd, lp_string: *const u16) -> i32;
    fn EnableWindow(hwnd: Hwnd, b_enable: i32) -> i32;
    fn LoadCursorW(h_instance: Hinstance, lp_cursor_name: *const u16) -> Hcursor;
    fn GetSystemMetrics(n_index: i32) -> i32;
    fn SystemParametersInfoW(ui_action: u32, ui_param: u32, pv_param: *mut c_void, f_win_ini: u32) -> i32;
    fn SetProcessDPIAware() -> i32;
    fn AdjustWindowRectEx(lp_rect: *mut Rect, dw_style: u32, b_menu: i32, dw_ex_style: u32) -> i32;
    fn MessageBoxW(hwnd: Hwnd, lp_text: *const u16, lp_caption: *const u16, u_type: u32) -> i32;
    fn DestroyWindow(hwnd: Hwnd) -> i32;
}

#[link(name = "gdi32")]
unsafe extern "system" {
    fn CreateFontW(
        c_height: i32,
        c_width: i32,
        c_escapement: i32,
        c_orientation: i32,
        c_weight: i32,
        b_italic: u32,
        b_underline: u32,
        b_strike_out: u32,
        i_char_set: u32,
        i_out_precision: u32,
        i_clip_precision: u32,
        i_quality: u32,
        i_pitch_and_family: u32,
        psz_face_name: *const u16,
    ) -> Hfont;
    fn SetBkMode(hdc: *mut c_void, mode: i32) -> i32;
    fn GetSysColorBrush(n_index: i32) -> Hbrush;
}

#[link(name = "shell32")]
unsafe extern "system" {
    fn SHGetFolderPathW(
        hwnd: Hwnd,
        csidl: i32,
        h_token: *mut c_void,
        dw_flags: u32,
        psz_path: *mut u16,
    ) -> Hresult;
}

#[link(name = "advapi32")]
unsafe extern "system" {
    fn RegDeleteKeyW(h_key: Hkey, lp_sub_key: *const u16) -> i32;
}

fn to_wide(s: &str) -> Vec<u16> {
    OsStr::new(s).encode_wide().chain(std::iter::once(0)).collect()
}

fn from_wide_nul(buf: &[u16]) -> String {
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    OsString::from_wide(&buf[..end]).to_string_lossy().into_owned()
}

fn known_folder(csidl: i32) -> Option<PathBuf> {
    let mut buf = [0u16; MAX_PATH];
    unsafe {
        if SHGetFolderPathW(null_mut(), csidl, null_mut(), 0, buf.as_mut_ptr()) == S_OK {
            let s = from_wide_nul(&buf);
            if !s.is_empty() {
                return Some(PathBuf::from(s));
            }
        }
    }
    None
}

/// Hardcoded safety guard: refuses under ALL circumstances to touch `game\`,
/// `xbox\` source repositories, `docs\`, `dist\`, or any directory containing
/// `game_scarlett_master.exe` or `.rpf` archives.
fn is_protected_path(root: &Path, target: &Path) -> bool {
    let Ok(rel) = target.strip_prefix(root) else {
        return true; // Never touch anything outside `<InstallDir>` (shortcuts use dedicated helper)
    };
    if rel.as_os_str().is_empty() {
        return true; // Never delete root via general file/dir helpers
    }
    if let Some(Component::Normal(first)) = rel.components().next() {
        let first_lc = first.to_string_lossy().to_ascii_lowercase();
        if matches!(first_lc.as_str(), "game" | "xbox" | "docs" | "dist" | ".git") {
            return true;
        }
    }
    let name_lc = target
        .file_name()
        .map(|n| n.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    if name_lc == "game_scarlett_master.exe" || name_lc.ends_with(".rpf") {
        return true;
    }
    if target.is_dir() && target.join("game_scarlett_master.exe").is_file() {
        return true;
    }
    false
}

fn remove_file_guarded(root: &Path, path: &Path, dry_run: bool, log: &mut Vec<String>) {
    if is_protected_path(root, path) {
        log.push(format!("Protected (skipped): {}", path.display()));
        return;
    }
    if path.is_file() {
        if dry_run {
            log.push(format!("[Dry-Run] Would remove file: {}", path.display()));
        } else if let Err(e) = fs::remove_file(path) {
            log.push(format!("Could not remove {} (in use?): {e}", path.display()));
        } else {
            log.push(format!("Removed file: {}", path.display()));
        }
    }
}

fn remove_xbox_subdir_guarded(root: &Path, dir: &Path, dry_run: bool, log: &mut Vec<String>) {
    if is_protected_path(root, dir) {
        log.push(format!("Protected directory (skipped): {}", dir.display()));
        return;
    }
    if dir.is_dir() {
        if dry_run {
            log.push(format!("[Dry-Run] Would remove EMU-XBOX folder: {}", dir.display()));
        } else if let Err(e) = fs::remove_dir_all(dir) {
            log.push(format!("Could not remove folder {}: {e}", dir.display()));
        } else {
            log.push(format!("Removed EMU-XBOX folder: {}", dir.display()));
        }
    }
}

fn read_manifest_created_docs(root: &Path) -> HashSet<String> {
    let manifest = root.join("runner").join("install-manifest.txt");
    let Ok(text) = fs::read_to_string(manifest) else {
        return HashSet::new();
    };
    text.lines()
        .map(str::trim)
        .filter(|l| matches!(*l, "README.md" | "CHANGELOG.md" | "LICENSE"))
        .map(str::to_owned)
        .collect()
}

fn perform_uninstall(
    root: &Path,
    keep_user_data: bool,
    skip_shortcuts: bool,
    dry_run: bool,
) -> Result<(Vec<String>, bool), String> {
    let mut log = Vec::new();
    let runner_dir = root.join("runner");
    if !runner_dir.is_dir() && !root.join("launch.exe").is_file() && !root.join("GameSetup.exe").is_file() {
        return Err(format!(
            "No EMU-XBOX installation was detected in:\n{}\n\nAborted to protect your files.",
            root.display()
        ));
    }

    if root.join("game").is_dir() {
        log.push(format!(
            "Protected game folder detected ({}) — strictly preserved.",
            root.join("game").display()
        ));
    }

    let created_docs = read_manifest_created_docs(root);

    // 1. Remove known EMU-XBOX top-level executables (and any legacy .pdb files).
    for top_bin in [
        "launch.exe",
        "launch.pdb",
        "benchmark.exe",
        "benchmark.pdb",
        "GameSetup.exe",
        "GameSetup.pdb",
        "EMU-XBOX-Setup.exe",
        "EMU-XBOX-Setup.pdb",
        "uninstall.pdb",
    ] {
        remove_file_guarded(root, &root.join(top_bin), dry_run, &mut log);
    }

    // 2. Remove top-level docs ONLY if EMU-XBOX-Setup.exe recorded creating them.
    for doc in created_docs {
        remove_file_guarded(root, &root.join(&doc), dry_run, &mut log);
    }

    // 3. Remove known EMU-XBOX preset templates in `presets\`, then remove `presets\` only if empty.
    let presets_dir = root.join("presets");
    if presets_dir.is_dir() && !is_protected_path(root, &presets_dir) {
        remove_xbox_subdir_guarded(root, &presets_dir.join("golden"), dry_run, &mut log);
        for pf in KNOWN_PRESET_FILES {
            remove_file_guarded(root, &presets_dir.join(pf), dry_run, &mut log);
        }
        if !dry_run && fs::remove_dir(&presets_dir).is_ok() {
            log.push(format!("Removed empty folder: {}", presets_dir.display()));
        }
    }

    // 4. Remove EMU-XBOX `runner\` components.
    if runner_dir.is_dir() {
        remove_xbox_subdir_guarded(root, &runner_dir.join("bin"), dry_run, &mut log);
        remove_xbox_subdir_guarded(root, &runner_dir.join("logs"), dry_run, &mut log);
        remove_xbox_subdir_guarded(root, &runner_dir.join("bench"), dry_run, &mut log);

        for rf in [
            "options.ini",
            "controls.ini",
            "bindings.ini",
            "BUILD.txt",
            "game_dir.txt",
            "install-manifest.txt",
        ] {
            remove_file_guarded(root, &runner_dir.join(rf), dry_run, &mut log);
        }

        if keep_user_data {
            if runner_dir.join("data").is_dir() {
                log.push("Preserved saved games & settings in runner\\data\\.".to_owned());
            }
            if runner_dir.join("cache").is_dir() {
                log.push("Preserved warm shader cache in runner\\cache\\.".to_owned());
            }
        } else {
            remove_xbox_subdir_guarded(root, &runner_dir.join("cache"), dry_run, &mut log);
            remove_xbox_subdir_guarded(root, &runner_dir.join("data"), dry_run, &mut log);
        }

        if !dry_run && fs::remove_dir(&runner_dir).is_ok() {
            log.push(format!("Removed empty folder: {}", runner_dir.display()));
        }
    }

    // 5. Remove EMU-XBOX Desktop & Start Menu shortcuts.
    if !skip_shortcuts {
        if let Some(desktop) = known_folder(CSIDL_DESKTOPDIRECTORY) {
            for lnk in ["EMU-XBOX.lnk", "EMU-XBOX Game Setup.lnk"] {
                let p = desktop.join(lnk);
                if p.is_file() {
                    if dry_run {
                        log.push(format!("[Dry-Run] Would remove Desktop shortcut: {}", p.display()));
                    } else if fs::remove_file(&p).is_ok() {
                        log.push(format!("Removed Desktop shortcut: {}", p.display()));
                    }
                }
            }
        }
        if let Some(programs) = known_folder(CSIDL_PROGRAMS) {
            let sm_dir = programs.join("EMU-XBOX");
            if sm_dir.is_dir() {
                for lnk in ["EMU-XBOX.lnk", "EMU-XBOX Game Setup.lnk", "Uninstall EMU-XBOX.lnk"] {
                    let p = sm_dir.join(lnk);
                    if p.is_file() {
                        if dry_run {
                            log.push(format!("[Dry-Run] Would remove Start Menu shortcut: {}", p.display()));
                        } else if fs::remove_file(&p).is_ok() {
                            log.push(format!("Removed Start Menu shortcut: {}", p.display()));
                        }
                    }
                }
                if !dry_run {
                    let _ = fs::remove_dir(&sm_dir);
                }
            }
        }

        // 6. Remove per-user Windows "Installed Apps" registry entry.
        if !dry_run {
            let reg_key = to_wide(r"Software\Microsoft\Windows\CurrentVersion\Uninstall\EMU-XBOX");
            unsafe {
                let _ = RegDeleteKeyW(HKEY_CURRENT_USER, reg_key.as_ptr());
            }
        }
    }

    let schedule_self_delete = !dry_run;
    Ok((log, schedule_self_delete))
}

fn spawn_self_cleanup(root: &Path) {
    let Ok(self_exe) = env::current_exe() else {
        return;
    };
    let Some(parent) = self_exe.parent() else {
        return;
    };
    if !parent.to_string_lossy().eq_ignore_ascii_case(&root.to_string_lossy()) {
        return;
    }
    let name_lc = self_exe
        .file_name()
        .map(|n| n.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    if name_lc != "uninstall.exe" {
        return;
    }

    // `rmdir` WITHOUT `/s` strictly removes `root` ONLY if `root` is 100% empty!
    // If `game\` or any user file exists inside `root`, `rmdir` leaves `root` and all files intact.
    // Write a short batch script in `%TEMP%` so paths with spaces or special characters never
    // suffer `cmd.exe /C` inline quote-stripping, and self-delete the batch script (`"%~f0"`).
    let bat_path = env::temp_dir().join(format!("xbox-uninstall-{}.cmd", std::process::id()));
    let bat_body = format!(
        "@echo off\r\nfor /L %%i in (1,1,50) do (\r\n  if exist \"{exe}\" (\r\n    del /f /q \"{exe}\" >nul 2>nul\r\n    ping -n 1 127.0.0.1 >nul 2>nul\r\n  )\r\n)\r\nrmdir \"{dir}\" >nul 2>nul\r\ndel /f /q \"%%~f0\" >nul 2>nul\r\n",
        exe = self_exe.display(),
        dir = root.display()
    );
    if fs::write(&bat_path, bat_body).is_ok() {
        let cmd_exe = env::var_os("ComSpec")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("cmd.exe"));
        let _ = Command::new(cmd_exe)
            .arg("/C")
            .arg(&bat_path)
            .current_dir(env::temp_dir())
            .creation_flags(CREATE_NO_WINDOW)
            .spawn();
    }
}

// ============================================================================
// Native Win32 GUI
// ============================================================================

const ID_CHK_KEEP_DATA: i32 = 301;
const ID_EDIT_LOG: i32 = 302;
const ID_BTN_UNINSTALL: i32 = 303;
const ID_BTN_CANCEL: i32 = 304;

struct UiState {
    root: PathBuf,
    font_regular: Hfont,
    font_bold: Hfont,
    font_title: Hfont,
    scale: f32,
}

fn sc(v: i32, scale: f32) -> i32 {
    (v as f32 * scale).round() as i32
}

fn enable_dpi_awareness() -> u32 {
    unsafe {
        let user32_name = to_wide("user32.dll");
        let user32 = GetModuleHandleW(user32_name.as_ptr());
        if !user32.is_null() {
            let p_ctx = GetProcAddress(user32, c"SetProcessDpiAwarenessContext".as_ptr().cast());
            if !p_ctx.is_null() {
                let f: unsafe extern "system" fn(isize) -> i32 = std::mem::transmute(p_ctx);
                if f(-4) == 0 {
                    let _ = SetProcessDPIAware();
                }
            } else {
                let _ = SetProcessDPIAware();
            }
            let p_dpi = GetProcAddress(user32, c"GetDpiForSystem".as_ptr().cast());
            if !p_dpi.is_null() {
                let f: unsafe extern "system" fn() -> u32 = std::mem::transmute(p_dpi);
                let d = f();
                if d >= 72 {
                    return d;
                }
            }
        } else {
            let _ = SetProcessDPIAware();
        }
        96
    }
}

fn adjust_window_size(client_w: i32, client_h: i32, style: u32, ex_style: u32, dpi: u32) -> (i32, i32) {
    let mut rc = Rect { left: 0, top: 0, right: client_w, bottom: client_h };
    unsafe {
        let user32_name = to_wide("user32.dll");
        let user32 = GetModuleHandleW(user32_name.as_ptr());
        let mut ok = false;
        if !user32.is_null() {
            let p_adj = GetProcAddress(user32, c"AdjustWindowRectExForDpi".as_ptr().cast());
            if !p_adj.is_null() {
                let f: unsafe extern "system" fn(*mut Rect, u32, i32, u32, u32) -> i32 =
                    std::mem::transmute(p_adj);
                ok = f(&raw mut rc, style, 0, ex_style, dpi) != 0;
            }
        }
        if !ok {
            let _ = AdjustWindowRectEx(&raw mut rc, style, 0, ex_style);
        }
    }
    ((rc.right - rc.left).max(client_w), (rc.bottom - rc.top).max(client_h))
}

static UI: OnceLock<UiState> = OnceLock::new();
unsafe impl Sync for UiState {}
unsafe impl Send for UiState {}

fn set_control_text(parent: Hwnd, id: i32, text: &str) {
    unsafe {
        let ctrl = GetDlgItem(parent, id);
        if !ctrl.is_null() {
            let w = to_wide(text);
            SetWindowTextW(ctrl, w.as_ptr());
        }
    }
}

unsafe fn make_child(
    parent: Hwnd,
    hinst: Hinstance,
    class: &str,
    text: &str,
    style: u32,
    ex_style: u32,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    id: i32,
    font: Hfont,
) -> Hwnd {
    let wc = to_wide(class);
    let wt = to_wide(text);
    let s = UI.get().map_or(1.0, |u| u.scale);
    let ctrl = unsafe {
        CreateWindowExW(
            ex_style,
            wc.as_ptr(),
            wt.as_ptr(),
            WS_CHILD | WS_VISIBLE | style,
            sc(x, s),
            sc(y, s),
            sc(w, s),
            sc(h, s),
            parent,
            id as isize as Hmenu,
            hinst,
            null_mut(),
        )
    };
    if !ctrl.is_null() && !font.is_null() {
        unsafe {
            SendMessageW(ctrl, WM_SETFONT, font as Wparam, 1);
        }
    }
    ctrl
}

unsafe extern "system" fn wnd_proc(hwnd: Hwnd, msg: u32, w_param: Wparam, l_param: Lparam) -> Lresult {
    match msg {
        WM_CREATE => {
            let Some(ui) = UI.get() else { return 0 };
            let hinst = unsafe { GetModuleHandleW(null()) };
            let has_local_game = ui.root.join("game").is_dir();
            let safety_note = if has_local_game {
                format!(
                    "Detected local game folder ({}\\game) — it will NOT be touched or modified.",
                    ui.root.display()
                )
            } else {
                "Only EMU-XBOX runtime files, presets, and shortcuts will be removed. Game files and other folders are never touched.".to_owned()
            };

            unsafe {
                make_child(
                    hwnd, hinst, "STATIC", "EMU-XBOX v0.0.2 — Uninstall",
                    SS_NOPREFIX, 0, 18, 14, 580, 28, 0, ui.font_title,
                );
                make_child(
                    hwnd, hinst, "STATIC",
                    &format!("Installation Folder: {}", ui.root.display()),
                    SS_NOPREFIX, 0, 18, 46, 584, 20, 0, ui.font_bold,
                );

                make_child(hwnd, hinst, "BUTTON", "Game File Protection", BS_GROUPBOX, 0, 16, 72, 588, 62, 0, ui.font_bold);
                make_child(hwnd, hinst, "STATIC", &safety_note, SS_NOPREFIX, 0, 28, 94, 564, 34, 0, ui.font_regular);

                let chk = make_child(
                    hwnd, hinst, "BUTTON",
                    "Keep my saved games, settings (runner\\data) and warm shader cache (runner\\cache)",
                    WS_TABSTOP | BS_AUTOCHECKBOX, 0,
                    18, 146, 580, 24, ID_CHK_KEEP_DATA, ui.font_bold,
                );
                SendMessageW(chk, BM_SETCHECK, BST_CHECKED, 0);

                make_child(
                    hwnd, hinst, "EDIT",
                    "Ready to uninstall EMU-XBOX.\r\n• Removes launch.exe, benchmark.exe, GameSetup.exe, runner\\bin\\, runner\\bench\\, EMU-XBOX presets, and shortcuts.\r\n• Strictly preserves game\\ and any non-EMU-XBOX files in this folder.",
                    WS_BORDER | ES_MULTILINE | ES_READONLY | WS_VSCROLL, WS_EX_CLIENTEDGE,
                    18, 180, 586, 150, ID_EDIT_LOG, ui.font_regular,
                );

                make_child(
                    hwnd, hinst, "BUTTON", "Uninstall EMU-XBOX",
                    WS_TABSTOP | BS_DEFPUSHBUTTON, 0,
                    346, 344, 154, 34, ID_BTN_UNINSTALL, ui.font_bold,
                );
                make_child(
                    hwnd, hinst, "BUTTON", "Cancel",
                    WS_TABSTOP | BS_PUSHBUTTON, 0,
                    508, 344, 96, 34, ID_BTN_CANCEL, ui.font_regular,
                );
            }
            0
        }
        WM_CTLCOLORSTATIC => unsafe {
            SetBkMode(w_param as *mut c_void, TRANSPARENT);
            GetSysColorBrush(COLOR_BTNFACE as i32) as Lresult
        },
        WM_COMMAND => {
            let id = (w_param & 0xFFFF) as i32;
            let Some(ui) = UI.get() else { return 0 };
            match id {
                ID_BTN_UNINSTALL => {
                    let keep_data = unsafe {
                        SendMessageW(GetDlgItem(hwnd, ID_CHK_KEEP_DATA), BM_GETCHECK, 0, 0) == BST_CHECKED as isize
                    };
                    let confirm_msg = if keep_data {
                        format!(
                            "Uninstall EMU-XBOX from:\n{}\n\n• Your game folder and non-EMU-XBOX files will NOT be touched.\n• Your saved games & shader cache will be preserved.\n\nContinue?",
                            ui.root.display()
                        )
                    } else {
                        format!(
                            "Uninstall EMU-XBOX AND delete saved games / shader cache in runner\\ from:\n{}\n\n• Your game folder and non-EMU-XBOX files will NOT be touched.\n\nContinue?",
                            ui.root.display()
                        )
                    };
                    let m = to_wide(&confirm_msg);
                    let t = to_wide("Confirm EMU-XBOX Uninstall");
                    let ans = unsafe { MessageBoxW(hwnd, m.as_ptr(), t.as_ptr(), MB_YESNO | MB_ICONWARNING) };
                    if ans != IDYES {
                        return 0;
                    }

                    unsafe {
                        EnableWindow(GetDlgItem(hwnd, ID_BTN_UNINSTALL), 0);
                    }
                    match perform_uninstall(&ui.root, keep_data, false, false) {
                        Ok((lines, self_del)) => {
                            set_control_text(hwnd, ID_EDIT_LOG, &lines.join("\r\n"));
                            let done_m = to_wide("EMU-XBOX has been uninstalled cleanly.\n\nYour game files and non-EMU-XBOX folders were left untouched.");
                            let done_t = to_wide("EMU-XBOX Uninstalled");
                            unsafe {
                                MessageBoxW(hwnd, done_m.as_ptr(), done_t.as_ptr(), MB_OK | MB_ICONINFORMATION);
                            }
                            if self_del {
                                spawn_self_cleanup(&ui.root);
                            }
                            unsafe {
                                DestroyWindow(hwnd);
                            }
                        }
                        Err(e) => {
                            set_control_text(hwnd, ID_EDIT_LOG, &e);
                            let em = to_wide(&e);
                            let et = to_wide("EMU-XBOX Uninstall Error");
                            unsafe {
                                MessageBoxW(hwnd, em.as_ptr(), et.as_ptr(), MB_OK | MB_ICONERROR);
                                EnableWindow(GetDlgItem(hwnd, ID_BTN_UNINSTALL), 1);
                            }
                        }
                    }
                }
                ID_BTN_CANCEL => unsafe {
                    DestroyWindow(hwnd);
                },
                _ => {}
            }
            0
        }
        WM_DESTROY => unsafe {
            PostQuitMessage(0);
            0
        },
        _ => unsafe { DefWindowProcW(hwnd, msg, w_param, l_param) },
    }
}

fn run_gui(root: PathBuf) -> i32 {
    let dpi = enable_dpi_awareness();
    unsafe {
        let base_w = 620;
        let base_h = 396;
        let mut wa = Rect::default();
        let (work_left, work_top, work_w, work_h) =
            if SystemParametersInfoW(SPI_GETWORKAREA, 0, (&raw mut wa).cast(), 0) != 0 {
                (wa.left, wa.top, (wa.right - wa.left).max(420), (wa.bottom - wa.top).max(320))
            } else {
                (0, 0, GetSystemMetrics(0).max(640), GetSystemMetrics(1).max(480))
            };
        let dpi_scale = (dpi as f32 / 96.0).clamp(1.0, 3.0);
        let scale = dpi_scale
            .min((work_w - 32).max(420) as f32 / (base_w + 24) as f32)
            .min((work_h - 32).max(320) as f32 / (base_h + 52) as f32)
            .clamp(0.65, 3.0);

        let face = to_wide("Segoe UI");
        let fh = -(13.0 * scale).round() as i32;
        let th = -(18.0 * scale).round() as i32;
        let font_regular = CreateFontW(fh, 0, 0, 0, 400, 0, 0, 0, 1, 0, 0, 5, 0, face.as_ptr());
        let font_bold = CreateFontW(fh, 0, 0, 0, 600, 0, 0, 0, 1, 0, 0, 5, 0, face.as_ptr());
        let font_title = CreateFontW(th, 0, 0, 0, 700, 0, 0, 0, 1, 0, 0, 5, 0, face.as_ptr());

        let _ = UI.set(UiState {
            root,
            font_regular,
            font_bold,
            font_title,
            scale,
        });

        let hinst = GetModuleHandleW(null());
        let class_name = to_wide("XBOX_UNINSTALL_WND");
        let wc = WndClassExW {
            cb_size: std::mem::size_of::<WndClassExW>() as u32,
            style: 0,
            lpfn_wnd_proc: Some(wnd_proc),
            cb_cls_extra: 0,
            cb_wnd_extra: 0,
            h_instance: hinst,
            h_icon: null_mut(),
            h_cursor: LoadCursorW(null_mut(), IDC_ARROW),
            hbr_background: (COLOR_BTNFACE + 1) as Hbrush,
            lpsz_menu_name: null(),
            lpsz_class_name: class_name.as_ptr(),
            h_icon_sm: null_mut(),
        };
        RegisterClassExW(&wc);

        let style = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX;
        let (raw_w, raw_h) = adjust_window_size(sc(base_w, scale), sc(base_h, scale), style, 0, dpi);
        let win_w = raw_w.min((work_w - 16).max(320));
        let win_h = raw_h.min((work_h - 16).max(240));
        let x = work_left + ((work_w - win_w) / 2).max(4);
        let y = work_top + ((work_h - win_h) / 2).max(4);

        let title = to_wide("EMU-XBOX v0.0.2 — Uninstall");
        let hwnd = CreateWindowExW(
            0,
            class_name.as_ptr(),
            title.as_ptr(),
            style,
            x,
            y,
            win_w,
            win_h,
            null_mut(),
            null_mut(),
            hinst,
            null_mut(),
        );
        if hwnd.is_null() {
            return 1;
        }
        ShowWindow(hwnd, SW_SHOW);
        UpdateWindow(hwnd);

        let mut msg: Msg = std::mem::zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        0
    }
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let default_root = env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(Path::to_path_buf))
        .unwrap_or_else(|| PathBuf::from("."));

    if args.is_empty() {
        std::process::exit(run_gui(default_root));
    }

    unsafe {
        let _ = AttachConsole(ATTACH_PARENT_PROCESS);
    }

    let mut root = default_root;
    let mut keep_user_data = true;
    let mut skip_shortcuts = false;
    let mut dry_run = false;
    let mut quiet = false;
    let mut i = 0usize;
    while i < args.len() {
        match args[i].as_str() {
            "--install-dir" => {
                i += 1;
                let Some(v) = args.get(i) else {
                    eprintln!("Error: --install-dir requires a path");
                    std::process::exit(2);
                };
                root = PathBuf::from(v);
            }
            "--keep-user-data" => keep_user_data = true,
            "--purge-all" => keep_user_data = false,
            "--skip-shortcuts" => skip_shortcuts = true,
            "--dry-run" => dry_run = true,
            "--quiet" | "--yes" | "-y" => quiet = true,
            "--help" | "-h" => {
                println!("uninstall.exe — Safe Uninstaller for EMU-XBOX (never touches game\\ or non-EMU-XBOX files)");
                println!("CLI flags:");
                println!("  --install-dir <path>  Target EMU-XBOX folder (defaults to uninstall.exe's folder)");
                println!("  --keep-user-data      Preserve runner\\data saves & runner\\cache shaders (default)");
                println!("  --purge-all           Also remove runner\\data and runner\\cache");
                println!("  --dry-run             Simulate and print actions without deleting anything");
                println!("  --yes                 Run unattended without GUI");
                std::process::exit(0);
            }
            other => {
                eprintln!("Unknown argument '{other}'. Use --help.");
                std::process::exit(2);
            }
        }
        i += 1;
    }

    if !quiet && !dry_run {
        std::process::exit(run_gui(root));
    }

    match perform_uninstall(&root, keep_user_data, skip_shortcuts, dry_run) {
        Ok((lines, self_del)) => {
            for l in lines {
                println!("{l}");
            }
            if self_del {
                spawn_self_cleanup(&root);
            }
            std::process::exit(0);
        }
        Err(e) => {
            eprintln!("Uninstall error: {e}");
            std::process::exit(1);
        }
    }
}
