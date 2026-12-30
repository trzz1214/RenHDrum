# Minimal C Integration Example

This example demonstrates how to integrate `renhdrum.dll` (`librenhdrum.so` on Linux `x86_64`, `librenhdrum.dylib` on macOS `arm64`, Tier 2) into a C / C++ project using the C ABI header `renhdrum.h`.

## Building the Example

First, download the prebuilt library from [GitHub Releases](https://github.com/trzz1214/RenHDrum/releases) (see [Linux & macOS guide](../../docs/integration/linux-macos.md)) or build the RenHDrum release library from source:

```bash
cargo build --release
```

### On Windows (MSVC)

```cmd
cl.exe /I../../include minimal_tick_loop.c /link /LIBPATH:../../target/release renhdrum.dll.lib /out:minimal_tick_loop.exe
copy ..\..\target\release\renhdrum.dll .
minimal_tick_loop.exe
```

*Note: Depending on your Rust toolchain setup, MSVC import libraries may be named `renhdrum.dll.lib` or `renhdrum.lib`.*

### On Linux (GCC / Clang)

```bash
gcc -I../../include minimal_tick_loop.c -L../../target/release -lrenhdrum -Wl,-rpath,../../target/release -o minimal_tick_loop
./minimal_tick_loop
```

### On macOS (Clang, Apple Silicon Tier 2)

```bash
clang -I../../include minimal_tick_loop.c -L../../target/release -lrenhdrum -Wl,-rpath,../../target/release -o minimal_tick_loop
./minimal_tick_loop
```

## Expected Output

```text
RenHDrum C Integration Example (Version 0x000901)
Emitted Subcommand 0x10 packet at t=15 ms:
  10 01 ...
RenHDrum tick loop completed successfully.
```

## DualSense Speaker Test (`ds_loa_thu.c`)

Standalone SDL3 tool to verify USB speaker routing (`[0] = 0xA0`, `[1] = 0x80`, `[5] = 100`, `[7] = 0x38`, `[37] = 0x02`) and 4-channel playback on a wired PS5 DualSense.

```cmd
cl.exe /W4 /MD /I"<PATH_TO_SDL3>\include" ds_loa_thu.c /link "<PATH_TO_SDL3_BUILD>\SDL3-static.lib" kernel32.lib user32.lib gdi32.lib winmm.lib imm32.lib ole32.lib oleaut32.lib version.lib uuid.lib advapi32.lib setupapi.lib shell32.lib dinput8.lib /out:ds_loa_thu.exe
```


## DualSense Bluetooth 0x36 Test (`ds_bt36_thu.c`)

Pair a DualSense over Bluetooth, then run 10 s of the combined report `0x36` (rumble + adaptive triggers + Opus speaker audio, which the core turns on automatically if `renhdrum_dualsense_dsp_set_speaker` was not called) followed by 10 s of the old `0x32` (rumble only). Build as for `ds_loa_thu.c` plus `/I../../include ..\..\target\release\renhdrum.dll.lib`; `renhdrum.dll` next to the exe.

```cmd
ds_bt36_thu.exe
```

## Switch Pro Controller 1 Frequency Sweep (`pro_quet_tan.c`)

Standalone SDL3 + `renhdrum.dll` tool that sweeps raw HD Rumble 1 frequencies (40-320 Hz low band, 80-1250 Hz high band, 20 log steps per band at amplitudes 0.25 and 0.50 after a 1 s 160 Hz marker, ~83.0 s total) on a Switch Pro Controller 1 (`057E:2009`) over USB or Bluetooth without Switch 2 curves, `crisp_notes`, or x1.2 boost. Logs the schedule and timestamps to `pro_quet_tan.csv` next to the executable.

First ensure `target\release\renhdrum.dll` is built (`cargo build --release --locked`), then build with MSYS2 UCRT64 GCC:

```cmd
gcc -O2 -I ..\..\include pro_quet_tan.c -lSDL3 ..\..\target\release\renhdrum.dll -o pro_quet_tan.exe
```

If `C:\msys64\ucrt64\bin` is not on `PATH` (for example from PowerShell), prepend `C:\msys64\usr\bin\env.exe PATH=/ucrt64/bin:/c/Windows/System32` before `gcc.exe` so `cc1.exe` finds MSYS2 runtime DLLs.

Copy `SDL3.dll` (`C:\msys64\ucrt64\bin\SDL3.dll`), `renhdrum.dll` (`target\release\renhdrum.dll`), and any required UCRT64 runtime DLLs (for example `libiconv-2.dll`) next to the exe, then run:

```cmd
pro_quet_tan.exe
```



## FX Tour (`ds_fx_tour.c`)

Hand-test tool: plays `RENHDRUM_DEMO_FX_TOUR` (all 35 synthesized effects, ~37.6 s, pan left / centre / right in turn) on a DualSense, printing the slot number and name as it goes. `ds_fx_tour.exe` = wired USB, `ds_fx_tour.exe bt` = Bluetooth (report 0x36). Build as for `ds_loa_thu.c` plus `/I../../include ..\..\target\release\renhdrum.dll.lib`.

## FX Mix Loop (`fx_mix_loop.c`)

Minimal headless example showing `renhdrum_fx_create`, `renhdrum_fx_play`, `renhdrum_fx_mix`, and `renhdrum_fx_take_trigger_pulse` at 5 ms steps with no controller or SDL dependency. Build as for `minimal_tick_loop.c`.

## Flydigi Apex 5 (Windows)

`flydigi_apex5.c` talks to a real pad. It plays the test vibration on the grips; with the argument `triggers` it also steps through five adaptive trigger effects while you pull L2 / R2, and with `full` it ramps each grip, then both, to 100 % motor power. See [flydigi.md](../../docs/integration/flydigi.md).
