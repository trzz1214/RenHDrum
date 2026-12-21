# Upgrading a RenHDrum host from 0.5.0 to 0.8.0

For emulator and port developers who call the RenHDrum C ABI (`include/renhdrum.h`) directly or through the `integrations/recomp-c` bridge, and who built against `0.5.0`.

**How this was checked (2026-12-21).** Tags `v0.5.0` (`e778da6`) and `v0.8.0` (`493dfdd`), Linux x86_64, rustc 1.97.0. Prototypes were compared from the clang AST of both headers, exports with `nm -D` on both release builds, and runtime behaviour with one C program built against the **0.5.0 header** and run against each library with an empty config directory (harness: [`tests/c/upgrade_05_vs_08_diff.c`](tests/c/upgrade_05_vs_08_diff.c)). Line references are at tag `v0.8.0` unless marked `v0.5.0:`. The header on `main` (`28e47d1`) is byte-identical to `v0.8.0`.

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

The current bridge checks `RENHDRUM_ABI_COMPATIBLE(ver)` (`integrations/recomp-c/bridge/renhdrum_recomp_bridge.c:2940` at `v0.8.0`): same major and library `>=` header.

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

## 7. Reproduce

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
