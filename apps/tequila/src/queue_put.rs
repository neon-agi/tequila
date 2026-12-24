//! Wait-queue backoff for title queue insertion (build 1.0.2.1).
//!
//! The title's queue insertion takes a slot with one 16-bit counter (`queue+0x12`),
//! writes its entry, then waits with a busy `lock cmpxchg` loop on a second counter
//! (`queue+0x14`) for the preceding slot to open. When a preceding thread is
//! preempted, subsequent inserters burn CPU spinning on the same cores.
//!
//! Replacing the busy wait with a short spin -> yield -> `WaitOnAddress` table
//! keyed by queue and slot preserves exact ordering while letting the preempted
//! thread make progress. Controlled by `TEQUILA_QUEUE_PUT_WAKE` (default on;
//! `0` disables).

use std::sync::atomic::{AtomicU16, AtomicU32, AtomicU64, Ordering};
use std::time::Instant;

use windows_sys::Win32::System::Threading::{WaitOnAddress, WakeByAddressAll};

const RETAIL_BUILD: &str = "b99f876b74d4a77f03af5f878223b27bd647b5c35a79d5decd9f716504239e93";
const SWITCH: &str = "TEQUILA_QUEUE_PUT_WAKE";

const PUT: usize = 0x24_25D0;
const PUT_ENTRY: [u8; 10] = [0x41, 0x56, 0x56, 0x57, 0x55, 0x53, 0x48, 0x83, 0xEC, 0x20];
const WAIT: usize = 0x24_26C3;
const WAIT_BYTES: [u8; 10] = [0x89, 0xF8, 0x66, 0xF0, 0x0F, 0xB1, 0x56, 0x14, 0x75, 0xF6];
const EPILOGUE: [u8; 11] = [0x48, 0x83, 0xC4, 0x20, 0x5B, 0x5D, 0x5F, 0x5E, 0x41, 0x5E, 0xC3];
const FULL_TEST: usize = 0x24_26B9;
const FULL_TEST_BYTES: [u8; 10] = [0x0F, 0xB7, 0x46, 0x10, 0x66, 0x39, 0xD0, 0x75, 0x01, 0xCC];

const SPINS: u32 = 64;
const YIELDS: u32 = 16;
const BED_MS: u32 = 2;

#[repr(align(64))]
struct Bed {
    call: AtomicU32,
    waiters: AtomicU32,
}

struct Beds([Bed; 256]);

static BEDS: Beds = Beds([const { Bed { call: AtomicU32::new(0), waiters: AtomicU32::new(0) } }; 256]);

impl Beds {
    fn slot(&self, counter: usize, place: u16) -> &Bed {
        let mix = (counter >> 4) ^ (counter >> 12);
        &self.0[mix.wrapping_add(usize::from(place)) % self.0.len()]
    }

    fn sleep(&self, counter: &AtomicU16, mine: u16, timeout_ms: u32) {
        let bed = self.slot(counter.as_ptr() as usize, mine);
        bed.waiters.fetch_add(1, Ordering::SeqCst);
        let seen = bed.call.load(Ordering::SeqCst);
        if counter.load(Ordering::SeqCst) != mine {
            // SAFETY: both pointers refer to live 4-byte aligned integers.
            unsafe {
                WaitOnAddress(
                    bed.call.as_ptr().cast(),
                    (&raw const seen).cast(),
                    std::mem::size_of::<u32>(),
                    timeout_ms,
                );
            }
        }
        bed.waiters.fetch_sub(1, Ordering::SeqCst);
    }

    fn wake(&self, counter: &AtomicU16, place: u16) {
        let bed = self.slot(counter.as_ptr() as usize, place);
        if bed.waiters.load(Ordering::SeqCst) != 0 {
            bed.call.fetch_add(1, Ordering::SeqCst);
            // SAFETY: points to a static AtomicU32.
            unsafe { WakeByAddressAll(bed.call.as_ptr().cast()) };
        }
    }
}

static SLEPT: AtomicU64 = AtomicU64::new(0);
static LONGEST_US: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, PartialEq, Eq)]
enum Pause {
    Spin,
    Yield,
    Sleep,
}

fn pause_for(turn: u32) -> Pause {
    if turn < SPINS {
        Pause::Spin
    } else if turn < SPINS + YIELDS {
        Pause::Yield
    } else {
        Pause::Sleep
    }
}

fn in_turn(mut try_open: impl FnMut() -> bool, mut pause: impl FnMut(Pause)) -> u32 {
    let mut turn = 0;
    while !try_open() {
        pause(pause_for(turn));
        turn = turn.saturating_add(1);
    }
    turn
}

extern "system" fn open_in_turn(counter: usize, mine: u32, next: u32) {
    // SAFETY: the title's aligned 16-bit sequence counter at `queue+0x14`.
    let counter = unsafe { &*(counter as *const AtomicU16) };
    let (mine, next) = (mine as u16, next as u16);
    let began = Instant::now();
    let turns = in_turn(
        || counter.compare_exchange(mine, next, Ordering::SeqCst, Ordering::SeqCst).is_ok(),
        |p| match p {
            Pause::Spin => std::hint::spin_loop(),
            Pause::Yield => std::thread::yield_now(),
            Pause::Sleep => BEDS.sleep(counter, mine, BED_MS),
        },
    );
    BEDS.wake(counter, next);
    if turns > SPINS + YIELDS {
        let us = began.elapsed().as_micros().min(u128::from(u64::MAX)) as u64;
        let n = SLEPT.fetch_add(1, Ordering::Relaxed) + 1;
        let longest = LONGEST_US.fetch_max(us, Ordering::Relaxed).max(us);
        if n.is_power_of_two() {
            tracing::info!(
                "queue put: thread waited {:.2} ms for preceding slot ({n} slept waits, longest {:.2} ms; {SWITCH})",
                us as f64 / 1000.0,
                longest as f64 / 1000.0
            );
        }
    }
}

fn stub() -> Vec<u8> {
    let mut s = vec![
        0x44, 0x0F, 0xB7, 0xC2, // movzx r8d, dx
        0x0F, 0xB7, 0xD7, // movzx edx, di
        0x48, 0x8D, 0x4E, 0x14, // lea rcx, [rsi+14h]
        0x48, 0x83, 0xEC, 0x28, // sub rsp, 28h
        0x48, 0xB8, // mov rax, open_in_turn
    ];
    s.extend_from_slice(&(open_in_turn as *const () as u64).to_le_bytes());
    s.extend_from_slice(&[
        0xFF, 0xD0, // call rax
        0x48, 0x83, 0xC4, 0x28, // add rsp, 28h
        0x89, 0xF8, // mov eax, edi
        0xC3, // ret
    ]);
    s
}

pub fn install(blake3_hex: &str, base: usize) {
    if std::env::var_os(SWITCH).is_some_and(|v| v.to_str().map(str::trim) == Some("0")) {
        tracing::info!("queue put: disabled ({SWITCH}=0)");
        return;
    }
    if blake3_hex != RETAIL_BUILD {
        return;
    }
    for (at, bytes) in [
        (PUT, &PUT_ENTRY[..]),
        (FULL_TEST, &FULL_TEST_BYTES[..]),
        (WAIT + WAIT_BYTES.len(), &EPILOGUE[..]),
    ] {
        // SAFETY: read-only verification of the matched retail image.
        let found = unsafe { std::slice::from_raw_parts((base + at) as *const u8, bytes.len()) };
        if found != bytes {
            tracing::warn!("queue put: unexpected bytes at title+{at:#x}; skipped ({SWITCH})");
            return;
        }
    }
    // SAFETY: replaces the exact 10-byte spin loop before title execution starts.
    match unsafe { tequila_loader::call_stub(base + WAIT, &WAIT_BYTES, &stub()) } {
        Ok(()) => tracing::info!("queue put: WaitOnAddress slot wakeup installed ({SWITCH})"),
        Err(e) => tracing::warn!("queue put: install at title+{WAIT:#x} failed: {e}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backoff_spins_yields_then_sleeps() {
        assert_eq!(pause_for(0), Pause::Spin);
        assert_eq!(pause_for(SPINS - 1), Pause::Spin);
        assert_eq!(pause_for(SPINS), Pause::Yield);
        assert_eq!(pause_for(SPINS + YIELDS - 1), Pause::Yield);
        assert_eq!(pause_for(SPINS + YIELDS), Pause::Sleep);
    }

    #[test]
    fn slots_open_strictly_in_order_across_threads() {
        let taken = AtomicU16::new(0);
        let open = AtomicU16::new(0);
        std::thread::scope(|s| {
            for _ in 0..8 {
                s.spawn(|| {
                    for _ in 0..250 {
                        let mine = taken.fetch_add(1, Ordering::SeqCst);
                        open_in_turn(
                            &open as *const AtomicU16 as usize,
                            u32::from(mine),
                            u32::from(mine.wrapping_add(1)),
                        );
                    }
                });
            }
        });
        assert_eq!(open.load(Ordering::SeqCst), 2000);
    }
}
