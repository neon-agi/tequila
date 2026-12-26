//! Shared VRAM, RAM, resolution, upscaler, and runtime safeguard rules engine
//! for EMU-XBOX.
//!
//! Pure `std` with zero external dependencies so it compiles cleanly into:
//! - `xbox-gpu` / `emu-xbox.exe` (startup clamp + live watchdog + F10 menu)
//! - `launch.exe` (portable/source first-run auto-config + launch clamp)
//! - `GameSetup.exe` & `EMU-XBOX-Setup.exe` (interactive 3-dropdown preset UI)
//! - `benchmark.exe` (`--4k` / `4K Output Test` profile)

#![allow(dead_code)]

/// OS RAM class selected by the user or detected from installed physical RAM.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum RamTier {
    Gb8,
    Gb16,
    Gb24,
    Gb32Plus,
}

impl RamTier {
    pub const ALL: [RamTier; 4] = [
        RamTier::Gb8,
        RamTier::Gb16,
        RamTier::Gb24,
        RamTier::Gb32Plus,
    ];

    pub const fn rank(self) -> u8 {
        match self {
            RamTier::Gb8 => 0,
            RamTier::Gb16 => 1,
            RamTier::Gb24 => 2,
            RamTier::Gb32Plus => 3,
        }
    }

    pub const fn key(self) -> &'static str {
        match self {
            RamTier::Gb8 => "8gb",
            RamTier::Gb16 => "16gb",
            RamTier::Gb24 => "24gb",
            RamTier::Gb32Plus => "32gb+",
        }
    }

    pub fn from_key(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "8" | "8gb" | "12" | "12gb" => Some(RamTier::Gb8),
            "16" | "16gb" => Some(RamTier::Gb16),
            "24" | "24gb" => Some(RamTier::Gb24),
            "32" | "32gb" | "32gb+" | "64" | "64gb" | "64gb+" => Some(RamTier::Gb32Plus),
            _ => None,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            RamTier::Gb8 => "8-12 GB RAM (<16 GB)",
            RamTier::Gb16 => "16 GB RAM",
            RamTier::Gb24 => "24 GB RAM",
            RamTier::Gb32Plus => "32 GB+ RAM",
        }
    }

    pub fn detect(os_ram_mb: u64) -> Self {
        if os_ram_mb == 0 || os_ram_mb < 15_000 {
            RamTier::Gb8
        } else if os_ram_mb < 22_000 {
            RamTier::Gb16
        } else if os_ram_mb < 29_000 {
            RamTier::Gb24
        } else {
            RamTier::Gb32Plus
        }
    }

    pub const fn ram_budget_mb(self) -> u64 {
        match self {
            RamTier::Gb8 => 8_192,
            RamTier::Gb16 => 12_288,
            RamTier::Gb24 => 18_432,
            RamTier::Gb32Plus => 0,
        }
    }
}

/// GPU VRAM class selected by the user or detected from DXGI/UMA memory.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VramTier {
    Gb6,
    Gb8,
    Gb12,
    Gb16Plus,
    UmaAuto,
}

impl VramTier {
    pub const ALL: [VramTier; 5] = [
        VramTier::Gb6,
        VramTier::Gb8,
        VramTier::Gb12,
        VramTier::Gb16Plus,
        VramTier::UmaAuto,
    ];

    pub const fn rank(self) -> u8 {
        match self {
            VramTier::Gb6 => 0,
            VramTier::Gb8 => 1,
            VramTier::Gb12 => 2,
            VramTier::Gb16Plus => 3,
            VramTier::UmaAuto => 4,
        }
    }

    pub const fn key(self) -> &'static str {
        match self {
            VramTier::Gb6 => "6gb",
            VramTier::Gb8 => "8gb",
            VramTier::Gb12 => "12gb",
            VramTier::Gb16Plus => "16gb+",
            VramTier::UmaAuto => "uma-auto",
        }
    }

    pub fn from_key(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "6" | "6gb" => Some(VramTier::Gb6),
            "8" | "8gb" => Some(VramTier::Gb8),
            "10" | "10gb" | "12" | "12gb" => Some(VramTier::Gb12),
            "16" | "16gb" | "16gb+" | "20" | "24" | "24gb" => Some(VramTier::Gb16Plus),
            "uma" | "uma-auto" | "auto" | "unified" => Some(VramTier::UmaAuto),
            _ => None,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            VramTier::Gb6 => "6 GB VRAM",
            VramTier::Gb8 => "8 GB VRAM",
            VramTier::Gb12 => "10-12 GB VRAM",
            VramTier::Gb16Plus => "16 GB+ VRAM",
            VramTier::UmaAuto => "UMA Auto (Unified)",
        }
    }

    pub fn detect(is_uma: bool, dedicated_mb: u64, total_uma_mb: u64) -> Self {
        if is_uma {
            if total_uma_mb >= 14_000 {
                return VramTier::UmaAuto;
            }
            return VramTier::Gb6;
        }
        if dedicated_mb < 7_000 {
            VramTier::Gb6
        } else if dedicated_mb < 9_500 {
            VramTier::Gb8
        } else if dedicated_mb < 14_500 {
            VramTier::Gb12
        } else {
            VramTier::Gb16Plus
        }
    }
}

/// Output resolution tier.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ResolutionTier {
    P1080,
    P1440,
    P2160,
}

impl ResolutionTier {
    pub const ALL: [ResolutionTier; 3] = [
        ResolutionTier::P1080,
        ResolutionTier::P1440,
        ResolutionTier::P2160,
    ];

    pub const fn rank(self) -> u8 {
        match self {
            ResolutionTier::P1080 => 0,
            ResolutionTier::P1440 => 1,
            ResolutionTier::P2160 => 2,
        }
    }

    pub const fn key(self) -> &'static str {
        match self {
            ResolutionTier::P1080 => "1080p",
            ResolutionTier::P1440 => "1440p",
            ResolutionTier::P2160 => "4k",
        }
    }

    pub fn from_key(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "1080p" | "1920x1080" | "fhd" => Some(ResolutionTier::P1080),
            "1440p" | "2560x1440" | "2k" | "qhd" => Some(ResolutionTier::P1440),
            "2160p" | "3840x2160" | "4k" | "uhd" => Some(ResolutionTier::P2160),
            _ => None,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            ResolutionTier::P1080 => "1080p (1920x1080)",
            ResolutionTier::P1440 => "1440p (2560x1440)",
            ResolutionTier::P2160 => "4K (3840x2160)",
        }
    }

    pub const fn resolution_str(self) -> &'static str {
        match self {
            ResolutionTier::P1080 => "1920x1080",
            ResolutionTier::P1440 => "2560x1440",
            ResolutionTier::P2160 => "3840x2160",
        }
    }

    pub const fn dimensions(self) -> (u32, u32) {
        match self {
            ResolutionTier::P1080 => (1920, 1080),
            ResolutionTier::P1440 => (2560, 1440),
            ResolutionTier::P2160 => (3840, 2160),
        }
    }

    pub fn parse_resolution(s: &str) -> Option<Self> {
        if let Some(t) = Self::from_key(s) {
            return Some(t);
        }
        let lower = s.trim().to_ascii_lowercase();
        let (w_str, h_str) = lower.split_once('x')?;
        let w = w_str.trim().parse::<u32>().ok()?;
        let h = h_str.trim().parse::<u32>().ok()?;
        if w > 2560 || h > 1440 {
            Some(ResolutionTier::P2160)
        } else if w > 1920 || h > 1080 {
            Some(ResolutionTier::P1440)
        } else {
            Some(ResolutionTier::P1080)
        }
    }
}

/// Hardware capabilities snapshot shared across all EMU-XBOX binaries.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HardwareCaps {
    pub is_uma: bool,
    pub dedicated_mb: u64,
    pub wddm_budget_mb: u64,
    pub os_ram_mb: u64,
    pub total_uma_mb: u64,
    pub is_nvidia_rtx: bool,
    pub is_amd: bool,
    pub is_rdna4: bool,
    pub is_intel: bool,
}

/// Derived safe configuration for a `(RAM, VRAM, Resolution)` combo.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SafePlan {
    pub console: &'static str,
    pub resolution: ResolutionTier,
    pub upscaler_mode: &'static str,
    pub card_budget_mb: u64,
    pub stream_budget_mb: u64,
    pub ram_budget_mb: u64,
    pub kept_mips_mb: u64,
    pub alias_share: &'static str,
    pub drawn_cap: u32,
    pub texture_drop: u32,
    pub purge_dxil: &'static str,
    pub uma_mode: &'static str,
    pub four_k_output_test: bool,
}

/// Maximum safe output resolution for a VRAM tier.
pub fn max_resolution_for(vram: VramTier, total_uma_mb: u64) -> ResolutionTier {
    match vram {
        VramTier::Gb6 | VramTier::Gb8 => ResolutionTier::P1080,
        VramTier::Gb12 => ResolutionTier::P1440,
        VramTier::Gb16Plus => ResolutionTier::P2160,
        VramTier::UmaAuto => {
            if total_uma_mb < 20_000 {
                ResolutionTier::P1080
            } else if total_uma_mb < 28_000 {
                ResolutionTier::P1440
            } else {
                ResolutionTier::P2160
            }
        }
    }
}

/// Computes a safe VRAM budget in MiB from the live WDDM budget minus safety reserve.
/// Returns `0` when the default auto-scaled ceiling should be used.
pub fn wddm_safe_card_budget_mb(caps: &HardwareCaps, vram: VramTier) -> u64 {
    if vram == VramTier::UmaAuto {
        let total = if caps.total_uma_mb > 0 {
            caps.total_uma_mb
        } else {
            caps.os_ram_mb
        };
        return if total < 20_000 {
            6_500
        } else if total < 28_000 {
            10_500
        } else {
            0
        };
    }

    let tier_ceiling = match vram {
        VramTier::Gb6 => 5_800,
        VramTier::Gb8 => 7_600,
        VramTier::Gb12 => 11_600,
        VramTier::Gb16Plus => 15_600,
        VramTier::UmaAuto => unreachable!(),
    };
    let effective_wddm = if caps.wddm_budget_mb > 0 {
        caps.wddm_budget_mb
    } else if caps.dedicated_mb > 0 {
        caps.dedicated_mb
    } else {
        tier_ceiling
    };
    if vram == VramTier::Gb16Plus && effective_wddm >= 15_000 {
        return 0;
    }
    let reserve = match vram {
        VramTier::Gb6 | VramTier::Gb8 => 900,
        _ => 1_024,
    };
    effective_wddm.min(tier_ceiling).saturating_sub(reserve).max(3_600)
}

/// Derives the complete safe budget and preset parameters from `(RAM, VRAM, Resolution)`.
/// When `four_k_output_test` is true, output resolution is fixed at `3840x2160` (`Quality`,
/// `series-x`) regardless of VRAM tier, while memory budgets stay strictly clamped to WDDM.
pub fn derive_plan(
    caps: &HardwareCaps,
    ram: RamTier,
    vram: VramTier,
    requested_res: ResolutionTier,
    four_k_output_test: bool,
) -> SafePlan {
    let total_uma = if caps.total_uma_mb > 0 {
        caps.total_uma_mb
    } else {
        caps.os_ram_mb
    };
    let max_res = max_resolution_for(vram, total_uma);
    let mut resolution = if four_k_output_test {
        ResolutionTier::P2160
    } else {
        requested_res.min(max_res)
    };

    let alias_6gb = if caps.is_amd && caps.is_uma && total_uma >= 24_000 {
        "off"
    } else {
        "on"
    };
    let (mut console, mut upscaler_mode, mut stream_budget_mb, mut kept_mips_mb, alias_share, mut drawn_cap, texture_drop, uma_mode) =
        match vram {
            VramTier::Gb6 => ("series-s", "performance", 1_800, 128, alias_6gb, 6_000u32, 1u32, "off"),
            VramTier::Gb8 => ("series-s", "balanced", 2_200, 256, "off", 12_000u32, 0u32, "off"),
            VramTier::Gb12 => ("series-x", "quality", 3_400, 512, "off", 12_000u32, 0u32, "off"),
            VramTier::Gb16Plus => ("series-x", "quality", 0, 1_024, "off", 32_000u32, 0u32, "off"),
            VramTier::UmaAuto => {
                if total_uma < 20_000 {
                    ("series-s", "balanced", 2_000, 128, "on", 8_000u32, 0u32, "on")
                } else if total_uma < 28_000 {
                    ("series-x", "quality", 3_400, 512, "off", 16_000u32, 0u32, "on")
                } else {
                    ("series-x", "quality", 0, 1_536, "off", 32_000u32, 0u32, "on")
                }
            }
        };

    let card_budget_mb = wddm_safe_card_budget_mb(caps, vram);

    let (ram_budget_mb, purge_dxil) = match ram {
        RamTier::Gb8 => {
            if !four_k_output_test {
                console = "series-s";
            }
            stream_budget_mb = if stream_budget_mb == 0 {
                2_000
            } else {
                stream_budget_mb.min(2_000)
            };
            drawn_cap = drawn_cap.min(8_000);
            (ram.ram_budget_mb(), "on")
        }
        RamTier::Gb16 => (ram.ram_budget_mb(), "on"),
        RamTier::Gb24 => (ram.ram_budget_mb(), "off"),
        RamTier::Gb32Plus => (0, "off"),
    };

    if four_k_output_test {
        resolution = ResolutionTier::P2160;
        upscaler_mode = "quality";
        console = "series-x";
        match vram {
            VramTier::Gb6 | VramTier::Gb8 => {
                stream_budget_mb = 1_800;
                kept_mips_mb = kept_mips_mb.min(128);
            }
            VramTier::Gb12 => {
                stream_budget_mb = 2_400;
                kept_mips_mb = kept_mips_mb.min(256);
            }
            VramTier::Gb16Plus | VramTier::UmaAuto => {}
        }
    }

    SafePlan {
        console,
        resolution,
        upscaler_mode,
        card_budget_mb,
        stream_budget_mb,
        ram_budget_mb,
        kept_mips_mb,
        alias_share,
        drawn_cap,
        texture_drop,
        purge_dxil,
        uma_mode,
        four_k_output_test,
    }
}

/// Allowed upscaler options for the detected GPU.
pub fn allowed_upscalers(caps: &HardwareCaps) -> &'static [&'static str] {
    if caps.is_nvidia_rtx {
        &["dlss", "fsr", "xess", "off"]
    } else {
        &["fsr", "xess", "off"]
    }
}

/// Allowed FSR runtime versions for the detected GPU.
pub fn allowed_fsr_versions(caps: &HardwareCaps) -> &'static [&'static str] {
    if caps.is_rdna4 {
        &["default", "4-int8", "3.1.6"]
    } else if caps.is_amd {
        &["3.1.6", "4-int8"]
    } else {
        &["3.1.6"]
    }
}

/// Whether frame generation is compatible with the GPU and selected upscaler.
pub fn fg_supported(caps: &HardwareCaps, upscaler: &str) -> bool {
    let up = upscaler.trim().to_ascii_lowercase();
    if up == "off" || up == "none" {
        return false;
    }
    match up.as_str() {
        "dlss" => caps.is_nvidia_rtx,
        "xess" | "fsr" | "default" => true,
        _ => false,
    }
}

pub fn antilag2_supported(caps: &HardwareCaps) -> bool {
    caps.is_amd
}

pub fn reflex_supported(caps: &HardwareCaps) -> bool {
    caps.is_nvidia_rtx
}

/// Whether a dropdown candidate rank is selectable under current safeguard mode.
pub fn is_tier_allowed(detected_rank: u8, candidate_rank: u8, safeguards_on: bool) -> bool {
    !safeguards_on || candidate_rank <= detected_rank
}

/// Whether a resolution option is selectable under current safeguard & 4K Output Test settings.
pub fn is_resolution_allowed(
    caps: &HardwareCaps,
    vram: VramTier,
    res: ResolutionTier,
    safeguards_on: bool,
    four_k_test: bool,
) -> bool {
    if !safeguards_on || four_k_test {
        return true;
    }
    let total_uma = if caps.total_uma_mb > 0 {
        caps.total_uma_mb
    } else {
        caps.os_ram_mb
    };
    res <= max_resolution_for(vram, total_uma)
}

/// Startup request passed by `emu-xbox.exe` or `launch.exe` to `clamp_runtime_request`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RuntimeRequest {
    pub console_series_s: bool,
    pub resolution: Option<ResolutionTier>,
    pub card_budget_mb: Option<u64>,
    pub stream_budget_mb: Option<u64>,
    pub kept_mips_mb: Option<u64>,
}

/// Clamped startup parameters and human-readable log/HUD explanations.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ClampOutcome {
    pub console_series_s: bool,
    pub max_resolution: Option<ResolutionTier>,
    pub card_budget_mb: Option<u64>,
    pub stream_budget_mb: Option<u64>,
    pub kept_mips_mb: Option<u64>,
    pub adjustments: Vec<String>,
}

/// Checks startup settings against detected hardware safeguards.
/// When `safeguards_on` is false, returns the request unchanged.
/// When `four_k_test` is true, resolution and console profile are exempt while
/// WDDM VRAM, streaming, and kept-mips budgets remain enforced.
pub fn clamp_runtime_request(
    caps: &HardwareCaps,
    safeguards_on: bool,
    four_k_test: bool,
    req: RuntimeRequest,
) -> ClampOutcome {
    if !safeguards_on {
        return ClampOutcome {
            console_series_s: req.console_series_s,
            max_resolution: None,
            card_budget_mb: req.card_budget_mb,
            stream_budget_mb: req.stream_budget_mb,
            kept_mips_mb: req.kept_mips_mb,
            adjustments: Vec::new(),
        };
    }

    let ram = RamTier::detect(caps.os_ram_mb);
    let vram = VramTier::detect(caps.is_uma, caps.dedicated_mb, caps.total_uma_mb);
    let requested_res = req.resolution.unwrap_or(ResolutionTier::P1080);
    let plan = derive_plan(caps, ram, vram, requested_res, four_k_test);

    let mut out = ClampOutcome {
        console_series_s: req.console_series_s,
        max_resolution: None,
        card_budget_mb: req.card_budget_mb,
        stream_budget_mb: req.stream_budget_mb,
        kept_mips_mb: req.kept_mips_mb,
        adjustments: Vec::new(),
    };

    if !four_k_test && plan.console == "series-s" && !out.console_series_s {
        out.console_series_s = true;
        out.adjustments.push(format!(
            "console: series-x -> series-s ({}, {})",
            vram.label(),
            ram.label()
        ));
    }

    if !four_k_test {
        if let Some(res) = req.resolution {
            if res > plan.resolution {
                out.max_resolution = Some(plan.resolution);
                out.adjustments.push(format!(
                    "resolution: {} -> {}",
                    res.resolution_str(),
                    plan.resolution.resolution_str()
                ));
            }
        }
    }

    if plan.card_budget_mb > 0 {
        let should_clamp = match out.card_budget_mb {
            None => true,
            Some(cur) => cur > plan.card_budget_mb,
        };
        if should_clamp {
            let prev = out
                .card_budget_mb
                .map_or_else(|| "auto".to_owned(), |m| format!("{m} MB"));
            out.card_budget_mb = Some(plan.card_budget_mb);
            out.adjustments.push(format!(
                "card_budget: {prev} -> {} MB (WDDM safe cap)",
                plan.card_budget_mb
            ));
        }
    }

    if plan.stream_budget_mb > 0 {
        let should_clamp = match out.stream_budget_mb {
            None => true,
            Some(cur) => cur > plan.stream_budget_mb,
        };
        if should_clamp {
            let prev = out
                .stream_budget_mb
                .map_or_else(|| "default".to_owned(), |m| format!("{m} MB"));
            out.stream_budget_mb = Some(plan.stream_budget_mb);
            out.adjustments.push(format!(
                "stream_budget: {prev} -> {} MB",
                plan.stream_budget_mb
            ));
        }
    }

    if plan.kept_mips_mb > 0 {
        if let Some(cur) = out.kept_mips_mb {
            if cur > plan.kept_mips_mb {
                out.kept_mips_mb = Some(plan.kept_mips_mb);
                out.adjustments.push(format!(
                    "kept_mips_mb: {cur} MB -> {} MB",
                    plan.kept_mips_mb
                ));
            }
        }
    }

    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn caps_rtx4060_wddm_tight() -> HardwareCaps {
        HardwareCaps {
            is_uma: false,
            dedicated_mb: 8_192,
            wddm_budget_mb: 6_500,
            os_ram_mb: 16_384,
            total_uma_mb: 0,
            is_nvidia_rtx: true,
            is_amd: false,
            is_rdna4: false,
            is_intel: false,
        }
    }

    #[test]
    fn rtx4060_8gb_matches_wddm_safe_budget_and_forces_series_s_1080p() {
        let caps = caps_rtx4060_wddm_tight();
        assert_eq!(VramTier::detect(false, 8_192, 0), VramTier::Gb8);
        assert_eq!(wddm_safe_card_budget_mb(&caps, VramTier::Gb8), 5_600);

        let out = clamp_runtime_request(
            &caps,
            true,
            false,
            RuntimeRequest {
                console_series_s: false,
                resolution: Some(ResolutionTier::P2160),
                card_budget_mb: None,
                stream_budget_mb: None,
                kept_mips_mb: Some(1_024),
            },
        );
        assert!(out.console_series_s);
        assert_eq!(out.max_resolution, Some(ResolutionTier::P1080));
        assert_eq!(out.card_budget_mb, Some(5_600));
        assert_eq!(out.stream_budget_mb, Some(2_200));
        assert_eq!(out.kept_mips_mb, Some(256));
        assert_eq!(out.adjustments.len(), 5);
    }

    #[test]
    fn four_k_output_test_exempts_res_and_console_but_keeps_memory_safeguards() {
        let caps = caps_rtx4060_wddm_tight();
        let out = clamp_runtime_request(
            &caps,
            true,
            true,
            RuntimeRequest {
                console_series_s: false,
                resolution: Some(ResolutionTier::P2160),
                card_budget_mb: None,
                stream_budget_mb: None,
                kept_mips_mb: Some(512),
            },
        );
        assert!(!out.console_series_s);
        assert_eq!(out.max_resolution, None);
        assert_eq!(out.card_budget_mb, Some(5_600));
        assert_eq!(out.stream_budget_mb, Some(1_800));
        assert_eq!(out.kept_mips_mb, Some(128));
    }

    #[test]
    fn safeguards_off_leaves_all_settings_untouched() {
        let caps = caps_rtx4060_wddm_tight();
        let out = clamp_runtime_request(
            &caps,
            false,
            false,
            RuntimeRequest {
                console_series_s: false,
                resolution: Some(ResolutionTier::P2160),
                card_budget_mb: Some(8_000),
                stream_budget_mb: Some(5_000),
                kept_mips_mb: Some(2_048),
            },
        );
        assert!(!out.console_series_s);
        assert_eq!(out.max_resolution, None);
        assert_eq!(out.card_budget_mb, Some(8_000));
        assert_eq!(out.stream_budget_mb, Some(5_000));
        assert_eq!(out.kept_mips_mb, Some(2_048));
        assert!(out.adjustments.is_empty());
    }

    #[test]
    fn low_ram_forces_series_s_and_caps_stream_budget() {
        let caps = HardwareCaps {
            dedicated_mb: 12_288,
            wddm_budget_mb: 11_400,
            os_ram_mb: 12_288,
            is_intel: true,
            ..Default::default()
        };
        let plan = derive_plan(
            &caps,
            RamTier::detect(caps.os_ram_mb),
            VramTier::detect(false, caps.dedicated_mb, 0),
            ResolutionTier::P1440,
            false,
        );
        assert_eq!(plan.console, "series-s");
        assert_eq!(plan.stream_budget_mb, 2_000);
        assert_eq!(plan.ram_budget_mb, 8_192);
        assert_eq!(plan.purge_dxil, "on");
    }

    #[test]
    fn compatibility_matrix_filters_by_vendor() {
        let nv = caps_rtx4060_wddm_tight();
        assert!(allowed_upscalers(&nv).contains(&"dlss"));
        assert!(reflex_supported(&nv));
        assert!(!antilag2_supported(&nv));
        assert_eq!(allowed_fsr_versions(&nv), &["3.1.6"]);

        let amd_rdna4 = HardwareCaps {
            is_amd: true,
            is_rdna4: true,
            ..Default::default()
        };
        assert!(!allowed_upscalers(&amd_rdna4).contains(&"dlss"));
        assert!(!reflex_supported(&amd_rdna4));
        assert!(antilag2_supported(&amd_rdna4));
        assert!(allowed_fsr_versions(&amd_rdna4).contains(&"default"));
        assert!(fg_supported(&amd_rdna4, "fsr"));
        assert!(!fg_supported(&amd_rdna4, "off"));
    }

    #[test]
    fn uma_32gb_allows_4k_and_keeps_auto_mode() {
        let caps = HardwareCaps {
            is_uma: true,
            dedicated_mb: 16_206,
            os_ram_mb: 16_384,
            total_uma_mb: 32_590,
            is_amd: true,
            ..Default::default()
        };
        let vram = VramTier::detect(caps.is_uma, caps.dedicated_mb, caps.total_uma_mb);
        assert_eq!(vram, VramTier::UmaAuto);
        assert_eq!(max_resolution_for(vram, caps.total_uma_mb), ResolutionTier::P2160);
        let plan = derive_plan(&caps, RamTier::Gb32Plus, vram, ResolutionTier::P2160, false);
        assert_eq!(plan.uma_mode, "on");
        assert_eq!(plan.console, "series-x");
        assert_eq!(plan.card_budget_mb, 0);
        assert_eq!(plan.stream_budget_mb, 0);
        assert_eq!(plan.drawn_cap, 32_000);
    }

    #[test]
    fn gb6_uses_1800_stream_floor_and_disables_alias_on_large_amd_uma() {
        let discrete = HardwareCaps {
            is_uma: false,
            dedicated_mb: 6_144,
            wddm_budget_mb: 5_800,
            os_ram_mb: 16_384,
            ..Default::default()
        };
        let p_disc = derive_plan(&discrete, RamTier::Gb8, VramTier::Gb6, ResolutionTier::P1080, false);
        assert_eq!(p_disc.stream_budget_mb, 1_800);
        assert_eq!(p_disc.alias_share, "on");

        let large_amd_uma = HardwareCaps {
            is_uma: true,
            dedicated_mb: 16_206,
            os_ram_mb: 16_384,
            total_uma_mb: 32_590,
            is_amd: true,
            ..Default::default()
        };
        let p_uma = derive_plan(&large_amd_uma, RamTier::Gb8, VramTier::Gb6, ResolutionTier::P1080, false);
        assert_eq!(p_uma.stream_budget_mb, 1_800);
        assert_eq!(p_uma.alias_share, "off");
    }
}
