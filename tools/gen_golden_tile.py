"""Generate self-contained DP and frame_tail golden cases using upstream ctok 1.4.0."""

from __future__ import annotations

import json
import random
from pathlib import Path

import ctok.constants as c_const
import ctok.engine as c_eng
import ctok.main as c_main

OUT_PATH = Path(__file__).resolve().parents[1] / "tests" / "data" / "ctok_tile_golden.jsonl"
MAX_BYTES = 400 * 1024


def make_vocab(rng: random.Random, vid: int) -> tuple[list[str], dict[str, int], list[str]]:
    ascii_digits = list("0123456789")
    letters = list("abcdefxyz")
    non_ascii_digits = ["\u0662", "\uff10", "\u00b2"]
    markers = [
        c_const.BOW_G,
        c_const.EOW_G,
        c_const.SHIFT_G,
        c_const.CAPS_G,
        c_const.HUMAN_G,
        c_const.ASSISTANT_G,
    ]
    nl = ["\n"]

    if vid == 0:
        # Overlapping digit groups, missing singletons, markers, non-ASCII digits.
        alphabet = list("012349abxyz\n\u0662\uff10\u00b2") + markers[:4]
        pieces = [
            "1",
            "2",
            "3",
            "4",
            "12",
            "23",
            "34",
            "123",
            "234",
            "1234",
            "a",
            "b",
            "ab",
            "ba",
            "aba",
            "bab",
            "ax",
            "xb",
            "xyz",
            "12a",
            "a34",
            "12\u0662",
            "\u066234",
            "\n",
            "\n\n",
            "\n\n\n\n",
            c_const.BOW_G,
            c_const.EOW_G,
            c_const.BOW_G + "ab",
            "ab" + c_const.EOW_G,
            c_const.BOW_G + "ab" + c_const.EOW_G,
            c_const.SHIFT_G + c_const.BOW_G + "ab",
        ]
        units = {ch: rng.randint(1, 4) for ch in alphabet}
        units["\n"] = 1
        for m in markers[:4]:
            units[m] = 1
        return pieces, units, alphabet

    if vid == 1:
        # Newline ladder + short/long overlaps.
        alphabet = list("0123abcn\n") + [c_const.BOW_G, c_const.EOW_G]
        pieces = [
            "\n",
            "\n\n",
            "\n\n\n",
            "\n\n\n\n\n",
            "\n" * 8,
            "0",
            "1",
            "2",
            "3",
            "01",
            "12",
            "23",
            "012",
            "123",
            "0123",
            "a",
            "b",
            "ab",
            "bc",
            "abc",
            "abcn",
            "cn",
            c_const.BOW_G,
            c_const.EOW_G,
        ]
        units = {ch: rng.randint(1, 4) for ch in alphabet}
        units["\n"] = 1
        units[c_const.BOW_G] = 1
        units[c_const.EOW_G] = 1
        return pieces, units, alphabet

    # Random small vocabularies with overlapping pieces and deliberate gaps.
    pool = (
        ascii_digits[: rng.randint(4, 10)]
        + letters[: rng.randint(4, 9)]
        + non_ascii_digits[:2]
        + nl
    )
    k_markers = rng.randint(1, 4)
    alphabet = pool + markers[:k_markers]

    pieces_set: set[str] = set()
    # Keep most single chars, omit a few deliberately.
    for ch in alphabet:
        if rng.random() < 0.78:
            pieces_set.add(ch)
    # Always add some digit-group pieces.
    for _ in range(rng.randint(8, 18)):
        ln = rng.randint(1, 4)
        pieces_set.add("".join(rng.choice(ascii_digits[:6]) for _ in range(ln)))
    # Multi-char overlapping pieces of length 2..5 over alphabet.
    for _ in range(rng.randint(20, 40)):
        ln = rng.randint(2, 5)
        pieces_set.add("".join(rng.choice(alphabet) for _ in range(ln)))
    # Ensure overlap chains exist.
    if len(alphabet) >= 4:
        base = "".join(rng.choice(alphabet[:6]) for _ in range(5))
        for s in range(len(base)):
            for e in range(s + 2, min(len(base), s + 5) + 1):
                if rng.random() < 0.65:
                    pieces_set.add(base[s:e])

    units = {ch: rng.randint(1, 4) for ch in alphabet}
    for m in markers[:k_markers]:
        units[m] = 1
    return sorted(pieces_set), units, alphabet


def build_texts(rng: random.Random, vid: int, alphabet: list[str], count: int) -> list[str]:
    texts: list[str] = []
    if vid == 0:
        texts.extend(
            [
                "",
                "1",
                "12",
                "123",
                "1234",
                "123412341234",
                "12a34",
                "12\u066234",
                "12\uff1034",
                "12\u00b234",
                "xyz",
                "axb",
                "z",
                "zz",
                "\n" * 1,
                "\n" * 5,
                "\n" * 13,
                c_const.BOW_G + "ab" + c_const.EOW_G,
                c_const.SHIFT_G + c_const.BOW_G + "ab" + c_const.EOW_G,
                c_const.CAPS_G + "xyz",
            ]
        )
    elif vid == 1:
        for k in range(0, 35):
            texts.append("\n" * k)
        texts.extend(["0123" * 8, "01230123012", "abcn" * 5])

    while len(texts) < count:
        mode = rng.random()
        if mode < 0.25:
            # Pure ASCII digit run to trigger digit_tie heavily.
            ln = rng.randint(1, 36)
            digits = [c for c in alphabet if c.isascii() and c.isdigit()]
            if digits:
                texts.append("".join(rng.choice(digits) for _ in range(ln)))
                continue
        if mode < 0.35:
            # Newline run or mixed newline+text.
            nl_count = rng.randint(1, 24)
            tail = "".join(rng.choice(alphabet) for _ in range(rng.randint(0, 8)))
            texts.append("\n" * nl_count + tail)
            continue
        ln = rng.randint(1, 40)
        texts.append("".join(rng.choice(alphabet) for _ in range(ln)))
    return texts[:count]


def main() -> None:
    rng = random.Random(20261206)
    OUT_PATH.parent.mkdir(parents=True, exist_ok=True)

    rows: list[str] = []
    num_vocabs = 24
    per_vocab = 135  # 24 * 135 = 3240 DP rows

    for vid in range(num_vocabs):
        pieces, units, alphabet = make_vocab(rng, vid)
        trie = c_eng.ReverseTrie(pieces)
        rows.append(
            json.dumps(
                {"kind": "vocab", "id": vid, "pieces": pieces, "units": units},
                ensure_ascii=False,
            )
        )

        texts = build_texts(rng, vid, alphabet, per_vocab)
        for text in texts:
            cost, spans = c_eng.min_vocab_tile(text, trie, lambda j, t=text, u=units: u[t[j]])
            rows.append(
                json.dumps(
                    {
                        "kind": "dp",
                        "v": vid,
                        "t": text,
                        "c": int(cost),
                        "s": len(spans),
                    },
                    ensure_ascii=False,
                )
            )

    # Real frame_tail lengths for v3 and v4.7 (v4.8 uses the same vocabulary as v4.7).
    tail_ns = list(range(0, 60)) + [64, 100, 128, 255, 256, 512, 1000]
    for fam in ("v3", "v4.7"):
        model = c_main._model(fam)
        for n in tail_ns:
            tail_len = len(c_eng.frame_tail(n, model))
            rows.append(
                json.dumps(
                    {"kind": "tail", "fam": fam, "n": n, "len": tail_len},
                    ensure_ascii=False,
                )
            )

    payload = "\n".join(rows) + "\n"
    raw = payload.encode("utf-8")
    if len(raw) > MAX_BYTES:
        raise RuntimeError(f"Golden file too large: {len(raw)} bytes > {MAX_BYTES}")
    OUT_PATH.write_bytes(raw)
    dp_count = num_vocabs * per_vocab
    tail_count = 2 * len(tail_ns)
    print(
        f"Wrote {len(rows)} rows ({dp_count} dp, {tail_count} tail), {len(raw)} bytes -> {OUT_PATH}"
    )


if __name__ == "__main__":
    main()
