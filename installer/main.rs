#![windows_subsystem = "windows"]

//! TEQUILA-Setup.exe — Native zero-dependency Windows x64 installer for TEQUILA
//! (AMD Strix Halo & RDNA 3.5 Direct-UMA Runtime).
//!
//! Features:
//! - Live DXGI hardware & UMA memory detection (Radeon 8060S / Strix Halo, L1/L0 VRAM, RAM).
//! - Native Win32 GUI wizard (double-click) AND unattended CLI mode (`--install-dir`,
//!   `--game-dir`, `--preset`, `--no-desktop-shortcut`, `--no-start-menu`, `--probe`).
//! - Zero-copy external game-folder linking via `runner\game_dir.txt` (never copies 100+ GB).
//! - Upgrade-safe: preserves existing `runner\data\7952987A\storage` saves and warm `runner\cache\`,
//!   backing up `settings.ini` to `settings.ini.bak` when switching presets.
//! - Native COM `IShellLinkW` Desktop & Start Menu `.lnk` shortcut creation (zero external tools).

use std::env;
use std::ffi::{OsStr, OsString, c_void};
use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom, Write};
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::ptr::{null, null_mut};
use std::sync::OnceLock;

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
type Hmodule = *mut c_void;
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
const EMBEDDED_MAGIC: &[u8; 8] = b"TQLAPKG1";
const EMBEDDED_FOOTER_LEN: u64 = 24;

const CBS_DROPDOWNLIST: u32 = 0x0003;
const CB_ADDSTRING: u32 = 0x0143;
const CB_SETCURSEL: u32 = 0x014E;
const CB_GETCURSEL: u32 = 0x0147;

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
const MB_ICONERROR: u32 = 0x0000_0010;
const MB_ICONINFORMATION: u32 = 0x0000_0040;

const BIF_RETURNONLYFSDIRS: u32 = 0x0000_0001;
const BIF_NEWDIALOGSTYLE: u32 = 0x0000_0040;
const CSIDL_DESKTOPDIRECTORY: i32 = 0x0010;
const CSIDL_PROGRAMS: i32 = 0x0002;
const MAX_PATH: usize = 260;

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

const D3D_FEATURE_LEVEL_11_0: u32 = 0xb000;
const D3D12_FEATURE_ARCHITECTURE1: u32 = 16;
const HKEY_CURRENT_USER: *mut c_void = 0x8000_0001usize as *mut c_void;
const KEY_WRITE: u32 = 0x20006;
const REG_SZ: u32 = 1;
const REG_DWORD: u32 = 4;

#[repr(C)]
struct D3d12FeatureDataArchitecture1 {
    node_index: u32,
    tile_based_renderer: i32,
    uma: i32,
    cache_coherent_uma: i32,
    isolated_mmu: i32,
}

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
struct DxgiAdapterDesc1 {
    description: [u16; 128],
    vendor_id: u32,
    device_id: u32,
    sub_sys_id: u32,
    revision: u32,
    dedicated_video_memory: usize,
    dedicated_system_memory: usize,
    shared_system_memory: usize,
    adapter_luid: [u32; 2],
    flags: u32,
}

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
    fn LoadLibraryW(lp_lib_file_name: *const u16) -> Hmodule;
    fn FreeLibrary(h_lib_module: Hmodule) -> i32;
    fn GetProcAddress(h_module: Hmodule, lp_proc_name: *const u8) -> *const c_void;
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
    fn LoadCursorW(h_instance: Hinstance, lp_cursor_name: *const u16) -> Hcursor;
    fn GetSystemMetrics(n_index: i32) -> i32;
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
// Hardware & Strix Halo UMA Detection (DXGI + GlobalMemoryStatusEx)
// ============================================================================

#[derive(Clone, Debug)]
struct HardwareInfo {
    is_amd: bool,
    is_strix_halo: bool,
    total_uma_mb: u64,
    recommended_preset: PresetId,
    summary_line: String,
    uma_advice: String,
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

fn classify_gpu_preset(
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
                ("8 GB Discrete GPU", PresetId::Quality1080p)
            } else {
                ("8 GB Discrete GPU", PresetId::Balanced1080p)
            }
        } else if dedicated_mb < 14_500 {
            ("12 GB Discrete GPU", PresetId::Performance1440p)
        } else {
            ("16 GB or more Discrete GPU", PresetId::Quality1440p)
        }
    } else {
        let total_uma_mb = dedicated_mb.saturating_add(os_ram_mb);
        if dedicated_mb <= 2_048 && total_uma_mb >= 15_000 {
            ("UMA BIOS Auto / 512 MB+ Unified Memory", PresetId::UmaAuto)
        } else if total_uma_mb < 20_000 {
            if dedicated_mb >= 7_000 {
                ("8 GB UMA Carveout (16 GB Unified RAM)", PresetId::Balanced1080p)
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
            ("12 GB UMA Tier", PresetId::Performance1440p)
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
    let total_ram_mb = unsafe {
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
                    let factory_vtbl = *(factory as *const *const usize);
                    type ReleaseFn = unsafe extern "system" fn(*mut c_void) -> u32;
                    type EnumAdapters1Fn = unsafe extern "system" fn(*mut c_void, u32, *mut *mut c_void) -> Hresult;
                    let enum_adapters1: EnumAdapters1Fn = std::mem::transmute(*factory_vtbl.add(12));
                    let factory_release: ReleaseFn = std::mem::transmute(*factory_vtbl.add(2));

                    let mut idx = 0u32;
                    loop {
                        let mut adapter: *mut c_void = null_mut();
                        if enum_adapters1(factory, idx, &mut adapter) != S_OK || adapter.is_null() {
                            break;
                        }
                        idx += 1;
                        let adapter_vtbl = *(adapter as *const *const usize);
                        type GetDesc1Fn = unsafe extern "system" fn(*mut c_void, *mut DxgiAdapterDesc1) -> Hresult;
                        let get_desc1: GetDesc1Fn = std::mem::transmute(*adapter_vtbl.add(10));
                        let adapter_release: ReleaseFn = std::mem::transmute(*adapter_vtbl.add(2));

                        let mut desc: DxgiAdapterDesc1 = std::mem::zeroed();
                        if get_desc1(adapter, &mut desc) == S_OK {
                            let is_software = (desc.flags & 2) != 0;
                            if !is_software {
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
                        }
                        adapter_release(adapter);
                    }
                    factory_release(factory);
                }
            }
            FreeLibrary(dxgi);
        }
    }

    let (gpu_name, vendor_id, device_id, dedicated_vram_mb, shared_mem_mb, is_uma) =
        best.unwrap_or_else(|| ("Unknown DirectX 12 GPU".to_owned(), 0, 0, 8192, 8192, false));
    let is_amd = vendor_id == 0x1002;
    let is_strix_halo = is_amd && (device_id == 0x1586 || gpu_name.contains("8060S") || gpu_name.contains("8050S"));
    let (tier_label, recommended_preset) =
        classify_gpu_preset(is_uma, is_strix_halo, dedicated_vram_mb, total_ram_mb);

    let arch_kind = if is_uma { "UMA" } else { "Discrete" };
    let summary_line = format!(
        "GPU: {} [{}] ({:04X}:{:04X}) | L1: {} MB | Shared L0: {} MB | OS RAM: {:.1} GB",
        gpu_name,
        arch_kind,
        vendor_id,
        device_id,
        dedicated_vram_mb,
        shared_mem_mb,
        total_ram_mb as f64 / 1024.0
    );

    let uma_advice = format!(
        "Detected Tier: {} — Auto-selected preset below (customize anytime in GameSetup.exe or F10).",
        tier_label
    );

    let total_uma_mb = if is_uma { dedicated_vram_mb.saturating_add(total_ram_mb) } else { 0 };
    HardwareInfo {
        is_amd,
        is_strix_halo,
        total_uma_mb,
        recommended_preset,
        summary_line,
        uma_advice,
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
            PresetId::Balanced1080p => "8 GB VRAM / 16 GB RAM (Balanced) — 1080p FSR Balanced (Series X)",
            PresetId::Quality1080p => "8 GB VRAM / 16 GB RAM (Quality) — 1080p FSR Quality (Series X)",
            PresetId::Performance1440p => "12 GB VRAM / 16 GB RAM — 1440p FSR Performance (Series X)",
            PresetId::Quality1440p => "16 GB VRAM / 32 GB RAM — 1440p FSR Quality (Full Series X)",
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
            PresetId::Quality4K => Some("settings-4k-quality-portwatch.ini"),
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
                ("alias_share", "on"),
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
                ("alias_share", "on"),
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
            "4k" | "4k-quality" | "portwatch" => Some(PresetId::Quality4K),
            "keep" | "upgrade" | "none" => Some(PresetId::KeepExisting),
            _ => None,
        }
    }

    fn index(self) -> usize {
        Self::ALL.iter().position(|&p| p == self).unwrap_or(0)
    }
}

struct InstallConfig {
    source_root: PathBuf,
    install_dir: PathBuf,
    game_dir: Option<PathBuf>,
    preset: PresetId,
    total_uma_mb: u64,
    desktop_shortcut: bool,
    start_menu_shortcut: bool,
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
        source_root.join("tequila").join("presets").join(filename),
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
    let temp_root = env::temp_dir().join(format!("tequila-setup-{}", std::process::id()));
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
                return Err("Unexpected EOF while reading embedded TEQUILA payload.".to_owned());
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
            "Failed to unpack bundled TEQUILA runtime (exit {:?}): {}",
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
    if exe_dir.join("runner").join("bin").join("tequila.exe").is_file() {
        return exe_dir;
    }
    if let Some(parent) = exe_dir.parent() {
        if parent.join("runner").join("bin").join("tequila.exe").is_file() {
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
        let subkey = to_wide(r"Software\Microsoft\Windows\CurrentVersion\Uninstall\TEQUILA");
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
        set_sz("DisplayName", "TEQUILA v2.13.0");
        set_sz("DisplayVersion", "2.13.0");
        set_sz("Publisher", "TEQUILA");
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
    if !src_bin.join("tequila.exe").is_file() {
        let path_str = effective_source.to_string_lossy().to_ascii_lowercase();
        if path_str.contains("\\temp\\") && path_str.contains(".zip") {
            return Err(
                "You ran TEQUILA-Setup.exe directly from inside an unextracted ZIP archive.\n\n\
                 Please download the standalone TEQUILA-Setup.exe installer from GitHub Releases, \
                 or extract all files from the ZIP before running."
                    .to_owned(),
            );
        }
        return Err(format!(
            "TEQUILA runtime payload not found beside installer.\nExpected: {}",
            src_bin.join("tequila.exe").display()
        ));
    }

    let dst_runner = cfg.install_dir.join("runner");
    let dst_bin = dst_runner.join("bin");
    let dst_data = dst_runner.join("data").join("7952987A");
    let dst_cache = dst_runner.join("cache");
    let dst_logs = dst_runner.join("logs");

    if !cfg.dry_run {
        fs::create_dir_all(&dst_bin).map_err(|e| format!("Failed to create runner\\bin: {e}"))?;
        fs::create_dir_all(&dst_data).map_err(|e| format!("Failed to create runner\\data: {e}"))?;
        fs::create_dir_all(&dst_cache).map_err(|e| format!("Failed to create runner\\cache: {e}"))?;
        fs::create_dir_all(&dst_logs).map_err(|e| format!("Failed to create runner\\logs: {e}"))?;
    }

    if src_launcher.is_file() {
        copy_file_safe(&src_launcher, &cfg.install_dir.join("launch.exe"), cfg.dry_run)?;
        log.push(format!("Installed launch.exe -> {}", cfg.install_dir.join("launch.exe").display()));
    }
    for helper_exe in ["GameSetup.exe", "uninstall.exe"] {
        if let Some(src_helper) = resolve_source_file(&effective_source, helper_exe) {
            let dst_helper = cfg.install_dir.join(helper_exe);
            copy_file_safe(&src_helper, &dst_helper, cfg.dry_run)?;
            log.push(format!("Installed {helper_exe} -> {}", dst_helper.display()));
        }
    }

    // Install presets\ folder so GameSetup.exe can switch between 6GB..16GB+ and UMA Auto presets anytime.
    let src_presets_dir = if effective_source.join("presets").is_dir() {
        Some(effective_source.join("presets"))
    } else if effective_source.join("tequila").join("presets").is_dir() {
        Some(effective_source.join("tequila").join("presets"))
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
                for &(k, v) in cfg.preset.option_overrides() {
                    let _ = upsert_option_key(&opts_file, k, v);
                }
            }
            log.push(format!("Applied preset: {}", cfg.preset.label()));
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
        log.push("Note: No game folder set yet — place files in game\\ or run TEQUILA-Setup.exe again.".to_owned());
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
            let lnk = desktop.join("TEQUILA.lnk");
            create_shortcut(&lnk, &target_exe, &cfg.install_dir, "TEQUILA Launcher")?;
            log.push(format!("Created Desktop shortcut -> {}", lnk.display()));
        }
    }
    if cfg.start_menu_shortcut && !cfg.dry_run {
        if let Some(programs) = known_folder(CSIDL_PROGRAMS) {
            let sm_dir = programs.join("TEQUILA");
            let lnk = sm_dir.join("TEQUILA.lnk");
            create_shortcut(&lnk, &target_exe, &cfg.install_dir, "TEQUILA Launcher")?;
            if gamesetup_exe.is_file() {
                let _ = create_shortcut(&sm_dir.join("TEQUILA Game Setup.lnk"), &gamesetup_exe, &cfg.install_dir, "TEQUILA Pre-Launch Game Options");
            }
            if uninstall_exe.is_file() {
                let _ = create_shortcut(&sm_dir.join("Uninstall TEQUILA.lnk"), &uninstall_exe, &cfg.install_dir, "Uninstall TEQUILA Runtime");
            }
            log.push(format!("Created Start Menu shortcuts -> {}", sm_dir.display()));
        }
    }
    if !cfg.dry_run && (cfg.desktop_shortcut || cfg.start_menu_shortcut) {
        register_uninstall_entry(&cfg.install_dir);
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
const ID_COMBO_PRESET: i32 = 105;
const ID_CHK_DESKTOP: i32 = 106;
const ID_CHK_STARTMENU: i32 = 107;
const ID_BTN_INSTALL: i32 = 108;
const ID_BTN_CLOSE: i32 = 109;
const ID_EDIT_LOG: i32 = 110;

struct UiState {
    hw: HardwareInfo,
    source_root: PathBuf,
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
                PathBuf::from(r"C:\Games\TEQUILA")
            };
            let default_game = if default_install.join("game").join("game_scarlett_master.exe").is_file() {
                default_install.join("game").to_string_lossy().into_owned()
            } else {
                String::new()
            };

            unsafe {
                make_child(
                    hwnd, hinst, "STATIC", "TEQUILA v2.13.0 — Direct-UMA Runtime Setup",
                    SS_NOPREFIX, 0, 18, 14, 688, 28, 0, ui.font_title,
                );
                let subtitle = if detect_embedded_payload().is_some() {
                    "Standalone self-contained installer • Preserves existing saves & warm shader cache • No game files included"
                } else {
                    "Zero-dependency installer • Preserves existing saves & warm shader cache • No game files included"
                };
                make_child(
                    hwnd, hinst, "STATIC",
                    subtitle,
                    SS_NOPREFIX, 0, 18, 44, 688, 20, 0, ui.font_regular,
                );

                // Hardware detection group
                make_child(hwnd, hinst, "BUTTON", "Detected Hardware", BS_GROUPBOX, 0, 16, 70, 692, 96, 0, ui.font_bold);
                make_child(hwnd, hinst, "STATIC", &ui.hw.summary_line, SS_NOPREFIX, 0, 28, 92, 668, 34, 0, ui.font_bold);
                make_child(hwnd, hinst, "STATIC", &ui.hw.uma_advice, SS_NOPREFIX, 0, 28, 126, 668, 34, 0, ui.font_regular);

                // Install destination
                make_child(hwnd, hinst, "STATIC", "Install Folder (where launch.exe & runner\\ will live):", SS_NOPREFIX, 0, 18, 178, 688, 20, 0, ui.font_bold);
                make_child(
                    hwnd, hinst, "EDIT", &default_install.to_string_lossy(),
                    WS_TABSTOP | WS_BORDER | ES_AUTOHSCROLL, WS_EX_CLIENTEDGE,
                    18, 200, 588, 26, ID_EDIT_INSTALL, ui.font_regular,
                );
                make_child(
                    hwnd, hinst, "BUTTON", "Browse...",
                    WS_TABSTOP | BS_PUSHBUTTON, 0,
                    614, 199, 94, 28, ID_BTN_BROWSE_INSTALL, ui.font_regular,
                );

                // Game folder (optional zero-copy link)
                make_child(
                    hwnd, hinst, "STATIC",
                    "Existing Game Folder (contains game_scarlett_master.exe — linked without copying):",
                    SS_NOPREFIX, 0, 18, 238, 688, 20, 0, ui.font_bold,
                );
                make_child(
                    hwnd, hinst, "EDIT", &default_game,
                    WS_TABSTOP | WS_BORDER | ES_AUTOHSCROLL, WS_EX_CLIENTEDGE,
                    18, 260, 588, 26, ID_EDIT_GAME, ui.font_regular,
                );
                make_child(
                    hwnd, hinst, "BUTTON", "Browse...",
                    WS_TABSTOP | BS_PUSHBUTTON, 0,
                    614, 259, 94, 28, ID_BTN_BROWSE_GAME, ui.font_regular,
                );

                // Preset selector
                make_child(hwnd, hinst, "STATIC", "Graphics Preset (can be changed live in-game with F10):", SS_NOPREFIX, 0, 18, 298, 688, 20, 0, ui.font_bold);
                let combo = make_child(
                    hwnd, hinst, "COMBOBOX", "",
                    WS_TABSTOP | CBS_DROPDOWNLIST | WS_VSCROLL, 0,
                    18, 320, 690, 180, ID_COMBO_PRESET, ui.font_regular,
                );
                for preset in PresetId::ALL {
                    let w = to_wide(preset.label());
                    SendMessageW(combo, CB_ADDSTRING, 0, w.as_ptr() as Lparam);
                }
                SendMessageW(combo, CB_SETCURSEL, ui.hw.recommended_preset.index(), 0);

                // Shortcuts
                let chk_d = make_child(
                    hwnd, hinst, "BUTTON", "Create Desktop shortcut (TEQUILA)",
                    WS_TABSTOP | BS_AUTOCHECKBOX, 0,
                    18, 358, 300, 24, ID_CHK_DESKTOP, ui.font_regular,
                );
                SendMessageW(chk_d, BM_SETCHECK, BST_CHECKED, 0);

                let chk_s = make_child(
                    hwnd, hinst, "BUTTON", "Create Start Menu shortcut",
                    WS_TABSTOP | BS_AUTOCHECKBOX, 0,
                    336, 358, 300, 24, ID_CHK_STARTMENU, ui.font_regular,
                );
                SendMessageW(chk_s, BM_SETCHECK, BST_CHECKED, 0);

                // Status log box
                let ready_msg = if let Some(p) = detect_embedded_payload() {
                    format!(
                        "Standalone installer ready ({:.1} MB runtime bundled).\r\nExisting runner\\data\\7952987A\\storage saves and runner\\cache\\ shader caches are always preserved.",
                        p.len as f64 / (1024.0 * 1024.0)
                    )
                } else {
                    "Ready to install TEQUILA.\r\nExisting runner\\data\\7952987A\\storage saves and runner\\cache\\ shader caches are always preserved.".to_owned()
                };
                make_child(
                    hwnd, hinst, "EDIT",
                    &ready_msg,
                    WS_BORDER | ES_MULTILINE | ES_READONLY | WS_VSCROLL, WS_EX_CLIENTEDGE,
                    18, 392, 690, 120, ID_EDIT_LOG, ui.font_regular,
                );

                // Buttons
                make_child(
                    hwnd, hinst, "BUTTON", "Install TEQUILA",
                    WS_TABSTOP | BS_DEFPUSHBUTTON, 0,
                    470, 524, 134, 34, ID_BTN_INSTALL, ui.font_bold,
                );
                make_child(
                    hwnd, hinst, "BUTTON", "Close",
                    WS_TABSTOP | BS_PUSHBUTTON, 0,
                    614, 524, 94, 34, ID_BTN_CLOSE, ui.font_regular,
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
            match id {
                ID_BTN_BROWSE_INSTALL => {
                    if let Some(p) = browse_folder(hwnd, "Select TEQUILA installation folder") {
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
                        let t = to_wide("TEQUILA Setup");
                        unsafe { MessageBoxW(hwnd, m.as_ptr(), t.as_ptr(), MB_OK | MB_ICONERROR); }
                        return 0;
                    }
                    let game_text = get_control_text(hwnd, ID_EDIT_GAME);
                    let combo = unsafe { GetDlgItem(hwnd, ID_COMBO_PRESET) };
                    let sel = unsafe { SendMessageW(combo, CB_GETCURSEL, 0, 0) } as usize;
                    let preset = PresetId::ALL.get(sel).copied().unwrap_or(ui.hw.recommended_preset);
                    let desktop = unsafe { SendMessageW(GetDlgItem(hwnd, ID_CHK_DESKTOP), BM_GETCHECK, 0, 0) } == BST_CHECKED as isize;
                    let start_menu = unsafe { SendMessageW(GetDlgItem(hwnd, ID_CHK_STARTMENU), BM_GETCHECK, 0, 0) } == BST_CHECKED as isize;

                    let btn = unsafe { GetDlgItem(hwnd, ID_BTN_INSTALL) };
                    unsafe { EnableWindow(btn, 0); }
                    set_control_text(hwnd, ID_EDIT_LOG, "Extracting and installing TEQUILA runtime and presets...");
                    unsafe { UpdateWindow(hwnd); }

                    let cfg = InstallConfig {
                        source_root: ui.source_root.clone(),
                        install_dir: PathBuf::from(install_text.trim()),
                        game_dir: (!game_text.trim().is_empty()).then(|| PathBuf::from(game_text.trim())),
                        preset,
                        total_uma_mb: ui.hw.total_uma_mb,
                        desktop_shortcut: desktop,
                        start_menu_shortcut: start_menu,
                        dry_run: false,
                    };

                    match perform_install(&cfg) {
                        Ok(summary) => {
                            let full = format!("Installation complete!\r\n\r\n{summary}");
                            set_control_text(hwnd, ID_EDIT_LOG, &full);
                            let m = to_wide("TEQUILA installed successfully!\n\n• Run launch.exe (or your TEQUILA shortcut) to play.\n• Run GameSetup.exe anytime to change resolution, FSR, or GPU memory options before launching.\n• Run uninstall.exe to cleanly remove TEQUILA without touching your game files.");
                            let t = to_wide("TEQUILA Setup Complete");
                            unsafe { MessageBoxW(hwnd, m.as_ptr(), t.as_ptr(), MB_OK | MB_ICONINFORMATION); }
                        }
                        Err(err) => {
                            set_control_text(hwnd, ID_EDIT_LOG, &format!("Install failed:\r\n{err}"));
                            let m = to_wide(&err);
                            let t = to_wide("TEQUILA Setup Error");
                            unsafe { MessageBoxW(hwnd, m.as_ptr(), t.as_ptr(), MB_OK | MB_ICONERROR); }
                        }
                    }
                    unsafe { EnableWindow(btn, 1); }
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

fn run_gui(hw: HardwareInfo, source_root: PathBuf) -> i32 {
    unsafe {
        let _ = CoInitializeEx(null_mut(), COINIT_APARTMENTTHREADED);
        let face = to_wide("Segoe UI");
        let font_regular = CreateFontW(-14, 0, 0, 0, 400, 0, 0, 0, 1, 0, 0, 5, 0, face.as_ptr());
        let font_bold = CreateFontW(-14, 0, 0, 0, 600, 0, 0, 0, 1, 0, 0, 5, 0, face.as_ptr());
        let font_title = CreateFontW(-20, 0, 0, 0, 700, 0, 0, 0, 1, 0, 0, 5, 0, face.as_ptr());

        let _ = UI.set(UiState {
            hw,
            source_root,
            font_regular,
            font_bold,
            font_title,
        });

        let hinst = GetModuleHandleW(null());
        let class_name = to_wide("TEQUILA_SETUP_WND");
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

        let win_w = 740;
        let win_h = 610;
        let sx = GetSystemMetrics(0);
        let sy = GetSystemMetrics(1);
        let x = ((sx - win_w) / 2).max(40);
        let y = ((sy - win_h) / 2).max(40);

        let title = to_wide("TEQUILA v2.13.0 Setup");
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

// ============================================================================
// Entry Point (CLI Unattended Mode + GUI Wizard)
// ============================================================================

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let hw = detect_hardware();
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
    let mut preset = hw.recommended_preset;
    let mut desktop = true;
    let mut start_menu = true;
    let mut dry_run = false;
    let mut probe_only = false;

    let mut i = 0;
    while i < args.len() {
        match args[i].to_ascii_lowercase().as_str() {
            "--probe" | "-p" => probe_only = true,
            "--dry-run" => dry_run = true,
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
                match PresetId::parse_cli(&args[i]) {
                    Some(p) => preset = p,
                    None => {
                        eprintln!("Unknown preset '{}'. Valid: uma-auto, 6gb, 8gb, 8gb-quality, 12gb, 16gb, 4k, keep", args[i]);
                        std::process::exit(2);
                    }
                }
            }
            "--version" | "-v" => {
                println!("TEQUILA-Setup v2.13.0");
                std::process::exit(0);
            }
            "--help" | "-h" => {
                println!("TEQUILA-Setup.exe v2.13.0 — Native Windows Installer for TEQUILA");
                println!("Run with no arguments to launch the GUI wizard.");
                println!("CLI flags:");
                println!("  --probe                           Print detected GPU/VRAM/UMA/RAM info");
                println!("  --install-dir <path>              Target TEQUILA install folder");
                println!("  --game-dir <path>                 Optional existing game folder (zero-copy link)");
                println!("  --preset <uma-auto|6gb|8gb|8gb-quality|12gb|16gb|4k|keep>");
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

    println!("TEQUILA Hardware Probe:");
    println!("  {}", hw.summary_line);
    println!("  {}", hw.uma_advice);
    println!("  Recommended preset: {}", hw.recommended_preset.label());
    println!("  Strix Halo detected: {} (AMD: {})", hw.is_strix_halo, hw.is_amd);

    if probe_only {
        std::process::exit(0);
    }

    let Some(install_dir) = install_dir else {
        eprintln!("Missing --install-dir <path> for CLI install (or run without arguments for GUI).");
        std::process::exit(2);
    };

    let cfg = InstallConfig {
        source_root,
        install_dir,
        game_dir,
        preset,
        total_uma_mb: hw.total_uma_mb,
        desktop_shortcut: desktop,
        start_menu_shortcut: start_menu,
        dry_run,
    };

    match perform_install(&cfg) {
        Ok(summary) => {
            println!("\nTEQUILA install succeeded:\n{summary}");
            std::process::exit(0);
        }
        Err(err) => {
            eprintln!("\nTEQUILA install failed:\n{err}");
            std::process::exit(1);
        }
    }
}
