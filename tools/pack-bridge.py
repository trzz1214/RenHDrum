#!/usr/bin/env python3
"""Pack the recomp-c bridge into renhdrum-bridge-X.Y.Z.zip with a MANIFEST.json.

Reads only integrations/recomp-c/ (bridge sources + README) and include/renhdrum.h.
The manifest holds the bridge version and the SHA256 of every packed file, so a host
can later verify its copy with tools/check-host.py. Standard library only.

  python tools/pack-bridge.py [--out DIR]
  python tools/pack-bridge.py --tu-kiem      # self test in a temp dir
"""
import argparse
import fnmatch
import hashlib
import json
import re
import sys
import tempfile
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent

# (path relative to repo root, name inside the zip)
SOURCES = [
    ("integrations/recomp-c/bridge/renhdrum_recomp_bridge.c", "bridge/renhdrum_recomp_bridge.c"),
    ("integrations/recomp-c/bridge/renhdrum_recomp_bridge.h", "bridge/renhdrum_recomp_bridge.h"),
    ("integrations/recomp-c/bridge/renhdrum_posix.h", "bridge/renhdrum_posix.h"),
    ("integrations/recomp-c/surface/rh_surface.c", "surface/rh_surface.c"),
    ("integrations/recomp-c/surface/rh_surface.h", "surface/rh_surface.h"),
    ("integrations/recomp-c/README.md", "README.md"),
    ("include/renhdrum.h", "include/renhdrum.h"),
]
# Host UI patches and art never belong in the bridge package.
FORBIDDEN = ["*song-rung*", "*song_rung*", "*SteamGridDB*", "*.patch"]


def header_version(root: Path) -> str:
    text = (root / "include" / "renhdrum.h").read_text(encoding="utf-8")
    m = re.search(r"#define\s+RENHDRUM_VERSION\s+0x([0-9A-Fa-f]{6})", text)
    if not m:
        raise SystemExit("pack-bridge: RENHDRUM_VERSION not found in include/renhdrum.h")
    v = int(m.group(1), 16)
    return f"{v >> 16}.{(v >> 8) & 0xFF}.{v & 0xFF}"


def bridge_version(root: Path) -> str:
    text = (root / "integrations/recomp-c/bridge/renhdrum_recomp_bridge.c").read_text(encoding="utf-8")
    m = re.search(r'#define\s+RH_BRIDGE_VERSION_STRING\s+"([^"]+)"', text)
    if not m:
        raise SystemExit("pack-bridge: RH_BRIDGE_VERSION_STRING not found in the bridge")
    return m.group(1)


def sha256(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def pack(root: Path, out_dir: Path) -> Path:
    core = header_version(root)
    ver = bridge_version(root)
    if ver != core:
        raise SystemExit(f"pack-bridge: bridge version {ver} != header version {core}")
    files = {}
    for rel, arc in SOURCES:
        if any(fnmatch.fnmatch(rel.lower(), pat.lower()) for pat in FORBIDDEN):
            raise SystemExit(f"pack-bridge: forbidden file in source list: {rel}")
        # Always LF, so the package is identical whatever git autocrlf did to the checkout.
        files[arc] = (root / rel).read_bytes().replace(b"\r\n", b"\n")
    manifest = {
        "bridge_version": ver,
        "core_version": core,
        "files": {arc: sha256(data) for arc, data in sorted(files.items())},
    }
    out_dir.mkdir(parents=True, exist_ok=True)
    zpath = out_dir / f"renhdrum-bridge-{ver}.zip"
    with zipfile.ZipFile(zpath, "w", zipfile.ZIP_DEFLATED) as z:
        for arc, data in sorted(files.items()):
            z.writestr(arc, data)
        z.writestr("MANIFEST.json", json.dumps(manifest, indent=2) + "\n")
    return zpath


def self_test() -> int:
    with tempfile.TemporaryDirectory() as tmp:
        zpath = pack(ROOT, Path(tmp))
        with zipfile.ZipFile(zpath) as z:
            names = set(z.namelist())
            manifest = json.loads(z.read("MANIFEST.json"))
            assert "MANIFEST.json" in names
            assert set(manifest["files"]) == {arc for _, arc in SOURCES}, "manifest file list"
            for arc, digest in manifest["files"].items():
                assert sha256(z.read(arc)) == digest, f"hash mismatch {arc}"
            for n in names:
                assert not any(fnmatch.fnmatch(n.lower(), p.lower()) for p in FORBIDDEN), n
        assert zpath.name == f"renhdrum-bridge-{manifest['bridge_version']}.zip"
    print("pack-bridge --tu-kiem: OK")
    return 0


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--out", default=str(ROOT / "dist"), help="output directory (default: dist/)")
    ap.add_argument("--tu-kiem", action="store_true", help="self test in a temporary directory")
    args = ap.parse_args()
    if args.tu_kiem:
        return self_test()
    print(pack(ROOT, Path(args.out)))
    return 0


if __name__ == "__main__":
    sys.exit(main())
