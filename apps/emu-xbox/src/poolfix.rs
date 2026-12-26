//! Boot-time expansion of the title's 48-byte render record pool (GPU slab R3),
//! the material pool slice (GPU slab R3, default 64 MiB), and the 32-byte GPU
//! record pool (GPU slab R4).
//!
//! Configuration:
//! - `XBOX_RECORD_POOL`: unset/`1`/`on`/`auto` -> 40,000 entries (2x stock),
//!   `0`/`off` disables, integer clamps to `20_000..=40_000`.
//! - `XBOX_MATERIAL_POOL_MIB`: unset/`auto`/`on` -> `64` MiB, `0`/`off` disables,
//!   integer clamps to `18..=256` MiB.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use xbox_game::hooks::{Function, RecordPools};

use crate::audio_cmd_ring::SavedPatch;

const R3_EXTRA_BYTES: u64 = 4 * 1024 * 1024;
const R4_EXTRA_BYTES: u64 = 4 * 1024 * 1024;
const SLAB_HEADROOM_BYTES: u64 = 1024 * 1024;

const KIB: u64 = 1024;
const MIB: u64 = 1024 * KIB;
const STOCK_MATERIAL_MIB: u64 = 18;
const DEFAULT_MATERIAL_MIB: u64 = 64;
const MAX_MATERIAL_MIB: u64 = 256;
const SLICE_ALIGNMENT: u64 = 128;
const SLAB_PAGE_BYTES: u64 = 64 * KIB;

const RECORD48_STRIDE: u64 = 48;
const RECORD32_STRIDE: u64 = 32;

const MIN_RECORD_COUNT: u32 = 20_000;
const DEFAULT_RECORD_COUNT: u32 = 40_000;
const MAX_RECORD_COUNT: u32 = 40_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PoolConfig {
    Default,
    Explicit(u32),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct MaterialBudget {
    bytes: u64,
}

impl MaterialBudget {
    pub(crate) const DEFAULT: Self = Self::from_mib(DEFAULT_MATERIAL_MIB);

    const fn from_mib(mib: u64) -> Self {
        let mib = if mib < STOCK_MATERIAL_MIB {
            STOCK_MATERIAL_MIB
        } else if mib > MAX_MATERIAL_MIB {
            MAX_MATERIAL_MIB
        } else {
            mib
        };
        Self { bytes: mib * MIB }
    }

    const fn reservation(self) -> u64 {
        match self.bytes - STOCK_MATERIAL_MIB * MIB {
            0 => 0,
            growth => growth + SLAB_PAGE_BYTES,
        }
    }

    const fn kib(self) -> u32 {
        (self.bytes / KIB) as u32
    }
}

struct At {
    rp: RecordPools,
    base: usize,
    records: Option<PoolConfig>,
    material: Option<MaterialBudget>,
}

static AT: OnceLock<At> = OnceLock::new();
static RECORDS_GROWN: AtomicBool = AtomicBool::new(false);
static MATERIAL_GROWN: AtomicBool = AtomicBool::new(false);
static LOGGED_RECORD32: AtomicBool = AtomicBool::new(false);

static ORIG_GPU_SLABS_INIT: AtomicUsize = AtomicUsize::new(0);
static ORIG_FRAMEHEAP_LAYOUT_INIT: AtomicUsize = AtomicUsize::new(0);
static ORIG_GPUPOOL_COUNT_LOOKUP: AtomicUsize = AtomicUsize::new(0);

fn at() -> &'static At {
    AT.get().expect("poolfix hooks installed before title runs")
}

pub(crate) fn parse_config(value: Option<&str>) -> Result<Option<PoolConfig>, String> {
    let Some(raw) = value else {
        return Ok(Some(PoolConfig::Default));
    };
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(Some(PoolConfig::Default));
    }
    match trimmed.to_ascii_lowercase().as_str() {
        "0" | "off" | "false" | "no" => Ok(None),
        "1" | "on" | "true" | "auto" | "yes" => Ok(Some(PoolConfig::Default)),
        _ => match trimmed.parse::<u32>() {
            Ok(0) => Ok(None),
            Ok(n) => Ok(Some(PoolConfig::Explicit(n.clamp(MIN_RECORD_COUNT, MAX_RECORD_COUNT)))),
            Err(_) => Err(format!("invalid XBOX_RECORD_POOL={raw:?}")),
        },
    }
}

pub(crate) fn parse_material_budget(value: Option<&str>) -> Result<Option<MaterialBudget>, String> {
    let trimmed = value.unwrap_or_default().trim();
    match trimmed.to_ascii_lowercase().as_str() {
        "" | "on" | "true" | "auto" | "yes" => Ok(Some(MaterialBudget::DEFAULT)),
        "0" | "off" | "false" | "no" => Ok(None),
        _ => trimmed
            .parse()
            .map(|mib| Some(MaterialBudget::from_mib(mib)))
            .map_err(|_| format!("invalid XBOX_MATERIAL_POOL_MIB={trimmed:?}")),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct SlabGrowth {
    records: bool,
    material_bytes: u64,
}

impl SlabGrowth {
    fn attempts(records: bool, material: Option<MaterialBudget>) -> impl Iterator<Item = Self> {
        let material_bytes = material.map_or(0, MaterialBudget::reservation);
        let stock = Self { records: false, material_bytes: 0 };
        let without_material = Self { records, material_bytes: 0 };
        [
            (material_bytes != 0).then_some(Self { records, material_bytes }),
            records.then_some(without_material),
            Some(stock),
        ]
        .into_iter()
        .flatten()
    }

    fn sizes(self, stock_r3: u64, stock_r4: u64) -> Option<(u64, u64)> {
        let (record_r3, record_r4) = if self.records {
            (R3_EXTRA_BYTES, R4_EXTRA_BYTES)
        } else {
            (0, 0)
        };
        Some((
            stock_r3.checked_add(record_r3)?.checked_add(self.material_bytes)?,
            stock_r4.checked_add(record_r4)?,
        ))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct R3Layout {
    material_start: u64,
    material_end: u64,
    records_start: u64,
    end: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct R3Slab {
    capacity: u64,
    heap_offset: u64,
    frame_kib: [u32; 2],
}

impl R3Slab {
    fn layout(self, material_kib: u32, records: u32) -> Option<R3Layout> {
        let frame_bytes = |kib: u32| u32::try_from(u64::from(kib) * KIB).ok().map(u64::from);
        let material_bytes = i32::try_from(u64::from(material_kib) * KIB).ok()? as u64;
        let material_start = frame_bytes(self.frame_kib[0])? + 2 * frame_bytes(self.frame_kib[1])?;
        let material_end = material_start + material_bytes;
        let records_start =
            (self.heap_offset + material_end).next_multiple_of(RECORD48_STRIDE) - self.heap_offset;
        let record_bytes = u64::from(records) * RECORD48_STRIDE;
        let end = if records == 0 {
            material_end
        } else {
            (records_start + record_bytes).next_multiple_of(SLICE_ALIGNMENT)
        };
        Some(R3Layout {
            material_start,
            material_end,
            records_start,
            end,
        })
    }

    fn fits(self, material_kib: u32, records: u32) -> bool {
        self.layout(material_kib, records)
            .is_some_and(|layout| layout.end <= self.capacity)
    }

    fn plan(self, stock: Slices, wanted: Slices) -> Slices {
        let records = if self.fits(stock.material_kib, wanted.records) {
            wanted.records
        } else {
            stock.records
        };
        let spare = self
            .layout(stock.material_kib, records)
            .and_then(|layout| self.capacity.checked_sub(layout.end))
            .map_or(0, |bytes| bytes / KIB);
        let wanted_kib = wanted.material_kib.max(stock.material_kib);
        let growth = u64::from(wanted_kib - stock.material_kib).min(spare) as u32;
        let grown = stock.material_kib + growth;
        let material_kib = [grown, grown.saturating_sub(1)]
            .into_iter()
            .find(|&kib| kib > stock.material_kib && self.fits(kib, records));
        Slices {
            material_kib: material_kib.unwrap_or(stock.material_kib),
            records,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Slices {
    material_kib: u32,
    records: u32,
}

fn bounded_target(stock: u32, desired: u32, stride: u64, extra_slab_bytes: u64) -> u32 {
    if stock == 0 {
        return 0;
    }
    let usable = extra_slab_bytes.saturating_sub(SLAB_HEADROOM_BYTES);
    let max_delta = (usable / stride).min(u64::from(u32::MAX)) as u32;
    let budget_cap = stock.saturating_add(max_delta).min(MAX_RECORD_COUNT);
    desired.min(budget_cap).max(stock)
}

fn record48_target_count(stock: u32, cfg: PoolConfig) -> u32 {
    let desired = match cfg {
        PoolConfig::Default => DEFAULT_RECORD_COUNT,
        PoolConfig::Explicit(n) => n,
    };
    bounded_target(stock, desired, RECORD48_STRIDE, R3_EXTRA_BYTES)
}

fn record32_target_count(stock: u32, cfg: PoolConfig) -> u32 {
    let desired = match cfg {
        PoolConfig::Default => DEFAULT_RECORD_COUNT.max(stock.saturating_mul(2)),
        PoolConfig::Explicit(n) => n,
    };
    bounded_target(stock, desired, RECORD32_STRIDE, R4_EXTRA_BYTES)
}

extern "system" fn hook_gpu_slabs_init() -> u64 {
    let t = at();
    let orig: extern "system" fn() -> u64 =
        unsafe { std::mem::transmute(ORIG_GPU_SLABS_INIT.load(Ordering::Acquire)) };
    let r3_ptr = (t.base + t.rp.r3_slab_size) as *mut u64;
    let r4_ptr = (t.base + t.rp.r4_slab_size) as *mut u64;

    let (old_r3, old_r4) = unsafe { (r3_ptr.read_unaligned(), r4_ptr.read_unaligned()) };
    if old_r3 == 0 || old_r4 == 0 {
        return orig();
    }

    let mut ret = 0;
    for growth in SlabGrowth::attempts(t.records.is_some(), t.material) {
        let Some((new_r3, new_r4)) = growth.sizes(old_r3, old_r4) else {
            continue;
        };
        unsafe {
            r3_ptr.write_unaligned(new_r3);
            r4_ptr.write_unaligned(new_r4);
        }
        ret = orig();
        if (ret as u8) != 0 {
            RECORDS_GROWN.store(growth.records, Ordering::Release);
            MATERIAL_GROWN.store(growth.material_bytes != 0, Ordering::Release);
            tracing::info!(
                "poolfix: GPU slabs R3 {} -> {} MiB ({} MiB for materials), R4 {} -> {} MiB",
                old_r3 >> 20,
                new_r3 >> 20,
                growth.material_bytes >> 20,
                old_r4 >> 20,
                new_r4 >> 20
            );
            return ret;
        }
        tracing::warn!(?growth, "poolfix: R3/R4 slab allocation failed");
    }
    ret
}

unsafe fn r3_slab(t: &At, cfg_ptr: usize) -> R3Slab {
    unsafe {
        let global = |rva: usize| ((t.base + rva) as *const u64).read_unaligned();
        R3Slab {
            capacity: global(t.rp.r3_slice_capacity),
            heap_offset: global(t.rp.r3_slice_base).wrapping_sub(global(t.rp.gpu_heap_base)),
            frame_kib: ((cfg_ptr + t.rp.r3_frame_kib_offset) as *const [u32; 2]).read_unaligned(),
        }
    }
}

unsafe fn deepen_slices(t: &At, cfg_ptr: usize) {
    let records_ptr = (cfg_ptr + t.rp.record48_count_offset) as *mut u32;
    let material_ptr = (cfg_ptr + t.rp.material_kib_offset) as *mut u32;
    let (slab, stock) = unsafe {
        let stock = Slices {
            material_kib: material_ptr.read_unaligned(),
            records: records_ptr.read_unaligned(),
        };
        (r3_slab(t, cfg_ptr), stock)
    };
    let records = t.records.filter(|_| RECORDS_GROWN.load(Ordering::Acquire));
    let material = t
        .material
        .filter(|_| MATERIAL_GROWN.load(Ordering::Acquire) && stock.material_kib != 0);
    let wanted = Slices {
        material_kib: material.map_or(stock.material_kib, MaterialBudget::kib),
        records: records.map_or(stock.records, |cfg| record48_target_count(stock.records, cfg)),
    };
    let planned = slab.plan(stock, wanted);
    unsafe {
        records_ptr.write_unaligned(planned.records);
        material_ptr.write_unaligned(planned.material_kib);
    }
    if planned.records < wanted.records || planned.material_kib < wanted.material_kib {
        tracing::warn!(
            ?slab,
            ?wanted,
            ?planned,
            "poolfix: R3 has no room for the wanted slices"
        );
    }
    tracing::info!(
        "poolfix: R3 material slice {} -> {} KiB, 48-byte render record pool {} -> {}, {:?} of {:#x} bytes",
        stock.material_kib,
        planned.material_kib,
        stock.records,
        planned.records,
        slab.layout(planned.material_kib, planned.records),
        slab.capacity
    );
}

extern "system" fn hook_frameheap_layout_init(cfg_ptr: usize, r4_bytes: usize, param_3: i32) {
    let orig: extern "system" fn(usize, usize, i32) =
        unsafe { std::mem::transmute(ORIG_FRAMEHEAP_LAYOUT_INIT.load(Ordering::Acquire)) };
    let grown = RECORDS_GROWN.load(Ordering::Acquire) || MATERIAL_GROWN.load(Ordering::Acquire);
    if grown && cfg_ptr != 0 {
        unsafe { deepen_slices(at(), cfg_ptr) };
    }
    orig(cfg_ptr, r4_bytes, param_3);
}

extern "system" fn hook_gpupool_count_lookup(pool_idx: u32) -> u32 {
    let t = at();
    let orig: extern "system" fn(u32) -> u32 =
        unsafe { std::mem::transmute(ORIG_GPUPOOL_COUNT_LOOKUP.load(Ordering::Acquire)) };
    let stock = orig(pool_idx);
    if pool_idx == t.rp.record32_pool_index
        && RECORDS_GROWN.load(Ordering::Acquire)
        && let Some(cfg) = t.records
    {
        let grown = record32_target_count(stock, cfg);
        if grown > stock && !LOGGED_RECORD32.swap(true, Ordering::AcqRel) {
            let extra_kib = (u64::from(grown - stock) * RECORD32_STRIDE) >> 10;
            tracing::info!(
                "poolfix: 32-byte GPU record pool[{pool_idx}] {stock} -> {grown} (+{extra_kib} KiB in R4)"
            );
        }
        return grown;
    }
    stock
}

pub(crate) fn install(blake3_hex: &str, base: usize) {
    let records = match parse_config(std::env::var("XBOX_RECORD_POOL").ok().as_deref()) {
        Ok(v) => v,
        Err(why) => {
            tracing::warn!("poolfix: {why}; using default");
            Some(PoolConfig::Default)
        }
    };
    let material =
        match parse_material_budget(std::env::var("XBOX_MATERIAL_POOL_MIB").ok().as_deref()) {
            Ok(v) => v,
            Err(why) => {
                tracing::warn!("poolfix: {why}; using default 64 MiB");
                Some(MaterialBudget::DEFAULT)
            }
        };
    if records.is_none() && material.is_none() {
        tracing::info!("poolfix: disabled (record and material pools set off)");
        return;
    }
    let Some(rp) = xbox_game::hooks::hooks(blake3_hex).and_then(|h| h.record_pools) else {
        tracing::debug!("poolfix: no hook table for this build");
        return;
    };
    let detours: [(&str, Function, usize, &AtomicUsize); 3] = [
        (
            "gpu_slabs_init",
            rp.gpu_slabs_init,
            hook_gpu_slabs_init as *const () as usize,
            &ORIG_GPU_SLABS_INIT,
        ),
        (
            "frameheap_layout_init",
            rp.frameheap_layout_init,
            hook_frameheap_layout_init as *const () as usize,
            &ORIG_FRAMEHEAP_LAYOUT_INIT,
        ),
        (
            "gpupool_count_lookup",
            rp.gpupool_count_lookup,
            hook_gpupool_count_lookup as *const () as usize,
            &ORIG_GPUPOOL_COUNT_LOOKUP,
        ),
    ];
    for (name, f, ..) in detours {
        let got = unsafe { std::slice::from_raw_parts((base + f.rva) as *const u8, f.entry.len()) };
        if got != f.entry {
            tracing::warn!(
                "poolfix: title+{:#x} ({name}) bytes do not match this build; left out",
                f.rva
            );
            return;
        }
    }
    let mut saved: Vec<SavedPatch> = Vec::with_capacity(detours.len());
    let _ = AT.set(At {
        rp,
        base,
        records,
        material,
    });
    for (name, f, hook, orig) in detours {
        let addr = base + f.rva;
        let backup = SavedPatch {
            addr,
            orig: f.entry.to_vec(),
        };
        if let Err(err) = unsafe { xbox_loader::detour(addr, f.entry, f.rip_relative, hook, orig) } {
            tracing::warn!("poolfix: {name} detour failed: {err}; rolling back");
            for s in saved.iter().rev() {
                let _ = unsafe { s.restore() };
            }
            return;
        }
        saved.push(backup);
    }
    tracing::info!(
        "poolfix: installed (records={:?}, material_mib={})",
        records,
        material.map_or(0, |m| m.bytes / MIB)
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    const STOCK: Slices = Slices {
        material_kib: 18 * 1024,
        records: 20_000,
    };
    const WANTED: Slices = Slices {
        material_kib: (DEFAULT_MATERIAL_MIB * 1024) as u32,
        records: 40_000,
    };

    fn slab_of(growth: SlabGrowth, heap_offset: u64) -> R3Slab {
        let frame_kib = [4096, 12_416];
        let stock = R3Slab {
            capacity: 0,
            heap_offset,
            frame_kib,
        }
        .layout(STOCK.material_kib, STOCK.records)
        .unwrap();
        let (capacity, _) = growth
            .sizes(stock.end.next_multiple_of(SLAB_PAGE_BYTES), MIB)
            .unwrap();
        R3Slab {
            capacity,
            heap_offset,
            frame_kib,
        }
    }

    #[test]
    fn env_config_parses_default_disable_and_clamped_explicit() {
        assert_eq!(parse_config(None), Ok(Some(PoolConfig::Default)));
        assert_eq!(parse_config(Some("0")), Ok(None));
        assert_eq!(parse_config(Some("off")), Ok(None));
        assert_eq!(
            parse_config(Some("32000")),
            Ok(Some(PoolConfig::Explicit(32_000)))
        );
        assert_eq!(
            parse_config(Some("999999")),
            Ok(Some(PoolConfig::Explicit(MAX_RECORD_COUNT)))
        );
        assert!(parse_config(Some("bogus")).is_err());

        assert_eq!(
            parse_material_budget(None),
            Ok(Some(MaterialBudget::DEFAULT))
        );
        assert_eq!(parse_material_budget(Some("off")), Ok(None));
        assert_eq!(
            parse_material_budget(Some("96")),
            Ok(Some(MaterialBudget::from_mib(96)))
        );
        assert_eq!(
            parse_material_budget(Some("1")),
            Ok(Some(MaterialBudget::from_mib(STOCK_MATERIAL_MIB)))
        );
        assert_eq!(
            parse_material_budget(Some("4096")),
            Ok(Some(MaterialBudget::from_mib(MAX_MATERIAL_MIB)))
        );
    }

    #[test]
    fn targets_respect_u16_sentinel_and_slab_budgets() {
        assert!(MAX_RECORD_COUNT < u32::from(u16::MAX));
        assert!(MAX_RECORD_COUNT < 0x1_FFFF);
        assert!(u64::from(MAX_RECORD_COUNT) * RECORD48_STRIDE < 0x60_0000);
        assert_eq!(record48_target_count(0, PoolConfig::Default), 0);
        assert_eq!(record48_target_count(20_000, PoolConfig::Default), 40_000);
        assert_eq!(record32_target_count(20_000, PoolConfig::Default), 40_000);
    }

    #[test]
    fn material_64_mib_and_records_fit_without_overlap() {
        let growth = SlabGrowth {
            records: true,
            material_bytes: MaterialBudget::DEFAULT.reservation(),
        };
        for heap_offset in (0..48).map(|page| page * SLAB_PAGE_BYTES) {
            let slab = slab_of(growth, heap_offset);
            assert_eq!(slab.plan(STOCK, WANTED), WANTED);
            let layout = slab.layout(WANTED.material_kib, WANTED.records).unwrap();
            assert_eq!(layout.material_end - layout.material_start, 64 * MIB);
            assert!(layout.records_start >= layout.material_end);
            assert_eq!((heap_offset + layout.records_start) % RECORD48_STRIDE, 0);
            assert!(layout.end <= slab.capacity);
        }
    }
}
