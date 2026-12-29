# Monograph 07: Practical Integration Lessons & Edge Cases

This monograph documents critical engineering lessons and runtime failure modes discovered during emulator integrations across C++ and C# runtimes.

---

## 1. Running on Unpatched Upstream SDL3

When an application loads an unmodified, official `SDL3.dll` binary:
- Calls to `SDL_HDRumbleSetNoQueue`, `SDL_HDRumbleSetNoQueueBluetooth`, or `SDL_HDRumbleSetBluetoothAfterInput` fail to resolve or return `-1`.
- If the host ignores this and forces idle-gated flags on in `RenHdcSettings`, the RenHDrum engine assumes the transport will discard busy packets without queuing.
- In reality, unpatched SDL enqueues every single packet into its internal HID thread queue, introducing severe latency buildup and dropping the rapid transient spikes required for Crisp Notes.

> [!TIP]
> **Host Rule**: When running against unpatched SDL3, disable `usb_no_queue`, `bt_after_input`, and `bt_fast`. Fall back to standard rate-limited pacing (e.g. 15 ms USB interval without idle gating).

---

## 2. Dynamic Feature Negotiation & Flag Clearing

Controllers attached via USB bridges or third-party adapters may identify as Nintendo Switch devices (`VID 0x057E`) while lacking genuine HIDAPI Subcommand `0x10` support.

When negotiating transport features:
- Patched SDL functions return `1` on success, `0` if rejected, and `-1` if the device is not a supported HIDAPI joystick.
- **Mandatory Host Action**: If a call to `SDL_HDRumbleSet*` returns anything other than `1`, the host **must immediately clear the corresponding boolean flag in `RenHdcSettings`** before calling `renhdrum_engine_apply_settings`.
- Allowing a mismatched configuration between engine expectations and transport reality causes desynchronization and missed packets.

---

## 3. Hotplugging, Sudden Disconnects, and Deadlock Prevention

Controller disconnects (unplugging the USB cable or turning off Bluetooth) represent the most frequent source of use-after-free crashes and deadlocks:

1. **Deadlock in Driver Callbacks**:
   Never call `SDL_SendJoystickEffect` while holding an engine or controller lock. If the SDL driver thread attempts to trigger a disconnect callback that requests the same lock while the tick loop waits on SDL I/O, a permanent deadlock ensues.
2. **Orderly Teardown Protocol**:
   Before invoking `SDL_CloseJoystick`:
   - Send the canonical 10-byte neutral stop packet (`0x10, 0, 0x00, 0x01, 0x40, 0x40, ...`).
   - Call `renhdrum_engine_destroy(engine)`.
   - Set the engine and joystick pointers to null.
   - Finally, call `SDL_CloseJoystick(joystick)`.
3. **Lock Ordering Invariant**:
   In multi-threaded hosts, establish a strict lock hierarchy (e.g., dispatch lock first, synchronization lock second) and never invert the acquisition order.

---

## 4. Robust DualSense Audio Stream Safety

DualSense audio haptics operate directly inside the OS real-time audio pipeline:
- **Audio Device Latency**: On Windows, WASAPI may take up to 2 seconds after HID enumeration before the 4-channel audio stream can be opened. The host must implement an asynchronous retry loop rather than failing permanently on the first attempt.
- **Zero Buffer on DSP Error**: If `renhdrum_dualsense_dsp_fill_f32` returns a negative error code (e.g. invalid buffer size or null handle), the audio callback must immediately zero out the buffer with `memset`. Leaving uninitialized memory in the stream produces loud bursts of static or DC offset that can damage voice coil actuators.
- **Suppression of Default HID Rumble**: Once the audio stream is active, standard HID motor rumble must be silenced (`SDL_RumbleJoystick(joystick, 0, 0, 0)`), preventing physical motor counter-weights from canceling subtle audio haptic vibrations.

---

## 5. ABI Compatibility, Panic Safety, and Byte-Safe Inputs (`0.8.1`–`0.9.0`)

- **Check the DLL at load time**: `renhdrum_check_abi` (wrapped by `RENHDRUM_CHECK_ABI()`) rejects a DLL with a different major version, a DLL older than the host header, mismatched `RenHdcConfig` / `RenHdcSettings` sizes, or smaller `RenHdcOption` / `RenHdcDeviceInfo` entries (`RENHDRUM_ERR_ABI_MISMATCH`, `-4`).
- **Distinguish internal errors from caller bugs**: In `0.9.0`, panics caught at the FFI boundary (`ffi_guard`) return `RENHDRUM_ERR_INTERNAL` (`-5`) instead of `RENHDRUM_ERR_INVALID_ARG` (`-2`).
- **Byte-safe `bool` marshaling**: C/C# callers occasionally pass `bool` fields wider than `0`/`1`. Since `0.8.1` / `0.9.0`, shared-memory config reads, `RenHdcConfig` / `RenHdcSettings` inputs, and `renhdrum_click_encode_side` copy `bool` bytes safely instead of assuming strict `0`/`1` values.

---

## 6. Multi-Pad Ownership, Teardown, and Bridge Safety (`0.8.1`–`0.9.0`)

- **Per-pad routing (`rh_vibration_for`)**: In `0.8.1`, `rh_vibration` changed to return `1` as soon as *one* pad is handled (in `0.8.0` it returned `1` only when every connected pad was). Multi-pad hosts that skip their own rumble when `rh_vibration` returns `1` must switch to `rh_vibration_for` or pads RenHDrum does not drive go silent.
- **No cross-pad speaker fallback on USB DualSense**: When a wired DualSense's Container ID is known (`DEVPKEY_Device_ContainerId` on Windows or SDL properties), speaker matching must retry rather than fall back to another DualSense's speaker, and speaker opening is serialized per slot so two pads cannot swap speakers.
- **Worker-thread teardown (`rh_detach`)**: `rh_detach` waits (with a bounded timeout, skipped when called from the worker thread itself) via `rh_wait_worker_idle` for any in-flight SDL rumble or trigger call before closing a controller handle.
- **Never call SDL while holding locks**: Both the Joy-Con 2 stagger loop and the Steam Deck trackpad hand-over in `integrations/recomp-c/bridge/renhdrum_recomp_bridge.c` drop internal mutexes before issuing any SDL call.

---

## 7. SDL Hints, Settings Persistence, and Diagnostics (`0.9.0`)

- **Call `rh_sdl_hints()` before `SDL_Init()`**: On SDL `3.4.x`, setting `SDL_JOYSTICK_RAWINPUT=1` only works before SDL initializes joysticks (and leaves hints alone if the host already set one).
- **Atomic settings writes**: Saving `renhdrum.ini` writes to a temporary file, flushes to disk, and atomically replaces the file while preserving comments and unrecognized keys.
- **Redacted diagnostics**: `renhdrum_report_write` and `renhdrum-doctor` produce plain-text support reports (library version, struct sizes, supported pads, settings flags, SDL driver signature) without user names, machine names, serial numbers, or personal paths.

---

## Sources

- `include/renhdrum.h` (`renhdrum_check_abi`, `RENHDRUM_CHECK_ABI`, `RENHDRUM_ERR_ABI_MISMATCH`, `RENHDRUM_ERR_INTERNAL`).
- `integrations/recomp-c/bridge/renhdrum_recomp_bridge.c` (`rh_sdl_hints`, `rh_detach`, `rh_wait_worker_idle`, `RH_DEVPKEY_CONTAINER_ID`).
- `CHANGELOG.md` entries for `0.6.0`, `0.8.1`, and `0.9.0`.
- `integrations/sdl3/sdl3-patches/README.md` (`SDL_HDRumbleSet*` return codes and fallback behavior).
