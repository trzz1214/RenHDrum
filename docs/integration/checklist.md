# Host Integration Checklist

The nine rules every host must follow when integrating RenHDrum. They come from real integration reviews (the `totk-pc-recomp` PR #596 review of 16/11/2026 and the `mkw-recomp` issue #803 lesson) plus the failure modes we have seen in shipped builds. Work through this list before you publish; each item exists because a host got it wrong and players noticed.

Machine-readable compatibility data lives in [`docs/compatibility.json`](../compatibility.json); the per-host table of contents is [`hosts-summary.md`](hosts-summary.md); exact signatures are in the [C ABI Reference](c-abi-reference.md).

## 1. Ship the library next to the executable and load it by full path

Place `renhdrum.dll` (Windows) / `librenhdrum.so` (Linux `x86_64` and `arm64`, Tier 2) / `librenhdrum.dylib` (macOS `arm64`, Tier 2) in the same directory as the host executable and load it with `LoadLibraryExW` (Windows) using the full path built from the executable's own directory. Never rely on `PATH`, the current working directory, or the system search order: those turn a missing DLL into a confusing crash and open the door to DLL hijacking. If the file is not where you expect, log why and continue without RenHDrum.

## 2. Refuse a DLL with a mismatched ABI

At startup, check ABI compatibility with `RENHDRUM_CHECK_ABI()` (see the [C ABI Reference](c-abi-reference.md); hosts on older releases use `RENHDRUM_ABI_COMPATIBLE(renhdrum_version())`). If the check returns a negative code, **do not** call any other `renhdrum_*` function: disable the RenHDrum path, log the returned code and reason, and keep running with the host's own rumble. A hard-coded "exactly version X.Y.Z" check is wrong in both directions — it rejects compatible later DLLs (the `mkw-recomp` 0.5-bridge lesson) and, worse, accepts structurally incompatible ones.

## 3. Only set SDL hints when the DLL is present, and make the feature opt-in

Set RenHDrum-related SDL hints only after the DLL loaded and the ABI check passed. The integration should be something the player or the host config enables (a settings toggle, like the `mkw-recomp` launcher option), not something that silently hijacks rumble for every player. When the DLL is absent, the host must behave exactly as if RenHDrum did not exist.

## 4. Do not read or hide `APPDATA` process-wide

Never enumerate, create, or hide `%APPDATA%` / config directories for the whole process to work around RenHDrum's settings file. The core keeps its own `renhdrum-settings.txt` (and the recomp bridge keeps `renhdrum.ini` beside the exe); the host should not second-guess it with process-wide filesystem tricks. If your host wants settings resolution with no device I/O or settings-file side effects, call `renhdrum_settings_resolve_pure` instead of touching the user profile.

## 5. Never hold the input lock on the haptics thread

All RenHDrum calls (`rh_vibration`, `rh_vibration_for`, `renhdrum_game_audio_push`, trigger director calls, `rh_shutdown`) run on the host's haptics/audio worker thread and must not be made while holding the input lock, and the haptics thread must not block on anything the input thread holds. The TotK review found stutter and lock-contention bugs exactly here: rumble delivery is fire-and-forget, so copy the floats, release the lock, then call.

## 6. Hide the RenHDrum UI when the DLL is absent

Every RenHDrum-specific menu row, controller card, or settings page must only be drawn when the DLL actually loaded and passed the ABI check. A settings entry that does nothing (or worse, crashes when clicked) because the player installed without the DLL is a bug report, not a feature.

## 7. Send `Off` for triggers on every exit path

On every path that leaves the integration — normal quit, hot reload, DLL unload, controller disconnect — send trigger `Off` (release adaptive-trigger effects) and call `rh_shutdown()` so no pad is left holding a rumble or trigger state. Do not call `rh_shutdown()` from a crash handler (it can wait on a lock held by the crashed thread). Enumerate the exit paths in your code and check each one; "the process is dying anyway" is not an excuse on Bluetooth, where the pad keeps the last command.

## 8. Respect the game's own adaptive triggers

If the game already drives adaptive triggers itself (bow tension, trigger kicks, resistance effects), do not fight it. Hand trigger ownership to the game with `renhdrum_trigger_owner_set` (C ABI) or `rh_trigger_external` (recomp-c bridge): RenHDrum stops sending trigger effect packets for that side while HD haptics, the controller speaker, and motor rumble keep running. Two trigger writers on one pad produce mush; pick an owner per side, per game. Note: the `recomp-c` bridge's trigger API (`rh_trigger_*`) covers a single player only (one shared trigger state, not independent triggers per player).

## 9. Do not chop sounds on the controller speaker

Use rumble to decide whether a game sound starts on the DualSense speaker, then let it finish. For long sounds, hold the speaker open across short gaps in the rumble and fade out. Never open it for less than about `100 ms`: rapid opening and closing sounds choppy or crackly even without clipping. Details and measurements: [Do not chop the sound into small pieces](speaker-follows-rumble.md#do-not-chop-the-sound-into-small-pieces).

---

- Rules and signatures: [C ABI Reference](c-abi-reference.md) · [Upgrading to 0.9.1](../../UPGRADING.md)
- Which host runs which version: [hosts-summary.md](hosts-summary.md) and [`docs/compatibility.json`](../compatibility.json)
- General how-to: [README](README.md) · [recomp games](recomp-games.md) · [SDL3 hosts](sdl3-host.md) · [C# hosts](csharp-host.md)
