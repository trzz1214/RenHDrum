#!/usr/bin/env python3
"""Validate docs/compatibility.json (single source of truth for controller and
integration compatibility) against src/device.rs and Cargo.toml.

Checks run, in both directions:
  * every supported row of `const TABLE` / `static SUPPORTED_DEVICES` in
    src/device.rs has a matching controller entry (VID:PID, or VID:* for the
    Microsoft wildcard row);
  * every VID:PID / VID:* controller entry in the JSON exists in src/device.rs
    ("host-mapped" entries are exempt: hosts map those pads themselves);
  * data["core_version"] equals the [package] version in Cargo.toml.

Integrations also accept the optional keys `bridge_version` (non-empty string),
`last_checked` (YYYY-MM-DD date) and `link` (URL or repo-relative doc path) when present.

Python stdlib only (json, os, re, sys). Exits 0 and prints
`check_compatibility_json.py: OK (core_version <v>, <N> controllers, <M> integrations)`
when everything checks out, otherwise prints every problem to stderr and exits 1.
"""

import json
import os
import re
import sys

REPO_ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
COMPAT_PATH = os.path.join(REPO_ROOT, "docs", "compatibility.json")
DEVICE_RS_PATH = os.path.join(REPO_ROOT, "src", "device.rs")
CARGO_TOML_PATH = os.path.join(REPO_ROOT, "Cargo.toml")

ROOT_KEYS = ("schema_version", "updated", "core_version", "controllers", "integrations")

CONTROLLER_KEYS = (
    "id",
    "name",
    "vid_pid",
    "family",
    "actuator_type",
    "usb_status",
    "bt_status",
    "adaptive_triggers",
    "speaker_audio",
    "verification_level",
    "notes",
)
INTEGRATION_KEYS = (
    "id",
    "project",
    "game",
    "type",
    "repo_url",
    "renhdrum_version",
    "integration_status",
    "features",
    "checked",
    "notes",
)
# Optional keys on integrations[]: accepted when present, validated by format.
OPTIONAL_INTEGRATION_KEYS = ("bridge_version", "last_checked", "link")

ACTUATOR_TYPES = {"LRA_HD", "LRA_HD2", "VCM", "ERM", "VALVE_LRA"}
VERIFICATION_LEVELS = {"hardware_verified", "ci_only"}
TRANSPORT_STATUSES = {"verified", "experimental", "unsupported"}
INTEGRATION_TYPES = {"emulator", "recomp"}
INTEGRATION_STATUSES = {"integrated", "pr_open", "native_port"}

DATE_RE = re.compile(r"^\d{4}-\d{2}-\d{2}$")
VIDPID_RE = re.compile(r"^[0-9A-Fa-f]{4}:[0-9A-Fa-f]{4}$")
WILDCARD_VIDPID_RE = re.compile(r"^[0-9A-Fa-f]{4}:\*$")
# Rows of `const TABLE` in src/device.rs: (0xVID, Some(0xPID) | None, FAMILY_*).
TABLE_BLOCK_RE = re.compile(r"const TABLE: &\[Row\] = &\[(.*?)\n\];", re.S)
TABLE_ROW_RE = re.compile(
    r"\(\s*0x([0-9A-Fa-f]{4})\s*,\s*(?:Some\(\s*0x([0-9A-Fa-f]{4})\s*\)|None)\s*,\s*(FAMILY_\w+)"
)
# Rows of `static SUPPORTED_DEVICES` in src/device.rs: `vid: 0xVID,` + `pid: 0xPID,`
# (pid 0x0000 means "any PID for this VID", the Microsoft Xbox wildcard row).
SUPPORTED_BLOCK_RE = re.compile(
    r"static SUPPORTED_DEVICES: &\[RenHdcSupportedDevice\] = &\[(.*?)\n\];", re.S
)
SUPPORTED_ROW_RE = re.compile(r"vid:\s*0x([0-9A-Fa-f]{4})\s*,\s*pid:\s*0x([0-9A-Fa-f]{4})\s*,")
CARGO_VERSION_RE = re.compile(r'^version\s*=\s*"([^"]+)"')
FORBIDDEN_PHRASES = ("fake hd rumble", "two-motor hd rumble")


def check_root(data, errors):
    for key in ROOT_KEYS:
        if key not in data:
            errors.append(f"root: missing key '{key}'")
    version = data.get("schema_version")
    if not (isinstance(version, int) and not isinstance(version, bool) and version == 1):
        errors.append(f"root: schema_version must be 1, got {version!r}")
    if not isinstance(data.get("controllers"), list):
        errors.append("root: 'controllers' must be a list")
    if not isinstance(data.get("integrations"), list):
        errors.append("root: 'integrations' must be a list")


def check_controllers(controllers, errors):
    for index, controller in enumerate(controllers):
        where = f"controllers[{index}]"
        if not isinstance(controller, dict):
            errors.append(f"{where}: not an object")
            continue
        for key in CONTROLLER_KEYS:
            if key not in controller:
                errors.append(f"{where}: missing key '{key}'")
        if controller.get("actuator_type") not in ACTUATOR_TYPES:
            errors.append(
                f"{where}: actuator_type {controller.get('actuator_type')!r} "
                f"not in {sorted(ACTUATOR_TYPES)}"
            )
        if controller.get("verification_level") not in VERIFICATION_LEVELS:
            errors.append(
                f"{where}: verification_level {controller.get('verification_level')!r} "
                f"not in {sorted(VERIFICATION_LEVELS)}"
            )
        for key in ("usb_status", "bt_status"):
            if controller.get(key) not in TRANSPORT_STATUSES:
                errors.append(f"{where}: {key} {controller.get(key)!r} not in {sorted(TRANSPORT_STATUSES)}")
        for key in ("adaptive_triggers", "speaker_audio"):
            if not isinstance(controller.get(key), bool):
                errors.append(f"{where}: {key} must be a boolean")
        vid_pid = controller.get("vid_pid")
        if not isinstance(vid_pid, str) or not vid_pid:
            errors.append(f"{where}: vid_pid must be a non-empty string")
        elif not (VIDPID_RE.match(vid_pid) or WILDCARD_VIDPID_RE.match(vid_pid) or vid_pid == "host-mapped"):
            errors.append(f"{where}: vid_pid {vid_pid!r} is neither VID:PID, VID:*, nor 'host-mapped'")
        name = controller.get("name")
        if isinstance(name, str) and controller.get("actuator_type") == "ERM":
            if "hd rumble" in name.lower():
                errors.append(f"{where}: ERM controller name must not mention HD Rumble: {name!r}")


def check_integrations(integrations, errors):
    for index, integration in enumerate(integrations):
        where = f"integrations[{index}]"
        if not isinstance(integration, dict):
            errors.append(f"{where}: not an object")
            continue
        for key in INTEGRATION_KEYS:
            if key not in integration:
                errors.append(f"{where}: missing key '{key}'")
        if integration.get("type") not in INTEGRATION_TYPES:
            errors.append(f"{where}: type {integration.get('type')!r} not in {sorted(INTEGRATION_TYPES)}")
        if integration.get("integration_status") not in INTEGRATION_STATUSES:
            errors.append(
                f"{where}: integration_status {integration.get('integration_status')!r} "
                f"not in {sorted(INTEGRATION_STATUSES)}"
            )
        features = integration.get("features")
        if not isinstance(features, list) or not all(isinstance(item, str) for item in features):
            errors.append(f"{where}: features must be a list of strings")
        checked = integration.get("checked")
        if not isinstance(checked, str) or not DATE_RE.match(checked):
            errors.append(f"{where}: checked {checked!r} is not a YYYY-MM-DD date")
        for key in ("repo_url", "renhdrum_version", "notes", "project", "game"):
            value = integration.get(key)
            if not isinstance(value, str) or not value:
                errors.append(f"{where}: {key} must be a non-empty string")
        # Optional keys: when present they must have a sane format.
        bridge_version = integration.get("bridge_version")
        if bridge_version is not None:
            if not isinstance(bridge_version, str) or not bridge_version.strip():
                errors.append(f"{where}: bridge_version must be a non-empty string when present, got {bridge_version!r}")
        last_checked = integration.get("last_checked")
        if last_checked is not None:
            if not isinstance(last_checked, str) or not DATE_RE.match(last_checked):
                errors.append(f"{where}: last_checked {last_checked!r} is not a YYYY-MM-DD date")
        link = integration.get("link")
        if link is not None:
            # A URL (http/https) or a repo-relative doc path; no whitespace, must not escape the repo.
            if (
                not isinstance(link, str)
                or not link
                or re.search(r"\s", link)
                or link.startswith(("/", "\\"))
                or ".." in link.replace("\\", "/").split("/")
            ):
                errors.append(f"{where}: link {link!r} must be a non-empty URL or repo-relative path without whitespace or '..'")


def device_rs_source(errors):
    try:
        with open(DEVICE_RS_PATH, "r", encoding="utf-8") as handle:
            return handle.read()
    except OSError as exc:
        errors.append(f"src/device.rs: cannot read: {exc}")
        return None


def table_pairs(source, errors):
    """Every (vid, pid-or-None, family) row of `const TABLE` whose family is not FAMILY_NONE."""
    block = TABLE_BLOCK_RE.search(source)
    if block is None:
        errors.append("src/device.rs: could not locate `const TABLE: &[Row] = &[...];`")
        return []
    pairs = []
    for match in TABLE_ROW_RE.finditer(block.group(1)):
        vid = int(match.group(1), 16)
        pid = int(match.group(2), 16) if match.group(2) is not None else None
        family = match.group(3)
        if family == "FAMILY_NONE":
            continue
        pairs.append((vid, pid, family))
    return pairs


def all_table_rows(source):
    """Every (vid, pid-or-None) row of `const TABLE`, including refused FAMILY_NONE rows."""
    block = TABLE_BLOCK_RE.search(source)
    if block is None:
        return []
    rows = []
    for match in TABLE_ROW_RE.finditer(block.group(1)):
        vid = int(match.group(1), 16)
        pid = int(match.group(2), 16) if match.group(2) is not None else None
        rows.append((vid, pid))
    return rows


def supported_pairs(source, errors):
    """Every (vid, pid-or-None) row of `static SUPPORTED_DEVICES` (pid 0x0000 = any PID)."""
    block = SUPPORTED_BLOCK_RE.search(source)
    if block is None:
        errors.append(
            "src/device.rs: could not locate `static SUPPORTED_DEVICES: &[RenHdcSupportedDevice] = &[...];`"
        )
        return []
    pairs = []
    for match in SUPPORTED_ROW_RE.finditer(block.group(1)):
        vid = int(match.group(1), 16)
        pid = int(match.group(2), 16)
        pairs.append((vid, None if pid == 0 else pid))
    return pairs


def check_device_coverage(controllers, errors):
    """Two-way coverage between docs/compatibility.json and src/device.rs."""
    source = device_rs_source(errors)
    if source is None:
        return

    specific = set()
    wildcard = set()
    for controller in controllers:
        vid_pid = controller.get("vid_pid")
        if not isinstance(vid_pid, str):
            continue
        upper = vid_pid.upper()
        if VIDPID_RE.match(upper):
            specific.add(upper)
        elif WILDCARD_VIDPID_RE.match(upper):
            wildcard.add(upper)

    supported = supported_pairs(source, errors)
    # Every (vid, pid) the core knows about, refused FAMILY_NONE rows included
    # (they must never be listed as supported, checked below for the GameCube row).
    known_specific = set()
    known_wildcard = set()
    for vid, pid in all_table_rows(source) + supported:
        if pid is None:
            known_wildcard.add(f"{vid:04X}:*")
        else:
            known_specific.add(f"{vid:04X}:{pid:04X}")

    # Forward: every supported row of device.rs has a controller entry.
    for vid, pid, family in table_pairs(source, errors):
        wanted = f"{vid:04X}:{pid:04X}" if pid is not None else f"{vid:04X}:*"
        covered = specific if pid is not None else wildcard
        if wanted not in covered:
            errors.append(f"controllers: device.rs pair {wanted} ({family}) has no matching controller entry")
    for vid, pid in supported:
        wanted = f"{vid:04X}:*" if pid is None else f"{vid:04X}:{pid:04X}"
        covered = wildcard if pid is None else specific
        if wanted not in covered:
            errors.append(f"controllers: SUPPORTED_DEVICES row {wanted} has no matching controller entry")

    # Reverse: every VID:PID / VID:* entry in the JSON exists in device.rs.
    # "host-mapped" entries are exempt (hosts map those pads onto a core path themselves).
    for index, controller in enumerate(controllers):
        vid_pid = controller.get("vid_pid")
        if not isinstance(vid_pid, str) or vid_pid == "host-mapped":
            continue
        upper = vid_pid.upper()
        where = f"controllers[{index}] ({controller.get('id', '?')})"
        if VIDPID_RE.match(upper):
            if upper not in known_specific:
                errors.append(f"{where}: {upper} has no row in src/device.rs (TABLE or SUPPORTED_DEVICES)")
        elif WILDCARD_VIDPID_RE.match(upper):
            if upper not in known_wildcard:
                errors.append(f"{where}: wildcard {upper} has no wildcard row in src/device.rs")

    if "057E:2073" in specific:
        errors.append("controllers: 057E:2073 (GameCube) must not be listed as a supported controller")


def check_excluded_devices(data, controllers, errors):
    """A VID:PID cannot be both a supported controller and an excluded device."""
    listed = {str(c.get("vid_pid")).upper() for c in controllers}
    for index, device in enumerate(data.get("excluded_devices") or []):
        vid_pid = str(device.get("vid_pid")).upper()
        if vid_pid in listed:
            errors.append(f"excluded_devices[{index}]: {vid_pid} is also listed as a supported controller")


def check_core_version(data, errors):
    """data["core_version"] must equal the [package] version in Cargo.toml."""
    core = data.get("core_version")
    if not isinstance(core, str) or not core:
        errors.append(f"root: core_version must be a non-empty string, got {core!r}")
        return
    try:
        with open(CARGO_TOML_PATH, "r", encoding="utf-8") as handle:
            cargo_lines = handle.read().splitlines()
    except OSError as exc:
        errors.append(f"Cargo.toml: cannot read: {exc}")
        return
    in_package = False
    for line in cargo_lines:
        stripped = line.strip()
        if stripped.startswith("["):
            in_package = stripped == "[package]"
            continue
        if in_package:
            match = CARGO_VERSION_RE.match(stripped)
            if match:
                if match.group(1) != core:
                    errors.append(f"root: core_version {core!r} != Cargo.toml version {match.group(1)!r}")
                return
    errors.append("Cargo.toml: no version found in the [package] section")


def check_forbidden_phrases(errors):
    try:
        with open(COMPAT_PATH, "r", encoding="utf-8") as handle:
            text = handle.read().lower()
    except OSError as exc:
        errors.append(f"docs/compatibility.json: cannot read: {exc}")
        return
    for phrase in FORBIDDEN_PHRASES:
        if phrase in text:
            errors.append(f"docs/compatibility.json: forbidden phrase {phrase!r} found")


def main():
    errors = []
    try:
        with open(COMPAT_PATH, "r", encoding="utf-8") as handle:
            data = json.load(handle)
    except (OSError, ValueError) as exc:
        print(f"check_compatibility_json.py: FAIL: cannot parse docs/compatibility.json: {exc}", file=sys.stderr)
        return 1
    if not isinstance(data, dict):
        print("check_compatibility_json.py: FAIL: docs/compatibility.json must be a JSON object", file=sys.stderr)
        return 1

    check_root(data, errors)
    controllers = data.get("controllers") if isinstance(data.get("controllers"), list) else []
    integrations = data.get("integrations") if isinstance(data.get("integrations"), list) else []
    check_controllers(controllers, errors)
    check_integrations(integrations, errors)
    check_device_coverage(controllers, errors)
    check_excluded_devices(data, controllers, errors)
    check_core_version(data, errors)
    check_forbidden_phrases(errors)

    if errors:
        print("check_compatibility_json.py: FAIL", file=sys.stderr)
        for error in errors:
            print(f"  - {error}", file=sys.stderr)
        return 1

    print(
        f"check_compatibility_json.py: OK (core_version {data.get('core_version')}, "
        f"{len(controllers)} controllers, {len(integrations)} integrations)"
    )
    return 0


if __name__ == "__main__":
    sys.exit(main())