"""Generate data/unicode_tables.bin: the Unicode-dependent facts ctok 1.4.0 derives from the host
interpreter, frozen for every codepoint so the Rust port needs no Unicode library.

Run it with Python 3.12 and ctok 1.4.0 installed:

    python tools/gen_unicode_tables.py

Contents (all little-endian):
  header   JSON metadata (Python / unicodedata / regex / ctok versions)
  facts    two-stage table: codepoint -> u16 (class, kind, flags, NFC-plain bit)
  low      sparse table of per-character lowercase strings that differ from the character itself
  ccc      canonical combining class ranges
  decomp   full canonical decompositions (Hangul syllables are algorithmic and omitted)
  comp     primary canonical composition pairs (excluding composition exclusions)
"""

from __future__ import annotations

import argparse
import importlib
import importlib.metadata
import json
import struct
import sys
import unicodedata
from pathlib import Path

import regex

N = importlib.import_module("ctok.normalize")

MAGIC = b"CTOKUNI1"
CLS = {"wordy": 0, "hard": 1, "digit": 2, "punct": 3, "space": 4, "turn": 5}
HK = {"punct": 0, "number": 1, "letter": 2}
F_LOWSELF = 128
PLAIN_BIT = 1 << 13
SURROGATES = range(0xD800, 0xE000)


def flags_of(c: str) -> int:
    return (
        (1 if N._stray_mark(c) else 0)
        | (2 if N._is_selector(c) else 0)
        | (4 if N._marks_like_punct(c) else 0)
        | (8 if N._digit_border(c) else 0)
        | (16 if N._is_upper(c) else 0)
        | (32 if N._is_lower(c) else 0)
        | (64 if (c in N._NEW_CASED or unicodedata.category(c)[0] in ("L", "M")) else 0)
    )


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument(
        "--out",
        type=Path,
        default=Path(__file__).resolve().parents[1] / "data" / "unicode_tables.bin",
    )
    args = ap.parse_args()

    ctok_version = importlib.metadata.version("ctok")
    if ctok_version != "1.4.0":
        sys.exit(f"ctok 1.4.0 is required, found {ctok_version}")

    # --- composition pairs and the set of characters that can be the second member of one
    comp: list[tuple[int, int, int]] = []
    decomp_full: dict[int, str] = {}
    for cp in range(0x110000):
        if cp in SURROGATES:
            continue
        c = chr(cp)
        if 0xAC00 <= cp <= 0xD7A3:
            continue
        d = unicodedata.decomposition(c)
        nfd = unicodedata.normalize("NFD", c)
        if nfd != c:
            decomp_full[cp] = nfd
        if d and not d.startswith("<"):
            parts = [int(x, 16) for x in d.split()]
            if len(parts) == 2 and unicodedata.normalize("NFC", c) == c:
                comp.append((parts[0], parts[1], cp))
    comp.sort()
    second = {b for _, b, _ in comp}
    second.update(range(0x1161, 0x1176))  # Hangul V jamo
    second.update(range(0x11A8, 0x11C3))  # Hangul T jamo

    # --- per-codepoint facts
    words: list[int] = [0] * 0x110000
    low_rows: list[tuple[int, str]] = []
    fffd = None
    for cp in range(0x110000):
        if cp in SURROGATES:
            continue
        c = chr(cp)
        low = N._lower(c)
        if len(low) > 3:
            sys.exit(f"lowercase of U+{cp:04X} longer than 3 codepoints")
        fl = flags_of(c)
        if low == c:
            fl |= F_LOWSELF
        else:
            low_rows.append((cp, low))
        plain = (
            unicodedata.normalize("NFC", c) == c
            and unicodedata.combining(c) == 0
            and cp not in second
        )
        word = (
            CLS[N.classify(c)]
            | (HK[N._hard_kind(c)] << 3)
            | (fl << 5)
            | (PLAIN_BIT if plain else 0)
        )
        words[cp] = word
        if cp == 0xFFFD:
            fffd = word
    for cp in SURROGATES:  # never read: lone surrogates are folded to U+FFFD before tiling
        words[cp] = fffd

    # --- two-stage table
    blocks: dict[tuple[int, ...], int] = {}
    stage1: list[int] = []
    stage2: list[int] = []
    for b in range(0x110000 >> 8):
        key = tuple(words[b << 8 : (b + 1) << 8])
        idx = blocks.get(key)
        if idx is None:
            idx = len(blocks)
            blocks[key] = idx
            stage2.extend(key)
        stage1.append(idx)

    # --- canonical combining class ranges
    ccc_ranges: list[tuple[int, int, int]] = []
    for cp in range(0x110000):
        if cp in SURROGATES:
            continue
        v = unicodedata.combining(chr(cp))
        if not v:
            continue
        if ccc_ranges and ccc_ranges[-1][1] == cp - 1 and ccc_ranges[-1][2] == v:
            ccc_ranges[-1] = (ccc_ranges[-1][0], cp, v)
        else:
            ccc_ranges.append((cp, cp, v))

    meta = json.dumps(
        {
            "python": sys.version.split()[0],
            "unicodedata": unicodedata.unidata_version,
            "regex": regex.__version__,
            "ctok": ctok_version,
        },
        sort_keys=True,
    ).encode()

    out = bytearray(MAGIC)
    out += struct.pack("<I", len(meta)) + meta
    out += struct.pack("<II", len(stage1), len(blocks))
    out += struct.pack(f"<{len(stage1)}H", *stage1)
    out += struct.pack(f"<{len(stage2)}H", *stage2)
    out += struct.pack("<I", len(low_rows))
    for cp, low in low_rows:
        chars = [ord(x) for x in low] + [0] * (3 - len(low))
        out += struct.pack("<IIIII", cp, len(low), *chars)
    out += struct.pack("<I", len(ccc_ranges))
    for a, b, v in ccc_ranges:
        out += struct.pack("<III", a, b, v)
    pool: list[int] = []
    drows = []
    for cp in sorted(decomp_full):
        s = decomp_full[cp]
        drows.append((cp, len(pool), len(s)))
        pool.extend(ord(x) for x in s)
    out += struct.pack("<I", len(drows))
    for row in drows:
        out += struct.pack("<III", *row)
    out += struct.pack("<I", len(pool)) + struct.pack(f"<{len(pool)}I", *pool)
    out += struct.pack("<I", len(comp))
    for row in comp:
        out += struct.pack("<III", *row)

    args.out.write_bytes(bytes(out))
    print(
        f"wrote {args.out} ({len(out)} bytes): {len(blocks)} blocks, {len(low_rows)} lower rows, "
        f"{len(ccc_ranges)} ccc ranges, {len(drows)} decompositions, {len(comp)} compositions"
    )


if __name__ == "__main__":
    main()
