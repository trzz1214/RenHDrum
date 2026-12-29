#!/usr/bin/env python3
"""check-host: verify that a host project's copy of the RenHDrum bridge is untouched.

Check only, never patches host code. Standard library only.

  python tools/check-host.py --manifest MANIFEST.json --host path/to/host
  python tools/check-host.py --tu-kiem        # self test in a temp dir

It does two things:
  1. Compares the SHA256 of the bridge files found in the host (matched by file name,
     searched recursively) with the SHA256 in MANIFEST.json (from renhdrum-bridge-X.Y.Z.zip).
     Line endings are ignored: git may check the same file out as LF or CRLF.
  2. Compares the version in the host's copy of renhdrum.h with the DLL version pinned in the
     host's download/config scripts (a line mentioning "renhdrum" followed by X.Y.Z).
     Markdown is not read: changelogs rightly mention old versions.
Exit 0 = clean, 1 = a mismatch or missing file, 2 = usage error.
"""
import argparse
import hashlib
import json
import re
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
CHECKED_SUFFIXES = (".c", ".h")
CONFIG_SUFFIXES = {".cmake", ".txt", ".ps1", ".sh", ".bat", ".cmd", ".yml", ".yaml", ".json", ".toml", ".py"}
SKIP_DIRS = {".git", "node_modules", "target", "build", "out", "dist", "__pycache__", "renhdrum-tools"}  # renhdrum-tools: check-host-action.yml
PIN_RE = re.compile(r"renhdrum[^\r\n]{0,60}?(\d+\.\d+\.\d+)", re.IGNORECASE)
HEADER_VER_RE = re.compile(r"#define\s+RENHDRUM_VERSION\s+0x([0-9A-Fa-f]{6})")


def sha256(path: Path) -> str:
    return hashlib.sha256(path.read_bytes().replace(b"\r\n", b"\n")).hexdigest()


def walk(host: Path):
    for p in host.rglob("*"):
        if p.is_file() and not (set(p.relative_to(host).parts[:-1]) & SKIP_DIRS):
            yield p


def check(manifest: dict, host: Path) -> list:
    problems = []
    by_name = {}
    for p in walk(host):
        by_name.setdefault(p.name, []).append(p)
    for arc, want in sorted(manifest["files"].items()):
        name = arc.rsplit("/", 1)[-1]
        if not name.endswith(CHECKED_SUFFIXES):
            continue
        found = by_name.get(name, [])
        if not found:
            problems.append(f"missing: {name} (expected from {arc})")
            continue
        for p in found:
            if sha256(p) != want:
                problems.append(f"modified: {p.relative_to(host)} differs from the bridge {manifest['bridge_version']}")
    header_ver = None
    for p in by_name.get("renhdrum.h", []):
        m = HEADER_VER_RE.search(p.read_text(encoding="utf-8", errors="replace"))
        if m:
            v = int(m.group(1), 16)
            header_ver = f"{v >> 16}.{(v >> 8) & 0xFF}.{v & 0xFF}"
            break
    if header_ver:
        for p in walk(host):
            if p.suffix.lower() not in CONFIG_SUFFIXES or p.name == "renhdrum.h":
                continue
            try:
                text = p.read_text(encoding="utf-8", errors="replace")
            except OSError:
                continue
            for m in PIN_RE.finditer(text):
                if m.group(1) != header_ver:
                    problems.append(
                        f"version: {p.relative_to(host)} pins renhdrum {m.group(1)} but renhdrum.h is {header_ver}"
                    )
    return problems


def run(manifest_path: Path, host: Path) -> int:
    manifest = json.loads(manifest_path.read_text(encoding="utf-8"))
    problems = check(manifest, host)
    for line in problems:
        print(line)
    if problems:
        print(f"check-host: {len(problems)} problem(s)")
        return 1
    print(f"check-host: OK (bridge {manifest['bridge_version']})")
    return 0


def self_test() -> int:
    sys.dont_write_bytecode = True  # never leave __pycache__ / .pyc behind
    sys.path.insert(0, str(ROOT / "tools"))
    import importlib.util

    spec = importlib.util.spec_from_file_location("pack_bridge", ROOT / "tools" / "pack-bridge.py")
    pack_bridge = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(pack_bridge)
    with tempfile.TemporaryDirectory() as tmp:
        tmp = Path(tmp)
        zpath = pack_bridge.pack(ROOT, tmp / "dist")
        import zipfile

        with zipfile.ZipFile(zpath) as z:
            manifest = json.loads(z.read("MANIFEST.json"))
            host = tmp / "host"
            (host / "third_party" / "renhdrum").mkdir(parents=True)
            for arc in manifest["files"]:
                if arc.endswith(CHECKED_SUFFIXES):
                    (host / "third_party" / "renhdrum" / arc.rsplit("/", 1)[-1]).write_bytes(z.read(arc))
        ver = manifest["core_version"]
        (host / "fetch.ps1").write_text(f"$url = 'releases/renhdrum-{ver}-windows.zip'\n", encoding="utf-8")
        mpath = tmp / "MANIFEST.json"
        mpath.write_text(json.dumps(manifest), encoding="utf-8")
        # Must not raise a false alarm: a changelog, and this script checked out by the sample Action.
        (host / "CHANGELOG.md").write_text("- RenHDrum 0.1.0 -> newer\n", encoding="utf-8")
        (host / "renhdrum-tools" / "tools").mkdir(parents=True)
        (host / "renhdrum-tools" / "tools" / "check-host.py").write_bytes(Path(__file__).read_bytes())
        assert run(mpath, host) == 0, "clean host must pass"
        for f in (host / "third_party" / "renhdrum").iterdir():
            f.write_bytes(f.read_bytes().replace(b"\r\n", b"\n").replace(b"\n", b"\r\n"))
        assert run(mpath, host) == 0, "CRLF checkout must pass"
        bridge_c = host / "third_party" / "renhdrum" / "renhdrum_recomp_bridge.c"
        bridge_c.write_text(bridge_c.read_text(encoding="utf-8") + "\n/* hand edit */\n", encoding="utf-8")
        assert run(mpath, host) == 1, "hand-edited bridge must fail"
        bridge_c.write_bytes(zipfile.ZipFile(zpath).read("bridge/renhdrum_recomp_bridge.c"))
        (host / "fetch.ps1").write_text("$url = 'releases/renhdrum-0.1.0-windows.zip'\n", encoding="utf-8")
        assert run(mpath, host) == 1, "stale DLL pin must fail"
    print("check-host --tu-kiem: OK")
    return 0


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--manifest", help="MANIFEST.json from renhdrum-bridge-X.Y.Z.zip")
    ap.add_argument("--host", help="host project directory")
    ap.add_argument("--tu-kiem", action="store_true", help="self test in a temporary directory")
    args = ap.parse_args()
    if args.tu_kiem:
        return self_test()
    if not args.manifest or not args.host:
        ap.print_usage()
        return 2
    return run(Path(args.manifest), Path(args.host))


if __name__ == "__main__":
    sys.exit(main())
