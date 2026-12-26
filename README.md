<p align="center"><img src="docs/assets/banner.webp" alt="RenHDrum: HD Rumble for real controllers" width="100%"></p>

# RenHDrum

RenHDrum is a Rust library with a C ABI (`renhdrum.dll` / `.so` / `.dylib` + [`include/renhdrum.h`](include/renhdrum.h)) that decodes Switch and Switch 2 HD Rumble every 5 ms into controller-specific output packets. It is **transport-agnostic** (DSP and packet encoding only; USB/Bluetooth transport belongs to the host emulator or recomp) with 0 external runtime crate dependencies.

[![CI](https://github.com/trzz1214/RenHDrum/actions/workflows/ci.yml/badge.svg)](https://github.com/trzz1214/RenHDrum/actions/workflows/ci.yml) [![License: MIT OR Apache-2.0](https://img.shields.io/badge/License-MIT%20OR%20Apache--2.0-blue.svg)](NOTICE) [![Website](https://img.shields.io/badge/Website-Research_Notebook-success)](https://ryuhdr.threedola.workers.dev)

**[New here? Read the overview](https://ryuhdr.threedola.workers.dev/overview.html)** · **[Get the builds](https://ryuhdr.threedola.workers.dev/#download)** · **[For developers](#for-developers)**

<p align="center"><img src="docs/assets/motors.webp" alt="Three controller motor types: voice coils (VCM) in DualSense, linear resonant actuator (LRA) in Switch Pro, and spinning eccentric motors (ERM) in Xbox" width="100%"></p>
<p align="center"><sub>DualSense = voice coils (VCM), Pro Controller = linear resonant actuator (LRA), Xbox = spinning eccentric motors (ERM); each feels different, and I tuned RenHDrum to speak each one's language.</sub></p>

## Supported controllers

| Controller | USB | Bluetooth | What you feel |
|---|:---:|:---:|---|
| Sony DualSense | ✅ | ✅ | **HD Haptics+**: motors, speaker, reactive & game-aware triggers ([details](docs/integration/dualsense.md#6-hd-haptics-motors-speaker-and-triggers)) |
| Nintendo Switch Pro Controller | ✅ | ✅ | Full HD Rumble ([Bluetooth pacing](docs/research/03-bluetooth-congestion-and-pacing.md)) |
| Xbox One / Series | ✅ | ✅ | Standard ERM motor translation + contextual LT/RT impulse triggers (not HD Rumble); [details](docs/research/10-xbox-one-rumble.md) |
| Steam Controller (2026) | ✅ | ✅ | Grips only, experimental |
| Flydigi Apex 5 series | ✅ (wired or receiver) | — | Standard 2-motor ERM translation + force triggers, experimental; [details](docs/integration/flydigi.md) |
| Sony DualShock 4 | ✅ | ✅ | Standard 2-motor ERM translation (trigger kicks folded into grip; not HD Rumble); [details](docs/integration/xbox.md#9-two-motor-pads-xbox-360-dualshock-4) |
| Xbox 360 / XInput pads without trigger motors | ✅ (wired or receiver) | — | Standard 2-motor ERM translation (trigger kicks folded into grip; not HD Rumble); [details](docs/integration/xbox.md#9-two-motor-pads-xbox-360-dualshock-4) |
| Switch 2 Pro Controller | Experimental | Experimental | Experimental, see [website](https://ryuhdr.threedola.workers.dev/pro2-controller.html); have one? [help test it](https://github.com/trzz1214/RenHDrum/issues/new?template=controller-test.yml) |

> **Switch 2 Pro Controller note:** Core codec generates identical 15 ms HD Rumble 2 reports for both USB and Bluetooth; host emulator/recomp owns the USB/BLE transport (untested on real hardware by the author).

**HD Haptics+ on the DualSense** splits Switch HD Rumble across voice-coil motors, speaker taps, routed game audio over Opus BT, and adaptive triggers (reactive and game-aware L2/R2) — see [DualSense integration](docs/integration/dualsense.md#6-hd-haptics-motors-speaker-and-triggers).

### Where it runs

- **Upstream Emulators (Merged):** **Lichii** (PR `#3487`), **Eglantine** (PR `#981`)
- **PC Static Recomps:** **Longshot**, **dkb-pc-recomp**, **mkw-recomp**, **totk-pc-recomp**, **SpaceAnimalsRecomp** (PR `#127`), **SuperWonders**
- **Author Reference Builds:** **Brontide-NS2** (Switch 2 / BLE testbed), **Brontide** (Switch 1), **Ryuhdr** *(Legacy Switch 1)*

Grab ready-made builds on the [website](https://ryuhdr.threedola.workers.dev/#download) or read the [Getting Started & FAQ guide](docs/GETTING-STARTED.md).

## For developers

RenHDrum is written in Rust (with the Opus encoder built in) and exposes a small C ABI (`renhdrum.dll` on Windows; prebuilt `librenhdrum.so` on Linux x86_64/ARM64 and `librenhdrum.dylib` on macOS Apple Silicon as Tier 2, verified with `SHA256SUMS.txt` + [`include/renhdrum.h`](include/renhdrum.h)) so any C, C++, or C# host can load it.

- Start here: [Integrating RenHDrum](docs/integration/README.md) (overview by integration level), then [C++ / SDL3 host guide](docs/integration/sdl3-host.md) or [C# host guide](docs/integration/csharp-host.md)
- Other hosts: [recompiled PC ports](docs/integration/recomp-games.md) · [upgrading to 0.8.0](docs/integration/README.md#upgrading-an-existing-host-to-080) · [upgrading from 0.5](UPGRADING.md) · [mkw-recomp bridge upgrade](docs/integration/mkw-recomp-bridge-0.7-upgrade.md) · [Switch 2 games](docs/integration/switch2-games.md) · [reference builds: Brontide-NS2 1.7.0](docs/integration/brontide-ns2-1.7.0-changes.md), [Longshot 4.1.0](docs/integration/longshot-4.1.0-changes.md) · [C ABI reference](docs/integration/c-abi-reference.md) · [eleven research write-ups](docs/research/README.md)
- Platforms: Windows (Tier 1); Linux x86_64, Linux ARM64, and macOS Apple Silicon (Tier 2, CI-built with `SHA256SUMS.txt`) — see [Linux & macOS guide](docs/integration/linux-macos.md)

```bash
cargo test                 # all tests
cargo build --release      # renhdrum.dll / librenhdrum.so / librenhdrum.dylib
```

### Where to find things

```text
RenHDrum/
├── src/            The engine (Rust)
├── include/        renhdrum.h, the C header hosts include
├── examples/       Minimal C and C# hosts
├── integrations/   Ready patches: SDL3, emulator hooks, recomp bridge
├── docs/           Integration guides, research write-ups, and assets
└── tests/          Regression, golden waveform and guardrail tests
```

## Credits

RenHDrum exists thanks to people who measured, decoded and shared before me:

- **HD Rumble research**: [dekuNukem](https://github.com/dekuNukem/Nintendo_Switch_Reverse_Engineering), [Switchbrew](https://switchbrew.org/wiki/Joy-Con) contributors, rei-github, ClearlyClaire, [CTCaer](https://github.com/CTCaer/jc_toolkit), felipearmat
- **DualSense research**: [Nielk1](https://gist.github.com/Nielk1/6d54cc2c00d2201ccb8c2720ad7538db) and the DualSense community, [egormanga (SAxense)](https://github.com/egormanga/SAxense), [ragnarok179 (Enhanced-PS5-DualSense-Haptics-Bridge)](https://github.com/ragnarok179/Enhanced-PS5-DualSense-Haptics-Bridge) for the idea of the Bluetooth speaker report (ideas only, the code is my own)
- **Emulators and libraries**: the Ryujinx team, [Xiph.Org (libopus)](https://github.com/xiph/opus), Ryubing (GreemDev), Eden / yuzu contributors, [SDL](https://github.com/libsdl-org/SDL) (Sam Lantinga, Valve and contributors; zlib, including Switch 2 report format)
- **Switch 2 and PC ports**: neo Luigi (Eglantine), Franseven (PokeDinner), [samaBR85](https://github.com/samaBR85/renhdrum-eden), Frizti (Fritchii), **101Leafy** (`Frizti/Fritchii#6`, Switch 2 Pro frequency measurements on real hardware), **ndeadly** (`switch2_controller_research`), **BlueRetro** (`sw2.h` Switch 2 Pro report layout, Apache-2.0), **NS2Pro-Bridge-Windows** (MIT, 15 ms BLE pacing), zortos293 (Lichii), Dark (Dynamic FPS), [NotRexed (Hookshot)](https://github.com/NotRexed/Hookshot), [MagicBeanDev (Longshot)](https://git.magicbean.dev/MagicBeanDev), [adriadam10 (mkw-recomp)](https://github.com/adriadam10/mkw-recomp)

What each person contributed, and what was copied or only referenced: [docs/CREDITS.md](docs/CREDITS.md) and [`NOTICE`](NOTICE).

## Using RenHDrum in your project

You're welcome to. Keep the license notice, and a short credit is appreciated (`HD Rumble by RenHDrum (Three-Dola), https://github.com/trzz1214/RenHDrum`) — see [how to credit](docs/CREDITS.md#reusing-renhdrum).

## License

Core: MIT OR Apache-2.0. Docs and website text: CC BY 4.0. Patches keep their upstream license (SDL3: zlib, emulator hooks: GPL-3.0-or-later). See [`NOTICE`](NOTICE).

<sub>Nintendo Switch, Joy-Con and Pro Controller are trademarks of Nintendo. PlayStation and DualSense are trademarks of Sony Interactive Entertainment. Xbox is a trademark of Microsoft. Steam is a trademark of Valve. RenHDrum is an independent research project, not affiliated with or endorsed by any of them.</sub>

---

<p align="center">Built by Three-Dola · <a href="https://ko-fi.com/threedola">Support on Ko-fi</a> · <a href="https://ryuhdr.threedola.workers.dev/support.html">More support options</a></p>
