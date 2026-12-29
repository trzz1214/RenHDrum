//! Controller identification table (VID/PID) and claim-status texts shared by all hosts.

use crate::ffi::{
    ffi_guard, RENHDRUM_ERR_INTERNAL, RENHDRUM_ERR_INVALID_ARG, RENHDRUM_ERR_NULL_PTR, RENHDRUM_OK,
};

pub const FAMILY_NONE: i32 = 0;
pub const FAMILY_SWITCH1: i32 = 1;
pub const FAMILY_SWITCH2: i32 = 2;
pub const FAMILY_DUALSENSE: i32 = 3;
pub const FAMILY_DUALSENSE_EDGE: i32 = 4;
pub const FAMILY_XBOX: i32 = 5;
pub const FAMILY_STEAM: i32 = 6;
pub const FAMILY_FLYDIGI: i32 = 7;

pub const DEVICE_EXPERIMENTAL: u32 = 1;
pub const DEVICE_NO_HD_WRITE: u32 = 2;
pub const DEVICE_COMBINED_JOYCON: u32 = 4;
/// One Joy-Con 2: use the 33-byte `renhdrum_joycon2_*` packet, not the Pro 2 report.
pub const DEVICE_JOYCON2: u32 = 8;

pub const CLAIM_OK: i32 = 0;
pub const CLAIM_UNSUPPORTED_DEVICE: i32 = 1;

/// Actuator types of the supported pads (`RENHDRUM_ACTUATOR_*` in C).
pub const ACTUATOR_NONE: i32 = 0;
/// Switch 1 HD Rumble (linear resonant actuator).
pub const ACTUATOR_LRA_HD: i32 = 1;
/// Switch 2 HD Rumble 2.
pub const ACTUATOR_LRA_HD2: i32 = 2;
/// DualSense voice-coil.
pub const ACTUATOR_VCM: i32 = 3;
/// Xbox / DS4 / X360 eccentric rotating mass.
pub const ACTUATOR_ERM: i32 = 4;
/// Steam 2026 grip LRA.
pub const ACTUATOR_VALVE_LRA: i32 = 5;

/// Capability bitmask of the supported pads (`RENHDRUM_CAP_*` in C).
pub const CAP_USB: u32 = 1 << 0;
pub const CAP_BT: u32 = 1 << 1;
pub const CAP_HD_RUMBLE: u32 = 1 << 2;
pub const CAP_AUDIO_HAPTICS: u32 = 1 << 3;
pub const CAP_ERM_4MOTOR: u32 = 1 << 4;
pub const CAP_ERM_2MOTOR: u32 = 1 << 5;
pub const CAP_ADAPTIVE_TRIGGERS: u32 = 1 << 6;
pub const CAP_SPEAKER: u32 = 1 << 7;
pub const CAP_EXPERIMENTAL: u32 = 1 << 8;
pub const CAP_HW_VERIFIED: u32 = 1 << 9;

/// Size of `RenHdcDeviceInfo` in C (four 32-bit fields).
const INFO_SIZE: u32 = 16;

#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct RenHdcDeviceInfo {
    pub struct_size: u32,
    pub family: i32,
    pub flags: u32,
    pub steam_grip_format: i32,
}

/// (vid, pid or None = any pid of that vid, family, flags, steam format)
type Row = (u16, Option<u16>, i32, u32, i32);
const TABLE: &[Row] = &[
    (0x057E, Some(0x2006), FAMILY_SWITCH1, 0, 0),
    (0x057E, Some(0x2007), FAMILY_SWITCH1, 0, 0),
    (0x057E, Some(0x2009), FAMILY_SWITCH1, 0, 0),
    (
        0x057E,
        Some(0x2008),
        FAMILY_SWITCH1,
        DEVICE_COMBINED_JOYCON,
        0,
    ),
    (0x057E, Some(0x2069), FAMILY_SWITCH2, DEVICE_EXPERIMENTAL, 0),
    (0x057E, Some(0x2073), FAMILY_NONE, DEVICE_NO_HD_WRITE, 0),
    (
        0x057E,
        Some(0x2066),
        FAMILY_SWITCH2,
        DEVICE_EXPERIMENTAL | DEVICE_JOYCON2,
        0,
    ),
    (
        0x057E,
        Some(0x2067),
        FAMILY_SWITCH2,
        DEVICE_EXPERIMENTAL | DEVICE_JOYCON2,
        0,
    ),
    (0x054C, Some(0x0CE6), FAMILY_DUALSENSE, 0, 0),
    (0x054C, Some(0x0DF2), FAMILY_DUALSENSE_EDGE, 0, 0),
    // Same rule as the recomp bridge: any Microsoft device.
    (0x045E, None, FAMILY_XBOX, 0, 0),
    (0x28DE, Some(0x1205), FAMILY_STEAM, DEVICE_EXPERIMENTAL, 0),
    (0x28DE, Some(0x1302), FAMILY_STEAM, DEVICE_EXPERIMENTAL, 8),
    (0x28DE, Some(0x1303), FAMILY_STEAM, DEVICE_EXPERIMENTAL, 9),
    (0x28DE, Some(0x1304), FAMILY_STEAM, DEVICE_EXPERIMENTAL, 9),
    // Apex 5 series, cable and 2.4 GHz receiver.
    (0x37D7, Some(0x2501), FAMILY_FLYDIGI, DEVICE_EXPERIMENTAL, 0),
];

pub fn classify(vid: u16, pid: u16) -> (i32, u32, i32) {
    TABLE
        .iter()
        .find(|r| r.0 == vid && r.1.is_none_or(|p| p == pid))
        .map_or((FAMILY_NONE, 0, 0), |r| (r.2, r.3, r.4))
}

/// # Safety
/// `out` must be NULL or point to a `RenHdcDeviceInfo` with `struct_size` set by the caller.
#[no_mangle]
pub unsafe extern "C" fn renhdrum_device_classify(
    vid: u16,
    pid: u16,
    out: *mut RenHdcDeviceInfo,
) -> i32 {
    ffi_guard(RENHDRUM_ERR_INTERNAL, || {
        if out.is_null() {
            return RENHDRUM_ERR_NULL_PTR;
        }
        if (*out).struct_size < INFO_SIZE {
            return RENHDRUM_ERR_INVALID_ARG;
        }
        let (family, flags, fmt) = classify(vid, pid);
        (*out).family = family;
        (*out).flags = flags;
        (*out).steam_grip_format = fmt;
        if family == FAMILY_NONE {
            CLAIM_UNSUPPORTED_DEVICE
        } else {
            RENHDRUM_OK
        }
    })
}

pub fn claim_text(code: i32) -> &'static str {
    match code {
        0 => "OK.\0",
        1 => "This controller is not supported by RenHDrum.\0",
        2 => "Close Steam / DS4Windows or turn off Steam Input for this controller.\0",
        3 => "The controller refused the raw rumble packet; reconnect it and try again.\0",
        4 | 5 => "Set the DualSense speaker device to 4 channels, 48 kHz in Windows Sound settings.\0",
        6 => "Close Steam, then install WinUSB on interface MI_01 only (never interface 0).\0",
        7 => "renhdrum.dll is a different major version than this host expects; update it.\0",
        8 => "This controller has no HD Rumble motor; HD Rumble is disabled to keep it from powering off.\0",
        _ => "Unknown status.\0",
    }
}

/// Static NUL-terminated English text, never NULL.
#[no_mangle]
pub extern "C" fn renhdrum_claim_status_text(code: i32) -> *const std::os::raw::c_char {
    ffi_guard(c"Unknown status.".as_ptr(), || {
        claim_text(code).as_ptr().cast()
    })
}

/// One row of the supported-device table (`RenHdcSupportedDevice` in C).
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct RenHdcSupportedDevice {
    pub vid: u16,
    /// 0 = any PID for this VID (e.g. Microsoft Xbox 0x045E).
    pub pid: u16,
    /// One of the `FAMILY_*` constants.
    pub family: i32,
    /// One of the `ACTUATOR_*` constants.
    pub actuator: i32,
    /// Bitmask of the `CAP_*` constants.
    pub capabilities: u32,
    /// Static NUL-terminated English name.
    pub name: *const std::os::raw::c_char,
}

// Only ever points at 'static NUL-terminated literals.
unsafe impl Sync for RenHdcSupportedDevice {}

macro_rules! dev_name {
    ($s:expr) => {
        concat!($s, "\0").as_ptr() as *const std::os::raw::c_char
    };
}

/// Every pad the core drives: same set as `classify` accepts, minus the row it
/// refuses (`FAMILY_NONE`: 057E:2073 GameCube), plus DualShock 4
/// v1/v2 (kept `FAMILY_NONE` in `classify()` until DS4 gets its own family constant).
/// Static, never freed.
static SUPPORTED_DEVICES: &[RenHdcSupportedDevice] = &[
    RenHdcSupportedDevice {
        vid: 0x057E,
        pid: 0x2009,
        family: FAMILY_SWITCH1,
        actuator: ACTUATOR_LRA_HD,
        capabilities: CAP_USB | CAP_BT | CAP_HD_RUMBLE | CAP_HW_VERIFIED,
        name: dev_name!("Nintendo Switch Pro Controller"),
    },
    RenHdcSupportedDevice {
        vid: 0x057E,
        pid: 0x2006,
        family: FAMILY_SWITCH1,
        actuator: ACTUATOR_LRA_HD,
        capabilities: CAP_BT | CAP_HD_RUMBLE,
        name: dev_name!("Nintendo Switch Joy-Con (L)"),
    },
    RenHdcSupportedDevice {
        vid: 0x057E,
        pid: 0x2007,
        family: FAMILY_SWITCH1,
        actuator: ACTUATOR_LRA_HD,
        capabilities: CAP_BT | CAP_HD_RUMBLE,
        name: dev_name!("Nintendo Switch Joy-Con (R)"),
    },
    RenHdcSupportedDevice {
        vid: 0x057E,
        pid: 0x2008,
        family: FAMILY_SWITCH1,
        actuator: ACTUATOR_LRA_HD,
        capabilities: CAP_BT | CAP_HD_RUMBLE,
        name: dev_name!("Nintendo Switch Joy-Con Pair (Combined)"),
    },
    RenHdcSupportedDevice {
        vid: 0x057E,
        pid: 0x2069,
        family: FAMILY_SWITCH2,
        actuator: ACTUATOR_LRA_HD2,
        capabilities: CAP_USB | CAP_BT | CAP_HD_RUMBLE | CAP_EXPERIMENTAL,
        name: dev_name!("Nintendo Switch 2 Pro Controller"),
    },
    RenHdcSupportedDevice {
        vid: 0x057E,
        pid: 0x2066,
        family: FAMILY_SWITCH2,
        actuator: ACTUATOR_LRA_HD2,
        capabilities: CAP_BT | CAP_HD_RUMBLE | CAP_EXPERIMENTAL,
        name: dev_name!("Nintendo Joy-Con 2 (R)"),
    },
    RenHdcSupportedDevice {
        vid: 0x057E,
        pid: 0x2067,
        family: FAMILY_SWITCH2,
        actuator: ACTUATOR_LRA_HD2,
        capabilities: CAP_BT | CAP_HD_RUMBLE | CAP_EXPERIMENTAL,
        name: dev_name!("Nintendo Joy-Con 2 (L)"),
    },
    RenHdcSupportedDevice {
        vid: 0x054C,
        pid: 0x0CE6,
        family: FAMILY_DUALSENSE,
        actuator: ACTUATOR_VCM,
        capabilities: CAP_USB
            | CAP_BT
            | CAP_AUDIO_HAPTICS
            | CAP_ADAPTIVE_TRIGGERS
            | CAP_SPEAKER
            | CAP_HW_VERIFIED,
        name: dev_name!("Sony DualSense"),
    },
    RenHdcSupportedDevice {
        vid: 0x054C,
        pid: 0x0DF2,
        family: FAMILY_DUALSENSE_EDGE,
        actuator: ACTUATOR_VCM,
        capabilities: CAP_USB | CAP_BT | CAP_AUDIO_HAPTICS | CAP_ADAPTIVE_TRIGGERS | CAP_SPEAKER,
        name: dev_name!("Sony DualSense Edge"),
    },
    RenHdcSupportedDevice {
        vid: 0x045E,
        pid: 0x028E,
        family: FAMILY_XBOX,
        actuator: ACTUATOR_ERM,
        capabilities: CAP_USB | CAP_ERM_2MOTOR,
        name: dev_name!("Xbox 360 Controller (ERM)"),
    },
    RenHdcSupportedDevice {
        vid: 0x045E,
        pid: 0x028F,
        family: FAMILY_XBOX,
        actuator: ACTUATOR_ERM,
        capabilities: CAP_USB | CAP_ERM_2MOTOR,
        name: dev_name!("Xbox 360 Wireless Controller (Play & Charge, ERM)"),
    },
    RenHdcSupportedDevice {
        vid: 0x045E,
        pid: 0x0291,
        family: FAMILY_XBOX,
        actuator: ACTUATOR_ERM,
        capabilities: CAP_USB | CAP_ERM_2MOTOR,
        name: dev_name!("Xbox 360 Wireless Receiver (ERM)"),
    },
    RenHdcSupportedDevice {
        vid: 0x045E,
        pid: 0x02A0,
        family: FAMILY_XBOX,
        actuator: ACTUATOR_ERM,
        capabilities: CAP_USB | CAP_ERM_2MOTOR,
        name: dev_name!("Xbox 360 Controller (02A0, ERM)"),
    },
    RenHdcSupportedDevice {
        vid: 0x045E,
        pid: 0x02A1,
        family: FAMILY_XBOX,
        actuator: ACTUATOR_ERM,
        capabilities: CAP_USB | CAP_ERM_2MOTOR,
        name: dev_name!("Xbox 360 Wireless Controller (Receiver, ERM)"),
    },
    RenHdcSupportedDevice {
        vid: 0x045E,
        pid: 0x02A9,
        family: FAMILY_XBOX,
        actuator: ACTUATOR_ERM,
        capabilities: CAP_USB | CAP_ERM_2MOTOR,
        name: dev_name!("Xbox 360 Wireless Receiver (02A9, ERM)"),
    },
    RenHdcSupportedDevice {
        vid: 0x045E,
        pid: 0x0719,
        family: FAMILY_XBOX,
        actuator: ACTUATOR_ERM,
        capabilities: CAP_USB | CAP_ERM_2MOTOR,
        name: dev_name!("Xbox 360 Wireless Receiver for Windows (ERM)"),
    },
    RenHdcSupportedDevice {
        vid: 0x045E,
        pid: 0x02D1,
        family: FAMILY_XBOX,
        actuator: ACTUATOR_ERM,
        capabilities: CAP_USB | CAP_ERM_4MOTOR,
        name: dev_name!("Xbox One Controller (original, ERM)"),
    },
    RenHdcSupportedDevice {
        vid: 0x045E,
        pid: 0x02EA,
        family: FAMILY_XBOX,
        actuator: ACTUATOR_ERM,
        capabilities: CAP_USB | CAP_ERM_4MOTOR | CAP_HW_VERIFIED,
        name: dev_name!("Xbox One S Controller (1708, USB, ERM)"),
    },
    RenHdcSupportedDevice {
        vid: 0x045E,
        pid: 0x0B20,
        family: FAMILY_XBOX,
        actuator: ACTUATOR_ERM,
        capabilities: CAP_BT | CAP_ERM_4MOTOR | CAP_HW_VERIFIED,
        name: dev_name!("Xbox One S Controller (1708, Bluetooth, ERM)"),
    },
    RenHdcSupportedDevice {
        vid: 0x054C,
        pid: 0x05C4,
        family: FAMILY_NONE,
        actuator: ACTUATOR_ERM,
        capabilities: CAP_USB | CAP_BT | CAP_ERM_2MOTOR,
        name: dev_name!("Sony DualShock 4 (v1, ERM)"),
    },
    RenHdcSupportedDevice {
        vid: 0x054C,
        pid: 0x09CC,
        family: FAMILY_NONE,
        actuator: ACTUATOR_ERM,
        capabilities: CAP_USB | CAP_BT | CAP_ERM_2MOTOR,
        name: dev_name!("Sony DualShock 4 (v2, ERM)"),
    },
    RenHdcSupportedDevice {
        vid: 0x045E,
        pid: 0x0000, // any PID for this VID
        family: FAMILY_XBOX,
        actuator: ACTUATOR_ERM,
        capabilities: CAP_USB | CAP_BT | CAP_ERM_4MOTOR,
        name: dev_name!("Xbox One / Series Controller (ERM)"),
    },
    RenHdcSupportedDevice {
        vid: 0x28DE,
        pid: 0x1205,
        family: FAMILY_STEAM,
        actuator: ACTUATOR_VALVE_LRA,
        capabilities: CAP_USB | CAP_EXPERIMENTAL,
        name: dev_name!("Steam Deck (trackpad tones)"),
    },
    RenHdcSupportedDevice {
        vid: 0x28DE,
        pid: 0x1302,
        family: FAMILY_STEAM,
        actuator: ACTUATOR_VALVE_LRA,
        capabilities: CAP_USB | CAP_AUDIO_HAPTICS | CAP_EXPERIMENTAL,
        name: dev_name!("Steam Controller 2026 (USB)"),
    },
    RenHdcSupportedDevice {
        vid: 0x28DE,
        pid: 0x1303,
        family: FAMILY_STEAM,
        actuator: ACTUATOR_VALVE_LRA,
        capabilities: CAP_BT | CAP_AUDIO_HAPTICS | CAP_EXPERIMENTAL,
        name: dev_name!("Steam Controller 2026 (Bluetooth)"),
    },
    RenHdcSupportedDevice {
        vid: 0x28DE,
        pid: 0x1304,
        family: FAMILY_STEAM,
        actuator: ACTUATOR_VALVE_LRA,
        capabilities: CAP_USB | CAP_AUDIO_HAPTICS | CAP_EXPERIMENTAL,
        name: dev_name!("Steam Controller 2026 (Wireless Dongle)"),
    },
    RenHdcSupportedDevice {
        vid: 0x37D7,
        pid: 0x2501,
        family: FAMILY_FLYDIGI,
        actuator: ACTUATOR_ERM,
        capabilities: CAP_USB | CAP_ERM_2MOTOR | CAP_ADAPTIVE_TRIGGERS | CAP_EXPERIMENTAL,
        name: dev_name!("Flydigi Apex 5"),
    },
];

/// Static table of every supported pad, same stride-table shape as the options
/// table. `out_count` / `out_stride` are optional (NULL is a no-op); the
/// returned pointer is never NULL and stays valid for the life of the process.
///
/// # Safety
/// `out_count` and `out_stride` must be NULL or point to valid `i32`s.
#[no_mangle]
pub unsafe extern "C" fn renhdrum_supported_devices(
    out_count: *mut i32,
    out_stride: *mut i32,
) -> *const RenHdcSupportedDevice {
    ffi_guard(std::ptr::null(), || {
        if !out_count.is_null() {
            *out_count = SUPPORTED_DEVICES.len() as i32;
        }
        if !out_stride.is_null() {
            *out_stride = std::mem::size_of::<RenHdcSupportedDevice>() as i32;
        }
        SUPPORTED_DEVICES.as_ptr()
    })
}

/// `CAP_*` bitmask for `(vid, pid)`; 0 when the pad is not in the supported
/// table (e.g. 057E:2073 GameCube). A row with `pid == 0` matches any PID of
/// its VID (Microsoft Xbox).
#[no_mangle]
pub extern "C" fn renhdrum_device_capabilities(vid: u16, pid: u16) -> u32 {
    ffi_guard(0, || {
        SUPPORTED_DEVICES
            .iter()
            .find(|d| d.vid == vid && (d.pid == 0 || d.pid == pid))
            .map_or(0, |d| d.capabilities)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::CStr;

    fn info() -> RenHdcDeviceInfo {
        RenHdcDeviceInfo {
            struct_size: INFO_SIZE,
            family: -1,
            flags: 0,
            steam_grip_format: 0,
        }
    }

    #[test]
    fn size_matches_c() {
        assert_eq!(std::mem::size_of::<RenHdcDeviceInfo>() as u32, INFO_SIZE);
    }

    #[test]
    fn gamecube_pad_never_gets_hd() {
        let mut i = info();
        let r = unsafe { renhdrum_device_classify(0x057E, 0x2073, &mut i) };
        assert_eq!(r, CLAIM_UNSUPPORTED_DEVICE);
        assert_eq!(i.family, FAMILY_NONE);
        assert_ne!(i.flags & DEVICE_NO_HD_WRITE, 0);
    }

    #[test]
    fn known_devices() {
        let mut i = info();
        assert_eq!(
            unsafe { renhdrum_device_classify(0x057E, 0x2008, &mut i) },
            RENHDRUM_OK
        );
        assert_eq!(
            (i.family, i.flags),
            (FAMILY_SWITCH1, DEVICE_COMBINED_JOYCON)
        );
        unsafe { renhdrum_device_classify(0x057E, 0x2069, &mut i) };
        assert_eq!((i.family, i.flags), (FAMILY_SWITCH2, DEVICE_EXPERIMENTAL));
        unsafe { renhdrum_device_classify(0x054C, 0x0DF2, &mut i) };
        assert_eq!(i.family, FAMILY_DUALSENSE_EDGE);
        unsafe { renhdrum_device_classify(0x045E, 0x0B13, &mut i) };
        assert_eq!(i.family, FAMILY_XBOX);
        unsafe { renhdrum_device_classify(0x28DE, 0x1302, &mut i) };
        assert_eq!((i.family, i.steam_grip_format), (FAMILY_STEAM, 8));
        unsafe { renhdrum_device_classify(0x28DE, 0x1304, &mut i) };
        assert_eq!(i.steam_grip_format, 9);
        unsafe { renhdrum_device_classify(0x37D7, 0x2501, &mut i) };
        assert_eq!((i.family, i.flags), (FAMILY_FLYDIGI, DEVICE_EXPERIMENTAL));
        unsafe { renhdrum_device_classify(0x37D7, 0x2401, &mut i) };
        assert_eq!(i.family, FAMILY_NONE, "Vader 5 uses other reports");
        unsafe { renhdrum_device_classify(0x057E, 0x2066, &mut i) };
        assert_eq!(
            (i.family, i.flags),
            (FAMILY_SWITCH2, DEVICE_EXPERIMENTAL | DEVICE_JOYCON2)
        );
    }

    #[test]
    fn unknown_and_bad_args() {
        let mut i = info();
        assert_eq!(
            unsafe { renhdrum_device_classify(0x1234, 0x5678, &mut i) },
            CLAIM_UNSUPPORTED_DEVICE
        );
        assert_eq!(i.family, FAMILY_NONE);
        assert_eq!(
            unsafe { renhdrum_device_classify(0x057E, 0x2009, std::ptr::null_mut()) },
            RENHDRUM_ERR_NULL_PTR
        );
        let mut small = RenHdcDeviceInfo {
            struct_size: 8,
            family: 77,
            flags: 77,
            steam_grip_format: 77,
        };
        assert_eq!(
            unsafe { renhdrum_device_classify(0x057E, 0x2009, &mut small) },
            RENHDRUM_ERR_INVALID_ARG
        );
        assert_eq!((small.family, small.flags), (77, 77));
    }

    #[test]
    fn all_codes_have_text() {
        for c in [-1, 0, 1, 2, 3, 4, 5, 6, 7, 8, 99] {
            let p = renhdrum_claim_status_text(c);
            assert!(!p.is_null());
            let s = unsafe { CStr::from_ptr(p) }.to_str().unwrap();
            assert!(!s.is_empty());
        }
        assert_eq!(
            unsafe { CStr::from_ptr(renhdrum_claim_status_text(99)) }
                .to_str()
                .unwrap(),
            "Unknown status."
        );
    }

    #[test]
    fn supported_devices_match_classify_table() {
        assert!(!SUPPORTED_DEVICES.is_empty());
        for d in SUPPORTED_DEVICES {
            assert!(!d.name.is_null());
            let name = unsafe { CStr::from_ptr(d.name) }.to_str().unwrap();
            assert!(!name.is_empty());
            let (family, flags, _) = classify(d.vid, if d.pid == 0 { 0x0B13 } else { d.pid });
            // DS4 rows (054C:05C4, 054C:09CC) are listed in SUPPORTED_DEVICES only and
            // intentionally keep FAMILY_NONE in classify() until a DS4 family is added.
            let is_ds4 = d.vid == 0x054C && matches!(d.pid, 0x05C4 | 0x09CC);
            if !is_ds4 {
                assert_eq!(
                    family, d.family,
                    "{:04X}:{:04X} family mismatch",
                    d.vid, d.pid
                );
            }
            assert_eq!(
                flags & DEVICE_EXPERIMENTAL != 0,
                d.capabilities & CAP_EXPERIMENTAL != 0,
                "{:04X}:{:04X} experimental flag mismatch",
                d.vid,
                d.pid
            );
        }
    }

    #[test]
    fn supported_devices_stride_table_api() {
        let p = unsafe { renhdrum_supported_devices(std::ptr::null_mut(), std::ptr::null_mut()) };
        assert!(!p.is_null());
        let mut count = 0;
        let mut stride = 0;
        let p2 = unsafe { renhdrum_supported_devices(&mut count, &mut stride) };
        assert!(!p2.is_null());
        assert_eq!(count as usize, SUPPORTED_DEVICES.len());
        assert_eq!(
            stride as usize,
            std::mem::size_of::<RenHdcSupportedDevice>()
        );
        assert_eq!(p, p2);
    }

    #[test]
    fn device_capabilities_lookup() {
        assert_eq!(renhdrum_device_capabilities(0x057E, 0x2073), 0);
        assert_ne!(
            renhdrum_device_capabilities(0x045E, 0x0B13) & CAP_ERM_4MOTOR,
            0
        );
        let ds = renhdrum_device_capabilities(0x054C, 0x0CE6);
        assert_ne!(ds & CAP_AUDIO_HAPTICS, 0);
        assert_ne!(ds & CAP_SPEAKER, 0);
        assert_ne!(ds & CAP_ADAPTIVE_TRIGGERS, 0);
    }

    #[test]
    fn xbox_360_capabilities_are_usb_2motor_only() {
        for pid in [0x028Eu16, 0x028F, 0x0291, 0x02A0, 0x02A1, 0x02A9, 0x0719] {
            let caps = renhdrum_device_capabilities(0x045E, pid);
            assert_eq!(caps, CAP_USB | CAP_ERM_2MOTOR, "045E:{pid:04X}");
        }
    }

    #[test]
    fn xbox_hw_verified_is_only_on_model_1708_not_wildcard() {
        assert_eq!(
            renhdrum_device_capabilities(0x045E, 0x02EA),
            CAP_USB | CAP_ERM_4MOTOR | CAP_HW_VERIFIED
        );
        assert_eq!(
            renhdrum_device_capabilities(0x045E, 0x0B20),
            CAP_BT | CAP_ERM_4MOTOR | CAP_HW_VERIFIED
        );
        let wildcard = renhdrum_device_capabilities(0x045E, 0x0B13);
        assert_eq!(wildcard, CAP_USB | CAP_BT | CAP_ERM_4MOTOR);
        assert_eq!(wildcard & CAP_HW_VERIFIED, 0);
    }

    #[test]
    fn ds4_capabilities_are_usb_bt_2motor_and_classify_none() {
        for pid in [0x05C4, 0x09CC] {
            let caps = renhdrum_device_capabilities(0x054C, pid);
            assert_eq!(caps, CAP_USB | CAP_BT | CAP_ERM_2MOTOR);
            let (family, _, _) = classify(0x054C, pid);
            assert_eq!(family, FAMILY_NONE);
        }
    }

    #[test]
    fn early_xbox_one_has_no_bt_cap() {
        let orig = renhdrum_device_capabilities(0x045E, 0x02D1);
        assert_eq!(orig, CAP_USB | CAP_ERM_4MOTOR);
        assert_eq!(orig & CAP_BT, 0);
        let newer = renhdrum_device_capabilities(0x045E, 0x0B13);
        assert_ne!(newer & CAP_BT, 0);
        assert_ne!(newer & CAP_ERM_4MOTOR, 0);
    }
}
