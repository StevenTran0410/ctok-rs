# ctok vs. ctok-rs: what is the difference?

[`ctok-rs`](https://github.com/StevenTran0410/ctok-rs) is an unofficial Rust port (with Python bindings) of Sander Land's pure-Python [`ctok`](https://github.com/sanderland/ctok) 1.4.0, and neither project is affiliated with Anthropic. Both libraries return identical `token_count`, `normalize`, and `marked_stream` results for every input string, but `ctok-rs` compiles the counting pipeline to Rust—making it tens of times faster than `ctok` in pure Python (see [README Performance](../README.md#performance)) with zero runtime dependencies—while omitting `ctok`'s inspection and CLI features.

## Side-by-side differences

| Aspect | `ctok` (upstream 1.4.0) | `ctok-rs` |
|---|---|---|
| Language | Pure Python | Rust core with PyO3/maturin Python bindings |
| Install (Python) | On PyPI (`pip install ctok` or `uvx ctok`) | On PyPI (`pip install ctok-rs`); `abi3` wheels for Linux `manylinux`/`musllinux` `x86_64` + `aarch64`, Windows `x64`, and macOS `x86_64` + `arm64`; Python >= 3.10; zero runtime dependencies |
| Rust crate | Not available | `ctok-rs` crate (`ctok_rs`), installed as a git dependency in `Cargo.toml` (`ctok-rs = { git = "https://github.com/StevenTran0410/ctok-rs", tag = "v0.1.3" }`) |
| API surface | Counting (`token_count`, `normalize`, `marked_stream`), inspection (`tokenize`, `pieces`, `witness`), and the `ctok` CLI | Counting only: `token_count`, `token_counts`, `normalize`, `marked_stream` in Python; `token_count`, `token_counts`, `counter`, `TokenCounter`, `Family`, `unicode_provenance` in Rust (`tokenize`, `pieces`, `witness`, and the CLI are not ported) |
| `compat` module | Direct `ctok` module | `ctok_rs.compat` mirrors `ctok`'s signatures for `token_count`, `normalize`, and `marked_stream` (running them in Rust), and exposes `tokenize`, `pieces`, and `witness` by lazily delegating to upstream `ctok` if installed (raising `ImportError` otherwise) |
| Unicode tables | Uses host Python's `regex` and `unicodedata` at runtime | Uses frozen Unicode and NFC tables (`data/unicode_tables.bin`) built from Python 3.12, `unicodedata` 15.0.0, and `regex` 2026.5.9 (`UNICODE_PROVENANCE`); no host `regex` or `unicodedata` dependency |
| Vocabularies | JSON vocabulary files shipped with the Python package (and attached to GitHub releases) | Embedded verbatim in the binary and verified against pinned SHA-256 digests (`PIECES_V3_SHA256`, `PIECES_V4_7_SHA256`) at load time |
| Batch counting and GIL | `token_count(text, version)` per string in pure Python | `token_counts(texts, version)` processes batches in Rust while releasing the Python GIL (`token_count`, `normalize`, and `marked_stream` also release the GIL during Rust work) |
| Speed | Pure Python baseline | Tens of times faster than `ctok` in pure Python (see [README Performance](../README.md#performance)) |
| Memory (idle and peak RSS) | Compared in [README Performance](../README.md#performance) | Compared in [README Performance](../README.md#performance) |
| Cold start | Compared in [README Performance](../README.md#performance) | Compared in [README Performance](../README.md#performance) |
| Worker pool | Upstream `ctok` README does not document a worker pool | Single-threaded Rust throughput removes the need for process worker pools (see [README](../README.md#why)) |

## When to use which

Choose **`ctok`** when you need:

- The `ctok` CLI for one-off terminal checks (`uvx ctok "hello, world"`).
- `tokenize()`, `pieces()`, or `witness()` to inspect a minimum-cost tiling or vocabulary witness records.
- Upstream's pure-Python reference package directly, or behavior tied to your host Python's `unicodedata` and `regex` versions.

Choose **`ctok-rs`** when you need:

- High-throughput offline counting in Python without running process worker pools (tens of times faster than `ctok` in pure Python; see [README Performance](../README.md#performance)).
- Zero Python runtime dependencies and deterministic results across Python and `regex` versions via frozen Unicode tables.
- Batch counting (`token_counts`) that releases the Python GIL while Rust counts the batch.
- A Rust library (`Send + Sync` `TokenCounter`, or process-wide cached `token_count` / `token_counts` helpers).
- A drop-in counting import replacement via `ctok_rs.compat`:

```python
import ctok_rs
from ctok_rs.compat import token_count

ctok_rs.token_count("hello, world")  # 10 (default "3.0")
ctok_rs.token_counts(["", "hello, world"], "4.8")  # [6, 10]
token_count("hello, world", "4.7")  # 15
```

Or in Rust (with `ctok-rs = { git = "https://github.com/StevenTran0410/ctok-rs", tag = "v0.1.3" }` in `Cargo.toml`):

```rust
use ctok_rs::{token_count, Family, TokenCounter};

fn main() -> Result<(), ctok_rs::Error> {
    assert_eq!(token_count("hello, world", "4.7")?, 15);

    let counter = TokenCounter::new(Family::V4_8)?;
    assert_eq!(counter.count("hello, world"), 10);
    assert_eq!(counter.count_batch(&["", "hello, world"]), vec![6, 10]);
    Ok(())
}
```

## What stays identical

- **Exact counting parity**: `ctok_rs.token_count(text, v) == ctok.token_count(text, v)` on every input string against `ctok` 1.4.0, along with `normalize` and `marked_stream` (see [accuracy.md](accuracy.md)).
- **Version routing and error behavior**: `"3.0" <= version < "4.7"` maps to `v3` (default), `"4.7" <= version < "4.8"` maps to `v4.7`, and `version >= "4.8"` maps to `v4.8`. Version strings are compared component-by-component as integers (`"4.10"` sorts after `"4.9"`, `"5" == "5.0"`). Non-`str` versions raise `TypeError` in Python; versions below `"3.0"` or unparseable strings raise `NotImplementedError` in Python (`Error::UnknownVersion` in Rust).
- **Vocabularies and frame overheads**: both use the same `48,813` `v3` pieces and `15,283` `v4.7` pieces (reused by `v4.8`), and the same per-message frame overhead (`v3`: 7, `v4.7`: 11, `v4.8`: 6).
- **Normalization, stream rewriting, and tiling rules**: both perform NFC normalization, family-specific quote folding (`v3` only), `antml:` namespace stripping, `Human:`/`Assistant:` turn-marker rewriting in `v3`/`v4.7` after two or more newlines, lone-surrogate folding to `U+FFFD`, and minimum-cost tiling with UTF-8 byte fallback.
- **Accuracy vs. Anthropic's Claude tokenizer**: `ctok-rs` has the exact same measured accuracy and documented omissions (such as Opus 5 trailing-whitespace behavior and Opus 5.5's two-token offset) as upstream `ctok` 1.4.0.

## Upstream attribution and license

`ctok-rs` ([https://github.com/StevenTran0410/ctok-rs](https://github.com/StevenTran0410/ctok-rs)) is an unofficial Rust port of [`sanderland/ctok`](https://github.com/sanderland/ctok) by Sander Land, based on the research in [On the biology of Claude's tokenizer](https://tokencontributions.substack.com/p/on-the-biology-of-claudes-tokenizer). It is not affiliated with, endorsed by, or supported by the `ctok` author or Anthropic.

Both `ctok` and `ctok-rs` are distributed under the MIT License:

- Upstream `ctok`: MIT License, Copyright (c) 2026 Sander Land ([LICENSE.upstream](../LICENSE.upstream)).
- `ctok-rs`: MIT License, Copyright (c) 2026 Sander Land and Copyright (c) 2026 StevenTran0410 ([LICENSE](../LICENSE)).

## See also

- [Count Claude tokens offline](count-claude-tokens-offline.md)
- [How accurate is offline Claude token counting?](accuracy.md)
- [FAQ](faq.md)
