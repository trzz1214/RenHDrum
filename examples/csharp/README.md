# Minimal C# Integration Example

This example demonstrates how to P/Invoke `renhdrum.dll` (`librenhdrum.so` on Linux `x86_64`, `librenhdrum.dylib` on macOS `arm64`, Tier 2) from .NET using modern C# `LibraryImport`.

## Prerequisites

- .NET 8.0 SDK or later
- Compiled or prebuilt `renhdrum.dll` / `librenhdrum.so` / `librenhdrum.dylib` (from [GitHub Releases](https://github.com/trzz1214/RenHDrum/releases) or `cargo build --release`)

## Building and Running

```bash
# 1. Build the RenHDrum native library
cargo build --release

# 2. Build the C# example project
dotnet build -c Release

# 3. Copy the native library adjacent to the executable
# Windows:
copy ..\..\target\release\renhdrum.dll bin\Release\net8.0\
# Linux / macOS (Tier 2):
# cp ../../target/release/librenhdrum.so bin/Release/net8.0/     # Linux
# cp ../../target/release/librenhdrum.dylib bin/Release/net8.0/  # macOS

# 4. Run the executable
dotnet run -c Release --no-build
```

## Expected Output

```text
RenHDrum C# Integration Example (Version 0x000702)
Emitted Subcommand 0x10 packet at t=15 ms:
  10 01 ...
RenHDrum C# tick loop completed successfully.
```
