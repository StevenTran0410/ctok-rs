"""Drop-in compatibility shim for upstream ``ctok``.

Use ``from ctok_rs.compat import token_count`` in place of
``from ctok import token_count``. Only counting-path functions
(``token_count``, ``normalize``, ``marked_stream``) are accelerated by
``ctok_rs``; ``tokenize``, ``pieces``, and ``witness`` lazily delegate to
upstream ``ctok`` when it is installed.
"""

from typing import Any

from ctok_rs import marked_stream, normalize, token_count

__all__ = [
    "token_count",
    "tokenize",
    "normalize",
    "marked_stream",
    "pieces",
    "witness",
]


def _import_upstream(name: str) -> Any:
    try:
        import ctok
    except ImportError as exc:
        raise ImportError(
            f"ctok_rs.compat.{name} is not ported by ctok-rs; "
            "install the upstream package: pip install ctok==1.4.0"
        ) from exc
    return ctok


def tokenize(text: str, version: str = "3.0") -> list[str]:
    """Return ``text`` as public-notation token strings (delegates to upstream ``ctok``)."""
    return _import_upstream("tokenize").tokenize(text, version=version)


def pieces(version: str = "3.0") -> dict[str, dict[str, Any]]:
    """Return vocabulary pieces mapped to witness records (delegates to upstream ``ctok``)."""
    return _import_upstream("pieces").pieces(version=version)


def witness(piece: str, version: str = "3.0") -> dict[str, Any]:
    """Return the witness record for ``piece`` (delegates to upstream ``ctok``)."""
    return _import_upstream("witness").witness(piece, version=version)
