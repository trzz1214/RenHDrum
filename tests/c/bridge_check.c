#include "renhdrum_recomp_bridge.h"

void bridge_check_signatures(void) {
    uint32_t opt_flag = RENHDRUM_OPT_NEEDS_GAME_AUDIO;
    (void)opt_flag;

    (void)rh_trigger_director_ok();
    (void)rh_trigger_item_rules("0x1E=BOW\n");
    rh_trigger_item_code(1, 0x1E);
    rh_trigger_item(1, RENHDRUM_ITEM_BOW);
    rh_trigger_pull(1, 0.5f);
    rh_trigger_ammo(1, 10);
    rh_trigger_intent(0, RENHDRUM_INTENT_MENU, 0.0f);
    rh_trigger_intent(0, RENHDRUM_INTENT_NONE, 0.0f);
    rh_trigger_preset(1, RENHDRUM_TRIG_OFF, 0.0f);

    float pcm[4] = {0.0f, 0.0f, 0.0f, 0.0f};
    int route = rh_game_audio_route(RENHDRUM_SND_DEVICE);
    if (route & RENHDRUM_ROUTE_PAD) {
        (void)rh_game_audio_push(1u, RENHDRUM_SND_DEVICE, pcm, 2u, 2, 48000);
    }
    rh_game_audio_headphones(0);

    const uint8_t bars[4] = {0, 0, 0, 0};
    const uint8_t wave[16] = {0};
    (void)rh_sound_table_add_bars(bars, sizeof(bars));
    (void)rh_sound_table_rules("Weapon_=WEAPON\n");
    (void)rh_sound_classify(wave, sizeof(wave));
    char snd_name[64];
    (void)rh_sound_name_of(0x12345678u, snd_name, sizeof(snd_name));
}
