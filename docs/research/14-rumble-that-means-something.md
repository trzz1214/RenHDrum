# Monograph 14: Rumble That Means Something

Hardware resolution does not automatically make vibration feel better. A controller with wide-band voice-coil actuators can still feel tiring, muddy, or artificial if every step, menu tick, and distant sound triggers the motors. This monograph sets out the restraint-first design rules used in RenHDrum's optional effects layer (`renhdrum_fx_*`): which moments earn vibration, what to leave silent, how to protect the player's hands, and which ideas were tried in real game builds and then dropped.

Throughout this monograph, published console-design facts and physiology references are separated from engineering rules inferred from them. Practical lessons come from two real PC recompilation integrations: *Ocarina of Time* (Longshot) and TotK (`totk-pc-recomp`).

---

## 1. Why Less Rumble Feels Better

### 1.1 Console Precedents

- **Gameplay meaning (N64 Rumble Pak, 1997):** *Star Fox 64* was the first N64 game shipped with the Rumble Pak. In *Ocarina of Time*, Nintendo turned vibration into a mechanic through the **Stone of Agony**, signaling hidden grottos (on 3DS, without rumble hardware, it became the audio *Shard of Agony*).
- **Texture and restraint (Switch HD Rumble, 2017–2025):** Shinya Takahashi (Nintendo EPD, Japan Expo 2017) highlighted subtle tactile cues such as ice cubes and marbles in *1-2-Switch* or landing on metal plates in *Super Mario Odyssey*. *Super Mario Bros. Wonder* (2023) modulated frequency to play musical notes on note blocks. For Switch 2 HD Rumble 2 (2025), Kouichi Kawamoto (*Ask the Developer Vol. 16*) noted stronger, faster actuators that widened the dynamic range limited by the original Joy-Con.
- **Pacing and priority (PS5 DualSense):** In interviews on *Astro's Playroom*, Nicolas Doucet (Team Asobi) stressed contrast—peaks paired with moments that give relief (*"calms you down"*)—and ducking minor cues such as grass or rain whenever a larger event hits. *Returnal* separated **Immersion** from **Communication** (distinct pulses for ready abilities and a two-stage L2 trigger). *Ratchet & Clank: Rift Apart* used very short crisp pulses, and *Death Stranding* tied trigger resistance to a core balance mechanic rather than generic button presses.

### 1.2 Sensory Fatigue and Ergonomics

- **Adaptation:** Continuous high-frequency vibration adapts the **Pacinian corpuscles** in human skin, dulling sensitivity to later impacts (PMC/NIH review; Hollins et al.).
- **Moderate strength wins:** Razer/WYVRN warn that constant rumble turns into *background noise* and sensory fatigue. Immersion notes that users prefer more restrained amplitudes in long sessions than at demo strength.
- **Short, causal cues:** Both Apple's Human Interface Guidelines and Meta's Horizon OS haptics guide recommend brief transient pulses tied cleanly to clear causes, avoiding prolonged buzzing and always exposing a user control to adjust or turn them off.
- **Trigger fatigue:** Repeatedly pulling stiff adaptive triggers on one index finger causes strain and RSI risk (Aalto University thesis, 2025). Platform holders provide global **Vibration Intensity** and **Trigger Effect Intensity** controls for this reason.

---

## 2. Core Design Rules

These engineering rules are inferred from the evidence above and guide RenHDrum's optional effects profiles (see [Haptic profiles](../integration/haptic-profiles.md) for the C ABI):

### 2.1 Three-Tier Priority with Ducking

| Tier | Role | Typical Strength | Rule |
|---|---|---|---|
| **Tier 3** | Climax, player damage, boss roar, heavy impact | `0.75–1.00` | Cuts Tier 1 to `0.0`; compresses Tier 2 to `<= 0.25`. |
| **Tier 2** | Meaningful gameplay event (guard, bow, hookshot, sword clash) | `0.25–0.60`, `20–120 ms` | Cuts Tier 1 to `0.0`. |
| **Tier 1** | Brief environment accent (transition, sparse thunder burst) | `<= 0.15` | Off by default, or sparse burst only; never a constant drone. |

### 2.2 Quiet Budget

Aim to keep **60–80% of play time at `0.0`**. Silence is what makes a hit, a shield parry, or a boss slam stand out. Without quiet stretches, every event competes for the same tired sensory floor.

### 2.3 Adaptive Trigger Guardrails

- Never place stiff resistance starting at position `0` on a button the player holds for long stretches (such as lock-on or holding a shield).
- Always leave a **rest pocket** near the end of trigger travel.
- Release triggers immediately (`0x05` / Off) when entering menus, dialogue, cutscenes, instrument play, or losing window focus.
- Always respect the player's global **Vibration strength** and **Trigger strength** controls.

### 2.4 Controller Speaker and Lightbar

- **Speaker:** short, punctual highlights only (alerts, opening a chest, bow twang). No music, no voice lines, no continuous ambient beds, and never alter the TV audio stream. See [Speaker follows rumble](../integration/speaker-follows-rumble.md).
- **Lightbar:** passive peripheral cues only (low-health pulse, brief spell flash). Players should never have to look down at the controller.

---

## 3. Case Study: What to Keep and What to Drop (Ocarina of Time)

When planning optional effects for *Ocarina of Time* (a game with a small shared rumble bank), I separated candidate events into an explicit **Allowlist** of 12 high-meaning moments and a **Denylist** of 8 noisy groups.

### 3.1 Allowlist (12 Moments)

| # | Event | Tier | Why It Earns Vibration | Trigger Use |
|---:|---|---|---|---|
| 1 | Stone of Agony | T2 | Original N64 secret-finding mechanic | None |
| 2 | Shield guard | T2 | Confirms a blocked hit | Short L2 kick (no sustained lock) |
| 3 | Link takes damage | T3 | Survival warning, directional L/R | None |
| 4 | Bow / slingshot | T2 | Draw tension and release snap | Light linear R2 with rest pocket |
| 5 | Hookshot / Longshot | T2 | Distinguishes aim, fire, and latch | Light two-stage trigger |
| 6 | Sword hit / armor deflect | T2 | Material contrast on impact | None |
| 7 | Megaton Hammer | T3 | Weight and ground shock (`55–80 Hz`) | Brief R2 resistance on swing |
| 8 | Nearby bomb / Bombchu | T3 | Distance-scaled blast | None |
| 9 | Fishing (bite and pull) | T2 | Pure tactile reaction mechanic | R2 tug matching pull |
| 10 | Epona carrot boost | T2 | Short rhythmic acceleration accent | None |
| 11 | Master Sword pull / big chest | T3 | Story climax crescendo | None |
| 12 | Boss roar / nearby rockfall / Song of Storms | T3 / T1 | Dramatic peak or brief weather shift | None |

### 3.2 Denylist (8 Groups Left Silent)

1. **Ordinary footsteps, running, and rolling** — high repetition adapts Pacinian receptors quickly.
2. **Distant enemies outside contact range** — breaks cause-and-effect clarity.
3. **Climbing ladders, vines, and crawling** — repetitive motion with no gameplay signal.
4. **Stiff held L2 during Z-targeting or shield holding** — causes finger fatigue and RSI risk.
5. **Menus, dialogue boxes, and Ocarina notes** — require clean button precision (mute all).
6. **Continuous ambient rain, wind, and waterfalls** — creates sensory fatigue and masks gameplay cues.
7. **Raw audio-to-haptics during cutscenes** — shakes to background music and spoken dialogue.
8. **Frequent small pickups (Rupees, hearts)** — handled cleanly by brief sound cues rather than body rumble.

---

## 4. General Lessons from Two Real Integrations

Moving from design notes to real game builds surfaced seven practical rules:

1. **Audit real rumble calls, not just sound names.** Hand-picked sound tables always miss events. In *Ocarina of Time*, playtesting caught a floor switch (`34 ms` before rumble), a shutter door (`254 ms` before rumble—beyond the old `150 ms` gate), a locked room cue (`119 ms` before rumble), and cutscenes. Log every native rumble call with the nearest sound start within `400 ms` and leave nothing unexplained.
2. **Measure whether a game's native rumble is authored or generic.** Compare correlation of sound-and-rumble pairs against randomly mismatched pairs. When native rumble clearly tracks its own sound (benchmark: *Astro Bot* `0.34` vs. `0.05` random baseline), keep it untouched and only route matching sounds to the speaker. When native rumble sits close to random (*Ocarina of Time*: `0.15` vs. `0.09` baseline; TotK: `46` samples across `61` calls), a curated profile adds real clarity.
3. **Check whether one sound serves multiple actions.** TotK reuses the glider deploy sound for rapid dives/spins, and reuses `SpObjRocket_RadiateEnergyMoveStart` for both bow-mounted and shield-mounted rockets. Disambiguating by recent player state (bow drawn vs. shield raised within `500 ms`) identified `4/4` shield rocket launches cleanly in live logs while leaving vehicle rockets silent.
4. **Verify detection in the real game before asking for playtests.** Unit tests passed while TotK's paraglider stayed silent because `33` of `41` table entries sat inside large streamed `.bars` archives (`>= 512 KB`) that bypassed the runtime name scanner. Always confirm target names show up in a live game log before inviting a tester.
5. **Repeated sounds must not fuse into a drone.** Wading in water fires two overlapping sounds per step. After playtesting, the settled rule cuts water entry to `460 ms` and keeps each following step light (`-26 dB`, `80 ms`, at least `350 ms` apart). Note that limiting speaker bursts does not automatically limit body rumble—gate them separately.
6. **Keep speaker and body rumble paired when they tell one story.** Hearing a crisp hit from the controller speaker while the hands stay completely still feels disconnected. On DualSense with HD Haptics+ enabled, both follow the same switch (while still letting players lower or mute the speaker alone). When rumble trims a long sound early, fade the speaker tail with it (`250` or `700 ms`, then a `200 ms` fade).
7. **Always test wired USB and Bluetooth separately.** On DualSense, wired USB played game speaker clips cleanly while Bluetooth stayed silent until `renhdrum_dualsense_dsp_set_game_speaker` was added so Bluetooth `0x36` packets still carry game audio when `set_speaker(0)` mutes tapping sounds.

---

## 5. Directions Tried and Dropped (and Why)

Not every plausible idea survived real hardware testing. Keeping a record prevents repeating dead ends:

| Approach Tried | What Went Wrong | Final Decision |
|---|---|---|
| **Synthesizing a bomb blast when a held bomb vanished (OoT)** | Putting a bomb away also deleted the actor and triggered fake blasts. Adding a `1.5 m` farthest-distance filter still failed because three put-away tests measured `1.70–1.74 m`. | **Dropped.** Removed the heuristic; the game's native bomb rumble was already sufficient. |
| **Halving Din's Fire trigger strength (OoT)** | Felt too weak / missing compared to the earlier baseline during playtesting. | **Dropped.** Restored spell trigger strength to `100`. |
| **Sending `Off` to untouched trigger sides (Flydigi Apex 5)** | Always sending both left and right packets overwrote custom trigger profiles set in the Flydigi app on the side the game never used. | **Fixed.** Skip writing `Off` while that side has never been touched (`!used[side]`). |
| **Guessing relative strength steps by ear/name (TotK)** | Guessing elemental cores at `71%` of gems missed reality: measuring the first `500 ms` showed `92–102%` (large), `71–85%` (medium), and `56–61%` (small). | **Dropped.** Measure relative level against a liked reference sound × live distance (`min(1, near / 0.7071)`, silent below `0.1`). |
| **3-second rain entry burst only (TotK)** | Playtesting found a brief fade-in burst too short and abrupt. | **Dropped.** Replaced with a light continuous grain tied to **near-player rain audio** (`near / 0.72`, silent `< 0.15`, ducked `300 ms` by stronger events), so stepping under a roof naturally quiets it. |
| **Raw audio-to-haptics in cutscenes** | Triggers on background music and dialogue, breaking causality and drowning intended peaks. | **Banned.** Stay silent or author 1–3 clear dramatic cues. |
| **Separate "Game moments" toggle alongside DualSense speaker** | Turning Game moments off left matching sounds playing from the controller speaker with no rumble, which felt mismatched. | **Changed.** First tied to HD Haptics+, now a separate DualSense toggle again (default On), and when it is Off the speaker stays silent unless the game itself rumbles. Controllers without a speaker keep their own separate toggle. |
| **Using timbre alone for elemental blasts (TotK)** | Raw spectral/roughness similarity between ice and lightning measured `0.66` (`1.0` = identical). | **Changed.** Added distinct time shapes (fire hold/decay to `1200 ms`; ice hit + 4 shards to `400 ms`; lightning 12 bursts to `680 ms`), dropping similarity to `0.01`. |
| **Using one reference game as a strict veto list** | Almost ruled out charge-up effects because they were absent from *Astro Bot*. | **Changed.** Reference games suggest ideas; they only veto when a cue breaks restraint rules or lacks a clean signal. |

Note that these lessons reflect single-tester playtesting and measured logs on PC builds. Controller feel varies across hands and games, so every optional effect stays configurable and can be turned off.

---

## Sources

### Published References
- *Star Fox 64* Rumble Pak & *Ocarina of Time 3D* Shard of Agony: [Wikipedia — Star Fox 64](https://en.wikipedia.org/wiki/Star_Fox_64), [Wikipedia — Rumble Pak](https://en.wikipedia.org/wiki/Rumble_Pak).
- Nintendo HD Rumble, Labo, Wonder, and HD Rumble 2: [NintendoSoup](https://nintendosoup.com/nintendo-reveals-secret-behind-joy-cons-hd-rumble/), [GAME Watch](https://game.watch.impress.co.jp/docs/series/bokura/1039610.html), [Game Developer — Nintendo Labo](https://www.gamedeveloper.com/game-platforms/how-nintendo-labo-is-using-the-switch-s-ir-camera-and-hd-rumble-features), [Lifehacker — Super Mario Bros. Wonder](https://lifehacker.com/super-mario-bros-wonder-makes-your-switch-controllers-1850954536), [Nintendo Life — Switch 2 HD Rumble 2](https://www.nintendolife.com/features/opinion-no-one-is-talking-about-the-switch-2s-best-feature).
- Team Asobi (*Astro's Playroom*), *Returnal*, *Rift Apart*, *Death Stranding*, *Spider-Man 2*: [CGMagazine](https://www.cgmagonline.com/interviews/the-team-behind-the-astros-playroom/), [Engadget](https://www.engadget.com/astros-playroom-nicolas-doucet-team-asobi-interview-143025371.html), [PlayStation.Blog — Returnal](https://blog.playstation.com/2021/05/13/how-housemarque-created-returnals-immersive-dualsense-controller-effects/), [PlayStation.Blog — DualSense devs](https://blog.playstation.com/2021/05/13/devs-reveal-their-upcoming-dualsense-wireless-controller-implementations/), [PlayStation.Blog — Spider-Man 2](https://blog.playstation.com/2023/09/19/how-marvels-spider-man-2-taps-into-the-power-of-ps5/).
- Sensory fatigue, ergonomics, and platform guidelines: [WYVRN / Razer Sensa](https://www.wyvrn.com/blog/wyvrn-technologies-integrating-razer-sensa-hd-haptics-into-games/), [Immersion tactile design PDF](https://www.immersion.com/wp-content/uploads/2017/08/enhancing-your-device-design-through-tactile-feedback.pdf), [Apple HIG — Playing Haptics](https://developer.apple.com/design/human-interface-guidelines/playing-haptics), [Meta Horizon OS Haptics](https://developers.meta.com/vr/documentation/unity/unity-haptics-design-guidelines/), [PlayStation Support — Controller Settings](https://www.playstation.com/en-vn/support/hardware/adjust-general-controller-settings/), [PMC/NIH — Vibrotactile Adaptation](https://pmc.ncbi.nlm.nih.gov/articles/PMC1994926/), [Aalto University Thesis (2025)](https://aaltodoc.aalto.fi/bitstreams/369f0a35-1e6c-455d-ad76-7758b1e54801/download).

### Related RenHDrum Guides
- [Haptic profiles](../integration/haptic-profiles.md)
- [Speaker follows rumble](../integration/speaker-follows-rumble.md)
- [`include/renhdrum.h`](../../include/renhdrum.h)
