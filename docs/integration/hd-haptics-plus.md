# HD Haptics+ Integration Guide

HD Haptics+ adds three host-agnostic blocks inside `renhdrum.dll` (`librenhdrum.so` on Linux, `librenhdrum.dylib` on macOS, Tier 2) so emulators and PC recomp ports get context-aware adaptive triggers, routed controller-speaker game sounds, and Nintendo BARS/BWAV sound classification without reimplementing the DSP, timing, or routing rules in every host:

1. **Adaptive Trigger Director (`RenHdcTriggerDirector`)**: translates high-level player intents or equipped item kinds + analog pull depth + game rumble into Tier 2 DualSense trigger presets, with anti-chatter holds, pulse priority, and clean one-shot release back to Tier 1 (`RenHdcTriTrigger`).
2. **Controller Speaker Game Audio (`renhdrum_game_audio_*`)**: routes, resamples, high-passes, ducks, anti-spams, mixes, and soft-limits per-sound game PCM onto DualSense USB channel 1 and Bluetooth `0x36` Opus (`0x93`), while keeping tap synthesis bit-identical when no game audio is active.
3. **BARS / BWAV Sound Classifier (`RenHdcSoundTable`)**: parses decompressed Nintendo `.bars` archives (`AMTA` v1/v3/v4/v5 + `BWAV` CRC32 at `+0x08`) and classifies runtime waves by longest-prefix rules (`prefix=CLASS`).

---

## 1. Call-Flow Diagrams

### Recompiled PC Ports (`recomp-c` hosts)

For drop-in `recomp-c` bridge usage (`rh_trigger_*`, `rh_game_audio_*`, `rh_sound_*`), see [HD Haptics+ (adaptive triggers + game sounds)](../../integrations/recomp-c/README.md#hd-haptics-adaptive-triggers--game-sounds).

```text
Game / Host Load
  |-- decompress *.bars.zs (host Zstd) --> renhdrum_sound_table_add_bars(tbl, bytes, len)
  |-- renhdrum_sound_table_set_rules(tbl, "Weapon_=WEAPON\n...")
  |-- renhdrum_trigger_director_set_item_rules(dir, "0x1E=BOW\n...")
  v
Per Game Tick
  |-- player item / pull / ammo / intent --> renhdrum_trigger_director_{item,pull,ammo,intent}
  |-- game rumble amplitude              --> renhdrum_trigger_director_game_rumble
  |-- renhdrum_trigger_director_tick(dir, side, now_ms, out11)
  |     `-- returns 1 -> send out11 (Tier 2); returns 0 -> fall back to Tier 1 TriTrigger
  v
Audio Decode / Mixer
  |-- wave_head (>= 16 B at "BWAV") --> cls = renhdrum_sound_table_classify_wave(tbl, wave_head, len)
  |-- mask = renhdrum_game_audio_route(dsp, store, cls)
  |-- if (mask & RENHDRUM_ROUTE_MAIN) -> mix into host main output
  `-- if (mask & RENHDRUM_ROUTE_PAD)  -> renhdrum_game_audio_push(dsp, voice_id, cls, pcm, frames, ch, rate)
  v
Output Threads
  |-- USB audio callback -> renhdrum_dualsense_dsp_fill_f32 (mixes game audio + taps into ch 1)
  |-- Bluetooth worker   -> renhdrum_dualsense_dsp_build_bt36_report (Opus packet 0x93)
  `-- HID input thread   -> renhdrum_game_audio_headphones(dsp, plugged)
```

### Switch / Switch 2 Emulators (`audio_core` integration)

Emulators that cannot read game-specific item structs directly can still drive `RenHdcSoundTable` + `renhdrum_game_audio_*` generically across Nintendo AAL (`BARS` + `BWAV`) games by inspecting guest buffers when `audio_core` attaches a `WaveBuffer` to a voice (`VoiceInfo` / `PoolMapper`):

```text
RomFS Mount (once per game)
  `-- host reads & decompresses Sound/Resource/*.bars.zs -> renhdrum_sound_table_add_bars(tbl, ...)

audio_core Voice Update (once when WaveBuffer is attached, NOT inside the 5 ms decode loop)
  |-- guest_addr = AddressInfo::GetCpuAddr() inside MemoryPoolInfo
  |-- probe backward 64-byte aligned offsets from guest_addr within the same MemoryPoolInfo:
  |     -0x80 (1 ch), -0xC0 (2 ch), -0x100 (3 ch), -0x140 (4 ch),
  |     -0x1C0 (5 ch), -0x200 (6 ch), -0x240 (7 ch), -0x280 (8 ch)
  |-- verify "BWAV" magic + BOM (0xFFFE) + ChannelInfo[0]+0x34 == probe offset
  |-- latch voice_id -> cls via renhdrum_sound_table_classify_wave(tbl, bwav_head, >=16)
  |     |-- multi-channel voices launched in the same frame share channel 0's class
  |     `-- streaming voices keep the class latched from the initial prefetch BWAV packet
  v
audio_core Voice Decode Output
  |-- mask = renhdrum_game_audio_route(dsp, store, latched_cls)
  |-- if (mask & RENHDRUM_ROUTE_MAIN) -> keep voice in emulator main mix
  |-- if (mask & RENHDRUM_ROUTE_PAD)  -> renhdrum_game_audio_push(dsp, voice_id, latched_cls, ...)
  `-- if !(mask & RENHDRUM_ROUTE_MAIN) -> mute voice in main mix (Controller only)
```

---

## 2. Adaptive Trigger Director (`RenHdcTriggerDirector`)

`RenHdcTriggerDirector` drives L2 (`side = 0`) and R2 (`side = 1`) independently on top of `TriggerPreset` (Tier 2). Check `renhdrum_store_get(store, "dualsense_hd_triggers", &on)` before applying Tier 2 trigger blocks if your host exposes the `HD Triggers` toggle.

Optional global force level: hosts apply `trigger_strength` (`0..125 %`, step `25`, `0` = Off, default `100`) right before writing the 11-byte DualSense/Apex 5 trigger effect (`renhdrum_trigger_scale_force`) or Xbox trigger level (`renhdrum_trigger_scale_xbox`). For rumble-following triggers (`RenHdcTriTrigger`), hosts can also select the firm force set (`renhdrum_tri_trigger_set_force_set(h, 1)`) and sensitivity (`renhdrum_tri_trigger_set_sensitivity(h, 0..=2)`). Legacy hosts may still use `renhdrum_trigger_director_set_strength(d, percent)` and `renhdrum_trigger_preset_set_strength(h, percent)` (`dualsense_trigger_strength`, marked `RENHDRUM_OPT_LEGACY`).

### Modes of Use
- **Direct intent (`renhdrum_trigger_director_intent`)**: host reports semantic intents (`RENHDRUM_INTENT_*` `0..12`, including `RENHDRUM_INTENT_KNOCK = 12`) with `level` in `0.0..=1.0` and monotonic `now_ms`. Direct sustained intents override item inference until released or replaced.
- **Item-driven (`_set_item_rules`, `_item` / `_item_by_code`, `_pull`, `_ammo`)**: host loads a newline-separated rules string (`0x1E=BOW`, `#` comments) and forwards the equipped item code/kind, analog pull depth (`0.0..=1.0`), and ammo (`-1` = unknown). I infer `DRAW`, `AIM`, `CHARGE`, `ENGINE`, `BRAKE`/`THROTTLE`, `FIRE`, `EMPTY`, and `IMPACT` automatically.

### Built-In Arbitration & Safety Rules
- **80 ms anti-chatter hold**: newly equipped items (`_item` / `_item_by_code`) and newly requested sustained intents must stay active for `>= 80 ms` before switching presets. Note: `_item` does not take `now_ms`, so its 80 ms timer starts on the next `_pull` or `_tick` call.
- **150 ms pulse priority & timeout**: event intents (`FIRE`, `EMPTY`, `IMPACT`, `KNOCK`) take priority for `150 ms` (`50 ms` for `KNOCK`), then restore an active sustained intent or emit one `OFF`. If the host stops feeding a sustained intent or pull updates for `> 150 ms`, I emit **one** `OFF` (`[0x05, 0..0]`) and then return `0` on subsequent ticks so the host falls back to Tier 1 (`renhdrum_tri_trigger_update`).
- **Rumble modulation with 30% floor**: while `CHARGE` or `ENGINE` is active, `renhdrum_trigger_director_game_rumble(d, amp01, now_ms)` modulates trigger strength with hysteresis (on at `0.03`, off below `0.015` for `100 ms`), never dropping below `30%` of the base level.
- **Menu & quiet release**: `RENHDRUM_INTENT_MENU` and `RENHDRUM_INTENT_QUIET` immediately release both triggers (`L2` and `R2`) and ignore events and item-based inference until the host calls `_intent(..., RENHDRUM_INTENT_NONE, ...)` or another sustained intent.

### Kart racing (`RENHDRUM_ITEM_KART`)
Equip `RENHDRUM_ITEM_KART` (`7`) on L2 (`side = 0`, item notch, relaxed while held) and R2 (`side = 1`, hop notch when released, steer-weighted drift tension plus Mini/Super/Ultra charge tiers at `0.8 / 2.0 / 3.8 s` while held and moving). The host must call `renhdrum_trigger_director_racing` on every input poll; leaving a race or missing updates for `> 350 ms` releases both triggers immediately. If the game exposes real drift charge events, call `renhdrum_trigger_director_racing_charge(dir, level)` (`0..3` switches to game-reported mode and disables the internal timer, `> 3` clamps to `3`, `< 0` restores timer mode; R2 holds constant light `Feedback` `start = 2, strength = 1` and each newly reached higher tier emits one `40 Hz`, `60 ms` `Vibration` jolt at strength `4 / 6 / 8` [Xbox `0.20 / 0.32 / 0.45`]; reporting while not drifting is treated as `0`; releasing R2, stopping, leaving the race, or `reset()` clears any jolt and resets the tier to `0` while staying in game-reported mode). Impact spikes from `renhdrum_trigger_director_game_rumble` trigger a single short jolt on held triggers (max once per `1.2 s`) unless the host calls `renhdrum_trigger_director_racing_impact(dir, level)` (`0` switches to game-reported collision mode with no rumble guessing, `> 0` jolts every held trigger with a `300 ms` cooldown, `< 0` restores rumble guessing). Force scales with `renhdrum_trigger_director_set_strength` (minimum `1` for active commands, `Off` stays `Off`). On Xbox controllers, poll `renhdrum_trigger_director_tick_xbox` for RT/LT impulse trigger levels.

```c
renhdrum_trigger_director_item(dir, 0, RENHDRUM_ITEM_KART);
renhdrum_trigger_director_item(dir, 1, RENHDRUM_ITEM_KART);
renhdrum_trigger_director_pull(dir, 0, l2, now_ms);
renhdrum_trigger_director_pull(dir, 1, r2, now_ms);
renhdrum_trigger_director_racing(dir, steer, accel, in_race, now_ms);
/* Optional: override drift timer with real game charge tier (0..3, -1 = timer). */
renhdrum_trigger_director_racing_charge(dir, drift_tier);
/* Optional: switch to game-reported collisions (0 = arm, > 0 = hit now, -1 = rumble guess). */
renhdrum_trigger_director_racing_impact(dir, impact_level);
if (renhdrum_trigger_director_tick(dir, 1, now_ms, out11) == 1) send_ds5_r2(out11);
if (renhdrum_trigger_director_tick_xbox(dir, 1, now_ms, &rt_lv) == 1) send_xbox_rt(rt_lv);
```

---

## 3. Controller Speaker Game Audio & Sound Classes

The core defines **10 generic sound classes** (`RENHDRUM_SND_*`) plus `RENHDRUM_SND_NONE` (`0`). Per-game sound names map to these classes via rules rather than per-game sliders; players only tune the master switch, volume (`0–200%`; from `0.7.2`, `100 %` equals half the earlier full level, while HD Haptics+ rumble is unchanged), preset (`Minimal`, `Standard`, `Extended`), and per-class routing (`Off`, `Controller only`, `Both`).

| Constant | ID | Settings Key | Minimal | Standard (Default) | Extended | Typical Sounds |
|---|---:|---|---|---|---|---|
| `RENHDRUM_SND_NONE` | `0` | — | Off | Off | Off | Unclassified / excluded audio |
| `RENHDRUM_SND_DEVICE` | `1` | `dualsense_snd_device` | Controller only | Controller only | Controller only | Handheld scanner, radio, companion voice |
| `RENHDRUM_SND_WEAPON` | `2` | `dualsense_snd_weapon` | Off | Both | Both | Bow draw, reload, dry-fire, mechanical clicks |
| `RENHDRUM_SND_HIT` | `3` | `dualsense_snd_hit` | Off | Both | Both | Block, parry, melee impact, hit confirm |
| `RENHDRUM_SND_PICKUP` | `4` | `dualsense_snd_pickup` | Off | Both | Both | Coins, rupees, ammo, item pickups |
| `RENHDRUM_SND_UI` | `5` | `dualsense_snd_ui` | Off | Both | Both | Short menu / HUD chimes |
| `RENHDRUM_SND_ALERT` | `6` | `dualsense_snd_alert` | Controller only | Controller only | Controller only | Low health, weapon nearly broken, incoming warning |
| `RENHDRUM_SND_ENV` | `7` | `dualsense_snd_env` | Off | Off | Both | Light rain, water, wind detail |
| `RENHDRUM_SND_INSTRUMENT` | `8` | `dualsense_snd_instrument` | Off | Both | Both | Handheld musical instrument (e.g. Ocarina) |
| `RENHDRUM_SND_RACE` | `9` | `dualsense_snd_race` | Off | Both | Both | Race start countdown, lap chime |
| `RENHDRUM_SND_DRIFT` | `10` | `dualsense_snd_drift` | Off | Both | Both | Drift sparks, rail grind, wall ride |

### Never Route to the Controller Speaker (`RENHDRUM_SND_NONE`)
Leave these out of your classification rules (or override specific prefixes to `=NONE`) so they stay exclusively on the main speakers:
- Background music (BGM) and title/cutscene scores
- Thick continuous ambient beds (wind/crowd/room tone)
- Loud 3D explosions, heavy gunfire, and cinematic finishers
- Direct non-radio NPC/story dialogue

### Automatic Fallback & DSP Behavior
- **Automatic fallback to main**: `renhdrum_game_audio_route(dsp, store, cls)` returns a bitmask of `RENHDRUM_ROUTE_MAIN` (`1`) and `RENHDRUM_ROUTE_PAD` (`2`). Whenever a class is configured as `RENHDRUM_SND_PAD` (`Controller only`), I automatically fall back to `RENHDRUM_ROUTE_MAIN` if master switches are off, controller speaker volume is `0`, headphones are plugged (`renhdrum_game_audio_headphones(dsp, 1)`), explicit speaker level is `0`, or `dsp` is `NULL` / a non-DualSense Steam grip handle.
- **Store synchronization**: call `renhdrum_game_audio_sync_store(dsp, store)` on startup and whenever settings change so `push` and `route(..., NULL, ...)` share the store's modes and volume. Both `dsp` and `store` may be `NULL` when calling `renhdrum_game_audio_route`.
- **DSP pipeline (`src/dualsense/game_audio.rs`)**: up to 16 voices in fixed 8192-sample rings (zero heap allocations after the first push), stereo-to-mono downmix, linear resampling to 48 kHz (high-frequency sources away from 48 kHz experience mild linear-interpolation roll-off/aliasing), `> 100 ms` voice expiry, `< 60 ms` `-6 dB` anti-spam on `PICKUP`/`UI`, priority ducking (`DEVICE`/`ALERT` duck lower classes by `-9 dB`; `HIT` ducks `PICKUP`/`ENV`/`DRIFT`; 150 ms linear release), 2nd-order Butterworth ~250 Hz high-pass filter, `0–200%` speaker gain (from `0.7.2`, `100 %` equals half the earlier full level), mix with tap synthesis, and soft limiting at `0.89 FS`.
- **Thread safety**: `renhdrum_game_audio_push` runs on the game/audio-decode thread under a short `dsp` mutex; `fill_f32` / `build_bt36_report` run on the audio/Bluetooth thread; `headphones` is lock-free atomic; `sync_store` runs on the UI/game thread; `store` itself is single-threaded/host-owned.

---

## 4. BARS / BWAV Sound Classifier (`RenHdcSoundTable`)

- **Decompression is host-side**: `renhdrum.dll` carries zero external decompression crates; decompress `.bars.zs` with Zstd in the host before calling `renhdrum_sound_table_add_bars(tbl, bytes, len)`.
- **Multiple archives & duplicate waves**: call `add_bars` for each `.bars` archive; entries accumulate. When multiple `AMTA` metadata blocks share one `BWAV` sample (a many-to-one mapping seen in titles such as *Animal Crossing: New Horizons*), I keep the first name in table order.
- **Longest-prefix matching**: `renhdrum_sound_table_set_rules` accepts `prefix=CLASS` lines (`#` comments). Longest prefix wins, allowing a specific `Weapon_Bow_Bgm=NONE` rule to carve out exceptions inside `Weapon_=WEAPON`.
- **Runtime lookup**: pass `>= 16` bytes starting at `"BWAV"` to `renhdrum_sound_table_classify_wave(tbl, wave_head, len)` to read the CRC32 at `+0x08` and resolve the `RENHDRUM_SND_*` class. Use `renhdrum_sound_table_name_of` for logging or rule authoring.

---

## 5. Minimal C Example

```c
#include "renhdrum.h"

void example_tick(
    RenHdcDualSenseDsp *dsp,
    RenHdcStore *store,
    RenHdcTriggerDirector *dir,
    RenHdcSoundTable *tbl,
    const uint8_t *bwav_head,
    const float *sfx_pcm,
    size_t sfx_frames,
    uint32_t now_ms
) {
    /* 1. Trigger director: equip bow on R2, pull 75%, evaluate Tier 2 block. */
    uint8_t trig11[11];
    renhdrum_trigger_director_set_item_rules(dir, "0x1E=BOW\n0x07=HEAVY\n");
    renhdrum_trigger_director_item_by_code(dir, 1 /* R2 */, 0x1E);
    renhdrum_trigger_director_pull(dir, 1, 0.75f, now_ms);
    if (renhdrum_trigger_director_tick(dir, 1, now_ms, trig11) == 1) {
        uint8_t ds5_block[RENHDRUM_DS5_EFFECTS_SIZE];
        renhdrum_hd_haptics_trigger_block(1, trig11, ds5_block);
        /* send ds5_block over USB HID or pass to bt36_report */
    }

    /* 2. Classify wave from BWAV header (+0x08 CRC32) and route audio. */
    int32_t cls = renhdrum_sound_table_classify_wave(tbl, bwav_head, 16);
    int32_t route = renhdrum_game_audio_route(dsp, store, cls);
    if (route & RENHDRUM_ROUTE_PAD) {
        renhdrum_game_audio_push(dsp, 42u, cls, sfx_pcm, sfx_frames, 1, 48000);
    }
    if (route & RENHDRUM_ROUTE_MAIN) {
        /* mix sfx_pcm into host main audio output */
    }
}
```

---

## 6. Adding HD Haptics+ to a New Game (Checklist)

1. **Wire the bridge and menu first**: integrate `renhdrum_recomp_bridge.{c,h}` (or the C ABI directly) and build the HD Rumble settings page following [`ui-guidelines.md`](ui-guidelines.md) (active-controller card, merged **Rumble type**, **Game-aware triggers** and **Game sounds on the controller** hidden unless **HD Haptics+** is selected).
2. **Triggers — map player state, not knobs**: find reliable player-state signals in the game (equipped weapon or tool, analog trigger pull depth, hit or shield-block impact) and feed them into `RenHdcTriggerDirector` using `RENHDRUM_ITEM_*` and `RENHDRUM_INTENT_*`. Do not add per-game sliders or tuning knobs.
3. **Controller speaker — discover and classify sounds**: enable `rh_sound_name_of` logging for one play session, gather the sound names heard during normal gameplay, write longest-prefix `prefix=CLASS` rules (leaving BGM, ambient beds, explosions, and direct dialogue as `NONE`), and start from the `Standard` preset.
4. **Filter the player's own sounds**: when a sound name is shared between the player and NPCs, filter by player pose/state (such as aiming a bow) and by proximity (`volume * mix >= threshold`, for example `0.35` in TotK) so distant NPC sounds stay on the main speakers.
5. **Handle games without a BWAV header at playback time**: if the audio mixer does not keep a pointer back to the `"BWAV"` header (as in TotK), classify every entry once when the game unpacks a `BARS` archive and look up the class at decode/mix time via the ADPCM coefficient table or buffer address range.
6. **Run the manual test list**: test over both **USB** and **Bluetooth**, plug a **headset into the controller** (confirm `Controller only` sounds automatically fall back to main/headset audio), and toggle **Game-aware triggers** (`dualsense_hd_triggers`) **off** mid-game (confirm both triggers immediately drop back to Tier 1 without staying stiff).

---

## 7. Synthesized effects (`renhdrum_fx_*`)

(Numbered 7, not 4, so existing section numbers and anchors stay stable.) Idea of layering short synthesized effects on top of game rumble: thanks to the [Pulse of Time](https://github.com/Balemuni/pulse-of-time) project. The effect set here is my own design.

`RenHdcFx` has **no output of its own**. It makes `RenHdSideSample` every 5 ms and mixes it with the game's HD Rumble sample; you feed the mixed result into the sink you already use, so every controller gets it (USB, Bluetooth, Pro, Xbox, Steam).

```
game state --> renhdrum_fx_state / _play / _loop / _grab
                        |
every 5 ms:  renhdrum_fx_mix(fx, now, game_l, game_r, &out_l, &out_r)
                        |--> renhdrum_dualsense_dsp_set_target / renhdrum_engine_push_sample /
                        |    renhdrum_xbox_rumble_push_half_sample / renhdrum_pro2_push_half_sample
                        |
             renhdrum_fx_take_trigger_pulse(fx, side, now, &lvl) == 1
                        `--> renhdrum_trigger_director_intent(d, side, RENHDRUM_INTENT_IMPACT, lvl, now)
             renhdrum_fx_take_trigger_hold(fx, side, now, &lvl) == 1   (only while a grab is held)
                        `--> renhdrum_trigger_director_intent(d, side, RENHDRUM_INTENT_CHARGE, lvl, now)
```

Calls (see `include/renhdrum.h` for the exact signatures): `renhdrum_fx_create(family)`, `renhdrum_fx_destroy`, `renhdrum_fx_play(fx, kind, strength, pan, front, now_ms)`, `renhdrum_fx_loop(fx, loop_kind, level, pan, now_ms)`, `renhdrum_fx_state(fx, flags, now_ms)`, `renhdrum_fx_mix`, `renhdrum_fx_take_trigger_pulse`, `renhdrum_fx_grab(fx, on, level, now_ms)`, `renhdrum_fx_take_trigger_hold`, `renhdrum_fx_gate(fx, key, cooldown_ms, now_ms)`, `renhdrum_fx_settle(fx, key, value, hold_ms, now_ms)`, plus (`0.8.0+`) `renhdrum_fx_tone`, `renhdrum_fx_play_curated` and `renhdrum_fx_loop_curated` (see below). Signatures and return codes: [C ABI Reference, section 5g](c-abi-reference.md#5g-synthesized-effects-renhdcfx-v080). `strength` is `0..1`, `pan` is `-1` (left) to `+1` (right), `front` is `-1` (behind) to `+1` (ahead). `play`/`loop` return `RENHDRUM_FX_DROPPED` (not an error) when swallowed by a cooldown, `SUSPEND` or `HANDS_BUSY`. `RENHDRUM_FAMILY_XBOX` drops the high band for legacy effects, loops, and `tone`, and keeps it for moment one-shots (`RENHDRUM_FX_MOMENT` or kinds `35` and above). Preset `RENHDRUM_DEMO_FX_TOUR` (`3`) of `renhdrum_demo_sample` plays every kind once, for a host "Test" button.

### One-shot kinds (`RENHDRUM_FX_*`, ids fixed, new ones only appended)

| Id | Constant | Meant for |
|---:|---|---|
| 0 | `THUD` | generic heavy impact |
| 1 | `TAP` | light touch, confirm |
| 2 | `DOUBLE_TAP` | target lock, select |
| 3 | `HIT_TAKEN` | player is hit (strength = amount) |
| 4 | `HIT_DEALT` | player hits something |
| 5 | `SWEEP` | swing / sweep (pan travels with its sign) |
| 6 | `SLAM` | ground slam |
| 7 | `LAND` | landing (strength = height) |
| 8 | `STEP_LIGHT` | light footstep |
| 9 | `STEP_HEAVY` | heavy / armored footstep |
| 10 | `GRIT` | sand, gravel, grit |
| 11 | `CHAIN_PULL` | chain, hook, fishing line |
| 12 | `SNAP` | release / shot / string snap |
| 13 | `DRY` | out of ammo, jam |
| 14 | `PICKUP` | small item pickup |
| 15 | `FANFARE` | major item |
| 16 | `HEAL` | heal / recover |
| 17 | `HEARTBEAT` | one double heartbeat |
| 18 | `SPLASH` | entering water |
| 19 | `RUMBLE_DEEP` | rolling rock, stone door, cave-in |
| 20 | `SHIMMER` | magic / light |
| 21 | `CRACK` | break / snap apart |
| 22 | `COLLAPSE` | fall / death (strength = amount) |
| 23 | `BUZZ` | electric / numb |
| 24 | `LAND_SOFT` | soft landing, small drop |
| 25 | `STEP_GRASS` | footstep on grass |
| 26 | `STEP_SAND` | footstep on sand |
| 27 | `STEP_WATER` | footstep in shallow water |
| 28 | `STEP_METAL` | footstep on metal grate or plate |
| 29 | `STEP_WOOD` | footstep on hollow wood |
| 30 | `STEP_ICE` | footstep on ice |
| 31 | `STEP_SNOW` | footstep on snow |
| 32 | `STEP_MUD` | footstep in thick mud |
| 33 | `STEP_STONE` | footstep on stone |
| 34 | `IMP_LIGHT_TAP` | short light impact / tap (97.7 Hz) |
| 35 | `MOMENT_CHARGE` | charged attack ready; swells to a peak at about 0.36 s (T2, no repeat decay) |
| 36 | `MOMENT_SPLASH` | entering water splash (T2, no repeat decay; strength 1.0 for a jump from a height, 0.5 for stepping into water) |
| 37 | `MOMENT_CLOTH` | cloth pop and billow (T2, no repeat decay) |
| 38 | `MOMENT_BLAST` | explosion with rumble tail (T3, no repeat decay) |
| 39 | `MOMENT_FIRE` | fire blast with rolling tail (T3, no repeat decay) |

`RENHDRUM_FX_KIND_COUNT` is `40`. OR `RENHDRUM_FX_MOMENT` (`0x100u`) into `kind` when calling `renhdrum_fx_play` or `renhdrum_fx_play_curated` to play at true strength (skips `0.5 + 0.5 * (-front)` scaling). Kinds `35` and above always behave as moments; unknown high bits return `RENHDRUM_ERR_INVALID_ARG`.

Built-in cooldowns: `HEAL` 600 ms, `PICKUP` 60 ms, `DRY` 200 ms. Repeating the same kind within 2 s softens it (floor 65 %), except `HIT_TAKEN`, `HIT_DEALT`, `SWEEP`, `PICKUP`. At most 12 voices; the oldest is dropped first.

### Continuous layers (`RENHDRUM_FX_LOOP_*`)

`WIND` (0), `RAIN` (1), `WATER_PRESSURE` (2), `ENGINE` (3, pace follows level), `HEARTBEAT` (4, level = pace), `TENSION` (5, strain / pulling a rope), `ICE_SLIDE` (6, continuous skating/sliding on ice), `WADE` (7, continuous wading through water), `HAIL` (8, sparse hail pings; synthesized approximation: no measured hail sample exists). `level = 0` fades out. They fade in over about 60 ms, out over about 250 ms, and duck to about half while a one-shot plays.

### Trigger rules

Triggers only ever get short kicks. With `front > 0.2`, the kinds `THUD, HIT_TAKEN, HIT_DEALT, SLAM, LAND, CRACK, SNAP` also produce one kick per trigger (at least 80 ms apart); poll `renhdrum_fx_take_trigger_pulse` for L2 (`0`) and R2 (`1`). Continuous layers never reach the triggers. The only longer trigger effect is `renhdrum_fx_grab` (for example being grabbed): it holds at most 1500 ms and then releases itself; call it with `on = 0` as soon as the game releases the player.

### Tone channel and curated effects

- `renhdrum_fx_tone(fx, lo_amp, lo_hz, hi_amp, hi_hz, pan, now_ms)` is a clean musical channel (for example five Ocarina notes): attack about 18 ms, release about 50 ms, off by itself after 1.8 s. It is silent on `RENHDRUM_FAMILY_XBOX` and under `RENHDRUM_FX_STATE_HARD_MUTE`, and never triggers pulses.
- `renhdrum_fx_play_curated` / `renhdrum_fx_loop_curated` are the same as `play` / `loop` but bypass `RENHDRUM_FX_STATE_SUSPEND` (still stopped by `HARD_MUTE`) and never trigger pulses. Use them for effects that should still be heard while a scene is suspended.

### Host duties

- Report `RENHDRUM_FX_STATE_SUSPEND` every frame in menus, instruments (Ocarina), dialogue, cutscenes, loading and focus loss. It clears all voices and layers within 30 ms and drops new `play`/`loop`; layers do **not** restart on their own when it ends, call `renhdrum_fx_loop` again. Also send `RENHDRUM_INTENT_MENU` / `RENHDRUM_INTENT_QUIET` to the trigger director as you do today.
- `RENHDRUM_FX_STATE_HANDS_BUSY` (climbing, swimming, carrying) swallows `SWEEP`. `RENHDRUM_FX_STATE_UNDERWATER` mutes the high band and boosts the low band. `RENHDRUM_FX_STATE_HARD_MUTE` (menu, focus lost, Effects off) silences curated effects and the tone channel too.
- Gate everything behind one host switch (the reference hosts call it Effects or HD Haptics+). Off must mean the game's own rumble only, unchanged.
- Use `renhdrum_fx_gate` for host-side cooldowns and `renhdrum_fx_settle` for flickering game flags (up to 64 keys each).

### Separate DualSense Game moments toggle

Hosts that add extra rumble on DualSense expose a separate **Game moments** toggle under **HD Haptics+** (default **On**; omit the row when the game adds no extra rumble on DualSense). When a host implements it:

- **Own saved key**: keep the DualSense toggle separate from the non-DualSense **Game moments** key so existing choices on other controllers never change.
- **No added body rumble when off**: still call `renhdrum_fx_mix` so trigger pulses and holds keep updating, but send only the game's own rumble sample to the DualSense body. When switching the toggle off while extra rumble is active, clear pending sound-shaped haptics and drop back to the game's own rumble immediately. Other controller families are unchanged.
- **Hold sound events until the game's own rumble**: the core does **not** wait when `renhdrum_dualsense_dsp_touch_hit` is called with `fixed` set to `0.0f` — it rumbles immediately at its default level for `wait_ms`. When **Game moments** is off, the host must hold the sound event back until the game's own rumble is seen in its window, and only then call `touch_hit` with `fixed` set to `0.0f` and a short `wait_ms` (for example `30`). If the game stays silent past the host wait window (for example `150 ms`), drop the event without calling `touch_hit`.
- **Speaker waits for native rumble**: when off, keep the DualSense speaker silent for cues that do not wait on rumble; open the speaker only when the game itself rumbles.
- **Triggers stay as usual**: do not block item-based adaptive triggers, grab holds, or impact/knock pulses when **Game moments** is off.

### Effects on other pads (`0.8.0+`)

The mixed sample goes to whatever sink the pad uses. On Xbox One / Series the same switch also lets the trigger motors kick briefly while the player holds LT / RT and the game hits hard ([xbox.md, section 10](xbox.md#10-trigger-kicks-by-situation-four-motor-pads)); two-motor pads (Xbox 360, DualShock 4) get the effects through the grips only ([xbox.md, section 9](xbox.md#9-two-motor-pads-xbox-360-dualshock-4)). The shared [`recomp-c` bridge](../../integrations/recomp-c/README.md) has the whole path built in (`rh_fx_enable`, `rh_fx_play`, `rh_fx_loop`, `rh_fx_state`, `rh_fx_gate`); reference hosts that attach effects to a game: [Longshot 4.1.0](longshot-4.1.0-changes.md#2-hd-haptics-situation-effects-for-ocarina-of-time).

### Reference profile

For mapping game situations, surface materials, priority buses, amplitude caps, and cooldowns to RenHDrum constants, see [profiles/astro-reference.md](profiles/astro-reference.md).

### Internal tuning file (unsupported)

`renhdrum_fx_tuning.json`, next to the DLL, is an internal tuning file for development: per kind or layer `gain` (`0..2`) and `ms_scale` (`0.5..2`). Unsupported, not for players, not a settings surface.
