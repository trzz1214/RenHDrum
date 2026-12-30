# DualSense HD Haptics Integration

This guide details how to integrate PlayStation 5 DualSense (`0x054C:0x0CE6` / `0x0DF2`) with `renhdrum.dll` (`librenhdrum.so` on Linux, `librenhdrum.dylib` on macOS, Tier 2): 4-channel 48 kHz audio haptics over a wired USB connection using SDL3 (sections 1-5), and **HD Haptics+**, the motors, speaker and L2/R2 triggers driven together, over USB and Bluetooth (section 6).

> [!NOTE]
> **Supported controllers** ([full table](../../README.md#supported-controllers)):
> - **✅ Supported:** DualSense / DualSense Edge · Switch Pro Controller · Xbox One / Xbox Series
> - **🧪 Experimental** (feedback welcome via the [controller test form](https://github.com/trzz1214/RenHDrum/issues/new?template=controller-test.yml)): DualShock 4 · Joy-Con (single, Bluetooth) · Switch 2 Pro Controller (USB, Bluetooth\*) · Joy-Con 2 (Bluetooth\*) · Xbox 360 / XInput two-motor pads · Steam Controller (2026) · Steam Deck · Flydigi Apex 5 series
>
> \* The host opens the Bluetooth connection; RenHDrum builds the packets.

> [!WARNING]
> **15 ms rate filter: bypass it only for pads RenHDrum drives**
> The host rate-limiting block (`src/hid_core/frontend/emulated_controller.cpp`) swallows micro-timed HD Rumble sub-packets before they reach RenHDrum. I do not ask users to turn on `Accurate Vibration`. The host skips that filter conditionally, only for a pad that RenHDrum is currently driving; other pads keep the normal filter. The user changes no setting.

---

## 1. Hardware Architecture

The DualSense controller features dual voice coil motors (VCM) driven by a dedicated onboard stereo audio DAC.
- **Audio Channels 0 & 1 (Front Left / Front Right)**: Headphone jack and built-in speaker.
- **Audio Channels 2 & 3 (Rear Left / Rear Right / Channels 3 & 4 in 1-indexed notation)**: Left and Right VCM haptic actuators.

> [!IMPORTANT]
> The 4-channel audio path below needs a **wired USB connection**: Windows and generic Bluetooth stacks do not expose the multichannel USB Audio Class endpoint. Over Bluetooth, RenHDrum sends the same three parts inside one HID report instead (section 6.3).

---

## 2. Audio Device Discovery & Retry Loop

When a DualSense controller is plugged in via USB, Windows enumerates the HID interface almost instantly, while the USB Audio Class endpoint can take 1 to 2 seconds to initialize in the WASAPI audio subsystem.

Implement a periodic retry check (e.g. every 2 seconds) to find the playback device:

```cpp
int FindDualSenseAudioDevice() {
    int num_devices = 0;
    SDL_AudioDeviceID *devices = SDL_GetAudioPlaybackDevices(&num_devices);
    if (!devices) return 0;

    SDL_AudioDeviceID target_id = 0;
    for (int i = 0; i < num_devices; ++i) {
        const char *name = SDL_GetAudioDeviceName(devices[i]);
        if (!name) continue;

        // Search for DualSense or Wireless Controller in device name
        if (strstr(name, "DualSense") || strstr(name, "Wireless Controller")) {
            SDL_AudioSpec spec;
            if (SDL_GetAudioDeviceFormat(devices[i], &spec, nullptr)) {
                // Must support at least 4 channels
                if (spec.channels >= 4) {
                    target_id = devices[i];
                    break;
                }
            }
        }
    }

    SDL_free(devices);
    return target_id;
}
```

---

## 3. Opening the 4-Channel 48 kHz Audio Stream

Configure the audio stream with exact hardware parameters:

```cpp
SDL_AudioSpec desired_spec;
SDL_zero(desired_spec);
desired_spec.format = SDL_AUDIO_F32;
desired_spec.channels = 4;
desired_spec.freq = 48000;

SDL_AudioStream *stream = SDL_OpenAudioDeviceStream(
    target_device_id,
    &desired_spec,
    AudioStreamCallback,
    user_data
);

if (!stream) {
    // Log and schedule retry
    return;
}

// Disable SDL HID rumble once audio stream is active to prevent competing motor vibrations
SDL_RumbleJoystick(joystick, 0, 0, 0);
SDL_ResumeAudioStreamDevice(stream);
```

---

## 4. Audio Callback & Zeroing Buffer on Error

In the real-time audio callback:
1. Call `renhdrum_dualsense_dsp_fill_f32`.
2. **Safety rule**: If the synthesizer returns an error code `< 0`, immediately zero out the entire output buffer using `memset` to prevent loud pops or DC offset humming.

```cpp
void SDLCALL AudioStreamCallback(void *userdata, SDL_AudioStream *stream, int additional_amount, int total_amount) {
    if (additional_amount <= 0) return;

    constexpr int bytes_per_frame = 4 * static_cast<int>(sizeof(float));
    int frames_needed = additional_amount / bytes_per_frame;
    if (frames_needed <= 0) return;

    // Fixed stack buffer — never allocate on the audio callback thread.
    constexpr int CHUNK_FRAMES = 256;
    float chunk[CHUNK_FRAMES * 4];

    std::lock_guard<std::mutex> lock(dsp_mutex);
    while (frames_needed > 0) {
        const int cur_frames = (std::min)(frames_needed, CHUNK_FRAMES);
        if (!dsp || renhdrum_dualsense_dsp_fill_f32(dsp, chunk, static_cast<size_t>(cur_frames)) < 0) {
            // Error or null DSP: fill with silence
            std::memset(chunk, 0, sizeof(chunk));
        }
        SDL_PutAudioStreamData(stream, chunk, cur_frames * bytes_per_frame);
        frames_needed -= cur_frames;
    }
}
```

---

## 5. Routing Emulated Vibration to DSP

Whenever new vibration data arrives from the emulated Switch game:

```cpp
std::lock_guard<std::mutex> lock(dsp_mutex);
if (dsp) {
    renhdrum_dualsense_dsp_set_target(dsp,
        left_al, left_fl, left_ah, left_fh,
        right_al, right_fl, right_ah, right_fh
    );
}
```

Or for individual channels:
```cpp
renhdrum_dualsense_dsp_set_half_target(dsp, is_right, al, fl, ah, fh);
```

### Switch 2 Mode Routing
When dispatching Switch 2 guest IPC command 214 (`SendNx2VibrationValues`), call `renhdrum_set_nx2_mode(2)`. The DSP automatically maps vibration amplitudes through the fixed Mode 2 law (`a <= 0.001 -> 0`, else `min(1, 3.5 * a^0.75)`, no EQ) before audio synthesis, matching physical voice-coil dynamics. For classic Switch 1 games, set `renhdrum_set_nx2_mode(0)` to keep amplitudes 100% bit-exact and untouched. From `0.9.0`, `nx2_mode` is snapshotted per side when a target is submitted, so a mode-0 stop on one side cannot reshape an active Switch 2 haptic on the other side.

---

## 6. HD Haptics+: motors, speaker and triggers

HD Haptics+ upgrades HD Rumble on the DualSense. The game still sends only HD Rumble (and optionally player state / game sounds); RenHDrum splits the signal between the three parts of the controller. It is **on by default** and has one switch (`dualsense_hd_haptics`, shown as **HD Haptics+** in the settings page; in `RenHdcConfig` the field is `dualsense_hd_haptics_off`, `false` = on). With the switch off the DualSense rumbles exactly like before.

| | Wired USB | Bluetooth |
|---|---|---|
| Motors | Yes (audio channels 2-3) | Yes (report `0x36`) |
| Speaker | Yes (audio channel 1) | Yes (Opus inside report `0x36`) |
| L2/R2 triggers | Yes | Yes |
| Switch | HD Haptics+ | same switch |
| Restart needed | No | No |

### 6.1 What each part does
- **Motors, studio style.** The usual rumble law, plus heavy hits and explosions pulled down to 75 Hz for a deeper thump (lowered only, never raised).
- **Speaker.** The speaker taps by kind of sound (rain and menu clicks, gravel, metal, long friction as noise), with four variants of each so it does not repeat. It stays quiet when the game plays music notes or real game audio plays on the speaker. From `0.9.0`, the speaker opens on audio path `0x38` (louder than `0x30` used earlier), and `dualsense_speaker_taps` / `dualsense_speaker_taps_volume` (`0..100 %`, step `10`, default `60 = RENHDRUM_HD_HAPTICS_SPEAKER_PERCENT`) control the inferred taps separately from game audio (`0` drops the Bluetooth `0x36` speaker block). Optional `dualsense_material_sounds` (experimental, default off) adds short recorded surface sounds via `renhdrum_dualsense_dsp_play_material`.
- **Triggers.** They kick back only while the player holds them, with one rule for every game (sharp hit, heavy hit, explosion). The rule uses only the rumble signal and the buttons the player presses; nothing is read from the game. Music and constant rumble leave the triggers quiet. With the firm force set (`renhdrum_tri_trigger_set_force_set(h, 1)`), sharp hits emit a single `50 ms` full-travel `Feedback` push (strength `8`, same shape as `KNOCK`) instead of shaking, while heavy hits use strength `6` and explosions use strength `7`.

### 6.2 Wired USB
Keep the 4-channel stream of sections 3-5. The speaker and the triggers are opened and driven by 47-byte effects blocks that the core builds and the host sends with HID:

```c
uint8_t block[47];
renhdrum_hd_haptics_speaker_block(1 /* on, 0 = release */, block);   // open the speaker
renhdrum_dualsense_dsp_set_speaker(dsp, RENHDRUM_HD_HAPTICS_SPEAKER_PERCENT);

// Triggers: one RenHdcTriTrigger per pad, updated from the rumble and the trigger buttons.
RenHdcTriTrigger *tri = renhdrum_tri_trigger_create();
// renhdrum_tri_trigger_update(...) fills an 11-byte effect per trigger (1 = changed, 0 = unchanged);
// renhdrum_hd_haptics_trigger_block(is_right, effect11_or_null, block) turns it into the block (NULL = release).
// Call renhdrum_tri_trigger_note_action(tri, now_ms) every tick while the player holds another button.
// Hold-to-run detection is automatic (a button held over 3/4 of the time stops muting triggers,
// scales the five rumble thresholds by 0.7 so light bumps kick too, and turns off the music filter;
// held time is remembered up to 90 s). Hosts keep calling it unchanged.
```

Send trigger blocks from **one thread only**, release the speaker and the triggers on unplug and on exit, and give each wired DualSense its own audio stream. Signatures: [c-abi-reference.md](c-abi-reference.md) and `include/renhdrum.h`.

#### Trigger presets
When a game integration knows what the player is doing (pulling a bow, out of ammo, braking, skidding), I expose a shared set of 15 trigger presets (`RenHdcTriggerPreset`) so every game layer speaks one vocabulary (`preset_id`, `level` in `0.0..=1.0`, monotonic `now_ms`).

| ID (`RENHDRUM_TRIG_*`) | Name | When I use it |
|---|---|---|
| `0` `OFF` | Forced release | Menus, pause, cutscenes, or immediate stop (`level = 0` also maps here) |
| `1` `TENSION` | Progressive pull | Bow, slingshot, charge-up (peak caps to strength 4 after 10 s; immediate Off on release) |
| `2` `TWO_STAGE` | Two-stage | Half-pull aim or mode selection, break through the wall to fire |
| `3` `CRISP_SHOT` | Crisp break | Semi-auto firearm trigger break |
| `4` `AUTO_FIRE` | Auto fire | Rapid-fire pulsing kick (stops after 5 s) |
| `5` `EMPTY_SOFT` | Empty soft | Dry trigger with a light tap near the bottom |
| `6` `JAMMED` | Jammed wall | Weapon jam or hard block (caps to strength 4 after 3 s; soft release) |
| `7` `BRAKE` | Progressive brake | Hydraulic brake pedal getting heavier near full pull (caps after 8 s; soft release) |
| `8` `ABS_BRAKE` | ABS brake | Pulsed brake vibration (falls back to `BRAKE` after 4 s; soft release) |
| `9` `WHEELSPIN` | Wheelspin | Tire slip / drift vibration (softly stops after 5 s) |
| `10` `THROTTLE` | Throttle | Light long-session accelerator curve capped at strength 4 (soft release) |
| `11` `HEAVY_LOAD` | Heavy load | Carrying a heavy object or holding a heavy shield (caps to strength 3 after 12 s; soft release) |
| `12` `IMPACT_PULSE` | Impact pulse | One-shot 150 ms overlay (gear shift, collision, parry; >= 80 ms rest between pulses), restores prior preset |
| `13` `ENGINE_ROUGH` | Engine / rough | Gravel, rev limiter, machinery vibration (caps to amplitude 2 after 10 s; soft release) |
| `14` `KNOCK` | Knock | One-shot 50 ms feedback push-back (e.g. shield block), overlays and restores prior preset |

- **500 ms TTL:** Keep calling `renhdrum_trigger_preset_set` periodically (e.g. every frame). If no update arrives for 500 ms, I softly step resistance down over 200 ms and return to `Off`.
- **Global force scaling (`Trigger strength`):** `renhdrum_trigger_preset_set_strength(h, percent)` and `renhdrum_trigger_director_set_strength(d, percent)` (`1..100`, `100` = unchanged; scales force only, never timing). The `recomp-c` bridge reads `dualsense_trigger_strength` (`25 / 50 / 75 / 100 %`, default `100 %`) and applies it automatically. Tier 1 (`RenHdcTriTrigger`) is not scaled.
- **Tier 1 / Tier 2 priority:** I do not blend `RenHdcTriggerPreset` (Tier 2) and `RenHdcTriTrigger` (Tier 1) inside the core. When `renhdrum_trigger_preset_tick` outputs a non-Off effect (`out11[0] != 0x05`), send that; while the preset is `Off`, fall back to `renhdrum_tri_trigger_update`.
- **High-level Trigger Director (`RenHdcTriggerDirector`):** For hosts that want the core to handle preset selection, 80 ms anti-chatter holds, 150 ms event priority/timeouts, game-rumble modulation, and one-shot `Off` fallback to Tier 1 automatically, use `renhdrum_trigger_director_*` (see [hd-haptics-plus.md](hd-haptics-plus.md) and [c-abi-reference.md](c-abi-reference.md)).
- **Trigger ownership (`0.9.0`):** If the game already drives an adaptive trigger itself, call `renhdrum_trigger_owner_set(dir, side, RENHDRUM_TRIGGER_OWNER_EXTERNAL)` so RenHDrum releases force on that side and leaves it alone while keeping haptics and speaker active.
- **Kart racing profile (`0.9.0`):** `RENHDRUM_ITEM_KART` with `renhdrum_trigger_director_racing` adds L2 item-notch and R2 hop/drift tension (Mini/Super/Ultra tiers).
- **Safety:** Do not hold heavy static resistance for long periods. Built-in duration caps (3–12 s), a 40 Hz vibration ceiling, and 200 ms soft releases exist to protect fingers and plastic trigger gears.

### 6.3 Bluetooth
There is no audio device over Bluetooth, so everything goes into the combined HID report `0x36` (398 bytes, one every `RENHDRUM_DS5_BT_PERIOD_NS`, 10.667 ms): rumble, triggers and the speaker. The host only calls one function:

```c
uint8_t report[RENHDRUM_DS5_BT36_REPORT_SIZE];
int32_t n = renhdrum_dualsense_dsp_build_bt36_report(dsp, state47_or_null, 0 /* seq, unused */, report);
if (n == 1) { /* send report with HID output report 0x36 */ }
// 0 = nothing to send (idle for 2 s), < 0 = error.
```

- `state47_or_null` carries the trigger block (the same 47-byte block as USB); `NULL` leaves the triggers alone.
- Pass `crisp_notes = false` when creating the DSP over Bluetooth (matching core default `dualsense_bt_crisp_notes = false` and the `recomp-c` bridge; over Bluetooth the 3 kHz stream makes per-note accents too strong).
- Also call `renhdrum_dualsense_dsp_set_speaker` on Bluetooth. If you never do, the core turns the speaker on by itself at the HD Haptics+ level, and turns it off again when you go back to the plain `0x32` builder.
- To play only real game audio without synthesized taps or material sounds, pass `0` to `renhdrum_dualsense_dsp_set_speaker` and `1` to `renhdrum_dualsense_dsp_set_game_speaker`.
- Do not open and close a game sound quickly to follow the rumble. Keep it open for at least about `100 ms`, and let short sounds finish. See [Do not chop the sound into small pieces](speaker-follows-rumble.md#do-not-chop-the-sound-into-small-pieces).
- The speaker audio is compressed with Opus (48 kHz stereo, constant 160 kb/s, exactly 200 bytes per report) inside the core. The encoder (libopus 1.5.2, BSD-3-Clause) is linked into `renhdrum.dll` (`librenhdrum.so` / `librenhdrum.dylib`): nothing extra to install, no extra DLL, and the send path allocates no memory.
- With HD Haptics+ off, or the speaker at 0, the report is the same as before the speaker was added.
- When HD Haptics+ is off and you use the rumble-only report `0x32` (`renhdrum_dualsense_dsp_build_bt_report`), `RENHDRUM_DS5_BT_BUFFER_LENGTH_DEFAULT` is **`64`** in `0.9.0` (was `0xFF` in `0.8.x`) for lower latency. Because the macro is compiled into the host, rebuild with the `0.9.0` header to pick it up, or pass `0xFF` explicitly to keep the older buffer.
- If a Bluetooth write fails, restart the Bluetooth worker.

The `0x36` layout and the Opus speaker framing were learned from Enhanced-PS5-DualSense-Haptics-Bridge by ragnarok179 (MIT), then written again in Rust. See [CREDITS](../CREDITS.md).

### 6.4 Where it runs
Brontide-NS2, Brontide (Switch 1), totk-pc-recomp, dkb-pc-recomp, mkw-recomp and Longshot, through the `recomp-c` bridge or the Eden patch series. The host pages are the [recompiled PC ports guide](recomp-games.md) and [Switch 2 games](switch2-games.md).
