# Monograph 13: Steam Deck Trackpad Haptics

This monograph documents how RenHDrum 0.9.0 drives the two trackpad actuators inside the Steam Deck (`28DE:1205`) using feature report `0xEA`: the one-tone-per-side packet layout, the experimental gain curve that lifts light rumble, packet pacing and clean shutdown, the SDL → direct HID → normal rumble send order, and the Linux `hidraw` guard that keeps button input working.

> [!IMPORTANT]
> **Status: Experimental.** I do not own a Steam Deck. The packet layout, side codes, and interface rules below come from public protocol sources, upstream SDL3 source code, and the Linux `hid-steam` driver behavior (facts only; no GPL code was copied). Byte layouts, gain levels, and pacing are locked by unit tests in [`tests/valve_tone.rs`](../../tests/valve_tone.rs). If you have a Steam Deck and want to help verify loudness, light rumble, or SteamOS permissions, please send a report using the [controller-test issue form](../../.github/ISSUE_TEMPLATE/controller-test.yml).

---

## 1. Two Actuators Behind the Trackpads

The Steam Deck (`28DE:1205`) houses two Linear Resonant Actuators (LRAs) mounted behind its left and right trackpads. Unlike the Steam Controller (2026, "Triton"), which exposes separate grip actuators driven by a mu-law PCM stream (`0x86` / `0x88`), the Deck has only these two actuators:

- Normal rumble (`0xEB` / `SDL_RumbleGamepad`) and feature report `0xEA` drive the **same two physical actuators**.
- Because they are exclusive, a host must run **one or the other**—never both simultaneously. Once SDL or direct HID accepts the first `0xEA` tone report, the host stops sending `SDL_RumbleGamepad`.

| | Steam Deck (`28DE:1205`) | Steam Controller 2026 (`28DE:1302` / `1303` / `1304`) |
|---|---|---|
| Primary haptics | Feature report `0xEA` (65 bytes: leading `0x00` + 64-byte `0xEA`) | Dual-band grip PCM (`0x86` / `0x88`), 8 kHz USB / 4 kHz dongle or Windows BT |
| Trackpad tone API | `RENHDRUM_VALVE_TONE_DECK` (replaces normal rumble) | `RENHDRUM_VALVE_TONE_TRACKPAD` (`0x83` 10 bytes, `0x82` stop 4 bytes, high band only) |
| Band handling | Stronger band per side (`1.25×` hysteresis) | Separate dual-band grips + high-band trackpads |
| Same-side gap | `30 ms` (`MIN_GAP_US`) | `40 ms` (`TRACKPAD_GAP_US`) |
| Side codes | `0` = left, `1` = right | `0` = left trackpad, `1` = right trackpad |
| Default option | `steam_pad_tones` (index `45`, default off) | Grip PCM separate; trackpads gated by `steam_pad_tones` |

For the 2026 Steam Controller and 2015 model details, see [Monograph 08: Steam Controller Haptics](08-steam-controller-haptics.md).

---

## 2. One Tone per Side: Feature Report `0xEA`

Each side can play only **one frequency at a time** (no dual-band mixing inside `0xEA`). In [`src/valve/tone.rs`](../../src/valve/tone.rs), `ValveTone::encode` produces a fixed **65-byte** buffer (`RENHDRUM_VALVE_TONE_MAX_SIZE`): a leading `0x00` report ID byte followed by a 64-byte `0xEA` feature report.

| Byte Offset | Value | Meaning |
|---|---|---|
| `0` | `0x00` | Leading report ID prefix expected by HIDAPI / SDL |
| `1` | `0xEA` | Steam Deck haptic command report ID |
| `2` | `13` | Payload length |
| `3` | `0` or `1` | Side: `0` = left trackpad, `1` = right trackpad |
| `4` | `3` or `0` | Mode: `3` = play tone, `0` = stop side |
| `5` | `0` | Reserved (zero) |
| `6` | `-23..=0` | Gain in dB (`i8` two's complement, never above `0 dB`) |
| `7..=8` | `u16` LE | Frequency in Hz (clamped to `100..=1000 Hz`) |
| `9..=10` | `u16` LE | Duration in ms (fixed `250 ms`) |
| `11..65` | `0` | Zero padding |

### 2.1 Side Code Discrepancy

RenHDrum uses **`0` = left, `1` = right**, matching InputPlumber, SteamHapticsSinger, and PyCab. This differs from an older comment in upstream SDL headers (`1` left, `2` right, `3` both).

### 2.2 Band Selection & Hysteresis

Because Switch HD Rumble carries two bands per side (`al`, `fl`, `ah`, `fh`) while `0xEA` plays only one frequency, RenHDrum selects the stronger band with a `1.25×` hysteresis threshold (`BAND_SWITCH = 1.25`):

- Currently on **low band**: switch to high when `ah >= al * 1.25`.
- Currently on **high band**: stay on high as long as `al < ah * 1.25`.

This stops rapid flipping when low and high bands hover near equal strength. Non-finite or non-positive frequencies fall back to defaults (`160 Hz` low, `320 Hz` high). All Deck frequencies are clamped to `[100, 1000] Hz` (`DECK_MIN_HZ = 100.0`) because the actuators are weak below `100 Hz`.

### 2.3 Verified Byte Examples

From `deck_tone_layout_and_stop` and `deck_tone_never_goes_below_100_hz` in [`tests/valve_tone.rs`](../../tests/valve_tone.rs):

- Right side, `(al = 0.1, fl = 80 Hz, ah = 0.5, fh = 300 Hz)`:
  `[0x00, 0xEA, 0x0D, 0x01, 0x03, 0x00, 0xFC, 0x2C, 0x01, 0xFA, 0x00, ...]` (`-4 dB`, `300 Hz`, `250 ms`).
- Left side, `fl = 45 Hz` (below floor): encoded frequency is `100 Hz`.
- Stop right side: `[0x00, 0xEA, 0x0D, 0x01, 0x00, ...]` (65 bytes total).

---

## 3. Lifting Light Rumble: The Experimental Gain Curve

An earlier linear mapping from the stronger band's amplitude directly to dB made light Switch rumble very quiet: `0.05` mapped to `-23 dB` and `0.10` mapped to `-20 dB`, with anything below `0.03` dropped to silence.

In RenHDrum 0.9.0, `ToneKind::Deck` combines both bands as an RMS magnitude and applies a `0.6` power curve (`DECK_GAIN_EXP = 0.6`):

$$\text{level} = \min\!\left(1,\ \sqrt{a_l^2 + a_h^2}\right)^{0.6}$$

$$\text{dB} = \operatorname{round}\!\left(\operatorname{clamp}\!\left(20 \log_{10}(\max(\text{level}, 10^{-3})),\ -23,\ 0\right)\right)$$

Steam Controller 2026 trackpads (`ToneKind::Trackpad`) are untouched and continue to use linear gain on the high band only.

### 3.1 Single-Band and Edge Checkpoints

Locked by `deck_gain_lifts_light_rumble` in [`tests/valve_tone.rs`](../../tests/valve_tone.rs) (identical for low-only or high-only inputs):

| Input Amplitude | Earlier Linear dB | New Deck dB (`^0.6`) |
|---|---|---|
| `< 0.03` (`0.029`, or `0.02 + 0.02`) | Silent | Silent (`peak < 0.03`) |
| `0.05` | `-23 dB` | **`-16 dB`** |
| `0.10` | `-20 dB` | **`-12 dB`** |
| `0.20` | `-14 dB` | **`-8 dB`** |
| `0.40` | `-8 dB` | **`-5 dB`** |
| `0.70` | `-3 dB` | **`-2 dB`** |
| `1.00` | `0 dB` | **`0 dB`** |

Mixed-band checks:
- `(al = 0.3, ah = 0.4, fh = 300 Hz)` → `-4 dB` at `300 Hz` (high band chosen).
- `(al = 1.0, ah = 1.0)` → capped at `0 dB`.

> [!NOTE]
> The `0.6` exponent is an experimental tuning choice to bring light rumble closer to levels used in community Deck haptics implementations. It has not been measured by ear or hand on a physical Steam Deck yet and may change once players report back.

---

## 4. Timing, Renewal, and Clean Shutdown

The core enforces all timing and safety limits so a buggy or stalled host cannot leave an actuator stuck vibrating:

- **Host poll rate:** call `renhdrum_valve_tone_build_report` every `5 ms` and loop until it returns `0` (at most one packet per call).
- **Same-side minimum gap:** `30 ms` (`MIN_GAP_US = 30_000`) between consecutive packets to the same actuator.
- **Peak hold:** samples pushed between sends keep their strongest peak (`peak.peak() > now.peak()`) so brief impacts inside a `30 ms` window are not lost.
- **Tone length and renewal:** every tone lasts `250 ms` (`TONE_MS = 250`). A held tone is renewed after `150 ms` (`REFRESH_US = 150_000`), or sooner (after the `30 ms` gap) if frequency shifts by `>= 3%` or gain shifts by `>= 2 dB`.
- **Idle timeout:** if no new sample arrives for `1 s` (`IDLE_US = 1_000_000`), the core emits exactly one stop packet (`out[4] = 0`). Verified by `a_held_tone_is_renewed_before_it_ends_and_stops_without_new_samples`.
- **Clean stop:** on option disable, detach, or shutdown, call `renhdrum_valve_tone_stop_report` for both sides (`false` and `true`) and send both 65-byte packets before closing the HID handle.

---

## 5. Send Order: SDL, Direct HID (`interface 2`), and Fallback

In the [`recomp-c` bridge](../../integrations/recomp-c/bridge/renhdrum_recomp_bridge.c), the first non-silent packet chooses the transport once per plug-in:

1. **Non-stand-in pad → try `SDL_SendJoystickEffect(joy, report, 65)` first.**
   - Accepted by SDL `preview-3.5.2` and newer.
   - Rejected by SDL `3.4.22` (and SDL `3.4.8` returns `SDL_Unsupported()` in `HIDAPI_DriverSteamDeck_SendJoystickEffect`).
   - If SDL accepts the packet, the bridge **never** enumerates HID.
2. **Steam Input virtual stand-in pad → skip SDL and go straight to direct HID.**
   - Identified when `SDL_GetGamepadSteamHandle != 0` on `28DE:1205`, or when `28DE:11FF` is the sole connected controller.
   - Stand-in pads for other controllers (such as DualSense) are left alone.
3. **Direct HID fallback → open only `interface 2`.**
   - Call `SDL_hid_enumerate(0x28DE, 0x1205)`, filter strictly to `interface_number == 2`, open with `SDL_hid_open_path`, and write the 65-byte `0xEA` buffer via `SDL_hid_send_feature_report`.
   - Always free the enumeration list.
   - Why `interface 2`: the Deck exposes five USB interfaces—`0` (mouse), `1` (keyboard), **`2` (gamepad with feature reports)**, and `3` / `4` (internal). Opening any other interface either fails or hits the wrong endpoint.
4. **Fallback to `SDL_RumbleGamepad`.**
   - Triggered if opening `interface 2` fails or is permission-denied, if the first HID report fails, or after **`20` consecutive write failures** (`RH_DECK_FAILS_MAX`).
   - Logs one line containing `steam deck`, closes HID if open, and returns the device to normal rumble.

### 5.1 Locking and Thread Safety

In `renhdrum_recomp_bridge.c`, tone state and HID I/O use two separate locks (`rh_deck_lock` and `rh_deck_hid_lock`) that are **never nested**, paired with an atomic generation counter (`rh_deck_gen`). All HID enumeration, opening, writing, and closing happen on the worker thread so a detach or shutdown closes the handle exactly once and never writes after close.

---

## 6. The Linux `hidraw` Guard

On Linux, opening the `hidraw` node of `interface 2` signals the kernel `hid-steam` driver that a client is active (`client_opened`). In response, `hid-steam` hides its virtual `/dev/input` gamepad for as long as that handle remains open.

- **When Steam is running:** Steam already holds `interface 2`, so opening a shared handle does not remove an active gamepad.
- **When Steam is not running:** if a game reads controller buttons from `/dev/input`, opening `interface 2` makes the game **lose button input**.

To prevent that failure, `rh_deck_hid_is_allowed` in the `recomp-c` bridge enforces a strict Linux rule:

- A **non-stand-in** pad may open HID only when `SDL_GetJoystickPath` begins with `/dev/hidraw`. If the path is `/dev/input/...` or missing, keep using `SDL_RumbleGamepad`.
- A **Steam Input stand-in** pad may open `interface 2` because Steam already owns it.
- Windows has no equivalent restriction.

Everything in this backend is gated behind option row `steam_pad_tones` (index `45` in `renhdrum_options`, default **off**). Turning it off sends stop reports for both sides and hands the actuators back to `SDL_RumbleGamepad`.

---

## 7. Experimental Status & What Needs Testing

I have verified the bytes, gain curve, pacing, lock discipline, and Linux guard logic with unit tests and mock-device tests; hardware verification on a physical Steam Deck is still pending. Areas that need real-hardware checks:

- Actual loudness and tactile feel of the `0.6` gain curve on light and strong rumble.
- Whether direct `hidraw` access to `interface 2` succeeds out of the box on stock SteamOS (Desktop Mode and Gaming Mode) while Steam is running.
- `SDL_SendJoystickEffect` acceptance of 65-byte `0xEA` reports on a real Deck with SDL `preview-3.5.2+`.
- Real-world renewal seams, latency, and stop-report behavior on the physical LRAs.

If you test this on a Steam Deck, please open an issue using the [controller-test issue form](../../.github/ISSUE_TEMPLATE/controller-test.yml) and include your SteamOS version, mode (Desktop or Gaming), SDL version, whether Steam / Steam Input was running, any log line containing `steam deck`, and how light and strong rumble felt.

---

## Sources

- RenHDrum implementation: [`src/valve/tone.rs`](../../src/valve/tone.rs), [`tests/valve_tone.rs`](../../tests/valve_tone.rs), [`include/renhdrum.h`](../../include/renhdrum.h), [`integrations/recomp-c/bridge/renhdrum_recomp_bridge.c`](../../integrations/recomp-c/bridge/renhdrum_recomp_bridge.c).
- RenHDrum guides: [Steam Deck integration guide](../integration/steam-deck.md), [SDL3 host guide](../integration/sdl3-host.md), [Linux & macOS guide](../integration/linux-macos.md), [Monograph 08: Steam Controller Haptics](08-steam-controller-haptics.md).
- Upstream SDL 3.4.8: [`SDL_hidapi_steamdeck.c`](https://github.com/libsdl-org/SDL/blob/release-3.4.8/src/joystick/hidapi/SDL_hidapi_steamdeck.c) and [`steam/controller_constants.h`](https://github.com/libsdl-org/SDL/blob/release-3.4.8/src/joystick/hidapi/steam/controller_constants.h#L51) (zlib license).
- Public protocol references for `0xEA` side codes (`0` = left, `1` = right): **InputPlumber**, **SteamHapticsSinger**, and **PyCab**.
- Linux kernel `hid-steam` interface classification (`interface 2`, `client_opened` hiding `/dev/input`): public facts only; no GPL code was copied.
