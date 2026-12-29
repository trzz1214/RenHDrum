//! Core panic-freedom check: the Rust core must not panic on bad input (hosts build with `panic = "abort"`).
//! Calls the core directly, not through `ffi_guard`.

use renhdrum::*;

const F: [f32; 7] = [
    f32::NAN,
    f32::INFINITY,
    f32::NEG_INFINITY,
    -1.0,
    0.0,
    1e30,
    -1e30,
];
const I: [i32; 6] = [i32::MIN, -1, 0, 1, 127, i32::MAX];

#[test]
fn amfm_encoding_bad_ints_and_floats() {
    for &a in &I {
        let _ = HdAmFmEncoding::preset_code(true, a);
        let _ = HdAmFmEncoding::preset_code(false, a);
        let _ = HdAmFmEncoding::game_amplitude(a);
        for &b in &I {
            let _ = HdAmFmEncoding::pack_three(a, b, a, b, a, b);
            let _ = HdAmFmEncoding::pack_three_7bit(true, true, a, b, a, b, a);
            let _ = HdAmFmEncoding::pack_two_14bit(false, a, b, a, b, a);
        }
    }
    for &f in &F {
        let _ = HdAmFmEncoding::code(f);
        let _ = HdAmFmEncoding::amp7(f);
        let _ = HdAmFmEncoding::freq7(true, f);
        let _ = HdAmFmEncoding::freq7(false, f);
        let _ = HdClickEncoding::amp4(f);
        let _ = HdClickEncoding::amp7(f);
        let mut p = [0u8; 10];
        let _ = HdClickEncoding::build_click_packet(&mut p, f, f);
    }
}

#[test]
fn short_slices_do_not_panic() {
    for n in 0..12 {
        let b = vec![0x40u8; n];
        let mut m = vec![0u8; n];
        let _ = hd_is_neutral(&b);
        let _ = hd_is_silent_packet(&b);
        let _ = hd_is_small_change(&b, &m, &HD_BT_LEVELS[0]);
        let _ = HdClickEncoding::is_click_packet(&b);
        let _ = HdClickEncoding::try_decode_side_click(&b);
        let _ = HdClickEncoding::build_click_packet(&mut m, 0.5, 0.5);
        let _ = HdAmFmEncoding::is_three_sample_side(&b);
    }
}

#[test]
fn bars_garbage_and_truncation() {
    let mut t = SoundTable::new();
    for n in 0..80 {
        let _ = t.add_bars(&vec![0u8; n]);
        let _ = t.classify_wave(&vec![b'B'; n]);
        let mut v = b"BARS".to_vec();
        v.resize(n, 0xFF);
        let _ = t.add_bars(&v);
        let mut v = b"BARS\x40\0\0\0\xFF\xFE\x01\x01\x01\0\0\0".to_vec();
        v.resize(n.max(16), 0xFF);
        let _ = t.add_bars(&v);
    }
    let _ = t.set_rules("=\n=HIT\n#\nx=\nx=BAD\n\u{1F600}=HIT\n");
    let _ = t.classify_name("\u{1F600}");
}

#[test]
fn game_audio_bad_push() {
    let mut d = DualSenseHapticsDsp::new(100, true);
    let s = [f32::NAN, f32::INFINITY, 1e30, -1e30, 0.5, 0.0, 0.0, 0.0];
    for ch in [0usize, 1, 2, 3, usize::MAX] {
        for rate in [0u32, 4000, 44100, 48000, u32::MAX] {
            for n in [0usize, 1, 2, 3, 8] {
                d.push_game_audio(1, SoundClass::Weapon, &s[..n], ch, rate);
            }
        }
    }
    for len in [0usize, 1, 3, 4, 5, 255, 257] {
        let mut out = vec![0f32; len];
        d.fill_interleaved_f32(&mut out);
        assert!(
            out.iter().all(|v| v.is_finite()),
            "fill_interleaved_f32 emitted NaN/Inf for buffer length {len}"
        );
    }
}

#[test]
fn dsp_output_samples_are_finite() {
    let mut d = DualSenseHapticsDsp::new(100, true);
    let frames = renhdrum::dualsense::DUALSENSE_BUFFER_FRAMES;
    let channels = renhdrum::dualsense::DUALSENSE_CHANNELS;
    let mut out = vec![0f32; frames * channels];
    for &a in &F {
        d.set_target(a, a, a, a, a, a, a, a);
        d.set_half_target(true, a, -a, a, 1e30);
        d.set_half_target(false, -a, a, f32::MAX, -f32::MAX);
        d.fill_interleaved_f32(&mut out);
        assert!(
            out.iter().all(|v| v.is_finite()),
            "fill_interleaved_f32 emitted NaN/Inf for target {a}"
        );
    }
}

#[test]
fn trigger_director_bad_args() {
    let mut d = TriggerDirector::new();
    let mut out = [0u8; DualSenseTriggerEffect::SIZE];
    for side in [0u8, 1, 2, 255] {
        for &f in &F {
            for now in [0u32, 1, u32::MAX] {
                d.intent(side, 255, f, now);
                d.pull(side, f, now);
                d.game_rumble(f, now);
                let _ = d.tick(side, now, &mut out);
            }
        }
        for &n in &I {
            d.ammo(side, n);
            d.item_by_code(side, n);
        }
        d.item(side, 255);
    }
    for r in ["", "=", "0x=BOW", "zz=BOW\n\u{1F600}", "9999999999999=BOW"] {
        let _ = d.set_item_rules(r);
    }
}

#[test]
fn trigger_effects_bad_zones() {
    for &a in &I {
        let _ = DualSenseTriggerEffect::feedback("", a, a);
        let _ = DualSenseTriggerEffect::weapon("", a, a, a);
        let _ = DualSenseTriggerEffect::vibration("", a, a, a);
    }
}

#[test]
fn settings_text_garbage() {
    for t in [
        "",
        "=",
        "a=",
        "=1",
        "\0\0",
        "enable_rumble=maybe",
        "strong_rumble=NaN",
        "x=\u{1F600}",
    ] {
        let _ = renhdrum::ipc::parse_settings_text(t);
    }
}

#[test]
fn xbox_mapper_bad_samples() {
    let mut m = renhdrum::xbox::XboxRumbleMapper::new(false, Default::default());
    for &f in &F {
        for now in [i64::MIN / 4, 0, 1_000_000, i64::MAX / 4] {
            m.push_half_sample(now, true, f, f, f, f);
            m.push_half_sample(now, false, f, f, f, f);
            let _ = m.tick(now);
        }
    }
}

const TIMES: [i64; 6] = [i64::MIN, i64::MIN / 2, -1, 0, i64::MAX / 2, i64::MAX];

#[test]
fn encoders_with_extreme_floats() {
    for &a in &F {
        for &b in &F {
            let mut s = [0u8; 4];
            hd_encode_side(&mut s, a, b, a, b);
            let mut p = [0u8; 8];
            hd_encode_packet(a, b, a, b, b, a, b, a, &mut p);
            let _ = renhdrum::nintendo2::pro2::freq_code(a, b);
            let _ = renhdrum::nintendo2::pro2::amp_codes(a, b, u16::MAX);
        }
        let _ = renhdrum::valve::grip::mulaw_encode(a);
        let _ = renhdrum::valve::grip::grip_gain(a);
    }
}

#[test]
fn engines_with_extreme_times() {
    let mut e = NintendoHdEngine::new(true, true);
    let mut out = [0u8; 10];
    let mut pro2 = renhdrum::nintendo2::pro2::Pro2Rumble::new(0);
    let mut rep = [0u8; renhdrum::nintendo2::PRO2_REPORT_SIZE];
    for &t in &TIMES {
        for &f in &F {
            e.push_half_sample(t, true, f, f, f, f);
            let _ = e.tick(t, &mut out);
            pro2.push_half_sample(t, false, f, f, f, f);
            let _ = pro2.build_report(t, &mut rep);
        }
    }
}

#[test]
fn trigger_preset_and_tri_trigger_bad_args() {
    let mut p = renhdrum::dualsense::trigger_preset::TriggerPreset::new();
    let mut out = [0u8; DualSenseTriggerEffect::SIZE];
    for id in [0u8, 1, 9, 255] {
        for &f in &F {
            for now in [0u32, 1, u32::MAX] {
                p.set(id, f, now);
                let _ = p.tick(now, &mut out);
            }
        }
    }
    let mut t = renhdrum::dualsense::tri_trigger::TriTrigger::new();
    for &f in &F {
        for now in [0u32, 1, u32::MAX] {
            let _ = t.update(now, 255, (f, f, f, f), true, &mut out);
        }
    }
}
