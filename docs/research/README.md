# RenHDrum Technical Research Monographs

This series of technical monographs documents the reverse engineering, physical calibration, and real-time DSP algorithms developed for Nintendo Switch HD Rumble and PlayStation 5 DualSense Audio Haptics.

---

## Terminology & Legacy Flag Mapping

During early experimental development, several features were assigned internal working codes. The following table maps these legacy feature codes to their standardized technical designations used throughout this documentation and the public C ABI:

| Legacy Code | Internal Configuration Key | Standard Technical Name | Description |
|---|---|---|---|
| **Card 1** | `usb_no_queue` | **USB Idle-Gated No-Queue** | Non-blocking USB writes gated on HID driver idle state with peak energy merging. |
| **Card 3** | `envelope_5ms` | **5 ms Multi-Sample AM/FM Envelope (USB)** | Time-sliced 3-slot sub-packet amplitude and frequency envelope within 15 ms transmission frames. |
| **Card 5** | `frequency_in_packet` | **In-Packet Frequency Encoding** | Real-time frequency modification inside packet payloads (`FormatThree7bit` and `FormatTwo14bit`). |
| **Card 7** | `frequency_both_bands` | **Dual-Band Frequency Switching** | Independent dynamic frequency updates across both low and high resonance bands. |
| **Card 8** | `crisp_notes` | **Crisp Notes Transient Shaping (USB)** | Dynamic attack transient accentuation (+3 dB onset boost followed by -3 dB sustain decay). |
| **Card B1** | `bt_after_input` | **Bluetooth Write-After-Input Gating** | Transmitting wireless rumble packets immediately after reading an input report. |
| **Card B2** | `bt_crisp_notes` | **Crisp Notes Transient Shaping (Bluetooth)** | Attack transient shaping adapted for wireless Bluetooth transmission windows. |
| **Card B3** | `bt_fast` | **Bluetooth Idle-Gated 5 ms Framing** | Low-latency 5 ms multi-sample packet streaming over wireless links when radio conditions permit. |

---

## Monographs in This Series

### Packets and Transport

1. [**01: HD Rumble Packet Format & Physical Calibration**](01-hd-rumble-packet-format.md)  
   Subcommand `0x10` byte layouts, the dekuNukem 101-threshold amplitude table, and standard 4-byte channel encoding.
2. [**02: 5 ms AM/FM Multi-Sample Envelope & Crisp Notes**](02-amfm-multisample-and-crisp-notes.md)  
   Multi-sample packet formats (`FormatThree`, `FormatThree7bit`, `FormatTwo14bit`), hardware envelope constraints, sub-5-bit floor handling, and crisp note shaping.
3. [**03: Bluetooth Congestion & Pacing Modes**](03-bluetooth-congestion-and-pacing.md)  
   Half-duplex Bluetooth collision dynamics, the 150 ms refresh interval, Write-After-Input gating, **Detailed (5 ms)** and **Compatible** modes, the 1 s silence watchdog, and legacy Ryuhdr tiers in `HD_BT_LEVELS`.
4. [**04: USB Idle-Gated Writes & Dense Rate Detection**](04-usb-idle-gated-writes.md)  
   USB 15 ms idle gating, peak energy merging (`HDSync_MergeSide`), and rolling 250 ms sample rate auto-slowdown detection (`HdDenseDetector`).
6. [**06: SDL3 vs SDL2 HIDAPI Rumble Thread Architecture**](06-sdl3-vs-sdl2-rumble-thread.md)  
   Comparative analysis of `libsdl-org/SDL` (`release-3.4.8` / `3.4.22`), blocking delays, input report starvation, atomic idle state tracking, direct `0003` dispatch, and Windows `3.4.x` vs `3.5.2` Xbox trigger backends.
12. [**12: Switch 2 Pro Controller and Joy-Con 2 Packets**](12-switch-2-pro-and-joy-con-2-packets.md)  
    *Experimental*: 40-bit low-band-first HD Rumble 2 samples, 10-bit frequency law, linear `0.98` amplitude scaling, `1002` vs `450` strength ceilings, 64-byte Pro 2 report `0x02` and 33-byte Joy-Con 2 packet layouts, 15 ms pacing with 7 ms dual-half staggering, and comparison with Switch Pro Controller 1.
15. [**15: Connecting Switch 2 Controllers over Bluetooth**](15-connecting-switch-2-controllers.md)  
    *Experimental*: why hosts need their own Bluetooth LE transport, comparison of eight open-source stacks (`mkw-recomp` MIT as primary reference, `nxnative`, `dkb-pc-recomp`, `Lichii-Rewrite`, `joy2con`, `bluez-switch2`, `Switch2Connect`, `pad2go`), practical host lessons, and plugging RenHDrum's packet builders into a BLE transport.

### By Controller

5. [**05: DualSense 48 kHz Audio Haptics DSP**](05-dualsense-audio-haptics.md)  
   4-channel 48 kHz float32 synthesis, $x^{0.5}$ power scaling, 4 ms smoothing, per-side `nx2_mode` snapshot, golden waveform verification, Bluetooth `0x36` Opus / `0x32` buffer `64`, speaker route `0x38`, and BT write-failure resilience.
8. [**08: Steam Controller Haptics — SDL3 Analysis & Grip Audio**](08-steam-controller-haptics.md)  
   *2026 grip audio: experimental (built from iafx's measurements); 2026 trackpads (`0x83`): experimental; 2015 controller: research*: SDL 3.4.8 HIDAPI transport audit, `0x86` / `0x88` mu-law grip PCM streaming, and hardware measurements.
10. [**10: Xbox One Rumble — Translating HD Rumble to Four Motors**](10-xbox-one-rumble.md)  
    ERM vs LRA, Windows API paths (`RAWINPUT` on SDL `3.4.x` vs GameInput v4 on `3.5.2`), 50 ms / 40 % impact trigger pulses, 1 s / 100 ms keepalives, two-motor folding (`360`, `DS4`), dropped approaches, and 17 replayable traces.
11. [**11: Switch 2 HD Rumble — Signal Path, Commands, and Emulation Realities**](11-switch2-hd-rumble.md)  
    IPC commands 213/214/220, the `Mode` flag, why retail games still send 2-band parametric vibration, the fixed DualSense Mode 2 law (`3.5 * a^0.75`), Pro Controller 1 `PRO_DEFAULT` (`0.004` floor cut), Xbox One S translation via `PRO_DEFAULT`, and the 2000 ms hanging rumble defect.
13. [**13: Steam Deck Trackpad Haptics**](13-steam-deck-haptics.md)  
    *Experimental*: two actuators behind the trackpads (`28DE:1205`), one-tone-per-side `0xEA` layout, `^0.6` gain curve lifting light rumble, 30 ms pacing and clean stop, SDL → HID `interface 2` → normal rumble send order, and the Linux `hidraw` guard.

### Haptics Design & Integration Lessons

7. [**07: Integration Lessons & Edge Cases**](07-integration-lessons.md)  
   Practical lessons from host integrations: unpatched runtime degradation, disconnect and lock-ordering safety, `renhdrum_check_abi`, byte-safe inputs, `rh_vibration_for`, Container ID speaker matching, atomic `renhdrum.ini`, and `renhdrum-doctor`.
9. [**09: Two Ancestors — yuzu, Ryujinx and Their Forks**](09-yuzu-and-ryujinx-lineage.md)  
   Source-checked survey: philosophies and timeline, dynarmic vs ARMeilleure, what PGO does (and does not) optimize in an emulator, PPTC vs AOT vs the 2026 recompilation wave, and how both projects ended.
14. [**14: Rumble That Means Something**](14-rumble-that-means-something.md)  
    Restraint-first haptic design: why quiet contrast beats constant buzz, three-tier priority with ducking, OoT allowlist and denylist, integration lessons from OoT and TotK, and approaches tried and dropped.
