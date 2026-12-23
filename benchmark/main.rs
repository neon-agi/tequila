//! Standalone automated fresh-game benchmark, PresentMon capture, benchmark report
//! submission-pack generator, and autonomous history/comparison runner for TEQUILA.
//!
//! Compiles with pure `std` and `-D warnings` into `installed\benchmark.exe`.
//! Real saves under `runner\data\` are never modified: every run executes
//! against a freshly wiped `runner\bench\active_data\7952987A\` directory
//! containing only `settings.ini` (and `menu_style.ini` if present).

#[path = "../tools/hw_detect.rs"]
mod hw_detect;
#[path = "../tools/safeguards.rs"]
mod safeguards;

const TPL_GOLDEN_FULL: &str = include_str!("../presets/bench-golden-save.script");
const TPL_GOLDEN_QUICK: &str = include_str!("../presets/bench-golden-save-quick.script");
const TPL_FRESH_FULL: &str = include_str!("../presets/bench-fresh-boot.script");
const TPL_FRESH_QUICK: &str = include_str!("../presets/bench-fresh-boot-quick.script");

fn caps_from_hw(hw: &hw_detect::HardwareReport) -> safeguards::HardwareCaps {
    safeguards::HardwareCaps {
        is_uma: hw.gpu.is_uma,
        dedicated_mb: hw.gpu.dedicated_mb,
        wddm_budget_mb: hw.gpu.wddm_budget_mb,
        os_ram_mb: hw.os_ram_mb,
        total_uma_mb: hw.total_uma_mb,
        is_nvidia_rtx: hw.gpu.vendor.is_nvidia(),
        is_amd: hw.gpu.vendor.is_amd(),
        is_rdna4: hw.gpu.vendor.is_rdna4(),
        is_intel: hw.gpu.vendor.is_intel(),
    }
}

use std::collections::HashMap;
use std::env;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const TITLE_ID_DIR: &str = "7952987A";

#[derive(Clone, Debug)]
struct RunSpec {
    label: String,
    overrides: Vec<(String, String)>,
}

struct Config {
    mode: Mode,
    label: String,
    label_explicit: bool,
    golden: Option<String>,
    fresh_boot: bool,
    custom_settings: bool,
    strict_4k: bool,
    current_res: bool,
    duration_mode: Option<bool>,
    repeat: usize,
    script: Option<PathBuf>,
    settings: Option<PathBuf>,
    timeout_secs: u64,
    timeout_explicit: bool,
    compile_timeout_secs: u64,
    cooldown_secs: u64,
    profile: bool,
    profile_explicit: bool,
    no_warmup: bool,
    no_presentmon: bool,
    no_screenshot: bool,
    cli_console: Option<bool>,
    intro: bool,
    from_launcher: bool,
}

enum Mode {
    Single,
    AbAce,
    AbFence,
    Suite(PathBuf),
    History,
    Compare(u32, u32),
    CompareLatest,
    SaveGolden(String),
    ListGolden,
}

struct WindowSample {
    draws: u32,
    fps: f64,
    prep_ms: f64,
    med_ms: f64,
    p99_ms: f64,
    jmed_ms: f64,
    jp95_ms: f64,
    gfx_ms: Option<f64>,
    cmp_ms: Option<f64>,
    kinds: Vec<(String, f64)>,
    in_bench: bool,
}

#[derive(Clone, Debug, Default)]
struct PmStats {
    source: String,
    frames: usize,
    duration_s: f64,
    fps_avg: f64,
    med_ms: f64,
    p95_ms: f64,
    p99_ms: f64,
    low1_fps: f64,
    low01_fps: f64,
    jmed_ms: f64,
    jp95_ms: f64,
    gpu_busy_ms: f64,
    gpu_bound_pct: f64,
    cpu_busy_ms: f64,
    dropped: u64,
}

#[derive(Clone, Debug)]
struct RunSummary {
    run_id: u32,
    label: String,
    tag: String,
    version: String,
    log_name: String,
    pm_csv_name: String,
    report_pm_csv_name: String,
    frame_csv_name: String,
    screenshot_name: String,
    status: String,
    elapsed_secs: f64,
    res: String,
    upscaler_mode: String,
    rt_summary: String,
    fg_mode: String,
    gpu_name: String,
    driver_version: String,
    peak_vram_l1_gb: f64,
    peak_ram_gb: f64,
    error_count: u32,
    markers: Vec<String>,
    scope: String,
    windows: usize,
    fps_avg: f64,
    fps_peak: f64,
    med_ms: f64,
    p99_ms: f64,
    jmed_ms: f64,
    jp95_ms: f64,
    prep_ms: f64,
    prep_per_1k: f64,
    gfx_ms: Option<f64>,
    cmp_ms: Option<f64>,
    pm: Option<PmStats>,
    top_kinds: Vec<(String, f64)>,
    compliance: String,
    draws_med: u32,
    draws_min: u32,
    low_draw_windows: usize,
    low_draw_stretches: usize,
    low_draw_note: String,
    is_4k_output_test: bool,
}

fn print_usage() {
    println!(
        "\
TEQUILA Automated Benchmark & PresentMon Runner

USAGE:
  benchmark.exe [OPTIONS]

MODES:
  (default) / --single       Run 1 benchmark (300s full loop; 4K Quality default on >=8 GB GPUs)
  --4k                       4K Output Test (3840x2160 Quality, Series X, WDDM memory safeguards ON; 300s full default)
  --ab-ace                   Compare 8T-SQ (default) vs 5T-ACE (recording_threads=5) (70s quick default)
  --ab-fence                 Compare fence_wait=on vs fence_wait=off (70s quick default)
  --suite <path>             Run custom [run:<label>] suite INI layered over options.ini (70s quick default)
  --history                  Print autonomous progress ledger (runner\\bench\\history.jsonl)
  --compare <runA> <runB>    Side-by-side comparison of two run IDs (from history or logs)
  --compare-latest           Compare the last two runs in history.jsonl
  --save-golden <name>       Snapshot current runner\\data\\ saves to runner\\bench\\golden\\<name>
  --list-golden              List saved golden snapshots

OPTIONS:
  --full                     Force full 5-minute (300s measured) looped benchmark route
  --quick                    Force quick 70s looped benchmark route
  --golden <name>            Run against a fresh copy of golden snapshot <name>
  --fresh-boot               Force no-save fresh boot (skip auto-selected golden save)
  --current-res              Benchmark your currently saved GameSetup resolution instead of defaulting to 4K
  --custom-settings          Disable default benchmark sanitization (allow FG 2x, custom presets, etc.)
  --label <name>             Custom label for --single (default: current or golden name)
  --repeat <N>               Repeat each config N times (default: 1)
  --script <path>            Input script (default: golden-save[-quick].script or fresh-boot[-quick].script)
  --settings <path>          Override settings.ini preset for isolated bench runs
  --timeout <secs>           Post-ready (r0s) benchmark watchdog timeout (default: 600s full / 240s quick)
  --compile-timeout <secs>   First-run shader & pipeline compile timeout before r0s (default: 3600)
  --cooldown <secs>          Sleep between suite runs in seconds (default: 10)
  --no-warmup                Skip automatic one-time cold-cache warmup pass on fresh installs
  --profile                  Enable TEQUILA_CARD_TIMES=1 GPU/CPU pass profiling (off by default)
  --no-profile               Force TEQUILA_CARD_TIMES=0 (default for --single / --4k)
  --no-presentmon            Skip PresentMon CSV capture (still writes native frames.csv)
  --no-screenshot            Skip mid-benchmark proof PNG screenshot capture
  --series-s | --series-x    Force console profile
  --intro                    Do not pass -skipToIIS
  --from-launcher            Pause on exit when launched from launch.exe / F9
  -h, --help                 Show this help text"
    );
}

fn parse_args() -> Result<Option<Config>, String> {
    let mut cfg = Config {
        mode: Mode::Single,
        label: "current".to_owned(),
        label_explicit: false,
        golden: None,
        fresh_boot: false,
        custom_settings: false,
        strict_4k: false,
        current_res: false,
        duration_mode: None,
        repeat: 1,
        script: None,
        settings: None,
        timeout_secs: 600,
        timeout_explicit: false,
        compile_timeout_secs: 3600,
        cooldown_secs: 10,
        profile: false,
        profile_explicit: false,
        no_warmup: false,
        no_presentmon: false,
        no_screenshot: false,
        cli_console: None,
        intro: false,
        from_launcher: false,
    };

    let args: Vec<String> = env::args().skip(1).collect();
    let mut i = 0;
    while i < args.len() {
        let arg = args[i].as_str();
        let next_val = |idx: &mut usize, flag: &str| -> Result<String, String> {
            *idx += 1;
            args.get(*idx)
                .cloned()
                .ok_or_else(|| format!("Missing value for {flag}"))
        };
        match arg.to_ascii_lowercase().as_str() {
            "-h" | "--help" => {
                print_usage();
                return Ok(None);
            }
            "--single" => cfg.mode = Mode::Single,
            "--ab-ace" => cfg.mode = Mode::AbAce,
            "--ab-fence" => cfg.mode = Mode::AbFence,
            "--history" => cfg.mode = Mode::History,
            "--compare-latest" => cfg.mode = Mode::CompareLatest,
            "--compare" => {
                let a = next_val(&mut i, "--compare")?
                    .parse::<u32>()
                    .map_err(|_| "Invalid runA for --compare".to_owned())?;
                let b = next_val(&mut i, "--compare")?
                    .parse::<u32>()
                    .map_err(|_| "Invalid runB for --compare".to_owned())?;
                cfg.mode = Mode::Compare(a, b);
            }
            "--suite" => {
                let p = next_val(&mut i, "--suite")?;
                cfg.mode = Mode::Suite(PathBuf::from(p));
            }
            "--save-golden" => {
                let name = sanitize_label(&next_val(&mut i, "--save-golden")?);
                cfg.mode = Mode::SaveGolden(name);
            }
            "--list-golden" => cfg.mode = Mode::ListGolden,
            "--golden" => {
                let name = sanitize_label(&next_val(&mut i, "--golden")?);
                cfg.golden = Some(name);
            }
            "--fresh-boot" => cfg.fresh_boot = true,
            "--custom-settings" => cfg.custom_settings = true,
            "--4k" => {
                cfg.strict_4k = true;
                if !cfg.label_explicit {
                    cfg.label = "4k".to_owned();
                }
            }
            "--current-res" => {
                cfg.current_res = true;
            }
            "--full" => cfg.duration_mode = Some(true),
            "--quick" => cfg.duration_mode = Some(false),
            "--label" => {
                cfg.label = sanitize_label(&next_val(&mut i, "--label")?);
                cfg.label_explicit = true;
            }
            "--repeat" => {
                let raw = next_val(&mut i, "--repeat")?;
                cfg.repeat = raw
                    .parse::<usize>()
                    .ok()
                    .filter(|&n| n >= 1)
                    .ok_or_else(|| format!("Invalid --repeat value: {raw}"))?;
            }
            "--script" => cfg.script = Some(PathBuf::from(next_val(&mut i, "--script")?)),
            "--settings" => cfg.settings = Some(PathBuf::from(next_val(&mut i, "--settings")?)),
            "--timeout" => {
                let raw = next_val(&mut i, "--timeout")?;
                cfg.timeout_secs = raw
                    .parse::<u64>()
                    .ok()
                    .filter(|&n| n >= 10)
                    .ok_or_else(|| format!("Invalid --timeout value: {raw}"))?;
                cfg.timeout_explicit = true;
            }
            "--compile-timeout" => {
                let raw = next_val(&mut i, "--compile-timeout")?;
                cfg.compile_timeout_secs = raw
                    .parse::<u64>()
                    .ok()
                    .filter(|&n| n >= 60)
                    .ok_or_else(|| format!("Invalid --compile-timeout value: {raw}"))?;
            }
            "--cooldown" => {
                let raw = next_val(&mut i, "--cooldown")?;
                cfg.cooldown_secs = raw
                    .parse::<u64>()
                    .ok()
                    .ok_or_else(|| format!("Invalid --cooldown value: {raw}"))?;
            }
            "--profile" => {
                cfg.profile = true;
                cfg.profile_explicit = true;
            }
            "--no-profile" => {
                cfg.profile = false;
                cfg.profile_explicit = true;
            }
            "--no-warmup" => cfg.no_warmup = true,
            "--no-presentmon" => cfg.no_presentmon = true,
            "--no-screenshot" => cfg.no_screenshot = true,
            "--series-s" | "-seriess" | "-s" => cfg.cli_console = Some(true),
            "--series-x" | "-seriesx" | "-x" => cfg.cli_console = Some(false),
            "--intro" => cfg.intro = true,
            "--from-launcher" => cfg.from_launcher = true,
            other => return Err(format!("Unknown argument: {other}\nRun benchmark.exe --help for usage.")),
        }
        i += 1;
    }
    Ok(Some(cfg))
}

fn sanitize_label(raw: &str) -> String {
    let mut out = String::new();
    for c in raw.trim().chars() {
        if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
            out.push(c.to_ascii_lowercase());
        } else if c.is_whitespace() && !out.ends_with('-') {
            out.push('-');
        }
    }
    let out = out.trim_matches('-');
    if out.is_empty() { "run".to_owned() } else { out.to_owned() }
}

fn read_build_version(runner_dir: &Path) -> String {
    if let Ok(text) = fs::read_to_string(runner_dir.join("BUILD.txt")) {
        for line in text.lines() {
            if let Some(rest) = line.strip_prefix("release:") {
                let v = rest.trim();
                if !v.is_empty() {
                    return v.to_owned();
                }
            }
        }
    }
    "source".to_owned()
}

fn parse_options(path: &Path) -> HashMap<String, String> {
    let mut opts = HashMap::new();
    let Ok(content) = fs::read_to_string(path) else {
        return opts;
    };
    for line in content.lines() {
        let stripped = match line.find([';', '#']) {
            Some(idx) => &line[..idx],
            None => line,
        }
        .trim()
        .trim_start_matches('\u{FEFF}');
        if stripped.is_empty() {
            continue;
        }
        if let Some((k, v)) = stripped.split_once('=') {
            opts.insert(k.trim().to_ascii_lowercase(), v.trim().to_ascii_lowercase());
        }
    }
    opts
}

fn parse_suite(path: &Path) -> Result<Vec<RunSpec>, String> {
    let content = fs::read_to_string(path)
        .map_err(|e| format!("Failed to read suite file {}: {e}", path.display()))?;
    let mut specs: Vec<RunSpec> = Vec::new();
    let mut current: Option<RunSpec> = None;
    for (idx, line) in content.lines().enumerate() {
        let stripped = match line.find([';', '#']) {
            Some(i) => &line[..i],
            None => line,
        }
        .trim()
        .trim_start_matches('\u{FEFF}');
        if stripped.is_empty() {
            continue;
        }
        if let Some(sec) = stripped.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
            if let Some(prev) = current.take() {
                specs.push(prev);
            }
            let raw_label = sec
                .strip_prefix("run:")
                .or_else(|| sec.strip_prefix("RUN:"))
                .unwrap_or(sec)
                .trim();
            current = Some(RunSpec {
                label: sanitize_label(raw_label),
                overrides: Vec::new(),
            });
            continue;
        }
        if let Some((k, v)) = stripped.split_once('=') {
            let Some(spec) = current.as_mut() else {
                return Err(format!("Suite {} line {}: key=value before [run:<label>]", path.display(), idx + 1));
            };
            spec.overrides.push((k.trim().to_ascii_lowercase(), v.trim().to_ascii_lowercase()));
        } else {
            return Err(format!("Suite {} line {}: invalid line `{stripped}`", path.display(), idx + 1));
        }
    }
    if let Some(prev) = current.take() {
        specs.push(prev);
    }
    if specs.is_empty() {
        return Err(format!("No [run:<label>] sections found in {}", path.display()));
    }
    Ok(specs)
}

fn opt<'a>(opts: &'a HashMap<String, String>, key: &str, default: &'a str) -> &'a str {
    opts.get(key).map(String::as_str).unwrap_or(default)
}

fn resolve_game_exe(root: &Path, runner_dir: &Path) -> Result<PathBuf, String> {
    let local = root.join("game").join("game_scarlett_master.exe");
    if local.is_file() {
        return Ok(local);
    }
    if let Ok(env_dir) = env::var("TEQUILA_GAME_DIR") {
        let p = PathBuf::from(env_dir.trim());
        let candidate = if p.is_file() { p } else { p.join("game_scarlett_master.exe") };
        if candidate.is_file() {
            return Ok(candidate);
        }
    }
    if let Ok(saved) = fs::read_to_string(runner_dir.join("game_dir.txt")) {
        let trimmed = saved.trim().trim_matches('"');
        if !trimmed.is_empty() {
            let p = PathBuf::from(trimmed);
            let candidate = if p.is_file() { p } else { p.join("game_scarlett_master.exe") };
            if candidate.is_file() {
                return Ok(candidate);
            }
        }
    }
    Err("Game executable not found. Check runner\\game_dir.txt.".to_owned())
}

fn find_presentmon_cli(runner_dir: &Path) -> Option<PathBuf> {
    let bundled = runner_dir
        .join("bin")
        .join("presentmon")
        .join("PresentMon-2.6.0-x64.exe");
    if bundled.is_file() {
        return Some(bundled);
    }
    let system = PathBuf::from(
        r"C:\Program Files\Intel\PresentMon\PresentMonConsoleApplication\PresentMon-2.6.0-x64.exe",
    );
    if system.is_file() {
        return Some(system);
    }
    None
}

fn scan_max_run_id(dir: &Path) -> u32 {
    let Ok(entries) = fs::read_dir(dir) else {
        return 0;
    };
    let mut max_id = 0u32;
    for entry in entries.flatten() {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if name.len() < 4 || !name[..3].eq_ignore_ascii_case("run") {
            continue;
        }
        let digits: String = name[3..].chars().take_while(|c| c.is_ascii_digit()).collect();
        if let Ok(n) = digits.parse::<u32>() {
            max_id = max_id.max(n);
        }
    }
    max_id
}

fn allocate_run_id(root: &Path, logs_dir: &Path) -> u32 {
    let counter_path = logs_dir.join("next_run.txt");
    let saved = fs::read_to_string(&counter_path)
        .ok()
        .and_then(|s| s.trim().parse::<u32>().ok());
    let max_logs = scan_max_run_id(logs_dir);
    let max_docs = root
        .parent()
        .map(|p| scan_max_run_id(&p.join("docs").join("runs")))
        .unwrap_or(0);
    let run_id = saved
        .unwrap_or(0)
        .max(max_logs.saturating_add(1))
        .max(max_docs.saturating_add(1))
        .max(1);
    let _ = fs::write(&counter_path, format!("{}\r\n", run_id + 1));
    run_id
}

fn find_log_for_run(root: &Path, logs_dir: &Path, run_id: u32) -> Option<PathBuf> {
    let pad = format!("run{run_id:03}-");
    let plain = format!("run{run_id}-");
    let mut dirs = vec![logs_dir.to_path_buf()];
    if let Some(p) = root.parent() {
        dirs.push(p.join("docs").join("runs"));
    }
    for dir in dirs {
        let Ok(entries) = fs::read_dir(&dir) else { continue };
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            let lower = name.to_ascii_lowercase();
            if lower.ends_with(".log") && (lower.starts_with(&pad) || lower.starts_with(&plain)) {
                return Some(entry.path());
            }
        }
    }
    None
}

fn build_run_tag(label: &str, series_s: bool, opts: &HashMap<String, String>, profile: bool) -> String {
    let mut tag = format!("bench-{label}-{}", if series_s { "ss-" } else { "sx-" });
    let queue = match opt(opts, "recording_threads", "default") {
        "5" => {
            if matches!(opt(opts, "ace_compute", "default"), "off" | "0") {
                "5t-dir2"
            } else {
                "5t-ace"
            }
        }
        "6" => "6t",
        "7" => "7t",
        _ => "8t-sq",
    };
    tag.push_str(queue);
    if profile {
        tag.push_str("-prof");
    }
    if opt(opts, "gpu_debug", "off") == "on" {
        tag.push_str("-dbg");
    }
    if matches!(opt(opts, "fence_wait", "default"), "off" | "0") {
        tag.push_str("-nofw");
    }
    tag
}

fn append_runs_tsv(logs_dir: &Path, run_id: u32, tag: &str, log_name: &str, exit_code: i32) {
    let tsv = logs_dir.join("runs.tsv");
    let needs_header = !tsv.is_file();
    if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(&tsv) {
        if needs_header {
            let _ = write!(f, "run_id\ttag\tlog_file\texit_code\r\n");
        }
        let _ = write!(f, "{run_id}\t{tag}\t{log_name}\t{exit_code}\r\n");
        let _ = f.flush();
    }
}

fn copy_dir_all(src: &Path, dst: &Path) -> Result<(u64, u64), String> {
    fs::create_dir_all(dst)
        .map_err(|e| format!("Failed to create {}: {e}", dst.display()))?;
    let mut files = 0u64;
    let mut bytes = 0u64;
    for entry in fs::read_dir(src).map_err(|e| format!("Failed to read {}: {e}", src.display()))? {
        let entry = entry.map_err(|e| format!("Failed reading dir entry in {}: {e}", src.display()))?;
        let from = entry.path();
        let to = dst.join(entry.file_name());
        let ft = entry
            .file_type()
            .map_err(|e| format!("Failed reading type of {}: {e}", from.display()))?;
        if ft.is_dir() {
            let (f, b) = copy_dir_all(&from, &to)?;
            files += f;
            bytes += b;
        } else if ft.is_file() {
            let len = fs::copy(&from, &to)
                .map_err(|e| format!("Failed copying {} -> {}: {e}", from.display(), to.display()))?;
            files += 1;
            bytes += len;
        }
    }
    Ok((files, bytes))
}

fn save_golden(runner_dir: &Path, bench_dir: &Path, name: &str) -> Result<(), String> {
    let src_title = runner_dir.join("data").join(TITLE_ID_DIR);
    let src_saves = src_title.join("saves");
    if !src_saves.is_dir() {
        return Err(format!("No saves directory found at {}", src_saves.display()));
    }
    let has_entries = fs::read_dir(&src_saves)
        .map_err(|e| format!("Failed reading {}: {e}", src_saves.display()))?
        .next()
        .is_some();
    if !has_entries {
        return Err(format!("Saves directory is empty: {}", src_saves.display()));
    }

    let dst_title = bench_dir.join("golden").join(name).join(TITLE_ID_DIR);
    if let Some(parent) = dst_title.parent()
        && parent.exists()
    {
        fs::remove_dir_all(parent)
            .map_err(|e| format!("Failed clearing {}: {e}", parent.display()))?;
    }
    fs::create_dir_all(&dst_title)
        .map_err(|e| format!("Failed creating {}: {e}", dst_title.display()))?;

    // Only snapshot `saves\` — omit `storage\settings\settings.xml` so engine XML defaults stay clean & lossless.
    let (files, bytes) = copy_dir_all(&src_saves, &dst_title.join("saves"))?;
    println!("Saved golden snapshot `{name}` -> {}", dst_title.display());
    println!("  Copied {files} files ({:.2} MB) — storage\\settings.xml, settings.ini & temp\\ excluded.", bytes as f64 / (1024.0 * 1024.0));
    println!("\nBenchmark it anytime with:");
    println!("  benchmark.exe --golden {name}");
    println!("  benchmark.exe --golden {name} --ab-ace");
    Ok(())
}

fn list_golden(bench_dir: &Path) {
    let golden_root = bench_dir.join("golden");
    let Ok(entries) = fs::read_dir(&golden_root) else {
        println!("No golden snapshots saved yet ({}).", golden_root.display());
        return;
    };
    let mut names = Vec::new();
    for entry in entries.flatten() {
        if entry.file_type().is_ok_and(|ft| ft.is_dir()) {
            names.push(entry.file_name().to_string_lossy().into_owned());
        }
    }
    names.sort();
    if names.is_empty() {
        println!("No golden snapshots saved yet ({}).", golden_root.display());
    } else {
        println!("Golden snapshots in {}:", golden_root.display());
        for n in names {
            println!("  - {n}");
        }
    }
}

fn find_any_golden(bench_dir: &Path) -> Option<String> {
    let golden_root = bench_dir.join("golden");
    if golden_root.join("default").join(TITLE_ID_DIR).join("saves").is_dir() {
        return Some("default".to_owned());
    }
    let Ok(entries) = fs::read_dir(&golden_root) else {
        return None;
    };
    let mut names = Vec::new();
    for entry in entries.flatten() {
        if entry.file_type().is_ok_and(|ft| ft.is_dir())
            && entry.path().join(TITLE_ID_DIR).join("saves").is_dir()
        {
            names.push(entry.file_name().to_string_lossy().into_owned());
        }
    }
    names.sort();
    names.into_iter().next()
}

fn has_live_user_saves(runner_dir: &Path) -> bool {
    let saves_dir = runner_dir.join("data").join(TITLE_ID_DIR).join("saves");
    fs::read_dir(saves_dir).is_ok_and(|mut it| it.next().is_some())
}

fn print_missing_golden_guide(has_live_saves: bool) {
    println!("+------------------------------------------------------------------------+");
    println!("|                  NO GOLDEN SAVE SNAPSHOT FOUND                         |");
    println!("+------------------------------------------------------------------------+");
    println!("| A golden save lets benchmark.exe skip the intro/setup and run clean,   |");
    println!("| repeatable 5-minute (300s) looped world benchmarks (~6 min total).     |");
    println!("|                                                                        |");
    println!("| HOW TO CREATE YOUR OWN GOLDEN SAVE (3 steps):                          |");
    println!("|   1. Run launch.exe, finish initial setup & load into your scene.      |");
    println!("|   2. Manual-save via Pause Menu -> Game, then close the game cleanly.  |");
    println!("|   3. Run:  .\\benchmark.exe --save-golden default                       |");
    println!("|      (Snapshots ONLY saves\\ -- settings.xml & settings.ini stay clean.)|");
    println!("|                                                                        |");
    println!("| HOW TO USE IT:                                                         |");
    println!("|   .\\benchmark.exe                 Auto-uses golden save (300s full)    |");
    println!("|   .\\benchmark.exe --quick         Fast 70s looped run                  |");
    println!("|   .\\benchmark.exe --4k            4K Output Test (WDDM safeguards ON)  |");
    println!("|   .\\benchmark.exe --golden <name> Pick a specific named snapshot       |");
    println!("|   .\\benchmark.exe --fresh-boot    Skip golden save (full intro boot)   |");
    println!("|                                                                        |");
    if has_live_saves {
        println!("| NOTE: Existing saves were detected in runner\\data\\7952987A\\saves\\!     |");
        println!("|       You can snapshot them right now below without relaunching.       |");
    } else {
        println!("| NOTE: Isolated golden saves are stored under runner\\bench\\golden\\.     |");
        println!("|       Portable ZIP builds keep zero save files for clean distribution. |");
    }
    println!("+------------------------------------------------------------------------+\n");
}

fn pause_enter() {
    print!("\nPress Enter to close...");
    let _ = io::stdout().flush();
    let mut buf = [0u8; 1];
    let _ = io::stdin().read(&mut buf);
}

fn upsert_ini_keys(path: &Path, updates: &[(&str, &str)]) -> Result<(), String> {
    let base = fs::read_to_string(path).unwrap_or_else(|_| "[picture]\r\n".to_owned());
    let mut remaining: Vec<(&str, &str)> = updates.to_vec();
    let mut out_lines: Vec<String> = Vec::new();
    for line in base.lines() {
        let trimmed = line.trim_start();
        if !trimmed.starts_with(';')
            && !trimmed.starts_with('#')
            && !trimmed.starts_with('[')
            && let Some((raw_k, _)) = trimmed.split_once('=')
        {
            let key_clean = raw_k.trim();
            if let Some(pos) = remaining.iter().position(|(uk, _)| uk.eq_ignore_ascii_case(key_clean)) {
                let (_, new_val) = remaining.remove(pos);
                out_lines.push(format!("{key_clean} = {new_val}"));
                continue;
            } else if updates.iter().any(|(uk, _)| uk.eq_ignore_ascii_case(key_clean)) {
                continue;
            }
        }
        out_lines.push(line.to_owned());
    }
    for (k, v) in remaining {
        out_lines.push(format!("{k} = {v}"));
    }
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("Failed creating {}: {e}", parent.display()))?;
    }
    fs::write(path, format!("{}\r\n", out_lines.join("\r\n")))
        .map_err(|e| format!("Failed writing {}: {e}", path.display()))
}

fn cache_warm_status(runner_dir: &Path) -> (bool, String) {
    let p_dir = runner_dir.join("cache").join("pipelines");
    let cs_sz = fs::metadata(p_dir.join("created-shaders.bin")).map_or(0, |m| m.len());
    let cp_sz = fs::metadata(p_dir.join("created-pipelines.bin")).map_or(0, |m| m.len());
    let dr_sz = fs::metadata(p_dir.join("drawn-pipelines.txt")).map_or(0, |m| m.len());
    let warm = cs_sz >= 10 * 1024 * 1024 && cp_sz >= 1024 * 1024 && dr_sz >= 1024;
    let desc = format!(
        "created-shaders={}MB, created-pipelines={}MB, drawn={}KB",
        cs_sz / (1024 * 1024),
        cp_sz / (1024 * 1024),
        dr_sz / 1024
    );
    (warm, desc)
}

fn prepare_run_data(
    root: &Path,
    runner_dir: &Path,
    golden: Option<&str>,
    settings_override: Option<&Path>,
    hw: &hw_detect::HardwareReport,
    series_s: bool,
    custom_settings: bool,
    strict_4k: bool,
) -> Result<PathBuf, String> {
    let bench_dir = runner_dir.join("bench");
    let active_data = bench_dir.join("active_data");
    if active_data.exists() {
        fs::remove_dir_all(&active_data)
            .map_err(|e| format!("Failed to clean {}: {e}", active_data.display()))?;
    }
    let active_title = active_data.join(TITLE_ID_DIR);
    fs::create_dir_all(&active_title)
        .map_err(|e| format!("Failed to create {}: {e}", active_title.display()))?;

    // Only copy `saves\` — intentionally omit `storage\settings\settings.xml` so native Series X XML defaults apply.
    if let Some(name) = golden {
        let g_title = bench_dir.join("golden").join(name).join(TITLE_ID_DIR);
        if !g_title.is_dir() {
            return Err(format!(
                "Golden snapshot `{name}` not found at {}.\nCreate it with: benchmark.exe --save-golden {name}",
                g_title.display()
            ));
        }
        let g_saves = g_title.join("saves");
        if g_saves.is_dir() {
            let _ = copy_dir_all(&g_saves, &active_title.join("saves"))?;
        }
    }

    let src_title = runner_dir.join("data").join(TITLE_ID_DIR);
    let dst_settings = active_title.join("settings.ini");
    if let Some(preset) = settings_override {
        if !preset.is_file() {
            return Err(format!("Settings preset not found: {}", preset.display()));
        }
        fs::copy(preset, &dst_settings)
            .map_err(|e| format!("Failed to copy {} -> {}: {e}", preset.display(), dst_settings.display()))?;
    } else {
        let src = src_title.join("settings.ini");
        if src.is_file() {
            fs::copy(&src, &dst_settings)
                .map_err(|e| format!("Failed to copy {} -> {}: {e}", src.display(), dst_settings.display()))?;
        } else {
            // Fresh portable ZIP before GameSetup.exe: seed from presets\ + vendor/CPU tuning.
            let presets_dir = root.join("presets");
            let cand = presets_dir.join(hw.tier.settings_filename());
            let fallback = presets_dir.join("settings-1440p-quality.ini");
            let seed = if cand.is_file() { cand } else { fallback };
            if seed.is_file() {
                fs::copy(&seed, &dst_settings)
                    .map_err(|e| format!("Failed to seed {} -> {}: {e}", seed.display(), dst_settings.display()))?;
                let (_, v_settings) = hw_detect::vendor_and_cpu_overrides(&hw.gpu, hw.cpu_tuning);
                if !v_settings.is_empty() {
                    upsert_ini_keys(&dst_settings, &v_settings)?;
                }
            }
        }
    }

    // Enforce lossless Series X defaults strictly on isolated active_data\settings.ini (never mutates runner\data\).
    if !custom_settings {
        let cur = parse_options(&dst_settings);
        let gi = if matches!(cur.get("global_illumination_quality").map(String::as_str), Some("high")) {
            "high"
        } else {
            "medium"
        };
        let upscaler = match cur.get("upscaler").map(String::as_str) {
            Some("dlss") if hw.gpu.vendor.is_nvidia() => "dlss",
            Some("fsr") => "fsr",
            Some("xess") => "xess",
            _ if hw.gpu.vendor.is_nvidia() => "dlss",
            _ if hw.gpu.vendor.is_intel() => "xess",
            _ => "fsr",
        };
        let tex_detail = if series_s { "1 level down" } else { "full" };
        let mut updates = vec![
            ("frame_generation", "off"),
            ("rt_dynamic_shadows", "on"),
            ("global_illumination_quality", gi),
            ("upscaler_sharpening", "off"),
            ("texture_detail", tex_detail),
            ("upscaler", upscaler),
            ("directional_shadow_quality", "default"),
            ("local_shadow_quality", "default"),
            ("mirror_quality", "default"),
            ("volumetrics_quality", "default"),
            ("bvh_quality", "default"),
            ("grass_lod", "default"),
            ("small_cull_threshold", "default"),
            ("rt_local_shadows", "default"),
            ("rt_lod_light_shadows", "default"),
            ("shadow_grass_shadows", "default"),
            ("shadow_long_shadows", "default"),
            ("shadow_particle_shadows", "default"),
            ("ssro_sample_count", "default"),
            ("volumetrics_lighting_quality", "default"),
            ("water_reflection_res_x", "default"),
            ("water_reflection_res_y", "default"),
            ("vrs_enabled", "default"),
            ("taa", "default"),
            ("gamma", "default"),
            ("motion_blur", "default"),
            ("motion_blur_limit", "default"),
            ("motion_blur_scale", "default"),
        ];
        if strict_4k {
            updates.push(("resolution", "3840x2160"));
            updates.push(("upscaler_mode", "quality"));
        } else if settings_override.is_none()
            && matches!(
                cur.get("upscaler_mode").map(String::as_str),
                None | Some("default") | Some("performance") | Some("ultra performance")
            )
        {
            updates.push(("upscaler_mode", "quality"));
        }
        upsert_ini_keys(&dst_settings, &updates)?;
    }

    let menu_src = src_title.join("menu_style.ini");
    if menu_src.is_file() {
        let dst = active_title.join("menu_style.ini");
        fs::copy(&menu_src, &dst)
            .map_err(|e| format!("Failed to copy {} -> {}: {e}", menu_src.display(), dst.display()))?;
    }
    Ok(active_data)
}

fn configure_command(
    cmd: &mut Command,
    runner_dir: &Path,
    active_data: &Path,
    script_path: &Path,
    pm_csv_path: Option<&Path>,
    frame_csv_path: &Path,
    opts: &HashMap<String, String>,
    hw: &hw_detect::HardwareReport,
    custom_settings: bool,
    series_s: bool,
    safeguards_on: bool,
    is_4k_output_test: bool,
    profile: bool,
    run_id: u32,
    run_tag: &str,
    log_name: &str,
    game_exe: &Path,
    intro: bool,
) {
    let bin_dir = runner_dir.join("bin");
    let cache_dir = runner_dir.join("cache");
    let options_path = runner_dir.join("options.ini");

    for (k, _) in env::vars() {
        if k.to_ascii_uppercase().starts_with("TEQUILA_") {
            cmd.env_remove(k);
        }
    }

    cmd.env("TEQUILA_RUN_ID", run_id.to_string());
    cmd.env("TEQUILA_RUN_TAG", run_tag);
    cmd.env("TEQUILA_RUN_LOG", log_name);
    cmd.env("TEQUILA_OPTIONS_INI", &options_path);
    cmd.env("TEQUILA_LAUNCHER_MANAGED", "0");
    cmd.env("TEQUILA_BENCH_MODE", "1");
    cmd.env("TEQUILA_PERF_OVERLAY", "1");
    cmd.env("TEQUILA_SAFEGUARDS", if safeguards_on { "1" } else { "0" });
    cmd.env("TEQUILA_4K_OUTPUT_TEST", if is_4k_output_test { "1" } else { "0" });
    cmd.env("TEQUILA_INPUT_SCRIPT", script_path);
    if let Some(pm) = pm_csv_path {
        cmd.env("TEQUILA_PM_CSV", pm);
    }
    cmd.env("TEQUILA_FRAME_CSV", frame_csv_path);

    cmd.env("TEQUILA_CACHE_DIR", &cache_dir);
    cmd.env("TEQUILA_DATA_DIR", active_data);
    cmd.env("TEQUILA_CONTROLS_INI", runner_dir.join("controls.ini"));
    cmd.env("TEQUILA_FSR_PATH", bin_dir.join("fsr"));
    let xess_dir = bin_dir.join("xess");
    if xess_dir.is_dir() {
        cmd.env("TEQUILA_XESS_PATH", xess_dir);
    }
    cmd.env("TEQUILA_DISPLAY_MODE", "borderless");
    cmd.env("TEQUILA_BORDERLESS_EXACT", "1");
    cmd.env("TEQUILA_PACK_COPIES", "1");
    cmd.env("TEQUILA_DESCRIPTOR_STRIPES", "1");
    cmd.env("TEQUILA_COPY_MEMO", "1");
    cmd.env("TEQUILA_TEXTURE_AT_CACHE", "1");

    match opt(opts, "alias_share", "default") {
        "on" | "1" | "true" => { cmd.env("TEQUILA_ALIAS_SHARE", "1"); }
        "off" | "0" | "false" => { cmd.env("TEQUILA_ALIAS_SHARE", "0"); }
        _ => {}
    }
    match opt(opts, "uma_mode", "default") {
        "on" | "1" | "true" | "auto" => { cmd.env("TEQUILA_UMA_MODE", "1"); }
        "off" | "0" | "false" => { cmd.env("TEQUILA_UMA_MODE", "0"); }
        _ => {}
    }
    match opt(opts, "purge_dxil", "default") {
        "on" | "1" | "true" => { cmd.env("TEQUILA_PURGE_DXIL", "1"); }
        "off" | "0" | "false" => { cmd.env("TEQUILA_PURGE_DXIL", "0"); }
        _ => {}
    }

    cmd.env("TEQUILA_MOUSE_CAMERA", "direct");
    cmd.env("TEQUILA_KEYBOARD_DRIVING", "1");
    cmd.env("TEQUILA_VEHICLE_AUTO_CENTER", "0");

    if opt(opts, "shader_replace", "on") == "off" {
        let none_dir = bin_dir.join("shader-replace-none");
        let _ = fs::create_dir_all(&none_dir);
        cmd.env("TEQUILA_SHADER_REPLACE", none_dir);
    } else {
        let sr_dir = bin_dir.join("shader-replace");
        if sr_dir.is_dir() {
            cmd.env("TEQUILA_SHADER_REPLACE", sr_dir);
        }
    }

    if profile {
        cmd.env("TEQUILA_CARD_TIMES", "1");
    }

    let set_if_not_default = |cmd: &mut Command, key: &str, env_name: &str, default: &str| {
        let v = opt(opts, key, default);
        if v != "default" {
            cmd.env(env_name, v);
        }
    };
    set_if_not_default(cmd, "frame_rate", "TEQUILA_FRAME_RATE", "default");
    set_if_not_default(cmd, "wave_lanes", "TEQUILA_HOST_MAX_WAVE", "default");
    set_if_not_default(cmd, "fsr_version", "TEQUILA_FSR_VERSION", hw.default_fsr_version());
    set_if_not_default(cmd, "fsr_fg_version", "TEQUILA_FSR_FG_VERSION", hw.default_fsr_fg_version());
    if custom_settings {
        set_if_not_default(cmd, "xess_fg", "TEQUILA_XESS_FG", "off");
    }
    let caps = caps_from_hw(hw);
    let ram = safeguards::RamTier::detect(caps.os_ram_mb);
    let vram = safeguards::VramTier::detect(caps.is_uma, caps.dedicated_mb, caps.total_uma_mb);
    let total_uma = if caps.total_uma_mb > 0 { caps.total_uma_mb } else { caps.os_ram_mb };
    let target_res = if is_4k_output_test {
        safeguards::ResolutionTier::P2160
    } else {
        safeguards::max_resolution_for(vram, total_uma)
    };
    let safe_plan = safeguards_on.then(|| safeguards::derive_plan(&caps, ram, vram, target_res, is_4k_output_test));

    let clamp_opt_mb = |key: &str, cap: u64| -> Option<String> {
        let cur = opt(opts, key, "default");
        if cap == 0 {
            return (cur != "default").then(|| cur.to_owned());
        }
        if cur == "default" {
            return Some(cap.to_string());
        }
        match cur.parse::<u64>() {
            Ok(n) if n > cap => Some(cap.to_string()),
            _ => Some(cur.to_owned()),
        }
    };

    let kept_mips_eff = if let Some(ref p) = safe_plan {
        clamp_opt_mb("kept_mips_mb", p.kept_mips_mb)
    } else {
        let v = opt(opts, "kept_mips_mb", "default");
        (v != "default").then(|| v.to_owned())
    };
    if let Some(ref v) = kept_mips_eff {
        cmd.env("TEQUILA_KEPT_MIPS_MB", v);
    }
    let ram_budget_eff = if let Some(ref p) = safe_plan {
        clamp_opt_mb("ram_budget", p.ram_budget_mb)
    } else {
        let v = opt(opts, "ram_budget", "default");
        (v != "default").then(|| v.to_owned())
    };
    if let Some(ref v) = ram_budget_eff {
        cmd.env("TEQUILA_RAM_BUDGET_MB", v);
    }
    if let Some(ref p) = safe_plan
        && opt(opts, "purge_dxil", "default") == "default"
        && p.purge_dxil == "on"
    {
        cmd.env("TEQUILA_PURGE_DXIL", "1");
    }
    set_if_not_default(cmd, "drawn_cap", "TEQUILA_DRAWN_CAP", "default");
    set_if_not_default(cmd, "compile_threads", "TEQUILA_PRELOAD_THREADS", "default");
    set_if_not_default(cmd, "heap_nonuniform", "TEQUILA_HEAP_NONUNIFORM", "default");
    set_if_not_default(cmd, "amd_leave_out", "TEQUILA_AMD_LEAVE_OUT", "default");
    set_if_not_default(cmd, "amd_fast_lower", "TEQUILA_AMD_FAST_LOWER", "default");
    set_if_not_default(cmd, "amd_fast_fp", "TEQUILA_AMD_FAST_FP", "default");
    set_if_not_default(cmd, "panel_corner", "TEQUILA_PANEL_CORNER", "default");
    set_if_not_default(cmd, "panel_opacity", "TEQUILA_PANEL_OPACITY", "default");
    set_if_not_default(cmd, "audio_gain", "TEQUILA_DSP_GAIN", "default");
    set_if_not_default(cmd, "recording_threads", "TEQUILA_SUBRENDER_WORKERS", "default");

    match opt(opts, "ace_compute", "default") {
        "off" | "0" => { cmd.env("TEQUILA_OPT_ACE_COMPUTE", "0"); }
        "on" | "1" => { cmd.env("TEQUILA_OPT_ACE_COMPUTE", "1"); }
        _ => {}
    }
    match opt(opts, "fence_wait", "default") {
        "off" | "0" => { cmd.env("TEQUILA_OPT_FENCE_WAIT", "0"); }
        "on" | "1" => { cmd.env("TEQUILA_OPT_FENCE_WAIT", "1"); }
        _ => {}
    }
    match opt(opts, "gpu_pacer", "default") {
        "off" | "0" => { cmd.env("TEQUILA_OPT_GPU_PACER", "0"); }
        "on" | "1" => { cmd.env("TEQUILA_OPT_GPU_PACER", "1"); }
        _ => {}
    }
    let late_most = opt(opts, "late_most", "default");
    if late_most != "default" && late_most.parse::<usize>().is_ok_and(|n| n >= 64) {
        cmd.env("TEQUILA_LATE_MOST", late_most);
    }
    match opt(opts, "pace_present", "default") {
        "off" | "0" => { cmd.env("TEQUILA_OPT_PACE_PRESENT", "0"); }
        "on" | "1" => { cmd.env("TEQUILA_OPT_PACE_PRESENT", "1"); }
        _ => {}
    }
    match opt(opts, "tlas_fast_build", "off") {
        "off" | "0" => { cmd.env("TEQUILA_OPT_TLAS_FAST_BUILD", "0"); }
        "on" | "1" => { cmd.env("TEQUILA_OPT_TLAS_FAST_BUILD", "1"); }
        _ => {}
    }
    match opt(opts, "controls", "default") {
        "mnk" => { cmd.env("TEQUILA_CONTROLS", "mnk"); }
        "pad" => { cmd.env("TEQUILA_CONTROLS", "pad"); }
        "auto" => { cmd.env("TEQUILA_CONTROLS", "auto"); }
        _ => {}
    }
    match opt(opts, "mouse_camera", "default") {
        "stick" => { cmd.env("TEQUILA_MOUSE_CAMERA", "stick"); }
        "direct" => { cmd.env("TEQUILA_MOUSE_CAMERA", "direct"); }
        _ => {}
    }
    match opt(opts, "keyboard_driving", "default") {
        "off" | "0" => { cmd.env("TEQUILA_KEYBOARD_DRIVING", "0"); }
        "on" | "1" => { cmd.env("TEQUILA_KEYBOARD_DRIVING", "1"); }
        _ => {}
    }
    match opt(opts, "vehicle_auto_center", "default") {
        "on" | "1" => { cmd.env("TEQUILA_VEHICLE_AUTO_CENTER", "1"); }
        "off" | "0" => { cmd.env("TEQUILA_VEHICLE_AUTO_CENTER", "0"); }
        _ => {}
    }
    if opt(opts, "uma_zerocopy", "off") == "on" {
        cmd.env("TEQUILA_UMA_ZEROCOPY", "1");
    }
    if opt(opts, "gpu_debug", "off") == "on" {
        cmd.env("TEQUILA_D3D12_DRED", "1");
    }
    let pipeline_wait = opt(opts, "pipeline_wait", "4");
    if pipeline_wait != "full" {
        cmd.env("TEQUILA_PIPELINE_WAIT_MS", pipeline_wait);
    }
    let cpu_cores = opt(opts, "cpu_cores", "fast");
    if cpu_cores != "fast" {
        cmd.env("TEQUILA_CORES", cpu_cores);
    }
    let leave_out = opt(opts, "leave_out", "none");
    if leave_out != "none" {
        cmd.env("TEQUILA_LEAVE_OUT", leave_out);
    }
    if opt(opts, "fg_hudless", "on") == "off" {
        cmd.env("TEQUILA_FG_HUDLESS", "0");
    }
    if opt(opts, "mesh_counts", "default") == "exact" {
        cmd.env("TEQUILA_MESH_COUNTS", "exact");
    }
    match opt(opts, "no_live_quads", "default") {
        "off" => { cmd.env("TEQUILA_NO_LIVE_QUADS", "0"); }
        "default" => {}
        other => { cmd.env("TEQUILA_NO_LIVE_QUADS", other); }
    }
    if opt(opts, "defer_discards", "off") == "on" {
        cmd.env("TEQUILA_DEFER_DISCARDS", "1");
    }
    if opt(opts, "pipeline_hold", "all") == "drawn" {
        cmd.env("TEQUILA_PIPELINE_HOLD", "drawn");
    }
    if custom_settings && opt(opts, "fg_proxy", "off") == "on" {
        cmd.env("TEQUILA_FSR_FG_PROXY", "1");
    }
    if opt(opts, "game_taa", "auto") == "keep" {
        cmd.env("TEQUILA_KEEP_GAME_TAA", "1");
    }
    if opt(opts, "bindings_only", "off") == "on" {
        cmd.env("TEQUILA_BINDINGS_ONLY", "1");
    }
    let prompts = opt(opts, "prompts", "auto");
    if prompts != "auto" {
        cmd.env("TEQUILA_PROMPTS", prompts);
    }
    if custom_settings {
        match opt(opts, "antilag2", "off") {
            "on" => { cmd.env("TEQUILA_ANTILAG2", "1"); }
            "off" => { cmd.env("TEQUILA_ANTILAG2", "0"); }
            _ => {}
        }
    } else {
        cmd.env("TEQUILA_ANTILAG2", "0");
    }
    match opt(opts, "heap_first_lane", "default") {
        "on" => { cmd.env("TEQUILA_HEAP_FIRST_LANE", "1"); }
        "off" => { cmd.env("TEQUILA_HEAP_FIRST_LANE", "0"); }
        _ => {}
    }
    if opt(opts, "audio_reverb", "on") == "off" {
        cmd.env("TEQUILA_DSP_CONVOLVE", "0");
    }
    if opt(opts, "byte_views", "default") == "off" {
        cmd.env("TEQUILA_BYTE_VIEWS", "0");
    }

    cmd.arg("run").arg(game_exe).arg("--execute");
    if series_s {
        cmd.arg("--console").arg("series-s");
    }
    let stream_budget_eff = if let Some(ref p) = safe_plan {
        clamp_opt_mb("stream_budget", p.stream_budget_mb)
    } else {
        let v = opt(opts, "stream_budget", "default");
        (v != "default").then(|| v.to_owned())
    };
    if let Some(ref sb) = stream_budget_eff {
        cmd.arg("--stream-budget").arg(sb);
    }
    let card_budget_eff = if let Some(ref p) = safe_plan {
        clamp_opt_mb("card_budget", p.card_budget_mb)
    } else {
        let v = opt(opts, "card_budget", "default");
        (v != "default").then(|| v.to_owned())
    };
    if let Some(ref cb) = card_budget_eff {
        cmd.arg("--card-budget").arg(cb);
    }
    cmd.arg("--");
    if !intro {
        cmd.arg("-skipToIIS");
    }
}

fn spawn_presentmon_cli(exe: &Path, pid: u32, out_csv: &Path) -> Option<Child> {
    Command::new(exe)
        .creation_flags(CREATE_NO_WINDOW)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .arg("--process_id")
        .arg(pid.to_string())
        .arg("--v2_metrics")
        .arg("--output_file")
        .arg(out_csv)
        .arg("--no_console_stats")
        .arg("--terminate_on_proc_exit")
        .arg("--stop_existing_session")
        .arg("--session_name")
        .arg("TEQUILA_BENCH")
        .spawn()
        .ok()
}

#[link(name = "user32")]
unsafe extern "system" {
    fn EnumWindows(cb: unsafe extern "system" fn(isize, isize) -> i32, lparam: isize) -> i32;
    fn GetWindowThreadProcessId(hwnd: isize, pid: *mut u32) -> u32;
    fn IsWindowVisible(hwnd: isize) -> i32;
    fn GetWindow(hwnd: isize, cmd: u32) -> isize;
    fn ShowWindow(hwnd: isize, cmd: i32) -> i32;
    fn BringWindowToTop(hwnd: isize) -> i32;
    fn SetForegroundWindow(hwnd: isize) -> i32;
    fn SwitchToThisWindow(hwnd: isize, alt_tab: i32);
    fn AllowSetForegroundWindow(pid: u32) -> i32;
    fn GetForegroundWindow() -> isize;
    fn AttachThreadInput(id_attach: u32, id_attach_to: u32, attach: i32) -> i32;
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetCurrentThreadId() -> u32;
}

struct EnumCtx {
    target_pid: u32,
    found: isize,
}

unsafe extern "system" fn enum_find_window(hwnd: isize, lparam: isize) -> i32 {
    // SAFETY: `lparam` points to stack-allocated `EnumCtx` for the duration of `EnumWindows`.
    let ctx = unsafe { &mut *(lparam as *mut EnumCtx) };
    let mut win_pid = 0u32;
    // SAFETY: plain Win32 window queries.
    unsafe {
        if IsWindowVisible(hwnd) == 0 || GetWindow(hwnd, 4 /* GW_OWNER */) != 0 {
            return 1;
        }
        GetWindowThreadProcessId(hwnd, &mut win_pid);
    }
    if win_pid == ctx.target_pid {
        ctx.found = hwnd;
        return 0;
    }
    1
}

fn find_top_window(pid: u32) -> isize {
    let mut ctx = EnumCtx {
        target_pid: pid,
        found: 0,
    };
    // SAFETY: `ctx` outlives the synchronous `EnumWindows` callback.
    unsafe {
        EnumWindows(enum_find_window, (&raw mut ctx) as isize);
    }
    ctx.found
}

fn focus_game_window(pid: u32) -> bool {
    // SAFETY: standard Win32 foreground-activation sequence.
    unsafe {
        let _ = AllowSetForegroundWindow(pid);
        let hwnd = find_top_window(pid);
        if hwnd == 0 {
            return false;
        }
        let fg = GetForegroundWindow();
        let cur_tid = GetCurrentThreadId();
        let fg_tid = if fg != 0 {
            GetWindowThreadProcessId(fg, std::ptr::null_mut())
        } else {
            0
        };
        let attached = fg_tid != 0 && fg_tid != cur_tid && AttachThreadInput(cur_tid, fg_tid, 1) != 0;
        let _ = ShowWindow(hwnd, 5 /* SW_SHOW */);
        SwitchToThisWindow(hwnd, 1);
        let _ = BringWindowToTop(hwnd);
        let _ = SetForegroundWindow(hwnd);
        if attached {
            let _ = AttachThreadInput(cur_tid, fg_tid, 0);
        }
    }
    true
}

fn file_contains_marker(path: &Path, marker: &str) -> bool {
    fs::read_to_string(path).is_ok_and(|s| s.contains(marker))
}

fn capture_proof_screenshot(pid: u32, out_png: &Path) -> bool {
    if let Some(parent) = out_png.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let out_escaped = out_png.display().to_string().replace('\'', "''");
    let script = format!(
        "Add-Type -AssemblyName System.Drawing; \
         Add-Type -TypeDefinition 'using System; using System.Runtime.InteropServices; \
         public static class WinSnap {{ \
           [StructLayout(LayoutKind.Sequential)] public struct RECT {{ public int Left, Top, Right, Bottom; }} \
           [DllImport(\"user32.dll\")] public static extern bool SetProcessDpiAwarenessContext(IntPtr v); \
           [DllImport(\"user32.dll\")] public static extern bool GetWindowRect(IntPtr h, out RECT r); \
           [DllImport(\"user32.dll\")] public static extern int GetSystemMetrics(int n); \
         }}'; \
         [void][WinSnap]::SetProcessDpiAwarenessContext([IntPtr](-4)); \
         $p = Get-Process -Id {pid} -ErrorAction SilentlyContinue; \
         $x = 0; $y = 0; $w = [WinSnap]::GetSystemMetrics(0); $h = [WinSnap]::GetSystemMetrics(1); \
         if ($p -and $p.MainWindowHandle -ne [IntPtr]::Zero) {{ \
           $r = New-Object WinSnap+RECT; \
           if ([WinSnap]::GetWindowRect($p.MainWindowHandle, [ref]$r)) {{ \
             $rw = $r.Right - $r.Left; $rh = $r.Bottom - $r.Top; \
             if ($rw -ge 640 -and $rh -ge 360) {{ $x = $r.Left; $y = $r.Top; $w = $rw; $h = $rh }} \
           }} \
         }}; \
         $bmp = New-Object System.Drawing.Bitmap($w, $h); \
         $g = [System.Drawing.Graphics]::FromImage($bmp); \
         $g.CopyFromScreen($x, $y, 0, 0, $bmp.Size); \
         $bmp.Save('{out_escaped}', [System.Drawing.Imaging.ImageFormat]::Png); \
         $g.Dispose(); $bmp.Dispose()"
    );
    let _ = Command::new("powershell.exe")
        .creation_flags(CREATE_NO_WINDOW)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .arg("-NoProfile")
        .arg("-NonInteractive")
        .arg("-WindowStyle")
        .arg("Hidden")
        .arg("-Command")
        .arg(script)
        .status();
    fs::metadata(out_png).is_ok_and(|m| m.len() > 10 * 1024)
}

fn finish_presentmon_child(mut pm_child: Option<Child>) {
    let Some(child) = pm_child.as_mut() else {
        return;
    };
    let deadline = Instant::now() + Duration::from_secs(2);
    loop {
        match child.try_wait() {
            Ok(Some(_)) => return,
            Ok(None) if Instant::now() < deadline => thread::sleep(Duration::from_millis(100)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return;
            }
        }
    }
}

fn strip_ansi(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if c == '\x1b' && chars.next() == Some('[') {
            for esc in chars.by_ref() {
                if esc == 'm' {
                    break;
                }
            }
        } else {
            out.push(c);
        }
    }
    out
}

fn parse_first_f64_after(line: &str, needle: &str) -> Option<f64> {
    let pos = line.find(needle)?;
    let rest = line[pos + needle.len()..].trim_start();
    let tok: String = rest
        .chars()
        .take_while(|c| c.is_ascii_digit() || *c == '.')
        .collect();
    tok.parse::<f64>().ok()
}

fn parse_first_f64_before(line: &str, needle: &str) -> Option<f64> {
    let pos = line.find(needle)?;
    let before = line[..pos].trim_end();
    let rev: String = before
        .chars()
        .rev()
        .take_while(|c| c.is_ascii_digit() || *c == '.')
        .collect();
    let tok: String = rev.chars().rev().collect();
    tok.parse::<f64>().ok()
}

fn parse_kind_item(item: &str) -> Option<(String, f64)> {
    let item = item.trim();
    let open = item.rfind(" (")?;
    if !item.ends_with(')') {
        return None;
    }
    let left = item[..open].trim();
    let sp = left.rfind(' ')?;
    let name = left[..sp].trim();
    if name.starts_with("between lists") {
        return None;
    }
    let ms = left[sp + 1..].parse::<f64>().ok()?;
    Some((name.to_owned(), ms))
}

fn median(sorted: &[f64]) -> f64 {
    if sorted.is_empty() {
        return 0.0;
    }
    let n = sorted.len();
    if n % 2 == 1 {
        sorted[n / 2]
    } else {
        (sorted[n / 2 - 1] + sorted[n / 2]) / 2.0
    }
}

fn pct(sorted: &[f64], p: f64) -> f64 {
    if sorted.is_empty() {
        return 0.0;
    }
    let idx = ((p / 100.0 * sorted.len() as f64).ceil() as isize - 1)
        .clamp(0, (sorted.len() - 1) as isize) as usize;
    sorted[idx]
}

fn parse_presentmon_csv(
    path: &Path,
    source: &str,
    window_rel_end_ms: Option<(f64, f64)>,
    trimmed_out: Option<&Path>,
) -> Option<(PmStats, bool)> {
    let text = fs::read_to_string(path).ok()?;
    let mut lines = text.lines();
    let header = lines.next()?;
    let cols: Vec<&str> = header.split(',').map(str::trim).collect();
    let col_idx = |cands: &[&str]| -> Option<usize> {
        cands.iter().find_map(|c| cols.iter().position(|h| h.eq_ignore_ascii_case(c)))
    };
    let i_ft = col_idx(&["MsBetweenPresents", "FrameTime", "MsBetweenAppStart"])?;
    let i_gb = col_idx(&["MsGPUBusy", "GPUBusy", "MsGPUActive"]);
    let i_cb = col_idx(&["MsCPUBusy", "CPUBusy"]);
    let i_drop = col_idx(&["Dropped"]);
    let i_marker = col_idx(&["Marker"]);
    let i_time = col_idx(&["TimeInMs"]);

    let raw_lines: Vec<&str> = lines.filter(|l| !l.trim().is_empty()).collect();

    // Optionally scope PresentMon 28-column CSV rows to BENCH_START..BENCH_END.
    let mut wrote_trimmed = false;
    let active_lines: Vec<&str> = if source == "PresentMon"
        && let Some(it) = i_time
        && let Some((start_back_ms, stop_back_ms)) = window_rel_end_ms
    {
        let t_end = raw_lines
            .iter()
            .filter_map(|l| {
                l.split(',')
                    .nth(it)
                    .and_then(|s| s.trim().parse::<f64>().ok())
                    .filter(|v| v.is_finite())
            })
            .fold(f64::NEG_INFINITY, f64::max);
        if t_end.is_finite() {
            let t_lo = t_end - start_back_ms.max(stop_back_ms);
            let t_hi = t_end - stop_back_ms.min(start_back_ms);
            let filtered: Vec<&str> = raw_lines
                .iter()
                .copied()
                .filter(|l| {
                    l.split(',')
                        .nth(it)
                        .and_then(|s| s.trim().parse::<f64>().ok())
                        .is_some_and(|t| t >= t_lo && t <= t_hi)
                })
                .collect();
            if filtered.len() >= 10 {
                if let Some(out_path) = trimmed_out {
                    if let Some(parent) = out_path.parent() {
                        let _ = fs::create_dir_all(parent);
                    }
                    if let Ok(mut f) = File::create(out_path) {
                        let _ = writeln!(f, "{header}");
                        for row in &filtered {
                            let _ = writeln!(f, "{row}");
                        }
                        let _ = f.flush();
                        wrote_trimmed = true;
                    }
                }
                filtered
            } else {
                raw_lines
            }
        } else {
            raw_lines
        }
    } else {
        raw_lines
    };

    let mut ft_all = Vec::new();
    let mut ft_bench = Vec::new();
    let mut gb = Vec::new();
    let mut cb = Vec::new();
    let mut bound = 0usize;
    let mut pairs = 0usize;
    let mut dropped = 0u64;

    for line in active_lines {
        let fields: Vec<&str> = line.split(',').collect();
        let Some(f_str) = fields.get(i_ft) else { continue };
        let Ok(f_val) = f_str.trim().parse::<f64>() else { continue };
        if !f_val.is_finite() || f_val <= 0.0 {
            continue;
        }
        ft_all.push(f_val);
        if let Some(im) = i_marker
            && fields.get(im).is_some_and(|s| s.trim() == "BENCH_START")
        {
            ft_bench.push(f_val);
        }
        if let Some(ig) = i_gb
            && let Some(g_val) = fields.get(ig).and_then(|s| s.trim().parse::<f64>().ok())
            && g_val.is_finite()
        {
            gb.push(g_val);
            pairs += 1;
            if g_val >= 0.9 * f_val {
                bound += 1;
            }
        }
        if let Some(ic) = i_cb
            && let Some(c_val) = fields.get(ic).and_then(|s| s.trim().parse::<f64>().ok())
            && c_val.is_finite()
        {
            cb.push(c_val);
        }
        if let Some(id) = i_drop
            && fields.get(id).is_some_and(|s| s.trim() == "1")
        {
            dropped += 1;
        }
    }

    let ft = if i_marker.is_some() && ft_bench.len() >= 10 {
        ft_bench
    } else {
        ft_all
    };
    if ft.len() < 10 {
        return None;
    }
    let total_ms: f64 = ft.iter().sum();
    let mut jit: Vec<f64> = ft.windows(2).map(|w| (w[1] - w[0]).abs()).collect();
    let mut ft_sorted = ft.clone();
    ft_sorted.sort_by(|a, b| a.total_cmp(b));
    jit.sort_by(|a, b| a.total_cmp(b));
    let mut desc = ft.clone();
    desc.sort_by(|a, b| b.total_cmp(a));
    let n1 = (desc.len().div_ceil(100)).max(1);
    let n01 = (desc.len().div_ceil(1000)).max(1);
    let avg_low1 = desc[..n1].iter().sum::<f64>() / n1 as f64;
    let avg_low01 = desc[..n01].iter().sum::<f64>() / n01 as f64;

    Some((
        PmStats {
            source: source.to_owned(),
            frames: ft.len(),
            duration_s: total_ms / 1000.0,
            fps_avg: 1000.0 * ft.len() as f64 / total_ms.max(0.001),
            med_ms: median(&ft_sorted),
            p95_ms: pct(&ft_sorted, 95.0),
            p99_ms: pct(&ft_sorted, 99.0),
            low1_fps: 1000.0 / avg_low1.max(0.001),
            low01_fps: 1000.0 / avg_low01.max(0.001),
            jmed_ms: median(&jit),
            jp95_ms: pct(&jit, 95.0),
            gpu_busy_ms: if gb.is_empty() { 0.0 } else { gb.iter().sum::<f64>() / gb.len() as f64 },
            gpu_bound_pct: if pairs == 0 { 0.0 } else { bound as f64 * 100.0 / pairs as f64 },
            cpu_busy_ms: if cb.is_empty() { 0.0 } else { cb.iter().sum::<f64>() / cb.len() as f64 },
            dropped,
        },
        wrote_trimmed,
    ))
}

fn parse_run_log(
    log_path: &Path,
    pm_csv_path: Option<&Path>,
    frame_csv_path: Option<&Path>,
    report_pm_csv_out: Option<&Path>,
    run_id: u32,
    label: String,
    tag: String,
    version: String,
    log_name: String,
    pm_csv_name: String,
    frame_csv_name: String,
    screenshot_name: String,
    status: String,
    elapsed_secs: f64,
    compliance: String,
    is_4k_output_test: bool,
) -> RunSummary {
    let raw = fs::read_to_string(log_path).unwrap_or_default();
    let mut res = String::new();
    let mut upscaler_name = String::new();
    let mut upscaler_mode = "unknown".to_owned();
    let mut fsr_int8 = false;
    let mut fg_mode = "off".to_owned();
    let mut rt_parts = Vec::new();
    let mut gpu_name = String::new();
    let mut driver_version = String::new();
    let mut peak_vram_l1_gb = 0.0f64;
    let mut peak_ram_gb = 0.0f64;
    let mut error_count = 0u32;
    let mut markers = Vec::new();
    let mut bench_start_s: Option<f64> = None;
    let mut bench_end_s: Option<f64> = None;
    let mut quit_s: Option<f64> = None;
    let mut in_bench = false;
    let mut pending_times: Option<(f64, f64, f64, f64)> = None;
    let mut samples: Vec<WindowSample> = Vec::new();

    for raw_line in raw.lines() {
        let line = strip_ansi(raw_line);
        if line.contains(" ERROR ") || line.contains("device removed") || line.contains("0x887A0006") {
            error_count += 1;
        }
        if gpu_name.is_empty()
            && let Some(pos) = line.find("adapter=")
        {
            gpu_name = line[pos + 8..].trim().trim_matches('"').to_owned();
        }
        if driver_version.is_empty()
            && let Some(pos) = line.find("driver=")
        {
            driver_version = line[pos + 7..].split_whitespace().next().unwrap_or("").to_owned();
        }
        if let Some(mb) = parse_first_f64_after(&line, "dxgi L1 ") {
            peak_vram_l1_gb = peak_vram_l1_gb.max(mb / 1024.0);
        }
        if let Some(mb) = parse_first_f64_after(&line, "memory: process ")
            .or_else(|| parse_first_f64_after(&line, "private resident "))
        {
            peak_ram_gb = peak_ram_gb.max(mb / 1024.0);
        }
        if line.contains("input script: frame ") {
            if let Some(t) = parse_first_f64_before(&line, " s: mark BENCH_START") {
                bench_start_s = Some(t);
            } else if let Some(t) = parse_first_f64_before(&line, " s: mark BENCH_END") {
                bench_end_s = Some(t);
            } else if let Some(t) = parse_first_f64_before(&line, " s: quit") {
                quit_s = Some(t);
            }
        }
        if !line.starts_with("benchmark ")
            && line.contains("=== BENCHMARK MARKER #")
            && let Some(p) = line.find('(')
            && let Some(q) = line[p + 1..].find(')')
        {
            let m = line[p + 1..p + 1 + q].trim().to_owned();
            if m == "BENCH_START" {
                in_bench = true;
            } else if m == "BENCH_END" || m == "BENCH_TIMEOUT_END" {
                in_bench = false;
            }
            markers.push(m);
            continue;
        }
        if line.contains("[FSR 4 INT8]") {
            fsr_int8 = true;
        }
        if line.contains("XeSS: upscaler context initialized")
            && let Some(pos) = line.find("version=")
        {
            let v = line[pos + 8..].split_whitespace().next().unwrap_or("").trim_matches('"');
            upscaler_name = if v.is_empty() { "XeSS".to_owned() } else { format!("XeSS {v}") };
        }
        if line.contains("FSR: the title's upscaler context made")
            && let Some(pos) = line.find("runs=")
        {
            let v = line[pos + 5..].split_whitespace().next().unwrap_or("").trim_matches('"');
            upscaler_name = match (v, fsr_int8) {
                ("", true) => "FSR 4 INT8".to_owned(),
                ("", false) => "FSR".to_owned(),
                (ver, true) if ver.starts_with('4') => format!("FSR {ver} [INT8]"),
                (ver, _) => format!("FSR {ver}"),
            };
        }
        if line.contains("DLSS: feature made") && upscaler_name.is_empty() {
            upscaler_name = "DLSS".to_owned();
        }
        if line.starts_with("settings")
            && let Some(pos) = line.find("options set: ")
        {
            let opts_str = &line[pos + 13..];
            if let Some(rp) = opts_str.find("resolution=") {
                res = opts_str[rp + 11..].split([',', ' ']).next().unwrap_or("").to_owned();
            }
            if let Some(up) = opts_str.find("upscaler=")
                && upscaler_name.is_empty()
            {
                let u = opts_str[up + 9..].split(',').next().unwrap_or("").trim();
                if !u.is_empty() {
                    upscaler_name = u.to_owned();
                }
            }
            if let Some(up) = opts_str.find("upscaler_mode=") {
                upscaler_mode = opts_str[up + 14..].split(',').next().unwrap_or("default").trim().to_owned();
            }
            if let Some(fp) = opts_str.find("frame_generation=") {
                fg_mode = opts_str[fp + 17..].split(',').next().unwrap_or("off").trim().to_owned();
            }
            for key in ["rt_dynamic_shadows=", "bvh_quality=", "global_illumination_quality="] {
                if let Some(kp) = opts_str.find(key) {
                    let val = opts_str[kp + key.len()..].split(',').next().unwrap_or("").trim();
                    rt_parts.push(format!("{key}{val}"));
                }
            }
            continue;
        }
        if line.contains("times between presents over ") {
            let med = parse_first_f64_after(&line, "median ").unwrap_or(0.0);
            let p99 = parse_first_f64_after(&line, "99th ").unwrap_or(0.0);
            let (jmed, jp95) = if let Some(cp) = line.find("change from one to the next: ") {
                let tail = &line[cp + 29..];
                (
                    parse_first_f64_after(tail, "median ").unwrap_or(0.0),
                    parse_first_f64_after(tail, "95th percentile ").unwrap_or(0.0),
                )
            } else {
                (0.0, 0.0)
            };
            pending_times = Some((med, p99, jmed, jp95));
            continue;
        }
        if line.contains(" draws/frame;") && line.contains(" fps, ") && line.contains(" ms preparing") {
            let fps = parse_first_f64_before(&line, " fps, ").unwrap_or(0.0);
            let prep = parse_first_f64_before(&line, " ms preparing").unwrap_or(0.0);
            let draws = parse_first_f64_before(&line, " draws/frame;").unwrap_or(0.0) as u32;
            let (med_ms, p99_ms, jmed_ms, jp95_ms) = pending_times.take().unwrap_or((0.0, 0.0, 0.0, 0.0));
            samples.push(WindowSample {
                draws,
                fps,
                prep_ms: prep,
                med_ms,
                p99_ms,
                jmed_ms,
                jp95_ms,
                gfx_ms: None,
                cmp_ms: None,
                kinds: Vec::new(),
                in_bench,
            });
            continue;
        }
        if line.contains("the card's time by what ran (TEQUILA_CARD_TIMES)")
            && let Some(last) = samples.last_mut()
        {
            last.gfx_ms = parse_first_f64_after(&line, "graphics queue ");
            last.cmp_ms = parse_first_f64_after(&line, "compute queue ");
            if let Some(hi) = line.find("the longest stretch in ms): ") {
                let after = &line[hi + 28..];
                let heavy = after
                    .split("; the draws of all pipelines by their last stage")
                    .next()
                    .unwrap_or(after);
                for it in heavy.split("; ") {
                    if let Some(pair) = parse_kind_item(it) {
                        last.kinds.push(pair);
                    }
                }
            }
        }
    }

    let bench_world: Vec<&WindowSample> = samples.iter().filter(|w| w.in_bench && w.draws >= 500).collect();
    let world: Vec<&WindowSample> = samples.iter().filter(|w| w.draws >= 500).collect();
    let (scope, chosen): (&str, Vec<&WindowSample>) = if !bench_world.is_empty() {
        ("BENCH_START..END", bench_world)
    } else if !world.is_empty() {
        ("draws>=500", world)
    } else {
        ("all", samples.iter().collect())
    };

    let n = chosen.len();
    let avg = |f: fn(&WindowSample) -> f64| -> f64 {
        if n == 0 { 0.0 } else { chosen.iter().map(|w| f(w)).sum::<f64>() / n as f64 }
    };
    let fps_peak = chosen.iter().map(|w| w.fps).fold(0.0f64, f64::max);
    let avg_draws = avg(|w| w.draws as f64);
    let prep_ms = avg(|w| w.prep_ms);
    let prep_per_1k = if avg_draws > 0.0 { prep_ms / (avg_draws / 1000.0) } else { 0.0 };

    let mut draws_sorted: Vec<f64> = chosen.iter().map(|w| w.draws as f64).collect();
    draws_sorted.sort_by(|a, b| a.total_cmp(b));
    let draws_med = median(&draws_sorted).round() as u32;
    let draws_min = draws_sorted.first().copied().unwrap_or(0.0).round() as u32;
    let mut low_draw_windows = 0usize;
    let mut low_draw_stretches = 0usize;
    let mut cur_stretch = 0usize;
    let mut longest_stretch = 0usize;
    if chosen.len() >= 3 {
        for w in &chosen {
            let is_low = w.draws < 2000 || (draws_med >= 3000 && w.draws < draws_med / 2);
            if is_low {
                low_draw_windows += 1;
                cur_stretch += 1;
                longest_stretch = longest_stretch.max(cur_stretch);
                if cur_stretch == 1 {
                    low_draw_stretches += 1;
                }
            } else {
                cur_stretch = 0;
            }
        }
    }
    let low_draw_note = if low_draw_windows > 0 {
        format!(
            "WARN: {low_draw_windows}/{n} windows ({low_draw_stretches} stretch(es), longest {longest_stretch}) dropped below 2000 or <50% of median draws (min={draws_min}, med={draws_med}) -- route may have left the active high-density area"
        )
    } else {
        String::new()
    };

    let gfx_vals: Vec<f64> = chosen.iter().filter_map(|w| w.gfx_ms).collect();
    let cmp_vals: Vec<f64> = chosen.iter().filter_map(|w| w.cmp_ms).collect();
    let gfx_ms = (!gfx_vals.is_empty()).then(|| gfx_vals.iter().sum::<f64>() / gfx_vals.len() as f64);
    let cmp_ms = (!cmp_vals.is_empty()).then(|| cmp_vals.iter().sum::<f64>() / cmp_vals.len() as f64);

    let mut kind_sums: HashMap<String, f64> = HashMap::new();
    let kind_n = chosen.iter().filter(|w| !w.kinds.is_empty()).count().max(1);
    for w in &chosen {
        for (k, v) in &w.kinds {
            *kind_sums.entry(k.clone()).or_insert(0.0) += *v;
        }
    }
    let mut top_kinds: Vec<(String, f64)> = kind_sums
        .into_iter()
        .map(|(k, sum)| (k, sum / kind_n as f64))
        .collect();
    top_kinds.sort_by(|a, b| b.1.total_cmp(&a.1));
    top_kinds.truncate(5);

    let window_rel_end_ms = match (bench_start_s, bench_end_s) {
        (Some(t0), Some(t1)) if t1 > t0 => {
            let end_ref = quit_s.unwrap_or(elapsed_secs).max(t1);
            Some(((end_ref - t0).max(0.0) * 1000.0, (end_ref - t1).max(0.0) * 1000.0))
        }
        _ => None,
    };
    let mut report_pm_csv_name = String::new();
    let pm = if let Some((stats, trimmed)) = pm_csv_path
        .and_then(|p| parse_presentmon_csv(p, "PresentMon", window_rel_end_ms, report_pm_csv_out))
    {
        if trimmed
            && let Some(out_path) = report_pm_csv_out
            && let Some(fname) = out_path.file_name()
        {
            report_pm_csv_name = fname.to_string_lossy().into_owned();
        }
        Some(stats)
    } else {
        frame_csv_path
            .and_then(|p| parse_presentmon_csv(p, "NativeFrames", None, None))
            .map(|(stats, _)| stats)
    };

    RunSummary {
        run_id,
        label,
        tag,
        version,
        log_name,
        pm_csv_name,
        report_pm_csv_name,
        frame_csv_name,
        screenshot_name,
        status,
        elapsed_secs,
        res,
        upscaler_mode: if upscaler_name.is_empty() {
            upscaler_mode
        } else {
            format!("{upscaler_name} / {upscaler_mode}")
        },
        rt_summary: if rt_parts.is_empty() { "default".to_owned() } else { rt_parts.join(", ") },
        fg_mode,
        gpu_name,
        driver_version,
        peak_vram_l1_gb,
        peak_ram_gb,
        error_count,
        markers,
        scope: scope.to_owned(),
        windows: n,
        fps_avg: avg(|w| w.fps),
        fps_peak,
        med_ms: avg(|w| w.med_ms),
        p99_ms: avg(|w| w.p99_ms),
        jmed_ms: avg(|w| w.jmed_ms),
        jp95_ms: avg(|w| w.jp95_ms),
        prep_ms,
        prep_per_1k,
        gfx_ms,
        cmp_ms,
        pm,
        top_kinds,
        compliance,
        draws_med,
        draws_min,
        low_draw_windows,
        low_draw_stretches,
        low_draw_note,
        is_4k_output_test,
    }
}

// ------------------------------------------------------------ Minimal pure-std JSONL ledger

fn json_esc(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c => out.push(c),
        }
    }
    out
}

fn summary_to_jsonl(s: &RunSummary) -> String {
    let pm_json = match &s.pm {
        Some(p) => format!(
            "{{\"source\":\"{}\",\"frames\":{},\"duration_s\":{:.1},\"fps_avg\":{:.2},\"med_ms\":{:.2},\"p95_ms\":{:.2},\"p99_ms\":{:.2},\"low1_fps\":{:.2},\"low01_fps\":{:.2},\"jmed_ms\":{:.2},\"jp95_ms\":{:.2},\"gpu_busy_ms\":{:.2},\"gpu_bound_pct\":{:.1},\"cpu_busy_ms\":{:.2},\"dropped\":{}}}",
            json_esc(&p.source), p.frames, p.duration_s, p.fps_avg, p.med_ms, p.p95_ms, p.p99_ms,
            p.low1_fps, p.low01_fps, p.jmed_ms, p.jp95_ms, p.gpu_busy_ms,
            p.gpu_bound_pct, p.cpu_busy_ms, p.dropped
        ),
        None => "null".to_owned(),
    };
    let gfx = s.gfx_ms.map_or("null".to_owned(), |v| format!("{v:.2}"));
    let cmp = s.cmp_ms.map_or("null".to_owned(), |v| format!("{v:.2}"));
    format!(
        "{{\"run_id\":{},\"label\":\"{}\",\"tag\":\"{}\",\"version\":\"{}\",\"log\":\"{}\",\"pm_csv\":\"{}\",\"report_pm_csv\":\"{}\",\"frame_csv\":\"{}\",\"screenshot\":\"{}\",\"status\":\"{}\",\"elapsed_s\":{:.1},\"res\":\"{}\",\"mode\":\"{}\",\"rt\":\"{}\",\"fg\":\"{}\",\"scope\":\"{}\",\"windows\":{},\"fps_avg\":{:.2},\"fps_peak\":{:.2},\"med_ms\":{:.2},\"p99_ms\":{:.2},\"jmed_ms\":{:.2},\"jp95_ms\":{:.2},\"prep_ms\":{:.2},\"prep_per_1k\":{:.2},\"gfx_ms\":{},\"cmp_ms\":{},\"vram_l1_gb\":{:.2},\"ram_gb\":{:.2},\"errors\":{},\"draws_med\":{},\"draws_min\":{},\"low_draw_windows\":{},\"low_draw_stretches\":{},\"four_k_test\":{},\"pm\":{}}}",
        s.run_id, json_esc(&s.label), json_esc(&s.tag), json_esc(&s.version),
        json_esc(&s.log_name), json_esc(&s.pm_csv_name), json_esc(&s.report_pm_csv_name),
        json_esc(&s.frame_csv_name), json_esc(&s.screenshot_name),
        json_esc(&s.status), s.elapsed_secs, json_esc(&s.res), json_esc(&s.upscaler_mode),
        json_esc(&s.rt_summary), json_esc(&s.fg_mode), json_esc(&s.scope), s.windows,
        s.fps_avg, s.fps_peak, s.med_ms, s.p99_ms, s.jmed_ms, s.jp95_ms,
        s.prep_ms, s.prep_per_1k, gfx, cmp, s.peak_vram_l1_gb, s.peak_ram_gb,
        s.error_count, s.draws_med, s.draws_min, s.low_draw_windows, s.low_draw_stretches,
        if s.is_4k_output_test { "true" } else { "false" }, pm_json
    )
}

fn json_str_field(line: &str, key: &str) -> Option<String> {
    let needle = format!("\"{key}\":\"");
    let pos = line.find(&needle)?;
    let rest = &line[pos + needle.len()..];
    let mut out = String::new();
    let mut chars = rest.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            if let Some(esc) = chars.next() {
                out.push(esc);
            }
        } else if c == '"' {
            return Some(out);
        } else {
            out.push(c);
        }
    }
    None
}

fn json_f64_field(line: &str, key: &str) -> Option<f64> {
    let needle = format!("\"{key}\":");
    let pos = line.find(&needle)?;
    let rest = line[pos + needle.len()..].trim_start();
    if rest.starts_with("null") {
        return None;
    }
    let tok: String = rest
        .chars()
        .take_while(|c| c.is_ascii_digit() || *c == '.' || *c == '-')
        .collect();
    tok.parse::<f64>().ok()
}

fn load_history(bench_dir: &Path) -> Vec<RunSummary> {
    let path = bench_dir.join("history.jsonl");
    let Ok(content) = fs::read_to_string(path) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for line in content.lines() {
        let line = line.trim();
        if !line.starts_with('{') {
            continue;
        }
        let pm = line.find("\"pm\":{").map(|pos| {
            let sub = &line[pos + 5..];
            PmStats {
                source: json_str_field(sub, "source").unwrap_or_default(),
                frames: json_f64_field(sub, "frames").unwrap_or(0.0) as usize,
                duration_s: json_f64_field(sub, "duration_s").unwrap_or(0.0),
                fps_avg: json_f64_field(sub, "fps_avg").unwrap_or(0.0),
                med_ms: json_f64_field(sub, "med_ms").unwrap_or(0.0),
                p95_ms: json_f64_field(sub, "p95_ms").unwrap_or(0.0),
                p99_ms: json_f64_field(sub, "p99_ms").unwrap_or(0.0),
                low1_fps: json_f64_field(sub, "low1_fps").unwrap_or(0.0),
                low01_fps: json_f64_field(sub, "low01_fps").unwrap_or(0.0),
                jmed_ms: json_f64_field(sub, "jmed_ms").unwrap_or(0.0),
                jp95_ms: json_f64_field(sub, "jp95_ms").unwrap_or(0.0),
                gpu_busy_ms: json_f64_field(sub, "gpu_busy_ms").unwrap_or(0.0),
                gpu_bound_pct: json_f64_field(sub, "gpu_bound_pct").unwrap_or(0.0),
                cpu_busy_ms: json_f64_field(sub, "cpu_busy_ms").unwrap_or(0.0),
                dropped: json_f64_field(sub, "dropped").unwrap_or(0.0) as u64,
            }
        });
        out.push(RunSummary {
            run_id: json_f64_field(line, "run_id").unwrap_or(0.0) as u32,
            label: json_str_field(line, "label").unwrap_or_default(),
            tag: json_str_field(line, "tag").unwrap_or_default(),
            version: json_str_field(line, "version").unwrap_or_default(),
            log_name: json_str_field(line, "log").unwrap_or_default(),
            pm_csv_name: json_str_field(line, "pm_csv").unwrap_or_default(),
            report_pm_csv_name: json_str_field(line, "report_pm_csv").unwrap_or_default(),
            frame_csv_name: json_str_field(line, "frame_csv").unwrap_or_default(),
            screenshot_name: json_str_field(line, "screenshot").unwrap_or_default(),
            status: json_str_field(line, "status").unwrap_or_default(),
            elapsed_secs: json_f64_field(line, "elapsed_s").unwrap_or(0.0),
            res: json_str_field(line, "res").unwrap_or_default(),
            upscaler_mode: json_str_field(line, "mode").unwrap_or_default(),
            rt_summary: json_str_field(line, "rt").unwrap_or_default(),
            fg_mode: json_str_field(line, "fg").unwrap_or_default(),
            gpu_name: String::new(),
            driver_version: String::new(),
            peak_vram_l1_gb: json_f64_field(line, "vram_l1_gb").unwrap_or(0.0),
            peak_ram_gb: json_f64_field(line, "ram_gb").unwrap_or(0.0),
            error_count: json_f64_field(line, "errors").unwrap_or(0.0) as u32,
            markers: Vec::new(),
            scope: json_str_field(line, "scope").unwrap_or_default(),
            windows: json_f64_field(line, "windows").unwrap_or(0.0) as usize,
            fps_avg: json_f64_field(line, "fps_avg").unwrap_or(0.0),
            fps_peak: json_f64_field(line, "fps_peak").unwrap_or(0.0),
            med_ms: json_f64_field(line, "med_ms").unwrap_or(0.0),
            p99_ms: json_f64_field(line, "p99_ms").unwrap_or(0.0),
            jmed_ms: json_f64_field(line, "jmed_ms").unwrap_or(0.0),
            jp95_ms: json_f64_field(line, "jp95_ms").unwrap_or(0.0),
            prep_ms: json_f64_field(line, "prep_ms").unwrap_or(0.0),
            prep_per_1k: json_f64_field(line, "prep_per_1k").unwrap_or(0.0),
            gfx_ms: json_f64_field(line, "gfx_ms"),
            cmp_ms: json_f64_field(line, "cmp_ms"),
            pm,
            top_kinds: Vec::new(),
            compliance: String::new(),
            draws_med: json_f64_field(line, "draws_med").unwrap_or(0.0) as u32,
            draws_min: json_f64_field(line, "draws_min").unwrap_or(0.0) as u32,
            low_draw_windows: json_f64_field(line, "low_draw_windows").unwrap_or(0.0) as usize,
            low_draw_stretches: json_f64_field(line, "low_draw_stretches").unwrap_or(0.0) as usize,
            low_draw_note: String::new(),
            is_4k_output_test: line.contains("\"four_k_test\":true"),
        });
    }
    out
}

fn append_history(bench_dir: &Path, summary: &RunSummary) {
    let jsonl = bench_dir.join("history.jsonl");
    if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(&jsonl) {
        let _ = writeln!(f, "{}", summary_to_jsonl(summary));
        let _ = f.flush();
    }
    let all = load_history(bench_dir);
    let mut md = String::from("# TEQUILA Benchmark Progress Ledger\n\n");
    md.push_str("| Run | Label | Ver | Status | Res (mode) | FPS avg | PM 1% Low | p99 ms | Prep ms | GPU gfx/cmp | VRAM L1 | RAM |\n");
    md.push_str("|---:|---|---|---|---|---:|---:|---:|---:|---|---:|---:|\n");
    for s in &all {
        let low1 = s.pm.as_ref().map_or("-".to_owned(), |p| format!("{:.1}", p.low1_fps));
        let gpu = match (s.gfx_ms, s.cmp_ms) {
            (Some(g), Some(c)) => format!("{g:.1}/{c:.1}"),
            _ => "-".to_owned(),
        };
        md.push_str(&format!(
            "| #{} | {} | {} | {} | {} ({}) | {:.1} | {} | {:.1} | {:.2} | {} | {:.1}G | {:.1}G |\n",
            s.run_id, s.label, s.version, s.status, s.res, s.upscaler_mode,
            s.fps_avg, low1, s.p99_ms, s.prep_ms, gpu, s.peak_vram_l1_gb, s.peak_ram_gb
        ));
    }
    let _ = fs::write(bench_dir.join("HISTORY.md"), md);
}

fn format_report_pack(s: &RunSummary) -> String {
    let mut md = String::new();
    md.push_str(&format!("# TEQUILA Benchmark Report Pack — Run #{}\n\n", s.run_id));
    md.push_str("| Field | Value |\n|---|---|\n");
    md.push_str(&format!("| Build / Version | `TEQUILA {}` (`{}`) |\n", s.version, s.tag));
    if s.is_4k_output_test {
        md.push_str("| Mode Tag | `4K OUTPUT TEST` |\n");
    }
    md.push_str(&format!("| OS | Windows x64 |\n"));
    md.push_str(&format!("| GPU | `{}` |\n", if s.gpu_name.is_empty() { "check play.log" } else { &s.gpu_name }));
    md.push_str(&format!("| Driver | `{}` |\n", if s.driver_version.is_empty() { "check Adrenalin" } else { &s.driver_version }));
    md.push_str(&format!("| Output Resolution | `{}` |\n", if s.res.is_empty() { "unknown" } else { &s.res }));
    md.push_str(&format!("| Upscaler Mode | `{}` |\n", s.upscaler_mode));
    md.push_str(&format!("| Frame Generation | `{}` |\n", s.fg_mode));
    md.push_str(&format!("| Ray Tracing | `{}` |\n", s.rt_summary));
    if !s.compliance.is_empty() {
        md.push_str(&format!("| Profile Compliance | `{}` |\n", s.compliance));
    }
    md.push_str(&format!("| Exit Status | `{}` ({:.0}s, errors={}) |\n", s.status, s.elapsed_secs, s.error_count));
    md.push_str(&format!("| Peak VRAM (DXGI L1) | `{:.2} GB` |\n", s.peak_vram_l1_gb));
    md.push_str(&format!("| Peak Process RAM | `{:.2} GB` |\n", s.peak_ram_gb));
    md.push_str(&format!("| Log Avg FPS ({}) | `{:.2}` (peak `{:.2}`, med `{:.1} ms`, p99 `{:.1} ms`) |\n", s.scope, s.fps_avg, s.fps_peak, s.med_ms, s.p99_ms));
    md.push_str(&format!("| CPU Prep | `{:.2} ms/frame` (`{:.2} ms/1k draws`) |\n", s.prep_ms, s.prep_per_1k));
    if s.draws_med > 0 || s.draws_min > 0 {
        md.push_str(&format!("| Draw Density | `med {} / min {} draws/frame` |\n", s.draws_med, s.draws_min));
    }
    if !s.low_draw_note.is_empty() {
        md.push_str(&format!("| Route Warning | `{}` |\n", s.low_draw_note));
    }
    if let (Some(g), Some(c)) = (s.gfx_ms, s.cmp_ms) {
        md.push_str(&format!("| GPU Queue Time | `gfx {:.2} ms / compute {:.2} ms` |\n", g, c));
    }
    if let Some(p) = &s.pm {
        md.push_str(&format!("| Frame CSV Source | `{}` ({} frames, {:.1}s) |\n", p.source, p.frames, p.duration_s));
        md.push_str(&format!("| CSV Avg / 1% / 0.1% Low FPS | `{:.2}` / `{:.2}` / `{:.2}` |\n", p.fps_avg, p.low1_fps, p.low01_fps));
        md.push_str(&format!("| CSV Med / p95 / p99 ms | `{:.2}` / `{:.2}` / `{:.2}` |\n", p.med_ms, p.p95_ms, p.p99_ms));
        md.push_str(&format!("| CSV Jitter med / p95 ms | `{:.2}` / `{:.2}` |\n", p.jmed_ms, p.jp95_ms));
        if p.gpu_busy_ms > 0.0 {
            md.push_str(&format!("| PresentMon GPU Busy | `{:.2} ms` (`{:.1}%` GPU-bound) |\n", p.gpu_busy_ms, p.gpu_bound_pct));
        }
        if p.cpu_busy_ms > 0.0 {
            md.push_str(&format!("| PresentMon CPU Busy | `{:.2} ms` |\n", p.cpu_busy_ms));
        }
        md.push_str(&format!("| Dropped Presents | `{}` |\n", p.dropped));
    }
    if !s.low_draw_note.is_empty() {
        md.push_str(&format!("\n> **Route Draw-Drop Warning:** {}\n", s.low_draw_note));
    }
    md.push_str("\n## Upload Artifacts\n");
    if !s.screenshot_name.is_empty() {
        md.push_str(&format!("- Proof Screenshot (Full Perf HUD): `runner\\bench\\reports\\{}`\n", s.screenshot_name));
    }
    if !s.report_pm_csv_name.is_empty() {
        md.push_str(&format!("- Trimmed PresentMon CSV (BENCH_START..END): `runner\\bench\\reports\\{}`\n", s.report_pm_csv_name));
    }
    md.push_str(&format!("- Raw Full-Run PresentMon CSV: `runner\\logs\\{}`\n", s.pm_csv_name));
    md.push_str(&format!("- Native Frame CSV: `runner\\logs\\{}`\n", s.frame_csv_name));
    md.push_str(&format!("- Full Runtime Log: `runner\\logs\\{}`\n", s.log_name));
    md
}

fn format_report(summaries: &[RunSummary]) -> String {
    let mut md = String::new();
    md.push_str("# TEQUILA Automated Fresh-Game Benchmark Report\n\n");
    md.push_str("| Run | Label | Status | Scope | n | FPS avg (pk) | Δ FPS vs #1 | Med / p99 ms | Jitter med / p95 | Prep ms (per 1k) | GPU gfx / cmp ms |\n");
    md.push_str("|---:|---|---|---|---:|---|---:|---|---|---|---|\n");
    let base_fps = summaries.first().map_or(0.0, |s| s.fps_avg);
    for (idx, s) in summaries.iter().enumerate() {
        let delta = if idx == 0 || base_fps <= 0.0 {
            "-".to_owned()
        } else {
            format!("{:+.1}%", (s.fps_avg - base_fps) * 100.0 / base_fps)
        };
        let gpu = match (s.gfx_ms, s.cmp_ms) {
            (Some(g), Some(c)) => format!("{g:.2} / {c:.2}"),
            _ => "-".to_owned(),
        };
        md.push_str(&format!(
            "| #{} | {} | {} ({:.0}s) | {} | {} | {:.1} ({:.1}) | {} | {:.1} / {:.1} | {:.2} / {:.2} | {:.2} ({:.2}) | {} |\n",
            s.run_id, s.label, s.status, s.elapsed_secs, s.scope, s.windows,
            s.fps_avg, s.fps_peak, delta, s.med_ms, s.p99_ms, s.jmed_ms, s.jp95_ms,
            s.prep_ms, s.prep_per_1k, gpu
        ));
    }
    md.push('\n');
    for s in summaries {
        md.push_str(&format!("## Run #{} — {} (`{}`)\n", s.run_id, s.label, s.tag));
        md.push_str(&format!("- Log: `runner\\logs\\{}`\n", s.log_name));
        if let Some(p) = &s.pm {
            md.push_str(&format!(
                "- {} CSV: `{} frames`, **{:.2} fps avg**, `1% low {:.2} fps`, `p99 {:.2} ms`, `GPU busy {:.2} ms ({:.1}% bound)`\n",
                p.source, p.frames, p.fps_avg, p.low1_fps, p.p99_ms, p.gpu_busy_ms, p.gpu_bound_pct
            ));
        }
        md.push_str(&format!(
            "- Resolution: `{}` | Upscaler mode: `{}` | Draws med/min: `{}/{}` | Markers: `{}`\n",
            if s.res.is_empty() { "unknown" } else { &s.res },
            s.upscaler_mode,
            s.draws_med,
            s.draws_min,
            if s.markers.is_empty() { "none".to_owned() } else { s.markers.join(", ") }
        ));
        if !s.low_draw_note.is_empty() {
            md.push_str(&format!("- Route warning: {}\n", s.low_draw_note));
        }
        if !s.top_kinds.is_empty() {
            let top: Vec<String> = s.top_kinds.iter().map(|(k, v)| format!("`{k}` ({v:.3} ms)")).collect();
            md.push_str(&format!("- Top GPU kinds: {}\n", top.join("; ")));
        }
        md.push('\n');
    }
    md
}

fn load_run_for_compare(root: &Path, logs_dir: &Path, bench_dir: &Path, run_id: u32) -> Result<RunSummary, String> {
    if let Some(found) = load_history(bench_dir).into_iter().rev().find(|s| s.run_id == run_id) {
        return Ok(found);
    }
    let Some(log_path) = find_log_for_run(root, logs_dir, run_id) else {
        return Err(format!("No history entry or log file found for Run #{run_id}"));
    };
    let log_name = log_path.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let pm_path = logs_dir.join(format!("run{run_id:03}-pm.csv"));
    let frame_path = logs_dir.join(format!("run{run_id:03}-frames.csv"));
    Ok(parse_run_log(
        &log_path,
        pm_path.is_file().then_some(pm_path.as_path()),
        frame_path.is_file().then_some(frame_path.as_path()),
        None,
        run_id,
        log_name.clone(),
        log_name.trim_end_matches(".log").to_owned(),
        "log".to_owned(),
        log_name,
        pm_path.file_name().unwrap_or_default().to_string_lossy().into_owned(),
        frame_path.file_name().unwrap_or_default().to_string_lossy().into_owned(),
        String::new(),
        "LOG".to_owned(),
        0.0,
        String::new(),
        false,
    ))
}

fn print_compare(a: &RunSummary, b: &RunSummary) {
    let delta = |va: f64, vb: f64| -> String {
        if va.abs() < 1e-6 { "-".to_owned() } else { format!("{:+.1}%", (vb - va) * 100.0 / va) }
    };
    println!("# TEQUILA Comparison: Run #{} vs Run #{}\n", a.run_id, b.run_id);
    println!("| Metric | Run #{} ({}) | Run #{} ({}) | Delta |", a.run_id, a.label, b.run_id, b.label);
    println!("|---|---:|---:|---:|");
    println!("| Resolution (mode) | {} ({}) | {} ({}) | - |", a.res, a.upscaler_mode, b.res, b.upscaler_mode);
    println!("| Log Avg FPS | {:.2} | {:.2} | {} |", a.fps_avg, b.fps_avg, delta(a.fps_avg, b.fps_avg));
    println!("| Median Frame ms | {:.2} | {:.2} | {} |", a.med_ms, b.med_ms, delta(a.med_ms, b.med_ms));
    println!("| p99 Frame ms | {:.2} | {:.2} | {} |", a.p99_ms, b.p99_ms, delta(a.p99_ms, b.p99_ms));
    println!("| Jitter med / p95 ms | {:.2} / {:.2} | {:.2} / {:.2} | {} |", a.jmed_ms, a.jp95_ms, b.jmed_ms, b.jp95_ms, delta(a.jmed_ms, b.jmed_ms));
    println!("| CPU Prep ms (per 1k) | {:.2} ({:.2}) | {:.2} ({:.2}) | {} |", a.prep_ms, a.prep_per_1k, b.prep_ms, b.prep_per_1k, delta(a.prep_ms, b.prep_ms));
    if let (Some(ga), Some(gb)) = (a.gfx_ms, b.gfx_ms) {
        println!("| GPU Graphics ms | {:.2} | {:.2} | {} |", ga, gb, delta(ga, gb));
    }
    if let (Some(ca), Some(cb)) = (a.cmp_ms, b.cmp_ms) {
        println!("| GPU Compute ms | {:.2} | {:.2} | {} |", ca, cb, delta(ca, cb));
    }
    if let (Some(pa), Some(pb)) = (&a.pm, &b.pm) {
        println!("| {} 1% Low FPS | {:.2} | {:.2} | {} |", pb.source, pa.low1_fps, pb.low1_fps, delta(pa.low1_fps, pb.low1_fps));
        if pa.gpu_busy_ms > 0.0 || pb.gpu_busy_ms > 0.0 {
            println!("| PM GPU Busy ms | {:.2} | {:.2} | {} |", pa.gpu_busy_ms, pb.gpu_busy_ms, delta(pa.gpu_busy_ms, pb.gpu_busy_ms));
        }
    }
    if a.peak_vram_l1_gb > 0.0 || b.peak_vram_l1_gb > 0.0 {
        println!("| Peak VRAM L1 GB | {:.2} | {:.2} | {} |", a.peak_vram_l1_gb, b.peak_vram_l1_gb, delta(a.peak_vram_l1_gb, b.peak_vram_l1_gb));
    }
    if a.peak_ram_gb > 0.0 || b.peak_ram_gb > 0.0 {
        println!("| Peak RAM GB | {:.2} | {:.2} | {} |", a.peak_ram_gb, b.peak_ram_gb, delta(a.peak_ram_gb, b.peak_ram_gb));
    }
}

fn execute() -> Result<(), String> {
    let Some(cfg) = parse_args()? else {
        return Ok(());
    };

    let exe = env::current_exe().map_err(|e| format!("Failed to resolve benchmark.exe path: {e}"))?;
    let root = exe
        .parent()
        .ok_or_else(|| "Failed to resolve workspace root directory".to_owned())?;
    let runner_dir = root.join("runner");
    let bench_dir = runner_dir.join("bench");
    let logs_dir = runner_dir.join("logs");
    let reports_dir = bench_dir.join("reports");
    fs::create_dir_all(&logs_dir).map_err(|e| format!("Failed to create logs dir: {e}"))?;
    fs::create_dir_all(&reports_dir).map_err(|e| format!("Failed to create reports dir: {e}"))?;

    match &cfg.mode {
        Mode::History => {
            let history_md = bench_dir.join("HISTORY.md");
            if history_md.is_file() {
                print!("{}", fs::read_to_string(&history_md).unwrap_or_default());
            } else {
                println!("No benchmark history yet ({}).", bench_dir.join("history.jsonl").display());
            }
            return Ok(());
        }
        Mode::Compare(a, b) => {
            let sa = load_run_for_compare(root, &logs_dir, &bench_dir, *a)?;
            let sb = load_run_for_compare(root, &logs_dir, &bench_dir, *b)?;
            print_compare(&sa, &sb);
            return Ok(());
        }
        Mode::CompareLatest => {
            let hist = load_history(&bench_dir);
            if hist.len() < 2 {
                return Err("Need at least 2 runs in history.jsonl for --compare-latest".to_owned());
            }
            print_compare(&hist[hist.len() - 2], &hist[hist.len() - 1]);
            return Ok(());
        }
        Mode::SaveGolden(name) => {
            return save_golden(&runner_dir, &bench_dir, name);
        }
        Mode::ListGolden => {
            list_golden(&bench_dir);
            return Ok(());
        }
        _ => {}
    }

    let interactive_launch = env::args().len() == 1 || cfg.from_launcher;
    let hw = hw_detect::detect_hardware();
    let tequila_exe = runner_dir.join("bin").join("tequila.exe");
    let game_exe = resolve_game_exe(root, &runner_dir)?;
    if !tequila_exe.is_file() {
        return Err(format!("TEQUILA runtime binary not found: {}", tequila_exe.display()));
    }

    // Auto-select default golden snapshot (or any saved golden snapshot) unless overridden or --fresh-boot is passed.
    let active_golden: Option<String> = if cfg.fresh_boot {
        None
    } else if cfg.golden.is_some() {
        cfg.golden.clone()
    } else if cfg.script.is_some() {
        find_any_golden(&bench_dir)
    } else if let Some(found) = find_any_golden(&bench_dir) {
        Some(found)
    } else {
        let live_saves = has_live_user_saves(&runner_dir);
        print_missing_golden_guide(live_saves);
        if interactive_launch {
            if live_saves {
                print!("[S] Snapshot your current save as 'default' and benchmark now | [F] Run fresh-boot benchmark (no save) | [Enter] Exit: ");
            } else {
                print!("[F] Run fresh-boot benchmark (no save) | [Enter] Exit: ");
            }
            let _ = io::stdout().flush();
            let mut choice = String::new();
            let _ = io::stdin().read_line(&mut choice);
            match choice.trim().to_ascii_lowercase().as_str() {
                "s" if live_saves => {
                    save_golden(&runner_dir, &bench_dir, "default")?;
                    Some("default".to_owned())
                }
                "f" => None,
                _ => {
                    println!("Exited without launching benchmark. Create a golden save anytime with: .\\benchmark.exe --save-golden default");
                    return Ok(());
                }
            }
        } else {
            println!("Continuing with fresh-boot.script (pass --fresh-boot to silence this notice).\n");
            None
        }
    };

    let use_full = cfg
        .duration_mode
        .unwrap_or_else(|| cfg.strict_4k || matches!(cfg.mode, Mode::Single));
    let effective_timeout_secs = if cfg.timeout_explicit {
        cfg.timeout_secs
    } else if use_full {
        600
    } else {
        240
    };
    let (default_script_name, embedded_tpl) = match (active_golden.is_some(), use_full) {
        (true, true) => ("golden-save.script", TPL_GOLDEN_FULL),
        (true, false) => ("golden-save-quick.script", TPL_GOLDEN_QUICK),
        (false, true) => ("fresh-boot.script", TPL_FRESH_FULL),
        (false, false) => ("fresh-boot-quick.script", TPL_FRESH_QUICK),
    };
    let script_path = match cfg.script {
        Some(p) => p,
        None => {
            let p = bench_dir.join(default_script_name);
            // Auto-migrate untouched legacy 50s or 70s default full scripts to the 300s looped template.
            let is_legacy = use_full
                && p.is_file()
                && fs::read_to_string(&p).is_ok_and(|s| {
                    s.contains("w55.0s mark BENCH_END")
                        || (s.contains("w75.0s mark BENCH_END")
                            && s.contains("w5.0s  stick r 0.35 0.0"))
                });
            if !p.is_file() || is_legacy {
                let _ = fs::create_dir_all(&bench_dir);
                let tpl = root.join("presets").join(format!("bench-{default_script_name}"));
                if tpl.is_file() {
                    let _ = fs::copy(&tpl, &p);
                } else {
                    let _ = fs::write(&p, embedded_tpl);
                }
            }
            p
        }
    };
    if !script_path.is_file() {
        return Err(format!("Benchmark script not found: {}", script_path.display()));
    }
    let single_label = if !cfg.label_explicit
        && let Some(ref g) = active_golden
    {
        g.clone()
    } else {
        cfg.label.clone()
    };

    let version = read_build_version(&runner_dir);
    let base_opts = parse_options(&runner_dir.join("options.ini"));
    let specs: Vec<RunSpec> = match cfg.mode {
        Mode::Single => vec![RunSpec {
            label: single_label,
            overrides: Vec::new(),
        }],
        Mode::AbAce => vec![
            RunSpec {
                label: "8t-sq".to_owned(),
                overrides: vec![
                    ("recording_threads".to_owned(), "default".to_owned()),
                    ("ace_compute".to_owned(), "default".to_owned()),
                ],
            },
            RunSpec {
                label: "5t-ace".to_owned(),
                overrides: vec![
                    ("recording_threads".to_owned(), "5".to_owned()),
                    ("ace_compute".to_owned(), "on".to_owned()),
                ],
            },
        ],
        Mode::AbFence => vec![
            RunSpec {
                label: "fw-on".to_owned(),
                overrides: vec![("fence_wait".to_owned(), "on".to_owned())],
            },
            RunSpec {
                label: "fw-off".to_owned(),
                overrides: vec![("fence_wait".to_owned(), "off".to_owned())],
            },
        ],
        Mode::Suite(ref path) => parse_suite(path)?,
        _ => unreachable!(),
    };

    let mut expanded: Vec<RunSpec> = Vec::new();
    for spec in specs {
        for r in 1..=cfg.repeat {
            let label = if cfg.repeat > 1 {
                format!("{}-r{r}", spec.label)
            } else {
                spec.label.clone()
            };
            expanded.push(RunSpec {
                label,
                overrides: spec.overrides.clone(),
            });
        }
    }

    let pm_cli = (!cfg.no_presentmon).then(|| find_presentmon_cli(&runner_dir)).flatten();
    let (mut is_warm, cache_desc) = cache_warm_status(&runner_dir);

    let banner_series_s = if cfg.strict_4k && cfg.cli_console.is_none() {
        false
    } else {
        cfg.cli_console.unwrap_or_else(|| match opt(&base_opts, "console", "default") {
            "series-s" | "seriess" | "s" => true,
            "series-x" | "seriesx" | "x" => false,
            _ => hw.prefer_series_s(),
        })
    };
    let banner_safeguards_on = if cfg.strict_4k {
        !(cfg.custom_settings && matches!(opt(&base_opts, "safeguards", "on"), "off" | "0" | "false"))
    } else {
        !matches!(opt(&base_opts, "safeguards", "on"), "off" | "0" | "false")
    };
    let banner_use_4k = cfg.strict_4k
        || (!cfg.custom_settings && cfg.settings.is_none() && !cfg.current_res && !banner_series_s);
    println!("================================================================");
    println!("  TEQUILA Automated Benchmark Runner");
    println!("  Runs planned : {} | Version: {}", expanded.len(), version);
    println!("  Hardware     : {} | {}", hw.gpu.vendor.arch_label(), hw.cpu.topology_label());
    println!(
        "  Run Duration : {}",
        if use_full {
            "FULL (5 min / 300s measured loop)"
        } else {
            "QUICK (70s measured loop)"
        }
    );
    println!(
        "  Compliance   : {}",
        if cfg.strict_4k {
            if banner_safeguards_on {
                "4K OUTPUT TEST (3840x2160 Quality, RT=on, FG=off, Series X, WDDM memory safeguards ON)"
            } else {
                "4K OUTPUT TEST (3840x2160 Quality, RT=on, FG=off, Series X, memory safeguards OFF)"
            }
        } else if cfg.custom_settings {
            "CUSTOM (sanitization disabled via --custom-settings)"
        } else if banner_use_4k {
            "4K STRICT (3840x2160 Quality, RT=on, FG=off, Lossless Series X)"
        } else {
            "STANDARD (RT=on, FG=off, Lossless Series X)"
        }
    );
    println!("  Script       : {}", script_path.display());
    if let Some(ref preset) = cfg.settings {
        println!("  Settings     : {}", preset.display());
    }
    println!(
        "  PresentMon   : {}",
        if cfg.no_presentmon {
            "disabled".to_owned()
        } else if let Some(ref cli) = pm_cli {
            format!("SDK-first + CLI fallback ({})", cli.file_name().unwrap_or_default().to_string_lossy())
        } else {
            "SDK-only + native frames.csv".to_owned()
        }
    );
    println!(
        "  Watchdogs    : compile={}s (pre-r0s) | active={}s (post-r0s) | cooldown={}s",
        cfg.compile_timeout_secs, effective_timeout_secs, cfg.cooldown_secs
    );
    println!("  Shader cache : {} ({cache_desc})", if is_warm { "WARM" } else { "COLD" });
    println!(
        "  Start state  : {}",
        match &active_golden {
            Some(g) => format!("golden snapshot `{g}` (isolated saves-only copy)"),
            None => "fresh boot (no saves, isolated)".to_owned(),
        }
    );
    println!("  Real saves   : UNTOUCHED (isolated runner\\bench\\active_data\\)");
    println!("================================================================\n");

    let run_child_loop = |child: &mut Child,
                          pid: u32,
                          run_id: u32,
                          log_path: &Path,
                          err_path: &Path,
                          pm_csv_path: &Path,
                          pm_csv_name: &str,
                          shot_path: &Path,
                          shot_name: &str,
                          active_timeout: Duration,
                          take_shot: bool,
                          phase_tag: &str|
     -> Result<(i32, f64, bool, String), String> {
        let started = Instant::now();
        let compile_timeout = Duration::from_secs(cfg.compile_timeout_secs);
        let mut last_tick = Instant::now();
        let mut last_ready_poll = Instant::now();
        let mut last_shot_poll = Instant::now();
        let mut ready_seen: Option<Instant> = None;
        let mut bench_start_seen: Option<Instant> = None;
        let mut initial_focused = false;
        let mut bench_focused = false;
        let mut shot_taken = !take_shot;
        let mut saved_shot_name = String::new();
        let mut pm_child: Option<Child> = None;
        let mut pm_checked = cfg.no_presentmon || !take_shot;
        let mut timed_out = false;
        let exit_code = loop {
            if !initial_focused && started.elapsed() >= Duration::from_secs(6) && focus_game_window(pid) {
                initial_focused = true;
            }
            if ready_seen.is_none() && last_ready_poll.elapsed() >= Duration::from_secs(1) {
                last_ready_poll = Instant::now();
                let r_hit = file_contains_marker(log_path, "post-preload ready anchor locked (r0s)")
                    || file_contains_marker(err_path, "post-preload ready anchor locked (r0s)")
                    || file_contains_marker(log_path, "BENCHMARK MARKER #1 (BENCH_START)")
                    || file_contains_marker(err_path, "BENCHMARK MARKER #1 (BENCH_START)");
                if r_hit {
                    ready_seen = Some(Instant::now());
                    println!(
                        "      {phase_tag}Post-preload ready (r0s) after {:.0}s — starting {}s benchmark watchdog...",
                        started.elapsed().as_secs_f64(),
                        active_timeout.as_secs()
                    );
                    let _ = io::stdout().flush();
                }
            }
            if !pm_checked && started.elapsed() >= Duration::from_millis(2500) {
                pm_checked = true;
                if !pm_csv_path.is_file()
                    && let Some(ref cli) = pm_cli
                {
                    pm_child = spawn_presentmon_cli(cli, pid, pm_csv_path);
                    if pm_child.is_some() {
                        println!("      PresentMon CLI attached to PID {pid} -> {pm_csv_name}");
                    }
                }
            }
            if !shot_taken && last_shot_poll.elapsed() >= Duration::from_secs(1) {
                last_shot_poll = Instant::now();
                let start_hit = bench_start_seen.is_some()
                    || file_contains_marker(log_path, "BENCHMARK MARKER #1 (BENCH_START)")
                    || file_contains_marker(err_path, "BENCHMARK MARKER #1 (BENCH_START)");
                if start_hit && bench_start_seen.is_none() {
                    bench_start_seen = Some(Instant::now());
                    if !bench_focused {
                        let _ = focus_game_window(pid);
                        bench_focused = true;
                    }
                }
                let end_hit = bench_start_seen.is_some()
                    && (file_contains_marker(log_path, "BENCH_END")
                        || file_contains_marker(err_path, "BENCH_END"));
                if end_hit
                    || bench_start_seen.is_some_and(|t| t.elapsed() >= Duration::from_secs(20))
                {
                    shot_taken = true;
                    let _ = focus_game_window(pid);
                    thread::sleep(Duration::from_millis(150));
                    if capture_proof_screenshot(pid, shot_path) {
                        saved_shot_name = shot_name.to_owned();
                        println!("      Proof screenshot saved -> {shot_name}");
                    } else {
                        println!("      WARNING: Proof screenshot capture failed (non-fatal)");
                    }
                    let _ = io::stdout().flush();
                }
            }
            match child.try_wait() {
                Ok(Some(status)) => break status.code().unwrap_or(1),
                Ok(None) => {
                    if let Some(r_at) = ready_seen {
                        if r_at.elapsed() >= active_timeout {
                            timed_out = true;
                            let _ = child.kill();
                            let _ = child.wait();
                            break -1;
                        }
                        if last_tick.elapsed() >= Duration::from_secs(15) {
                            last_tick = Instant::now();
                            let kb = fs::metadata(log_path).map_or(0, |m| m.len() / 1024);
                            println!(
                                "      ... {phase_tag}Run #{run_id} active ({:.0}s / {}s post-r0s, log {kb} KB)",
                                r_at.elapsed().as_secs_f64(),
                                active_timeout.as_secs()
                            );
                            let _ = io::stdout().flush();
                        }
                    } else {
                        if started.elapsed() >= compile_timeout {
                            timed_out = true;
                            let _ = child.kill();
                            let _ = child.wait();
                            break -1;
                        }
                        if last_tick.elapsed() >= Duration::from_secs(30) {
                            last_tick = Instant::now();
                            let kb = fs::metadata(log_path).map_or(0, |m| m.len() / 1024);
                            println!(
                                "      ... {phase_tag}Run #{run_id} compiling/preloading shaders & pipelines ({:.0}s / {}s, log {kb} KB)",
                                started.elapsed().as_secs_f64(),
                                compile_timeout.as_secs()
                            );
                            let _ = io::stdout().flush();
                        }
                    }
                    thread::sleep(Duration::from_millis(250));
                }
                Err(e) => {
                    finish_presentmon_child(pm_child);
                    return Err(format!("Failed waiting on tequila.exe: {e}"));
                }
            }
        };
        let elapsed_secs = started.elapsed().as_secs_f64();
        finish_presentmon_child(pm_child);
        Ok((exit_code, elapsed_secs, timed_out, saved_shot_name))
    };

    // Automatic one-time cold-cache warmup pass on fresh installs (excluded from history.jsonl & report packs).
    if !is_warm && !cfg.no_warmup {
        println!(">>> COLD SHADER/PIPELINE CACHE DETECTED (fresh install)!");
        println!(">>> First-time shader & pipeline compilation typically takes 10-30 minutes.");
        println!(">>> Running an automated ONE-TIME WARMUP pass first (up to {}s compile watchdog),", cfg.compile_timeout_secs);
        println!(">>> then automatically running the clean warm benchmark.\n");
        let _ = io::stdout().flush();

        let series_s = if cfg.strict_4k && cfg.cli_console.is_none() {
            false
        } else {
            cfg.cli_console.unwrap_or_else(|| match opt(&base_opts, "console", "default") {
                "series-s" | "seriess" | "s" => true,
                "series-x" | "seriesx" | "x" => false,
                _ => hw.prefer_series_s(),
            })
        };
        let safeguards_on = if cfg.strict_4k {
            !(cfg.custom_settings && matches!(opt(&base_opts, "safeguards", "on"), "off" | "0" | "false"))
        } else {
            !matches!(opt(&base_opts, "safeguards", "on"), "off" | "0" | "false")
        };
        let use_4k = cfg.strict_4k
            || (!cfg.custom_settings && cfg.settings.is_none() && !cfg.current_res && !series_s);
        let active_data = prepare_run_data(
            root,
            &runner_dir,
            active_golden.as_deref(),
            cfg.settings.as_deref(),
            &hw,
            series_s,
            cfg.custom_settings,
            use_4k,
        )?;
        let w_run_id = allocate_run_id(root, &logs_dir);
        let w_tag = build_run_tag("warmup", series_s, &base_opts, false);
        let w_log_name = format!("run{w_run_id:03}-{w_tag}.log");
        let w_log_path = logs_dir.join(&w_log_name);
        let w_err_path = logs_dir.join(format!("{w_log_name}.err"));
        let w_pm_path = logs_dir.join(format!("run{w_run_id:03}-warmup-pm.csv"));
        let w_frame_path = logs_dir.join(format!("run{w_run_id:03}-warmup-frames.csv"));
        let w_shot_path = reports_dir.join(format!("warmup-run{w_run_id:03}.png"));
        let stdout_file = File::create(&w_log_path)
            .map_err(|e| format!("Failed to open {}: {e}", w_log_path.display()))?;
        let stderr_file = File::create(&w_err_path)
            .map_err(|e| format!("Failed to open {}: {e}", w_err_path.display()))?;
        let mut cmd = Command::new(&tequila_exe);
        cmd.current_dir(&runner_dir);
        cmd.creation_flags(CREATE_NO_WINDOW);
        cmd.stdout(Stdio::from(stdout_file));
        cmd.stderr(Stdio::from(stderr_file));
        configure_command(
            &mut cmd,
            &runner_dir,
            &active_data,
            &script_path,
            None,
            &w_frame_path,
            &base_opts,
            &hw,
            cfg.custom_settings,
            series_s,
            safeguards_on,
            cfg.strict_4k,
            false,
            w_run_id,
            &w_tag,
            &w_log_name,
            &game_exe,
            cfg.intro,
        );
        println!("[WARMUP] Starting Run #{w_run_id} -> {w_log_name}");
        let _ = io::stdout().flush();
        let mut child = cmd
            .spawn()
            .map_err(|e| format!("Failed to start warmup {}: {e}", tequila_exe.display()))?;
        let pid = child.id();
        let (w_code, w_secs, w_to, _) = run_child_loop(
            &mut child,
            pid,
            w_run_id,
            &w_log_path,
            &w_err_path,
            &w_pm_path,
            "",
            &w_shot_path,
            "",
            Duration::from_secs(effective_timeout_secs.max(420)),
            false,
            "[WARMUP] ",
        )?;
        if let Ok(mut err_file) = File::open(&w_err_path)
            && let Ok(mut out_file) = OpenOptions::new().append(true).open(&w_log_path)
        {
            let _ = io::copy(&mut err_file, &mut out_file);
            let _ = out_file.flush();
        }
        let _ = fs::remove_file(&w_err_path);
        append_runs_tsv(&logs_dir, w_run_id, &w_tag, &w_log_name, w_code);
        let (now_warm, new_desc) = cache_warm_status(&runner_dir);
        is_warm = now_warm;
        println!(
            "[WARMUP] Finished Run #{w_run_id}: {} ({:.0}s) | cache={} ({new_desc})\n",
            if w_to { "TIMEOUT".to_owned() } else if w_code == 0 { "OK".to_owned() } else { format!("EXIT({w_code})") },
            w_secs,
            if is_warm { "WARM" } else { "STILL-COLD" }
        );
        println!("      Cooling down 10s before measured benchmark...\n");
        thread::sleep(Duration::from_secs(10));
    }

    let default_profile_for_mode = matches!(cfg.mode, Mode::AbAce | Mode::AbFence);
    let mut summaries = Vec::new();
    let total = expanded.len();
    for (idx, spec) in expanded.into_iter().enumerate() {
        let mut opts = base_opts.clone();
        for (k, v) in &spec.overrides {
            opts.insert(k.clone(), v.clone());
        }
        let profile = if cfg.profile_explicit {
            cfg.profile
        } else {
            spec.overrides
                .iter()
                .find(|(k, _)| k == "profile")
                .map_or(default_profile_for_mode, |(_, v)| matches!(v.as_str(), "on" | "1" | "true"))
        };
        let series_s = if cfg.strict_4k && cfg.cli_console.is_none() {
            false
        } else {
            cfg.cli_console.unwrap_or_else(|| match opt(&opts, "console", "default") {
                "series-s" | "seriess" | "s" => true,
                "series-x" | "seriesx" | "x" => false,
                _ => hw.prefer_series_s(),
            })
        };
        let safeguards_on = if cfg.strict_4k {
            !(cfg.custom_settings && matches!(opt(&opts, "safeguards", "on"), "off" | "0" | "false"))
        } else {
            !matches!(opt(&opts, "safeguards", "on"), "off" | "0" | "false")
        };
        let use_4k = cfg.strict_4k
            || (!cfg.custom_settings && cfg.settings.is_none() && !cfg.current_res && !series_s);

        let active_data = prepare_run_data(
            root,
            &runner_dir,
            active_golden.as_deref(),
            cfg.settings.as_deref(),
            &hw,
            series_s,
            cfg.custom_settings,
            use_4k,
        )?;
        let run_id = allocate_run_id(root, &logs_dir);
        let run_tag = build_run_tag(&spec.label, series_s, &opts, profile);
        let log_name = format!("run{run_id:03}-{run_tag}.log");
        let pm_csv_name = format!("run{run_id:03}-pm.csv");
        let frame_csv_name = format!("run{run_id:03}-frames.csv");
        let log_path = logs_dir.join(&log_name);
        let err_path = logs_dir.join(format!("{log_name}.err"));
        let pm_csv_path = logs_dir.join(&pm_csv_name);
        let frame_csv_path = logs_dir.join(&frame_csv_name);
        let _ = fs::write(logs_dir.join("latest.txt"), format!("{log_name}\r\n"));

        let stdout_file = File::create(&log_path)
            .map_err(|e| format!("Failed to open {}: {e}", log_path.display()))?;
        let stderr_file = File::create(&err_path)
            .map_err(|e| format!("Failed to open {}: {e}", err_path.display()))?;

        let mut cmd = Command::new(&tequila_exe);
        cmd.current_dir(&runner_dir);
        cmd.creation_flags(CREATE_NO_WINDOW);
        cmd.stdout(Stdio::from(stdout_file));
        cmd.stderr(Stdio::from(stderr_file));
        configure_command(
            &mut cmd,
            &runner_dir,
            &active_data,
            &script_path,
            (!cfg.no_presentmon).then_some(pm_csv_path.as_path()),
            &frame_csv_path,
            &opts,
            &hw,
            cfg.custom_settings,
            series_s,
            safeguards_on,
            cfg.strict_4k,
            profile,
            run_id,
            &run_tag,
            &log_name,
            &game_exe,
            cfg.intro,
        );

        println!("[{}/{}] Starting Run #{run_id} ({}) -> {log_name}", idx + 1, total, spec.label);
        let _ = io::stdout().flush();

        let mut child = cmd
            .spawn()
            .map_err(|e| format!("Failed to start {}: {e}", tequila_exe.display()))?;
        let pid = child.id();
        let shot_name = format!("report-run{run_id:03}.png");
        let shot_path = reports_dir.join(&shot_name);
        let (exit_code, elapsed_secs, timed_out, saved_shot_name) = run_child_loop(
            &mut child,
            pid,
            run_id,
            &log_path,
            &err_path,
            &pm_csv_path,
            &pm_csv_name,
            &shot_path,
            &shot_name,
            Duration::from_secs(effective_timeout_secs),
            !cfg.no_screenshot,
            "",
        )?;

        if let Ok(mut err_file) = File::open(&err_path)
            && let Ok(mut out_file) = OpenOptions::new().append(true).open(&log_path)
        {
            let _ = io::copy(&mut err_file, &mut out_file);
            let _ = out_file.flush();
        }
        let _ = fs::remove_file(&err_path);
        let _ = fs::copy(&log_path, logs_dir.join("play.log"));
        append_runs_tsv(&logs_dir, run_id, &run_tag, &log_name, exit_code);

        let status = if timed_out {
            "TIMEOUT".to_owned()
        } else if exit_code == 0 {
            "OK".to_owned()
        } else {
            format!("EXIT({exit_code})")
        };
        let mut issues = Vec::new();
        if cfg.custom_settings {
            issues.push("custom-settings");
        }
        if profile {
            issues.push("profiled");
        }
        if series_s {
            issues.push("series-s");
        }
        if !is_warm {
            issues.push("cold-cache");
        }
        let compliance = if cfg.strict_4k {
            if safeguards_on {
                "4K OUTPUT TEST (3840x2160 Quality, RT=on, FG=off, Series X, WDDM memory safeguards ON)".to_owned()
            } else {
                "4K OUTPUT TEST (3840x2160 Quality, RT=on, FG=off, Series X, memory safeguards OFF)".to_owned()
            }
        } else if issues.is_empty() {
            "PASS (RT=on, FG=off, Lossless Series X, Warm Cache)".to_owned()
        } else {
            format!("CUSTOM ({})", issues.join(", "))
        };
        let report_pm_csv_path = reports_dir.join(format!("report-run{run_id:03}-pm.csv"));
        let summary = parse_run_log(
            &log_path,
            pm_csv_path.is_file().then_some(pm_csv_path.as_path()),
            frame_csv_path.is_file().then_some(frame_csv_path.as_path()),
            Some(report_pm_csv_path.as_path()),
            run_id,
            spec.label,
            run_tag,
            version.clone(),
            log_name,
            pm_csv_name,
            frame_csv_name,
            saved_shot_name,
            status,
            elapsed_secs,
            compliance,
            cfg.strict_4k,
        );

        let report_pack_path = reports_dir.join(format!("report-run{:03}.md", summary.run_id));
        let _ = fs::write(&report_pack_path, format_report_pack(&summary));
        append_history(&bench_dir, &summary);

        let warn_suffix = if summary.low_draw_windows > 0 {
            " | WARN: draw-drop stretch"
        } else {
            ""
        };
        println!(
            "      Finished Run #{}: {} | {:.1} fps avg ({}) | {:.0}s | Report: {}{warn_suffix}\n",
            summary.run_id,
            summary.status,
            summary.fps_avg,
            summary.scope,
            summary.elapsed_secs,
            report_pack_path.file_name().unwrap_or_default().to_string_lossy()
        );
        summaries.push(summary);

        if idx + 1 < total && cfg.cooldown_secs > 0 {
            println!("      Cooling down {}s before next run...\n", cfg.cooldown_secs);
            thread::sleep(Duration::from_secs(cfg.cooldown_secs));
        }
    }

    let report = format_report(&summaries);
    let report_name = if summaries.len() == 1 {
        format!("bench-run{:03}.md", summaries[0].run_id)
    } else {
        format!(
            "suite-run{:03}-to-{:03}.md",
            summaries.first().map_or(0, |s| s.run_id),
            summaries.last().map_or(0, |s| s.run_id)
        )
    };
    let report_path = reports_dir.join(&report_name);
    fs::write(&report_path, &report)
        .map_err(|e| format!("Failed to write {}: {e}", report_path.display()))?;

    println!("{report}");
    println!("Report written : {}", report_path.display());
    println!("Ledger updated : {}", bench_dir.join("history.jsonl").display());

    if interactive_launch {
        pause_enter();
    }
    Ok(())
}

fn main() {
    let double_clicked = env::args().len() == 1;
    if let Err(msg) = execute() {
        eprintln!("ERROR: {msg}");
        if double_clicked {
            pause_enter();
        }
        std::process::exit(1);
    }
}
