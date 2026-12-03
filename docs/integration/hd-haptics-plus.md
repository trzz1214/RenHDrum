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

Optional global force level: `renhdrum_trigger_director_set_strength(d, percent)` and `renhdrum_trigger_preset_set_strength(h, percent)` (percent `1..100`, default `100` = unchanged; force only, never timing). The shared bridge reads the `dualsense_trigger_strength` core key (`25 / 50 / 75 / 100 %`) and applies it for you.

### Modes of Use
- **Direct intent (`renhdrum_trigger_director_intent`)**: host reports semantic intents (`RENHDRUM_INTENT_*` `0..12`, including `RENHDRUM_INTENT_KNOCK = 12`) with `level` in `0.0..=1.0` and monotonic `now_ms`. Direct sustained intents override item inference until released or replaced.
- **Item-driven (`_set_item_rules`, `_item` / `_item_by_code`, `_pull`, `_ammo`)**: host loads a newline-separated rules string (`0x1E=BOW`, `#` comments) and forwards the equipped item code/kind, analog pull depth (`0.0..=1.0`), and ammo (`-1` = unknown). I infer `DRAW`, `AIM`, `CHARGE`, `ENGINE`, `BRAKE`/`THROTTLE`, `FIRE`, `EMPTY`, and `IMPACT` automatically.

### Built-In Arbitration & Safety Rules
- **80 ms anti-chatter hold**: newly equipped items (`_item` / `_item_by_code`) and newly requested sustained intents must stay active for `>= 80 ms` before switching presets. Note: `_item` does not take `now_ms`, so its 80 ms timer starts on the next `_pull` or `_tick` call.
- **150 ms pulse priority & timeout**: event intents (`FIRE`, `EMPTY`, `IMPACT`, `KNOCK`) take priority for `150 ms` (`50 ms` for `KNOCK`), then restore an active sustained intent or emit one `OFF`. If the host stops feeding a sustained intent or pull updates for `> 150 ms`, I emit **one** `OFF` (`[0x05, 0..0]`) and then return `0` on subsequent ticks so the host falls back to Tier 1 (`renhdrum_tri_trigger_update`).
- **Rumble modulation with 30% floor**: while `CHARGE` or `ENGINE` is active, `renhdrum_trigger_director_game_rumble(d, amp01, now_ms)` modulates trigger strength with hysteresis (on at `0.03`, off below `0.015` for `100 ms`), never dropping below `30%` of the base level.
- **Menu & quiet release**: `RENHDRUM_INTENT_MENU` and `RENHDRUM_INTENT_QUIET` immediately release both triggers (`L2` and `R2`) and ignore events and item-based inference until the host calls `_intent(..., RENHDRUM_INTENT_NONE, ...)` or another sustained intent.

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
