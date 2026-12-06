"""Corpora parity tests comparing ctok_rs against upstream ctok and recorded counts."""

from __future__ import annotations

import ctok_fixtures
import ctok_rs
import pytest

VERSIONS = ("3.0", "4.7", "4.8")
VERSION_TO_FAMILY = {version: family for family, version in ctok_fixtures.FAMILIES.items()}

_CORPUS_CACHE: dict[tuple[str, str], list[tuple[str, str]]] = {}


def _get_corpus(fixtures_dir, corpus: str) -> list[tuple[str, str]]:
    cache_key = (str(fixtures_dir), corpus)
    if cache_key not in _CORPUS_CACHE:
        _CORPUS_CACHE[cache_key] = list(ctok_fixtures.load_corpus(corpus, root=fixtures_dir))
    return _CORPUS_CACHE[cache_key]


@pytest.mark.parametrize("version", VERSIONS)
@pytest.mark.parametrize("corpus", list(ctok_fixtures.CORPORA))
def test_corpus_parity_and_recorded_accuracy(
    upstream_ctok,
    fixtures_dir,
    record_property,
    corpus: str,
    version: str,
) -> None:
    docs = _get_corpus(fixtures_dir, corpus)
    keys = [key for key, _ in docs]
    texts = [text for _, text in docs]

    rs_counts = ctok_rs.token_counts(texts, version)
    py_counts = [upstream_ctok.token_count(text, version) for text in texts]
    assert ctok_rs.token_counts(texts, version, threads=0) == rs_counts

    mismatches = [
        (key, got, want) for key, got, want in zip(keys, rs_counts, py_counts) if got != want
    ]
    assert not mismatches, (
        f"[{corpus} v{version}] {len(mismatches)} mismatches; first 5: {mismatches[:5]}"
    )

    family = VERSION_TO_FAMILY.get(version)
    if family is not None:
        recorded = ctok_fixtures.recorded_counts(corpus, family, root=fixtures_dir)
        rs_exact = sum(got == recorded[key] for key, got in zip(keys, rs_counts))
        py_exact = sum(want == recorded[key] for key, want in zip(keys, py_counts))
        summary = (
            f"{corpus} v{version} ({family}): "
            f"ctok_rs exact={rs_exact}/{len(docs)}, ctok exact={py_exact}/{len(docs)}"
        )
        print(summary)
        record_property("exact_match_summary", summary)
        record_property("ctok_rs_exact", rs_exact)
        record_property("ctok_exact", py_exact)
        assert rs_exact == py_exact
