# Steam Deck Integration (experimental)

How to drive experimental Steam Deck (`28DE:1205`) trackpad tones with RenHDrum. This is experimental: if you have a Steam Deck, please [send feedback](#9-reporting-results) (or use the [controller test form](https://github.com/trzz1214/RenHDrum/issues/new?template=controller-test.yml)). There is no separate Steam Deck build yet; this guide is for hosts integrating the core library directly or through the [`recomp-c` bridge](../../integrations/recomp-c/README.md).

In `0.9.0`, `renhdrum_device_classify` classifies `28DE:1205` as `RENHDRUM_FAMILY_STEAM` with `RENHDRUM_DEVICE_EXPERIMENTAL` and `steam_grip_format == 0` (no grips, so keep normal rumble unless `steam_pad_tones` is enabled). See the [supported controllers table](../../README.md#supported-controllers).

## 1. Steam Deck vs. Steam Controller (2026)

| | Steam Deck | Steam Controller (2026, "Triton") |
|---|---|---|
| USB / wireless IDs | `28DE:1205` | `28DE:1302` (USB), `28DE:1303` (Bluetooth LE), `28DE:1304` (dongle) |
| Primary haptics | Feature report `0xEA` (65 bytes: leading `0x00` + 64-byte `0xEA`), one tone per side | Dual-band grip PCM audio (`0x86` / `0x88`): 8 kHz USB, 4 kHz dongle / Windows Bluetooth |
| Trackpad tone API | `RENHDRUM_VALVE_TONE_DECK` (replaces normal rumble) | `RENHDRUM_VALVE_TONE_TRACKPAD` (`0x83` 10 bytes, `0x82` stop 4 bytes, high band only, 80–1000 Hz avoiding 160–170, 260–270, 500–540 Hz) |
| Band selection | Stronger band per side (switches only when the other band is `1.25×` stronger) | Separate grip PCM + high-band trackpads |
| Side codes | `0` = left, `1` = right (differs from SDL's older comment `1` left, `2` right, `3` both) | `0` = left trackpad, `1` = right trackpad |
| Normal rumble | Replaced (`0xEB` / `SDL_RumbleGamepad` drives the same two actuators) | Unchanged on grips; trackpad tones run on the same HID handle as `0x88` (USB / Bluetooth only, not `28DE:1304`) |

Steam Deck tones map the stronger band's level with `min(1, sqrt(al² + ah²))^0.6` (silent below `0.03`, capped from `-23` to `0` dB, never below 100 Hz) to lift light rumble. This curve is experimental and may be adjusted after player feedback. The `0` / `1` side codes match InputPlumber, SteamHapticsSinger, and PyCab.

## 2. Send path

```mermaid
flowchart TD
    A["steam_pad_tones on?"] -->|no| R["Keep SDL_RumbleGamepad"]
    A -->|yes| B{"Steam Input stand-in pad?<br/>(steam handle != 0 on 28DE:1205,<br/>or sole 28DE:11FF)"}
    B -->|no| C["Try SDL_SendJoystickEffect(joy, report, 65)"]
    C -->|accepted| D["Use SDL (do not enumerate HID)"]
    C -->|refused| E{"Linux?"}
    B -->|yes| F["Skip SDL; enumerate HID"]
    E -->|yes| G{"SDL_GetJoystickPath starts with /dev/hidraw?"}
    G -->|no| R
    G -->|yes| F
    E -->|no| F
    F --> H["SDL_hid_enumerate(0x28DE, 0x1205)<br/>open only interface 2 with SDL_hid_open_path"]
    H -->|opened| I["SDL_hid_send_feature_report (65-byte 0xEA)"]
    H -->|denied or missing| R
    I -->|first report fails or 20 fails in a row| J["Log once, close HID"]
    J --> R
```

`SDL_SendJoystickEffect` accepts the 65-byte `0xEA` report from SDL `preview-3.5.2` onward; SDL `3.4.22` rejects it.

## 3. Enabling `steam_pad_tones`

Trackpad tones are gated by option row `steam_pad_tones` (index 45 in `renhdrum_options`, default **off**). In the `recomp-c` bridge it is stored in `renhdrum.ini` beside the executable.

Turning `steam_pad_tones` off stops both actuators and returns the pad to `SDL_RumbleGamepad`.

## 4. Steam Input and the Linux guard

When Steam is running, a game may see a Steam Input virtual stand-in pad instead of the raw device:

- `SDL_GetGamepadSteamHandle != 0` on `28DE:1205`, or
- `28DE:11FF` when it is the sole connected controller.

Stand-in pads skip `SDL_SendJoystickEffect` and go straight to `SDL_hid_enumerate(0x28DE, 0x1205)`, opening only `interface 2`.

**Linux guard:** opening `hidraw` on `interface 2` makes the kernel `hid-steam` driver treat a client as active and hide its virtual `/dev/input` gamepad. Without Steam running, a game reading `/dev/input` would lose button input. Therefore, on Linux:

- A **non-stand-in** pad only opens HID when `SDL_GetJoystickPath` starts with `/dev/hidraw`. If the path is `/dev/input/...` or absent, keep using `SDL_RumbleGamepad`.
- A **Steam Input stand-in** pad may open `interface 2`, because Steam already holds it.

Windows has no such restriction.

## 5. Minimal C usage

```c
RenHdcValveTone *tone = renhdrum_valve_tone_create(RENHDRUM_VALVE_TONE_DECK);

/* Push left (is_right = false) or right (true) HD Rumble samples: */
renhdrum_valve_tone_push_half_sample(tone, now_us, is_right, al, fl, ah, fh);

/* Call every 5 ms and drain every due packet (one packet per call): */
uint8_t report[RENHDRUM_VALVE_TONE_MAX_SIZE];
int32_t n;
while ((n = renhdrum_valve_tone_build_report(tone, now_us, report)) > 0) {
    /* Send exactly n bytes (65 for Deck), never padded:
       SDL_SendJoystickEffect or SDL_hid_send_feature_report on interface 2. */
}

/* On disable, detach, or shutdown, stop both sides before closing HID: */
if (renhdrum_valve_tone_stop_report(tone, false, report) > 0) send_report(report, 65);
if (renhdrum_valve_tone_stop_report(tone, true,  report) > 0) send_report(report, 65);
renhdrum_valve_tone_destroy(tone);
```

See [`include/renhdrum.h`](../../include/renhdrum.h) for exact signatures.

## 6. What the host must do

The [`recomp-c` bridge](../../integrations/recomp-c/README.md) already implements all items below.

| Requirement | Rule |
|---|---|
| Exclusive actuators | Stop `SDL_RumbleGamepad` once SDL or direct HID accepts the first tone packet; resume it on disable or fallback. |
| Polling rate | Call `renhdrum_valve_tone_build_report` every 5 ms and repeat until it returns `0`. |
| Packet spacing | At least 30 ms between packets on the same side (enforced by the core). |
| Tone length | 250 ms per tone, renewed after 150 ms, never above 0 dB. |
| Packet size | Send exactly the returned byte count (`65` bytes for Deck: leading `0x00` + 64-byte `0xEA`), never padded. |
| Clean stop | On disable, detach, or shutdown, send `renhdrum_valve_tone_stop_report` for both sides (`false` and `true`) before closing HID and destroying the handle. |
| Failure fallback | If opening `interface 2` is denied or missing, the first HID report fails, or 20 packets in a row fail, log once, close HID if open, and keep using `SDL_RumbleGamepad`. |

## 7. Packaging on Linux

Download `librenhdrum-linux-x64.so` (Tier 2: Ubuntu 22.04 / glibc 2.35+, built and unit-tested in CI, not tested on physical hardware by me) and `SHA256SUMS.txt` from [GitHub Releases](https://github.com/trzz1214/RenHDrum/releases):

```bash
sha256sum -c SHA256SUMS.txt --ignore-missing
mv librenhdrum-linux-x64.so librenhdrum.so
```

Place `librenhdrum.so` beside your executable. When using the `recomp-c` bridge, SDL must be loaded as a shared library (`libSDL3.so.0` or `libSDL2-2.0.so.0`), and `renhdrum.ini` lives in the same folder. See the [Linux & macOS guide](linux-macos.md) for manifest verification and general Linux setup.

## 8. Experimental items awaiting hardware feedback

- **Real hardware:** Steam Deck tones have not yet been tried on a physical Steam Deck. Loudness, feel, and the `0.6` exponent lifting light rumble are unverified.
- **SteamOS permissions and Steam coexistence:** whether direct `hidraw` access to `interface 2` succeeds on stock SteamOS while Steam is running (or needs extra permissions).
- **SDL `preview-3.5.2+` path:** `SDL_SendJoystickEffect` acceptance of 65-byte `0xEA` reports on a real Steam Deck.
- **Timing and shutdown:** real-world tone renewal, latency, and stop-report behavior on the physical actuators.

## 9. Reporting results

If you try this on a Steam Deck, open an issue at <https://github.com/trzz1214/RenHDrum/issues> with:

1. **SteamOS version** (and Desktop Mode or Gaming Mode).
2. **SDL version** (for example `3.4.22` vs. `preview-3.5.2` or newer).
3. **Steam state** (whether Steam was running and whether Steam Input was enabled).
4. **Log line** containing `steam deck` (if any).
5. **How rumble felt:** light rumble and strong rumble (silent, too quiet, clear, or distorted).
