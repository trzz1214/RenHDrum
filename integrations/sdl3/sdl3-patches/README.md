# SDL3 HD Rumble Integration Patches

This directory contains upstream patches for [Simple DirectMedia Layer (SDL)](https://github.com/libsdl-org/SDL). Applies cleanly to every `release-3.4.x` from 3.4.8 to 3.4.20 (checked 2026-11-19), built on 3.4.14 and 3.4.20.

## Overview of Patches

### `0001-hdrumble.patch`
- **Extended Bluetooth Refresh (150 ms)**: Relaxes the hardcoded 50 ms Bluetooth refresh rate to 150 ms (`HD_RUMBLE_BT_REFRESH_MS`), preventing wireless packet starvation and input lag on Nintendo Switch Pro Controllers and Joy-Cons.
- **Neutral & Click Packet Detection**: Adds `HDRumble_IsNeutral` and `HDRumble_IsClickPacket` so SDL marks rumble inactive on neutral or one-shot click packets instead of refreshing them every 50 / 150 ms.

### `0002-hdrumble-idle-write.patch`
- **Idle-Gated Non-Blocking Rumble Writes**: Implements atomic `rumble_busy` tracking and peak merging (`HDSync_MergeSide`) so the host never blocks waiting for HID output reports on USB.
- **Write-After-Input & Bluetooth Idle-Gated 5 ms Framing**: Synchronizes Bluetooth rumble packets immediately after reading an input report, and unlocks idle-gated 5 ms multi-sample packet transmission over Bluetooth.
- **New Public C APIs**:
  - `int SDLCALL SDL_HDRumbleSetNoQueue(SDL_Joystick *joystick, int enable, int gap_ms, int pause_ms)`
  - `int SDLCALL SDL_HDRumbleSetNoQueueBluetooth(SDL_Joystick *joystick, int enable, int gap_ms)`
  - `int SDLCALL SDL_HDRumbleSetBluetoothAfterInput(SDL_Joystick *joystick, int enable)`

### `0003-switch2-raw-hd-rumble.patch`
- **Experimental Switch 2 Pro Raw HD Rumble 2 Pass-Through**: Accepts 64-byte raw report `0x02` buffers via `SDL_SendJoystickEffect` / `SDL_SendGamepadEffect` for the Nintendo Switch 2 Pro Controller (`057E:2069`) only (Joy-Con 2 and GameCube NSO are untouched and return `SDL_Unsupported()`).
- **Immediate Unclamped Dispatch**: Sends raw blocks immediately inside `UpdateRumble` without the 12 ms `RUMBLE_INTERVAL` or `RUMBLE_MAX` clamping (the core clamps amplitude), suppresses legacy `RumbleJoystick` overwrites for 100 ms, and exits raw mode cleanly on `RumbleJoystick` or timeout.
- **License**: zlib license (matching upstream SDL).

## Applying Patches

To apply these patches to your SDL source tree:

```bash
cd /path/to/SDL
git checkout release-3.4.20
git am /path/to/RenHDrum/integrations/sdl3/sdl3-patches/0001-hdrumble.patch
git am /path/to/RenHDrum/integrations/sdl3/sdl3-patches/0002-hdrumble-idle-write.patch
git am /path/to/RenHDrum/integrations/sdl3/sdl3-patches/0003-switch2-raw-hd-rumble.patch
```
