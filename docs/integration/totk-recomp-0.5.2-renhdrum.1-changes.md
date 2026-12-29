# `totk-pc-recomp` `0.5.2+renhdrum.1` Changes for RenHDrum 0.8.0

> Applies to `totk-pc-recomp` `0.5.2+renhdrum.1` and RenHDrum `0.8.0`, kept as history.

This page lists the changes in my `totk-pc-recomp + RenHDrum` build `0.5.2+renhdrum.1` (fork commit `78c09c0`) on top of upstream `totk-pc-recomp` `v0.5.2`: 27 commits, 49 files. Everything is broken down by feature so the `totk-pc-recomp` developers, or anyone integrating RenHDrum into a recompiled port, can take what fits and skip the rest. I am not opening a pull request for these, and I am happy to answer any questions. I do not publish a built game. There is a `TotK-Setup` installer that contains no game data and builds the game from the player's own game files; it is on the download page at https://ryuhdr.threedola.workers.dev/download.html#dl-totk (no direct zip link). This page and the patch are the reference for developers.

| | |
|---|---|
| Build | `totk-pc-recomp` `0.5.2+renhdrum.1`, game version 1.4.3 |
| Base | upstream `v0.5.2` |
| Patch | [`totk-0.5.2-reference.patch`](../../integrations/recomp-c/reference/totk-0.5.2-reference.patch) (`git diff v0.5.2 78c09c0`, applies cleanly to `v0.5.2`) |
| Core | RenHDrum `0.8.0`, `renhdrum.dll` SHA-256 `cbacf4eae2527bda6835b155c5d03da519723dfef4aa0b61d61ac796645c7338`, header `runtime/renhdrum.h` `RENHDRUM_VERSION` `0x000800` |
| Tested by hand | **DualSense over USB only** (bow, shield block, Zonai shields, controller speaker, the HD Rumble menu, sword hits, Recall, Ascend, horse spurs, paraglider, rain) |
| Not tried by hand | Switch Pro / Pro 2 (the strength bar scaling the effects was only checked against the real core), Xbox, DualShock 4 and Xbox 360 two-motor pads, Steam Controller |
| Checked by scripts | `fx_bridge_check` (real core), `totk_fx_check`, `totk_trigger_check`, `audio_cat_check`, `mouse_direct_check`, `settings_doc_check` |

The older `0.5.1` / RenHDrum `0.7.0` build is on [its own page](totk-hd-haptics-plus-changes.md).

---

## 1. RenHDrum 0.8.0 core and bridge

- **Commits:** `8020b4b` (header and bridge to `0.8.0`), `57f703e` (effects), `4f3c40e` (two-motor pads), `f4dcbfd` (strength bar scales effects on Pro / Pro 2).
- **What it does:** `runtime/renhdrum.h` `0x000800` and `runtime/renhdrum_recomp_bridge.{c,h}`.
  - **Effects:** each controller gets its own effect block; effects are mixed with the game's rumble every 5 ms. Off, the old path is unchanged.
  - **Pro / Pro 2:** the bridge mixes effects with the raw game sample and applies the core's curve and strength afterwards (`rh_fx_game_raw`), so one strength bar scales both.
  - **Two-motor pads:** Xbox 360, Xbox pads without trigger motors and DualShock 4 use `renhdrum_xbox_rumble_create_motors` (needs a core that has it).
- **Why:** Gives every supported controller the same rumble and the new effects layer without touching the game's own rumble code.
- **Main files:** `runtime/renhdrum.h`, `runtime/renhdrum_recomp_bridge.{c,h}`, `tests/fx_bridge_check.py`.
- **How to turn off:** **Effects** off in the HD Rumble menu (the old rumble path is untouched), or remove `renhdrum.dll`.
- **Recommendation & dependencies:** **Recommended.** The shared bridge in this repository (`integrations/recomp-c/bridge`) already carries the Pro / Pro 2 strength fix from this build.

## 2. TotK effects (`runtime/totk_fx.{c,h}`, game 1.4.3 only)

- **Commits:** `a0336fc` (effects layer), `2624407`, `e9dfa82`, `01476fd` (trimmed after hand tests), `9bcea7e`, `3cda918`, `78c09c0` (rain).
- **What it does:** short effects, mostly keyed on the game's sound names:

| Effect | Signal | Rumble |
|---|---|---|
| Sword hit on an enemy | near `Hit_Enemy_` sound (level 0.35 or more), only when the game does not rumble by itself | `HIT_DEALT` 0.30 |
| Recall | `Modoreco_Start` sound | `SHIMMER` 0.15 |
| Ascend | `Toreroof_Start_00` / `Toreroof_Green_Start_00` sound | `SWEEP` 0.30 |
| Horse spurs | `Pl_HorseSpurs` sound | 3 `TAP` 0.35, left / right / left |
| Zonai battery low | `SpObj_BatteryLow` sound | `DOUBLE_TAP` 0.15 |
| Paraglider opens | `ActionVerb` 94 (`ParasailGlide`), rising edge | `THUD` 0.15, then `TAP` 0.07 after 110 ms |
| Rain | weather read from game memory (`input_weather`, `runtime/mouse_direct.c`) | 15 s after rain starts, one 3 s burst of tiny `TAP` drops (light rain 40-110 ms apart, heavy 30-80 ms); light rain turning heavy adds one more burst |

- **Left out on purpose:** Ultrahand grab / bond, Fuse bond, landing, healing, pickup fanfare (tried and dropped after hand tests), and puddles / shallow water (no usable signal).
- **Limits:** rain can still rumble while Link stands under a roof (no shelter flag); no rumble in caves (`CaveRain`) or snow.
- **Why:** Sparse accents on moments the player feels, not rumble on everything. The rain is a short burst so it does not tire the hands.
- **Main files:** `runtime/totk_fx.{c,h}`, `runtime/totk_sound_rules.h`, `runtime/audio_cat.{c,h}`, `runtime/audio_mixer.c`, `runtime/audren.{c,h}`, `runtime/mouse_direct.c`, `tests/totk_fx_check.py`, `tests/audio_cat_check.py`.
- **How to turn off:** **Effects** in the HD Rumble menu (`TOTK_HD_EFFECTS`, on by default).
- **Recommendation & dependencies:** **Optional** (game-specific layer). Needs the core `renhdrum_fx_*` calls from `0.8.0`.
- **Where the numbers come from:** the verb ids and the weather address are taken from public research (`daniel-madrid-07/weeping-of-the-empire`, `igawa6/eden-duo-companions`); only the numbers were used, the code is my own.

## 3. Controller speaker and HD Rumble menu

- **Commits:** `eb3fd58` (game sounds row), `1013fa5` and `a0336fc` (menu).
- **What it does:** a **Play game sounds on** row (controller and speakers, or controller only), and the shield raise / lower sounds go to the controller when Link guards. The HD Rumble menu is rebuilt around the connected DualSense: Rumble type, Vibration strength, an HD Haptics+ section (situation triggers, speaker, **Reset to recommended**), and an **Effects** row for every controller.
- **Main files:** `runtime/ui/menu.cpp`, `runtime/ui/option_rows.{h,cpp}`, `runtime/ui_text.{h,c}`, `runtime/audio_mixer.c`, `runtime/input.{c,h}`, `runtime/cfg.c`, `totk.ini.example`, `docs/settings.md`.
- **How to turn off:** pick `Standard` or `HD Haptics` under **Rumble type**, or set **Play game sounds on** to the game's own output.
- **Recommendation & dependencies:** **Optional** (UI and speaker routing). Needs DualSense for the speaker part.

## 4. Situation triggers and release files (carried over from `0.5.1`)

- `runtime/totk_trigger.{c,h}`: bow, shield block and Zonai shield trigger items for `TriggerDirector`, as described on the [previous page](totk-hd-haptics-plus-changes.md).
- `tools/build_game.py`, `tools/make_release.py`, `tools/renhdrum-install.txt`, `installer/*`: the Setup release bundles `renhdrum.dll` and builds at `-O2` when no PGO profile is present.
- **Recommendation & dependencies:** **Optional**; only needed to reproduce the same release layout.

---

## Related pages

- Integration overview: [README](README.md) · [Recomp games guide](recomp-games.md) · [C ABI Reference](c-abi-reference.md)
- HD Haptics+ and effects: [hd-haptics-plus.md](hd-haptics-plus.md)
- Shared bridge and the other reference patches: [`integrations/recomp-c`](../../integrations/recomp-c/README.md)
