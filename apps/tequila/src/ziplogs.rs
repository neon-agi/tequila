//! `tequila zip-logs`: bundles the latest logs and settings into a single `.zip`
//! with the Windows username stripped out for safe bug reporting.

use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result};

fn sanitize_text(input: &str) -> String {
    let mut out = input.to_owned();
    if let Ok(user) = std::env::var("USERNAME") {
        if user.len() >= 2 {
            out = out.replace(&format!("C:\\Users\\{user}"), "C:\\Users\\<user>");
            out = out.replace(&format!("c:\\users\\{user}"), "c:\\users\\<user>");
            out = out.replace(&format!("C:/Users/{user}"), "C:/Users/<user>");
        }
    }
    out
}

fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &b in data {
        crc ^= u32::from(b);
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    !crc
}

/// Writes a standard uncompressed (Store) ZIP file containing `(name, bytes)` entries.
/// The text of a log or settings file whatever its encoding: UTF-16 by its
/// byte order mark (LE or BE), UTF-8 without its mark, and anything else as
/// UTF-8 with the bytes that are not UTF-8 replaced, so no file is left out of
/// the zip for its encoding. A UTF-16 file cut off after an odd byte ends
/// in U+FFFD for it.
fn decode_text(bytes: &[u8]) -> String {
    let utf16 = |rest: &[u8], word: fn([u8; 2]) -> u16| {
        let words = rest.chunks_exact(2).map(|c| word([c[0], c[1]]));
        let mut text: String = char::decode_utf16(words)
            .map(|c| c.unwrap_or('\u{FFFD}'))
            .collect();
        if !rest.len().is_multiple_of(2) {
            text.push('\u{FFFD}');
        }
        text
    };
    match bytes {
        [0xFF, 0xFE, rest @ ..] => utf16(rest, u16::from_le_bytes),
        [0xFE, 0xFF, rest @ ..] => utf16(rest, u16::from_be_bytes),
        [0xEF, 0xBB, 0xBF, rest @ ..] => String::from_utf8_lossy(rest).into_owned(),
        _ => String::from_utf8_lossy(bytes).into_owned(),
    }
}

/// Adds the file at `path`, decoded ([`decode_text`]) and redacted
/// ([`sanitize_text`]), to `entries` as `zip_name`; a file that cannot be
/// read is left out.
fn add_text_file(entries: &mut Vec<(String, Vec<u8>)>, zip_name: String, path: &Path) {
    if let Ok(bytes) = fs::read(path) {
        let clean = sanitize_text(&decode_text(&bytes));
        entries.push((zip_name, clean.into_bytes()));
    }
}

const PIPELINE_NOTES: [&str; 2] = ["driver-faults.txt", "warm-bad.txt"];
const RECIPES_FILE: &str = "created-pipelines.bin";
const RECIPES_TAG: &[u8; 8] = b"VICPSOS1";
const RECIPES_TAKEN: usize = 8000;
const RECIPES_MAX: u64 = 256 << 20;

fn last_recipes(bytes: &[u8], most: usize) -> Option<Vec<u8>> {
    let records = bytes.strip_prefix(RECIPES_TAG)?;
    let mut starts = Vec::new();
    let mut at = 0;
    while let Some((len, rest)) = records[at..].split_first_chunk::<4>() {
        let len = u32::from_le_bytes(*len) as usize;
        if len > rest.len() {
            break;
        }
        starts.push(at);
        at += 4 + len;
    }
    let from = *starts.get(starts.len().saturating_sub(most))?;
    Some([RECIPES_TAG.as_slice(), &records[from..at]].concat())
}

fn deflated_raw(data: &[u8]) -> Option<Vec<u8>> {
    if data.is_empty() {
        return None;
    }
    let mut deflate = zlib_rs::Deflate::new(6, false, 15);
    let mut out = vec![0u8; data.len().saturating_sub(1)];
    if out.is_empty() {
        return None;
    }
    let mut in_pos = 0usize;
    let mut out_pos = 0usize;
    loop {
        match deflate.compress(&data[in_pos..], &mut out[out_pos..], zlib_rs::DeflateFlush::Finish) {
            Ok(zlib_rs::Status::StreamEnd) => {
                let written = deflate.total_out() as usize;
                out.truncate(written);
                return (written < data.len()).then_some(out);
            }
            Ok(zlib_rs::Status::Ok) => {
                let next_in = deflate.total_in() as usize;
                let next_out = deflate.total_out() as usize;
                if next_in == in_pos && next_out == out_pos {
                    return None;
                }
                in_pos = next_in;
                out_pos = next_out;
            }
            _ => return None,
        }
    }
}

/// Writes a standard ZIP file, using raw DEFLATE (method 8) whenever smaller
/// and Store (method 0) otherwise.
fn write_zip(dest: &Path, entries: &[(String, Vec<u8>)]) -> Result<()> {
    let mut f = File::create(dest).with_context(|| format!("creating {}", dest.display()))?;
    let mut central = Vec::new();
    let mut offset = 0u32;

    for (name, data) in entries {
        let name_bytes = name.as_bytes();
        let crc = crc32(data);
        let size = data.len() as u32;
        let packed = deflated_raw(data);
        let method: u16 = if packed.is_some() { 8 } else { 0 };
        let stored = packed.as_deref().unwrap_or(data);
        let packed_size = stored.len() as u32;

        // Local file header
        let mut local = Vec::with_capacity(30 + name_bytes.len());
        local.extend_from_slice(&0x0403_4B50u32.to_le_bytes());
        local.extend_from_slice(&20u16.to_le_bytes()); // version needed
        local.extend_from_slice(&0u16.to_le_bytes()); // flags
        local.extend_from_slice(&method.to_le_bytes());
        local.extend_from_slice(&0u16.to_le_bytes()); // mod time
        local.extend_from_slice(&0u16.to_le_bytes()); // mod date
        local.extend_from_slice(&crc.to_le_bytes());
        local.extend_from_slice(&packed_size.to_le_bytes());
        local.extend_from_slice(&size.to_le_bytes());
        local.extend_from_slice(&(name_bytes.len() as u16).to_le_bytes());
        local.extend_from_slice(&0u16.to_le_bytes()); // extra len
        local.extend_from_slice(name_bytes);

        f.write_all(&local)?;
        f.write_all(stored)?;

        // Central directory header
        central.extend_from_slice(&0x0201_4B50u32.to_le_bytes());
        central.extend_from_slice(&20u16.to_le_bytes()); // version made by
        central.extend_from_slice(&20u16.to_le_bytes()); // version needed
        central.extend_from_slice(&0u16.to_le_bytes()); // flags
        central.extend_from_slice(&method.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes()); // mod time
        central.extend_from_slice(&0u16.to_le_bytes()); // mod date
        central.extend_from_slice(&crc.to_le_bytes());
        central.extend_from_slice(&packed_size.to_le_bytes());
        central.extend_from_slice(&size.to_le_bytes());
        central.extend_from_slice(&(name_bytes.len() as u16).to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes()); // extra len
        central.extend_from_slice(&0u16.to_le_bytes()); // comment len
        central.extend_from_slice(&0u16.to_le_bytes()); // disk start
        central.extend_from_slice(&0u16.to_le_bytes()); // internal attrs
        central.extend_from_slice(&0u32.to_le_bytes()); // external attrs
        central.extend_from_slice(&offset.to_le_bytes());
        central.extend_from_slice(name_bytes);

        offset = offset.wrapping_add((local.len() + stored.len()) as u32);
    }

    let cd_offset = offset;
    let cd_size = central.len() as u32;
    f.write_all(&central)?;

    // End of central directory record
    let count = entries.len() as u16;
    f.write_all(&0x0605_4B50u32.to_le_bytes())?;
    f.write_all(&0u16.to_le_bytes())?;
    f.write_all(&0u16.to_le_bytes())?;
    f.write_all(&count.to_le_bytes())?;
    f.write_all(&count.to_le_bytes())?;
    f.write_all(&cd_size.to_le_bytes())?;
    f.write_all(&cd_offset.to_le_bytes())?;
    f.write_all(&0u16.to_le_bytes())?;
    Ok(())
}

pub fn run() -> Result<()> {
    let exe = std::env::current_exe().context("locating tequila.exe")?;
    let bin_dir = exe.parent().unwrap_or_else(|| Path::new("."));
    let root = bin_dir.parent().unwrap_or(bin_dir);

    let mut entries: Vec<(String, Vec<u8>)> = Vec::new();
    // Which build packed the zip, first so a report cannot be read without
    // one (the same version the `--version` line prints).
    entries.push((
        "version.txt".to_owned(),
        format!("tequila {}\n", option_env!("TEQUILA_VERSION").unwrap_or("source")).into_bytes(),
    ));
    let mut add_file = |zip_name: String, path: &Path| add_text_file(&mut entries, zip_name, path);

    // 1. logs\*.log beside tequila
    for dir in [root.join("logs"), bin_dir.join("logs")] {
        if let Ok(rd) = fs::read_dir(&dir) {
            for ent in rd.flatten() {
                let p = ent.path();
                if p.is_file() && p.extension().is_some_and(|e| e.eq_ignore_ascii_case("log")) {
                    if let Some(name) = p.file_name().map(|n| n.to_string_lossy().into_owned()) {
                        add_file(format!("logs/{name}"), &p);
                    }
                }
            }
        }
    }

    // 2. options.ini & controls.ini
    for name in ["options.ini", "controls.ini"] {
        let p = root.join(name);
        if p.is_file() {
            add_file(name.to_owned(), &p);
        }
    }

    // 3. data\*\crashes.log & settings.ini
    let data_dir = std::env::var_os("TEQUILA_DATA_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| root.join("data"));
    if let Ok(rd) = fs::read_dir(&data_dir) {
        for ent in rd.flatten() {
            let sub = ent.path();
            if sub.is_dir() {
                let title_id = sub.file_name().unwrap_or_default().to_string_lossy();
                for fname in ["crashes.log", "settings.ini"] {
                    let p = sub.join(fname);
                    if p.is_file() {
                        add_file(format!("data/{title_id}/{fname}"), &p);
                    }
                }
            }
        }
    }

    // 4. Pipeline diagnostics and tail of created-pipelines.bin
    let pipe_dir = std::env::var_os("TEQUILA_PIPELINE_CACHE_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| root.join("cache").join("pipelines"));
    for name in PIPELINE_NOTES {
        let p = pipe_dir.join(name);
        if p.is_file() {
            add_file(format!("cache/pipelines/{name}"), &p);
        }
    }
    let recipes_path = pipe_dir.join(RECIPES_FILE);
    if recipes_path.is_file()
        && fs::metadata(&recipes_path).is_ok_and(|m| m.len() <= RECIPES_MAX)
        && let Some(last) = fs::read(&recipes_path).ok().and_then(|b| last_recipes(&b, RECIPES_TAKEN))
    {
        entries.push(("cache/pipelines/created-pipelines-last.bin".to_owned(), last));
    }

    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let out_dir = if root.join("logs").is_dir() {
        root.join("logs")
    } else {
        root.to_path_buf()
    };
    let zip_path = out_dir.join(format!("tequila-logs-{stamp}.zip"));
    write_zip(&zip_path, &entries)?;

    for (name, _) in &entries {
        println!("in the zip: {name}");
    }
    if entries.is_empty() {
        println!("No log files found yet.");
    }
    let kb = fs::metadata(&zip_path).map_or(0, |m| m.len()).div_ceil(1024);
    println!("Logs zipped ({kb} KB, Windows username stripped): {}", zip_path.display());
    Ok(())
}

#[cfg(test)]
mod encoding_tests {
    use super::{add_text_file, decode_text};

    /// A play.log written as UTF-16 LE (with its byte order mark) goes into
    /// the zip, decoded, with the profile path in it redacted. It was left
    /// out before: `fs::read_to_string` refused it and nothing said so.
    #[test]
    fn a_utf16_play_log_is_included_and_redacted() {
        let user = std::env::var("USERNAME").expect("USERNAME, which the redaction reads");
        assert!(user.len() >= 2, "a USERNAME the redaction acts on");
        let text = format!(r"INFO mods: C:\Users\{user}\Tequila\bin\tequila.exe")
            + "\r\nERROR device removed\r\n";
        let mut bytes = vec![0xFF, 0xFE];
        bytes.extend(text.encode_utf16().flat_map(u16::to_le_bytes));
        let dir = std::env::temp_dir().join(format!("tequila-ziplogs-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("a scratch folder");
        let path = dir.join("play.log");
        std::fs::write(&path, &bytes).expect("the log written");
        let mut entries = Vec::new();
        add_text_file(&mut entries, "logs/play.log".to_owned(), &path);
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(entries.len(), 1, "the log is in the zip");
        let got = String::from_utf8(entries[0].1.clone()).expect("UTF-8 in the zip");
        assert_eq!(
            got,
            r"INFO mods: C:\Users\<user>\Tequila\bin\tequila.exe".to_owned()
                + "\r\nERROR device removed\r\n"
        );
    }

    #[test]
    fn every_encoding_decodes() {
        let be: Vec<u8> = [0xFE, 0xFF]
            .into_iter()
            .chain("é ok".encode_utf16().flat_map(u16::to_be_bytes))
            .collect();
        assert_eq!(decode_text(&be), "é ok", "UTF-16 BE");
        // Cut off after an odd byte, and a lone surrogate: each a U+FFFD.
        assert_eq!(
            decode_text(&[0xFF, 0xFE, b'o', 0, b'k', 0, b'!']),
            "ok\u{FFFD}"
        );
        assert_eq!(decode_text(&[0xFF, 0xFE, 0x00, 0xD8, b'a', 0]), "\u{FFFD}a");
        assert_eq!(
            decode_text(b"\xEF\xBB\xBFkey = 1"),
            "key = 1",
            "UTF-8 without its mark"
        );
        assert_eq!(decode_text("plain é".as_bytes()), "plain é");
        // A code-page byte (0xE9, é in Windows-1252) is replaced, the rest kept.
        assert_eq!(
            decode_text(b"caf\xE9 crash at +0x19f4f58"),
            "caf\u{FFFD} crash at +0x19f4f58"
        );
    }

    #[test]
    fn deflated_raw_round_trips_and_shrinks_logs() {
        let sample = "2026-12-25 INFO sample repetitive log line for compression check\n"
            .repeat(200)
            .into_bytes();
        let packed = super::deflated_raw(&sample).expect("compressible log");
        assert!(packed.len() < sample.len() / 5);
        let mut infl = zlib_rs::Inflate::new(false, 15);
        let mut out = vec![0u8; sample.len() + 64];
        let status = infl.decompress(&packed, &mut out, zlib_rs::InflateFlush::Finish).expect("inflate");
        assert_eq!(status, zlib_rs::Status::StreamEnd);
        assert_eq!(&out[..infl.total_out() as usize], sample.as_slice());
    }

    #[test]
    fn last_recipes_keeps_only_whole_trailing_records() {
        let mut bytes = super::RECIPES_TAG.to_vec();
        for body in [b"one".as_slice(), b"two", b"three"] {
            bytes.extend_from_slice(&(body.len() as u32).to_le_bytes());
            bytes.extend_from_slice(body);
        }
        let tail = super::last_recipes(&bytes, 2).expect("tail");
        let mut expected = super::RECIPES_TAG.to_vec();
        for body in [b"two".as_slice(), b"three"] {
            expected.extend_from_slice(&(body.len() as u32).to_le_bytes());
            expected.extend_from_slice(body);
        }
        assert_eq!(tail, expected);
        assert_eq!(super::last_recipes(&bytes[..bytes.len() - 1], 1), {
            let mut e = super::RECIPES_TAG.to_vec();
            e.extend_from_slice(&3u32.to_le_bytes());
            e.extend_from_slice(b"two");
            Some(e)
        });
    }
}
