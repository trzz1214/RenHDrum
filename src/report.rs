//! Privacy-safe text report for bug reports (`renhdrum_report_write`).
//!
//! The report only contains the DLL version, the ABI sizes, the supported-device table and the
//! names of override flags with a set/unset marker. It never contains user names, machine names,
//! serial numbers, full environment values or personal paths.
#![allow(clippy::missing_safety_doc)]

use std::ffi::CStr;
use std::fmt::Write as _;
use std::os::raw::c_char;

use crate::device::{renhdrum_supported_devices, RenHdcSupportedDevice};
use crate::ffi::{
    ffi_guard, RenHdcConfig, RenHdcSettings, RENHDRUM_ERR_INTERNAL, RENHDRUM_ERR_INVALID_ARG,
    RENHDRUM_ERR_NULL_PTR, RENHDRUM_OK, RENHDRUM_VERSION,
};
use crate::options::RenHdcOption;
use crate::settings::HdRumbleSettings as Hs;

/// Override flag files of the core (file names only; a file is `present` when it exists).
const FLAG_FILES: &[&str] = &[
    Hs::OFF_FLAG_FILE,
    Hs::USB_INTERVAL_FLAG_FILE,
    Hs::BLUETOOTH_LEVEL_FLAG_FILE,
    Hs::USB_NO_QUEUE_FLAG_FILE,
    Hs::USB_PAUSE_FLAG_FILE,
    Hs::ENVELOPE_5MS_FLAG_FILE,
    Hs::FREQUENCY_IN_PACKET_FLAG_FILE,
    Hs::FREQUENCY_BOTH_BANDS_FLAG_FILE,
    Hs::BT_AFTER_INPUT_FLAG_FILE,
    Hs::CRISP_NOTES_FLAG_FILE,
    Hs::BT_CRISP_NOTES_FLAG_FILE,
    Hs::BT_FAST_FLAG_FILE,
    Hs::SYNC_FLAG_FILE,
    Hs::CLICK_FLAG_FILE,
    Hs::SYNC_BLUETOOTH_FLAG_FILE,
];

fn present(b: bool) -> &'static str {
    if b {
        "present"
    } else {
        "absent"
    }
}

fn replace_case(haystack: &str, needle: &str, replacement: &str, case_insensitive: bool) -> String {
    if needle.is_empty() {
        return haystack.to_string();
    }
    if !case_insensitive {
        return haystack.replace(needle, replacement);
    }
    let h_chars: Vec<(usize, char)> = haystack.char_indices().collect();
    let n_lower: Vec<char> = needle.chars().flat_map(|c| c.to_lowercase()).collect();
    if n_lower.is_empty() {
        return haystack.to_string();
    }
    let mut out = String::with_capacity(haystack.len());
    let mut i = 0;
    while i < h_chars.len() {
        let mut matched = true;
        let mut h_idx = i;
        let mut n_idx = 0;
        while n_idx < n_lower.len() {
            if h_idx >= h_chars.len() {
                matched = false;
                break;
            }
            let lc: Vec<char> = h_chars[h_idx].1.to_lowercase().collect();
            if n_idx + lc.len() > n_lower.len()
                || lc.as_slice() != &n_lower[n_idx..n_idx + lc.len()]
            {
                matched = false;
                break;
            }
            n_idx += lc.len();
            h_idx += 1;
        }
        if matched {
            out.push_str(replacement);
            i = h_idx;
        } else {
            out.push(h_chars[i].1);
            i += 1;
        }
    }
    out
}

fn redact_profile_segments(input: &str) -> String {
    let mut out = input.to_string();
    for marker in ["\\users\\", "/users/", "/home/"] {
        loop {
            let lower = out.to_ascii_lowercase();
            let Some(pos) = lower.find(marker) else {
                break;
            };
            let start = if marker == "\\users\\" && pos >= 2 && out.as_bytes()[pos - 1] == b':' {
                pos - 2
            } else {
                pos
            };
            let after = pos + marker.len();
            let end = out[after..]
                .find(['\\', '/'])
                .map_or(out.len(), |off| after + off);
            if end == after {
                break;
            }
            out.replace_range(start..end, "<profile>");
        }
    }
    out
}

fn redact_path_with_vars(path: &str, vars: &[(&str, String)], case_insensitive: bool) -> String {
    let mut sorted: Vec<(&str, &str)> = vars
        .iter()
        .filter(|(_, v)| !v.is_empty())
        .map(|(r, v)| (*r, v.as_str()))
        .collect();
    sorted.sort_by_key(|a| std::cmp::Reverse(a.1.len()));

    let mut out = path.to_string();
    for (repl, val) in sorted {
        out = replace_case(&out, val, repl, case_insensitive);
    }
    out = redact_profile_segments(&out);
    out = replace_case(&out, "\\appdata\\", "\\<config-data>\\", true);
    out = replace_case(&out, "/appdata/", "/<config-data>/", true);
    out
}

fn redact_path(path: &str) -> String {
    let mut vars: Vec<(&str, String)> = Vec::new();
    for (name, repl, min_len) in [
        ("APPDATA", "<config>", 1usize),
        ("LOCALAPPDATA", "<local>", 1),
        ("USERPROFILE", "<profile>", 1),
        ("HOME", "<profile>", 1),
        ("COMPUTERNAME", "<host>", 4),
        ("USERNAME", "<redacted>", 4),
        ("USER", "<redacted>", 4),
    ] {
        if let Ok(val) = std::env::var(name) {
            if val.len() >= min_len {
                vars.push((repl, val));
            }
        }
    }
    redact_path_with_vars(path, &vars, cfg!(windows))
}

/// Override flags the core reads from the environment. Only the name and a set/unset marker are
/// reported, never the value.
const OVERRIDE_FLAGS: &[&str] = &[
    "RENHDRUM_TRACE_DIR",
    "RENHDRUM_MOTOR_LABEL",
    "RENHDRUM_SPK_LABEL",
    "RENHDRUM_TRI_LABEL",
];

fn flag_state(name: &str) -> &'static str {
    if std::env::var_os(name).is_some() {
        "set"
    } else {
        "unset"
    }
}

fn caps_text(caps: u32) -> String {
    const NAMES: &[(u32, &str)] = &[
        (1 << 0, "usb"),
        (1 << 1, "bt"),
        (1 << 2, "hd-rumble"),
        (1 << 3, "audio-haptics"),
        (1 << 4, "erm-4"),
        (1 << 5, "erm-2"),
        (1 << 6, "triggers"),
        (1 << 7, "speaker"),
        (1 << 8, "experimental"),
        (1 << 9, "hw-verified"),
    ];
    let parts: Vec<&str> = NAMES
        .iter()
        .filter(|(bit, _)| caps & bit != 0)
        .map(|(_, n)| *n)
        .collect();
    parts.join(",")
}

/// Builds the report text (pure, no file access).
pub(crate) fn build_report() -> String {
    let mut s = String::new();
    let _ = writeln!(s, "RenHDrum report");
    let _ = writeln!(
        s,
        "dll_version: {}.{}.{} (0x{:06X})",
        (RENHDRUM_VERSION >> 16) & 0xFF,
        (RENHDRUM_VERSION >> 8) & 0xFF,
        RENHDRUM_VERSION & 0xFF,
        RENHDRUM_VERSION
    );
    let _ = writeln!(s, "abi_major: {}", RENHDRUM_VERSION >> 16);
    let _ = writeln!(
        s,
        "sizeof: config={} settings={} option={} device_info={}",
        std::mem::size_of::<RenHdcConfig>(),
        std::mem::size_of::<RenHdcSettings>(),
        std::mem::size_of::<RenHdcOption>(),
        std::mem::size_of::<crate::device::RenHdcDeviceInfo>()
    );
    let _ = writeln!(s, "os: {}", std::env::consts::OS);
    let _ = writeln!(s, "arch: {}", std::env::consts::ARCH);

    let mut count = 0i32;
    let mut stride = 0i32;
    let table = unsafe { renhdrum_supported_devices(&mut count, &mut stride) };
    let _ = writeln!(s, "supported_devices: {count}");
    if !table.is_null() && count > 0 {
        let rows: &[RenHdcSupportedDevice] =
            unsafe { std::slice::from_raw_parts(table, count as usize) };
        for r in rows {
            let name = if r.name.is_null() {
                ""
            } else {
                unsafe { CStr::from_ptr(r.name) }.to_str().unwrap_or("")
            };
            let _ = writeln!(
                s,
                "  {:04X}:{:04X} {} [{}]",
                r.vid,
                r.pid,
                name,
                caps_text(r.capabilities)
            );
        }
    }

    let _ = writeln!(s, "override_flags:");
    for f in OVERRIDE_FLAGS {
        let _ = writeln!(s, "  {f}: {}", flag_state(f));
    }
    let _ = writeln!(s, "settings_files:");
    let flag_dir = std::env::current_exe()
        .ok()
        .and_then(|e| e.parent().map(|p| p.to_path_buf()))
        .unwrap_or_else(|| std::path::PathBuf::from("."));
    let _ = writeln!(
        s,
        "  flag_files_dir: {}",
        redact_path(&flag_dir.to_string_lossy())
    );
    let _ = writeln!(
        s,
        "  renhdrum.ini: {}",
        present(Hs::flag_file_exists_in("renhdrum.ini", None))
    );
    let settings_present = crate::ipc::settings_file_path().is_some_and(|p| p.is_file());
    let _ = writeln!(s, "  renhdrum-settings.txt: {}", present(settings_present));
    for f in FLAG_FILES {
        let _ = writeln!(s, "  {f}: {}", present(Hs::flag_file_exists_in(f, None)));
    }
    s
}

/// Writes a privacy-safe plain-text report to `path` (UTF-8, overwritten). Returns `RENHDRUM_OK`,
/// `RENHDRUM_ERR_NULL_PTR` (NULL path) or `RENHDRUM_ERR_INVALID_ARG` (path not UTF-8 or not
/// writable).
///
/// # Safety
/// `path` must be NULL or a valid NUL-terminated string.
#[no_mangle]
pub unsafe extern "C" fn renhdrum_report_write(path: *const c_char) -> i32 {
    ffi_guard(RENHDRUM_ERR_INTERNAL, || {
        if path.is_null() {
            return RENHDRUM_ERR_NULL_PTR;
        }
        let Ok(p) = CStr::from_ptr(path).to_str() else {
            return RENHDRUM_ERR_INVALID_ARG;
        };
        if p.is_empty() {
            return RENHDRUM_ERR_INVALID_ARG;
        }
        match std::fs::write(p, build_report()) {
            Ok(()) => RENHDRUM_OK,
            Err(_) => RENHDRUM_ERR_INVALID_ARG,
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::CString;

    #[test]
    fn report_has_version_and_devices() {
        let r = build_report();
        assert!(r.contains(&format!("(0x{RENHDRUM_VERSION:06X})")));
        assert!(r.contains("054C:0CE6"));
        assert!(r.contains("sizeof: config="));
        assert!(r.contains("flag_files_dir: "));
        assert!(r.contains("renhdrum.ini: "));
        assert!(r.contains("renhdrum-settings.txt: "));
        assert!(r.contains("hdrumble_off: "));
    }

    #[test]
    fn redact_path_hides_personal_segments() {
        let vars = vec![
            ("<config>", r"C:\Users\Alice\AppData\Roaming".to_string()),
            ("<profile>", r"C:\Users\Alice".to_string()),
            ("<redacted>", "Alice".to_string()),
        ];
        assert_eq!(
            redact_path_with_vars(r"C:\Users\Alice\Games\Demo", &vars, true),
            r"<profile>\Games\Demo"
        );
        assert_eq!(
            redact_path_with_vars(r"C:\Users\Alice\AppData\Roaming\RenHDrum", &vars, true),
            r"<config>\RenHDrum"
        );
        let red_win = redact_path_with_vars(r"D:\Users\Bob\Games", &[], true).to_lowercase();
        assert_eq!(red_win, r"<profile>\games");
        let red_unix = redact_path_with_vars("/home/bob/games", &[], false);
        assert_eq!(red_unix, "<profile>/games");
    }

    #[test]
    fn report_has_no_personal_data() {
        let r = build_report().to_lowercase();
        for var in [
            "USERNAME",
            "USERPROFILE",
            "COMPUTERNAME",
            "APPDATA",
            "USER",
            "HOME",
        ] {
            assert!(!r.contains(&var.to_lowercase()), "report mentions {var}");
            if let Ok(v) = std::env::var(var) {
                let v = v.to_lowercase();
                if v.len() >= 4 {
                    assert!(!r.contains(&v), "report leaks value of {var}");
                }
            }
        }
        assert!(!r.contains("c:\\users"));
    }

    #[test]
    fn report_write_null_and_bad_path() {
        assert_eq!(
            unsafe { renhdrum_report_write(std::ptr::null()) },
            RENHDRUM_ERR_NULL_PTR
        );
        let empty = CString::new("").unwrap();
        assert_eq!(
            unsafe { renhdrum_report_write(empty.as_ptr()) },
            RENHDRUM_ERR_INVALID_ARG
        );
    }

    #[test]
    fn report_write_creates_file() {
        let mut p = std::env::temp_dir();
        p.push("renhdrum-report-test.txt");
        let c = CString::new(p.to_str().unwrap()).unwrap();
        assert_eq!(unsafe { renhdrum_report_write(c.as_ptr()) }, RENHDRUM_OK);
        let body = std::fs::read_to_string(&p).unwrap();
        assert!(body.starts_with("RenHDrum report"));
        let _ = std::fs::remove_file(&p);
    }
}
