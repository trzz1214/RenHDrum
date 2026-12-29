# Brontide-NS2 `1.7.0` Changes for RenHDrum 0.8.0

> Applies to Brontide-NS2 `1.7.0` and RenHDrum `0.8.0`, kept as history.

This page lists what changed in my Brontide-NS2 `1.7.0` build on top of the previous build (base commit `c5065b076d`, three commits). Everything is broken down by feature so the Lichii developers, or anyone integrating RenHDrum into a Switch emulator, can take what fits and skip the rest. I am not opening a pull request for these, and I am happy to answer any questions.

| | |
|---|---|
| Build | Brontide-NS2 `1.7.0` |
| Core | RenHDrum `0.8.0`, `renhdrum.dll` SHA-256 `cbacf4eae2527bda6835b155c5d03da519723dfef4aa0b61d61ac796645c7338` |
| Header | `externals/renhdrum/renhdrum.h`, `RENHDRUM_VERSION` `0x000800` |
| Tested by hand | Switch Pro Controller, DualSense (USB, Bluetooth, speaker), Xbox One S (trigger kicks), the strength bar, running without the DLL |

Get the build from the [website download section](https://ryuhdr.threedola.workers.dev/#download).

---

## 1. Lichii's own rumble is locked off while RenHDrum drives the pad

- **Commit:** `25ff13a3ad`
- **What it does:** When RenHDrum drives a controller, only RenHDrum rumbles it. When it does not (DLL missing, HD Rumble off, controller not supported), the pad gets ordinary SDL rumble. Lichii's **Trigger rumble** and **Frequency-aware rumble** settings no longer have a way to turn on.
- **Why:** One rule: when RenHDrum drives the pad only RenHDrum rumbles it, so two rumble paths never stack on the same controller.
- **Main files:**
  - `src/input_common/drivers/sdl_driver.cpp`: `SDLDriver::SetVibration` tries RenHDrum first (`pad->Vibrate`) and returns when the core takes the call; the fallback is Lichii's DualSense haptics, then `RumblePlay`. `RumblePlay` always uses `MapRumbleByBand`; `TriggerRumblePlay` and the two members only it used are removed.
  - `src/lichii/configuration/configure_vibration.cpp`: hides `checkBoxFrequencyRumble`, `checkBoxTriggerRumble`, `spinTriggerRumble`, and forces `rumble_frequency_mapping` to false.
- **Left alone:** Lichii's DualSense haptics (still the fallback when the DLL is missing), the settings declaration in `settings.h` (so merging upstream causes fewer conflicts; old values in the ini no longer do anything), and the RenHDrum Xbox trigger row.
- **How to turn off:** Not needed; it only changes who rumbles when RenHDrum is not driving the pad. To undo, revert the commit.
- **Recommendation & dependencies:** **Recommended** for any host that adds RenHDrum next to another rumble path. No core requirement.

## 2. One "Rumble strength" bar and a Default button

- **Commit:** `7ab5683a38`
- **What it does:** The four separate strength rows (`gain`, `dualsense_volume`, `xbox_strength`, `ds4_strength`) are replaced by one **Rumble strength** bar at the top of the RenHDrum dialog, shared by every game. Range `25–150 %` in steps of `5`, default `100`, plus a **Default** button. At `100 %` each of the four core keys is at the level recommended for its controller; moving the bar scales all four together, clamped to each key's own range. The DualSense speaker volume bar is not part of it.
- **Why:** One number is easier to reason about than four, and `100 %` is the tuned level. `25` is the core's floor for `gain`. Above `100` there is little room: `gain` multiplies the amplitude before it is clamped at `1.0`, so a high value flattens the rhythm (the rumble gets wrong, not stronger); `dualsense_volume` tops out at `100`.
- **How it works (host side, no new core API):**
  - The host stores one key, `host_strength`, next to the other RenHDrum values (the `[RenHDrum]` section of `qt-config.ini`). The core ignores keys it does not know.
  - Each time the store is rebuilt, the host sets the four core keys to `suggested × host_strength / 100`, clamped to the core range. Changing the value bumps the settings version, so the pad rebuilds its store.
  - The shared dialog (`RenHDrumQt::Host`) takes `hidden_keys` (hides the four old rows), `top_row` (a function that builds the bar, the `%` box and the Default button) and its `load` returns false for the four hidden keys, so "Recommended" does not go out of sync with an old stored value.

```cpp
host.hidden_keys = {"gain", "dualsense_volume", "xbox_strength", "ds4_strength"};
host.top_row = MakeStrengthRow;
```

| Core key | Suggested level (at `100 %`) | Core range |
|---|---|---|
| `gain` | 100 | 25–1000 |
| `dualsense_volume` | 100 | 10–100 |
| `xbox_strength` | 100 | 0–1000 |
| `ds4_strength` | 100 | 0–200 |

- **Main files:** `src/input_common/drivers/renhdrum_pad.cpp` (`SyncStore`, the `suggested[]` table), `src/lichii/configuration/configure_hd_rumble.cpp` (`MakeStrengthRow`), `src/lichii/configuration/renhdrum_settings_dialog.{h,cpp}` (`hidden_keys`, `top_row`, `RowHidden`).
- **How to turn off:** Set the bar to `100 %` (Default).
- **Recommendation & dependencies:** **Optional** (a settings choice, not a core need). Works with any core that has the four keys.

## 3. Header and library for RenHDrum 0.8.0

- **Commit:** `edde0fe42f`
- **What it does:** `RENHDRUM_VERSION` goes from `0x000702` to `0x000800` in `externals/renhdrum/renhdrum.h`, and the build ships the `0.8.0` library (SHA-256 above).
- **Why:** The ABI check (`RENHDRUM_ABI_COMPATIBLE`) wants a header that matches the library. `0.8.0` only adds to the API.
- **Recommendation & dependencies:** **Recommended** to pick up the 0.8.0 core (new Switch Pro Controller curve for Switch 2 games, among other things). See the [CHANGELOG](../../CHANGELOG.md).

---

## How the rumble call flows now

1. The game calls `SetVibration`.
2. The host tries `RenHDrumPad::Vibrate`. If the core takes the call, that is the end of it.
3. Otherwise (no DLL, HD Rumble off, controller not supported) the fallback is SDL rumble: Lichii's DualSense haptics if present, then plain rumble.

## Related pages

- Integration overview: [README](README.md) · [SDL3 host guide](sdl3-host.md) · [Settings UI guidelines](ui-guidelines.md) · [C ABI Reference](c-abi-reference.md)
- Xbox and two-motor pads: [xbox.md](xbox.md)
