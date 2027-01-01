# Designing a Haptic Profile for One Game

A good haptic profile adds a small number of clear, well-timed vibrations where they tell the player something. It does not rumble on every action. This guide explains how to choose effects, layers, trigger presets, and signals, using two real ports (TotK and *Ocarina of Time*) as worked examples.

For exact function signatures, see the [C ABI Reference](c-abi-reference.md) and [`include/renhdrum.h`](../../include/renhdrum.h). For the runtime blocks behind this guide, see [HD Haptics+ Integration Guide](hd-haptics-plus.md). For the reference taxonomy of surfaces, priority buses, and caps, see [profiles/astro-reference.md](profiles/astro-reference.md).

---

## 1. Start from the game's own rumble

Before adding any effect, measure what the game already sends:

- **Quiet games (for example *Ocarina of Time*, N64):** the original game sends very little rumble (mostly damage, explosions, heavy landings, and the Stone of Agony). Synthesized effects fill in key gameplay moments such as Hookshot recoil, shield blocks, sword hits, and falling.
- **Games with native HD Rumble (for example TotK, Switch):** the game already vibrates for hits, explosions, lightning, Ascend, and Zonai vehicles. Keep the game's own rumble untouched and only add sparse accents where the game stays silent.

A simple suppression rule works for any game with native rumble: skip an added accent when the game's own amplitude has gone above `0.12` (on a `0..1` scale) inside a window around the event (`100 ms` before in the TotK effects layer, and `-100 ms` to `+150 ms` for yieldable sound-driven cues). That `0.12` threshold matches the native rumble gate used in Longshot and TotK; I have not formally swept alternative values on hardware.

Target **60–80% quiet time** on the controller body during normal play (a design target drawn from Team Asobi's pacing approach and Pacinian vibrotactile adaptation literature). Hands adapt quickly to steady high-frequency vibration and stop noticing real hits.

---

## 2. Building blocks: when to use each

### Short one-shot effects (`RENHDRUM_FX_*`)

`include/renhdrum.h` defines **`40`** one-shot effects (`RENHDRUM_FX_KIND_COUNT = 40u`), mixed every 5 ms by `renhdrum_fx_mix`. Feed the mixed output into whatever sink your controller uses (DualSense DSP, Switch Pro engine, Xbox mapper, Switch 2 Pro builder).

| Group | Constants | Use when |
|---|---|---|
| Impacts & hits | `THUD`, `IMP_LIGHT_TAP`, `HIT_TAKEN`, `HIT_DEALT`, `SLAM`, `LAND`, `LAND_SOFT` | Clear weight or collision confirmation (parry, landing from height, ground slam). Use `pan` (`-1..+1`) for side and `front` (`-1..+1`) to allow trigger kicks. |
| Quick taps & UI | `TAP`, `DOUBLE_TAP`, `DRY`, `PICKUP`, `FANFARE`, `HEAL`, `HEARTBEAT` | Distinct, brief events: bow charge step, low battery (`DOUBLE_TAP`), empty trigger (`DRY`), major item (`FANFARE`), or low-health warning (`HEARTBEAT`). |
| Motion & tools | `SWEEP`, `CHAIN_PULL`, `SNAP`, `SPLASH`, `RUMBLE_DEEP`, `SHIMMER`, `CRACK`, `COLLAPSE`, `BUZZ` | Tool-specific cues: swing (`SWEEP`), Hookshot chain (`CHAIN_PULL`), bow release or broken gear (`SNAP`), entering water (`SPLASH`), rocket thrust (`RUMBLE_DEEP`), Recall magic (`SHIMMER`), ice break (`CRACK`), electric burst (`BUZZ`). |
| Surface steps | `STEP_LIGHT`, `STEP_HEAVY`, `GRIT`, `STEP_GRASS`, `STEP_SAND`, `STEP_WATER`, `STEP_METAL`, `STEP_WOOD`, `STEP_ICE`, `STEP_SNOW`, `STEP_MUD`, `STEP_STONE` | **Only on ground changes or landings** via `integrations/recomp-c/surface/rh_surface.h` (off by default: two steady steps to confirm, two soft steps felt at peak `0.08` walking / `0.12` running, then 2 s rest). Do not fire on every footstep. |

Built-in rules inside `RenHdcFx`:

- Default cooldowns: `HEAL` `600 ms`, `PICKUP` `60 ms`, `DRY` `200 ms` (read from `hd-haptics-plus.md`). Repeating the same kind within 2 s softens it to a 65% floor, except `HIT_TAKEN`, `HIT_DEALT`, `SWEEP`, and `PICKUP`.
- Up to 12 concurrent voices; the oldest drops first.
- With `front > 0.2`, the kinds `THUD`, `HIT_TAKEN`, `HIT_DEALT`, `SLAM`, `LAND`, `CRACK`, and `SNAP` also emit a short trigger kick (at least 80 ms apart), polled with `renhdrum_fx_take_trigger_pulse`.
- Use `renhdrum_fx_play_curated` / `renhdrum_fx_loop_curated` when an effect must survive `RENHDRUM_FX_STATE_SUSPEND` (for example a scripted title beat). They still stop on `RENHDRUM_FX_STATE_HARD_MUTE` and never kick triggers.
- Use `renhdrum_fx_tone` for clean musical notes (for example Ocarina notes): ~18 ms attack, ~50 ms release, auto-off at `1.8 s`, silent on `RENHDRUM_FAMILY_XBOX` and under `RENHDRUM_FX_STATE_HARD_MUTE`.

### Continuous layers (`RENHDRUM_FX_LOOP_*`)

`include/renhdrum.h` defines **`9`** continuous layers (`RENHDRUM_FX_LOOP_COUNT = 9u`). They fade in over ~60 ms, fade out over ~250 ms, duck to about half while a one-shot plays, and never kick triggers.

| Constant | ID | Use when |
|---|---:|---|
| `RENHDRUM_FX_LOOP_WIND` | `0` | Short transition gust or open-air flight cue. |
| `RENHDRUM_FX_LOOP_RAIN` | `1` | Sparse random droplets while rain is actually audible near the player (goes quiet under a roof when gated on near-rain audio). |
| `RENHDRUM_FX_LOOP_WATER_PRESSURE` | `2` | Muffled underwater body bed paired with `RENHDRUM_FX_STATE_UNDERWATER`. |
| `RENHDRUM_FX_LOOP_ENGINE` | `3` | Active vehicle or sustained tool (pace follows level). |
| `RENHDRUM_FX_LOOP_HEARTBEAT` | `4` | Low-health pulse (level sets pace). |
| `RENHDRUM_FX_LOOP_TENSION` | `5` | Pulling a rope, fishing line, or chain. |
| `RENHDRUM_FX_LOOP_ICE_SLIDE` | `6` | Sliding or skating on ice. |
| `RENHDRUM_FX_LOOP_WADE` | `7` | Continuous shallow-water wading when not using sparse bursts. |
| `RENHDRUM_FX_LOOP_HAIL` | `8` | Sparse 3–8 ms high-band pings (200–450 Hz). Synthesized approximation; no measured hail sample exists. |

Always pass `level = 0` to fade a layer out cleanly when its condition ends.

### State flags (`RENHDRUM_FX_STATE_*`)

Report these every frame with `renhdrum_fx_state`:

- `RENHDRUM_FX_STATE_SUSPEND` (`1u`): menus, dialogue, musical instruments, cutscenes, loading screens, focus loss. Clears all voices and layers within 30 ms and drops new `play`/`loop` calls. Layers do **not** restart automatically when suspend clears; call `renhdrum_fx_loop` again if the condition is still active.
- `RENHDRUM_FX_STATE_HANDS_BUSY` (`2u`): climbing, swimming, carrying. Swallows `SWEEP`.
- `RENHDRUM_FX_STATE_UNDERWATER` (`4u`): mutes high band and boosts low band.
- `RENHDRUM_FX_STATE_HARD_MUTE` (`8u`): menu, focus lost, or player turned Effects off. Silences curated effects and `renhdrum_fx_tone` too.

### Surface rules (`rh_surface.h`)

The plain-C helper in [`integrations/recomp-c/surface/rh_surface.h`](../../integrations/recomp-c/surface/rh_surface.h) keeps two optional rules shared across hosts:

- **Footsteps (`rh_surface_step`):** off by default. Only fires when the ground material changes, stays quiet for unknown ground, and yields for 100 ms after native rumble exceeds `0.12`.
- **Shield slide (`rh_surface_slide`):** on by default. Fires while touching the ground at peak `0.15` for 3 s, then fades to silence over 2 s. Re-triggers on landing or ground change.

### DualSense adaptive trigger presets (`RENHDRUM_TRIG_*`)

Tier 2 presets (`include/renhdrum.h`) give mechanical feel to L2 and R2. Drive them through `RenHdcTriggerDirector` (`renhdrum_trigger_director_*`) whenever possible so anti-chatter holds (`80 ms`), pulse priority (`150 ms`), rumble modulation (30% floor), and one-shot `Off` fallback to Tier 1 stay inside the core.

| Constant | ID | Built-in safety / behavior | Use when |
|---|---:|---|---|
| `RENHDRUM_TRIG_OFF` | `0` | Forced release (`0x05`) | Menus, cutscenes, instruments, focus loss, or falling back to Tier 1. |
| `RENHDRUM_TRIG_TENSION` | `1` | Caps after 10 s | Progressive pull: bow, slingshot, charge (`RENHDRUM_INTENT_DRAW`). |
| `RENHDRUM_TRIG_TWO_STAGE` | `2` | Break-through notch | Half-pull aim/mode, squeeze past to fire: Hookshot, Longshot (`RENHDRUM_INTENT_AIM`). |
| `RENHDRUM_TRIG_CRISP_SHOT` | `3` | Crisp break | Semi-auto firearm trigger. |
| `RENHDRUM_TRIG_AUTO_FIRE` | `4` | Caps at 5 s | Automatic fire pulsing kick. |
| `RENHDRUM_TRIG_EMPTY_SOFT` | `5` | Soft bottom tap | Empty magazine or dry fire (`RENHDRUM_INTENT_EMPTY`). |
| `RENHDRUM_TRIG_JAMMED` | `6` | Caps after 3 s, soft release | Blocked or jammed trigger. |
| `RENHDRUM_TRIG_BRAKE` | `7` | Caps after 8 s | Progressive brake pedal (`RENHDRUM_INTENT_BRAKE`). |
| `RENHDRUM_TRIG_ABS_BRAKE` | `8` | Falls back to `BRAKE` after 4 s | Pulsed ABS braking. |
| `RENHDRUM_TRIG_WHEELSPIN` | `9` | Stops after 5 s | Wheelspin or drift slip. |
| `RENHDRUM_TRIG_THROTTLE` | `10` | Capped at strength 4 | Light continuous throttle pedal (`RENHDRUM_INTENT_THROTTLE`). |
| `RENHDRUM_TRIG_HEAVY_LOAD` | `11` | Caps after 12 s | Carrying weight, Megaton Hammer swing (`RENHDRUM_INTENT_CHARGE`). |
| `RENHDRUM_TRIG_IMPACT_PULSE` | `12` | One-shot 150 ms, `>= 80 ms` gap | Hit recoil, shot, or collision (`RENHDRUM_INTENT_IMPACT`). |
| `RENHDRUM_TRIG_ENGINE_ROUGH` | `13` | Caps after 10 s | Engine, spell stream, or rough surface (`RENHDRUM_INTENT_ENGINE`). |
| `RENHDRUM_TRIG_KNOCK` | `14` | One-shot 50 ms push-back | Shield block or parry (`RENHDRUM_INTENT_KNOCK`). |

For high-level wiring, map equipped tools with `renhdrum_trigger_director_set_item_rules` using `RENHDRUM_ITEM_BOW`, `AIM_TOOL`, `SPELL`, `HEAVY`, `GUN`, `VEHICLE`, or `KART`. On DualSense, **HD Haptics+** gates **Game moments** (a separate toggle, default **On**, hidden when the game adds no extra rumble on DualSense), **Trigger strength** (`0–125%`, default `100%`, `0` = Off), and the speaker. On Flydigi Apex 5 (Experimental — feedback welcome via the controller-test issue form), the core translates the same presets through `renhdrum_flydigi_trigger_report`. On four-motor Xbox pads, use `renhdrum_xbox_trigger_effect` (`RENHDRUM_XTRG_*`) or `renhdrum_trigger_director_tick_xbox` for `RENHDRUM_ITEM_KART`.

If a game drives its own adaptive trigger on one side, call `renhdrum_trigger_owner_set(dir, side, RENHDRUM_TRIGGER_OWNER_EXTERNAL)` so RenHDrum releases only its own effect on that side while keeping haptics and the speaker running.

---

## 3. How to pick signals

Look for the simplest signal that never lies and never requires scanning the whole frame:

1. **Game sound names (`RenHdcSoundTable`):** On Nintendo games that ship `.bars` + `.bwav` archives, decompress `.bars.zs` once at load, register them with `renhdrum_sound_table_add_bars`, and match prefixes with `renhdrum_sound_table_set_rules`. When an audio mixer copies ADPCM coefficients away from the `BWAV` header (as in TotK), classify each entry once when unpacking `.bars` and cache the class per buffer or coefficient table. This avoids chasing game memory addresses.
2. **Action verbs / animation states:** Reliable for held states such as bow draw, shield raise, gliding, vehicles, menus, and cutscenes. Pair with `renhdrum_fx_settle` if a flag flickers between frames.
3. **Player state flags & UI fades:** Use screen fade names, pause flags, or HUD visibility to drive `RENHDRUM_FX_STATE_SUSPEND` and `RENHDRUM_INTENT_MENU` / `RENHDRUM_INTENT_QUIET` so triggers release immediately outside gameplay.
4. **Proximity and owner gating:** Sound names are often shared between the player and NPCs or distant world objects. Gate shared sounds on player pose (for example `guard_recent` for shield blocks, `bow_recent` vs `guard_recent` for rockets) and audio proximity gain (for example `near >= 0.35` in the TotK speaker/effects path, `near < 0.1` silent for blasts).
5. **Scale sibling sounds by measured loudness:** When a group shares a shape (for example elemental cores of size L / M / S), do not guess arbitrary tiers like `0.7 / 0.5 / 0.3`. Measure each clip's RMS loudness over the first ~500 ms relative to a reference clip in the same group (capped at `1.0`). In TotK, switching from guessed tiers to measured ratios made the sizes feel consistent right away.
6. **Optional DualSense sound-shaped haptics (RenHDrum `0.9.0`):** On DualSense only, `renhdrum_touch_look` measures 6 numbers (`RenHdcTouchInfo`) once offline from a mono 48 kHz clip, so a game ships only numeric constants — never game audio — and feeds `renhdrum_dualsense_dsp_touch_hit` / `_push`. Other controllers use `renhdrum_fx_play` (or `rh_fx_play_others` through the `recomp-c` bridge so DualSense does not double-rumble).

> **Verify signals in real gameplay before asking anyone to test.** In TotK, several large `.bars` archives streamed outside the normal hook, so 33 of 41 table sounds were initially invisible until startup scanning was added. Unit tests that inject synthetic sound names will not catch a missing hook.

---

## 4. When *not* to add rumble

Leaving a moment silent is often the better design choice:

- **Every footstep (walk, run, roll):** causes rapid Pacinian adaptation and turns the controller into buzzing noise. Only signal surface *changes* if enabled.
- **Distant enemies or off-screen events:** breaks cause and effect. Gate by proximity and player state.
- **Climbing, vine crawling, ladders, swimming:** repetitive motion with no new information. Set `RENHDRUM_FX_STATE_HANDS_BUSY` so `SWEEP` stays quiet.
- **Held posture buttons on adaptive triggers:** never put stiff resistance on Z-targeting or holding a shield up; it tires the index finger. Reserve triggers for short pulls (bow, Hookshot) or one-shot kicks (shield block `RENHDRUM_INTENT_KNOCK`).
- **Menus, dialogs, loading screens, and instruments:** always send `RENHDRUM_FX_STATE_SUSPEND` + `RENHDRUM_INTENT_MENU` / `RENHDRUM_INTENT_QUIET`. Keep button presses crisp.
- **Raw audio-to-haptics in cutscenes:** vibrates with music and speech. Stay quiet for most of a cutscene, or cue 1–3 authored beats only.
- **Continuous thick ambient beds:** constant wind, waterfall, or crowd beds cause fatigue. Either use a brief transition accent (a few seconds) or tie rain strictly to near-player rain audio so going under a roof stops it immediately.
- **Small repetitive pickups (rupees, tiny hearts):** route a light chime to the controller speaker instead of vibrating the grips.
- **Moments the game already rumbles well:** in TotK, hand testing removed Ultrahand grab/bond, Fuse bond, sky-island landing, eating/drinking, pickup fanfares, lightning, swimming, and puddles — and left Ascend untouched on native HD Rumble.

---

## 5. Worked examples: TotK and OoT

### TotK (`totk-pc-recomp`, game version 1.4.3)

Hand-tested on **DualSense** over USB and Bluetooth (verified in playtests; other controllers are code- and script-checked only — Experimental, feedback welcome). The TotK build keeps all native HD Rumble intact and layers sound-driven DualSense touch haptics (`totk_touch.c`, 224 entries storing only measured `RenHdcTouchInfo` numbers — no game audio) plus `renhdrum_fx_*` fallbacks for other controllers (`totk_fx.c`).

Levels below are linear `fixed` amplitudes on `touch_hit` (`0.3981` = `-8 dB`, `0.2239` = `-13 dB`, `0.1585` = `-16 dB`, `0.1000` = `-20 dB`, `0.0501` = `-26 dB`), read from `totk_touch.c` and `totk_fx.c`.

| Situation | Signal | DualSense | Other pads (`rh_fx_play_others`) | Trigger / notes |
|---|---|---|---|---|
| Bow draw & release | Action verbs `58` / `59` / `205` | Native body rumble | Native body rumble | R2 `RENHDRUM_ITEM_BOW` by pull depth |
| Shield block | `Guard_*` (28 material variants) + rising verb `160` / `151` / `162` | `0.2239` (`-13 dB`), `460 ms`, `100 ms` gate, requires `guard_recent` | `SNAP` `0.28`, `40 ms` delay, `150 ms` gate | L2 `RENHDRUM_INTENT_KNOCK` (`0.85` / `1.0` heavy); does not yield to native rumble |
| Zonai shield (flame / cannon) | Raise verb + `SpObj_*` audio timestamps | Native body rumble | Native body rumble | R2 `ENGINE` (flame) / `KNOCK` (cannon) |
| Zonai vehicle | Action verbs `25` / `199` / `48` | Native body rumble | Native body rumble | R2 `RENHDRUM_INTENT_ENGINE` |
| Paraglider opens | `Pl_Parashawl_Equip00/02/04` | `0.1585` (`-16 dB`), `400 ms` (gliding stays quiet) | `THUD` `0.15` then `TAP` `0.07` at `110 ms` | Matched envelope correlation `0.93–0.96` in simulation |
| Recall start & end | `Modoreco_Start_00`, `Modoreco_Reverse_End_00` | `0.1585` (`-16 dB`), `400 ms` | `SHIMMER` `0.15`, `300 ms` gate | Short gate lets both start and end play |
| Horse spurs | `Pl_HorseSpurs*`, `Pl_HorseWldSpurs*` | Speaker cue + 3 `TAP` `0.35` L-R-L | 3 `TAP` `0.35` L-R-L (`1000 ms` gate) | Mirrors OoT Epona pattern |
| Broken weapon / shield | `Weapon_Broken`, `Weapon_Shield_{Metal,Wood}_GuardBroken` | `0.1585` (`-16 dB`), `460 ms`, near only, yields to native rumble | `SNAP` `0.28`, `40 ms` delay, `500 ms` gate | Yields if game rumbles within `-100..+150 ms` |
| Player frozen | `Player_FrozenStart` | `0.1585` (`-16 dB`), `460 ms`, yields to native rumble | `SNAP` `0.28`, `40 ms` delay, `1000 ms` gate | Not yet encountered in live playtest |
| Charge attack step | `NSword_Charge_Lv1` | `0.1000` (`-20 dB`), `400 ms`, yields to native rumble; **silent while holding** | `TAP` `0.25`, `40 ms` delay, `150 ms` gate | One pulse per charge tier |
| Shallow water wading | `Fol_Pl_WaterMove_{Ankle,Knee}_*` | `0.0501` (`-26 dB`), `80 ms`, `>= 350 ms` gap | Quiet | Suppressed within `350 ms` of water entry |
| Entering water (low) | `Fol_Pl_WaterIn_*`, `Water_In_DiveHight_*` | `0.1585` (`-16 dB`), `460 ms` | `THUD` `0.15`, `40 ms` delay, `500 ms` gate | Used when game sends no native rumble |
| High dive into water | Same sound + native rumble in `-100..+150 ms` | Keeps native rumble + `0.3162` (`-10 dB`) up to `1500 ms` | Native rumble only | Adds a second voice if native arrives after start |
| Bombs | `SE_BM_EXPLODE`, `SpObj_TimerBomb_Explode`, `VolcanicBomb_Explosion` | Scaled by `near / 0.7071` (silent `< 0.1`), `120 ms` merge gap | `THUD` `0.35`, `40 ms` delay, `300 ms` gate | Near-gated |
| Elemental gem / jelly blasts | `Chemical_{Fire,Ice,Elec,Water}_Huge`, `ChuchuJelly_*Effect_{L,M,S}` | Shaped envelopes (below), scaled by measured loudness | `SLAM` / `CRACK` / `BUZZ` / `SPLASH` (`300 ms` gate) | `300 ms` merge gap for jelly/opal; `120 ms` for gem/bomb |
| Rocket (bow vs shield) | `SpObjRocket_RadiateEnergyMoveStart` + `bow_recent` / `guard_recent` | Bow: `0.3981`, `160 ms` punch · Shield: `0.3981`, `600 ms` deep push | Bow: `THUD` `0.35` · Shield: `RUMBLE_DEEP` `0.40` | Ignored if `near < 0.5` or neither bow nor guard |
| Shield surf jump / land | `*_Pl_SurfJump_*`, `*_Pl_SurfLand_*` | `0.4467`, `300 ms` (`SurfFast` loop stayed unseen in playtests) | `THUD` `0.15`, `40 ms` delay, `300 ms` gate | Steady slide stays quiet |
| Rain | `Env_Rain_Near_03` (`near / 0.72`, silent `< 0.15` or stale `> 300 ms`) | Random `TAP` droplets (`30–110 ms` spacing by weather) | Same droplets | Stops automatically under roofs; yields `300 ms` to hits/native |
| Battery low | `SpObj_BatteryLow` | `DOUBLE_TAP` `0.15` (`10 s` gate) | `DOUBLE_TAP` `0.15` (`10 s` gate) | Speaker always allowed (`gain = 1`) |
| Enemy hit | `Hit_Enemy_` | Native rumble kept; sound added to speaker (`near >= 0.35`) | Native rumble only | Speaker opens on lower native threshold (`0.05`) |
| Ascend | `Toreroof_*` | Native rumble untouched | Native rumble untouched | Kept native after playtesting |

**Elemental blast shapes in TotK (hand-verified distinguishable on DualSense):**

Reference level is `-8 dB` (`0.3981`). Smaller jelly cores scale from measured loudness relative to the same-element gem (`Opal` scales against the mean of the three gems). Smoke and muddle flowers stay silent.

| Element | Envelope shape | Center freq (gem) | Gem | Core L | Core M | Core S |
|---|---|---:|---:|---:|---:|---:|
| Fire | Full punch to `420 ms`, linear decay to `1200 ms` | `60 Hz` | `0.3981` (`1.00×`) | `0.3645` (`0.92×`) | `0.3367` (`0.85×`) | `0.2215` (`0.56×`) |
| Ice | Full `0–110 ms`, then 4 brittle shards (`150/205/275/360 ms`), cut `400 ms` | `145 Hz` (`93–106` cores) | `0.3981` (`1.00×`) | `0.3952` (`0.99×`) | `0.2810` (`0.71×`) | `0.2279` (`0.57×`) |
| Electric | 12 irregular crackle bursts across `0–680 ms` | `200 Hz` (`87–98` cores) | `0.3981` (`1.00×`) | `0.3981` (`1.00×`) | `0.2893` (`0.73×`) | `0.2429` (`0.61×`) |
| Water (Opal) | Swell `0–160 ms` (`min(1, t/60)`), linear decay to `600 ms` | `125 Hz` | `0.2242` (`0.56×`) | — | — | — |

Rocket shapes use the same `0.3981` peak: bow holds `1.0` to `60 ms` and decays linearly to `160 ms` (speaker fades over `200 ms` starting at `250 ms`); shield ramps `0.45 -> 1.0` over `90 ms`, holds to `220 ms`, and decays to `600 ms` (speaker fades over `200 ms` starting at `700 ms`).

*Dropped after TotK playtests:* Ultrahand grab/bond, Fuse bond, sky-island landing, eating/drinking, pickup fanfare, lightning accents, swimming, and puddles.

### OoT (Longshot `v4.1.0-renhdrum-0.8.0` and `rh3`)

Longshot runs on Windows 11 and was played through on DualSense; Xbox / DualShock 4 / Xbox 360 two-motor pads and Switch 2 Pro paths are Experimental where not hand-tested. Because OoT sends little native rumble, the profile fills key actions with `TriggerDirector` items (`OOT_TRIG_ITEM_RULES`) and `renhdrum_fx_*` effects:

| Situation | Signal / item code | Rumble / FX | Trigger / speaker |
|---|---|---|---|
| Slingshot / bow / elemental arrows | Item `0x04`, `0x1E`, `0x2E`, `0x2F`, `0x30` | Bow draw / release (`Bow_Draw`, `Bow_Release`, `SlingShot`) | R2 `RENHDRUM_ITEM_BOW` (`TENSION`, release on shot) |
| Hookshot / Longshot | Item `0x05`, `0x06` | Chain pull & fire (optional **Softer hookshot** halves body rumble) | R2 `RENHDRUM_ITEM_AIM_TOOL` (`TWO_STAGE`, deep fire `>= 0.95`, optional cancel-on-release) |
| Megaton Hammer | Item `0x07` | Heavy body slam (`Land_Strong` / `SLAM`) | R2 `RENHDRUM_ITEM_HEAVY` (`CHARGE`, `IMPACT` at rumble `> 0.06` + quake `>= 450 ms`) |
| Din's Fire | Item `0x0A` | Spell rumble | R2 `RENHDRUM_ITEM_SPELL` (`ENGINE_ROUGH`, follows game rumble) |
| Shield block / break | `Player_Hit_Guard`, `GuardBreak_Shield` | Wood guard ~`149 ms` / break cue | L2 short kick / release; no stiff continuous Z-targeting hold |
| Sword hit / enemy reaction | `ReactionHit_HitSword` | Played only when game stays quiet (or keeps native) | Speaker confirmation |
| Player takes damage | `ReactionHit_PlDamage` | High-priority hit | DualSense light bar red flash (`150 ms`) |
| Explosions | `Explosion` | Native rumble kept | — |
| Shallow wading | Water movement sound | `-26 dB` (`0.0501`), `80 ms`, `>= 350 ms` gap (game sends no rumble) | Quiet |
| Jumping into water | `JumpInWater` | Native game rumble (`446–460 ms`) | — |
| High falls / landings | `Land_Strong` | `LAND` by drop height | — |
| Charged attack | `ChargeAttackStart`, `AttackSwing_Charged` | Charge accent | — |
| Rain | Weather state | 4 s shower burst | — |
| Ocarina | Playing Ocarina | 5 musical notes via `renhdrum_fx_tone` | `RENHDRUM_INTENT_QUIET` releases both triggers |
| Low health (`<= 1` heart) | Health state | Optional heartbeat | DualSense light bar breathes orange |
| Menus, dialog, loading | UI state | `RENHDRUM_FX_STATE_SUSPEND` | `RENHDRUM_INTENT_MENU` releases both triggers |

*Note on speaker vs moments coupling:* in earlier builds (`totk-pc-recomp` and Longshot before the separate DualSense toggle), turning off **Game moments** could leave speaker cues playing without rumble. In the current host pattern, DualSense has its own **Game moments** toggle under **HD Haptics+** (default **On**); turning it **Off** keeps the speaker silent unless the game itself rumbles, while adaptive triggers stay active.

---

## Moments on controllers other than DualSense

1. **Do DualSense first.** Take its list of moments with the measured strength and length, and keep the strong/weak ratio between them.
2. **Author on a Switch Pro Controller.** Use a moment of the same type that the game itself rumbles as the yardstick. Make sure the low band carries enough weight, not only the high band. Try two or three variants by hand, then keep one.
3. **Translate, do not re-author.** Map the same moment set to other controllers using each family's output path:

| Controller | How moments translate | Status |
|---|---|---|
| Xbox One / Series | Rotating motors: low band passes; high band passes only for kinds `35` and above or when OR'd with `RENHDRUM_FX_MOMENT`. | Code-checked; not hand-tested |
| Steam Controller 2026 | Same patterns through `RH_FX_STEAM`. | Not hand-tested |
| Joy-Con, Switch 2 Pro | Same patterns. | Not measured for moments |
| Joy-Con 2 | No effects path yet. | Unsupported for moments |

4. **Five built-in patterns.** `MOMENT_CHARGE`, `MOMENT_SPLASH`, `MOMENT_CLOTH`, `MOMENT_BLAST`, and `MOMENT_FIRE` are ready to use; strength `1.0` is the tuned level. See the full kind table in [hd-haptics-plus.md](hd-haptics-plus.md#one-shot-kinds-renhdrum_fx_-ids-fixed-new-ones-only-appended).
5. **Water.** Play one splash when the player enters, then stay quiet; do not rumble on each wading step.
6. **Be explicit about hardware testing.** If nobody has held that controller, write "not hand-tested".

---

## 6. Community example: `dkb-pc-recomp` PR #834

For another example of mapping player actions to triggers in a different game, see [`dkb-pc-recomp` PR #834](https://github.com/Lucas-blip-png/dkb-pc-recomp/pull/834) by `wazerxo`, which adds adaptive triggers that react to Donkey Kong's actions. **Status: merged** on 29 December 2026. I only link to it as a design reference; check the pull request directly for its license and current state.

---

## 7. Complete compilable C example

This standalone C11 example creates an effects block, trigger director, and sound table, gates a bow draw and a native-suppressed hit accent, mixes one 5 ms frame, forwards any trigger kick, and cleans up. Compile-check it against `include/renhdrum.h`:

```sh
clang -std=c11 -Wall -Wextra -Werror -fsyntax-only -Iinclude profile_example.c
```

```c
#include <stdbool.h>
#include <stdint.h>
#include <stddef.h>
#include "renhdrum.h"

typedef struct GameProfile {
    RenHdcFx *fx;
    RenHdcTriggerDirector *dir;
    RenHdcSoundTable *sounds;
    uint32_t last_native_ms;
} GameProfile;

static bool native_rumble_recent(const GameProfile *p, uint32_t now_ms) {
    return p->last_native_ms != 0u &&
           now_ms >= p->last_native_ms &&
           (now_ms - p->last_native_ms) < 100u;
}

static bool profile_init(GameProfile *p) {
    p->last_native_ms = 0u;
    p->fx = renhdrum_fx_create(RENHDRUM_FAMILY_DUALSENSE);
    p->dir = renhdrum_trigger_director_create();
    p->sounds = renhdrum_sound_table_create();
    if (!p->fx || !p->dir || !p->sounds) {
        renhdrum_fx_destroy(p->fx);
        renhdrum_trigger_director_destroy(p->dir);
        renhdrum_sound_table_destroy(p->sounds);
        p->fx = NULL;
        p->dir = NULL;
        p->sounds = NULL;
        return false;
    }

    (void)renhdrum_trigger_director_set_item_rules(
        p->dir,
        "# Equipped item code -> trigger behavior\n"
        "0x1E=BOW\n"
        "0x05=AIM_TOOL\n"
        "0x07=HEAVY\n"
    );
    (void)renhdrum_trigger_director_set_strength(p->dir, 100);

    (void)renhdrum_sound_table_set_rules(
        p->sounds,
        "# Longest prefix wins; keep music and explosions on main speakers\n"
        "Weapon_Bow_=WEAPON\n"
        "Weapon_Bow_Bgm=NONE\n"
        "Hit_Enemy_=HIT\n"
        "SE_BM_EXPLODE=NONE\n"
    );
    return true;
}

static void profile_tick_5ms(
    GameProfile *p,
    uint32_t now_ms,
    bool in_menu,
    bool climbing,
    int32_t item_code,
    float r2_pull,
    bool sword_hit_near,
    bool shield_block_near,
    const RenHdSideSample *game_l,
    const RenHdSideSample *game_r,
    RenHdSideSample *out_l,
    RenHdSideSample *out_r,
    uint8_t out_l2[11],
    uint8_t out_r2[11],
    bool *send_l2,
    bool *send_r2
) {
    /* Track native rumble above the 0.12 suppression threshold. */
    float native_peak = 0.0f;
    if (game_l) {
        if (game_l->amp_low > native_peak) native_peak = game_l->amp_low;
        if (game_l->amp_high > native_peak) native_peak = game_l->amp_high;
    }
    if (game_r) {
        if (game_r->amp_low > native_peak) native_peak = game_r->amp_low;
        if (game_r->amp_high > native_peak) native_peak = game_r->amp_high;
    }
    if (native_peak > 0.12f) {
        p->last_native_ms = now_ms;
    }

    /* 1. Report player state every tick; menus silence everything. */
    uint32_t state = 0u;
    if (in_menu) state |= RENHDRUM_FX_STATE_SUSPEND | RENHDRUM_FX_STATE_HARD_MUTE;
    if (climbing) state |= RENHDRUM_FX_STATE_HANDS_BUSY;
    (void)renhdrum_fx_state(p->fx, state, now_ms);

    if (in_menu) {
        renhdrum_trigger_director_intent(p->dir, 0u, RENHDRUM_INTENT_MENU, 0.0f, now_ms);
        renhdrum_trigger_director_intent(p->dir, 1u, RENHDRUM_INTENT_MENU, 0.0f, now_ms);
    } else {
        /* 2. Equipped item drives R2; L2 gets one-shot knock on shield blocks. */
        renhdrum_trigger_director_item_by_code(p->dir, 1u, item_code);
        renhdrum_trigger_director_pull(p->dir, 1u, r2_pull, now_ms);

        /* 3. Add a hit accent only when the game stayed quiet and cooldown passed. */
        if (sword_hit_near && !native_rumble_recent(p, now_ms)) {
            if (renhdrum_fx_gate(p->fx, 1u, 150u, now_ms) == 1) {
                (void)renhdrum_fx_play(p->fx, RENHDRUM_FX_HIT_DEALT, 0.30f, 0.3f, 0.4f, now_ms);
            }
        }

        /* 4. Shield block: crisp push-back on L2 without stiff sustained hold. */
        if (shield_block_near && renhdrum_fx_gate(p->fx, 2u, 100u, now_ms) == 1) {
            renhdrum_trigger_director_intent(p->dir, 0u, RENHDRUM_INTENT_KNOCK, 0.85f, now_ms);
        }
    }

    /* 5. Mix effects with native rumble for the controller body. */
    (void)renhdrum_fx_mix(p->fx, now_ms, game_l, game_r, out_l, out_r);

    /* 6. Forward short trigger kicks from body effects into the director. */
    for (uint8_t side = 0u; side < 2u; ++side) {
        float kick = 0.0f;
        if (renhdrum_fx_take_trigger_pulse(p->fx, side, now_ms, &kick) == 1) {
            renhdrum_trigger_director_intent(p->dir, side, RENHDRUM_INTENT_IMPACT, kick, now_ms);
        }
    }

    /* 7. Poll 11-byte DualSense trigger commands (1 = send, 0 = fall back to Tier 1). */
    *send_l2 = (renhdrum_trigger_director_tick(p->dir, 0u, now_ms, out_l2) == 1);
    *send_r2 = (renhdrum_trigger_director_tick(p->dir, 1u, now_ms, out_r2) == 1);
}

static void profile_shutdown(GameProfile *p) {
    renhdrum_fx_destroy(p->fx);
    renhdrum_trigger_director_destroy(p->dir);
    renhdrum_sound_table_destroy(p->sounds);
    p->fx = NULL;
    p->dir = NULL;
    p->sounds = NULL;
}

int main(void) {
    GameProfile p;
    if (!profile_init(&p)) return 1;

    RenHdSideSample silence = {0.0f, 0.0f, 0.0f, 0.0f};
    RenHdSideSample out_l = silence, out_r = silence;
    uint8_t l2[11] = {0}, r2[11] = {0};
    bool send_l2 = false, send_r2 = false;

    profile_tick_5ms(
        &p, 1000u, false, false, 0x1E, 0.65f, true, false,
        &silence, &silence, &out_l, &out_r, l2, r2, &send_l2, &send_r2
    );

    profile_shutdown(&p);
    return 0;
}
```
