//! Dual-ended bitmap allocator for the title's material constant/view pool
//! (`0x00f_9f00`). Places 256-byte-aligned constant blocks bottom-up and
//! 16-byte-aligned view tables top-down so long-lived small view tables do not
//! fragment constant buffer runs.

use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering};

const RETAIL_BLAKE3: &str = "b99f876b74d4a77f03af5f878223b27bd647b5c35a79d5decd9f716504239e93";

const SLAB_BITMAP_ALLOC: usize = 0x00f_9f00;
const ENTRY_BYTES: [u8; 24] = [
    0x41, 0x57, 0x41, 0x56, 0x41, 0x54, 0x56, 0x57, 0x55, 0x53, 0x44, 0x8B,
    0x0D, 0x6B, 0x42, 0x51, 0x07, 0x48, 0x83, 0xC2, 0x0F, 0x48, 0xC1, 0xEA,
];

const VIEW_TABLE_REBUILD_RETURN: usize = 0x249_a8fc;
const VIEW_TABLE_SET_RETURN: usize = 0x4f6_6a6a;

const SLAB_BASE: usize = 0x760_e158;
const SLAB_CURSOR: usize = 0x760_e168;
const SLAB_BITMAP_PTR: usize = 0x760_e170;
const SLAB_BITMAP_WORDS: usize = 0x760_e178;
const SLAB_TOTAL_BITS: usize = 0x760_e17c;

const CONSTANT_ZONE_EIGHTHS: u32 = 3;
const CONSTANT_SEARCH_WORDS: u32 = 2048;
const RESCANS_AFTER_A_MISS: u32 = 3;
const PACKED_RUNS_PER_SWEEP: u32 = 64;

static BASE: AtomicUsize = AtomicUsize::new(0);
static PACKED: PackedCursor = PackedCursor::new();

struct PackedCursor {
    lowest: AtomicU32,
    searches: AtomicU32,
}

impl PackedCursor {
    const fn new() -> Self {
        Self {
            lowest: AtomicU32::new(0),
            searches: AtomicU32::new(0),
        }
    }

    fn highest_run(&self, bitmap: &[AtomicU32], total: u32, units: u32) -> Option<u32> {
        let sweep = self
            .searches
            .fetch_add(1, Ordering::Relaxed)
            .is_multiple_of(PACKED_RUNS_PER_SWEEP);
        let below = if sweep {
            total
        } else {
            self.lowest.load(Ordering::Relaxed).min(total)
        };
        let start = highest_run(bitmap, below, units, Starts::ANY)
            .or_else(|| highest_run(bitmap, total, units, Starts::ANY))?;
        self.lowest.store(start, Ordering::Relaxed);
        Some(start)
    }
}

#[derive(Clone, Copy)]
struct Starts {
    first: u32,
    between: u32,
}

impl Starts {
    const ANY: Self = Self {
        first: 0,
        between: 1,
    };

    fn of_constant_views(base: u64) -> Self {
        Self {
            first: (base as u32 >> 4).wrapping_neg() & 15,
            between: 16,
        }
    }

    fn highest_up_to(self, start: u32) -> Option<u32> {
        let past = start.checked_sub(self.first)?;
        Some(start - (past & (self.between - 1)))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MaterialUse {
    Constants,
    ViewTable,
}

fn word_mask(start: u32, end: u32) -> u32 {
    let n = (end - start).min(32 - (start & 31));
    (u32::MAX >> (32 - n)) << (start & 31)
}

fn claim_run(bitmap: &[AtomicU32], start: u32, end: u32) -> bool {
    let mut bit = start;
    while bit < end {
        let mask = word_mask(bit, end);
        let word = &bitmap[(bit / 32) as usize];
        if word
            .fetch_update(Ordering::SeqCst, Ordering::Acquire, |old| {
                (old & mask == mask).then_some(old & !mask)
            })
            .is_err()
        {
            release_run(bitmap, start, bit);
            return false;
        }
        bit = (bit & !31) + 32;
    }
    true
}

fn release_run(bitmap: &[AtomicU32], start: u32, end: u32) {
    let mut bit = start;
    while bit < end {
        bitmap[(bit / 32) as usize].fetch_or(word_mask(bit, end), Ordering::SeqCst);
        bit = (bit & !31) + 32;
    }
}

fn constant_zone(total: u32) -> u32 {
    (total / 8 * CONSTANT_ZONE_EIGHTHS)
        .next_multiple_of(32)
        .min(total & !31)
}

fn highest_taken(bitmap: &[AtomicU32], start: u32, end: u32) -> Option<u32> {
    let mut top = end;
    while top > start {
        let word = (top - 1) & !31;
        let from = word.max(start);
        let taken = !bitmap[(word / 32) as usize].load(Ordering::Acquire) & word_mask(from, top);
        if taken != 0 {
            return Some(word + 31 - taken.leading_zeros());
        }
        top = from;
    }
    None
}

fn free_run_end(bitmap: &[AtomicU32], below: u32) -> u32 {
    let mut top = below;
    while top > 0 {
        let word = (top - 1) & !31;
        let free = bitmap[(word / 32) as usize].load(Ordering::Relaxed) & word_mask(word, top);
        if free != 0 {
            return word + 32 - free.leading_zeros();
        }
        top = word;
    }
    0
}

fn highest_run(bitmap: &[AtomicU32], below: u32, units: u32, starts: Starts) -> Option<u32> {
    let mut end = free_run_end(bitmap, below);
    while end >= units {
        let start = starts.highest_up_to(end - units)?;
        match highest_taken(bitmap, start, start + units) {
            None => return Some(start),
            Some(taken) => end = free_run_end(bitmap, taken),
        }
    }
    None
}

fn aligned_run(
    bitmap: &[AtomicU32],
    zone: u32,
    base: u64,
    from: u32,
    units: u32,
) -> Result<u32, u32> {
    let words = zone / 32;
    let aligned = 0x0001_0001 << Starts::of_constant_views(base).first;
    let from = if from < zone { from } else { 0 };
    let mut starts = aligned & (u32::MAX << (from & 31));
    let mut word = from / 32;
    for _ in 0..=words.min(CONSTANT_SEARCH_WORDS) {
        if word == words {
            word = 0;
        }
        starts &= bitmap[word as usize].load(Ordering::Relaxed);
        while starts != 0 {
            let start = word * 32 + starts.trailing_zeros();
            if start + units <= zone && highest_taken(bitmap, start, start + units).is_none() {
                return Ok(start);
            }
            starts &= starts - 1;
        }
        starts = aligned;
        word += 1;
    }
    Err(word * 32)
}

fn reserve_run(
    bitmap: &[AtomicU32],
    total: u32,
    base: u64,
    cursor: &AtomicU32,
    packed: &PackedCursor,
    units: u32,
    wanted: MaterialUse,
) -> Option<u32> {
    if base & 15 != 0 || units == 0 || units > total {
        return None;
    }
    let zone = constant_zone(total);
    while wanted == MaterialUse::Constants && units <= zone {
        let from = cursor.load(Ordering::Acquire);
        let found = aligned_run(bitmap, zone, base, from, units);
        let next = found.map_or_else(|searched| searched, |start| start + units);
        if cursor
            .compare_exchange(from, next, Ordering::SeqCst, Ordering::Relaxed)
            .is_ok()
        {
            match found {
                Err(_) => break,
                Ok(start) if claim_run(bitmap, start, start + units) => return Some(start),
                Ok(_) => {}
            }
        }
    }
    let mut misses = 0;
    loop {
        let aligned = match wanted {
            MaterialUse::Constants => {
                highest_run(bitmap, total, units, Starts::of_constant_views(base))
            }
            MaterialUse::ViewTable => None,
        };
        match aligned.or_else(|| packed.highest_run(bitmap, total, units)) {
            Some(start) if claim_run(bitmap, start, start + units) => return Some(start),
            Some(_) => {}
            None if misses < RESCANS_AFTER_A_MISS => {
                misses += 1;
                std::hint::spin_loop();
            }
            None => return None,
        }
    }
}

fn bitmap_words(total: u32, words: u32, ptr: usize) -> Option<usize> {
    let len = total.div_ceil(32);
    (total > 0 && len <= words && ptr != 0 && ptr.is_multiple_of(4)).then_some(len as usize)
}

#[cold]
fn stop_exhausted() -> ! {
    tracing::error!("material_pool: allocation exhausted; stopping");
    std::process::abort()
}

#[unsafe(naked)]
unsafe extern "win64" fn slab_bitmap_alloc(out: u64, bytes: u64) {
    core::arch::naked_asm!("mov r8, [rsp]", "jmp {alloc}", alloc = sym slab_bitmap_alloc_for)
}

unsafe extern "win64" fn slab_bitmap_alloc_for(out: u64, bytes: u64, returns_to: usize) {
    let image = BASE.load(Ordering::Acquire);
    let wanted = if returns_to == image + VIEW_TABLE_REBUILD_RETURN
        || returns_to == image + VIEW_TABLE_SET_RETURN
    {
        MaterialUse::ViewTable
    } else {
        MaterialUse::Constants
    };
    unsafe {
        let total_bits = ((image + SLAB_TOTAL_BITS) as *const i32).read_volatile();
        let base = ((image + SLAB_BASE) as *const u64).read_volatile();
        let total = total_bits.max(0) as u32;
        let capacity = u64::from(total) * 16;
        if bytes > capacity {
            stop_exhausted();
        }
        let units = bytes.div_ceil(16) as u32;
        let cursor = &*((image + SLAB_CURSOR) as *const AtomicU32);
        let start = if units == 0 {
            loop {
                let old = cursor.load(Ordering::Relaxed);
                let next = if (old as i32) < total_bits { old } else { 0 };
                if cursor
                    .compare_exchange(old, next, Ordering::SeqCst, Ordering::Relaxed)
                    .is_ok()
                {
                    break old as i32;
                }
            }
        } else {
            let words = ((image + SLAB_BITMAP_WORDS) as *const u32).read_volatile();
            let ptr = ((image + SLAB_BITMAP_PTR) as *const usize).read_volatile();
            let Some(len) = bitmap_words(total, words, ptr) else {
                stop_exhausted();
            };
            let bitmap = std::slice::from_raw_parts(ptr as *const AtomicU32, len);
            let Some(start) = reserve_run(bitmap, total, base, cursor, &PACKED, units, wanted)
            else {
                stop_exhausted();
            };
            start as i32
        };
        let block = base.wrapping_add(((start as i64) << 4) as u64);
        (out as *mut u64).write_unaligned(block);
        ((out + 8) as *mut u64).write_unaligned(0);
    }
}

pub(crate) fn install(hash: &str, base: usize) {
    if !hash.eq_ignore_ascii_case(RETAIL_BLAKE3) {
        return;
    }
    if std::env::var("XBOX_MATERIAL_POOL_DUAL")
        .ok()
        .is_some_and(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "0" | "off" | "false" | "no"))
    {
        tracing::info!("material_pool: dual-ended allocator disabled (XBOX_MATERIAL_POOL_DUAL=off)");
        return;
    }
    let target = base + SLAB_BITMAP_ALLOC;
    let found = unsafe { std::slice::from_raw_parts(target as *const u8, ENTRY_BYTES.len()) };
    if found != ENTRY_BYTES {
        tracing::warn!("material_pool: slab_bitmap_alloc bytes differ; skipped");
        return;
    }
    BASE.store(base, Ordering::Release);
    const REPLACE_LEN: usize = 10; // push r15..rbx (instruction-boundary clean, <= 19 bytes)
    match unsafe {
        xbox_loader::replace(target, &ENTRY_BYTES[..REPLACE_LEN], slab_bitmap_alloc as *const () as usize)
    } {
        Ok(()) => tracing::info!("material_pool: dual-ended allocator installed at title+{SLAB_BITMAP_ALLOC:#x}"),
        Err(err) => tracing::warn!("material_pool: replace failed: {err}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Pool {
        bitmap: Vec<AtomicU32>,
        total: u32,
        cursor: AtomicU32,
        packed: PackedCursor,
    }

    impl Pool {
        fn new(total: u32) -> Self {
            Self {
                bitmap: (0..total.div_ceil(32))
                    .map(|_| AtomicU32::new(u32::MAX))
                    .collect(),
                total,
                cursor: AtomicU32::new(0),
                packed: PackedCursor::new(),
            }
        }

        fn take(&self, base: u64, units: u32, wanted: MaterialUse) -> Option<u32> {
            reserve_run(&self.bitmap, self.total, base, &self.cursor, &self.packed, units, wanted)
        }
    }

    #[test]
    fn constants_fill_aligned_bottom_up_and_tables_pack_top_down() {
        let pool = Pool::new(1024 - 3);
        let base = 0x5000_0010;
        let constants: Vec<_> = (0..3)
            .map(|_| pool.take(base, 17, MaterialUse::Constants))
            .collect();
        assert_eq!(constants, [Some(15), Some(47), Some(79)]);
        let tables: Vec<_> = [1, 4, 3]
            .map(|u| pool.take(base, u, MaterialUse::ViewTable))
            .into();
        assert_eq!(tables, [Some(1020), Some(1016), Some(1013)]);
        assert_eq!(pool.take(base + 1, 1, MaterialUse::ViewTable), None);
        assert_eq!(pool.take(base, 1022, MaterialUse::Constants), None);
        assert_eq!(pool.take(base, 0, MaterialUse::Constants), None);
    }

    #[test]
    fn release_allows_reuse_of_aligned_runs() {
        let pool = Pool::new(256);
        let a = pool.take(0, 16, MaterialUse::Constants).unwrap();
        assert_eq!(a, 0);
        release_run(&pool.bitmap, a, a + 16);
        // Roving cursor advances past the just-released run first.
        let b = pool.take(0, 16, MaterialUse::Constants).unwrap();
        assert_eq!(b, 16);
        // Wait until the constant zone fills/wraps and verify slot 0 is reusable.
        let mut reused_zero = false;
        for _ in 0..8 {
            if pool.take(0, 16, MaterialUse::Constants) == Some(0) {
                reused_zero = true;
                break;
            }
        }
        assert!(reused_zero);
    }
}
