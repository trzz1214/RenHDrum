# Longshot `4.3.1` + RenHDrum `0.9.2`: Changes Against Upstream

This page documents my packaged build **Longshot `4.3.1` - RenHDrum `0.9.2`** on top of upstream Longshot `v4.3.1` (`d5018a967`): 91 commits through `eeaac20b6`. It updates the [earlier `0.9.0` build (`911169a51`)](longshot-4.3.1-renhdrum-0.9.0-changes.md) with RenHDrum `0.9.2`, a separate **Game moments** toggle on DualSense, and a source packaging fix for `material_sounds.bin`.

| | |
|---|---|
| Upstream base | Longshot `v4.3.1` (`d5018a967`) |
| Packaged build commit | `eeaac20b6` (91 commits above `d5018a967`, 7 above `911169a51`) |
| Previous build of mine | `911169a51` (`4.3.1` + RenHDrum `0.9.0`, [history](longshot-4.3.1-renhdrum-0.9.0-changes.md)) |
| Core | RenHDrum `0.9.2` (`4c3bc2c2`, `RENHDRUM_VERSION` `0x000902`), compiled in from `third_party/renhdrum` |
| Extra runtime file | `SDL3.dll` `3.5.2` beside `Longshot.exe` (SHA-256 `8696294431be61b2e91ccfc3dda9378f50415f10a961c21dfa25b1a580566dbf`) |
| Package | `Longshot-4.3.1-RenHDrum-0.9.2-win64` package, `260.3 MB`, SHA-256 `35ab2ff2158eb11a05bceb4dd1ee56ceb37565d063c39c4125beaa3b1eed5e2e` |
| Source package | `Longshot-4.3.1-RenHDrum-0.9.2-source` package, `91.5 MB`, SHA-256 `b02a973d907a59b1f84a055cd631edde474bb82791fefa2d29e3e23b8c9314ff` |
| Date | 1 January 2027 |
| Credits | Longshot (GPL-3.0-or-later); RenHDrum core (MIT OR Apache-2.0) |

## 1. What changed since `911169a51` (`0.9.0`)

Commits between `911169a51` and `eeaac20b6`:

- `eddd821e3`: added the integration standard declaration file (`renhdrum-ghep.json`).
- `c4ea7a225`: removed the wading route from `game/mods/controller-speaker/src/sounds.ts`.
- `a848a1b3a`, `f58fbdb61`, `df596f037`, `802a9c208`: added a separate **Game moments** switch for DualSense (`dualsense_game_moments`, on by default, shown under **HD Haptics+** and hidden when `Vibration` is off or no DualSense is attached).
  - When **Game moments** is off on DualSense, synthesized moment effects are bypassed (`host/rumble_renhdrum.c` keeps the game's own sample and calls `rh_touch_reset_all_locked()`), pending sound detail waits up to `150 ms` (`PAD_TOUCH_FOLLOW_WAIT_NS`) for the game's own rumble (`rh_game_rumble_near`) using `wait_ms = 30` (`PAD_TOUCH_FOLLOW_HIT_MS`) and `fixed = 0.0`, trigger hooks still fire immediately, and the speaker gate opens only when the game rumbles (`host/pad_touch.h`, `host/pad_speaker.c`).
  - `game/mods/controller-speaker/src/main.ts` no longer ties controller-speaker routing to `rumble_effects`, and the `rumble_effects` help text now states it covers controllers other than DualSense (including Xbox One / Series trigger kicks).
- `eeaac20b6`: updated vendored `third_party/renhdrum` to `0.9.2` (`4c3bc2c2`, `0x000902`), updated `PROVENANCE.md`, `game/crates/renhdrum/Cargo.toml`, `Cargo.lock`, and `tests/repo/tests/renhdrum.rs`, and added a `.gitignore` exception so `third_party/renhdrum/src/dualsense/material_sounds.bin` is tracked in the source package (previously skipped by `*.bin`).

### Core `0.9.2` changes carried into this build

- Optional `bundled-opus` Cargo feature (enabled by default).
- Five moment FX kinds (`RENHDRUM_FX_MOMENT_CHARGE`, `SPLASH`, `CLOTH`, `BLAST`, `FIRE`, indices `35..39`) and the `RENHDRUM_FX_MOMENT` flag (`0x100u`) that keeps the high band on Xbox and Flydigi one-shots.
- The `recomp-c` bridge SDL audio-init fix in RenHDrum `0.9.2` does not apply to Longshot, because Longshot uses its own `host/rumble_renhdrum.c` instead of `renhdrum_recomp_bridge.c`.

## 2. Unchanged paths and reference notes

Controller paths, Steam Deck handling (original `VIB_DECK` path, unchanged from upstream `4.3.1`), Xbox One / Series four-motor triggers via `SDL3.dll` `3.5.2`, and the locked **HDrumble** menu layout carry over from the [`0.9.0` build page](longshot-4.3.1-renhdrum-0.9.0-changes.md).

## 3. Checks and what has not been hand-tested

- Package checks passed: `Longshot.exe --version` reports `4.3.1-renhdrum-0.9.2`, `release dry-run --clean` succeeded on the extracted package (510/510 units, 319/319 third-party objects), `check_third_party.py` passed (24 entries), `cargo test -p repo-checks --test renhdrum` passed (3/3), and `check-host.py --package` passed.
- **Not yet hand-tested on this `0.9.2` package (`eeaac20b6`):** no live playtest has been run on this exact build yet. Earlier `4.3.1` test builds were played by hand, including **Game moments** set to off on a DualSense. Experimental controller paths (Switch 2 Pro, Joy-Con 2, Flydigi Apex 5, Steam Controller 2026, DualShock 4, Xbox 360) still need owner feedback via the [controller test form](https://github.com/trzz1214/RenHDrum/issues/new?template=controller-test.yml).

## 4. Reference patch

- Reference patch (base `v4.3.1`, `d5018a967`, commit `eeaac20b6`, GPL-3.0-or-later, excluding `third_party/renhdrum/`, `controller-speaker.test.ts`, menu translations, and pictures): [`integrations/recomp-c/reference/longshot-reference.patch`](../../integrations/recomp-c/reference/longshot-reference.patch)
