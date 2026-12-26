//! Standalone priority-queue scan and bounded 15 us job-pool worker spin
//! before parking (`0x04d9_d9f0`), reducing wake latency on multi-core CPUs.
//!
//! Configuration:
//! - `XBOX_WORKER_POLL_US`: spin window in microseconds (default `0` — opt-in
//!   so power-shared APUs do not spend GPU TDP spinning idle cores; clamped to
//!   `0..=200`; `0`/`off` disables).
//! - `XBOX_WORKER_POLL_POOLS`: comma-separated pool IDs (`0`, `1`, `both`, or
//!   `none`/`off`; default `0`).
//! - `XBOX_WORKER_POLL_MAX_SPINNERS`: max concurrent spinning workers per pool
//!   (default `min(logical_threads / 4, 3)`).

use std::sync::OnceLock;
use std::sync::atomic::{
    AtomicI32, AtomicPtr, AtomicU32, AtomicU64, AtomicUsize,
    Ordering::{Acquire, Relaxed, Release, SeqCst},
};
use std::time::{Duration, Instant};

const RETAIL_BLAKE3: &str = "b99f876b74d4a77f03af5f878223b27bd647b5c35a79d5decd9f716504239e93";
const SCAN_RVA: usize = 0x04d9_d9f0;
const CODE_LEN: usize = 0xb1;
const CODE_HASH: &str = "5fd5946abf7dbcfac8fa8852f32a30c7d95d1f8e935c24c7063a1118203da160";
const ENTRY_LEN: usize = 16;

const RING_SIZE: usize = 2048;
const QUEUE_SIZE: usize = 8 + RING_SIZE * (size_of::<u32>() + size_of::<u64>());
const VALUE_OFFSET: usize = 8 + RING_SIZE * size_of::<u32>();

const TAKE_CALL: usize = 0x0221_c259;
const TAKE_RETURN: usize = 0x0221_c261;
const TAKE_BYTES: [u8; 11] = [0x48, 0x89, 0xf9, 0xe8, 0x8f, 0x17, 0xb8, 0x02, 0x48, 0x85, 0xc0];
const SLOT_AWAKE: usize = 0x10;
const SLOT_INDEX: usize = 0x20;
const POOL_ID: usize = 0x10;
const POOL_RUNNING: usize = 0x20;
const POOL_LINKED: usize = 0x30;
const JOB_POOLS: usize = 2;
const EVERY_JOB_POOL: u32 = (1 << JOB_POOLS) - 1;
const DEFAULT_POOLS: u32 = 0b01;
const DEFAULT_MAX_SPINNERS: u32 = 3;
const MAX_WORKERS: usize = 16;
const PAUSES_PER_LOOK: u32 = 16;
const MAX_WINDOW_US: u64 = 200;

static ARMED: Armed = Armed::new();
static SPINNERS: [Spinners; JOB_POOLS] = [const { Spinners::new() }; JOB_POOLS];
static WORKERS: [[WorkerTally; MAX_WORKERS]; JOB_POOLS] =
    [const { [const { WorkerTally::new() }; MAX_WORKERS] }; JOB_POOLS];

#[repr(align(64))]
struct Armed {
    title_take: AtomicUsize,
    window_ticks: [AtomicU64; JOB_POOLS],
    pools: AtomicU32,
    max_spinners: AtomicU32,
}

impl Armed {
    const fn new() -> Self {
        Self {
            title_take: AtomicUsize::new(0),
            window_ticks: [const { AtomicU64::new(0) }; JOB_POOLS],
            pools: AtomicU32::new(0),
            max_spinners: AtomicU32::new(0),
        }
    }
}

#[repr(align(64))]
struct Spinners {
    active: AtomicU32,
}

const _: () = assert!(size_of::<Spinners>() == 64);

impl Spinners {
    const fn new() -> Self {
        Self { active: AtomicU32::new(0) }
    }
}

struct SpinnerGuard<'a>(&'a AtomicU32);

impl<'a> SpinnerGuard<'a> {
    fn claim(active: &'a AtomicU32, max: u32) -> Option<Self> {
        let mut spinning = active.load(Relaxed);
        while spinning < max {
            match active.compare_exchange_weak(spinning, spinning + 1, Acquire, Relaxed) {
                Ok(_) => return Some(Self(active)),
                Err(now) => spinning = now,
            }
        }
        None
    }
}

impl Drop for SpinnerGuard<'_> {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Release);
    }
}

#[repr(align(64))]
struct WorkerTally {
    entries: AtomicU64,
    hits: AtomicU64,
    linked_hits: AtomicU64,
    timeouts: AtomicU64,
    skipped: AtomicU64,
    capped: AtomicU64,
}

impl WorkerTally {
    const fn new() -> Self {
        Self {
            entries: AtomicU64::new(0),
            hits: AtomicU64::new(0),
            linked_hits: AtomicU64::new(0),
            timeouts: AtomicU64::new(0),
            skipped: AtomicU64::new(0),
            capped: AtomicU64::new(0),
        }
    }
}

fn add_local(counter: &AtomicU64) {
    counter.store(counter.load(Relaxed).wrapping_add(1), Relaxed);
}

#[inline]
unsafe fn pool_running(pool: usize) -> bool {
    pool == 0 || unsafe { &*((pool + POOL_RUNNING) as *const AtomicU32) }.load(Acquire) != 0
}

unsafe fn scan(scheduler: *mut u8) -> u64 {
    unsafe {
        let top = AtomicI32::from_ptr(scheduler.add(0x18).cast()).load(Relaxed);
        if top < 0 {
            return 0;
        }
        let queues = AtomicPtr::<u8>::from_ptr(scheduler.add(8).cast());
        for priority in (0..=top as usize).rev() {
            let offset = priority * QUEUE_SIZE;
            let queue = queues.load(Relaxed).add(offset);
            let write = AtomicU32::from_ptr(queue.cast());
            let read = AtomicU32::from_ptr(queue.add(4).cast());
            if write.load(Acquire) == read.load(Relaxed) {
                continue;
            }
            let queue = queues.load(Relaxed).add(offset);
            let read = AtomicU32::from_ptr(queue.add(4).cast());
            let mut cursor = read.load(Relaxed);
            loop {
                let index = cursor as usize & (RING_SIZE - 1);
                let slot = AtomicU32::from_ptr(queue.add(8 + index * size_of::<u32>()).cast());
                let sequence = slot.load(Acquire);
                let next = cursor.wrapping_add(1);
                if sequence == next {
                    match read.compare_exchange(cursor, next, SeqCst, Relaxed) {
                        Ok(_) => {
                            let value = AtomicU64::from_ptr(
                                queue.add(VALUE_OFFSET + index * size_of::<u64>()).cast(),
                            )
                            .load(Relaxed);
                            slot.store(cursor.wrapping_add(RING_SIZE as u32), Release);
                            if value != 0 {
                                return value;
                            }
                            break;
                        }
                        Err(actual) => cursor = actual,
                    }
                } else if (sequence.wrapping_sub(next) as i32) < 0 {
                    break;
                } else {
                    cursor = read.load(Relaxed);
                }
            }
        }
    }
    0
}

fn calibrate_tsc_per_us() -> u64 {
    static PER_US: OnceLock<u64> = OnceLock::new();
    *PER_US.get_or_init(|| {
        let t0 = Instant::now();
        let c0 = unsafe { core::arch::x86_64::_rdtsc() };
        while t0.elapsed() < Duration::from_millis(2) {
            std::hint::spin_loop();
        }
        let elapsed_us = t0.elapsed().as_micros().max(1) as u64;
        let c1 = unsafe { core::arch::x86_64::_rdtsc() };
        (c1.wrapping_sub(c0) / elapsed_us).max(1)
    })
}

pub(crate) fn default_poll_for_threads(logical_threads: usize) -> (u32, u32) {
    // Opt-in by default: busy-spinning idle cores can steal electrical TDP
    // budget from the GPU on power-shared APUs.
    let cap = if logical_threads < 8 {
        0
    } else {
        ((logical_threads / 4) as u32).min(DEFAULT_MAX_SPINNERS)
    };
    (0, cap)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Settings {
    logical_threads: usize,
    window_us: u64,
    pools: u32,
    max_spinners: u32,
}

impl Settings {
    fn parse(
        logical_threads: usize,
        window: Option<&str>,
        pools: Option<&str>,
        max_spinners: Option<&str>,
    ) -> Self {
        let (default_us, mut cap) = default_poll_for_threads(logical_threads);
        let window_us = window.map_or(u64::from(default_us), parse_window);
        if cap == 0 && window_us > 0 {
            cap = DEFAULT_MAX_SPINNERS;
        }
        Self {
            logical_threads,
            window_us,
            pools: parse_pools(pools),
            max_spinners: parse_max_spinners(max_spinners, cap),
        }
    }

    fn polls(self) -> bool {
        self.window_us != 0 && self.pools != 0
    }

    fn polls_pool(self, id: usize) -> bool {
        self.window_us != 0 && (self.pools >> id) & 1 != 0
    }

    fn pool_spec(self) -> &'static str {
        match self.pools {
            0b01 => "0",
            0b10 => "1",
            0b11 => "0,1",
            _ => "none",
        }
    }
}

fn parse_window(raw: &str) -> u64 {
    let raw = raw.trim();
    if raw.is_empty() || raw.eq_ignore_ascii_case("off") || raw.eq_ignore_ascii_case("false") || raw.eq_ignore_ascii_case("no") {
        return 0;
    }
    raw.parse::<u64>().map(|us| us.min(MAX_WINDOW_US)).unwrap_or_else(|_| {
        tracing::warn!(value = raw, "XBOX_WORKER_POLL_US is not a number of microseconds; worker poll stays off");
        0
    })
}

fn parse_pools(raw: Option<&str>) -> u32 {
    let raw = raw.unwrap_or_default().trim().to_ascii_lowercase();
    match raw.as_str() {
        "" => return DEFAULT_POOLS,
        "both" => return EVERY_JOB_POOL,
        "none" | "off" => return 0,
        _ => {}
    }
    let mut asked = 0u32;
    for c in raw.chars().filter(|c| !matches!(c, ',' | ' ')) {
        let Some(id) = c.to_digit(10) else {
            tracing::warn!(value = raw, "XBOX_WORKER_POLL_POOLS is not a list of pools; worker poll stays off");
            return 0;
        };
        if id < 32 {
            asked |= 1 << id;
        }
    }
    asked & EVERY_JOB_POOL
}

fn parse_max_spinners(raw: Option<&str>, default: u32) -> u32 {
    let raw = raw.unwrap_or_default().trim();
    if raw.is_empty() {
        return default;
    }
    raw.parse().unwrap_or(default)
}

fn settings() -> Settings {
    let env = |name| std::env::var_os(name).map(|s| s.to_string_lossy().into_owned());
    Settings::parse(
        std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1),
        env("XBOX_WORKER_POLL_US").as_deref(),
        env("XBOX_WORKER_POLL_POOLS").as_deref(),
        env("XBOX_WORKER_POLL_MAX_SPINNERS").as_deref(),
    )
}

pub(crate) fn install(hash: &str, base: usize) {
    if !hash.eq_ignore_ascii_case(RETAIL_BLAKE3) {
        return;
    }
    let cfg = settings();
    if !cfg.polls() {
        tracing::info!("worker_poll: disabled (XBOX_WORKER_POLL_US={})", cfg.window_us);
        return;
    }
    let target = base + SCAN_RVA;
    let code = unsafe { std::slice::from_raw_parts(target as *const u8, CODE_LEN) };
    if code.len() != CODE_LEN || blake3::hash(code).to_hex().as_str() != CODE_HASH {
        tracing::warn!("worker_poll: scan function bytes differ; skipped");
        return;
    }
    let take_found = unsafe { ((base + TAKE_CALL) as *const [u8; TAKE_BYTES.len()]).read_unaligned() };
    if take_found != TAKE_BYTES {
        tracing::warn!("worker_poll: take call site bytes differ; skipped");
        return;
    }
    let per_us = calibrate_tsc_per_us();
    for (id, window) in ARMED.window_ticks.iter().enumerate() {
        window.store(if cfg.polls_pool(id) { cfg.window_us * per_us } else { 0 }, Relaxed);
    }
    ARMED.max_spinners.store(cfg.max_spinners, Relaxed);
    ARMED.pools.store(cfg.pools, Relaxed);
    ARMED.title_take.store(base + TAKE_RETURN, Release);

    let entry: [u8; ENTRY_LEN] = code[..ENTRY_LEN].try_into().unwrap();
    match unsafe { xbox_loader::replace(target, &entry, take as *const () as usize) } {
        Ok(()) => tracing::info!(
            "worker_poll: armed (us={}, pools={}, max_spinners={}, ticks_per_us={per_us}, threads={})",
            cfg.window_us,
            cfg.pool_spec(),
            cfg.max_spinners,
            cfg.logical_threads,
        ),
        Err(err) => {
            ARMED.title_take.store(0, Release);
            tracing::warn!("worker_poll: replace failed: {err}");
        }
    }
}

#[unsafe(naked)]
unsafe extern "win64" fn take(pool: *mut u8) -> u64 {
    core::arch::naked_asm!("mov rdx, [rsp]", "mov r8, rsi", "jmp {take}", take = sym take_from)
}

unsafe extern "win64" fn take_from(pool: *mut u8, caller: usize, slot: usize) -> u64 {
    unsafe {
        let job = scan(pool);
        if job != 0 || caller != ARMED.title_take.load(Acquire) {
            return job;
        }
        match window_ticks(pool) {
            0 => 0,
            window => poll_before_sleep(pool, slot, window),
        }
    }
}

unsafe fn pool_id(pool: usize) -> usize {
    unsafe { ((pool + POOL_ID) as *const u32).read() as usize }
}

unsafe fn window_ticks(pool: *mut u8) -> u64 {
    ARMED
        .window_ticks
        .get(unsafe { pool_id(pool as usize) })
        .map_or(0, |window| window.load(Relaxed))
}

unsafe fn worker_tally(id: usize, slot: usize) -> Option<&'static WorkerTally> {
    let index = unsafe { ((slot + SLOT_INDEX) as *const u32).read() } as usize;
    WORKERS.get(id)?.get(index)
}

unsafe fn take_linked(pool: *mut u8) -> u64 {
    unsafe {
        let linked = AtomicUsize::from_ptr(pool.add(POOL_LINKED).cast()).load(Acquire);
        if linked == 0 { 0 } else { scan(linked as *mut u8) }
    }
}

#[inline(never)]
unsafe fn poll_before_sleep(pool: *mut u8, slot: usize, window: u64) -> u64 {
    unsafe {
        let id = pool_id(pool as usize);
        let Some(tally) = worker_tally(id, slot) else {
            return 0;
        };
        let job = take_linked(pool);
        if job != 0 {
            return job;
        }
        add_local(&tally.entries);
        if AtomicU32::from_ptr((slot + SLOT_AWAKE) as *mut u32).load(Relaxed) == 0 {
            add_local(&tally.skipped);
            return 0;
        }
        let max = ARMED.max_spinners.load(Relaxed);
        let spinner = if max == 0 {
            None
        } else {
            SpinnerGuard::claim(&SPINNERS[id].active, max)
        };
        if max != 0 && spinner.is_none() {
            add_local(&tally.capped);
            return 0;
        }
        let start = core::arch::x86_64::_rdtsc();
        loop {
            for _ in 0..PAUSES_PER_LOOK {
                std::hint::spin_loop();
            }
            let own = scan(pool);
            let job = if own != 0 { own } else { take_linked(pool) };
            let spent = core::arch::x86_64::_rdtsc().wrapping_sub(start);
            if job != 0 {
                add_local(&tally.hits);
                if own == 0 {
                    add_local(&tally.linked_hits);
                }
                return job;
            }
            if spent >= window || !pool_running(pool as usize) {
                add_local(&tally.timeouts);
                return 0;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_parse_defaults_disables_and_clamps() {
        let s = Settings::parse(24, None, None, None);
        assert_eq!(s.window_us, 0);
        assert_eq!(s.pools, 0b01);
        assert_eq!(s.max_spinners, 3);
        assert!(!s.polls());
        assert!(!s.polls_pool(0));
        assert!(!s.polls_pool(1));

        let armed = Settings::parse(24, Some("15"), None, None);
        assert_eq!(armed.window_us, 15);
        assert_eq!(armed.pools, 0b01);
        assert_eq!(armed.max_spinners, 3);
        assert!(armed.polls());
        assert!(armed.polls_pool(0));
        assert!(!armed.polls_pool(1));

        let low_cores = Settings::parse(4, None, None, None);
        assert_eq!(low_cores.window_us, 0);
        assert!(!low_cores.polls());

        let custom = Settings::parse(16, Some("500"), Some("both"), Some("2"));
        assert_eq!(custom.window_us, MAX_WINDOW_US);
        assert_eq!(custom.pools, 0b11);
        assert_eq!(custom.max_spinners, 2);

        let off = Settings::parse(16, Some("off"), Some("0"), None);
        assert!(!off.polls());
    }

    #[test]
    fn spinner_guard_enforces_cap_and_releases() {
        let active = AtomicU32::new(0);
        let g1 = SpinnerGuard::claim(&active, 2).unwrap();
        let g2 = SpinnerGuard::claim(&active, 2).unwrap();
        assert!(SpinnerGuard::claim(&active, 2).is_none());
        drop(g1);
        let g3 = SpinnerGuard::claim(&active, 2).unwrap();
        drop((g2, g3));
        assert_eq!(active.load(Relaxed), 0);
    }
}
