//! The small TEQUILA performance bar, painted: the Present thread only appends
//! one `(timestamp_ms, frame_ms)` pair per frame and drains a tiny batch twice
//! a second to a dedicated background worker thread. All 1% low partitioning,
//! DXGI L1 VRAM queries, GDI text blitting, gradient shading, and straight-alpha
//! conversion run off the Present thread and publish an immutable `Arc<Picture>`
//! with zero per-present cloning.

mod canvas;
mod paint;
mod small;

use std::collections::VecDeque;
use std::sync::Mutex;
use std::sync::mpsc::{Receiver, Sender};
use std::time::{Duration, Instant};

use paint::Snapshot;

/// How often the panel is painted anew (2 Hz).
const EVERY: Duration = Duration::from_millis(500);
/// What the 1 % low is of.
const MINUTE_MS: f64 = 60_000.0;
/// After the panel opens, frames are not counted for this long (the first frames after a load or
/// a switch are not the game's usual ones).
const WARM_MS: f64 = 2000.0;
/// The shortest while a rate is figured over.
const MIN_RATE_MS: f64 = 100.0;

/// Tiny batch handed off from the Present thread every 500 ms.
struct Batch {
    now_ms: f64,
    dt_secs: f64,
    frames: u32,
    presents_delta: u64,
    samples: Vec<(f64, f32)>,
}

/// Minimal state kept on the Present thread while the small bar shows.
struct Recorder {
    start: Instant,
    /// `(presents_at_last_send, time_ms_at_last_send, frames_since)`
    counts: (u64, f64, u32),
    last_paint: f64,
    last_frame: Option<Instant>,
    pending: Vec<(f64, f32)>,
    to_paint: Sender<Batch>,
}

static RECORDER: Mutex<Option<Recorder>> = Mutex::new(None);

/// One of the title's frames reached the host's present, while the small panel shows.
pub(super) fn frame(presents: u64) {
    let mut held = RECORDER.lock().unwrap_or_else(|e| e.into_inner());
    if super::perf::size() != super::perf::Size::Small {
        return;
    }
    let r = held.get_or_insert_with(|| Recorder {
        start: Instant::now(),
        counts: (presents, 0.0, 0),
        last_paint: -1e9,
        last_frame: None,
        pending: Vec::with_capacity(64),
        to_paint: painter(),
    });
    let at = Instant::now();
    let now = at.duration_since(r.start).as_secs_f64() * 1000.0;
    let ms = r
        .last_frame
        .replace(at)
        .map_or(0.0, |last| at.duration_since(last).as_secs_f32() * 1000.0);
    r.counts.2 += 1;
    if ms > 0.0 && now >= WARM_MS {
        r.pending.push((now, ms));
    }
    if now - r.last_paint < EVERY.as_secs_f64() * 1000.0 || now - r.counts.1 < MIN_RATE_MS {
        return;
    }
    r.last_paint = now;
    let (presents0, at0, frames) = r.counts;
    let dt_secs = ((now - at0) / 1000.0).max(0.001);
    let presents_delta = presents.saturating_sub(presents0);
    r.counts = (presents, now, 0);
    let samples = std::mem::replace(&mut r.pending, Vec::with_capacity(64));
    let _ = r.to_paint.send(Batch {
        now_ms: now,
        dt_secs,
        frames,
        presents_delta,
        samples,
    });
}

/// F9 or the menu changed the panel's size to `size`: the record goes with the panel.
pub(super) fn sized(size: super::perf::Size) {
    let mut held = RECORDER.lock().unwrap_or_else(|e| e.into_inner());
    if size != super::perf::Size::Small {
        *held = None;
    }
    if size == super::perf::Size::Off {
        super::hide_corner();
    }
}

/// Starts the painting thread; it ends when the recorder (the sender) goes.
fn painter() -> Sender<Batch> {
    let (to, from) = std::sync::mpsc::channel::<Batch>();
    let _ = std::thread::Builder::new()
        .name("tequila-f9-mini".into())
        .spawn(move || paint_loop(from));
    to
}

struct WorkerState {
    minute: VecDeque<(f64, f32)>,
    scratch: Vec<f32>,
}

impl WorkerState {
    fn new() -> Self {
        Self {
            minute: VecDeque::with_capacity(4096),
            scratch: Vec::with_capacity(4096),
        }
    }

    fn ingest(&mut self, batch: Batch) -> Snapshot {
        for sample in batch.samples {
            self.minute.push_back(sample);
        }
        while self.minute.front().is_some_and(|f| batch.now_ms - f.0 > MINUTE_MS) {
            self.minute.pop_front();
        }
        let title = f64::from(batch.frames) / batch.dt_secs;
        let screen = batch.presents_delta as f64 / batch.dt_secs;
        let lows = super::perf::frame_lows_into(&mut self.scratch, self.minute.iter().map(|f| f.1));
        let (times, _, amd, streamline) = super::perf::generation();
        let vram_l1_gb = super::panels::shows(super::panels::Part::SmallDetail)
            .then(|| {
                crate::host::host()
                    .and_then(|h| h.video_memory_groups())
                    .map(|g| {
                        let used = crate::cardmem::effective_vram_used(g[0][1], g[1][0]);
                        (used as f64 / f64::from(1u32 << 30)) as f32
                    })
            })
            .flatten();
        Snapshot {
            fps: title,
            frame_ms: if title > 0.0 { 1000.0 / title } else { 0.0 },
            low1_fps: lows.map_or(0.0, |[ms, _, _]| 1000.0 / f64::from(ms)),
            generation: (times, amd),
            screen_fps: if times > 1 && streamline {
                title * f64::from(times)
            } else if times > 1 {
                screen
            } else {
                title
            },
            vram_l1_gb,
            run_id: crate::run_info::id(),
            pm_recording: crate::presentmon::csv_status().0,
            counted: lows.is_some(),
        }
    }
}

fn paint_loop(from: Receiver<Batch>) {
    let mut state = WorkerState::new();
    while let Ok(mut batch) = from.recv() {
        // Drain any backlog so we always paint the freshest sample while keeping
        // every frame-time sample in the 60s window.
        while let Ok(newer) = from.try_recv() {
            for sample in batch.samples {
                state.minute.push_back(sample);
            }
            batch = newer;
        }
        if RECORDER.lock().unwrap_or_else(|e| e.into_inner()).is_none() {
            continue;
        }
        let out = super::last_output();
        let snapshot = state.ingest(batch);
        let canvas = small::paint(&snapshot, out.1);
        let rgba = shade_to_straight(
            &canvas.px,
            canvas.w,
            canvas.h,
            0.9 * super::panels::opacity(),
        );
        let held = RECORDER.lock().unwrap_or_else(|e| e.into_inner());
        if held.is_some() && super::perf::size() == super::perf::Size::Small {
            let pic = super::Picture {
                width: canvas.w,
                height: canvas.h,
                pixels: Vec::new(),
                rgba: Some(rgba),
            };
            super::show_ready_in_corner(pic, 0, out);
        }
    }
}

/// Fuses the background gradient under premultiplied `px` and converts to
/// straight-alpha `[u8; 4]` in one fast integer pass (eliminates intermediate
/// float shading + separate `straight()` allocation).
fn shade_to_straight(px: &[u8], w: u32, h: u32, strength: f32) -> Vec<[u8; 4]> {
    let colour = super::panels::background();
    let s_u32 = (strength.clamp(0.0, 1.0) * 255.0).round() as u32;
    let w_usize = w as usize;
    let h_usize = h as usize;
    let mut out = Vec::with_capacity(w_usize * h_usize);
    if s_u32 == 0 {
        for p in px.chunks_exact(4) {
            let a = p[3];
            if a == 0 {
                out.push([0, 0, 0, 0]);
            } else {
                let a32 = u32::from(a);
                let half = a32 / 2;
                out.push([
                    ((u32::from(p[0]) * 255 + half) / a32).min(255) as u8,
                    ((u32::from(p[1]) * 255 + half) / a32).min(255) as u8,
                    ((u32::from(p[2]) * 255 + half) / a32).min(255) as u8,
                    a,
                ]);
            }
        }
        return out;
    }
    let y_den = h_usize.saturating_sub(1).max(1) as f32;
    let x_den = w_usize.saturating_sub(1).max(1) as f32;
    let radius = (h_usize.min(w_usize) as f32 * 0.22).clamp(2.0, 8.0);
    for (y, row) in px.chunks_exact(w_usize * 4).enumerate() {
        let fy = y as f32 / y_den;
        let left = [
            colour[0][0] + (colour[2][0] - colour[0][0]) * fy,
            colour[0][1] + (colour[2][1] - colour[0][1]) * fy,
            colour[0][2] + (colour[2][2] - colour[0][2]) * fy,
        ];
        let right = [
            colour[1][0] + (colour[3][0] - colour[1][0]) * fy,
            colour[1][1] + (colour[3][1] - colour[1][1]) * fy,
            colour[1][2] + (colour[3][2] - colour[1][2]) * fy,
        ];
        // Fixed-point 16.16 step across the row: zero float ops inside the inner pixel loop.
        let mut cur = [
            (left[0] * 65536.0) as i32,
            (left[1] * 65536.0) as i32,
            (left[2] * 65536.0) as i32,
        ];
        let step = [
            ((right[0] - left[0]) / x_den * 65536.0) as i32,
            ((right[1] - left[1]) / x_den * 65536.0) as i32,
            ((right[2] - left[2]) / x_den * 65536.0) as i32,
        ];
        for (x, p) in row.chunks_exact(4).enumerate() {
            let cov = super::rounded_rect_alpha(x as u32, y as u32, w, h, radius);
            if cov <= 0.0 {
                out.push([0, 0, 0, 0]);
                cur[0] += step[0];
                cur[1] += step[1];
                cur[2] += step[2];
                continue;
            }
            let a = u32::from(p[3]);
            let inv_a = 255 - a;
            let eff_s = (s_u32 as f32 * cov).round() as u32;
            let under = (eff_s * inv_a + 127) / 255;
            let out_a = (a + under).min(255);
            if out_a == 0 {
                out.push([0, 0, 0, 0]);
            } else {
                let half = out_a / 2;
                let bg_r = (cur[0].max(0) >> 16) as u32;
                let bg_g = (cur[1].max(0) >> 16) as u32;
                let bg_b = (cur[2].max(0) >> 16) as u32;
                let mut pr = (u32::from(p[0]) + (under * bg_r + 127) / 255).min(255);
                let mut pg = (u32::from(p[1]) + (under * bg_g + 127) / 255).min(255);
                let mut pb = (u32::from(p[2]) + (under * bg_b + 127) / 255).min(255);
                let on_edge = x == 0 || y == 0 || x + 1 == w_usize || y + 1 == h_usize || cov < 0.99;
                if on_edge && a == 0 {
                    pr = ((pr * 140 + 118 * 115) / 255).min(255);
                    pg = ((pg * 140 + 142 * 115) / 255).min(255);
                    pb = ((pb * 140 + 176 * 115) / 255).min(255);
                }
                out.push([
                    ((pr * 255 + half) / out_a).min(255) as u8,
                    ((pg * 255 + half) / out_a).min(255) as u8,
                    ((pb * 255 + half) / out_a).min(255) as u8,
                    out_a as u8,
                ]);
            }
            cur[0] += step[0];
            cur[1] += step[1];
            cur[2] += step[2];
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn worker_with(frames: usize) -> WorkerState {
        let mut w = WorkerState::new();
        for i in 0..frames {
            w.minute.push_back((i as f64, 10.0));
        }
        w
    }

    /// The 1 % low is shown from 100 frames and includes the whole slow tail.
    #[test]
    fn low_needs_enough_frames() {
        let batch = |now_ms| Batch {
            now_ms,
            dt_secs: 0.5,
            frames: 30,
            presents_delta: 30,
            samples: Vec::new(),
        };
        assert!(!worker_with(0).ingest(batch(1000.0)).counted);
        assert!(!worker_with(1).ingest(batch(1000.0)).counted);
        assert!(!worker_with(99).ingest(batch(1000.0)).counted);
        assert!(worker_with(100).ingest(batch(1000.0)).counted);
        let mut w = worker_with(200);
        w.minute[0].1 = 90.0;
        assert_eq!(w.ingest(batch(2000.0)).low1_fps, 20.0);
    }

    #[test]
    fn fused_shade_to_straight_produces_expected_dimensions_and_alpha() {
        let canvas = canvas::Canvas::new(16, 4);
        let out = shade_to_straight(&canvas.px, canvas.w, canvas.h, 0.5);
        assert_eq!(out.len(), 64);
        // Center pixels keep translucent glass alpha; outer rounded corner pixels clip cleanly.
        assert!((120..=135).contains(&out[2 * 16 + 8][3]));
    }
}
