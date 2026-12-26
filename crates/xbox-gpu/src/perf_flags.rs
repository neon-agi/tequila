//! Environment-variable feature flags for GPU CPU-overhead optimizations.
//! Every optimization defaults to ON; set `<FLAG>=0` or `<FLAG>=off` to
//! disable it for A/B testing without rebuilding.

use std::sync::OnceLock;

#[inline]
pub(crate) fn env_bool(cell: &OnceLock<bool>, var: &str, label: &str) -> bool {
    *cell.get_or_init(|| {
        let on = flag_on(std::env::var_os(var).as_deref());
        tracing::info!(on, "perf: {label} ({var})");
        on
    })
}

/// Whether a flag's value leaves its optimization on: unset, or anything but
/// `0` / `off`. The value is trimmed first: `set XBOX_OPT_COPY_BATCH=0 ` in a
/// `.cmd` keeps the space, and the switch must still turn the path off.
fn flag_on(value: Option<&std::ffi::OsStr>) -> bool {
    value
        .and_then(|v| v.to_str())
        .map(str::trim)
        .is_none_or(|v| v != "0" && !v.eq_ignore_ascii_case("off"))
}

#[inline]
pub(crate) fn fast_heap_tables() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    env_bool(&ON, "XBOX_FAST_HEAP_TABLES", "fast heap table cache")
}

#[inline]
pub(crate) fn opt_copy_batch() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    env_bool(&ON, "XBOX_OPT_COPY_BATCH", "copy-upload batching & coalescing")
}

#[inline]
pub(crate) fn opt_view_mirror() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    env_bool(&ON, "XBOX_OPT_VIEW_MIRROR", "descriptor view mirror fast path")
}

#[inline]
pub(crate) fn opt_list_reuse() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    env_bool(&ON, "XBOX_OPT_LIST_REUSE", "command-list reset/recycle fast path")
}

#[inline]
pub(crate) fn opt_release_held() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    env_bool(
        &ON,
        "XBOX_OPT_RELEASE_HELD",
        "non-blocking release_held + bounded COM reaper",
    )
}

#[inline]
pub(crate) fn opt_skip_untouched_lists() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    env_bool(
        &ON,
        "XBOX_OPT_SKIP_UNTOUCHED_LISTS",
        "skip submitting untouched title command lists",
    )
}

#[inline]
pub(crate) fn opt_coalesce_exec() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    env_bool(
        &ON,
        "XBOX_OPT_COALESCE_EXEC",
        "coalesce graphics texture/mip pre-lists into main ExecuteCommandLists",
    )
}

#[inline]
pub(crate) fn opt_coalesce_parts() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    env_bool(
        &ON,
        "XBOX_OPT_COALESCE_PARTS",
        "coalesce already-met cut submission parts and single-queue write marks",
    )
}

#[inline]
pub(crate) fn opt_rt_fast_dynamic_blas() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    env_bool(
        &ON,
        "XBOX_OPT_RT_FAST_DYNAMIC_BLAS",
        "prefer fast BVH build for dynamic updatable non-compacted BLASes and coalesce RT batch barriers",
    )
}

#[inline]
pub(crate) fn opt_pace_present() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    env_bool(
        &ON,
        "XBOX_OPT_PACE_PRESENT",
        "GPU-completion present pacing and catch-up oscillation prevention",
    )
}

#[inline]
pub(crate) fn opt_ace_compute() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    env_bool(
        &ON,
        "XBOX_OPT_ACE_COMPUTE",
        "hardware ACE D3D12_COMMAND_LIST_TYPE_COMPUTE queue",
    )
}

#[inline]
pub(crate) fn compact_textures() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    env_bool(
        &ON,
        "XBOX_COMPACT_TEXTURES",
        "compact sparsely occupied texture heaps",
    )
}

#[inline]
pub(crate) fn opt_twin_fast() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    env_bool(
        &ON,
        "XBOX_OPT_TWIN_FAST",
        "lazy depth-plane twin, targeted twin barriers, fused depth_written, compute stencil twin_in",
    )
}

#[inline]
pub(crate) fn opt_rt_fast() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    env_bool(
        &ON,
        "XBOX_OPT_RT_FAST",
        "skip empty give_sizes UAV barrier and cache device-local RT live.table",
    )
}

#[inline]
pub(crate) fn opt_taken_watch() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    env_bool(
        &ON,
        "XBOX_OPT_TAKEN_WATCH",
        "dirty-page watch::writes filter for direct_taken_upload",
    )
}

/// Opt-in (default OFF): adaptive title-frame GPU pacer (auto-off with FG / Anti-Lag 2).
/// Runs #61–#62 measured `off` faster than `on` on Strix Halo 1440p Quality.
#[inline]
pub(crate) fn opt_gpu_pacer() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        let on = std::env::var_os("XBOX_OPT_GPU_PACER")
            .and_then(|v| v.to_str().map(str::trim).map(str::to_owned))
            .is_some_and(|v| v == "1" || v.eq_ignore_ascii_case("on") || v.eq_ignore_ascii_case("true"));
        tracing::info!(on, "perf: adaptive title-frame GPU pacer (auto-off with FG / Anti-Lag 2) (XBOX_OPT_GPU_PACER)");
        on
    })
}

/// Opt-in (default OFF): whether to pass `PREFER_FAST_BUILD` for per-frame TLAS builds.
#[inline]
pub(crate) fn opt_tlas_fast_build() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        let on = std::env::var_os("XBOX_OPT_TLAS_FAST_BUILD")
            .and_then(|v| v.to_str().map(str::trim).map(str::to_owned))
            .is_some_and(|v| v == "1" || v.eq_ignore_ascii_case("on") || v.eq_ignore_ascii_case("true"));
        tracing::info!(on, "perf: opt-in TLAS PREFER_FAST_BUILD (XBOX_OPT_TLAS_FAST_BUILD)");
        on
    })
}

/// Opt-in (default OFF): adaptive `0.25 / 0.25 / 0.50` graphics submission splitting (`sendprep`).
/// Runs #88–#89 showed `-0.85 fps` avg due to +16 WDDM `ExecuteCommandLists` calls/frame despite `-1.49 ms` p99.
#[inline]
pub(crate) fn opt_send_as_prepared() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        let on = std::env::var_os("XBOX_SEND_AS_PREPARED")
            .and_then(|v| v.to_str().map(str::trim).map(str::to_owned))
            .is_some_and(|v| v == "1" || v.eq_ignore_ascii_case("on") || v.eq_ignore_ascii_case("true"));
        tracing::info!(on, "perf: opt-in adaptive 0.25/0.25/0.5 graphics submission splitting (sendprep) (XBOX_SEND_AS_PREPARED)");
        on
    })
}

#[inline]
pub(crate) fn opt_ace_disjoint_sends() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    env_bool(
        &ON,
        "XBOX_OPT_ACE_DISJOINT_SENDS",
        "skip cross-queue ACE waits for disjoint texture-object uploads",
    )
}

#[inline]
pub(crate) fn opt_const_raw_srv_cache() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    env_bool(
        &ON,
        "XBOX_OPT_CONST_RAW_SRV_CACHE",
        "per-list cache for constant-buffer raw SRV dynamic slots",
    )
}

#[inline]
pub(crate) fn opt_rt_opt() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    env_bool(
        &ON,
        "XBOX_OPT_RT_OPT",
        "lossless RT CPU optimizations (ONE_READ, PREBUILD_MEMO, KEPT_PLACE, LIVE_LEAN, SAID_LOCAL)",
    )
}

#[cfg(test)]
mod tests {
    use super::flag_on;
    use std::ffi::OsStr;

    #[test]
    fn unset_or_other_values_leave_the_optimization_on() {
        assert!(flag_on(None));
        assert!(flag_on(Some(OsStr::new("1"))));
        assert!(flag_on(Some(OsStr::new("on"))));
        assert!(flag_on(Some(OsStr::new(""))));
    }

    #[test]
    fn zero_or_off_turn_it_off_even_with_spaces() {
        for v in ["0", "off", "OFF", "Off", "0 ", " 0", "off ", "\t0\r\n"] {
            assert!(
                !flag_on(Some(OsStr::new(v))),
                "{v:?} should turn the flag off"
            );
        }
    }

    #[test]
    fn opt_in_parsing_defaults_off() {
        let parse_opt_in = |value: Option<&OsStr>| {
            value
                .and_then(|v| v.to_str())
                .map(str::trim)
                .is_some_and(|v| v == "1" || v.eq_ignore_ascii_case("on") || v.eq_ignore_ascii_case("true"))
        };
        assert!(!parse_opt_in(None));
        assert!(!parse_opt_in(Some(OsStr::new("0"))));
        assert!(!parse_opt_in(Some(OsStr::new("off"))));
        assert!(parse_opt_in(Some(OsStr::new("1"))));
        assert!(parse_opt_in(Some(OsStr::new("on"))));
        assert!(parse_opt_in(Some(OsStr::new("TRUE"))));
    }
}
