//! The small EMU-XBOX performance bar: one compact line in the corner showing
//! EMU-XBOX badge, FPS (+ FG rate when active), frame time, 1% low, and UMA L1
//! VRAM usage when detail is enabled.

use super::super::panels::{self, Part};
use super::canvas::{Align, Canvas};
use super::paint::{O_AMBER, O_CYAN, O_LABEL, O_WHITE, Snapshot};

/// The reference's height: layouts are drawn for a screen of this many pixels and scaled to the
/// screen's own.
const REF_H: f32 = 941.0;

/// Reference units to pixels for a screen `height` high.
pub(super) fn scale(height: u32) -> f32 {
    (height as f32 / REF_H).max(0.5)
}

/// The small EMU-XBOX bar: rendered tightly to content width on the background
/// worker thread.
pub(super) fn paint(s: &Snapshot, height: u32) -> Canvas {
    let k = scale(height) * panels::scale();
    let version = option_env!("XBOX_VERSION").unwrap_or("dev");
    let mut badge = match s.run_id {
        Some(id) => format!("EMU-XBOX {version} #{id}"),
        None => format!("EMU-XBOX {version}"),
    };
    if crate::run_info::is_benchmark() {
        badge.push_str(" BENCH");
    }
    if crate::run_info::is_4k_output_test() {
        badge.push_str(" 4K OUTPUT TEST");
    }
    let mut parts: Vec<(String, i32, [u8; 3])> = vec![
        (badge, 600, O_AMBER),
        (format!("{:.0}", s.fps), 600, O_WHITE),
        ("FPS".into(), 400, O_LABEL),
    ];
    if s.generation.0 > 1 {
        parts.push(("FG".into(), 400, O_LABEL));
        parts.push((format!("{:.0}", s.screen_fps), 600, O_CYAN));
    }
    if panels::shows(Part::SmallDetail) {
        parts.push((format!("{:.1}", s.frame_ms), 600, O_WHITE));
        parts.push(("ms".into(), 400, O_LABEL));
        if s.counted {
            parts.push(("1%".into(), 400, O_LABEL));
            parts.push((format!("{:.0}", s.low1_fps), 600, O_WHITE));
        }
        if let Some(l1_gb) = s.vram_l1_gb {
            parts.push(("L1".into(), 400, O_LABEL));
            parts.push((format!("{l1_gb:.1}G"), 600, O_CYAN));
        }
    }
    if s.pm_recording {
        parts.push(("PM-REC".into(), 600, O_CYAN));
    }
    let size = 18.0;
    let pad = 14.0;
    let gaps: Vec<f32> = parts
        .iter()
        .enumerate()
        .map(|(i, p)| {
            if i == 0 {
                0.0
            } else if i == 1 {
                14.0
            } else if p.1 == 600
                && parts[i - 1].1 == 400
                && !matches!(parts[i - 1].0.as_str(), "FG" | "1%" | "L1")
            {
                14.0
            } else if p.1 == 400 && matches!(p.0.as_str(), "FG" | "1%" | "L1") {
                14.0
            } else {
                6.0
            }
        })
        .collect();
    // Tighter scratch width (900 units vs 1400) halves peak memory on 4K.
    let h = ((16.0 + 18.0) * k).ceil() as u32;
    let mut c = Canvas::new((900.0 * k).ceil() as u32, h);
    c.k = k;
    let mut x = pad;
    for (i, (t, weight, colour)) in parts.iter().enumerate() {
        x += gaps[i];
        let (drawn, lift) = if *weight >= 600 {
            (size * super::canvas::FIGURES, 1.5)
        } else {
            (size, 0.0)
        };
        let mid = (8.0 + 9.0) - lift;
        x += c.text(
            x * k,
            (mid - drawn * 0.62) * k,
            size * k,
            *weight,
            *colour,
            1.0,
            Align::Left,
            t,
        ) / k;
    }
    let w = (((x + pad) * k).ceil() as u32).min(c.w);
    let mut out = Canvas::new(w, h);
    out.k = k;
    for row in 0..h {
        let from = (row * c.w * 4) as usize;
        let to = (row * w * 4) as usize;
        out.px[to..to + (w * 4) as usize].copy_from_slice(&c.px[from..from + (w * 4) as usize]);
    }
    out
}
