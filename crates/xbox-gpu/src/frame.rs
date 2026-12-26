//! Frame pacing: the title sets a frame interval and waits for each frame
//! to begin. Ours is a clock started by the first interval set, ticking
//! once per interval; the token is the frame number. Each event kind
//! (origin, vblank, flip) happens once per tick, so two waits for the same
//! kind never end on the same tick: the title polls the origin
//! with "token on time-out" (starting its next frame at once) and is paced
//! by a blocking wait for the flip before each present.
//!
//! shortcut: event offsets are ignored (every event is at the tick); tie
//! the clock to presentation if a title paces by them.
#![allow(clippy::not_unsafe_ptr_arg_deref)]

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::time::{Duration, Instant};

use crate::object::{HRESULT, S_FALSE, S_OK, This};

/// What a wait returns when its time is up first.
const TIMEOUT: HRESULT = S_FALSE;
/// The frame-origin event: the one that starts frames and makes tokens.
const ORIGIN: u32 = 0;
/// Make the frame's token even if the wait times out (the title starts the
/// frame early).
const TOKEN_ON_TIMEOUT: u32 = 2;
const SIXTIETH: Duration = Duration::from_micros(16_667);
const DEFAULT_LOADING_FPS: u32 = 60;

/// Whether the title is currently on a loading screen (set by the app hooks).
static LOADING_SCREEN: AtomicBool = AtomicBool::new(false);
static LOADING_CAP_US: AtomicU64 = AtomicU64::new(0);
static LOADING_CAP_INIT: std::sync::OnceLock<Duration> = std::sync::OnceLock::new();

#[inline]
fn fps_to_interval_us(fps: u32) -> u64 {
    let clamped = fps.clamp(1, 1000);
    (1_000_000u64 + u64::from(clamped) / 2) / u64::from(clamped)
}

/// Parses `XBOX_LOADING_FPS`: unset / empty -> 60 FPS cap; `0` / `off` /
/// `false` / `no` -> disabled (`Duration::ZERO`); `1..=1000` -> clamped FPS cap.
pub(crate) fn parse_loading_cap(raw: Option<&str>) -> Duration {
    let Some(s) = raw.map(str::trim).filter(|s| !s.is_empty()) else {
        return Duration::from_micros(fps_to_interval_us(DEFAULT_LOADING_FPS));
    };
    if s == "0"
        || s.eq_ignore_ascii_case("off")
        || s.eq_ignore_ascii_case("false")
        || s.eq_ignore_ascii_case("no")
    {
        return Duration::ZERO;
    }
    match s.parse::<u32>() {
        Ok(fps @ 1..=1000) => Duration::from_micros(fps_to_interval_us(fps)),
        _ => Duration::from_micros(fps_to_interval_us(DEFAULT_LOADING_FPS)),
    }
}

fn configured_loading_cap() -> Duration {
    *LOADING_CAP_INIT.get_or_init(|| {
        let cap = parse_loading_cap(std::env::var("XBOX_LOADING_FPS").ok().as_deref());
        if !cap.is_zero() {
            tracing::info!(
                cap_us = cap.as_micros() as u64,
                "frame interval: loading-screen FPS cap armed (XBOX_LOADING_FPS)"
            );
        }
        cap
    })
}

/// Updates whether the title is currently on a loading screen. When leaving a
/// loading screen, clears `LAST_BEGIN` anchors so gameplay resumes with no
/// stale pacing debt.
pub fn set_loading_screen(active: bool) {
    let prev = LOADING_SCREEN.swap(active, Ordering::AcqRel);
    if active {
        let us = configured_loading_cap().as_micros() as u64;
        LOADING_CAP_US.store(us, Ordering::Relaxed);
    } else {
        LOADING_CAP_US.store(0, Ordering::Relaxed);
        if prev {
            for slot in &LAST_BEGIN {
                *slot.lock().unwrap_or_else(|e| e.into_inner()) = None;
            }
        }
    }
}

/// Returns whether the title is currently marked as on a loading screen.
pub fn loading_screen_active() -> bool {
    LOADING_SCREEN.load(Ordering::Acquire)
}

#[inline]
fn effective_interval_with_loading(interval: Duration, loading_cap_us: u64) -> Duration {
    if loading_cap_us == 0 {
        interval
    } else {
        interval.max(Duration::from_micros(loading_cap_us))
    }
}

struct Clock {
    start: Instant,
    interval: Duration,
    /// The tick number at `start` (ticks go on across interval changes).
    first: u64,
}

static CLOCK: Mutex<Option<Clock>> = Mutex::new(None);
static FRAME: AtomicU64 = AtomicU64::new(0);
static LAST_DRAWS: AtomicU32 = AtomicU32::new(0);

/// Records the average draws/frame from the most recent present telemetry window.
pub fn set_last_draws(draws: u32) {
    LAST_DRAWS.store(draws, Ordering::Relaxed);
}

/// Returns the average draws/frame from the most recent present telemetry window.
pub fn last_draws() -> u32 {
    LAST_DRAWS.load(Ordering::Relaxed)
}
/// Per event kind (`ORIGIN`, `VBLANK`, `FLIP`): when the last blocking wait
/// ended, for [`even_pacing`]. Kept per kind so a blocking `FLIP` wait and an
/// `ORIGIN` wait never overwrite one another's schedule anchor.
static LAST_BEGIN: [Mutex<Option<Instant>>; 3] = [const { Mutex::new(None) }; 3];

fn last_begin(kind: u32) -> &'static Mutex<Option<Instant>> {
    &LAST_BEGIN[(kind as usize).min(LAST_BEGIN.len() - 1)]
}

/// Even frame-event pacing: blocking waits (`ORIGIN` or `FLIP`, including the
/// title's blocking pre-Present `FLIP` wait while `ORIGIN` is a `0 ms` poll) end
/// at least one [`clock_interval`] apart, never sooner to catch up after a
/// late frame. Defaults to [`crate::perf_flags::opt_pace_present`] (on);
/// `XBOX_EVEN_PACING=0|off` or `XBOX_EVEN_PACING=1|on` overrides explicitly.
fn even_pacing() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| {
        let on = match std::env::var("XBOX_EVEN_PACING") {
            Ok(v) => {
                let t = v.trim();
                !t.is_empty() && t != "0" && !t.eq_ignore_ascii_case("off")
            }
            Err(_) => crate::perf_flags::opt_pace_present(),
        };
        if on {
            tracing::info!(
                "frame pacing: even (blocking frame events end at least one interval after the last, never sooner to catch up)"
            );
        }
        on
    })
}

#[inline]
fn compute_even_wait(begun: Option<Instant>, now: Instant, interval: Duration) -> Duration {
    begun.map_or(Duration::ZERO, |b| (b + interval).saturating_duration_since(now))
}

#[inline]
fn advance_even_schedule(begun: Option<Instant>, woke_at: Instant, interval: Duration) -> Instant {
    let target = begun.map_or(woke_at, |b| b + interval);
    if woke_at.saturating_duration_since(target) < Duration::from_millis(2) {
        target
    } else {
        woke_at
    }
}

fn clock() -> std::sync::MutexGuard<'static, Option<Clock>> {
    CLOCK.lock().unwrap_or_else(|e| e.into_inner())
}

/// The title's frame-rate cap as its settings last had it, in frames a
/// second (0: none seen, or no cap), and the interval the title last asked
/// for. Both are read and written only with the clock locked, so that a
/// change of one is never overwritten by what was computed before it.
static CAP: AtomicU32 = AtomicU32::new(0);
static ASKED_NS: AtomicU64 = AtomicU64::new(SIXTIETH.as_nanos() as u64);

/// The interval to pace by: the cap's where there is one, else `asked`.
/// After a change of the cap in a run, the title goes on asking for the
/// interval it had (#3556).
fn paced(asked: Duration, cap: u32) -> Duration {
    match cap {
        0 => asked,
        fps => Duration::from_nanos(1_000_000_000 / u64::from(fps)),
    }
}

/// [`paced`] with what is kept; the caller holds the clock's lock.
fn current_interval() -> Duration {
    let asked = Duration::from_nanos(ASKED_NS.load(Ordering::Relaxed));
    paced(asked, CAP.load(Ordering::Relaxed))
}

/// The title's settings are about to be applied with this cap.
pub fn set_cap(fps: u32) {
    let mut clock = clock();
    if CAP.swap(fps, Ordering::Relaxed) == fps {
        return;
    }
    if let Some(c) = clock.as_mut() {
        let interval = current_interval();
        tracing::info!(?interval, "frame interval: the title's new cap");
        restart(c, interval);
    }
    for slot in &LAST_BEGIN {
        *slot.lock().unwrap_or_else(|e| e.into_inner()) = None;
    }
}

/// A new interval starts from now, after the last tick handed out.
fn restart(c: &mut Clock, interval: Duration) {
    c.first = LAST.iter().map(|t| t.load(Ordering::Relaxed)).max().unwrap_or(0);
    c.start = Instant::now();
    c.interval = interval;
}

/// Device method: a frame every `length` microseconds. The period is how
/// many intervals a frame may take to reach the display (pipeline depth),
/// not part of the rate.
pub(crate) extern "system" fn set_interval(
    _: This,
    _output: This,
    length: u32,
    _period: u32,
    _flags: u32,
) -> HRESULT {
    let interval = match length {
        0 => SIXTIETH,
        us => Duration::from_micros(u64::from(us)),
    };
    tracing::info!(?interval, "frame interval: asked by the title");
    let mut clock = clock();
    ASKED_NS.store(interval.as_nanos() as u64, Ordering::Relaxed);
    let interval = current_interval();
    let c = clock.get_or_insert_with(|| Clock {
        start: Instant::now(),
        interval,
        first: 0,
    });
    restart(c, interval);
    for slot in &LAST_BEGIN {
        *slot.lock().unwrap_or_else(|e| e.into_inner()) = None;
    }
    S_OK
}

/// The clock's interval now (a sixtieth before the title set one).
fn clock_interval() -> Duration {
    clock().as_ref().map_or(SIXTIETH, |c| c.interval)
}

/// Device method: events are scheduled at every tick.
pub(crate) extern "system" fn schedule(
    _: This,
    _kind: u32,
    _offset: u32,
    _list: *const u8,
    _flags: u32,
) -> HRESULT {
    S_OK
}

/// Frames begun so far (frame waits that ended).
pub fn current() -> u64 {
    FRAME.load(Ordering::Relaxed)
}

/// Per event kind (origin, vblank, flip and later kinds): the last tick a
/// wait for it ended on.
static LAST: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];

fn last(kind: u32) -> &'static AtomicU64 {
    &LAST[(kind as usize).min(LAST.len() - 1)]
}

/// The next tick after now and after the last one a wait for `kind` ended
/// on (an event happens once per tick: a wait woken a little early must not
/// let the next one end on the same tick), and how long until it.
fn next_tick(kind: u32) -> (u64, Duration) {
    let mut clock = clock();
    let c = clock.get_or_insert_with(|| Clock {
        start: Instant::now(),
        interval: current_interval(),
        first: 0,
    });
    let elapsed = c.start.elapsed().as_nanos();
    let interval = c.interval.as_nanos().max(1);
    let tick =
        (c.first + (elapsed / interval + 1) as u64).max(last(kind).load(Ordering::Relaxed) + 1);
    let at = u128::from(tick - c.first) * interval;
    (
        tick,
        Duration::from_nanos(at.saturating_sub(elapsed) as u64),
    )
}

/// Device method: blocks until the next tick (or the time-out); an origin
/// wait then hands out the new frame's token. Other events keep the token
/// the title passes. Ticks are absolute (start plus whole intervals), so
/// lateness never accumulates.
pub(crate) extern "system" fn wait(
    _: This,
    kind: u32,
    timeout_ms: u32,
    _list: *const u8,
    flags: u32,
    token: *mut u64,
) -> HRESULT {
    xbox_tracy::title_thread_name("title: waits for frame events");
    let _zones = crate::submitzones::enter(crate::submitzones::Place::FrameWait);
    let origin = kind == ORIGIN;
    let (mut tick, mut wait) = next_tick(kind);
    let limit = Duration::from_millis(u64::from(timeout_ms));
    // A poll: its time is up before the clock's next tick can come.
    let loading_cap_us = LOADING_CAP_US.load(Ordering::Relaxed);
    let interval = effective_interval_with_loading(clock_interval(), loading_cap_us);
    if loading_cap_us != 0 {
        let begun = *last_begin(kind).lock().unwrap_or_else(|e| e.into_inner());
        let cap_wait = compute_even_wait(begun, Instant::now(), Duration::from_micros(loading_cap_us));
        if cap_wait > wait {
            wait = cap_wait;
        }
    }
    let _timed = crate::framewaits::call(if limit < interval {
        crate::framewaits::Call::EventPoll
    } else {
        crate::framewaits::Call::EventWait
    });
    // A blocking wait for an event that has happened since the last wait
    // for it ended (a frame took longer than a tick) ends at once, on the
    // tick that passed: sleeping on to the next one cost 17 ms of every
    // 730 ms frame (one run: "2.0 frame waits sleeping 16.8 ms"). Polls (a
    // time-out shorter than a tick) answer as before.
    //
    // Apply even pacing to any blocking frame-event wait (`ORIGIN` or `FLIP`),
    // not only `ORIGIN`: the title polls `ORIGIN` (`timeout_ms = 0` +
    // `TOKEN_ON_TIMEOUT`) and paces on its blocking pre-Present `FLIP` wait.
    let even = (even_pacing() || loading_cap_us != 0) && limit >= interval;
    if even {
        let begun = *last_begin(kind).lock().unwrap_or_else(|e| e.into_inner());
        wait = compute_even_wait(begun, Instant::now(), interval);
    } else if limit >= wait
        && tick > last(kind).load(Ordering::Relaxed) + 1
    {
        tick -= 1;
        wait = Duration::ZERO;
    }
    crate::framewaits::slept(wait.min(limit).as_micros() as u64);
    let hr = if wait > limit {
        std::thread::sleep(limit);
        TIMEOUT
    } else {
        std::thread::sleep(wait);
        last(kind).fetch_max(tick, Ordering::Relaxed);
        if even {
            // The begin kept on the even schedule when on time (the sleep's few hundred
            // microseconds over do not add up), moved to now when late.
            let now = Instant::now();
            let mut begun = last_begin(kind).lock().unwrap_or_else(|e| e.into_inner());
            *begun = Some(advance_even_schedule(*begun, now, interval));
        }
        S_OK
    };
    #[cfg(feature = "diagnostics")]
    {
        use crate::copystat::{C, add};
        add(C::PaceWaits, 1);
        add(C::PaceUs, wait.min(limit).as_micros() as u64);
    }
    // A frame begun on a time-out takes no tick: its flip still does.
    if origin && (hr == S_OK || flags & TOKEN_ON_TIMEOUT != 0) {
        // Tokens count frames (consecutive), not ticks.
        let frame = FRAME.fetch_add(1, Ordering::Relaxed) + 1;
        // The title's frame as it begins one: the origin event's new token.
        xbox_tracy::frame_mark_named!("title frame (origin event)");
        crate::host::tick();
        crate::stall::start();
        crate::ramtrim::frame(frame);
        crate::reflex::submit_begin();
        if !token.is_null() {
            // SAFETY: checked non-null; the title passes its token.
            unsafe { token.write(frame) };
        }
    }
    #[cfg(feature = "diagnostics")]
    tracing::trace!(
        kind,
        timeout_ms,
        flags,
        hr,
        tick,
        wait_us = wait.as_micros() as u64,
        frame = current(),
        "frame wait: returned"
    );
    hr
}

/// Device method: no statistics are kept, so none are returned.
pub(crate) extern "system" fn statistics(
    _: This,
    _token: u64,
    _kinds: u32,
    count: *mut u32,
    _out: *mut u8,
) -> HRESULT {
    if !count.is_null() {
        // SAFETY: checked non-null.
        unsafe { count.write(0) };
    }
    S_OK
}

// ------------------------------------------------------------ Adaptive Title-Frame GPU Pacer
// Pure-D3D12 adaptive alternative to AMD Anti-Lag 2: sleeps briefly at the
// start of `ingame_ticking` (never inside `Present`) when the GPU already has a
// frame in flight, keeping GPU queue lead short without starving 1440p or calling
// `amdxc64` Anti-Lag 2 APIs.

struct PacerState {
    gpu_ewma_ms: f64,
    cpu_lead_ewma_ms: f64,
    in_flight: u32,
    last_tick: Option<Instant>,
    last_present_submit: Option<Instant>,
}

impl Default for PacerState {
    fn default() -> Self {
        Self {
            gpu_ewma_ms: 0.0,
            cpu_lead_ewma_ms: 6.0,
            in_flight: 0,
            last_tick: None,
            last_present_submit: None,
        }
    }
}

static PACER: std::sync::OnceLock<(std::sync::Mutex<PacerState>, std::sync::Condvar)> =
    std::sync::OnceLock::new();

fn pacer() -> &'static (std::sync::Mutex<PacerState>, std::sync::Condvar) {
    PACER.get_or_init(|| (std::sync::Mutex::new(PacerState::default()), std::sync::Condvar::new()))
}

/// Pure function computing how long the update thread should sleep before starting
/// the next simulation tick (in milliseconds). Clamped to `[0.0, 12.0]` with a
/// generous `6.0 ms` safety cushion so the GPU is never starved at 1440p.
#[inline]
pub(crate) fn compute_pacer_sleep_ms(
    enabled: bool,
    fg_or_antilag_active: bool,
    in_flight: u32,
    gpu_ewma_ms: f64,
    cpu_lead_ewma_ms: f64,
    elapsed_since_submit_ms: f64,
) -> f64 {
    if !enabled || fg_or_antilag_active || in_flight == 0 || gpu_ewma_ms < 4.0 {
        return 0.0;
    }
    let remaining = (gpu_ewma_ms - elapsed_since_submit_ms).max(0.0);
    // Keep at least one 6 ms cushion ahead of GPU drain so 1440p stays saturated.
    (remaining - cpu_lead_ewma_ms.max(0.0) - 6.0).clamp(0.0, 12.0)
}

/// Called when a frame's present copy submission is sent to the graphics queue.
pub(crate) fn pacer_on_present_submit(in_flight: u32) {
    if !crate::perf_flags::opt_gpu_pacer() {
        return;
    }
    let now = Instant::now();
    let (lock, _) = pacer();
    let mut s = lock.lock().unwrap_or_else(|e| e.into_inner());
    s.in_flight = in_flight;
    if let Some(tick) = s.last_tick.take() {
        let lead_ms = now.duration_since(tick).as_secs_f64() * 1000.0;
        if lead_ms.is_finite() && lead_ms > 0.5 && lead_ms < 100.0 {
            s.cpu_lead_ewma_ms = s.cpu_lead_ewma_ms * 0.85 + lead_ms * 0.15;
        }
    }
    s.last_present_submit = Some(now);
}

/// Called from `presents_landed` when a presented frame finishes on the GPU.
pub(crate) fn pacer_on_gpu_frame_done(in_flight_after: u32, gpu_ms: f64) {
    if !crate::perf_flags::opt_gpu_pacer() {
        return;
    }
    let (lock, cv) = pacer();
    let mut s = lock.lock().unwrap_or_else(|e| e.into_inner());
    s.in_flight = in_flight_after;
    if gpu_ms.is_finite() && gpu_ms >= 2.0 && gpu_ms < 250.0 {
        if s.gpu_ewma_ms <= 0.0 {
            s.gpu_ewma_ms = gpu_ms;
        } else {
            s.gpu_ewma_ms = s.gpu_ewma_ms * 0.85 + gpu_ms * 0.15;
        }
    }
    cv.notify_all();
}

/// Called right before `ingame_ticking` reads input (when FG & Anti-Lag 2 are off).
pub(crate) fn pacer_tick_start(fg_or_antilag_active: bool) {
    if !crate::perf_flags::opt_gpu_pacer() || fg_or_antilag_active {
        return;
    }
    static ONCE: std::sync::Once = std::sync::Once::new();
    let (lock, cv) = pacer();
    let mut s = lock.lock().unwrap_or_else(|e| e.into_inner());
    let now = Instant::now();
    let elapsed_ms = s
        .last_present_submit
        .map_or(f64::INFINITY, |t| now.duration_since(t).as_secs_f64() * 1000.0);
    let sleep_ms = compute_pacer_sleep_ms(
        true,
        false,
        s.in_flight,
        s.gpu_ewma_ms,
        s.cpu_lead_ewma_ms,
        elapsed_ms,
    );
    if sleep_ms >= 0.5 {
        ONCE.call_once(|| {
            tracing::info!(
                sleep_ms = format_args!("{sleep_ms:.2}"),
                gpu_ewma_ms = format_args!("{:.2}", s.gpu_ewma_ms),
                cpu_lead_ms = format_args!("{:.2}", s.cpu_lead_ewma_ms),
                "frame pacer: adaptive title-frame GPU pacer active (XBOX_OPT_GPU_PACER)"
            );
        });
        let target = Duration::from_secs_f64(sleep_ms / 1000.0);
        let deadline = now + target;
        while s.in_flight > 0 {
            let rem = deadline.saturating_duration_since(Instant::now());
            if rem.is_zero() {
                break;
            }
            let (next, _) = cv.wait_timeout(s, rem).unwrap_or_else(|e| e.into_inner());
            s = next;
        }
    }
    s.last_tick = Some(Instant::now());
}

#[cfg(test)]
mod tests {
    use super::{SIXTIETH, advance_even_schedule, compute_even_wait, compute_pacer_sleep_ms};
    use std::time::{Duration, Instant};

    #[test]
    fn pacer_sleeps_safely_and_bypasses_when_fg_or_drained() {
        // GPU frame 35 ms, CPU lead 4 ms, just submitted (0 ms elapsed): 35 - 4 - 6 = 25 -> clamped 12 ms.
        assert_eq!(compute_pacer_sleep_ms(true, false, 1, 35.0, 4.0, 0.0), 12.0);
        // 1440p: GPU 22 ms, CPU lead 10 ms, 1 ms elapsed -> 22 - 1 - 10 - 6 = 5 ms.
        assert!((compute_pacer_sleep_ms(true, false, 1, 22.0, 10.0, 1.0) - 5.0).abs() < 1e-6);
        // Drained queue, FG/Anti-Lag active, or disabled -> 0 ms.
        assert_eq!(compute_pacer_sleep_ms(true, false, 0, 35.0, 4.0, 0.0), 0.0);
        assert_eq!(compute_pacer_sleep_ms(true, true, 1, 35.0, 4.0, 0.0), 0.0);
        assert_eq!(compute_pacer_sleep_ms(false, false, 1, 35.0, 4.0, 0.0), 0.0);
    }

    #[test]
    fn even_wait_prevents_early_catchup_after_late_frame() {
        let t0 = Instant::now();
        let cap_30 = Duration::from_micros(33_333);
        // Late frame ended at t0 + 45 ms: anchor resets to t1 = t0 + 45 ms.
        let t1 = advance_even_schedule(Some(t0), t0 + Duration::from_millis(45), cap_30);
        assert_eq!(t1, t0 + Duration::from_millis(45));
        // Next frame finishes CPU early 14 ms later (t1 + 14 ms): must wait 19.333 ms, not rush at 0 ms.
        let wait = compute_even_wait(Some(t1), t1 + Duration::from_millis(14), cap_30);
        assert_eq!(wait, Duration::from_micros(19_333));
    }

    #[test]
    fn even_schedule_absorbs_small_sleep_overshoot_without_drift_and_zero_waits_when_gpu_bound() {
        let t0 = Instant::now();
        // 0.6 ms sleep overshoot at 60 fps keeps exact 16.667 ms grid target (no cumulative drift).
        let t1 = advance_even_schedule(Some(t0), t0 + SIXTIETH + Duration::from_micros(600), SIXTIETH);
        assert_eq!(t1, t0 + SIXTIETH);
        // At 4K 28 fps (35.5 ms > 16.667 ms), wait is zero and anchor advances to actual wake time.
        let gpu_done = t1 + Duration::from_micros(35_500);
        assert_eq!(compute_even_wait(Some(t1), gpu_done, SIXTIETH), Duration::ZERO);
        assert_eq!(advance_even_schedule(Some(t1), gpu_done, SIXTIETH), gpu_done);
    }

    #[test]
    fn loading_cap_parses_defaults_disables_and_clamps_interval() {
        use super::{effective_interval_with_loading, parse_loading_cap};
        assert_eq!(parse_loading_cap(None), SIXTIETH);
        assert_eq!(parse_loading_cap(Some("")), SIXTIETH);
        assert_eq!(parse_loading_cap(Some("0")), Duration::ZERO);
        assert_eq!(parse_loading_cap(Some("off")), Duration::ZERO);
        assert_eq!(parse_loading_cap(Some("FALSE")), Duration::ZERO);
        assert_eq!(parse_loading_cap(Some("30")), Duration::from_micros(33_333));
        assert_eq!(parse_loading_cap(Some("120")), Duration::from_micros(8_333));
        assert_eq!(parse_loading_cap(Some("bad")), SIXTIETH);

        let fast = Duration::from_micros(1_000);
        assert_eq!(effective_interval_with_loading(fast, 16_667), SIXTIETH);
        assert_eq!(effective_interval_with_loading(fast, 0), fast);
        let slow = Duration::from_millis(33);
        assert_eq!(effective_interval_with_loading(slow, 16_667), slow);
    }
}
