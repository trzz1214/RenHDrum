//! Reference-profile effects: the short light tap, the hail layer, the Xbox trigger shapes, the speaker
//! tap volume, and a fingerprint that keeps effects 0-33 and layers 0-7 unchanged.

use renhdrum::*;
use std::ffi::CStr;
use std::ptr::null;

const ZERO: RenHdSideSample = RenHdSideSample {
    amp_low: 0.0,
    freq_low: 0.0,
    amp_high: 0.0,
    freq_high: 0.0,
};

/// Left + right summed over 1 ms steps: (last sounding ms, low amp, low amp*Hz, high amp, high amp*Hz).
fn sums(ms: u32, start: impl Fn(*mut RenHdcFx)) -> (u32, [f64; 4]) {
    unsafe {
        let fx = renhdrum_fx_create(0);
        start(fx);
        let (mut last, mut s) = (0, [0f64; 4]);
        for t in 0..ms {
            let (mut l, mut r) = (ZERO, ZERO);
            assert_eq!(
                renhdrum_fx_mix(fx, t, null(), null(), &mut l, &mut r),
                RENHDRUM_OK
            );
            for x in [l, r] {
                s[0] += x.amp_low as f64;
                s[1] += (x.amp_low * x.freq_low) as f64;
                s[2] += x.amp_high as f64;
                s[3] += (x.amp_high * x.freq_high) as f64;
                if x.amp_low > 0.0 || x.amp_high > 0.0 {
                    last = t + 1;
                }
            }
        }
        renhdrum_fx_destroy(fx);
        (last, s)
    }
}

fn near(got: f64, want: f64) -> bool {
    (got - want).abs() <= 0.002 * want.abs() + 0.01
}

#[rustfmt::skip]
const KINDS: [(u32, [f64; 4]); 34] = [
    (330, [110.501, 5139.0, 8.303, 2573.8]),
    (45, [0.000, 0.0, 12.403, 3534.8]),
    (130, [0.000, 0.0, 24.806, 7069.7]),
    (380, [127.167, 6359.4, 42.760, 10360.2]),
    (60, [15.377, 950.8, 15.453, 4427.4]),
    (150, [0.000, 0.0, 48.447, 11142.7]),
    (480, [159.200, 6376.2, 0.000, 0.0]),
    (220, [66.451, 3489.8, 33.089, 6783.2]),
    (45, [5.426, 366.7, 0.000, 0.0]),
    (180, [48.401, 2360.0, 9.226, 3184.2]),
    (790, [0.000, 0.0, 76.325, 16791.4]),
    (690, [165.467, 12696.4, 0.000, 0.0]),
    (230, [61.734, 3474.0, 40.501, 13190.7]),
    (25, [0.000, 0.0, 6.188, 2351.4]),
    (190, [0.000, 0.0, 34.905, 9378.4]),
    (1150, [0.000, 0.0, 277.488, 70418.1]),
    (300, [0.000, 0.0, 89.118, 19860.7]),
    (280, [56.469, 2780.5, 0.000, 0.0]),
    (280, [67.067, 3673.2, 46.314, 10998.9]),
    (1600, [595.936, 23241.3, 0.000, 0.0]),
    (320, [0.000, 0.0, 66.151, 16537.0]),
    (290, [46.029, 3150.3, 20.503, 7081.1]),
    (1800, [747.097, 26146.4, 0.000, 0.0]),
    (1200, [0.000, 0.0, 273.110, 90126.2]),
    (130, [39.451, 2072.3, 18.206, 3732.2]),
    (120, [0.000, 0.0, 17.379, 3997.1]),
    (140, [4.575, 406.2, 23.172, 4518.4]),
    (200, [57.295, 3781.4, 6.792, 1044.5]),
    (180, [0.000, 0.0, 30.325, 4655.5]),
    (140, [28.301, 2391.9, 3.978, 556.9]),
    (60, [0.000, 0.0, 9.200, 2686.1]),
    (90, [18.619, 1117.2, 2.626, 787.9]),
    (220, [77.030, 3851.5, 0.000, 0.0]),
    (70, [8.201, 554.1, 11.918, 1731.5]),
];

#[rustfmt::skip]
const LOOPS: [[f64; 4]; 8] = [
    [1324.041, 92682.9, 0.000, 0.0],
    [0.000, 0.0, 108.943, 31258.4],
    [2090.970, 104548.5, 0.000, 0.0],
    [1673.689, 100421.3, 0.000, 0.0],
    [1387.120, 76291.6, 0.000, 0.0],
    [2439.465, 219551.8, 592.756, 118551.1],
    [0.000, 0.0, 1236.848, 252165.1],
    [1396.706, 86595.7, 0.000, 0.0],
];

#[test]
fn existing_effects_are_unchanged() {
    for (k, (last, want)) in KINDS.iter().enumerate() {
        let (l, got) = sums(3000, |fx| unsafe {
            assert!(renhdrum_fx_play(fx, k as u32, 1.0, 0.0, 0.0, 0) >= 0);
        });
        assert!(l.abs_diff(*last) <= 1, "kind {k}: {l} ms, was {last}");
        for i in 0..4 {
            assert!(near(got[i], want[i]), "kind {k}: {got:?}, was {want:?}");
        }
    }
    for (k, want) in LOOPS.iter().enumerate() {
        let (_, got) = sums(5000, |fx| unsafe {
            assert_eq!(renhdrum_fx_loop(fx, k as u32, 0.7, 0.0, 0), RENHDRUM_OK);
        });
        for i in 0..4 {
            assert!(near(got[i], want[i]), "loop {k}: {got:?}, was {want:?}");
        }
    }
}

#[test]
fn light_tap_is_short_and_centred_on_98_hz() {
    let (last, s) = sums(1000, |fx| unsafe {
        assert!(renhdrum_fx_play(fx, 34, 1.0, 0.0, 0.0, 0) >= 0, "kind 34");
    });
    assert!((60..=250).contains(&last), "lasts {last} ms");
    assert!(s[0] > s[2], "the low band carries the tap: {s:?}");
    let hz = s[1] / s[0];
    assert!((92.8..=102.6).contains(&hz), "low band centre {hz} Hz");
    // Quick rise: the loudest moment comes in the first 30 ms.
    unsafe {
        let fx = renhdrum_fx_create(0);
        renhdrum_fx_play(fx, 34, 1.0, 0.0, 0.0, 0);
        let (mut peak, mut at) = (0.0f32, 0);
        for t in 0..250 {
            let (mut l, mut r) = (ZERO, ZERO);
            renhdrum_fx_mix(fx, t, null(), null(), &mut l, &mut r);
            if l.amp_low > peak {
                (peak, at) = (l.amp_low, t);
            }
        }
        assert!(peak > 0.1 && at <= 30, "peak {peak} at {at} ms");
        assert!(
            renhdrum_fx_play(fx, 40, 1.0, 0.0, 0.0, 500) < 0,
            "40 is unknown"
        );
        renhdrum_fx_destroy(fx);
    }
}

/// (length ms, Hz) of every ping, plus the summed high amplitude, over 20 s at `level`.
fn hail(level: f32) -> (Vec<(u32, f32)>, f64) {
    unsafe {
        let fx = renhdrum_fx_create(0);
        assert_eq!(
            renhdrum_fx_loop(fx, 8, level, 0.0, 0),
            RENHDRUM_OK,
            "loop 8"
        );
        let (mut pings, mut run, mut hz, mut sum) = (Vec::new(), 0, 0.0, 0.0);
        for t in 0..20_000 {
            let (mut l, mut r) = (ZERO, ZERO);
            renhdrum_fx_mix(fx, t, null(), null(), &mut l, &mut r);
            assert_eq!(l.amp_low, 0.0, "high band only");
            if l.amp_high > 0.0 {
                run += 1;
                hz = l.freq_high;
                sum += l.amp_high as f64;
            } else if run > 0 {
                pings.push((run, hz));
                run = 0;
            }
        }
        assert_eq!(
            renhdrum_fx_loop(fx, 9, 1.0, 0.0, 0),
            RENHDRUM_ERR_INVALID_ARG
        );
        renhdrum_fx_destroy(fx);
        (pings, sum)
    }
}

#[test]
fn hail_is_sparse_short_pings() {
    let (full, loud) = hail(1.0);
    assert!((40..=600).contains(&full.len()), "{} pings", full.len());
    for &(ms, hz) in &full {
        assert!((3..=8).contains(&ms), "ping of {ms} ms");
        assert!((200.0..=450.0).contains(&hz), "ping at {hz} Hz");
    }
    let lo = full.iter().map(|p| p.1).fold(f32::MAX, f32::min);
    let hi = full.iter().map(|p| p.1).fold(0.0, f32::max);
    assert!(hi - lo > 80.0, "pings differ in pitch: {lo}..{hi}");
    let (few, soft) = hail(0.3);
    assert!(few.len() < full.len() && soft < loud, "level scales it");
    assert!(hail(0.0).0.is_empty(), "level 0 is silent");
}

fn pct(effect: i32, pull: f32, ms: u32) -> u32 {
    let mut v = 1u16;
    let rc = unsafe { renhdrum_xbox_trigger_effect(effect, pull, ms, &mut v) };
    assert_eq!(rc, RENHDRUM_OK, "effect {effect}");
    assert_eq!(v % 655, 0, "effect {effect} at {ms} ms: {v}");
    v as u32 / 655
}

#[test]
fn xbox_trigger_shapes() {
    const BOW: i32 = 0;
    const RELEASE: i32 = 1;
    const DETENT: i32 = 2;
    const COIL: i32 = 3;
    const JET: i32 = 4;
    const GRIP: i32 = 5;
    let mut before = 0;
    for i in 0..=10 {
        let v = pct(BOW, i as f32 / 10.0, 500);
        assert!(v >= before, "tension grows with the pull");
        before = v;
    }
    assert_eq!(pct(BOW, 0.0, 500), 0);
    assert_eq!(before, 25);
    assert_eq!(pct(BOW, 5.0, 500), 25);
    for bad in [f32::NAN, -1.0] {
        assert_eq!(pct(BOW, bad, 500), 0);
    }
    for e in [RELEASE, DETENT] {
        assert_eq!([0, 24, 25, 500].map(|t| pct(e, 1.0, t)), [60, 60, 0, 0]);
    }
    // Coil: on/off pulses at 8-12 Hz, 15 percent.
    let coil: Vec<u32> = (0..3000).map(|t| pct(COIL, 1.0, t)).collect();
    assert!(coil.iter().all(|&v| v == 0 || v == 15));
    let starts = coil.windows(2).filter(|w| w[0] == 0 && w[1] > 0).count() + 1;
    assert!((24..=36).contains(&starts), "{starts} pulses in 3 s");
    // Jetpack: slow swell up to 12 percent, no gap before the cap.
    let jet: Vec<u32> = (0..3000).map(|t| pct(JET, 1.0, t)).collect();
    assert_eq!(jet.iter().max(), Some(&12));
    assert!(jet.iter().min().unwrap() < &12 && jet.iter().all(|&v| v > 0));
    assert!(jet.windows(2).all(|w| w[0].abs_diff(w[1]) <= 1), "no jumps");
    let grip: Vec<u32> = (0..2001).map(|t| pct(GRIP, 1.0, t)).collect();
    assert!(grip[0] == 10 && grip[2000] == 0 && (4..=6).contains(&grip[1000]));
    assert!(grip.windows(2).all(|w| w[1] <= w[0]), "only fades");
    // Nothing holds a trigger motor longer than 3 s.
    for e in BOW..=GRIP {
        for t in [3000, 3001, 60_000, u32::MAX] {
            assert_eq!(pct(e, 1.0, t), 0, "effect {e} at {t} ms");
        }
    }
    let mut v = 0u16;
    unsafe {
        for e in [-1, 6] {
            assert_eq!(
                renhdrum_xbox_trigger_effect(e, 1.0, 0, &mut v),
                RENHDRUM_ERR_INVALID_ARG
            );
        }
        assert_eq!(
            renhdrum_xbox_trigger_effect(0, 1.0, 0, std::ptr::null_mut()),
            RENHDRUM_ERR_NULL_PTR
        );
    }
}

/// Speaker channel and motor channel of 0.2 s of rumble, with `set` applied to the store first.
fn taps(set: &[(&CStr, i32)]) -> (Vec<f32>, Vec<f32>) {
    unsafe {
        let (s, d) = (
            renhdrum_store_create(),
            renhdrum_dualsense_dsp_create(100, true),
        );
        renhdrum_dualsense_dsp_set_speaker(d, 60);
        for (k, v) in set {
            assert_eq!(renhdrum_store_set(s, k.as_ptr(), *v), RENHDRUM_OK, "{k:?}");
        }
        // Empty = never synced: the level every host gets today.
        if !set.is_empty() {
            assert_eq!(renhdrum_game_audio_sync_store(d, s), RENHDRUM_OK);
        }
        renhdrum_dualsense_dsp_set_target(d, 0.2, 160.0, 0.7, 320.0, 0.2, 160.0, 0.7, 320.0);
        let mut b = vec![0.0f32; 4 * 9600];
        assert_eq!(
            renhdrum_dualsense_dsp_fill_f32(d, b.as_mut_ptr(), 9600),
            RENHDRUM_OK
        );
        renhdrum_dualsense_dsp_destroy(d);
        renhdrum_store_destroy(s);
        let ch = |i: usize| b.chunks_exact(4).map(|f| f[i]).collect();
        (ch(1), ch(2))
    }
}

#[test]
fn tap_volume_row_scales_only_the_taps() {
    const VOL: &CStr = c"dualsense_speaker_taps_volume";
    const TAPS: &CStr = c"dualsense_speaker_taps";
    unsafe {
        let mut n = 0;
        let opts = renhdrum_options(&mut n, std::ptr::null_mut());
        assert_eq!(n, 49, "options count");
        let row = &*opts.add(43);
        assert_eq!(CStr::from_ptr(row.key), VOL);
        assert_eq!((row.min, row.max, row.def, row.requires), (0, 100, 60, 42));
    }
    let plain = taps(&[]);
    assert!(
        taps(&[(TAPS, 1)]) == plain,
        "the default row changes nothing"
    );
    let peak = |v: &[f32]| v.iter().fold(0.0f32, |m, x| m.max(x.abs()));
    assert!(peak(&plain.0) > 0.01, "taps are audible by default");
    assert!(
        taps(&[(VOL, 60)]) == plain,
        "60 is the old level, bit for bit"
    );
    let (off, quiet, loud) = (taps(&[(VOL, 0)]), taps(&[(VOL, 30)]), taps(&[(VOL, 100)]));
    assert_eq!(peak(&off.0), 0.0, "0 is silent");
    let ratio = peak(&quiet.0) / peak(&plain.0);
    assert!((0.45..=0.55).contains(&ratio), "30 is half of 60: {ratio}");
    assert!(peak(&loud.0) > 1.3 * peak(&plain.0), "100 is louder");
    for v in [&off, &quiet, &loud] {
        assert!(v.1 == plain.1, "the motors do not move with the tap volume");
    }
    assert_eq!(
        peak(&taps(&[(TAPS, 0), (VOL, 100)]).0),
        0.0,
        "taps off wins"
    );
}

/// Report 0x36 with volume 0 must be the same as with the taps switched off: no speaker block at all.
#[test]
fn tap_volume_zero_drops_the_bluetooth_speaker_block() {
    let report = |key: &CStr, v: i32| unsafe {
        let (s, d) = (
            renhdrum_store_create(),
            renhdrum_dualsense_dsp_create(100, true),
        );
        renhdrum_dualsense_dsp_set_speaker(d, 60);
        assert_eq!(renhdrum_store_set(s, key.as_ptr(), v), RENHDRUM_OK);
        renhdrum_game_audio_sync_store(d, s);
        renhdrum_dualsense_dsp_set_target(d, 0.2, 160.0, 0.7, 320.0, 0.2, 160.0, 0.7, 320.0);
        let mut out = vec![0u8; 398];
        let mut all = Vec::new();
        for _ in 0..4 {
            renhdrum_dualsense_dsp_build_bt36_report(d, null(), 0, out.as_mut_ptr());
            all.extend_from_slice(&out);
        }
        renhdrum_dualsense_dsp_destroy(d);
        renhdrum_store_destroy(s);
        all
    };
    let off = report(c"dualsense_speaker_taps", 0);
    assert!(report(c"dualsense_speaker_taps_volume", 0) == off);
    assert!(report(c"dualsense_speaker_taps_volume", 60) != off);
}
