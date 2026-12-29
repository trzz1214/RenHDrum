/* Layout of the public structs on 64-bit targets. The same numbers are asserted from Rust in tests/abi_layout.rs. */
#include <stddef.h>
#include "renhdrum.h"

_Static_assert(sizeof(void *) == 8, "64-bit only");

_Static_assert(sizeof(RenHdcSettings) == 32, "RenHdcSettings size");
_Static_assert(offsetof(RenHdcSettings, enabled) == 0, "RenHdcSettings.enabled");
_Static_assert(offsetof(RenHdcSettings, usb_interval_ms) == 4, "RenHdcSettings.usb_interval_ms");
_Static_assert(offsetof(RenHdcSettings, bluetooth_level) == 8, "RenHdcSettings.bluetooth_level");
_Static_assert(offsetof(RenHdcSettings, usb_auto_slow) == 12, "RenHdcSettings.usb_auto_slow");
_Static_assert(offsetof(RenHdcSettings, sync_to_input) == 13, "RenHdcSettings.sync_to_input");
_Static_assert(offsetof(RenHdcSettings, click_pulse) == 14, "RenHdcSettings.click_pulse");
_Static_assert(offsetof(RenHdcSettings, sync_bluetooth) == 15, "RenHdcSettings.sync_bluetooth");
_Static_assert(offsetof(RenHdcSettings, usb_no_queue) == 16, "RenHdcSettings.usb_no_queue");
_Static_assert(offsetof(RenHdcSettings, usb_pause_ms) == 20, "RenHdcSettings.usb_pause_ms");
_Static_assert(offsetof(RenHdcSettings, envelope_5ms) == 24, "RenHdcSettings.envelope_5ms");
_Static_assert(offsetof(RenHdcSettings, frequency_in_packet) == 25, "RenHdcSettings.frequency_in_packet");
_Static_assert(offsetof(RenHdcSettings, frequency_both_bands) == 26, "RenHdcSettings.frequency_both_bands");
_Static_assert(offsetof(RenHdcSettings, bt_after_input) == 27, "RenHdcSettings.bt_after_input");
_Static_assert(offsetof(RenHdcSettings, crisp_notes) == 28, "RenHdcSettings.crisp_notes");
_Static_assert(offsetof(RenHdcSettings, bt_crisp_notes) == 29, "RenHdcSettings.bt_crisp_notes");
_Static_assert(offsetof(RenHdcSettings, bt_fast) == 30, "RenHdcSettings.bt_fast");

_Static_assert(sizeof(RenHdcConfig) == 48, "RenHdcConfig size");
_Static_assert(offsetof(RenHdcConfig, enable_hd_rumble) == 0, "RenHdcConfig.enable_hd_rumble");
_Static_assert(offsetof(RenHdcConfig, hd_rumble_usb_interval_ms) == 4, "RenHdcConfig.hd_rumble_usb_interval_ms");
_Static_assert(offsetof(RenHdcConfig, hd_rumble_bluetooth_level) == 8, "RenHdcConfig.hd_rumble_bluetooth_level");
_Static_assert(offsetof(RenHdcConfig, hd_rumble_usb_auto_slow) == 12, "RenHdcConfig.hd_rumble_usb_auto_slow");
_Static_assert(offsetof(RenHdcConfig, hd_rumble_experimental_usb_no_queue) == 13, "RenHdcConfig.hd_rumble_experimental_usb_no_queue");
_Static_assert(offsetof(RenHdcConfig, hd_rumble_experimental_envelope_5ms) == 14, "RenHdcConfig.hd_rumble_experimental_envelope_5ms");
_Static_assert(offsetof(RenHdcConfig, hd_rumble_experimental_frequency_in_packet) == 15, "RenHdcConfig.hd_rumble_experimental_frequency_in_packet");
_Static_assert(offsetof(RenHdcConfig, hd_rumble_experimental_frequency_both_bands) == 16, "RenHdcConfig.hd_rumble_experimental_frequency_both_bands");
_Static_assert(offsetof(RenHdcConfig, hd_rumble_experimental_bt_after_input) == 17, "RenHdcConfig.hd_rumble_experimental_bt_after_input");
_Static_assert(offsetof(RenHdcConfig, hd_rumble_experimental_bt_fast) == 18, "RenHdcConfig.hd_rumble_experimental_bt_fast");
_Static_assert(offsetof(RenHdcConfig, hd_rumble_experimental_crisp_notes) == 19, "RenHdcConfig.hd_rumble_experimental_crisp_notes");
_Static_assert(offsetof(RenHdcConfig, hd_rumble_experimental_bt_crisp_notes) == 20, "RenHdcConfig.hd_rumble_experimental_bt_crisp_notes");
_Static_assert(offsetof(RenHdcConfig, hd_rumble_experimental_sync_to_input) == 21, "RenHdcConfig.hd_rumble_experimental_sync_to_input");
_Static_assert(offsetof(RenHdcConfig, hd_rumble_experimental_click_pulse) == 22, "RenHdcConfig.hd_rumble_experimental_click_pulse");
_Static_assert(offsetof(RenHdcConfig, hd_rumble_experimental_sync_bluetooth) == 23, "RenHdcConfig.hd_rumble_experimental_sync_bluetooth");
_Static_assert(offsetof(RenHdcConfig, hd_rumble_sync_auto_slow) == 24, "RenHdcConfig.hd_rumble_sync_auto_slow");
_Static_assert(offsetof(RenHdcConfig, strong_rumble) == 28, "RenHdcConfig.strong_rumble");
_Static_assert(offsetof(RenHdcConfig, weak_rumble) == 32, "RenHdcConfig.weak_rumble");
_Static_assert(offsetof(RenHdcConfig, enable_rumble) == 36, "RenHdcConfig.enable_rumble");
_Static_assert(offsetof(RenHdcConfig, enable_adaptive_triggers) == 37, "RenHdcConfig.enable_adaptive_triggers");
_Static_assert(offsetof(RenHdcConfig, enable_dualsense_haptics) == 38, "RenHdcConfig.enable_dualsense_haptics");
_Static_assert(offsetof(RenHdcConfig, dualsense_haptics_volume) == 40, "RenHdcConfig.dualsense_haptics_volume");
_Static_assert(offsetof(RenHdcConfig, dualsense_crisp_notes) == 44, "RenHdcConfig.dualsense_crisp_notes");
_Static_assert(offsetof(RenHdcConfig, dualsense_bt_crisp_notes) == 45, "RenHdcConfig.dualsense_bt_crisp_notes");
_Static_assert(offsetof(RenHdcConfig, dualsense_hd_haptics_off) == 46, "RenHdcConfig.dualsense_hd_haptics_off");
_Static_assert(offsetof(RenHdcConfig, xbox_trigger_rumble_off) == 47, "RenHdcConfig.xbox_trigger_rumble_off");

_Static_assert(sizeof(RenHdSideSample) == 16, "RenHdSideSample size");
_Static_assert(offsetof(RenHdSideSample, amp_low) == 0, "RenHdSideSample.amp_low");
_Static_assert(offsetof(RenHdSideSample, freq_low) == 4, "RenHdSideSample.freq_low");
_Static_assert(offsetof(RenHdSideSample, amp_high) == 8, "RenHdSideSample.amp_high");
_Static_assert(offsetof(RenHdSideSample, freq_high) == 12, "RenHdSideSample.freq_high");

_Static_assert(sizeof(RenHdClickSide) == 36, "RenHdClickSide size");
_Static_assert(offsetof(RenHdClickSide, kind) == 0, "RenHdClickSide.kind");
_Static_assert(offsetof(RenHdClickSide, res_high_code) == 4, "RenHdClickSide.res_high_code");
_Static_assert(offsetof(RenHdClickSide, res_low_code) == 8, "RenHdClickSide.res_low_code");
_Static_assert(offsetof(RenHdClickSide, pulse1_code) == 12, "RenHdClickSide.pulse1_code");
_Static_assert(offsetof(RenHdClickSide, pulse2_code) == 16, "RenHdClickSide.pulse2_code");
_Static_assert(offsetof(RenHdClickSide, res_high_off) == 20, "RenHdClickSide.res_high_off");
_Static_assert(offsetof(RenHdClickSide, res_low_off) == 21, "RenHdClickSide.res_low_off");
_Static_assert(offsetof(RenHdClickSide, pulse1_off) == 22, "RenHdClickSide.pulse1_off");
_Static_assert(offsetof(RenHdClickSide, pulse2_off) == 23, "RenHdClickSide.pulse2_off");
_Static_assert(offsetof(RenHdClickSide, amp7) == 24, "RenHdClickSide.amp7");
_Static_assert(offsetof(RenHdClickSide, freq7) == 28, "RenHdClickSide.freq7");
_Static_assert(offsetof(RenHdClickSide, freq_is_high) == 32, "RenHdClickSide.freq_is_high");

_Static_assert(sizeof(RenHdcOption) == 72, "RenHdcOption size");
_Static_assert(offsetof(RenHdcOption, key) == 0, "RenHdcOption.key");
_Static_assert(offsetof(RenHdcOption, label) == 8, "RenHdcOption.label");
_Static_assert(offsetof(RenHdcOption, help) == 16, "RenHdcOption.help");
_Static_assert(offsetof(RenHdcOption, choices) == 24, "RenHdcOption.choices");
_Static_assert(offsetof(RenHdcOption, kind) == 32, "RenHdcOption.kind");
_Static_assert(offsetof(RenHdcOption, def) == 48, "RenHdcOption.def");
_Static_assert(offsetof(RenHdcOption, devices) == 52, "RenHdcOption.devices");
_Static_assert(offsetof(RenHdcOption, tier) == 56, "RenHdcOption.tier");
_Static_assert(offsetof(RenHdcOption, link) == 60, "RenHdcOption.link");
_Static_assert(offsetof(RenHdcOption, requires_row) == 64, "RenHdcOption.requires_row");
_Static_assert(offsetof(RenHdcOption, flags) == 68, "RenHdcOption.flags");

_Static_assert(sizeof(RenHdcDeviceInfo) == 16, "RenHdcDeviceInfo size");
_Static_assert(offsetof(RenHdcDeviceInfo, struct_size) == 0, "RenHdcDeviceInfo.struct_size");
_Static_assert(offsetof(RenHdcDeviceInfo, family) == 4, "RenHdcDeviceInfo.family");
_Static_assert(offsetof(RenHdcDeviceInfo, flags) == 8, "RenHdcDeviceInfo.flags");
_Static_assert(offsetof(RenHdcDeviceInfo, steam_grip_format) == 12, "RenHdcDeviceInfo.steam_grip_format");

_Static_assert(sizeof(RenHdcSupportedDevice) == 24, "RenHdcSupportedDevice size");
_Static_assert(offsetof(RenHdcSupportedDevice, vid) == 0, "RenHdcSupportedDevice.vid");
_Static_assert(offsetof(RenHdcSupportedDevice, pid) == 2, "RenHdcSupportedDevice.pid");
_Static_assert(offsetof(RenHdcSupportedDevice, family) == 4, "RenHdcSupportedDevice.family");
_Static_assert(offsetof(RenHdcSupportedDevice, actuator) == 8, "RenHdcSupportedDevice.actuator");
_Static_assert(offsetof(RenHdcSupportedDevice, capabilities) == 12, "RenHdcSupportedDevice.capabilities");
_Static_assert(offsetof(RenHdcSupportedDevice, name) == 16, "RenHdcSupportedDevice.name");

_Static_assert(sizeof(RenHdcTouchInfo) == 24, "RenHdcTouchInfo size");
_Static_assert(offsetof(RenHdcTouchInfo, low) == 0, "RenHdcTouchInfo.low");
_Static_assert(offsetof(RenHdcTouchInfo, hz) == 4, "RenHdcTouchInfo.hz");
_Static_assert(offsetof(RenHdcTouchInfo, tail_ms) == 8, "RenHdcTouchInfo.tail_ms");
_Static_assert(offsetof(RenHdcTouchInfo, hit_ms) == 12, "RenHdcTouchInfo.hit_ms");
_Static_assert(offsetof(RenHdcTouchInfo, sound) == 16, "RenHdcTouchInfo.sound");
_Static_assert(offsetof(RenHdcTouchInfo, grain) == 20, "RenHdcTouchInfo.grain");

int main(void) { return 0; }
