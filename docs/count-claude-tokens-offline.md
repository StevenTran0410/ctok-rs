# How to count Claude tokens offline

You can count Claude tokens offline in Python or Rust with [`ctok-rs`](https://github.com/StevenTran0410/ctok-rs), an unofficial Rust port of [sanderland/ctok](https://github.com/sanderland/ctok) `1.4.0`. It embeds the reconstructed vocabularies and frozen Unicode tables directly in the library, so it needs no API key, API calls, or network access. `ctok-rs` is not affiliated with, endorsed by, or supported by Anthropic or the `ctok` author.

## Install in Python

Install prebuilt wheels from PyPI (Python >= 3.10, zero runtime dependencies):

```bash
pip install ctok-rs
```

Prebuilt `abi3` wheels are published for Linux (`manylinux` and `musllinux`, `x86_64` and `aarch64`), Windows (`x64`), and macOS (`x86_64` and `arm64`), plus `cp314t` wheels for the free-threaded build of Python 3.14 (Linux `manylinux`, Windows and macOS). The module declares itself GIL-free, so importing it keeps the GIL off on a free-threaded interpreter. To build from source instead (requires a Rust toolchain):

```bash
pip install maturin
maturin develop --release
```

## Count a single string with `token_count`

`token_count(text, version="3.0")` returns the reconstructed token count of a single user message string:

```python
import ctok_rs

ctok_rs.token_count("hello, world")         # 10 (default "3.0")
ctok_rs.token_count("hello, world", "4.7")  # 15
ctok_rs.token_count("hello, world", "4.8")  # 10
```

Pass `version` as a `str` to select the tokenizer family:

| Requested `version` | Family | Model generation |
|---|---|---|
| `"3.0" <= version < "4.7"` | `v3` (default) | Claude 3 through Opus 4.6 |
| `"4.7" <= version < "4.8"` | `v4.7` | Opus 4.7 |
| `version >= "4.8"` | `v4.8` | Opus 4.8, Sonnet 5, and Fable 5 (`v4.7` vocabulary under a 6-token `⟨bow⟩`-less frame) |

Dotted components in `version` are compared as integers, with missing trailing components treated as `0` (for example, `"5"` equals `"5.0"`, and `"4.10"` sorts after `"4.9"`).

## Count a batch with `token_counts`

`token_counts(texts, version="3.0")` accepts any iterable of `str` (such as a list or generator), returns a `list[int]` in the same order, and releases the Python GIL while Rust counts the batch:

```python
import ctok_rs

ctok_rs.token_counts(["", "hello, world"], "4.8")  # [6, 10]
```

### Count a large batch on several cores

`token_counts(texts, version="3.0", threads=1)` counts on the calling thread by default. Pass `threads=0` to use every core, or a number to cap the worker threads; the counts do not depend on `threads`:

```python
import ctok_rs

counts = ctok_rs.token_counts(documents, "4.8", threads=0)
```

Batches under 64 KiB of UTF-8 always stay on the calling thread, a single text is never split, and a negative or non-`int` `threads` raises `ValueError` or `TypeError`. In Rust the same is `TokenCounter::count_batch_threads(&texts, threads)` and `token_counts_threads(&texts, version, threads)`; `count_batch` stays serial.

### Memory of a loaded vocabulary

`ctok_rs.memory_bytes(version="3.0")` returns the heap bytes the loaded vocabulary holds (trie, character sets and caches; the embedded pieces and the shared Unicode tables are not included). It loads the vocabulary if needed.

## Drop-in compatibility import (`ctok_rs.compat`)

If your code already imports from upstream `ctok`, replace the import with `ctok_rs.compat`:

```python
# Before: from ctok import token_count
from ctok_rs.compat import token_count

token_count("hello, world", "4.8")  # 10
```

`ctok_rs.compat` mirrors `ctok`'s signatures for `token_count`, `normalize`, and `marked_stream`, running those through `ctok_rs`. It also exposes `tokenize`, `pieces`, and `witness`, which delegate to upstream `ctok` if `ctok==1.4.0` is installed and raise `ImportError` otherwise.

## Error handling

- **Non-`str` inputs or version (`TypeError`)**: Passing a non-`str` `text`, any non-`str` element inside `texts` for `token_counts`, or a non-`str` `version` (such as the float `4.7` or int `5`) raises `TypeError`. Requiring a string avoids Python interpreting `4.10` as the float `4.1`.
- **Unsupported or unparseable version (`NotImplementedError` in Python, `Error::UnknownVersion` in Rust)**: Passing a version below `"3.0"` (such as `"2.9"`) or an unparseable version string (such as `"abc"` or `""`) raises `NotImplementedError` in Python and returns `Error::UnknownVersion` in Rust.
- **Lone surrogates**: Lone UTF-16 surrogate codepoints in Python `str` inputs are folded to `U+FFFD` (`\ufffd`), matching upstream `ctok`.

```python
import ctok_rs

try:
    ctok_rs.token_count("hello", 4.7)  # type: ignore[arg-type]
except TypeError as exc:
    print(exc)

try:
    ctok_rs.token_count("hello", "2.9")
except NotImplementedError as exc:
    print(exc)
```

## Use from Rust

Add `ctok-rs` as a git dependency in `Cargo.toml`:

```toml
[dependencies]
ctok-rs = { git = "https://github.com/StevenTran0410/ctok-rs", tag = "v0.1.3" }
```

Use `token_count` for one-shot calls backed by a process-wide vocabulary cache, or construct a `TokenCounter` (`Send + Sync`) directly:

```rust
use ctok_rs::{token_count, Family, TokenCounter};

fn main() -> Result<(), ctok_rs::Error> {
    // One-shot helper backed by a process-wide vocabulary cache
    assert_eq!(token_count("hello, world", "4.7")?, 15);

    // Or hold a counter directly (Send + Sync)
    let counter = TokenCounter::new(Family::V4_8)?;
    assert_eq!(counter.count("hello, world"), 10);
    assert_eq!(counter.count_batch(&["", "hello, world"]), vec![6, 10]);
    Ok(())
}
```

`token_counts(&texts, version)` is also available for batch counting against the process-wide cache, and `memory_bytes(version)` reports the heap held by a loaded vocabulary.

## What the count includes

Per [upstream `ctok`](https://github.com/sanderland/ctok), each count models one user message: it normalizes the text, finds a minimum-cost tiling over the family's vocabulary plus UTF-8 byte fallback, prices any normalized trailing-newline run against the message frame, and adds the fixed per-message frame overhead (`v3`: 7 tokens, `v4.7`: 11 tokens, `v4.8`: 6 tokens). Because of the frame, even an empty string `""` has a non-zero count (`ctok-rs` returns `8` for `"3.0"`, `12` for `"4.7"` and `6` for `"4.8"`; the trailing-newline frame tail is counted on top of the fixed overhead).

## Limitations

- **Unofficial reconstruction**: `ctok-rs` is not affiliated with Anthropic or the `ctok` author. It reproduces `ctok` `1.4.0` exactly, not Anthropic's internal implementation.
- **Counts only**: `tokenize()`, `pieces()`, `witness()`, and the `ctok` CLI are not ported in `ctok-rs` (`ctok_rs.compat` only delegates those three functions if upstream `ctok` is installed).
- **Upstream omissions apply**: Per the [upstream README](https://github.com/sanderland/ctok#supported-families), Opus 5 alone makes trailing ASCII whitespace free (which `ctok` intentionally does not model), and Opus 5.5 counts two tokens more than Opus 5 (an offset not yet modeled in `ctok`). Models newer than upstream's tables follow upstream's families.
- **No guarantees on arbitrary input**: Upstream's stored measurement sets contain zero under-counts (0 of 2,276,929 `v3` texts and 0 of 2,328,425 `v4.7` texts), but exactness is not guaranteed for every arbitrary input.
- **Frozen Unicode tables**: Unicode properties and NFC data are frozen from Python 3.12, `unicodedata` 15.0.0, and `regex` 2026.5.9 (`ctok_rs.UNICODE_PROVENANCE`), so codepoints assigned in newer Unicode versions follow that snapshot.
- **Single-message text input**: Accepts `str` in Python (`&str` in Rust) representing a single user message.

For throughput comparisons against pure Python `ctok`, `ctok-rs` is tens of times faster than `ctok` in pure Python (see [README Performance](../README.md#performance)). See also [accuracy.md](accuracy.md), [ctok-vs-ctok-rs.md](ctok-vs-ctok-rs.md), and [faq.md](faq.md).
