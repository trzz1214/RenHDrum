# Longshot `rh3` Changes for RenHDrum 0.7.0 (HD Haptics+)

> Applies to Longshot `rh3` (`nightly-895`) and RenHDrum `0.7.0`, kept as history.

This page lists the changes in my `Longshot + RenHDrum` `rh3` build (`rh3-on-nightly-895-22d0d200`, fork branch `renhdrum-162`, integration commit `4e0b6a62a`, packaging commit `2c24bd827`) on top of upstream Longshot `nightly-895` (`22d0d200`). Everything is broken down by feature so the Longshot developers can take whatever fits and skip the rest. I am not opening a pull request for these, and I am happy to answer any questions.

For the earlier `v3.2.0-rh2` breakdown (core reliability fixes, DualSense touchpad split, light bar & low-battery mic LED, Windows USB volume pin, and experimental Switch 2 Pro USB HD Rumble 2 — all carried forward onto `nightly-895`), see [`longshot-0.6.0-changes.md`](longshot-0.6.0-changes.md).

---

## 1. RenHDrum 0.7.0 header (`0x000700`) and shared `recomp-c` bridge

- **What it does:** Updates `third_party/renhdrum/include/renhdrum.h` and `host/renhdrum.h` to `0.7.0` (`RENHDRUM_VERSION 0x000700`) and carries the shared `recomp-c` bridge (`host/renhdrum_recomp_bridge.{c,h}`, `host/rh_host.h`), checking `RENHDRUM_ABI_COMPATIBLE(ver)` at load time.
- **Why:** Exposes the `0.7.0` HD Haptics+ exports (`renhdrum_trigger_director_*`, `renhdrum_game_audio_*`, `dualsense_hd_triggers` core key) while refusing older `0.6.x` DLLs cleanly with automatic fallback to standard rumble.
- **Main files:** `third_party/renhdrum/include/renhdrum.h`, `third_party/renhdrum/PROVENANCE.md`, `host/renhdrum.h`, `host/renhdrum_recomp_bridge.{c,h}`, `host/rh_host.h`, `tests/test_renhdrum.py`.
- **How to turn off:** Toggle **HD Rumble** off in the Controls menu, or set `HOS_HD_RUMBLE=0`, `HOS_RENHDRUM=0`, or `HOS_RUMBLE_BACKEND=motors`.
- **Tested on:** Switch Pro Controller (USB & Bluetooth) and DualSense (USB & Bluetooth) on Windows 11, plus `test_renhdrum.py`.
- **Recommendation & dependencies:** **Recommended** if adopting RenHDrum `0.7.0`. Requires `renhdrum.dll` `0.7.0` or newer.

## 2. Triggers through the core Trigger Director (`RenHdcTriggerDirector`)

- **What it does:** Routes OoT adaptive trigger behavior through RenHDrum's core `TriggerDirector`. `game/oot_trigger.h` registers the `OOT_TRIG_ITEM_RULES` table (`0x03=NONE`, `0x04=BOW` slingshot, `0x05`/`0x06=AIM_TOOL` Hookshot/Longshot, `0x07=HEAVY` Megaton Hammer, `0x0A=SPELL` Din's Fire, `0x1E`/`0x2E`/`0x2F`/`0x30=BOW` bow and elemental arrows) once via `rh_trigger_item_rules()`. In `game/oot_trigger.c`, when `rh_trigger_director_ok()` is non-zero, the frame hook only pushes the selected item code (`rh_trigger_item_code`), R2 pull depth (`rh_trigger_pull`), ammo (`rh_trigger_ammo`), and pause/Ocarina quiet state (`RENHDRUM_INTENT_MENU` / `RENHDRUM_INTENT_QUIET`), while keeping the cancel-on-release button bits (`force_zr`, `force_b`, `clear_zr`). Uses the core `dualsense_hd_triggers` setting key instead of a custom host key, and falls back to `rh_trigger_preset()` if an older DLL lacks the director exports.
- **Why:** Moves anti-chatter holds, pulse priority, rumble modulation, and Tier 1/Tier 2 arbitration into `renhdrum.dll` so every game host gets consistent trigger feel without duplicating state machines.
- **Main files:** `game/oot_trigger.{c,h}`, `game/oot_menu.c`, `game/game.h`, `host/renhdrum_recomp_bridge.{c,h}`, `host/rh_host.h`, `tests/test_oot_trigger.py`.
- **How to turn off:** Toggle **Game-aware triggers** (`dualsense_hd_triggers`) off in the HD Rumble menu, or set `HOS_TRIG_PRESETS=0`.
- **Tested on:** DualSense over USB and Bluetooth on Windows 11 (`renhdrum: trigger director on`), plus `test_oot_trigger.py`.
- **Recommendation & dependencies:** **Optional** (game-specific layer). Requires `renhdrum.dll` `0.7.0+` for `renhdrum_trigger_director_*`.

## 3. Controller speaker over Bluetooth via RenHDrum

- **What it does:** Upstream Longshot (`host/pad_speaker.c`) already routes 12 OoT sound categories to the DualSense speaker over a wired USB audio endpoint. My fork leaves upstream's USB speaker path untouched and activates speaker mixing in `host/nn_audio.c` when a Bluetooth DualSense is connected and the player has at least one sound category enabled (`!spk_usb && rh_has_bt_dualsense() && hos_pad_speaker_wanted()`), pushing each mixed 240-sample 48 kHz mono `speaker_frame` to `rh_game_audio_push(1, RENHDRUM_SND_DEVICE, speaker_frame, FRAME, 1, 48000)` for Bluetooth `0x36` Opus delivery. Longshot hides the core `RENHDRUM_OPT_NEEDS_GAME_AUDIO` option rows (via `rh_option` op 4) because it already has its own **Controller speaker** menu page.
- **Why:** Brings Longshot's controller speaker audio to Bluetooth DualSense players using RenHDrum's built-in Opus `0x36` speaker pipeline without replacing Longshot's existing USB speaker mixer or duplicating menus.
- **Main files:** `host/nn_audio.c`, `host/pad_speaker.{c,h}`, `host/renhdrum_recomp_bridge.{c,h}`, `host/rh_host.h`, `gpu/vk/menu/hd_rumble.cpp`, `gpu/vk/menu/controller_speaker.cpp`, `tests/test_pad_speaker.py`.
- **How to turn off:** Disable categories in Longshot's **Controller speaker** menu, or set **Rumble type** below **HD Haptics+** (`dualsense_hd_haptics = 0`).
- **Tested on:** DualSense over USB and Bluetooth on Windows 11, plus `test_pad_speaker.py`.
- **Recommendation & dependencies:** **Optional**. Requires `renhdrum.dll` `0.7.0+` (`renhdrum_game_audio_*`); wired USB speaker audio continues to work unchanged on any DLL.

## 4. Active-controller HD Rumble menu, merged Rumble type, and `rh_release` fix

- **What it does:**
  - Groups the **HD Rumble** menu page (`gpu/vk/menu/hd_rumble.cpp`) under **Controller in use** (querying the active controller family via `rh_option` op 5 and core version string via op 6, removing hardcoded `"0.5.0"`), moving inactive controller families into a collapsible **Other controllers** section and grouping **Advanced** rows by family.
  - Replaces the separate DualSense `Haptics` / `HD Haptics+` toggles with a single **Rumble type** selector (`Standard` / `HD Haptics` / `HD Haptics+`) mapped onto the existing `dualsense_haptics` and `dualsense_hd_haptics` keys (preserving existing `renhdrum.ini` files). Hides **Strength** when `Standard` is selected, and shows **Game-aware triggers** (`dualsense_hd_triggers`) and **Game sounds on controller** (opens the **Controller speaker** page) only when `HD Haptics+` is selected.
  - Updates **Controller speaker** help text (`gpu/vk/menu/controller_speaker.cpp`) to note both USB and Bluetooth support.
  - Separates `rh_release(void *pad)` (detaches only the HD rumble engine while keeping the pad tracked in `rh_conn_pads[]`) from `rh_detach(void *pad)` (untracks the pad) and passes `int gone` to `vib_leave()` in `host/pad_sdl.c` (`bb42c3ab9`) so switching DualSense to **Standard** rumble keeps the controller card visible, reports `"Connected: DualSense (...), standard rumble"`, and re-attaches immediately when switching back without toggling master HD Rumble.
- **Why:** Keeps the menu focused on the controller in the player's hands and prevents a pad from vanishing from tracking when the player switches between Standard and HD Haptics live.
- **Main files:** `gpu/vk/menu/hd_rumble.{h,cpp}`, `gpu/vk/menu/controller_speaker.cpp`, `gpu/vk/menu_i18n.h`, `gpu/vk/vk_api.h`, `host/rx_backend.c`, `host/pad_sdl.c`, `host/renhdrum_recomp_bridge.{c,h}`, `host/rh_host.h`, `tests/test_hd_rumble_menu.py`, `tests/test_renhdrum.py`.
- **How to turn off:** Toggle **HD Rumble** off in Controls or select `Standard` under **Rumble type**.
- **Tested on:** DualSense (USB & Bluetooth) and Switch Pro Controller on Windows 11 (verified live `Standard` ↔ `HD Haptics` ↔ `HD Haptics+` switching, unplug/replug, and `Other controllers`), plus `test_hd_rumble_menu.py`, `test_menu_sections.py`, `test_menu_keys.py`, `test_menu_i18n.py`, and `test_renhdrum.py`.
- **Recommendation & dependencies:** **Recommended** for the `rh_release` / `vib_leave(gone)` tracking fix and [`ui-guidelines.md`](ui-guidelines.md) menu layout; **Optional** if keeping a custom rumble page.

## 5. Four upstream fixes cherry-picked from Nightly 920

`rh3` stays on `nightly-895` (`22d0d200`) rather than rebasing onto Nightly 920's rewritten builder, and cherry-picks four targeted fixes from upstream Nightly 920 (all already present in upstream Longshot Nightly 920+):

- `b22bfce24` — from-source builder passes `rustc` flags whole so data folders with spaces in their path build.
- `bd7bcb52c` — Vulkan workaround for NVIDIA Maxwell BC4 pass device loss (`gpu/vk/device_policy.h`).
- `0295c488c` — stereo menu / ocarina / Navi sounds play whole on the controller speaker instead of leaking the right channel to main speakers (`host/audio_source.{c,h}`).
- `50e52e471` — `scripts/renhdrum.py` and `scripts/longshot_builder.py` pass compiler flags whole when paths contain spaces.

## 6. Fork-only items (not intended for upstream)

- **Signal probe (`HOS_TRIG_PROBE=1`):** `game/oot_trigprobe.{c,h}` logs Link state and trigger-layer diagnostics when `HOS_TRIG_PROBE=1` is set. **Fork-only**.
- **Fork version display (`rh3-on-nightly-895-22d0d200`):** `gpu/vk/vk_progress.h` and `gpu/vk/vk_draw.cpp` format `rh<N>-on-<base>` in the startup banner and menu so players can distinguish fork builds from upstream Longshot. **Fork-only**.
- **Disabled self-update, disabled upstream telemetry, and fork issue URL:** `builder/crates/longshot-builder/src/{self_update.rs,after.rs}`, `builder/crates/crash/src/build_report.rs`, `builder/crates/build-assets/src/share.rs`, `assets/addresses.ini`, and `gpu/vk/pipeline_share.h` disable upstream self-updates and crash/perf reporting and point issue links to `RenHDrum/issues` so fork users never send noise to upstream servers. **Fork-only** (excluded from `longshot-reference.patch`).

---

## Getting the code and references

- **Reference patch (applies cleanly on upstream `nightly-895`, commit `22d0d200`; `game/`, `host/`, `gpu/vk/menu/`, and `third_party/renhdrum/`; GPL-3.0-or-later):** [`integrations/recomp-c/reference/longshot-reference.patch`](../../integrations/recomp-c/reference/longshot-reference.patch)
- **Full source archive:** the rh3 source download on the [website download section](https://ryuhdr.threedola.workers.dev/#download)
- **Integration guides:** [`hd-haptics-plus.md`](hd-haptics-plus.md) · [`ui-guidelines.md`](ui-guidelines.md) · [`longshot-0.6.0-changes.md`](longshot-0.6.0-changes.md)
