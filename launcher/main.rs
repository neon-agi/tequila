#![windows_subsystem = "windows"]

use std::collections::HashMap;
use std::env;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::os::windows::ffi::OsStrExt;
use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::{Command, Stdio};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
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
        "Game executable not found.\n\nExpected either:\n  {}\nor a valid game folder path saved in:\n  {}\n\nRun TEQUILA-Setup.exe to configure your game folder.",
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

fn run() -> Result<i32, String> {
    let mut series_s = false;
    let mut profile = false;
    let mut intro = false;
    for arg in env::args().skip(1) {
        match arg.to_ascii_lowercase().as_str() {
            "--series-s" | "-seriess" | "-s" => series_s = true,
            "--profile" | "-profile" | "-p" => profile = true,
            "--intro" | "-intro" | "-i" => intro = true,
            _ => {}
        }
    }

    let exe = env::current_exe().map_err(|e| format!("Failed to resolve launcher path: {e}"))?;
    let root = exe
        .parent()
        .ok_or_else(|| "Failed to resolve workspace root directory".to_owned())?;

    let runner_dir = root.join("runner");
    let game_exe = resolve_game_exe(root, &runner_dir)?;
    let bin_dir = runner_dir.join("bin");
    let larp_exe = bin_dir.join("larp.exe");
    if !larp_exe.is_file() {
        return Err(format!("TEQUILA runtime binary not found:\n{}", larp_exe.display()));
    }

    let cache_dir = runner_dir.join("cache");
    let data_dir = runner_dir.join("data");
    let logs_dir = runner_dir.join("logs");
    fs::create_dir_all(&cache_dir).map_err(|e| format!("Failed to create cache dir: {e}"))?;
    fs::create_dir_all(&data_dir).map_err(|e| format!("Failed to create data dir: {e}"))?;
    fs::create_dir_all(&logs_dir).map_err(|e| format!("Failed to create logs dir: {e}"))?;

    if series_s {
        ensure_series_s_gi_safeguard(&data_dir);
    }

    let opts = parse_options(&runner_dir.join("options.ini"));

    let log_path = logs_dir.join("play.log");
    let err_path = logs_dir.join("play.log.err");
    let stdout_file =
        File::create(&log_path).map_err(|e| format!("Failed to open {} for writing: {e}", log_path.display()))?;
    let stderr_file =
        File::create(&err_path).map_err(|e| format!("Failed to open {} for writing: {e}", err_path.display()))?;

    let mut cmd = Command::new(&larp_exe);
    cmd.current_dir(&runner_dir);
    cmd.creation_flags(CREATE_NO_WINDOW);
    cmd.stdout(Stdio::from(stdout_file));
    cmd.stderr(Stdio::from(stderr_file));

    // Clear inherited LARP_* variables so options.ini and launcher defaults control the run.
    for (k, _) in env::vars() {
        if k.to_ascii_uppercase().starts_with("LARP_") {
            cmd.env_remove(k);
        }
    }

    // Core containment & Strix Halo v3.1 runtime flags.
    cmd.env("LARP_CACHE_DIR", &cache_dir);
    cmd.env("LARP_DATA_DIR", &data_dir);
    cmd.env("LARP_CONTROLS_INI", runner_dir.join("controls.ini"));
    cmd.env("LARP_FSR_PATH", bin_dir.join("fsr"));
    cmd.env("LARP_DISPLAY_MODE", "borderless");
    cmd.env("LARP_BORDERLESS_EXACT", "1");
    cmd.env("LARP_PACK_COPIES", "1");
    cmd.env("LARP_ALIAS_SHARE", "0");
    cmd.env("LARP_DESCRIPTOR_STRIPES", "1");
    cmd.env("LARP_COPY_MEMO", "1");
    cmd.env("LARP_TEXTURE_AT_CACHE", "1");
    // Modern KB+M defaults (live auto-switch with gamepad + F10 Controls right-stick bindings).
    cmd.env("LARP_MOUSE_CAMERA", "direct");
    cmd.env("LARP_KEYBOARD_DRIVING", "1");
    cmd.env("LARP_VEHICLE_AUTO_CENTER", "0");

    if opt(&opts, "shader_replace", "on") == "off" {
        let none_dir = bin_dir.join("shader-replace-none");
        let _ = fs::create_dir_all(&none_dir);
        cmd.env("LARP_SHADER_REPLACE", none_dir);
    } else {
        let sr_dir = bin_dir.join("shader-replace");
        if sr_dir.is_dir() {
            cmd.env("LARP_SHADER_REPLACE", sr_dir);
        }
    }

    if profile {
        cmd.env("LARP_CARD_TIMES", "1");
    }

    // Apply options.ini overrides.
    let set_if_not_default = |cmd: &mut Command, key: &str, env_name: &str, default: &str| {
        let v = opt(&opts, key, default);
        if v != "default" {
            cmd.env(env_name, v);
        }
    };
    set_if_not_default(&mut cmd, "frame_rate", "LARP_FRAME_RATE", "default");
    set_if_not_default(&mut cmd, "wave_lanes", "LARP_HOST_MAX_WAVE", "default");
    set_if_not_default(&mut cmd, "fsr_version", "LARP_FSR_VERSION", "3.1.6");
    set_if_not_default(&mut cmd, "fsr_fg_version", "LARP_FSR_FG_VERSION", "3.1");
    set_if_not_default(&mut cmd, "kept_mips_mb", "LARP_KEPT_MIPS_MB", "512");
    set_if_not_default(&mut cmd, "compile_threads", "LARP_PRELOAD_THREADS", "16");
    set_if_not_default(&mut cmd, "heap_nonuniform", "LARP_HEAP_NONUNIFORM", "default");
    set_if_not_default(&mut cmd, "amd_leave_out", "LARP_AMD_LEAVE_OUT", "default");
    set_if_not_default(&mut cmd, "amd_fast_lower", "LARP_AMD_FAST_LOWER", "default");
    set_if_not_default(&mut cmd, "audio_gain", "LARP_DSP_GAIN", "default");

    match opt(&opts, "controls", "default") {
        "mnk" => {
            cmd.env("LARP_CONTROLS", "mnk");
        }
        "pad" => {
            cmd.env("LARP_CONTROLS", "pad");
        }
        "auto" => {
            cmd.env("LARP_CONTROLS", "auto");
        }
        _ => match opt(&opts, "darner_mouse", "default") {
            "on" => {
                cmd.env("LARP_CONTROLS", "mnk");
            }
            "off" => {
                cmd.env("LARP_CONTROLS", "pad");
            }
            _ => {}
        },
    }
    match opt(&opts, "mouse_camera", "default") {
        "stick" => {
            cmd.env("LARP_MOUSE_CAMERA", "stick");
        }
        "direct" => {
            cmd.env("LARP_MOUSE_CAMERA", "direct");
        }
        _ => {}
    }
    match opt(&opts, "keyboard_driving", "default") {
        "off" | "0" => {
            cmd.env("LARP_KEYBOARD_DRIVING", "0");
        }
        "on" | "1" => {
            cmd.env("LARP_KEYBOARD_DRIVING", "1");
        }
        _ => {}
    }
    match opt(&opts, "vehicle_auto_center", "default") {
        "on" | "1" => {
            cmd.env("LARP_VEHICLE_AUTO_CENTER", "1");
        }
        "off" | "0" => {
            cmd.env("LARP_VEHICLE_AUTO_CENTER", "0");
        }
        _ => {}
    }
    if opt(&opts, "uma_zerocopy", "off") == "on" {
        cmd.env("LARP_UMA_ZEROCOPY", "1");
    }
    if opt(&opts, "gpu_debug", "off") == "on" {
        cmd.env("LARP_D3D12_DRED", "1");
    }
    let pipeline_wait = opt(&opts, "pipeline_wait", "4");
    if pipeline_wait != "full" {
        cmd.env("LARP_PIPELINE_WAIT_MS", pipeline_wait);
    }
    let cpu_cores = opt(&opts, "cpu_cores", "fast");
    if cpu_cores != "fast" {
        cmd.env("LARP_CORES", cpu_cores);
    }
    let leave_out = opt(&opts, "leave_out", "none");
    if leave_out != "none" {
        cmd.env("LARP_LEAVE_OUT", leave_out);
    }
    if opt(&opts, "fg_hudless", "on") == "off" {
        cmd.env("LARP_FG_HUDLESS", "0");
    }
    if opt(&opts, "mesh_counts", "default") == "exact" {
        cmd.env("LARP_MESH_COUNTS", "exact");
    }
    match opt(&opts, "no_live_quads", "default") {
        "off" => {
            cmd.env("LARP_NO_LIVE_QUADS", "0");
        }
        "default" => {}
        other => {
            cmd.env("LARP_NO_LIVE_QUADS", other);
        }
    }
    if opt(&opts, "defer_discards", "off") == "on" {
        cmd.env("LARP_DEFER_DISCARDS", "1");
    }
    if opt(&opts, "pipeline_hold", "all") == "drawn" {
        cmd.env("LARP_PIPELINE_HOLD", "drawn");
    }
    if opt(&opts, "fg_proxy", "off") == "on" {
        cmd.env("LARP_FSR_FG_PROXY", "1");
    }
    if opt(&opts, "game_taa", "auto") == "keep" {
        cmd.env("LARP_KEEP_GAME_TAA", "1");
    }
    if opt(&opts, "bindings_only", "off") == "on" {
        cmd.env("LARP_BINDINGS_ONLY", "1");
    }
    let prompts = opt(&opts, "prompts", "auto");
    if prompts != "auto" {
        cmd.env("LARP_PROMPTS", prompts);
    }
    match opt(&opts, "antilag2", "off") {
        "on" => {
            cmd.env("LARP_ANTILAG2", "1");
        }
        "off" => {
            cmd.env("LARP_ANTILAG2", "0");
        }
        _ => {}
    }
    match opt(&opts, "heap_first_lane", "default") {
        "on" => {
            cmd.env("LARP_HEAP_FIRST_LANE", "1");
        }
        "off" => {
            cmd.env("LARP_HEAP_FIRST_LANE", "0");
        }
        _ => {}
    }
    if opt(&opts, "audio_reverb", "on") == "off" {
        cmd.env("LARP_DSP_CONVOLVE", "0");
    }
    if opt(&opts, "byte_views", "default") == "off" {
        cmd.env("LARP_BYTE_VIEWS", "0");
    }

    // Build larp.exe command-line arguments.
    cmd.arg("run").arg(&game_exe).arg("--execute");
    if series_s {
        cmd.arg("--console").arg("series-s");
    }
    let stream_budget = opt(&opts, "stream_budget", "5000");
    if stream_budget != "default" {
        cmd.arg("--stream-budget").arg(stream_budget);
    }
    cmd.arg("--");
    if !intro {
        cmd.arg("-skipToIIS");
    }

    let status = cmd
        .status()
        .map_err(|e| format!("Failed to start {}:\n{e}", larp_exe.display()))?;

    // Merge stderr into play.log cleanly on exit.
    if let Ok(mut err_file) = File::open(&err_path)
        && let Ok(mut out_file) = OpenOptions::new().append(true).open(&log_path)
    {
        let _ = io::copy(&mut err_file, &mut out_file);
        let _ = out_file.flush();
    }
    let _ = fs::remove_file(&err_path);

    Ok(status.code().unwrap_or(1))
}

fn main() {
    match run() {
        Ok(0) => {}
        Ok(code) => {
            show_error(
                "TEQUILA Launcher",
                &format!(
                    "The game exited unexpectedly (exit code {code}).\n\nCheck runner\\logs\\play.log for details."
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
