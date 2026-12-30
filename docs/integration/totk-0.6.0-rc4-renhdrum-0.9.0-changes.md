# `totk-pc-recomp` `0.6.0-rc4-renhdrum.1` Changes for RenHDrum `0.9.0`

This page documents my packaged build **`totk-pc-recomp` `0.6.0-rc4-renhdrum.1`** on top of upstream `totk-pc-recomp` `v0.6.0-rc4` (`5fc12477`, a preview release): 48 commits through `f380d1b5` on branch `renhdrum-266`. It was packaged on 30 December 2026 as a setup package with no game data included. For unchanged features carried over from `0.6.0-rc2-renhdrum.1` (rain, elemental blasts, shield surfing, touchpad zones), see [`totk-0.6.0-rc2-renhdrum-0.9.0-changes.md`](totk-0.6.0-rc2-renhdrum-0.9.0-changes.md).

| | |
|---|---|
| Upstream base | `totk-pc-recomp` `v0.6.0-rc4` (`5fc12477`, preview) |
| Packaged build commit | `f380d1b5` (48 commits above `5fc12477`, branch `renhdrum-266`) |
| Previous build of mine | `0.6.0-rc2-renhdrum.1` (`01970f17`, [history](totk-0.6.0-rc2-renhdrum-0.9.0-changes.md)) |
| Core | RenHDrum `0.9.0` (`d3c2377`, `RENHDRUM_VERSION` `0x000900`), bundled `renhdrum.dll` SHA-256 `dc95ef1adce4da2101e7d067b9c510c9217b0d9338a3d004ba3745307126c715` |
| Setup package | `TotK-Setup-0.6.0-rc4-renhdrum.1-windows` (ZIP), `150.4 MB`, SHA-256 `d1a78bd1e1e049b4b210302d139c4bf3c92ece004b9eca478c6897ca936513e9` |
| Date | 30 December 2026 |
| Game update requirement | Game update **`1.4.3`** is required for the new rumble features |
| Credits | `totk-pc-recomp` (MIT); RenHDrum core (MIT OR Apache-2.0) |

> **Standardized HDrumble menu:** This build uses the locked shared **HDrumble** menu (`Trigger strength`, `Controller speaker` with cutscene taps, `Triggers follow`, and `Trigger sensitivity`), matching [Brontide-NS2 `1.8.0`](brontide-ns2-1.8.0-changes.md) and [Longshot `4.3.1`](longshot-4.3.1-renhdrum-0.9.0-changes.md). See [ui-guidelines.md](ui-guidelines.md) for the full layout. The speaker volume slider keeps its existing `0–200 %` scale (default `100 %`, half the earlier full level) so saved speaker loudness does not change.

---

## 1. What changed since `0.6.0-rc2-renhdrum.1` (`01970f17..f380d1b5`)

First-parent commits on branch `renhdrum-266`:

- `e5fdd10e`: merged upstream `v0.6.0-rc4` (`5fc12477`, `VERSION` set to `0.6.0-rc4+renhdrum.1`), keeping both upstream shortcuts/per-language `runtime/ui_text/*.inc` files and my `pad_adopt`/`hd_adopt`, `pad_release`/`rh_detach`, `PAD_SOUND_WHERE`, and `TOUCHPAD_ZONES` changes.
- `62cec7e9`: documented `touchpad_zones` in `totk.ini.example` and stubbed `input_shutdown` in `tests/settings_exit_test.c`.
- `fd060359`: switched the DualSense speaker to **HD Haptics taps** during cutscenes (`runtime/pad_cutscene.h`, matching Longshot). Cutscenes are detected in `runtime/totk_fx.c` when the movie decoder is active (`movie_playing()`, `g_count > 0`) or when `frame_step_world_us() >= 0` while `PlayerStatus_00` is hidden with no menu, map, camera, shortcut wheel, dialogue, or `LoadingFade_00` open (without waiting for `seen_world`, so the opening cutscene is covered). `runtime/audio_mixer.c` blocks all game sounds from the controller speaker during cutscenes through an atomic flag while leaving TV audio untouched. Switches to taps immediately; after a cutscene ends, waits `500 ms` and returns once vibration is silent or after `1500 ms` at the latest.
- `59560b75`: updated `runtime/renhdrum.h` and the bridge to RenHDrum `0.9.0` (`d3c2377`), loaded the four new trigger functions (`renhdrum_trigger_scale_force`, `renhdrum_trigger_scale_xbox`, `renhdrum_tri_trigger_set_force_set`, `renhdrum_tri_trigger_set_sensitivity`), applied trigger strength scaling in one place, added `TOTK_PAD_SPEAKER` (`0` = `Off`, `1` = `Game sounds`, `2` = `HD Haptics taps`, migrating legacy `dualsense_game_sounds` `1 -> 1`, `0 -> 2`), added pure-C row rules in `runtime/ui/hdrumble_rows.{h,c}`, and rebuilt the **HDrumble** subpage in `runtime/ui/tab_hd_rumble.cpp` (opened from Controls; hides upstream's three rumble rows while RenHDrum is active; moves `Play game sounds on` into Advanced; keeps all main and Advanced rows searchable).
- `a453437f`: checked for an active DualSense in `rh_hd_triggers_on()` so turning **HD Haptics+** off only hides DualSense triggers without blocking Xbox or Flydigi triggers, and guarded `TOTK_PAD_SPEAKER` migration on a successful `rh_option_get("dualsense_game_sounds", ...)` read so a missing `renhdrum.dll` never overwrites the migrated value.
- `f380d1b5`: updated the **HDrumble** page description in `tools/renhdrum-install.txt`.

### Key differences from `0.6.0-rc2-renhdrum.1`

| Area | `0.6.0-rc2-renhdrum.1` | `0.6.0-rc4-renhdrum.1` (`f380d1b5`) |
|---|---|---|
| Upstream base | `v0.6.0-rc2` (`58146ce9`) | `v0.6.0-rc4` (`5fc12477`) |
| Core DLL | Earlier `0.9.0` build (`473f8262...`) | Final `v0.9.0` release DLL (`dc95ef1a...`, `d3c2377`) |
| Speaker setting | On/Off `dualsense_game_sounds` (Off silently fell back to taps) | Explicit `TOTK_PAD_SPEAKER`: `Off` / `Game sounds` / `HD Haptics taps` (`Off` mutes cutscenes too) |
| Cutscene speaker | `Dm_*` mapped to `NONE` with taps muted under Game sounds | Automatically switches to HD Haptics taps (plus deeper body rumble for heavy hits) during cutscenes |
| Trigger strength | 4 steps (`25–100 %`) with separate toggle | Unified `0–125 %` (`25 %` steps, `0` = `Off`), `Triggers follow` and `Trigger sensitivity` in Advanced |
| Menu layout | Embedded block in Controls with 3 collapsible sections | Dedicated **HDrumble** page opened from Controls with a vector controller diagram (`ImDrawList`) |

---

## 2. Which path each controller takes

Nobody has played `0.6.0-rc4-renhdrum.1` yet; all rows below are pending live playtesting. If you try this build, please send a report via the [controller test form](https://github.com/trzz1214/RenHDrum/issues/new?template=controller-test.yml).

| Controller | Path | HD Haptics+ | Status on this build |
|---|---|---|---|
| DualSense, Bluetooth | RenHDrum `0.9.0` (`0x36` + speaker + triggers + sound-shaped haptics) | Yes | Automated checks only; not yet played on `0.6.0-rc4` |
| DualSense, cable | RenHDrum `0.9.0` (4-ch USB audio + triggers + speaker + sound-shaped haptics) | Yes | Automated checks only; not yet played on `0.6.0-rc4` |
| Switch Pro Controller | RenHDrum `0.9.0` + Game moments | Core effects | Experimental; not yet played |
| Xbox One / Xbox Series | RenHDrum `0.9.0` + trigger strength + Game moments | Core effects | Experimental; not yet played |
| Xbox 360 / DualShock 4 | RenHDrum `0.9.0`, two motors + Game moments | Core effects | Experimental; not yet played |
| Joy-Con / Switch 2 Pro / Steam Controller (2026) / Flydigi Apex 5 | RenHDrum `0.9.0` bridge paths (where supported) | Core effects | Experimental; not yet played |

---

## 3. Verification and open items

### What has not been tried yet

- **No live playtest yet on `0.6.0-rc4-renhdrum.1`:** cutscene switching (including `PreRender` movies), speaker pops on transitions, trigger strength feel, USB cable vs. Bluetooth, Xbox/Flydigi triggers, and Pro HUD mode (if Pro HUD hides `PlayerStatus_00`, the speaker would stay on taps).
- **Controller diagram in the menu:** drawn with vector shapes via `ImDrawList` (not PNG assets).
- **Full setup package installation:** not yet run end-to-end on this build (packaging verified the bundled Python, LLVM, and binaries built `totk.exe`, passed `--selftest`, `--probe-kernel`, and `--probe-nvn-tex`, and ran the game for 45 s with exit code `0` detecting a Bluetooth DualSense).
- Unchanged gaps carried over from `0.6.0-rc2`: see [`totk-0.6.0-rc2-renhdrum-0.9.0-changes.md`](totk-0.6.0-rc2-renhdrum-0.9.0-changes.md#still-unverified--known-gaps).

### Automated checks that passed

- Upstream test suite: `66` tests (`run_all.py`) with no new failures compared to unmodified `v0.6.0-rc4`.
- RenHDrum / TotK checks: `totk_touch_check`, `totk_fx_check`, `audio_cat_check`, `totk_trigger_check`, `fx_bridge_check`, `pad_remap_test`, `pad_touch_zone_test`, `trigger_strength_check`, `settings_doc_check`, `totk.exe --selftest`.
- Menu layout check against the locked shared **HDrumble** specification.

---

## 4. How to turn each feature off

| Feature | How to turn off |
|---|---|
| All RenHDrum features | Turn **Vibration** off at the top of **HDrumble**, or remove `renhdrum.dll` beside `totk.exe` |
| DualSense sound-shaped haptics, speaker, and triggers | Turn **HD Haptics+** off (does not disable Xbox or Flydigi triggers) |
| Non-DualSense moment effects | Turn **Game moments** off |
| Trigger feedback (DualSense, Xbox, Flydigi) | Set **Trigger strength** to `Off` (`0`) |
| Item-driven triggers (keep vibration-only) | Set **Advanced > Triggers follow** to `Vibration only` |
| Controller speaker (including cutscenes) | Set **Controller speaker** to `Off`, or set **Speaker volume** to `0` |
| PlayStation touchpad map / inventory zones | Turn off the touchpad row in **Controls** (or unset `TOTK_TOUCHPAD_ZONES`) |
