"""Check multi-pad DualSense fixes (Errors A, B, C, E) and 3-tier Container ID audio matching without hardware.

Tests in one self-contained C11 executable (-Wall -Wextra -Werror, no extra linker flags):
1. Error A: rh_open_bt_hid_strict opens exact path, rejects empty/duplicate paths across USB & BT slots
   (case-insensitive on Windows), and never falls back to hid_enumerate when hid_open_path fails.
2. Error B: an unclaimed P2 (BT open fail, USB waiting for audio, 2nd Pro singleton, standard pad) never
   pushes a claimed P1 USB DualSense back to SDL_RumbleGamepad.
3. USB DualSense readiness: rh_is_active / rh_vibration_for stay 0 while waiting for audio, flip to 1
   when audio opens, and return to 0 if audio is lost.
4. Error C: rh_vibration_for routes only to the owning pad's DSP; SDL2 audio claim tracks distinct names
   and releases on detach.
5. Error E: static check ensuring SDL_PumpEvents / pump_events are gone from the bridge.
6. Container ID 3-tier matching: GUID parsing (including GUID_NULL rejection), Tier 1 SDL 3.6+ properties
   (including reversed device order and user-renamed speakers), Tier 2 Windows Container ID -> unique
   FriendlyName, ambiguous-name fallback to Tier 3, and Tier 3 claimed-order fallback without Container ID.
7. SDL 3.2-3.4 Tier 2 trigger: rh_ds_need_win_lookup runs Windows Container ID lookup whenever Tier 1 did
   not match and hid_path is non-empty, plus static check that `pick < 0 && hid_path[0]` is gone.

Usage:
  python integrations/recomp-c/tests/multi_pad_bridge_check.py --cc <clang.exe> [--bridge <dir>]
"""
import argparse
import os
from pathlib import Path
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[1]   # integrations/recomp-c

HARNESS = r'''
#include <assert.h>
#include <stdarg.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include "renhdrum_recomp_bridge.c"

static int64_t stub_ns = 5000000000ll;
void hos_log(const char *fmt, ...) { (void)fmt; }
int64_t hos_now_ns(void) { return stub_ns; }
int hos_sdl_init(uint32_t s) { (void)s; return 1; }

/* ---- Stubs ---- */
static char stub_open_calls[8][256];
static int stub_open_count = 0;
static int stub_fail_next_open = 0;

static void *stub_hid_open_path(const char *path) {
    if (stub_open_count < 8 && path) {
        snprintf(stub_open_calls[stub_open_count], 256, "%s", path);
    }
    stub_open_count++;
    if (stub_fail_next_open) return NULL;
    return (void *)(uintptr_t)(0x1000u + (unsigned)stub_open_count);
}
static int stub_hid_close(void *h) { (void)h; return 0; }

static int stub_dsp_calls[2];
static int32_t stub_ds_set_half_target(RenHdcDualSenseDsp *dsp, bool right, float al, float fl, float ah, float fh) {
    (void)right; (void)al; (void)fl; (void)ah; (void)fh;
    int idx = (int)((uintptr_t)dsp - 0x2000u);
    if (idx >= 0 && idx < 2) stub_dsp_calls[idx]++;
    return RENHDRUM_OK;
}

static char stub_sdl2_names[2][256] = {
    "Speakers (DualSense Wireless Controller)",
    "Speakers (2- DualSense Wireless Controller)"
};
static int stub_sdl2_count = 2;
static int stub_sdl2_get_num_devs(int iscapture) { (void)iscapture; return stub_sdl2_count; }
static const char *stub_sdl2_get_dev_name(int index, int iscapture) {
    (void)iscapture;
    return (index >= 0 && index < stub_sdl2_count) ? stub_sdl2_names[index] : NULL;
}
static uint32_t stub_sdl2_next_id = 100;
static char stub_sdl2_opened[4][256];
static int stub_sdl2_open_count = 0;
static uint32_t stub_sdl2_open_dev(const char *dev, int cap, const void *want, void *have, int chg) {
    (void)cap; (void)want; (void)chg;
    if (stub_sdl2_open_count < 4 && dev) {
        snprintf(stub_sdl2_opened[stub_sdl2_open_count], 256, "%s", dev);
    }
    stub_sdl2_open_count++;
    if (have) {
        memset(have, 0, 64);
    }
    return ++stub_sdl2_next_id;
}
static void stub_sdl2_pause_dev(uint32_t dev, int p) { (void)dev; (void)p; }
static void stub_sdl2_close_dev(uint32_t dev) { (void)dev; }

static void reset_bridge_state(void) {
    for (int i = 0; i < RH_MAX_PADS; i++) {
        memset(&rh_ds_slots[i].active, 0, sizeof(RhDsSlot) - offsetof(RhDsSlot, active));
        rh_claimed_audio_devs[i] = 0;
        rh_claimed_audio_names[i][0] = '\0';
        rh_conn_pads[i] = NULL;
        rh_slot_claimed[i] = 0;
        rh_slot_stand_in[i] = 0;
    }
    rh_engine = NULL;
    rh_active_pad = NULL;
    rh_pro2 = NULL;
    rh_pro2_pad = NULL;
    rh_xb = NULL;
    rh_xb_pad = NULL;
    rh_sv_dsp = NULL;
    rh_sv_pad = NULL;
    InterlockedExchange(&rh_sv_run, 0);
    InterlockedExchange(&rh_enabled, 1);
    InterlockedExchange(&rh_fx_want, 0);
    stub_open_count = 0;
    stub_fail_next_open = 0;
    stub_dsp_calls[0] = stub_dsp_calls[1] = 0;
    stub_sdl2_open_count = 0;
}

static void check_error_a_strict_bt_hid(void) {
    reset_bridge_state();
    sdl.hid_open_path = stub_hid_open_path;
    sdl.hid_close = stub_hid_close;

    /* Slot 0 holds USB DualSense path */
    rh_ds_slots[0].active = 1;
    rh_ds_slots[0].is_bt = 0;
    snprintf(rh_ds_slots[0].hid_path, sizeof(rh_ds_slots[0].hid_path),
             "\\\\?\\HID#VID_054C&PID_0CE6&MI_03#usb_slot0");

    /* Empty/NULL path rejected */
    int reason = 0;
    assert(rh_open_bt_hid_strict(NULL, 1, &reason) == NULL && reason == 1);
    assert(rh_open_bt_hid_strict("", 1, &reason) == NULL && reason == 1);
    assert(stub_open_count == 0);

    /* Case-insensitive collision with USB slot 0 rejected */
    reason = 0;
    assert(rh_open_bt_hid_strict("\\\\?\\hid#vid_054c&pid_0ce6&mi_03#USB_SLOT0", 1, &reason) == NULL);
    assert(reason == 2);
    assert(stub_open_count == 0);

    /* Collision with active BT slot 2 rejected, but allowed when ignore_slot == 2 (restart) */
    rh_ds_slots[2].active = 1;
    rh_ds_slots[2].is_bt = 1;
    snprintf(rh_ds_slots[2].hid_path, sizeof(rh_ds_slots[2].hid_path),
             "\\\\?\\HID#{00001124-0000-1000-8000-00805f9b34fb}#bt_slot2");
    assert(rh_open_bt_hid_strict(rh_ds_slots[2].hid_path, 1, &reason) == NULL && reason == 2);
    assert(stub_open_count == 0);

    void *h_restart = rh_open_bt_hid_strict(rh_ds_slots[2].hid_path, 2, &reason);
    assert(h_restart != NULL && reason == 0 && stub_open_count == 1);

    /* If hid_open_path fails, NO fallback enumeration opens slot 0's path */
    stub_fail_next_open = 1;
    void *h_fail = rh_open_bt_hid_strict("\\\\?\\HID#VID_054C&PID_0CE6#bt_new", 1, &reason);
    assert(h_fail == NULL && reason == 3 && stub_open_count == 2);
    assert(strcmp(stub_open_calls[1], "\\\\?\\HID#VID_054C&PID_0CE6#bt_new") == 0);
    stub_fail_next_open = 0;
}

static void check_error_b_and_usb_readiness(void) {
    reset_bridge_state();
    rh.ds_set_half_target = stub_ds_set_half_target;

    void *pad1 = (void *)0xA001;
    void *pad2 = (void *)0xA002;
    rh_pads_track(pad1);
    rh_pads_track(pad2);

    /* P1 USB DualSense active, waiting for audio -> NOT active/ready yet */
    rh_ds_slots[0].active = 1;
    rh_ds_slots[0].pad = pad1;
    rh_ds_slots[0].is_bt = 0;
    rh_ds_slots[0].dsp = (RenHdcDualSenseDsp *)(uintptr_t)0x2000u;
    assert(rh_is_active(pad1) == 0);
    assert(rh_pad_is_claimed(pad1) == 0);
    assert(rh_vibration_for(pad1, 0, 0.5f, 160.0f, 0.5f, 320.0f) == 0);
    assert(stub_dsp_calls[0] == 0);

    /* P1 opens audio -> active and claimed */
    rh_ds_slots[0].audio_stream = (void *)0xBEEF;
    rh_pads_set_claimed(pad1, 1);
    assert(rh_is_active(pad1) == 1);
    assert(rh_pad_is_claimed(pad1) == 1);

    /* P2 is unclaimed across 4 scenarios:
       (1) BT failed HID (unclaimed), (2) USB waiting for audio, (3) 2nd Pro singleton, (4) normal pad */
    for (int scen = 0; scen < 4; scen++) {
        if (scen == 1) {
            rh_ds_slots[1].active = 1;
            rh_ds_slots[1].pad = pad2;
            rh_ds_slots[1].is_bt = 0;
            rh_ds_slots[1].dsp = (RenHdcDualSenseDsp *)(uintptr_t)0x2001u;
            rh_ds_slots[1].audio_stream = NULL;
            rh_ds_slots[1].dev2 = 0;
        } else {
            memset(&rh_ds_slots[1].active, 0, sizeof(RhDsSlot) - offsetof(RhDsSlot, active));
        }
        rh_pads_set_claimed(pad2, 0);
        int before = stub_dsp_calls[0];
        assert(rh_vibration(0, 0.6f, 160.0f, 0.6f, 320.0f) == 1);
        assert(stub_dsp_calls[0] == before + 1);
        assert(rh_vibration_for(pad1, 0, 0.6f, 160.0f, 0.6f, 320.0f) == 1);
        assert(stub_dsp_calls[0] == before + 2);
        assert(rh_vibration_for(pad2, 0, 0.6f, 160.0f, 0.6f, 320.0f) == 0);
        assert(stub_dsp_calls[0] == before + 2);
        assert(rh_is_active(pad1) == 1 && rh_is_active(pad2) == 0);
        assert(rh_pad_is_claimed(pad1) == 1 && rh_pad_is_claimed(pad2) == 0);
    }

    /* P1 loses audio -> drops back to 0 */
    rh_ds_slots[0].audio_stream = NULL;
    rh_pads_set_claimed(pad1, 0);
    assert(rh_is_active(pad1) == 0);
    assert(rh_vibration_for(pad1, 0, 0.5f, 160.0f, 0.5f, 320.0f) == 0);
}

static void check_error_c_routing_and_sdl2_claim(void) {
    reset_bridge_state();
    rh.ds_set_half_target = stub_ds_set_half_target;

    void *pad1 = (void *)0xB001;
    void *pad2 = (void *)0xB002;
    rh_pads_track(pad1);
    rh_pads_track(pad2);

    /* Two active DualSense slots */
    rh_ds_slots[0].active = 1;
    rh_ds_slots[0].pad = pad1;
    rh_ds_slots[0].dsp = (RenHdcDualSenseDsp *)(uintptr_t)0x2000u;
    rh_ds_slots[0].audio_stream = (void *)0x1111;

    rh_ds_slots[1].active = 1;
    rh_ds_slots[1].pad = pad2;
    rh_ds_slots[1].dsp = (RenHdcDualSenseDsp *)(uintptr_t)0x2001u;
    rh_ds_slots[1].audio_stream = (void *)0x2222;

    assert(rh_vibration_for(pad1, 0, 0.4f, 160.0f, 0.4f, 320.0f) == 1);
    assert(stub_dsp_calls[0] == 1 && stub_dsp_calls[1] == 0);

    assert(rh_vibration_for(pad2, 1, 0.4f, 160.0f, 0.4f, 320.0f) == 1);
    assert(stub_dsp_calls[0] == 1 && stub_dsp_calls[1] == 1);

    /* SDL2 audio name claiming for 2 wired DualSense pads */
    reset_bridge_state();
    sdl.is_sdl3 = 0;
    sdl.get_num_audio_devs = stub_sdl2_get_num_devs;
    sdl.get_audio_dev_name = stub_sdl2_get_dev_name;
    sdl.open_audio_device = stub_sdl2_open_dev;
    sdl.pause_audio_device = stub_sdl2_pause_dev;
    sdl.close_audio_device = stub_sdl2_close_dev;
    sdl.rumble_pad = NULL;

    rh_pads_track(pad1);
    rh_pads_track(pad2);
    rh_ds_slots[0].active = 1;
    rh_ds_slots[0].pad = pad1;
    rh_ds_slots[0].dsp = (RenHdcDualSenseDsp *)(uintptr_t)0x2000u;
    rh_ds_slots[1].active = 1;
    rh_ds_slots[1].pad = pad2;
    rh_ds_slots[1].dsp = (RenHdcDualSenseDsp *)(uintptr_t)0x2001u;

    rh_ds_try_open_audio(0);
    rh_ds_try_open_audio(1);
    assert(stub_sdl2_open_count == 2);
    assert(strcmp(stub_sdl2_opened[0], stub_sdl2_names[0]) == 0);
    assert(strcmp(stub_sdl2_opened[1], stub_sdl2_names[1]) == 0);
    assert(rh_is_active(pad1) == 1 && rh_is_active(pad2) == 1);

    /* Detach slot 0 releases its claimed SDL2 audio name so a re-attach can claim it again */
    rh_ds_detach_slot(0, 1);
    assert(!rh_ds_is_audio_name_claimed(stub_sdl2_names[0]));
    assert(rh_ds_is_audio_name_claimed(stub_sdl2_names[1]));
    rh_ds_detach_slot(1, 1);
    assert(!rh_ds_is_audio_name_claimed(stub_sdl2_names[1]));
}

static void check_container_id_3_tiers(void) {
    GUID g;
    /* GUID parsing + GUID_NULL rejection */
    assert(rh_parse_guid_utf8("{11223344-5566-7788-99AA-BBCCDDEEFF00}", &g) == 1);
    assert(g.Data1 == 0x11223344u && g.Data2 == 0x5566u && g.Data3 == 0x7788u);
    assert(rh_parse_guid_utf8("11223344-5566-7788-99aa-bbccddeeff00", &g) == 1);
    assert(rh_parse_guid_wstr(L"{A1B2C3D4-E5F6-1122-3344-5566778899AA}", &g) == 1);
    assert(rh_parse_guid_utf8("{00000000-0000-0000-0000-000000000000}", &g) == 0);
    assert(rh_parse_guid_utf8("00000000-0000-0000-0000-000000000000", &g) == 0);
    assert(rh_parse_guid_utf8("not-a-guid", &g) == 0);
    assert(rh_parse_guid_utf8("{11223344-5566-7788-99AA-BBCCDDEEFF0G}", &g) == 0);

    assert(rh_container_id_equal("{11223344-5566-7788-99AA-BBCCDDEEFF00}",
                                 "11223344-5566-7788-99aa-bbccddeeff00") == 1);

    /* (a) Tier 1 SDL 3.6+ properties: reversed order + user-renamed speaker */
    RhAudioCandidate cands[3] = {
        {10, "Speakers (DualSense Wireless Controller)", 4, "{aaaaaaaa-aaaa-aaaa-aaaa-aaaaaaaaaaaa}", 0},
        {20, "My Custom Renamed Speaker",                4, "{bbbbbbbb-bbbb-bbbb-bbbb-bbbbbbbbbbbb}", 0},
        {30, "Headphones (Other)",                       2, "{bbbbbbbb-bbbb-bbbb-bbbb-bbbbbbbbbbbb}", 0}
    };
    int tier = 0;
    int idx = rh_ds_pick_audio_candidate(
        cands, 3, "BBBBBBBB-BBBB-BBBB-BBBB-BBBBBBBBBBBB", NULL, NULL, 0, &tier);
    assert(idx == 1 && tier == 1 && cands[idx].dev_id == 20);

    /* Tier 1 with non-GUID Linux sysfs-style container ID containing '-' */
    RhAudioCandidate linux_cands[2] = {
        {10, "DualSense Wireless Controller", 4, "usb-0000:00:14.0-2", 0},
        {20, "DualSense Wireless Controller", 4, "usb-0000:00:14.0-1", 0}
    };
    idx = rh_ds_pick_audio_candidate(linux_cands, 2, "usb-0000:00:14.0-1", NULL, NULL, 0, &tier);
    assert(idx == 1 && tier == 1 && linux_cands[idx].dev_id == 20);

    /* Tier 1 must reject GUID_NULL and fall through to Tier 3 */
    RhAudioCandidate null_cands[2] = {
        {10, "DualSense Wireless Controller", 4, "{00000000-0000-0000-0000-000000000000}", 0},
        {20, "Other Audio",                   4, "{11111111-1111-1111-1111-111111111111}", 0}
    };
    idx = rh_ds_pick_audio_candidate(
        null_cands, 2, "{00000000-0000-0000-0000-000000000000}", NULL, NULL, 0, &tier);
    assert(idx == 0 && tier == 3);

    /* (b) Tier 2 Windows Container ID (SDL 3.2-3.4, no SDL container property): reversed order + renamed */
    char win_names[2][256] = {"My Custom Renamed Speaker", ""};
    int win_unique[2] = {1, 0};
    idx = rh_ds_pick_audio_candidate(cands, 3, NULL, win_names, win_unique, 1, &tier);
    assert(idx == 1 && tier == 2 && cands[idx].dev_id == 20);

    /* (c) Ambiguous Windows FriendlyName (win_unique == 0) must fall through to Tier 3 */
    win_unique[0] = 0;
    idx = rh_ds_pick_audio_candidate(cands, 3, NULL, win_names, win_unique, 1, &tier);
    assert(idx == 0 && tier == 3 && cands[idx].dev_id == 10);

    /* (d) No Container ID at all (Linux/macOS < SDL 3.6): Tier 3 picks two distinct speakers by claim order */
    RhAudioCandidate two_ds[2] = {
        {10, "DualSense Wireless Controller",    4, NULL, 0},
        {20, "2- DualSense Wireless Controller", 4, NULL, 0}
    };
    idx = rh_ds_pick_audio_candidate(two_ds, 2, NULL, NULL, NULL, 0, &tier);
    assert(idx == 0 && tier == 3);
    two_ds[0].already_claimed = 1;
    idx = rh_ds_pick_audio_candidate(two_ds, 2, NULL, NULL, NULL, 0, &tier);
    assert(idx == 1 && tier == 3);
}

static void check_win_lookup_trigger(void) {
    const char *path = "\\\\?\\hid#vid_054c&pid_0ce6#dualsense";
    assert(rh_ds_need_win_lookup(3, path) == 1);
    assert(rh_ds_need_win_lookup(2, path) == 1);
    assert(rh_ds_need_win_lookup(0, path) == 1);
    assert(rh_ds_need_win_lookup(1, path) == 0);
    assert(rh_ds_need_win_lookup(3, "") == 0);
    assert(rh_ds_need_win_lookup(3, NULL) == 0);
}

int main(void) {
    check_error_a_strict_bt_hid();
    check_error_b_and_usb_readiness();
    check_error_c_routing_and_sdl2_claim();
    check_container_id_3_tiers();
    check_win_lookup_trigger();
    puts("multi_pad_bridge_check: passed");
    return 0;
}
'''


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument('--cc', required=True)
    ap.add_argument('--bridge', default=str(ROOT / 'bridge'))
    args = ap.parse_args()
    if os.name != 'nt':
        print('multi_pad_bridge_check: skipped (the bridge is Windows-only)')
        return
    bridge_dir = Path(args.bridge)
    bridge_c = bridge_dir / 'renhdrum_recomp_bridge.c'
    if not bridge_c.is_file():
        raise SystemExit(f'multi_pad_bridge_check: bridge not found: {bridge_c}')

    # Error E static check: SDL_PumpEvents must never be called from the bridge
    src_text = bridge_c.read_text(encoding='utf-8')
    assert 'SDL_PumpEvents' not in src_text, 'Error E: SDL_PumpEvents still present in bridge'
    assert 'pump_events' not in src_text, 'Error E: pump_events still present in bridge'
    assert 'pick < 0 && hid_path[0]' not in src_text, 'Step 4a: stale pick < 0 && hid_path[0] guard still present in bridge'

    with tempfile.TemporaryDirectory(prefix='recomp-multipad-') as tmp:
        folder = Path(tmp)
        harness = folder / 'check.c'
        harness.write_text(HARNESS, encoding='utf-8')
        exe = folder / 'check.exe'
        subprocess.run(
            [args.cc, '-std=c11', '-O1', '-Wall', '-Wextra', '-Werror',
             '-I', str(bridge_dir), '-I', str(ROOT.parents[1] / 'include'),
             str(harness), '-o', str(exe)],
            check=True,
        )
        subprocess.run([str(exe)], check=True, cwd=folder)


if __name__ == '__main__':
    main()
