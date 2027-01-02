# Static Recompilation Games HD Rumble Integration Guide

This guide explains how I integrate `renhdrum.dll` (`0.9.3`) into C and C++ static recompilation runtimes on Windows (plus notes on Linux via `renhdrum_posix.h`) using SDL3 (or SDL2) to deliver HD Rumble across every controller family supported by the core. The bridge's API, loader, settings store and HD Haptics+ calls are documented in the [recomp-c bridge README](../../integrations/recomp-c/README.md); this page covers where to hook a game, what to watch out for per controller, and the lessons from real ports.

> [!NOTE]
> **Supported controllers** ([full table](../../README.md#supported-controllers)):
> - **✅ Supported:** DualSense / DualSense Edge · Switch Pro Controller · Xbox One / Xbox Series
> - **🧪 Experimental** (feedback welcome via the [controller test form](https://github.com/trzz1214/RenHDrum/issues/new?template=controller-test.yml)): DualShock 4 · Joy-Con (single, Bluetooth) · Switch 2 Pro Controller (USB, Bluetooth\*) · Joy-Con 2 (Bluetooth\*) · Xbox 360 / XInput two-motor pads · Steam Controller (2026) · Steam Deck · Flydigi Apex 5 series
>
> \* The host opens the Bluetooth connection; RenHDrum builds the packets.

---

## Integration Checklist

Eight checks I run before shipping any recomp integration. They come from real PR review lessons (`Goldoire/fefw-recomp#95`) and hardware testing across Hookshot, Longshot, `totk-pc-recomp`, `dkb-pc-recomp`, `mkw-recomp`, and `LASRecomp`:

1. **Load `renhdrum.dll` by full path beside the executable.** Never pass a bare filename that searches CWD or `PATH`. Run `RENHDRUM_CHECK_ABI()` (`renhdrum_check_abi`) and check `RENHDRUM_ABI_COMPATIBLE(renhdrum_version())`, and resolve optional functions as "use if present". The check requires the same major version, a DLL **not older** than the header you built with, exact `sizeof` for `RenHdcConfig` / `RenHdcSettings`, and DLL `sizeof >=` host for `RenHdcOption` / `RenHdcDeviceInfo`, so ship the DLL, the header and the bridge from the same release.
2. **Apply intensity in one place only.** `volume_percent` in `renhdrum_dualsense_dsp_create` is already the final output gain; never scale samples again before pushing them. To change volume at runtime, recreate the DSP handle while keeping the audio stream open.
3. **Respect the host's rumble and HD Rumble switches everywhere.** Turning rumble off must stop both RenHDrum haptics and plain motor rumble; turning HD Rumble off must release all claimed pads cleanly back to the host's built-in rumble.
4. **Always route Switch Pro Bluetooth through the core's limiter, and patch `SDL3.dll` when you build it.** **Compatible** (level 4) runs on unpatched SDL3 out of the box (newest value, 32 ms minimum spacing, 40 ms resend while rumbling). When the host builds its own `SDL3.dll` (or ships a custom one), apply [`integrations/sdl3/sdl3-patches/0001-hdrumble.patch`](../../integrations/sdl3/sdl3-patches/0001-hdrumble.patch) and [`0002-hdrumble-idle-write.patch`](../../integrations/sdl3/sdl3-patches/0002-hdrumble-idle-write.patch): the `recomp-c` bridge automatically resolves `SDL_HDRumbleSetNoQueue`, `SDL_HDRumbleSetNoQueueBluetooth`, and `SDL_HDRumbleSetBluetoothAfterInput` when present, unlocking **Detailed (5 ms)** envelope framing and write-after-input over Bluetooth (eliminating half-duplex Bluetooth input lag in continuous-vibration games) and no-queue 5 ms over USB. Never push raw unthrottled HID packets over Bluetooth.
5. **Fall back in layers and avoid lock inversion.** Missing DLL, version mismatch, missing optional exports, missing DualSense speaker, or repeated write failures must degrade cleanly per pad. Always drop host locks before joining worker threads.
6. **Call `rh_shutdown()` on every exit path while playing.** `ExitProcess` / `TerminateProcess` skip `atexit`, so a handler is not enough (see section 11, lesson 1). Do not call it from a crash handler.
7. **Never claim a virtual pad.** Skip Steam Input stand-in pads and the host's own virtual pads, or the rumble fires twice (see section 11, lesson 4).
8. **Prefer the bridge.** If you call the core yourself, read section 11, lesson 15 first.

---

## 1. What You Need (`renhdrum.dll` 0.9.3 and Header)

To integrate RenHDrum into a C/C++ recomp runtime:

- **`renhdrum.dll` (`0.9.3`)** placed directly beside the compiled game executable (Windows x64; on Linux see [linux-macos.md](linux-macos.md#recomp-c-bridge-on-linux)).
- **[`include/renhdrum.h`](../../include/renhdrum.h)** (`RENHDRUM_VERSION` `0x000902`).
- Optional drop-in reference implementation:
  - [`integrations/recomp-c/bridge/renhdrum_recomp_bridge.c`](../../integrations/recomp-c/bridge/renhdrum_recomp_bridge.c)
  - [`integrations/recomp-c/bridge/renhdrum_recomp_bridge.h`](../../integrations/recomp-c/bridge/renhdrum_recomp_bridge.h)
  - [`integrations/recomp-c/reference/longshot-reference.patch`](../../integrations/recomp-c/reference/longshot-reference.patch) (Longshot, GPL-3.0-or-later), [`totk-reference.patch`](../../integrations/recomp-c/reference/totk-reference.patch) (`totk-pc-recomp` `v0.6.0`, MIT; earlier [`totk-0.5.1-reference.patch`](../../integrations/recomp-c/reference/totk-0.5.1-reference.patch) and [`totk-0.5.2-reference.patch`](../../integrations/recomp-c/reference/totk-0.5.2-reference.patch) kept as history), [`dkb-reference.patch`](../../integrations/recomp-c/reference/dkb-reference.patch) (`dkb-pc-recomp`, GPL-3.0-or-later), and legacy [`recomp-c-reference.patch`](../../integrations/recomp-c/reference/recomp-c-reference.patch) (archived Hookshot `v2.2.0-rc.2`, GPL-3.0; Hookshot is no longer supported, use Longshot for Ocarina of Time). The bridge is the same across them; only the hook sites differ.

You do **not** need to link against `renhdrum.dll.lib` or `SDL3.lib` at compile time. The reference bridge resolves `renhdrum.dll` with `LoadLibraryExW` and resolves SDL3/SDL2 functions at runtime with `GetModuleHandleA` + `GetProcAddress`.

Your host does have to provide three small functions the bridge declares and calls: `void hos_log(const char *fmt, ...)`, `int64_t hos_now_ns(void)` (monotonic nanoseconds) and `int hos_sdl_init(uint32_t subsystems)`.

With the bridge, call `rh_set_switch_gen(1)` for a Switch 1 title or `rh_set_switch_gen(2)` for a Switch 2 title **before** `rh_load()` (it sets `renhdrum_set_nx2_mode` to `0` or `2`). Switch 2 guest commands use audio-range amplitudes and frequencies; Switch 1 commands do not.

**Coming from 0.5, 0.6, 0.7, 0.8, 0.9.0, 0.9.1, or 0.9.2?** See [UPGRADING.md](../../UPGRADING.md). When rebuilding, replace `renhdrum.h`, `renhdrum.dll` and the two bridge files together. A bridge built with the `0.9.2` header refuses an older DLL (`RENHDRUM_CHECK_ABI()` and `RENHDRUM_ABI_COMPATIBLE` check same major `v >> 16`, `DLL >= header`, and struct sizes). For `mkw-recomp`, see the [`0.5` to `0.7.2` bridge upgrade page](mkw-recomp-bridge-0.7-upgrade.md). For `Recompia`, see [adding RenHDrum to `Recompia`](recompia-changes.md).

---

## 2. Safe DLL Loading & Version Check

Never call `LoadLibraryA("renhdrum.dll")` or `SDL_LoadObject("renhdrum.dll")` with a bare name: Windows searches the current working directory and `PATH`, allowing an older or unrelated DLL elsewhere on the system to hijack the load.

Resolve the executable's own directory with `GetModuleFileNameW`, append `renhdrum.dll`, and load with restricted search flags:

```c
WCHAR exe_path[MAX_PATH];
DWORD exe_len = GetModuleFileNameW(NULL, exe_path, MAX_PATH);
/* find last '\\' or '/' in exe_path, copy directory + L"renhdrum.dll" into dll_path */

HMODULE dll = LoadLibraryExW(
    dll_path,
    NULL,
    LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR | LOAD_LIBRARY_SEARCH_SYSTEM32
);
```

**What the bridge does.** It loads only the `renhdrum.dll` beside the executable.

After loading:

1. **Resolve the required core exports** (`renhdrum_version`, `renhdrum_engine_create`, `renhdrum_engine_destroy`, `renhdrum_settings_default`, `renhdrum_engine_apply_settings`, `renhdrum_engine_push_half_sample`, `renhdrum_engine_tick`, `renhdrum_set_nx2_mode`). If any is missing, call `FreeLibrary` and disable the bridge.
2. **Check ABI compatibility** with the header macro:
   ```c
   uint32_t ver = rh.version();
   if (!RENHDRUM_ABI_COMPATIBLE(ver)) {
       /* log it, FreeLibrary(rh.dll), claim no pads, keep the host's normal rumble */
       return 0;
   }
   ```
   It is true when the DLL has the same major version as your header and is not older than it.
3. **Load everything else as "use if present"**: settings store, DualSense DSP and HD Haptics, Xbox, Steam grips, Switch 2 Pro, trigger director and game audio. A missing optional symbol only drops that feature or controller back to the normal path.
4. **Support an environment kill switch** so users or testers can compare native and RenHDrum rumble without deleting the DLL. The bridge reads `HOS_RENHDRUM=0` (and `HOOKSHOT_RENHDRUM=0`).

---

## 3. The Four Hook Points of the `recomp-c` Bridge

The [`recomp-c` bridge](../../integrations/recomp-c/README.md) is the one piece of C I reuse for every recomp. Wiring a host to it takes four hooks:

| Hook | Where | Calls |
|---|---|---|
| Load | Startup, before `SDL_Init()` and the first pad opens | `rh_set_switch_gen(1 or 2)`, `rh_sdl_hints()` (before `SDL_Init()`), then `rh_load()` |
| Open / close a pad | Where the host opens and closes `SDL_Gamepad` | `rh_attach(pad)`, `rh_detach(pad)` |
| Rumble values | Guest vibration entry and the per-pad poll loop (3.1, 3.2) | `rh_vibration(...)`, `rh_permit(on)`, `rh_pad_claimed(i)`, `rh_set_enabled(on)` |
| Exit | Every path that ends the process while playing | `rh_shutdown()` (section 11, lesson 1) |

The host's HD Rumble settings page calls `rh_status_line()` and the `rh_option_*` functions (section 11, lesson 6). All runtime vibration routing goes through the two hook points below.

Sections 3.1 and 3.2 show the minimal pattern (the host asks `rh_pad_claimed(i)` each poll; totk-pc-recomp works this way). My current Longshot port goes one step further: it calls `rh_attach(gc)` once per pad when HD Rumble is on, records a claimed pad as its own vibration backend (`VIB_RH_BRIDGE` in `host/vibration.h`) and skips it in the poll loop, so its existing Motors / HD Rumble choice stays untouched for every other pad. Both work; pick the one that fits the host's own rumble routing.

### 3.1 Hook 1: Guest Vibration Entry (`host/nn_hid.c:vibration_send`)

Intercept guest vibration values **before** the host's downmix (`rumble_map`) or built-in HD Rumble (`hos_sdl_rumble_hd`). Pass the raw, unscaled floats (`amp_low`, `freq_low`, `amp_high`, `freq_high`):

```c
const int dev = (G32(handle) >> 16) & 1;
if (rh_vibration(dev, v[0], v[1], v[2], v[3])) {
    return; /* Handled by at least one RenHDrum pad; multi-pad hosts should use rh_vibration_for */
}
rumble_map(v, amp[dev]);
```

`rh_vibration` feeds all active RenHDrum engines (`Pro`, `Switch 2 Pro`, `DualSense`, `Xbox`, `Steam`) and returns `1` when **at least one** connected pad is handled by RenHDrum (`0` only when none is; this behavior started in `0.8.1` and is kept in `0.9.3`). Multi-pad hosts that may have an unclaimed secondary pad should call `rh_vibration_for(pad, ...)` per pad and skip standard rumble only for pads that return `1`, so unclaimed pads keep their fallback rumble.

Also wire:
- `PermitVibration(bool)` → `rh_permit((int)ARG(0))` (pushes neutral `(0.0f, 160.0f, 0.0f, 320.0f)` to both sides when `0`).
- Switch 2 HLE `IsOunceVibrationDeviceMounted` → return `1` (both overloads) so Switch 2 games see a mounted HD Rumble device.

### 3.2 Hook 2: Per-Pad Poll Loop (`host/pad_sdl.c:pads_poll`)

At the top of `pads_poll()`, sync the menu option to the bridge (`rh_set_enabled(rx_option(HOS_OPT_HD_RUMBLE, 1) != 0)`). Then, inside the per-pad loop, skip the host's built-in HD Rumble and motor rumble **only** for slots claimed by RenHDrum:

```c
if (rh_pad_claimed(i)) continue;
if (hd_poll(i, side, now)) continue;
if (rumble_due(lo, hi, pads[i].rumble_lo, pads[i].rumble_hi, now, pads[i].rumble_ns)) {
    hos_sdl_pad_rumble(gc, lo, hi, lo || hi ? 1000 : 0);
}
```

### 3.3 1 ms Worker Thread, 250 ms Silence Watchdog & Lock Discipline

Games frequently stop sending vibration commands when paused or loading without sending an explicit zero packet. The worker thread tracks timestamps (`rh_at[2]`, the DualSense slot's `at[2]`, `rh_xb_at[2]`, `rh_sv_at[2]`) per side and injects `(0.0f, 160.0f, 0.0f, 320.0f)` after `RH_STALE_US` (`250000` µs) of silence.

Follow strict lock discipline:
- Never acquire the host mutex while holding a bridge lock (`rh_lock`, each DualSense slot's `lock` / `dsp_lock` / `tri_lock`, `rh_xb_lock`, `rh_sv_lock`).
- Release bridge locks **before** calling `SDL_SendJoystickEffect`, `SDL_RumbleJoystick`, or `SDL_RumbleJoystickTriggers`.
- On detach, clear the engine pointers under the lock, release the lock, then stop devices and `WaitForSingleObject(thread, 2000)` outside the lock. If a worker thread fails to stop within 2000 ms, log and skip `hid_close` / `destroy` rather than risking a use-after-free or shutdown hang.

### 3.4 Classify Before You Send, and Never Call SDL Under the Pad-Table Lock

- **Classify first.** Call `renhdrum_device_classify(vid, pid, &info)` (set `info.struct_size = sizeof(info)` first) for every pad before you send it any HD packet. Check `info.flags & RENHDRUM_DEVICE_NO_HD_WRITE`: this flag is set for `057E:2073`, and an HD Rumble write to that pad makes it power off. Never send HD packets to it; show `renhdrum_claim_status_text(RENHDRUM_CLAIM_NO_HD_WRITE)` instead. Claim only pads whose `info.family` is not `RENHDRUM_FAMILY_NONE`. For Microsoft `045E` the table answers `RENHDRUM_FAMILY_XBOX` for every PID, so call it only for a device the host already treats as a gamepad.
- **Paired Joy-Con (`057E:2008`).** SDL presents the two Joy-Cons as one virtual pad. `renhdrum_device_classify` reports it as `RENHDRUM_FAMILY_SWITCH1` with `RENHDRUM_DEVICE_COMBINED_JOYCON`; do not send it the Pro Controller packet path, use the normal motor rumble.
- **No SDL calls under the host's pad-table lock.** If the host keeps a table of pads behind a lock (for example a Raw Input or XInput table for up to 8 players), take what you need from the table, release the lock, and only then call SDL. Some SDL calls pump events or enumerate devices and can re-enter the host's input code, which deadlocks when the lock is still held. This is the same rule as the bridge locks in section 3.3.
- **Test button.** To let the player check a pad, call `renhdrum_demo_sample` every tick and push both sides into the pad's usual sink (see [ui-guidelines.md](ui-guidelines.md)), and call `rh_trigger_test_start()` so held triggers pulse with the rumble test.
- **Trigger strength and sensitivity.** The bridge handles `trigger_strength` (`0–125 %`, `0` = Off) and `trigger_sensitivity` (`Low|Normal|High`) itself, keeping presets and the director at `100 %` and scaling once right before sending.

---

## 4. The Supported Controllers and How Each Is Detected

### 4.1 Nintendo Switch Pro Controller (`057E:2009`)
- **Detection**: `vid == 0x057E && pid == 0x2009`.
- **Engine**: `renhdrum_engine_create(bt != 0, true)`; settings come from the store through `renhdrum_settings_resolve_pure` and `renhdrum_engine_apply_settings`.
- **SDL3 transport modes (`SDL_HDRumbleSet*`)**: At runtime the bridge looks up `SDL_HDRumbleSetNoQueue`, `SDL_HDRumbleSetNoQueueBluetooth`, and `SDL_HDRumbleSetBluetoothAfterInput` in `SDL3.dll`.
  - When those exports are present (patched `SDL3.dll`): over Bluetooth it enables `SDL_HDRumbleSetNoQueueBluetooth(joy, 1, 10)` for **Detailed (5 ms)** (`bt_fast && bt_after_input`) or `SDL_HDRumbleSetBluetoothAfterInput(joy, 1)` for **Compatible** (`!bt_fast && bt_after_input`), and over USB it enables `SDL_HDRumbleSetNoQueue(joy, 1, gap_ms, usb_pause_ms)` (with SDL handling the 50 ms USB / 150 ms Bluetooth keep-alive refresh).
  - When running against an unpatched stock `SDL3.dll`: it clears `usb_no_queue = bt_after_input = bt_fast = false` so the core paces Bluetooth at Level 4 (**Compatible** — 32 ms spacing, newest value, 40 ms resend) and the worker resends active USB packets every `40 ms` (`RH_RESEND_US = 40000`).
- **Output**: 10-byte sub-command `0x10` packets via `SDL_SendJoystickEffect`. On detach, reset any active `SDL_HDRumbleSet*` modes to `0` and send the neutral packet `{0x10, 0, 0x00, 0x01, 0x40, 0x40, 0x00, 0x01, 0x40, 0x40}`.

### 4.2 Sony DualSense / DualSense Edge (`054C:0CE6` / `0x0DF2`)
- **Detection**: `vid == 0x054C && (pid == 0x0CE6 || pid == 0x0DF2)`.
- **Wired USB**: Create `renhdrum_dualsense_dsp_create(volume, crisp_notes)` from the `dualsense_volume` and `dualsense_crisp_notes` settings (defaults 100, on). Initialize SDL audio (`hos_sdl_init(0x10)`), **call `SDL_PumpEvents()` first** (Windows recomp builds with Vulkan windows often never pump SDL events, so SDL3 audio hotplug never registers a DualSense plugged in after startup without pumping), then enumerate playback devices matching `"DualSense"` or `"Wireless Controller"` with `channels >= 4`. Open a 4-channel `48000 Hz` `SDL_AUDIO_F32` stream (`0x8120`). Retry if the audio endpoint appears late, and clear SDL's HID rumble (`SDL_RumbleGamepad(pad, 0, 0, 0)`) once opened.
- **Bluetooth**: There is no audio device, so the host sends HID reports itself. Create the DSP the same way but with `crisp_notes = false` (the core default `dualsense_bt_crisp_notes=false`: over Bluetooth the 3 kHz stream makes per-note accents too strong), open the controller's HID path via `SDL_GetGamepadPath` / `SDL_GetJoystickPath` (falling back to `SDL_hid_enumerate(vid, pid)`), stop SDL's motor rumble, and spawn a dedicated high-resolution timer thread that sends one report every `RENHDRUM_DS5_BT_PERIOD_NS` (`10666666` ns).
  With HD Haptics+ on (the default) that is the combined report `0x36` (`renhdrum_dualsense_dsp_build_bt36_report`: rumble, triggers and speaker on audio path `0x38` from `0.9.0`, `RENHDRUM_DS5_BT36_REPORT_SIZE` bytes), sent while the call returns `1` (see [dualsense.md](dualsense.md), section 6). With HD Haptics+ off it is the 142-byte report `0x32` (`renhdrum_dualsense_dsp_build_bt_report`, default buffer `RENHDRUM_DS5_BT_BUFFER_LENGTH_DEFAULT = 64` in `0.9.0`), sent until 2 seconds after the last active vibration so the radio stays idle when silent.

### 4.3 Microsoft Xbox One S / Xbox Series (`XBOXONE` or VID `0x045E`)
- **Detection**: `SDL_GetGamepadType(pad) == 3` (`SDL_GAMEPAD_TYPE_XBOXONE` in SDL3; `2` in SDL2) **or** `vid == 0x045E` (third-party XInput pads may report another SDL type).
- **Engine**: `renhdrum_xbox_rumble_create(xb_bt != 0)`. If SDL cannot determine the connection type, treat it as Bluetooth (`20 ms` cadence instead of `10 ms` USB).
- **Rule**: Do **not** invent custom motor ratios or curves in the bridge. The core owns the `XBOX_DEFAULT` / `PRO_DEFAULT` mapping and returns exact 16-bit motor amplitudes.
- **Output**: `renhdrum_xbox_rumble_tick` fills `uint16_t motors[4]` (`left grip, right grip, left trigger, right trigger`). Outside the lock, call `SDL_RumbleJoystick(joy, motors[0], motors[1], 2000)` and `SDL_RumbleJoystickTriggers(joy, motors[2], motors[3], 200)`. Keep trigger duration short (`200 ms`) so a dropped packet never leaves triggers stuck on. Note that SDL3's `SDL_RumbleJoystick` returns `bool` (`(r & 0xFF) != 0`), whereas SDL2 returns `0` on success. If the send fails (common on `rawinput` before the first button press), call `renhdrum_xbox_rumble_resend(rh_xb)` so the next tick retries. Zero all four motors on detach.
- **Trigger rumble off (the default)**: the bridge makes the two-motor converter (`renhdrum_xbox_rumble_create_motors(bt, 2)`), so the grips play all of the game's rumble, as on a DualShock 4. Turning `xbox_trigger_rumble` on brings the four-motor one back.
- **Note on triggers**: Trigger motors require an input path that exposes them: `RAWINPUT` on SDL 3.4.x (lost when unfocused; call `rh_sdl_hints()` before `SDL_Init()` to set `SDL_JOYSTICK_RAWINPUT=1` only on SDL 3.4.x when unset) or default GameInput v4 on SDL 3.5.2+ (no hint needed, keeps rumbling when unfocused); XInput exposes grips only. See [xbox.md](xbox.md).
- **Trigger kicks (`0.8.0`)**: when the pad has trigger motors, the bridge also makes one `renhdrum_tri_trigger_*` handle per trigger and calls `renhdrum_tri_trigger_update_xbox` every 5 ms; a level above `0` replaces the trigger-motor value. It follows `xbox_reactive_triggers` alone (on by default), not `xbox_trigger_rumble` and not the Effects switch. Without the functions in the core, nothing changes.

### 4.3b Xbox 360, XInput pads without trigger motors, DualShock 4 (two motors, `0.8.0`)
- **Detection**: Xbox 360: SDL gamepad type `XBOX360`; XInput pads from Microsoft pass the Xbox test in 4.3 (VID `0x045E`) and take this path when they report no trigger motors. DualShock 4: `renhdrum_supported_devices` lists v1/v2 (`054C:05C4`, `054C:09CC`), while `renhdrum_device_classify` still returns family `NONE`, so the host recognises it from the SDL gamepad type (`SDL_GAMEPAD_TYPE_PS4`). An Xbox One pad whose trigger motors are not reachable takes the same path.
- **Engine**: `renhdrum_xbox_rumble_create_motors(bt != 0, 2)`. If the core has no such function (older than `0.8.0`), do not claim the pad; it keeps the host's standard rumble.
- **Output**: `renhdrum_xbox_rumble_tick` still fills `uint16_t motors[4]`, but `motors[2]` and `motors[3]` are always `0`: send only `SDL_RumbleJoystick(joy, motors[0], motors[1], 2000)`. Trigger pulses are already folded into the grips. No Direct mode, no trigger kicks.
- **Settings**: `xbox_strength` for the Xbox 360 / XInput path, `ds4_enabled` / `ds4_strength` for DualShock 4 (on this branch's `recomp-c` bridge, `[Unreleased]` after `0.9.0`, DualShock 4 follows `ds4_enabled` / `ds4_strength` instead of the Xbox rows).

### 4.3c Flydigi Apex 5 series (`37D7:2501`, two motors, Experimental)
- **Detection**: by VID/PID (`RENHDRUM_FAMILY_FLYDIGI`), because the SDL gamepad type depends on which SDL driver opened the pad.
- **Engine and output**: as 4.3b, but always create it with `renhdrum_xbox_rumble_create_motors(true, 2)`: the pad needs the 20 ms cadence on a cable too. Newer SDL versions limit their own Flydigi driver to one rumble write every 50 ms ([flydigi.md, section 3](flydigi.md#3-pacing)). The bridge multiplies the grips by `RENHDRUM_FLYDIGI_GRIP_GAIN` (4) at a fixed 100 % (still scaled by the master `gain`, independent of `xbox_enabled` and `xbox_strength`).
- **Triggers**: the same calls as for a DualSense (`rh_trigger_intent`, `rh_trigger_preset`, item and ammo calls, rumble-following triggers), nothing extra in the host. On this branch (`[Unreleased]` after `0.9.0`), Apex 5 force triggers follow the dedicated `flydigi_triggers` row (index 46, `Off|Rumble only|Light|Medium|Strong`, default `Strong`) instead of the `dualsense_*` rows. SDL may list the pad only as an XInput device, so the bridge finds the vendor HID collection through Windows and writes with `SDL_hid_write`; without those SDL calls, or with a `renhdrum.dll` that lacks `renhdrum_flydigi_trigger_report`, only the grips play.
- **Trigger limits**: with two Apex 5 pads connected the triggers stay off, because nothing ties a collection to its SDL gamepad. Writes are at least 20 ms apart, unchanged effects are not resent, and a write the pad does not acknowledge within 40 ms is repeated up to three times (2.4 GHz receiver). `rh_detach` / `rh_shutdown` and switching HD Triggers off free the triggers; they wait up to about 150 ms for a pad that does not answer (about 60 ms normally); a game that crashes leaves its last effect in the pad. See [flydigi.md](flydigi.md).

### 4.4 Steam Controller 2026 (`0x28DE`, PIDs `0x1302` / `0x1303` / `0x1304`, Experimental)
- **Detection**: `vid == 0x28DE` and `pid == 0x1302` (wired, 8 kHz mu-law `RENHDRUM_VALVE_GRIP_FORMAT_MULAW_8K`, `3.875 ms` period), `0x1303` (Bluetooth, 4 kHz `RENHDRUM_VALVE_GRIP_FORMAT_MULAW_4K`, `7.75 ms`), or `0x1304` (dongle, 4 kHz).
- **Steam Input stand-in avoidance**: Always check `SDL_GetGamepadSteamHandle(pad) != 0`. Steam Input creates a virtual stand-in gamepad alongside the physical HID device; **never** claim the stand-in pad. If a stand-in pad is already tracked, skip claiming the real Steam Controller; if a stand-in opens after grips already started, stop the grip worker (`rh_sv_stop`) and clear its claim bit so rumble does not double-fire.
- **Output**: Open the HID path (`SDL_hid_open_path`), create `renhdrum_valve_grip_dsp_create_ex(100, true, true)` (enabling 40 ppm drift packet-skipping; fall back to `renhdrum_valve_grip_dsp_create` when the export is missing), clear SDL motor rumble, and run a dedicated high-resolution thread:
  1. Call `renhdrum_valve_grip_build_report(dsp, format, report)` every format period (`1` = vibrating, `0` = silent, `2` / `RENHDRUM_VALVE_GRIP_SKIP` = skip writing `0x88` this tick for 40 ppm drift compensation).
  2. Call `renhdrum_valve_grip_mode_tick(dsp, format, now_ns, stalled, mode_reports)` (passing `stalled = true` if the previous write failed or timed out, then clearing `stalled`). If it returns `2`, write both 4-byte `0x86` reports (`mode_reports` and `mode_reports + 4`); the core sends `"on"` on first vibration, refreshes `"on"` every `3 s` or immediately on `stalled`, and emits `"off"` after `100 ms` of silence.
  3. Write the `64`-byte `0x88` report (`SDL_hid_write`) while active plus the `100 ms` tail (`RH_STEAM_TAIL_NS`), skipping the write when `build_report` returns `RENHDRUM_VALVE_GRIP_SKIP` (`2`). On `100` consecutive write failures (`RH_STEAM_FAILS_MAX`), stop and release the claim bit (`rh_pads_set_claimed(pad, 0)`) so the pad falls back to host rumble.
  4. On stop, detach, or any exit path, call `renhdrum_valve_grip_mode_off(format, mode_reports)` and write both `0x86` off reports before closing the HID handle.
- Always label Steam Controller 2026 support as **experimental** in UI text and docs.

### 4.5 Switch 2 Pro Controller (`057E:2069`), Joy-Con 2 (`057E:2066` / `2067`), and Steam Deck (`28DE:1205`) (Experimental)
- **Switch 2 Pro (`057E:2069`, USB + Bluetooth):** needs either a patched SDL3 (`0003-switch2-raw-hd-rumble.patch` + `SDL_HIDAPI_LIBUSB=ON`) or a host-managed virtual joystick for Bluetooth, and Steam has to be closed. See item 5 of "The Supported Controllers" in the [bridge README](../../integrations/recomp-c/README.md#5-the-supported-controllers) and [switch2-games.md](switch2-games.md).
- **Joy-Con 2 (`057E:2066` right, `057E:2067` left, Bluetooth only):** `renhdrum_device_classify` returns `RENHDRUM_FAMILY_SWITCH2` with `RENHDRUM_DEVICE_EXPERIMENTAL | RENHDRUM_DEVICE_JOYCON2`; use `renhdrum_joycon2_*` (33-byte BLE packet, host owns the link, ~7 ms spacing between halves in the bridge). See [switch2-games.md](switch2-games.md) and [research/15](../research/15-connecting-switch-2-controllers.md).
- **Steam Deck (`28DE:1205`, built-in):** `renhdrum_device_classify` returns `RENHDRUM_FAMILY_STEAM` with `steam_grip_format == 0`. Trackpad tones (`RENHDRUM_VALVE_TONE_DECK`) replace normal rumble when `steam_pad_tones` is enabled (default off). See [steam-deck.md](steam-deck.md).

---

## 5. Toggling HD Rumble & Locking Intensity

This section describes the first integration, Hookshot, which is no longer supported (use Longshot for Ocarina of Time); the pattern still applies. A host with a settings page of its own should also read section 11, lesson 6.

In the reference Hookshot integration (`gpu/vk/vk_menu.cpp`, `gpu/vk/vk_replay.cpp`):

1. **Menu option**: Add `opts.hd_rumble` (default `1`), persisted to INI (`hd_rumble`) and marked `preset_exempt = true` so graphics presets never toggle rumble. Forward it to the host via `HOS_OPT_HD_RUMBLE` (`rx_option(HOS_OPT_HD_RUMBLE, 1)`).
2. **Runtime enable/disable (`rh_set_enabled`)**:
   - Calling `rh_set_enabled(0)` detaches every active RenHDrum engine (`rh_detach_engines(NULL, 0)`) and clears `rh_slot_claimed[]` while **keeping** `rh_conn_pads[]` tracked. `rh_pad_claimed(i)` and `rh_vibration` immediately return `0`.
   - Calling `rh_set_enabled(1)` re-attaches every tracked pad in `rh_conn_pads[]`.
3. **Locking "Rumble strength"**:
   - While `opts.hd_rumble != 0`, lock the **Rumble strength** row (`row_fixed(&opts.rumble)` returns `true` so arrow keys, clicks, and `set_row` cannot alter it) and display `"-"` in the value cell.
   - Keep the underlying `opts.rumble` value untouched in memory and INI so turning HD Rumble off immediately restores the user's previous Rumble strength percentage.
4. **Live status line (`rh_status_line`)**:
   Expose a 1-line status callback to the menu (`MkwVkHost::hd_rumble_status`) returning the active hardware state:
   - `"HD Rumble is off: using normal rumble"`
   - `"Connected: Pro Controller (USB), HD Rumble"` / `"(Bluetooth)"`
   - `"Connected: DualSense (USB), HD Rumble"` / `"(Bluetooth)"`
   - `"Connected: Xbox One S, HD Rumble (4 motors)"`
   - `"Steam Controller: HD Rumble (experimental)"`
   - `"No controller HD Rumble supports: normal rumble"`

---

## 6. Coexisting with a Recomp's Native HD Rumble

Newer recomp runtimes such as Hookshot (`v2.2.0-rc.2`) already implement native HD Rumble for Switch Pro and Joy-Con (`host/hd_rumble.h`, `hd_poll` in `host/pad_sdl.c`). To coexist cleanly without double rumble or breaking secondary pads:

1. **Per-pad claim gating**: `pads_poll()` checks `if (rh_pad_claimed(i)) continue;` before both `hd_poll()` and `rumble_due()`. Claimed slots are driven solely by RenHDrum; unclaimed slots (such as Joy-Con or unsupported pads) continue using the host's native `hd_poll` or motor rumble.
2. **Per-pad routing in `vibration_send`**: `rh_vibration()` updates every claimed engine and returns `1` as soon as **at least one** pad is handled by RenHDrum (`0` only when none is). If Player 1 has a DualSense (claimed) and Player 2 has a Joy-Con (unclaimed), call `rh_vibration_for(pad, ...)` per pad so Player 2 keeps its fallback rumble while `rh_pad_claimed(0)` skips Player 1 in `pads_poll()`.
3. **Clean handoff when disabled**: Toggling **HD Rumble** off sets `rh_set_enabled(0)`, releasing all claimed pads immediately so Hookshot's built-in Pro/Joy-Con HD Rumble (and motor rumble on other pads) resumes without restarting the game.

---

## 7. Building `renhdrum.dll` with `crt-static`

Shipping a dynamically linked MSVC C runtime (`VCRUNTIME140.dll`) causes `LoadLibraryExW` to fail silently on Windows machines that do not have the Visual C++ Redistributable installed.

The `RenHDrum` repository includes `.cargo/config.toml`:

```toml
[target.x86_64-pc-windows-msvc]
rustflags = ["-C", "target-feature=+crt-static"]
```

When building from source:

1. **Run `cargo build --release` from inside the `RenHDrum` repository directory** (Cargo only reads `.cargo/config.toml` from the working directory or its ancestors; if invoked from outside, pass `RUSTFLAGS="-C target-feature=+crt-static"` explicitly).
2. **Verify dependencies** with Visual Studio's `dumpbin`:
   ```powershell
   dumpbin /dependents target\release\renhdrum.dll
   ```
   Confirm only OS DLLs (`KERNEL32.dll`, `ntdll.dll`, `api-ms-win-core-synch-*`, etc.) appear and `VCRUNTIME140.dll` is **not** listed.
3. **Package `renhdrum.dll`** next to the compiled executable (`BESIDE` in `nx2/make_game.py` and `nx2/build.py`). If you use a release download instead of your own build, compare its SHA-256 against the release's `SHA256SUMS`.

---

## 8. Self-Test Checklist

Before considering an integration complete, verify every case below (using mock DLL tests for automated CI plus hardware checks where available):

- [ ] **Missing DLL**: Removing `renhdrum.dll` falls back to host rumble with zero crashes.
- [ ] **Incompatible DLL version**: A DLL older than your header (for example `0.9.2` under a `0.9.3` header) or one missing `renhdrum_version` is rejected by `RENHDRUM_CHECK_ABI()` / `RENHDRUM_ABI_COMPATIBLE` and unloaded (`FreeLibrary`).
- [ ] **Missing optional exports**: A mock DLL lacking `renhdrum_valve_grip_*` or `renhdrum_xbox_rumble_*` leaves only that controller unclaimed while Pro/DualSense still work.
- [ ] **Controls menu & INI**: `"HD Rumble"` appears directly above `"Rumble strength"`, defaults to on, locks `"Rumble strength"` to `"-"`, preserves saved `rumble_strength` in INI, and updates `rh_status_line()`.
- [ ] **Runtime toggle**: Turning HD Rumble off mid-session detaches engines and restores host rumble; turning it back on re-attaches connected pads.
- [ ] **Multi-pad isolation**: With one claimed pad and one unclaimed pad, `rh_vibration` returns `1` (at least one pad handled), `rh_vibration_for` returns `1` for the claimed pad and `0` for the unclaimed pad, and `rh_pad_claimed` skips only the claimed slot.
- [ ] **Switch Pro Controller (USB & BT)**: Verified `0x10` packets, 40 ms wired resend on sustained rumble, Bluetooth Level 4 pacing, and clean `SDL_CloseGamepad` on exit so wired Pro leaves `0x30` mode.
- [ ] **DualSense (USB & BT)**: Verified 4-ch 48 kHz audio stream opens even when plugged in after launch (`SDL_PumpEvents`), hotplug unplug/replug does not crash, and Bluetooth sends report `0x36` (HD Haptics on) and `0x32` (off) cleanly.
- [ ] **Xbox One S**: Verified 4-motor tick (`grips` + `triggers`), `xb_resend` retry on failure, and all 4 motors zeroed on detach.
- [ ] **Steam Controller 2026 (experimental)**: Verified `0x86` mode on/off + 64-byte `0x88` reports, and verified Steam Input stand-in pad prevents double rumble in both attach orders.
- [ ] **Switch 2 Pro (experimental, USB)**: Verified rumble starts and stops, and the pad falls back to normal rumble when it cannot be written.
- [ ] **250 ms silence watchdog**: Pausing or entering a static menu stops rumble cleanly within ~250 ms.
- [ ] **Exit**: Closing the game by every route (window close, in-game quit, guest exit) leaves no stuck button, no stuck rumble, no DualSense speaker or trigger left on, and a wired Pro back in its normal mode.
- [ ] **Virtual pads**: With Steam Input on, the rumble does not double up.
- [ ] **`crt-static` check**: `dumpbin /dependents renhdrum.dll` shows no `VCRUNTIME140.dll`.

---

## 9. Lessons from PR #95 (`Goldoire/fefw-recomp`)

Real-world review of PR #95 on *Fire Emblem: Fortune's Weave* recomp (`Goldoire/fefw-recomp`, `v0.1.7`, `renhdrum.dll` `0.3.0`) surfaced six concrete pitfalls that shaped this guide:

1. **Loading by bare DLL name**: Searching CWD and `PATH` allowed stray DLL copies to win. **Fix**: resolve the exe directory with `GetModuleFileNameW` and call `LoadLibraryExW` with `LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR | LOAD_LIBRARY_SEARCH_SYSTEM32`.
2. **Dynamic CRT (`VCRUNTIME140.dll`) dependency**: Players without the VC++ Redistributable silently lost haptics. **Fix**: build `renhdrum.dll` with `+crt-static` and verify with `dumpbin /dependents`.
3. **Rumble-off toggle bypassed by haptics**: Disabling rumble in settings left RenHDrum active. **Fix**: enforce the master toggle at the single entry point and detach/yield all engines when disabled.
4. **Double intensity scaling & audio stream reopening**: `volume_percent` in `renhdrum_dualsense_dsp_create` is already the final gain; scaling samples again squared the attenuation (40% became ~16%), and recreating the SDL audio stream on slider drag caused pops. **Fix**: scale in one place only, and recreate only the DSP handle while keeping the stream open.
5. **Unthrottled Switch Pro Bluetooth**: Bypassing the core's limiter caused input lag (#26). **Fix**: always route Bluetooth through `RenHdcEngine` (`bluetooth_level = 4` Compatible by default on unpatched SDL3).
6. **Deadlock risk & missing layered fallbacks**: Joining a worker thread while holding the host controller mutex deadlocks if the worker waits on that mutex to send a packet. **Fix**: establish strict lock ordering, drop host locks before `WaitForSingleObject` / `SDL_WaitThread`, and fall back to standard rumble across every failure layer.

---

## 10. Pro Controller Reliability Fixes (Usable Even Without HD Rumble)

Testing across static recompilation projects uncovered two Windows driver quirks specific to the Nintendo Switch Pro Controller. These fixes apply even when HD Rumble is turned off:

### 10.1 Right Stick Upward Drift Fix (`|offset| > 0.5f -> 0.0f`)
When switching between standard HID reports and full-report sub-commands, stale calibration offsets (such as `offset_y: 0.939940`) can stick in configuration memory and cause continuous upward camera drift. Clamp any stick center offset exceeding `0.50f` to `0.0f`:

```c
if (fabsf(offset_x) > 0.5f) offset_x = 0.0f;
if (fabsf(offset_y) > 0.5f) offset_y = 0.0f;
```

### 10.2 Stuck Left Stick / Errant Inputs on Exit (`SDL_CloseGamepad` / `ClearUSB`)
Many recomp runtimes exit abruptly via `ExitProcess` without closing controllers. Because a wired Switch Pro Controller runs in proprietary mode `0x30`, leaving it open traps it in `0x30` until physically unplugged, which Windows DirectInput misreads as a stuck upper-left stick (`Y = 9472` instead of `32767`) and spurious button presses.

1. **Always call `SDL_CloseGamepad` at exit**, on the thread that owns the pad and on every exit path (an `atexit` handler alone is not enough: `ExitProcess` skips it). Call `rh_shutdown()` first. See section 11, lesson 1.
2. If you ship a custom SDL3 build, ensure `HIDAPI_DriverSwitch_CloseJoystick` issues `ClearUSB`:
   ```c
   WriteProprietary(ctx, k_eSwitchProprietaryCommandIDs_ClearUSB, NULL, 0, false);
   ```

---

## 11. Lessons from the Longshot, totk-pc-recomp, dkb-pc-recomp and mkw-recomp ports

I ported the `0.5.0` bridge to Longshot, to totk-pc-recomp (a Switch 1 game), to dkb-pc-recomp (a Switch 2 game), and to mkw-recomp (a Switch 2 game). These are the things that cost me time, in the order I would check them.

1. **Exit.** `ExitProcess` and `TerminateProcess` skip `atexit`, so call `rh_shutdown()` on every exit path while the game is playing. Without it a wired Pro Controller is left in its special mode and the player sees stuck buttons after quitting (the "stuck key after exit" bug). `rh_shutdown()` releases the DualSense speaker and triggers, sends the Steam grip "off" report and closes the HID handles; it is safe to call more than once. Do not call it from a crash handler (it can wait on a lock the crashed thread holds).
   - Closing the pads as well is only safe on the thread that owns them. In totk, dkb and mkw-recomp, `input_shutdown()` calls `rh_shutdown()` and then closes the gamepads ahead of every `plat_exit(0)` call (five in totk, six in mkw-recomp).
   - In Longshot the pad poll loop runs on another thread, so closing pads from the exit path would race with it. In `hos_close_finish()` (`host/hos_relaunch.c`) I first stop that thread (waiting at most 250 ms), then call `rh_shutdown()`, and close the pads only if the thread has really stopped.
2. **The header travels with the DLL.** The bridge checks the DLL with `RENHDRUM_ABI_COMPATIBLE`: a DLL older than the header it was built with is refused and the player gets normal rumble. That is deliberate and safe. A newer DLL with the same major version is accepted. Optional functions are loaded as "use if present": if one is missing, only that feature drops back to the normal path. (The ports below were made with `0.5.0`, whose bridge compared `major.minor` instead.)
3. **When upstream has already added RenHDrum.** Longshot vendored RenHDrum on its own in `third_party/renhdrum/` (pinned tag plus a `tree-sha256`). I replaced its private RenHDrum path with the shared bridge and kept its own Motors and HD Rumble paths for pads RenHDrum does not claim. Bump `third_party/` only the way the project's `PROVENANCE.md` says, and put the new DLL beside the game without breaking the integrity check.
4. **Virtual pads.** Do not claim a Steam Input stand-in (`SDL_GetGamepadSteamHandle(pad) != 0`, or `0x28DE:0x11FF`), nor a pad the host creates itself (Longshot's `pad_switch2.c`). Claiming both the real and the virtual pad rumbles twice.
5. **Switch generation.** Call `rh_set_switch_gen(1)` for a Switch 1 game (totk) and `rh_set_switch_gen(2)` for a Switch 2 game, before `rh_load()`.
6. **Settings.** Keep the HD Rumble on/off switch in the game's own settings file. Everything per controller lives in `renhdrum.ini` beside the executable, read and written through `rh_option_*`. Draw the page from the core's option list and keep no rumble keys of your own (see [ui-guidelines.md](ui-guidelines.md)).
   - A host whose menu has a static model (a fixed table of rows) declares the HD Rumble rows by the keys `renhdrum_options` returns.
   - In earlier Longshot builds (`nightly-895`), the menu lived in a separate DLL that talked to the host through a function table (`MkwVkHost`).
     I added one callback to it, rh_option(op, key, value, text, cap), with operations get, set, reset, status line and "name of option number i", and raised the table version to 36 (the menu checked the table version before calling it).
   - The page declares its rows statically by key. It reloads every value from the host each time it opens, and a change goes through `rh_option_set` and into `renhdrum.ini`.
   - If the host's menu already saves every keyed row into the game's own settings file, the duplicate is harmless as long as loading that file never pushes values back into the core. Push to the core only when the player changes a row.
7. **DualSense and Steam threads.** Send adaptive-trigger packets from one thread only. Give each wired DualSense its own audio stream; when its audio device disappears, destroy the stream under its lock and look for the device again. If a Bluetooth write fails, restart the Bluetooth worker. For the Steam Controller, keep the `0x86` mode report alive and send "off" on unplug and on exit.
8. **Upstream platform checks.** totk's `check_platform.py` flags Win32 calls outside `runtime/platform/`. The bridge is Windows-only. If you want to send it upstream as a PR, move its Win32 calls into the project's platform layer first.
9. **Packaging.** Build `renhdrum.dll` with `+crt-static` and check `dumpbin /dependents` (no `VCRUNTIME140.dll`; section 7). Never ship game dumps or keys.
10. **Start from the newest upstream.** Take the latest upstream at the time you work. If upstream changes a lot between your survey and your build (Longshot reworked its menu within one day), survey again instead of applying an old patch blindly. `git apply --3way` needs the reference tag's blobs in the target repository.
11. **Local co-op: one pad per player.** The bridge sends every vibration to every pad it holds; it does not know players. In dkb-pc-recomp (Donkey Kong Bananza, a second gamepad plays Pauline) and mkw-recomp (Mario Kart World, up to 8 players), I attach only player 1's pad through RenHDrum and leave players 2+ on the game's own two-motor path. Then check every path that renews player 2's rumble: one of them also refreshed player 1's motors and rumbled the claimed pad twice. Also note that the bridge's adaptive trigger API (`rh_trigger_*`) only drives one player's shared trigger state, not independent triggers per player.
12. **Post-menu input release gate (`g_menu = 2` / `RELEASE_WAIT_NS`).** In `totk`/`dkb`/`mkw`-style runtimes, closing the F1 in-game menu (`input_menu(0)`) sets `g_menu = 2` and blocks `input_poll()` until `buttons == 0`. Because `poll_merged()` folds the 8 analog-stick direction bits (`B_SL_LEFT..B_SR_DOWN`) and keyboard/mouse buttons into `buttons`, while the F1 menu itself reads the pad via `input_pad_read()` (which bypasses `blocked()`), any resting stick offset after switching a Switch Pro Controller between Bluetooth and USB—or holding a stick/key while closing the menu—leaves `buttons != 0` forever. The controller then navigates the F1 menu normally while appearing completely dead in-game. Always bound the state-2 release wait with a timeout (`RELEASE_WAIT_NS`, 0.5–1 s, recording `plat_now_ns()` on `input_menu(0)` / `input_block(0)`) and ignore virtual stick-direction bits (`B_SL_LEFT..B_SR_DOWN`) when checking whether the menu-closing button was released.
13. **Patching `SDL3.dll` (`0001-hdrumble.patch` + `0002-hdrumble-idle-write.patch`) for Switch Pro 1 Bluetooth.** In a game that streams continuous road/engine vibration every frame (such as *Mario Kart World*), stock SDL3's Switch HID driver refreshes Bluetooth rumble every 50 ms and queues writes onto `SDL_HIDAPI_RumbleThread` with a 10 ms delay without waiting for an input report. Over half-duplex Bluetooth this starves input reports (button lag) and forces the bridge into 32 ms point-sampled fallback (`Compatible`) instead of the 5 ms AM/FM envelope planner (`Detailed`). Whenever the project builds `SDL3.dll` from source (for example in `windeps.py`), apply both patches from `integrations/sdl3/sdl3-patches/` and export `SDL_HDRumbleSetNoQueue`, `SDL_HDRumbleSetNoQueueBluetooth`, and `SDL_HDRumbleSetBluetoothAfterInput` so the bridge activates idle-gated 5 ms framing and write-after-input automatically.

14. **Lessons from the Eden-based Switch 2 and Switch 1 builds (Brontide-NS2, Brontide-oot).** These are C++/Qt emulators, not recomps, but the same mistakes show up:
    - **One writer per trigger.** Trigger commands from two threads undo each other. Send them from one thread.
    - **Take the settings from the core.** Build the HD Rumble page from `renhdrum_options` and keep the values in a `renhdrum_store_*` store; do not keep your own copy of each key. A new core row then needs no host rebuild (see [ui-guidelines.md](ui-guidelines.md), `integrations/qt/`).
    - **Call `renhdrum_dualsense_dsp_set_speaker` on Bluetooth too.** The `0x36` report carries the speaker; the core turns it on by itself if you forget, but the host should set it so the switch is honoured in one place.
    - **Each wired DualSense gets its own speaker.** Do not share the first pad's audio stream between two pads.
    - **Controls page.** Put the **HD Rumble** button below the controller picture, not on top of the stick test circles.

15. **If you call the core directly instead of using the bridge.** A recomp that wrote its own path (Longshot 3.2.0 is one example) can hit the first six problems below; the last is a rule to keep when you rework the speaker path. Each is symptom, cause, fix (full write-up with file and line numbers: [longshot-3.2.0-notes.md](longshot-3.2.0-notes.md)):
    - **Pro Controller over Bluetooth feels like the old, slow level.** Calling only `renhdrum_engine_create` leaves the default settings (60 ms spacing, no resend). Fix: after creating the engine, call `renhdrum_settings_resolve_pure` and `renhdrum_engine_apply_settings`, so Compatible (32 ms, resend every 40 ms) is used.
    - **Wired Pro Controller stops rumbling during a steady rumble.** On USB the core skips a packet equal to the last one, and stock SDL3 does not resend it. Fix: when rumbling, the host resends the last packet every 40 ms (or uses the patched `SDL3.dll`).
    - **Switch 2 Pro, paired Joy-Cons or third-party Switch pads lose all rumble.** Treating every Switch `SDL_GamepadType` as a real Pro Controller sends them down the HD path, and the failed send is ignored. Fix: use the HD path only for a real `057E:2009` (not virtual, not Steam), and when the send function fails, fall back to the normal motor rumble.
    - **A pad stays stuck after closing the window or restarting.** The close-window and relaunch paths are exit paths too (lesson 1). Fix: call `rh_shutdown()` there, and close the `SDL_Gamepad` handles on the thread that owns them.
    - **Rumble feels wrong when the strength is not 100%, or the wired DualSense feels dull; Xbox trigger rumble lingers.** Scaling the raw value before the core moves its thresholds. Fix: push the raw value, apply gain after the curve (checklist item 2), pass `crisp_notes = true` for wired DualSense and `crisp_notes = false` for Bluetooth (both `0x36` and `0x32`, matching `dualsense_bt_crisp_notes = false`), detect Xbox by VID `0x045E`, hold triggers for 200 ms and call `renhdrum_xbox_rumble_resend`.
    - **Switch 2 games report an unimplemented import, or ignore the pause of vibration.** `IsOunceVibrationDeviceMounted` is missing and `PermitVibration(bool)` is empty. Fix: return 1 from the first and wire the second to `rh_permit`.
    - **The DualSense speaker and HD Haptics fight each other.** A second 4-channel stream makes both sides toggle the speaker on and off. Fix: mix the game's controller-speaker audio into channels 0 and 1 of the one 48 kHz 4-channel stream the bridge already runs.

### Which controller is wired in where

This table is about my own builds. Upstream `mkw-recomp` (currently `v0.1.29`) and `dkb-pc-recomp <= v0.5.4` ship their own integration on the older `0.5` bridge (`0.5.0` only); `dkb-pc-recomp v0.5.5+` uses `0.7.x`.

| Controller | Brontide-NS2 / Brontide | Longshot | totk-pc-recomp | dkb-pc-recomp | mkw-recomp |
|---|:---:|:---:|:---:|:---:|:---:|
| Switch Pro Controller | yes | yes | yes | yes | yes |
| DualSense, wired (motors + speaker + triggers) | yes | yes | yes | yes | yes |
| DualSense, Bluetooth (rumble + triggers + speaker) | yes | yes | yes | yes | yes |
| Xbox One S / Series | yes | yes | yes | yes | yes |
| Steam Controller (2026) | yes | yes | yes | yes | yes |

Every host here calls the same core functions. A newer `renhdrum.dll` with the same major version drops in for fixes; new features need the matching header and bridge.

---

## 12. What the Shared Bridge Has Now (`0.9.3`)

[`integrations/recomp-c/bridge`](../../integrations/recomp-c/bridge/) is the generic bridge, so every host that copies it gets the following. Host hook sites do not change; the new parts are inside the bridge and load optionally when the core supports them.

| Feature | Where in the bridge | How a host uses it |
|---|---|---|
| Synthesized effects (`renhdrum_fx_*`) | one `RenHdcFx` per target (Pro, Switch 2 Pro, Xbox, each DualSense), mixed every 5 ms in the worker (35 short effects, 9 continuous layers in `0.9.0`) | `rh_fx_enable(1)` (off by default), then `rh_fx_play`, `rh_fx_loop`, `rh_fx_state`, `rh_fx_gate`; `rh_fx_active_for_current()` for menu text |
| Material sounds (experimental) | `renhdrum_dualsense_dsp_play_material`, gated by `dualsense_material_sounds` (default off) | `rh_material_play(material, level)`; `rh_fx_play` adds matching sounds to `RENHDRUM_FX_STEP_*` |
| Trigger ownership & kart profile | `renhdrum_trigger_owner_set`, `RENHDRUM_ITEM_KART` (`renhdrum_trigger_director_racing`, `renhdrum_trigger_director_tick_xbox`) | `rh_trigger_external(side, on)` to hand a trigger back to the game; `rh_trigger_racing(steer, accel, in_race)` (hosts using `RENHDRUM_ITEM_KART` must also call `rh_trigger_pull` on every input poll, or the trigger stays silent) |
| Two-motor pads & Flydigi Apex 5 | Xbox 360, XInput without trigger motors, DualShock 4, and Flydigi Apex 5 (`37D7:2501`, experimental) | automatic; Apex 5 triggers use vendor HID on Windows |
| Xbox trigger kicks & hints | `renhdrum_tri_trigger_update_xbox`, `xbox_trigger_rumble` / `xbox_reactive_triggers`, `SDL_JOYSTICK_RAWINPUT=1` on SDL 3.4.x only when unset | call `rh_sdl_hints()` before `SDL_Init()` |
| Joy-Con 2, Steam Deck, Steam Controller 2026 trackpad tones (experimental) | `renhdrum_joycon2_*` (7 ms gap between halves), `renhdrum_valve_tone_*` (gated by `steam_pad_tones`, default off) | automatic when the host supplies the BLE link (Joy-Con 2) or enables `steam_pad_tones` |
| ABI check, diagnostics, Linux | `RENHDRUM_CHECK_ABI()`, `rh_bridge_version()`, `rh_bridge_abi_major()`, atomic `renhdrum.ini` write, `rh_detach` worker wait, BT resilience (`>= 3` failures over ~500 ms), `renhdrum_posix.h` | automatic; see [UPGRADING.md](../../UPGRADING.md) and [linux-macos.md](linux-macos.md#recomp-c-bridge-on-linux) |
| DualSense situation triggers, speaker, game sounds | unchanged from `0.7.x` except speaker path `0x38` and BT `0x32` buffer `64` | see sections 4.2 and 11 |

The effects are mixed into the same sample stream as the game's rumble, so every controller family gets them without per-pad code in the host. The game-specific part (which effect for which event, for example rain or landing) stays in the host.

Reference build change pages: [Longshot `4.3.1` + RenHDrum `0.9.2`](longshot-4.3.1-renhdrum-0.9.2-changes.md), [`totk-pc-recomp` `0.6.0` + RenHDrum `0.9.2`](totk-0.6.0-renhdrum-0.9.2-changes.md), [Mario Kart World `0.1.29-renhdrum.3` + RenHDrum `0.9.1`](mkw-0.1.29-renhdrum-0.9.1-changes.md), and [Brontide-NS2 `1.8.0` + RenHDrum `0.9.1`](brontide-ns2-1.8.0-changes.md). Earlier history: [Longshot `4.3.1` + RenHDrum `0.9.0`](longshot-4.3.1-renhdrum-0.9.0-changes.md), [`totk-pc-recomp` `0.6.0-rc4-renhdrum.1` + RenHDrum `0.9.0`](totk-0.6.0-rc4-renhdrum-0.9.0-changes.md), [`totk-pc-recomp` `0.6.0-rc2-renhdrum.1`](totk-0.6.0-rc2-renhdrum-0.9.0-changes.md), [Longshot `4.1.0` changes](longshot-4.1.0-changes.md).

---

## Appendix: Linux udev Rules (Community Example, Not Official)

The recomp-c bridge on this page is Windows-only. The core itself is also released as prebuilt libraries for Linux `x86_64` (`librenhdrum.so`) and macOS Apple Silicon `arm64` (`librenhdrum.dylib`, Tier 2); see the [Linux & macOS guide](linux-macos.md) for the libraries and `udev` rules. The `057E:2073` pad is not in those rules, but a host must still call `renhdrum_device_classify` and never write HD Rumble to that pad (see section 3.4).

---

## Prebuilt Builds & Reference Kit

- Ready-to-use C bridge and reference patches (Longshot, `totk-pc-recomp`, `dkb-pc-recomp`, and legacy Hookshot `v2.2.0-rc.2`): [`integrations/recomp-c/`](../../integrations/recomp-c/).
- End-user test builds and downloads: see the [website](https://ryuhdr.threedola.workers.dev/).
