# `totk-pc-recomp` `0.5.1-rh070` Changes for RenHDrum 0.7.0 (HD Haptics+)

> Applies to `totk-pc-recomp` `0.5.1-rh070` and RenHDrum `0.7.0`, kept as history.

This page lists the changes in my `totk-pc-recomp + RenHDrum` `0.5.1-rh070` build (`VERSION 0.5.1+renhdrum.3`, fork branch `renhdrum-167`, commit `41d2b5a`) on top of upstream `totk-pc-recomp` `v0.5.1` (`889da4e7`). Everything is broken down by feature so the `totk-pc-recomp` developers can take whatever fits and skip the rest. I am not opening a pull request for these, and I am happy to answer any questions.

---

## 1. RenHDrum 0.7.0 `recomp-c` bridge and HD Rumble menu

- **What it does:** Adds the shared `recomp-c` bridge (`runtime/renhdrum_recomp_bridge.{c,h}`, `runtime/renhdrum.h` `0.7.0` / `0x000700`) configured with `rh_set_switch_gen(1)` (Switch 1 bit-exact vibration amplitudes), wires guest vibration and per-pad claim hooks in `runtime/ov_input.c` and `runtime/input.c`, calls `rh_shutdown()` before exit (`runtime/input.c`, `runtime/svc.c`), and exposes the active-controller **HD Rumble** settings (including merged DualSense **Rumble type**: `Standard` / `HD Haptics` / `HD Haptics+`, **Game-aware triggers**, and **Controller speaker** game sounds) in `runtime/ui/menu.cpp`.
- **Why:** Gives Switch Pro, DualSense (USB & Bluetooth), Xbox One/Series, and experimental Steam/Switch 2 Pro controllers full HD Rumble with clean exit release and zero extra runtime dependencies beyond `renhdrum.dll` next to `totk.exe`.
- **Main files:** `runtime/renhdrum.h`, `runtime/renhdrum_recomp_bridge.{c,h}`, `runtime/ov_input.c`, `runtime/input.{c,h}`, `runtime/svc.c`, `runtime/boot.c`, `runtime/cfg.c`, `runtime/ui/menu.cpp`, `runtime/ui/option_rows.{h,cpp}`, `runtime/ui_text.{h,c}`, `totk.ini.example`.
- **How to turn off:** Toggle **HD Rumble** off in the in-game Controls menu, or remove `renhdrum.dll` (the bridge falls back to SDL standard rumble silently).
- **Tested on:** DualSense (USB & Bluetooth) and Switch Pro Controller on Windows 11 (`renhdrum: on`, clean exit).
- **Recommendation & dependencies:** **Recommended** for the `recomp-c` bridge and clean `rh_shutdown()` path; **Optional** for the full dynamic menu page. Requires `renhdrum.dll` `0.7.0` or newer.

## 2. Context-aware DualSense adaptive triggers (`TriggerDirector`)

- **What it does:** `runtime/totk_trigger.{c,h}` translates Link's live action verbs (read alongside `runtime/mouse_direct.c`) into RenHDrum's generic `TriggerDirector` items and intents, without adding any game-specific knobs:
  - **Bow draw:** `RENHDRUM_ITEM_BOW` + analog R2 pull depth.
  - **Shield block impact:** one-shot `RENHDRUM_INTENT_KNOCK` (50 ms feedback pulse) on rising-edge impact verbs (`{160, 151, 162}`).
  - **Zonai shield devices:** raise-shield verb combined with audio-thread timestamps (`g_rh_flame_ns`, `g_rh_cannon_charge_ns`, `g_rh_cannon_launch_ns`) drives light `RENHDRUM_INTENT_ENGINE` for the flamethrower and a short single-shot `RENHDRUM_INTENT_KNOCK` (with cooldown) for the cannon shot.
  - **Menus, map, and dialogue:** sends `RENHDRUM_INTENT_MENU` so both triggers release immediately and stay soft outside gameplay.
- **Why:** Keeps all trigger resistance curves, anti-chatter holds, and Tier 1/Tier 2 arbitration inside `renhdrum.dll` while the game only reports player actions.
- **Main files:** `runtime/totk_trigger.{c,h}`, `runtime/mouse_direct.c`, `runtime/input.{c,h}`, `runtime/audren.{c,h}`, `tests/totk_trigger_check.py`.
- **How to turn off:** Toggle **Game-aware triggers** (`dualsense_hd_triggers`) off in the HD Rumble menu, or select `Standard` / `HD Haptics` under **Rumble type**.
- **Tested on:** DualSense over USB and Bluetooth on Windows 11 across bow aiming, shield blocks, Zonai cannon/flamethrower shields, menus, and dialogue, plus `tests/totk_trigger_check.py`.
- **Recommendation & dependencies:** **Optional** (game-specific layer). Requires `renhdrum.dll` `0.7.0+` (`renhdrum_trigger_director_*` and `RENHDRUM_INTENT_KNOCK`).

## 3. Controller speaker game sounds and BARS / ADPCM classification

- **What it does:**
  - `runtime/totk_sound_rules.h` maps TotK `BARS` asset prefixes onto RenHDrum's generic sound classes (`WEAPON`, `HIT`, `PICKUP`, `UI`, `DEVICE` for Ultrahand / Fuse / Recall / Ascend / Autobuild, and `ALERT` for low Zonai battery), while carving out continuous elemental weapon loops (`Weapon_Chemical_=NONE`) and leaving BGM, ambient beds, explosions, and dialogue on the main speakers.
  - Because TotK audio voices copy ADPCM coefficients away from the original `BWAV` header at playback time, `runtime/audio_cat.{c,h}` classifies each `BARS` entry once when `runtime/ov_zstd.c` decompresses an archive, recording the sound class by ADPCM coefficient table and address range alongside the existing audio category byte.
  - `runtime/audio_mixer.c` resolves the class once per wave buffer, filters Link's own sounds away from distant NPCs (by bow pose and proximity `volume * mix >= 0.35`), queries `rh_game_audio_route()`, and pushes active voices through `rh_game_audio_push()` for both USB and Bluetooth DualSense delivery.
- **Why:** Reuses TotK's existing `BARS` decompression hook to bring game-specific sounds to the DualSense speaker over both USB and Bluetooth without per-frame archive scanning or game-specific speaker sliders.
- **Main files:** `runtime/totk_sound_rules.h`, `runtime/audio_cat.{c,h}`, `runtime/audio_mixer.c`, `runtime/ov_zstd.c`, `runtime/audren.{c,h}`, `tests/audio_cat_check.py`.
- **How to turn off:** Turn off **Game sounds on the controller** (`dualsense_game_sounds`) or customize per-class routing (`Off` / `Controller only` / `Both`) in the HD Rumble menu, or set **Rumble type** below **HD Haptics+**. Plugging headphones into the controller automatically routes `Controller only` sounds back to main/headset output.
- **Tested on:** DualSense over USB and Bluetooth on Windows 11, plus `tests/audio_cat_check.py`.
- **Recommendation & dependencies:** **Optional**. Requires `renhdrum.dll` `0.7.0+` (`renhdrum_sound_table_*` and `renhdrum_game_audio_*`).

## 4. Fork-only items (not intended for upstream)

- **Version suffix and Setup packaging:** `VERSION` (`0.5.1+renhdrum.3`), `tools/make_release.py`, `tools/build_game.py` (`--gen-o2` fallback when no PGO profile is bundled), `tools/package_build.py`, `tools/renhdrum-install.txt`, `installer/`, `docs/installer.md`, `docs/pgo.md`, `docs/settings.md`, and `THIRD_PARTY_NOTICES.md` bundle `renhdrum.dll` and its licenses into the Setup download. **Fork-only**.

---

## Getting the code and references

- **Reference patch (applies cleanly on upstream tag `v0.5.1`, commit `889da4e7`; MIT):** [`integrations/recomp-c/reference/totk-0.5.1-reference.patch`](../../integrations/recomp-c/reference/totk-0.5.1-reference.patch)
- **Full source archive:** the 0.5.1-rh070 source download on the [website download section](https://ryuhdr.threedola.workers.dev/#download)
- **Integration guides:** [`hd-haptics-plus.md`](hd-haptics-plus.md) · [`ui-guidelines.md`](ui-guidelines.md) · [`integrations/recomp-c/README.md`](../../integrations/recomp-c/README.md)
