# Xbox One Rumble Integration

This guide shows how to drive a Microsoft Xbox One controller (`0x045E`, tested on the Xbox One S) with the "Xbox One Rumble" converter in `renhdrum.dll` (`librenhdrum.so` on Linux, `librenhdrum.dylib` on macOS, Tier 2). It turns Switch HD Rumble (two linear actuators, low and high band) into the four motors of an Xbox One pad: left grip, right grip, left trigger, right trigger.

Background and measurements: [research/10: Xbox One Rumble](../research/10-xbox-one-rumble.md).

> [!NOTE]
> **Supported Controllers**: `✅ DualSense` · `✅ Nintendo Pro Controller` · `✅ Xbox One S` · `✅ Xbox 360 / XInput pads and DualShock 4 (two motors, section 9)` · `🧪 Steam Controller 2026 (experimental)` · `🧪 Switch 2 Pro Controller (USB + Bluetooth, experimental)`.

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
> The four motors are only reachable through an input path that exposes the trigger motors: SDL `rawinput` or Windows.Gaming.Input (WGI). XInput has only two motors, and GameInput does not see the controller's motors at all (research/10, section 2.1). With XInput the grips still work; the triggers are silently dropped.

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

Keep the grip duration longer than the tick period, and the trigger duration short (about 200 ms), so a lost "stop" cannot leave a motor running. The converter also stops itself after 750 ms without new input and ramps every motor to zero.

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

Built and tested on the Xbox One S controller (Switch 1 games, and Switch 2 games via the Pro curve followed by the four-motor converter—confirmed in *Ocarina of Time*, *Donkey Kong Bananza*, and *Mario Kart World*). From `0.7.1` (#15), Switch 2 games use the lighter `PRO_DEFAULT` curve, so light rumbles are intentionally softer and closer to the console; `0.8.0` lifts the small end again (`0.030 / 0.240 / 0.570 / 0.975`, was `0.026 / 0.170 / 0.570 / 0.975`), so small rumbles are clear and strong hits stay as they were. Other Microsoft Xbox One and Series X|S controllers share the same four-motor design and should work too, but they have not been tested yet.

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

- **Xbox 360 and XInput pads without trigger motors:** the core's device table (`renhdrum_device_classify`) already puts them in the Xbox family; create the converter with `2` motors.
- **DualShock 4:** the core does not classify it (the device table returns `NONE`). The host recognises it from the SDL gamepad type, then creates the converter with `2` motors.
- An Xbox One / Series pad whose trigger motors are not reachable (XInput path, section 1) can use the same two-motor converter.

If the library is older than `0.8.0` (no `renhdrum_xbox_rumble_create_motors`), keep the pad on the host's standard rumble.

Options: `xbox_strength` scales the Xbox path, `ds4_enabled` / `ds4_strength` are the DualShock 4 switch and strength (see the settings table in the [C ABI Reference](c-abi-reference.md#2c-settings-table)).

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

Gate it on the game's own state: no kicks while the host reports a menu, a loading screen, a paused game or a lost focus, and none when HD Haptics+ / Effects is off. The core already limits the pulse length and spacing.

The [`recomp-c` bridge](../../integrations/recomp-c/README.md) does all of this for you: it creates the two handles when the core has the functions, reads the trigger axes from SDL, and follows the Effects switch (`rh_fx_enable`, off by default). A core without the functions behaves as before. Reference builds: [Longshot 4.1.0](longshot-4.1.0-changes.md#3-new-pads-xbox-triggers-dualshock-4-xbox-360).
