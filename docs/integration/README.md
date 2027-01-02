# Integrating RenHDrum

Start here if you are adding RenHDrum to an emulator or recompiled PC port for the first time. Everything loads at runtime from `renhdrum.dll` on Windows (`librenhdrum.so` on Linux `x86_64` and `arm64`, `librenhdrum.dylib` on macOS `arm64`, Tier 2) with [`include/renhdrum.h`](../../include/renhdrum.h) and no extra runtime dependencies.

Rust projects can use the [`renhdrum` crate](https://crates.io/crates/renhdrum) directly; see [Using RenHDrum from a Rust Host](rust-host.md).

## What I provide

| Piece | Where | Purpose |
|---|---|---|
| Core library + C header | `renhdrum.dll` / `librenhdrum.so` / `librenhdrum.dylib`, [`include/renhdrum.h`](../../include/renhdrum.h) | Single self-contained C ABI (`libopus` built in, `+crt-static` on Windows; Linux/macOS Tier 2 prebuilts in CI). |
| Drop-in C bridge | [`integrations/recomp-c/bridge/`](../../integrations/recomp-c/bridge/) | Dynamic DLL + SDL loader, worker threads, 5-pad routing, `renhdrum.ini`. |
| Host samples & patches | [`integrations/qt/`](../../integrations/qt/), [`integrations/sdl3/`](../../integrations/sdl3/sdl3-patches/), [`examples/`](../../examples/) | Qt settings widget, SDL3 Switch Pro / Pro 2 patches, C and C# samples. |
| Core settings table | `renhdrum_options()`, `RenHdcStore`, [`ui-guidelines.md`](ui-guidelines.md) | One key/label/default table so hosts do not hand-code rumble pages. |
| Reference game patches | [`integrations/recomp-c/reference/`](../../integrations/recomp-c/reference/) | Working patches for Longshot (`4.3.1`), totk-pc-recomp (`0.5.1`, `0.5.2`, and `0.6.0`), and dkb-pc-recomp. |
| Current reference builds | [Longshot `4.3.1` (`0.9.2`)](longshot-4.3.1-renhdrum-0.9.2-changes.md), [totk-pc-recomp `0.6.0` (`0.9.2`)](totk-0.6.0-renhdrum-0.9.2-changes.md), [Mario Kart World `0.1.29-renhdrum.3` (`0.9.1`)](mkw-0.1.29-renhdrum-0.9.1-changes.md), [Brontide-NS2 `1.8.0` (`0.9.1`)](brontide-ns2-1.8.0-changes.md) | What each reference build changes, with files, commits, and per-controller status. |
| Earlier reference builds (kept as history) | [Longshot `4.3.1` (`0.9.0`)](longshot-4.3.1-renhdrum-0.9.0-changes.md), [totk-pc-recomp `0.6.0-rc4` (`0.9.0`)](totk-0.6.0-rc4-renhdrum-0.9.0-changes.md), [Brontide-NS2 1.7.0](brontide-ns2-1.7.0-changes.md), [Longshot 4.1.0](longshot-4.1.0-changes.md), [totk-pc-recomp 0.6.0-rc2](totk-0.6.0-rc2-renhdrum-0.9.0-changes.md), [totk-pc-recomp 0.5.2](totk-recomp-0.5.2-renhdrum.1-changes.md), [SpaceAnimalsRecomp 1.3.1 (Star Fox)](starfox-spaceanimals-1.3.1-renhdrum-changes.md) | What each earlier build changes, feature by feature, with files and commits. |
| Host template + checker | [`host-template`](../../integrations/recomp-c/host-template/README.md), [`check-host.py`](../../tools/check-host.py), [`check-host-action.yml`](check-host-action.yml) | A ~65-line host layer, a validator that compares your bridge copy with `MANIFEST.json` and checks release packages (`--package`) and host source (`--source`) — check only, never patches — and a sample GitHub Action. |
| Player bug report | [`renhdrum-doctor`](../../tools/renhdrum-doctor/README.md) | Writes a privacy-safe report (`renhdrum_report_write` + SDL view) for the issue form. |
| Host integration checklist | [`checklist.md`](checklist.md) | The eleven rules every host must follow: DLL loading, ABI check, opt-in hints, trigger ownership, speaker gating, shutdown, patched SDL3, DualSense Game moments. |
| Hosts summary | [`hosts-summary.md`](hosts-summary.md) | One-page table of every known integration: status, RenHDrum version, how to enable, limits, and links to each `*-changes.md` page. |

## What comes built in (you don't have to write it)

| Area | Handled inside RenHDrum |
|---|---|
| Controller families | **Supported:** DualSense / DualSense Edge, Switch Pro Controller, Xbox One / Series. **Experimental:** DualShock 4, Joy-Con (single, Bluetooth), Switch 2 Pro (USB, Bluetooth\*), Joy-Con 2 (Bluetooth\*), Xbox 360 / XInput two-motor pads, Steam Controller (2026), Steam Deck ([guide](steam-deck.md)), Flydigi Apex 5 ([guide](flydigi.md)). See the [full table](../../README.md#supported-controllers). |
| USB & Bluetooth transports | Switch Pro 5 ms framing & BT pacing, DualSense 4-ch USB audio + Bluetooth `0x36` Opus speaker & triggers. |
| Lifecycle & safety | 1 s silence auto-stop, hot-plug & reconnect, multi-controller tracking, `renhdrum.ini` load/save. |
| Controller speaker DSP | 16-voice mixer, 48 kHz resample, 250 Hz high-pass, priority ducking, anti-spam, soft limiting, automatic headphone fallback. |
| Sound-name classifier | Zero-dependency Nintendo `BARS` / `BWAV` parser and longest-prefix `prefix=CLASS` rules (`RenHdcSoundTable`). |

## What your project builds (three levels)

| Level | Typical effort | What you wire | Guides |
|---|---|---|---|
| **1. HD Rumble** | ~1–2 hours | Two runtime hooks (pass raw guest rumble floats; skip host rumble for claimed pads) plus `rh_shutdown()` on exit. | [C++ / SDL3](sdl3-host.md) · [Recomp games](recomp-games.md) · [recomp-c bridge](../../integrations/recomp-c/README.md) · [C# host](csharp-host.md) |
| **2. Settings menu** | ~2–4 hours | Draw the active-controller card and rows from `renhdrum_options()` / `rh_option_*`, with one DualSense **HD Haptics+** switch. | [UI guidelines](ui-guidelines.md) · [Qt sample](../../integrations/qt/) |
| **3. HD Haptics+** | ~1–2 days | Feed player state (item, trigger pull, hits) to `TriggerDirector`; route game sounds into `renhdrum_game_audio_push` with `prefix=CLASS` rules and player-sound filtering. | [HD Haptics+ guide](hd-haptics-plus.md) · [Haptic profiles](haptic-profiles.md) · [Speaker follows rumble](speaker-follows-rumble.md) · [Longshot changes](longshot-hd-haptics-plus-changes.md) · [TotK changes](totk-hd-haptics-plus-changes.md) · [Longshot 4.1.0](longshot-4.1.0-changes.md) · [Star Fox changes](starfox-spaceanimals-1.3.1-renhdrum-changes.md) |

For exact function signatures and DLL compatibility rules, see the [C ABI Reference](c-abi-reference.md).

## Upgrading an existing host to 0.9.3

The full step-by-step guide for `0.5.x`, `0.6.x`, `0.7.x`, `0.8.x`, `0.9.0`, `0.9.1`, and `0.9.2` hosts is in [UPGRADING.md](../../UPGRADING.md). The compatibility rules are in [Which DLL Works with Which Host](c-abi-reference.md#which-dll-works-with-which-host).

> **Using the shared `recomp-c` bridge?** Replace `renhdrum.dll` and both bridge files together. A bridge from `0.9.0` to `0.9.2` with a `0.9.3` DLL has silent Xbox reactive triggers on new installs: see [0.9.2 to 0.9.3](../../UPGRADING.md#092-to-093).

| Host built with | What to do for `0.9.3` |
|---|---|
| `0.9.2` | DLL swap works, except for the shared bridge note above. Hosts that read the settings store themselves: `xbox_trigger_rumble` is now off by default. |
| `0.9.1` | DLL swap works (`RENHDRUM_ABI_COMPATIBLE`: same major `0`, DLL `>=` header). Pull the updated `renhdrum_recomp_bridge.c` and rebuild to fix the DualSense audio loss bug. |
| `0.9.0` | DLL swap works (`RENHDRUM_ABI_COMPATIBLE`: same major `0`, DLL `>=` header). Pull the updated shared `recomp-c` bridge if you use `trigger_strength` / `trigger_sensitivity` (previously ignored). |
| `0.8.x` (`0.8.0` / `0.8.1`) | DLL swap works (`RENHDRUM_ABI_COMPATIBLE`: same major `0`, DLL `>=` header). Zero-init `RenHdcConfig` (byte 47 is now `xbox_trigger_rumble_off`). Rebuild to pick up `RENHDRUM_DS5_BT_BUFFER_LENGTH_DEFAULT = 64`, `RENHDRUM_CHECK_ABI()`, and the new APIs. |
| `0.7.x` (`dkb-pc-recomp` `v0.5.5+`, `totk-pc-recomp` `rh070`, Longshot `rh3`) | DLL swap works; zero-init `RenHdcConfig`. Note the `0.7.2` halved speaker volume (if coming from `0.7.0`/`0.7.1`) and `0.8.0` Mode 2 curve update. Rebuild for `0.9.x` APIs and the lower BT `0x32` buffer. |
| `0.6.x` (`fefw-recomp`, EmblemWeave, Brontide-NS2 `1.5.0`) | DLL swap works; zero-init `RenHdcConfig`. Look up `renhdrum_options` rows by `key` (not index — `dualsense_hd_triggers` shifted rows from `0.7.0` on). Rebuild for `0.9.x` APIs and the lower BT `0x32` buffer. |
| `0.5.x` (`mkw-recomp` `0.5` bridge, Brontide `1.4.0`) | **Must rebuild.** A DLL swap is refused by a `major.minor` check. Replace `renhdrum.h`, the library, and both bridge files together; for `mkw-recomp` see the [bridge upgrade page](mkw-recomp-bridge-0.7-upgrade.md). For Brontide `1.4.0` (not through the bridge), keep the bundled DLL. |

Key `0.9.0` additions: `renhdrum_supported_devices` / `renhdrum_device_capabilities`, `RENHDRUM_CHECK_ABI()`, `renhdrum_report_write`, `renhdrum_trigger_owner_set`, `RENHDRUM_ITEM_KART` racing triggers, `xbox_trigger_rumble` / `xbox_reactive_triggers`, `dualsense_speaker_taps*`, experimental `dualsense_material_sounds`, DualSense speaker path `0x38` (louder than `0x30`), Bluetooth `0x32` default buffer `64` (was `0xFF`), Switch 2 Pro default ceiling `1002` (was `450`), Joy-Con 2 (`057E:2066`/`2067`), Steam Deck (`28DE:1205`), Steam Controller (2026) trackpad tones, and Flydigi Apex 5 (`37D7:2501`).

1. Replace `renhdrum.h` and the library (`renhdrum.dll` / `librenhdrum.so` / `librenhdrum.dylib`) together when rebuilding, never one without the other.
2. Call `RENHDRUM_CHECK_ABI()` on load (and keep `RENHDRUM_ABI_COMPATIBLE(renhdrum_version())`).
3. Zero-init every `RenHdcConfig` (`= {0}`) so byte 47 (`xbox_trigger_rumble_off`) does not silently turn Xbox trigger rumble off.
4. Coming from `0.5.x`: also drop any local workarounds or renamed wrappers; see "Upgrading from 0.5 to 0.6" in the [C ABI Reference](c-abi-reference.md#upgrading-from-05-to-06).

Packaging or building on Linux (`x86_64` and `arm64`) / macOS (Tier 2)? Verify downloads against `SHA256SUMS.txt` and check the exact asset filename on the corresponding GitHub Release page before pinning URLs in CI. See the [Linux & macOS guide](linux-macos.md).
