# Linux & macOS Guide (Tier 2)

## Support tiers

- **Windows (`x86_64`) — Tier 1:** Built, tested, and verified by me on physical controllers.
- **Linux (`x86_64`, Ubuntu 22.04 / glibc 2.35+; from `0.8.0` also `arm64`, `librenhdrum.so`, CI artifact `renhdrum-Linux-arm64`) & macOS (Apple Silicon `arm64`) — Tier 2:** Built and unit-tested in CI; I do not test these platforms on physical hardware. Community bug reports and PRs are welcome.

## Download or build

Download `librenhdrum.so` (Linux) or `librenhdrum.dylib` (macOS) from [GitHub Releases](https://github.com/trzz1214/RenHDrum/releases) and verify against `SHA256SUMS`:

```bash
sha256sum -c SHA256SUMS --ignore-missing   # Linux
shasum -a 256 -c SHA256SUMS               # macOS (with all release files present)
```

To build from source, run `cargo build --release` (outputs under `target/release/`).

## Use the prebuilt release in CI

You do not need Rust to use RenHDrum in CI: download the prebuilt library and check it against `SHA256SUMS`. Pin an exact release tag (here `v0.8.0`), never `latest`, so a new release cannot change your build by surprise.

```yaml
- name: Fetch RenHDrum (prebuilt, pinned)
  run: |
    base=https://github.com/trzz1214/RenHDrum/releases/download/v0.8.0
    curl -fsSLO "$base/librenhdrum.so"      # macOS: librenhdrum.dylib; Windows: renhdrum.dll
    curl -fsSLO "$base/SHA256SUMS"
    sha256sum -c SHA256SUMS --ignore-missing   # macOS: shasum -a 256 -c SHA256SUMS --ignore-missing
```

## Filenames, `.app` layout, and Gatekeeper

- **Linux:** The library is named `librenhdrum.so`. If a host searches for `renhdrum.so`, renaming the file works.
- **macOS (`.app` bundle):** Place `librenhdrum.dylib` inside `Contents/Frameworks/` and add `@executable_path/../Frameworks` to the host executable's rpath (`install_name` is already `@rpath/librenhdrum.dylib`).
- **Base-path loaders:** If a host searches relative to its base directory (for example `SDL_GetBasePath()`, which resolves to `Contents/Resources/` inside a macOS `.app`), either place `librenhdrum.dylib` there or add `Contents/Frameworks/` to the host's search paths.
- **Signing / Gatekeeper:** The CI-built `.dylib` is ad-hoc signed. Hosts shipping a `.app` bundle should re-sign it with their own identity; for local testing of a direct download, clear quarantine with `xattr -d com.apple.quarantine librenhdrum.dylib`.

## Linux `udev` rules (`hidraw` access)

Create `/etc/udev/rules.d/70-renhdrum.rules` so non-root users can access supported controllers over USB and Bluetooth:

```udev
# Sony DualSense & DualSense Edge (USB / Bluetooth)
KERNEL=="hidraw*", ATTRS{idVendor}=="054c", ATTRS{idProduct}=="0ce6", MODE="0660", TAG+="uaccess"
KERNEL=="hidraw*", ATTRS{idVendor}=="054c", ATTRS{idProduct}=="0df2", MODE="0660", TAG+="uaccess"
KERNEL=="hidraw*", KERNELS=="*054C:0CE6*", MODE="0660", TAG+="uaccess"
KERNEL=="hidraw*", KERNELS=="*054C:0DF2*", MODE="0660", TAG+="uaccess"

# Nintendo Switch Joy-Con, Pro Controller, and Switch 2 Pro (USB / Bluetooth)
KERNEL=="hidraw*", ATTRS{idVendor}=="057e", ATTRS{idProduct}=="2006", MODE="0660", TAG+="uaccess"
KERNEL=="hidraw*", ATTRS{idVendor}=="057e", ATTRS{idProduct}=="2007", MODE="0660", TAG+="uaccess"
KERNEL=="hidraw*", ATTRS{idVendor}=="057e", ATTRS{idProduct}=="2009", MODE="0660", TAG+="uaccess"
KERNEL=="hidraw*", ATTRS{idVendor}=="057e", ATTRS{idProduct}=="2069", MODE="0660", TAG+="uaccess"
KERNEL=="hidraw*", KERNELS=="*057E:2006*", MODE="0660", TAG+="uaccess"
KERNEL=="hidraw*", KERNELS=="*057E:2007*", MODE="0660", TAG+="uaccess"
KERNEL=="hidraw*", KERNELS=="*057E:2009*", MODE="0660", TAG+="uaccess"
KERNEL=="hidraw*", KERNELS=="*057E:2069*", MODE="0660", TAG+="uaccess"
```

Reload the rules and reconnect your controller:

```bash
sudo udevadm control --reload-rules && sudo udevadm trigger
```

## Config file path

On Linux and other Unix systems, `renhdrum-settings.txt` (used by `renhdrum_settings_resolve` / Brontide) is read from `$XDG_CONFIG_HOME/RenHDrum/renhdrum-settings.txt`, falling back to `~/.config/RenHDrum/renhdrum-settings.txt` when `XDG_CONFIG_HOME` is unset, empty, or relative.

## DualSense audio haptics

For 4-channel 48 kHz USB audio haptics via SDL3 and the Bluetooth audio limitation, see [Known Technical Limitations](architecture.md#4-known-technical-limitations).
