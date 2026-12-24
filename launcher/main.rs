#![windows_subsystem = "windows"]

#[path = "../tools/hw_detect.rs"]
mod hw_detect;
#[path = "../tools/safeguards.rs"]
mod safeguards;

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

fn upsert_ini_key(path: &Path, key: &str, value: &str) {
    let text = fs::read_to_string(path).unwrap_or_default();
    let mut found = false;
    let mut out = Vec::new();
    for line in text.lines() {
        let trimmed = line.trim_start();
        if !trimmed.starts_with(';')
            && !trimmed.starts_with('#')
            && let Some((k, _)) = trimmed.split_once('=')
            && k.trim().eq_ignore_ascii_case(key)
        {
            out.push(format!("{key} = {value}"));
            found = true;
            continue;
        }
        out.push(line.to_owned());
    }
    if !found {
        out.push(format!("{key} = {value}"));
    }
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let _ = fs::write(path, out.join("\r\n") + "\r\n");
}

/// Portable ZIP and source-build parity: on first launch with no `configured = 1`
/// stamp in `runner\options.ini`, detect hardware and write the exact same
/// safe RAM/VRAM/Resolution combo that the installer would apply.
fn ensure_first_run_configured(runner_dir: &Path, data_dir: &Path, hw: &hw_detect::HardwareReport) {
    let opts_path = runner_dir.join("options.ini");
    let opts = parse_options(&opts_path);
    if opt(&opts, "configured", "0") == "1" {
        return;
    }
    let caps = caps_from_hw(hw);
    let ram = safeguards::RamTier::detect(caps.os_ram_mb);
    let vram = safeguards::VramTier::detect(caps.is_uma, caps.dedicated_mb, caps.total_uma_mb);
    let total_uma = if caps.total_uma_mb > 0 { caps.total_uma_mb } else { caps.os_ram_mb };
    let res = safeguards::max_resolution_for(vram, total_uma);
    let plan = safeguards::derive_plan(&caps, ram, vram, res, false);
    let (vendor_opts, vendor_settings) = hw_detect::vendor_and_cpu_overrides(&hw.gpu, hw.cpu_tuning);

    upsert_ini_key(&opts_path, "configured", "1");
    upsert_ini_key(&opts_path, "safeguards", "on");
    upsert_ini_key(&opts_path, "four_k_output_test", "off");
    upsert_ini_key(&opts_path, "ram_tier", ram.key());
    upsert_ini_key(&opts_path, "vram_tier", vram.key());
    upsert_ini_key(&opts_path, "console", plan.console);
    upsert_ini_key(&opts_path, "uma_mode", plan.uma_mode);
    upsert_ini_key(
        &opts_path,
        "card_budget",
        &if plan.card_budget_mb > 0 { plan.card_budget_mb.to_string() } else { "default".to_owned() },
    );
    upsert_ini_key(
        &opts_path,
        "stream_budget",
        &if plan.stream_budget_mb > 0 { plan.stream_budget_mb.to_string() } else { "default".to_owned() },
    );
    upsert_ini_key(
        &opts_path,
        "ram_budget",
        &if plan.ram_budget_mb > 0 { plan.ram_budget_mb.to_string() } else { "default".to_owned() },
    );
    upsert_ini_key(
        &opts_path,
        "kept_mips_mb",
        &if plan.kept_mips_mb > 0 { plan.kept_mips_mb.to_string() } else { "default".to_owned() },
    );
    upsert_ini_key(&opts_path, "alias_share", plan.alias_share);
    upsert_ini_key(&opts_path, "drawn_cap", &plan.drawn_cap.to_string());
    upsert_ini_key(&opts_path, "purge_dxil", plan.purge_dxil);
    for (k, v) in vendor_opts {
        upsert_ini_key(&opts_path, k, v);
    }

    let settings_path = data_dir.join("7952987A").join("settings.ini");
    if !settings_path.is_file() {
        let mut lines = vec![
            "[picture]".to_owned(),
            format!("resolution = {}", plan.resolution.resolution_str()),
            format!("upscaler_mode = {}", plan.upscaler_mode),
            "frame_generation = off".to_owned(),
            format!("texture_detail = {}", match plan.texture_drop { 0 => "full", 1 => "-1", _ => "-2" }),
            "global_illumination_quality = medium".to_owned(),
        ];
        for (k, v) in vendor_settings {
            lines.push(format!("{k} = {v}"));
        }
        if let Some(parent) = settings_path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let _ = fs::write(&settings_path, lines.join("\r\n") + "\r\n");
    }
}

use std::collections::HashMap;
use std::env;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::os::windows::ffi::OsStrExt;
use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::{Command, Stdio};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const EXIT_RELAUNCH: i32 = 75;
const EXIT_BENCHMARK: i32 = 76;
const MB_OK: u32 = 0x0000_0000;
const MB_ICONERROR: u32 = 0x0000_0010;

#[link(name = "user32")]
unsafe extern "system" {
    fn MessageBoxW(hwnd: *mut core::ffi::c_void, text: *const u16, caption: *const u16, flags: u32) -> i32;
}

fn show_error(title: &str, message: &str) {
    let mut t: Vec<u16> = std::ffi::OsStr::new(title).encode_wide().collect();
    t.push(0);
    let mut m: Vec<u16> = std::ffi::OsStr::new(message).encode_wide().collect();
    m.push(0);
    // SAFETY: null-terminated UTF-16 buffers valid for the duration of the call.
    unsafe {
        MessageBoxW(core::ptr::null_mut(), m.as_ptr(), t.as_ptr(), MB_OK | MB_ICONERROR);
    }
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
        .trim();
        if stripped.is_empty() {
            continue;
        }
        if let Some((k, v)) = stripped.split_once('=') {
            opts.insert(k.trim().to_ascii_lowercase(), v.trim().to_ascii_lowercase());
        }
    }
    opts
}

fn opt<'a>(opts: &'a HashMap<String, String>, key: &str, default: &'a str) -> &'a str {
    opts.get(key).map(String::as_str).unwrap_or(default)
}

fn resolve_game_exe(root: &Path, runner_dir: &Path) -> Result<std::path::PathBuf, String> {
    let local = root.join("game").join("game_scarlett_master.exe");
    if local.is_file() {
        return Ok(local);
    }
    if let Ok(env_dir) = env::var("TEQUILA_GAME_DIR") {
        let p = std::path::PathBuf::from(env_dir.trim());
        let candidate = if p.is_file() { p } else { p.join("game_scarlett_master.exe") };
        if candidate.is_file() {
            return Ok(candidate);
        }
    }
    if let Ok(saved) = fs::read_to_string(runner_dir.join("game_dir.txt")) {
        let trimmed = saved.trim().trim_matches('"');
        if !trimmed.is_empty() {
            let p = std::path::PathBuf::from(trimmed);
            let candidate = if p.is_file() { p } else { p.join("game_scarlett_master.exe") };
            if candidate.is_file() {
                return Ok(candidate);
            }
        }
    }
    Err(format!(
        "Game executable not found.\n\nExpected either:\n  {}\nor a valid game folder path saved in:\n  {}\n\nRun GameSetup.exe or TEQUILA-Setup.exe to configure your game folder.",
        local.display(),
        runner_dir.join("game_dir.txt").display()
    ))
}

fn ensure_series_s_gi_safeguard(data_dir: &Path) {
    let settings = data_dir.join("7952987A").join("settings.ini");
    let text = fs::read_to_string(&settings).unwrap_or_else(|_| "[picture]\r\n".to_owned());
    let has_gi = text.lines().any(|line| {
        let t = line.trim_start();
        !t.starts_with(';')
            && !t.starts_with('#')
            && t.split_once('=')
                .is_some_and(|(k, _)| k.trim().eq_ignore_ascii_case("global_illumination_quality"))
    });
    if !has_gi {
        if let Some(parent) = settings.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let updated = format!("{}\r\nglobal_illumination_quality = medium\r\n", text.trim_end());
        let _ = fs::write(&settings, updated);
    }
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

fn build_run_tag(series_s: bool, opts: &HashMap<String, String>, profile: bool) -> String {
    let mut tag = String::from(if series_s { "ss-" } else { "sx-" });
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

fn run() -> Result<(i32, String), String> {
    let mut cli_console: Option<bool> = None;
    let mut cli_profile: Option<bool> = None;
    let mut intro = false;
    let mut cli_benchmark = false;
    for arg in env::args().skip(1) {
        match arg.to_ascii_lowercase().as_str() {
            "--series-s" | "-seriess" | "-s" => cli_console = Some(true),
            "--series-x" | "-seriesx" | "-x" => cli_console = Some(false),
            "--profile" | "-profile" | "-p" => cli_profile = Some(true),
            "--no-profile" | "-no-profile" => cli_profile = Some(false),
            "--intro" | "-intro" | "-i" => intro = true,
            "--benchmark" | "-benchmark" | "-b" => cli_benchmark = true,
            _ => {}
        }
    }

    let exe = env::current_exe().map_err(|e| format!("Failed to resolve launcher path: {e}"))?;
    let root = exe
        .parent()
        .ok_or_else(|| "Failed to resolve workspace root directory".to_owned())?;

    if cli_benchmark {
        let bench_exe = root.join("benchmark.exe");
        if !bench_exe.is_file() {
            return Err(format!("benchmark.exe not found:\n{}", bench_exe.display()));
        }
        Command::new(&bench_exe)
            .arg("--single")
            .arg("--from-launcher")
            .spawn()
            .map_err(|e| format!("Failed to start {}:\n{e}", bench_exe.display()))?;
        return Ok((0, String::new()));
    }

    let runner_dir = root.join("runner");
    let game_exe = resolve_game_exe(root, &runner_dir)?;
    let bin_dir = runner_dir.join("bin");
    let tequila_exe = bin_dir.join("tequila.exe");
    if !tequila_exe.is_file() {
        return Err(format!("TEQUILA runtime binary not found:\n{}", tequila_exe.display()));
    }

    let cache_dir = runner_dir.join("cache");
    let data_dir = runner_dir.join("data");
    let logs_dir = runner_dir.join("logs");
    let options_path = runner_dir.join("options.ini");
    fs::create_dir_all(&cache_dir).map_err(|e| format!("Failed to create cache dir: {e}"))?;
    fs::create_dir_all(&data_dir).map_err(|e| format!("Failed to create data dir: {e}"))?;
    fs::create_dir_all(&logs_dir).map_err(|e| format!("Failed to create logs dir: {e}"))?;

    let hw = hw_detect::detect_hardware();
    ensure_first_run_configured(&runner_dir, &data_dir, &hw);

    loop {
        let opts = parse_options(&options_path);
        let safeguards_on = !matches!(opt(&opts, "safeguards", "on"), "0" | "off" | "false" | "disabled");
        let four_k_test = matches!(opt(&opts, "four_k_output_test", "off"), "1" | "on" | "true");
        let caps = caps_from_hw(&hw);
        let card_budget_mb = opt(&opts, "card_budget", "default")
            .parse::<u64>()
            .ok()
            .filter(|&mb| mb > 0);
        let stream_budget_mb = opt(&opts, "stream_budget", "default")
            .parse::<u64>()
            .ok()
            .filter(|&mb| mb > 0);
        let mut series_s = match cli_console {
            Some(v) => v,
            None => match opt(&opts, "console", "default") {
                "series-s" | "seriess" | "s" => true,
                "series-x" | "seriesx" | "x" => false,
                _ => card_budget_mb.is_some_and(|mb| mb <= 6_500) || hw.prefer_series_s(),
            },
        };
        let clamp = safeguards::clamp_runtime_request(
            &caps,
            safeguards_on,
            four_k_test,
            safeguards::RuntimeRequest {
                console_series_s: series_s,
                resolution: None,
                card_budget_mb,
                stream_budget_mb,
                kept_mips_mb: None,
            },
        );
        series_s = clamp.console_series_s;
        if series_s {
            ensure_series_s_gi_safeguard(&data_dir);
        }

        let profile = cli_profile
            .unwrap_or_else(|| matches!(opt(&opts, "profile", "off"), "on" | "1" | "true"));
        let run_id = allocate_run_id(root, &logs_dir);
        let run_tag = build_run_tag(series_s, &opts, profile);
        let log_name = format!("run{run_id:03}-{run_tag}.log");
        let log_path = logs_dir.join(&log_name);
        let err_path = logs_dir.join(format!("{log_name}.err"));
        let _ = fs::write(logs_dir.join("latest.txt"), format!("{log_name}\r\n"));

        let stdout_file = File::create(&log_path)
            .map_err(|e| format!("Failed to open {} for writing: {e}", log_path.display()))?;
        let stderr_file = File::create(&err_path)
            .map_err(|e| format!("Failed to open {} for writing: {e}", err_path.display()))?;

        let mut cmd = Command::new(&tequila_exe);
        cmd.current_dir(&runner_dir);
        cmd.creation_flags(CREATE_NO_WINDOW);
        cmd.stdout(Stdio::from(stdout_file));
        cmd.stderr(Stdio::from(stderr_file));

        // Clear inherited TEQUILA_* variables so options.ini and launcher defaults control the run.
        for (k, _) in env::vars() {
            if k.to_ascii_uppercase().starts_with("TEQUILA_") {
                cmd.env_remove(k);
            }
        }

        // Run metadata & launcher-managed restart contract.
        cmd.env("TEQUILA_RUN_ID", run_id.to_string());
        cmd.env("TEQUILA_RUN_TAG", &run_tag);
        cmd.env("TEQUILA_RUN_LOG", &log_name);
        cmd.env("TEQUILA_OPTIONS_INI", &options_path);
        cmd.env("TEQUILA_LAUNCHER_MANAGED", "1");
        cmd.env("TEQUILA_SAFEGUARDS", if safeguards_on { "on" } else { "off" });
        if four_k_test {
            cmd.env("TEQUILA_4K_OUTPUT_TEST", "1");
        }

        // Core containment & Strix Halo v3.1 runtime flags.
    cmd.env("TEQUILA_CACHE_DIR", &cache_dir);
    cmd.env("TEQUILA_DATA_DIR", &data_dir);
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
    match opt(&opts, "alias_share", "default") {
        "on" | "1" | "true" => {
            cmd.env("TEQUILA_ALIAS_SHARE", "1");
        }
        "off" | "0" | "false" => {
            cmd.env("TEQUILA_ALIAS_SHARE", "0");
        }
        _ => {}
    }
    match opt(&opts, "uma_mode", "default") {
        "on" | "1" | "true" | "auto" => {
            cmd.env("TEQUILA_UMA_MODE", "1");
        }
        "off" | "0" | "false" => {
            cmd.env("TEQUILA_UMA_MODE", "0");
        }
        _ => {}
    }
    match opt(&opts, "purge_dxil", "default") {
        "on" | "1" | "true" => {
            cmd.env("TEQUILA_PURGE_DXIL", "1");
        }
        "off" | "0" | "false" => {
            cmd.env("TEQUILA_PURGE_DXIL", "0");
        }
        _ => {}
    }
    match opt(&opts, "large_pages", "default") {
        "on" | "1" | "true" => {
            cmd.env("MIMALLOC_ALLOW_LARGE_OS_PAGES", "1");
        }
        "off" | "0" | "false" => {}
        _ => {
            if caps.os_ram_mb >= 28 * 1024 {
                cmd.env("MIMALLOC_ALLOW_LARGE_OS_PAGES", "1");
            }
        }
    }
    let tex_filter = opt(&opts, "texture_filtering", "default");
    if matches!(tex_filter, "16x" | "16x-sharp") {
        cmd.env("TEQUILA_TEXTURE_FILTERING", tex_filter);
    }
    // Modern KB+M defaults (live auto-switch with gamepad + F10 Controls right-stick bindings).
    cmd.env("TEQUILA_MOUSE_CAMERA", "direct");
    cmd.env("TEQUILA_KEYBOARD_DRIVING", "1");
    cmd.env("TEQUILA_VEHICLE_AUTO_CENTER", "0");

    if opt(&opts, "shader_replace", "on") == "off" {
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

    // Apply options.ini overrides.
    let set_if_not_default = |cmd: &mut Command, key: &str, env_name: &str, default: &str| {
        let v = opt(&opts, key, default);
        if v != "default" {
            cmd.env(env_name, v);
        }
    };
    set_if_not_default(&mut cmd, "frame_rate", "TEQUILA_FRAME_RATE", "default");
    set_if_not_default(&mut cmd, "wave_lanes", "TEQUILA_HOST_MAX_WAVE", "default");
    set_if_not_default(&mut cmd, "fsr_version", "TEQUILA_FSR_VERSION", hw.default_fsr_version());
    set_if_not_default(&mut cmd, "fsr_fg_version", "TEQUILA_FSR_FG_VERSION", hw.default_fsr_fg_version());
    set_if_not_default(&mut cmd, "xess_fg", "TEQUILA_XESS_FG", "off");
    set_if_not_default(&mut cmd, "kept_mips_mb", "TEQUILA_KEPT_MIPS_MB", "default");
    set_if_not_default(&mut cmd, "ram_budget", "TEQUILA_RAM_BUDGET_MB", "default");
    set_if_not_default(&mut cmd, "drawn_cap", "TEQUILA_DRAWN_CAP", "default");
    set_if_not_default(&mut cmd, "compile_threads", "TEQUILA_PRELOAD_THREADS", "default");
    set_if_not_default(&mut cmd, "heap_nonuniform", "TEQUILA_HEAP_NONUNIFORM", "default");
    set_if_not_default(&mut cmd, "amd_leave_out", "TEQUILA_AMD_LEAVE_OUT", "default");
    set_if_not_default(&mut cmd, "amd_fast_lower", "TEQUILA_AMD_FAST_LOWER", "default");
    set_if_not_default(&mut cmd, "amd_fast_fp", "TEQUILA_AMD_FAST_FP", "default");
    set_if_not_default(&mut cmd, "panel_corner", "TEQUILA_PANEL_CORNER", "default");
    set_if_not_default(&mut cmd, "panel_opacity", "TEQUILA_PANEL_OPACITY", "default");
    set_if_not_default(&mut cmd, "audio_gain", "TEQUILA_DSP_GAIN", "default");
    // Recording threads (`TEQUILA_SUBRENDER_WORKERS`): default (8, the title's async
    // compute switched off for the track slots), or 5 to keep the title's own 5
    // threads with its async compute queue on (experimental), or 6..8.
    set_if_not_default(&mut cmd, "recording_threads", "TEQUILA_SUBRENDER_WORKERS", "default");
    match opt(&opts, "ace_compute", "default") {
        "off" | "0" => {
            cmd.env("TEQUILA_OPT_ACE_COMPUTE", "0");
        }
        "on" | "1" => {
            cmd.env("TEQUILA_OPT_ACE_COMPUTE", "1");
        }
        _ => {}
    }
    match opt(&opts, "fence_wait", "default") {
        "off" | "0" => {
            cmd.env("TEQUILA_OPT_FENCE_WAIT", "0");
        }
        "on" | "1" => {
            cmd.env("TEQUILA_OPT_FENCE_WAIT", "1");
        }
        _ => {}
    }
    match opt(&opts, "gpu_pacer", "default") {
        "off" | "0" => {
            cmd.env("TEQUILA_OPT_GPU_PACER", "0");
        }
        "on" | "1" => {
            cmd.env("TEQUILA_OPT_GPU_PACER", "1");
        }
        _ => {}
    }
    let late_most = opt(&opts, "late_most", "default");
    if late_most != "default" && late_most.parse::<usize>().is_ok_and(|n| n >= 64) {
        cmd.env("TEQUILA_LATE_MOST", late_most);
    }
    match opt(&opts, "pace_present", "default") {
        "off" | "0" => {
            cmd.env("TEQUILA_OPT_PACE_PRESENT", "0");
        }
        "on" | "1" => {
            cmd.env("TEQUILA_OPT_PACE_PRESENT", "1");
        }
        _ => {}
    }
    match opt(&opts, "tlas_fast_build", "off") {
        "off" | "0" => {
            cmd.env("TEQUILA_OPT_TLAS_FAST_BUILD", "0");
        }
        "on" | "1" => {
            cmd.env("TEQUILA_OPT_TLAS_FAST_BUILD", "1");
        }
        _ => {}
    }

    match opt(&opts, "controls", "default") {
        "mnk" => {
            cmd.env("TEQUILA_CONTROLS", "mnk");
        }
        "pad" => {
            cmd.env("TEQUILA_CONTROLS", "pad");
        }
        "auto" => {
            cmd.env("TEQUILA_CONTROLS", "auto");
        }
        _ => {}
    }
    match opt(&opts, "mouse_camera", "default") {
        "stick" => {
            cmd.env("TEQUILA_MOUSE_CAMERA", "stick");
        }
        "direct" => {
            cmd.env("TEQUILA_MOUSE_CAMERA", "direct");
        }
        _ => {}
    }
    match opt(&opts, "keyboard_driving", "default") {
        "off" | "0" => {
            cmd.env("TEQUILA_KEYBOARD_DRIVING", "0");
        }
        "on" | "1" => {
            cmd.env("TEQUILA_KEYBOARD_DRIVING", "1");
        }
        _ => {}
    }
    match opt(&opts, "vehicle_auto_center", "default") {
        "on" | "1" => {
            cmd.env("TEQUILA_VEHICLE_AUTO_CENTER", "1");
        }
        "off" | "0" => {
            cmd.env("TEQUILA_VEHICLE_AUTO_CENTER", "0");
        }
        _ => {}
    }
    if opt(&opts, "uma_zerocopy", "off") == "on" {
        cmd.env("TEQUILA_UMA_ZEROCOPY", "1");
    }
    if opt(&opts, "gpu_debug", "off") == "on" {
        cmd.env("TEQUILA_D3D12_DRED", "1");
    }
    let pipeline_wait = opt(&opts, "pipeline_wait", "4");
    if pipeline_wait != "full" {
        cmd.env("TEQUILA_PIPELINE_WAIT_MS", pipeline_wait);
    }
    let cpu_cores = opt(&opts, "cpu_cores", "fast");
    if cpu_cores != "fast" {
        cmd.env("TEQUILA_CORES", cpu_cores);
    }
    let leave_out = opt(&opts, "leave_out", "none");
    if leave_out != "none" {
        cmd.env("TEQUILA_LEAVE_OUT", leave_out);
    }
    if opt(&opts, "fg_hudless", "on") == "off" {
        cmd.env("TEQUILA_FG_HUDLESS", "0");
    }
    if opt(&opts, "mesh_counts", "default") == "exact" {
        cmd.env("TEQUILA_MESH_COUNTS", "exact");
    }
    match opt(&opts, "no_live_quads", "default") {
        "off" => {
            cmd.env("TEQUILA_NO_LIVE_QUADS", "0");
        }
        "default" => {}
        other => {
            cmd.env("TEQUILA_NO_LIVE_QUADS", other);
        }
    }
    if opt(&opts, "defer_discards", "off") == "on" {
        cmd.env("TEQUILA_DEFER_DISCARDS", "1");
    }
    if opt(&opts, "pipeline_hold", "all") == "drawn" {
        cmd.env("TEQUILA_PIPELINE_HOLD", "drawn");
    }
    if opt(&opts, "fg_proxy", "off") == "on" {
        cmd.env("TEQUILA_FSR_FG_PROXY", "1");
    }
    if opt(&opts, "game_taa", "auto") == "keep" {
        cmd.env("TEQUILA_KEEP_GAME_TAA", "1");
    }
    if opt(&opts, "bindings_only", "off") == "on" {
        cmd.env("TEQUILA_BINDINGS_ONLY", "1");
    }
    let prompts = opt(&opts, "prompts", "auto");
    if prompts != "auto" {
        cmd.env("TEQUILA_PROMPTS", prompts);
    }
    match opt(&opts, "antilag2", "off") {
        "on" => {
            cmd.env("TEQUILA_ANTILAG2", "1");
        }
        "off" => {
            cmd.env("TEQUILA_ANTILAG2", "0");
        }
        _ => {}
    }
    match opt(&opts, "heap_first_lane", "default") {
        "on" => {
            cmd.env("TEQUILA_HEAP_FIRST_LANE", "1");
        }
        "off" => {
            cmd.env("TEQUILA_HEAP_FIRST_LANE", "0");
        }
        _ => {}
    }
    if opt(&opts, "audio_reverb", "on") == "off" {
        cmd.env("TEQUILA_DSP_CONVOLVE", "0");
    }
    if opt(&opts, "byte_views", "default") == "off" {
        cmd.env("TEQUILA_BYTE_VIEWS", "0");
    }

    // Build tequila.exe command-line arguments.
    cmd.arg("run").arg(&game_exe).arg("--execute");
    if series_s {
        cmd.arg("--console").arg("series-s");
    }
    if let Some(sb) = clamp.stream_budget_mb {
        cmd.arg("--stream-budget").arg(sb.to_string());
    }
    if let Some(cb) = clamp.card_budget_mb {
        cmd.arg("--card-budget").arg(cb.to_string());
    }
    cmd.arg("--");
    if !intro {
        cmd.arg("-skipToIIS");
    }

    let status = cmd
        .status()
        .map_err(|e| format!("Failed to start {}:\n{e}", tequila_exe.display()))?;

    // Merge stderr into the run logfile cleanly on exit, mirror to play.log, and record in runs.tsv.
    if let Ok(mut err_file) = File::open(&err_path)
        && let Ok(mut out_file) = OpenOptions::new().append(true).open(&log_path)
    {
        let _ = io::copy(&mut err_file, &mut out_file);
        let _ = out_file.flush();
    }
    let _ = fs::remove_file(&err_path);
    let _ = fs::copy(&log_path, logs_dir.join("play.log"));

    let code = status.code().unwrap_or(1);
    append_runs_tsv(&logs_dir, run_id, &run_tag, &log_name, code);

    if code == EXIT_RELAUNCH {
        // Reload options.ini on the next iteration so F9 menu toggles take effect.
        cli_profile = None;
        continue;
    }

    if code == EXIT_BENCHMARK {
        let bench_exe = root.join("benchmark.exe");
        if !bench_exe.is_file() {
            return Err(format!("benchmark.exe not found:\n{}", bench_exe.display()));
        }
        Command::new(&bench_exe)
            .arg("--single")
            .arg("--from-launcher")
            .spawn()
            .map_err(|e| format!("Failed to start {}:\n{e}", bench_exe.display()))?;
        return Ok((0, log_name));
    }

    return Ok((code, log_name));
    }
}

fn main() {
    match run() {
        Ok((0, _)) => {}
        Ok((code, log_name)) => {
            show_error(
                "TEQUILA Launcher",
                &format!(
                    "The game exited unexpectedly (exit code {code}).\n\nCheck runner\\logs\\{log_name} for details."
                ),
            );
            std::process::exit(code);
        }
        Err(msg) => {
            show_error("TEQUILA Launcher", &msg);
            std::process::exit(1);
        }
    }
}
