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

    assert(rh_fx_game_ptr(rh_fx_game, 0, 5000000) == NULL);       /* never sampled */
    rh_fx_game_us[0] = 5000000;
    assert(rh_fx_game_ptr(rh_fx_game, 0, 5000000 + 999000) == &rh_fx_game[0]);
    assert(rh_fx_game_ptr(rh_fx_game, 0, 5000000 + 1001000) == NULL);   /* older than 1 s = silence */
    rh_fx_game_us[0] = 0;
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
    assert(rh_fx_game_us[0] == 0 && rh_fx_flags == 0);  /* the off path stored and created nothing */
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

    /* Effects off or suspended: level 0 and the core is not called. */
    stub_updates = 0;
    rh_fx_flags = RENHDRUM_FX_STATE_SUSPEND;
    rh_xb_tri_step(stub_ns / 1000);
    assert(stub_updates == 0 && rh_xb_tri_level[0] == 0 && rh_xb_tri_due == 1);
    rh_xb_tri_due = 0;
    rh_fx_flags = 0;
    rh_fx_want = 0;
    rh_xb_tri_step(stub_ns / 1000);
    assert(stub_updates == 0 && rh_xb_tri_level[0] == 0 && rh_xb_tri_due == 0);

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
    uint32_t live = rh_fx_note_game(0, t_us, 0.5f, 160.0f, 0.5f, 320.0f, 0.4f, 0.4f);
    assert((live & (1u << RH_FX_PRO)) && rh_fx_game_ptr(rh_fx_game, 0, t_us) != NULL && rh_fx_game_raw[0].amp_low == 0.4f);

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
        for (int s = 0; s < 2; s++) rh_ds_trigger_step(&rh_fly_slot, *t_us, s, d.use[s], d.ticked[s], d.out[s], d.hd_on);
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

    /* The HD Triggers setting frees both triggers at once and drops the engines; on brings them back. */
    assert(rh.store_set(rh_store, "dualsense_hd_triggers", 0) == RENHDRUM_OK);
    rh_fly_sync();
    assert(fly_n == 5 && fly_log[3][7] == 0 && fly_log[4][7] == 0 && !rh_fly_has_triggers());
    assert(rh.store_set(rh_store, "dualsense_hd_triggers", 1) == RENHDRUM_OK);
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
            assert(rh.store_set(rh_store, "dualsense_hd_triggers", 0) == RENHDRUM_OK);
            rh_fly_sync();
            assert(rh.store_set(rh_store, "dualsense_hd_triggers", 1) == RENHDRUM_OK);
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

int main(void) {
    check_pure();
    check_off();
    check_xbox_triggers();
#ifdef WITH_DLL
    check_dll();
    check_two_motor();
    check_flydigi_triggers();
    check_pro_strength();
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
            [args.cc, '-std=c11', '-O1', '-Wall', '-Wextra', '-Werror', *defs,
             '-I', str(ROOT / 'bridge'), '-I', str(ROOT.parents[1] / 'include'), str(harness), '-o', str(exe)],
            check=True,
        )
        if dll:
            shutil.copy2(dll, folder / 'renhdrum.dll')   # the bridge loads renhdrum.dll beside the exe
        else:
            print('fx_bridge_check: no core DLL given, running the pure checks only')
        subprocess.run([str(exe)], check=True, cwd=folder)


if __name__ == '__main__':
    main()
