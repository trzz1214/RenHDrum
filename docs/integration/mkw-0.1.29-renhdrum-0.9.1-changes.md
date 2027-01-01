# `mkw-recomp` `0.1.29-renhdrum.3` Changes for RenHDrum `0.9.1`

This page documents my Windows build **`mkw-recomp` `0.1.29-renhdrum.3`** on top of upstream `mkw-recomp` `v0.1.29` (starting from the `0.9.0` bridge and feel log commit `67792fd5`, through final commit `5109159e` on branch `renhdrum-275`). The [Windows package](https://ryuhdr.threedola.workers.dev/download.html#dl-mkw) contains no game files; players supply their own dump of Mario Kart World (`1.0.0`, `1.8.0`, or `1.9.0`). The package includes `renhdrum.dll` `0.9.1`.

| | |
|---|---|
| Upstream base | `mkw-recomp` `v0.1.29` (base commit `67792fd5` with the `0.9.0` bridge and feel log) |
| Final build commit | `5109159e` (branch `renhdrum-275`) |
| Build label | `0.1.29-renhdrum.3` (previous public build: `0.1.29-renhdrum.1`, commit `cd58d71d`) |
| Core | RenHDrum `0.9.1` (`RENHDRUM_VERSION` `0x000901`), bundled in the package |
| Package | Windows x64, `0` game files (players supply their own dump) |
| Date | 1 January 2027 |
| Credits | `mkw-recomp` (upstream authors); RenHDrum core (MIT OR Apache-2.0) |

> **Shared HDrumble menu without game profiles:** This build opens a dedicated **HDrumble** page from **Controls** using the shared layout, layered controller art, and the MKW palette. Because this build has no custom game-moment profiles or item-driven racing triggers, it omits `Game moments` and `Triggers follow` while keeping `Trigger strength`, `Trigger sensitivity`, `Controller speaker`, and `Speaker volume`.

---

## What changed since `0.1.29-renhdrum.1` (`cd58d71d..5109159e`)

- **HDrumble page in the new interface:** the page was only in the classic menu. It is now also in `mkw-recomp`'s new interface (`MKW_UI=native`), on the start screen and in the game (`runtime/ui/pages/hdrumble/`). Both interfaces draw the same recorded rows, so the options cannot drift apart. The classic page looks the same as before.
- **Live switch on the start screen:** turning **Vibration** on there loads `renhdrum.dll` and shows every option right away. If the game started with it off, turning it on in the game still needs a restart.
- **Xbox triggers:** every place that starts SDL's gamepads now goes through `input_gamepads_init()`, which sets RenHDrum's hints before SDL looks for controllers. Before this, the start screen could open the pad first, and then only the two main motors worked.
- **Patched `SDL3.dll`:** the package again includes SDL `3.4.18` with my two HD Rumble patches, so the Switch Pro Controller updates every `5 ms`. The build checks the patches by SHA-256.
- **Bridge:** updated to the current `0.9.1` bridge, which starts SDL audio only once.
- Vibration, triggers and speaker on DualSense are not changed. `0.1.29-renhdrum.2` was a private test build.

I have not checked the page on an HDR display.

---

## 1. What this build includes (`67792fd5..5109159e`)

### Rumble (DualSense sound-shaped haptics)

- Sound-shaped haptics live in `runtime/input/kart_touch.{h,c}` with precomputed measurement tables (`kart_touch_table.inc`, `621` sounds, and `kart_touch_names.inc`). They read effect voices in `runtime/audio/audio_mixer.c` (only reading `vs`, so TV audio is untouched).
- **No added impacts and no road rumble bed:** Every event sound calls `rh_touch_hit` with `fixed = 0`, only while the game itself is already rumbling (rumble amplitude above `0.02` within the last `30 ms`). Up to two simultaneous events are mixed, prioritized hit > landing > water.
- **Short knock tails for wood and metal:** When a rumble pulse starts while the loudest active road/slide sound is wood or metal and no other categorized "busy" sound accounts for the knock, the mixer adds a short damped tail (`140 Hz`, `110 ms` for wood; `300 Hz`, `110 ms` for metal). If a busy sound arrives late, the tail is cancelled.
- **Coins keep native rumble:** Coin pickup sounds are excluded from motor mixing so coin haptics stay light at the game's original rumble level.
- **Scope:** Only Player 1 on a DualSense with **HD Haptics+** enabled uses sound-shaped haptics; Xbox, Switch Pro, and other controllers receive standard RenHDrum `0.9.1` rumble with no extra calls.
- On non-Windows builds, `kart_touch.c` compiles with no-op `rh_touch_*` stubs.

### Adaptive triggers

- **Driven solely by game rumble:** There are no custom racing or drift-tier trigger effects in this build. DualSense (and supported Xbox/Flydigi) triggers react to the game's own rumble through the core's reactive trigger engine.
- **Automatic `hold-to-run` detection in the core:** In racing games where accelerate is held almost continuously, `TriTrigger` automatically stops muting trigger kicks when another button is held over 3/4 of the time (`12 s` net held, remembered up to `90 s`), scales the five rumble thresholds by `0.7`, and turns off the music filter while held.
- **`Trigger strength` (`0–125 %`) and `Trigger sensitivity` (`Low|Normal|High`):** Updated bridge (`runtime/input/renhdrum_recomp_bridge_win.c`) applies `trigger_strength` (`25 %` steps, `0` = `Off`, default `100 %`) once right before sending using the firm force set (`renhdrum_tri_trigger_set_force_set`, `renhdrum_trigger_scale_force`, `renhdrum_trigger_scale_xbox`) and updates sensitivity live.
- With the firm force set enabled, sharp hits emit a short, firm push (`50 ms` full-travel `Feedback`, strength `8`) instead of a `70 ms` vibration shake.
- **Test button:** Pressing **Test vibration** calls `rh_trigger_test_start()` so held triggers pulse along with the body rumble test.

### DualSense controller speaker

- Setting **`MKW_PAD_SPEAKER`** (`0` = `Off`, `1` = `Game sounds`, `2` = `HD Haptics taps`, default `1` = `Game sounds`).
- **Speaker volume:** Defaults to **`50 %`** (`0–100 %`, key `dualsense_game_sounds_volume`).
- **Routed sounds:** Hits, landings, and water route as `RENHDRUM_SND_HIT`; coin pickups route as `RENHDRUM_SND_PICKUP` (`260 ms` total, fading out from `140 ms` to `260 ms`). Road and slide sounds do not play on the speaker.
- **Whole sounds instead of chopped fragments:** Game rumble only decides whether a sound opens on the speaker (rumble overlapping `-100 ms` to `+60 ms` from sound start at level `>= 0.1`). Once open, the sound plays to its end with `1440` samples (`30 ms`) pre-buffered at start so the attack is preserved and the speaker does not starve.
- **Pause, menu, and movie policy:** `rh_touch_use` follows only the speaker mode and `ov_movie_playing()`, never pause or menu state. `Off` keeps the speaker muted everywhere (including menus and movies). `Game sounds` plays game audio normally and switches to **HD Haptics taps** during movies. `HD Haptics taps` always keeps taps active. Disconnecting or switching controllers resets `rh_touch_use` to `0`.
- **Vibration permission gate:** `renhdrum_touch_allow(vib_allowed && rumble_strength > 0)` stops sound-shaped haptics when the player mutes vibration in the game.
- **Optional diagnostic logging:** `MKW_RENHDRUM_LOG=1` writes `cham` and `rung4` lines to the feel log.

### HDrumble menu (`runtime/ui/menu/`)

- Dedicated **HDrumble** page opened from the **Controls** tab, in the classic menu and in the new interface. Classic menu files: (`hdrumble_rows.{h,c}`, `hdrumble_page.{h,cpp}`, `option_rows.{h,cpp}` with `OptRowLook` colored from the existing MKW theme).
- Layered zstd-compressed controller artwork (`hd_pad_art.inc`), decompressed once per texture via `ZSTD_decompress` and recreated on Vulkan device reset.
- Entry row in **Controls** shows the small controller icon, `<controller> · <USB|Bluetooth>` (or `No controller connected`), `On`/`Off`, and an `Open ›` button.
- Main page rows: `Vibration` (`MKW_RENHDRUM`, switches live when the DLL is loaded or on the new interface's start screen, otherwise notes `after restart`), `Vibration strength`, `HD Haptics+`, `Trigger strength`, `Controller speaker`, `Speaker volume`, `Test vibration`, and `Advanced` (`Trigger sensitivity`, `Lift weak rumble`, `Reset to recommended`).
- While `MKW_RENHDRUM` is enabled on Windows, **Controls** hides `MKW_RUMBLE_CURVE`, `MKW_RUMBLE_TRIGGERS`, `MKW_TRIGGER_FORCE`, and `MKW_RUMBLE_STRENGTH` (kept visible if set to `0`), and hides the `renhdrum` download note when the DLL is already loaded.
- Added `MKW_MENU_TEST_HD` (used only alongside `MKW_MENU_TEST`) to capture individual controller/row views while ignoring real mouse, keyboard, and gamepad input and without writing `mkw.ini`.

---

## 2. Which path each controller takes

| Controller | Path | HD Haptics+ |
|---|---|---|
| DualSense, wired (USB) | RenHDrum `0.9.1` (4-ch USB audio + reactive triggers + speaker + sound-shaped haptics) | Yes |
| DualSense, Bluetooth | RenHDrum `0.9.1` (`0x36` + reactive triggers + speaker + sound-shaped haptics) | Yes |
| Switch Pro Controller | RenHDrum `0.9.1` standard HD Rumble, `5 ms` through the patched `SDL3.dll` | No |
| Xbox One / Series / 360 | RenHDrum `0.9.1` ERM + trigger strength (where supported) | No |
| DualShock 4 / Joy-Con / Switch 2 Pro / Steam / Flydigi Apex 5 | RenHDrum `0.9.1` bridge paths (where supported) | No |

---

## 3. How to turn each feature off

| Feature | How to turn off |
|---|---|
| All RenHDrum features | Turn **Vibration** off at the top of **HDrumble** (`MKW_RENHDRUM=0`), or remove `renhdrum.dll` beside `mkw.exe` |
| DualSense sound-shaped haptics, speaker, and triggers | Turn **HD Haptics+** off (does not disable Xbox or Flydigi triggers) |
| Adaptive trigger feedback | Set **Trigger strength** to `Off` (`0`) |
| Controller speaker (including movies) | Set **Controller speaker** to `Off` (`MKW_PAD_SPEAKER=0`), or set **Speaker volume** to `0` |
| Movie taps (use game sounds off-movie only) | Keep **Controller speaker** on `Game sounds` (`1`); movies use taps automatically unless set to `Off` |
| Diagnostic feel log | Leave `MKW_RENHDRUM_LOG=0` (default) |
