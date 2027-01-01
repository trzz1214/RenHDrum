# `mkw-recomp`: Upgrading the RenHDrum `0.5` Bridge to `0.7.2`

> Applies to the `mkw-recomp` RenHDrum `0.5` bridge (upgrading to `0.7.2`), kept as history. For current `0.9.2` hosts, see [`UPGRADING.md`](../../UPGRADING.md). For my `mkw-recomp` `v0.1.29` build with RenHDrum `0.9.1`, see [`mkw-0.1.29-renhdrum-0.9.1-changes.md`](mkw-0.1.29-renhdrum-0.9.1-changes.md).

This page is for the [`mkw-recomp`](https://github.com/adriadam10/mkw-recomp) developers. `mkw-recomp` ships its own integration on the `0.5` bridge, which accepts `renhdrum.dll` `0.5.0` only. I am not opening a pull request: take whatever is useful, and I am happy to answer questions.

---

## 1. Why upgrade

| What you get | Since | Needs game-side work? |
|---|---|---|
| Newer `0.x` DLLs of the same major version drop in without a rebuild (`RENHDRUM_ABI_COMPATIBLE`) | `0.6.0` | No |
| Switch 2 Pro Controller HD Rumble (USB, experimental) | `0.6.0` | SDL3 side only (section 3) |
| Lighter light rumble on Pro Controller and Xbox in Switch 2 games | `0.7.1` | No |
| DualSense HD Haptics+: game-aware L2/R2 triggers (trigger director) | `0.7.0` | Yes |
| DualSense HD Haptics+: selected game sounds on the controller speaker | `0.7.0` | Yes |
| Trigger force level (`dualsense_trigger_strength`) | `0.7.2` | Only with game-aware triggers |
| Prebuilt `librenhdrum.so` (Linux `x86_64`) and `librenhdrum.dylib` (macOS `arm64`), Tier 2 | `0.7.1` | Yes, see below |

About Linux and macOS: only the core library is prebuilt for them. The shared `recomp-c` bridge is Windows-only, so those platforms need your own loader and device I/O. I do not test them on hardware (see [linux-macos.md](linux-macos.md)).

## 2. What to change

Ship the header, the DLL and the bridge from the same release, all in one update. Do not put a `0.7.2` DLL beside a build that still has the `0.5` bridge: it is rejected.

1. **Header.** Replace `renhdrum.h` with [`include/renhdrum.h`](../../include/renhdrum.h) from `0.7.2` (`RENHDRUM_VERSION` `0x000702`).
2. **DLL.** Replace the `renhdrum.dll` beside the executable with `0.7.2`. If you download it from [GitHub Releases](https://github.com/trzz1214/RenHDrum/releases), pin the `v0.7.2` tag and check it against `SHA256SUMS`.
3. **Version check.** Where your bridge compares `renhdrum_version()` against `0x0005xx`, use the header macro instead:
   ```c
   uint32_t ver = renhdrum_version(); /* through your function pointer */
   if (!RENHDRUM_ABI_COMPATIBLE(ver)) {
       /* log it, unload the DLL, claim no pads, keep the game's own rumble */
   }
   ```
   It requires the same major version and a DLL not older than the header you built with.
4. **Bridge files.** Replace your copy of the bridge with [`renhdrum_recomp_bridge.c`](../../integrations/recomp-c/bridge/renhdrum_recomp_bridge.c) and [`renhdrum_recomp_bridge.h`](../../integrations/recomp-c/bridge/renhdrum_recomp_bridge.h), then re-apply any local changes of your own. If you take the shared bridge, step 3 is already done.
   - Your host provides `hos_log`, `hos_now_ns` and `hos_sdl_init`.
   - Call `rh_set_switch_gen(2)` before `rh_load()`.
   - The hook calls are listed in [recomp-games.md, section 3](recomp-games.md#3-the-four-hook-points-of-the-recomp-c-bridge). Keep `rh_shutdown()` on every exit path.
   - The bridge does not know players. Where your bridge attaches pads, attach player 1's pad only and leave other players on the game's own rumble.
5. **Settings.** The bridge keeps `renhdrum.ini` beside the executable. Two keys to know about:

   | Key | Values in the ini | Default | Effect |
   |---|---|---|---|
   | `dualsense_trigger_strength` | `0`, `1`, `2`, `3` = 25 / 50 / 75 / 100 % | `3` | Force of game-aware trigger effects only. Timing is unchanged, and rumble-reactive triggers are not scaled. |
   | `dualsense_game_sounds_volume` | `0` to `200` (percent, menu step 10) | `100` | Volume of game sounds you push to the controller speaker. Rumble is unaffected. |

   If your menu declares its rows by key, add the new ones. Hide rows flagged `RENHDRUM_OPT_NEEDS_GAME_LAYER` until you report game state to the triggers, and rows flagged `RENHDRUM_OPT_NEEDS_GAME_AUDIO` until you push game sounds.
6. **HD Haptics+ game hooks (optional, can come later).** Triggers use `rh_trigger_item_code` / `rh_trigger_item`, `rh_trigger_pull`, `rh_trigger_ammo` and `rh_trigger_intent`. Speaker sounds use `rh_game_audio_route` and `rh_game_audio_push`. Which game events feed them is your call; see [hd-haptics-plus.md](hd-haptics-plus.md) and the [bridge README](../../integrations/recomp-c/README.md#hd-haptics-adaptive-triggers--game-sounds).

The core API changes since `0.5` are listed in the [C ABI Reference](c-abi-reference.md#upgrading-from-05-to-06).

## 3. Wire up every controller the core supports

The shared bridge handles all of these. If you keep your own bridge, please cover each one:

| Controller | Connection | Note |
|---|---|---|
| DualSense / DualSense Edge | USB and Bluetooth | |
| Nintendo Switch Pro Controller | USB and Bluetooth | Apply SDL3 patches `0001` and `0002` from [`sdl3-patches/`](../../integrations/sdl3/sdl3-patches/) if you build `SDL3.dll`. |
| Xbox One S / Series | RenHDrum and Direct modes | Trigger motors depend on the SDL driver, see [xbox.md](xbox.md). |
| Steam Controller (2026) | Experimental | Never claim the Steam Input stand-in pad. |
| Switch 2 Pro Controller | USB, experimental | Needs SDL3 patches `0001` to `0003` with libusb, or a host-managed virtual joystick; Steam must be closed. See the [bridge README](../../integrations/recomp-c/README.md#5-the-supported-controllers). |

## 4. Test checklist

- [ ] DualSense over USB: rumble, speaker and triggers work; unplug and replug.
- [ ] DualSense over Bluetooth: same, with no added input lag while driving.
- [ ] Switch Pro Controller over USB and Bluetooth.
- [ ] Xbox controller: grips and, where the driver allows, trigger motors.
- [ ] Steam Controller (2026) and Switch 2 Pro Controller, if you have them.
- [ ] Without `renhdrum.dll`: the game starts and uses its normal rumble.
- [ ] With the old `0.5.0` DLL: it is rejected and the game uses its normal rumble.
- [ ] Listen to the controller speaker in actual gameplay, against the game's own audio. The default level is a starting point; players adjust game sounds with `dualsense_game_sounds_volume`.
- [ ] Multiplayer: player 1 does not rumble twice, other players still rumble.
- [ ] Quit by every route: no stuck rumble, speaker, trigger or button.

The longer list is in [recomp-games.md, section 8](recomp-games.md#8-self-test-checklist).
