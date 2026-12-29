use std::f64::consts::TAU;
use std::ffi::CString;

use renhdrum::dualsense::DS5_BT36_REPORT_SIZE;
use renhdrum::{
    renhdrum_dualsense_dsp_build_bt36_report, renhdrum_dualsense_dsp_create,
    renhdrum_dualsense_dsp_destroy, renhdrum_dualsense_dsp_fill_f32,
    renhdrum_dualsense_dsp_set_speaker, renhdrum_game_audio_headphones, renhdrum_game_audio_push,
    renhdrum_game_audio_route, renhdrum_game_audio_sync_store, renhdrum_store_create,
    renhdrum_store_destroy, renhdrum_store_set, renhdrum_valve_grip_dsp_create,
    RENHDRUM_ERR_INVALID_ARG, RENHDRUM_ERR_NULL_PTR, RENHDRUM_OK, RENHDRUM_ROUTE_MAIN,
    RENHDRUM_ROUTE_PAD, RENHDRUM_SND_ALERT, RENHDRUM_SND_DEVICE, RENHDRUM_SND_ENV,
    RENHDRUM_SND_NONE, RENHDRUM_SND_OFF, RENHDRUM_SND_PAD, RENHDRUM_SND_PICKUP,
    RENHDRUM_SND_WEAPON,
};

fn set_opt(store: *mut renhdrum::RenHdcStore, key: &str, val: i32) {
    let k = CString::new(key).unwrap();
    assert_eq!(
        unsafe { renhdrum_store_set(store, k.as_ptr(), val) },
        RENHDRUM_OK
    );
}

#[test]
fn game_audio_ffi_routing_null_safety_and_pcm_roundtrip() {
    unsafe {
        let mono = vec![0.25f32; 512];

        // Null pointer & argument validation.
        assert_eq!(
            renhdrum_game_audio_sync_store(std::ptr::null_mut(), std::ptr::null()),
            RENHDRUM_ERR_NULL_PTR
        );
        assert_eq!(
            renhdrum_game_audio_headphones(std::ptr::null_mut(), 1),
            RENHDRUM_ERR_NULL_PTR
        );
        assert_eq!(
            renhdrum_game_audio_route(std::ptr::null(), std::ptr::null(), RENHDRUM_SND_DEVICE),
            RENHDRUM_ROUTE_MAIN
        );
        assert_eq!(
            renhdrum_game_audio_push(
                std::ptr::null_mut(),
                1,
                RENHDRUM_SND_WEAPON,
                mono.as_ptr(),
                512,
                1,
                48_000
            ),
            RENHDRUM_ERR_NULL_PTR
        );

        let store = renhdrum_store_create();
        let dsp = renhdrum_dualsense_dsp_create(100, true);
        assert!(!store.is_null() && !dsp.is_null());

        assert_eq!(
            renhdrum_game_audio_push(dsp, 1, 99, mono.as_ptr(), 512, 1, 48_000),
            RENHDRUM_ERR_INVALID_ARG
        );
        assert_eq!(
            renhdrum_game_audio_push(dsp, 1, RENHDRUM_SND_WEAPON, mono.as_ptr(), 512, 3, 48_000),
            RENHDRUM_ERR_INVALID_ARG
        );
        assert_eq!(
            renhdrum_game_audio_push(dsp, 1, RENHDRUM_SND_WEAPON, mono.as_ptr(), 512, 1, 100),
            RENHDRUM_ERR_INVALID_ARG
        );
        assert_eq!(
            renhdrum_game_audio_push(
                dsp,
                1,
                RENHDRUM_SND_WEAPON,
                std::ptr::null(),
                512,
                1,
                48_000
            ),
            RENHDRUM_ERR_NULL_PTR
        );
        assert_eq!(
            renhdrum_game_audio_push(dsp, 1, RENHDRUM_SND_NONE, mono.as_ptr(), 512, 1, 48_000),
            RENHDRUM_OK
        );

        // Default Standard routing: DEVICE -> PAD, WEAPON -> BOTH, ENV -> OFF (MAIN).
        assert_eq!(
            renhdrum_game_audio_route(dsp, store, RENHDRUM_SND_DEVICE),
            RENHDRUM_ROUTE_PAD
        );
        assert_eq!(
            renhdrum_game_audio_route(dsp, store, RENHDRUM_SND_WEAPON),
            RENHDRUM_ROUTE_MAIN | RENHDRUM_ROUTE_PAD
        );
        assert_eq!(
            renhdrum_game_audio_route(dsp, store, RENHDRUM_SND_ENV),
            RENHDRUM_ROUTE_MAIN
        );

        // Master switches, volume 0, headphones, and explicit speaker off all fall back to MAIN.
        set_opt(store, "dualsense_game_sounds_volume", 0);
        assert_eq!(
            renhdrum_game_audio_route(dsp, store, RENHDRUM_SND_DEVICE),
            RENHDRUM_ROUTE_MAIN
        );
        set_opt(store, "dualsense_game_sounds_volume", 100);
        set_opt(store, "dualsense_game_sounds", 0);
        assert_eq!(
            renhdrum_game_audio_route(dsp, store, RENHDRUM_SND_DEVICE),
            RENHDRUM_ROUTE_MAIN
        );
        set_opt(store, "dualsense_game_sounds", 1);
        set_opt(store, "dualsense_hd_haptics", 0);
        assert_eq!(
            renhdrum_game_audio_route(dsp, store, RENHDRUM_SND_DEVICE),
            RENHDRUM_ROUTE_MAIN
        );
        set_opt(store, "dualsense_hd_haptics", 1);
        set_opt(store, "dualsense_haptics", 0);
        assert_eq!(
            renhdrum_game_audio_route(dsp, store, RENHDRUM_SND_DEVICE),
            RENHDRUM_ROUTE_MAIN
        );
        set_opt(store, "dualsense_haptics", 1);
        set_opt(store, "enable_hd_rumble", 0);
        assert_eq!(
            renhdrum_game_audio_route(dsp, store, RENHDRUM_SND_DEVICE),
            RENHDRUM_ROUTE_MAIN
        );
        set_opt(store, "enable_hd_rumble", 1);

        // Headphones plugged -> PAD falls back to MAIN.
        assert_eq!(renhdrum_game_audio_headphones(dsp, 1), RENHDRUM_OK);
        assert_eq!(
            renhdrum_game_audio_route(dsp, store, RENHDRUM_SND_DEVICE),
            RENHDRUM_ROUTE_MAIN
        );
        assert_eq!(renhdrum_game_audio_headphones(dsp, 0), RENHDRUM_OK);
        assert_eq!(
            renhdrum_game_audio_route(dsp, store, RENHDRUM_SND_DEVICE),
            RENHDRUM_ROUTE_PAD
        );

        // Explicit speaker 0 -> falls back to MAIN; 60 -> PAD returns.
        assert_eq!(renhdrum_dualsense_dsp_set_speaker(dsp, 0), RENHDRUM_OK);
        assert_eq!(
            renhdrum_game_audio_route(dsp, store, RENHDRUM_SND_DEVICE),
            RENHDRUM_ROUTE_MAIN
        );
        assert_eq!(renhdrum_dualsense_dsp_set_speaker(dsp, 60), RENHDRUM_OK);
        assert_eq!(
            renhdrum_game_audio_route(dsp, store, RENHDRUM_SND_DEVICE),
            RENHDRUM_ROUTE_PAD
        );

        // Sync store=OFF for PICKUP, route(NULL store) reads synced DSP config.
        set_opt(store, "dualsense_snd_pickup", RENHDRUM_SND_OFF);
        set_opt(store, "dualsense_snd_alert", RENHDRUM_SND_PAD);
        assert_eq!(renhdrum_game_audio_sync_store(dsp, store), RENHDRUM_OK);
        assert_eq!(
            renhdrum_game_audio_route(dsp, std::ptr::null(), RENHDRUM_SND_PICKUP),
            RENHDRUM_ROUTE_MAIN
        );
        assert_eq!(
            renhdrum_game_audio_route(dsp, std::ptr::null(), RENHDRUM_SND_ALERT),
            RENHDRUM_ROUTE_PAD
        );

        // Push 1500 Hz tone via C ABI and verify USB channel 1 and BT 0x36 Opus output.
        let tone: Vec<f32> = (0..512)
            .map(|i| 0.5 * (TAU * 1500.0 * (i as f64) / 48_000.0).sin() as f32)
            .collect();
        assert_eq!(
            renhdrum_game_audio_push(dsp, 10, RENHDRUM_SND_WEAPON, tone.as_ptr(), 512, 1, 48_000),
            RENHDRUM_OK
        );
        let mut usb4ch = vec![0.0f32; 512 * 4];
        assert_eq!(
            renhdrum_dualsense_dsp_fill_f32(dsp, usb4ch.as_mut_ptr(), 512),
            RENHDRUM_OK
        );
        let ch1_peak = usb4ch
            .chunks_exact(4)
            .map(|f| f[1].abs())
            .fold(0.0f32, f32::max);
        assert!(ch1_peak > 0.25 && ch1_peak <= 0.89, "ch1_peak={ch1_peak}");

        assert_eq!(
            renhdrum_game_audio_push(dsp, 11, RENHDRUM_SND_WEAPON, tone.as_ptr(), 512, 1, 48_000),
            RENHDRUM_OK
        );
        let mut bt36 = [0u8; DS5_BT36_REPORT_SIZE];
        let rc =
            renhdrum_dualsense_dsp_build_bt36_report(dsp, std::ptr::null(), 0, bt36.as_mut_ptr());
        assert_eq!(rc, 1);
        assert_eq!(bt36[142], 0x93);
        assert_eq!(bt36[143], 200);

        // Valve grip DSP never routes to DualSense speaker.
        let grip = renhdrum_valve_grip_dsp_create(100, false);
        assert!(!grip.is_null());
        assert_eq!(
            renhdrum_game_audio_route(grip, store, RENHDRUM_SND_DEVICE),
            RENHDRUM_ROUTE_MAIN
        );

        renhdrum_dualsense_dsp_destroy(grip);
        renhdrum_dualsense_dsp_destroy(dsp);
        renhdrum_store_destroy(store);
    }
}

#[test]
fn speaker_taps_store_sync_silences_taps_and_keeps_game_audio() {
    use renhdrum::renhdrum_dualsense_dsp_set_target;
    unsafe {
        let store = renhdrum_store_create();
        let dsp = renhdrum_dualsense_dsp_create(100, true);
        assert_eq!(renhdrum_dualsense_dsp_set_speaker(dsp, 60), RENHDRUM_OK);
        set_opt(store, "dualsense_speaker_taps", 0);
        assert_eq!(renhdrum_game_audio_sync_store(dsp, store), RENHDRUM_OK);

        assert_eq!(
            renhdrum_dualsense_dsp_set_target(dsp, 0.2, 160.0, 0.7, 320.0, 0.2, 160.0, 0.7, 320.0),
            RENHDRUM_OK
        );
        let mut usb4ch = vec![0.0f32; 512 * 4];
        assert_eq!(
            renhdrum_dualsense_dsp_fill_f32(dsp, usb4ch.as_mut_ptr(), 512),
            RENHDRUM_OK
        );
        assert!(
            usb4ch.chunks_exact(4).all(|f| f[1] == 0.0),
            "speaker taps off via store must silence channel 1"
        );
        let motor_peak = usb4ch
            .chunks_exact(4)
            .map(|f| f[2].abs().max(f[3].abs()))
            .fold(0.0f32, f32::max);
        assert!(motor_peak > 0.05, "motors must stay active");

        // Real game audio still plays when dualsense_speaker_taps=0.
        let tone: Vec<f32> = (0..512)
            .map(|i| 0.5 * (TAU * 1500.0 * (i as f64) / 48_000.0).sin() as f32)
            .collect();
        assert_eq!(
            renhdrum_game_audio_push(dsp, 1, RENHDRUM_SND_WEAPON, tone.as_ptr(), 512, 1, 48_000),
            RENHDRUM_OK
        );
        assert_eq!(
            renhdrum_dualsense_dsp_fill_f32(dsp, usb4ch.as_mut_ptr(), 512),
            RENHDRUM_OK
        );
        let ch1_peak = usb4ch
            .chunks_exact(4)
            .map(|f| f[1].abs())
            .fold(0.0f32, f32::max);
        assert!(
            ch1_peak > 0.2,
            "game audio must still play, ch1_peak={ch1_peak}"
        );

        renhdrum_dualsense_dsp_destroy(dsp);
        renhdrum_store_destroy(store);
    }
}
