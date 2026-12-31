"""Check that the bridge does not keep starting SDL audio while a wired DualSense has no matching speaker.

SDL counts SDL_InitSubSystem calls in 8 bits: the 256th unbalanced call wraps the count to 0, SDL starts audio again and
the game's own stream dies (about 21 minutes with one pad retrying every 5 s).

A fake SDL3 lists only "Speakers (Realtek)" while two wired DualSense pads ask for audio, 600 tries in all. Each host
behaviour runs in its own process, because the bridge keeps its "audio held" state for the whole run. Expected calls to
hos_sdl_init:
  ok     host returns 1                          -> 1
  late   host fails twice, then returns 1        -> 3
  never  host always fails                       -> 32 (the cap)
  zero   host returns 0 although SDL started     -> 32 (the cap, far below 256)
  minus  host returns -1 twice (failed), then 1  -> 3 (a negative value is a failure, not success)
Every pad must still count all of its own 300 tries, so the retry loop itself is unchanged.

Usage:
  python integrations/recomp-c/tests/sdl_audio_init_check.py --cc <clang.exe> [--bridge <dir>]
"""
import argparse
import os
from pathlib import Path
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[1]   # integrations/recomp-c

SCENARIOS = [('ok', 1), ('late', 3), ('never', 32), ('zero', 32), ('minus', 3)]

HARNESS = r'''
#include <stdarg.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include "renhdrum_recomp_bridge.c"

#define TRIES 600

static const char *mode = "";
static int init_calls = 0;
static int bad_flags = 0;
static int stream_opens = 0;

void hos_log(const char *fmt, ...) { (void)fmt; }
int64_t hos_now_ns(void) { return 5000000000ll; }

int hos_sdl_init(uint32_t subsystems) {
    init_calls++;
    if (subsystems != 0x10u) bad_flags++;
    if (!strcmp(mode, "ok")) return 1;
    if (!strcmp(mode, "late")) return init_calls > 2;
    if (!strcmp(mode, "minus")) return init_calls > 2 ? 1 : -1;
    return 0; /* "never" and "zero" look the same to the bridge */
}

/* ---- SDL3 with one speaker that is not a DualSense ---- */
static uint32_t *fake_playback_devs(int *count) {
    uint32_t *devs = (uint32_t *)malloc(2 * sizeof(*devs));
    if (!devs) exit(2);
    devs[0] = 7;
    devs[1] = 0;
    *count = 1;
    return devs;
}
static const char *fake_dev_name(uint32_t id) { (void)id; return "Speakers (Realtek)"; }
static int fake_dev_format(uint32_t id, void *spec, int *frames) {
    const int s[3] = {0x8120, 2, 48000}; /* format, channels, freq */
    (void)id;
    memcpy(spec, s, sizeof(s));
    if (frames) *frames = 480;
    return 1;
}
static void *fake_open_stream(uint32_t id, const void *spec, void (SDLCALL *cb)(void *, void *, int, int), void *user) {
    (void)id; (void)spec; (void)cb; (void)user;
    stream_opens++;
    return NULL;
}
static void fake_free(void *p) { free(p); }

int main(int argc, char **argv) {
    if (argc != 3) return 2;
    mode = argv[1];
    const int want = atoi(argv[2]);

    sdl.is_sdl3 = 1;
    sdl.get_playback_devs = fake_playback_devs;
    sdl.get_dev_name = fake_dev_name;
    sdl.get_dev_format = fake_dev_format;
    sdl.open_audio_stream = fake_open_stream;
    sdl.free_mem = fake_free;
    for (int i = 0; i < 2; i++) {
        rh_ds_slots[i].active = 1;
        rh_ds_slots[i].is_bt = 0;
        rh_ds_slots[i].pad = (void *)(uintptr_t)(0xA001u + (unsigned)i);
        rh_ds_slots[i].dsp = (RenHdcDualSenseDsp *)(uintptr_t)(0x2000u + (unsigned)i);
    }

    for (int i = 0; i < TRIES; i++) rh_ds_try_open_audio(i % 2);

    const int a0 = rh_ds_slots[0].audio_attempts, a1 = rh_ds_slots[1].audio_attempts;
    const int ok = init_calls == want && !bad_flags && a0 == TRIES / 2 && a1 == TRIES / 2 && stream_opens == 0;
    printf("%-5s hos_sdl_init calls: %d (want %d), audio_attempts: %d / %d (want %d): %s\n",
           mode, init_calls, want, a0, a1, TRIES / 2, ok ? "ok" : "FAILED");
    return ok ? 0 : 1;
}
'''


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument('--cc', required=True)
    ap.add_argument('--bridge', default=str(ROOT / 'bridge'))
    args = ap.parse_args()
    if os.name != 'nt':
        print('sdl_audio_init_check: skipped (the bridge is Windows-only)')
        return
    bridge_dir = Path(args.bridge)
    bridge_c = bridge_dir / 'renhdrum_recomp_bridge.c'
    if not bridge_c.is_file():
        raise SystemExit(f'sdl_audio_init_check: bridge not found: {bridge_c}')

    with tempfile.TemporaryDirectory(prefix='recomp-sdlaudio-') as tmp:
        folder = Path(tmp)
        harness = folder / 'check.c'
        harness.write_text(HARNESS, encoding='utf-8')
        exe = folder / 'check.exe'
        subprocess.run(
            [args.cc, '-std=c11', '-O1', '-Wall', '-Wextra', '-Werror', '-D_CRT_SECURE_NO_WARNINGS',
             '-I', str(bridge_dir), '-I', str(ROOT.parents[1] / 'include'),
             str(harness), '-o', str(exe)],
            check=True,
        )
        failed = [name for name, want in SCENARIOS
                  if subprocess.run([str(exe), name, str(want)], cwd=folder).returncode]
    if failed:
        raise SystemExit(f'sdl_audio_init_check: FAILED ({", ".join(failed)})')
    print('sdl_audio_init_check: passed')


if __name__ == '__main__':
    main()
