//! Tones on Valve pads: packet layout and limits.

use renhdrum::valve::tone::{ToneKind, ValveTone, TONE_MAX_SIZE};

#[test]
fn deck_tone_layout_and_stop() {
    let mut t = ValveTone::new(ToneKind::Deck);
    let mut out = [0xFFu8; TONE_MAX_SIZE];
    t.push_half_sample(0, true, 0.1, 80.0, 0.5, 300.0);
    assert_eq!(t.build_report(0, &mut out), 65);
    // 0xEA, length 13, right, tone, -4 dB, 300 Hz, 250 ms.
    assert_eq!(out[..11], [0, 0xEA, 13, 1, 3, 0, 0xFC, 44, 1, 250, 0]);
    assert!(out[11..].iter().all(|b| *b == 0));
    assert_eq!(t.build_report(0, &mut out), 0);
    assert_eq!(t.stop_report(true, &mut out), 65);
    assert_eq!(out[..5], [0, 0xEA, 13, 1, 0]);
}

#[test]
fn deck_tone_never_goes_below_100_hz() {
    let mut t = ValveTone::new(ToneKind::Deck);
    let mut out = [0u8; TONE_MAX_SIZE];
    t.push_half_sample(0, false, 0.5, 45.0, 0.0, 300.0);
    assert_eq!(t.build_report(0, &mut out), 65);
    assert_eq!(u16::from_le_bytes([out[7], out[8]]), 100);
}

#[test]
fn trackpad_tones_are_at_least_40_ms_apart() {
    let mut t = ValveTone::new(ToneKind::Trackpad);
    let mut out = [0u8; TONE_MAX_SIZE];
    let mut last = -40_000;
    for now in (0..600_000).step_by(5_000) {
        let hz = if (now / 5_000) % 2 == 0 { 200.0 } else { 400.0 };
        t.push_half_sample(now, false, 0.0, 90.0, 0.8, hz);
        if t.build_report(now, &mut out) > 0 {
            assert!(now - last >= 40_000);
            last = now;
        }
    }
    assert!(last > 400_000);
}

#[test]
fn a_held_tone_is_renewed_before_it_ends_and_stops_without_new_samples() {
    let mut t = ValveTone::new(ToneKind::Deck);
    let mut out = [0u8; TONE_MAX_SIZE];
    let mut last = 0;
    for now in (0..1_000_000).step_by(5_000) {
        t.push_half_sample(now, false, 0.5, 90.0, 0.0, 300.0);
        if t.build_report(now, &mut out) > 0 {
            assert!(now - last <= 200_000);
            last = now;
        }
    }
    let stops = (1_000_000..3_000_000)
        .step_by(5_000)
        .filter(|now| t.build_report(*now, &mut out) > 0 && out[4] == 0)
        .count();
    assert_eq!(stops, 1);
}

#[test]
fn trackpad_tone_uses_the_high_band_and_exact_sizes() {
    let mut t = ValveTone::new(ToneKind::Trackpad);
    let mut out = [0u8; TONE_MAX_SIZE];
    t.push_half_sample(0, false, 1.0, 90.0, 0.0, 300.0);
    assert_eq!(t.build_report(0, &mut out), 0, "low band only");
    // 265 Hz makes the shell rattle: moved to the edge of that band.
    t.push_half_sample(0, false, 1.0, 90.0, 1.0, 264.0);
    assert_eq!(t.build_report(0, &mut out), 10);
    assert_eq!(out[..10], [0x83, 0, 0, 4, 1, 250, 0, 0, 0, 0]);
    assert_eq!(t.stop_report(true, &mut out), 4);
    assert_eq!(out[..4], [0x82, 1, 0, 0]);
}

#[test]
fn deck_gain_lifts_light_rumble() {
    let cases = [
        (0.05f32, -16i8),
        (0.1, -12),
        (0.2, -8),
        (0.4, -5),
        (0.7, -2),
        (1.0, 0),
    ];
    let mut out = [0u8; TONE_MAX_SIZE];

    for (amp, want_db) in cases {
        let mut t = ValveTone::new(ToneKind::Deck);
        t.push_half_sample(0, false, amp, 160.0, 0.0, 300.0);
        assert_eq!(t.build_report(0, &mut out), 65);
        assert_eq!(out[6] as i8, want_db, "low band amp={amp}");

        let mut t = ValveTone::new(ToneKind::Deck);
        t.push_half_sample(0, true, 0.0, 160.0, amp, 300.0);
        assert_eq!(t.build_report(0, &mut out), 65);
        assert_eq!(out[6] as i8, want_db, "high band amp={amp}");
    }

    for (al, ah) in [(0.029, 0.0), (0.0, 0.029), (0.02, 0.02)] {
        let mut t = ValveTone::new(ToneKind::Deck);
        t.push_half_sample(0, false, al, 160.0, ah, 300.0);
        assert_eq!(t.build_report(0, &mut out), 0, "silent al={al} ah={ah}");
    }

    let mut t = ValveTone::new(ToneKind::Deck);
    t.push_half_sample(0, false, 1.0, 160.0, 1.0, 300.0);
    assert_eq!(t.build_report(0, &mut out), 65);
    assert_eq!(out[6] as i8, 0, "capped at 0 dB");

    let mut t = ValveTone::new(ToneKind::Deck);
    t.push_half_sample(0, false, 0.3, 160.0, 0.4, 300.0);
    assert_eq!(t.build_report(0, &mut out), 65);
    assert_eq!(out[6] as i8, -4);
    assert_eq!(u16::from_le_bytes([out[7], out[8]]), 300);
}
