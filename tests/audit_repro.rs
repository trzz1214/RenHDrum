use renhdrum::*;
use std::ffi::CString;

const L: u8 = 0;
const KART: i32 = 0x99;

unsafe fn dir() -> *mut RenHdcTriggerDirector {
    let d = renhdrum_trigger_director_create();
    let r = CString::new("0x99=KART\n0x1E=BOW\n").unwrap();
    assert_eq!(renhdrum_trigger_director_set_item_rules(d, r.as_ptr()), 2);
    d
}

unsafe fn race(d: *mut RenHdcTriggerDirector, pull: f32, amp: f32, t: u32) {
    renhdrum_trigger_director_pull(d, 0, pull, t);
    renhdrum_trigger_director_pull(d, 1, pull, t);
    renhdrum_trigger_director_game_rumble(d, amp, t);
    renhdrum_trigger_director_racing(d, 0.0, 1, true, t);
}

#[test]
fn c1() {
    unsafe {
        let d = dir();
        let mut o = [0u8; 11];
        renhdrum_trigger_director_item_by_code(d, L, KART);
        let mut t = 0;
        let mut k = 0;
        while t < 1000 {
            race(d, 0.0, 0.0, t);
            k += renhdrum_trigger_director_tick(d, L, t, o.as_mut_ptr());
            t += 5;
        }
        assert!(k > 0);
        while t < 2000 {
            race(d, 0.0, 0.0, t);
            renhdrum_trigger_director_intent(d, L, 5, 0.9, t);
            renhdrum_trigger_director_tick(d, L, t, o.as_mut_ptr());
            t += 5;
        }
        renhdrum_trigger_director_intent(d, L, 0, 0.0, t);
        let mut n = 0;
        while t < 5000 {
            race(d, 0.0, 0.0, t);
            n += renhdrum_trigger_director_tick(d, L, t, o.as_mut_ptr());
            t += 5;
        }
        assert!(
            n > 0,
            "kart trigger effect should be re-emitted after direct intent override ends"
        );
    }
}

#[test]
fn c2() {
    unsafe {
        let d = dir();
        renhdrum_trigger_director_item_by_code(d, 1, KART);
        let mut last = 0;
        let mut t = 0;
        while t < 1000 {
            race(d, 1.0, 0.6, t);
            let mut lv = 0u16;
            if renhdrum_trigger_director_tick_xbox(d, 1, t, &mut lv) == 1 {
                last = lv;
            }
            t += 5;
        }
        assert!(last > 0);
        renhdrum_trigger_director_item_by_code(d, 1, 0x1E);
        while t < 4000 {
            let h = t < 1300;
            race(d, if h { 1.0 } else { 0.0 }, if h { 0.6 } else { 0.0 }, t);
            let mut lv = 0u16;
            if renhdrum_trigger_director_tick_xbox(d, 1, t, &mut lv) == 1 {
                last = lv;
            }
            t += 5;
        }
        assert_eq!(
            last, 0,
            "xbox kart trigger level should return to 0 after leaving kart item"
        );
    }
}

#[test]
fn c3() {
    unsafe {
        let d = dir();
        let mut o = [0u8; 11];
        let mut t = 0;
        renhdrum_trigger_director_item_by_code(d, L, KART);
        while t < 1000 {
            race(d, 0.0, 0.0, t);
            renhdrum_trigger_director_tick(d, L, t, o.as_mut_ptr());
            t += 5;
        }
        renhdrum_trigger_owner_set(d, L, 1);
        while t < 2000 {
            race(d, 0.0, 0.0, t);
            renhdrum_trigger_director_tick(d, L, t, o.as_mut_ptr());
            t += 5;
        }
        renhdrum_trigger_owner_set(d, L, 0);
        let mut n = 0;
        while t < 5000 {
            race(d, 0.0, 0.0, t);
            n += renhdrum_trigger_director_tick(d, L, t, o.as_mut_ptr());
            t += 5;
        }
        assert!(
            n > 0,
            "kart trigger effect should be re-emitted after trigger ownership returns to RenHDrum"
        );
    }
}
