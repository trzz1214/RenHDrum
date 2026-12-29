# Monograph 06: SDL3 vs. SDL2 HIDAPI Rumble Thread Architecture

This monograph compares the HIDAPI background rumble thread architecture between **SDL 2.30** and **SDL 3** (`libsdl-org/SDL` target tag [`release-3.4.8`](https://github.com/libsdl-org/SDL/tree/release-3.4.8), commit `d9d5536704d585616d4db3c8ba3c4ff6fc2757e1`). It provides code analysis and direct source links explaining why unpatched SDL3 degrades high-frequency HD Rumble.

---

## 1. Upstream Source Code References (SDL 3.4.8)

The following analysis references specific locations in the official `libsdl-org/SDL` repository at tag `release-3.4.8`:

1. **Mandatory 10 ms Sleep in Rumble Worker**:  
   See [`src/joystick/hidapi/SDL_hidapi_rumble.c#L87-L97`](https://github.com/libsdl-org/SDL/blob/release-3.4.8/src/joystick/hidapi/SDL_hidapi_rumble.c#L87-L97).  
   After dequeuing and writing a rumble packet, the worker thread unconditionally calls `SDL_Delay(10)`. In a 15 ms frame cycle, sleeping for 10 ms leaves a narrow, jitter-prone 5 ms window for HID transaction completion before the next tick.

2. **Input Report Starvation while Rumble Is Pending**:  
   See [`src/joystick/hidapi/SDL_hidapi_switch.c#L357-L366`](https://github.com/libsdl-org/SDL/blob/release-3.4.8/src/joystick/hidapi/SDL_hidapi_switch.c#L357-L366).  
   When `SDL_GetAtomicInt(&ctx->device->rumble_pending) > 0`, the driver deliberately skips calling `ReadInput()`. On Bluetooth half-duplex links where output writes can take 15-40 ms, incoming motion and button reports are dropped, introducing acute input lag.

3. **Queue Locking & Need for Atomic Idle Tracking**:  
   See [`src/joystick/hidapi/SDL_hidapi_rumble.c#L181-L199`](https://github.com/libsdl-org/SDL/blob/release-3.4.8/src/joystick/hidapi/SDL_hidapi_rumble.c#L181-L199).  
   In `SDL_HIDAPI_GetPendingRumbleLocked`, the queue is inspected under a lock, but external threads have no mechanism to determine if the hardware pipe is currently executing an I/O transaction. The patch introduces `rumble_busy` and `SDL_HIDAPI_RumbleIsIdle()` to provide atomic, non-blocking hardware state visibility.

4. **Missing Peak Merging for Subcommand 0x10**:  
   See [`src/joystick/hidapi/SDL_hidapi_switch.c#L1719-L1748`](https://github.com/libsdl-org/SDL/blob/release-3.4.8/src/joystick/hidapi/SDL_hidapi_switch.c#L1719-L1748) and [`src/joystick/hidapi/SDL_hidapi_rumble.c#L266-L273`](https://github.com/libsdl-org/SDL/blob/release-3.4.8/src/joystick/hidapi/SDL_hidapi_rumble.c#L266-L273).  
   Upstream SDL replaces pending simple rumble packets with the newest value, but treats Subcommand `0x10` as an opaque generic command, enqueueing every packet sequentially or dropping without energy inspection. The patch adds `HDSync_MergeSide` to retain peak tactile energy when skipping congested writes.

5. **Update Device Loop & Periodic Resend**:  
   See [`src/joystick/hidapi/SDL_hidapi_switch.c#L2763-L2832`](https://github.com/libsdl-org/SDL/blob/release-3.4.8/src/joystick/hidapi/SDL_hidapi_switch.c#L2763-L2832).  
   In `HIDAPI_DriverSwitch_UpdateDevice`, the driver executes input polling and triggers automatic retransmission of the active rumble state every 50 ms. On Bluetooth, this hardcoded 50 ms retransmission collides with half-duplex input packets.

---

## 2. Comparative Architecture: SDL 2.30 vs. SDL 3.4.8

| Architectural Characteristic | Upstream SDL 2.30 | Upstream SDL 3.4.8 | RenHDrum Patched SDL 3.4.8 |
|---|---|---|---|
| **Rumble Worker Sleep** | `SDL_Delay(10)` | `SDL_Delay(10)` | Bypassed when idle-gated no-queue is active. |
| **Bluetooth Refresh Rate** | Hardcoded 50 ms | Hardcoded 50 ms | Extended to 150 ms (`HD_RUMBLE_BT_REFRESH_MS`). |
| **Input Read During Rumble** | Blocked on pending | Blocked on pending | Interleaved via Write-After-Input gating. |
| **Subcommand 0x10 Queueing** | Unbounded FIFO queue | Unbounded FIFO queue | Non-blocking idle gating with `HDSync_MergeSide`. |
| **Public Pacing Control** | None | None | 3 C APIs (`SDL_HDRumbleSet*`). |

---

## 3. The Need for Upstream Patches

In SDL2, deep-forked emulators bypassed these limitations by modifying internal driver loops directly. In SDL3, modular design isolates controller drivers behind clean internal interfaces. 

By applying the three minimal patches (`0001`, `0002`, and experimental `0003-switch2-raw-hd-rumble.patch`) in `integrations/sdl3/sdl3-patches/`, host applications can retain standard dynamic linking to `SDL3.dll` (`libSDL3.so` / `libSDL3.dylib`) while unlocking the full, low-latency micro-timing capabilities of the RenHDrum engine.

### SDL Version Applicability

- **`0001-hdrumble.patch`**: Applies to `release-3.4.8` through `release-3.4.22`.
- **`0002-hdrumble-idle-write.patch`**: Updated for `release-3.4.22`, where upstream SDL removed `SDL_HIDAPI_Device::dev_lock` and the rumble thread writes directly to `device->dev` without a per-device mutex. `0002` never calls `SDL_hid_write` directly: all idle-gated and write-after-input transmissions still enqueue through `WriteRumble` / `WriteOutput` onto the single `SDL_HIDAPI_RumbleThread` while `SDL_LockJoysticks()` is held and only after `rumble_pending == 0 && rumble_busy == 0`, while `hd_pause_ms` is read atomically before `rumble_pending` is decremented. For `3.4.8`–`3.4.20`, use the earlier patch revision from git history.
- **`0003-switch2-raw-hd-rumble.patch`**: **Experimental** (Switch 2 Pro Controller `057E:2069` USB only, requires `SDL_HIDAPI_LIBUSB=ON`; Joy-Con 2 and GameCube NSO return `SDL_Unsupported()`). In `0.9.0`, `0003` validates VID/PID and dispatches raw 64-byte `0x02` reports directly via `SDL_HIDAPI_SendRumble` (replacing any queued `0x02` packet with the newest so stop packets are not stalled waiting for input reports), syncs SDL's `rumble_seq` counter, and suppresses legacy `RumbleJoystick` overwrites for 100 ms. Checked only on `release-3.4.22` (for `3.4.8`–`3.4.20`, use the earlier revision from git history); reported not to apply from `3.5.2` onward (not verified locally without the 3.5.2 source tree). See [Monograph 12](12-switch-2-pro-and-joy-con-2-packets.md) for the packet layout.

### Changes & Dropped Approaches

- **Per-device `dev_lock` assumption in `0002`:** dropped when updating for `release-3.4.22` after upstream SDL removed `SDL_HIDAPI_Device::dev_lock`.
- **Input-report-gated dispatch in `0003`:** replaced in `0.9.0` with direct `SDL_HIDAPI_SendRumble` dispatch because waiting on input reports could delay or drop silent stop packets.
- **Windows Xbox trigger-motor backend note (`3.4.x` vs `3.5.2`):** On SDL `3.4.8` and `3.4.18`, default XInput hides Xbox One/Series trigger motors, so the `recomp-c` bridge sets `SDL_JOYSTICK_RAWINPUT=1` via `rh_sdl_hints()` before `SDL_Init()` (unfocused windows silently lose trigger rumble on `3.4.8`). On SDL `3.5.2`, upstream GameInput v4 exposes all four motors by default even when unfocused. Measurements are detailed in [Monograph 10](10-xbox-one-rumble.md#21-which-api-reaches-which-motors).

---

## Sources

- [`libsdl-org/SDL`](https://github.com/libsdl-org/SDL) tag `release-3.4.8` (`SDL_hidapi_rumble.c`, `SDL_hidapi_switch.c`) and `release-3.4.22` release history.
- `integrations/sdl3/sdl3-patches/README.md`, `0001-hdrumble.patch`, `0002-hdrumble-idle-write.patch`, and `0003-switch2-raw-hd-rumble.patch` in this repository.
- `integrations/recomp-c/bridge/renhdrum_recomp_bridge.c` (`rh_sdl_hints`).
- Local Xbox One S (model 1708) backend measurements across SDL `3.4.8`, `3.4.18`, and `3.5.2` ([Monograph 10](10-xbox-one-rumble.md)).
