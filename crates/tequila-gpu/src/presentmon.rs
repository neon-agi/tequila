//! Optional Intel PresentMon v2 SDK (`PresentMonAPI2Loader.dll`) integration
//! plus a zero-dependency native per-frame CSV recorder (`TEQUILA_FRAME_CSV`).
//!
//! - **Live overlay telemetry (`live_stats()`):** dynamically loads
//!   `PresentMonAPI2Loader.dll` (bundled under `runner\bin\presentmon\` or
//!   installed under `C:\Program Files\Intel\PresentMon\SDK\`) and connects to
//!   `PresentMonService` with **zero Administrator prompt**. If unavailable,
//!   returns `None` silently and TEQUILA falls back to its own telemetry.
//! - **PresentMon 2.x CSV capture (`TEQUILA_PM_CSV` / `toggle_csv()`):** writes
//!   the exact 28-column PresentMon 2.x schema on a dedicated background thread.
//! - **Native frame CSV (`TEQUILA_FRAME_CSV`):** guaranteed fallback on every
//!   machine (`TimeInMs,MsBetweenPresents,Draws,VramL1MB,RamMB,Marker`).

use std::ffi::c_void;
use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

const PM_STATUS_SUCCESS: i32 = 0;

// Exact metric indices verified against Intel PresentMon 2.6.0 `PresentMonAPI.h` (API v3.4).
const PM_METRIC_SWAP_CHAIN_ADDRESS: u32 = 1;
const PM_METRIC_CPU_START_TIME: u32 = 6;
const PM_METRIC_CPU_BUSY: u32 = 9;
const PM_METRIC_CPU_WAIT: u32 = 10;
const PM_METRIC_GPU_TIME: u32 = 13;
const PM_METRIC_GPU_BUSY: u32 = 14;
const PM_METRIC_GPU_WAIT: u32 = 15;
const PM_METRIC_DROPPED_FRAMES: u32 = 16;
const PM_METRIC_SYNC_INTERVAL: u32 = 18;
const PM_METRIC_PRESENT_FLAGS: u32 = 19;
const PM_METRIC_PRESENT_MODE: u32 = 20;
const PM_METRIC_PRESENT_RUNTIME: u32 = 21;
const PM_METRIC_ALLOWS_TEARING: u32 = 22;
const PM_METRIC_GPU_LATENCY: u32 = 23;
const PM_METRIC_DISPLAY_LATENCY: u32 = 24;
const PM_METRIC_CLICK_TO_PHOTON_LATENCY: u32 = 25;
const PM_METRIC_ANIMATION_ERROR: u32 = 64;
const PM_METRIC_ALL_INPUT_TO_PHOTON_LATENCY: u32 = 65;
const PM_METRIC_ANIMATION_TIME: u32 = 67;
const PM_METRIC_PRESENT_START_TIME: u32 = 76;
const PM_METRIC_BETWEEN_PRESENTS: u32 = 78;
const PM_METRIC_IN_PRESENT_API: u32 = 79;
const PM_METRIC_BETWEEN_DISPLAY_CHANGE: u32 = 80;
const PM_METRIC_UNTIL_DISPLAYED: u32 = 81;
const PM_METRIC_RENDER_PRESENT_LATENCY: u32 = 82;
const PM_METRIC_BETWEEN_SIMULATION_START: u32 = 83;
const PM_METRIC_BETWEEN_APP_START: u32 = 86;
const PM_METRIC_PRESENTED_FRAME_TIME: u32 = 87;
const PM_METRIC_FLIP_DELAY: u32 = 88;

const PM_STAT_NONE: u32 = 0;
const PM_STAT_AVG: u32 = 1;
const PM_STAT_NEWEST_POINT: u32 = 12;

const PM2_CSV_HEADER: &str = "Application,ProcessID,SwapChainAddress,PresentRuntime,SyncInterval,PresentFlags,AllowsTearing,PresentMode,TimeInMs,MsBetweenSimulationStart,MsBetweenPresents,MsBetweenDisplayChange,MsInPresentAPI,MsRenderPresentLatency,MsUntilDisplayed,CPUStartTimeInMs,MsBetweenAppStart,MsCPUBusy,MsCPUWait,MsGPULatency,MsGPUTime,MsGPUBusy,MsGPUWait,MsAnimationError,AnimationTime,MsFlipDelay,MsAllInputToPhotonLatency,MsClickToPhotonLatency";

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
struct PmQueryElement {
    metric: u32,
    stat: u32,
    device_id: u32,
    array_index: u32,
    data_offset: u64,
    data_size: u64,
}

impl PmQueryElement {
    const fn new(metric: u32, stat: u32) -> Self {
        Self {
            metric,
            stat,
            device_id: 0,
            array_index: 0,
            data_offset: 0,
            data_size: 0,
        }
    }
}

type PmOpenSessionFn = unsafe extern "C" fn(*mut *mut c_void) -> i32;
type PmCloseSessionFn = unsafe extern "C" fn(*mut c_void) -> i32;
type PmStartTrackingProcessFn = unsafe extern "C" fn(*mut c_void, u32) -> i32;
type PmStopTrackingProcessFn = unsafe extern "C" fn(*mut c_void, u32) -> i32;
type PmRegisterDynamicQueryFn =
    unsafe extern "C" fn(*mut c_void, *mut *mut c_void, *mut PmQueryElement, u64, f64, f64) -> i32;
type PmFreeDynamicQueryFn = unsafe extern "C" fn(*mut c_void) -> i32;
type PmPollDynamicQueryFn =
    unsafe extern "C" fn(*mut c_void, u32, *mut u8, *mut u32) -> i32;
type PmRegisterFrameQueryFn =
    unsafe extern "C" fn(*mut c_void, *mut *mut c_void, *mut PmQueryElement, u64, *mut u32) -> i32;
type PmFreeFrameQueryFn = unsafe extern "C" fn(*mut c_void) -> i32;
type PmConsumeFramesFn = unsafe extern "C" fn(*mut c_void, u32, *mut u8, *mut u32) -> i32;
type PmFlushFramesFn = unsafe extern "C" fn(*mut c_void, u32) -> i32;

struct Api {
    _module: usize,
    open_session: PmOpenSessionFn,
    close_session: PmCloseSessionFn,
    start_tracking: PmStartTrackingProcessFn,
    stop_tracking: PmStopTrackingProcessFn,
    register_dynamic: PmRegisterDynamicQueryFn,
    free_dynamic: PmFreeDynamicQueryFn,
    poll_dynamic: PmPollDynamicQueryFn,
    register_frame: PmRegisterFrameQueryFn,
    free_frame: PmFreeFrameQueryFn,
    consume_frames: PmConsumeFramesFn,
    flush_frames: PmFlushFramesFn,
}

// SAFETY: loaded DLL function pointers remain valid for process lifetime.
unsafe impl Send for Api {}
unsafe impl Sync for Api {}

struct SdkSession {
    api: Api,
    session: *mut c_void,
    pid: u32,
    dyn_query: *mut c_void,
    dyn_elements: [PmQueryElement; 8],
    dyn_blob_size: usize,
    poll_lock: Mutex<()>,
}

// SAFETY: PresentMon v2 C API handles are synchronized by `poll_lock` (and frame
// queries are registered/consumed strictly on their own worker thread).
unsafe impl Send for SdkSession {}
unsafe impl Sync for SdkSession {}

impl Drop for SdkSession {
    fn drop(&mut self) {
        // SAFETY: valid handles owned by `SdkSession`.
        unsafe {
            if !self.dyn_query.is_null() {
                let _ = (self.api.free_dynamic)(self.dyn_query);
            }
            if !self.session.is_null() {
                let _ = (self.api.stop_tracking)(self.session, self.pid);
                let _ = (self.api.close_session)(self.session);
            }
        }
    }
}

/// Live ETW frame telemetry polled off the Present thread (for the F8 HUD).
#[derive(Clone, Debug)]
pub struct LiveStats {
    pub gpu_busy_ms: f64,
    pub gpu_wait_ms: f64,
    pub cpu_busy_ms: f64,
    pub cpu_wait_ms: f64,
    pub display_latency_ms: f64,
    pub frame_ms: f64,
    pub present_mode_short: &'static str,
    pub dropped_pct: f64,
}

pub fn present_mode_name(mode: i32) -> &'static str {
    match mode {
        1 => "Hardware: Legacy Flip",
        2 => "Hardware: Legacy Copy to front buffer",
        3 => "Hardware: Independent Flip",
        4 => "Composed: Flip",
        5 => "Composed: Copy with GPU GDI",
        6 => "Composed: Copy with CPU GDI",
        8 => "Hardware Composed: Independent Flip",
        _ => "Unknown",
    }
}

pub fn present_mode_short(mode: i32) -> &'static str {
    match mode {
        1 => "HW: Flip",
        2 => "HW: Copy",
        3 => "HW: Indep Flip",
        4 => "Composed: Flip",
        5 => "Comp: GPU GDI",
        6 => "Comp: CPU GDI",
        8 => "HW Comp Indep",
        _ => "Unknown",
    }
}

fn runtime_name(runtime: i32) -> &'static str {
    match runtime {
        1 => "DXGI",
        2 => "D3D9",
        _ => "Other",
    }
}

fn format_opt_f64(val: f64, decimals: usize) -> String {
    if val.is_finite() {
        format!("{val:.decimals$}")
    } else {
        "NA".to_owned()
    }
}

unsafe fn read_f64(blob: &[u8], el: &PmQueryElement) -> f64 {
    let off = el.data_offset as usize;
    let sz = el.data_size as usize;
    if off.saturating_add(sz) > blob.len() || sz == 0 {
        return f64::NAN;
    }
    let ptr = unsafe { blob.as_ptr().add(off) };
    match sz {
        8 => f64::from_ne_bytes(unsafe { ptr.cast::<[u8; 8]>().read_unaligned() }),
        4 => f32::from_ne_bytes(unsafe { ptr.cast::<[u8; 4]>().read_unaligned() }) as f64,
        _ => f64::NAN,
    }
}

unsafe fn read_u64(blob: &[u8], el: &PmQueryElement) -> u64 {
    let off = el.data_offset as usize;
    let sz = el.data_size as usize;
    if off.saturating_add(sz) > blob.len() || sz == 0 {
        return 0;
    }
    let ptr = unsafe { blob.as_ptr().add(off) };
    match sz {
        8 => u64::from_ne_bytes(unsafe { ptr.cast::<[u8; 8]>().read_unaligned() }),
        4 => u32::from_ne_bytes(unsafe { ptr.cast::<[u8; 4]>().read_unaligned() }) as u64,
        2 => u16::from_ne_bytes(unsafe { ptr.cast::<[u8; 2]>().read_unaligned() }) as u64,
        1 => unsafe { *ptr as u64 },
        _ => 0,
    }
}

unsafe fn read_i32(blob: &[u8], el: &PmQueryElement) -> i32 {
    let off = el.data_offset as usize;
    let sz = el.data_size as usize;
    if off.saturating_add(sz) > blob.len() || sz == 0 {
        return 0;
    }
    let ptr = unsafe { blob.as_ptr().add(off) };
    match sz {
        4 => i32::from_ne_bytes(unsafe { ptr.cast::<[u8; 4]>().read_unaligned() }),
        8 => i64::from_ne_bytes(unsafe { ptr.cast::<[u8; 8]>().read_unaligned() }) as i32,
        1 => unsafe { *ptr as i32 },
        _ => 0,
    }
}

unsafe fn load_sym<T: Copy>(module: *mut c_void, name: &[u8]) -> Option<T> {
    use windows_sys::Win32::System::LibraryLoader::GetProcAddress;
    let sym = unsafe { GetProcAddress(module, name.as_ptr()) }?;
    Some(unsafe { std::mem::transmute_copy::<_, T>(&sym) })
}

fn load_api() -> Option<Api> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::System::LibraryLoader::LoadLibraryW;

    let mut candidates: Vec<PathBuf> = Vec::new();
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        candidates.push(dir.join("presentmon").join("PresentMonAPI2Loader.dll"));
        candidates.push(dir.join("PresentMonAPI2Loader.dll"));
    }
    candidates.push(PathBuf::from(
        r"C:\Program Files\Intel\PresentMon\SDK\PresentMonAPI2Loader.dll",
    ));
    candidates.push(PathBuf::from("PresentMonAPI2Loader.dll"));

    for cand in candidates {
        let mut wide: Vec<u16> = cand.as_os_str().encode_wide().collect();
        wide.push(0);
        // SAFETY: null-terminated UTF-16 path.
        let module = unsafe { LoadLibraryW(wide.as_ptr()) };
        if module.is_null() {
            continue;
        }
        // SAFETY: module is a live handle to `PresentMonAPI2Loader.dll`.
        let loaded = unsafe {
            let Some(open_session) = load_sym(module, b"pmOpenSession\0") else { continue };
            let Some(close_session) = load_sym(module, b"pmCloseSession\0") else { continue };
            let Some(start_tracking) = load_sym(module, b"pmStartTrackingProcess\0") else { continue };
            let Some(stop_tracking) = load_sym(module, b"pmStopTrackingProcess\0") else { continue };
            let Some(register_dynamic) = load_sym(module, b"pmRegisterDynamicQuery\0") else { continue };
            let Some(free_dynamic) = load_sym(module, b"pmFreeDynamicQuery\0") else { continue };
            let Some(poll_dynamic) = load_sym(module, b"pmPollDynamicQuery\0") else { continue };
            let Some(register_frame) = load_sym(module, b"pmRegisterFrameQuery\0") else { continue };
            let Some(free_frame) = load_sym(module, b"pmFreeFrameQuery\0") else { continue };
            let Some(consume_frames) = load_sym(module, b"pmConsumeFrames\0") else { continue };
            let Some(flush_frames) = load_sym(module, b"pmFlushFrames\0") else { continue };
            Api {
                _module: module as usize,
                open_session,
                close_session,
                start_tracking,
                stop_tracking,
                register_dynamic,
                free_dynamic,
                poll_dynamic,
                register_frame,
                free_frame,
                consume_frames,
                flush_frames,
            }
        };
        tracing::info!(dll = %cand.display(), "presentmon: loaded PresentMonAPI2Loader.dll");
        return Some(loaded);
    }
    tracing::debug!("presentmon: PresentMonAPI2Loader.dll not found");
    None
}

fn sdk() -> Option<&'static SdkSession> {
    static SDK: OnceLock<Option<SdkSession>> = OnceLock::new();
    SDK.get_or_init(|| {
        let api = load_api()?;
        let pid = std::process::id();
        let mut session: *mut c_void = std::ptr::null_mut();
        // SAFETY: valid out pointer.
        let status = unsafe { (api.open_session)(&mut session) };
        if status != PM_STATUS_SUCCESS || session.is_null() {
            tracing::warn!(status, "presentmon: PresentMonService unavailable (SDK disabled)");
            return None;
        }
        // SAFETY: valid session handle.
        let status = unsafe { (api.start_tracking)(session, pid) };
        if status != PM_STATUS_SUCCESS {
            tracing::warn!(status, "presentmon: pmStartTrackingProcess failed");
            unsafe {
                let _ = (api.close_session)(session);
            }
            return None;
        }
        let mut elements = [
            PmQueryElement::new(PM_METRIC_GPU_BUSY, PM_STAT_AVG),
            PmQueryElement::new(PM_METRIC_GPU_WAIT, PM_STAT_AVG),
            PmQueryElement::new(PM_METRIC_CPU_BUSY, PM_STAT_AVG),
            PmQueryElement::new(PM_METRIC_CPU_WAIT, PM_STAT_AVG),
            PmQueryElement::new(PM_METRIC_DISPLAY_LATENCY, PM_STAT_AVG),
            PmQueryElement::new(PM_METRIC_PRESENTED_FRAME_TIME, PM_STAT_AVG),
            PmQueryElement::new(PM_METRIC_PRESENT_MODE, PM_STAT_NEWEST_POINT),
            PmQueryElement::new(PM_METRIC_DROPPED_FRAMES, PM_STAT_AVG),
        ];
        let mut dyn_query: *mut c_void = std::ptr::null_mut();
        // SAFETY: valid session and elements slice.
        let status = unsafe {
            (api.register_dynamic)(
                session,
                &mut dyn_query,
                elements.as_mut_ptr(),
                elements.len() as u64,
                1000.0,
                0.0,
            )
        };
        if status != PM_STATUS_SUCCESS || dyn_query.is_null() {
            tracing::warn!(status, "presentmon: pmRegisterDynamicQuery failed");
            unsafe {
                let _ = (api.stop_tracking)(session, pid);
                let _ = (api.close_session)(session);
            }
            return None;
        }
        let dyn_blob_size = elements
            .iter()
            .map(|e| (e.data_offset + e.data_size) as usize)
            .max()
            .unwrap_or(128)
            .max(128);
        tracing::info!(pid, "presentmon: SDK session connected (PresentMonService, no admin needed)");
        Some(SdkSession {
            api,
            session,
            pid,
            dyn_query,
            dyn_elements: elements,
            dyn_blob_size,
            poll_lock: Mutex::new(()),
        })
    })
    .as_ref()
}

/// Returns true if `PresentMonAPI2Loader.dll` is loaded and connected to `PresentMonService`.
pub fn sdk_available() -> bool {
    sdk().is_some()
}

/// Polls live ETW frame metrics from `PresentMonService` (intended for the F8 worker thread).
pub fn live_stats() -> Option<LiveStats> {
    let s = sdk()?;
    let _guard = s.poll_lock.lock().unwrap_or_else(|e| e.into_inner());
    let mut blob = vec![0u8; s.dyn_blob_size * 4];
    let mut num_swapchains = 4u32;
    // SAFETY: `blob` holds at least `dyn_blob_size * 4` bytes for up to 4 swapchains.
    let status = unsafe { (s.api.poll_dynamic)(s.dyn_query, s.pid, blob.as_mut_ptr(), &mut num_swapchains) };
    if status != PM_STATUS_SUCCESS || num_swapchains == 0 {
        return None;
    }
    let blob = &blob[..s.dyn_blob_size];
    let e = &s.dyn_elements;
    // SAFETY: offsets and sizes are bounded inside `read_*`.
    unsafe {
        let frame_ms = read_f64(&blob, &e[5]);
        if !frame_ms.is_finite() || frame_ms <= 0.0 {
            return None;
        }
        let mode = read_i32(&blob, &e[6]);
        let dropped = read_f64(&blob, &e[7]);
        Some(LiveStats {
            gpu_busy_ms: read_f64(&blob, &e[0]).max(0.0),
            gpu_wait_ms: read_f64(&blob, &e[1]).max(0.0),
            cpu_busy_ms: read_f64(&blob, &e[2]).max(0.0),
            cpu_wait_ms: read_f64(&blob, &e[3]).max(0.0),
            display_latency_ms: read_f64(&blob, &e[4]).max(0.0),
            frame_ms,
            present_mode_short: present_mode_short(mode),
            dropped_pct: if dropped.is_finite() { (dropped * 100.0).clamp(0.0, 100.0) } else { 0.0 },
        })
    }
}

// ------------------------------------------------------------ PresentMon 2.x CSV writer

struct CsvTask {
    stop: std::sync::Arc<AtomicBool>,
    join: Option<JoinHandle<()>>,
    path: PathBuf,
}

static PM_CSV_RECORDER: Mutex<Option<CsvTask>> = Mutex::new(None);
static PM_CSV_ACTIVE: AtomicBool = AtomicBool::new(false);
static PM_CSV_FRAMES: AtomicU64 = AtomicU64::new(0);

fn frame_query_elements() -> [PmQueryElement; 26] {
    [
        PmQueryElement::new(PM_METRIC_SWAP_CHAIN_ADDRESS, PM_STAT_NONE),        // 0
        PmQueryElement::new(PM_METRIC_PRESENT_RUNTIME, PM_STAT_NONE),           // 1
        PmQueryElement::new(PM_METRIC_SYNC_INTERVAL, PM_STAT_NONE),             // 2
        PmQueryElement::new(PM_METRIC_PRESENT_FLAGS, PM_STAT_NONE),             // 3
        PmQueryElement::new(PM_METRIC_ALLOWS_TEARING, PM_STAT_NONE),            // 4
        PmQueryElement::new(PM_METRIC_PRESENT_MODE, PM_STAT_NONE),              // 5
        PmQueryElement::new(PM_METRIC_PRESENT_START_TIME, PM_STAT_NONE),        // 6 -> TimeInMs
        PmQueryElement::new(PM_METRIC_BETWEEN_SIMULATION_START, PM_STAT_NONE),  // 7
        PmQueryElement::new(PM_METRIC_BETWEEN_PRESENTS, PM_STAT_NONE),          // 8
        PmQueryElement::new(PM_METRIC_BETWEEN_DISPLAY_CHANGE, PM_STAT_NONE),    // 9
        PmQueryElement::new(PM_METRIC_IN_PRESENT_API, PM_STAT_NONE),            // 10
        PmQueryElement::new(PM_METRIC_RENDER_PRESENT_LATENCY, PM_STAT_NONE),    // 11
        PmQueryElement::new(PM_METRIC_UNTIL_DISPLAYED, PM_STAT_NONE),           // 12
        PmQueryElement::new(PM_METRIC_CPU_START_TIME, PM_STAT_NONE),            // 13
        PmQueryElement::new(PM_METRIC_BETWEEN_APP_START, PM_STAT_NONE),         // 14
        PmQueryElement::new(PM_METRIC_CPU_BUSY, PM_STAT_NONE),                  // 15
        PmQueryElement::new(PM_METRIC_CPU_WAIT, PM_STAT_NONE),                  // 16
        PmQueryElement::new(PM_METRIC_GPU_LATENCY, PM_STAT_NONE),               // 17
        PmQueryElement::new(PM_METRIC_GPU_TIME, PM_STAT_NONE),                  // 18
        PmQueryElement::new(PM_METRIC_GPU_BUSY, PM_STAT_NONE),                  // 19
        PmQueryElement::new(PM_METRIC_GPU_WAIT, PM_STAT_NONE),                  // 20
        PmQueryElement::new(PM_METRIC_ANIMATION_ERROR, PM_STAT_NONE),           // 21
        PmQueryElement::new(PM_METRIC_ANIMATION_TIME, PM_STAT_NONE),            // 22
        PmQueryElement::new(PM_METRIC_FLIP_DELAY, PM_STAT_NONE),                // 23
        PmQueryElement::new(PM_METRIC_ALL_INPUT_TO_PHOTON_LATENCY, PM_STAT_NONE), // 24
        PmQueryElement::new(PM_METRIC_CLICK_TO_PHOTON_LATENCY, PM_STAT_NONE),   // 25
    ]
}

fn start_pm_csv(path: PathBuf) -> Result<(), String> {
    let s = sdk().ok_or_else(|| "PresentMonService not available".to_owned())?;
    let mut guard = PM_CSV_RECORDER.lock().unwrap_or_else(|e| e.into_inner());
    if guard.is_some() {
        return Err("PresentMon CSV already recording".to_owned());
    }
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let file = File::create(&path).map_err(|e| format!("Failed creating {}: {e}", path.display()))?;
    let mut writer = BufWriter::with_capacity(64 * 1024, file);
    writeln!(writer, "{PM2_CSV_HEADER}")
        .map_err(|e| format!("Failed writing CSV header: {e}"))?;
    let _ = writer.flush();

    let mut elements = frame_query_elements();
    let mut frame_query: *mut c_void = std::ptr::null_mut();
    let mut blob_size = 0u32;
    // SAFETY: valid session and elements slice.
    let status = unsafe {
        (s.api.register_frame)(
            s.session,
            &mut frame_query,
            elements.as_mut_ptr(),
            elements.len() as u64,
            &mut blob_size,
        )
    };
    if status != PM_STATUS_SUCCESS || frame_query.is_null() || blob_size == 0 {
        return Err(format!("pmRegisterFrameQuery failed (status {status})"));
    }

    let app_name = std::env::current_exe()
        .ok()
        .and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
        .unwrap_or_else(|| "tequila.exe".to_owned());
    let stop = std::sync::Arc::new(AtomicBool::new(false));
    let stop_bg = stop.clone();
    let fq_addr = frame_query as usize;
    let blob_sz = blob_size as usize;
    let path_log = path.clone();

    PM_CSV_FRAMES.store(0, Ordering::Relaxed);
    PM_CSV_ACTIVE.store(true, Ordering::Release);

    let join = thread::Builder::new()
        .name("tequila-pm-csv".into())
        .spawn(move || {
            let fq = fq_addr as *mut c_void;
            const BATCH: usize = 256;
            let mut buf = vec![0u8; blob_sz * BATCH];
            loop {
                let stopping = stop_bg.load(Ordering::Acquire);
                if stopping {
                    // SAFETY: valid session handle.
                    unsafe {
                        let _ = (s.api.flush_frames)(s.session, s.pid);
                    }
                }
                let mut count = BATCH as u32;
                // SAFETY: `buf` holds `BATCH` blobs of size `blob_sz`.
                let st = unsafe { (s.api.consume_frames)(fq, s.pid, buf.as_mut_ptr(), &mut count) };
                if st == PM_STATUS_SUCCESS && count > 0 {
                    for idx in 0..count as usize {
                        let blob = &buf[idx * blob_sz..(idx + 1) * blob_sz];
                        // SAFETY: bounds checked inside `read_*`.
                        unsafe {
                            let swap = read_u64(blob, &elements[0]);
                            let rt = runtime_name(read_i32(blob, &elements[1]));
                            let sync = read_i32(blob, &elements[2]);
                            let flags = read_u64(blob, &elements[3]);
                            let tearing = read_i32(blob, &elements[4]);
                            let mode = present_mode_name(read_i32(blob, &elements[5]));
                            let _ = writeln!(
                                writer,
                                "{app_name},{},{swap:#X},{rt},{sync},{flags},{tearing},{mode},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{}",
                                s.pid,
                                format_opt_f64(read_f64(blob, &elements[6]), 4),
                                format_opt_f64(read_f64(blob, &elements[7]), 4),
                                format_opt_f64(read_f64(blob, &elements[8]), 6),
                                format_opt_f64(read_f64(blob, &elements[9]), 6),
                                format_opt_f64(read_f64(blob, &elements[10]), 4),
                                format_opt_f64(read_f64(blob, &elements[11]), 4),
                                format_opt_f64(read_f64(blob, &elements[12]), 4),
                                format_opt_f64(read_f64(blob, &elements[13]), 4),
                                format_opt_f64(read_f64(blob, &elements[14]), 4),
                                format_opt_f64(read_f64(blob, &elements[15]), 4),
                                format_opt_f64(read_f64(blob, &elements[16]), 4),
                                format_opt_f64(read_f64(blob, &elements[17]), 4),
                                format_opt_f64(read_f64(blob, &elements[18]), 4),
                                format_opt_f64(read_f64(blob, &elements[19]), 4),
                                format_opt_f64(read_f64(blob, &elements[20]), 4),
                                format_opt_f64(read_f64(blob, &elements[21]), 4),
                                format_opt_f64(read_f64(blob, &elements[22]), 4),
                                format_opt_f64(read_f64(blob, &elements[23]), 4),
                                format_opt_f64(read_f64(blob, &elements[24]), 4),
                                format_opt_f64(read_f64(blob, &elements[25]), 4),
                            );
                        }
                    }
                    PM_CSV_FRAMES.fetch_add(u64::from(count), Ordering::Relaxed);
                    let _ = writer.flush();
                    if count == BATCH as u32 {
                        continue;
                    }
                }
                if stopping {
                    break;
                }
                thread::sleep(Duration::from_millis(200));
            }
            let _ = writer.flush();
            // SAFETY: valid frame query handle owned by this thread.
            unsafe {
                let _ = (s.api.free_frame)(fq);
            }
            tracing::info!(
                frames = PM_CSV_FRAMES.load(Ordering::Relaxed),
                path = %path_log.display(),
                "presentmon: SDK CSV capture closed"
            );
        })
        .ok();

    *guard = Some(CsvTask { stop, join, path: path.clone() });
    tracing::info!(path = %path.display(), "presentmon: SDK CSV capture active");
    Ok(())
}

fn stop_pm_csv() -> Option<(PathBuf, u64)> {
    let task = PM_CSV_RECORDER.lock().unwrap_or_else(|e| e.into_inner()).take()?;
    task.stop.store(true, Ordering::Release);
    PM_CSV_ACTIVE.store(false, Ordering::Release);
    if let Some(j) = task.join {
        let _ = j.join();
    }
    Some((task.path, PM_CSV_FRAMES.load(Ordering::Relaxed)))
}

fn default_live_csv_path() -> PathBuf {
    let name = match crate::run_info::id() {
        Some(id) => format!("run{id:03}-pm.csv"),
        None => "presentmon-live.csv".to_owned(),
    };
    if let Some(opts) = crate::run_info::options_ini()
        && let Some(runner) = opts.parent()
    {
        return runner.join("logs").join(name);
    }
    PathBuf::from(name)
}

/// Toggles live PresentMon SDK CSV capture (called from the F9 Run Menu).
pub fn toggle_csv() -> Result<String, String> {
    if PM_CSV_ACTIVE.load(Ordering::Acquire) {
        if let Some((path, frames)) = stop_pm_csv() {
            return Ok(format!(
                "Stopped PM CSV ({frames} f) -> {}",
                path.file_name().unwrap_or_default().to_string_lossy()
            ));
        }
        return Ok("Stopped PM CSV".to_owned());
    }
    let path = default_live_csv_path();
    start_pm_csv(path.clone())?;
    Ok(format!(
        "Recording PM CSV -> {}",
        path.file_name().unwrap_or_default().to_string_lossy()
    ))
}

/// Returns `(is_recording, frames_written)` for the PresentMon SDK CSV recorder.
pub fn csv_status() -> (bool, u64) {
    (
        PM_CSV_ACTIVE.load(Ordering::Acquire),
        PM_CSV_FRAMES.load(Ordering::Relaxed),
    )
}

// ------------------------------------------------------------ Native per-frame CSV fallback

struct NativeCsvState {
    start: Instant,
    pending: Vec<(f64, f32, u32, u32)>,
    last_flush: Instant,
    writer: BufWriter<File>,
}

static NATIVE_CSV_ACTIVE: AtomicBool = AtomicBool::new(false);
static NATIVE_CSV: Mutex<Option<NativeCsvState>> = Mutex::new(None);

fn start_native_csv(path: &Path) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let file = File::create(path)?;
    let mut writer = BufWriter::with_capacity(32 * 1024, file);
    writeln!(writer, "TimeInMs,MsBetweenPresents,Draws,VramL1MB,RamMB,Marker")?;
    writer.flush()?;
    let now = Instant::now();
    *NATIVE_CSV.lock().unwrap_or_else(|e| e.into_inner()) = Some(NativeCsvState {
        start: now,
        pending: Vec::with_capacity(128),
        last_flush: now,
        writer,
    });
    NATIVE_CSV_ACTIVE.store(true, Ordering::Release);
    tracing::info!(path = %path.display(), "presentmon: native frame CSV capture active");
    Ok(())
}

fn flush_native_locked(s: &mut NativeCsvState) {
    if s.pending.is_empty() {
        return;
    }
    let vram_mb = crate::host::host()
        .and_then(|h| h.video_memory_groups())
        .map_or(0, |g| crate::cardmem::effective_vram_used(g[0][1], g[1][0]) >> 20);
    let ram_mb = crate::host::private_resident() >> 20;
    for (t_ms, dt_ms, draws, marker) in s.pending.drain(..) {
        let _ = writeln!(s.writer, "{t_ms:.3},{dt_ms:.4},{draws},{vram_mb},{ram_mb},{marker}");
    }
    let _ = s.writer.flush();
    s.last_flush = Instant::now();
}

/// Fast per-present hook: returns immediately on a relaxed atomic load when CSV capture is off.
pub(crate) fn record_frame(ms_between_presents: f32) {
    if !NATIVE_CSV_ACTIVE.load(Ordering::Relaxed) {
        return;
    }
    let mut guard = NATIVE_CSV.lock().unwrap_or_else(|e| e.into_inner());
    let Some(s) = guard.as_mut() else {
        return;
    };
    let t_ms = s.start.elapsed().as_secs_f64() * 1000.0;
    let draws = crate::frame::last_draws();
    let marker = crate::run_info::current_marker_count();
    s.pending.push((t_ms, ms_between_presents, draws, marker));
    if s.last_flush.elapsed() >= Duration::from_secs(1) || s.pending.len() >= 120 {
        flush_native_locked(s);
    }
}

/// Starts PresentMon SDK CSV (`TEQUILA_PM_CSV`) and/or native frame CSV (`TEQUILA_FRAME_CSV`).
pub fn init_from_env() {
    if let Ok(pm_path) = std::env::var("TEQUILA_PM_CSV") {
        let trimmed = pm_path.trim();
        if !trimmed.is_empty() {
            if let Err(e) = start_pm_csv(PathBuf::from(trimmed)) {
                tracing::debug!("presentmon: SDK CSV skipped ({e}); benchmark.exe will use CLI fallback if available");
            }
        }
    }
    if let Ok(frame_path) = std::env::var("TEQUILA_FRAME_CSV") {
        let trimmed = frame_path.trim();
        if !trimmed.is_empty() {
            if let Err(e) = start_native_csv(Path::new(trimmed)) {
                tracing::warn!(%e, "presentmon: failed starting native frame CSV");
            }
        }
    }
}

/// Flushes and closes both the PresentMon SDK CSV writer and native frame CSV writer.
pub fn shutdown() {
    let _ = stop_pm_csv();
    NATIVE_CSV_ACTIVE.store(false, Ordering::Release);
    if let Some(mut s) = NATIVE_CSV.lock().unwrap_or_else(|e| e.into_inner()).take() {
        flush_native_locked(&mut s);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn query_element_matches_c_abi_size() {
        assert_eq!(std::mem::size_of::<PmQueryElement>(), 32);
    }

    #[test]
    fn present_mode_and_float_formatting_match_presentmon_schema() {
        assert_eq!(present_mode_name(3), "Hardware: Independent Flip");
        assert_eq!(present_mode_short(3), "HW: Indep Flip");
        assert_eq!(present_mode_name(8), "Hardware Composed: Independent Flip");
        assert_eq!(present_mode_short(4), "Composed: Flip");
        assert_eq!(format_opt_f64(f64::NAN, 4), "NA");
        assert_eq!(format_opt_f64(16.6667, 2), "16.67");
    }

    #[test]
    fn native_frame_csv_writes_header_and_rows() {
        let dir = std::env::temp_dir().join(format!("tequila-pm-test-{}", std::process::id()));
        let path = dir.join("frames.csv");
        start_native_csv(&path).expect("start native csv");
        record_frame(16.6);
        record_frame(33.3);
        shutdown();
        let text = std::fs::read_to_string(&path).expect("read csv");
        let _ = std::fs::remove_dir_all(&dir);
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines[0], "TimeInMs,MsBetweenPresents,Draws,VramL1MB,RamMB,Marker");
        assert!(lines.len() >= 3);
        assert!(lines[1].contains(",16.6000,"));
        assert!(lines[2].contains(",33.3000,"));
    }
}
