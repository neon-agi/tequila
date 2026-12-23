//! Experiment B: Ryzen AI Max+ 392 dual-CCD topology & cross-CCD latency benchmark
//! (`TEQUILA_CORES=ccd0` vs `fast`).
//!
//! Run with:
//!   cargo test --release --offline -p tequila-hle --test ccd_bench -- --test-threads=1 --nocapture

#![cfg(windows)]

use std::ffi::c_void;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::thread;
use std::time::Instant;

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetCurrentThread() -> *mut c_void;
    fn SetThreadAffinityMask(thread: *mut c_void, mask: usize) -> usize;
    fn GetLogicalProcessorInformationEx(relation: u32, buffer: *mut u8, len: *mut u32) -> i32;
}

fn pin_current_thread(mask: usize) {
    let prev = unsafe { SetThreadAffinityMask(GetCurrentThread(), mask) };
    assert!(prev != 0, "SetThreadAffinityMask(0x{mask:x}) failed");
}

fn word(bytes: &[u8], at: usize, n: usize) -> u64 {
    bytes[at..at + n].iter().rev().fold(0u64, |v, &b| (v << 8) | u64::from(b))
}

fn l3_domains() -> Vec<(u64, usize)> {
    const RELATION_CACHE: u32 = 2;
    const ENTRY: usize = 56;
    let mut len = 0u32;
    unsafe { GetLogicalProcessorInformationEx(RELATION_CACHE, std::ptr::null_mut(), &mut len) };
    let mut words = vec![0u64; (len as usize).div_ceil(8)];
    let ok = unsafe { GetLogicalProcessorInformationEx(RELATION_CACHE, words.as_mut_ptr().cast(), &mut len) };
    assert!(ok != 0, "GetLogicalProcessorInformationEx failed");
    let bytes: Vec<u8> = words.iter().flat_map(|w| w.to_le_bytes()).take(len as usize).collect();
    let mut domains = Vec::new();
    let mut at = 0;
    while at + 8 <= bytes.len() {
        let size = word(&bytes, at + 4, 4) as usize;
        if size < 8 || at + size > bytes.len() {
            break;
        }
        if word(&bytes, at, 4) == u64::from(RELATION_CACHE) && size >= ENTRY && bytes[at + 8] == 3 {
            let cache_bytes = word(&bytes, at + 12, 4);
            let mask = word(&bytes, at + 40, 8) as usize;
            domains.push((cache_bytes, mask));
        }
        at += size;
    }
    domains
}

#[test]
fn b1_topology_and_pingpong_latency() {
    let domains = l3_domains();
    println!("[B1] Detected {} L3 cache domain(s):", domains.len());
    for (i, (bytes, mask)) in domains.iter().enumerate() {
        println!(
            "     CCD{i}: L3={} MiB, logical CPUs={}, mask=0x{mask:06X}",
            bytes >> 20,
            mask.count_ones(),
        );
    }
    assert!(domains.len() >= 2, "expected multi-CCD CPU, found {} L3 domains", domains.len());

    // Helper: pick two distinct physical cores (assuming SMT pairs are adjacent bits 0/1, 2/3, ...)
    let ccd0_mask = domains[0].1;
    let ccd1_mask = domains[1].1;
    let ccd0_cpus: Vec<usize> = (0..64).filter(|&b| (ccd0_mask & (1usize << b)) != 0).collect();
    let ccd1_cpus: Vec<usize> = (0..64).filter(|&b| (ccd1_mask & (1usize << b)) != 0).collect();

    let cpu_a = ccd0_cpus[0];
    let cpu_smt = ccd0_cpus[1]; // SMT sibling on same core
    let cpu_same_ccd = ccd0_cpus[2]; // different physical core, same CCD0 L3
    let cpu_cross_ccd = ccd1_cpus[0]; // different physical core, CCD1 L3

    let measure_pingpong = |c1: usize, c2: usize, iters: u64| -> f64 {
        let turn = Arc::new(AtomicU64::new(0));
        let turn_b = Arc::clone(&turn);
        let h = thread::spawn(move || {
            pin_current_thread(1usize << c2);
            let mut expect = 1u64;
            while expect < iters * 2 {
                while turn_b.load(Ordering::Acquire) != expect {
                    std::hint::spin_loop();
                }
                turn_b.store(expect + 1, Ordering::Release);
                expect += 2;
            }
        });

        pin_current_thread(1usize << c1);
        // Warmup
        let t0 = Instant::now();
        let mut step = 0u64;
        while step < iters * 2 {
            turn.store(step + 1, Ordering::Release);
            while turn.load(Ordering::Acquire) != step + 2 {
                std::hint::spin_loop();
            }
            step += 2;
        }
        let dt = t0.elapsed();
        h.join().unwrap();
        // One-way handoff latency in nanoseconds
        dt.as_secs_f64() * 1e9 / (iters as f64 * 2.0)
    };

    let iters = 500_000u64;
    let ns_smt = measure_pingpong(cpu_a, cpu_smt, iters);
    let ns_same = measure_pingpong(cpu_a, cpu_same_ccd, iters);
    let ns_cross = measure_pingpong(cpu_a, cpu_cross_ccd, iters);

    println!("[B1] Atomic cacheline one-way handoff latency ({iters} roundtrips):");
    println!("     Same core (SMT CPU{cpu_a} <-> CPU{cpu_smt}):        {ns_smt:.1} ns");
    println!("     Same CCD0 (Core0 CPU{cpu_a} <-> Core1 CPU{cpu_same_ccd}):  {ns_same:.1} ns");
    println!("     Cross-CCD (CCD0 CPU{cpu_a} <-> CCD1 CPU{cpu_cross_ccd}):   {ns_cross:.1} ns  ({:.2}x slower than same-CCD!)", ns_cross / ns_same);
}

#[test]
fn b2_simulated_frame_recording_ccd0_vs_cross_ccd() {
    let domains = l3_domains();
    let ccd0_mask = domains[0].1;
    let ccd1_mask = domains[1].1;
    let all_mask = ccd0_mask | ccd1_mask;

    // Simulate the title's 5 parallel command-recording threads + 1 frame/submit thread:
    // Each "frame", the 5 recording threads read a shared 16 MiB scene/state buffer (fits in one 32 MiB L3!)
    // and write command packets into shared per-worker rings, then signal an atomic barrier so the
    // frame thread immediately consumes all 5 command lists.
    let ccd0_phys: Vec<usize> = (0..64).filter(|&b| (ccd0_mask & (1usize << b)) != 0).step_by(2).collect();
    let ccd1_phys: Vec<usize> = (0..64).filter(|&b| (ccd1_mask & (1usize << b)) != 0).step_by(2).collect();

    // 6 threads: 1 consumer + 5 recorders
    let ccd0_6: Vec<usize> = ccd0_phys.iter().take(6).map(|&c| 1usize << c).collect();
    // Spread 3 on CCD0 + 3 on CCD1 (what happens when Windows spreads across both CCDs)
    let split_6: Vec<usize> = vec![
        1usize << ccd0_phys[0],
        1usize << ccd0_phys[1],
        1usize << ccd0_phys[2],
        1usize << ccd1_phys[0],
        1usize << ccd1_phys[1],
        1usize << ccd1_phys[2],
    ];
    let free_6: Vec<usize> = vec![all_mask; 6];
    let ccd0_pool_6: Vec<usize> = vec![ccd0_mask; 6];

    let run_sim = |label: &str, masks: &[usize]| -> (f64, f64) {
        const FRAMES: usize = 300;
        const WORKERS: usize = 5;
        // 16 MiB shared read-mostly scene table (4M u32s) + 5x 64 KiB command output buffers
        let scene = Arc::new((0..(4usize << 20)).map(|i| (i as u32).wrapping_mul(2654435761)).collect::<Vec<u32>>());
        let cmd_bufs: Arc<Vec<std::cell::UnsafeCell<Vec<u32>>>> = Arc::new(
            (0..WORKERS)
                .map(|_| std::cell::UnsafeCell::new(vec![0u32; 16384]))
                .collect(),
        );
        struct SyncPtr(*const Vec<std::cell::UnsafeCell<Vec<u32>>>);
        unsafe impl Sync for SyncPtr {}
        unsafe impl Send for SyncPtr {}
        impl SyncPtr {
            #[allow(clippy::mut_from_ref)]
            unsafe fn slice_mut(&self, w: usize) -> &mut [u32] {
                unsafe { &mut *(&*self.0)[w].get() }
            }
        }

        let frame_gen = Arc::new(AtomicU64::new(0));
        let done_count = Arc::new(AtomicU64::new(0));

        let mut handles = Vec::new();
        for w in 0..WORKERS {
            let scene_w = Arc::clone(&scene);
            let fg = Arc::clone(&frame_gen);
            let dc = Arc::clone(&done_count);
            let bufs_ptr = SyncPtr(Arc::as_ptr(&cmd_bufs));
            let mask = masks[w + 1];
            handles.push(thread::spawn(move || {
                pin_current_thread(mask);
                let mut seen = 0u64;
                while seen < FRAMES as u64 {
                    let g = fg.load(Ordering::Acquire);
                    if g == seen {
                        std::hint::spin_loop();
                        continue;
                    }
                    seen = g;
                    let out = unsafe { bufs_ptr.slice_mut(w) };
                    // Stride through shared 16 MiB scene buffer and emit 16K command dwords
                    let base = ((seen as usize).wrapping_mul(131) + w * 7919) & ((4 << 20) - 1);
                    let mut acc = 0u32;
                    for i in 0..out.len() {
                        let idx = (base + i * 251) & ((4 << 20) - 1);
                        acc = acc.wrapping_add(scene_w[idx] ^ (i as u32));
                        out[i] = acc;
                    }
                    dc.fetch_add(1, Ordering::Release);
                }
            }));
        }

        pin_current_thread(masks[0]);
        let mut frame_us = Vec::with_capacity(FRAMES);
        let mut total_checksum = 0u64;

        // Warmup 20 frames
        for f in 1..=FRAMES as u64 {
            let t0 = Instant::now();
            done_count.store(0, Ordering::Relaxed);
            frame_gen.store(f, Ordering::Release);
            while done_count.load(Ordering::Acquire) < WORKERS as u64 {
                std::hint::spin_loop();
            }
            // Frame thread consumes all 5 workers' command buffers (just like tequila's frame submitter)
            let mut sum = 0u64;
            for w in 0..WORKERS {
                let buf = unsafe { &*cmd_bufs[w].get() };
                for &v in buf.iter().step_by(16) {
                    sum = sum.wrapping_add(v as u64);
                }
            }
            total_checksum = total_checksum.wrapping_add(sum);
            if f > 20 {
                frame_us.push(t0.elapsed().as_secs_f64() * 1e6);
            }
        }
        std::hint::black_box(total_checksum);
        for h in handles {
            h.join().unwrap();
        }
        frame_us.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let avg = frame_us.iter().sum::<f64>() / frame_us.len() as f64;
        let p99 = frame_us[(frame_us.len() * 99) / 100];
        println!("[B2] {label:<34} avg={avg:6.1} µs  p99={p99:6.1} µs");
        (avg, p99)
    };

    let (avg_ccd0, p99_ccd0) = run_sim("CCD0 pinned (6 phys cores, 1 L3)", &ccd0_6);
    let (avg_ccd0_pool, p99_ccd0_pool) = run_sim("TEQUILA_CORES=ccd0 (mask 0x000FFF)", &ccd0_pool_6);
    let (avg_free, p99_free) = run_sim("TEQUILA_CORES=fast (mask 0xFFFFFF)", &free_6);
    let (avg_split, p99_split) = run_sim("Split 3+3 across CCD0+CCD1 (2 L3)", &split_6);

    println!(
        "[B2] Summary: ccd0-pool vs split-CCD avg speedup = {:.2}x (p99 {:.2}x); ccd0-pinned vs split-CCD avg = {:.2}x (p99 {:.2}x); ccd0-pool vs fast avg = {:.2}x (p99 {:.2}x)",
        avg_split / avg_ccd0_pool,
        p99_split / p99_ccd0_pool,
        avg_split / avg_ccd0,
        p99_split / p99_ccd0,
        avg_free / avg_ccd0_pool,
        p99_free / p99_ccd0_pool,
    );
}
