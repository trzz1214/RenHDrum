# Generic Recomp C Bridge for RenHDrum

A drop-in C/C++ bridge connecting Nintendo Switch static recompilation projects directly to **RenHDrum** (`renhdrum.dll` `0.9.3`), enabling authentic, low-latency **HD Rumble** and **DualSense HD Haptics+** across the supported controllers, complete with a core-driven **HD Rumble** settings store (`renhdrum.ini`) and per-pad compatibility with native recomp rumble.

For deeper architecture notes, lock-ordering rules, standalone Pro Controller fixes, and [real-world lessons from the Longshot, totk-pc-recomp, dkb-pc-recomp and mkw-recomp ports](../../docs/integration/recomp-games.md#11-lessons-from-the-longshot-totk-pc-recomp-dkb-pc-recomp-and-mkw-recomp-ports), see [`docs/integration/recomp-games.md`](../../docs/integration/recomp-games.md).

> [!NOTE]
> **Supported Controllers**: `✅ Sony DualSense / Edge (HD Haptics+)` · `✅ Nintendo Switch Pro Controller` · `✅ Xbox One / Series (RenHDrum & Direct)` · `🧪 DualShock 4 (experimental)` · `🧪 Joy-Con (experimental)` · `🧪 Switch 2 Pro Controller (USB + Bluetooth*, experimental)` · `🧪 Joy-Con 2 (Bluetooth*, experimental)` · `🧪 Xbox 360 and other XInput pads (experimental)` · `🧪 Steam Controller 2026 (experimental)` · `🧪 Steam Deck (trackpad tones, experimental)` · `🧪 Flydigi Apex 5 series (experimental)`. (*The host opens the Bluetooth link.)

---

## Directory Structure

```text
integrations/recomp-c/
├── bridge/
│   ├── renhdrum_recomp_bridge.c   # Worker threads, dynamic DLL/SDL loader, 5-controller bridge, INI store
│   ├── renhdrum_posix.h           # Linux only: Win32 calls of the bridge on pthreads and dlfcn
│   └── renhdrum_recomp_bridge.h   # Public C/C++ interface
├── reference/
│   ├── recomp-c-reference.patch   # Legacy reference patch against Hookshot v2.2.0-rc.2 (GPL-3.0; Hookshot is no longer supported, use longshot-reference.patch for Ocarina of Time)
│   ├── longshot-reference.patch   # Reference patch against Longshot v4.3.1 (d5018a967..eeaac20b6, GPL-3.0-or-later, RenHDrum 0.9.2)
│   ├── totk-reference.patch       # Reference patch against totk-pc-recomp v0.6.0 (4d502eaa..13336ee2, MIT, RenHDrum 0.9.2)
│   ├── totk-0.5.1-reference.patch # Reference patch against totk-pc-recomp v0.5.1 (MIT, RenHDrum 0.7.0, HD Haptics+)
│   ├── totk-0.5.2-reference.patch # Reference patch against totk-pc-recomp v0.5.2 (MIT, RenHDrum 0.8.0, effects)
│   └── dkb-reference.patch        # Reference patch against dkb-pc-recomp v0.5.1 (GPL-3.0-or-later)
└── README.md
```

Note: [mkw-recomp](https://github.com/adriadam10/mkw-recomp) (currently `v0.1.29`) and older [dkb-pc-recomp](https://github.com/Lucas-blip-png/dkb-pc-recomp) builds (`<= v0.5.4`) use the `0.5` bridge (`renhdrum.dll` `0.5.0` only); `dkb-pc-recomp v0.5.5+` uses `0.7.x` (downloaded automatically by its setup).

For feature-by-feature change notes for upstream maintainers:
- **Longshot 4.3.1 + RenHDrum 0.9.2 (current):** [`docs/integration/longshot-4.3.1-renhdrum-0.9.2-changes.md`](../../docs/integration/longshot-4.3.1-renhdrum-0.9.2-changes.md) (history: [`0.9.0`](../../docs/integration/longshot-4.3.1-renhdrum-0.9.0-changes.md), [`4.1.0`](../../docs/integration/longshot-4.1.0-changes.md), [`rh3-on-nightly-895`](../../docs/integration/longshot-hd-haptics-plus-changes.md), [`v3.2.0-rh2`](../../docs/integration/longshot-0.6.0-changes.md))
- **totk-pc-recomp 0.6.0 + RenHDrum 0.9.2 (current):** [`docs/integration/totk-0.6.0-renhdrum-0.9.2-changes.md`](../../docs/integration/totk-0.6.0-renhdrum-0.9.2-changes.md) (history: [`0.6.0-rc4-renhdrum.1`](../../docs/integration/totk-0.6.0-rc4-renhdrum-0.9.0-changes.md), [`0.6.0-rc2-renhdrum.1`](../../docs/integration/totk-0.6.0-rc2-renhdrum-0.9.0-changes.md), [`0.5.2+renhdrum.1`](../../docs/integration/totk-recomp-0.5.2-renhdrum.1-changes.md), [`0.5.1-rh070`](../../docs/integration/totk-hd-haptics-plus-changes.md))
- **Brontide-NS2 1.8.0 + RenHDrum 0.9.0 (current):** [`docs/integration/brontide-ns2-1.8.0-changes.md`](../../docs/integration/brontide-ns2-1.8.0-changes.md) (history: [`1.7.0`](../../docs/integration/brontide-ns2-1.7.0-changes.md))
- **SpaceAnimalsRecomp (Star Fox, `1.3.1-renhdrum.1`, RenHDrum 0.8.0 + Wwise DualSense speaker):** [`docs/integration/starfox-spaceanimals-1.3.1-renhdrum-changes.md`](../../docs/integration/starfox-spaceanimals-1.3.1-renhdrum-changes.md)

---

## 1. What You Need

- **`renhdrum.dll` (`0.9.3`)** placed beside the compiled game executable (Windows x64, built with `+crt-static`).
- **`include/renhdrum.h`** (`RENHDRUM_VERSION` `0x000903` for `0.9.3`) on your compiler include path (and alongside the bridge header).
- **`bridge/renhdrum_recomp_bridge.c`** and **`bridge/renhdrum_recomp_bridge.h`** copied into your host runtime (e.g., `host/rh_bridge.c/.h` or `runtime/renhdrum_recomp_bridge.c/.h`).

The bridge resolves both `renhdrum.dll` and SDL3/SDL2 exports dynamically (`LoadLibraryExW` + `GetModuleHandleA` + `GetProcAddress`), so no `.lib` import library is required at link time.

### Switch Generation (`rh_set_switch_gen`)

Call `rh_set_switch_gen(gen)` **before** `rh_load()`:
- `rh_set_switch_gen(1)` for **Switch 1** titles (`renhdrum_set_nx2_mode(0)`).
- `rh_set_switch_gen(2)` for **Switch 2** titles (`renhdrum_set_nx2_mode(2)`, default).

---

## 2. Safe DLL Loading & Version Check

Never load `"renhdrum.dll"` by bare filename (Windows searches CWD and `PATH` first). In `rh_load()`:

1. Build the absolute path next to the executable using `GetModuleFileNameW`.
2. Load it with `LoadLibraryExW(dll_path, NULL, LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR | LOAD_LIBRARY_SEARCH_SYSTEM32)`.
3. Resolve the 8 required core exports (`renhdrum_version`, `renhdrum_engine_*`, `renhdrum_settings_default`, `renhdrum_set_nx2_mode`).
4. Enforce ABI compatibility against `RENHDRUM_VERSION` (same major version, DLL version `>=` header version):
   ```c
   uint32_t ver = rh.version();
   if (!RENHDRUM_ABI_COMPATIBLE(ver)) {
       /* Unload DLL, claim no controllers, report mismatch via rh_status_line() */
       FreeLibrary(rh.dll);
       return 0;
   }
   ```
   When the DLL is missing, rejects the version check, or lacks a required export, `rh_load()` claims no pads and `rh_status_line()` reports the exact reason while the game falls back to its built-in rumble.
5. Resolve optional exports (`renhdrum_options`, `renhdrum_store_*`, DualSense HD Haptics, Xbox Direct, Steam `mode_tick`/`mode_off`) as "use if present".

---

## 3. Public C Interface & Safe Exit (`rh_shutdown`)

### Legacy Lifecycle & Vibration Functions (Unchanged Signatures)
- `int rh_load(void)` — Loads `renhdrum.dll`, checks ABI compatibility, initializes `RenHdcStore` and `renhdrum.ini`.
- `int rh_sdl_hints(void)` — Call **before `SDL_Init()`**. On SDL 3.4.x (`3004000`–`3004999`), when `renhdrum.dll` loads, `xbox_enabled` is on, and `SDL_GetHint("SDL_JOYSTICK_RAWINPUT")` is `NULL`, sets `SDL_JOYSTICK_RAWINPUT="1"` and returns `1`. Leaves all hints untouched (never sets WGI, XInput, DirectInput, or GameInput) and returns `0` in every other case (SDL 3.5.2+, SDL 3.2.x, SDL2, hint already set, DLL missing, or `xbox_enabled` off).
- `void rh_attach(void *pad)` / `int rh_detach(void *pad)` — Hotplug hooks on controller open/close.
- `int rh_vibration(int side, float al, float fl, float ah, float fh)` — Feeds raw unscaled guest amplitudes and frequencies to all ready RenHDrum pads (returns `1` when at least one pad is handled by RenHDrum).
- `int rh_vibration_for(void *pad, int side, float al, float fl, float ah, float fh)` — Per-pad vibration routing; sends only to `pad` and returns `1` when that pad is handled by RenHDrum (`0` otherwise, so the host keeps standard rumble for unclaimed pads).
- `void rh_permit(int on)` — Pushes neutral `(0, 160, 0, 320)` to both sides when `on == 0`.
- `int rh_is_active(void *pad)` / `int rh_pad_claimed(int i)` / `int rh_pad_is_claimed(void *pad)` — Per-pad ownership queries (by slot index or `SDL_Gamepad *` pointer).
- `void rh_set_enabled(int on)` — Master enable/disable without forgetting tracked pads.
- `const char *rh_status_line(void)` — Live 1-line status (or DLL load/version error) for Controls UI.
- `int rh_ds_render_frames(float *out, int frames)` — Renders 4-channel 48 kHz frames from the first active DualSense DSP.
- `void rh_cleanup(void)` — Delegates to `rh_shutdown()`.

### New `0.5.0` Functions
- `void rh_set_switch_gen(int gen)` — `1` for Switch 1 (`nx2_mode = 0`), `2` for Switch 2 (`nx2_mode = 2`, default). Call before `rh_load()`.
- `void rh_shutdown(void)` — Idempotent, thread-safe shutdown safe to call multiple times and directly from process exit paths **before** `ExitProcess` / `TerminateProcess` (do **not** rely on `atexit`, which `ExitProcess`/`TerminateProcess` bypasses). Stops all worker threads, zeroes Pro/Xbox/DualSense motors, releases DualSense speaker and adaptive triggers, sends `0x86` off (`renhdrum_valve_grip_mode_off`) for Steam Controller 2026, and closes HID handles.
- `int rh_option_count(void)` — Returns the number of rows exposed by `renhdrum_options()`.
- `const RenHdcOption *rh_option_at(int i)` — Returns metadata (`key`, `label`, `help`, `choices`, `kind`, range, `devices`, `tier`, `link`, `requires_row`) for row `i`.
- `int rh_option_get(const char *key, int *out)` — Reads the current integer value from the bridge's `RenHdcStore`.
- `int rh_option_set(const char *key, int value)` — Updates the store, applies changes live (`renhdrum_store_to_config` + `renhdrum_engine_apply_settings`, DualSense DSP/HD Haptics, Xbox/Steam), and saves `renhdrum.ini`.
- `void rh_option_reset(void)` — Resets all core options to recommended defaults, applies live, and saves `renhdrum.ini`.

### New `0.6.0` Functions (Adaptive Trigger Presets)
- `void rh_trigger_preset(int side, uint8_t id, float level)` — Feeds a Tier 2 adaptive trigger preset (`RENHDRUM_TRIG_*`, `side`: `0` = L2, `1` = R2, `level` in `0..1`). Sending `RENHDRUM_TRIG_OFF` (`0`) or letting the 500 ms TTL expire returns the trigger to Tier 1 vibration-reactive triggers (`HD Haptics`).
- `float rh_game_rumble_amp(void)` — Returns the game's latest rumble amplitude (`0..1`, `0` after 60 ms of silence) so game-state trigger layers can synchronize with active rumble.

**Core `HD Triggers` toggle (`dualsense_hd_triggers`):** From `0.7.0`, the game-state trigger switch lives in the core settings table under key `dualsense_hd_triggers` (core label **HD Triggers**; hosts may display **Game-aware triggers** under **HD Haptics+**, gated by `RENHDRUM_OPT_NEEDS_GAME_LAYER`):
- Call `rh_hd_triggers_on()` before manual `rh_trigger_preset(...)`: it returns `1` when `dualsense_haptics`, `dualsense_hd_haptics`, and `dualsense_hd_triggers` are all enabled, and `0` otherwise. When `dualsense_hd_triggers` is toggled off in the menu, the bridge automatically sends `RENHDRUM_TRIG_OFF` to release both triggers back to Tier 1.
- Hosts still compiling against a `0.6.x` core table without `dualsense_hd_triggers` can intercept a host-side key in `rh_option_*`, or upgrade to `0.7.x`.
- Reference implementation: see the **Longshot fork** (`nightly-895`, branch `renhdrum-162`: `host/renhdrum_recomp_bridge.c`, `game/oot_trigger.c`, and `gpu/vk/menu/hd_rumble.cpp`).

### HD Haptics+ (adaptive triggers + game sounds)
When compiled against the `0.9.3` header, `rh_load()` enforces `RENHDRUM_ABI_COMPATIBLE` (same major version `v >> 16` and `DLL >= 0x000903`), so a `0.9.3` host requires `renhdrum.dll` `0.9.3` or newer. When the bridge is compiled against an older header (such as `0.6.x`), optional symbol loading lets `rh_trigger_director_ok()` return `0` and `rh_game_audio_route()` return `RENHDRUM_ROUTE_MAIN` gracefully when paired with an older DLL.

**Adaptive Trigger Director (replaces per-game preset timers):**
- `int rh_trigger_director_ok(void)` — Returns `1` when the loaded `renhdrum.dll` exports the trigger director, `0` otherwise.
- At startup (once): call `rh_trigger_item_rules(rules)` with a `"0xCODE=KIND\n..."` table (`BOW`, `AIM_TOOL`, `SPELL`, `HEAVY`, `GUN`, `VEHICLE`).
- Each game frame: call `rh_trigger_item_code(side, code)` (or `rh_trigger_item(side, kind)`), `rh_trigger_pull(side, depth01)`, and `rh_trigger_ammo(side, n)` (`-1` if unknown). I forward the game's rumble amplitude from `rh_vibration()` and tick the director automatically on the worker thread using the bridge clock, sending `out11` whenever the director is active or falling back to Tier 1 reactive triggers when it returns `0`.
- **Kart racing profile (`RENHDRUM_ITEM_KART`)**: set `rh_trigger_item(0, RENHDRUM_ITEM_KART)` and `rh_trigger_item(1, RENHDRUM_ITEM_KART)`, then call `rh_trigger_racing(steer, accel, in_race)` every input poll (`steer` in `-1..1`, `accel` = `-1` unknown / `0` released / `1` held, `in_race` = `0` or `1`) along with `rh_trigger_pull` for both triggers.
  On DualSense it drives L2 (item notch) and R2 (hop / drift tension and Mini/Super/Ultra tiers); on 4-motor Xbox pads the worker ticks `renhdrum_trigger_director_tick_xbox` and applies its LT/RT level (remembering the last level while unchanged) instead of `tri_update_xbox`.
  Both exports are loaded optionally, so older DLLs without them keep working as before.
- **Trigger strength (`trigger_strength` / `trigger_sensitivity` / legacy `dualsense_trigger_strength`)**: The bridge owns `trigger_strength` (`0–125 %`, step `25`, default `100 %`, `0` = Off) and `trigger_sensitivity` (`Low|Normal|High`, default `Normal`), migrating legacy `dualsense_trigger_strength` / `flydigi_triggers` keys from `renhdrum.ini` via `rh_migrate_trigger_strength`. Presets and the director stay at `100 %` and the bridge scales once immediately before sending through `renhdrum_trigger_scale_force` / `renhdrum_trigger_scale_xbox` (with `renhdrum_tri_trigger_set_force_set(1)` and live `renhdrum_tri_trigger_set_sensitivity` updates; older cores without those four exports keep working without scaling). Call `rh_trigger_test_start(void)` from a Test button so held triggers pulse in sync with the rumble test.
- Menus, cutscenes, or instruments: call `rh_trigger_intent(side, RENHDRUM_INTENT_MENU, 0.0f)` or `RENHDRUM_INTENT_QUIET` to release triggers immediately; when returning to gameplay, call `rh_trigger_intent(side, RENHDRUM_INTENT_NONE, 0.0f)` once so item inference resumes.
- Legacy `rh_trigger_preset(side, id, level)` remains intact for hosts that have not migrated: calling it with `id != RENHDRUM_TRIG_OFF` hands that side back to manual host control until the host calls `rh_trigger_preset(side, RENHDRUM_TRIG_OFF, 0.0f)`.

**Controller Speaker Game Sounds & BARS Classification:**
- At game load: decompress any `.bars.zs` archives in the host and feed them to `rh_sound_table_add_bars(bytes, len)`, then load prefix mapping rules with `rh_sound_table_rules("prefix=CLASS\n...")`.
- `int rh_sound_name_of(uint32_t crc, char *buf, size_t n)` — Looks up the NUL-terminated asset name for a BWAV CRC32 (`0` and `""` if unknown or unsupported by the loaded DLL).
- Per voice / sound: call `cls = rh_sound_classify(wave_head, len)` (`>= 16` bytes starting at `"BWAV"`), query `mask = rh_game_audio_route(cls)`, push to every active DualSense via `rh_game_audio_push(voice_id, cls, pcm, frames, channels, rate)` when `(mask & RENHDRUM_ROUTE_PAD)`, and mix into the host's main output only when `(mask & RENHDRUM_ROUTE_MAIN)`. Call `rh_game_audio_headphones(plugged)` if the host tracks controller headphone state. The bridge automatically calls `renhdrum_game_audio_sync_store` on load, attach, `rh_option_set`, and `rh_option_reset`. From `0.7.2`, controller speaker game-sounds `100 %` equals half the earlier full level (range `0–200 %` unchanged).
- **Settings UI visibility:** Hide option rows whose `flags` bitmask includes `RENHDRUM_OPT_NEEDS_GAME_LAYER` (`1u`) if your host has no game-state trigger layer, hide rows with `RENHDRUM_OPT_NEEDS_GAME_AUDIO` (`2u`) if your game does not push per-sound audio through `rh_game_audio_push` (or already provides its own controller-speaker routing menu), and hide rows with `RENHDRUM_OPT_LEGACY` (`4u`) in new hosts (`dualsense_trigger_strength`, `flydigi_triggers`).

**TotK as the second example** (`reference/totk-0.5.1-reference.patch`, base `v0.5.1`):
- *Game layer on the host, trigger rules in the core.* `runtime/totk_trigger.c` only turns Link's action verbs into the core's generic items and intents: bow = `RENHDRUM_ITEM_BOW` plus the pull depth; a shield block = `RENHDRUM_INTENT_KNOCK` sent next to the verb that marks a hit taken; a shield with a Zonai device attached = the device's sound plus the raise-shield verb, mapped to a light `RENHDRUM_INTENT_ENGINE` for the flamethrower and `RENHDRUM_INTENT_KNOCK` for the cannon shot. Menus, the map and dialogue send `RENHDRUM_INTENT_MENU`. No game-specific knobs are added.
- *Sound classification without a BWAV head.* TotK voices do not point back at the start of their BWAV when played (the game copies the ADPCM coefficients elsewhere), so the host cannot call `rh_sound_classify` per voice. Instead, when the game unpacks a `BARS` archive, the host classifies every entry once with `rh_sound_classify` and records the class by ADPCM coefficient table and address range (next to the existing audio category byte in `runtime/audio_cat.c`). The mixer then looks the class up once per wave buffer and pushes only voices whose class is not `NONE`.
- *Filtering the player's own sounds.* Names shared with NPCs are filtered by pose (bow) and by proximity (`in.volume` x the mix factor), so only Link's own sound reaches the controller speaker.

For a step-by-step checklist when adding HD Haptics+ to a new game, see [`docs/integration/hd-haptics-plus.md`](../../docs/integration/hd-haptics-plus.md#6-adding-hd-haptics-to-a-new-game-checklist).

### New `0.8.0` Features (Effects, Xbox Triggers, Two-Motor Pads)
The bridge in this folder carries all three. The core must be `0.8.0` for them; with an older core every one of them is skipped and the pad behaves as before (the functions are loaded as "use if present").

**Synthesized effects (off by default).** `rh_fx_enable(1)` turns them on. While on, the game's rumble is no longer pushed straight to the controller: every 5 ms the bridge mixes it with the effects you start (`renhdrum_fx_*`, the mixed sample goes to the same Pro / Xbox / DualSense sink as before). With it off, `rh_vibration` is unchanged.
- `int rh_fx_play(uint32_t kind, float strength, float pan)` and `int rh_fx_loop(uint32_t loop_kind, float level, float pan)` start a one-shot (`RENHDRUM_FX_*`) or a continuous layer (`RENHDRUM_FX_LOOP_*`) on every connected pad that takes effects (front = 0); the return value is how many pads accepted it.
- `int rh_fx_play_others(uint32_t kind, float strength, float pan)` works like `rh_fx_play`, but skips DualSense controllers that can receive sound-shaped haptics (`rh_touch_*`) so they do not play both effects.
- Sound-shaped haptics (DualSense, core `0.9.0+`): `rh_touch_hit(info, wait_ms, fixed)`, `rh_touch_push(id, x, n)`, and `rh_touch_reset()` run across every connected DualSense (returning `0` when HD Rumble or effects are off, the core lacks the functions, or no DualSense is attached). `rh_touch_hit` returns one host ID mapped across all DualSense slots in a 16-entry table (oldest evicted when full); `rh_touch_push` returns the smallest sample count accepted across live slots. Detach, DSP replacement, and `rh_shutdown()` reset active voices. Call `rh_touch_use(1)` (default `0`, unchanged) to set the speaker tap level to `0` while keeping `renhdrum_dualsense_dsp_set_game_speaker(dsp, 1)` when `dualsense_game_sounds` is on (USB and Bluetooth); older cores without `set_game_speaker` keep the previous behavior.
- `void rh_fx_state(uint32_t flags)` reports `RENHDRUM_FX_STATE_*` (menu, loading, underwater, ...); call it every frame.
- `int rh_fx_gate(uint32_t key, uint32_t cooldown_ms)` is a host-side cooldown (`1` = allowed).
- `int rh_fx_active_for_current(void)` is `1` when effects are on and a connected pad receives them (including Xbox Direct mode and Steam Controller 2026 grips, not DualSense Standard rumble); use it to label a menu row.
- **Steam Controller 2026 note:** synthesized effects now route to the grips through `RENHDRUM_FAMILY_STEAM` (excluding Steam Input stand-in pads), but this controller has **not yet been hand-tested** with synthesized effects.
- All of them may be called from any thread.

**Two-motor pads.** Xbox 360, Xbox pads without trigger motors and DualShock 4 are created with `renhdrum_xbox_rumble_create_motors(.., 2)`: only the grips are sent, and trigger pulses are folded into the grip on the same side. Direct mode does not apply to them.

**Xbox trigger kicks by situation.** A four-motor Xbox pad gets two `renhdrum_tri_trigger_*` handles (LT, RT). Every 5 ms the worker reads how far each trigger is pulled and whether another button is held, calls `renhdrum_tri_trigger_update_xbox`, and a level above `0` replaces the trigger-motor value. They follow `xbox_reactive_triggers` alone (on by default), not Effects and not `xbox_trigger_rumble`, and are silent while the host reports `SUSPEND` or `HARD_MUTE`. Not used in Direct mode or on two-motor pads. Details: [`xbox.md`](../../docs/integration/xbox.md#10-trigger-kicks-by-situation-four-motor-pads).

### Settings File (`renhdrum.ini`)
The bridge maintains a single `RenHdcStore` and reads/writes `renhdrum.ini` next to the game executable (`key=value` format under `[RenHDrum]`, using the keys from `renhdrum_options()`). When `renhdrum.ini` does not exist, all options start at the core's recommended defaults. Hosts should render their HD Rumble settings UI dynamically from `rh_option_*` (following `docs/integration/ui-guidelines.md`) rather than hardcoding separate rumble keys. If the menu cannot link the bridge directly (Longshot's menu is a separate DLL), expose the same calls through the host's function table, as described in lesson 6 of the integration guide.

### Where to Call `rh_shutdown()` & `SDL_CloseGamepad`
Many static recompilations terminate via `ExitProcess` / `TerminateProcess` (for example on window close or `svcExitProcess`), skipping `atexit` handlers. Call `rh_shutdown()` on every exit path while the game is playing, before `ExitProcess` / `TerminateProcess`, so DualSense speakers and triggers release, Steam grips exit PCM mode and HID handles close. Do not call it from a crash handler. Also call `SDL_CloseGamepad` on every open pad, but only where you can do it on the thread that owns the pads: totk, dkb and mkw-recomp do it right after `rh_shutdown()` in `input_shutdown()`; Longshot polls pads on another thread, so it calls only `rh_shutdown()` (in `hos_close_finish()`). A wired Switch Pro Controller that is never closed stays in `0x30` mode and shows stuck buttons after quitting; see [`docs/integration/recomp-games.md`](../../docs/integration/recomp-games.md#10-pro-controller-reliability-fixes-usable-even-without-hd-rumble).

---

## 4. The Two Runtime Hook Points (`vibration_send` and Per-Pad Loop)

### Hook 1: Guest Vibration Call
Pass raw unscaled guest floats (`amp_low`, `freq_low`, `amp_high`, `freq_high`) before the host's downmix or native HD Rumble.

`rh_vibration(...)` returns `1` when **at least one** connected pad is handled by RenHDrum. Multi-pad hosts should call `rh_vibration_for(...)` per pad and skip standard SDL rumble only for pads that return `1`; otherwise unclaimed pads lose standard rumble:

```c
/* Single-pad host: */
if (rh_vibration(dev, v[0], v[1], v[2], v[3])) {
    return; /* Returns 1 when at least one pad is handled by RenHDrum */
}

/* Multi-pad host (recommended): route each pad independently */
for (int i = 0; i < pad_count; i++) {
    if (rh_vibration_for(pads[i], dev, v[0], v[1], v[2], v[3])) {
        continue; /* Handled by RenHDrum; skip standard SDL rumble for this pad */
    }
    host_send_standard_rumble(pads[i], v[0], v[1], v[2], v[3]);
}
```

> [!NOTE]
> Other controller remappers (such as DS4Windows or Steam Input) can send standard rumble packets that override wired HD haptics; close them when testing.

Wire `PermitVibration` -> `rh_permit(on)`. For Switch 2 titles, ensure `IsOunceVibrationDeviceMounted` returns `1`.

### Hook 2: Per-Pad Polling Loop
Sync the host's master HD Rumble switch with `rh_set_enabled(...)` and skip host rumble only for claimed slots:

```c
if (rh_pad_claimed(i)) {
    continue; /* Prevents double rumble on claimed slots */
}
```

---

## 5. The Supported Controllers

1. **Sony DualSense / DualSense Edge (`054C:0CE6` / `0x0DF2`)**:
   - **USB (Wired)**: Opens an independent 4-channel `48000 Hz` `SDL_AUDIO_F32` stream per wired DualSense (2 s hotplug retry, safe stream teardown under slot lock with automatic fallback & rediscovery if the audio endpoint disappears). Matches each wired DualSense to its own 4-channel audio device using 3-tier priority: (1) SDL 3.6+ runtime container ID properties (`SDL_GetAudioDeviceProperties` + `SDL.audio.device.container_id` vs `SDL.joystick.container_id`), (2) dynamic Windows runtime `CM_Get_Device_Interface_PropertyW(DEVPKEY_Device_ContainerId)` <-> `IMMDeviceEnumerator` (`PKEY_Device_ContainerId`), and (3) fallback `claimed_audio_devices` order. When **HD Haptics+** is enabled (`dualsense_hd_haptics`), activates the speaker channel (`renhdrum_dualsense_dsp_set_speaker` + `renhdrum_hd_haptics_speaker_block`) and drives adaptive triggers (`renhdrum_tri_trigger_*` / `renhdrum_trigger_director_*` + `renhdrum_hd_haptics_trigger_block`) from the single worker thread so trigger packets match state-machine order.
   - **Bluetooth**: Creates the DSP with `crisp_notes = false` (matching core default `dualsense_bt_crisp_notes = false`: over Bluetooth the 3 kHz stream makes per-note accents too strong). Sends combined report `0x36` (`renhdrum_dualsense_dsp_build_bt36_report`: rumble + triggers + Opus speaker audio) when **HD Haptics+** is enabled, or `0x32` (`renhdrum_dualsense_dsp_build_bt_report`) when disabled. Automatically falls back to standard rumble on write failure and restarts the Bluetooth HID worker every 10 s if the link recovers.
2. **Nintendo Switch Pro Controller (`057E:2009`)**:
   - Uses `RenHdcEngine` with `SDL_SendJoystickEffect` (`0x10` packets) and 40 ms wired resend (`RH_RESEND_US`).
   - Settings are resolved from `RenHdcStore` via `renhdrum_store_to_config` + `renhdrum_settings_resolve_pure`. At startup the bridge probes `SDL3.dll` for `SDL_HDRumbleSetNoQueue`, `SDL_HDRumbleSetNoQueueBluetooth`, and `SDL_HDRumbleSetBluetoothAfterInput`; when present (patched `SDL3.dll`), it enables Detailed 5 ms or write-after-input over Bluetooth and no-queue 5 ms over USB, and on unpatched `SDL3.dll` it falls back to Compatible Level 4 over Bluetooth with a 40 ms wired resend.
3. **Microsoft Xbox One S (`XBOXONE` or VID `0x045E`)**:
   - Supports both **RenHDrum** mode (`renhdrum_xbox_rumble_*`, 4 motors scaled by `xbox_strength`) and **Direct** mode (`renhdrum_xbox_direct_*`, driven by `xbox_mode = 1` in `RenHdcStore`). Respects `SDL_PROP_JOYSTICK_CAP_TRIGGER_RUMBLE_BOOLEAN` on SDL3 and zeroes all 4 motors on detach/shutdown.
   - Call `rh_sdl_hints()` before `SDL_Init()` so SDL 3.4.x selects `SDL_JOYSTICK_RAWINPUT=1` (exposing trigger motors with one hint; logs once per attach that trigger rumble works only while the game window is focused). On SDL 3.5.2+ no hint is needed (GameInput v4 exposes all 4 motors).
4. **Steam Controller 2026 (`0x28DE`, PIDs `0x1302` / `0x1303` / `0x1304`, Experimental)**:
   - Created with `renhdrum_valve_grip_dsp_create_ex(..., true)` (40 ppm drift compensation; skips `0x88` writes on `RENHDRUM_VALVE_GRIP_SKIP`).
   - Manages `0x86` PCM mode keep-alives via `renhdrum_valve_grip_mode_tick` (passes `stalled = true` on failed or slow HID writes) and sends `renhdrum_valve_grip_mode_off` on detach and `rh_shutdown()`.
   - Never claims Steam Input virtual stand-in pads (`SDL_GetGamepadSteamHandle(pad) != 0`), releasing grips back to Steam Input if a stand-in appears.
5. **Switch 2 Pro Controller (experimental) (`057E:2069`, USB)**:
   - Uses `RenHdcPro2` (`renhdrum_pro2_*`) to send 64-byte raw HD Rumble 2 reports (`0x02`) via `SDL_SendJoystickEffect` outside the Pro 2 lock.
   - **What the host needs for Pro 2** (either option works):
     1. **Patched SDL3**: Apply SDL3 patches `0001`–`0003` (including [`integrations/sdl3/sdl3-patches/0003-switch2-raw-hd-rumble.patch`](../sdl3/sdl3-patches/0003-switch2-raw-hd-rumble.patch)) and build SDL3 with `SDL_HIDAPI_LIBUSB=ON` (static libusb, or `SDL_HIDAPI_LIBUSB_SHARED=ON` with `libusb-1.0.dll` beside the executable).
     2. **Host-managed virtual joystick (Longshot pattern)**: The host opens and polls the Switch 2 Pro Controller directly and exposes an SDL virtual joystick (`057E:2069`) implementing `SendEffect`. The bridge checks `SDL_IsJoystickVirtual(SDL_GetJoystickID(joy))` and admits `057E:2069` while still ignoring other SDL virtual joysticks (except Joy-Con 2, item 6).
   - **Close Steam completely**: If Steam is running, it claims the Switch 2 Pro interface before the host can send raw reports.
   - **Automatic fallback**: If any `renhdrum_pro2_*` export or `SDL_SendJoystickEffect` is missing, the silent probe fails on attach, or 100 consecutive packets fail (`RH_PRO2_FAILS_MAX`), the bridge unclaims the pad and falls back to normal rumble. On detach or `rh_shutdown()`, it sends 3 silent stop reports before destroying the handle.
6. **Joy-Con 2 (experimental) (`057E:2066` right, `057E:2067` left, Bluetooth)**:
   - The host connects each Joy-Con 2 itself and exposes it as an SDL virtual joystick with that VID:PID. Its `SendEffect` accepts exactly 33 bytes and writes them unchanged to the pad's vibration characteristic every 15 ms, latest wins, always delivering the silent packets. SDL's own USB driver refuses these packets, so a pad on USB keeps the normal rumble.
   - Two halves: each plays its own side. One half alone, or a half driven with `rh_vibration_for(pad, ...)`, plays the stronger side of each band.
   - The two halves are sent about 7 ms apart, so they do not compete for the radio. Keep that spacing in the host's Bluetooth writer.
   - `057E:2068` (SDL's pair) and `057E:2073` (GameCube controller) are never claimed and never receive a packet.
   - **Mouse mode**: keep the pad open when the game enters or leaves Joy-Con 2 mouse mode; do not call `rh_detach`.
7. **Trackpad tones (experimental, option `steam_pad_tones`, default off)**:
   - **Steam Deck (`28DE:1205`, Experimental; [details](../../docs/integration/steam-deck.md), [send feedback](https://github.com/trzz1214/RenHDrum/issues/new?template=controller-test.yml))**: tones and `SDL_RumbleGamepad` drive the same two actuators, so tones replace the normal rumble. The bridge tries **SDL → direct HID (`interface 2`) → normal rumble** in that order:
     - On a real `28DE:1205` pad, the first tone goes through `SDL_SendJoystickEffect` (accepted by SDL `preview-3.5.2` and newer). If SDL accepts it, HID is never enumerated.
     - If SDL refuses the first packet, or the game sees a Steam Input stand-in pad (`SDL_GetGamepadSteamHandle != 0` on `28DE:1205`, or `28DE:11FF` when it is the sole connected controller — stand-in pads skip SDL), the bridge enumerates `28DE:1205` with SDL3 `SDL_hid_enumerate`, opens only `interface 2` via `SDL_hid_open_path`, and sends the 65-byte `0xEA` feature reports with `SDL_hid_send_feature_report`.
     - **Linux rule**: opening `hidraw` on `interface 2` makes the kernel `hid-steam` driver treat a client as active and hide its virtual `/dev/input` gamepad, so a game reading `/dev/input` without Steam running would lose button input. On Linux, a non-stand-in pad only opens HID when `SDL_GetJoystickPath` starts with `/dev/hidraw`; `/dev/input/...` or a missing path keeps normal rumble. Steam Input stand-in pads may open HID because Steam already holds `interface 2`. Windows has no such restriction.
     - If opening `interface 2` is denied or missing, the first HID report fails, or 20 packets in a row fail, the bridge logs once, closes HID if open, and gives the pad back to normal rumble (`rh_vibration` returns `0`). Turning `steam_pad_tones` off stops both actuators and returns the pad; unplugging or `rh_shutdown()` stops both actuators and closes HID.
   - **Steam Controller 2026**: tones go out from the grip thread, on the same HID handle as the grip audio, over USB and Bluetooth. Not through the dongle (`28DE:1304`).
8. **DualShock 4 (`kind == 2`, two motors)**:
   - Follows its own `ds4_enabled` (default on) and `ds4_strength` (0–200 %, default 100 %) options both at attach and on live updates, independent of `xbox_enabled` and `xbox_strength`. Turning `ds4_enabled` off returns the pad to standard rumble; turning it back on re-attaches immediately.
9. **Flydigi Apex 5 (`37D7:2501`, `kind == 3`, Experimental; [send feedback](https://github.com/trzz1214/RenHDrum/issues/new?template=controller-test.yml))**:
   - Grips follow only the master `enable_hd_rumble` switch and `gain`, at a fixed 100 % × `RENHDRUM_FLYDIGI_GRIP_GAIN` (independent of `xbox_enabled` and `xbox_strength`).
   - Force triggers currently follow legacy `flydigi_triggers` (`Off` / `Rumble only` / `Light` / `Medium` / `Strong`, default `Strong`, flagged `RENHDRUM_OPT_LEGACY` and replaced by `trigger_strength` in new hosts), independent of the three `dualsense_*` trigger rows. `Off` releases both triggers once and leaves them alone. `Rumble only` plays rumble-reactive kicks only (ignores item director and host trigger presets). `Light` / `Medium` / `Strong` map to 50 / 75 / 100 %.
   - **Shared trigger director**: when both a DualSense and an Apex 5 are connected with the director active, the director answers each change once and carries one strength level, so `Light` / `Medium` / `Strong` follows DualSense's `dualsense_trigger_strength` row. `Off` and `Rumble only` stay independent on each controller.

---

## 6. Building `renhdrum.dll` with `crt-static`

`RenHDrum`'s `.cargo/config.toml` sets `rustflags = ["-C", "target-feature=+crt-static"]` for `x86_64-pc-windows-msvc`. Run `cargo build --release` from the `RenHDrum` directory and verify with `dumpbin /dependents target\release\renhdrum.dll` that `VCRUNTIME140.dll` is absent. Bundle `renhdrum.dll` beside the game executable alongside `SDL3.dll` (and `SDL2.dll` if used).

---

## License

- Bridge implementation (`renhdrum_recomp_bridge.c`, `renhdrum_recomp_bridge.h`): **MIT OR Apache-2.0**.
- Hookshot reference patch (`reference/recomp-c-reference.patch`): **GPL-3.0**. Credit to **NotRexed** and the Hookshot contributors (legacy reference; Hookshot is no longer supported, use Longshot for Ocarina of Time).
- Longshot reference patch (`reference/longshot-reference.patch`, generated from upstream `v4.3.1` (`d5018a967`) to packaged build `eeaac20b6` for RenHDrum `0.9.2`, excluding `third_party/renhdrum/`, `controller-speaker.test.ts`, menu translations, and pictures): **GPL-3.0-or-later**. Credit to **MagicBeanDev** and the Longshot contributors. See [`docs/integration/longshot-4.3.1-renhdrum-0.9.2-changes.md`](../../docs/integration/longshot-4.3.1-renhdrum-0.9.2-changes.md).
- totk-pc-recomp reference patches (**MIT**, as totk-pc-recomp; credit to the totk-pc-recomp contributors): `reference/totk-reference.patch` (base `v0.6.0`, `4d502eaa..13336ee2`, RenHDrum `0.9.2`, see [`docs/integration/totk-0.6.0-renhdrum-0.9.2-changes.md`](../../docs/integration/totk-0.6.0-renhdrum-0.9.2-changes.md)), `reference/totk-0.5.2-reference.patch` (base `v0.5.2`, RenHDrum `0.8.0`, effects), and `reference/totk-0.5.1-reference.patch` (base `v0.5.1`, `889da4e7`, RenHDrum `0.7.0`, HD Haptics+ bow/shield triggers, BARS sound classification, and controller speaker audio).
- dkb-pc-recomp reference patch (`reference/dkb-reference.patch`, applies cleanly on tag `v0.5.1`, `44ba6b1`; a Switch 2 game, so it calls `rh_set_switch_gen(2)`; only player 1's pad goes through the bridge, player 2 keeps the game's two-motor rumble; it also fixes two `.nx` reading bugs of the installer): **GPL-3.0-or-later**, as dkb-pc-recomp. Credit to Lucas-blip-png and the dkb-pc-recomp contributors.

## Footsteps and shield slide (`surface/`)

`surface/rh_surface.c` + `.h` decide when a footstep or a shield slide should be felt. They never touch a controller: feed them the ground, the foot and `rh_game_rumble_amp()`, then pass the returned cue to `rh_fx_play` / `rh_fx_loop`. Footsteps are off by default and only mark a change of ground. Each game supplies its own name table (`RhGroundName`); unknown names stay silent. Test without a controller: `surface/test_rh_surface.c`.

`rh_fx_play` also plays the matching speaker sound for `RENHDRUM_FX_STEP_*` when the experimental option `dualsense_material_sounds` is on (default off).
