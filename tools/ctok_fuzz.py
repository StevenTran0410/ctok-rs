"""Deterministic synthetic text generator targeting every ctok 1.4.0 corner case."""

from __future__ import annotations

import json
import random
import unicodedata
from collections.abc import Iterator
from functools import cache
from importlib.resources import files

from ctok.constants import (
    IDEOGRAPHIC_SYMBOLS,
    LITERAL_MARKER_ESCAPES,
    MARKER_GLYPHS,
    PUNCT_SYMS,
)
from ctok.notation import parse_marked

_FUNNY_SPACES = (
    "\u00a0\u1680\u2000\u2001\u2002\u2003\u2004\u2005"
    "\u2006\u2007\u2008\u2009\u200a\u2028\u2029\u202f\u205f"
)
_ALL_CONTROLS = [chr(c) for c in (*range(0x00, 0x20), *range(0x7F, 0xA0))]
_MARKERS = sorted(MARKER_GLYPHS | {"\ufdd2"})
_ESCAPES = [LITERAL_MARKER_ESCAPES[g] for g in _MARKERS]
_SYRIAC_VOWELS = [chr(0x0711), *(chr(c) for c in range(0x0730, 0x0740))]
_IDEO_MARKS = [
    chr(c) for c in (0x3005, 0x3006, 0x3031, 0x3032, 0x3033, 0x3034, 0x3035, 0x303B, 0x303C)
]
_TONE_MARKS = [chr(c) for c in range(0x302A, 0x3030)]
_VAR_SELECTORS = [*(chr(c) for c in range(0xFE00, 0xFE10)), "\U000e0100", "\U000e01ef"]
_SKIN_TONES = [chr(c) for c in range(0x1F3FB, 0x1F400)]
_REGIONAL = [chr(c) for c in range(0x1F1E6, 0x1F200)]
_NEW_CASED = list("\u1c89\u1c8a\ua7cb\u0264\ua7cc\ua7cd\ua7da\ua7db\ua7dc\u019b")
_ARABIC_DIGITS = [chr(c) for c in range(0x0660, 0x066A)]
_EXT_ARABIC_DIGITS = [chr(c) for c in range(0x06F0, 0x06FA)]
_CONTRACTIONS = [
    "it's",
    "x'S",
    "we'll",
    "x'llo",
    "'First",
    "a 'b",
    "('",
    "'''",
    "I'm",
    "they're",
    "you've",
    "he'd",
    "don't",
    "x'LL",
    "x'lls",
    "1's",
    "!'s",
    "。's",
    "'re",
    "'ve",
    "'s",
    "a's't",
    "x'REXX",
]
_SPECIAL_CASED = [
    "Σ",
    "σ",
    "ς",
    "ΣΑΜΟΣ",
    "ΆΣΣΟΣ",
    "ΟΣΟΣ",
    "ςς",
    "İ",
    "İSTANBUL",
    "aİb",
    "ẞ",
    "STRAẞE",
    "aẞb",
    "ϴ",
    "Θϴ",
    "ǅ",
    "Ǆ",
    "ǆ",
    "ℂ",
    "ℳ",
    "ϓ",
    "ϒ",
    "ℝ",
    "ℕ",
    *_NEW_CASED,
]


@cache
def _unicode_pools() -> dict[str, list[str]]:
    """Sample code points from every Unicode category and plane (once per process)."""
    by_cat: dict[str, list[str]] = {}
    bmp_marks_alpha: list[str] = []
    bmp_marks_sep: list[str] = []
    astral_marks: list[str] = []
    other_digits: list[str] = []
    # Full BMP + strided astral covers every Unicode block and category quickly.
    for cp in (*range(0x0000, 0xD800), *range(0xE000, 0x10000), *range(0x10000, 0x110000, 19)):
        ch = chr(cp)
        cat = unicodedata.category(ch)
        bucket = by_cat.setdefault(cat, [])
        if len(bucket) < 256:
            bucket.append(ch)
        elif cp >= 0x10000 and len(bucket) < 320:
            bucket.append(ch)
        if cat[0] == "M":
            if cp >= 0x10000:
                if len(astral_marks) < 64:
                    astral_marks.append(ch)
            elif unicodedata.combining(ch) != 0 and len(bmp_marks_alpha) < 128:
                bmp_marks_alpha.append(ch)
            elif len(bmp_marks_sep) < 128:
                bmp_marks_sep.append(ch)
        elif (
            cat in ("Nd", "No")
            and cp >= 0x80
            and not (0x0660 <= cp <= 0x0669 or 0x06F0 <= cp <= 0x06F9)
        ):
            if len(other_digits) < 128:
                other_digits.append(ch)
    return {
        "cats": [c for k in sorted(by_cat) for c in by_cat[k]],
        "by_cat_sample": [by_cat[k][0] for k in sorted(by_cat)],
        "bmp_marks": bmp_marks_alpha + bmp_marks_sep,
        "astral_marks": astral_marks,
        "other_digits": other_digits,
    }


@cache
def _vocab_pieces() -> list[str]:
    """Parsed vocabulary pieces from ctok's v3 and v4.7 data files, stripped of markers."""
    seen: set[str] = set()
    out: list[str] = []
    for fname in ("pieces_v3.json", "pieces_v4_7.json"):
        doc = json.loads(files("ctok").joinpath("data", fname).read_text(encoding="utf-8"))
        for group, entries in doc["tokens"].items():
            if group == "bytes_fallback":
                continue
            for raw in entries:
                piece = "".join(ch for ch in parse_marked(raw) if ch not in MARKER_GLYPHS)
                if piece and piece not in seen:
                    seen.add(piece)
                    out.append(piece)
    return out


def _rand_ascii_word(rng: random.Random, min_len: int = 1, max_len: int = 8) -> str:
    n = rng.randint(min_len, max_len)
    return "".join(rng.choices("abcdefghijklmnopqrstuvwxyz", k=n))


def _gen_empty_and_single(rng: random.Random, seq: int) -> str:
    if seq == 0:
        return ""
    if seq % 2 == 1:
        return chr(((seq // 2) * 37) % 3000)
    return chr(rng.randrange(3000))


def _gen_unicode_scripts(rng: random.Random, seq: int) -> str:
    pools = _unicode_pools()
    if seq % 5 == 0:
        # Ensure every category sample appears early.
        return "".join(rng.sample(pools["by_cat_sample"], min(12, len(pools["by_cat_sample"]))))
    chars = pools["cats"]
    return "".join(rng.choice(chars) for _ in range(rng.randint(1, 40)))


def _gen_emoji_astral(rng: random.Random, _seq: int) -> str:
    bases = [
        "\U0001f600",
        "\U0001f469",
        "\U0001f468",
        "\U0001f9d1",
        "\u2696",
        "\u2764",
        "\U0001f3f3",
        "\U0001f680",
    ]
    parts = []
    for _ in range(rng.randint(1, 10)):
        mode = rng.randrange(5)
        if mode == 0:
            parts.append(rng.choice(bases) + rng.choice(_VAR_SELECTORS))
        elif mode == 1:
            parts.append(rng.choice(bases) + rng.choice(_SKIN_TONES))
        elif mode == 2:
            parts.append(rng.choice(bases) + "\u200d" + rng.choice(bases))
        elif mode == 3:
            parts.append(rng.choice(_REGIONAL) + rng.choice(_REGIONAL))
        else:
            parts.append(
                chr(rng.choice((0x10330, 0x10400, 0x1D400, 0x20000, 0x2A700)) + rng.randrange(20))
            )
    return "".join(parts)


def _gen_combining_marks(rng: random.Random, _seq: int) -> str:
    pools = _unicode_pools()
    marks = pools["bmp_marks"] + pools["astral_marks"] + _TONE_MARKS
    bases = ["", "a", "A", "é", "1", "!", "。", "+", "\u2603", " ", "\n", "\U0001f600", "漢"]
    out = []
    for _ in range(rng.randint(1, 16)):
        b = rng.choice(bases)
        m = "".join(rng.choice(marks) for _ in range(rng.randint(1, 3)))
        out.append(b + m)
    if rng.random() < 0.5:
        out.append(_rand_ascii_word(rng, 1, 4))
    return "".join(out)


def _gen_syriac(rng: random.Random, _seq: int) -> str:
    syriac_letters = [chr(c) for c in range(0x0710, 0x072F)]
    seps = ["", " ", "!", ".", "\u0301", "\u0323", "1"]
    out = []
    for _ in range(rng.randint(1, 10)):
        out.append(rng.choice(seps))
        out.append(rng.choice(_SYRIAC_VOWELS))
        if rng.random() < 0.5:
            out.append(rng.choice([*syriac_letters, "a", "B", "\u0300"]))
    return "".join(out)


def _gen_thai_lao(rng: random.Random, _seq: int) -> str:
    forms = [
        "\u0e4d\u0e32",
        "\u0e33",
        "\u0ecd\u0eb2",
        "\u0eb3",
        "\u0e01",
        "\u0e2d",
        "\u0e81",
        " ",
        "a",
        "1",
    ]
    return "".join(rng.choice(forms) for _ in range(rng.randint(2, 24)))


def _gen_hangul(rng: random.Random, _seq: int) -> str:
    chunks = []
    for _ in range(rng.randint(1, 18)):
        kind = rng.randrange(5)
        if kind == 0:
            chunks.append(chr(rng.randint(0x1100, 0x1112)) + chr(rng.randint(0x1161, 0x1175)))
        elif kind == 1:
            chunks.append(chr(rng.randint(0x3131, 0x318E)))
        elif kind == 2:
            chunks.append(chr(rng.randint(0xAC00, 0xD7A3)))
        elif kind == 3:
            chunks.append(chr(rng.randint(0xD7A4, 0xD7AF)))
        else:
            chunks.append(rng.choice([" ", "a", "1", "。"]))
    return "".join(chunks)


def _gen_cjk(rng: random.Random, _seq: int) -> str:
    cjk_chars = (
        [chr(0x4E00 + i * 97) for i in range(60)]
        + [chr(0x3400 + i * 31) for i in range(20)]
        + [chr(0xF900 + i * 7) for i in range(15)]
    )
    ideo_punct = (
        list("、。〃「」『』【】〒〓〜・")
        + list(IDEOGRAPHIC_SYMBOLS)
        + _IDEO_MARKS
        + _TONE_MARKS
        + ["〇"]
    )
    extras = ["?", "？", "!", "！", "1", "2", " ", "a", *list(PUNCT_SYMS)]
    pool = cjk_chars + ideo_punct + extras
    return "".join(rng.choice(pool) for _ in range(rng.randint(1, 30)))


def _gen_fullwidth(rng: random.Random, _seq: int) -> str:
    fw = (
        [chr(c) for c in range(0xFF01, 0xFF60)]
        + [chr(c) for c in range(0xFF65, 0xFFDC)]
        + ["a", "B", "1", " ", "\u3000"]
    )
    return "".join(rng.choice(fw) for _ in range(rng.randint(1, 32)))


def _gen_surrogates(rng: random.Random, _seq: int) -> str:
    parts = []
    for _ in range(rng.randint(1, 12)):
        parts.append(chr(0xD800 + rng.randrange(0x800)))
        if rng.random() < 0.6:
            parts.append(rng.choice(["", " ", "a", "\n", "é", "1"]))
    return "".join(parts)


def _gen_controls(rng: random.Random, _seq: int) -> str:
    parts = []
    if rng.random() < 0.4:
        parts.append(rng.choice(_ALL_CONTROLS) + " ")
    for _ in range(rng.randint(1, 20)):
        parts.append(rng.choice(_ALL_CONTROLS))
        parts.append(rng.choice(["", "a", "B", " ", "\n", "1", "antml:", "Human:"]))
    return "".join(parts)


def _gen_whitespace_ladders(rng: random.Random, seq: int) -> str:
    n_nl = seq % 71
    n_sp = (seq * 7) % 71
    ws = rng.choice(["\t", "\r", "\n", "\r\n", "\f", "\v", " "])
    prefix = rng.choice(["", "a", "1", "!", "x " + " " * (n_sp % 12)])
    mid = ws * rng.randint(0, 4) + (" " * n_sp) + rng.choice(["", "b", "2"])
    return prefix + mid + ("\n" * n_nl)


def _gen_leading_and_funny_spaces(rng: random.Random, _seq: int) -> str:
    head = rng.choice(["", " ", "  ", "   ", "\u3000", "\x00", "\x01 ", rng.choice(_FUNNY_SPACES)])
    body = "".join(
        rng.choice(["a", "B", "1", "!", "。", " ", rng.choice(_FUNNY_SPACES), "\u3000"])
        for _ in range(rng.randint(1, 24))
    )
    return head + body


def _gen_markers_and_escapes(rng: random.Random, _seq: int) -> str:
    pool = (
        _MARKERS
        + _ESCAPES
        + [" ", "a", "B", "\n", "!", "1", "\ufdd1 \ufdd0", "\ufdd1 \ufdd3\ufdd0", "\ufdd1\n \ufdd0"]
    )
    return "".join(rng.choice(pool) for _ in range(rng.randint(1, 16)))


def _gen_turns_and_namespaces(rng: random.Random, _seq: int) -> str:
    turns = [
        "\n\nHuman:",
        "\n\nAssistant:",
        "\n\nhuman:",
        "\n\nASSISTANT:",
        "\n\nHuMaN:",
        "\nHuman:",
        "\n\n\nAssistant: ",
        "\n\nHuman::",
    ]
    ns = [
        "<antml:tag>",
        "</antml:tag>",
        "<//antml:antml:x>",
        "</antml:>",
        "<antml:>",
        "<>antml:x",
        "<antml:a\x01b>",
    ]
    pool = turns + ns + [" hello", " world\n", " ", "123"]
    return "".join(rng.choice(pool) for _ in range(rng.randint(1, 6)))


def _gen_quotes_and_contractions(rng: random.Random, _seq: int) -> str:
    quotes = ["'", '"', "\u2018", "\u2019", "\u201c", "\u201d", "\u201e"]
    parts = [rng.choice(_CONTRACTIONS)]
    for _ in range(rng.randint(0, 6)):
        parts.append(rng.choice([" ", "", "\n", rng.choice(quotes)]))
        parts.append(rng.choice(_CONTRACTIONS + quotes + ["word", "WORD", "123", "!"]))
    return "".join(parts)


def _gen_special_case_and_symbol_letters(rng: random.Random, _seq: int) -> str:
    sym_ranges = [
        *(chr(c) for c in range(0x16EE, 0x16F1)),
        *(chr(c) for c in range(0x2160, 0x2189)),
        *(chr(c) for c in range(0x24B6, 0x24EA)),
        *(chr(c) for c in range(0xA6E6, 0xA6F0)),
    ]
    pool = _SPECIAL_CASED + sym_ranges + ["a", "B", " ", "'s", "1"]
    return "".join(rng.choice(pool) for _ in range(rng.randint(1, 16)))


def _gen_case_patterns(rng: random.Random, _seq: int) -> str:
    words = []
    for _ in range(rng.randint(1, 12)):
        mode = rng.randrange(6)
        w = _rand_ascii_word(rng, 1, 8)
        if mode == 0:
            words.append(w.upper())
        elif mode == 1:
            words.append(w.capitalize())
        elif mode == 2:
            words.append(w + _rand_ascii_word(rng, 1, 5).capitalize())
        elif mode == 3:
            words.append("ヲ" + w.upper() + "ヲ")
        elif mode == 4:
            words.append("း" + w.upper())
        else:
            words.append(w)
    return rng.choice([" ", "  ", "", "\n"]).join(words)


def _gen_digits(rng: random.Random, _seq: int) -> str:
    pools = _unicode_pools()
    parts = []
    for _ in range(rng.randint(1, 8)):
        mode = rng.randrange(5)
        if mode == 0:
            parts.append("".join(rng.choices("0123456789", k=rng.randint(1, 12))))
        elif mode == 1:
            parts.append("".join(rng.choices(_ARABIC_DIGITS, k=rng.randint(1, 6))))
        elif mode == 2:
            parts.append("".join(rng.choices(_EXT_ARABIC_DIGITS, k=rng.randint(1, 6))))
        elif mode == 3 and pools["other_digits"]:
            parts.append("".join(rng.choices(pools["other_digits"], k=rng.randint(1, 4))))
        else:
            parts.append(rng.choice([" ", ".", ",", ":", "'s", "a", "B", "-"]))
    return "".join(parts)


def _gen_code(rng: random.Random, _seq: int) -> str:
    kind = rng.randrange(5)
    w1, w2 = _rand_ascii_word(rng, 2, 8), _rand_ascii_word(rng, 2, 8)
    n1 = rng.randint(0, 99999)
    if kind == 0:
        return json.dumps({"k": w1, "v": [n1, w2, True, None], "nested": {"x": f"{w1}_{w2}"}})
    if kind == 1:
        return (
            f"def {w1}({w2}: int = {n1}) -> str:\n    return f'{{{w2}:02x}}' if {w2} > 0 else ''\n"
        )
    if kind == 2:
        return f"<{w1} id='{n1}'><{w2}>{w1}/{w2}</{w2}></{w1}>"
    if kind == 3:
        return f"| {w1} | {w2} |\n| --- | --- |\n| {n1} | https://example.com/{w1}?q={w2}#h |\n"
    hex_hash = "".join(rng.choices("0123456789abcdef", k=32))
    b64 = (
        "".join(
            rng.choices("ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/", k=24)
        )
        + "=="
    )
    return f"{hex_hash} {b64}"


def _gen_vocab_edges(rng: random.Random, _seq: int) -> str:
    pieces = _vocab_pieces()
    p = rng.choice(pieces)
    mode = rng.randrange(6)
    if mode == 0:
        return p
    if mode == 1:
        sep = rng.choice([" ", "\n", "'", "0", "9", "A", "Z", "!"])
        return p + sep + rng.choice(pieces)
    if mode == 2:
        return p + rng.choice(["x", "0", " ", "!", "É"])
    if mode == 3:
        return p[:-1] if len(p) > 1 else p
    if mode == 4:
        return p[1:] if len(p) > 1 else p
    return p * rng.randint(2, 16)


def _gen_long_runs(rng: random.Random, _seq: int) -> str:
    length = rng.randint(5000, 200000)
    mode = rng.randrange(3)
    if mode == 0:
        ch = rng.choice(["a", "0", " ", "\n", "日", "\U0001f600", "\ufdd0", "\u0661"])
        return ch * length
    if mode == 1:
        unit = rng.choice(["the ", "123 ", "a's ", "xy", "ab\n"])
        return (unit * (length // len(unit) + 1))[:length]
    digits = "".join(rng.choices("0123456789", k=200))
    return (digits * (length // len(digits) + 1))[:length]


_CLASSES = [
    ("empty_and_single", 8, _gen_empty_and_single),
    ("unicode_scripts", 14, _gen_unicode_scripts),
    ("emoji_astral", 8, _gen_emoji_astral),
    ("combining_marks", 10, _gen_combining_marks),
    ("syriac", 6, _gen_syriac),
    ("thai_lao", 6, _gen_thai_lao),
    ("hangul", 8, _gen_hangul),
    ("cjk", 10, _gen_cjk),
    ("fullwidth", 6, _gen_fullwidth),
    ("surrogates", 8, _gen_surrogates),
    ("controls", 10, _gen_controls),
    ("whitespace_ladders", 12, _gen_whitespace_ladders),
    ("leading_and_funny_spaces", 10, _gen_leading_and_funny_spaces),
    ("markers_and_escapes", 10, _gen_markers_and_escapes),
    ("turns_and_namespaces", 10, _gen_turns_and_namespaces),
    ("quotes_and_contractions", 14, _gen_quotes_and_contractions),
    ("special_case_and_symbol_letters", 12, _gen_special_case_and_symbol_letters),
    ("case_patterns", 12, _gen_case_patterns),
    ("digits", 12, _gen_digits),
    ("code", 10, _gen_code),
    ("vocab_edges", 18, _gen_vocab_edges),
    ("long_runs", 1, _gen_long_runs),
]


def _build_schedule() -> tuple[int, ...]:
    """Spread every class evenly across a fixed period of 215 slots."""
    buckets = [[idx] * w for idx, (_, w, _) in enumerate(_CLASSES)]
    out: list[int] = []
    # Interleave deterministically so every class appears in the first 215 indices.
    while any(buckets):
        for b in buckets:
            if b:
                out.append(b.pop())
    return tuple(out)


_SCHEDULE = _build_schedule()


def class_names() -> list[str]:
    """Ordered list of generator class names."""
    return [name for name, _, _ in _CLASSES]


def class_of(index: int) -> str:
    """Class name selected for item ``index``."""
    return _CLASSES[_SCHEDULE[index % len(_SCHEDULE)]][0]


def gen(seed: int, n: int) -> Iterator[str]:
    """Yield ``n`` deterministic synthetic strings covering all ctok edge classes."""
    rng = random.Random(seed)
    counts = [0] * len(_CLASSES)
    period = len(_SCHEDULE)
    for i in range(n):
        cls_idx = _SCHEDULE[i % period]
        seq = counts[cls_idx]
        counts[cls_idx] = seq + 1
        yield _CLASSES[cls_idx][2](rng, seq)
