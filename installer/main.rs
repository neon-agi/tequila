#![windows_subsystem = "windows"]

//! EMU-XBOX-Setup.exe — Native zero-dependency Windows x64 installer for EMU-XBOX v0.0.1
//! (Multi-Vendor NVIDIA / AMD / Intel & Strix Halo Direct-UMA Runtime).
//!
//! Features:
//! - Live DXGI / D3D12 / CPUID multi-vendor GPU & CPU topology detection
//!   (discrete RTX/Arc/Radeon strictly preferred over integrated UMA; DXR 1.1 + EB check).
//! - Native Win32 GUI wizard (double-click) AND unattended CLI mode (`--install-dir`,
//!   `--game-dir`, `--preset`, `--nv-profile`, `--no-desktop-shortcut`, `--no-start-menu`, `--probe`).
//! - Zero-copy external game-folder linking via `runner\game_dir.txt` (never copies 100+ GB).
//! - Strict install-folder self-containment: binaries, SDKs, caches, saves, logs & benchmark reports
//!   all stay inside `<InstallDir>`.
//! - Upgrade-safe: preserves existing `runner\data\7952987A\storage` saves and warm `runner\cache\`,
//!   backing up `settings.ini` to `settings.ini.bak` when switching presets.
//! - Native COM `IShellLinkW` Desktop & Start Menu `.lnk` shortcut creation (zero external tools).

#[path = "../tools/hw_detect.rs"]
mod hw_detect;
#[path = "../tools/safeguards.rs"]
mod safeguards;

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};

use std::env;
use std::ffi::{OsStr, OsString, c_void};
use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom, Write};
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::ptr::{null, null_mut};

// ============================================================================
// Win32 FFI Declarations (Zero external crate dependencies)
// ============================================================================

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

const S_OK: Hresult = 0;
const COINIT_APARTMENTTHREADED: u32 = 0x2;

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

const ES_AUTOHSCROLL: u32 = 0x0080;
const ES_MULTILINE: u32 = 0x0004;
const ES_READONLY: u32 = 0x0800;
const SS_NOPREFIX: u32 = 0x0080;
const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const EMBEDDED_MAGIC: &[u8; 8] = b"EMUXPKG1";
const EMBEDDED_FOOTER_LEN: u64 = 24;

const CBS_DROPDOWNLIST: u32 = 0x0003;
const CB_ADDSTRING: u32 = 0x0143;
const CB_RESETCONTENT: u32 = 0x014B;
const CB_SETCURSEL: u32 = 0x014E;
const CB_GETCURSEL: u32 = 0x0147;
const CBN_SELCHANGE: u32 = 1;

const BM_GETCHECK: u32 = 0x00F0;
const BM_SETCHECK: u32 = 0x00F1;
const BST_CHECKED: usize = 1;

const WM_CREATE: u32 = 0x0001;
const WM_DESTROY: u32 = 0x0002;
const WM_SETFONT: u32 = 0x0030;
const WM_COMMAND: u32 = 0x0111;
const WM_CTLCOLORSTATIC: u32 = 0x0138;

const SW_HIDE: i32 = 0;
const SW_SHOW: i32 = 5;
const IDC_ARROW: *const u16 = 32512 as *const u16;
const COLOR_BTNFACE: isize = 15;
const TRANSPARENT: i32 = 1;

const MB_OK: u32 = 0x0000_0000;
const MB_ICONERROR: u32 = 0x0000_0010;
const MB_ICONINFORMATION: u32 = 0x0000_0040;

const BIF_RETURNONLYFSDIRS: u32 = 0x0000_0001;
const BIF_NEWDIALOGSTYLE: u32 = 0x0000_0040;
const CSIDL_DESKTOPDIRECTORY: i32 = 0x0010;
const CSIDL_PROGRAMS: i32 = 0x0002;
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

const CLSCTX_INPROC_SERVER: u32 = 1;
const ATTACH_PARENT_PROCESS: u32 = u32::MAX;

#[repr(C)]
#[derive(Clone, Copy)]
struct Guid {
    data1: u32,
    data2: u16,
    data3: u16,
    data4: [u8; 8],
}

const HKEY_CURRENT_USER: *mut c_void = 0x8000_0001usize as *mut c_void;
const KEY_WRITE: u32 = 0x20006;
const REG_SZ: u32 = 1;
const REG_DWORD: u32 = 4;

const CLSID_SHELL_LINK: Guid = Guid {
    data1: 0x0002_1401,
    data2: 0x0000,
    data3: 0x0000,
    data4: [0xC0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46],
};

const IID_ISHELL_LINK_W: Guid = Guid {
    data1: 0x0002_14F9,
    data2: 0x0000,
    data3: 0x0000,
    data4: [0xC0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46],
};

const IID_IPERSIST_FILE: Guid = Guid {
    data1: 0x0000_010B,
    data2: 0x0000,
    data3: 0x0000,
    data4: [0xC0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46],
};

#[repr(C)]
struct WndClassExW {
    cb_size: u32,
    style: u32,
    lpfn_wnd_proc: Option<unsafe extern "system" fn(Hwnd, u32, Wparam, Lparam) -> Lresult>,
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
    fn DefWindowProcW(hwnd: Hwnd, msg: u32, w_param: Wparam, l_param: Lparam) -> Lresult;
    fn ShowWindow(hwnd: Hwnd, n_cmd_show: i32) -> i32;
    fn UpdateWindow(hwnd: Hwnd) -> i32;
    fn GetMessageW(lp_msg: *mut Msg, hwnd: Hwnd, w_msg_filter_min: u32, w_msg_filter_max: u32) -> i32;
    fn TranslateMessage(lp_msg: *const Msg) -> i32;
    fn DispatchMessageW(lp_msg: *const Msg) -> Lresult;
    fn PostQuitMessage(n_exit_code: i32);
    fn SendMessageW(hwnd: Hwnd, msg: u32, w_param: Wparam, l_param: Lparam) -> Lresult;
    fn GetDlgItem(h_dlg: Hwnd, n_id_dlg_item: i32) -> Hwnd;
    fn GetWindowTextLengthW(hwnd: Hwnd) -> i32;
    fn GetWindowTextW(hwnd: Hwnd, lp_string: *mut u16, n_max_count: i32) -> i32;
    fn SetWindowTextW(hwnd: Hwnd, lp_string: *const u16) -> i32;
    fn EnableWindow(hwnd: Hwnd, b_enable: i32) -> i32;
    fn SetFocus(hwnd: Hwnd) -> Hwnd;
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

#[link(name = "ole32")]
unsafe extern "system" {
    fn CoInitializeEx(pv_reserved: *mut c_void, dw_co_init: u32) -> Hresult;
    fn CoUninitialize();
    fn CoCreateInstance(
        rclsid: *const Guid,
        p_unk_outer: *mut c_void,
        dw_cls_context: u32,
        riid: *const Guid,
        ppv: *mut *mut c_void,
    ) -> Hresult;
    fn CoTaskMemFree(pv: *mut c_void);
}

#[link(name = "shell32")]
unsafe extern "system" {
    fn SHBrowseForFolderW(lpbi: *mut BrowseInfoW) -> *mut c_void;
    fn SHGetPathFromIDListW(pidl: *const c_void, psz_path: *mut u16) -> i32;
    fn SHGetFolderPathW(
        hwnd: Hwnd,
        csidl: i32,
        h_token: *mut c_void,
        dw_flags: u32,
        psz_path: *mut u16,
    ) -> Hresult;
    fn ShellExecuteW(
        hwnd: Hwnd,
        verb: *const u16,
        file: *const u16,
        params: *const u16,
        dir: *const u16,
        show: i32,
    ) -> isize;
}

#[link(name = "advapi32")]
unsafe extern "system" {
    fn RegCreateKeyExW(
        h_key: *mut c_void,
        lp_sub_key: *const u16,
        reserved: u32,
        lp_class: *const u16,
        dw_options: u32,
        sam_desired: u32,
        lp_security_attributes: *const c_void,
        phk_result: *mut *mut c_void,
        lpdw_disposition: *mut u32,
    ) -> i32;
    fn RegSetValueExW(
        h_key: *mut c_void,
        lp_value_name: *const u16,
        reserved: u32,
        dw_type: u32,
        lp_data: *const u8,
        cb_data: u32,
    ) -> i32;
    fn RegCloseKey(h_key: *mut c_void) -> i32;
}

fn to_wide(s: &str) -> Vec<u16> {
    OsStr::new(s).encode_wide().chain(std::iter::once(0)).collect()
}

fn from_wide_nul(buf: &[u16]) -> String {
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    OsString::from_wide(&buf[..end]).to_string_lossy().into_owned()
}

// ============================================================================
// Hardware & Multi-Vendor GPU/CPU Detection (via shared tools/hw_detect.rs)
// ============================================================================

fn preset_from_tier(tier: hw_detect::MemoryTier) -> PresetId {
    match tier {
        hw_detect::MemoryTier::Entry6Gb => PresetId::Entry6Gb,
        hw_detect::MemoryTier::Balanced8Gb => PresetId::Balanced1080p,
        hw_detect::MemoryTier::Quality8Gb => PresetId::Quality1080p,
        hw_detect::MemoryTier::Performance12Gb => PresetId::Performance1440p,
        hw_detect::MemoryTier::Quality16Gb => PresetId::Quality1440p,
        hw_detect::MemoryTier::UmaAuto16Gb
        | hw_detect::MemoryTier::UmaAuto24Gb
        | hw_detect::MemoryTier::UmaAuto32GbPlus => PresetId::UmaAuto,
    }
}

fn nv_profile_heap_mb(xbox_exe: &Path) -> Option<u32> {
    let out = Command::new(xbox_exe)
        .args(["nv-profile", "--exe", "game_scarlett_master.exe"])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .ok()?;
    let text = String::from_utf8_lossy(&out.stdout);
    let mut min_mb: Option<u32> = None;
    for line in text.lines() {
        if let Some(idx) = line.find("shader heap ") {
            let rest = &line[idx + "shader heap ".len()..];
            if let Some(mib_str) = rest.strip_suffix(" MiB").or_else(|| rest.split(" MiB").next()) {
                let digits = mib_str.trim();
                if let Ok(mb) = digits.parse::<u32>() {
                    min_mb = Some(min_mb.map_or(mb, |cur| cur.min(mb)));
                }
            }
        }
    }
    min_mb
}

fn maybe_apply_nvidia_shader_heap(xbox_exe: &Path, log: &mut Vec<String>) {
    if !xbox_exe.is_file() {
        log.push("Skipped NVIDIA 2 GB shader heap profile (emu-xbox.exe missing).".to_owned());
        return;
    }
    if let Some(cur_mb) = nv_profile_heap_mb(xbox_exe)
        && cur_mb >= 1024
    {
        log.push(format!("NVIDIA shader heap already set to {cur_mb} MiB (>= 1024 MiB) — no UAC prompt needed."));
        return;
    }
    let verb = to_wide("runas");
    let file = to_wide(&xbox_exe.to_string_lossy());
    let params = to_wide("nv-profile --mb 2048 --exe \"game_scarlett_master.exe\"");
    let rc = unsafe { ShellExecuteW(null_mut(), verb.as_ptr(), file.as_ptr(), params.as_ptr(), null(), 0) };
    if rc > 32 {
        log.push("Requested Admin UAC to apply NVIDIA 2 GB shader heap profile (nv-profile --mb 2048).".to_owned());
    } else {
        log.push("NVIDIA 2 GB shader heap profile was not applied (UAC cancelled or failed). You can run it anytime from GameSetup.exe.".to_owned());
    }
}

// ============================================================================
// Presets & Installation Engine
// ============================================================================

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PresetId {
    Entry6Gb,
    Balanced1080p,
    Quality1080p,
    Performance1440p,
    Quality1440p,
    Quality4K,
    UmaAuto,
    KeepExisting,
}

#[allow(dead_code)]
impl PresetId {
    const ALL: [PresetId; 8] = [
        PresetId::Entry6Gb,
        PresetId::Balanced1080p,
        PresetId::Quality1080p,
        PresetId::Performance1440p,
        PresetId::Quality1440p,
        PresetId::Quality4K,
        PresetId::UmaAuto,
        PresetId::KeepExisting,
    ];

    fn label(self) -> &'static str {
        match self {
            PresetId::Entry6Gb => "6 GB VRAM / 12 GB RAM — 1080p FSR Performance (Series S, -1 Mip)",
            PresetId::Balanced1080p => "8 GB VRAM / 16 GB RAM (Balanced) — 1080p FSR Balanced (Lossless Series X)",
            PresetId::Quality1080p => "8 GB VRAM / 16 GB RAM (Quality) — 1080p FSR Quality (Lossless Series X)",
            PresetId::Performance1440p => "12 GB VRAM / 16 GB RAM — 1440p FSR Performance (Lossless Series X)",
            PresetId::Quality1440p => "16 GB VRAM / 32 GB RAM — 1440p FSR Quality (Lossless Series X)",
            PresetId::Quality4K => "16 GB VRAM / 32 GB RAM (4K) — 4K FSR Quality (2560x1440 -> 3840x2160)",
            PresetId::UmaAuto => "UMA Auto Mode (BIOS Auto / 512 MB+) — Full Unified Memory Potential",
            PresetId::KeepExisting => "Keep Existing settings.ini (Runtime Upgrade Only)",
        }
    }

    fn filename_for_uma(self, total_uma_mb: u64) -> Option<&'static str> {
        match self {
            PresetId::Entry6Gb => Some("settings-6gb-entry.ini"),
            PresetId::Balanced1080p => Some("settings-1080p-balanced.ini"),
            PresetId::Quality1080p => Some("settings-1080p-quality.ini"),
            PresetId::Performance1440p => Some("settings-1440p-performance.ini"),
            PresetId::Quality1440p => Some("settings-1440p-quality.ini"),
            PresetId::Quality4K => Some("settings-4k-quality.ini"),
            PresetId::UmaAuto => Some(if total_uma_mb > 0 && total_uma_mb < 20_000 {
                "settings-6gb-entry.ini"
            } else if total_uma_mb > 0 && total_uma_mb < 28_000 {
                "settings-1080p-quality.ini"
            } else {
                "settings-uma-auto.ini"
            }),
            PresetId::KeepExisting => None,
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
            PresetId::Balanced1080p => &[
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
            PresetId::Quality1080p => &[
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
            PresetId::Performance1440p => &[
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
            PresetId::Quality1440p => &[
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
            PresetId::KeepExisting => &[],
        }
    }

    fn parse_cli(s: &str) -> Option<PresetId> {
        match s.trim().to_ascii_lowercase().as_str() {
            "uma" | "uma-auto" | "unified" => Some(PresetId::UmaAuto),
            "6gb" | "6gb-entry" => Some(PresetId::Entry6Gb),
            "8gb" | "1080p-balanced" => Some(PresetId::Balanced1080p),
            "8gb-quality" | "1080p" | "1080p-quality" => Some(PresetId::Quality1080p),
            "12gb" | "1440p-perf" | "1440p-performance" => Some(PresetId::Performance1440p),
            "16gb" | "1440p" | "2k" | "1440p-quality" | "2k-quality" => Some(PresetId::Quality1440p),
            "4k" | "4k-quality" => Some(PresetId::Quality4K),
            "keep" | "upgrade" | "none" => Some(PresetId::KeepExisting),
            _ => None,
        }
    }

    fn index(self) -> usize {
        Self::ALL.iter().position(|&p| p == self).unwrap_or(0)
    }
}

struct InstallConfig<'a> {
    hw: &'a hw_detect::HardwareReport,
    source_root: PathBuf,
    install_dir: PathBuf,
    game_dir: Option<PathBuf>,
    preset: PresetId,
    total_uma_mb: u64,
    desktop_shortcut: bool,
    start_menu_shortcut: bool,
    apply_nv_profile: bool,
    dry_run: bool,
}

fn same_path(a: &Path, b: &Path) -> bool {
    match (fs::canonicalize(a), fs::canonicalize(b)) {
        (Ok(ca), Ok(cb)) => ca == cb,
        _ => a.to_string_lossy().eq_ignore_ascii_case(&b.to_string_lossy()),
    }
}

fn copy_file_safe(src: &Path, dst: &Path, dry_run: bool) -> Result<(), String> {
    if same_path(src, dst) {
        return Ok(());
    }
    if dry_run {
        return Ok(());
    }
    if let Some(parent) = dst.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Failed to create directory {}: {e}", parent.display()))?;
    }
    fs::copy(src, dst)
        .map_err(|e| format!("Failed to copy {} -> {}: {e}", src.display(), dst.display()))?;
    Ok(())
}

fn copy_dir_recursive(src: &Path, dst: &Path, dry_run: bool, files_copied: &mut usize) -> Result<(), String> {
    if !src.is_dir() {
        return Err(format!("Missing source folder: {}", src.display()));
    }
    if !dry_run {
        fs::create_dir_all(dst).map_err(|e| format!("Failed to create {}: {e}", dst.display()))?;
    }
    let entries = fs::read_dir(src).map_err(|e| format!("Failed to read {}: {e}", src.display()))?;
    for entry in entries {
        let entry = entry.map_err(|e| format!("Directory entry error in {}: {e}", src.display()))?;
        let sp = entry.path();
        if sp
            .extension()
            .is_some_and(|ext| ext.to_string_lossy().eq_ignore_ascii_case("pdb"))
        {
            continue;
        }
        let dp = dst.join(entry.file_name());
        if sp.is_dir() {
            copy_dir_recursive(&sp, &dp, dry_run, files_copied)?;
        } else {
            copy_file_safe(&sp, &dp, dry_run)?;
            *files_copied += 1;
        }
    }
    Ok(())
}

fn resolve_preset_path(source_root: &Path, filename: &str) -> Option<PathBuf> {
    let candidates = [
        source_root.join("presets").join(filename),
        source_root.join("xbox").join("presets").join(filename),
    ];
    candidates.into_iter().find(|p| p.is_file())
}

fn resolve_source_file(source_root: &Path, rel: &str) -> Option<PathBuf> {
    let direct = source_root.join(rel);
    if direct.is_file() {
        return Some(direct);
    }
    None
}

#[derive(Clone, Copy, Debug)]
struct EmbeddedPayload {
    offset: u64,
    len: u64,
}

fn detect_embedded_payload() -> Option<EmbeddedPayload> {
    let exe = env::current_exe().ok()?;
    let mut f = File::open(&exe).ok()?;
    let file_len = f.metadata().ok()?.len();
    if file_len < EMBEDDED_FOOTER_LEN + 4 {
        return None;
    }
    f.seek(SeekFrom::End(-(EMBEDDED_FOOTER_LEN as i64))).ok()?;
    let mut footer = [0u8; 24];
    f.read_exact(&mut footer).ok()?;
    if &footer[0..8] != EMBEDDED_MAGIC {
        return None;
    }
    let offset = u64::from_le_bytes(footer[8..16].try_into().ok()?);
    let len = u64::from_le_bytes(footer[16..24].try_into().ok()?);
    if len < 22 || offset.checked_add(len)?.checked_add(EMBEDDED_FOOTER_LEN)? != file_len {
        return None;
    }
    // Verify ZIP local-file-header magic ("PK\x03\x04") at payload offset.
    f.seek(SeekFrom::Start(offset)).ok()?;
    let mut sig = [0u8; 4];
    f.read_exact(&mut sig).ok()?;
    if &sig != b"PK\x03\x04" {
        return None;
    }
    Some(EmbeddedPayload { offset, len })
}

struct TempStageGuard {
    dir: PathBuf,
}

impl Drop for TempStageGuard {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

fn extract_embedded_payload(payload: EmbeddedPayload) -> Result<(TempStageGuard, PathBuf), String> {
    let exe = env::current_exe().map_err(|e| format!("Failed to locate installer executable: {e}"))?;
    let temp_root = env::temp_dir().join(format!("emu-xbox-setup-{}", std::process::id()));
    let _ = fs::remove_dir_all(&temp_root);
    let stage_dir = temp_root.join("stage");
    fs::create_dir_all(&stage_dir)
        .map_err(|e| format!("Failed to create temporary staging directory: {e}"))?;
    let guard = TempStageGuard { dir: temp_root.clone() };

    let zip_path = temp_root.join("payload.zip");
    {
        let mut src = File::open(&exe)
            .map_err(|e| format!("Failed to open standalone installer for extraction: {e}"))?;
        src.seek(SeekFrom::Start(payload.offset))
            .map_err(|e| format!("Failed to seek to embedded payload: {e}"))?;
        let mut dst = File::create(&zip_path)
            .map_err(|e| format!("Failed to create temporary payload archive: {e}"))?;
        let mut remaining = payload.len;
        let mut buf = vec![0u8; 256 * 1024];
        while remaining > 0 {
            let to_read = (remaining as usize).min(buf.len());
            let n = src
                .read(&mut buf[..to_read])
                .map_err(|e| format!("Failed reading embedded payload: {e}"))?;
            if n == 0 {
                return Err("Unexpected EOF while reading embedded EMU-XBOX payload.".to_owned());
            }
            dst.write_all(&buf[..n])
                .map_err(|e| format!("Failed writing temporary payload archive: {e}"))?;
            remaining -= n as u64;
        }
    }

    // Use Windows built-in tar.exe (bsdtar, present on all Windows 10 1803+ / Windows 11) with CREATE_NO_WINDOW.
    let tar_exe = env::var_os("SystemRoot")
        .map(|r| PathBuf::from(r).join("System32").join("tar.exe"))
        .filter(|p| p.is_file())
        .unwrap_or_else(|| PathBuf::from("tar.exe"));

    let status = Command::new(&tar_exe)
        .arg("-xf")
        .arg(&zip_path)
        .arg("-C")
        .arg(&stage_dir)
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| format!("Failed to invoke built-in archive extractor ({}): {e}", tar_exe.display()))?;

    if !status.status.success() {
        let stderr = String::from_utf8_lossy(&status.stderr);
        return Err(format!(
            "Failed to unpack bundled EMU-XBOX runtime (exit {:?}): {}",
            status.status.code(),
            stderr.trim()
        ));
    }

    let _ = fs::remove_file(&zip_path);
    Ok((guard, stage_dir))
}

fn find_source_root() -> PathBuf {
    let exe_dir = env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(Path::to_path_buf))
        .unwrap_or_else(|| PathBuf::from("."));
    if exe_dir.join("runner").join("bin").join("emu-xbox.exe").is_file() {
        return exe_dir;
    }
    if let Some(parent) = exe_dir.parent() {
        if parent.join("runner").join("bin").join("emu-xbox.exe").is_file() {
            return parent.to_path_buf();
        }
    }
    exe_dir
}

fn create_shortcut(lnk_path: &Path, target_exe: &Path, work_dir: &Path, desc: &str) -> Result<(), String> {
    if let Some(parent) = lnk_path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Failed to create shortcut dir {}: {e}", parent.display()))?;
    }
    unsafe {
        let _ = CoInitializeEx(null_mut(), COINIT_APARTMENTTHREADED);
        let mut link_ptr: *mut c_void = null_mut();
        let hr = CoCreateInstance(
            &CLSID_SHELL_LINK,
            null_mut(),
            CLSCTX_INPROC_SERVER,
            &IID_ISHELL_LINK_W,
            &mut link_ptr,
        );
        if hr != S_OK || link_ptr.is_null() {
            return Err(format!("CoCreateInstance(ShellLink) failed: 0x{:08X}", hr as u32));
        }

        let link_vtbl = *(link_ptr as *const *const usize);
        type QueryInterfaceFn = unsafe extern "system" fn(*mut c_void, *const Guid, *mut *mut c_void) -> Hresult;
        type ReleaseFn = unsafe extern "system" fn(*mut c_void) -> u32;
        type SetStrFn = unsafe extern "system" fn(*mut c_void, *const u16) -> Hresult;
        type SetIconFn = unsafe extern "system" fn(*mut c_void, *const u16, i32) -> Hresult;

        let qi: QueryInterfaceFn = std::mem::transmute(*link_vtbl.add(0));
        let release: ReleaseFn = std::mem::transmute(*link_vtbl.add(2));
        let set_desc: SetStrFn = std::mem::transmute(*link_vtbl.add(7));
        let set_workdir: SetStrFn = std::mem::transmute(*link_vtbl.add(9));
        let set_icon: SetIconFn = std::mem::transmute(*link_vtbl.add(17));
        let set_path: SetStrFn = std::mem::transmute(*link_vtbl.add(20));

        let w_target = to_wide(&target_exe.to_string_lossy());
        let w_work = to_wide(&work_dir.to_string_lossy());
        let w_desc = to_wide(desc);
        let _ = set_path(link_ptr, w_target.as_ptr());
        let _ = set_workdir(link_ptr, w_work.as_ptr());
        let _ = set_desc(link_ptr, w_desc.as_ptr());
        let _ = set_icon(link_ptr, w_target.as_ptr(), 0);

        let mut pf_ptr: *mut c_void = null_mut();
        let hr_qi = qi(link_ptr, &IID_IPERSIST_FILE, &mut pf_ptr);
        if hr_qi != S_OK || pf_ptr.is_null() {
            release(link_ptr);
            return Err(format!("QueryInterface(IPersistFile) failed: 0x{:08X}", hr_qi as u32));
        }

        let pf_vtbl = *(pf_ptr as *const *const usize);
        type SaveFn = unsafe extern "system" fn(*mut c_void, *const u16, i32) -> Hresult;
        let pf_release: ReleaseFn = std::mem::transmute(*pf_vtbl.add(2));
        let pf_save: SaveFn = std::mem::transmute(*pf_vtbl.add(6));

        let w_lnk = to_wide(&lnk_path.to_string_lossy());
        let hr_save = pf_save(pf_ptr, w_lnk.as_ptr(), 1);
        pf_release(pf_ptr);
        release(link_ptr);

        if hr_save != S_OK {
            return Err(format!("IPersistFile::Save failed: 0x{:08X}", hr_save as u32));
        }
    }
    Ok(())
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

fn upsert_option_key(path: &Path, key: &str, new_val: &str) -> Result<(), String> {
    let Ok(base) = fs::read_to_string(path) else {
        return Ok(());
    };
    let mut found = false;
    let mut lines = Vec::new();
    for line in base.lines() {
        let trimmed = line.trim_start();
        if !trimmed.starts_with(';')
            && !trimmed.starts_with('#')
            && !trimmed.starts_with('[')
            && let Some((rk, _)) = trimmed.split_once('=')
            && rk.trim().eq_ignore_ascii_case(key)
        {
            if !found {
                lines.push(format!("{} = {new_val}", rk.trim()));
                found = true;
            }
            continue;
        }
        lines.push(line.to_owned());
    }
    if !found {
        lines.push(format!("{key} = {new_val}"));
    }
    fs::write(path, format!("{}\r\n", lines.join("\r\n")))
        .map_err(|e| format!("Failed updating {}: {e}", path.display()))
}

fn register_uninstall_entry(install_dir: &Path) {
    let uninstall_exe = install_dir.join("uninstall.exe");
    if !uninstall_exe.is_file() {
        return;
    }
    let gamesetup_exe = install_dir.join("GameSetup.exe");
    let launch_exe = install_dir.join("launch.exe");
    unsafe {
        let subkey = to_wide(r"Software\Microsoft\Windows\CurrentVersion\Uninstall\EMU-XBOX");
        let mut hkey: *mut c_void = null_mut();
        let mut disp: u32 = 0;
        if RegCreateKeyExW(
            HKEY_CURRENT_USER,
            subkey.as_ptr(),
            0,
            null(),
            0,
            KEY_WRITE,
            null(),
            &mut hkey,
            &mut disp,
        ) != 0
            || hkey.is_null()
        {
            return;
        }
        let set_sz = |name: &str, val: &str| {
            let wn = to_wide(name);
            let wv = to_wide(val);
            let _ = RegSetValueExW(
                hkey,
                wn.as_ptr(),
                0,
                REG_SZ,
                wv.as_ptr().cast(),
                (wv.len() * 2) as u32,
            );
        };
        let set_dword = |name: &str, val: u32| {
            let wn = to_wide(name);
            let bytes = val.to_le_bytes();
            let _ = RegSetValueExW(hkey, wn.as_ptr(), 0, REG_DWORD, bytes.as_ptr(), 4);
        };
        set_sz("DisplayName", "EMU-XBOX v0.0.1");
        set_sz("DisplayVersion", "0.0.1");
        set_sz("Publisher", "EMU-XBOX");
        set_sz("InstallLocation", &install_dir.to_string_lossy());
        set_sz("DisplayIcon", &format!("{},0", launch_exe.display()));
        set_sz("UninstallString", &format!("\"{}\"", uninstall_exe.display()));
        if gamesetup_exe.is_file() {
            set_sz("ModifyPath", &format!("\"{}\"", gamesetup_exe.display()));
            set_dword("NoModify", 0);
        } else {
            set_dword("NoModify", 1);
        }
        set_dword("NoRepair", 1);
        let _ = RegCloseKey(hkey);
    }
}

fn perform_install(cfg: &InstallConfig) -> Result<String, String> {
    let mut log = Vec::new();
    let embedded = detect_embedded_payload();
    let mut _temp_guard: Option<TempStageGuard> = None;

    let effective_source = if let Some(payload) = embedded {
        let mb = payload.len as f64 / (1024.0 * 1024.0);
        if cfg.dry_run {
            log.push(format!("Verified standalone bundled payload ({mb:.2} MB ZIP inside installer)"));
            return Ok(format!(
                "{}\r\nDry-run passed: target install folder = {}, preset = {}",
                log.join("\r\n"),
                cfg.install_dir.display(),
                cfg.preset.label()
            ));
        }
        let (guard, stage_dir) = extract_embedded_payload(payload)?;
        log.push(format!("Unpacked standalone bundled payload ({mb:.2} MB)"));
        _temp_guard = Some(guard);
        stage_dir
    } else {
        cfg.source_root.clone()
    };

    let src_launcher = effective_source.join("launch.exe");
    let src_bin = effective_source.join("runner").join("bin");
    if !src_bin.join("emu-xbox.exe").is_file() {
        let path_str = effective_source.to_string_lossy().to_ascii_lowercase();
        if path_str.contains("\\temp\\") && path_str.contains(".zip") {
            return Err(
                "You ran EMU-XBOX-Setup.exe directly from inside an unextracted ZIP archive.\n\n\
                 Please download the standalone EMU-XBOX-Setup.exe installer from GitHub Releases, \
                 or extract all files from the ZIP before running."
                    .to_owned(),
            );
        }
        return Err(format!(
            "EMU-XBOX runtime payload not found beside installer.\nExpected: {}",
            src_bin.join("emu-xbox.exe").display()
        ));
    }

    let dst_runner = cfg.install_dir.join("runner");
    let dst_bin = dst_runner.join("bin");
    let dst_data = dst_runner.join("data").join("7952987A");
    let dst_cache = dst_runner.join("cache");
    let dst_logs = dst_runner.join("logs");
    let dst_bench = dst_runner.join("bench");

    if !cfg.dry_run {
        fs::create_dir_all(&dst_bin).map_err(|e| format!("Failed to create runner\\bin: {e}"))?;
        fs::create_dir_all(&dst_data).map_err(|e| format!("Failed to create runner\\data: {e}"))?;
        fs::create_dir_all(&dst_cache).map_err(|e| format!("Failed to create runner\\cache: {e}"))?;
        fs::create_dir_all(&dst_logs).map_err(|e| format!("Failed to create runner\\logs: {e}"))?;
        fs::create_dir_all(dst_bench.join("reports")).map_err(|e| format!("Failed to create runner\\bench\\reports: {e}"))?;
        fs::create_dir_all(dst_bench.join("golden")).map_err(|e| format!("Failed to create runner\\bench\\golden: {e}"))?;
        fs::create_dir_all(dst_bench.join("suites")).map_err(|e| format!("Failed to create runner\\bench\\suites: {e}"))?;
    }

    if src_launcher.is_file() {
        copy_file_safe(&src_launcher, &cfg.install_dir.join("launch.exe"), cfg.dry_run)?;
        log.push(format!("Installed launch.exe -> {}", cfg.install_dir.join("launch.exe").display()));
    }
    for helper_exe in ["benchmark.exe", "GameSetup.exe", "uninstall.exe"] {
        if let Some(src_helper) = resolve_source_file(&effective_source, helper_exe) {
            let dst_helper = cfg.install_dir.join(helper_exe);
            copy_file_safe(&src_helper, &dst_helper, cfg.dry_run)?;
            log.push(format!("Installed {helper_exe} -> {}", dst_helper.display()));
        }
    }

    // Seed default benchmark script/suite templates without overwriting user reports or golden saves.
    for (src_rel, dst_rel) in [
        ("runner\\bench\\fresh-boot.script", "fresh-boot.script"),
        ("runner\\bench\\golden-save.script", "golden-save.script"),
        ("runner\\bench\\suite-example.ini", "suite-example.ini"),
        ("presets\\bench-fresh-boot.script", "fresh-boot.script"),
        ("presets\\bench-golden-save.script", "golden-save.script"),
        ("presets\\bench-suite-example.ini", "suite-example.ini"),
    ] {
        let dst_p = dst_bench.join(dst_rel);
        let is_legacy_50s = matches!(dst_rel, "fresh-boot.script" | "golden-save.script")
            && dst_p.is_file()
            && fs::read_to_string(&dst_p).is_ok_and(|s| s.contains("w55.0s mark BENCH_END"));
        if (!dst_p.is_file() || is_legacy_50s)
            && let Some(src_p) = resolve_source_file(&effective_source, src_rel)
        {
            copy_file_safe(&src_p, &dst_p, cfg.dry_run)?;
        }
    }

    // Seed default golden benchmark snapshot if not already present (never overwrite user saves).
    let dst_golden_saves = dst_bench.join("golden").join("default").join("7952987A").join("saves");
    if !dst_golden_saves.is_dir() {
        let src_golden = [
            effective_source.join("runner").join("bench").join("golden").join("default"),
            effective_source.join("presets").join("golden").join("default"),
        ]
        .into_iter()
        .find(|p| p.join("7952987A").join("saves").is_dir());
        if let Some(sg) = src_golden {
            let mut g_count = 0usize;
            copy_dir_recursive(&sg, &dst_bench.join("golden").join("default"), cfg.dry_run, &mut g_count)?;
            log.push(format!("Seeded golden benchmark snapshot ({g_count} files) -> {}", dst_bench.join("golden").join("default").display()));
        }
    }

    // Install presets\ folder so GameSetup.exe can switch between 6GB..16GB+ and UMA Auto presets anytime.
    let src_presets_dir = if effective_source.join("presets").is_dir() {
        Some(effective_source.join("presets"))
    } else if effective_source.join("xbox").join("presets").is_dir() {
        Some(effective_source.join("xbox").join("presets"))
    } else {
        None
    };
    if let Some(sp_dir) = src_presets_dir {
        let mut preset_count = 0usize;
        copy_dir_recursive(&sp_dir, &cfg.install_dir.join("presets"), cfg.dry_run, &mut preset_count)?;
        log.push(format!("Installed {preset_count} hardware preset templates -> {}", cfg.install_dir.join("presets").display()));
    }

    let mut files_copied = 0usize;
    copy_dir_recursive(&src_bin, &dst_bin, cfg.dry_run, &mut files_copied)?;
    log.push(format!("Installed runtime payload ({files_copied} files, zero .pdb) -> {}", dst_bin.display()));

    if let Some(build_txt) = resolve_source_file(&effective_source, "runner\\BUILD.txt") {
        copy_file_safe(&build_txt, &dst_runner.join("BUILD.txt"), cfg.dry_run)?;
    }

    let manifest_path = dst_runner.join("install-manifest.txt");
    let mut created_docs: Vec<String> = fs::read_to_string(&manifest_path)
        .unwrap_or_default()
        .lines()
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty())
        .collect();
    for doc in ["README.md", "CHANGELOG.md", "LICENSE"] {
        if let Some(src_doc) = resolve_source_file(&effective_source, doc) {
            let dst_doc = cfg.install_dir.join(doc);
            let existed_before = dst_doc.is_file();
            copy_file_safe(&src_doc, &dst_doc, cfg.dry_run)?;
            if !existed_before && !created_docs.iter().any(|d| d.eq_ignore_ascii_case(doc)) {
                created_docs.push(doc.to_owned());
            }
        }
    }
    if !cfg.dry_run {
        let _ = fs::write(&manifest_path, format!("{}\r\n", created_docs.join("\r\n")));
    }

    // Install options.ini, controls.ini, and bindings.ini if not already present (preserves user tweaks on upgrade).
    for name in ["options.ini", "controls.ini", "bindings.ini"] {
        let dst = dst_runner.join(name);
        if !dst.is_file() {
            let src = resolve_preset_path(&effective_source, name)
                .or_else(|| {
                    effective_source
                        .join("runner")
                        .join(name)
                        .is_file()
                        .then(|| effective_source.join("runner").join(name))
                });
            if let Some(src) = src {
                copy_file_safe(&src, &dst, cfg.dry_run)?;
                log.push(format!("Installed default {name}"));
            }
        } else {
            log.push(format!("Preserved existing runner\\{name}"));
        }
    }

    // Apply graphics preset (backing up existing settings.ini if present) and sync all preset budget limits.
    if let Some(preset_file) = cfg.preset.filename_for_uma(cfg.total_uma_mb) {
        if let Some(src_preset) = resolve_preset_path(&effective_source, preset_file)
            .or_else(|| resolve_preset_path(&effective_source, "settings-1440p-quality.ini"))
        {
            let dst_settings = dst_data.join("settings.ini");
            if dst_settings.is_file() && !cfg.dry_run {
                let backup = dst_data.join("settings.ini.bak");
                let _ = fs::copy(&dst_settings, &backup);
                log.push("Backed up previous settings.ini -> settings.ini.bak".to_owned());
            }
            copy_file_safe(&src_preset, &dst_settings, cfg.dry_run)?;
            if !cfg.dry_run {
                let opts_file = dst_runner.join("options.ini");
                let (vendor_opts, vendor_settings) =
                    hw_detect::vendor_and_cpu_overrides(&cfg.hw.gpu, cfg.hw.cpu_tuning);
                for &(k, v) in cfg.preset.option_overrides() {
                    let _ = upsert_option_key(&opts_file, k, v);
                }
                for (k, v) in vendor_opts {
                    let _ = upsert_option_key(&opts_file, k, v);
                }
                for (k, v) in vendor_settings {
                    let _ = upsert_option_key(&dst_settings, k, v);
                }
                if cfg.preset == PresetId::UmaAuto && cfg.total_uma_mb >= 28_000 {
                    let screen_h = unsafe { GetSystemMetrics(1) };
                    if screen_h > 0 && screen_h < 1440 {
                        let _ = upsert_option_key(&dst_settings, "resolution", "1920x1080");
                    }
                }
            }
            log.push(format!(
                "Applied preset: {} + {} / {} tuning",
                cfg.preset.label(),
                cfg.hw.gpu.vendor.arch_label(),
                cfg.hw.cpu.topology_label()
            ));
        } else {
            log.push(format!("Warning: preset file {preset_file} not found in package; skipped."));
        }
    } else {
        log.push("Kept existing settings.ini (upgrade mode)".to_owned());
    }

    // Link external game folder via runner\game_dir.txt (never copies 100+ GB!).
    let local_game = cfg.install_dir.join("game").join("game_scarlett_master.exe");
    if let Some(gdir) = &cfg.game_dir {
        let cleaned = gdir.to_string_lossy().trim().to_owned();
        if !cleaned.is_empty() {
            let gpath = PathBuf::from(&cleaned);
            let resolved = if gpath.is_file() {
                gpath.parent().unwrap_or(&gpath).to_path_buf()
            } else {
                gpath
            };
            let exe_check = resolved.join("game_scarlett_master.exe");
            if same_path(&resolved, &cfg.install_dir.join("game")) {
                log.push(format!("Using local game folder: {}", resolved.display()));
            } else {
                if !cfg.dry_run {
                    fs::write(dst_runner.join("game_dir.txt"), format!("{}\r\n", resolved.display()))
                        .map_err(|e| format!("Failed to write runner\\game_dir.txt: {e}"))?;
                }
                if exe_check.is_file() {
                    log.push(format!("Linked game folder (zero-copy) -> {}", resolved.display()));
                } else {
                    log.push(format!(
                        "Saved game folder path ({}) — place game_scarlett_master.exe there before launching.",
                        resolved.display()
                    ));
                }
            }
        }
    } else if local_game.is_file() {
        log.push(format!("Detected existing game executable at {}", local_game.display()));
    } else if let Ok(existing) = fs::read_to_string(dst_runner.join("game_dir.txt"))
        && !existing.trim().is_empty()
    {
        log.push(format!("Preserved existing linked game folder -> {}", existing.trim()));
    } else {
        log.push("Note: No game folder set yet — place files in game\\ or run EMU-XBOX-Setup.exe again.".to_owned());
    }

    // Confirm warm cache & saves preservation.
    if dst_cache.join("pipelines").is_dir() {
        log.push("Preserved existing warm shader & pipeline cache (zero rebuild).".to_owned());
    }
    if dst_data.join("storage").is_dir() {
        log.push("Preserved existing game saves in runner\\data\\7952987A\\storage.".to_owned());
    }

    // Create Windows shortcuts via native COM IShellLinkW & register per-user uninstaller.
    let target_exe = cfg.install_dir.join("launch.exe");
    let gamesetup_exe = cfg.install_dir.join("GameSetup.exe");
    let uninstall_exe = cfg.install_dir.join("uninstall.exe");
    if cfg.desktop_shortcut && !cfg.dry_run {
        if let Some(desktop) = known_folder(CSIDL_DESKTOPDIRECTORY) {
            let lnk = desktop.join("EMU-XBOX.lnk");
            create_shortcut(&lnk, &target_exe, &cfg.install_dir, "EMU-XBOX Launcher")?;
            log.push(format!("Created Desktop shortcut -> {}", lnk.display()));
        }
    }
    if cfg.start_menu_shortcut && !cfg.dry_run {
        if let Some(programs) = known_folder(CSIDL_PROGRAMS) {
            let sm_dir = programs.join("EMU-XBOX");
            let lnk = sm_dir.join("EMU-XBOX.lnk");
            create_shortcut(&lnk, &target_exe, &cfg.install_dir, "EMU-XBOX Launcher")?;
            if gamesetup_exe.is_file() {
                let _ = create_shortcut(&sm_dir.join("EMU-XBOX Game Setup.lnk"), &gamesetup_exe, &cfg.install_dir, "EMU-XBOX Pre-Launch Game Options");
            }
            if uninstall_exe.is_file() {
                let _ = create_shortcut(&sm_dir.join("Uninstall EMU-XBOX.lnk"), &uninstall_exe, &cfg.install_dir, "Uninstall EMU-XBOX Runtime");
            }
            log.push(format!("Created Start Menu shortcuts -> {}", sm_dir.display()));
        }
    }
    if !cfg.dry_run && (cfg.desktop_shortcut || cfg.start_menu_shortcut) {
        register_uninstall_entry(&cfg.install_dir);
    }

    if cfg.apply_nv_profile && cfg.hw.gpu.vendor.is_nvidia() && !cfg.dry_run {
        maybe_apply_nvidia_shader_heap(&dst_bin.join("emu-xbox.exe"), &mut log);
    }

    Ok(log.join("\r\n"))
}

// ============================================================================
// Native Win32 GUI Wizard
// ============================================================================

const ID_EDIT_INSTALL: i32 = 101;
const ID_BTN_BROWSE_INSTALL: i32 = 102;
const ID_EDIT_GAME: i32 = 103;
const ID_BTN_BROWSE_GAME: i32 = 104;
const ID_CHK_DESKTOP: i32 = 106;
const ID_CHK_STARTMENU: i32 = 107;
const ID_BTN_INSTALL: i32 = 108;
const ID_BTN_CLOSE: i32 = 109;
const ID_EDIT_LOG: i32 = 110;
const ID_CHK_NVPROFILE: i32 = 111;
const ID_CB_RAM_TIER: i32 = 112;
const ID_CB_VRAM_TIER: i32 = 113;
const ID_CB_RES: i32 = 114;
const ID_CHK_4K_TEST: i32 = 115;
const ID_CHK_UNSAFE: i32 = 116;
const ID_CHK_KEEP_SETTINGS: i32 = 117;

static INST_SYNCING: AtomicBool = AtomicBool::new(false);
static INST_COMBO_ITEMS: OnceLock<Mutex<HashMap<i32, Vec<(String, String)>>>> = OnceLock::new();

fn inst_combo_map() -> &'static Mutex<HashMap<i32, Vec<(String, String)>>> {
    INST_COMBO_ITEMS.get_or_init(|| Mutex::new(HashMap::new()))
}

const INST_RESOLUTIONS: &[(&str, &str)] = &[
    ("1280x720", "1280x720 (HD Ready)"),
    ("1664x936", "1664x936 (Series S)"),
    ("1920x1080", "1920x1080 (Full HD)"),
    ("2560x1080", "2560x1080 (Ultrawide FHD)"),
    ("2560x1440", "2560x1440 (2K)"),
    ("3440x1440", "3440x1440 (Ultrawide 2K)"),
    ("3840x1600", "3840x1600 (Ultrawide 4K)"),
    ("5120x1440", "5120x1440 (Super Ultrawide)"),
    ("3840x2160", "3840x2160 (4K)"),
];

fn inst_texture_detail(drop: u32) -> &'static str {
    match drop {
        0 => "full",
        1 => "1 level down",
        _ => "2 levels down",
    }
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

fn inst_is_checked(hwnd: Hwnd, id: i32) -> bool {
    unsafe {
        let h = GetDlgItem(hwnd, id);
        !h.is_null() && SendMessageW(h, BM_GETCHECK, 0, 0) == BST_CHECKED as isize
    }
}

fn inst_repopulate(hwnd: Hwnd, id: i32, items: &[(String, String)], preferred: &str) -> String {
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
        if let Ok(mut map) = inst_combo_map().lock() {
            map.insert(id, items.to_vec());
        }
        if !items.is_empty() {
            SendMessageW(cb, CB_SETCURSEL, sel, 0);
            items[sel].0.clone()
        } else {
            String::new()
        }
    }
}

fn inst_read_combo(hwnd: Hwnd, id: i32) -> String {
    let sel = unsafe {
        let cb = GetDlgItem(hwnd, id);
        if cb.is_null() { 0 } else { SendMessageW(cb, CB_GETCURSEL, 0, 0).max(0) as usize }
    };
    if let Ok(map) = inst_combo_map().lock()
        && let Some(items) = map.get(&id)
    {
        return items.get(sel).or_else(|| items.first()).map(|(v, _)| v.clone()).unwrap_or_default();
    }
    String::new()
}

fn inst_ram_items(caps: &safeguards::HardwareCaps, on: bool) -> Vec<(String, String)> {
    let det = safeguards::RamTier::detect(caps.os_ram_mb);
    safeguards::RamTier::ALL.iter().copied()
        .filter(|t| safeguards::is_tier_allowed(det.rank(), t.rank(), on))
        .map(|t| (t.key().to_owned(), t.label().to_owned()))
        .collect()
}

fn inst_vram_items(caps: &safeguards::HardwareCaps, on: bool) -> Vec<(String, String)> {
    let det = safeguards::VramTier::detect(caps.is_uma, caps.dedicated_mb, caps.total_uma_mb);
    safeguards::VramTier::ALL.iter().copied()
        .filter(|t| if *t == safeguards::VramTier::UmaAuto { caps.is_uma } else { safeguards::is_tier_allowed(det.rank(), t.rank(), on) })
        .map(|t| (t.key().to_owned(), t.label().to_owned()))
        .collect()
}

fn inst_res_items(caps: &safeguards::HardwareCaps, vram: safeguards::VramTier, on: bool, four_k: bool) -> Vec<(String, String)> {
    if four_k {
        return vec![("3840x2160".to_owned(), "3840x2160 (4K — Benchmark Mode)".to_owned())];
    }
    INST_RESOLUTIONS
        .iter()
        .filter(|(val, _)| {
            let tier = safeguards::ResolutionTier::parse_resolution(val)
                .unwrap_or(safeguards::ResolutionTier::P1080);
            safeguards::is_resolution_allowed(caps, vram, tier, on, false)
        })
        .map(|(val, label)| ((*val).to_owned(), (*label).to_owned()))
        .collect()
}

fn inst_sync(hwnd: Hwnd, ui: &UiState, init: bool) {
    if INST_SYNCING.swap(true, Ordering::SeqCst) {
        return;
    }
    let caps = caps_from_hw(&ui.hw);
    let safeguards_on = !inst_is_checked(hwnd, ID_CHK_UNSAFE);
    let four_k_test = inst_is_checked(hwnd, ID_CHK_4K_TEST);
    let keep = inst_is_checked(hwnd, ID_CHK_KEEP_SETTINGS);

    let ram_items = inst_ram_items(&caps, safeguards_on);
    let pref_ram = if init {
        safeguards::RamTier::detect(caps.os_ram_mb).key().to_owned()
    } else {
        inst_read_combo(hwnd, ID_CB_RAM_TIER)
    };
    let ram_key = inst_repopulate(hwnd, ID_CB_RAM_TIER, &ram_items, &pref_ram);
    let ram = safeguards::RamTier::from_key(&ram_key)
        .unwrap_or_else(|| safeguards::RamTier::detect(caps.os_ram_mb));

    let vram_items = inst_vram_items(&caps, safeguards_on);
    let pref_vram = if init {
        safeguards::VramTier::detect(caps.is_uma, caps.dedicated_mb, caps.total_uma_mb).key().to_owned()
    } else {
        inst_read_combo(hwnd, ID_CB_VRAM_TIER)
    };
    let vram_key = inst_repopulate(hwnd, ID_CB_VRAM_TIER, &vram_items, &pref_vram);
    let vram = safeguards::VramTier::from_key(&vram_key)
        .unwrap_or_else(|| safeguards::VramTier::detect(caps.is_uma, caps.dedicated_mb, caps.total_uma_mb));

    let total_uma = if caps.total_uma_mb > 0 { caps.total_uma_mb } else { caps.os_ram_mb };
    let res_items = inst_res_items(&caps, vram, safeguards_on, four_k_test);
    let pref_res = if init {
        safeguards::max_resolution_for(vram, total_uma).resolution_str().to_owned()
    } else {
        inst_read_combo(hwnd, ID_CB_RES)
    };
    let res_str = inst_repopulate(hwnd, ID_CB_RES, &res_items, &pref_res);
    let res = safeguards::ResolutionTier::parse_resolution(&res_str)
        .unwrap_or(safeguards::ResolutionTier::P1080);

    unsafe {
        for id in [ID_CB_RAM_TIER, ID_CB_VRAM_TIER] {
            let h = GetDlgItem(hwnd, id);
            if !h.is_null() { EnableWindow(h, if keep { 0 } else { 1 }); }
        }
        let hres = GetDlgItem(hwnd, ID_CB_RES);
        if !hres.is_null() { EnableWindow(hres, if keep || four_k_test { 0 } else { 1 }); }
        let h4k = GetDlgItem(hwnd, ID_CHK_4K_TEST);
        if !h4k.is_null() { EnableWindow(h4k, if keep { 0 } else { 1 }); }
    }

    if !init {
        let plan = safeguards::derive_plan(&caps, ram, vram, res, four_k_test);
        let budget = if plan.card_budget_mb == 0 { "auto".to_owned() } else { format!("{} MB", plan.card_budget_mb) };
        let stream = if plan.stream_budget_mb == 0 { "default".to_owned() } else { format!("{} MB", plan.stream_budget_mb) };
        let mode = if keep {
            "Runtime upgrade mode: existing settings.ini will be preserved.".to_owned()
        } else if four_k_test {
            format!("4K Output Test: 3840x2160 Quality (FG off, Series X) • WDDM VRAM {budget} • Stream {stream}")
        } else if !safeguards_on {
            format!("Safeguards DISABLED: {} • {} • {} • WDDM VRAM {budget}", ram.label(), vram.label(), res.resolution_str())
        } else {
            format!("Safe preset: {} • {} • {} • WDDM VRAM {budget} • Stream {stream}", plan.console, plan.resolution.resolution_str(), plan.upscaler_mode)
        };
        set_control_text(hwnd, ID_EDIT_LOG, &mode);
    }

    INST_SYNCING.store(false, Ordering::SeqCst);
}

struct UiState {
    hw: hw_detect::HardwareReport,
    recommended_preset: PresetId,
    source_root: PathBuf,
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

unsafe extern "system" fn wnd_proc(hwnd: Hwnd, msg: u32, w_param: Wparam, l_param: Lparam) -> Lresult {
    match msg {
        WM_CREATE => {
            let Some(ui) = UI.get() else {
                return 0;
            };
            let hinst = unsafe { GetModuleHandleW(null()) };
            let default_install = if ui.source_root.join("game").join("game_scarlett_master.exe").is_file() {
                ui.source_root.clone()
            } else {
                PathBuf::from(r"C:\Games\EMU-XBOX")
            };
            let default_game = if default_install.join("game").join("game_scarlett_master.exe").is_file() {
                default_install.join("game").to_string_lossy().into_owned()
            } else {
                String::new()
            };

            unsafe {
                make_child(
                    hwnd, hinst, "STATIC", "EMU-XBOX v0.0.1 — Multi-Vendor DirectX 12 & Direct-UMA Setup",
                    SS_NOPREFIX, 0, 18, 12, 724, 26, 0, ui.font_title,
                );
                let subtitle = if detect_embedded_payload().is_some() {
                    "Self-contained installer • Preserves saves & caches • Everything stays inside install folder • No game files"
                } else {
                    "Zero-dependency installer • Preserves saves & caches • Everything stays inside install folder • No game files"
                };
                make_child(
                    hwnd, hinst, "STATIC",
                    subtitle,
                    SS_NOPREFIX, 0, 18, 40, 724, 18, 0, ui.font_regular,
                );

                // Hardware detection group
                make_child(hwnd, hinst, "BUTTON", "Detected Hardware (GPU && CPU)", BS_GROUPBOX, 0, 16, 64, 728, 92, 0, ui.font_bold);
                make_child(hwnd, hinst, "STATIC", &ui.hw.summary_line, SS_NOPREFIX, 0, 28, 82, 704, 18, 0, ui.font_bold);
                make_child(hwnd, hinst, "STATIC", &ui.hw.cpu_line, SS_NOPREFIX, 0, 28, 102, 704, 18, 0, ui.font_regular);
                let advice_or_warn = ui.hw.warning_line.as_deref().unwrap_or(&ui.hw.advice_line);
                make_child(hwnd, hinst, "STATIC", advice_or_warn, SS_NOPREFIX, 0, 28, 122, 704, 28, 0, ui.font_regular);

                // Install destination
                make_child(hwnd, hinst, "STATIC", "Install Folder (where launch.exe & runner\\ will live):", SS_NOPREFIX, 0, 18, 166, 724, 18, 0, ui.font_bold);
                make_child(
                    hwnd, hinst, "EDIT", &default_install.to_string_lossy(),
                    WS_TABSTOP | WS_BORDER | ES_AUTOHSCROLL, WS_EX_CLIENTEDGE,
                    18, 186, 620, 26, ID_EDIT_INSTALL, ui.font_regular,
                );
                make_child(
                    hwnd, hinst, "BUTTON", "Browse...",
                    WS_TABSTOP | BS_PUSHBUTTON, 0,
                    646, 185, 98, 28, ID_BTN_BROWSE_INSTALL, ui.font_regular,
                );

                // Game folder (optional zero-copy link)
                make_child(
                    hwnd, hinst, "STATIC",
                    "Existing Game Folder (contains game_scarlett_master.exe — linked without copying):",
                    SS_NOPREFIX, 0, 18, 222, 724, 18, 0, ui.font_bold,
                );
                make_child(
                    hwnd, hinst, "EDIT", &default_game,
                    WS_TABSTOP | WS_BORDER | ES_AUTOHSCROLL, WS_EX_CLIENTEDGE,
                    18, 242, 620, 26, ID_EDIT_GAME, ui.font_regular,
                );
                make_child(
                    hwnd, hinst, "BUTTON", "Browse...",
                    WS_TABSTOP | BS_PUSHBUTTON, 0,
                    646, 241, 98, 28, ID_BTN_BROWSE_GAME, ui.font_regular,
                );

                // Shared RAM / VRAM / Resolution Preset Combo
                make_child(hwnd, hinst, "STATIC", "RAM:", SS_NOPREFIX, 0, 18, 282, 38, 18, 0, ui.font_bold);
                make_child(
                    hwnd, hinst, "COMBOBOX", "",
                    WS_TABSTOP | CBS_DROPDOWNLIST | WS_VSCROLL, 0,
                    58, 278, 168, 220, ID_CB_RAM_TIER, ui.font_regular,
                );
                make_child(hwnd, hinst, "STATIC", "VRAM:", SS_NOPREFIX, 0, 238, 282, 44, 18, 0, ui.font_bold);
                make_child(
                    hwnd, hinst, "COMBOBOX", "",
                    WS_TABSTOP | CBS_DROPDOWNLIST | WS_VSCROLL, 0,
                    284, 278, 186, 220, ID_CB_VRAM_TIER, ui.font_regular,
                );
                make_child(hwnd, hinst, "STATIC", "Res:", SS_NOPREFIX, 0, 482, 282, 34, 18, 0, ui.font_bold);
                make_child(
                    hwnd, hinst, "COMBOBOX", "",
                    WS_TABSTOP | CBS_DROPDOWNLIST | WS_VSCROLL, 0,
                    518, 278, 226, 220, ID_CB_RES, ui.font_regular,
                );
                make_child(
                    hwnd, hinst, "BUTTON", "Benchmark Mode (4K Output Test)",
                    WS_TABSTOP | BS_AUTOCHECKBOX, 0,
                    18, 306, 236, 22, ID_CHK_4K_TEST, ui.font_bold,
                );
                make_child(
                    hwnd, hinst, "BUTTON", "Disable safeguards",
                    WS_TABSTOP | BS_AUTOCHECKBOX, 0,
                    264, 306, 148, 22, ID_CHK_UNSAFE, ui.font_regular,
                );
                make_child(
                    hwnd, hinst, "BUTTON", "Keep existing settings.ini (upgrade runtime only)",
                    WS_TABSTOP | BS_AUTOCHECKBOX, 0,
                    420, 306, 324, 22, ID_CHK_KEEP_SETTINGS, ui.font_regular,
                );
                inst_sync(hwnd, ui, true);

                // Shortcuts
                let chk_d = make_child(
                    hwnd, hinst, "BUTTON", "Create Desktop shortcut (EMU-XBOX)",
                    WS_TABSTOP | BS_AUTOCHECKBOX, 0,
                    18, 334, 250, 24, ID_CHK_DESKTOP, ui.font_regular,
                );
                SendMessageW(chk_d, BM_SETCHECK, BST_CHECKED, 0);

                let chk_s = make_child(
                    hwnd, hinst, "BUTTON", "Create Start Menu shortcut",
                    WS_TABSTOP | BS_AUTOCHECKBOX, 0,
                    274, 334, 200, 24, ID_CHK_STARTMENU, ui.font_regular,
                );
                SendMessageW(chk_s, BM_SETCHECK, BST_CHECKED, 0);

                if ui.hw.gpu.vendor.is_nvidia() {
                    let chk_nv = make_child(
                        hwnd, hinst, "BUTTON", "Apply NVIDIA 2 GB Shader Heap Profile",
                        WS_TABSTOP | BS_AUTOCHECKBOX, 0,
                        482, 334, 262, 24, ID_CHK_NVPROFILE, ui.font_regular,
                    );
                    SendMessageW(chk_nv, BM_SETCHECK, BST_CHECKED, 0);
                }

                // Status log box
                let ready_msg = if let Some(p) = detect_embedded_payload() {
                    format!(
                        "Standalone installer ready ({:.1} MB runtime bundled).\r\nExisting runner\\data\\7952987A\\storage saves and runner\\cache\\ shader caches are always preserved.",
                        p.len as f64 / (1024.0 * 1024.0)
                    )
                } else {
                    "Ready to install EMU-XBOX.\r\nExisting runner\\data\\7952987A\\storage saves and runner\\cache\\ shader caches are always preserved.".to_owned()
                };
                make_child(
                    hwnd, hinst, "EDIT",
                    &ready_msg,
                    WS_BORDER | ES_MULTILINE | ES_READONLY | WS_VSCROLL, WS_EX_CLIENTEDGE,
                    18, 368, 726, 134, ID_EDIT_LOG, ui.font_regular,
                );

                // Buttons
                make_child(
                    hwnd, hinst, "BUTTON", "Install EMU-XBOX",
                    WS_TABSTOP | BS_DEFPUSHBUTTON, 0,
                    496, 514, 142, 34, ID_BTN_INSTALL, ui.font_bold,
                );
                make_child(
                    hwnd, hinst, "BUTTON", "Close",
                    WS_TABSTOP | BS_PUSHBUTTON, 0,
                    646, 514, 98, 34, ID_BTN_CLOSE, ui.font_regular,
                );
            }
            0
        }
        WM_CTLCOLORSTATIC => {
            unsafe {
                SetBkMode(w_param as *mut c_void, TRANSPARENT);
                GetSysColorBrush(COLOR_BTNFACE as i32) as Lresult
            }
        }
        WM_COMMAND => {
            let id = (w_param & 0xFFFF) as i32;
            let notify = ((w_param >> 16) & 0xFFFF) as u32;
            if notify == CBN_SELCHANGE {
                if let Some(ui) = UI.get()
                    && matches!(id, ID_CB_RAM_TIER | ID_CB_VRAM_TIER | ID_CB_RES)
                {
                    inst_sync(hwnd, ui, false);
                }
                return 0;
            }
            match id {
                ID_CHK_4K_TEST | ID_CHK_UNSAFE | ID_CHK_KEEP_SETTINGS => {
                    if let Some(ui) = UI.get() {
                        inst_sync(hwnd, ui, false);
                    }
                }
                ID_BTN_BROWSE_INSTALL => {
                    if let Some(p) = browse_folder(hwnd, "Select EMU-XBOX installation folder") {
                        set_control_text(hwnd, ID_EDIT_INSTALL, &p.to_string_lossy());
                    }
                }
                ID_BTN_BROWSE_GAME => {
                    if let Some(p) = browse_folder(hwnd, "Select folder containing game_scarlett_master.exe") {
                        set_control_text(hwnd, ID_EDIT_GAME, &p.to_string_lossy());
                    }
                }
                ID_BTN_INSTALL => {
                    let Some(ui) = UI.get() else { return 0 };
                    let install_text = get_control_text(hwnd, ID_EDIT_INSTALL);
                    if install_text.trim().is_empty() {
                        let m = to_wide("Please choose an installation folder.");
                        let t = to_wide("EMU-XBOX Setup");
                        unsafe { MessageBoxW(hwnd, m.as_ptr(), t.as_ptr(), MB_OK | MB_ICONERROR); }
                        return 0;
                    }
                    let game_text = get_control_text(hwnd, ID_EDIT_GAME);
                    let safeguards_on = !inst_is_checked(hwnd, ID_CHK_UNSAFE);
                    let four_k_test = inst_is_checked(hwnd, ID_CHK_4K_TEST);
                    let keep_existing = inst_is_checked(hwnd, ID_CHK_KEEP_SETTINGS);
                    let caps = caps_from_hw(&ui.hw);
                    let ram_key = inst_read_combo(hwnd, ID_CB_RAM_TIER);
                    let vram_key = inst_read_combo(hwnd, ID_CB_VRAM_TIER);
                    let ram_tier = safeguards::RamTier::from_key(&ram_key)
                        .unwrap_or_else(|| safeguards::RamTier::detect(caps.os_ram_mb));
                    let vram_tier = safeguards::VramTier::from_key(&vram_key)
                        .unwrap_or_else(|| safeguards::VramTier::detect(caps.is_uma, caps.dedicated_mb, caps.total_uma_mb));
                    let res_str = inst_read_combo(hwnd, ID_CB_RES);
                    let res_tier = safeguards::ResolutionTier::parse_resolution(&res_str)
                        .unwrap_or(safeguards::ResolutionTier::P1080);
                    let plan = safeguards::derive_plan(&caps, ram_tier, vram_tier, res_tier, four_k_test);
                    let preset = if keep_existing {
                        PresetId::KeepExisting
                    } else if four_k_test {
                        PresetId::Quality4K
                    } else {
                        ui.recommended_preset
                    };
                    let desktop = unsafe { SendMessageW(GetDlgItem(hwnd, ID_CHK_DESKTOP), BM_GETCHECK, 0, 0) } == BST_CHECKED as isize;
                    let start_menu = unsafe { SendMessageW(GetDlgItem(hwnd, ID_CHK_STARTMENU), BM_GETCHECK, 0, 0) } == BST_CHECKED as isize;
                    let apply_nv = if ui.hw.gpu.vendor.is_nvidia() {
                        unsafe {
                            let h = GetDlgItem(hwnd, ID_CHK_NVPROFILE);
                            !h.is_null() && SendMessageW(h, BM_GETCHECK, 0, 0) == BST_CHECKED as isize
                        }
                    } else {
                        false
                    };

                    let btn = unsafe { GetDlgItem(hwnd, ID_BTN_INSTALL) };
                    unsafe { EnableWindow(btn, 0); }
                    set_control_text(hwnd, ID_EDIT_LOG, "Extracting and installing EMU-XBOX runtime and presets...");
                    unsafe { UpdateWindow(hwnd); }

                    let cfg = InstallConfig {
                        hw: &ui.hw,
                        source_root: ui.source_root.clone(),
                        install_dir: PathBuf::from(install_text.trim()),
                        game_dir: (!game_text.trim().is_empty()).then(|| PathBuf::from(game_text.trim())),
                        preset,
                        total_uma_mb: ui.hw.total_uma_mb,
                        desktop_shortcut: desktop,
                        start_menu_shortcut: start_menu,
                        apply_nv_profile: apply_nv,
                        dry_run: false,
                    };

                    match perform_install(&cfg) {
                        Ok(summary) => {
                            if !keep_existing {
                                let opts_file = cfg.install_dir.join("runner").join("options.ini");
                                let settings_file = cfg.install_dir.join("runner").join("data").join("7952987A").join("settings.ini");
                                let _ = upsert_option_key(&opts_file, "configured", "1");
                                let _ = upsert_option_key(&opts_file, "safeguards", if safeguards_on { "on" } else { "off" });
                                let _ = upsert_option_key(&opts_file, "four_k_output_test", if four_k_test { "on" } else { "off" });
                                let _ = upsert_option_key(&opts_file, "ram_tier", ram_tier.key());
                                let _ = upsert_option_key(&opts_file, "vram_tier", vram_tier.key());
                                let _ = upsert_option_key(&opts_file, "console", plan.console);
                                let _ = upsert_option_key(&opts_file, "uma_mode", plan.uma_mode);
                                let _ = upsert_option_key(&opts_file, "card_budget", &if plan.card_budget_mb == 0 { "default".to_owned() } else { plan.card_budget_mb.to_string() });
                                let _ = upsert_option_key(&opts_file, "stream_budget", &if plan.stream_budget_mb == 0 { "default".to_owned() } else { plan.stream_budget_mb.to_string() });
                                let _ = upsert_option_key(&opts_file, "ram_budget", &if plan.ram_budget_mb == 0 { "default".to_owned() } else { plan.ram_budget_mb.to_string() });
                                let _ = upsert_option_key(&opts_file, "kept_mips_mb", &if plan.kept_mips_mb == 0 { "default".to_owned() } else { plan.kept_mips_mb.to_string() });
                                let _ = upsert_option_key(&opts_file, "alias_share", plan.alias_share);
                                let _ = upsert_option_key(&opts_file, "drawn_cap", &plan.drawn_cap.to_string());
                                let _ = upsert_option_key(&opts_file, "purge_dxil", plan.purge_dxil);
                                let saved_res = if four_k_test { "3840x2160" } else { res_str.as_str() };
                                let _ = upsert_option_key(&settings_file, "resolution", saved_res);
                                let _ = upsert_option_key(&settings_file, "upscaler_mode", plan.upscaler_mode);
                                let _ = upsert_option_key(&settings_file, "texture_detail", if four_k_test { "full" } else { inst_texture_detail(plan.texture_drop) });
                                if four_k_test {
                                    let _ = upsert_option_key(&settings_file, "frame_generation", "off");
                                }
                            }
                            let full = format!("Installation complete!\r\n\r\n{summary}");
                            set_control_text(hwnd, ID_EDIT_LOG, &full);
                            unsafe {
                                EnableWindow(btn, 0);
                                ShowWindow(btn, SW_HIDE);
                                let close_btn = GetDlgItem(hwnd, ID_BTN_CLOSE);
                                set_control_text(hwnd, ID_BTN_CLOSE, "Finish");
                                if !close_btn.is_null() {
                                    SetFocus(close_btn);
                                }
                            }
                            let m = to_wide("EMU-XBOX installed successfully!\n\n• Run launch.exe (or your EMU-XBOX shortcut) to play.\n• Run GameSetup.exe anytime to change resolution, FSR, or GPU memory options before launching.\n• Run uninstall.exe to cleanly remove EMU-XBOX without touching your game files.");
                            let t = to_wide("EMU-XBOX Setup Complete");
                            unsafe { MessageBoxW(hwnd, m.as_ptr(), t.as_ptr(), MB_OK | MB_ICONINFORMATION); }
                        }
                        Err(err) => {
                            set_control_text(hwnd, ID_EDIT_LOG, &format!("Install failed:\r\n{err}"));
                            let m = to_wide(&err);
                            let t = to_wide("EMU-XBOX Setup Error");
                            unsafe {
                                MessageBoxW(hwnd, m.as_ptr(), t.as_ptr(), MB_OK | MB_ICONERROR);
                                EnableWindow(btn, 1);
                            }
                        }
                    }
                }
                ID_BTN_CLOSE => {
                    unsafe { DestroyWindow(hwnd); }
                }
                _ => {}
            }
            0
        }
        WM_DESTROY => {
            unsafe { PostQuitMessage(0); }
            0
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, w_param, l_param) },
    }
}

fn run_gui(hw: hw_detect::HardwareReport, source_root: PathBuf) -> i32 {
    let recommended_preset = preset_from_tier(hw.tier);
    let dpi = enable_dpi_awareness();
    unsafe {
        let _ = CoInitializeEx(null_mut(), COINIT_APARTMENTTHREADED);
        let base_w = 760;
        let base_h = 564;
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
        let fh = -(13.5 * scale).round() as i32;
        let th = -(19.0 * scale).round() as i32;
        let font_regular = CreateFontW(fh, 0, 0, 0, 400, 0, 0, 0, 1, 0, 0, 5, 0, face.as_ptr());
        let font_bold = CreateFontW(fh, 0, 0, 0, 600, 0, 0, 0, 1, 0, 0, 5, 0, face.as_ptr());
        let font_title = CreateFontW(th, 0, 0, 0, 700, 0, 0, 0, 1, 0, 0, 5, 0, face.as_ptr());

        let _ = UI.set(UiState {
            hw,
            recommended_preset,
            source_root,
            font_regular,
            font_bold,
            font_title,
            scale,
        });

        let hinst = GetModuleHandleW(null());
        let class_name = to_wide("XBOX_SETUP_WND");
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

        let title = to_wide("EMU-XBOX v0.0.1 Setup");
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

// ============================================================================
// Entry Point (CLI Unattended Mode + GUI Wizard)
// ============================================================================

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let hw = hw_detect::detect_hardware();
    let recommended_preset = preset_from_tier(hw.tier);
    let source_root = find_source_root();

    if args.is_empty() {
        std::process::exit(run_gui(hw, source_root));
    }

    // CLI mode: attach to parent console so output is visible in PowerShell/CMD.
    unsafe {
        let _ = AttachConsole(ATTACH_PARENT_PROCESS);
    }

    let mut install_dir: Option<PathBuf> = None;
    let mut game_dir: Option<PathBuf> = None;
    let mut preset = recommended_preset;
    let mut desktop = true;
    let mut start_menu = true;
    let mut apply_nv_profile = false;
    let mut dry_run = false;
    let mut probe_only = false;

    let mut i = 0;
    while i < args.len() {
        match args[i].to_ascii_lowercase().as_str() {
            "--probe" | "-p" => probe_only = true,
            "--dry-run" => dry_run = true,
            "--nv-profile" => apply_nv_profile = true,
            "--no-desktop-shortcut" => desktop = false,
            "--no-start-menu" => start_menu = false,
            "--no-shortcuts" => {
                desktop = false;
                start_menu = false;
            }
            "--install-dir" | "-d" if i + 1 < args.len() => {
                i += 1;
                install_dir = Some(PathBuf::from(&args[i]));
            }
            "--game-dir" | "-g" if i + 1 < args.len() => {
                i += 1;
                game_dir = Some(PathBuf::from(&args[i]));
            }
            "--preset" if i + 1 < args.len() => {
                i += 1;
                if args[i].eq_ignore_ascii_case("auto") || args[i].eq_ignore_ascii_case("recommended") {
                    preset = recommended_preset;
                } else {
                    match PresetId::parse_cli(&args[i]) {
                        Some(p) => preset = p,
                        None => {
                            eprintln!("Unknown preset '{}'. Valid: auto, uma-auto, 6gb, 8gb, 8gb-quality, 12gb, 16gb, 4k, keep", args[i]);
                            std::process::exit(2);
                        }
                    }
                }
            }
            "--version" | "-v" => {
                println!("EMU-XBOX-Setup v0.0.1");
                std::process::exit(0);
            }
            "--help" | "-h" => {
                println!("EMU-XBOX-Setup.exe v0.0.1 — Native Windows Installer for EMU-XBOX");
                println!("Run with no arguments to launch the GUI wizard.");
                println!("CLI flags:");
                println!("  --probe                           Print detected GPU/CPU/VRAM/UMA/RAM info");
                println!("  --install-dir <path>              Target EMU-XBOX install folder");
                println!("  --game-dir <path>                 Optional existing game folder (zero-copy link)");
                println!("  --preset <auto|uma-auto|6gb|8gb|8gb-quality|12gb|16gb|4k|keep>");
                println!("  --nv-profile                      Apply NVIDIA 2 GB shader heap profile (Admin UAC)");
                println!("  --no-desktop-shortcut             Skip Desktop .lnk creation");
                println!("  --no-start-menu                   Skip Start Menu .lnk creation");
                println!("  --no-shortcuts                    Skip all shortcuts");
                println!("  --dry-run                         Validate payload without writing files");
                std::process::exit(0);
            }
            other => {
                eprintln!("Unknown argument: {other}");
                std::process::exit(2);
            }
        }
        i += 1;
    }

    println!("EMU-XBOX Hardware Probe:");
    println!("  {}", hw.summary_line);
    println!("  {}", hw.cpu_line);
    println!("  {}", hw.advice_line);
    if let Some(w) = &hw.warning_line {
        println!("  WARNING: {w}");
    }
    println!("  Recommended preset: {}", recommended_preset.label());
    println!(
        "  Vendor: {} | DXR 1.1: {} | Enhanced Barriers: {}",
        hw.gpu.vendor.arch_label(),
        hw.gpu.dxr_11,
        hw.gpu.enhanced_barriers
    );

    if probe_only {
        std::process::exit(0);
    }

    let Some(install_dir) = install_dir else {
        eprintln!("Missing --install-dir <path> for CLI install (or run without arguments for GUI).");
        std::process::exit(2);
    };

    let cfg = InstallConfig {
        hw: &hw,
        source_root,
        install_dir,
        game_dir,
        preset,
        total_uma_mb: hw.total_uma_mb,
        desktop_shortcut: desktop,
        start_menu_shortcut: start_menu,
        apply_nv_profile,
        dry_run,
    };

    match perform_install(&cfg) {
        Ok(summary) => {
            println!("\nEMU-XBOX install succeeded:\n{summary}");
            std::process::exit(0);
        }
        Err(err) => {
            eprintln!("\nEMU-XBOX install failed:\n{err}");
            std::process::exit(1);
        }
    }
}
