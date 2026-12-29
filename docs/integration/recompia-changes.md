# `Recompia`: Adding RenHDrum

> Applies to `Recompia` and RenHDrum `0.7.2`, kept as history. For current `0.9.0` integration guidance, see [`recomp-games.md`](recomp-games.md).

This page is for the [`Recompia`](https://github.com/Dittobyte/Recompia) developers (Pokémon Pokopia, a Switch 2 game). As far as I know, `Recompia` does not use RenHDrum yet. I am not opening a pull request: take whatever is useful, and I am happy to answer questions.

---

## 1. Platforms

| `Recompia` build | Prebuilt core library (`0.7.2`) | Shared C bridge |
|---|---|---|
| Windows `x86_64` | `renhdrum.dll` (Tier 1) | Yes |
| Linux `x86_64` | `librenhdrum.so` (Tier 2, not tested by me on hardware) | No, it is Windows-only |
| Linux `arm64` | None released | No |
| Android `arm64` | **None. I have no Android library.** | No |

Download from [GitHub Releases](https://github.com/trzz1214/RenHDrum/releases) at the pinned `v0.7.2` tag and check against `SHA256SUMS`; see [linux-macos.md](linux-macos.md). Where there is no library, keep the game's own rumble.

## 2. Where to hook the game

`Recompia` is a static recompilation, so hook the place where the game calls `nn::hid` vibration. You do not need the emulator IPC layer (commands 213 / 214 / 220) described in [switch2-games.md](switch2-games.md); what carries over from that page is [Switch 2 mode](switch2-games.md#13-switch-2-rumble-mode-notification-renhdrum_set_nx2_mode) and the [per-controller `_half_` calls](switch2-games.md#2-host-driver-layer-routing-via-_half_-entry-points).

- Where your runtime receives the game's vibration values, pass each side's raw `amp_low`, `freq_low`, `amp_high`, `freq_high` before any downmix or scaling. Cover every vibration-send call the game uses, Switch 2 variants included.
- Wire `PermitVibration(bool)`, and return `1` from `IsOunceVibrationDeviceMounted` so the game sees an HD Rumble device.
- Stop on pause and on every exit path. Do not turn each value into a long fixed-duration SDL rumble.

## 3. Windows: use the shared bridge

1. Ship [`include/renhdrum.h`](../../include/renhdrum.h), `renhdrum.dll` and the two files in [`integrations/recomp-c/bridge/`](../../integrations/recomp-c/bridge/) from the same release.
2. Provide `hos_log`, `hos_now_ns` and `hos_sdl_init`. Call `rh_set_switch_gen(2)` before `rh_load()`.
3. Add the [four hooks](recomp-games.md#3-the-four-hook-points-of-the-recomp-c-bridge) and read the [integration checklist](recomp-games.md#integration-checklist).
4. The bridge does not know players: if more than one pad is connected for local play, attach player 1's pad only.
5. Settings live in `renhdrum.ini`; build the menu rows from `rh_option_*` ([ui-guidelines.md](ui-guidelines.md)).

## 4. Linux: call the core yourself

The bridge does not build on Linux. Your host needs its own library loader, device detection, device I/O, timing threads and settings storage around `librenhdrum.so`.

- Check `RENHDRUM_ABI_COMPATIBLE(renhdrum_version())`, then call `renhdrum_set_nx2_mode(2)`.
- Feed the [`_half_` calls](switch2-games.md#2-host-driver-layer-routing-via-_half_-entry-points) for each controller you support.
- Read [lesson 15](recomp-games.md#11-lessons-from-the-longshot-totk-pc-recomp-dkb-pc-recomp-and-mkw-recomp-ports) first, and add the [`udev` rules](linux-macos.md#linux-udev-rules-hidraw-access).

## 5. Controllers and HD Haptics+

Please cover [every controller the core supports](mkw-recomp-bridge-0.7-upgrade.md#3-wire-up-every-controller-the-core-supports) (that table's notes about the bridge apply to Windows only). Game-aware triggers and controller speaker sounds are optional and can come later: [hd-haptics-plus.md](hd-haptics-plus.md#6-adding-hd-haptics-to-a-new-game-checklist).

## 6. Test checklist

- [ ] DualSense over USB and Bluetooth, including unplug and replug.
- [ ] Switch Pro Controller over USB and Bluetooth; Xbox controller.
- [ ] Steam Controller (2026) and Switch 2 Pro Controller (experimental), if you have them.
- [ ] Without the library, and on Android: the game starts and keeps its own rumble.
- [ ] If you push game sounds: listen to the controller speaker in actual gameplay, against the game's own audio. Players adjust it with `dualsense_game_sounds_volume`; rumble is unaffected.
- [ ] Pause, menus and quit by every route: no stuck rumble, speaker, trigger or button.

The longer list is in [recomp-games.md, section 8](recomp-games.md#8-self-test-checklist).
