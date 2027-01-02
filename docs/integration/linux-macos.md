# Linux & macOS Guide (Tier 2)

## Support tiers

- **Windows (`x86_64`) — Tier 1:** Built, tested, and verified by me on physical controllers.
- **Linux (`x86_64`, Ubuntu 22.04 / glibc 2.35+; from `0.8.0` also `arm64`) & macOS (Apple Silicon `arm64`) — Tier 2:** Built and unit-tested in CI; I do not test these platforms on physical hardware. Community bug reports and PRs are welcome. Release assets are named `librenhdrum-linux-x64.so` (x64), `librenhdrum-linux-arm64.so` (ARM64, CI artifact `renhdrum-Linux-arm64`), and `librenhdrum.dylib` (macOS).

## Download or build

Download `librenhdrum-linux-x64.so` / `librenhdrum-linux-arm64.so` (Linux) or `librenhdrum.dylib` (macOS `arm64`) from [GitHub Releases](https://github.com/trzz1214/RenHDrum/releases) and verify against `SHA256SUMS.txt`:

```bash
sha256sum -c SHA256SUMS.txt --ignore-missing   # Linux
shasum -a 256 -c SHA256SUMS.txt               # macOS (with all release files present)
```

> **Note:** On Linux, if your host loader looks for `librenhdrum.so`, rename the verified release asset (`librenhdrum-linux-x64.so` or `librenhdrum-linux-arm64.so`) to `librenhdrum.so` after checking `SHA256SUMS.txt`.

To build from source, run `cargo build --release` (outputs under `target/release/`).

### Verify a download

Every release includes `SHA256SUMS.txt` (covering every library and header asset, sorted by name — excluding SHA256SUMS.txt itself and release-manifest.json) and a machine-readable `release-manifest.json` so hosts and build scripts can verify checksums, sizes, and ABI compatibility automatically:

```json
{
  "schema_version": 1,
  "version": "0.9.3",
  "abi_min_compatible": "0.6.0",
  "msrv": "1.87",
  "assets": [{ "filename": "renhdrum.dll", "sha256": "...", "size_bytes": 123456 }]
}
```

`abi_min_compatible` is the oldest host ABI version that can drop in the downloaded library without rebuilding (for example, `0.6.0` means hosts built against `0.6.x`–`0.9.2` headers can load `0.9.3` directly). The manifest also records `project` and `git_commit`.

## Use the prebuilt release in CI

You do not need Rust to use RenHDrum in CI: download the prebuilt library and check it against `SHA256SUMS.txt`. Pin an exact release tag (replace `v0.9.3` below with the release tag you target), never `latest`, so a new release cannot change your build by surprise. Verify the exact asset filename on the GitHub Release page before committing your workflow URL.

```yaml
- name: Fetch RenHDrum (prebuilt, pinned)
  run: |
    base=https://github.com/trzz1214/RenHDrum/releases/download/v0.9.3
    curl -fsSLO "$base/librenhdrum-linux-x64.so"   # Linux ARM64: librenhdrum-linux-arm64.so; macOS: librenhdrum.dylib; Windows: renhdrum.dll
    curl -fsSLO "$base/SHA256SUMS.txt"
    sha256sum -c SHA256SUMS.txt --ignore-missing   # macOS: shasum -a 256 -c SHA256SUMS.txt --ignore-missing
    mv librenhdrum-linux-x64.so librenhdrum.so     # optional: if your host searches for librenhdrum.so
```

## Filenames, `.app` layout, and Gatekeeper

- **Linux:** Release assets are arch-suffixed (`librenhdrum-linux-x64.so`, `librenhdrum-linux-arm64.so`), while building from source outputs `target/release/librenhdrum.so`. Rename the downloaded file to `librenhdrum.so` (or `renhdrum.so`) if your host searches for that name.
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
KERNEL=="hidraw*", ATTRS{idVendor}=="057e", ATTRS{idProduct}=="2066", MODE="0660", TAG+="uaccess"
KERNEL=="hidraw*", ATTRS{idVendor}=="057e", ATTRS{idProduct}=="2067", MODE="0660", TAG+="uaccess"
KERNEL=="hidraw*", ATTRS{idVendor}=="057e", ATTRS{idProduct}=="2069", MODE="0660", TAG+="uaccess"
KERNEL=="hidraw*", KERNELS=="*057E:2006*", MODE="0660", TAG+="uaccess"
KERNEL=="hidraw*", KERNELS=="*057E:2007*", MODE="0660", TAG+="uaccess"
KERNEL=="hidraw*", KERNELS=="*057E:2009*", MODE="0660", TAG+="uaccess"
KERNEL=="hidraw*", KERNELS=="*057E:2066*", MODE="0660", TAG+="uaccess"
KERNEL=="hidraw*", KERNELS=="*057E:2067*", MODE="0660", TAG+="uaccess"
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

## Recomp C bridge on Linux

`integrations/recomp-c/bridge/renhdrum_recomp_bridge.c` builds on Linux; keep `renhdrum_posix.h` beside it and link with `-lpthread -ldl -lm`:

```bash
gcc -std=c11 -Wall -Wextra -Iinclude -Iintegrations/recomp-c/bridge -c integrations/recomp-c/bridge/renhdrum_recomp_bridge.c
```

- Put the library beside the executable as `librenhdrum.so` (the bridge finds the folder through `/proc/self/exe`). `renhdrum.ini` is read and written in the same folder.
- SDL must be a shared library that is already loaded (`libSDL3.so.0` or `libSDL2-2.0.so.0`). With SDL linked statically, the bridge claims no pad and the host keeps its normal rumble.
- A wired DualSense is matched to its audio device by SDL's container ID, then by the first free device; the Windows lookup has no Linux counterpart.
- Raw packets need `hidraw` access (rules above). Not tested on a real pad by me.
- For experimental Steam Deck trackpad tones and the Linux `/dev/hidraw` guard, see [steam-deck.md](steam-deck.md).
