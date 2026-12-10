#include <stdio.h>
#include <stdint.h>
#include "renhdrum.h"

int main(void) {
    RenHdcFx *fx = renhdrum_fx_create(RENHDRUM_FAMILY_DUALSENSE);
    if (!fx) {
        fprintf(stderr, "fx create failed\n");
        return 1;
    }
    if (renhdrum_fx_play(fx, RENHDRUM_FX_THUD, 1.0f, 0.5f, 0.8f, 0) < 0) {
        fprintf(stderr, "fx play failed\n");
        renhdrum_fx_destroy(fx);
        return 1;
    }
    float peak_l = 0.0f, peak_r = 0.0f;
    int pulses = 0;
    for (uint32_t i = 0; i < 100; i++) {
        uint32_t now = i * 5u;
        RenHdSideSample l, r;
        float level = 0.0f;
        if (renhdrum_fx_mix(fx, now, NULL, NULL, &l, &r) != RENHDRUM_OK) break;
        if (l.amp_low > peak_l) peak_l = l.amp_low;
        if (r.amp_low > peak_r) peak_r = r.amp_low;
        for (uint8_t side = 0; side < 2; side++) {
            if (renhdrum_fx_take_trigger_pulse(fx, side, now, &level) == 1) pulses++;
        }
    }
    printf("fx: peak low L=%.2f R=%.2f, trigger pulses=%d\n", (double)peak_l, (double)peak_r, pulses);
    renhdrum_fx_destroy(fx);
    return 0;
}
