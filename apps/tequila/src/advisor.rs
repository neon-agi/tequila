//! Startup hardware & driver health advisor for `tequila`.
//!
//! Checks (read-only, sub-millisecond, no admin required):
//! 1. Whether an NVIDIA GPU still has the default 512 MiB shader heap (`0x001ABC0F`),
//!    which can cause `0x887A0005` Device Lost crashes.
//! 2. Whether desktop RAM is running below its SMBIOS rated speed (XMP/EXPO off).
//!
//! Set `TEQUILA_NO_ADVISOR=1` to silence.

#[cfg(windows)]
pub fn check() {
    if std::env::var("TEQUILA_NO_ADVISOR").is_ok_and(|v| v.trim() == "1") {
        return;
    }

    // 1. NVIDIA shader heap check
    let own = std::env::current_exe()
        .ok()
        .and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
        .unwrap_or_else(|| "tequila.exe".to_owned());
    if let Some(heap_mb) = crate::nvprofile::query_heap_mb(&own) {
        if heap_mb.is_none_or(|mb| mb < 1024) {
            eprintln!("{}", tequila_core::i18n::text("advisor.nv_heap_warn"));
            eprintln!("{}", tequila_core::i18n::text("advisor.nv_heap_fix"));
        }
    }

    // 2. SMBIOS Type 17 RAM speed vs rated speed check (XMP/EXPO off detection)
    if let Some((configured, rated)) = check_ram_below_rated() {
        eprintln!("{}", tequila_core::i18n::format("advisor.ram_below_rated", &[&configured, &rated]));
    }

    // 3. Windows Power Saver plan warning
    if check_power_saver_active() {
        eprintln!(
            "WARNING: Windows Power Saver plan is active. Switch to Balanced or High Performance for lower frame-time jitter."
        );
    }

    // 4. Single-channel desktop RAM check
    if check_single_channel_desktop_ram() {
        eprintln!(
            "WARNING: Desktop memory appears to be running in single-channel mode (1 populated DIMM across >= 2 slots). Installing a matched pair significantly improves memory bandwidth."
        );
    }

    // 5. Intel 13th/14th-gen Raptor Lake microcode check (< 0x12B)
    if let Some(rev) = check_raptor_lake_microcode_old() {
        eprintln!(
            "WARNING: Intel 13th/14th-gen CPU microcode revision {rev:#x} is older than 0x12B. Update motherboard BIOS to prevent instability."
        );
    }
}

#[cfg(not(windows))]
pub fn check() {}

/// Reads SMBIOS Type 17 (Memory Device) tables via `GetSystemFirmwareTable('RSMB', 0)`.
/// Returns `Some((configured_mts, rated_mts))` if any populated DIMM is running
/// meaningfully below its rated speed (e.g., 2133 vs 3200 MT/s).
#[cfg(windows)]
fn read_smbios_tables() -> Option<Vec<u8>> {
    const RSMB: u32 = u32::from_be_bytes(*b"RSMB");
    unsafe extern "system" {
        fn GetSystemFirmwareTable(
            provider: u32,
            id: u32,
            buf: *mut u8,
            size: u32,
        ) -> u32;
    }
    let size = unsafe { GetSystemFirmwareTable(RSMB, 0, std::ptr::null_mut(), 0) };
    if !(16..=4 * 1024 * 1024).contains(&size) {
        return None;
    }
    let mut buf = vec![0u8; size as usize];
    let got = unsafe { GetSystemFirmwareTable(RSMB, 0, buf.as_mut_ptr(), size) };
    if got < 16 || got > size {
        return None;
    }
    buf.truncate(got as usize);
    Some(buf[8..].to_vec())
}

#[cfg(windows)]
fn check_ram_below_rated() -> Option<(u16, u16)> {
    parse_smbios_ram_below_rated(&read_smbios_tables()?)
}

#[cfg(windows)]
fn check_single_channel_desktop_ram() -> bool {
    parse_smbios_single_channel_desktop(&read_smbios_tables().unwrap_or_default())
}

fn parse_smbios_single_channel_desktop(data: &[u8]) -> bool {
    let mut i = 0usize;
    let mut total_slots = 0u32;
    let mut populated = 0u32;
    let mut any_soldered = false;
    while i + 4 <= data.len() {
        let kind = data[i];
        let len = data[i + 1] as usize;
        if len < 4 || i + len > data.len() {
            break;
        }
        if kind == 17 && len >= 0x13 {
            total_slots += 1;
            let mem_size = u16::from_le_bytes([data[i + 0x0C], data[i + 0x0D]]);
            let form_factor = data[i + 0x0E];
            let mem_type = data[i + 0x12];
            if form_factor == 0x0D || matches!(mem_type, 0x1D | 0x1E | 0x23) {
                any_soldered = true;
            }
            if mem_size != 0 && mem_size != 0xFFFF {
                populated += 1;
            }
        }
        let mut j = i + len;
        let mut terminated = false;
        while j + 1 < data.len() {
            if data[j] == 0 && data[j + 1] == 0 {
                j += 2;
                terminated = true;
                break;
            }
            j += 1;
        }
        if !terminated {
            break;
        }
        i = j;
    }
    !any_soldered && total_slots >= 2 && populated == 1
}

#[cfg(windows)]
fn check_power_saver_active() -> bool {
    let out = std::process::Command::new("powercfg")
        .arg("/getactivescheme")
        .output()
        .ok();
    out.is_some_and(|o| {
        let s = String::from_utf8_lossy(&o.stdout);
        is_power_saver_guid(&s)
    })
}

fn is_power_saver_guid(text: &str) -> bool {
    text.to_ascii_lowercase().contains("a1841308-3541-4fab-bc81-f71556f20b4a")
}

fn is_raptor_lake_old_microcode(family: u32, model: u32, rev: u32) -> bool {
    family == 6 && matches!(model, 0xB7 | 0xBA | 0xBF) && rev > 0 && rev < 0x12B
}

#[cfg(windows)]
fn check_raptor_lake_microcode_old() -> Option<u32> {
    let sig = std::arch::x86_64::__cpuid(1).eax;
    let base_family = (sig >> 8) & 0xF;
    let ext_family = (sig >> 20) & 0xFF;
    let family = if base_family == 0xF { base_family + ext_family } else { base_family };
    let base_model = (sig >> 4) & 0xF;
    let ext_model = (sig >> 16) & 0xF;
    let model = if matches!(base_family, 6 | 0xF) {
        (ext_model << 4) | base_model
    } else {
        base_model
    };
    if family != 6 || !matches!(model, 0xB7 | 0xBA | 0xBF) {
        return None;
    }
    let out = std::process::Command::new("reg")
        .args(["query", r"HKLM\HARDWARE\DESCRIPTION\System\CentralProcessor\0", "/v", "Update Revision"])
        .output()
        .ok()?;
    let text = String::from_utf8_lossy(&out.stdout);
    let hex = text.split_whitespace().last()?;
    let bytes: Vec<u8> = (0..hex.len().min(16))
        .step_by(2)
        .filter_map(|i| u8::from_str_radix(hex.get(i..i + 2)?, 16).ok())
        .collect();
    if bytes.len() < 8 {
        return None;
    }
    let rev = u32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]);
    is_raptor_lake_old_microcode(family, model, rev).then_some(rev)
}

/// Parses raw SMBIOS table bytes (after the 8-byte `RawSMBIOSData` header)
/// for Type 17 (Memory Device) entries running meaningfully below their rated
/// speed.
fn parse_smbios_ram_below_rated(data: &[u8]) -> Option<(u16, u16)> {
    let mut i = 0usize;
    let mut worst: Option<(u16, u16)> = None;
    while i + 4 <= data.len() {
        let kind = data[i];
        let len = data[i + 1] as usize;
        if len < 4 || i + len > data.len() {
            break;
        }
        // SMBIOS Type 17: Memory Device
        // Offset 0x0C: Size (u16; 0 = empty slot, 0xFFFF = unknown)
        // Offset 0x0E: Form Factor (u8; 0x0D = Row of chips / soldered)
        // Offset 0x12: Memory Type (u8; 0x1D = LPDDR3, 0x1E = LPDDR4, 0x23 = LPDDR5/5X)
        // Offset 0x15: Speed (rated MT/s, u16)
        // Offset 0x20: Configured Memory Speed (MT/s, u16, SMBIOS 2.7+)
        if kind == 17 && len >= 0x22 {
            let mem_size = u16::from_le_bytes([data[i + 0x0C], data[i + 0x0D]]);
            let form_factor = data[i + 0x0E];
            let mem_type = data[i + 0x12];
            let rated = u16::from_le_bytes([data[i + 0x15], data[i + 0x16]]);
            let configured = u16::from_le_bytes([data[i + 0x20], data[i + 0x21]]);
            let is_soldered_lpddr = form_factor == 0x0D || matches!(mem_type, 0x1D | 0x1E | 0x23);
            if mem_size != 0
                && mem_size != 0xFFFF
                && !is_soldered_lpddr
                && (2400..20000).contains(&rated)
                && (1600..7200).contains(&configured)
                && configured.saturating_add(200) < rated
            {
                worst = Some(match worst {
                    Some((c, r)) if c <= configured => (c, r),
                    _ => (configured, rated),
                });
            }
        }
        // Advance past formatted area + double-NUL string section.
        let mut j = i + len;
        let mut terminated = false;
        while j + 1 < data.len() {
            if data[j] == 0 && data[j + 1] == 0 {
                j += 2;
                terminated = true;
                break;
            }
            j += 1;
        }
        if !terminated {
            break;
        }
        i = j;
    }
    worst
}

#[cfg(test)]
mod tests {
    use super::{
        is_power_saver_guid, is_raptor_lake_old_microcode, parse_smbios_ram_below_rated,
        parse_smbios_single_channel_desktop,
    };

    #[test]
    fn advisor_power_single_channel_and_microcode_checks() {
        assert!(is_power_saver_guid("Power Scheme GUID: a1841308-3541-4fab-bc81-f71556f20b4a  (Power saver)"));
        assert!(!is_power_saver_guid("Power Scheme GUID: 381b4222-f694-41f0-9685-ff5bb260df2e  (Balanced)"));
        let mut single = type17(16384, 3200, 3200, b"DIMM1\0");
        single.extend_from_slice(&type17(0, 0, 0, b"DIMM2\0"));
        assert!(parse_smbios_single_channel_desktop(&single));
        let mut dual = type17(16384, 3200, 3200, b"DIMM1\0");
        dual.extend_from_slice(&type17(16384, 3200, 3200, b"DIMM2\0"));
        assert!(!parse_smbios_single_channel_desktop(&dual));
        assert!(is_raptor_lake_old_microcode(6, 0xB7, 0x129));
        assert!(!is_raptor_lake_old_microcode(6, 0xB7, 0x12B));
        assert!(!is_raptor_lake_old_microcode(6, 0x97, 0x100));
    }

    fn type17(mem_size: u16, rated: u16, configured: u16, strings: &[u8]) -> Vec<u8> {
        let mut t = vec![0u8; 0x28];
        t[0] = 17;
        t[1] = t.len() as u8;
        t[0x0C..0x0E].copy_from_slice(&mem_size.to_le_bytes());
        t[0x15..0x17].copy_from_slice(&rated.to_le_bytes());
        t[0x20..0x22].copy_from_slice(&configured.to_le_bytes());
        if strings.is_empty() {
            t.extend_from_slice(&[0, 0]);
        } else {
            t.extend_from_slice(strings);
            t.push(0);
        }
        t
    }

    #[test]
    fn detects_xmp_off_and_picks_slowest_populated_dimm() {
        let mut table = Vec::new();
        // Type 0 header with a string section before Type 17 entries.
        table.extend_from_slice(&[0, 8, 0, 0, 0, 0, 0, 0]);
        table.extend_from_slice(b"BIOS\0\0");
        // Populated DIMM at rated speed (3200/3200): no warning.
        table.extend_from_slice(&type17(16384, 3200, 3200, b"DIMM_A1\0"));
        assert_eq!(parse_smbios_ram_below_rated(&table), None);

        // Add two underclocked DIMMs: 2666/3600 and 2133/3200 -> reports slowest (2133, 3200).
        table.extend_from_slice(&type17(16384, 3600, 2666, b"DIMM_A2\0"));
        table.extend_from_slice(&type17(16384, 3200, 2133, b"DIMM_B2\0"));
        assert_eq!(parse_smbios_ram_below_rated(&table), Some((2133, 3200)));
    }

    #[test]
    fn ignores_empty_and_unknown_size_slots() {
        let mut table = Vec::new();
        table.extend_from_slice(&type17(0, 3200, 2133, &[]));
        table.extend_from_slice(&type17(0xFFFF, 3200, 2133, &[]));
        assert_eq!(parse_smbios_ram_below_rated(&table), None);
    }

    #[test]
    fn ignores_out_of_range_configured_speeds_without_overflowing() {
        for configured in [u16::MAX - 100, u16::MAX] {
            let table = type17(16384, 3200, configured, &[]);
            assert_eq!(parse_smbios_ram_below_rated(&table), None);
        }
    }

    #[test]
    fn handles_truncated_and_malformed_tables_without_panicking() {
        assert_eq!(parse_smbios_ram_below_rated(&[]), None);
        assert_eq!(parse_smbios_ram_below_rated(&[17, 2, 0, 0]), None);
        assert_eq!(parse_smbios_ram_below_rated(&[17, 0x28, 0, 0, 0, 0]), None);
        // Valid Type 17 header without double-NUL terminator terminates cleanly.
        let mut unterminated = type17(16384, 3200, 2133, &[]);
        unterminated.pop();
        assert_eq!(parse_smbios_ram_below_rated(&unterminated), Some((2133, 3200)));
    }

    #[test]
    fn ignores_soldered_lpddr5x_strix_halo_straps() {
        let mut chip = type17(8192, 8532, 8000, b"LPDDR5X\0");
        chip[0x0E] = 0x0D; // Row of chips (soldered)
        chip[0x12] = 0x23; // LPDDR5
        assert_eq!(parse_smbios_ram_below_rated(&chip), None);
        // Even if BIOS omits LPDDR5 type code, 8000 MT/s is never JEDEC XMP-off desktop RAM.
        let high_strap = type17(8192, 8532, 8000, &[]);
        assert_eq!(parse_smbios_ram_below_rated(&high_strap), None);
    }
}
