# Integrating RenHDrum

Start here if you are adding RenHDrum to an emulator or recompiled PC port for the first time. Everything loads at runtime from `renhdrum.dll` on Windows (`librenhdrum.so` on Linux `x86_64` and `arm64`, `librenhdrum.dylib` on macOS `arm64`, Tier 2) with [`include/renhdrum.h`](../../include/renhdrum.h) and no extra runtime dependencies.

## What I provide

| Piece | Where | Purpose |
|---|---|---|
| Core library + C header | `renhdrum.dll` / `librenhdrum.so` / `librenhdrum.dylib`, [`include/renhdrum.h`](../../include/renhdrum.h) | Single self-contained C ABI (`libopus` built in, `+crt-static` on Windows; Linux/macOS Tier 2 prebuilts in CI). |
| Drop-in C bridge | [`integrations/recomp-c/bridge/`](../../integrations/recomp-c/bridge/) | Dynamic DLL + SDL loader, worker threads, 5-pad routing, `renhdrum.ini`. |
| Host samples & patches | [`integrations/qt/`](../../integrations/qt/), [`integrations/sdl3/`](../../integrations/sdl3/sdl3-patches/), [`examples/`](../../examples/) | Qt settings widget, SDL3 Switch Pro / Pro 2 patches, C and C# samples. |
| Core settings table | `renhdrum_options()`, `RenHdcStore`, [`ui-guidelines.md`](ui-guidelines.md) | One key/label/default table so hosts do not hand-code rumble pages. |
| Reference game patches | [`integrations/recomp-c/reference/`](../../integrations/recomp-c/reference/) | Working patches for Longshot (OoT), totk-pc-recomp (`0.5.1` and `0.5.2`), and dkb-pc-recomp. |
| Reference builds (`0.8.0`) | [Brontide-NS2 1.7.0](brontide-ns2-1.7.0-changes.md), [Longshot 4.1.0](longshot-4.1.0-changes.md), [totk-pc-recomp 0.5.2](totk-recomp-0.5.2-renhdrum.1-changes.md), [SpaceAnimalsRecomp 1.3.1 (Star Fox)](starfox-spaceanimals-1.3.1-renhdrum-changes.md) | What each build changes, feature by feature, with files and commits. |

## What comes built in (you don't have to write it)

| Area | Handled inside RenHDrum |
|---|---|
| Controller families | DualSense / Edge, Switch Pro / Joy-Con, Xbox One / Series, two-motor pads (Xbox 360, DualShock 4), Steam Controller (2026, exp.), Switch 2 Pro (exp.). |
| USB & Bluetooth transports | Switch Pro 5 ms framing & BT pacing, DualSense 4-ch USB audio + Bluetooth `0x36` Opus speaker & triggers. |
| Lifecycle & safety | 1 s silence auto-stop, hot-plug & reconnect, multi-controller tracking, `renhdrum.ini` load/save. |
| Controller speaker DSP | 16-voice mixer, 48 kHz resample, 250 Hz high-pass, priority ducking, anti-spam, soft limiting, automatic headphone fallback. |
| Sound-name classifier | Zero-dependency Nintendo `BARS` / `BWAV` parser and longest-prefix `prefix=CLASS` rules (`RenHdcSoundTable`). |

## What your project builds (three levels)

| Level | Typical effort | What you wire | Guides |
|---|---|---|---|
| **1. HD Rumble** | ~1–2 hours | Two runtime hooks (pass raw guest rumble floats; skip host rumble for claimed pads) plus `rh_shutdown()` on exit. | [C++ / SDL3](sdl3-host.md) · [Recomp games](recomp-games.md) · [recomp-c bridge](../../integrations/recomp-c/README.md) · [C# host](csharp-host.md) |
| **2. Settings menu** | ~2–4 hours | Draw the active-controller card and rows from `renhdrum_options()` / `rh_option_*`, with merged DualSense **Rumble type**. | [UI guidelines](ui-guidelines.md) · [Qt sample](../../integrations/qt/) |
| **3. HD Haptics+** | ~1–2 days | Feed player state (item, trigger pull, hits) to `TriggerDirector`; route game sounds into `renhdrum_game_audio_push` with `prefix=CLASS` rules and player-sound filtering. | [HD Haptics+ guide](hd-haptics-plus.md) · [Longshot changes](longshot-hd-haptics-plus-changes.md) · [TotK changes](totk-hd-haptics-plus-changes.md) · [Longshot 4.1.0](longshot-4.1.0-changes.md) · [Star Fox changes](starfox-spaceanimals-1.3.1-renhdrum-changes.md) |

For exact function signatures and DLL compatibility rules, see the [C ABI Reference](c-abi-reference.md).

## Upgrading an existing host to 0.8.0

The full rules are in [Which DLL Works with Which Host](c-abi-reference.md#which-dll-works-with-which-host).

| Host | What to do |
|---|---|
| `fefw-recomp` (`0.6.0`) | Swap the DLL for `0.8.0`, no rebuild. |
| `dkb-pc-recomp` `v0.5.5+`, my `totk-pc-recomp` `rh070`, Brontide-NS2 and Longshot `rh5` builds | Swap the DLL for `0.8.0`, no rebuild. |
| EmblemWeave | Swap the DLL for `0.8.0` if built with `0.6+`. |
| `mkw-recomp` (`0.5` bridge) | A DLL swap is rejected. Follow the [bridge upgrade page](mkw-recomp-bridge-0.7-upgrade.md). |
| Brontide `1.4.0` (built on `0.5.0`, not through the bridge) | Keep the bundled DLL. I do not offer a drop-in swap for it. |

What `0.8.0` adds to a drop-in swap: the new Switch 2 curve for the Switch Pro Controller (small rumble is clear again) and the same API as before plus new calls. Effects, Xbox trigger kicks and two-motor pads need a host (or the shared bridge) that calls them; the Xbox and two-motor parts are in [xbox.md](xbox.md), the effects in [hd-haptics-plus.md](hd-haptics-plus.md#7-synthesized-effects-renhdrum_fx_). Reference builds: [Brontide-NS2 1.7.0](brontide-ns2-1.7.0-changes.md) and [Longshot 4.1.0](longshot-4.1.0-changes.md).

Coming from before `0.7.2`: listen to the controller speaker in actual gameplay. `0.7.2` halves the game-sounds level (`dualsense_game_sounds_volume` `100` now equals the old `50`); rumble is unaffected.

### Still on 0.5?

Read [UPGRADING.md](../../UPGRADING.md) first: the API only grew, but a few behaviors changed since `0.5.0` (silence watchdog, Linux settings file, options index shift). It has a checklist and before/after snippets.

1. Replace `renhdrum.h` and the library (`renhdrum.dll` / `librenhdrum.so` / `librenhdrum.dylib`) together, never one without the other.
2. Replace any hard version check with `RENHDRUM_ABI_COMPATIBLE(renhdrum_version())`.
3. Drop any local workarounds or renamed wrappers; see "Upgrading from 0.5 to 0.6" in the [C ABI Reference](c-abi-reference.md#upgrading-from-05-to-06).

Packaging or building on Linux (`x86_64` and `arm64`) / macOS (Tier 2)? Verify downloads against `SHA256SUMS.txt` and check the exact asset filename on the corresponding GitHub Release page before pinning URLs in CI. See the [Linux & macOS guide](linux-macos.md).
