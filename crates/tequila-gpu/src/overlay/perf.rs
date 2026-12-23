//! The TEQUILA performance overlay (`F8`), in a corner of the output:
//! - Press 1 (**Full / `Size::Medium`**): complete hardware + frame pacing +
//!   memory pools + crucial applied settings (`RT`, `upscaler`, `mode`,
//!   `resolution`, `frame gen`, `ANTI-LAG 2`, `pipelines`) and `version: TEQUILA <release>`.
//! - Press 2 (**Mini / `Size::Small`**): compact 1-line bar (`FPS`, `ms`, `1%`, `L1`).
//! - Press 3 (**Off / `Size::Off`**): hidden.
//!
//! **Zero-spike Present architecture:**
//! - Hidden: `frame()` checks one relaxed atomic (and polls F8 at most every 100 ms).
//! - Shown: `frame()` ONLY appends one `f32` frame time into a tiny staging vector
//!   and drains it every **500 ms** (2 Hz) to a dedicated background worker thread.
//!   All `GlobalMemoryStatusEx`, `GetProcessMemoryInfo`, DXGI `QueryVideoMemoryInfo`,
//!   `hostmem::now()`, `frame_lows_into` (reusing a scratch buffer), `Panel::fit`,
//!   and bitmap rasterization execute completely off the Present thread.

use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};

/// The panel's size: off, full (medium), or mini (small).
/// F9 cycles `Off -> Full (Medium) -> Mini (Small) -> Off` so a single tap
/// opens the complete telemetry + applied-settings panel immediately.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Size {
    Off = 0,
    Medium = 1,
    Small = 2,
}

impl Size {
    pub fn of(n: u32) -> Size {
        match n % 3 {
            1 => Size::Medium,
            2 => Size::Small,
            _ => Size::Off,
        }
    }
}

/// Presses of F9 so far (the size is this modulo 3, [`Size::of`]), with the environment's start
/// size; [`UNREAD`] until the environment was read.
static TOGGLES: AtomicU32 = AtomicU32::new(UNREAD);
const UNREAD: u32 = u32::MAX;

/// [`TOGGLES`], read from the environment the first time.
fn toggles() -> u32 {
    let t = TOGGLES.load(Ordering::Acquire);
    if t != UNREAD {
        return t;
    }
    let start = match std::env::var("TEQUILA_PERF_OVERLAY").unwrap_or_default().trim().to_ascii_lowercase().as_str() {
        "" | "0" | "off" => Size::Off,
        "mini" | "small" => Size::Small,
        _ => Size::Medium,
    };
    let _ = TOGGLES.compare_exchange(UNREAD, start as u32, Ordering::AcqRel, Ordering::Acquire);
    TOGGLES.load(Ordering::Acquire)
}

/// The panel's size now.
pub fn size() -> Size {
    Size::of(toggles())
}

/// Whether F9 is held, as last seen.
static HELD: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// F9 seen held or not (by the title's input or by [`poll_key`]): a press shows the next size.
pub fn key(held: bool) {
    if HELD.swap(held, Ordering::AcqRel) != held && held {
        toggle();
    }
}

/// F8 read while the game's window has the focus, at most every [`POLL_EVERY_MS`].
fn poll_key() {
    #[cfg(feature = "diagnostics")]
    if crate::passrec::on() {
        return;
    }
    static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    static LAST: AtomicU64 = AtomicU64::new(0);
    let now = START.get_or_init(std::time::Instant::now).elapsed().as_millis() as u64 + 1;
    let last = LAST.load(Ordering::Relaxed);
    if last != 0 && now - last < POLL_EVERY_MS {
        return;
    }
    LAST.store(now, Ordering::Relaxed);
    use windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;
    use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};
    let mut pid = 0u32;
    // SAFETY: plain queries of the foreground window and the key's state.
    let ours = unsafe {
        let window = GetForegroundWindow();
        !window.is_invalid() && GetWindowThreadProcessId(window, Some(&mut pid)) != 0 && pid == std::process::id()
    };
    if ours {
        // SAFETY: as above. (VK_F8 = 0x77; F9 is the interactive Run Menu.)
        key(unsafe { GetAsyncKeyState(0x77) } as u16 & 0x8000 != 0);
    }
}

/// The time between two readings of F8 by [`poll_key`] (10 Hz cuts idle Win32
/// syscall overhead in half while remaining instant for human presses).
const POLL_EVERY_MS: u64 = 100;

/// The next size: Full (Medium) -> Mini (Small) -> Off -> Full.
pub fn toggle() {
    toggles();
    let _sampler = sampler::lock();
    let now = Size::of(TOGGLES.fetch_add(1, Ordering::AcqRel).wrapping_add(1));
    if now != Size::Medium {
        sampler::stop_unlocked();
    }
    if now == Size::Off {
        super::hide_corner();
    }
    super::painted::sized(now);
}

/// Shows the panel at `size` from now on (the settings menu).
pub fn set_size(size: Size) {
    let t = toggles();
    let _sampler = sampler::lock();
    let ahead = (size as u32 + 3 - t % 3) % 3;
    if ahead == 0 {
        return;
    }
    TOGGLES.store(t + ahead, Ordering::Release);
    if size != Size::Medium {
        sampler::stop_unlocked();
    }
    if size == Size::Off {
        super::hide_corner();
    }
    super::painted::sized(size);
}

/// Sessions of the panel so far: one more each time it shows after being off.
fn session_id(t: u32) -> u32 {
    t / 3
}

/// Frame generation now: frames shown for each of the title's (0: off), its name, whether it is
/// AMD's, and whether Streamline presents the generated frames.
pub(super) fn generation() -> (u32, &'static str, bool, bool) {
    match crate::dlssfg::running() {
        Some(g) => (
            crate::dlssfg::generated_each() + 1,
            g.name(),
            matches!(g, crate::dlssfg::Generator::Fsr),
            false,
        ),
        None => (0, "", false, false),
    }
}

/// Swap chain presents so far, on either path.
static PRESENTS: AtomicU64 = AtomicU64::new(0);

/// A swap chain present was made.
pub(crate) fn presented() {
    PRESENTS.fetch_add(1, Ordering::Relaxed);
}

/// The frame line's figures of its last second, as f32 bits (NaN before the first).
static BUSY: AtomicU32 = AtomicU32::new(u32::MAX);
static COPIED: AtomicU32 = AtomicU32::new(u32::MAX);
static LAST_FPS_BITS: AtomicU32 = AtomicU32::new(u32::MAX);

/// Snapshot of live runtime telemetry for UI overlays and VRAM guardrails.
#[derive(Clone, Debug, Default)]
pub struct LiveTelemetry {
    pub fps: Option<f64>,
    pub gpu_busy: Option<f32>,
    pub vram_used: u64,
    pub vram_budget: u64,
    pub shared_used: u64,
    pub dedicated_bytes: u64,
    pub adapter_name: Option<String>,
    pub is_intel: bool,
}

/// Reads current telemetry without lazily creating a D3D12 host device.
pub fn live_telemetry() -> LiveTelemetry {
    let fps_raw = f32::from_bits(LAST_FPS_BITS.load(Ordering::Relaxed));
    let fps = (!fps_raw.is_nan() && fps_raw > 0.0).then_some(f64::from(fps_raw));
    let busy_raw = f32::from_bits(BUSY.load(Ordering::Relaxed));
    let gpu_busy = (!busy_raw.is_nan()).then_some(busy_raw.clamp(0.0, 100.0));
    let (vram_used, vram_budget, shared_used, dedicated_bytes) = crate::host::host_if_ready()
        .map(|h| {
            let ded = h.adapter_memory();
            match h.video_memory_groups() {
                Some(g) => (g[0][1], g[0][0], g[1][1], ded),
                None => (0, 0, 0, ded),
            }
        })
        .unwrap_or((0, 0, 0, 0));
    let (adapter_name, _) = crate::host::adapter_info();
    let is_intel = crate::host::is_intel() || crate::host::is_intel_vendor();
    LiveTelemetry {
        fps,
        gpu_busy,
        vram_used,
        vram_budget,
        shared_used,
        dedicated_bytes,
        adapter_name,
        is_intel,
    }
}

/// The frame line's figures of the second just counted (`host`'s meter).
pub(crate) fn second(busy_percent: Option<f64>, copied_mb: f64) {
    BUSY.store(
        (busy_percent.unwrap_or(f64::NAN) as f32).to_bits(),
        Ordering::Relaxed,
    );
    COPIED.store((copied_mb as f32).to_bits(), Ordering::Relaxed);
}

pub(crate) use sampler::frame;

/// Zero-allocation frame-lows calculation using a caller-owned `scratch` buffer:
/// returns `[1% low ms, 0.1% low ms, longest ms]` once at least 100 frames exist.
pub(super) fn frame_lows_into(
    scratch: &mut Vec<f32>,
    times: impl ExactSizeIterator<Item = f32>,
) -> Option<[f32; 3]> {
    let count = times.len();
    if count < 100 {
        return None;
    }
    scratch.clear();
    scratch.extend(times);
    let one = count.div_ceil(100);
    let tenth = count.div_ceil(1000);
    let descending = |a: &f32, b: &f32| b.total_cmp(a);
    scratch.select_nth_unstable_by(one - 1, descending);
    let tail = &mut scratch[..one];
    tail.sort_unstable_by(descending);
    Some([
        tail.iter().sum::<f32>() / one as f32,
        tail[..tenth].iter().sum::<f32>() / tenth as f32,
        tail[0],
    ])
}

#[cfg(test)]
pub(super) fn frame_lows(times: impl ExactSizeIterator<Item = f32>) -> Option<[f32; 3]> {
    let mut scratch = Vec::with_capacity(times.len());
    frame_lows_into(&mut scratch, times)
}

#[cfg(test)]
#[test]
fn frame_lows_match_the_sorted_tail_across_cutoffs_and_ties() {
    for n in [0usize, 99, 100, 101, 200, 999, 1000, 1001, 3600] {
        let mut times: Vec<_> = (0..n).map(|i| (i * 37 % 53 + 5) as f32).collect();
        let got = frame_lows(times.iter().copied());
        if n < 100 {
            assert_eq!(got, None);
            continue;
        }
        times.sort_by(|a, b| b.total_cmp(a));
        let mean = |k: usize| times[..k].iter().sum::<f32>() / k as f32;
        assert_eq!(got, Some([mean(n.div_ceil(100)), mean(n.div_ceil(1000)), times[0]]));
    }
}

mod sampler {
    use std::collections::VecDeque;
    use std::sync::mpsc::{Receiver, Sender};
    use std::sync::{Mutex, MutexGuard, OnceLock};
    use std::time::{Duration, Instant};

    use super::super::{Band, Panel, Row, Span, Tone};
    use super::{BUSY, COPIED, Ordering, PRESENTS, Size, TOGGLES, session_id, toggles};
    use crate::hostmem::{Place, Pool};

    const COLUMNS: u16 = 32;
    fn graph(columns: u16) -> usize {
        usize::from(columns) * 4
    }
    /// Refresh cadence: 500 ms (2 Hz) cuts CPU & OS/DXGI query overhead in half
    /// vs. 250 ms while keeping every telemetry figure crisp and readable.
    const REFRESH: Duration = Duration::from_millis(500);
    const RATE_OVER_MS: f32 = 1000.0;
    const LOWS_OVER_MS: f32 = 60_000.0;
    const PRESENT_SAMPLES: usize = 3;
    /// A counter (RT builds, upscaler dispatches) that moved within this window
    /// is treated as active.
    const LIVE: Duration = Duration::from_secs(1);

    /// A count kept elsewhere that grows while something runs, and when the
    /// panel last saw it move.
    struct Seen {
        count: u64,
        moved: Option<Instant>,
    }

    impl Seen {
        fn new(count: u64) -> Self {
            Seen { count, moved: None }
        }

        fn live(&mut self, count: u64, now: Instant) -> bool {
            if count != self.count {
                (self.count, self.moved) = (count, Some(now));
            }
            self.moved.is_some_and(|at| now.duration_since(at) < LIVE)
        }
    }

    struct MediumBatch {
        session: u32,
        now: Instant,
        presents: u64,
        samples: Vec<f32>,
    }

    /// Minimal Present-thread staging state: zero syscalls, zero sorting, zero rasterization.
    pub(super) struct PresentSampler {
        session: u32,
        last: Instant,
        refreshed: Option<Instant>,
        pending: Vec<f32>,
        to_worker: Sender<MediumBatch>,
    }

    static SAMPLER: Mutex<Option<PresentSampler>> = Mutex::new(None);
    static WORKER_GATE: Mutex<()> = Mutex::new(());

    pub(super) fn lock() -> MutexGuard<'static, Option<PresentSampler>> {
        SAMPLER.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub(super) fn stop_unlocked() {
        let _gate = WORKER_GATE.lock().unwrap_or_else(|e| e.into_inner());
    }

    fn spawn_worker() -> Sender<MediumBatch> {
        let (to, from) = std::sync::mpsc::channel::<MediumBatch>();
        let _ = std::thread::Builder::new()
            .name("tequila-f9-full".into())
            .spawn(move || worker_loop(from));
        to
    }

    /// One of the title's frames reached the host's present (on either path).
    pub(crate) fn frame() {
        super::poll_key();
        let size = Size::of(toggles());
        if size == Size::Off {
            return;
        }
        if size == Size::Small {
            super::super::painted::frame(PRESENTS.load(Ordering::Relaxed));
            return;
        }
        let mut held = lock();
        let t = TOGGLES.load(Ordering::Acquire);
        if Size::of(t) != Size::Medium {
            *held = None;
            return;
        }
        let now = Instant::now();
        let cur_session = session_id(t);
        if held.as_ref().is_none_or(|s| s.session != cur_session) {
            *held = Some(PresentSampler {
                session: cur_session,
                last: now,
                refreshed: None,
                pending: Vec::with_capacity(64),
                to_worker: spawn_worker(),
            });
        }
        let s = held.as_mut().expect("made above");
        if s.refreshed.is_some() {
            let ms = now.duration_since(s.last).as_secs_f32() * 1000.0;
            s.pending.push(ms);
        }
        s.last = now;
        if s.refreshed.is_some_and(|at| now.duration_since(at) < REFRESH) {
            return;
        }
        s.refreshed = Some(now);
        let samples = std::mem::replace(&mut s.pending, Vec::with_capacity(64));
        let _ = s.to_worker.send(MediumBatch {
            session: cur_session,
            now,
            presents: PRESENTS.load(Ordering::Relaxed),
            samples,
        });
    }

    /// Off-Present worker owning all history rings, scratch sort buffer, OS/DXGI
    /// memory queries, applied-settings state, `Panel` layout, and bitmap rasterization.
    struct MediumWorker {
        session: u32,
        times: VecDeque<f32>,
        minute: VecDeque<f32>,
        minute_ms: f32,
        presents: VecDeque<(Instant, u64)>,
        columns: u16,
        scratch: Vec<f32>,
        rt: Seen,
        upscales: Seen,
    }

    impl MediumWorker {
        fn new(session: u32) -> Self {
            Self {
                session,
                times: VecDeque::with_capacity(graph(COLUMNS) + 1),
                minute: VecDeque::with_capacity(4096),
                minute_ms: 0.0,
                presents: VecDeque::with_capacity(PRESENT_SAMPLES + 1),
                columns: COLUMNS,
                scratch: Vec::with_capacity(4096),
                rt: Seen::new(crate::rt::activity().0),
                upscales: Seen::new(crate::dlss::last_upscale().0),
            }
        }

        fn ingest(&mut self, batch: MediumBatch) -> Instant {
            if batch.session != self.session {
                *self = Self::new(batch.session);
            }
            for ms in batch.samples {
                self.times.push_back(ms);
                while self.times.len() > graph(self.columns) {
                    self.times.pop_front();
                }
                self.minute.push_back(ms);
                self.minute_ms += ms;
                while self.minute.len() > 1 && self.minute_ms - self.minute[0] >= LOWS_OVER_MS {
                    self.minute_ms -= self.minute.pop_front().unwrap_or(0.0);
                }
            }
            self.presents.push_back((batch.now, batch.presents));
            if self.presents.len() > PRESENT_SAMPLES {
                self.presents.pop_front();
            }
            batch.now
        }
    }

    fn worker_loop(from: Receiver<MediumBatch>) {
        let mut w = MediumWorker::new(u32::MAX);
        while let Ok(batch) = from.recv() {
            let mut now = w.ingest(batch);
            while let Ok(newer) = from.try_recv() {
                now = w.ingest(newer);
            }
            if Size::of(TOGGLES.load(Ordering::Acquire)) != Size::Medium {
                continue;
            }
            let panel = w.panel(now).fit(w.columns);
            w.columns = panel.columns;
            let (out_w, out_h) = super::super::last_output();
            if let Some((pic, inset)) = super::super::rasterize_corner_panel(&panel, out_w, out_h) {
                let _gate = WORKER_GATE.lock().unwrap_or_else(|e| e.into_inner());
                if Size::of(TOGGLES.load(Ordering::Acquire)) == Size::Medium {
                    super::super::show_ready_in_corner(pic, inset, (out_w, out_h));
                }
            }
        }
    }

    fn span(column: u16, text: impl Into<String>, tone: Tone) -> Span {
        Span {
            column,
            text: text.into(),
            tone,
        }
    }

    fn right(text: impl Into<String>, tone: Tone) -> Span {
        let text = text.into();
        span(COLUMNS.saturating_sub(tequila_core::i18n::display_width(&text) as u16), text, tone)
    }

    fn fit(text: &str, width: usize) -> String {
        let mut used = 0;
        text.chars()
            .take_while(|&c| {
                used += tequila_core::i18n::char_width(c);
                used <= width
            })
            .collect()
    }

    fn pair(name: &str, name_tone: Tone, value: impl Into<String>, tone: Tone) -> Row {
        let value = value.into();
        let room = usize::from(COLUMNS).saturating_sub(tequila_core::i18n::display_width(&value) + 1);
        Row {
            band: Band::Plain,
            spans: vec![span(0, fit(name, room), name_tone), right(value, tone)],
        }
    }

    fn line(label: &str, value: impl Into<String>, tone: Tone) -> Row {
        pair(label, Tone::Dim, value, tone)
    }

    fn device(name: &str, value: String) -> Row {
        let room = usize::from(COLUMNS).saturating_sub(tequila_core::i18n::display_width(&value) + 1);
        let name = match name.split_once(' ') {
            Some((maker, rest))
                if tequila_core::i18n::display_width(name) > room
                    && matches!(maker, "AMD" | "Intel" | "NVIDIA") =>
            {
                rest
            }
            _ => name,
        };
        pair(name, Tone::Text, value, Tone::Value)
    }

    fn bare(name: &str) -> String {
        let name = name.replace("(R)", "").replace("(TM)", "").replace("(tm)", "");
        let name = [" @", " w/", " with "]
            .iter()
            .fold(name.as_str(), |n, &cut| n.split(cut).next().unwrap_or(n));
        let ordinal = |w: &str| {
            ["st", "nd", "rd", "th"].iter().any(|s| {
                w.strip_suffix(s)
                    .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
            })
        };
        name.split_whitespace()
            .filter(|w| !w.ends_with("-Core") && !matches!(*w, "Processor" | "CPU" | "Gen") && !ordinal(w))
            .collect::<Vec<_>>()
            .join(" ")
    }

    fn cpu_name() -> &'static str {
        static NAME: OnceLock<String> = OnceLock::new();
        NAME.get_or_init(|| {
            use std::arch::x86_64::__cpuid;
            #[allow(unused_unsafe)]
            let cpuid = |leaf: u32| unsafe { __cpuid(leaf) };
            if cpuid(0x8000_0000).eax < 0x8000_0004 {
                return "CPU".to_owned();
            }
            let raw: Vec<u8> = (0x8000_0002u32..=0x8000_0004)
                .flat_map(|leaf| {
                    let r = cpuid(leaf);
                    [r.eax, r.ebx, r.ecx, r.edx].into_iter().flat_map(u32::to_le_bytes)
                })
                .take_while(|&b| b != 0)
                .collect();
            let name = bare(&String::from_utf8_lossy(&raw));
            if name.is_empty() { "CPU".to_owned() } else { name }
        })
    }

    fn gpu_name() -> Option<&'static str> {
        static NAME: OnceLock<String> = OnceLock::new();
        if let Some(name) = NAME.get() {
            return Some(name);
        }
        let name = bare(&crate::host::host()?.adapter_name());
        let name = name
            .strip_prefix("AMD ")
            .or_else(|| name.strip_prefix("NVIDIA "))
            .unwrap_or(&name);
        Some(NAME.get_or_init(|| if name.is_empty() { "GPU".to_owned() } else { name.to_owned() }))
    }

    fn ram() -> Option<(u32, u64, u64)> {
        use windows_sys::Win32::System::SystemInformation::{
            GetPhysicallyInstalledSystemMemory, GlobalMemoryStatusEx, MEMORYSTATUSEX,
        };
        // SAFETY: plain data filled by GlobalMemoryStatusEx.
        let mut m: MEMORYSTATUSEX = unsafe { std::mem::zeroed() };
        m.dwLength = size_of::<MEMORYSTATUSEX>() as u32;
        if unsafe { GlobalMemoryStatusEx(&mut m) } == 0 {
            return None;
        }
        static INSTALLED: OnceLock<u64> = OnceLock::new();
        let installed = *INSTALLED.get_or_init(|| {
            let mut kb = 0u64;
            if unsafe { GetPhysicallyInstalledSystemMemory(&mut kb) } != 0 {
                kb << 10
            } else {
                0
            }
        });
        let installed = if installed > 0 { installed } else { m.ullTotalPhys };
        Some((m.dwMemoryLoad, m.ullTotalPhys.saturating_sub(m.ullAvailPhys), installed))
    }

    fn session_elapsed() -> Option<String> {
        use windows_sys::Win32::Foundation::FILETIME;
        use windows_sys::Win32::System::SystemInformation::GetSystemTimePreciseAsFileTime;
        use windows_sys::Win32::System::Threading::{GetCurrentProcess, GetProcessTimes};
        let ticks = |t: FILETIME| (u64::from(t.dwHighDateTime) << 32) | u64::from(t.dwLowDateTime);
        static STARTED: OnceLock<Option<u64>> = OnceLock::new();
        let started = (*STARTED.get_or_init(|| {
            let zero = FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 };
            let (mut created, mut exited, mut kernel, mut user) = (zero, zero, zero, zero);
            let ok = unsafe {
                GetProcessTimes(
                    GetCurrentProcess(),
                    &mut created,
                    &mut exited,
                    &mut kernel,
                    &mut user,
                )
            } != 0;
            ok.then(|| ticks(created))
        }))?;
        let mut now = FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 };
        // SAFETY: valid out pointer.
        unsafe { GetSystemTimePreciseAsFileTime(&mut now) };
        let s = ticks(now).saturating_sub(started) / 10_000_000;
        Some(format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60))
    }

    fn fsr(version: Option<String>) -> String {
        let Some(mut v) = version else { return "FSR".to_owned() };
        let int8 = crate::ffx::is_int8() && v.starts_with('4');
        for suffix in ["-igpu-r3-cyboman", "-r3-cyboman", "-igpu-r2-cyboman", "-r2-cyboman", "-cyboman"] {
            if let Some(trimmed) = v.strip_suffix(suffix) {
                v = trimmed.to_owned();
                break;
            }
        }
        match v
            .split('.')
            .next()
            .filter(|m| !m.is_empty() && m.bytes().all(|b| b.is_ascii_digit()))
        {
            Some(major) if int8 => format!("FSR {major} INT8 ({v})"),
            Some(major) => format!("FSR {major} ({v})"),
            None if int8 => format!("FSR INT8 ({v})"),
            None => format!("FSR ({v})"),
        }
    }

    fn xess(version: Option<String>) -> String {
        let Some(v) = version else { return "XeSS".to_owned() };
        match v
            .split('.')
            .next()
            .filter(|m| !m.is_empty() && m.bytes().all(|b| b.is_ascii_digit()))
        {
            Some(major) => format!("XeSS {major} ({v})"),
            None => format!("XeSS ({v})"),
        }
    }

    const MODES: [(f64, &str); 6] = [
        (1.0, "menu.choice.native"),
        (0.77, "menu.choice.ultra_quality"),
        (2.0 / 3.0, "menu.choice.quality"),
        (0.58, "menu.choice.balanced"),
        (0.5, "menu.choice.performance"),
        (1.0 / 3.0, "menu.choice.ultra_performance"),
    ];
    const MODE_NEAR_PIXELS: f64 = 8.5;

    fn mode_key(render: u32, output: u32) -> Option<&'static str> {
        let part = f64::from(render) / f64::from(output.max(1));
        let near = MODE_NEAR_PIXELS / f64::from(output.max(1));
        MODES.iter().find(|m| (m.0 - part).abs() <= near).map(|m| m.1)
    }

    fn rate_and_time(ms: f32) -> String {
        let time = if ms < 99.95 { format!("{ms:.1}") } else { format!("{ms:.0}") };
        format!("{:>3.0} fps {time:>6} ms", 1000.0 / ms.max(0.001))
    }

    fn gb(bytes: u64) -> f64 {
        bytes as f64 / f64::from(1u32 << 30)
    }

    fn size(bytes: u64) -> String {
        if bytes >= 1 << 30 {
            format!("{:.1} GB", gb(bytes))
        } else {
            format!("{} MB", bytes >> 20)
        }
    }

    fn colour(pool: Pool) -> [u8; 3] {
        match pool {
            Pool::Streamed => [86, 156, 255],
            Pool::Textures => [255, 146, 72],
            Pool::Copies => [96, 206, 124],
            Pool::FedHeap => [236, 206, 76],
            Pool::Geometry => [184, 124, 255],
            Pool::RayTracing => [255, 98, 124],
            Pool::Bind => [80, 214, 214],
            Pool::FrameGen => [244, 124, 206],
            Pool::Sharpen => [140, 232, 176],
            Pool::Upload => [168, 196, 92],
            Pool::ReadBack => [204, 164, 126],
            Pool::Diagnostics => [164, 164, 196],
            Pool::AliasPool => [226, 232, 120],
        }
    }

    const GENERATED: [u8; 3] = [132, 204, 148];
    const FREE: [u8; 3] = [112, 132, 162];
    const OTHER: [u8; 3] = [136, 140, 150];
    const UNNAMED: [u8; 3] = [84, 92, 110];
    const ROW_LEAST: u64 = 64 << 20;

    fn memory(rows: &mut Vec<Row>, budget: u64, used: u64) {
        let a = crate::hostmem::now();
        let mut parts: Vec<(&str, u64, [u8; 3])> = a
            .largest(Place::Card)
            .into_iter()
            .map(|(p, bytes)| (p.name(), bytes, colour(p)))
            .collect();
        if a.free[Place::Card as usize] > 0 {
            parts.push((tequila_core::i18n::text("perf.heaps_free"), a.free[Place::Card as usize], FREE));
        }
        parts.sort_by_key(|&(_, bytes, _)| std::cmp::Reverse(bytes));
        let named = a.total(Place::Card);
        let unnamed = used.saturating_sub(named);
        let scale = budget.max(used).max(named).max(1);
        let share = |bytes: u64| (u128::from(bytes) * u128::from(u16::MAX) / u128::from(scale)) as u16;
        let meter = |parts: Vec<(u16, [u8; 3])>, mark: Option<u16>, thick: u8| Row {
            band: Band::Meter { parts, mark, thick },
            spans: Vec::new(),
        };
        let stacked = parts
            .iter()
            .map(|&(_, bytes, c)| (share(bytes), c))
            .chain([(share(unnamed), UNNAMED)])
            .collect();
        rows.push(meter(stacked, Some(share(budget)), 4));
        if unnamed > 0 {
            let at = parts.iter().position(|p| p.1 < unnamed).unwrap_or(parts.len());
            parts.insert(at, (tequila_core::i18n::text("perf.unnamed_vram"), unnamed, UNNAMED));
        }
        let small: u64 = parts.iter().filter(|p| p.1 < ROW_LEAST).map(|p| p.1).sum();
        parts.retain(|p| p.1 >= ROW_LEAST);
        if small > 0 {
            parts.push((tequila_core::i18n::text("perf.smaller_pools"), small, OTHER));
        }
        for (name, bytes, c) in parts {
            let tone = if c == UNNAMED { Tone::Dim } else { Tone::Rgb(c) };
            let spans = vec![span(0, name, tone), right(size(bytes), Tone::Text)];
            rows.push(Row { band: Band::Plain, spans });
            rows.push(meter(vec![(share(bytes), c)], None, 2));
        }
    }

    impl MediumWorker {
        fn panel(&mut self, now: Instant) -> Panel {
            let each = crate::dlssfg::generated_each();
            let shown = match (self.presents.front(), self.presents.back()) {
                (Some(&(t0, c0)), Some(&(t1, c1))) if each > 0 && t1 > t0 => {
                    let rate = (c1 - c0) as f64 / t1.duration_since(t0).as_secs_f64();
                    let amd_proxy = crate::fsrfg::proxy()
                        && crate::dlssfg::running() == Some(crate::dlssfg::Generator::Fsr);
                    Some(if amd_proxy {
                        rate * f64::from(each + 1)
                    } else {
                        rate
                    })
                }
                _ => None,
            };
            let (mut n, mut sum) = (0u32, 0.0f32);
            for &ms in self.times.iter().rev() {
                if sum >= RATE_OVER_MS {
                    break;
                }
                (n, sum) = (n + 1, sum + ms);
            }
            let longest = self.times.iter().copied().fold(0.0f32, f32::max);
            let mut head = Vec::new();
            if n > 0 {
                let fps_val = n as f32 * 1000.0 / sum;
                super::LAST_FPS_BITS.store(fps_val.to_bits(), Ordering::Relaxed);
                let rate = format!("{fps_val:.0}");
                let mut after = rate.chars().count() as u16 * 2 + 1;
                head.push(span(0, rate, Tone::Heading));
                if let Some(shown) = shown {
                    let shown = format!("({shown:.0})");
                    let width = shown.chars().count() as u16;
                    head.push(span(after, shown, Tone::Rgb(GENERATED)));
                    after += width + 1;
                }
                head.push(span(after, "fps", Tone::Dim));
                head.push(right(format!("{:.1} ms", sum / n as f32), Tone::Value));
            } else {
                head.push(span(0, "-", Tone::Dim));
                head.push(span(3, "fps", Tone::Dim));
            }

            // Hardware summary, project release, and session timer.
            let mut rows = Vec::new();
            let host = crate::host::host();
            let groups = host.and_then(|h| h.video_memory_groups());
            let proc_ram = crate::host::private_resident();
            let [busy, copied] = [&BUSY, &COPIED].map(|v| f32::from_bits(v.load(Ordering::Relaxed)));
            let frame_time = if n > 0 { format!("{:.1} ms", sum / n as f32) } else { "-".to_owned() };
            rows.push(device(cpu_name(), format!("{:.1} GB  {frame_time}", gb(proc_ram))));
            if let Some((load, used, installed)) = ram() {
                let total = format!("OS RAM ({:.0} GB)", gb(installed));
                rows.push(pair(&total, Tone::Text, format!("{load}%  {:.1} GB", gb(used)), Tone::Value));
            }
            if let Some(name) = gpu_name() {
                let figures = [
                    (!busy.is_nan()).then(|| format!("{busy:.0}%")),
                    groups.map(|g| {
                        let used = crate::cardmem::effective_vram_used(g[0][1], g[1][0]);
                        format!("{:.1} GB", gb(used))
                    }),
                ];
                rows.push(device(name, figures.into_iter().flatten().collect::<Vec<_>>().join("  ")));
            }
            rows.push(line(
                tequila_core::i18n::text("perf.version"),
                format!("TEQUILA {}", option_env!("TEQUILA_VERSION").unwrap_or("source")),
                Tone::Fixed,
            ));
            if let Some(id) = crate::run_info::id() {
                let tag = crate::run_info::tag();
                let run_val = if tag.is_empty() {
                    format!("#{id}")
                } else {
                    format!("#{id} ({tag})")
                };
                rows.push(line("run", run_val, Tone::Fixed));
            }
            if crate::run_info::is_4k_output_test() {
                rows.push(line("mode", "4K OUTPUT TEST".to_owned(), Tone::Fixed));
            }
            if let Some(session) = session_elapsed() {
                rows.push(line(tequila_core::i18n::text("perf.session"), session, Tone::Value));
            }

            // Big FPS + frametime bar graph + 1% / 0.1% / longest lows.
            rows.push(Row { band: Band::Head, spans: head });
            self.scratch.clear();
            self.scratch.extend(self.times.iter().copied());
            self.scratch.sort_by(f32::total_cmp);
            let median = self.scratch.get(self.scratch.len() / 2).copied().unwrap_or(0.0);
            let top = longest.max(1000.0 / 30.0);
            let bars = self
                .times
                .iter()
                .map(|&ms| {
                    let tone = if ms > 1.5 * median { Tone::Fixed } else { Tone::Value };
                    ((ms / top * 255.0).clamp(0.0, 255.0) as u8, tone)
                })
                .collect();
            rows.push(Row {
                band: Band::Bars(bars),
                spans: Vec::new(),
            });
            if let Some([one, tenth, max_ms]) = super::frame_lows_into(&mut self.scratch, self.minute.iter().copied()) {
                rows.push(line(tequila_core::i18n::text("perf.1pct_low"), rate_and_time(one), Tone::Value));
                rows.push(line(tequila_core::i18n::text("perf.01pct_low"), rate_and_time(tenth), Tone::Value));
                rows.push(line(tequila_core::i18n::text("perf.longest"), rate_and_time(max_ms), Tone::Dim));
            } else {
                for key in ["perf.1pct_low", "perf.01pct_low", "perf.longest"] {
                    rows.push(line(tequila_core::i18n::text(key), "-", Tone::Dim));
                }
            }

            // Optional Intel PresentMon ETW telemetry (polled off-Present when PresentMonService runs).
            if let Some(pm) = crate::presentmon::live_stats() {
                let pct = if pm.frame_ms > 0.0 {
                    (pm.gpu_busy_ms * 100.0 / pm.frame_ms).clamp(0.0, 100.0)
                } else {
                    0.0
                };
                let pm_tone = if pct >= 90.0 { Tone::Fixed } else { Tone::Value };
                rows.push(line("PM GPU", format!("{:.1} ms ({pct:.0}%)", pm.gpu_busy_ms), pm_tone));
                rows.push(line("PM CPU", format!("{:.1} ms  w {:.1}", pm.cpu_busy_ms, pm.cpu_wait_ms), Tone::Value));
                rows.push(line("PM Disp", format!("{:.1} ms  {}", pm.display_latency_ms, pm.present_mode_short), Tone::Value));
            }
            if let (true, frames) = crate::presentmon::csv_status() {
                rows.push(line("PM CSV", format!("REC ({frames} f)"), Tone::Rgb(GENERATED)));
            }

            // GPU, RAM, VRAM / UMA L1 & memory pool breakdown.
            if !copied.is_nan() {
                let busy_s = if busy.is_nan() { "-".to_owned() } else { format!("{busy:.0}%") };
                rows.push(line("GPU", format!("{busy_s}  {copied:.0} MB/frame"), Tone::Value));
            }
            if let Some(ram_cap) = crate::cardmem::ram_budget_bytes() {
                let ram_tone = if proc_ram > ram_cap { Tone::Fixed } else { Tone::Value };
                rows.push(line("RAM", format!("{:.1} / {:.1} GB", gb(proc_ram), gb(ram_cap)), ram_tone));
            } else {
                rows.push(line("RAM", format!("{:.1} GB", gb(proc_ram)), Tone::Value));
            }
            if let Some(g) = groups {
                let vram_used = crate::cardmem::effective_vram_used(g[0][1], g[1][0]);
                let (budget, target) =
                    crate::cardmem::figures().map_or((g[0][0], g[0][0]), |f| (f.budget, f.target()));
                let vram_tone = if vram_used > budget { Tone::Fixed } else { Tone::Value };
                let vram_label = if crate::cardmem::uma_mode() {
                    "UMA GPU"
                } else if host.is_some_and(|h| h.is_uma()) && !crate::cardmem::has_explicit_budget() {
                    "VRAM L1"
                } else {
                    "VRAM"
                };
                rows.push(line(
                    vram_label,
                    format!("{:.1} / {:.1} / {:.1} GB", gb(vram_used), gb(target), gb(budget)),
                    vram_tone,
                ));
                memory(&mut rows, budget, vram_used);
                if g[1][1] >= 1 << 29 {
                    let over_shared = if g[1][1] > g[1][0] { Tone::Fixed } else { Tone::Value };
                    rows.push(line(
                        tequila_core::i18n::text("perf.shared"),
                        format!("{:.1} / {:.1} GB", gb(g[1][1]), gb(g[1][0])),
                        over_shared,
                    ));
                }
            }

            // Crucial applied settings: RT, upscaler, mode, resolution, frame gen, Anti-Lag 2, pipelines.
            let (builds, host_rt) = crate::rt::activity();
            let (rt, rt_tone) = match (self.rt.live(builds, now), host_rt) {
                (true, _) => ("menu.choice.on", Tone::Rgb(GENERATED)),
                (false, true) => ("perf.rt_idle", Tone::Dim),
                (false, false) => ("menu.choice.off", Tone::Dim),
            };
            rows.push(line("RT", tequila_core::i18n::text(rt), rt_tone));

            let (dispatches, kind, [rw, rh, ow, oh]) = crate::dlss::last_upscale();
            let upscaling = self.upscales.live(dispatches, now);
            let named = |k: u32| match k {
                crate::dlss::FSR => fsr(crate::fsr::version()),
                crate::dlss::DLSS => "DLSS".to_owned(),
                crate::dlss::XESS => xess(crate::xess::version()),
                _ => tequila_core::i18n::text("perf.title_own").to_owned(),
            };
            let told = crate::dlss::told();
            let (upscaler, upscaler_tone) = match told {
                _ if upscaling => (named(kind), Tone::Rgb(GENERATED)),
                crate::dlss::OWN => (named(told), Tone::Value),
                _ => (named(told), Tone::Dim),
            };
            rows.push(line(tequila_core::i18n::text("perf.upscaler"), upscaler, upscaler_tone));
            if upscaling && rw > 0 && ow > 0 {
                let ratio = f64::from(ow) / f64::from(rw);
                let mode = match mode_key(rw, ow) {
                    Some(key) => format!("{} {ratio:.2}x", tequila_core::i18n::text(key)),
                    None => format!("{ratio:.2}x"),
                };
                rows.push(line(tequila_core::i18n::text("perf.mode"), mode, Tone::Value));
                rows.push(line(
                    tequila_core::i18n::text("perf.resolution"),
                    format!("{rw}x{rh} > {ow}x{oh}"),
                    Tone::Value,
                ));
            } else {
                let (out_w, out_h) = super::super::last_output();
                if out_w > 0 && out_h > 0 {
                    rows.push(line(
                        tequila_core::i18n::text("perf.resolution"),
                        format!("{out_w}x{out_h}"),
                        Tone::Value,
                    ));
                }
            }

            let (fg, fg_tone) = match crate::xefg::status() {
                Some((ver, mult)) if !ver.is_empty() => (format!("XeSS FG {ver} {mult}x"), Tone::Rgb(GENERATED)),
                Some((_, mult)) => (format!("XeSS FG {mult}x"), Tone::Rgb(GENERATED)),
                None => match crate::dlssfg::running() {
                    Some(crate::dlssfg::Generator::Fsr) if each > 0 => (
                        format!("{} {}x", fsr(crate::dlssfg::fsr_version_made()), each + 1),
                        Tone::Rgb(GENERATED),
                    ),
                    Some(crate::dlssfg::Generator::Dlss) if each > 0 => {
                        (format!("DLSS {}x", each + 1), Tone::Rgb(GENERATED))
                    }
                    _ => (tequila_core::i18n::text("menu.choice.off").to_owned(), Tone::Dim),
                },
            };
            rows.push(line(tequila_core::i18n::text("perf.frame_gen"), fg, fg_tone));

            {
                use crate::antilag::State;
                match crate::antilag::status() {
                    Some((State::On, paced)) => rows.push(line(
                        "ANTI-LAG 2",
                        format!("{} ({paced})", tequila_core::i18n::text("menu.choice.on")),
                        Tone::Value,
                    )),
                    Some((State::Paused, _)) => rows.push(line("ANTI-LAG 2", "paused (frame gen)", Tone::Dim)),
                    Some((State::Unavailable, _)) => rows.push(line("ANTI-LAG 2", "unavailable", Tone::Dim)),
                    Some((State::Waiting, _)) => rows.push(line("ANTI-LAG 2", "waiting", Tone::Dim)),
                    None => rows.push(line("ANTI-LAG 2", tequila_core::i18n::text("menu.choice.off"), Tone::Dim)),
                }
            }

            let [made, loaded, making, waiting] = crate::pipeline::host_counts();
            rows.push(line(tequila_core::i18n::text("perf.pipelines"), format!("{}", made + loaded), Tone::Value));
            if waiting > 0 {
                let queued = waiting.saturating_sub(making);
                rows.push(line(
                    tequila_core::i18n::text("perf.compiling"),
                    tequila_core::i18n::format("perf.compiling_detail", &[&making, &queued]),
                    Tone::Fixed,
                ));
            }
            Panel { columns: COLUMNS, rows }
        }
    }

    #[cfg(test)]
    mod tests {
        use super::{bare, fsr, mode_key, xess};

        #[test]
        fn names_lose_marks_clock_cores_and_graphics() {
            assert_eq!(bare("AMD Ryzen 5 7600 6-Core Processor          "), "AMD Ryzen 5 7600");
            assert_eq!(bare("13th Gen Intel(R) Core(TM) i7-13700K"), "Intel Core i7-13700K");
            assert_eq!(bare("AMD Ryzen AI Max+ 392 w/ Radeon 8060S"), "AMD Ryzen AI Max+ 392");
        }

        #[test]
        fn fsr_names_its_major_version() {
            assert_eq!(fsr(Some("3.1.6".into())), "FSR 3 (3.1.6)");
            assert_eq!(fsr(Some("4.1.2-exact-igpu-r3-cyboman".into())), "FSR 4 (4.1.2-exact)");
            assert_eq!(fsr(Some("4.1.2l-exact-r3-cyboman".into())), "FSR 4 (4.1.2l-exact)");
            assert_eq!(fsr(None), "FSR");
        }

        #[test]
        fn xess_names_its_major_version() {
            assert_eq!(xess(Some("3.0.2".into())), "XeSS 3 (3.0.2)");
            assert_eq!(xess(None), "XeSS");
        }

        #[test]
        fn mode_key_identifies_standard_fsr_ratios() {
            assert_eq!(mode_key(2560, 3840), Some("menu.choice.quality"));
            assert_eq!(mode_key(1280, 2560), Some("menu.choice.performance"));
        }
    }
}
