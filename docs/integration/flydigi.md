# Flydigi Apex 5 Integration (experimental)

How to drive a Flydigi Apex 5 (`37D7:2501`, every edition) with RenHDrum: the two grip motors and the adaptive ("force") triggers. A complete Windows program is in [`examples/c/flydigi_apex5.c`](../../examples/c/flydigi_apex5.c).

Tested on an Apex 5 (device type 134, firmware 7.0.4.5), wired and over its 2.4 GHz receiver, with Flydigi Space Station running: grips measured with its accelerometer, the five trigger effects of the example confirmed by hand on the cable. The receiver has the same id, HID collection and commands. Bluetooth is not supported. The Apex 6, the Apex 4 and the Vader pads use other commands and are not covered.

## 1. Two ways to send

| | Grips | Triggers |
|---|---|---|
| SDL or XInput rumble | yes | no |
| Vendor HID collection | yes | yes |

If you only want the grips, treat the pad as a two-motor pad ([xbox.md, section 9](xbox.md#9-two-motor-pads-xbox-360-dualshock-4)) and send with `SDL_RumbleJoystick`. Create the mapper with `is_bluetooth = true` (section 3).

For the triggers, open the HID collection with **usage page `0xFFA0`, usage `1` and 32-byte reports**. Open it shared: Space Station and the gamepad interface keep working beside it. The other collections of the pad do not take these reports.

To make sure it is an Apex 5, send `renhdrum_flydigi_info_request` and pass each input report to `renhdrum_flydigi_is_apex5` until it returns something other than `0`. Replies go to every program that has the collection open, so expect reports you did not ask for.

## 2. Grips

```c
RenHdcXboxRumble *x = renhdrum_xbox_rumble_create_motors(true, 2);
/* push half samples as in xbox.md, then on your 5 ms timer: */
uint16_t motors[4];
uint8_t report[RENHDRUM_FLYDIGI_REPORT_SIZE];
if (renhdrum_xbox_rumble_tick(x, now_us, motors) == 1) {
    for (int i = 0; i < 2; i++) motors[i] = (uint16_t)min(65535, motors[i] * RENHDRUM_FLYDIGI_GRIP_GAIN); /* section 3 */
    renhdrum_flydigi_rumble_report(motors, report);
    if (!hid_write_ok(report)) renhdrum_xbox_rumble_resend(x);
}
```

The motors are rotary (ERM), so this is a translation, not HD Rumble. The Apex 5 has no separate trigger motors: the trigger bytes of its rumble command move nothing, so the mapper folds trigger pulses into the grips.

## 3. Pacing

Measured with the pad's own sensor stream (about 550 reports per second when idle on the cable, 300 over the receiver):

| Rumble write every | Wired: reports per second | Wired: longest gap | Receiver: reports per second | Receiver: longest gap |
|---|---|---|---|---|
| none | 549 | 5 ms | 297 | 6 ms |
| 50 ms | 496 | 6 ms | 272 | 8 ms |
| 20 ms | 435 | 7 ms | 237 | 8 ms |
| 10 ms | 317 | 10 ms | 176 | 12 ms |

Each write delays input, so use the 20 ms pacing on a cable too. On the cable the pad still acknowledges every write at 5 ms; at 4 ms and below it loses most acknowledgements.

Both motors turn from level 3 of 255 on, so the mapper's default levels need no floor. They are too weak, though: the mapper is tuned for Xbox pads and stops at 12 % motor power (level 31 of 255; steady rumble settles near 6 %). Multiply its two grip values by `RENHDRUM_FLYDIGI_GRIP_GAIN` (4) and clamp to 65535, so the strongest hits reach about half power. The recomp-c bridge does this itself; its `xbox_strength` setting scales on top, and 200 % reaches about 94 %. `flydigi_apex5.exe full` plays the whole range.

## 4. Triggers

`renhdrum_flydigi_trigger_report` takes the same 11-byte effects as a DualSense, so every trigger engine of the core works: `renhdrum_tri_trigger_update`, `renhdrum_trigger_preset_tick`, `renhdrum_trigger_director_tick`.

```c
uint8_t effect[11], report[RENHDRUM_FLYDIGI_REPORT_SIZE];
if (renhdrum_trigger_director_tick(dir, side, now_ms, effect) == 1 &&
    renhdrum_flydigi_trigger_report(side, effect, report) == RENHDRUM_OK)
    hid_write(report);
```

| DualSense effect | Apex 5 force-trigger mode |
|---|---|
| Off (`0x05`) | Normal |
| Feedback (`0x21`) | Race: resistance from the first active zone on |
| Weapon (`0x25`) | Recoil: resistance that breaks through at the end zone |
| Vibration (`0x26`) | Sniper: vibration from the first active zone on, same frequency value |

- The pad has one resistance per effect, so a slope (bow, brake) becomes a constant resistance at the mean strength.
- Send one report per trigger. The pad acknowledges a "both" side and does nothing.
- **Over the 2.4 GHz receiver about 2 % of the commands are not acknowledged** (9 of 510 trigger commands). The pad normally answers within 15 ms with `04 5A A5 51 01 00 01` followed by the mode and parameters. Send one command at a time and repeat it when no answer arrives within 40 ms, above all the last one that frees a trigger.
- **An effect stays in the pad after your program ends.** On detach, and on every exit path, send both sides with `NULL`, plus one rumble report with zero motors.
- That also clears a trigger effect the user set in Space Station. It comes back when they apply their profile again.

## Credits

The command framing comes from [OpenFlydigi](https://github.com/mkaliaha/openflydigi)'s protocol notes (CC0-1.0) and SDL's Flydigi driver (zlib). No code was copied.
