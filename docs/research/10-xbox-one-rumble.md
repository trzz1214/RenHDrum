# Monograph 10: Xbox One Rumble — Translating HD Rumble for Four ERM Motors

Xbox controllers have no HD Rumble. The Xbox One S pad carries four eccentric-rotating-mass (ERM) motors that cannot play a pitch on command. **Xbox One Rumble** is the name for what RenHDrum does about it: it *translates* the HD Rumble signal a Switch game sends (amplitude plus frequency, per band, per side) into short, well-timed hits for those four motors, the two in the triggers included.

Think of the game's signal as a piece written for piano, re-arranged for a four-piece drum kit. The notes are not reproduced; their rhythm, weight and direction are.

> [!IMPORTANT]
> **Status: implemented and hand-tested on one controller (Xbox One S, model 1708), USB and Bluetooth.** Four test titles were played through it: a musical 2D platformer, an open-world adventure, a sci-fi action title and a 3D platformer. Other Microsoft Xbox One and Series X|S pads share the layout and should work, but have not been tested (section 5). Motor inertia constants are **estimated, not measured on model 1708** (section 3.4).

All `file:line` references are to this repository at the commit that introduced this monograph, except `sdl_driver.cpp`, which lives in the Brontide emulator.

---

## 1. Problem

### 1.1 ERM is not LRA
An HD Rumble actuator (a linear resonant actuator, LRA) behaves like a small loudspeaker: it can play a low note, a high note, start fast and stop fast. An Xbox One S motor is a weight mounted off-centre on a spinning shaft:

- It needs momentum to spin up and keeps spinning after the drive stops.
- Vibration frequency and strength are both tied to rotor speed, so a pitch cannot be commanded independently of force.
- Asking for fast changes means asking for hard drive, which smears consecutive events into one buzz.

Pushing a Switch signal straight into such motors gives a constant hum in which the notes and beats run together.

### 1.2 Four motors, but the default API reaches two
The pad has four independent motors: two in the grips (different sizes, left heavier, right lighter) and two in the triggers (a matching light pair). On Windows the default path, XInput, drives the two grip motors only; the trigger motors are reported as unsupported through it (`sdl_driver.cpp:503`, comment "XInput has no trigger motors").

### 1.3 What emulators usually do
The ordinary path (Brontide with HD Rumble switched off) takes amplitude of two bands, drops the frequency and sends both values to the two grip motors as plain rumble (`sdl_driver.cpp:624`, comment "plain 2-motor rumble"). To my knowledge, as of November 2026, Switch emulators generally leave the trigger motors idle.

---

## 2. Measurements

All measurements were made on one Xbox One S controller (model 1708) with a small SDL 3.4.8 probe program, USB and Bluetooth. Force thresholds were judged by hand; pacing runs were automated. They are **not** physical measurements: nothing here used an accelerometer.

### 2.1 Which API reaches which motors

| Path (SDL 3.4.8) | Motors reached | Needs a button press first | Result |
|---|---|---|---|
| XInput (default) | 2 grips | n/a | trigger motors: unsupported |
| GameInput | none | n/a | **does not list the pad**, USB or Bluetooth; runtime present and created without error, but no controller is opened |
| Windows.Gaming.Input (WGI) | all 4 | no | works, USB (`045E:02EA`) and Bluetooth (`045E:0B20`) |
| Raw Input (`rawinput`) | all 4 | **yes** | works, USB and Bluetooth |

The driver in use was proven from the joystick GUID signature byte (`x` XInput, `g` GameInput, `w` WGI, `r` RawInput), not assumed. The "GameInput: none" row above applied to SDL 3.4.8 only. `rawinput` refuses rumble until the pad has been "correlated" by a first button press (SDL log: *Controller isn't correlated yet*), which in games is almost never noticed because a button is pressed before the first rumble.

Follow-up measurements on 2026-12-25 (Xbox One S model 1708, wired `045E:02EA` and Bluetooth `045E:0B20`):

| SDL version | Hint | Path | Trigger motors | Window unfocused |
|---|---|---|---|---|
| SDL 3.4.8, 3.4.18 | none (default) | XInput | no (grips only) | — |
| SDL 3.4.8, 3.4.18 | `SDL_JOYSTICK_WGI=1` alone | XInput (still claims the pad) | no | — |
| SDL 3.4.18 | `SDL_JOYSTICK_WGI=1`, XInput disabled (DirectInput on) | WGI + ghost DirectInput pad | yes (wired probe) | not measured |
| SDL 3.4.8, 3.4.18 | `SDL_JOYSTICK_WGI=1`, XInput & DirectInput disabled | WGI | yes (USB & BT) | **lost** (SDL still reports success 5/5) |
| SDL 3.4.8, 3.4.18 | `SDL_JOYSTICK_RAWINPUT=1` | RAWINPUT (needs a button press first) | yes (USB & BT) | **lost** (SDL still reports success 5/5) |
| SDL 3.5.2 | none (default) | GameInput v4 | yes (USB `045E:02EA` & BT `045E:0B20`) | **still works** |
| SDL 3.5.2 | `SDL_JOYSTICK_GAMEINPUT=0` | XInput | no (wired probe) | — |
| SDL2 | — | not measured | not measured | not measured |
| SDL 3.5.2 without GameInput v4 | none | not measured (expected XInput fallback) | not measured | not measured |

On 3.4.18 only the input path and the reported trigger support were probed (wired); the Bluetooth and unfocused results in the SDL 3.4 rows come from 3.4.8. On SDL 3.4.8, both WGI and RAWINPUT lost trigger rumble when the window lost focus while SDL still reported every rumble call as accepted (5/5), so code cannot detect the silent loss from the return value. On SDL 3.4.8 and 3.4.18, `SDL_JOYSTICK_RAWINPUT=1` is the only single-hint setting that exposes trigger motors without disabling XInput/DirectInput for other controllers. Since `0.9.0`, `rh_sdl_hints()` in `integrations/recomp-c/bridge/renhdrum_recomp_bridge.c` sets `SDL_JOYSTICK_RAWINPUT=1` automatically before `SDL_Init()` on SDL `3.4.x` (`3004000`–`3004999`) when `xbox_enabled` is on and the hint is unset, and logs the focus limitation once on attach. Note: under RAWINPUT, SDL may report the connection type as `Unknown`, which the bridge treats as Bluetooth (20 ms pacing even over USB). On SDL 3.5.2, leaving hints unset lets SDL pick GameInput v4 with full 4-motor support even while unfocused. SDL2 and machines lacking GameInput v4 have not been measured.

#### Approaches Tried and Dropped (Trigger Backend & Tuning)

- **Setting `SDL_JOYSTICK_WGI=1` alone on SDL 3.4.x:** dropped because XInput still claims the pad; forcing WGI requires disabling both XInput and DirectInput, affecting other controllers or producing ghost DirectInput pads.
- **10 ms pre-kick primer pulse and 10 % minimum trigger floor:** dropped after hand checks on model 1708 — a full-power 10 ms pulse was felt 0/4 times, a 20 ms primer into 25 % beat no primer only 3/6 times, and the right trigger was detectable down to 1 % when held long enough.
- **Separate trigger-motor probe API:** dropped because `rh_status_line` already reports `(2 motors)` or `(4 motors)`.

### 2.2 Force at which a motor starts to be felt
A single-blind test (force level shuffled and never shown, with 0 % control trials, three repeats per level, motor at rest; `rawinput`, USB):

| Motor | Lowest level felt 3/3 times with 0 % control clean | 
|---|---|
| Right grip (light) | **2 %** |
| Right trigger | **1 %** |
| Left grip (heavy) | inconclusive (0 % control also felt once) |
| Left trigger | inconclusive (0 % control also felt once) |

For a motor already spinning, the test could not separate levels from 0 % on three of four motors (left grip, right grip, right trigger); only the left trigger gave a threshold, 1 %. Levels tested: 0, 1, 2, 3, 5, 7, 10 %.

### 2.3 Command pacing
Commands were sent continuously for 30 s per cycle and every cycle checked for SDL errors, lost focus, stuck rumble and a clean stop:

| Path | Link | Interval | Cycles clean | Mean | Worst gap |
|---|---|---|---|---|---|
| `rawinput` | USB | 10 ms | 10/10 | 10.0 ms | 16.5–28.4 ms |
| WGI | USB | 10 ms | 3/3 | 10.0 ms | 14.7–17.6 ms |
| `rawinput` | Bluetooth | 20 ms | 3/3 | 20.0 ms | 26.7–27.2 ms |
| WGI | Bluetooth | 20 ms | 3/3 | 20.0 ms | 26.3–26.8 ms |

This shows commands were accepted at that pace, the pad did not drop, and rumble stopped on request. It does **not** show that the motors follow every individual command. The 10 ms floor matches what Linux drivers report (the `xone` driver throttles to 10 ms; `xpadneo` reports 20 ms as safe on Bluetooth); the figures above are from my own measurements on the 1708.

---

## 3. Design

`src/xbox/mod.rs` states the idea in its header (lines 1–3): *the grip motors differ in size, so they take the low and high bands; the trigger motors are a matching light pair, so they take left and right onsets.* The mapper is `XboxRumbleMapper` (`src/xbox/mod.rs:384`), split into a classifier (`classify.rs`), a rotor model (`rotor.rs`) and the shared trace writer (`src/trace.rs`).

### 3.1 Four motors, four jobs

| Motor | Takes | Why |
|---|---|---|
| Left grip (heavy) | Low band; deep hits | Big rotor: slow, strong |
| Right grip (light) | High band; small taps, wind, surface texture | Small rotor: quick, gentle |
| Left / right trigger | Short left / right onset ticks on impacts and propeller beats | Light pair; kept to a tiny share so they stay a tick, not a buzz |

Output order everywhere: `[left grip, right grip, left trigger, right trigger]`, each 0–65535.

### 3.2 Eight kinds of rumble
Each band is classified causally (using only past samples) before any motor is chosen. `RumbleKind` (`src/xbox/classify.rs:58-66`):

| Kind | Meaning |
|---|---|
| `Ambient` | Faint wind-like background |
| `Tap` | A single short touch |
| `Impact` | A strong hit (thresholds `IMPACT_MIN`, `IMPACT_JUMP_MIN`, `IMPACT_RISE` below) |
| `Rhythm` | Repeated notes at the level of the run (a melody) |
| `Pulse` | Regular repeated beats: a propeller when fast, a map-scan tick when slow |
| `Echo` | A soft hit inside a run of notes |
| `Sustained` | Held rumble longer than `SUSTAINED_MIN_US` 300 ms |
| `Texture` | Rapid small reversals (a rough surface) |

Key classifier constants:

| Constant | Value | Source |
|---|---|---|
| `FAINT` — below: silent | 0.002 | `classify.rs:4` |
| `KICK_MIN` — start of a hit from silence | 0.013 | `classify.rs:8` |
| `AMBIENT_MIN` — smoothed level needed for wind | 0.005 | `classify.rs:11` |
| Ambient smoothing time constant | 0.15 s | `classify.rs:13` |
| `ONSET_RISE` in `RISE_WINDOW_US` | 0.15 in 35 ms | `classify.rs:15,17` |
| `RUN_GAP_US` — max gap in a note/beat run | 400 ms | `classify.rs:19` |
| `IMPACT_MIN` / `IMPACT_JUMP_MIN` / `IMPACT_RISE` | 0.60 / 0.60 / 0.35 | `classify.rs:21,23,25` |
| `A_REF_FLOOR` / `A_REF_TAU_S` | 0.18 / 10 s | `classify.rs:31,33` |
| `RHYTHM_REF_RATIO` | 0.625 | `classify.rs:35` |
| `ECHO_PEAK_RATIO` | 0.4 | `classify.rs:37` |
| `TEXTURE_MIN_US` / `TEXTURE_WINDOW_US` | 150 ms / 200 ms | `classify.rs:43,45` |
| `TEXTURE_MIN_REVERSALS` / `TEXTURE_REV_DELTA` | 3 / 0.015 | `classify.rs:47,50` |

The `Ambient` gate (`AMBIENT_MIN`) matters in practice: the 3D platformer idles at 1/255 (about 0.004) for many seconds after entering a creature, which made the pad hum for 15 s. The gate ignores that dither but keeps the 2D platformer's 2–3/255 ambient breeze (about 0.009).

### 3.3 Strength budget
Defaults (`XboxRumbleTuning::default`, `src/xbox/mod.rs:115-140`), as a fraction of full motor power:

| Parameter | Default | Line |
|---|---|---|
| `ceiling` — max for any grip | 0.12 | 122 |
| `impact` | 0.12 | 137 |
| `kick` / `tap` | 0.08 / 0.08 | 121, 129 |
| `rhythm` | 0.06 | 131 |
| `run_tap` | 0.05 | 124 |
| `pulse` | 0.05 | 132 |
| `wind` / `ambient` | 0.04 / 0.04 | 125, 128 |
| `tap_tail` | 0.02 | 130 |
| `sustained_min` / `sustained_max` | 0.02 / 0.10 | 133, 134 |
| `texture_min` / `texture_max` | 0.02 / 0.04 | 135, 136 |
| `trigger_gain` / `trigger_max` | 0.40 / 0.40 (two-motor pads capped at 0.04) | `XboxRumbleTuning::default` |
| `hold_ms` | 750 | 139 |

ERM motors are strong: the loudest grip level is 12 % and typical hits are 5–8 %. Perceived force follows `level^0.6` (`CURVE`, `mod.rs:53`). Every value can be overridden by a flag file next to the emulator (`hdrumble_xbox_grip_pct.txt`, `…_trigger_pct.txt`, `…_hold_ms.txt` and so on, `mod.rs:145-162`), clamped to 0–200 % of the default.

### 3.4 Rotor model and overdrive
Because a spinning rotor keeps going and a resting one needs a push, `src/xbox/rotor.rs` tracks an estimated speed `omega` (0–1) for each motor with a first-order lag:

| Motor | Spin-up tau | Spin-down tau | Source |
|---|---|---|---|
| Left grip | 85 ms | 150 ms | `rotor.rs:7,10` |
| Right grip | 50 ms | 80 ms | `rotor.rs:14,17` |
| Triggers | 20 ms | 30 ms | `rotor.rs:21,24` |

**These are estimated from general ERM behaviour, not measured on model 1708.** They are top-level constants so they can be retuned once measured with an accelerometer.

`smart_overdrive` (`mod.rs:992`) uses the estimate: a hit on a **resting** rotor starts with extra drive so it is felt quickly; a rotor **already spinning** gets no extra kick:

```
boost_scale = clamp(1 - omega / kick, 0, 1)
force       = tail + (kick - tail) * boost_scale
```

Test: `spinning_rotor_receives_no_extra_kick_overdrive` (`mod.rs:1940`).

### 3.5 Melody travels left to right
For notes classified as `Rhythm`, `MelodyTracker` (`mod.rs:306-347`) keeps the last eight onset pitches (`MELODY_WINDOW`, `mod.rs:54`) on a log-frequency scale and places each new note between the lowest and highest recently seen: `x` in 0..1. Low notes (`x < 0.5`) are played on the left grip, high notes on the right. **Only one grip plays a note at any moment**: split between two grips each half would sit under the roughly 2 % start threshold of the lighter motor (section 2.2). Kick length shortens from 70 ms for the lowest note to 50 ms for the highest (`mod.rs:653`, clamped to 30–70 ms by `MIN_KICK_US` / `MAX_KICK_US`, `mod.rs:28,32`). Result: the melody is felt moving from the left hand to the right.

### 3.6 Trigger gate: 50 ms, 80 ms, 40 %
Both trigger motors share one gate (`TriggerGate`). It stays closed for at least 80 ms after every pulse ends (`TRIG_REST_US`), and inside a `Rhythm` run triggers stay silent. Pulse width and strength depend on three separate cases:

- **Strong impacts (`Impact`, four-motor pads):** 50 ms pulse (`TRIG_IMPACT_PULSE_US`), measured from the actual send time in `TriggerGate::on_sent` so Bluetooth pacing (20 ms) does not cut the pulse short; strength scales from 15 % (`IMPACT_TRIG_FLOOR`) up to `min(trigger_max, trigger_gain)` = 40 % by `impact_weight`.
- **Fast propeller beats (`Pulse`):** unchanged at 20 ms (`TRIG_PULSE_US`) and 1.5 % (`PULSE_TRIG_LEVEL`), alternating left and right (needs level ≥ `PROPELLER_MIN_LEVEL` 0.036 and spacing < `FAST_PULSE_GAP_US` 180 ms), so repeated beats do not run together.
- **Two-motor pads (`two_motor`):** unchanged at 20 ms width, 1.5 % floor (`PULSE_TRIG_LEVEL`), and 4 % cap (`TWO_MOTOR_TRIG_CAP`), applied at both `trigger_cap()` call sites before folding into the matching grip (section 3.10).

Test: `trigger_gate_enforces_50ms_width_80ms_rest_and_40pct_cap`.

### 3.7 Other shaping, in brief
- Hits closer than 80 ms apart are one event (`REKICK_MIN_GAP_US`, `mod.rs:68`).
- A faint hit that keeps coming back at a steady spacing (e.g. footsteps in the 2D platformer, about 0.5 s) is a backdrop and is reduced to 3 % (`BEAT_*`, `BEAT_FORCE`, `mod.rs:60-66`).
- Left/right half-samples within 500 µs are treated as one stereo sample and merged (`mod.rs:580`).
- Long `Sustained` and `Texture` rumble adapts: after 1 s it eases back to its minimum over the next 1 s (`ADAPT_START_US`, `ADAPT_SPAN_US`, `mod.rs:40-41`), unless the game clearly raises the level.
- Special cases found in play and kept: ultra-faint puffs (Parachute Cap) on the right grip only (`PARACHUTE_PUFF_MAX` 0.019, `mod.rs:76`); a soft spring pattern for bouncing on a hippo (`HIPPO_WINDOW_US` 800 ms, `mod.rs:78`).

### 3.8 Never stuck on
- **Hold timeout.** If the game sends nothing for `hold_ms` = **750 ms**, all four motors are stopped once (`is_timed_out`, `mod.rs:909`; test `silence_timeout_stops_all_four_motors_after_750ms_once`, `mod.rs:2025`). Pausing the game therefore cannot leave a rumble running. Limit: the emulator de-duplicates identical samples, so a game that holds the *exact* same level for longer than 750 ms also stops.
- **Flush to zero.** After rumble has used the triggers, or after 3.2 s of total silence, the mapper sends a four-step sequence `[1,0,1,0] → [0,0,0,0] → [1,0,0,0] → [0,0,0,0]` (a value of 1 out of 65535 is a nudge, then zero) so a motor left latched by the API path is released, including after Alt-Tab (`mod.rs:802-835`; dirty flush after 300 ms of silence at line 807, idle watchdog at 3.2 s and at most once per 500 ms at lines 810-811). Test: `wgi_dirty_grip_and_alt_tab_idle_watchdog_flush_to_zero` (`mod.rs:2402`).
- **Wind gate.** Wind runs only while its 150 ms smoothed level is ≥ 0.005 (`classify.rs:11-13`). Test: `odyssey_dither_hum_stays_silent_but_wind_keeps_rumbling` (`mod.rs:1865`).

### 3.9 Pacing, resend, and keepalive
`tick(now_us)` returns new motor values only when they differ from the last sent and no sooner than the interval since the last send: **10 ms wired** (`USB_INTERVAL_US`, `mod.rs:18`) or **20 ms Bluetooth** (`BT_INTERVAL_US`, `mod.rs:20`), chosen when the mapper is created. Since `0.9.0`, sustained non-zero rumble also re-emits keepalive refreshes (body every `KEEPALIVE_BODY_US = 1 s`, line 23; triggers every `KEEPALIVE_TRIGGER_US = 100 ms`, line 25; Xbox Direct in `src/xbox/direct.rs` refreshes every `1 s`) so holds longer than ~2 s no longer go silent on SDL. If the host's rumble call is refused, `resend()` clears the remembered value so the next tick sends again (`mod.rs:885`). SDL itself is asked to hold each value for 2 s on the grips and 200 ms on the triggers, so a lost stop command cannot leave a trigger motor running (`sdl_driver.cpp:488-512`).

### 3.10 Two-motor pads (`0.8.0`–`0.9.0`)
Since `0.8.0` the mapper has a two-motor mode (`renhdrum_xbox_rumble_create_motors(is_bluetooth, 2)`) for pads that have a left and a right grip motor but no trigger motors: Xbox 360, XInput pads without trigger motors, DualShock 4. It is the same classifier and rotor model as the four-motor path. Only the last step differs: the output stage never writes the two trigger values (they stay `0`); a trigger pulse (kept at the original 20 ms width, 1.5 % floor and 4 % cap, `TWO_MOTOR_TRIG_CAP`) is added to the grip on the same side instead, at 3 times its level and held for at least 30 ms (`FOLD_GAIN`, `MIN_KICK_US`). The flush-to-zero sequence of section 3.8 keeps the trigger slots at `0` too. Since `0.9.0`, saved `xbox_trigger_rumble_off` does not auto-disable these folded grip pulses on two-motor pads (only an explicit `renhdrum_xbox_rumble_set_trigger_rumble(h, false)` turns them off). Tests: `two_motor_never_outputs_triggers_and_folds_into_grip` (`mod.rs:1705`), `two_motor_keeps_original_4pct_15pct_20ms_numbers` (`mod.rs:1980`).

### 3.11 Trigger kicks by situation (`0.8.0`–`0.9.0`)
For four-motor pads the trigger motors used to follow only the fixed gate of section 3.6. From `0.8.0` a host can also drive them with `renhdrum_tri_trigger_update_xbox`, the vibration-reactive trigger state machine the DualSense already uses: while the player holds LT or RT and the game hits hard, the matching trigger motor gives a short kick. In `0.9.0`, hosts can control both layers with `xbox_trigger_rumble` (index 40, config byte 47 `xbox_trigger_rumble_off`) and `xbox_reactive_triggers` (index 41), and kart racing impulses are exposed via `renhdrum_trigger_director_tick_xbox`. Wiring: [xbox.md, section 10](../integration/xbox.md#10-trigger-kicks-by-situation-four-motor-pads).

---

## 4. Results

Hand-tested by the author, 2026. Before = the ordinary path (two grip motors, amplitude only). After = Xbox One Rumble. No percentage figures are claimed: strengths were tuned by feel and there is no blind comparison.

| Scene | Before | After |
|---|---|---|
| Musical 2D platformer: running through musical notes | Both motors turn together, notes blur | Rumble is clean; notes move left to right |
| Musical 2D platformer: landing | Generic rumble | A short, clean tap |
| Musical 2D platformer: propeller cap (Bluetooth) | One even rumble band | Matches the intended feel |
| Open-world adventure: map scan | — | Better than expected |
| Metroid Prime 4: explosions, shots, energy charge | Two grip motors only | Strong, with trigger kicks |
| Metroid Prime 4: rolling over rough ground | Lost in a hum | A clear "tick-tick" |
| Super Mario Odyssey: after entering a frog | Pad hums for many seconds | No long rumble |
| Metroid Prime 4 in general | Stutter and crackle: each rumble made the game wait for the pad | Gone |

The last row is an integration fix that came with the work, on the emulator side rather than in the mapper.

---

## 5. Controller support

| | Wired (USB) | Bluetooth |
|---|---|---|
| Xbox One S works | yes | yes (model 1708, PID `0B20`) |
| Command interval | 10 ms | 20 ms (safer: radio congests more easily) |
| All 4 motors | with Raw Input on | with Raw Input on |
| Only the 2 grips | with Raw Input off | with Raw Input off |
| Compared with wired | | notes arrive half as often; the musical 2D platformer still felt "very good" |

Raw Input is **off by default** in Brontide: it changes how the emulator reads every XInput pad and has so far been tried on one pad.

Wired or wireless is read from SDL's connection state; only if SDL cannot tell does the code fall back to the two known wired USB PIDs `02EA` and `02FF` (`sdl_driver.cpp:632-638`). Pacing for a wired pad that is mistaken for wireless is 20 ms: slower, still functional.

| Controller | Xbox One Rumble | Notes |
|---|---|---|
| Xbox One S (1708) | **Yes, tested** | Wired and Bluetooth |
| Other Microsoft pads of the family: first-generation Xbox One (`045E:02D1`), Elite 1/2, Series X\|S, Adaptive | **Experimental (should work)** | Same four-motor layout; motor strength may differ from the 1708, so rumble may feel stronger or weaker. In `0.9.0`, `RENHDRUM_CAP_HW_VERIFIED` applies only to the hand-tested Xbox One S (1708) PIDs (`045E:02EA` USB, `045E:0B20` BT) |
| Other brands in Xbox style (PowerA, 8BitDo…) | **No** (ordinary rumble) | Different vendor ID is not enabled (`vid == 0x045E` check, `sdl_driver.cpp:622`); many have no trigger motors |
| Xbox 360 pads (`045E:028E`, `028F`, `0291`, `02A0`, `02A1`, `02A9`, `0719`), XInput pads without trigger motors | **Yes, two-motor mode** (`0.8.0`–`0.9.0`) | Both grips only; trigger pulses are folded into the grip on the same side (section 3.10) |
| Sony DualShock 4 v1/v2 (`054C:05C4`, `054C:09CC`) | **Yes, two-motor mode** (`0.8.0`–`0.9.0`) | Explicit USB/BT two-motor ERM capability entries in `src/device.rs` (`classify()` keeps `FAMILY_NONE`); host maps to the two-motor path (section 3.10) |

The gate is a vendor ID check (Microsoft, `045E`) **and** SDL's gamepad type `SDL_GAMEPAD_TYPE_XBOXONE` (`sdl_driver.cpp:622-623`). That is a difference from Pro Controller support, where third-party pads that impersonate a Pro Controller speak the Switch protocol and receive HD Rumble unchanged.

> **Built and tested on the Xbox One S controller. Other Microsoft Xbox One and Series X|S controllers share the same four-motor design and should work too, but I have not tested them yet: open an issue to report how yours feels.**

---

## 6. Limits

- Raw Input is off by default (section 5) and needs one button press before the first rumble.
- Two-motor mode (section 3.10) has no trigger motors to feel: the trigger pulses only make the grips stronger on that side.
- Hand-tested in four titles only: musical 2D platformer, open-world adventure, sci-fi action title, 3D platformer.
- Motor inertia constants are estimates (section 3.4).
- Strength percentages are tuned by feel; there is no blind-test comparison against ordinary rumble.
- A game that holds the exact same level for longer than 750 ms stops after 750 ms (section 3.8).
- Not yet available in Ryuhdr; Ryuhdr remains on the original Switch-style path.

---

## 7. Trace and replay

**Trace.** Create a file named `hdrumble_trace.txt` (or legacy `hdrumble_xbox_trace.txt`) containing `1` next to the emulator. Each run then writes `hdrumble_trace-<unixtime>-<pid>-<n>.csv` (`src/trace.rs:9-12`), one file per run so reopening the emulator never erases the last session. Three line types:

| Line | Fields | Meaning |
|---|---|---|
| `G` | `time_us, side(L/R), low_amp, low_freq, high_amp, high_freq` | A rumble half-sample from the game (`src/trace.rs:83`) |
| `O` | `time_us, lg, rg, lt, rt (percent), kind_low, kind_high` | Motor values actually returned by `tick` (`src/trace.rs:128`) |
| `R` | `lg, rg, lt, rt (percent)` | SDL refused the last send (`src/trace.rs:144`) |

The file is created at the first line, so opening the emulator without rumble leaves nothing behind, and flushed every 64 lines (`src/trace.rs:15`) because Brontide can exit without cleanup.

**Replay.** `tests/xbox_replay.rs` feeds recorded `G` lines through the mapper, calling `tick` every 5 ms, and checks five invariants (`tests/xbox_replay.rs:137-169`): sends never closer than the interval (10 ms wired, 20 ms Bluetooth), grips never above 12.05 %, triggers never above 40.05 %, a trigger never on for more than 70 ms with at least 60 ms rest between pulses, and all four motors at zero after 3 s of silence. In `0.9.0`, `tests/xbox_traces/` holds **17** recordings (`wonder` ×4, `totk` ×3, `metroid` ×4, `odyssey` ×1, `mkw` ×3, plus `ref-pro-mkw.csv` and `ref-pro-oot.csv`). Two tests cover them: `replay_all_traces_and_verify_invariants` (`tests/xbox_replay.rs:188`) at the wired pace and `replay_bluetooth_traces_and_verify_invariants` (`tests/xbox_replay.rs:456`) at the Bluetooth pace. A game update or a tuning change that breaks a feel the author already approved will fail here before it reaches a player.

---

## 8. Sources

| Source | What it provided | How used |
|---|---|---|
| Linux `xpad` and [`medusalix/xone`](https://github.com/medusalix/xone) | Rumble packet format over GIP; the 10 ms limit | Reference |
| [`atar-axis/xpadneo`](https://github.com/atar-axis/xpadneo) (issues #23, #487, #616) | Four-motor Bluetooth report; safe Bluetooth pacing | Reference |
| [SDL](https://github.com/libsdl-org/SDL) (Valve and contributors) | The `rawinput` and WGI paths that drive all four motors | Library used, tag `release-3.4.8` |
| Microsoft Learn, [Gamepad and vibration](https://learn.microsoft.com/en-us/uwp/api/windows.gaming.input.gamepadvibration) | Four-motor layout | Reference |
| Texas Instruments DRV2605 documentation; Precision Microdrives application notes | Theory of ERM overdrive and braking | Reference |

The translation algorithm is the project's own work. No outside code was copied.
