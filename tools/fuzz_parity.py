"""Fuzz parity: ctok-rs against upstream ctok 1.4.0 on synthetic texts.

    python tools/fuzz_parity.py --seeds 0-3 --n 20000
    python tools/fuzz_parity.py --all-codepoints

Texts come from the deterministic generator in `tools/ctok_fuzz.py`, which targets every corner of
the counting path (case marks, stray marks, contractions, turn markers, control characters, lone
surrogates, marker codepoints, every Unicode category and plane). Exit status 1 on any mismatch.
"""

from __future__ import annotations

import argparse
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

import ctok  # noqa: E402
import ctok_fuzz  # noqa: E402

import ctok_rs  # noqa: E402

VERSIONS = ("3.0", "4.7", "4.8")


def parse_seeds(spec: str) -> list[int]:
    if "-" in spec:
        lo, hi = spec.split("-", 1)
        return list(range(int(lo), int(hi) + 1))
    return [int(s) for s in spec.split(",")]


def all_codepoints():
    """Every scalar value on its own, then in a word-like frame and after a space."""
    for cp in range(0x110000):
        if 0xD800 <= cp < 0xE000:
            yield chr(cp)  # lone surrogates are folded to U+FFFD by both implementations
        c = chr(cp)
        yield c
        yield "a" + c + "b"
        yield " " + c


def check(
    texts: list[str], versions: tuple[str, ...], label: str, limit: int, threads: int = 1
) -> int:
    bad = 0
    for version in versions:
        t0 = time.perf_counter()
        got = ctok_rs.token_counts(texts, version, threads=threads)
        t_rs = time.perf_counter() - t0
        t0 = time.perf_counter()
        want = [ctok.token_count(t, version) for t in texts]
        t_py = time.perf_counter() - t0
        mism = [(t, g, w) for t, g, w in zip(texts, got, want) if g != w]
        chars = sum(map(len, texts))
        print(
            f"{label} v{version}: {len(texts)} texts, {chars} chars, "
            f"{len(mism)} mismatches (ctok-rs {t_rs:.2f}s, ctok {t_py:.2f}s)",
            flush=True,
        )
        for t, g, w in mism[:limit]:
            print(f"  MISMATCH ctok-rs={g} ctok={w} text={t[:200]!a}")
        bad += len(mism)
    return bad


def main() -> int:
    ap = argparse.ArgumentParser(
        description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter
    )
    ap.add_argument("--seeds", default="0-1", help="seed range like 0-3 or list like 1,5,9")
    ap.add_argument("--n", type=int, default=5000, help="texts per seed")
    ap.add_argument("--versions", nargs="+", default=list(VERSIONS))
    ap.add_argument(
        "--all-codepoints", action="store_true", help="exhaustive single-codepoint sweep"
    )
    ap.add_argument("--show", type=int, default=10, help="mismatches to print per run")
    ap.add_argument("--threads", type=int, default=1, help="token_counts threads (0 = all cores)")
    args = ap.parse_args()

    if ctok_rs.UPSTREAM_CTOK_VERSION != "1.4.0":
        sys.exit("unexpected pin")
    bad = 0
    if args.all_codepoints:
        chunk: list[str] = []
        for text in all_codepoints():
            chunk.append(text)
            if len(chunk) >= 200_000:
                bad += check(chunk, tuple(args.versions), "all-codepoints", args.show, args.threads)
                chunk = []
        if chunk:
            bad += check(chunk, tuple(args.versions), "all-codepoints", args.show, args.threads)
    else:
        for seed in parse_seeds(args.seeds):
            texts = list(ctok_fuzz.gen(seed, args.n))
            bad += check(texts, tuple(args.versions), f"seed {seed}", args.show, args.threads)
    print("PARITY OK: 0 mismatches" if bad == 0 else f"PARITY FAILED: {bad} mismatches")
    return 1 if bad else 0


if __name__ == "__main__":
    raise SystemExit(main())
