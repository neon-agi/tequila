//! Raw mouse input on a dedicated message-only window thread.
//!
//! Window messages on the title's main window are drained once per frame,
//! which introduces jitter against the camera update. Receiving `WM_INPUT`
//! with `RIDEV_INPUTSINK` on a high-priority message-only window thread
//! captures motion as reports arrive while posting a coalesced nudge message
//! ([`NUDGE`]) back to the title's window so capture transitions still run
//! there. Set `XBOX_MOUSE_THREAD=0` to keep reports on the title's window.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::SystemInformation::GetTickCount64;
use windows_sys::Win32::System::Threading::{
    GetCurrentProcessId, GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_HIGHEST,
};
use windows_sys::Win32::UI::WindowsAndMessaging as wm;

/// Posted to the title's window when the mouse moved. Beside `xbox_gpu::host`'s
/// private messages (`WM_APP + 0x4C`, `+ 0x4D`).
pub(super) const NUDGE: u32 = 0x8000 + 0x4E;
/// A nudge not answered in this long is treated as lost.
const NUDGE_LOST_MS: u64 = 100;

/// When the nudge under way was posted (ms since boot; 0 means none active).
static NUDGED_AT: AtomicU64 = AtomicU64::new(0);

fn nudge_due(at: u64, now: u64) -> bool {
    at == 0 || now.saturating_sub(at) > NUDGE_LOST_MS
}

/// Marks the in-flight nudge as handled by the title's window.
pub(super) fn nudged() {
    NUDGED_AT.store(0, Ordering::Release);
}

/// Returns the dedicated raw-input sink window, starting its thread on first
/// call. Returns `None` when disabled (`XBOX_MOUSE_THREAD=0`) or if creation
/// fails.
pub(super) fn sink() -> Option<HWND> {
    static SINK: OnceLock<usize> = OnceLock::new();
    let hwnd = *SINK.get_or_init(|| {
        if std::env::var("XBOX_MOUSE_THREAD").is_ok_and(|v| v.trim() == "0") {
            return 0;
        }
        let (sender, receiver) = std::sync::mpsc::sync_channel(1);
        let started = std::thread::Builder::new()
            .name("xbox-mouse".into())
            .spawn(move || run(&sender));
        let hwnd = started
            .ok()
            .and_then(|_| receiver.recv_timeout(Duration::from_millis(500)).ok())
            .unwrap_or(0);
        if hwnd == 0 {
            tracing::warn!("mouse: no input thread of our own; the title's window takes the mouse");
        } else {
            tracing::info!("mouse: reports taken on a dedicated thread (XBOX_MOUSE_THREAD=0: title window)");
        }
        hwnd
    });
    (hwnd != 0).then_some(hwnd as HWND)
}

fn run(made: &std::sync::mpsc::SyncSender<usize>) {
    let class: Vec<u16> = "XboxMouseInput\0".encode_utf16().collect();
    // SAFETY: class and message-only window owned by this thread; names are
    // NUL-terminated and outlive the calls.
    let hwnd = unsafe {
        SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_HIGHEST);
        let instance = GetModuleHandleW(std::ptr::null());
        let mut wc: wm::WNDCLASSEXW = std::mem::zeroed();
        wc.cbSize = size_of::<wm::WNDCLASSEXW>() as u32;
        wc.lpfnWndProc = Some(sink_proc);
        wc.hInstance = instance;
        wc.lpszClassName = class.as_ptr();
        wm::RegisterClassExW(&wc);
        wm::CreateWindowExW(
            0,
            class.as_ptr(),
            std::ptr::null(),
            0,
            0,
            0,
            0,
            0,
            wm::HWND_MESSAGE,
            std::ptr::null_mut(),
            instance,
            std::ptr::null(),
        )
    };
    if made.send(hwnd as usize).is_err() || hwnd.is_null() {
        return;
    }
    // SAFETY: plain message loop for this thread's window.
    unsafe {
        let mut message: wm::MSG = std::mem::zeroed();
        while wm::GetMessageW(&mut message, std::ptr::null_mut(), 0, 0) > 0 {
            wm::DispatchMessageW(&message);
        }
    }
}

unsafe extern "system" fn sink_proc(hwnd: HWND, message: u32, wparam: usize, lparam: isize) -> isize {
    if message == wm::WM_INPUT {
        report(lparam);
    }
    // SAFETY: default handler releases the raw-input buffer.
    unsafe { wm::DefWindowProcW(hwnd, message, wparam, lparam) }
}

fn report(lparam: isize) {
    // Ignore reports while another process owns the foreground window.
    // SAFETY: plain Win32 queries.
    let ours = unsafe {
        let mut process = 0;
        wm::GetWindowThreadProcessId(wm::GetForegroundWindow(), &mut process);
        process == GetCurrentProcessId()
    };
    if !ours {
        return;
    }
    let captured = super::capture_hwnd();
    if captured != 0 && super::takes_motion() {
        super::take_raw_motion(lparam);
    }
    let target = if captured != 0 {
        captured
    } else {
        super::raw_input_hwnd()
    };
    // SAFETY: plain Win32 query.
    let now = unsafe { GetTickCount64() };
    if target == 0 || !nudge_due(NUDGED_AT.load(Ordering::Acquire), now) {
        return;
    }
    NUDGED_AT.store(now, Ordering::Release);
    // SAFETY: posting to a window handle; a closed window simply fails.
    if unsafe { wm::PostMessageW(target as HWND, NUDGE, 0, 0) } == 0 {
        nudged();
    }
}

#[cfg(test)]
mod tests {
    use super::{NUDGE_LOST_MS, nudge_due};

    #[test]
    fn one_nudge_at_a_time_and_a_lost_one_is_sent_again() {
        assert!(nudge_due(0, 5_000));
        assert!(!nudge_due(5_000, 5_000));
        assert!(!nudge_due(5_000, 5_000 + NUDGE_LOST_MS));
        assert!(nudge_due(5_000, 5_001 + NUDGE_LOST_MS));
    }
}
