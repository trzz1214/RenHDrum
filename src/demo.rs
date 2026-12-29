//! Stateless test-vibration script ("Test" button): sample as a pure function of time.

use crate::ffi::{
    ffi_guard, RenHdSideSample, RENHDRUM_ERR_INTERNAL, RENHDRUM_ERR_INVALID_ARG,
    RENHDRUM_ERR_NULL_PTR,
};

pub const DEMO_QUICK_PING: i32 = 0;
pub const DEMO_TECH_SHOW: i32 = 1;
pub const DEMO_CHECKUP: i32 = 2;
pub const DEMO_FX_TOUR: i32 = 3;

const REST: RenHdSideSample = RenHdSideSample {
    amp_low: 0.0,
    freq_low: 160.0,
    amp_high: 0.0,
    freq_high: 320.0,
};

fn tap(a: f32) -> RenHdSideSample {
    RenHdSideSample {
        amp_low: a,
        amp_high: a,
        ..REST
    }
}

/// Number of original kinds in `DEMO_FX_TOUR` (kept fixed at 25 so demo golden stays unchanged).
const DEMO_FX_TOUR_COUNT: usize = 25;

/// FX tour: one slot per kind, `max(1000, duration + 200)` ms, pan left / centre / right in turn.
/// Pure in `t_ms`: a fresh `Fx` replays the slot on the 5 ms grid up to `t_ms`
/// (at most ~400 cheap mixes; simpler than a second table of kinds that could drift from the real one).
fn fx_tour(t_ms: u32) -> (RenHdSideSample, RenHdSideSample, bool) {
    use crate::fx::{kinds::kind_duration_ms, Fx};
    let mut start = 0u32;
    for kind in 0..DEMO_FX_TOUR_COUNT {
        let slot = kind_duration_ms(kind).max(800) + 200;
        if t_ms < start + slot {
            let local = t_ms - start;
            let pan = [-1.0, 0.0, 1.0][kind % 3];
            let mut fx = Fx::new(0);
            // front -1: all on the palms, no trigger pulse
            let _ = fx.play(kind as u32, 0.8, pan, -1.0, 0);
            let mut out = (REST, REST);
            for t in (0..=local).step_by(5) {
                out = fx.mix(t, None, None);
            }
            return (out.0, out.1, true);
        }
        start += slot;
    }
    (REST, REST, false)
}

/// Returns (left, right, running) at `t_ms`; `preset` must be valid.
pub fn sample(preset: i32, t_ms: u32) -> (RenHdSideSample, RenHdSideSample, bool) {
    if preset == DEMO_FX_TOUR {
        return fx_tour(t_ms);
    }
    let (end, s) = match preset {
        DEMO_QUICK_PING => (
            450,
            if t_ms < 150 {
                Some((tap(0.6), REST))
            } else if (300..450).contains(&t_ms) {
                Some((REST, tap(0.6)))
            } else {
                None
            },
        ),
        DEMO_CHECKUP => (4000, {
            let side = match t_ms {
                0..=149 => Some(tap(0.7)),
                300..=1099 => {
                    let p = (t_ms - 300) as f32 / 800.0;
                    Some(RenHdSideSample {
                        amp_low: 0.5,
                        freq_low: 40.0 * 4f32.powf(p),
                        ..REST
                    })
                }
                1200..=2399 => {
                    let f = [160.0, 240.0, 320.0, 480.0][((t_ms - 1200) / 300) as usize];
                    Some(RenHdSideSample {
                        amp_high: 0.5,
                        freq_high: f,
                        ..REST
                    })
                }
                2500..=3699 => {
                    let a = [0.25, 0.5, 0.75, 1.0][((t_ms - 2500) / 300) as usize];
                    Some(RenHdSideSample {
                        amp_low: a,
                        freq_low: 160.0,
                        ..REST
                    })
                }
                _ => None,
            };
            side.map(|x| (x, x))
        }),
        _ => (2400, {
            let side = match t_ms {
                0..=149 => Some(tap(0.7)),
                300..=1099 => {
                    let p = (t_ms - 300) as f32 / 800.0;
                    Some(RenHdSideSample {
                        amp_low: 0.5,
                        freq_low: 40.0 * 4f32.powf(p),
                        ..REST
                    })
                }
                1200..=2399 => {
                    let f = [160.0, 240.0, 320.0, 480.0][((t_ms - 1200) / 300) as usize];
                    Some(RenHdSideSample {
                        amp_high: 0.5,
                        freq_high: f,
                        ..REST
                    })
                }
                _ => None,
            };
            side.map(|x| (x, x))
        }),
    };
    if t_ms >= end {
        return (REST, REST, false);
    }
    let (l, r) = s.unwrap_or((REST, REST));
    (l, r, true)
}

/// # Safety
/// `out_left` / `out_right` must be NULL or valid for writing one `RenHdSideSample`.
#[no_mangle]
pub unsafe extern "C" fn renhdrum_demo_sample(
    preset: i32,
    t_ms: u32,
    out_left: *mut RenHdSideSample,
    out_right: *mut RenHdSideSample,
) -> i32 {
    ffi_guard(RENHDRUM_ERR_INTERNAL, || {
        if out_left.is_null() || out_right.is_null() {
            return RENHDRUM_ERR_NULL_PTR;
        }
        if !matches!(
            preset,
            DEMO_QUICK_PING | DEMO_TECH_SHOW | DEMO_CHECKUP | DEMO_FX_TOUR
        ) {
            return RENHDRUM_ERR_INVALID_ARG;
        }
        let (l, r, running) = sample(preset, t_ms);
        *out_left = l;
        *out_right = r;
        i32::from(running)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(p: i32, t: u32) -> (RenHdSideSample, RenHdSideSample, bool) {
        sample(p, t)
    }

    #[test]
    fn ping_left_then_right() {
        let (l, r, run) = at(0, 75);
        assert!(run && l.amp_low == 0.6 && l.amp_high == 0.6 && r.amp_low == 0.0);
        let (l, _, run) = at(0, 200);
        assert!(run && l.amp_low == 0.0);
        let (l, r, _) = at(0, 375);
        assert!(
            l.amp_low == 0.0 && r.amp_low == 0.6 && r.freq_low == 160.0 && r.freq_high == 320.0
        );
    }

    #[test]
    fn tech_show_marks() {
        let (l, r, _) = at(1, 75);
        assert!(l == r && l.amp_low == 0.7 && l.amp_high == 0.7);
        let (l, _, _) = at(1, 700);
        assert!(l.amp_low == 0.5 && l.amp_high == 0.0 && l.freq_low > 40.0 && l.freq_low < 160.0);
        let (l, _, _) = at(1, 1350);
        assert!(l.amp_low == 0.0 && l.amp_high == 0.5 && l.freq_high == 160.0);
        let (l, _, _) = at(1, 1650);
        assert_eq!(l.freq_high, 240.0);
        let (l, _, _) = at(1, 2250);
        assert!(l.amp_high == 0.5 && l.freq_high == 480.0);
        let (l, _, _) = at(1, 1950);
        assert_eq!(l.freq_high, 320.0);
    }

    #[test]
    fn finishes_with_zero() {
        for (p, end) in [(0, 450), (1, 2400)] {
            for t in [end, end + 1, u32::MAX] {
                let (l, r, run) = at(p, t);
                assert!(
                    !run && l.amp_low == 0.0
                        && l.amp_high == 0.0
                        && r.amp_low == 0.0
                        && r.amp_high == 0.0
                );
            }
        }
    }

    #[test]
    fn finite_in_range_and_sweep_rises() {
        let mut prev = 0.0;
        for t in 0..2500 {
            let (l, r, _) = at(1, t);
            for s in [l, r] {
                for v in [s.amp_low, s.amp_high] {
                    assert!((0.0..=1.0).contains(&v));
                }
                assert!(s.freq_low.is_finite() && s.freq_high.is_finite());
            }
            if (300..1100).contains(&t) {
                assert!(l.freq_low >= prev);
                prev = l.freq_low;
            }
        }
        assert!((prev - 160.0).abs() < 1.0);
    }

    #[test]
    fn ffi_errors() {
        let mut a = REST;
        let mut b = REST;
        unsafe {
            assert_eq!(
                renhdrum_demo_sample(1, 0, std::ptr::null_mut(), &mut b),
                RENHDRUM_ERR_NULL_PTR
            );
            assert_eq!(
                renhdrum_demo_sample(1, 0, &mut a, std::ptr::null_mut()),
                RENHDRUM_ERR_NULL_PTR
            );
            assert_eq!(
                renhdrum_demo_sample(9, 0, &mut a, &mut b),
                RENHDRUM_ERR_INVALID_ARG
            );
            assert_eq!(renhdrum_demo_sample(1, 0, &mut a, &mut b), 1);
            assert_eq!(renhdrum_demo_sample(1, 3000, &mut a, &mut b), 0);
        }
    }

    #[test]
    fn checkup_five_parts() {
        // 1: tap (0-149 ms)
        let (l, r, run) = at(DEMO_CHECKUP, 75);
        assert!(run && l == r && l.amp_low == 0.7 && l.amp_high == 0.7);

        // 2: low sweep 40 -> 160 Hz (300-1099 ms)
        let (l, r, run) = at(DEMO_CHECKUP, 700);
        assert!(
            run && l == r
                && l.amp_low == 0.5
                && l.amp_high == 0.0
                && l.freq_low > 40.0
                && l.freq_low < 160.0
        );

        // 3: four high notes 160/240/320/480 Hz (1200-2399 ms)
        for (t, expected_f) in [(1350, 160.0), (1650, 240.0), (1950, 320.0), (2250, 480.0)] {
            let (l, r, run) = at(DEMO_CHECKUP, t);
            assert!(run && l == r && l.amp_low == 0.0 && l.amp_high == 0.5);
            assert_eq!(l.freq_high, expected_f);
        }

        // 4: four strength steps at 160 Hz low band (2500-3699 ms)
        for (t, expected_a) in [(2550, 0.25), (2950, 0.5), (3250, 0.75), (3650, 1.0)] {
            let (l, r, run) = at(DEMO_CHECKUP, t);
            assert!(run && l == r && l.amp_high == 0.0);
            assert_eq!(l.amp_low, expected_a);
            assert_eq!(l.freq_low, 160.0);
        }

        // 5: stop segment (3700-3999 ms) is REST with running = true
        let (l, r, run) = at(DEMO_CHECKUP, 3800);
        assert!(run && l == REST && r == REST);
    }

    #[test]
    fn fx_tour_plays_every_kind_and_ends() {
        use crate::fx::kinds::kind_duration_ms;
        let mut start = 0;
        for kind in 0..DEMO_FX_TOUR_COUNT {
            let mut peak = 0.0f32;
            let slot = kind_duration_ms(kind).max(800) + 200;
            for t in (start..start + slot).step_by(5) {
                let (l, r, run) = at(DEMO_FX_TOUR, t);
                assert!(run);
                peak = peak.max(l.amp_low.max(l.amp_high).max(r.amp_low).max(r.amp_high));
            }
            assert!(peak > 0.0, "kind {kind} silent in tour");
            start += slot;
        }
        let (l, r, run) = at(DEMO_FX_TOUR, start);
        assert!(!run && l == REST && r == REST);
        // pan: kind 0 is left, kind 2 is right
        let (l, r, _) = at(DEMO_FX_TOUR, 50);
        assert!(l.amp_low + l.amp_high > r.amp_low + r.amp_high);
        let (a, b) = (
            kind_duration_ms(0).max(800) + 200,
            kind_duration_ms(1).max(800) + 200,
        );
        let (l, r, _) = at(DEMO_FX_TOUR, a + b + 20);
        assert!(r.amp_low + r.amp_high >= l.amp_low + l.amp_high);
        unsafe {
            let (mut x, mut y) = (REST, REST);
            assert_eq!(renhdrum_demo_sample(DEMO_FX_TOUR, 50, &mut x, &mut y), 1);
            assert_eq!(renhdrum_demo_sample(DEMO_FX_TOUR, start, &mut x, &mut y), 0);
        }
    }

    #[test]
    fn checkup_ffi_ends_at_4000() {
        let mut a = REST;
        let mut b = REST;
        unsafe {
            assert_eq!(renhdrum_demo_sample(DEMO_CHECKUP, 3999, &mut a, &mut b), 1);
            assert_eq!(renhdrum_demo_sample(DEMO_CHECKUP, 4000, &mut a, &mut b), 0);
            assert_eq!(a, REST);
            assert_eq!(b, REST);
        }
    }
}
