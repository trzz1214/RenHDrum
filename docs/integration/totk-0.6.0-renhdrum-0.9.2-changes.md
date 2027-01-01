# `totk-pc-recomp` `0.6.0` + RenHDrum `0.9.2`: Changes Against Upstream

This page documents my packaged build **`totk-pc-recomp` `0.6.0+renhdrum.1`** on top of upstream `totk-pc-recomp` `v0.6.0` (`4d502eaa`): 79 commits through `13336ee2`. It replaces my `0.6.0-rc4-renhdrum.3` build (`a8499247`) with the final `v0.6.0` base, RenHDrum `0.9.2`, patched `SDL3.dll`, the DualSense **Game moments** switch, and moment rumble for other controllers.

| | |
|---|---|
| Upstream base | `totk-pc-recomp` `v0.6.0` (`4d502eaa`) |
| Packaged build commit | `13336ee2` (79 commits above `4d502eaa`, 62 above `f380d1b5`) |
| Previous builds of mine | `0.6.0-rc4-renhdrum.3` (`a8499247`) and `.2`, on top of `0.6.0-rc4-renhdrum.1` (`f380d1b5`, [documented here](totk-0.6.0-rc4-renhdrum-0.9.0-changes.md)) |
| Core | RenHDrum `0.9.2` (`4c3bc2c2`, `RENHDRUM_VERSION` `0x000902`), bundled `renhdrum.dll` SHA-256 `463a5c9b4d1b791854e0681dcde3af4078f2801723b23c393d7208d31de8667b` |
| Bundled SDL | Patched `SDL3.dll` `3.4.20`, SHA-256 `7aeb8a688463f536503fcb8e73156fa487805e3ff4ccc594e1e72d2e8a6b5c83` |
| Setup package | `TotK-Setup-0.6.0-renhdrum.1-windows` package, `151.3 MB`, SHA-256 `cf4a6f3dd1f855e34f49136aa714d8c9facfa39859d92b60a776247acaa286f6` |
| Game update requirement | Game update **`1.4.3`** is required for the new rumble features |
| Date | 1 January 2027 |
| Credits | `totk-pc-recomp` (MIT); RenHDrum core (MIT OR Apache-2.0) |

## 1. What changed since `0.6.0-rc4-renhdrum.1` (`f380d1b5..13336ee2`)

The audio-silence fix and the updated HDrumble menu and speaker defaults already shipped in `0.6.0-rc4-renhdrum.2` and `.3`. The rest is new in this package.

- **Final `v0.6.0` upstream base:** merged upstream `v0.6.0-rc5` (`eca9189a`) and `v0.6.0` (`934ff4c1`, base tag `4d502eaa`).
- **Fixed ~21-minute audio silence (`a8499247`):** when a wired DualSense had no Windows speaker device, the bridge called `hos_sdl_init(0x10)` on every retry; SDL counts those calls in 8 bits and restarted audio on the 256th call. The bridge now starts SDL audio once.
- **Patched `SDL3.dll` `3.4.20` and Xbox hint (`3b3822f3`, `4a384829`):** bundles `0001-hdrumble.patch` and `0002-hdrumble-idle-write.patch` (`tools/build_sdl.py`, `tools/sdl3-patches/`) for Switch Pro Bluetooth pacing, and sets the Xbox trigger hint before the settings window starts SDL.
- **Updated HDrumble menu and speaker defaults (`e784e622`, `e54bb213`, `283fac88`, `a43748e6`):** switched to vector controller art (`runtime/ui/hd_pad_art.inc`, `runtime/ui/tab_hd_rumble.cpp`), fixed a game-memory read in the settings window when a DualSense is attached, lowered default **Speaker volume** from `100 %` to `50 %`, and removed horse spurs from the controller speaker.
- **Separate DualSense Game moments switch (`2ed5ea7b`, `228878f8`):** adds `moments_ds` (`TOTK_DS_MOMENTS`, on by default, shown under **HD Haptics+** in `runtime/ui/hdrumble_rows.c`). Turning it off clears queued effects, rain drops, and spurs, limits DualSense to the game's own rumble with its sound detail (`TOTK_TOUCH_FOLLOW_CAP`, `TOTK_TOUCH_FOLLOW_HIT_MS = 30`), and plays speaker audio only when the game rumbles.
- **Moment FX for other controllers and water/charge updates (`014aefac`, `a6cede60`, `4d829339`, `04c28d8f`, `90efa4ec`, `5f2980ec`):**
  - Switched moment effects to core `0.9.2` kinds (`RENHDRUM_FX_MOMENT_CLOTH`, `CHARGE`, `SPLASH`, `BLAST`, `FIRE`) and flagged high-band moments with `RENHDRUM_FX_MOMENT` so Xbox and Flydigi keep their high band while unflagged rain drops stay silent on rotary motors.
  - Removed continuous wading rumble and added a gated first water step (`TOTK_FX_WATER_STEP`, `1200 ms` gap) with two-level water entries.
  - Switched charge ready to `RENHDRUM_FX_MOMENT_CHARGE` on other controllers and a smooth 660 ms sound-driven swell curve on DualSense.
- **RenHDrum `0.9.2` bump (`13336ee2`):** updated `runtime/renhdrum.h` (`0x000902`), `runtime/renhdrum_recomp_bridge.c` (`"0.9.2"`), `tools/make_release.py` (pinned locked DLL SHA-256), `THIRD_PARTY_NOTICES.md`, and `tools/renhdrum-install.txt` (DualSense **Game moments** note).

## 2. Checks and what has not been hand-tested

- Automated checks passed: `totk_fx_check`, `totk_touch_check`, `totk_trigger_check`, `trigger_strength_check`, `audio_cat_check`, `pad_family_check`, `settings_doc_check`, `fx_bridge_check`, `check-host.py --package`, `totk.exe --selftest` (`0 failures`), and all four `--probe-*` checks (`kernel`, `vkexec`, `nvn-tex`, `shader`) on the executable built from the package.
- **Not yet hand-tested on this `0.9.2` package (`13336ee2`):** no live playtest has been run on this exact package. The moment rumble, water entry and charge swell were played in the game on earlier test builds. Turning **Game moments** off, and the Xbox, Flydigi, Switch 2 Pro and Steam Controller (2026) paths, still need live testing.

## 3. Reference patch

- Reference patch (base `v0.6.0`, `4d502eaa`, commit `13336ee2`, MIT): [`integrations/recomp-c/reference/totk-reference.patch`](../../integrations/recomp-c/reference/totk-reference.patch)
- Earlier `v0.5.1` patch (kept as history): [`integrations/recomp-c/reference/totk-0.5.1-reference.patch`](../../integrations/recomp-c/reference/totk-0.5.1-reference.patch)
