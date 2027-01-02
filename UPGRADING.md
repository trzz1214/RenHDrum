# Upgrading a RenHDrum host to 0.9.3

For emulator and port developers who call the RenHDrum C ABI (`include/renhdrum.h`) directly or through the `integrations/recomp-c` bridge.

## 0.9.2 to 0.9.3

- **Shared `recomp-c` bridge: replace the DLL and the bridge together.** `xbox_trigger_rumble` is now off by default. Bridges up to `0.9.2` also turn the Xbox reactive triggers off when it is off, so an old bridge with a `0.9.3` DLL has silent triggers on an Xbox One / Series pad. Copy the new `renhdrum_recomp_bridge.c` and `.h` and rebuild.
- **Who is affected:** players on an Xbox pad with no saved `xbox_trigger_rumble` value, or after a settings reset. A saved `xbox_trigger_rumble=1` keeps the old behavior. Until the game is rebuilt, turning **Trigger rumble** on brings the triggers back. DualSense, Switch, DualShock 4 and Xbox 360 pads are not affected.
- **Hosts that read the settings store without the bridge:** the new default reaches you too, both as `xbox_trigger_rumble` = `0` and as `xbox_trigger_rumble_off = true` from `renhdrum_store_to_config`. `renhdrum_xbox_rumble_set_trigger_rumble(x, false)` on a four-motor converter drops the trigger pulses instead of moving them to the grips. When the option is off, create the converter with `renhdrum_xbox_rumble_create_motors(bt, 2)`, and recreate it when the player changes the option.
- **Keep the two options apart:** `xbox_reactive_triggers` now requires `xbox_enabled`, not `xbox_trigger_rumble`. Do not hide or disable it when Trigger rumble is off.
- **ABI:** no function or struct changed. A host compiled with the `0.9.3` header requires a `0.9.3` DLL.

## 0.9.1 to 0.9.2

- **DLL swap:** Works without rebuilding for existing calls (`RENHDRUM_ABI_COMPATIBLE`: same major `0`, `DLL >= header`).
- **Rebuild against the `0.9.2` header:** A host compiled with the `0.9.2` header requires a `0.9.2` DLL (older DLLs are rejected).
- **Shared `recomp-c` bridge (audio loss fix):** Pull the updated `renhdrum_recomp_bridge.c` and rebuild. Earlier bridges asked the host to start SDL audio on every retry when a wired DualSense had no Windows speaker; after 256 retries (~21 minutes) SDL restarted audio and closed the game stream. Replacing only `renhdrum.dll` does not fix this. The bridge also now mixes synthesized effects (`rh_fx_*`) in Xbox Direct mode and on Steam Controller 2026 grips.
- **Moment rumble kinds and flag:** Five new one-shot kinds without repeat decay: `RENHDRUM_FX_MOMENT_CHARGE` (`35`), `RENHDRUM_FX_MOMENT_SPLASH` (`36`), `RENHDRUM_FX_MOMENT_CLOTH` (`37`), `RENHDRUM_FX_MOMENT_BLAST` (`38`), and `RENHDRUM_FX_MOMENT_FIRE` (`39`), raising `RENHDRUM_FX_KIND_COUNT` from `35` to `40`. OR `RENHDRUM_FX_MOMENT` (`0x100u`) into `kind` in `renhdrum_fx_play` or `renhdrum_fx_play_curated` to skip front/back attenuation (always active for kinds `35` and above). Unflagged legacy kinds `0..34` are unchanged.
- **Xbox and Flydigi high band:** `RENHDRUM_FAMILY_XBOX` and `RENHDRUM_FAMILY_FLYDIGI` now keep the high band only for moment one-shots (`RENHDRUM_FX_MOMENT` or kinds `35` and above). Unflagged legacy kinds `0..34`, continuous layers, and `renhdrum_fx_tone` still drop the high band.
- **Rust hosts (`bundled-opus`):** Bundled Opus sources are now behind the `bundled-opus` Cargo feature (enabled by default, so existing builds do not change). Disable it with `default-features = false` only when linking your own libopus.

## 0.9.0 to 0.9.1

- **DLL swap:** Works without rebuilding for existing calls (`RENHDRUM_ABI_COMPATIBLE`: same major `0`, `DLL >= header`).
- **Rebuild against the `0.9.1` header:** A host compiled with the `0.9.1` header requires a `0.9.1` DLL (older DLLs are rejected).
- **Shared `recomp-c` bridge:** Pull the updated bridge files if you copy them into a host. In `0.9.0`, the shared bridge ignored `trigger_strength` and `trigger_sensitivity` (it stayed on the standard trigger force set and never scaled reactive trigger kicks). It now applies `trigger_strength` (`0–125 %`) and `trigger_sensitivity` live, migrates legacy trigger keys, and exposes `rh_trigger_test_start()`.
- **Additive exports:** `renhdrum_trigger_director_racing_charge` and `renhdrum_trigger_director_racing_impact` are optional; `TriTrigger` automatically detects hold-to-run games with no host change required.
- **Firm force set sharp hit:** With `renhdrum_tri_trigger_set_force_set(h, 1)` (used by the shared `recomp-c` bridge), sharp hits are now a single `50 ms` full-travel `Feedback` push (strength `8`) instead of a `70 ms` vibration shake; heavy hits, explosions, the standard force set, and Xbox output are unchanged.

## At a glance: DLL swap vs. rebuild

| Built against | DLL swap to `0.9.3`? | What you must do | Jump to |
|---|---|---|---|
| **`0.9.2`** | **Yes, except with the shared bridge** | Loads and runs. With the shared `recomp-c` bridge, replace the bridge files too, or Xbox reactive triggers go silent on new installs. | [0.9.2 to 0.9.3](#092-to-093) |
| **`0.9.1`** | **Yes** (additive ABI), same bridge exception | Drop-in DLL replacement works. Pull the new `renhdrum_recomp_bridge.c` and rebuild to fix the DualSense audio loss bug. | [0.9.1 to 0.9.2](#091-to-092) |
| **`0.9.0`** | **Yes** (additive ABI), same bridge exception | Drop-in DLL replacement works. Rebuild with the `0.9.3` header and bridge for the audio loss fix, racing-director exports, and fixed `trigger_strength` scaling. | [0.9.0 to 0.9.1](#090-to-091) |
| **`0.5.x`** | **No** (if checking `major.minor`) | Rebuild with the `0.9.3` header, library, and (if used) both `recomp-c` bridge files together. Switch to `RENHDRUM_CHECK_ABI()` / `RENHDRUM_ABI_COMPATIBLE`. | [From 0.5.x](#upgrading-a-renhdrum-host-from-050-to-090-via-080) |
| **`0.6.x`** | **Yes** (additive ABI) | Swap works for existing calls, but zero-init `RenHdcConfig` (byte 47), look up `renhdrum_options` rows by `key` (shifted in `0.7.0`), and check Mode 2 feel (`0.7.1`/`0.8.0`) and speaker volume (`0.7.2`). Rebuild for `0.9.x` APIs and the lower BT `0x32` buffer (`64`). | [From 0.6.x](#upgrading-a-renhdrum-host-from-06x-to-090) |
| **`0.7.x`** | **Yes** (additive ABI) | Swap works for existing calls, but zero-init `RenHdcConfig` (byte 47), and check speaker volume (halved in `0.7.2`) and Mode 2 curve (`0.8.0`). Rebuild for `0.9.x` APIs and the lower BT `0x32` buffer (`64`). | [From 0.7.x](#upgrading-a-renhdrum-host-from-07x-to-090) |
| **`0.8.x`** | **Yes** (additive ABI) | Swap works for existing calls, but zero-init `RenHdcConfig` (byte 47) and check the four newly classified devices in `renhdrum_device_classify()`. Rebuild for `RENHDRUM_DS5_BT_BUFFER_LENGTH_DEFAULT = 64`, `RENHDRUM_CHECK_ABI()`, and the new APIs. | [From 0.8.x](#upgrading-a-renhdrum-host-from-08x-to-090) |

> `RENHDRUM_ABI_COMPATIBLE` accepts the same major version (`0`) with `DLL >= header`. A `0.9.3` DLL loads in `0.6.x`–`0.9.2` hosts; a host rebuilt against the `0.9.3` header rejects any older DLL. Always zero-init `RenHdcConfig` (`= {0}`) before loading a `0.9.x` DLL.

---

# Upgrading a RenHDrum host from 0.5.0 to 0.9.0 (via 0.8.0)

If you built against `0.5.0`, follow the verified `0.5.0 → 0.8.0` diff below **and** apply the [`0.8.x → 0.9.0` steps](#upgrading-a-renhdrum-host-from-08x-to-090) at the end of this file (in particular, zero-init `RenHdcConfig` byte 47 and rebuild with the `0.9.0` header for `RENHDRUM_DS5_BT_BUFFER_LENGTH_DEFAULT = 64`).

**How this was checked (2026-12-21).** Tags `v0.5.0` (`e778da6`) and `v0.8.0` (`493dfdd`), Linux x86_64, rustc 1.97.0. Prototypes were compared from the clang AST of both headers, exports with `nm -D` on both release builds, and runtime behaviour with one C program built against the **0.5.0 header** and run against each library with an empty config directory (harness: [`tests/c/upgrade_05_vs_08_diff.c`](tests/c/upgrade_05_vs_08_diff.c)). Line references in this section are at tag `v0.8.0` unless marked `v0.5.0:`.

---

## TL;DR

1. **The ABI is additive.** All 74 functions of `0.5.0` are still exported with identical prototypes; 54 functions were added; no struct field was removed or reordered. The only layout change is `RenHdcOption.flags`, appended at the end (`include/renhdrum.h:117`).
2. **A DLL swap alone is refused** if your host checks `major.minor` (the 0.5 bridge does: `v0.5.0:integrations/recomp-c/bridge/renhdrum_recomp_bridge.c:2170`, `(ver >> 8) != (RENHDRUM_VERSION >> 8)`). Replace header, library and (if used) both bridge files together, and switch to `RENHDRUM_ABI_COMPATIBLE` (`include/renhdrum.h:668`).
3. **Five behaviour changes reach code that only calls 0.5 functions.** The two most likely to surprise a host: a **1 s silence watchdog** stops rumble when the host stops pushing samples, and on **Linux** `renhdrum_settings_resolve` now reads `~/.config/RenHDrum/renhdrum-settings.txt` and lets it override your `config`. Details in section 3.
4. Everything else measured on the 0.5 call surface is **bit-identical**: settings defaults, presets, store defaults, Switch 1 (mode 0) packets, DualSense DSP audio and BT `0x32` reports, Xbox mode 0, triggers, encoders.

---

## 1. Which path are you on

| Your host | What happens with a `0.8.0` library | What to do |
|---|---|---|
| Direct C ABI host with a `major.minor` check | Refused by your own check (`0x000800 >> 8 != 0x0005`). | Rebuild with the `0.8.0` header and `RENHDRUM_ABI_COMPATIBLE`. |
| Direct C ABI host with no version check | Loads and runs: every 0.5 symbol resolves (verified with `nm -D`). Section 3 changes apply. | Still rebuild with the new header to get `RenHdcOption.flags` and the new options rows right. |
| `integrations/recomp-c` bridge `0.5.0` (e.g. `mkw-recomp`, `dkb-pc-recomp <= v0.5.4`) | Refused, falls back to normal rumble (`v0.5.0:.../renhdrum_recomp_bridge.c:2170-2181`). | Replace `renhdrum.h`, `renhdrum_recomp_bridge.c/.h` and the library together. Existing walkthrough: [`docs/integration/mkw-recomp-bridge-0.7-upgrade.md`](docs/integration/mkw-recomp-bridge-0.7-upgrade.md). |

The `0.8.0+` bridge checks `RENHDRUM_ABI_COMPATIBLE(ver)` (`integrations/recomp-c/bridge/renhdrum_recomp_bridge.c:2940` at `v0.8.0`): same major and library `>=` header.

---

## 2. ABI diff, 0.5.0 → 0.8.0

### 2.1 Functions

- Removed: **0**. Signature changed: **0** (clang AST `qualType` compared for all 74).
- Exported library symbols: 74 → 128, exactly matching the header in both versions.
- Added (54), all optional for a 0.5 host:

| Group | Functions | Since |
|---|---|---|
| Device table, diagnostics | `renhdrum_device_classify`, `renhdrum_claim_status_text` | 0.6.0 |
| Test vibration, send-rate meter | `renhdrum_demo_sample`, `renhdrum_test_meter_create/destroy/record/format` | 0.6.0 |
| Switch 2 Pro (`057E:2069`) USB HD Rumble 2, experimental | `renhdrum_pro2_create/destroy/push_half_sample/build_report/silent_report` | 0.6.0 |
| DualSense trigger presets | `renhdrum_trigger_preset_create/destroy/set/tick/set_strength` | 0.6.0 / 0.7.2 |
| DualSense trigger director | `renhdrum_trigger_director_*` (12 functions) | 0.7.0 / 0.7.2 |
| Controller-speaker game audio | `renhdrum_game_audio_sync_store/route/push/headphones` | 0.7.0 |
| BARS/BWAV sound classifier | `renhdrum_sound_table_*` (6 functions) | 0.7.0 |
| Synthesized effects | `renhdrum_fx_*` (14 functions) | 0.8.0 |
| Xbox trigger kicks, 2-motor pads | `renhdrum_tri_trigger_update_xbox`, `renhdrum_xbox_rumble_create_motors` | 0.8.0 |

Full list: run the AST diff in section 7. Per-version notes: [`docs/integration/c-abi-reference.md`](docs/integration/c-abi-reference.md) ("Upgrading from 0.5 to 0.6", "New in 0.7.0–0.7.2", "New in 0.8.0").

### 2.2 Structs

| Struct | Change |
|---|---|
| `RenHdcSettings`, `RenHdcConfig`, `RenHdSideSample`, `RenHdClickSide` | **None** (fields identical; only comments edited). |
| `RenHdcOption` | `uint32_t flags` appended after `requires_row` (`include/renhdrum.h:117`). `sizeof` is **72 bytes in both** on 64-bit (the field fills existing tail padding; measured with gcc x86_64). On 32-bit targets it grows from 52 to 56 bytes (computed from the field list, not compiled here). `renhdrum_options` reports the real stride through `out_stride`, so a host that walks the table with `out_stride` (as the 0.5 docs show, `v0.5.0:docs/integration/c-abi-reference.md:79-83`) is safe either way. |
| New opaque handles | `RenHdcPro2`, `RenHdcTriggerPreset`, `RenHdcTriggerDirector`, `RenHdcSoundTable`, `RenHdcFx`, `RenHdTestMeter`; new value struct `RenHdcDeviceInfo`. |

### 2.3 Macros and header hygiene

- Changed value: only `RENHDRUM_VERSION` (`0x000500` → `0x000800`, `include/renhdrum.h:12`). No 0.5 macro was removed or renumbered.
- About 140 macros added (`RENHDRUM_ABI_COMPATIBLE`, `RENHDRUM_OPT_*`, `RENHDRUM_FX_*`, `RENHDRUM_TRIG_*`, `RENHDRUM_INTENT_*`, `RENHDRUM_SND_*`, `RENHDRUM_FAMILY_*`, `RENHDRUM_CLAIM_*`, `RENHDRUM_PRO2_*`, `RENHDRUM_DEMO_*`).
- The 0.5.0 header used `size_t` without including `<stddef.h>` (clang: `error: unknown type name 'size_t'` when included first); 0.8.0 includes it (`include/renhdrum.h:6`). You can drop any include-order workaround.
- Error codes unchanged: `RENHDRUM_OK 0`, `ERR_NULL_PTR -1`, `ERR_INVALID_ARG -2`, `ERR_DECODE_FAILED -3`.

---

## 3. Behaviour changes that reach 0.5 calls

Each row was reproduced by the harness (0.5 header, both libraries, same inputs) unless marked otherwise.

| # | Area | 0.5.0 | 0.8.0 | Evidence | Host impact |
|---|---|---|---|---|---|
| B1 | Silence watchdog (engine, DualSense DSP, Steam grip, Pro 2) | Last packet holds until the host sends a new sample. | If no `push_*`/`set_*target` arrives for **1 s**, the core feeds silence and sends one stop packet. | `src/backend/nintendo_hd.rs:25` (`SILENCE_WATCHDOG_MS = 1000`), `:372-385`; `src/dualsense/haptics.rs:37,506` (48,000 frames). Harness: Switch Pro USB/BT and Joy-Con streams are byte-identical except one extra all-zero packet at t = last push + 1000 ms; DualSense DSP held at a target drops to 0.000 after 1.0 s on 0.8 and stays at 0.701 on 0.5. Added in 0.6.1 (`e141810`, `CHANGELOG.md:107`). | Hosts that push only on **change** lose sustained rumble after 1 s. Hosts that forward the guest's rumble every frame are unaffected. |
| B2 | Switch 2 games, Mode 2 curve (`renhdrum_set_nx2_mode(2)`): Switch Pro engine, Xbox translation, Xbox Direct | Curve `0.004 / 0.048 / 0.240 / 0.640 / 0.950`. | `0.004 / 0.030 / 0.240 / 0.570 / 0.975`. | `v0.5.0:src/nx2.rs:8` vs `src/nx2.rs:9`. Reference points in the crate's own tests (raw → output, no boost): 0.02: 0.080 → 0.065, 0.05: 0.140 → 0.131, 0.30: 0.440 → 0.405, 0.75: 0.795 → 0.773 (`v0.5.0:src/nx2.rs:257`, `src/nx2.rs:212,258`). Harness: mode 2 packets and Xbox outputs differ; mode 0 identical. Xbox Direct also applies the curve before gain/low_boost since 0.6.1 (`CHANGELOG.md:108`). | Mode 2 is somewhat softer than 0.5 at small and mid amplitudes. Note: the 0.8.0 CHANGELOG compares against the 0.7.1 curve, which was softer still, so its "clear again" wording describes 0.7.1 → 0.8.0, not 0.5 → 0.8. DualSense output in mode 2 is unchanged. Mode 0 (Switch 1 games) is untouched. |
| B3 | `renhdrum_settings_resolve` on Linux/Unix | Read only `%APPDATA%` (Windows) for the app settings file (`v0.5.0:src/ipc.rs:401-403`). | Also reads `$XDG_CONFIG_HOME/RenHDrum/renhdrum-settings.txt`, else `~/.config/RenHDrum/…`, and when present it **replaces** the caller's `config` (`src/ipc.rs:412-427`, `src/ffi.rs:268-289`). | Harness with a file containing `enable_hd_rumble=false`, `hd_rumble_bluetooth_level=4` and a caller config with HD on, level 2: 0.5 → `enabled=1 level=2`; 0.8 → `enabled=0 level=4`; `renhdrum_settings_resolve_pure` → `enabled=1 level=2` on both. Added in 0.6.1 (`19ec714`). | A Linux/Steam Deck user with a stray settings file can silently turn your settings off. Use `renhdrum_settings_resolve_pure` unless you are the Brontide app (header comment, `include/renhdrum.h:92-94`). Windows unchanged. |
| B4 | Options table (`renhdrum_options`, `RenHdcStore`) | 23 rows. | 40 rows. **`dualsense_hd_triggers` is inserted at index 4**, so every row from `dualsense_volume` on moves down by one and `requires_row` values are renumbered (e.g. `xbox_mode` 18 → 19). 16 rows appended at the end (`dualsense_game_sounds*`, `dualsense_snd_*`, `dualsense_trigger_strength`, `ds4_enabled`, `ds4_strength`). Label of key `dualsense_hd_haptics` is now `HD Haptics+` (key unchanged). New `devices` bit `16` = DualShock 4; new `flags` (`RENHDRUM_OPT_NEEDS_GAME_LAYER 1u`, `RENHDRUM_OPT_NEEDS_GAME_AUDIO 2u`). | `src/options.rs:131-133,167`; `v0.5.0:src/options.rs:97-98`; `include/renhdrum.h:102-117`. Harness: identical keys, ranges and defaults for the 22 shared rows apart from the index shift. | Hosts that store or look up rows **by index** break; look up by `key` (keys "never change after release", `include/renhdrum.h:107`). Hosts that draw every row show game-sound and HD-Triggers rows that do nothing unless the host feeds game state/audio: hide rows whose `flags` you cannot satisfy. `store_is_recommended` now covers all 40 keys. |
| B5 | `renhdrum_store_shape_amplitude` input checks | Negative passed through (`-1 → -1`), `NaN → 1`. | Non-finite or `<= 0` → `0` (`src/options.rs:389-391`). | Harness. Since 0.6.0 (`CHANGELOG.md:141`). | Only matters if you relied on the old outputs; `NaN → 1` (full rumble) was a bug. |

### 3.1 Changes in failure behaviour

- **Panics no longer abort the host.** 0.5.0 shipped `panic = "abort"` (`v0.5.0:Cargo.toml:27`) and had no unwind guard in `ffi.rs`. 0.8.0 uses `panic = "unwind"` (`Cargo.toml:27`) and wraps every export in `ffi_guard` (`src/ffi.rs:39-41`, `catch_unwind`). A caught panic returns that function's fallback, usually `RENHDRUM_ERR_INVALID_ARG`, `0` from `renhdrum_engine_tick` ("no packet"), or nothing for `void` functions, so an internal bug now looks like a bad argument. Poisoned mutexes are recovered (0.6.0).
- If you build RenHDrum from source into your binary with `panic = "abort"`, the guard cannot help; 0.7.2 fixed two overflows reachable from hostile input for that case (`CHANGELOG.md:61`).

### 3.2 Verified unchanged (same inputs, both libraries)

`renhdrum_settings_default`, `renhdrum_settings_resolve_pure(NULL)` and `renhdrum_settings_resolve(NULL)` without a settings file (all fields, including `bluetooth_level = 1`; the 0.5 header comment "4 = Compatible (default)" was wrong and is corrected in 0.8, behaviour is the same); `renhdrum_preset_apply/detect` for kinds 0-5; `renhdrum_store_create` defaults and `renhdrum_store_to_config`; null-pointer return codes; Switch Pro / Joy-Con packets in mode 0 up to the watchdog packet; Xbox rumble and Xbox Direct in mode 0; DualSense DSP (`fill_f32`, BT `0x32` report, volume 50/100, `crisp_notes` on/off, modes 0 and 2); `renhdrum_tri_trigger_update`; `renhdrum_dualsense_evaluate_triggers`; `renhdrum_encode_standard_packet`.

Scope of that claim: one scripted input sequence per device (weak ramp, strong hit, mid hold, then silence), not exhaustive.

### 3.3 Ambient inputs (same in 0.5 and 0.8)

Both versions read optional flag files next to the host executable (`hdrumble_*.txt`, `dualsense_haptics_volume.txt`; `src/settings.rs:413-425`) and, on Windows, the Brontide app's shared memory, which overrides `renhdrum_settings_resolve` and `renhdrum_dualsense_dsp_create` arguments (`include/renhdrum.h:289-292`). The flag-file list is unchanged from 0.5 except `renhdrum_fx_tuning.json`, which only the new `renhdrum_fx_*` API reads (`src/fx/mod.rs:238-256`).

---

## 4. Upgrade checklist

1. [ ] Replace `renhdrum.h` and the library (`renhdrum.dll` / `librenhdrum.so` / `librenhdrum.dylib`) **together**. For bridge hosts, also replace `renhdrum_recomp_bridge.c` and `renhdrum_recomp_bridge.h`.
2. [ ] Replace any `major.minor` check with `RENHDRUM_ABI_COMPATIBLE(renhdrum_version())`.
3. [ ] Make sure you push a sample for every guest rumble update (or at least once per second while a rumble should continue) for each claimed pad; otherwise the watchdog (B1) stops it.
4. [ ] Call `renhdrum_settings_resolve_pure` instead of `renhdrum_settings_resolve` unless you deliberately want the Brontide app / settings file to override you (B3).
5. [ ] Walk `renhdrum_options` with `out_stride`, key everything by `key`, never by index (B4). Hide rows whose `flags` you do not support; show DualShock 4 rows (`devices & 16`) only if you route DS4 pads.
6. [ ] Persisted settings: load by key and call `renhdrum_store_set`; unknown/new keys keep their defaults (`store_set` on an unknown key returns `RENHDRUM_ERR_INVALID_ARG`).
7. [ ] Switch 2 titles: re-test feel in Mode 2 (B2); if you expose an intensity slider, `gain` still applies on top.
8. [ ] Treat `RENHDRUM_ERR_INVALID_ARG` from a call you know is well-formed as a possible internal error and log it (section 3.1).
9. [ ] Optional: adopt new APIs by resolving them by name and degrading per feature if absent (snippet 5.5).
10. [ ] Smoke test: Switch Pro USB and BT, one Switch 2 title in mode 2, DualSense USB and BT, Xbox; unplug/replug once; sustained rumble longer than 1 s.

---

## 5. Before / after snippets

### 5.1 Version check

```c
/* 0.5.0 (bridge style): rejects any other minor */
if ((renhdrum_version() >> 8) != (RENHDRUM_VERSION >> 8)) return false;

/* 0.8.0: same major, library >= header */
if (!RENHDRUM_ABI_COMPATIBLE(renhdrum_version())) return false;
```

### 5.2 Settings

```c
/* 0.5.0 */
renhdrum_settings_resolve(&cfg, &settings);       /* on 0.8 + Linux a settings file can override cfg */

/* 0.8.0, any host that is not the Brontide app */
renhdrum_settings_resolve_pure(&cfg, &settings);  /* reads only cfg */
renhdrum_engine_apply_settings(engine, &settings);
```

### 5.3 Options table

```c
int32_t n, stride;
const RenHdcOption *base = renhdrum_options(&n, &stride);
for (int32_t i = 0; i < n; i++) {
    const RenHdcOption *o = (const RenHdcOption *)((const char *)base + (size_t)i * stride);
    if ((o->flags & RENHDRUM_OPT_NEEDS_GAME_LAYER) && !host_has_game_layer) continue;
    if ((o->flags & RENHDRUM_OPT_NEEDS_GAME_AUDIO) && !host_has_game_audio) continue;
    draw_row(o);                                   /* identify rows by o->key, not by i */
}
```

### 5.4 Sustained rumble under the watchdog

```c
/* Forward every guest rumble update, even if the value did not change.
   If your guest path only reports changes, re-push the last value at least every 500 ms. */
if (now_us - pad->last_push_us >= 500000) {
    renhdrum_engine_push_half_sample(pad->engine, now_us, false, pad->l.al, pad->l.fl, pad->l.ah, pad->l.fh);
    renhdrum_engine_push_half_sample(pad->engine, now_us, true,  pad->r.al, pad->r.fl, pad->r.ah, pad->r.fh);
    pad->last_push_us = now_us;
}
```

### 5.5 Optional new functions

```c
/* Load optional exports by name; drop only that feature when one is missing. */
typedef RenHdcXboxRumble *(*create_motors_fn)(bool, int32_t);
create_motors_fn create_motors = (create_motors_fn)GetProcAddress(dll, "renhdrum_xbox_rumble_create_motors");
RenHdcXboxRumble *x = create_motors ? create_motors(is_bt, 2)          /* DS4 / Xbox 360: 2 motors */
                                    : renhdrum_xbox_rumble_create(is_bt);
```

---

## 6. Known caveats

- **`RENHDRUM_ABI_COMPATIBLE` with major 0.** The macro compares `v >> 16`, which is `0` for every `0.y.z`, so a host built with the 0.8 header accepts any later `0.y` library. Re-test before shipping a newer minor next to your build.
- **`renhdrum_set_nx2_mode` is process-global** (`src/nx2.rs:22-30`, `src/ffi.rs:1630-1634`), as in 0.5: one mode for every pad and backend in the process. It accepts any `int32_t` and returns `void`; only `0` and `2` are meaningful.
- **No live DualSense volume setter.** As in 0.5, change `volume_percent` by destroying and re-creating the DSP (`include/renhdrum.h:289-292`).
- **Thread safety is unchanged:** never call a handle's `destroy` in parallel with any other call on that handle; `RenHdcStore` is host-owned and not thread-safe.
- **Bridge platform:** the `recomp-c` bridge README describes a Windows x64 setup (`integrations/recomp-c/README.md:41`); the Linux/macOS guide (`docs/integration/linux-macos.md`) covers the C ABI only and does not mention the bridge.
- **`main` is ahead of `v0.8.0`.** It has unreleased source changes (IPC bool decoding, bridge per-pad routing) with an identical header. This guide describes the `v0.8.0` release.
- **Not checked here:** Windows-only paths (shared memory, WinUSB), Bluetooth `0x36` speaker output over real hardware, and macOS. Only Linux x86_64 builds were compared.

---

## 7. Reproduce (0.5.0 vs 0.8.0)

```bash
git clone https://github.com/trzz1214/RenHDrum && cd RenHDrum
git worktree add ../rh05 v0.5.0 && git worktree add ../rh08 v0.8.0
(cd ../rh05 && cargo build --release --locked) && (cd ../rh08 && cargo build --release --locked)

# 1. Exports: expect no removals
for t in rh05 rh08; do nm -D --defined-only ../$t/target/release/librenhdrum.so | awk '$2=="T"{print $3}' | grep ^renhdrum_ | sort > /tmp/$t.sym; done
comm -23 /tmp/rh05.sym /tmp/rh08.sym          # empty
comm -13 /tmp/rh05.sym /tmp/rh08.sym | wc -l  # 54

# 2. Prototypes: dump with clang and compare (include <stddef.h> first for the 0.5 header)
for t in rh05 rh08; do printf '#include <stddef.h>\n#include "%s"\n' "$PWD/../$t/include/renhdrum.h" > /tmp/$t.c
  clang -std=c11 -fsyntax-only -Xclang -ast-dump=json -Xclang -ast-dump-filter=renhdrum_ /tmp/$t.c > /tmp/$t.ast.json; done

# 3. Behaviour: one binary, 0.5 header, two libraries, empty config dir
gcc -I../rh05/include tests/c/upgrade_05_vs_08_diff.c -o h -L../rh05/target/release -lrenhdrum -lm
mkdir -p /tmp/empty
for t in rh05 rh08; do env -i HOME=/tmp/empty XDG_CONFIG_HOME=/tmp/empty LD_LIBRARY_PATH=../$t/target/release ./h > /tmp/$t.out; done
diff /tmp/rh05.out /tmp/rh08.out   # expect: version, options rows, shape_amplitude(-1/NaN), engine watchdog packet, mode-2 hashes
```

---

# Upgrading a RenHDrum host from 0.6.x to 0.9.0

For hosts built against `0.6.0` or `0.6.1` (`RENHDRUM_VERSION 0x000600` / `0x000601`). Derived from `CHANGELOG.md` entries `0.6.1` through `0.9.0`.

- **DLL swap vs. rebuild:** **Swap works** (`RENHDRUM_ABI_COMPATIBLE`: same major `0`, DLL `>=` header) for hosts that do not touch the new APIs or compile-time defaults. **Rebuild** with the `0.9.0` header and library (plus both `recomp-c` bridge files if used) to get `RENHDRUM_CHECK_ABI()`, `RENHDRUM_DS5_BT_BUFFER_LENGTH_DEFAULT = 64`, `renhdrum_options` rows 24–45 (46 in `0.9.0`; 47 on this branch), and the `0.7.x`–`0.9.0` functions.

Key changes between `0.6.x` and `0.9.0`:

| Since | Change | Action |
|---|---|---|
| `0.6.1` | 1 s silence watchdog across Switch Pro / Joy-Con, DualSense, Steam grip, and Pro 2; Linux reads `$XDG_CONFIG_HOME/RenHDrum/renhdrum-settings.txt` (or `~/.config/RenHDrum/`); Xbox Direct applies Switch 2 curve before gain/low_boost. | Push updates at least once per second for sustained rumble; prefer `renhdrum_settings_resolve_pure` unless you are the Brontide app. |
| `0.7.0` | `dualsense_hd_triggers` **inserted at index 4** of `renhdrum_options` (shifting later rows down by 1); `RenHdcOption.flags` added (fits tail padding on 64-bit, `52 → 56` B on 32-bit); Trigger Director, Game Audio, BARS/BWAV classifier added; `dualsense_hd_haptics` label renamed to `HD Haptics+` (key unchanged). | Walk `renhdrum_options` with `out_stride`, look up rows by `key` (never index), and hide rows with `flags` you cannot satisfy. |
| `0.7.1` / `0.8.0` | Switch 2 Mode 2 curve for Pro 1 / Xbox softened in `0.7.1`, then raised at the small end in `0.8.0` (`0.004 / 0.030 / 0.240 / 0.570 / 0.975`). | Re-test Switch 2 feel in Mode 2. |
| `0.7.2` | DualSense controller-speaker game-sounds volume **halved** (`100 %` now equals old `50 %`); `dualsense_trigger_strength` added; two integer overflows fixed for `panic = "abort"` builds. | Listen to speaker volume in gameplay; rumble is unchanged. |
| `0.8.0` | `renhdrum_fx_*` synthesized effects, Xbox reactive trigger kicks (`renhdrum_tri_trigger_update_xbox`), two-motor converter (`renhdrum_xbox_rumble_create_motors`), `ds4_enabled` / `ds4_strength`, Linux `arm64` build. | Optional: resolve new exports by name; rebuild to adopt them. |
| `0.8.1` | Byte-safe `bool` decoding on Windows shared memory and C/C# `RenHdcConfig`/`RenHdcSettings` inputs; `recomp-c` bridge adds `rh_vibration_for` / `rh_pad_is_claimed` (`rh_vibration` now returns `1` when at least one pad is handled). | Multi-pad bridge hosts: move to `rh_vibration_for()` so unclaimed pads keep standard rumble. |
| `0.9.0` | All items in the [0.8.x → 0.9.0 section](#upgrading-a-renhdrum-host-from-08x-to-090) below: `RenHdcConfig` byte 47 (`xbox_trigger_rumble_off`), speaker path `0x38`, BT `0x32` default buffer `64`, `pro2` ceiling `1002`, 4 newly classified pads, 26 new functions, `RENHDRUM_CHECK_ABI()`. | **Zero-init `RenHdcConfig`** even on a DLL-only swap. |

---

# Upgrading a RenHDrum host from 0.7.x to 0.9.0

For hosts built against `0.7.0`, `0.7.1`, or `0.7.2` (`RENHDRUM_VERSION 0x000700`–`0x000702`). Derived from `CHANGELOG.md` entries `0.7.1` through `0.9.0`.

- **DLL swap vs. rebuild:** **Swap works** (`RENHDRUM_ABI_COMPATIBLE`: same major `0`, DLL `>=` header) with no code changes, **provided** you zero-init `RenHdcConfig` (byte 47 is `xbox_trigger_rumble_off` in `0.9.0`). **Rebuild** with the `0.9.0` header and library (and both `recomp-c` bridge files if used) to get `RENHDRUM_CHECK_ABI()`, `RENHDRUM_DS5_BT_BUFFER_LENGTH_DEFAULT = 64`, and the `0.8.0` / `0.9.0` exports.

Key changes between `0.7.x` and `0.9.0`:

| Since | Change | Action |
|---|---|---|
| `0.7.1` / `0.8.0` | Switch 2 Mode 2 curve for Pro 1 / Xbox softened (`0.7.1`), then raised at the small end in `0.8.0` (`0.004 / 0.030 / 0.240 / 0.570 / 0.975`). | Re-test Switch 2 feel in Mode 2 (from `0.7.1` small rumbles are clearer; from `0.7.0` they remain closer to the console). |
| `0.7.2` | DualSense game-sounds speaker volume **halved** (`100 %` now equals old `50 %`). Only affects hosts upgrading from `0.7.0` / `0.7.1`. | Check speaker volume in gameplay. |
| `0.8.0` | `renhdrum_fx_*`, Xbox trigger kicks, two-motor converter (`DualShock 4` / `Xbox 360`), `ds4_enabled` / `ds4_strength` rows appended to `renhdrum_options` (indices 38–39; existing keys unchanged). | Optional: adopt new exports by name; look up option rows by `key`. |
| `0.8.1` | Byte-safe `bool` decoding; `recomp-c` bridge `rh_vibration` keeps its "at least one pad handled" return value (`rh_vibration_for` for per-pad routing). | Multi-pad bridge hosts: switch to `rh_vibration_for()`. |
| `0.9.0` | All items in the [0.8.x → 0.9.0 section](#upgrading-a-renhdrum-host-from-08x-to-090) below: `RenHdcConfig` byte 47, DualSense speaker path `0x38`, BT `0x32` default buffer `64`, `pro2` ceiling `1002`, 4 newly classified pads, 26 new functions, `RENHDRUM_CHECK_ABI()`. | **Zero-init `RenHdcConfig`** even on a DLL-only swap. |

---

# Upgrading a RenHDrum host from 0.8.x to 0.9.0

For emulator and port developers who call the RenHDrum C ABI (`include/renhdrum.h`) directly or through the `integrations/recomp-c` bridge, and who built against `0.8.0` or `0.8.1` (`RENHDRUM_VERSION 0x000800` / `0x000801`).

**How this was checked (2026-12-22, updated 2026-12-26).** The public `0.8.1` release header (`e23d0bb`) was diffed against the `0.9.0` header: 26 functions added, 0 removed, 0 prototype changes. Struct layouts re-verified by the crate's own tests (`RenHdcConfig` still 48 bytes, `RenHDrumSharedMemory` still 4096 bytes). Behaviour notes below come from the `[0.9.0]` section of `CHANGELOG.md` and the unit tests cited there.

> **On this branch (`[Unreleased]` after `0.9.0`):** `include/renhdrum.h` also includes 5 newer functions (`renhdrum_dualsense_dsp_set_game_speaker`, `renhdrum_touch_look`, `renhdrum_dualsense_dsp_touch_hit`, `renhdrum_dualsense_dsp_touch_push`, `renhdrum_dualsense_dsp_touch_reset` — 31 added vs `tests/abi/renhdrum-0.8.1.h`, 159 total, 0 removed) and `src/options.rs` appends row 46 `flydigi_triggers` (47 rows total). See the `[Unreleased]` section of `CHANGELOG.md`.

---

## TL;DR

1. **The ABI is additive**, like every 0.x bump: a `0.9.0` DLL is a drop-in for a host built with the `0.8.x` header (`RENHDRUM_ABI_COMPATIBLE`: same major, `DLL >= header`), and a host rebuilt with the `0.9.0` header rejects a `0.8.x` DLL. For `RENHDRUM_CHECK_ABI()`: `RenHdcConfig` and `RenHdcSettings` require an exact `sizeof` match; `RenHdcOption` and `RenHdcDeviceInfo` allow the DLL to be larger than or equal to the host header (smaller is rejected).
2. **One struct byte changed meaning:** `RenHdcConfig` byte 47 was tail padding in 0.8.x; in 0.9.0 it is `bool xbox_trigger_rumble_off` (`0` = Xbox trigger rumble on, the default; any non-zero = off). **Zero-init the struct** (`RenHdcConfig cfg = {0};`) or a stale padding byte can silently disable Xbox trigger rumble. Section 1.
3. **26 new C functions** (device table + capability query, Xbox trigger switches, named Xbox trigger effect shapes, kart racing inputs, ABI size check, privacy-safe report writer, trigger ownership, material sounds, Joy-Con 2 packets, Valve trackpad tones, Flydigi Apex 5 reports) plus `RenHdcSupportedDevice`. Section 2.
4. **The options table grew from 40 to 46 rows**, appended at the end (indices 40–45); existing keys and indices are unchanged. Section 3.
5. **DualSense Bluetooth report `0x32` default buffer lowered (`0xFF` → `64`):** `RENHDRUM_DS5_BT_BUFFER_LENGTH_DEFAULT` is compiled into the host, so rebuild with the `0.9.0` header to pick up the lower latency (or pass `0xFF` explicitly to keep the old buffer). Report `0x36` is unchanged.
6. **The `recomp-c` bridge's `rh_vibration()` keeps its 0.8.1 meaning** (returns `1` when at least one pad is handled) — deliberately not reverted; multi-pad hosts route per pad with `rh_vibration_for()`. Section 4.
7. **`renhdrum_device_classify()` now claims four more pads:** Joy-Con 2 (`057E:2066`, `057E:2067`) returns `RENHDRUM_FAMILY_SWITCH2`, Steam Deck (`28DE:1205`) returns `RENHDRUM_FAMILY_STEAM` and Flydigi Apex 5 (`37D7:2501`) returns the new `RENHDRUM_FAMILY_FLYDIGI`; all were `RENHDRUM_FAMILY_NONE`. A host that picks its packet by family alone must check for them first. Section 5.

---

## 1. `RenHdcConfig` byte 47: `xbox_trigger_rumble_off` (zero-init required)

`include/renhdrum.h` appends `bool xbox_trigger_rumble_off;` after `dualsense_hd_haptics_off`. On 64-bit the struct was already 48 bytes in 0.8.x (byte 47 was padding), so the size is unchanged and old hosts keep marshalling the same number of bytes.

The semantics of that byte:

| Byte 47 | Meaning in the 0.9.0 core |
|---|---|
| `0x00` | Xbox trigger rumble **on** (the default; `xbox_trigger_rumble` option = 1) |
| `0x01` … `0xFF` | Xbox trigger rumble **off** (grip motors only) |

- The core decodes the config byte by byte (the 0.8.1 fix), so a garbage byte is read as `true`, never as undefined behaviour — but the *behaviour* is "Xbox trigger rumble off", which a 0.8.x host did not expect from padding.
- **A host built with the 0.8.x header is exposed:** it has no field for byte 47, so anything it leaves in that padding byte decides the flag. Zero-init (`= {0}` / `memset`) before filling fields, or rebuild with the `0.9.0` header and set `xbox_trigger_rumble_off` explicitly.
- Covered by tests: `config_byte_47_is_xbox_trigger_rumble_off_and_resolve_safe` in `src/ffi.rs` (checks `0x00` / `0x01` / `0xFF` through `read_config_sanitized` and confirms `renhdrum_settings_resolve_pure` is unaffected) and the C99 field-by-field `RenHdcSettings` comparison in `tests/c/header_check.c`.
- Related fix: on **two-motor pads** (DualShock 4, Xbox 360 — `renhdrum_xbox_rumble_create_motors(is_bt, 2)`), a saved `xbox_trigger_rumble_off` no longer auto-disables the trigger pulses folded into the grips; only an explicit `renhdrum_xbox_rumble_set_trigger_rumble(h, false)` does (section 2).

## 2. New C ABI in 0.9.0 (26 functions, all optional)

Verified by diffing the `0.8.1` and `0.9.0` headers: added below, removed **0**, prototypes of existing functions unchanged. Like the 0.8.0 additions, load them by name and degrade per feature when absent.

| Function | What it does |
|---|---|
| `const RenHdcSupportedDevice *renhdrum_supported_devices(int32_t *out_count, int32_t *out_stride)` | Static table of every pad the core drives, with `RENHDRUM_ACTUATOR_*` type and `RENHDRUM_CAP_*` bitmask (USB / BT / HD Rumble / audio haptics / 2- or 4-motor ERM / adaptive triggers / speaker / experimental / hardware-verified). Same stride-table shape as `renhdrum_options`; `NULL` out-params are a no-op; never NULL, no allocation. The pad the core refuses (`057E:2073` GameCube) is not listed. |
| `uint32_t renhdrum_device_capabilities(uint16_t vid, uint16_t pid)` | The `RENHDRUM_CAP_*` bitmask for one pad; `0` when the pad is not in the table. A row with `pid == 0` matches any PID of that VID (the Microsoft `045E` wildcard). |
| `int32_t renhdrum_tri_trigger_set_xbox_enabled(RenHdcTriTrigger *h, bool enabled)` | Per-handle switch for the Xbox reactive trigger kicks (default on). Off: `renhdrum_tri_trigger_update_xbox` writes 0 (returning 1 once if it was previously non-zero). DualSense `renhdrum_tri_trigger_update` is unaffected. |
| `int32_t renhdrum_xbox_rumble_set_trigger_rumble(RenHdcXboxRumble *rumble, bool enabled)` | Per-converter switch for LT/RT trigger rumble (default on). Off: `out_motors4[2..4]` stay 0 (not folded into the grips). |
| `void renhdrum_trigger_director_racing(RenHdcTriggerDirector *d, float steer, int8_t accel, bool in_race, uint32_t now_ms)` | Kart racing inputs for the `RENHDRUM_ITEM_KART` profile (value 7): `steer` -1..1, `accel` -1 unknown / 0 off / 1 held, monotonic `now_ms`. Null-safe. On DualSense it drives L2 (item notch) and R2 (hop / drift tension, Mini/Super/Ultra tiers). |
| `int32_t renhdrum_trigger_director_tick_xbox(RenHdcTriggerDirector *d, uint8_t side, uint32_t now_ms, uint16_t *out_level)` | Advances the kart Xbox impulse trigger level for `side` (0 = L2, 1 = R2). Returns 1 = new level written (multiple of 655, scaled by strength), 0 = unchanged or the side is not `RENHDRUM_ITEM_KART`, < 0 = error. |
| `int32_t renhdrum_check_abi(uint32_t header_version, uint32_t sizeof_config, uint32_t sizeof_settings, uint32_t sizeof_option, uint32_t sizeof_device_info)` | Called via `RENHDRUM_CHECK_ABI()` right after loading the DLL. Requires the same major version, `DLL >= header`, exact `sizeof` for `RenHdcConfig` / `RenHdcSettings`, and DLL `sizeof >=` host for `RenHdcOption` / `RenHdcDeviceInfo`. Returns `RENHDRUM_OK` or `RENHDRUM_ERR_ABI_MISMATCH` (`-4`). |
| `int32_t renhdrum_report_write(const char *path)` | Writes a privacy-safe plain-text bug report (DLL version, ABI sizes, supported pads, override flag names as set/unset) with no user name, machine name, serial or personal paths. |
| `int32_t renhdrum_trigger_owner_set(RenHdcTriggerDirector *d, uint8_t side, int32_t owner)` | Sets who drives DualSense trigger `side` (`0` = L2, `1` = R2): `RENHDRUM_TRIGGER_OWNER_RENHDRUM` (`0`, default) or `RENHDRUM_TRIGGER_OWNER_EXTERNAL` (`1`, so a game can keep its own adaptive trigger while HD haptics and speaker stay on). |
| `int32_t renhdrum_xbox_trigger_effect(int32_t effect, float pull01, uint32_t age_ms, uint16_t *out_level)` | Evaluates a named Xbox trigger-motor effect shape (`RENHDRUM_XTRG_*`, starting points for hand tuning, capped at 3 s; output is a multiple of 655). |
| `int32_t renhdrum_dualsense_dsp_play_material(RenHdcDualSenseDsp *dsp, int32_t material, float level)` | Experimental: one short recorded sound (`RENHDRUM_MATERIAL_*`, `level` 0..1) on the DualSense speaker. Returns 1 = started, 0 = silent (option `dualsense_material_sounds` off, which is the default, speaker off, `level` 0 or a game sound playing), < 0 = error. |
| `renhdrum_joycon2_create`, `_destroy`, `_set_solo`, `_push_half_sample`, `_build_report`, `_silent_report` | Experimental: the 33-byte Bluetooth packet of one Joy-Con 2 (handle `RenHdcJoyCon2`). The host owns the Bluetooth link. |
| `renhdrum_valve_tone_create`, `_destroy`, `_push_half_sample`, `_build_report`, `_stop_report` | Experimental: trackpad tones for Steam Deck and Steam Controller (2026) (handle `RenHdcValveTone`). Push samples only when option `steam_pad_tones` is on. |
| `renhdrum_flydigi_rumble_report`, `_trigger_report`, `_info_request`, `_is_apex5` | Experimental: stateless 32-byte HID reports for the Flydigi Apex 5 (grips and force triggers). Guide: [flydigi.md](docs/integration/flydigi.md). |

New header symbols besides the functions: `RENHDRUM_DEVICE_JOYCON2`, `RENHDRUM_JOYCON2_*` (4), `RENHDRUM_VALVE_TONE_*` (3), `RENHDRUM_FAMILY_FLYDIGI 7`, `RENHDRUM_FLYDIGI_*` (4), the `RenHdcSupportedDevice` struct, `RENHDRUM_ACTUATOR_*` (6), `RENHDRUM_CAP_*` (10), `RENHDRUM_ERR_ABI_MISMATCH` (`-4`), `RENHDRUM_ERR_INTERNAL` (`-5`), `RENHDRUM_CHECK_ABI()`, `RENHDRUM_TRIGGER_OWNER_RENHDRUM` / `RENHDRUM_TRIGGER_OWNER_EXTERNAL`, `RENHDRUM_ITEM_KART 7`, six `RENHDRUM_XTRG_*` Xbox trigger effect shapes, `RENHDRUM_MATERIAL_*` (8 and `RENHDRUM_MATERIAL_COUNT`), nine `RENHDRUM_FX_STEP_*` surface kinds plus `RENHDRUM_FX_IMP_LIGHT_TAP` (`RENHDRUM_FX_KIND_COUNT` 25 → 35), and `RENHDRUM_FX_LOOP_ICE_SLIDE`, `RENHDRUM_FX_LOOP_WADE`, and `RENHDRUM_FX_LOOP_HAIL` (`RENHDRUM_FX_LOOP_COUNT` 6 → 9).

Note on the device table: DualShock 4 v1/v2 (`054C:05C4`, `054C:09CC`) **are** listed there (2-motor ERM, USB + BT), but `renhdrum_device_classify()` keeps returning `FAMILY_NONE` for them until DualShock 4 gets its own family constant — use the device table for capabilities and `renhdrum_device_classify()` for claim decisions, as before. Xbox 360 (`045E:028E`, `028F`, `0291`, `02A0`, `02A1`, `02A9`, `0719`) and the original Xbox One (`045E:02D1`) now have explicit rows **before** the `045E` wildcard, so they no longer inherit 4-motor + Bluetooth capabilities they do not have; `RENHDRUM_CAP_HW_VERIFIED` is restricted to the hand-tested Xbox One S (1708) PIDs (`045E:02EA` USB, `045E:0B20` Bluetooth).

## 3. Options table: 46 rows (was 40)

`renhdrum_options` appends six rows at the end — index 40 `xbox_trigger_rumble` (Xbox LT/RT motors join the rumble on four-motor pads, default on), 41 `xbox_reactive_triggers` (LT/RT pulse in sync with game rumble while held, like DualSense HD Haptics+, default on), 42 `dualsense_speaker_taps` (short speaker clicks inferred from rumble; off plays real game audio only, default on), 43 `dualsense_speaker_taps_volume` (0–100 %, step 10, default 60 = earlier level, 0 drops the Bluetooth `0x36` speaker block). Indices 0–39 and all existing keys are unchanged. The 0.8 rule still applies: walk with `out_stride`, identify rows by `key`, never by index; `store_set` on a key the loaded DLL does not know returns `RENHDRUM_ERR_INVALID_ARG`, so keep persisted settings keyed and tolerant. Index 44 `dualsense_material_sounds` (experimental, default off, `RENHDRUM_OPT_NEEDS_GAME_LAYER`) enables `renhdrum_dualsense_dsp_play_material`; hide it unless the host reports surfaces. Index 45 `steam_pad_tones` (experimental, default off) turns on the trackpad tones of the Steam Deck and the Steam Controller (2026).

## 4. `rh_vibration()` (recomp-c bridge): the 0.8.1 meaning stays

`int rh_vibration(int side, float al, float fl, float ah, float fh)` returns `1` when **at least one** connected pad is handled by RenHDrum, `0` when none is. That meaning was introduced with the per-pad routing in 0.8.1 and 0.9.0 **keeps it** — a change back was considered and rejected, so hosts can rely on it staying put.

Consequence for multi-pad hosts: `rh_vibration()` returning `1` does not mean *your* pad was handled. Route per pad with `rh_vibration_for(pad, ...)` and skip standard SDL rumble only for pads that return `1`; otherwise unclaimed pads lose standard rumble. Single-pad hosts may keep using `rh_vibration()` as before.

New bridge functions in 0.9.0:

| Function | What it does |
|---|---|
| `void rh_trigger_external(int side, int on)` | `on = 1`: the game drives the DualSense trigger of `side` (`0` = L2, `1` = R2) itself; RenHDrum releases any force it was holding and sends no more trigger effects there. `on = 0` gives it back. HD haptics and the speaker keep running. Needs a 0.9.0 library (`renhdrum_trigger_owner_set`); may be called before the pad is attached. |
| `const char *rh_bridge_version(void)` | Bridge version as `"X.Y.Z"`, the same string as in the `MANIFEST.json` of `renhdrum-bridge-X.Y.Z.zip`. Log it next to the library version. |
| `uint32_t rh_bridge_abi_major(void)` | Core ABI major version the bridge was built against. The bridge loads any library with the same major and a version at or above its header. |
| `int rh_sdl_hints(void)` | Call before `SDL_Init()`. On SDL 3.4.x (`3004000`–`3004999`), when `renhdrum.dll` loads, `xbox_enabled` is on, and `SDL_JOYSTICK_RAWINPUT` is unset, sets `SDL_JOYSTICK_RAWINPUT="1"` and returns `1`; otherwise leaves all hints untouched and returns `0`. |

Bridge additions in 0.9.0 (all loaded optionally, older DLLs keep working): `rh_material_play(material, level)` for the experimental material sounds (`rh_fx_play` adds the matching one to `RENHDRUM_FX_STEP_*`), `rh_trigger_racing(steer, accel, in_race)` for the kart profile, Xbox trigger levels from `renhdrum_trigger_director_tick_xbox` on Xbox-only setups, rumble-amp feeding into the trigger director, trigger-strength sync, and the 100 ms trigger keepalive on Xbox-only setups. Bluetooth fix: brief DualSense BT write failures no longer drop straight to standard rumble — the bridge falls back only after ≥ 3 failures spread over a ~500 ms window (counter resets on success), so short dropouts no longer leave silent idle gaps.

## 5. Other host-visible changes

- **New device families:** `057E:2066` / `057E:2067` now classify as `RENHDRUM_FAMILY_SWITCH2` with `RENHDRUM_DEVICE_JOYCON2`: use `renhdrum_joycon2_*`, never the 64-byte `renhdrum_pro2_*` report. `28DE:1205` now classifies as `RENHDRUM_FAMILY_STEAM` with `steam_grip_format` `0`: it has no grips, so do not open the grip path; keep the normal rumble and add `renhdrum_valve_tone_*` if you want the tones. `37D7:2501` now classifies as `RENHDRUM_FAMILY_FLYDIGI` (`7`): a two-motor pad with its own reports (`renhdrum_flydigi_*`), or keep the normal rumble.
- **Internal error code:** panics caught at the FFI boundary in functions that previously returned `RENHDRUM_ERR_INVALID_ARG` (`-2`) now return `RENHDRUM_ERR_INTERNAL` (`-5`). Hosts that compare specifically against `-2` for an internal failure will see `-5` instead.
- **DualSense Bluetooth report `0x32` default buffer:** `RENHDRUM_DS5_BT_BUFFER_LENGTH_DEFAULT` changed from `0xFF` to `64` (matching report `0x36`), reducing rumble delay. Because the macro is compiled into the host, rebuild with the `0.9.0` header to pick it up, or pass `0xFF` explicitly to keep the older buffer. Report `0x36` is unchanged.
- **Switch 2 Pro Controller (experimental):** sample encoding now matches console captures (low band first, frequency codes `0..=1023`, linear `0.98` amplitude scaling across all modes so light rumbles feel softer than before, combined `amp_ceiling` default `1002`, the console's limit; pass `450` to keep the old maximum).
- **Xbox trigger rumble (four-motor pads):** `Impact` trigger pulses are stronger and longer (50 ms from send time, 15–40 % instead of 20 ms, 1.5–4 %); `Pulse` beats and two-motor pads keep the old values, and `xbox_trigger_rumble` disables trigger rumble.
- **Xbox sustained rumble** re-emits keepalive refreshes (body every ~1 s, trigger every ~100 ms; Direct mode body every ~1 s): holds longer than ~2 s no longer go silent on SDL. Hosts that forward every guest update are unaffected.
- **DualSense:** `nx2_mode` is snapshotted per side at target submission, so a mode-0 stop can no longer reshape an active Switch 2 mode-2 haptic on the other side (hosts can keep `crisp_notes` on).
- **Synthesized effects:** 9 new surface-footstep kinds, 2 new continuous layers (ice slide, wade), and `RENHDRUM_FX_LOOP_RAIN` is now sparse random droplets instead of a steady high buzz.
- **Docs / ops:** `docs/compatibility.json` is the single source of truth for controller and integration compatibility, validated in CI (`tests/check_compatibility_json.py`: two-way check against `src/device.rs`, `core_version` == `Cargo.toml`); `.github/release.yml` configures GitHub auto-generated release notes; PRs that touch `src/` or `include/` must update `CHANGELOG.md` (label `no-changelog` exempts).

## 6. Upgrade checklist (0.8.x → 0.9.0)

1. [ ] Replace `renhdrum.h` and the library **together**; call `RENHDRUM_CHECK_ABI()` on load (exact `sizeof` for `RenHdcConfig` / `RenHdcSettings`; DLL `>=` host for `RenHdcOption` / `RenHdcDeviceInfo`), and keep `RENHDRUM_ABI_COMPATIBLE(renhdrum_version())` (a `0.9.0` DLL passes an `0.8.x` header check; the reverse does not).
2. [ ] Zero-init every `RenHdcConfig` you build (`= {0}` / `memset`) — byte 47 is now `xbox_trigger_rumble_off`, not padding.
3. [ ] Rebuild against the `0.9.0` header if you want the new `RENHDRUM_DS5_BT_BUFFER_LENGTH_DEFAULT = 64` default for DualSense Bluetooth report `0x32` (or pass `0xFF` explicitly to keep the previous buffer).
4. [ ] Bridge hosts: keep the `rh_vibration()` ≥ 1-pad meaning in mind; prefer `rh_vibration_for()` per pad; if the game has its own adaptive triggers, call `rh_trigger_external(side, 1)`; load the new exports by name and degrade per feature.
5. [ ] Hosts with a settings UI: the options table has 46 rows now — identify by key, hide rows whose `flags` you cannot satisfy.
6. [ ] Smoke test: an Xbox 360 or DualShock 4 pad (2-motor folding), the original Xbox One (`045E:02D1`, no BT), sustained rumble longer than 2 s, and — if you expose triggers — a kart title with `RENHDRUM_ITEM_KART`.
