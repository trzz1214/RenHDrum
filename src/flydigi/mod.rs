//! Flydigi Apex 5 series: HID output reports for the two grip motors and the force triggers.
//!
//! The grips are rotary (ERM) motors, so the host drives them with the two-motor Xbox mapper
//! (`renhdrum_xbox_rumble_create_motors`) and packs the result here. The triggers take the 11-byte
//! DualSense effects every trigger engine of this crate already makes, translated to Flydigi's
//! force-trigger command. Protocol facts: OpenFlydigi `PROTOCOL.md` (CC0-1.0) and SDL's Flydigi
//! driver; no code copied. Measurements: wired Apex 5 (device type 134), firmware 7.0.4.5.
#![allow(clippy::missing_safety_doc)]

use crate::dualsense::DualSenseTriggerEffect as Ds;
use crate::ffi::{ffi_guard, RENHDRUM_ERR_DECODE_FAILED, RENHDRUM_ERR_INVALID_ARG};
use crate::ffi::{RENHDRUM_ERR_NULL_PTR, RENHDRUM_OK};

pub const FLYDIGI_VID: u16 = 0x37D7;
pub const FLYDIGI_PID_APEX5: u16 = 0x2501;
pub const FLYDIGI_REPORT_SIZE: usize = 32;

const OUTPUT_REPORT_ID: u8 = 0x03;
const INPUT_REPORT_ID: u8 = 0x04;
const MAGIC: [u8; 2] = [0x5A, 0xA5];
const CMD_INFO: u8 = 0x01;
const CMD_RUMBLE: u8 = 0x12;
const CMD_FORCE_TRIGGER: u8 = 0x51;

/// Force-trigger modes (names as in Flydigi's SDK).
const MODE_NORMAL: u8 = 0;
/// Constant resistance from a position on.
const MODE_RACE: u8 = 1;
/// Vibration from a position on.
const MODE_SNIPER: u8 = 2;
/// Resistance that breaks through at a second position.
const MODE_RECOIL: u8 = 3;

/// Trigger positions run 0..=192 over the full pull.
const TRAVEL_MAX: u32 = 192;

fn report(cmd: u8, len: u8, payload: &[u8]) -> [u8; FLYDIGI_REPORT_SIZE] {
    let mut out = [0; FLYDIGI_REPORT_SIZE];
    out[..5].copy_from_slice(&[OUTPUT_REPORT_ID, MAGIC[0], MAGIC[1], cmd, len]);
    out[5..5 + payload.len()].copy_from_slice(payload);
    out
}

/// Grip motors from the mapper's `[left grip, right grip, ..]`. The pad has no trigger motors behind
/// this command (level 255 there moves nothing), so the two trigger values are dropped.
pub fn rumble_report(motors: &[u16; 4]) -> [u8; FLYDIGI_REPORT_SIZE] {
    let level = |v: u16| ((u32::from(v) + 128) / 257) as u8;
    report(CMD_RUMBLE, 6, &[level(motors[0]), level(motors[1]), 0, 0])
}

fn travel(zone: u32) -> u8 {
    (zone.min(Ds::ZONES as u32) * TRAVEL_MAX / Ds::ZONES as u32) as u8
}

/// DualSense strength 1..=8 to 31..=255.
fn force(strength: u32) -> u8 {
    (strength.clamp(1, 8) * 255 / 8) as u8
}

/// First active zone and mean strength (1..=8) of a zone-packed effect, `None` if no zone is active.
fn zones(e: &[u8; Ds::SIZE]) -> Option<(u32, u32)> {
    let active = u32::from(u16::from_le_bytes([e[1], e[2]])) & 0x3FF;
    if active == 0 {
        return None;
    }
    let values = u32::from_le_bytes([e[3], e[4], e[5], e[6]]);
    let sum: u32 = (0..Ds::ZONES as u32)
        .filter(|z| active & (1 << z) != 0)
        .map(|z| ((values >> (3 * z)) & 7) + 1)
        .sum();
    let n = active.count_ones();
    Some((active.trailing_zeros(), (sum + n / 2) / n))
}

/// One force-trigger command for one trigger. `None`: an effect mode this crate never makes; send
/// nothing, so the trigger keeps its current effect.
// ponytail: the pad has one resistance per effect, so a slope (bow, brake) becomes its mean; follow
// the slope by resending with the pull depth if the flat feel is not good enough.
pub fn trigger_report(is_right: bool, e: &[u8; Ds::SIZE]) -> Option<[u8; FLYDIGI_REPORT_SIZE]> {
    let normal = [MODE_NORMAL, 0, 0, 0, 0];
    let p = match e[0] {
        0 | Ds::MODE_OFF => normal,
        Ds::MODE_FEEDBACK => zones(e).map_or(normal, |(start, strength)| {
            [MODE_RACE, travel(start), force(strength), 0, 0]
        }),
        Ds::MODE_VIBRATION if e[9] > 0 => zones(e).map_or(normal, |(start, strength)| {
            [MODE_SNIPER, travel(start), 1, force(strength), e[9]]
        }),
        Ds::MODE_VIBRATION => normal,
        Ds::MODE_WEAPON => {
            let z = u32::from(u16::from_le_bytes([e[1], e[2]])) & 0x3FF;
            if z == 0 {
                normal
            } else {
                let strength = u32::from(e[3] & 7) + 1;
                [
                    MODE_RECOIL,
                    travel(z.trailing_zeros()),
                    travel(z.ilog2()),
                    force(strength),
                    0,
                ]
            }
        }
        _ => return None,
    };
    // Apply flag, side (1 left, 2 right; "both" is acknowledged but ignored), mode and parameters.
    let side = 1 + u8::from(is_right);
    Some(report(
        CMD_FORCE_TRIGGER,
        10,
        &[1, side, p[0], p[1], p[2], p[3], p[4]],
    ))
}

/// Device type of an info reply (with its report id), `None` for any other input report.
pub fn info_device_type(reply: &[u8]) -> Option<u8> {
    match reply {
        [INPUT_REPORT_ID, m0, m1, CMD_INFO, 1, _, device_type, ..] if [*m0, *m1] == MAGIC => {
            Some(*device_type)
        }
        _ => None,
    }
}

/// Every Apex 5 edition: K5, EVA and the four later special editions.
pub fn is_apex5(device_type: u8) -> bool {
    matches!(device_type, 128 | 129 | 133..=136)
}

#[no_mangle]
pub unsafe extern "C" fn renhdrum_flydigi_rumble_report(
    motors4: *const u16,
    out_report32: *mut u8,
) -> i32 {
    ffi_guard(RENHDRUM_ERR_INVALID_ARG, || {
        if motors4.is_null() || out_report32.is_null() {
            return RENHDRUM_ERR_NULL_PTR;
        }
        let r = rumble_report(&motors4.cast::<[u16; 4]>().read_unaligned());
        out_report32.cast::<[u8; FLYDIGI_REPORT_SIZE]>().write(r);
        RENHDRUM_OK
    })
}

#[no_mangle]
pub unsafe extern "C" fn renhdrum_flydigi_trigger_report(
    is_right: i32,
    effect11_or_null: *const u8,
    out_report32: *mut u8,
) -> i32 {
    ffi_guard(RENHDRUM_ERR_INVALID_ARG, || {
        if out_report32.is_null() {
            return RENHDRUM_ERR_NULL_PTR;
        }
        let effect = if effect11_or_null.is_null() {
            [0; Ds::SIZE]
        } else {
            effect11_or_null.cast::<[u8; Ds::SIZE]>().read()
        };
        let Some(r) = trigger_report(is_right != 0, &effect) else {
            return RENHDRUM_ERR_INVALID_ARG;
        };
        out_report32.cast::<[u8; FLYDIGI_REPORT_SIZE]>().write(r);
        RENHDRUM_OK
    })
}

#[no_mangle]
pub unsafe extern "C" fn renhdrum_flydigi_info_request(out_report32: *mut u8) -> i32 {
    ffi_guard(RENHDRUM_ERR_INVALID_ARG, || {
        if out_report32.is_null() {
            return RENHDRUM_ERR_NULL_PTR;
        }
        let r = report(CMD_INFO, 2, &[]);
        out_report32.cast::<[u8; FLYDIGI_REPORT_SIZE]>().write(r);
        RENHDRUM_OK
    })
}

#[no_mangle]
pub unsafe extern "C" fn renhdrum_flydigi_is_apex5(reply: *const u8, len: usize) -> i32 {
    ffi_guard(RENHDRUM_ERR_INVALID_ARG, || {
        if reply.is_null() {
            return RENHDRUM_ERR_NULL_PTR;
        }
        let len = len.min(FLYDIGI_REPORT_SIZE);
        match info_device_type(std::slice::from_raw_parts(reply, len)) {
            None => 0,
            Some(t) if is_apex5(t) => 1,
            Some(_) => RENHDRUM_ERR_DECODE_FAILED,
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn head(r: [u8; FLYDIGI_REPORT_SIZE]) -> [u8; 13] {
        assert!(r[13..].iter().all(|&b| b == 0));
        r[..13].try_into().unwrap()
    }

    #[test]
    fn rumble_packs_grips_only() {
        assert_eq!(
            head(rumble_report(&[u16::MAX, 257 * 5, u16::MAX, u16::MAX])),
            [3, 0x5A, 0xA5, 0x12, 6, 255, 5, 0, 0, 0, 0, 0, 0]
        );
        // The mapper's 1/65535 wake-up value is for Windows.Gaming.Input; here it is silence.
        assert_eq!(rumble_report(&[1, 0, 1, 0]), rumble_report(&[0; 4]));
    }

    #[test]
    fn default_grip_floor_still_moves_the_motor() {
        // Level 3 of 255 already spins both grips (measured), so the weakest mapper level must not vanish.
        let floor = (crate::XboxRumbleTuning::default().floor * 65535.0) as u16;
        assert!(rumble_report(&[floor, floor, 0, 0])[5] >= 3);
    }

    #[test]
    fn triggers_translate_each_effect_mode() {
        let t = |right, e: Ds| trigger_report(right, &e.data).map(head).unwrap();
        let p = [3, 0x5A, 0xA5, 0x51, 10, 1];
        let check = |got: [u8; 13], tail: [u8; 7]| {
            assert_eq!((&got[..6], &got[6..]), (&p[..], &tail[..]));
        };
        check(t(false, Ds::off()), [1, 0, 0, 0, 0, 0, 0]);
        check(t(true, Ds::feedback("", 2, 8)), [2, 1, 38, 255, 0, 0, 0]);
        check(t(true, Ds::weapon("", 3, 7, 4)), [2, 3, 57, 134, 127, 0, 0]);
        check(
            t(false, Ds::vibration("", 0, 5, 30)),
            [1, 2, 0, 1, 159, 30, 0],
        );
        // A slope takes its first zone and mean strength.
        let slope = Ds::zone_feedback("", &[0, 0, 1, 2, 3, 4, 5, 6, 7, 8]);
        check(t(false, slope), [1, 1, 38, 159, 0, 0, 0]);
    }

    #[test]
    fn empty_or_unknown_effects() {
        for e in [
            [0; Ds::SIZE],
            Ds::zone_feedback("", &[0; 10]).data,
            Ds::vibration("", 0, 0, 30).data,
            [0x25, 0, 0, 7, 0, 0, 0, 0, 0, 0, 0],
        ] {
            assert_eq!(trigger_report(true, &e).unwrap()[7], MODE_NORMAL);
        }
        for mode in 0..=255u8 {
            let r = trigger_report(false, &[mode; Ds::SIZE]);
            assert_eq!(r.is_some(), [0, 5, 0x21, 0x25, 0x26].contains(&mode));
        }
    }

    #[test]
    fn identifies_a_real_reply() {
        // Wired Apex 5 (device type 134), firmware 7.0.4.5.
        let mut r = [0u8; FLYDIGI_REPORT_SIZE];
        r[..8].copy_from_slice(&[4, 0x5A, 0xA5, 1, 1, 0, 134, 1]);
        let ask = |b: &[u8]| unsafe { renhdrum_flydigi_is_apex5(b.as_ptr(), b.len()) };
        assert_eq!(ask(&r), 1);
        assert_eq!(ask(&r[..6]), 0);
        r[6] = 130; // Vader 5 Pro
        assert_eq!(ask(&r), RENHDRUM_ERR_DECODE_FAILED);
        r[3] = 0xEF; // input report
        assert_eq!(ask(&r), 0);
    }

    #[test]
    fn null_pointers_are_refused() {
        let mut out = [0u8; FLYDIGI_REPORT_SIZE];
        let null = std::ptr::null_mut::<u8>();
        unsafe {
            for r in [
                renhdrum_flydigi_rumble_report(std::ptr::null(), out.as_mut_ptr()),
                renhdrum_flydigi_rumble_report([0u16; 4].as_ptr(), null),
                renhdrum_flydigi_trigger_report(0, std::ptr::null(), null),
                renhdrum_flydigi_info_request(null),
                renhdrum_flydigi_is_apex5(null, 32),
            ] {
                assert_eq!(r, RENHDRUM_ERR_NULL_PTR);
            }
            assert_eq!(
                renhdrum_flydigi_trigger_report(1, std::ptr::null(), out.as_mut_ptr()),
                RENHDRUM_OK
            );
        }
        assert_eq!(out[6..8], [2, MODE_NORMAL]);
    }
}
