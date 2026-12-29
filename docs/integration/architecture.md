# RenHDrum Architecture & Module Layout

RenHDrum is an ultra-low-latency HD Rumble and DualSense audio haptics DSP engine implemented in safe Rust, exporting a zero-allocation C ABI.

---

## 1. System Architecture

```mermaid
graph TD
    subgraph Emulators & Host Applications
        A1[C++ Emulator / Brontide] -->|Direct C ABI| FFI[renhdrum.dll / .so / .dylib + include/renhdrum.h]
        A2[C# .NET Emulator / Ryuhdr] -->|C ABI LibraryImport| FFI
        A3[Native PC Ports] -->|Static / Dynamic Link| FFI
    end

    subgraph RenHDrum Core Engine
        FFI --> ENG[RenHdcEngine]
        FFI --> DSP[RenHdcDualSenseDsp]
        FFI --> XBX["ERM Translator (Xbox / 2-Motor)"]
        FFI --> STAT[Stateless Encoders]

        ENG --> PLAN[AM/FM Planner]
        ENG --> DET[Detectors: Dense, Click, Short Pulse]
        ENG --> PAC[Pacing & Token Bucket]

        PLAN --> ENC[Encoding: Standard, AM/FM, Crisp Notes]
        DSP --> HAPT[48 kHz DualSense Synthesizer]
        DSP --> BT36["BT 0x36 Report + Opus Speaker"]
    end

    subgraph Transport & Physical Hardware
        ENG -->|Subcommand 0x10| SDL[Patched SDL3 Core]
        SDL -->|USB 15 ms| SW_USB[Switch Controller USB]
        SDL -->|BT Detailed 5 ms / Compatible| SW_BT[Switch Controller Bluetooth]
        HAPT -->|4-Ch 48 kHz PCM| DS_USB[DualSense VCM Haptics USB]
        BT36 -->|HID 0x36 / 0x32| DS_BT[DualSense Bluetooth]
        XBX -->|4-Motor + Impulse Triggers| XBOX_HW[Xbox One / Series]
        XBX -->|2-Motor ERM| ERM_HW[DualShock 4 / Xbox 360 / Flydigi Apex 5]
    end
```

---

## 2. Source Code Modules (`src/`)

| Module Path | Primary Responsibility |
|---|---|
| `src/lib.rs` | Root crate exports, public Rust API, re-exports for C FFI. |
| `src/ffi.rs` | C ABI implementation (`extern "C"`), null-safety bounds checking, zero-allocation wrappers. |
| `src/backend/nintendo_hd.rs` | Core stateful Nintendo Switch HD Rumble engine lifecycle and dispatch timing. |
| `src/planner/amfm_planner.rs` | 5 ms AM/FM multi-sample envelope planner and hardware envelope constraint validation. |
| `src/planner/amfm_measure.rs` | AM/FM pitch calibration, test pattern generators, and ladder measurements. |
| `src/encoding/standard.rs` | Standard dekuNukem 4-byte frequency and amplitude encoding table (101 thresholds). |
| `src/encoding/amfm.rs` | FormatThree (3x5-bit), FormatThree7bit (3x7-bit), and FormatTwo14bit bit-packing. |
| `src/encoding/crisp_notes.rs` | Crisp attack accentuation (+3 dB onset / -3 dB sustain decay). |
| `src/encoding/click.rs` | Nintendo hardware click pulse packet structures and classification. |
| `src/detectors/dense.rs` | High-density sample stream detector (250 ms rolling window, auto-slowdown trigger). |
| `src/detectors/click_detector.rs` | Transient pulse detector identifying isolated click candidates. |
| `src/detectors/short_pulse.rs` | Short pulse envelope and duration validation. |
| `src/dualsense/haptics.rs` | 4-channel 48 kHz DualSense real-time audio haptic synthesizer for VCM coils. |
| `src/dualsense/settings.rs` | DualSense DSP volume, power curves, smoothing windows, and crisp options. |
| `src/dualsense/trigger_effect.rs` | DualSense adaptive trigger effect parameter formatting (11-byte state). |
| `src/dualsense/trigger_profile.rs` | Preset adaptive trigger response curves and feedback profiles. |
| `src/preset.rs` | Standard, Balanced, and Quality presets with round-trip configuration detection. |
| `src/settings.rs` | Settings resolution, configuration clamping, and legacy override file processing. |
| `src/status.rs` | Human-readable telemetry formatting for active rumble status. |
| `src/play_report.rs` | Detailed logging and performance diagnostic report generator. |
| `src/ipc.rs` | 4096-byte memory-mapped shared memory structures (`RenHDrumSharedMemory`). |
| `src/nx2.rs` | Switch 2 Mode 2 translation: DualSense noise floor (`<= 0.001 -> 0`, fixed L1 law in `dualsense::haptics`), Pro 1 `PRO_DEFAULT` (`T = 0.004`) with low-frequency boost, Xbox following `PRO_DEFAULT`, mode state. |
| `src/test_pattern.rs` | Diagnostic test patterns and hearing test sequences. |
| `src/options.rs` | Settings table and value store (`renhdrum_options`, `RenHdcStore`, `renhdrum_store_to_config`) that hosts draw their settings page from (46 rows in `0.9.0`; 47 on this branch with `flydigi_triggers`). |
| `src/device.rs` | Controller identification table (`renhdrum_device_classify`), supported-device capability table (`renhdrum_supported_devices`, `renhdrum_device_capabilities`), and claim-status texts shared by all hosts. |
| `src/demo.rs` | Stateless "Test" button vibration script. |
| `src/test_meter.rs` | Thread-safe send-rate meter for controller checkup tests. |
| `src/trace.rs` | Optional CSV trace of what the core sends (`hdrumble_trace.txt` flag file). |
| `src/audio/bars.rs` | Nintendo BARS / AMTA / BWAV sound-name lookup and rule-based sound classes. |
| `src/dualsense/bt_haptics.rs` | DualSense over Bluetooth: default combined report `0x36` (rumble + adaptive triggers + Opus speaker, speaker path `0x38`) and fallback report `0x32` (default buffer `64` in `0.9.0`) when HD Haptics+ is off. |
| `src/dualsense/game_audio.rs`, `speaker.rs`, `opus_codec.rs` | Controller speaker game-audio mixer, speaker synthesis (including experimental material sounds), and the embedded Opus encoder for Bluetooth speaker packets. |
| `src/dualsense/motor.rs`, `tri_trigger.rs`, `trigger_preset.rs`, `trigger_director.rs` | Motor-style body shift, vibration-reactive adaptive trigger (DualSense & Xbox), trigger presets, trigger ownership, and the intent-based trigger director (including `RENHDRUM_ITEM_KART`). |
| `src/fx/` | Synthesized effects (`renhdrum_fx_*`): 35 one-shot kinds and 9 continuous layers in `0.9.0`. |
| `src/nintendo2/pro2.rs`, `src/nintendo2/joycon2.rs` | Switch 2 Pro Controller (USB & Bluetooth) and Joy-Con 2 (Bluetooth) HD Rumble 2 packers (experimental, default ceiling `1002`). |
| `src/valve/grip.rs`, `src/valve/tone.rs` | Steam Controller (2026) grip haptics (HID report `0x88`, mu-law PCM) and trackpad tones for Steam Deck (`0xEA`) and Steam Controller 2026 (`0x83` / `0x82`) (experimental). |
| `src/flydigi/mod.rs` | Flydigi Apex 5 series stateless 32-byte HID reports for grips and force triggers (experimental). |
| `src/xbox/` | Xbox One / Series mapping (band classifier, ERM rotor model, contextual LT/RT impulse triggers, Direct mode, `renhdrum_xbox_trigger_effect`) and 2-motor ERM translation (DualShock 4 / Xbox 360 / Flydigi Apex 5, folding trigger kicks into grip). |

---

## 3. Three-Tier Testing Strategy

RenHDrum enforces a comprehensive 3-tier testing regimen across all commits:

1. **Unit & Integration Test Suite (over 600 Rust tests across `src/` and `tests/`, plus C ABI checks)**:
   - Covers bit-level packing, frequency-to-code formulas, token-bucket timers, auto-slowdown state transitions, struct layout (`tests/abi_layout.rs`), compatibility table validation (`tests/check_compatibility_json.py`), and edge cases (such as sub-5-bit silent floor handling and panic-free hostile inputs).
2. **DualSense Golden Waveform Test (`tests/golden_dualsense.rs`)**:
   - Compares the real-time synthesized 48 kHz PCM output against reference hardware recordings across varying chunk buffer sizes.
   - Guaranteed maximum absolute deviation: $\le 2.4 \times 10^{-6}$.
3. **Physical Constant Guardrails (`tests/guardrails.rs`)**:
   - Invariant regression tests locking all physical constants: the dekuNukem 101-threshold amplitude table (summing to `2,595,520`), Bluetooth intervals, AM/FM 15 ms envelope bounds, and DualSense acoustic haptic constants.

---

## 4. Known Technical Limitations

- **DualSense over Bluetooth**: there is no 4-channel USB Audio Class endpoint over Bluetooth, so an audio stream only works over wired USB. Over Bluetooth the host builds HID reports with `renhdrum_dualsense_dsp_build_bt36_report` or `renhdrum_dualsense_dsp_build_bt_report` and sends them itself (see [recomp-games.md](recomp-games.md), section 4.2). This path has been tested on Windows only.
- **Settings resolution**: `renhdrum_settings_resolve` queries local override files and shared memory (Brontide only); other hosts use `renhdrum_settings_resolve_pure`, which uses only the config passed in.
