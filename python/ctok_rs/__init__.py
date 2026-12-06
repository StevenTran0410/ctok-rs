"""Exact Rust port of ctok's offline Claude token counter.

Unofficial port, not affiliated with Anthropic or the ctok author.

Example:
    >>> import ctok_rs
    >>> ctok_rs.token_count("hello, world", "3.0")
    10
    >>> ctok_rs.token_count("hello, world", "4.8")
    10
    >>> ctok_rs.token_counts(["hello", "world"], "4.7")
    [13, 12]
"""

from ctok_rs._ctok_rs import (
    UNICODE_PROVENANCE,
    UPSTREAM_CTOK_VERSION,
    __version__,
    marked_stream,
    memory_bytes,
    normalize,
    token_count,
    token_counts,
)

__all__ = [
    "UNICODE_PROVENANCE",
    "UPSTREAM_CTOK_VERSION",
    "__version__",
    "marked_stream",
    "memory_bytes",
    "normalize",
    "token_count",
    "token_counts",
]
