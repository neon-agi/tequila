//! Intel XeSS upscaling in place of the title's FidelityFX upscaler: the third
//! answer of [`crate::dlss`], whose entry points route contexts made for XeSS
//! here. Loaded dynamically from `libxess.dll` in `XBOX_XESS_PATH` (or
//! `<exe_dir>\xess` when unset); nothing of Intel's is linked.
//!
//! ABI structures and constants match Intel XeSS SDK 3.0.2 (`xess.h`,
//! `xess_d3d12.h`, 8-byte packing). Resources handed to `xessD3D12Execute` must
//! be in `NON_PIXEL_SHADER_RESOURCE` (inputs) or `UNORDERED_ACCESS` (output);
//! any resource whose FidelityFX description lacks the needed state is moved
//! with [`crate::barriers::title_transition`] around the execute call, matching
//! [`crate::fsr`].

use std::ffi::{CStr, c_char, c_void};
use std::ptr::null_mut;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex, OnceLock};

use windows::core::Interface;

use crate::ffx;
use crate::object::This;

type Handle = *mut c_void;
type LogFn = unsafe extern "C" fn(*const c_char, i32);

// xess_quality_settings_t (xess.h)
const QUALITY_ULTRA_PERFORMANCE: i32 = 100;
const QUALITY_PERFORMANCE: i32 = 101;
const QUALITY_BALANCED: i32 = 102;
const QUALITY_QUALITY: i32 = 103;
const QUALITY_ULTRA_QUALITY: i32 = 104;
const QUALITY_ULTRA_QUALITY_PLUS: i32 = 105;
const QUALITY_AA: i32 = 106;

const QUALITY_CANDIDATES: [i32; 7] = [
    QUALITY_AA,
    QUALITY_ULTRA_QUALITY_PLUS,
    QUALITY_ULTRA_QUALITY,
    QUALITY_QUALITY,
    QUALITY_BALANCED,
    QUALITY_PERFORMANCE,
    QUALITY_ULTRA_PERFORMANCE,
];

// xess_init_flags_t (xess.h)
const INIT_HIGH_RES_MV: u32 = 1 << 0;
const INIT_INVERTED_DEPTH: u32 = 1 << 1;
const INIT_EXPOSURE_SCALE_TEXTURE: u32 = 1 << 2;
const INIT_LDR_INPUT_COLOR: u32 = 1 << 6;
const INIT_JITTERED_MV: u32 = 1 << 7;
const INIT_ENABLE_AUTOEXPOSURE: u32 = 1 << 8;

// xess_logging_level_t (xess.h)
const LOG_WARNING: i32 = 2;

// FFX_UPSCALE_ENABLE_* create flags
const FFX_HDR: u32 = 1 << 0;
const FFX_DISPLAY_RESOLUTION_MV: u32 = 1 << 1;
const FFX_MV_JITTERED: u32 = 1 << 2;
const FFX_DEPTH_INVERTED: u32 = 1 << 3;
const FFX_AUTO_EXPOSURE: u32 = 1 << 5;

const OUTPUT: usize = 6;
const REQUIRED: [usize; 3] = [0, 1, 2];

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct XessVersion {
    major: u16,
    minor: u16,
    patch: u16,
    reserved: u16,
}

#[repr(C)]
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
struct Xess2d {
    x: u32,
    y: u32,
}

#[repr(C)]
struct XessInitParams {
    output_resolution: Xess2d,
    quality_setting: i32,
    init_flags: u32,
    creation_node_mask: u32,
    visible_node_mask: u32,
    temp_buffer_heap: *mut c_void,
    buffer_heap_offset: u64,
    temp_texture_heap: *mut c_void,
    texture_heap_offset: u64,
    pipeline_library: *mut c_void,
}

#[repr(C)]
struct XessExecuteParams {
    color: *mut c_void,
    velocity: *mut c_void,
    depth: *mut c_void,
    exposure_scale_tex: *mut c_void,
    responsive_mask: *mut c_void,
    output: *mut c_void,
    jitter_x: f32,
    jitter_y: f32,
    exposure_scale: f32,
    reset_history: u32,
    input_width: u32,
    input_height: u32,
    input_color_base: Xess2d,
    input_velocity_base: Xess2d,
    input_depth_base: Xess2d,
    input_responsive_mask_base: Xess2d,
    reserved0: Xess2d,
    output_color_base: Xess2d,
    descriptor_heap: *mut c_void,
    descriptor_heap_offset: u32,
}

/// Mirror of `ffxDispatchDescUpscale` (bytes as the title passes them).
#[repr(C)]
#[derive(Clone, Copy)]
struct DispatchUpscale {
    header: ffx::Header,
    command_list: *mut c_void,
    resources: [ffx::Resource; 7],
    jitter: [f32; 2],
    vectors_scale: [f32; 2],
    render: [u32; 2],
    upscale: [u32; 2],
    sharpen: u8,
    sharpness: f32,
    frame_ms: f32,
    pre_exposure: f32,
    reset: u8,
    planes: [f32; 2],
    fov: f32,
    meters: f32,
    flags: u32,
}

const _: () = {
    assert!(std::mem::size_of::<XessVersion>() == 8);
    assert!(std::mem::size_of::<Xess2d>() == 8);
    assert!(std::mem::size_of::<XessInitParams>() == 64);
    assert!(std::mem::offset_of!(XessInitParams, output_resolution) == 0);
    assert!(std::mem::offset_of!(XessInitParams, quality_setting) == 8);
    assert!(std::mem::offset_of!(XessInitParams, init_flags) == 12);
    assert!(std::mem::offset_of!(XessInitParams, temp_buffer_heap) == 24);
    assert!(std::mem::offset_of!(XessInitParams, pipeline_library) == 56);
    assert!(std::mem::size_of::<XessExecuteParams>() == 136);
    assert!(std::mem::offset_of!(XessExecuteParams, output) == 40);
    assert!(std::mem::offset_of!(XessExecuteParams, jitter_x) == 48);
    assert!(std::mem::offset_of!(XessExecuteParams, exposure_scale) == 56);
    assert!(std::mem::offset_of!(XessExecuteParams, input_width) == 64);
    assert!(std::mem::offset_of!(XessExecuteParams, descriptor_heap) == 120);
    assert!(std::mem::offset_of!(XessExecuteParams, descriptor_heap_offset) == 128);
    assert!(std::mem::size_of::<DispatchUpscale>() == 0x1B0);
};

struct Api {
    create: unsafe extern "C" fn(*mut c_void, *mut Handle) -> i32,
    init: unsafe extern "C" fn(Handle, *const XessInitParams) -> i32,
    execute: unsafe extern "C" fn(Handle, *mut c_void, *const XessExecuteParams) -> i32,
    destroy: unsafe extern "C" fn(Handle) -> i32,
    optimal_input: unsafe extern "C" fn(Handle, *const Xess2d, i32, *mut Xess2d, *mut Xess2d, *mut Xess2d) -> i32,
    set_velocity_scale: unsafe extern "C" fn(Handle, f32, f32) -> i32,
    set_jitter_scale: unsafe extern "C" fn(Handle, f32, f32) -> i32,
    set_logging: unsafe extern "C" fn(Handle, i32, LogFn) -> i32,
}

// SAFETY: function pointers into `libxess.dll`, kept loaded for the process life.
unsafe impl Send for Api {}
// SAFETY: as above.
unsafe impl Sync for Api {}

static API: OnceLock<Api> = OnceLock::new();
static VERSION: OnceLock<String> = OnceLock::new();
static PREPARED: OnceLock<Result<String, String>> = OnceLock::new();

static CREATED: AtomicU64 = AtomicU64::new(0);
static DESTROYED: AtomicU64 = AtomicU64::new(0);
static REFUSED: AtomicU64 = AtomicU64::new(0);
static EVALUATED: AtomicU64 = AtomicU64::new(0);
static FAILED: AtomicU64 = AtomicU64::new(0);
static SKIPPED: AtomicU64 = AtomicU64::new(0);

#[inline]
fn succeeded(code: i32) -> bool {
    code >= 0
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

pub(crate) fn default_xess_folder() -> Option<String> {
    let exe = std::env::current_exe().ok()?;
    let at = exe.parent()?;
    [Some(at), at.parent().and_then(std::path::Path::parent)]
        .into_iter()
        .flatten()
        .map(|d| d.join("xess"))
        .find(|d| d.join("libxess.dll").is_file() || d.join("libxess_fg.dll").is_file())
        .map(|d| d.to_string_lossy().into_owned())
}

fn load() -> Result<String, String> {
    use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LOAD_WITH_ALTERED_SEARCH_PATH, LoadLibraryExW};
    let host = crate::host::host().ok_or("no host D3D12 device")?;
    let folder = std::env::var("XBOX_XESS_PATH")
        .ok()
        .map(|p| p.trim().to_owned())
        .filter(|p| !p.is_empty())
        .or_else(default_xess_folder)
        .ok_or("XBOX_XESS_PATH unset and no xess\\libxess.dll found beside the executable")?;
    let path = format!(r"{}\libxess.dll", folder.trim_end_matches(['\\', '/']));
    let w = wide(&path);
    // SAFETY: a terminated path; altered search locates companion binaries beside libxess.dll.
    let module = unsafe { LoadLibraryExW(w.as_ptr(), null_mut(), LOAD_WITH_ALTERED_SEARCH_PATH) };
    if module.is_null() {
        return Err(format!("no Intel XeSS runtime at {path}"));
    }
    let find = |name: &CStr| -> Result<usize, String> {
        // SAFETY: loaded module and nul-terminated export name.
        unsafe { GetProcAddress(module, name.as_ptr().cast()) }
            .map(|f| f as usize)
            .ok_or_else(|| format!("libxess.dll has no {}", name.to_string_lossy()))
    };
    macro_rules! f {
        ($n:literal) => {
            // SAFETY: official XeSS SDK export matching the declared signature.
            unsafe { std::mem::transmute::<usize, _>(find($n)?) }
        };
    }
    let get_version: unsafe extern "C" fn(*mut XessVersion) -> i32 = f!(c"xessGetVersion");
    let api = Api {
        create: f!(c"xessD3D12CreateContext"),
        init: f!(c"xessD3D12Init"),
        execute: f!(c"xessD3D12Execute"),
        destroy: f!(c"xessDestroyContext"),
        optimal_input: f!(c"xessGetOptimalInputResolution"),
        set_velocity_scale: f!(c"xessSetVelocityScale"),
        set_jitter_scale: f!(c"xessSetJitterScale"),
        set_logging: f!(c"xessSetLoggingCallback"),
    };
    let mut ver = XessVersion::default();
    let ver_str = if succeeded(unsafe { get_version(&mut ver) }) {
        format!("{}.{}.{}", ver.major, ver.minor, ver.patch)
    } else {
        "unknown".to_owned()
    };
    // Probe device compatibility once at startup so unsupported GPUs fail cleanly here.
    let mut probe: Handle = null_mut();
    // SAFETY: live host device and valid out pointer.
    let code = unsafe { (api.create)(host.device.as_raw(), &mut probe) };
    if !succeeded(code) || probe.is_null() {
        return Err(format!("Intel XeSS {ver_str} refused this device/driver (code {code})"));
    }
    // SAFETY: probe handle just created above.
    unsafe { (api.destroy)(probe) };
    let _ = VERSION.set(ver_str.clone());
    let _ = API.set(api);
    Ok(format!("Intel XeSS {ver_str} ({path})"))
}

/// Loads `libxess.dll` and probes the host D3D12 device once.
pub fn prepare() -> Result<String, String> {
    PREPARED.get_or_init(load).clone()
}

/// Whether Intel XeSS upscaling can answer in this run.
pub fn ready() -> bool {
    PREPARED.get().is_some_and(Result::is_ok)
}

/// The loaded XeSS SDK version (e.g. `"3.0.2"`), if ready.
pub fn version() -> Option<String> {
    VERSION.get().cloned()
}

unsafe extern "C" fn log_callback(message: *const c_char, level: i32) {
    static SAID: AtomicU64 = AtomicU64::new(0);
    if message.is_null() || SAID.fetch_add(1, Relaxed) >= 50 {
        return;
    }
    // SAFETY: nul-terminated UTF-8 string valid for the duration of the callback.
    let text = unsafe { CStr::from_ptr(message) }.to_string_lossy();
    if level >= 3 {
        tracing::error!(level, "XeSS: {}", text.trim_end());
    } else {
        tracing::warn!(level, "XeSS: {}", text.trim_end());
    }
}

fn quality_name(q: i32) -> &'static str {
    match q {
        QUALITY_AA => "AA",
        QUALITY_ULTRA_QUALITY_PLUS => "UltraQualityPlus",
        QUALITY_ULTRA_QUALITY => "UltraQuality",
        QUALITY_QUALITY => "Quality",
        QUALITY_BALANCED => "Balanced",
        QUALITY_PERFORMANCE => "Performance",
        QUALITY_ULTRA_PERFORMANCE => "UltraPerformance",
        _ => "Unknown",
    }
}

fn pick_quality(api: &Api, handle: Handle, render: [u32; 2], upscale: [u32; 2]) -> Option<(i32, [u32; 2], [u32; 2])> {
    let out = Xess2d { x: upscale[0], y: upscale[1] };
    let dist = |opt: Xess2d| opt.x.abs_diff(render[0]) + opt.y.abs_diff(render[1]);
    let mut best_fit: Option<(u32, i32, [u32; 2], [u32; 2])> = None;
    let mut best_any: Option<(u32, i32, [u32; 2], [u32; 2])> = None;
    for q in QUALITY_CANDIDATES {
        let mut opt = Xess2d::default();
        let mut min = Xess2d::default();
        let mut max = Xess2d::default();
        // SAFETY: live context handle and valid out pointers.
        let code = unsafe { (api.optimal_input)(handle, &out, q, &mut opt, &mut min, &mut max) };
        if !succeeded(code) || max.x == 0 || max.y == 0 {
            continue;
        }
        let d = dist(opt);
        let entry = (d, q, [min.x, min.y], [max.x, max.y]);
        if render[0] >= min.x && render[0] <= max.x && render[1] >= min.y && render[1] <= max.y {
            if best_fit.is_none_or(|b| d < b.0) {
                best_fit = Some(entry);
            }
        }
        if best_any.is_none_or(|b| d < b.0) {
            best_any = Some(entry);
        }
    }
    best_fit.or(best_any).map(|(_, q, min, max)| (q, min, max))
}

struct Runtime {
    handle: usize,
    output: [u32; 2],
    requested_render: [u32; 2],
    min_render: [u32; 2],
    max_render: [u32; 2],
    use_exposure_tex: bool,
    /// Synchronizes `xessSetVelocityScale` + `xessD3D12Execute` and caches last scale.
    lock: Mutex<Option<[f32; 2]>>,
}

#[allow(clippy::too_many_arguments)]
fn runtime_fits(
    output: [u32; 2],
    min_render: [u32; 2],
    max_render: [u32; 2],
    requested_render: [u32; 2],
    use_exposure_tex: bool,
    ask_render: [u32; 2],
    ask_output: [u32; 2],
    ask_exposure_tex: bool,
) -> bool {
    output == ask_output
        && use_exposure_tex == ask_exposure_tex
        && (requested_render == ask_render
            || (ask_render[0] >= min_render[0]
                && ask_render[0] <= max_render[0]
                && ask_render[1] >= min_render[1]
                && ask_render[1] <= max_render[1]))
}

// SAFETY: XeSS context handle is used strictly under `lock` and destroyed in `Drop`.
unsafe impl Send for Runtime {}
// SAFETY: as above.
unsafe impl Sync for Runtime {}

impl Drop for Runtime {
    fn drop(&mut self) {
        let Some(api) = API.get() else { return };
        // SAFETY: context is alive and every command list referencing it has completed.
        let code = unsafe { (api.destroy)(self.handle as Handle) };
        if !succeeded(code) {
            tracing::warn!(code, "XeSS: failed to destroy context");
        }
        DESTROYED.fetch_add(1, Relaxed);
    }
}

pub(crate) struct Context {
    flags: u32,
    runtime: Mutex<Option<Arc<Runtime>>>,
    refused: Mutex<Option<([u32; 2], [u32; 2], bool)>>,
}

pub(crate) fn create(flags: u32, max_render: [u32; 2], max_upscale: [u32; 2]) -> Context {
    // Eagerly initialize during idle context creation (matching `fsr::create`)
    // when auto-exposure is requested so `xessD3D12Init` never compiles PSOs
    // or runs its weight-upload copy queue mid-frame during active GPU work.
    let auto_exp = flags & FFX_AUTO_EXPOSURE != 0;
    let runtime = if auto_exp && max_render[0] > 0 && max_upscale[0] > 0 {
        API.get()
            .and_then(|api| make_runtime(api, flags, max_render, max_upscale, false))
            .map(Arc::new)
    } else {
        None
    };
    Context {
        flags,
        runtime: Mutex::new(runtime),
        refused: Mutex::new(None),
    }
}

fn once_failed(what: &str, code: i32) {
    FAILED.fetch_add(1, Relaxed);
    static SAID: AtomicBool = AtomicBool::new(false);
    if !SAID.swap(true, Relaxed) {
        tracing::error!(what, code, "XeSS: call failed; output keeps what it had (said once; counted)");
    }
}

fn negate_jitter() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        std::env::var("XBOX_XESS_NEGATE_JITTER")
            .is_ok_and(|v| matches!(v.trim(), "1" | "on" | "true"))
    })
}

fn negate_mv() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        std::env::var("XBOX_XESS_NEGATE_MV")
            .is_ok_and(|v| matches!(v.trim(), "1" | "on" | "true"))
    })
}

fn make_runtime(api: &Api, ctx_flags: u32, render: [u32; 2], upscale: [u32; 2], use_exposure_tex: bool) -> Option<Runtime> {
    let _zone = xbox_tracy::zone!("upscaler: XeSS init");
    let host = crate::host::host()?;
    let mut handle: Handle = null_mut();
    // SAFETY: live D3D12 device and valid out pointer.
    let code = unsafe { (api.create)(host.device.as_raw(), &mut handle) };
    if !succeeded(code) || handle.is_null() {
        REFUSED.fetch_add(1, Relaxed);
        once_failed("creating context", code);
        return None;
    }
    // SAFETY: freshly created context handle.
    unsafe { (api.set_logging)(handle, LOG_WARNING, log_callback) };
    let (quality, min_render, max_render) = pick_quality(api, handle, render, upscale).unwrap_or((
        QUALITY_QUALITY,
        [1, 1],
        render,
    ));
    let mut init_flags = 0u32;
    if ctx_flags & FFX_HDR == 0 {
        init_flags |= INIT_LDR_INPUT_COLOR;
    }
    if ctx_flags & FFX_DEPTH_INVERTED != 0 {
        init_flags |= INIT_INVERTED_DEPTH;
    }
    if ctx_flags & FFX_DISPLAY_RESOLUTION_MV != 0 {
        init_flags |= INIT_HIGH_RES_MV;
    }
    if ctx_flags & FFX_MV_JITTERED != 0 {
        init_flags |= INIT_JITTERED_MV;
    }
    if use_exposure_tex {
        init_flags |= INIT_EXPOSURE_SCALE_TEXTURE;
    } else {
        init_flags |= INIT_ENABLE_AUTOEXPOSURE;
    }
    let init = XessInitParams {
        output_resolution: Xess2d { x: upscale[0], y: upscale[1] },
        quality_setting: quality,
        init_flags,
        creation_node_mask: 0,
        visible_node_mask: 0,
        temp_buffer_heap: null_mut(),
        buffer_heap_offset: 0,
        temp_texture_heap: null_mut(),
        texture_heap_offset: 0,
        pipeline_library: null_mut(),
    };
    tracing::info!(
        version = version().as_deref().unwrap_or("?"),
        quality = quality_name(quality),
        render = format_args!("{}x{}", render[0], render[1]),
        range = format_args!("{}x{}..{}x{}", min_render[0], min_render[1], max_render[0], max_render[1]),
        output = format_args!("{}x{}", upscale[0], upscale[1]),
        init_flags = format_args!("{init_flags:#x}"),
        "XeSS: initializing upscaler context"
    );
    host.log_video_memory("right before the XeSS context is initialized");
    // SAFETY: valid context handle and initialized params struct.
    let code = unsafe { (api.init)(handle, &init) };
    host.log_video_memory("right after the XeSS context is initialized");
    if !succeeded(code) {
        // SAFETY: failed init still leaves a created context to free.
        unsafe { (api.destroy)(handle) };
        REFUSED.fetch_add(1, Relaxed);
        once_failed("initializing context", code);
        return None;
    }
    let jscale = if negate_jitter() { -1.0 } else { 1.0 };
    // SAFETY: initialized context handle.
    unsafe { (api.set_jitter_scale)(handle, jscale, jscale) };
    CREATED.fetch_add(1, Relaxed);
    tracing::info!(
        version = version().as_deref().unwrap_or("?"),
        quality = quality_name(quality),
        render = format_args!("{}x{}", render[0], render[1]),
        range = format_args!("{}x{}..{}x{}", min_render[0], min_render[1], max_render[0], max_render[1]),
        output = format_args!("{}x{}", upscale[0], upscale[1]),
        init_flags = format_args!("{init_flags:#x}"),
        "XeSS: upscaler context initialized"
    );
    Some(Runtime {
        handle: handle as usize,
        output: upscale,
        requested_render: render,
        min_render,
        max_render,
        use_exposure_tex,
        lock: Mutex::new(None),
    })
}

/// `FfxApiResourceState` bits as legacy D3D12 states for `barriers::title_transition`.
fn legacy_state(state: u32) -> u32 {
    const MAP: [(u32, u32); 9] = [
        (ffx::STATE_UNORDERED_ACCESS, 0x8),
        (ffx::STATE_COMPUTE_READ, 0x40),
        (1 << 3, 0x80),
        (1 << 4, 0x800),
        (1 << 5, 0x400),
        (1 << 6, 0x200),
        (1 << 8, 0x4),
        (1 << 9, 0x10),
        (1 << 0, 0),
    ];
    MAP.iter().filter(|(bit, _)| state & bit != 0).fold(0, |s, (_, legacy)| s | legacy)
}

const XESS_ZONE: &str = "layer: XeSS upscale to the output size";

/// Records an XeSS upscale pass into the title's command list.
pub(crate) fn dispatch(ctx: &Context, desc: *const u8, title_list: This) -> u32 {
    let _zone = xbox_tracy::zone!("upscaler: XeSS dispatch");
    let Some(api) = API.get() else { return ffx::ERROR };
    // SAFETY: the title passes an `ffxDispatchDescUpscale`.
    let title = unsafe { desc.cast::<DispatchUpscale>().read_unaligned() };
    let mut code = ffx::ERROR;
    let mut ran = false;
    let ctx_flags = ctx.flags;

    crate::list::with_state(title_list, |list, state| {
        ran = true;
        let named = title.resources.map(|r| r.resource as This);
        let auto_exp = ctx_flags & FFX_AUTO_EXPOSURE != 0;
        let needs = |i: usize| if i == OUTPUT { ffx::STATE_UNORDERED_ACCESS } else { ffx::STATE_COMPUTE_READ };
        let slots: &[usize] = if auto_exp { &[0, 1, 2, OUTPUT] } else { &[0, 1, 2, 3, OUTPUT] };
        let moved: Vec<(usize, u32, u32)> = slots
            .iter()
            .copied()
            .filter(|&i| !named[i].is_null() && crate::resource::host_side(named[i]).is_some())
            .filter(|&i| title.resources[i].state & needs(i) == 0)
            .map(|i| (i, legacy_state(title.resources[i].state), legacy_state(needs(i))))
            .collect();
        for &(i, from, to) in &moved {
            crate::barriers::title_transition(list, named[i] as usize, u32::MAX, from, to);
        }
        let color = crate::dlss::input_resource(list, named[0]);
        let depth = crate::dlss::input_resource(list, named[1]);
        let vectors = crate::dlss::input_resource(list, named[2]);
        let exposure = if auto_exp { None } else { crate::dlss::input_resource(list, named[3]) };
        let out = crate::dlss::output_resource(list, named[OUTPUT]);
        let out_raw = out.map(Interface::as_raw);
        let missing: Vec<usize> = REQUIRED
            .into_iter()
            .filter(|&i| match i {
                0 => color.is_none(),
                1 => depth.is_none(),
                _ => vectors.is_none(),
            })
            .chain(out.is_none().then_some(OUTPUT))
            .collect();
        let mut result: Option<(i32, Arc<Runtime>, Option<crate::sharpen::Aimed>)> = None;
        let hdr = ctx_flags & FFX_HDR != 0;
        let mut out_kept = None;
        if missing.is_empty() {
            let (color, depth, vectors, out) = (color.unwrap(), depth.unwrap(), vectors.unwrap(), out.unwrap());
            out_kept = Some(out.clone());
            let use_exposure_tex = !auto_exp && exposure.is_some();
            let (runtime, old) = {
                let mut slot = ctx.runtime.lock().unwrap_or_else(|e| e.into_inner());
                let fits = slot.as_ref().is_some_and(|r| {
                    runtime_fits(
                        r.output,
                        r.min_render,
                        r.max_render,
                        r.requested_render,
                        r.use_exposure_tex,
                        title.render,
                        title.upscale,
                        use_exposure_tex,
                    )
                });
                let asked = (title.render, title.upscale, use_exposure_tex);
                let mut refused = ctx.refused.lock().unwrap_or_else(|e| e.into_inner());
                if fits {
                    (slot.clone(), None)
                } else if *refused == Some(asked) {
                    (None, slot.take())
                } else {
                    let made = make_runtime(api, ctx_flags, title.render, title.upscale, use_exposure_tex).map(Arc::new);
                    *refused = made.is_none().then_some(asked);
                    let old = std::mem::replace(&mut *slot, made.clone());
                    (made, old)
                }
            };
            drop(old);
            if let Some(runtime) = runtime {
                let input_w = title.render[0].clamp(runtime.min_render[0], runtime.max_render[0]);
                let input_h = title.render[1].clamp(runtime.min_render[1], runtime.max_render[1]);
                let mv_sign = if negate_mv() { -1.0 } else { 1.0 };
                let vx = if title.vectors_scale[0] == 0.0 { 1.0 } else { title.vectors_scale[0] } * mv_sign;
                let vy = if title.vectors_scale[1] == 0.0 { 1.0 } else { title.vectors_scale[1] } * mv_sign;
                let pre_exposure = if title.pre_exposure.is_finite() && title.pre_exposure > 0.0 {
                    title.pre_exposure
                } else {
                    1.0
                };
                let aimed = crate::sharpen::aim(list, &out, title.upscale, hdr);
                let eval_out = aimed.as_ref().map_or_else(|| out.as_raw(), crate::sharpen::Aimed::raw);
                let exec = XessExecuteParams {
                    color: color.as_raw(),
                    velocity: vectors.as_raw(),
                    depth: depth.as_raw(),
                    exposure_scale_tex: exposure.map_or(null_mut(), Interface::as_raw),
                    responsive_mask: null_mut(),
                    output: eval_out,
                    jitter_x: title.jitter[0],
                    jitter_y: title.jitter[1],
                    exposure_scale: pre_exposure,
                    reset_history: u32::from(title.reset != 0),
                    input_width: input_w,
                    input_height: input_h,
                    input_color_base: Xess2d::default(),
                    input_velocity_base: Xess2d::default(),
                    input_depth_base: Xess2d::default(),
                    input_responsive_mask_base: Xess2d::default(),
                    reserved0: Xess2d::default(),
                    output_color_base: Xess2d::default(),
                    descriptor_heap: null_mut(),
                    descriptor_heap_offset: 0,
                };
                let exec_code = {
                    let mut last_vel = runtime.lock.lock().unwrap_or_else(|e| e.into_inner());
                    if *last_vel != Some([vx, vy]) {
                        // SAFETY: live XeSS handle under `runtime.lock`.
                        let s = unsafe { (api.set_velocity_scale)(runtime.handle as Handle, vx, vy) };
                        if succeeded(s) {
                            *last_vel = Some([vx, vy]);
                        }
                    }
                    crate::cardzones::own(list, XESS_ZONE);
                    // SAFETY: initialized handle, open host list, valid resource states.
                    unsafe { (api.execute)(runtime.handle as Handle, list.list.as_raw(), &exec) }
                };
                result = Some((exec_code, runtime, aimed));
            }
        } else {
            SKIPPED.fetch_add(1, Relaxed);
            static SAID: AtomicBool = AtomicBool::new(false);
            if !SAID.swap(true, Relaxed) {
                tracing::warn!(
                    missing = ?missing,
                    "XeSS: dispatch recorded nothing; missing host copy for resource slot(s) (said once; counted)"
                );
            }
        }
        for &(i, from, to) in &moved {
            crate::barriers::title_transition(list, named[i] as usize, u32::MAX, to, from);
        }
        let Some((exec_code, runtime, aimed)) = result else { return };
        state.after_foreign(list);
        list.hold(Box::new(runtime));
        if !succeeded(exec_code) {
            if let Some(aimed) = aimed {
                aimed.let_go(list);
            }
            once_failed("executing", exec_code);
            return;
        }
        EVALUATED.fetch_add(1, Relaxed);
        code = ffx::OK;
        match (aimed, out_kept.as_ref()) {
            (Some(aimed), Some(out)) => crate::sharpen::record_aimed(list, state, aimed, out, hdr),
            _ => {
                if let Some(out_raw) = out_raw {
                    crate::sharpen::record(list, state, out_raw, hdr);
                }
            }
        }
        crate::dlssfg::dispatched(
            list,
            title_list,
            &crate::dlssfg::Dispatched {
                depth: named[1],
                vectors: named[2],
                render: title.render,
                upscale: title.upscale,
                vectors_scale: title.vectors_scale,
                jitter: title.jitter,
                reset: title.reset != 0,
                planes: title.planes,
                fov: title.fov,
                depth_inverted: ctx_flags & FFX_DEPTH_INVERTED != 0,
                vectors_jittered: ctx_flags & FFX_MV_JITTERED != 0,
                vectors_at_output: ctx_flags & FFX_DISPLAY_RESOLUTION_MV != 0,
            },
        );
    });
    if !ran {
        SKIPPED.fetch_add(1, Relaxed);
    }
    code
}

/// The XeSS part of the upscaler's report line (diagnostics builds).
#[cfg(feature = "diagnostics")]
pub(crate) fn report(frames: f64) -> String {
    let per = |v: &AtomicU64| v.swap(0, Relaxed) as f64 / frames;
    format!(
        "XeSS {:.2} dispatched, {:.2} failed, {:.2} skipped; since start {} contexts made, {} destroyed, {} refused",
        per(&EVALUATED),
        per(&FAILED),
        per(&SKIPPED),
        CREATED.load(Relaxed),
        DESTROYED.load(Relaxed),
        REFUSED.load(Relaxed),
    )
}

#[cfg(test)]
mod tests {
    use super::runtime_fits;

    #[test]
    fn runtime_fits_accepts_requested_render_just_below_sdk_min() {
        assert!(runtime_fits(
            [2560, 1440],
            [854, 480],
            [2560, 1440],
            [848, 480],
            false,
            [848, 480],
            [2560, 1440],
            false,
        ));
        assert!(runtime_fits(
            [2560, 1440],
            [854, 480],
            [2560, 1440],
            [848, 480],
            false,
            [1280, 720],
            [2560, 1440],
            false,
        ));
        assert!(!runtime_fits(
            [2560, 1440],
            [854, 480],
            [2560, 1440],
            [848, 480],
            false,
            [848, 480],
            [3840, 2160],
            false,
        ));
        assert!(!runtime_fits(
            [2560, 1440],
            [854, 480],
            [2560, 1440],
            [848, 480],
            false,
            [848, 480],
            [2560, 1440],
            true,
        ));
        assert!(!runtime_fits(
            [2560, 1440],
            [854, 480],
            [2560, 1440],
            [848, 480],
            false,
            [800, 450],
            [2560, 1440],
            false,
        ));
    }
}
