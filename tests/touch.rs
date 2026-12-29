//! Sound-shaped DualSense haptics tests.

use renhdrum::dualsense::touch::{touch_look, Touch, TC_QUEUE_CAP, TC_SHORT_MS, TC_VOICES};
use renhdrum::dualsense::{
    DualSenseHapticsDsp, DUALSENSE_CHANNELS, DUALSENSE_LEFT_CHANNEL, DUALSENSE_RIGHT_CHANNEL,
};
use renhdrum::*;
use std::f64::consts::PI;
use std::path::PathBuf;

const N: usize = 72_000;

fn xorshift_f32(s: &mut u32) -> f32 {
    *s ^= *s << 13;
    *s ^= *s >> 17;
    *s ^= *s << 5;
    (*s as f64 / 2_147_483_648.0 - 1.0) as f32
}

fn make_ref_signals() -> (Vec<f32>, Vec<f32>, Vec<f32>) {
    let mut s = 1u32;
    let mut wood = vec![0.0f32; 4800];
    for (i, v) in wood.iter_mut().enumerate() {
        let t = i as f32 / 48_000.0;
        *v = 0.5
            * (-t / 0.018).exp()
            * (0.6 * (2.0 * (PI as f32) * 180.0 * t).sin() + 0.4 * xorshift_f32(&mut s));
    }
    let mut iron = vec![0.0f32; 48_000];
    for (i, v) in iron.iter_mut().enumerate() {
        let t = i as f32 / 48_000.0;
        *v = 0.4
            * (-t / 0.17).exp()
            * (0.5 * (2.0 * (PI as f32) * 1450.0 * t).sin()
                + 0.3 * (2.0 * (PI as f32) * 2310.0 * t).sin()
                + 0.2 * xorshift_f32(&mut s));
    }
    let mut nat = vec![0.0f32; N];
    for (i, v) in nat.iter_mut().enumerate() {
        let t = i as f32 / 48_000.0;
        *v = if t < 0.5 {
            0.3 * (t / 0.01).min(1.0)
                * ((0.5 - t) / 0.2).min(1.0)
                * (2.0 * (PI as f32) * 160.0 * t).sin()
        } else {
            0.0
        };
    }
    (wood, iron, nat)
}

fn rms_ms(x: &[f32], a_ms: usize, b_ms: usize) -> f32 {
    let mut e = 0.0f64;
    for &v in &x[a_ms * 48..b_ms * 48] {
        e += (v as f64) * (v as f64);
    }
    (e / ((b_ms - a_ms) * 48) as f64).sqrt() as f32
}

fn run_single(sound: &[f32], nat: &[f32], chunk: usize) -> Vec<f32> {
    let mut c = Touch::new();
    let info = touch_look(sound);
    let slot = c.hit(&info, 400, 0.0).expect("non-silent sound");
    let mut out = vec![0.0f32; nat.len()];
    let mut p = 0;
    while p < nat.len() {
        let mut q = chunk.min(nat.len() - p);
        if sound.len() > p && sound.len() < p + q {
            q = sound.len() - p;
        }
        let mut x: [Option<&[f32]>; TC_VOICES] = [None; TC_VOICES];
        if p < sound.len() {
            x[slot] = Some(&sound[p..p + q]);
        }
        c.run(x, &nat[p..p + q], &mut out[p..p + q]);
        p += q;
    }
    out
}

#[test]
fn touch_matches_reference() {
    let (wood, iron, nat) = make_ref_signals();
    let wi = touch_look(&wood);
    let ri = touch_look(&iron);
    assert!(wi.tail_ms < TC_SHORT_MS && ri.tail_ms >= TC_SHORT_MS);

    let sh = run_single(&wood, &nat, 240);
    let lg = run_single(&iron, &nat, 240);

    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("golden")
        .join("touch.csv");
    let csv = std::fs::read_to_string(&path).expect("read tests/golden/touch.csv");
    let mut rows = 0usize;
    for line in csv.lines().skip(1) {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let parts: Vec<&str> = line.split(',').collect();
        assert_eq!(parts.len(), 3, "bad row: {line}");
        let ms: usize = parts[0].parse().unwrap();
        let ref_go: f32 = parts[1].parse().unwrap();
        let ref_sat: f32 = parts[2].parse().unwrap();
        let got_go = rms_ms(&sh, ms, ms + 5);
        let got_sat = rms_ms(&lg, ms, ms + 5);
        let tol_go = ref_go * 0.01 + 0.0005;
        let tol_sat = ref_sat * 0.01 + 0.0005;
        assert!(
            (got_go - ref_go).abs() <= tol_go,
            "ms={ms} go: got {got_go:.5}, ref {ref_go:.5} (tol {tol_go:.5})"
        );
        assert!(
            (got_sat - ref_sat).abs() <= tol_sat,
            "ms={ms} sat: got {got_sat:.5}, ref {ref_sat:.5} (tol {tol_sat:.5})"
        );
        rows += 1;
    }
    assert_eq!(rows, 300, "expected 300 5-ms windows (0..1500 ms)");
}

#[test]
fn touch_unused_leaves_fill_bit_exact() {
    let mut dsp_a = DualSenseHapticsDsp::new(37, true);
    let mut dsp_b = DualSenseHapticsDsp::new(37, true);
    dsp_a.set_target(0.6, 150.0, 0.3, 320.0, 0.4, 180.0, 0.2, 400.0);
    dsp_b.set_target(0.6, 150.0, 0.3, 320.0, 0.4, 180.0, 0.2, 400.0);
    // Calling touch_reset on an untouched DSP keeps bypass active and bit-exact.
    dsp_b.touch_reset();

    let mut buf_a = vec![0.0f32; 2048 * DUALSENSE_CHANNELS];
    let mut buf_b = vec![0.0f32; 2048 * DUALSENSE_CHANNELS];
    dsp_a.fill_interleaved_f32(&mut buf_a);
    dsp_b.fill_interleaved_f32(&mut buf_b);
    for (i, (&a, &b)) in buf_a.iter().zip(&buf_b).enumerate() {
        assert_eq!(a.to_bits(), b.to_bits(), "bit mismatch at sample {i}");
    }

    // Also verify no sound on Touch itself produces bit-for-bit identical output.
    let (_, _, nat) = make_ref_signals();
    let mut t = Touch::new();
    let mut out = vec![0.0f32; nat.len()];
    t.run([None; TC_VOICES], &nat, &mut out);
    for (i, (&a, &b)) in out.iter().zip(&nat).enumerate() {
        assert_eq!(a.to_bits(), b.to_bits(), "bit mismatch at sample {i}");
    }
}

#[test]
fn touch_chunk_sizes_64_240_1024_match() {
    let (_, iron, nat) = make_ref_signals();
    let ref_240 = run_single(&iron, &nat, 240);
    let got_64 = run_single(&iron, &nat, 64);
    let got_1024 = run_single(&iron, &nat, 1024);
    assert_eq!(got_64.len(), ref_240.len());
    assert_eq!(got_1024.len(), ref_240.len());
    for i in 0..ref_240.len() {
        assert_eq!(
            got_64[i].to_bits(),
            ref_240[i].to_bits(),
            "Touch chunk 64 vs 240 differed at {i}"
        );
        assert_eq!(
            got_1024[i].to_bits(),
            ref_240[i].to_bits(),
            "Touch chunk 1024 vs 240 differed at {i}"
        );
    }

    // Also test through DualSenseHapticsDsp with a steady target (total length divisible by 64, 240, 1024 -> 15360).
    let run_dsp = |chunk: usize| -> Vec<f32> {
        let total = 15_360usize;
        let mut dsp = DualSenseHapticsDsp::new(100, false);
        let info = touch_look(&iron);
        let id = dsp.touch_hit(&info, 400, 0.0);
        assert!(id > 0);
        dsp.set_target(0.3, 160.0, 0.0, 320.0, 0.3, 160.0, 0.0, 320.0);
        let mut out_l = Vec::with_capacity(total);
        let mut buf = vec![0.0f32; chunk * DUALSENSE_CHANNELS];
        let mut p = 0;
        while p < total {
            let n = chunk.min(total - p);
            let pushed = dsp.touch_push(id, &iron[p..p + n]);
            assert_eq!(pushed as usize, n);
            dsp.fill_interleaved_f32(&mut buf[..n * DUALSENSE_CHANNELS]);
            for frame in buf[..n * DUALSENSE_CHANNELS].chunks_exact(DUALSENSE_CHANNELS) {
                out_l.push(frame[DUALSENSE_LEFT_CHANNEL]);
            }
            p += n;
        }
        out_l
    };

    let d240 = run_dsp(240);
    let d64 = run_dsp(64);
    let d1024 = run_dsp(1024);
    for i in 0..d240.len() {
        assert_eq!(
            d64[i].to_bits(),
            d240[i].to_bits(),
            "DSP chunk 64 vs 240 differed at {i}"
        );
        assert_eq!(
            d1024[i].to_bits(),
            d240[i].to_bits(),
            "DSP chunk 1024 vs 240 differed at {i}"
        );
    }
}

#[test]
fn touch_nan_and_silence_produce_silence() {
    let silence = vec![0.0f32; 4800];
    let nans = vec![f32::NAN; 4800];
    let infs = vec![f32::INFINITY; 4800];
    assert_eq!(touch_look(&silence).sound, 0.0);
    assert_eq!(touch_look(&nans).sound, 0.0);
    assert_eq!(touch_look(&infs).sound, 0.0);
    assert_eq!(touch_look(&[1.0; 10]).sound, 0.0);

    let (wood, _, _) = make_ref_signals();
    let mut bad_wood = wood.clone();
    bad_wood[100] = f32::NAN;
    bad_wood[200] = f32::INFINITY;
    let info = touch_look(&bad_wood);
    assert!(info.low.is_finite() && info.hz.is_finite() && info.sound.is_finite());

    let mut dsp = DualSenseHapticsDsp::new(100, false);
    // Negative and NaN fixed are treated as 0; wait_ms clamped.
    let id = dsp.touch_hit(&info, -50, f32::NAN);
    assert!(id > 0);
    dsp.touch_push(id, &bad_wood);
    dsp.set_target(
        f32::NAN,
        160.0,
        0.0,
        320.0,
        f32::INFINITY,
        160.0,
        0.0,
        320.0,
    );
    let mut buf = vec![0.0f32; 4800 * DUALSENSE_CHANNELS];
    dsp.fill_interleaved_f32(&mut buf);
    assert!(
        buf.iter().all(|v| v.is_finite() && v.abs() <= 0.8001),
        "NaN/Inf leaked out of DualSenseHapticsDsp with touch"
    );

    // Invalid TouchInfo (NaN / zero sound) does nothing (returns 0).
    let bad_info = RenHdcTouchInfo {
        low: f32::NAN,
        hz: 100.0,
        tail_ms: 50,
        hit_ms: 0,
        sound: 1.0,
        grain: 0.0,
    };
    assert_eq!(dsp.touch_hit(&bad_info, 100, 0.2), 0);
}

#[test]
fn touch_five_voices_evict_oldest_and_overflow_caps_at_8192() {
    let (_, iron, _) = make_ref_signals();
    let info = touch_look(&iron);
    let mut dsp = DualSenseHapticsDsp::new(100, false);
    let mut buf = vec![0.0f32; 240 * DUALSENSE_CHANNELS];

    // Queue overflow test on one voice.
    let id0 = dsp.touch_hit(&info, 400, 0.2);
    assert!(id0 > 0);
    let big = vec![0.1f32; TC_QUEUE_CAP + 1500];
    assert_eq!(dsp.touch_push(id0, &big) as usize, TC_QUEUE_CAP);
    assert_eq!(dsp.touch_push(id0, &big[..240]), 0);
    dsp.fill_interleaved_f32(&mut buf);
    assert_eq!(dsp.touch_push(id0, &big[..500]), 240);

    dsp.touch_reset();
    assert_eq!(dsp.touch_push(id0, &iron[..240]), 0);

    // Fill all 4 voice slots, advancing between hits so id1 is strictly oldest.
    let mut ids = [0i32; 4];
    for slot in &mut ids {
        *slot = dsp.touch_hit(&info, 400, 0.2);
        assert!(*slot > 0);
        assert_eq!(dsp.touch_push(*slot, &iron[..2048]), 2048);
        dsp.fill_interleaved_f32(&mut buf);
    }
    assert!(ids[0] < ids[1] && ids[1] < ids[2] && ids[2] < ids[3]);

    // 5th voice must evict the oldest (ids[0]).
    let id5 = dsp.touch_hit(&info, 400, 0.2);
    assert!(id5 > ids[3]);
    assert_eq!(dsp.touch_push(ids[0], &iron[..240]), 0);
    assert_eq!(dsp.touch_push(ids[1], &iron[..240]), 240);
    assert_eq!(dsp.touch_push(ids[2], &iron[..240]), 240);
    assert_eq!(dsp.touch_push(ids[3], &iron[..240]), 240);
    assert_eq!(dsp.touch_push(id5, &iron[..240]), 240);
}

#[test]
fn touch_reset_silences_mid_playback_and_volume_50_halves_force() {
    let (_, iron, _) = make_ref_signals();
    let info = touch_look(&iron);

    // Reset mid-playback silences immediately when native rumble is 0.
    let mut dsp = DualSenseHapticsDsp::new(100, false);
    let id = dsp.touch_hit(&info, 0, 0.2);
    assert!(id > 0);
    dsp.touch_push(id, &iron[..4096]);
    let mut buf = vec![0.0f32; 1024 * DUALSENSE_CHANNELS];
    dsp.fill_interleaved_f32(&mut buf);
    let active_peak = buf
        .chunks_exact(DUALSENSE_CHANNELS)
        .map(|f| f[DUALSENSE_LEFT_CHANNEL].abs())
        .fold(0.0f32, f32::max);
    assert!(active_peak > 0.05, "expected active signal before reset");

    dsp.touch_reset();
    assert_eq!(dsp.touch_push(id, &iron[..240]), 0);
    dsp.fill_interleaved_f32(&mut buf);
    assert!(
        buf.iter().all(|&v| v == 0.0),
        "expected silence immediately after reset"
    );

    // Volume 50% produces half the RMS of volume 100%.
    let run_vol = |vol: i32| -> f32 {
        let mut d = DualSenseHapticsDsp::new(vol, false);
        let vid = d.touch_hit(&info, 400, 0.0);
        assert!(vid > 0);
        let mut out_l = Vec::new();
        let mut chunk = vec![0.0f32; 240 * DUALSENSE_CHANNELS];
        for p in (0..19_200usize).step_by(240) {
            d.set_target(0.3, 160.0, 0.0, 320.0, 0.3, 160.0, 0.0, 320.0);
            d.touch_push(vid, &iron[p..p + 240]);
            d.fill_interleaved_f32(&mut chunk);
            for frame in chunk.chunks_exact(DUALSENSE_CHANNELS) {
                out_l.push(frame[DUALSENSE_LEFT_CHANNEL]);
            }
        }
        rms_ms(&out_l, 0, 400)
    };
    let r100 = run_vol(100);
    let r50 = run_vol(50);
    let ratio = r50 / r100;
    assert!(
        (0.48..=0.52).contains(&ratio),
        "expected 50% volume to yield ~0.50 RMS ratio, got {ratio:.4} ({r50:.5} / {r100:.5})"
    );
}

#[test]
fn touch_ffi_null_guards_and_grip_noop() {
    let (wood, _, _) = make_ref_signals();
    let mut info = RenHdcTouchInfo::default();
    unsafe {
        assert_eq!(
            renhdrum_touch_look(std::ptr::null(), 100, &mut info),
            RENHDRUM_ERR_NULL_PTR
        );
        assert_eq!(
            renhdrum_touch_look(wood.as_ptr(), wood.len(), std::ptr::null_mut()),
            RENHDRUM_ERR_NULL_PTR
        );
        assert_eq!(
            renhdrum_touch_look(wood.as_ptr(), wood.len(), &mut info),
            RENHDRUM_OK
        );
        assert!(info.sound > 0.0);

        let dsp = renhdrum_dualsense_dsp_create(100, false);
        assert!(!dsp.is_null());
        assert_eq!(
            renhdrum_dualsense_dsp_touch_hit(std::ptr::null_mut(), &info, 400, 0.0),
            RENHDRUM_ERR_NULL_PTR
        );
        assert_eq!(
            renhdrum_dualsense_dsp_touch_hit(dsp, std::ptr::null(), 400, 0.0),
            RENHDRUM_ERR_NULL_PTR
        );
        assert_eq!(
            renhdrum_dualsense_dsp_touch_push(std::ptr::null_mut(), 1, wood.as_ptr(), 10),
            RENHDRUM_ERR_NULL_PTR
        );
        assert_eq!(
            renhdrum_dualsense_dsp_touch_push(dsp, 1, std::ptr::null(), 10),
            RENHDRUM_ERR_NULL_PTR
        );
        renhdrum_dualsense_dsp_touch_reset(std::ptr::null_mut());
        assert_eq!(
            renhdrum_dualsense_dsp_touch_push(dsp, 999, wood.as_ptr(), 240),
            0
        );
        // Channels 0 & 1 remain untouched when touch runs.
        let id = renhdrum_dualsense_dsp_touch_hit(dsp, &info, 0, 0.2);
        assert!(id > 0);
        assert_eq!(
            renhdrum_dualsense_dsp_touch_push(dsp, id, wood.as_ptr(), 1024),
            1024
        );
        let mut out = vec![0.0f32; 1024 * DUALSENSE_CHANNELS];
        assert_eq!(
            renhdrum_dualsense_dsp_fill_f32(dsp, out.as_mut_ptr(), 1024),
            RENHDRUM_OK
        );
        for frame in out.chunks_exact(DUALSENSE_CHANNELS) {
            assert_eq!(frame[0], 0.0);
            assert_eq!(frame[1], 0.0);
            assert_eq!(
                frame[DUALSENSE_LEFT_CHANNEL],
                frame[DUALSENSE_RIGHT_CHANNEL]
            );
        }
        renhdrum_dualsense_dsp_destroy(dsp);

        // Steam Controller grip handle ignores touch.
        let grip = renhdrum_valve_grip_dsp_create(100, false);
        assert!(!grip.is_null());
        assert_eq!(renhdrum_dualsense_dsp_touch_hit(grip, &info, 400, 0.2), 0);
        assert_eq!(
            renhdrum_dualsense_dsp_touch_push(grip, 1, wood.as_ptr(), 240),
            0
        );
        renhdrum_dualsense_dsp_touch_reset(grip);
        renhdrum_dualsense_dsp_destroy(grip);
    }
}

#[test]
fn touch_stays_under_the_ceiling_while_blending_in() {
    let (wood, _, _) = make_ref_signals();
    let mut dsp = DualSenseHapticsDsp::new(100, true);
    let id = dsp.touch_hit(&touch_look(&wood), 400, 0.0);
    assert!(id > 0);
    assert_eq!(dsp.touch_push(id, &wood), wood.len() as i32);
    let mut peak = 0.0f32;
    for _ in 0..20 {
        let mut out = [0.0f32; 4 * 240];
        dsp.set_target(0.3, 160.0, 0.0, 320.0, 0.3, 160.0, 0.0, 320.0);
        dsp.fill_interleaved_f32(&mut out);
        for f in out.chunks_exact(4) {
            peak = peak.max(f[2].abs()).max(f[3].abs());
        }
    }
    assert!(peak > 0.5 && peak <= 0.8, "peak {peak}");
}
