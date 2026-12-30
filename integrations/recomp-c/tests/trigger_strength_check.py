"""Check recomp-c bridge trigger strength, sensitivity, migration and test-pulse rules.

Usage: python integrations/recomp-c/tests/trigger_strength_check.py --cc <clang.exe> [--dll <renhdrum.dll>]
"""
import argparse
import os
from pathlib import Path
import shutil
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[3]

HARNESS = r'''
#include <assert.h>
#include <stdarg.h>
#include <stdio.h>
#include <string.h>
#include "renhdrum_recomp_bridge.c"

static int64_t stub_ns = 5000000000ll;
void hos_log(const char *fmt, ...) { (void)fmt; }
int64_t hos_now_ns(void) { return stub_ns; }
int hos_sdl_init(uint32_t s) { (void)s; return 1; }

static int g_sent_count;
static uint8_t g_last_sent[RENHDRUM_DS5_EFFECTS_SIZE];
static int g_axis[8];

static int fake_send_effect(void *joy, const void *data, int size) {
    (void)joy;
    if (size == RENHDRUM_DS5_EFFECTS_SIZE) {
        memcpy(g_last_sent, data, RENHDRUM_DS5_EFFECTS_SIZE);
        g_sent_count++;
    }
    return 1;
}
static int16_t fake_get_axis(void *pad, int axis) {
    (void)pad;
    return (axis >= 0 && axis < 8) ? (int16_t)g_axis[axis] : 0;
}
static int fake_get_button3(void *pad, int btn) {
    (void)pad; (void)btn;
    return 0;
}

static void check_migration(void) {
    int st = -1, fl = -1;
    assert(rh_migrate_trigger_strength(0, 0, 0, 0, 0, 0, &st, &fl) == 0);
    /* Old DualSense 0..3 -> 25/50/75/100; dualsense_hd_triggers=0 preserves Vibration only. */
    for (int i = 0; i <= 3; i++) {
        assert(rh_migrate_trigger_strength(1, i, 0, 0, 1, 1, &st, &fl) == 1);
        assert(st == (i + 1) * 25 && fl == 1);
        assert(rh_migrate_trigger_strength(1, i, 0, 0, 1, 0, &st, &fl) == 1);
        assert(st == (i + 1) * 25 && fl == 0);
    }
    /* Old Flydigi 0..4 -> Off / Rumble only / 50 / 75 / 100. */
    const int fly_s[5] = {0, 100, 50, 75, 100};
    const int fly_f[5] = {1, 0, 1, 1, 1};
    for (int m = 0; m <= 4; m++) {
        assert(rh_migrate_trigger_strength(0, 0, 1, m, 0, 1, &st, &fl) == 1);
        assert(st == fly_s[m] && fl == fly_f[m]);
    }
}

#ifdef WITH_DLL
static void check_dll(void) {
    assert(rh_load());
    assert(rh.trigger_scale_force != NULL);
    assert(rh.trigger_scale_xbox != NULL);
    assert(rh.tri_set_force_set != NULL);
    assert(rh.tri_set_sensitivity != NULL);

    /* Force-scaling helper checks (0%, 50%, 100%, 125%): mode 0x21 zone 0, force 6/8 (stored as 5). */
    uint8_t base[11] = {0x21, 0x01, 0x00, 0x05, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00};
    uint8_t out0[11], out50[11], out100[11], out125[11];
    scale_trigger_effect(base, 0, out0);
    assert(out0[0] == 0x05);
    scale_trigger_effect(base, 100, out100);
    assert(memcmp(out100, base, 11) == 0);
    scale_trigger_effect(base, 50, out50);
    assert(out50[0] == 0x21 && (out50[3] & 7) < (base[3] & 7));
    scale_trigger_effect(base, 125, out125);
    assert(out125[0] == 0x21 && (out125[3] & 7) > (base[3] & 7));

    /* Fallback when optional scaling functions are absent (older DLL). */
    int32_t (*saved_scale_force)(const uint8_t *, int32_t, uint8_t *) = rh.trigger_scale_force;
    uint16_t (*saved_scale_xbox)(uint16_t, int32_t) = rh.trigger_scale_xbox;
    rh.trigger_scale_force = NULL;
    rh.trigger_scale_xbox = NULL;
    scale_trigger_effect(base, 0, out0);
    assert(out0[0] == 0x05);
    scale_trigger_effect(base, 50, out50);
    assert(memcmp(out50, base, 11) == 0);
    assert(scale_xbox_trigger(32750, 0) == 0);
    assert(scale_xbox_trigger(32750, 50) == 32750);
    rh.trigger_scale_force = saved_scale_force;
    rh.trigger_scale_xbox = saved_scale_xbox;

    /* Xbox trigger scaling checks. */
    assert(scale_xbox_trigger(32750, 0) == 0);
    assert(scale_xbox_trigger(32750, 100) == 32750);
    assert(scale_xbox_trigger(32750, 50) < 32750);
    assert(scale_xbox_trigger(32750, 125) > 32750);
    assert(scale_xbox_trigger(65535, 125) == 65535);

    /* Test vibration: fresh pad skips stale gen; pulses held triggers and releases at 600 ms. */
    rh_trigger_test_start();
    RhTrigTest tt;
    trig_test_init(&tt);
    int depth_held[2] = {200, 200};
    uint8_t teff[2][11];
    assert(trig_test_step_ds(&tt, 1000, depth_held, teff) == 0);
    assert(!tt.active[0] && !tt.active[1]);

    rh_trigger_test_start();
    (void)trig_test_step_ds(&tt, 1000, depth_held, teff);
    assert(tt.active[0] && tt.active[1]);
    int m_end = trig_test_step_ds(&tt, 1650, depth_held, teff);
    assert(m_end == 3 && teff[0][0] == 0x05 && teff[1][0] == 0x05);
    assert(!tt.active[0] && !tt.active[1]);
    trig_test_drop(&tt);

    /* DualSense USB sends Off once at 0%, and re-scales live while holding. */
    sdl.tried = 1;
    sdl.is_sdl3 = 1;
    sdl.send_effect = fake_send_effect;
    sdl.get_axis = fake_get_axis;
    sdl.get_button3 = fake_get_button3;
    g_axis[4] = 28000;
    g_axis[5] = 0;

    RhDsSlot slot;
    memset(&slot, 0, sizeof slot);
    slot.active = 1;
    slot.pad = (void *)1;
    slot.joy = (void *)1;
    slot.last_trig_pct = -1;
    memcpy(slot.raw_trig[0], RH_TRIG_OFF, 11);
    memcpy(slot.raw_trig[1], RH_TRIG_OFF, 11);
    memcpy(slot.sent_trig[0], RH_TRIG_OFF, 11);
    memcpy(slot.sent_trig[1], RH_TRIG_OFF, 11);
    trig_test_init(&slot.trig_test);
    slot.tri[0] = make_tri_trigger();
    slot.tri[1] = make_tri_trigger();
    assert(slot.tri[0] && slot.tri[1]);

    /* Strength 0 -> sends Off once (2 sides), second call sends 0 packets. */
    assert(rh_option_set("trigger_strength", 0) == RENHDRUM_OK);
    g_sent_count = 0;
    rh_ds_trigger_step(&slot, 2000000, 0, 0, 0, NULL, 0);
    assert(g_sent_count == 2);
    assert(slot.trig_off == 1);
    rh_ds_trigger_step(&slot, 2005000, 0, 0, 0, NULL, 0);
    assert(g_sent_count == 2);

    /* Strength 100 -> leaves trig_off, live rescale 100 -> 50 -> 125 while holding raw effect. */
    assert(rh_option_set("trigger_strength", 100) == RENHDRUM_OK);
    rh_ds_trigger_step(&slot, 2010000, 0, 0, 0, NULL, 0);
    assert(slot.trig_off == 0);
    uint8_t held_eff[11] = {0x21, 0x01, 0x00, 0x05, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00};
    memcpy(slot.raw_trig[0], held_eff, 11);
    memcpy(slot.sent_trig[0], held_eff, 11);
    slot.last_trig_pct = 100;
    assert(rh_option_set("trigger_strength", 50) == RENHDRUM_OK);
    g_sent_count = 0;
    rh_ds_trigger_step(&slot, 2015000, 0, 0, 0, NULL, 0);
    assert(g_sent_count == 1);
    uint8_t want50[11];
    scale_trigger_effect(held_eff, 50, want50);
    assert(memcmp(slot.sent_trig[0], want50, 11) == 0);

    assert(rh_option_set("trigger_strength", 125) == RENHDRUM_OK);
    g_sent_count = 0;
    rh_ds_trigger_step(&slot, 2020000, 0, 0, 0, NULL, 0);
    assert(g_sent_count == 1);
    uint8_t want125[11];
    scale_trigger_effect(held_eff, 125, want125);
    assert(memcmp(slot.sent_trig[0], want125, 11) == 0);

    /* Sensitivity live update + reset back to defaults. */
    assert(rh_option_set("trigger_sensitivity", 2) == RENHDRUM_OK);
    assert(InterlockedCompareExchange(&rh_trig_sens, 0, 0) == 2);
    rh_option_reset();
    assert(InterlockedCompareExchange(&rh_trig_strength_pct, 0, 0) == 100);
    assert(InterlockedCompareExchange(&rh_trig_sens, 0, 0) == 1);

    (void)rh_slot_drop_triggers(&slot);
}
#endif

int main(void) {
    check_migration();
#ifdef WITH_DLL
    check_dll();
#endif
    puts("trigger_strength_check: passed");
    return 0;
}
'''


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument('--cc', required=True)
    ap.add_argument('--dll', default=os.environ.get('RENHDRUM_DLL'))
    args = ap.parse_args()
    if os.name != 'nt':
        print('trigger_strength_check: skipped (Windows only)')
        return
    dll = Path(args.dll) if args.dll else None
    if dll is not None and not dll.is_file():
        raise SystemExit(f'trigger_strength_check: core DLL not found: {dll}')
    with tempfile.TemporaryDirectory() as td:
        tmp = Path(td)
        src = tmp / 't.c'
        exe = tmp / 't.exe'
        src.write_text(HARNESS, encoding='utf-8')
        cmd = [
            args.cc, '-std=gnu11', '-O1', '-Wall', '-Wextra', '-Wno-unused-function',
            f'-I{ROOT / "include"}',
            f'-I{ROOT / "integrations" / "recomp-c" / "bridge"}',
            str(src), '-o', str(exe), '-lm',
        ]
        if dll:
            cmd.append('-DWITH_DLL')
        r = subprocess.run(cmd, capture_output=True, text=True)
        if r.returncode:
            print(r.stderr)
            raise SystemExit(r.returncode)
        if dll:
            shutil.copy2(dll, tmp / 'renhdrum.dll')
        env = os.environ.copy()
        if dll:
            env['RENHDRUM_DLL'] = str(dll.resolve())
        r = subprocess.run([str(exe)], env=env, cwd=tmp, capture_output=True, text=True)
        print(r.stdout, end='')
        if r.stderr:
            print(r.stderr, end='')
        raise SystemExit(r.returncode)


if __name__ == '__main__':
    main()
