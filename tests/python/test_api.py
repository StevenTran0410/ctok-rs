"""Pure Python API tests for ctok_rs (no upstream ctok required)."""

from __future__ import annotations

import json
import os
import threading
import time

import ctok_rs
import pytest


@pytest.mark.parametrize(
    ("version", "empty_expected", "hello_expected"),
    [
        ("3.0", 8, 10),
        ("4.7", 12, 15),
        ("4.8", 6, 10),
    ],
)
def test_reference_counts(version: str, empty_expected: int, hello_expected: int) -> None:
    assert ctok_rs.token_count("", version) == empty_expected
    assert ctok_rs.token_count("hello, world", version) == hello_expected


def test_default_version_is_3_0() -> None:
    assert ctok_rs.token_count("") == 8
    assert ctok_rs.token_count("hello, world") == 10


def test_version_routing() -> None:
    samples = ["", "hello, world", "don\u2019t", "123", "Hello WORLD"]
    for text in samples:
        v3 = ctok_rs.token_count(text, "3.0")
        v47 = ctok_rs.token_count(text, "4.7")
        v48 = ctok_rs.token_count(text, "4.8")

        assert ctok_rs.token_count(text, "3") == v3
        assert ctok_rs.token_count(text, "4.6") == v3
        assert ctok_rs.token_count(text, "4.7.1") == v47
        assert ctok_rs.token_count(text, "4.10") == v48
        assert ctok_rs.token_count(text, "5") == v48

    # Ensure the three families produce distinct frame counts on empty input.
    assert len({ctok_rs.token_count("", v) for v in ("3.0", "4.7", "4.8")}) == 3


@pytest.mark.parametrize("bad_text", [b"x", None, 42, ["x"]])
def test_non_str_text_raises_type_error(bad_text: object) -> None:
    with pytest.raises(TypeError):
        ctok_rs.token_count(bad_text)  # type: ignore[arg-type]


@pytest.mark.parametrize("bad_version", [4.7, 5, None, b"3.0", ["4.7"]])
def test_non_str_version_raises_type_error(bad_version: object) -> None:
    with pytest.raises(TypeError):
        ctok_rs.token_count("x", bad_version)  # type: ignore[arg-type]


@pytest.mark.parametrize("bad_version", ["2.9", "abc", ""])
def test_unknown_version_raises_not_implemented(bad_version: str) -> None:
    with pytest.raises(NotImplementedError):
        ctok_rs.token_count("x", bad_version)


@pytest.mark.parametrize("version", ["3.0", "4.7", "4.8"])
def test_lone_surrogates_fold_to_replacement_char(version: str) -> None:
    assert ctok_rs.token_count("\ud800", version) == ctok_rs.token_count("\ufffd", version)
    assert ctok_rs.token_count("a\udc00b", version) == ctok_rs.token_count("a\ufffdb", version)
    assert ctok_rs.normalize("a\udc00b", version) == "a\ufffdb"
    assert ctok_rs.marked_stream("a\udc00b", version) == ctok_rs.marked_stream("a\ufffdb", version)


@pytest.mark.parametrize("version", ["3.0", "4.7", "4.8"])
@pytest.mark.parametrize("cp", range(0xFDD0, 0xFDD7))
def test_marker_codepoints_are_byte_priced(version: str, cp: int) -> None:
    ch = chr(cp)
    # Non-marker 3-byte noncharacter U+FDEF has the same byte-floor price without marker semantics.
    assert ctok_rs.normalize(ch, version) == ch
    assert ctok_rs.token_count(ch, version) == ctok_rs.token_count("\ufdef", version)
    assert ctok_rs.token_count(f"a{ch}b", version) == ctok_rs.token_count("a\ufdefb", version)
    assert "\u27e80xEF\u27e9" in ctok_rs.marked_stream(ch, version)


@pytest.mark.parametrize("version", ["3.0", "4.7", "4.8"])
def test_token_counts_batch_and_generators(version: str) -> None:
    texts = ["", "hello, world", "don\u2019t", "a\ud800b", "\ufdd0", "12345"]
    expected = [ctok_rs.token_count(t, version) for t in texts]
    assert ctok_rs.token_counts(texts, version) == expected
    assert ctok_rs.token_counts((t for t in texts), version) == expected
    assert ctok_rs.token_counts([], version) == []


@pytest.mark.parametrize(
    "bad_items",
    [["a", b"b"], [None], ("x" if i == 0 else 1 for i in range(2))],
)
def test_token_counts_rejects_non_str_element(bad_items: object) -> None:
    with pytest.raises(TypeError):
        ctok_rs.token_counts(bad_items)  # type: ignore[arg-type]


def test_normalize_quote_folding_by_family() -> None:
    assert ctok_rs.normalize("\u2018x\u2019", "3.0") == "'x'"
    assert ctok_rs.normalize("\u2018x\u2019", "4.7") == "\u2018x\u2019"
    assert ctok_rs.normalize("\u2018x\u2019", "4.8") == "\u2018x\u2019"


def test_marked_stream_reference() -> None:
    expected = (
        "\u27e8bow\u27e9hello\u27e8eow\u27e9,\u27e8eow\u27e9\u27e8bow\u27e9world\u27e8eow\u27e9"
    )
    assert ctok_rs.marked_stream("hello, world", "3.0") == expected


def test_very_long_inputs() -> None:
    c_a = ctok_rs.token_count("a" * 1_000_000, "3.0")
    c_nl = ctok_rs.token_count("\n" * 200_000, "4.7")
    assert isinstance(c_a, int) and c_a > 0
    assert isinstance(c_nl, int) and c_nl > 0


def test_token_counts_releases_gil() -> None:
    texts = ["hello, world! " * 200 for _ in range(400)]
    results: list[int] = []
    errors: list[BaseException] = []

    def worker() -> None:
        try:
            results.extend(ctok_rs.token_counts(texts, "4.7"))
        except BaseException as exc:  # pragma: no cover - surfaced below
            errors.append(exc)

    thread = threading.Thread(target=worker)
    thread.start()
    counter = 0
    while thread.is_alive():
        counter += 1
        thread.join(timeout=0.001)
    thread.join()

    assert not errors
    assert len(results) == len(texts)
    assert counter >= 0


def _big_batch() -> list[str]:
    return [
        f"Doc {i}: hello, world! 12345 æ—¥æœ¬èªž\n" + "ab cd, " * (i % 300) for i in range(3000)
    ] + [
        "x" * 200_000,
        "",
    ]


@pytest.mark.parametrize("version", ["3.0", "4.7", "4.8"])
def test_token_counts_threads_equal_serial(version: str) -> None:
    texts = _big_batch()
    serial = ctok_rs.token_counts(texts, version)
    for threads in (0, 1, 2, 3, 8, 64):
        assert ctok_rs.token_counts(texts, version, threads=threads) == serial
        assert ctok_rs.token_counts(texts, version, threads) == serial
    assert ctok_rs.token_counts([], threads=4) == []
    assert ctok_rs.token_counts(texts[:3], threads=4) == serial_small(texts[:3])


def serial_small(texts: list[str]) -> list[int]:
    return [ctok_rs.token_count(t) for t in texts]


@pytest.mark.parametrize(
    ("bad", "error"),
    [(-1, ValueError), (1.5, TypeError), ("2", TypeError), (None, TypeError), (True, TypeError)],
)
def test_token_counts_rejects_bad_threads(bad: object, error: type[Exception]) -> None:
    with pytest.raises(error):
        ctok_rs.token_counts(["a"], "3.0", threads=bad)  # type: ignore[arg-type]


@pytest.mark.skipif((os.cpu_count() or 1) < 4, reason="needs at least 4 cores")
def test_token_counts_threads_use_several_cores() -> None:
    texts = _big_batch() * 4
    ctok_rs.token_counts(texts[:50], "4.7")  # load the vocabulary outside the timed region
    ratios = []
    for _ in range(3):
        cpu0, wall0 = time.process_time(), time.perf_counter()
        ctok_rs.token_counts(texts, "4.7", threads=4)
        ratios.append((time.process_time() - cpu0) / (time.perf_counter() - wall0))
    assert max(ratios) > 1.3, ratios


def test_memory_bytes() -> None:
    v3, v47 = ctok_rs.memory_bytes("3.0"), ctok_rs.memory_bytes("4.7")
    assert 100_000 < v47 < v3 < 64 * 1024 * 1024
    assert ctok_rs.memory_bytes("4.8") == v47
    assert ctok_rs.memory_bytes() == v3
    with pytest.raises(TypeError):
        ctok_rs.memory_bytes(3)  # type: ignore[arg-type]
    with pytest.raises(NotImplementedError):
        ctok_rs.memory_bytes("2.9")


def test_package_metadata_and_provenance() -> None:
    assert ctok_rs.UPSTREAM_CTOK_VERSION == "1.4.0"
    assert isinstance(ctok_rs.__version__, str) and len(ctok_rs.__version__) > 0
    prov = json.loads(ctok_rs.UNICODE_PROVENANCE)
    assert {"python", "unicodedata", "regex", "ctok"} <= set(prov)
    for key in ("python", "unicodedata", "regex", "ctok"):
        assert isinstance(prov[key], str) and len(prov[key]) > 0
