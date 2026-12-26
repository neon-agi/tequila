#![windows_subsystem = "windows"]
#![cfg_attr(test, allow(dead_code, unused_imports))]

//! GameSetup.exe — Native zero-dependency pre-launch game & runtime options configurator
//! for TEQUILA v3.4.1 (supports NVIDIA, AMD, Intel & Strix Halo Direct-UMA GPUs).

#[path = "../tools/hw_detect.rs"]
mod hw_detect;
#[path = "../tools/safeguards.rs"]
mod safeguards;

use std::collections::HashMap;
use std::env;
use std::ffi::{OsStr, OsString, c_void};
use std::fs;
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};

type Hwnd = *mut c_void;
type Hinstance = *mut c_void;
type Hmenu = *mut c_void;
type Hicon = *mut c_void;
type Hcursor = *mut c_void;
type Hbrush = *mut c_void;
type Hfont = *mut c_void;
type Hresult = i32;
type Lresult = isize;
type Wparam = usize;
type Lparam = isize;

const COINIT_APARTMENTTHREADED: u32 = 0x2;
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

const BM_GETCHECK: u32 = 0x00F0;
const BM_SETCHECK: u32 = 0x00F1;
const BST_CHECKED: usize = 1;
const BST_UNCHECKED: usize = 0;

const ES_AUTOHSCROLL: u32 = 0x0080;
const EN_CHANGE: u32 = 0x0300;
const SS_NOPREFIX: u32 = 0x0080;

const CBS_DROPDOWNLIST: u32 = 0x0003;
const CBS_OWNERDRAWFIXED: u32 = 0x0010;
const CBS_HASSTRINGS: u32 = 0x0200;
const CB_ADDSTRING: u32 = 0x0143;
const CB_GETCURSEL: u32 = 0x0147;
const CB_GETLBTEXT: u32 = 0x0148;
const CB_GETLBTEXTLEN: u32 = 0x0149;
const CB_RESETCONTENT: u32 = 0x014B;
const CB_SETCURSEL: u32 = 0x014E;
const CBN_SELCHANGE: u32 = 1;

const WM_CREATE: u32 = 0x0001;
const WM_DESTROY: u32 = 0x0002;
const WM_DRAWITEM: u32 = 0x002B;
const WM_MEASUREITEM: u32 = 0x002C;
const WM_SETFONT: u32 = 0x0030;
const WM_COMMAND: u32 = 0x0111;
const WM_CTLCOLOREDIT: u32 = 0x0133;
const WM_CTLCOLORBTN: u32 = 0x0135;
const WM_CTLCOLORSTATIC: u32 = 0x0138;

const ODT_COMBOBOX: u32 = 3;
const ODS_SELECTED: u32 = 0x0001;
const ODS_DISABLED: u32 = 0x0004;
const ODS_FOCUS: u32 = 0x0010;
const ODS_COMBOBOXEDIT: u32 = 0x1000;

const DT_LEFT: u32 = 0x0000;
const DT_VCENTER: u32 = 0x0004;
const DT_SINGLELINE: u32 = 0x0020;
const DT_NOPREFIX: u32 = 0x0800;
const DT_END_ELLIPSIS: u32 = 0x8000;

const SW_HIDE: i32 = 0;
const SW_SHOW: i32 = 5;
const IDC_ARROW: *const u16 = 32512 as *const u16;
const COLOR_WINDOW: i32 = 5;
const COLOR_WINDOWTEXT: i32 = 8;
const COLOR_HIGHLIGHT: i32 = 13;
const COLOR_HIGHLIGHTTEXT: i32 = 14;
const COLOR_BTNFACE: i32 = 15;
const COLOR_GRAYTEXT: i32 = 17;
const TRANSPARENT: i32 = 1;
const OPAQUE: i32 = 2;

/// Soft yellow highlight (`RGB(255, 243, 176)` in Win32 `0x00BBGGRR` COLORREF order).
const COLOR_DIRTY_BG: u32 = 0x00B0_F3FF;
const COLOR_DIRTY_TEXT: u32 = 0x001E_1E1E;
const COLOR_DIRTY_DISABLED_TEXT: u32 = 0x0032_6473;

const MB_OK: u32 = 0x0000_0000;
const MB_ICONERROR: u32 = 0x0000_0010;

const BIF_RETURNONLYFSDIRS: u32 = 0x0000_0001;
const BIF_NEWDIALOGSTYLE: u32 = 0x0000_0040;
const MAX_PATH: usize = 260;
const SPI_GETWORKAREA: u32 = 0x0030;

#[repr(C)]
#[derive(Clone, Copy, Default)]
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

#[repr(C)]
struct MeasureItemStruct {
    ctl_type: u32,
    ctl_id: u32,
    item_id: u32,
    item_width: u32,
    item_height: u32,
    item_data: usize,
}

#[repr(C)]
struct DrawItemStruct {
    ctl_type: u32,
    ctl_id: u32,
    item_id: u32,
    item_action: u32,
    item_state: u32,
    hwnd_item: Hwnd,
    hdc: *mut c_void,
    rc_item: Rect,
    item_data: usize,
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

#[repr(C)]
struct BrowseInfoW {
    hwnd_owner: Hwnd,
    pidl_root: *const c_void,
    psz_display_name: *mut u16,
    lpsz_title: *const u16,
    ul_flags: u32,
    lpfn: *const c_void,
    l_param: Lparam,
    i_image: i32,
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetModuleHandleW(lp_module_name: *const u16) -> Hinstance;
    fn GetProcAddress(h_module: Hinstance, lp_proc_name: *const u8) -> *const c_void;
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
    fn GetDlgCtrlID(hwnd: Hwnd) -> i32;
    fn GetWindowTextLengthW(hwnd: Hwnd) -> i32;
    fn GetWindowTextW(hwnd: Hwnd, lp_string: *mut u16, n_max_count: i32) -> i32;
    fn SetWindowTextW(hwnd: Hwnd, lp_string: *const u16) -> i32;
    fn LoadCursorW(h_instance: Hinstance, lp_cursor_name: *const u16) -> Hcursor;
    fn GetSystemMetrics(n_index: i32) -> i32;
    fn SystemParametersInfoW(ui_action: u32, ui_param: u32, pv_param: *mut c_void, f_win_ini: u32) -> i32;
    fn SetProcessDPIAware() -> i32;
    fn AdjustWindowRectEx(lp_rect: *mut Rect, dw_style: u32, b_menu: i32, dw_ex_style: u32) -> i32;
    fn MessageBoxW(hwnd: Hwnd, lp_text: *const u16, lp_caption: *const u16, u_type: u32) -> i32;
    fn DestroyWindow(hwnd: Hwnd) -> i32;
    fn EnableWindow(hwnd: Hwnd, b_enable: i32) -> i32;
    fn InvalidateRect(hwnd: Hwnd, lp_rect: *const Rect, b_erase: i32) -> i32;
    fn FillRect(hdc: *mut c_void, lprc: *const Rect, hbr: Hbrush) -> i32;
    fn DrawTextW(hdc: *mut c_void, lpch_text: *const u16, cch_text: i32, lprc: *mut Rect, format: u32) -> i32;
    fn DrawFocusRect(hdc: *mut c_void, lprc: *const Rect) -> i32;
    fn GetSysColor(n_index: i32) -> u32;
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
    fn CreateSolidBrush(color: u32) -> Hbrush;
    fn DeleteObject(ho: *mut c_void) -> i32;
    fn SetBkMode(hdc: *mut c_void, mode: i32) -> i32;
    fn SetBkColor(hdc: *mut c_void, color: u32) -> u32;
    fn SetTextColor(hdc: *mut c_void, color: u32) -> u32;
    fn GetSysColorBrush(n_index: i32) -> Hbrush;
}

#[link(name = "ole32")]
unsafe extern "system" {
    fn CoInitializeEx(pv_reserved: *mut c_void, dw_co_init: u32) -> Hresult;
    fn CoUninitialize();
    fn CoTaskMemFree(pv: *mut c_void);
}

#[link(name = "shell32")]
unsafe extern "system" {
    fn SHBrowseForFolderW(lpbi: *mut BrowseInfoW) -> *mut c_void;
    fn SHGetPathFromIDListW(pidl: *const c_void, psz_path: *mut u16) -> i32;
    fn ShellExecuteW(
        hwnd: Hwnd,
        verb: *const u16,
        file: *const u16,
        params: *const u16,
        dir: *const u16,
        show: i32,
    ) -> isize;
}

fn to_wide(s: &str) -> Vec<u16> {
    OsStr::new(s).encode_wide().chain(std::iter::once(0)).collect()
}

fn from_wide_nul(buf: &[u16]) -> String {
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    OsString::from_wide(&buf[..end]).to_string_lossy().into_owned()
}

// ============================================================================
// Hardware & CLI Preset Support
// ============================================================================

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PresetId {
    Entry6Gb,
    Balanced8Gb,
    Quality8Gb,
    Performance12Gb,
    Quality16Gb,
    Quality4K,
    UmaAuto,
}

#[allow(dead_code)]
impl PresetId {
    fn label(self) -> &'static str {
        match self {
            PresetId::Entry6Gb => "6 GB VRAM / 12 GB RAM — 1080p FSR Performance, Series S (-1 Mip)",
            PresetId::Balanced8Gb => "8 GB VRAM / 16 GB RAM (Balanced) — 1080p FSR Balanced, Lossless Series X",
            PresetId::Quality8Gb => "8 GB VRAM / 16 GB RAM (Quality) — 1080p FSR Quality, Lossless Series X",
            PresetId::Performance12Gb => "12 GB VRAM / 16 GB RAM — 1440p FSR Performance, Lossless Series X",
            PresetId::Quality16Gb => "16 GB VRAM / 32 GB RAM — 1440p FSR Quality, Lossless Series X",
            PresetId::Quality4K => "16 GB VRAM / 32 GB RAM (4K) — 4K FSR Quality (2560x1440 -> 3840x2160)",
            PresetId::UmaAuto => "UMA Auto Mode (BIOS Auto / 512 MB+) — Full Unified Memory Potential",
        }
    }

    fn filename_for_uma(self, total_uma_mb: u64) -> &'static str {
        match self {
            PresetId::Entry6Gb => "settings-6gb-entry.ini",
            PresetId::Balanced8Gb => "settings-1080p-balanced.ini",
            PresetId::Quality8Gb => "settings-1080p-quality.ini",
            PresetId::Performance12Gb => "settings-1440p-performance.ini",
            PresetId::Quality16Gb => "settings-1440p-quality.ini",
            PresetId::Quality4K => "settings-4k-quality.ini",
            PresetId::UmaAuto => {
                if total_uma_mb > 0 && total_uma_mb < 20_000 {
                    "settings-6gb-entry.ini"
                } else if total_uma_mb > 0 && total_uma_mb < 28_000 {
                    "settings-1080p-quality.ini"
                } else {
                    "settings-uma-auto.ini"
                }
            }
        }
    }

    fn option_overrides(self) -> &'static [(&'static str, &'static str)] {
        match self {
            PresetId::Entry6Gb => &[
                ("console", "series-s"),
                ("uma_mode", "off"),
                ("card_budget", "6144"),
                ("ram_budget", "12288"),
                ("stream_budget", "2400"),
                ("kept_mips_mb", "128"),
                ("alias_share", "on"),
                ("drawn_cap", "2048"),
                ("purge_dxil", "on"),
            ],
            PresetId::Balanced8Gb => &[
                ("console", "series-x"),
                ("uma_mode", "off"),
                ("card_budget", "8192"),
                ("ram_budget", "16384"),
                ("stream_budget", "2600"),
                ("kept_mips_mb", "256"),
                ("alias_share", "off"),
                ("drawn_cap", "4096"),
                ("purge_dxil", "on"),
            ],
            PresetId::Quality8Gb => &[
                ("console", "series-x"),
                ("uma_mode", "off"),
                ("card_budget", "8192"),
                ("ram_budget", "16384"),
                ("stream_budget", "2800"),
                ("kept_mips_mb", "256"),
                ("alias_share", "off"),
                ("drawn_cap", "4096"),
                ("purge_dxil", "on"),
            ],
            PresetId::Performance12Gb => &[
                ("console", "series-x"),
                ("uma_mode", "off"),
                ("card_budget", "12288"),
                ("ram_budget", "16384"),
                ("stream_budget", "4200"),
                ("kept_mips_mb", "512"),
                ("alias_share", "off"),
                ("drawn_cap", "8192"),
                ("purge_dxil", "on"),
            ],
            PresetId::Quality16Gb => &[
                ("console", "series-x"),
                ("uma_mode", "off"),
                ("card_budget", "16384"),
                ("ram_budget", "32768"),
                ("stream_budget", "5400"),
                ("kept_mips_mb", "1024"),
                ("alias_share", "off"),
                ("drawn_cap", "16384"),
                ("purge_dxil", "default"),
            ],
            PresetId::Quality4K => &[
                ("console", "series-x"),
                ("uma_mode", "off"),
                ("card_budget", "16384"),
                ("ram_budget", "32768"),
                ("stream_budget", "5400"),
                ("kept_mips_mb", "1024"),
                ("alias_share", "off"),
                ("drawn_cap", "16384"),
                ("purge_dxil", "default"),
            ],
            PresetId::UmaAuto => &[
                ("console", "default"),
                ("uma_mode", "on"),
                ("card_budget", "default"),
                ("ram_budget", "default"),
                ("stream_budget", "default"),
                ("kept_mips_mb", "default"),
                ("alias_share", "default"),
                ("drawn_cap", "default"),
                ("purge_dxil", "default"),
            ],
        }
    }

    fn parse_cli(s: &str, auto_pick: PresetId) -> Option<PresetId> {
        match s.trim().to_ascii_lowercase().as_str() {
            "auto" | "recommended" => Some(auto_pick),
            "uma" | "uma-auto" | "unified" => Some(PresetId::UmaAuto),
            "6gb" | "6gb-entry" => Some(PresetId::Entry6Gb),
            "8gb" | "1080p-balanced" => Some(PresetId::Balanced8Gb),
            "8gb-quality" | "1080p" | "1080p-quality" => Some(PresetId::Quality8Gb),
            "12gb" | "1440p-perf" | "1440p-performance" => Some(PresetId::Performance12Gb),
            "16gb" | "1440p" | "1440p-quality" | "2k" => Some(PresetId::Quality16Gb),
            "4k" | "4k-quality" => Some(PresetId::Quality4K),
            _ => None,
        }
    }
}

fn preset_from_tier(tier: hw_detect::MemoryTier) -> PresetId {
    match tier {
        hw_detect::MemoryTier::Entry6Gb => PresetId::Entry6Gb,
        hw_detect::MemoryTier::Balanced8Gb => PresetId::Balanced8Gb,
        hw_detect::MemoryTier::Quality8Gb => PresetId::Quality8Gb,
        hw_detect::MemoryTier::Performance12Gb => PresetId::Performance12Gb,
        hw_detect::MemoryTier::Quality16Gb => PresetId::Quality16Gb,
        hw_detect::MemoryTier::UmaAuto16Gb
        | hw_detect::MemoryTier::UmaAuto24Gb
        | hw_detect::MemoryTier::UmaAuto32GbPlus => PresetId::UmaAuto,
    }
}

fn launch_nv_profile_uac(root: &Path) -> Result<(), String> {
    let tequila_exe = root.join("runner").join("bin").join("tequila.exe");
    if !tequila_exe.is_file() {
        return Err(format!("tequila.exe not found at {}", tequila_exe.display()));
    }
    let verb = to_wide("runas");
    let file = to_wide(&tequila_exe.to_string_lossy());
    let params = to_wide("nv-profile --mb 2048 --exe \"game_scarlett_master.exe\"");
    let rc = unsafe { ShellExecuteW(null_mut(), verb.as_ptr(), file.as_ptr(), params.as_ptr(), null(), 0) };
    if rc > 32 {
        Ok(())
    } else {
        Err("UAC elevation was cancelled or failed.".to_owned())
    }
}

// ============================================================================
// Comment-Preserving INI Read / Write Engine
// ============================================================================

fn resolve_root() -> PathBuf {
    let exe_dir = env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(Path::to_path_buf))
        .unwrap_or_else(|| PathBuf::from("."));
    if exe_dir.join("runner").is_dir() {
        return exe_dir;
    }
    if let Some(parent) = exe_dir.parent()
        && parent.join("runner").is_dir()
    {
        return parent.to_path_buf();
    }
    exe_dir
}

fn parse_ini(path: &Path) -> HashMap<String, String> {
    let mut map = HashMap::new();
    let Ok(content) = fs::read_to_string(path) else {
        return map;
    };
    for line in content.lines() {
        let stripped = match line.find([';', '#']) {
            Some(i) => &line[..i],
            None => line,
        }
        .trim();
        if stripped.is_empty() || stripped.starts_with('[') {
            continue;
        }
        if let Some((k, v)) = stripped.split_once('=') {
            map.insert(k.trim().to_ascii_lowercase(), v.trim().to_ascii_lowercase());
        }
    }
    map
}

fn upsert_ini_keys(path: &Path, fallback_template: Option<&Path>, updates: &[(&str, &str)]) -> Result<(), String> {
    let base = if path.is_file() {
        fs::read_to_string(path).map_err(|e| format!("Failed to read {}: {e}", path.display()))?
    } else if let Some(tpl) = fallback_template.filter(|p| p.is_file()) {
        fs::read_to_string(tpl).map_err(|e| format!("Failed to read template {}: {e}", tpl.display()))?
    } else {
        String::new()
    };

    let mut remaining: Vec<(&str, &str)> = updates.to_vec();
    let mut out_lines: Vec<String> = Vec::new();

    for line in base.lines() {
        let trimmed = line.trim_start();
        if !trimmed.starts_with(';')
            && !trimmed.starts_with('#')
            && !trimmed.starts_with('[')
            && let Some((raw_k, _)) = trimmed.split_once('=')
        {
            let key_clean = raw_k.trim();
            if let Some(pos) = remaining
                .iter()
                .position(|(uk, _)| uk.eq_ignore_ascii_case(key_clean))
            {
                let (_, new_val) = remaining.remove(pos);
                out_lines.push(format!("{key_clean} = {new_val}"));
                continue;
            } else if updates
                .iter()
                .any(|(uk, _)| uk.eq_ignore_ascii_case(key_clean))
            {
                continue;
            }
        }
        out_lines.push(line.to_owned());
    }

    for (k, v) in remaining {
        out_lines.push(format!("{k} = {v}"));
    }

    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("Failed to create folder {}: {e}", parent.display()))?;
    }
    let final_text = format!("{}\r\n", out_lines.join("\r\n"));
    fs::write(path, final_text).map_err(|e| format!("Failed to write {}: {e}", path.display()))
}

fn find_preset_file(root: &Path, filename: &str) -> Option<PathBuf> {
    let candidates = [
        root.join("presets").join(filename),
        root.join("tequila").join("presets").join(filename),
        root.join("runner").join(filename),
    ];
    candidates.into_iter().find(|p| p.is_file())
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

fn smart_uma_auto_resolution() -> Option<&'static str> {
    let screen_h = unsafe { GetSystemMetrics(1) };
    if screen_h > 0 && screen_h < 1440 {
        Some("1920x1080")
    } else {
        None
    }
}

fn apply_preset_to_disk(
    root: &Path,
    preset: PresetId,
    hw: &hw_detect::HardwareReport,
) -> Result<(), String> {
    let fname = preset.filename_for_uma(hw.total_uma_mb);
    let src = find_preset_file(root, fname)
        .or_else(|| find_preset_file(root, "settings-1440p-quality.ini"))
        .ok_or_else(|| format!("Preset file '{fname}' not found in presets\\."))?;
    let dst_settings = root.join("runner").join("data").join("7952987A").join("settings.ini");
    if let Some(parent) = dst_settings.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("Failed to create settings folder: {e}"))?;
    }
    if dst_settings.is_file() {
        let _ = fs::copy(&dst_settings, dst_settings.with_file_name("settings.ini.bak"));
    }
    fs::copy(&src, &dst_settings).map_err(|e| format!("Failed to apply {fname}: {e}"))?;

    let (vendor_opts, mut vendor_settings) = hw_detect::vendor_and_cpu_overrides(&hw.gpu, hw.cpu_tuning);
    if preset == PresetId::UmaAuto
        && hw.total_uma_mb >= 28_000
        && let Some(res) = smart_uma_auto_resolution()
    {
        vendor_settings.push(("resolution", res));
    }
    if !vendor_settings.is_empty() {
        upsert_ini_keys(&dst_settings, None, &vendor_settings)?;
    }

    let opts_path = root.join("runner").join("options.ini");
    let opts_tpl = find_preset_file(root, "options.ini");
    let mut merged: Vec<(&str, &str)> = preset.option_overrides().to_vec();
    merged.extend(vendor_opts);
    upsert_ini_keys(&opts_path, opts_tpl.as_deref(), &merged)?;
    Ok(())
}

// ============================================================================
// Dropdown Choice Tables
// ============================================================================

struct ChoiceMap {
    value: &'static str,
    label: &'static str,
}

const CHOICES_RESOLUTION: &[ChoiceMap] = &[
    ChoiceMap { value: "1280x720", label: "1280x720 (HD Ready)" },
    ChoiceMap { value: "1664x936", label: "1664x936 (Series S)" },
    ChoiceMap { value: "1920x1080", label: "1920x1080 (Full HD)" },
    ChoiceMap { value: "2560x1080", label: "2560x1080 (Ultrawide FHD)" },
    ChoiceMap { value: "2560x1440", label: "2560x1440 (2K)" },
    ChoiceMap { value: "3440x1440", label: "3440x1440 (Ultrawide 2K)" },
    ChoiceMap { value: "3840x1600", label: "3840x1600 (Ultrawide 4K)" },
    ChoiceMap { value: "5120x1440", label: "5120x1440 (Super Ultrawide)" },
    ChoiceMap { value: "3840x2160", label: "3840x2160 (4K)" },
];

const CHOICES_UPSCALER: &[ChoiceMap] = &[
    ChoiceMap { value: "dlss", label: "NVIDIA DLSS (RTX GPUs)" },
    ChoiceMap { value: "fsr", label: "AMD FSR Upscaling (All GPUs)" },
    ChoiceMap { value: "xess", label: "Intel XeSS Upscaling (All GPUs — XMX / DP4a)" },
    ChoiceMap { value: "off", label: "Off (Title Built-In Upscaler)" },
];

const CHOICES_UPSCALER_MODE: &[ChoiceMap] = &[
    ChoiceMap { value: "native", label: "Native AA (100%)" },
    ChoiceMap { value: "ultra quality", label: "Ultra Quality (77%)" },
    ChoiceMap { value: "quality", label: "Quality (67%)" },
    ChoiceMap { value: "balanced", label: "Balanced (58%)" },
    ChoiceMap { value: "performance", label: "Performance (50%)" },
    ChoiceMap { value: "ultra performance", label: "Ultra Performance (33%)" },
];

const CHOICES_FSR_VERSION: &[ChoiceMap] = &[
    ChoiceMap { value: "default", label: "Auto (FSR 3.1.6 on RDNA 2/3/3.5; FSR 4 on RX 9000)" },
    ChoiceMap { value: "3.1.6", label: "FSR 3.1.6 (Fastest on RDNA 2 / 3 / 3.5 / APUs)" },
    ChoiceMap { value: "4-int8", label: "FSR 4 INT8 (ML Upscaling on RDNA 2 / 3 / 3.5)" },
    ChoiceMap { value: "4", label: "FSR 4 FP8 (Native RX 9000 / RDNA 4)" },
];

const CHOICES_FRAME_GEN: &[ChoiceMap] = &[
    ChoiceMap { value: "off", label: "Off (Lowest Latency / Native VRR)" },
    ChoiceMap { value: "2x", label: "2x Frame Generation" },
    ChoiceMap { value: "3x", label: "3x Multi-Frame Gen (RTX 50 / XeSS)" },
    ChoiceMap { value: "4x", label: "4x Multi-Frame Gen (RTX 50 / XeSS)" },
];

const CHOICES_FRAME_RATE: &[ChoiceMap] = &[
    ChoiceMap { value: "60", label: "60 FPS" },
    ChoiceMap { value: "40", label: "40 FPS" },
    ChoiceMap { value: "30", label: "30 FPS (Console Lock)" },
    ChoiceMap { value: "default", label: "Default" },
];

const CHOICES_MOTION_BLUR: &[ChoiceMap] = &[
    ChoiceMap { value: "default", label: "Default (Native Series X On)" },
    ChoiceMap { value: "off", label: "Off (Crisp)" },
    ChoiceMap { value: "on", label: "On" },
];

const CHOICES_TEXTURE_FILTERING: &[ChoiceMap] = &[
    ChoiceMap { value: "default", label: "Default (Native Series X)" },
    ChoiceMap { value: "16x", label: "16x Anisotropic (Clean)" },
    ChoiceMap { value: "16x-sharp", label: "16x Anisotropic + Sharp (-0.5 Bias)" },
];

const CHOICES_HUD_POS: &[ChoiceMap] = &[
    ChoiceMap { value: "top-left", label: "Top Left" },
    ChoiceMap { value: "top-center", label: "Top Center" },
    ChoiceMap { value: "top-right", label: "Top Right" },
    ChoiceMap { value: "left-center", label: "Left Centered" },
    ChoiceMap { value: "right-center", label: "Right Centered" },
    ChoiceMap { value: "bottom-left", label: "Bottom Left" },
    ChoiceMap { value: "bottom-center", label: "Bottom Center" },
    ChoiceMap { value: "bottom-right", label: "Bottom Right" },
];

const CHOICES_HUD_OPACITY: &[ChoiceMap] = &[
    ChoiceMap { value: "75", label: "75% (Glass Default)" },
    ChoiceMap { value: "0", label: "0% (Clear)" },
    ChoiceMap { value: "25", label: "25%" },
    ChoiceMap { value: "50", label: "50%" },
    ChoiceMap { value: "85", label: "85%" },
    ChoiceMap { value: "100", label: "100% (Opaque)" },
];

const CHOICES_CPU_CORES: &[ChoiceMap] = &[
    ChoiceMap { value: "fast", label: "Fast (Auto Best Cores)" },
    ChoiceMap { value: "all", label: "All Cores" },
    ChoiceMap { value: "pcores", label: "P-Cores Only (Intel Hybrid)" },
    ChoiceMap { value: "ccd0", label: "CCD0 Only (Ryzen Dual-CCD / X3D)" },
    ChoiceMap { value: "ccd1", label: "CCD1 Only (Ryzen Dual-CCD)" },
];

const CHOICES_REC_THREADS: &[ChoiceMap] = &[
    ChoiceMap { value: "default", label: "Default (8T-SQ)" },
    ChoiceMap { value: "5", label: "5 Threads (+ Async Compute)" },
    ChoiceMap { value: "6", label: "6 Threads" },
    ChoiceMap { value: "7", label: "7 Threads" },
    ChoiceMap { value: "8", label: "8 Threads" },
];

const CHOICES_CONSOLE: &[ChoiceMap] = &[
    ChoiceMap { value: "default", label: "Auto (Series S <=6 GB / Series X >=8 GB)" },
    ChoiceMap { value: "series-x", label: "Xbox Series X (High Fidelity)" },
    ChoiceMap { value: "series-s", label: "Xbox Series S (6 GB Low-VRAM Saver)" },
];

const CHOICES_TEXTURE_DETAIL: &[ChoiceMap] = &[
    ChoiceMap { value: "full", label: "Full Resolution (Lossless Series X)" },
    ChoiceMap { value: "1 level down", label: "Medium — 1 Level Down (6 GB Saver)" },
    ChoiceMap { value: "2 levels down", label: "Low — 2 Levels Down (Max Saver)" },
];

const CHOICES_CARD_BUDGET: &[ChoiceMap] = &[
    ChoiceMap { value: "uma-auto", label: "UMA Auto (Full Unified — BIOS Auto)" },
    ChoiceMap { value: "default", label: "GPU Default (Uncapped)" },
    ChoiceMap { value: "6144", label: "6 GB Strict (6 GB VRAM / 12 GB RAM)" },
    ChoiceMap { value: "8192", label: "8 GB Strict (8 GB VRAM / 16 GB RAM)" },
    ChoiceMap { value: "12288", label: "12 GB Strict (12 GB VRAM / 16 GB RAM)" },
    ChoiceMap { value: "16384", label: "16 GB Strict (16 GB VRAM / 32 GB RAM)" },
];

const CHOICES_STREAM_BUDGET: &[ChoiceMap] = &[
    ChoiceMap { value: "default", label: "Auto (Scale by UMA / GPU Memory)" },
    ChoiceMap { value: "2400", label: "2400 MB (6 GB Strict Preset)" },
    ChoiceMap { value: "2600", label: "2600 MB (8 GB Balanced Preset)" },
    ChoiceMap { value: "2800", label: "2800 MB (8 GB Quality Preset)" },
    ChoiceMap { value: "4200", label: "4200 MB (12 GB Strict Preset)" },
    ChoiceMap { value: "5400", label: "5400 MB (16 GB Strict Preset)" },
    ChoiceMap { value: "6236", label: "6236 MB (Full Series X / 32 GB+ UMA Auto)" },
];

const CHOICES_KEPT_MIPS: &[ChoiceMap] = &[
    ChoiceMap { value: "default", label: "Auto (128..2048 MB by UMA / GPU Memory)" },
    ChoiceMap { value: "128", label: "128 MB (6 GB Strict Preset)" },
    ChoiceMap { value: "256", label: "256 MB (8 GB Strict Preset / 16 GB UMA)" },
    ChoiceMap { value: "512", label: "512 MB (12 GB Strict Preset / 24 GB UMA)" },
    ChoiceMap { value: "1024", label: "1024 MB (16 GB Strict Preset)" },
    ChoiceMap { value: "1536", label: "1536 MB (32 GB UMA Auto)" },
    ChoiceMap { value: "2048", label: "2048 MB (2 GB — 16 GB BIOS L1 Max)" },
];

const CHOICES_SHADOWS: &[ChoiceMap] = &[
    ChoiceMap { value: "low", label: "Low (6 GB VRAM Saver)" },
    ChoiceMap { value: "medium", label: "Medium (8-12 GB Balanced)" },
    ChoiceMap { value: "default", label: "High (Native Xbox Series X)" },
];

const CHOICES_GI: &[ChoiceMap] = &[
    ChoiceMap { value: "medium", label: "Medium (Native Xbox Series X)" },
    ChoiceMap { value: "high", label: "High (Above Series X — 16 GB+)" },
];

const CHOICES_CONTROLS: &[ChoiceMap] = &[
    ChoiceMap { value: "default", label: "Auto (KB+M & Controller Switch)" },
    ChoiceMap { value: "mnk", label: "Keyboard & Mouse Only" },
    ChoiceMap { value: "pad", label: "Controller Only" },
];

const CHOICES_PIPELINE_HOLD: &[ChoiceMap] = &[
    ChoiceMap { value: "all", label: "Preload All Shaders (Zero Hitch)" },
    ChoiceMap { value: "drawn", label: "Preload Drawn Only (Faster Boot)" },
];

fn static_items(choices: &[ChoiceMap]) -> Vec<(String, String)> {
    choices.iter().map(|c| (c.value.to_owned(), c.label.to_owned())).collect()
}

fn texture_detail_from_drop(drop: u32) -> &'static str {
    match drop {
        0 => "full",
        1 => "1 level down",
        _ => "2 levels down",
    }
}

fn normalize_texture_detail(raw: &str) -> &'static str {
    match raw.trim().to_ascii_lowercase().as_str() {
        "1 level down" | "-1" | "1" => "1 level down",
        "2 levels down" | "-2" | "2" => "2 levels down",
        _ => "full",
    }
}

// ============================================================================
// Control IDs & Dirty Bitmask
// ============================================================================

const ID_CB_RAM_TIER: i32 = 203;
const ID_CB_VRAM_TIER: i32 = 204;
const ID_CHK_4K_TEST: i32 = 205;
const ID_CHK_UNSAFE: i32 = 206;
const ID_GRP_MEMORY: i32 = 207;

const ID_CB_RES: i32 = 210;
const ID_CB_UPSCALER: i32 = 211;
const ID_CB_UPMODE: i32 = 212;
const ID_CB_FSRVER: i32 = 213;
const ID_CB_FG: i32 = 214;
const ID_CB_FGGEN: i32 = 217;
const ID_CB_LATENCY: i32 = 218;
const ID_CB_FPS: i32 = 215;
const ID_CB_MBLUR: i32 = 216;
const ID_CB_TEXFILTER: i32 = 236;

const ID_CB_CONSOLE: i32 = 220;
const ID_CB_TEXDETAIL: i32 = 221;
const ID_CB_STREAM: i32 = 222;
const ID_CB_MIPS: i32 = 223;
const ID_CB_SHADOWS: i32 = 224;
const ID_CB_GI: i32 = 225;
const ID_CB_CONTROLS: i32 = 226;
const ID_CB_HOLD: i32 = 227;
const ID_CB_CARDBUDGET: i32 = 228;
const ID_CB_HUDPOS: i32 = 229;
const ID_CB_HUDOPACITY: i32 = 233;
const ID_CB_CPUCORES: i32 = 234;
const ID_CB_RECTHREADS: i32 = 235;

const ID_EDIT_GAMEDIR: i32 = 230;
const ID_BTN_BROWSE_GAME: i32 = 231;
const ID_LBL_STATUS: i32 = 232;

const ID_BTN_NVHEAP: i32 = 239;
const ID_BTN_LAUNCH: i32 = 240;
const ID_BTN_APPLY: i32 = 241;
const ID_BTN_CLOSE: i32 = 242;
const ID_BTN_CANCEL: i32 = 243;

fn dirty_bit(id: i32) -> Option<u32> {
    match id {
        ID_CB_RAM_TIER => Some(0),
        ID_CB_VRAM_TIER => Some(1),
        ID_CB_RES => Some(2),
        ID_CB_UPSCALER => Some(3),
        ID_CB_UPMODE => Some(4),
        ID_CB_FSRVER => Some(5),
        ID_CB_FG => Some(6),
        ID_CB_FGGEN => Some(7),
        ID_CB_LATENCY => Some(8),
        ID_CB_FPS => Some(9),
        ID_CB_MBLUR => Some(10),
        ID_CB_TEXFILTER => Some(11),
        ID_CB_HUDPOS => Some(12),
        ID_CB_HUDOPACITY => Some(13),
        ID_CB_CARDBUDGET => Some(14),
        ID_CB_CONSOLE => Some(15),
        ID_CB_TEXDETAIL => Some(16),
        ID_CB_STREAM => Some(17),
        ID_CB_MIPS => Some(18),
        ID_CB_SHADOWS => Some(19),
        ID_CB_GI => Some(20),
        ID_CB_CONTROLS => Some(21),
        ID_CB_HOLD => Some(22),
        ID_CB_CPUCORES => Some(23),
        ID_CB_RECTHREADS => Some(24),
        ID_EDIT_GAMEDIR => Some(25),
        ID_CHK_4K_TEST => Some(26),
        ID_CHK_UNSAFE => Some(27),
        _ => None,
    }
}

const ALL_TRACKED_IDS: [i32; 28] = [
    ID_CB_RAM_TIER,
    ID_CB_VRAM_TIER,
    ID_CB_RES,
    ID_CB_UPSCALER,
    ID_CB_UPMODE,
    ID_CB_FSRVER,
    ID_CB_FG,
    ID_CB_FGGEN,
    ID_CB_LATENCY,
    ID_CB_FPS,
    ID_CB_MBLUR,
    ID_CB_TEXFILTER,
    ID_CB_HUDPOS,
    ID_CB_HUDOPACITY,
    ID_CB_CARDBUDGET,
    ID_CB_CONSOLE,
    ID_CB_TEXDETAIL,
    ID_CB_STREAM,
    ID_CB_MIPS,
    ID_CB_SHADOWS,
    ID_CB_GI,
    ID_CB_CONTROLS,
    ID_CB_HOLD,
    ID_CB_CPUCORES,
    ID_CB_RECTHREADS,
    ID_EDIT_GAMEDIR,
    ID_CHK_4K_TEST,
    ID_CHK_UNSAFE,
];

// ============================================================================
// Pure State Model (FormValues, Cascade, Benchmark Mode, Dirty Mask)
// ============================================================================

#[derive(Clone, Debug, PartialEq, Eq)]
struct FormValues {
    ram_tier: String,
    vram_tier: String,
    resolution: String,
    upscaler: String,
    upscaler_mode: String,
    fsr_version: String,
    frame_generation: String,
    frame_generator: String,
    low_latency: String,
    fps_cap: String,
    motion_blur: String,
    texture_filtering: String,
    hud_pos: String,
    hud_opacity: String,
    card_budget: String,
    console: String,
    texture_detail: String,
    stream_budget: String,
    kept_mips: String,
    shadows: String,
    gi: String,
    controls: String,
    pipeline_hold: String,
    cpu_cores: String,
    rec_threads: String,
    game_dir: String,
    benchmark_mode: bool,
    disable_safeguards: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct BenchmarkRestore {
    resolution: String,
    upscaler_mode: String,
    frame_generation: String,
    console: String,
    shadows: String,
    gi: String,
    texture_detail: String,
    motion_blur: String,
    fps_cap: String,
}

impl BenchmarkRestore {
    fn from_values(v: &FormValues) -> Self {
        Self {
            resolution: v.resolution.clone(),
            upscaler_mode: v.upscaler_mode.clone(),
            frame_generation: v.frame_generation.clone(),
            console: v.console.clone(),
            shadows: v.shadows.clone(),
            gi: v.gi.clone(),
            texture_detail: v.texture_detail.clone(),
            motion_blur: v.motion_blur.clone(),
            fps_cap: v.fps_cap.clone(),
        }
    }

    fn apply_to(self, v: &mut FormValues) {
        v.resolution = self.resolution;
        v.upscaler_mode = self.upscaler_mode;
        v.frame_generation = self.frame_generation;
        v.console = self.console;
        v.shadows = self.shadows;
        v.gi = self.gi;
        v.texture_detail = self.texture_detail;
        v.motion_blur = self.motion_blur;
        v.fps_cap = self.fps_cap;
    }
}

fn compute_dirty_mask(committed: &FormValues, current: &FormValues) -> u64 {
    let mut mask = 0u64;
    let mut mark = |id: i32, changed: bool| {
        if changed && let Some(bit) = dirty_bit(id) {
            mask |= 1u64 << bit;
        }
    };
    mark(ID_CB_RAM_TIER, committed.ram_tier != current.ram_tier);
    mark(ID_CB_VRAM_TIER, committed.vram_tier != current.vram_tier);
    mark(ID_CB_RES, committed.resolution != current.resolution);
    mark(ID_CB_UPSCALER, committed.upscaler != current.upscaler);
    mark(ID_CB_UPMODE, committed.upscaler_mode != current.upscaler_mode);
    mark(ID_CB_FSRVER, committed.fsr_version != current.fsr_version);
    mark(ID_CB_FG, committed.frame_generation != current.frame_generation);
    mark(ID_CB_FGGEN, committed.frame_generator != current.frame_generator);
    mark(ID_CB_LATENCY, committed.low_latency != current.low_latency);
    mark(ID_CB_FPS, committed.fps_cap != current.fps_cap);
    mark(ID_CB_MBLUR, committed.motion_blur != current.motion_blur);
    mark(ID_CB_TEXFILTER, committed.texture_filtering != current.texture_filtering);
    mark(ID_CB_HUDPOS, committed.hud_pos != current.hud_pos);
    mark(ID_CB_HUDOPACITY, committed.hud_opacity != current.hud_opacity);
    mark(ID_CB_CARDBUDGET, committed.card_budget != current.card_budget);
    mark(ID_CB_CONSOLE, committed.console != current.console);
    mark(ID_CB_TEXDETAIL, committed.texture_detail != current.texture_detail);
    mark(ID_CB_STREAM, committed.stream_budget != current.stream_budget);
    mark(ID_CB_MIPS, committed.kept_mips != current.kept_mips);
    mark(ID_CB_SHADOWS, committed.shadows != current.shadows);
    mark(ID_CB_GI, committed.gi != current.gi);
    mark(ID_CB_CONTROLS, committed.controls != current.controls);
    mark(ID_CB_HOLD, committed.pipeline_hold != current.pipeline_hold);
    mark(ID_CB_CPUCORES, committed.cpu_cores != current.cpu_cores);
    mark(ID_CB_RECTHREADS, committed.rec_threads != current.rec_threads);
    mark(ID_EDIT_GAMEDIR, committed.game_dir.trim() != current.game_dir.trim());
    mark(ID_CHK_4K_TEST, committed.benchmark_mode != current.benchmark_mode);
    mark(ID_CHK_UNSAFE, committed.disable_safeguards != current.disable_safeguards);
    mask
}

fn caps_from_hw(hw: &hw_detect::HardwareReport) -> safeguards::HardwareCaps {
    safeguards::HardwareCaps {
        is_uma: hw.gpu.is_uma,
        dedicated_mb: hw.gpu.dedicated_mb,
        wddm_budget_mb: hw.gpu.wddm_budget_mb,
        os_ram_mb: hw.os_ram_mb,
        total_uma_mb: hw.total_uma_mb,
        is_nvidia_rtx: hw.gpu.vendor.is_nvidia(),
        is_amd: hw.gpu.vendor.is_amd(),
        is_rdna4: hw.gpu.vendor.is_rdna4(),
        is_intel: hw.gpu.vendor.is_intel(),
    }
}

fn allowed_ram_items(caps: &safeguards::HardwareCaps, safeguards_on: bool) -> Vec<(String, String)> {
    let detected = safeguards::RamTier::detect(caps.os_ram_mb);
    safeguards::RamTier::ALL
        .iter()
        .copied()
        .filter(|t| safeguards::is_tier_allowed(detected.rank(), t.rank(), safeguards_on))
        .map(|t| (t.key().to_owned(), t.label().to_owned()))
        .collect()
}

fn allowed_vram_items(caps: &safeguards::HardwareCaps, safeguards_on: bool) -> Vec<(String, String)> {
    let detected = safeguards::VramTier::detect(caps.is_uma, caps.dedicated_mb, caps.total_uma_mb);
    safeguards::VramTier::ALL
        .iter()
        .copied()
        .filter(|t| {
            if *t == safeguards::VramTier::UmaAuto {
                caps.is_uma
            } else {
                safeguards::is_tier_allowed(detected.rank(), t.rank(), safeguards_on)
            }
        })
        .map(|t| (t.key().to_owned(), t.label().to_owned()))
        .collect()
}

fn allowed_res_items(
    caps: &safeguards::HardwareCaps,
    vram: safeguards::VramTier,
    safeguards_on: bool,
    benchmark_mode: bool,
) -> Vec<(String, String)> {
    if benchmark_mode {
        return vec![("3840x2160".to_owned(), "3840x2160 (4K — Benchmark Mode)".to_owned())];
    }
    CHOICES_RESOLUTION
        .iter()
        .filter(|c| {
            let tier = safeguards::ResolutionTier::parse_resolution(c.value)
                .unwrap_or(safeguards::ResolutionTier::P1080);
            safeguards::is_resolution_allowed(caps, vram, tier, safeguards_on, false)
        })
        .map(|c| (c.value.to_owned(), c.label.to_owned()))
        .collect()
}

fn allowed_upscaler_items(caps: &safeguards::HardwareCaps) -> Vec<(String, String)> {
    safeguards::allowed_upscalers(caps)
        .iter()
        .map(|&v| {
            let label = CHOICES_UPSCALER
                .iter()
                .find(|c| c.value == v)
                .map_or(v, |c| c.label);
            (v.to_owned(), label.to_owned())
        })
        .collect()
}

fn allowed_fsr_items(caps: &safeguards::HardwareCaps) -> Vec<(String, String)> {
    safeguards::allowed_fsr_versions(caps)
        .iter()
        .map(|&v| {
            let label = CHOICES_FSR_VERSION
                .iter()
                .find(|c| c.value == v)
                .map_or(v, |c| c.label);
            (v.to_owned(), label.to_owned())
        })
        .collect()
}

fn allowed_latency_items(caps: &safeguards::HardwareCaps) -> Vec<(String, String)> {
    let mut out = vec![("off".to_owned(), "Off (Default)".to_owned())];
    if safeguards::reflex_supported(caps) {
        out.push(("on".to_owned(), "NVIDIA Reflex On".to_owned()));
        out.push(("boost".to_owned(), "NVIDIA Reflex + Boost".to_owned()));
    }
    out
}

fn allowed_fggen_items(caps: &safeguards::HardwareCaps) -> Vec<(String, String)> {
    let mut out = vec![("auto".to_owned(), "Auto (Best for GPU)".to_owned())];
    if caps.is_nvidia_rtx {
        out.push(("dlss".to_owned(), "NVIDIA DLSS-G (RTX 40 / 50)".to_owned()));
    }
    out.push(("fsr".to_owned(), "AMD FSR 3.1 FG (All GPUs)".to_owned()));
    out.push(("xess".to_owned(), "Intel XeSS FG (runner\\bin\\xess)".to_owned()));
    out
}

fn card_budget_items(plan: &safeguards::SafePlan) -> Vec<(String, String)> {
    let mut items = static_items(CHOICES_CARD_BUDGET);
    if plan.card_budget_mb > 0 {
        let key = plan.card_budget_mb.to_string();
        if !items.iter().any(|(v, _)| v == &key) {
            items.push((key, format!("{} MB (Auto WDDM)", plan.card_budget_mb)));
        }
    }
    items
}

fn stream_budget_items(plan: &safeguards::SafePlan) -> Vec<(String, String)> {
    let mut items = static_items(CHOICES_STREAM_BUDGET);
    if plan.stream_budget_mb > 0 {
        let key = plan.stream_budget_mb.to_string();
        if !items.iter().any(|(v, _)| v == &key) {
            items.push((key, format!("{} MB (Auto Safe)", plan.stream_budget_mb)));
        }
    }
    items
}

fn first_or_keep(items: &[(String, String)], current: &str) -> String {
    if let Some((v, _)) = items.iter().find(|(v, _)| v.eq_ignore_ascii_case(current)) {
        v.clone()
    } else {
        items.first().map(|(v, _)| v.clone()).unwrap_or_default()
    }
}

fn clamp_resolution_for_vram(
    caps: &safeguards::HardwareCaps,
    vram: safeguards::VramTier,
    requested: &str,
    safeguards_on: bool,
) -> String {
    let items = allowed_res_items(caps, vram, safeguards_on, false);
    if let Some((v, _)) = items.iter().find(|(v, _)| v.eq_ignore_ascii_case(requested)) {
        return v.clone();
    }
    let total_uma = if caps.total_uma_mb > 0 { caps.total_uma_mb } else { caps.os_ram_mb };
    let max_res = safeguards::max_resolution_for(vram, total_uma).resolution_str();
    first_or_keep(&items, max_res)
}

fn plan_card_budget_choice(plan: &safeguards::SafePlan) -> String {
    if plan.uma_mode == "on" {
        "uma-auto".to_owned()
    } else if plan.card_budget_mb == 0 {
        "default".to_owned()
    } else {
        plan.card_budget_mb.to_string()
    }
}

fn plan_stream_budget_choice(plan: &safeguards::SafePlan) -> String {
    if plan.stream_budget_mb == 0 {
        "default".to_owned()
    } else {
        plan.stream_budget_mb.to_string()
    }
}

fn plan_kept_mips_choice(plan: &safeguards::SafePlan) -> String {
    if plan.kept_mips_mb == 0 {
        "default".to_owned()
    } else {
        plan.kept_mips_mb.to_string()
    }
}

fn recommended_default_resolution(
    caps: &safeguards::HardwareCaps,
    vram: safeguards::VramTier,
    screen_h: i32,
) -> String {
    let total_uma = if caps.total_uma_mb > 0 { caps.total_uma_mb } else { caps.os_ram_mb };
    let candidate = match vram {
        safeguards::VramTier::Gb6 | safeguards::VramTier::Gb8 => "1920x1080",
        safeguards::VramTier::Gb12 | safeguards::VramTier::Gb16Plus => {
            if screen_h > 0 && screen_h < 1440 { "1920x1080" } else { "2560x1440" }
        }
        safeguards::VramTier::UmaAuto => {
            if total_uma < 20_000 || (screen_h > 0 && screen_h < 1440) {
                "1920x1080"
            } else {
                "2560x1440"
            }
        }
    };
    clamp_resolution_for_vram(caps, vram, candidate, true)
}

fn preset_defaults_for(
    hw: &hw_detect::HardwareReport,
    caps: &safeguards::HardwareCaps,
    ram: safeguards::RamTier,
    vram: safeguards::VramTier,
    requested_res: &str,
    disable_safeguards: bool,
    benchmark_mode: bool,
    game_dir: String,
) -> FormValues {
    let safeguards_on = !disable_safeguards;
    let resolution = if benchmark_mode {
        "3840x2160".to_owned()
    } else {
        clamp_resolution_for_vram(caps, vram, requested_res, safeguards_on)
    };
    let res_tier = safeguards::ResolutionTier::parse_resolution(&resolution)
        .unwrap_or(safeguards::ResolutionTier::P1080);
    let plan = safeguards::derive_plan(caps, ram, vram, res_tier, benchmark_mode);
    let (vendor_opts, _) = hw_detect::vendor_and_cpu_overrides(&hw.gpu, hw.cpu_tuning);

    let upscaler = if caps.is_nvidia_rtx {
        "dlss"
    } else if caps.is_intel {
        "xess"
    } else {
        "fsr"
    }
    .to_owned();
    let fsr_version = if caps.is_rdna4 { "default" } else { "3.1.6" }.to_owned();
    let low_latency = if caps.is_nvidia_rtx { "on" } else { "off" }.to_owned();
    let cpu_cores = vendor_opts
        .iter()
        .find(|(k, _)| *k == "cpu_cores")
        .map_or("fast", |(_, v)| *v)
        .to_owned();
    let total_uma = if caps.total_uma_mb > 0 { caps.total_uma_mb } else { caps.os_ram_mb };
    let shadows = if benchmark_mode {
        "default"
    } else {
        match vram {
            safeguards::VramTier::Gb6 => "low",
            safeguards::VramTier::Gb8 | safeguards::VramTier::Gb12 => "medium",
            safeguards::VramTier::Gb16Plus => "default",
            safeguards::VramTier::UmaAuto if total_uma < 28_000 => "medium",
            safeguards::VramTier::UmaAuto => "default",
        }
    }
    .to_owned();

    let mut v = FormValues {
        ram_tier: ram.key().to_owned(),
        vram_tier: vram.key().to_owned(),
        resolution,
        upscaler,
        upscaler_mode: plan.upscaler_mode.to_owned(),
        fsr_version,
        frame_generation: "off".to_owned(),
        frame_generator: "auto".to_owned(),
        low_latency,
        fps_cap: "60".to_owned(),
        motion_blur: "default".to_owned(),
        texture_filtering: "default".to_owned(),
        hud_pos: "top-left".to_owned(),
        hud_opacity: "75".to_owned(),
        card_budget: plan_card_budget_choice(&plan),
        console: plan.console.to_owned(),
        texture_detail: texture_detail_from_drop(plan.texture_drop).to_owned(),
        stream_budget: plan_stream_budget_choice(&plan),
        kept_mips: plan_kept_mips_choice(&plan),
        shadows,
        gi: "medium".to_owned(),
        controls: "default".to_owned(),
        pipeline_hold: "all".to_owned(),
        cpu_cores,
        rec_threads: "default".to_owned(),
        game_dir,
        benchmark_mode,
        disable_safeguards,
    };
    reconcile_constraints(caps, &mut v);
    v
}

/// Validates active selections against allowed lists without clobbering unrelated fields.
fn reconcile_constraints(caps: &safeguards::HardwareCaps, current: &mut FormValues) -> safeguards::SafePlan {
    let safeguards_on = !current.disable_safeguards;

    let ram_items = allowed_ram_items(caps, safeguards_on);
    current.ram_tier = first_or_keep(&ram_items, &current.ram_tier);
    let ram = safeguards::RamTier::from_key(&current.ram_tier)
        .unwrap_or_else(|| safeguards::RamTier::detect(caps.os_ram_mb));

    let vram_items = allowed_vram_items(caps, safeguards_on);
    current.vram_tier = first_or_keep(&vram_items, &current.vram_tier);
    let vram = safeguards::VramTier::from_key(&current.vram_tier)
        .unwrap_or_else(|| safeguards::VramTier::detect(caps.is_uma, caps.dedicated_mb, caps.total_uma_mb));

    if current.benchmark_mode {
        current.resolution = "3840x2160".to_owned();
        current.upscaler_mode = "quality".to_owned();
        current.frame_generation = "off".to_owned();
        current.console = "series-x".to_owned();
        current.shadows = "default".to_owned();
        current.gi = "medium".to_owned();
        current.texture_detail = "full".to_owned();
        current.motion_blur = "default".to_owned();
        current.fps_cap = "60".to_owned();
    } else {
        current.resolution = clamp_resolution_for_vram(caps, vram, &current.resolution, safeguards_on);
    }

    let res_tier = safeguards::ResolutionTier::parse_resolution(&current.resolution)
        .unwrap_or(safeguards::ResolutionTier::P1080);
    let plan = safeguards::derive_plan(caps, ram, vram, res_tier, current.benchmark_mode);

    let up_items = allowed_upscaler_items(caps);
    current.upscaler = first_or_keep(&up_items, &current.upscaler);

    let fsr_items = allowed_fsr_items(caps);
    current.fsr_version = first_or_keep(&fsr_items, &current.fsr_version);

    let lat_items = allowed_latency_items(caps);
    current.low_latency = first_or_keep(&lat_items, &current.low_latency);

    let fggen_items = allowed_fggen_items(caps);
    current.frame_generator = first_or_keep(&fggen_items, &current.frame_generator);

    if current.benchmark_mode || !safeguards::fg_supported(caps, &current.upscaler) {
        current.frame_generation = "off".to_owned();
    }

    if safeguards_on {
        current.card_budget = plan_card_budget_choice(&plan);
        current.console = if current.benchmark_mode {
            "series-x".to_owned()
        } else {
            plan.console.to_owned()
        };
        current.texture_detail = if current.benchmark_mode {
            "full".to_owned()
        } else {
            texture_detail_from_drop(plan.texture_drop).to_owned()
        };
        current.stream_budget = plan_stream_budget_choice(&plan);
        current.kept_mips = plan_kept_mips_choice(&plan);
    } else {
        current.card_budget = first_or_keep(&card_budget_items(&plan), &current.card_budget);
        current.stream_budget = first_or_keep(&stream_budget_items(&plan), &current.stream_budget);
        current.kept_mips = first_or_keep(&static_items(CHOICES_KEPT_MIPS), &current.kept_mips);
        current.texture_detail = normalize_texture_detail(&current.texture_detail).to_owned();
    }

    plan
}

fn current_game_dir_string(root: &Path) -> String {
    let saved = root.join("runner").join("game_dir.txt");
    if let Ok(s) = fs::read_to_string(&saved) {
        let t = s.trim().trim_matches('"');
        if !t.is_empty() {
            return t.to_owned();
        }
    }
    let local = root.join("game");
    if local.join("game_scarlett_master.exe").is_file() {
        return local.to_string_lossy().into_owned();
    }
    String::new()
}

fn save_values_to_disk(
    root: &Path,
    hw: &hw_detect::HardwareReport,
    recommended: PresetId,
    vals: &FormValues,
) -> Result<(), String> {
    let caps = caps_from_hw(hw);
    let safeguards_on = !vals.disable_safeguards;
    let ram = safeguards::RamTier::from_key(&vals.ram_tier)
        .unwrap_or_else(|| safeguards::RamTier::detect(caps.os_ram_mb));
    let vram = safeguards::VramTier::from_key(&vals.vram_tier)
        .unwrap_or_else(|| safeguards::VramTier::detect(caps.is_uma, caps.dedicated_mb, caps.total_uma_mb));
    let res_str = if vals.benchmark_mode {
        "3840x2160"
    } else {
        vals.resolution.as_str()
    };
    let res_tier = safeguards::ResolutionTier::parse_resolution(res_str)
        .unwrap_or(safeguards::ResolutionTier::P1080);
    let plan = safeguards::derive_plan(&caps, ram, vram, res_tier, vals.benchmark_mode);

    let (
        console,
        tex_detail,
        stream_budget_owned,
        kept_mips_owned,
        uma_mode,
        card_budget_owned,
        ram_budget_owned,
        alias_share,
        drawn_cap_owned,
        purge_dxil,
    ) = if safeguards_on {
        (
            if vals.benchmark_mode { "series-x" } else { plan.console },
            if vals.benchmark_mode {
                "full"
            } else {
                texture_detail_from_drop(plan.texture_drop)
            },
            plan_stream_budget_choice(&plan),
            plan_kept_mips_choice(&plan),
            plan.uma_mode,
            if plan.card_budget_mb == 0 {
                "default".to_owned()
            } else {
                plan.card_budget_mb.to_string()
            },
            if plan.ram_budget_mb == 0 {
                "default".to_owned()
            } else {
                plan.ram_budget_mb.to_string()
            },
            plan.alias_share,
            plan.drawn_cap.to_string(),
            plan.purge_dxil,
        )
    } else {
        let (um, cb, rb, al, dc, pd) = match vals.card_budget.as_str() {
            "uma-auto" => ("on", "default", "default", "default", "default", "default"),
            "6144" => ("off", "6144", "12288", "on", "2048", "on"),
            "8192" => ("off", "8192", "16384", "off", "4096", "on"),
            "12288" => ("off", "12288", "16384", "off", "8192", "on"),
            "16384" => ("off", "16384", "32768", "off", "16384", "default"),
            _ => ("default", "default", "default", "default", "default", "default"),
        };
        (
            vals.console.as_str(),
            normalize_texture_detail(&vals.texture_detail),
            vals.stream_budget.clone(),
            vals.kept_mips.clone(),
            um,
            cb.to_owned(),
            rb.to_owned(),
            al,
            dc.to_owned(),
            pd,
        )
    };

    let (settings_fg_gen, xess_fg_opt) = match vals.frame_generator.as_str() {
        "xess" => (
            "fsr",
            match vals.frame_generation.as_str() {
                "2x" => "2",
                "3x" => "3",
                "4x" => "4",
                _ => "off",
            },
        ),
        "dlss" => ("dlss", "off"),
        "fsr" => ("fsr", "off"),
        _ => ("default", "off"),
    };

    let settings_path = root.join("runner").join("data").join("7952987A").join("settings.ini");
    let settings_tpl = find_preset_file(root, recommended.filename_for_uma(hw.total_uma_mb));
    let mut s_updates = vec![
        ("resolution", res_str),
        ("upscaler", vals.upscaler.as_str()),
        ("upscaler_mode", vals.upscaler_mode.as_str()),
        ("frame_generation", vals.frame_generation.as_str()),
        ("reflex", vals.low_latency.as_str()),
        ("frame_rate", vals.fps_cap.as_str()),
        ("motion_blur", vals.motion_blur.as_str()),
        ("texture_detail", tex_detail),
        ("directional_shadow_quality", vals.shadows.as_str()),
        ("local_shadow_quality", vals.shadows.as_str()),
        ("global_illumination_quality", vals.gi.as_str()),
        ("antilag2", "off"),
    ];
    if settings_fg_gen != "default" {
        s_updates.push(("frame_generator", settings_fg_gen));
    }
    upsert_ini_keys(&settings_path, settings_tpl.as_deref(), &s_updates)?;

    let opts_path = root.join("runner").join("options.ini");
    let opts_tpl = find_preset_file(root, "options.ini");
    upsert_ini_keys(
        &opts_path,
        opts_tpl.as_deref(),
        &[
            ("configured", "1"),
            ("safeguards", if safeguards_on { "on" } else { "off" }),
            ("four_k_output_test", if vals.benchmark_mode { "on" } else { "off" }),
            ("ram_tier", ram.key()),
            ("vram_tier", vram.key()),
            ("console", console),
            ("uma_mode", uma_mode),
            ("card_budget", card_budget_owned.as_str()),
            ("ram_budget", ram_budget_owned.as_str()),
            ("fsr_version", vals.fsr_version.as_str()),
            ("xess_fg", xess_fg_opt),
            ("texture_filtering", vals.texture_filtering.as_str()),
            ("stream_budget", stream_budget_owned.as_str()),
            ("kept_mips_mb", kept_mips_owned.as_str()),
            ("alias_share", alias_share),
            ("drawn_cap", drawn_cap_owned.as_str()),
            ("purge_dxil", purge_dxil),
            ("controls", vals.controls.as_str()),
            ("pipeline_hold", vals.pipeline_hold.as_str()),
            ("panel_corner", vals.hud_pos.as_str()),
            ("panel_opacity", vals.hud_opacity.as_str()),
            ("cpu_cores", vals.cpu_cores.as_str()),
            ("recording_threads", vals.rec_threads.as_str()),
            ("fg_proxy", "off"),
            ("antilag2", "off"),
        ],
    )?;

    let cleaned = vals.game_dir.trim().trim_matches('"');
    let game_dir_file = root.join("runner").join("game_dir.txt");
    if !cleaned.is_empty() {
        let gpath = PathBuf::from(cleaned);
        let resolved = if gpath.is_file() {
            gpath.parent().unwrap_or(&gpath).to_path_buf()
        } else {
            gpath
        };
        let local_game = root.join("game");
        if resolved.to_string_lossy().eq_ignore_ascii_case(&local_game.to_string_lossy()) {
            let _ = fs::remove_file(&game_dir_file);
        } else {
            if let Some(parent) = game_dir_file.parent() {
                fs::create_dir_all(parent)
                    .map_err(|e| format!("Failed to create runner folder: {e}"))?;
            }
            fs::write(&game_dir_file, format!("{}\r\n", resolved.display()))
                .map_err(|e| format!("Failed to save runner\\game_dir.txt: {e}"))?;
        }
    }

    Ok(())
}

fn load_or_init_from_disk(
    root: &Path,
    hw: &hw_detect::HardwareReport,
    recommended: PresetId,
) -> (FormValues, bool, Option<String>) {
    let opts_path = root.join("runner").join("options.ini");
    let opts = parse_ini(&opts_path);
    let configured = opts_path.is_file() && opts.get("configured").map(String::as_str) == Some("1");
    let caps = caps_from_hw(hw);
    let game_dir = current_game_dir_string(root);

    if !configured {
        let ram = safeguards::RamTier::detect(caps.os_ram_mb);
        let vram = safeguards::VramTier::detect(caps.is_uma, caps.dedicated_mb, caps.total_uma_mb);
        let screen_h = unsafe { GetSystemMetrics(1) };
        let res = recommended_default_resolution(&caps, vram, screen_h);
        let vals = preset_defaults_for(hw, &caps, ram, vram, &res, false, false, game_dir);
        let err = save_values_to_disk(root, hw, recommended, &vals).err();
        return (vals, true, err);
    }

    let settings_path = root.join("runner").join("data").join("7952987A").join("settings.ini");
    let settings = if settings_path.is_file() {
        parse_ini(&settings_path)
    } else if let Some(tpl) = find_preset_file(root, recommended.filename_for_uma(hw.total_uma_mb)) {
        parse_ini(&tpl)
    } else {
        HashMap::new()
    };

    let ini_val = |m: &HashMap<String, String>, k: &str, def: &str| -> String {
        m.get(k).cloned().unwrap_or_else(|| def.to_owned())
    };

    let safeguards_on = !matches!(ini_val(&opts, "safeguards", "on").as_str(), "0" | "off" | "false" | "disabled");
    let benchmark_mode = matches!(ini_val(&opts, "four_k_output_test", "off").as_str(), "1" | "on" | "true");
    let ram_tier = ini_val(&opts, "ram_tier", safeguards::RamTier::detect(caps.os_ram_mb).key());
    let vram_tier = ini_val(
        &opts,
        "vram_tier",
        safeguards::VramTier::detect(caps.is_uma, caps.dedicated_mb, caps.total_uma_mb).key(),
    );
    let fg_gen_cur = if !matches!(ini_val(&opts, "xess_fg", "off").as_str(), "off" | "0" | "") {
        "xess".to_owned()
    } else {
        ini_val(&settings, "frame_generator", "auto")
    };
    let card_mode = match (
        ini_val(&opts, "uma_mode", "default").as_str(),
        ini_val(&opts, "card_budget", "default").as_str(),
    ) {
        ("on" | "1" | "true" | "auto", "default") => "uma-auto".to_owned(),
        (_, cb) => cb.to_owned(),
    };
    let shadow_val = match ini_val(&settings, "directional_shadow_quality", "default").as_str() {
        "high" | "ultra" | "default" => "default",
        "low" => "low",
        _ => "medium",
    }
    .to_owned();

    let mut vals = FormValues {
        ram_tier,
        vram_tier,
        resolution: ini_val(&settings, "resolution", "1920x1080"),
        upscaler: ini_val(&settings, "upscaler", "fsr"),
        upscaler_mode: ini_val(&settings, "upscaler_mode", "quality"),
        fsr_version: ini_val(&opts, "fsr_version", "default"),
        frame_generation: ini_val(&settings, "frame_generation", "off"),
        frame_generator: fg_gen_cur,
        low_latency: ini_val(&settings, "reflex", "off"),
        fps_cap: ini_val(&settings, "frame_rate", "60"),
        motion_blur: ini_val(&settings, "motion_blur", "default"),
        texture_filtering: ini_val(&opts, "texture_filtering", "default"),
        hud_pos: ini_val(&opts, "panel_corner", "top-left"),
        hud_opacity: ini_val(&opts, "panel_opacity", "75"),
        card_budget: card_mode,
        console: ini_val(&opts, "console", "default"),
        texture_detail: normalize_texture_detail(&ini_val(&settings, "texture_detail", "full")).to_owned(),
        stream_budget: ini_val(&opts, "stream_budget", "default"),
        kept_mips: ini_val(&opts, "kept_mips_mb", "default"),
        shadows: shadow_val,
        gi: ini_val(&settings, "global_illumination_quality", "medium"),
        controls: ini_val(&opts, "controls", "default"),
        pipeline_hold: ini_val(&opts, "pipeline_hold", "all"),
        cpu_cores: ini_val(&opts, "cpu_cores", "fast"),
        rec_threads: ini_val(&opts, "recording_threads", "default"),
        game_dir,
        benchmark_mode,
        disable_safeguards: !safeguards_on,
    };
    reconcile_constraints(&caps, &mut vals);
    (vals, false, None)
}

// ============================================================================
// Native Win32 GUI
// ============================================================================

struct AppState {
    committed: FormValues,
    current: FormValues,
    combo_items: HashMap<i32, Vec<(String, String)>>,
    pre_benchmark: Option<BenchmarkRestore>,
    status_override: Option<String>,
}

struct UiState {
    hw: hw_detect::HardwareReport,
    recommended: PresetId,
    root: PathBuf,
    font_regular: Hfont,
    font_bold: Hfont,
    font_title: Hfont,
    brush_dirty: Hbrush,
    dirty_mask: AtomicU64,
    scale: f32,
    state: Mutex<AppState>,
}

static UI: OnceLock<UiState> = OnceLock::new();
static SYNCING: AtomicBool = AtomicBool::new(false);
unsafe impl Sync for UiState {}
unsafe impl Send for UiState {}

fn set_enabled(hwnd: Hwnd, id: i32, on: bool) {
    unsafe {
        let h = GetDlgItem(hwnd, id);
        if !h.is_null() {
            EnableWindow(h, if on { 1 } else { 0 });
        }
    }
}

fn set_visible(hwnd: Hwnd, id: i32, visible: bool) {
    unsafe {
        let h = GetDlgItem(hwnd, id);
        if !h.is_null() {
            ShowWindow(h, if visible { SW_SHOW } else { SW_HIDE });
        }
    }
}

fn set_checked(hwnd: Hwnd, id: i32, on: bool) {
    unsafe {
        let h = GetDlgItem(hwnd, id);
        if !h.is_null() {
            SendMessageW(h, BM_SETCHECK, if on { BST_CHECKED } else { BST_UNCHECKED }, 0);
        }
    }
}

fn is_checked(hwnd: Hwnd, id: i32) -> bool {
    unsafe {
        let h = GetDlgItem(hwnd, id);
        !h.is_null() && SendMessageW(h, BM_GETCHECK, 0, 0) == BST_CHECKED as isize
    }
}

fn get_control_text(parent: Hwnd, id: i32) -> String {
    unsafe {
        let ctrl = GetDlgItem(parent, id);
        if ctrl.is_null() {
            return String::new();
        }
        let len = GetWindowTextLengthW(ctrl);
        if len <= 0 {
            return String::new();
        }
        let mut buf = vec![0u16; (len as usize) + 1];
        GetWindowTextW(ctrl, buf.as_mut_ptr(), buf.len() as i32);
        from_wide_nul(&buf)
    }
}

fn set_control_text(parent: Hwnd, id: i32, text: &str) {
    unsafe {
        let ctrl = GetDlgItem(parent, id);
        if !ctrl.is_null() {
            let cur = get_control_text(parent, id);
            if cur != text {
                let w = to_wide(text);
                SetWindowTextW(ctrl, w.as_ptr());
            }
        }
    }
}

fn sync_combo(
    hwnd: Hwnd,
    combo_items: &mut HashMap<i32, Vec<(String, String)>>,
    id: i32,
    items: Vec<(String, String)>,
    preferred: &str,
) {
    unsafe {
        let cb = GetDlgItem(hwnd, id);
        if cb.is_null() {
            return;
        }
        let list_changed = combo_items.get(&id).is_none_or(|prev| prev != &items);
        if list_changed {
            SendMessageW(cb, CB_RESETCONTENT, 0, 0);
            for (_, label) in &items {
                let w = to_wide(label);
                SendMessageW(cb, CB_ADDSTRING, 0, w.as_ptr() as Lparam);
            }
            combo_items.insert(id, items);
        }
        let stored = combo_items.get(&id).unwrap();
        let target = stored
            .iter()
            .position(|(val, _)| val.eq_ignore_ascii_case(preferred))
            .unwrap_or(0);
        let cur_sel = SendMessageW(cb, CB_GETCURSEL, 0, 0);
        if list_changed || cur_sel != target as isize {
            SendMessageW(cb, CB_SETCURSEL, target, 0);
        }
    }
}

fn read_combo_from_state(hwnd: Hwnd, combo_items: &HashMap<i32, Vec<(String, String)>>, id: i32) -> Option<String> {
    let items = combo_items.get(&id)?;
    let sel = unsafe {
        let cb = GetDlgItem(hwnd, id);
        if cb.is_null() {
            return None;
        }
        let r = SendMessageW(cb, CB_GETCURSEL, 0, 0);
        if r < 0 { return None; }
        r as usize
    };
    items.get(sel).map(|(v, _)| v.clone())
}

fn apply_field_change(v: &mut FormValues, id: i32, val: String) {
    match id {
        ID_CB_UPSCALER => v.upscaler = val,
        ID_CB_UPMODE => v.upscaler_mode = val,
        ID_CB_FSRVER => v.fsr_version = val,
        ID_CB_FG => v.frame_generation = val,
        ID_CB_FGGEN => v.frame_generator = val,
        ID_CB_LATENCY => v.low_latency = val,
        ID_CB_FPS => v.fps_cap = val,
        ID_CB_MBLUR => v.motion_blur = val,
        ID_CB_TEXFILTER => v.texture_filtering = val,
        ID_CB_HUDPOS => v.hud_pos = val,
        ID_CB_HUDOPACITY => v.hud_opacity = val,
        ID_CB_CARDBUDGET => v.card_budget = val,
        ID_CB_CONSOLE => v.console = val,
        ID_CB_TEXDETAIL => v.texture_detail = val,
        ID_CB_STREAM => v.stream_budget = val,
        ID_CB_MIPS => v.kept_mips = val,
        ID_CB_SHADOWS => v.shadows = val,
        ID_CB_GI => v.gi = val,
        ID_CB_CONTROLS => v.controls = val,
        ID_CB_HOLD => v.pipeline_hold = val,
        ID_CB_CPUCORES => v.cpu_cores = val,
        ID_CB_RECTHREADS => v.rec_threads = val,
        _ => {}
    }
}

fn render_ui_from_state(hwnd: Hwnd, ui: &UiState) {
    if SYNCING.swap(true, Ordering::SeqCst) {
        return;
    }
    let caps = caps_from_hw(&ui.hw);
    let (dirty_mask, dirty_changed, status_text, mem_editable, bm_mode, fg_ok, fsr_ok, up_mode_ok, lat_ok) = {
        let mut st = ui.state.lock().unwrap_or_else(|e| e.into_inner());
        let plan = reconcile_constraints(&caps, &mut st.current);
        let safeguards_on = !st.current.disable_safeguards;
        let bm = st.current.benchmark_mode;

        let ram_items = allowed_ram_items(&caps, safeguards_on);
        let ram_tier = safeguards::RamTier::from_key(&st.current.ram_tier)
            .unwrap_or_else(|| safeguards::RamTier::detect(caps.os_ram_mb));
        let vram_items = allowed_vram_items(&caps, safeguards_on);
        let vram_tier = safeguards::VramTier::from_key(&st.current.vram_tier)
            .unwrap_or_else(|| safeguards::VramTier::detect(caps.is_uma, caps.dedicated_mb, caps.total_uma_mb));
        let res_items = allowed_res_items(&caps, vram_tier, safeguards_on, bm);
        let up_items = allowed_upscaler_items(&caps);
        let fsr_items = allowed_fsr_items(&caps);
        let lat_items = allowed_latency_items(&caps);
        let fggen_items = allowed_fggen_items(&caps);
        let cb_items = card_budget_items(&plan);
        let sb_items = stream_budget_items(&plan);

        let cur = st.current.clone();
        sync_combo(hwnd, &mut st.combo_items, ID_CB_RAM_TIER, ram_items, &cur.ram_tier);
        sync_combo(hwnd, &mut st.combo_items, ID_CB_VRAM_TIER, vram_items, &cur.vram_tier);
        sync_combo(hwnd, &mut st.combo_items, ID_CB_RES, res_items, &cur.resolution);
        sync_combo(hwnd, &mut st.combo_items, ID_CB_UPSCALER, up_items, &cur.upscaler);
        sync_combo(hwnd, &mut st.combo_items, ID_CB_UPMODE, static_items(CHOICES_UPSCALER_MODE), &cur.upscaler_mode);
        sync_combo(hwnd, &mut st.combo_items, ID_CB_FSRVER, fsr_items, &cur.fsr_version);
        sync_combo(hwnd, &mut st.combo_items, ID_CB_FG, static_items(CHOICES_FRAME_GEN), &cur.frame_generation);
        sync_combo(hwnd, &mut st.combo_items, ID_CB_FGGEN, fggen_items, &cur.frame_generator);
        sync_combo(hwnd, &mut st.combo_items, ID_CB_LATENCY, lat_items, &cur.low_latency);
        sync_combo(hwnd, &mut st.combo_items, ID_CB_FPS, static_items(CHOICES_FRAME_RATE), &cur.fps_cap);
        sync_combo(hwnd, &mut st.combo_items, ID_CB_MBLUR, static_items(CHOICES_MOTION_BLUR), &cur.motion_blur);
        sync_combo(hwnd, &mut st.combo_items, ID_CB_TEXFILTER, static_items(CHOICES_TEXTURE_FILTERING), &cur.texture_filtering);
        sync_combo(hwnd, &mut st.combo_items, ID_CB_HUDPOS, static_items(CHOICES_HUD_POS), &cur.hud_pos);
        sync_combo(hwnd, &mut st.combo_items, ID_CB_HUDOPACITY, static_items(CHOICES_HUD_OPACITY), &cur.hud_opacity);
        sync_combo(hwnd, &mut st.combo_items, ID_CB_CARDBUDGET, cb_items, &cur.card_budget);
        sync_combo(hwnd, &mut st.combo_items, ID_CB_CONSOLE, static_items(CHOICES_CONSOLE), &cur.console);
        sync_combo(hwnd, &mut st.combo_items, ID_CB_TEXDETAIL, static_items(CHOICES_TEXTURE_DETAIL), &cur.texture_detail);
        sync_combo(hwnd, &mut st.combo_items, ID_CB_STREAM, sb_items, &cur.stream_budget);
        sync_combo(hwnd, &mut st.combo_items, ID_CB_MIPS, static_items(CHOICES_KEPT_MIPS), &cur.kept_mips);
        sync_combo(hwnd, &mut st.combo_items, ID_CB_SHADOWS, static_items(CHOICES_SHADOWS), &cur.shadows);
        sync_combo(hwnd, &mut st.combo_items, ID_CB_GI, static_items(CHOICES_GI), &cur.gi);
        sync_combo(hwnd, &mut st.combo_items, ID_CB_CONTROLS, static_items(CHOICES_CONTROLS), &cur.controls);
        sync_combo(hwnd, &mut st.combo_items, ID_CB_HOLD, static_items(CHOICES_PIPELINE_HOLD), &cur.pipeline_hold);
        sync_combo(hwnd, &mut st.combo_items, ID_CB_CPUCORES, static_items(CHOICES_CPU_CORES), &cur.cpu_cores);
        sync_combo(hwnd, &mut st.combo_items, ID_CB_RECTHREADS, static_items(CHOICES_REC_THREADS), &cur.rec_threads);

        let _ = ram_tier;
        set_checked(hwnd, ID_CHK_4K_TEST, cur.benchmark_mode);
        set_checked(hwnd, ID_CHK_UNSAFE, cur.disable_safeguards);
        set_control_text(hwnd, ID_EDIT_GAMEDIR, &cur.game_dir);

        let new_mask = compute_dirty_mask(&st.committed, &st.current);
        let old_mask = ui.dirty_mask.swap(new_mask, Ordering::Relaxed);
        let changed = old_mask ^ new_mask;

        let budget_lbl = if plan.card_budget_mb == 0 { "auto".to_owned() } else { format!("{} MB", plan.card_budget_mb) };
        let stream_lbl = if plan.stream_budget_mb == 0 { "default".to_owned() } else { format!("{} MB", plan.stream_budget_mb) };
        let status = if new_mask != 0 {
            let count = new_mask.count_ones();
            let prefix = if bm { "Benchmark Mode (4K)" } else if cur.disable_safeguards { "Safeguards OFF" } else { "Safeguards ON" };
            format!("{count} unsaved change(s) highlighted in yellow — click Apply to save or Cancel to discard.  [{prefix} • {} • VRAM {budget_lbl}]", cur.resolution)
        } else if let Some(msg) = st.status_override.take() {
            msg
        } else if cur.disable_safeguards {
            "Safeguards DISABLED — manual override active (you may exceed VRAM/RAM limits).".to_owned()
        } else if bm {
            format!("Benchmark Mode (4K): 3840x2160 Quality (FG off, Series X) • WDDM VRAM {budget_lbl} • Stream {stream_lbl}")
        } else {
            format!("Safeguards ON: {} • {} • WDDM VRAM {budget_lbl} • Stream {stream_lbl}", plan.console, cur.resolution)
        };

        let fg_ok = !bm && safeguards::fg_supported(&caps, &cur.upscaler);
        let fsr_ok = cur.upscaler == "fsr" || cur.upscaler == "default";
        let up_mode_ok = !bm && cur.upscaler != "off";
        let lat_ok = safeguards::reflex_supported(&caps);
        (new_mask, changed, status, !safeguards_on, bm, fg_ok, fsr_ok, up_mode_ok, lat_ok)
    };

    // Enable/disable controls outside the mutex.
    set_enabled(hwnd, ID_CB_RES, !bm_mode);
    set_enabled(hwnd, ID_CB_UPMODE, up_mode_ok);
    set_enabled(hwnd, ID_CB_FSRVER, fsr_ok);
    set_enabled(hwnd, ID_CB_FG, fg_ok);
    set_enabled(hwnd, ID_CB_FGGEN, fg_ok);
    set_enabled(hwnd, ID_CB_LATENCY, lat_ok);
    set_enabled(hwnd, ID_CB_FPS, !bm_mode);
    set_enabled(hwnd, ID_CB_MBLUR, !bm_mode);
    set_enabled(hwnd, ID_CB_SHADOWS, !bm_mode);
    set_enabled(hwnd, ID_CB_GI, !bm_mode);

    set_enabled(hwnd, ID_CB_CARDBUDGET, mem_editable);
    set_enabled(hwnd, ID_CB_STREAM, mem_editable);
    set_enabled(hwnd, ID_CB_MIPS, mem_editable);
    set_enabled(hwnd, ID_CB_CONSOLE, mem_editable && !bm_mode);
    set_enabled(hwnd, ID_CB_TEXDETAIL, mem_editable && !bm_mode);

    set_control_text(
        hwnd,
        ID_GRP_MEMORY,
        if mem_editable {
            "Advanced Memory Limits (Manual Override Active)"
        } else {
            "Advanced Memory Limits (Auto — Safeguards Active)"
        },
    );
    set_control_text(hwnd, ID_LBL_STATUS, &status_text);

    let is_dirty = dirty_mask != 0;
    set_visible(hwnd, ID_BTN_APPLY, is_dirty);
    set_visible(hwnd, ID_BTN_CANCEL, is_dirty);
    set_enabled(hwnd, ID_BTN_LAUNCH, !is_dirty);

    // Repaint tracked controls whenever dirty bits changed or on any state refresh.
    unsafe {
        for id in ALL_TRACKED_IDS {
            let bit_mask = dirty_bit(id).map_or(0, |b| 1u64 << b);
            if (dirty_changed & bit_mask) != 0 || (dirty_mask & bit_mask) != 0 {
                let h = GetDlgItem(hwnd, id);
                if !h.is_null() {
                    InvalidateRect(h, null(), 1);
                }
            }
        }
    }

    SYNCING.store(false, Ordering::SeqCst);
}

fn browse_folder(owner: Hwnd, title: &str) -> Option<PathBuf> {
    let w_title = to_wide(title);
    let mut display = [0u16; MAX_PATH];
    let mut bi = BrowseInfoW {
        hwnd_owner: owner,
        pidl_root: null(),
        psz_display_name: display.as_mut_ptr(),
        lpsz_title: w_title.as_ptr(),
        ul_flags: BIF_RETURNONLYFSDIRS | BIF_NEWDIALOGSTYLE,
        lpfn: null(),
        l_param: 0,
        i_image: 0,
    };
    unsafe {
        let pidl = SHBrowseForFolderW(&mut bi);
        if pidl.is_null() {
            return None;
        }
        let mut path_buf = [0u16; MAX_PATH];
        let ok = SHGetPathFromIDListW(pidl, path_buf.as_mut_ptr()) != 0;
        CoTaskMemFree(pidl);
        if ok {
            let s = from_wide_nul(&path_buf);
            if !s.is_empty() {
                return Some(PathBuf::from(s));
            }
        }
    }
    None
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

unsafe fn make_ownerdraw_combo(
    parent: Hwnd,
    hinst: Hinstance,
    x: i32,
    y: i32,
    w: i32,
    id: i32,
    font: Hfont,
) -> Hwnd {
    unsafe {
        make_child(
            parent,
            hinst,
            "COMBOBOX",
            "",
            WS_TABSTOP | CBS_DROPDOWNLIST | CBS_OWNERDRAWFIXED | CBS_HASSTRINGS | WS_VSCROLL,
            0,
            x,
            y,
            w,
            240,
            id,
            font,
        )
    }
}

unsafe fn make_labeled_combo(
    parent: Hwnd,
    hinst: Hinstance,
    label: &str,
    x: i32,
    y: i32,
    label_w: i32,
    combo_w: i32,
    id: i32,
    font: Hfont,
) {
    unsafe {
        make_child(parent, hinst, "STATIC", label, SS_NOPREFIX, 0, x, y + 4, label_w, 20, 0, font);
        make_ownerdraw_combo(parent, hinst, x + label_w + 4, y, combo_w, id, font);
    }
}

unsafe fn draw_combo_item(dis: &DrawItemStruct, ui: &UiState) -> Lresult {
    let hdc = dis.hdc;
    let is_dirty = dirty_bit(dis.ctl_id as i32)
        .is_some_and(|b| (ui.dirty_mask.load(Ordering::Relaxed) & (1u64 << b)) != 0);
    let in_edit = (dis.item_state & ODS_COMBOBOXEDIT) != 0;
    let selected = (dis.item_state & ODS_SELECTED) != 0;
    let disabled = (dis.item_state & ODS_DISABLED) != 0;
    let focused = (dis.item_state & ODS_FOCUS) != 0;

    let (bg_brush, text_color) = unsafe {
        if selected && !in_edit {
            (GetSysColorBrush(COLOR_HIGHLIGHT), GetSysColor(COLOR_HIGHLIGHTTEXT))
        } else if is_dirty {
            (
                ui.brush_dirty,
                if disabled { COLOR_DIRTY_DISABLED_TEXT } else { COLOR_DIRTY_TEXT },
            )
        } else if disabled {
            (GetSysColorBrush(COLOR_BTNFACE), GetSysColor(COLOR_GRAYTEXT))
        } else {
            (GetSysColorBrush(COLOR_WINDOW), GetSysColor(COLOR_WINDOWTEXT))
        }
    };

    unsafe {
        FillRect(hdc, &dis.rc_item, bg_brush);
        if dis.item_id != u32::MAX {
            let len = SendMessageW(dis.hwnd_item, CB_GETLBTEXTLEN, dis.item_id as Wparam, 0);
            if len > 0 {
                let mut buf = vec![0u16; (len as usize) + 1];
                let copied = SendMessageW(
                    dis.hwnd_item,
                    CB_GETLBTEXT,
                    dis.item_id as Wparam,
                    buf.as_mut_ptr() as Lparam,
                );
                if copied > 0 {
                    let mut rc = dis.rc_item;
                    rc.left += sc(4, ui.scale);
                    rc.right -= sc(2, ui.scale);
                    SetBkMode(hdc, TRANSPARENT);
                    SetTextColor(hdc, text_color);
                    DrawTextW(
                        hdc,
                        buf.as_ptr(),
                        copied as i32,
                        &raw mut rc,
                        DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX | DT_END_ELLIPSIS,
                    );
                }
            }
        }
        if focused && in_edit {
            DrawFocusRect(hdc, &dis.rc_item);
        }
    }
    1
}

unsafe extern "system" fn wnd_proc(hwnd: Hwnd, msg: u32, w_param: Wparam, l_param: Lparam) -> Lresult {
    match msg {
        WM_CREATE => {
            let Some(ui) = UI.get() else { return 0 };
            let hinst = unsafe { GetModuleHandleW(null()) };
            unsafe {
                make_child(
                    hwnd, hinst, "STATIC", "TEQUILA v3.4.1 — Game Setup",
                    SS_NOPREFIX, 0, 16, 10, 848, 24, 0, ui.font_title,
                );

                // Hardware info box
                make_child(hwnd, hinst, "BUTTON", "Detected GPU, CPU && Memory Tier", BS_GROUPBOX, 0, 14, 36, 852, 76, 0, ui.font_bold);
                make_child(hwnd, hinst, "STATIC", &ui.hw.summary_line, SS_NOPREFIX, 0, 26, 54, 828, 18, 0, ui.font_bold);
                make_child(hwnd, hinst, "STATIC", &ui.hw.cpu_line, SS_NOPREFIX, 0, 26, 72, 828, 18, 0, ui.font_regular);
                let hw_note = ui.hw.warning_line.as_deref().unwrap_or(&ui.hw.advice_line);
                make_child(hwnd, hinst, "STATIC", hw_note, SS_NOPREFIX, 0, 26, 90, 828, 18, 0, ui.font_regular);

                // Top 3-Dropdown Preset Bar: RAM + VRAM + Resolution
                make_child(hwnd, hinst, "STATIC", "RAM:", SS_NOPREFIX, 0, 16, 124, 36, 20, 0, ui.font_bold);
                make_ownerdraw_combo(hwnd, hinst, 54, 120, 196, ID_CB_RAM_TIER, ui.font_regular);
                make_child(hwnd, hinst, "STATIC", "VRAM:", SS_NOPREFIX, 0, 266, 124, 44, 20, 0, ui.font_bold);
                make_ownerdraw_combo(hwnd, hinst, 312, 120, 206, ID_CB_VRAM_TIER, ui.font_regular);
                make_child(hwnd, hinst, "STATIC", "Resolution:", SS_NOPREFIX, 0, 534, 124, 74, 20, 0, ui.font_bold);
                make_ownerdraw_combo(hwnd, hinst, 610, 120, 256, ID_CB_RES, ui.font_regular);

                // Left Group: Upscaling, Frame Gen, Texture Filtering & HUD Overlay
                make_child(hwnd, hinst, "BUTTON", "Upscaling, Display && HUD Overlay", BS_GROUPBOX, 0, 14, 152, 420, 334, 0, ui.font_bold);
                let lx = 26;
                let lw = 118;
                let cw = 274;
                let p = 28;
                let y0 = 172;
                make_labeled_combo(hwnd, hinst, "Upscaler:", lx, y0, lw, cw, ID_CB_UPSCALER, ui.font_regular);
                make_labeled_combo(hwnd, hinst, "Upscaler Mode:", lx, y0 + p, lw, cw, ID_CB_UPMODE, ui.font_regular);
                make_labeled_combo(hwnd, hinst, "FSR Version:", lx, y0 + p * 2, lw, cw, ID_CB_FSRVER, ui.font_regular);
                make_labeled_combo(hwnd, hinst, "Frame Gen:", lx, y0 + p * 3, lw, cw, ID_CB_FG, ui.font_regular);
                make_labeled_combo(hwnd, hinst, "Frame Generator:", lx, y0 + p * 4, lw, cw, ID_CB_FGGEN, ui.font_regular);
                make_labeled_combo(hwnd, hinst, "Low Latency:", lx, y0 + p * 5, lw, cw, ID_CB_LATENCY, ui.font_regular);
                make_labeled_combo(hwnd, hinst, "FPS Cap:", lx, y0 + p * 6, lw, cw, ID_CB_FPS, ui.font_regular);
                make_labeled_combo(hwnd, hinst, "Motion Blur:", lx, y0 + p * 7, lw, cw, ID_CB_MBLUR, ui.font_regular);
                make_labeled_combo(hwnd, hinst, "Texture Filtering:", lx, y0 + p * 8, lw, cw, ID_CB_TEXFILTER, ui.font_regular);
                make_labeled_combo(hwnd, hinst, "HUD Position:", lx, y0 + p * 9, lw, cw, ID_CB_HUDPOS, ui.font_regular);
                make_labeled_combo(hwnd, hinst, "HUD Opacity:", lx, y0 + p * 10, lw, cw, ID_CB_HUDOPACITY, ui.font_regular);

                // Right Group: Memory, Visuals, CPU & Startup
                make_child(hwnd, hinst, "BUTTON", "Advanced Memory Limits (Auto — Safeguards Active)", BS_GROUPBOX, 0, 446, 152, 420, 334, ID_GRP_MEMORY, ui.font_bold);
                let rx = 458;
                let rlw = 118;
                let rcw = 274;
                make_labeled_combo(hwnd, hinst, "VRAM / UMA Limit:", rx, y0, rlw, rcw, ID_CB_CARDBUDGET, ui.font_regular);
                make_labeled_combo(hwnd, hinst, "Console Mode:", rx, y0 + p, rlw, rcw, ID_CB_CONSOLE, ui.font_regular);
                make_labeled_combo(hwnd, hinst, "Texture Detail:", rx, y0 + p * 2, rlw, rcw, ID_CB_TEXDETAIL, ui.font_regular);
                make_labeled_combo(hwnd, hinst, "Stream Budget:", rx, y0 + p * 3, rlw, rcw, ID_CB_STREAM, ui.font_regular);
                make_labeled_combo(hwnd, hinst, "Kept Mip Cache:", rx, y0 + p * 4, rlw, rcw, ID_CB_MIPS, ui.font_regular);
                make_labeled_combo(hwnd, hinst, "Shadow Quality:", rx, y0 + p * 5, rlw, rcw, ID_CB_SHADOWS, ui.font_regular);
                make_labeled_combo(hwnd, hinst, "Global Illum.:", rx, y0 + p * 6, rlw, rcw, ID_CB_GI, ui.font_regular);
                make_labeled_combo(hwnd, hinst, "Input Mode:", rx, y0 + p * 7, rlw, rcw, ID_CB_CONTROLS, ui.font_regular);
                make_labeled_combo(hwnd, hinst, "Shader Startup:", rx, y0 + p * 8, rlw, rcw, ID_CB_HOLD, ui.font_regular);
                make_labeled_combo(hwnd, hinst, "CPU Affinity:", rx, y0 + p * 9, rlw, rcw, ID_CB_CPUCORES, ui.font_regular);
                make_labeled_combo(hwnd, hinst, "Rec. Threads:", rx, y0 + p * 10, rlw, rcw, ID_CB_RECTHREADS, ui.font_regular);

                // Game folder path
                make_child(
                    hwnd, hinst, "STATIC", "Game Folder (contains game_scarlett_master.exe):",
                    SS_NOPREFIX, 0, 16, 494, 420, 18, 0, ui.font_bold,
                );
                make_child(
                    hwnd, hinst, "EDIT", "",
                    WS_TABSTOP | WS_BORDER | ES_AUTOHSCROLL, WS_EX_CLIENTEDGE,
                    16, 514, 742, 25, ID_EDIT_GAMEDIR, ui.font_regular,
                );
                make_child(
                    hwnd, hinst, "BUTTON", "Browse...",
                    WS_TABSTOP | BS_PUSHBUTTON, 0,
                    766, 513, 100, 27, ID_BTN_BROWSE_GAME, ui.font_regular,
                );

                // Status bar
                make_child(
                    hwnd, hinst, "STATIC", "",
                    SS_NOPREFIX, 0, 16, 548, 850, 18, ID_LBL_STATUS, ui.font_regular,
                );

                // Bottom bar left: Benchmark Mode + Disable safeguards
                make_child(
                    hwnd, hinst, "BUTTON", "Benchmark Mode (4K Output Test)",
                    WS_TABSTOP | BS_AUTOCHECKBOX, 0,
                    16, 579, 238, 24, ID_CHK_4K_TEST, ui.font_bold,
                );
                make_child(
                    hwnd, hinst, "BUTTON", "Disable safeguards (unlock all)",
                    WS_TABSTOP | BS_AUTOCHECKBOX, 0,
                    260, 579, 212, 24, ID_CHK_UNSAFE, ui.font_regular,
                );

                if ui.hw.gpu.vendor.is_nvidia() {
                    make_child(
                        hwnd, hinst, "BUTTON", "Set NVIDIA 2 GB Heap",
                        WS_TABSTOP | BS_PUSHBUTTON, 0,
                        16, 606, 184, 26, ID_BTN_NVHEAP, ui.font_bold,
                    );
                }

                // Bottom bar right: Apply / Cancel (hidden when clean) + Launch Game + Close
                let h_apply = make_child(
                    hwnd, hinst, "BUTTON", "Apply",
                    WS_TABSTOP | BS_PUSHBUTTON, 0,
                    486, 574, 84, 34, ID_BTN_APPLY, ui.font_bold,
                );
                let h_cancel = make_child(
                    hwnd, hinst, "BUTTON", "Cancel",
                    WS_TABSTOP | BS_PUSHBUTTON, 0,
                    576, 574, 84, 34, ID_BTN_CANCEL, ui.font_regular,
                );
                ShowWindow(h_apply, SW_HIDE);
                ShowWindow(h_cancel, SW_HIDE);

                make_child(
                    hwnd, hinst, "BUTTON", "Launch Game",
                    WS_TABSTOP | BS_DEFPUSHBUTTON, 0,
                    668, 574, 114, 34, ID_BTN_LAUNCH, ui.font_bold,
                );
                make_child(
                    hwnd, hinst, "BUTTON", "Close",
                    WS_TABSTOP | BS_PUSHBUTTON, 0,
                    788, 574, 78, 34, ID_BTN_CLOSE, ui.font_regular,
                );

                render_ui_from_state(hwnd, ui);
            }
            0
        }
        WM_MEASUREITEM => {
            let Some(ui) = UI.get() else { return 0 };
            if l_param != 0 {
                let mis = unsafe { &mut *(l_param as *mut MeasureItemStruct) };
                if mis.ctl_type == ODT_COMBOBOX {
                    mis.item_height = sc(18, ui.scale).max(16) as u32;
                    return 1;
                }
            }
            0
        }
        WM_DRAWITEM => {
            let Some(ui) = UI.get() else { return 0 };
            if l_param != 0 {
                let dis = unsafe { &*(l_param as *const DrawItemStruct) };
                if dis.ctl_type == ODT_COMBOBOX {
                    return unsafe { draw_combo_item(dis, ui) };
                }
            }
            0
        }
        WM_CTLCOLOREDIT => {
            let Some(ui) = UI.get() else { return 0 };
            let id = unsafe { GetDlgCtrlID(l_param as Hwnd) };
            let is_dirty = dirty_bit(id)
                .is_some_and(|b| (ui.dirty_mask.load(Ordering::Relaxed) & (1u64 << b)) != 0);
            if is_dirty {
                unsafe {
                    let hdc = w_param as *mut c_void;
                    SetBkMode(hdc, OPAQUE);
                    SetBkColor(hdc, COLOR_DIRTY_BG);
                    SetTextColor(hdc, COLOR_DIRTY_TEXT);
                    return ui.brush_dirty as Lresult;
                }
            }
            unsafe { DefWindowProcW(hwnd, msg, w_param, l_param) }
        }
        WM_CTLCOLORSTATIC | WM_CTLCOLORBTN => {
            let Some(ui) = UI.get() else { return 0 };
            let id = unsafe { GetDlgCtrlID(l_param as Hwnd) };
            let is_dirty = dirty_bit(id)
                .is_some_and(|b| (ui.dirty_mask.load(Ordering::Relaxed) & (1u64 << b)) != 0);
            unsafe {
                let hdc = w_param as *mut c_void;
                if is_dirty {
                    SetBkMode(hdc, OPAQUE);
                    SetBkColor(hdc, COLOR_DIRTY_BG);
                    ui.brush_dirty as Lresult
                } else {
                    SetBkMode(hdc, TRANSPARENT);
                    GetSysColorBrush(COLOR_BTNFACE) as Lresult
                }
            }
        }
        WM_COMMAND => {
            if SYNCING.load(Ordering::SeqCst) {
                return 0;
            }
            let id = (w_param & 0xFFFF) as i32;
            let notify = ((w_param >> 16) & 0xFFFF) as u32;
            let Some(ui) = UI.get() else { return 0 };

            if notify == CBN_SELCHANGE {
                let caps = caps_from_hw(&ui.hw);
                let changed = {
                    let mut st = ui.state.lock().unwrap_or_else(|e| e.into_inner());
                    let Some(val) = read_combo_from_state(hwnd, &st.combo_items, id) else {
                        return 0;
                    };
                    if matches!(id, ID_CB_RAM_TIER | ID_CB_VRAM_TIER | ID_CB_RES) {
                        match id {
                            ID_CB_RAM_TIER => st.current.ram_tier = val,
                            ID_CB_VRAM_TIER => st.current.vram_tier = val,
                            ID_CB_RES => st.current.resolution = val,
                            _ => {}
                        }
                        let ram = safeguards::RamTier::from_key(&st.current.ram_tier)
                            .unwrap_or_else(|| safeguards::RamTier::detect(caps.os_ram_mb));
                        let vram = safeguards::VramTier::from_key(&st.current.vram_tier)
                            .unwrap_or_else(|| safeguards::VramTier::detect(caps.is_uma, caps.dedicated_mb, caps.total_uma_mb));
                        let req_res = if id == ID_CB_VRAM_TIER && !st.current.disable_safeguards {
                            clamp_resolution_for_vram(&caps, vram, &st.current.resolution, true)
                        } else {
                            st.current.resolution.clone()
                        };
                        let cascaded = preset_defaults_for(
                            &ui.hw,
                            &caps,
                            ram,
                            vram,
                            &req_res,
                            st.current.disable_safeguards,
                            st.current.benchmark_mode,
                            st.current.game_dir.clone(),
                        );
                        st.current = cascaded;
                    } else {
                        apply_field_change(&mut st.current, id, val);
                    }
                    true
                };
                if changed {
                    render_ui_from_state(hwnd, ui);
                }
                return 0;
            }

            if id == ID_EDIT_GAMEDIR && notify == EN_CHANGE {
                let text = get_control_text(hwnd, ID_EDIT_GAMEDIR);
                {
                    let mut st = ui.state.lock().unwrap_or_else(|e| e.into_inner());
                    st.current.game_dir = text;
                }
                render_ui_from_state(hwnd, ui);
                return 0;
            }

            if notify != 0 {
                return 0;
            }

            match id {
                ID_CHK_4K_TEST => {
                    let checked = is_checked(hwnd, ID_CHK_4K_TEST);
                    {
                        let mut st = ui.state.lock().unwrap_or_else(|e| e.into_inner());
                        if checked {
                            if !st.current.benchmark_mode {
                                st.pre_benchmark = Some(BenchmarkRestore::from_values(&st.current));
                            }
                            st.current.benchmark_mode = true;
                        } else {
                            st.current.benchmark_mode = false;
                            if let Some(prev) = st.pre_benchmark.take() {
                                prev.apply_to(&mut st.current);
                            }
                        }
                    }
                    render_ui_from_state(hwnd, ui);
                }
                ID_CHK_UNSAFE => {
                    let checked = is_checked(hwnd, ID_CHK_UNSAFE);
                    {
                        let mut st = ui.state.lock().unwrap_or_else(|e| e.into_inner());
                        st.current.disable_safeguards = checked;
                    }
                    render_ui_from_state(hwnd, ui);
                }
                ID_BTN_BROWSE_GAME => {
                    if let Some(p) = browse_folder(hwnd, "Select folder containing game_scarlett_master.exe") {
                        let s = p.to_string_lossy().into_owned();
                        {
                            let mut st = ui.state.lock().unwrap_or_else(|e| e.into_inner());
                            st.current.game_dir = s;
                        }
                        render_ui_from_state(hwnd, ui);
                    }
                }
                ID_BTN_NVHEAP => match launch_nv_profile_uac(&ui.root) {
                    Ok(()) => set_control_text(
                        hwnd,
                        ID_LBL_STATUS,
                        "Requested Admin UAC for NVIDIA 2 GB shader heap profile (nv-profile --mb 2048).",
                    ),
                    Err(e) => {
                        let m = to_wide(&e);
                        let t = to_wide("TEQUILA Game Setup");
                        unsafe { MessageBoxW(hwnd, m.as_ptr(), t.as_ptr(), MB_OK | MB_ICONERROR); }
                    }
                },
                ID_BTN_APPLY => {
                    let vals = {
                        let st = ui.state.lock().unwrap_or_else(|e| e.into_inner());
                        st.current.clone()
                    };
                    match save_values_to_disk(&ui.root, &ui.hw, ui.recommended, &vals) {
                        Ok(()) => {
                            {
                                let mut st = ui.state.lock().unwrap_or_else(|e| e.into_inner());
                                st.committed = st.current.clone();
                                st.pre_benchmark = None;
                                st.status_override = Some(
                                    "Applied and saved to runner\\options.ini and settings.ini.".to_owned(),
                                );
                            }
                            render_ui_from_state(hwnd, ui);
                            unsafe {
                                for tid in ALL_TRACKED_IDS {
                                    let h = GetDlgItem(hwnd, tid);
                                    if !h.is_null() {
                                        InvalidateRect(h, null(), 1);
                                    }
                                }
                            }
                        }
                        Err(e) => {
                            let m = to_wide(&e);
                            let t = to_wide("TEQUILA Game Setup Error");
                            unsafe { MessageBoxW(hwnd, m.as_ptr(), t.as_ptr(), MB_OK | MB_ICONERROR); }
                        }
                    }
                }
                ID_BTN_CANCEL => {
                    {
                        let mut st = ui.state.lock().unwrap_or_else(|e| e.into_inner());
                        st.current = st.committed.clone();
                        st.pre_benchmark = None;
                        st.status_override = Some("Changes discarded.".to_owned());
                    }
                    render_ui_from_state(hwnd, ui);
                    unsafe {
                        for tid in ALL_TRACKED_IDS {
                            let h = GetDlgItem(hwnd, tid);
                            if !h.is_null() {
                                InvalidateRect(h, null(), 1);
                            }
                        }
                    }
                }
                ID_BTN_LAUNCH => {
                    if ui.dirty_mask.load(Ordering::Relaxed) != 0 {
                        return 0;
                    }
                    let launcher = ui.root.join("launch.exe");
                    if !launcher.is_file() {
                        let m = to_wide(&format!("launch.exe was not found at:\n{}", launcher.display()));
                        let t = to_wide("TEQUILA Game Setup");
                        unsafe { MessageBoxW(hwnd, m.as_ptr(), t.as_ptr(), MB_OK | MB_ICONERROR); }
                        return 0;
                    }
                    match Command::new(&launcher).current_dir(&ui.root).spawn() {
                        Ok(_) => unsafe {
                            DestroyWindow(hwnd);
                        },
                        Err(e) => {
                            let m = to_wide(&format!("Failed to start launch.exe: {e}"));
                            let t = to_wide("TEQUILA Game Setup Error");
                            unsafe { MessageBoxW(hwnd, m.as_ptr(), t.as_ptr(), MB_OK | MB_ICONERROR); }
                        }
                    }
                }
                ID_BTN_CLOSE => unsafe {
                    DestroyWindow(hwnd);
                },
                _ => {}
            }
            0
        }
        WM_DESTROY => unsafe {
            if let Some(ui) = UI.get() && !ui.brush_dirty.is_null() {
                DeleteObject(ui.brush_dirty);
            }
            PostQuitMessage(0);
            0
        },
        _ => unsafe { DefWindowProcW(hwnd, msg, w_param, l_param) },
    }
}

fn run_gui(hw: hw_detect::HardwareReport, root: PathBuf) -> i32 {
    let recommended = preset_from_tier(hw.tier);
    let dpi = enable_dpi_awareness();
    let (initial, auto_applied, init_err) = load_or_init_from_disk(&root, &hw, recommended);
    let status_override = if let Some(e) = init_err {
        Some(format!("Warning: could not auto-write recommended preset: {e}"))
    } else if auto_applied {
        Some("Auto-applied recommended preset for your hardware.".to_owned())
    } else {
        None
    };

    unsafe {
        let _ = CoInitializeEx(null_mut(), COINIT_APARTMENTTHREADED);
        let base_w = 880;
        let base_h = if hw.gpu.vendor.is_nvidia() { 640 } else { 616 };
        let mut wa = Rect::default();
        let (work_left, work_top, work_w, work_h) =
            if SystemParametersInfoW(SPI_GETWORKAREA, 0, (&raw mut wa).cast(), 0) != 0 {
                (wa.left, wa.top, (wa.right - wa.left).max(480), (wa.bottom - wa.top).max(400))
            } else {
                (0, 0, GetSystemMetrics(0).max(640), GetSystemMetrics(1).max(480))
            };
        let dpi_scale = (dpi as f32 / 96.0).clamp(1.0, 3.0);
        let scale = dpi_scale
            .min((work_w - 32).max(480) as f32 / (base_w + 24) as f32)
            .min((work_h - 32).max(400) as f32 / (base_h + 52) as f32)
            .clamp(0.65, 3.0);

        let face = to_wide("Segoe UI");
        let fh = -(13.0 * scale).round() as i32;
        let th = -(18.0 * scale).round() as i32;
        let font_regular = CreateFontW(fh, 0, 0, 0, 400, 0, 0, 0, 1, 0, 0, 5, 0, face.as_ptr());
        let font_bold = CreateFontW(fh, 0, 0, 0, 600, 0, 0, 0, 1, 0, 0, 5, 0, face.as_ptr());
        let font_title = CreateFontW(th, 0, 0, 0, 700, 0, 0, 0, 1, 0, 0, 5, 0, face.as_ptr());
        let brush_dirty = CreateSolidBrush(COLOR_DIRTY_BG);

        let _ = UI.set(UiState {
            hw,
            recommended,
            root,
            font_regular,
            font_bold,
            font_title,
            brush_dirty,
            dirty_mask: AtomicU64::new(0),
            scale,
            state: Mutex::new(AppState {
                committed: initial.clone(),
                current: initial,
                combo_items: HashMap::new(),
                pre_benchmark: None,
                status_override,
            }),
        });

        let hinst = GetModuleHandleW(null());
        let class_name = to_wide("TEQUILA_GAMESETUP_WND");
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

        let title = to_wide("TEQUILA v3.4.1 — Game Setup");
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
            CoUninitialize();
            return 1;
        }
        ShowWindow(hwnd, SW_SHOW);
        UpdateWindow(hwnd);

        let mut msg: Msg = std::mem::zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        CoUninitialize();
        0
    }
}

fn attach_cli_console() {
    unsafe {
        let _ = AttachConsole(ATTACH_PARENT_PROCESS);
    }
}

#[cfg(not(test))]
fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let hw = hw_detect::detect_hardware();
    let recommended = preset_from_tier(hw.tier);
    let root = resolve_root();

    if args.is_empty() {
        std::process::exit(run_gui(hw, root));
    }

    attach_cli_console();
    let mut i = 0usize;
    while i < args.len() {
        match args[i].as_str() {
            "--probe" => {
                println!("{}", hw.summary_line);
                println!("{}", hw.cpu_line);
                println!("Tier: {}", hw.tier.label());
                println!(
                    "Vendor: {} | DXR 1.1: {} | Enhanced Barriers: {}",
                    hw.gpu.vendor.arch_label(),
                    hw.gpu.dxr_11,
                    hw.gpu.enhanced_barriers
                );
                println!("Recommended: {}", recommended.label());
                if let Some(w) = &hw.warning_line {
                    println!("WARNING: {w}");
                }
                std::process::exit(0);
            }
            "--apply-preset" => {
                i += 1;
                let Some(val) = args.get(i) else {
                    eprintln!("Error: --apply-preset requires a preset name (auto, uma-auto, 6gb, 8gb, 8gb-quality, 12gb, 16gb, 4k)");
                    std::process::exit(2);
                };
                let Some(p) = PresetId::parse_cli(val, recommended) else {
                    eprintln!("Error: unknown preset '{val}'");
                    std::process::exit(2);
                };
                match apply_preset_to_disk(&root, p, &hw) {
                    Ok(()) => {
                        println!("Applied preset: {}", p.label());
                        std::process::exit(0);
                    }
                    Err(e) => {
                        eprintln!("Error: {e}");
                        std::process::exit(1);
                    }
                }
            }
            "--help" | "-h" => {
                println!("GameSetup.exe v3.4.1 — Pre-Launch Game & Memory Configurator for TEQUILA");
                println!("Run with no arguments to open the GUI.");
                println!("CLI flags:");
                println!("  --probe                  Print detected GPU/CPU tier & recommended preset");
                println!("  --apply-preset <preset>  Apply auto|uma-auto|6gb|8gb|8gb-quality|12gb|16gb|4k");
                std::process::exit(0);
            }
            other => {
                eprintln!("Unknown option '{other}'. Use --help.");
                std::process::exit(2);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_hw_amd_uma() -> hw_detect::HardwareReport {
        hw_detect::HardwareReport {
            gpu: hw_detect::GpuInfo {
                name: "Test UMA GPU".to_owned(),
                vendor_id: 0x1002,
                device_id: 0x1586,
                vendor: hw_detect::GpuVendor::Amd(hw_detect::AmdGen::Rdna35),
                dedicated_mb: 16_206,
                shared_mb: 8_000,
                wddm_budget_mb: 23_450,
                is_uma: true,
                cache_coherent_uma: false,
                dxr_11: true,
                enhanced_barriers: true,
            },
            cpu: hw_detect::CpuInfo {
                vendor: "AuthenticAMD".to_owned(),
                brand: "Test Zen 5 12C".to_owned(),
                physical_cores: 12,
                logical_threads: 24,
                p_core_count: 12,
                is_hybrid_pe: false,
                l3_group_count: 2,
                is_asymmetric_x3d: false,
            },
            cpu_tuning: hw_detect::CpuTuning {
                cpu_cores: "fast",
                recording_threads: "default",
                compile_threads: "default",
            },
            os_ram_mb: 32_768,
            total_uma_mb: 32_768,
            tier: hw_detect::MemoryTier::UmaAuto32GbPlus,
            summary_line: String::new(),
            cpu_line: String::new(),
            advice_line: String::new(),
            warning_line: None,
        }
    }

    #[test]
    fn resolution_nicknames_and_safeguard_filtering() {
        let caps = safeguards::HardwareCaps {
            is_uma: false,
            dedicated_mb: 8_192,
            wddm_budget_mb: 7_400,
            os_ram_mb: 16_384,
            total_uma_mb: 0,
            is_nvidia_rtx: true,
            is_amd: false,
            is_rdna4: false,
            is_intel: false,
        };
        let safe_8gb = allowed_res_items(&caps, safeguards::VramTier::Gb8, true, false);
        assert!(safe_8gb.iter().any(|(v, l)| v == "1280x720" && l.contains("HD Ready")));
        assert!(safe_8gb.iter().any(|(v, l)| v == "1920x1080" && l.contains("Full HD")));
        assert!(!safe_8gb.iter().any(|(v, _)| v == "2560x1440"));
        assert!(!safe_8gb.iter().any(|(v, _)| v == "3840x2160"));

        let unlocked = allowed_res_items(&caps, safeguards::VramTier::Gb8, false, false);
        assert_eq!(unlocked.len(), CHOICES_RESOLUTION.len());
        assert!(unlocked.iter().any(|(v, l)| v == "2560x1440" && l.contains("(2K)")));
        assert!(unlocked.iter().any(|(v, l)| v == "3840x2160" && l.contains("(4K)")));
    }

    #[test]
    fn sub_dropdown_change_never_mutates_resolution() {
        let hw = test_hw_amd_uma();
        let caps = caps_from_hw(&hw);
        let mut vals = preset_defaults_for(
            &hw,
            &caps,
            safeguards::RamTier::Gb32Plus,
            safeguards::VramTier::UmaAuto,
            "3440x1440",
            false,
            false,
            String::new(),
        );
        // 3440x1440 has ResolutionTier::P2160, allowed on 32 GB UMA Auto.
        assert_eq!(vals.resolution, "3440x1440");

        apply_field_change(&mut vals, ID_CB_UPSCALER, "xess".to_owned());
        reconcile_constraints(&caps, &mut vals);
        assert_eq!(vals.resolution, "3440x1440");
        assert_eq!(vals.upscaler, "xess");

        apply_field_change(&mut vals, ID_CB_FG, "2x".to_owned());
        reconcile_constraints(&caps, &mut vals);
        assert_eq!(vals.resolution, "3440x1440");
        assert_eq!(vals.frame_generation, "2x");

        apply_field_change(&mut vals, ID_CB_UPSCALER, "off".to_owned());
        reconcile_constraints(&caps, &mut vals);
        assert_eq!(vals.resolution, "3440x1440");
        assert_eq!(vals.frame_generation, "off");
    }

    #[test]
    fn top_preset_cascade_updates_all_sub_dropdowns_with_valid_texture_detail() {
        let hw = test_hw_amd_uma();
        let caps = caps_from_hw(&hw);
        let vals_6gb = preset_defaults_for(
            &hw,
            &caps,
            safeguards::RamTier::Gb8,
            safeguards::VramTier::Gb6,
            "1920x1080",
            false,
            false,
            "D:\\Game".to_owned(),
        );
        assert_eq!(vals_6gb.texture_detail, "1 level down");
        assert_eq!(vals_6gb.console, "series-s");
        assert_eq!(vals_6gb.shadows, "low");
        assert_eq!(vals_6gb.upscaler_mode, "performance");
        assert_eq!(vals_6gb.game_dir, "D:\\Game");
        assert_eq!(normalize_texture_detail("-1"), "1 level down");
        assert_eq!(normalize_texture_detail("-2"), "2 levels down");
    }

    #[test]
    fn benchmark_mode_locks_and_restores_prior_values() {
        let hw = test_hw_amd_uma();
        let caps = caps_from_hw(&hw);
        let mut vals = preset_defaults_for(
            &hw,
            &caps,
            safeguards::RamTier::Gb32Plus,
            safeguards::VramTier::UmaAuto,
            "2560x1440",
            false,
            false,
            String::new(),
        );
        vals.upscaler = "xess".to_owned();
        vals.upscaler_mode = "balanced".to_owned();
        vals.frame_generation = "2x".to_owned();
        vals.fps_cap = "40".to_owned();
        vals.motion_blur = "off".to_owned();
        vals.shadows = "medium".to_owned();

        let snap = BenchmarkRestore::from_values(&vals);
        vals.benchmark_mode = true;
        reconcile_constraints(&caps, &mut vals);
        assert_eq!(vals.resolution, "3840x2160");
        assert_eq!(vals.upscaler_mode, "quality");
        assert_eq!(vals.frame_generation, "off");
        assert_eq!(vals.console, "series-x");
        assert_eq!(vals.shadows, "default");
        assert_eq!(vals.gi, "medium");
        assert_eq!(vals.texture_detail, "full");
        assert_eq!(vals.motion_blur, "default");
        assert_eq!(vals.fps_cap, "60");
        assert_eq!(vals.upscaler, "xess"); // upscaler brand stays selectable

        vals.benchmark_mode = false;
        snap.apply_to(&mut vals);
        reconcile_constraints(&caps, &mut vals);
        assert_eq!(vals.resolution, "2560x1440");
        assert_eq!(vals.upscaler_mode, "balanced");
        assert_eq!(vals.frame_generation, "2x");
        assert_eq!(vals.fps_cap, "40");
        assert_eq!(vals.motion_blur, "off");
        assert_eq!(vals.shadows, "medium");
    }

    #[test]
    fn dirty_mask_sets_and_clears_on_revert() {
        let hw = test_hw_amd_uma();
        let caps = caps_from_hw(&hw);
        let committed = preset_defaults_for(
            &hw,
            &caps,
            safeguards::RamTier::Gb32Plus,
            safeguards::VramTier::UmaAuto,
            "2560x1440",
            false,
            false,
            String::new(),
        );
        let mut current = committed.clone();
        assert_eq!(compute_dirty_mask(&committed, &current), 0);

        current.texture_filtering = "16x".to_owned();
        let mask = compute_dirty_mask(&committed, &current);
        assert_eq!(mask, 1u64 << dirty_bit(ID_CB_TEXFILTER).unwrap());

        current.texture_filtering = committed.texture_filtering.clone();
        assert_eq!(compute_dirty_mask(&committed, &current), 0);
    }
}
