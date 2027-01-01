/* DualSense FX tour: plays RENHDRUM_DEMO_FX_TOUR (all 24 RENHDRUM_FX_* kinds, pan left / centre /
   right by index % 3) through the DualSense DSP every 5 ms. Prints the slot number and name on each change.
   Usage: ds_fx_tour.exe        wired USB (haptics via 4-channel audio, same as ds_loa_thu.c)
          ds_fx_tour.exe bt     Bluetooth, report 0x36 (same as ds_bt36_thu.c) */
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>

#include <SDL3/SDL.h>

#include "renhdrum.h"

#define SONY_VID 0x054C
#define KINDS RENHDRUM_FX_KIND_COUNT
#define MAX_HID 8

static const char *const k_names[KINDS] = {
    "THUD", "TAP", "DOUBLE_TAP", "HIT_TAKEN", "HIT_DEALT", "SWEEP", "SLAM", "LAND", "STEP_LIGHT", "STEP_HEAVY",
    "GRIT", "CHAIN_PULL", "SNAP", "DRY", "PICKUP", "FANFARE", "HEAL", "HEARTBEAT", "SPLASH", "RUMBLE_DEEP",
    "SHIMMER", "CRACK", "COLLAPSE", "BUZZ", "LAND_SOFT", "STEP_GRASS", "STEP_SAND", "STEP_WATER", "STEP_METAL",
    "STEP_WOOD", "STEP_ICE", "STEP_SNOW", "STEP_MUD", "STEP_STONE", "IMP_LIGHT_TAP",
    "MOMENT_CHARGE", "MOMENT_SPLASH", "MOMENT_CLOTH", "MOMENT_BLAST", "MOMENT_FIRE"};
/* Slot length = max(800, kind duration) + 200 ms, as in src/demo.rs fx_tour. Copy: re-check if kinds.rs changes. */
static const uint32_t k_slot_ms[KINDS] = {1000, 1000, 1000, 1000, 1000, 1000, 1000, 1000, 1000, 1000, 1000, 1000,
                                          1000, 1000, 1000, 1350, 1000, 1000, 1000, 1800, 1000, 1000, 2000, 1400,
                                          1000, 1000, 1000, 1000, 1000, 1000, 1000, 1000, 1000, 1000, 1000, 1000,
                                          1000, 1000, 1100, 1400};
static const char *const k_pan[3] = {"left", "centre", "right"};

static SDL_hid_device *g_hid[MAX_HID];
static int g_hid_n = 0;

/* One step of the tour. Returns false when the tour has ended. */
static bool step(RenHdcDualSenseDsp *dsp, uint32_t t_ms, int *slot, uint32_t *start) {
    RenHdSideSample l, r;
    if (renhdrum_demo_sample(RENHDRUM_DEMO_FX_TOUR, t_ms, &l, &r) == 0) {
        return false;
    }
    while (*slot < (int)KINDS - 1 && t_ms >= *start + k_slot_ms[*slot]) {
        *start += k_slot_ms[*slot];
        ++*slot;
    }
    static int shown = -1;
    if (*slot != shown) {
        shown = *slot;
        printf("[%2d] %-12s pan %s  (t=%u ms)\n", shown, k_names[shown], k_pan[shown % 3], t_ms);
        fflush(stdout);
    }
    renhdrum_dualsense_dsp_set_target(dsp, l.amp_low, l.freq_low, l.amp_high, l.freq_high, r.amp_low, r.freq_low,
                                      r.amp_high, r.freq_high);
    return true;
}

static void restore_speaker(SDL_Gamepad *pad) {
    uint8_t off[47] = {0};
    off[0] = 0x80;
    SDL_SendGamepadEffect(pad, off, sizeof(off));
}

static int run_usb(RenHdcDualSenseDsp *dsp) {
    SDL_PumpEvents();
    int n = 0;
    SDL_JoystickID *pads = SDL_GetGamepads(&n);
    SDL_Gamepad *pad = NULL;
    for (int i = 0; pads && i < n && !pad; ++i) {
        SDL_Gamepad *c = SDL_OpenGamepad(pads[i]);
        if (c && SDL_GetRealGamepadType(c) == SDL_GAMEPAD_TYPE_PS5) {
            pad = c;
        } else if (c) {
            SDL_CloseGamepad(c);
        }
    }
    SDL_free(pads);
    if (!pad || SDL_GetGamepadConnectionState(pad) != SDL_JOYSTICK_CONNECTION_WIRED) {
        fprintf(stderr, "Need a DualSense connected by USB cable.\n");
        return 1;
    }
    uint8_t on[47] = {0};
    on[0] = 0xA0;
    on[1] = 0x80;
    on[5] = 100;
    on[7] = 0x38;
    on[37] = 0x02;
    if (!SDL_SendGamepadEffect(pad, on, sizeof(on))) {
        fprintf(stderr, "Speaker enable failed: %s\n", SDL_GetError());
        SDL_CloseGamepad(pad);
        return 1;
    }
    int dn = 0;
    SDL_AudioDeviceID *devs = SDL_GetAudioPlaybackDevices(&dn);
    SDL_AudioDeviceID dev = 0;
    for (int i = 0; devs && i < dn && !dev; ++i) {
        const char *name = SDL_GetAudioDeviceName(devs[i]);
        SDL_AudioSpec sp;
        SDL_zero(sp);
        if (name && SDL_GetAudioDeviceFormat(devs[i], &sp, NULL) && sp.channels >= 4 &&
            (strstr(name, "DualSense") || strstr(name, "Wireless Controller"))) {
            dev = devs[i];
        }
    }
    SDL_free(devs);
    const SDL_AudioSpec spec = {SDL_AUDIO_F32, 4, 48000};
    SDL_AudioStream *st = dev ? SDL_OpenAudioDeviceStream(dev, &spec, NULL, NULL) : NULL;
    if (!st || !SDL_ResumeAudioStreamDevice(st)) {
        fprintf(stderr, "No 4-channel DualSense audio device / stream: %s\n", SDL_GetError());
        restore_speaker(pad);
        SDL_CloseGamepad(pad);
        return 1;
    }
    printf("USB tour start (~35 s)\n");
    float buf[240 * 4]; /* 5 ms at 48 kHz */
    int slot = 0;
    uint32_t start = 0;
    const uint64_t t0 = SDL_GetTicksNS();
    uint64_t next = t0;
    for (;;) {
        const uint32_t t_ms = (uint32_t)((next - t0) / 1000000ULL);
        if (!step(dsp, t_ms, &slot, &start)) {
            break;
        }
        renhdrum_dualsense_dsp_fill_f32(dsp, buf, 240);
        SDL_PutAudioStreamData(st, buf, sizeof(buf));
        next += 5000000ULL;
        while (SDL_GetTicksNS() < next) {
            SDL_DelayPrecise(500000);
        }
    }
    while (SDL_GetAudioStreamQueued(st) > 0) {
        SDL_Delay(20);
    }
    SDL_Delay(150);
    SDL_PauseAudioStreamDevice(st);
    SDL_ClearAudioStream(st);
    SDL_DestroyAudioStream(st);
    restore_speaker(pad);
    SDL_CloseGamepad(pad);
    return 0;
}

static int run_bt(RenHdcDualSenseDsp *dsp) {
    SDL_hid_init();
    SDL_hid_device_info *list = SDL_hid_enumerate(SONY_VID, 0);
    for (SDL_hid_device_info *d = list; d && g_hid_n < MAX_HID; d = d->next) {
        if (d->product_id == 0x0CE6 || d->product_id == 0x0DF2) {
            SDL_hid_device *h = SDL_hid_open_path(d->path);
            if (h) {
                g_hid[g_hid_n++] = h;
            }
        }
    }
    SDL_hid_free_enumeration(list);
    if (g_hid_n == 0) {
        fprintf(stderr, "No DualSense HID handle. Pair over Bluetooth, close other apps using it.\n");
        return 1;
    }
    printf("BT tour start (~35 s), %d HID handle(s)\n", g_hid_n);
    uint8_t rep[RENHDRUM_DS5_BT36_REPORT_SIZE];
    uint8_t state[RENHDRUM_DS5_EFFECTS_SIZE];
    memset(state, 0, sizeof(state));
    state[0] = 0x0C;
    state[10] = 0x05; /* triggers off */
    state[21] = 0x05;
    int slot = 0;
    uint32_t start = 0;
    const uint64_t t0 = SDL_GetTicksNS();
    uint64_t next = t0;
    for (;;) {
        const uint32_t t_ms = (uint32_t)((SDL_GetTicksNS() - t0) / 1000000ULL);
        if (!step(dsp, t_ms, &slot, &start)) {
            break;
        }
        if (renhdrum_dualsense_dsp_build_bt36_report(dsp, state, 0, rep) > 0) {
            for (int i = 0; i < g_hid_n; ++i) {
                SDL_hid_write(g_hid[i], rep, sizeof(rep));
            }
        }
        next += RENHDRUM_DS5_BT_PERIOD_NS;
        while (SDL_GetTicksNS() < next) {
            SDL_DelayPrecise(500000);
        }
    }
    renhdrum_dualsense_dsp_set_target(dsp, 0, 160, 0, 320, 0, 160, 0, 320);
    for (int i = 0; i < 6; ++i) { /* a few silent blocks */
        if (renhdrum_dualsense_dsp_build_bt36_report(dsp, state, 0, rep) > 0) {
            for (int j = 0; j < g_hid_n; ++j) {
                SDL_hid_write(g_hid[j], rep, sizeof(rep));
            }
        }
        SDL_Delay(11);
    }
    for (int i = 0; i < g_hid_n; ++i) {
        SDL_hid_close(g_hid[i]);
    }
    return 0;
}

int main(int argc, char **argv) {
    const bool bt = argc > 1 && strcmp(argv[1], "bt") == 0;
    if (!SDL_Init(bt ? 0 : (SDL_INIT_GAMEPAD | SDL_INIT_AUDIO))) {
        fprintf(stderr, "SDL_Init failed: %s\n", SDL_GetError());
        return 1;
    }
    RenHdcDualSenseDsp *dsp = renhdrum_dualsense_dsp_create(100, true);
    const int rc = bt ? run_bt(dsp) : run_usb(dsp);
    renhdrum_dualsense_dsp_destroy(dsp);
    SDL_Quit();
    printf(rc == 0 ? "Tour done.\n" : "Tour aborted.\n");
    return rc;
}
