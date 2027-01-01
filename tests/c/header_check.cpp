#include "renhdrum.h"

int main() {
    RenHdcTriggerDirector *dir = renhdrum_trigger_director_create();
    if (!dir) return 2;
    renhdrum_trigger_director_intent(dir, 0, RENHDRUM_INTENT_MENU, 0.0f, 0u);
    {
        uint16_t xb_lv = 0;
        renhdrum_trigger_director_item(dir, 1, RENHDRUM_ITEM_KART);
        renhdrum_trigger_director_racing(dir, 0.5f, 1, true, 10u);
        (void)renhdrum_trigger_director_tick_xbox(dir, 1, 10u, &xb_lv);
    }
    if (renhdrum_trigger_owner_set(dir, 0, RENHDRUM_TRIGGER_OWNER_EXTERNAL) != RENHDRUM_OK) return 3;
    renhdrum_trigger_director_destroy(dir);
    if (RENHDRUM_CHECK_ABI() != RENHDRUM_OK) return 4;
    if (renhdrum_report_write(nullptr) != RENHDRUM_ERR_NULL_PTR) return 5;
    {
        RenHdcStore *store = renhdrum_store_create();
        RenHdcDualSenseDsp *dsp = renhdrum_dualsense_dsp_create(100, false);
        const float mono[2] = {0.0f, 0.0f};
        if (store && dsp) {
            (void)RENHDRUM_OPT_NEEDS_GAME_AUDIO;
            (void)renhdrum_game_audio_route(dsp, store, RENHDRUM_SND_ALERT);
            (void)renhdrum_game_audio_sync_store(dsp, store);
            (void)renhdrum_game_audio_headphones(dsp, 1);
            (void)renhdrum_game_audio_push(dsp, 2u, RENHDRUM_SND_HIT, mono, 2u, 1, 48000);
        }
        renhdrum_dualsense_dsp_destroy(dsp);
        renhdrum_store_destroy(store);
    }
    {
        RenHdcSoundTable *tbl = renhdrum_sound_table_create();
        const uint8_t bad_bars[4] = {0, 0, 0, 0};
        const uint8_t bad_wave[16] = {0};
        char name_buf[32];
        if (!tbl) return 3;
        (void)renhdrum_sound_table_add_bars(tbl, bad_bars, sizeof(bad_bars));
        (void)renhdrum_sound_table_set_rules(tbl, "Item_=PICKUP\n");
        (void)renhdrum_sound_table_classify_wave(tbl, bad_wave, sizeof(bad_wave));
        (void)renhdrum_sound_table_name_of(tbl, 0u, name_buf, sizeof(name_buf));
        renhdrum_sound_table_destroy(tbl);
    }
    {
        RenHdcConfig cfg{};
        RenHdcXboxRumble *xb = renhdrum_xbox_rumble_create_motors(false, 4);
        (void)cfg.xbox_trigger_rumble_off;
        if (!xb) return 4;
        if (renhdrum_xbox_rumble_set_trigger_rumble(xb, false) != RENHDRUM_OK) return 5;
        renhdrum_xbox_rumble_destroy(xb);
    }
    {
        RenHdcTriTrigger *tri = renhdrum_tri_trigger_create();
        if (!tri) return 6;
        if (renhdrum_tri_trigger_set_xbox_enabled(tri, false) != RENHDRUM_OK) return 7;
        if (renhdrum_tri_trigger_set_xbox_enabled(tri, true) != RENHDRUM_OK) return 8;
        renhdrum_tri_trigger_destroy(tri);
    }
    {
        int32_t cnt = 0;
        int32_t stride = 0;
        const RenHdcSupportedDevice *devs = renhdrum_supported_devices(&cnt, &stride);
        if (!devs) return 9;
        if (cnt <= 0) return 10;
        if (stride != (int32_t)sizeof(RenHdcSupportedDevice)) return 11;
        if ((renhdrum_device_capabilities(0x054C, 0x0CE6) & RENHDRUM_CAP_AUDIO_HAPTICS) == 0) return 12;
        (void)RENHDRUM_FX_IMP_LIGHT_TAP;
        (void)RENHDRUM_FX_MOMENT_CHARGE;
        (void)RENHDRUM_FX_MOMENT_SPLASH;
        (void)RENHDRUM_FX_MOMENT_CLOTH;
        (void)RENHDRUM_FX_MOMENT_BLAST;
        (void)RENHDRUM_FX_MOMENT_FIRE;
        (void)RENHDRUM_FX_MOMENT;
        (void)RENHDRUM_FX_LOOP_HAIL;
        if (RENHDRUM_FX_KIND_COUNT != 40u) return 13;
        if (RENHDRUM_FX_LOOP_COUNT != 9u) return 14;
        {
            uint16_t xlv = 0;
            int32_t xeffects[6] = {
                RENHDRUM_XTRG_BOW_TENSION, RENHDRUM_XTRG_BOW_RELEASE, RENHDRUM_XTRG_WEAPON_DETENT,
                RENHDRUM_XTRG_SPRING_COIL, RENHDRUM_XTRG_JETPACK_VACUUM, RENHDRUM_XTRG_CONTINUOUS_GRIP
            };
            if (renhdrum_xbox_trigger_effect(xeffects[0], 0.5f, 100u, &xlv) != RENHDRUM_OK) return 15;
            if (renhdrum_xbox_trigger_effect(xeffects[5], 1.0f, 3000u, &xlv) != RENHDRUM_OK || xlv != 0u) return 16;
        }
        {
            RenHdcTouchInfo ti{};
            float z[64]{};
            RenHdcDualSenseDsp *tdsp = renhdrum_dualsense_dsp_create(100, false);
            if (!tdsp) return 17;
            if (renhdrum_touch_look(z, 64u, &ti) != RENHDRUM_OK) return 18;
            if (renhdrum_dualsense_dsp_touch_hit(tdsp, &ti, 400, 0.0f) != 0) return 19;
            if (renhdrum_dualsense_dsp_touch_push(tdsp, 1, z, 64u) != 0) return 20;
            renhdrum_dualsense_dsp_touch_reset(tdsp);
            if (renhdrum_dualsense_dsp_set_game_speaker(tdsp, 1) != RENHDRUM_OK) return 21;
            if (renhdrum_dualsense_dsp_set_game_speaker(tdsp, 0) != RENHDRUM_OK) return 22;
            renhdrum_dualsense_dsp_destroy(tdsp);
        }
    }
    return renhdrum_version() == 0 ? 1 : 0;
}
