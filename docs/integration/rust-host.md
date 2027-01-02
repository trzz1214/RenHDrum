# Using RenHDrum from a Rust Host

This guide covers using the `renhdrum` crate directly from a Rust project via crates.io, including projects that already link their own libopus.

## 1. Which route to use

| Your project | Use |
|---|---|
| Rust project | The [`renhdrum` crate](https://crates.io/crates/renhdrum) from crates.io |
| C, C++, or C# project | `renhdrum.dll` / `librenhdrum.so` / `librenhdrum.dylib` with [`include/renhdrum.h`](../../include/renhdrum.h) |
| Project that must vendor its sources | Copy a release tag from GitHub |

## 2. Add the crate

Run:

```bash
cargo add renhdrum
```

Links: [crates.io](https://crates.io/crates/renhdrum) and [docs.rs](https://docs.rs/renhdrum).

Requirements:
- Rust 1.87 or newer.
- A C compiler, because the default build compiles the bundled Opus 1.5.2 sources.

## 3. Minimal example

Push what the game sends, then call `tick` on your timer. Times are in microseconds.

```rust
use renhdrum::NintendoHdEngine;

// USB, Switch Pro Controller
let mut pad = NintendoHdEngine::new(false, true);
let now_us = 1_000_000;

// Strength (0.0 to 1.0), pitch (Hz): low note, then high note.
// First line: left hand. Second line: right hand.
pad.push_sample(
    now_us,
    0.5, 160.0, 0.5, 320.0,
    0.5, 160.0, 0.5, 320.0,
);

let mut packet = [0u8; 10];
if pad.tick(now_us, &mut packet) {
    // Send `packet` to the controller.
}
```

For DualSense audio haptics, Xbox four-motor mapping, and other modules, see the [crate documentation](https://docs.rs/renhdrum).

## 4. Your project already has libopus

Starting in `0.9.2`, the bundled Opus build is gated behind the `bundled-opus` feature (enabled by default). Turn it off when your project already links its own libopus:

```toml
[dependencies]
renhdrum = { version = "0.9.3", default-features = false }
```

With `bundled-opus` disabled, the final program must link a libopus library that provides these four symbols:
- `opus_encoder_get_size`
- `opus_encoder_init`
- `opus_encode_float`
- `opus_encoder_ctl`

Notes:
- I tested this path with Opus 1.5.2.
- The encoder state uses a fixed 51,200-byte buffer. If `opus_encoder_get_size(2)` does not fit in 51,200 bytes, initialization leaves the encoder unready, it reports an error, and the Bluetooth speaker stays silent.
- Opus is only used for the DualSense speaker over Bluetooth.
- Cargo also builds the crate's `cdylib` target when it compiles a dependency. With `bundled-opus` off, that build allows unresolved Opus symbols at link time on MSVC and macOS so compilation succeeds, so the resulting `renhdrum.dll` (or `.so` / `.dylib`) is not for shipping.

## 5. What stays the host's job

RenHDrum does not open the controller or send packets. Your host still finds and opens the controller, runs the timer loop, sends the packets over USB or Bluetooth, and handles disconnects.

See:
- [Integration overview](README.md)
- [Host integration checklist](checklist.md)
- [Haptic profiles](haptic-profiles.md)

## 6. Upgrading

Check [UPGRADING.md](../../UPGRADING.md) and [CHANGELOG.md](../../CHANGELOG.md) before bumping the crate version. Published versions never change.
