# Thank you

RenHDrum began with other people's curiosity. Someone opened a controller, someone else pointed a microphone at it, and they shared what they found so the rest of us could build on it. This page is for them.

Each name comes with what that person did for this project. If I missed you, got something wrong, or you'd rather not be listed, [tell me](https://github.com/trzz1214/RenHDrum/issues/new/choose) and I'll fix it.

**On this page:** [Projects](#the-people-who-brought-it-into-games) · [Contributors](#the-people-who-improved-renhdrum-itself) · [HD Rumble](#hd-rumble-on-switch) · [Switch 2](#hd-rumble-2-on-switch-2) · [DualSense](#dualsense) · [Xbox, Steam and Flydigi](#xbox-steam-and-flydigi) · [Foundations](#the-ground-it-runs-on) · [What was copied and what wasn't](#copied--referenced--built-in-this-project) · [Credit RenHDrum](#reusing-renhdrum)

## The people who brought it into games

A library is quiet until someone plugs it in. These people did, in their own projects or in ones they help with.

| Who | What they did |
|---|---|
| **[samaBR85](https://github.com/samaBR85/renhdrum-eden)** | Made the first port to today's Switch 2 emulators, which later work in Eglantine and Lichii built on. Also added it to Greenhat-Lichii ([#8](https://github.com/K-code-AI/Greenhat-Lichii/pull/8), [#10](https://github.com/K-code-AI/Greenhat-Lichii/pull/10), [#18](https://github.com/K-code-AI/Greenhat-Lichii/pull/18)) |
| **[Octelly](https://github.com/Octelly)** | Brought it into Eglantine with a settings page people can understand ([#940](https://github.com/Eglantine-Community/Eglantine/pull/940), [#981](https://github.com/Eglantine-Community/Eglantine/pull/981)) |
| **hermes** | Kept the Eglantine version current ([0.4.0](https://github.com/Eglantine-Community/Eglantine/commit/29675ca9ee947bae510a6cc4282f80ed8389b794)) and stopped a filter from swallowing its shortest vibrations ([commit](https://github.com/Eglantine-Community/Eglantine/commit/50ad0bc3c5b3f1872f526bbb9e7fe5702f5576d9)) |
| **[zortos293](https://github.com/zortos293)** | Added it to Lichii as an optional rumble mode ([#3487](https://github.com/zortos293/Lichii/pull/3487)) |
| **[Lkubt](https://github.com/Lkubt)** | Got the Steam Controller working in Lichii on Windows, and confirmed it on a real one ([#1965](https://github.com/zortos293/Lichii/pull/1965)) |
| **[Stellarznith](https://github.com/Stellarznith)** | Brought it into Longshot ([first version](https://github.com/seregasmith/ARM_Linux_Longshot/commit/819a5967b6d465c71e3b209f38853c20bfeea45d)) and, about a week earlier, into fefw-recomp ([first version](https://github.com/metrist38/fefw-recomp/commit/30de7789527c52cbc5d32e30b9edb087d7de1451)). Many of the projects below grew from that work |
| **HumanBean**, **duducs9** and **Jer9** | Kept building on it in [Longshot](https://git.magicbean.dev/MagicBeanDev/Longshot) with the rest of the team: two big updates that reached more controllers (HumanBean, [0.5.0](https://github.com/seregasmith/ARM_Linux_Longshot/commit/a8b2d8cd5e56e33fc4430b742a95917b7b21f0c6), [0.7.1](https://github.com/seregasmith/ARM_Linux_Longshot/commit/ca830e8959263ce8b4b476bb736a388fd81c9802)), the game's own sounds on the DualSense speaker (duducs9, [#1545](https://github.com/seregasmith/ARM_Linux_Longshot/commit/dfee24d734acfa3f8cda3f3fbcc9ef574c1dca4c)) and the move to 0.8.0 (Jer9, [#3340](https://github.com/seregasmith/ARM_Linux_Longshot/commit/8bc04ce19149c6d951714169fe0b7aae89bea899)) |
| **[louisdibiasi](https://github.com/louisdibiasi)** | Added it to mkw-recomp, with tests for the times the library isn't there ([#803](https://github.com/adriadam10/mkw-recomp/pull/803)) |
| **[Lucas-blip-png](https://github.com/Lucas-blip-png)** | Added it to dkb-pc-recomp first ([first version](https://github.com/Lucas-blip-png/dkb-pc-recomp/commit/7237b6c8d493e38344cf0f244a2955f9481b49eb)), then carried it over to [smg2-pc-recomp](https://github.com/Lucas-blip-png/smg2-pc-recomp) |
| **[EdiBOI25](https://github.com/EdiBOI25)** | Made the C bridge run on Linux in dkb-pc-recomp, and played with it over USB and Bluetooth ([#699](https://github.com/Lucas-blip-png/dkb-pc-recomp/pull/699)) |
| **[oshoubber](https://github.com/oshoubber)** | Kept dkb-pc-recomp's bridge up to date and wrote down which controllers it handles ([#610](https://github.com/Lucas-blip-png/dkb-pc-recomp/pull/610), [#623](https://github.com/Lucas-blip-png/dkb-pc-recomp/pull/623)) |
| **[Marjaperse](https://github.com/Marjaperse)** | Gave dkb-pc-recomp players a volume setting for the controller speaker ([#729](https://github.com/Lucas-blip-png/dkb-pc-recomp/pull/729)) |
| **[Kendoismebutmaybenot](https://github.com/Kendoismebutmaybenot)** | Added DualSense rumble to SuperWonders ([#119](https://github.com/vfjoo888/SuperWonders/pull/119)), and makes [Wondershot](https://github.com/Kendoismebutmaybenot/wondershot), which has RenHDrum built in |
| **[vfjoo888](https://github.com/vfjoo888)** | Made it work over Bluetooth in SuperWonders ([commit](https://github.com/vfjoo888/SuperWonders/commit/14ba781d726cf700d8d58e0331ddf3303dd7f280)), and included it in [Super3D](https://github.com/vfjoo888/Super3D) and [SuperTreasure](https://github.com/vfjoo888/SuperTreasure) |
| **[galaxyhf](https://github.com/galaxyhf)** | Added DualSense haptics to super-odyssey-pc-recomp ([#254](https://github.com/Simon3Sarkis/super-odyssey-pc-recomp/pull/254)) |
| **[metrist38](https://github.com/metrist38)** | Kept it growing in fefw-recomp, update after update, once Stellarznith had brought it in ([#23](https://github.com/metrist38/fefw-recomp/pull/23), [#223](https://github.com/metrist38/fefw-recomp/pull/223)) |
| **[Agenlone1y2016](https://github.com/Agenlone1y2016)** | Connected a real Switch 2 Pro Controller to it in fefw-recomp ([#343](https://github.com/metrist38/fefw-recomp/pull/343)) |
| **[moistman7](https://github.com/moistman7)** | Carried that work over to EmblemWeave ([#52](https://github.com/XiONDiGiTaL/EmblemWeave/pull/52)) |
| **[Zexyen](https://github.com/Zexyen)** | Added it to Witch-Time ([#410](https://github.com/Zexyen/Witch-Time/pull/410)) and Hotel-Luigi ([#225](https://github.com/Zexyen/Hotel-Luigi/pull/225)), then built it into [Affogato](https://github.com/Zexyen/Affogato/pull/16), a starting point for new ports that [Moon-River](https://github.com/Zexyen/Moon-River) already uses |
| **[byronlai99](https://github.com/byronlai99)** | Added it to SPR-Recomp-Project while keeping the game's own trigger effects ([#69](https://github.com/Elie-0066/SPR-Recomp-Project/pull/69)), to SuperWondersX ([#2](https://github.com/byronlai99/SuperWondersX/pull/2)) and SPR-Recomp-Project-X ([#2](https://github.com/byronlai99/SPR-Recomp-Project-X/pull/2)), and to the [Fritchii-HDrum](https://github.com/byronlai99/Fritchii-HDrum) emulator |
| **[GrimacingSoftly](https://github.com/GrimacingSoftly)** | Added it to MK8-online and tested it on a real DualSense ([#379](https://github.com/Vnnc1/MK8-online/pull/379)) |
| **[2archiver](https://github.com/2archiver)** | Added it to the Veshiru emulator ([#21](https://github.com/2archiver/Veshiru/pull/21)) |
| **[tmateus7](https://github.com/tmateus7)** | Built a [TotK version](https://github.com/tmateus7/totk-pc-recomp-EnhancedDualsense) with it, and offered the work to the main project ([#596](https://github.com/valentderah/totk-pc-recomp/pull/596), still open) |

These people added it to their own projects:

| Who | Project | What it runs |
|---|---|---|
| **[Puddz](https://github.com/Puddz)** | [AstralChain-PC](https://github.com/Puddz/AstralChain-PC), [Aionios Native](https://github.com/Puddz/Aionios-Native) | Astral Chain, Xenoblade Chronicles 3 |
| **[Ramasanjaya22](https://github.com/Ramasanjaya22)** | [SkywardRecomp](https://github.com/Ramasanjaya22/SkywardRecomp) | Skyward Sword HD |
| **[hooxielooxie](https://github.com/hooxielooxie)** | [Rekarina](https://github.com/hooxielooxie/Rekarina) | Ocarina of Time |
| **[CitrineEchoes](https://github.com/CitrineEchoes)** | [CaptainRecomp](https://github.com/CitrineEchoes/CaptainRecomp) | Captain Toad: Treasure Tracker |
| **[Buguinha0202](https://github.com/Buguinha0202)** | [SuperstarsRecomp](https://github.com/Buguinha0202/SuperstarsRecomp) | Mario Party Superstars |
| **[Simon3Sarkis](https://github.com/Simon3Sarkis)** | [FIFA Street 3 PC Recomp](https://github.com/Simon3Sarkis/fifa-street-3-pc-recomp) | FIFA Street 3, from the Xbox 360 |
| **[GnomeChimpsky](https://github.com/GnomeChimpsky)** | [Draconus Recomp](https://github.com/GnomeChimpsky/Draconus-Recomp) | Draconus: Cult of the Wyrm, from the Dreamcast |
| **[Mcm190](https://github.com/Mcm190)** | [FZFr](https://github.com/Mcm190/FZFr) | FAST Fusion |
| **[ChrisColeTech](https://github.com/ChrisColeTech)** | [nxrs](https://github.com/ChrisColeTech/nxrs) | A toolkit for several Switch games |
| **[TheSneakyBadger](https://github.com/TheSneakyBadger)** | [Fortune's Eden](https://github.com/TheSneakyBadger/FEFW-Stable-with-60-FPS-Patch) | An emulator build for Fire Emblem: Fortune's Weave, using samaBR85's port |

### The projects that carry it further

These grew from a project above and kept RenHDrum in, so more people get to feel it.

- **From Longshot and Hookshot:** [Project ReLink](https://github.com/pixl27/ProjectReLink) by pixl27, [Inhale](https://github.com/mario-ttide/Inhale) by mario-ttide, [totk-sw2-recomp](https://github.com/conongnang/totk-sw2-recomp) by conongnang, [MasterSword](https://github.com/STS78721/OOT-MASTERSWORD) by STS78721, [LongshotVR](https://github.com/SqueezyLemonade/LongshotVR) and [HookshotVR](https://github.com/SqueezyLemonade/HookshotVR) by SqueezyLemonade, [Red Tunic](https://github.com/spacefarergames/RedTunic) by spacefarergames, and [Triforce](https://git.triforceproject.com/triforce/downloads/releases) by the Triforce team.
- **From fefw-recomp:** [Crest](https://github.com/Dittobyte/Crest) by Dittobyte, and [ObeliskChamber](https://github.com/xinthefreefallxai/ObeliskChamber) by xinthefreefallxai.
- **From mkw-recomp:** [MKWRecompMP](https://github.com/anarqz/MKWRecompMP) by anarqz, and [MKW Together](https://github.com/sinedgiveaways/mkw-remote-together) by sinedgiveaways.
- **From Lichii and Fritchii:** [Headchii](https://github.com/NNHeadPOV/Headchii) by NNHeadPOV.

### The projects that learned from it

These don't load the library. They reused some of its code or its ideas, and said so in their own files. Thank you for that.

- **Adapted some code:** [nxkit](https://github.com/v0lumehi/nxkit) by v0lumehi, and [Dozer](https://github.com/Mvii7/Dozer) by Mvii7.
- **Wrote their own from the research:** [Metroid Dread Recomp](https://github.com/yozander2009-stack/Metroid-Dread-Recomp) by yozander2009-stack. [Faceship](https://github.com/tangerineturtle1/Faceship) by tangerineturtle1 and [KytyPS5-Native](https://github.com/superkeka/KytyPS5-Native) by superkeka use the Steam Controller grip notes, which began with iafx's measurements.

### The people who asked, and the people who said yes

Some of this started with one kind request. **FeelFried** asked [Witch-Time](https://github.com/Zexyen/Witch-Time/issues/389), [SkywardRecomp](https://github.com/Ramasanjaya22/SkywardRecomp/issues/59) and [AstralChain-PC](https://github.com/Puddz/AstralChain-PC/issues/61), and **phantomnastolgya** asked [Hotel-Luigi](https://github.com/Zexyen/Hotel-Luigi/issues/224). All four added it.

Thank you as well to the people who run these projects and said yes: **[adriadam10](https://github.com/adriadam10/mkw-recomp)**, **[Lucas-blip-png](https://github.com/Lucas-blip-png/dkb-pc-recomp)**, **[vfjoo888](https://github.com/vfjoo888/SuperWonders)**, **[Simon3Sarkis](https://github.com/Simon3Sarkis/super-odyssey-pc-recomp)**, **[XiONDiGiTaL](https://github.com/XiONDiGiTaL/EmblemWeave)**, **[Elie-0066](https://github.com/Elie-0066/SPR-Recomp-Project)**, **[Vnnc1](https://github.com/Vnnc1/MK8-online)**, **[K-code-AI](https://github.com/K-code-AI/Greenhat-Lichii)** and the **[Eglantine community](https://github.com/Eglantine-Community/Eglantine)**.

## The people who improved RenHDrum itself

| Who | What they did |
|---|---|
| **[victoria4dx](https://github.com/victoria4dx)** | Wrote the whole Flydigi Apex 5 support: grips, force triggers, a guide and an example, all checked on a real controller. Also found and fixed trigger presets that got lost on the DualSense ([#26](https://github.com/trzz1214/RenHDrum/pull/26)) |
| **[iafx](https://github.com/iafx)** | Measured the 2026 Steam Controller over cable, receiver and Bluetooth, answered every follow-up question, then tried the result in a real game ([#5](https://github.com/trzz1214/RenHDrum/issues/5)). Without that work, it probably wouldn't have been supported this early. Also traced a crash when a DualSense is unplugged, and shared the fix ([#4](https://github.com/trzz1214/RenHDrum/issues/4)) |
| **[samaBR85](https://github.com/samaBR85)** | Recorded what Switch 2 games really send and published the traces ([#2](https://github.com/trzz1214/RenHDrum/issues/2)), then corrected my notes with them ([#3](https://github.com/trzz1214/RenHDrum/pull/3)) |
| **[Octelly](https://github.com/Octelly)** | Fixed the SDL patches so they apply cleanly ([#11](https://github.com/trzz1214/RenHDrum/pull/11)), and asked for the Linux and macOS downloads ([#9](https://github.com/trzz1214/RenHDrum/issues/9)) and a list of supported controllers that apps can read ([#17](https://github.com/trzz1214/RenHDrum/issues/17)) |
| **[DamnFine815](https://github.com/DamnFine815)** | Explained clearly why the Switch Pro Controller felt too strong in Switch 2 games, which led to a lighter, closer curve ([#15](https://github.com/trzz1214/RenHDrum/issues/15)) |
| **[coolllman](https://github.com/coolllman)** | Reported that a second DualSense silenced the first, which led to proper support for several controllers ([#22](https://github.com/trzz1214/RenHDrum/issues/22)) |
| **[Jacky0360](https://github.com/Jacky0360)** | Measured the ocarina button by button and found one note vibrating lower than it should ([#7](https://github.com/trzz1214/RenHDrum/issues/7)) |
| **[cualquiercosa327](https://github.com/cualquiercosa327)** | Suggested the DualShock 4 ([#19](https://github.com/trzz1214/RenHDrum/issues/19)) and the 2015 Steam Controller ([#21](https://github.com/trzz1214/RenHDrum/issues/21)) |

**[ivan2808-gh](https://github.com/ivan2808-gh)**, **[FeelFried](https://github.com/FeelFried)**, **[nogumo56](https://github.com/nogumo56)**, **[pepicopalotes4](https://github.com/pepicopalotes4)** and **[Killboywes](https://github.com/Killboywes)** took the time to report problems and ask good questions. Some people sent controller tests and chose not to be named. Thank you all the same.

## HD Rumble on Switch

| Who | What they gave us |
|---|---|
| **[dekuNukem](https://github.com/dekuNukem/Nintendo_Switch_Reverse_Engineering)** | The map everyone starts from: the packet layout, the frequency formula and the strength table |
| **The [Switchbrew](https://switchbrew.org/wiki/Joy-Con) contributors** | How Switch packs several moments of vibration into one packet, and the names of the system calls behind it |
| **rei-github** | Oscilloscope measurements of how vibration strength fades, and the other kinds of rumble packet ([issue #11](https://github.com/dekuNukem/Nintendo_Switch_Reverse_Engineering/issues/11)) |
| **a7a00**, **facekapow**, **ClearlyClaire**, **shinyquagsire23**, **wormyrocks** and **riking** | The open conversation where the format was worked out byte by byte, with each person testing and correcting the last ([issue #11](https://github.com/dekuNukem/Nintendo_Switch_Reverse_Engineering/issues/11)) |
| **[CTCaer](https://github.com/CTCaer/jc_toolkit)** | Packets captured from real hardware, and Joy-Con Toolkit |
| **felipearmat** | The finer strength scale, worked out in [OGX-Mini-2026 #116](https://github.com/MegaCadeDev/OGX-Mini-2026/pull/116) |

## HD Rumble 2 on Switch 2

| Who | What they gave us |
|---|---|
| **[ndeadly](https://github.com/ndeadly/switch2_controller_research)** | A public home for Switch 2 controller research, with recordings of a real console talking to its controller. RenHDrum's packets are checked against them |
| **[Jacques Gagnon, BlueRetro](https://github.com/darthcloud/BlueRetro)** | The first public description of the Switch 2 Pro rumble report that I know of |
| **[JakePre](https://github.com/JakePre)** and **[nxnative](https://github.com/seedds/nxnative)** | The first complete recipe I found for these controllers, matched to the console's own output ([#1349](https://github.com/seedds/nxnative/pull/1349)) |
| **101Leafy** | Measured which note each code plays on a real Switch 2 Pro Controller ([Fritchii #6](https://github.com/Frizti/Fritchii/pull/6)) |
| **[DanielZhangyc](https://github.com/DanielZhangyc/smbw-mobile)** | Microphone measurements that showed the controller goes higher than I'd allowed |
| **neo Luigi** | Got Switch 2 vibration commands flowing in Eglantine, which my test emulator learned from |
| **[TohruUehera](https://github.com/TohruUehera/NS2Pro-Bridge-Windows)** | NS2Pro-Bridge-Windows, for the Bluetooth timing |

## DualSense

| Who | What they gave us |
|---|---|
| **[Nielk1](https://gist.github.com/Nielk1/6d54cc2c00d2201ccb8c2720ad7538db)** and the DualSense community | How the adaptive triggers work, and that the vibration is really sound |
| **[egormanga](https://github.com/egormanga/SAxense)** | SAxense, which showed detailed vibration works over Bluetooth |
| **[ragnarok179](https://github.com/ragnarok179/Enhanced-PS5-DualSense-Haptics-Bridge)** | How to send vibration, triggers and speaker sound together over Bluetooth |
| **[Balemuni](https://github.com/Balemuni/pulse-of-time)** | Pulse of Time, which inspired adding small effects on top of a game's own rumble |

## Xbox, Steam and Flydigi

| Who | What they gave us |
|---|---|
| **[LiveHaptics](https://github.com/FamBoy32-dev/steam-controller-live-haptics)** | The audio stream inside the 2026 Steam Controller's grips |
| **[medusalix](https://github.com/medusalix/xone)** and **[atar-axis](https://github.com/atar-axis/xpadneo)** | Linux drivers that document how Xbox controllers vibrate, by cable and Bluetooth |
| **[mkaliaha](https://github.com/mkaliaha/openflydigi)** | OpenFlydigi, the protocol notes behind the Apex 5 support |
| **hckrman101** | The idea of sending only the newest value when Bluetooth gets crowded, from Hookshot |

## The ground it runs on

| Who | What they gave us |
|---|---|
| **Sam Lantinga, Valve and the [SDL](https://github.com/libsdl-org/SDL) contributors** | The library that talks to nearly every controller on PC |
| **Jean-Marc Valin, Koen Vos, [Xiph.Org](https://github.com/xiph/opus) and the Opus contributors** | The audio codec that carries sound to the DualSense speaker over Bluetooth |
| **gdkchan and the Ryujinx team, GreemDev and Ryubing** | The emulator where this project's first rumble code grew up |
| **The yuzu and Eden contributors** | The emulators most of today's Switch 2 work comes from |
| **Franseven, Frizti, zortos293 and Dark** | PokeDinner, Fritchii, Lichii and Dynamic FPS, which my test builds stand on |
| **[NotRexed](https://github.com/ItsNotRexed/Hookshot) and MagicBeanDev** | Hookshot and Longshot, where the C bridge first met a real game |

---

# The full record

The rest of this page is the careful version: what was copied, what was only read, what was built here, and under which license.

<details>
<summary><b>Technical notes: what each source provided, and what RenHDrum did with it</b></summary>
<br>

RenHDrum stands on the shoulders of open-source reverse-engineering and emulation pioneers. The fidelity, low latency, and physical nuance achieved in this engine are directly built upon the empirical measurements, protocol analyses, and public documentation contributed by the community:

1. **dekuNukem ([`Nintendo_Switch_Reverse_Engineering`](https://github.com/dekuNukem/Nintendo_Switch_Reverse_Engineering))**
   - **Foundation**: Decoded the standard 1-sample 7-bit dual-wave packet structure (`FormatOne28bit`), logarithmic frequency formula `round(log2(f / 10) * 32)`, 101-entry non-linear amplitude lookup table (`0x00`..`0x1FC0`), neutral stop packet (`00 01 40 40`), and Subcommand `0x10` protocol.
   - **RenHDrum Refinement**: Standardized into a zero-allocation 28-bit streaming encoder (`src/encoding/standard.rs`) with stop priority (`stop_priority`) handling on Linear Resonant Actuators (LRAs).

2. **Switchbrew Wiki Contributors ([`Joy-Con`](https://switchbrew.org/wiki/Joy-Con))**
   - **Foundation**: Documented `HidMotorData` bit-packing layouts (`VibrationAmFmPackTag`) across 8 four-byte frame configurations (`FormatZero`..`FormatThree7bit`), high-bit framing flags (`0x8080`, `0x8000`, `0x80`), `AmFmCodes` unpacking tables identifying code `24` (`0x18`) as a hold-state command, and `nn::hid::IHidServer` IPC vibration command structures (213, 214, 220).
   - **RenHDrum Refinement**: Developed real-time reverse packaging (5 ms Multi-Sample Planner in `src/encoding/amfm.rs` and `src/planner/amfm_planner.rs`) that dynamically selects optimal 1/2/3-sample frames per 15 ms window, with automatic sub-5-bit fallback (falling back to 1-sample 7-bit mode when amplitude drops below `SILENT_BELOW = 0.04`) so faint micro-vibrations stay audible.

3. **felipearmat ([`OGX-Mini-2026` PR #116](https://github.com/MegaCadeDev/OGX-Mini-2026/pull/116), fork of `wiredopposite/OGX-Mini`)**
   - **Foundation**: In PR #116 (`HdRumble.cpp` & `HdRumble.h`), uncovered the 5-bit logarithmic amplitude scale (`-0.5 * (code - 1)` with a `-0.84375` offset relative to the 7-bit peak index 100) and documented Steam UI haptic tick packets (`00 00 05 C0`). Referenced only; no code copied.
   - **RenHDrum Refinement**: Derived the exact energy compensation constant `CODE5_GAME_SCALE = 1.7947091` (2^0.84375) to strictly equalize perceived energy between 7-bit and 5-bit sample streams; conducted physical acoustic spectrogram measurements using close-proximity smartphone microphone analysis to experimentally decode frequency preset codes (`12..16` with steps -12..+12) and frequency jump step codes (`STEP_UP = 23`, `STEP_DOWN = 25` in `src/encoding/amfm.rs`).

4. **rei-github, ClearlyClaire ([Issue #11](https://github.com/dekuNukem/Nintendo_Switch_Reverse_Engineering/issues/11)) & CTCaer ([`jc_toolkit`](https://github.com/CTCaer/jc_toolkit))**
   - **Foundation**: 2018 oscilloscope measurements by `rei-github` confirming exponential amplitude decay `2^(-0.5 * (c - 1))` and alternative bit-layouts; real hardware packet captures by `CTCaer` validating `FormatThree7bit` framing.
   - **RenHDrum Refinement**: Engineered a 15 ms transient pulse synthesizer (`src/encoding/click.rs`) and the Crisp Notes algorithm (+3 dB attack / -3 dB sustain in `src/encoding/crisp_notes.rs`) providing snappy, instantaneous transient punch without muddying actuator response.

5. **Nielk1 ([DualSense Trigger Effect Gist](https://gist.github.com/Nielk1/6d54cc2c00d2201ccb8c2720ad7538db)) & DualSense Reverse-Engineering Community**
   - **Foundation**: Identified DualSense 4-channel 48 kHz USB Audio Class architecture (Channels 3–4 directly driving stereo Voice Coil Motors) alongside the standard HID rumble cancellation flag; decoded 10-zone bitpacking for Adaptive Triggers (`0x02`).
   - **RenHDrum Refinement**: Built a real-time 48 kHz haptics synthesizer (`src/dualsense/haptics.rs`) mapping low/high rumble bands to dual sine waves on Channels 3–4 with perceived intensity curve `x^0.5`, 0.8 output ceiling, 1-pole 4 ms smoothing (`DUALSENSE_SMOOTHING_MS`) to preserve crisp 5 ms transient edges, and automatic legacy HID rumble silencing.

6. **Sam Lantinga, Valve Corporation & SDL Contributors ([`libsdl-org/SDL`](https://github.com/libsdl-org/SDL))**
   - **Foundation**: Multi-platform HIDAPI architecture (`SDL_hidapi_switch.c`, `SDL_hidapi_rumble.c`, `SDL_hidapi_ps5.c`), full report 0x30 handshake, USB/Bluetooth routing, and low-latency audio output.
   - **RenHDrum Refinement**: Patched SDL2 input-dropping bug during rumble backlog, and created SDL3 patches (`integrations/sdl3/sdl3-patches/`) implementing Idle-Gated No-Queue, Write-After-Input (B1) for CYW20734 half-duplex bus collision avoidance, and 3-level Token Bucket rate limiting (B3) to prevent Bluetooth input lag spikes.

7. **Ryujinx Team (`gdkchan`), Ryubing (`GreemDev`), and Eden / Yuzu Contributors**
   - **Foundation**: HLE `Npad` / `hid` emulation service decoding in-game vibration telemetry into 5 ms `(FrequencyLow, AmplitudeLow, FrequencyHigh, AmplitudeHigh)` pairs, and foundational C# / C++ emulator runtime platforms.
   - **RenHDrum Refinement**: Drop-in integration via clean C ABI (`renhdrum.dll`).

8. **egormanga ([SAxense](https://github.com/egormanga/SAxense), https://apps.sdore.me/SAxense)**
   - **Foundation**: DualSense Bluetooth haptics report 0x32 layout (packet 0x11 + 0x12, s8 3 kHz PCM, CRC seed 0xA2).
   - **RenHDrum Refinement**: Engineered zero-allocation report packaging module (`src/dualsense/bt_haptics.rs`) and C ABI export (`renhdrum_dualsense_dsp_build_bt_report`) converting internal 48 kHz DSP output to 3 kHz s8 with 16:1 block averaging and Sony CRC32 checksum.

9. **Franseven ([`PokeDinner`](https://github.com/Franseven/PokeDinner))**
   - **Foundation**: Created PokeDinner 2.5.0 (`216b5034c6`), the baseline Switch 2 emulator testbed used for Brontide-NS2.
   - **RenHDrum Refinement**: Serves as the host emulator base for validating RenHDrum multi-controller HD Rumble on retail Switch 2 games.

10. **neo Luigi ([Eglantine PR #155](https://github.com/eglantine-emu/eglantine/pull/155))**
    - **Foundation**: Implemented genuine `nn::hid::IHidServer` command 214 (`SendVibrationValuesInMode`) dispatching (`2b413a46a2`, `465aa33077`), capturing guest Switch 2 vibration handles and values and forwarding them into the emulator core.
    - **RenHDrum Refinement**: Integrated command 214 routing into the Brontide-NS2 input layer, channeling vibration parameters directly into RenHDrum's `_half_` C ABI functions to eliminate hanging rumble loops and preserve parametric frequency response.

11. **samaBR85 ([`renhdrum-eden`](https://github.com/samaBR85/renhdrum-eden))**
    - **Foundation**: Created experimental patch adaptations porting RenHDrum into Eglantine and Lichii, captured independent in-game vibration traces for Switch 2 titles, and resolved Raw Input SDL deadlocks.
    - **RenHDrum Refinement**: Informed the Switch 2 amplitude scaling investigation and empirical calibration for per-controller piecewise response curves (`src/nx2.rs`).

12. **Frizti ([`Fritchii`](https://github.com/frizti)), zortos293 ([`Lichii`](https://github.com/zortos293/Lichii)), Dark ([`Dynamic FPS`](https://github.com/darkxex/dynamic-fps))**
    - **Foundation**: Created Fritchii v5.5, Lichii, and Dynamic FPS, providing specialized rendering and timing fixes for Switch 2 titles.
    - **RenHDrum Refinement**: Serves as the host emulator platform for validating RenHDrum HD Rumble in Switch 2 titles via Brontide-oot 1.0.1.

13. **NotRexed ([`Hookshot`](https://github.com/ItsNotRexed/Hookshot))**
    - **Foundation**: Created the Hookshot static recompiler for *Ocarina of Time* (Switch 2 Edition).
    - **RenHDrum Refinement**: Serves as the reference testbed for validating the Generic Recomp C Kit (`integrations/recomp-c/`), enabling turnkey zero-lag HD Rumble synthesis in native PC static recompilations.

14. **MagicBeanDev ([`Longshot`](https://git.magicbean.dev/MagicBeanDev))**
    - **Foundation**: Former Hookshot collaborators who created the Longshot static recompiler.
    - **RenHDrum Refinement**: Second real fork used to test the Generic Recomp C Kit; its lessons are in [recomp-games.md section 11](integration/recomp-games.md#11-lessons-from-the-longshot-totk-pc-recomp-dkb-pc-recomp-and-mkw-recomp-ports).

15. **ragnarok179 ([`Enhanced-PS5-DualSense-Haptics-Bridge`](https://github.com/ragnarok179/Enhanced-PS5-DualSense-Haptics-Bridge))**
    - **Foundation**: DualSense Bluetooth combined report `0x36` layout (`0x11` / `0x10` / `0x12` / `0x13`), Sony CRC32 seed `0xA2`, SetState speaker routing flags, and 10 ms / 480-sample Opus CBR 160 kb/s speaker framing (MIT License).
    - **RenHDrum Refinement**: Reimplemented in Rust inside `src/dualsense/bt_haptics.rs` and `src/dualsense/opus_codec.rs` with zero heap allocation on the packet path and a 2 s idle rest gate.

16. **Xiph.Org Foundation, Skype Limited, Jean-Marc Valin, Koen Vos & Opus Contributors ([`xiph/opus`](https://github.com/xiph/opus))**
    - **Foundation**: Reference `libopus` (`v1.5.2`, 3-Clause BSD License, [`vendor/opus/COPYING`](../vendor/opus/COPYING)).
    - **RenHDrum Refinement**: Vendored in `vendor/opus/` and statically compiled via `build.rs` using stack allocation (`USE_ALLOCA`) and fixed encoder state storage for DualSense Bluetooth speaker packets (`0x93`).

</details>

## Copied · Referenced · Built in this project

| Part | Copied (code or data) | Referenced (ideas, specs, measurements) | Built in this project | Evidence |
|---|---|---|---|---|
| HD Rumble 28-bit packet and frequency formula | - | dekuNukem: packet layout, `round(log2(f / 10) * 32)` | Zero-allocation encoder with stop priority | `src/encoding/standard.rs`, `docs/research/01` |
| Amplitude table `0x00`..`0x1FC0` (101 entries) | Copied (data) from dekuNukem's rumble data table | - | Binary-search lookup around it | `src/encoding/standard.rs` (`HD_AMP_THRESHOLDS`), `tests/guardrails.rs` |
| Multi-sample AM/FM formats and 5 ms planner | - | Switchbrew Wiki: bit-packing layouts, AmFmCodes tables | Planner that picks 1/2/3-sample frames per 15 ms window, with fallback | `src/encoding/amfm.rs`, `src/planner/amfm_planner.rs`, `docs/research/02` |
| 5-bit logarithmic amplitude scale | - | felipearmat, OGX-Mini PR #116 (no code copied) | Energy compensation constant `CODE5_GAME_SCALE = 1.7947091` | `src/encoding/amfm.rs`, `NOTICE` item 4 |
| Click pulse and Crisp Notes | - | rei-github oscilloscope measurements, CTCaer `jc_toolkit` captures | Click synthesizer and +3 dB / -3 dB transient shaping | `src/encoding/click.rs`, `src/encoding/crisp_notes.rs`, `docs/research/02` |
| Bluetooth pacing (Detailed 5 ms / Compatible + legacy 3 tiers), idle-gated writes, write-after-input | - | Behaviour of the SDL HIDAPI Switch driver; newest-sample fallback idea from Hookshot PR #1213 (no code copied) | Detailed 5 ms mode, Compatible fallback, token-bucket tiers, idle-gated no-queue writes, write-after-input | `tests/guardrails.rs`, `docs/research/03`, `docs/research/04` |
| DualSense USB audio haptics DSP | - | Nielk1 and the DualSense reverse-engineering community: 4-channel 48 kHz USB audio layout | The synthesizer itself (the DSP shared with Ryuhdr is also my own code) | `src/dualsense/haptics.rs`, `tests/golden_dualsense.rs`, `NOTICE` item 6 |
| DualSense Bluetooth haptics, report `0x32` | - | egormanga, SAxense: report layout only | Reimplementation in Rust, 48 kHz to 3 kHz conversion, CRC | `src/dualsense/bt_haptics.rs` (header comment: no SAxense code copied), `docs/research/05` |
| DualSense Bluetooth combined report `0x36` and speaker Opus `0x93` | - | ragnarok179, `Enhanced-PS5-DualSense-Haptics-Bridge` (MIT): report layout and 512→480 10 ms CBR 160 kb/s Opus framing | Reimplementation in Rust, `0x90` speaker flags, zero-allocation `opus_encode_float` + silence frame | `src/dualsense/bt_haptics.rs`, `src/dualsense/opus_codec.rs`, `NOTICE` item 16 |
| `libopus` (`v1.5.2`) | Copied (`vendor/opus/`, BSD-3-Clause) | - | Static build via `build.rs` (`USE_ALLOCA`), fixed encoder buffer | `vendor/opus/`, `build.rs`, `NOTICE` item 17 |
| Switch 2 command 214 IPC dispatching | - | neo Luigi (Eglantine PR #155): command 214 routing pattern | Adapted into Brontide-NS2 input driver to feed RenHDrum `_half_` C ABI | `docs/research/11`, `docs/integration/switch2-games.md` |
| Switch 2 testbed emulator | - | Franseven (PokeDinner 2.5.0): emulator core | Base emulator for Brontide-NS2 reference testbed | `docs/research/11`, `docs/integration/switch2-games.md` |
| Switch 2 IPC command names (213/214/220) | - | Switchbrew Wiki: command identifiers | Verified against Switchbrew documentation | `docs/research/11` |
| Switch 2 per-controller response curves & traces | - | samaBR85: Switch 2 traces and Lichii patch port | Piecewise transfer curves per controller | `src/nx2.rs`, `docs/integration/switch2-games.md` |
| Flydigi Apex 5 reports | - | mkaliaha (OpenFlydigi `PROTOCOL.md`, CC0-1.0) and SDL's Flydigi driver (zlib): command framing, rumble and force-trigger commands | Report builders, DualSense effect translation, motor and pacing measurements | `src/flydigi/mod.rs`, `docs/integration/flydigi.md`, `NOTICE` item 18 |
| Switch 2 Pro and Joy-Con 2 rumble samples | - | JakePre, nxnative #1349 (MIT): code law and strength limit; ndeadly: console recordings; DanielZhangyc, smbw-mobile (MIT): measured pitches; 101Leafy: first measured pitches | Encoder, and tests that compare it with the console recordings | `src/nintendo2/pro2.rs`, `docs/research/12` |
| C bridge on Linux | Adapted from dkb-pc-recomp (MIT OR Apache-2.0, SPDX line kept) | EdiBOI25, dkb-pc-recomp #699 | Extended `renhdrum_posix.h` with the calls the current bridge needs | `integrations/recomp-c/` |
| Steam Deck haptics | - | SDL's Steam controller structures (zlib) | Strength shaping and packets | `docs/integration/steam-deck.md` |
| SDL3 patches | Modifies SDL source (zlib) | - | The HD Rumble patches | `integrations/sdl3/sdl3-patches/` |
| Brontide hook patches | Modifies Eden source (GPL-3.0-or-later) | - | The RenHDrum hook patches | `integrations/brontide/` |
| Static recompilation C bridge | MIT OR Apache-2.0 / reference patch (GPL-3.0) | NotRexed (Hookshot v2.1.0): reference testbed | Generic recomp C bridge and Hookshot v2.1.0 reference patch | `integrations/recomp-c/`, `docs/integration/recomp-games.md` |
| Rumble data from games and DSP origins | Parts of the DSP logic, packet structures and state transitions (MIT, from Ryujinx via Ryuhdr; `NOTICE` item 1) | Ryujinx / Ryubing / Eden HID vibration services | Experimental runtime hook (reference only) | `reference/ryubing-hook/`, `NOTICE` item 1 |

### Sources referenced without copying code

| Source | License | How it was used |
|---|---|---|
| [SAxense](https://github.com/egormanga/SAxense) | MPL-2.0 | Report `0x32` layout only; code reimplemented |
| [nxnative](https://github.com/seedds/nxnative) | MIT | Switch 2 rumble code law and strength limit; code written from scratch |
| [switch2_controller_research](https://github.com/ndeadly/switch2_controller_research) | No license file | Console recordings, used as test values with credit |
| [smbw-mobile](https://github.com/DanielZhangyc/smbw-mobile) | MIT | Measured pitches only |
| [Pulse of Time](https://github.com/Balemuni/pulse-of-time) | GPL-3.0 | Idea only; the effects here are my own design |
| PadForge | License not checked; no code or text copied | Behaviour read only for the Steam Controller notes (`docs/research/08`); no code copied |


## Reusing RenHDrum

**Copying code** (Rust core, C header, patches): the license requires it. Keep the copyright line and the license text (MIT or Apache-2.0 for the core; zlib for the SDL3 patches; GPL-3.0-or-later for the Brontide patches). Under Apache-2.0, also keep the relevant parts of [`NOTICE`](../NOTICE).

**Copying or adapting the docs or website text** (research write-ups, tables, diagrams): CC BY 4.0 requires credit. Name Three-Dola, link to the source and to the license, and say if you changed it.

**Using ideas or measurements** (pacing levels, timings, findings in `docs/research/`): copyright does not cover ideas or facts, so credit is not legally required. It is still appreciated, and it helps others find the original measurements.

Example credit:

> Based on RenHDrum by Three-Dola (https://github.com/trzz1214/RenHDrum), research notes licensed under CC BY 4.0.

For academic or technical citations, use [`CITATION.cff`](../CITATION.cff) (GitHub shows a "Cite this repository" button).

This section is a plain-language summary, not legal advice; the license files are what count.
