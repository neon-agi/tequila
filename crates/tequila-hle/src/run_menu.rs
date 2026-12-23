//! Interactive F9 Run & Benchmark Menu (`Place::Middle` overlay).
//!
//! Provides live HUD controls (Perf HUD mode/corner), benchmark log markers,
//! next-run `options.ini` toggles (`profile`, `recording_threads`, `ace_compute`,
//! `fence_wait`, `gpu_debug`), and a confirmed Restart that hands off to
//! `launch.exe` via `EXIT_RELAUNCH` (75) so the next launch automatically
//! reloads `options.ini`, increments the run number, and writes a new logfile.

use std::io::Write;
use std::path::Path;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use tequila_gpu::overlay::{self, Band, Panel, Row, Span, Tone};
use tequila_gpu::overlay::perf::Size as HudSize;
use tequila_gpu::{presentmon, run_info};

use crate::settings::{BACK, CONFIRM, DOWN, LEFT, RIGHT, Swallow, UP};

/// Action bit for toggling the F9 Run Menu (bound to `VK_F9 = 0x78`).
pub const TOGGLE_RUN_MENU: u32 = 0x1000;

const DIRECTIONS: u32 = UP | DOWN | LEFT | RIGHT;
const REPEAT_AFTER: Duration = Duration::from_millis(350);
const REPEAT_EVERY: Duration = Duration::from_millis(90);

const COLUMNS: u16 = 60;
const LABEL_AT: u16 = 2;
const VALUE_AT: u16 = 30;
const WHEN_AT: u16 = 52;

const ITEM_COUNT: usize = 11;
const ROW_HUD_MODE: usize = 0;
const ROW_HUD_CORNER: usize = 1;
const ROW_MARKER: usize = 2;
const ROW_PM_CSV: usize = 3;
const ROW_PROFILE: usize = 4;
const ROW_QUEUE: usize = 5;
const ROW_ACE: usize = 6;
const ROW_FENCE_WAIT: usize = 7;
const ROW_GPU_DEBUG: usize = 8;
const ROW_RESTART: usize = 9;
const ROW_BENCHMARK: usize = 10;

const HUD_CORNERS: &[(&str, &str)] = &[
    ("top-left", "top-left"),
    ("top-center", "top-center"),
    ("top-right", "top-right"),
    ("left-center", "left-center"),
    ("right-center", "right-center"),
    ("bottom-left", "bottom-left"),
    ("bottom-center", "bottom-center"),
    ("bottom-right", "bottom-right"),
];

const PROFILE_CHOICES: &[(&str, &str)] = &[("off", "off"), ("on", "on")];

const QUEUE_CHOICES: &[(&str, &str)] = &[
    ("default", "default (8T-SQ)"),
    ("5", "5 (5T + ACE)"),
    ("6", "6 threads"),
    ("7", "7 threads"),
    ("8", "8 threads"),
];

const ACE_CHOICES: &[(&str, &str)] = &[
    ("default", "default (on)"),
    ("on", "on"),
    ("off", "off (Direct2)"),
];

const FENCE_WAIT_CHOICES: &[(&str, &str)] = &[
    ("default", "default (on)"),
    ("on", "on"),
    ("off", "off (spin)"),
];

const GPU_DEBUG_CHOICES: &[(&str, &str)] = &[("off", "off"), ("on", "on")];

#[derive(Clone, Debug)]
struct IniDraft {
    profile: String,
    recording_threads: String,
    ace_compute: String,
    fence_wait: String,
    gpu_debug: String,
}

impl Default for IniDraft {
    fn default() -> Self {
        Self {
            profile: "off".to_owned(),
            recording_threads: "default".to_owned(),
            ace_compute: "default".to_owned(),
            fence_wait: "default".to_owned(),
            gpu_debug: "off".to_owned(),
        }
    }
}

struct RunMenu {
    open: bool,
    cursor: usize,
    held: u32,
    repeat: Option<(u32, Instant)>,
    swallow: Option<Swallow>,
    last_pad_buttons: u32,
    last_vks: Vec<u8>,
    note: Option<String>,
    restart_armed: bool,
    bench_armed: bool,
    dirty_restart: bool,
    draft: IniDraft,
}

impl Default for RunMenu {
    fn default() -> Self {
        Self {
            open: false,
            cursor: 0,
            held: 0,
            repeat: None,
            swallow: None,
            last_pad_buttons: 0,
            last_vks: Vec::new(),
            note: None,
            restart_armed: false,
            bench_armed: false,
            dirty_restart: false,
            draft: IniDraft::default(),
        }
    }
}

static STATE: Mutex<Option<RunMenu>> = Mutex::new(None);
static OPEN: AtomicBool = AtomicBool::new(false);

fn state() -> std::sync::MutexGuard<'static, Option<RunMenu>> {
    STATE.lock().unwrap_or_else(|e| e.into_inner())
}

/// Whether the F9 Run Menu is currently shown.
pub fn is_open() -> bool {
    OPEN.load(Ordering::Acquire)
}

/// Closes the F9 Run Menu if open (e.g. when F10 opens).
pub fn close() {
    let mut guard = state();
    let Some(m) = guard.as_mut() else {
        return;
    };
    if !m.open {
        return;
    }
    m.open = false;
    m.repeat = None;
    m.restart_armed = false;
    m.bench_armed = false;
    m.note = None;
    m.swallow = None;
    OPEN.store(false, Ordering::Release);
    overlay::hide();
}

fn close_with_swallow(m: &mut RunMenu, now: Instant) {
    m.open = false;
    m.repeat = None;
    m.restart_armed = false;
    m.bench_armed = false;
    m.note = None;
    OPEN.store(false, Ordering::Release);
    m.swallow = Some(Swallow::start(
        m.held,
        m.last_pad_buttons,
        &m.last_vks,
        now,
    ));
    overlay::hide();
}

/// Reads the value of `key` from an INI document, ignoring comments (`;`/`#`) and blanks.
pub fn read_ini_value(text: &str, key: &str) -> Option<String> {
    let mut found = None;
    for line in text.lines() {
        let stripped = match line.find([';', '#']) {
            Some(i) => &line[..i],
            None => line,
        }
        .trim()
        .trim_start_matches('\u{FEFF}');
        if stripped.is_empty() {
            continue;
        }
        if let Some((k, v)) = stripped.split_once('=')
            && k.trim().eq_ignore_ascii_case(key)
        {
            found = Some(v.trim().to_ascii_lowercase());
        }
    }
    found
}

/// Updates `key = value` in place (preserving comments, blank lines, and CRLF) or appends it.
pub fn update_ini_text(text: &str, key: &str, value: &str) -> String {
    let eol = if text.contains("\r\n") || text.is_empty() {
        "\r\n"
    } else {
        "\n"
    };
    let mut out = String::with_capacity(text.len() + key.len() + value.len() + 8);
    let mut found = false;
    let mut saw_any = false;
    let mut ends_with_newline = false;
    for chunk in text.split_inclusive('\n') {
        saw_any = true;
        ends_with_newline = chunk.ends_with('\n');
        let (body, line_eol) = if let Some(b) = chunk.strip_suffix("\r\n") {
            (b, "\r\n")
        } else if let Some(b) = chunk.strip_suffix('\n') {
            (b, "\n")
        } else {
            (chunk, "")
        };
        let stripped = match body.find([';', '#']) {
            Some(i) => &body[..i],
            None => body,
        }
        .trim_start();
        let matches = stripped
            .split_once('=')
            .is_some_and(|(k, _)| k.trim().trim_start_matches('\u{FEFF}').eq_ignore_ascii_case(key));
        if matches {
            let bom = if body.starts_with('\u{FEFF}') { "\u{FEFF}" } else { "" };
            out.push_str(bom);
            out.push_str(key);
            out.push_str(" = ");
            out.push_str(value);
            out.push_str(line_eol);
            found = true;
        } else {
            out.push_str(chunk);
        }
    }
    if !found {
        if saw_any && !ends_with_newline {
            out.push_str(eol);
        }
        out.push_str(key);
        out.push_str(" = ");
        out.push_str(value);
        out.push_str(eol);
    }
    out
}

fn load_draft(path: Option<&Path>) -> IniDraft {
    let mut draft = IniDraft::default();
    let Some(path) = path else {
        return draft;
    };
    let Ok(text) = std::fs::read_to_string(path) else {
        return draft;
    };
    if let Some(v) = read_ini_value(&text, "profile") {
        draft.profile = match v.as_str() {
            "1" | "on" | "true" => "on".to_owned(),
            _ => "off".to_owned(),
        };
    }
    if let Some(v) = read_ini_value(&text, "recording_threads") {
        draft.recording_threads = v;
    }
    if let Some(v) = read_ini_value(&text, "ace_compute") {
        draft.ace_compute = match v.as_str() {
            "1" | "on" => "on".to_owned(),
            "0" | "off" => "off".to_owned(),
            _ => "default".to_owned(),
        };
    }
    if let Some(v) = read_ini_value(&text, "fence_wait") {
        draft.fence_wait = match v.as_str() {
            "1" | "on" => "on".to_owned(),
            "0" | "off" => "off".to_owned(),
            _ => "default".to_owned(),
        };
    }
    if let Some(v) = read_ini_value(&text, "gpu_debug") {
        draft.gpu_debug = match v.as_str() {
            "1" | "on" | "true" => "on".to_owned(),
            _ => "off".to_owned(),
        };
    }
    draft
}

fn write_ini_key(path: &Path, key: &str, value: &str) -> std::io::Result<()> {
    let existing = match std::fs::read_to_string(path) {
        Ok(s) => s,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(e),
    };
    let updated = update_ini_text(&existing, key, value);
    std::fs::write(path, updated)
}

fn current_corner_idx() -> usize {
    match overlay::panels::sides() {
        (false, false) => 0,
        (true, false) => 1,
        (false, true) => 2,
        (true, true) => 3,
    }
}

fn cycle_index(len: usize, idx: usize, dir: i32) -> usize {
    if len == 0 {
        return 0;
    }
    let step = if dir < 0 { len - 1 } else { 1 };
    (idx + step) % len
}

fn choice_label<'a>(choices: &'a [(&'a str, &'a str)], value: &'a str) -> &'a str {
    choices
        .iter()
        .find(|(k, _)| k.eq_ignore_ascii_case(value))
        .map(|(_, label)| *label)
        .unwrap_or(value)
}

fn apply_ini_step(m: &mut RunMenu, key: &str, choices: &[(&str, &str)], current: &str, dir: i32) -> Option<String> {
    let Some(path) = run_info::options_ini() else {
        m.note = Some("Launch via launch.exe to edit options.ini".to_owned());
        return None;
    };
    let idx = choices
        .iter()
        .position(|(k, _)| k.eq_ignore_ascii_case(current))
        .unwrap_or(0);
    let next = choices[cycle_index(choices.len(), idx, dir)].0;
    match write_ini_key(path, key, next) {
        Ok(()) => {
            m.dirty_restart = true;
            m.note = Some(format!("Saved {key} = {next} -> Restart to apply"));
            Some(next.to_owned())
        }
        Err(e) => {
            m.note = Some(format!("Failed saving {key}: {e}"));
            None
        }
    }
}

fn drop_marker(m: &mut RunMenu) {
    let n = run_info::next_marker();
    let id_str = run_info::id().map_or_else(|| "direct".to_owned(), |id| id.to_string());
    println!("benchmark      === BENCHMARK MARKER #{n} (run #{id_str}) ===");
    let _ = std::io::stdout().flush();
    tracing::info!(marker = n, run_id = ?run_info::id(), "=== BENCHMARK MARKER #{n} ===");
    let dest = run_info::log_name();
    let dest = if dest.is_empty() { "stdout" } else { dest };
    m.note = Some(format!("Logged Marker #{n} to {dest}"));
}

fn request_restart() {
    let _ = std::io::stdout().flush();
    let _ = std::io::stderr().flush();
    presentmon::shutdown();
    if run_info::launcher_managed() {
        println!("run_menu       requesting launcher restart");
        let _ = std::io::stdout().flush();
        crate::modules::gameinput::shutdown();
        std::process::exit(run_info::EXIT_RELAUNCH);
    }
    let Ok(exe) = std::env::current_exe() else {
        return;
    };
    let mut cmd = std::process::Command::new(exe);
    cmd.args(std::env::args_os().skip(1));
    if let Ok(_) = cmd.spawn() {
        println!("run_menu       restarting directly");
        let _ = std::io::stdout().flush();
        crate::modules::gameinput::shutdown();
        std::process::exit(0);
    }
}

fn request_benchmark() {
    let _ = std::io::stdout().flush();
    let _ = std::io::stderr().flush();
    presentmon::shutdown();
    if run_info::launcher_managed() {
        println!("run_menu       requesting launcher benchmark");
        let _ = std::io::stdout().flush();
        crate::modules::gameinput::shutdown();
        std::process::exit(run_info::EXIT_BENCHMARK);
    }
    if let Ok(exe) = std::env::current_exe()
        && let Some(root) = exe.parent().and_then(|p| p.parent()).and_then(|p| p.parent())
    {
        let bench_exe = root.join("benchmark.exe");
        if bench_exe.is_file()
            && std::process::Command::new(&bench_exe)
                .arg("--single")
                .spawn()
                .is_ok()
        {
            println!("run_menu       started {}", bench_exe.display());
            let _ = std::io::stdout().flush();
            crate::modules::gameinput::shutdown();
            std::process::exit(0);
        }
    }
}

fn span(column: u16, text: impl Into<String>, tone: Tone) -> Span {
    Span {
        column,
        text: text.into(),
        tone,
    }
}

fn right(text: impl Into<String>, tone: Tone) -> Span {
    let text = text.into();
    let w = tequila_core::i18n::display_width(&text) as u16;
    span(COLUMNS.saturating_sub(w + 2), text, tone)
}

fn rule() -> Row {
    Row {
        band: Band::Rule,
        spans: Vec::new(),
    }
}

fn info_row(label: &str, value: impl Into<String>, tone: Tone) -> Row {
    Row {
        band: Band::Plain,
        spans: vec![span(LABEL_AT, label, Tone::Dim), span(11, value, tone)],
    }
}

fn item_row(selected: bool, label: &str, value: impl Into<String>, when: &str, when_tone: Tone) -> Row {
    Row {
        band: if selected { Band::Selected } else { Band::Plain },
        spans: vec![
            span(LABEL_AT, label, if selected { Tone::Heading } else { Tone::Text }),
            span(VALUE_AT, value, Tone::Value),
            span(WHEN_AT, when, when_tone),
        ],
    }
}

fn format_ver_badge(version: &str) -> String {
    if version.starts_with('v') || version.starts_with('V') {
        version.to_owned()
    } else {
        format!("v{version}")
    }
}

fn render(m: &RunMenu) -> Panel {
    let ver_badge = format_ver_badge(tequila_gpu::build_version());
    let title = match run_info::id() {
        Some(id) => format!("TEQUILA RUN MENU  #{id}"),
        None => "TEQUILA RUN MENU".to_owned(),
    };
    let log_text = {
        let log = run_info::log_name();
        if log.is_empty() {
            "direct launch (no launch.exe)"
        } else {
            log
        }
    };
    let hud_name = match overlay::perf::size() {
        HudSize::Off => "Off",
        HudSize::Medium => "Full",
        HudSize::Small => "Mini",
    };
    let corner_name = HUD_CORNERS[current_corner_idx()].1;
    let next_mark = run_info::current_marker_count() + 1;
    let restart_label = match run_info::id() {
        Some(id) => format!("Restart as Run #{}", id + 1),
        None => "Restart Game".to_owned(),
    };
    let restart_val = if m.restart_armed {
        "[Enter again!]"
    } else if m.dirty_restart {
        "[Enter] *"
    } else {
        "[Enter]"
    };
    let bench_label = match run_info::id() {
        Some(id) => format!("Run Benchmark (Fresh -> #{})", id + 1),
        None => "Run Benchmark (Fresh)".to_owned(),
    };
    let bench_val = if m.bench_armed { "[Enter again!]" } else { "[Enter]" };

    let mut active = run_info::active_summary();
    if presentmon::sdk_available() {
        active.push_str(" | PM:SDK");
    }
    let (pm_rec, pm_frames) = presentmon::csv_status();
    let pm_val = if pm_rec {
        format!("REC ({pm_frames} f) [Enter]")
    } else if presentmon::sdk_available() {
        "SDK ready [Enter]".to_owned()
    } else {
        "no PM service".to_owned()
    };
    let pm_tone = if pm_rec || presentmon::sdk_available() {
        Tone::Now
    } else {
        Tone::Dim
    };

    let rows = vec![
        Row {
            band: Band::Title,
            spans: vec![span(LABEL_AT, title, Tone::Heading), right(ver_badge, Tone::Dim)],
        },
        info_row("Log", log_text, Tone::Text),
        info_row("Active", active, Tone::Value),
        rule(),
        item_row(m.cursor == ROW_HUD_MODE, "Perf HUD (F8)", hud_name, "now", Tone::Now),
        item_row(m.cursor == ROW_HUD_CORNER, "HUD Corner", corner_name, "now", Tone::Now),
        item_row(
            m.cursor == ROW_MARKER,
            "Drop Log Marker",
            format!("Mark #{next_mark}  [Enter]"),
            "now",
            Tone::Now,
        ),
        item_row(
            m.cursor == ROW_PM_CSV,
            "PresentMon CSV",
            pm_val,
            "now",
            pm_tone,
        ),
        rule(),
        item_row(
            m.cursor == ROW_PROFILE,
            "GPU Profile (--profile)",
            choice_label(PROFILE_CHOICES, &m.draft.profile),
            "restart",
            Tone::Later,
        ),
        item_row(
            m.cursor == ROW_QUEUE,
            "Queue Mode",
            choice_label(QUEUE_CHOICES, &m.draft.recording_threads),
            "restart",
            Tone::Later,
        ),
        item_row(
            m.cursor == ROW_ACE,
            "Hardware ACE Compute",
            choice_label(ACE_CHOICES, &m.draft.ace_compute),
            "restart",
            Tone::Later,
        ),
        item_row(
            m.cursor == ROW_FENCE_WAIT,
            "Fence Wait (WaitOnAddr)",
            choice_label(FENCE_WAIT_CHOICES, &m.draft.fence_wait),
            "restart",
            Tone::Later,
        ),
        item_row(
            m.cursor == ROW_GPU_DEBUG,
            "GPU Crash Debug (DRED)",
            choice_label(GPU_DEBUG_CHOICES, &m.draft.gpu_debug),
            "restart",
            Tone::Later,
        ),
        rule(),
        item_row(
            m.cursor == ROW_RESTART,
            &restart_label,
            restart_val,
            "now",
            if m.restart_armed { Tone::Fixed } else { Tone::Later },
        ),
        item_row(
            m.cursor == ROW_BENCHMARK,
            &bench_label,
            bench_val,
            "bench",
            if m.bench_armed { Tone::Fixed } else { Tone::Now },
        ),
        rule(),
        Row {
            band: Band::Plain,
            spans: match &m.note {
                Some(note) => vec![span(LABEL_AT, note.as_str(), Tone::Fixed)],
                None => vec![span(
                    LABEL_AT,
                    "Up/Dn Move  Lt/Rt Edit  Enter Act  F8 HUD  F9/Esc Close",
                    Tone::Dim,
                )],
            },
        },
    ];

    Panel { columns: COLUMNS, rows }.fit(COLUMNS)
}

fn show(m: &RunMenu) {
    overlay::show(render(m));
}

fn handle_action(m: &mut RunMenu, act: u32, now: Instant) -> bool {
    if act & BACK != 0 {
        close_with_swallow(m, now);
        return false;
    }
    if act & UP != 0 {
        m.cursor = (m.cursor + ITEM_COUNT - 1) % ITEM_COUNT;
        m.restart_armed = false;
        m.bench_armed = false;
        m.note = None;
    }
    if act & DOWN != 0 {
        m.cursor = (m.cursor + 1) % ITEM_COUNT;
        m.restart_armed = false;
        m.bench_armed = false;
        m.note = None;
    }
    let dir = if act & LEFT != 0 {
        -1
    } else if act & (RIGHT | CONFIRM) != 0 {
        1
    } else {
        0
    };
    if dir == 0 {
        return true;
    }
    match m.cursor {
        ROW_HUD_MODE => {
            let cur = overlay::perf::size() as usize;
            let next = match cycle_index(3, cur, dir) {
                1 => HudSize::Medium,
                2 => HudSize::Small,
                _ => HudSize::Off,
            };
            overlay::perf::set_size(next);
            m.note = None;
        }
        ROW_HUD_CORNER => {
            let next = HUD_CORNERS[cycle_index(HUD_CORNERS.len(), current_corner_idx(), dir)].0;
            overlay::panels::set("panel_corner", next);
            m.note = None;
        }
        ROW_MARKER => {
            if act & (CONFIRM | RIGHT) != 0 {
                drop_marker(m);
            }
        }
        ROW_PM_CSV => {
            if act & (CONFIRM | RIGHT) != 0 {
                match presentmon::toggle_csv() {
                    Ok(msg) => m.note = Some(msg),
                    Err(e) => m.note = Some(format!("PM CSV: {e}")),
                }
            }
        }
        ROW_PROFILE => {
            let cur = m.draft.profile.clone();
            if let Some(next) = apply_ini_step(m, "profile", PROFILE_CHOICES, &cur, dir) {
                m.draft.profile = next;
            }
        }
        ROW_QUEUE => {
            let cur = m.draft.recording_threads.clone();
            if let Some(next) = apply_ini_step(m, "recording_threads", QUEUE_CHOICES, &cur, dir) {
                m.draft.recording_threads = next;
            }
        }
        ROW_ACE => {
            let cur = m.draft.ace_compute.clone();
            if let Some(next) = apply_ini_step(m, "ace_compute", ACE_CHOICES, &cur, dir) {
                m.draft.ace_compute = next;
            }
        }
        ROW_FENCE_WAIT => {
            let cur = m.draft.fence_wait.clone();
            if let Some(next) = apply_ini_step(m, "fence_wait", FENCE_WAIT_CHOICES, &cur, dir) {
                m.draft.fence_wait = next;
            }
        }
        ROW_GPU_DEBUG => {
            let cur = m.draft.gpu_debug.clone();
            if let Some(next) = apply_ini_step(m, "gpu_debug", GPU_DEBUG_CHOICES, &cur, dir) {
                m.draft.gpu_debug = next;
            }
        }
        ROW_RESTART => {
            if act & CONFIRM != 0 {
                if !m.restart_armed {
                    m.restart_armed = true;
                    m.bench_armed = false;
                    let msg = match run_info::id() {
                        Some(id) => format!("Press Enter again to restart as Run #{}", id + 1),
                        None => "Press Enter again to restart game".to_owned(),
                    };
                    m.note = Some(msg);
                } else {
                    request_restart();
                }
            }
        }
        ROW_BENCHMARK => {
            if act & CONFIRM != 0 {
                if !m.bench_armed {
                    m.bench_armed = true;
                    m.restart_armed = false;
                    m.note = Some(
                        "Press Enter again to launch Fresh Benchmark (saves untouched)".to_owned(),
                    );
                } else {
                    request_benchmark();
                }
            }
        }
        _ => {}
    }
    true
}

/// Processes one input poll for the F9 Run Menu. Returns `true` when title input must be blocked.
pub fn input_with_state(held: u32, pad_buttons: u32, raw_vks: &[u8]) -> bool {
    let now = Instant::now();
    let mut guard = state();
    let m = guard.get_or_insert_with(RunMenu::default);
    m.last_pad_buttons = pad_buttons;
    m.last_vks.clear();
    m.last_vks.extend_from_slice(raw_vks);

    let pressed = held & !m.held;
    m.held = held;

    if pressed & TOGGLE_RUN_MENU != 0 {
        if m.open {
            close_with_swallow(m, now);
        } else {
            drop(guard);
            crate::settings::close();
            let mut guard = state();
            let m = guard.get_or_insert_with(RunMenu::default);
            m.open = true;
            m.swallow = None;
            m.repeat = None;
            m.restart_armed = false;
            m.bench_armed = false;
            m.note = None;
            m.draft = load_draft(run_info::options_ini());
            OPEN.store(true, Ordering::Release);
            show(m);
        }
        return true;
    }

    if !m.open {
        if let Some(sw) = m.swallow.as_ref() {
            if sw.active(held, pad_buttons, raw_vks, now) {
                return true;
            }
            m.swallow = None;
        }
        return false;
    }

    let mut act = pressed;
    match m.repeat {
        _ if pressed & DIRECTIONS != 0 => {
            let d = pressed & DIRECTIONS;
            m.repeat = Some((d & d.wrapping_neg(), now + REPEAT_AFTER));
        }
        Some((d, _)) if held & d == 0 => m.repeat = None,
        Some((d, at)) if now >= at => {
            act |= d;
            m.repeat = Some((d, now + REPEAT_EVERY));
        }
        _ => {}
    }

    if act != 0 && handle_action(m, act, now) {
        show(m);
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::SWALLOW_MAX;

    #[test]
    fn read_ini_value_ignores_comments_and_whitespace() {
        let ini = "; comment = bad\r\n# recording_threads = 5\r\n  ace_compute = OFF ; inline\r\n";
        assert_eq!(read_ini_value(ini, "comment"), None);
        assert_eq!(read_ini_value(ini, "recording_threads"), None);
        assert_eq!(read_ini_value(ini, "ace_compute").as_deref(), Some("off"));
    }

    #[test]
    fn update_ini_text_replaces_in_place_and_preserves_comments_and_crlf() {
        let ini = "; header\r\nrecording_threads = default\r\n; tail\r\nace_compute = default\r\n";
        let out = update_ini_text(ini, "recording_threads", "5");
        assert_eq!(
            out,
            "; header\r\nrecording_threads = 5\r\n; tail\r\nace_compute = default\r\n"
        );
    }

    #[test]
    fn update_ini_text_appends_missing_key_cleanly() {
        let ini = "ace_compute = default";
        let out = update_ini_text(ini, "profile", "on");
        assert_eq!(out, "ace_compute = default\nprofile = on\n");

        let ini_crlf = "ace_compute = default\r\n";
        let out_crlf = update_ini_text(ini_crlf, "profile", "on");
        assert_eq!(out_crlf, "ace_compute = default\r\nprofile = on\r\n");
    }

    #[test]
    fn open_navigate_and_close_swallow_work() {
        // Test via local RunMenu struct so parallel tests never fight over global STATE.
        let mut m = RunMenu::default();
        m.open = true;
        assert_eq!(m.cursor, 0);
        assert!(handle_action(&mut m, DOWN, Instant::now()));
        assert_eq!(m.cursor, 1);
        assert!(handle_action(&mut m, UP | UP, Instant::now()));
        assert!(handle_action(&mut m, DOWN, Instant::now()));
        m.held = BACK;
        let now = Instant::now();
        assert!(!handle_action(&mut m, BACK, now));
        assert!(!m.open);
        assert!(m.swallow.as_ref().is_some_and(|sw| sw.active(BACK, 0, &[0x1B], now + Duration::from_millis(50))));
        assert!(m.swallow.as_ref().is_some_and(|sw| !sw.active(0, 0, &[], now + Duration::from_millis(80))));
        assert!(m.swallow.as_ref().is_some_and(|sw| !sw.active(BACK, 0, &[0x1B], now + SWALLOW_MAX)));
    }

    #[test]
    fn build_version_badge_never_falls_back_to_dev_or_double_v() {
        let ver = tequila_gpu::build_version();
        assert!(!ver.is_empty());
        assert_ne!(ver, "dev");
        assert_eq!(format_ver_badge("v3.1.2"), "v3.1.2");
        assert_eq!(format_ver_badge("V3.1.2"), "V3.1.2");
        assert_eq!(format_ver_badge("3.1.2"), "v3.1.2");
        assert!(!format_ver_badge(ver).starts_with("vv"));
    }
}
