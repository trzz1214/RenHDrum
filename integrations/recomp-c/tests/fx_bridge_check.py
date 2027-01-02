"""Check the synthesized-effects, two-motor and Xbox situation-trigger parts of bridge/renhdrum_recomp_bridge.c without a controller or game data.

The pure parts (5 ms schedule, 1 s stale game sample) always run. With the core DLL (--dll, or RENHDRUM_DLL) it also
drives the real renhdrum_fx_* through a Pro Controller engine: off is the old path (no RenHdcFx, no gate), on makes a
non-silent packet from an effect alone, and switching off drops the effect block again.

Usage: python integrations/recomp-c/tests/fx_bridge_check.py --cc <clang.exe> [--dll <renhdrum.dll>]
"""
import argparse
import os
from pathlib import Path
import shutil
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[1]   # integrations/recomp-c

HARNESS = r'''
#include <assert.h>
#include <stdio.h>
#include <stdarg.h>
#include <stdlib.h>
#define WIN32_LEAN_AND_MEAN
#include <windows.h>
/* The bridge's sleeps run on the stub clock, and its search for HID collections sees the fake ones below. */
static void fake_sleep(DWORD ms);
static FARPROC fake_proc(HMODULE m, const char *name);
static HANDLE fake_open(const WCHAR *path, DWORD, DWORD, void *, DWORD, DWORD, HANDLE);
#define Sleep fake_sleep
#define GetProcAddress fake_proc
#define CreateFileW fake_open
#include "renhdrum_recomp_bridge.c"
#undef Sleep
#undef GetProcAddress
#undef CreateFileW

static int64_t stub_ns = 5000000000ll;
static volatile LONG real_clock;   /* 1: real time, for the test that runs the worker thread */
static int64_t real_ns(void) {
    LARGE_INTEGER c, f;
    QueryPerformanceCounter(&c);
    QueryPerformanceFrequency(&f);
    return (int64_t)((double)c.QuadPart * 1e9 / (double)f.QuadPart);
}
static void fake_sleep(DWORD ms) {
    if (real_clock) Sleep(ms);
    else stub_ns += ms * 1000000ll;
}

/* Fake Windows device list: fly_pads Apex 5 command collections, beside collections that must not count. */
static int fly_pads;
static WCHAR fly_opened[128];
static ULONG WINAPI fake_list(const GUID *g, const WCHAR *f, WCHAR *out, ULONG cap, ULONG fl) {
    (void)g; (void)f; (void)fl;
    ULONG n = 0;
    n += (ULONG)swprintf(out + n, cap - n, L"HID#VID_37D7&PID_2501&MI_02&Col02#other") + 1;
    n += (ULONG)swprintf(out + n, cap - n, L"HID#VID_37D7&PID_6001#cmd") + 1;
    for (int i = 0; i < fly_pads; i++)
        n += (ULONG)swprintf(out + n, cap - n, L"HID#VID_37D7&PID_2501&MI_02&Col01#cmd%d", i) + 1;
    out[n] = 0;
    return 0;
}
static ULONG WINAPI fake_list_size(ULONG *n, const GUID *g, const WCHAR *f, ULONG fl) {
    (void)g; (void)f; (void)fl;
    *n = 1024;
    return 0;
}
static BOOLEAN WINAPI fake_get_pp(HANDLE h, void **pp) { (void)h; *pp = fly_opened; return 1; }
static BOOLEAN WINAPI fake_free_pp(void *pp) { (void)pp; return 1; }
static LONG WINAPI fake_get_caps(void *pp, USHORT *caps) {
    caps[0] = 1;
    caps[1] = wcsstr((const WCHAR *)pp, L"#cmd") ? 0xFFA0 : 0xFFEE;
    caps[2] = caps[3] = RENHDRUM_FLYDIGI_REPORT_SIZE;
    return 0;
}
static FARPROC fake_proc(HMODULE m, const char *name) {
    if (!strcmp(name, "CM_Get_Device_Interface_List_SizeW")) return (FARPROC)(void *)fake_list_size;
    if (!strcmp(name, "CM_Get_Device_Interface_ListW")) return (FARPROC)(void *)fake_list;
    if (!strcmp(name, "HidD_GetPreparsedData")) return (FARPROC)(void *)fake_get_pp;
    if (!strcmp(name, "HidD_FreePreparsedData")) return (FARPROC)(void *)fake_free_pp;
    if (!strcmp(name, "HidP_GetCaps")) return (FARPROC)(void *)fake_get_caps;
    return GetProcAddress(m, name);
}
static HANDLE fake_open(const WCHAR *path, DWORD a, DWORD b, void *c, DWORD d, DWORD e, HANDLE f) {
    (void)a; (void)b; (void)c; (void)d; (void)e; (void)f;
    wcscpy(fly_opened, path);
    return CreateEventW(NULL, 0, 0, NULL);   /* something CloseHandle takes */
}
void hos_log(const char *fmt, ...) { va_list a; va_start(a, fmt); vprintf(fmt, a); va_end(a); putchar('\n'); }
int64_t hos_now_ns(void) { return real_clock ? real_ns() : stub_ns; }
int hos_sdl_init(uint32_t s) { (void)s; return 1; }

static void check_pure(void) {
    uint32_t next = 0;
    assert(rh_fx_due(&next, 1000) && next == 1005);
    assert(!rh_fx_due(&next, 1004));
    assert(rh_fx_due(&next, 1005) && next == 1010);
    assert(rh_fx_due(&next, 1100) && next == 1105);   /* late: resync, no burst of catch-up ticks */
    assert(!rh_fx_due(&next, 1100));
    next = 0xFFFFFFFCu;                               /* the 32-bit ms clock wraps */
    assert(rh_fx_due(&next, 0xFFFFFFFDu) && next == 0x00000001u);
    assert(!rh_fx_due(&next, 0xFFFFFFFFu));
    assert(rh_fx_due(&next, 2u));

    assert(rh_fx_game_ptr(rh_fx_game, RH_FX_PRO, 0, 5000000) == NULL);       /* never sampled */
    rh_fx_game_us[RH_FX_PRO][0] = 5000000;
    assert(rh_fx_game_ptr(rh_fx_game, RH_FX_PRO, 0, 5000000 + 999000) == &rh_fx_game[RH_FX_PRO][0]);
    assert(rh_fx_game_ptr(rh_fx_game, RH_FX_PRO, 0, 5000000 + 1001000) == NULL);   /* older than 1 s = silence */
    /* Per-target staleness is tracked independently. */
    rh_fx_game_us[RH_FX_DS0][0] = 5000000 + 500000;
    assert(rh_fx_game_ptr(rh_fx_game, RH_FX_PRO, 0, 5000000 + 1001000) == NULL);
    assert(rh_fx_game_ptr(rh_fx_game, RH_FX_DS0, 0, 5000000 + 1001000) == &rh_fx_game[RH_FX_DS0][0]);
    rh_fx_game_us[RH_FX_PRO][0] = 0;
    rh_fx_game_us[RH_FX_DS0][0] = 0;
}

static void check_off(void) {
    assert(InterlockedCompareExchange(&rh_fx_want, 0, 0) == 0);
    rh_fx_enable(0);                                   /* already off: nothing happens */
    assert(rh_fx_play(RENHDRUM_FX_THUD, 1.0f, 0.0f) == 0);
    assert(rh_fx_loop(RENHDRUM_FX_LOOP_RAIN, 0.5f, 0.0f) == 0);
    assert(rh_fx_gate(1, 100) == 0);
    rh_fx_state(RENHDRUM_FX_STATE_SUSPEND);
    rh_fx_step(stub_ns / 1000);
    for (int i = 0; i < RH_FX_N; i++) assert(rh_fx[i] == NULL);
    for (int i = 0; i < RH_FX_N; i++) assert(rh_fx_game_us[i][0] == 0 && rh_fx_game_us[i][1] == 0);
    assert(rh_fx_flags == 0);  /* the off path stored and created nothing */
}


/* Xbox situation triggers (stubs, no DLL needed): the step calls the core only for a pad that owns trigger handles. */
static int stub_updates, stub_depth, stub_fresh;
static int16_t stub_axis = 32767;
static int stub_destroyed;
static int32_t stub_update_xbox(RenHdcTriTrigger *h, uint32_t ms, uint8_t depth, float a, float b, float c, float d,
                                bool fresh, uint16_t *out) {
    (void)h; (void)ms; (void)a; (void)b; (void)c; (void)d;
    stub_updates++, stub_depth = depth, stub_fresh = fresh;
    *out = depth > 100 ? 13100 : 0;
    return 1;
}
static RenHdcTriTrigger *stub_create(void) { return (RenHdcTriTrigger *)malloc(1); }
static void stub_destroy(RenHdcTriTrigger *h) { stub_destroyed++; free(h); }
static int16_t stub_get_axis(void *pad, int axis) { (void)pad; (void)axis; return stub_axis; }

static void check_xbox_triggers(void) {
    /* A missing call (older core) or a 2-motor pad: no trigger handles are made, exactly as before. */
    rh.tri_create = stub_create; rh.tri_destroy = stub_destroy; rh.tri_update_xbox = NULL;
    assert(!rh_xb_tri_ok(0, 1));
    rh.tri_update_xbox = stub_update_xbox;
    assert(rh_xb_tri_ok(0, 1));
    assert(!rh_xb_tri_ok(1, 1) && !rh_xb_tri_ok(2, 0) && !rh_xb_tri_ok(0, 0));

    /* Two-motor pad: no handles, the step never calls the core. */
    sdl.get_axis = stub_get_axis;
    rh_xb_pad = (void *)1;
    rh_fx_want = 1;
    rh_fx_flags = 0;
    stub_updates = 0;
    rh_xb_tri_step(stub_ns / 1000);
    assert(stub_updates == 0 && !rh_xb_tri_due);

    /* Four-motor pad with handles: effects on -> called with the pulled depth; the level raises due once. */
    rh_xb_tri[0] = stub_create(); rh_xb_tri[1] = stub_create();
    rh_xb_tri_fresh[0] = 1;
    rh_xb_tri_step(stub_ns / 1000);
    assert(stub_updates == 2 && stub_depth == 255 && rh_xb_tri_level[0] == 13100 && rh_xb_tri_due == 1);
    rh_xb_tri_due = 0;
    rh_xb_tri_step(stub_ns / 1000);
    assert(rh_xb_tri_due == 0);                        /* same level: nothing to send */

    /* Suspended, or reactive triggers off: level 0 and the core is not called. */
    stub_updates = 0;
    rh_fx_flags = RENHDRUM_FX_STATE_SUSPEND;
    rh_xb_tri_step(stub_ns / 1000);
    assert(stub_updates == 0 && rh_xb_tri_level[0] == 0 && rh_xb_tri_due == 1);
    rh_xb_tri_due = 0;
    rh_fx_flags = 0;
    rh_xb_reactive_triggers = 0;
    rh_xb_tri_step(stub_ns / 1000);
    assert(stub_updates == 0 && rh_xb_tri_level[0] == 0 && rh_xb_tri_due == 0);

    /* Effects off and trigger rumble off: the reactive triggers still run. */
    rh_xb_reactive_triggers = 1;
    rh_xb_trigger_rumble = 0;
    rh_fx_want = 0;
    rh_xb_tri_step(stub_ns / 1000);
    assert(stub_updates == 2 && rh_xb_tri_level[0] == 13100);

    /* Detach drops the handles. */
    rh_xb_pad = (void *)1;
    rh_xb_joy = NULL;
    rh_xb_detach(NULL);
    assert(stub_destroyed == 2 && rh_xb_tri[0] == NULL && rh_xb_tri[1] == NULL);
    rh.tri_create = NULL;
    rh.tri_destroy = NULL; rh.tri_update_xbox = NULL;
    sdl.get_axis = NULL;
}

#ifdef WITH_DLL
static int packet_has_sound(RenHdcEngine *e, int64_t now_us) {
    uint8_t pkt[10];
    return rh.tick(e, now_us, pkt) == 1 && !rh_pkt_is_silent(pkt);
}

static void check_dll(void) {
    assert(rh_load());
    assert(rh.fx_ok);
    rh_engine = rh.create(false, true);
    assert(rh_engine);

    /* Off: rh_vibration still reaches the engine directly and no effect block appears. */
    rh_vibration(0, 0.8f, 160.0f, 0.8f, 320.0f);
    rh_fx_step(stub_ns / 1000);
    assert(rh_fx[RH_FX_PRO] == NULL);
    assert(packet_has_sound(rh_engine, stub_ns / 1000));

    /* On: one RenHdcFx per present target, created by the worker step, with its own gate. */
    rh_fx_enable(1);
    assert(InterlockedCompareExchange(&rh_fx_want, 0, 0) == 1);
    rh_fx_state(0);
    int64_t t_us = stub_ns / 1000 + 400000;           /* well past the earlier game sample's 250 ms watchdog */
    stub_ns = t_us * 1000;
    rh_fx_step(t_us);
    assert(rh_fx[RH_FX_PRO] != NULL);
    assert(rh_fx[RH_FX_PRO2] == NULL && rh_fx[RH_FX_XBOX] == NULL);
    assert(rh_fx_gate(77, 200) == 1);
    assert(rh_fx_gate(77, 200) == 0);                 /* cooling down */
    assert(rh_fx_play(RENHDRUM_FX_THUD, 1.0f, 0.0f) == 1);

    /* No game sample at all: the effect alone must reach the engine within a few 5 ms ticks. */
    int sound = 0;
    for (int k = 0; k < 20 && !sound; k++) {
        t_us += 5000;
        stub_ns = t_us * 1000;
        rh_fx_step(t_us);
        sound = packet_has_sound(rh_engine, t_us);
    }
    assert(sound);

    /* A direct rh_vibration while an effect block is live only records the sample (no direct push). */
    uint32_t live = rh_fx_note_game(NULL, 0, t_us, 0.5f, 160.0f, 0.5f, 320.0f, 0.4f, 0.4f);
    assert((live & (1u << RH_FX_PRO)) && rh_fx_game_ptr(rh_fx_game, RH_FX_PRO, 0, t_us) != NULL &&
           rh_fx_game_raw[RH_FX_PRO][0].amp_low == 0.4f);

    /* Pad gone: the step drops the block. Off: everything is released and the host calls answer 0. */
    void *saved = rh_engine;
    rh_engine = NULL;
    t_us += 5000;
    rh_fx_step(t_us);
    assert(rh_fx[RH_FX_PRO] == NULL);
    rh_engine = saved;
    rh_fx_step(t_us + 5000);
    assert(rh_fx[RH_FX_PRO] != NULL);
    rh_fx_enable(0);
    assert(rh_fx[RH_FX_PRO] == NULL);
    assert(rh_fx_play(RENHDRUM_FX_THUD, 1.0f, 0.0f) == 0 && rh_fx_gate(1, 100) == 0);
    rh.destroy(rh_engine);
    rh_engine = NULL;
}

/* A two-motor pad (DualShock 4, Xbox 360): the core folds the trigger motors into the grips, so out[2..3] stay 0. */
static void check_two_motor(void) {
    assert(rh.xb_create_motors);
    rh_xb = rh.xb_create_motors(false, 2);
    assert(rh_xb);
    rh_xb_pad = (void *)1;
    rh_xb_kind = 1;
    assert(strstr(rh_status_line(), "2 motors") != NULL);
    rh_xb_kind = 3;
    assert(strstr(rh_status_line(), "Flydigi Apex 5") != NULL);
    rh_xb_kind = 1;
    int64_t t_us = stub_ns / 1000;
    int grips = 0;
    for (int k = 0; k < 60; k++) {
        t_us += 5000;
        rh.xb_push(rh_xb, t_us, false, 0.9f, 160.0f, 0.9f, 320.0f);
        rh.xb_push(rh_xb, t_us, true, 0.9f, 160.0f, 0.9f, 320.0f);
        uint16_t m[4] = {0, 0, 0, 0};
        if (rh.xb_tick(rh_xb, t_us, m) == 1) {
            assert(m[2] == 0 && m[3] == 0);
            if (m[0] || m[1]) grips = 1;
        }
    }
    assert(grips);
    assert(rh_xb_detach(NULL) == 1);
    assert(rh_xb == NULL && rh_xb_kind == 0);
}

/* Per-pad FX routing: rh_vibration_for(padA) feeds only pad A (pad B stays at 0), while rh_vibration(NULL) feeds both. */
static int32_t (*fx_real_ds_set)(RenHdcDualSenseDsp *, bool, float, float, float, float);
static RenHdcDualSenseDsp *fx_ds_handles[2];
static float fx_ds_peak[2];
static int32_t fx_hook_ds_set(RenHdcDualSenseDsp *d, bool r, float al, float fl, float ah, float fh) {
    float m = al > ah ? al : ah;
    for (int i = 0; i < 2; i++) {
        if (d == fx_ds_handles[i] && m > fx_ds_peak[i]) fx_ds_peak[i] = m;
    }
    return fx_real_ds_set(d, r, al, fl, ah, fh);
}

static void check_multipad_fx_routing(void) {
    void *padA = (void *)0xD001;
    void *padB = (void *)0xD002;
    RenHdcDualSenseDsp *dspA = rh.ds_create(100, true);
    RenHdcDualSenseDsp *dspB = rh.ds_create(100, true);
    assert(dspA && dspB);

    rh_ds_slots[0].active = 1;
    rh_ds_slots[0].pad = padA;
    rh_ds_slots[0].pid = 0x0CE6;
    rh_ds_slots[0].dsp = dspA;
    rh_ds_slots[0].audio_stream = (void *)0x1111;

    rh_ds_slots[1].active = 1;
    rh_ds_slots[1].pad = padB;
    rh_ds_slots[1].pid = 0x0CE6;
    rh_ds_slots[1].dsp = dspB;
    rh_ds_slots[1].audio_stream = (void *)0x2222;

    fx_ds_handles[0] = dspA;
    fx_ds_handles[1] = dspB;
    fx_real_ds_set = rh.ds_set_half_target;
    rh.ds_set_half_target = fx_hook_ds_set;

    rh_fx_enable(1);
    rh_fx_state(0);
    int64_t t_us = stub_ns / 1000 + 2000000;
    stub_ns = t_us * 1000;
    rh_fx_step(t_us);
    assert(rh_fx[RH_FX_DS0] != NULL && rh_fx[RH_FX_DS0 + 1] != NULL);

    /* Vibrate only pad A -> pad A gets rumble, pad B stays silent (0). */
    fx_ds_peak[0] = fx_ds_peak[1] = 0.0f;
    for (int k = 0; k < 10; k++) {
        t_us += 5000;
        stub_ns = t_us * 1000;
        rh_vibration_for(padA, 0, 0.7f, 160.0f, 0.4f, 320.0f);
        rh_vibration_for(padA, 1, 0.7f, 160.0f, 0.4f, 320.0f);
        rh_fx_step(t_us);
    }
    assert(fx_ds_peak[0] > 0.5f && fx_ds_peak[1] < 0.01f);

    /* Broadcast via rh_vibration (pad == NULL) -> both pad A and pad B receive rumble. */
    fx_ds_peak[0] = fx_ds_peak[1] = 0.0f;
    for (int k = 0; k < 10; k++) {
        t_us += 5000;
        stub_ns = t_us * 1000;
        rh_vibration(0, 0.7f, 160.0f, 0.4f, 320.0f);
        rh_vibration(1, 0.7f, 160.0f, 0.4f, 320.0f);
        rh_fx_step(t_us);
    }
    assert(fx_ds_peak[0] > 0.5f && fx_ds_peak[1] > 0.5f);

    rh.ds_set_half_target = fx_real_ds_set;
    rh_fx_enable(0);
    rh_ds_slots[0].active = 0;
    rh_ds_slots[0].pad = NULL;
    rh_ds_slots[0].dsp = NULL;
    rh_ds_slots[0].audio_stream = NULL;
    rh_ds_slots[1].active = 0;
    rh_ds_slots[1].pad = NULL;
    rh_ds_slots[1].dsp = NULL;
    rh_ds_slots[1].audio_stream = NULL;
    rh.ds_destroy(dspA);
    rh.ds_destroy(dspB);
}
/* Flydigi Apex 5 force triggers: the real core and trigger step, a fake HID handle that records the writes. */
static uint8_t fly_log[64][32];
static int fly_n, fly_fail, fly_closed, fly_drop, fly_refuse, fly_ack, fly_chatter;
static int fly_write(void *h, const void *d, size_t n) {
    assert(h == (void *)7 && n == 32 && fly_n < 64);
    if (fly_fail) return -1;
    memcpy(fly_log[fly_n++], d, 32);
    if (fly_drop) fly_drop--;                         /* lost on the radio: no answer */
    else if (fly_refuse) fly_refuse--, fly_ack = 2;   /* answered, but not with success */
    else fly_ack = 1;
    return 32;
}
static int fly_read(void *h, unsigned char *b, size_t n, int ms) {
    assert(h == (void *)7 && n >= 32 && ms >= 0);
    memset(b, 0, 32);
    b[0] = 4; b[1] = 0x5A; b[2] = 0xA5;
    if (!fly_ack) {
        if (!fly_chatter || !ms) { fake_sleep((DWORD)ms); return 0; }
        fake_sleep(2);                                /* another report arrives before the time is up */
        b[3] = 0xEF;
        return 32;
    }
    b[3] = 0x51; b[4] = 1; b[6] = fly_ack == 1;
    fly_ack = 0;
    memcpy(b + 7, fly_log[fly_n - 1] + 7, 6);
    return 32;
}
/* The game thread sets a preset while the worker waits for SDL's joystick lock inside the trigger step. */
static int fly_axis_sets;
static int16_t fly_axis(void *pad, int axis) {
    (void)pad; (void)axis;
    if (fly_axis_sets) fly_axis_sets = 0, rh_trigger_preset(0, RENHDRUM_TRIG_CRISP_SHOT, 1.0f);
    return 0;
}
static int fly_close(void *h) { assert(h == (void *)7); fly_closed++; return 0; }
static void fly_arm(void) {
    memset(&rh_fly, 0, sizeof(rh_fly));
    fly_n = fly_fail = fly_drop = fly_refuse = fly_ack = fly_chatter = 0;
    rh_xb_pad = rh_fly_slot.pad = rh_fly_slot.joy = (void *)1;
    rh_xb_kind = 3;
    rh_fly_slot.active = 1;
    rh_fly.hid = (void *)7;
    rh_fly_sync();
    assert(rh_fly_has_triggers());
}
static void fly_run(int64_t *t_us, int ms) {
    for (int k = 0; k < ms; k++) {
        *t_us += 1000;
        stub_ns = *t_us * 1000;
        RhDirEval d = {0};
        rh_dir_eval(&d, *t_us);
        for (int s = 0; s < 2; s++)
            rh_ds_trigger_step(&rh_fly_slot, *t_us, s,
                               d.fly_on && d.use[s], d.fly_on && d.ticked[s], d.out[s], d.fly_on);
        rh_fly_flush(*t_us);
    }
}

static void check_flydigi_triggers(void) {
    /* Only the Apex 5 gets the extra grip gain, and the user's strength setting still scales it. */
    for (int kind = 0; kind < 3; kind++) assert(rh_xb_grip_pct(kind, 100) == 100 && rh_xb_grip_pct(kind, 250) == 250);
    assert(rh_xb_grip_pct(3, 100) == 100 * RENHDRUM_FLYDIGI_GRIP_GAIN && rh_xb_grip_pct(3, 0) == 0);

    assert(rh_load() && rh.fly_trigger_report);
    if (!rh_store) rh_store = rh.store_create();
    sdl.hid_write = fly_write;
    sdl.hid_close = fly_close;
    sdl.hid_read_timeout = fly_read;
    int64_t t_us = stub_ns / 1000 + 1000000;

    /* A game that never uses the triggers: no write, not even on detach (a profile of Flydigi's app survives). */
    fly_arm();
    fly_run(&t_us, 50);
    assert(rh_xb_detach(NULL) == 1);
    assert(fly_n == 0 && fly_closed == 1 && !rh_fly.hid && !rh_fly_has_triggers());

    /* A host preset on both sides: one report each, 20 ms apart, then silence while nothing changes. */
    fly_arm();
    rh_trigger_preset(0, RENHDRUM_TRIG_CRISP_SHOT, 1.0f);
    rh_trigger_preset(1, RENHDRUM_TRIG_CRISP_SHOT, 1.0f);
    fly_run(&t_us, 15);
    assert(fly_n == 1);
    fly_run(&t_us, 200);
    assert(fly_n == 2);
    for (int i = 0; i < 2; i++)
        assert(fly_log[i][0] == 3 && fly_log[i][3] == 0x51 && fly_log[i][5] == 1 && fly_log[i][7] != 0);
    assert(fly_log[0][6] + fly_log[1][6] == 3);       /* one left (1), one right (2) */

    /* A failed write is sent again. */
    fly_fail = 1;
    rh_trigger_preset(0, RENHDRUM_TRIG_OFF, 0.0f);
    fly_run(&t_us, 30);
    assert(fly_n == 2);
    fly_fail = 0;
    fly_run(&t_us, 60);
    assert(fly_n == 3 && fly_log[2][6] == 1 && fly_log[2][7] == 0);

    /* The flydigi_triggers setting frees both triggers at once and drops the engines; on brings them back. */
    assert(rh.store_set(rh_store, "flydigi_triggers", 0) == RENHDRUM_OK);
    rh_fly_sync();
    assert(fly_n == 5 && fly_log[3][7] == 0 && fly_log[4][7] == 0 && !rh_fly_has_triggers());
    assert(rh.store_set(rh_store, "flydigi_triggers", 4) == RENHDRUM_OK);
    rh_fly_sync();
    assert(rh_fly_has_triggers());

    /* Detach with an effect on: that trigger is freed before the handle closes. */
    rh_trigger_preset(1, RENHDRUM_TRIG_CRISP_SHOT, 1.0f);
    fly_n = 0;
    fly_run(&t_us, 60);
    assert(fly_n >= 1 && fly_log[fly_n - 1][7] != 0);
    fly_closed = 0;
    assert(rh_xb_detach(NULL) == 1);
    assert(fly_closed == 1 && fly_log[fly_n - 1][6] == 2 && fly_log[fly_n - 1][7] == 0);

    /* A preset set in the middle of a step that the director owned is not swallowed. */
    rh_trigger_preset(1, RENHDRUM_TRIG_OFF, 0.0f);
    fly_arm();
    fly_run(&t_us, 5);
    sdl.get_axis = fly_axis;
    fly_axis_sets = 1;
    fly_run(&t_us, 30);
    assert(!fly_axis_sets && fly_n == 1 && fly_log[0][6] == 1 && fly_log[0][7] != 0);
    sdl.get_axis = NULL;

    /* Lost on the 2.4 GHz link: the same effect goes out again, and once more is enough. */
    fly_n = 0;
    fly_drop = 1;
    rh_trigger_preset(1, RENHDRUM_TRIG_CRISP_SHOT, 1.0f);
    fly_run(&t_us, 150);
    assert(fly_n == 2 && fly_log[1][7] != 0 && memcmp(fly_log[0], fly_log[1], 32) == 0);
    /* A lost release is repeated too, and a pad that never answers cannot hang the detach. */
    fly_n = 0;
    fly_drop = 2;
    rh_xb_detach(NULL);
    assert(fly_n == 4 && fly_log[2][6] == 1 && fly_log[3][6] == 2 && fly_log[3][7] == 0);
    rh_trigger_preset(0, RENHDRUM_TRIG_OFF, 0.0f);
    fly_arm();
    rh_trigger_preset(1, RENHDRUM_TRIG_CRISP_SHOT, 1.0f);
    fly_drop = 1000;
    fly_run(&t_us, 400);
    assert(fly_n == RH_FLY_TRIES);
    fly_n = 0;
    rh_xb_detach(NULL);
    assert(fly_n >= 2 && fly_log[fly_n - 1][6] == 2 && fly_log[fly_n - 1][7] == 0);

    /* An answer without the success byte does not count. */
    fly_arm();
    fly_refuse = 1;
    rh_trigger_preset(1, RENHDRUM_TRIG_CRISP_SHOT, 0.7f);
    fly_run(&t_us, 150);
    assert(fly_n == 2 && memcmp(fly_log[0], fly_log[1], 32) == 0);
    rh_xb_detach(NULL);

    /* The pad took an effect but its answer (or the result of the write) is lost, and the host goes back to the effect
       from before within the ack wait: that one has to go out again, or the trigger stays stuck. */
    for (int failed_write = 0; failed_write < 2; failed_write++) {
        fly_arm();
        rh_trigger_preset(1, RENHDRUM_TRIG_OFF, 0.0f);
        rh_trigger_preset(0, RENHDRUM_TRIG_CRISP_SHOT, 0.5f);
        fly_run(&t_us, 100);
        rh_trigger_preset(0, RENHDRUM_TRIG_OFF, 0.0f);
        fly_run(&t_us, 100);
        assert(rh_fly.sent[0][0] && rh_fly.sent[0][7] == 0);   /* the pad confirmed Off */
        fly_n = 0;
        fly_drop = !failed_write;
        fly_fail = failed_write;
        rh_trigger_preset(0, RENHDRUM_TRIG_CRISP_SHOT, 1.0f);
        fly_run(&t_us, failed_write ? 10 : 30);
        assert(failed_write || (fly_n == 1 && fly_log[0][7] != 0));
        fly_fail = 0;
        rh_trigger_preset(0, RENHDRUM_TRIG_OFF, 0.0f);
        fly_run(&t_us, 300);
        assert(fly_n == 2 - failed_write && fly_log[fly_n - 1][6] == 1 && fly_log[fly_n - 1][7] == 0);
        rh_xb_detach(NULL);
    }

    /* Freeing both triggers of a pad that no longer answers: both get the command, and the caller is held up for
       RH_FLY_FREE_MS at most, silent pad or not. The same for the HD Triggers setting. */
    for (int k = 0; k < 4; k++) {
        fly_arm();
        rh_trigger_preset(0, RENHDRUM_TRIG_CRISP_SHOT, 1.0f);
        rh_trigger_preset(1, RENHDRUM_TRIG_CRISP_SHOT, 1.0f);
        fly_run(&t_us, 200);
        fly_n = 0;
        fly_drop = 1000;
        fly_chatter = k & 1;
        const int64_t from_ns = stub_ns;
        if (k & 2) {
            assert(rh.store_set(rh_store, "flydigi_triggers", 0) == RENHDRUM_OK);
            rh_fly_sync();
            assert(rh.store_set(rh_store, "flydigi_triggers", 4) == RENHDRUM_OK);
        } else {
            rh_xb_detach(NULL);
        }
        const int64_t took_ms = (stub_ns - from_ns) / 1000000;
        assert(took_ms >= RH_FLY_ACK_MS && took_ms <= RH_FLY_FREE_MS + 2);
        assert(fly_n >= 2 && fly_log[0][6] == 1 && fly_log[0][7] == 0 && fly_log[1][6] == 2 && fly_log[1][7] == 0);
        rh_xb_detach(NULL);
        t_us = stub_ns / 1000;
    }
    rh_trigger_preset(0, RENHDRUM_TRIG_OFF, 0.0f);

    /* A pad that only fails: given up, grips stay. */
    fly_arm();
    rh_trigger_preset(1, RENHDRUM_TRIG_CRISP_SHOT, 0.5f);
    fly_fail = 1;
    fly_run(&t_us, 300);
    assert(!rh_fly.hid && rh_xb_kind == 3);
    rh_xb_detach(NULL);
    rh_trigger_preset(1, RENHDRUM_TRIG_OFF, 0.0f);
    sdl.hid_write = NULL;
    sdl.hid_close = NULL;
    sdl.hid_read_timeout = NULL;
}

static int b5_send_count;
static uint8_t b5_last_blk[RENHDRUM_DS5_EFFECTS_SIZE];
static int b5_send_effect(void *p, const void *d, int n);

static int16_t fly_pull_right_only(void *pad, int axis) { (void)pad; return axis == 5 ? 32767 : 0; }

static uint8_t fly_force_byte(const uint8_t r[32]) {
    if (r[7] == 3) return r[10]; /* MODE_RECOIL */
    if (r[7] == 2) return r[10]; /* MODE_SNIPER */
    if (r[7] == 1) return r[9];  /* MODE_RACE */
    return 0;
}

static void check_flydigi_option_cases(void) {
    assert(rh_load() && rh.fly_trigger_report);
    if (!rh_store) rh_store = rh.store_create();
    int (*old_send)(void *, const void *, int) = sdl.send_effect;
    sdl.hid_write = fly_write;
    sdl.hid_close = fly_close;
    sdl.hid_read_timeout = fly_read;
    int64_t t_us = stub_ns / 1000 + 2000000;

    /* Reset store options used below. */
    assert(rh_option_set("dualsense_haptics", 1) == RENHDRUM_OK);
    assert(rh_option_set("dualsense_hd_haptics", 1) == RENHDRUM_OK);
    assert(rh_option_set("dualsense_hd_triggers", 1) == RENHDRUM_OK);
    assert(rh_option_set("dualsense_trigger_strength", 3) == RENHDRUM_OK);
    assert(rh_option_set("flydigi_triggers", 4) == RENHDRUM_OK);
    assert(rh_trigger_item_rules("0x99=KART\n") == 1);

    /* flydigi_triggers off */
    fly_arm();
    rh_trigger_preset(0, RENHDRUM_TRIG_CRISP_SHOT, 1.0f);
    rh_trigger_preset(1, RENHDRUM_TRIG_CRISP_SHOT, 1.0f);
    fly_run(&t_us, 120);
    assert(fly_n == 2 && fly_log[0][7] != 0 && fly_log[1][7] != 0);
    fly_n = 0;
    assert(rh_option_set("flydigi_triggers", 0) == RENHDRUM_OK);
    assert(!rh_fly_has_triggers());
    assert(fly_n == 2 && fly_log[0][7] == 0 && fly_log[1][7] == 0);
    assert(fly_log[0][6] + fly_log[1][6] == 3);
    fly_n = 0;
    rh_trigger_item_code(1, 0x99);
    fly_run(&t_us, 100);
    assert(fly_n == 0);
    rh_trigger_preset(0, RENHDRUM_TRIG_OFF, 0.0f);
    rh_trigger_preset(1, RENHDRUM_TRIG_OFF, 0.0f);
    rh_trigger_item(1, RENHDRUM_ITEM_NONE);
    rh_xb_detach(NULL);

    /* flydigi_triggers rumble only */
    assert(rh_option_set("flydigi_triggers", 4) == RENHDRUM_OK);
    fly_arm();
    rh_trigger_item_code(1, 0x99);
    rh_trigger_pull(1, 0.0f);
    rh_trigger_racing(0.0f, 1, 1);
    fly_run(&t_us, 120);
    assert(fly_n >= 1 && fly_log[fly_n - 1][7] != 0);
    fly_n = 0;
    assert(rh_option_set("flydigi_triggers", 1) == RENHDRUM_OK);
    assert(rh_fly_has_triggers());
    fly_run(&t_us, 80);
    assert(fly_n >= 1 && fly_log[fly_n - 1][7] == 0); /* item effect dropped */
    fly_n = 0;
    rh_trigger_preset(1, RENHDRUM_TRIG_CRISP_SHOT, 1.0f);
    fly_run(&t_us, 80);
    assert(fly_n == 0); /* preset ignored in rumble-only mode */
    rh_trigger_preset(1, RENHDRUM_TRIG_OFF, 0.0f);
    /* Feeding strong game rumble still kicks the trigger in rumble-only mode. */
    sdl.get_axis = fly_pull_right_only;
    int kicked = 0;
    for (int k = 0; k < 40 && !kicked; k++) {
        t_us += 5000;
        stub_ns = t_us * 1000;
        AcquireSRWLockExclusive(&rh_fly_slot.lock);
        rh_slot_note_game(&rh_fly_slot, 1, 0.9f, 160.0f, 0.9f, 320.0f, t_us);
        ReleaseSRWLockExclusive(&rh_fly_slot.lock);
        RhDirEval d = {0};
        rh_dir_eval(&d, t_us);
        for (int s = 0; s < 2; s++)
            rh_ds_trigger_step(&rh_fly_slot, t_us, s,
                               d.fly_on && d.use[s], d.fly_on && d.ticked[s], d.out[s], d.fly_on);
        rh_fly_flush(t_us);
        for (int i = 0; i < fly_n; i++) {
            if (fly_log[i][7] != 0) kicked = 1;
        }
    }
    sdl.get_axis = NULL;
    assert(kicked);
    rh_trigger_item(1, RENHDRUM_ITEM_NONE);
    rh_xb_detach(NULL);

    /* flydigi_triggers strength */
    uint8_t force_at[5] = {0};
    for (int mode = 2; mode <= 4; mode++) {
        assert(rh_option_set("flydigi_triggers", mode) == RENHDRUM_OK);
        fly_arm();
        rh_trigger_item(1, RENHDRUM_ITEM_NONE);
        fly_run(&t_us, 120);
        fly_n = 0;
        rh_trigger_item_code(1, 0x99);
        rh_trigger_pull(1, 0.0f);
        rh_trigger_racing(0.0f, 1, 1);
        fly_run(&t_us, 120);
        assert(fly_n >= 1 && fly_log[fly_n - 1][7] != 0);
        force_at[mode] = fly_force_byte(fly_log[fly_n - 1]);
        rh_trigger_item(1, RENHDRUM_ITEM_NONE);
        fly_run(&t_us, 120);
        rh_xb_detach(NULL);
    }
    assert(force_at[2] > 0 && force_at[2] < force_at[3] && force_at[3] < force_at[4]);

    /* dualsense rows leave the apex 5 alone */
    assert(rh_option_set("flydigi_triggers", 4) == RENHDRUM_OK);
    rh_trigger_preset(1, RENHDRUM_TRIG_OFF, 0.0f);
    fly_arm();
    rh_trigger_preset(0, RENHDRUM_TRIG_CRISP_SHOT, 1.0f);
    fly_run(&t_us, 80);
    assert(fly_n == 1 && fly_log[0][7] != 0);
    fly_n = 0;
    assert(rh_option_set("dualsense_haptics", 0) == RENHDRUM_OK);
    assert(rh_option_set("dualsense_hd_haptics", 0) == RENHDRUM_OK);
    assert(rh_option_set("dualsense_hd_triggers", 0) == RENHDRUM_OK);
    assert(rh_option_set("dualsense_trigger_strength", 0) == RENHDRUM_OK);
    fly_run(&t_us, 80);
    assert(rh_fly_has_triggers() && fly_n == 0);
    rh_trigger_preset(0, RENHDRUM_TRIG_OFF, 0.0f);
    fly_run(&t_us, 80);
    fly_n = 0;
    rh_trigger_item_code(1, 0x99);
    rh_trigger_pull(1, 0.0f);
    rh_trigger_racing(0.0f, 1, 1);
    fly_run(&t_us, 120);
    assert(fly_n >= 1 && fly_force_byte(fly_log[fly_n - 1]) == force_at[4]);
    rh_trigger_item(1, RENHDRUM_ITEM_NONE);
    rh_xb_detach(NULL);
    assert(rh_option_set("dualsense_haptics", 1) == RENHDRUM_OK);
    assert(rh_option_set("dualsense_hd_haptics", 1) == RENHDRUM_OK);
    assert(rh_option_set("dualsense_hd_triggers", 1) == RENHDRUM_OK);
    assert(rh_option_set("dualsense_trigger_strength", 3) == RENHDRUM_OK);

    /* flydigi row leaves the dualsense alone */
    sdl.send_effect = b5_send_effect;
    RhDsSlot *ds = &rh_ds_slots[0];
    memset(ds, 0, sizeof(*ds));
    ds->active = 1;
    ds->pad = (void *)0xD550;
    ds->joy = (void *)0xD550;
    ds->tri[0] = rh.tri_create();
    ds->tri[1] = rh.tri_create();
    assert(ds->tri[0] && ds->tri[1]);
    fly_arm();
    rh_trigger_item_code(1, 0x99);
    rh_trigger_pull(1, 0.0f);
    rh_trigger_racing(0.0f, 1, 1);
    uint8_t ds_strong_blk[RENHDRUM_DS5_EFFECTS_SIZE];
    b5_send_count = 0;
    memset(b5_last_blk, 0, sizeof(b5_last_blk));
    for (int k = 0; k < 120; k++) {
        t_us += 1000;
        stub_ns = t_us * 1000;
        RhDirEval d = {0};
        rh_dir_eval(&d, t_us);
        for (int s = 0; s < 2; s++)
            rh_ds_trigger_step(ds, t_us, s, d.ds_on && d.use[s], d.ds_on && d.ticked[s], d.out[s], d.ds_on);
        for (int s = 0; s < 2; s++)
            rh_ds_trigger_step(&rh_fly_slot, t_us, s,
                               d.fly_on && d.use[s], d.fly_on && d.ticked[s], d.out[s], d.fly_on);
        rh_fly_flush(t_us);
    }
    assert(b5_send_count >= 1 && b5_last_blk[10] == 0x25);
    memcpy(ds_strong_blk, b5_last_blk, sizeof(ds_strong_blk));
    /* Changing flydigi_triggers to Off, Rumble only, and Light must not drop or weaken DualSense. */
    for (int mode = 0; mode <= 2; mode++) {
        b5_send_count = 0;
        assert(rh_option_set("flydigi_triggers", mode) == RENHDRUM_OK);
        for (int k = 0; k < 20; k++) {
            t_us += 1000;
            stub_ns = t_us * 1000;
            RhDirEval d = {0};
            rh_dir_eval(&d, t_us);
            for (int s = 0; s < 2; s++)
                rh_ds_trigger_step(ds, t_us, s, d.ds_on && d.use[s], d.ds_on && d.ticked[s], d.out[s], d.ds_on);
            if (rh_fly_has_triggers()) {
                for (int s = 0; s < 2; s++)
                    rh_ds_trigger_step(&rh_fly_slot, t_us, s,
                                       d.fly_on && d.use[s], d.fly_on && d.ticked[s], d.out[s], d.fly_on);
                rh_fly_flush(t_us);
            }
        }
        if (mode < 2) {
            assert(b5_send_count == 0);
        } else {
            /* Turning the director back on for Apex 5 may re-emit the identical DualSense block, never Off or 50%. */
            assert(b5_send_count == 0 || memcmp(b5_last_blk, ds_strong_blk, sizeof(ds_strong_blk)) == 0);
        }
        assert(ds->dir_active[1] == 1);
    }
    /* Re-verify the director still serves DualSense at 100% strength after flydigi_triggers=2 (Light 50%). */
    rh_dir_resync_side(1);
    b5_send_count = 0;
    for (int k = 0; k < 10; k++) {
        t_us += 1000;
        stub_ns = t_us * 1000;
        RhDirEval d = {0};
        rh_dir_eval(&d, t_us);
        rh_ds_trigger_step(ds, t_us, 1, d.ds_on && d.use[1], d.ds_on && d.ticked[1], d.out[1], d.ds_on);
    }
    assert(b5_send_count >= 1 && memcmp(b5_last_blk, ds_strong_blk, sizeof(ds_strong_blk)) == 0);

    rh_trigger_item(1, RENHDRUM_ITEM_NONE);
    assert(rh_option_set("flydigi_triggers", 4) == RENHDRUM_OK);
    rh_xb_detach(NULL);
    rh.tri_destroy(ds->tri[0]);
    rh.tri_destroy(ds->tri[1]);
    memset(ds, 0, sizeof(*ds));
    sdl.send_effect = old_send;
    sdl.hid_write = NULL;
    sdl.hid_close = NULL;
    sdl.hid_read_timeout = NULL;
}

/* Answers that wait in the pad's queue, oldest first, and what the pad's triggers really do. */
static int late_q[16], late_n, late_lose_right, late_silent, late_pad[2];
static int late_write(void *h, const void *d, size_t n) {
    const uint8_t *r = d;
    assert(h == (void *)7 && n == 32 && fly_n < 64 && late_n < 16);
    memcpy(fly_log[fly_n], r, 32);
    const int i = fly_n++;
    if (late_silent) return 32;
    if (r[6] == 2 && r[7] == 0 && late_lose_right) { late_lose_right--; return 32; }   /* lost on the radio */
    late_pad[r[6] == 2] = r[7];
    late_q[late_n++] = i;
    return 32;
}
static int late_read(void *h, unsigned char *b, size_t n, int ms) {
    assert(h == (void *)7 && n >= 32 && ms >= 0);
    if (!late_n) { fake_sleep((DWORD)ms); return 0; }
    memset(b, 0, 32);
    b[0] = 4; b[1] = 0x5A; b[2] = 0xA5; b[3] = 0x51; b[4] = 1; b[6] = 1;
    memcpy(b + 7, fly_log[late_q[0]] + 7, 6);
    memmove(late_q, late_q + 1, (size_t)--late_n * sizeof(late_q[0]));
    return 32;
}

/* Detach right after a trigger write: the answer still on its way must not count for the release. It confirmed the left
   side, the left side's own answer then confirmed the right one, and a lost right command left that trigger on. */
static void check_flydigi_release_waits(void) {
    sdl.hid_write = late_write;
    sdl.hid_close = fly_close;
    sdl.hid_read_timeout = late_read;
    int64_t t_us = stub_ns / 1000 + 1000000;
    for (int k = 0; k < 4; k++) {   /* k & 1: the HD Triggers setting instead of a detach; k & 2: the pad goes silent */
        fly_arm();
        late_n = late_lose_right = late_silent = 0;
        rh_trigger_preset(0, RENHDRUM_TRIG_CRISP_SHOT, 1.0f);
        rh_trigger_preset(1, RENHDRUM_TRIG_CRISP_SHOT, 1.0f);
        fly_run(&t_us, 200);
        assert(late_pad[0] && late_pad[1]);
        rh_trigger_preset(0, RENHDRUM_TRIG_OFF, 0.0f);
        const int before = fly_n;
        for (int i = 0; i < 100 && fly_n == before; i++) fly_run(&t_us, 1);
        assert(fly_n == before + 1 && late_n == 1 && rh_fly.wait[0]);   /* Off for the left side, not read yet */
        late_lose_right = 1;
        if (k & 2) late_silent = 1, late_n = 0;
        fly_n = 0;
        const int64_t from_ns = stub_ns;
        if (k & 1) {
            assert(rh.store_set(rh_store, "flydigi_triggers", 0) == RENHDRUM_OK);
            rh_fly_sync();
            assert(rh.store_set(rh_store, "flydigi_triggers", 4) == RENHDRUM_OK);
        } else {
            rh_xb_detach(NULL);
        }
        assert(fly_n >= 2 && fly_log[0][6] == 1 && fly_log[1][6] == 2);   /* both sides get their command, silent or not */
        assert((stub_ns - from_ns) / 1000000 <= RH_FLY_FREE_MS + 2);
        if (!(k & 2)) assert(late_pad[0] == 0 && late_pad[1] == 0);
        rh_xb_detach(NULL);
        t_us = stub_ns / 1000;
    }
    rh_trigger_preset(0, RENHDRUM_TRIG_OFF, 0.0f);
    rh_trigger_preset(1, RENHDRUM_TRIG_OFF, 0.0f);
    sdl.hid_write = NULL;
    sdl.hid_close = NULL;
    sdl.hid_read_timeout = NULL;
}

/* The whole way from rh_attach through the worker thread, in real time. */
static uint16_t fly_vid(void *pad) { (void)pad; return 0x37D7; }
static uint16_t fly_pid(void *pad) { (void)pad; return 0x2501; }
static int fly_opens;
static void *fly_open(const char *path) {
    assert(strstr(path, "vid_37d7&pid_2501&mi_02&col01#cmd0"));
    fly_opens++;
    return (void *)7;
}
static int fly_grips, fly_peak;
static int fly_rumble(void *joy, uint16_t l, uint16_t r, uint32_t ms) {
    (void)joy; (void)ms;
    fly_grips++;
    if (l > fly_peak) fly_peak = l;
    if (r > fly_peak) fly_peak = r;
    return 0;
}

static void check_flydigi_attach(void) {
    UINT (WINAPI *period)(UINT);
    rh_load_proc(&period, LoadLibraryA("winmm.dll"), "timeBeginPeriod");
    period(1);
    setvbuf(stdout, NULL, _IONBF, 0);
    InterlockedExchange(&real_clock, 1);
    sdl.get_vid = fly_vid;
    sdl.get_pid = fly_pid;
    sdl.rumble_joy = fly_rumble;
    sdl.hid_open_path = fly_open;
    sdl.hid_write = fly_write;
    sdl.hid_close = fly_close;
    sdl.hid_read_timeout = fly_read;

    for (fly_pads = 0; fly_pads < 3; fly_pads++) {
        fly_n = fly_fail = fly_drop = fly_refuse = fly_ack = fly_chatter = fly_opens = 0;
        rh_attach((void *)1);
        assert(rh_xb_kind == 3);
        /* Triggers only when exactly one command collection exists: a second one could be another pad's. */
        assert(fly_opens == (fly_pads == 1) && rh_fly_has_triggers() == (fly_pads == 1));
        rh_trigger_preset(0, RENHDRUM_TRIG_CRISP_SHOT, 1.0f);

        fly_grips = fly_peak = 0;
        const int64_t from_ns = real_ns();
        while (real_ns() - from_ns < 600000000ll) {
            for (int s = 0; s < 2; s++) {
                const float a = (float)(real_ns() / 5000000 % 8) / 7.0f;   /* a new level every 5 ms */
                rh_vibration(s, a, 160.0f, a, 320.0f);
            }
            Sleep(1);
        }
        rh_trigger_preset(0, RENHDRUM_TRIG_OFF, 0.0f);
        rh_detach((void *)1);   /* the worker is done with the counters after this, but for one last stop */
        const int ran_ms = (int)((real_ns() - from_ns) / 1000000);
        printf("apex 5 attach: %d collections, %d rumble writes in %d ms, peak %d, %d trigger writes\n",
               fly_pads, fly_grips, ran_ms, fly_peak, fly_n);
        assert(fly_grips >= 5 && fly_grips <= ran_ms / 20 + 3);      /* 20 ms pacing, plus the stop */
        assert(fly_peak > 65535 * 12 / 100);                         /* the mapper alone stops at 12 % */
        assert(fly_pads == 1 ? fly_n >= 1 && fly_log[0][3] == 0x51 && fly_log[0][7] != 0 : fly_n == 0);
        if (fly_pads == 1) assert(fly_log[fly_n - 1][7] == 0);
    }
    rh_shutdown();
    InterlockedExchange(&real_clock, 0);
}
#endif

/* Pro: the core's strength bar (store "gain") scales an effect that plays alone, because the bridge shapes the mix. */
static long thud_energy(int gain) {
    assert(rh_store && rh.store_set(rh_store, "gain", gain) == RENHDRUM_OK);
    rh_engine = rh.create(false, true);
    assert(rh_engine);
    rh_fx_enable(1);
    rh_fx_state(0);
    int64_t t_us = stub_ns / 1000 + 400000;
    long sum = 0;
    for (int k = 0; k < 80; k++) {
        t_us += 5000;
        stub_ns = t_us * 1000;
        rh_fx_step(t_us);
        if (k == 2) assert(rh_fx_play(RENHDRUM_FX_THUD, 1.0f, 0.0f) == 1);
        uint8_t pkt[10];
        if (rh.tick(rh_engine, t_us, pkt) == 1) {
            for (int j = 0; j < 10; j++) sum += pkt[j];
        }
    }
    rh_fx_enable(0);
    rh.destroy(rh_engine);
    rh_engine = NULL;
    return sum;
}

static void check_pro_strength(void) {
    rh_store = rh.store_create();
    assert(rh_store);
    long full = thud_energy(100);
    long half = thud_energy(50);
    printf("thud energy: gain 100 -> %ld, gain 50 -> %ld\n", full, half);
    assert(half < full - full / 10);                  /* clearly smaller, not just different noise */
}

static void check_shutdown_reload_3x(void) {
    assert(rh_load() == 1);
    assert(rh_trigger_director_ok() == 1);
    assert(InterlockedCompareExchange(&rh_snd_tbl_ready, 0, 0) == 1);
    assert(rh_trigger_item_rules("0x99=KART\n0x1E=BOW\n") == 2);
    assert(rh_sound_table_rules("hit*=HIT\n") == 1);
    rh_trigger_external(0, 1);

    for (int round = 0; round < 3; round++) {
        rh_shutdown();
        assert(rh_trigger_director_ok() == 0);
        assert(InterlockedCompareExchange(&rh_snd_tbl_ready, 0, 0) == 0);

        assert(rh_load() == 1);
        assert(rh_trigger_director_ok() == 1);
        assert(InterlockedCompareExchange(&rh_snd_tbl_ready, 0, 0) == 1);

        /* Without re-registering rules, item code 0x99 still activates kart on side 1, while side 0 stays external. */
        rh_trigger_item_code(0, 0x99);
        rh_trigger_item_code(1, 0x99);
        uint32_t t = (uint32_t)(stub_ns / 1000000);
        int side0_sent = 0;
        int side1_mode = 0;
        for (int step = 0; step < 60; step++) {
            t += 5;
            stub_ns = (int64_t)t * 1000000ll;
            rh_trigger_pull(0, 0.0f);
            rh_trigger_pull(1, 0.0f);
            rh_trigger_racing(0.0f, 1, 1);
            uint8_t out[11];
            if (rh.dir_tick(rh_dir, 0, t, out) == 1) side0_sent++;
            if (rh.dir_tick(rh_dir, 1, t, out) == 1) side1_mode = out[0];
        }
        assert(side0_sent == 0);
        assert(side1_mode == 0x25);
        assert(rh_saved_snd_rules != NULL && strcmp(rh_saved_snd_rules, "hit*=HIT\n") == 0);
    }
    rh_trigger_external(0, 0);
}

static int b5_send_count;
static uint8_t b5_last_blk[RENHDRUM_DS5_EFFECTS_SIZE];
static int b5_send_effect(void *p, const void *d, int n) {
    (void)p;
    if (n == RENHDRUM_DS5_EFFECTS_SIZE) {
        memcpy(b5_last_blk, d, RENHDRUM_DS5_EFFECTS_SIZE);
        b5_send_count++;
    }
    return 1;
}

static void check_trigger_external_handover(void) {
    assert(rh_load() == 1);
    int (*old_send)(void *, const void *, int) = sdl.send_effect;
    sdl.send_effect = b5_send_effect;

    /* USB slot: no force held -> hand-over sends nothing; force held -> sends one Off (0x05) once. */
    RhDsSlot *slot = &rh_ds_slots[0];
    slot->active = 1;
    slot->joy = (void *)0xB501;
    slot->bt_report36 = 0;
    slot->trig_held[1] = 0;
    b5_send_count = 0;
    rh_trigger_external(1, 1);
    assert(b5_send_count == 0);

    rh_trigger_external(1, 0);
    slot->trig_held[1] = 1;
    b5_send_count = 0;
    memset(b5_last_blk, 0, sizeof(b5_last_blk));
    rh_trigger_external(1, 1);
    assert(b5_send_count == 1);
    assert((b5_last_blk[0] & 0x04) != 0 && b5_last_blk[10] == 0x05);
    assert(slot->trig_held[1] == 0);
    rh_trigger_external(1, 1);
    assert(b5_send_count == 1);

    /* BT 0x36 slot: no force held -> no release state; force held -> one Off block in 0x36, then silent. */
    rh_trigger_external(1, 0);
    slot->bt_report36 = 1;
    slot->bt_effect_set[1] = 0;
    slot->bt_release_once[1] = 0;
    slot->trig_held[1] = 0;
    rh_trigger_external(1, 1);
    uint8_t state47[RENHDRUM_DS5_EFFECTS_SIZE];
    assert(rh_ds_build_bt_trigger_state(slot, state47) == 0);

    rh_trigger_external(1, 0);
    slot->trig_held[1] = 1;
    slot->bt_effect_set[1] = 1;
    slot->bt_effect[1][0] = 0x25;
    rh_trigger_external(1, 1);
    assert(slot->trig_held[1] == 0 && slot->bt_effect_set[1] == 0);
    assert(rh_ds_build_bt_trigger_state(slot, state47) == 1);
    assert((state47[0] & 0x04) != 0 && state47[10] == 0x05);
    assert(rh_ds_build_bt_trigger_state(slot, state47) == 0);

    rh_trigger_external(1, 0);
    slot->active = 0;
    slot->joy = NULL;
    slot->bt_report36 = 0;
    sdl.send_effect = old_send;
}

static void check_xbox_kart_by_code(void) {
    assert(rh_load() == 1);
    assert(rh_trigger_item_rules("0x99=KART\n0x1E=BOW\n") == 2);

    rh_xb_pad = (void *)0xB601;
    rh_xb_triggers = 1;
    rh_xb_tri[0] = rh_xb_tri[1] = NULL;
    rh_xb_tri_level[0] = rh_xb_tri_level[1] = 0;
    rh_xb_kart_level[0] = rh_xb_kart_level[1] = 0;
    rh_xb_tri_due = 0;
    rh_fx_flags = 0;

    /* Selecting kart by code produces the same non-zero Xbox trigger level as by kind. */
    uint16_t peak_code = 0, peak_kind = 0;
    uint32_t t = (uint32_t)(stub_ns / 1000000);
    rh_trigger_item_code(1, 0x99);
    for (int k = 0; k < 120; k++) {
        t += 5;
        stub_ns = (int64_t)t * 1000000ll;
        rh_trigger_pull(1, 1.0f);
        rh_trigger_racing(0.8f, 1, 1);
        rh_xb_tri_step((int64_t)t * 1000ll);
        if (rh_xb_tri_level[1] > peak_code) peak_code = rh_xb_tri_level[1];
    }
    assert(peak_code > 0);

    /* Leaving kart by code clears both kart and trigger levels back to 0. */
    rh_trigger_item_code(1, 0x1E);
    for (int k = 0; k < 160; k++) {
        t += 5;
        stub_ns = (int64_t)t * 1000000ll;
        rh_trigger_pull(1, 0.0f);
        rh_xb_tri_step((int64_t)t * 1000ll);
    }
    assert(rh_xb_kart_level[1] == 0 && rh_xb_tri_level[1] == 0);

    rh_trigger_item(1, RENHDRUM_ITEM_KART);
    for (int k = 0; k < 120; k++) {
        t += 5;
        stub_ns = (int64_t)t * 1000000ll;
        rh_trigger_pull(1, 1.0f);
        rh_trigger_racing(0.8f, 1, 1);
        rh_xb_tri_step((int64_t)t * 1000ll);
        if (rh_xb_tri_level[1] > peak_kind) peak_kind = rh_xb_tri_level[1];
    }
    assert(peak_code == peak_kind);

    rh_trigger_item(1, RENHDRUM_ITEM_NONE);
    for (int k = 0; k < 160; k++) {
        t += 5;
        stub_ns = (int64_t)t * 1000000ll;
        rh_trigger_pull(1, 0.0f);
        rh_xb_tri_step((int64_t)t * 1000ll);
    }
    assert(rh_xb_kart_level[1] == 0 && rh_xb_tri_level[1] == 0);

    rh_xb_pad = NULL;
    rh_xb_triggers = 0;
}

static void check_dir_resync_skips_external(void) {
    assert(rh_load() == 1);
    assert(rh_trigger_item_rules("0x99=KART\n") == 1);
    rh_trigger_external(0, 1);
    rh_trigger_external(1, 0);
    rh_trigger_item_code(0, 0x99);
    rh_trigger_item_code(1, 0x99);

    uint32_t t = (uint32_t)(stub_ns / 1000000);
    int mode1 = 0;
    for (int k = 0; k < 60; k++) {
        t += 5;
        stub_ns = (int64_t)t * 1000000ll;
        rh_trigger_pull(0, 0.0f);
        rh_trigger_pull(1, 0.0f);
        rh_trigger_racing(0.0f, 1, 1);
        uint8_t out[11];
        assert(rh.dir_tick(rh_dir, 0, t, out) == 0);
        if (rh.dir_tick(rh_dir, 1, t, out) == 1) mode1 = out[0];
    }
    assert(mode1 == 0x25);

    /* Preset on then off resyncs side 1 so the director re-emits 0x25; side 0 stays external. */
    rh_trigger_preset(1, 1, 1.0f);
    rh_trigger_preset(1, RENHDRUM_TRIG_OFF, 0.0f);
    rh_dir_resync_side(0);
    t += 5;
    stub_ns = (int64_t)t * 1000000ll;
    rh_trigger_pull(0, 0.0f);
    rh_trigger_pull(1, 0.0f);
    rh_trigger_racing(0.0f, 1, 1);
    uint8_t out[11];
    assert(rh.dir_tick(rh_dir, 0, t, out) == 0);
    assert(rh.dir_tick(rh_dir, 1, t, out) == 1 && out[0] == 0x25);

    rh_trigger_external(0, 0);
    rh_trigger_item(0, RENHDRUM_ITEM_NONE);
    rh_trigger_item(1, RENHDRUM_ITEM_NONE);
}

static int16_t xb_right_held(void *p, int axis) {
    (void)p;
    return axis == 5 ? 32767 : 0;
}

static void check_xbox_trigger_options(void) {
    assert(rh_load() == 1);
    assert(rh.xb_set_trigger_rumble != NULL && rh.tri_set_xbox_enabled != NULL);
    assert(rh_trigger_item_rules("0x99=KART\n") == 1);

    rh_xb = rh.xb_create(false);
    assert(rh_xb != NULL);
    rh_xb_pad = (void *)0xC201;
    rh_xb_joy = NULL;
    rh_xb_kind = 0;
    rh_xb_triggers = 1;
    rh_xb_tri[0] = rh.tri_create();
    rh_xb_tri[1] = rh.tri_create();
    assert(rh_xb_tri[0] != NULL && rh_xb_tri[1] != NULL);

    /* Both switches off: grips still rumble, trigger rumble and kart triggers stay 0. */
    assert(rh_option_set("xbox_trigger_rumble", 0) == RENHDRUM_OK);
    assert(rh_option_set("xbox_reactive_triggers", 0) == RENHDRUM_OK);
    int64_t t_us = stub_ns / 1000;
    int grips = 0;
    for (int k = 0; k < 60; k++) {
        t_us += 5000;
        stub_ns = t_us * 1000;
        rh.xb_push(rh_xb, t_us, false, 1.0f, 160.0f, 1.0f, 320.0f);
        rh.xb_push(rh_xb, t_us, true, 1.0f, 160.0f, 1.0f, 320.0f);
        uint16_t m[4] = {0, 0, 0, 0};
        if (rh.xb_tick(rh_xb, t_us, m) == 1) {
            if (m[0] || m[1]) grips = 1;
            assert(m[2] == 0 && m[3] == 0);
        }
    }
    assert(grips);

    rh_trigger_item_code(1, 0x99);
    for (int k = 0; k < 120; k++) {
        t_us += 5000;
        stub_ns = t_us * 1000;
        rh_trigger_pull(1, 1.0f);
        rh_trigger_racing(0.8f, 1, 1);
        rh_xb_tri_step(t_us);
        assert(rh_xb_tri_level[1] == 0);
    }

    /* Turn trigger rumble back on while reactive triggers remain off -> kart still 0, rumble triggers resume. */
    assert(rh_option_set("xbox_trigger_rumble", 1) == RENHDRUM_OK);
    int trig_rumble = 0;
    for (int burst = 0; burst < 4; burst++) {
        for (int k = 0; k < 24; k++) {
            t_us += 5000;
            stub_ns = t_us * 1000;
            rh.xb_push(rh_xb, t_us, false, 0.0f, 160.0f, 0.0f, 320.0f);
            rh.xb_push(rh_xb, t_us, true, 0.0f, 160.0f, 0.0f, 320.0f);
            uint16_t m[4] = {0, 0, 0, 0};
            (void)rh.xb_tick(rh_xb, t_us, m);
        }
        for (int k = 0; k < 16; k++) {
            t_us += 5000;
            stub_ns = t_us * 1000;
            rh.xb_push(rh_xb, t_us, false, 1.0f, 160.0f, 1.0f, 320.0f);
            rh.xb_push(rh_xb, t_us, true, 1.0f, 160.0f, 1.0f, 320.0f);
            uint16_t m[4] = {0, 0, 0, 0};
            if (rh.xb_tick(rh_xb, t_us, m) == 1 && (m[2] || m[3])) trig_rumble = 1;
            rh_trigger_pull(1, 1.0f);
            rh_trigger_racing(0.8f, 1, 1);
            rh_xb_tri_step(t_us);
            assert(rh_xb_tri_level[1] == 0);
        }
    }
    assert(trig_rumble);

    /* Trigger rumble off, reactive triggers on (the defaults), effects off: the grips play the trigger pulses, the
       trigger motors stay free, and the trigger the player holds still answers a hit. The other one does not. */
    rh_trigger_item(1, RENHDRUM_ITEM_NONE);
    assert(rh_option_set("xbox_reactive_triggers", 1) == RENHDRUM_OK);
    assert(rh_option_set("xbox_trigger_rumble", 0) == RENHDRUM_OK);
    assert(rh_xb_folded && !rh_xb_trigger_rumble && rh_xb_reactive_triggers);
    assert(InterlockedCompareExchange(&rh_fx_want, 0, 0) == 0);
    int16_t (*old_axis)(void *, int) = sdl.get_axis;
    sdl.get_axis = xb_right_held;
    int reacted = 0, grip_hit = 0;
    for (int k = 0; k < 600; k++) {
        t_us += 5000;
        stub_ns = t_us * 1000;
        const float a = (k % 140) < 10 && k >= 200 ? 0.9f : 0.0f;
        for (int s = 0; s < 2; s++) {
            rh.xb_push(rh_xb, t_us, s == 1, a, 120.0f, a, 250.0f);
            rh_xb_tri_sample[s][0] = a;
            rh_xb_tri_sample[s][1] = 120.0f;
            rh_xb_tri_sample[s][2] = a;
            rh_xb_tri_sample[s][3] = 250.0f;
            rh_xb_tri_fresh[s] = 1;
        }
        uint16_t m[4] = {0, 0, 0, 0};
        if (rh.xb_tick(rh_xb, t_us, m) == 1) {
            assert(m[2] == 0 && m[3] == 0);
            if (m[0] || m[1]) grip_hit = 1;
        }
        rh_xb_tri_step(t_us);
        assert(rh_xb_tri_level[0] == 0);
        if (rh_xb_tri_level[1]) reacted = 1;
    }
    assert(grip_hit && reacted);
    sdl.get_axis = old_axis;

    rh_xb_detach(NULL);
}

static int f1_fired;
static int16_t f1_axis_hook(void *p, int axis) {
    (void)p;
    if (f1_fired == 1 && axis == 5) {
        f1_fired = 2;
        rh_trigger_preset(1, RENHDRUM_TRIG_TENSION, 1.0f);
    }
    return 0;
}

static void check_trigger_preset_during_axis_read(void) {
    assert(rh_load() == 1);
    int16_t (*old_axis)(void *, int) = sdl.get_axis;
    int (*old_send)(void *, const void *, int) = sdl.send_effect;
    sdl.get_axis = f1_axis_hook;
    sdl.send_effect = b5_send_effect;

    RhDsSlot *slot = &rh_ds_slots[0];
    slot->active = 1;
    slot->pad = (void *)0xF101;
    slot->joy = (void *)0xF101;
    slot->bt_report36 = 0;
    slot->tri[1] = rh.tri_create();
    slot->preset[1] = rh.preset_create();
    slot->preset_gen[1] = InterlockedCompareExchange(&rh_preset_gen[1], 0, 0);
    slot->preset_active[1] = 0;
    slot->pulse_until_ms[1] = 0;
    slot->tri_last_valid[1] = 0;
    slot->dir_active[1] = 0;
    slot->trig_held[1] = 0;
    assert(slot->tri[1] != NULL && slot->preset[1] != NULL);

    uint8_t dummy_dir[11] = {0};
    b5_send_count = 0;
    memset(b5_last_blk, 0, sizeof(b5_last_blk));
    f1_fired = 1;
    int64_t t_us = stub_ns / 1000 + 50000;
    stub_ns = t_us * 1000;
    /* Worker decided use_dir=1 before reading axes, then preset arrives during axis read. */
    rh_ds_trigger_step(&rh_ds_slots[0], t_us, 1, 1, 0, dummy_dir, 1);
    assert(f1_fired == 2);
    assert(b5_send_count == 1);
    assert((b5_last_blk[0] & 0x04) != 0 && b5_last_blk[10] != 0x05);

    rh_trigger_preset(1, RENHDRUM_TRIG_OFF, 0.0f);
    rh.tri_destroy(slot->tri[1]);
    rh.preset_destroy(slot->preset[1]);
    slot->tri[1] = NULL;
    slot->preset[1] = NULL;
    slot->active = 0;
    slot->pad = NULL;
    slot->joy = NULL;
    sdl.get_axis = old_axis;
    sdl.send_effect = old_send;
}

static DWORD WINAPI b9_release_thread(void *arg) {
    (void)arg;
    Sleep(20);
    AcquireSRWLockExclusive(&rh_worker_sync_lock);
    rh_worker_epoch++;
    ReleaseSRWLockExclusive(&rh_worker_sync_lock);
    WakeAllConditionVariable(&rh_worker_sync_cv);
    return 0;
}

static void check_detach_worker_wait(void) {
    /* 1. Even epoch: returns immediately. */
    rh_worker_epoch = 4;
    rh_worker_tid = 0;
    ULONGLONG t0 = GetTickCount64();
    rh_wait_worker_idle(500);
    assert(GetTickCount64() - t0 < 100);

    /* 2. Odd epoch called from the worker thread itself: skips waiting immediately. */
    rh_worker_epoch = 5;
    InterlockedExchange(&rh_worker_tid, (LONG)GetCurrentThreadId());
    t0 = GetTickCount64();
    rh_wait_worker_idle(5000);
    assert(GetTickCount64() - t0 < 100);
    InterlockedExchange(&rh_worker_tid, 0);

    /* 3. Odd epoch stuck (simulates SDL joystick lock held by caller): bounded timeout returns without deadlock. */
    rh_worker_epoch = 7;
    t0 = GetTickCount64();
    rh_wait_worker_idle(40);
    ULONGLONG dt = GetTickCount64() - t0;
    assert(dt >= 30 && dt < 400);

    /* 4. Odd epoch finishes normally on background thread: wakes up and returns once even. */
    rh_worker_epoch = 9;
    HANDLE th = CreateThread(NULL, 0, b9_release_thread, NULL, 0, NULL);
    assert(th != NULL);
    t0 = GetTickCount64();
    rh_wait_worker_idle(1000);
    assert(GetTickCount64() - t0 < 500);
    assert((rh_worker_epoch & 1u) == 0);
    WaitForSingleObject(th, 1000);
    CloseHandle(th);
}

static volatile LONG p3_writes;
static int64_t p3_write_ns[256];
static int p3_hid_write_lag(void *h, const void *d, size_t n) {
    (void)h; (void)d;
    LONG k = InterlockedIncrement(&p3_writes);
    if (k <= 256) p3_write_ns[k - 1] = hos_now_ns();
    if (k == 10) Sleep(90);
    return (int)n;
}

static void check_bt_lag_drops_missed_and_continues(void) {
    assert(rh_load() == 1);
    int (*old_hw)(void *, const void *, size_t) = sdl.hid_write;
    sdl.hid_write = p3_hid_write_lag;
    InterlockedExchange(&real_clock, 1);
    p3_writes = 0;

    RhDsSlot *slot = &rh_ds_slots[0];
    slot->active = 1;
    slot->is_bt = 1;
    slot->bt_report36 = 0;
    slot->dsp = rh.ds_create(100, false);
    assert(slot->dsp != NULL);
    rh.ds_set_half_target(slot->dsp, false, 0.5f, 160.0f, 0.3f, 320.0f);
    slot->bt_hid = (void *)0xB701;
    InterlockedExchange(&slot->bt_run, 1);

    HANDLE th = CreateThread(NULL, 0, rh_ds_bt_worker, (void *)(intptr_t)0, 0, NULL);
    assert(th != NULL);
    Sleep(550);
    InterlockedExchange(&slot->bt_run, 0);
    assert(WaitForSingleObject(th, 2000) == WAIT_OBJECT_0);
    CloseHandle(th);

    LONG total = p3_writes;
    assert(total >= 25); /* kept sending after the 90 ms lag instead of stopping */
    int burst = 0;
    int64_t t11 = p3_write_ns[10]; /* 11th write (index 10), right after the 90 ms lag on write 10 */
    for (LONG i = 10; i < total && i < 256; i++) {
        if (p3_write_ns[i] - t11 <= 5000000LL) burst++;
    }
    assert(burst <= 2);

    rh.ds_destroy(slot->dsp);
    slot->dsp = NULL;
    slot->bt_hid = NULL;
    slot->active = 0;
    slot->is_bt = 0;
    InterlockedExchange(&real_clock, 0);
    sdl.hid_write = old_hw;
}

static void check_ds_reset_power_reduction(void) {
    int (*old_send)(void *, const void *, int) = sdl.send_effect;
    sdl.send_effect = b5_send_effect;
    b5_send_count = 0;
    memset(b5_last_blk, 0xFF, sizeof(b5_last_blk));
    rh_ds_reset_power_reduction((void *)0xD501);
    assert(b5_send_count == 1);
    assert((b5_last_blk[0] & 0x03) == 0 && b5_last_blk[0] == 0);
    assert(b5_last_blk[1] == 0x40);
    assert(b5_last_blk[36] == 0);
    for (int i = 0; i < RENHDRUM_DS5_EFFECTS_SIZE; i++) {
        if (i != 1) assert(b5_last_blk[i] == 0);
    }
    sdl.send_effect = old_send;
}

static void check_ini_save_preserves_comments_and_unknown_keys(void) {
    assert(rh_load() == 1);
    WCHAR ini_path[MAX_PATH], tmp_path[MAX_PATH];
    assert(rh_build_exe_sibling_path(L"renhdrum.ini", ini_path, MAX_PATH));
    assert(rh_build_exe_sibling_path(L"renhdrum.ini.tmp", tmp_path, MAX_PATH));

    FILE *f = _wfopen(ini_path, L"w");
    assert(f != NULL);
    fputs("# user comment\n; semicolon note\n[RenHDrum]\nfuture_option=7\ngain=80", f);
    fclose(f);

    assert(rh_option_set("gain", 90) == RENHDRUM_OK);

    /* Temp file must not remain after atomic rename. */
    assert(GetFileAttributesW(tmp_path) == INVALID_FILE_ATTRIBUTES);

    f = _wfopen(ini_path, L"r");
    assert(f != NULL);
    char buf[8192];
    size_t n = fread(buf, 1, sizeof(buf) - 1, f);
    buf[n] = '\0';
    fclose(f);

    assert(strstr(buf, "# user comment") != NULL);
    assert(strstr(buf, "; semicolon note") != NULL);
    assert(strstr(buf, "[RenHDrum]") != NULL);
    assert(strstr(buf, "future_option=7") != NULL);
    assert(strstr(buf, "gain=90") != NULL);
    assert(strstr(buf, "gain=80") == NULL);

    /* Restore default gain and clean up test ini. */
    assert(rh_option_set("gain", 100) == RENHDRUM_OK);
    DeleteFileW(ini_path);
}

#ifdef RENHDRUM_LAB_BENCH
static void check_bt_lab_variants(void) {
    assert(rh_load() == 1);
    RenHdcDualSenseDsp *dsp_def = rh.ds_create(100, false);
    RenHdcDualSenseDsp *dsp_ref = rh.ds_create(100, false);
    assert(dsp_def != NULL && dsp_ref != NULL);

    uint8_t r142[RENHDRUM_DS5_BT_REPORT_SIZE];
    uint8_t r142_orig[RENHDRUM_DS5_BT_REPORT_SIZE];
    uint8_t r142_ref255[RENHDRUM_DS5_BT_REPORT_SIZE];
    assert(rh.ds_build_bt_report(dsp_def, RENHDRUM_DS5_BT_BUFFER_LENGTH_DEFAULT, r142) >= 0);
    memcpy(r142_orig, r142, sizeof(r142));
    assert(rh.ds_build_bt_report(dsp_ref, 0xFF, r142_ref255) >= 0);

    /* 1. No env var set: report is untouched bit-for-bit. */
    RhBtLabOpts o = { -1, -1, 0, 0 };
    int was_idle = 1;
    uint8_t ctr = 0;
    rh_bt_lab_patch_report(&o, 0, r142, sizeof(r142), &was_idle, &ctr);
    assert(memcmp(r142, r142_orig, sizeof(r142)) == 0);

    /* 2. Override 0x32 byte 9 to 0xFF: must match core's own 0xFF report + CRC32 byte-for-byte. */
    o.bt32_buf = 255;
    rh_bt_lab_patch_report(&o, 0, r142, sizeof(r142), &was_idle, &ctr);
    assert(memcmp(r142, r142_ref255, sizeof(r142)) == 0);

    /* 3. Fill bytes 5..9 on 0x32 with buffer 32 and verify CRC32. */
    memcpy(r142, r142_orig, sizeof(r142));
    o.bt32_buf = 32;
    o.bt32_fill_all5 = 1;
    rh_bt_lab_patch_report(&o, 0, r142, sizeof(r142), &was_idle, &ctr);
    for (int i = 5; i <= 9; i++) assert(r142[i] == 32);
    uint32_t expected_crc = rh_bt_lab_crc32(r142, sizeof(r142) - 4);
    uint32_t got_crc = (uint32_t)r142[138] | ((uint32_t)r142[139] << 8) |
                       ((uint32_t)r142[140] << 16) | ((uint32_t)r142[141] << 24);
    assert(got_crc == expected_crc);

    /* 4. Override only byte 9 on 0x36 to 32 (bytes 5..8 remain 64) + reset counter after idle. */
    uint8_t r36[RENHDRUM_DS5_BT36_REPORT_SIZE];
    assert(rh.ds_build_bt36_report(dsp_def, NULL, 0, r36) >= 0);
    for (int i = 5; i <= 9; i++) assert(r36[i] == 64);
    RhBtLabOpts o36 = { -1, 32, 0, 1 };
    was_idle = 1;
    ctr = 77;
    rh_bt_lab_patch_report(&o36, 1, r36, sizeof(r36), &was_idle, &ctr);
    for (int i = 5; i <= 8; i++) assert(r36[i] == 64);
    assert(r36[9] == 32);
    assert(r36[10] == 0 && !was_idle && ctr == 1);
    uint32_t crc36 = rh_bt_lab_crc32(r36, sizeof(r36) - 4);
    uint32_t got36 = (uint32_t)r36[394] | ((uint32_t)r36[395] << 8) |
                     ((uint32_t)r36[396] << 16) | ((uint32_t)r36[397] << 24);
    assert(got36 == crc36);

    /* Next packet increments counter to 1; after idle gap, resets back to 0. */
    rh_bt_lab_patch_report(&o36, 1, r36, sizeof(r36), &was_idle, &ctr);
    assert(r36[10] == 1 && ctr == 2);
    was_idle = 1;
    rh_bt_lab_patch_report(&o36, 1, r36, sizeof(r36), &was_idle, &ctr);
    assert(r36[10] == 0 && ctr == 1);

    rh.ds_destroy(dsp_def);
    rh.ds_destroy(dsp_ref);
}
#endif

/* Sound-shaped haptics (touch) bridge checks against the real core DLL. */
static float touch_rms_motors(const float *buf, int frames) {
    double sum = 0.0;
    for (int i = 0; i < frames; i++) {
        float l = buf[i * 4 + 2];
        float r = buf[i * 4 + 3];
        sum += (double)l * (double)l + (double)r * (double)r;
    }
    return frames > 0 ? (float)sqrt(sum / (double)(frames * 2)) : 0.0f;
}

static void touch_fill_wave(float *pcm, size_t n) {
    for (size_t i = 0; i < n; i++) {
        pcm[i] = 0.8f * sinf((float)i * 2.0f * 3.14159265f * 180.0f / 48000.0f);
    }
}

static RenHdcTouchInfo touch_sample_info(void) {
    RenHdcTouchInfo info;
    info.low = 0.8f;
    info.hz = 160.0f;
    info.tail_ms = 200;
    info.hit_ms = 20;
    info.sound = 0.7f;
    info.grain = 0.4f;
    return info;
}

static int32_t (*touch_real_push)(RenHdcDualSenseDsp *, int32_t, const float *, size_t);
static RenHdcDualSenseDsp *touch_limit_dsp;
static int32_t touch_push_limit(RenHdcDualSenseDsp *dsp, int32_t id, const float *x, size_t n) {
    if (dsp == touch_limit_dsp && n > 300) n = 300;
    return touch_real_push(dsp, id, x, n);
}

static int32_t (*touch_real_set_spk)(RenHdcDualSenseDsp *, int32_t);
static int32_t (*touch_real_set_game_spk)(RenHdcDualSenseDsp *, int32_t);
static int touch_spk_pct;
static int touch_game_spk_val;
static int touch_spk_calls;
static int touch_game_spk_calls;
static int32_t touch_spy_set_spk(RenHdcDualSenseDsp *dsp, int32_t pct) {
    touch_spk_pct = pct;
    touch_spk_calls++;
    return touch_real_set_spk(dsp, pct);
}
static int32_t touch_spy_set_game_spk(RenHdcDualSenseDsp *dsp, int32_t on) {
    touch_game_spk_val = on;
    touch_game_spk_calls++;
    return touch_real_set_game_spk(dsp, on);
}

static void check_touch_reaches_every_dualsense(void) {
    /* touch reaches every dualsense */
    assert(rh_load() && rh.ds_touch_hit && rh.ds_touch_push && rh.ds_touch_reset);
    rh_set_enabled(1);
    rh_fx_enable(0);
    RenHdcTouchInfo info = touch_sample_info();
    float pcm[2048];
    touch_fill_wave(pcm, 2048);

    /* No DualSense attached or effects off: returns 0. */
    assert(rh_touch_hit(&info, 0, 0.3f) == 0);
    RenHdcDualSenseDsp *dspA = rh.ds_create(100, false);
    RenHdcDualSenseDsp *dspB = rh.ds_create(100, false);
    assert(dspA && dspB);
    rh_ds_slots[0].active = 1;
    rh_ds_slots[0].pad = (void *)0xE001;
    rh_ds_slots[0].pid = 0x0CE6;
    rh_ds_slots[0].dsp = dspA;
    rh_ds_slots[0].audio_stream = (void *)0x1111;
    rh_ds_slots[1].active = 1;
    rh_ds_slots[1].pad = (void *)0xE002;
    rh_ds_slots[1].pid = 0x0CE6;
    rh_ds_slots[1].dsp = dspB;
    rh_ds_slots[1].audio_stream = (void *)0x2222;
    assert(rh_touch_hit(&info, 0, 0.3f) == 0);

    /* Effects on, HD Rumble off: returns 0. */
    rh_fx_enable(1);
    InterlockedExchange(&rh_enabled, 0);
    assert(rh_touch_hit(&info, 0, 0.3f) == 0);
    InterlockedExchange(&rh_enabled, 1);

    /* Both DualSense pads receive touch and render non-silent motor output. */
    rh_touch_reset();
    int id = rh_touch_hit(&info, 0, 0.35f);
    assert(id > 0);
    assert(rh_touch_push(id, pcm, 1536) == 1536);
    float outA[512 * 4], outB[512 * 4];
    assert(rh.ds_fill_f32(dspA, outA, 512) == RENHDRUM_OK);
    assert(rh.ds_fill_f32(dspB, outB, 512) == RENHDRUM_OK);
    assert(touch_rms_motors(outA, 512) > 0.01f);
    assert(touch_rms_motors(outB, 512) > 0.01f);

    /* rh_touch_push returns the smallest count accepted across live DualSense pads. */
    touch_real_push = rh.ds_touch_push;
    touch_limit_dsp = dspB;
    rh.ds_touch_push = touch_push_limit;
    assert(rh_touch_push(id, pcm, 512) == 300);
    rh.ds_touch_push = touch_real_push;
    touch_limit_dsp = NULL;

    /* 16-entry map evicts the oldest entry when full. */
    rh_touch_reset();
    int first_id = rh_touch_hit(&info, 0, 0.25f);
    assert(first_id > 0);
    int last_id = first_id;
    for (int k = 1; k < 17; k++) {
        last_id = rh_touch_hit(&info, 0, 0.25f);
        assert(last_id > 0);
    }
    assert(rh_touch_push(first_id, pcm, 256) == 0);
    assert(rh_touch_push(last_id, pcm, 256) == 256);

    /* rh_fx_play_others skips DualSense slots so they do not double-rumble. */
    RenHdcEngine *eng = rh.create(false, true);
    assert(eng);
    rh_engine = eng;
    int64_t t_us = stub_ns / 1000 + 3000000;
    stub_ns = t_us * 1000;
    rh_fx_step(t_us);
    assert(rh_fx[RH_FX_PRO] && rh_fx[RH_FX_DS0] && rh_fx[RH_FX_DS0 + 1]);
    assert(rh_fx_play_others(RENHDRUM_FX_THUD, 0.8f, 0.0f) == 1);
    rh_engine = NULL;
    t_us += 5000;
    stub_ns = t_us * 1000;
    rh_fx_step(t_us);
    assert(!rh_fx[RH_FX_PRO]);
    assert(rh_fx_play_others(RENHDRUM_FX_THUD, 0.8f, 0.0f) == 0);
    rh.destroy(eng);

    rh_touch_reset();
    rh_fx_enable(0);
    memset(&rh_ds_slots[0], 0, sizeof(rh_ds_slots[0]));
    memset(&rh_ds_slots[1], 0, sizeof(rh_ds_slots[1]));
    rh.ds_destroy(dspA);
    rh.ds_destroy(dspB);
}

static void check_touch_keeps_the_game_rumble(void) {
    /* touch keeps the game rumble */
    assert(rh_load() && rh.ds_touch_hit && rh.ds_touch_push && rh.ds_touch_reset);
    RenHdcDualSenseDsp *dsp_base = rh.ds_create(100, false);
    RenHdcDualSenseDsp *dsp_mix = rh.ds_create(100, false);
    assert(dsp_base && dsp_mix);
    rh_ds_slots[0].active = 1;
    rh_ds_slots[0].pad = (void *)0xE010;
    rh_ds_slots[0].dsp = dsp_mix;
    rh_set_enabled(1);
    rh_fx_enable(1);

    assert(rh.ds_set_half_target(dsp_base, false, 0.6f, 160.0f, 0.4f, 320.0f) == RENHDRUM_OK);
    assert(rh.ds_set_half_target(dsp_base, true, 0.6f, 160.0f, 0.4f, 320.0f) == RENHDRUM_OK);
    assert(rh.ds_set_half_target(dsp_mix, false, 0.6f, 160.0f, 0.4f, 320.0f) == RENHDRUM_OK);
    assert(rh.ds_set_half_target(dsp_mix, true, 0.6f, 160.0f, 0.4f, 320.0f) == RENHDRUM_OK);

    RenHdcTouchInfo info = touch_sample_info();
    float pcm[2048];
    touch_fill_wave(pcm, 2048);
    int id = rh_touch_hit(&info, 0, 0.35f);
    assert(id > 0);
    assert(rh_touch_push(id, pcm, 2048) == 2048);

    float out_base[1024 * 4], out_mix[1024 * 4];
    assert(rh.ds_fill_f32(dsp_base, out_base, 1024) == RENHDRUM_OK);
    assert(rh.ds_fill_f32(dsp_mix, out_mix, 1024) == RENHDRUM_OK);
    float rms_base = touch_rms_motors(out_base, 1024);
    float rms_mix = touch_rms_motors(out_mix, 1024);
    printf("touch fixed keeps game rumble: base_rms=%.4f mix_rms=%.4f\n", (double)rms_base, (double)rms_mix);
    assert(rms_base > 0.05f && rms_mix >= rms_base * 0.999f);

    rh_touch_reset();
    rh_fx_enable(0);
    memset(&rh_ds_slots[0], 0, sizeof(rh_ds_slots[0]));
    rh.ds_destroy(dsp_base);
    rh.ds_destroy(dsp_mix);
}

static void check_touch_reset_is_silent(void) {
    /* touch reset is silent */
    assert(rh_load() && rh.ds_touch_hit && rh.ds_touch_push && rh.ds_touch_reset);
    RenHdcDualSenseDsp *dsp = rh.ds_create(100, false);
    assert(dsp);
    rh_ds_slots[0].active = 1;
    rh_ds_slots[0].pad = (void *)0xE020;
    rh_ds_slots[0].dsp = dsp;
    rh_set_enabled(1);
    rh_fx_enable(1);

    RenHdcTouchInfo info = touch_sample_info();
    float pcm[2048];
    touch_fill_wave(pcm, 2048);
    int id = rh_touch_hit(&info, 0, 0.4f);
    assert(id > 0 && rh_touch_push(id, pcm, 2048) == 2048);
    rh_touch_reset();
    assert(rh_touch_push(id, pcm, 512) == 0);
    float out[512 * 4];
    assert(rh.ds_fill_f32(dsp, out, 512) == RENHDRUM_OK);
    assert(touch_rms_motors(out, 512) < 0.0001f);

    /* Detach clears active touch voices and host id map. */
    id = rh_touch_hit(&info, 0, 0.4f);
    assert(id > 0 && rh_touch_push(id, pcm, 1024) == 1024);
    assert(rh_ds_detach_slot(0, 0) == 1);
    assert(rh_touch_push(id, pcm, 256) == 0);

    /* Shutdown clears active touch voices and host id map. */
    dsp = rh.ds_create(100, false);
    assert(dsp);
    rh_ds_slots[0].active = 1;
    rh_ds_slots[0].pad = (void *)0xE021;
    rh_ds_slots[0].dsp = dsp;
    rh_fx_enable(1);
    id = rh_touch_hit(&info, 0, 0.4f);
    assert(id > 0 && rh_touch_push(id, pcm, 1024) == 1024);
    rh_shutdown();
    assert(rh_touch_push(id, pcm, 256) == 0);
    rh_set_enabled(1);
}

static void check_touch_use_off_changes_nothing(void) {
    /* touch use off changes nothing */
    assert(rh_load() && rh.ds_set_speaker && rh.ds_set_game_speaker);
    if (!rh_store) rh_store = rh.store_create();
    assert(rh_option_set("enable_hd_rumble", 1) == RENHDRUM_OK);
    assert(rh_option_set("dualsense_haptics", 1) == RENHDRUM_OK);
    assert(rh_option_set("dualsense_hd_haptics", 1) == RENHDRUM_OK);
    assert(rh_option_set("dualsense_game_sounds", 1) == RENHDRUM_OK);
    assert(InterlockedCompareExchange(&rh_touch_used, 0, 0) == 0);
    assert(InterlockedCompareExchange(&rh_touch_used_ever, 0, 0) == 0);

    touch_real_set_spk = rh.ds_set_speaker;
    touch_real_set_game_spk = rh.ds_set_game_speaker;
    touch_spk_pct = -1;
    touch_game_spk_val = -1;
    touch_spk_calls = 0;
    touch_game_spk_calls = 0;
    rh.ds_set_speaker = touch_spy_set_spk;
    rh.ds_set_game_speaker = touch_spy_set_game_spk;

    RenHdcDualSenseDsp *dsp_usb = rh.ds_create(100, true);
    RenHdcDualSenseDsp *ref_usb = rh.ds_create(100, true);
    assert(dsp_usb && ref_usb);
    assert(touch_real_set_spk(ref_usb, RENHDRUM_HD_HAPTICS_SPEAKER_PERCENT) == RENHDRUM_OK);

    memset(&rh_ds_slots[0], 0, sizeof(rh_ds_slots[0]));
    rh_ds_slots[0].active = 1;
    rh_ds_slots[0].pad = (void *)0xE030;
    rh_ds_slots[0].joy = (void *)0xE031;
    rh_ds_slots[0].audio_stream = (void *)0x3333;
    rh_ds_slots[0].dsp = dsp_usb;
    rh_ds_sync_hd_haptics_slot(0);
    assert(touch_spk_calls == 1 && touch_spk_pct == RENHDRUM_HD_HAPTICS_SPEAKER_PERCENT);
    assert(touch_game_spk_calls == 0);

    assert(rh.ds_set_half_target(dsp_usb, false, 0.5f, 160.0f, 0.3f, 320.0f) == RENHDRUM_OK);
    assert(rh.ds_set_half_target(ref_usb, false, 0.5f, 160.0f, 0.3f, 320.0f) == RENHDRUM_OK);
    float a[256 * 4], b[256 * 4];
    assert(rh.ds_fill_f32(dsp_usb, a, 256) == RENHDRUM_OK);
    assert(rh.ds_fill_f32(ref_usb, b, 256) == RENHDRUM_OK);
    assert(memcmp(a, b, sizeof(a)) == 0);

    rh.ds_set_speaker = touch_real_set_spk;
    rh.ds_set_game_speaker = touch_real_set_game_spk;
    assert(rh_ds_detach_slot(0, 0) == 1);
    rh.ds_destroy(ref_usb);
}

static void check_touch_use_moves_speaker(void) {
    /* touch use moves the speaker to game sounds */
    assert(rh_load() && rh.ds_set_speaker && rh.ds_set_game_speaker && rh.game_audio_route);
    if (!rh_store) rh_store = rh.store_create();
    assert(rh_option_set("enable_hd_rumble", 1) == RENHDRUM_OK);
    assert(rh_option_set("dualsense_haptics", 1) == RENHDRUM_OK);
    assert(rh_option_set("dualsense_hd_haptics", 1) == RENHDRUM_OK);
    assert(rh_option_set("dualsense_game_sounds", 1) == RENHDRUM_OK);

    touch_real_set_spk = rh.ds_set_speaker;
    touch_real_set_game_spk = rh.ds_set_game_speaker;
    rh.ds_set_speaker = touch_spy_set_spk;
    rh.ds_set_game_speaker = touch_spy_set_game_spk;

    /* Wired USB: speaker tap level 0, game_speaker 1, game audio still routes to pad. */
    RenHdcDualSenseDsp *dsp_usb = rh.ds_create(100, true);
    assert(dsp_usb);
    memset(&rh_ds_slots[0], 0, sizeof(rh_ds_slots[0]));
    rh_ds_slots[0].active = 1;
    rh_ds_slots[0].pad = (void *)0xE040;
    rh_ds_slots[0].joy = (void *)0xE041;
    rh_ds_slots[0].audio_stream = (void *)0x4444;
    rh_ds_slots[0].dsp = dsp_usb;
    rh_ds_slots[0].dsp_vol = 100;
    rh_ds_slots[0].dsp_crisp = 1;
    touch_spk_pct = touch_game_spk_val = -1;
    rh_touch_use(1);
    rh_ds_sync_hd_haptics_slot(0);
    assert(rh_ds_slots[0].speaker_on == 1);
    assert(touch_spk_pct == 0 && touch_game_spk_val == 1);
    assert((rh.game_audio_route(dsp_usb, rh_store, RENHDRUM_SND_WEAPON) & RENHDRUM_ROUTE_PAD) != 0);

    /* Toggling dualsense_game_sounds off reverts to 60% / game_speaker 0, and back on moves it again. */
    assert(rh_option_set("dualsense_game_sounds", 0) == RENHDRUM_OK);
    assert(touch_spk_pct == RENHDRUM_HD_HAPTICS_SPEAKER_PERCENT && touch_game_spk_val == 0);
    assert(rh_option_set("dualsense_game_sounds", 1) == RENHDRUM_OK);
    assert(touch_spk_pct == 0 && touch_game_spk_val == 1);

    /* Recreating the DSP (volume change) preserves tap level 0 + game_speaker 1. */
    touch_spk_pct = touch_game_spk_val = -1;
    assert(rh_option_set("dualsense_volume", 80) == RENHDRUM_OK);
    assert(touch_spk_pct == 0 && touch_game_spk_val == 1);
    assert(rh_option_set("dualsense_volume", 100) == RENHDRUM_OK);

    /* Bluetooth 0x36: same behavior. */
    RenHdcDualSenseDsp *dsp_bt = rh.ds_create(100, false);
    assert(dsp_bt);
    memset(&rh_ds_slots[1], 0, sizeof(rh_ds_slots[1]));
    rh_ds_slots[1].active = 1;
    rh_ds_slots[1].is_bt = 1;
    rh_ds_slots[1].pad = (void *)0xE042;
    rh_ds_slots[1].joy = (void *)0xE043;
    rh_ds_slots[1].dsp = dsp_bt;
    touch_spk_pct = touch_game_spk_val = -1;
    rh_ds_sync_hd_haptics_slot(1);
    assert(rh_ds_slots[1].bt_report36 == 1);
    assert(touch_spk_pct == 0 && touch_game_spk_val == 1);
    assert((rh.game_audio_route(dsp_bt, rh_store, RENHDRUM_SND_WEAPON) & RENHDRUM_ROUTE_PAD) != 0);

    rh_touch_use(0);
    assert(touch_spk_pct == RENHDRUM_HD_HAPTICS_SPEAKER_PERCENT && touch_game_spk_val == 0);
    rh.ds_set_speaker = touch_real_set_spk;
    rh.ds_set_game_speaker = touch_real_set_game_spk;
    assert(rh_ds_detach_slot(0, 0) == 1);
    assert(rh_ds_detach_slot(1, 0) == 1);
    InterlockedExchange(&rh_touch_used_ever, 0);
}

static void check_touch_missing_in_core(void) {
    /* touch missing in the core */
    assert(rh_load());
    int32_t (*saved_hit)(RenHdcDualSenseDsp *, const RenHdcTouchInfo *, int32_t, float) = rh.ds_touch_hit;
    int32_t (*saved_push)(RenHdcDualSenseDsp *, int32_t, const float *, size_t) = rh.ds_touch_push;
    void (*saved_reset)(RenHdcDualSenseDsp *) = rh.ds_touch_reset;
    int32_t (*saved_game_spk)(RenHdcDualSenseDsp *, int32_t) = rh.ds_set_game_speaker;
    touch_real_set_spk = rh.ds_set_speaker;

    rh.ds_touch_hit = NULL;
    rh.ds_touch_push = NULL;
    rh.ds_touch_reset = NULL;
    rh.ds_set_game_speaker = NULL;
    rh.ds_set_speaker = touch_spy_set_spk;

    RenHdcDualSenseDsp *dsp = rh.ds_create(100, true);
    assert(dsp);
    memset(&rh_ds_slots[0], 0, sizeof(rh_ds_slots[0]));
    rh_ds_slots[0].active = 1;
    rh_ds_slots[0].pad = (void *)0xE050;
    rh_ds_slots[0].joy = (void *)0xE051;
    rh_ds_slots[0].audio_stream = (void *)0x5555;
    rh_ds_slots[0].dsp = dsp;
    rh_set_enabled(1);
    rh_fx_enable(1);

    int64_t t_us = stub_ns / 1000 + 4000000;
    stub_ns = t_us * 1000;
    rh_fx_step(t_us);
    assert(rh_fx[RH_FX_DS0] != NULL);

    RenHdcTouchInfo info = touch_sample_info();
    float pcm[512];
    touch_fill_wave(pcm, 512);
    assert(rh_touch_hit(&info, 0, 0.3f) == 0);
    assert(rh_touch_push(1, pcm, 512) == 0);
    rh_touch_reset();
    /* When the core has no touch API, rh_fx_play_others must still play on DualSense. */
    assert(rh_fx_play_others(RENHDRUM_FX_THUD, 0.8f, 0.0f) == 1);

    /* Without set_game_speaker, rh_touch_use(1) keeps the previous 60% speaker level. */
    touch_spk_pct = -1;
    rh_touch_use(1);
    rh_ds_sync_hd_haptics_slot(0);
    assert(touch_spk_pct == RENHDRUM_HD_HAPTICS_SPEAKER_PERCENT);

    rh_touch_use(0);
    rh_fx_enable(0);
    rh.ds_set_speaker = touch_real_set_spk;
    rh.ds_touch_hit = saved_hit;
    rh.ds_touch_push = saved_push;
    rh.ds_touch_reset = saved_reset;
    rh.ds_set_game_speaker = saved_game_spk;
    assert(rh_ds_detach_slot(0, 0) == 1);
    InterlockedExchange(&rh_touch_used_ever, 0);
}

static int xb_dir_joy_calls;
static uint16_t xb_dir_last_lo, xb_dir_last_hi;
static uint16_t xb_dir_peak_lo, xb_dir_peak_hi;
static int xb_dir_push_calls;
static float xb_dir_push_max_lo, xb_dir_push_max_hi;
static int32_t (*xb_dir_real_push)(RenHdcXboxDirect *, const RenHdcStore *, int64_t, bool, float, float, bool, uint16_t *);

static int xb_dir_rumble_joy(void *joy, uint16_t lo, uint16_t hi, uint32_t ms) {
    (void)joy; (void)ms;
    xb_dir_joy_calls++;
    xb_dir_last_lo = lo;
    xb_dir_last_hi = hi;
    if (lo > xb_dir_peak_lo) xb_dir_peak_lo = lo;
    if (hi > xb_dir_peak_hi) xb_dir_peak_hi = hi;
    return 1;
}

static int32_t xb_dir_hook_push(RenHdcXboxDirect *d, const RenHdcStore *s, int64_t now_us, bool is_right,
                                float low_amp, float high_amp, bool triggers, uint16_t *out) {
    xb_dir_push_calls++;
    if (low_amp > xb_dir_push_max_lo) xb_dir_push_max_lo = low_amp;
    if (high_amp > xb_dir_push_max_hi) xb_dir_push_max_hi = high_amp;
    return xb_dir_real_push(d, s, now_us, is_right, low_amp, high_amp, triggers, out);
}

static void check_xbox_direct_fx(void) {
    assert(rh_load() && rh.fx_ok && rh.xb_direct_create && rh.xb_direct_push && rh.xb_create);
    if (!rh_store) rh_store = rh.store_create();
    assert(rh_store);
    int32_t saved_gain = 100;
    rh.store_get(rh_store, "gain", &saved_gain);
    int32_t saved_xbox_mode = 0;
    rh.store_get(rh_store, "xbox_mode", &saved_xbox_mode);
    int (*saved_rumble_joy)(void *, uint16_t, uint16_t, uint32_t) = sdl.rumble_joy;
    xb_dir_real_push = rh.xb_direct_push;

    assert(rh.store_set(rh_store, "xbox_mode", 1) == RENHDRUM_OK);
    assert(rh.store_set(rh_store, "gain", 50) == RENHDRUM_OK);
    sdl.rumble_joy = xb_dir_rumble_joy;
    rh.xb_direct_push = xb_dir_hook_push;

    void *pad = (void *)0xB001;
    rh_xb = rh.xb_create(false);
    rh_xb_direct = rh.xb_direct_create();
    assert(rh_xb && rh_xb_direct);
    rh_xb_pad = pad;
    rh_xb_joy = pad;
    rh_xb_kind = 0;
    rh_xb_triggers = 0;
    rh_xb_direct_mode = 1;
    rh_fx_enable(0);
    rh_fx_state(0);

    /* Direct + FX off: rh_vibration_for pushes directly with the raw sample, no RenHdcFx created. */
    int64_t t_us = stub_ns / 1000 + 3000000;
    stub_ns = t_us * 1000;
    xb_dir_joy_calls = xb_dir_push_calls = 0;
    xb_dir_last_lo = xb_dir_last_hi = xb_dir_peak_lo = xb_dir_peak_hi = 0;
    xb_dir_push_max_lo = xb_dir_push_max_hi = 0.0f;
    assert(rh_vibration_for(pad, 0, 0.8f, 160.0f, 0.4f, 320.0f) == 1);
    rh_fx_step(t_us);
    assert(rh_fx[RH_FX_XBOX] == NULL);
    assert(xb_dir_push_calls == 1 && xb_dir_joy_calls >= 1);
    assert(fabsf(xb_dir_push_max_lo - 0.8f) < 1e-5f && fabsf(xb_dir_push_max_hi - 0.4f) < 1e-5f);
    assert(xb_dir_peak_lo > 0);
    assert(rh_vibration_for(pad, 0, 0.0f, 160.0f, 0.0f, 320.0f) == 1);

    /* Direct + FX on: rh_fx_step creates RH_FX_XBOX and drives non-zero motors from MOMENT_BLAST alone. */
    rh_fx_enable(1);
    rh_fx_state(0);
    t_us += 1500000;                                  /* past 1 s game staleness */
    stub_ns = t_us * 1000;
    rh_fx_step(t_us);
    assert(rh_fx[RH_FX_XBOX] != NULL);
    assert(rh_fx_xb_direct == 1);

    xb_dir_joy_calls = xb_dir_push_calls = 0;
    xb_dir_last_lo = xb_dir_last_hi = xb_dir_peak_lo = xb_dir_peak_hi = 0;
    assert(rh_fx_play(RENHDRUM_FX_MOMENT_BLAST, 1.0f, 0.0f) == 1);
    for (int k = 0; k < 10; k++) {
        t_us += 5000;
        stub_ns = t_us * 1000;
        rh_fx_step(t_us);
    }
    assert(xb_dir_push_calls > 0 && xb_dir_joy_calls > 0);
    assert(xb_dir_peak_lo > 0 || xb_dir_peak_hi > 0);

    /* Wait for MOMENT_BLAST (900 ms) to end: motors return to 0. */
    for (int k = 0; k < 200; k++) {
        t_us += 5000;
        stub_ns = t_us * 1000;
        rh_fx_step(t_us);
    }
    assert(xb_dir_last_lo == 0 && xb_dir_last_hi == 0);

    /* While live, rh_vibration_for does not push directly, and rh_fx_step passes raw (unshaped) game amps. */
    xb_dir_push_calls = xb_dir_joy_calls = 0;
    xb_dir_push_max_lo = xb_dir_push_max_hi = 0.0f;
    assert(rh_vibration_for(pad, 0, 0.6f, 160.0f, 0.5f, 320.0f) == 1);
    assert(xb_dir_push_calls == 0 && xb_dir_joy_calls == 0);
    t_us += 5000;
    stub_ns = t_us * 1000;
    rh_fx_step(t_us);
    assert(xb_dir_push_calls == 2);
    assert(fabsf(xb_dir_push_max_lo - 0.6f) < 1e-5f && fabsf(xb_dir_push_max_hi - 0.5f) < 1e-5f);

    /* Switching Direct -> RenHDrum drops the old RenHdcFx and clears its cached game sample. */
    assert(rh_fx_gate(99, 5000) == 1);
    assert(rh_fx_gate(99, 5000) == 0);
    rh_xb_direct_mode = 0;
    t_us += 5000;
    stub_ns = t_us * 1000;
    rh_fx_step(t_us);
    assert(rh_fx[RH_FX_XBOX] != NULL);
    assert(rh_fx_xb_direct == 0);
    assert(rh_fx_gate(99, 5000) == 1);                /* fresh RenHdcFx has an empty gate table */
    assert(rh_fx_game_us[RH_FX_XBOX][0] == 0 && rh_fx_game_us[RH_FX_XBOX][1] == 0);

    /* Back to Direct, trigger an effect, then turn FX off: RH_FX_XBOX drops and zero game sample silences motors. */
    rh_xb_direct_mode = 1;
    t_us += 5000;
    stub_ns = t_us * 1000;
    rh_fx_step(t_us);
    assert(rh_fx[RH_FX_XBOX] != NULL && rh_fx_xb_direct == 1);
    xb_dir_peak_lo = xb_dir_peak_hi = 0;
    assert(rh_fx_play(RENHDRUM_FX_MOMENT_BLAST, 1.0f, 0.0f) == 1);
    t_us += 5000;
    stub_ns = t_us * 1000;
    rh_fx_step(t_us);
    assert(xb_dir_peak_lo > 0 || xb_dir_peak_hi > 0);
    rh_fx_enable(0);
    assert(rh_fx[RH_FX_XBOX] == NULL);
    assert(rh_vibration_for(pad, 0, 0.0f, 160.0f, 0.0f, 320.0f) == 1);
    assert(rh_vibration_for(pad, 1, 0.0f, 160.0f, 0.0f, 320.0f) == 1);
    assert(xb_dir_last_lo == 0 && xb_dir_last_hi == 0);

    rh_xb_detach(NULL);
    rh_xb_direct_mode = 0;
    rh.xb_direct_push = xb_dir_real_push;
    sdl.rumble_joy = saved_rumble_joy;
    rh.store_set(rh_store, "gain", saved_gain);
    rh.store_set(rh_store, "xbox_mode", saved_xbox_mode);
}

static int32_t (*sv_fx_real_ds_set)(RenHdcDualSenseDsp *, bool, float, float, float, float);
static int32_t (*sv_fx_real_tone_push)(RenHdcValveTone *, int64_t, bool, float, float, float, float);
static RenHdcDualSenseDsp *sv_fx_dsp;
static RenHdcValveTone *sv_fx_tone;
static int sv_fx_calls;
static int sv_fx_tone_calls;
static float sv_fx_last_lo[2], sv_fx_last_hi[2];
static float sv_fx_peak;
static uint16_t sv_fx_fake_vid, sv_fx_fake_pid;
static uint64_t sv_fx_fake_steam_handle;

static int32_t sv_fx_hook_ds_set(RenHdcDualSenseDsp *d, bool r, float al, float fl, float ah, float fh) {
    if (d == sv_fx_dsp) {
        sv_fx_calls++;
        sv_fx_last_lo[r ? 1 : 0] = al;
        sv_fx_last_hi[r ? 1 : 0] = ah;
        float m = al > ah ? al : ah;
        if (m > sv_fx_peak) sv_fx_peak = m;
    }
    return sv_fx_real_ds_set(d, r, al, fl, ah, fh);
}

static int32_t sv_fx_hook_tone_push(RenHdcValveTone *t, int64_t us, bool r, float al, float fl, float ah, float fh) {
    if (t == sv_fx_tone) sv_fx_tone_calls++;
    return sv_fx_real_tone_push(t, us, r, al, fl, ah, fh);
}

static uint16_t sv_fx_get_vid(void *pad) { (void)pad; return sv_fx_fake_vid; }
static uint16_t sv_fx_get_pid(void *pad) { (void)pad; return sv_fx_fake_pid; }
static uint64_t sv_fx_get_steam_handle(void *pad) { (void)pad; return sv_fx_fake_steam_handle; }

static void check_steam_fx(void) {
    assert(rh_load() && rh.fx_ok && rh.sv_create && rh.ds_set_half_target && rh.ds_destroy);
    if (!rh_store) rh_store = rh.store_create();
    assert(rh_store);

    sv_fx_real_ds_set = rh.ds_set_half_target;
    sv_fx_real_tone_push = rh.tone_push;
    rh.ds_set_half_target = sv_fx_hook_ds_set;
    if (rh.tone_push) rh.tone_push = sv_fx_hook_tone_push;

    int32_t saved_gain = 100;
    rh.store_get(rh_store, "gain", &saved_gain);
    int32_t saved_tones = 0;
    rh.store_get(rh_store, "steam_pad_tones", &saved_tones);
    assert(rh.store_set(rh_store, "gain", 50) == RENHDRUM_OK);
    assert(rh.store_set(rh_store, "steam_pad_tones", 1) == RENHDRUM_OK);

    void *sv_pad = (void *)0x5701;
    void *stand_in = (void *)0x5702;
    sv_fx_dsp = rh.sv_create(100, true);
    assert(sv_fx_dsp);
    sv_fx_tone = rh.tone_create ? rh.tone_create(RENHDRUM_VALVE_TONE_TRACKPAD) : NULL;

    /* Not running yet (rh_sv_run == 0): rh_fx_step must not create RH_FX_STEAM or push. */
    rh_sv_dsp = sv_fx_dsp;
    rh_sv_tone = sv_fx_tone;
    rh_sv_pad = sv_pad;
    rh_sv_hid = NULL;
    rh_sv_thread = NULL;
    rh_sv_at[0] = rh_sv_at[1] = 0;
    rh_sv_muted[0] = rh_sv_muted[1] = 0;
    InterlockedExchange(&rh_sv_run, 0);
    rh_fx_enable(1);
    rh_fx_state(0);
    int64_t t_us = stub_ns / 1000 + 3000000;
    stub_ns = t_us * 1000;
    sv_fx_calls = sv_fx_tone_calls = 0;
    sv_fx_peak = 0.0f;
    rh_fx_step(t_us);
    assert(rh_fx[RH_FX_STEAM] == NULL && sv_fx_calls == 0);

    /* Mark running: rh_fx_step creates RH_FX_STEAM and MOMENT_BLAST reaches ds_set_half_target (and tone_push). */
    InterlockedExchange(&rh_sv_run, 1);
    t_us += 5000;
    stub_ns = t_us * 1000;
    rh_fx_step(t_us);
    assert(rh_fx[RH_FX_STEAM] != NULL && rh_fx_active_for_current() == 1);
    assert(rh_fx_targets_for_pad(sv_pad) == (1u << RH_FX_STEAM));

    assert(rh_fx_play(RENHDRUM_FX_MOMENT_BLAST, 1.0f, 0.0f) == 1);
    sv_fx_calls = sv_fx_tone_calls = 0;
    sv_fx_peak = 0.0f;
    for (int k = 0; k < 10; k++) {
        t_us += 5000;
        stub_ns = t_us * 1000;
        rh_fx_step(t_us);
    }
    assert(sv_fx_calls > 0 && sv_fx_peak > 0.05f);
    if (sv_fx_tone && sv_fx_real_tone_push) assert(sv_fx_tone_calls > 0);
    assert(rh_sv_at[0] == t_us && rh_sv_at[1] == t_us && !rh_sv_muted[0] && !rh_sv_muted[1]);

    /* Wait past 900 ms MOMENT_BLAST: output returns to 0. */
    for (int k = 0; k < 200; k++) {
        t_us += 5000;
        stub_ns = t_us * 1000;
        rh_fx_step(t_us);
    }
    assert(sv_fx_last_lo[0] == 0.0f && sv_fx_last_hi[0] == 0.0f);
    assert(sv_fx_last_lo[1] == 0.0f && sv_fx_last_hi[1] == 0.0f);

    /* While live, rh_vibration_for does not push directly; rh_fx_step passes the shaped game sample. */
    sv_fx_calls = sv_fx_tone_calls = 0;
    assert(rh_vibration_for(sv_pad, 0, 0.6f, 160.0f, 0.5f, 320.0f) == 1);
    assert(sv_fx_calls == 0 && sv_fx_tone_calls == 0);
    t_us += 5000;
    stub_ns = t_us * 1000;
    rh_fx_step(t_us);
    assert(sv_fx_calls == 2);
    float expected_lo = rh_shape_amp(0.6f);
    assert(expected_lo < 0.5f && fabsf(sv_fx_last_lo[0] - expected_lo) < 1e-5f);

    /* Wait past 1 s game staleness: output returns to 0. */
    for (int k = 0; k < 220; k++) {
        t_us += 5000;
        stub_ns = t_us * 1000;
        rh_fx_step(t_us);
    }
    assert(sv_fx_last_lo[0] == 0.0f && sv_fx_last_hi[0] == 0.0f);
    assert(sv_fx_last_lo[1] == 0.0f && sv_fx_last_hi[1] == 0.0f);

    /* Turning FX off drops RH_FX_STEAM and a zero game sample brings the pad back to 0. */
    sv_fx_peak = 0.0f;
    assert(rh_fx_play(RENHDRUM_FX_MOMENT_BLAST, 1.0f, 0.0f) == 1);
    t_us += 5000;
    stub_ns = t_us * 1000;
    rh_fx_step(t_us);
    assert(sv_fx_peak > 0.0f);
    rh_fx_enable(0);
    assert(rh_fx[RH_FX_STEAM] == NULL && rh_fx_active_for_current() == 0);
    assert(rh_vibration_for(sv_pad, 0, 0.0f, 160.0f, 0.0f, 320.0f) == 1);
    assert(rh_vibration_for(sv_pad, 1, 0.0f, 160.0f, 0.0f, 320.0f) == 1);
    assert(sv_fx_last_lo[0] == 0.0f && sv_fx_last_hi[0] == 0.0f);
    assert(sv_fx_last_lo[1] == 0.0f && sv_fx_last_hi[1] == 0.0f);

    /* Detach mid-effect: rh_sv_stop destroys rh_sv_dsp; subsequent rh_fx_step must not call ds_set_half_target. */
    rh_fx_enable(1);
    t_us += 5000;
    stub_ns = t_us * 1000;
    rh_fx_step(t_us);
    assert(rh_fx[RH_FX_STEAM] != NULL);
    assert(rh_fx_play(RENHDRUM_FX_MOMENT_BLAST, 1.0f, 0.0f) == 1);
    t_us += 5000;
    stub_ns = t_us * 1000;
    rh_fx_step(t_us);
    sv_fx_calls = sv_fx_tone_calls = 0;
    assert(rh_sv_stop(sv_pad) == sv_pad);
    assert(rh_sv_dsp == NULL && rh_sv_tone == NULL);
    for (int k = 0; k < 5; k++) {
        t_us += 5000;
        stub_ns = t_us * 1000;
        rh_fx_step(t_us);
    }
    assert(sv_fx_calls == 0 && sv_fx_tone_calls == 0);
    assert(rh_fx[RH_FX_STEAM] == NULL);
    assert(rh_fx_game_us[RH_FX_STEAM][0] == 0 && rh_fx_game_us[RH_FX_STEAM][1] == 0);

    /* Steam Input stand-in pad: stops grips and never gets effects. */
    uint16_t (*saved_vid)(void *) = sdl.get_vid;
    uint16_t (*saved_pid)(void *) = sdl.get_pid;
    uint64_t (*saved_steam)(void *) = sdl.get_steam_handle;
    sdl.get_vid = sv_fx_get_vid;
    sdl.get_pid = sv_fx_get_pid;
    sdl.get_steam_handle = sv_fx_get_steam_handle;
    sv_fx_fake_vid = 0x28DE;
    sv_fx_fake_pid = 0x1302;
    sv_fx_fake_steam_handle = 1;
    sv_fx_dsp = rh.sv_create(100, true);
    assert(sv_fx_dsp);
    rh_sv_dsp = sv_fx_dsp;
    rh_sv_tone = NULL;
    rh_sv_pad = sv_pad;
    InterlockedExchange(&rh_sv_run, 1);
    t_us += 5000;
    stub_ns = t_us * 1000;
    rh_fx_step(t_us);
    assert(rh_fx[RH_FX_STEAM] != NULL);
    assert(rh_fx_play(RENHDRUM_FX_MOMENT_BLAST, 1.0f, 0.0f) == 1);
    sv_fx_calls = sv_fx_tone_calls = 0;
    rh_attach(stand_in);
    assert(rh_sv_dsp == NULL);
    t_us += 5000;
    stub_ns = t_us * 1000;
    rh_fx_step(t_us);
    assert(rh_fx[RH_FX_STEAM] == NULL && sv_fx_calls == 0);
    assert(rh_vibration_for(stand_in, 0, 0.5f, 160.0f, 0.5f, 320.0f) == 0);
    rh_pads_untrack(stand_in);
    sdl.get_vid = saved_vid;
    sdl.get_pid = saved_pid;
    sdl.get_steam_handle = saved_steam;

    rh_fx_enable(0);
    sv_fx_dsp = NULL;
    sv_fx_tone = NULL;
    rh.ds_set_half_target = sv_fx_real_ds_set;
    if (sv_fx_real_tone_push) rh.tone_push = sv_fx_real_tone_push;
    rh.store_set(rh_store, "gain", saved_gain);
    rh.store_set(rh_store, "steam_pad_tones", saved_tones);
}

int main(void) {
    check_pure();
    check_off();
    check_xbox_triggers();
    check_detach_worker_wait();
    check_ds_reset_power_reduction();
#ifdef WITH_DLL
    check_dll();
    check_xbox_direct_fx();
    check_steam_fx();
    check_two_motor();
    check_flydigi_triggers();
    check_flydigi_option_cases();
    check_flydigi_release_waits();
    check_multipad_fx_routing();
    check_pro_strength();
    check_shutdown_reload_3x();
    check_trigger_external_handover();
    check_xbox_kart_by_code();
    check_dir_resync_skips_external();
    check_xbox_trigger_options();
    check_trigger_preset_during_axis_read();
    check_bt_lag_drops_missed_and_continues();
    check_ini_save_preserves_comments_and_unknown_keys();
    check_touch_reaches_every_dualsense();
    check_touch_keeps_the_game_rumble();
    check_touch_reset_is_silent();
    check_touch_use_off_changes_nothing();
    check_touch_use_moves_speaker();
    check_touch_missing_in_core();
#ifdef RENHDRUM_LAB_BENCH
    check_bt_lab_variants();
#endif
    check_flydigi_attach();
#endif
    puts("fx_bridge_check: passed");
    return 0;
}
'''


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument('--cc', required=True)
    ap.add_argument('--dll', default=os.environ.get('RENHDRUM_DLL'))
    args = ap.parse_args()
    if os.name != 'nt':
        print('fx_bridge_check: skipped (the bridge is Windows-only)')
        return
    dll = Path(args.dll) if args.dll else None
    if dll is not None and not dll.is_file():
        raise SystemExit(f'fx_bridge_check: core DLL not found: {dll}')
    with tempfile.TemporaryDirectory(prefix='recomp-fx-') as tmp:
        folder = Path(tmp)
        harness = folder / 'check.c'
        harness.write_text(HARNESS)
        exe = folder / 'check.exe'
        defs = ['-DWITH_DLL'] if dll else []
        subprocess.run(
            [args.cc, '-std=c11', '-O1', '-Wall', '-Wextra', '-Werror', '-D_CRT_SECURE_NO_WARNINGS', *defs,
             '-I', str(ROOT / 'bridge'), '-I', str(ROOT.parents[1] / 'include'), str(harness), '-o', str(exe)],
            check=True,
        )
        if dll:
            shutil.copy2(dll, folder / 'renhdrum.dll')   # the bridge loads renhdrum.dll beside the exe
        else:
            print('fx_bridge_check: no core DLL given, running the pure checks only')
        subprocess.run([str(exe)], check=True, cwd=folder)
        if dll:
            exe_lab = folder / 'check_lab.exe'
            subprocess.run(
                [args.cc, '-std=c11', '-O1', '-Wall', '-Wextra', '-Werror', '-D_CRT_SECURE_NO_WARNINGS', '-DWITH_DLL', '-DRENHDRUM_LAB_BENCH',
                 '-I', str(ROOT / 'bridge'), '-I', str(ROOT.parents[1] / 'include'), str(harness), '-o', str(exe_lab)],
                check=True,
            )
            subprocess.run([str(exe_lab)], check=True, cwd=folder)


if __name__ == '__main__':
    main()
