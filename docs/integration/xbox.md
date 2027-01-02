# Xbox One Rumble Integration

This guide shows how to drive a Microsoft Xbox One controller (`0x045E`, tested on the Xbox One S) with the "Xbox One Rumble" converter in `renhdrum.dll` (`librenhdrum.so` on Linux, `librenhdrum.dylib` on macOS, Tier 2). It turns Switch HD Rumble (two linear actuators, low and high band) into the four motors of an Xbox One pad: left grip, right grip, left trigger, right trigger.

Background and measurements: [research/10: Xbox One Rumble](../research/10-xbox-one-rumble.md).

> [!NOTE]
> **Supported controllers** ([full table](../../README.md#supported-controllers)):
> - **✅ Supported:** DualSense / DualSense Edge · Switch Pro Controller · Xbox One / Xbox Series
> - **🧪 Experimental** (feedback welcome via the [controller test form](https://github.com/trzz1214/RenHDrum/issues/new?template=controller-test.yml)): DualShock 4 · Joy-Con (single, Bluetooth) · Switch 2 Pro Controller (USB, Bluetooth\*) · Joy-Con 2 (Bluetooth\*) · Xbox 360 / XInput two-motor pads · Steam Controller (2026) · Steam Deck · Flydigi Apex 5 series
>
> \* The host opens the Bluetooth connection; RenHDrum builds the packets.

> [!WARNING]
> **15 ms rate filter: bypass it only for pads RenHDrum drives**
> The host rate-limiting block (`src/hid_core/frontend/emulated_controller.cpp`) swallows micro-timed HD Rumble sub-packets before they reach RenHDrum. I do not ask users to turn on `Accurate Vibration`. The host skips that filter conditionally, only for a pad that RenHDrum is currently driving; other pads keep the normal filter. The user changes no setting.

---

## 1. When to Create the Converter

Create one converter per controller when **both** hold:

- the vendor ID is Microsoft (`0x045E`), and
- your input layer (SDL3 in Brontide) reports the device as an Xbox One type.

Pass `is_bluetooth` from the connection state (wired or wireless). If your input layer cannot tell, treat a controller as wired only when you know it is.

```c
RenHdcXboxRumble *xbox = renhdrum_xbox_rumble_create(is_bluetooth);
if (!xbox) { /* fall back to plain rumble */ }
```

> [!IMPORTANT]
> The four motors are only reachable through an input path that exposes the trigger motors. On SDL 3.4.8, GameInput did not list the controller at all (research/10, section 2.1); on SDL 3.5.2, GameInput v4 is selected by default and exposes all four motors even when the window is unfocused. With XInput the grips still work; the triggers are silently dropped.
>
> | SDL version | Hint | Input path | Trigger motors | Unfocused window |
> |---|---|---|---|---|
> | SDL 3.4.8, 3.4.18 | none (default) | XInput | no (grips only) | — |
> | SDL 3.4.8, 3.4.18 | `SDL_JOYSTICK_WGI=1` alone | XInput (still claims the pad) | no | — |
> | SDL 3.4.18 | `SDL_JOYSTICK_WGI=1`, XInput & DirectInput disabled | WGI | yes (4 motors) | **lost** (commands still reported accepted) |
> | SDL 3.4.8, 3.4.18 | `SDL_JOYSTICK_RAWINPUT=1` | RAWINPUT (needs one button press first) | yes (4 motors) | **lost** (commands still reported accepted) |
> | SDL 3.5.2 | none (default) | GameInput v4 | yes (4 motors) | **still works** |
> | SDL 3.5.2 | `SDL_JOYSTICK_GAMEINPUT=0` | XInput | no (grips only) | — |
> | SDL2 | — | not measured | not measured | not measured |
> | SDL 3.5.2 without GameInput v4 | none | not measured (expected XInput fallback) | not measured | not measured |
>
> The unfocused-window results for SDL 3.4 were measured on 3.4.8; on 3.4.18 only the input path and the reported trigger support were checked.
>
> Hosts using the `recomp-c` bridge should call `rh_sdl_hints()` before `SDL_Init()`. On SDL 3.4.x (`3004000`–`3004999`), when `renhdrum.dll` loads, `xbox_enabled` is on, and `SDL_JOYSTICK_RAWINPUT` is unset, it sets `SDL_JOYSTICK_RAWINPUT="1"` and returns `1`. On every other version (including SDL 3.5.2+, SDL 3.2.x, and SDL2) or when the host already set the hint, it leaves all hints untouched and returns `0`. It never sets WGI, XInput, DirectInput, or GameInput hints. When attaching a 4-motor Xbox pad on SDL 3.4.x, the bridge logs once that trigger rumble works only while the game window is focused.

---

## 2. Feeding Game Rumble

Each time the game sets a vibration for one hand, push it as a half sample. `now_us` is a monotonic clock in microseconds.

```c
renhdrum_xbox_rumble_push_half_sample(xbox, now_us, is_right,
                                      low_amp, low_freq, high_amp, high_freq);
```

Amplitudes are 0.0 to 1.0, frequencies in Hz, as in the Switch `VibrationValue`.

---

## 3. Tick, Then Send Four Values

Call `tick` on a steady timer: **10 ms over USB, 20 ms over Bluetooth**. It returns `1` when the four motor values must be sent now, `0` when nothing changed.

```c
uint16_t motors[4]; /* left grip, right grip, left trigger, right trigger */
if (renhdrum_xbox_rumble_tick(xbox, now_us, motors) == 1) {
    SDL_RumbleJoystick(joystick, motors[0], motors[1], 2000);
    SDL_RumbleJoystickTriggers(joystick, motors[2], motors[3], 200);
}
```

Keep the grip duration longer than the tick period, and the trigger duration short (about 200 ms), so a lost "stop" cannot leave a motor running. The converter also stops itself after 750 ms without new input and ramps every motor to zero. From `0.9.0`, sustained rumble re-emits keepalive refreshes (body every ~1 s, trigger every ~100 ms; Direct mode body every ~1 s) so holds longer than ~2 s do not go silent on SDL, and `Impact` trigger pulses on four-motor pads are 50 ms from send time at 15–40 % (was 20 ms at 1.5–4 %).

To toggle LT/RT trigger rumble from UI settings without recreating the converter, call `renhdrum_xbox_rumble_set_trigger_rumble(xbox, enabled)` (and `renhdrum_tri_trigger_set_xbox_enabled` for `xbox_reactive_triggers`). The `recomp-c` bridge applies both `xbox_trigger_rumble` and `xbox_reactive_triggers` from `RenHdcStore` automatically on attach and when options change, and zeroes kart trigger impulses when `xbox_reactive_triggers` is off. With `xbox_trigger_rumble` off (the default) it uses the two-motor converter instead, so trigger pulses play in the grips. `renhdrum_xbox_rumble_set_trigger_rumble(xbox, false)` itself keeps `motors[2]` and `motors[3]` at `0` without folding them into the grip motors, so a host without the bridge should also create the converter with `renhdrum_xbox_rumble_create_motors(bt, 2)` when the option is off. In Direct mode (`xbox_mode = 1`), `renhdrum_xbox_direct_push` reads `xbox_trigger_rumble` directly from `RenHdcStore`. Hosts passing `RenHdcConfig` directly must zero-init it (`= {0}`): byte 47 is `xbox_trigger_rumble_off` in `0.9.0` (see [UPGRADING.md](../../UPGRADING.md)).

Calling `tick` right after each `push_half_sample` (as well as on the timer) keeps latency low.

---

## 4. Resend

Some paths refuse a rumble command until the first button press (seen with `rawinput`). If the send failed, call:

```c
renhdrum_xbox_rumble_resend(xbox);
```

The next `tick` then returns `1` with the same values, so the command is retried instead of lost.

---

## 5. Controller Removal

```c
renhdrum_xbox_rumble_destroy(xbox);
xbox = NULL;
```

Send a final all-zero rumble (`SDL_RumbleJoystick(joystick, 0, 0, 0)` and the same for triggers) before releasing the controller.

---

## 6. Threading

Each call takes an internal lock, so the functions are safe to call from different threads. Do not call `destroy` while another thread may still use the pointer. Do the actual send outside your own mutex (`tick` only fills `motors`).

---

## 7. Supported Controllers

`✅ Xbox One S`

Built and tested on the Xbox One S (model 1708: `045E:02EA` USB, `045E:0B20` Bluetooth — the only Xbox PIDs marked `RENHDRUM_CAP_HW_VERIFIED` in `renhdrum_supported_devices`) across Switch 1 games and Switch 2 games (*Ocarina of Time*, *Donkey Kong Bananza*, and *Mario Kart World*). From `0.7.1` (#15), Switch 2 games use the lighter `PRO_DEFAULT` curve, so light rumbles are intentionally softer and closer to the console; `0.8.0` lifts the small end again (`0.030 / 0.240 / 0.570 / 0.975`, was `0.026 / 0.170 / 0.570 / 0.975`), so small rumbles are clear and strong hits stay as they were. Other Microsoft Xbox One and Series X|S controllers share the same four-motor design and should work too (the original Xbox One `045E:02D1` has its own USB-only row in `renhdrum_supported_devices`); if you play on one, please [send feedback](https://github.com/trzz1214/RenHDrum/issues/new?template=controller-test.yml).

---

## 8. Direct mode (store key `xbox_mode` = 1)

Direct skips the rotor model: the two bands of each Switch side drive the grip motors and the triggers straight. The host no longer computes anything; it feeds raw amplitudes and sends what the core returns. Settings (`gain`, `low_boost`, `xbox_strength`, `xbox_detail`, `xbox_accents`, `xbox_trigger_mix`) are read from the `RenHdcStore` (see `c-abi-reference.md`, "Settings table"). Switch 2 games (nx2 mode 2) get the same Switch 2 curve as RenHDrum mode, before gain.

```c
RenHdcXboxDirect *d = renhdrum_xbox_direct_create();   // one per pad
uint16_t m[4];
// per half sample (is_right = which Switch side):
int32_t mask = renhdrum_xbox_direct_push(d, store, now_us, is_right, low_amp, high_amp, has_triggers, m);
// on your timer (a burst ends 25 ms after a sudden rise):
int32_t mask2 = renhdrum_xbox_direct_tick(d, now_us, has_triggers, m);
// mask bit 0: SDL_RumbleJoystick(joy, m[0], m[1], 2000); bit 1: SDL_RumbleJoystickTriggers(joy, m[2], m[3], 2000)
```

`xbox_mode` = 0 (RenHDrum, default) keeps using `renhdrum_xbox_rumble_*` above, unchanged; apply `renhdrum_store_shape_amplitude` to the amplitudes you push there. Send a final zero rumble on removal as in section 5.

> [!NOTE]
> Direct mode (`xbox_mode = 1`) does **not** drive kart triggers (`RENHDRUM_ITEM_KART` / `renhdrum_trigger_director_tick_xbox`). Kart trigger impulses apply only in RenHDrum mode (`xbox_mode = 0`) on four-motor pads.

---

## 9. Two-Motor Pads (Xbox 360, DualShock 4)

Since `0.8.0`, pads with only two motors (Xbox 360, XInput pads without trigger motors, DualShock 4) get their own path. Create the converter with two motors instead of four:

```c
RenHdcXboxRumble *two = renhdrum_xbox_rumble_create_motors(is_bluetooth, 2);   /* 4 = same as renhdrum_xbox_rumble_create */
```

The calls are the same as in sections 2 to 6 (`push_half_sample`, `tick`, `resend`, `destroy`). The difference is the output: `motors[2]` and `motors[3]` are always `0`, and a trigger pulse is folded into the grip motor on the same side (3 times its level, held for at least 30 ms). Send only the two grips:

```c
uint16_t motors[4];
if (renhdrum_xbox_rumble_tick(two, now_us, motors) == 1)
    SDL_RumbleJoystick(joystick, motors[0], motors[1], 2000);   /* no SDL_RumbleJoystickTriggers */
```

Detection stays in the host:

- **Xbox 360 and XInput pads without trigger motors (Experimental):** explicit Xbox 360 PIDs (`045E:028E`, `028F`, `0291`, `02A0`, `02A1`, `02A9`, `0719`) are listed as USB two-motor ERM pads in `renhdrum_supported_devices` before the `045E` wildcard, and `renhdrum_device_classify` puts them in the Xbox family; create the converter with `2` motors.
- **DualShock 4 (Experimental):** v1/v2 (`054C:05C4`, `054C:09CC`) are listed as USB/BT two-motor ERM pads in `renhdrum_supported_devices`, while `renhdrum_device_classify` still returns `RENHDRUM_FAMILY_NONE` until DS4 gets its own family constant. The host recognises it from the SDL gamepad type, then creates the converter with `2` motors.
- An Xbox One / Series pad whose trigger motors are not reachable (XInput path, section 1) can use the same two-motor converter.
- In `0.9.0`, a saved `xbox_trigger_rumble_off` setting no longer auto-disables trigger pulses folded into the grips on two-motor pads; only an explicit `renhdrum_xbox_rumble_set_trigger_rumble(two, false)` does.

If the library is older than `0.8.0` (no `renhdrum_xbox_rumble_create_motors`), keep the pad on the host's standard rumble.

Options: `xbox_strength` scales the Xbox path, `ds4_enabled` / `ds4_strength` are the DualShock 4 switch and strength (on the `recomp-c` bridge on this branch, `[Unreleased]` after `0.9.0`, DS4 follows `ds4_enabled` / `ds4_strength` instead of the Xbox rows; see the settings table in the [C ABI Reference](c-abi-reference.md#2c-settings-table)).

There is no separate ERM mode or ERM setting. The pad's motors are eccentric-rotating-mass motors, and the same translation (research/10) drives every Xbox pad; two motors only change where the trigger pulses go.

---

## 10. Trigger Kicks by Situation (four-motor pads)

Since `0.8.0`, the trigger motors of an Xbox One / Series pad can kick briefly while the player holds LT or RT and the game hits hard. It reuses the DualSense vibration-reactive trigger state machine, so there is one `RenHdcTriTrigger` per trigger and one extra call per tick:

```c
RenHdcTriTrigger *tri[2] = { renhdrum_tri_trigger_create(), renhdrum_tri_trigger_create() };  /* LT, RT */

/* every 5 ms, per trigger (side 0 = LT, 1 = RT): */
if (other_button_held) renhdrum_tri_trigger_note_action(tri[side], now_ms);
uint16_t level;
renhdrum_tri_trigger_update_xbox(tri[side], now_ms, pull_depth /* 0..255 */,
    amp_low, freq_low, amp_high, freq_high, fresh, &level);
```

`amp_*` / `freq_*` are the game's rumble for that side and `fresh` is `true` once per new game sample. A `level` above `0` replaces the trigger-motor value from `renhdrum_xbox_rumble_tick`; when only the level changed, resend the last four motor values with the new trigger level. Do not use it on a two-motor pad (section 9), and do not call `renhdrum_tri_trigger_update` for Xbox.

Gate it on the game's own state: no kicks while the host reports a menu, a loading screen, a paused game or a lost focus, and none when HD Haptics+ / Effects is off. In UI settings, hosts expose `xbox_reactive_triggers` (`renhdrum_options`, default on) and call `renhdrum_tri_trigger_set_xbox_enabled(tri[side], enabled)` so players can turn off these rumble-following kicks while keeping standard Xbox trigger rumble (`xbox_trigger_rumble`) active. The core already limits the pulse length and spacing.

The [`recomp-c` bridge](../../integrations/recomp-c/README.md) does all of this for you: it creates the two handles when the core has the functions, reads the trigger axes from SDL, and follows `xbox_reactive_triggers` alone, with Effects (`rh_fx_enable`) on or off. A core without the functions behaves as before. Reference builds: [Longshot 4.1.0](longshot-4.1.0-changes.md#3-new-pads-xbox-triggers-dualshock-4-xbox-360).

In `0.9.0`, two more Xbox trigger helpers are available: `renhdrum_xbox_trigger_effect` (`RENHDRUM_XTRG_*`, six starting shapes for hand tuning capped at 3 s) and `renhdrum_trigger_director_tick_xbox` (kart trigger impulses when `RENHDRUM_ITEM_KART` is active, RenHDrum mode `xbox_mode = 0` only).
