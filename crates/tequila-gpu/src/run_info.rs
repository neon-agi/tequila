//! Per-run metadata injected by `launch.exe` (run ID, mode tag, log filename,
//! `options.ini` path, launcher-managed restart flag) plus live benchmark markers.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU32, Ordering};

/// Exit code returned to `launch.exe` when the user requests a launcher-managed
/// restart (e.g. from the F9 Run Menu or F10 Settings Menu), so `launch.exe`
/// reloads `options.ini`, allocates the next run number, and opens a fresh log.
pub const EXIT_RELAUNCH: i32 = 75;

/// Exit code returned to `launch.exe` when the user chooses "Run Benchmark (Fresh)"
/// in the F9 Run Menu, handing off cleanly to `benchmark.exe --single`.
pub const EXIT_BENCHMARK: i32 = 76;

static MARKERS: AtomicU32 = AtomicU32::new(0);

fn env_trimmed(var: &str) -> String {
    std::env::var(var)
        .ok()
        .map(|v| v.trim().to_owned())
        .unwrap_or_default()
}

/// Auto-incremented run ID assigned by `launch.exe` (`TEQUILA_RUN_ID`), or
/// `None` when launched directly without `launch.exe`.
pub fn id() -> Option<u32> {
    static ID: OnceLock<Option<u32>> = OnceLock::new();
    *ID.get_or_init(|| env_trimmed("TEQUILA_RUN_ID").parse::<u32>().ok().filter(|&n| n > 0))
}

/// Short mode tag for this run (`TEQUILA_RUN_TAG`, e.g. `sx-8t-sq-prof`).
pub fn tag() -> &'static str {
    static TAG: OnceLock<String> = OnceLock::new();
    TAG.get_or_init(|| env_trimmed("TEQUILA_RUN_TAG"))
}

/// Log filename for this run (`TEQUILA_RUN_LOG`, e.g. `run046-sx-8t-sq-prof.log`).
pub fn log_name() -> &'static str {
    static LOG: OnceLock<String> = OnceLock::new();
    LOG.get_or_init(|| env_trimmed("TEQUILA_RUN_LOG"))
}

/// Path to `runner\options.ini` passed by `launch.exe` (`TEQUILA_OPTIONS_INI`).
pub fn options_ini() -> Option<&'static Path> {
    static PATH: OnceLock<Option<PathBuf>> = OnceLock::new();
    PATH.get_or_init(|| {
        let s = env_trimmed("TEQUILA_OPTIONS_INI");
        (!s.is_empty()).then(|| PathBuf::from(s))
    })
    .as_deref()
}

/// Whether `launch.exe` spawned this process and handles [`EXIT_RELAUNCH`].
pub fn launcher_managed() -> bool {
    static MANAGED: OnceLock<bool> = OnceLock::new();
    *MANAGED.get_or_init(|| env_trimmed("TEQUILA_LAUNCHER_MANAGED") == "1")
}

/// Whether this launch is an automated fresh-game benchmark (`TEQUILA_BENCH_MODE=1`).
pub fn is_benchmark() -> bool {
    static BENCH: OnceLock<bool> = OnceLock::new();
    *BENCH.get_or_init(|| env_trimmed("TEQUILA_BENCH_MODE") == "1")
}

/// Whether this launch uses the fixed `4K Output Test` profile (`TEQUILA_4K_OUTPUT_TEST=1`).
pub fn is_4k_output_test() -> bool {
    static TEST4K: OnceLock<bool> = OnceLock::new();
    *TEST4K.get_or_init(|| env_trimmed("TEQUILA_4K_OUTPUT_TEST") == "1")
}

/// Whether automatic VRAM/RAM safeguards are enabled (`TEQUILA_SAFEGUARDS`, default ON).
pub fn safeguards_enabled() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        !matches!(
            env_trimmed("TEQUILA_SAFEGUARDS").to_ascii_lowercase().as_str(),
            "0" | "off" | "false" | "disabled"
        )
    })
}

fn flag_on(val: &str) -> bool {
    let v = val.trim();
    v != "0" && !v.eq_ignore_ascii_case("off")
}

fn format_summary(workers: &str, ace: &str, fw: &str, prof: &str, dred: &str, bench: bool) -> String {
    let ace_on = flag_on(ace);
    let fw_on = flag_on(fw);
    let prof_trimmed = prof.trim();
    let prof_on = !prof_trimmed.is_empty() && prof_trimmed != "0";
    let dred_on = dred.trim() == "1";

    let queue = match workers.trim() {
        "5" if ace_on => "5T-ACE",
        "5" => "5T-DIR2",
        "6" => "6T",
        "7" => "7T",
        _ => "8T-SQ",
    };

    let mut parts = vec![
        queue.to_owned(),
        format!("ACE:{}", if ace_on { "on" } else { "off" }),
        format!("FW:{}", if fw_on { "on" } else { "off" }),
        format!("PROF:{}", if prof_on { "on" } else { "off" }),
    ];
    if dred_on {
        parts.push("DRED:on".to_owned());
    }
    if bench {
        parts.push("BENCH".to_owned());
    }
    if is_4k_output_test() {
        parts.push("4K OUTPUT TEST".to_owned());
    }
    parts.join(" | ")
}

/// Concise summary of the active runtime/benchmark flags for logs and menus.
pub fn active_summary() -> String {
    format_summary(
        &env_trimmed("TEQUILA_SUBRENDER_WORKERS"),
        &env_trimmed("TEQUILA_OPT_ACE_COMPUTE"),
        &env_trimmed("TEQUILA_OPT_FENCE_WAIT"),
        &env_trimmed("TEQUILA_CARD_TIMES"),
        &env_trimmed("TEQUILA_D3D12_DRED"),
        is_benchmark(),
    )
}

/// Allocates and returns the next 1-based benchmark marker number for this run.
pub fn next_marker() -> u32 {
    MARKERS.fetch_add(1, Ordering::Relaxed) + 1
}

/// Returns how many benchmark markers have been dropped so far in this run.
pub fn current_marker_count() -> u32 {
    MARKERS.load(Ordering::Relaxed)
}

#[cfg(test)]
mod tests {
    use super::format_summary;

    #[test]
    fn summary_formats_default_single_queue_and_flags() {
        assert_eq!(
            format_summary("", "", "", "", "", false),
            "8T-SQ | ACE:on | FW:on | PROF:off"
        );
        assert_eq!(
            format_summary("8", "1", "1", "1", "0", true),
            "8T-SQ | ACE:on | FW:on | PROF:on | BENCH"
        );
    }

    #[test]
    fn summary_formats_five_thread_ace_and_dir2_modes() {
        assert_eq!(
            format_summary("5", "", "", "1", "1", false),
            "5T-ACE | ACE:on | FW:on | PROF:on | DRED:on"
        );
        assert_eq!(
            format_summary("5", "off", "0", "0", "", true),
            "5T-DIR2 | ACE:off | FW:off | PROF:off | BENCH"
        );
        assert_eq!(
            format_summary("6", "1", "1", "", "", false),
            "6T | ACE:on | FW:on | PROF:off"
        );
        assert_eq!(
            format_summary("7", "0", "off", "1", "", false),
            "7T | ACE:off | FW:off | PROF:on"
        );
    }
}
