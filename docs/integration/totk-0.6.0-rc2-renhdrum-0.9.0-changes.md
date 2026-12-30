# `totk-pc-recomp` `0.6.0-rc2-renhdrum.1` Changes for RenHDrum `0.9.0`

> Superseded by [`totk-0.6.0-rc4-renhdrum-0.9.0-changes.md`](totk-0.6.0-rc4-renhdrum-0.9.0-changes.md) (30 December 2026).

This page documents my packaged build **`totk-pc-recomp` `0.6.0-rc2-renhdrum.1`** on top of upstream `totk-pc-recomp` `v0.6.0-rc2` (`58146ce9`, a preview release): 47 commits through `01970f17` (13 commits beyond my previous `0.5.2+renhdrum.1` baseline at `78c0c90`). It was published on the [download page](https://ryuhdr.threedola.workers.dev/download.html#dl-totk) on 29 December 2026 as a setup package with no game data included.

| | |
|---|---|
| Upstream base | `totk-pc-recomp` `v0.6.0-rc2` (`58146ce9`, preview) |
| Packaged build commit | `01970f17` (branch `renhdrum-266`) |
| Previous build of mine | `0.5.2+renhdrum.1` (`78c0c90`, RenHDrum `0.8.0`, [history](totk-recomp-0.5.2-renhdrum.1-changes.md)) |
| Core | RenHDrum `0.9.0` (bridge from core `c82c0f9`, `RENHDRUM_VERSION` `0x000900`), bundled `renhdrum.dll` SHA-256 `473f8262f525d491c7bddb9f283945aea711e1df20552377183e963f29c3b9fc` |
| Setup package | `TotK-Setup-0.6.0-rc2-renhdrum.1-windows`, `149.4 MB`, SHA-256 `9fc02f0c3d384e6d0426a86d32a237a4412eeeb530bdb13c0bfed92ac35539b9` |
| Game update requirement | Game update **`1.4.3`** is required for the new rumble features |
| Credits | `totk-pc-recomp` (MIT); RenHDrum core (MIT OR Apache-2.0) |

> **Note on menu labels and DLL build:** `totk-pc-recomp` `0.6.0-rc2-renhdrum.1` still uses the earlier HD Rumble menu layout rather than the standardized 29 December menu shipped in [Brontide-NS2 `1.8.0`](brontide-ns2-1.8.0-changes.md) (see [ui-guidelines.md](ui-guidelines.md)). Its bundled `renhdrum.dll` (`473f8262...`) is a `0.9.0` build compiled before the four new trigger strength/sensitivity functions were added, so its SHA-256 differs from the `v0.9.0` release DLL (replacing it with the final `v0.9.0` DLL remains ABI-compatible).

---

## 1. Original `v0.6.0-rc2` vs. this build

Compared with upstream `v0.6.0-rc2`, this build carries the RenHDrum `0.9.0` core and bridge, sound-shaped DualSense haptics, continuous rain rumble, elemental blast feedback, controller speaker routing, and PlayStation touchpad zones.

| Upstream `v0.6.0-rc2` | This build (`01970f17`) | Why | Main files |
|---|---|---|---|
| Built-in rumble only | RenHDrum `0.9.0` C bridge on the gamepad thread (`fe924dbd`) | Keeps HD Rumble updates off the main thread and brings `0.9.0` DSP and device support | `runtime/renhdrum.h`, `runtime/renhdrum_recomp_bridge.{c,h}`, `runtime/renhdrum_posix.h`, `runtime/input.c` |
| No sound-shaped DualSense haptics | New `runtime/totk_touch.{c,h}` layer driven by the game's own sound voices | Shapes DualSense haptics directly from game sounds instead of generic fixed pulses | `runtime/totk_touch.{c,h}`, `runtime/audio_cat.{c,h}`, `runtime/audio_mixer.c` |
| Speaker routing could mute TV audio or step volume | TV audio stays on for pad-routed sounds; speaker gain ramps per sample (`28baaa92`) | Prevents missing effects on TV and removes clicks when adjusting volume | `runtime/audio_mixer.c`, `runtime/audren.c` |
| Fixed "Effects" list | Renamed to **Game moments**; eight curated moments (`41424c97`) and simpler core effects for non-DualSense pads | Clearer label; keeps DualSense moment haptics coupled to **HD Haptics+** | `runtime/totk_fx.{c,h}`, `runtime/ui/tab_hd_rumble.cpp` |
| No continuous rain feel | Rain rumbles continuously from the rain voice loudness and goes quiet under a roof (`bd51e604`) | Replaces the 3-second random burst from `0.5.2` that felt broken when stopping | `runtime/totk_touch.c`, `runtime/totk_fx.c` |
| Generic blasts | Distinct envelopes for fire, ice, electric, and water blasts, ruby blast, elemental jelly, opal, and rockets scaled by measured sound loudness | Each element and projectile has a distinct feel instead of one shared pulse | `runtime/totk_touch.c`, `runtime/totk_fx.c` |
| Touchpad halves unmapped | Left half opens the map, right half opens the inventory (`TOTK_TOUCHPAD_ZONES`, default On, `5b91cd74`) | Quick access to map and inventory on PlayStation pads | `runtime/input.c`, `runtime/input_map.c` |
| Standard controls tab | Dedicated HD Rumble tab (`runtime/ui/tab_hd_rumble.cpp`) and updated setup notices (`01970f17`) | Groups rumble, speaker, and DualSense options cleanly | `runtime/ui/tab_hd_rumble.cpp`, `tools/renhdrum-install.txt`, `THIRD_PARTY_NOTICES.md` |

### What changed since `0.5.2+renhdrum.1` (`78c0c90..01970f17`)

- `fe924dbd`: merged upstream `v0.6.0-rc2` and moved HD Rumble work onto the gamepad thread.
- `ffaf6c6e`: added sound-shaped paraglider haptics and speaker gating.
- `28baaa92`: kept TV audio unmuted for pad-routed sounds and added per-sample speaker gain ramping.
- `41424c97`: added eight curated haptic moments and renamed **Effects** to **Game moments**.
- `3b66471a`: named sounds inside the largest banks and kept streamed sounds as a single start event.
- `f33bb342`: added shield block, shield surfing, slide, and blast haptics, and lowered the speaker gate threshold.
- `1de641b5`: raised shield-surfing jump and landing haptics.
- `5b91cd74`: mapped PlayStation touchpad halves to map and inventory (`TOTK_TOUCHPAD_ZONES`, default On) and added ruby blast haptics.
- `bd51e604`: drove rain haptics continuously from the rain voice, added ice and electric huge blasts, and removed experimental glide modes.
- `6e26236c`: gave fire, ice, and electric huge blasts distinct haptic envelopes and controller effects.
- `b518b9cd`: added elemental jelly, opal, and rocket haptics and tied DualSense moment haptics to **HD Haptics+**.
- `552182be`: passed DualSense haptics state from input into `totk_fx` instead of polling it inside `totk_fx_step`.
- `82deb5db`: scaled elemental, opal, and rocket haptics by the measured loudness of their sounds.
- `01970f17`: updated DualSense option text and RenHDrum `0.9.0` description in the setup package.

On **DualSense**, **HD Haptics+** turns on sound-shaped rumble, the controller speaker, and adaptive triggers together, so the **Game moments** row is hidden there. You can still lower or mute the speaker independently. Other controllers receive a simpler version through **Game moments** using core short effects.

---

## 2. Which path each controller takes

| Controller | Path | HD Haptics+ | Status on this build |
|---|---|---|---|
| DualSense, Bluetooth | RenHDrum `0.9.0` (`0x36` + speaker + triggers + sound-shaped haptics) | Yes | Tried by hand across four play sessions; final build approved over Bluetooth (rain, shelter, bombs, elemental stones, jelly, opal, rockets) |
| DualSense, cable | RenHDrum `0.9.0` (4-ch USB audio + triggers + speaker + sound-shaped haptics) | Yes | Tried on earlier test sessions; final build over cable is Experimental (feedback welcome) |
| Switch Pro Controller | RenHDrum `0.9.0` + Game moments (core short effects) | Core effects | Experimental (feedback welcome) |
| Xbox One / Xbox Series | RenHDrum `0.9.0` + Game moments | Core effects | Experimental (feedback welcome) |
| Xbox 360 / DualShock 4 | RenHDrum `0.9.0`, two motors + Game moments | Core effects | Experimental (feedback welcome) |
| Joy-Con / Switch 2 Pro / Steam Controller (2026) / Flydigi Apex 5 | RenHDrum `0.9.0` bridge paths (where supported) | Core effects | Experimental (feedback welcome) |

If you test any Experimental controller on this build (or the final build over USB cable), please send a report via the [controller test form](https://github.com/trzz1214/RenHDrum/issues/new?template=controller-test.yml).

---

## 3. Problems met and how they were solved

| Problem | Cause | Fix / outcome |
|---|---|---|
| Rain rumble felt broken when stopping | `0.5.2` used a 3-second random drop burst disconnected from the audio | Replaced with continuous rain haptics driven by the rain voice loudness, going quiet under a roof (`bd51e604`) |
| Elemental jelly force felt uneven | First pass used a single fixed force guess | Replaced with scaling derived from measured loudness of the sound (`82deb5db`) |
| Controller speaker could play without rumble | Turning **Game moments** off stopped moment rumble while leaving the speaker active | On DualSense, both follow **HD Haptics+** (`b518b9cd`); speaker level/mute stays independent |
| TV audio dropped for pad-routed sounds | Routing a voice to the controller speaker removed it from main output | Kept TV audio unmuted for pad-routed sounds and added per-sample gain ramping (`28baaa92`) |
| Experimental glide modes felt noisy | Early trials did not match the visual motion | Removed experimental glide modes (`bd51e604`) |

### Still unverified / known gaps

- Being frozen in-game has not been felt on a controller yet.
- The slide sound `SurfFast` never appeared in a log during testing, so sliding stays silent.
- The setup package installer window has not yet been checked on a separate PC.

### Automated checks that passed

- `totk_touch_check`
- `totk_fx_check`
- `audio_cat_check`
- `totk_trigger_check`
- `fx_bridge_check`
- `pad_remap_test`
- `pad_touch_zone_test`
- `totk.exe --selftest`
- Full install run from the setup package

---

## 4. How to turn each feature off

| Feature | How to turn off |
|---|---|
| DualSense sound-shaped haptics, speaker, and triggers | Turn **HD Haptics+** off in the HD Rumble tab |
| Non-DualSense moment effects | Turn **Game moments** off |
| Controller speaker only | Set **Controller speaker** off or volume to `0` |
| PlayStation touchpad map / inventory zones | Turn off the touchpad row in **Controls** (or unset `TOTK_TOUCHPAD_ZONES`) |
| All RenHDrum features | Remove `renhdrum.dll` from beside the game executable (falls back to built-in rumble) |
