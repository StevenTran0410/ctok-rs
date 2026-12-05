"""Tests for the ctok_rs.compat drop-in compatibility module."""

from __future__ import annotations

import inspect
import sys

import ctok_rs
import pytest
from ctok_rs.compat import marked_stream, normalize, pieces, token_count, tokenize, witness


@pytest.mark.parametrize("version", ["3.0", "4.7", "4.8"])
@pytest.mark.parametrize("text", ["", "hello, world", "don\u2019t", "a\ud800b", "12345"])
def test_compat_core_matches_ctok_rs(version: str, text: str) -> None:
    assert token_count(text, version) == ctok_rs.token_count(text, version)
    assert normalize(text, version) == ctok_rs.normalize(text, version)
    assert marked_stream(text, version) == ctok_rs.marked_stream(text, version)


def test_compat_default_arguments_match_ctok_rs() -> None:
    assert token_count("hello, world") == ctok_rs.token_count("hello, world")
    assert normalize("\u2018x\u2019") == ctok_rs.normalize("\u2018x\u2019")
    assert marked_stream("hello, world") == ctok_rs.marked_stream("hello, world")


def test_compat_signatures_match_upstream(upstream_ctok) -> None:
    for name in ("token_count", "normalize", "marked_stream"):
        compat_fn = globals()[name]
        upstream_fn = getattr(upstream_ctok, name)
        compat_sig = inspect.signature(compat_fn)
        upstream_sig = inspect.signature(upstream_fn)
        assert list(compat_sig.parameters) == list(upstream_sig.parameters)
        assert [p.default for p in compat_sig.parameters.values()] == [
            p.default for p in upstream_sig.parameters.values()
        ]


@pytest.mark.parametrize("version", ["3.0", "4.7", "4.8"])
def test_compat_delegates_when_upstream_installed(upstream_ctok, version: str) -> None:
    assert tokenize("hello, world", version) == upstream_ctok.tokenize("hello, world", version)
    assert pieces(version) == upstream_ctok.pieces(version)
    first_piece = next(iter(upstream_ctok.pieces(version)))
    assert witness(first_piece, version) == upstream_ctok.witness(first_piece, version)


def test_compat_raises_import_error_without_upstream(monkeypatch: pytest.MonkeyPatch) -> None:
    monkeypatch.setitem(sys.modules, "ctok", None)
    with pytest.raises(ImportError, match="ctok"):
        tokenize("hello")
    with pytest.raises(ImportError, match="ctok"):
        pieces()
    with pytest.raises(ImportError, match="ctok"):
        witness("A")
    # Native functions must still work without upstream ctok.
    assert token_count("hello, world", "3.0") == 10
