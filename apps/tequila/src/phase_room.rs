//! Backpressure wait for the title's 128-entry parallel render-phase job ring
//! (build 1.0.2.1).
//!
//! When the ring is full (`count >= 128`), the retail title drops the entry and
//! continues, leaving a worker waiting forever until the watchdog terminates the
//! process. With `TEQUILA_PHASE_QUEUE_WAIT` (default on; `0` disables), each of
//! the three count-read sites unlocks the ring, yields/sleeps briefly until a
//! slot frees up (up to 10 s), re-locks, and returns the updated count.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::time::{Duration, Instant};

const RETAIL_BUILD: &str = "b99f876b74d4a77f03af5f878223b27bd647b5c35a79d5decd9f716504239e93";
const SWITCH: &str = "TEQUILA_PHASE_QUEUE_WAIT";

const SLOTS: u32 = 128;
const LOCK_RVA: usize = 0x4E9_B640;
const UNLOCK_RVA: usize = 0x4E9_B630;
const COUNT_RVA: usize = 0x9C3_BE50;
const WAIT_MOST: Duration = Duration::from_secs(10);

struct ReadSite {
    at: usize,
    bytes: [u8; 6],
    lock_in_rdi: bool,
    lock_call: [u8; 5],
    lock_set: usize,
}

const READS: [ReadSite; 3] = [
    ReadSite {
        at: 0x43C_3B46,
        bytes: [0x8B, 0x05, 0x04, 0x83, 0x87, 0x05],
        lock_in_rdi: false,
        lock_call: [0xE8, 0xFA, 0x7A, 0xAD, 0x00],
        lock_set: 0x43C_3B3E,
    },
    ReadSite {
        at: 0x43C_3C7C,
        bytes: [0x8B, 0x05, 0xCE, 0x81, 0x87, 0x05],
        lock_in_rdi: false,
        lock_call: [0xE8, 0xC4, 0x79, 0xAD, 0x00],
        lock_set: 0x43C_3C74,
    },
    ReadSite {
        at: 0x43C_3155,
        bytes: [0x8B, 0x05, 0xF5, 0x8C, 0x87, 0x05],
        lock_in_rdi: true,
        lock_call: [0xE8, 0xEB, 0x84, 0xAD, 0x00],
        lock_set: 0x43C_3143,
    },
];
const FULL_TEST: [u8; 7] = [0x3D, 0x80, 0x00, 0x00, 0x00, 0x0F, 0x84];

struct Ring {
    count: usize,
    lock: extern "system" fn(usize) -> usize,
    unlock: extern "system" fn(usize) -> usize,
}

static RING: OnceLock<Ring> = OnceLock::new();
static PEAK: AtomicU32 = AtomicU32::new(0);
static WAITS: AtomicU64 = AtomicU64::new(0);

fn wait_for_room(
    mut count: impl FnMut() -> u32,
    mut unlock: impl FnMut(),
    mut lock: impl FnMut(),
    mut pause: impl FnMut(u32),
    timeout: Duration,
) -> u32 {
    let began = Instant::now();
    let mut turn = 0u32;
    loop {
        let now = count();
        if now < SLOTS || began.elapsed() >= timeout {
            return now;
        }
        unlock();
        pause(turn);
        lock();
        turn = turn.saturating_add(1);
    }
}

extern "system" fn read_room(lock: usize) -> u32 {
    let Some(r) = RING.get() else {
        return 0;
    };
    // SAFETY: title's 32-bit ring count protected by the caller-held lock.
    let count = || unsafe { (r.count as *const u32).read_volatile() };
    let now = count();
    PEAK.fetch_max(now, Ordering::Relaxed);
    if now < SLOTS {
        return now;
    }
    let began = Instant::now();
    let after = wait_for_room(
        count,
        || {
            (r.unlock)(lock);
        },
        || {
            (r.lock)(lock);
        },
        |turn| {
            if turn < 64 {
                std::thread::yield_now();
            } else {
                std::thread::sleep(Duration::from_millis(1));
            }
        },
        WAIT_MOST,
    );
    let n = WAITS.fetch_add(1, Ordering::Relaxed) + 1;
    if after >= SLOTS {
        tracing::error!("render phases: job ring stayed full for 10 s; continuing ({SWITCH})");
    } else if n <= 4 || n.is_power_of_two() {
        tracing::warn!(
            "render phases: job ring full ({SLOTS}); waited {:.2} ms for space ({n} times; {SWITCH})",
            began.elapsed().as_secs_f64() * 1000.0
        );
    }
    after
}

fn stub(lock_in_rdi: bool) -> Vec<u8> {
    let mut s = vec![0x48, 0x83, 0xEC, 0x28]; // sub rsp, 28h
    s.extend_from_slice(if lock_in_rdi {
        &[0x48, 0x89, 0xF9] // mov rcx, rdi
    } else {
        &[0x48, 0x89, 0xD9] // mov rcx, rbx
    });
    s.extend_from_slice(&[0x48, 0xB8]); // mov rax, read_room
    s.extend_from_slice(&(read_room as *const () as u64).to_le_bytes());
    s.extend_from_slice(&[0xFF, 0xD0, 0x48, 0x83, 0xC4, 0x28, 0xC3]); // call rax; add rsp, 28h; ret
    s
}

pub fn install(blake3_hex: &str, base: usize) {
    if std::env::var_os(SWITCH).is_some_and(|v| v.to_str().map(str::trim) == Some("0")) {
        tracing::info!("render phases: ring overflow wait disabled ({SWITCH}=0)");
        return;
    }
    if blake3_hex != RETAIL_BUILD {
        return;
    }
    for r in &READS {
        // SAFETY: read-only verification of the matched retail image.
        let found = unsafe { std::slice::from_raw_parts((base + r.at - 5) as *const u8, 5 + 6 + FULL_TEST.len()) };
        let set = unsafe { std::slice::from_raw_parts((base + r.lock_set) as *const u8, 3) };
        let set_ok = set == if r.lock_in_rdi { [0x48, 0x89, 0xF9] } else { [0x48, 0x89, 0xD9] };
        let call_ok = found[..5] == r.lock_call || found[0] == 0xE8;
        if !(set_ok && call_ok && found[5..11] == r.bytes && found[11..] == FULL_TEST) {
            tracing::warn!("render phases: unexpected bytes at title+{:#x}; ring wait skipped", r.at);
            return;
        }
    }
    // SAFETY: verified retail lock/unlock entry points `fn(lock)`.
    let (lock, unlock) = unsafe {
        (
            std::mem::transmute::<usize, extern "system" fn(usize) -> usize>(base + LOCK_RVA),
            std::mem::transmute::<usize, extern "system" fn(usize) -> usize>(base + UNLOCK_RVA),
        )
    };
    if RING.set(Ring { count: base + COUNT_RVA, lock, unlock }).is_err() {
        return;
    }
    let mut placed = 0usize;
    for r in &READS {
        // SAFETY: replaces the exact 6-byte `mov eax, [rip+count]` before title execution starts.
        match unsafe { tequila_loader::call_stub(base + r.at, &r.bytes, &stub(r.lock_in_rdi)) } {
            Ok(()) => placed += 1,
            Err(e) => tracing::warn!("render phases: read site title+{:#x} failed: {e}", r.at),
        }
    }
    tracing::info!("render phases: 128-entry ring overflow wait installed ({placed}/{} sites; {SWITCH})", READS.len());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn waits_until_slot_frees_then_relocks() {
        let cur = std::sync::atomic::AtomicU32::new(SLOTS);
        let mut unlocks = 0u32;
        let mut locks = 0u32;
        let got = wait_for_room(
            || cur.load(Ordering::Relaxed),
            || {
                unlocks += 1;
                if unlocks == 2 {
                    cur.store(SLOTS - 1, Ordering::Relaxed);
                }
            },
            || locks += 1,
            |_| {},
            Duration::from_secs(1),
        );
        assert_eq!(got, SLOTS - 1);
        assert_eq!(unlocks, 2);
        assert_eq!(locks, 2);
    }

    #[test]
    fn read_offsets_target_ring_count() {
        for r in &READS {
            let disp = i32::from_le_bytes(r.bytes[2..].try_into().unwrap()) as isize;
            assert_eq!((r.at + 6).wrapping_add_signed(disp), COUNT_RVA);
        }
    }
}
