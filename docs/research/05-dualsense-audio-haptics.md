# Monograph 05: DualSense 48 kHz Audio Haptics DSP

This monograph explains the mathematical synthesis of real-time 4-channel 48 kHz PCM audio haptics for Sony PlayStation 5 DualSense voice coil motors (VCM) over USB.

---

## 1. Physical Actuator Mapping & Signal Routing

The DualSense controller's internal DAC drives its voice coil motors via audio channels:
- **Channels 0 & 1 (Front Left / Front Right)**: Headphone audio and internal speaker.
- **Channels 2 & 3 (Rear Left / Rear Right)**: Left and Right VCM haptic coils (also referenced as Channels 3 and 4 in 1-indexed audio documentation).

With **HD Haptics+** off (the standard DualSense mode verified by `tests/golden_dualsense.rs`), RenHDrum generates pure silence ($0.0$) on channels 0 and 1, routing synthesized tactile waveforms exclusively to channels 2 and 3. With **HD Haptics+** on (default), channel 1 carries the controller speaker signal (taps + routed game sounds when `renhdrum_dualsense_dsp_set_speaker` / `renhdrum_game_audio_push` are active) while channels 2 and 3 drive the VCM coils:

```
Host Stream Output (48000 Hz, Float32 Interleaved):
[ Ch0: 0.0 | Ch1: 0.0 (standard) or Speaker (HD Haptics+) | Ch2: Left VCM | Ch3: Right VCM ]
```

---

## 2. Non-Linear Power Curve & Power Ceiling

Physical voice coil motors exhibit a non-linear displacement-to-voltage response curve. Human fingertips perceive mechanical power non-linearly:

1. **Square-Root Amplitude Compression ($x^{0.5}$)**:
   Input game amplitude $a \in [0.0, 1.0]$ is mapped through a non-linear square-root curve:
   $$A_{\text{perceptual}} = a^{0.5} = \sqrt{a}$$
   This lifts delicate, subtle texture vibrations into the physical actuator's active tactile sensitivity zone without overdriving heavy impacts.
2. **Thermal & Mechanical Power Ceiling (`0.8`)**:
   Continuous maximum excursion on DualSense VCM coils generates substantial heat and distortion. Output amplitude is strictly limited:
   $$A_{\text{out}} = \min(A_{\text{perceptual}} \times V_{\text{gain}}, 0.8)$$
   Where `0.8` represents the maximum safe sustained power ceiling (`DUALSENSE_OUTPUT_CEILING = 0.8`).

---

## 3. Real-Time Sliding Smoothing & Frequency Phase Synthesis

To prevent acoustic pops and transient clicks when games rapidly modulate vibration targets:

### 4 ms Sliding Low-Pass Filter
Frequency transitions are smoothed across a 4 ms window (`DUALSENSE_SMOOTHING_MS = 4.0`):
$$\Delta_{\text{max}} = \frac{\Delta t}{4.0\text{ ms}}$$
$$f_{\text{current}}(t) = f_{\text{current}}(t - \Delta t) + \text{clamp}(f_{\text{target}} - f_{\text{current}}, -\Delta_{\text{max}}, \Delta_{\text{max}})$$

### Continuous Double-Precision Phase Accumulation
Phase stepping utilizes 64-bit precision (`f64`) before conversion to 32-bit float (`f32`) audio frames:
$$\phi(t + 1) = \left( \phi(t) + \frac{2\pi \cdot f_{\text{current}}}{48000.0} \right) \pmod{2\pi}$$
$$s(t) = A_{\text{out}} \times \sin(\phi(t))$$

---

## 4. Chunk-Independent 256-Frame Crisp Windows

Host audio engines request variable buffer chunk sizes depending on driver configurations (e.g. 128, 256, 512, or 1024 frames per callback).

If crisp note attack shaping were tied to the host's callback chunk size, varying buffer configurations would alter the note's perceived sharpness:
- RenHDrum decouples attack shaping by maintaining an internal **fixed 256-frame crisp window** ($256 / 48000 \approx 5.33\text{ ms}$).
- Regardless of whether the host pulls audio in 64-frame or 1024-frame chunks, the crisp attack envelope remains strictly invariant.

---

## 5. Golden Waveform Verification Methodology

To verify bit-exact DSP behavior across toolchain updates and platform architectures, RenHDrum includes a golden waveform regression test (`tests/golden_dualsense.rs`).

- **Test Suite**: Measures synthesized waveforms across four test scenarios (`basic`, crisp transient note, frequency glide, and physical amplitude limits) at three callback chunk sizes (`256`, `480`, and `64` frames).
- **Silence Watchdog**: `DS_SILENCE_WATCHDOG_FRAMES` (`48_000` frames = 1 s at 48 kHz in `src/dualsense/haptics.rs`) silences the DSP if no new target arrives for 1 s.
- **Per-Side Switch 2 Mode Snapshot (`0.9.0`)**: `DualSenseHapticsDsp` snapshots `nx2_mode_left` and `nx2_mode_right` when targets are submitted (`make_side_with_mode` / `crisp_side_with_mode`), so a mode-0 stop on one side cannot reshape an active Switch 2 mode-2 haptic on the other side. Hosts can therefore leave `crisp_notes` enabled.
- **Precision Guarantee**: Evaluates maximum absolute deviation against reference recording benchmarks:
  $$\max |s_{\text{renhdrum}}(t) - s_{\text{benchmark}}(t)| \le 2.4 \times 10^{-6}$$
- **Verification Threshold**: Guaranteed pass at `TOLERANCE = 1e-5`, ensuring negligible drift from hardware-verified benchmarks.

---

## 6. Bluetooth Transport (Report `0x36` Default / Report `0x32` Fallback)

Over Bluetooth, DualSense voice-coil haptics are driven by HID output reports rather than USB Audio Class streaming:
- **With HD Haptics+ on (default)**: `renhdrum_dualsense_dsp_build_bt36_report` builds the 398-byte combined report `0x36` every 10.667 ms (`DS5_BT_HAPTICS_PERIOD_NS`), packing 3 kHz rumble, adaptive triggers (`state47_or_null`), and a 200-byte Opus speaker frame (sub-packet `0x93`, via vendored `libopus` 1.5.2). The DSP speaker signal on channel 1 (512 mono samples per 10.667 ms tick) is linearly resampled to 480 samples and duplicated into L/R interleaved stereo for 48 kHz stereo CBR 160 kb/s encoding; silence uses the prebuilt TOC `0xF4` frame. After `DS5_BT36_IDLE_BLOCKS` (`188` blocks, ~2 s) of silence with idle triggers, the builder returns `0` to let the radio rest.
- **Speaker audio route `0x38` (`0.9.0`)**: Both the USB 47-byte speaker block (`hd_haptics_speaker_block`, byte 7) and Bluetooth report `0x36` (byte 20, i.e. `13 + 7`) now use `DS5_SPEAKER_ROUTE = 0x38` instead of `0x30`, which is audibly louder at the same volume setting (default speaker taps volume `60`%, controlled by `dualsense_speaker_taps_volume`; `0` disables taps and omits sub-packet `0x93`). Speaker taps also yield automatically while real game audio plays, and experimental material sounds (`renhdrum_dualsense_dsp_play_material`, default off) yield to real game audio as well.
- **With HD Haptics+ off**: `renhdrum_dualsense_dsp_build_bt_report` builds the 142-byte report `0x32` carrying 32 stereo frames of signed 8-bit PCM at 3000 Hz, delivered every 10.667 ms (~93.75 reports/s). RenHDrum converts internal 48 kHz DSP frames via 16:1 block averaging into 3 kHz s8 samples:

| Bytes | Value | Description |
|---|---|---|
| `0` | `0x32` | HID Bluetooth output report ID |
| `1` | `seq << 4` | 4-bit sequence counter (0..15), incremented per report |
| `2..3` | `0x91, 7` | Packet 0x11 with size header (7 bytes) |
| `4` | `0xFE` | Microphone state (0xFE = session closed) |
| `5..8` | `0` | Reserved / padding |
| `9` | buffer length | Target buffer length (`DS5_BT_BUFFER_LENGTH_DEFAULT = 64` in `0.9.0`, matching `0x36`; pass `0xFF` to keep the legacy SAxense value) |
| `10` | counter | 8-bit wrapping packet counter |
| `11..12` | `0x92, 64` | Packet 0x12 with size header (64 PCM bytes) |
| `13..76` | PCM `[s8; 64]` | 32 interleaved stereo pairs (Left, Right) at 3000 Hz |
| `77..137` | `0` | Trailing padding |
| `138..141` | CRC32 (LE) | Standard CRC32 (`0xEDB88320`) over `0xA2` + bytes 0..137 |

### Bluetooth Bridge Resilience (`0.9.0`)

In `integrations/recomp-c/bridge/renhdrum_recomp_bridge.c`, brief wireless glitches no longer drop straight to standard rumble:
- Fallback requires at least `RH_BT_FAIL_MIN_COUNT` (`3`) consecutive write failures spanning at least `RH_BT_FAIL_WINDOW_NS` (`500 ms`); any successful write resets the counter.
- A timed-out HID write (`RH_BT_WRITE_TIMEOUT_NS = 500 ms`) closes and reopens the Bluetooth handle after 1 timeout instead of waiting for 3 (~3 s), and delayed writes drop missed 10.667 ms slots instead of bursting catch-up packets.

### Changes & Dropped Defaults

- **Speaker route `0x30` -> `0x38` (`0.9.0`):** `0x30` was replaced because `0x38` (enabling bit 3) measured audibly louder over both USB and Bluetooth in listening checks; behavior with headphones plugged into the controller is still **Experimental** and worth reporting if unusual.
- **Report `0x32` buffer length `0xFF` -> `64` (`0.9.0`):** `0xFF` was replaced as the default macro to align `0x32` with report `0x36` and reduce buffering delay. Because `DS5_BT_BUFFER_LENGTH_DEFAULT` is a header macro, hosts must rebuild against the `0.9.0` header to pick it up (or pass `0xFF` explicitly for the old behavior).
- **Immediate BT fallback on a single write failure:** dropped in `0.9.0` because short radio dropouts caused silent idle gaps.

Report `0x32` structure reverse-engineered by egormanga ([SAxense](https://github.com/egormanga/SAxense), MPL-2.0); combined report `0x36` layout after Enhanced-PS5-DualSense-Haptics-Bridge (MIT). Reimplemented cleanly in `src/dualsense/bt_haptics.rs` and `src/dualsense/opus_codec.rs` with zero heap allocation.

---

## Sources

- `src/dualsense/haptics.rs`, `src/dualsense/bt_haptics.rs`, and `src/dualsense/opus_codec.rs` in this repository.
- `tests/golden_dualsense.rs` and `tests/golden/dualsense.txt` (verified against Ryuhdr golden waveforms).
- `integrations/recomp-c/bridge/renhdrum_recomp_bridge.c` (`RH_BT_FAIL_MIN_COUNT`, `RH_BT_FAIL_WINDOW_NS`, `RH_BT_WRITE_TIMEOUT_NS`).
- egormanga, [SAxense](https://github.com/egormanga/SAxense) (MPL-2.0, report `0x32` layout reference only).
- ragnarok179, `Enhanced-PS5-DualSense-Haptics-Bridge` (MIT, report `0x36` and Opus parameter reference only).
