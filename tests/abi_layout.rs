//! Layout of the public C structs on 64-bit targets. The same numbers are asserted from C in tests/c/abi_layout.c.
#![cfg(target_pointer_width = "64")]

use renhdrum::device::{RenHdcDeviceInfo, RenHdcSupportedDevice};
use renhdrum::*;
use std::mem::{offset_of, size_of};

#[test]
fn public_struct_layout_is_frozen() {
    assert_eq!(size_of::<RenHdcSettings>(), 32);
    assert_eq!(offset_of!(RenHdcSettings, enabled), 0);
    assert_eq!(offset_of!(RenHdcSettings, usb_interval_ms), 4);
    assert_eq!(offset_of!(RenHdcSettings, bluetooth_level), 8);
    assert_eq!(offset_of!(RenHdcSettings, usb_auto_slow), 12);
    assert_eq!(offset_of!(RenHdcSettings, sync_to_input), 13);
    assert_eq!(offset_of!(RenHdcSettings, click_pulse), 14);
    assert_eq!(offset_of!(RenHdcSettings, sync_bluetooth), 15);
    assert_eq!(offset_of!(RenHdcSettings, usb_no_queue), 16);
    assert_eq!(offset_of!(RenHdcSettings, usb_pause_ms), 20);
    assert_eq!(offset_of!(RenHdcSettings, envelope_5ms), 24);
    assert_eq!(offset_of!(RenHdcSettings, frequency_in_packet), 25);
    assert_eq!(offset_of!(RenHdcSettings, frequency_both_bands), 26);
    assert_eq!(offset_of!(RenHdcSettings, bt_after_input), 27);
    assert_eq!(offset_of!(RenHdcSettings, crisp_notes), 28);
    assert_eq!(offset_of!(RenHdcSettings, bt_crisp_notes), 29);
    assert_eq!(offset_of!(RenHdcSettings, bt_fast), 30);
    assert_eq!(size_of::<RenHdcConfig>(), 48);
    assert_eq!(offset_of!(RenHdcConfig, enable_hd_rumble), 0);
    assert_eq!(offset_of!(RenHdcConfig, hd_rumble_usb_interval_ms), 4);
    assert_eq!(offset_of!(RenHdcConfig, hd_rumble_bluetooth_level), 8);
    assert_eq!(offset_of!(RenHdcConfig, hd_rumble_usb_auto_slow), 12);
    assert_eq!(
        offset_of!(RenHdcConfig, hd_rumble_experimental_usb_no_queue),
        13
    );
    assert_eq!(
        offset_of!(RenHdcConfig, hd_rumble_experimental_envelope_5ms),
        14
    );
    assert_eq!(
        offset_of!(RenHdcConfig, hd_rumble_experimental_frequency_in_packet),
        15
    );
    assert_eq!(
        offset_of!(RenHdcConfig, hd_rumble_experimental_frequency_both_bands),
        16
    );
    assert_eq!(
        offset_of!(RenHdcConfig, hd_rumble_experimental_bt_after_input),
        17
    );
    assert_eq!(offset_of!(RenHdcConfig, hd_rumble_experimental_bt_fast), 18);
    assert_eq!(
        offset_of!(RenHdcConfig, hd_rumble_experimental_crisp_notes),
        19
    );
    assert_eq!(
        offset_of!(RenHdcConfig, hd_rumble_experimental_bt_crisp_notes),
        20
    );
    assert_eq!(
        offset_of!(RenHdcConfig, hd_rumble_experimental_sync_to_input),
        21
    );
    assert_eq!(
        offset_of!(RenHdcConfig, hd_rumble_experimental_click_pulse),
        22
    );
    assert_eq!(
        offset_of!(RenHdcConfig, hd_rumble_experimental_sync_bluetooth),
        23
    );
    assert_eq!(offset_of!(RenHdcConfig, hd_rumble_sync_auto_slow), 24);
    assert_eq!(offset_of!(RenHdcConfig, strong_rumble), 28);
    assert_eq!(offset_of!(RenHdcConfig, weak_rumble), 32);
    assert_eq!(offset_of!(RenHdcConfig, enable_rumble), 36);
    assert_eq!(offset_of!(RenHdcConfig, enable_adaptive_triggers), 37);
    assert_eq!(offset_of!(RenHdcConfig, enable_dualsense_haptics), 38);
    assert_eq!(offset_of!(RenHdcConfig, dualsense_haptics_volume), 40);
    assert_eq!(offset_of!(RenHdcConfig, dualsense_crisp_notes), 44);
    assert_eq!(offset_of!(RenHdcConfig, dualsense_bt_crisp_notes), 45);
    assert_eq!(offset_of!(RenHdcConfig, dualsense_hd_haptics_off), 46);
    assert_eq!(offset_of!(RenHdcConfig, xbox_trigger_rumble_off), 47);
    assert_eq!(size_of::<RenHdSideSample>(), 16);
    assert_eq!(offset_of!(RenHdSideSample, amp_low), 0);
    assert_eq!(offset_of!(RenHdSideSample, freq_low), 4);
    assert_eq!(offset_of!(RenHdSideSample, amp_high), 8);
    assert_eq!(offset_of!(RenHdSideSample, freq_high), 12);
    assert_eq!(size_of::<RenHdClickSide>(), 36);
    assert_eq!(offset_of!(RenHdClickSide, kind), 0);
    assert_eq!(offset_of!(RenHdClickSide, res_high_code), 4);
    assert_eq!(offset_of!(RenHdClickSide, res_low_code), 8);
    assert_eq!(offset_of!(RenHdClickSide, pulse1_code), 12);
    assert_eq!(offset_of!(RenHdClickSide, pulse2_code), 16);
    assert_eq!(offset_of!(RenHdClickSide, res_high_off), 20);
    assert_eq!(offset_of!(RenHdClickSide, res_low_off), 21);
    assert_eq!(offset_of!(RenHdClickSide, pulse1_off), 22);
    assert_eq!(offset_of!(RenHdClickSide, pulse2_off), 23);
    assert_eq!(offset_of!(RenHdClickSide, amp7), 24);
    assert_eq!(offset_of!(RenHdClickSide, freq7), 28);
    assert_eq!(offset_of!(RenHdClickSide, freq_is_high), 32);
    assert_eq!(size_of::<RenHdcOption>(), 72);
    assert_eq!(offset_of!(RenHdcOption, key), 0);
    assert_eq!(offset_of!(RenHdcOption, label), 8);
    assert_eq!(offset_of!(RenHdcOption, help), 16);
    assert_eq!(offset_of!(RenHdcOption, choices), 24);
    assert_eq!(offset_of!(RenHdcOption, kind), 32);
    assert_eq!(offset_of!(RenHdcOption, def), 48);
    assert_eq!(offset_of!(RenHdcOption, devices), 52);
    assert_eq!(offset_of!(RenHdcOption, tier), 56);
    assert_eq!(offset_of!(RenHdcOption, link), 60);
    assert_eq!(offset_of!(RenHdcOption, requires), 64);
    assert_eq!(offset_of!(RenHdcOption, flags), 68);
    assert_eq!(size_of::<RenHdcDeviceInfo>(), 16);
    assert_eq!(offset_of!(RenHdcDeviceInfo, struct_size), 0);
    assert_eq!(offset_of!(RenHdcDeviceInfo, family), 4);
    assert_eq!(offset_of!(RenHdcDeviceInfo, flags), 8);
    assert_eq!(offset_of!(RenHdcDeviceInfo, steam_grip_format), 12);
    assert_eq!(size_of::<RenHdcSupportedDevice>(), 24);
    assert_eq!(offset_of!(RenHdcSupportedDevice, vid), 0);
    assert_eq!(offset_of!(RenHdcSupportedDevice, pid), 2);
    assert_eq!(offset_of!(RenHdcSupportedDevice, family), 4);
    assert_eq!(offset_of!(RenHdcSupportedDevice, actuator), 8);
    assert_eq!(offset_of!(RenHdcSupportedDevice, capabilities), 12);
    assert_eq!(offset_of!(RenHdcSupportedDevice, name), 16);
    assert_eq!(size_of::<RenHdcTouchInfo>(), 24);
    assert_eq!(offset_of!(RenHdcTouchInfo, low), 0);
    assert_eq!(offset_of!(RenHdcTouchInfo, hz), 4);
    assert_eq!(offset_of!(RenHdcTouchInfo, tail_ms), 8);
    assert_eq!(offset_of!(RenHdcTouchInfo, hit_ms), 12);
    assert_eq!(offset_of!(RenHdcTouchInfo, sound), 16);
    assert_eq!(offset_of!(RenHdcTouchInfo, grain), 20);
}
