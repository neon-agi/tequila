//! Frame-job batch context pool sizing and exhaustion wait (build 1.0.2.1).
//!
//! Each parallel batch in the title's task graph draws a context (`0x9660` bytes)
//! from a pool initialized to 3 entries. Under heavy CPU contention on PCs, all 3
//! can be held simultaneously, triggering an `int3` abort at `title+0x8F67E7`.
//!
//! - `TEQUILA_JOB_CONTEXTS`: pool count (default `16`, max `4096`; `0`/`off` keeps
//!   the title's default `3`).
//! - `TEQUILA_JOB_CONTEXT_WAIT`: when a batch still sees the empty sentinel
//!   (`0x1FFFE`), wait up to 5 s for a context to be returned before aborting
//!   (default on; `0`/`off` disables).

use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

const RETAIL_BUILD: &str = "b99f876b74d4a77f03af5f878223b27bd647b5c35a79d5decd9f716504239e93";
const SIZE_SWITCH: &str = "TEQUILA_JOB_CONTEXTS";
const WAIT_SWITCH: &str = "TEQUILA_JOB_CONTEXT_WAIT";

const MAKER_CALL: usize = 0x5AD_A160;
const MAKER_CALL_BYTES: [u8; 5] = [0xE8, 0xDB, 0x4D, 0x5F, 0xFF];
const POOL_NAME_LOAD: usize = 0x5AD_A14D;
const POOL_NAME_LOAD_BYTES: [u8; 6] = [0x41, 0xB8, 0x53, 0x85, 0x86, 0x2B];
const POOL_NAME: u32 = 0x2B86_8553;
const LOOKUP: usize = 0x50C_EF40;
const LOOKUP_ENTRY: [u8; 7] = [0x85, 0xD2, 0x74, 0x2A, 0x41, 0x89, 0xD2];
const CONTEXT_SIZE_LOAD: usize = 0x5AD_A194;
const CONTEXT_SIZE_LOAD_BYTES: [u8; 6] = [0x41, 0xB8, 0x60, 0x96, 0x00, 0x00];
const POOL_STORE: usize = 0x5AD_A1AC;
const POOL_STORE_BYTES: [u8; 7] = [0x48, 0x89, 0x3D, 0x85, 0x0B, 0xED, 0x03];

const TAKE_CHECK: usize = 0x8F_660E;
const TAKE_CHECK_BYTES: [u8; 15] = [
    0x48, 0x8B, 0x41, 0x20, // mov rax, [rcx+20h]
    0x3D, 0xFE, 0xFF, 0x01, 0x00, // cmp eax, 1FFFEh
    0x0F, 0x84, 0xCA, 0x01, 0x00, 0x00, // je +0x1CA (0x8F67E7 int3)
];
const TAKE_JE: usize = 0x8F_6617;
const TAKE_JE_BYTES: [u8; 6] = [0x0F, 0x84, 0xCA, 0x01, 0x00, 0x00];
const ABORT_INT3: usize = 0x8F_67E7;
const NONE_FREE: u32 = 0x1_FFFE;
const WAIT_TIMEOUT: Duration = Duration::from_secs(5);

const DEFAULT_CONTEXTS: u32 = 16;
const MAX_CONTEXTS: u32 = 4096;

static LOOKUP_AT: AtomicUsize = AtomicUsize::new(0);
static ASKED: AtomicUsize = AtomicUsize::new(0);

fn parse_size(value: Option<&str>) -> Result<Option<u32>, String> {
    let Some(v) = value.map(str::trim) else {
        return Ok(Some(DEFAULT_CONTEXTS));
    };
    if ["", "0", "off", "false", "no"]
        .iter()
        .any(|o| o.eq_ignore_ascii_case(v))
    {
        return Ok(None);
    }
    match v.parse::<u32>() {
        Ok(n) => Ok(Some(n.min(MAX_CONTEXTS))),
        Err(_) => Err(format!("{SIZE_SWITCH}={v} is not a valid count (1..={MAX_CONTEXTS}) or 0")),
    }
}

fn contexts_for(title_default: u32, asked: u32) -> u32 {
    if asked == 0 {
        title_default
    } else {
        asked.max(title_default)
    }
}

extern "system" fn pool_size(table: usize, buckets: u32, name: u32, default: u32) -> u32 {
    // SAFETY: verified retail lookup function with identical signature.
    let lookup: extern "system" fn(usize, u32, u32, u32) -> u32 =
        unsafe { std::mem::transmute(LOOKUP_AT.load(Ordering::Acquire)) };
    let count = lookup(table, buckets, name, default);
    if name != POOL_NAME {
        return count;
    }
    let made = contexts_for(count, ASKED.load(Ordering::Relaxed) as u32);
    tracing::info!("job contexts: frame-job batch pool sized to {made} (title default {count}; {SIZE_SWITCH})");
    made
}

extern "system" fn wait_for_free_context(pool: usize) -> u64 {
    let began = Instant::now();
    let mut turn = 0u32;
    loop {
        // SAFETY: `pool+0x20` holds the title's atomic freelist head (index in low 17 bits).
        let head = unsafe { ((pool + 0x20) as *const u64).read_volatile() };
        if (head as u32 & 0x1_FFFF) != NONE_FREE {
            tracing::info!(
                "job contexts: waited {:.2} ms for a free batch context ({WAIT_SWITCH})",
                began.elapsed().as_secs_f64() * 1000.0
            );
            return head;
        }
        if began.elapsed() >= WAIT_TIMEOUT {
            tracing::error!("job contexts: no free batch context after 5 s; aborting ({WAIT_SWITCH})");
            return head;
        }
        if turn < 64 {
            std::hint::spin_loop();
        } else if turn < 128 {
            std::thread::yield_now();
        } else {
            std::thread::sleep(Duration::from_millis(1));
        }
        turn = turn.saturating_add(1);
    }
}

fn wait_stub() -> Vec<u8> {
    // Entry: `ZF` set iff `eax == 0x1FFFE`, `rcx` holds `pool`.
    // Preserves `rcx, rdx, r8, r9, r10, r11` and leaves `rax` with the reloaded head.
    let mut s = vec![
        0x75, 0x00, // jne done (patched below)
        0x51, // push rcx
        0x52, // push rdx
        0x41, 0x50, // push r8
        0x41, 0x51, // push r9
        0x41, 0x52, // push r10
        0x41, 0x53, // push r11
        0x48, 0x83, 0xEC, 0x28, // sub rsp, 28h
        0x48, 0xB8, // mov rax, wait_for_free_context
    ];
    s.extend_from_slice(&(wait_for_free_context as *const () as u64).to_le_bytes());
    s.extend_from_slice(&[
        0xFF, 0xD0, // call rax
        0x48, 0x83, 0xC4, 0x28, // add rsp, 28h
        0x41, 0x5B, // pop r11
        0x41, 0x5A, // pop r10
        0x41, 0x59, // pop r9
        0x41, 0x58, // pop r8
        0x5A, // pop rdx
        0x59, // pop rcx
        0x3D, 0xFE, 0xFF, 0x01, 0x00, // cmp eax, 1FFFEh
        0x75, 0x05, // jne done
        0x48, 0x83, 0xC4, 0x08, // add rsp, 8
        0xCC, // int3
        // done:
        0xC3, // ret
    ]);
    let done_offset = (s.len() - 1 - 2) as u8;
    s[1] = done_offset;
    s
}

pub fn install(blake3_hex: &str, base: usize) {
    let size = match parse_size(std::env::var(SIZE_SWITCH).ok().as_deref()) {
        Ok(s) => s,
        Err(e) => {
            tracing::warn!("job contexts: {e}; keeping title default");
            None
        }
    };
    let wait_on = std::env::var_os(WAIT_SWITCH).is_none_or(|v| {
        let s = v.to_string_lossy();
        !["0", "off", "false", "no"]
            .iter()
            .any(|o| o.eq_ignore_ascii_case(s.trim()))
    });
    if blake3_hex != RETAIL_BUILD {
        return;
    }
    if let Some(n) = size {
        let mut ok = true;
        for (at, bytes) in [
            (POOL_NAME_LOAD, &POOL_NAME_LOAD_BYTES[..]),
            (LOOKUP, &LOOKUP_ENTRY[..]),
            (CONTEXT_SIZE_LOAD, &CONTEXT_SIZE_LOAD_BYTES[..]),
            (POOL_STORE, &POOL_STORE_BYTES[..]),
        ] {
            // SAFETY: read-only check on the matched retail image.
            let found = unsafe { std::slice::from_raw_parts((base + at) as *const u8, bytes.len()) };
            if found != bytes {
                tracing::warn!("job contexts: unexpected bytes at title+{at:#x}; pool size unchanged");
                ok = false;
                break;
            }
        }
        if ok {
            LOOKUP_AT.store(base + LOOKUP, Ordering::Release);
            ASKED.store(n as usize, Ordering::Relaxed);
            // SAFETY: redirects a verified direct call site before title code starts.
            if let Err(e) = unsafe {
                tequila_loader::call_site(
                    base + MAKER_CALL,
                    &MAKER_CALL_BYTES,
                    pool_size as *const () as usize,
                )
            } {
                tracing::warn!("job contexts: call redirect at title+{MAKER_CALL:#x} failed: {e}");
            }
        }
    }
    if wait_on {
        // SAFETY: read-only check on the matched retail image.
        let check = unsafe { std::slice::from_raw_parts((base + TAKE_CHECK) as *const u8, TAKE_CHECK_BYTES.len()) };
        let trap = unsafe { *((base + ABORT_INT3) as *const u8) };
        if check == TAKE_CHECK_BYTES && trap == 0xCC {
            // SAFETY: replaces the exact 6-byte `je` before title execution starts.
            match unsafe { tequila_loader::call_stub(base + TAKE_JE, &TAKE_JE_BYTES, &wait_stub()) } {
                Ok(()) => tracing::info!("job contexts: 5 s exhaustion wait installed ({WAIT_SWITCH})"),
                Err(e) => tracing::warn!("job contexts: wait stub at title+{TAKE_JE:#x} failed: {e}"),
            }
        } else {
            tracing::warn!("job contexts: unexpected take-check bytes; wait stub skipped");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn size_parsing_and_floor() {
        assert_eq!(parse_size(None), Ok(Some(DEFAULT_CONTEXTS)));
        assert_eq!(parse_size(Some("0")), Ok(None));
        assert_eq!(parse_size(Some("off")), Ok(None));
        assert_eq!(parse_size(Some("32")), Ok(Some(32)));
        assert_eq!(parse_size(Some("99999")), Ok(Some(MAX_CONTEXTS)));
        assert!(parse_size(Some("bad")).is_err());
        assert_eq!(contexts_for(3, 16), 16);
        assert_eq!(contexts_for(3, 0), 3);
        assert_eq!(contexts_for(24, 16), 24);
    }

    #[test]
    fn maker_call_and_wait_stub_offsets_match() {
        let rel = i32::from_le_bytes(MAKER_CALL_BYTES[1..].try_into().unwrap()) as isize;
        assert_eq!((MAKER_CALL + 5).wrapping_add_signed(rel), LOOKUP);
        let stub = wait_stub();
        assert_eq!(stub[0], 0x75);
        assert_eq!(2 + stub[1] as usize, stub.len() - 1);
        assert_eq!(*stub.last().unwrap(), 0xC3);
    }
}
