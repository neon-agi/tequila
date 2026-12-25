//! Scripted gamepad and keyboard input, `TEQUILA_INPUT_SCRIPT=<path>`: timed
//! steps that press host pad slot 0's buttons/sticks/triggers or inject direct
//! keyboard keys (`key press/down/up`), emit benchmark markers (`mark`), and
//! cleanly exit (`quit`), for unattended runs and automated benchmarks.
//!
//! One step a line, `#` starts a comment:
//!
//! ```text
//! <when> <what>
//! <when>: <seconds>s since the process started
//!         | f<frame> (frames begun)
//!         | r<seconds>s since post-preload ready (holding_input=false && frame>=10)
//!         | w<seconds>s since in-world (ready && last_draws>=500)
//! <what>: press <button> [<ms>]   down, held <ms> (150), up
//!         down <button> | up <button>
//!         stick <l|r> <x> <y>     -1 to 1, up positive; 0 0 hands back
//!         trigger <l|r> <v>       0 to 1; 0 hands back
//!         key press <KEY> [<ms>]  direct keyboard key hold (default 150 ms)
//!         key down <KEY> | key up <KEY>
//!         mark <label...>         emit === BENCHMARK MARKER #N (<label>) ===
//!         quit                    cleanly shut down and exit(0)
//!
//! Block loops (time anchors `<s>s`, `r<s>s`, or `w<s>s` only):
//!
//! ```text
//! <when> loop <total>s [every <cycle>s] {
//!     <offset>s <what>
//!     ...
//! }
//! ```
//!
//! Repeats the relative `<offset>s <what>` lines inside `{ ... }` starting at
//! `<when>` for `<total>` seconds (strictly `< total`), every `<cycle>` seconds
//! (or using the body's maximum offset when `every` is omitted).
//! ```
//!
//! Buttons: A, B, X, Y, MENU, VIEW, UP, DOWN, LEFT, RIGHT, LEFT_SHOULDER,
//! RIGHT_SHOULDER, LEFT_STICK, RIGHT_STICK (any case).
//! Keys: ENTER/RETURN, BACKSPACE/BACK, RIGHT, DOWN, UP, LEFT, ESC/ESCAPE, SPACE, SHIFT, W, A, S, D.
//! Each step happens once, at the first poll at or after its moment; steps due
//! at the same poll happen in file order. A bad line refuses the whole script.

use std::fmt;
use std::io::Write;
use std::time::{Duration, Instant};

use super::{
    A, B, DOWN, LEFT, LEFT_SHOULDER, LEFT_STICK, MENU, PadState, RIGHT, RIGHT_SHOULDER,
    RIGHT_STICK, Source, UP, VIEW, X, Y,
};

const BUTTONS: [(&str, u32); 14] = [
    ("A", A),
    ("B", B),
    ("X", X),
    ("Y", Y),
    ("MENU", MENU),
    ("VIEW", VIEW),
    ("UP", UP),
    ("DOWN", DOWN),
    ("LEFT", LEFT),
    ("RIGHT", RIGHT),
    ("LEFT_SHOULDER", LEFT_SHOULDER),
    ("RIGHT_SHOULDER", RIGHT_SHOULDER),
    ("LEFT_STICK", LEFT_STICK),
    ("RIGHT_STICK", RIGHT_STICK),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct KeyDef {
    name: &'static str,
    virtual_key: u8,
    scan_code: u32,
    code_point: u32,
}

const KEYS: [(&str, KeyDef); 16] = [
    ("ENTER", KeyDef { name: "ENTER", virtual_key: 0x0D, scan_code: 0x1C, code_point: 0x0D }),
    ("RETURN", KeyDef { name: "ENTER", virtual_key: 0x0D, scan_code: 0x1C, code_point: 0x0D }),
    ("BACKSPACE", KeyDef { name: "BACKSPACE", virtual_key: 0x08, scan_code: 0x0E, code_point: 0x08 }),
    ("BACK", KeyDef { name: "BACKSPACE", virtual_key: 0x08, scan_code: 0x0E, code_point: 0x08 }),
    ("RIGHT", KeyDef { name: "RIGHT", virtual_key: 0x27, scan_code: 0xE04D, code_point: 0 }),
    ("DOWN", KeyDef { name: "DOWN", virtual_key: 0x28, scan_code: 0xE050, code_point: 0 }),
    ("UP", KeyDef { name: "UP", virtual_key: 0x26, scan_code: 0xE048, code_point: 0 }),
    ("LEFT", KeyDef { name: "LEFT", virtual_key: 0x25, scan_code: 0xE04B, code_point: 0 }),
    ("ESC", KeyDef { name: "ESC", virtual_key: 0x1B, scan_code: 0x01, code_point: 0x1B }),
    ("ESCAPE", KeyDef { name: "ESC", virtual_key: 0x1B, scan_code: 0x01, code_point: 0x1B }),
    ("SPACE", KeyDef { name: "SPACE", virtual_key: 0x20, scan_code: 0x39, code_point: 0x20 }),
    ("SHIFT", KeyDef { name: "SHIFT", virtual_key: 0x10, scan_code: 0x2A, code_point: 0 }),
    ("W", KeyDef { name: "W", virtual_key: b'W', scan_code: 0x11, code_point: b'w' as u32 }),
    ("A", KeyDef { name: "A", virtual_key: b'A', scan_code: 0x1E, code_point: b'a' as u32 }),
    ("S", KeyDef { name: "S", virtual_key: b'S', scan_code: 0x1F, code_point: b's' as u32 }),
    ("D", KeyDef { name: "D", virtual_key: b'D', scan_code: 0x20, code_point: b'd' as u32 }),
];

const PRESS: Duration = Duration::from_millis(150);
const READY_MIN_FRAME: u64 = 10;
const WORLD_MIN_DRAWS: u32 = 500;

#[derive(Clone, Copy, Debug, PartialEq)]
enum When {
    Seconds(Duration),
    Frame(u64),
    ReadySeconds(Duration),
    WorldSeconds(Duration),
}

#[derive(Clone, Debug, PartialEq)]
enum What {
    Press(u32, Duration),
    Down(u32),
    Up(u32),
    /// Left (0) or right (1), x, y.
    Stick(usize, f32, f32),
    Trigger(usize, f32),
    KeyPress(KeyDef, Duration),
    KeyDown(KeyDef),
    KeyUp(KeyDef),
    Mark(String),
    Quit,
}

#[derive(Clone, Debug, PartialEq)]
struct Step {
    when: When,
    what: What,
}

fn button_name(bit: u32) -> &'static str {
    BUTTONS.iter().find(|b| b.1 == bit).map_or("?", |b| b.0)
}

fn side_name(side: usize) -> &'static str {
    if side == 0 { "l" } else { "r" }
}

impl fmt::Display for What {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            What::Press(b, held) => write!(f, "press {} {} ms", button_name(*b), held.as_millis()),
            What::Down(b) => write!(f, "down {}", button_name(*b)),
            What::Up(b) => write!(f, "up {}", button_name(*b)),
            What::Stick(s, x, y) => write!(f, "stick {} {x} {y}", side_name(*s)),
            What::Trigger(s, v) => write!(f, "trigger {} {v}", side_name(*s)),
            What::KeyPress(k, held) => write!(f, "key press {} {} ms", k.name, held.as_millis()),
            What::KeyDown(k) => write!(f, "key down {}", k.name),
            What::KeyUp(k) => write!(f, "key up {}", k.name),
            What::Mark(label) => write!(f, "mark {label}"),
            What::Quit => write!(f, "quit"),
        }
    }
}

fn parse_secs(raw: &str, label: &str) -> Result<Duration, String> {
    raw.parse::<f64>()
        .ok()
        .filter(|s| *s >= 0.0)
        .and_then(|s| Duration::try_from_secs_f64(s).ok())
        .ok_or_else(|| format!("bad time `{label}`"))
}

fn parse_positive_secs(raw: &str, label: &str) -> Result<Duration, String> {
    let trimmed = raw.strip_suffix('s').unwrap_or(raw);
    let dur = parse_secs(trimmed, label)?;
    if dur.is_zero() {
        return Err(format!("loop duration `{label}` must be > 0"));
    }
    Ok(dur)
}

fn when_plus(anchor: When, offset: Duration) -> Result<When, String> {
    match anchor {
        When::Seconds(base) => Ok(When::Seconds(base.saturating_add(offset))),
        When::ReadySeconds(base) => Ok(When::ReadySeconds(base.saturating_add(offset))),
        When::WorldSeconds(base) => Ok(When::WorldSeconds(base.saturating_add(offset))),
        When::Frame(_) => Err("loop requires a time anchor (<s>s, r<s>s, or w<s>s)".into()),
    }
}

fn when(word: &str) -> Result<When, String> {
    if let Some(frame) = word.strip_prefix('f') {
        frame
            .parse()
            .map(When::Frame)
            .map_err(|_| format!("bad frame `{word}`"))
    } else if let Some(rest) = word.strip_prefix('r').and_then(|w| w.strip_suffix('s')) {
        parse_secs(rest, word).map(When::ReadySeconds)
    } else if let Some(rest) = word.strip_prefix('w').and_then(|w| w.strip_suffix('s')) {
        parse_secs(rest, word).map(When::WorldSeconds)
    } else if let Some(seconds) = word.strip_suffix('s') {
        parse_secs(seconds, word).map(When::Seconds)
    } else {
        Err(format!("`{word}` is no time (`<s >s`, `r<s>s`, `w<s>s`, or `f<frame>`)"))
    }
}

fn button(word: &str) -> Result<u32, String> {
    BUTTONS
        .iter()
        .find(|b| b.0.eq_ignore_ascii_case(word))
        .map(|b| b.1)
        .ok_or_else(|| format!("unknown button `{word}`"))
}

fn key_def(word: &str) -> Result<KeyDef, String> {
    KEYS.iter()
        .find(|(name, _)| name.eq_ignore_ascii_case(word))
        .map(|(_, def)| *def)
        .ok_or_else(|| format!("unknown key `{word}`"))
}

fn side(word: &str) -> Result<usize, String> {
    match word {
        "l" | "L" => Ok(0),
        "r" | "R" => Ok(1),
        _ => Err(format!("`{word}` is neither l nor r")),
    }
}

fn level(word: &str, low: f32) -> Result<f32, String> {
    word.parse::<f32>()
        .ok()
        .filter(|v| (low..=1.0).contains(v))
        .ok_or_else(|| format!("`{word}` is not a number from {low} to 1"))
}

fn what(words: &[&str]) -> Result<What, String> {
    Ok(match words {
        ["press", b] => What::Press(button(b)?, PRESS),
        ["press", b, ms] => {
            let ms = ms
                .parse::<u64>()
                .ok()
                .filter(|&ms| ms > 0)
                .ok_or_else(|| format!("`{ms}` is no hold in milliseconds"))?;
            What::Press(button(b)?, Duration::from_millis(ms))
        }
        ["down", b] => What::Down(button(b)?),
        ["up", b] => What::Up(button(b)?),
        ["stick", s, x, y] => What::Stick(side(s)?, level(x, -1.0)?, level(y, -1.0)?),
        ["trigger", s, v] => What::Trigger(side(s)?, level(v, 0.0)?),
        ["key", "press", k] => What::KeyPress(key_def(k)?, PRESS),
        ["key", "press", k, ms] => {
            let ms = ms
                .parse::<u64>()
                .ok()
                .filter(|&ms| ms > 0)
                .ok_or_else(|| format!("`{ms}` is no hold in milliseconds"))?;
            What::KeyPress(key_def(k)?, Duration::from_millis(ms))
        }
        ["key", "down", k] => What::KeyDown(key_def(k)?),
        ["key", "up", k] => What::KeyUp(key_def(k)?),
        ["mark"] => What::Mark("MARK".to_owned()),
        ["mark", rest @ ..] => What::Mark(rest.join(" ")),
        ["quit"] => What::Quit,
        _ => return Err("not a step (press, down, up, stick, trigger, key, mark, quit)".into()),
    })
}

struct LoopBlock {
    start_line: usize,
    anchor: When,
    total: Duration,
    explicit_cycle: Option<Duration>,
    body: Vec<(Duration, What)>,
}

/// The steps of a script, or the first bad line (from 1) and what is wrong.
/// A UTF-8 byte order mark before the first line is skipped.
fn parse(text: &str) -> Result<Vec<Step>, (usize, String)> {
    let mut steps = Vec::new();
    let mut active_loop: Option<LoopBlock> = None;
    for (i, line) in text.trim_start_matches('\u{FEFF}').lines().enumerate() {
        let line_no = i + 1;
        let line = line.split('#').next().unwrap_or_default();
        let words: Vec<&str> = line.split_whitespace().collect();
        let Some((first, rest)) = words.split_first() else {
            continue;
        };

        if let Some(mut blk) = active_loop.take() {
            if words == ["}"] {
                if blk.body.is_empty() {
                    return Err((blk.start_line, "empty loop block".into()));
                }
                let cycle = match blk.explicit_cycle {
                    Some(c) => c,
                    None => {
                        let max_off = blk
                            .body
                            .iter()
                            .map(|(o, _)| *o)
                            .max()
                            .unwrap_or(Duration::ZERO);
                        if max_off.is_zero() {
                            return Err((
                                blk.start_line,
                                "loop needs `every <cycle>s` or steps with positive offset".into(),
                            ));
                        }
                        max_off
                    }
                };
                let mut cycle_start = Duration::ZERO;
                while cycle_start < blk.total {
                    for (offset, step_what) in &blk.body {
                        let rel = cycle_start.saturating_add(*offset);
                        if rel < blk.total {
                            let w = when_plus(blk.anchor, rel).map_err(|e| (blk.start_line, e))?;
                            steps.push(Step {
                                when: w,
                                what: step_what.clone(),
                            });
                        }
                    }
                    cycle_start = cycle_start.saturating_add(cycle);
                }
                continue;
            }
            if words.contains(&"{") || words.contains(&"loop") {
                return Err((line_no, "nested loop blocks are not supported".into()));
            }
            let offset = first
                .strip_suffix('s')
                .filter(|s| !s.starts_with(['r', 'w', 'f']))
                .ok_or_else(|| {
                    (
                        line_no,
                        format!("loop step offset `{first}` must be relative `<secs>s`"),
                    )
                })
                .and_then(|s| parse_secs(s, first).map_err(|e| (line_no, e)))?;
            if let Some(c) = blk.explicit_cycle
                && offset >= c
            {
                return Err((
                    line_no,
                    format!(
                        "loop step offset `{first}` must be less than cycle {:.3}s",
                        c.as_secs_f64()
                    ),
                ));
            }
            let step_what = what(rest).map_err(|e| (line_no, e))?;
            blk.body.push((offset, step_what));
            active_loop = Some(blk);
            continue;
        }

        if words == ["}"] {
            return Err((line_no, "unexpected `}` outside loop block".into()));
        }

        match words.as_slice() {
            [anchor_tok, "loop", total_tok, "{"] => {
                let anchor = when(anchor_tok).map_err(|e| (line_no, e))?;
                when_plus(anchor, Duration::ZERO).map_err(|e| (line_no, e))?;
                let total = parse_positive_secs(total_tok, total_tok).map_err(|e| (line_no, e))?;
                active_loop = Some(LoopBlock {
                    start_line: line_no,
                    anchor,
                    total,
                    explicit_cycle: None,
                    body: Vec::new(),
                });
                continue;
            }
            [anchor_tok, "loop", total_tok, "every", cycle_tok, "{"] => {
                let anchor = when(anchor_tok).map_err(|e| (line_no, e))?;
                when_plus(anchor, Duration::ZERO).map_err(|e| (line_no, e))?;
                let total = parse_positive_secs(total_tok, total_tok).map_err(|e| (line_no, e))?;
                let cycle = parse_positive_secs(cycle_tok, cycle_tok).map_err(|e| (line_no, e))?;
                active_loop = Some(LoopBlock {
                    start_line: line_no,
                    anchor,
                    total,
                    explicit_cycle: Some(cycle),
                    body: Vec::new(),
                });
                continue;
            }
            _ => {}
        }

        let step = when(first).and_then(|when| what(rest).map(|what| Step { when, what }));
        steps.push(step.map_err(|e| (line_no, e))?);
    }
    if let Some(blk) = active_loop {
        return Err((blk.start_line, "unclosed loop block (missing `}`)".into()));
    }
    Ok(steps)
}

#[cfg(test)]
mod parse_tests {
    use super::{What, When, X, key_def, parse};
    use std::time::Duration;

    /// PowerShell 5's `-Encoding UTF8` and Notepad's "UTF-8 with BOM" start the file
    /// with a byte order mark; the first step is still read.
    #[test]
    fn a_byte_order_mark_does_not_refuse_the_script() {
        let steps = parse("\u{FEFF}1s press X\r\nf10 down X\r\n").expect("the script is read");
        assert_eq!(steps.len(), 2);
        assert_eq!(steps[0].when, When::Seconds(Duration::from_secs(1)));
        assert_eq!(steps[0].what, What::Press(X, Duration::from_millis(150)));
        assert_eq!(steps[1].when, When::Frame(10));
        // A bad line is still named by its number.
        assert_eq!(parse("\u{FEFF}1s press X\nnope\n").unwrap_err().0, 2);
    }

    #[test]
    fn parses_ready_world_key_mark_and_quit_steps() {
        let text = "\
r2.5s key press ENTER 200
r54s key press ENTER 5500
w5s mark BENCH START
w57s quit
";
        let steps = parse(text).expect("valid script");
        assert_eq!(steps.len(), 4);
        assert_eq!(steps[0].when, When::ReadySeconds(Duration::from_millis(2500)));
        assert_eq!(steps[0].what, What::KeyPress(key_def("ENTER").unwrap(), Duration::from_millis(200)));
        assert_eq!(steps[1].when, When::ReadySeconds(Duration::from_secs(54)));
        assert_eq!(steps[1].what, What::KeyPress(key_def("ENTER").unwrap(), Duration::from_millis(5500)));
        assert_eq!(steps[2].when, When::WorldSeconds(Duration::from_secs(5)));
        assert_eq!(steps[2].what, What::Mark("BENCH START".to_owned()));
        assert_eq!(steps[3].when, When::WorldSeconds(Duration::from_secs(57)));
        assert_eq!(steps[3].what, What::Quit);
    }

    #[test]
    fn loop_every_expands_repeated_cycles_strictly_below_total() {
        let text = "\
w15s loop 25s every 10s {
    0s stick r 0.4 0.0
    5s stick r -0.4 0.0
}
";
        let steps = parse(text).expect("valid loop script");
        // Cycles start at 0s, 10s, 20s; 20s+5s == 25s is excluded (strictly < total).
        assert_eq!(steps.len(), 5);
        assert_eq!(steps[0].when, When::WorldSeconds(Duration::from_secs(15)));
        assert_eq!(steps[1].when, When::WorldSeconds(Duration::from_secs(20)));
        assert_eq!(steps[2].when, When::WorldSeconds(Duration::from_secs(25)));
        assert_eq!(steps[3].when, When::WorldSeconds(Duration::from_secs(30)));
        assert_eq!(steps[4].when, When::WorldSeconds(Duration::from_secs(35)));
    }

    #[test]
    fn loop_without_every_uses_max_offset_as_cycle() {
        let text = "\
r10s loop 12s {
    0s down A
    4s up A
}
";
        let steps = parse(text).expect("valid implicit-cycle loop");
        // Cycles at 0s, 4s, 8s; (8s + 4s) == 12s == total -> excluded.
        assert_eq!(steps.len(), 5);
        assert_eq!(steps[0].when, When::ReadySeconds(Duration::from_secs(10)));
        assert_eq!(steps[1].when, When::ReadySeconds(Duration::from_secs(14)));
        assert_eq!(steps[2].when, When::ReadySeconds(Duration::from_secs(14)));
        assert_eq!(steps[3].when, When::ReadySeconds(Duration::from_secs(18)));
        assert_eq!(steps[4].when, When::ReadySeconds(Duration::from_secs(18)));
    }

    #[test]
    fn loop_rejects_malformed_blocks_and_frame_anchors() {
        // Unclosed block
        assert_eq!(parse("w15s loop 10s {\n  0s down A\n").unwrap_err().0, 1);
        // Stray closing brace
        assert_eq!(parse("}\n").unwrap_err().0, 1);
        // Frame anchor disallowed
        assert_eq!(parse("f10 loop 10s {\n  1s down A\n}\n").unwrap_err().0, 1);
        // Zero cycle
        assert_eq!(parse("w1s loop 10s every 0s {\n  0s down A\n}\n").unwrap_err().0, 1);
        // Body offset >= explicit cycle
        assert_eq!(parse("w1s loop 10s every 5s {\n  5s down A\n}\n").unwrap_err().0, 2);
        // Empty block
        assert_eq!(parse("w1s loop 10s {\n}\n").unwrap_err().0, 1);
        // Nested loop
        assert_eq!(parse("w1s loop 10s {\n  0s loop 5s {\n}\n").unwrap_err().0, 2);
    }
}

/// The host's input with the script's pad on host slot 0 and optional direct keyboard injection.
struct Scripted {
    host: Box<dyn Source>,
    started: Instant,
    ready_at: Option<Instant>,
    world_at: Option<Instant>,
    /// Steps still to happen, in file order.
    pending: Vec<Step>,
    buttons: u32,
    /// A press's release: when, and the button.
    releases: Vec<(Instant, u32)>,
    sticks: [Option<(f32, f32)>; 2],
    triggers: [Option<f32>; 2],
    /// Direct keyboard keys currently held by the script.
    held_keys: Vec<KeyDef>,
    /// A key press's release: when, and the virtual key.
    key_releases: Vec<(Instant, u8)>,
}

impl Scripted {
    fn log_step(frame: u64, elapsed: Duration, step_what: &What) {
        if tequila_gpu::run_info::is_benchmark() {
            tracing::info!(
                "input script: frame {frame}, {:.1} s: {step_what}",
                elapsed.as_secs_f64()
            );
        } else {
            tracing::debug!(
                "input script: frame {frame}, {:.1} s: {step_what}",
                elapsed.as_secs_f64()
            );
        }
    }

    fn hold_key(&mut self, key: KeyDef) {
        if !self.held_keys.iter().any(|k| k.virtual_key == key.virtual_key) {
            self.held_keys.push(key);
        }
    }

    fn release_key(&mut self, vk: u8) {
        self.held_keys.retain(|k| k.virtual_key != vk);
    }

    /// Brings the script up to now: releases first, so a press made in this
    /// poll is seen down by at least one reading.
    fn advance(&mut self) {
        let now = Instant::now();
        self.advance_at(
            now,
            tequila_gpu::frame::current(),
            tequila_gpu::pipeline::holding_input(),
            tequila_gpu::frame::last_draws(),
        );
    }

    fn advance_at(&mut self, now: Instant, frame: u64, holding_input: bool, last_draws: u32) {
        let buttons = &mut self.buttons;
        self.releases.retain(|&(at, bit)| {
            let due = at <= now;
            if due {
                *buttons &= !bit;
            }
            !due
        });
        let held_keys = &mut self.held_keys;
        self.key_releases.retain(|&(at, vk)| {
            let due = at <= now;
            if due {
                held_keys.retain(|k| k.virtual_key != vk);
            }
            !due
        });

        if self.ready_at.is_none() && !holding_input && frame >= READY_MIN_FRAME {
            self.ready_at = Some(now);
            tracing::info!(frame, "input script: post-preload ready anchor locked (r0s)");
        }
        if self.world_at.is_none() && self.ready_at.is_some() && last_draws >= WORLD_MIN_DRAWS {
            self.world_at = Some(now);
            tracing::info!(frame, draws = last_draws, "input script: in-world anchor locked (w0s)");
        }

        if self.pending.is_empty() {
            return;
        }
        let elapsed = now.saturating_duration_since(self.started);
        let ready_at = self.ready_at;
        let world_at = self.world_at;
        let due = |s: &Step| match s.when {
            When::Seconds(at) => elapsed >= at,
            When::Frame(at) => frame >= at,
            When::ReadySeconds(at) => ready_at.is_some_and(|r| now.saturating_duration_since(r) >= at),
            When::WorldSeconds(at) => world_at.is_some_and(|w| now.saturating_duration_since(w) >= at),
        };
        let (due, left): (Vec<Step>, Vec<Step>) =
            std::mem::take(&mut self.pending).into_iter().partition(due);
        self.pending = left;
        for step in due {
            Self::log_step(frame, elapsed, &step.what);
            match step.what {
                What::Press(bit, held) => {
                    self.buttons |= bit;
                    self.releases.retain(|&(_, b)| b != bit);
                    self.releases.push((now + held, bit));
                }
                What::Down(bit) => {
                    self.buttons |= bit;
                    self.releases.retain(|&(_, b)| b != bit);
                }
                What::Up(bit) => {
                    self.buttons &= !bit;
                    self.releases.retain(|&(_, b)| b != bit);
                }
                What::Stick(s, x, y) => self.sticks[s] = (x != 0.0 || y != 0.0).then_some((x, y)),
                What::Trigger(s, v) => self.triggers[s] = (v != 0.0).then_some(v),
                What::KeyPress(key, held) => {
                    self.hold_key(key);
                    self.key_releases.retain(|&(_, vk)| vk != key.virtual_key);
                    self.key_releases.push((now + held, key.virtual_key));
                }
                What::KeyDown(key) => {
                    self.hold_key(key);
                    self.key_releases.retain(|&(_, vk)| vk != key.virtual_key);
                }
                What::KeyUp(key) => {
                    self.release_key(key.virtual_key);
                    self.key_releases.retain(|&(_, vk)| vk != key.virtual_key);
                }
                What::Mark(label) => {
                    let n = tequila_gpu::run_info::next_marker();
                    println!("benchmark      === BENCHMARK MARKER #{n} ({label}) ===");
                    let _ = std::io::stdout().flush();
                    tracing::info!(marker = n, label = %label, "=== BENCHMARK MARKER #{n} ({label}) ===");
                }
                What::Quit => {
                    println!("benchmark      === BENCHMARK COMPLETE (clean script exit) ===");
                    let _ = std::io::stdout().flush();
                    let _ = std::io::stderr().flush();
                    tracing::info!("benchmark: clean script exit");
                    tequila_gpu::clear_dred_stamp();
                    tequila_gpu::presentmon::shutdown();
                    super::shutdown();
                    std::process::exit(0);
                }
            }
        }
    }

    /// The host pad with the script's state on top.
    fn over(&self, pad: PadState) -> PadState {
        let [(left_x, left_y), (right_x, right_y)] = [
            self.sticks[0].unwrap_or((pad.left_x, pad.left_y)),
            self.sticks[1].unwrap_or((pad.right_x, pad.right_y)),
        ];
        PadState {
            buttons: pad.buttons | self.buttons,
            left_trigger: self.triggers[0].unwrap_or(pad.left_trigger),
            right_trigger: self.triggers[1].unwrap_or(pad.right_trigger),
            left_x,
            left_y,
            right_x,
            right_y,
        }
    }
}

impl Source for Scripted {
    fn pad(&mut self, slot: usize) -> Option<PadState> {
        let host = self.host.pad(slot);
        if slot != 0 {
            return host;
        }
        self.advance();
        Some(self.over(host.unwrap_or_default()))
    }
    fn keys(&mut self) -> Vec<super::KeyState> {
        let mut keys = self.host.keys();
        for key in &self.held_keys {
            if !keys.iter().any(|k| k.virtual_key == key.virtual_key) {
                keys.push(super::KeyState {
                    scan_code: key.scan_code,
                    code_point: key.code_point,
                    virtual_key: key.virtual_key,
                    dead_key: false,
                });
            }
        }
        keys
    }
    fn rumbler(&self) -> super::Rumbler {
        self.host.rumbler()
    }
}

/// When the process was created; the script's seconds count from it.
fn process_start() -> Instant {
    use std::time::{SystemTime, UNIX_EPOCH};
    use windows_sys::Win32::Foundation::FILETIME;
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, GetProcessTimes};
    let zero = FILETIME {
        dwLowDateTime: 0,
        dwHighDateTime: 0,
    };
    let (mut created, mut exited, mut kernel, mut user) = (zero, zero, zero, zero);
    // SAFETY: our own process and four valid out pointers.
    let ok = unsafe {
        GetProcessTimes(
            GetCurrentProcess(),
            &mut created,
            &mut exited,
            &mut kernel,
            &mut user,
        )
    };
    let now = Instant::now();
    // FILETIME: 100 ns units since 1601, 11,644,473,600 s before 1970.
    let created = (u64::from(created.dwHighDateTime) << 32) | u64::from(created.dwLowDateTime);
    let created = Duration::from_nanos(created.saturating_mul(100));
    let since_1601 = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        + Duration::from_secs(11_644_473_600);
    let start = since_1601
        .checked_sub(created)
        .filter(|_| ok != 0 && created != Duration::ZERO)
        .and_then(|age| now.checked_sub(age));
    match start {
        Some(start) => start,
        None => {
            tracing::warn!("input script: no process start time; seconds count from now");
            now
        }
    }
}

/// The host's input, with the script `TEQUILA_INPUT_SCRIPT` names played on
/// slot 0; the host's alone when it is unset, unreadable or has a bad line.
pub(super) fn wrap(host: Box<dyn Source>) -> Box<dyn Source> {
    let Some(path) = std::env::var_os("TEQUILA_INPUT_SCRIPT").filter(|p| !p.is_empty()) else {
        return host;
    };
    let path = std::path::PathBuf::from(path);
    let text = match std::fs::read_to_string(&path) {
        Ok(text) => text,
        Err(e) => {
            tracing::warn!(path = %path.display(), %e, "input script: not read, none is played");
            return host;
        }
    };
    match parse(&text) {
        Ok(steps) => {
            let started = process_start();
            tracing::info!(
                path = %path.display(),
                steps = steps.len(),
                process_age_s = format_args!("{:.1}", started.elapsed().as_secs_f64()),
                "input script: played on pad slot 0 + direct keys"
            );
            Box::new(Scripted {
                host,
                started,
                ready_at: None,
                world_at: None,
                pending: steps,
                buttons: 0,
                releases: Vec::new(),
                sticks: [None; 2],
                triggers: [None; 2],
                held_keys: Vec::new(),
                key_releases: Vec::new(),
            })
        }
        Err((line, e)) => {
            tracing::warn!(path = %path.display(), line, "input script: refused, none is played: {e}");
            host
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct NoPad;

    impl Source for NoPad {
        fn pad(&mut self, _: usize) -> Option<PadState> {
            None
        }
        fn keys(&mut self) -> Vec<super::super::KeyState> {
            Vec::new()
        }
        fn rumbler(&self) -> super::super::Rumbler {
            Box::new(|_, _, _| {})
        }
    }

    fn scripted(text: &str) -> Scripted {
        Scripted {
            host: Box::new(NoPad),
            started: Instant::now(),
            ready_at: None,
            world_at: None,
            pending: parse(text).unwrap(),
            buttons: 0,
            releases: Vec::new(),
            sticks: [None; 2],
            triggers: [None; 2],
            held_keys: Vec::new(),
            key_releases: Vec::new(),
        }
    }

    #[test]
    fn a_held_button_outlasts_an_earlier_press_of_it() {
        // `down` holds the button until an `up`: the release a `press` of the
        // same button left pending must not let it go.
        let mut s = scripted("0s press A 1\n0s down A\n");
        s.advance();
        std::thread::sleep(Duration::from_millis(20));
        s.advance();
        assert_eq!(s.buttons & A, A);

        // A second press holds the button for its own time from when it is made.
        let mut s = scripted("0s press B 1\n0s press B 10000\n");
        s.advance();
        std::thread::sleep(Duration::from_millis(20));
        s.advance();
        assert_eq!(s.buttons & B, B);
    }

    #[test]
    fn key_press_injects_and_releases_direct_keyboard_keys() {
        let t0 = Instant::now();
        let mut s = scripted("0s key press ENTER 50\n0s key down RIGHT\n");
        s.advance_at(t0, 1, true, 0);
        let keys = s.keys();
        assert!(keys.iter().any(|k| k.virtual_key == 0x0D && k.scan_code == 0x1C));
        assert!(keys.iter().any(|k| k.virtual_key == 0x27 && k.scan_code == 0xE04D));
        s.advance_at(t0 + Duration::from_millis(60), 2, true, 0);
        let keys = s.keys();
        assert!(!keys.iter().any(|k| k.virtual_key == 0x0D));
        assert!(keys.iter().any(|k| k.virtual_key == 0x27));
    }

    #[test]
    fn ready_and_world_anchors_gate_execution() {
        let t0 = Instant::now();
        let mut s = scripted("r1s key down ENTER\nw2s key down DOWN\n");
        // Still holding input: neither anchor locks.
        s.advance_at(t0, 20, true, 1000);
        assert!(s.ready_at.is_none());
        assert!(s.world_at.is_none());
        assert!(s.keys().is_empty());

        // Preload finished, low draws: ready locks, world does not.
        s.advance_at(t0 + Duration::from_secs(1), 20, false, 12);
        assert!(s.ready_at.is_some());
        assert!(s.world_at.is_none());
        assert!(s.keys().is_empty());

        // +1s after ready: ENTER fires; draws >= 500 locks world.
        s.advance_at(t0 + Duration::from_secs(2), 50, false, 1500);
        assert!(s.world_at.is_some());
        assert!(s.keys().iter().any(|k| k.virtual_key == 0x0D));
        assert!(!s.keys().iter().any(|k| k.virtual_key == 0x28));

        // +2s after world: DOWN fires.
        s.advance_at(t0 + Duration::from_secs(4), 100, false, 1500);
        assert!(s.keys().iter().any(|k| k.virtual_key == 0x28));
    }

    #[test]
    fn loop_executes_movement_and_releases_cleanly_in_scripted() {
        let text = "\
w15s loop 20s every 10s {
    0s stick l 0.0 1.0
    0s down A
    0s key down W
    0s key down SHIFT
    0s stick r 0.0 0.0
    5s stick r 0.42 0.0
}
w35s stick l 0.0 0.0
w35s stick r 0.0 0.0
w35s up A
w35s key up W
w35s key up SHIFT
";
        let t0 = Instant::now();
        let mut s = scripted(text);
        // Lock ready + world at t0
        s.advance_at(t0, 20, false, 1000);
        assert!(s.world_at.is_some());
        assert_eq!(s.buttons & A, 0);
        assert!(s.sticks[0].is_none());

        // At w15s: loop starts, moving forward with sprint + W + SHIFT
        s.advance_at(t0 + Duration::from_secs(15), 200, false, 1200);
        assert_eq!(s.sticks[0], Some((0.0, 1.0)));
        assert_eq!(s.sticks[1], None);
        assert_eq!(s.buttons & A, A);
        assert!(s.keys().iter().any(|k| k.virtual_key == b'W'));
        assert!(s.keys().iter().any(|k| k.virtual_key == 0x10));

        // At w20s: right stick turns
        s.advance_at(t0 + Duration::from_secs(20), 300, false, 1200);
        assert_eq!(s.sticks[1], Some((0.42, 0.0)));

        // At w25s: cycle 2 resets right stick to center
        s.advance_at(t0 + Duration::from_secs(25), 400, false, 1200);
        assert_eq!(s.sticks[1], None);

        // At w35s: clean release
        s.advance_at(t0 + Duration::from_secs(35), 500, false, 1200);
        assert_eq!(s.sticks[0], None);
        assert_eq!(s.sticks[1], None);
        assert_eq!(s.buttons & A, 0);
        assert!(s.keys().is_empty());
    }

    #[test]
    fn backspace_long_press_parses_and_holds_vk_back() {
        let t0 = Instant::now();
        let mut s = scripted("r1s press B 5000\nr1s key press BACKSPACE 5000\n");
        s.advance_at(t0, 20, false, 0);
        s.advance_at(t0 + Duration::from_secs(1), 80, false, 0);
        assert_eq!(s.buttons & B, B);
        assert!(s.keys().iter().any(|k| k.virtual_key == 0x08 && k.scan_code == 0x0E));
        s.advance_at(t0 + Duration::from_millis(5500), 350, false, 0);
        assert_eq!(s.buttons & B, B);
        assert!(s.keys().iter().any(|k| k.virtual_key == 0x08));
        s.advance_at(t0 + Duration::from_secs(7), 440, false, 0);
        assert_eq!(s.buttons & B, 0);
        assert!(s.keys().is_empty());
    }
}
