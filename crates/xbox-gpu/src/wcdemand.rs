//! The title's write-combined heap, committed as it is used.
//!
//! The title commits the whole heap at start (`xmem_init_memtype_heaps`,
//! the console's size for it) and its allocator hands out ranges of it;
//! an allocation that finds no room stops the title at a break. The
//! allocator keeps its books beside the heap, not in it, and takes and
//! frees through two entries of its class (`xmem_extheap_alloc_vfn`,
//! `xmem_extheap_free_vfn`).
//! Nothing of the title's needs a byte of the heap
//! outside a live allocation, and none relies on an allocation's memory
//! being cleared.
//!
//! So the heap is only reserved here ([`on_demand`], asked by
//! `XMemVirtualAlloc`), at a size no quality option reaches, and the two
//! entries are detoured: an allocation's pages are committed when the
//! allocator hands it out ([`allocated`]), and when it is freed the pages
//! no neighbour shares are given back ([`freeing`]). The process then
//! holds what the title has allocated, not the console's worst case.
//!
//! The pages are given back before the allocator hears of the free: until
//! then no other allocation can be handed their range, and one handed a
//! neighbouring range meanwhile commits its own pages again before its
//! caller has the address.
//!
//! On the console a freed range stays readable. A read or write of the
//! heap outside a live allocation (the title's after a free, or one of
//! ours of a buffer just released) faults here; the handler commits the
//! page and has the instruction run again, and the count is in the memory
//! line ([`figures`]).

use std::collections::BTreeMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering::Relaxed};

use windows_sys::Win32::System::Memory::{MEM_COMMIT, MEM_DECOMMIT, VirtualAlloc, VirtualFree};

/// The host's page.
const PAGE: usize = 4096;

/// The title's allocator object for the heap, 0 until [`arm`].
static ALLOCATOR: AtomicUsize = AtomicUsize::new(0);
/// The heap's reservation and the protection its pages are committed with,
/// zeros until [`reserved`].
static RANGE: [AtomicUsize; 2] = [const { AtomicUsize::new(0) }; 2];
static PROTECT: AtomicUsize = AtomicUsize::new(0);
/// Live allocations by address: `(length, bytes_decommitted_early_for_uma)`.
static LIVE: Mutex<BTreeMap<usize, (usize, usize)>> = Mutex::new(BTreeMap::new());
/// Total bytes currently decommitted early on UMA (`decommit_owned` minus
/// `ensure_committed` and `freeing`), for `hostmem::summary_info`.
static UMA_DECOMMITTED: AtomicU64 = AtomicU64::new(0);
/// Bytes committed now and at most, pages committed by the handler, and
/// commits the host refused; then, since [`figures`] last took them, the
/// commits of [`allocated`], nanoseconds in them, the decommits of
/// [`freeing`] and nanoseconds in them (each under the live allocations'
/// lock, in every build).
static COUNTS: [AtomicU64; 8] = [const { AtomicU64::new(0) }; 8];
const COMMITS: usize = 4;
const COMMIT_NS: usize = 5;
const DECOMMITS: usize = 6;
const DECOMMIT_NS: usize = 7;
/// Frames presented when [`figures`] last took the per-frame counts.
static FIGURES_FRAME: AtomicU64 = AtomicU64::new(0);

/// Total commit calls the host refused (`COUNTS[3]`), non-destructive.
pub(crate) fn refused_commits() -> u64 {
    COUNTS[3].load(Relaxed)
}

/// The detours on the allocator's entries are in place for the allocator
/// object at `allocator`: from now on the heap's reservation is not
/// committed. Call before the title runs.
pub fn arm(allocator: usize) {
    ALLOCATOR.store(allocator, Relaxed);
}

/// Whether a reservation with these arguments of `XMemVirtualAlloc` is the
/// heap's and is to be made without its commit.
pub fn on_demand(kind: u32, flags: u64, protect: u32) -> bool {
    ALLOCATOR.load(Relaxed) != 0 && crate::regions::is_wc_heap(kind, flags, protect)
}

/// The heap was reserved at `[base, base + len)`, its pages to be
/// committed with the host protection `protect`.
pub fn reserved(base: usize, len: usize, protect: u32) {
    PROTECT.store(protect as usize, Relaxed);
    RANGE[1].store(base + len, Relaxed);
    RANGE[0].store(base, Relaxed);
    install();
}

fn in_range(at: usize) -> bool {
    let base = RANGE[0].load(Relaxed);
    base != 0 && base <= at && at < RANGE[1].load(Relaxed)
}

fn live() -> std::sync::MutexGuard<'static, BTreeMap<usize, (usize, usize)>> {
    LIVE.lock().unwrap_or_else(|e| e.into_inner())
}

fn uma_decommit_enabled() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    let allowed = *ON.get_or_init(|| {
        std::env::var("XBOX_UMA_DECOMMIT_WCHEAP")
            .ok()
            .and_then(|v| match v.trim() {
                "0" | "false" | "off" => Some(false),
                "1" | "true" | "on" => Some(true),
                _ => None,
            })
            .unwrap_or(true)
    });
    if !allowed {
        return false;
    }
    let is_uma = crate::host::host().is_some_and(|h| h.is_uma());
    let low_ram_preset = crate::cardmem::ram_budget_bytes().is_some_and(|b| b <= (16 << 30))
        || crate::cardmem::figures().is_some_and(|f| f.budget < (12 << 30));
    is_uma || low_ram_preset
}

/// Interior 4 KiB page range `[from, to)` strictly inside `[sub_at, sub_at + sub_len)`
/// of live allocation `(alloc_at, alloc_len)` that shares no page with adjacent
/// allocations (`below_end` and `above_start`) or any prefix/suffix outside the sub-range.
fn unshared_interior_pages(
    alloc_at: usize,
    alloc_len: usize,
    sub_at: usize,
    sub_len: usize,
    below_end: usize,
    above_start: usize,
) -> (usize, usize) {
    let sub_end = sub_at.saturating_add(sub_len);
    let alloc_end = alloc_at.saturating_add(alloc_len);
    if sub_at < alloc_at || sub_end > alloc_end || sub_at >= sub_end {
        return (0, 0);
    }
    let keep_below = below_end.max(if sub_at > alloc_at { sub_at } else { 0 });
    let keep_above = above_start.min(if sub_end < alloc_end { sub_end } else { usize::MAX });
    let from = (sub_at & !(PAGE - 1)).max(keep_below.next_multiple_of(PAGE));
    let to = sub_end.next_multiple_of(PAGE).min(keep_above & !(PAGE - 1));
    if from < to { (from, to) } else { (0, 0) }
}

/// Decommits duplicate CPU `wcheap` pages for a GPU-owned (`regions::take`)
/// non-ring allocation `[at, at + len)` on UMA hosts once any one-time initial
/// data has been uploaded to the D3D12 buffer. Boundary pages shared with
/// neighboring allocations stay committed, `ensure_committed` re-commits before
/// any later CPU lock, and the `outside` VEH remains active as a safety net.
pub fn decommit_owned(at: usize, len: usize) -> usize {
    if at == 0 || len < PAGE || !uma_decommit_enabled() || !in_range(at) {
        return 0;
    }
    let mut live = live();
    let Some((&alloc_at, &(alloc_len, already))) = live.range(..=at).next_back() else {
        return 0;
    };
    if already != 0 || at.saturating_add(len) > alloc_at.saturating_add(alloc_len) {
        return 0;
    }
    let below = live.range(..alloc_at).next_back().map_or(0, |(&a, &(n, _))| a + n);
    let above = live.range((alloc_at + 1)..).next().map_or(usize::MAX, |(&a, _)| a);
    let (from, to) = unshared_interior_pages(alloc_at, alloc_len, at, len, below, above);
    if from >= to {
        return 0;
    }
    let bytes = to - from;
    let started = std::time::Instant::now();
    // SAFETY: whole interior pages of a GPU-owned `wcheap` allocation shared by
    // no neighbor; the reservation remains valid.
    let ok = unsafe { VirtualFree(from as *mut _, bytes, MEM_DECOMMIT) } != 0;
    COUNTS[DECOMMIT_NS].fetch_add(started.elapsed().as_nanos() as u64, Relaxed);
    COUNTS[DECOMMITS].fetch_add(1, Relaxed);
    if !ok {
        return 0;
    }
    if let Some(entry) = live.get_mut(&alloc_at) {
        entry.1 = bytes;
    }
    COUNTS[0].fetch_sub(bytes as u64, Relaxed);
    UMA_DECOMMITTED.fetch_add(bytes as u64, Relaxed);
    bytes
}

/// Ensures `[at, at + len)` is committed in `wcheap` before the CPU writes to a
/// buffer lock that may have been decommitted early via [`decommit_owned`].
pub fn ensure_committed(at: usize, len: usize) {
    if at == 0 || len == 0 || UMA_DECOMMITTED.load(Relaxed) == 0 || !in_range(at) {
        return;
    }
    let mut live = live();
    let Some((&alloc_at, &(alloc_len, already))) = live.range(..=at).next_back() else {
        return;
    };
    if already == 0 || at >= alloc_at.saturating_add(alloc_len) {
        return;
    }
    let (from, to) = (alloc_at & !(PAGE - 1), (alloc_at + alloc_len).next_multiple_of(PAGE));
    let started = std::time::Instant::now();
    // SAFETY: pages of the heap's reservation; committing an already-committed
    // page is a no-op.
    let done = unsafe { VirtualAlloc(from as *const _, to - from, MEM_COMMIT, PROTECT.load(Relaxed) as u32) };
    COUNTS[COMMIT_NS].fetch_add(started.elapsed().as_nanos() as u64, Relaxed);
    COUNTS[COMMITS].fetch_add(1, Relaxed);
    if !done.is_null() {
        if let Some(entry) = live.get_mut(&alloc_at) {
            entry.1 = 0;
        }
        let now = COUNTS[0].fetch_add(already as u64, Relaxed) + already as u64;
        COUNTS[1].fetch_max(now, Relaxed);
        UMA_DECOMMITTED.fetch_sub(already as u64, Relaxed);
    }
}

/// Current UMA early-decommitted `wcheap` bytes and unexpected VEH page faults.
pub(crate) fn uma_decommitted_stats() -> (u64, u64) {
    (UMA_DECOMMITTED.load(Relaxed), COUNTS[2].load(Relaxed))
}

/// The allocator object `allocator` handed out `[at, at + len)`: its pages
/// are committed before the caller has the address.
pub fn allocated(allocator: usize, at: usize, len: usize) {
    if at == 0 || allocator != ALLOCATOR.load(Relaxed) || !in_range(at) {
        return;
    }
    let len = len.max(1);
    let (from, to) = (at & !(PAGE - 1), (at + len).next_multiple_of(PAGE));
    let mut live = live();
    live.insert(at, (len, 0));
    let started = std::time::Instant::now();
    // SAFETY: pages of the heap's reservation; committing a committed page
    // leaves it as it is.
    let done = unsafe { VirtualAlloc(from as *const _, to - from, MEM_COMMIT, PROTECT.load(Relaxed) as u32) };
    COUNTS[COMMIT_NS].fetch_add(started.elapsed().as_nanos() as u64, Relaxed);
    COUNTS[COMMITS].fetch_add(1, Relaxed);
    if done.is_null() {
        let error = std::io::Error::last_os_error();
        COUNTS[3].fetch_add(1, Relaxed);
        tracing::error!(at = format_args!("{at:#x}"), len, %error, "write-combined heap: an allocation's pages could not be committed");
        return;
    }
    let now = COUNTS[0].fetch_add((to - from) as u64, Relaxed) + (to - from) as u64;
    COUNTS[1].fetch_max(now, Relaxed);
}

/// The allocator object `allocator` is about to free the allocation at
/// `at`: the pages no live neighbour shares are given back.
pub fn freeing(allocator: usize, at: usize) {
    if at == 0 || allocator != ALLOCATOR.load(Relaxed) || !in_range(at) {
        return;
    }
    let mut live = live();
    let Some((len, already_decommitted)) = live.remove(&at) else {
        return;
    };
    let below = live.range(..at).next_back().map_or(0, |(&a, &(n, _))| a + n);
    let above = live.range(at..).next().map_or(usize::MAX, |(&a, _)| a);
    let from = (at & !(PAGE - 1)).max(below.next_multiple_of(PAGE));
    let to = (at + len).next_multiple_of(PAGE).min(above & !(PAGE - 1));
    // What the commit counted and this does not give back stays counted
    // with the neighbours that share it: the figure is pages, not bytes
    // asked for, and a page two allocations share was counted by each.
    let counted = ((at + len).next_multiple_of(PAGE) - (at & !(PAGE - 1))).saturating_sub(already_decommitted);
    COUNTS[0].fetch_sub(counted as u64, Relaxed);
    if already_decommitted > 0 {
        UMA_DECOMMITTED.fetch_sub(already_decommitted as u64, Relaxed);
    }
    if from < to {
        let started = std::time::Instant::now();
        // SAFETY: whole pages of the heap's reservation that no live
        // allocation reaches; the allocator has not freed the range yet,
        // so none is handed it meanwhile.
        unsafe { VirtualFree(from as *mut _, to - from, MEM_DECOMMIT) };
        COUNTS[DECOMMIT_NS].fetch_add(started.elapsed().as_nanos() as u64, Relaxed);
        COUNTS[DECOMMITS].fetch_add(1, Relaxed);
    }
}

/// Read-only `(now_committed, peak_committed)` bytes for `hostmem::summary_info`
/// without resetting the per-frame counters consumed by [`figures`].
pub(crate) fn committed_bytes() -> Option<(u64, u64)> {
    if RANGE[0].load(Relaxed) == 0 {
        return None;
    }
    Some((COUNTS[0].load(Relaxed), COUNTS[1].load(Relaxed)))
}

/// Bytes of the heap committed for live allocations now and at most (a
/// page two allocations share counted for each), pages the handler
/// committed for an access outside a live allocation, and commits the host
/// refused; then per frame since the last call, commits, milliseconds in
/// them, decommits and milliseconds in them. `None` while the heap is the
/// title's own commit.
pub(crate) fn figures() -> Option<([u64; 4], [f64; 4])> {
    if RANGE[0].load(Relaxed) == 0 {
        return None;
    }
    let now = crate::queue::presented();
    let frames = now.saturating_sub(FIGURES_FRAME.swap(now, Relaxed)).max(1) as f64;
    let per_frame = [COMMITS, COMMIT_NS, DECOMMITS, DECOMMIT_NS].map(|i| {
        let n = COUNTS[i].swap(0, Relaxed) as f64 / frames;
        if i == COMMIT_NS || i == DECOMMIT_NS { n / 1e6 } else { n }
    });
    Some((std::array::from_fn(|i| COUNTS[i].load(Relaxed)), per_frame))
}

/// Installs the handler for an access of the heap outside a live
/// allocation, once.
fn install() {
    use windows_sys::Win32::Foundation::{EXCEPTION_ACCESS_VIOLATION, NTSTATUS};
    use windows_sys::Win32::System::Diagnostics::Debug::{
        AddVectoredExceptionHandler, EXCEPTION_CONTINUE_EXECUTION, EXCEPTION_CONTINUE_SEARCH, EXCEPTION_POINTERS,
    };
    unsafe extern "system" fn outside(info: *mut EXCEPTION_POINTERS) -> i32 {
        // SAFETY: the system passes the exception being dispatched.
        let r = unsafe { &*(*info).ExceptionRecord };
        if r.ExceptionCode != EXCEPTION_ACCESS_VIOLATION as NTSTATUS || r.NumberParameters < 2 {
            return EXCEPTION_CONTINUE_SEARCH;
        }
        let (what, at) = (r.ExceptionInformation[0], r.ExceptionInformation[1]);
        if what > 1 || !in_range(at) {
            return EXCEPTION_CONTINUE_SEARCH;
        }
        let page = at & !(PAGE - 1);
        // SAFETY: a page of the heap's reservation. No lock is taken: a
        // free giving the same page back at this moment leaves it to fault
        // once more.
        if unsafe { VirtualAlloc(page as *const _, PAGE, MEM_COMMIT, PROTECT.load(Relaxed) as u32) }.is_null() {
            return EXCEPTION_CONTINUE_SEARCH;
        }
        if COUNTS[2].fetch_add(1, Relaxed) < 8 {
            tracing::warn!(
                at = format_args!("{at:#x}"),
                code = format_args!("{:#x}", r.ExceptionAddress as usize),
                write = what == 1,
                "write-combined heap: an access outside a live allocation, its page committed"
            );
        }
        EXCEPTION_CONTINUE_EXECUTION
    }
    static ONCE: std::sync::Once = std::sync::Once::new();
    // SAFETY: a handler that reads the record it is given and commits
    // memory of ours.
    ONCE.call_once(|| unsafe {
        AddVectoredExceptionHandler(1, Some(outside));
    });
}

#[cfg(test)]
mod tests {
    use super::{PAGE, unshared_interior_pages};

    #[test]
    fn unshared_interior_pages_preserves_neighbor_and_header_boundaries() {
        // Exact page-aligned 64 KiB allocation with distant neighbors: whole range decommits.
        assert_eq!(
            unshared_interior_pages(0x10_000, 0x10_000, 0x10_000, 0x10_000, 0x08_000, 0x30_000),
            (0x10_000, 0x20_000)
        );
        // Neighbors sharing both boundary 4 KiB pages: first and last pages stay committed.
        assert_eq!(
            unshared_interior_pages(0x10_800, 0x4_000, 0x10_800, 0x4_000, 0x10_800, 0x14_800),
            (0x11_000, 0x14_000)
        );
        // Sub-range inside larger allocation preserves prefix and suffix pages of the same allocation.
        assert_eq!(
            unshared_interior_pages(0x10_000, 0x10_000, 0x11_200, 0x6_000, 0, usize::MAX),
            (0x12_000, 0x17_000)
        );
        // Tiny sub-page allocation touching neighbors decommits nothing.
        assert_eq!(
            unshared_interior_pages(0x10_100, PAGE / 2, 0x10_100, PAGE / 2, 0x10_100, 0x10_900),
            (0, 0)
        );
    }
}
