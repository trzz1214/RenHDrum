#include "renhdrum.h"

int main(void) {
    RenHdcDeviceInfo info;
    RenHdSideSample dl, dr;
    info.struct_size = (uint32_t)sizeof(info);
    if (!RENHDRUM_ABI_COMPATIBLE(renhdrum_version())) return 2;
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
    return renhdrum_version() == 0 ? 1 : 0;
}
