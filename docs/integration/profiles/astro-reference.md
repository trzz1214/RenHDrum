# Astro Bot Reference Haptic Profile (HD Haptics+)

This document maps the 22 tactile archetypes from the *Astro Bot* (PS5, 2024) and *Astro's Playroom* (PS5, 2020) reference taxonomy to RenHDrum constants, priority buses, amplitude caps, and cooldowns. It serves as the shared lookup table for per-game HD Haptics+ profiles.

Game-specific event columns (`OoT event`, `TotK event`, `MKW event`) name the moment each archetype is meant for; `-` means none on purpose or no known signal. They are a plan for the profiles, not a list of what a build already ships.

## Footsteps and Shield Slide

`integrations/recomp-c/surface/rh_surface.h` holds the shared rules (plain C, no controller access):

- **Footsteps**: off by default. When on, only a change of ground is felt: the new ground must hold for two steps, then exactly two steps vibrate (peak 0.08 walking, 0.12 running, at least 250 ms apart, on the side of the foot), with 2 s of rest between two changes. It tells the player that the floor is different now.
- **Shield slide**: on by default. Felt only while the shield touches the ground, as the ground's own effect at peak 0.15 for 3 s, then fading to silence over 2 s. Landing or a new ground starts it again. It tells the player that the shield touched down, and on what.
- Both stay silent for unknown ground, and for 100 ms after the game's own rumble goes above 0.12.

## Priority Buses and Guardrails

Adapted from the 4-bus PlayStation Studios / Insomniac (GDC 2024) hierarchy and Wwise Motion limiter baseline (threshold `0 dB`, ratio `10:1`, look-ahead `10 ms`, release `100 ms`):

- **P0 (`BUS_P0_EXEMPT`)**: Critical UI, safety, mute overrides (`RENHDRUM_FX_STATE_SUSPEND`, `RENHDRUM_FX_STATE_HARD_MUTE`), and trigger watchdog reset (`300-350 ms`). Never ducked.
- **P1 (`BUS_P1_HERO_IMPACT`)**: Heavy impacts, slams, weapon detents, damage taken. Ducks P2 by `-18 to -25 dB` and P3 by `-40 to -96 dB`.
- **P2 (`BUS_P2_MECHANIC`)**: Active mechanics, bow draw, pulling/tugging, spring coils, jetpack/vacuum thrust, light taps. Ducks P3 by `-12 dB`.
- **P3 (`BUS_P3_AMBIENT_SURFACE`)**: Footsteps, rain, hail, wind, underwater bed. Hard ceiling `<= 0.18-0.25` normalized VCA amplitude (with `SURF_MUD_THICK` capped at `<= 0.30`).

All DualSense output uses official adaptive trigger opcodes (`0x05` Off, `0x21` Feedback, `0x25` Weapon, `0x26` Vibration). Unofficial opcodes (`0x22`, `0x23`, `0x27`) and legacy unprotected opcodes (`0x01`, `0x02`, `0x06`) are forbidden.

## Archetype Mapping Table

Where a single `SURF_*` archetype has no exact RenHDrum constant, the column records `none` and fallback options appear in the notes below.

| Archetype | RenHDrum constant | Material | Priority | Cap | Cooldown | OoT event | TotK event | MKW event |
|---|---|---|---|---|---|---|---|---|
| `SURF_ICE_SKATE` | `RENHDRUM_FX_STEP_ICE` | ice | P3 | VCA <= 0.15 | 180 ms (glide: continuous) | ground changes to ice; shield slide | shield slide | - |
| `SURF_GLASS_STEP` | `none` | glass | P3 | VCA <= 0.18 | 180 ms | - | - | - |
| `SURF_METAL_GRATE` | `RENHDRUM_FX_STEP_METAL` | metal | P3 | VCA <= 0.18 | 180 ms | ground changes to metal | ground changes to metal | - |
| `SURF_SAND_DRY` | `RENHDRUM_FX_STEP_SAND` | sand | P3 | VCA <= 0.18 | 180 ms | ground changes to sand | ground changes to sand (`Mt_Sand*`) | - |
| `SURF_MUD_THICK` | `RENHDRUM_FX_STEP_MUD` | mud | P3 | VCA <= 0.30; optional 0x21 str 1-2 | 180 ms | ground changes to dirt / mud | ground changes to soil (`Mt_Soil*`, `Mt_GrassWithMud*`) | - |
| `SURF_GRASS_LEAVES` | `RENHDRUM_FX_STEP_GRASS` | grass | P3 | VCA <= 0.15 | 180 ms | ground changes to grass | ground changes to grass (`Mt_Grass*`) | - |
| `SURF_SNOW_CRUNCH` | `RENHDRUM_FX_STEP_SNOW` | snow | P3 | VCA <= 0.18 | 180 ms | - | ground changes to snow | - |
| `SURF_WATER_SPLASH` | `RENHDRUM_FX_STEP_WATER` | water | P3 | VCA <= 0.20 | 180 ms | - | - | - |
| `SURF_WOOD_HOLLOW` | `RENHDRUM_FX_STEP_WOOD` | wood | P3 | VCA <= 0.18 | 180 ms | ground changes to wood | ground changes to wood (`Mt_Wood*`) | - |
| `SURF_PLASTIC_HARD` | `none` | plastic | P3 | VCA <= 0.15 | 180 ms | - | - | - |
| `SURF_SPONGE_SOAK` | `none` | sponge | P3 | VCA <= 0.25; 0x21 str 2-6 when saturated | 200 ms | - | - | - |
| `ENV_WIND_GUST` | `RENHDRUM_FX_LOOP_WIND` | - | P3 | VCA <= 0.25 | continuous | wind areas | paraglider opens | - |
| `ENV_RAIN_HAIL` | `RENHDRUM_FX_LOOP_RAIN` | - | P3 | VCA <= 0.20 | continuous | rain starts | rain starts | - |
| `ENV_UNDERWATER` | `RENHDRUM_FX_LOOP_WATER_PRESSURE` | - | P3 | VCA <= 0.12 | continuous | - | - | - |
| `ENV_PULL_TUG` | `RENHDRUM_FX_LOOP_TENSION` | - | P2 | 0x21 str 2-6, duration < 2 s | 100 ms | Hookshot pull | - | - |
| `IMP_LIGHT_TAP` | `RENHDRUM_FX_IMP_LIGHT_TAP` | - | P2 | VCA <= 0.40 | 60 ms | rupee, small heal | light tap | landing after a real jump |
| `IMP_HEAVY_SLAM` | `RENHDRUM_FX_SLAM` | - | P1 | VCA <= 1.00; optional 0x25 kick 60-90 ms | 80 ms | hammer, boss hits | - | wall crash, shell hit |
| `TRG_BOW_TENSION` | `RENHDRUM_XTRG_BOW_TENSION` | - | P2 | 0x21 str 1-5 (rest pocket 2-3 at zones 8-9); Xbox 25% | 50 ms | bow, slingshot | bow | - |
| `TRG_CONTINUOUS_GRIP` | `RENHDRUM_XTRG_CONTINUOUS_GRIP` | - | P2 | 0x21 str <= 4/8 (hard cap 5/8); Xbox 10%, 2 s decay | 50 ms | - | - | - |
| `TRG_WEAPON_DETENT` | `RENHDRUM_XTRG_WEAPON_DETENT` | - | P1 | 0x25 str 4-6; Xbox 60% for 25 ms | 80 ms | - | - | - |
| `TRG_JETPACK_VACUUM` | `RENHDRUM_XTRG_JETPACK_VACUUM` | - | P2 | 0x26 amp 2-5, 3 s soft duck (-3 to -6 dB); Xbox 12% | 50 ms | - | Zonai vehicle | throttle (`RENHDRUM_ITEM_KART`) |
| `TRG_SPRING_COIL` | `RENHDRUM_XTRG_SPRING_COIL` | - | P2 | 0x21 str 2-6 -> 0x05 release; Xbox 15% | 80 ms | - | - | - |

## DualSense and Layer Companion Constants

- **`SURF_ICE_SKATE`**: Use `RENHDRUM_FX_STEP_ICE` for discrete steps and `RENHDRUM_FX_LOOP_ICE_SLIDE` for sustained sliding/skating.
- **`SURF_WATER_SPLASH`**: Use `RENHDRUM_FX_STEP_WATER` for shallow footsteps, `RENHDRUM_FX_LOOP_WADE` for continuous wading, and `RENHDRUM_FX_SPLASH` for water entry.
- **`ENV_RAIN_HAIL`**: Use `RENHDRUM_FX_LOOP_RAIN` for rain and `RENHDRUM_FX_LOOP_HAIL` for hail (separate continuous layer).
- **`ENV_UNDERWATER`**: Pair `RENHDRUM_FX_LOOP_WATER_PRESSURE` with `RENHDRUM_FX_STATE_UNDERWATER` so high-band texture is muffled.
- **`ENV_PULL_TUG`**: Pair `RENHDRUM_FX_LOOP_TENSION` with `RENHDRUM_FX_CHAIN_PULL` and `RENHDRUM_FX_SNAP` on release.
- **`TRG_*` on DualSense**: Map to trigger director intents via `renhdrum_trigger_director_intent`:
  - `TRG_BOW_TENSION` -> `RENHDRUM_INTENT_DRAW`
  - `TRG_CONTINUOUS_GRIP` -> `RENHDRUM_INTENT_CHARGE`
  - `TRG_WEAPON_DETENT` -> `RENHDRUM_INTENT_AIM` / `RENHDRUM_INTENT_FIRE`
  - `TRG_JETPACK_VACUUM` -> `RENHDRUM_INTENT_ENGINE`
  - `TRG_SPRING_COIL` -> `0x21` progressive ramp to `0x05` release (no dedicated single intent constant yet)
- **Additional surface constant**: `RENHDRUM_FX_STEP_STONE` (id 33) exists in RenHDrum even though the Astro Bot reference table does not define a separate stone archetype.
- **Fallback hints for `none` entries**: `SURF_GLASS_STEP` can temporarily approximate with `RENHDRUM_FX_STEP_ICE` or `RENHDRUM_FX_TAP`; `SURF_PLASTIC_HARD` with `RENHDRUM_FX_TAP`; `SURF_SPONGE_SOAK` with `RENHDRUM_FX_STEP_MUD` (wet) or `RENHDRUM_FX_STEP_WATER` (splash).

## Key Measurement Notes and Limitations

- **Hail reference**: Hail has **no measured** reference sample; any synthesized hail layer (`RENHDRUM_FX_LOOP_HAIL`) is an approximation derived from sparse micro-transient parameters (3-8 ms pings, 200-450 Hz VCA).
- **DualSense trigger rumble (`0x26`)**: The operating window of `0x26` at `18-36 Hz`, amplitude 1-4, start position 2 or later is **unverified** on physical hardware in this repo. Existing DualSense trigger presets that fall outside `18-36 Hz` (for example rapid-fire, ABS braking, wheel slip, and impacts) are left unchanged until hardware verification.
- **Low sub-bass band**: Energy at `20-35 Hz` is **not used yet**; current DualSense synthesis anchors the body band above the VCM resonance region (40-100 Hz, peak 54-66 Hz).
- **No copyrighted assets**: Only measured frequency bands, durations, envelopes, and numeric caps from the reference specification are recorded here; no raw waveform sequences or game audio are copied.

## Acoustic / VCA Band Targets (Summary)

| Band | Frequency | Role |
|---|---|---|
| Primary VCM resonance | 54-66 Hz (60 Hz +/- 6 Hz) | Tactile punch peak (DualSense GDC 2024 reference) |
| Golden body band | 40-100 Hz | Weight, slam, sub-impact |
| Mid-texture band | 100-250 Hz | Grain, rumble body, scraping |
| Fine transient band | 400-600 Hz | Short crisp clicks (metal, glass, ice etch) |
| VCA hard LPF | 1000 Hz | Prevent chassis turning into a muddy speaker |
| Speaker HPF | 300-400 Hz (active 400 Hz-6 kHz) | Cross-modal material clicks; onset skew <= 10-15 ms |
| Sub-bass (unused) | 20-35 Hz | Energy at 20-35 Hz is not used yet |

## See Also

- [HD Haptics+ Integration Guide, section 7](../hd-haptics-plus.md#7-synthesized-effects-renhdrum_fx_)
- [C ABI Reference, section 5g](../c-abi-reference.md#5g-synthesized-effects-renhdcfx-v080)
