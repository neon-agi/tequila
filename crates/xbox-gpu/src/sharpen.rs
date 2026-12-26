//! Sharpening of the upscaled picture, one strength for whichever upscaler
//! answers the title's: FSR sharpens with its own RCAS in its dispatch; DLSS
//! and XeSS have no sharpening pass of their own, so an NVIDIA Image Scaling
//! (NIS), AMD CAS, or AMD RCAS compute pass runs on their output.
//!
//! With `XBOX_SHARPEN_DIRECT` (on by default), Super Resolution writes directly
//! into our scratch texture (`aim`) and the sharpener writes straight into the
//! title's output (`record_aimed`), eliminating the intermediate full-screen
//! copy. When `XBOX_SHARPENER=cas` or `XBOX_SHARPENER=rcas`, AMD CAS/RCAS
//! replaces NIS in the same pass and root signature.

use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU32, AtomicU64, Ordering::Relaxed};
use std::sync::{Mutex, OnceLock};

use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::core::Interface;

use crate::barriers::{ACCESS_COPY_DEST, ACCESS_COPY_SOURCE, LAYOUT_COMMON, LAYOUT_UNORDERED_ACCESS};
use crate::host::HostList;

/// The strength asked for, 0 (off) to 1, as an `f32`'s bits.
static ASKED: AtomicU32 = AtomicU32::new(0);

/// Asks for a strength, 0 (off) to 1; taken at the next dispatch.
pub fn ask(strength: f64) {
    let s = if strength.is_finite() { strength.clamp(0.0, 1.0) as f32 } else { 0.0 };
    ASKED.store(s.to_bits(), Relaxed);
}

/// The strength asked for, 0 (off) to 1.
pub fn strength() -> f32 {
    f32::from_bits(ASKED.load(Relaxed))
}

/// `XBOX_SHARPEN_DIRECT` (on by default; `0`, `off`, `false`, or `no` disables):
/// upscaler writes directly to our texture and sharpener writes to the title's output.
pub const SHARPEN_DIRECT: &str = "XBOX_SHARPEN_DIRECT";

fn parse_direct(value: Option<&str>) -> bool {
    !matches!(value.map(|v| v.trim().to_ascii_lowercase()).as_deref(), Some("0" | "off" | "false" | "no"))
}

fn direct() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| parse_direct(std::env::var(SHARPEN_DIRECT).ok().as_deref()))
}

fn filled(desc: &D3D12_RESOURCE_DESC, upscale: [u32; 2]) -> bool {
    desc.Dimension == D3D12_RESOURCE_DIMENSION_TEXTURE2D
        && desc.DepthOrArraySize == 1
        && desc.MipLevels == 1
        && desc.SampleDesc.Count == 1
        && desc.Width == u64::from(upscale[0])
        && desc.Height == upscale[1]
}

/// Which sharpener: `cas`, `rcas`, or NIS (default).
pub const SHARPENER: &str = "XBOX_SHARPENER";

const CAS: &str = include_str!("sharpen/cas.hlsl");
const RCAS: &str = include_str!("sharpen/rcas.hlsl");
const CAS_GROUP: u32 = 8;

/// Sharpening filter run on DLSS/XeSS output.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sharpener {
    Nis = 0,
    Cas = 1,
    Rcas = 2,
}

impl Sharpener {
    fn named(value: &str) -> Sharpener {
        match value.trim().to_ascii_lowercase().as_str() {
            "cas" => Sharpener::Cas,
            "rcas" => Sharpener::Rcas,
            _ => Sharpener::Nis,
        }
    }

    fn of(n: u8) -> Sharpener {
        match n {
            1 => Sharpener::Cas,
            2 => Sharpener::Rcas,
            _ => Sharpener::Nis,
        }
    }
}

fn sharpener_cell() -> &'static AtomicU8 {
    static CELL: OnceLock<AtomicU8> = OnceLock::new();
    CELL.get_or_init(|| {
        AtomicU8::new(std::env::var(SHARPENER).map_or(Sharpener::Nis, |v| Sharpener::named(&v)) as u8)
    })
}

pub fn sharpener() -> Sharpener {
    Sharpener::of(sharpener_cell().load(Relaxed))
}

pub fn set_sharpener(value: &str) {
    sharpener_cell().store(Sharpener::named(value) as u8, Relaxed);
}

fn cas_peak(strength: f32) -> f32 {
    -0.2 * strength.clamp(0.0, 1.0)
}

fn cas_source(hdr: bool) -> String {
    format!("#define CAS_HDR {}\n{CAS}", u8::from(hdr))
}

fn rcas_source(hdr: bool) -> String {
    format!("#define RCAS_HDR {}\n{RCAS}", u8::from(hdr))
}

fn kind(sharpener: Sharpener, hdr: bool) -> usize {
    sharpener as usize * 2 + usize::from(hdr)
}

fn first_constant(sharpener: Sharpener, strength: f32) -> f32 {
    match sharpener {
        Sharpener::Cas => cas_peak(strength),
        Sharpener::Rcas | Sharpener::Nis => strength.clamp(0.0, 1.0),
    }
}

const NIS_MAIN: &str = include_str!("nis/NIS_Main.hlsl");
const NIS_SCALER: &str = include_str!("nis/NIS_Scaler.h");

const BLOCK: u32 = 32;
const THREADS: u32 = 128;
const VIEWS: u32 = 64;
const FIRST: [u32; 6] = [0; 6];

static GIVEN_UP: OnceLock<String> = OnceLock::new();
static LAST_DLSS: AtomicU64 = AtomicU64::new(0);
static HDR: AtomicBool = AtomicBool::new(false);
static PASSES: AtomicU64 = AtomicU64::new(0);
static MADE: AtomicU64 = AtomicU64::new(0);

fn give_up(why: String) {
    if GIVEN_UP.set(why.clone()).is_ok() {
        tracing::warn!("sharpening: post-upscale sharpener disabled for the run: {why}");
    }
}

#[repr(C)]
#[derive(Clone, Copy)]
#[allow(dead_code)]
struct Config {
    detect_ratio: f32,
    detect_thres: f32,
    min_contrast_ratio: f32,
    ratio_norm: f32,
    contrast_boost: f32,
    eps: f32,
    sharp_start_y: f32,
    sharp_scale_y: f32,
    sharp_strength_min: f32,
    sharp_strength_scale: f32,
    sharp_limit_min: f32,
    sharp_limit_scale: f32,
    scale: [f32; 2],
    dst_norm: [f32; 2],
    src_norm: [f32; 2],
    input_viewport: [u32; 4],
    output_viewport: [u32; 4],
    reserved: [f32; 2],
}

const CONSTANTS: u32 = (size_of::<Config>() / 4) as u32;
const _: () = assert!(CONSTANTS == 28);

fn config(sharpness: f32, width: u32, height: u32, hdr: bool) -> Config {
    let slider = sharpness.clamp(0.0, 1.0) - 0.5;
    let (max_scale, min_scale, limit_scale) = if slider >= 0.0 { (1.25, 1.25, 1.25) } else { (1.75, 1.0, 1.0) };
    let (detect_thres, min_contrast, max_contrast, start_y, end_y) =
        if hdr { (32.0 / 1024.0, 1.5, 5.0, 0.3, 0.5) } else { (64.0 / 1024.0, 2.0, 10.0, 0.45, 0.9) };
    let (strength_min, strength_max, limit_min, limit_max) = if hdr {
        (
            (0.4 + slider * min_scale * 1.1f32).max(0.0),
            2.2 + slider * max_scale * 1.8,
            (0.10 + slider * limit_scale * 0.28f32).max(0.06),
            0.6 + slider * limit_scale * 0.6,
        )
    } else {
        (
            (0.4 + slider * min_scale * 1.2f32).max(0.0),
            1.6 + slider * max_scale * 1.8,
            (0.14 + slider * limit_scale * 0.32f32).max(0.1),
            0.5 + slider * limit_scale * 0.6,
        )
    };
    let norm = [1.0 / width as f32, 1.0 / height as f32];
    Config {
        detect_ratio: 2.0 * 1127.0 / 1024.0,
        detect_thres,
        min_contrast_ratio: min_contrast,
        ratio_norm: 1.0 / (max_contrast - min_contrast),
        contrast_boost: 1.0,
        eps: 1.0 / 255.0,
        sharp_start_y: start_y,
        sharp_scale_y: 1.0 / (end_y - start_y),
        sharp_strength_min: strength_min,
        sharp_strength_scale: strength_max - strength_min,
        sharp_limit_min: limit_min,
        sharp_limit_scale: limit_max - limit_min,
        scale: [1.0, 1.0],
        dst_norm: norm,
        src_norm: norm,
        input_viewport: [0, 0, width, height],
        output_viewport: [0, 0, width, height],
        reserved: [0.0; 2],
    }
}

fn source(hdr: bool) -> String {
    let options = format!(
        "#define NIS_SCALER 0\n#define NIS_HDR_MODE {}\n#define NIS_CLAMP_OUTPUT {}\n#define NIS_BLOCK_WIDTH {BLOCK}\n\
         #define NIS_BLOCK_HEIGHT {BLOCK}\n#define NIS_THREAD_GROUP_SIZE {THREADS}\n",
        u8::from(hdr),
        u8::from(!hdr)
    );
    options + &NIS_MAIN.replacen("#include \"NIS_Scaler.h\"", NIS_SCALER, 1)
}

struct Pass {
    views: ID3D12DescriptorHeap,
    cpu: usize,
    gpu: u64,
    step: u32,
    next: AtomicU32,
    root: ID3D12RootSignature,
    pipelines: [OnceLock<Option<ID3D12PipelineState>>; 6],
    copy: Mutex<Option<ID3D12Resource>>,
}

// SAFETY: D3D12 objects are free-threaded.
unsafe impl Send for Pass {}
// SAFETY: as above.
unsafe impl Sync for Pass {}

static PASS: OnceLock<Option<Pass>> = OnceLock::new();

fn pass(device: &ID3D12Device) -> Option<&'static Pass> {
    PASS.get_or_init(|| Pass::new(device).map_err(|e| give_up(format!("its heap or root signature ({e})"))).ok())
        .as_ref()
}

impl Pass {
    fn new(device: &ID3D12Device) -> windows::core::Result<Pass> {
        let kind = D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV;
        let range = |kind, at| D3D12_DESCRIPTOR_RANGE {
            RangeType: kind,
            NumDescriptors: 1,
            BaseShaderRegister: 0,
            RegisterSpace: 0,
            OffsetInDescriptorsFromTableStart: at,
        };
        let ranges = [range(D3D12_DESCRIPTOR_RANGE_TYPE_SRV, 0), range(D3D12_DESCRIPTOR_RANGE_TYPE_UAV, 1)];
        let params = [
            crate::host::root_param_constants(0, CONSTANTS),
            D3D12_ROOT_PARAMETER {
                ParameterType: D3D12_ROOT_PARAMETER_TYPE_DESCRIPTOR_TABLE,
                Anonymous: D3D12_ROOT_PARAMETER_0 {
                    DescriptorTable: D3D12_ROOT_DESCRIPTOR_TABLE {
                        NumDescriptorRanges: ranges.len() as u32,
                        pDescriptorRanges: ranges.as_ptr(),
                    },
                },
                ShaderVisibility: D3D12_SHADER_VISIBILITY_ALL,
            },
        ];
        let sampler = D3D12_STATIC_SAMPLER_DESC {
            Filter: D3D12_FILTER_MIN_MAG_MIP_LINEAR,
            AddressU: D3D12_TEXTURE_ADDRESS_MODE_CLAMP,
            AddressV: D3D12_TEXTURE_ADDRESS_MODE_CLAMP,
            AddressW: D3D12_TEXTURE_ADDRESS_MODE_CLAMP,
            ComparisonFunc: D3D12_COMPARISON_FUNC_NEVER,
            MaxLOD: f32::MAX,
            ShaderRegister: 0,
            RegisterSpace: 0,
            ShaderVisibility: D3D12_SHADER_VISIBILITY_ALL,
            ..Default::default()
        };
        let desc = D3D12_ROOT_SIGNATURE_DESC {
            NumParameters: params.len() as u32,
            pParameters: params.as_ptr(),
            NumStaticSamplers: 1,
            pStaticSamplers: &sampler,
            Flags: D3D12_ROOT_SIGNATURE_FLAG_NONE,
        };
        // SAFETY: live parameters, ranges, sampler, and blob bytes through serialization and creation.
        unsafe {
            let mut blob: Option<windows::Win32::Graphics::Direct3D::ID3DBlob> = None;
            D3D12SerializeRootSignature(&desc, D3D_ROOT_SIGNATURE_VERSION_1, &mut blob, None)?;
            let blob = blob.ok_or_else(windows::core::Error::empty)?;
            let bytes = std::slice::from_raw_parts(blob.GetBufferPointer().cast::<u8>(), blob.GetBufferSize());
            let root: ID3D12RootSignature = device.CreateRootSignature(0, bytes)?;
            let views: ID3D12DescriptorHeap = device.CreateDescriptorHeap(&D3D12_DESCRIPTOR_HEAP_DESC {
                Type: kind,
                NumDescriptors: VIEWS,
                Flags: D3D12_DESCRIPTOR_HEAP_FLAG_SHADER_VISIBLE,
                NodeMask: 0,
            })?;
            Ok(Pass {
                cpu: views.GetCPUDescriptorHandleForHeapStart().ptr,
                gpu: views.GetGPUDescriptorHandleForHeapStart().ptr,
                step: device.GetDescriptorHandleIncrementSize(kind),
                views,
                next: AtomicU32::new(0),
                root,
                pipelines: [const { OnceLock::new() }; 6],
                copy: Mutex::new(None),
            })
        }
    }

    fn pipeline(&self, device: &ID3D12Device, sharpener: Sharpener, hdr: bool) -> Option<&ID3D12PipelineState> {
        self.pipelines[kind(sharpener, hdr)]
            .get_or_init(|| {
                let made = self.make(device, sharpener, hdr);
                made.map_err(|e| {
                    if sharpener != Sharpener::Nis {
                        tracing::warn!("sharpening: {sharpener:?} failed (HDR {hdr}): {e}; falling back to NIS");
                    } else {
                        give_up(format!("its pipeline, HDR {hdr} ({e})"));
                    }
                })
                .ok()
            })
            .as_ref()
    }

    fn make(&self, device: &ID3D12Device, sharpener: Sharpener, hdr: bool) -> windows::core::Result<ID3D12PipelineState> {
        use windows::core::s;
        let source = match sharpener {
            Sharpener::Nis => source(hdr),
            Sharpener::Cas => cas_source(hdr),
            Sharpener::Rcas => rcas_source(hdr),
        };
        let code = crate::host::compile(&source, s!("main"), s!("cs_5_1"))?;
        // SAFETY: live code and root signature through the call.
        unsafe {
            device.CreateComputePipelineState(&D3D12_COMPUTE_PIPELINE_STATE_DESC {
                pRootSignature: std::mem::transmute_copy(&self.root),
                CS: D3D12_SHADER_BYTECODE { pShaderBytecode: code.as_ptr().cast(), BytecodeLength: code.len() },
                ..Default::default()
            })
        }
    }

    fn copy(&self, device: &ID3D12Device, desc: &D3D12_RESOURCE_DESC, hdr: bool, written: bool) -> Option<ID3D12Resource> {
        let mut copy = self.copy.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(c) = copy.as_ref() {
            // SAFETY: live resource.
            let d = unsafe { c.GetDesc() };
            let writable = d.Flags.0 & D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS.0 != 0;
            if (d.Width, d.Height, d.Format) == (desc.Width, desc.Height, desc.Format) && (writable || !written) {
                return Some(c.clone());
            }
        }
        if desc.Dimension != D3D12_RESOURCE_DIMENSION_TEXTURE2D || desc.DepthOrArraySize != 1 || desc.SampleDesc.Count != 1 {
            give_up(format!("the output is no plain 2D texture ({desc:?})"));
            return None;
        }
        if !usable(device, desc.Format) {
            give_up(format!("the output's format {} cannot be sampled and stored by shaders on this host", desc.Format.0));
            return None;
        }
        let made_desc = D3D12_RESOURCE_DESC {
            MipLevels: 1,
            Alignment: 0,
            Layout: D3D12_TEXTURE_LAYOUT_UNKNOWN,
            Flags: if written { D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS } else { D3D12_RESOURCE_FLAG_NONE },
            ..*desc
        };
        let heap = D3D12_HEAP_PROPERTIES { Type: D3D12_HEAP_TYPE_DEFAULT, ..Default::default() };
        let mut made: Option<ID3D12Resource> = None;
        // SAFETY: plain texture creation in COMMON state.
        let result = unsafe {
            device.CreateCommittedResource(
                &heap,
                D3D12_HEAP_FLAG_NONE,
                &made_desc,
                D3D12_RESOURCE_STATE_COMMON,
                None,
                &mut made,
            )
        };
        let made = match (result, made) {
            (Ok(()), Some(t)) => t,
            (result, _) => {
                give_up(format!("a copy of the output ({}x{}, format {}: {result:?})", desc.Width, desc.Height, desc.Format.0));
                return None;
            }
        };
        crate::hostmem::committed(crate::hostmem::Pool::Sharpen, &heap, &made);
        crate::residency::set_resource(device, &made, crate::residency::Priority::Critical);
        MADE.fetch_add(1, Relaxed);
        tracing::info!(
            size = format_args!("{}x{}", desc.Width, desc.Height),
            format = desc.Format.0,
            mode = if hdr { "linear HDR" } else { "SDR" },
            strength = strength(),
            sharpener = ?sharpener(),
            written_directly = written,
            "sharpening: post-upscale sharpener ready; scratch texture created"
        );
        *copy = Some(made.clone());
        Some(made)
    }
}

fn usable(device: &ID3D12Device, format: DXGI_FORMAT) -> bool {
    let mut support = D3D12_FEATURE_DATA_FORMAT_SUPPORT { Format: format, ..Default::default() };
    // SAFETY: plain query into a struct of its size.
    let asked = unsafe {
        device.CheckFeatureSupport(D3D12_FEATURE_FORMAT_SUPPORT, (&raw mut support).cast(), size_of_val(&support) as u32)
    };
    asked.is_ok()
        && support.Support1.0 & D3D12_FORMAT_SUPPORT1_SHADER_SAMPLE.0 != 0
        && support.Support1.0 & D3D12_FORMAT_SUPPORT1_TYPED_UNORDERED_ACCESS_VIEW.0 != 0
        && support.Support2.0 & D3D12_FORMAT_SUPPORT2_UAV_TYPED_STORE.0 != 0
}

struct Chosen {
    pass: &'static Pass,
    pipeline: &'static ID3D12PipelineState,
    sharpener: Sharpener,
    strength: f32,
}

fn chosen(device: &ID3D12Device, hdr: bool) -> Option<Chosen> {
    let strength = strength();
    if strength <= 0.0 || GIVEN_UP.get().is_some() {
        return None;
    }
    let pass = pass(device)?;
    let asked = sharpener();
    let amd = if asked != Sharpener::Nis { pass.pipeline(device, asked, hdr) } else { None };
    let (pipeline, sharpener) = match amd {
        Some(pipeline) => (pipeline, asked),
        None => (pass.pipeline(device, Sharpener::Nis, hdr)?, Sharpener::Nis),
    };
    Some(Chosen { pass, pipeline, sharpener, strength })
}

fn evaluated(hdr: bool) {
    LAST_DLSS.store(crate::frame::current().max(1), Relaxed);
    HDR.store(hdr, Relaxed);
}

/// Scratch texture standing in for the upscaler's output during one evaluation ([`aim`]).
pub(crate) struct Aimed {
    ours: ID3D12Resource,
    back: crate::barriers::Texture,
    desc: D3D12_RESOURCE_DESC,
    chosen: Chosen,
}

impl Aimed {
    pub(crate) fn raw(&self) -> *mut c_void {
        self.ours.as_raw()
    }

    pub(crate) fn let_go(self, list: &HostList) {
        crate::barriers::record_known(&list.list7, &[self.back]);
    }
}

/// Returns our scratch texture for the upscaler to write directly into when direct
/// sharpening is active and the upscaler fills the entire output texture.
pub(crate) fn aim(list: &HostList, output: &ID3D12Resource, upscale: [u32; 2], hdr: bool) -> Option<Aimed> {
    if !direct() {
        return None;
    }
    // SAFETY: live resource.
    let desc = unsafe { output.GetDesc() };
    if !filled(&desc, upscale) {
        return None;
    }
    let host = crate::host::host()?;
    let chosen = chosen(&host.device, hdr)?;
    let ours = chosen.pass.copy(&host.device, &desc, hdr, true)?;
    let [there, back] = crate::barriers::around_foreign_write(ours.as_raw());
    list.keep(&ours);
    crate::barriers::record_known(&list.list7, &[there]);
    Some(Aimed { ours, back, desc, chosen })
}

/// Runs the sharpener from our scratch texture ([`aim`]) straight into `output`.
pub(crate) fn record_aimed(
    list: &HostList,
    state: &mut crate::draw::State,
    aimed: Aimed,
    output: &ID3D12Resource,
    hdr: bool,
) {
    evaluated(hdr);
    let Some(host) = crate::host::host() else { return };
    sharpen(list, state, &host.device, &aimed.chosen, &aimed.desc, &aimed.ours, output, Some(aimed.back), hdr);
}

/// Runs the sharpener after an upscaler evaluation that wrote into `output` directly.
pub(crate) fn record(list: &HostList, state: &mut crate::draw::State, output: *mut c_void, hdr: bool) {
    evaluated(hdr);
    // SAFETY: host output resource is alive through this call.
    let Some(output) = (unsafe { ID3D12Resource::from_raw_borrowed(&output) }) else { return };
    let Some(host) = crate::host::host() else { return };
    let Some(chosen) = chosen(&host.device, hdr) else { return };
    // SAFETY: live resource.
    let desc = unsafe { output.GetDesc() };
    let Some(copy) = chosen.pass.copy(&host.device, &desc, hdr, false) else { return };
    sharpen(list, state, &host.device, &chosen, &desc, &copy, output, None, hdr);
}

#[allow(clippy::too_many_arguments)]
fn sharpen(
    list: &HostList,
    state: &mut crate::draw::State,
    device: &ID3D12Device,
    chosen: &Chosen,
    desc: &D3D12_RESOURCE_DESC,
    copy: &ID3D12Resource,
    output: &ID3D12Resource,
    written: Option<crate::barriers::Texture>,
    hdr: bool,
) {
    let Chosen { pass, pipeline, sharpener, strength } = *chosen;
    let amd = sharpener != Sharpener::Nis;
    let (width, height) = (desc.Width as u32, desc.Height);
    let constants = config(strength, width, height, hdr);
    let mut words = [0u32; CONSTANTS as usize];
    if amd {
        words[0] = first_constant(sharpener, strength).to_bits();
        words[1] = width;
        words[2] = height;
    }
    let slot = pass.next.fetch_add(1, Relaxed) % (VIEWS / 2) * 2;
    let cpu = |at: u32| D3D12_CPU_DESCRIPTOR_HANDLE { ptr: pass.cpu + ((slot + at) * pass.step) as usize };
    let read = D3D12_SHADER_RESOURCE_VIEW_DESC {
        Format: desc.Format,
        ViewDimension: D3D12_SRV_DIMENSION_TEXTURE2D,
        Shader4ComponentMapping: D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING,
        Anonymous: D3D12_SHADER_RESOURCE_VIEW_DESC_0 {
            Texture2D: D3D12_TEX2D_SRV { MostDetailedMip: 0, MipLevels: 1, ..Default::default() },
        },
    };
    let write = D3D12_UNORDERED_ACCESS_VIEW_DESC {
        Format: desc.Format,
        ViewDimension: D3D12_UAV_DIMENSION_TEXTURE2D,
        Anonymous: D3D12_UNORDERED_ACCESS_VIEW_DESC_0 { Texture2D: D3D12_TEX2D_UAV { MipSlice: 0, PlaneSlice: 0 } },
    };
    let location = |texture: &ID3D12Resource| D3D12_TEXTURE_COPY_LOCATION {
        // SAFETY: borrowed pointer the location never releases.
        pResource: unsafe { std::mem::transmute_copy(texture) },
        Type: D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX,
        Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 { SubresourceIndex: 0 },
    };
    crate::cardzones::own(list, "layer: sharpening pass");
    #[cfg(feature = "diagnostics")]
    list.note_op(|| {
        if written.is_some() {
            "sharpening (direct): upscaler wrote scratch texture, sharpened into output".to_owned()
        } else {
            "sharpening: output copied, sharpened back into it".to_owned()
        }
    });
    let l = &list.list;
    // SAFETY: open list, valid heap slots, live resources kept by `list`, valid root signature/PSO.
    unsafe {
        device.CreateShaderResourceView(copy, Some(&read), cpu(0));
        crate::shows::wrote(cpu(0), Some(copy), "as sharpener's view of scratch texture");
        device.CreateUnorderedAccessView(output, None::<&ID3D12Resource>, Some(&write), cpu(1));
        crate::shows::wrote(cpu(1), Some(output), "as sharpener's view of output");
        if let Some(back) = written {
            crate::barriers::record_known(&list.list7, &[back]);
        } else {
            let [output_there, output_back] =
                crate::barriers::around(output, FIRST, LAYOUT_UNORDERED_ACCESS, ACCESS_COPY_SOURCE);
            let [copy_there, copy_back] = crate::barriers::around(copy, FIRST, LAYOUT_COMMON, ACCESS_COPY_DEST);
            crate::barriers::record_known(&list.list7, &[output_there, copy_there]);
            l.CopyTextureRegion(&location(copy), 0, 0, 0, &location(output), None);
            crate::barriers::record_known(&list.list7, &[output_back, copy_back]);
        }
        l.SetDescriptorHeaps(&[Some(pass.views.clone())]);
        l.SetComputeRootSignature(&pass.root);
        l.SetPipelineState(pipeline);
        if amd {
            l.SetComputeRoot32BitConstants(0, CONSTANTS, words.as_ptr().cast(), 0);
            l.SetComputeRootDescriptorTable(1, D3D12_GPU_DESCRIPTOR_HANDLE { ptr: pass.gpu + u64::from(slot * pass.step) });
            l.Dispatch(width.div_ceil(CAS_GROUP), height.div_ceil(CAS_GROUP), 1);
        } else {
            l.SetComputeRoot32BitConstants(0, CONSTANTS, (&raw const constants).cast(), 0);
            l.SetComputeRootDescriptorTable(1, D3D12_GPU_DESCRIPTOR_HANDLE { ptr: pass.gpu + u64::from(slot * pass.step) });
            l.Dispatch(width.div_ceil(BLOCK), height.div_ceil(BLOCK), 1);
        }
    }
    list.keep(copy);
    state.after_foreign(list);
    PASSES.fetch_add(1, Relaxed);
}

pub fn status() -> String {
    if strength() <= 0.0 {
        return xbox_core::i18n::text("status.sharpen_off").to_owned();
    }
    if let Some(why) = GIVEN_UP.get() {
        return xbox_core::i18n::format("status.sharpen_nis_failed", &[why]);
    }
    match crate::dlss::upscaler() {
        crate::dlss::DLSS | crate::dlss::XESS if LAST_DLSS.load(Relaxed) != 0 => {
            let mode = if HDR.load(Relaxed) {
                xbox_core::i18n::text("status.sharpen_mode_hdr")
            } else {
                "SDR"
            };
            match sharpener() {
                Sharpener::Nis => xbox_core::i18n::format("status.sharpen_nis_mode", &[&mode]),
                Sharpener::Cas => format!("AMD CAS ({mode})"),
                Sharpener::Rcas => format!("AMD RCAS ({mode})"),
            }
        }
        crate::dlss::DLSS | crate::dlss::XESS => xbox_core::i18n::text("status.sharpen_nis").to_owned(),
        crate::dlss::FSR => xbox_core::i18n::text("status.sharpen_fsr").to_owned(),
        _ => xbox_core::i18n::text("status.sharpen_title_unsupported").to_owned(),
    }
}

#[cfg(feature = "diagnostics")]
pub(crate) fn report(frames: f64) {
    if LAST_DLSS.load(Relaxed) == 0 {
        return;
    }
    tracing::debug!(
        "  sharpening per frame: {:.2} passes; strength {:.2}; sharpener {:?}; since the start {} textures made{}",
        PASSES.swap(0, Relaxed) as f64 / frames,
        strength(),
        sharpener(),
        MADE.load(Relaxed),
        GIVEN_UP.get().map_or(String::new(), |why| format!("; given up: {why}")),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sharpener_is_asked_by_name_and_its_constant_follows_the_strength() {
        assert_eq!(Sharpener::named("cas"), Sharpener::Cas);
        assert_eq!(Sharpener::named(" CAS "), Sharpener::Cas);
        assert_eq!(Sharpener::named("rcas"), Sharpener::Rcas);
        assert_eq!(Sharpener::named(" RCAS "), Sharpener::Rcas);
        assert_eq!(Sharpener::named("nis"), Sharpener::Nis);
        assert_eq!(Sharpener::named(""), Sharpener::Nis);
        for s in [Sharpener::Nis, Sharpener::Cas, Sharpener::Rcas] {
            assert_eq!(Sharpener::of(s as u8), s);
        }
        assert_eq!(cas_peak(0.0), 0.0);
        assert!((cas_peak(0.5) + 0.1).abs() < 1e-6);
        assert!((cas_peak(1.0) + 0.2).abs() < 1e-6);
        assert_eq!(cas_peak(3.0), cas_peak(1.0));
        assert_eq!(first_constant(Sharpener::Cas, 0.5), cas_peak(0.5));
        assert_eq!(first_constant(Sharpener::Rcas, 0.5), 0.5);
        assert_eq!(first_constant(Sharpener::Rcas, 3.0), 1.0);
        assert_eq!(first_constant(Sharpener::Rcas, -1.0), 0.0);
        let kinds = [Sharpener::Nis, Sharpener::Cas, Sharpener::Rcas].map(|s| [kind(s, false), kind(s, true)]);
        assert_eq!(kinds, [[0, 1], [2, 3], [4, 5]]);
        assert!(cas_source(true).starts_with("#define CAS_HDR 1\n"));
        assert!(cas_source(false).starts_with("#define CAS_HDR 0\n"));
        assert!(rcas_source(true).starts_with("#define RCAS_HDR 1\n"));
        assert!(rcas_source(false).starts_with("#define RCAS_HDR 0\n"));
    }

    #[test]
    fn only_an_output_the_upscaler_fills_is_written_directly() {
        let desc = D3D12_RESOURCE_DESC {
            Dimension: D3D12_RESOURCE_DIMENSION_TEXTURE2D,
            Width: 3840,
            Height: 2160,
            DepthOrArraySize: 1,
            MipLevels: 1,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            ..Default::default()
        };
        assert!(filled(&desc, [3840, 2160]));
        assert!(!filled(&desc, [2560, 1440]));
        assert!(!filled(&desc, [3840, 2159]));
        assert!(!filled(&D3D12_RESOURCE_DESC { MipLevels: 2, ..desc }, [3840, 2160]));
        assert!(!filled(&D3D12_RESOURCE_DESC { DepthOrArraySize: 2, ..desc }, [3840, 2160]));
        assert!(!filled(&D3D12_RESOURCE_DESC { Dimension: D3D12_RESOURCE_DIMENSION_TEXTURE3D, ..desc }, [3840, 2160]));
    }

    #[test]
    fn the_direct_output_is_on_unless_switched_off() {
        assert!(parse_direct(None));
        assert!(parse_direct(Some("1")));
        for off in ["0", "off", " OFF ", "false", "no"] {
            assert!(!parse_direct(Some(off)), "{off}");
        }
    }

    #[test]
    fn cas_and_rcas_compile() {
        use windows::core::s;
        for hdr in [false, true] {
            for (name, source) in [("CAS", cas_source(hdr)), ("RCAS", rcas_source(hdr))] {
                let code = crate::host::compile(&source, s!("main"), s!("cs_5_1"));
                assert!(code.is_ok_and(|c| !c.is_empty()), "{name} HDR {hdr}");
            }
        }
    }
}
