# Brontide-NS2 `1.8.0` Changes (Lichii `nightly-2026-12-27` + RenHDrum `0.9.1`)

This page documents what changed in **Brontide-NS2 `1.8.0`** on top of `1.7.1` (base commit `6362610f3fb595c97bd405487d4c9da3486f785d`, twelve first-parent commits through `87c0c8203a`). It was published on the [download page](https://ryuhdr.threedola.workers.dev/download.html#dl-brontide-ns2) on 29 December 2026 with RenHDrum `0.9.0`. The package was replaced on 30 December 2026 (package `build2`): same `brontide-ns2.exe`, with the released RenHDrum `0.9.1` `renhdrum.dll`. The layout follows the earlier [`brontide-ns2-1.7.0-changes.md`](brontide-ns2-1.7.0-changes.md) history page.

| | |
|---|---|
| Build | Brontide-NS2 `1.8.0` (`brontide-ns2.exe`) |
| Upstream base | Lichii `nightly-2026-12-27` (`9a720186d8aca1f52b9821c66f27f8d820797bf4`) |
| Packaged commit | `87c0c8203a` (branch `hd-267`) |
| Core | Bundled `renhdrum.dll` is RenHDrum `0.9.1`, SHA-256 `4961f1d3d03e64c74fbb0905c4b96c677b0744475defee9678a7007993885bfc`; the emulator is compiled against the `0.9.0` header (`RENHDRUM_VERSION` `0x000900`). The 29 December package had `0.9.0` (core `9edaa27`), SHA-256 `dc95ef1adce4da2101e7d067b9c510c9217b0d9338a3d004ba3745307126c715` |
| Credits | Lichii (`zortos293`), Eglantine, Eden (GPL-3.0); RenHDrum core (MIT OR Apache-2.0) |

> **Menu standard:** Brontide-NS2 `1.8.0` is the first release using the standardized 29 December **HDrumble** menu (`Trigger strength`, `Trigger sensitivity`, `Test vibration` with L2/R2 trigger check, and **Advanced** rows). See [ui-guidelines.md](ui-guidelines.md) for the full menu specification. Brontide-NS2 does **not** have `Game moments`, `Game-aware triggers`, or `Game sounds`.

---

## 1. Lichii `nightly-2026-12-27` vs. Brontide-NS2 `1.8.0`

The merge commit `880f0e4cdd` rebases Brontide-NS2 onto Lichii `nightly-2026-12-27` (memory fixes and NVIDIA pipeline/shader updates from upstream; run `git log 6362610f3..9a720186d8` in an upstream clone for the full commit history). On top of that base, this build makes the following changes:

| Lichii `nightly-2026-12-27` | Brontide-NS2 `1.8.0` (`87c0c8203a`) | Why | Main files |
|---|---|---|---|
| Separate RenHDrum `0.8.0` block plus classic/Big Picture paths | Single RenHDrum `0.9.0` path, classic Qt UI, auto-updater and bug-report URL off, `automatic_reports` locked off | Guarantees at most one rumble path per controller and avoids silent reports | `cpmfile.json`, `.patch/sdl3-hdrumble/`, `src/hid_core/frontend/emulated_controller.cpp`, `src/qt_common/config/qt_config.cpp` |
| OpenGL UI references remaining | Removed remaining OpenGL UI; reconciled 12 new Lichii settings (`static_cpu`, `yield_backoff`, `enable_joycon2link_direct`, `gdbstub_allow_network`); plain OOM dialog | Keeps the Windows MSVC build clean after Lichii dropped OpenGL | `src/lichii/configuration/`, `src/lichii/main_window.{h,cpp}`, `src/video_core/nvn/recorder.cpp` |
| XInput default on SDL `3.4.x` (no Xbox trigger motors) | Sets `SDL_HINT_JOYSTICK_RAWINPUT="1"` before `SDL_Init()` on SDL `3.4.x` when `renhdrum.dll` is loaded and Xbox support is on | Restores four-motor Xbox trigger rumble on SDL `3.4.x` | `src/input_common/drivers/sdl_driver.cpp` |
| Unchecked DLL loading | Loads `renhdrum.dll` strictly from the directory beside `brontide-ns2.exe` (`LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR \| LOAD_LIBRARY_SEARCH_DEFAULT_DIRS`) and runs `RENHDRUM_CHECK_ABI()` | Prevents DLL search-path hijacks and ABI mismatch crashes; falls back cleanly to ordinary rumble | `externals/renhdrum/renhdrum.h`, `src/input_common/drivers/renhdrum_pad.cpp` |
| Earlier per-controller trigger toggles | Unified **Trigger strength** (`0..125 %` in `25 %` steps, default `100 %`, `0` = `Off`) and **Advanced > Trigger sensitivity** (`Low \| Normal \| High`, default `Normal`) | One clear trigger control across DualSense, Xbox One / Series, and Flydigi Apex 5; removes duplicate legacy labels | See item 11 below |
| Older trigger boost (`0x26` send-time curve) | Core firm force set (`renhdrum_tri_trigger_set_force_set(h, 1)`) scaled in one place via `renhdrum_trigger_scale_force` / `renhdrum_trigger_scale_xbox` | Matches previous strength byte for byte at `100 %` without double boosting | `src/input_common/drivers/renhdrum_pad.cpp` |
| **Test vibration** checks grips only | Holding **L2** or **R2** (past `12/255`) while pressing **Test vibration** plays a two-kick trigger pulse and then sends Off | Lets players verify trigger kicks directly from the menu | `src/lichii/configuration/hd_rumble_dialog.cpp`, `renhdrum_pad.cpp` |
| No Flydigi Apex 5 support | Vendor HID `0xFFA0` usage `1` (32-byte reports, `FILE_SHARE_READ \| FILE_SHARE_WRITE`) with 40 ms ACK retry and Space Station coexistence (**Experimental**) | Drives grips and triggers safely without conflicting with Flydigi Space Station | `src/input_common/drivers/renhdrum_pad.{h,cpp}` |
| Switch 2 Pro HD Rumble default On (`1.7.1`) | **Switch 2 Pro HD Rumble** default **Off** (**Experimental**); **Steam Controller trackpads** default **Off** (`28DE:1302`/`1303` only, **Experimental**); **DualShock 4** toggle (**Experimental**) | Safer defaults for hardware paths still seeking physical testing | `src/lichii/configuration/renhdrum_settings_dialog.cpp`, `configure_hd_rumble.cpp` |
| No diagnostics export | **Advanced > Save diagnostics report** (`renhdrum_report_write`, strips usernames and personal paths) | Helps collect clean controller feedback | `src/lichii/configuration/renhdrum_settings_dialog.cpp` |

### Standardized `HDrumble` menu in `1.8.0`

- Top level: `Vibration`, `Vibration strength` (`25–150 %`), `HD Haptics+` (DualSense only), `Trigger strength` (`0–125 %`, `0` = `Off`, default `100 %`), `Controller speaker` (`Off | HD Haptics taps`), `Speaker volume`, `Test vibration` (hold **L2** or **R2** to test triggers).
- **Advanced**: `Lift weak rumble`, `Trigger sensitivity` (`Low | Normal | High`, default `Normal`), `Trigger rumble` (Xbox rotor trigger rumble, default **Off**), Switch Pro Bluetooth mode (`Detailed (5 ms)` default), `Reset to recommended`, and **Save diagnostics report**.
- Turning off `Vibration` hides every row below it. Turning off `HD Haptics+` hides `Trigger strength`, `Controller speaker`, `Speaker volume`, and `Trigger sensitivity`. Xbox pads without trigger motors hide all trigger rows.
- Legacy `xbox_reactive_triggers` is migrated once (`0 -> 0`, `1 -> 100`) without deleting the old key. Pairing `1.8.0` with an older `renhdrum.dll` missing the four new trigger functions hides the new rows instead of crashing.
- Opt-in CSV trigger trace: set `BRONTIDE_TRIGGER_TRACE=1` (unset by default) to write `brontide_trigger_trace.csv` beside the executable outside the input lock.

### Commit breakdown (`6362610f3..87c0c8203a`)

1. `880f0e4cdd`: merge Lichii `nightly-2026-12-27` into `hd-267`, remove Lichii's separate RenHDrum `0.8.0` block, add SDL3 patches `0006`/`0007` (skip `0005`).
2. `bb2716e435`: drop remaining OpenGL UI, reconcile 12 new Lichii settings, add plain OOM dialog, enable `SDL_HINT_JOYSTICK_RAWINPUT="1"` on SDL `3.4.x`.
3. `c035b6b414`: upgrade to RenHDrum `0.9.0` C ABI, strict beside-exe loader with `RENHDRUM_CHECK_ABI()`, zero-init `RenHdcConfig`, `renhdrum_settings_resolve_pure`, `renhdrum_game_audio_sync_store`, `renhdrum_device_classify` filtering.
4. `c0240eac09`: tighten disable/exit silence paths for Xbox, DS4, DualSense DSP, and Switch 2 Pro (3 silent frames before teardown).
5. `3a34393ece`: standardize **HDrumble** menu, guard Switch 1 tick with master enable, split `DEV_PRO2` bitmask, wire Switch 2 Pro / Steam trackpads (**default Off**), add **Save diagnostics report**.
6. `065a7e095d`: add Flydigi Apex 5 (`37D7:2501`, vendor HID `0xFFA0`, triggers disabled when 2+ Apex 5 pads are attached).
7. `a07f895e52`: bump version metadata to `1.8.0` and update `BRONTIDE-SOURCE.txt`.
8. `4524cf920b` → reverted by `5d8e9c0d0a`: experimental hold-only trigger-boost attempt reverted cleanly (see section 3).
9. `8d90bf342f`: boost DualSense `0x26` kicks, decouple Xbox trigger switches (rotor `Trigger rumble` default **Off**), add opt-in `BRONTIDE_TRIGGER_TRACE=1`.
10. `3fe1a21153`: share `0x26` kick boost with Flydigi Apex 5.
11. `87c0c8203a`: unify **Trigger strength** / **Trigger sensitivity**, move to core firm force set (`renhdrum_tri_trigger_set_force_set(h, 1)`), remove duplicate host boost, add L2/R2 **Test vibration** trigger check.
    Trigger-logic header: src/input_common/drivers/renhdrum_trigger_logic.h
    Other main files: `externals/renhdrum/renhdrum.h`, `src/input_common/drivers/renhdrum_pad.{h,cpp}`, `src/lichii/configuration/configure_hd_rumble.cpp`, `src/lichii/configuration/renhdrum_settings_dialog.{h,cpp}`, `src/lichii/configuration/hd_rumble_dialog.cpp`.

---

## 2. Which path each controller takes

All Experimental paths below welcome physical hardware feedback via the [controller test form](https://github.com/trzz1214/RenHDrum/issues/new?template=controller-test.yml) (attach a **Save diagnostics report** file from **Advanced** if anything feels off).

| Controller | Path | Default | Status on this build |
|---|---|---|---|
| DualSense / DualSense Edge | RenHDrum `0.9.0` (USB 4-ch / BT `0x36` + speaker + adaptive triggers) | On | Tested by hand on this build (trigger strength and sensitivity tuning) |
| Switch Pro Controller (gen 1) | RenHDrum `0.9.0` (`Detailed (5 ms)` BT default) | On | Supported (`0.9.0` core) |
| Xbox One / Xbox Series | RenHDrum `0.9.0`, four motors (`Trigger strength` On, rotor `Trigger rumble` Off) | On | Trigger kicks tested by hand on Xbox One; RawInput enabled on SDL `3.4.x` |
| DualShock 4 | RenHDrum `0.9.0`, two motors (`ds4_enabled`) | On | Experimental (feedback welcome) |
| Xbox 360 / XInput without trigger motors | RenHDrum `0.9.0`, two motors | On | Experimental (feedback welcome) |
| Switch 2 Pro Controller | RenHDrum `0.9.0` (`switch2_pro_hd`, 3 silent frames on disable) | **Off** | Experimental (feedback welcome) |
| Steam Controller (2026) | RenHDrum `0.9.0` trackpad tones (`28DE:1302`/`1303` only, excludes `1304` dongle) | **Off** | Experimental (feedback welcome) |
| Flydigi Apex 5 (`37D7:2501`) | RenHDrum `0.9.0` grips + vendor HID `0xFFA0` triggers | On (`100 %`, `0` = Off) | Experimental — owner testing of `Off` / `50 %` / `100 %` / `125 %` and `Low / Normal / High` sensitivity especially welcome |
| Joy-Con 2 | Ordinary rumble (`RENHDRUM_DEVICE_JOYCON2` filtered out) | Ordinary rumble | Not routed through RenHDrum |
| Steam Deck (built-in) | Ordinary rumble (`steam_grip_format == 0` filtered out) | Ordinary rumble | Not routed through RenHDrum |

---

## 3. Problems met and how they were solved

| Problem | Cause | Fix / outcome |
|---|---|---|
| False trigger kicks while holding R2 (slingshot / aiming in Ocarina of Time) | Experimental commit `4524cf920b` lifted small Switch 2 amplitudes and removed `tri_note_action` suppression | Cleanly reverted by `5d8e9c0d0a`; kept raw amplitudes for hit detection and kept `tri_note_action` suppression active outside Test mode |
| Risk of double-boosting triggers | Host `0x26` boost overlapped with the new core firm force set | Removed host `BoostDualSenseVibrationEffect` in `87c0c8203a` and moved scaling into `renhdrum_trigger_scale_force` / `renhdrum_trigger_scale_xbox` |
| Unwanted Xbox rotor trigger rumble when using reactive kicks | Rotor rumble and reactive kicks shared one switch | Decoupled them in `8d90bf342f`, set rotor **Trigger rumble** default to **Off**, and migrated `xbox_reactive_triggers` once in `87c0c8203a` |
| Windows tagging Flydigi Apex 5 as XInput (`IG_`) | Driver exposes an XInput interface alongside vendor HID | Detected `RENHDRUM_FAMILY_FLYDIGI` (`37D7:2501`) before `IsXboxStyle` and opened vendor HID `0xFFA0` with shared read/write (`065a7e095d`) |
| Rumble packet sent after turning `Vibration` off | Switch 1 tick ran after `SendNeutralPacket` | Guarded Switch 1 `engine_tick` with `hd_enabled` (`3a34393ece`) |
| Device bitmask collision with Switch 2 Pro | Pro 2 shared a bitmask slot with existing controllers | Split `DEV_PRO2 = 64` while keeping `DEV_FLYDIGI = 32` and `DEV_ALL = 63` (`3a34393ece`) |
| Controllers staying active when settings changed while paused | Disable path did not zero DSP halves or send silent Pro 2 stop frames | `c0240eac09` zeroes DualSense DSP under lock and sends 3 silent Pro 2 frames before teardown |
| Crashes or hijacks from wrong `renhdrum.dll` | Bare DLL search path or mismatched struct sizes | Strict beside-exe `LoadLibraryExW` + `RENHDRUM_CHECK_ABI()` with clean fallback to ordinary rumble (`c035b6b414`) |

---

## 4. How to turn each feature off

| Feature | How to turn off |
|---|---|
| Trigger kicks (DualSense / Xbox / Apex 5) | Set **Trigger strength** to `Off` (`0`). Immediately sends Off and hides **Trigger sensitivity** |
| DualSense triggers and speaker together | Turn **HD Haptics+** off |
| Xbox rotor trigger rumble | Leave **Advanced > Trigger rumble** at **Off** (default) |
| Trigger sensitivity adjustment | Leave **Advanced > Trigger sensitivity** at **Normal** (default) |
| Test vibration trigger pulse | Release **L2** and **R2** before pressing **Test vibration** to test grip rumble only |
| Switch 2 Pro HD Rumble / Steam trackpads | Leave both toggles at **Off** (default) |
| Trigger CSV trace | Leave `BRONTIDE_TRIGGER_TRACE` unset (default) |
| All RenHDrum haptics | Turn **Vibration** off at the top of **HDrumble**, or remove `renhdrum.dll` beside `brontide-ns2.exe` |
