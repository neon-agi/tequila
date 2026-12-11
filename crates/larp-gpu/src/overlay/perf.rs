//! The TEQUILA performance overlay (`F9`), in a corner of the output:
//! - **Small** (`Size::Small`): sleek one-line painted bar (`TEQUILA · FPS · ms · 1% · L1`)
//! - **Medium** (`Size::Medium`): full telemetry panel (FPS, frametime sparkline, 1%/0.1%/max lows,
//!   GPU busy%, resident RAM, UMA L1 / VRAM pool breakdown, pipelines, and `TEQUILA <version>`).
//!
//! **Zero-spike Present architecture:**
//! - Hidden: `frame()` checks one relaxed atomic (and polls F9 at most every 100 ms).
//! - Shown (Small or Medium): `frame()` ONLY records one `f32` frame time into a tiny staging
//!   vector and drains it every **500 ms** (2 Hz) to a dedicated background worker thread.
//!   All `frame_lows` partitioning (reusing a scratch buffer), `GetProcessMemoryInfo`, DXGI
//!   `QueryVideoMemoryInfo`, `hostmem` snapshots, `Panel::fit`, and bitmap rasterization run
//!   completely off the Present thread.

use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};

/// The panel's size: off, small or medium.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Size {
    Off = 0,
    Small = 1,
    Medium = 2,
}

impl Size {
    pub fn of(n: u32) -> Size {
        match n % 3 {
            1 => Size::Small,
            2 => Size::Medium,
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
    let start = match std::env::var("LARP_PERF_OVERLAY").unwrap_or_default().trim().to_ascii_lowercase().as_str() {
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

/// F9 read while the game's window has the focus, at most every [`POLL_EVERY_MS`]: the title does not
/// poll its input at every moment (at the start, while it loads), and a press then was lost.
fn poll_key() {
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
        // SAFETY: as above.
        key(unsafe { GetAsyncKeyState(0x78) } as u16 & 0x8000 != 0);
    }
}

/// The time between two readings of F9 by [`poll_key`] (10 Hz cuts idle Win32
/// syscall overhead in half while remaining instant for human presses).
const POLL_EVERY_MS: u64 = 100;

/// The next size: small, medium, off, and small again.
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

/// Shows the panel at `size` from now on (the settings menu): as F9 would after enough presses.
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

/// Sessions of the panel so far: one more each time it shows after being off, so that its history
/// starts anew then but not from size to size.
fn session(t: u32) -> u32 {
    t / 3
}

/// Frame generation now: frames shown for each of the title's (0: off), its name, whether it is
/// AMD's (one added to each), and whether Streamline presents the generated frames.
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

/// Swap chain presents so far, on either path (the title's frames, and
/// frame generation's own with them).
static PRESENTS: AtomicU64 = AtomicU64::new(0);

/// A swap chain present was made.
pub(crate) fn presented() {
    PRESENTS.fetch_add(1, Ordering::Relaxed);
}

/// The frame line's figures of its last second, as f32 bits (NaN before
/// the first): the card's busy share in percent (NaN too while it is not
/// known), and the megabytes of title memory a frame copied.
static BUSY: AtomicU32 = AtomicU32::new(u32::MAX);
static COPIED: AtomicU32 = AtomicU32::new(u32::MAX);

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

/// Convenience wrapper for tests.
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
    use std::sync::{Mutex, MutexGuard};
    use std::time::{Duration, Instant};

    use super::super::{Band, Panel, Row, Span, Tone};
    use super::{BUSY, COPIED, Ordering, PRESENTS, Size, TOGGLES, session, toggles};
    use crate::hostmem::{Place, Pool};

    const COLUMNS: u16 = 30;
    fn graph(columns: u16) -> usize {
        usize::from(columns) * 4
    }
    /// Refresh cadence: 500 ms (2 Hz) cuts CPU & memory-query overhead in half
    /// compared to 250 ms while keeping live numbers crisp and readable.
    const REFRESH: Duration = Duration::from_millis(500);
    const RATE_OVER_MS: f32 = 1000.0;
    const LOWS_OVER_MS: f32 = 60_000.0;
    const PRESENT_SAMPLES: usize = 3;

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
    /// Serializes hide/toggle against the background worker's final `show_ready_in_corner`.
    static WORKER_GATE: Mutex<()> = Mutex::new(());

    pub(super) fn lock() -> MutexGuard<'static, Option<PresentSampler>> {
        SAMPLER.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Called under `SAMPLER` lock when leaving `Size::Medium` so the background
    /// thread drops cleanly and cannot publish stale frames after toggle.
    pub(super) fn stop_unlocked() {
        let _gate = WORKER_GATE.lock().unwrap_or_else(|e| e.into_inner());
    }

    fn spawn_worker() -> Sender<MediumBatch> {
        let (to, from) = std::sync::mpsc::channel::<MediumBatch>();
        let _ = std::thread::Builder::new()
            .name("tequila-f9-med".into())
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
        let cur_session = session(t);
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
    /// memory queries, `Panel` layout, and bitmap rasterization.
    struct MediumWorker {
        session: u32,
        times: VecDeque<f32>,
        minute: VecDeque<f32>,
        minute_ms: f32,
        presents: VecDeque<(Instant, u64)>,
        columns: u16,
        scratch: Vec<f32>,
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
            }
        }

        fn ingest(&mut self, batch: MediumBatch) {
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
        }
    }

    fn worker_loop(from: Receiver<MediumBatch>) {
        let mut w = MediumWorker::new(u32::MAX);
        while let Ok(batch) = from.recv() {
            w.ingest(batch);
            while let Ok(newer) = from.try_recv() {
                w.ingest(newer);
            }
            if Size::of(TOGGLES.load(Ordering::Acquire)) != Size::Medium {
                continue;
            }
            let panel = w.panel().fit(w.columns);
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
        span(COLUMNS.saturating_sub(larp_core::i18n::display_width(&text) as u16), text, tone)
    }

    fn line(label: &str, value: impl Into<String>, tone: Tone) -> Row {
        Row {
            band: Band::Plain,
            spans: vec![span(0, label, Tone::Dim), right(value, tone)],
        }
    }

    fn rate_and_time(ms: f32) -> String {
        let time = if ms < 99.95 { format!("{ms:.1}") } else { format!("{ms:.0}") };
        format!("{:>3.0} fps {time:>6} ms", 1000.0 / ms.max(0.001))
    }

    fn gb(bytes: u64) -> f64 {
        bytes as f64 / f64::from(1u32 << 30)
    }

    fn size(bytes: u64) -> String {
        if bytes >= 1 << 30 { format!("{:.1} GB", gb(bytes)) } else { format!("{} MB", bytes >> 20) }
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

    const GENERATED: [u8; 3] = [94, 212, 218];
    const FREE: [u8; 3] = [112, 132, 162];
    const OTHER: [u8; 3] = [136, 140, 150];
    const UNNAMED: [u8; 3] = [84, 92, 110];
    const ROW_LEAST: u64 = 64 << 20;

    fn memory(rows: &mut Vec<Row>, budget: u64, used: u64) {
        let a = crate::hostmem::now();
        let mut parts: Vec<(&str, u64, [u8; 3])> =
            a.largest(Place::Card).into_iter().map(|(p, bytes)| (p.name(), bytes, colour(p))).collect();
        if a.free[Place::Card as usize] > 0 {
            parts.push((larp_core::i18n::text("perf.heaps_free"), a.free[Place::Card as usize], FREE));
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
        let stacked = parts.iter().map(|&(_, bytes, c)| (share(bytes), c)).chain([(share(unnamed), UNNAMED)]).collect();
        rows.push(meter(stacked, Some(share(budget)), 4));
        if unnamed > 0 {
            let at = parts.iter().position(|p| p.1 < unnamed).unwrap_or(parts.len());
            parts.insert(at, (larp_core::i18n::text("perf.unnamed_vram"), unnamed, UNNAMED));
        }
        let small: u64 = parts.iter().filter(|p| p.1 < ROW_LEAST).map(|p| p.1).sum();
        parts.retain(|p| p.1 >= ROW_LEAST);
        if small > 0 {
            parts.push((larp_core::i18n::text("perf.smaller_pools"), small, OTHER));
        }
        for (name, bytes, c) in parts {
            let tone = if c == UNNAMED { Tone::Dim } else { Tone::Rgb(c) };
            let spans = vec![span(0, name, tone), right(size(bytes), Tone::Text)];
            rows.push(Row { band: Band::Plain, spans });
            rows.push(meter(vec![(share(bytes), c)], None, 2));
        }
    }

    impl MediumWorker {
        fn panel(&mut self) -> Panel {
            let (mut n, mut sum) = (0u32, 0.0f32);
            for &ms in self.times.iter().rev() {
                if sum >= RATE_OVER_MS {
                    break;
                }
                (n, sum) = (n + 1, sum + ms);
            }
            let (each, _, _, streamline) = super::generation();
            let shown = if streamline {
                (each > 1 && n > 0).then(|| f64::from(n) * 1000.0 / f64::from(sum) * f64::from(each))
            } else {
                match (self.presents.front(), self.presents.back()) {
                    (Some(&(t0, c0)), Some(&(t1, c1))) if each > 0 && t1 > t0 => {
                        Some((c1 - c0) as f64 / t1.duration_since(t0).as_secs_f64())
                    }
                    _ => None,
                }
            };
            let longest = self.times.iter().copied().fold(0.0f32, f32::max);
            let mut head = Vec::new();
            if n > 0 {
                let rate = format!("{:.0}", n as f32 * 1000.0 / sum);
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
            let version = option_env!("LARP_VERSION").unwrap_or("source");
            let mut rows = vec![
                Row {
                    band: Band::Plain,
                    spans: vec![
                        span(0, "TEQUILA", Tone::Fixed),
                        right(version, Tone::Dim),
                    ],
                },
                Row { band: Band::Head, spans: head },
            ];
            // Frametime bar graph using reused scratch buffer (zero per-refresh Vec alloc).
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
            if let Some([one, tenth, longest]) = super::frame_lows_into(&mut self.scratch, self.minute.iter().copied()) {
                rows.push(line(larp_core::i18n::text("perf.1pct_low"), rate_and_time(one), Tone::Value));
                rows.push(line(larp_core::i18n::text("perf.01pct_low"), rate_and_time(tenth), Tone::Value));
                rows.push(line(larp_core::i18n::text("perf.longest"), rate_and_time(longest), Tone::Dim));
            } else {
                for key in ["perf.1pct_low", "perf.01pct_low", "perf.longest"] {
                    rows.push(line(larp_core::i18n::text(key), "-", Tone::Dim));
                }
            }
            let [busy, copied] = [&BUSY, &COPIED].map(|v| f32::from_bits(v.load(Ordering::Relaxed)));
            if !copied.is_nan() {
                let busy = if busy.is_nan() {
                    "-".to_owned()
                } else {
                    format!("{busy:.0}%")
                };
                rows.push(line("GPU", format!("{busy}  {copied:.0} MB/frame"), Tone::Value));
            }
            rows.push(line("RAM", format!("{:.1} GB", gb(crate::host::private_resident())), Tone::Value));
            if let Some(host) = crate::host::host()
                && let Some(g) = host.video_memory_groups()
            {
                let over = |group: [u64; 4]| if group[1] > group[0] { Tone::Fixed } else { Tone::Value };
                let target = crate::cardmem::figures().map_or(g[0][0], |f| f.target());
                let vram_label = if host.is_uma() { "UMA L1" } else { "VRAM" };
                rows.push(line(
                    vram_label,
                    format!("{:.1} / {:.1} / {:.1} GB", gb(g[0][1]), gb(target), gb(g[0][0])),
                    over(g[0]),
                ));
                memory(&mut rows, g[0][0], g[0][1]);
                if g[1][1] >= 1 << 29 {
                    rows.push(line(
                        larp_core::i18n::text("perf.shared"),
                        format!("{:.1} / {:.1} GB", gb(g[1][1]), gb(g[1][0])),
                        over(g[1]),
                    ));
                }
            }
            let [made, loaded, making, waiting] = crate::pipeline::host_counts();
            rows.push(line(larp_core::i18n::text("perf.pipelines"), format!("{}", made + loaded), Tone::Value));
            if waiting > 0 {
                let queued = waiting.saturating_sub(making);
                rows.push(line(
                    larp_core::i18n::text("perf.compiling"),
                    larp_core::i18n::format("perf.compiling_detail", &[&making, &queued]),
                    Tone::Fixed,
                ));
            }
            Panel { columns: COLUMNS, rows }
        }
    }
}
