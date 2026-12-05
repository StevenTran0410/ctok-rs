"""Unicode boundary, single-codepoint, surrogate, and NFC parity tests."""

from __future__ import annotations

import random

import ctok_rs
import pytest

_SWEEP_TEXTS: list[str] | None = None


def _codepoint_sweep_texts() -> list[str]:
    """Every BMP scalar, all lone surrogates, and stride-17 astral codepoints in 3 frames."""
    global _SWEEP_TEXTS
    if _SWEEP_TEXTS is None:
        cps = (
            *range(0x0000, 0xD800),
            *range(0xD800, 0xE000),
            *range(0xE000, 0x10000),
            *range(0x10000, 0x110000, 17),
        )
        texts: list[str] = []
        for cp in cps:
            ch = chr(cp)
            texts.append(ch)
            texts.append("a" + ch + "b")
            texts.append(" " + ch)
        _SWEEP_TEXTS = texts
    return _SWEEP_TEXTS


@pytest.mark.parametrize("version", ["3.0", "4.7"])
def test_single_codepoint_parity(upstream_ctok, version: str) -> None:
    texts = _codepoint_sweep_texts()
    rs_counts = ctok_rs.token_counts(texts, version)
    py_counts = [upstream_ctok.token_count(text, version) for text in texts]
    mismatches = [
        (i, got, want, ascii(text))
        for i, (text, got, want) in enumerate(zip(texts, rs_counts, py_counts))
        if got != want
    ]
    assert not mismatches, (
        f"[codepoints v{version}] {len(mismatches)} mismatches; first 5: {mismatches[:5]}"
    )


def _nfc_test_strings(seed: int = 5678, count: int = 400) -> list[str]:
    rng = random.Random(seed)
    bases = ["a", "e", "i", "o", "u", "A", "E", "O", "U", "c", "n", "\u03b1", "\u212b", "\u2126"]
    marks = [
        "\u0300",
        "\u0301",
        "\u0302",
        "\u0303",
        "\u0308",
        "\u030a",
        "\u031b",
        "\u0323",
        "\u0327",
        "\u0345",
        "\u093c",
    ]
    hangul_l = [chr(cp) for cp in range(0x1100, 0x1113)]
    hangul_v = [chr(cp) for cp in range(0x1161, 0x1176)]
    hangul_t = [chr(cp) for cp in range(0x11A8, 0x11C3)]
    hangul_lv = [chr(0xAC00 + 28 * i) for i in range(0, 399, 19)]
    thai = ["\u0e4d\u0e32", "\u0e33", "\u0e4d", "\u0e32", "\u0e48", "\u0e49", "\u0e17", "\u0e19"]
    extras = ["\u2018", "\u2019", "\u201c", "\u201d", "\u00a0", " ", "\x01", "\ue000"]

    out: list[str] = []
    for _ in range(count):
        parts: list[str] = []
        for _ in range(rng.randint(1, 10)):
            kind = rng.randrange(5)
            if kind == 0:
                b = rng.choice(bases)
                m = "".join(rng.choices(marks, k=rng.randint(1, 4)))
                parts.append(b + m)
            elif kind == 1:
                jamo = rng.choice(hangul_l) + rng.choice(hangul_v)
                if rng.random() < 0.6:
                    jamo += rng.choice(hangul_t)
                parts.append(jamo)
            elif kind == 2:
                parts.append(rng.choice(hangul_lv) + rng.choice(hangul_t))
            elif kind == 3:
                parts.append("".join(rng.choices(thai, k=rng.randint(1, 4))))
            else:
                parts.append(rng.choice(extras))
        out.append("".join(parts))
    return out


@pytest.mark.parametrize("version", ["3.0", "4.7"])
def test_targeted_nfc_normalize_parity(upstream_ctok, version: str) -> None:
    texts = _nfc_test_strings()
    mismatches = []
    for text in texts:
        got = ctok_rs.normalize(text, version)
        want = upstream_ctok.normalize(text, version)
        if got != want:
            mismatches.append((ascii(text), ascii(got), ascii(want)))
    assert not mismatches, (
        f"[nfc v{version}] {len(mismatches)} mismatches; first 5: {mismatches[:5]}"
    )
