# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.9.3] - 2027-01-02

**Hosts on the shared `recomp-c` bridge must replace the DLL and the bridge files together.** With a bridge from `0.9.0` to `0.9.2` and this DLL, the reactive triggers of an Xbox One / Series pad are silent unless the player has a saved `xbox_trigger_rumble=1` or turns Trigger rumble on.

### Changed
- `xbox_trigger_rumble` is off by default: on an Xbox One / Series pad the two grip motors now play all of the game's rumble, as on a DualShock 4 or an Xbox 360 pad. `RenHdcStore` therefore gives `xbox_trigger_rumble_off = true` until the option is turned on; a saved `xbox_trigger_rumble=1` keeps trigger rumble on.
- `xbox_reactive_triggers` no longer depends on `xbox_trigger_rumble` (its `requires_row` is `xbox_enabled`), and stays on by default.
- `recomp-c` bridge: with trigger rumble off, a four-motor Xbox pad uses the two-motor converter (`renhdrum_xbox_rumble_create_motors(bt, 2)`), so trigger pulses play in the grips. The reactive triggers follow `xbox_reactive_triggers` alone: they also work without `rh_fx_enable(1)`, like the DualSense's. **Hosts must copy the new `renhdrum_recomp_bridge.c`.**
- The `xbox_trigger_mix` row (Direct mode only) is labelled "Trigger rumble strength": two rows were both called "Trigger rumble".

## [0.9.2] - 2027-01-01

### Added
- `bundled-opus` Cargo feature (enabled by default, existing builds unchanged) so Rust hosts that already link their own libopus can build with `default-features = false`.
- `tools/check-host.py`: added read-only `--package <dir|zip>` (optional `--dll-sha256 <hex>`) and `--source` checks (`sdl-patch`, `dll`, `game-audio`, `pad-hints`, `audio-once`, `dll-path`) with `OK|WARN|FAIL|NOTE` output and `renhdrum-host.json` / `--exceptions` support.
- Synthesized FX moment kinds and true-strength flag: `RENHDRUM_FX_MOMENT_CHARGE` (`35`), `RENHDRUM_FX_MOMENT_SPLASH` (`36`), `RENHDRUM_FX_MOMENT_CLOTH` (`37`), `RENHDRUM_FX_MOMENT_BLAST` (`38`), and `RENHDRUM_FX_MOMENT_FIRE` (`39`) with no repeat decay (`T2`/`T2`/`T2`/`T3`/`T3`), bringing `RENHDRUM_FX_KIND_COUNT` from `35` to `40`, backed by new `Linear` and `DecayAm` envelopes. OR `RENHDRUM_FX_MOMENT` (`0x100u`) into `kind` in `renhdrum_fx_play` / `renhdrum_fx_play_curated` to skip the `0.5 + 0.5 * (-front)` attenuation (always active for kinds `35` and above; other unknown high bits return `RENHDRUM_ERR_INVALID_ARG`). Unflagged kinds `0..34` keep their existing behavior.

### Changed
- `RENHDRUM_FAMILY_XBOX` and `RENHDRUM_FAMILY_FLYDIGI` now keep the high band of synthesized FX one-shots marked as moments (`RENHDRUM_FX_MOMENT` or kinds `35` and above). Unflagged legacy kinds `0..34`, continuous layers, and `renhdrum_fx_tone` still drop the high band as before.
- `recomp-c` bridge: synthesized effects (`rh_fx_*`) now run in Xbox Direct mode (`xbox_mode = 1`) as well, mixing from the unshaped game sample (`rh_fx_game_raw`) before calling `renhdrum_xbox_direct_push` and recreating `RenHdcFx` when switching between RenHDrum and Direct modes.
- `recomp-c` bridge: synthesized effects (`rh_fx_*`) now also route to Steam Controller 2026 grips via `RH_FX_STEAM` (`RENHDRUM_FAMILY_STEAM`), mixing from the shaped game sample (`rh_fx_game`) under `rh_sv_lock` (including `rh_sv_tone` when active) while excluding Steam Input stand-in pads and guarding against detached handles. Not yet hand-tested on hardware with effects.

### Fixed
- `recomp-c` bridge: the game no longer goes silent after about 21 minutes when a wired DualSense is connected but Windows shows no speaker for it. The bridge asked the host to start SDL audio (`hos_sdl_init(0x10)`) on every retry; SDL counts those calls in 8 bits, so the 256th one made SDL restart audio and closed the game's own stream. The bridge now starts SDL audio once for all pads and keeps it, with at most 32 tries if the host reports a failure. The 2 s and 5 s retries are unchanged. **Hosts must copy the new `renhdrum_recomp_bridge.c` and rebuild: replacing only `renhdrum.dll` does not fix this.** The host template and the DKB and TotK reference patches now also keep a single SDL audio init.

### Docs
- Added `docs/integration/rust-host.md` covering the `renhdrum` crate on crates.io and `default-features = false`, and linked it from `README.md`, `docs/integration/README.md`, and `src/lib.rs`.
- Documented the separate DualSense **Game moments** toggle across `docs/integration/`, updated `docs/research/14-rumble-that-means-something.md`, and added guidance for authoring moments on non-DualSense controllers in `docs/integration/haptic-profiles.md` plus `check-host.py` usage in `docs/integration/checklist.md` and `docs/integration/check-host-action.yml`.
- Refreshed `integrations/recomp-c/reference/longshot-reference.patch` (`v4.3.1` to `eeaac20b6`) and `totk-reference.patch` (`v0.6.0` to `13336ee2`, keeping the earlier `v0.5.1` patch as `totk-0.5.1-reference.patch`), and added `docs/integration/longshot-4.3.1-renhdrum-0.9.2-changes.md` and `docs/integration/totk-0.6.0-renhdrum-0.9.2-changes.md`.

## [0.9.1] - 2026-12-30

### Added
- Game-reported drift charge tier for `RENHDRUM_ITEM_KART`: `renhdrum_trigger_director_racing_charge(d, level)` (and optional `recomp-c` bridge wrapper `rh_trigger_racing_charge(level)`). Pass `0..3` to drive Mini/Super/Ultra drift tiers from real game events instead of the internal timer (`> 3` clamps to `3`; `< 0` restores timer mode). Reporting while not drifting is treated as `0`, and releasing R2, stopping, leaving the race, or `reset()` resets the tier to `0` while keeping game-reported mode active.
- Game-reported collision source for `RENHDRUM_ITEM_KART`: `renhdrum_trigger_director_racing_impact(d, level)` (and optional `recomp-c` bridge wrapper `rh_trigger_racing_impact(level)`). Pass `0` to disable rumble-spike collision guessing, `> 0` to jolt every currently held trigger immediately (`300 ms` cooldown), or `< 0` to restore rumble-spike guessing.

### Changed
- `TriTrigger` (`renhdrum_tri_trigger_note_action`) now automatically detects hold-to-run games (such as racing games where accelerate is held almost continuously): once another button is held over 3/4 of the time (12 s net held, decay 3x when released, kept up to 90 s), action muting stops, the five rumble thresholds are scaled by `0.7` so light bumps trigger too, and the music filter turns off until released long enough to return to 0. Short-press games are unchanged, and hosts keep calling the API as before.
- In game-reported drift charge mode (`renhdrum_trigger_director_racing_charge` with `level >= 0`), R2 now holds a constant light `Feedback` (`start = 2`, `strength = 1`) instead of ramping strength with steer/tier, and each newly reached higher tier emits one `40 Hz`, `60 ms` `Vibration` jolt (`amp = 4 / 6 / 8`; Xbox RT impulse `0.20 / 0.32 / 0.45`). This only takes effect when the game reports drift tiers; timer mode is unchanged.
- In the firm force set (`renhdrum_tri_trigger_set_force_set(h, 1)`), sharp hits now emit a `50 ms` full-travel `Feedback` push (strength `8`, mode `0x21`) instead of a `70 ms` `Vibration` shake, matching `PRESET_KNOCK`. This applies to every host that enables the firm force set (including the shared `recomp-c` bridge); heavy hits, explosions, the standard force set, and Xbox trigger output are unchanged.

### Fixed
- `recomp-c` bridge: `trigger_strength` (`0–125 %`, `0` = Off) and `trigger_sensitivity` (`Low|Normal|High`) were previously ignored by the shared bridge (which stayed on the standard trigger force set and never scaled reactive trigger kicks). The bridge now enables the firm force set (`renhdrum_tri_trigger_set_force_set`), applies `trigger_strength` once right before sending via `renhdrum_trigger_scale_force` / `renhdrum_trigger_scale_xbox`, updates `trigger_sensitivity` live on all active triggers, migrates legacy `dualsense_trigger_strength` / `flydigi_triggers` keys (`rh_migrate_trigger_strength`), and exposes `rh_trigger_test_start()` so a host Test button pulses held triggers. Older cores lacking the four optional exports continue to work as before.

## [0.9.0] - 2026-12-29

### Added
- Shared trigger strength and sensitivity controls: option rows `trigger_strength` (index 47, `0..=125 %`, step `25`, default `100`, `0` = Off) and `trigger_sensitivity` (index 48, `Low|Normal|High`, default `1`, tier `1`, requires `47`), both covering DualSense, Xbox and Flydigi (`DS | XB | FLY`), bringing `renhdrum_options` to `49` rows. Backed by `renhdrum_trigger_scale_force` (scales 11-byte DualSense trigger effect force in-place or out-of-place, `0..=125 %`), `renhdrum_trigger_scale_xbox` (scales Xbox trigger levels preserving `655` grid steps), `renhdrum_tri_trigger_set_force_set` (`0` = standard, `1` = firm `5/6, 6, 7`), and `renhdrum_tri_trigger_set_sensitivity` (`0` = Low `1.4x`, `1` = Normal `1.0x`, `2` = High `0.7x` on sharp/impact/heavy thresholds only).
- Flydigi Apex 5 series (`37D7:2501`; experimental, by [victoria4dx](https://github.com/victoria4dx) in PR #26, tested on their pad and not by me): `renhdrum_flydigi_rumble_report` (two grip motors, fed by the two-motor mapper), `renhdrum_flydigi_trigger_report` (translates every adaptive trigger effect of the core to the pad's force triggers), `renhdrum_flydigi_info_request` / `renhdrum_flydigi_is_apex5`, and `RENHDRUM_FAMILY_FLYDIGI` in `renhdrum_device_classify`. Guide: `docs/integration/flydigi.md`; Windows example: `examples/c/flydigi_apex5.c`. New macros: `RENHDRUM_FLYDIGI_VID`, `RENHDRUM_FLYDIGI_PID_APEX5`, `RENHDRUM_FLYDIGI_REPORT_SIZE`.
- `recomp-c` bridge (experimental, same author): the Apex 5 is recognised by its USB id and driven as a two-motor pad with 20 ms pacing and four times the grip strength of an Xbox pad (`RENHDRUM_FLYDIGI_GRIP_GAIN`, ignoring `xbox_enabled` and `xbox_strength`, still scaled by `gain`). Its force triggers follow the trigger director, presets and rumble-following effects wired through `flydigi_triggers` (now marked `RENHDRUM_OPT_LEGACY` and replaced by `trigger_strength` in new hosts) instead of the `dualsense_*` rows. When both DualSense and Apex 5 are plugged in, the shared trigger director's strength follows DualSense while `Off` and `Rumble only` remain per-pad. Works wired and over the 2.4 GHz receiver (trigger commands the pad does not acknowledge are repeated); with two Apex 5 pads connected the triggers stay off. The triggers need Windows; on Linux only the grips are driven. DualShock 4 now follows `ds4_enabled` and `ds4_strength` instead of `xbox_enabled` and `xbox_strength` (re-set it on the DualShock 4 rows if you adjusted it through the Xbox rows before).
- DualSense sound-shaped haptics: `RenHdcTouchInfo`, `renhdrum_touch_look`, `renhdrum_dualsense_dsp_touch_hit`, `renhdrum_dualsense_dsp_touch_push`, and `renhdrum_dualsense_dsp_touch_reset` mix sound-driven texture and grain into DualSense motor channels (USB and Bluetooth `0x32`/`0x36`), keeping untouched DSP output bit-for-bit unchanged.
- Joy-Con 2 (`057E:2066` right, `057E:2067` left; experimental, Bluetooth only): `renhdrum_joycon2_create`, `renhdrum_joycon2_destroy`, `renhdrum_joycon2_set_solo`, `renhdrum_joycon2_push_half_sample`, `renhdrum_joycon2_build_report` and `renhdrum_joycon2_silent_report` build the 33-byte Bluetooth packet of one half with the Switch 2 Pro encoding (`RENHDRUM_JOYCON2_REPORT_SIZE`, `RENHDRUM_JOYCON2_PERIOD_US`, `RENHDRUM_JOYCON2_PID_RIGHT`, `RENHDRUM_JOYCON2_PID_LEFT`). `renhdrum_device_classify` now returns family `SWITCH2` with `RENHDRUM_DEVICE_EXPERIMENTAL` and the new flag `RENHDRUM_DEVICE_JOYCON2` for both.
- Steam Deck trackpad tones (`28DE:1205`; experimental): `renhdrum_valve_tone_create`, `renhdrum_valve_tone_destroy`, `renhdrum_valve_tone_push_half_sample`, `renhdrum_valve_tone_build_report` and `renhdrum_valve_tone_stop_report` build short tones (feature report `0xEA`) that follow the stronger band of each side (`RENHDRUM_VALVE_TONE_DECK`, `RENHDRUM_VALVE_TONE_MAX_SIZE`). Every tone ends by itself after 250 ms and never goes above 0 dB. Light rumble is lifted (`min(1, sqrt(al² + ah²))^0.6`, still capped at 0 dB and silent below 0.03).
- Steam Controller (2026) trackpad tones (experimental): `RENHDRUM_VALVE_TONE_TRACKPAD` for `renhdrum_valve_tone_create` adds the high band on the trackpads (`0x83`, stop `0x82`) and avoids the frequencies that make the shell rattle. The grip rumble is unchanged. New option row `steam_pad_tones` (index 45, appended at the end of `renhdrum_options`, default off) turns the tones on for this pad and the Steam Deck.
- Experimental material sounds on the DualSense speaker: `renhdrum_dualsense_dsp_play_material` with `RENHDRUM_MATERIAL_*` (metal, wood, stone, sand, gravel, grass, snow, water), recorded CC0 sounds (see `NOTICE`). Option row `dualsense_material_sounds` (index 44, default off, output unchanged when off). Real game audio always wins. Lab Bench `M` plays the eight material sounds (four takes each).
- `renhdrum_dualsense_dsp_set_game_speaker`: allows real game audio (`renhdrum_game_audio_*`) through the DualSense speaker while the speaker level is `0`, keeping synthesized taps and material sounds off (headphones still mute it).
- `RENHDRUM_OPT_LEGACY` (`4u`) flag marking `dualsense_trigger_strength` (index 37) and `flydigi_triggers` (index 46, `CHOICE` `Off|Rumble only|Light|Medium|Strong`, default `4` = Strong, `RENHDRUM_OPT_NEEDS_GAME_LAYER`, new `devices` bit `32` for Flydigi) as legacy rows hidden by new hosts (`integrations/qt/renhdrum_settings_dialog.cpp` hides them). The three common rows (`enable_hd_rumble`, `gain`, `low_boost`) now include device bits `16` (DualShock 4) and `32` (Flydigi).
- Option row `dualsense_speaker_taps_volume` (index 43, 0–100 %, step 10, default 60 = earlier level bit-for-bit; 0 disables speaker taps and omits the Bluetooth `0x36` speaker block), synced via `renhdrum_game_audio_sync_store` without affecting studio motors.
- Three more option rows (indices 40–42), appended at the end of `renhdrum_options` (existing keys and indices unchanged): `xbox_trigger_rumble` (Xbox LT/RT trigger motors join the rumble on four-motor pads, default on), `xbox_reactive_triggers` (LT/RT pulse in sync with game rumble while held, default on), `dualsense_speaker_taps` (short speaker clicks inferred from rumble; off plays real game audio only, default on).
- `xbox_trigger_rumble_off`: per-handle switch to turn Xbox trigger rumble off — config field (last byte of `RenHdcConfig`, byte 47) plus `renhdrum_tri_trigger_set_xbox_enabled` and `renhdrum_xbox_rumble_set_trigger_rumble`.
- Kart racing trigger profile `RENHDRUM_ITEM_KART`: L2 = item notch, R2 = hop / drift tension from steer with Mini/Super/Ultra tiers. New C ABI `renhdrum_trigger_director_racing` (steer / accel / in-race state) and `renhdrum_trigger_director_tick_xbox` (per-side LT/RT impulse level for 4-motor Xbox pads). The `recomp-c` bridge exposes `rh_trigger_racing`, applies the Xbox trigger levels on Xbox-only setups, and keeps the trigger keepalive and strength in sync there.
- Nine surface-footstep effects: `RENHDRUM_FX_STEP_*` (grass, sand, water, metal, wood, ice, snow, mud, stone), `RENHDRUM_FX_KIND_COUNT` 25 → 34, plus two continuous layers `RENHDRUM_FX_LOOP_ICE_SLIDE` and `RENHDRUM_FX_LOOP_WADE`, `RENHDRUM_FX_LOOP_COUNT` 6 → 8.
- Short light impact effect `RENHDRUM_FX_IMP_LIGHT_TAP` (34, 97.7 Hz low-band tap, tier T2, not added to trigger impacts), `RENHDRUM_FX_KIND_COUNT` 34 → 35.
- Hail continuous layer `RENHDRUM_FX_LOOP_HAIL` (8, sparse 3–8 ms high-band pings at 200–450 Hz, tier T1, synthesized approximation with no measured hail sample), `RENHDRUM_FX_LOOP_COUNT` 8 → 9.
- Stateless Xbox trigger-motor effect shapes: `renhdrum_xbox_trigger_effect` and `RENHDRUM_XTRG_*` (`BOW_TENSION`, `BOW_RELEASE`, `WEAPON_DETENT`, `SPRING_COIL`, `JETPACK_VACUUM`, `CONTINUOUS_GRIP`), starting points for hand tuning capped at 3 s.
- `recomp-c` bridge: Joy-Con 2 through the host's Bluetooth link, Steam Deck trackpad tones in place of the normal rumble (both drive the same actuators; tries SDL first, then direct SDL3 HID `interface 2` on `28DE:1205` — also for Steam Input virtual pads `28DE:1205` / sole `28DE:11FF` — with a Linux `/dev/hidraw` guard so `/dev/input` gamepads are not disrupted, experimental), and Steam Controller (2026) trackpad tones, both behind `steam_pad_tones` (default off). When SDL, HID, or the host refuses a packet, the pad keeps the normal rumble.
- `recomp-c` bridge: added sound-shaped haptics helpers `rh_touch_hit`, `rh_touch_push`, `rh_touch_reset`, `rh_touch_use`, and `rh_fx_play_others` (optional on older cores; `rh_touch_use` defaults to `0` so speaker behavior is unchanged until opted in), plus `rh_material_play` (and `rh_fx_play` adds the matching sound to `RENHDRUM_FX_STEP_*`).
- `recomp-c` bridge on Linux: the same `renhdrum_recomp_bridge.c` now builds with gcc through `renhdrum_posix.h` (adapted from dkb-pc-recomp, MIT OR Apache-2.0) and loads `librenhdrum.so` beside the executable. Compiled in CI and tested against a stand-in SDL, experimental on real hardware.
- `recomp-c` bridge: `rh_sdl_hints()` (call before `SDL_Init()`) sets `SDL_JOYSTICK_RAWINPUT=1` on SDL 3.4.x (`3004000`–`3004999`) when `renhdrum.dll` loads, `xbox_enabled` is on, and the hint is unset, so Xbox One/Series trigger motors are reachable without touching WGI, XInput, DirectInput, or GameInput hints. When attaching a 4-motor Xbox pad on SDL 3.4.x, logs once that trigger rumble works only while the game window is focused.
- Trigger ownership: `renhdrum_trigger_owner_set` (`RENHDRUM_TRIGGER_OWNER_RENHDRUM` / `RENHDRUM_TRIGGER_OWNER_EXTERNAL`) and `rh_trigger_external` in the bridge let a game keep its own adaptive trigger on one side while RenHDrum still drives the haptics and the speaker. At hand-over the bridge sends one Off release on USB and Bluetooth `0x36` if RenHDrum is holding trigger force, and sends nothing if the trigger is already free.
- Supported-device table `renhdrum_supported_devices` and capability bitmask query `renhdrum_device_capabilities(vid, pid)` (`RENHDRUM_ACTUATOR_*` / `RENHDRUM_CAP_*` flags), following the `renhdrum_options` stride-table layout, so hosts can list supported pads and their actuators (Issue #17).
- DLL check at load: `renhdrum_check_abi` and the `RENHDRUM_CHECK_ABI()` macro refuse a DLL with another major version, a DLL older than the header, mismatched `RenHdcConfig` / `RenHdcSettings` sizes, or a DLL whose `RenHdcOption` / `RenHdcDeviceInfo` is smaller than the host header (new error `RENHDRUM_ERR_ABI_MISMATCH`, `-4`). The `recomp-c` bridge runs it on load.
- `renhdrum_report_write` and the `renhdrum-doctor` tool write a plain-text report for bug reports: library version, struct sizes, supported pads, settings flags, and what SDL sees. No user name, machine name, serial number or personal path.
- `recomp-c` bridge: `rh_bridge_version` and `rh_bridge_abi_major`; `tools/pack-bridge.py` packs the bridge with a SHA-256 manifest and `tools/check-host.py` compares a host's copy with it (check only, never patches). Sample workflow: `docs/integration/check-host-action.yml`.
- `integrations/recomp-c/host-template/`: a small host layer to copy, off by default, with a test that needs no controller.
- `integrations/recomp-c/surface/`: shared rules for footsteps (`rh_surface_step`, off by default, felt only when the ground changes) and shield slides (`rh_surface_slide`), plain C with its own test, included in the bridge package.
- Lab Bench: added the Astro tour (`A` key, `--liet-ke-astro`) covering 21 reference items across all connected controllers with trigger release on stop, a `RENHDRUM_LAB_BENCH`-only DualSense speaker route toggle (`L` key, `rh_lab_speaker_route` in the `recomp-c` bridge, switching between `0x38` default and `0x30` on USB speaker block byte 7 and Bluetooth `0x36` byte 20 with CRC-32 recompute), and `rh_sdl_hints()` + the `X` key (`--liet-ke-co-xbox`, 24 dual-trigger pulses, `rh_lab_xbox_hold`).

### Changed
- DualSense speaker: the core now opens it with audio path `0x38` instead of `0x30` (USB block byte 7, Bluetooth `0x36` byte 20). It is audibly louder at the same volume setting, wired and over Bluetooth.
- DualSense: speaker clicks inferred from rumble go quiet while the game's own sounds play on the controller speaker.
- DualSense Bluetooth, rumble-only report `0x32`: the default controller buffer `RENHDRUM_DS5_BT_BUFFER_LENGTH_DEFAULT` goes from `0xFF` to `64`, the value report `0x36` already uses, so rumble should arrive with less delay. The macro is compiled into the host: rebuild with the 0.9.0 header to get it, or pass `0xFF` to keep the old buffer. Report `0x36` is unchanged.
- Switch 2 Pro Controller and Joy-Con 2 (experimental): the default `amp_ceiling` (`RENHDRUM_PRO2_AMP_CEILING_DEFAULT`) goes from `450` to `1002`, the console's own limit, so strong hits are no longer flattened. Light rumble is unchanged. Pass `450` for the old maximum.
- `recomp-c` bridge: the right Joy-Con 2 half is sent about 7 ms after the left one instead of together, and Steam Controller (2026) trackpad tones are not sent through the dongle (`28DE:1304`).
- Steam Controller (2026) trackpad tones wait at least 40 ms between two packets of one side; Steam Deck tones never go below 100 Hz.
- Xbox four-motor trigger impulses on `Impact` hits are now stronger and longer: 50 ms measured from the actual send time (was 20 ms), defaulting to 15–40 % (was 1.5–4 %, `trigger_gain` / `trigger_max` default `0.40`). Fast propeller `Pulse` beats stay 20 ms / 1.5 %, and two-motor pads stay capped at 4 % / 1.5 % / 20 ms before 3× grip folding. Turn trigger rumble off with `xbox_trigger_rumble`.
- `RENHDRUM_FX_LOOP_RAIN` is now sparse random droplets instead of a steady high buzz.
- Internal errors caught at the FFI boundary (`ffi_guard`) now return `RENHDRUM_ERR_INTERNAL` (`-5`) instead of `RENHDRUM_ERR_INVALID_ARG` (`-2`), distinguishing core panics from invalid caller arguments.
- `RENHDRUM_VERSION` is now `0x000900`.
- Bug reports ask for a `renhdrum-doctor` report, and integration questions have their own form.
- `renhdrum_report_write` and `renhdrum-doctor` now record the folder searched for flag files (with user-identifying parts redacted) and whether `renhdrum.ini` is present next to the executable; `renhdrum-doctor` also reports the SDL driver signature for Xbox controllers (GUID byte 14: XInput, GameInput, WGI, or RawInput).

### Fixed
- Switch 2 Pro Controller (experimental): fixed rumble sample encoding to match Switch 2 console captures (low band before high band), lifted the 400 Hz frequency cap (codes `0..=511` → `0..=1023`, `110 * 2^((code - 333) / 96)`), switched amplitude encoding from the DualSense curve to linear `0.98` scaling across all modes (light rumbles on Pro 2 will feel softer than before), and changed `amp_ceiling` to limit both bands combined while preserving their ratio (see Changed for the `1002` default).
- Xbox: sustained rumble re-emits keepalive refreshes (body every ~1 s, trigger every ~100 ms), and Xbox Direct mode re-emits every 1 s while non-zero, so holds longer than ~2 s no longer go silent on SDL.
- DualSense Bluetooth (`recomp-c` bridge): brief write failures no longer fall back to standard rumble right away — the bridge warns and falls back only after at least 3 consecutive failures spread over a ~500 ms window (the counter resets on any success), so short BT dropouts no longer leave silent idle gaps. A timed-out HID write now closes and reopens the Bluetooth handle after 1 timeout instead of waiting for 3 (~3 s), and delayed writes drop missed 10.67 ms slots instead of bursting catch-up packets.
- DualSense: `nx2_mode` is now snapshotted per side when a target is submitted, so a mode-0 stop can no longer reshape an active Switch 2 mode-2 haptic while the other side is running (lets hosts keep `crisp_notes` on).
- DualSense and DualSense Edge (`recomp-c` bridge): attaching a controller now clears any leftover motor power reduction from a previous application without enabling standard motor rumble.
- DualSense kart triggers: the trigger effect now restores automatically after a direct intent override ends or when trigger ownership returns from the game to RenHDrum, and leaving kart mode for any other item (such as a bow) now releases the kart resistance once instead of leaving it on the trigger until pulled. In the `recomp-c` bridge, toggling `dualsense_hd_triggers` off and on, releasing a manual `rh_trigger_preset`, or unplugging and reconnecting the controller also restores the active kart trigger resistance.
- DualSense trigger presets (`recomp-c` bridge): a `rh_trigger_preset` call arriving while the worker thread reads trigger axes is no longer dropped.
- Xbox kart triggers: leaving kart mode or overriding with a direct intent now returns trigger impulse level 0 once so trigger motors do not stay stuck vibrating. In the `recomp-c` bridge, selecting or leaving kart mode by item code (`rh_trigger_item_code`) now drives and stops Xbox trigger impulses the same as selecting by item kind (`rh_trigger_item`).
- Xbox two-motor pads (DualShock 4, Xbox 360): the saved `xbox_trigger_rumble_off` setting no longer auto-disables the trigger pulses folded into the grips; only an explicit `renhdrum_xbox_rumble_set_trigger_rumble(h, false)` turns them off.
- Xbox trigger options (`recomp-c` bridge): `xbox_trigger_rumble` and `xbox_reactive_triggers` are now applied on controller attach and live settings changes, and turning them off also stops Xbox kart trigger impulses.
- DualSense USB multi-pad (`recomp-c` bridge): when a controller's Container ID is known, audio device matching no longer falls back to another DualSense's speaker if its own speaker has not appeared yet; it retries and keeps standard rumble if no matching speaker is found. Speaker opening is serialized per controller slot (both on attach and when reopening after audio loss), preventing two wired DualSense pads from racing and swapping speakers.
- Synthesized effects (`recomp-c` bridge): game rumble samples are now stored per target controller instead of globally, so vibrating one pad with `rh_vibration_for` no longer mirrors the rumble to other connected controllers while `rh_vibration` still broadcasts to all claimed pads.
- Multi-pad detach (`recomp-c` bridge): unplugging a claimed controller now promotes any remaining open unclaimed controller (such as a second Xbox or Switch Pro Controller) automatically instead of leaving it on standard rumble.
- Controller detach (`recomp-c` bridge): `rh_detach` now waits (with a bounded timeout and skipping the wait when called from the worker thread) for the background worker thread to finish any in-flight SDL rumble or trigger call before returning, preventing use-after-close on unplugged controllers.
- `renhdrum_fx_mix`: non-finite game rumble amplitudes or frequencies (NaN / infinity) and negative game frequencies are now treated as `0` instead of leaking into the mixed output.
- Device capabilities: added explicit entries for Xbox 360 (`045E:028E`, `028F`, `0291`, `02A0`, `02A1`, `02A9`, `0719`; USB 2-motor ERM, no BT / 4-motor), original Xbox One (`045E:02D1`; USB 4-motor ERM, no BT), and DualShock 4 v1/v2 (`054C:05C4`, `054C:09CC`; USB/BT 2-motor ERM, kept `FAMILY_NONE` in `classify()`), and moved `RENHDRUM_CAP_HW_VERIFIED` from the generic `045E:*` wildcard to the hand-tested Xbox One S (1708) PIDs (`045E:02EA` USB, `045E:0B20` Bluetooth).
- `renhdrum_click_encode_side`: reads `bool` fields in `RenHdClickSide` through a byte-safe copy so non-0/1 bytes from C/C# callers decode as `true` without undefined behavior.
- Shared-memory status slot (Windows): destroying the engine that published the controller name now clears the slot so a newly created engine can update it, and a new host process clears any stale name left from a previous run; a second concurrent controller still does not overwrite the first.
- Host restart (`recomp-c` bridge): calling `rh_load` after `rh_shutdown` now recreates the trigger director and sound table and restores trigger ownership, item rules, and sound rules instead of leaving triggers and sound classification disabled.
- Settings persistence (`recomp-c` bridge): saving `renhdrum.ini` now writes to a temporary file, flushes to disk, and atomically replaces the file while preserving comments and unrecognized keys.
- SDL3 patches: updated `0002-hdrumble-idle-write.patch` to apply cleanly to SDL `release-3.4.22` and documented the supported SDL version ranges across all three patches.
- SDL3 patches (Switch 2 Pro, experimental): `0003-switch2-raw-hd-rumble.patch` now validates VID/PID and dispatches raw 64-byte `0x02` reports directly via `SDL_HIDAPI_SendRumble`, syncs the rumble sequence counter, and keeps the 100 ms standard-rumble suppression window so stop packets are not dropped or delayed waiting for input reports.
- `integrations/recomp-c/host-template/`: `host_rh_start` no longer overrides `enable_hd_rumble=0` from `renhdrum.ini`, and added `host_rh_detach` and `host_rh_vibration_for` wrappers (9 wrappers total).

### Docs
- `.github/release.yml`: GitHub auto-generated release-notes configuration (categories by PR label; excludes `ignore-for-release` and dependabot).
- `docs/compatibility.json` is the single source of truth for controller and integration compatibility, validated in CI by `tests/check_compatibility_json.py`: every supported row of `src/device.rs` (`const TABLE` + `SUPPORTED_DEVICES`) needs an entry, every VID:PID / VID:* entry must exist in the core tables (`host-mapped` rows exempt), and `core_version` must equal the `Cargo.toml` version.
- `docs/integration/checklist.md` (eight rules for hosts) and `docs/integration/hosts-summary.md` (every known integration on one page).
- Documented experimental Joy-Con 2 (Bluetooth only), Steam Deck (`28DE:1205`, trackpad tones off by default), and Steam Controller (2026) trackpad tones across `README.md`, `docs/GETTING-STARTED.md`, `docs/integration/switch2-games.md`, `docs/integration/sdl3-host.md`, and `docs/research/08-steam-controller-haptics.md`.
- Added `docs/integration/steam-deck.md` (experimental Steam Deck integration guide: comparison with Steam Controller 2026, send path diagram, `steam_pad_tones`, Steam Input and Linux `/dev/hidraw` guard, minimal C usage, host checklist, Linux packaging, untested items, and reporting instructions) and linked it from `README.md`, `docs/GETTING-STARTED.md`, `docs/integration/README.md`, `docs/integration/sdl3-host.md`, `docs/integration/linux-macos.md`, and `integrations/recomp-c/README.md`.

### Added in earlier releases, noted now
- 0.8.1, behavior change for multi-pad hosts: `rh_vibration` returns `1` as soon as one pad is handled; in 0.8.0 it did so only when every connected pad was. A host that skips its own rumble on `1` must move to `rh_vibration_for`, or pads RenHDrum does not handle go silent.
- 0.8.1: Star Fox (SpaceAnimalsRecomp) integration page.
- 0.8.0, DualSense trigger feel: `RENHDRUM_TRIG_TWO_STAGE` is firmer (strength 6 to 8) and breaks later, `RENHDRUM_TRIG_IMPACT_PULSE` is softer (amplitude 8 to 5), aim tools use the full level (0.60 to 1.0), and heavy items are lighter to hold (0.70 to 0.40) but keep shaking for at least 450 ms after a hit.
- 0.8.0, `recomp-c` bridge: synthesized effects (`rh_fx_enable`, `rh_fx_play`, `rh_fx_loop`, `rh_fx_state`, `rh_fx_gate`, `rh_fx_active_for_current`; off by default), Xbox 360, trigger-less Xbox and DualShock 4 pads as two-motor pads, and trigger accents on four-motor Xbox pads.
- 0.8.0: new `devices` bit `16` (DualShock 4) in `renhdrum_options`.
- 0.7.0: `dualsense_hd_triggers` was inserted at index 4 of `renhdrum_options`, so every row after it moved down by one. Look rows up by key, not by index.
- 0.7.0, `recomp-c` bridge: wrappers for the trigger director (`rh_trigger_item`, `rh_trigger_item_code`, `rh_trigger_item_rules`, `rh_trigger_pull`, `rh_trigger_ammo`, `rh_trigger_intent`, `rh_trigger_director_ok`), controller speaker audio (`rh_game_audio_route`, `rh_game_audio_push`, `rh_game_audio_headphones`) and the sound classifier (`rh_sound_table_add_bars`, `rh_sound_table_rules`, `rh_sound_classify`).
- 0.6.0: a panic inside the library no longer closes the host. Every C function catches it and returns its error value (the release build moved from `panic = "abort"` to `unwind`).
- 0.6.0, `recomp-c` bridge: `rh_trigger_preset`, `rh_game_rumble_amp`, and the `SDL_HDRumbleSet*` send modes for Pro Controllers when the host's SDL3 has the RenHDrum patches.
- 0.5.0: C ABI for the rumble-following triggers: `renhdrum_tri_trigger_create`, `renhdrum_tri_trigger_destroy`, `renhdrum_tri_trigger_update`, `renhdrum_tri_trigger_note_action` (rumble is ignored right after another button press).
- 0.5.0, `recomp-c` bridge: Xbox One S and Steam Controller (2026, experimental) pads, `rh_set_switch_gen`, `rh_set_enabled` and `rh_status_line`.
- 0.3.0: rumble trace for every controller. An `hdrumble_trace.txt` file next to the host executable records what the library sends as CSV. The older Xbox-only flag file still works.
- 0.2.0: Xbox motors stop by themselves after 750 ms without a new rumble sample.

## [0.8.1] - 2026-12-21

### Compatibility
- Drop-in replacement for hosts built with the 0.6.x, 0.7.x or 0.8.0 header (`RENHDRUM_ABI_COMPATIBLE`: same major, DLL >= header). No C ABI change: no prototype, struct layout or constant changed except `RENHDRUM_VERSION` (`0x000801`). A host rebuilt against the 0.8.1 header rejects a 0.8.0 DLL.

### Fixed
- Windows shared memory: the config is decoded byte by byte, so a `bool` byte other than 0 or 1 reads as `true` instead of being undefined behaviour.
- C / C# inputs: `RenHdcConfig` and `RenHdcSettings` passed to `renhdrum_settings_resolve`, `renhdrum_settings_resolve_pure`, `renhdrum_preset_apply`, `renhdrum_preset_detect` and `renhdrum_engine_apply_settings` are read through a byte-safe copy (helps hosts that marshal `bool` as 4 bytes).
- Multi-pad: a controller created later no longer overwrites the pad 1 status shown by Brontide-App; the process-wide blackbox `dt_us` clock is gone (now always 0).
- `integrations/recomp-c` bridge (#22) (C source compiled by the host; works with the `0.8.0` library, no new `renhdrum.dll`):
  - Per-pad rumble routing: `rh_vibration_for(pad, ...)` and `rh_pad_is_claimed(pad)`, so a multi-pad host keeps standard rumble on pads RenHDrum does not handle. `rh_vibration` now returns `1` when at least one pad is handled.
  - Multi-pad DualSense fixes, and each wired DualSense is matched to its own speaker / haptics audio device by Container ID (SDL properties, then Windows `DEVPKEY_Device_ContainerId`, then claim order). The Windows tier also runs on SDL 3.2 to 3.4.
  - README: per-pad vibration guide; `tests/multi_pad_bridge_check.py`.

### Changed
- Minimum Rust version 1.87 is declared (`rust-version`) and checked in CI.
- Linux arm64 is built on `ubuntu-22.04-arm`; CI fails if the library needs glibc newer than 2.35.
- Internal clean-ups with bit-exact output: shared DualSense noise generator, `HD_NEUTRAL_SIDE` constant, more edge-case tests.
- Non-haptics UI / theme patches removed from `integrations/`.

### Docs
- `UPGRADING.md`, a 0.5.0 → 0.8.0 upgrade guide for hosts (ABI diff, behavior changes that reach 0.5 calls, checklist), with its differential check `tests/c/upgrade_05_vs_08_diff.c`. The "Upgrading from 0.5 to 0.6" section of `docs/integration/c-abi-reference.md` no longer claims identical behavior.
- `SECURITY.md` lists 0.8.x and every file with `unsafe` code; README states the library is transport-agnostic and that Xbox / DualShock 4 output is ERM motor translation, not HD Rumble; Linux asset names and "Verify a download" in `docs/integration/linux-macos.md`; GitHub issue forms.
- Header and `c-abi-reference.md`: `renhdrum_settings_resolve_pure(NULL, ...)` is described correctly (it ignores flag files; `renhdrum_settings_default` reads them).

## [0.8.0] - 2026-12-09

### Compatibility

| Host / game build | Compatible library (`0.8.0`) | Notes |
|---|---|---|
| Built with RenHDrum `0.6.x` (Brontide-NS2 `1.5.0`, Longshot `rh2`, ...) | **`0.8.0`** (drop-in) | Replaces `0.6.x` directly without rebuilding the host (`RENHDRUM_ABI_COMPATIBLE`: same major, `DLL >= header`). |
| Built with RenHDrum `0.7.x` (TotK `rh070`, Longshot `rh3`, `dkb-pc-recomp` `v0.5.5+`) | **`0.8.0`** (drop-in, `>=` header) | A `0.6.x` DLL is rejected and the host falls back to standard rumble (`RenHDrum not used`). |
| Built with the `0.5` bridge (`mkw-recomp`, `dkb-pc-recomp` `<= v0.5.4`) | **`0.5.0` only** | `0.6+`, `0.7.x` and `0.8.0` are rejected by the `0.5` bridge. |

Use the latest `renhdrum.dll` (`librenhdrum.so` on Linux `x86_64` and `arm64`, `librenhdrum.dylib` on macOS `arm64`, Tier 2): it works with any build made for RenHDrum `0.6` or newer. Older `0.5` bridge builds need `0.5.0`, and never copy an older DLL over a newer build.

### Added

- I added the synthesized effects block `renhdrum_fx_*` (25 one-shot kinds, 6 continuous layers, mixed into HD Rumble before any output, short trigger kicks only), with `renhdrum_fx_play_curated` / `renhdrum_fx_loop_curated` for the curated sets, the tone channel `renhdrum_fx_tone`, and the demo preset `RENHDRUM_DEMO_FX_TOUR`.
- `renhdrum_tri_trigger_update_xbox`: Xbox trigger motors pulse briefly while the trigger is held and the game hits hard (reuses the DualSense trigger state machine).
- `renhdrum_xbox_rumble_create_motors(is_bluetooth, motors)`: 2-motor mode folds trigger pulses into the same-side grip (DualShock 4, Xbox 360, pads without trigger motors).
- Linux ARM64 build of `librenhdrum.so` (CI artifact `renhdrum-Linux-arm64`).
- Options `ds4_enabled` / `ds4_strength`; Xbox trace G lines gain the raw amplitude columns.

### Changed

- Switch Pro Controller in Switch 2 games (Mode 2): new curve `0.030 / 0.240 / 0.570 / 0.975` (was `0.026 / 0.170 / 0.570 / 0.975` in 0.7.1). Small rumble (Mario Kart World stairs, spider webs) is clear again, strong hits stay at the 0.7.1 level. Xbox (old translation) follows the same curve.
- `RENHDRUM_VERSION` is now `0x000800` (ABI additive: drop-in for `0.6.x` / `0.7.x` hosts).

## [0.7.2] - 2026-12-03

### Compatibility

| Host / game build | Compatible library (`0.7.2`) | Notes |
|---|---|---|
| Built with RenHDrum `0.6.x` (Brontide-NS2 `1.5.0`, Longshot `rh2`, ...) | **`0.7.2`** (drop-in) | Replaces `0.6.x` directly without rebuilding the host (`RENHDRUM_ABI_COMPATIBLE`: same major, `DLL >= header`). |
| Built with RenHDrum `0.7.x` (TotK `rh070`, Longshot `rh3`, `dkb-pc-recomp` `v0.5.5+`) | **`0.7.2`** (drop-in, `>=` header) | A `0.6.x` DLL is rejected and the host falls back to standard rumble (`RenHDrum not used`). |
| Built with the `0.5` bridge (`mkw-recomp`, `dkb-pc-recomp` `<= v0.5.4`) | **`0.5.0` only** | `0.6+` and `0.7.x` are rejected by the `0.5` bridge. |

Use the latest `renhdrum.dll` (`librenhdrum.so` on Linux `x86_64`, `librenhdrum.dylib` on macOS `arm64`, Tier 2): it works with any build made for RenHDrum `0.6` or newer. Older `0.5` bridge builds need `0.5.0`, and never copy an older DLL over a newer build.

### Changed
- recomp bridge: DualSense over Bluetooth no longer accents each note, matching the core default.
- I halved the DualSense controller speaker game-sounds level: `dualsense_game_sounds_volume` 100 % now equals the old 50 % (range 0–200 % and default unchanged). HD Haptics rumble is unchanged.

### Added
- I added a global trigger force level: core key `dualsense_trigger_strength` (`25 / 50 / 75 / 100 %`, default `100 %` = unchanged feel), `renhdrum_trigger_director_set_strength` and `renhdrum_trigger_preset_set_strength`. It scales force only, never timing; the rumble-following trigger (Tier 1) is not scaled. The shared `recomp-c` bridge applies it.

### Fixed
- Two integer overflows (`preset_code`, `hd_encode_side`) that hostile input could reach no longer panic, so hosts that build RenHDrum in with `panic = "abort"` stay safe. New `tests/panic_free.rs` feeds bad input straight into the core.

### Changed (other)
- `RENHDRUM_VERSION` is now `0x000702` (ABI additive: drop-in for `0.6.x` / `0.7.x` hosts).

### Docs
- I synced every guide, integration page and README with the current behaviour (DLL compatibility rule, `HD Haptics+` naming, Linux / macOS libraries, SDL3 patch signatures, Switch 2 Pro report layout, softer light rumble on Pro / Xbox in Switch 2 games since 0.7.1).

## [0.7.1] - 2026-12-02

### Changed
- Pro 1 / Xbox in Switch 2 games use a lighter curve, fewer light rumbles over-driven (#15). Light rumble is intentionally softer than before and matches the console more closely.
- `RENHDRUM_VERSION` is now `0x000701` (ABI unchanged: drop-in replacement for `0.7.0` and `0.6.x` hosts).

### Added
- Prebuilt Linux (`x86_64`) and macOS (`arm64`) shared libraries (`librenhdrum.so`, `librenhdrum.dylib`) built from CI, Tier 2 support (`docs/integration/linux-macos.md`).

## [0.7.0] - 2026-11-30

### Compatibility

| Host / game build | Compatible `renhdrum.dll` | Notes |
|---|---|---|
| Built with RenHDrum `0.6.x` (Brontide-NS2 `1.5.0`, Longshot `rh2`, ...) | `0.7.0` (drop-in) | Replaces `0.6.x` directly without rebuilding the host. |
| Built with RenHDrum `0.7.0` (TotK `rh070`, Longshot `rh3`) | **`0.7.0` or newer** | A `0.6.x` DLL is rejected and the game falls back to standard rumble (log shows `RenHDrum not used`). |
| Built with the `0.5` bridge (`dkb-pc-recomp`, `mkw-recomp`) | **`0.5.0` only** | `0.7.0` is rejected by the `0.5` bridge. |

Use the `renhdrum.dll` that ships inside each download; don't mix DLLs between games.

### Added
- **HD Haptics+ core blocks**:
  - **Adaptive Trigger Director (`RenHdcTriggerDirector`)**: I added a high-level L2/R2 coordinator (`renhdrum_trigger_director_*`, `RENHDRUM_INTENT_*`, `RENHDRUM_ITEM_*`) built on `TriggerPreset` with `code=KIND` item rule tables, 80 ms anti-chatter hold, 150 ms pulse/timeout, rumble modulation (30% floor), and single-shot `Off` fallback to Tier 1.
  - **`RENHDRUM_INTENT_KNOCK` / `RENHDRUM_TRIG_KNOCK` (`PRESET_KNOCK`, 50 ms)**: I added a one-shot 50 ms feedback push-back preset and trigger-director intent (for example, shield blocks) that overlays a sustained trigger state and restores it cleanly.
  - **Controller Speaker Game Audio (`renhdrum_game_audio_*`)**: I added 10 generic sound classes (`RENHDRUM_SND_DEVICE..DRIFT`), per-class routing (`Off` / `Controller only` / `Both`) with automatic fallback to main speakers, 48 kHz resampling, ~250 Hz high-pass, priority ducking (-9 dB, 150 ms release), anti-spam (-6 dB), soft limiting (0.89 FS), USB channel 1 + Bluetooth `0x36` Opus (`0x93`) mixing, and `renhdrum_game_audio_sync_store` / `route` / `push` / `headphones`.
  - **BARS / BWAV Sound Classifier (`RenHdcSoundTable`)**: I added a zero-dependency parser (`renhdrum_sound_table_*`) for decompressed Nintendo `.bars` archives (`AMTA` v1/v3/v4/v5 + `BWAV` `+0x08` CRC32) and longest-prefix `prefix=CLASS` rules.
- I added `RENHDRUM_OPT_NEEDS_GAME_AUDIO` (`2u`) and 13 game-sounds settings rows at the end of `renhdrum_options` (`dualsense_game_sounds`, `dualsense_game_sounds_volume`, `dualsense_game_sounds_preset` with `Minimal`/`Standard`/`Extended` auto-fill, and `dualsense_snd_device..drift`).
- I added `dualsense_hd_triggers` (`HD Triggers`, default on) to the core settings table (`renhdrum_options` / `RenHdcStore`) plus `RenHdcOption.flags` and `RENHDRUM_OPT_NEEDS_GAME_LAYER` (`1u`) so hosts without a game-state trigger layer hide the row.
- I added `rh_hd_triggers_on()` and `rh_sound_name_of()` to the shared `recomp-c` bridge (`integrations/recomp-c/bridge/`) for reading `dualsense_haptics`/`dualsense_hd_haptics`/`dualsense_hd_triggers` (with `RENHDRUM_TRIG_OFF` release on toggle off) and logging BWAV CRC sound names.

### Changed
- I renamed the `dualsense_hd_haptics` UI label from `HD Haptics` to `HD Haptics+` (key unchanged so saved settings stay intact).
- `RENHDRUM_VERSION` is now `0x000700` (minor bump for new C ABI exports; drop-in replacement for `0.6.x` hosts).

## [0.6.1] - 2026-11-27

### Changed
- I added a 1-second silence watchdog so rumble auto-stops across Switch Pro / Joy-Con, DualSense, Steam grip, and Switch 2 Pro.
- I now apply the Switch 2 curve before gain and low_boost in Xbox Direct mode so Switch 2 vibrations scale properly.
- `RENHDRUM_VERSION` is now `0x000601` (ABI-compatible drop-in replacement for `0.6.0` hosts).

### Fixed
- I removed per-frame config reads on DualSense Bluetooth `0x36` and fixed lock ordering and shared-memory aliasing on trace/IPC paths.
- I capped Xbox catch-up loops, sanitized invalid Xbox frequencies, and synced `RenHdcXboxDirect` with the options table.
- Linux and other Unix systems now find `renhdrum-settings.txt` in `$XDG_CONFIG_HOME/RenHDrum/` (or `~/.config/RenHDrum/`); before, only `%APPDATA%` was checked. Windows is unchanged.

### Docs
- I synced `c-abi-reference.md`, `dualsense.md`, and `renhdrum.h` with current defaults, timing, and `GETTING-STARTED.md` notes.

## [0.6.0] - 2026-11-26

### Added
- **Shared DualSense adaptive trigger presets (Tier 2)**: added `TriggerPreset` (`src/dualsense/trigger_preset.rs`) with 14 game-state presets (`RENHDRUM_TRIG_*` 0..13), 500 ms signal TTL, duration/fatigue caps, 200 ms 3-step soft release, 40 Hz frequency cap, and C ABI (`renhdrum_trigger_preset_create` / `destroy` / `set` / `tick`).
- **Switch 2 Pro Controller (`057E:2069`) USB HD Rumble 2 (experimental)**: added 3-sample `0x70` report `0x02` encoder and C ABI (`renhdrum_pro2_create` / `destroy` / `push_half_sample` / `build_report` / `silent_report`), using Mode 2 amplitude shaping (`mode2_amp`) and the frequency law measured by `101Leafy` (`Frizti/Fritchii#6`).
- **Switch 2 Pro Controller (`057E:2069`) Bluetooth, virtual-joystick docs & `recomp-c` bridge (experimental)**: added the Switch 2 Pro branch and `RENHDRUM_ABI_COMPATIBLE` check to `integrations/recomp-c/bridge/`, and documented the 33-byte `0x00` BLE vibration path (15 ms pacing, Brontide-NS2 only; USB HD Rumble 2 works in Brontide-NS2 and Longshot, and in other recomp ports when their SDL3 has patch `0003` + libusb) plus the SDL virtual-joystick `SendEffect` bridge pattern.
- **Shared device table & claim status**: I added `renhdrum_device_classify` so every host reads one VID/PID table and never sends HD Rumble packets to the GameCube 2 controller (`057E:2073`, flagged `RENHDRUM_DEVICE_NO_HD_WRITE`), plus `renhdrum_claim_status_text` for plain-English diagnostics and `RENHDRUM_ABI_COMPATIBLE` in `renhdrum.h` to check the DLL at load time.
- **Stateless test vibration & send-rate meter**: I added `renhdrum_demo_sample` (`RENHDRUM_DEMO_QUICK_PING`, `RENHDRUM_DEMO_TECH_SHOW`, and the 5-part `RENHDRUM_DEMO_CHECKUP`) and the thread-safe `renhdrum_test_meter_create` / `destroy` / `record` / `format` meter to verify real packet delivery during controller checkups.
- **CI header and lint gates**: CI now compiles strict-warning C and C++ smoke checks against `include/renhdrum.h` on gcc, clang, and MSVC, runs tests, and enforces `cargo clippy --all-targets` and `rustfmt`.

- **Controller test issue form** (`.github/ISSUE_TEMPLATE/controller-test.yml`): added a structured GitHub Issue form for sharing `Test rumble` / `Copy report` results from Brontide-NS2 with optional thank-you board opt-in.

### Changed
- Getting started guide and `README.md` refreshed (Switch 2 Pro experimental, wired DualSense Windows volume note, Longshot DualSense features, `Test your controller` section + form link, upstream `dkb-pc-recomp` / `mkw-recomp` built-in 0.5 bridge notes, and version-neutral DLL wording).
- Integration docs updated: I clarified that hosts must bypass their 15 ms rate filter only for pads RenHDrum drives, added Windows DLL search order notes, added a Linux udev permissions example, and added an `Upgrading from 0.5 to 0.6` section to `docs/integration/c-abi-reference.md`.
- I documented the optional host-side **HD Triggers** (`hd_triggers`) toggle template for Tier 2 DualSense trigger presets in `docs/integration/ui-guidelines.md` and `integrations/recomp-c/README.md`.
- I cleaned up 54 `clippy --all-targets` warnings and ran `rustfmt` across the workspace.
- I normalized the SDL3 patch files in `integrations/sdl3/sdl3-patches/` (`0001`, `0002`) to LF line endings so `git apply` works out of the box (thanks to Octelly, #11).
- `RENHDRUM_VERSION` is now `0x000600`.

### Fixed
- Internal mutexes now recover from lock poisoning instead of panicking or silencing haptics across the C ABI.
- `renhdrum_store_shape_amplitude` now rejects `NaN` and non-positive values instead of letting bad inputs through.

## [0.5.0] - 2026-11-20

### Added
- **HD Haptics for DualSense**: the HD Rumble signal now drives three parts of the controller, the motors, the built-in speaker and the L2/R2 triggers, on by default and with one switch. Turn it off and the DualSense rumbles exactly as before (locked by the `golden_dualsense` test).
  - **Speaker**: taps by kind of sound (rain and menu clicks, gravel, metal, long friction as noise), four variants per kind so it does not repeat; it stays quiet when the game plays music notes. Speaker level is `RENHDRUM_HD_HAPTICS_SPEAKER_PERCENT` (`60`).
  - **Triggers**: kick back only while you hold them, one rule for every game (sharp hit, heavy hit, explosion); music and constant rumble leave them quiet.
  - **Studio-style motor**: heavy hits and explosions are pulled down to 75 Hz for a deeper thump (only lowered, never raised).
  - New config field `dualsense_hd_haptics_off` in `RenHdcConfig` (`false` = HD Haptics on; the struct stays 48 bytes), plus `renhdrum_hd_haptics_speaker_block` and `renhdrum_hd_haptics_trigger_block` to build the 47-byte USB effects blocks that open or release the speaker and set or clear a trigger.
- **DualSense over Bluetooth with speaker and triggers**: `renhdrum_dualsense_dsp_build_bt36_report` builds the 398-byte combined report `0x36` every 10.667 ms with rumble, triggers and the speaker. The speaker audio is Opus-encoded (48 kHz stereo, CBR 160 kb/s, exactly 200 bytes) into the report; silence uses a prebuilt frame, and there is a 2 s idle rest. The 0x32 builder stays. If the host does not call `renhdrum_dualsense_dsp_set_speaker` on Bluetooth, the core turns the speaker on at the HD Haptics level by itself.
- **libopus 1.5.2** (BSD-3-Clause) is built statically into `renhdrum.dll` (`vendor/opus/`); no extra DLL and no Visual C++ Redistributable needed. The encoder is allocated once at creation; the send path does not allocate.
- **Settings table and value store**: `renhdrum_options` returns the list of HD Rumble settings (key, label, range, default, help text) and `renhdrum_store_create / destroy / get / set / reset / is_recommended / to_config` keep their values, so every host draws the same settings page. Also `renhdrum_store_shape_amplitude` and the Xbox Direct helpers `renhdrum_xbox_direct_create / push / tick / destroy`. See `docs/integration/ui-guidelines.md`.
- **Qt settings page sample**: `integrations/qt/` has a ready `SettingsWidget` (Qt Widgets) built from `renhdrum_options`, plus the Song Rung theme, ambient backdrop, HD Rumble pill button and the RenHDrum logo.
- **Steam Controller (2026) mode keeping in the core**: `renhdrum_valve_grip_mode_tick` and `renhdrum_valve_grip_mode_off` send the `0x86` mode report for the host ("on" at the first vibration and again every 3 s, at once after a stalled write, "off" after 100 ms of silence and on exit). `renhdrum_valve_grip_dsp_create_ex` adds an opt-in 40 ppm drift compensation: after 25 000 continuous reports `renhdrum_valve_grip_build_report` returns `RENHDRUM_VALVE_GRIP_SKIP` (`2`) once and the host skips that report. `renhdrum_valve_grip_dsp_create` is unchanged (compensation off). Requested in `RenHDrum#5`.
- **Windows recomp bridge `recomp-c` 0.5.0**: HD Haptics, the settings store (`renhdrum.ini`), the safe `rh_shutdown()` on every exit path and the `rh_option_*` calls for the menu page. Reference patches for Longshot (with an HD Rumble page in its menu) and totk-pc-recomp v0.4.1 are in `integrations/recomp-c/reference/`.

### Changed
- `renhdrum_dualsense_dsp_build_bt36_report` now carries the speaker (the note in `renhdrum.h` and the earlier "no speaker" wording are corrected). Function signatures and values are unchanged.
- The SDL3 patches in `integrations/sdl3/sdl3-patches/` apply cleanly to every `release-3.4.x` from 3.4.8 to 3.4.20 (checked 2026-11-19; built on 3.4.14 and 3.4.20). Requested in `RenHDrum#8`.
- DualSense recomp and Switch 2 integration guides, the Eden Switch 2 series (`0020`-`0034`) and the HD Rumble UI guidelines are refreshed for 0.5.0.
- `RENHDRUM_VERSION` is now `0x000500`.

### Fixed
- A test that named its temporary folder from the clock could clash between runs; it now uses the process id and a counter.

## [0.4.0] - 2026-11-14

### Added
- **Pure C ABI settings resolver (`renhdrum_settings_resolve_pure`)**: resolves `RenHdcConfig` into `RenHdcSettings` using only the struct passed by the host, ignoring `Brontide-App` shared memory, `%APPDATA%\RenHDrum\renhdrum-settings.txt`, and local flag files adjacent to the executable.
- **Steam Controller (2026) grip audio (experimental)**: added `renhdrum_valve_grip_dsp_create` and `renhdrum_valve_grip_build_report` to synthesize both HD Rumble bands into 64-byte mu-law HID `0x88` reports (8 kHz wired USB, 4 kHz wireless dongle and Windows Bluetooth) with a per-band grip gain curve (-5 dB flat 40–500 Hz, -20 dB at 800 Hz). Built from hardware measurements by iafx (`RenHDrum#5`) and LiveHaptics' PCM stream discovery (MIT); I do not own the controller.

### Changed
- **DualSense, Switch 2 games**: one fixed law for every game (floor `0.001`, then `min(1, 3.5 * a^0.75)`) replaces the 4-marker curve (`preset [3]`) and the square root (`x^0.5`), keeping the 5.3 ms slot peak-hold, 4 ms smoothing, and 0.8 output ceiling (Switch 1 games are unchanged). No per-game gain.
- **Pro Controller 1, Switch 2 games**: vibration at or below `0.004` is now silence instead of being lifted (`PRO_DEFAULT` cutoff threshold `T` raised from `0.001` to `0.004`), keeping the 4-marker curve (`0.048 / 0.240 / 0.640 / 0.950`) and the 25 ms 1.2x low-frequency (< 150 Hz) onset boost. Clearer, still detailed.
- **Xbox One S, Switch 2 games**: now follows the Pro Controller curve (`PRO_DEFAULT`, `T = 0.004`, without the 1.2x boost), then the Switch 1 four-motor converter (replacing the separate `XBOX_DEFAULT` curve and per-beat arranger). Confirmed in *Ocarina of Time*, *Donkey Kong Bananza*, and *Mario Kart World*.
- **Bluetooth**: the 5 ms envelope no longer depends on the Bluetooth level; it runs whenever the host sets `bt_fast` (same as Ryuhdr `HdApplyBtFast`). Levels 1–3 remain in the core for Ryuhdr compatibility.
- **Bluetooth, Pro Controller**: two modes. **Detailed (5 ms)** is the most detailed; **Compatible** (level 4, new default when 5 ms is off or SDL is unpatched) sends the newest value at least 32 ms apart and resends every 40 ms while rumbling (even when the game keeps pushing identical samples), with no note accent. Idea from Hookshot PR #1213 by hckrman101, idea only, no code copied.
- **Static CRT linkage**: `renhdrum.dll` is now linked with `+crt-static` and no longer requires the Visual C++ Redistributable at runtime.
- `RENHDRUM_VERSION` is now `0x000400`.

### Integrations
- **`integrations/eden-switch2` (`0001`–`0019`)**: added Bluetooth Detailed (5 ms) / Compatible modes (`0011`), Switch 2 Mode 2 fallback curve and SDL packet-refusal fallback (`0012`–`0013`), per-controller wired DualSense speaker claim, Bluetooth haptics auto-restart, and lost-speaker recovery under lock (`0014`–`0017`), and Steam Controller (2026) grip support (`0018`–`0019`).
- **`integrations/recomp-c`**: rebased reference patch onto Hookshot `v2.1.0`, added per-pad claim check (`rh_pad_claimed`), `IsOunceVibrationDeviceMounted` HLE, major.minor DLL version check, 40 ms wired resend, and lock/thread teardown safety.

### Known Limitations
- **DualSense**: a faint drum-like resonance remains on gravel scenes in *Donkey Kong Bananza* (voice-coil mechanical resonance around 75–175 Hz, not filtered).
- **Xbox One S**: occasional abnormally strong rumble spikes in some scenes (under investigation).
- **Joy-Con & Switch 2 Pro Controller**: Joy-Con shares the Pro Controller 1 curve and has not been measured separately; Switch 2 Pro Controller is not supported yet.
- **Pro Controller 1 over Bluetooth**: right-stick drift can still occur when connecting mid-session.

## [0.3.1] - 2026-11-11

### Fixed
- A NaN amplitude could play as full-strength rumble on Switch pads in Switch 2 mode.

### Changed
- DualSense slot peak-hold now applies only in Switch 2 mode; Switch 1 games are back to last-write-wins, matching Ryuhdr. The 0.3.0 notes said Switch 1 was untouched; with a DualSense that was not accurate.

### Added
- Xbox One S pads now get a Switch 2 amplitude curve in Switch 2 mode (first version, research).

## [0.3.0] - 2026-11-08

### Added
- **Per-Controller Switch 2 Rumble Presets**: Calibrated piecewise transfer curves per controller hardware under Switch 2 mode (`renhdrum_set_nx2_mode(2)`, receiving guest IPC command 214 `SendVibrationValuesInMode`). DualSense audio haptics apply preset `[3]` (`T = 0.001, P1 = 0.004, P2 = 0.550, P3 = 0.900, P4 = 1.000`) designed for voice-coil response; Nintendo Switch Pro Controller 1 applies preset `[4]` (`T = 0.001, P1 = 0.048, P2 = 0.240, P3 = 0.640, P4 = 0.950`) combined with an automated +20% (1.2x) attack transient boost for 25 ms on low frequencies below 150 Hz. Classic Switch 1 rumble (`mode == 0`) remains 100% bit-exact and untouched (B028).
- **Public C ABI Mode API**: Added `renhdrum_set_nx2_mode(int32_t mode)` in `renhdrum.h` and `renhdrum.dll` for host runtimes to notify the engine when Switch 2 rumble translation is active.
- **Static Recompilation Games Guide**: Integration guide (`docs/integration/recomp-games.md`) for C and C++ SDL3 static recompilation runtimes, detailing dynamic runtime loading via `SDL_LoadObject`, 1 ms tick thread, 250 ms silence watchdog, lock ordering, and standalone Pro Controller drift/exit fixes.
- **Generic Recomp C Bridge & Hookshot Reference Testbed**: Published `integrations/recomp-c/` providing a drop-in C bridge (`bridge/renhdrum_recomp_bridge.c/.h`) and a turnkey reference patch (`reference/recomp-c-reference.patch`) for Hookshot v2.0.6 (OoT Switch 2 Recompiler). Enables authentic HD Rumble on Nintendo Switch Pro Controller (USB & Bluetooth Level 2) and Sony DualSense (USB 4-channel 48 kHz float audio haptics & Bluetooth report 0x32) with zero configuration.
- **Switch 2 Trace Quantification & Monograph 11 Update**: Documented quantitative findings from 25 in-game trace sessions in `docs/research/11-switch2-hd-rumble.md` and updated `docs/integration/switch2-games.md` with command 213 dispatcher implementation details.
- **Brontide-NS2 1.1.0 & Brontide-oot Integration Patches**: Updated `integrations/brontide-ns2/` with patch 0005 adding real command 213 unpacking and dispatching, mode routing, and Pro Controller reliability fixes.

### Changed
- **DualSense 5.3 ms Peak Hold Window**: DualSense DSP retains attack peaks within a 5.3 ms slot to prevent transient clipping and preserve high-frequency tactile definition (B026).
- **Pro Controller Bluetooth Default Level 2**: Pro Controller over Bluetooth now defaults to Balanced level 2 (`HD_BT_LEVELS[2]`: 45 ms pacing, burst 3, recharge 80 ms, `bt_fast = false`) for optimal radio balance between input latency and haptic fidelity (B027).
- `RENHDRUM_VERSION` is now `0x000300`.

### Acknowledgments
- Credit to **samaBR85** ([`renhdrum-eden`](https://github.com/samaBR85/renhdrum-eden)) for independent research, porting patches to Eglantine/Lichii, deadlock fixes in Raw Input, and early Switch 2 trace measurements that informed the rumble scaling model.
- Credit to **Frizti** (Fritchii v5.5), **zortos293** (Lichii), and **Dark** (Dynamic FPS) for providing the specialized Switch 2 platform used for Brontide-oot.
- Credit to **NotRexed** and the **Hookshot Contributors** ([`NotRexed/Hookshot`](https://github.com/ItsNotRexed/Hookshot)) for authoring the reference static recompilation platform used for `integrations/recomp-c/`.

## [0.2.1] - 2026-11-06

### Added
- **Switch 2 HD Rumble Research & Integration Docs**: Monograph 11 (`docs/research/11-switch2-hd-rumble.md`) analyzing Switch 2 guest IPC vibration commands (`nn::hid::IHidServer` 213, 214, 220), signal routing across DualSense, Switch Pro Controller 1, and Xbox One, root cause of the 2000 ms hanging rumble defect, and early hardware limits.
- **Switch 2 Games Integration Guide**: Integration manual (`docs/integration/switch2-games.md`) detailing command 214 dispatching (credited to neo Luigi / Eglantine PR #155) and routing through RenHDrum's public `_half_` C ABI endpoints.
- **Brontide-NS2 Reference Testbed**: Documented reference test build (0.1.0 beta) based on PokeDinner 2.5.0 by Franseven, validating HD Rumble playback in retail Switch 2 titles.

### Integrations
- **Brontide hook series extended** (`integrations/brontide/`): 11 more patches (0008-0018) on top of 0007: DualSense voice-coil haptics over Bluetooth, Xbox One S rumble wiring, releasing a wired Pro Controller back to the OS on close, the per-controller HD Rumble dialog hooks, and the main on/off switch. Patches 0008, 0009, 0010 and 0018 are named `ui` but only contain their `input_common` part; the dialog itself is in `studio/`. All apply cleanly in order on Eden `989768aa46`.
- **HD Rumble Studio reference code** (`integrations/brontide/studio/`): the Qt dialog, widgets, thunder effect and `renhdrum_pads.h`, as reference code (not a patch).
- **Brontide-NS2 patch series** (`integrations/brontide-ns2/`): command 214 dispatcher (credit: neo Luigi, Eglantine PR #155) plus the RenHDrum thin hook, 4 patches on commit `216b5034c6`, GPL.

### Changed
- `RENHDRUM_VERSION` is now `0x000201`.
- Documentation: the "known limitation" notes about the settings resolver no longer promise a version.
## [0.2.0] - 2026-11-04

### Added
- **Xbox One Rumble**: translates Switch HD Rumble into the four motors of a Microsoft Xbox One controller (left grip, right grip, left trigger, right trigger). Eight kinds of rumble, a rotor model with overdrive, a trigger gate, and a melody that travels left to right. New C ABI: `renhdrum_xbox_rumble_create`, `_destroy`, `_push_half_sample`, `_tick`, `_resend` (`src/xbox/`). Report: `docs/research/10-xbox-one-rumble.md`; guide: `docs/integration/xbox.md`. First shipped in Brontide 1.2.0.

### Changed
- `RENHDRUM_VERSION` is now `0x000200`.

## [0.1.1] - 2026-10-30

### Added
- **DualSense Bluetooth haptics (HID output report `0x32`)**: `renhdrum_dualsense_dsp_build_bt_report` packs the 48 kHz DSP output into 32 stereo frames of signed 8-bit PCM at 3 kHz, with sequence counter and CRC32 (seed `0xA2`), for one report every 10.667 ms. Zero heap allocation (`src/dualsense/bt_haptics.rs`). Report layout learned from [SAxense](https://github.com/egormanga/SAxense) by egormanga (MPL-2.0); implementation written from scratch. First shipped in Brontide 1.1.0.
- **`dualsense_bt_crisp_notes`** in `RenHdcConfig`: crisp notes over Bluetooth, separate from USB and off by default (the 3 kHz stream is coarser than 48 kHz). Appended at the end of the struct; `sizeof(RenHdcConfig)` is unchanged (48 bytes), so hosts built against 0.1.0 keep working.

### Changed
- `RENHDRUM_VERSION` is now `0x000101`.

## [0.1.0] - 2026-10-25

### Added
- **Multi-sample 5 ms AM/FM Envelope & Crisp Notes**: Real-time tactile synthesis supporting `FormatThree` (3x5-bit), `FormatThree7bit` (3x7-bit), and `FormatTwo14bit` (2x14-bit) within 15 ms HID transmission frames, plus crisp attack accentuation (+3 dB / -3 dB) and subtle sub-5-bit low-amplitude floor fallback.
- **Congestion-Free Bluetooth Pacing**: Zero-lag pacing with 150 ms idle refresh, Write-After-Input gating, and a 3-tier Token Bucket scheduler (`HD_BT_LEVELS`: Stable 60 ms, Balanced 45 ms, Quality 35 ms) mitigating half-duplex Bluetooth saturation.
- **DualSense 4-Channel 48 kHz Audio Haptics DSP**: Real-time VCM coil haptics synthesis over USB (channels 3 & 4), 4 ms sliding low-pass frequency filter, non-linear power curve, 0.70 power ceiling, and fixed 256-frame crisp chunk processing.
- **Zero-Allocation C ABI**: Compact C header `include/renhdrum.h` providing stateless encoders, stateful `RenHdcEngine`, and `RenHdcDualSenseDsp` with strictly zero dynamic heap allocations in inner tick and push loops.
- **Upstream SDL3 Integration Patches**: Patch set for `libsdl-org/SDL` (`release-3.4.8`) adding non-blocking idle-gated rumble writes (`SDL_HDRumbleSetNoQueue`, `SDL_HDRumbleSetNoQueueBluetooth`, `SDL_HDRumbleSetBluetoothAfterInput`).
- **Brontide Reference Integration Patches**: Reference thin-hook patch series integrating `renhdrum.dll` into C++ SDL3 emulator runtimes.
- **Technical Documentation & Examples**: Comprehensive integration guides, research monographs, and minimal C / C# host examples.

### Known Limitations
- In `0.1.0`, `renhdrum_settings_resolve` and `renhdrum_dualsense_dsp_create` prioritize reading local override flag files adjacent to the host executable and IPC shared memory / configuration files managed by `Brontide-App` (`Local\RenHDrum_SharedState_v1` and `%APPDATA%\RenHDrum\renhdrum-settings.txt`). A fully pure C ABI configuration injection path (bypassing IPC and local disk files) is planned for `0.2.0`.
