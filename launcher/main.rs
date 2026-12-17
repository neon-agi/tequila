#![windows_subsystem = "windows"]

use std::collections::HashMap;
use std::env;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::os::windows::ffi::OsStrExt;
use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::{Command, Stdio};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const MB_OK: u32 = 0x0000_0000;
const MB_ICONERROR: u32 = 0x0000_0010;
const S_OK: i32 = 0;
const D3D_FEATURE_LEVEL_11_0: u32 = 0xb000;
const D3D12_FEATURE_ARCHITECTURE1: u32 = 16;

#[repr(C)]
#[derive(Clone, Copy)]
struct Guid {
    data1: u32,
    data2: u16,
    data3: u16,
    data4: [u8; 8],
}

const IID_IDXGI_FACTORY1: Guid = Guid {
    data1: 0x770aae78,
    data2: 0xf26f,
    data3: 0x4dba,
    data4: [0xa8, 0x29, 0x25, 0x3c, 0x83, 0xd1, 0xb3, 0x87],
};

const IID_ID3D12_DEVICE: Guid = Guid {
    data1: 0x189819f1,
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

#[link(name = "kernel32")]
unsafe extern "system" {
    fn LoadLibraryW(lp_lib_file_name: *const u16) -> *mut core::ffi::c_void;
    fn GetProcAddress(h_module: *mut core::ffi::c_void, lp_proc_name: *const u8) -> *mut core::ffi::c_void;
    fn FreeLibrary(h_lib_module: *mut core::ffi::c_void) -> i32;
    fn GlobalMemoryStatusEx(lp_buffer: *mut MemoryStatusEx) -> i32;
}

#[link(name = "user32")]
unsafe extern "system" {
    fn MessageBoxW(hwnd: *mut core::ffi::c_void, text: *const u16, caption: *const u16, flags: u32) -> i32;
}

fn query_adapter_uma(adapter: *mut core::ffi::c_void, dedicated_mb: u64, shared_mb: u64) -> bool {
    let fallback = dedicated_mb <= 2048 && shared_mb >= 3000;
    unsafe {
        let mut dll: Vec<u16> = std::ffi::OsStr::new("d3d12.dll").encode_wide().collect();
        dll.push(0);
        let d3d12 = LoadLibraryW(dll.as_ptr());
        if d3d12.is_null() {
            return fallback;
        }
        let sym = GetProcAddress(d3d12, b"D3D12CreateDevice\0".as_ptr());
        let mut result = fallback;
        if !sym.is_null() {
            type CreateDeviceFn = unsafe extern "system" fn(
                *mut core::ffi::c_void,
                u32,
                *const Guid,
                *mut *mut core::ffi::c_void,
            ) -> i32;
            let create_dev: CreateDeviceFn = std::mem::transmute(sym);
            let mut dev: *mut core::ffi::c_void = core::ptr::null_mut();
            if create_dev(adapter, D3D_FEATURE_LEVEL_11_0, &IID_ID3D12_DEVICE, &mut dev) == S_OK && !dev.is_null() {
                let vtbl = *(dev as *const *const usize);
                type ReleaseFn = unsafe extern "system" fn(*mut core::ffi::c_void) -> u32;
                type CheckFeatureFn =
                    unsafe extern "system" fn(*mut core::ffi::c_void, u32, *mut core::ffi::c_void, u32) -> i32;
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

/// Automatically selects Xbox Series S profile when effective GPU VRAM is in the
/// 4 GB or 6 GB tier (< 7 GiB discrete VRAM, or <= 16 GB total unified RAM UMA APU
/// with < 7 GiB dedicated carveout), keeping >= 8 GB GPUs and >= 24 GB UMA on Series X.
fn auto_prefer_series_s() -> bool {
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

    let mut best: Option<(u32, u64, u64, bool)> = None;
    unsafe {
        let mut dll: Vec<u16> = std::ffi::OsStr::new("dxgi.dll").encode_wide().collect();
        dll.push(0);
        let dxgi = LoadLibraryW(dll.as_ptr());
        if !dxgi.is_null() {
            let sym = GetProcAddress(dxgi, b"CreateDXGIFactory1\0".as_ptr());
            if !sym.is_null() {
                type CreateFactory1Fn =
                    unsafe extern "system" fn(*const Guid, *mut *mut core::ffi::c_void) -> i32;
                let create_factory: CreateFactory1Fn = std::mem::transmute(sym);
                let mut factory: *mut core::ffi::c_void = core::ptr::null_mut();
                if create_factory(&IID_IDXGI_FACTORY1, &mut factory) == S_OK && !factory.is_null() {
                    let f_vtbl = *(factory as *const *const usize);
                    type ReleaseFn = unsafe extern "system" fn(*mut core::ffi::c_void) -> u32;
                    type EnumAdapters1Fn = unsafe extern "system" fn(
                        *mut core::ffi::c_void,
                        u32,
                        *mut *mut core::ffi::c_void,
                    ) -> i32;
                    let enum_adapters1: EnumAdapters1Fn = std::mem::transmute(*f_vtbl.add(12));
                    let f_release: ReleaseFn = std::mem::transmute(*f_vtbl.add(2));
                    let mut idx = 0u32;
                    loop {
                        let mut adapter: *mut core::ffi::c_void = core::ptr::null_mut();
                        if enum_adapters1(factory, idx, &mut adapter) != S_OK || adapter.is_null() {
                            break;
                        }
                        idx += 1;
                        let a_vtbl = *(adapter as *const *const usize);
                        type GetDesc1Fn =
                            unsafe extern "system" fn(*mut core::ffi::c_void, *mut DxgiAdapterDesc1) -> i32;
                        let get_desc1: GetDesc1Fn = std::mem::transmute(*a_vtbl.add(10));
                        let a_release: ReleaseFn = std::mem::transmute(*a_vtbl.add(2));
                        let mut desc: DxgiAdapterDesc1 = std::mem::zeroed();
                        if get_desc1(adapter, &mut desc) == S_OK && (desc.flags & 2) == 0 {
                            let l1 = (desc.dedicated_video_memory as u64) / (1024 * 1024);
                            let l0 = (desc.shared_system_memory as u64) / (1024 * 1024);
                            let take = match best {
                                None => true,
                                Some((bv, bl1, _, _)) => {
                                    (desc.vendor_id == 0x1002 && bv != 0x1002) || l1 > bl1
                                }
                            };
                            if take {
                                let is_uma = query_adapter_uma(adapter, l1, l0);
                                best = Some((desc.vendor_id, l1, l0, is_uma));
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

    let Some((_, dedicated_mb, _, is_uma)) = best else {
        return false;
    };
    if !is_uma {
        dedicated_mb > 0 && dedicated_mb < 7_000
    } else {
        let total_uma_mb = dedicated_mb.saturating_add(os_ram_mb);
        // <= 16 GB unified-memory handhelds/laptops (e.g. ROG Ally Z1 Extreme 16 GB) default to
        // Xbox Series S in UMA Auto Mode (`console = default`) so CPU RAM + GPU VRAM fit inside
        // ~13 GB post-Windows memory without pagefile thrashing; 24 GB+ (Ally X, Strix Halo) run Series X.
        total_uma_mb > 0 && total_uma_mb < 20_000
    }
}

fn show_error(title: &str, message: &str) {
    let mut t: Vec<u16> = std::ffi::OsStr::new(title).encode_wide().collect();
    t.push(0);
    let mut m: Vec<u16> = std::ffi::OsStr::new(message).encode_wide().collect();
    m.push(0);
    // SAFETY: null-terminated UTF-16 buffers valid for the duration of the call.
    unsafe {
        MessageBoxW(core::ptr::null_mut(), m.as_ptr(), t.as_ptr(), MB_OK | MB_ICONERROR);
    }
}

fn parse_options(path: &Path) -> HashMap<String, String> {
    let mut opts = HashMap::new();
    let Ok(content) = fs::read_to_string(path) else {
        return opts;
    };
    for line in content.lines() {
        let stripped = match line.find([';', '#']) {
            Some(idx) => &line[..idx],
            None => line,
        }
        .trim();
        if stripped.is_empty() {
            continue;
        }
        if let Some((k, v)) = stripped.split_once('=') {
            opts.insert(k.trim().to_ascii_lowercase(), v.trim().to_ascii_lowercase());
        }
    }
    opts
}

fn opt<'a>(opts: &'a HashMap<String, String>, key: &str, default: &'a str) -> &'a str {
    opts.get(key).map(String::as_str).unwrap_or(default)
}

fn resolve_game_exe(root: &Path, runner_dir: &Path) -> Result<std::path::PathBuf, String> {
    let local = root.join("game").join("game_scarlett_master.exe");
    if local.is_file() {
        return Ok(local);
    }
    if let Ok(env_dir) = env::var("TEQUILA_GAME_DIR") {
        let p = std::path::PathBuf::from(env_dir.trim());
        let candidate = if p.is_file() { p } else { p.join("game_scarlett_master.exe") };
        if candidate.is_file() {
            return Ok(candidate);
        }
    }
    if let Ok(saved) = fs::read_to_string(runner_dir.join("game_dir.txt")) {
        let trimmed = saved.trim().trim_matches('"');
        if !trimmed.is_empty() {
            let p = std::path::PathBuf::from(trimmed);
            let candidate = if p.is_file() { p } else { p.join("game_scarlett_master.exe") };
            if candidate.is_file() {
                return Ok(candidate);
            }
        }
    }
    Err(format!(
        "Game executable not found.\n\nExpected either:\n  {}\nor a valid game folder path saved in:\n  {}\n\nRun GameSetup.exe or TEQUILA-Setup.exe to configure your game folder.",
        local.display(),
        runner_dir.join("game_dir.txt").display()
    ))
}

fn ensure_series_s_gi_safeguard(data_dir: &Path) {
    let settings = data_dir.join("7952987A").join("settings.ini");
    let text = fs::read_to_string(&settings).unwrap_or_else(|_| "[picture]\r\n".to_owned());
    let has_gi = text.lines().any(|line| {
        let t = line.trim_start();
        !t.starts_with(';')
            && !t.starts_with('#')
            && t.split_once('=')
                .is_some_and(|(k, _)| k.trim().eq_ignore_ascii_case("global_illumination_quality"))
    });
    if !has_gi {
        if let Some(parent) = settings.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let updated = format!("{}\r\nglobal_illumination_quality = medium\r\n", text.trim_end());
        let _ = fs::write(&settings, updated);
    }
}

fn run() -> Result<i32, String> {
    let mut cli_console: Option<bool> = None;
    let mut profile = false;
    let mut intro = false;
    for arg in env::args().skip(1) {
        match arg.to_ascii_lowercase().as_str() {
            "--series-s" | "-seriess" | "-s" => cli_console = Some(true),
            "--series-x" | "-seriesx" | "-x" => cli_console = Some(false),
            "--profile" | "-profile" | "-p" => profile = true,
            "--intro" | "-intro" | "-i" => intro = true,
            _ => {}
        }
    }

    let exe = env::current_exe().map_err(|e| format!("Failed to resolve launcher path: {e}"))?;
    let root = exe
        .parent()
        .ok_or_else(|| "Failed to resolve workspace root directory".to_owned())?;

    let runner_dir = root.join("runner");
    let game_exe = resolve_game_exe(root, &runner_dir)?;
    let bin_dir = runner_dir.join("bin");
    let tequila_exe = bin_dir.join("tequila.exe");
    if !tequila_exe.is_file() {
        return Err(format!("TEQUILA runtime binary not found:\n{}", tequila_exe.display()));
    }

    let cache_dir = runner_dir.join("cache");
    let data_dir = runner_dir.join("data");
    let logs_dir = runner_dir.join("logs");
    fs::create_dir_all(&cache_dir).map_err(|e| format!("Failed to create cache dir: {e}"))?;
    fs::create_dir_all(&data_dir).map_err(|e| format!("Failed to create data dir: {e}"))?;
    fs::create_dir_all(&logs_dir).map_err(|e| format!("Failed to create logs dir: {e}"))?;

    let opts = parse_options(&runner_dir.join("options.ini"));
    let card_budget_mb = opt(&opts, "card_budget", "default")
        .parse::<u64>()
        .ok()
        .filter(|&mb| mb > 0);
    let series_s = match cli_console {
        Some(v) => v,
        None => match opt(&opts, "console", "default") {
            "series-s" | "seriess" | "s" => true,
            "series-x" | "seriesx" | "x" => false,
            _ => card_budget_mb.is_some_and(|mb| mb <= 6_500) || auto_prefer_series_s(),
        },
    };
    if series_s {
        ensure_series_s_gi_safeguard(&data_dir);
    }

    let log_path = logs_dir.join("play.log");
    let err_path = logs_dir.join("play.log.err");
    let stdout_file =
        File::create(&log_path).map_err(|e| format!("Failed to open {} for writing: {e}", log_path.display()))?;
    let stderr_file =
        File::create(&err_path).map_err(|e| format!("Failed to open {} for writing: {e}", err_path.display()))?;

    let mut cmd = Command::new(&tequila_exe);
    cmd.current_dir(&runner_dir);
    cmd.creation_flags(CREATE_NO_WINDOW);
    cmd.stdout(Stdio::from(stdout_file));
    cmd.stderr(Stdio::from(stderr_file));

    // Clear inherited TEQUILA_* variables so options.ini and launcher defaults control the run.
    for (k, _) in env::vars() {
        if k.to_ascii_uppercase().starts_with("TEQUILA_") {
            cmd.env_remove(k);
        }
    }

    // Core containment & Strix Halo v3.1 runtime flags.
    cmd.env("TEQUILA_CACHE_DIR", &cache_dir);
    cmd.env("TEQUILA_DATA_DIR", &data_dir);
    cmd.env("TEQUILA_CONTROLS_INI", runner_dir.join("controls.ini"));
    cmd.env("TEQUILA_FSR_PATH", bin_dir.join("fsr"));
    cmd.env("TEQUILA_DISPLAY_MODE", "borderless");
    cmd.env("TEQUILA_BORDERLESS_EXACT", "1");
    cmd.env("TEQUILA_PACK_COPIES", "1");
    cmd.env("TEQUILA_DESCRIPTOR_STRIPES", "1");
    cmd.env("TEQUILA_COPY_MEMO", "1");
    cmd.env("TEQUILA_TEXTURE_AT_CACHE", "1");
    match opt(&opts, "alias_share", "default") {
        "on" | "1" | "true" => {
            cmd.env("TEQUILA_ALIAS_SHARE", "1");
        }
        "off" | "0" | "false" => {
            cmd.env("TEQUILA_ALIAS_SHARE", "0");
        }
        _ => {}
    }
    match opt(&opts, "uma_mode", "default") {
        "on" | "1" | "true" | "auto" => {
            cmd.env("TEQUILA_UMA_MODE", "1");
        }
        "off" | "0" | "false" => {
            cmd.env("TEQUILA_UMA_MODE", "0");
        }
        _ => {}
    }
    match opt(&opts, "purge_dxil", "default") {
        "on" | "1" | "true" => {
            cmd.env("TEQUILA_PURGE_DXIL", "1");
        }
        "off" | "0" | "false" => {
            cmd.env("TEQUILA_PURGE_DXIL", "0");
        }
        _ => {}
    }
    // Modern KB+M defaults (live auto-switch with gamepad + F10 Controls right-stick bindings).
    cmd.env("TEQUILA_MOUSE_CAMERA", "direct");
    cmd.env("TEQUILA_KEYBOARD_DRIVING", "1");
    cmd.env("TEQUILA_VEHICLE_AUTO_CENTER", "0");

    if opt(&opts, "shader_replace", "on") == "off" {
        let none_dir = bin_dir.join("shader-replace-none");
        let _ = fs::create_dir_all(&none_dir);
        cmd.env("TEQUILA_SHADER_REPLACE", none_dir);
    } else {
        let sr_dir = bin_dir.join("shader-replace");
        if sr_dir.is_dir() {
            cmd.env("TEQUILA_SHADER_REPLACE", sr_dir);
        }
    }

    if profile {
        cmd.env("TEQUILA_CARD_TIMES", "1");
    }

    // Apply options.ini overrides.
    let set_if_not_default = |cmd: &mut Command, key: &str, env_name: &str, default: &str| {
        let v = opt(&opts, key, default);
        if v != "default" {
            cmd.env(env_name, v);
        }
    };
    set_if_not_default(&mut cmd, "frame_rate", "TEQUILA_FRAME_RATE", "default");
    set_if_not_default(&mut cmd, "wave_lanes", "TEQUILA_HOST_MAX_WAVE", "default");
    set_if_not_default(&mut cmd, "fsr_version", "TEQUILA_FSR_VERSION", "3.1.6");
    set_if_not_default(&mut cmd, "fsr_fg_version", "TEQUILA_FSR_FG_VERSION", "3.1");
    set_if_not_default(&mut cmd, "kept_mips_mb", "TEQUILA_KEPT_MIPS_MB", "default");
    set_if_not_default(&mut cmd, "ram_budget", "TEQUILA_RAM_BUDGET_MB", "default");
    set_if_not_default(&mut cmd, "drawn_cap", "TEQUILA_DRAWN_CAP", "default");
    set_if_not_default(&mut cmd, "compile_threads", "TEQUILA_PRELOAD_THREADS", "default");
    set_if_not_default(&mut cmd, "heap_nonuniform", "TEQUILA_HEAP_NONUNIFORM", "default");
    set_if_not_default(&mut cmd, "amd_leave_out", "TEQUILA_AMD_LEAVE_OUT", "default");
    set_if_not_default(&mut cmd, "amd_fast_lower", "TEQUILA_AMD_FAST_LOWER", "default");
    set_if_not_default(&mut cmd, "audio_gain", "TEQUILA_DSP_GAIN", "default");
    // Recording threads (`TEQUILA_SUBRENDER_WORKERS`): default (8, the title's async
    // compute switched off for the track slots), or 5 to keep the title's own 5
    // threads with its async compute queue on (experimental), or 6..8.
    set_if_not_default(&mut cmd, "recording_threads", "TEQUILA_SUBRENDER_WORKERS", "default");

    match opt(&opts, "controls", "default") {
        "mnk" => {
            cmd.env("TEQUILA_CONTROLS", "mnk");
        }
        "pad" => {
            cmd.env("TEQUILA_CONTROLS", "pad");
        }
        "auto" => {
            cmd.env("TEQUILA_CONTROLS", "auto");
        }
        _ => {}
    }
    match opt(&opts, "mouse_camera", "default") {
        "stick" => {
            cmd.env("TEQUILA_MOUSE_CAMERA", "stick");
        }
        "direct" => {
            cmd.env("TEQUILA_MOUSE_CAMERA", "direct");
        }
        _ => {}
    }
    match opt(&opts, "keyboard_driving", "default") {
        "off" | "0" => {
            cmd.env("TEQUILA_KEYBOARD_DRIVING", "0");
        }
        "on" | "1" => {
            cmd.env("TEQUILA_KEYBOARD_DRIVING", "1");
        }
        _ => {}
    }
    match opt(&opts, "vehicle_auto_center", "default") {
        "on" | "1" => {
            cmd.env("TEQUILA_VEHICLE_AUTO_CENTER", "1");
        }
        "off" | "0" => {
            cmd.env("TEQUILA_VEHICLE_AUTO_CENTER", "0");
        }
        _ => {}
    }
    if opt(&opts, "uma_zerocopy", "off") == "on" {
        cmd.env("TEQUILA_UMA_ZEROCOPY", "1");
    }
    if opt(&opts, "gpu_debug", "off") == "on" {
        cmd.env("TEQUILA_D3D12_DRED", "1");
    }
    let pipeline_wait = opt(&opts, "pipeline_wait", "4");
    if pipeline_wait != "full" {
        cmd.env("TEQUILA_PIPELINE_WAIT_MS", pipeline_wait);
    }
    let cpu_cores = opt(&opts, "cpu_cores", "fast");
    if cpu_cores != "fast" {
        cmd.env("TEQUILA_CORES", cpu_cores);
    }
    let leave_out = opt(&opts, "leave_out", "none");
    if leave_out != "none" {
        cmd.env("TEQUILA_LEAVE_OUT", leave_out);
    }
    if opt(&opts, "fg_hudless", "on") == "off" {
        cmd.env("TEQUILA_FG_HUDLESS", "0");
    }
    if opt(&opts, "mesh_counts", "default") == "exact" {
        cmd.env("TEQUILA_MESH_COUNTS", "exact");
    }
    match opt(&opts, "no_live_quads", "default") {
        "off" => {
            cmd.env("TEQUILA_NO_LIVE_QUADS", "0");
        }
        "default" => {}
        other => {
            cmd.env("TEQUILA_NO_LIVE_QUADS", other);
        }
    }
    if opt(&opts, "defer_discards", "off") == "on" {
        cmd.env("TEQUILA_DEFER_DISCARDS", "1");
    }
    if opt(&opts, "pipeline_hold", "all") == "drawn" {
        cmd.env("TEQUILA_PIPELINE_HOLD", "drawn");
    }
    if opt(&opts, "fg_proxy", "off") == "on" {
        cmd.env("TEQUILA_FSR_FG_PROXY", "1");
    }
    if opt(&opts, "game_taa", "auto") == "keep" {
        cmd.env("TEQUILA_KEEP_GAME_TAA", "1");
    }
    if opt(&opts, "bindings_only", "off") == "on" {
        cmd.env("TEQUILA_BINDINGS_ONLY", "1");
    }
    let prompts = opt(&opts, "prompts", "auto");
    if prompts != "auto" {
        cmd.env("TEQUILA_PROMPTS", prompts);
    }
    match opt(&opts, "antilag2", "off") {
        "on" => {
            cmd.env("TEQUILA_ANTILAG2", "1");
        }
        "off" => {
            cmd.env("TEQUILA_ANTILAG2", "0");
        }
        _ => {}
    }
    match opt(&opts, "heap_first_lane", "default") {
        "on" => {
            cmd.env("TEQUILA_HEAP_FIRST_LANE", "1");
        }
        "off" => {
            cmd.env("TEQUILA_HEAP_FIRST_LANE", "0");
        }
        _ => {}
    }
    if opt(&opts, "audio_reverb", "on") == "off" {
        cmd.env("TEQUILA_DSP_CONVOLVE", "0");
    }
    if opt(&opts, "byte_views", "default") == "off" {
        cmd.env("TEQUILA_BYTE_VIEWS", "0");
    }

    // Build tequila.exe command-line arguments.
    cmd.arg("run").arg(&game_exe).arg("--execute");
    if series_s {
        cmd.arg("--console").arg("series-s");
    }
    let stream_budget = opt(&opts, "stream_budget", "default");
    if stream_budget != "default" {
        cmd.arg("--stream-budget").arg(stream_budget);
    }
    let card_budget = opt(&opts, "card_budget", "default");
    if card_budget != "default" {
        cmd.arg("--card-budget").arg(card_budget);
    }
    cmd.arg("--");
    if !intro {
        cmd.arg("-skipToIIS");
    }

    let status = cmd
        .status()
        .map_err(|e| format!("Failed to start {}:\n{e}", tequila_exe.display()))?;

    // Merge stderr into play.log cleanly on exit.
    if let Ok(mut err_file) = File::open(&err_path)
        && let Ok(mut out_file) = OpenOptions::new().append(true).open(&log_path)
    {
        let _ = io::copy(&mut err_file, &mut out_file);
        let _ = out_file.flush();
    }
    let _ = fs::remove_file(&err_path);

    Ok(status.code().unwrap_or(1))
}

fn main() {
    match run() {
        Ok(0) => {}
        Ok(code) => {
            show_error(
                "TEQUILA Launcher",
                &format!(
                    "The game exited unexpectedly (exit code {code}).\n\nCheck runner\\logs\\play.log for details."
                ),
            );
            std::process::exit(code);
        }
        Err(msg) => {
            show_error("TEQUILA Launcher", &msg);
            std::process::exit(1);
        }
    }
}
