#![allow(dead_code)]

//! Shared zero-dependency multi-vendor GPU + CPU hardware detection and
//! lossless per-series auto-tuning engine for EMU-XBOX v3.0.1.
//!
//! Included by `launcher/main.rs`, `gamesetup/main.rs`, and `installer/main.rs`
//! via `#[path = "../tools/hw_detect.rs"] mod hw_detect;`.
//!
//! Fixes the critical Ryzen iGPU-over-RTX/Arc ranking bug by selecting
//! DXR Tier 1.1 + Enhanced-Barriers-capable **discrete** GPUs strictly ahead
//! of integrated UMA adapters, classifies NVIDIA (RTX 20/30/40/50), AMD
//! (RDNA 1/2/3/3.5/4 + APUs), and Intel Arc (Alchemist/Battlemage/Lunar Lake/
//! Meteor-Arrow Lake), and inspects CPU topology (hybrid P+E, asymmetric X3D
//! dual-CCD, symmetric dual-CCD, 6C/4C) via `__cpuid` and
//! `GetLogicalProcessorInformationEx`.

use std::ffi::{OsStr, OsString, c_void};
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::ptr::null_mut;

type Hresult = i32;
type Hmodule = *mut c_void;

const S_OK: Hresult = 0;
const D3D_FEATURE_LEVEL_12_0: u32 = 0xc000;
const D3D_FEATURE_LEVEL_11_0: u32 = 0xb000;
const D3D12_FEATURE_ARCHITECTURE1: u32 = 16;
const D3D12_FEATURE_OPTIONS5: u32 = 27;
const D3D12_FEATURE_OPTIONS12: u32 = 41;
const DXGI_GPU_PREFERENCE_HIGH_PERFORMANCE: u32 = 2;
const RELATION_PROCESSOR_CORE: u32 = 0;
const RELATION_CACHE: u32 = 2;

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

const IID_IDXGI_FACTORY6: Guid = Guid {
    data1: 0xc1b6_694f,
    data2: 0xff09,
    data3: 0x44a9,
    data4: [0xb0, 0x3c, 0x77, 0x90, 0x0a, 0x0a, 0x1d, 0x17],
};

const IID_ID3D12_DEVICE: Guid = Guid {
    data1: 0x1898_19f1,
    data2: 0x1db6,
    data3: 0x4b57,
    data4: [0xbe, 0x54, 0x18, 0x21, 0x33, 0x9b, 0x85, 0xf7],
};

#[repr(C)]
struct DxgiQueryVideoMemoryInfo {
    budget: u64,
    current_usage: u64,
    available_for_reservation: u64,
    current_reservation: u64,
}

const IID_IDXGI_ADAPTER3: Guid = Guid {
    data1: 0x6459_67a4,
    data2: 0x1392,
    data3: 0x4310,
    data4: [0xa7, 0x98, 0x80, 0x53, 0xce, 0x3e, 0x93, 0xfd],
};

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
struct D3d12FeatureDataArchitecture1 {
    node_index: u32,
    tile_based_renderer: i32,
    uma: i32,
    cache_coherent_uma: i32,
    isolated_mmu: i32,
}

#[repr(C)]
struct D3d12FeatureDataOptions5 {
    srv_only_tiled_resource_tier3: i32,
    render_passes_tier: u32,
    raytracing_tier: u32,
}

#[repr(C)]
struct D3d12FeatureDataOptions12 {
    ms_primitives_pipeline_statistic_includes_culled_primitives: u32,
    enhanced_barriers_supported: i32,
    relaxed_format_casting_supported: i32,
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
    fn LoadLibraryW(lp_lib_file_name: *const u16) -> Hmodule;
    fn FreeLibrary(h_lib_module: Hmodule) -> i32;
    fn GetProcAddress(h_module: Hmodule, lp_proc_name: *const u8) -> *const c_void;
    fn GlobalMemoryStatusEx(lp_buffer: *mut MemoryStatusEx) -> i32;
    fn GetLogicalProcessorInformationEx(
        relationship_type: u32,
        buffer: *mut u8,
        returned_length: *mut u32,
    ) -> i32;
}

fn to_wide(s: &str) -> Vec<u16> {
    OsStr::new(s).encode_wide().chain(std::iter::once(0)).collect()
}

fn from_wide_nul(buf: &[u16]) -> String {
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    OsString::from_wide(&buf[..end]).to_string_lossy().into_owned()
}

// ============================================================================
// GPU & CPU Classification Types
// ============================================================================

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NvidiaGen {
    Turing,
    Ampere,
    Ada,
    Blackwell,
    Other,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AmdGen {
    Rdna1,
    Rdna2,
    Rdna3,
    Rdna35,
    Rdna4,
    Other,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IntelGen {
    Alchemist,
    Battlemage,
    LunarLake,
    MeteorArrowLake,
    Other,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GpuVendor {
    Nvidia(NvidiaGen),
    Amd(AmdGen),
    Intel(IntelGen),
    Other,
}

impl GpuVendor {
    pub fn is_nvidia(self) -> bool {
        matches!(self, GpuVendor::Nvidia(_))
    }

    pub fn is_amd(self) -> bool {
        matches!(self, GpuVendor::Amd(_))
    }

    pub fn is_intel(self) -> bool {
        matches!(self, GpuVendor::Intel(_))
    }

    pub fn is_rdna4(self) -> bool {
        matches!(self, GpuVendor::Amd(AmdGen::Rdna4))
    }

    pub fn arch_label(self) -> &'static str {
        match self {
            GpuVendor::Nvidia(NvidiaGen::Turing) => "NVIDIA Turing (RTX 20)",
            GpuVendor::Nvidia(NvidiaGen::Ampere) => "NVIDIA Ampere (RTX 30)",
            GpuVendor::Nvidia(NvidiaGen::Ada) => "NVIDIA Ada (RTX 40)",
            GpuVendor::Nvidia(NvidiaGen::Blackwell) => "NVIDIA Blackwell (RTX 50)",
            GpuVendor::Nvidia(NvidiaGen::Other) => "NVIDIA",
            GpuVendor::Amd(AmdGen::Rdna1) => "AMD RDNA 1",
            GpuVendor::Amd(AmdGen::Rdna2) => "AMD RDNA 2",
            GpuVendor::Amd(AmdGen::Rdna3) => "AMD RDNA 3",
            GpuVendor::Amd(AmdGen::Rdna35) => "AMD RDNA 3.5",
            GpuVendor::Amd(AmdGen::Rdna4) => "AMD RDNA 4 (RX 9000)",
            GpuVendor::Amd(AmdGen::Other) => "AMD",
            GpuVendor::Intel(IntelGen::Alchemist) => "Intel Arc Alchemist",
            GpuVendor::Intel(IntelGen::Battlemage) => "Intel Arc Battlemage",
            GpuVendor::Intel(IntelGen::LunarLake) => "Intel Arc Lunar Lake",
            GpuVendor::Intel(IntelGen::MeteorArrowLake) => "Intel Arc Core Ultra",
            GpuVendor::Intel(IntelGen::Other) => "Intel",
            GpuVendor::Other => "DirectX 12 GPU",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GpuInfo {
    pub name: String,
    pub vendor_id: u32,
    pub device_id: u32,
    pub vendor: GpuVendor,
    pub dedicated_mb: u64,
    pub wddm_budget_mb: u64,
    pub shared_mb: u64,
    pub is_uma: bool,
    pub cache_coherent_uma: bool,
    pub dxr_11: bool,
    pub enhanced_barriers: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CpuInfo {
    pub vendor: String,
    pub brand: String,
    pub physical_cores: usize,
    pub logical_threads: usize,
    pub p_core_count: usize,
    pub is_hybrid_pe: bool,
    pub l3_group_count: usize,
    pub is_asymmetric_x3d: bool,
}

impl CpuInfo {
    pub fn topology_label(&self) -> String {
        if self.is_hybrid_pe {
            format!(
                "{}C/{}T Hybrid ({}P+{}E)",
                self.physical_cores,
                self.logical_threads,
                self.p_core_count,
                self.physical_cores.saturating_sub(self.p_core_count)
            )
        } else if self.is_asymmetric_x3d {
            format!(
                "{}C/{}T Asymmetric X3D ({} CCDs)",
                self.physical_cores, self.logical_threads, self.l3_group_count
            )
        } else if self.l3_group_count > 1 {
            format!(
                "{}C/{}T ({} CCDs)",
                self.physical_cores, self.logical_threads, self.l3_group_count
            )
        } else {
            format!("{}C/{}T", self.physical_cores, self.logical_threads)
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CpuTuning {
    pub cpu_cores: &'static str,
    pub recording_threads: &'static str,
    pub compile_threads: &'static str,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MemoryTier {
    Entry6Gb,
    Balanced8Gb,
    Quality8Gb,
    Performance12Gb,
    Quality16Gb,
    UmaAuto16Gb,
    UmaAuto24Gb,
    UmaAuto32GbPlus,
}

impl MemoryTier {
    pub fn label(self) -> &'static str {
        match self {
            MemoryTier::Entry6Gb => "6 GB Entry Discrete GPU",
            MemoryTier::Balanced8Gb => "8 GB Discrete GPU (Balanced)",
            MemoryTier::Quality8Gb => "8 GB Discrete GPU (Quality)",
            MemoryTier::Performance12Gb => "12 GB Discrete GPU",
            MemoryTier::Quality16Gb => "16 GB+ Discrete GPU (Lossless Series X)",
            MemoryTier::UmaAuto16Gb => "16 GB UMA Unified Memory (Auto)",
            MemoryTier::UmaAuto24Gb => "24 GB UMA Unified Memory (Auto)",
            MemoryTier::UmaAuto32GbPlus => "32 GB+ UMA Unified Memory (Full Potential)",
        }
    }

    pub fn preset_key(self) -> &'static str {
        match self {
            MemoryTier::Entry6Gb => "6gb",
            MemoryTier::Balanced8Gb => "8gb",
            MemoryTier::Quality8Gb => "8gb-quality",
            MemoryTier::Performance12Gb => "12gb",
            MemoryTier::Quality16Gb => "16gb",
            MemoryTier::UmaAuto16Gb | MemoryTier::UmaAuto24Gb | MemoryTier::UmaAuto32GbPlus => "uma-auto",
        }
    }

    pub fn settings_filename(self) -> &'static str {
        match self {
            MemoryTier::Entry6Gb | MemoryTier::UmaAuto16Gb => "settings-6gb-entry.ini",
            MemoryTier::Balanced8Gb => "settings-1080p-balanced.ini",
            MemoryTier::Quality8Gb | MemoryTier::UmaAuto24Gb => "settings-1080p-quality.ini",
            MemoryTier::Performance12Gb => "settings-1440p-performance.ini",
            MemoryTier::Quality16Gb => "settings-1440p-quality.ini",
            MemoryTier::UmaAuto32GbPlus => "settings-uma-auto.ini",
        }
    }
}

#[derive(Clone, Debug)]
pub struct HardwareReport {
    pub gpu: GpuInfo,
    pub cpu: CpuInfo,
    pub os_ram_mb: u64,
    pub total_uma_mb: u64,
    pub tier: MemoryTier,
    pub cpu_tuning: CpuTuning,
    pub summary_line: String,
    pub cpu_line: String,
    pub advice_line: String,
    pub warning_line: Option<String>,
}

impl HardwareReport {
    pub fn prefer_series_s(&self) -> bool {
        if self.os_ram_mb > 0 && self.os_ram_mb < 15_000 {
            return true;
        }
        if !self.gpu.is_uma {
            self.gpu.dedicated_mb > 0 && self.gpu.dedicated_mb < 9_000
        } else {
            self.total_uma_mb > 0 && self.total_uma_mb < 20_000
        }
    }

    pub fn default_fsr_version(&self) -> &'static str {
        if self.gpu.vendor.is_rdna4() {
            "default"
        } else {
            "3.1.6"
        }
    }

    pub fn default_fsr_fg_version(&self) -> &'static str {
        if self.gpu.vendor.is_rdna4() {
            "default"
        } else {
            "3.1"
        }
    }
}

// ============================================================================
// Pure Classification & Ranking Functions (Unit-Tested)
// ============================================================================

pub fn classify_gpu(vendor_id: u32, device_id: u32, name: &str) -> GpuVendor {
    let upper = name.to_ascii_uppercase();
    match vendor_id {
        0x10DE => {
            if matches!(device_id, 0x1E00..=0x1FFF | 0x2180..=0x21FF)
                || upper.contains("RTX 20")
                || upper.contains("GTX 16")
            {
                GpuVendor::Nvidia(NvidiaGen::Turing)
            } else if matches!(device_id, 0x2200..=0x25FF) || upper.contains("RTX 30") {
                GpuVendor::Nvidia(NvidiaGen::Ampere)
            } else if matches!(device_id, 0x2680..=0x28FF) || upper.contains("RTX 40") {
                GpuVendor::Nvidia(NvidiaGen::Ada)
            } else if matches!(device_id, 0x2B00..=0x2FFF) || upper.contains("RTX 50") {
                GpuVendor::Nvidia(NvidiaGen::Blackwell)
            } else {
                GpuVendor::Nvidia(NvidiaGen::Other)
            }
        }
        0x1002 => {
            if matches!(device_id, 0x7310..=0x737F) {
                GpuVendor::Amd(AmdGen::Rdna1)
            } else if matches!(device_id, 0x73A0..=0x73FF | 0x7420..=0x743F | 0x1681) {
                GpuVendor::Amd(AmdGen::Rdna2)
            } else if matches!(device_id, 0x7440..=0x749F | 0x15BF | 0x1900) {
                GpuVendor::Amd(AmdGen::Rdna3)
            } else if matches!(device_id, 0x1586 | 0x150E | 0x1114)
                || upper.contains("8060S")
                || upper.contains("8050S")
                || upper.contains("8040S")
                || upper.contains("890M")
                || upper.contains("880M")
                || upper.contains("860M")
            {
                GpuVendor::Amd(AmdGen::Rdna35)
            } else if matches!(device_id, 0x7500..=0x75FF) || upper.contains("RX 90") {
                GpuVendor::Amd(AmdGen::Rdna4)
            } else {
                GpuVendor::Amd(AmdGen::Other)
            }
        }
        0x8086 => {
            if matches!(device_id, 0x5690..=0x56CF) {
                GpuVendor::Intel(IntelGen::Alchemist)
            } else if matches!(device_id, 0xE200..=0xE2FF) {
                GpuVendor::Intel(IntelGen::Battlemage)
            } else if matches!(device_id, 0x64A0..=0x64BF) {
                GpuVendor::Intel(IntelGen::LunarLake)
            } else if matches!(device_id, 0x7D40..=0x7DFF) {
                GpuVendor::Intel(IntelGen::MeteorArrowLake)
            } else {
                GpuVendor::Intel(IntelGen::Other)
            }
        }
        _ => GpuVendor::Other,
    }
}

/// Strictly prefers DXR 1.1 + Enhanced Barriers, then **discrete over UMA**
/// (fixes Ryzen iGPU overwriting RTX/Arc discrete GPUs), then largest VRAM/UMA pool.
pub fn better_adapter(cand: &GpuInfo, cur: &GpuInfo, os_ram_mb: u64) -> bool {
    let cand_ready = cand.dxr_11 && cand.enhanced_barriers;
    let cur_ready = cur.dxr_11 && cur.enhanced_barriers;
    if cand_ready != cur_ready {
        return cand_ready;
    }
    if cand.is_uma != cur.is_uma {
        return !cand.is_uma;
    }
    if !cand.is_uma {
        cand.dedicated_mb > cur.dedicated_mb
    } else {
        let ct = cand.dedicated_mb.saturating_add(os_ram_mb);
        let bt = cur.dedicated_mb.saturating_add(os_ram_mb);
        if ct != bt {
            ct > bt
        } else {
            cand.dedicated_mb > cur.dedicated_mb
        }
    }
}

pub fn classify_memory_tier(is_uma: bool, dedicated_mb: u64, os_ram_mb: u64) -> MemoryTier {
    if !is_uma {
        if dedicated_mb < 7_000 {
            MemoryTier::Entry6Gb
        } else if dedicated_mb < 10_500 {
            if os_ram_mb >= 14_000 {
                MemoryTier::Quality8Gb
            } else {
                MemoryTier::Balanced8Gb
            }
        } else if dedicated_mb < 14_500 {
            MemoryTier::Performance12Gb
        } else {
            MemoryTier::Quality16Gb
        }
    } else {
        let total = dedicated_mb.saturating_add(os_ram_mb);
        if total < 20_000 {
            MemoryTier::UmaAuto16Gb
        } else if total < 28_000 {
            MemoryTier::UmaAuto24Gb
        } else {
            MemoryTier::UmaAuto32GbPlus
        }
    }
}

pub fn recommend_cpu_tuning(cpu: &CpuInfo) -> CpuTuning {
    let recording_threads = if cpu.physical_cores <= 4 {
        "5"
    } else if cpu.physical_cores <= 6 && (!cpu.is_hybrid_pe || cpu.p_core_count <= 4) {
        "6"
    } else {
        "default"
    };
    let compile_threads = if cpu.logical_threads <= 8 {
        "4"
    } else {
        "default"
    };
    CpuTuning {
        cpu_cores: "fast",
        recording_threads,
        compile_threads,
    }
}

/// Returns `(options_ini_overrides, settings_ini_overrides)` tailored for the
/// detected GPU generation and CPU topology without sacrificing Series X quality.
pub fn vendor_and_cpu_overrides(
    gpu: &GpuInfo,
    cpu_tuning: CpuTuning,
) -> (Vec<(&'static str, &'static str)>, Vec<(&'static str, &'static str)>) {
    let mut opts = vec![
        ("fg_proxy", "off"),
        ("antilag2", "off"),
        ("amd_fast_lower", "default"),
        ("cpu_cores", cpu_tuning.cpu_cores),
        ("recording_threads", cpu_tuning.recording_threads),
        ("compile_threads", cpu_tuning.compile_threads),
        ("fence_wait", "default"),
        ("gpu_pacer", "off"),
        ("tlas_fast_build", "off"),
        ("pipeline_wait", "4"),
        ("pipeline_hold", "all"),
    ];

    let settings = match gpu.vendor {
        GpuVendor::Nvidia(NvidiaGen::Turing) => {
            opts.push(("fsr_version", "3.1.6"));
            opts.push(("fsr_fg_version", "3.1"));
            opts.push(("xess_fg", "off"));
            vec![
                ("upscaler", "dlss"),
                ("frame_generator", "fsr"),
                ("reflex", "on"),
                ("antilag2", "off"),
                ("nvapi_cvv", "on"),
            ]
        }
        GpuVendor::Nvidia(NvidiaGen::Ada | NvidiaGen::Blackwell) => {
            opts.push(("fsr_version", "3.1.6"));
            opts.push(("fsr_fg_version", "3.1"));
            opts.push(("xess_fg", "off"));
            vec![
                ("upscaler", "dlss"),
                ("frame_generator", "dlss"),
                ("reflex", "on"),
                ("antilag2", "off"),
            ]
        }
        GpuVendor::Nvidia(_) => {
            opts.push(("fsr_version", "3.1.6"));
            opts.push(("fsr_fg_version", "3.1"));
            opts.push(("xess_fg", "off"));
            vec![
                ("upscaler", "dlss"),
                ("frame_generator", "fsr"),
                ("reflex", "on"),
                ("antilag2", "off"),
            ]
        }
        GpuVendor::Amd(AmdGen::Rdna4) => {
            opts.push(("fsr_version", "default"));
            opts.push(("fsr_fg_version", "default"));
            opts.push(("amd_leave_out", "default"));
            opts.push(("heap_first_lane", "default"));
            opts.push(("heap_nonuniform", "default"));
            opts.push(("no_live_quads", "default"));
            vec![
                ("upscaler", "fsr"),
                ("frame_generator", "fsr"),
                ("reflex", "off"),
                ("antilag2", "off"),
            ]
        }
        GpuVendor::Amd(_) => {
            opts.push(("fsr_version", "3.1.6"));
            opts.push(("fsr_fg_version", "3.1"));
            opts.push(("heap_first_lane", "default"));
            opts.push(("heap_nonuniform", "default"));
            opts.push(("no_live_quads", "default"));
            opts.push(("uma_zerocopy", "off"));
            vec![
                ("upscaler", "fsr"),
                ("frame_generator", "fsr"),
                ("reflex", "off"),
                ("antilag2", "off"),
            ]
        }
        GpuVendor::Intel(_) => {
            opts.push(("fsr_version", "3.1.6"));
            opts.push(("fsr_fg_version", "3.1"));
            opts.push(("xess_fg", "off"));
            vec![
                ("upscaler", "xess"),
                ("frame_generator", "fsr"),
                ("reflex", "off"),
                ("antilag2", "off"),
            ]
        }
        GpuVendor::Other => {
            opts.push(("fsr_version", "3.1.6"));
            opts.push(("fsr_fg_version", "3.1"));
            opts.push(("xess_fg", "off"));
            vec![
                ("upscaler", "fsr"),
                ("frame_generator", "fsr"),
                ("reflex", "off"),
                ("antilag2", "off"),
            ]
        }
    };

    (opts, settings)
}

// ============================================================================
// Live Win32 / DXGI / D3D12 / CPUID Detection
// ============================================================================

fn probe_adapter_caps(adapter: *mut c_void, dedicated_mb: u64, shared_mb: u64) -> (bool, bool, bool, bool) {
    let fallback_uma = dedicated_mb <= 2048 && shared_mb >= 3000;
    unsafe {
        let dll = to_wide("d3d12.dll");
        let d3d12 = LoadLibraryW(dll.as_ptr());
        if d3d12.is_null() {
            return (fallback_uma, false, false, false);
        }
        let sym = GetProcAddress(d3d12, b"D3D12CreateDevice\0".as_ptr());
        let mut uma = fallback_uma;
        let mut coherent = false;
        let mut dxr_11 = false;
        let mut enhanced_barriers = false;
        if !sym.is_null() {
            type CreateDeviceFn =
                unsafe extern "system" fn(*mut c_void, u32, *const Guid, *mut *mut c_void) -> Hresult;
            let create_dev: CreateDeviceFn = std::mem::transmute(sym);
            let mut dev: *mut c_void = null_mut();
            let hr = create_dev(adapter, D3D_FEATURE_LEVEL_12_0, &IID_ID3D12_DEVICE, &mut dev);
            let ok = (hr == S_OK && !dev.is_null())
                || (create_dev(adapter, D3D_FEATURE_LEVEL_11_0, &IID_ID3D12_DEVICE, &mut dev) == S_OK
                    && !dev.is_null());
            if ok {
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
                    uma = arch.uma != 0;
                    coherent = arch.cache_coherent_uma != 0;
                }

                let mut opts5 = D3d12FeatureDataOptions5 {
                    srv_only_tiled_resource_tier3: 0,
                    render_passes_tier: 0,
                    raytracing_tier: 0,
                };
                if check_feat(
                    dev,
                    D3D12_FEATURE_OPTIONS5,
                    (&raw mut opts5).cast(),
                    std::mem::size_of::<D3d12FeatureDataOptions5>() as u32,
                ) == S_OK
                {
                    dxr_11 = opts5.raytracing_tier >= 11;
                }

                let mut opts12 = D3d12FeatureDataOptions12 {
                    ms_primitives_pipeline_statistic_includes_culled_primitives: 0,
                    enhanced_barriers_supported: 0,
                    relaxed_format_casting_supported: 0,
                };
                if check_feat(
                    dev,
                    D3D12_FEATURE_OPTIONS12,
                    (&raw mut opts12).cast(),
                    std::mem::size_of::<D3d12FeatureDataOptions12>() as u32,
                ) == S_OK
                {
                    enhanced_barriers = opts12.enhanced_barriers_supported != 0;
                }

                release(dev);
            }
        }
        FreeLibrary(d3d12);
        (uma, coherent, dxr_11, enhanced_barriers)
    }
}

fn detect_os_ram_mb() -> u64 {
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
    unsafe {
        if GlobalMemoryStatusEx(&mut mem) != 0 {
            mem.ull_total_phys / (1024 * 1024)
        } else {
            0
        }
    }
}

fn detect_gpu(os_ram_mb: u64) -> GpuInfo {
    let mut best: Option<GpuInfo> = None;
    unsafe {
        let dll_name = to_wide("dxgi.dll");
        let dxgi = LoadLibraryW(dll_name.as_ptr());
        if !dxgi.is_null() {
            let sym = GetProcAddress(dxgi, b"CreateDXGIFactory1\0".as_ptr());
            if !sym.is_null() {
                type CreateFactory1Fn = unsafe extern "system" fn(*const Guid, *mut *mut c_void) -> Hresult;
                type ReleaseFn = unsafe extern "system" fn(*mut c_void) -> u32;
                type QiFn = unsafe extern "system" fn(*mut c_void, *const Guid, *mut *mut c_void) -> Hresult;
                type EnumAdapters1Fn = unsafe extern "system" fn(*mut c_void, u32, *mut *mut c_void) -> Hresult;
                type EnumByPrefFn = unsafe extern "system" fn(*mut c_void, u32, u32, *const Guid, *mut *mut c_void) -> Hresult;
                type GetDesc1Fn = unsafe extern "system" fn(*mut c_void, *mut DxgiAdapterDesc1) -> Hresult;

                const IID_IDXGI_ADAPTER1: Guid = Guid {
                    data1: 0x2903_8f61,
                    data2: 0x3839,
                    data3: 0x4626,
                    data4: [0x91, 0xfd, 0x08, 0x68, 0x79, 0x01, 0x1a, 0x05],
                };

                let create_factory: CreateFactory1Fn = std::mem::transmute(sym);
                let mut factory: *mut c_void = null_mut();
                if create_factory(&IID_IDXGI_FACTORY1, &mut factory) == S_OK && !factory.is_null() {
                    let f_vtbl = *(factory as *const *const usize);
                    let f_qi: QiFn = std::mem::transmute(*f_vtbl.add(0));
                    let f_release: ReleaseFn = std::mem::transmute(*f_vtbl.add(2));
                    let enum_adapters1: EnumAdapters1Fn = std::mem::transmute(*f_vtbl.add(12));

                    let mut f6: *mut c_void = null_mut();
                    let has_f6 = f_qi(factory, &IID_IDXGI_FACTORY6, &mut f6) == S_OK && !f6.is_null();

                    let mut idx = 0u32;
                    loop {
                        let mut adapter: *mut c_void = null_mut();
                        let hr = if has_f6 {
                            let f6_vtbl = *(f6 as *const *const usize);
                            let enum_pref: EnumByPrefFn = std::mem::transmute(*f6_vtbl.add(29));
                            enum_pref(f6, idx, DXGI_GPU_PREFERENCE_HIGH_PERFORMANCE, &IID_IDXGI_ADAPTER1, &mut adapter)
                        } else {
                            enum_adapters1(factory, idx, &mut adapter)
                        };
                        if hr != S_OK || adapter.is_null() {
                            break;
                        }
                        idx += 1;

                        let a_vtbl = *(adapter as *const *const usize);
                        let get_desc1: GetDesc1Fn = std::mem::transmute(*a_vtbl.add(10));
                        let a_release: ReleaseFn = std::mem::transmute(*a_vtbl.add(2));
                        let mut desc: DxgiAdapterDesc1 = std::mem::zeroed();
                        if get_desc1(adapter, &mut desc) == S_OK && (desc.flags & 2) == 0 {
                            let name = from_wide_nul(&desc.description);
                            let l1 = (desc.dedicated_video_memory as u64) / (1024 * 1024);
                            let l0 = (desc.shared_system_memory as u64) / (1024 * 1024);
                            // Query live WDDM local memory budget via IDXGIAdapter3::QueryVideoMemoryInfo (slot 14).
                            let mut wddm_budget_mb = l1;
                            let mut a3: *mut c_void = null_mut();
                            let a_qi: QiFn = std::mem::transmute(*a_vtbl.add(0));
                            if a_qi(adapter, &IID_IDXGI_ADAPTER3, &mut a3) == S_OK && !a3.is_null() {
                                type QueryVmemFn = unsafe extern "system" fn(
                                    *mut c_void,
                                    u32,
                                    u32,
                                    *mut DxgiQueryVideoMemoryInfo,
                                ) -> Hresult;
                                let a3_vtbl = *(a3 as *const *const usize);
                                let qvmem: QueryVmemFn = std::mem::transmute(*a3_vtbl.add(14));
                                let mut info = DxgiQueryVideoMemoryInfo {
                                    budget: 0,
                                    current_usage: 0,
                                    available_for_reservation: 0,
                                    current_reservation: 0,
                                };
                                if qvmem(a3, 0, 0, &mut info) == S_OK && info.budget > 0 {
                                    wddm_budget_mb = info.budget / (1024 * 1024);
                                }
                                let a3_release: ReleaseFn = std::mem::transmute(*a3_vtbl.add(2));
                                a3_release(a3);
                            }
                            let (is_uma, coherent, dxr_11, enhanced_barriers) =
                                probe_adapter_caps(adapter, l1, l0);
                            let cand = GpuInfo {
                                vendor: classify_gpu(desc.vendor_id, desc.device_id, &name),
                                name,
                                vendor_id: desc.vendor_id,
                                device_id: desc.device_id,
                                dedicated_mb: l1,
                                wddm_budget_mb,
                                shared_mb: l0,
                                is_uma,
                                cache_coherent_uma: coherent,
                                dxr_11,
                                enhanced_barriers,
                            };
                            let take = match &best {
                                None => true,
                                Some(cur) => better_adapter(&cand, cur, os_ram_mb),
                            };
                            if take {
                                best = Some(cand);
                            }
                        }
                        a_release(adapter);
                    }

                    if has_f6 {
                        let f6_vtbl = *(f6 as *const *const usize);
                        let f6_release: ReleaseFn = std::mem::transmute(*f6_vtbl.add(2));
                        f6_release(f6);
                    }
                    f_release(factory);
                }
            }
            FreeLibrary(dxgi);
        }
    }

    best.unwrap_or_else(|| GpuInfo {
        name: "Unknown DirectX 12 GPU".to_owned(),
        vendor_id: 0,
        device_id: 0,
        vendor: GpuVendor::Other,
        dedicated_mb: 8192,
        wddm_budget_mb: 8192,
        shared_mb: 8192,
        is_uma: false,
        cache_coherent_uma: false,
        dxr_11: true,
        enhanced_barriers: true,
    })
}

fn read_cpuid_strings() -> (String, String) {
    #[cfg(target_arch = "x86_64")]
    {
        let leaf0 = core::arch::x86_64::__cpuid(0);
        let mut vb = [0u8; 12];
        vb[0..4].copy_from_slice(&leaf0.ebx.to_le_bytes());
        vb[4..8].copy_from_slice(&leaf0.edx.to_le_bytes());
        vb[8..12].copy_from_slice(&leaf0.ecx.to_le_bytes());
        let vendor = String::from_utf8_lossy(&vb).trim().to_owned();

        let ext = core::arch::x86_64::__cpuid(0x8000_0000).eax;
        let brand = if ext >= 0x8000_0004 {
            let mut bb = [0u8; 48];
            for (i, leaf) in [0x8000_0002u32, 0x8000_0003, 0x8000_0004].into_iter().enumerate() {
                let r = core::arch::x86_64::__cpuid(leaf);
                let off = i * 16;
                bb[off..off + 4].copy_from_slice(&r.eax.to_le_bytes());
                bb[off + 4..off + 8].copy_from_slice(&r.ebx.to_le_bytes());
                bb[off + 8..off + 12].copy_from_slice(&r.ecx.to_le_bytes());
                bb[off + 12..off + 16].copy_from_slice(&r.edx.to_le_bytes());
            }
            let end = bb.iter().position(|&b| b == 0).unwrap_or(bb.len());
            let raw = String::from_utf8_lossy(&bb[..end]);
            raw.split_whitespace().collect::<Vec<_>>().join(" ")
        } else {
            "x86-64 CPU".to_owned()
        };
        (vendor, brand)
    }
    #[cfg(not(target_arch = "x86_64"))]
    {
        (String::new(), "Unknown CPU".to_owned())
    }
}

fn query_proc_info(relation: u32) -> Vec<u8> {
    unsafe {
        let mut len = 0u32;
        GetLogicalProcessorInformationEx(relation, null_mut(), &mut len);
        if len == 0 {
            return Vec::new();
        }
        let mut buf = vec![0u8; len as usize];
        if GetLogicalProcessorInformationEx(relation, buf.as_mut_ptr(), &mut len) == 0 {
            return Vec::new();
        }
        buf.truncate(len as usize);
        buf
    }
}

fn detect_cpu() -> CpuInfo {
    let (vendor, brand) = read_cpuid_strings();
    let logical_fallback = std::thread::available_parallelism().map_or(8, |n| n.get());

    // Parse RelationProcessorCore entries.
    let core_buf = query_proc_info(RELATION_PROCESSOR_CORE);
    let mut classes: Vec<u8> = Vec::new();
    let mut logical_count = 0usize;
    let mut pos = 0usize;
    while pos + 8 <= core_buf.len() {
        let rel = u32::from_le_bytes(core_buf[pos..pos + 4].try_into().unwrap());
        let size = u32::from_le_bytes(core_buf[pos + 4..pos + 8].try_into().unwrap()) as usize;
        if size < 8 || pos + size > core_buf.len() {
            break;
        }
        if rel == RELATION_PROCESSOR_CORE && size >= 48 {
            // PROCESSOR_RELATIONSHIP: Flags(u8 @ 8), EfficiencyClass(u8 @ 9), GroupCount(u16 @ 30)
            let eff = core_buf[pos + 9];
            let group_count = u16::from_le_bytes([core_buf[pos + 30], core_buf[pos + 31]]) as usize;
            classes.push(eff);
            for g in 0..group_count {
                let g_off = pos + 32 + g * 16;
                if g_off + 8 <= pos + size {
                    let mask = usize::from_le_bytes(
                        core_buf[g_off..g_off + 8].try_into().unwrap_or([0; 8]),
                    );
                    logical_count += mask.count_ones() as usize;
                }
            }
        }
        pos += size;
    }

    let physical_cores = if classes.is_empty() {
        (logical_fallback / 2).max(1)
    } else {
        classes.len()
    };
    let logical_threads = if logical_count == 0 {
        logical_fallback
    } else {
        logical_count
    };
    let max_eff = classes.iter().copied().max().unwrap_or(0);
    let min_eff = classes.iter().copied().min().unwrap_or(0);
    let is_hybrid_pe = max_eff > min_eff;
    let p_core_count = if is_hybrid_pe {
        classes.iter().filter(|&&c| c == max_eff).count()
    } else {
        physical_cores
    };

    // Parse RelationCache entries for L3 CCD count and asymmetric X3D cache sizes.
    let cache_buf = query_proc_info(RELATION_CACHE);
    let mut l3_sizes: Vec<u32> = Vec::new();
    let mut pos = 0usize;
    while pos + 8 <= cache_buf.len() {
        let rel = u32::from_le_bytes(cache_buf[pos..pos + 4].try_into().unwrap());
        let size = u32::from_le_bytes(cache_buf[pos + 4..pos + 8].try_into().unwrap()) as usize;
        if size < 8 || pos + size > cache_buf.len() {
            break;
        }
        if rel == RELATION_CACHE && size >= 40 {
            // CACHE_RELATIONSHIP: Level(u8 @ 8), CacheSize(u32 @ 12)
            let level = cache_buf[pos + 8];
            let cache_bytes = u32::from_le_bytes(cache_buf[pos + 12..pos + 16].try_into().unwrap());
            if level == 3 && cache_bytes > 0 {
                l3_sizes.push(cache_bytes);
            }
        }
        pos += size;
    }
    let l3_group_count = l3_sizes.len().max(1);
    let is_asymmetric_x3d = l3_sizes.len() > 1
        && l3_sizes.iter().min().copied().unwrap_or(0)
            != l3_sizes.iter().max().copied().unwrap_or(0);

    CpuInfo {
        vendor,
        brand,
        physical_cores,
        logical_threads,
        p_core_count,
        is_hybrid_pe,
        l3_group_count,
        is_asymmetric_x3d,
    }
}

pub fn detect_hardware() -> HardwareReport {
    let os_ram_mb = detect_os_ram_mb();
    let gpu = detect_gpu(os_ram_mb);
    let cpu = detect_cpu();
    let total_uma_mb = if gpu.is_uma {
        gpu.dedicated_mb.saturating_add(os_ram_mb)
    } else {
        0
    };
    let tier = classify_memory_tier(gpu.is_uma, gpu.dedicated_mb, os_ram_mb);
    let cpu_tuning = recommend_cpu_tuning(&cpu);

    let mem_tag = if gpu.is_uma { "UMA Unified" } else { "Discrete" };
    let dxr_tag = if gpu.dxr_11 { "DXR 1.1" } else { "No DXR 1.1" };
    let summary_line = format!(
        "GPU: {} [{} · {} · {}] | L1: {} MB | L0: {} MB | RAM: {:.1} GB",
        gpu.name,
        gpu.vendor.arch_label(),
        mem_tag,
        dxr_tag,
        gpu.dedicated_mb,
        gpu.shared_mb,
        os_ram_mb as f64 / 1024.0
    );
    let cpu_line = format!(
        "CPU: {} [{}]  •  Workers: recording={}, cores={}, compile={}",
        cpu.brand,
        cpu.topology_label(),
        cpu_tuning.recording_threads,
        cpu_tuning.cpu_cores,
        cpu_tuning.compile_threads
    );
    let advice_line = format!(
        "Detected Tier: {}  •  Preset: {} (editable in GameSetup or F10)",
        tier.label(),
        tier.preset_key()
    );
    let warning_line = if !gpu.dxr_11 || !gpu.enhanced_barriers {
        Some(format!(
            "Warning: GPU reports DXR 1.1={} / Enhanced Barriers={}. Update drivers or use a DX12 Ultimate GPU.",
            gpu.dxr_11, gpu.enhanced_barriers
        ))
    } else {
        None
    };

    HardwareReport {
        gpu,
        cpu,
        os_ram_mb,
        total_uma_mb,
        tier,
        cpu_tuning,
        summary_line,
        cpu_line,
        advice_line,
        warning_line,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mk_gpu(vendor_id: u32, device_id: u32, name: &str, l1: u64, uma: bool) -> GpuInfo {
        GpuInfo {
            name: name.to_owned(),
            vendor_id,
            device_id,
            vendor: classify_gpu(vendor_id, device_id, name),
            dedicated_mb: l1,
            wddm_budget_mb: l1,
            shared_mb: 16_384,
            is_uma: uma,
            cache_coherent_uma: uma,
            dxr_11: true,
            enhanced_barriers: true,
        }
    }

    fn mk_cpu(phys: usize, log: usize, p_cores: usize, hybrid: bool, ccds: usize, x3d: bool) -> CpuInfo {
        CpuInfo {
            vendor: "Test".to_owned(),
            brand: "Test CPU".to_owned(),
            physical_cores: phys,
            logical_threads: log,
            p_core_count: p_cores,
            is_hybrid_pe: hybrid,
            l3_group_count: ccds,
            is_asymmetric_x3d: x3d,
        }
    }

    #[test]
    fn ryzen_igpu_never_overwrites_nvidia_or_intel_dgpu() {
        let igpu = mk_gpu(0x1002, 0x164E, "AMD Radeon(TM) Graphics", 512, true);
        let rtx4090 = mk_gpu(0x10DE, 0x2684, "NVIDIA GeForce RTX 4090", 24_576, false);
        let arc_b580 = mk_gpu(0x8086, 0xE20B, "Intel(R) Arc(TM) B580 Graphics", 12_288, false);

        assert!(better_adapter(&rtx4090, &igpu, 32_768));
        assert!(!better_adapter(&igpu, &rtx4090, 32_768));
        assert!(better_adapter(&arc_b580, &igpu, 32_768));
        assert!(!better_adapter(&igpu, &arc_b580, 32_768));
    }

    #[test]
    fn classifies_every_gpu_series_and_tuning_row() {
        let cases = [
            (0x10DE, 0x1F08, "RTX 2060", 6_144, false, GpuVendor::Nvidia(NvidiaGen::Turing), "dlss", "fsr", "on", "3.1.6"),
            (0x10DE, 0x2504, "RTX 3060", 12_288, false, GpuVendor::Nvidia(NvidiaGen::Ampere), "dlss", "fsr", "on", "3.1.6"),
            (0x10DE, 0x2704, "RTX 4080", 16_384, false, GpuVendor::Nvidia(NvidiaGen::Ada), "dlss", "dlss", "on", "3.1.6"),
            (0x10DE, 0x2B85, "RTX 5090", 32_768, false, GpuVendor::Nvidia(NvidiaGen::Blackwell), "dlss", "dlss", "on", "3.1.6"),
            (0x1002, 0x73BF, "RX 6800 XT", 16_384, false, GpuVendor::Amd(AmdGen::Rdna2), "fsr", "fsr", "off", "3.1.6"),
            (0x1002, 0x744C, "RX 7900 XTX", 24_576, false, GpuVendor::Amd(AmdGen::Rdna3), "fsr", "fsr", "off", "3.1.6"),
            (0x1002, 0x7550, "RX 9070 XT", 16_384, false, GpuVendor::Amd(AmdGen::Rdna4), "fsr", "fsr", "off", "default"),
            (0x1002, 0x1586, "Radeon 8060S", 16_206, true, GpuVendor::Amd(AmdGen::Rdna35), "fsr", "fsr", "off", "3.1.6"),
            (0x1002, 0x15BF, "Radeon 780M", 512, true, GpuVendor::Amd(AmdGen::Rdna3), "fsr", "fsr", "off", "3.1.6"),
            (0x8086, 0xE20B, "Arc B580", 12_288, false, GpuVendor::Intel(IntelGen::Battlemage), "xess", "fsr", "off", "3.1.6"),
            (0x8086, 0x64A0, "Arc 140V", 128, true, GpuVendor::Intel(IntelGen::LunarLake), "xess", "fsr", "off", "3.1.6"),
        ];
        let cpu = recommend_cpu_tuning(&mk_cpu(12, 24, 12, false, 2, false));
        for (vid, did, name, vram, uma, exp_vendor, exp_up, exp_fg, exp_ref, exp_fsr) in cases {
            let gpu = mk_gpu(vid, did, name, vram, uma);
            assert_eq!(gpu.vendor, exp_vendor, "{name}");
            let (opts, sets) = vendor_and_cpu_overrides(&gpu, cpu);
            assert!(sets.contains(&("upscaler", exp_up)), "{name} upscaler");
            assert!(sets.contains(&("frame_generator", exp_fg)), "{name} fg");
            assert!(sets.contains(&("reflex", exp_ref)), "{name} reflex");
            assert!(opts.contains(&("fsr_version", exp_fsr)), "{name} fsr_version");
        }
        // Turing enables NVAPI CVV automatically.
        let turing = mk_gpu(0x10DE, 0x1F08, "RTX 2060", 6_144, false);
        let (_, turing_sets) = vendor_and_cpu_overrides(&turing, cpu);
        assert!(turing_sets.contains(&("nvapi_cvv", "on")));
    }

    #[test]
    fn memory_tiers_and_uma_handhelds() {
        assert_eq!(classify_memory_tier(false, 6_144, 16_384), MemoryTier::Entry6Gb);
        assert_eq!(classify_memory_tier(false, 8_192, 16_384), MemoryTier::Quality8Gb);
        assert_eq!(classify_memory_tier(false, 8_192, 8_192), MemoryTier::Balanced8Gb);
        assert_eq!(classify_memory_tier(false, 12_288, 16_384), MemoryTier::Performance12Gb);
        assert_eq!(classify_memory_tier(false, 16_384, 32_768), MemoryTier::Quality16Gb);
        assert_eq!(classify_memory_tier(true, 512, 15_500), MemoryTier::UmaAuto16Gb); // Ally Z1E
        assert_eq!(classify_memory_tier(true, 8_192, 16_000), MemoryTier::UmaAuto24Gb); // Ally X
        assert_eq!(classify_memory_tier(true, 16_206, 16_000), MemoryTier::UmaAuto32GbPlus); // Strix Halo
        assert_eq!(classify_memory_tier(true, 512, 31_800), MemoryTier::UmaAuto32GbPlus); // Strix Halo BIOS Auto
    }

    #[test]
    fn cpu_topology_rules() {
        // Intel hybrid 8P+16E
        assert_eq!(recommend_cpu_tuning(&mk_cpu(24, 32, 8, true, 1, false)).recording_threads, "default");
        // Asymmetric X3D 7950X3D
        assert_eq!(recommend_cpu_tuning(&mk_cpu(16, 32, 16, false, 2, true)).cpu_cores, "fast");
        // Symmetric 6+6 Strix Halo
        assert_eq!(recommend_cpu_tuning(&mk_cpu(12, 24, 12, false, 2, false)).cpu_cores, "fast");
        assert_eq!(recommend_cpu_tuning(&mk_cpu(12, 24, 12, false, 2, false)).recording_threads, "default");
        // 6C/12T Ryzen 5 7600X
        assert_eq!(recommend_cpu_tuning(&mk_cpu(6, 12, 6, false, 1, false)).recording_threads, "6");
        // 4C/8T
        let c4 = recommend_cpu_tuning(&mk_cpu(4, 8, 4, false, 1, false));
        assert_eq!(c4.recording_threads, "5");
        assert_eq!(c4.compile_threads, "4");
    }
}
