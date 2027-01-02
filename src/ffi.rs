//! The C interface (`renhdrum_*`), for C, C++, C# and other languages.
//!
//! The matching header is `include/renhdrum.h`. From Rust, prefer the safe types in the other modules.

#![allow(clippy::missing_safety_doc)]

use crate::nintendo2::joycon2::{JoyCon2Rumble, JOYCON2_REPORT_SIZE};
use crate::valve::tone::{ToneKind, ValveTone, TONE_MAX_SIZE};
use std::slice;

use crate::backend::NintendoHdEngine;
use crate::dualsense::{
    hd_haptics_speaker_block, hd_haptics_trigger_block, pack_ds5_effects_state, route_sound,
    touch_look, DualSenseBtPacker, DualSenseHapticsDsp, DualSenseTriggerEffect,
    DualSenseTriggerInput, DualSenseTriggerProfile, DualSenseTriggerProfileConfig, SoundClass,
    TouchInfo, DS5_BT36_REPORT_SIZE, DS5_BT_HAPTICS_REPORT_SIZE, DS5_EFFECTS_STATE_SIZE,
    RENHDRUM_ROUTE_MAIN,
};
use crate::encoding::amfm::HdAmFmEncoding;
use crate::encoding::click::{HdClickEncoding, HdClickKind, HdClickSide};
use crate::encoding::crisp_notes::{HdCrispNotes, HdSideSample};
use crate::encoding::standard::{hd_encode_packet, hd_encode_side};
use crate::nintendo2::{Pro2Rumble, PRO2_REPORT_SIZE};
use crate::preset::{HdRumblePreset, HdRumblePresetKind};
use crate::settings::{HdRumbleSettings, RumbleConfigController};
use crate::valve::{
    build_valve_grip_mode_off, ValveGripState, VALVE_GRIP_FORMAT_MULAW_4K,
    VALVE_GRIP_FORMAT_MULAW_8K, VALVE_GRIP_MODE_REPORT_COUNT, VALVE_GRIP_MODE_REPORT_SIZE,
    VALVE_GRIP_REPORT_SIZE,
};
use crate::xbox::{XboxRumbleMapper, XboxRumbleTuning};

pub const RENHDRUM_VERSION: u32 = 0x000903; // 0.9.3

pub const RENHDRUM_OK: i32 = 0;
pub const RENHDRUM_ERR_NULL_PTR: i32 = -1;
pub const RENHDRUM_ERR_INVALID_ARG: i32 = -2;
pub const RENHDRUM_ERR_DECODE_FAILED: i32 = -3;
pub const RENHDRUM_ERR_ABI_MISMATCH: i32 = -4;
pub const RENHDRUM_ERR_INTERNAL: i32 = -5;

/// Lock a mutex, recovering the data if a previous holder panicked (engine must not go silent).
pub(crate) fn lock_recover<T>(m: &std::sync::Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

#[inline]
pub(crate) fn ffi_guard<T>(fallback: T, f: impl FnOnce() -> T) -> T {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).unwrap_or(fallback)
}

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RenHdcSettings {
    pub enabled: bool,
    pub usb_interval_ms: i32,
    /// 1-4 (1 = default when config is NULL; the Standard preset / options set 4).
    pub bluetooth_level: i32,
    pub usb_auto_slow: bool,
    pub sync_to_input: bool,
    pub click_pulse: bool,
    pub sync_bluetooth: bool,
    pub usb_no_queue: bool,
    pub usb_pause_ms: i32,
    pub envelope_5ms: bool,
    pub frequency_in_packet: bool,
    pub frequency_both_bands: bool,
    pub bt_after_input: bool,
    pub crisp_notes: bool,
    pub bt_crisp_notes: bool,
    pub bt_fast: bool,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RenHdcConfig {
    pub enable_hd_rumble: bool,
    pub hd_rumble_usb_interval_ms: i32,
    pub hd_rumble_bluetooth_level: i32,
    pub hd_rumble_usb_auto_slow: bool,
    pub hd_rumble_experimental_usb_no_queue: bool,
    pub hd_rumble_experimental_envelope_5ms: bool,
    pub hd_rumble_experimental_frequency_in_packet: bool,
    pub hd_rumble_experimental_frequency_both_bands: bool,
    pub hd_rumble_experimental_bt_after_input: bool,
    pub hd_rumble_experimental_bt_fast: bool,
    pub hd_rumble_experimental_crisp_notes: bool,
    pub hd_rumble_experimental_bt_crisp_notes: bool,
    pub hd_rumble_experimental_sync_to_input: bool,
    pub hd_rumble_experimental_click_pulse: bool,
    pub hd_rumble_experimental_sync_bluetooth: bool,
    pub hd_rumble_sync_auto_slow: bool,
    pub strong_rumble: f32,
    pub weak_rumble: f32,
    pub enable_rumble: bool,
    pub enable_adaptive_triggers: bool,
    pub enable_dualsense_haptics: bool,
    pub dualsense_haptics_volume: i32,
    pub dualsense_crisp_notes: bool,
    pub dualsense_bt_crisp_notes: bool,
    pub dualsense_hd_haptics_off: bool,
    pub xbox_trigger_rumble_off: bool,
}

impl From<&HdRumbleSettings> for RenHdcSettings {
    fn from(s: &HdRumbleSettings) -> Self {
        Self {
            enabled: s.enabled,
            usb_interval_ms: s.usb_interval_ms,
            bluetooth_level: s.bluetooth_level,
            usb_auto_slow: s.usb_auto_slow,
            sync_to_input: s.sync_to_input,
            click_pulse: s.click_pulse,
            sync_bluetooth: s.sync_bluetooth,
            usb_no_queue: s.usb_no_queue,
            usb_pause_ms: s.usb_pause_ms,
            envelope_5ms: s.envelope_5ms,
            frequency_in_packet: s.frequency_in_packet,
            frequency_both_bands: s.frequency_both_bands,
            bt_after_input: s.bt_after_input,
            crisp_notes: s.crisp_notes,
            bt_crisp_notes: s.bt_crisp_notes,
            bt_fast: s.bt_fast,
        }
    }
}

impl From<&RenHdcSettings> for HdRumbleSettings {
    fn from(s: &RenHdcSettings) -> Self {
        Self {
            enabled: s.enabled,
            enabled_source: "c_abi".to_string(),
            usb_interval_ms: s.usb_interval_ms,
            usb_interval_source: "c_abi".to_string(),
            bluetooth_level: s.bluetooth_level,
            bluetooth_level_source: "c_abi".to_string(),
            usb_auto_slow: s.usb_auto_slow,
            sync_to_input: s.sync_to_input,
            sync_to_input_source: "c_abi".to_string(),
            click_pulse: s.click_pulse,
            click_pulse_source: "c_abi".to_string(),
            sync_bluetooth: s.sync_bluetooth,
            sync_bluetooth_source: "c_abi".to_string(),
            usb_no_queue: s.usb_no_queue,
            usb_no_queue_source: "c_abi".to_string(),
            usb_pause_ms: s.usb_pause_ms,
            usb_pause_source: "c_abi".to_string(),
            envelope_5ms: s.envelope_5ms,
            envelope_5ms_source: "c_abi".to_string(),
            frequency_in_packet: s.frequency_in_packet,
            frequency_in_packet_source: "c_abi".to_string(),
            frequency_both_bands: s.frequency_both_bands,
            frequency_both_bands_source: "c_abi".to_string(),
            bt_after_input: s.bt_after_input,
            bt_after_input_source: "c_abi".to_string(),
            crisp_notes: s.crisp_notes,
            crisp_notes_source: "c_abi".to_string(),
            bt_crisp_notes: s.bt_crisp_notes,
            bt_crisp_notes_source: "c_abi".to_string(),
            bt_fast: s.bt_fast,
            bt_fast_source: "c_abi".to_string(),
        }
    }
}

impl From<&RenHdcConfig> for RumbleConfigController {
    fn from(c: &RenHdcConfig) -> Self {
        Self {
            enable_hd_rumble: c.enable_hd_rumble,
            hd_rumble_usb_interval_ms: c.hd_rumble_usb_interval_ms,
            hd_rumble_bluetooth_level: c.hd_rumble_bluetooth_level,
            hd_rumble_usb_auto_slow: c.hd_rumble_usb_auto_slow,
            hd_rumble_experimental_usb_no_queue: c.hd_rumble_experimental_usb_no_queue,
            hd_rumble_experimental_envelope_5ms: c.hd_rumble_experimental_envelope_5ms,
            hd_rumble_experimental_frequency_in_packet: c
                .hd_rumble_experimental_frequency_in_packet,
            hd_rumble_experimental_frequency_both_bands: c
                .hd_rumble_experimental_frequency_both_bands,
            hd_rumble_experimental_bt_after_input: c.hd_rumble_experimental_bt_after_input,
            hd_rumble_experimental_bt_fast: c.hd_rumble_experimental_bt_fast,
            hd_rumble_experimental_crisp_notes: c.hd_rumble_experimental_crisp_notes,
            hd_rumble_experimental_bt_crisp_notes: c.hd_rumble_experimental_bt_crisp_notes,
            hd_rumble_experimental_sync_to_input: c.hd_rumble_experimental_sync_to_input,
            hd_rumble_experimental_click_pulse: c.hd_rumble_experimental_click_pulse,
            hd_rumble_experimental_sync_bluetooth: c.hd_rumble_experimental_sync_bluetooth,
            hd_rumble_sync_auto_slow: c.hd_rumble_sync_auto_slow,
            strong_rumble: c.strong_rumble,
            weak_rumble: c.weak_rumble,
            enable_rumble: c.enable_rumble,
            enable_adaptive_triggers: c.enable_adaptive_triggers,
            enable_dualsense_haptics: c.enable_dualsense_haptics,
            dualsense_haptics_volume: c.dualsense_haptics_volume,
            dualsense_crisp_notes: c.dualsense_crisp_notes,
            dualsense_bt_crisp_notes: c.dualsense_bt_crisp_notes,
            dualsense_hd_haptics_off: c.dualsense_hd_haptics_off,
            xbox_trigger_rumble_off: c.xbox_trigger_rumble_off,
        }
    }
}

impl From<&RumbleConfigController> for RenHdcConfig {
    fn from(c: &RumbleConfigController) -> Self {
        Self {
            enable_hd_rumble: c.enable_hd_rumble,
            hd_rumble_usb_interval_ms: c.hd_rumble_usb_interval_ms,
            hd_rumble_bluetooth_level: c.hd_rumble_bluetooth_level,
            hd_rumble_usb_auto_slow: c.hd_rumble_usb_auto_slow,
            hd_rumble_experimental_usb_no_queue: c.hd_rumble_experimental_usb_no_queue,
            hd_rumble_experimental_envelope_5ms: c.hd_rumble_experimental_envelope_5ms,
            hd_rumble_experimental_frequency_in_packet: c
                .hd_rumble_experimental_frequency_in_packet,
            hd_rumble_experimental_frequency_both_bands: c
                .hd_rumble_experimental_frequency_both_bands,
            hd_rumble_experimental_bt_after_input: c.hd_rumble_experimental_bt_after_input,
            hd_rumble_experimental_bt_fast: c.hd_rumble_experimental_bt_fast,
            hd_rumble_experimental_crisp_notes: c.hd_rumble_experimental_crisp_notes,
            hd_rumble_experimental_bt_crisp_notes: c.hd_rumble_experimental_bt_crisp_notes,
            hd_rumble_experimental_sync_to_input: c.hd_rumble_experimental_sync_to_input,
            hd_rumble_experimental_click_pulse: c.hd_rumble_experimental_click_pulse,
            hd_rumble_experimental_sync_bluetooth: c.hd_rumble_experimental_sync_bluetooth,
            hd_rumble_sync_auto_slow: c.hd_rumble_sync_auto_slow,
            strong_rumble: c.strong_rumble,
            weak_rumble: c.weak_rumble,
            enable_rumble: c.enable_rumble,
            enable_adaptive_triggers: c.enable_adaptive_triggers,
            enable_dualsense_haptics: c.enable_dualsense_haptics,
            dualsense_haptics_volume: c.dualsense_haptics_volume,
            dualsense_crisp_notes: c.dualsense_crisp_notes,
            dualsense_bt_crisp_notes: c.dualsense_bt_crisp_notes,
            dualsense_hd_haptics_off: c.dualsense_hd_haptics_off,
            xbox_trigger_rumble_off: c.xbox_trigger_rumble_off,
        }
    }
}

// ---------------------------------------------------------------------------
// Byte-safe decoding of host-supplied (C/C#) config structs.
//
// A host may store any byte at all in a `bool` slot; reading such bytes
// directly as `bool` is undefined behaviour unless the value is 0 or 1. The
// mirrors below have the identical `repr(C)` layout but use `u8` for every
// flag, so any byte pattern decodes legally; conversion normalises with
// `!= 0`. Field order must match the originals exactly (const asserts +
// round-trip unit test below catch any drift).
// ---------------------------------------------------------------------------

#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub(crate) struct RawRenHdcConfig {
    pub enable_hd_rumble: u8,
    pub hd_rumble_usb_interval_ms: i32,
    pub hd_rumble_bluetooth_level: i32,
    pub hd_rumble_usb_auto_slow: u8,
    pub hd_rumble_experimental_usb_no_queue: u8,
    pub hd_rumble_experimental_envelope_5ms: u8,
    pub hd_rumble_experimental_frequency_in_packet: u8,
    pub hd_rumble_experimental_frequency_both_bands: u8,
    pub hd_rumble_experimental_bt_after_input: u8,
    pub hd_rumble_experimental_bt_fast: u8,
    pub hd_rumble_experimental_crisp_notes: u8,
    pub hd_rumble_experimental_bt_crisp_notes: u8,
    pub hd_rumble_experimental_sync_to_input: u8,
    pub hd_rumble_experimental_click_pulse: u8,
    pub hd_rumble_experimental_sync_bluetooth: u8,
    pub hd_rumble_sync_auto_slow: u8,
    pub strong_rumble: f32,
    pub weak_rumble: f32,
    pub enable_rumble: u8,
    pub enable_adaptive_triggers: u8,
    pub enable_dualsense_haptics: u8,
    pub dualsense_haptics_volume: i32,
    pub dualsense_crisp_notes: u8,
    pub dualsense_bt_crisp_notes: u8,
    pub dualsense_hd_haptics_off: u8,
    pub xbox_trigger_rumble_off: u8,
}

#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub(crate) struct RawRenHdcSettings {
    pub enabled: u8,
    pub usb_interval_ms: i32,
    pub bluetooth_level: i32,
    pub usb_auto_slow: u8,
    pub sync_to_input: u8,
    pub click_pulse: u8,
    pub sync_bluetooth: u8,
    pub usb_no_queue: u8,
    pub usb_pause_ms: i32,
    pub envelope_5ms: u8,
    pub frequency_in_packet: u8,
    pub frequency_both_bands: u8,
    pub bt_after_input: u8,
    pub crisp_notes: u8,
    pub bt_crisp_notes: u8,
    pub bt_fast: u8,
}

const _: () =
    assert!(std::mem::size_of::<RawRenHdcConfig>() == std::mem::size_of::<RenHdcConfig>());
const _: () =
    assert!(std::mem::size_of::<RawRenHdcSettings>() == std::mem::size_of::<RenHdcSettings>());

impl From<RawRenHdcConfig> for RenHdcConfig {
    fn from(r: RawRenHdcConfig) -> Self {
        Self {
            enable_hd_rumble: r.enable_hd_rumble != 0,
            hd_rumble_usb_interval_ms: r.hd_rumble_usb_interval_ms,
            hd_rumble_bluetooth_level: r.hd_rumble_bluetooth_level,
            hd_rumble_usb_auto_slow: r.hd_rumble_usb_auto_slow != 0,
            hd_rumble_experimental_usb_no_queue: r.hd_rumble_experimental_usb_no_queue != 0,
            hd_rumble_experimental_envelope_5ms: r.hd_rumble_experimental_envelope_5ms != 0,
            hd_rumble_experimental_frequency_in_packet: r
                .hd_rumble_experimental_frequency_in_packet
                != 0,
            hd_rumble_experimental_frequency_both_bands: r
                .hd_rumble_experimental_frequency_both_bands
                != 0,
            hd_rumble_experimental_bt_after_input: r.hd_rumble_experimental_bt_after_input != 0,
            hd_rumble_experimental_bt_fast: r.hd_rumble_experimental_bt_fast != 0,
            hd_rumble_experimental_crisp_notes: r.hd_rumble_experimental_crisp_notes != 0,
            hd_rumble_experimental_bt_crisp_notes: r.hd_rumble_experimental_bt_crisp_notes != 0,
            hd_rumble_experimental_sync_to_input: r.hd_rumble_experimental_sync_to_input != 0,
            hd_rumble_experimental_click_pulse: r.hd_rumble_experimental_click_pulse != 0,
            hd_rumble_experimental_sync_bluetooth: r.hd_rumble_experimental_sync_bluetooth != 0,
            hd_rumble_sync_auto_slow: r.hd_rumble_sync_auto_slow != 0,
            strong_rumble: r.strong_rumble,
            weak_rumble: r.weak_rumble,
            enable_rumble: r.enable_rumble != 0,
            enable_adaptive_triggers: r.enable_adaptive_triggers != 0,
            enable_dualsense_haptics: r.enable_dualsense_haptics != 0,
            dualsense_haptics_volume: r.dualsense_haptics_volume,
            dualsense_crisp_notes: r.dualsense_crisp_notes != 0,
            dualsense_bt_crisp_notes: r.dualsense_bt_crisp_notes != 0,
            dualsense_hd_haptics_off: r.dualsense_hd_haptics_off != 0,
            xbox_trigger_rumble_off: r.xbox_trigger_rumble_off != 0,
        }
    }
}

impl From<RawRenHdcSettings> for RenHdcSettings {
    fn from(r: RawRenHdcSettings) -> Self {
        Self {
            enabled: r.enabled != 0,
            usb_interval_ms: r.usb_interval_ms,
            bluetooth_level: r.bluetooth_level,
            usb_auto_slow: r.usb_auto_slow != 0,
            sync_to_input: r.sync_to_input != 0,
            click_pulse: r.click_pulse != 0,
            sync_bluetooth: r.sync_bluetooth != 0,
            usb_no_queue: r.usb_no_queue != 0,
            usb_pause_ms: r.usb_pause_ms,
            envelope_5ms: r.envelope_5ms != 0,
            frequency_in_packet: r.frequency_in_packet != 0,
            frequency_both_bands: r.frequency_both_bands != 0,
            bt_after_input: r.bt_after_input != 0,
            crisp_notes: r.crisp_notes != 0,
            bt_crisp_notes: r.bt_crisp_notes != 0,
            bt_fast: r.bt_fast != 0,
        }
    }
}

/// Reads a host-supplied `RenHdcConfig` through the `u8` mirror: any byte in a
/// `bool` slot decodes legally, flags normalise with `!= 0`.
pub(crate) unsafe fn read_config_sanitized(ptr: *const RenHdcConfig) -> RenHdcConfig {
    let raw = std::ptr::read_unaligned(ptr.cast::<RawRenHdcConfig>());
    raw.into()
}

/// Reads a host-supplied `RenHdcSettings` through the `u8` mirror: any byte in a
/// `bool` slot decodes legally, flags normalise with `!= 0`.
pub(crate) unsafe fn read_settings_sanitized(ptr: *const RenHdcSettings) -> RenHdcSettings {
    let raw = std::ptr::read_unaligned(ptr.cast::<RawRenHdcSettings>());
    raw.into()
}

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RenHdSideSample {
    pub amp_low: f32,
    pub freq_low: f32,
    pub amp_high: f32,
    pub freq_high: f32,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RenHdClickSide {
    pub kind: i32, // 0 = DualResonance3Pulse, 1 = SingleWaveResonance
    pub res_high_code: i32,
    pub res_low_code: i32,
    pub pulse1_code: i32,
    pub pulse2_code: i32,
    pub res_high_off: bool,
    pub res_low_off: bool,
    pub pulse1_off: bool,
    pub pulse2_off: bool,
    pub amp7: i32,
    pub freq7: i32,
    pub freq_is_high: bool,
}

#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub(crate) struct RawRenHdClickSide {
    pub kind: i32,
    pub res_high_code: i32,
    pub res_low_code: i32,
    pub pulse1_code: i32,
    pub pulse2_code: i32,
    pub res_high_off: u8,
    pub res_low_off: u8,
    pub pulse1_off: u8,
    pub pulse2_off: u8,
    pub amp7: i32,
    pub freq7: i32,
    pub freq_is_high: u8,
}

const _: () =
    assert!(std::mem::size_of::<RawRenHdClickSide>() == std::mem::size_of::<RenHdClickSide>());

impl From<RawRenHdClickSide> for RenHdClickSide {
    fn from(r: RawRenHdClickSide) -> Self {
        Self {
            kind: r.kind,
            res_high_code: r.res_high_code,
            res_low_code: r.res_low_code,
            pulse1_code: r.pulse1_code,
            pulse2_code: r.pulse2_code,
            res_high_off: r.res_high_off != 0,
            res_low_off: r.res_low_off != 0,
            pulse1_off: r.pulse1_off != 0,
            pulse2_off: r.pulse2_off != 0,
            amp7: r.amp7,
            freq7: r.freq7,
            freq_is_high: r.freq_is_high != 0,
        }
    }
}

/// Reads a host-supplied `RenHdClickSide` through the `u8` mirror: any byte in a
/// `bool` slot decodes legally, flags normalise with `!= 0`.
pub(crate) unsafe fn read_click_side_sanitized(ptr: *const RenHdClickSide) -> RenHdClickSide {
    let raw = std::ptr::read_unaligned(ptr.cast::<RawRenHdClickSide>());
    raw.into()
}

#[no_mangle]
pub extern "C" fn renhdrum_version() -> u32 {
    RENHDRUM_VERSION
}

fn check_abi_inner(
    header_version: u32,
    sizeof_config: u32,
    sizeof_settings: u32,
    sizeof_option: u32,
    sizeof_device_info: u32,
) -> Result<(), String> {
    if (header_version >> 16) != (RENHDRUM_VERSION >> 16) || header_version > RENHDRUM_VERSION {
        return Err(format!(
            "header version 0x{header_version:06X} is not usable with DLL version 0x{RENHDRUM_VERSION:06X}"
        ));
    }
    let exact_sizes = [
        (
            "RenHdcConfig",
            sizeof_config,
            std::mem::size_of::<RenHdcConfig>(),
        ),
        (
            "RenHdcSettings",
            sizeof_settings,
            std::mem::size_of::<RenHdcSettings>(),
        ),
    ];
    for (name, host, dll) in exact_sizes {
        if host as usize != dll {
            return Err(format!(
                "sizeof({name}) is {host} in the host header but {dll} in the DLL (must match exactly)"
            ));
        }
    }
    let min_sizes = [
        (
            "RenHdcOption",
            sizeof_option,
            std::mem::size_of::<crate::options::RenHdcOption>(),
        ),
        (
            "RenHdcDeviceInfo",
            sizeof_device_info,
            std::mem::size_of::<crate::device::RenHdcDeviceInfo>(),
        ),
    ];
    for (name, host, dll) in min_sizes {
        if dll < host as usize {
            return Err(format!(
                "sizeof({name}) is {host} in the host header but {dll} in the DLL (DLL must be >= host)"
            ));
        }
    }
    Ok(())
}

/// Checks that a host built against `renhdrum.h` can use this DLL: same major, header not newer
/// than the DLL, exact `sizeof` for `RenHdcConfig`/`RenHdcSettings`, and DLL `sizeof` >= host
/// for `RenHdcOption`/`RenHdcDeviceInfo`. Returns `RENHDRUM_OK` or `RENHDRUM_ERR_ABI_MISMATCH`
/// (reason written to stderr). Use via `RENHDRUM_CHECK_ABI()`.
#[no_mangle]
pub extern "C" fn renhdrum_check_abi(
    header_version: u32,
    sizeof_config: u32,
    sizeof_settings: u32,
    sizeof_option: u32,
    sizeof_device_info: u32,
) -> i32 {
    ffi_guard(RENHDRUM_ERR_ABI_MISMATCH, || {
        match check_abi_inner(
            header_version,
            sizeof_config,
            sizeof_settings,
            sizeof_option,
            sizeof_device_info,
        ) {
            Ok(()) => RENHDRUM_OK,
            Err(why) => {
                eprintln!("renhdrum: ABI mismatch: {why}");
                RENHDRUM_ERR_ABI_MISMATCH
            }
        }
    })
}

#[no_mangle]
pub unsafe extern "C" fn renhdrum_settings_default(out_settings: *mut RenHdcSettings) -> i32 {
    ffi_guard(RENHDRUM_ERR_INTERNAL, || {
        if out_settings.is_null() {
            return RENHDRUM_ERR_NULL_PTR;
        }
        let defaults = HdRumbleSettings::default_settings();
        *out_settings = RenHdcSettings::from(&defaults);
        RENHDRUM_OK
    })
}

#[no_mangle]
pub unsafe extern "C" fn renhdrum_settings_resolve(
    config: *const RenHdcConfig,
    out_settings: *mut RenHdcSettings,
) -> i32 {
    ffi_guard(RENHDRUM_ERR_INTERNAL, || {
        if out_settings.is_null() {
            return RENHDRUM_ERR_NULL_PTR;
        }
        let app = crate::ipc::app_config();
        let c_opt = if let Some(ref a) = app {
            Some(RumbleConfigController::from(a))
        } else if !config.is_null() {
            Some(RumbleConfigController::from(&read_config_sanitized(config)))
        } else {
            None
        };
        let resolved = HdRumbleSettings::resolve(c_opt.as_ref());
        *out_settings = RenHdcSettings::from(&resolved);
        RENHDRUM_OK
    })
}

#[no_mangle]
pub unsafe extern "C" fn renhdrum_settings_resolve_pure(
    config: *const RenHdcConfig,
    out_settings: *mut RenHdcSettings,
) -> i32 {
    ffi_guard(RENHDRUM_ERR_INTERNAL, || {
        if out_settings.is_null() {
            return RENHDRUM_ERR_NULL_PTR;
        }
        let c_opt = if config.is_null() {
            None
        } else {
            Some(RumbleConfigController::from(&read_config_sanitized(config)))
        };
        let resolved = HdRumbleSettings::resolve_with_dir(c_opt.as_ref(), None, false);
        *out_settings = RenHdcSettings::from(&resolved);
        RENHDRUM_OK
    })
}

#[no_mangle]
pub unsafe extern "C" fn renhdrum_preset_apply(kind: i32, config: *mut RenHdcConfig) -> i32 {
    ffi_guard(RENHDRUM_ERR_INTERNAL, || {
        if config.is_null() {
            return RENHDRUM_ERR_NULL_PTR;
        }
        let preset_kind = match kind {
            0 => HdRumblePresetKind::Standard,
            1 => HdRumblePresetKind::Crisp,
            2 => HdRumblePresetKind::Custom,
            _ => return RENHDRUM_ERR_INVALID_ARG,
        };
        let mut controller = RumbleConfigController::from(&read_config_sanitized(config));
        HdRumblePreset::apply(preset_kind, &mut controller);
        *config = RenHdcConfig::from(&controller);
        RENHDRUM_OK
    })
}

#[no_mangle]
pub unsafe extern "C" fn renhdrum_preset_detect(
    config: *const RenHdcConfig,
    out_kind: *mut i32,
) -> i32 {
    ffi_guard(RENHDRUM_ERR_INTERNAL, || {
        if config.is_null() || out_kind.is_null() {
            return RENHDRUM_ERR_NULL_PTR;
        }
        let controller = RumbleConfigController::from(&read_config_sanitized(config));
        let detected = HdRumblePreset::detect(&controller);
        *out_kind = detected as i32;
        RENHDRUM_OK
    })
}

#[no_mangle]
pub unsafe extern "C" fn renhdrum_encode_standard_side(
    low_freq: f32,
    low_amp: f32,
    high_freq: f32,
    high_amp: f32,
    out_bytes4: *mut u8,
) -> i32 {
    ffi_guard(RENHDRUM_ERR_INTERNAL, || {
        if out_bytes4.is_null() {
            return RENHDRUM_ERR_NULL_PTR;
        }
        let dst = slice::from_raw_parts_mut(out_bytes4, 4);
        let mut buf = [0u8; 4];
        hd_encode_side(&mut buf, low_amp, low_freq, high_amp, high_freq);
        dst.copy_from_slice(&buf);
        RENHDRUM_OK
    })
}

#[no_mangle]
pub unsafe extern "C" fn renhdrum_encode_standard_packet(
    left_lf: f32,
    left_la: f32,
    left_hf: f32,
    left_ha: f32,
    right_lf: f32,
    right_la: f32,
    right_hf: f32,
    right_ha: f32,
    out_bytes8: *mut u8,
) -> i32 {
    ffi_guard(RENHDRUM_ERR_INTERNAL, || {
        if out_bytes8.is_null() {
            return RENHDRUM_ERR_NULL_PTR;
        }
        let dst = slice::from_raw_parts_mut(out_bytes8, 8);
        let mut buf = [0u8; 8];
        hd_encode_packet(
            left_lf, left_la, left_hf, left_ha, right_lf, right_la, right_hf, right_ha, &mut buf,
        );
        dst.copy_from_slice(&buf);
        RENHDRUM_OK
    })
}

#[no_mangle]
pub unsafe extern "C" fn renhdrum_amfm_game_amplitude(code: i32, out_amp: *mut f32) -> i32 {
    ffi_guard(RENHDRUM_ERR_INTERNAL, || {
        if out_amp.is_null() {
            return RENHDRUM_ERR_NULL_PTR;
        }
        match HdAmFmEncoding::game_amplitude(code) {
            Ok(amp) => {
                *out_amp = amp;
                RENHDRUM_OK
            }
            Err(_) => RENHDRUM_ERR_INVALID_ARG,
        }
    })
}

#[no_mangle]
pub extern "C" fn renhdrum_amfm_code(game_amp: f32) -> i32 {
    ffi_guard(0, || HdAmFmEncoding::code(game_amp))
}

#[no_mangle]
pub extern "C" fn renhdrum_amfm_freq7(high: i32, freq: f32) -> i32 {
    ffi_guard(0, || HdAmFmEncoding::freq7(high != 0, freq))
}

#[no_mangle]
pub extern "C" fn renhdrum_amfm_amp7(game_amplitude: f32) -> i32 {
    ffi_guard(0, || HdAmFmEncoding::amp7(game_amplitude))
}

#[no_mangle]
pub extern "C" fn renhdrum_amfm_preset_code(high: i32, freq7: i32) -> i32 {
    ffi_guard(0, || HdAmFmEncoding::preset_code(high != 0, freq7))
}

#[no_mangle]
pub unsafe extern "C" fn renhdrum_amfm_pack_three(
    lo0: i32,
    hi0: i32,
    lo1: i32,
    hi1: i32,
    lo2: i32,
    hi2: i32,
    out_val: *mut u32,
) -> i32 {
    ffi_guard(RENHDRUM_ERR_INTERNAL, || {
        if out_val.is_null() {
            return RENHDRUM_ERR_NULL_PTR;
        }
        match HdAmFmEncoding::pack_three(lo0, hi0, lo1, hi1, lo2, hi2) {
            Ok(val) => {
                *out_val = val;
                RENHDRUM_OK
            }
            Err(_) => RENHDRUM_ERR_INVALID_ARG,
        }
    })
}

#[no_mangle]
pub unsafe extern "C" fn renhdrum_amfm_pack_three_7bit(
    high: i32,
    is_fm: i32,
    value7: i32,
    lo1: i32,
    hi1: i32,
    lo2: i32,
    hi2: i32,
    out_val: *mut u32,
) -> i32 {
    ffi_guard(RENHDRUM_ERR_INTERNAL, || {
        if out_val.is_null() {
            return RENHDRUM_ERR_NULL_PTR;
        }
        match HdAmFmEncoding::pack_three_7bit(high != 0, is_fm != 0, value7, lo1, hi1, lo2, hi2) {
            Ok(val) => {
                *out_val = val;
                RENHDRUM_OK
            }
            Err(_) => RENHDRUM_ERR_INVALID_ARG,
        }
    })
}

#[no_mangle]
pub unsafe extern "C" fn renhdrum_amfm_pack_two_14bit(
    high: i32,
    freq7: i32,
    amp7: i32,
    other0: i32,
    lo1: i32,
    hi1: i32,
    out_val: *mut u32,
) -> i32 {
    ffi_guard(RENHDRUM_ERR_INTERNAL, || {
        if out_val.is_null() {
            return RENHDRUM_ERR_NULL_PTR;
        }
        match HdAmFmEncoding::pack_two_14bit(high != 0, freq7, amp7, other0, lo1, hi1) {
            Ok(val) => {
                *out_val = val;
                RENHDRUM_OK
            }
            Err(_) => RENHDRUM_ERR_INVALID_ARG,
        }
    })
}

#[no_mangle]
pub unsafe extern "C" fn renhdrum_amfm_pack_two_14bit_level(
    high: i32,
    freq7: i32,
    game_amplitude: f32,
    other0: i32,
    lo1: i32,
    hi1: i32,
    out_val: *mut u32,
) -> i32 {
    ffi_guard(RENHDRUM_ERR_INTERNAL, || {
        if out_val.is_null() {
            return RENHDRUM_ERR_NULL_PTR;
        }
        match HdAmFmEncoding::pack_two_14bit_level(
            high != 0,
            freq7,
            game_amplitude,
            other0,
            lo1,
            hi1,
        ) {
            Ok(val) => {
                *out_val = val;
                RENHDRUM_OK
            }
            Err(_) => RENHDRUM_ERR_INVALID_ARG,
        }
    })
}

#[no_mangle]
pub unsafe extern "C" fn renhdrum_amfm_pack_two_14bit_reach(
    high: i32,
    freq7: i32,
    game_amplitude: f32,
    reach_code: i32,
    other_amplitude: f32,
    lo1: i32,
    hi1: i32,
    out_val: *mut u32,
) -> i32 {
    ffi_guard(RENHDRUM_ERR_INTERNAL, || {
        if out_val.is_null() {
            return RENHDRUM_ERR_NULL_PTR;
        }
        match HdAmFmEncoding::pack_two_14bit_reach(
            high != 0,
            freq7,
            game_amplitude,
            reach_code,
            other_amplitude,
            lo1,
            hi1,
        ) {
            Ok(val) => {
                *out_val = val;
                RENHDRUM_OK
            }
            Err(_) => RENHDRUM_ERR_INVALID_ARG,
        }
    })
}

#[no_mangle]
pub unsafe extern "C" fn renhdrum_amfm_is_three_sample_side(in_bytes4: *const u8) -> i32 {
    ffi_guard(0, || {
        if in_bytes4.is_null() {
            return 0;
        }
        let slice = slice::from_raw_parts(in_bytes4, 4);
        if HdAmFmEncoding::is_three_sample_side(slice) {
            1
        } else {
            0
        }
    })
}

#[no_mangle]
pub extern "C" fn renhdrum_click_amp4(amplitude: f32) -> i32 {
    ffi_guard(0, || HdClickEncoding::amp4(amplitude))
}

#[no_mangle]
pub extern "C" fn renhdrum_click_amp7(amplitude: f32) -> i32 {
    ffi_guard(0, || HdClickEncoding::amp7(amplitude))
}

#[no_mangle]
pub unsafe extern "C" fn renhdrum_click_build_packet(
    amp_l: f32,
    amp_r: f32,
    out_packet10: *mut u8,
) -> i32 {
    ffi_guard(RENHDRUM_ERR_INTERNAL, || {
        if out_packet10.is_null() {
            return RENHDRUM_ERR_NULL_PTR;
        }
        let packet = slice::from_raw_parts_mut(out_packet10, 10);
        let any = HdClickEncoding::build_click_packet(packet, amp_l, amp_r);
        if any {
            1
        } else {
            0
        }
    })
}

#[no_mangle]
pub unsafe extern "C" fn renhdrum_click_encode_side(
    side: *const RenHdClickSide,
    out_bytes4: *mut u8,
) -> i32 {
    ffi_guard(RENHDRUM_ERR_INTERNAL, || {
        if side.is_null() || out_bytes4.is_null() {
            return RENHDRUM_ERR_NULL_PTR;
        }
        let s = read_click_side_sanitized(side);
        let click_side = HdClickSide {
            kind: if s.kind == 1 {
                HdClickKind::SingleWaveResonance
            } else {
                HdClickKind::DualResonance3Pulse
            },
            res_high_code: s.res_high_code,
            res_low_code: s.res_low_code,
            pulse1_code: s.pulse1_code,
            pulse2_code: s.pulse2_code,
            res_high_off: s.res_high_off,
            res_low_off: s.res_low_off,
            pulse1_off: s.pulse1_off,
            pulse2_off: s.pulse2_off,
            amp7: s.amp7,
            freq7: s.freq7,
            freq_is_high: s.freq_is_high,
        };
        let dst = slice::from_raw_parts_mut(out_bytes4, 4);
        HdClickEncoding::hd_encode_side_click(dst, &click_side);
        RENHDRUM_OK
    })
}

#[no_mangle]
pub unsafe extern "C" fn renhdrum_click_decode_side(
    in_bytes4: *const u8,
    out_side: *mut RenHdClickSide,
) -> i32 {
    ffi_guard(RENHDRUM_ERR_INTERNAL, || {
        if in_bytes4.is_null() || out_side.is_null() {
            return RENHDRUM_ERR_NULL_PTR;
        }
        let slice = slice::from_raw_parts(in_bytes4, 4);
        match HdClickEncoding::try_decode_side_click(slice) {
            Some(s) => {
                *out_side = RenHdClickSide {
                    kind: match s.kind {
                        HdClickKind::DualResonance3Pulse => 0,
                        HdClickKind::SingleWaveResonance => 1,
                    },
                    res_high_code: s.res_high_code,
                    res_low_code: s.res_low_code,
                    pulse1_code: s.pulse1_code,
                    pulse2_code: s.pulse2_code,
                    res_high_off: s.res_high_off,
                    res_low_off: s.res_low_off,
                    pulse1_off: s.pulse1_off,
                    pulse2_off: s.pulse2_off,
                    amp7: s.amp7,
                    freq7: s.freq7,
                    freq_is_high: s.freq_is_high,
                };
                RENHDRUM_OK
            }
            None => RENHDRUM_ERR_DECODE_FAILED,
        }
    })
}

#[no_mangle]
pub unsafe extern "C" fn renhdrum_click_is_dual_wave_side(in_bytes4: *const u8) -> i32 {
    ffi_guard(0, || {
        if in_bytes4.is_null() {
            return 0;
        }
        let slice = slice::from_raw_parts(in_bytes4, 4);
        if HdClickEncoding::is_dual_wave_side(slice) {
            1
        } else {
            0
        }
    })
}

#[no_mangle]
pub unsafe extern "C" fn renhdrum_click_is_click_packet(in_bytes10: *const u8) -> i32 {
    ffi_guard(0, || {
        if in_bytes10.is_null() {
            return 0;
        }
        let slice = slice::from_raw_parts(in_bytes10, 10);
        if HdClickEncoding::is_click_packet(slice) {
            1
        } else {
            0
        }
    })
}

#[no_mangle]
pub extern "C" fn renhdrum_crisp_slot_gain(slots_since_onset: i32) -> f32 {
    ffi_guard(1.0, || HdCrispNotes::slot_gain(slots_since_onset))
}

#[no_mangle]
pub unsafe extern "C" fn renhdrum_crisp_apply(
    s: *const RenHdSideSample,
    gain: f32,
    out_sample: *mut RenHdSideSample,
    out_capped: *mut i32,
) -> i32 {
    ffi_guard(RENHDRUM_ERR_INTERNAL, || {
        if s.is_null() || out_sample.is_null() {
            return RENHDRUM_ERR_NULL_PTR;
        }
        let side_sample =
            HdSideSample::new((*s).amp_low, (*s).freq_low, (*s).amp_high, (*s).freq_high);
        let (shaped, capped) = HdCrispNotes::apply(&side_sample, gain);
        *out_sample = RenHdSideSample {
            amp_low: shaped.amp_low,
            freq_low: shaped.freq_low,
            amp_high: shaped.amp_high,
            freq_high: shaped.freq_high,
        };
        if !out_capped.is_null() {
            *out_capped = if capped { 1 } else { 0 };
        }
        RENHDRUM_OK
    })
}

#[no_mangle]
pub unsafe extern "C" fn renhdrum_crisp_shape_slot(
    slots_since_onset: *mut i32,
    s: *const RenHdSideSample,
    out_sample: *mut RenHdSideSample,
    out_onset: *mut i32,
    out_capped: *mut i32,
) -> i32 {
    ffi_guard(RENHDRUM_ERR_INTERNAL, || {
        if slots_since_onset.is_null() || s.is_null() || out_sample.is_null() {
            return RENHDRUM_ERR_NULL_PTR;
        }
        let side_sample =
            HdSideSample::new((*s).amp_low, (*s).freq_low, (*s).amp_high, (*s).freq_high);
        let (shaped, onset, capped) =
            HdCrispNotes::shape_slot(&mut *slots_since_onset, &side_sample);
        *out_sample = RenHdSideSample {
            amp_low: shaped.amp_low,
            freq_low: shaped.freq_low,
            amp_high: shaped.amp_high,
            freq_high: shaped.freq_high,
        };
        if !out_onset.is_null() {
            *out_onset = if onset { 1 } else { 0 };
        }
        if !out_capped.is_null() {
            *out_capped = if capped { 1 } else { 0 };
        }
        RENHDRUM_OK
    })
}

pub struct RenHdcEngine {
    pub(crate) inner: std::sync::Mutex<NintendoHdEngine>,
    pub(crate) trace: Option<std::sync::Mutex<crate::trace::RumbleTrace>>,
    pub(crate) nx2_boost_left: std::sync::Mutex<crate::nx2::Nx2ProBoostState>,
    pub(crate) nx2_boost_right: std::sync::Mutex<crate::nx2::Nx2ProBoostState>,
}

impl RenHdcEngine {
    pub(crate) fn new_in(
        is_bluetooth: bool,
        is_pro_controller: bool,
        base_dir: Option<&std::path::Path>,
    ) -> Self {
        let kind = if is_pro_controller { "pro" } else { "joycon" };
        Self {
            inner: std::sync::Mutex::new(NintendoHdEngine::new(is_bluetooth, is_pro_controller)),
            trace: crate::trace::RumbleTrace::open_in(kind, base_dir).map(std::sync::Mutex::new),
            nx2_boost_left: std::sync::Mutex::new(crate::nx2::Nx2ProBoostState::default()),
            nx2_boost_right: std::sync::Mutex::new(crate::nx2::Nx2ProBoostState::default()),
        }
    }
}

pub struct RenHdcDualSenseDsp {
    pub(crate) inner: std::sync::Mutex<DualSenseHapticsDsp>,
    pub(crate) bt_packer: std::sync::Mutex<DualSenseBtPacker>,
    /// Crisp notes on the Bluetooth path (report 0x32), a setting apart from the wired one
    pub(crate) bt_crisp_notes: bool,
    pub(crate) is_grip: bool,
    pub(crate) speaker_explicit: std::sync::atomic::AtomicBool,
    pub(crate) speaker_on: std::sync::atomic::AtomicBool,
    pub(crate) game_speaker: std::sync::atomic::AtomicBool,
    pub(crate) headphones_plugged: std::sync::atomic::AtomicBool,
    pub(crate) bt_auto_speaker: std::sync::atomic::AtomicBool,
    /// Saved `dualsense_hd_haptics_off` read once from file at creation; live changes come from shared memory.
    pub(crate) hd_off_saved: bool,
    pub(crate) valve_grip: std::sync::Mutex<ValveGripState>,
    pub(crate) trace: Option<std::sync::Mutex<crate::trace::RumbleTrace>>,
}

impl RenHdcDualSenseDsp {
    /// Its set_target doors carry no timestamp, so trace lines use time since the trace opened.
    #[allow(clippy::too_many_arguments)]
    fn trace_half(
        &self,
        is_right: bool,
        al: f32,
        fl: f32,
        ah: f32,
        fh: f32,
        raw_al: f32,
        raw_ah: f32,
    ) {
        if let Some(trace) = &self.trace {
            {
                let mut t = lock_recover(trace);
                let now = t.elapsed_us();
                t.log_sample_raw(now, is_right, al, fl, ah, fh, raw_al, raw_ah);
            }
        }
    }
}

#[no_mangle]
pub extern "C" fn renhdrum_engine_create(
    is_bluetooth: bool,
    is_pro_controller: bool,
) -> *mut RenHdcEngine {
    ffi_guard(std::ptr::null_mut(), || {
        let ptr = Box::into_raw(Box::new(RenHdcEngine::new_in(
            is_bluetooth,
            is_pro_controller,
            None,
        )));
        crate::ipc::note_controller_owned(ptr as usize, is_bluetooth, is_pro_controller);
        ptr
    })
}

#[no_mangle]
pub unsafe extern "C" fn renhdrum_engine_destroy(engine: *mut RenHdcEngine) {
    ffi_guard((), || {
        if !engine.is_null() {
            crate::ipc::clear_controller_owned(engine as usize);
            drop(Box::from_raw(engine));
        }
    });
}

#[no_mangle]
pub unsafe extern "C" fn renhdrum_engine_apply_settings(
    engine: *mut RenHdcEngine,
    settings: *const RenHdcSettings,
) -> i32 {
    ffi_guard(RENHDRUM_ERR_INTERNAL, || {
        if engine.is_null() || settings.is_null() {
            return RENHDRUM_ERR_NULL_PTR;
        }
        let s = HdRumbleSettings::from(&read_settings_sanitized(settings));
        {
            let mut guard = lock_recover(&(*engine).inner);
            guard.apply_settings(&s);
            RENHDRUM_OK
        }
    })
}

#[no_mangle]
pub unsafe extern "C" fn renhdrum_engine_push_sample(
    engine: *mut RenHdcEngine,
    now_us: i64,
    mut left_al: f32,
    mut left_fl: f32,
    mut left_ah: f32,
    mut left_fh: f32,
    mut right_al: f32,
    mut right_fl: f32,
    mut right_ah: f32,
    mut right_fh: f32,
) -> i32 {
    ffi_guard(RENHDRUM_ERR_INTERNAL, || {
        if engine.is_null() {
            return RENHDRUM_ERR_NULL_PTR;
        }
        if !left_al.is_finite() {
            left_al = 0.0;
        }
        if !left_ah.is_finite() {
            left_ah = 0.0;
        }
        if !left_fl.is_finite() {
            left_fl = crate::planner::amfm_planner::HdAmFmPlanner::DEFAULT_FREQ_LOW;
        }
        if !left_fh.is_finite() {
            left_fh = crate::planner::amfm_planner::HdAmFmPlanner::DEFAULT_FREQ_HIGH;
        }
        if !right_al.is_finite() {
            right_al = 0.0;
        }
        if !right_ah.is_finite() {
            right_ah = 0.0;
        }
        if !right_fl.is_finite() {
            right_fl = crate::planner::amfm_planner::HdAmFmPlanner::DEFAULT_FREQ_LOW;
        }
        if !right_fh.is_finite() {
            right_fh = crate::planner::amfm_planner::HdAmFmPlanner::DEFAULT_FREQ_HIGH;
        }
        let u_now = now_us.max(0) as u64;
        let (raw_l, raw_lh, raw_r, raw_rh) = (left_al, left_ah, right_al, right_ah);
        {
            let mut b = lock_recover(&(*engine).nx2_boost_left);
            let (al, ah) = b.apply_pro_nx2(left_al, left_fl, left_ah, left_fh, u_now);
            left_al = al;
            left_ah = ah;
        }
        {
            let mut b = lock_recover(&(*engine).nx2_boost_right);
            let (al, ah) = b.apply_pro_nx2(right_al, right_fl, right_ah, right_fh, u_now);
            right_al = al;
            right_ah = ah;
        }
        {
            let mut guard = lock_recover(&(*engine).inner);
            guard.push_sample(
                now_us, left_al, left_fl, left_ah, left_fh, right_al, right_fl, right_ah, right_fh,
            );
        }
        if let Some(trace) = &(*engine).trace {
            let mut t = lock_recover(trace);
            t.log_sample_raw(
                now_us, false, left_al, left_fl, left_ah, left_fh, raw_l, raw_lh,
            );
            t.log_sample_raw(
                now_us, true, right_al, right_fl, right_ah, right_fh, raw_r, raw_rh,
            );
        }
        RENHDRUM_OK
    })
}

#[no_mangle]
pub unsafe extern "C" fn renhdrum_engine_push_half_sample(
    engine: *mut RenHdcEngine,
    now_us: i64,
    is_right: bool,
    mut al: f32,
    mut fl: f32,
    mut ah: f32,
    mut fh: f32,
) -> i32 {
    ffi_guard(RENHDRUM_ERR_INTERNAL, || {
        if engine.is_null() {
            return RENHDRUM_ERR_NULL_PTR;
        }
        if !al.is_finite() {
            al = 0.0;
        }
        if !ah.is_finite() {
            ah = 0.0;
        }
        if !fl.is_finite() {
            fl = crate::planner::amfm_planner::HdAmFmPlanner::DEFAULT_FREQ_LOW;
        }
        if !fh.is_finite() {
            fh = crate::planner::amfm_planner::HdAmFmPlanner::DEFAULT_FREQ_HIGH;
        }
        let u_now = now_us.max(0) as u64;
        let (raw_al, raw_ah) = (al, ah);
        let boost_lock = if is_right {
            lock_recover(&(*engine).nx2_boost_right)
        } else {
            lock_recover(&(*engine).nx2_boost_left)
        };
        {
            let mut b = boost_lock;
            let (out_al, out_ah) = b.apply_pro_nx2(al, fl, ah, fh, u_now);
            al = out_al;
            ah = out_ah;
        }
        {
            let mut guard = lock_recover(&(*engine).inner);
            guard.push_half_sample(now_us, is_right, al, fl, ah, fh);
        }
        if let Some(trace) = &(*engine).trace {
            let mut t = lock_recover(trace);
            t.log_sample_raw(now_us, is_right, al, fl, ah, fh, raw_al, raw_ah);
        }
        crate::ipc::note_sample(u_now, al, fl, ah, fh);
        RENHDRUM_OK
    })
}

#[no_mangle]
pub unsafe extern "C" fn renhdrum_engine_tick(
    engine: *mut RenHdcEngine,
    now_us: i64,
    out_packet10: *mut u8,
) -> i32 {
    ffi_guard(0, || {
        if engine.is_null() || out_packet10.is_null() {
            return RENHDRUM_ERR_NULL_PTR;
        }
        let mut packet = [0u8; 10];
        let ticked = {
            let mut guard = lock_recover(&(*engine).inner);
            guard.tick(now_us, &mut packet)
        };
        if ticked {
            slice::from_raw_parts_mut(out_packet10, 10).copy_from_slice(&packet);
            crate::ipc::note_packet(&packet);
            if let Some(trace) = &(*engine).trace {
                let mut t = lock_recover(trace);
                t.log_packet(now_us, &packet);
            }
            1
        } else {
            0
        }
    })
}

/// volume_percent (clamped 10..100) is the final output gain; the core already applies it.
/// The host must NOT scale samples again before pushing them. The core exports no volume
/// setter yet: to change it, destroy and re-create the DSP object (no need to reopen the
/// audio stream). If the Brontide-App config is present in shared memory, it overrides both arguments.
#[no_mangle]
pub extern "C" fn renhdrum_dualsense_dsp_create(
    volume_percent: i32,
    crisp_notes: bool,
) -> *mut RenHdcDualSenseDsp {
    ffi_guard(std::ptr::null_mut(), || {
        let app = crate::ipc::app_config();
        let hd_off_saved = app.is_some_and(|c| c.dualsense_hd_haptics_off);
        let (vol, crisp, bt_crisp) = if let Some(app) = app {
            (
                app.dualsense_haptics_volume,
                app.dualsense_crisp_notes,
                app.dualsense_bt_crisp_notes,
            )
        } else {
            (
                volume_percent,
                crisp_notes,
                RumbleConfigController::default().dualsense_bt_crisp_notes,
            )
        };
        Box::into_raw(Box::new(RenHdcDualSenseDsp {
            inner: std::sync::Mutex::new(DualSenseHapticsDsp::new(vol, crisp)),
            bt_packer: std::sync::Mutex::new(DualSenseBtPacker::default()),
            bt_crisp_notes: bt_crisp,
            is_grip: false,
            speaker_explicit: std::sync::atomic::AtomicBool::new(false),
            speaker_on: std::sync::atomic::AtomicBool::new(false),
            game_speaker: std::sync::atomic::AtomicBool::new(false),
            headphones_plugged: std::sync::atomic::AtomicBool::new(false),
            bt_auto_speaker: std::sync::atomic::AtomicBool::new(false),
            hd_off_saved,
            valve_grip: std::sync::Mutex::new(ValveGripState::default()),
            trace: crate::trace::RumbleTrace::open_in("dualsense", None).map(std::sync::Mutex::new),
        }))
    })
}

/// Experimental (Steam Controller 2026 grips, built from iafx's measurements in RenHDrum#5).
/// Same handle and arguments as `renhdrum_dualsense_dsp_create`, with the Valve grip profile.
/// Leaves 40 ppm drift packet-skipping disabled so older hosts that check `>= 0` stay safe.
/// Use `renhdrum_dualsense_dsp_set_half_target` and `renhdrum_dualsense_dsp_destroy` on it.
#[no_mangle]
pub extern "C" fn renhdrum_valve_grip_dsp_create(
    volume_percent: i32,
    crisp_notes: bool,
) -> *mut RenHdcDualSenseDsp {
    renhdrum_valve_grip_dsp_create_ex(volume_percent, crisp_notes, false)
}

/// Experimental (Steam Controller 2026 grips). Like `renhdrum_valve_grip_dsp_create`, plus
/// `drift_compensation`: when true, `renhdrum_valve_grip_build_report` returns `2` once per
/// 25,000 continuous packets so the host skips sending that `0x88` report (40 ppm drift fix).
#[no_mangle]
pub extern "C" fn renhdrum_valve_grip_dsp_create_ex(
    volume_percent: i32,
    crisp_notes: bool,
    drift_compensation: bool,
) -> *mut RenHdcDualSenseDsp {
    ffi_guard(std::ptr::null_mut(), || {
        let app = crate::ipc::app_config();
        let hd_off_saved = app.is_some_and(|c| c.dualsense_hd_haptics_off);
        let (vol, crisp) = if let Some(app) = app {
            (app.dualsense_haptics_volume, app.dualsense_crisp_notes)
        } else {
            (volume_percent, crisp_notes)
        };
        Box::into_raw(Box::new(RenHdcDualSenseDsp {
            inner: std::sync::Mutex::new(DualSenseHapticsDsp::new_grip(vol, crisp)),
            bt_packer: std::sync::Mutex::new(DualSenseBtPacker::default()),
            bt_crisp_notes: crisp,
            is_grip: true,
            speaker_explicit: std::sync::atomic::AtomicBool::new(false),
            speaker_on: std::sync::atomic::AtomicBool::new(false),
            game_speaker: std::sync::atomic::AtomicBool::new(false),
            headphones_plugged: std::sync::atomic::AtomicBool::new(false),
            bt_auto_speaker: std::sync::atomic::AtomicBool::new(false),
            hd_off_saved,
            valve_grip: std::sync::Mutex::new(ValveGripState::new(drift_compensation)),
            trace: crate::trace::RumbleTrace::open_in("valve-grip", None)
                .map(std::sync::Mutex::new),
        }))
    })
}

#[no_mangle]
pub unsafe extern "C" fn renhdrum_dualsense_dsp_destroy(dsp: *mut RenHdcDualSenseDsp) {
    ffi_guard((), || {
        if !dsp.is_null() {
            drop(Box::from_raw(dsp));
        }
    });
}

#[no_mangle]
pub unsafe extern "C" fn renhdrum_dualsense_dsp_set_target(
    dsp: *mut RenHdcDualSenseDsp,
    mut left_al: f32,
    left_fl: f32,
    mut left_ah: f32,
    left_fh: f32,
    mut right_al: f32,
    right_fl: f32,
    mut right_ah: f32,
    right_fh: f32,
) -> i32 {
    ffi_guard(RENHDRUM_ERR_INTERNAL, || {
        if dsp.is_null() {
            return RENHDRUM_ERR_NULL_PTR;
        }
        let (raw_l, raw_lh, raw_r, raw_rh) = (left_al, left_ah, right_al, right_ah);
        let (l_al, l_ah) = crate::nx2::apply_dualsense_nx2(left_al, left_ah);
        left_al = l_al;
        left_ah = l_ah;
        let (r_al, r_ah) = crate::nx2::apply_dualsense_nx2(right_al, right_ah);
        right_al = r_al;
        right_ah = r_ah;

        {
            let mut guard = lock_recover(&(*dsp).inner);
            guard.set_target(
                left_al, left_fl, left_ah, left_fh, right_al, right_fl, right_ah, right_fh,
            );
        }
        (*dsp).trace_half(false, left_al, left_fl, left_ah, left_fh, raw_l, raw_lh);
        (*dsp).trace_half(true, right_al, right_fl, right_ah, right_fh, raw_r, raw_rh);
        RENHDRUM_OK
    })
}

#[no_mangle]
pub unsafe extern "C" fn renhdrum_dualsense_dsp_set_half_target(
    dsp: *mut RenHdcDualSenseDsp,
    is_right: bool,
    mut al: f32,
    fl: f32,
    mut ah: f32,
    fh: f32,
) -> i32 {
    ffi_guard(RENHDRUM_ERR_INTERNAL, || {
        if dsp.is_null() {
            return RENHDRUM_ERR_NULL_PTR;
        }
        let (raw_al, raw_ah) = (al, ah);
        let (out_al, out_ah) = crate::nx2::apply_dualsense_nx2(al, ah);
        al = out_al;
        ah = out_ah;

        {
            let mut guard = lock_recover(&(*dsp).inner);
            guard.set_half_target(is_right, al, fl, ah, fh);
        }
        (*dsp).trace_half(is_right, al, fl, ah, fh, raw_al, raw_ah);
        RENHDRUM_OK
    })
}

/// Speaker channel (channel 1) level, 0..100 percent. 0 = off (default).
#[no_mangle]
pub unsafe extern "C" fn renhdrum_dualsense_dsp_set_speaker(
    dsp: *mut RenHdcDualSenseDsp,
    percent: i32,
) -> i32 {
    ffi_guard(RENHDRUM_ERR_INTERNAL, || {
        if dsp.is_null() {
            return RENHDRUM_ERR_NULL_PTR;
        }
        {
            let mut guard = lock_recover(&(*dsp).inner);
            let p = percent.clamp(0, 100);
            (*dsp)
                .speaker_explicit
                .store(true, std::sync::atomic::Ordering::Relaxed);
            (*dsp)
                .speaker_on
                .store(p > 0, std::sync::atomic::Ordering::Relaxed);
            (*dsp)
                .bt_auto_speaker
                .store(false, std::sync::atomic::Ordering::Relaxed);
            let game_speaker = (*dsp)
                .game_speaker
                .load(std::sync::atomic::Ordering::Relaxed);
            guard.set_speaker(p);
            guard.set_speaker_explicit_off(p == 0 && !game_speaker);
            RENHDRUM_OK
        }
    })
}

/// Allows real game audio (`renhdrum_game_audio_*`) through while the speaker level is 0,
/// keeping synthesized taps and material sounds silent. Headphones still mute game audio.
#[no_mangle]
pub unsafe extern "C" fn renhdrum_dualsense_dsp_set_game_speaker(
    dsp: *mut RenHdcDualSenseDsp,
    on: i32,
) -> i32 {
    ffi_guard(RENHDRUM_ERR_INTERNAL, || {
        if dsp.is_null() {
            return RENHDRUM_ERR_NULL_PTR;
        }
        let mut guard = lock_recover(&(*dsp).inner);
        let game_speaker = on != 0;
        (*dsp)
            .game_speaker
            .store(game_speaker, std::sync::atomic::Ordering::Relaxed);
        let speaker_explicit = (*dsp)
            .speaker_explicit
            .load(std::sync::atomic::Ordering::Relaxed);
        let speaker_on = (*dsp).speaker_on.load(std::sync::atomic::Ordering::Relaxed);
        guard.set_speaker_explicit_off(speaker_explicit && !speaker_on && !game_speaker);
        RENHDRUM_OK
    })
}

/// Vibration-reactive trigger state machine. One handle per trigger.
pub struct RenHdcTriTrigger {
    inner: std::sync::Mutex<crate::dualsense::TriTrigger>,
    /// Last Xbox level returned by `renhdrum_tri_trigger_update_xbox` (same lock as `inner`).
    xbox_last: std::sync::atomic::AtomicU16,
    xbox_enabled: std::sync::atomic::AtomicBool,
}

#[no_mangle]
pub extern "C" fn renhdrum_tri_trigger_create() -> *mut RenHdcTriTrigger {
    ffi_guard(std::ptr::null_mut(), || {
        Box::into_raw(Box::new(RenHdcTriTrigger {
            inner: std::sync::Mutex::new(crate::dualsense::TriTrigger::new()),
            xbox_last: std::sync::atomic::AtomicU16::new(0),
            xbox_enabled: std::sync::atomic::AtomicBool::new(true),
        }))
    })
}

#[no_mangle]
pub unsafe extern "C" fn renhdrum_tri_trigger_destroy(h: *mut RenHdcTriTrigger) {
    ffi_guard((), || {
        if !h.is_null() {
            drop(Box::from_raw(h));
        }
    });
}

/// Returns 1 and writes 11 bytes to `out11` when the effect changed, 0 when unchanged, <0 on error.
/// `fresh` = the rumble sample is new since the previous call. Never emits mode bytes 0xFC..0xFE.
#[no_mangle]
pub unsafe extern "C" fn renhdrum_tri_trigger_update(
    h: *mut RenHdcTriTrigger,
    now_ms: u32,
    depth: u8,
    amp_low: f32,
    freq_low: f32,
    amp_high: f32,
    freq_high: f32,
    fresh: bool,
    out11: *mut u8,
) -> i32 {
    ffi_guard(RENHDRUM_ERR_INTERNAL, || {
        if h.is_null() || out11.is_null() {
            return RENHDRUM_ERR_NULL_PTR;
        }
        let mut guard = lock_recover(&(*h).inner);
        let mut buf = [0u8; 11];
        let changed = guard.update(
            now_ms,
            depth,
            (amp_low, freq_low, amp_high, freq_high),
            fresh,
            &mut buf,
        );
        if changed {
            slice::from_raw_parts_mut(out11, 11).copy_from_slice(&buf);
            1
        } else {
            0
        }
    })
}

/// Xbox trigger rumble from the same state machine: writes the level (0..65535, multiples of 655)
/// to `out_level` every call. Returns 1 when it differs from the previous call, 0 when equal, <0 on error.
#[no_mangle]
pub unsafe extern "C" fn renhdrum_tri_trigger_update_xbox(
    h: *mut RenHdcTriTrigger,
    now_ms: u32,
    depth: u8,
    amp_low: f32,
    freq_low: f32,
    amp_high: f32,
    freq_high: f32,
    fresh: bool,
    out_level: *mut u16,
) -> i32 {
    ffi_guard(RENHDRUM_ERR_INTERNAL, || {
        if h.is_null() || out_level.is_null() {
            return RENHDRUM_ERR_NULL_PTR;
        }
        let mut guard = lock_recover(&(*h).inner);
        let mut buf = [0u8; 11];
        guard.update(
            now_ms,
            depth,
            (amp_low, freq_low, amp_high, freq_high),
            fresh,
            &mut buf,
        );
        let level = if (*h).xbox_enabled.load(std::sync::atomic::Ordering::Relaxed) {
            match guard.active_pulse() {
                Some((kind, start)) => {
                    crate::xbox::impulse::xbox_impulse_level(Some(kind), now_ms.wrapping_sub(start))
                }
                None => 0,
            }
        } else {
            0
        };
        *out_level = level;
        let prev = (*h)
            .xbox_last
            .swap(level, std::sync::atomic::Ordering::Relaxed);
        (prev != level) as i32
    })
}

/// Named Xbox trigger-motor effect shapes (`RENHDRUM_XTRG_*`, starting points for hand tuning).
pub use crate::xbox::impulse::{
    RENHDRUM_XTRG_BOW_RELEASE, RENHDRUM_XTRG_BOW_TENSION, RENHDRUM_XTRG_CONTINUOUS_GRIP,
    RENHDRUM_XTRG_JETPACK_VACUUM, RENHDRUM_XTRG_SPRING_COIL, RENHDRUM_XTRG_WEAPON_DETENT,
};

/// Evaluates a named Xbox trigger-motor effect shape (`RENHDRUM_XTRG_*`).
/// Writes a multiple of 655 to `out_level` (always 0 at `age_ms >= 3000`).
#[no_mangle]
pub unsafe extern "C" fn renhdrum_xbox_trigger_effect(
    effect: i32,
    pull01: f32,
    age_ms: u32,
    out_level: *mut u16,
) -> i32 {
    ffi_guard(RENHDRUM_ERR_INTERNAL, || {
        if out_level.is_null() {
            return RENHDRUM_ERR_NULL_PTR;
        }
        match crate::xbox::impulse::xbox_trigger_effect_level(effect, pull01, age_ms) {
            Some(level) => {
                *out_level = level;
                RENHDRUM_OK
            }
            None => RENHDRUM_ERR_INVALID_ARG,
        }
    })
}

/// Enables or disables Xbox reactive trigger output on this handle (default: enabled).
/// When disabled, `renhdrum_tri_trigger_update_xbox` writes 0 (returning 1 once if previously non-zero).
#[no_mangle]
pub unsafe extern "C" fn renhdrum_tri_trigger_set_xbox_enabled(
    h: *mut RenHdcTriTrigger,
    enabled: bool,
) -> i32 {
    ffi_guard(RENHDRUM_ERR_INTERNAL, || {
        if h.is_null() {
            return RENHDRUM_ERR_NULL_PTR;
        }
        (*h).xbox_enabled
            .store(enabled, std::sync::atomic::Ordering::Relaxed);
        RENHDRUM_OK
    })
}

/// The player is pressing another button: the trigger ignores rumble for 500 ms after the last call.
/// Same monotonic clock as `renhdrum_tri_trigger_update`. Null-safe.
#[no_mangle]
pub unsafe extern "C" fn renhdrum_tri_trigger_note_action(h: *mut RenHdcTriTrigger, now_ms: u32) {
    ffi_guard((), || {
        if h.is_null() {
            return;
        }
        {
            let mut guard = lock_recover(&(*h).inner);
            guard.note_action(now_ms);
        }
    });
}

/// Scales only the force encoded in an 11-byte DualSense trigger effect (`percent` clamped to `0..=125`).
/// `0` writes Off, `100` copies `in11`. Supports in-place calls (`in11 == out11`).
#[no_mangle]
pub unsafe extern "C" fn renhdrum_trigger_scale_force(
    in11: *const u8,
    percent: i32,
    out11: *mut u8,
) -> i32 {
    ffi_guard(RENHDRUM_ERR_INTERNAL, || {
        if in11.is_null() || out11.is_null() {
            return RENHDRUM_ERR_NULL_PTR;
        }
        let mut buf = [0u8; crate::dualsense::DualSenseTriggerEffect::SIZE];
        std::ptr::copy_nonoverlapping(in11, buf.as_mut_ptr(), buf.len());
        let scaled = crate::dualsense::DualSenseTriggerEffect::scale_force(&buf, percent);
        std::ptr::copy_nonoverlapping(scaled.as_ptr(), out11, scaled.len());
        RENHDRUM_OK
    })
}

/// Scales an Xbox trigger motor level by `percent` (clamped to `0..=125`), preserving multiples of `655`.
#[no_mangle]
pub extern "C" fn renhdrum_trigger_scale_xbox(level: u16, percent: i32) -> u16 {
    ffi_guard(0, || {
        crate::dualsense::DualSenseTriggerEffect::scale_xbox_level(level, percent)
    })
}

/// Selects the pulse force table on a `RenHdcTriTrigger`: `0` = standard, `1` = firm.
#[no_mangle]
pub unsafe extern "C" fn renhdrum_tri_trigger_set_force_set(
    h: *mut RenHdcTriTrigger,
    set: i32,
) -> i32 {
    ffi_guard(RENHDRUM_ERR_INTERNAL, || {
        if h.is_null() {
            return RENHDRUM_ERR_NULL_PTR;
        }
        lock_recover(&(*h).inner).set_force_set(set);
        RENHDRUM_OK
    })
}

/// Selects detection sensitivity on a `RenHdcTriTrigger`: `0` = Low, `1` = Normal, `2` = High.
#[no_mangle]
pub unsafe extern "C" fn renhdrum_tri_trigger_set_sensitivity(
    h: *mut RenHdcTriTrigger,
    level: i32,
) -> i32 {
    ffi_guard(RENHDRUM_ERR_INTERNAL, || {
        if h.is_null() {
            return RENHDRUM_ERR_NULL_PTR;
        }
        lock_recover(&(*h).inner).set_sensitivity(level);
        RENHDRUM_OK
    })
}

/// Shared adaptive trigger preset state machine (Tier 2). One handle per trigger.
pub struct RenHdcTriggerPreset {
    inner: std::sync::Mutex<crate::dualsense::TriggerPreset>,
}

#[no_mangle]
pub extern "C" fn renhdrum_trigger_preset_create() -> *mut RenHdcTriggerPreset {
    ffi_guard(std::ptr::null_mut(), || {
        Box::into_raw(Box::new(RenHdcTriggerPreset {
            inner: std::sync::Mutex::new(crate::dualsense::TriggerPreset::new()),
        }))
    })
}

#[no_mangle]
pub unsafe extern "C" fn renhdrum_trigger_preset_destroy(h: *mut RenHdcTriggerPreset) {
    ffi_guard((), || {
        if !h.is_null() {
            drop(Box::from_raw(h));
        }
    });
}

/// Sets or refreshes a trigger preset (`0..13`) with normalized intensity `level` (`0.0..=1.0`).
/// Unknown IDs or `level <= 0` release to Off. Preset `12` fires a 150 ms impact pulse overlay.
/// Same monotonic clock as `renhdrum_trigger_preset_tick`. Null-safe.
#[no_mangle]
pub unsafe extern "C" fn renhdrum_trigger_preset_set(
    h: *mut RenHdcTriggerPreset,
    preset_id: u8,
    level: f32,
    now_ms: u32,
) {
    ffi_guard((), || {
        if h.is_null() {
            return;
        }
        {
            let mut guard = lock_recover(&(*h).inner);
            guard.set(preset_id, level, now_ms);
        }
    });
}

/// Global force multiplier in percent (clamped `1..=100`, `100` = unchanged). Scales the preset
/// level only, never timing or zones. Applies to the next tick. Null-safe.
#[no_mangle]
pub unsafe extern "C" fn renhdrum_trigger_preset_set_strength(
    h: *mut RenHdcTriggerPreset,
    percent: i32,
) {
    ffi_guard((), || {
        if h.is_null() {
            return;
        }
        lock_recover(&(*h).inner).set_strength_percent(percent);
    });
}

/// Advances timers and writes 11 bytes to `out11` when the effect changes or an Off reminder is due.
/// Returns `1` = send `out11`, `0` = unchanged, `< 0` = error (`RENHDRUM_ERR_NULL_PTR` on null).
#[no_mangle]
pub unsafe extern "C" fn renhdrum_trigger_preset_tick(
    h: *mut RenHdcTriggerPreset,
    now_ms: u32,
    out11: *mut u8,
) -> i32 {
    ffi_guard(RENHDRUM_ERR_INTERNAL, || {
        if h.is_null() || out11.is_null() {
            return RENHDRUM_ERR_NULL_PTR;
        }
        let mut guard = lock_recover(&(*h).inner);
        let mut buf = [0u8; 11];
        if guard.tick(now_ms, &mut buf) {
            slice::from_raw_parts_mut(out11, 11).copy_from_slice(&buf);
            1
        } else {
            0
        }
    })
}

/// High-level adaptive trigger director. Manages L2 (`side = 0`) and R2 (`side = 1`).
pub struct RenHdcTriggerDirector {
    inner: std::sync::Mutex<crate::dualsense::TriggerDirector>,
}

#[no_mangle]
pub extern "C" fn renhdrum_trigger_director_create() -> *mut RenHdcTriggerDirector {
    ffi_guard(std::ptr::null_mut(), || {
        Box::into_raw(Box::new(RenHdcTriggerDirector {
            inner: std::sync::Mutex::new(crate::dualsense::TriggerDirector::new()),
        }))
    })
}

#[no_mangle]
pub unsafe extern "C" fn renhdrum_trigger_director_destroy(d: *mut RenHdcTriggerDirector) {
    ffi_guard((), || {
        if !d.is_null() {
            drop(Box::from_raw(d));
        }
    });
}

#[no_mangle]
pub unsafe extern "C" fn renhdrum_trigger_director_intent(
    d: *mut RenHdcTriggerDirector,
    side: u8,
    intent: u8,
    level: f32,
    now_ms: u32,
) {
    ffi_guard((), || {
        if d.is_null() || side > 1 {
            return;
        }
        let mut guard = lock_recover(&(*d).inner);
        guard.intent(side, intent, level, now_ms);
    });
}

#[no_mangle]
pub unsafe extern "C" fn renhdrum_trigger_director_item(
    d: *mut RenHdcTriggerDirector,
    side: u8,
    kind: u8,
) {
    ffi_guard((), || {
        if d.is_null() || side > 1 {
            return;
        }
        let mut guard = lock_recover(&(*d).inner);
        guard.item(side, kind);
    });
}

#[no_mangle]
pub unsafe extern "C" fn renhdrum_trigger_director_item_by_code(
    d: *mut RenHdcTriggerDirector,
    side: u8,
    code: i32,
) {
    ffi_guard((), || {
        if d.is_null() || side > 1 {
            return;
        }
        let mut guard = lock_recover(&(*d).inner);
        guard.item_by_code(side, code);
    });
}

#[no_mangle]
pub unsafe extern "C" fn renhdrum_trigger_director_set_item_rules(
    d: *mut RenHdcTriggerDirector,
    rules: *const std::ffi::c_char,
) -> i32 {
    ffi_guard(RENHDRUM_ERR_INTERNAL, || {
        if d.is_null() || rules.is_null() {
            return RENHDRUM_ERR_NULL_PTR;
        }
        let text = std::ffi::CStr::from_ptr(rules).to_string_lossy();
        let mut guard = lock_recover(&(*d).inner);
        let count = guard.set_item_rules(&text);
        count.min(i32::MAX as usize) as i32
    })
}

#[no_mangle]
pub unsafe extern "C" fn renhdrum_trigger_director_pull(
    d: *mut RenHdcTriggerDirector,
    side: u8,
    depth01: f32,
    now_ms: u32,
) {
    ffi_guard((), || {
        if d.is_null() || side > 1 {
            return;
        }
        let mut guard = lock_recover(&(*d).inner);
        guard.pull(side, depth01, now_ms);
    });
}

#[no_mangle]
pub unsafe extern "C" fn renhdrum_trigger_director_ammo(
    d: *mut RenHdcTriggerDirector,
    side: u8,
    n: i32,
) {
    ffi_guard((), || {
        if d.is_null() || side > 1 {
            return;
        }
        let mut guard = lock_recover(&(*d).inner);
        guard.ammo(side, n);
    });
}

#[no_mangle]
pub unsafe extern "C" fn renhdrum_trigger_director_game_rumble(
    d: *mut RenHdcTriggerDirector,
    amp01: f32,
    now_ms: u32,
) {
    ffi_guard((), || {
        if d.is_null() {
            return;
        }
        let mut guard = lock_recover(&(*d).inner);
        guard.game_rumble(amp01, now_ms);
    });
}

/// Global force multiplier in percent for both triggers (clamped `1..=100`, `100` = unchanged).
/// Scales force only, never timing. Null-safe.
#[no_mangle]
pub unsafe extern "C" fn renhdrum_trigger_director_set_strength(
    d: *mut RenHdcTriggerDirector,
    percent: i32,
) {
    ffi_guard((), || {
        if d.is_null() {
            return;
        }
        lock_recover(&(*d).inner).set_strength_percent(percent);
    });
}

/// Chooses who drives the DualSense trigger of `side` (`0 = L2`, `1 = R2`):
/// `RENHDRUM_TRIGGER_OWNER_RENHDRUM = 0` or `RENHDRUM_TRIGGER_OWNER_EXTERNAL = 1`.
/// While external, `renhdrum_trigger_director_tick` writes no trigger packet for that side
/// (HD haptics and speaker keep running). Returns `RENHDRUM_OK`, `RENHDRUM_ERR_NULL_PTR` or
/// `RENHDRUM_ERR_INVALID_ARG` (bad side / owner).
#[no_mangle]
pub unsafe extern "C" fn renhdrum_trigger_owner_set(
    d: *mut RenHdcTriggerDirector,
    side: u8,
    owner: i32,
) -> i32 {
    ffi_guard(RENHDRUM_ERR_INTERNAL, || {
        if d.is_null() {
            return RENHDRUM_ERR_NULL_PTR;
        }
        if side > 1 || !(0..=1).contains(&owner) {
            return RENHDRUM_ERR_INVALID_ARG;
        }
        lock_recover(&(*d).inner).set_trigger_external(side, owner == 1);
        RENHDRUM_OK
    })
}

/// Reports kart racing inputs (`steer` in `-1.0..=1.0`, `accel`: `-1 = unknown, 0 = off, 1 = held`,
/// `in_race`, monotonic `now_ms`). Null-safe.
#[no_mangle]
pub unsafe extern "C" fn renhdrum_trigger_director_racing(
    d: *mut RenHdcTriggerDirector,
    steer: f32,
    accel: i8,
    in_race: bool,
    now_ms: u32,
) {
    ffi_guard((), || {
        if d.is_null() {
            return;
        }
        let mut guard = lock_recover(&(*d).inner);
        guard.racing(steer, accel, in_race, now_ms);
    });
}

/// Reports the game's real drift charge tier for kart racing (`-1` = timer mode,
/// `0..=3` = game-reported mode; values `> 3` clamp to `3`, `< 0` act as `-1`). Null-safe.
#[no_mangle]
pub unsafe extern "C" fn renhdrum_trigger_director_racing_charge(
    d: *mut RenHdcTriggerDirector,
    level: i32,
) {
    ffi_guard((), || {
        if d.is_null() {
            return;
        }
        let mut guard = lock_recover(&(*d).inner);
        guard.racing_charge(level);
    });
}

/// Reports a kart collision (`< 0` = guess from rumble, `0` = game-reported mode, `> 0` = hit now). Null-safe.
#[no_mangle]
pub unsafe extern "C" fn renhdrum_trigger_director_racing_impact(
    d: *mut RenHdcTriggerDirector,
    level: i32,
) {
    ffi_guard((), || {
        if d.is_null() {
            return;
        }
        let mut guard = lock_recover(&(*d).inner);
        guard.racing_impact(level);
    });
}

#[no_mangle]
pub unsafe extern "C" fn renhdrum_trigger_director_tick(
    d: *mut RenHdcTriggerDirector,
    side: u8,
    now_ms: u32,
    out11: *mut u8,
) -> i32 {
    ffi_guard(RENHDRUM_ERR_INTERNAL, || {
        if d.is_null() || out11.is_null() {
            return RENHDRUM_ERR_NULL_PTR;
        }
        if side > 1 {
            return RENHDRUM_ERR_INVALID_ARG;
        }
        let mut guard = lock_recover(&(*d).inner);
        let mut buf = [0u8; 11];
        if guard.tick(side, now_ms, &mut buf) {
            slice::from_raw_parts_mut(out11, 11).copy_from_slice(&buf);
            1
        } else {
            0
        }
    })
}

/// Advances kart Xbox trigger output for `side` (`0 = L2`, `1 = R2`).
/// Returns `1` when a new level (multiple of 655, scaled by strength) is written to `out_level`,
/// `0` when unchanged or `side` is not `ITEM_KART`, or a negative error code on null/invalid input.
#[no_mangle]
pub unsafe extern "C" fn renhdrum_trigger_director_tick_xbox(
    d: *mut RenHdcTriggerDirector,
    side: u8,
    now_ms: u32,
    out_level: *mut u16,
) -> i32 {
    ffi_guard(RENHDRUM_ERR_INTERNAL, || {
        if d.is_null() || out_level.is_null() {
            return RENHDRUM_ERR_NULL_PTR;
        }
        if side > 1 {
            return RENHDRUM_ERR_INVALID_ARG;
        }
        let mut guard = lock_recover(&(*d).inner);
        if let Some(level) = guard.tick_xbox(side, now_ms) {
            *out_level = level;
            1
        } else {
            0
        }
    })
}

/// Builds a 47-byte `DS5EffectsState_t` USB block to open (`on != 0`) or release (`on == 0`) the
/// DualSense speaker. Returns `0` on success, `-1` (`RENHDRUM_ERR_NULL_PTR`) if `out47` is null.
#[no_mangle]
pub unsafe extern "C" fn renhdrum_hd_haptics_speaker_block(on: i32, out47: *mut u8) -> i32 {
    ffi_guard(RENHDRUM_ERR_INTERNAL, || {
        if out47.is_null() {
            return RENHDRUM_ERR_NULL_PTR;
        }
        let out = &mut *(out47 as *mut [u8; DS5_EFFECTS_STATE_SIZE]);
        hd_haptics_speaker_block(on != 0, out);
        RENHDRUM_OK
    })
}

/// Builds a 47-byte `DS5EffectsState_t` USB block for one trigger (`is_right != 0` = R2 at `[10..21]`,
/// `0` = L2 at `[21..32]`). `effect11_or_null == NULL` writes the `Off` (`0x05`) effect.
/// Returns `0` on success, `-1` (`RENHDRUM_ERR_NULL_PTR`) if `out47` is null.
#[no_mangle]
pub unsafe extern "C" fn renhdrum_hd_haptics_trigger_block(
    is_right: i32,
    effect11_or_null: *const u8,
    out47: *mut u8,
) -> i32 {
    ffi_guard(RENHDRUM_ERR_INTERNAL, || {
        if out47.is_null() {
            return RENHDRUM_ERR_NULL_PTR;
        }
        let effect = if effect11_or_null.is_null() {
            None
        } else {
            Some(&*(effect11_or_null as *const [u8; DualSenseTriggerEffect::SIZE]))
        };
        let out = &mut *(out47 as *mut [u8; DS5_EFFECTS_STATE_SIZE]);
        hd_haptics_trigger_block(is_right != 0, effect, out);
        RENHDRUM_OK
    })
}
#[no_mangle]
pub extern "C" fn renhdrum_set_nx2_mode(mode: i32) {
    ffi_guard((), || {
        crate::nx2::set_nx2_mode(mode);
    });
}

pub struct RenHdcXboxRumble {
    pub(crate) inner: std::sync::Mutex<XboxRumbleMapper>,
    pub(crate) trigger_rumble_explicit: std::sync::atomic::AtomicBool,
    pub(crate) trigger_off_saved: bool,
}

#[no_mangle]
pub extern "C" fn renhdrum_xbox_rumble_create(is_bluetooth: bool) -> *mut RenHdcXboxRumble {
    ffi_guard(std::ptr::null_mut(), || {
        let trigger_off_saved = crate::ipc::app_config().is_some_and(|c| c.xbox_trigger_rumble_off);
        let mut mapper = XboxRumbleMapper::new(is_bluetooth, XboxRumbleTuning::load_in(None));
        if trigger_off_saved {
            mapper.set_trigger_rumble(false);
        }
        Box::into_raw(Box::new(RenHdcXboxRumble {
            inner: std::sync::Mutex::new(mapper),
            trigger_rumble_explicit: std::sync::atomic::AtomicBool::new(false),
            trigger_off_saved,
        }))
    })
}

/// `motors` 2 = pad without trigger motors (triggers folded into grips), anything else = 4.
#[no_mangle]
pub extern "C" fn renhdrum_xbox_rumble_create_motors(
    is_bluetooth: bool,
    motors: i32,
) -> *mut RenHdcXboxRumble {
    ffi_guard(std::ptr::null_mut(), || {
        let trigger_off_saved = crate::ipc::app_config().is_some_and(|c| c.xbox_trigger_rumble_off);
        let mut mapper = XboxRumbleMapper::new(is_bluetooth, XboxRumbleTuning::load_in(None));
        mapper.set_two_motor(motors == 2);
        if trigger_off_saved && !mapper.is_two_motor() {
            mapper.set_trigger_rumble(false);
        }
        Box::into_raw(Box::new(RenHdcXboxRumble {
            inner: std::sync::Mutex::new(mapper),
            trigger_rumble_explicit: std::sync::atomic::AtomicBool::new(false),
            trigger_off_saved,
        }))
    })
}

#[no_mangle]
pub unsafe extern "C" fn renhdrum_xbox_rumble_destroy(rumble: *mut RenHdcXboxRumble) {
    ffi_guard((), || {
        if !rumble.is_null() {
            drop(Box::from_raw(rumble));
        }
    });
}

#[no_mangle]
pub unsafe extern "C" fn renhdrum_xbox_rumble_push_half_sample(
    rumble: *mut RenHdcXboxRumble,
    now_us: i64,
    is_right: bool,
    low_amp: f32,
    low_freq: f32,
    high_amp: f32,
    high_freq: f32,
) -> i32 {
    ffi_guard(RENHDRUM_ERR_INTERNAL, || {
        if rumble.is_null() {
            return RENHDRUM_ERR_NULL_PTR;
        }
        let low_amp = if low_amp.is_finite() { low_amp } else { 0.0 };
        let high_amp = if high_amp.is_finite() { high_amp } else { 0.0 };
        let low_freq = if low_freq.is_finite() && low_freq > 0.0 {
            low_freq
        } else {
            160.0
        };
        let high_freq = if high_freq.is_finite() && high_freq > 0.0 {
            high_freq
        } else {
            320.0
        };
        let (raw_low, raw_high) = (low_amp, high_amp);
        let (low_amp, high_amp) = crate::nx2::apply_xbox_nx2(low_amp, high_amp);
        {
            let mut guard = lock_recover(&(*rumble).inner);
            guard.push_half_sample_raw(
                now_us, is_right, low_amp, low_freq, high_amp, high_freq, raw_low, raw_high,
            );
            RENHDRUM_OK
        }
    })
}

/// Returns 1 and fills `out_motors4` when the motors must be sent now, 0 when not.
#[no_mangle]
pub unsafe extern "C" fn renhdrum_xbox_rumble_tick(
    rumble: *mut RenHdcXboxRumble,
    now_us: i64,
    out_motors4: *mut u16,
) -> i32 {
    ffi_guard(RENHDRUM_ERR_INTERNAL, || {
        if rumble.is_null() || out_motors4.is_null() {
            return RENHDRUM_ERR_NULL_PTR;
        }
        let mut guard = lock_recover(&(*rumble).inner);
        if !guard.is_two_motor()
            && !(*rumble)
                .trigger_rumble_explicit
                .load(std::sync::atomic::Ordering::Relaxed)
        {
            let trig_off = crate::ipc::shared()
                .and_then(|s| s.read_config())
                .map_or((*rumble).trigger_off_saved, |c| c.xbox_trigger_rumble_off);
            if guard.trigger_rumble_enabled() == trig_off {
                guard.set_trigger_rumble(!trig_off);
            }
        }
        match guard.tick(now_us) {
            Some(motors) => {
                slice::from_raw_parts_mut(out_motors4, 4).copy_from_slice(&motors);
                1
            }
            None => 0,
        }
    })
}

#[no_mangle]
pub unsafe extern "C" fn renhdrum_xbox_rumble_resend(rumble: *mut RenHdcXboxRumble) -> i32 {
    ffi_guard(RENHDRUM_ERR_INTERNAL, || {
        if rumble.is_null() {
            return RENHDRUM_ERR_NULL_PTR;
        }
        {
            let mut guard = lock_recover(&(*rumble).inner);
            guard.resend();
            RENHDRUM_OK
        }
    })
}

/// Enables or disables LT/RT trigger rumble on this converter (default: enabled).
/// When disabled, `out_motors4[2..4]` stay 0 (not folded into grips).
#[no_mangle]
pub unsafe extern "C" fn renhdrum_xbox_rumble_set_trigger_rumble(
    rumble: *mut RenHdcXboxRumble,
    enabled: bool,
) -> i32 {
    ffi_guard(RENHDRUM_ERR_INTERNAL, || {
        if rumble.is_null() {
            return RENHDRUM_ERR_NULL_PTR;
        }
        (*rumble)
            .trigger_rumble_explicit
            .store(true, std::sync::atomic::Ordering::Relaxed);
        lock_recover(&(*rumble).inner).set_trigger_rumble(enabled);
        RENHDRUM_OK
    })
}

pub struct RenHdcPro2 {
    pub(crate) inner: std::sync::Mutex<Pro2Rumble>,
}

#[no_mangle]
pub extern "C" fn renhdrum_pro2_create(amp_ceiling: u16) -> *mut RenHdcPro2 {
    ffi_guard(std::ptr::null_mut(), || {
        let pro2 = Pro2Rumble::new(amp_ceiling);
        Box::into_raw(Box::new(RenHdcPro2 {
            inner: std::sync::Mutex::new(pro2),
        }))
    })
}

#[no_mangle]
pub unsafe extern "C" fn renhdrum_pro2_destroy(h: *mut RenHdcPro2) {
    ffi_guard((), || {
        if !h.is_null() {
            drop(Box::from_raw(h));
        }
    });
}

#[no_mangle]
pub unsafe extern "C" fn renhdrum_pro2_push_half_sample(
    h: *mut RenHdcPro2,
    now_us: i64,
    is_right: bool,
    al: f32,
    fl: f32,
    ah: f32,
    fh: f32,
) -> i32 {
    ffi_guard(RENHDRUM_ERR_INTERNAL, || {
        if h.is_null() {
            return RENHDRUM_ERR_NULL_PTR;
        }
        {
            let mut guard = lock_recover(&(*h).inner);
            guard.push_half_sample(now_us, is_right, al, fl, ah, fh);
            RENHDRUM_OK
        }
    })
}

/// Builds one 64-byte Switch 2 Pro HD Rumble 2 report (`0x02`) every 15 ms (3 x 5 ms samples).
/// Returns 1 when `out_report64` should be sent, 0 when nothing to send, < 0 on error.
#[no_mangle]
pub unsafe extern "C" fn renhdrum_pro2_build_report(
    h: *mut RenHdcPro2,
    now_us: i64,
    out_report64: *mut u8,
) -> i32 {
    ffi_guard(RENHDRUM_ERR_INTERNAL, || {
        if h.is_null() || out_report64.is_null() {
            return RENHDRUM_ERR_NULL_PTR;
        }
        let mut guard = lock_recover(&(*h).inner);
        let mut buf = [0u8; PRO2_REPORT_SIZE];
        if guard.build_report(now_us, &mut buf) {
            slice::from_raw_parts_mut(out_report64, PRO2_REPORT_SIZE).copy_from_slice(&buf);
            1
        } else {
            0
        }
    })
}

#[no_mangle]
pub unsafe extern "C" fn renhdrum_pro2_silent_report(
    h: *mut RenHdcPro2,
    out_report64: *mut u8,
) -> i32 {
    ffi_guard(RENHDRUM_ERR_INTERNAL, || {
        if h.is_null() || out_report64.is_null() {
            return RENHDRUM_ERR_NULL_PTR;
        }
        let mut guard = lock_recover(&(*h).inner);
        let mut buf = [0u8; PRO2_REPORT_SIZE];
        guard.silent_report(&mut buf);
        slice::from_raw_parts_mut(out_report64, PRO2_REPORT_SIZE).copy_from_slice(&buf);
        RENHDRUM_OK
    })
}

/// One Joy-Con 2 (057E:2066 right, 057E:2067 left).
pub struct RenHdcJoyCon2 {
    inner: std::sync::Mutex<JoyCon2Rumble>,
}

#[no_mangle]
pub extern "C" fn renhdrum_joycon2_create(is_right: bool, amp_ceiling: u16) -> *mut RenHdcJoyCon2 {
    ffi_guard(std::ptr::null_mut(), || {
        Box::into_raw(Box::new(RenHdcJoyCon2 {
            inner: std::sync::Mutex::new(JoyCon2Rumble::new(is_right, amp_ceiling)),
        }))
    })
}

#[no_mangle]
pub unsafe extern "C" fn renhdrum_joycon2_destroy(h: *mut RenHdcJoyCon2) {
    ffi_guard((), || {
        if !h.is_null() {
            drop(Box::from_raw(h));
        }
    });
}

#[no_mangle]
pub unsafe extern "C" fn renhdrum_joycon2_set_solo(h: *mut RenHdcJoyCon2, solo: bool) -> i32 {
    ffi_guard(RENHDRUM_ERR_INTERNAL, || {
        if h.is_null() {
            return RENHDRUM_ERR_NULL_PTR;
        }
        lock_recover(&(*h).inner).set_solo(solo);
        RENHDRUM_OK
    })
}

#[no_mangle]
pub unsafe extern "C" fn renhdrum_joycon2_push_half_sample(
    h: *mut RenHdcJoyCon2,
    now_us: i64,
    is_right: bool,
    al: f32,
    fl: f32,
    ah: f32,
    fh: f32,
) -> i32 {
    ffi_guard(RENHDRUM_ERR_INTERNAL, || {
        if h.is_null() {
            return RENHDRUM_ERR_NULL_PTR;
        }
        lock_recover(&(*h).inner).push_half_sample(now_us, is_right, al, fl, ah, fh);
        RENHDRUM_OK
    })
}

/// Returns 1 when `out_report33` must be sent, 0 when nothing to send, < 0 on error.
#[no_mangle]
pub unsafe extern "C" fn renhdrum_joycon2_build_report(
    h: *mut RenHdcJoyCon2,
    now_us: i64,
    out_report33: *mut u8,
) -> i32 {
    ffi_guard(RENHDRUM_ERR_INTERNAL, || {
        if h.is_null() || out_report33.is_null() {
            return RENHDRUM_ERR_NULL_PTR;
        }
        let out = &mut *(out_report33 as *mut [u8; JOYCON2_REPORT_SIZE]);
        i32::from(lock_recover(&(*h).inner).build_report(now_us, out))
    })
}

#[no_mangle]
pub unsafe extern "C" fn renhdrum_joycon2_silent_report(
    h: *mut RenHdcJoyCon2,
    out_report33: *mut u8,
) -> i32 {
    ffi_guard(RENHDRUM_ERR_INTERNAL, || {
        if h.is_null() || out_report33.is_null() {
            return RENHDRUM_ERR_NULL_PTR;
        }
        let out = &mut *(out_report33 as *mut [u8; JOYCON2_REPORT_SIZE]);
        lock_recover(&(*h).inner).silent_report(out);
        RENHDRUM_OK
    })
}

/// Trackpad tones of a Valve pad.
pub struct RenHdcValveTone {
    inner: std::sync::Mutex<ValveTone>,
}

/// `kind`: 1 = Steam Deck, 2 = Steam Controller 2026 trackpads; NULL for anything else.
#[no_mangle]
pub extern "C" fn renhdrum_valve_tone_create(kind: i32) -> *mut RenHdcValveTone {
    ffi_guard(std::ptr::null_mut(), || {
        let kind = match kind {
            1 => ToneKind::Deck,
            2 => ToneKind::Trackpad,
            _ => return std::ptr::null_mut(),
        };
        Box::into_raw(Box::new(RenHdcValveTone {
            inner: std::sync::Mutex::new(ValveTone::new(kind)),
        }))
    })
}

#[no_mangle]
pub unsafe extern "C" fn renhdrum_valve_tone_destroy(h: *mut RenHdcValveTone) {
    ffi_guard((), || {
        if !h.is_null() {
            drop(Box::from_raw(h));
        }
    });
}

#[no_mangle]
pub unsafe extern "C" fn renhdrum_valve_tone_push_half_sample(
    h: *mut RenHdcValveTone,
    now_us: i64,
    is_right: bool,
    al: f32,
    fl: f32,
    ah: f32,
    fh: f32,
) -> i32 {
    ffi_guard(RENHDRUM_ERR_INTERNAL, || {
        if h.is_null() {
            return RENHDRUM_ERR_NULL_PTR;
        }
        lock_recover(&(*h).inner).push_half_sample(now_us, is_right, al, fl, ah, fh);
        RENHDRUM_OK
    })
}

/// Returns the number of bytes to send (call again until 0), < 0 on error.
#[no_mangle]
pub unsafe extern "C" fn renhdrum_valve_tone_build_report(
    h: *mut RenHdcValveTone,
    now_us: i64,
    out65: *mut u8,
) -> i32 {
    ffi_guard(RENHDRUM_ERR_INTERNAL, || {
        if h.is_null() || out65.is_null() {
            return RENHDRUM_ERR_NULL_PTR;
        }
        let out = &mut *(out65 as *mut [u8; TONE_MAX_SIZE]);
        lock_recover(&(*h).inner).build_report(now_us, out) as i32
    })
}

/// Writes the packet that stops one side; returns its length, < 0 on error.
#[no_mangle]
pub unsafe extern "C" fn renhdrum_valve_tone_stop_report(
    h: *mut RenHdcValveTone,
    is_right: bool,
    out65: *mut u8,
) -> i32 {
    ffi_guard(RENHDRUM_ERR_INTERNAL, || {
        if h.is_null() || out65.is_null() {
            return RENHDRUM_ERR_NULL_PTR;
        }
        let out = &mut *(out65 as *mut [u8; TONE_MAX_SIZE]);
        lock_recover(&(*h).inner).stop_report(is_right, out) as i32
    })
}

#[no_mangle]
pub unsafe extern "C" fn renhdrum_dualsense_dsp_fill_f32(
    dsp: *mut RenHdcDualSenseDsp,
    out_interleaved_4ch: *mut f32,
    frame_count: usize,
) -> i32 {
    ffi_guard(RENHDRUM_ERR_INTERNAL, || {
        if frame_count == 0 {
            return RENHDRUM_OK;
        }
        if dsp.is_null() || out_interleaved_4ch.is_null() {
            return RENHDRUM_ERR_NULL_PTR;
        }
        const MAX_FILL_FRAMES: usize = (isize::MAX as usize) / (4 * std::mem::size_of::<f32>());
        if frame_count > MAX_FILL_FRAMES {
            return RENHDRUM_ERR_INVALID_ARG;
        }
        let Some(total_samples) = frame_count.checked_mul(4) else {
            return RENHDRUM_ERR_INVALID_ARG;
        };
        {
            let mut guard = lock_recover(&(*dsp).inner);
            let slice = slice::from_raw_parts_mut(out_interleaved_4ch, total_samples);
            guard.fill_interleaved_f32(slice);
            RENHDRUM_OK
        }
    })
}

/// Builds one DualSense Bluetooth haptics report 0x32 (142 bytes) from the next 10.667 ms of the DSP.
/// Returns 1 when the block carries vibration, 0 when silent, < 0 on error.
#[no_mangle]
pub unsafe extern "C" fn renhdrum_dualsense_dsp_build_bt_report(
    dsp: *mut RenHdcDualSenseDsp,
    buffer_length: u8,
    out_report142: *mut u8,
) -> i32 {
    ffi_guard(RENHDRUM_ERR_INTERNAL, || {
        if dsp.is_null() || out_report142.is_null() {
            return RENHDRUM_ERR_NULL_PTR;
        }
        let mut packer = lock_recover(&(*dsp).bt_packer);
        let mut inner = lock_recover(&(*dsp).inner);
        if (*dsp)
            .bt_auto_speaker
            .swap(false, std::sync::atomic::Ordering::Relaxed)
            && !(*dsp)
                .speaker_explicit
                .load(std::sync::atomic::Ordering::Relaxed)
        {
            inner.set_speaker(0);
            (*dsp)
                .speaker_on
                .store(false, std::sync::atomic::Ordering::Relaxed);
        }
        if inner.crisp_notes != (*dsp).bt_crisp_notes {
            inner.set_crisp_notes((*dsp).bt_crisp_notes);
        }
        let out = &mut *(out_report142 as *mut [u8; DS5_BT_HAPTICS_REPORT_SIZE]);
        i32::from(packer.build(&mut inner, buffer_length, out))
    })
}

/// Builds one combined DualSense Bluetooth report 0x36 (398 bytes: rumble + adaptive triggers +
/// speaker Opus sub-packet `0x93` when HD Haptics speaker is enabled) from the next 10.667 ms of
/// the DSP. `state47_or_null` is a 47-byte block (trigger enable bits 0x04/0x08 in byte 0, R2
/// `[10..21]`, L2 `[21..32]`); NULL leaves triggers untouched. `seq` is unused (the DSP keeps its
/// own sequence) and reserved.
/// Returns 1 when `out_report398` holds a report to send, 0 when nothing needs sending (rumble,
/// speaker, and triggers idle for over 2 s; the DSP still advanced), < 0 on error.
#[no_mangle]
pub unsafe extern "C" fn renhdrum_dualsense_dsp_build_bt36_report(
    dsp: *mut RenHdcDualSenseDsp,
    state47_or_null: *const u8,
    _seq: u8,
    out_report398: *mut u8,
) -> i32 {
    ffi_guard(RENHDRUM_ERR_INTERNAL, || {
        if dsp.is_null() || out_report398.is_null() {
            return RENHDRUM_ERR_NULL_PTR;
        }
        let hd_off = crate::ipc::shared()
            .and_then(|s| s.read_config())
            .map_or((*dsp).hd_off_saved, |c| c.dualsense_hd_haptics_off);
        let mut packer = lock_recover(&(*dsp).bt_packer);
        let mut inner = lock_recover(&(*dsp).inner);
        if inner.crisp_notes != (*dsp).bt_crisp_notes {
            inner.set_crisp_notes((*dsp).bt_crisp_notes);
        }
        let speaker_explicit = (*dsp)
            .speaker_explicit
            .load(std::sync::atomic::Ordering::Relaxed);
        if !speaker_explicit {
            let target_pct = if hd_off {
                0
            } else {
                crate::dualsense::HD_HAPTICS_SPEAKER_PERCENT
            };
            if inner.speaker_enabled() != (target_pct > 0) {
                inner.set_speaker(target_pct);
            }
            inner.set_speaker_explicit_off(false);
            (*dsp)
                .speaker_on
                .store(target_pct > 0, std::sync::atomic::Ordering::Relaxed);
            (*dsp)
                .bt_auto_speaker
                .store(target_pct > 0, std::sync::atomic::Ordering::Relaxed);
        }
        let state = if state47_or_null.is_null() {
            None
        } else {
            Some(&*(state47_or_null as *const [u8; DS5_EFFECTS_STATE_SIZE]))
        };
        let out = &mut *(out_report398 as *mut [u8; DS5_BT36_REPORT_SIZE]);
        i32::from(
            packer.build36_with_speaker(&mut inner, state, speaker_explicit || !hd_off, out) != 0,
        )
    })
}

#[no_mangle]
pub unsafe extern "C" fn renhdrum_game_audio_sync_store(
    dsp: *mut RenHdcDualSenseDsp,
    store: *const crate::options::RenHdcStore,
) -> i32 {
    ffi_guard(RENHDRUM_ERR_INTERNAL, || {
        if dsp.is_null() || store.is_null() {
            return RENHDRUM_ERR_NULL_PTR;
        }
        let cfg = (*store).game_audio_config();
        let speaker_taps = (*store).speaker_taps_enabled();
        let speaker_taps_volume = (*store).speaker_taps_volume();
        let material_sounds = (*store).material_sounds_enabled();
        let mut inner = lock_recover(&(*dsp).inner);
        inner.set_material_sounds(material_sounds);
        inner.set_game_audio_config(cfg);
        inner.set_speaker_taps(speaker_taps);
        inner.set_speaker_taps_volume(speaker_taps_volume);
        RENHDRUM_OK
    })
}

/// Plays one recorded material sound (`RENHDRUM_MATERIAL_*`) on the DualSense speaker.
/// Returns 1 = started, 0 = option or speaker off, or a game sound is playing; < 0 on error.
#[no_mangle]
pub unsafe extern "C" fn renhdrum_dualsense_dsp_play_material(
    dsp: *mut RenHdcDualSenseDsp,
    material: i32,
    level: f32,
) -> i32 {
    ffi_guard(RENHDRUM_ERR_INTERNAL, || {
        if dsp.is_null() {
            return RENHDRUM_ERR_NULL_PTR;
        }
        if !(0..crate::dualsense::RENHDRUM_MATERIAL_COUNT).contains(&material) || !level.is_finite()
        {
            return RENHDRUM_ERR_INVALID_ARG;
        }
        i32::from(lock_recover(&(*dsp).inner).play_material(material, level))
    })
}

#[no_mangle]
pub unsafe extern "C" fn renhdrum_game_audio_route(
    dsp: *const RenHdcDualSenseDsp,
    store: *const crate::options::RenHdcStore,
    cls: i32,
) -> i32 {
    ffi_guard(RENHDRUM_ROUTE_MAIN, || {
        if dsp.is_null() {
            return RENHDRUM_ROUTE_MAIN;
        }
        let dsp_ref = &*dsp;
        let speaker_explicit = dsp_ref
            .speaker_explicit
            .load(std::sync::atomic::Ordering::Relaxed);
        let speaker_on = dsp_ref
            .speaker_on
            .load(std::sync::atomic::Ordering::Relaxed);
        let game_speaker = dsp_ref
            .game_speaker
            .load(std::sync::atomic::Ordering::Relaxed);
        let headphones = dsp_ref
            .headphones_plugged
            .load(std::sync::atomic::Ordering::Relaxed);
        let dsp_pad_ok =
            !dsp_ref.is_grip && !headphones && !(speaker_explicit && !speaker_on && !game_speaker);
        let (store_pad_ok, mode) = if !store.is_null() {
            (*store).route_for_class(cls)
        } else {
            let inner = lock_recover(&dsp_ref.inner);
            let cfg = inner.game_audio_config();
            (cfg.enabled && cfg.volume_percent > 0, cfg.mode_for(cls))
        };
        route_sound(cls, mode, dsp_pad_ok && store_pad_ok)
    })
}

#[no_mangle]
pub unsafe extern "C" fn renhdrum_game_audio_push(
    dsp: *mut RenHdcDualSenseDsp,
    voice_id: u32,
    cls: i32,
    mono_or_stereo: *const f32,
    frames: usize,
    channels: i32,
    rate: i32,
) -> i32 {
    ffi_guard(RENHDRUM_ERR_INTERNAL, || {
        if dsp.is_null() {
            return RENHDRUM_ERR_NULL_PTR;
        }
        let Some(sound_cls) = SoundClass::from_i32(cls) else {
            return RENHDRUM_ERR_INVALID_ARG;
        };
        if channels != 1 && channels != 2 {
            return RENHDRUM_ERR_INVALID_ARG;
        }
        if !(4000..=192_000).contains(&rate) {
            return RENHDRUM_ERR_INVALID_ARG;
        }
        if frames == 0 {
            return RENHDRUM_OK;
        }
        if mono_or_stereo.is_null() {
            return RENHDRUM_ERR_NULL_PTR;
        }
        let ch = channels as usize;
        const MAX_FRAMES: usize = (isize::MAX as usize) / (2 * std::mem::size_of::<f32>());
        if frames > MAX_FRAMES {
            return RENHDRUM_ERR_INVALID_ARG;
        }
        let Some(total_samples) = frames.checked_mul(ch) else {
            return RENHDRUM_ERR_INVALID_ARG;
        };
        if sound_cls == SoundClass::None {
            return RENHDRUM_OK;
        }
        let dsp_ref = &*dsp;
        if dsp_ref.is_grip
            || dsp_ref
                .headphones_plugged
                .load(std::sync::atomic::Ordering::Relaxed)
            || (dsp_ref
                .speaker_explicit
                .load(std::sync::atomic::Ordering::Relaxed)
                && !dsp_ref
                    .speaker_on
                    .load(std::sync::atomic::Ordering::Relaxed)
                && !dsp_ref
                    .game_speaker
                    .load(std::sync::atomic::Ordering::Relaxed))
        {
            return RENHDRUM_OK;
        }
        let samples = slice::from_raw_parts(mono_or_stereo, total_samples);
        let mut inner = lock_recover(&dsp_ref.inner);
        inner.push_game_audio(voice_id, sound_cls, samples, ch, rate as u32);
        RENHDRUM_OK
    })
}

#[no_mangle]
pub unsafe extern "C" fn renhdrum_game_audio_headphones(
    dsp: *mut RenHdcDualSenseDsp,
    plugged: i32,
) -> i32 {
    ffi_guard(RENHDRUM_ERR_INTERNAL, || {
        if dsp.is_null() {
            return RENHDRUM_ERR_NULL_PTR;
        }
        let is_plugged = plugged != 0;
        (*dsp)
            .headphones_plugged
            .store(is_plugged, std::sync::atomic::Ordering::Relaxed);
        let mut inner = lock_recover(&(*dsp).inner);
        inner.set_game_audio_headphones(is_plugged);
        RENHDRUM_OK
    })
}

/// Sound-shaped haptics acoustic descriptor (`RenHdcTouchInfo` in `renhdrum.h`).
pub type RenHdcTouchInfo = TouchInfo;

/// Measures a mono 48 kHz sound clip once (call off the audio thread) and writes its descriptor to `out`.
/// Returns `RENHDRUM_OK` (0) on success, or `RENHDRUM_ERR_NULL_PTR` on null pointers.
#[no_mangle]
pub unsafe extern "C" fn renhdrum_touch_look(
    x: *const f32,
    n: usize,
    out: *mut RenHdcTouchInfo,
) -> i32 {
    ffi_guard(RENHDRUM_ERR_INTERNAL, || {
        if x.is_null() || out.is_null() {
            return RENHDRUM_ERR_NULL_PTR;
        }
        let len = n.min(crate::dualsense::touch::TC_LOOK);
        let samples = if len == 0 {
            &[]
        } else {
            slice::from_raw_parts(x, len)
        };
        *out = touch_look(samples);
        RENHDRUM_OK
    })
}

/// Starts one sound-shaped haptic voice on a DualSense DSP.
/// Returns a positive voice id, `0` when nothing will play (silent/invalid `info` or grip handle),
/// or `RENHDRUM_ERR_NULL_PTR` on null pointers.
#[no_mangle]
pub unsafe extern "C" fn renhdrum_dualsense_dsp_touch_hit(
    dsp: *mut RenHdcDualSenseDsp,
    info: *const RenHdcTouchInfo,
    wait_ms: i32,
    fixed: f32,
) -> i32 {
    ffi_guard(RENHDRUM_ERR_INTERNAL, || {
        if dsp.is_null() || info.is_null() {
            return RENHDRUM_ERR_NULL_PTR;
        }
        if (*dsp).is_grip {
            return 0;
        }
        let info = *info;
        let wait = wait_ms.clamp(0, crate::dualsense::touch::TC_WAIT_MAX_MS);
        let fixed = if fixed.is_finite() && fixed > 0.0 {
            fixed
        } else {
            0.0
        };
        let mut inner = lock_recover(&(*dsp).inner);
        inner.touch_hit(&info, wait, fixed)
    })
}

/// Pushes mono 48 kHz samples into an active sound-shaped haptic voice's 8192-sample ring buffer.
/// Returns the number of samples accepted (`<= 0` when `id` is unknown/expired or on null pointer).
#[no_mangle]
pub unsafe extern "C" fn renhdrum_dualsense_dsp_touch_push(
    dsp: *mut RenHdcDualSenseDsp,
    id: i32,
    x: *const f32,
    n: usize,
) -> i32 {
    ffi_guard(RENHDRUM_ERR_INTERNAL, || {
        if dsp.is_null() || x.is_null() {
            return RENHDRUM_ERR_NULL_PTR;
        }
        if id <= 0 || (*dsp).is_grip || n == 0 {
            return 0;
        }
        let len = n.min(crate::dualsense::touch::TC_QUEUE_CAP);
        let samples = slice::from_raw_parts(x, len);
        let mut inner = lock_recover(&(*dsp).inner);
        inner.touch_push(id, samples)
    })
}

/// Resets all sound-shaped haptic voices, queues, and smoothing state on a DualSense DSP. Null-safe.
#[no_mangle]
pub unsafe extern "C" fn renhdrum_dualsense_dsp_touch_reset(dsp: *mut RenHdcDualSenseDsp) {
    ffi_guard((), || {
        if dsp.is_null() || (*dsp).is_grip {
            return;
        }
        lock_recover(&(*dsp).inner).touch_reset();
    });
}

/// BARS / BWAV sound-name lookup and class-rule table.
pub struct RenHdcSoundTable {
    inner: std::sync::Mutex<crate::audio::SoundTable>,
}

#[no_mangle]
pub extern "C" fn renhdrum_sound_table_create() -> *mut RenHdcSoundTable {
    ffi_guard(std::ptr::null_mut(), || {
        Box::into_raw(Box::new(RenHdcSoundTable {
            inner: std::sync::Mutex::new(crate::audio::SoundTable::new()),
        }))
    })
}

#[no_mangle]
pub unsafe extern "C" fn renhdrum_sound_table_destroy(t: *mut RenHdcSoundTable) {
    ffi_guard((), || {
        if !t.is_null() {
            drop(Box::from_raw(t));
        }
    });
}

/// Adds entries from a decompressed BARS archive (`bytes[..len]`).
/// Returns the count of newly added CRC32 entries (`>= 0`), `RENHDRUM_ERR_NULL_PTR`,
/// `RENHDRUM_ERR_INVALID_ARG`, or `RENHDRUM_ERR_DECODE_FAILED` on malformed BARS.
#[no_mangle]
pub unsafe extern "C" fn renhdrum_sound_table_add_bars(
    t: *mut RenHdcSoundTable,
    bytes: *const u8,
    len: usize,
) -> i32 {
    ffi_guard(RENHDRUM_ERR_DECODE_FAILED, || {
        if t.is_null() || bytes.is_null() {
            return RENHDRUM_ERR_NULL_PTR;
        }
        if len > isize::MAX as usize {
            return RENHDRUM_ERR_INVALID_ARG;
        }
        if len == 0 {
            return RENHDRUM_ERR_DECODE_FAILED;
        }
        let data = slice::from_raw_parts(bytes, len);
        let mut guard = lock_recover(&(*t).inner);
        match guard.add_bars(data) {
            Ok(added) => added.min(i32::MAX as usize) as i32,
            Err(_) => RENHDRUM_ERR_DECODE_FAILED,
        }
    })
}

/// Replaces prefix-to-class rules (`prefix=CLASS`, `#` comments; longest prefix wins).
/// Returns active rule count (`>= 0`) or `RENHDRUM_ERR_NULL_PTR`.
#[no_mangle]
pub unsafe extern "C" fn renhdrum_sound_table_set_rules(
    t: *mut RenHdcSoundTable,
    rules: *const std::ffi::c_char,
) -> i32 {
    ffi_guard(RENHDRUM_ERR_INTERNAL, || {
        if t.is_null() || rules.is_null() {
            return RENHDRUM_ERR_NULL_PTR;
        }
        let text = std::ffi::CStr::from_ptr(rules).to_string_lossy();
        let mut guard = lock_recover(&(*t).inner);
        let count = guard.set_rules(&text);
        count.min(i32::MAX as usize) as i32
    })
}

/// Reads the BWAV CRC32 at `+0x08` from `wave_head` (`>= 16` bytes), resolves its name,
/// and returns its `RENHDRUM_SND_*` class (`RENHDRUM_SND_NONE` on unknown/invalid input).
#[no_mangle]
pub unsafe extern "C" fn renhdrum_sound_table_classify_wave(
    t: *const RenHdcSoundTable,
    wave_head: *const u8,
    len: usize,
) -> i32 {
    ffi_guard(crate::dualsense::RENHDRUM_SND_NONE, || {
        if t.is_null() || wave_head.is_null() || len < 16 || len > isize::MAX as usize {
            return crate::dualsense::RENHDRUM_SND_NONE;
        }
        let head = slice::from_raw_parts(wave_head, len.min(64));
        let guard = lock_recover(&(*t).inner);
        guard.classify_wave(head) as i32
    })
}

/// Copies the asset name for `crc` into `buf[..buflen]` (NUL-terminated).
/// Returns bytes written excluding NUL (`> 0`), `0` if not found, `RENHDRUM_ERR_NULL_PTR`,
/// or `RENHDRUM_ERR_INVALID_ARG` if `buflen` is too small.
#[no_mangle]
pub unsafe extern "C" fn renhdrum_sound_table_name_of(
    t: *const RenHdcSoundTable,
    crc: u32,
    buf: *mut std::ffi::c_char,
    buflen: usize,
) -> i32 {
    ffi_guard(RENHDRUM_ERR_INTERNAL, || {
        if t.is_null() || buf.is_null() {
            return RENHDRUM_ERR_NULL_PTR;
        }
        if buflen == 0 {
            return RENHDRUM_ERR_INVALID_ARG;
        }
        let guard = lock_recover(&(*t).inner);
        let Some(name) = guard.name_of(crc) else {
            *buf = 0;
            return 0;
        };
        let bytes = name.as_bytes();
        if bytes.len() + 1 > buflen || bytes.len() > i32::MAX as usize {
            *buf = 0;
            return RENHDRUM_ERR_INVALID_ARG;
        }
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), buf.cast::<u8>(), bytes.len());
        *buf.add(bytes.len()) = 0;
        bytes.len() as i32
    })
}

/// Experimental. Builds one Steam Controller (2026) grip report 0x88 (64 bytes) from the next
/// 31 samples of a DSP made by `renhdrum_valve_grip_dsp_create[_ex]`; format 8 = mu-law 8 kHz, 9 = 4 kHz.
/// Returns 1 when vibrating, 0 when silent, 2 when drift compensation skips this packet
/// (only if created with `drift_compensation = true`; do not send, DSP phase unchanged), < 0 on error.
#[no_mangle]
pub unsafe extern "C" fn renhdrum_valve_grip_build_report(
    dsp: *mut RenHdcDualSenseDsp,
    format: u8,
    out_report64: *mut u8,
) -> i32 {
    ffi_guard(RENHDRUM_ERR_INTERNAL, || {
        if dsp.is_null() || out_report64.is_null() {
            return RENHDRUM_ERR_NULL_PTR;
        }
        if format != VALVE_GRIP_FORMAT_MULAW_8K && format != VALVE_GRIP_FORMAT_MULAW_4K {
            return RENHDRUM_ERR_INVALID_ARG;
        }
        let mut inner = lock_recover(&(*dsp).inner);
        let mut grip = lock_recover(&(*dsp).valve_grip);
        let out = &mut *(out_report64 as *mut [u8; VALVE_GRIP_REPORT_SIZE]);
        match grip.build_report(&mut inner, format, out) {
            Some(outcome) => outcome as i32,
            None => RENHDRUM_ERR_INVALID_ARG,
        }
    })
}

/// Experimental. Evaluates the Steam Controller (2026) `0x86` PCM mode keep-alive state at `now_ns`:
/// sends "on" on first vibration, refreshes "on" every 3 s while active or immediately when `stalled`
/// is true, and sends "off" after 100 ms of silence (also resetting the drift counter).
/// `out_reports8` receives two 4-byte `0x86` reports (channels 2 and 5). Returns `2` or `0`, or < 0 on error.
#[no_mangle]
pub unsafe extern "C" fn renhdrum_valve_grip_mode_tick(
    dsp: *mut RenHdcDualSenseDsp,
    format: u8,
    now_ns: u64,
    stalled: bool,
    out_reports8: *mut u8,
) -> i32 {
    ffi_guard(RENHDRUM_ERR_INTERNAL, || {
        if dsp.is_null() || out_reports8.is_null() {
            return RENHDRUM_ERR_NULL_PTR;
        }
        if format != VALVE_GRIP_FORMAT_MULAW_8K && format != VALVE_GRIP_FORMAT_MULAW_4K {
            return RENHDRUM_ERR_INVALID_ARG;
        }
        let inner = lock_recover(&(*dsp).inner);
        let mut grip = lock_recover(&(*dsp).valve_grip);
        let out = &mut *(out_reports8
            as *mut [[u8; VALVE_GRIP_MODE_REPORT_SIZE]; VALVE_GRIP_MODE_REPORT_COUNT]);
        match grip.mode_tick(&inner, format, now_ns, stalled, out) {
            Some(n) => n as i32,
            None => RENHDRUM_ERR_INVALID_ARG,
        }
    })
}

/// Experimental. Writes two 4-byte `0x86` "off" reports (channels 2 and 5) into `out_reports8`
/// for detach / shutdown / error-exit paths. Accepts `format` `0`, `8`, or `9`; returns `2`, or < 0 on error.
#[no_mangle]
pub unsafe extern "C" fn renhdrum_valve_grip_mode_off(format: u8, out_reports8: *mut u8) -> i32 {
    ffi_guard(RENHDRUM_ERR_INTERNAL, || {
        if out_reports8.is_null() {
            return RENHDRUM_ERR_NULL_PTR;
        }
        let out = &mut *(out_reports8
            as *mut [[u8; VALVE_GRIP_MODE_REPORT_SIZE]; VALVE_GRIP_MODE_REPORT_COUNT]);
        if build_valve_grip_mode_off(format, out) {
            VALVE_GRIP_MODE_REPORT_COUNT as i32
        } else {
            RENHDRUM_ERR_INVALID_ARG
        }
    })
}

#[no_mangle]
pub unsafe extern "C" fn renhdrum_dualsense_evaluate_triggers(
    title_id: u64,
    zl_held: bool,
    zr_held: bool,
    rumble_on: bool,
    rumble_on_ms: i64,
    pulse_age_ms: i64,
    out_ds5_effects47: *mut u8,
) -> i32 {
    ffi_guard(RENHDRUM_ERR_INTERNAL, || {
        if out_ds5_effects47.is_null() {
            return RENHDRUM_ERR_NULL_PTR;
        }
        let config = if title_id == DualSenseTriggerProfileConfig::BOW_DRAW_TITLE_ID {
            DualSenseTriggerProfileConfig::create_bow_draw()
        } else {
            DualSenseTriggerProfileConfig {
                title_id,
                name: format!("{:016x}", title_id),
                arm_triggers: false,
                bow_enabled: false,
                bow_strength: 0,
                shield_enabled: false,
                shield_start_zone: 0,
                shield_strength: 0,
                shot_enabled: false,
                shot_amplitude: 0,
                shot_frequency: 0,
                shot_min_pulse_ms: 0,
                sustained_enabled: false,
                sustained_amplitude: 0,
                sustained_frequency: 0,
                sustained_min_rumble_ms: 0,
            }
        };
        let profile = DualSenseTriggerProfile::new(&config);
        let input =
            DualSenseTriggerInput::new(zl_held, zr_held, rumble_on, rumble_on_ms, pulse_age_ms);
        let (left, right) = profile.evaluate(&input);
        let mut effects = [0u8; 47];
        pack_ds5_effects_state(&left.data, &right.data, &mut effects);
        slice::from_raw_parts_mut(out_ds5_effects47, 47).copy_from_slice(&effects);
        RENHDRUM_OK
    })
}

/// Synthesized effects. Wraps `crate::fx::Fx` behind a mutex like the other handles.
pub struct RenHdcFx {
    inner: std::sync::Mutex<crate::fx::Fx>,
    trace: Option<std::sync::Mutex<crate::trace::RumbleTrace>>,
}

impl RenHdcFx {
    fn new_in(family: i32, base_dir: Option<&std::path::Path>) -> Self {
        Self {
            inner: std::sync::Mutex::new(crate::fx::Fx::new(family)),
            trace: crate::trace::RumbleTrace::open_in("fx", base_dir).map(std::sync::Mutex::new),
        }
    }

    /// One `FX,` line when the trace flag is on; t_us is the host's now_ms in microseconds.
    fn log(&self, now_ms: u32, ev: std::fmt::Arguments) {
        if let Some(t) = &self.trace {
            lock_recover(t).log_fx(i64::from(now_ms) * 1000, ev);
        }
    }

    /// Broken `renhdrum_fx_tuning.json`: one trace line, the old values stay.
    fn log_tuning_error(&self, now_ms: u32) {
        if self.trace.is_some() && lock_recover(&self.inner).take_tuning_error() {
            self.log(now_ms, format_args!("tuning_error"));
        }
    }
}

pub const RENHDRUM_FX_DROPPED: i32 = 0x7FFF_0000;

fn fx_err(e: crate::fx::FxErr) -> i32 {
    match e {
        crate::fx::FxErr::Dropped => RENHDRUM_FX_DROPPED,
        crate::fx::FxErr::Invalid => RENHDRUM_ERR_INVALID_ARG,
    }
}

#[no_mangle]
pub extern "C" fn renhdrum_fx_create(family: i32) -> *mut RenHdcFx {
    ffi_guard(std::ptr::null_mut(), || {
        Box::into_raw(Box::new(RenHdcFx::new_in(family, None)))
    })
}

#[no_mangle]
pub unsafe extern "C" fn renhdrum_fx_destroy(fx: *mut RenHdcFx) {
    ffi_guard((), || {
        if !fx.is_null() {
            drop(Box::from_raw(fx));
        }
    });
}

#[no_mangle]
pub unsafe extern "C" fn renhdrum_fx_play(
    fx: *mut RenHdcFx,
    kind: u32,
    strength: f32,
    pan: f32,
    front: f32,
    now_ms: u32,
) -> i32 {
    ffi_guard(RENHDRUM_ERR_INTERNAL, || {
        if fx.is_null() {
            return RENHDRUM_ERR_NULL_PTR;
        }
        (*fx).log(now_ms, format_args!("play,{kind},{strength},{pan},{front}"));
        let r = lock_recover(&(*fx).inner).play(kind, strength, pan, front, now_ms);
        (*fx).log_tuning_error(now_ms);
        match r {
            Ok(id) => id.min(i32::MAX as u32 - 1) as i32,
            Err(e) => fx_err(e),
        }
    })
}

#[no_mangle]
pub unsafe extern "C" fn renhdrum_fx_loop(
    fx: *mut RenHdcFx,
    loop_kind: u32,
    level: f32,
    pan: f32,
    now_ms: u32,
) -> i32 {
    ffi_guard(RENHDRUM_ERR_INTERNAL, || {
        if fx.is_null() {
            return RENHDRUM_ERR_NULL_PTR;
        }
        (*fx).log(now_ms, format_args!("loop,{loop_kind},{level},{pan}"));
        let r = lock_recover(&(*fx).inner).loop_set(loop_kind, level, pan, now_ms);
        (*fx).log_tuning_error(now_ms);
        match r {
            Ok(()) => RENHDRUM_OK,
            Err(e) => fx_err(e),
        }
    })
}

#[no_mangle]
pub unsafe extern "C" fn renhdrum_fx_state(fx: *mut RenHdcFx, flags: u32, now_ms: u32) -> i32 {
    ffi_guard(RENHDRUM_ERR_INTERNAL, || {
        if fx.is_null() {
            return RENHDRUM_ERR_NULL_PTR;
        }
        (*fx).log(now_ms, format_args!("state,{flags}"));
        lock_recover(&(*fx).inner).state(flags, now_ms);
        (*fx).log_tuning_error(now_ms);
        RENHDRUM_OK
    })
}

#[no_mangle]
pub unsafe extern "C" fn renhdrum_fx_mix(
    fx: *mut RenHdcFx,
    now_ms: u32,
    game_l: *const RenHdSideSample,
    game_r: *const RenHdSideSample,
    out_l: *mut RenHdSideSample,
    out_r: *mut RenHdSideSample,
) -> i32 {
    ffi_guard(RENHDRUM_ERR_INTERNAL, || {
        if fx.is_null() || out_l.is_null() || out_r.is_null() {
            return RENHDRUM_ERR_NULL_PTR;
        }
        let gl = if game_l.is_null() {
            None
        } else {
            Some(*game_l)
        };
        let gr = if game_r.is_null() {
            None
        } else {
            Some(*game_r)
        };
        let (l, r) = lock_recover(&(*fx).inner).mix(now_ms, gl, gr);
        *out_l = l;
        *out_r = r;
        RENHDRUM_OK
    })
}

#[no_mangle]
pub unsafe extern "C" fn renhdrum_fx_take_trigger_pulse(
    fx: *mut RenHdcFx,
    side: u8,
    now_ms: u32,
    out_level: *mut f32,
) -> i32 {
    ffi_guard(RENHDRUM_ERR_INTERNAL, || {
        if fx.is_null() || out_level.is_null() {
            return RENHDRUM_ERR_NULL_PTR;
        }
        if side > 1 {
            return RENHDRUM_ERR_INVALID_ARG;
        }
        match lock_recover(&(*fx).inner).take_trigger_pulse(side as usize, now_ms) {
            Some(l) => {
                (*fx).log(now_ms, format_args!("pulse,{side},{l}"));
                *out_level = l;
                1
            }
            None => 0,
        }
    })
}

#[no_mangle]
pub unsafe extern "C" fn renhdrum_fx_grab(
    fx: *mut RenHdcFx,
    on: i32,
    level: f32,
    now_ms: u32,
) -> i32 {
    ffi_guard(RENHDRUM_ERR_INTERNAL, || {
        if fx.is_null() {
            return RENHDRUM_ERR_NULL_PTR;
        }
        (*fx).log(now_ms, format_args!("grab,{},{level}", i32::from(on != 0)));
        lock_recover(&(*fx).inner).grab(on != 0, level, now_ms) as i32
    })
}

#[no_mangle]
pub unsafe extern "C" fn renhdrum_fx_take_trigger_hold(
    fx: *mut RenHdcFx,
    side: u8,
    now_ms: u32,
    out_level: *mut f32,
) -> i32 {
    ffi_guard(RENHDRUM_ERR_INTERNAL, || {
        if fx.is_null() || out_level.is_null() {
            return RENHDRUM_ERR_NULL_PTR;
        }
        if side > 1 {
            return RENHDRUM_ERR_INVALID_ARG;
        }
        match lock_recover(&(*fx).inner).take_trigger_hold(now_ms) {
            Some(l) => {
                *out_level = l;
                1
            }
            None => 0,
        }
    })
}

#[no_mangle]
pub unsafe extern "C" fn renhdrum_fx_gate(
    fx: *mut RenHdcFx,
    key: u32,
    cooldown_ms: u32,
    now_ms: u32,
) -> i32 {
    ffi_guard(RENHDRUM_ERR_INTERNAL, || {
        if fx.is_null() {
            return RENHDRUM_ERR_NULL_PTR;
        }
        lock_recover(&(*fx).inner).gate(key, cooldown_ms, now_ms) as i32
    })
}

#[no_mangle]
pub unsafe extern "C" fn renhdrum_fx_settle(
    fx: *mut RenHdcFx,
    key: u32,
    value: i32,
    hold_ms: u32,
    now_ms: u32,
) -> i32 {
    ffi_guard(RENHDRUM_ERR_INTERNAL, || {
        if fx.is_null() {
            return RENHDRUM_ERR_NULL_PTR;
        }
        lock_recover(&(*fx).inner).settle(key, value, hold_ms, now_ms)
    })
}

#[no_mangle]
pub unsafe extern "C" fn renhdrum_fx_tone(
    fx: *mut RenHdcFx,
    lo_amp: f32,
    lo_hz: f32,
    hi_amp: f32,
    hi_hz: f32,
    pan: f32,
    now_ms: u32,
) -> i32 {
    ffi_guard(RENHDRUM_ERR_INTERNAL, || {
        if fx.is_null() {
            return RENHDRUM_ERR_NULL_PTR;
        }
        lock_recover(&(*fx).inner).tone(lo_amp, lo_hz, hi_amp, hi_hz, pan, now_ms);
        RENHDRUM_OK
    })
}

#[no_mangle]
pub unsafe extern "C" fn renhdrum_fx_play_curated(
    fx: *mut RenHdcFx,
    kind: u32,
    strength: f32,
    pan: f32,
    now_ms: u32,
) -> i32 {
    ffi_guard(RENHDRUM_ERR_INTERNAL, || {
        if fx.is_null() {
            return RENHDRUM_ERR_NULL_PTR;
        }
        (*fx).log(now_ms, format_args!("play_curated,{kind},{strength},{pan}"));
        let r = lock_recover(&(*fx).inner).play_curated(kind, strength, pan, now_ms);
        (*fx).log_tuning_error(now_ms);
        match r {
            Ok(id) => id.min(i32::MAX as u32 - 1) as i32,
            Err(e) => fx_err(e),
        }
    })
}

#[no_mangle]
pub unsafe extern "C" fn renhdrum_fx_loop_curated(
    fx: *mut RenHdcFx,
    loop_kind: u32,
    level: f32,
    pan: f32,
    now_ms: u32,
) -> i32 {
    ffi_guard(RENHDRUM_ERR_INTERNAL, || {
        if fx.is_null() {
            return RENHDRUM_ERR_NULL_PTR;
        }
        (*fx).log(
            now_ms,
            format_args!("loop_curated,{loop_kind},{level},{pan}"),
        );
        let r = lock_recover(&(*fx).inner).loop_set_curated(loop_kind, level, pan, now_ms);
        (*fx).log_tuning_error(now_ms);
        match r {
            Ok(()) => RENHDRUM_OK,
            Err(e) => fx_err(e),
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ffi_version() {
        let p: Vec<u32> = env!("CARGO_PKG_VERSION")
            .split('.')
            .map(|s| s.parse().unwrap())
            .collect();
        assert_eq!(renhdrum_version(), (p[0] << 16) | (p[1] << 8) | p[2]);
    }

    #[test]
    fn ffi_encode_standard_side_and_packet() {
        unsafe {
            let mut side = [0u8; 4];
            let ret =
                renhdrum_encode_standard_side(160.0, 0.2562, 320.0, 0.5014, side.as_mut_ptr());
            assert_eq!(ret, RENHDRUM_OK);
            assert_eq!(side, [0x00, 0x89, 0xC0, 0x52]);

            let mut packet = [0u8; 8];
            let ret2 = renhdrum_encode_standard_packet(
                160.0,
                0.2562,
                320.0,
                0.5014,
                40.0,
                1.0,
                0.0,
                0.0,
                packet.as_mut_ptr(),
            );
            assert_eq!(ret2, RENHDRUM_OK);
            assert_eq!(&packet[0..4], &[0x00, 0x89, 0xC0, 0x52]);
            assert_eq!(&packet[4..8], &[0x00, 0x01, 0x01, 0x72]);
        }
    }

    #[test]
    fn ffi_click_reproduces_packet() {
        unsafe {
            let side = RenHdClickSide {
                kind: 0,
                res_high_code: 8,
                res_low_code: 8,
                pulse1_code: 14,
                pulse2_code: 0,
                res_high_off: true,
                res_low_off: false,
                pulse1_off: true,
                pulse2_off: false,
                amp7: 100,
                freq7: 0,
                freq_is_high: false,
            };

            let mut bytes = [0u8; 4];
            assert_eq!(
                renhdrum_click_encode_side(&side, bytes.as_mut_ptr()),
                RENHDRUM_OK
            );
            assert_eq!(bytes, [0xC2, 0xC8, 0x03, 0x72]);

            let mut decoded = RenHdClickSide {
                kind: 0,
                res_high_code: 0,
                res_low_code: 0,
                pulse1_code: 0,
                pulse2_code: 0,
                res_high_off: false,
                res_low_off: false,
                pulse1_off: false,
                pulse2_off: false,
                amp7: 0,
                freq7: 0,
                freq_is_high: false,
            };
            assert_eq!(
                renhdrum_click_decode_side(bytes.as_ptr(), &mut decoded),
                RENHDRUM_OK
            );
            assert_eq!(decoded.amp7, 100);
            assert_eq!(decoded.res_low_code, 8);
        }
    }

    #[test]
    fn ffi_engine_lifecycle_and_tick() {
        unsafe {
            let engine = renhdrum_engine_create(false, true);
            assert!(!engine.is_null());

            let settings = RenHdcSettings {
                enabled: true,
                usb_interval_ms: 15,
                bluetooth_level: 1,
                usb_auto_slow: true,
                sync_to_input: false,
                click_pulse: false,
                sync_bluetooth: false,
                usb_no_queue: false,
                usb_pause_ms: 0,
                envelope_5ms: false,
                frequency_in_packet: false,
                frequency_both_bands: false,
                bt_after_input: false,
                crisp_notes: false,
                bt_crisp_notes: false,
                bt_fast: false,
            };
            assert_eq!(
                renhdrum_engine_apply_settings(engine, &settings),
                RENHDRUM_OK
            );

            assert_eq!(
                renhdrum_engine_push_sample(
                    engine, 0, 0.5, 160.0, 0.0, 320.0, 0.5, 160.0, 0.0, 320.0
                ),
                RENHDRUM_OK
            );

            let mut packet = [0u8; 10];
            let tick_res = renhdrum_engine_tick(engine, 0, packet.as_mut_ptr());
            assert_eq!(tick_res, 1);
            assert_eq!(packet[0], 0x10);

            let tick_res2 = renhdrum_engine_tick(engine, 5_000, packet.as_mut_ptr());
            assert_eq!(tick_res2, 0); // Spaced out

            renhdrum_engine_destroy(engine);
        }
    }

    #[test]
    fn poisoned_engine_mutex_still_works() {
        unsafe {
            let engine = renhdrum_engine_create(false, false);
            assert!(!engine.is_null());
            let addr = engine as usize;
            let _ = std::thread::spawn(move || {
                let e = addr as *mut RenHdcEngine;
                let _g = (*e).inner.lock().unwrap();
                panic!("poison");
            })
            .join();
            assert!((*engine).inner.is_poisoned());
            assert_eq!(
                renhdrum_engine_push_sample(
                    engine, 0, 0.5, 160.0, 0.0, 320.0, 0.5, 160.0, 0.0, 320.0
                ),
                RENHDRUM_OK
            );
            let mut packet = [0u8; 10];
            assert_eq!(renhdrum_engine_tick(engine, 0, packet.as_mut_ptr()), 1);
            renhdrum_engine_destroy(engine);
        }
    }

    #[test]
    fn ffi_dualsense_dsp_and_triggers() {
        unsafe {
            let dsp = renhdrum_dualsense_dsp_create(100, true);
            assert!(!dsp.is_null());

            assert_eq!(
                renhdrum_dualsense_dsp_set_target(
                    dsp, 0.5, 160.0, 0.0, 320.0, 0.5, 160.0, 0.0, 320.0
                ),
                RENHDRUM_OK
            );

            let mut buffer = [0.0f32; 256 * 4];
            assert_eq!(
                renhdrum_dualsense_dsp_fill_f32(dsp, buffer.as_mut_ptr(), 256),
                RENHDRUM_OK
            );

            renhdrum_dualsense_dsp_destroy(dsp);

            let mut effects = [0u8; 47];
            assert_eq!(
                renhdrum_dualsense_evaluate_triggers(
                    DualSenseTriggerProfileConfig::BOW_DRAW_TITLE_ID,
                    false,
                    false,
                    false,
                    0,
                    i64::MAX,
                    effects.as_mut_ptr()
                ),
                RENHDRUM_OK
            );
            assert_eq!(effects[0], 0x0C);
        }
    }

    #[test]
    fn test_valve_grip_ffi() {
        unsafe {
            let mut report = [0u8; VALVE_GRIP_REPORT_SIZE];
            assert_eq!(
                renhdrum_valve_grip_build_report(std::ptr::null_mut(), 8, report.as_mut_ptr()),
                RENHDRUM_ERR_NULL_PTR
            );
            let dsp = renhdrum_valve_grip_dsp_create(100, false);
            assert!(!dsp.is_null());
            assert_eq!(
                renhdrum_valve_grip_build_report(dsp, 8, std::ptr::null_mut()),
                RENHDRUM_ERR_NULL_PTR
            );
            assert_eq!(
                renhdrum_valve_grip_build_report(dsp, 7, report.as_mut_ptr()),
                RENHDRUM_ERR_INVALID_ARG
            );
            assert_eq!(
                renhdrum_valve_grip_build_report(dsp, 9, report.as_mut_ptr()),
                0
            );
            assert_eq!((report[0], report[1]), (0x88, 31));
            assert_eq!(
                renhdrum_dualsense_dsp_set_half_target(dsp, false, 0.5, 160.0, 0.0, 320.0),
                RENHDRUM_OK
            );
            let mut loud = 0;
            for _ in 0..8 {
                loud |= renhdrum_valve_grip_build_report(dsp, 8, report.as_mut_ptr());
            }
            assert_eq!(loud, 1);
            renhdrum_dualsense_dsp_destroy(dsp);
        }
    }

    #[test]
    fn test_valve_grip_mode_and_drift_ffi() {
        unsafe {
            let mut mode_reports = [0u8; 8];
            assert_eq!(
                renhdrum_valve_grip_mode_tick(
                    std::ptr::null_mut(),
                    8,
                    0,
                    false,
                    mode_reports.as_mut_ptr()
                ),
                RENHDRUM_ERR_NULL_PTR
            );
            assert_eq!(
                renhdrum_valve_grip_mode_off(8, std::ptr::null_mut()),
                RENHDRUM_ERR_NULL_PTR
            );
            assert_eq!(
                renhdrum_valve_grip_mode_off(7, mode_reports.as_mut_ptr()),
                RENHDRUM_ERR_INVALID_ARG
            );
            assert_eq!(
                renhdrum_valve_grip_mode_off(9, mode_reports.as_mut_ptr()),
                2
            );
            assert_eq!(mode_reports, [0x86, 1, 2, 9, 0x86, 1, 5, 9]);

            let dsp = renhdrum_valve_grip_dsp_create_ex(100, false, true);
            assert!(!dsp.is_null());
            assert_eq!(
                renhdrum_valve_grip_mode_tick(dsp, 8, 0, false, std::ptr::null_mut()),
                RENHDRUM_ERR_NULL_PTR
            );
            assert_eq!(
                renhdrum_valve_grip_mode_tick(dsp, 7, 0, false, mode_reports.as_mut_ptr()),
                RENHDRUM_ERR_INVALID_ARG
            );

            assert_eq!(
                renhdrum_dualsense_dsp_set_half_target(dsp, false, 0.5, 160.0, 0.0, 320.0),
                RENHDRUM_OK
            );
            assert_eq!(
                renhdrum_valve_grip_mode_tick(dsp, 8, 0, false, mode_reports.as_mut_ptr()),
                2
            );
            assert_eq!(mode_reports, [0x86, 2, 2, 8, 0x86, 2, 5, 8]);
            assert_eq!(
                renhdrum_valve_grip_mode_tick(
                    dsp,
                    8,
                    3_000_000_000,
                    false,
                    mode_reports.as_mut_ptr()
                ),
                2
            );
            assert_eq!(mode_reports, [0x86, 2, 2, 8, 0x86, 2, 5, 8]);

            let mut report = [0u8; VALVE_GRIP_REPORT_SIZE];
            let mut skips = 0;
            for _ in 0..25_000 {
                // keeps the 1 s silence watchdog quiet
                renhdrum_dualsense_dsp_set_half_target(dsp, false, 0.5, 160.0, 0.0, 320.0);
                if renhdrum_valve_grip_build_report(dsp, 8, report.as_mut_ptr()) == 2 {
                    skips += 1;
                }
            }
            assert_eq!(skips, 1);

            renhdrum_dualsense_dsp_destroy(dsp);

            // Default create() keeps drift compensation off so legacy hosts never get return code 2.
            let legacy_dsp = renhdrum_valve_grip_dsp_create(100, false);
            assert_eq!(
                renhdrum_dualsense_dsp_set_half_target(legacy_dsp, false, 0.5, 160.0, 0.0, 320.0),
                RENHDRUM_OK
            );
            let mut legacy_skips = 0;
            for _ in 0..25_000 {
                if renhdrum_valve_grip_build_report(legacy_dsp, 8, report.as_mut_ptr()) == 2 {
                    legacy_skips += 1;
                }
            }
            assert_eq!(legacy_skips, 0);
            renhdrum_dualsense_dsp_destroy(legacy_dsp);
        }
    }

    #[test]
    fn test_dualsense_dsp_build_bt36_report_ffi() {
        unsafe {
            let mut report = [0u8; DS5_BT36_REPORT_SIZE];
            assert_eq!(
                renhdrum_dualsense_dsp_build_bt36_report(
                    std::ptr::null_mut(),
                    std::ptr::null(),
                    0,
                    report.as_mut_ptr()
                ),
                RENHDRUM_ERR_NULL_PTR
            );
            let dsp = renhdrum_dualsense_dsp_create(100, true);
            assert!(!dsp.is_null());
            assert_eq!(
                renhdrum_dualsense_dsp_build_bt36_report(
                    dsp,
                    std::ptr::null(),
                    0,
                    std::ptr::null_mut()
                ),
                RENHDRUM_ERR_NULL_PTR
            );
            assert_eq!(
                renhdrum_dualsense_dsp_build_bt36_report(
                    dsp,
                    std::ptr::null(),
                    0,
                    report.as_mut_ptr()
                ),
                1
            );
            assert_eq!(report[0], 0x36);
            renhdrum_dualsense_dsp_destroy(dsp);
        }
    }

    #[test]
    fn test_dualsense_dsp_bt36_auto_speaker_and_explicit_off_ffi() {
        unsafe {
            let dsp = renhdrum_dualsense_dsp_create(100, true);
            assert!(!dsp.is_null());
            let mut report = [0u8; DS5_BT36_REPORT_SIZE];

            // Host did not call set_speaker yet (e.g. brontide-ns2.exe over BT): auto-enables 60%.
            assert_eq!(
                renhdrum_dualsense_dsp_build_bt36_report(
                    dsp,
                    std::ptr::null(),
                    0,
                    report.as_mut_ptr()
                ),
                1
            );
            assert_eq!(report[13] & 0xA0, 0xA0);
            assert_eq!(report[14] & 0x80, 0x80);
            assert_eq!(report[18], 100);
            assert_eq!(report[20], 0x38);
            assert_eq!(report[50], 0x02);
            assert_eq!(&report[142..144], &[0x93, 200]);
            assert_eq!(&report[144..147], &[0xF4, 0xFF, 0xFE]);

            // Trigger an impact -> encoded speaker frame differs from silence.
            assert_eq!(
                renhdrum_dualsense_dsp_set_target(
                    dsp, 0.0, 160.0, 0.8, 300.0, 0.0, 160.0, 0.8, 300.0
                ),
                RENHDRUM_OK
            );
            let mut active_opus = false;
            for _ in 0..3 {
                assert_eq!(
                    renhdrum_dualsense_dsp_build_bt36_report(
                        dsp,
                        std::ptr::null(),
                        0,
                        report.as_mut_ptr()
                    ),
                    1
                );
                if report[144..344]
                    != [0xF4, 0xFF, 0xFE]
                        .into_iter()
                        .chain(std::iter::repeat_n(0u8, 197))
                        .collect::<Vec<_>>()[..]
                {
                    active_opus = true;
                }
            }
            assert!(active_opus, "expected active Opus packet over FFI 0x36");

            // Falling back to 0x32 turns off the auto-enabled speaker + studio motor.
            let mut report142 = [0u8; DS5_BT_HAPTICS_REPORT_SIZE];
            assert!(renhdrum_dualsense_dsp_build_bt_report(dsp, 0xFF, report142.as_mut_ptr()) >= 0);
            assert!(!(*dsp).inner.lock().unwrap().speaker_enabled());

            // Calling set_speaker(0) explicitly keeps 0x36 without speaker sub-packet 0x93.
            assert_eq!(renhdrum_dualsense_dsp_set_speaker(dsp, 0), RENHDRUM_OK);
            assert_eq!(
                renhdrum_dualsense_dsp_build_bt36_report(
                    dsp,
                    std::ptr::null(),
                    0,
                    report.as_mut_ptr()
                ),
                1
            );
            assert_eq!(report[13] & 0xA0, 0);
            assert_eq!(&report[142..394], &[0u8; 252]);

            renhdrum_dualsense_dsp_destroy(dsp);
        }
    }

    #[test]
    fn test_dualsense_game_speaker_bt36_ffi() {
        use crate::{RENHDRUM_ROUTE_PAD, RENHDRUM_SND_WEAPON};
        use std::f64::consts::TAU;
        unsafe {
            assert_eq!(
                renhdrum_dualsense_dsp_set_game_speaker(std::ptr::null_mut(), 1),
                RENHDRUM_ERR_NULL_PTR
            );

            let silence: Vec<u8> = [0xF4u8, 0xFF, 0xFE]
                .into_iter()
                .chain(std::iter::repeat_n(0u8, 197))
                .collect();
            let tone: Vec<f32> = (0..2048)
                .map(|i| 0.5 * (TAU * 1000.0 * (i as f64) / 48_000.0).sin() as f32)
                .collect();

            let dsp = renhdrum_dualsense_dsp_create(100, false);
            let ref_dsp = renhdrum_dualsense_dsp_create(100, false);
            assert!(!dsp.is_null() && !ref_dsp.is_null());

            // Default (game_speaker = 0): set_speaker(0) blocks game audio and omits 0x93.
            assert_eq!(renhdrum_dualsense_dsp_set_speaker(dsp, 0), RENHDRUM_OK);
            assert_eq!(renhdrum_dualsense_dsp_set_speaker(ref_dsp, 0), RENHDRUM_OK);
            assert_eq!(
                renhdrum_game_audio_route(dsp, std::ptr::null(), RENHDRUM_SND_WEAPON),
                RENHDRUM_ROUTE_MAIN
            );
            assert_eq!(
                renhdrum_game_audio_push(
                    dsp,
                    1,
                    RENHDRUM_SND_WEAPON,
                    tone.as_ptr(),
                    tone.len(),
                    1,
                    48_000
                ),
                RENHDRUM_OK
            );
            let mut r = [0u8; DS5_BT36_REPORT_SIZE];
            let mut r_ref = [0u8; DS5_BT36_REPORT_SIZE];
            assert_eq!(
                renhdrum_dualsense_dsp_build_bt36_report(dsp, std::ptr::null(), 0, r.as_mut_ptr()),
                1
            );
            assert_eq!(
                renhdrum_dualsense_dsp_build_bt36_report(
                    ref_dsp,
                    std::ptr::null(),
                    0,
                    r_ref.as_mut_ptr()
                ),
                1
            );
            assert_eq!(r[142], 0x00);

            // Enable game_speaker: without game audio pushed, no 0x93 even with rumble active.
            assert_eq!(renhdrum_dualsense_dsp_set_game_speaker(dsp, 1), RENHDRUM_OK);
            assert_eq!(
                renhdrum_game_audio_route(dsp, std::ptr::null(), RENHDRUM_SND_WEAPON),
                RENHDRUM_ROUTE_MAIN | RENHDRUM_ROUTE_PAD
            );
            assert_eq!(
                renhdrum_dualsense_dsp_set_target(
                    dsp, 0.35, 140.0, 0.45, 280.0, 0.35, 140.0, 0.45, 280.0
                ),
                RENHDRUM_OK
            );
            assert_eq!(
                renhdrum_dualsense_dsp_set_target(
                    ref_dsp, 0.35, 140.0, 0.45, 280.0, 0.35, 140.0, 0.45, 280.0
                ),
                RENHDRUM_OK
            );
            assert_eq!(
                renhdrum_dualsense_dsp_build_bt36_report(dsp, std::ptr::null(), 0, r.as_mut_ptr()),
                1
            );
            assert_eq!(
                renhdrum_dualsense_dsp_build_bt36_report(
                    ref_dsp,
                    std::ptr::null(),
                    0,
                    r_ref.as_mut_ptr()
                ),
                1
            );
            assert_eq!(r[142], 0x00);
            assert_eq!(r[78..142], r_ref[78..142]);
            assert_eq!(renhdrum_dualsense_dsp_play_material(dsp, 0, 1.0), 0);

            // Push game audio: 0x93 carries non-silent Opus while 64 rumble bytes stay identical.
            assert_eq!(
                renhdrum_game_audio_push(
                    dsp,
                    2,
                    RENHDRUM_SND_WEAPON,
                    tone.as_ptr(),
                    tone.len(),
                    1,
                    48_000
                ),
                RENHDRUM_OK
            );
            let mut saw_active_opus = false;
            for _ in 0..3 {
                assert_eq!(
                    renhdrum_dualsense_dsp_build_bt36_report(
                        dsp,
                        std::ptr::null(),
                        0,
                        r.as_mut_ptr()
                    ),
                    1
                );
                assert_eq!(
                    renhdrum_dualsense_dsp_build_bt36_report(
                        ref_dsp,
                        std::ptr::null(),
                        0,
                        r_ref.as_mut_ptr()
                    ),
                    1
                );
                assert_eq!(r[78..142], r_ref[78..142]);
                assert_eq!(&r[142..144], &[0x93, 200]);
                if r[144..344] != silence[..] {
                    saw_active_opus = true;
                }
            }
            assert!(
                saw_active_opus,
                "expected non-silent Opus 0x93 with game_speaker on"
            );

            // Turning game_speaker back off silences immediately.
            assert_eq!(renhdrum_dualsense_dsp_set_game_speaker(dsp, 0), RENHDRUM_OK);
            assert_eq!(
                renhdrum_game_audio_route(dsp, std::ptr::null(), RENHDRUM_SND_WEAPON),
                RENHDRUM_ROUTE_MAIN
            );
            assert_eq!(
                renhdrum_dualsense_dsp_build_bt36_report(dsp, std::ptr::null(), 0, r.as_mut_ptr()),
                1
            );
            assert_eq!(r[142], 0x00);

            // Headphones still block routing and pushed game audio when game_speaker is on.
            assert_eq!(renhdrum_dualsense_dsp_set_game_speaker(dsp, 1), RENHDRUM_OK);
            assert_eq!(renhdrum_game_audio_headphones(dsp, 1), RENHDRUM_OK);
            assert_eq!(
                renhdrum_game_audio_route(dsp, std::ptr::null(), RENHDRUM_SND_WEAPON),
                RENHDRUM_ROUTE_MAIN
            );
            assert_eq!(
                renhdrum_game_audio_push(
                    dsp,
                    3,
                    RENHDRUM_SND_WEAPON,
                    tone.as_ptr(),
                    tone.len(),
                    1,
                    48_000
                ),
                RENHDRUM_OK
            );
            assert_eq!(
                renhdrum_dualsense_dsp_build_bt36_report(dsp, std::ptr::null(), 0, r.as_mut_ptr()),
                1
            );
            assert_eq!(r[142], 0x00);

            renhdrum_dualsense_dsp_destroy(ref_dsp);
            renhdrum_dualsense_dsp_destroy(dsp);

            // Reverse order: set_game_speaker(1) before set_speaker(0) yields the same result.
            let rev = renhdrum_dualsense_dsp_create(100, false);
            assert!(!rev.is_null());
            assert_eq!(renhdrum_dualsense_dsp_set_game_speaker(rev, 1), RENHDRUM_OK);
            assert_eq!(renhdrum_dualsense_dsp_set_speaker(rev, 0), RENHDRUM_OK);
            assert_eq!(
                renhdrum_game_audio_route(rev, std::ptr::null(), RENHDRUM_SND_WEAPON),
                RENHDRUM_ROUTE_MAIN | RENHDRUM_ROUTE_PAD
            );
            assert_eq!(
                renhdrum_game_audio_push(
                    rev,
                    4,
                    RENHDRUM_SND_WEAPON,
                    tone.as_ptr(),
                    tone.len(),
                    1,
                    48_000
                ),
                RENHDRUM_OK
            );
            let mut rev_active = false;
            for _ in 0..3 {
                assert_eq!(
                    renhdrum_dualsense_dsp_build_bt36_report(
                        rev,
                        std::ptr::null(),
                        0,
                        r.as_mut_ptr()
                    ),
                    1
                );
                assert_eq!(&r[142..144], &[0x93, 200]);
                if r[144..344] != silence[..] {
                    rev_active = true;
                }
            }
            assert!(
                rev_active,
                "expected non-silent Opus 0x93 with reverse call order"
            );
            renhdrum_dualsense_dsp_destroy(rev);
        }
    }

    #[test]
    fn test_dualsense_dsp_build_bt_report_ffi() {
        unsafe {
            let mut report = [0u8; DS5_BT_HAPTICS_REPORT_SIZE];
            assert_eq!(
                renhdrum_dualsense_dsp_build_bt_report(
                    std::ptr::null_mut(),
                    0xFF,
                    report.as_mut_ptr()
                ),
                RENHDRUM_ERR_NULL_PTR
            );

            let dsp = renhdrum_dualsense_dsp_create(100, true);
            assert!(!dsp.is_null());

            assert_eq!(
                renhdrum_dualsense_dsp_build_bt_report(dsp, 0xFF, std::ptr::null_mut()),
                RENHDRUM_ERR_NULL_PTR
            );

            let r0 = renhdrum_dualsense_dsp_build_bt_report(dsp, 0xFF, report.as_mut_ptr());
            assert_eq!(r0, 0);
            assert_eq!(report[0], 0x32);

            assert_eq!(
                renhdrum_dualsense_dsp_set_target(
                    dsp, 1.0, 160.0, 1.0, 320.0, 1.0, 160.0, 1.0, 320.0
                ),
                RENHDRUM_OK
            );

            let mut got_signal = false;
            for _ in 0..5 {
                let r = renhdrum_dualsense_dsp_build_bt_report(dsp, 0xFF, report.as_mut_ptr());
                if r == 1 {
                    got_signal = true;
                }
            }
            assert!(got_signal, "expected at least one report to have signal");

            renhdrum_dualsense_dsp_destroy(dsp);
        }
    }

    #[test]
    fn test_eden_hook_stereo_latch_and_tick() {
        unsafe {
            let engine = renhdrum_engine_create(false, true);
            assert!(!engine.is_null());

            // 1. Emulate Eden calling SetVibration(Left) first with unique frequency/amplitude
            assert_eq!(
                renhdrum_engine_push_half_sample(
                    engine, 10_000, false, // Left
                    0.8,   // left_al
                    140.0, // left_fl
                    0.3,   // left_ah
                    280.0, // left_fh
                ),
                RENHDRUM_OK
            );

            // 2. Emulate Eden calling SetVibration(Right) 100 microseconds later with different values
            assert_eq!(
                renhdrum_engine_push_half_sample(
                    engine, 10_100, true,  // Right
                    0.2,   // right_al
                    200.0, // right_fl
                    0.6,   // right_ah
                    360.0, // right_fh
                ),
                RENHDRUM_OK
            );

            // 3. Tick engine: returns 1 with packed 10-byte report
            let mut packet = [0u8; 10];
            let res = renhdrum_engine_tick(engine, 15_000, packet.as_mut_ptr());
            assert_eq!(res, 1);
            assert_eq!(packet[0], 0x10);

            // Left (bytes 2..6) and Right (bytes 6..10) must be distinct and non-zero
            let left_bytes = &packet[2..6];
            let right_bytes = &packet[6..10];
            assert_ne!(left_bytes, &[0x00, 0x01, 0x40, 0x40]); // Not neutral
            assert_ne!(right_bytes, &[0x00, 0x01, 0x40, 0x40]); // Not neutral
            assert_ne!(left_bytes, right_bytes); // Pure stereo separation preserved!

            renhdrum_engine_destroy(engine);

            // DualSense DSP half-target check
            let dsp = renhdrum_dualsense_dsp_create(100, false);
            assert!(!dsp.is_null());
            assert_eq!(
                renhdrum_dualsense_dsp_set_half_target(dsp, false, 0.7, 150.0, 0.4, 300.0),
                RENHDRUM_OK
            );
            assert_eq!(
                renhdrum_dualsense_dsp_set_half_target(dsp, true, 0.3, 180.0, 0.5, 350.0),
                RENHDRUM_OK
            );
            let mut audio_buf = [0.0f32; 128 * 4];
            assert_eq!(
                renhdrum_dualsense_dsp_fill_f32(dsp, audio_buf.as_mut_ptr(), 128),
                RENHDRUM_OK
            );
            renhdrum_dualsense_dsp_destroy(dsp);
        }
    }

    #[test]
    fn xbox_rumble_c_api_round_trip() {
        unsafe {
            let rumble = renhdrum_xbox_rumble_create(false);
            assert!(!rumble.is_null());
            assert_eq!(
                renhdrum_xbox_rumble_push_half_sample(rumble, 0, false, 0.5, 160.0, 0.0, 320.0),
                RENHDRUM_OK
            );
            let mut motors = [0u16; 4];
            assert_eq!(renhdrum_xbox_rumble_tick(rumble, 0, motors.as_mut_ptr()), 1);
            assert!(motors[0] > 0);
            assert_eq!(renhdrum_xbox_rumble_tick(rumble, 1, motors.as_mut_ptr()), 0);
            assert_eq!(renhdrum_xbox_rumble_resend(rumble), RENHDRUM_OK);
            renhdrum_xbox_rumble_destroy(rumble);
            assert_eq!(
                renhdrum_xbox_rumble_resend(std::ptr::null_mut()),
                RENHDRUM_ERR_NULL_PTR
            );
        }
    }

    fn trace_csvs(dir: &std::path::Path) -> Vec<std::path::PathBuf> {
        std::fs::read_dir(dir)
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .filter(|path| path.extension().is_some_and(|ext| ext == "csv"))
            .collect()
    }

    #[test]
    fn fx_trace_roundtrip_replays_same_samples() {
        use crate::fx::replay;
        let dir = std::env::temp_dir().join(format!("fx-trace-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join(crate::trace::TRACE_FLAG_FILE), "1").unwrap();
        let wrapped = RenHdcFx::new_in(0, Some(&dir));
        let mut want = Vec::new();
        unsafe {
            let p = &wrapped as *const RenHdcFx as *mut RenHdcFx;
            for t in (0..=600u32).step_by(5) {
                match t {
                    0 => {
                        renhdrum_fx_play(p, 0, 0.8, -0.5, 0.6, t);
                        renhdrum_fx_loop(p, 0, 0.5, 0.0, t);
                    }
                    100 => {
                        renhdrum_fx_play(p, 4, 1.0, 0.7, -1.0, t);
                    }
                    300 => {
                        renhdrum_fx_state(p, 4, t);
                    }
                    _ => {}
                }
                let z = RenHdSideSample {
                    amp_low: 0.0,
                    freq_low: 0.0,
                    amp_high: 0.0,
                    freq_high: 0.0,
                };
                let (mut l, mut r) = (z, z);
                renhdrum_fx_mix(p, t, std::ptr::null(), std::ptr::null(), &mut l, &mut r);
                want.push((t, l, r));
            }
        }
        drop(wrapped);
        let csvs = trace_csvs(&dir);
        assert_eq!(csvs.len(), 1);
        let csv = std::fs::read_to_string(&csvs[0]).unwrap();
        std::fs::remove_dir_all(&dir).unwrap();
        assert!(
            csv.starts_with(
                "K,fx
FX,0,play,0,0.8,-0.5,0.6
"
            ),
            "{csv}"
        );
        let events = replay::parse_fx_lines(&csv);
        assert_eq!(events.len(), 4);
        let got = replay::replay(0, &events, 300);
        assert!(want.iter().any(|w| w.1.amp_low > 0.0));
        for (t, l, r) in want {
            let g = got.iter().find(|g| g.0 == t).unwrap();
            assert_eq!((g.1, g.2), (l, r), "t={t}");
        }
    }

    #[test]
    fn pro_engine_trace_writes_k_and_g_lines() {
        let _nx2_guard = crate::nx2::NX2_TEST_LOCK
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        crate::nx2::set_nx2_mode(0);
        let dir = std::env::temp_dir().join(format!("pro-trace-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join(crate::trace::TRACE_FLAG_FILE), "1").unwrap();
        {
            let mut engine = RenHdcEngine::new_in(false, true, Some(&dir));
            unsafe {
                assert_eq!(
                    renhdrum_engine_push_half_sample(
                        &mut engine,
                        2_000,
                        true,
                        0.25,
                        160.0,
                        0.5,
                        320.0
                    ),
                    RENHDRUM_OK
                );
            }
        }
        let csvs = trace_csvs(&dir);
        assert_eq!(csvs.len(), 1);
        let name = csvs[0].file_name().unwrap().to_string_lossy().into_owned();
        assert!(name.starts_with("hdrumble_trace-pro-"), "{name}");
        let csv = std::fs::read_to_string(&csvs[0]).unwrap();
        std::fs::remove_dir_all(&dir).unwrap();
        let lines: Vec<&str> = csv.lines().collect();
        assert_eq!(lines, ["K,pro", "G,2000,R,0.25,160,0.5,320,0.25,0.5"]);
    }

    #[test]
    fn dualsense_trace_uses_legacy_flag_and_writes_two_lines_per_target() {
        let _nx2_guard = crate::nx2::NX2_TEST_LOCK
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        crate::nx2::set_nx2_mode(0);
        let dir = std::env::temp_dir().join(format!("ds-trace-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join(crate::trace::TRACE_FLAG_FILE_LEGACY), "1").unwrap();
        {
            let trace = crate::trace::RumbleTrace::open_in("dualsense", Some(&dir))
                .map(std::sync::Mutex::new);
            let dsp = RenHdcDualSenseDsp {
                inner: std::sync::Mutex::new(DualSenseHapticsDsp::new(100, false)),
                bt_packer: std::sync::Mutex::new(DualSenseBtPacker::default()),
                bt_crisp_notes: false,
                is_grip: false,
                speaker_explicit: std::sync::atomic::AtomicBool::new(false),
                speaker_on: std::sync::atomic::AtomicBool::new(false),
                game_speaker: std::sync::atomic::AtomicBool::new(false),
                headphones_plugged: std::sync::atomic::AtomicBool::new(false),
                bt_auto_speaker: std::sync::atomic::AtomicBool::new(false),
                hd_off_saved: false,
                valve_grip: std::sync::Mutex::new(ValveGripState::default()),
                trace,
            };
            let ptr = &dsp as *const RenHdcDualSenseDsp as *mut RenHdcDualSenseDsp;
            unsafe {
                assert_eq!(
                    renhdrum_dualsense_dsp_set_target(
                        ptr, 0.1, 160.0, 0.2, 320.0, 0.3, 170.0, 0.4, 330.0
                    ),
                    RENHDRUM_OK
                );
            }
        }
        let csvs = trace_csvs(&dir);
        assert_eq!(csvs.len(), 1);
        let csv = std::fs::read_to_string(&csvs[0]).unwrap();
        std::fs::remove_dir_all(&dir).unwrap();
        let lines: Vec<&str> = csv.lines().collect();
        assert_eq!(lines.len(), 3);
        assert_eq!(lines[0], "K,dualsense");
        // old columns first, then the raw amplitudes (equal here: Mode 0 does not change them)
        assert!(
            lines[1].ends_with(",L,0.1,160,0.2,320,0.1,0.2"),
            "{}",
            lines[1]
        );
        assert!(
            lines[2].ends_with(",R,0.3,170,0.4,330,0.3,0.4"),
            "{}",
            lines[2]
        );
    }

    #[test]
    fn engine_handles_nan_gracefully_in_mode_2_and_mode_0() {
        let _nx2_guard = crate::nx2::NX2_TEST_LOCK
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        unsafe {
            // 1. Mode 2: amp_low = NaN, 140 Hz in first 25 ms -> yields silence, not 1.0 full rumble
            crate::nx2::set_nx2_mode(2);
            let engine2 = renhdrum_engine_create(false, true);
            assert!(!engine2.is_null());
            assert_eq!(
                renhdrum_engine_push_half_sample(
                    engine2,
                    5_000,
                    false, // Left
                    f32::NAN,
                    140.0,
                    0.0,
                    320.0,
                ),
                RENHDRUM_OK
            );
            assert_eq!(
                renhdrum_engine_push_half_sample(
                    engine2,
                    5_000,
                    true, // Right
                    f32::NAN,
                    140.0,
                    0.0,
                    320.0,
                ),
                RENHDRUM_OK
            );

            let mut packet = [0u8; 10];
            let res = renhdrum_engine_tick(engine2, 5_000, packet.as_mut_ptr());
            assert_eq!(res, 1);
            // Both left and right should be silent / neutral
            assert_eq!(&packet[2..6], &[0x00, 0x01, 0x40, 0x40]);
            assert_eq!(&packet[6..10], &[0x00, 0x01, 0x40, 0x40]);
            renhdrum_engine_destroy(engine2);

            // 2. Mode 0: NaN input -> output packet is silent
            crate::nx2::set_nx2_mode(0);
            let engine0 = renhdrum_engine_create(false, true);
            assert!(!engine0.is_null());
            assert_eq!(
                renhdrum_engine_push_half_sample(
                    engine0,
                    10_000,
                    false,
                    f32::NAN,
                    140.0,
                    f32::NAN,
                    320.0,
                ),
                RENHDRUM_OK
            );
            assert_eq!(
                renhdrum_engine_push_half_sample(
                    engine0,
                    10_000,
                    true,
                    f32::NAN,
                    140.0,
                    f32::NAN,
                    320.0,
                ),
                RENHDRUM_OK
            );

            let res0 = renhdrum_engine_tick(engine0, 10_000, packet.as_mut_ptr());
            assert_eq!(res0, 1);
            assert_eq!(&packet[2..6], &[0x00, 0x01, 0x40, 0x40]);
            assert_eq!(&packet[6..10], &[0x00, 0x01, 0x40, 0x40]);
            renhdrum_engine_destroy(engine0);
        }
        crate::nx2::set_nx2_mode(0);
    }

    /// Drives an Xbox rumble with a fixed small-amplitude input; returns the sum of all motor values.
    fn xbox_motor_sum(mode: i32, amp: f32) -> u64 {
        let _g = crate::nx2::NX2_TEST_LOCK
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        crate::nx2::set_nx2_mode(mode);
        let mut sum = 0u64;
        unsafe {
            let r = renhdrum_xbox_rumble_create(false);
            for i in 0..40i64 {
                let now = i * 5_000;
                for side in [false, true] {
                    renhdrum_xbox_rumble_push_half_sample(r, now, side, amp, 160.0, amp, 320.0);
                }
                let mut m = [0u16; 4];
                if renhdrum_xbox_rumble_tick(r, now, m.as_mut_ptr()) == 1 {
                    sum += m.iter().map(|&v| v as u64).sum::<u64>();
                }
            }
            renhdrum_xbox_rumble_destroy(r);
        }
        crate::nx2::set_nx2_mode(0);
        sum
    }

    #[test]
    fn xbox_mode2_curve_lifts_small_amplitudes() {
        let m0 = xbox_motor_sum(0, 0.02);
        let m2 = xbox_motor_sum(2, 0.02);
        assert!(m2 > m0, "mode 2 sum {m2} must exceed mode 0 sum {m0}");
    }

    #[test]
    fn xbox_nan_amplitude_is_silent_in_mode_0() {
        assert_eq!(xbox_motor_sum(0, f32::NAN), 0);
    }

    #[test]
    fn config_size_stays_48_and_hd_haptics_defaults_on() {
        assert_eq!(std::mem::size_of::<RenHdcConfig>(), 48);
        let ctrl = RumbleConfigController::default();
        assert!(!ctrl.dualsense_hd_haptics_off);
        assert!(!ctrl.xbox_trigger_rumble_off);
        let ffi_cfg = RenHdcConfig::from(&ctrl);
        assert!(!ffi_cfg.dualsense_hd_haptics_off);
        assert!(!ffi_cfg.xbox_trigger_rumble_off);
    }

    #[test]
    fn sanitized_mirror_roundtrips_every_field() {
        // Every field gets a distinct value, so any mirror field-order or
        // padding drift changes the round-trip result.
        let cfg = RenHdcConfig {
            enable_hd_rumble: true,
            hd_rumble_usb_interval_ms: 11,
            hd_rumble_bluetooth_level: 12,
            hd_rumble_usb_auto_slow: false,
            hd_rumble_experimental_usb_no_queue: true,
            hd_rumble_experimental_envelope_5ms: false,
            hd_rumble_experimental_frequency_in_packet: true,
            hd_rumble_experimental_frequency_both_bands: false,
            hd_rumble_experimental_bt_after_input: true,
            hd_rumble_experimental_bt_fast: false,
            hd_rumble_experimental_crisp_notes: true,
            hd_rumble_experimental_bt_crisp_notes: false,
            hd_rumble_experimental_sync_to_input: true,
            hd_rumble_experimental_click_pulse: false,
            hd_rumble_experimental_sync_bluetooth: true,
            hd_rumble_sync_auto_slow: false,
            strong_rumble: 0.25,
            weak_rumble: 0.5,
            enable_rumble: true,
            enable_adaptive_triggers: false,
            enable_dualsense_haptics: true,
            dualsense_haptics_volume: 70,
            dualsense_crisp_notes: false,
            dualsense_bt_crisp_notes: true,
            dualsense_hd_haptics_off: false,
            xbox_trigger_rumble_off: true,
        };
        let back = unsafe { read_config_sanitized(&cfg as *const RenHdcConfig) };
        assert_eq!(back, cfg);

        let s = RenHdcSettings {
            enabled: true,
            usb_interval_ms: 101,
            bluetooth_level: 4,
            usb_auto_slow: false,
            sync_to_input: true,
            click_pulse: false,
            sync_bluetooth: true,
            usb_no_queue: false,
            usb_pause_ms: 202,
            envelope_5ms: true,
            frequency_in_packet: false,
            frequency_both_bands: true,
            bt_after_input: false,
            crisp_notes: true,
            bt_crisp_notes: false,
            bt_fast: true,
        };
        let back_s = unsafe { read_settings_sanitized(&s as *const RenHdcSettings) };
        assert_eq!(back_s, s);
    }

    #[test]
    fn sanitized_decode_treats_non_binary_bool_bytes_as_true() {
        // A host that stores 0x02 / 0xFF in a flag slot must decode as true
        // instead of invoking undefined behaviour on an invalid `bool`.
        let mut buf = [0u8; std::mem::size_of::<RenHdcConfig>()];
        buf[std::mem::offset_of!(RenHdcConfig, enable_hd_rumble)] = 0x02;
        buf[std::mem::offset_of!(RenHdcConfig, enable_rumble)] = 0xFF;
        let cfg = unsafe { read_config_sanitized(buf.as_ptr().cast::<RenHdcConfig>()) };
        assert!(cfg.enable_hd_rumble);
        assert!(cfg.enable_rumble);
        // Untouched 0x00 bytes stay false (no collateral damage).
        assert!(!cfg.hd_rumble_usb_auto_slow);
        assert!(!cfg.xbox_trigger_rumble_off);
    }

    #[test]
    fn config_byte_47_is_xbox_trigger_rumble_off_and_resolve_safe() {
        // Byte 47 of the 48-byte RenHdcConfig is `xbox_trigger_rumble_off`.
        // Hosts MUST zero-init RenHdcConfig: a non-zero garbage byte (0xFF) decodes as
        // `xbox_trigger_rumble_off = true` (disabling Xbox trigger rumble), though it does
        // not corrupt `RenHdcSettings` resolved by `renhdrum_settings_resolve_pure`.
        assert_eq!(std::mem::size_of::<RenHdcConfig>(), 48);
        assert_eq!(
            std::mem::offset_of!(RenHdcConfig, xbox_trigger_rumble_off),
            47
        );

        let raw_zero = [0u8; 48];
        let mut raw_one = [0u8; 48];
        raw_one[47] = 0x01;
        let mut raw_ff = [0u8; 48];
        raw_ff[47] = 0xFF;

        let cfg0 = unsafe { read_config_sanitized(raw_zero.as_ptr().cast()) };
        let cfg1 = unsafe { read_config_sanitized(raw_one.as_ptr().cast()) };
        let cfg_ff = unsafe { read_config_sanitized(raw_ff.as_ptr().cast()) };
        assert!(!cfg0.xbox_trigger_rumble_off);
        assert!(cfg1.xbox_trigger_rumble_off);
        assert!(cfg_ff.xbox_trigger_rumble_off);

        let mut s0 = std::mem::MaybeUninit::<RenHdcSettings>::uninit();
        let mut s_ff = std::mem::MaybeUninit::<RenHdcSettings>::uninit();
        unsafe {
            assert_eq!(
                renhdrum_settings_resolve_pure(raw_zero.as_ptr().cast(), s0.as_mut_ptr()),
                RENHDRUM_OK
            );
            assert_eq!(
                renhdrum_settings_resolve_pure(raw_ff.as_ptr().cast(), s_ff.as_mut_ptr()),
                RENHDRUM_OK
            );
            assert_eq!(s0.assume_init(), s_ff.assume_init());
        }
    }

    #[test]
    fn hd_haptics_blocks_match_lichii_hd_118_and_guard_bits() {
        // Expected 47-byte blocks copied directly from lichii hd-118 renhdrum_pad.cpp:229-255.
        let mut expected_speaker_on = [0u8; 47];
        expected_speaker_on[0] = 0xA0;
        expected_speaker_on[1] = 0x80;
        expected_speaker_on[5] = 100;
        expected_speaker_on[7] = 0x38; // louder speaker route than the 0x30 of the original
        expected_speaker_on[37] = 0x02;

        let mut expected_speaker_off = [0u8; 47];
        expected_speaker_off[0] = 0x80;
        expected_speaker_off[7] = 0x00;

        let sample_effect: [u8; 11] = [
            0x26, 0xFC, 0x03, 0x00, 0x02, 0x1E, 0x00, 0x00, 0x00, 0x20, 0x00,
        ];
        let mut expected_right = [0u8; 47];
        expected_right[0] = 0x04;
        expected_right[10..21].copy_from_slice(&sample_effect);

        let mut expected_left = [0u8; 47];
        expected_left[0] = 0x08;
        expected_left[21..32].copy_from_slice(&sample_effect);

        let off_effect: [u8; 11] = [0x05, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
        let mut expected_right_off = [0u8; 47];
        expected_right_off[0] = 0x04;
        expected_right_off[10..21].copy_from_slice(&off_effect);

        let mut expected_left_off = [0u8; 47];
        expected_left_off[0] = 0x08;
        expected_left_off[21..32].copy_from_slice(&off_effect);

        unsafe {
            // Null output guards return -1 without writing.
            assert_eq!(
                renhdrum_hd_haptics_speaker_block(1, std::ptr::null_mut()),
                -1
            );
            assert_eq!(
                renhdrum_hd_haptics_speaker_block(0, std::ptr::null_mut()),
                -1
            );
            assert_eq!(
                renhdrum_hd_haptics_trigger_block(1, sample_effect.as_ptr(), std::ptr::null_mut()),
                -1
            );
            assert_eq!(
                renhdrum_hd_haptics_trigger_block(0, std::ptr::null(), std::ptr::null_mut()),
                -1
            );

            // Pre-fill buffers with 0xFF to verify full zero-clearing of unused bytes.
            let mut out = [0xFFu8; 47];
            assert_eq!(renhdrum_hd_haptics_speaker_block(1, out.as_mut_ptr()), 0);
            assert_eq!(out, expected_speaker_on);
            assert_eq!(out[0] & 0x03, 0);

            out = [0xFFu8; 47];
            assert_eq!(renhdrum_hd_haptics_speaker_block(0, out.as_mut_ptr()), 0);
            assert_eq!(out, expected_speaker_off);
            assert_eq!(out[0] & 0x03, 0);

            out = [0xFFu8; 47];
            assert_eq!(
                renhdrum_hd_haptics_trigger_block(1, sample_effect.as_ptr(), out.as_mut_ptr()),
                0
            );
            assert_eq!(out, expected_right);
            assert_eq!(out[0] & 0x03, 0);

            out = [0xFFu8; 47];
            assert_eq!(
                renhdrum_hd_haptics_trigger_block(0, sample_effect.as_ptr(), out.as_mut_ptr()),
                0
            );
            assert_eq!(out, expected_left);
            assert_eq!(out[0] & 0x03, 0);

            out = [0xFFu8; 47];
            assert_eq!(
                renhdrum_hd_haptics_trigger_block(1, std::ptr::null(), out.as_mut_ptr()),
                0
            );
            assert_eq!(out, expected_right_off);
            assert_eq!(out[0] & 0x03, 0);
            assert!(!(0xFC..=0xFE).contains(&out[10]));

            out = [0xFFu8; 47];
            assert_eq!(
                renhdrum_hd_haptics_trigger_block(0, std::ptr::null(), out.as_mut_ptr()),
                0
            );
            assert_eq!(out, expected_left_off);
            assert_eq!(out[0] & 0x03, 0);
            assert!(!(0xFC..=0xFE).contains(&out[21]));

            // Roundtrip from renhdrum_tri_trigger_update -> renhdrum_hd_haptics_trigger_block:
            // never sets motor rumble bits 0x01/0x02 and never emits trigger mode bytes 0xFC..0xFE.
            let tri = renhdrum_tri_trigger_create();
            assert!(!tri.is_null());
            let mut eff = [0u8; 11];
            assert_eq!(
                renhdrum_tri_trigger_update(
                    tri,
                    0,
                    200,
                    0.0,
                    160.0,
                    0.0,
                    320.0,
                    true,
                    eff.as_mut_ptr()
                ),
                0
            );
            assert_eq!(
                renhdrum_tri_trigger_update(
                    tri,
                    10,
                    200,
                    0.5,
                    160.0,
                    0.0,
                    320.0,
                    true,
                    eff.as_mut_ptr()
                ),
                1
            );
            assert!(!(0xFC..=0xFE).contains(&eff[0]));
            assert_eq!(
                renhdrum_hd_haptics_trigger_block(1, eff.as_ptr(), out.as_mut_ptr()),
                0
            );
            assert_eq!(out[0], 0x04);
            assert_eq!(out[0] & 0x03, 0);
            assert_eq!(&out[10..21], &eff);
            assert!(!(0xFC..=0xFE).contains(&out[10]));
            renhdrum_tri_trigger_destroy(tri);
        }
    }

    #[test]
    fn ffi_guard_catches_panic_and_returns_fallback() {
        let got = ffi_guard(RENHDRUM_ERR_INTERNAL, || -> i32 { panic!("boom") });
        assert_eq!(got, RENHDRUM_ERR_INTERNAL);
    }

    #[test]
    fn dualsense_fill_f32_rejects_oversized_frame_count() {
        unsafe {
            let dsp = renhdrum_dualsense_dsp_create(100, true);
            assert!(!dsp.is_null());
            let mut dummy = [0.0f32; 4];
            assert_eq!(
                renhdrum_dualsense_dsp_fill_f32(dsp, dummy.as_mut_ptr(), (isize::MAX as usize) / 4),
                RENHDRUM_ERR_INVALID_ARG
            );
            assert_eq!(
                renhdrum_dualsense_dsp_fill_f32(dsp, dummy.as_mut_ptr(), usize::MAX),
                RENHDRUM_ERR_INVALID_ARG
            );
            renhdrum_dualsense_dsp_destroy(dsp);
        }
    }

    #[test]
    fn pro2_ffi_null_guards_and_report_roundtrip() {
        let _g = crate::nx2::NX2_TEST_LOCK
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        crate::nx2::set_nx2_mode(0);
        unsafe {
            let mut report = [0u8; PRO2_REPORT_SIZE];
            renhdrum_pro2_destroy(std::ptr::null_mut());
            assert_eq!(
                renhdrum_pro2_push_half_sample(
                    std::ptr::null_mut(),
                    0,
                    false,
                    0.5,
                    80.0,
                    0.5,
                    160.0
                ),
                RENHDRUM_ERR_NULL_PTR
            );
            assert_eq!(
                renhdrum_pro2_build_report(std::ptr::null_mut(), 0, report.as_mut_ptr()),
                RENHDRUM_ERR_NULL_PTR
            );
            assert_eq!(
                renhdrum_pro2_silent_report(std::ptr::null_mut(), report.as_mut_ptr()),
                RENHDRUM_ERR_NULL_PTR
            );

            let h = renhdrum_pro2_create(0);
            assert!(!h.is_null());
            assert_eq!(
                renhdrum_pro2_build_report(h, 0, std::ptr::null_mut()),
                RENHDRUM_ERR_NULL_PTR
            );
            assert_eq!(
                renhdrum_pro2_silent_report(h, std::ptr::null_mut()),
                RENHDRUM_ERR_NULL_PTR
            );

            assert_eq!(
                renhdrum_pro2_push_half_sample(h, 0, false, 0.5, 80.0, 0.25, 160.0),
                RENHDRUM_OK
            );
            assert_eq!(renhdrum_pro2_build_report(h, 5_000, report.as_mut_ptr()), 0);
            assert_eq!(
                renhdrum_pro2_build_report(h, 15_000, report.as_mut_ptr()),
                1
            );
            assert_eq!(report[0], 0x02);
            assert_eq!(report[1], 0x70);
            assert_eq!(report[17], 0x70);
            assert!(report[2..17].iter().any(|&b| b != 0));
            // Right side was untouched -> zeroed sample payload
            assert!(report[18..33].iter().all(|&b| b == 0));

            let mut silent = [0xFFu8; PRO2_REPORT_SIZE];
            assert_eq!(
                renhdrum_pro2_silent_report(h, silent.as_mut_ptr()),
                RENHDRUM_OK
            );
            assert_eq!(silent[0], 0x02);
            assert_eq!(silent[1], 0x71);
            assert_eq!(silent[17], 0x71);
            assert!(silent[2..17].iter().all(|&b| b == 0));
            assert!(silent[18..33].iter().all(|&b| b == 0));
            assert!(silent[33..].iter().all(|&b| b == 0));

            renhdrum_pro2_destroy(h);
        }
        crate::nx2::set_nx2_mode(0);
    }

    #[test]
    fn bt36_respects_hd_off_saved_and_explicit_speaker() {
        let mut dsp = RenHdcDualSenseDsp {
            inner: std::sync::Mutex::new(DualSenseHapticsDsp::new(100, false)),
            bt_packer: std::sync::Mutex::new(DualSenseBtPacker::default()),
            bt_crisp_notes: false,
            is_grip: false,
            speaker_explicit: std::sync::atomic::AtomicBool::new(false),
            speaker_on: std::sync::atomic::AtomicBool::new(false),
            game_speaker: std::sync::atomic::AtomicBool::new(false),
            headphones_plugged: std::sync::atomic::AtomicBool::new(false),
            bt_auto_speaker: std::sync::atomic::AtomicBool::new(false),
            hd_off_saved: true,
            valve_grip: std::sync::Mutex::new(ValveGripState::default()),
            trace: None,
        };
        let ptr = std::ptr::addr_of_mut!(dsp);
        let mut report = [0u8; DS5_BT36_REPORT_SIZE];
        unsafe {
            let rc = renhdrum_dualsense_dsp_build_bt36_report(
                ptr,
                std::ptr::null(),
                0,
                report.as_mut_ptr(),
            );
            assert!(rc >= 0);
            assert!(!lock_recover(&dsp.inner).speaker_enabled());

            assert_eq!(renhdrum_dualsense_dsp_set_speaker(ptr, 60), RENHDRUM_OK);
            let rc2 = renhdrum_dualsense_dsp_build_bt36_report(
                ptr,
                std::ptr::null(),
                0,
                report.as_mut_ptr(),
            );
            assert!(rc2 >= 0);
            assert!(lock_recover(&dsp.inner).speaker_enabled());
        }
    }

    #[test]
    fn xbox_rumble_push_nan_freq_does_not_nan_pitch() {
        let _g = crate::nx2::NX2_TEST_LOCK
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        crate::nx2::set_nx2_mode(0);
        unsafe {
            let r = renhdrum_xbox_rumble_create(false);
            assert!(!r.is_null());
            assert_eq!(
                renhdrum_xbox_rumble_push_half_sample(r, 0, false, 0.5, f32::NAN, 0.25, f32::NAN),
                RENHDRUM_OK
            );
            {
                let guard = lock_recover(&(*r).inner);
                assert!(!guard.band_pitch(0).is_nan());
                assert!(!guard.band_pitch(1).is_nan());
            }
            let mut motors = [0u16; 4];
            let rc = renhdrum_xbox_rumble_tick(r, 10_000, motors.as_mut_ptr());
            assert!(rc >= 0);
            renhdrum_xbox_rumble_destroy(r);
        }
        crate::nx2::set_nx2_mode(0);
    }

    #[test]
    fn fx_ffi_basic_and_errors() {
        unsafe {
            assert_eq!(
                renhdrum_fx_play(std::ptr::null_mut(), 0, 1.0, 0.0, 0.0, 0),
                RENHDRUM_ERR_NULL_PTR
            );
            let fx = renhdrum_fx_create(3);
            assert!(!fx.is_null());
            assert_eq!(
                renhdrum_fx_play(fx, 99, 1.0, 0.0, 0.0, 0),
                RENHDRUM_ERR_INVALID_ARG
            );
            assert!(renhdrum_fx_play(fx, 0, 1.0, 0.5, 0.8, 0) >= 0);
            let z = RenHdSideSample {
                amp_low: 0.0,
                freq_low: 0.0,
                amp_high: 0.0,
                freq_high: 0.0,
            };
            let (mut l, mut r) = (z, z);
            assert_eq!(
                renhdrum_fx_mix(fx, 5, std::ptr::null(), std::ptr::null(), &mut l, &mut r),
                RENHDRUM_OK
            );
            assert!(l.amp_low > 0.0);
            assert_eq!(
                renhdrum_fx_mix(
                    fx,
                    10,
                    std::ptr::null(),
                    std::ptr::null(),
                    std::ptr::null_mut(),
                    &mut r
                ),
                RENHDRUM_ERR_NULL_PTR
            );
            assert_eq!(renhdrum_fx_state(fx, 1, 10), RENHDRUM_OK);
            assert_eq!(
                renhdrum_fx_play(fx, 0, 1.0, 0.0, 0.0, 11),
                RENHDRUM_FX_DROPPED
            );
            let mut lv = 0.0f32;
            assert_eq!(
                renhdrum_fx_take_trigger_pulse(fx, 2, 11, &mut lv),
                RENHDRUM_ERR_INVALID_ARG
            );
            assert!(renhdrum_fx_play_curated(fx, 20, 0.3, 0.0, 12) >= 0);
            assert_eq!(renhdrum_fx_loop_curated(fx, 1, 0.5, 0.0, 12), RENHDRUM_OK);
            assert_eq!(
                renhdrum_fx_tone(fx, 0.1, 220.0, 0.2, 440.0, 0.0, 12),
                RENHDRUM_OK
            );
            renhdrum_fx_destroy(fx);
        }
    }

    #[test]
    fn xbox_rumble_set_trigger_rumble_ffi_and_saved_default() {
        let _g = crate::nx2::NX2_TEST_LOCK
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        crate::nx2::set_nx2_mode(0);
        unsafe {
            assert_eq!(
                renhdrum_xbox_rumble_set_trigger_rumble(std::ptr::null_mut(), false),
                RENHDRUM_ERR_NULL_PTR
            );

            let r = renhdrum_xbox_rumble_create_motors(false, 4);
            assert!(!r.is_null());
            assert_eq!(
                renhdrum_xbox_rumble_set_trigger_rumble(r, false),
                RENHDRUM_OK
            );
            assert!(!lock_recover(&(*r).inner).trigger_rumble_enabled());
            assert_eq!(
                renhdrum_xbox_rumble_push_half_sample(r, 0, false, 0.90, 160.0, 0.0, 320.0),
                RENHDRUM_OK
            );
            let mut motors = [0u16; 4];
            assert_eq!(renhdrum_xbox_rumble_tick(r, 0, motors.as_mut_ptr()), 1);
            assert_eq!((motors[2], motors[3]), (0, 0));
            assert!(motors[0] > 0 || motors[1] > 0);

            assert_eq!(
                renhdrum_xbox_rumble_set_trigger_rumble(r, true),
                RENHDRUM_OK
            );
            assert!(lock_recover(&(*r).inner).trigger_rumble_enabled());
            renhdrum_xbox_rumble_destroy(r);

            // Simulate trigger_off_saved = true without explicit override: tick enforces off.
            let mut mapper = XboxRumbleMapper::new(false, XboxRumbleTuning::default());
            mapper.set_trigger_rumble(false);
            let saved_off = RenHdcXboxRumble {
                inner: std::sync::Mutex::new(mapper),
                trigger_rumble_explicit: std::sync::atomic::AtomicBool::new(false),
                trigger_off_saved: true,
            };
            let ptr = &saved_off as *const RenHdcXboxRumble as *mut RenHdcXboxRumble;
            assert_eq!(
                renhdrum_xbox_rumble_push_half_sample(ptr, 0, false, 0.90, 160.0, 0.0, 320.0),
                RENHDRUM_OK
            );
            assert_eq!(renhdrum_xbox_rumble_tick(ptr, 0, motors.as_mut_ptr()), 1);
            assert_eq!((motors[2], motors[3]), (0, 0));

            // Two-motor pads fold trigger pulses into grips, so saved xbox_trigger_rumble_off
            // must not auto-disable them (only an explicit set_trigger_rumble(false) does).
            let mut two_m = XboxRumbleMapper::new(false, XboxRumbleTuning::default());
            two_m.set_two_motor(true);
            let two_saved_off = RenHdcXboxRumble {
                inner: std::sync::Mutex::new(two_m),
                trigger_rumble_explicit: std::sync::atomic::AtomicBool::new(false),
                trigger_off_saved: true,
            };
            let two_ptr = &two_saved_off as *const RenHdcXboxRumble as *mut RenHdcXboxRumble;
            assert_eq!(
                renhdrum_xbox_rumble_push_half_sample(two_ptr, 0, false, 0.90, 160.0, 0.0, 320.0),
                RENHDRUM_OK
            );
            assert_eq!(
                renhdrum_xbox_rumble_tick(two_ptr, 0, motors.as_mut_ptr()),
                1
            );
            assert!(lock_recover(&(*two_ptr).inner).trigger_rumble_enabled());
            assert_eq!((motors[2], motors[3]), (0, 0));
        }
        crate::nx2::set_nx2_mode(0);
    }

    #[test]
    fn tri_trigger_set_xbox_enabled_ffi_toggle() {
        unsafe {
            assert_eq!(
                renhdrum_tri_trigger_set_xbox_enabled(std::ptr::null_mut(), false),
                RENHDRUM_ERR_NULL_PTR
            );

            let h = renhdrum_tri_trigger_create();
            assert!(!h.is_null());
            let mut lv = 999u16;

            // Default enabled: quiet then sharp hit while held triggers non-zero level.
            assert_eq!(
                renhdrum_tri_trigger_update_xbox(h, 0, 200, 0.0, 160.0, 0.0, 320.0, true, &mut lv),
                0
            );
            assert_eq!(lv, 0);
            assert_eq!(
                renhdrum_tri_trigger_update_xbox(
                    h, 20, 200, 0.20, 180.0, 0.01, 250.0, true, &mut lv
                ),
                1
            );
            assert!(lv > 0);

            // Disable mid-pulse: writes 0 and returns 1 once, then 0 thereafter even on fresh hits.
            assert_eq!(renhdrum_tri_trigger_set_xbox_enabled(h, false), RENHDRUM_OK);
            assert_eq!(
                renhdrum_tri_trigger_update_xbox(
                    h, 30, 200, 0.20, 180.0, 0.01, 250.0, true, &mut lv
                ),
                1
            );
            assert_eq!(lv, 0);
            assert_eq!(
                renhdrum_tri_trigger_update_xbox(
                    h, 40, 200, 0.20, 180.0, 0.01, 250.0, true, &mut lv
                ),
                0
            );
            assert_eq!(lv, 0);
            assert_eq!(
                renhdrum_tri_trigger_update_xbox(
                    h, 200, 200, 0.0, 160.0, 0.0, 320.0, true, &mut lv
                ),
                0
            );
            assert_eq!(
                renhdrum_tri_trigger_update_xbox(
                    h, 220, 200, 0.20, 180.0, 0.01, 250.0, true, &mut lv
                ),
                0
            );
            assert_eq!(lv, 0);

            // Re-enable and hit after quiet: level returns > 0.
            assert_eq!(renhdrum_tri_trigger_set_xbox_enabled(h, true), RENHDRUM_OK);
            assert_eq!(
                renhdrum_tri_trigger_update_xbox(
                    h, 400, 200, 0.0, 160.0, 0.0, 320.0, true, &mut lv
                ),
                0
            );
            assert_eq!(
                renhdrum_tri_trigger_update_xbox(
                    h, 420, 200, 0.20, 180.0, 0.01, 250.0, true, &mut lv
                ),
                1
            );
            assert!(lv > 0);

            renhdrum_tri_trigger_destroy(h);
        }
    }

    #[test]
    fn test_check_abi_ok_and_mismatch() {
        use std::mem::size_of;
        let cfg = size_of::<RenHdcConfig>() as u32;
        let set = size_of::<RenHdcSettings>() as u32;
        let opt = size_of::<crate::options::RenHdcOption>() as u32;
        let dev = size_of::<crate::device::RenHdcDeviceInfo>() as u32;

        // Version checks
        assert_eq!(
            renhdrum_check_abi(RENHDRUM_VERSION, cfg, set, opt, dev),
            RENHDRUM_OK
        );
        assert_eq!(
            renhdrum_check_abi(RENHDRUM_VERSION + 1, cfg, set, opt, dev),
            RENHDRUM_ERR_ABI_MISMATCH
        );
        assert_eq!(
            renhdrum_check_abi(0x010000, cfg, set, opt, dev),
            RENHDRUM_ERR_ABI_MISMATCH
        );

        // Config: exact match required (smaller, equal, larger)
        assert_eq!(
            renhdrum_check_abi(RENHDRUM_VERSION, cfg - 1, set, opt, dev),
            RENHDRUM_ERR_ABI_MISMATCH
        );
        assert_eq!(
            renhdrum_check_abi(RENHDRUM_VERSION, cfg, set, opt, dev),
            RENHDRUM_OK
        );
        assert_eq!(
            renhdrum_check_abi(RENHDRUM_VERSION, cfg + 1, set, opt, dev),
            RENHDRUM_ERR_ABI_MISMATCH
        );

        // Settings: exact match required (smaller, equal, larger)
        assert_eq!(
            renhdrum_check_abi(RENHDRUM_VERSION, cfg, set - 1, opt, dev),
            RENHDRUM_ERR_ABI_MISMATCH
        );
        assert_eq!(
            renhdrum_check_abi(RENHDRUM_VERSION, cfg, set, opt, dev),
            RENHDRUM_OK
        );
        assert_eq!(
            renhdrum_check_abi(RENHDRUM_VERSION, cfg, set + 1, opt, dev),
            RENHDRUM_ERR_ABI_MISMATCH
        );

        // Option: DLL >= host allowed (host smaller, equal, host larger)
        assert_eq!(
            renhdrum_check_abi(RENHDRUM_VERSION, cfg, set, opt - 1, dev),
            RENHDRUM_OK
        );
        assert_eq!(
            renhdrum_check_abi(RENHDRUM_VERSION, cfg, set, opt, dev),
            RENHDRUM_OK
        );
        assert_eq!(
            renhdrum_check_abi(RENHDRUM_VERSION, cfg, set, opt + 1, dev),
            RENHDRUM_ERR_ABI_MISMATCH
        );

        // DeviceInfo: DLL >= host allowed (host smaller, equal, host larger)
        assert_eq!(
            renhdrum_check_abi(RENHDRUM_VERSION, cfg, set, opt, dev - 1),
            RENHDRUM_OK
        );
        assert_eq!(
            renhdrum_check_abi(RENHDRUM_VERSION, cfg, set, opt, dev),
            RENHDRUM_OK
        );
        assert_eq!(
            renhdrum_check_abi(RENHDRUM_VERSION, cfg, set, opt, dev + 1),
            RENHDRUM_ERR_ABI_MISMATCH
        );
    }

    #[test]
    fn test_trigger_owner_set_ffi() {
        unsafe {
            assert_eq!(
                renhdrum_trigger_owner_set(std::ptr::null_mut(), 0, 1),
                RENHDRUM_ERR_NULL_PTR
            );
            let d = renhdrum_trigger_director_create();
            assert_eq!(
                renhdrum_trigger_owner_set(d, 2, 1),
                RENHDRUM_ERR_INVALID_ARG
            );
            assert_eq!(
                renhdrum_trigger_owner_set(d, 1, 2),
                RENHDRUM_ERR_INVALID_ARG
            );

            let mut out11 = [0u8; 11];
            renhdrum_trigger_director_item(d, 1, crate::dualsense::trigger_director::ITEM_KART);
            renhdrum_trigger_director_pull(d, 1, 0.0, 0);
            renhdrum_trigger_director_racing(d, 0.0, 1, true, 0);
            assert_eq!(renhdrum_trigger_owner_set(d, 1, 1), RENHDRUM_OK);
            renhdrum_trigger_director_pull(d, 1, 0.0, 80);
            renhdrum_trigger_director_racing(d, 0.0, 1, true, 80);
            assert_eq!(
                renhdrum_trigger_director_tick(d, 1, 80, out11.as_mut_ptr()),
                0
            );
            // Back to RenHDrum: the same notch is emitted again.
            assert_eq!(renhdrum_trigger_owner_set(d, 1, 0), RENHDRUM_OK);
            assert_eq!(
                renhdrum_trigger_director_tick(d, 1, 90, out11.as_mut_ptr()),
                1
            );
            assert_eq!(out11[0], 0x25);
            renhdrum_trigger_director_destroy(d);
        }
    }

    #[test]
    fn test_trigger_director_kart_ffi() {
        unsafe {
            // Null pointers are safe / return RENHDRUM_ERR_NULL_PTR.
            renhdrum_trigger_director_racing(std::ptr::null_mut(), 1.0, 1, true, 0);
            let mut lv = 0u16;
            assert_eq!(
                renhdrum_trigger_director_tick_xbox(std::ptr::null_mut(), 1, 0, &mut lv),
                RENHDRUM_ERR_NULL_PTR
            );

            let d = renhdrum_trigger_director_create();
            assert!(!d.is_null());
            assert_eq!(
                renhdrum_trigger_director_tick_xbox(d, 1, 0, std::ptr::null_mut()),
                RENHDRUM_ERR_NULL_PTR
            );
            assert_eq!(
                renhdrum_trigger_director_tick_xbox(d, 2, 0, &mut lv),
                RENHDRUM_ERR_INVALID_ARG
            );

            // Full cycle: item(1, ITEM_KART) -> pull -> racing -> tick / tick_xbox.
            let mut out11 = [0u8; 11];
            renhdrum_trigger_director_item(d, 1, crate::dualsense::trigger_director::ITEM_KART);
            renhdrum_trigger_director_pull(d, 1, 0.0, 0);
            renhdrum_trigger_director_racing(d, 0.0, 1, true, 0);
            assert_eq!(
                renhdrum_trigger_director_tick(d, 1, 50, out11.as_mut_ptr()),
                0
            );

            // After 80 ms hold, R2 hop notch activates and Xbox stays at 0.
            renhdrum_trigger_director_pull(d, 1, 0.0, 80);
            renhdrum_trigger_director_racing(d, 0.0, 1, true, 80);
            assert_eq!(
                renhdrum_trigger_director_tick(d, 1, 80, out11.as_mut_ptr()),
                1
            );
            assert_eq!(out11[0], 0x25);
            assert_eq!(renhdrum_trigger_director_tick_xbox(d, 1, 80, &mut lv), 0);

            // Hold R2 with full steer + accel -> drift feedback and Xbox impulse level.
            renhdrum_trigger_director_pull(d, 1, 1.0, 120);
            renhdrum_trigger_director_racing(d, 1.0, 1, true, 120);
            assert_eq!(
                renhdrum_trigger_director_tick(d, 1, 120, out11.as_mut_ptr()),
                1
            );
            assert_eq!(out11[0], 0x21);
            assert_eq!(renhdrum_trigger_director_tick_xbox(d, 1, 120, &mut lv), 1);
            assert_eq!(lv, 25 * 655);
            assert_eq!(renhdrum_trigger_director_tick_xbox(d, 1, 130, &mut lv), 0);

            // Leaving race releases DualSense immediately and resets Xbox to 0.
            renhdrum_trigger_director_racing(d, 1.0, 1, false, 135);
            assert_eq!(
                renhdrum_trigger_director_tick(d, 1, 135, out11.as_mut_ptr()),
                1
            );
            assert_eq!(out11, [0x05, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
            assert_eq!(renhdrum_trigger_director_tick_xbox(d, 1, 135, &mut lv), 1);
            assert_eq!(lv, 0);

            renhdrum_trigger_director_destroy(d);
        }
    }

    #[test]
    fn test_trigger_director_racing_charge_ffi() {
        unsafe {
            // Null pointer is a safe no-op.
            renhdrum_trigger_director_racing_charge(std::ptr::null_mut(), 1);

            let decode = |b: &[u8; 11]| {
                let flags = u32::from_le_bytes([b[3], b[4], b[5], b[6]]);
                let amp = (((flags >> 27) & 7) + 1) as u8;
                (b[0], amp, b[9])
            };
            let run =
                |d: *mut RenHdcTriggerDirector, t: &mut u32, ms: u32, pull: f32, in_race: bool| {
                    let mut out11 = [0u8; 11];
                    let mut ds5 = Vec::new();
                    let mut xboxes = Vec::new();
                    for _ in 0..(ms / 5).max(1) {
                        *t += 5;
                        renhdrum_trigger_director_pull(d, 1, pull, *t);
                        renhdrum_trigger_director_racing(d, 0.2, 1, in_race, *t);
                        if renhdrum_trigger_director_tick(d, 1, *t, out11.as_mut_ptr()) == 1 {
                            ds5.push((*t, decode(&out11)));
                        }
                        let mut lv = 0u16;
                        if renhdrum_trigger_director_tick_xbox(d, 1, *t, &mut lv) == 1 {
                            xboxes.push((*t, lv));
                        }
                    }
                    (ds5, xboxes)
                };

            let a = renhdrum_trigger_director_create();
            let b = renhdrum_trigger_director_create();
            renhdrum_trigger_director_item(a, 1, crate::dualsense::trigger_director::ITEM_KART);
            renhdrum_trigger_director_item(b, 1, crate::dualsense::trigger_director::ITEM_KART);

            // Game-reported mode on `a` does not affect timer mode on `b`.
            let (mut ta, mut tb) = (0u32, 0u32);
            renhdrum_trigger_director_racing_charge(a, 0);
            run(a, &mut ta, 200, 0.0, true);
            run(b, &mut tb, 200, 0.0, true);
            let (ds5_a, _) = run(a, &mut ta, 9_000, 1.0, true);
            let (ds5_b, _) = run(b, &mut tb, 9_000, 1.0, true);
            assert_eq!(ds5_a.last().map(|x| (x.1 .0, x.1 .1)), Some((0x21, 1)));
            assert_eq!(ds5_b.last().map(|x| (x.1 .0, x.1 .1)), Some((0x21, 4)));

            // Tiers 1..=3 emit one 40 Hz Vibration jolt (4 / 6 / 8) then return to Feedback 1; Xbox pulses match.
            let mut jolts = Vec::new();
            let mut x_all = Vec::new();
            for tier in 1..=3 {
                renhdrum_trigger_director_racing_charge(a, tier);
                let (ds5, xs) = run(a, &mut ta, 500, 1.0, true);
                for &(_, pkt) in &ds5 {
                    if pkt.0 == 0x26 {
                        jolts.push(pkt);
                    } else {
                        assert_eq!((pkt.0, pkt.1), (0x21, 1));
                    }
                }
                x_all.extend(xs.into_iter().map(|x| x.1));
            }
            assert_eq!(jolts, vec![(0x26, 4, 40), (0x26, 6, 40), (0x26, 8, 40)]);
            assert_eq!(x_all, vec![20 * 655, 0, 32 * 655, 0, 45 * 655, 0]);

            // Leaving race resets tier to 0 while keeping game-reported mode; clamp 9 -> 8; negative restores timer.
            run(a, &mut ta, 100, 1.0, false);
            run(a, &mut ta, 200, 0.0, true);
            let (ds5_a, _) = run(a, &mut ta, 6_000, 1.0, true);
            assert_eq!(ds5_a.last().map(|x| (x.1 .0, x.1 .1)), Some((0x21, 1)));
            assert!(ds5_a.iter().all(|x| x.1 .0 != 0x26));

            renhdrum_trigger_director_racing_charge(a, 9);
            let (ds5_a, _) = run(a, &mut ta, 300, 1.0, true);
            assert!(ds5_a.iter().any(|x| x.1 == (0x26, 8, 40)));

            renhdrum_trigger_director_racing_charge(a, -5);
            run(a, &mut ta, 200, 0.0, true);
            let (ds5_a, _) = run(a, &mut ta, 9_000, 1.0, true);
            assert_eq!(ds5_a.last().map(|x| (x.1 .0, x.1 .1)), Some((0x21, 4)));

            renhdrum_trigger_director_destroy(a);
            renhdrum_trigger_director_destroy(b);
        }
    }

    #[test]
    fn test_trigger_director_racing_impact_ffi() {
        unsafe {
            // Null pointer is a safe no-op.
            renhdrum_trigger_director_racing_impact(std::ptr::null_mut(), 1);

            let run = |d: *mut RenHdcTriggerDirector,
                       t: &mut u32,
                       ms: u32,
                       rumble: f32,
                       in_race: bool| {
                let mut out11 = [0u8; 11];
                let mut jolts = [0usize; 2];
                for _ in 0..(ms / 5).max(1) {
                    *t += 5;
                    renhdrum_trigger_director_pull(d, 0, 1.0, *t);
                    renhdrum_trigger_director_pull(d, 1, 1.0, *t);
                    renhdrum_trigger_director_game_rumble(d, rumble, *t);
                    renhdrum_trigger_director_racing(d, 0.5, 1, in_race, *t);
                    for side in 0..2u8 {
                        if renhdrum_trigger_director_tick(d, side, *t, out11.as_mut_ptr()) == 1
                            && out11[0] == 0x26
                        {
                            assert_eq!(out11[9], 30);
                            jolts[side as usize] += 1;
                        }
                    }
                }
                jolts
            };

            let d = renhdrum_trigger_director_create();
            renhdrum_trigger_director_item(d, 0, crate::dualsense::trigger_director::ITEM_KART);
            renhdrum_trigger_director_item(d, 1, crate::dualsense::trigger_director::ITEM_KART);
            let mut t = 0u32;

            // Mode 0 suppresses rumble-spike guessing.
            renhdrum_trigger_director_racing_impact(d, 0);
            run(d, &mut t, 200, 0.02, true);
            assert_eq!(run(d, &mut t, 300, 0.8, true), [0, 0]);

            // Positive level jolts both held triggers and enforces 300 ms cooldown.
            renhdrum_trigger_director_racing_impact(d, 1);
            let mut total = run(d, &mut t, 20, 0.0, true);
            for _ in 0..8 {
                renhdrum_trigger_director_racing_impact(d, 1);
                let step = run(d, &mut t, 20, 0.0, true);
                total[0] += step[0];
                total[1] += step[1];
            }
            assert_eq!(total, [1, 1]);

            // Negative restores rumble-spike guessing.
            renhdrum_trigger_director_racing_impact(d, -1);
            run(d, &mut t, 400, 0.02, true);
            assert_eq!(run(d, &mut t, 200, 0.8, true), [1, 1]);

            renhdrum_trigger_director_destroy(d);
        }
    }

    #[test]
    fn test_click_encode_side_sanitizes_bool_bytes() {
        for kind in [0, 1] {
            let make = |flag: u8| RawRenHdClickSide {
                kind,
                res_high_code: 3,
                res_low_code: 4,
                pulse1_code: 5,
                pulse2_code: 6,
                res_high_off: flag,
                res_low_off: flag,
                pulse1_off: flag,
                pulse2_off: flag,
                amp7: 40,
                freq7: 60,
                freq_is_high: flag,
            };
            let mut b1 = [0u8; 4];
            let mut b2 = [0u8; 4];
            let mut b255 = [0u8; 4];
            let r1 = make(1);
            let r2 = make(2);
            let r255 = make(255);
            unsafe {
                assert_eq!(
                    renhdrum_click_encode_side(
                        (&r1 as *const RawRenHdClickSide).cast::<RenHdClickSide>(),
                        b1.as_mut_ptr()
                    ),
                    RENHDRUM_OK
                );
                assert_eq!(
                    renhdrum_click_encode_side(
                        (&r2 as *const RawRenHdClickSide).cast::<RenHdClickSide>(),
                        b2.as_mut_ptr()
                    ),
                    RENHDRUM_OK
                );
                assert_eq!(
                    renhdrum_click_encode_side(
                        (&r255 as *const RawRenHdClickSide).cast::<RenHdClickSide>(),
                        b255.as_mut_ptr()
                    ),
                    RENHDRUM_OK
                );
            }
            assert_eq!(b2, b1, "byte 2 must match byte 1 for kind={kind}");
            assert_eq!(b255, b1, "byte 255 must match byte 1 for kind={kind}");
        }
    }
}
