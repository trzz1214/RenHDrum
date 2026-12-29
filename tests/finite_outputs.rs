//! Values that leave the core stay finite and in range when the host sends NaN, infinity or huge numbers.

use renhdrum::*;

const BAD: [f32; 6] = [
    f32::NAN,
    f32::INFINITY,
    f32::NEG_INFINITY,
    1e30,
    -1e30,
    -1.0,
];

fn silent() -> RenHdSideSample {
    RenHdSideSample {
        amp_low: 0.0,
        freq_low: 160.0,
        amp_high: 0.0,
        freq_high: 320.0,
    }
}

fn check(s: &RenHdSideSample, what: &str) {
    for a in [s.amp_low, s.amp_high] {
        assert!((0.0..=1.0).contains(&a), "{what}: amplitude {a}");
    }
    for f in [s.freq_low, s.freq_high] {
        assert!(f.is_finite() && f >= 0.0, "{what}: frequency {f}");
    }
}

#[test]
fn fx_mix_stays_finite() {
    for &b in &BAD {
        for case in 0..5 {
            unsafe {
                let fx = renhdrum_fx_create(3);
                let mut game = silent();
                match case {
                    0 => drop(renhdrum_fx_play(fx, 0, b, 0.0, 0.0, 0)),
                    1 => drop(renhdrum_fx_play(fx, 0, 1.0, b, b, 0)),
                    2 => drop(renhdrum_fx_loop(fx, 0, b, b, 0)),
                    3 => drop(renhdrum_fx_tone(fx, b, b, b, b, b, 0)),
                    _ => {
                        game = RenHdSideSample {
                            amp_low: b,
                            freq_low: b,
                            amp_high: b,
                            freq_high: b,
                        }
                    }
                }
                for t in (0..400u32).step_by(5) {
                    let (mut l, mut r) = (silent(), silent());
                    assert_eq!(
                        renhdrum_fx_mix(fx, t, &game, &game, &mut l, &mut r),
                        RENHDRUM_OK
                    );
                    check(&l, &format!("case {case}, input {b}, t {t}"));
                    check(&r, &format!("case {case}, input {b}, t {t}"));
                }
                renhdrum_fx_destroy(fx);
            }
        }
    }
}

#[test]
fn dualsense_samples_stay_in_range() {
    for &b in &BAD {
        unsafe {
            let d = renhdrum_dualsense_dsp_create(100, true);
            renhdrum_dualsense_dsp_set_speaker(d, 60);
            renhdrum_dualsense_dsp_set_target(d, b, b, b, b, b, b, b, b);
            let mut buf = vec![0.0f32; 4 * 4800];
            assert_eq!(
                renhdrum_dualsense_dsp_fill_f32(d, buf.as_mut_ptr(), 4800),
                RENHDRUM_OK
            );
            for v in &buf {
                assert!((-1.0..=1.0).contains(v), "input {b}: sample {v}");
            }
            renhdrum_dualsense_dsp_destroy(d);
        }
    }
}

#[test]
fn shaped_amplitude_stays_in_range() {
    unsafe {
        let s = renhdrum_store_create();
        renhdrum_store_set(s, c"gain".as_ptr(), 1000);
        renhdrum_store_set(s, c"low_boost".as_ptr(), 100);
        for &b in &BAD {
            let v = renhdrum_store_shape_amplitude(s, b);
            assert!((0.0..=1.0).contains(&v), "input {b}: {v}");
        }
        renhdrum_store_destroy(s);
    }
}
