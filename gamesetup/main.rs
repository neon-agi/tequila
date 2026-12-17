#![windows_subsystem = "windows"]

//! GameSetup.exe — Native zero-dependency pre-launch game & runtime options configurator
//! for TEQUILA (supports 4 GB, 6 GB, 8 GB, 12 GB, and 16 GB or more UMA & Discrete GPUs).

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
type Hmodule = *mut c_void;
type Hresult = i32;
type Lresult = isize;
type Wparam = usize;
type Lparam = isize;

const S_OK: Hresult = 0;
const COINIT_APARTMENTTHREADED: u32 = 0x2;
const D3D_FEATURE_LEVEL_11_0: u32 = 0xb000;
const D3D12_FEATURE_ARCHITECTURE1: u32 = 16;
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
const BS_GROUPBOX: u32 = 0x0000_0007;

const ES_AUTOHSCROLL: u32 = 0x0080;
const SS_NOPREFIX: u32 = 0x0080;
const CBS_DROPDOWNLIST: u32 = 0x0003;
const CB_ADDSTRING: u32 = 0x0143;
const CB_SETCURSEL: u32 = 0x014E;
const CB_GETCURSEL: u32 = 0x0147;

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
#[derive(Clone, Copy)]
struct Guid {
    data1: u32,
    data2: u16,
    data3: u16,
    data4: [u8; 8],
}

const IID_IDXGI_FACTORY1: Guid = Guid {
    data1: 0x770a_ae78,
    data2: 0xf26f,
    data3: 0x4dba,
    data4: [0xa8, 0x29, 0x25, 0x3c, 0x83, 0xd1, 0xb3, 0x87],
};

const IID_ID3D12_DEVICE: Guid = Guid {
    data1: 0x1898_19f1,
    data2: 0x1db6,
    data3: 0x4b57,
    data4: [0xbe, 0x54, 0x18, 0x21, 0x33, 0x9b, 0x85, 0xf7],
};

#[repr(C)]
struct Luid {
    low_part: u32,
    high_part: i32,
}

#[repr(C)]
struct DxgiAdapterDesc1 {
    description: [u16; 128],
    vendor_id: u32,
    device_id: u32,
    sub_sys_id: u32,
    revision: u32,
    dedicated_video_memory: usize,
    dedicated_system_memory: usize,
    shared_system_memory: usize,
    adapter_luid: Luid,
    flags: u32,
}

#[repr(C)]
struct D3d12FeatureDataArchitecture1 {
    node_index: u32,
    tile_based_renderer: i32,
    uma: i32,
    cache_coherent_uma: i32,
    isolated_mmu: i32,
}

#[repr(C)]
struct MemoryStatusEx {
    dw_length: u32,
    dw_memory_load: u32,
    ull_total_phys: u64,
    ull_avail_phys: u64,
    ull_total_page_file: u64,
    ull_avail_page_file: u64,
    ull_total_virtual: u64,
    ull_avail_virtual: u64,
    ull_avail_extended_virtual: u64,
}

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
    fn GetModuleHandleW(lp_module_name: *const u16) -> Hmodule;
    fn LoadLibraryW(lp_lib_file_name: *const u16) -> Hmodule;
    fn GetProcAddress(h_module: Hmodule, lp_proc_name: *const u8) -> *mut c_void;
    fn FreeLibrary(h_lib_module: Hmodule) -> i32;
    fn GlobalMemoryStatusEx(lp_buffer: *mut MemoryStatusEx) -> i32;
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
    fn CoTaskMemFree(pv: *mut c_void);
}

#[link(name = "shell32")]
unsafe extern "system" {
    fn SHBrowseForFolderW(lpbi: *mut BrowseInfoW) -> *mut c_void;
    fn SHGetPathFromIDListW(pidl: *const c_void, psz_path: *mut u16) -> i32;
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
            PresetId::Balanced8Gb => "8 GB VRAM / 16 GB RAM (Balanced) — 1080p FSR Balanced, Series X",
            PresetId::Quality8Gb => "8 GB VRAM / 16 GB RAM (Quality) — 1080p FSR Quality, Series X",
            PresetId::Performance12Gb => "12 GB VRAM / 16 GB RAM — 1440p FSR Performance, Series X",
            PresetId::Quality16Gb => "16 GB VRAM / 32 GB RAM — 1440p FSR Quality, Full Series X",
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
            PresetId::Quality4K => "settings-4k-quality-portwatch.ini",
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
                ("alias_share", "on"),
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
                ("alias_share", "on"),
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
            "4k" | "4k-quality" | "portwatch" => Some(PresetId::Quality4K),
            _ => None,
        }
    }

    fn index(self) -> usize {
        Self::ALL.iter().position(|&p| p == self).unwrap_or(0)
    }
}

#[derive(Clone, Debug)]
struct HardwareInfo {
    recommended: PresetId,
    tier_label: &'static str,
    total_uma_mb: u64,
    summary_line: String,
    advice_line: String,
}

fn query_adapter_uma(adapter: *mut c_void, dedicated_mb: u64, shared_mb: u64) -> bool {
    let fallback = dedicated_mb <= 2048 && shared_mb >= 3000;
    unsafe {
        let dll = to_wide("d3d12.dll");
        let d3d12 = LoadLibraryW(dll.as_ptr());
        if d3d12.is_null() {
            return fallback;
        }
        let sym = GetProcAddress(d3d12, b"D3D12CreateDevice\0".as_ptr());
        let mut result = fallback;
        if !sym.is_null() {
            type CreateDeviceFn =
                unsafe extern "system" fn(*mut c_void, u32, *const Guid, *mut *mut c_void) -> Hresult;
            let create_dev: CreateDeviceFn = std::mem::transmute(sym);
            let mut dev: *mut c_void = null_mut();
            if create_dev(adapter, D3D_FEATURE_LEVEL_11_0, &IID_ID3D12_DEVICE, &mut dev) == S_OK && !dev.is_null() {
                let vtbl = *(dev as *const *const usize);
                type ReleaseFn = unsafe extern "system" fn(*mut c_void) -> u32;
                type CheckFeatureFn = unsafe extern "system" fn(*mut c_void, u32, *mut c_void, u32) -> Hresult;
                let release: ReleaseFn = std::mem::transmute(*vtbl.add(2));
                let check_feat: CheckFeatureFn = std::mem::transmute(*vtbl.add(13));
                let mut arch = D3d12FeatureDataArchitecture1 {
                    node_index: 0,
                    tile_based_renderer: 0,
                    uma: 0,
                    cache_coherent_uma: 0,
                    isolated_mmu: 0,
                };
                if check_feat(
                    dev,
                    D3D12_FEATURE_ARCHITECTURE1,
                    (&raw mut arch).cast(),
                    std::mem::size_of::<D3d12FeatureDataArchitecture1>() as u32,
                ) == S_OK
                {
                    result = arch.uma != 0;
                }
                release(dev);
            }
        }
        FreeLibrary(d3d12);
        result
    }
}

fn classify_gpu_tier(
    is_uma: bool,
    is_strix_halo: bool,
    dedicated_mb: u64,
    os_ram_mb: u64,
) -> (&'static str, PresetId) {
    if !is_uma {
        if dedicated_mb < 7_000 {
            ("6 GB Entry Discrete GPU", PresetId::Entry6Gb)
        } else if dedicated_mb < 10_500 {
            if os_ram_mb >= 14_000 {
                ("8 GB Discrete GPU", PresetId::Quality8Gb)
            } else {
                ("8 GB Discrete GPU", PresetId::Balanced8Gb)
            }
        } else if dedicated_mb < 14_500 {
            ("12 GB Discrete GPU", PresetId::Performance12Gb)
        } else {
            ("16 GB or more Discrete GPU", PresetId::Quality16Gb)
        }
    } else {
        let total_uma_mb = dedicated_mb.saturating_add(os_ram_mb);
        if dedicated_mb <= 2_048 && total_uma_mb >= 15_000 {
            ("UMA BIOS Auto / 512 MB+ Unified Memory", PresetId::UmaAuto)
        } else if total_uma_mb < 20_000 {
            if dedicated_mb >= 7_000 {
                ("8 GB UMA Carveout (16 GB Unified RAM)", PresetId::Balanced8Gb)
            } else {
                ("6 GB UMA Entry Tier (16 GB Unified RAM)", PresetId::Entry6Gb)
            }
        } else if total_uma_mb < 28_000 {
            ("24 GB UMA Unified Memory", PresetId::UmaAuto)
        } else if total_uma_mb >= 56_000 {
            ("64 GB or more UMA Unified Memory (Full Potential)", PresetId::UmaAuto)
        } else if is_strix_halo || total_uma_mb >= 28_000 {
            ("32 GB UMA Unified Memory (Full Potential)", PresetId::UmaAuto)
        } else {
            ("12 GB UMA Tier", PresetId::Performance12Gb)
        }
    }
}

fn detect_hardware() -> HardwareInfo {
    let mut mem = MemoryStatusEx {
        dw_length: std::mem::size_of::<MemoryStatusEx>() as u32,
        dw_memory_load: 0,
        ull_total_phys: 0,
        ull_avail_phys: 0,
        ull_total_page_file: 0,
        ull_avail_page_file: 0,
        ull_total_virtual: 0,
        ull_avail_virtual: 0,
        ull_avail_extended_virtual: 0,
    };
    let os_ram_mb = unsafe {
        if GlobalMemoryStatusEx(&mut mem) != 0 {
            mem.ull_total_phys / (1024 * 1024)
        } else {
            0
        }
    };

    let mut best: Option<(String, u32, u32, u64, u64, bool)> = None;
    unsafe {
        let dll_name = to_wide("dxgi.dll");
        let dxgi = LoadLibraryW(dll_name.as_ptr());
        if !dxgi.is_null() {
            let sym = GetProcAddress(dxgi, b"CreateDXGIFactory1\0".as_ptr());
            if !sym.is_null() {
                type CreateFactory1Fn = unsafe extern "system" fn(*const Guid, *mut *mut c_void) -> Hresult;
                let create_factory: CreateFactory1Fn = std::mem::transmute(sym);
                let mut factory: *mut c_void = null_mut();
                if create_factory(&IID_IDXGI_FACTORY1, &mut factory) == S_OK && !factory.is_null() {
                    let f_vtbl = *(factory as *const *const usize);
                    type ReleaseFn = unsafe extern "system" fn(*mut c_void) -> u32;
                    type EnumAdapters1Fn =
                        unsafe extern "system" fn(*mut c_void, u32, *mut *mut c_void) -> Hresult;
                    let enum_adapters1: EnumAdapters1Fn = std::mem::transmute(*f_vtbl.add(12));
                    let f_release: ReleaseFn = std::mem::transmute(*f_vtbl.add(2));
                    let mut idx = 0u32;
                    loop {
                        let mut adapter: *mut c_void = null_mut();
                        if enum_adapters1(factory, idx, &mut adapter) != S_OK || adapter.is_null() {
                            break;
                        }
                        idx += 1;
                        let a_vtbl = *(adapter as *const *const usize);
                        type GetDesc1Fn = unsafe extern "system" fn(*mut c_void, *mut DxgiAdapterDesc1) -> Hresult;
                        let get_desc1: GetDesc1Fn = std::mem::transmute(*a_vtbl.add(10));
                        let a_release: ReleaseFn = std::mem::transmute(*a_vtbl.add(2));
                        let mut desc: DxgiAdapterDesc1 = std::mem::zeroed();
                        if get_desc1(adapter, &mut desc) == S_OK && (desc.flags & 2) == 0 {
                            let name = from_wide_nul(&desc.description);
                            let l1 = (desc.dedicated_video_memory as u64) / (1024 * 1024);
                            let l0 = (desc.shared_system_memory as u64) / (1024 * 1024);
                            let take = match &best {
                                None => true,
                                Some((_, bv, _, bl1, _, _)) => {
                                    (desc.vendor_id == 0x1002 && *bv != 0x1002) || l1 > *bl1
                                }
                            };
                            if take {
                                let is_uma = query_adapter_uma(adapter, l1, l0);
                                best = Some((name, desc.vendor_id, desc.device_id, l1, l0, is_uma));
                            }
                        }
                        a_release(adapter);
                    }
                    f_release(factory);
                }
            }
            FreeLibrary(dxgi);
        }
    }

    let (gpu_name, vendor_id, device_id, dedicated_mb, shared_mb, is_uma) =
        best.unwrap_or_else(|| ("DirectX 12 GPU".to_owned(), 0, 0, 8192, 8192, false));
    let is_strix_halo =
        vendor_id == 0x1002 && (device_id == 0x1586 || gpu_name.contains("8060S") || gpu_name.contains("8050S"));
    let (tier_label, recommended) = classify_gpu_tier(is_uma, is_strix_halo, dedicated_mb, os_ram_mb);

    let arch_tag = if is_uma { "UMA Unified" } else { "Discrete VRAM" };
    let summary_line = format!(
        "{} ({})  |  L1 VRAM: {} MB  |  Shared L0: {} MB  |  OS RAM: {:.1} GB",
        gpu_name,
        arch_tag,
        dedicated_mb,
        shared_mb,
        os_ram_mb as f64 / 1024.0
    );
    let advice_line = format!(
        "Detected Tier: {}  •  Recommended: {}",
        tier_label,
        recommended.label()
    );

    let total_uma_mb = if is_uma { dedicated_mb.saturating_add(os_ram_mb) } else { 0 };
    HardwareInfo {
        recommended,
        tier_label,
        total_uma_mb,
        summary_line,
        advice_line,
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

fn apply_preset_to_disk(root: &Path, preset: PresetId, total_uma_mb: u64) -> Result<(), String> {
    let fname = preset.filename_for_uma(total_uma_mb);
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

    let opts_path = root.join("runner").join("options.ini");
    let opts_tpl = find_preset_file(root, "options.ini");
    upsert_ini_keys(&opts_path, opts_tpl.as_deref(), preset.option_overrides())?;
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
    ChoiceMap { value: "fsr", label: "AMD FSR Upscaling (Recommended)" },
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
    ChoiceMap { value: "3.1.6", label: "FSR 3.1.6 (Fastest on RDNA 2 / 3 / 3.5)" },
    ChoiceMap { value: "default", label: "Auto / Newest (FSR 4 on RX 9000)" },
];

const CHOICES_FRAME_GEN: &[ChoiceMap] = &[
    ChoiceMap { value: "off", label: "Off (Lowest Latency / Native VRR)" },
    ChoiceMap { value: "2x", label: "On — FSR 3.1 2x Frame Generation" },
];

const CHOICES_FRAME_RATE: &[ChoiceMap] = &[
    ChoiceMap { value: "60", label: "60 FPS" },
    ChoiceMap { value: "40", label: "40 FPS" },
    ChoiceMap { value: "30", label: "30 FPS (Console Lock)" },
    ChoiceMap { value: "default", label: "Default" },
];

const CHOICES_MOTION_BLUR: &[ChoiceMap] = &[
    ChoiceMap { value: "off", label: "Off (Crisp)" },
    ChoiceMap { value: "on", label: "On" },
];

const CHOICES_CONSOLE: &[ChoiceMap] = &[
    ChoiceMap { value: "default", label: "Auto (Series S <=6 GB / Series X >=8 GB)" },
    ChoiceMap { value: "series-x", label: "Xbox Series X (High Fidelity)" },
    ChoiceMap { value: "series-s", label: "Xbox Series S (6 GB Low-VRAM Saver)" },
];

const CHOICES_TEXTURE_DETAIL: &[ChoiceMap] = &[
    ChoiceMap { value: "full", label: "Full Resolution (8 GB Quality & 12-16 GB or more)" },
    ChoiceMap { value: "1 level down", label: "Medium — 1 Level Down (6-8 GB Saver)" },
    ChoiceMap { value: "2 levels down", label: "Low — 2 Levels Down (Max VRAM Saver)" },
];

const CHOICES_CARD_BUDGET: &[ChoiceMap] = &[
    ChoiceMap { value: "uma-auto", label: "UMA Auto (Full Unified Potential — BIOS Auto/512MB+)" },
    ChoiceMap { value: "default", label: "GPU Default (Uncapped)" },
    ChoiceMap { value: "6144", label: "6 GB Strict (<= 6.0 GB VRAM / 12 GB RAM)" },
    ChoiceMap { value: "8192", label: "8 GB Strict (<= 8.0 GB VRAM / 16 GB RAM)" },
    ChoiceMap { value: "12288", label: "12 GB Strict (<= 12.0 GB VRAM / 16 GB RAM)" },
    ChoiceMap { value: "16384", label: "16 GB Strict (<= 16.0 GB VRAM / 32 GB RAM)" },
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
    ChoiceMap { value: "medium", label: "Medium (Recommended — Flicker-Free)" },
    ChoiceMap { value: "high", label: "High (16 GB or more)" },
];

const CHOICES_CONTROLS: &[ChoiceMap] = &[
    ChoiceMap { value: "default", label: "Auto (Live KB+M + Controller Switch)" },
    ChoiceMap { value: "mnk", label: "Keyboard & Mouse Only" },
    ChoiceMap { value: "pad", label: "Controller Only" },
];

const CHOICES_PIPELINE_HOLD: &[ChoiceMap] = &[
    ChoiceMap { value: "all", label: "Preload All Shaders (Zero Driving Hitch)" },
    ChoiceMap { value: "drawn", label: "Preload Drawn Only (Faster Startup)" },
];

// ============================================================================
// Native Win32 GUI
// ============================================================================

const ID_COMBO_PRESET: i32 = 201;
const ID_BTN_APPLY_PRESET: i32 = 202;

const ID_CB_RES: i32 = 210;
const ID_CB_UPSCALER: i32 = 211;
const ID_CB_UPMODE: i32 = 212;
const ID_CB_FSRVER: i32 = 213;
const ID_CB_FG: i32 = 214;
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

const ID_EDIT_GAMEDIR: i32 = 230;
const ID_BTN_BROWSE_GAME: i32 = 231;
const ID_LBL_STATUS: i32 = 232;

const ID_BTN_SAVE_LAUNCH: i32 = 240;
const ID_BTN_SAVE: i32 = 241;
const ID_BTN_CLOSE: i32 = 242;

struct UiState {
    hw: HardwareInfo,
    root: PathBuf,
    font_regular: Hfont,
    font_bold: Hfont,
    font_title: Hfont,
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
    let ctrl = unsafe {
        CreateWindowExW(
            ex_style,
            wc.as_ptr(),
            wt.as_ptr(),
            WS_CHILD | WS_VISIBLE | style,
            x,
            y,
            w,
            h,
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
        && let Some(tpl) = find_preset_file(root, ui.hw.recommended.filename_for_uma(ui.hw.total_uma_mb))
    {
        parse_ini(&tpl)
    } else {
        HashMap::new()
    };

    fn ini_val<'a>(m: &'a HashMap<String, String>, k: &str, def: &'a str) -> &'a str {
        m.get(k).map(String::as_str).unwrap_or(def)
    }

    select_choice(hwnd, ID_CB_RES, CHOICES_RESOLUTION, ini_val(&settings, "resolution", "1920x1080"), 3);
    select_choice(hwnd, ID_CB_UPSCALER, CHOICES_UPSCALER, ini_val(&settings, "upscaler", "fsr"), 0);
    select_choice(hwnd, ID_CB_UPMODE, CHOICES_UPSCALER_MODE, ini_val(&settings, "upscaler_mode", "quality"), 2);
    select_choice(hwnd, ID_CB_FSRVER, CHOICES_FSR_VERSION, ini_val(&opts, "fsr_version", "3.1.6"), 0);
    select_choice(hwnd, ID_CB_FG, CHOICES_FRAME_GEN, ini_val(&settings, "frame_generation", "off"), 0);
    select_choice(hwnd, ID_CB_FPS, CHOICES_FRAME_RATE, ini_val(&settings, "frame_rate", "60"), 0);
    select_choice(hwnd, ID_CB_MBLUR, CHOICES_MOTION_BLUR, ini_val(&settings, "motion_blur", "off"), 0);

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
    select_choice(hwnd, ID_CB_SHADOWS, CHOICES_SHADOWS, shadow_val, 1);
    select_choice(hwnd, ID_CB_GI, CHOICES_GI, ini_val(&settings, "global_illumination_quality", "medium"), 0);
    select_choice(hwnd, ID_CB_CONTROLS, CHOICES_CONTROLS, ini_val(&opts, "controls", "default"), 0);
    select_choice(hwnd, ID_CB_HOLD, CHOICES_PIPELINE_HOLD, ini_val(&opts, "pipeline_hold", "all"), 0);

    set_control_text(hwnd, ID_EDIT_GAMEDIR, &current_game_dir_string(root));
}

fn save_controls_to_disk(hwnd: Hwnd, root: &Path, recommended: PresetId, total_uma_mb: u64) -> Result<(), String> {
    let res = read_choice(hwnd, ID_CB_RES, CHOICES_RESOLUTION);
    let upscaler = read_choice(hwnd, ID_CB_UPSCALER, CHOICES_UPSCALER);
    let upmode = read_choice(hwnd, ID_CB_UPMODE, CHOICES_UPSCALER_MODE);
    let fsr_ver = read_choice(hwnd, ID_CB_FSRVER, CHOICES_FSR_VERSION);
    let fg = read_choice(hwnd, ID_CB_FG, CHOICES_FRAME_GEN);
    let fps = read_choice(hwnd, ID_CB_FPS, CHOICES_FRAME_RATE);
    let mblur = read_choice(hwnd, ID_CB_MBLUR, CHOICES_MOTION_BLUR);

    let card_choice = read_choice(hwnd, ID_CB_CARDBUDGET, CHOICES_CARD_BUDGET);
    let console = read_choice(hwnd, ID_CB_CONSOLE, CHOICES_CONSOLE);
    let tex_detail = read_choice(hwnd, ID_CB_TEXDETAIL, CHOICES_TEXTURE_DETAIL);
    let stream_budget = read_choice(hwnd, ID_CB_STREAM, CHOICES_STREAM_BUDGET);
    let kept_mips = read_choice(hwnd, ID_CB_MIPS, CHOICES_KEPT_MIPS);
    let shadows = read_choice(hwnd, ID_CB_SHADOWS, CHOICES_SHADOWS);
    let gi = read_choice(hwnd, ID_CB_GI, CHOICES_GI);
    let controls = read_choice(hwnd, ID_CB_CONTROLS, CHOICES_CONTROLS);
    let hold = read_choice(hwnd, ID_CB_HOLD, CHOICES_PIPELINE_HOLD);

    let (uma_mode, card_budget, ram_budget, alias_share, drawn_cap, purge_dxil) = match card_choice {
        "uma-auto" => ("on", "default", "default", "default", "default", "default"),
        "6144" => ("off", "6144", "12288", "on", "2048", "on"),
        "8192" => ("off", "8192", "16384", "on", "4096", "on"),
        "12288" => ("off", "12288", "16384", "off", "8192", "on"),
        "16384" => ("off", "16384", "32768", "off", "16384", "default"),
        _ => ("default", "default", "default", "default", "default", "default"),
    };

    let (grass_lod, grass_sh, part_sh, mirror_q) = match shadows {
        "low" => ("0.5", "low", "off", "low"),
        "medium" => ("0.75", "low", "off", "low"),
        _ => ("default", "default", "default", "medium"),
    };

    let settings_path = root.join("runner").join("data").join("7952987A").join("settings.ini");
    let settings_tpl = find_preset_file(root, recommended.filename_for_uma(total_uma_mb));
    upsert_ini_keys(
        &settings_path,
        settings_tpl.as_deref(),
        &[
            ("resolution", res),
            ("upscaler", upscaler),
            ("upscaler_mode", upmode),
            ("frame_generation", fg),
            ("frame_rate", fps),
            ("motion_blur", mblur),
            ("texture_detail", tex_detail),
            ("directional_shadow_quality", shadows),
            ("local_shadow_quality", shadows),
            ("grass_lod", grass_lod),
            ("shadow_grass_shadows", grass_sh),
            ("shadow_particle_shadows", part_sh),
            ("mirror_quality", mirror_q),
            ("global_illumination_quality", gi),
            ("antilag2", "off"),
        ],
    )?;

    let opts_path = root.join("runner").join("options.ini");
    let opts_tpl = find_preset_file(root, "options.ini");
    upsert_ini_keys(
        &opts_path,
        opts_tpl.as_deref(),
        &[
            ("console", console),
            ("uma_mode", uma_mode),
            ("card_budget", card_budget),
            ("ram_budget", ram_budget),
            ("fsr_version", fsr_ver),
            ("stream_budget", stream_budget),
            ("kept_mips_mb", kept_mips),
            ("alias_share", alias_share),
            ("drawn_cap", drawn_cap),
            ("purge_dxil", purge_dxil),
            ("controls", controls),
            ("pipeline_hold", hold),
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
                    hwnd, hinst, "STATIC", "TEQUILA v2.13.0 — Game Setup",
                    SS_NOPREFIX, 0, 16, 10, 740, 26, 0, ui.font_title,
                );

                // Hardware info box
                make_child(hwnd, hinst, "BUTTON", "Detected GPU & Memory Tier", BS_GROUPBOX, 0, 14, 40, 746, 66, 0, ui.font_bold);
                make_child(hwnd, hinst, "STATIC", &ui.hw.summary_line, SS_NOPREFIX, 0, 26, 58, 722, 20, 0, ui.font_bold);
                make_child(hwnd, hinst, "STATIC", &ui.hw.advice_line, SS_NOPREFIX, 0, 26, 80, 722, 20, 0, ui.font_regular);

                // Quick Preset Bar
                make_child(hwnd, hinst, "STATIC", "Hardware Preset:", SS_NOPREFIX, 0, 16, 118, 112, 20, 0, ui.font_bold);
                let cb_preset = make_child(
                    hwnd, hinst, "COMBOBOX", "",
                    WS_TABSTOP | CBS_DROPDOWNLIST | WS_VSCROLL, 0,
                    132, 114, 492, 220, ID_COMBO_PRESET, ui.font_regular,
                );
                for p in PresetId::ALL {
                    let w = to_wide(p.label());
                    SendMessageW(cb_preset, CB_ADDSTRING, 0, w.as_ptr() as Lparam);
                }
                SendMessageW(cb_preset, CB_SETCURSEL, ui.hw.recommended.index(), 0);
                make_child(
                    hwnd, hinst, "BUTTON", "Apply Preset",
                    WS_TABSTOP | BS_PUSHBUTTON, 0,
                    632, 113, 126, 26, ID_BTN_APPLY_PRESET, ui.font_bold,
                );

                // Left Group: Display & Upscaling
                make_child(hwnd, hinst, "BUTTON", "Display & Upscaling", BS_GROUPBOX, 0, 14, 146, 366, 290, 0, ui.font_bold);
                let lx = 24;
                let lw = 116;
                let cw = 224;
                make_labeled_combo(hwnd, hinst, "Resolution:", lx, 168, lw, cw, ID_CB_RES, CHOICES_RESOLUTION, ui.font_regular);
                make_labeled_combo(hwnd, hinst, "Upscaler:", lx, 202, lw, cw, ID_CB_UPSCALER, CHOICES_UPSCALER, ui.font_regular);
                make_labeled_combo(hwnd, hinst, "FSR Mode:", lx, 236, lw, cw, ID_CB_UPMODE, CHOICES_UPSCALER_MODE, ui.font_regular);
                make_labeled_combo(hwnd, hinst, "FSR Version:", lx, 270, lw, cw, ID_CB_FSRVER, CHOICES_FSR_VERSION, ui.font_regular);
                make_labeled_combo(hwnd, hinst, "Frame Gen:", lx, 304, lw, cw, ID_CB_FG, CHOICES_FRAME_GEN, ui.font_regular);
                make_labeled_combo(hwnd, hinst, "FPS Cap:", lx, 338, lw, cw, ID_CB_FPS, CHOICES_FRAME_RATE, ui.font_regular);
                make_labeled_combo(hwnd, hinst, "Motion Blur:", lx, 372, lw, cw, ID_CB_MBLUR, CHOICES_MOTION_BLUR, ui.font_regular);
                make_labeled_combo(hwnd, hinst, "Input Mode:", lx, 404, lw, cw, ID_CB_CONTROLS, CHOICES_CONTROLS, ui.font_regular);

                // Right Group: GPU Memory, Visuals & Startup
                make_child(hwnd, hinst, "BUTTON", "VRAM Budget, Visuals & Startup", BS_GROUPBOX, 0, 390, 146, 370, 290, 0, ui.font_bold);
                let rx = 400;
                let rlw = 116;
                let rcw = 228;
                make_labeled_combo(hwnd, hinst, "VRAM / UMA Limit:", rx, 168, rlw, rcw, ID_CB_CARDBUDGET, CHOICES_CARD_BUDGET, ui.font_regular);
                make_labeled_combo(hwnd, hinst, "Console Mode:", rx, 202, rlw, rcw, ID_CB_CONSOLE, CHOICES_CONSOLE, ui.font_regular);
                make_labeled_combo(hwnd, hinst, "Texture Detail:", rx, 236, rlw, rcw, ID_CB_TEXDETAIL, CHOICES_TEXTURE_DETAIL, ui.font_regular);
                make_labeled_combo(hwnd, hinst, "Stream Budget:", rx, 270, rlw, rcw, ID_CB_STREAM, CHOICES_STREAM_BUDGET, ui.font_regular);
                make_labeled_combo(hwnd, hinst, "Kept Mip Cache:", rx, 304, rlw, rcw, ID_CB_MIPS, CHOICES_KEPT_MIPS, ui.font_regular);
                make_labeled_combo(hwnd, hinst, "Shadows & Grass:", rx, 338, rlw, rcw, ID_CB_SHADOWS, CHOICES_SHADOWS, ui.font_regular);
                make_labeled_combo(hwnd, hinst, "Global Illum.:", rx, 372, rlw, rcw, ID_CB_GI, CHOICES_GI, ui.font_regular);
                make_labeled_combo(hwnd, hinst, "Shader Startup:", rx, 404, rlw, rcw, ID_CB_HOLD, CHOICES_PIPELINE_HOLD, ui.font_regular);

                // Game folder path
                make_child(
                    hwnd, hinst, "STATIC", "Game Folder (contains game_scarlett_master.exe):",
                    SS_NOPREFIX, 0, 16, 446, 340, 20, 0, ui.font_bold,
                );
                make_child(
                    hwnd, hinst, "EDIT", "",
                    WS_TABSTOP | WS_BORDER | ES_AUTOHSCROLL, WS_EX_CLIENTEDGE,
                    16, 468, 636, 26, ID_EDIT_GAMEDIR, ui.font_regular,
                );
                make_child(
                    hwnd, hinst, "BUTTON", "Browse...",
                    WS_TABSTOP | BS_PUSHBUTTON, 0,
                    660, 467, 98, 28, ID_BTN_BROWSE_GAME, ui.font_regular,
                );

                // Status & bottom buttons
                make_child(
                    hwnd, hinst, "STATIC",
                    "Current options loaded from runner\\options.ini and runner\\data\\7952987A\\settings.ini.",
                    SS_NOPREFIX, 0, 16, 506, 742, 20, ID_LBL_STATUS, ui.font_regular,
                );

                make_child(
                    hwnd, hinst, "BUTTON", "Save & Launch Game",
                    WS_TABSTOP | BS_DEFPUSHBUTTON, 0,
                    382, 534, 166, 34, ID_BTN_SAVE_LAUNCH, ui.font_bold,
                );
                make_child(
                    hwnd, hinst, "BUTTON", "Save Options",
                    WS_TABSTOP | BS_PUSHBUTTON, 0,
                    556, 534, 110, 34, ID_BTN_SAVE, ui.font_bold,
                );
                make_child(
                    hwnd, hinst, "BUTTON", "Close",
                    WS_TABSTOP | BS_PUSHBUTTON, 0,
                    674, 534, 84, 34, ID_BTN_CLOSE, ui.font_regular,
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
            if notify != 0 {
                return 0;
            }
            let Some(ui) = UI.get() else { return 0 };
            match id {
                ID_BTN_BROWSE_GAME => {
                    if let Some(p) = browse_folder(hwnd, "Select folder containing game_scarlett_master.exe") {
                        set_control_text(hwnd, ID_EDIT_GAMEDIR, &p.to_string_lossy());
                    }
                }
                ID_BTN_APPLY_PRESET => {
                    let cb = unsafe { GetDlgItem(hwnd, ID_COMBO_PRESET) };
                    let sel = unsafe { SendMessageW(cb, CB_GETCURSEL, 0, 0) };
                    let idx = if sel < 0 { ui.hw.recommended.index() } else { sel as usize };
                    let preset = PresetId::ALL.get(idx).copied().unwrap_or(ui.hw.recommended);
                    match apply_preset_to_disk(&ui.root, preset, ui.hw.total_uma_mb) {
                        Ok(()) => {
                            populate_controls_from_disk(hwnd, &ui.root);
                            set_control_text(
                                hwnd,
                                ID_LBL_STATUS,
                                &format!("Applied preset: {} (you can customize individual fields below).", preset.label()),
                            );
                        }
                        Err(e) => {
                            let m = to_wide(&e);
                            let t = to_wide("TEQUILA Game Setup");
                            unsafe { MessageBoxW(hwnd, m.as_ptr(), t.as_ptr(), MB_OK | MB_ICONERROR); }
                        }
                    }
                }
                ID_BTN_SAVE => {
                    match save_controls_to_disk(hwnd, &ui.root, ui.hw.recommended, ui.hw.total_uma_mb) {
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
                    match save_controls_to_disk(hwnd, &ui.root, ui.hw.recommended, ui.hw.total_uma_mb) {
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

fn run_gui(hw: HardwareInfo, root: PathBuf) -> i32 {
    unsafe {
        let _ = CoInitializeEx(null_mut(), COINIT_APARTMENTTHREADED);
        let face = to_wide("Segoe UI");
        let font_regular = CreateFontW(-13, 0, 0, 0, 400, 0, 0, 0, 1, 0, 0, 5, 0, face.as_ptr());
        let font_bold = CreateFontW(-13, 0, 0, 0, 600, 0, 0, 0, 1, 0, 0, 5, 0, face.as_ptr());
        let font_title = CreateFontW(-19, 0, 0, 0, 700, 0, 0, 0, 1, 0, 0, 5, 0, face.as_ptr());

        let _ = UI.set(UiState {
            hw,
            root,
            font_regular,
            font_bold,
            font_title,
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

        let win_w = 788;
        let win_h = 616;
        let mut wa = Rect::default();
        let (x, y) = if SystemParametersInfoW(SPI_GETWORKAREA, 0, (&raw mut wa).cast(), 0) != 0 {
            let ww = wa.right - wa.left;
            let wh = wa.bottom - wa.top;
            (wa.left + ((ww - win_w) / 2).max(8), wa.top + ((wh - win_h) / 2).max(8))
        } else {
            let sx = GetSystemMetrics(0);
            let sy = GetSystemMetrics(1);
            (((sx - win_w) / 2).max(20), ((sy - win_h) / 2).max(20))
        };

        let title = to_wide("TEQUILA v2.13.0 — Game Setup");
        let hwnd = CreateWindowExW(
            0,
            class_name.as_ptr(),
            title.as_ptr(),
            WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX,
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
    let hw = detect_hardware();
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
                println!("Tier: {}", hw.tier_label);
                println!("Recommended: {}", hw.recommended.label());
                std::process::exit(0);
            }
            "--apply-preset" => {
                i += 1;
                let Some(val) = args.get(i) else {
                    eprintln!("Error: --apply-preset requires a preset name (auto, uma-auto, 6gb, 8gb, 8gb-quality, 12gb, 16gb, 4k)");
                    std::process::exit(2);
                };
                let Some(p) = PresetId::parse_cli(val, hw.recommended) else {
                    eprintln!("Error: unknown preset '{val}'");
                    std::process::exit(2);
                };
                match apply_preset_to_disk(&root, p, hw.total_uma_mb) {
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
                println!("GameSetup.exe — Pre-Launch Game & Memory Configurator for TEQUILA");
                println!("Run with no arguments to open the GUI.");
                println!("CLI flags:");
                println!("  --probe                  Print detected GPU memory tier & recommended preset");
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
