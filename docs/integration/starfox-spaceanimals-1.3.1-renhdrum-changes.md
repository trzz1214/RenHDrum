# `SpaceAnimalsRecomp` `1.3.1-renhdrum.1` Changes for RenHDrum 0.8.0

> Applies to `SpaceAnimalsRecomp` `1.3.1-renhdrum.1` (PR #127, closed without merging) and RenHDrum `0.8.0`, kept as history.

This page documents the RenHDrum integration in [PR #127](https://github.com/SerenityG4K/SpaceAnimalsRecomp/pull/127) against upstream [`SpaceAnimalsRecomp`](https://github.com/SerenityG4K/SpaceAnimalsRecomp) `v1.3.1` (`c1931a5`), plus the small early-access packaging commit on top of it: 4 PR commits on branch `renhdrum` in [my fork](https://github.com/trzz1214/SpaceAnimalsRecomp-RenHDrum) (39 files changed across the PR) and 1 packaging commit on branch `renhdrum-web`. Everything is broken down by feature so upstream maintainers, or anyone integrating RenHDrum into a Wwise-based recompiled port, can see how each piece hooks in and take or skip parts independently. I do not distribute any built game or game data: the early-access Windows package only contains the launcher, scripts, and compiler toolchain, and compiles the game locally from the player's own `.nup` dump; it is listed on the [download page](https://ryuhdr.threedola.workers.dev/download.html#dl-starfox).

| | |
|---|---|
| Upstream base | `SpaceAnimalsRecomp` `v1.3.1` (`c1931a5`) |
| Pull request | [SerenityG4K/SpaceAnimalsRecomp#127](https://github.com/SerenityG4K/SpaceAnimalsRecomp/pull/127) (fork [`trzz1214/SpaceAnimalsRecomp-RenHDrum`](https://github.com/trzz1214/SpaceAnimalsRecomp-RenHDrum), branch `renhdrum`, HEAD `d04afa8`) |
| Early-access build | Version `1.3.1-renhdrum.1` (branch `renhdrum-web`, HEAD `e28a9a6`) |
| Core | RenHDrum `0.8.0`, `renhdrum.dll` SHA-256 `cbacf4eae2527bda6835b155c5d03da519723dfef4aa0b61d61ac796645c7338`, header `recomp/runtime/renhdrum/renhdrum.h` (`RENHDRUM_VERSION` `0x000800`) |
| Tested by hand | DualSense over USB (HD Rumble, F1 › HD Rumble settings, controller speaker game sounds, touchpad menu toggle, clean exit) |
| Checked by scripts | `recomp/verif/verifier.py rapide`, `langues.py` (`297/297` in ES/DE/IT/PT-BR), `construire.py` (0 warnings), `son_renhdrum.py` (`588` events / `1,241` sources), offline decode check (`1,241/1,241` Opus + PTADPCM sources, 0 errors) |

---

## 1. RenHDrum 0.8.0 C bridge, host shims, and Windows DLL setup

- **Commit:** `f31a8a4` (`build: add RenHDrum C bridge, host shims, and Windows DLL setup`)
- **What it does:** Adds the shared [`integrations/recomp-c/bridge`](../../integrations/recomp-c/bridge/) files under `recomp/runtime/renhdrum/`, implements the three host shims expected by the bridge under `#ifdef _WIN32` in `recomp/runtime/os/renhdrum_hote.cpp`, teaches `recomp/link.py` to compile `renhdrum_recomp_bridge.c` and copy `renhdrum.dll` beside `recomp_main.exe`, and registers `renhdrum.dll` `0.8.0` in `recomp/launcher/outils.py` (downloaded from GitHub Releases with SHA-256 verification).
- **Attachment points (`hos_*` shims in `recomp/runtime/os/renhdrum_hote.cpp`):**
  - `hos_log(fmt, ...)` forwards bridge diagnostics into `HLOG("renhdrum", ...)`.
  - `hos_now_ns()` provides a monotonic nanosecond clock from `QueryPerformanceCounter` (using quotient + remainder to avoid 64-bit overflow).
  - `hos_sdl_init(sub)` checks `(sub & 0x10u)` and initializes SDL's audio subsystem via `GetModuleHandleA("SDL3.dll")` + `GetProcAddress(..., "SDL_InitSubSystem")` so the DualSense USB speaker can open even though the host normally only initializes `SDL_INIT_GAMEPAD`.
- **Main files:** `recomp/runtime/renhdrum/{renhdrum.h,renhdrum_recomp_bridge.c,renhdrum_recomp_bridge.h,README.md}`, `recomp/runtime/os/renhdrum_hote.cpp`, `recomp/build.py`, `recomp/link.py`, `recomp/launcher/{outils.py,preparer.py}`, `recomp/licences/{RenHDrum-MIT.txt,THIRD_PARTY_NOTICES.txt}`, `README.md`.
- **How to turn off:** Not needed on its own; Linux builds skip the bridge (`#ifdef _WIN32`), and if `renhdrum.dll` is missing at runtime `rh_load()` claims no pads and leaves standard SDL rumble active.
- **Recommendation & dependencies:** **Recommended**; sections 2 and 4 build on this bridge.

---

## 2. HD Rumble wiring, F1 menu, and clean exit

- **Commits:** `c4aa04b` (`input: wire RenHDrum HD Rumble, F1 menu, and launcher settings`), `ee52d5f` (`menu: controller touchpad opens the in-game menu`)
- **What it does:**
  - **Runtime routing (`recomp/runtime/os/input.cpp`):** Calls `rh_set_switch_gen(2)` (Switch 2 amplitudes), `rh_load()`, and `rh_set_enabled()` during `init()`. `suivre_pads()` calls `rh_attach(p.g)` / `rh_detach(p.g)` on hotplug while filtering out Steam Input virtual pads (`SDL_GetGamepadSteamHandle(p.g) != 0` or `0x28DE:0x11FF`) so two vibration paths never stack.
  - **Vibration hooks:** Guest calls to `nn::hid::SendVibrationValue` (`svc_hid.cpp`) enter `host_set_vibration()`, which forwards raw unscaled `(amp_low, freq_low, amp_high, freq_high)` to `rh_vibration()` outside `g_vib_lk` while gameplay is active. `appliquer_vibrations()` sends `rh_permit(on)` on window-focus or F1-menu transitions and skips `SDL_RumbleGamepad` for any pad where `rh_pad_is_claimed(p.g)` returns `1`.
  - **Clean exit (`input_fermer()`):** Wired before `ExitProcess` / `TerminateProcess` / `_exit` in `kernel.cpp`, `present.cpp`, and `record.cpp`. Stops the speaker thread (`hle_wwise_fermer()`), calls `rh_shutdown()`, then zeroes and closes open SDL gamepads under `g_pads_lk` so DualSense speakers/triggers release and Switch Pro controllers exit `0x30` mode cleanly.
  - **Settings & UI:** Adds `hd_rumble = 1` to `recomp.ini` (`RECOMP_HD_RUMBLE` env var), a **Controls › HD Rumble** toggle in the F1 menu (locking the standard `vibration` slider to `-` while RenHDrum is active), a dynamic **HD Rumble settings** subpage populated from `rh_option_*` (with merged DualSense **Rumble type**, **Reset to recommended**, and live `renhdrum.ini` saving), a Windows-only **HD Rumble** switch in the launcher (`es/de/it/pt-BR` translations included), and controller touchpad click support (`SDL_GAMEPAD_BUTTON_TOUCHPAD`, rising edge only) to toggle the F1 menu.
- **Main files:** `recomp/runtime/os/{input.cpp,menu.cpp,menu.h,settings.cpp,settings.h,settings_ecrire.cpp,kernel.cpp,present.cpp,record.cpp,gfx.h,hos.h}`, `recomp/launcher/{dessin.cpp,lanceur.cpp,lanceur.h,textes.cpp,textes_langues.cpp}`, `README.md`, `docs/DEV-NOTES-fr.md`.
- **How to turn off:** Set `RECOMP_HD_RUMBLE=0`, set `hd_rumble = 0` in `recomp.ini`, toggle **HD Rumble** off in the F1 menu or launcher Settings, or remove `renhdrum.dll`. All fallback controllers revert to standard SDL rumble.
- **Recommendation & dependencies:** **Recommended** for the `input.cpp` hooks and `input_fermer()` shutdown path; **Optional** for the touchpad shortcut and launcher setting.

---

## 3. DualSense controller speaker via Wwise `PostEvent` and build-time sound table

- **Commit:** `d04afa8` (`audio: route game sound effects to the DualSense speaker via RenHDrum`)
- **Why this approach:** Star Fox statically links Wwise `2024.1.13` inside `main` with no exported symbols and mixes all voices internally into a single output stream (`hle_audio.cpp`), so individual sound effects cannot be split out after Wwise mixes them. Instead, I hook `AK::SoundEngine::PostEvent` to know *when* an event fires and *which* `AkUniqueID` it triggers, and read the audio assets from the player's own dump at build time.
- **Attachment point (`PostEvent` hook):**
  - `recomp/hooks.txt` adds `main 0xbc3cc80` (`AK::SoundEngine::PostEvent`), which tells the recompiler's codegen to emit dispatch-table calls for direct internal `bl` call sites in `main`.
  - `hle_wwise_init()` (`recomp/runtime/os/hle_wwise.cpp`, called from `host_main.cpp` before `plugin_charger()` and `rt_dispatch_finalize()`) scans `rt_dispatch_table()` linearly to capture `g_orig_post_event` without calling `rt_lookup()` prematurely (which would sort the table and alter plugin registration order), then registers `hle_post_event`.
  - `hle_post_event()` reads `event_id = (uint32_t)ctx->x[0]` and `game_obj = ctx->x[1]`, calls `g_orig_post_event(ctx)` first so the game's main audio is untouched, optionally logs (`RECOMP_WWISE_LOG=1`), and enqueues non-blocking (`try_to_lock`, fixed 64-slot ring) to the speaker worker thread.
- **Build-time sound table (`recomp/launcher/son_renhdrum.py`):**
  - Runs as step `son` in `preparer.py` (right after `shaders`), reading `romfs/data.zip` from the player's `.nup` file via `romfs_shaders.DataZip`. **No game audio or assets are stored in the repository.**
  - Recovers lowercase FNV-1 32-bit event and bus names from `VIPR`, `STID`, and JSON strings in the player's dump, then classifies events by name and Wwise bus into RenHDrum classes (`WEAPON` 22, `HIT` 177, `ENV` 55, `UI` 334; 588 events total, 1,241 unique WEM sources; dialogue, music, and ambient beds stay `NONE`).
  - Walks `Event -> Action Play (0x0403) -> Switch (T6) / Blend (T9) / Random-Sequence (T5)` across banks (choosing `player=self` or `mp_everyone`, `split_screen=none`, `wing_status=not_broken`, and picking the largest audio layer in Blend containers), while **skipping any sound on `motion_master`, `rumble_*`, or `lfe_*` buses** so Wwise Motion stays on `nn::hid::SendVibrationValue`.
  - Extracts intact `0x3041` Wwise Opus (`963` sources) and `0x8311` PTADPCM (`278` sources) payloads from `.bnk` `DIDX`/`DATA` or external FNV-1a-hashed `.wem` files into `recomp/build/full/renhdrum_snd.bin` (`RHSND1`, `57.2 MB`). If step `son` fails, `preparer.py` logs a warning and continues building without controller speaker audio.
- **Runtime decoding and streaming (`recomp/runtime/os/hle_wwise.cpp`, `ptadpcm.{h,cpp}`):**
  - `outils.py` downloads official `libopus 1.6.1` sources (`BSD-3-Clause`, SHA-256 verified) and `link.py` compiles the decoder statically on Windows; `ptadpcm.{h,cpp}` implements Wwise `0x8311` decoding (adapted from vgmstream under ISC license). Wwise `0x3041` Opus packets are read using the WEM `seek` packet-size table (`frame_size = 960`, `pre_skip = 312`, trimmed to `num_samples`). Multichannel (>2 ch) sounds are downmixed to stereo/mono and cached in a 64 MB LRU PCM cache (`std::shared_ptr`).
  - `hle_wwise_son_actif()` keeps `RENHDRUM_OPT_NEEDS_GAME_AUDIO` rows hidden in the F1 menu when `renhdrum_snd.bin` is absent, and shows them once the table is loaded. `input.cpp` also re-logs `rh_status_line()` ~3 s after init so controller detection is visible in the log.
  - Note on menu routing choices: because `hle_post_event()` always calls `g_orig_post_event()` and Wwise mixes its main output internally, `"Controller only"` and `"Both"` behave identically on the main speakers (both keep game audio on the main output while enabling controller speaker playback).
- **Main files:** `recomp/hooks.txt`, `recomp/runtime/os/{hle_wwise.cpp,ptadpcm.cpp,ptadpcm.h,hos.h,host_main.cpp,input.cpp,menu.cpp,menu.h}`, `recomp/launcher/{son_renhdrum.py,preparer.py,outils.py,paquet.py,paquet_linux.py,dessin.cpp,textes.cpp,textes_langues.cpp}`, `recomp/link.py`, `recomp/licences/{opus-COPYING.txt,vgmstream-COPYING.txt,THIRD_PARTY_NOTICES.txt}`, `README.md`, `docs/DEV-NOTES-fr.md`.
- **How to turn off:** Set **Rumble type** to `Standard` or `HD Haptics` in F1 › **HD Rumble settings**, or turn off **Game sounds on the controller** (`dualsense_game_sounds`) / per-class routing (`dualsense_snd_*`) in `renhdrum.ini`.
- **Recommendation & dependencies:** **Optional** (game-specific DualSense speaker layer). Needs RenHDrum `0.7.0+` (`renhdrum_game_audio_*`).

---

## 4. Controller speaker: push in real time

This was the key bug I hit while wiring Star Fox's controller speaker, and it applies to any integration calling `renhdrum_game_audio_push`:

- **`renhdrum_game_audio_push` is a live-streaming API, not a fire-and-forget buffer.** Inside RenHDrum, each active voice keeps a ring buffer of only **~170 ms** (`8,192` samples at 48 kHz; pushing more overwrites the oldest samples) and expires **100 ms** after the last push (with up to 16 concurrent voices).
- **What went wrong at first:** Decoding a full 1–3 s laser or explosion sound and pushing all of its frames in a single call overflowed the ~170 ms ring immediately, leaving only the tail snippet (laser shots sounded like a short buzz instead of a laser chirp).
- **What works:** Give each playback instance its own `voice_id` (not `event_id`, so overlapping shots do not collide), wake the playback thread on a short cadence (~5 ms via `steady_clock`), maintain a small ~40 ms pre-buffer ahead of elapsed time, and push only the incremental slice due on each tick until the sound finishes. See `boucle_diffusion()` in `recomp/runtime/os/hle_wwise.cpp`.

---

## 5. Early-access packaging items (fork-only, not in PR #127)

- **Commit:** `e28a9a6` (`launcher: RenHDrum early-access package settings`, branch `renhdrum-web`)
- **What it does:** Sets the display version string to `1.3.1-renhdrum.1` (`recomp/VERSION`, `lanceur.h`, `lanceur.rc`), defaults `maj_auto` to `"0"`, makes `recomp/launcher/maj.py` refuse network update checks (`est_renhdrum`) so the launcher will not overwrite the early-access build with upstream's release, updates the update-check help string (`reg_maj_aide`) in all 6 launcher languages, and lets `paquet.py` warn and continue when the maintainer-only `recomp/launcher/extraits/` video clips directory is absent.
- **Recommendation & dependencies:** **Fork-only**; not part of PR #127.

---

## Related pages

- Integration overview: [README](README.md) · [Recomp games guide](recomp-games.md) · [C ABI Reference](c-abi-reference.md)
- HD Haptics+ and speaker routing: [hd-haptics-plus.md](hd-haptics-plus.md)
- Shared bridge and the other reference builds: [`integrations/recomp-c`](../../integrations/recomp-c/README.md) · [Longshot 4.1.0](longshot-4.1.0-changes.md) · [totk-pc-recomp 0.5.2](totk-recomp-0.5.2-renhdrum.1-changes.md)
