# Longshot `4.1.0` + RenHDrum 0.8.0: Changes Against Upstream

> Applies to Longshot `4.1.0` and RenHDrum `0.8.0`, kept as history.

This page lists what my "Longshot 4.1.0 - RenHDrum 0.8.0" build changes on top of upstream Longshot `v4.1.0` (`73526462e`): 33 commits, 102 files. Everything is broken down by feature so the Longshot developers can take whatever fits and skip the rest. The full list is `git log --oneline v4.1.0..<branch>` in my fork.

| | |
|---|---|
| Version string | `longshot-builder v4.1.0-renhdrum-0.8.0` (title screen: "Longshot 4.1.0 - RenHDrum 0.8.0") |
| Core | RenHDrum `0.8.0`, commit `46c07a1`, built into the executable (static) |
| Fork HEAD | `94a869899` |
| Tested by hand | Played through on Windows 11 |

Upstream `4.1.0` carries RenHDrum `0.7.1`. Get the build from the [website download section](https://ryuhdr.threedola.workers.dev/#download).

---

## 1. RenHDrum 0.8.0 core, built in

- **What it does:** Replaces the built-in `0.7.1` core with `0.8.0`: the effects engine (`fx/`), Xbox trigger kicks, two-motor pads, the new Mode 2 curve for the Switch Pro Controller.
- **Main files:** `third_party/renhdrum/` (`src/ffi.rs`, `PROVENANCE.md`), `tests/test_renhdrum.py`.
- **Commits:** `edf51e412` (`0.7.2` step), `6b9964be2` (`0.8.0`, `c19a387`), `e80530099` (`0.8.0`, `46c07a1`; only `src/ffi.rs` differs).
- **How to turn off:** There is no separate switch; `HOS_RUMBLE_BACKEND=hd` stops using RenHDrum (rumble as upstream).
- **Recommendation & dependencies:** **Recommended**; the rest of this page builds on it.

## 2. HD Haptics+ situation effects for Ocarina of Time

- **What it does:** Adds synthesized effects the game never sends, chosen by what is happening to the player: Hookshot / Longshot, Hammer, bow, high falls and landings, taking a hit, healing, low health (red light bar on DualSense at one heart or less), shield block, a sword hit landing, bombs, rain (4 s showers), the Ocarina (5 notes), and "let go to cancel Hookshot" (off by default, as upstream).
- **Also in this commit group:** a DualSense trigger-force bar (`dualsense_trigger_strength`, default 100 %), trigger force by held item (Hookshot 100, Hammer 75, others 50), **Softer hookshot** (`softer_hookshot`, off by default: half the body rumble when firing the Hookshot / Longshot), **squeeze to fire** (`hookshot_deep_fire`), **let go to cancel** (`hookshot_cancel`).
- **Menu:** a **HD Haptics+** page under Controls that follows the connected pad, a **Reset to recommended** button, and a status line ("On · <pad>", or "On · not this pad"). A developer switch `HOS_FX_TEST` adds a small haptics test menu (F1 / F2 / F3) for test builds.
- **Main files:** `game/crates/game-core/src/fx.rs`, `fx_tap.rs`, `fx_test.rs`; `game/crates/longshot-game/src/fx.rs`; `game/crates/api/src/services/actors.rs` (tracking source split `WATCH_FX` / `WATCH_API`), `guard.rs`; `host/rumble_renhdrum.c`, `host/rh_fx_mix.h`; `game/mods/controls/mod.toml`, `game/mods/menu/`; tests `tests/rh_fx_mix_test.c`, `tests/test_rh_fx_mix.py`.
- **Commits:** `22091f11a`, `28b1af898`, `1cbccd4b0`, `d896b406f`, `45cdac9dc`, `73c6f5234`, `a80ce99da`, `fa730e171`, `77937c80e`, `657453caf`, `bbc0f9647`, `36f146fcc`, `4253b7ab0`, `35fe7f0f7`, `1df1eb1d4`, `2aa23ef71`, `45c9476d1`, `ad742ff7d`, `491472de8`; menu: `7d4761e0d`, `607b8eaca`, `6ad45b446`, `ffe6a8a34`, `97b197963`, `718fb38b8`.
- **How to turn off:** Controls › **HD Haptics+** (`rumble_effects`, on by default). Off leaves only the game's own rumble, and the item-based trigger force goes off too. **Softer hookshot** and the trigger strength can be set on their own.
- **Recommendation & dependencies:** **Optional** (game-specific layer). Needs the `0.8.0` core (section 1). See [hd-haptics-plus.md](hd-haptics-plus.md#7-synthesized-effects-renhdrum_fx_) for the effects API.

## 3. New pads: Xbox triggers, DualShock 4, Xbox 360

- **Xbox One / Series trigger kicks:** while LT / RT is held and the game hits hard, the trigger motors give a short Sharp / Heavy / Boom kick that follows the game's rumble (effects included). The level is `0` when HD Haptics+ is off, in menus, loading screens and the Ocarina, and while paused. Files: `host/rumble_renhdrum.c` (`rh_xbox_triggers`, `rh_xbox_poll`), `host/pad_sdl.c`. How it works: [xbox.md, section 10](xbox.md#10-trigger-kicks-by-situation-four-motor-pads).
- **DualShock 4 and Xbox 360, two motors:** recognised from the SDL gamepad type (`VIB_PAD_DS4`, `VIB_PAD_X360`, `VIB_RH_TWO` in `host/vibration.h`) and run through RenHDrum with two motors. Menu labels "On · DS4" and "On · Xbox 360"; the Test vibration row reads "Two motors (RenHDrum)". How it works: [xbox.md, section 9](xbox.md#9-two-motor-pads-xbox-360-dualshock-4).
- **Commit:** `ff80d76eb`. **Tests:** `tests/rh_fx_mix_test.c`, `tests/test_vibration_pick.py`, `rows_data_tests.rs`.
- **How to turn off:** HD Haptics+ for the trigger kicks; `HOS_RUMBLE_BACKEND=motors` (every pad rumbles with the plain SDL motors as upstream) or the Vibration row of the menu.
- **Not changed:** Switch 2 Pro Controller over Bluetooth stays as upstream `4.1.0`.
- **Recommendation & dependencies:** **Optional**. Needs the `0.8.0` core.

## 4. Saves next to the executable, carried over from the Launcher

- **What it does:** Upstream `4.1.0` already puts the profile next to the executable (`default_profile_for`). I add one more source: the Launcher's default profile (`%LOCALAPPDATA%\Longshot\data\profiles\default\saves`, plus its `settings.ini` into `settings/settings.ini`). It is copied once, only when the new profile has no saves yet, never overwrites, and logs `saves: copied from <path>`.
- **Main files:** `builder/crates/build-driver/src/play.rs` (`earlier_saves`, `carry_saves`). Commit `cfe96bd16`. Test: `the_launchers_default_profile_saves_are_carried_with_its_settings`.
- **How to turn off:** Not needed. To skip it, create the `profile\saves` folder with a file in it first.
- **Recommendation & dependencies:** **Optional**.

## 5. One upstream commit pulled in after 4.1.0

- `235dd6b8e` is a cherry-pick of upstream `8f6693fae` (#3568): the game builds on Windows again (the `longshot-game` build script reads `content` without going through `host-sys`). Files: `game/crates/content/*`, `longshot-game/Cargo.toml`, `tests/test_build_scripts_host.py`. When the fork is rebased on a newer upstream this commit drops out by itself.

## 6. Fork-only items (not intended for upstream)

- `0ce196100` **disable self-update and upstream telemetry, point issues to RenHDrum:** `assets/addresses.ini` has `crash_reports` / `perf_reports` empty, `crash/src/build_report.rs` `ADDRESS = ""` (with a test), `after.rs` loses the "Send report" button, and `ISSUE_URL` / `ISSUE_FORM` / `ISSUES` point to `github.com/trzz1214/RenHDrum/issues`. To undo it, `git revert` it or restore those files from `v4.1.0`.
- `94a869899` **display name "Longshot 4.1.0 - RenHDrum 0.8.0":** `gpu/vk/vk_progress.h` (`version_text`), `vk_stats.cpp`, `tests/test_startup_progress.py`.
- I kept the `magicbean.dev` links on purpose (build-tool download, help, `fetch`); they send no data.

---

## Related pages

[hd-haptics-plus.md](hd-haptics-plus.md) · [xbox.md](xbox.md) · [recomp-games.md](recomp-games.md) · earlier Longshot notes: [rh3 HD Haptics+](longshot-hd-haptics-plus-changes.md), [v3.2.0-rh2](longshot-0.6.0-changes.md)
