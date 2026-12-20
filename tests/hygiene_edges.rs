//! Edge-case invariants for the public API: invalid Switch 2 modes must be
//! treated as "mode off", pure settings resolution must ignore flag files,
//! and the FFI must sanitize non-binary bool bytes coming from C/C# hosts.

use renhdrum::*;
use std::sync::Mutex;

/// Serializes the tests that touch the process-global nx2 mode.
static NX2_LOCK: Mutex<()> = Mutex::new(());

#[test]
fn nx2_invalid_mode_is_safe() {
    let _guard = NX2_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    // Modes other than 0/2 must not panic and must behave as "mode 2 off":
    // amplitudes at or below the 0.001 gate pass through instead of being zeroed.
    for mode in [1, 7] {
        renhdrum_set_nx2_mode(mode);
        assert_eq!(
            renhdrum::nx2::apply_dualsense_nx2(0.0005, 0.8),
            (0.0005, 0.8),
            "mode {mode} must pass amplitudes through untouched"
        );
        assert_eq!(
            renhdrum::nx2::apply_xbox_nx2(0.0005, 0.8),
            (0.0005, 0.8),
            "mode {mode} must pass amplitudes through untouched"
        );
    }
    renhdrum_set_nx2_mode(0);
    assert_eq!(renhdrum::nx2::get_nx2_mode(), 0);
}

#[test]
fn settings_resolve_pure_ignores_flag_files() {
    let dir = std::env::temp_dir().join(format!("renhdrum_hygiene_{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("create temp dir");
    let flag = dir.join(HdRumbleSettings::OFF_FLAG_FILE);
    std::fs::write(&flag, b"1").expect("write flag file");

    // read_flags = false: the flag file must be ignored, rumble stays enabled.
    let pure = HdRumbleSettings::resolve_with_dir(None, Some(&dir), false);
    assert!(
        pure.enabled,
        "resolve_with_dir(read_flags = false) must ignore {}",
        flag.display()
    );

    // read_flags = true: the same flag file disables rumble.
    let with_flags = HdRumbleSettings::resolve_with_dir(None, Some(&dir), true);
    assert!(!with_flags.enabled);

    let _ = std::fs::remove_file(&flag);
    let _ = std::fs::remove_dir(&dir);
}

#[test]
fn ffi_sanitizes_non_binary_bool_bytes() {
    // A C/C# host may hand a bool slot a byte that is neither 0x00 nor 0x01.
    let mut raw = [0u8; std::mem::size_of::<RenHdcConfig>()];
    raw[core::mem::offset_of!(RenHdcConfig, enable_hd_rumble)] = 0x02;
    let mut out = std::mem::MaybeUninit::<RenHdcSettings>::uninit();
    let rc = unsafe { renhdrum_settings_resolve_pure(raw.as_ptr().cast(), out.as_mut_ptr()) };
    assert_eq!(rc, RENHDRUM_OK);
    let resolved = unsafe { out.assume_init() };
    assert!(
        resolved.enabled,
        "byte 0x02 in a bool slot must decode as true"
    );
}
