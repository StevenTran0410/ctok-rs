"""Generate synthetic golden test data for stream tests using upstream ctok 1.4.0."""

from __future__ import annotations

import importlib
import json
import random
import unicodedata
from pathlib import Path

N = importlib.import_module("ctok.normalize")
M = importlib.import_module("ctok.main")

CLS = {"wordy": 0, "hard": 1, "digit": 2, "punct": 3, "space": 4, "turn": 5}
HK = {"punct": 0, "number": 1, "letter": 2}
FAMILIES = ("v3", "v4.7", "v4.8")

OUT_PATH = Path(__file__).resolve().parents[1] / "tests" / "data" / "ctok_stream_golden.jsonl"
MAX_BYTES = 400 * 1024


def char_fact(c: str) -> list:
    low = N._lower(c)
    flags = (
        (1 if N._stray_mark(c) else 0)
        | (2 if N._is_selector(c) else 0)
        | (4 if N._marks_like_punct(c) else 0)
        | (8 if N._digit_border(c) else 0)
        | (16 if N._is_upper(c) else 0)
        | (32 if N._is_lower(c) else 0)
        | (64 if (c in N._NEW_CASED or unicodedata.category(c)[0] in ("L", "M")) else 0)
    )
    return [CLS[N.classify(c)], HK[N._hard_kind(c)], flags, low]


def curated_texts() -> list[str]:
    return [
        "",
        " ",
        "  ",
        "   ",
        "\t",
        " \t",
        "\t ",
        "\n",
        "\n\n",
        " \n",
        "  \n",
        "\t\n",
        " a",
        "  a",
        "   a",
        " \ta",
        "\t a",
        " 1",
        "  1",
        " !",
        "  !",
        " 'a",
        "  'a",
        " 文",
        " \u0301",
        " \u0301a",
        "\u0345",
        " \u0345",
        "\u0345a",
        "\u0345A",
        "\u0345Abc",
        "\u0345ABC",
        "\u0345ABCD",
        "\u0345\u05b0",
        "\u0345\u05b0a",
        "1\u0345",
        "!\u0345",
        "文\u0345",
        "😀\u0345",
        "\u0345!",
        "\u0345's",
        "a\u0301\u0345",
        "\u0363",
        "\u0363a",
        "\u05b0",
        "\u05b0a",
        "\u00a0a",
        "\u0000a",
        "\x01 a",
        "\x07\x08",
        "\u2000a",
        "\u3000a",
        " \u3000a",
        "a\n",
        "a\n\n\n",
        "a \n",
        "a\nb",
        "a\n b",
        "a\n B",
        "a\n ABCD",
        "a b",
        "a  b",
        "a B",
        "a Bcd",
        "a ABCD",
        "a ABC",
        "A B C",
        "AB CD EFGH",
        "GaN WiFi QQ",
        "hELLO wORLD",
        "İ",
        "Aİ",
        "İA",
        "Aİb",
        "AİB",
        "İSTANBUL",
        "ẞ",
        "Aẞ",
        "ẞA",
        "Aẞb",
        "AẞB",
        "GROẞE",
        "Maẞe",
        "Σ",
        "ΣΑ",
        "ΣΑΒ",
        "ΣΑΒΓ",
        "ΑΣ",
        "ΑΣΒΓ",
        "Σς",
        "Ας",
        "ς",
        "σ",
        "ϴ",
        "Θϴ",
        "ϴΘ",
        "ΘϴΑΒ",
        "ϴabc",
        "\u1c89",
        "\u1c89\u1c89\u1c89\u1c89",
        "\ua7cb\ua7cc\ua7da\ua7dc",
        "\ua7cbabc",
        "ǅ",
        "ǅabc",
        "ǅABCD",
        "ℳ",
        "ℂ",
        "ϓ",
        "ϒ",
        "ヲBUTTヲ",
        "းUNDPA",
        "ABCヲ",
        "ABCDヲ",
        "Aヲbc",
        "A\u0301BC",
        "A\u0301BCD",
        "A\u0301bcd",
        "it's",
        "we'll",
        "I'm",
        "you're",
        "they've",
        "she'd",
        "don't",
        "x'S",
        "x'LL",
        "x'llo",
        "x'lls",
        "x'z",
        "A's",
        "1's",
        "文's",
        "'s",
        " 's",
        "''s",
        ".'s",
        "!'s",
        "('s",
        "\u0301's",
        "a\u0301's",
        "'a",
        " 'a",
        "a 'b",
        "'First",
        "x 'REXX",
        "'1",
        "'\u0301",
        "'\u0301a",
        "''a",
        "('a",
        "it\u2019s",
        "\u2018a",
        "\u201ca\u201d",
        "\u201es",
        "0",
        "123",
        " 123",
        "123 ",
        "٠١٢",
        "۰۱۲",
        "०१२",
        "０１２",
        "①②",
        "½",
        "〇",
        "ⅠⅡⅢ",
        "ⅰⅱⅲ",
        "ᛮ",
        "ꛦ",
        "〡",
        "文123",
        "文①",
        "①文",
        "文？",
        "？文",
        "1。？ 1",
        "1 ？。1",
        "1？。 1",
        "1 。？1",
        "⚖\ufe0f",
        "⚖\ufe0f!",
        "!\ufe0f",
        "文\ufe0f",
        "〄",
        "〬 䦜",
        "a  〬",
        "）",
        "（",
        "—",
        "中文テスト",
        "あいうカタカナーヶ々〆",
        "한국어",
        "\ud7a4",
        "مرحبا",
        "שלום",
        "สวัสดี",
        "ก\u0e4d\u0e32",
        "नमस्ते",
        "ܐ\u0711ܒ",
        "\u0711",
        "\u0730a",
        "!\u0730",
        "\u0730\u0301",
        "\u0301",
        "\u0301a",
        "\u0301A",
        "\u0301ABC",
        "\u0301ABCD",
        "\u0301\u0308a",
        "1\u0301",
        "!\u0301",
        "文\u0301",
        "😀\u0301",
        "\u0301!",
        "a\u0301",
        "a\u0323\u0301",
        "a\u200d",
        "\u200b😀",
        "a\u0301\u20dd",
        "😀",
        "😀😁",
        "👨\u200d👩",
        "𐌀",
        "𝟢",
        "\U000e0100",
        "\U0001d165",
        "\ufdd0\ufdd1\ufdd2\ufdd3\ufdd4\ufdd5\ufdd6",
        "\ue000\ue001\ue002\ue003\ue004\ue005\ue006",
        "\n\nHuman: hi",
        "\n\nassistant: ok",
        "\n\nHUMAN:   a\n\nAssistant: b\n",
        "\n\nHuman:\n",
        "<antml:foo>bar</antml:foo>",
        "\r",
        "\f",
        "\v",
        "a\rb",
        "a \rb",
        "a\r b",
        "a \tb",
        "a\t b",
        "\ud800",
        "a\ud800b",
        "\u00ad",
        "a\u00adb",
        "ab's",
        "ab'll",
        "ab're",
        "ab've",
        "ab'd",
        "ab'm",
        "ab't",
        "'t",
        "''t",
        " 't",
        "a\n\nHuman: x",
        " \n\nHuman: x",
        "a\n\nb",
    ]


def build_chunks() -> list[str]:
    return [
        "hello",
        "Hello",
        "HELLO",
        "HI",
        "TEST",
        "GaN",
        "WiFi",
        "a",
        "A",
        "İ",
        "Aİ",
        "ẞ",
        "Aẞ",
        "Σ",
        "ΣΑΒΓ",
        "ς",
        "ϴ",
        "Θϴ",
        "\u1c89",
        "\ua7cb",
        "ǅ",
        "ℳ",
        "ヲ",
        "it's",
        "we'll",
        "don't",
        "x'S",
        "x'llo",
        "'",
        "'s",
        "'ll",
        "'re",
        "'ve",
        "'d",
        "'m",
        "'t",
        "\u2019",
        "\u2018",
        "\u201c",
        "\u201d",
        "\u201e",
        "0",
        "7",
        "42",
        "٠",
        "۰",
        "०",
        "①",
        "½",
        "〇",
        "Ⅰ",
        "ⅱ",
        "ᛮ",
        "ꛦ",
        "!",
        ".",
        ",",
        "?",
        "—",
        "»",
        "（",
        "）",
        "？",
        "。",
        "〄",
        "〬",
        "文",
        "字",
        "あ",
        "カ",
        "ー",
        "々",
        "한",
        "글",
        "\ud7a4",
        "م",
        "ر",
        "ש",
        "ก",
        "\u0e4d\u0e32",
        "क",
        "\u094d",
        "ܐ",
        "\u0711",
        "\u0730",
        "\u0301",
        "\u0308",
        "\u0323",
        "\u0345",
        "\u0363",
        "\u05b0",
        "\u20dd",
        "\ufe0f",
        "\u200b",
        "\u200d",
        "😀",
        "⚖\ufe0f",
        "𐌀",
        "𝟢",
        "\U0001d165",
        "\U000e0100",
        " ",
        "  ",
        "\t",
        "\n",
        "\u00a0",
        "\u3000",
        "\x00",
        "\x01",
        "\ufdd0",
        "\ufdd1",
        "\ufdd2",
        "\ufdd3",
        "\ufdd4",
        "\ufdd5",
        "\ufdd6",
        "\ue000",
        "\ue001",
        "\n\nHuman:",
        "\n\nAssistant:",
        "ⅠⅡⅢⅣ",
        "ⓐⓑⓒⓓ",
    ]


def main() -> None:
    rng = random.Random(20261205)
    models = {fam: M._model(fam) for fam in FAMILIES}
    chunks = build_chunks()

    texts: list[str] = list(curated_texts())
    while len(texts) < 1200:
        n_parts = rng.randint(1, 5)
        prefix = " " if rng.random() < 0.25 else ""
        suffix = "\n" * rng.randint(0, 2) if rng.random() < 0.25 else ""
        body = "".join(rng.choices(chunks, k=n_parts))
        texts.append(prefix + body + suffix)

    rows: list[dict] = []
    seen: set[tuple[str, str, bool]] = set()
    chars: set[str] = {"\u03c3", "\u03c2"}

    for fam in FAMILIES:
        model = models[fam]
        for raw in texts:
            norm = N.prepare(raw, model)
            head_space = N.raw_head_space(raw)
            key = (fam, norm, head_space)
            if key in seen:
                continue
            seen.add(key)
            stream = N.stream_norm(norm, model, raw_head_space=head_space, protected=True)
            rows.append(
                {
                    "family": fam,
                    "norm": norm,
                    "head_space": head_space,
                    "stream": stream,
                }
            )
            chars.update(norm)

    # Close over chars of every `low` string.
    queue = list(chars)
    while queue:
        c = queue.pop()
        for lc in N._lower(c):
            if lc not in chars:
                chars.add(lc)
                queue.append(lc)

    facts = {c: char_fact(c) for c in sorted(chars)}

    OUT_PATH.parent.mkdir(parents=True, exist_ok=True)
    lines = [json.dumps({"facts": facts}, ensure_ascii=False, separators=(",", ":"))]
    for row in rows:
        lines.append(json.dumps(row, ensure_ascii=False, separators=(",", ":")))

    payload = "\n".join(lines) + "\n"
    encoded = payload.encode("utf-8")
    if len(encoded) > MAX_BYTES:
        raise RuntimeError(f"Golden file too large: {len(encoded)} bytes > {MAX_BYTES}")
    OUT_PATH.write_bytes(encoded)
    print(f"Wrote {len(rows)} rows, {len(facts)} facts, {len(encoded)} bytes to {OUT_PATH}")


if __name__ == "__main__":
    main()
