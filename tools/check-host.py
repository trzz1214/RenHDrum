#!/usr/bin/env python3
"""check-host: verify a host project's RenHDrum integration (bridge, package, source).

Check only, never patches host code. Standard library only.

  python tools/check-host.py --manifest MANIFEST.json --host path/to/host
  python tools/check-host.py --package path/to/release.zip [--dll-sha256 HEX]
  python tools/check-host.py --host path/to/host --source [--exceptions FILE]
  python tools/check-host.py --tu-kiem        # self test in a temp dir

Checks:
  1. (--manifest --host) Compares SHA256 of bridge files in the host with MANIFEST.json
     (line endings ignored) and checks pinned DLL versions against renhdrum.h.
  2. (--package DIR|ZIP) Checks sdl-patch (SDL3.dll exports), dll (renhdrum.dll PE and
     optional SHA256), and game-audio (no bundled game audio or rumble files).
  3. (--source --host) Checks pad-hints (rh_sdl_hints / renhdrum_sdl_hints / RAWINPUT
     within 80 lines before SDL gamepad/joystick init), audio-once (hos_sdl_init guards
     SDL_InitSubSystem unless the bridge provides rh_sdl_audio_init_once), and dll-path
     (no bare LoadLibrary("renhdrum.dll")).

Intentional exceptions live in <host>/renhdrum-host.json (or --exceptions FILE):
  {"exceptions": {"sdl-patch": "reason"}}
A FAIL with a non-empty string reason is reported as NOTE and does not block.
Exit 0 = clean (WARN/NOTE allowed), 1 = failure, 2 = usage error.
"""
import argparse
import hashlib
import json
import re
import struct
import sys
import tempfile
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
CHECKED_SUFFIXES = (".c", ".h")
SOURCE_SUFFIXES = {".c", ".cc", ".cpp", ".cxx", ".h", ".hpp"}
CONFIG_SUFFIXES = {".cmake", ".txt", ".ps1", ".sh", ".bat", ".cmd", ".yml", ".yaml", ".json", ".toml", ".py"}
SKIP_DIRS = {".git", "node_modules", "target", "build", "out", "dist", "__pycache__", "renhdrum-tools"}  # renhdrum-tools: check-host-action.yml
TEST_DIRS = {"test", "tests"}
PIN_RE = re.compile(r"renhdrum[^\r\n]{0,60}?(\d+\.\d+\.\d+)", re.IGNORECASE)
HEADER_VER_RE = re.compile(r"#define\s+RENHDRUM_VERSION\s+0x([0-9A-Fa-f]{6})")

SDL_PATCH_EXPORTS = (
    "SDL_HDRumbleSetNoQueue",
    "SDL_HDRumbleSetNoQueueBluetooth",
    "SDL_HDRumbleSetBluetoothAfterInput",
)
GAME_AUDIO_RE = re.compile(r"\.(bwav|bars|wem|bnk|szd|bnvib|nca|nup)(\.zs)?$", re.IGNORECASE)
C_TOKEN_RE = re.compile(r'//[^\n]*|/\*.*?\*/|"(?:\\.|[^"\\])*"|\'(?:\\.|[^\'\\])*\'', re.DOTALL)
PAD_INIT_RE = re.compile(r"\b(SDL_Init\w*)\s*\([^)]*\b(?:SDL_)?INIT_(?:GAMEPAD|JOYSTICK)\b", re.IGNORECASE)
HINT_CALL_RE = re.compile(
    r"^(?!\s*(?:static\s+|extern\s+|inline\s+|const\s+)*"
    r"(?:void|int|bool|unsigned|long|short|char|uint\d+_t|int\d+_t)\s+\*?\s*(?:rh|renhdrum)_sdl_hints\s*\()"
    r"[^\n]*(?:rh|renhdrum)_sdl_hints\s*\("
    r"|HINT_JOYSTICK_RAWINPUT\b|\"SDL_JOYSTICK_RAWINPUT\"",
    re.MULTILINE,
)
HOS_SDL_INIT_RE = re.compile(r"\bhos_sdl_init\s*\([^)]*\)\s*\{")
AUDIO_GUARD_RE = re.compile(r"SDL_WasInit|\bstatic\b|\bheld\b|\balready\b", re.IGNORECASE)
BARE_LOAD_RE = re.compile(r'\bLoadLibrary(?:Ex)?[AW]?\s*\(\s*(?:TEXT\s*\(\s*)?L?"renhdrum\.dll"', re.IGNORECASE)


def sha256(path: Path) -> str:
    return hashlib.sha256(path.read_bytes().replace(b"\r\n", b"\n")).hexdigest()


def walk(host: Path):
    for p in host.rglob("*"):
        if p.is_file() and not (set(p.relative_to(host).parts[:-1]) & SKIP_DIRS):
            yield p


def strip_c_comments(text: str) -> str:
    """Strip C/C++ comments while preserving line numbers and string literals."""
    def repl(m: re.Match) -> str:
        s = m.group(0)
        if s.startswith("//"):
            return ""
        if s.startswith("/*"):
            return "\n" * s.count("\n")
        return s

    return C_TOKEN_RE.sub(repl, text)


def extract_brace_body(text: str, open_brace_idx: int) -> str:
    """Return text inside matching braces starting at open_brace_idx."""
    depth = 1
    i = open_brace_idx + 1
    n = len(text)
    while i < n and depth > 0:
        ch = text[i]
        if ch == "{":
            depth += 1
        elif ch == "}":
            depth -= 1
        i += 1
    return text[open_brace_idx + 1:i - 1 if depth == 0 else n]


def pe_exports(data: bytes) -> set:
    """Read exported symbol names from a PE32/PE32+ binary using struct."""
    try:
        if len(data) < 0x40 or data[:2] != b"MZ":
            raise ValueError("not a PE file")
        pe = struct.unpack_from("<I", data, 0x3C)[0]
        if pe + 24 > len(data) or data[pe:pe + 4] != b"PE\0\0":
            raise ValueError("missing PE signature")
        num_sections = struct.unpack_from("<H", data, pe + 6)[0]
        opt_size = struct.unpack_from("<H", data, pe + 20)[0]
        opt_off = pe + 24
        if opt_size < 2 or opt_off + opt_size > len(data):
            raise ValueError("invalid optional header")
        magic = struct.unpack_from("<H", data, opt_off)[0]
        if magic == 0x20B:
            dd_off = opt_off + 112
        elif magic == 0x10B:
            dd_off = opt_off + 96
        else:
            raise ValueError("unknown PE optional header magic")
        if dd_off + 8 > opt_off + opt_size:
            raise ValueError("missing export directory entry")
        exp_rva = struct.unpack_from("<I", data, dd_off)[0]
        if exp_rva == 0:
            return set()
        sec_off = opt_off + opt_size
        sections = []
        for i in range(num_sections):
            entry = sec_off + 40 * i
            if entry + 40 > len(data):
                raise ValueError("truncated section table")
            vs, va, rs, rp = struct.unpack_from("<IIII", data, entry + 8)
            sections.append((vs, va, rs, rp))

        def rva_to_off(rva: int) -> int:
            for vs, va, rs, rp in sections:
                if va <= rva < va + max(vs, rs):
                    off = rp + (rva - va)
                    if off >= len(data):
                        raise ValueError("RVA points past end of file")
                    return off
            raise ValueError("RVA outside sections")

        exp_off = rva_to_off(exp_rva)
        if exp_off + 40 > len(data):
            raise ValueError("truncated export directory")
        num_names = struct.unpack_from("<I", data, exp_off + 24)[0]
        names_rva = struct.unpack_from("<I", data, exp_off + 32)[0]
        if num_names == 0:
            return set()
        names_off = rva_to_off(names_rva)
        if names_off + 4 * num_names > len(data):
            raise ValueError("truncated export name table")
        exports = set()
        for i in range(num_names):
            name_rva = struct.unpack_from("<I", data, names_off + 4 * i)[0]
            p = rva_to_off(name_rva)
            end = data.find(b"\0", p)
            if end < 0:
                raise ValueError("unterminated export name")
            exports.add(data[p:end].decode("ascii", "replace"))
        return exports
    except (struct.error, IndexError) as exc:
        raise ValueError(str(exc)) from exc


def check_package(package: Path, dll_sha256: str | None = None) -> list:
    """Check a release directory or zip package. Returns (status, id, message) tuples."""
    results = []
    if package.is_dir():
        all_names = [p.relative_to(package).as_posix() for p in package.rglob("*") if p.is_file()]
        dll_readers = {
            p.relative_to(package).as_posix(): p.read_bytes
            for p in package.rglob("*")
            if p.is_file() and p.suffix.lower() == ".dll"
        }
        zf = None
    else:
        zf = zipfile.ZipFile(package)
        all_names = [info.filename for info in zf.infolist() if not info.is_dir()]
        dll_readers = {
            name: (lambda n=name: zf.read(n))
            for name in all_names
            if name.lower().endswith(".dll")
        }
    try:
        audio_files = [n for n in all_names if GAME_AUDIO_RE.search(n)]
        if audio_files:
            sample = ", ".join(audio_files[:5])
            results.append(("FAIL", "game-audio", f"found {len(audio_files)} game audio/rumble file(s): {sample}"))
        else:
            results.append(("OK", "game-audio", "no game audio or rumble files found"))

        sdl_dlls = sorted(n for n in dll_readers if n.lower().rsplit("/", 1)[-1] == "sdl3.dll")
        if not sdl_dlls:
            results.append(("WARN", "sdl-patch", "SDL3.dll not found in package"))
        for name in sdl_dlls:
            data = dll_readers[name]()
            short_sha = hashlib.sha256(data).hexdigest()[:12]
            try:
                exports = pe_exports(data)
            except ValueError as exc:
                results.append(("FAIL", "sdl-patch", f"{name}: cannot read PE exports ({exc})"))
                continue
            missing = [sym for sym in SDL_PATCH_EXPORTS if sym not in exports]
            if missing:
                results.append(("FAIL", "sdl-patch", f"{name}: missing patched export(s): {', '.join(missing)} (sha {short_sha})"))
            else:
                results.append(("OK", "sdl-patch", f"{name}: all 3 patched exports present (sha {short_sha})"))

        rh_dlls = sorted(n for n in dll_readers if n.lower().rsplit("/", 1)[-1] == "renhdrum.dll")
        if not rh_dlls:
            results.append(("WARN", "dll", "renhdrum.dll not found in package (may be statically linked)"))
        want_sha = dll_sha256.strip().lower() if dll_sha256 else None
        for name in rh_dlls:
            data = dll_readers[name]()
            full_sha = hashlib.sha256(data).hexdigest()
            try:
                exports = pe_exports(data)
            except ValueError as exc:
                results.append(("FAIL", "dll", f"{name}: cannot read PE exports ({exc})"))
                continue
            if want_sha and full_sha != want_sha:
                results.append(("FAIL", "dll", f"{name}: SHA-256 {full_sha[:12]} does not match {want_sha[:12]}"))
            elif want_sha:
                results.append(("OK", "dll", f"{name}: valid PE with {len(exports)} export(s), SHA-256 matches {full_sha[:12]}"))
            else:
                results.append(("OK", "dll", f"{name}: valid PE with {len(exports)} export(s), sha {full_sha[:12]}"))
    finally:
        if zf is not None:
            zf.close()
    return results


def _is_bridge_path(rel_posix: str, name: str) -> bool:
    return "renhdrum_recomp_bridge" in rel_posix.lower() or name.lower() == "renhdrum.h"


def check_source(host: Path) -> list:
    """Check host C/C++ source rules. Returns (status, id, message) tuples."""
    results = []
    sources = {}
    bridge_has_audio_once = False
    for p in walk(host):
        rel = p.relative_to(host)
        parent_parts_lower = {part.lower() for part in rel.parts[:-1]}
        if parent_parts_lower & TEST_DIRS:
            continue
        if p.suffix.lower() not in SOURCE_SUFFIXES:
            continue
        try:
            raw = p.read_text(encoding="utf-8", errors="replace").replace("\r\n", "\n")
        except OSError:
            continue
        stripped = strip_c_comments(raw)
        rel_posix = rel.as_posix()
        if _is_bridge_path(rel_posix, p.name):
            if "rh_sdl_audio_init_once" in stripped:
                bridge_has_audio_once = True
            continue
        sources[rel_posix] = stripped

    # pad-hints: rh_sdl_hints() / renhdrum_sdl_hints() or RAWINPUT hint within 80 lines before init.
    pad_sites = 0
    pad_missing = []
    for rel_posix, text in sorted(sources.items()):
        lines = text.split("\n")
        for m in PAD_INIT_RE.finditer(text):
            fn = m.group(1).lower()
            if "wasinit" in fn or "quit" in fn:
                continue
            pad_sites += 1
            line_idx = text[:m.start()].count("\n")
            window = "\n".join(lines[max(0, line_idx - 80):line_idx])
            if not HINT_CALL_RE.search(window):
                pad_missing.append(f"{rel_posix}:{line_idx + 1}")
    if pad_sites == 0:
        results.append(("WARN", "pad-hints", "no SDL gamepad or joystick init call found"))
    elif pad_missing:
        results.append(("FAIL", "pad-hints", f"missing SDL hints before {len(pad_missing)} init call(s): {', '.join(pad_missing[:5])}"))
    else:
        results.append(("OK", "pad-hints", f"{pad_sites} gamepad/joystick init call(s) have hints set beforehand"))

    # audio-once: hos_sdl_init must guard SDL_InitSubSystem unless the bridge provides rh_sdl_audio_init_once.
    if bridge_has_audio_once:
        results.append(("OK", "audio-once", "bridge provides rh_sdl_audio_init_once"))
    else:
        found_hos_sdl_init = False
        unguarded = []
        for rel_posix, text in sorted(sources.items()):
            for m in HOS_SDL_INIT_RE.finditer(text):
                found_hos_sdl_init = True
                body = extract_brace_body(text, m.end() - 1)
                if re.search(r"\bSDL_InitSubSystem\s*\(", body):
                    if not AUDIO_GUARD_RE.search(body):
                        line_no = text[:m.start()].count("\n") + 1
                        unguarded.append(f"{rel_posix}:{line_no}")
        if not found_hos_sdl_init:
            results.append(("WARN", "audio-once", "hos_sdl_init not found"))
        elif unguarded:
            results.append(("FAIL", "audio-once", f"hos_sdl_init calls SDL_InitSubSystem without a once guard: {', '.join(unguarded[:5])}"))
        else:
            results.append(("OK", "audio-once", "hos_sdl_init guards SDL_InitSubSystem"))

    # dll-path: disallow bare LoadLibrary*("renhdrum.dll").
    bare_loads = []
    for rel_posix, text in sorted(sources.items()):
        for m in BARE_LOAD_RE.finditer(text):
            line_no = text[:m.start()].count("\n") + 1
            bare_loads.append(f"{rel_posix}:{line_no}")
    if bare_loads:
        results.append(("FAIL", "dll-path", f"bare LoadLibrary(\"renhdrum.dll\") call(s): {', '.join(bare_loads[:5])}"))
    else:
        results.append(("OK", "dll-path", "no bare LoadLibrary(\"renhdrum.dll\") calls found"))

    return results


def load_exceptions(exceptions_path: Path | None) -> dict:
    if not exceptions_path or not exceptions_path.is_file():
        return {}
    data = json.loads(exceptions_path.read_text(encoding="utf-8"))
    exc = data.get("exceptions", {})
    return exc if isinstance(exc, dict) else {}


def apply_exceptions(results: list, exceptions: dict) -> list:
    out = []
    for status, cid, msg in results:
        reason = exceptions.get(cid)
        if status == "FAIL" and isinstance(reason, str) and reason.strip():
            out.append(("NOTE", cid, f"{msg} | reason: {reason.strip()}"))
        else:
            out.append((status, cid, msg))
    return out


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


def run_checks(
    manifest_path: Path | None = None,
    host: Path | None = None,
    package: Path | None = None,
    dll_sha256: str | None = None,
    source: bool = False,
    exceptions_path: Path | None = None,
) -> int:
    failed = False
    if manifest_path:
        if run(manifest_path, host) != 0:
            failed = True
    results = []
    if package:
        results.extend(check_package(package, dll_sha256))
    if source:
        results.extend(check_source(host))
    if results:
        exc_file = exceptions_path or (host / "renhdrum-host.json" if host else None)
        results = apply_exceptions(results, load_exceptions(exc_file))
        for status, cid, msg in results:
            print(f"{status} {cid} {msg}")
        if any(status == "FAIL" for status, _, _ in results):
            failed = True
    return 1 if failed else 0


def _build_test_pe(export_names: list) -> bytes:
    """Build a minimal PE32+ DLL image containing an export table for self_test."""
    sec_rva = 0x1000
    sec_raw = 0x200
    names_blob = bytearray()
    name_rvas = []
    exp_dir_size = 40
    addr_table_off = exp_dir_size
    addr_table_size = 4 * len(export_names)
    names_table_off = addr_table_off + addr_table_size
    names_table_size = 4 * len(export_names)
    ord_table_off = names_table_off + names_table_size
    ord_table_size = 2 * len(export_names)
    strings_off = ord_table_off + ord_table_size
    for sym in export_names:
        name_rvas.append(sec_rva + strings_off + len(names_blob))
        names_blob.extend(sym.encode("ascii") + b"\0")
    rdata = bytearray(strings_off + len(names_blob))
    # IMAGE_EXPORT_DIRECTORY (40 bytes)
    struct.pack_into("<I", rdata, 16, 1)  # OrdinalBase
    struct.pack_into("<I", rdata, 20, len(export_names))  # NumberOfFunctions
    struct.pack_into("<I", rdata, 24, len(export_names))  # NumberOfNames
    struct.pack_into("<I", rdata, 28, sec_rva + addr_table_off)
    struct.pack_into("<I", rdata, 32, sec_rva + names_table_off)
    struct.pack_into("<I", rdata, 36, sec_rva + ord_table_off)
    for i, nrva in enumerate(name_rvas):
        struct.pack_into("<I", rdata, addr_table_off + 4 * i, sec_rva + 0x100)
        struct.pack_into("<I", rdata, names_table_off + 4 * i, nrva)
        struct.pack_into("<H", rdata, ord_table_off + 2 * i, i)
    rdata[strings_off:] = names_blob
    # Pad section to 0x200 alignment
    sec_size = ((len(rdata) + 0x1FF) // 0x200) * 0x200
    rdata_padded = bytes(rdata).ljust(sec_size, b"\0")

    pe_off = 0x80
    opt_size = 0xF0  # PE32+ standard (112) + 16 data directories (128)
    headers = bytearray(sec_raw)
    headers[0:2] = b"MZ"
    struct.pack_into("<I", headers, 0x3C, pe_off)
    headers[pe_off:pe_off + 4] = b"PE\0\0"
    struct.pack_into("<H", headers, pe_off + 4, 0x8664)  # AMD64
    struct.pack_into("<H", headers, pe_off + 6, 1)  # NumberOfSections
    struct.pack_into("<H", headers, pe_off + 20, opt_size)
    opt_off = pe_off + 24
    struct.pack_into("<H", headers, opt_off, 0x20B)  # PE32+
    struct.pack_into("<I", headers, opt_off + 108, 16)  # NumberOfRvaAndSizes
    struct.pack_into("<II", headers, opt_off + 112, sec_rva, len(rdata))  # Export Directory
    sec_hdr = opt_off + opt_size
    headers[sec_hdr:sec_hdr + 8] = b".rdata\0\0"
    struct.pack_into("<IIII", headers, sec_hdr + 8, len(rdata), sec_rva, len(rdata_padded), sec_raw)
    return bytes(headers) + rdata_padded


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

        # Package checks: directory and zip with minimal synthetic PE files.
        good_sdl = _build_test_pe(list(SDL_PATCH_EXPORTS))
        bad_sdl = _build_test_pe(list(SDL_PATCH_EXPORTS[:-1]))
        good_rh = _build_test_pe(["renhdrum_version", "renhdrum_check_abi"])
        good_rh_sha = hashlib.sha256(good_rh).hexdigest()

        pkg_ok = tmp / "pkg_ok"
        pkg_ok.mkdir()
        (pkg_ok / "SDL3.dll").write_bytes(good_sdl)
        (pkg_ok / "renhdrum.dll").write_bytes(good_rh)
        res = dict((cid, st) for st, cid, _ in check_package(pkg_ok, good_rh_sha))
        assert res == {"game-audio": "OK", "sdl-patch": "OK", "dll": "OK"}, res

        zip_ok = tmp / "pkg_ok.zip"
        with zipfile.ZipFile(zip_ok, "w") as z:
            z.writestr("bin/SDL3.dll", good_sdl)
            z.writestr("bin/renhdrum.dll", good_rh)
        res = dict((cid, st) for st, cid, _ in check_package(zip_ok, good_rh_sha))
        assert res == {"game-audio": "OK", "sdl-patch": "OK", "dll": "OK"}, res

        pkg_bad = tmp / "pkg_bad"
        pkg_bad.mkdir()
        (pkg_bad / "SDL3.dll").write_bytes(bad_sdl)
        (pkg_bad / "renhdrum.dll").write_bytes(good_rh)
        (pkg_bad / "sfx.bwav.zs").write_bytes(b"fake")
        res = dict((cid, st) for st, cid, _ in check_package(pkg_bad, "0" * 64))
        assert res == {"game-audio": "FAIL", "sdl-patch": "FAIL", "dll": "FAIL"}, res

        zip_bad_pe = tmp / "pkg_bad_pe.zip"
        with zipfile.ZipFile(zip_bad_pe, "w") as z:
            z.writestr("renhdrum.dll", b"not a pe")
        res = dict((cid, st) for st, cid, _ in check_package(zip_bad_pe))
        assert res == {"game-audio": "OK", "sdl-patch": "WARN", "dll": "FAIL"}, res

        pkg_empty = tmp / "pkg_empty"
        pkg_empty.mkdir()
        res = dict((cid, st) for st, cid, _ in check_package(pkg_empty))
        assert res == {"game-audio": "OK", "sdl-patch": "WARN", "dll": "WARN"}, res

        # Source checks: clean host, broken host, comment/prototype traps, test dir skip, bridge once.
        src_ok = tmp / "src_ok"
        src_ok.mkdir()
        (src_ok / "input.c").write_text(
            "void rh_sdl_hints(void);\n"
            "void open_pad(void) {\n"
            "  rh_sdl_hints();\n"
            "  SDL_InitSubSystem(SDL_INIT_GAMEPAD);\n"
            "}\n"
            "int hos_sdl_init(unsigned flags) {\n"
            "  if (SDL_WasInit(flags)) return 1;\n"
            "  return SDL_InitSubSystem(flags);\n"
            "}\n"
            "void load_dll(const wchar_t *full) { LoadLibraryExW(full, 0, 0); }\n",
            encoding="utf-8",
        )
        res = dict((cid, st) for st, cid, _ in check_source(src_ok))
        assert res == {"pad-hints": "OK", "audio-once": "OK", "dll-path": "OK"}, res

        src_rawinput = tmp / "src_rawinput"
        src_rawinput.mkdir()
        (src_rawinput / "input.c").write_text(
            "void open_pad(void) {\n"
            '  SDL_SetHint(SDL_HINT_JOYSTICK_RAWINPUT, "1");\n'
            "  SDL_Init(SDL_INIT_JOYSTICK);\n"
            "}\n",
            encoding="utf-8",
        )
        res = dict((cid, st) for st, cid, _ in check_source(src_rawinput))
        assert res == {"pad-hints": "OK", "audio-once": "WARN", "dll-path": "OK"}, res

        src_bad = tmp / "src_bad"
        (src_bad / "tests").mkdir(parents=True)
        (src_bad / "input.c").write_text(
            "void rh_sdl_hints(void);\n"
            "static void rh_sdl_hints(void);\n"
            "void open_pad(void) {\n"
            "  // rh_sdl_hints();\n"
            "  /* renhdrum_sdl_hints(); */\n"
            "  SDL_InitSubSystem(SDL_INIT_GAMEPAD);\n"
            "}\n"
            "int hos_sdl_init(unsigned flags) {\n"
            "  return SDL_InitSubSystem(flags);\n"
            "}\n"
            'void load_dll(void) { LoadLibraryA("renhdrum.dll"); }\n',
            encoding="utf-8",
        )
        # Bare load inside tests/ must be ignored.
        (src_bad / "tests" / "bad_test.c").write_text('void t(void) { LoadLibraryA("renhdrum.dll"); }\n', encoding="utf-8")
        res = dict((cid, st) for st, cid, _ in check_source(src_bad))
        assert res == {"pad-hints": "FAIL", "audio-once": "FAIL", "dll-path": "FAIL"}, res

        # Bridge with rh_sdl_audio_init_once satisfies audio-once even if host has unguarded hos_sdl_init.
        (src_bad / "renhdrum_recomp_bridge.c").write_text("int rh_sdl_audio_init_once(void) { return 1; }\n", encoding="utf-8")
        res = dict((cid, st) for st, cid, _ in check_source(src_bad))
        assert res == {"pad-hints": "FAIL", "audio-once": "OK", "dll-path": "FAIL"}, res

        src_empty = tmp / "src_empty"
        src_empty.mkdir()
        res = dict((cid, st) for st, cid, _ in check_source(src_empty))
        assert res == {"pad-hints": "WARN", "audio-once": "WARN", "dll-path": "OK"}, res

        # Exceptions: valid non-empty string turns FAIL into NOTE; empty/whitespace/non-string stays FAIL.
        for reason, want in (("uses custom HID transport", "NOTE"), ("", "FAIL"), ("   ", "FAIL"), (True, "FAIL"), (None, "FAIL")):
            out = apply_exceptions([("FAIL", "sdl-patch", "missing")], {"sdl-patch": reason})
            assert out[0][0] == want, (reason, out)
            if want == "NOTE":
                assert "uses custom HID transport" in out[0][2], out

        # Default renhdrum-host.json exit codes via run_checks.
        exc_host = tmp / "exc_host"
        exc_host.mkdir()
        (exc_host / "input.c").write_text('void f(void) { LoadLibraryA("renhdrum.dll"); }\n', encoding="utf-8")
        assert run_checks(host=exc_host, source=True) == 1, "FAIL without exception must exit 1"
        (exc_host / "renhdrum-host.json").write_text(
            json.dumps({"exceptions": {"dll-path": "test harness path"}}),
            encoding="utf-8",
        )
        assert run_checks(host=exc_host, source=True) == 0, "NOTE exception must exit 0"
        (exc_host / "renhdrum-host.json").write_text(json.dumps({"exceptions": {"dll-path": "  "}}), encoding="utf-8")
        assert run_checks(host=exc_host, source=True) == 1, "empty reason must still exit 1"

    print("check-host --tu-kiem: OK")
    return 0


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--manifest", help="MANIFEST.json from renhdrum-bridge-X.Y.Z.zip")
    ap.add_argument("--host", help="host project directory")
    ap.add_argument("--package", help="release directory or zip archive to check")
    ap.add_argument("--dll-sha256", help="expected SHA-256 hex digest for renhdrum.dll in --package")
    ap.add_argument("--source", action="store_true", help="check host C/C++ source rules in --host")
    ap.add_argument("--exceptions", help="JSON exceptions file (defaults to <host>/renhdrum-host.json)")
    ap.add_argument("--tu-kiem", action="store_true", help="self test in a temporary directory")
    args = ap.parse_args()
    if args.tu_kiem:
        return self_test()
    if not args.manifest and not args.package and not args.source:
        ap.print_usage()
        return 2
    if (args.manifest or args.source) and not args.host:
        ap.print_usage()
        return 2
    return run_checks(
        manifest_path=Path(args.manifest) if args.manifest else None,
        host=Path(args.host) if args.host else None,
        package=Path(args.package) if args.package else None,
        dll_sha256=args.dll_sha256,
        source=args.source,
        exceptions_path=Path(args.exceptions) if args.exceptions else None,
    )


if __name__ == "__main__":
    sys.exit(main())
