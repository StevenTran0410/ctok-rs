from collections.abc import Iterable

__version__: str
UPSTREAM_CTOK_VERSION: str
UNICODE_PROVENANCE: str

def token_count(text: str, version: str = "3.0") -> int:
    """Return the reconstructed token count of ``text`` as a single user message.

    Version routing matches upstream ``ctok``: ``>= 4.8`` selects v4.8,
    ``>= 4.7`` selects v4.7, and ``>= 3.0`` selects v3 (with ``"5" == "5.0"``).
    Lone surrogates in ``text`` are folded to U+FFFD.

    Raises:
        TypeError: If ``text`` or ``version`` is not a ``str``.
        NotImplementedError: If ``version`` does not map to a supported family.
    """
    ...

def token_counts(texts: Iterable[str], version: str = "3.0", threads: int = 1) -> list[int]:
    """Return token counts for every ``str`` in ``texts``, in order.

    Releases the GIL while counting. ``threads`` is the most worker threads to
    use: ``1`` counts on the calling thread, ``0`` uses every core, and small
    batches (under 64 KiB of UTF-8) always stay on the calling thread. The
    counts do not depend on ``threads``. Lone surrogates in any item are
    folded to U+FFFD.

    Raises:
        TypeError: If ``version`` is not a ``str`` or any item in ``texts`` is not a ``str``.
        TypeError: If ``threads`` is not an ``int`` (a ``bool`` is refused).
        ValueError: If ``threads`` is negative.
        NotImplementedError: If ``version`` does not map to a supported family.
    """
    ...

def memory_bytes(version: str = "3.0") -> int:
    """Return the heap bytes held by the loaded vocabulary of ``version``.

    Counts the trie, the character sets and the caches; the embedded piece list and the
    shared Unicode tables are not included. Loads the vocabulary if it is not loaded yet.

    Raises:
        TypeError: If ``version`` is not a ``str``.
        NotImplementedError: If ``version`` does not map to a supported family.
    """
    ...

def normalize(text: str, version: str = "3.0") -> str:
    """Apply the family's irreversible text normalization to ``text``.

    Performs NFC normalization plus the family's quote folding (v3 folds curly
    quotes to ASCII; v4.7 and v4.8 keep them literal). Lone surrogates are
    folded to U+FFFD.

    Raises:
        TypeError: If ``text`` or ``version`` is not a ``str``.
        NotImplementedError: If ``version`` does not map to a supported family.
    """
    ...

def marked_stream(text: str, version: str = "3.0") -> str:
    """Return the marked stream fed to the tiler, in public notation.

    Lone surrogates in ``text`` are folded to U+FFFD.

    Raises:
        TypeError: If ``text`` or ``version`` is not a ``str``.
        NotImplementedError: If ``version`` does not map to a supported family.
    """
    ...
