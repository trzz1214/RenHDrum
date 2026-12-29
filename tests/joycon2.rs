//! Joy-Con 2 packet: one half of the Switch 2 Pro report, repeated, in 33 bytes.

use renhdrum::nintendo2::joycon2::{JoyCon2Rumble, JOYCON2_REPORT_SIZE};
use renhdrum::nintendo2::Pro2Rumble;

fn amps(block: &[u8]) -> [(u16, u16); 3] {
    [1, 6, 11].map(|o| {
        let v = block[o..o + 5]
            .iter()
            .rev()
            .fold(0u64, |v, b| v << 8 | u64::from(*b));
        ((v >> 10 & 1023) as u16, (v >> 30 & 1023) as u16)
    })
}

#[test]
fn packet_is_the_own_half_of_the_pro2_report_twice() {
    for right in [false, true] {
        let mut jc = JoyCon2Rumble::new(right, 0);
        let mut pro = Pro2Rumble::new(0);
        let (mut a, mut b) = ([0u8; JOYCON2_REPORT_SIZE], [0u8; 64]);
        let mut sent = 0;
        for t in (0..300_000).step_by(5_000) {
            jc.push_half_sample(t, !right, 0.9, 60.0, 0.9, 500.0);
            jc.push_half_sample(t, right, 0.4, 90.0, 0.3, 300.0);
            pro.push_half_sample(t, right, 0.4, 90.0, 0.3, 300.0);
            let due = jc.build_report(t, &mut a);
            assert_eq!(due, pro.build_report(t, &mut b));
            if due {
                let own = if right { 17 } else { 1 };
                assert_eq!(a[0], 0);
                assert_eq!(a[1..17], b[own..own + 16]);
                assert_eq!(a[1..17], a[17..33]);
                sent += 1;
            }
        }
        assert!(sent > 15);
    }
}

#[test]
fn solo_plays_the_stronger_side_within_the_ceiling() {
    let mut jc = JoyCon2Rumble::new(true, 0);
    jc.set_solo(true);
    let mut out = [0u8; JOYCON2_REPORT_SIZE];
    let mut sent = 0;
    for t in (0..300_000).step_by(5_000) {
        // Each side alone reaches the ceiling in another band.
        jc.push_half_sample(t, false, 1.0, 90.0, 0.0, 300.0);
        jc.push_half_sample(t, true, 0.0, 90.0, 1.0, 300.0);
        if jc.build_report(t, &mut out) && t > 50_000 {
            for (low, high) in amps(&out[1..17]) {
                assert!(low > 100 && high > 100 && low + high <= 1002);
                assert!(low + high > 900, "default ceiling is the console limit");
            }
            sent += 1;
        }
    }
    assert!(sent > 10);
}
