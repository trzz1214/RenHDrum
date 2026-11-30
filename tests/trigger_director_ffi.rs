use std::ffi::CString;

use renhdrum::{
    renhdrum_trigger_director_ammo, renhdrum_trigger_director_create,
    renhdrum_trigger_director_destroy, renhdrum_trigger_director_game_rumble,
    renhdrum_trigger_director_intent, renhdrum_trigger_director_item,
    renhdrum_trigger_director_item_by_code, renhdrum_trigger_director_pull,
    renhdrum_trigger_director_set_item_rules, renhdrum_trigger_director_tick,
    DualSenseTriggerEffect, RENHDRUM_ERR_INVALID_ARG, RENHDRUM_ERR_NULL_PTR,
};

#[test]
fn trigger_director_c_abi_roundtrip_and_null_safety() {
    unsafe {
        let mut out = [0u8; 11];
        let rules = CString::new("0x1E=BOW\n0x05=AIM_TOOL\n").unwrap();

        // Null pointer & invalid side guards.
        renhdrum_trigger_director_destroy(std::ptr::null_mut());
        renhdrum_trigger_director_intent(std::ptr::null_mut(), 0, 1, 1.0, 0);
        renhdrum_trigger_director_item(std::ptr::null_mut(), 0, 1);
        renhdrum_trigger_director_item_by_code(std::ptr::null_mut(), 0, 0x1E);
        renhdrum_trigger_director_pull(std::ptr::null_mut(), 0, 0.5, 0);
        renhdrum_trigger_director_ammo(std::ptr::null_mut(), 0, 10);
        renhdrum_trigger_director_game_rumble(std::ptr::null_mut(), 0.5, 0);
        assert_eq!(
            renhdrum_trigger_director_set_item_rules(std::ptr::null_mut(), rules.as_ptr()),
            RENHDRUM_ERR_NULL_PTR
        );
        assert_eq!(
            renhdrum_trigger_director_tick(std::ptr::null_mut(), 0, 0, out.as_mut_ptr()),
            RENHDRUM_ERR_NULL_PTR
        );

        let d = renhdrum_trigger_director_create();
        assert!(!d.is_null());
        assert_eq!(
            renhdrum_trigger_director_set_item_rules(d, std::ptr::null()),
            RENHDRUM_ERR_NULL_PTR
        );
        assert_eq!(
            renhdrum_trigger_director_tick(d, 0, 0, std::ptr::null_mut()),
            RENHDRUM_ERR_NULL_PTR
        );
        assert_eq!(
            renhdrum_trigger_director_tick(d, 2, 0, out.as_mut_ptr()),
            RENHDRUM_ERR_INVALID_ARG
        );

        // Initial idle -> 0.
        assert_eq!(renhdrum_trigger_director_tick(d, 1, 0, out.as_mut_ptr()), 0);

        // Parse OoT rules and use bow (0x1E) on R2.
        assert_eq!(
            renhdrum_trigger_director_set_item_rules(d, rules.as_ptr()),
            2
        );
        renhdrum_trigger_director_ammo(d, 1, 5);
        renhdrum_trigger_director_item_by_code(d, 1, 0x1E);
        renhdrum_trigger_director_pull(d, 1, 0.5, 0);
        assert_eq!(renhdrum_trigger_director_tick(d, 1, 0, out.as_mut_ptr()), 0);
        renhdrum_trigger_director_pull(d, 1, 0.5, 80);
        assert_eq!(
            renhdrum_trigger_director_tick(d, 1, 80, out.as_mut_ptr()),
            1
        );
        assert_ne!(out, DualSenseTriggerEffect::off().data);

        // Release -> one-shot Off -> 0.
        renhdrum_trigger_director_pull(d, 1, 0.0, 100);
        assert_eq!(
            renhdrum_trigger_director_tick(d, 1, 100, out.as_mut_ptr()),
            1
        );
        assert_eq!(out, DualSenseTriggerEffect::off().data);
        assert_eq!(
            renhdrum_trigger_director_tick(d, 1, 120, out.as_mut_ptr()),
            0
        );

        // Direct intent override + Menu release across both sides.
        renhdrum_trigger_director_intent(d, 0, 5 /* BRAKE */, 0.6, 200);
        assert_eq!(
            renhdrum_trigger_director_tick(d, 0, 200, out.as_mut_ptr()),
            1
        );
        assert_ne!(out[0], DualSenseTriggerEffect::MODE_OFF);
        renhdrum_trigger_director_intent(d, 1, 10 /* MENU */, 0.0, 220);
        assert_eq!(
            renhdrum_trigger_director_tick(d, 0, 220, out.as_mut_ptr()),
            1
        );
        assert_eq!(out, DualSenseTriggerEffect::off().data);

        renhdrum_trigger_director_destroy(d);
    }
}
