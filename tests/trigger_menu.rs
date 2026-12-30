//! Trigger strength, force set and sensitivity: force and "when" stay apart, defaults never move.
use renhdrum::dualsense::{DualSenseTriggerEffect as Fx, TriTrigger};
use std::path::Path;

type Sample = (f32, f32, f32, f32);
/// Pulses and FNV-1a of every changed effect, both triggers held, on the traces below, before this change.
const BEFORE: (u32, u64) = (856, 9_598_017_115_894_411_449);
const TRACES: [&str; 6] = [
    "metroid",
    "mkw2",
    "odyssey",
    "ref-pro-oot",
    "totk2",
    "wonder3",
];

/// Replays one trace tick by tick (1 ms) and calls `f(side, ms, sample, fresh)`.
fn replay(name: &str, mut f: impl FnMut(usize, u32, Sample, bool)) {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("tests/xbox_traces/{name}.csv"));
    let mut ev: Vec<(i64, usize, Sample)> = Vec::new();
    for l in std::fs::read_to_string(path).unwrap().lines() {
        let p: Vec<&str> = l.split(',').collect();
        let v = |i: usize| p[i].trim().parse::<f32>().unwrap();
        if p[0] == "G" && p.len() > 6 {
            ev.push((
                p[1].parse().unwrap(),
                usize::from(p[2] == "R"),
                (v(3), v(4), v(5), v(6)),
            ));
        }
    }
    ev.sort_by_key(|e| e.0);
    let (start, end) = (ev[0].0, ev[ev.len() - 1].0);
    let (mut last, mut i) = ([(0.0, 160.0, 0.0, 320.0); 2], 0);
    for ms in 0..=(end - start) / 1000 + 2000 {
        let mut fresh = [false; 2];
        while i < ev.len() && ev[i].0 <= start + ms * 1000 {
            last[ev[i].1] = ev[i].2;
            fresh[ev[i].1] = true;
            i += 1;
        }
        for s in 0..2 {
            f(s, ms as u32, last[s], fresh[s]);
        }
    }
}

/// `(ms, bytes)` of every change of both triggers over all traces.
fn run(setup: impl Fn(&mut TriTrigger)) -> Vec<(u32, [u8; 11])> {
    let mut log = Vec::new();
    for t in TRACES {
        let mut tri = [TriTrigger::new(), TriTrigger::new()];
        tri.iter_mut().for_each(&setup);
        replay(t, |s, ms, v, fresh| {
            let mut out = [0u8; 11];
            if tri[s].update(ms, 200, v, fresh, &mut out) {
                log.push((ms, out));
            }
        });
    }
    log
}

fn pulses(log: &[(u32, [u8; 11])]) -> u32 {
    log.iter().filter(|e| e.1[0] == Fx::MODE_VIBRATION).count() as u32
}

fn force(e: &[u8; 11]) -> usize {
    ((u32::from_le_bytes([e[3], e[4], e[5], e[6]]) >> 6) & 7) as usize + 1
}

#[test]
fn default_is_byte_identical() {
    let log = run(|_| {});
    let hash = log
        .iter()
        .flat_map(|e| e.0.to_le_bytes().into_iter().chain(e.1))
        .fold(0xcbf2_9ce4_8422_2325u64, |h, b| {
            (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3)
        });
    assert_eq!((pulses(&log), hash), BEFORE);
}

#[test]
fn firm_set_only_changes_force() {
    let off = Fx::off().data;
    let (std, firm) = (run(|_| {}), run(|t| t.set_force_set(1)));
    let on_only = |log: &[(u32, [u8; 11])]| -> Vec<(u32, [u8; 11])> {
        log.iter().copied().filter(|e| e.1 != off).collect()
    };
    let (std_on, firm_on) = (on_only(&std), on_only(&firm));
    assert_eq!(std_on.len(), firm_on.len());
    for (a, b) in std_on.iter().zip(&firm_on) {
        assert_eq!(a.0, b.0);
        assert_eq!(a.1[0], Fx::MODE_VIBRATION);
        if b.1[0] == Fx::MODE_FEEDBACK {
            assert!(
                matches!(force(&a.1), 2 | 3),
                "unexpected sharp force {}",
                force(&a.1)
            );
            assert_eq!(b.1, Fx::feedback("", 0, 8).data);
        } else {
            let want = Fx::vibration("", 2, [0, 0, 5, 6, 7][force(&a.1)], i32::from(a.1[9])).data;
            assert_eq!(want, b.1);
        }
    }
    assert!(firm_on.iter().any(|e| e.1[0] == Fx::MODE_FEEDBACK));
    assert!(firm_on.iter().any(|e| e.1[0] == Fx::MODE_VIBRATION));
}

#[test]
fn sensitivity_changes_when_not_how_hard() {
    let n: Vec<u32> = (0..3)
        .map(|l| pulses(&run(|t| t.set_sensitivity(l))))
        .collect();
    assert!(n[0] * 10 < n[1] * 9 && n[1] * 11 < n[2] * 10, "{n:?}");
    for level in 0..3 {
        let mut t = TriTrigger::new();
        t.set_sensitivity(level);
        t.set_force_set(1);
        t.reset(); // keeps the settings
        let mut out = [0u8; 11];
        t.update(0, 200, (0.0, 160.0, 0.0, 320.0), true, &mut out);
        assert!(t.update(20, 200, (0.45, 180.0, 0.05, 250.0), true, &mut out));
        assert_eq!(force(&out), 6, "heavy at level {level}");
        // A weak hit the player only feels at High (the slingshot case of the rejected build).
        let mut t = TriTrigger::new();
        t.set_sensitivity(level);
        t.reset(); // keeps the setting
        t.update(0, 200, (0.0, 160.0, 0.0, 320.0), true, &mut out);
        assert_eq!(
            t.update(20, 200, (0.11, 180.0, 0.01, 250.0), true, &mut out),
            level == 2
        );
    }
}

#[test]
fn strength_scales_force_only() {
    let table = |p: i32| -> Vec<usize> {
        (1..=8)
            .map(|f| force(&Fx::scale_force(&Fx::vibration("", 2, f, 30).data, p)))
            .collect()
    };
    assert_eq!(table(25), [1, 1, 1, 1, 1, 2, 2, 2]);
    assert_eq!(table(50), [1, 1, 2, 2, 3, 3, 4, 4]);
    assert_eq!(table(75), [1, 2, 2, 3, 4, 5, 5, 6]);
    assert_eq!(table(100), [1, 2, 3, 4, 5, 6, 7, 8]);
    assert_eq!(table(125), [1, 3, 4, 5, 6, 8, 8, 8]);
    let effects = [
        Fx::off().data,
        Fx::vibration("", 2, 5, 36).data,
        Fx::feedback("", 3, 6).data,
        Fx::weapon("", 3, 7, 4).data,
        Fx::zone_feedback("", &[0, 0, 1, 2, 3, 4, 5, 6, 7, 8]).data,
        [0x7F, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10],
    ];
    for e in effects {
        assert_eq!(Fx::scale_force(&e, 100), e);
        assert_eq!(Fx::scale_force(&e, 0), Fx::off().data);
        assert_eq!(Fx::scale_force(&e, 400), Fx::scale_force(&e, 125));
        for p in [25, 50, 75, 125] {
            let s = Fx::scale_force(&e, p);
            assert_eq!(
                (s[0], s[1], s[2], &s[7..]),
                (e[0], e[1], e[2], &e[7..]),
                "{p}"
            );
        }
    }
    assert_eq!(Fx::scale_force(&effects[3], 50)[3], 1); // weapon 4 -> 2
    assert_eq!(Fx::scale_force(&effects[5], 50), effects[5]); // unknown mode is left alone
    let xb = |pct: u16, p| Fx::scale_xbox_level(pct * 655, p) / 655;
    assert_eq!(
        [0, 25, 50, 75, 100, 125].map(|p| xb(60, p)),
        [0, 15, 30, 45, 60, 75]
    );
    assert_eq!(
        [0, 25, 50, 75, 100, 125].map(|p| xb(85, p)),
        [0, 21, 43, 64, 85, 100]
    );
    assert_eq!((xb(0, 125), Fx::scale_xbox_level(1, 100)), (0, 1));
}

#[test]
fn c_abi_trigger_scale_and_settings() {
    use renhdrum::*;
    use std::ffi::CStr;

    unsafe {
        // Null pointers return RENHDRUM_ERR_NULL_PTR.
        let mut out = [0u8; 11];
        let src = Fx::vibration("", 2, 6, 30).data;
        assert_eq!(
            renhdrum_trigger_scale_force(std::ptr::null(), 50, out.as_mut_ptr()),
            RENHDRUM_ERR_NULL_PTR
        );
        assert_eq!(
            renhdrum_trigger_scale_force(src.as_ptr(), 50, std::ptr::null_mut()),
            RENHDRUM_ERR_NULL_PTR
        );
        assert_eq!(
            renhdrum_tri_trigger_set_force_set(std::ptr::null_mut(), 1),
            RENHDRUM_ERR_NULL_PTR
        );
        assert_eq!(
            renhdrum_tri_trigger_set_sensitivity(std::ptr::null_mut(), 2),
            RENHDRUM_ERR_NULL_PTR
        );

        // Out-of-place and in-place (in11 == out11) calls match Rust scale_force.
        assert_eq!(
            renhdrum_trigger_scale_force(src.as_ptr(), 50, out.as_mut_ptr()),
            RENHDRUM_OK
        );
        assert_eq!(out, Fx::scale_force(&src, 50));

        let mut inplace = src;
        assert_eq!(
            renhdrum_trigger_scale_force(inplace.as_ptr(), 125, inplace.as_mut_ptr()),
            RENHDRUM_OK
        );
        assert_eq!(inplace, Fx::scale_force(&src, 125));

        assert_eq!(
            renhdrum_trigger_scale_force(inplace.as_ptr(), 0, inplace.as_mut_ptr()),
            RENHDRUM_OK
        );
        assert_eq!(inplace, Fx::off().data);

        // Xbox scaling C ABI.
        assert_eq!(renhdrum_trigger_scale_xbox(60 * 655, 50), 30 * 655);
        assert_eq!(renhdrum_trigger_scale_xbox(60 * 655, 0), 0);
        assert_eq!(renhdrum_trigger_scale_xbox(85 * 655, 125), 100 * 655);
        assert_eq!(renhdrum_trigger_scale_xbox(1000, 50), 500);
        assert_eq!(renhdrum_trigger_scale_xbox(65535, 125), 65535);
        assert_eq!(renhdrum_trigger_scale_xbox(1234, 100), 1234);

        // TriTrigger C ABI setters.
        let h = renhdrum_tri_trigger_create();
        assert!(!h.is_null());
        assert_eq!(renhdrum_tri_trigger_set_force_set(h, 1), RENHDRUM_OK);
        assert_eq!(renhdrum_tri_trigger_set_sensitivity(h, 2), RENHDRUM_OK);
        assert_eq!(
            renhdrum_tri_trigger_update(h, 0, 200, 0.0, 160.0, 0.0, 320.0, true, out.as_mut_ptr()),
            0
        );
        assert_eq!(
            renhdrum_tri_trigger_update(
                h,
                20,
                200,
                0.11,
                180.0,
                0.01,
                250.0,
                true,
                out.as_mut_ptr()
            ),
            1
        );
        assert_eq!(out[0], Fx::MODE_FEEDBACK);
        assert_eq!(out, Fx::feedback("", 0, 8).data);
        renhdrum_tri_trigger_destroy(h);

        // Options table: legacy flags at 37/46 and new rows at 47/48.
        let mut n = 0;
        let mut stride = 0;
        let base = renhdrum_options(&mut n, &mut stride);
        assert_eq!(n, 49);
        assert_eq!(stride as usize, std::mem::size_of::<RenHdcOption>());
        let row =
            |i: usize| &*((base as *const u8).add(i * stride as usize) as *const RenHdcOption);

        assert_eq!(RENHDRUM_OPT_LEGACY, 4);
        assert_eq!(
            CStr::from_ptr(row(37).key).to_str().unwrap(),
            "dualsense_trigger_strength"
        );
        assert_ne!(row(37).flags & RENHDRUM_OPT_LEGACY, 0);
        assert_eq!(
            CStr::from_ptr(row(46).key).to_str().unwrap(),
            "flydigi_triggers"
        );
        assert_ne!(row(46).flags & RENHDRUM_OPT_LEGACY, 0);

        let r47 = row(47);
        assert_eq!(
            CStr::from_ptr(r47.key).to_str().unwrap(),
            "trigger_strength"
        );
        assert_eq!(r47.kind, 1);
        assert_eq!((r47.min, r47.max, r47.step, r47.def), (0, 125, 25, 100));
        assert_eq!(r47.devices, 2 | 4 | 32);
        assert_eq!((r47.tier, r47.link, r47.requires, r47.flags), (0, 0, -1, 0));

        let r48 = row(48);
        assert_eq!(
            CStr::from_ptr(r48.key).to_str().unwrap(),
            "trigger_sensitivity"
        );
        assert_eq!(r48.kind, 2);
        assert_eq!((r48.min, r48.max, r48.step, r48.def), (0, 2, 1, 1));
        assert_eq!(
            CStr::from_ptr(r48.choices).to_str().unwrap(),
            "Low|Normal|High"
        );
        assert_eq!(r48.devices, 2 | 4 | 32);
        assert_eq!((r48.tier, r48.link, r48.requires, r48.flags), (1, 0, 47, 0));
    }
}
