# RenHDrum C ABI Reference

Header location: [`include/renhdrum.h`](../../include/renhdrum.h)  
Library name: `renhdrum.dll` (Windows), `librenhdrum.so` (Linux), `librenhdrum.dylib` (macOS)

> [!WARNING]
> **15 ms rate filter: bypass it only for pads RenHDrum drives**
> In Eden, yuzu, and PokeDinner derivatives, the host rate-limiting block (`src/hid_core/frontend/emulated_controller.cpp`) swallows micro-timed HD Rumble sub-packets before they reach RenHDrum. I do not ask users to turn on `Accurate Vibration`. Instead the host skips that filter conditionally: only for a pad that RenHDrum is currently driving. Every other pad keeps the host's normal filter. The user changes no setting.

> [!NOTE]
> **Supported Controllers**: `✅ DualSense` · `✅ Nintendo Pro Controller` · `✅ Xbox One S` · `🧪 Steam Controller 2026 (experimental)` · `🧪 Switch 2 Pro Controller (USB + Bluetooth, experimental)`.

---

## 1. Return Codes and Constants

| Constant | Value | Description |
|---|---|---|
| `RENHDRUM_VERSION` | `0x000800` | Encoded as `0xMMNNPP` (Major 0, Minor 8, Patch 0). |
| `RENHDRUM_OK` | `0` | Call completed successfully. |
| `RENHDRUM_ERR_NULL_PTR` | `-1` | A required pointer argument was null. |
| `RENHDRUM_ERR_INVALID_ARG` | `-2` | An argument value was outside acceptable bounds. |
| `RENHDRUM_ERR_DECODE_FAILED` | `-3` | Packet decoding or parameter unpacking failed. |

### Which DLL Works with Which Host

| Host / game build | Compatible `renhdrum.dll` | Behavior |
|---|---|---|
| Built with the `0.5` bridge (`mkw-recomp`, `dkb-pc-recomp` `<= v0.5.4`) | **`0.5.0` only** | Checks exact `0x0005xx` branch; rejects `0.6.x`, `0.7.x` and `0.8.x`. |
| Built with `0.6.x` (`RENHDRUM_ABI_COMPATIBLE`, e.g. Brontide-NS2 `1.5.0`, Longshot `rh2`) | `0.6.x`, `0.7.x` or `0.8.0` (drop-in) | `0.8.0` keeps every `0.6.x` export unchanged (the API only grew); drop it in without rebuilding. |
| Built with `0.7.x` (TotK `rh070`, Longshot `rh3`, `dkb-pc-recomp` `v0.5.5+`) | **`0.7.2` or `0.8.0`** (`>=` header) | `RENHDRUM_ABI_COMPATIBLE` requires the same major (`v >> 16`) and `DLL >= header`; a `0.6.x` DLL is rejected and the host falls back to standard rumble (`RenHDrum not used`). |

Use the latest `renhdrum.dll`: it works with any build made for RenHDrum `0.6` or newer. Only `0.5` bridge builds need `0.5.0`, and never copy an older DLL over a newer build.

---

## 2. Data Structures

### `RenHdcSettings`
Host runtime configuration passed to `renhdrum_engine_apply_settings`.
```c
typedef struct RenHdcSettings {
    bool enabled;                  /* Global engine enable */
    int32_t usb_interval_ms;       /* USB target frame spacing (default 15 ms) */
    int32_t bluetooth_level;       /* Token bucket tier (1=Stable 60ms [NULL config default], 2=Balanced 45ms, 3=Quality 35ms, 4=Compatible 32ms newest-value [Standard preset]) */
    bool usb_auto_slow;            /* Auto-slowdown to 30 ms under high sample rates */
    bool sync_to_input;            /* Input synchronization */
    bool click_pulse;              /* Enable hardware click packet emulation */
    bool sync_bluetooth;           /* Pacing on Bluetooth */
    bool usb_no_queue;             /* Idle-gated non-blocking writes on USB */
    int32_t usb_pause_ms;          /* Inter-packet pause duration (default 2) */
    bool envelope_5ms;             /* 5 ms multi-sample AM/FM envelope on USB */
    bool frequency_in_packet;      /* In-packet frequency changes (FormatThree7bit / Two14bit) */
    bool frequency_both_bands;     /* Dual-band frequency switching */
    bool bt_after_input;           /* Write-After-Input gating on Bluetooth */
    bool crisp_notes;              /* Crisp notes attack transient shaping (+3 dB / -3 dB) on USB */
    bool bt_crisp_notes;           /* Crisp notes attack transient shaping on Bluetooth */
    bool bt_fast;                  /* Idle-gated 5 ms multi-sample framing on Bluetooth */
} RenHdcSettings;
```

### `RenHdSideSample`
Represents one channel's vibration parameters (low and high bands).
```c
typedef struct RenHdSideSample {
    float amp_low;   /* Low-band amplitude [0.0, 1.0] */
    float freq_low;  /* Low-band frequency in Hz (typically 40.0 - 640.0) */
    float amp_high;  /* High-band amplitude [0.0, 1.0] */
    float freq_high; /* High-band frequency in Hz (typically 80.0 - 1250.0) */
} RenHdSideSample;
```

---

## 2b. Settings Resolvers

### `renhdrum_settings_resolve_pure`
```c
int32_t renhdrum_settings_resolve_pure(const RenHdcConfig *config, RenHdcSettings *out_settings);
```
Use this when the host is not Brontide. It reads no IPC shared memory and no flag files; out-of-range values fall back to defaults. A `NULL` config returns the built-in defaults without reading flag files beside the executable (unlike `renhdrum_settings_default`, which reads them).
`renhdrum_settings_resolve` (Brontide) additionally lets `Brontide-App` and flag files override the config.

## 2c. Settings table

The core lists every HD Rumble setting (key, label, range, default, controller, tier) so a host can draw its page from the table (layout rules: `ui-guidelines.md`). Values live in a host-owned `RenHdcStore`; `renhdrum_store_to_config` turns them into `RenHdcConfig` (unchanged, 48 bytes).

```c
int32_t n, stride;
const RenHdcOption *base = renhdrum_options(&n, &stride);
for (int i = 0; i < n; i++) {
    const RenHdcOption *o = (const RenHdcOption *)((const char *)base + i * stride);
}
```

- `kind` 2 (CHOICE): `choices` is `A|B|C`, the value is the index. `usb_interval_ms` values 0..3 mean 10 / 15 / 20 / 30 ms.
- `requires_row` (Rust field `requires`; C++20 reserves that word): index of a row that must be non-zero for this row to matter (grey it out otherwise); `link` 1 = USB only, 2 = Bluetooth only.
- `flags` (`uint32_t` bitmask): `RENHDRUM_OPT_NEEDS_GAME_LAYER` (`1u`) marks a row that is only meaningful when the host has a game-state trigger layer (hosts without one hide it). `RENHDRUM_OPT_NEEDS_GAME_AUDIO` (`2u`) marks rows that are only meaningful when the host routes per-sound game audio to the controller speaker. Only read `o->flags` when `stride >= offsetof(RenHdcOption, flags) + sizeof(uint32_t)` (an older DLL without the field has a smaller stride; treat `flags` as `0`).
- `renhdrum_store_set` clamps to `[min, max]`; an unknown key returns `RENHDRUM_ERR_INVALID_ARG`. Never rename a key after release.
- `switch_bt_mode` 0 (Detailed) writes level 4 + `hd_rumble_experimental_bt_fast = true`; 1 (Compatible) writes level 4 + false.
- `renhdrum_store_is_recommended`: true when every value equals its default. Keys with no `RenHdcConfig` field (`gain`, `low_boost`, `dualsense_hd_triggers`, `dualsense_trigger_strength`, `dualsense_game_sounds`, `dualsense_game_sounds_volume`, `dualsense_game_sounds_preset`, `dualsense_snd_*`, `xbox_*`) are host/core-table settings: read them with `renhdrum_store_get` (and sync game-audio keys with `renhdrum_game_audio_sync_store`).
- `RenHdcStore` is not thread-safe; the host keeps it on one thread.

## 3. Stateless Encoders

These functions perform pure mathematical transformations and packet encoding without maintaining state or allocating memory.

### `renhdrum_version`
```c
uint32_t renhdrum_version(void);
```
Returns the integer library version `0x000800` (for `0.8.0`).

### `renhdrum_set_nx2_mode`
```c
void renhdrum_set_nx2_mode(int32_t mode);
```
Sets the Switch 2 vibration translation mode:
- `mode == 2`: Switch 2 translation active. Call when receiving guest Switch 2 vibration commands (e.g. `nn::hid::IHidServer` Command 214 `SendVibrationValuesInMode`).
  - **Sony DualSense**: Automatically applies the fixed Mode 2 law (`a <= 0.001 -> 0`, else `min(1, 3.5 * a^0.75)`, no EQ) across all Switch 2 games before DSP synthesis (keeping the 5.3 ms slot peak-hold, 4 ms smoothing, and 0.8 output ceiling).
  - **Nintendo Switch Pro Controller 1**: Automatically applies the Pro curve `PRO_DEFAULT` (`T = 0.004, P1 = 0.026, P2 = 0.170, P3 = 0.570, P4 = 0.975`), silencing micro-vibrations at or below `0.004` instead of lifting them, with an initial +20% (1.2x) onset boost for 25 ms on low frequencies below 150 Hz.
  - **Microsoft Xbox One S**: Maps amplitudes through the same Pro curve (`PRO_DEFAULT`, `T = 0.004`, without the 1.2x boost) and then passes them to the Switch 1 four-motor converter.
- `mode == 0`: Classic Switch 1 mode. Amplitudes pass through 100% untouched and bit-exact. Call when running classic Switch 1 games or standard vibration commands.

### `renhdrum_encode_standard_side`
```c
int32_t renhdrum_encode_standard_side(
    float low_freq, float low_amp,
    float high_freq, float high_amp,
    uint8_t *out_bytes4
);
```
Encodes a single channel's low and high bands into a standard 4-byte dekuNukem Switch rumble word.

### `renhdrum_encode_standard_packet`
```c
int32_t renhdrum_encode_standard_packet(
    float left_lf, float left_la, float left_hf, float left_ha,
    float right_lf, float right_la, float right_hf, float right_ha,
    uint8_t *out_bytes8
);
```
Encodes both left and right channels into the 8 rumble payload bytes of an output report.

### `renhdrum_amfm_pack_three`
```c
int32_t renhdrum_amfm_pack_three(
    int32_t lo0, int32_t hi0,
    int32_t lo1, int32_t hi1,
    int32_t lo2, int32_t hi2,
    uint32_t *out_val
);
```
Packs three 5-bit low-band and high-band amplitude samples into a 32-bit `FormatThree` word.

---

## 4. Stateful Engine (`RenHdcEngine`)

Manages the 15 ms transmission window, token bucket pacer, auto-slowdown detector, and stereo channel latching.

### `renhdrum_engine_create`
```c
RenHdcEngine *renhdrum_engine_create(bool is_bluetooth, bool is_pro_controller);
```
Allocates and initializes an engine instance.

### `renhdrum_engine_destroy`
```c
void renhdrum_engine_destroy(RenHdcEngine *engine);
```
Frees engine state.

### `renhdrum_engine_apply_settings`
```c
int32_t renhdrum_engine_apply_settings(RenHdcEngine *engine, const RenHdcSettings *settings);
```
Applies transport and pacing settings to the running engine.

### `renhdrum_engine_push_sample`
```c
int32_t renhdrum_engine_push_sample(
    RenHdcEngine *engine,
    int64_t now_us,
    float left_al, float left_fl, float left_ah, float left_fh,
    float right_al, float right_fl, float right_ah, float right_fh
);
```
Enqueues a stereo vibration sample with a monotonic timestamp in microseconds.

### `renhdrum_engine_push_half_sample`
```c
int32_t renhdrum_engine_push_half_sample(
    RenHdcEngine *engine,
    int64_t now_us,
    bool is_right,
    float al, float fl, float ah, float fh
);
```
Atomic stereo latch: enqueues a single side's vibration. The engine buffers the half-sample until its counterpart arrives or the window triggers.

### `renhdrum_engine_tick`
```c
int32_t renhdrum_engine_tick(RenHdcEngine *engine, int64_t now_us, uint8_t *out_packet10);
```
Evaluates the transmission timer and pacer at timestamp `now_us`:
- Returns `1`: A 10-byte Subcommand `0x10` packet was written to `out_packet10`.
- Returns `0`: No packet ready; wait for the next tick.
- Returns `< 0`: Error occurred.

---

## 5. DualSense Audio Haptics DSP (`RenHdcDualSenseDsp`)

Synthesizes real-time 4-channel 48 kHz PCM audio for DualSense voice coil motors.

### `renhdrum_dualsense_dsp_create`
```c
RenHdcDualSenseDsp *renhdrum_dualsense_dsp_create(int32_t volume_percent, bool crisp_notes);
```
Creates a DSP synthesizer instance. `volume_percent` defaults to 100.

### `renhdrum_dualsense_dsp_destroy`
```c
void renhdrum_dualsense_dsp_destroy(RenHdcDualSenseDsp *dsp);
```
Frees DSP synthesizer state.

### `renhdrum_dualsense_dsp_set_target`
```c
int32_t renhdrum_dualsense_dsp_set_target(
    RenHdcDualSenseDsp *dsp,
    float left_al, float left_fl, float left_ah, float left_fh,
    float right_al, float right_fl, float right_ah, float right_fh
);
```
Sets the target vibration goals for both channels.

### `renhdrum_dualsense_dsp_set_half_target`
```c
int32_t renhdrum_dualsense_dsp_set_half_target(
    RenHdcDualSenseDsp *dsp,
    bool is_right,
    float al, float fl, float ah, float fh
);
```
Sets the vibration target for a single channel.

### `renhdrum_dualsense_dsp_fill_f32`
```c
int32_t renhdrum_dualsense_dsp_fill_f32(RenHdcDualSenseDsp *dsp, float *out_interleaved_4ch, size_t frame_count);
```
Fills `out_interleaved_4ch` with interleaved 4-channel 48 kHz float samples (Channels 0 & 1 = Audio left/right; Channels 2 & 3 = Haptics left/right). `out_interleaved_4ch` must hold `frame_count * 4` floats.

### `renhdrum_valve_grip_dsp_create` / `renhdrum_valve_grip_build_report` (experimental)
```c
RenHdcDualSenseDsp *renhdrum_valve_grip_dsp_create(int32_t volume_percent, bool crisp_notes);
RenHdcDualSenseDsp *renhdrum_valve_grip_dsp_create_ex(int32_t volume_percent, bool crisp_notes, bool drift_compensation);
int32_t renhdrum_valve_grip_build_report(RenHdcDualSenseDsp *dsp, uint8_t format, uint8_t *out_report64);
int32_t renhdrum_valve_grip_mode_tick(RenHdcDualSenseDsp *dsp, uint8_t format, uint64_t now_ns, bool stalled, uint8_t *out_reports8);
int32_t renhdrum_valve_grip_mode_off(uint8_t format, uint8_t *out_reports8);
```
Steam Controller (2026) grip haptics. Experimental: I built this from iafx's hardware measurements in RenHDrum#5; I do not own the controller.

`renhdrum_valve_grip_dsp_create` returns the same handle type as the DualSense DSP, with a grip profile (per-band gain of -5 dB flat from 40 to 500 Hz, falling to -20 dB at 800 Hz, applied after the same amplitude law) and leaves 40 ppm drift packet-skipping disabled so older callers that treat any `>= 0` return as sendable stay safe. Use `renhdrum_valve_grip_dsp_create_ex(..., true)` to opt into 40 ppm drift compensation. Feed the handle with `renhdrum_dualsense_dsp_set_half_target` and free it with `renhdrum_dualsense_dsp_destroy`.

`renhdrum_valve_grip_build_report` fills `out_report64` (64 bytes, `RENHDRUM_VALVE_GRIP_REPORT_SIZE`) with HID report `0x88`: byte 0 = `0x88`, byte 1 = 31 samples, bytes 2..32 = left grip, bytes 33..63 = right grip, mu-law coded. `format` 8 = mu-law 8 kHz (USB cable, call every `RENHDRUM_VALVE_GRIP_PERIOD_NS_8K`), 9 = mu-law 4 kHz (wireless dongle, Bluetooth on Windows, every `RENHDRUM_VALVE_GRIP_PERIOD_NS_4K`). Returns `1` when the block carries vibration, `0` when silent, `2` (`RENHDRUM_VALVE_GRIP_SKIP`, only when created with `drift_compensation = true`) once every 25,000 continuous packets so the host skips sending `out_report64` without advancing DSP phase (resets after a `>= 100 ms` silence pause), or a negative code on error (`RENHDRUM_ERR_INVALID_ARG` / `RENHDRUM_ERR_NULL_PTR`).

`renhdrum_valve_grip_mode_tick` manages the HID `0x86` PCM mode state in the core without heap allocation. Call it once per report period with the monotonic clock `now_ns` and `stalled` (`true` if the previous HID write failed or stalled). It writes `0` or `2` consecutive 4-byte `0x86` reports (`RENHDRUM_VALVE_GRIP_MODE_REPORTS_SIZE` = `8` bytes; bytes `0..4` channel `2`, bytes `4..8` channel `5`) and returns the report count (`0` or `2`, or `< 0` on error): `"on"` (`op = 2`) when vibration starts, `"on"` refreshed every `3 s` while active or immediately on `stalled = true`, and `"off"` (`op = 1`) after `100 ms` of silence (also resetting the drift counter).

`renhdrum_valve_grip_mode_off` writes the two 4-byte `0x86` `"off"` reports (channels `2` and `5`, accepting `format` `0`, `8`, or `9`) into `out_reports8` and returns `2` (`< 0` on error), for detach and all exit paths.

---

## 5b. Xbox One Rumble (`RenHdcXboxRumble`)

Converts Switch HD Rumble to the four motors of a Microsoft Xbox One controller. See [xbox.md](xbox.md).

### `renhdrum_xbox_rumble_create`
```c
RenHdcXboxRumble *renhdrum_xbox_rumble_create(bool is_bluetooth);
```
Creates a converter. `is_bluetooth` selects the tick period (20 ms) instead of USB (10 ms).

### `renhdrum_xbox_rumble_destroy`
```c
void renhdrum_xbox_rumble_destroy(RenHdcXboxRumble *rumble);
```
Frees the converter.

### `renhdrum_xbox_rumble_push_half_sample`
```c
int32_t renhdrum_xbox_rumble_push_half_sample(
    RenHdcXboxRumble *rumble,
    int64_t now_us,
    bool is_right,
    float low_amp, float low_freq, float high_amp, float high_freq
);
```
Pushes one hand's HD Rumble value. `now_us` is a monotonic microsecond clock.

### `renhdrum_xbox_rumble_tick`
```c
int32_t renhdrum_xbox_rumble_tick(RenHdcXboxRumble *rumble, int64_t now_us, uint16_t *out_motors4);
```
- Returns `1`: `out_motors4` holds left grip, right grip, left trigger, right trigger; send them now.
- Returns `0`: nothing to send.
- Returns `< 0`: error.

### `renhdrum_xbox_rumble_resend`
```c
int32_t renhdrum_xbox_rumble_resend(RenHdcXboxRumble *rumble);
```
Marks the last values as unsent, so the next `tick` returns `1` again. Use it when the send failed.

---

## 5c. Switch 2 Pro Controller HD Rumble 2 (`RenHdcPro2`, experimental)

> **🧪 Switch 2 Pro Controller (USB + Bluetooth, experimental).** Frequency law measured on a real Switch 2 Pro Controller by `101Leafy` (`Frizti/Fritchii#6`), packet layout from `ndeadly` (`switch2_controller_research`) and `BlueRetro` (Apache-2.0), and 15 ms BLE pacing from `NS2Pro-Bridge-Windows` (MIT). I do not own the controller, so feedback from anyone who has one is welcome.

Packs both HD Rumble bands (`al`/`fl`, `ah`/`fh`) into 64-byte USB output reports (`0x02`) carrying three 5 ms samples per side under `0x70 | tid`, with a configurable amplitude ceiling (`RENHDRUM_PRO2_AMP_CEILING_DEFAULT = 450`, `0` selects the default, clamped to `1023`). When `renhdrum_set_nx2_mode(2)` is active, amplitudes pass through the Switch 2 Mode 2 law (`a <= 0.001 -> 0`, else `min(1, 3.5 * a^0.75)`) before scaling to the ceiling.

Constants:
- `RENHDRUM_PRO2_REPORT_SIZE` (`64`)
- `RENHDRUM_PRO2_PERIOD_US` (`15000`)
- `RENHDRUM_PRO2_VID` (`0x057E`)
- `RENHDRUM_PRO2_PID` (`0x2069`)
- `RENHDRUM_PRO2_AMP_CEILING_DEFAULT` (`450`)

```c
RenHdcPro2 *renhdrum_pro2_create(uint16_t amp_ceiling);
void renhdrum_pro2_destroy(RenHdcPro2 *h);
int32_t renhdrum_pro2_push_half_sample(
    RenHdcPro2 *h, int64_t now_us, bool is_right,
    float al, float fl, float ah, float fh
);
int32_t renhdrum_pro2_build_report(RenHdcPro2 *h, int64_t now_us, uint8_t *out_report64);
int32_t renhdrum_pro2_silent_report(RenHdcPro2 *h, uint8_t *out_report64);
```

- **Host send loop (USB via SDL)**: send the 64-byte block via `SDL_SendGamepadEffect` / `SDL_SendJoystickEffect` on patched SDL (patch `0003`, `SDL_hidapi_switch2.c`). Poll `renhdrum_pro2_build_report` roughly every 5 ms using a monotonic microsecond clock `now_us`; the core returns `1` only once every 15 ms (`RENHDRUM_PRO2_PERIOD_US`) when a report is due, emits three silent packets when vibration stops (or after 2 s with no pushes), and then returns `0` until vibration resumes.
- **Bluetooth**: send bytes 1..32 of the report after a `0x00` byte (33 bytes) to the vibration characteristic (handle `0x0012`, write without response), every 15 ms, latest wins, but always deliver the silent reports. SDL has no Switch 2 Bluetooth yet (`libsdl-org/SDL#15963`), so the host must own the BLE link.
- **Virtual-joystick `SendEffect` bridge (Brontide-NS2 / Longshot pattern)**: when the host owns the transport itself (BLE GATT in Brontide-NS2, or WinUSB in Longshot), expose the controller as an SDL virtual joystick (`SDL_AttachVirtualJoystick`) with `SDL_VirtualJoystickDesc::SendEffect` implemented. Inside `SendEffect`, accept only `size == 64 && data[0] == 0x02` (return `SDL_Unsupported()` / `false` otherwise), copy the payload under a tiny dedicated lock with **no** WinRT, `WriteFile`, or SDL calls inside the callback, set a short raw-mode timeout (e.g. 100 ms), and count 3 stop writes when all samples have zero amplitude so silent reports are never dropped. A dedicated writer thread takes the buffered bytes after releasing that lock and sends either the 33-byte `0x00` packet (BLE) or the 64-byte `0x02` report (USB). On the RenHDrum side, probe once on attach with `renhdrum_pro2_silent_report` via `SDL_SendJoystickEffect` (falling back to standard rumble if rejected) and always call `SDL_SendJoystickEffect` outside any driver lock.
- **Report layout (`0x02`, 64 bytes, from `src/nintendo2/pro2.rs`)**: bytes 33..63 are zero.

  | Byte(s) | Content |
  |---|---|
  | 0 | `0x02` |
  | 1 | `0x70 \| tid` (`tid` = 4-bit counter, +1 per report; the high nibble `7` was measured by 101Leafy, meaning unconfirmed) |
  | 2..6, 7..11, 12..16 | left side, 3 samples of 5 bytes (oldest first, 5 ms slots) |
  | 17 | `0x70 \| tid` (same value as byte 1) |
  | 18..22, 23..27, 28..32 | right side, 3 samples of 5 bytes |

  Each 5-byte sample is a 40-bit little-endian value of four 10-bit fields (`encode_sample`): bits 0..9 high-band frequency code, bits 10..19 high-band amplitude, bits 20..29 low-band frequency code, bits 30..39 low-band amplitude. Frequency code = `round(96 * log2(hz / 10))`, clamped to `0..=511` (higher codes not measured). Amplitude = normalised amplitude scaled linearly to `0..=ceiling` (default 450, max 1023). Per byte: `b0 = hf[7:0]`; `b1 = ha[5:0] << 2 | hf[9:8]`; `b2 = lf[3:0] << 4 | ha[9:6]`; `b3 = la[1:0] << 6 | lf[9:4]`; `b4 = la[9:2]`.
- **`renhdrum_pro2_silent_report`**: fills `out_report64` with a zero-amplitude `0x02` report and increments `tid` (used for probing `SDL_SendGamepadEffect` / `SDL_SendJoystickEffect` on open and sending 3 stop packets on shutdown or disable).

---

## 5d. Device table and claim status (v0.6.0)

One VID/PID table for every host, so hosts do not each keep their own list.

```c
#define RENHDRUM_ABI_COMPATIBLE(v) /* same major (v >> 16), DLL >= header */
int32_t renhdrum_device_classify(uint16_t vid, uint16_t pid, RenHdcDeviceInfo *out);
const char *renhdrum_claim_status_text(int32_t code);
```

- **Version check**: at load time test `RENHDRUM_ABI_COMPATIBLE(renhdrum_version())`; if false, report `RENHDRUM_CLAIM_ABI_MISMATCH` and do not call further.
- **`renhdrum_device_classify`**: set `out->struct_size = sizeof(RenHdcDeviceInfo)` first. Returns `RENHDRUM_OK` for a known family, `RENHDRUM_CLAIM_UNSUPPORTED_DEVICE` (`1`) when the family is `RENHDRUM_FAMILY_NONE` (`out` is still filled), `RENHDRUM_ERR_NULL_PTR` for `out == NULL`, `RENHDRUM_ERR_INVALID_ARG` when `struct_size < 16` (nothing written).
- **`RENHDRUM_DEVICE_NO_HD_WRITE`**: never send HD Rumble packets to this pad. `057E:2073` (GameCube controller) powers off when it receives them. `2008` is SDL's virtual combined Joy-Con pair (`RENHDRUM_DEVICE_COMBINED_JOYCON`). Microsoft `045E` is matched by VID alone (any PID), as the recomp bridge does, so only call the function for a device the host already opened as a gamepad. Steam `28DE:1302/1303/1304` carry `RENHDRUM_DEVICE_EXPERIMENTAL` and `steam_grip_format` 8 / 9 / 9.
- **`renhdrum_claim_status_text`**: static NUL-terminated English text with the fix for codes `0..8` (`RENHDRUM_CLAIM_*`); any other code gives `"Unknown status."`. Never NULL, no allocation. The host fills codes 2 to 6 itself (the core opens no device).

## 5d-2. Flydigi Apex 5 reports (unreleased, experimental)

```c
int32_t renhdrum_flydigi_rumble_report(const uint16_t *motors4, uint8_t *out_report32);
int32_t renhdrum_flydigi_trigger_report(int32_t is_right, const uint8_t *effect11_or_null, uint8_t *out_report32);
int32_t renhdrum_flydigi_info_request(uint8_t *out_report32);
int32_t renhdrum_flydigi_is_apex5(const uint8_t *reply, size_t len);
```

Stateless 32-byte HID report builders (`RENHDRUM_FLYDIGI_REPORT_SIZE`; scale the grips by `RENHDRUM_FLYDIGI_GRIP_GAIN` first), no allocation, safe from any thread. `renhdrum_device_classify` returns `RENHDRUM_FAMILY_FLYDIGI` for `37D7:2501`. Usage, pacing and the effect mapping: [flydigi.md](flydigi.md).

## 5e. Test vibration (v0.6.0)

A "Test" button needs no state in the core: the script is a pure function of time.

```c
#define RENHDRUM_DEMO_QUICK_PING 0  /* 150 ms tap left, then right */
#define RENHDRUM_DEMO_TECH_SHOW 1   /* ~2.4 s: tap, low-band sweep, high-band notes */
#define RENHDRUM_DEMO_CHECKUP 2     /* ~4 s: tap, sweep, 4 notes, 4 strength steps, stop */
int32_t renhdrum_demo_sample(int32_t preset, uint32_t t_ms, RenHdSideSample *out_left, RenHdSideSample *out_right);
```

- Call it every tick with `t_ms` = milliseconds since the host pressed "Test", and send both sides to the pad's usual sink (engine `push_sample`, DualSense / Steam `set_target`, Xbox, Pro 2).
- Returns `1` while running, `0` once finished (outputs are zero; stop calling), `RENHDRUM_ERR_NULL_PTR` for a NULL output, `RENHDRUM_ERR_INVALID_ARG` for an unknown preset.
- `QUICK_PING` (ends at 450 ms): 0 to 150 ms left side 0.6 at 160 / 320 Hz, 300 to 450 ms right side.
- `TECH_SHOW` (ends at 2400 ms): 0 to 150 ms tap 0.7; 300 to 1100 ms low band 0.5 sweeping 40 to 160 Hz on a log scale; 1200 to 2400 ms four 300 ms high-band notes at 0.5 on 160, 240, 320 and 480 Hz. Both sides are identical.
- `CHECKUP` (ends at 4000 ms, both sides identical):

| Window (ms) | Part | Signal |
|---|---|---|
| `0..149` | 1. Tap | Both bands at amplitude `0.7` (`160` / `320` Hz) |
| `300..1099` | 2. Sweep | Low band `0.5` sweeping `40 -> 160` Hz on a log scale |
| `1200..2399` | 3. Four notes | High band `0.5` at `160`, `240`, `320`, `480` Hz (300 ms each) |
| `2500..3699` | 4. Strength steps | Low band `160` Hz at `0.25`, `0.5`, `0.75`, `1.0` (300 ms each) |
| `3700..3999` | 5. Stop | Silence (`0.0`) so the player feels the controller stop cleanly |

- No state, no heap allocation, safe to call from the rumble thread.

### Send-rate meter (`renhdrum_test_meter_*`)

```c
typedef struct RenHdTestMeter RenHdTestMeter;
RenHdTestMeter *renhdrum_test_meter_create(void);
void renhdrum_test_meter_destroy(RenHdTestMeter *meter);
void renhdrum_test_meter_record(RenHdTestMeter *meter, uint64_t t_us, bool ok);
int32_t renhdrum_test_meter_format(const RenHdTestMeter *meter, char *out, size_t cap);
```

- Create one meter per connected pad when starting a checkup test, and destroy it once formatting is complete and no send thread can still call `record`.
- **Call `renhdrum_test_meter_record` at the actual packet write site** (where the host sends a HID, SDL, or audio packet to the controller), not where the game pushes a rumble sample. Internally mutex-protected with poison recovery, so it is safe to call from any send thread (`NULL` is a no-op).
- `renhdrum_test_meter_format` writes a NUL-terminated ASCII summary `sent <ok>/<total>, <avg> ms avg, stuck <yes|no>` (`n/a` when fewer than 2 writes were recorded; `stuck yes` if any gap between consecutive `record` calls exceeds 100 ms or 3+ consecutive writes failed). Returns the byte count written excluding NUL, `RENHDRUM_ERR_NULL_PTR`, or `RENHDRUM_ERR_INVALID_ARG` if `cap` is too small.

---

## 5f. HD Haptics+ Core Blocks (v0.7.0)

Full architecture, call flows, sound-class table, and C example: [hd-haptics-plus.md](hd-haptics-plus.md).

### Adaptive Trigger Presets (`RenHdcTriggerPreset`)
```c
RenHdcTriggerPreset *renhdrum_trigger_preset_create(void);
void renhdrum_trigger_preset_destroy(RenHdcTriggerPreset *h);
void renhdrum_trigger_preset_set(RenHdcTriggerPreset *h, uint8_t preset_id, float level, uint32_t now_ms);
void renhdrum_trigger_preset_set_strength(RenHdcTriggerPreset *h, int32_t percent);
int32_t renhdrum_trigger_preset_tick(RenHdcTriggerPreset *h, uint32_t now_ms, uint8_t *out11);
```
- `preset_id`: `RENHDRUM_TRIG_*` (`0..14`, including `14 = RENHDRUM_TRIG_KNOCK` 50 ms feedback push-back).
- `renhdrum_trigger_preset_set_strength`: global force multiplier `percent` `1..100` (`100` = unchanged; scales force only, never timing).

### Adaptive Trigger Director (`RenHdcTriggerDirector`)
```c
RenHdcTriggerDirector *renhdrum_trigger_director_create(void);
void renhdrum_trigger_director_destroy(RenHdcTriggerDirector *d);
void renhdrum_trigger_director_intent(RenHdcTriggerDirector *d, uint8_t side, uint8_t intent, float level, uint32_t now_ms);
void renhdrum_trigger_director_item(RenHdcTriggerDirector *d, uint8_t side, uint8_t kind);
void renhdrum_trigger_director_item_by_code(RenHdcTriggerDirector *d, uint8_t side, int32_t code);
int32_t renhdrum_trigger_director_set_item_rules(RenHdcTriggerDirector *d, const char *rules);
void renhdrum_trigger_director_pull(RenHdcTriggerDirector *d, uint8_t side, float depth01, uint32_t now_ms);
void renhdrum_trigger_director_ammo(RenHdcTriggerDirector *d, uint8_t side, int32_t n);
void renhdrum_trigger_director_game_rumble(RenHdcTriggerDirector *d, float amp01, uint32_t now_ms);
void renhdrum_trigger_director_set_strength(RenHdcTriggerDirector *d, int32_t percent);
int32_t renhdrum_trigger_director_tick(RenHdcTriggerDirector *d, uint8_t side, uint32_t now_ms, uint8_t *out11);
```
- `side`: `0 = L2`, `1 = R2`. Intents `RENHDRUM_INTENT_*` (`0..12`, including `12 = RENHDRUM_INTENT_KNOCK`), item kinds `RENHDRUM_ITEM_*` (`0..6`).
- `renhdrum_trigger_director_set_strength`: global force multiplier for both triggers (`1..100` percent, `100` = unchanged; force only, never timing). The `recomp-c` bridge reads `dualsense_trigger_strength` (`25 / 50 / 75 / 100 %`) and calls this automatically.
- `tick` returns `1` when `out11` has a preset update (including one-shot `OFF`), `0` when idle/unchanged (host uses Tier 1 `renhdrum_tri_trigger_update`), or `< 0` on error.

### Controller Speaker Game Audio (`renhdrum_game_audio_*`)
```c
int32_t renhdrum_game_audio_sync_store(RenHdcDualSenseDsp *dsp, const RenHdcStore *store);
int32_t renhdrum_game_audio_route(const RenHdcDualSenseDsp *dsp, const RenHdcStore *store, int32_t cls);
int32_t renhdrum_game_audio_push(RenHdcDualSenseDsp *dsp, uint32_t voice_id, int32_t cls, const float *mono_or_stereo, size_t frames, int32_t channels, int32_t rate);
int32_t renhdrum_game_audio_headphones(RenHdcDualSenseDsp *dsp, int32_t plugged);
```
- Sound classes `RENHDRUM_SND_NONE` (`0`) and `RENHDRUM_SND_DEVICE..DRIFT` (`1..10`); modes `RENHDRUM_SND_OFF/PAD/BOTH` (`0..2`).
- `renhdrum_game_audio_route(dsp, store, cls)` returns a bitmask of `RENHDRUM_ROUTE_MAIN` (`1`) and `RENHDRUM_ROUTE_PAD` (`2`); either `dsp` or `store` may be `NULL`. Call `renhdrum_game_audio_sync_store` when store settings change so `push` and `route(..., NULL, ...)` stay in sync.
- `renhdrum_game_audio_push` is a live-streaming API: each voice holds a ~170 ms ring buffer (`8192` samples at 48 kHz, overwriting older samples when full) and expires 100 ms after its last push. Do not push an entire multi-second sound in one call (only the tail will remain); instead, pace chunks against a steady clock (~5 ms ticks with ~40 ms of pre-buffer) and pass a unique `voice_id` per playback instance.
- See `include/renhdrum.h` for exact per-function thread-safety and locking contracts (`push` allocates zero heap memory after the first push).

### BARS / BWAV Sound Classifier (`RenHdcSoundTable`)
```c
RenHdcSoundTable *renhdrum_sound_table_create(void);
void renhdrum_sound_table_destroy(RenHdcSoundTable *t);
int32_t renhdrum_sound_table_add_bars(RenHdcSoundTable *t, const uint8_t *bytes, size_t len);
int32_t renhdrum_sound_table_set_rules(RenHdcSoundTable *t, const char *rules);
int32_t renhdrum_sound_table_classify_wave(const RenHdcSoundTable *t, const uint8_t *wave_head, size_t len);
int32_t renhdrum_sound_table_name_of(const RenHdcSoundTable *t, uint32_t crc, char *buf, size_t buflen);
```
- Host decompresses `.bars.zs` before calling `add_bars`; multiple calls accumulate entries, keeping the first name in table order when multiple `AMTA` entries share one `BWAV`.
- `classify_wave` reads the BWAV CRC32 at `+0x08` from `wave_head` (`>= 16` bytes) and applies longest-prefix `prefix=CLASS` rules (`RENHDRUM_SND_NONE` on unknown/invalid input).

---

## 5g. Synthesized Effects (`RenHdcFx`, v0.8.0)

A block that makes short, curated rumble moments the game never sent (rain, a landing, a heal) and mixes them into the game's HD Rumble. It has no output of its own: `renhdrum_fx_mix` makes `RenHdSideSample` every 5 ms, and you feed the result into the sink you already use. Full guide, kinds table and host duties: [hd-haptics-plus.md](hd-haptics-plus.md#7-synthesized-effects-renhdrum_fx_).

```c
RenHdcFx *renhdrum_fx_create(int32_t family);   /* RENHDRUM_FAMILY_*; Xbox keeps only the low band */
void      renhdrum_fx_destroy(RenHdcFx *fx);    /* NULL is a no-op */
int32_t renhdrum_fx_play(RenHdcFx *fx, uint32_t kind, float strength, float pan, float front, uint32_t now_ms);
int32_t renhdrum_fx_loop(RenHdcFx *fx, uint32_t loop_kind, float level, float pan, uint32_t now_ms);
int32_t renhdrum_fx_state(RenHdcFx *fx, uint32_t flags, uint32_t now_ms);
int32_t renhdrum_fx_mix(RenHdcFx *fx, uint32_t now_ms, const RenHdSideSample *game_l, const RenHdSideSample *game_r,
                        RenHdSideSample *out_l, RenHdSideSample *out_r);
```

- `renhdrum_fx_create`: `NULL` on failure.
- `renhdrum_fx_play`: one-shot, `kind` is `RENHDRUM_FX_*` (`0..24`, `RENHDRUM_FX_KIND_COUNT` = `25`). `strength` `0..1`, `pan` `-1..+1`, `front` `-1` (behind) to `+1` (ahead). Returns a voice id `>= 0`, `RENHDRUM_FX_DROPPED` (swallowed by a cooldown, suspend or busy hands; not an error), or `< 0` on error (unknown kind is `RENHDRUM_ERR_INVALID_ARG`).
- `renhdrum_fx_loop`: continuous layer, `loop_kind` is `RENHDRUM_FX_LOOP_*` (`0..5`, `RENHDRUM_FX_LOOP_COUNT` = `6`). `level` `0` fades out; call again to change level or pan.
- `renhdrum_fx_state`: report `RENHDRUM_FX_STATE_*` flags (`SUSPEND`, `HANDS_BUSY`, `UNDERWATER`, `HARD_MUTE`) every frame.
- `renhdrum_fx_mix`: call once per 5 ms on the output thread. `game_l` / `game_r` may be `NULL` (silence).

```c
int32_t renhdrum_fx_take_trigger_pulse(RenHdcFx *fx, uint8_t side, uint32_t now_ms, float *out_level);
int32_t renhdrum_fx_grab(RenHdcFx *fx, int32_t on, float level, uint32_t now_ms);
int32_t renhdrum_fx_take_trigger_hold(RenHdcFx *fx, uint8_t side, uint32_t now_ms, float *out_level);
```

- `renhdrum_fx_take_trigger_pulse`: returns `1` and `*out_level` when a short kick is due for `side` (`0` = L2, `1` = R2); the host then sends `RENHDRUM_INTENT_IMPACT` to the trigger director.
- `renhdrum_fx_grab`: `on = 1` starts a hold (releases itself after 1500 ms), `on = 0` releases now. `renhdrum_fx_take_trigger_hold` returns `1` and a level while a hold is active (the host sends `RENHDRUM_INTENT_CHARGE`).

```c
int32_t renhdrum_fx_gate(RenHdcFx *fx, uint32_t key, uint32_t cooldown_ms, uint32_t now_ms);
int32_t renhdrum_fx_settle(RenHdcFx *fx, uint32_t key, int32_t value, uint32_t hold_ms, uint32_t now_ms);
int32_t renhdrum_fx_tone(RenHdcFx *fx, float lo_amp, float lo_hz, float hi_amp, float hi_hz, float pan, uint32_t now_ms);
int32_t renhdrum_fx_play_curated(RenHdcFx *fx, uint32_t kind, float strength, float pan, uint32_t now_ms);
int32_t renhdrum_fx_loop_curated(RenHdcFx *fx, uint32_t loop_kind, float level, float pan, uint32_t now_ms);
```

- `renhdrum_fx_gate`: host-side cooldown; `1` = allowed (the cooldown starts), `0` = still cooling down. Up to 64 keys.
- `renhdrum_fx_settle`: returns the settled value; a flickering game flag must stay unchanged for `hold_ms` to be accepted. Up to 64 keys.
- `renhdrum_fx_tone`: clean musical tone channel (for example five Ocarina notes). Attack about 18 ms, release about 50 ms, off by itself after 1.8 s. Silent on `RENHDRUM_FAMILY_XBOX` and under `RENHDRUM_FX_STATE_HARD_MUTE`; never triggers pulses.
- `renhdrum_fx_play_curated` / `renhdrum_fx_loop_curated`: same as `play` / `loop`, but they bypass `RENHDRUM_FX_STATE_SUSPEND` (still stopped by `HARD_MUTE`) and never trigger pulses.

Demo preset `RENHDRUM_DEMO_FX_TOUR` (`3`) of `renhdrum_demo_sample` plays every kind once, for a host "Test" button.

---

## 5h. Xbox Two-Motor Mode and Situation Triggers (v0.8.0)

Details and host wiring: [xbox.md](xbox.md#9-two-motor-pads-xbox-360-dualshock-4).

```c
RenHdcXboxRumble *renhdrum_xbox_rumble_create_motors(bool is_bluetooth, int32_t motors);
```
`motors = 4` is the same as `renhdrum_xbox_rumble_create`. `motors = 2` is for a pad without trigger motors (Xbox 360, DualShock 4, XInput pads): the converter folds the trigger pulses into the grip motor on the same side, so `out_motors4[2]` and `out_motors4[3]` stay `0` (a pulse becomes 3 times its level on that grip, held at least 30 ms). Any value other than `2` gives the four-motor converter. Send only the two grip values.

```c
RenHdcTriTrigger *renhdrum_tri_trigger_create(void);
void renhdrum_tri_trigger_destroy(RenHdcTriTrigger *h);
void renhdrum_tri_trigger_note_action(RenHdcTriTrigger *h, uint32_t now_ms);
int32_t renhdrum_tri_trigger_update_xbox(RenHdcTriTrigger *h, uint32_t now_ms, uint8_t depth,
    float amp_low, float freq_low, float amp_high, float freq_high, bool fresh, uint16_t *out_level);
```
One `RenHdcTriTrigger` per trigger (the vibration-reactive trigger state machine from DualSense, since `0.6`). `renhdrum_tri_trigger_update_xbox` is the Xbox variant, called instead of `renhdrum_tri_trigger_update`: pass how far the trigger is pulled (`depth` `0..255`) and the game's rumble for that side. It always writes the trigger-motor level (`0..65535`, steps of 655) to `out_level` and returns `1` when the level changed, `0` when it did not, `< 0` on error. `renhdrum_tri_trigger_note_action` tells the state machine the player is pressing another button (call it every tick while held, before `update`, on the same clock): a press that started after the trigger was held mutes new pulses while held and for 500 ms after.

Only use it with four-motor pads; a two-motor pad has no trigger motor to drive.

---

## 5i. Settings Store, Presets and Xbox Direct

The settings table itself is in section 2c. These are the calls around it.

```c
RenHdcStore *renhdrum_store_create(void);
void    renhdrum_store_destroy(RenHdcStore *s);
int32_t renhdrum_store_reset(RenHdcStore *s);
float   renhdrum_store_shape_amplitude(const RenHdcStore *s, float amplitude);
```
- `renhdrum_store_create`: a store with the recommended defaults. Host-owned, not thread-safe. `renhdrum_store_destroy` frees it; `renhdrum_store_reset` sets every value back to its default.
- `renhdrum_store_shape_amplitude`: the store's intensity (`gain`) and weak-rumble lift (`low_boost`) applied to one amplitude `0..1`. Apply it to the amplitudes you push into `renhdrum_xbox_rumble_*`.

```c
int32_t renhdrum_preset_apply(int32_t kind, RenHdcConfig *config);
int32_t renhdrum_preset_detect(const RenHdcConfig *config, int32_t *out_kind);
```
Preset kinds: `0` Standard, `1` Crisp, `2` Custom. `apply` writes the preset's values into `config`; `detect` reports which preset a config matches (`Custom` when none).

```c
RenHdcXboxDirect *renhdrum_xbox_direct_create(void);
void renhdrum_xbox_direct_destroy(RenHdcXboxDirect *d);
int32_t renhdrum_xbox_direct_push(RenHdcXboxDirect *d, const RenHdcStore *s, int64_t now_us, bool is_right,
    float low_amp, float high_amp, bool triggers, uint16_t *out_motors4);
int32_t renhdrum_xbox_direct_tick(RenHdcXboxDirect *d, int64_t now_us, bool triggers, uint16_t *out_motors4);
```
Xbox Direct mode (store key `xbox_mode` = `1`), one handle per pad. Both calls return a mask: bit 0 = send the grips (`out_motors4[0..2]`, `SDL_RumbleJoystick`, 2000 ms), bit 1 = send the triggers (`out_motors4[2..4]`, `SDL_RumbleJoystickTriggers`, 2000 ms), `0` = nothing to send, `< 0` = error. `triggers` says the pad has trigger motors the host drives. See [xbox.md](xbox.md#8-direct-mode-store-key-xbox_mode--1).

---

## 5j. DualSense Reports and Effect Blocks

```c
int32_t renhdrum_dualsense_dsp_set_speaker(RenHdcDualSenseDsp *dsp, int32_t percent);
int32_t renhdrum_dualsense_dsp_build_bt_report(RenHdcDualSenseDsp *dsp, uint8_t buffer_length, uint8_t *out_report142);
int32_t renhdrum_dualsense_dsp_build_bt36_report(RenHdcDualSenseDsp *dsp, const uint8_t *state47_or_null, uint8_t seq, uint8_t *out_report398);
```
- `renhdrum_dualsense_dsp_set_speaker`: controller speaker level `0..100` percent (USB channel 1 and Bluetooth `0x36` Opus); `0` = off. `RENHDRUM_HD_HAPTICS_SPEAKER_PERCENT` (`60`) is the HD Haptics+ level. Call it on Bluetooth too.
- `renhdrum_dualsense_dsp_build_bt_report`: Bluetooth output report `0x32` (`RENHDRUM_DS5_BT_REPORT_SIZE` = `142` bytes), one per `RENHDRUM_DS5_BT_PERIOD_NS`. Used with HD Haptics+ off.
- `renhdrum_dualsense_dsp_build_bt36_report`: combined Bluetooth report `0x36` (`RENHDRUM_DS5_BT36_REPORT_SIZE` = `398` bytes: rumble, adaptive triggers and one Opus speaker frame). `state47_or_null` is a 47-byte effect block (`NULL` leaves the triggers untouched). Returns `1` = send `out_report398`, `0` = nothing to send (rumble and triggers idle for 2 s), `< 0` on error.

```c
int32_t renhdrum_hd_haptics_speaker_block(int32_t on, uint8_t *out47);
int32_t renhdrum_hd_haptics_trigger_block(int32_t is_right, const uint8_t *effect11_or_null, uint8_t *out47);
int32_t renhdrum_dualsense_evaluate_triggers(uint64_t title_id, bool zl_held, bool zr_held, bool rumble_on,
    int64_t rumble_on_ms, int64_t pulse_age_ms, uint8_t *out_ds5_effects47);
```
- `renhdrum_hd_haptics_speaker_block` / `renhdrum_hd_haptics_trigger_block`: fill a 47-byte `DS5EffectsState` block (`RENHDRUM_DS5_EFFECTS_SIZE`) for USB HID or for the Bluetooth `state47_or_null` argument: speaker open or release, and a single-trigger update or off (`effect11_or_null`, `is_right` selects R2). Return `0` on success, `RENHDRUM_ERR_NULL_PTR` if `out47` is `NULL`.
- `renhdrum_dualsense_evaluate_triggers`: title-profile trigger effects from the held ZL / ZR state and the rumble timing, written as a 47-byte block to `out_ds5_effects47`.

---

## 5k. Switch Click Packets

Helpers for the click-style encoding of the 10-byte Switch HD Rumble packet. The engine builds packets itself; call these only if you encode or inspect packets on your own.

```c
int32_t renhdrum_click_amp4(float amplitude);
int32_t renhdrum_click_amp7(float amplitude);
int32_t renhdrum_click_build_packet(float amp_l, float amp_r, uint8_t *out_packet10);
int32_t renhdrum_click_encode_side(const RenHdClickSide *side, uint8_t *out_bytes4);
int32_t renhdrum_click_decode_side(const uint8_t *in_bytes4, RenHdClickSide *out_side);
int32_t renhdrum_click_is_dual_wave_side(const uint8_t *in_bytes4);
int32_t renhdrum_click_is_click_packet(const uint8_t *in_bytes10);
```
- `renhdrum_click_amp4` / `renhdrum_click_amp7`: quantize an amplitude `0..1` to the 4-bit or 7-bit field.
- `renhdrum_click_build_packet`: writes a 10-byte packet for the two sides to `out_packet10`; returns `1` when any side is non-silent, `0` when both are silent.
- `renhdrum_click_encode_side` / `renhdrum_click_decode_side`: pack or unpack one side (4 bytes) from or to a `RenHdClickSide`; decode failure is `RENHDRUM_ERR_DECODE_FAILED`.
- `renhdrum_click_is_dual_wave_side` / `renhdrum_click_is_click_packet`: `1` if the 4-byte side or the 10-byte packet has that shape, else `0`.

---

## 6. Real-Time Memory Guarantees

The following functions are strictly guaranteed to perform **zero heap allocations**:
- `renhdrum_engine_push_sample`
- `renhdrum_engine_push_half_sample`
- `renhdrum_engine_tick`
- `renhdrum_dualsense_dsp_set_target`
- `renhdrum_dualsense_dsp_set_half_target`
- `renhdrum_dualsense_dsp_fill_f32`
- `renhdrum_pro2_push_half_sample`
- `renhdrum_pro2_build_report`
- `renhdrum_pro2_silent_report`
- `renhdrum_demo_sample`
- All stateless encoders (`renhdrum_encode_*`, `renhdrum_amfm_*`, `renhdrum_crisp_*`)

---

## Upgrading from 0.5 to 0.6

1. **Replace `include/renhdrum.h` and `renhdrum.dll` together.** Check compatibility at load time with `RENHDRUM_ABI_COMPATIBLE(renhdrum_version())` (same major `v >> 16`, `DLL >= header`).
2. **All 0.5 functions keep identical signatures.** Behavior is not fully identical: later releases changed a few things a 0.5 host can notice (a 1 s silence watchdog and the Linux settings file read by `renhdrum_settings_resolve` in `0.6.1`, the options table index shift in `0.7.0`, the Mode 2 curve, and `renhdrum_store_shape_amplitude` input checks). See [UPGRADING.md](../../UPGRADING.md) for the full 0.5 → 0.8 list and checklist.
3. **All new 0.6 functions are optional.** Load them by name if you use them:
   - Adaptive trigger presets: `renhdrum_trigger_preset_create` / `destroy` / `set` / `tick`
   - Switch 2 Pro HD Rumble 2 (experimental): `renhdrum_pro2_create` / `destroy` / `push_half_sample` / `build_report` / `silent_report`
   - Shared device table & claim status: `renhdrum_device_classify`, `renhdrum_claim_status_text`
   - Test vibration & send-rate meter: `renhdrum_demo_sample` (`RENHDRUM_DEMO_CHECKUP`) and `renhdrum_test_meter_create` / `destroy` / `record` / `format`
4. **Standard checkup report line format** (for copy-paste bug/controller reports):
   `<pad name> | <VID:PID> | <USB|BT> | RenHDrum <x.y.z> | <host> <ver> | <meter text> | <answer>`

### New in 0.7.0–0.7.2

1. **HD Haptics+ core blocks (`0.7.0`)**:
   - Adaptive Trigger Director: `renhdrum_trigger_director_*`, `RENHDRUM_INTENT_*` (`0..12`, adding `RENHDRUM_INTENT_KNOCK` / `RENHDRUM_TRIG_KNOCK`), `RENHDRUM_ITEM_*` (`0..6`).
   - Controller speaker game audio: `renhdrum_game_audio_sync_store` / `route` / `push` / `headphones` (`RENHDRUM_SND_*`, `RENHDRUM_ROUTE_*`).
   - BARS / BWAV sound classifier: `renhdrum_sound_table_create` / `destroy` / `add_bars` / `set_rules` / `classify_wave` / `name_of`.
   - Settings flags & rows: `RENHDRUM_OPT_NEEDS_GAME_LAYER` (`1u`), `RENHDRUM_OPT_NEEDS_GAME_AUDIO` (`2u`), `dualsense_hd_triggers`, `dualsense_game_sounds*`, `dualsense_snd_*`.
2. **Pro 1 / Xbox Switch 2 curve (`0.7.1`)**: lighter `PRO_DEFAULT` (`0.004, 0.026, 0.170, 0.570, 0.975`) + prebuilt `librenhdrum.so` / `librenhdrum.dylib` (Tier 2).
3. **Global trigger force & speaker calibration (`0.7.2`)**:
   - `renhdrum_trigger_director_set_strength` and `renhdrum_trigger_preset_set_strength`, plus store key `dualsense_trigger_strength` (`25 / 50 / 75 / 100 %`, default `100 %`; force only, never timing).
   - Controller speaker game-sounds `100 %` level halved relative to pre-0.7.2 (range `0–200 %` unchanged; DualSense BT `crisp_notes` off by default).

### New in 0.8.0

API only grew: every `0.6.x` and `0.7.x` export keeps its signature, so a host built for `0.6` or newer takes the `0.8.0` library as a drop-in.

1. **Synthesized effects**: `renhdrum_fx_*` (section 5g), `RENHDRUM_FX_*` kinds and layers, `RENHDRUM_DEMO_FX_TOUR`.
2. **Xbox situation triggers**: `renhdrum_tri_trigger_update_xbox` (section 5h).
3. **Two-motor pads**: `renhdrum_xbox_rumble_create_motors(is_bluetooth, 2)` for DualShock 4, Xbox 360 and pads without trigger motors (section 5h); options `ds4_enabled` / `ds4_strength`.
4. **Switch 2 curve for Pro Controller (Mode 2)**: `0.030 / 0.240 / 0.570 / 0.975`; small rumble is clear again, strong hits stay at the `0.7.1` level. Xbox (the four-motor translation) follows the same curve.
5. **Linux ARM64**: `librenhdrum.so` for `arm64`.
6. `RENHDRUM_VERSION` is `0x000800`.
