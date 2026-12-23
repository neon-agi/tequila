#![windows_subsystem = "windows"]

//! GameSetup.exe — Native zero-dependency pre-launch game & runtime options configurator
//! for TEQUILA v3.2.0 (supports NVIDIA, AMD, Intel & Strix Halo Direct-UMA GPUs).

#[path = "../tools/hw_detect.rs"]
mod hw_detect;
#[path = "../tools/safeguards.rs"]
mod safeguards;

use std::sync::atomic::{AtomicBool, Ordering};

use std::collections::HashMap;
use std::env;
use std::ffi::{OsStr, OsString, c_void};
use std::fs;
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::path::{Path, PathBuf};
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
const SS_NOPREFIX: u32 = 0x0080;
const CBS_DROPDOWNLIST: u32 = 0x0003;
const CB_ADDSTRING: u32 = 0x0143;
const CB_RESETCONTENT: u32 = 0x014B;
const CB_SETCURSEL: u32 = 0x014E;
const CB_GETCURSEL: u32 = 0x0147;
const CBN_SELCHANGE: u32 = 1;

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
const MB_ICONERROR: u32 = 0x0000_0010;
const MB_ICONINFORMATION: u32 = 0x0000_0040;

const BIF_RETURNONLYFSDIRS: u32 = 0x0000_0001;
const BIF_NEWDIALOGSTYLE: u32 = 0x0000_0040;
const MAX_PATH: usize = 260;
const SPI_GETWORKAREA: u32 = 0x0030;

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
// Hardware & GPU Memory Tier Detection (4 GB / 6 GB / 8 GB / 12 GB / 16 GB or more)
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
    const ALL: [PresetId; 7] = [
        PresetId::Entry6Gb,
        PresetId::Balanced8Gb,
        PresetId::Quality8Gb,
        PresetId::Performance12Gb,
        PresetId::Quality16Gb,
        PresetId::Quality4K,
        PresetId::UmaAuto,
    ];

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

    fn index(self) -> usize {
        Self::ALL.iter().position(|&p| p == self).unwrap_or(0)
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
                // Drop duplicate occurrences of updated keys so trailing duplicates never override.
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
                // DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2 = -4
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
    ChoiceMap { value: "3840x2160", label: "3840 x 2160 (4K UHD)" },
    ChoiceMap { value: "3440x1440", label: "3440 x 1440 (Ultrawide QHD)" },
    ChoiceMap { value: "2560x1440", label: "2560 x 1440 (1440p QHD)" },
    ChoiceMap { value: "1920x1080", label: "1920 x 1080 (1080p FHD)" },
    ChoiceMap { value: "1664x936", label: "1664 x 936 (936p Series S)" },
    ChoiceMap { value: "1280x720", label: "1280 x 720 (720p HD)" },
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

const CHOICES_FRAME_GENERATOR: &[ChoiceMap] = &[
    ChoiceMap { value: "auto", label: "Auto (DLSS-G RTX 40/50, else FSR)" },
    ChoiceMap { value: "dlss", label: "NVIDIA DLSS-G (RTX 40 / 50)" },
    ChoiceMap { value: "fsr", label: "AMD FSR 3.1 FG (All GPUs)" },
    ChoiceMap { value: "xess", label: "Intel XeSS FG (runner\\bin\\xess)" },
];

const CHOICES_LOW_LATENCY: &[ChoiceMap] = &[
    ChoiceMap { value: "off", label: "Off (Default)" },
    ChoiceMap { value: "on", label: "NVIDIA Reflex On" },
    ChoiceMap { value: "boost", label: "NVIDIA Reflex + Boost" },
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

// ============================================================================
// Native Win32 GUI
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
const ID_BTN_SAVE_LAUNCH: i32 = 240;
const ID_BTN_SAVE: i32 = 241;
const ID_BTN_CLOSE: i32 = 242;

struct UiState {
    hw: hw_detect::HardwareReport,
    recommended: PresetId,
    root: PathBuf,
    font_regular: Hfont,
    font_bold: Hfont,
    font_title: Hfont,
    scale: f32,
}

static UI: OnceLock<UiState> = OnceLock::new();
static SYNCING: AtomicBool = AtomicBool::new(false);
unsafe impl Sync for UiState {}
unsafe impl Send for UiState {}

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

fn is_checked(hwnd: Hwnd, id: i32) -> bool {
    unsafe {
        let h = GetDlgItem(hwnd, id);
        !h.is_null() && SendMessageW(h, BM_GETCHECK, 0, 0) == BST_CHECKED as isize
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

fn set_enabled(hwnd: Hwnd, id: i32, on: bool) {
    unsafe {
        let h = GetDlgItem(hwnd, id);
        if !h.is_null() {
            EnableWindow(h, if on { 1 } else { 0 });
        }
    }
}

fn repopulate_combo(hwnd: Hwnd, id: i32, items: &[(String, String)], preferred: &str) -> String {
    unsafe {
        let cb = GetDlgItem(hwnd, id);
        if cb.is_null() {
            return preferred.to_owned();
        }
        SendMessageW(cb, CB_RESETCONTENT, 0, 0);
        let mut sel = 0usize;
        for (i, (val, label)) in items.iter().enumerate() {
            let w = to_wide(label);
            SendMessageW(cb, CB_ADDSTRING, 0, w.as_ptr() as Lparam);
            if val.eq_ignore_ascii_case(preferred) {
                sel = i;
            }
        }
        if !items.is_empty() {
            SendMessageW(cb, CB_SETCURSEL, sel, 0);
            items[sel].0.clone()
        } else {
            String::new()
        }
    }
}

fn read_combo_val_from(hwnd: Hwnd, id: i32, items: &[(String, String)]) -> String {
    let sel = unsafe {
        let cb = GetDlgItem(hwnd, id);
        if cb.is_null() { 0 } else { SendMessageW(cb, CB_GETCURSEL, 0, 0).max(0) as usize }
    };
    items.get(sel).or_else(|| items.first()).map(|(v, _)| v.clone()).unwrap_or_default()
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
    four_k_test: bool,
) -> Vec<(String, String)> {
    if four_k_test {
        return vec![("3840x2160".to_owned(), "3840 x 2160 (4K Output Test)".to_owned())];
    }
    safeguards::ResolutionTier::ALL
        .iter()
        .copied()
        .filter(|r| safeguards::is_resolution_allowed(caps, vram, *r, safeguards_on, false))
        .map(|r| (r.resolution_str().to_owned(), r.label().to_owned()))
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

fn sync_ui_constraints(hwnd: Hwnd, ui: &UiState, pref_ram: Option<&str>, pref_vram: Option<&str>, pref_res: Option<&str>) {
    if SYNCING.swap(true, Ordering::SeqCst) {
        return;
    }
    let caps = caps_from_hw(&ui.hw);
    let safeguards_on = !is_checked(hwnd, ID_CHK_UNSAFE);
    let four_k_test = is_checked(hwnd, ID_CHK_4K_TEST);

    let ram_items = allowed_ram_items(&caps, safeguards_on);
    let cur_ram = pref_ram.map(str::to_owned).unwrap_or_else(|| {
        read_combo_val_from(hwnd, ID_CB_RAM_TIER, &allowed_ram_items(&caps, false))
    });
    let chosen_ram_key = repopulate_combo(hwnd, ID_CB_RAM_TIER, &ram_items, &cur_ram);
    let ram_tier = safeguards::RamTier::from_key(&chosen_ram_key)
        .unwrap_or_else(|| safeguards::RamTier::detect(caps.os_ram_mb));

    let vram_items = allowed_vram_items(&caps, safeguards_on);
    let cur_vram = pref_vram.map(str::to_owned).unwrap_or_else(|| {
        read_combo_val_from(hwnd, ID_CB_VRAM_TIER, &allowed_vram_items(&caps, false))
    });
    let chosen_vram_key = repopulate_combo(hwnd, ID_CB_VRAM_TIER, &vram_items, &cur_vram);
    let vram_tier = safeguards::VramTier::from_key(&chosen_vram_key)
        .unwrap_or_else(|| safeguards::VramTier::detect(caps.is_uma, caps.dedicated_mb, caps.total_uma_mb));

    let res_items = allowed_res_items(&caps, vram_tier, safeguards_on, four_k_test);
    let cur_res = pref_res.map(str::to_owned).unwrap_or_else(|| {
        read_choice(hwnd, ID_CB_RES, CHOICES_RESOLUTION).to_owned()
    });
    let chosen_res_str = repopulate_combo(hwnd, ID_CB_RES, &res_items, &cur_res);
    set_enabled(hwnd, ID_CB_RES, !four_k_test);
    let res_tier = safeguards::ResolutionTier::parse_resolution(&chosen_res_str)
        .unwrap_or(safeguards::ResolutionTier::P1080);

    let plan = safeguards::derive_plan(&caps, ram_tier, vram_tier, res_tier, four_k_test);

    // Filter vendor-compatible upscaler/FSR/FG/latency options.
    let up_items = allowed_upscaler_items(&caps);
    let cur_up = read_combo_val_from(hwnd, ID_CB_UPSCALER, &up_items);
    let chosen_up = repopulate_combo(hwnd, ID_CB_UPSCALER, &up_items, &cur_up);

    let fsr_items = allowed_fsr_items(&caps);
    let cur_fsr = read_combo_val_from(hwnd, ID_CB_FSRVER, &fsr_items);
    let _ = repopulate_combo(hwnd, ID_CB_FSRVER, &fsr_items, &cur_fsr);
    set_enabled(hwnd, ID_CB_FSRVER, chosen_up == "fsr" || chosen_up == "default");

    let lat_items = allowed_latency_items(&caps);
    let cur_lat = read_combo_val_from(hwnd, ID_CB_LATENCY, &lat_items);
    let _ = repopulate_combo(hwnd, ID_CB_LATENCY, &lat_items, &cur_lat);
    set_enabled(hwnd, ID_CB_LATENCY, safeguards::reflex_supported(&caps));

    let fggen_items = allowed_fggen_items(&caps);
    let cur_fggen = read_combo_val_from(hwnd, ID_CB_FGGEN, &fggen_items);
    let _ = repopulate_combo(hwnd, ID_CB_FGGEN, &fggen_items, &cur_fggen);

    let fg_ok = !four_k_test && safeguards::fg_supported(&caps, &chosen_up);
    if !fg_ok {
        select_choice(hwnd, ID_CB_FG, CHOICES_FRAME_GEN, "off", 0);
    }
    set_enabled(hwnd, ID_CB_FG, fg_ok);
    set_enabled(hwnd, ID_CB_FGGEN, fg_ok);

    if four_k_test {
        select_choice(hwnd, ID_CB_UPMODE, CHOICES_UPSCALER_MODE, "quality", 2);
        set_enabled(hwnd, ID_CB_UPMODE, false);
    } else {
        set_enabled(hwnd, ID_CB_UPMODE, chosen_up != "off");
    }

    // Advanced memory controls are auto-derived and read-only when safeguards are ON.
    if safeguards_on {
        let cb_val = if plan.uma_mode == "on" {
            "uma-auto".to_owned()
        } else if plan.card_budget_mb == 0 {
            "default".to_owned()
        } else {
            plan.card_budget_mb.to_string()
        };
        let mut cb_items: Vec<(String, String)> = CHOICES_CARD_BUDGET
            .iter()
            .map(|c| (c.value.to_owned(), c.label.to_owned()))
            .collect();
        if !cb_items.iter().any(|(v, _)| v == &cb_val) && plan.card_budget_mb > 0 {
            cb_items.push((cb_val.clone(), format!("{} MB (Auto WDDM)", plan.card_budget_mb)));
        }
        let _ = repopulate_combo(hwnd, ID_CB_CARDBUDGET, &cb_items, &cb_val);
        select_choice(hwnd, ID_CB_CONSOLE, CHOICES_CONSOLE, plan.console, 0);
        let sb_val = if plan.stream_budget_mb == 0 {
            "default".to_owned()
        } else {
            plan.stream_budget_mb.to_string()
        };
        let mut sb_items: Vec<(String, String)> = CHOICES_STREAM_BUDGET
            .iter()
            .map(|c| (c.value.to_owned(), c.label.to_owned()))
            .collect();
        if !sb_items.iter().any(|(v, _)| v == &sb_val) && plan.stream_budget_mb > 0 {
            sb_items.push((sb_val.clone(), format!("{} MB (Auto Safe)", plan.stream_budget_mb)));
        }
        let _ = repopulate_combo(hwnd, ID_CB_STREAM, &sb_items, &sb_val);
        let mip_val = if plan.kept_mips_mb == 0 {
            "default".to_owned()
        } else {
            plan.kept_mips_mb.to_string()
        };
        select_choice(hwnd, ID_CB_MIPS, CHOICES_KEPT_MIPS, &mip_val, 0);
        let td_val = match plan.texture_drop { 0 => "full", 1 => "-1", _ => "-2" };
        select_choice(hwnd, ID_CB_TEXDETAIL, CHOICES_TEXTURE_DETAIL, td_val, 0);
    }
    let mem_editable = !safeguards_on;
    for id in [ID_CB_CARDBUDGET, ID_CB_CONSOLE, ID_CB_STREAM, ID_CB_MIPS, ID_CB_TEXDETAIL] {
        set_enabled(hwnd, id, mem_editable);
    }
    set_control_text(
        hwnd,
        ID_GRP_MEMORY,
        if safeguards_on {
            "Advanced Memory Limits (Auto — Safeguards Active)"
        } else {
            "Advanced Memory Limits (Manual Override Active)"
        },
    );

    let budget_lbl = if plan.card_budget_mb == 0 { "auto".to_owned() } else { format!("{} MB", plan.card_budget_mb) };
    let stream_lbl = if plan.stream_budget_mb == 0 { "default".to_owned() } else { format!("{} MB", plan.stream_budget_mb) };
    let status = if !safeguards_on {
        "Safeguards DISABLED — manual override active (you may exceed VRAM/RAM limits).".to_owned()
    } else if four_k_test {
        format!("4K OUTPUT TEST: 3840x2160 Quality (FG off) • WDDM VRAM {budget_lbl} • Stream {stream_lbl}")
    } else {
        format!("Safeguards ON: {} • {} • WDDM VRAM {} • Stream {}", plan.console, plan.resolution.resolution_str(), budget_lbl, stream_lbl)
    };
    set_control_text(hwnd, ID_LBL_STATUS, &status);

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

unsafe fn make_labeled_combo(
    parent: Hwnd,
    hinst: Hinstance,
    label: &str,
    x: i32,
    y: i32,
    label_w: i32,
    combo_w: i32,
    id: i32,
    choices: &[ChoiceMap],
    font: Hfont,
) {
    unsafe {
        make_child(parent, hinst, "STATIC", label, SS_NOPREFIX, 0, x, y + 4, label_w, 20, 0, font);
        let cb = make_child(
            parent,
            hinst,
            "COMBOBOX",
            "",
            WS_TABSTOP | CBS_DROPDOWNLIST | WS_VSCROLL,
            0,
            x + label_w + 4,
            y,
            combo_w,
            220,
            id,
            font,
        );
        for item in choices {
            let w = to_wide(item.label);
            SendMessageW(cb, CB_ADDSTRING, 0, w.as_ptr() as Lparam);
        }
    }
}

fn select_choice(hwnd: Hwnd, id: i32, choices: &[ChoiceMap], current: &str, fallback_idx: usize) {
    let idx = choices
        .iter()
        .position(|c| c.value.eq_ignore_ascii_case(current))
        .unwrap_or(fallback_idx);
    unsafe {
        let cb = GetDlgItem(hwnd, id);
        if !cb.is_null() {
            SendMessageW(cb, CB_SETCURSEL, idx, 0);
        }
    }
}

fn read_choice(hwnd: Hwnd, id: i32, choices: &[ChoiceMap]) -> &'static str {
    let sel = unsafe {
        let cb = GetDlgItem(hwnd, id);
        if cb.is_null() {
            0
        } else {
            let r = SendMessageW(cb, CB_GETCURSEL, 0, 0);
            if r < 0 { 0 } else { r as usize }
        }
    };
    choices.get(sel).map_or(choices[0].value, |c| c.value)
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

fn populate_controls_from_disk(hwnd: Hwnd, root: &Path) {
    let opts = parse_ini(&root.join("runner").join("options.ini"));
    let settings_path = root.join("runner").join("data").join("7952987A").join("settings.ini");
    let settings = if settings_path.is_file() {
        parse_ini(&settings_path)
    } else if let Some(ui) = UI.get()
        && let Some(tpl) = find_preset_file(root, ui.recommended.filename_for_uma(ui.hw.total_uma_mb))
    {
        parse_ini(&tpl)
    } else {
        HashMap::new()
    };

    fn ini_val<'a>(m: &'a HashMap<String, String>, k: &str, def: &'a str) -> &'a str {
        m.get(k).map(String::as_str).unwrap_or(def)
    }

    select_choice(hwnd, ID_CB_RES, CHOICES_RESOLUTION, ini_val(&settings, "resolution", "1920x1080"), 3);
    select_choice(hwnd, ID_CB_UPSCALER, CHOICES_UPSCALER, ini_val(&settings, "upscaler", "fsr"), 1);
    select_choice(hwnd, ID_CB_UPMODE, CHOICES_UPSCALER_MODE, ini_val(&settings, "upscaler_mode", "quality"), 2);
    select_choice(hwnd, ID_CB_FSRVER, CHOICES_FSR_VERSION, ini_val(&opts, "fsr_version", "default"), 0);
    select_choice(hwnd, ID_CB_FG, CHOICES_FRAME_GEN, ini_val(&settings, "frame_generation", "off"), 0);
    let fg_gen_cur = if !matches!(ini_val(&opts, "xess_fg", "off"), "off" | "0" | "") {
        "xess"
    } else {
        ini_val(&settings, "frame_generator", "auto")
    };
    select_choice(hwnd, ID_CB_FGGEN, CHOICES_FRAME_GENERATOR, fg_gen_cur, 0);
    select_choice(hwnd, ID_CB_LATENCY, CHOICES_LOW_LATENCY, ini_val(&settings, "reflex", "off"), 0);
    select_choice(hwnd, ID_CB_FPS, CHOICES_FRAME_RATE, ini_val(&settings, "frame_rate", "60"), 0);
    select_choice(hwnd, ID_CB_MBLUR, CHOICES_MOTION_BLUR, ini_val(&settings, "motion_blur", "default"), 0);

    let card_mode = match (ini_val(&opts, "uma_mode", "default"), ini_val(&opts, "card_budget", "default")) {
        ("on" | "1" | "true" | "auto", "default") => "uma-auto",
        (_, cb) => cb,
    };
    select_choice(hwnd, ID_CB_CARDBUDGET, CHOICES_CARD_BUDGET, card_mode, 1);
    select_choice(hwnd, ID_CB_CONSOLE, CHOICES_CONSOLE, ini_val(&opts, "console", "default"), 0);
    select_choice(hwnd, ID_CB_TEXDETAIL, CHOICES_TEXTURE_DETAIL, ini_val(&settings, "texture_detail", "full"), 0);
    select_choice(hwnd, ID_CB_STREAM, CHOICES_STREAM_BUDGET, ini_val(&opts, "stream_budget", "default"), 0);
    select_choice(hwnd, ID_CB_MIPS, CHOICES_KEPT_MIPS, ini_val(&opts, "kept_mips_mb", "default"), 0);

    let shadow_val = match ini_val(&settings, "directional_shadow_quality", "default") {
        "high" | "ultra" | "default" => "default",
        "low" => "low",
        _ => "medium",
    };
    select_choice(hwnd, ID_CB_SHADOWS, CHOICES_SHADOWS, shadow_val, 2);
    select_choice(hwnd, ID_CB_GI, CHOICES_GI, ini_val(&settings, "global_illumination_quality", "medium"), 0);
    select_choice(hwnd, ID_CB_CONTROLS, CHOICES_CONTROLS, ini_val(&opts, "controls", "default"), 0);
    select_choice(hwnd, ID_CB_HOLD, CHOICES_PIPELINE_HOLD, ini_val(&opts, "pipeline_hold", "all"), 0);
    select_choice(hwnd, ID_CB_HUDPOS, CHOICES_HUD_POS, ini_val(&opts, "panel_corner", "top-left"), 0);
    select_choice(hwnd, ID_CB_HUDOPACITY, CHOICES_HUD_OPACITY, ini_val(&opts, "panel_opacity", "75"), 0);
    select_choice(hwnd, ID_CB_CPUCORES, CHOICES_CPU_CORES, ini_val(&opts, "cpu_cores", "fast"), 0);
    select_choice(hwnd, ID_CB_RECTHREADS, CHOICES_REC_THREADS, ini_val(&opts, "recording_threads", "default"), 0);

    set_control_text(hwnd, ID_EDIT_GAMEDIR, &current_game_dir_string(root));
    if let Some(ui) = UI.get() {
        let safeguards_on = !matches!(ini_val(&opts, "safeguards", "on"), "0" | "off" | "false" | "disabled");
        let four_k_test = matches!(ini_val(&opts, "four_k_output_test", "off"), "1" | "on" | "true");
        set_checked(hwnd, ID_CHK_UNSAFE, !safeguards_on);
        set_checked(hwnd, ID_CHK_4K_TEST, four_k_test);
        let caps = caps_from_hw(&ui.hw);
        let ram_pref = opts.get("ram_tier").map(String::as_str)
            .unwrap_or_else(|| safeguards::RamTier::detect(caps.os_ram_mb).key());
        let vram_pref = opts.get("vram_tier").map(String::as_str)
            .unwrap_or_else(|| safeguards::VramTier::detect(caps.is_uma, caps.dedicated_mb, caps.total_uma_mb).key());
        let res_pref = ini_val(&settings, "resolution", "1920x1080");
        sync_ui_constraints(hwnd, ui, Some(ram_pref), Some(vram_pref), Some(res_pref));
    }
}

fn save_controls_to_disk(hwnd: Hwnd, root: &Path, recommended: PresetId, total_uma_mb: u64) -> Result<(), String> {
    let ui = UI.get().ok_or_else(|| "UI state missing".to_owned())?;
    let caps = caps_from_hw(&ui.hw);
    let safeguards_on = !is_checked(hwnd, ID_CHK_UNSAFE);
    let four_k_test = is_checked(hwnd, ID_CHK_4K_TEST);
    let ram_key = read_combo_val_from(hwnd, ID_CB_RAM_TIER, &allowed_ram_items(&caps, safeguards_on));
    let vram_key = read_combo_val_from(hwnd, ID_CB_VRAM_TIER, &allowed_vram_items(&caps, safeguards_on));
    let ram_tier = safeguards::RamTier::from_key(&ram_key)
        .unwrap_or_else(|| safeguards::RamTier::detect(caps.os_ram_mb));
    let vram_tier = safeguards::VramTier::from_key(&vram_key)
        .unwrap_or_else(|| safeguards::VramTier::detect(caps.is_uma, caps.dedicated_mb, caps.total_uma_mb));
    let res_items = allowed_res_items(&caps, vram_tier, safeguards_on, four_k_test);
    let res_selected = read_combo_val_from(hwnd, ID_CB_RES, &res_items);
    let res_tier = safeguards::ResolutionTier::parse_resolution(&res_selected)
        .unwrap_or(safeguards::ResolutionTier::P1080);
    let plan = safeguards::derive_plan(&caps, ram_tier, vram_tier, res_tier, four_k_test);

    let res = if four_k_test { "3840x2160" } else { res_tier.resolution_str() };
    let up_items = allowed_upscaler_items(&caps);
    let upscaler_owned = read_combo_val_from(hwnd, ID_CB_UPSCALER, &up_items);
    let upscaler = upscaler_owned.as_str();
    let upmode = if four_k_test { "quality" } else { read_choice(hwnd, ID_CB_UPMODE, CHOICES_UPSCALER_MODE) };
    let fsr_items = allowed_fsr_items(&caps);
    let fsr_ver_owned = read_combo_val_from(hwnd, ID_CB_FSRVER, &fsr_items);
    let fsr_ver = fsr_ver_owned.as_str();
    let fg = if four_k_test { "off" } else { read_choice(hwnd, ID_CB_FG, CHOICES_FRAME_GEN) };
    let fggen_items = allowed_fggen_items(&caps);
    let fg_gen_owned = read_combo_val_from(hwnd, ID_CB_FGGEN, &fggen_items);
    let fg_gen = fg_gen_owned.as_str();
    let lat_items = allowed_latency_items(&caps);
    let latency_owned = read_combo_val_from(hwnd, ID_CB_LATENCY, &lat_items);
    let latency = latency_owned.as_str();
    let fps = read_choice(hwnd, ID_CB_FPS, CHOICES_FRAME_RATE);
    let mblur = read_choice(hwnd, ID_CB_MBLUR, CHOICES_MOTION_BLUR);

    let (console, tex_detail, stream_budget_owned, kept_mips_owned, uma_mode, card_budget_owned, ram_budget_owned, alias_share, drawn_cap_owned, purge_dxil) =
        if safeguards_on {
            (
                plan.console,
                match plan.texture_drop { 0 => "full", 1 => "-1", _ => "-2" },
                if plan.stream_budget_mb == 0 { "default".to_owned() } else { plan.stream_budget_mb.to_string() },
                if plan.kept_mips_mb == 0 { "default".to_owned() } else { plan.kept_mips_mb.to_string() },
                plan.uma_mode,
                if plan.card_budget_mb == 0 { "default".to_owned() } else { plan.card_budget_mb.to_string() },
                if plan.ram_budget_mb == 0 { "default".to_owned() } else { plan.ram_budget_mb.to_string() },
                plan.alias_share,
                plan.drawn_cap.to_string(),
                plan.purge_dxil,
            )
        } else {
            let card_choice = read_choice(hwnd, ID_CB_CARDBUDGET, CHOICES_CARD_BUDGET);
            let (um, cb, rb, al, dc, pd) = match card_choice {
                "uma-auto" => ("on", "default", "default", "default", "default", "default"),
                "6144" => ("off", "6144", "12288", "on", "2048", "on"),
                "8192" => ("off", "8192", "16384", "off", "4096", "on"),
                "12288" => ("off", "12288", "16384", "off", "8192", "on"),
                "16384" => ("off", "16384", "32768", "off", "16384", "default"),
                _ => ("default", "default", "default", "default", "default", "default"),
            };
            (
                read_choice(hwnd, ID_CB_CONSOLE, CHOICES_CONSOLE),
                read_choice(hwnd, ID_CB_TEXDETAIL, CHOICES_TEXTURE_DETAIL),
                read_choice(hwnd, ID_CB_STREAM, CHOICES_STREAM_BUDGET).to_owned(),
                read_choice(hwnd, ID_CB_MIPS, CHOICES_KEPT_MIPS).to_owned(),
                um,
                cb.to_owned(),
                rb.to_owned(),
                al,
                dc.to_owned(),
                pd,
            )
        };
    let stream_budget = stream_budget_owned.as_str();
    let kept_mips = kept_mips_owned.as_str();
    let card_budget = card_budget_owned.as_str();
    let ram_budget = ram_budget_owned.as_str();
    let drawn_cap = drawn_cap_owned.as_str();
    let shadows = read_choice(hwnd, ID_CB_SHADOWS, CHOICES_SHADOWS);
    let gi = read_choice(hwnd, ID_CB_GI, CHOICES_GI);
    let controls = read_choice(hwnd, ID_CB_CONTROLS, CHOICES_CONTROLS);
    let hold = read_choice(hwnd, ID_CB_HOLD, CHOICES_PIPELINE_HOLD);
    let hud_pos = read_choice(hwnd, ID_CB_HUDPOS, CHOICES_HUD_POS);
    let hud_opacity = read_choice(hwnd, ID_CB_HUDOPACITY, CHOICES_HUD_OPACITY);
    let cpu_cores = read_choice(hwnd, ID_CB_CPUCORES, CHOICES_CPU_CORES);
    let rec_threads = read_choice(hwnd, ID_CB_RECTHREADS, CHOICES_REC_THREADS);

    let (settings_fg_gen, xess_fg_opt) = match fg_gen {
        "xess" => (
            "fsr",
            match fg {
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
    let settings_tpl = find_preset_file(root, recommended.filename_for_uma(total_uma_mb));
    let mut s_updates = vec![
        ("resolution", res),
        ("upscaler", upscaler),
        ("upscaler_mode", upmode),
        ("frame_generation", fg),
        ("reflex", latency),
        ("frame_rate", fps),
        ("motion_blur", mblur),
        ("texture_detail", tex_detail),
        ("directional_shadow_quality", shadows),
        ("local_shadow_quality", shadows),
        ("global_illumination_quality", gi),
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
            ("four_k_output_test", if four_k_test { "on" } else { "off" }),
            ("ram_tier", ram_tier.key()),
            ("vram_tier", vram_tier.key()),
            ("console", console),
            ("uma_mode", uma_mode),
            ("card_budget", card_budget),
            ("ram_budget", ram_budget),
            ("fsr_version", fsr_ver),
            ("xess_fg", xess_fg_opt),
            ("stream_budget", stream_budget),
            ("kept_mips_mb", kept_mips),
            ("alias_share", alias_share),
            ("drawn_cap", drawn_cap),
            ("purge_dxil", purge_dxil),
            ("controls", controls),
            ("pipeline_hold", hold),
            ("panel_corner", hud_pos),
            ("panel_opacity", hud_opacity),
            ("cpu_cores", cpu_cores),
            ("recording_threads", rec_threads),
            ("fg_proxy", "off"),
            ("antilag2", "off"),
        ],
    )?;

    let game_text = get_control_text(hwnd, ID_EDIT_GAMEDIR);
    let cleaned = game_text.trim().trim_matches('"');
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
            fs::write(&game_dir_file, format!("{}\r\n", resolved.display()))
                .map_err(|e| format!("Failed to save runner\\game_dir.txt: {e}"))?;
        }
    }

    Ok(())
}

unsafe extern "system" fn wnd_proc(hwnd: Hwnd, msg: u32, w_param: Wparam, l_param: Lparam) -> Lresult {
    match msg {
        WM_CREATE => {
            let Some(ui) = UI.get() else { return 0 };
            let hinst = unsafe { GetModuleHandleW(null()) };
            unsafe {
                make_child(
                    hwnd, hinst, "STATIC", "TEQUILA v3.2.0 — Game Setup",
                    SS_NOPREFIX, 0, 16, 10, 828, 24, 0, ui.font_title,
                );

                // Hardware info box
                make_child(hwnd, hinst, "BUTTON", "Detected GPU, CPU && Memory Tier", BS_GROUPBOX, 0, 14, 36, 832, 76, 0, ui.font_bold);
                make_child(hwnd, hinst, "STATIC", &ui.hw.summary_line, SS_NOPREFIX, 0, 26, 54, 808, 18, 0, ui.font_bold);
                make_child(hwnd, hinst, "STATIC", &ui.hw.cpu_line, SS_NOPREFIX, 0, 26, 72, 808, 18, 0, ui.font_regular);
                let hw_note = ui.hw.warning_line.as_deref().unwrap_or(&ui.hw.advice_line);
                make_child(hwnd, hinst, "STATIC", hw_note, SS_NOPREFIX, 0, 26, 90, 808, 18, 0, ui.font_regular);

                // Preset Combo Bar: RAM + VRAM + 4K Output Test
                make_child(hwnd, hinst, "STATIC", "RAM:", SS_NOPREFIX, 0, 16, 124, 38, 20, 0, ui.font_bold);
                make_child(
                    hwnd, hinst, "COMBOBOX", "",
                    WS_TABSTOP | CBS_DROPDOWNLIST | WS_VSCROLL, 0,
                    56, 120, 180, 220, ID_CB_RAM_TIER, ui.font_regular,
                );
                make_child(hwnd, hinst, "STATIC", "VRAM:", SS_NOPREFIX, 0, 248, 124, 44, 20, 0, ui.font_bold);
                make_child(
                    hwnd, hinst, "COMBOBOX", "",
                    WS_TABSTOP | CBS_DROPDOWNLIST | WS_VSCROLL, 0,
                    294, 120, 204, 220, ID_CB_VRAM_TIER, ui.font_regular,
                );
                make_child(
                    hwnd, hinst, "BUTTON", "4K Output Test (fixed 4K, memory caps kept)",
                    WS_TABSTOP | BS_AUTOCHECKBOX, 0,
                    514, 120, 330, 24, ID_CHK_4K_TEST, ui.font_bold,
                );

                // Left Group: Display, Upscaling & Overlay
                make_child(hwnd, hinst, "BUTTON", "Display, Upscaling && HUD Overlay", BS_GROUPBOX, 0, 14, 152, 410, 334, 0, ui.font_bold);
                let lx = 26;
                let lw = 118;
                let cw = 264;
                let p = 28;
                let y0 = 172;
                make_labeled_combo(hwnd, hinst, "Resolution:", lx, y0, lw, cw, ID_CB_RES, CHOICES_RESOLUTION, ui.font_regular);
                make_labeled_combo(hwnd, hinst, "Upscaler:", lx, y0 + p, lw, cw, ID_CB_UPSCALER, CHOICES_UPSCALER, ui.font_regular);
                make_labeled_combo(hwnd, hinst, "Upscaler Mode:", lx, y0 + p * 2, lw, cw, ID_CB_UPMODE, CHOICES_UPSCALER_MODE, ui.font_regular);
                make_labeled_combo(hwnd, hinst, "FSR Version:", lx, y0 + p * 3, lw, cw, ID_CB_FSRVER, CHOICES_FSR_VERSION, ui.font_regular);
                make_labeled_combo(hwnd, hinst, "Frame Gen:", lx, y0 + p * 4, lw, cw, ID_CB_FG, CHOICES_FRAME_GEN, ui.font_regular);
                make_labeled_combo(hwnd, hinst, "Frame Generator:", lx, y0 + p * 5, lw, cw, ID_CB_FGGEN, CHOICES_FRAME_GENERATOR, ui.font_regular);
                make_labeled_combo(hwnd, hinst, "Low Latency:", lx, y0 + p * 6, lw, cw, ID_CB_LATENCY, CHOICES_LOW_LATENCY, ui.font_regular);
                make_labeled_combo(hwnd, hinst, "FPS Cap:", lx, y0 + p * 7, lw, cw, ID_CB_FPS, CHOICES_FRAME_RATE, ui.font_regular);
                make_labeled_combo(hwnd, hinst, "Motion Blur:", lx, y0 + p * 8, lw, cw, ID_CB_MBLUR, CHOICES_MOTION_BLUR, ui.font_regular);
                make_labeled_combo(hwnd, hinst, "HUD Position:", lx, y0 + p * 9, lw, cw, ID_CB_HUDPOS, CHOICES_HUD_POS, ui.font_regular);
                make_labeled_combo(hwnd, hinst, "HUD Opacity:", lx, y0 + p * 10, lw, cw, ID_CB_HUDOPACITY, CHOICES_HUD_OPACITY, ui.font_regular);

                // Right Group: Memory, Visuals, CPU & Startup
                make_child(hwnd, hinst, "BUTTON", "Advanced Memory Limits (Auto — Safeguards Active)", BS_GROUPBOX, 0, 436, 152, 410, 334, ID_GRP_MEMORY, ui.font_bold);
                let rx = 448;
                let rlw = 118;
                let rcw = 264;
                make_labeled_combo(hwnd, hinst, "VRAM / UMA Limit:", rx, y0, rlw, rcw, ID_CB_CARDBUDGET, CHOICES_CARD_BUDGET, ui.font_regular);
                make_labeled_combo(hwnd, hinst, "Console Mode:", rx, y0 + p, rlw, rcw, ID_CB_CONSOLE, CHOICES_CONSOLE, ui.font_regular);
                make_labeled_combo(hwnd, hinst, "Texture Detail:", rx, y0 + p * 2, rlw, rcw, ID_CB_TEXDETAIL, CHOICES_TEXTURE_DETAIL, ui.font_regular);
                make_labeled_combo(hwnd, hinst, "Stream Budget:", rx, y0 + p * 3, rlw, rcw, ID_CB_STREAM, CHOICES_STREAM_BUDGET, ui.font_regular);
                make_labeled_combo(hwnd, hinst, "Kept Mip Cache:", rx, y0 + p * 4, rlw, rcw, ID_CB_MIPS, CHOICES_KEPT_MIPS, ui.font_regular);
                make_labeled_combo(hwnd, hinst, "Shadow Quality:", rx, y0 + p * 5, rlw, rcw, ID_CB_SHADOWS, CHOICES_SHADOWS, ui.font_regular);
                make_labeled_combo(hwnd, hinst, "Global Illum.:", rx, y0 + p * 6, rlw, rcw, ID_CB_GI, CHOICES_GI, ui.font_regular);
                make_labeled_combo(hwnd, hinst, "Input Mode:", rx, y0 + p * 7, rlw, rcw, ID_CB_CONTROLS, CHOICES_CONTROLS, ui.font_regular);
                make_labeled_combo(hwnd, hinst, "Shader Startup:", rx, y0 + p * 8, rlw, rcw, ID_CB_HOLD, CHOICES_PIPELINE_HOLD, ui.font_regular);
                make_labeled_combo(hwnd, hinst, "CPU Affinity:", rx, y0 + p * 9, rlw, rcw, ID_CB_CPUCORES, CHOICES_CPU_CORES, ui.font_regular);
                make_labeled_combo(hwnd, hinst, "Rec. Threads:", rx, y0 + p * 10, rlw, rcw, ID_CB_RECTHREADS, CHOICES_REC_THREADS, ui.font_regular);

                // Game folder path
                make_child(
                    hwnd, hinst, "STATIC", "Game Folder (contains game_scarlett_master.exe):",
                    SS_NOPREFIX, 0, 16, 494, 420, 18, 0, ui.font_bold,
                );
                make_child(
                    hwnd, hinst, "EDIT", "",
                    WS_TABSTOP | WS_BORDER | ES_AUTOHSCROLL, WS_EX_CLIENTEDGE,
                    16, 514, 722, 25, ID_EDIT_GAMEDIR, ui.font_regular,
                );
                make_child(
                    hwnd, hinst, "BUTTON", "Browse...",
                    WS_TABSTOP | BS_PUSHBUTTON, 0,
                    746, 513, 100, 27, ID_BTN_BROWSE_GAME, ui.font_regular,
                );

                // Status & bottom buttons
                make_child(
                    hwnd, hinst, "STATIC",
                    "Current options loaded from runner\\options.ini and runner\\data\\7952987A\\settings.ini.",
                    SS_NOPREFIX, 0, 16, 548, 828, 18, ID_LBL_STATUS, ui.font_regular,
                );

                if ui.hw.gpu.vendor.is_nvidia() {
                    make_child(
                        hwnd, hinst, "BUTTON", "Set NVIDIA 2 GB Heap",
                        WS_TABSTOP | BS_PUSHBUTTON, 0,
                        16, 576, 184, 34, ID_BTN_NVHEAP, ui.font_bold,
                    );
                }

                make_child(
                    hwnd, hinst, "BUTTON", "Disable safeguards (unlock all)",
                    WS_TABSTOP | BS_AUTOCHECKBOX, 0,
                    212, 581, 236, 24, ID_CHK_UNSAFE, ui.font_regular,
                );

                make_child(
                    hwnd, hinst, "BUTTON", "Save && Launch Game",
                    WS_TABSTOP | BS_DEFPUSHBUTTON, 0,
                    458, 576, 174, 34, ID_BTN_SAVE_LAUNCH, ui.font_bold,
                );
                make_child(
                    hwnd, hinst, "BUTTON", "Save Options",
                    WS_TABSTOP | BS_PUSHBUTTON, 0,
                    640, 576, 112, 34, ID_BTN_SAVE, ui.font_bold,
                );
                make_child(
                    hwnd, hinst, "BUTTON", "Close",
                    WS_TABSTOP | BS_PUSHBUTTON, 0,
                    760, 576, 86, 34, ID_BTN_CLOSE, ui.font_regular,
                );

                populate_controls_from_disk(hwnd, &ui.root);
            }
            0
        }
        WM_CTLCOLORSTATIC => unsafe {
            SetBkMode(w_param as *mut c_void, TRANSPARENT);
            GetSysColorBrush(COLOR_BTNFACE as i32) as Lresult
        },
        WM_COMMAND => {
            let id = (w_param & 0xFFFF) as i32;
            let notify = ((w_param >> 16) & 0xFFFF) as u32;
            let Some(ui) = UI.get() else { return 0 };
            if notify == CBN_SELCHANGE {
                if matches!(id, ID_CB_RAM_TIER | ID_CB_VRAM_TIER | ID_CB_RES | ID_CB_UPSCALER | ID_CB_FG) {
                    sync_ui_constraints(hwnd, ui, None, None, None);
                }
                return 0;
            }
            if notify != 0 {
                return 0;
            }
            match id {
                ID_CHK_4K_TEST | ID_CHK_UNSAFE => {
                    sync_ui_constraints(hwnd, ui, None, None, None);
                }
                ID_BTN_BROWSE_GAME => {
                    if let Some(p) = browse_folder(hwnd, "Select folder containing game_scarlett_master.exe") {
                        set_control_text(hwnd, ID_EDIT_GAMEDIR, &p.to_string_lossy());
                    }
                }
                ID_BTN_NVHEAP => {
                    match launch_nv_profile_uac(&ui.root) {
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
                    }
                }
                ID_BTN_SAVE => {
                    match save_controls_to_disk(hwnd, &ui.root, ui.recommended, ui.hw.total_uma_mb) {
                        Ok(()) => {
                            set_control_text(hwnd, ID_LBL_STATUS, "Saved options to runner\\options.ini and settings.ini.");
                            let m = to_wide("Game options saved successfully!");
                            let t = to_wide("TEQUILA Game Setup");
                            unsafe { MessageBoxW(hwnd, m.as_ptr(), t.as_ptr(), MB_OK | MB_ICONINFORMATION); }
                        }
                        Err(e) => {
                            let m = to_wide(&e);
                            let t = to_wide("TEQUILA Game Setup Error");
                            unsafe { MessageBoxW(hwnd, m.as_ptr(), t.as_ptr(), MB_OK | MB_ICONERROR); }
                        }
                    }
                }
                ID_BTN_SAVE_LAUNCH => {
                    match save_controls_to_disk(hwnd, &ui.root, ui.recommended, ui.hw.total_uma_mb) {
                        Ok(()) => {
                            let launcher = ui.root.join("launch.exe");
                            if !launcher.is_file() {
                                let m = to_wide(&format!("Saved options, but launch.exe was not found at:\n{}", launcher.display()));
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
                        Err(e) => {
                            let m = to_wide(&e);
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
            PostQuitMessage(0);
            0
        },
        _ => unsafe { DefWindowProcW(hwnd, msg, w_param, l_param) },
    }
}

fn run_gui(hw: hw_detect::HardwareReport, root: PathBuf) -> i32 {
    let recommended = preset_from_tier(hw.tier);
    let dpi = enable_dpi_awareness();
    unsafe {
        let _ = CoInitializeEx(null_mut(), COINIT_APARTMENTTHREADED);
        let base_w = 860;
        let base_h = 626;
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

        let _ = UI.set(UiState {
            hw,
            recommended,
            root,
            font_regular,
            font_bold,
            font_title,
            scale,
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

        let title = to_wide("TEQUILA v3.2.0 — Game Setup");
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
                println!("Vendor: {} | DXR 1.1: {} | Enhanced Barriers: {}", hw.gpu.vendor.arch_label(), hw.gpu.dxr_11, hw.gpu.enhanced_barriers);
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
                println!("GameSetup.exe v3.2.0 — Pre-Launch Game & Memory Configurator for TEQUILA");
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
