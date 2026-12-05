"""Generate synthetic golden data from upstream ctok 1.4.0 vocabularies."""

from __future__ import annotations

import json
from importlib.resources import files
from pathlib import Path

import ctok.engine
import ctok.main
import ctok.notation

FAMILIES = ("v3", "v4.7", "v4.8")
FAMILY_FILES = {
    "v3": "pieces_v3.json",
    "v4.7": "pieces_v4_7.json",
    "v4.8": "pieces_v4_7.json",
}


def _evenly_spaced(items: list[str], count: int) -> list[str]:
    if len(items) <= count:
        return list(items)
    n = len(items)
    return [items[(i * n) // count] for i in range(count)]


def _sample_pieces(vocab: frozenset[str], count: int = 400) -> list[str]:
    ordered = sorted(vocab)
    chosen: dict[str, None] = {}
    for p in ordered:
        if any(0xFDD0 <= ord(c) <= 0xFDD6 for c in p) and len(p) <= 4:
            chosen[p] = None
            if len(chosen) >= 40:
                break
    for p in _evenly_spaced(ordered, count):
        chosen[p] = None
        if len(chosen) >= count:
            break
    idx = 0
    while len(chosen) < count and idx < len(ordered):
        chosen[ordered[idx]] = None
        idx += 1
    return sorted(chosen)[:count]


def _sample_non_pieces(vocab: frozenset[str], seeds: list[str], count: int = 200) -> list[str]:
    out: dict[str, None] = {}
    tweaks = ("#", "~", "\uffff", "\u2603", "!")
    for p in seeds:
        candidates = [p + t for t in tweaks] + [t + p for t in tweaks]
        if len(p) > 1:
            candidates.append(p[:-1] + "#")
            candidates.append("#" + p[1:])
        for c in candidates:
            if c not in vocab and c not in out:
                out[c] = None
                break
        if len(out) >= count:
            break
    i = 0
    while len(out) < count:
        c = f"__nonpiece_{i}__"
        if c not in vocab:
            out[c] = None
        i += 1
    return sorted(out)[:count]


def _sample_chars(model, count: int = 3000) -> list[list[object]]:
    seen: dict[str, None] = {}

    def add(ch: str) -> None:
        if len(seen) < count and ch not in seen:
            seen[ch] = None

    for cp in range(128):
        add(chr(cp))
    for cp in range(0xFDD0, 0xFDD7):
        add(chr(cp))
    for cp in range(0xE000, 0xE007):
        add(chr(cp))

    # Rare 2-byte, 3-byte, and 4-byte UTF-8 chars (CJK, Hangul, Devanagari, astral, etc.)
    rare_ranges = (
        range(0x0080, 0x0120),
        range(0x0370, 0x03B0),
        range(0x0400, 0x0440),
        range(0x0600, 0x0640),
        range(0x0900, 0x0940),
        range(0x2000, 0x2040),
        range(0x27E0, 0x27F5),
        range(0x3000, 0x3045),
        range(0x4E00, 0x4E60),
        range(0xAC00, 0xAC40),
        range(0xFFF0, 0xFFFE),
        range(0x10000, 0x10030),
        range(0x1D400, 0x1D420),
        range(0x1F600, 0x1F640),
        range(0x20000, 0x20030),
        range(0xE0100, 0xE0115),
    )
    for r in rare_ranges:
        for cp in r:
            add(chr(cp))
    add(chr(0x10FFFF))

    for ch in _evenly_spaced(sorted(model.unit_pieces), 1500):
        add(ch)

    cp = 0x0120
    while len(seen) < count:
        if not (0xD800 <= cp <= 0xDFFF):
            add(chr(cp))
        cp = (cp + 37) % 0x110000
        if cp == 0:
            cp = 1

    return [[ch, ctok.engine.char_cost(model, ch)] for ch in seen]


def _sample_parse_marked_pairs(docs: dict[str, dict], count: int = 300) -> list[list[str]]:
    synthetic = [
        "",
        "plain",
        "hello\nworld",
        "⟨bow⟩",
        "⟨eow⟩",
        "⟨shift⟩",
        "⟨caps⟩",
        "⟨pad⟩",
        "⟨human⟩",
        "⟨assistant⟩",
        "⟨pad⟩⟨bow⟩the⟨eow⟩",
        "⟨human⟩:⟨pad⟩⟨assistant⟩",
        "⟨0x41⟩",
        "⟨0x41⟩⟨0x42⟩",
        "⟨0x41⟩x⟨0x42⟩",
        "⟨0xc3⟩⟨0xa9⟩",
        "⟨0xC3⟩⟨0xA9⟩",
        "⟨0xe2⟩⟨0x82⟩⟨0xac⟩",
        "⟨0xE2⟩⟨0x82⟩⟨0xAC⟩",
        "⟨0xf0⟩⟨0x9f⟩⟨0x98⟩⟨0x80⟩",
        "⟨0xF0⟩⟨0x9f⟩⟨0x98⟩⟨0x80⟩",
        "⟨bow⟩⟨0xc3⟩⟨0xa9⟩⟨eow⟩",
        "⟨0xc3⟩⟨0xa9⟩⟨pad⟩⟨0xe2⟩⟨0x82⟩⟨0xac⟩",
        "⟨0x00⟩",
        "⟨0x0a⟩",
        "⟨foo⟩",
        "⟨bow",
        "bow⟩",
        "⟨BOW⟩",
        "⟨0xGG⟩",
        "⟨0x1⟩",
        "⟨0x123⟩",
        "⟨⟨bow⟩",
        "⟨bow⟩⟩",
        "⟨0x41⟨0x42⟩",
        "⟨pad⟩⟨0x41⟩⟨pad⟩",
        "⟨shift⟩⟨bow⟩Word⟨eow⟩",
        "⟨caps⟩⟨bow⟩word⟨eow⟩",
        "⟨human⟩\n⟨assistant⟩",
        "⟨0xef⟩⟨0xbb⟩⟨0xbf⟩",
    ]

    all_keys: dict[str, None] = {}
    for doc in docs.values():
        for group, entries in doc["tokens"].items():
            if group == "bytes_fallback":
                continue
            for key in entries:
                all_keys[key] = None

    ordered_keys = sorted(all_keys)
    marked_keys = [k for k in ordered_keys if "⟨" in k]
    plain_keys = [k for k in ordered_keys if "⟨" not in k]

    chosen: dict[str, None] = {}
    for s in synthetic:
        chosen[s] = None
    for k in _evenly_spaced(marked_keys, 200):
        chosen[k] = None
    for k in _evenly_spaced(plain_keys, count):
        if len(chosen) >= count:
            break
        chosen[k] = None

    pairs = []
    for pub in list(chosen)[:count]:
        pairs.append([pub, ctok.notation.parse_marked(pub)])
    return pairs


def main() -> None:
    docs = {
        name: json.loads(files("ctok").joinpath("data", name).read_text(encoding="utf-8"))
        for name in ("pieces_v3.json", "pieces_v4_7.json")
    }

    families_out = {}
    for fam in FAMILIES:
        model = ctok.main._model(fam)
        doc = docs[FAMILY_FILES[fam]]
        pieces = _sample_pieces(model.vocab, 400)
        non_pieces = _sample_non_pieces(model.vocab, pieces, 200)
        families_out[fam] = {
            "meta": {
                "message_overhead": model.message_overhead,
                "fold_quotes": model.fold_quotes,
                "allcaps_min": model.allcaps_min,
                "frame_bow": model.frame_bow,
                "turn_markers": model.turn_markers,
            },
            "vocab_len": len(model.vocab),
            "unit_pieces_len": len(model.unit_pieces),
            "byte_tokens_len": len(model.bytes.tokens),
            "bytes_fallback_len": len(doc["tokens"]["bytes_fallback"]),
            "pieces": pieces,
            "non_pieces": non_pieces,
            "char_costs": _sample_chars(model, 3000),
        }

    payload = {
        "families": families_out,
        "parse_marked_pairs": _sample_parse_marked_pairs(docs, 300),
    }

    out_path = Path(__file__).resolve().parents[1] / "tests" / "data" / "ctok_vocab_golden.json"
    out_path.parent.mkdir(parents=True, exist_ok=True)
    text = json.dumps(payload, ensure_ascii=False, separators=(",", ":")) + "\n"
    out_path.write_text(text, encoding="utf-8", newline="\n")
    print(f"Wrote {out_path} ({out_path.stat().st_size} bytes)")


if __name__ == "__main__":
    main()
