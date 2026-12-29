use renhdrum::device::*;
use renhdrum::xbox::direct::*;
use renhdrum::*;
use std::ffi::CString;

#[test]
fn n1_direct_steady_rumble_is_resent() {
    unsafe {
        let s = renhdrum_store_create();
        let d = renhdrum_xbox_direct_create();
        let mut m = [0u16; 4];
        let (mut last, mut gap, mut t) = (0i64, 0i64, 0i64);
        while t < 5_000_000 {
            let a = renhdrum_xbox_direct_push(d, s, t, false, 0.4, 0.2, true, m.as_mut_ptr());
            let b = renhdrum_xbox_direct_tick(d, t, true, m.as_mut_ptr());
            if (a | b) & 1 != 0 {
                gap = gap.max(t - last);
                last = t;
            }
            t += 5_000;
        }
        gap = gap.max(t - last);
        renhdrum_xbox_direct_destroy(d);
        renhdrum_store_destroy(s);
        assert!(
            gap < 2_000_000,
            "longest rumble send gap {gap} us must stay under 2 s so SDL does not stop"
        );
    }
}

unsafe fn packets_after_kart(code: i32) -> usize {
    let d = renhdrum_trigger_director_create();
    let r = CString::new("0x99=KART\n0x1E=BOW\n0x05=AIM_TOOL\n").unwrap();
    assert_eq!(renhdrum_trigger_director_set_item_rules(d, r.as_ptr()), 3);
    let (mut o, mut t, mut n) = ([0u8; 11], 0u32, 0);
    renhdrum_trigger_director_item_by_code(d, 1, 0x99);
    while t < 1000 {
        renhdrum_trigger_director_pull(d, 1, 0.0, t);
        renhdrum_trigger_director_racing(d, 0.0, 1, true, t);
        renhdrum_trigger_director_tick(d, 1, t, o.as_mut_ptr());
        t += 5;
    }
    assert_ne!(o[0], 5, "kart force must be on the trigger first");
    renhdrum_trigger_director_item_by_code(d, 1, code);
    while t < 6000 {
        renhdrum_trigger_director_pull(d, 1, 0.0, t);
        n += (renhdrum_trigger_director_tick(d, 1, t, o.as_mut_ptr()) == 1) as usize;
        t += 5;
    }
    renhdrum_trigger_director_destroy(d);
    n
}

#[test]
fn n4_kart_to_bow() {
    unsafe {
        assert!(
            packets_after_kart(0x1E) > 0,
            "leaving kart for bow must emit a trigger release payload"
        )
    }
}

#[test]
fn control_kart_to_none() {
    unsafe { assert!(packets_after_kart(0x7777) > 0) }
}

#[test]
fn control_kart_to_aim() {
    unsafe { assert!(packets_after_kart(0x05) > 0) }
}

#[test]
fn n6_other_xbox_360_pads() {
    let want = renhdrum_device_capabilities(0x045E, 0x028E);
    for pid in [0x02A1u16, 0x0291, 0x0719] {
        assert_eq!(renhdrum_device_capabilities(0x045E, pid), want, "{pid:04X}");
    }
}
