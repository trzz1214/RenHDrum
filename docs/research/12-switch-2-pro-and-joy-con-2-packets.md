# Monograph 12: Switch 2 Pro Controller and Joy-Con 2 Packets

This monograph documents the HD Rumble 2 packet formats implemented in RenHDrum 0.9.0 for the Nintendo Switch 2 Pro Controller (`057E:2069`) and Joy-Con 2 (`057E:2066` right, `057E:2067` left): bit layout, frequency and amplitude encoding, the `1002` and `450` strength ceilings, 15 ms report pacing, dual-half Bluetooth staggering, and how the protocol compares with the original Switch Pro Controller.

> [!IMPORTANT]
> **Status: Experimental.** I verified these bytes against public Switch 2 console captures and unit tests, but I do not own a Switch 2 Pro Controller or Joy-Con 2 and have not tested them on real hardware. If you have either controller and want to help verify loudness, wireless stability, or stop behavior, please send a report using the [controller-test issue form](../../.github/ISSUE_TEMPLATE/controller-test.yml).

---

## 1. Device Table and Ownership Boundary

RenHDrum only builds packet bytes. The host owns the physical transport—USB or Bluetooth—and decides when to call the encoder and forward each report.

In `src/device.rs` and `include/renhdrum.h`, Switch 2 HID devices are classified as follows:

| VID:PID | Controller | Family | Core Flags | Packet Built by RenHDrum | Transport Owner |
|---|---|---|---|---|---|
| `057E:2069` | Switch 2 Pro Controller | `RENHDRUM_FAMILY_SWITCH2` (`2`) | `RENHDRUM_DEVICE_EXPERIMENTAL` | 64-byte report `0x02` (`renhdrum_pro2_*`) | Patched SDL3 over USB (`0003-switch2-raw-hd-rumble.patch`), or host BLE link |
| `057E:2066` | Joy-Con 2 (right) | `RENHDRUM_FAMILY_SWITCH2` (`2`) | `RENHDRUM_DEVICE_EXPERIMENTAL \| RENHDRUM_DEVICE_JOYCON2` | 33-byte BT packet (`renhdrum_joycon2_*`) | Host Bluetooth link (no USB path) |
| `057E:2067` | Joy-Con 2 (left) | `RENHDRUM_FAMILY_SWITCH2` (`2`) | `RENHDRUM_DEVICE_EXPERIMENTAL \| RENHDRUM_DEVICE_JOYCON2` | 33-byte BT packet (`renhdrum_joycon2_*`) | Host Bluetooth link (no USB path) |
| `057E:2068` | Joy-Con 2 pair (virtual) | Host-combined | Not listed in core `TABLE` | None (host drives each half via `2066`/`2067`) | Host virtual pad; never write raw packets to a real `2068` |
| `057E:2073` | Switch 2 GameCube Controller | `RENHDRUM_FAMILY_NONE` (`0`) | `RENHDRUM_DEVICE_NO_HD_WRITE` (`2`) | Refused | Never send HD Rumble packets: the controller powers off |

`057E:2066` and `057E:2067` carry `RENHDRUM_DEVICE_JOYCON2` (`8`) so hosts know to call `renhdrum_joycon2_*` instead of `renhdrum_pro2_*`. Passing a Joy-Con 2 half to the Pro 2 builder produces the wrong report size and framing.

---

## 2. The 5-Byte (40-Bit) HD Rumble 2 Sample

Both the Switch 2 Pro Controller and Joy-Con 2 pack each 5 ms vibration sample into 5 bytes (40 bits, little-endian). Earlier pre-0.9.0 drafts placed the high band first; RenHDrum 0.9.0 puts the **low band first**, matching USB captures of a Switch 2 console driving a Pro Controller 2 (`ndeadly/switch2_controller_research`).

```text
Bit Range   Field   Width    Meaning
---------+--------+-------+---------------------------------------
 0 ..  9 | lf     | 10 b  | Low-band frequency code (0..=1023)
10 .. 19 | la     | 10 b  | Low-band amplitude code (0..=1023)
20 .. 29 | hf     | 10 b  | High-band frequency code (0..=1023)
30 .. 39 | ha     | 10 b  | High-band amplitude code (0..=1023)
```

In `src/nintendo2/pro2.rs`:

```rust
let x = (lf & 0x3FF) | ((la & 0x3FF) << 10) | ((hf & 0x3FF) << 20) | ((ha & 0x3FF) << 30);
```

### 2.1 Frequency Encoding (10-Bit Log2 Grid)

Frequency uses 96 steps per octave centered on code `333` = `110 Hz`:

$$f(\text{code}) = 110 \times 2^{(\text{code} - 333) / 96}\ \text{Hz}$$

Input frequencies in `freq_code(hz, default_hz)` are sanitized (non-finite values fall back to `default_hz`: `80.0 Hz` low, `160.0 Hz` high inside `push_half_sample`) and clamped to `[9.935, 16_034.0] Hz`. Between the two bracketing integer codes, RenHDrum picks the one closer in Hz.

Key checkpoints verified by `tests/switch2_console_golden.rs` and `src/nintendo2/pro2.rs`:

| Frequency | Code | Note |
|---|---|---|
| `<= 9.935 Hz` | `0` | Lower clamp |
| `110.0 Hz` | `333` | Anchor frequency |
| `160.0 Hz` | `385` | Idle low-band frequency |
| `320.0 Hz` | `481` | Idle high-band frequency |
| `400.0 Hz` | `512` | No longer flattened (old 9-bit cap ended at `511`) |
| `600.0 Hz` | `568` | Wideband high range |
| `640.5 Hz` | `577` | Matches `DanielZhangyc/smbw-mobile` microphone check |
| `1000.0 Hz` | `639` | High-band detail |
| `1252.0 Hz` | `670` | Top of Switch 1 high-band range |
| `>= 16_034.0 Hz` | `1023` | Upper clamp (`PRO2_FREQ_CODE_MAX`) |

Every frequency on the classic Switch 1 grid (`10 * 2^(k / 32)` for `k` in `118..=170`) lands cleanly on every third Switch 2 code: `3 * k + 1`.

### 2.2 Idle Sample and Console Capture Check

The console's idle sample—160 Hz low band and 320 Hz high band at zero amplitude—encodes to `[0x81, 0x01, 0x10, 0x1e, 0x00]` over both USB and BLE.

`tests/switch2_console_golden.rs` locks this idle sample plus 8 active samples extracted from `ndeadly/switch2_controller_research` (`captures/usb/rumble-procon-gccon.pcapng.gz`):

| Bytes | Low Code | Low Amp | High Code | High Amp |
|---|---|---|---|---|
| `81 01 10 1e 00` | `385` | `0` | `481` | `0` |
| `81 dd b3 dd 16` | `385` | `247` | `475` | `91` |
| `87 35 c4 1c 11` | `391` | `269` | `460` | `68` |
| `84 4d 34 5c 09` | `388` | `275` | `451` | `37` |
| `99 71 33 9c 0e` | `409` | `220` | `451` | `58` |
| `8a 79 52 1d 12` | `394` | `158` | `469` | `72` |
| `8d 59 a2 de 12` | `397` | `150` | `490` | `75` |
| `72 89 c2 5c 0f` | `370` | `162` | `460` | `61` |
| `63 35 71 1e 1a` | `355` | `77` | `487` | `104` |

Note on `silent_report`: RenHDrum's `silent_report` fills the three sample slots with `CodedSample::default()` (all zero bytes: `lf = 0, la = 0, hf = 0, ha = 0`), not `[0x81, 0x01, 0x10, 0x1e, 0x00]`. Whether zero-code idle behaves identically to 160 Hz / 320 Hz idle on real hardware has not been verified yet.

### 2.3 Linear Amplitude Encoding and Ratio Preservation

Unlike DualSense (`mode2_amp`), Switch 2 hardware receives **linear amplitudes** with the console's `0.98` scaling factor, identical in both Mode 0 (Switch 1 games) and Mode 2 (Switch 2 games).

In `amp_codes(low, high, ceiling)`:
1. Non-finite inputs (`NaN`, `±∞`) become `0.0`; finite inputs clamp to `[0.0, 1.0]`.
2. Let `sum = low + high`. Set `k = 0.98 / sum` if `sum > 1.0`, else `k = 0.98`.
3. Let `limit = min(ceiling, 1023) / 1023.0`. If `sum * k > limit`, lower `k = limit / sum`.
4. Return `((low * k * 1023.0) as u16, (high * k * 1023.0) as u16)`.

Because both bands share one multiplier `k`, their ratio stays intact when hitting the ceiling. For example, pushing `(0.2, 160 Hz, 0.1, 320 Hz)` yields `(la = 200, ha = 100)`, and pushing `(1.0, 160 Hz, 0.5, 320 Hz)` stays within `ceiling` with `la ≈ 2 * ha`.

> [!NOTE]
> The real Switch 2 console also attenuates specific frequencies using its own internal tables. RenHDrum does not have those tables, so loud high-frequency notes can come through stronger than on a console.

---

## 3. Strength Ceilings: `1002` vs `450`

Both `renhdrum_pro2_create(amp_ceiling)` and `renhdrum_joycon2_create(is_right, amp_ceiling)` enforce a combined limit across low and high bands (`la + ha <= ceiling`):

| Ceiling | Origin | Behavior |
|---|---|---|
| **`1002`** (`RENHDRUM_PRO2_AMP_CEILING_DEFAULT`, passed as `0`) | Switch 2 console limit (`floor(0.98 * 1023)`) | Default in RenHDrum 0.9.0. Light rumble is unchanged; strong impacts are no longer flattened. |
| **`450`** (explicitly pass `450`) | Conservative cap used by SDL and Linux | RenHDrum's previous default. Reduces maximum combined energy to ~45% of `1002`. Hosts that prefer a conservative cap (such as a reference Joy-Con 2 Bluetooth path) pass `450` explicitly. |

Passing `amp_ceiling > 1023` clamps to `1023`, and the `0.98` factor still holds the maximum sum to `1002` (verified by `amp_codes(1.0, 0.0, 2000) == (1002, 0)`).

Whether `1002` causes shell rattling on physical Pro 2 or Joy-Con 2 hardware has not been measured yet.

---

## 4. Report Framing

Each side uses one 16-byte block:
- Byte `0`: header `0x40 | (sample_count << 4) | (seq & 0x0F)`. RenHDrum always bundles `3` samples, so byte `0` is `0x70 | (seq & 0x0F)`.
- Bytes `1..6`: oldest 5 ms sample (`cur_slot - 3`).
- Bytes `6..11`: middle 5 ms sample (`cur_slot - 2`).
- Bytes `11..16`: newest 5 ms sample (`cur_slot - 1`).

The 4-bit sequence counter increments per report and wraps `15 -> 0`.

### 4.1 Switch 2 Pro Controller — 64-Byte Report `0x02`

```text
Offset    Length   Contents
--------+--------+------------------------------------------------
0x00    |  1 B   | Report ID: 0x02
0x01    | 16 B   | Left side block (0x70 | tid + 3 × 5-byte samples)
0x11    | 16 B   | Right side block (0x70 | tid + 3 × 5-byte samples)
0x21    | 31 B   | Zero padding (0x00)
```

Total size: `RENHDRUM_PRO2_REPORT_SIZE = 64` bytes.

On USB, `integrations/sdl3/sdl3-patches/0003-switch2-raw-hd-rumble.patch` lets `SDL_SendJoystickEffect` accept this exact report: it validates `057E:2069`, `size == 64`, and `bytes[0] == 0x02`, sends it straight via `SDL_HIDAPI_SendRumble`, syncs `ctx->rumble_seq`, and suppresses SDL's standard rumble timer for `100 ms` (`rumble_raw_until`) so stop packets are not overwritten.

### 4.2 Joy-Con 2 — 33-Byte Bluetooth Packet

```text
Offset    Length   Contents
--------+--------+------------------------------------------------
0x00    |  1 B   | 0x00
0x01    | 16 B   | This half's block (0x70 | seq + 3 × 5-byte samples)
0x11    | 16 B   | Exact duplicate of bytes 0x01..0x11
```

Total size: `RENHDRUM_JOYCON2_REPORT_SIZE = 33` bytes. `tests/joycon2.rs` confirms that bytes `1..17` equal the controller's own half of a `Pro2Rumble` report and that bytes `17..33` repeat bytes `1..17` identically.

If a host Bluetooth transport adds a 1-byte report ID header on top, the wire write becomes 34 bytes; hosts should also handle BLE links whose ATT payload limit is smaller than 33 bytes.

**Solo mode (`renhdrum_joycon2_set_solo`):** when a single Joy-Con 2 acts as the player's only controller, `solo = true` tells the encoder to accept both left and right samples, combine each 5 ms slot using `merge_peak` (keeping the louder amplitude and its frequency per band), and re-apply `limit(ceiling)` so `la + ha <= ceiling` (`tests/joycon2.rs`). Switching `solo` back to `false` clears the opposite side's buffered state.

---

## 5. Pacing, Buffering, Idle Stop, and Radio Staggering

### 5.1 15 ms Report Cadence and Late Builds

- **Slot width:** `PRO2_SLOT_US = 5_000 µs` (5 ms).
- **Slots per report:** `3`, so the send period is `15_000 µs` (`RENHDRUM_PRO2_PERIOD_US = RENHDRUM_JOYCON2_PERIOD_US = 15000`).
- **Same-slot merging:** multiple pushes landing in the same 5 ms slot merge with `merge_peak`, preserving short transients.
- **Gap holding:** when `slot > prev`, the held sample fills intervening slots inside an 8-slot ring (`SLOT_HISTORY = 8`).
- **No catch-up backlog:** if `build_report` runs late, it returns only the newest three slots `[cur_slot - 3, cur_slot - 2, cur_slot - 1]` and resets the anchor to `cur_slot` (`late_build_takes_newest_three_slots_without_backlog`).

### 5.2 Silence Trail and 1-Second Watchdog

- **Trailing silence:** once all 6 samples in a report (3 left, 3 right) are silent, `Pro2Rumble` emits `PRO2_SILENT_TRAIL_PACKETS = 3` silent reports (45 ms total), then returns `false` until a non-silent push restarts transmission.
- **Idle watchdog:** if `1_000_000 µs` (1 s) passes with no push at all, both sides clear to silence and emit the 3 silent trail reports before stopping.
- **Detach:** the `recomp-c` bridge sends 3 explicit `silent_report` packets on detach before freeing the encoder.

### 5.3 Staggering Two Joy-Con 2 Halves (`recomp-c` Bridge)

Two Joy-Con 2 halves share one Bluetooth radio. Writing both packets back-to-back risks wireless congestion and stuttering. In `integrations/recomp-c/bridge/renhdrum_recomp_bridge.c`:
- `RH_JC2_GAP_US = 7000` (7 ms, roughly half of the 15 ms period).
- The left half sends right away; the right half waits until at least 7 ms after the left half's last send.
- A packet already waiting (`held_us != 0`) is sent before building the next report so no packet is dropped when the OS timer is coarse.
- Automated bridge simulations (no physical radio) reduced simultaneous sends from `60/119` down to `0/118` on Windows and `0/119` on Linux with a fine clock (`0` dropped packets). With a coarse Windows timer, close sends still occurred (`32/69`), again with `0` dropped packets.
- After `RH_PRO2_FAILS_MAX = 100` consecutive `send_effect` failures, the bridge releases the controller back to normal rumble.

---

## 6. Comparison with Switch Pro Controller 1

| Property | Switch Pro Controller 1 (`057E:2009`) | Switch 2 Pro Controller (`057E:2069`) | Joy-Con 2 (`057E:2066` / `2067`) |
|---|---|---|---|
| **Rumble packet** | Subcommand `0x10` (10 B; 4 B left + 4 B right) | Report `0x02` (64 B; two 16 B blocks + zero pad) | 33 B BT packet (`0x00` + one 16 B block twice) |
| **Band order in sample** | High band then low band (4-byte packed word) | Low band then high band (5-byte 40-bit word) | Same as Switch 2 Pro |
| **Amplitude encoding** | 7-bit non-linear `HD_AMP_THRESHOLDS` (101 entries) | 10-bit linear, `0.98` scale, combined ceiling `1002` (or `450`) | Same as Switch 2 Pro |
| **Frequency encoding** | Log2 `10 * 2^(k/32)`, 40–1250 Hz, 8-bit encoded | Log2 `110 * 2^((code - 333) / 96)`, 10-bit (`0..=1023`), ~10–16,034 Hz | Same as Switch 2 Pro |
| **Samples per report** | 1 standard, or 2–3 packed AM/FM sub-samples | Always 3 fixed 5 ms samples per side | Always 3 fixed 5 ms samples (one half, repeated) |
| **Report period** | 15 ms USB; Detailed (5 ms) / Compatible on BT | 15 ms fixed | 15 ms fixed; right staggered 7 ms after left in bridge |
| **Switch 2 Mode 2 law** | `PRO_DEFAULT` (`T = 0.004`) + 25 ms `1.2x` low onset boost | Linear `0.98` unchanged in Mode 0 and Mode 2 | Linear `0.98` unchanged in Mode 0 and Mode 2 |
| **Idle stop** | 1 s watchdog + neutral `[0x00, 0x01, 0x40, 0x40]` | 1 s watchdog + 3 silent reports (`0x00` sample codes) | Same as Switch 2 Pro |
| **Transport** | USB and Bluetooth (SDL / HID) | USB (patched SDL3) and Bluetooth (host link) | Bluetooth only (host link) |
| **Verification status** | Hardware-verified (USB and Bluetooth) | Experimental (captures + unit tests) | Experimental (unit tests + bridge sim) |

See [Monograph 01](01-hd-rumble-packet-format.md) for the Switch 1 `0x10` layout and [Monograph 11](11-switch2-hd-rumble.md) for how Switch 2 games send vibration commands.

---

## 7. Verified vs Still Unverified

**Verified in software and captures:**
- Idle sample and all 8 active console capture samples match bit-for-bit (`tests/switch2_console_golden.rs`).
- Switch 1 frequency grid maps to `3 * k + 1`; high frequencies (`400`, `600`, `1000`, `1252 Hz`) are not clamped.
- Linear `0.98` scaling is identical in Mode 0 and Mode 2, non-finite values clean to `0`, and ceilings `450` and `1002` preserve the low/high ratio (`src/nintendo2/pro2.rs`, `tests/switch2_console_golden.rs`).
- 3-sample bundling, `tid` wrap (`0..=15`), 3 silent trail packets, late-build no-backlog, and 1 s idle timeout (`src/nintendo2/pro2.rs`).
- Joy-Con 2 half duplication matches `Pro2Rumble` byte-for-byte, and solo mode merges peaks within the ceiling (`tests/joycon2.rs`).
- C ABI null guards and report round-trip (`pro2_ffi_null_guards_and_report_roundtrip` in `src/ffi.rs`).
- Bridge 7 ms staggering simulation (fine clock `0/118` Windows, `0/119` Linux collisions; `0` dropped packets).
- SDL3 patch `0003-switch2-raw-hd-rumble.patch` validates VID/PID, size, report ID, syncs `rumble_seq`, and keeps the 100 ms suppression window.

**Experimental — not yet verified on physical hardware by me:**
- Switch 2 Pro Controller (`057E:2069`) over USB and Bluetooth: loudness and possible rattling at ceiling `1002` vs `450`, high-frequency strength without the console's attenuation tables, and long-session stability.
- Joy-Con 2 (`057E:2066` / `057E:2067`) over Bluetooth: connection reliability, ATT payload negotiation, dual-half radio congestion on real Bluetooth adapters, and solo-to-pair transitions during active rumble.
- Whether `silent_report` using all-zero sample codes stops both controllers as cleanly as the console's 160 Hz / 320 Hz zero-amplitude idle sample `[0x81, 0x01, 0x10, 0x1e, 0x00]`.

If you test either device on real hardware, please open a report using [controller-test.yml](../../.github/ISSUE_TEMPLATE/controller-test.yml) with your OS, connection type (USB or Bluetooth), ceiling setting, and how light and strong hits felt.

---

## Sources

- **RenHDrum source and tests:** `src/nintendo2/pro2.rs`, `src/nintendo2/joycon2.rs`, `src/device.rs`, `src/ffi.rs`, `include/renhdrum.h`, `tests/switch2_console_golden.rs`, `tests/joycon2.rs`, `integrations/sdl3/sdl3-patches/0003-switch2-raw-hd-rumble.patch`, `integrations/recomp-c/bridge/renhdrum_recomp_bridge.c`.
- **Console captures:** [ndeadly/switch2_controller_research](https://github.com/ndeadly/switch2_controller_research) (`captures/usb/rumble-procon-gccon.pcapng.gz`; no license file in source repository).
- **Frequency/amplitude code law & ceiling:** JakePre & nxnative Contributors, [nxnative PR #1349](https://github.com/seedds/nxnative/pull/1349) (MIT, referenced only).
- **Report layout documentation:** Jacques Gagnon, [BlueRetro](https://github.com/darthcloud/BlueRetro) (`sw2.h`, Apache-2.0, referenced only).
- **Acoustic pitch measurements:** [DanielZhangyc/smbw-mobile](https://github.com/DanielZhangyc/smbw-mobile) (MIT, code `577` ≈ `640.5 Hz`) and 101Leafy, [Fritchii PR #6](https://github.com/Frizti/Fritchii/pull/6) (referenced only).
- **Bluetooth timing reference:** [TohruUehera/NS2Pro-Bridge-Windows](https://github.com/TohruUehera/NS2Pro-Bridge-Windows) (MIT, referenced only).
- **Related monographs:** [Monograph 01](01-hd-rumble-packet-format.md) (Switch 1 `0x10` format) and [Monograph 11](11-switch2-hd-rumble.md) (Switch 2 IPC commands and Mode 2 routing).
