<p align="center"><img src="docs/assets/banner.svg" alt="RenHDrum: HD Rumble for the controller you own" width="100%"></p>

<h3 align="center">Feel Switch HD Rumble on the controller you already have.</h3>

<p align="center">
  <a href="https://ryuhdr.threedola.workers.dev"><b>Website</b></a> ·
  <a href="docs/GETTING-STARTED.md"><b>Start playing</b></a> ·
  <a href="docs/integration/README.md"><b>Add it to your project</b></a> ·
  <a href="docs/research/README.md"><b>Research</b></a> ·
  <a href="docs/CREDITS.md"><b>Thank you</b></a>
</p>

<p align="center">
  <a href="https://github.com/trzz1214/RenHDrum/actions/workflows/ci.yml"><img src="https://github.com/trzz1214/RenHDrum/actions/workflows/ci.yml/badge.svg" alt="CI status"></a>
  <a href="NOTICE"><img src="https://img.shields.io/badge/license-MIT%20or%20Apache--2.0-blue.svg" alt="License: MIT or Apache-2.0"></a>
</p>

Switch games don't just say "vibrate". They send a low note and a high note for each hand, so rain, gravel and a sword hit all feel different. On PC, most of that detail is usually lost.

RenHDrum keeps it. It translates those notes for the motors inside your controller, whether that's a DualSense, a Switch Pro Controller, an Xbox pad or something else.

It isn't an app you open. It's a small library that emulators and PC ports build in, so the easiest way to feel it is to play something that [already has it](#where-you-can-feel-it).

## Find what you need

| I want to… | Go to |
|---|---|
| Play with HD Rumble, no programming | [Getting started](docs/GETTING-STARTED.md) |
| Check whether my controller works | [Supported controllers](#supported-controllers) |
| Fix a controller that doesn't vibrate | [Troubleshooting checklist](docs/GETTING-STARTED.md#6-it-does-not-vibrate----check-in-order) |
| Understand how it works | [How it works](#how-it-works) |
| Add HD Rumble to my emulator or PC port | [For developers](#for-developers) |
| Give a game its own rumble effects | [What you can build with it](#what-you-can-build-with-it) |
| Read the measurements and packet formats | [Research](docs/research/README.md) |
| Report how my controller feels | [Send feedback](https://github.com/trzz1214/RenHDrum/issues/new?template=controller-test.yml) |

## Supported controllers

**✅ Supported** means I play with it and tuned it by hand.
**🧪 Experimental** means it's built from protocol documentation, shared measurements and automated tests, and I'd love feedback from people who own one.

<table>
  <thead>
    <tr><th align="left">Controller</th><th align="left">What you feel</th><th align="left">Connection</th><th align="left">Status</th></tr>
  </thead>
  <tbody>
    <tr><td colspan="4"><b>PlayStation</b></td></tr>
    <tr><td><a href="docs/integration/dualsense.md">DualSense, DualSense Edge</a></td><td>Both notes, plus the built-in speaker and triggers that react to the game</td><td>USB, Bluetooth</td><td>✅ Supported</td></tr>
    <tr><td><a href="docs/integration/xbox.md#9-two-motor-pads-xbox-360-dualshock-4">DualShock 4</a></td><td>Rhythm and strength on two motors</td><td>USB, Bluetooth</td><td>🧪 Experimental</td></tr>
    <tr><td colspan="4"><b>Nintendo Switch</b></td></tr>
    <tr><td><a href="docs/research/03-bluetooth-congestion-and-pacing.md">Switch Pro Controller</a></td><td>Full HD Rumble</td><td>USB, Bluetooth</td><td>✅ Supported</td></tr>
    <tr><td>Joy-Con</td><td>Full HD Rumble on a single Joy-Con, standard rumble on a joined pair</td><td>Bluetooth</td><td>🧪 Experimental</td></tr>
    <tr><td colspan="4"><b>Nintendo Switch 2</b></td></tr>
    <tr><td><a href="docs/integration/switch2-games.md">Switch 2 Pro Controller</a></td><td>HD Rumble 2: both notes, over a wider range</td><td>USB, Bluetooth*</td><td>🧪 Experimental</td></tr>
    <tr><td><a href="docs/research/15-connecting-switch-2-controllers.md">Joy-Con 2</a></td><td>HD Rumble 2, each side on its own</td><td>Bluetooth*</td><td>🧪 Experimental</td></tr>
    <tr><td colspan="4"><b>Xbox</b></td></tr>
    <tr><td><a href="docs/integration/xbox.md">Xbox One, Xbox Series</a></td><td>Rhythm and strength on four motors, including LT and RT</td><td>USB, Bluetooth</td><td>✅ Supported</td></tr>
    <tr><td><a href="docs/integration/xbox.md#9-two-motor-pads-xbox-360-dualshock-4">Xbox 360 and other XInput pads</a></td><td>Rhythm and strength on two motors</td><td>USB, receiver</td><td>🧪 Experimental</td></tr>
    <tr><td colspan="4"><b>Steam</b></td></tr>
    <tr><td><a href="docs/research/08-steam-controller-haptics.md">Steam Controller (2026)</a></td><td>Both notes in each grip. Trackpads can add high notes (off by default, not over the receiver)</td><td>USB, receiver, Bluetooth</td><td>🧪 Experimental</td></tr>
    <tr><td><a href="docs/integration/steam-deck.md">Steam Deck</a></td><td>One note per side through the trackpads (off by default)</td><td>Built in</td><td>🧪 Experimental</td></tr>
    <tr><td colspan="4"><b>Flydigi</b></td></tr>
    <tr><td><a href="docs/integration/flydigi.md">Apex 5 series</a></td><td>Rhythm and strength in the grips, plus force triggers</td><td>USB, 2.4 GHz receiver</td><td>🧪 Experimental</td></tr>
  </tbody>
</table>

<sub>* The emulator or port opens the Bluetooth connection itself. RenHDrum gives it the data to send. The Steam Controller grips and the Flydigi Apex 5 were tried on real controllers by the people who helped add them, iafx and victoria4dx.</sub>

> [!TIP]
> **Own one of the 🧪 controllers?** You can help more than any test I can write. Play for a few minutes, then [tell me how it feels](https://github.com/trzz1214/RenHDrum/issues/new?template=controller-test.yml): too weak, too strong, or just right. Ideas are welcome too.

Not supported yet: Steam Controller (2015) and the DualShock 4 speaker.

## How it works

Not every controller vibrates the same way inside. That's why the same rumble needs a different translation for each one.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/assets/motors-dark.svg">
    <img src="docs/assets/motors-light.svg" width="680" alt="The same vibration on three kinds of motor. Voice coils in a DualSense play both notes. The spring motors in Switch controllers play both notes in tiny packets. Spinning weights in Xbox, DualShock 4 and Flydigi pads can't hold a note, so they get rhythm and strength.">
  </picture>
</p>
<p align="center"><sub>Drawn to explain the idea, not measured.</sub></p>

RenHDrum does the middle part of the trip. The emulator or port listens to the game and talks to the controller.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/assets/how-it-works-dark.svg">
    <img src="docs/assets/how-it-works-light.svg" width="680" alt="Seven steps. 1: the game asks for a vibration. 2: the emulator or PC port hands the numbers to RenHDrum. 3 to 5: RenHDrum reads both notes, reshapes them for the controller's motors, and builds the exact data. 6: the emulator or port sends it. 7: the controller plays as much of that detail as its motors can.">
  </picture>
</p>

| RenHDrum does | Your project does |
|---|---|
| Decode the game's low and high notes | Read the vibration values from the game |
| Shape them for each kind of motor | Find and open the controller |
| Build the packets and set their timing | Send the packets over USB or Bluetooth |
| Mix optional effects, triggers and speaker sounds | Say what's happening in the game, if you want those |

If you're porting a game to PC, the ready-made [C bridge](integrations/recomp-c/README.md) can take care of most of the right-hand column. For the full picture, see [Architecture](docs/integration/architecture.md).

## Where you can feel it

These are the main projects with RenHDrum built in, thanks to the people named here. Some of them have it switched off at first, so look in the controller settings.

| Project | What it runs | Who brought RenHDrum in |
|---|---|---|
| [Eglantine](https://github.com/Eglantine-Community/Eglantine) | Switch 2 emulator | [Octelly](https://github.com/Eglantine-Community/Eglantine/pull/940), from [samaBR85](https://github.com/samaBR85/renhdrum-eden)'s port |
| [Lichii](https://github.com/zortos293/Lichii) | Switch and Switch 2 emulator | [zortos293](https://github.com/zortos293/Lichii/pull/3487) |
| [Longshot](https://git.magicbean.dev/MagicBeanDev/Longshot) | Ocarina of Time | [Stellarznith](https://github.com/seregasmith/ARM_Linux_Longshot/commit/819a5967b6d465c71e3b209f38853c20bfeea45d), then the Longshot team |
| [mkw-recomp](https://github.com/adriadam10/mkw-recomp) | Mario Kart World | [louisdibiasi](https://github.com/adriadam10/mkw-recomp/pull/803) |
| [dkb-pc-recomp](https://github.com/Lucas-blip-png/dkb-pc-recomp) | Donkey Kong Bananza | [Lucas-blip-png](https://github.com/Lucas-blip-png/dkb-pc-recomp/commit/7237b6c8d493e38344cf0f244a2955f9481b49eb), with [oshoubber](https://github.com/Lucas-blip-png/dkb-pc-recomp/pull/610), [EdiBOI25](https://github.com/Lucas-blip-png/dkb-pc-recomp/pull/699) and [Marjaperse](https://github.com/Lucas-blip-png/dkb-pc-recomp/pull/729) |
| [SuperWonders](https://github.com/vfjoo888/SuperWonders) | Super Mario Bros. Wonder | [Kendoismebutmaybenot](https://github.com/vfjoo888/SuperWonders/pull/119), then [vfjoo888](https://github.com/vfjoo888/SuperWonders/commit/14ba781d726cf700d8d58e0331ddf3303dd7f280) for Bluetooth |
| [Wondershot](https://github.com/Kendoismebutmaybenot/wondershot) | Super Mario Bros. Wonder (Switch 2 Edition) | Kendoismebutmaybenot, building on Longshot |

More projects build RenHDrum in, and the list keeps growing. See [all projects on the website](https://ryuhdr.threedola.workers.dev/integrations.html).

I also make my own test builds, to try new features first and to show other projects how they fit together. They're on the [website](https://ryuhdr.threedola.workers.dev/#download), and [Reference builds](docs/integration/README.md) lists what each one changes. No build comes with games or keys.

Is your project missing here? [Tell me](https://github.com/trzz1214/RenHDrum/issues/new/choose) and I'll add it.

## What you can build with it

Passing the game's own rumble through is step one, and many games need nothing more. When a game could use a little extra, these are ready:

- **[Rumble effects](docs/integration/hd-haptics-plus.md#7-synthesized-effects-renhdrum_fx_):** 35 short effects and 9 continuous ones, such as wind, rain and a heartbeat.
- **[Trigger presets](docs/integration/hd-haptics-plus.md):** a bow that tightens, a shield that pushes back, a drift that gets heavier.
- **[Speaker sounds that follow the rumble](docs/integration/speaker-follows-rumble.md):** the game's own sounds on the DualSense speaker, only when the controller vibrates.
- **[A rumble profile for one game](docs/integration/haptic-profiles.md):** how to choose what deserves a vibration, with OoT and TotK as worked examples.
- **[Joy-Con 2 and Switch 2 Pro connections](docs/research/15-connecting-switch-2-controllers.md):** how other projects connect them, and which code you can reuse.

> Silence is part of good rumble. Every vibration should mean something and pull you further into the world, never show off.

## For developers

RenHDrum is written in Rust and loads through a plain C interface, so C, C++ and C# projects can all use it. It adds no other libraries for you to ship, and it never opens a network connection. Rust projects can depend on the [`renhdrum` crate](https://crates.io/crates/renhdrum) directly; see the [Rust host guide](docs/integration/rust-host.md).

| Step | What you get | Guide |
|---|---|---|
| **1. HD Rumble** | The game's own rumble on every supported controller | [PC ports](docs/integration/recomp-games.md) · [C++ and SDL3](docs/integration/sdl3-host.md) · [C#](docs/integration/csharp-host.md) |
| **2. Settings** | A rumble menu drawn from one shared list of options | [Menu guidelines](docs/integration/ui-guidelines.md) |
| **3. HD Haptics+** | Effects, triggers and speaker sounds that know what's happening in the game | [HD Haptics+](docs/integration/hd-haptics-plus.md) |

The heart of it is one loop: give RenHDrum what the game sent, then ask whether there's a packet to send.

```c
RenHdcEngine *pad = renhdrum_engine_create(false, true);   /* Switch Pro, USB */

/* when the game vibrates: strength and pitch of the low and high note, left then right */
renhdrum_engine_push_sample(pad, now_us,
    0.5f, 160.0f, 0.5f, 320.0f,
    0.5f, 160.0f, 0.5f, 320.0f);

/* on your timer */
uint8_t packet[10];
if (renhdrum_engine_tick(pad, now_us, packet) == 1)
    send_to_controller(packet, sizeof packet);             /* your USB or Bluetooth code */
```

Complete programs you can compile: [C](examples/c/README.md) · [C#](examples/csharp/README.md)

<details>
<summary><b>Downloads, platforms and building it yourself</b></summary>
<br>

| Platform | Library | Support |
|---|---|---|
| Windows x64 | `renhdrum.dll` | Main platform |
| Linux x86_64 and ARM64 | `librenhdrum.so` | Built and tested automatically |
| macOS, Apple silicon | `librenhdrum.dylib` | Built and tested automatically |

Get them from [Releases](https://github.com/trzz1214/RenHDrum/releases), and check each download against `SHA256SUMS.txt`. The [Linux and macOS guide](docs/integration/linux-macos.md) covers the rest.

```bash
cargo test                 # run the tests
cargo build --release      # build the library
```

</details>

<details>
<summary><b>All guides and references</b></summary>
<br>

| Topic | Pages |
|---|---|
| Start | [Integration overview](docs/integration/README.md) · [Rust host](docs/integration/rust-host.md) · [Architecture](docs/integration/architecture.md) · [C interface reference](docs/integration/c-abi-reference.md) |
| Controllers | [DualSense](docs/integration/dualsense.md) · [Xbox and two-motor pads](docs/integration/xbox.md) · [Flydigi](docs/integration/flydigi.md) · [Steam Deck](docs/integration/steam-deck.md) |
| Games | [PC ports](docs/integration/recomp-games.md) · [Switch 2 games](docs/integration/switch2-games.md) · [C bridge](integrations/recomp-c/README.md) |
| Upgrading | [Upgrade guide](UPGRADING.md) · [Changelog](CHANGELOG.md) |
| Patches | [SDL3](integrations/sdl3/sdl3-patches/README.md) · [Emulators](integrations/eden-switch2/README.md) |

</details>

<details>
<summary><b>What's in each folder</b></summary>
<br>

```text
RenHDrum/
├── src/            The engine, in Rust
├── include/        renhdrum.h, the C header
├── examples/       Small C and C# programs
├── integrations/   Ready-made bridge and patches
├── docs/           Guides, research and credits
└── tests/          Automated checks
```

</details>

## Help it get better

You don't need to write code. Playing with a controller I don't own and [telling me how it feels](https://github.com/trzz1214/RenHDrum/issues/new?template=controller-test.yml) is one of the most useful things you can do. If something is wrong, [open an issue](https://github.com/trzz1214/RenHDrum/issues/new/choose). If you do write code, start with the [contributing guide](CONTRIBUTING.md).

## Thank you

RenHDrum stands on years of work by people who opened up controllers, measured them, and shared what they found.

- **HD Rumble:** [dekuNukem](https://github.com/dekuNukem/Nintendo_Switch_Reverse_Engineering), the [Switchbrew](https://switchbrew.org/wiki/Joy-Con) contributors, [CTCaer](https://github.com/CTCaer/jc_toolkit), rei-github, ClearlyClaire and felipearmat worked out how Switch controllers understand vibration.
- **Switch 2:** [ndeadly](https://github.com/ndeadly/switch2_controller_research), [BlueRetro](https://github.com/darthcloud/BlueRetro), 101Leafy, [JakePre and nxnative](https://github.com/seedds/nxnative), [DanielZhangyc](https://github.com/DanielZhangyc/smbw-mobile) and neo Luigi did the same for its successor.
- **DualSense:** [Nielk1](https://gist.github.com/Nielk1/6d54cc2c00d2201ccb8c2720ad7538db), [egormanga](https://github.com/egormanga/SAxense) and [ragnarok179](https://github.com/ragnarok179/Enhanced-PS5-DualSense-Haptics-Bridge) showed what it can do, even over Bluetooth.
- **New controllers:** [victoria4dx](https://github.com/trzz1214/RenHDrum/pull/26) wrote the Flydigi Apex 5 support. [iafx](https://github.com/trzz1214/RenHDrum/issues/5) measured the 2026 Steam Controller and played a real game with the result, building on [LiveHaptics](https://github.com/FamBoy32-dev/steam-controller-live-haptics).
- **Foundations:** [SDL](https://github.com/libsdl-org/SDL), [Opus](https://github.com/xiph/opus), and the Ryujinx, Ryubing, yuzu and Eden teams built the ground this runs on.
- **Everyone** who brought RenHDrum into a project, sent a test or reported a problem.

**[Read everyone's story →](docs/CREDITS.md)**

## License

You're welcome to use RenHDrum in your own project, open or closed. The core is **MIT or Apache-2.0**, whichever suits you. Please keep the license notice, and [a short credit](docs/CREDITS.md#reusing-renhdrum) is appreciated.

Docs and website text are CC BY 4.0. Patches keep the license of the project they change: zlib for SDL3, GPL-3.0-or-later for the emulators. The details are in [`NOTICE`](NOTICE).

<sub>Nintendo Switch, Joy-Con and Pro Controller are trademarks of Nintendo. PlayStation, DualSense and DualShock are trademarks of Sony Interactive Entertainment. Xbox is a trademark of Microsoft. Steam and Steam Deck are trademarks of Valve. Flydigi is a trademark of its owner. RenHDrum is an independent project, not affiliated with or endorsed by any of them.</sub>

---

<p align="center">Built by Three-Dola · <a href="https://ko-fi.com/threedola">Support on Ko-fi</a> · <a href="https://ryuhdr.threedola.workers.dev/support.html">Other ways to help</a></p>
