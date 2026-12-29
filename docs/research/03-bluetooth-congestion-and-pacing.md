# Monograph 03: Bluetooth Congestion & Token Bucket Pacing

This monograph examines the root causes of packet congestion, input lag, and wireless disconnects over Bluetooth, presenting the 150 ms refresh timer, Write-After-Input gating, and the two Bluetooth modes now exposed by RenHDrum (**Detailed (5 ms)** and **Compatible**), alongside the legacy 3-tier Token Bucket scheduler retained in the core for Ryuhdr compatibility.

---

## 1. Anatomy of Bluetooth Congestion in Upstream SDL

Bluetooth Classic (Basic Rate / Enhanced Data Rate) operates as a **half-duplex** radio link: a device cannot transmit and receive simultaneously on the same channel. In standard emulation configurations:

1. **Aggressive 50 ms Resend Period**: Upstream SDL repeatedly re-sends the active vibration packet every 50 ms even when the vibration state has not changed.
2. **Blocking Sleep**: After dispatching a HID rumble report, upstream SDL executes a mandatory `SDL_Delay(10)` (10 ms sleep) inside the rumble worker thread.
3. **Input Starvation**: While an output report is queued (`SDL_GetAtomicInt(&ctx->device->rumble_pending) > 0`), the driver skips calling `ReadInput()`.

When a game dispatches vibration updates at 60 Hz (every ~16.6 ms) while the controller streams gyro and button input at 66 Hz (every ~15 ms), the Bluetooth radio queue saturates. Output reports collide with incoming packets, resulting in severe packet loss, delayed button inputs (up to 150-300 ms lag), and sudden wireless disconnects.

---

## 2. Pacing Solutions

To resolve radio saturation without sacrificing responsiveness, RenHDrum and the patched SDL3 transport layer introduce three coordinated mechanisms:

### A. Extended 150 ms Bluetooth Refresh Interval
When the vibration amplitude is steady, the keep-alive retransmission interval is increased from 50 ms to **150 ms** (`HD_RUMBLE_BT_REFRESH_MS`). This reduces wireless transmission traffic by $66.7\%$ during sustained rumble, keeping the radio clear for input reports.

### B. Write-After-Input Gating
Instead of dispatching rumble packets asynchronously at arbitrary clock intervals, the host gates Bluetooth writes immediately after receiving an input report:
1. When an input report arrives, the controller radio has just finished transmitting and entered receive mode.
2. The patched driver immediately dispatches the pending rumble packet.
3. A minimum spacing of **20 ms** (`HD_RUMBLE_BT_WRITE_MS`) is strictly enforced between consecutive output writes.

### C. Idle-Gated 5 ms Framing
On high-quality Bluetooth controllers (e.g. Intel/Broadcom Bluetooth 5.0+ adapters), the driver checks whether the HID output endpoint is idle before dispatching. If the radio is busy, the write is dropped or merged with the next window rather than queued.

---

## 3. Token Bucket Tiers & Legacy Levels (`HD_BT_LEVELS`)

To accommodate varying radio environments (crowded 2.4 GHz RF spectrum, USB dongle distances, and different Bluetooth stack implementations), `HD_BT_LEVELS` originally provided a 3-tier Token Bucket pacing algorithm (now kept as legacy tiers 1–3 for Ryuhdr compatibility, alongside level 4 **Compatible** as the fallback default):

```
+---------------------------------------------------------------------------------------------------+
| Level 1: Stable       | Interval: 60 ms | Burst: 2.0 | Refill: 100 ms | Amp Steps: 2              |
| Level 2: Balanced     | Interval: 45 ms | Burst: 3.0 | Refill:  80 ms | Amp Steps: 1              |
| Level 3: Quality      | Interval: 35 ms | Burst: 4.0 | Refill:  65 ms | Amp Steps: 0              |
| Level 4: Compatible   | Interval: 32 ms | Burst: 1.0 | Refill:  32 ms | send_latest, resend 40 ms |
+---------------------------------------------------------------------------------------------------+
```

### Physical Calibration Parameters

```rust
// In src/encoding/standard.rs and tests/guardrails.rs
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HdBtLevel {
    pub level: i32,
    pub name: &'static str,
    pub spacing_ms: i32,
    pub burst: f64,
    pub refill_ms: f64,
    pub amp_steps: i32,
    pub high_freq: i32,
    pub low_freq: i32,
    pub stop_priority: bool,
    /// Send the newest sample instead of the held peak (level 4).
    pub send_latest: bool,
    /// Re-send a still-rumbling packet after this many ms; 0 = never.
    pub resend_ms: i32,
}

pub const HD_BT_LEVELS: [HdBtLevel; 4] = [
    HdBtLevel {
        level: 1,
        name: "Stable",
        spacing_ms: 60,
        burst: 2.0,
        refill_ms: 100.0,
        amp_steps: 2,
        high_freq: 16,
        low_freq: 4,
        stop_priority: false,
        send_latest: false,
        resend_ms: 0,
    },
    HdBtLevel {
        level: 2,
        name: "Balanced",
        spacing_ms: 45,
        burst: 3.0,
        refill_ms: 80.0,
        amp_steps: 1,
        high_freq: 8,
        low_freq: 2,
        stop_priority: true,
        send_latest: false,
        resend_ms: 0,
    },
    HdBtLevel {
        level: 3,
        name: "Quality",
        spacing_ms: 35,
        burst: 4.0,
        refill_ms: 65.0,
        amp_steps: 0,
        high_freq: 4,
        low_freq: 1,
        stop_priority: true,
        send_latest: false,
        resend_ms: 0,
    },
    // amp_steps / freq 0: any change counts as real (hd_is_small_change only skips diffs <= these).
    HdBtLevel {
        level: 4,
        name: "Compatible",
        spacing_ms: 32,
        burst: 1.0,
        refill_ms: 32.0,
        amp_steps: 0,
        high_freq: 0,
        low_freq: 0,
        stop_priority: true,
        send_latest: true,
        resend_ms: 40,
    },
];
```

### Operational Dynamics

- **`stop_priority = true`**: When the game commands a stop (amplitude zero), the token bucket allows the stop packet to preempt regular rate limits, ensuring vibration cuts off instantly without lingering buzz.
- **Slew Rate Clamping**: `amp_steps`, `high_freq`, and `low_freq` restrict large instantaneous jumps, smoothing the frequency gradient across Bluetooth packets.
- **Burst Allowance**: During brief combat explosions or note attacks, the bucket permits up to $N$ rapid bursts before enforcing the steady-state interval.

### Finding 2026-11-13: the "level 3 only" lock and level 4

- The old rule "5 ms envelope on Bluetooth only at level 3" (B027, 08/11) has no counterpart in Ryuhdr: `HdApplyBtFast` needs only card B1. The congestion it was meant to avoid was never measured. The core now follows Ryuhdr: `bt_fast` alone enables the envelope; the level then only matters for the fallback path.
- Level 4 "Compatible" is the fallback (5 ms off, or SDL unpatched): newest sample instead of the held peak, one value per packet, at least 32 ms apart, a still-rumbling packet is resent every 40 ms, no note accent. Idea from Hookshot PR #1213 (idea only, own code). Outside the core, Bluetooth now exposes only two modes: **Detailed (5 ms)** (default on patched SDL) and **Compatible**; levels 1–3 remain in `HD_BT_LEVELS` only to match Ryuhdr.

### Silence Watchdog (`0.6.1`–`0.9.0`)

In `src/backend/nintendo_hd.rs`, `SILENCE_WATCHDOG_MS` is `1000` (1 s). If the game stops submitting new samples while the last sent packet was non-silent, the engine pushes silence itself so a single stop packet goes out instead of leaving a controller buzzing indefinitely.

### Scope & Related Monographs

- **Dropped approach:** Locking the 5 ms Bluetooth envelope to level 3 only had no counterpart in Ryuhdr, and the congestion it was meant to prevent was never measured. It was removed in favor of `bt_fast` alone.
- **Other Bluetooth transports:** DualSense Bluetooth audio haptics (`0x36` / `0x32`, 10.667 ms cadence) are covered in [Monograph 05](05-dualsense-audio-haptics.md). Switch 2 Pro Controller and Joy-Con 2 Bluetooth packet formats (15 ms cadence, 7 ms dual-half staggering) are covered in [Monograph 12](12-switch-2-pro-and-joy-con-2-packets.md) and [Monograph 15](15-connecting-switch-2-controllers.md).

---

## Sources

- `src/encoding/standard.rs` (`HD_BT_LEVELS`, `HdBtLevel`) and `tests/guardrails.rs` in this repository.
- `src/backend/nintendo_hd.rs` (`KEEP_ALIVE_TIMEOUT_MS`, `SILENCE_WATCHDOG_MS`) in this repository.
- `integrations/sdl3/sdl3-patches/0001-hdrumble.patch` and `0002-hdrumble-idle-write.patch` (`HD_RUMBLE_BT_REFRESH_MS`, Write-After-Input gating).
- Ryuhdr reference implementation (`Ryujinx.Input.SDL2/Rumble/`, `HdApplyBtFast`).
- Hookshot PR #1213 (idea reference for level 4 `send_latest` fallback; implemented independently).
