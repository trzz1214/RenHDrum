# Monograph 15: Connecting Switch 2 Controllers over Bluetooth

RenHDrum only builds rumble packets. Discovering a Switch 2 Pro Controller (`057E:2069`) or Joy-Con 2 (`057E:2066` right, `057E:2067` left), opening the Bluetooth LE link, bonding, enabling features, sending packets, and keeping the link alive all belong to the emulator or PC port.

SDL drives these controllers over USB, not over Bluetooth—at least as of SDL 3.4.18, noted by the `mkw-recomp` author on 2026-11-12 ([discussion #113](https://github.com/adriadam10/mkw-recomp/discussions/113)). I have not checked newer SDL releases. Until SDL adds Bluetooth support, any host that wants wireless Switch 2 controllers has to talk to the OS Bluetooth stack itself.

This monograph surveys how eight open-source projects solve that problem, using `mkw-recomp` (MIT) as the main reference, and explains how to plug RenHDrum's packet builders into a host Bluetooth transport.

> [!IMPORTANT]
> **Status: Experimental.** Based on the repositories and discussions I have read, no one has tested RenHDrum's Switch 2 Pro or Joy-Con 2 rumble packets over these Bluetooth transports yet. RenHDrum's bytes are verified in automated tests against Switch 2 console captures from `ndeadly/switch2_controller_research` (`tests/switch2_console_golden.rs`). If you own a Switch 2 Pro Controller or Joy-Con 2 and test them over Bluetooth, please share a report via the [controller-test issue form](../../.github/ISSUE_TEMPLATE/controller-test.yml).

---

## 1. How the Bluetooth LE Protocol Works

Community protocol notes in [ndeadly/switch2_controller_research](https://github.com/ndeadly/switch2_controller_research/blob/master/bluetooth_interface.md) (commit `a3306b4`, no license file—described here in my own words) and the MIT-licensed protocol header in `mkw-recomp` (`runtime/input/switch2_proto.h`) establish the main constraints every host hits:

- **Proprietary GATT service, not HID-over-GATT:** The controllers do not expose a standard Bluetooth HID profile. Hosts scan for Nintendo's Bluetooth LE manufacturer data (company ID `0x0553`, vendor ID `0x057E`, product IDs `0x2066`, `0x2067`, and `0x2069`) and bind to vendor GATT characteristics directly.
- **Proprietary bonding:** Pairing uses Nintendo's `0x15` command sequence over the command characteristic rather than standard Bluetooth LE Security Manager Protocol (SMP). That is why the OS Bluetooth settings screen cannot complete pairing—a limitation also noted by `joy2con`.
- **Bonding is optional on PC:** A host can skip the `0x15` bonding step and still receive input reports, but the player must hold the Sync button again on every reconnect. Once bonded with the host's Bluetooth address, pressing any button wakes the controller toward that PC.
- **Connection interval below the Bluetooth floor:** A real Switch 2 console runs a 5 ms connection interval, which is shorter than the 7.5 ms minimum in standard Bluetooth LE. Ordinary PC Bluetooth adapters and OS stacks often negotiate 15 ms or 30 ms instead.
- **Separate vibration channels, Write Without Response:** Switch 2 Pro, Joy-Con 2 left, and Joy-Con 2 right each expose a different vibration characteristic UUID. Command and vibration packets are sent with Write Without Response.
- **Wake advertisements carry a target host:** The 6-byte host address inside the advertisement is all zero while Sync is held, and holds the bonded host's address on a button wake. A host should ignore wake advertisements aimed at another device (such as a nearby Switch 2 console) and avoid writing to it.

For the 40-bit rumble sample format, frequency law, and 16-byte block framing, see [Monograph 12](12-switch-2-pro-and-joy-con-2-packets.md).

---

## 2. Project Comparison

All entries below were checked on GitHub (and local clones of `mkw-recomp` and `dkb-pc-recomp`) on 2026-12-29. Projects under GPL are described by behavior and linked only; no GPL code is copied here.

| Project | OS & Bluetooth Stack | Controllers | Pairing & Reconnect | Rumble Cadence & Payload | License | Real Hardware Tested (from sources read) |
|---|---|---|---|---|---|---|
| **[mkw-recomp](https://github.com/adriadam10/mkw-recomp)** (`601a975`) | Linux (BlueZ via D-Bus, `libdbus` via `dlopen`); Windows (WinRT C ABI) | Pro 2, Joy-Con 2 (L/R) | Hold Sync in-game; then any button reconnects. LED write every 1 s | ~15 ms, 3×5 ms slots; two-motor SDL rumble at fixed 160 / 320 Hz + 3 silent stop packets | MIT | Author owns none. User DamnFine815 tested Win 11 BT (15 ms interval, ~58–61 reports/s) and Pro 2 USB-C (rumble + gyro); BT rumble not reported separately |
| **[dkb-pc-recomp](https://github.com/Lucas-blip-png/dkb-pc-recomp)** (`44ba6b1` / `75e470d`) | Linux (BlueZ D-Bus); Windows (WinRT C ABI) | Pro 2, Joy-Con 2 (L/R) | Ported from `mkw-recomp` (Sync to bond, button to reconnect, 1 s LED keep-alive) | ~15 ms, 3×5 ms slots, 20 ms lag window, 250 ms idle cutoff; streams real game HD values (two-motor fallback) | GPL-3.0 | Automated protocol tests without hardware; I did not find real-hardware reports in the files I read |
| **[nxnative](https://github.com/seedds/nxnative)** (`5c1dd51`) | macOS, iOS / iPadOS (CoreBluetooth) | Pro 2, Joy-Con 2 (L/R) | Sync in-game; macOS bonds (button reconnects); iOS cannot read host BT address so Sync is needed each time | 15 ms timer, 3×5 ms slots, each game sample played once, combined cap `0.98`, 96 steps/oct (`333` = 110 Hz) | MIT | Real Joy-Con 2 (L/R) observed on macOS 27; Pro 2 pairing, buttons, sticks, and Home tested on real hardware (gyro not measured) |
| **[Lichii-Rewrite](https://github.com/zortos293/Lichii-Rewrite)** (`76bcb57`) | Windows (GATT); Linux (BlueZ via GDBus) | Pro 2, Joy-Con 2 (L/R) | Connects only in Sync mode; ignores other hosts; pairs Joy-Con halves in upper layer. I did not find bonding storage in `bluetooth.cpp` / `hub.cpp` | >= 12 ms between writes, 1 sample per packet, amplitude ceiling `450` | GPL-3.0 | I did not find real-hardware reports in the files I read |
| **[joy2con](https://github.com/jacc/joy2con)** (`b02fc62`) | Linux (Python, raw BLE ATT + `uhid` virtual Switch 1 pad) | Joy-Con 2 only (no Pro 2 yet) | Bonds from PC; button press reconnects | Resends every 10 ms while active; translates Switch 1 rumble to Switch 2 codes, cap `450` / `1023` | GPL-3.0 | Tested on 1 Linux setup (CachyOS, Linux 7.3, BlueZ 5.87, UGREEN BT 6.0, Joy-Con fw 2.1.4): kernel + SDL tested; Steam & Wine/Proton not tested |
| **[bluez-switch2](https://github.com/novakpetya/bluez-switch2)** (`b225600`) + **[linux-switch2](https://github.com/novakpetya/linux-switch2)** | Linux (BlueZ plugin + kernel driver) | Joy-Con 2 only | Plugin preloads recorded GATT table so BlueZ completes discovery; fixes 7.5 ms interval | Implemented in kernel driver (I did not read the kernel rumble cadence) | GPL-2.0-or-later / GPL-2.0 | Project README marks it inactive and closed to bug reports |
| **[Switch2Connect](https://github.com/TommyWabg/Switch2Connect)** (`3ec4266`; rumble read in **[Switch2Connect-Slim](https://github.com/GainzGoblin69/Switch2Connect-Slim)** `7a4c316`) | Windows 10/11 (Python, PC BT or ESP32-S3 bridge, virtual pad); also [Android port](https://github.com/Janovich228/Switch2ConnectAndroid) | Joy-Con 2, Pro 2, NSO GameCube | PC Bluetooth or ESP32-S3; Win 11 (build 22000+) preferred connection params | Slim fork targets ~66 Hz per pair and backs off under congestion | GPL-3.0 | User report in `mkw-recomp` #113 cites ~70 Hz on Win 11 BT and ~133 Hz via ESP32-S3 (second-hand, not measured by me) |
| **[pad2go](https://github.com/patrickdeangelis/pad2go)** (`6fa74a5`) | Windows, Linux, macOS (Go, `tinygo.org/x/bluetooth`; virtual Xbox / DualSense / Switch Pro; macOS DSU gyro only) | Joy-Con 2, Pro 2 | Hold Sync to bond, then button reconnects; macOS requires entering host BT address manually | 3×5 ms slots; README describes basic conversion from two-motor rumble. I did not find the send interval | GPL-3.0 | README notes handshake tested against a mock controller; I did not find real-hardware reports in the files I read |

---

## 3. Primary Reference: `mkw-recomp` (MIT)

If you want a clean starting point under a permissive license, start with `mkw-recomp` (`runtime/input/switch2.h`, `switch2.c`, `switch2_proto.h`, `linux_switch2.c`, `switch2_win.c`; GitHub commit `601a975`, MIT).

### 3.1 Clean Transport / Protocol Split

The strongest design decision in `mkw-recomp` is isolating the OS Bluetooth code behind a five-function table in `switch2.h`. Excerpt from [adriadam10/mkw-recomp](https://github.com/adriadam10/mkw-recomp) (`runtime/input/switch2.h`, MIT License):

```c
typedef struct {
    int (*write_cmd)(S2Link *l, const uint8_t *d, size_t n);   // to S2_UUID_CMD_WR, without response; 0 on failure
    int (*write_vib)(S2Link *l, const uint8_t *d, size_t n);   // to the vibration characteristic, if it has one
    int (*start_input)(S2Link *l);                              // notifications of S2_UUID_INPUT on
    void (*pump)(int ms);   // the transport's events for up to ms (replies and reports reach the session from here)
    void (*log_link)(S2Link *l);   // optional: the link's own figures in the log (Windows: its connection interval)
} S2LinkOps;
```

Everything in `switch2_proto.h` is header-only pure C with no OS headers, so command framing, advertisement filtering, stick calibration, and packet packing run in unit tests without a Bluetooth adapter. Everything in `switch2.c` sees a single thread:

- **Linux (`linux_switch2.c`):** Talks to BlueZ over the system D-Bus and loads `libdbus-1.so.3` at runtime with `dlopen`, avoiding a build-time D-Bus header dependency. Writes go out as `org.bluez.GattCharacteristic1.WriteValue` with `type = "command"` (Write Without Response).
- **Windows (`switch2_win.c`):** Uses WinRT Bluetooth LE interfaces through their C ABI. WinRT invokes event handlers on its own thread pool, so the handlers only enqueue incoming events and `pump()` drains them on the transport thread. On Windows 11, it queries `IBluetoothLEDevice6` to request `ThroughputOptimized` preferred connection parameters and logs the negotiated interval, latency, and timeout.

### 3.2 Handshake, Bonding, Keep-Alive, and Rumble

Once characteristics are discovered and reply notifications are subscribed, `switch2_handshake` runs a fixed sequence:
1. Read controller identity (`0x00013000`) to confirm VID `0x057E` and real PID.
2. If the controller advertised in Sync mode (`S2_ADV_PAIR`), send the four-step `0x15` bonding sequence (host address twice, two random 16-byte keys, done). After that, pressing any button wakes the controller toward this PC without holding Sync.
3. Read factory gyro calibration (used for right Joy-Con 2 only; left Joy-Con 2 and Pro 2 learn rest bias while still) and user/factory stick calibration.
4. Set and enable the console's feature bitmask, then subscribe to input notifications and expose the pad as a virtual SDL gamepad.
5. Rewrite the player LEDs once every second (`S2_LED_NS`): the controller drops the Bluetooth link after roughly 10 seconds with no write from the host.

For vibration, `switch2_tick()` runs every ~15 ms and writes a 33-byte packet containing three 5 ms samples, followed by 3 silent packets after rumble stops (in case a Write Without Response is lost). One important limit in `mkw-recomp` itself: `switch2.c` only forwards SDL's two-motor rumble at fixed 160 Hz (low) and 320 Hz (high), **not** the game's HD frequencies.

### 3.3 Reported Hardware Results

The `mkw-recomp` author states they do not own Switch 2 controllers. On 2026-11-13 in [discussion #113](https://github.com/adriadam10/mkw-recomp/discussions/113), user DamnFine815 (listed in [CREDITS](../CREDITS.md)) reported real-hardware tests on Windows 11:
- A Pro Controller 2 and both Joy-Con 2 halves connected over Bluetooth.
- Requesting Windows 11 `ThroughputOptimized` lowered the connection interval from 18.75 ms to 15 ms, giving roughly 58–61 reports per second, though input still felt slightly laggy ([comment](https://github.com/adriadam10/mkw-recomp/discussions/113#discussioncomment-19594257)).
- Over USB-C, the Pro Controller 2 had lower latency, with gyro and rumble working ([comment](https://github.com/adriadam10/mkw-recomp/discussions/113#discussioncomment-19600465)).
- In the comments I read, they did not report specifically on how rumble felt over Bluetooth.

---

## 4. Other Implementations

### 4.1 `dkb-pc-recomp` (GPL-3.0)

`dkb-pc-recomp` ([runtime/switch2.c](https://github.com/Lucas-blip-png/dkb-pc-recomp/blob/75e470d/runtime/switch2.c), `switch2_bluez.c`, `switch2_win.c`; local snapshot `44ba6b1`, GitHub `75e470d`) ports the BlueZ and WinRT architecture directly from `mkw-recomp` (credited in the file header) and upgrades the rumble path to real HD Rumble 2.

Instead of repeating fixed 160 / 320 Hz values, it logs the game's per-side low and high amplitudes and frequencies with timestamps, keeping two-motor SDL rumble only as a fallback. Every ~15 ms it pulls three 5 ms slots delayed by a 20 ms lag window so samples generated during the previous window are already in the ring before packing. If the game sends no vibration update for 250 ms, the stream is treated as silent and followed by 3 silent packets. The file header notes that encoding and sample scheduling are checked without hardware via `tests/switch2_rumble_test.c`; I did not find real-hardware test reports in the files I read.

### 4.2 `nxnative` (MIT — Where `mkw-neo` Now Lives)

`mkw-recomp` cites `seedds/mkw-neo` as the origin of its protocol header; when checked on 2026-12-29, the `seedds/mkw-neo` repository was no longer reachable. That code now lives in [seedds/nxnative](https://github.com/seedds/nxnative) (`dm/host/pad_switch2_apple.m`, `pad_switch2_apple.h`, `switch2_proto.h`, and test `dm/host/tests/t_switch2.c`; commit `5c1dd51`, MIT).

- **Transport:** CoreBluetooth shared across macOS and iOS/iPadOS, disabled by default behind a toggle. On macOS it asks for Apple's low-latency connection option to move from the 30 ms default down to 15 ms (not tested on iOS).
- **Pairing:** Sync in-game bonds on macOS so button press reconnects later. Because iOS does not expose the host's Bluetooth address, iOS sessions cannot bond and require holding Sync each time.
- **Rumble:** 15 ms timer packing three 5 ms slots so each game sample plays once, total two-band strength capped at `0.98`, and logarithmic frequency encoding at 96 steps per octave with code `333` = 110 Hz—the same sample law used by RenHDrum.
- **Real hardware:** File comments document observations on physical left and right Joy-Con 2 halves on macOS 27, plus real Pro 2 testing for pairing, buttons, sticks, and Home (gyro not measured).

### 4.3 `Lichii-Rewrite` (GPL-3.0)

[zortos293/Lichii-Rewrite](https://github.com/zortos293/Lichii-Rewrite) (`libs/host/input/`: `bluetooth.cpp`, `gatt_windows.cpp`, `gatt_linux.cpp`, `switch2.cpp`, `README.md`; commit `76bcb57`) implements Windows GATT and Linux BlueZ via GDBus.

It only connects to controllers advertising in Sync mode, ignores devices waking for another host, and combines two Joy-Con 2 halves into one logical pad in a higher layer. I did not find a bonding-storage step in `bluetooth.cpp` or `hub.cpp`. On the rumble path, it enforces a minimum 12 ms gap between writes, packs one sample per packet, caps combined amplitude at `450`, and cites RenHDrum in source comments.

One technical difference to watch when reading both codebases: `Lichii-Rewrite`'s `switch2.cpp` places the high band in the lower bit positions and uses a different frequency anchor (96 steps per octave starting from 10 Hz), whereas RenHDrum, `mkw-recomp`, and `nxnative` place the low band first with code `333` = 110 Hz. RenHDrum's layout matches Switch 2 console captures in `tests/switch2_console_golden.rs`. I did not find real-hardware test reports for `Lichii-Rewrite`'s Bluetooth path in the files I read.

### 4.4 `joy2con` (GPL-3.0)

[jacc/joy2con](https://github.com/jacc/joy2con) (commit `b02fc62`) is a Linux Python daemon for Joy-Con 2 (Pro 2 is not implemented yet). Rather than integrating into one game, it talks BLE ATT directly and exposes a virtual Switch 1 Joy-Con or Pro Controller through `uhid`, so the Linux kernel, SDL, and Steam can consume it without per-game Bluetooth code.

It bonds from the PC so subsequent button presses reconnect. While rumble is active, it resends packets every 10 ms, converting Switch 1 rumble into Switch 2 codes with a maximum amplitude of `450` out of `1023`—the source notes that full scale feels uncomfortably strong and that the Linux kernel uses the same cap. Its README records testing on one Linux setup (CachyOS, Linux 7.3, BlueZ 5.87, UGREEN Bluetooth 6.0 adapter, Joy-Con version 2.1.4): kernel and SDL paths were tested, while Steam and Wine/Proton were not.

### 4.5 `bluez-switch2` + `linux-switch2` (GPL-2.0-or-later / GPL-2.0)

[novakpetya/bluez-switch2](https://github.com/novakpetya/bluez-switch2) (commit `b225600`) and [novakpetya/linux-switch2](https://github.com/novakpetya/linux-switch2) split Joy-Con 2 support on Linux between a BlueZ plugin (built against BlueZ 5.87 by default) and a kernel driver for protocol, gyro, and rumble.

The plugin exists because stock BlueZ fails to finish discovering Joy-Con 2 secondary services; the plugin preloads a recorded GATT attribute table and sets a fixed 7.5 ms connection interval. The rumble send cadence lives inside the kernel driver, which I did not read. The README notes that the project is no longer actively developed and does not accept bug reports.

### 4.6 `Switch2Connect` (GPL-3.0)

[TommyWabg/Switch2Connect](https://github.com/TommyWabg/Switch2Connect) (commit `3ec4266`) is a Windows 10/11 Python application supporting Joy-Con 2, Pro 2, and the Switch 2 GameCube controller, presenting them to Windows as virtual controllers over either built-in PC Bluetooth or an ESP32-S3 bridge.

I read the rumble implementation in the fork [GainzGoblin69/Switch2Connect-Slim](https://github.com/GainzGoblin69/Switch2Connect-Slim) (commit `7a4c316`), not the upstream repository: it aims for roughly 66 Hz per pair and throttles back under congestion, and notes that preferred connection parameters require Windows 11 (build 22000 or newer). In the `mkw-recomp` discussion linked above, a user reported reaching ~70 Hz over Windows 11 Bluetooth and ~133 Hz through an ESP32-S3 bridge; that is a second-hand report, not a measurement of mine. There is also an Android port, [Switch2ConnectAndroid](https://github.com/Janovich228/Switch2ConnectAndroid) (GPL-3.0), of which I only read the repository description.

### 4.7 `pad2go` (GPL-3.0)

[patrickdeangelis/pad2go](https://github.com/patrickdeangelis/pad2go) (commit `6fa74a5`) is written in Go on top of `tinygo.org/x/bluetooth` for Windows, Linux, and macOS, exposing virtual Xbox, DualSense, or Switch Pro controllers (macOS provides gyro over DSU only).

Holding Sync bonds the controller so button presses reconnect; on macOS the user must enter the host Bluetooth address manually. Rumble packs three 5 ms slots using what the README calls a basic conversion from two-motor rumble; I did not find the send interval in the files I read. The README notes that the handshake is tested against a simulated controller; I did not find real-hardware reports in the files I read.

---

## 5. Practical Lessons for Host Authors

Six patterns show up repeatedly across the implementations above:

1. **Separate transport from protocol.** Follow the `S2LinkOps` pattern from `mkw-recomp`: keep BlueZ, WinRT, and CoreBluetooth in thin platform files, and keep framing, calibration, and packet packing in OS-free C or Rust that unit tests can verify without a controller.
2. **Never disturb controllers waking for another host.** Parse the 6-byte target address in the `0x0553` advertisement. Connect only on Sync (`00:00:00:00:00:00`) or when the target matches your own adapter; ignore everything else and write nothing to it.
3. **Pace at ~15 ms per 3-sample packet, and log the real link interval.** `mkw-recomp`, `dkb-pc-recomp`, `nxnative`, and RenHDrum (`RENHDRUM_PRO2_PERIOD_US` and `RENHDRUM_JOYCON2_PERIOD_US`) all use 15 ms (three 5 ms slots). Actual BLE connection intervals vary widely by OS and adapter—request low-latency parameters where the OS allows it (Windows 11 `ThroughputOptimized`, macOS low-latency option) and log both the negotiated interval and observed report rate.
4. **Keep the link alive with periodic host writes.** Without regular host traffic, Switch 2 controllers drop the BLE connection after roughly 10 seconds (`mkw-recomp` refreshes player LEDs once per second).
5. **Send multiple silent packets on stop.** Because rumble uses Write Without Response, a single stop packet can be dropped on a noisy radio. Both RenHDrum and `mkw-recomp` / `dkb-pc-recomp` emit 3 consecutive silent packets when vibration ends.
6. **Choose the amplitude ceiling on purpose.** RenHDrum defaults to `1002` (`RENHDRUM_PRO2_AMP_CEILING_DEFAULT`) for the Pro Controller 2 (`src/nintendo2/pro2.rs`) and documents `450` as the conservative cap for Joy-Con 2 ([Monograph 12](12-switch-2-pro-and-joy-con-2-packets.md)), matching the `450` ceiling chosen independently by `joy2con` and `Lichii-Rewrite`.

---

## 6. Plugging RenHDrum into Your Bluetooth Transport

Once your transport can write without response to a controller's vibration characteristic, RenHDrum handles sample encoding, 5 ms slot merging, 15 ms pacing, silence trails, and the 1-second idle watchdog:

- **Joy-Con 2 (`057E:2066` right, `057E:2067` left):**
  1. Create one encoder per connected half with `renhdrum_joycon2_create(is_right, 450)` (pass `450` for the conservative cap, or `0` for `1002`). If a single Joy-Con 2 is held sideways as a standalone pad, call `renhdrum_joycon2_set_solo(h, true)` so it merges left and right peaks within the ceiling.
  2. Push the game's 5 ms vibration values with `renhdrum_joycon2_push_half_sample`.
  3. On your 15 ms transport tick (`RENHDRUM_JOYCON2_PERIOD_US`), call `renhdrum_joycon2_build_report(h, now_us, buf33)`. When it returns `1`, write all `RENHDRUM_JOYCON2_REPORT_SIZE` (33) bytes directly to that half's vibration characteristic (`FA19B0FB-...` right, `289326CB-...` left).
  4. When two Joy-Con 2 halves share one Bluetooth radio, stagger the right half's writes by ~7 ms after the left half to avoid back-to-back radio collisions (see [Monograph 12 section 5.3](12-switch-2-pro-and-joy-con-2-packets.md#53-staggering-two-joy-con-2-halves-recomp-c-bridge)).
  5. On disconnect, emit 3 packets from `renhdrum_joycon2_silent_report` before calling `renhdrum_joycon2_destroy`.

- **Switch 2 Pro Controller (`057E:2069`) over Bluetooth:**
  - `renhdrum_pro2_create` / `renhdrum_pro2_push_half_sample` / `renhdrum_pro2_build_report` build the 64-byte USB report `0x02` (`RENHDRUM_PRO2_REPORT_SIZE`): byte `0` is `0x02`, bytes `1..17` are the left 16-byte block, bytes `17..33` are the right 16-byte block, and bytes `33..64` are zero padding.
  - Over Bluetooth LE (vibration characteristic `CC483F51-...`), transports such as `mkw-recomp` and `nxnative` write a 33-byte payload: `0x00` followed by the two 16-byte blocks—that is, `0x00` plus `report64[1..33]`.
  - On disconnect, build 3 silent packets via `renhdrum_pro2_silent_report` (sending `0x00` + `report64[1..33]` over BLE) before calling `renhdrum_pro2_destroy`.

Both Bluetooth paths remain **Experimental** until verified on real hardware. If you wire RenHDrum into a Switch 2 Bluetooth transport and try it on a real controller, please open a [controller-test report](../../.github/ISSUE_TEMPLATE/controller-test.yml) with your OS, adapter, negotiated connection interval, ceiling (`450` vs `1002`), and how both light and strong hits felt.

---

## Sources

All external repositories below were checked on 2026-12-29.

- **Protocol overview:** [ndeadly/switch2_controller_research](https://github.com/ndeadly/switch2_controller_research/blob/master/bluetooth_interface.md) (commit `a3306b4`, no license file; referenced only, no tables copied).
- **Primary reference (MIT):** [adriadam10/mkw-recomp](https://github.com/adriadam10/mkw-recomp) (`runtime/input/switch2.h`, `switch2.c`, `switch2_proto.h`, `linux_switch2.c`, `switch2_win.c`, commit `601a975`, MIT; [discussion #113](https://github.com/adriadam10/mkw-recomp/discussions/113) for SDL 3.4.18 note and Windows 11 hardware reports by DamnFine815).
- **Apple / CoreBluetooth reference (MIT):** [seedds/nxnative](https://github.com/seedds/nxnative) (`dm/host/pad_switch2_apple.m`, `pad_switch2_apple.h`, `switch2_proto.h`, `dm/host/tests/t_switch2.c`, commit `5c1dd51`, MIT; replaces `seedds/mkw-neo`, which was no longer reachable on 2026-12-29).
- **GPL implementations referenced by link and description only (no code copied):**
  - [Lucas-blip-png/dkb-pc-recomp](https://github.com/Lucas-blip-png/dkb-pc-recomp) (`runtime/switch2.c`, `switch2_bluez.c`, `switch2_win.c`; local `44ba6b1`, GitHub `75e470d`, GPL-3.0).
  - [zortos293/Lichii-Rewrite](https://github.com/zortos293/Lichii-Rewrite) (`libs/host/input/`, commit `76bcb57`, GPL-3.0).
  - [jacc/joy2con](https://github.com/jacc/joy2con) (commit `b02fc62`, GPL-3.0).
  - [novakpetya/bluez-switch2](https://github.com/novakpetya/bluez-switch2) (commit `b225600`, GPL-2.0-or-later) and [novakpetya/linux-switch2](https://github.com/novakpetya/linux-switch2) (GPL-2.0).
  - [TommyWabg/Switch2Connect](https://github.com/TommyWabg/Switch2Connect) (`3ec4266`, GPL-3.0), [GainzGoblin69/Switch2Connect-Slim](https://github.com/GainzGoblin69/Switch2Connect-Slim) (`7a4c316`, GPL-3.0), and [Janovich228/Switch2ConnectAndroid](https://github.com/Janovich228/Switch2ConnectAndroid) (GPL-3.0).
  - [patrickdeangelis/pad2go](https://github.com/patrickdeangelis/pad2go) (`6fa74a5`, GPL-3.0).
- **RenHDrum source and related monographs:** `src/nintendo2/pro2.rs`, `src/nintendo2/joycon2.rs`, `include/renhdrum.h`, `tests/switch2_console_golden.rs`, `tests/joycon2.rs`, [Monograph 12](12-switch-2-pro-and-joy-con-2-packets.md), and [CREDITS](../CREDITS.md).
