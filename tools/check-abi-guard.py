#!/usr/bin/env python3
"""check-abi-guard: verify include/renhdrum.h preserves released C ABI declarations.

Standard library only. Compares a header against a released baseline header:
  - Every baseline `renhdrum_*` function must remain with identical return type
    and parameter types (whitespace, comments, and parameter names ignored).
  - Every baseline `RENHDRUM_*` macro constant must remain with the same value,
    except macros ending in `_COUNT` or `_VERSION` and explicit intentional
    allowlisted changes.
  - Every baseline struct must remain; defined structs may only append new
    fields at the end, never remove, reorder, insert before, or retype existing
    fields.
  - Declarations commented out count as removed. New declarations are ignored.

Usage:
  python tools/check-abi-guard.py
  python tools/check-abi-guard.py --header path/to/h --baseline path/to/base.h
  python tools/check-abi-guard.py --tu-kiem

Exit 0 = compatible, 1 = breaking ABI change or error, 2 = usage error.
"""
import argparse
import re
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
DEFAULT_HEADER = ROOT / "include" / "renhdrum.h"
DEFAULT_BASELINE = ROOT / "tests" / "abi" / "renhdrum-0.8.1.h"

IGNORED_CONSTANT_SUFFIXES = ("_COUNT", "_VERSION")

# Intentional, reviewed constant changes between baseline and current release.
# Any value other than the listed replacement is still reported as an error.
ALLOWED_CONSTANT_CHANGES = {
    "RENHDRUM_DS5_BT_BUFFER_LENGTH_DEFAULT": "64",
    "RENHDRUM_PRO2_AMP_CEILING_DEFAULT": "1002",
}

C_TOKEN_RE = re.compile(
    r"""
    0[xX][0-9a-fA-F]+[uUlL]*      # hex literal
    | \d+\.\d*(?:[eE][+-]?\d+)?[fFlL]?
    | \d+[uUlL]*                  # int literal
    | [A-Za-z_][A-Za-z0-9_]*      # identifier
    | \.\.\.                      # ellipsis
    | <<|>>|<=|>=|==|!=|&&|\|\|   # 2-char operators
    | [^\s]                       # single punctuation/operator
    """,
    re.VERBOSE,
)

C_TYPE_KEYWORDS = {
    "void",
    "char",
    "short",
    "int",
    "long",
    "float",
    "double",
    "signed",
    "unsigned",
    "bool",
    "_Bool",
    "struct",
    "union",
    "enum",
}

C_QUALIFIERS = {"const", "volatile", "restrict"}

IDENT_RE = re.compile(r"^[A-Za-z_][A-Za-z0-9_]*$")


def strip_comments(text: str) -> str:
    """Strip C /* ... */ and // ... comments while preserving string literals and newlines."""
    out = []
    i = 0
    n = len(text)
    while i < n:
        ch = text[i]
        if ch == '"' or ch == "'":
            quote = ch
            out.append(ch)
            i += 1
            while i < n:
                c = text[i]
                out.append(c)
                i += 1
                if c == "\\" and i < n:
                    out.append(text[i])
                    i += 1
                elif c == quote:
                    break
        elif ch == "/" and i + 1 < n and text[i + 1] == "/":
            i += 2
            while i < n and text[i] != "\n":
                i += 1
        elif ch == "/" and i + 1 < n and text[i + 1] == "*":
            i += 2
            out.append(" ")
            while i < n:
                if text[i] == "*" and i + 1 < n and text[i + 1] == "/":
                    i += 2
                    break
                if text[i] == "\n":
                    out.append("\n")
                i += 1
        else:
            out.append(ch)
            i += 1
    return "".join(out)


def join_line_continuations(text: str) -> str:
    return re.sub(r"\\\r?\n", " ", text)


def normalize_tokens(expr: str) -> str:
    return " ".join(C_TOKEN_RE.findall(expr))


def parse_constants(clean_text: str) -> dict:
    """Extract #define RENHDRUM_* constants (and function-like macros)."""
    constants = {}
    joined = join_line_continuations(clean_text)
    for line in joined.splitlines():
        m = re.match(
            r"^\s*#\s*define\s+(RENHDRUM_[A-Za-z0-9_]+)(\([^)]*\))?(?:[ \t]+(.*))?$",
            line,
        )
        if not m:
            continue
        name, macro_params, raw_val = m.group(1), m.group(2), m.group(3) or ""
        if name == "RENHDRUM_H":
            continue
        val_norm = normalize_tokens(raw_val)
        if macro_params is not None:
            params_norm = normalize_tokens(macro_params)
            constants[name] = f"{params_norm} => {val_norm}"
        else:
            constants[name] = val_norm
    return constants


def strip_preprocessor_lines(clean_text: str) -> str:
    joined = join_line_continuations(clean_text)
    lines = []
    for line in joined.splitlines():
        if re.match(r"^\s*#", line):
            continue
        lines.append(line)
    return "\n".join(lines)


def unwrap_extern_c(code: str) -> str:
    """Remove `extern "C" { ... }` wrappers so inner declarations sit at top level."""
    result = []
    i = 0
    n = len(code)
    extern_re = re.compile(r'extern\s+"C"\s*\{')
    extern_depths = []
    brace_depth = 0
    while i < n:
        m = extern_re.match(code, i)
        if m:
            brace_depth += 1
            extern_depths.append(brace_depth)
            i = m.end()
            continue
        ch = code[i]
        if ch == "{":
            brace_depth += 1
            result.append(ch)
        elif ch == "}":
            if extern_depths and brace_depth == extern_depths[-1]:
                extern_depths.pop()
                brace_depth -= 1
            else:
                brace_depth = max(0, brace_depth - 1)
                result.append(ch)
        else:
            result.append(ch)
        i += 1
    return "".join(result)


def split_top_level_decls(code: str) -> list:
    """Split C code into semicolon-terminated top-level declarations."""
    decls = []
    buf = []
    brace_depth = 0
    paren_depth = 0
    for ch in code:
        if ch == "{":
            brace_depth += 1
            buf.append(ch)
        elif ch == "}":
            brace_depth = max(0, brace_depth - 1)
            buf.append(ch)
        elif ch == "(":
            paren_depth += 1
            buf.append(ch)
        elif ch == ")":
            paren_depth = max(0, paren_depth - 1)
            buf.append(ch)
        elif ch == ";" and brace_depth == 0 and paren_depth == 0:
            decl = "".join(buf).strip()
            if decl:
                decls.append(decl)
            buf = []
        else:
            buf.append(ch)
    return decls


def split_comma_top_level(text: str) -> list:
    parts = []
    buf = []
    depth = 0
    for ch in text:
        if ch in "([":
            depth += 1
            buf.append(ch)
        elif ch in ")]":
            depth = max(0, depth - 1)
            buf.append(ch)
        elif ch == "," and depth == 0:
            parts.append("".join(buf).strip())
            buf = []
        else:
            buf.append(ch)
    tail = "".join(buf).strip()
    if tail:
        parts.append(tail)
    return parts


def parse_struct_fields(body: str) -> list:
    """Parse fields inside a struct body into a list of (normalized_type, field_name)."""
    fields = []
    for stmt in split_top_level_decls(body):
        declarators = split_comma_top_level(stmt)
        if not declarators:
            continue
        first_tokens = C_TOKEN_RE.findall(declarators[0])
        if not first_tokens:
            continue
        # Separate leading base type (everything up to the first pointer/name in declarator 0).
        # Find the field name in declarator 0: last identifier before any '['.
        base_end = None
        for idx, tok in enumerate(first_tokens):
            if tok == "*":
                base_end = idx
                break
        if base_end is None:
            # Find field name (last identifier before '[')
            arr_idx = first_tokens.index("[") if "[" in first_tokens else len(first_tokens)
            base_end = max(0, arr_idx - 1)
        base_type = first_tokens[:base_end]

        for d_idx, raw_decl in enumerate(declarators):
            toks = C_TOKEN_RE.findall(raw_decl)
            if d_idx == 0:
                decl_toks = toks[base_end:]
            else:
                decl_toks = toks
            # Split decl_toks into leading pointers/qualifiers, field name, and trailing array dims
            arr_idx = decl_toks.index("[") if "[" in decl_toks else len(decl_toks)
            head = decl_toks[:arr_idx]
            arr = decl_toks[arr_idx:]
            if not head:
                continue
            field_name = head[-1]
            ptr_part = head[:-1]
            full_type = " ".join(base_type + ptr_part + arr)
            fields.append((full_type, field_name))
    return fields


def normalize_param_type(param: str) -> str:
    """Normalize a C function parameter to its type signature (dropping parameter name)."""
    toks = C_TOKEN_RE.findall(param)
    if not toks:
        return ""
    if toks == ["..."]:
        return "..."
    # Separate trailing array dimensions if present, e.g. `uint8_t buf[16]`
    arr_idx = toks.index("[") if "[" in toks else len(toks)
    head = toks[:arr_idx]
    arr = toks[arr_idx:]

    if len(head) >= 2 and IDENT_RE.match(head[-1]):
        last = head[-1]
        prev = head[-2]
        # Drop trailing identifier if it is a parameter name rather than part of the type.
        if (
            last not in C_TYPE_KEYWORDS
            and last not in C_QUALIFIERS
            and prev not in ("struct", "union", "enum")
            and not all(t in C_QUALIFIERS for t in head[:-1])
        ):
            head = head[:-1]
    return " ".join(head + arr)


def parse_header(text: str) -> dict:
    clean = strip_comments(text)
    constants = parse_constants(clean)
    code = unwrap_extern_c(strip_preprocessor_lines(clean))
    decls = split_top_level_decls(code)

    defined_structs = {}
    opaque_structs = set()
    functions = {}

    for decl in decls:
        # Defined typedef struct: typedef struct [Tag] { ... } Name
        m_def = re.match(
            r"^typedef\s+struct(?:\s+([A-Za-z_][A-Za-z0-9_]*))?\s*\{(.*)\}\s*([A-Za-z_][A-Za-z0-9_]*)$",
            decl,
            re.DOTALL,
        )
        if m_def:
            body = m_def.group(2)
            name = m_def.group(3)
            defined_structs[name] = parse_struct_fields(body)
            continue

        # Opaque typedef struct: typedef struct Tag Name
        m_opq = re.match(
            r"^typedef\s+struct\s+([A-Za-z_][A-Za-z0-9_]*)\s+([A-Za-z_][A-Za-z0-9_]*)$",
            decl,
        )
        if m_opq:
            opaque_structs.add(m_opq.group(2))
            continue

        # Plain struct definition: struct Name { ... }
        m_plain = re.match(
            r"^struct\s+([A-Za-z_][A-Za-z0-9_]*)\s*\{(.*)\}$",
            decl,
            re.DOTALL,
        )
        if m_plain:
            defined_structs[m_plain.group(1)] = parse_struct_fields(m_plain.group(2))
            continue

        # Function declaration: <ret> renhdrum_<name>(<params>)
        m_fn = re.match(
            r"^(.*?)\b(renhdrum_[A-Za-z0-9_]+)\s*\((.*)\)$",
            decl,
            re.DOTALL,
        )
        if m_fn:
            ret = normalize_tokens(m_fn.group(1))
            fn_name = m_fn.group(2)
            raw_params = m_fn.group(3).strip()
            if not raw_params or normalize_tokens(raw_params) == "void":
                params = ()
            else:
                params = tuple(
                    normalize_param_type(p) for p in split_comma_top_level(raw_params)
                )
            functions[fn_name] = (ret, params)

    return {
        "constants": constants,
        "defined_structs": defined_structs,
        "opaque_structs": opaque_structs,
        "functions": functions,
    }


def compare_abi(baseline: dict, current: dict) -> list:
    errors = []

    # 1. Functions
    for name, (base_ret, base_params) in sorted(baseline["functions"].items()):
        if name not in current["functions"]:
            errors.append(f"removed function: {name}")
            continue
        cur_ret, cur_params = current["functions"][name]
        if cur_ret != base_ret:
            errors.append(
                f"changed return type of {name}: {base_ret!r} -> {cur_ret!r}"
            )
        if cur_params != base_params:
            errors.append(
                f"changed parameters of {name}: {base_params!r} -> {cur_params!r}"
            )

    # 2. Constants
    for name, base_val in sorted(baseline["constants"].items()):
        if name.endswith(IGNORED_CONSTANT_SUFFIXES):
            continue
        if name not in current["constants"]:
            errors.append(f"removed constant: {name}")
            continue
        cur_val = current["constants"][name]
        if cur_val != base_val:
            allowed = ALLOWED_CONSTANT_CHANGES.get(name)
            if allowed is not None and cur_val == normalize_tokens(allowed):
                continue
            errors.append(
                f"changed constant {name}: {base_val!r} -> {cur_val!r}"
            )

    # 3. Defined structs
    for name, base_fields in sorted(baseline["defined_structs"].items()):
        if name not in current["defined_structs"]:
            errors.append(f"removed struct: {name}")
            continue
        cur_fields = current["defined_structs"][name]
        if len(cur_fields) < len(base_fields):
            errors.append(
                f"struct {name} lost fields: had {len(base_fields)}, now {len(cur_fields)}"
            )
        for idx, (b_type, b_name) in enumerate(base_fields):
            if idx >= len(cur_fields):
                break
            c_type, c_name = cur_fields[idx]
            if (c_type, c_name) != (b_type, b_name):
                errors.append(
                    f"struct {name} field #{idx} changed: "
                    f"{b_type} {b_name} -> {c_type} {c_name}"
                )

    # 4. Opaque structs (may stay opaque or become defined)
    all_cur_structs = set(current["opaque_structs"]) | set(current["defined_structs"])
    for name in sorted(baseline["opaque_structs"]):
        if name not in all_cur_structs:
            errors.append(f"removed opaque struct: {name}")

    return errors


def self_test() -> int:
    base_src = """\
#ifndef RENHDRUM_H
#define RENHDRUM_H
#include <stdint.h>
#include <stdbool.h>
#ifdef __cplusplus
extern "C" {
#endif
#define RENHDRUM_VERSION 0x000801
#define RENHDRUM_OK 0
#define RENHDRUM_FX_TAP 1u
#define RENHDRUM_FX_KIND_COUNT 25u
#define RENHDRUM_DS5_BT_BUFFER_LENGTH_DEFAULT 0xFF
typedef struct RenHdcSample {
    float amp_low;
    int32_t min, max;
} RenHdcSample;
typedef struct RenHdcFx RenHdcFx;
int32_t renhdrum_fx_state(RenHdcFx *fx, uint32_t flags, uint32_t now_ms);
uint32_t renhdrum_version(void);
#ifdef __cplusplus
}
#endif
#endif
"""

    cases = [
        ("identical", base_src, True),
        (
            "allowlisted constant + version/count bump + additions + whitespace/comments",
            base_src.replace("0x000801", "0x000900")
            .replace("25u", "40u")
            .replace("0xFF", "64 /* default */")
            .replace("} RenHdcSample;", "    bool extra;\n} RenHdcSample;")
            .replace(
                "int32_t renhdrum_fx_state(RenHdcFx *fx, uint32_t flags, uint32_t now_ms);",
                "int32_t  renhdrum_fx_state(\n  RenHdcFx * /*p*/ fx,\n  uint32_t f,\n  uint32_t t\n);\n"
                "#define RENHDRUM_NEW_CONST 9\n"
                "int32_t renhdrum_new_fn(void);",
            ),
            True,
        ),
        (
            "removed function",
            base_src.replace(
                "int32_t renhdrum_fx_state(RenHdcFx *fx, uint32_t flags, uint32_t now_ms);",
                "",
            ),
            False,
        ),
        (
            "commented-out function",
            base_src.replace(
                "int32_t renhdrum_fx_state(RenHdcFx *fx, uint32_t flags, uint32_t now_ms);",
                "/* int32_t renhdrum_fx_state(RenHdcFx *fx, uint32_t flags, uint32_t now_ms); */",
            ),
            False,
        ),
        (
            "changed return type",
            base_src.replace("int32_t renhdrum_fx_state(", "void renhdrum_fx_state("),
            False,
        ),
        (
            "changed param type",
            base_src.replace("uint32_t flags", "uint64_t flags"),
            False,
        ),
        (
            "dropped param",
            base_src.replace(", uint32_t now_ms", ""),
            False,
        ),
        (
            "removed constant",
            base_src.replace("#define RENHDRUM_FX_TAP 1u", ""),
            False,
        ),
        (
            "changed constant",
            base_src.replace("#define RENHDRUM_FX_TAP 1u", "#define RENHDRUM_FX_TAP 2u"),
            False,
        ),
        (
            "allowlisted constant changed to disallowed value",
            base_src.replace("0xFF", "32"),
            False,
        ),
        (
            "inserted field in middle of struct",
            base_src.replace("float amp_low;", "float amp_low;\n    float mid;"),
            False,
        ),
        (
            "changed struct field type",
            base_src.replace("float amp_low;", "double amp_low;"),
            False,
        ),
        (
            "removed struct",
            base_src.replace(
                "typedef struct RenHdcSample {\n    float amp_low;\n    int32_t min, max;\n} RenHdcSample;",
                "",
            ),
            False,
        ),
        (
            "removed opaque struct",
            base_src.replace("typedef struct RenHdcFx RenHdcFx;", ""),
            False,
        ),
    ]

    with tempfile.TemporaryDirectory() as tmp:
        base_path = Path(tmp) / "base.h"
        base_path.write_text(base_src, encoding="utf-8", newline="\n")
        base_parsed = parse_header(base_path.read_text(encoding="utf-8"))
        failures = []
        for idx, (label, content, expect_ok) in enumerate(cases):
            cur_path = Path(tmp) / f"case_{idx}.h"
            cur_path.write_text(content, encoding="utf-8", newline="\n")
            errs = compare_abi(base_parsed, parse_header(cur_path.read_text(encoding="utf-8")))
            ok = len(errs) == 0
            if ok != expect_ok:
                failures.append(f"{label}: expected ok={expect_ok}, got ok={ok} ({errs})")
        if failures:
            for msg in failures:
                print(f"FAIL: {msg}", file=sys.stderr)
            return 1

    print(f"check-abi-guard.py --tu-kiem: OK ({len(cases)} cases)")
    return 0


def main(argv=None) -> int:
    ap = argparse.ArgumentParser(description="Guard released RenHDrum C ABI declarations.")
    ap.add_argument("--header", type=Path, default=DEFAULT_HEADER, help="Current header to check")
    ap.add_argument("--baseline", type=Path, default=DEFAULT_BASELINE, help="Baseline header")
    ap.add_argument("--tu-kiem", action="store_true", help="Run built-in self-tests")
    args = ap.parse_args(argv)

    if args.tu_kiem:
        return self_test()

    for label, path in (("header", args.header), ("baseline", args.baseline)):
        if not path.is_file():
            print(f"ABI guard error: {label} not found: {path}", file=sys.stderr)
            return 1

    base = parse_header(args.baseline.read_text(encoding="utf-8"))
    cur = parse_header(args.header.read_text(encoding="utf-8"))
    errors = compare_abi(base, cur)
    if errors:
        print(
            f"ABI guard FAILED ({len(errors)} breaking change(s)) comparing "
            f"{args.header} against {args.baseline}:",
            file=sys.stderr,
        )
        for err in errors:
            print(f"  - {err}", file=sys.stderr)
        return 1

    print(
        f"ABI guard OK: {len(base['functions'])} functions, "
        f"{len(base['constants'])} constants, "
        f"{len(base['defined_structs'])} structs, "
        f"{len(base['opaque_structs'])} opaque types preserved."
    )
    return 0


if __name__ == "__main__":
    sys.exit(main())
