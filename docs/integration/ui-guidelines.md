# HD Rumble settings: UI guidelines for hosts

How an emulator or PC port that uses RenHDrum should show its HD Rumble settings, so players see the same thing everywhere. Draw it with your own toolkit (Qt, Dear ImGui, …) and your own theme; only the structure, names, defaults and help text are fixed here. Ready-made code: `integrations/qt/` (Qt Widgets). The list of settings comes from the core at run time (`renhdrum_options`, see `c-abi-reference.md`), so a new core version can add a row without a host rebuild.

## 1. Where it lives
- Qt emulators (Eden family): a **HD Rumble…** button in Controls > Vibration opens the dialog.
- In-game menus (recomps, F1 overlay): a section titled **HD Rumble** inside the Controls tab; Advanced as a collapsible part of it.
- Credit line at the bottom: **Powered by RenHDrum** (link to the repo), with the core version if you show versions.

## 2. Page layout (top to bottom)
1. **Vibration** (`enable_hd_rumble`) on/off switch (the master switch), **Vibration strength**, and a **Test vibration** button (hold L2 or R2 while pressing Test to feel the triggers too).
2. **The controller in use**: one card, name + link ("USB" / "Bluetooth") + its basic settings (see the standard menu table below and table 3). A card only contains rows for **one** controller family; never mix Switch, Xbox, and DualSense rows in the same list. Nothing connected: one line, *"Connect a controller to see its settings."* Do not show an empty panel.
3. **Other controllers**: collapsed. Opening it shows the cards of the other families, so players can set them before plugging in.
4. **Advanced**: collapsed (one level deep). All Advanced rows, grouped by controller then by link (Wired / Bluetooth). First row: **Recommended ✓** when every value is the recommended one, otherwise **Custom** with a **Reset to recommended** button.
5. Footer: credit line, **Report a problem** if the host has one.

### Standard menu layout (2026-12-30)

From top to bottom, the locked shared **HDrumble** layout used by Longshot `4.3.1` and `totk-pc-recomp` `0.6.0-rc4` presents these player-facing rows (showing only rows that apply to the connected controller; at most 9 top-level rows including **Advanced**):

| Row | Controllers | Values / Default | Parent (hidden when parent is off) | Help text (EN) |
|---|---|---|---|---|
| **Vibration** | all | On / Off · default On | — | Plays the game's HD Rumble in full detail. Off: the standard rumble. |
| **Vibration strength** | all | host scale · default 100 % | **Vibration** | Lower it if the rumble feels too strong. |
| **Game moments** | non-DualSense (when supported) | On / Off · default On | **Vibration** | Context-aware moment haptics (hidden entirely when the host has no game-state profile). |
| **HD Haptics+** | DualSense only | On / Off · default On | **Vibration** | *"Detailed vibration, trigger feedback and controller speaker sounds. Off: plain vibration only."* |
| **Game moments** | DualSense only (when the game adds extra rumble on DualSense) | On / Off · default On | **HD Haptics+** | *"Adds rumble for moments the game itself leaves silent. Off: only the game's own vibration, with its sound detail."* |
| **Trigger strength** | DualSense, Xbox, Flydigi Apex 5 | 0, 25, 50, 75, 100, 125 % · default 100 % (`0` = `Off`) | **HD Haptics+** *(DualSense only)* | *"How hard L2 and R2 push back while you hold them. 0 turns it off."* *(Xbox: "How strong the trigger you hold rumbles. 0 turns it off.")* |
| **Controller speaker** | DualSense only | Off / Game sounds / HD Haptics taps · default Game sounds | **HD Haptics+** | Includes: *"Cutscenes always use HD Haptics taps."* Selecting **Off** keeps cutscenes silent too. |
| **Speaker volume** | DualSense only | 0–100 % (default 50 %; TotK keeps its 0–200 % scale, default 100 %) | **Controller speaker** | Volume of the DualSense speaker (0 mutes it). |
| **Test vibration** | all | Test button | **Vibration** | Includes: *"Hold L2 or R2 while you press Test to feel the triggers too."* |
| **Advanced** | all | submenu / section | **Vibration** | Advanced rows below. |
| **Advanced: Triggers follow** | DualSense, Flydigi Apex 5 (when supported) | Item in hand / Vibration only · default Item in hand | **Trigger strength** | Whether L2 and R2 follow the item in hand or react to vibration only. |
| **Advanced: Trigger sensitivity** | DualSense, Xbox, Flydigi Apex 5 | Low / Normal / High · default Normal | **Trigger strength** | *"How hard a hit must be before the trigger reacts. High can kick when you do not expect it."* |
| **Advanced: Lift weak rumble** | all | 0–100 % · default 0 % | **Vibration** | Lifts very light vibrations. |
| **Advanced: Trigger rumble** | Xbox (4-motor, host-specific) | On / Off · default Off in Brontide-NS2 | **Vibration** | Lets Xbox LT/RT trigger motors join in on four-motor controllers. |
| **Advanced: Reset to recommended** | all | button | **Vibration** | Resets every row (including trigger rows) to recommended defaults. |

Required visibility rules:
- Each row has at most one parent directly above it; turning a parent off hides its child rows.
- Turning **Vibration** off hides every row below it.
- **HD Haptics+** gates the **DualSense** **Game moments**, trigger, and speaker rows (**Game moments**, **Trigger strength**, **Controller speaker**, **Speaker volume**, **Triggers follow**, **Trigger sensitivity**). Turning **HD Haptics+** off must not disable **Xbox** or **Flydigi Apex 5** triggers or non-DualSense **Game moments**.
- On DualSense, **Game moments** is a separate toggle under **HD Haptics+** (default **On**), using its own saved key so it does not change the saved choice for other controllers. If a game does not add extra rumble on DualSense, omit this DualSense row completely. When **Game moments** is **Off**, only the game's own vibration (with sound detail shaped to it) reaches the body, the speaker stays silent unless the game itself rumbles, and adaptive triggers keep working as usual.
- Setting **Trigger strength** to `Off` (`0`) hides **Triggers follow** and **Trigger sensitivity**.
- Setting **Controller speaker** to `Off` hides **Speaker volume**.
- Xbox controllers without trigger motors (Xbox 360, two-motor pads) hide all trigger rows (**Trigger strength**, **Trigger sensitivity**, **Trigger rumble**).
- **Trigger strength** replaces the older separate trigger rows (`dualsense_triggers_off`, `dualsense_trigger_strength`, `flydigi_triggers`, `xbox_reactive_triggers` in the UI); never show two rows that control the same thing.
- Build status as of 2026-12-30: **Brontide-NS2 1.8.0**, **Longshot 4.3.1**, and **totk-pc-recomp 0.6.0-rc4** follow this menu (**Brontide-NS2** omits **Game moments** and **Triggers follow** because an emulator has no game-state layer, and offers `Off / HD Haptics taps` on the speaker). **totk-pc-recomp** keeps its existing `0–200 %` speaker volume scale (default `100 %`, equal to half the earlier full level) so saved speaker loudness does not shift.

Rules:
- "In use" means **connected**, not "currently running HD Rumble". If the player picks **Standard** or turns HD Rumble off for a family, I keep its card on the page and set the Status line to "…, standard rumble".
- Master switch off: everything below is greyed out, controllers use the host's standard rumble.
- A row that only works on one link (USB or Bluetooth) is shown only when the controller in use is on that link; in Other controllers / Advanced it stays visible but greyed, with *"Not in use: the controller is connected by {link}."*
- Hide any row that has no effect at the chosen level (for example **Strength** when **Rumble type** is **Standard**); show it again when the level changes back.
- Changes apply on the next vibration; no game restart. If one setting does need a restart, say so on that row.
- No internal names on screen (token bucket, FormatThree, 0x36, envelope…). Use the labels below.
- One rule for every game: no per-game rumble settings.
- A row flagged with `RENHDRUM_OPT_NEEDS_GAME_LAYER` is shown only when the host has a game-state layer (hosts without one hide it).
- A row flagged with `RENHDRUM_OPT_NEEDS_GAME_AUDIO` (`2u`) is shown only when the host feeds per-sound game audio to the controller speaker (hosts without that hook hide it; see [hd-haptics-plus.md](hd-haptics-plus.md)).
- A row flagged with `RENHDRUM_OPT_LEGACY` (`4u`) is kept only for older hosts and saved files (`dualsense_trigger_strength`, `flydigi_triggers`); new hosts hide it.
- If the host has its own "accurate vibration" or rumble-rate filter that drops packets closer than 15 ms, keep it on (and greyed) while HD Rumble is on.

## 3. Basic settings (shown on the card of the controller in use)
| Key | Controller | Label (EN) | Label (VI) | Values | Default | Help text (EN) |
|---|---|---|---|---|---|---|
| `enable_hd_rumble` | all | HD Rumble | HD Rumble | on / off | on | Plays the game's HD Rumble in full detail. Off: the standard rumble. |
| `switch_bt_mode` | Switch Pro, Joy-Con (Bluetooth only) | Bluetooth mode | Chế độ Bluetooth | Detailed (5 ms) / Compatible | Detailed (5 ms) | Detailed (5 ms): every detail, like wired. Compatible: works on every Bluetooth adapter; used automatically when Detailed cannot run. |
| `dualsense_haptics`, `dualsense_hd_haptics` *(shown as one display row)* | DualSense, DualSense Edge | Rumble type *(new hosts: HD Haptics+ toggle)* | Kiểu rung | Standard / HD Haptics / HD Haptics+ | HD Haptics+ | **Standard**: regular rumble. **HD Haptics**: detailed haptic rumble through the voice coils. **HD Haptics+**: adds the controller speaker and **Trigger strength** L2/R2 effects over both USB and Bluetooth, plus game-aware triggers in supported games. |
| `dualsense_hd_triggers` | DualSense *(child row under HD Haptics+)* | Game-aware triggers | Cò theo game | on / off | on | The L2/R2 triggers follow what you do in the game: drawing a bow, aiming, driving. Off = the triggers react to the rumble only. Hidden unless **Rumble type** is **HD Haptics+** and the host has a game-state trigger layer (`RENHDRUM_OPT_NEEDS_GAME_LAYER`). Recomps using the shared bridge: check `rh_hd_triggers_on()` before `rh_trigger_preset()` (or use the core trigger director). |
| `dualsense_speaker_taps` | DualSense *(child row under HD Haptics+)* | Speaker taps | Tiếng lách tách loa | on / off | on | Short click sounds on the controller speaker inferred from rumble. Off: plays real game audio only; triggers stay on. |
| `dualsense_speaker_taps_volume` | DualSense *(child row under Speaker taps)* | Speaker taps volume | Âm lượng tiếng gõ loa | 0–100 % | 60 % | Volume of the short click sounds on the controller speaker inferred from rumble (0 = off, 60 = earlier level, 100 = loudest). |
| `dualsense_material_sounds` | DualSense *(child row under HD Haptics+)* | Material sounds (experimental) | Âm chất liệu (thử nghiệm) | on / off | off | Short recorded sounds on the controller speaker for the surface you touch: metal, wood, stone, sand, gravel, grass, snow, water. Game sounds always win. Same `RENHDRUM_OPT_NEEDS_GAME_LAYER` rule. |
| `steam_pad_tones` | Steam Deck, Steam Controller (2026) | Trackpad tones (experimental) | Tiếng rung trackpad (thử nghiệm) | on / off | off | Steam Deck: trackpad tones replace the normal rumble. Steam Controller (2026): tones on the trackpads on top of the grip rumble. |
| `dualsense_trigger_strength` | DualSense *(legacy, `RENHDRUM_OPT_LEGACY`)* | Trigger strength | Lực cò | 25 / 50 / 75 / 100 % | 100 % | How hard the L2/R2 trigger effects push back; timing and positions do not change. Replaced by `trigger_strength` in new hosts. |
| `dualsense_volume` | DualSense | Strength | Độ mạnh | 10–100 % | 100 % | Lower it if the rumble feels too strong. |
| `dualsense_game_sounds` | DualSense *(child row under HD Haptics+)* | Game sounds on the controller | Tiếng game trên tay cầm | on / off | on | Plays selected game sound effects through the DualSense speaker (USB and Bluetooth). Hidden unless **Rumble type** is **HD Haptics+** (and `RENHDRUM_OPT_NEEDS_GAME_AUDIO`). Hosts with a separate Controller speaker page show a single child row that opens that page instead. |
| `dualsense_game_sounds_volume` | DualSense *(under HD Haptics+)* | Controller speaker volume | Âm lượng loa tay cầm | 0–200 % | 100 % | Volume of game sounds on the controller speaker (100 % is half the earlier full level). |
| `dualsense_game_sounds_preset` | DualSense *(under HD Haptics+)* | Controller speaker preset | Bộ chỉnh loa tay cầm | Minimal / Standard / Extended | Standard | Minimal: device and alerts only. Standard: balanced mix. Extended: includes environment. |
| `xbox_enabled` | Xbox and Xbox-style | HD Rumble on Xbox | HD Rumble cho Xbox | on / off | on | The game's HD Rumble translated for the Xbox motors. Off: the standard rumble. |
| `ds4_enabled` | DualShock 4 | HD Rumble on DualShock 4 | HD Rumble cho DualShock 4 | on / off | on | The game's HD Rumble translated for the two DualShock 4 motors. Off: the standard rumble. |
| `flydigi_triggers` | Flydigi Apex 5 *(legacy, `RENHDRUM_OPT_LEGACY`)* | Legacy trigger preset (Apex 5) | Cò Flydigi (cũ) | Off / Rumble only / Light / Medium / Strong | Strong | How LT and RT push back. Rumble only: short kicks from the vibration. Light to Strong: they also follow the item in hand. Replaced by `trigger_strength` (**Trigger strength**) in new hosts. |
| `trigger_strength` | DualSense, Xbox, Flydigi Apex 5 | Trigger strength | Lực cò | 0–125 % (step 25, 0 = Off) | 100 % | How hard L2 and R2 push back while you hold them. 0 turns it off. *(Xbox: "How strong the trigger you hold rumbles. 0 turns it off.")* |
| `xbox_trigger_rumble` | Xbox and Xbox-style | Trigger rumble | Rung cò | on / off | off | Plays the game's rumble on the LT/RT trigger motors too. Off: the two grip motors play all of it. Rumble-linked triggers do not depend on it. If the host needs its own setting turned on first to reach trigger motors (Eden: XInput 8 player support), show a one-click **Turn it on** next to it. |
| `xbox_reactive_triggers` | Xbox and Xbox-style *(legacy label; independent of Trigger rumble)* | Rumble-linked triggers | Cò rung theo nhịp rung | on / off | on | LT/RT triggers pulse in sync with game rumble while held (like DualSense HD Haptics+), with Trigger rumble on or off. New hosts fold this into **Trigger strength** and **Trigger sensitivity**. |
| (status only) | Steam Controller (2026) | Grips · Experimental | Báng cầm · Thử nghiệm | — | — | Follows the master switch. If rumble stops, close Steam or reconnect the controller. |

**Rumble type mapping (keeps existing `renhdrum.ini` keys compatible):**

I map the single **Rumble type** display row onto the two existing core keys so saved `renhdrum.ini` files keep working without a core key rename:

| Rumble type | `dualsense_haptics` | `dualsense_hd_haptics` |
|---|---|---|
| Standard | `0` | `0` |
| HD Haptics | `1` | `0` |
| HD Haptics+ | `1` | `1` |

When reading the saved values back: if `dualsense_haptics == 0`, show **Standard** (regardless of `dualsense_hd_haptics`). Otherwise, show **HD Haptics** when `dualsense_hd_haptics == 0`, or **HD Haptics+** when both are non-zero.

**Child rows under HD Haptics+** (hide these completely when **Rumble type** is **Standard** or **HD Haptics** — do not leave them greyed out):
- **Game moments** (formerly labeled *HD Haptics+* in older docs before 2026-12-28): context-aware moment haptics when the host provides a game-state profile. On DualSense it uses its own key under **HD Haptics+** (default **On**, hidden if the game adds no extra rumble on DualSense); other controllers keep their separate row under **Vibration** (hidden in hosts without a game-state layer).
- **Trigger strength** (VI: *Lực cò*, key `trigger_strength`, `0–125 %`, step `25`, default `100 %`, `0` = `Off`): replaces the legacy `dualsense_trigger_strength` (`RENHDRUM_OPT_LEGACY`) row. Scales push-back force on DualSense and Flydigi Apex 5, or trigger rumble on four-motor Xbox pads.
- **Game-aware triggers** (VI: *Cò theo game*, key `dualsense_hd_triggers`, `on / off`, default `on`): shown only when **Rumble type** is **HD Haptics+** and the host has a game-state trigger layer (`RENHDRUM_OPT_NEEDS_GAME_LAYER`). Help text: *"The L2/R2 triggers follow what you do in the game: drawing a bow, aiming, driving. Off = the triggers react to the rumble only."* Recomps using the shared bridge should check `rh_hd_triggers_on()` before `rh_trigger_preset()` (or let the core trigger director handle it).
- **Game sounds on the controller** (VI: *Tiếng game trên tay cầm*): shown only when **Rumble type** is **HD Haptics+** (and `RENHDRUM_OPT_NEEDS_GAME_AUDIO` when reading from `renhdrum_options`). If the host already has its own Controller speaker page, place a single child row here that opens that page instead of duplicating the speaker volume/preset switches.

## 4. Advanced settings
| Key | Controller | Label (EN) | Values | Default |
|---|---|---|---|---|
| `gain` | all | Intensity | 25–1000 % | 100 % |
| `low_boost` | all | Lift weak rumble | 0–100 % | 0 % |
| `usb_no_queue` | Switch, wired | Send rumble without queuing | on / off | on |
| `envelope_5ms` | Switch, wired | Detailed 5 ms rumble | on / off | on |
| `frequency_in_packet` | Switch, wired | Accurate pitch, low band | on / off | on |
| `frequency_both_bands` | Switch, wired | Accurate pitch, both bands | on / off | on |
| `crisp_notes` | Switch, wired | Accent each note | on / off | on |
| `usb_interval_ms` | Switch, wired | Send interval (when detailed rumble is off) | 10 / 15 / 20 / 30 ms | 15 ms |
| `usb_auto_slow` | Switch, wired | Slow down during heavy rumble | on / off | recommended preset |
| `bt_after_input` | Switch, Bluetooth | Send rumble between button reads | on / off | on |
| `bt_crisp_notes` | Switch, Bluetooth | Accent each note | on / off | on |
| `dualsense_crisp_notes` | DualSense *(USB; Bluetooth off by default)* | Accent each note | on / off | on |
| `xbox_mode` | Xbox | Mode | RenHDrum / Direct | RenHDrum |
| `xbox_strength` | Xbox (all modes) | Motor strength | 0–1000 % | 100 % |
| `xbox_detail`, `xbox_accents`, `xbox_trigger_mix` | Xbox (Direct mode only) | Detail on main motor, Hit accents, Trigger rumble strength | 0–100 % | 50 / 50 / 20 % |
| `ds4_strength` | DualShock 4 | Motor strength | 0–200 % | 100 % |
| `trigger_sensitivity` | DualSense, Xbox, Flydigi Apex 5 *(hidden when `trigger_strength` is 0)* | Trigger sensitivity | Low / Normal / High | Normal |
| `dualsense_snd_device` | DualSense | Speaker: device / radio | Off / Controller only / Both | Controller only |
| `dualsense_snd_weapon` | DualSense | Speaker: weapon mechanics | Off / Controller only / Both | Both |
| `dualsense_snd_hit` | DualSense | Speaker: block / parry / hit | Off / Controller only / Both | Both |
| `dualsense_snd_pickup` | DualSense | Speaker: item pickup | Off / Controller only / Both | Both |
| `dualsense_snd_ui` | DualSense | Speaker: menu / HUD | Off / Controller only / Both | Both |
| `dualsense_snd_alert` | DualSense | Speaker: alerts | Off / Controller only / Both | Controller only |
| `dualsense_snd_env` | DualSense | Speaker: rain / environment | Off / Controller only / Both | Off |
| `dualsense_snd_instrument` | DualSense | Speaker: instruments | Off / Controller only / Both | Both |
| `dualsense_snd_race` | DualSense | Speaker: race countdown / lap | Off / Controller only / Both | Both |
| `dualsense_snd_drift` | DualSense | Speaker: drift / rail / wall | Off / Controller only / Both | Both |

The exact keys, ranges and defaults are the ones `renhdrum_options` returns; this page follows them. Never rename a key after a release (saved settings would be lost).

## 5. Don't
- Don't put every controller's settings in one flat list.
- Don't show the three DualSense switches (**Haptics**, **HD Haptics+**, **HD Triggers**) side by side; combine them into **Rumble type** with **Game-aware triggers** hidden unless **HD Haptics+** is selected.
- Don't hard-code the core version string (such as `Core 0.5.0`); always read it from `renhdrum_version()`.
- Don't make Compatible the Bluetooth default; Detailed falls back to it by itself.
- Don't let one setting hide the very row needed to turn it back on.
- Don't make players switch the master HD Rumble off and on, or unplug the controller, to make a setting take effect.
- Don't add per-game rumble settings or per-game intensity.
- Don't start the rumble-type choice from a default every time: initialise it from the saved setting and save it again when the player presses Apply.
- Don't count a warning box as read unless the player pressed OK (Esc or closing the window does not count).
- Don't hard-code colours in the dialog; inherit the host theme. Help text = the theme's text colour slightly lighter (about 70 % opacity), never the theme's "mid" grey: it is unreadable on dark themes.

## 6. RenHDrum identity (logo and credit line)
- **Where.** The RenHDrum wave mark and wordmark go in the settings panel itself (header or footer), next to the credit line **Powered by RenHDrum** (link to the repo, core version if you show versions). Keep it small: the panel is the host's, the logo only says where the rumble comes from.
- **Variants.** Use the files in `integrations/qt/brand/logo/` (light and dark). Pick the one that reads on your panel's background; do not recolour.
- **Size.** About 18 px high in a footer; text next to it at roughly 70 % opacity of the theme's text colour.
- Keep clear space around the logo at least the height of the capital letters (`RenHDrum` wordmark height).
- Never stretch, skew, recolour outside the provided variants, or separate the wordmark from the wave mark.
- No game covers and no controller maker logos or product photos in the panel or in screenshots you publish.

### What it looks like
A drawing (not a screenshot) of the **HDrumble** menu in Brontide-NS2 `1.8.0` with a DualSense connected: the controller in use first, Other controllers and Advanced collapsed, the credit line at the bottom.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../assets/hdrumble-menu-dark.svg">
  <img src="../assets/hdrumble-menu-light.svg" width="450" alt="Drawing of the HDrumble menu in Brontide-NS2 1.8.0: Vibration, Vibration strength, HD Haptics+, Trigger strength, Controller speaker, Speaker volume, Test vibration and Advanced">
</picture>

The entry point is the **HDrumble** button on the Controls page. It sits below the controller picture and has a glowing outline so players can find it, without covering the stick test circles:

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../assets/hdrumble-path-dark.svg">
  <img src="../assets/hdrumble-path-light.svg" width="696" alt="Configure, then Controls, then the HDrumble button below the controller">
</picture>

## 7a. "Test" button

I suggest a "Test" button on the controller card. It calls `renhdrum_demo_sample` (`c-abi-reference.md`, section 5e) on every tick the host already has: keep the press time, pass `now - start` in milliseconds, send both sides to the same sink the game's rumble uses, and stop when it returns `0`. Use `RENHDRUM_DEMO_QUICK_PING` ("which pad is this slot", left then right) as the default and `RENHDRUM_DEMO_TECH_SHOW` for a longer check of the low and high bands. The button needs no state in the core, so pressing it twice just restarts the clock.

## 7. In practice

- **Longshot (in-game menu in its own DLL, earlier `nightly-895` pattern).** The HD Rumble switch sits in Controls with a row that opens the HD Rumble page: Status line, Basic rows, Advanced rows behind a "Show" button, Reset, credit line. The page declares its rows by `renhdrum_options` key and reads each value back from the host every time it opens.
  The menu reaches the core through one host callback, rh_option (get, set, reset, status, key name by index), so the menu DLL never links the bridge; it checks the host table version first. Rows that only apply to one link (for example Switch Bluetooth) hide themselves when a DualSense is connected by cable. Details: `recomp-games.md`, section 11, lesson 6.
- **totk-pc-recomp, dkb-pc-recomp and mkw-recomp.** The main HD Rumble switch is kept in the game's settings file (in the Controls tab / F1 menu); per-controller details are rendered from `rh_option_*` and saved in `renhdrum.ini` beside the executable.
- **Status text.** The status line comes from the bridge (`rh_status_line`). If a host hides rows by link, it has to match the bridge's wording, so keep that match in one place and test it.
- **Saved twice.** If the host menu also saves each keyed row in its own settings file, that is fine as long as loading the file never pushes values into the core; only a change by the player should.
