#include "renhdrum.h"
#include <stddef.h>

int main(void) {
    RenHdcDeviceInfo info;
    RenHdSideSample dl, dr;
    info.struct_size = (uint32_t)sizeof(info);
    if (!RENHDRUM_ABI_COMPATIBLE(renhdrum_version())) return 2;
    if (RENHDRUM_CHECK_ABI() != RENHDRUM_OK) return 40;
    if (renhdrum_report_write(NULL) != RENHDRUM_ERR_NULL_PTR) return 47;
    if (renhdrum_check_abi(RENHDRUM_VERSION, 47u, (uint32_t)sizeof(RenHdcSettings), (uint32_t)sizeof(RenHdcOption),
                           (uint32_t)sizeof(RenHdcDeviceInfo)) != RENHDRUM_ERR_ABI_MISMATCH) return 41;
    {
        RenHdcTriggerDirector *od = renhdrum_trigger_director_create();
        uint8_t o11[11];
        if (!od) return 42;
        if (renhdrum_trigger_owner_set(od, 1, RENHDRUM_TRIGGER_OWNER_EXTERNAL) != RENHDRUM_OK) return 43;
        if (renhdrum_trigger_owner_set(od, 2, RENHDRUM_TRIGGER_OWNER_EXTERNAL) != RENHDRUM_ERR_INVALID_ARG) return 44;
        if (renhdrum_trigger_owner_set(NULL, 0, RENHDRUM_TRIGGER_OWNER_RENHDRUM) != RENHDRUM_ERR_NULL_PTR) return 45;
        renhdrum_trigger_director_item(od, 1, RENHDRUM_ITEM_BOW);
        renhdrum_trigger_director_intent(od, 1, RENHDRUM_INTENT_DRAW, 0.5f, 10u);
        if (renhdrum_trigger_director_tick(od, 1, 10u, o11) != 0) return 46;
        renhdrum_trigger_director_destroy(od);
    }
    if (renhdrum_device_classify(0x057E, 0x2073, &info) != RENHDRUM_CLAIM_UNSUPPORTED_DEVICE) return 3;
    if (renhdrum_claim_status_text(RENHDRUM_CLAIM_NO_HD_WRITE) == 0) return 4;
    if (renhdrum_demo_sample(RENHDRUM_DEMO_TECH_SHOW, 75u, &dl, &dr) != 1) return 5;
    {
        RenHdcTriggerDirector *dir = renhdrum_trigger_director_create();
        uint8_t out11[11];
        if (dir == 0) return 6;
        renhdrum_trigger_director_item(dir, 1, RENHDRUM_ITEM_BOW);
        renhdrum_trigger_director_intent(dir, 1, RENHDRUM_INTENT_DRAW, 0.5f, 10u);
        (void)renhdrum_trigger_director_tick(dir, 1, 10u, out11);
        {
            uint16_t xb_lv = 0;
            renhdrum_trigger_director_item(dir, 1, RENHDRUM_ITEM_KART);
            renhdrum_trigger_director_racing(dir, 0.5f, 1, true, 10u);
            (void)renhdrum_trigger_director_tick_xbox(dir, 1, 10u, &xb_lv);
        }
        renhdrum_trigger_director_destroy(dir);
    }
    {
        RenHdcStore *store = renhdrum_store_create();
        RenHdcDualSenseDsp *dsp = renhdrum_dualsense_dsp_create(100, true);
        float pcm[4] = {0.1f, 0.2f, 0.1f, 0.2f};
        uint32_t game_audio_flag = RENHDRUM_OPT_NEEDS_GAME_AUDIO;
        (void)game_audio_flag;
        if (store && dsp) {
            int32_t r = renhdrum_game_audio_route(dsp, store, RENHDRUM_SND_DEVICE);
            if ((r & (RENHDRUM_ROUTE_MAIN | RENHDRUM_ROUTE_PAD)) == 0) return 7;
            if (renhdrum_game_audio_sync_store(dsp, store) != RENHDRUM_OK) return 8;
            if (renhdrum_game_audio_headphones(dsp, 0) != RENHDRUM_OK) return 9;
            if (renhdrum_game_audio_push(dsp, 1u, RENHDRUM_SND_WEAPON, pcm, 2u, 2, 48000) != RENHDRUM_OK) return 10;
        }
        renhdrum_dualsense_dsp_destroy(dsp);
        renhdrum_store_destroy(store);
    }
    {
        RenHdcSoundTable *tbl = renhdrum_sound_table_create();
        const uint8_t bad_bars[4] = {0, 0, 0, 0};
        const uint8_t bad_wave[16] = {0};
        char name_buf[32];
        if (tbl == 0) return 11;
        if (renhdrum_sound_table_add_bars(tbl, bad_bars, sizeof(bad_bars)) >= 0) return 12;
        if (renhdrum_sound_table_set_rules(tbl, "Weapon_Range_=WEAPON\n") != 1) return 13;
        if (renhdrum_sound_table_classify_wave(tbl, bad_wave, sizeof(bad_wave)) != RENHDRUM_SND_NONE) return 14;
        if (renhdrum_sound_table_name_of(tbl, 0x12345678u, name_buf, sizeof(name_buf)) != 0) return 15;
        renhdrum_sound_table_destroy(tbl);
    }
    {
        RenHdcConfig cfg = {0};
        RenHdcXboxRumble *xb = renhdrum_xbox_rumble_create_motors(false, 4);
        (void)cfg.xbox_trigger_rumble_off;
        if (xb == 0) return 16;
        if (renhdrum_xbox_rumble_set_trigger_rumble(xb, false) != RENHDRUM_OK) return 17;
        if (renhdrum_xbox_rumble_set_trigger_rumble(xb, true) != RENHDRUM_OK) return 18;
        renhdrum_xbox_rumble_destroy(xb);
    }
    {
        RenHdcTriTrigger *tri = renhdrum_tri_trigger_create();
        if (tri == 0) return 19;
        if (renhdrum_tri_trigger_set_xbox_enabled(tri, false) != RENHDRUM_OK) return 20;
        if (renhdrum_tri_trigger_set_xbox_enabled(tri, true) != RENHDRUM_OK) return 21;
        renhdrum_tri_trigger_destroy(tri);
    }
    {
        int32_t cnt = 0;
        int32_t stride = 0;
        const RenHdcSupportedDevice *devs = renhdrum_supported_devices(&cnt, &stride);
        if (devs == 0) return 22;
        if (cnt <= 0) return 23;
        if (stride != (int32_t)sizeof(RenHdcSupportedDevice)) return 24;
        if ((renhdrum_device_capabilities(0x054C, 0x0CE6) & RENHDRUM_CAP_AUDIO_HAPTICS) == 0) return 25;
    }
    {
        RenHdcConfig cfg_zero = {0};
        RenHdcConfig cfg_ff = {0};
        RenHdcSettings s_zero = {0};
        RenHdcSettings s_ff = {0};
        unsigned char *bytes = (unsigned char *)&cfg_ff;
        /* Byte 47 of the 48-byte RenHdcConfig is xbox_trigger_rumble_off.
           Setting it to 0xFF simulates an uninitialized trailing byte: it decodes
           as xbox_trigger_rumble_off = true, so hosts must zero-init RenHdcConfig.
           renhdrum_settings_resolve must still return OK and leave RenHdcSettings intact. */
        if (sizeof(RenHdcConfig) != 48u) return 26;
        if (offsetof(RenHdcConfig, xbox_trigger_rumble_off) != 47u) return 27;
        bytes[47] = 0xFFu;
        if (renhdrum_settings_resolve(&cfg_zero, &s_zero) != RENHDRUM_OK) return 28;
        if (renhdrum_settings_resolve(&cfg_ff, &s_ff) != RENHDRUM_OK) return 29;
        if (s_zero.enabled != s_ff.enabled ||
            s_zero.usb_interval_ms != s_ff.usb_interval_ms ||
            s_zero.bluetooth_level != s_ff.bluetooth_level ||
            s_zero.usb_auto_slow != s_ff.usb_auto_slow ||
            s_zero.sync_to_input != s_ff.sync_to_input ||
            s_zero.click_pulse != s_ff.click_pulse ||
            s_zero.sync_bluetooth != s_ff.sync_bluetooth ||
            s_zero.usb_no_queue != s_ff.usb_no_queue ||
            s_zero.usb_pause_ms != s_ff.usb_pause_ms ||
            s_zero.envelope_5ms != s_ff.envelope_5ms ||
            s_zero.frequency_in_packet != s_ff.frequency_in_packet ||
            s_zero.frequency_both_bands != s_ff.frequency_both_bands ||
            s_zero.bt_after_input != s_ff.bt_after_input ||
            s_zero.crisp_notes != s_ff.crisp_notes ||
            s_zero.bt_crisp_notes != s_ff.bt_crisp_notes ||
            s_zero.bt_fast != s_ff.bt_fast) return 30;
        (void)RENHDRUM_FX_IMP_LIGHT_TAP;
        (void)RENHDRUM_FX_MOMENT_CHARGE;
        (void)RENHDRUM_FX_MOMENT_SPLASH;
        (void)RENHDRUM_FX_MOMENT_CLOTH;
        (void)RENHDRUM_FX_MOMENT_BLAST;
        (void)RENHDRUM_FX_MOMENT_FIRE;
        (void)RENHDRUM_FX_MOMENT;
        (void)RENHDRUM_FX_LOOP_HAIL;
        if (RENHDRUM_FX_KIND_COUNT != 40u) return 48;
        if (RENHDRUM_FX_LOOP_COUNT != 9u) return 49;
        {
            uint16_t xlv = 0;
            int32_t xeffects[6] = {
                RENHDRUM_XTRG_BOW_TENSION, RENHDRUM_XTRG_BOW_RELEASE, RENHDRUM_XTRG_WEAPON_DETENT,
                RENHDRUM_XTRG_SPRING_COIL, RENHDRUM_XTRG_JETPACK_VACUUM, RENHDRUM_XTRG_CONTINUOUS_GRIP
            };
            if (renhdrum_xbox_trigger_effect(xeffects[0], 0.5f, 100u, &xlv) != RENHDRUM_OK) return 50;
            if (renhdrum_xbox_trigger_effect(xeffects[5], 1.0f, 3000u, &xlv) != RENHDRUM_OK || xlv != 0u) return 51;
        }
        {
            RenHdcTouchInfo ti = {0};
            float z[64] = {0};
            RenHdcDualSenseDsp *tdsp = renhdrum_dualsense_dsp_create(100, false);
            if (!tdsp) return 52;
            if (renhdrum_touch_look(z, 64u, &ti) != RENHDRUM_OK) return 53;
            if (renhdrum_dualsense_dsp_touch_hit(tdsp, &ti, 400, 0.0f) != 0) return 54;
            if (renhdrum_dualsense_dsp_touch_push(tdsp, 1, z, 64u) != 0) return 55;
            renhdrum_dualsense_dsp_touch_reset(tdsp);
            if (renhdrum_dualsense_dsp_set_game_speaker(tdsp, 1) != RENHDRUM_OK) return 56;
            if (renhdrum_dualsense_dsp_set_game_speaker(tdsp, 0) != RENHDRUM_OK) return 57;
            renhdrum_dualsense_dsp_destroy(tdsp);
        }
    }
    return renhdrum_version() == 0 ? 1 : 0;
}
