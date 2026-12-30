# Routing Game Sounds to the Controller Speaker (Speaker Follows Rumble)

This guide explains how to send selected game sound effects to the DualSense controller's built-in speaker only when they belong with vibration, while keeping every sound playing on the main speakers or TV. It is written for someone adding speaker routing to a game port or emulator before knowing how that game loads or plays audio.

For exact C signatures, see [`include/renhdrum.h`](../../include/renhdrum.h) and the [C ABI Reference](c-abi-reference.md). For choosing synthesized haptics and trigger presets alongside audio, see [Haptic profiles](haptic-profiles.md) and the [HD Haptics+ guide](hd-haptics-plus.md).

---

## 1. When to use the speaker instead of adding more rumble

Before routing any sound, check how the game itself produces vibration:

| Game style | How to recognize it | What to do |
|---|---|---|
| **Sound-authored rumble** (e.g. *Star Fox* via Wwise Motion) | Vibration has its own track alongside audio and correlates clearly above a random baseline. | Keep the game's rumble untouched and route the matching sounds to the speaker. |
| **Shared generic templates** (e.g. *Ocarina of Time* N64) | A handful of canned patterns (`Don`, `Doon`, `Dott`, `Kott`) cover many unrelated sounds; wood and metal shield blocks feel identical. | Do not try to fake material detail by stacking more rumble. Let the speaker carry the high-frequency material cue while the motors carry weight, rhythm, and grain. |

In my measurements comparing extracted *Astro Bot* assets against *Ocarina of Time* (file analysis only; live playback volume, engine delay, and PS5 system filtering are not visible in the files):

- **Astro Bot speaker vs. TV:** out of `885` matched pairs, `653` (`74%`) are essentially the same waveform (correlation `> 0.98`) and `618` (`70%`) match sample-for-sample at the same stored level. The remaining `232` pairs are slightly shorter (`821 ms` vs. `1040 ms` median), slightly lower in spectral centroid (`2145 Hz` vs. `2405 Hz`), and about `1 dB` quieter.
- **Astro Bot speaker vs. rumble:** out of `302` matched pairs, `83%` exceed the 95th percentile of randomly paired events in waveform or fast-envelope similarity. Median timing offset is `0 ms`; across `67` sharp hits, `91%` start within `10 ms` and `97%` within `20 ms`. Half the rumble energy sits below `100 Hz`, and only `48/302` situations have more than `25%` of their energy above `250 Hz`.
- **Ocarina of Time baseline:** comparing the game's sound clips against `.bnvib` vibration synthesized through `renhdrum.dll` gave a mean correlation of `0.15` (waveform) and `0.15` (fast envelope), barely above the random baseline of `0.09` and `0.12`. Wooden and iron shield blocks trigger the exact same `Kott` rumble pattern.

That gap is why a small speaker helps so much: motors cannot tell glass, iron, and wood apart on their own, and piling on more continuous vibration only fatigues the player's hands. Also note from perceptual research that audio arriving *before* vibration is more annoying than a small lag (Altinsoy 2010), while the DualSense voice-coil actuator has mechanical inertia on the order of `~8 ms` (Jagt 2024).

---

## 2. Step by step

### Step 1: Discover the game's sound names

If you do not yet know how your game plays sounds, build a read-only diagnostic mode that logs sound names and rumble on the same monotonic millisecond clock (`QueryPerformanceCounter` or `clock_gettime(CLOCK_MONOTONIC)`):

- **Nintendo archive games (`BARS` / `BWAV`):** scan `Sound/Resource/*.bars.zs`, decompress with Zstd in the host, and record `<archive>\t<name>\t<crc32>`. In *Ocarina of Time* (Switch 2 / Longshot), scanning every archive at startup found `1,152` archives, `24,062` unique names, and `1,614` duplicate CRCs in `717 ms`. If the game ships an action-to-sound table such as `SLink2/*.bslnk.zs`, parse it offline to map characters and actions directly to sound names instead of playing through the game to guess them.
- **Wwise games (`.bnk` / `.wem`):** recover lowercase FNV-1 32-bit event and audio-bus names from `VIPR`, `STID`, and string/JSON tables inside the player's own dump. Inspect the audio bus hierarchy (`HIRC` type 8) first: buses immediately separate voice-over (`vo_*`), music (`mu_*`), ambience (`amb_*`), motion (`motion_master`, `rumble_*`), and player weapons (`self_weapon_*`).
- **Log both sides with one clock:** emit a line when each sound queues and when native rumble turns on/off or an effect fires. That immediately exposes sounds that start *before* rumble (see [section 4](#4-bugs-i-hit-and-how-i-fixed-them)).

### Step 2: Assign `RENHDRUM_SND_*` classes

RenHDrum groups game audio into `10` generic classes plus `RENHDRUM_SND_NONE` (`0`). Define rules using these constants from [`include/renhdrum.h`](../../include/renhdrum.h) instead of exposing per-game sliders:

| Constant | ID | `renhdrum.ini` key | Minimal | Standard (default) | Extended | Use for |
|---|---:|---|---|---|---|---|
| `RENHDRUM_SND_NONE` | `0` | — | Off | Off | Off | Music, dialogue, ambient beds, excluded sounds |
| `RENHDRUM_SND_DEVICE` | `1` | `dualsense_snd_device` | Controller only | Controller only | Controller only | Handheld radio, scanner, companion device |
| `RENHDRUM_SND_WEAPON` | `2` | `dualsense_snd_weapon` | Off | Both | Both | Bow draw/release, reload, dry-fire, Hookshot |
| `RENHDRUM_SND_HIT` | `3` | `dualsense_snd_hit` | Off | Both | Both | Shield block, parry, sword hit, explosion, collision |
| `RENHDRUM_SND_PICKUP` | `4` | `dualsense_snd_pickup` | Off | Both | Both | Coins, rupees, hearts, keys, ammo pickups |
| `RENHDRUM_SND_UI` | `5` | `dualsense_snd_ui` | Off | Both | Both | Short HUD / menu chimes (only when coupled to a cue) |
| `RENHDRUM_SND_ALERT` | `6` | `dualsense_snd_alert` | Controller only | Controller only | Controller only | Low-health warning, nearly broken weapon |
| `RENHDRUM_SND_ENV` | `7` | `dualsense_snd_env` | Off | Off | Both | Water, rain, continuous vehicle engine loops |
| `RENHDRUM_SND_INSTRUMENT` | `8` | `dualsense_snd_instrument` | Off | Both | Both | Handheld musical instrument (e.g. Ocarina) |
| `RENHDRUM_SND_RACE` | `9` | `dualsense_snd_race` | Off | Both | Both | Race start countdown, lap chime |
| `RENHDRUM_SND_DRIFT` | `10` | `dualsense_snd_drift` | Off | Both | Both | Drift sparks, rail grind, wall ride |

Two classification lessons from real games:

- **Put continuous engine loops in `RENHDRUM_SND_ENV`, not `RENHDRUM_SND_RACE`.** In *Star Fox*, `arwing_engine_loop`, `landmaster_engine_loop`, and `blue_marine_engine_loop` go into `ENV` because `Standard` defaults `ENV` to `Off` (preventing constant buzz on the tiny speaker) while players on `Extended` still get them, and `HIT` automatically ducks `ENV` by `-9 dB` when lasers or explosions play.
- **Separate narrow exceptions before broad wildcards.** Match specific `NONE` / TV-only rules (such as `*Navi*`, `*_Vo_*`, `*AttackWoosh*`, `EquipOn`/`EquipOff`) before matching broad archives like `Player*` or `Obj_*`.

### Step 3: Build the sound table

Choose the layout that matches how the game loads audio:

- **For `BARS` / `BWAV` games:** use RenHDrum's built-in `RenHdcSoundTable` (`renhdrum_sound_table_create`, `renhdrum_sound_table_add_bars`, `renhdrum_sound_table_set_rules`). Decompress `.bars.zs` in the host with Zstd (the core has zero decompression dependencies). Rules use `prefix=CLASS` syntax with `#` comments; **longest prefix wins**. At playback time, pass the first `16` bytes starting at `"BWAV"` to `renhdrum_sound_table_classify_wave`.
- **For Wwise or statically mixed games:** generate a local lookup file during the player's own build/setup step (for example *Star Fox*'s `RHSND1` sound-table binary built from the player's `.nup` archive). Extract intact `0x3041` Wwise Opus and `0x8311` PTADPCM payloads locally without storing any game asset in your repository.

### Step 4: Detect which sound is playing

- **Voice-buffer hook (e.g. `AppendWaveBuffer` in Longshot):** look up the buffer's archive and sound name (or `BWAV` CRC32) when the game queues it. For decoded multichannel cutscene streams where the game copies PCM chunks out of a scratch buffer, detect the synchronized voice group instead of chasing buffer pointers: in *Ocarina of Time*, cutscenes open `6` mono PCM16 `48 kHz` voices together (threshold: `>= 4` voices opened within `20 ms`) while a recent Opus decode occurred within `2 s`. Spoken dialogue opens only `1` solo voice and stays on the TV.
- **Event hook (e.g. `AK::SoundEngine::PostEvent` in Star Fox):** when the game mixes all voices internally inside Wwise, hook `PostEvent`, forward immediately to the original function so main audio is untouched, and enqueue `(event_id, game_obj)` through a non-blocking fixed-size ring to a speaker worker thread that decodes the matching sound from your local table.
- **Always skip motion and LFE buses** (`motion_master`, `rumble_*`, `lfe_*`). Those carry vibration or subwoofer content, not speaker sound.

### Step 5: Gate on live rumble (and keep bursts gentle)

Do not rely on sound names alone. Even inside an action archive, many sounds fire with no vibration (whiffs, equipping/putting away items, idle doors). Use three simple, lock-free rules driven from atomic timestamps written by your rumble path:

1. **Moment gate (`needsRumble`):** for bombs, sword hits, and object collisions that may or may not vibrate, start the sound at gain `0` on the controller speaker while leaving TV audio untouched. If real rumble (native or synthesized effect) occurs in the window **`[-100 ms, +150 ms]`** relative to the sound's start, fade the speaker in over **`5 ms`** and hold it open for the rest of the clip. If `150 ms` passes with no rumble, keep that clip silent on the speaker.
2. **Stream follow gate (`followRumble`):** for long cutscenes or moving objects, evaluate every `5 ms` frame using **native game rumble only** (ignore synthesized effects). Open in `5 ms` when game rumble happened within the last **`350 ms`** (and the sound is still younger than its max age, or already open); fade out linearly over **`150 ms`** once rumble stops. If it closes all the way to `0`, require the age check again before reopening.
3. **Burst rest (`burst`):** for repetitive textures such as shallow-water wading, allow only the first `N` clips (Longshot uses `4`) on the speaker, then mute that rule until no new clip from it starts for **`1.5 s`**.

#### Do not chop the sound into small pieces

The gate decides **whether** a sound starts on the speaker. It must not keep switching that sound on and off afterwards. Rapid switching sounds choppy or crackly even when nothing clips and no samples are missing.

- **Short sounds (hits, landings, pickups):** open once, then play to the end of the clip. Remember the open state per playback; do not check the rumble window again on every chunk.
- **Long sounds:** hold the gate open across gaps in the rumble, then fade out. Longshot holds for `350 ms` and fades over `150 ms`.
- **Never open for less than about `100 ms`.** [DS5Dongle-Studio](https://github.com/artzox/DS5Dongle-Studio) uses a `100 ms` minimum gate-open time by default to stop what its README calls the "choppy/poppy" artifact.
- **Ramp both edges.** Use about `5 ms` to open and a longer fade to close. A hard stop is heard as a click.
- **Do not reuse a short haptic window as the speaker gate.** A `30 ms` window can suit a texture mixed into the motors, but it is far too short for the speaker.

I measured this in an unreleased *Mario Kart World* test build where the speaker sounded crackly. The speaker opened `640` times, for a median of `65 ms`, and `48%` of the openings lasted `60 ms` or less. Of `333` event sounds, `188` were cut before they ended. The output peaked at `0.25` of full scale, so it was not clipping. Chopping is the most likely cause; I have not yet confirmed the fix by ear. Longshot and `totk-pc-recomp` keep an event sound open once it has started.

To check your own integration, log when each sound opens and closes on the speaker, then look at the median open time and count the sounds that closed before their clip ended.

If you also balance loudness across clips, **measure loudness at playback gain** (the mixer's actual channel gain times voice volume), not just the raw file RMS. In *Ocarina of Time*, raw sound files varied by `19 dB`, and coin pickups stored at `-31 dB` sounded louder than explosions because the game boosted them at playback. Measuring the first `0.6 s` of each buffer once at queue time (never on the mixing thread) and scaling against playback gain cut the spread across `30` real sounds from `19 dB` to `8 dB`.

### Step 6: Stream audio with `renhdrum_game_audio_*`

Every `renhdrum_game_audio_push` call feeds a **live-streaming mixer**, not a fire-and-forget buffer (`src/dualsense/game_audio.rs`):

- Up to **`16`** concurrent voices, each with a fixed **`8,192`-sample ring buffer** (`~170.7 ms` at `48 kHz`) and zero heap allocations after the first push.
- Voices expire **`100 ms`** (`4,800` frames) after the last push.
- Push in **`~5 ms` chunks** (`240` frames at `48 kHz`) with a small **`~40 ms` pre-buffer** ahead of elapsed time, and assign a **unique `voice_id` per playback instance** (not per sound/event ID, so overlapping shots do not overwrite each other).
- Call `renhdrum_game_audio_route(dsp, store, cls)` before mixing into your main output; it returns a bitmask of `RENHDRUM_ROUTE_MAIN` (`1`) and `RENHDRUM_ROUTE_PAD` (`2`).
- Call `renhdrum_game_audio_sync_store(dsp, store)` on startup and whenever settings change.
- Call `renhdrum_game_audio_headphones(dsp, plugged)` from your HID/device thread whenever headset plug state changes (lock-free atomic). If headphones are plugged in, `RENHDRUM_SND_PAD` automatically falls back to `RENHDRUM_ROUTE_MAIN`.

Inside RenHDrum's DSP pipeline (`src/dualsense/game_audio.rs`), pushed audio automatically receives:

- Stereo-to-mono downmix and linear resampling to `48 kHz`.
- `-6 dB` anti-spam attenuation when `PICKUP` or `UI` retriggers within `60 ms`.
- Priority ducking: `DEVICE`/`ALERT` (priority 3) > `HIT` (2) > `WEAPON`/`INSTRUMENT`/`RACE` (1) > `PICKUP`/`UI`/`ENV`/`DRIFT` (0); lower classes duck by `-9 dB` with a `2 ms` attack and `150 ms` linear release.
- Causal 2nd-order Butterworth high-pass filter at **`250 Hz`** (protects the small speaker and removes unusable sub-bass).
- Full-scale factor `0.5` (`100%` volume = half the pre-`0.7.2` scale), soft-limiter knee at `0.65`, ceiling at `0.89`.

### Step 7: Volume, mute, and synthesized taps

Two core setters control what comes out of the DualSense speaker:

- `renhdrum_dualsense_dsp_set_speaker(dsp, percent)` (`0..100`, default `0`; `RENHDRUM_HD_HAPTICS_SPEAKER_PERCENT = 60`): controls the core's **synthesized rumble taps** (and material sounds).
- `renhdrum_dualsense_dsp_set_game_speaker(dsp, on)` (`0` or `1`, default `0`): lets real game audio (`renhdrum_game_audio_*`) play even when `set_speaker` is `0`, while synthesized taps and material sounds stay off.

When your game-sound speaker mode is active, pass `0` to `renhdrum_dualsense_dsp_set_speaker` and `1` to `renhdrum_dualsense_dsp_set_game_speaker` so synthesized taps do not chatter on top of real game audio. When the player switches to synthesized taps (no game sounds), pass `0` to `set_game_speaker` and scale `set_speaker` from the player's volume slider — for example Longshot maps its `0–100%` slider (default `50%`) to `60 * volume / 50` clamped to `0..100`, so `50%` matches the core's default `60`.

When HD Haptics+ is turned off, or vibration is turned off, mute game-audio routing back to TV-only immediately without requiring a game restart.

### Cutscenes: switch the speaker to HD Haptics taps

Use game sounds on the controller speaker during play, and HD Haptics taps during cutscenes.

Many cutscenes play one pre-mixed track with music and effects together. If the speaker opens whenever the game rumbles, short pieces of music come out with the effects. I heard this in Longshot, where cutscene audio is a six-channel mix. Taps are generated from the vibration, so there is nothing to cut out of the mix.

| State | Speaker | Calls |
|---|---|---|
| Play | Game sounds | `set_speaker(0)`, `set_game_speaker(1)` |
| Cutscene | HD Haptics taps | `set_game_speaker(0)`, `set_speaker(level)` |
| Speaker set to Off | Silent in both | `set_game_speaker(0)`, `set_speaker(0)` |

- `set_speaker` above `0` also turns on the deeper body rumble for heavy hits. Restore the level itself; enabling taps alone is not enough.
- Speaker set to `Off` stays silent in cutscenes too.
- Detect the cutscene from something specific: its audio stream, its video decoder, or the player HUD being hidden with no menu, map, dialogue, or loading fade open. A general "event is playing" flag can also cover map changes and dialogue.
- **How Longshot and `totk-pc-recomp` detect cutscenes:**
  - **Longshot:** watches the six-channel cutscene audio stream (`pad_stream` active together with a recent Opus decode).
  - **`totk-pc-recomp`:** checks whether the movie decoder is running (`g_count > 0`) or whether the world is running while `PlayerStatus_00` is hidden with no menu, map, camera, shortcut wheel, dialogue, or `LoadingFade_00` open.
- Switch to taps as soon as the scene starts. After it ends, wait `500 ms`, then go back once the vibration is silent, or after `1500 ms` at the latest.
- Keep the cutscene mix on the TV.

---

## 3. Rules to follow

1. **No background music.** Exclude BGM, title themes, and cutscene scores (`mu_*`, music buses) so they stay `RENHDRUM_SND_NONE`.
2. **No spoken dialogue.** Exclude voice-over (`vo_*`, language-bank events, companion speech like Navi, and solo cutscene narration).
3. **No continuous ambient beds.** Exclude thick wind, crowd, fire, waterfall, and room-tone loops (`amb_*`). They drone through the tiny speaker and cause listening fatigue.
4. **Keep the sound playing on the TV.** Always prefer `RENHDRUM_SND_BOTH` (TV + controller) for gameplay cues. A player whose speaker is muted, unplugged, on an Xbox/Switch pad, or using headphones must never lose gameplay audio.
5. **Do not chop sounds.** Once a short sound opens on the speaker, let it finish. See [Do not chop the sound into small pieces](#do-not-chop-the-sound-into-small-pieces).
6. **Never distribute game audio.** Do not commit extracted `.wav`, `.bwav`, `.wem`, `.bnk`, or generated sound-table binaries to your repository. Ship only sound-name rules (text) or a script that extracts from the player's own dump locally on their machine.

---

## 4. Bugs I hit and how I fixed them

| Bug | What happened | Fix |
|---|---|---|
| **Pushing a whole clip at once** (*Star Fox*) | Decoding a 1–3 s laser or explosion and calling `renhdrum_game_audio_push` once overflowed the `8,192`-sample (`~170 ms`) ring; lasers sounded like a short buzz. | Unique `voice_id` per playback instance, `~5 ms` streaming ticks, and `~40 ms` pre-buffer ahead of elapsed time. |
| **Sound-name table too small / incomplete** (*Ocarina of Time*) | Logging only `Player` missed most world cues, and a `4,096`-slot table overflowed once all archives were scanned. | Expanded to `65,536` entries (`131,072` slots) and scanned all `1,152` `Sound/Resource/*.bars.zs` archives (`24,062` names, `1,614` duplicates, `717 ms`). |
| **Sounds starting before rumble** (*Ocarina of Time*) | Floor switch started `34 ms` early, lockable door `119 ms` early, and a slamming shutter **`254 ms` early** (impact at `~180 ms` inside the clip). A `150 ms` `needsRumble` gate missed the slam. | Play slamming shutters straight through without waiting; keep `needsRumble` for uncertain cues; add `followRumble` for long rumble-coupled sounds. |
| **Cutscene Opus address mismatch** (*Ocarina of Time*) | The Opus decoder always wrote into one scratch address, and the game copied `2,048`-sample PCM16 chunks elsewhere before `AppendWaveBuffer`. Address tracking never matched. | Detect the synchronized cutscene voice group (`>= 4` mono PCM16 `48 kHz` voices opened within `20 ms`) plus an atomic `2 s` recent-decode flag. Solo dialogue voices stay on the TV. |
| **Voice reuse leaked cutscene route** (*Ocarina of Time*) | Stopping a cutscene voice cleared its Opus flag without resetting `source`, so the next un-sourced buffer on that reused voice could still route to the speaker. | Always reset `source` to `0` when stopping or reusing a voice. |
| **Duplicate loudness log lines** (*Ocarina of Time*) | A voice kept rendering a few empty frames after its buffer drained, printing 2–3 `fxpad:` lines per sound. | Track per-playback `had_wb` and `pad_logged` flags so each sound logs once. |
| **Circular FFT high-pass crackle** (offline prototype) | A prototype 250 Hz FFT filter wrapped the sharp attack onto the end of the clip, raising tails by `11–17 dB` before cutting off hard. | Always use a causal forward time-domain filter (like the 2nd-order Butterworth 250 Hz HPF in `src/dualsense/game_audio.rs`). |
| **Uneven playback loudness** (*Ocarina of Time*) | Across `30` real clips, loudness spread `19 dB`; coin pickups stored at `-31 dB` sounded loud because the game raised them at playback. | Measure the first `0.6 s` at queue time, combine with playback gain (`g`), and apply per-rule `level` offset (spread dropped `19 dB` → `8 dB`). |
| **Taps colliding with game audio** (*Ocarina of Time*) | Synthesized HD Haptics taps played simultaneously with real game sounds. | Call `renhdrum_dualsense_dsp_set_speaker(dsp, 0)` and `renhdrum_dualsense_dsp_set_game_speaker(dsp, 1)` whenever game audio routing is active. |
| **Wwise Blend containers & motion buses** (*Star Fox*) | One Event can contain multiple codec layers (`player=self` Opus vs. teammate PTADPCM) plus `motion_master` / `lfe_*` branches. | Follow `player=self` (or `mp_everyone`), `split_screen=none`, and skip all `motion_master`, `rumble_*`, and `lfe_*` buses. |

### USB vs. Bluetooth

| | USB | Bluetooth (`0x36`) |
|---|---|---|
| Transport | Channels `0/1` of the DualSense 4-channel `48 kHz` USB audio device (channels `2/3` are haptics) | Combined HID output report `0x36` (`RENHDRUM_DS5_BT36_REPORT_SIZE = 398` bytes), sub-packet `0x93` |
| Encoding | Uncompressed `f32` PCM (`renhdrum_dualsense_dsp_fill_f32`) | Embedded `libopus`: `48 kHz` stereo, `10 ms` (`480` samples/ch), hard CBR `160 kb/s`, `200` bytes/frame (`src/dualsense/opus_codec.rs`) |
| Cadence | Host audio callback (`~20 ms` buffer noted in Longshot) | One report every `RENHDRUM_DS5_BT_PERIOD_NS` (`10,666,666 ns`, `~10.7 ms`); source tick `512` samples |
| Requirement | Must open the controller's 4-channel audio device | Requires HD Haptics+ active so report `0x36` runs (the speaker dies if the host hides/disables that mode) |
| End-to-end latency | `~20 ms` audio buffer noted; full hardware round-trip unmeasured | **Not yet measured** on real hardware |

### Measurements and open items

| Measurement | Value | Source / status |
|---|---|---|
| *Astro Bot* speaker vs. TV identical waveform (`> 0.98`) | `653 / 885` (`74%`) | Offline asset measurement (file-level) |
| *Astro Bot* speaker vs. rumble shared source | `83%` (above 95th pct random) | Offline asset measurement (`302` pairs) |
| *Ocarina of Time* audio-vs-rumble correlation | `0.15` vs. `0.09` random | Offline synthesis through `renhdrum.dll` |
| *Ocarina of Time* archive scan | `1,152` archives, `24,062` names, `717 ms` | Headless Longshot diagnostic run |
| *Star Fox* build-time sound table (`RHSND1`) | `588` events, `1,241` WEM sources (`57.2 MB`) | Local build-time extraction (`0` decode errors) |
| Longshot floor switch (`SE_StepSwitch_On_00`) | Opened `30 ms` before rumble, `out = -19.2 dB` | Headless Longshot run |
| Longshot slamming shutter (`SwitchShutter_Close_00`) | Opened `800 ms`, `out = -21.6 dB` | Headless Longshot run |
| Longshot New Game opening cutscene (`Stream_Opus`) | `6` voices matched, speaker open `21.9 s` total | Headless Longshot run (note: very quiet `0.001–0.01` rumble also opened it) |
| Coin-pickup / sword-hit in-game loudness after balancing | **Not yet measured** in live play | Pending live verification |
| "HD Haptics taps" standalone mode and Bluetooth speaker | **Experimental** — feedback welcome via the controller-test issue form | End-to-end Bluetooth latency and tap balance still pending hardware checks |
| DualShock 4 speaker | **Not implemented** in RenHDrum | No DS4 speaker code exists in core yet |

---

## 5. Reference projects

| Project | License | Approach | What to inspect |
|---|---|---|---|
| **[Longshot](https://git.magicbean.dev/MagicBeanDev/Longshot)** | GPL-3.0-or-later (**link only**; do not copy GPL code) | Hook `AppendWaveBuffer` + archive scan + `needsRumble` / `followRumble` / `burst` gating + synchronized 6-voice cutscene detection + playback-gain loudness balancing. | [`longshot-4.1.0-changes.md`](longshot-4.1.0-changes.md) and [`longshot-hd-haptics-plus-changes.md`](longshot-hd-haptics-plus-changes.md) for how earlier builds evolved. Note: Steam Deck keeps upstream's `VIB_DECK` path and does not receive HD Haptics+ or speaker audio. |
| **[SpaceAnimalsRecomp](https://github.com/SerenityG4K/SpaceAnimalsRecomp)** ([PR #127](https://github.com/SerenityG4K/SpaceAnimalsRecomp/pull/127), fork [`SpaceAnimalsRecomp-RenHDrum`](https://github.com/trzz1214/SpaceAnimalsRecomp-RenHDrum)) | See upstream repo | Hook `AK::SoundEngine::PostEvent` + local build-time Wwise sound table (`RHSND1` with `0x3041` Opus and `0x8311` PTADPCM) + real-time streaming worker thread. | [`starfox-spaceanimals-1.3.1-renhdrum-changes.md`](starfox-spaceanimals-1.3.1-renhdrum-changes.md) sections 3 and 4. |

---

## 6. Compilable C example

This standalone C11 example shows the full speaker-follows-rumble loop: syncing settings, silencing synthesized taps while game audio is active, classifying a `BWAV` header, gating on recent rumble, streaming `5 ms` chunks (`240` frames at `48 kHz`) via `renhdrum_game_audio_push`, and filling the 4-channel DualSense USB buffer.

```c
#include "renhdrum.h"

#include <stdbool.h>
#include <stdint.h>
#include <stdlib.h>

typedef struct SpeakerHost {
    RenHdcStore *store;
    RenHdcDualSenseDsp *dsp;
    RenHdcSoundTable *table;
    int64_t last_rumble_ms;
} SpeakerHost;

/* One per playback. Zero it when a new sound starts. */
typedef struct SpeakerVoice {
    bool opened;
} SpeakerVoice;

static bool speaker_host_init(SpeakerHost *h, const uint8_t *bars_data, size_t bars_len) {
    h->store = renhdrum_store_create();
    h->dsp = renhdrum_dualsense_dsp_create(100, true);
    h->table = renhdrum_sound_table_create();
    h->last_rumble_ms = -10000;
    if (!h->store || !h->dsp || !h->table) {
        return false;
    }

    /* Example prefix rules: keep music, dialogue, and ambient loops on NONE. */
    const char *rules =
        "# Exclusions first (longest prefix wins)\n"
        "BGM_=NONE\n"
        "VO_=NONE\n"
        "AMB_=NONE\n"
        "Player_Equip=NONE\n"
        "\n"
        "# Gameplay cues paired with vibration\n"
        "SE_Player_Hit_Guard=HIT\n"
        "SE_ReactionHit_HitSword=HIT\n"
        "SE_Item_Bomb_Explosion=HIT\n"
        "SE_Weapon_Bow_=WEAPON\n"
        "SE_UI_PickUp_Rupee=PICKUP\n"
        "SE_Sys_HeartAlert=ALERT\n"
        "SE_Player_WaterIn_=ENV\n";

    if (renhdrum_sound_table_set_rules(h->table, rules) < 0) {
        return false;
    }
    if (bars_data && bars_len > 0) {
        (void)renhdrum_sound_table_add_bars(h->table, bars_data, bars_len);
    }

    /* Keep TV audio and route game sounds to the pad; silence synthesized taps. */
    (void)renhdrum_store_set(h->store, "dualsense_game_sounds", 1);
    (void)renhdrum_store_set(h->store, "dualsense_game_sounds_volume", 100);
    (void)renhdrum_store_set(h->store, "dualsense_snd_hit", RENHDRUM_SND_BOTH);
    (void)renhdrum_store_set(h->store, "dualsense_snd_weapon", RENHDRUM_SND_BOTH);
    (void)renhdrum_game_audio_sync_store(h->dsp, h->store);

    (void)renhdrum_dualsense_dsp_set_speaker(h->dsp, 0);
    (void)renhdrum_dualsense_dsp_set_game_speaker(h->dsp, 1);
    (void)renhdrum_game_audio_headphones(h->dsp, 0);
    return true;
}

static bool rumble_in_window(int64_t sound_start_ms, int64_t last_rumble_ms, int64_t now_ms) {
    /* Allow rumble within [-100 ms, +150 ms] of the sound's start. */
    int64_t from_ms = sound_start_ms - 100;
    int64_t to_ms = sound_start_ms + 150;
    if (to_ms > now_ms) {
        to_ms = now_ms;
    }
    return (last_rumble_ms >= from_ms) && (last_rumble_ms <= to_ms);
}

static void speaker_host_tick_5ms(
    SpeakerHost *h,
    SpeakerVoice *voice,
    uint32_t voice_id,
    const uint8_t bwav_head[16],
    const float *chunk_240_mono,
    int64_t sound_start_ms,
    int64_t now_ms,
    bool rumble_active,
    float out_usb_4ch[240 * 4]
) {
    if (rumble_active) {
        h->last_rumble_ms = now_ms;
    }

    int32_t cls = renhdrum_sound_table_classify_wave(h->table, bwav_head, 16);
    int32_t route = renhdrum_game_audio_route(h->dsp, h->store, cls);

    /* Never suppress TV audio: route & RENHDRUM_ROUTE_MAIN stays true for BOTH. */
    bool route_pad = (route & RENHDRUM_ROUTE_PAD) != 0;

    /* Latch: rumble opens the sound once, then it plays to the end of the clip.
       Testing the window again on every chunk would cut the sound into pieces. */
    bool opening = false;
    if (route_pad && !voice->opened &&
        rumble_in_window(sound_start_ms, h->last_rumble_ms, now_ms)) {
        voice->opened = true;
        opening = true;
    }

    if (route_pad && voice->opened && chunk_240_mono) {
        /* Fade in over the first 5 ms chunk so opening mid-sound does not click. */
        float out[240];
        for (size_t i = 0; i < 240u; i++) {
            out[i] = chunk_240_mono[i] * (opening ? (float)(i + 1u) / 240.0f : 1.0f);
        }
        /* Stream ~5 ms (240 frames at 48 kHz); never dump a multi-second clip at once. */
        (void)renhdrum_game_audio_push(h->dsp, voice_id, cls, out, 240u, 1, 48000);
    }

    /* Channels 0/1 = speaker audio; channels 2/3 = haptics. */
    (void)renhdrum_dualsense_dsp_fill_f32(h->dsp, out_usb_4ch, 240u);
}

static void speaker_host_shutdown(SpeakerHost *h) {
    renhdrum_sound_table_destroy(h->table);
    renhdrum_dualsense_dsp_destroy(h->dsp);
    renhdrum_store_destroy(h->store);
    h->table = NULL;
    h->dsp = NULL;
    h->store = NULL;
}

int main(void) {
    SpeakerHost host = {0};
    if (!speaker_host_init(&host, NULL, 0u)) {
        speaker_host_shutdown(&host);
        return 1;
    }

    uint8_t fake_bwav[16] = {
        'B', 'W', 'A', 'V', 0xFF, 0xFE, 0x00, 0x00,
        0x01, 0x02, 0x03, 0x04, 0x00, 0x00, 0x00, 0x00
    };
    float chunk[240] = {0};
    float usb_4ch[240 * 4] = {0};

    SpeakerVoice voice = {0};
    speaker_host_tick_5ms(&host, &voice, 1u, fake_bwav, chunk, 1000, 1005, true, usb_4ch);
    speaker_host_shutdown(&host);
    return 0;
}
```

Compile check (syntax only):

```sh
clang -std=c11 -Wall -Wextra -Werror -Iinclude -fsyntax-only example.c
```

---

## Related pages

- [Haptic profiles](haptic-profiles.md) — choosing short effects, continuous layers, and trigger presets.
- [HD Haptics+ guide](hd-haptics-plus.md) — full core DSP, sound classes, and `RenHdcTriggerDirector`.
- [C ABI Reference](c-abi-reference.md) — exact signatures and DLL compatibility rules.
- [`Star Fox` (`SpaceAnimalsRecomp`) 1.3.1 changes](starfox-spaceanimals-1.3.1-renhdrum-changes.md) — Wwise `PostEvent` and build-time sound table walkthrough.
