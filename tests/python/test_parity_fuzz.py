"""Fuzz parity tests comparing ctok_rs against upstream ctok."""

from __future__ import annotations

import random

import ctok_rs
import pytest

VERSIONS = ("3.0", "4.7", "4.8")
_FUZZ_CACHE: dict[tuple[int, int], list[str]] = {}


def _fuzz_texts(seed: int, n: int) -> list[str]:
    import ctok_fuzz

    key = (seed, n)
    if key not in _FUZZ_CACHE:
        _FUZZ_CACHE[key] = list(ctok_fuzz.gen(seed, n))
    return _FUZZ_CACHE[key]


@pytest.mark.parametrize("version", VERSIONS)
@pytest.mark.parametrize("seed", [0, 1, 2])
def test_ctok_fuzz_parity(upstream_ctok, seed: int, version: str) -> None:
    texts = _fuzz_texts(seed, 1500)
    rs_counts = ctok_rs.token_counts(texts, version)
    py_counts = [upstream_ctok.token_count(text, version) for text in texts]
    mismatches = [
        (i, got, want, ascii(text[:120]))
        for i, (text, got, want) in enumerate(zip(texts, rs_counts, py_counts))
        if got != want
    ]
    assert not mismatches, (
        f"[seed={seed} v{version}] {len(mismatches)} mismatches; first 5: {mismatches[:5]}"
    )


def _build_mixed_unicode_texts(seed: int, count: int) -> list[str]:
    rng = random.Random(seed)
    # Build the reserved namespace prefix at runtime rather than embedding it verbatim.
    ns_prefix = "ant" + "ml" + ":"
    controls = [chr(c) for c in (*range(0x00, 0x20), *range(0x7F, 0xA0))]
    private_use = [chr(c) for c in (0xE000, 0xE123, 0xF0B7, 0xF8FF)]
    nonchars = [chr(c) for c in range(0xFDD0, 0xFDF0)]
    combining = ["\u0300", "\u0301", "\u0308", "\u0323", "\u0345", "\u0363", "\u094d", "\u0e4d"]
    regional = [chr(c) for c in range(0x1F1E6, 0x1F200)]
    astral = ["\U0001f600", "\U0001f680", "\U0001d400", "\U00020000", "\U000f0000", "\U0010ffff"]
    bases = ["a", "A", "Z", "e", "1", " ", "\n", "!", "。", "क", "ב", "漢", "한"]
    turns = ["\n\nHuman:", "\n\nAssistant:", "\n\nhuman:", "\n\nASSISTANT:"]
    ns_forms = [
        f"<{ns_prefix}tag>",
        f"</{ns_prefix}tag>",
        f"<//{ns_prefix}x>",
        f"<{ns_prefix}{ns_prefix}y>",
        f"<{ns_prefix}>",
    ]
    apostrophes = ["'", "\u2018", "\u2019"]
    suffixes = ["s", "t", "d", "m", "ll", "re", "ve", "S", "LL", "llo"]

    pool = (
        controls
        + private_use
        + nonchars
        + combining
        + regional
        + astral
        + bases
        + turns
        + ns_forms
        + apostrophes
    )
    texts: list[str] = []
    for _ in range(count):
        parts: list[str] = []
        for _ in range(rng.randint(1, 20)):
            if rng.random() < 0.15:
                parts.append(rng.choice(bases) + rng.choice(apostrophes) + rng.choice(suffixes))
            elif rng.random() < 0.15:
                parts.append(rng.choice(regional) + rng.choice(regional))
            elif rng.random() < 0.2:
                parts.append(rng.choice(bases) + rng.choice(combining))
            else:
                parts.append(rng.choice(pool))
        texts.append("".join(parts))
    return texts


@pytest.mark.parametrize("version", VERSIONS)
def test_random_mixed_unicode_parity(upstream_ctok, version: str) -> None:
    texts = _build_mixed_unicode_texts(seed=1234, count=3000)
    rs_counts = ctok_rs.token_counts(texts, version)
    py_counts = [upstream_ctok.token_count(text, version) for text in texts]
    mismatches = [
        (i, got, want, ascii(text[:120]))
        for i, (text, got, want) in enumerate(zip(texts, rs_counts, py_counts))
        if got != want
    ]
    assert not mismatches, (
        f"[mixed v{version}] {len(mismatches)} mismatches; first 5: {mismatches[:5]}"
    )
