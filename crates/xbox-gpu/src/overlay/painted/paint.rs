// tuned for EMU-XBOX (AMD Strix Halo Direct-UMA).
//! What a painted panel is drawn from: the figures of the moment ([`Snapshot`]) and the palette.

/// The figures a painted panel is drawn from, taken every half second on the
/// background overlay thread (never on the Present thread).
#[derive(Clone)]
pub(super) struct Snapshot {
    /// The title's frame rate, its frame time and the 1 % low's rate.
    pub(super) fps: f64,
    pub(super) frame_ms: f64,
    pub(super) low1_fps: f64,
    /// Frame generation: frames shown for each of the title's (0: off), and whether it is AMD's.
    pub(super) generation: (u32, bool),
    /// The frames a second the screen shows (generated ones included).
    pub(super) screen_fps: f64,
    /// Dedicated VRAM / UMA L1 usage in GiB (queried on the worker thread).
    pub(super) vram_l1_gb: Option<f32>,
    /// Auto-incremented run ID assigned by `launch.exe`, if any.
    pub(super) run_id: Option<u32>,
    /// Whether PresentMon SDK CSV capture is actively recording.
    pub(super) pm_recording: bool,
    /// Whether any frame counts yet (until then the figures show "--").
    pub(super) counted: bool,
}

// EMU-XBOX obsidian / amber-gold / agave-teal palette (sRGB 0..255).
pub(super) const O_WHITE: [u8; 3] = [248, 250, 254];
pub(super) const O_LABEL: [u8; 3] = [164, 178, 198];
pub(super) const O_AMBER: [u8; 3] = [245, 180, 68];
pub(super) const O_CYAN: [u8; 3] = [94, 212, 218];
