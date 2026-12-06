"""Print the parity and exact-match tables used in the README (Markdown).

    python tools/parity_report.py [--fuzz-seeds 0-3] [--fuzz-n 4000]

Needs upstream ctok 1.4.0 (Python >= 3.12) and the upstream corpora (see `tools/ctok_fixtures.py`).
"""

from __future__ import annotations

import argparse
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

import ctok  # noqa: E402
import ctok_fixtures as fx  # noqa: E402
import ctok_fuzz  # noqa: E402
from fuzz_parity import all_codepoints, parse_seeds  # noqa: E402

import ctok_rs  # noqa: E402

VERSIONS = ("3.0", "4.7", "4.8")
LABEL = {
    "udhr": "UDHR (501 languages)",
    "rosetta": "Rosetta Code",
    "rosetta_holdout": "Rosetta Code held-out",
    "multipl_e": "MultiPL-E (22 languages)",
}


THREADS = 1


def mismatches(texts: list[str], version: str) -> int:
    got = ctok_rs.token_counts(texts, version, threads=THREADS)
    return sum(1 for t, g in zip(texts, got) if g != ctok.token_count(t, version))


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("--fuzz-seeds", default="0-3")
    ap.add_argument("--fuzz-n", type=int, default=4000)
    ap.add_argument("--threads", type=int, default=1, help="token_counts threads (0 = all cores)")
    args = ap.parse_args()
    global THREADS
    THREADS = args.threads

    corpora = {name: list(fx.load_corpus(name)) for name in fx.CORPORA}
    print("| Dataset | Texts | v3 mismatches | v4.7 mismatches | v4.8 mismatches |")
    print("|---|---:|---:|---:|---:|")
    rows = [(LABEL[n], [t for _, t in docs]) for n, docs in corpora.items()]
    fuzz = [t for s in parse_seeds(args.fuzz_seeds) for t in ctok_fuzz.gen(s, args.fuzz_n)]
    rows.append((f"Fuzz (seeds {args.fuzz_seeds}, {args.fuzz_n} texts each)", fuzz))
    sweep = list(all_codepoints())
    rows.append(("Every codepoint: bare, in a word, after a space", sweep))
    for label, texts in rows:
        cells = [str(mismatches(texts, v)) for v in VERSIONS]
        print(f"| {label} | {len(texts):,} | " + " | ".join(cells) + " |")

    print()
    print("| Corpus | Documents | Family | ctok matches recorded | ctok-rs matches recorded |")
    print("|---|---:|---|---:|---:|")
    for name, docs in corpora.items():
        for family, version in fx.FAMILIES.items():
            rec = fx.recorded_counts(name, family)
            n_rs = n_up = 0
            for key, text in docs:
                n_rs += ctok_rs.token_count(text, version) == rec[key]
                n_up += ctok.token_count(text, version) == rec[key]
            print(f"| {LABEL[name]} | {len(docs)} | {family} | {n_up} | {n_rs} |")


if __name__ == "__main__":
    main()
