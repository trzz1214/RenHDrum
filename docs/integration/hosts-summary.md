# Hosts Summary

One-page index of public projects that ship RenHDrum, checked on `2026-12-27` from public source and documentation (I have not run each project myself). A `*` after a controller name means the project marks it experimental. For the live filterable list, see [integrations.html](https://ryuhdr.threedola.workers.dev/integrations.html); for the machine-readable matrix used by repo checks, see [`docs/compatibility.json`](../compatibility.json).

Before integrating or upgrading your own host, read [`checklist.md`](checklist.md) and [`UPGRADING.md`](../../UPGRADING.md).

## Integrated projects (47)

| Project | Game / scope | Kind | RenHDrum | Default | Platforms | Controllers | Delivery / notes | Details |
|---|---|---|---|---|---|---|---|---|
| [Lichii](https://github.com/zortos293/Lichii) | Switch 2 emulator | emulator | `0.8.0` | off | Windows, Linux | DualSense (USB, Bluetooth), Switch 2 Pro*, Xbox One S*, Steam Controller 2026* | built from source, bundled; HD rumble (RenHDrum) in Controls, Rumble mode | [Brontide-NS2 1.7.0](brontide-ns2-1.7.0-changes.md) |
| [Eglantine](https://github.com/Eglantine-Community/Eglantine) | Switch 2 emulator | emulator | `0.5.0` | on | Windows, Linux, macOS | DualSense (USB, Bluetooth), Switch Pro, Joy-Con (pair), Xbox One / Series | bundled on Windows | — |
| [Veshiru](https://github.com/2archiver/Veshiru) | Switch 2 emulator | emulator | `0.5.0` | off | Windows | DualSense (USB, Bluetooth), Switch Pro, Joy-Con (pair), Xbox One / Series | bundled; Experimental (project reports no hardware test yet) | — |
| [Headchii](https://github.com/NNHeadPOV/Headchii) | Switch 2 emulator (Ocarina of Time) | emulator | `0.8.0` | off | Windows | DualSense (USB, Bluetooth), Switch 2 Pro*, Xbox One S*, Steam Controller 2026* | bundled; Experimental (project reports no hardware test yet) | — |
| [Fritchii-HDrum](https://github.com/byronlai99/Fritchii-HDrum) | Switch 2 emulator | emulator | `0.3.1` | on | Windows | DualSense (USB, Bluetooth), Xbox One / Series | bundled; Chinese interface | — |
| [Fortune's Eden (FEFW Stable)](https://github.com/TheSneakyBadger/FEFW-Stable-with-60-FPS-Patch) | Emulator for Fire Emblem: Fortune's Weave | emulator | `0.8.0` | off | Windows | Switch Pro, Joy-Con (pair), DualSense, Xbox One / Series, Steam Controller 2026 | bundled | — |
| [Greenhat-Lichii](https://github.com/K-code-AI/Greenhat-Lichii) | Switch 2 emulator | emulator | `0.2.1` | on | Windows | DualSense (USB, Bluetooth), Switch Pro, Xbox One / Series | copy the DLL yourself; Archived repository | — |
| [Longshot](https://git.magicbean.dev/MagicBeanDev/Longshot) | The Legend of Zelda: Ocarina of Time (Switch 2) | recomp | `0.8.0` | on | Windows, Linux | DualSense (USB, Bluetooth), speaker, triggers, Xbox One / Series, Switch Pro, Steam Controller 2026* | bundled | [0.6.0](longshot-0.6.0-changes.md) · [rh3](longshot-hd-haptics-plus-changes.md) · [4.1.0](longshot-4.1.0-changes.md) · [3.2.0 notes](longshot-3.2.0-notes.md) |
| [Hookshot](https://github.com/ItsNotRexed/Hookshot) | The Legend of Zelda: Ocarina of Time (Switch 2) | recomp | `0.4.0` | on | Windows, Linux | DualSense (USB), DualSense (Bluetooth)*, Xbox One / Series*, Switch Pro* | bundled | — |
| [Project ReLink](https://github.com/pixl27/ProjectReLink) | The Legend of Zelda: Ocarina of Time (Switch 2) | recomp | `0.7.1` | on | Windows, Linux | DualSense (USB, Bluetooth), speaker, triggers, Xbox One / Series, Switch Pro, Steam Controller 2026* | bundled | — |
| [Rekarina](https://github.com/hooxielooxie/Rekarina) | The Legend of Zelda: Ocarina of Time (Switch 2) | recomp | `0.7.1` | on | Windows, Linux | DualSense (USB, Bluetooth), speaker, triggers, Xbox One / Series, Switch Pro, Joy-Con (pair) | built from source, bundled | — |
| [Triforce](https://git.triforceproject.com/triforce/downloads/releases) | The Legend of Zelda: Ocarina of Time | recomp | `0.5.0` | on | Windows, Linux | DualSense (USB, Bluetooth), Xbox One / Series, Switch Pro, Joy-Con (pair), Steam Controller 2026* | bundled; Version read from a mirror, 10 Dec | — |
| [MasterSword](https://github.com/STS78721/OOT-MASTERSWORD) | The Legend of Zelda: Ocarina of Time | recomp | `0.7.1` | on | Windows | DualSense (USB, Bluetooth), speaker, Xbox One / Series, Switch Pro, Steam Controller 2026* | bundled | — |
| [LongshotVR](https://github.com/SqueezyLemonade/LongshotVR) | The Legend of Zelda: Ocarina of Time, VR | recomp | `0.5.0` | on | Windows, Linux | DualSense (USB, Bluetooth), Xbox One / Series, Switch Pro, Joy-Con (pair), Steam Controller 2026* | bundled | — |
| [Red Tunic](https://github.com/spacefarergames/RedTunic) | The Legend of Zelda: Ocarina of Time | recomp | `0.4.0` | on | Windows, Linux | DualSense (USB), DualSense (Bluetooth)*, Xbox One / Series*, Switch Pro* | bundled | — |
| [totk-sw2-recomp](https://github.com/conongnang/totk-sw2-recomp) | TotK (Switch 2) | recomp | `0.7.1` | on | Windows | DualSense (USB, Bluetooth), speaker, triggers, Xbox One / Series, Switch Pro, Steam Controller 2026* | bundled | — |
| [TotK Enhanced DualSense](https://github.com/tmateus7/totk-pc-recomp-EnhancedDualsense) | TotK (Switch 1) | recomp | `0.8.1` | on | Windows, Linux | DualSense (USB, Bluetooth), speaker, triggers, Switch Pro (USB, Bluetooth), Joy-Con (pair), Switch 2 Pro*, Steam Controller 2026*, Xbox One / Series, DualShock 4, Xbox 360 | downloaded by the installer; Separate build while the pull request to the original is open | — |
| [SkywardRecomp](https://github.com/Ramasanjaya22/SkywardRecomp) | The Legend of Zelda: Skyward Sword HD (Switch 1) | recomp | `0.7.2` | on | Windows, Linux (x86-64) | Switch Pro (USB, Bluetooth), DualSense (USB, Bluetooth), Xbox One / Series, Switch 2 Pro*, Steam Controller 2026* | inside the program; Player 1 only | — |
| [Inhale](https://github.com/mario-ttide/Inhale) | Kirby and the Forgotten Land (Switch 2) | recomp | `0.7.1` | on | Windows, Linux | DualSense (USB, Bluetooth), speaker, triggers, Xbox One / Series, Switch Pro, Steam Controller 2026* | bundled; Separate rumble per player | — |
| [Wondershot](https://github.com/Kendoismebutmaybenot/wondershot) | Super Mario Bros. Wonder (Switch 2) | recomp | `0.8.1` | on | Windows, Linux | DualSense (USB, Bluetooth), Xbox One / Series, Switch Pro, Joy-Con (pair), Steam Controller 2026* | bundled | — |
| [SuperWonders](https://github.com/vfjoo888/SuperWonders) | Super Mario Bros. Wonder (Switch 1) | recomp | `0.8.0` | on | Windows | DualSense (USB, Bluetooth) | bundled | — |
| [Super3D](https://github.com/vfjoo888/Super3D) | Super Mario 3D World (Switch 1) | recomp | `0.5.0` | on | Windows | DualSense (USB) | bundled | — |
| [SuperTreasure](https://github.com/vfjoo888/SuperTreasure) | Captain Toad: Treasure Tracker (Switch 1) | recomp | `0.5.0` | on | Windows | DualSense (USB) | bundled | — |
| [CaptainRecomp](https://github.com/CitrineEchoes/CaptainRecomp) | Captain Toad: Treasure Tracker (Switch 1) | recomp | `0.8.0` | on | Windows, Linux | DualSense (USB, Bluetooth), speaker, triggers, Xbox One / Series | bundled; Two players, separate rumble | — |
| [SuperstarsRecomp](https://github.com/Buguinha0202/SuperstarsRecomp) | Mario Party Superstars (Switch 1) | recomp | `0.5.0` | on | Windows | DualSense (USB) | bundled | — |
| [Super Odyssey PC Recomp](https://github.com/Simon3Sarkis/super-odyssey-pc-recomp) | Super Mario Odyssey (Switch 1) | recomp | `0.7.2` | on | Windows | DualSense (USB, Bluetooth), triggers, Steam Controller 2026* | copy the DLL yourself | — |
| [mkw-recomp](https://github.com/adriadam10/mkw-recomp) | Mario Kart World (Switch 2) | recomp | `0.5.0` | off | Windows | DualSense (USB, Bluetooth), speaker, Switch Pro, Xbox One S, Steam Controller 2026 | downloaded when turned on; Player 1 only | [0.5 → 0.7.2 upgrade](mkw-recomp-bridge-0.7-upgrade.md) |
| [MKWRecompMP](https://github.com/anarqz/MKWRecompMP) | Mario Kart World, online play | recomp | `same as mkw-recomp` | off | Windows | DualSense, Switch Pro, Xbox One S, Steam Controller 2026 | downloaded when turned on | — |
| [MKW Together](https://github.com/sinedgiveaways/mkw-remote-together) | Mario Kart World, remote play together | recomp | `0.5.0` | off | Windows | DualSense (USB, Bluetooth), Switch Pro, Xbox One S, Steam Controller 2026 | same as mkw-recomp | — |
| [MK8-online](https://github.com/Vnnc1/MK8-online) | Mario Kart 8 Deluxe (Switch 1) | recomp | `0.8.0` | off | Windows | DualSense (USB) | downloaded when turned on; Grips only, no speaker or triggers | — |
| [SPR-Recomp-Project](https://github.com/Elie-0066/SPR-Recomp-Project) | Splatoon Raiders (Switch 2) | recomp | `0.7.2` | on | Windows | DualSense (USB, Bluetooth), Switch Pro (USB, Bluetooth), Xbox One / Series | bundled; The project calls it experimental | — |
| [dkb-pc-recomp](https://github.com/Lucas-blip-png/dkb-pc-recomp) | Donkey Kong Bananza (Switch 2) | recomp | `0.7.2` | off | Windows, Linux | DualSense (USB, Bluetooth), speaker, triggers, Switch Pro, Xbox One / Series, Switch 2 Pro (USB)* | installed by the setup; F1, Controls, Detailed haptics | — |
| [smg2-pc-recomp](https://github.com/Lucas-blip-png/smg2-pc-recomp) | Super Mario Galaxy 2 (Switch 1) | recomp | `0.7.2` | off | Windows, Linux | DualSense (USB, Bluetooth), Switch Pro, Xbox One / Series | installed by the setup; Reaches the title screen only, not playable yet | — |
| [fefw-recomp](https://github.com/metrist38/fefw-recomp) | Fire Emblem: Fortune's Weave (Switch 2) | recomp | `0.6.0` | on | Windows | DualSense (USB, Bluetooth), speaker, Switch Pro (USB, Bluetooth), Switch 2 Pro (USB), Xbox One / Series | bundled | — |
| [EmblemWeave](https://github.com/XiONDiGiTaL/EmblemWeave) | Fire Emblem: Fortune's Weave (Switch 2) | recomp | `0.6.0` | on | Windows, Linux | DualSense, Switch Pro (USB), Xbox One / Series, Switch 2 Pro | bundled; Xbox and Switch 2 Pro are under advanced options | — |
| [Crest](https://github.com/Dittobyte/Crest) | Fire Emblem: Fortune's Weave (Switch 2) | recomp | `0.3.0` | on | Windows | DualSense (USB), Switch Pro | bundled | — |
| [ObeliskChamber](https://github.com/xinthefreefallxai/ObeliskChamber) | Fire Emblem: Fortune's Weave (Switch 2) | recomp | `0.3.0` | on | Windows | DualSense (USB), Switch Pro | bundled | — |
| [Witch Time](https://github.com/Zexyen/Witch-Time) | Bayonetta 3 (Switch 1) | recomp | `0.8.0` | on | Windows, Linux | DualSense, DualShock 4, Switch Pro, Switch 2 Pro, Xbox One / Series, Steam Controller 2026 | bundled | — |
| [Hotel Luigi](https://github.com/Zexyen/Hotel-Luigi) | Luigi's Mansion 3 (Switch 1) | recomp | `0.8.0` | on | Windows, Linux | DualSense (USB, Bluetooth) | bundled | — |
| [Moon River](https://github.com/Zexyen/Moon-River) | Bayonetta 2 (Switch 1) | recomp | `0.8.0` | on | Windows, Linux | DualSense (USB, Bluetooth) | bundled | — |
| [Affogato](https://github.com/Zexyen/Affogato) | Template for Switch game ports | template | `0.8.0` | on | Windows, Linux | DualSense (USB, Bluetooth) | bundled; Games built from it get RenHDrum on the DualSense | — |
| [AstralChain-PC](https://github.com/Puddz/AstralChain-PC) | Astral Chain (Switch 1) | recomp | `0.7.2` | off | Windows | Switch Pro, DualSense, Steam Controller 2026 | installed by the setup; The project calls it experimental | — |
| [Aionios Native](https://github.com/Puddz/Aionios-Native) | Xenoblade Chronicles 3 (Switch 2) | recomp | `0.8.0` | on | Windows | DualSense, Switch Pro, Xbox One / Series | bundled; Experimental (project reports no hardware test yet) | — |
| [FZFr](https://github.com/Mcm190/FZFr) | FAST Fusion (Switch 2) | recomp | `0.5.0` | off | Windows | DualSense, Switch Pro, Xbox One S, Steam Controller 2026 | DLL next to the game; Player 1 only | — |
| [FIFA Street 3 PC Recomp](https://github.com/Simon3Sarkis/fifa-street-3-pc-recomp) | FIFA Street 3 (Xbox 360) | recomp | `0.7.2` | unknown | Windows | DualSense | copy the DLL yourself | — |
| [Draconus Recomp](https://github.com/GnomeChimpsky/Draconus-Recomp) | Draconus: Cult of the Wyrm (Dreamcast) | recomp | `0.5.0` | off | Windows | DualSense (USB), speaker, triggers, Switch Pro, Xbox One / Series | bundled | — |
| [nxrs](https://github.com/ChrisColeTech/nxrs) | Tool that builds several Switch games | recomp | `0.5.0` | on | Windows, Linux | Switch Pro, Joy-Con (pair) | built into the program | — |

## Branches and forks (14)

These forks keep the RenHDrum integration of the project they are based on.

| Project | Game / scope | Based on | RenHDrum |
|---|---|---|---|
| [Zelda-OOT-Port](https://github.com/ZuanCrisp/Zelda-OOT-Port) | Ocarina of Time | Hookshot | `0.4.0` |
| [HookshotVR](https://github.com/SqueezyLemonade/HookshotVR) | Ocarina of Time, VR | Hookshot | `0.4.0` |
| [YeetShot](https://github.com/Yeetbot159/Yeetshot) | Ocarina of Time, Xbox Series and Windows | Longshot | `0.7.1` |
| [ARM Linux Longshot](https://github.com/seregasmith/ARM_Linux_Longshot) | Ocarina of Time, ARM | Longshot | `0.8.0` |
| [Lyra](https://github.com/morpheus-rx/Lyra) | Ocarina of Time | Longshot | `0.5.0` |
| [Longshot Intel Iris Xe](https://github.com/bbarrosdavi/Longshot-Intel-Iris-Xe) | Ocarina of Time, Intel GPUs | Longshot | `0.5.0` |
| [Hookshot-zh-CN](https://github.com/dyjx20004/Hookshot-zh-CN) | Ocarina of Time, Chinese | Longshot | `0.5.0` |
| [Rekarina (DLSS, HDR)](https://github.com/arnaudcouturier/rekarina) | Ocarina of Time | Rekarina | `0.5.0` |
| [Triforce Archipelia](https://github.com/drizztdourden08/triforce-archipelia) | Ocarina of Time randomizer | Triforce | `0.5.0` |
| [Willow Woods](https://github.com/zoider10-cmd/WillowWoods-Longshot-v1) | Ocarina of Time randomizer | Longshot | `0.7.2` |
| [PowerfulMoon](https://github.com/yngvifreyr1810/PowerfulMoon) | Super Mario Odyssey (Switch 1) | Super Odyssey PC Recomp | `0.7.2` |
| [SuperWondersX](https://github.com/byronlai99/SuperWondersX) | Super Mario Bros. Wonder (Switch 1) | SuperWonders | `0.7.2` |
| [SPR-Recomp-Project-X](https://github.com/byronlai99/SPR-Recomp-Project-X) | Splatoon Raiders (Switch 2) | SPR-Recomp-Project | `0.7.2` |
| [MK8-online Infinity](https://github.com/anarqz/MK8-online) | Mario Kart 8 Deluxe (Switch 1) | MK8-online | `0.8.0` |

## Other builds, native ports, and historical notes

These are **not** counted in the 47 integrated projects above:

| Project | Status | Notes / links |
|---|---|---|
| [Brontide](../../integrations/brontide/README.md) | Three-Dola Switch 1 reference build | Earlier Eden-based build (`0.5.0` bundled; HD Rumble Studio UI) |
| [Brontide-NS2](brontide-ns2-1.8.0-changes.md) | Three-Dola Switch 2 reference build | Lichii-based build (`1.8.0`, RenHDrum `0.9.1`) · history: [1.7.0](brontide-ns2-1.7.0-changes.md) |
| [Longshot (`4.3.1` - RenHDrum `0.9.2`)](longshot-4.3.1-renhdrum-0.9.2-changes.md) | Three-Dola Longshot reference build | Based on Longshot `v4.3.1` (RenHDrum `0.9.2`, DualSense Game moments toggle) · history: [4.3.1 (0.9.0)](longshot-4.3.1-renhdrum-0.9.0-changes.md) |
| [mkw-recomp (`0.1.29-renhdrum.3`)](mkw-0.1.29-renhdrum-0.9.1-changes.md) | Three-Dola Mario Kart World reference build | Based on `mkw-recomp` `v0.1.29` (RenHDrum `0.9.1`, sound-shaped haptics, reactive triggers, HDrumble menu in both interfaces) |
| RyuHDR | Native C# / SDL2 port | Implements the same HD Rumble pipeline without loading `renhdrum.dll` |
| `totk-pc-recomp` | PR #596 open (not merged upstream) | Current build notes: [0.6.0 (0.9.2)](totk-0.6.0-renhdrum-0.9.2-changes.md) · history: [0.6.0-rc4](totk-0.6.0-rc4-renhdrum-0.9.0-changes.md) · [0.6.0-rc2](totk-0.6.0-rc2-renhdrum-0.9.0-changes.md) · [0.5.1-rh070](totk-hd-haptics-plus-changes.md) · [0.5.2+renhdrum.1](totk-recomp-0.5.2-renhdrum.1-changes.md) |
| `Fritchii` | PR #4 open (not merged upstream) | Not listed as integrated |
| `SpaceAnimalsRecomp` | PR #127 closed (not merged) | Historical notes: [1.3.1-renhdrum.1](starfox-spaceanimals-1.3.1-renhdrum-changes.md) |
| [Recompia](recompia-changes.md) | Developer guide | Guide for adding RenHDrum (`0.7.2` snapshot); no PR opened |

Projects that only reuse ideas or code (`Dozer`, `Guarana`, `nxkit`, `Metroid Dread Recomp`, `Faceship`, `KytyPS5-Native`, `primerecomp`, `NX2navi`, `PS5_Mariachii`, `hwaoi-recomp`, `renhdrum-eden`) are intentionally not listed as integrated.

## How to read a row

- **RenHDrum** is the core version reported in the project on the checked date (`same as mkw-recomp` means it pulls the same library as upstream `mkw-recomp`).
- **Default** is `on`, `off`, or `unknown` based on public code/docs.
- **Details** link to historical `*-changes.md` pages kept as reference records; they describe specific builds and commits, not every project in the row.
- Some upstream projects mark support experimental without hardware reports. If you test one on real hardware, please send a note via the [controller test form](https://github.com/trzz1214/RenHDrum/issues/new?template=controller-test.yml).
