//! Golden checks for the Switch 2 rumble sample, no controller needed.
//! Bytes come from a USB capture of a Switch 2 driving a Pro Controller 2
//! (ndeadly/switch2_controller_research, captures/usb/rumble-procon-gccon.pcapng.gz).
//! They must never be regenerated from RenHDrum output.
use renhdrum::nintendo2::pro2;

/// 160 Hz / 320 Hz at zero amplitude: the console's idle sample, over USB and BLE.
const IDLE: [u8; 5] = [0x81, 0x01, 0x10, 0x1e, 0x00];

/// Real samples: bytes, then (low code, low amp, high code, high amp).
const CONSOLE: [([u8; 5], [u16; 4]); 8] = [
    ([0x81, 0xdd, 0xb3, 0xdd, 0x16], [385, 247, 475, 91]),
    ([0x87, 0x35, 0xc4, 0x1c, 0x11], [391, 269, 460, 68]),
    ([0x84, 0x4d, 0x34, 0x5c, 0x09], [388, 275, 451, 37]),
    ([0x99, 0x71, 0x33, 0x9c, 0x0e], [409, 220, 451, 58]),
    ([0x8a, 0x79, 0x52, 0x1d, 0x12], [394, 158, 469, 72]),
    ([0x8d, 0x59, 0xa2, 0xde, 0x12], [397, 150, 490, 75]),
    ([0x72, 0x89, 0xc2, 0x5c, 0x0f], [370, 162, 460, 61]),
    ([0x63, 0x35, 0x71, 0x1e, 0x1a], [355, 77, 487, 104]),
];

fn hz(code: u16) -> f32 {
    (110.0 * ((code as f64 - 333.0) / 96.0).exp2()) as f32
}

fn decode(b: &[u8]) -> [u16; 4] {
    let x = b.iter().rev().fold(0u64, |x, &v| x << 8 | v as u64);
    [0, 10, 20, 30].map(|s| (x >> s & 0x3FF) as u16)
}

#[test]
fn idle_sample_matches_console() {
    let low = pro2::freq_code(160.0, 160.0);
    let high = pro2::freq_code(320.0, 320.0);
    assert_eq!(pro2::encode_sample(high, 0, low, 0), IDLE);
}

#[test]
fn active_samples_match_console() {
    for (bytes, [lf, la, hf, ha]) in CONSOLE {
        assert_eq!(decode(&bytes), [lf, la, hf, ha]);
        assert_eq!(pro2::freq_code(hz(lf), 160.0), lf);
        assert_eq!(pro2::freq_code(hz(hf), 320.0), hf);
        assert_eq!(pro2::encode_sample(hf, ha, lf, la), bytes);
    }
}

#[test]
fn switch1_frequency_grid_lands_on_every_third_code() {
    for k in 118u16..=170 {
        let f = 10.0 * (k as f32 / 32.0).exp2();
        assert_eq!(pro2::freq_code(f, 160.0), 3 * k + 1, "{f} Hz");
    }
}

#[test]
fn high_frequencies_are_not_flattened() {
    let codes = [400.0, 600.0, 1000.0, 1252.0].map(|f| pro2::freq_code(f, 160.0));
    assert_eq!(codes, [512, 568, 639, 670]);
    assert_eq!(pro2::freq_code(1.0, 160.0), 0);
    assert_eq!(pro2::freq_code(20_000.0, 160.0), 1023);
}

/// Report level: low band first, amplitude linear with the console's 0.98 factor, same in both modes.
#[test]
fn report_is_linear_and_low_band_first() {
    let mut p = pro2::Pro2Rumble::new(0);
    p.push_half_sample(0, false, 0.2, 160.0, 0.1, 320.0);
    let mut out = [0u8; pro2::PRO2_REPORT_SIZE];
    assert!(p.build_report(15_000, &mut out));
    assert_eq!(decode(&out[2..7]), [385, 200, 481, 100]);
}

/// Both bands at full never add up to more than the ceiling, and keep their ratio.
#[test]
fn ceiling_limits_both_bands_together() {
    for ceiling in [450u16, 1002] {
        let mut p = pro2::Pro2Rumble::new(ceiling);
        p.push_half_sample(0, false, 1.0, 160.0, 0.5, 320.0);
        let mut out = [0u8; pro2::PRO2_REPORT_SIZE];
        assert!(p.build_report(15_000, &mut out));
        let [_, la, _, ha] = decode(&out[2..7]);
        assert!(la + ha <= ceiling && la + ha >= ceiling - 2, "{la} + {ha}");
        assert!(la.abs_diff(2 * ha) <= 2, "{la} : {ha}");
    }
}
