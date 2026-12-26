//! 256-byte-aligned slab sub-allocator for small (`<= 48 KiB`) persistently
//! CPU-mapped `CUSTOM WRITE_BACK L0` and `GPU_UPLOAD` title-memory buffers.
//!
//! Without this, every 1.5 KiB `bufobj` or non-readback `taken` copy rounds up
//! to `64 KiB` (`CreatePlacedResource` alignment) — wasting up to 42× memory
//! and creating thousands of D3D12 resource objects. Each 4 MiB committed slab
//! serves up to ~16k 256-byte slices from one `ID3D12Resource`, returning freed
//! slices to a coalescing free-list on `Drop`.
//!
//! Controlled by `XBOX_DIRECT_SLAB` (default ON on AMD UMA hosts; `0` disables).

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

use windows::Win32::Graphics::Direct3D12::ID3D12Resource;

pub(crate) const SLAB_BYTES: u64 = 4 << 20; // 4 MiB
pub(crate) const MAX_ALLOC: u64 = 48 << 10; // 48 KiB
pub(crate) const ALIGN: u64 = 256;

/// Pure coalescing free-list over `[0, total_size)`.
struct FreeList {
    ranges: Vec<(u64, u64)>, // sorted by start offset, non-overlapping
}

impl FreeList {
    fn new(total_size: u64) -> Self {
        Self {
            ranges: vec![(0, total_size)],
        }
    }

    fn alloc(&mut self, size: u64) -> Option<u64> {
        let idx = self.ranges.iter().position(|&(_, len)| len >= size)?;
        let (off, len) = self.ranges[idx];
        if len == size {
            self.ranges.remove(idx);
        } else {
            self.ranges[idx] = (off + size, len - size);
        }
        Some(off)
    }

    fn free(&mut self, off: u64, size: u64) {
        if size == 0 {
            return;
        }
        let end = off + size;
        let pos = self.ranges.partition_point(|&(o, _)| o < off);
        let merge_prev = pos > 0 && self.ranges[pos - 1].0 + self.ranges[pos - 1].1 == off;
        let merge_next = pos < self.ranges.len() && end == self.ranges[pos].0;
        match (merge_prev, merge_next) {
            (true, true) => {
                let next_len = self.ranges.remove(pos).1;
                self.ranges[pos - 1].1 += size + next_len;
            }
            (true, false) => {
                self.ranges[pos - 1].1 += size;
            }
            (false, true) => {
                self.ranges[pos].0 = off;
                self.ranges[pos].1 += size;
            }
            (false, false) => {
                self.ranges.insert(pos, (off, size));
            }
        }
    }
}

pub(crate) struct Slab {
    resource: ID3D12Resource,
    base_ptr: usize,
    base_gpu: u64,
    free: Mutex<FreeList>,
}

// SAFETY: `resource` stays alive for the lifetime of every `Arc<Slab>` / `Slice`,
// and disjoint 256-byte ranges inside the persistently mapped buffer are owned
// exclusively by their corresponding `Slice`.
unsafe impl Send for Slab {}
unsafe impl Sync for Slab {}

/// Owned 256-byte-aligned sub-allocation inside a 4 MiB committed `Slab`.
pub(crate) struct Slice {
    slab: Arc<Slab>,
    pub(crate) offset: u64,
    pub(crate) size: u64,
    pub(crate) data: *mut u8,
    pub(crate) gpu: u64,
}

// SAFETY: `Slice` exclusively owns `[offset, offset + size)` inside `slab`.
unsafe impl Send for Slice {}
unsafe impl Sync for Slice {}

impl Slice {
    pub(crate) fn resource(&self) -> &ID3D12Resource {
        &self.slab.resource
    }
}

impl Drop for Slice {
    fn drop(&mut self) {
        self.slab
            .free
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .free(self.offset, self.size);
    }
}

static WB_SLABS: Mutex<Vec<Arc<Slab>>> = Mutex::new(Vec::new());
static UPLOAD_SLABS: Mutex<Vec<Arc<Slab>>> = Mutex::new(Vec::new());
static RECLAIMED_SLABS: AtomicU64 = AtomicU64::new(0);
static RECLAIMED_BYTES: AtomicU64 = AtomicU64::new(0);

pub(crate) fn reclaimed_stats() -> (u64, u64) {
    (
        RECLAIMED_SLABS.load(Ordering::Relaxed),
        RECLAIMED_BYTES.load(Ordering::Relaxed),
    )
}

fn trim_pool(pool: &Mutex<Vec<Arc<Slab>>>) -> Vec<Arc<Slab>> {
    let mut slabs = pool.lock().unwrap_or_else(|e| e.into_inner());
    let mut kept_empty = false;
    let mut removed = Vec::new();
    let mut i = 0;
    while i < slabs.len() {
        // Under `pool.lock()`, no new `Slice` can be cloned from `slabs[i]`,
        // so `strong_count == 1` proves zero live slices remain.
        if Arc::strong_count(&slabs[i]) == 1 {
            if !kept_empty {
                kept_empty = true;
                i += 1;
            } else {
                removed.push(slabs.swap_remove(i));
            }
        } else {
            i += 1;
        }
    }
    removed
}

/// Reclaims empty 4 MiB slabs beyond one warm spare per pool, retiring their
/// backing D3D12 resources after in-flight GPU work finishes.
pub(crate) fn trim() -> (usize, u64) {
    let mut removed = trim_pool(&WB_SLABS);
    removed.extend(trim_pool(&UPLOAD_SLABS));
    let count = removed.len();
    let bytes = count as u64 * SLAB_BYTES;
    if count > 0 {
        RECLAIMED_SLABS.fetch_add(count as u64, Ordering::Relaxed);
        RECLAIMED_BYTES.fetch_add(bytes, Ordering::Relaxed);
        for slab in removed {
            crate::host::retire_release(SLAB_BYTES as usize, slab);
        }
    }
    (count, bytes)
}

/// Whether 256-byte slab packing for small direct-mapped buffers is enabled.
#[inline]
pub(crate) fn enabled() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        let env = std::env::var("XBOX_DIRECT_SLAB").ok();
        let on = match env.as_deref().map(str::trim) {
            Some("0" | "off" | "false" | "no") => false,
            Some("1" | "on" | "true" | "yes") => true,
            _ => crate::host::host().is_some_and(|h| h.is_uma()),
        };
        if on {
            tracing::info!("directslab: 256B slab packing ON for <= 48 KiB WB L0 / GPU_UPLOAD copies (XBOX_DIRECT_SLAB)");
        }
        on
    })
}

fn alloc_from(
    pool: &Mutex<Vec<Arc<Slab>>>,
    len: u64,
    make_slab: impl FnOnce(u64) -> Option<(ID3D12Resource, *mut u8)>,
) -> Option<Slice> {
    if !enabled() || len == 0 || len > MAX_ALLOC {
        return None;
    }
    let aligned = len.next_multiple_of(ALIGN);
    if aligned > MAX_ALLOC {
        return None;
    }
    let slabs = pool.lock().unwrap_or_else(|e| e.into_inner());
    for slab in slabs.iter() {
        let off = slab
            .free
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .alloc(aligned);
        if let Some(offset) = off {
            return Some(Slice {
                slab: slab.clone(),
                offset,
                size: aligned,
                // SAFETY: `offset + aligned <= SLAB_BYTES` and range is exclusively owned.
                data: unsafe { (slab.base_ptr as *mut u8).add(offset as usize) },
                gpu: slab.base_gpu + offset,
            });
        }
    }
    drop(slabs);
    let (resource, ptr) = make_slab(SLAB_BYTES)?;
    if ptr.is_null() {
        return None;
    }
    // SAFETY: live committed buffer resource.
    let base_gpu = unsafe { resource.GetGPUVirtualAddress() };
    let mut free = FreeList::new(SLAB_BYTES);
    let offset = free.alloc(aligned)?;
    let slab = Arc::new(Slab {
        resource,
        base_ptr: ptr as usize,
        base_gpu,
        free: Mutex::new(free),
    });
    let slice = Slice {
        slab: slab.clone(),
        offset,
        size: aligned,
        // SAFETY: `offset + aligned <= SLAB_BYTES` inside the newly mapped slab.
        data: unsafe { ptr.add(offset as usize) },
        gpu: base_gpu + offset,
    };
    pool.lock().unwrap_or_else(|e| e.into_inner()).push(slab);
    Some(slice)
}

pub(crate) fn alloc_wb_l0(len: u64, make_slab: impl FnOnce(u64) -> Option<(ID3D12Resource, *mut u8)>) -> Option<Slice> {
    alloc_from(&WB_SLABS, len, make_slab)
}

pub(crate) fn alloc_gpu_upload(len: u64, make_slab: impl FnOnce(u64) -> Option<(ID3D12Resource, *mut u8)>) -> Option<Slice> {
    alloc_from(&UPLOAD_SLABS, len, make_slab)
}

#[cfg(test)]
mod tests {
    use super::{ALIGN, Arc, FreeList, MAX_ALLOC, Mutex, SLAB_BYTES};

    #[test]
    fn freelist_aligns_reuses_and_coalesces() {
        let mut fl = FreeList::new(1024);
        assert_eq!(fl.alloc(256), Some(0));
        assert_eq!(fl.alloc(512), Some(256));
        assert_eq!(fl.alloc(256), Some(768));
        assert_eq!(fl.alloc(256), None);
        fl.free(256, 512);
        fl.free(0, 256);
        fl.free(768, 256);
        // Fully coalesced back into one contiguous 1024-byte block.
        assert_eq!(fl.ranges, vec![(0, 1024)]);
        assert_eq!(fl.alloc(1024), Some(0));
        assert_eq!(SLAB_BYTES % ALIGN, 0);
        assert!(MAX_ALLOC < SLAB_BYTES);
    }

    #[test]
    fn trim_selects_surplus_empty_slabs_and_keeps_one() {
        // Pure Arc strong_count check matching `trim_pool` semantics.
        let pool: Mutex<Vec<Arc<u32>>> = Mutex::new(vec![Arc::new(1), Arc::new(2), Arc::new(3)]);
        let live_ref = pool.lock().unwrap()[1].clone();
        let mut kept_empty = false;
        let mut removed = Vec::new();
        {
            let mut slabs = pool.lock().unwrap();
            let mut i = 0;
            while i < slabs.len() {
                if Arc::strong_count(&slabs[i]) == 1 {
                    if !kept_empty {
                        kept_empty = true;
                        i += 1;
                    } else {
                        removed.push(slabs.swap_remove(i));
                    }
                } else {
                    i += 1;
                }
            }
        }
        assert_eq!(removed.len(), 1);
        assert_eq!(*removed[0], 3);
        assert_eq!(pool.lock().unwrap().len(), 2);
        drop(live_ref);
    }
}
