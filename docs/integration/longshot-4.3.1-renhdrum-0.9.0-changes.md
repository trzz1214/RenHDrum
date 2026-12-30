# Longshot `4.3.1` + RenHDrum `0.9.0`: Changes Against Upstream

This page documents my packaged build **Longshot `4.3.1` - RenHDrum `0.9.0`** on top of upstream Longshot `v4.3.1` (`d5018a967`): 84 commits through `911169a51`. It was packaged on 30 December 2026 for the [download page](https://ryuhdr.threedola.workers.dev/download.html#dl-longshot). The developer reference diff currently committed in this repository ([`integrations/recomp-c/reference/longshot-reference.patch`](../../integrations/recomp-c/reference/longshot-reference.patch)) covers `d5018a967..911169a51`.

| | |
|---|---|
| Upstream base | Longshot `v4.3.1` (`d5018a967`) |
| Packaged build commit | `911169a51` (84 commits above `d5018a967`) |
| Previous build of mine | `cc0187486` (`4.3.1` + RenHDrum `0.9.0`, earlier menu) |
| Core | RenHDrum `0.9.0` (`d3c2377`, `RENHDRUM_VERSION` `0x000900`), compiled in from `third_party/renhdrum` |
| Extra runtime file | `SDL3.dll` `3.5.2` beside `Longshot.exe` (GameInput v4 for Xbox trigger motors) |
| Package | `Longshot-4.3.1-RenHDrum-0.9.0-build2-win64` (ZIP), `260.3 MB`, SHA-256 `288aacee15e6d5d2d183166a7bfb1bdc415e7fdaa35cf4072076fb89e52309df` |
| Date | 30 December 2026 |
| Credits | Longshot (GPL-3.0-or-later); RenHDrum core (MIT OR Apache-2.0) |

> **Standardized HDrumble menu:** This build uses the locked shared **HDrumble** menu (`Trigger strength`, `Controller speaker` with cutscene taps, `Triggers follow`, and `Trigger sensitivity`), matching [Brontide-NS2 `1.8.0`](brontide-ns2-1.8.0-changes.md) and [`totk-pc-recomp` `0.6.0-rc4`](totk-0.6.0-rc4-renhdrum-0.9.0-changes.md). See [ui-guidelines.md](ui-guidelines.md) for the full layout.

---

## 1. Original `4.3.1` vs. this build

Upstream Longshot `4.3.1` ships RenHDrum `0.8.0`. This build upgrades the embedded core to `0.9.0` and adds sound-shaped DualSense haptics, speaker routing, per-item triggers, and newer controller paths.

| Original `4.3.1` | This build (`911169a51`) | Why | Main files |
|---|---|---|---|
| Ships RenHDrum `0.8.0` | Upgrades embedded core to RenHDrum `0.9.0` | Adds sound-shaped haptics, Switch 2 Pro / Joy-Con 2 / Flydigi / trackpad tone modules, speaker route `0x38`, and diagnostics | `third_party/renhdrum/` |
| Plays only the game's own vibration through RenHDrum | Adds **Game moments** (synthesized effects) and sound-shaped DualSense haptics (`host/pad_touch.h`, `host/touch_trigger.h`) | The original game sends no rumble for many moments; DualSense takes texture directly from the game's own sounds | `game/crates/game-core/src/fx.rs`, `game/crates/longshot-game/src/fx.rs`, `host/rumble_renhdrum.c` |
| DualSense adaptive triggers follow the item in hand (from the earlier reference patch) | Adds a trigger-strength slider, force per item, a knock on shield block or hit, and sound-shaped trigger override | Full force on every item was tiring; knocks make blocks and hits clearer | `game/crates/game-core/src/triggers.rs`, `host/touch_trigger.h`, `host/rumble_renhdrum.c` |
| Xbox One / Series trigger motors carry only translated vibration | Adds a short push from hits while a trigger is held, an L2 kick on shield block, and item-driven R2 kicks; ships `SDL3.dll` `3.5.2` beside `Longshot.exe` | Same idea as DualSense; SDL `3.4.20` used XInput and dropped all Xbox trigger motor writes | `host/rumble_renhdrum.c` (`renhdrum_tri_trigger_update_xbox`), `host/pad_sdl.c` |
| DualShock 4 and Xbox 360 have no dedicated path | Dedicated two-motor RenHDrum path (`VIB_RH_TWO`) | Trigger detail is folded into the two body motors | `host/vibration.h`, `host/pad_sdl.c` |
| Switch 2 Pro, Joy-Con 2, Flydigi Apex 5, Steam Controller (2026) not wired | Wired as **Experimental** options (Switch 2 Pro defaults Off) | Lets owners test newer hardware paths and send feedback | `builder/crates/build-core/src/flydigi.rs`, `switch2.rs`, `switch2/joycon.rs`, `host/rumble_renhdrum.c` |
| No power reset when opening a DualSense | Clears leftover motor power reduction on open | Another program may have left DualSense power reduced | `host/rumble_renhdrum.c` |
| Up to four late Bluetooth slots caught up | Missed Bluetooth slots are dropped | Avoids a rumble burst after a stall | `host/rumble_renhdrum.c` |
| Controller speaker at 100% by default, taps only | Route `0x38` (louder), default **Game sounds** at 50% volume, 10 ms framing, Bluetooth speaker support when level > 0, and Opus cutscene stream detection | Matches the louder route; lets players hear the same game sounds that shape DualSense rumble | `game/mods/audio/mod.toml`, `game/mods/controller-speaker/`, `host/pad_speaker.c`, `host/pad_feel.h`, `host/audio_source.c` |
| No sound-name logging | `HOS_AUDIO_NAMES=1` (or `=2` with timestamps), off by default | Used to match game sound names with rumble events | `host/audio_source.c`, `host/nn_audio.c` |
| Separate rumble controls | One **HDrumble** page under Controls with a controller diagram | Groups all rumble, trigger, and speaker switches in one place | `game/mods/controls/mod.toml`, `game/mods/menu/` |

### Menu rows in this packaged build

The **HDrumble** page under **Controls** follows the locked shared layout (only showing rows that apply to the connected controller):
- `Vibration` (turning it off hides every row below it)
- `Vibration strength`
- `Game moments` (non-DualSense controllers; on DualSense it follows `HD Haptics+`)
- `HD Haptics+` (DualSense only; gates DualSense trigger and speaker rows only, not Xbox or Flydigi triggers)
- `Trigger strength` (`0–125 %` in `25 %` steps, default `100 %`, `0` = `Off`)
- `Controller speaker` (`Off` / `Game sounds` / `HD Haptics taps`, default `Game sounds`; help text adds `"Cutscenes always use HD Haptics taps."`, and `Off` mutes cutscenes too)
- `Speaker volume` (default `50 %`; existing saved values are preserved)
- `Test vibration` (hold L2 or R2 to feel the triggers too)
- `Advanced`:
  - `Triggers follow` (`Item in hand` / `Vibration only`, default `Item in hand`)
  - `Trigger sensitivity` (`Low` / `Normal` / `High`, default `Normal`)
  - `Lift weak rumble`
  - `Reset to recommended`
  - Host-specific rows: `Switch Pro detailed rumble` (default On), `Switch 2 Pro HD Rumble` (default Off), Xbox options, Steam trackpads, headphone options.

Legacy keys (`dualsense_triggers_off`, `dualsense_trigger_strength`, `flydigi_triggers`) are kept hidden so older saved profiles migrate once into `trigger_strength` and `dualsense_hd_triggers` without deleting old keys.

### Changes since `cc0187486` (`cc0187486..911169a51`)

- `f6fdf90ad`: switched the DualSense speaker to **HD Haptics taps** during cutscenes (`host/pad_cutscene.h`, driven by `pad_stream` and `hos_codec_recent()` in `host/nn_audio.c`; switches to taps immediately, waits `500 ms` after the cutscene ends and returns once vibration is silent or after `1500 ms` at the latest). Removed `Stream_Opus` from game-audio speaker routing while keeping the cutscene mix on the TV.
- `ed6972dc3`: restored the tap gain path in `usb_speaker_sync` (`gain = -1` when playing taps instead of game-sound gain), kept `hos_pad_speaker_tv_delay` independent of cutscenes so TV timing does not jump, registered `cutscene` in `host/tests/pads/tests.cmake`, made late-started mods receive `spawned` for actors already present (`a_mod_started_later_hears_the_actors_already_there`), and embedded `assets/longshot-desktop.ico` into `longshot-builder.exe`.
- `b38dd05d3`: updated vendored `third_party/renhdrum` to `0.9.0` (`d3c2377`), added unified `trigger_strength` / `trigger_sensitivity` scaled in one place, enforced the firm trigger force set (`set_force_set(1)`), updated **HDrumble** to the standardized layout across 13 languages, highlighted the right diagram part for the new rows, and added one-time migration from legacy trigger keys plus `host/tests/rumble/trigger_strength.c`.
- `042a7b17a`: updated the pinned upstream RenHDrum commit check in `tests/repo/tests/renhdrum.rs` to `d3c2377`.
- `911169a51`: added `rh_aim_aware(follow, dualsense, ds_hd)` in `host/rumble_renhdrum.h` and `host/pad_sdl.c` so turning **HD Haptics+** off only gates DualSense triggers and keeps Xbox game-aware trigger impulses working.

DualSense rumble takes texture from the game's own sounds, and those same sounds play on the controller speaker during play. During cutscenes, the speaker switches to synthesized HD Haptics taps (including the deeper body rumble for heavy hits), or stays silent if the speaker is set to `Off`.

---

## 2. Which path each controller takes (`Vibration: Auto`)

Experimental paths have not yet been verified on physical hardware in this build. If you try one, please share a report through the [controller test form](https://github.com/trzz1214/RenHDrum/issues/new?template=controller-test.yml).

| Controller | Path | HD Haptics+ | Status on this build |
|---|---|---|---|
| DualSense, Bluetooth | RenHDrum (report `0x36` + Opus speaker) | Yes | Menu and cutscene speaker tried by hand on a test build one commit earlier (`042a7b17a`); trigger strength has not yet been tried on this build |
| DualSense, cable | RenHDrum (USB 4-ch audio + triggers + speaker) | Yes | Not yet tried on this build (earlier `cc0187486` test builds worked) |
| Switch Pro Controller | RenHDrum | Yes | Not yet tried on this build |
| Xbox One | RenHDrum, four motors (requires bundled `SDL3.dll` `3.5.2`) | Yes | Not yet tried on this build (game-aware trigger impulse fix in `911169a51` verified by unit test only; `SDL3.dll` `3.5.2` triggers confirmed on an earlier build on 26 Dec 2026) |
| Xbox Series | RenHDrum, four motors (requires bundled `SDL3.dll` `3.5.2`) | Yes | Experimental (feedback welcome) |
| Xbox 360 | RenHDrum, two motors | Yes | Experimental (feedback welcome) |
| DualShock 4 | RenHDrum, two motors | Yes | Experimental (feedback welcome) |
| Joy-Con | RenHDrum | Yes | Experimental (feedback welcome) |
| Switch 2 Pro Controller | RenHDrum (default **Off** in HDrumble) | Only when enabled | Experimental (feedback welcome) |
| Joy-Con 2 (Bluetooth) | RenHDrum, host BLE link | Yes | Experimental (feedback welcome) |
| Flydigi Apex 5 (cable or 2.4 GHz receiver) | RenHDrum, vendor HID triggers + grips | Yes | Experimental (feedback welcome) |
| Steam Controller (2026) | RenHDrum trackpad tones / grips | Yes | Experimental (feedback welcome) |
| **Steam Deck (built-in)** | **Original `VIB_DECK` path** | **No** | Same path as upstream `4.3.1`; see below |

### Xbox One / Series triggers are not the DualSense path

- Xbox trigger motors run through their own path (`VIB_RH_XBOX` in `host/rumble_renhdrum.c`), sharing only the timing rule of when to kick (`renhdrum_tri_trigger_update_xbox`).
- The L2 kick on a shield block is Longshot's own signal (`cb17b30af`).
- Separate HD Haptics+ trigger pulses and holds remain DualSense-only, and Xbox triggers can only vibrate (no physical resistance or bow tension).

---

## Steam Deck

There is **no difference** in the Steam Deck path compared with upstream Longshot `4.3.1`:

- A Steam Deck's built-in controls still go through the original `VIB_DECK` path and play the game's own vibration on the actuators behind the trackpads.
- RenHDrum is **not** used for the Deck's built-in controls, so **HD Haptics+** does nothing there.
- An external controller connected to a Steam Deck follows its own row in the table above.
- The RenHDrum `0.9.0` core does include a separate **Experimental** Steam Deck trackpad-tone path ([steam-deck.md](steam-deck.md)), but this Longshot `4.3.1` build does not use it.

---

## 3. Problems met and how they were solved

| Problem | Cause | Fix / outcome |
|---|---|---|
| Xbox L2 silent on shield block | The block knock was initially read only by the DualSense path | `cb17b30af`: Xbox reads the knock while L2 is held |
| Xbox triggers still silent after that fix | The builder opened pads with SDL `3.4.20`, which chose XInput and silently dropped all trigger motor writes | Shipped `SDL3.dll` `3.5.2` beside `Longshot.exe` (GameInput v4). The game process keeps its own `3.4.20`. Confirmed on Xbox One |
| Putting a bomb away triggered a fake explosion | The game hides the bomb and keeps it; its last state (`Free`) matches an explosion, and it can be up to `1.74 m` away | Decided 26 Dec 2026: removed the synthesized bomb blast (`c326e59f6`). The game's own bomb rumble plays instead |
| Din's Fire trigger nearly silent on DualSense | Force was halved, rounding down to the lowest step (`1/8`) | `c326e59f6`: restored full force (`2/8` peak, `1/8` faint) |
| Growing rumble after leaving the debug menu | Changing Link's age in the debug menu triggered the sword-pull effect on exit | `cb17b30af`: age and door state are read afresh after leaving the menu |
| `game_core::actors::with_list` missing in `4.3.1` | Upstream API change | Updated `actors.rs` to use `count` / `at` / `find` |
| 5 integration tests failed after merging `4.3.1` | New setting keys, untranslated texts, and one wiring rule | `cfe2070d8` |
| Wading sound-shaped haptics firing too often | Unthrottled repeated water entry / wading cues | `1b7fe4f46`, `cc0187486`: rate-limited wading haptics, enabled by default |
| Game executable refuses to launch standalone | Must be started through `Longshot.exe` | Launch with `Longshot.exe game <exe>` |

### Known issues

- Trigger strength, USB cable playback, and Xbox game-aware trigger impulses have not yet been tried by hand on `911169a51`.
- Longshot Launcher does not copy the bundled `SDL3.dll` `3.5.2` automatically; keep it beside `Longshot.exe` for Xbox trigger motors to work.
- One earlier test note mentioned DualSense rumble feeling slightly lighter than `4.1.0`; no code cause was found and it remains under observation.

---

## 4. How to turn each feature off

| Feature | How to turn off |
|---|---|
| All RenHDrum rumble | Set **Vibration** off under **Controls > HDrumble**, or set `HOS_RUMBLE_BACKEND=motors` |
| Synthesized moment effects (non-DualSense) | Turn **Game moments** off |
| DualSense sound-shaped haptics / triggers / speaker | Turn **HD Haptics+** off (does not disable Xbox or Flydigi triggers) |
| Trigger feedback (DualSense, Xbox, Flydigi) | Set **Trigger strength** to `Off` (`0`) |
| Item-driven triggers (keep vibration-only) | Set **Advanced > Triggers follow** to `Vibration only` |
| Switch 2 Pro HD Rumble | Leave **Switch 2 Pro HD Rumble** off (default) |
| Controller speaker (including cutscenes) | Set **Controller speaker** to `Off`, or drag **Speaker volume** to `0` |
| Switch Pro detailed Bluetooth framing | Turn **Switch Pro detailed rumble** off |
| Sound-name diagnostic log | Leave `HOS_AUDIO_NAMES` unset (default off) |
