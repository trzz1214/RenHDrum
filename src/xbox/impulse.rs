//! Xbox trigger-motor level from the DualSense trigger state machine (plan 138).
//! Short, sharp pulse while the finger holds the trigger. Tune all of this after the hand test.

use crate::dualsense::tri_trigger::{PulseKind, TRI_HEAVY_PULSE_MS, TRI_SHARP_PULSE_MS};

/// SDL maps u16 / 655 to 0..100, so levels are multiples of 655.
const UNIT: u16 = 655;
/// Hit phase at the start of every pulse (ms). Tune after hand test.
const HIT_MS: u32 = 25;
const SHARP_HIT_PCT: u32 = 60;
const SHARP_HOLD_PCT: u32 = 35;
const HEAVY_HIT_PCT: u32 = 75;
const HEAVY_HOLD_PCT: u32 = 45;
const BOOM_HIT_PCT: u32 = 85;
/// Boom decays linearly from START to END percent, total capped at BOOM_TOTAL_MS (anti finger-numbness).
const BOOM_START_PCT: u32 = 45;
const BOOM_END_PCT: u32 = 15;
const BOOM_TOTAL_MS: u32 = 600;

/// Level 0..65535 (multiple of 655) for the active pulse `age_ms` after it started.
pub(crate) fn xbox_impulse_level(kind: Option<PulseKind>, age_ms: u32) -> u16 {
    let Some(kind) = kind else { return 0 };
    let pct = match kind {
        PulseKind::Sharp | PulseKind::Heavy => {
            let (total, hit, hold) = if kind == PulseKind::Sharp {
                (TRI_SHARP_PULSE_MS, SHARP_HIT_PCT, SHARP_HOLD_PCT)
            } else {
                (TRI_HEAVY_PULSE_MS, HEAVY_HIT_PCT, HEAVY_HOLD_PCT)
            };
            if age_ms >= total {
                0
            } else if age_ms < HIT_MS {
                hit
            } else {
                hold
            }
        }
        PulseKind::Boom => {
            if age_ms >= BOOM_TOTAL_MS {
                0
            } else if age_ms < HIT_MS {
                BOOM_HIT_PCT
            } else {
                let span = BOOM_TOTAL_MS - HIT_MS;
                BOOM_START_PCT - (BOOM_START_PCT - BOOM_END_PCT) * (age_ms - HIT_MS) / span
            }
        }
    };
    pct as u16 * UNIT
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dualsense::TriTrigger;

    const QUIET: (f32, f32, f32, f32) = (0.0, 160.0, 0.0, 320.0);
    const SHARP: (f32, f32, f32, f32) = (0.20, 180.0, 0.01, 250.0);

    fn level(t: &mut TriTrigger, ms: u32, depth: u8, s: (f32, f32, f32, f32)) -> u16 {
        let mut out = [0u8; 11];
        t.update(ms, depth, s, true, &mut out);
        t.active_pulse().map_or(0, |(k, st)| {
            xbox_impulse_level(Some(k), ms.wrapping_sub(st))
        })
    }

    #[test]
    fn not_held_is_always_zero() {
        let mut t = TriTrigger::new();
        for i in 0..50u32 {
            let s = if i % 2 == 0 { QUIET } else { SHARP };
            assert_eq!(level(&mut t, i * 20, 0, s), 0);
        }
    }

    #[test]
    fn sharp_hit_hold_then_zero_at_exact_ms() {
        let mut t = TriTrigger::new();
        assert_eq!(level(&mut t, 0, 200, QUIET), 0);
        assert_eq!(level(&mut t, 20, 200, SHARP), 60 * 655);
        assert_eq!(level(&mut t, 40, 200, SHARP), 60 * 655); // age 20 < 25
        assert_eq!(level(&mut t, 50, 200, SHARP), 35 * 655); // age 30
        assert_eq!(level(&mut t, 80, 200, SHARP), 35 * 655); // age 60
        assert_eq!(level(&mut t, 90, 200, SHARP), 0); // age 70 = total
    }

    #[test]
    fn pure_function_edges() {
        assert_eq!(xbox_impulse_level(None, 0), 0);
        assert_eq!(xbox_impulse_level(Some(PulseKind::Heavy), 24), 75 * 655);
        assert_eq!(xbox_impulse_level(Some(PulseKind::Heavy), 25), 45 * 655);
        assert_eq!(xbox_impulse_level(Some(PulseKind::Heavy), 100), 0);
        assert_eq!(xbox_impulse_level(Some(PulseKind::Boom), 0), 85 * 655);
        assert_eq!(xbox_impulse_level(Some(PulseKind::Boom), 25), 45 * 655);
        assert_eq!(xbox_impulse_level(Some(PulseKind::Boom), 599), 16 * 655);
        assert_eq!(xbox_impulse_level(Some(PulseKind::Boom), 600), 0);
        assert_eq!(xbox_impulse_level(Some(PulseKind::Boom), 1400), 0);
    }

    #[test]
    fn boom_never_exceeds_600ms_and_decays() {
        let mut t = TriTrigger::new();
        level(&mut t, 0, 200, QUIET);
        let (mut booming, mut last) = (false, u16::MAX);
        for ms in (10..=1400).step_by(10) {
            let l = level(&mut t, ms, 200, (1.0, 70.0, 0.0, 320.0));
            if let Some((PulseKind::Boom, st)) = t.active_pulse() {
                booming = true;
                let age = ms - st;
                if age >= 600 {
                    assert_eq!(l, 0, "ms={ms}");
                }
                if age >= 25 {
                    assert!(l <= last, "ms={ms}");
                    last = l;
                }
            }
        }
        assert!(booming);
    }

    #[test]
    fn ffi_update_xbox() {
        use crate::ffi::*;
        unsafe {
            let mut lv = 7u16;
            assert!(
                renhdrum_tri_trigger_update_xbox(
                    std::ptr::null_mut(),
                    0,
                    0,
                    0.0,
                    0.0,
                    0.0,
                    0.0,
                    true,
                    &mut lv
                ) < 0
            );
            let h = renhdrum_tri_trigger_create();
            assert!(
                renhdrum_tri_trigger_update_xbox(
                    h,
                    0,
                    0,
                    0.0,
                    160.0,
                    0.0,
                    320.0,
                    true,
                    std::ptr::null_mut()
                ) < 0
            );
            assert_eq!(
                renhdrum_tri_trigger_update_xbox(h, 0, 0, 0.0, 160.0, 0.0, 320.0, true, &mut lv),
                0
            );
            assert_eq!(lv, 0);
            renhdrum_tri_trigger_destroy(h);
        }
    }
}
