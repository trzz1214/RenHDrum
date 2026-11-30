#include "renhdrum.h"

int main() {
    RenHdcTriggerDirector *dir = renhdrum_trigger_director_create();
    if (!dir) return 2;
    renhdrum_trigger_director_intent(dir, 0, RENHDRUM_INTENT_MENU, 0.0f, 0u);
    renhdrum_trigger_director_destroy(dir);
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
    return renhdrum_version() == 0 ? 1 : 0;
}
