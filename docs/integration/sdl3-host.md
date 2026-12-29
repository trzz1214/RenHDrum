# Integrating RenHDrum with a C++ / SDL3 Host

This guide explains how to integrate `renhdrum.dll` (`librenhdrum.so` on Linux, `librenhdrum.dylib` on macOS, Tier 2) into a C / C++ emulator or game engine using SDL3 (`libsdl-org/SDL`).

> [!NOTE]
> **Supported controllers** ([full table](../../README.md#supported-controllers)):
> - **✅ Supported:** DualSense / DualSense Edge · Switch Pro Controller · Xbox One / Xbox Series
> - **🧪 Experimental** (feedback welcome via the [controller test form](https://github.com/trzz1214/RenHDrum/issues/new?template=controller-test.yml)): DualShock 4 · Joy-Con (single, Bluetooth) · Switch 2 Pro Controller (USB, Bluetooth\*) · Joy-Con 2 (Bluetooth\*) · Xbox 360 / XInput two-motor pads · Steam Controller (2026) · Steam Deck · Flydigi Apex 5 series
>
> \* The host opens the Bluetooth connection; RenHDrum builds the packets.

> [!WARNING]
> **15 ms rate filter: bypass it only for pads RenHDrum drives**
> In Eden, yuzu, and PokeDinner derivatives, the host rate-limiting block (`src/hid_core/frontend/emulated_controller.cpp`) swallows micro-timed HD Rumble sub-packets before they reach RenHDrum. I do not ask users to turn on `Accurate Vibration`. The host skips that filter conditionally, only for a pad that RenHDrum is currently driving; other pads keep the normal filter. The user changes no setting.

Before shipping, go through the [integration checklist](recomp-games.md#integration-checklist).

---

## 1. Separation of Concerns: Algorithm vs. Transport

High-fidelity HD Rumble requires two cooperating layers:
1. **RenHDrum Core Engine (`renhdrum.dll` / `librenhdrum.so` / `librenhdrum.dylib`)**: Computes 5 ms multi-sample envelopes, frequency switching, crisp note transients, and token-bucket pacing. It operates in pure memory and outputs standard 10-byte Subcommand `0x10` packets.
2. **Patched SDL3 Transport (`SDL3.dll` / `libSDL3.so` / `libSDL3.dylib`)**: Dispatches raw packets to controller hardware without blocking the host thread or colliding with incoming HID input reports.

```
+-------------------------------------------------------------+
|                      Host Application                       |
|   (Emulation core pushes rumble samples at 60-120+ Hz)      |
+------------------------------+------------------------------+
                               |
                               v
                     +-------------------+
                     |  RenHDrum Engine  |
                     |  (renhdrum.dll)   |
                     +---------+---------+
                               |
               Emits 10-byte   | Subcommand 0x10
                               v
                     +-------------------+
                     | Patched SDL3 Core |
                     |    (SDL3.dll)     |
                     +---------+---------+
                               |
          +--------------------+--------------------+
          |                                         |
          v USB (15 ms)                             v Bluetooth (Token Bucket)
+-----------------------+                 +-----------------------+
|  Idle-Gated No-Queue  |                 |   Write-After-Input   |
|   Non-blocking HID    |                 |   Non-colliding link  |
+-----------------------+                 +-----------------------+
```

---

## 2. Upstream SDL3 Patches

Upstream SDL3 (`libsdl-org/SDL`, `release-3.4.22` for all three patches; `0001` also applies to `3.4.8`–`3.4.20`, while `0003` is reported incompatible from `3.5.2` onward, unverified locally) uses patches located in `integrations/sdl3/sdl3-patches/`:

| Patch | Key Changes | Purpose |
|---|---|---|
| `0001-hdrumble.patch` | Extends BT refresh to 150 ms (`HD_RUMBLE_BT_REFRESH_MS`); adds `HDRumble_IsNeutral` and `HDRumble_IsClickPacket` so SDL does not keep refreshing neutral or click packets. | Eliminates Bluetooth 50 ms packet flooding and preserves one-shot click packets. |
| `0002-hdrumble-idle-write.patch` | Tracks atomic `rumble_busy`; adds `HDSync_MergeSide` peak merging, Write-After-Input, idle-gated USB & BT 5 ms writes, and exports `SDL_HDRumbleSetNoQueue`, `SDL_HDRumbleSetNoQueueBluetooth`, and `SDL_HDRumbleSetBluetoothAfterInput`. | Prevents HID write queue blocking on USB, synchronizes BT writes after input reports, and unlocks idle-gated 5 ms framing over Bluetooth. |
| `0003-switch2-raw-hd-rumble.patch` | Accepts 64-byte raw report `0x02` in `SendJoystickEffect` for Switch 2 Pro (`057E:2069`, USB only); dispatches directly via `SDL_HIDAPI_SendRumble` bypassing `RUMBLE_INTERVAL` (12 ms) and `RUMBLE_MAX`, syncs `rumble_seq`, and suppresses legacy rumble for 100 ms; Joy-Con 2, GameCube NSO, and Switch 1 are untouched. | **Experimental** Switch 2 Pro HD Rumble 2 pass-through (requires `SDL_HIDAPI_LIBUSB=ON`; zlib license like SDL). |

### C Function Signatures in Patched SDL3

```c
#ifdef __cplusplus
extern "C" {
#endif

/* Enables non-blocking, idle-gated rumble writes over USB (gap_ms: 5..100, pause_ms: 1..10).
   Returns: 1 on success, 0 if rejected, -1 if joystick is not a supported Switch HIDAPI device. */
int SDL_HDRumbleSetNoQueue(SDL_Joystick *joystick, int enable, int gap_ms, int pause_ms);

/* Enables non-blocking, idle-gated 5 ms multi-sample framing over Bluetooth (gap_ms: 5..100).
   Returns: 1 on success, 0 if rejected, -1 if joystick is not a supported Switch HIDAPI device. */
int SDL_HDRumbleSetNoQueueBluetooth(SDL_Joystick *joystick, int enable, int gap_ms);

/* Enables Write-After-Input synchronization over Bluetooth.
   Returns: 1 on success, 0 if rejected, -1 if joystick is not a supported Switch HIDAPI device. */
int SDL_HDRumbleSetBluetoothAfterInput(SDL_Joystick *joystick, int enable);

#ifdef __cplusplus
}
#endif
```

> [!IMPORTANT]
> **Priority Rule on Bluetooth**: `SDL_HDRumbleSetNoQueueBluetooth` (Idle-Gated 5 ms Framing) and `SDL_HDRumbleSetBluetoothAfterInput` (Write-After-Input) must **never** be enabled simultaneously on the same controller. Idle-gated 5 ms framing takes precedence; if it fails or is disabled, Write-After-Input should be used.

---

## 3. Seven-Step Integration Lifecycle

### Step 1: Initialize Engine on Controller Connect
Right after loading the library, run `RENHDRUM_CHECK_ABI()` (and keep `RENHDRUM_ABI_COMPATIBLE(renhdrum_version())`) before creating any engine handle. When a Nintendo Switch controller (`0x057E:0x2009` Pro Controller, `0x057E:0x2006` Joy-Con L, or `0x057E:0x2007` Joy-Con R) is opened:
```cpp
bool is_bluetooth = (SDL_GetJoystickConnectionState(joystick) == SDL_JOYSTICK_CONNECTION_WIRELESS);
bool is_pro = (SDL_GetJoystickProduct(joystick) == 0x2009);

RenHdcEngine* engine = renhdrum_engine_create(is_bluetooth, is_pro);
```

### Step 2: Resolve and Synchronize Settings with SDL Transport
Query desired settings and negotiate capabilities with SDL:
```cpp
RenHdcSettings settings;
renhdrum_settings_default(&settings);

// Configure transport flags in patched SDL3
if (is_bluetooth) {
    if (settings.bt_fast) {
        if (SDL_HDRumbleSetNoQueueBluetooth(joystick, 1, 10) != 1) {
            settings.bt_fast = false; // Transport rejected: clear flag in engine
        }
    }
    if (!settings.bt_fast && settings.bt_after_input) {
        if (SDL_HDRumbleSetBluetoothAfterInput(joystick, 1) != 1) {
            settings.bt_after_input = false;
        }
    }
} else {
    if (settings.usb_no_queue) {
        if (SDL_HDRumbleSetNoQueue(joystick, 1, 10, settings.usb_pause_ms) != 1) {
            settings.usb_no_queue = false;
        }
    }
}

// Apply validated settings back to the engine
renhdrum_engine_apply_settings(engine, &settings);
```

### Step 3: Push Vibration Samples
When the emulator core generates rumble data:
- If both left and right samples are available simultaneously:
  ```cpp
  renhdrum_engine_push_sample(engine, now_us,
      left_al, left_fl, left_ah, left_fh,
      right_al, right_fl, right_ah, right_fh);
  ```
- If the frontend dispatches channels independently, use the atomic stereo latch:
  ```cpp
  renhdrum_engine_push_half_sample(engine, now_us, false /* left */, al, fl, ah, fh);
  renhdrum_engine_push_half_sample(engine, now_us, true  /* right */, al, fl, ah, fh);
  ```

#### Switch 2 Mode Routing
When dispatching Switch 2 guest IPC command 214 (`SendNx2VibrationValues`), notify RenHDrum by calling:
```cpp
renhdrum_set_nx2_mode(2);
```
RenHDrum automatically applies per-controller Switch 2 Mode 2 translation: the fixed Mode 2 law for DualSense (`a <= 0.001 -> 0`, else `min(1, 3.5 * a^0.75)`, no EQ), the Pro curve `PRO_DEFAULT` (`T = 0.004`) with a 25 ms 1.2x low-frequency onset boost for Pro Controller 1, and `PRO_DEFAULT` (`T = 0.004`, no 1.2x boost) followed by the four-motor converter for Xbox One S. For classic Switch 1 vibration commands, call `renhdrum_set_nx2_mode(0)` to keep amplitudes 100% bit-exact and untouched.

### Step 4: Tick the Engine at 1 ms Intervals
In a high-resolution timer worker (e.g., using `timeBeginPeriod(1)` on Windows):
```cpp
uint8_t packet10[10];
bool should_send = false;

{
    std::lock_guard<std::mutex> lock(engine_mutex);
    if (engine && renhdrum_engine_tick(engine, now_us, packet10) == 1) {
        should_send = true;
    }
}

// Send effect OUTSIDE the engine mutex to avoid deadlock with driver callbacks
if (should_send) {
    SDL_SendJoystickEffect(joystick, packet10, 10);
}
```

### Step 5: Lock Ordering Rules
Always release the engine lock before calling `SDL_SendJoystickEffect`. If the host maintains an overall controller lock, acquire the controller lock first, then the engine lock.

### Step 6: Graceful Disconnect & Destruction
When closing the controller:
```cpp
const uint8_t stop_packet[10] = { 0x10, 0, 0x00, 0x01, 0x40, 0x40, 0x00, 0x01, 0x40, 0x40 };

{
    std::lock_guard<std::mutex> lock(engine_mutex);
    if (engine) {
        // Send neutral stop packet before closing
        SDL_SendJoystickEffect(joystick, stop_packet, 10);
        renhdrum_engine_destroy(engine);
        engine = nullptr;
    }
}

SDL_CloseJoystick(joystick);
```

### Attach and detach when settings change
When the player turns a family off (for example **Standard** for DualSense, or HD Rumble off for Xbox), I detach only the HD rumble part and keep tracking the controller, so the settings card and Status line stay. Likewise, when the host's own vibration layer falls back to standard rumble, it must **release** the controller (dropping only the HD rumble engine) rather than **untracking** it; only untrack and forget a pad when it physically disconnects or at shutdown. When the family is turned back on, I re-attach right away in the settings-change handler, not only when a controller is plugged in. I don't use an old "controller already claimed" flag to decide whether to re-attach: it survives a detach and blocks the re-attach. I check whether the engine is active and guard against attaching twice. Longshot `bb42c3ab9` is the worked example (`rh_release()`, `pad_sdl.c` `vib_leave()`, `rh_detect_active()`, `rh_apply_settings_live()`).

### Step 7: Fallback Path for Other Controllers
Retain standard rumble mechanisms (e.g. `SDL_RumbleJoystick`) for unsupported or unclaimed controllers (generic DirectInput/XInput pads, paired Joy-Cons `057E:2008`, GameCube `057E:2073`, or whenever RenHDrum is turned off or falls back). Supported families (**Supported:** DualSense / DualSense Edge, Switch Pro, Xbox One / Series; **Experimental:** DualShock 4, single Joy-Con, Switch 2 Pro, Joy-Con 2, Xbox 360 / XInput two-motor pads, Steam Controller 2026, Steam Deck, Flydigi Apex 5) are handled directly by RenHDrum when claimed.

### Steam Deck Trackpad Tones (`28DE:1205`, experimental)
Steam Deck trackpad tones ([full guide](steam-deck.md); `RENHDRUM_VALVE_TONE_DECK`, gated by `steam_pad_tones`, default off — experimental, [feedback welcome](https://github.com/trzz1214/RenHDrum/issues/new?template=controller-test.yml)) drive the same two actuators as `SDL_RumbleGamepad`, so run one or the other. Once SDL or direct HID takes the first packet, stop the normal rumble; go back to it when the option is turned off or packets keep failing:

- `renhdrum_valve_tone_build_report` produces a 65-byte buffer (`0x00` + 64-byte feature report `0xEA`).
- **Send order**: try `SDL_SendJoystickEffect(joystick, report, 65)` first (accepted from `preview-3.5.2` onward; SDL `3.4.22` rejects it). If SDL refuses, or when Steam is running and exposes a Steam Input virtual pad (`SDL_GetGamepadSteamHandle != 0` on `28DE:1205`, or `28DE:11FF` as the sole connected pad — skip SDL for stand-in pads), fall back to SDL3 HID: call `SDL_hid_enumerate(0x28DE, 0x1205)`, open only `interface 2`, and send the 65-byte `0xEA` buffer with `SDL_hid_send_feature_report`.
- **Linux guard**: opening `hidraw` on `interface 2` causes the kernel `hid-steam` driver to remove its `/dev/input` gamepad while the handle is open. On Linux, only open HID for a non-stand-in pad when `SDL_GetJoystickPath` starts with `/dev/hidraw`; if the path is `/dev/input/...` or absent, keep using `SDL_RumbleGamepad`. Steam Input stand-in pads may open `interface 2` because Steam already holds it.
- If opening `interface 2` fails (for example permission denied), the first report fails, or 20 packets in a row fail, close the HID handle and keep using `SDL_RumbleGamepad`. On disconnect or shutdown, send stop reports for both sides before closing HID.

---

## 4. Settings Resolution

`renhdrum_settings_resolve` reads local flag files adjacent to the host binary and queries IPC shared memory managed by `Brontide-App`. That is intended for Brontide only.

Any other host should call `renhdrum_settings_resolve_pure(&config, &settings)`: it reads neither IPC nor flag files, and uses only the `RenHdcConfig` you pass.

---

## 5. Static Recompilation Hosts & Pro Controller Fixes

For native C static recompilation runtimes and game ports using safe full-path loading (`LoadLibraryExW` beside the executable on Windows — never bare `SDL_LoadObject("renhdrum.dll")`) and `RENHDRUM_ABI_COMPATIBLE`, see the dedicated [Static Recompilation Games Guide](recomp-games.md). It documents:
- Dynamic runtime loading patterns without compile-time linkage.
- A 1 ms tick thread with a 250 ms silence watchdog preventing hanging rumble during game pauses.
- Standalone hardware reliability fixes for the Switch Pro Controller:
  - **Right Stick Upward Drift**: Clamping center offsets where `|offset| > 0.5f` to `0.0f`.
  - **Stuck Axes After Exit**: Clean `SDL_CloseGamepad` invocation and `ClearUSB` dispatch preventing controllers from remaining trapped in extended reporting mode.
