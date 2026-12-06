<h1 align="center">ctok-rs</h1>

<p align="center">Offline Claude tokenizer and token counter for Python and Rust: no Anthropic API key, exact same counts as ctok, about 40-100x faster.</p>

<p align="center">
  <a href="https://github.com/StevenTran0410/ctok-rs/actions/workflows/ci.yml"><img src="https://github.com/StevenTran0410/ctok-rs/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
  <a href="https://pypi.org/project/ctok-rs/"><img src="https://img.shields.io/pypi/v/ctok-rs?label=pypi&cacheSeconds=3600" alt="PyPI"></a>
  <a href="https://pypi.org/project/ctok-rs/"><img src="https://img.shields.io/pypi/pyversions/ctok-rs?label=python&cacheSeconds=3600" alt="Python"></a>
  <a href="https://github.com/StevenTran0410/ctok-rs/blob/main/LICENSE"><img src="https://img.shields.io/badge/License-MIT-blue.svg" alt="License: MIT"></a>
  <a href="https://deepwiki.com/StevenTran0410/ctok-rs"><img src="https://img.shields.io/badge/Ask-DeepWiki-4f46e5" alt="Ask DeepWiki"></a>
  <a href="https://context7.com/steventran0410/ctok-rs"><img src="https://img.shields.io/badge/Context7-docs-0f766e" alt="Context7 docs"></a>
</p>

<p align="center">
  <a href="#install">Install</a> &middot;
  <a href="#quick-start">Quick start</a> &middot;
  <a href="#performance">Performance</a> &middot;
  <a href="#accuracy">Accuracy</a> &middot;
  <a href="#how-it-works">How it works</a> &middot;
  <a href="#faq">FAQ</a> &middot;
  <a href="#documentation">Docs</a>
</p>

> **Unofficial Rust port of [sanderland/ctok](https://github.com/sanderland/ctok) by Sander Land. Not affiliated with, endorsed by, or supported by the ctok author or Anthropic.**
>
> Guarantee: for every input string, `ctok_rs.token_count(text, v) == ctok.token_count(text, v)` for `ctok` 1.4.0.

`ctok-rs` is an offline Claude token counter and tokenizer for Python and Rust: you give it text and a Claude version, and it returns the token count without calling the Anthropic API, needing an API key, or touching the network. It is a Rust port of [ctok](https://github.com/sanderland/ctok) and returns exactly the same counts as `ctok` 1.4.0 for every input. It supports the three counting families `ctok` defines: `v3` (Claude 3 through Opus 4.6), `v4.7` (Opus 4.7), and `v4.8` (Opus 4.8, Sonnet 5, and Fable 5); see [Supported versions](#supported-versions).

## Why

- **Exact**: reconstructs Claude token counts offline with no API calls or network access, guaranteed to match `ctok` 1.4.0 on every input string.
- **Fast**: compiles the counting pipeline to Rust for about 40-100x higher throughput on a single thread (versus roughly 0.3-0.4 M characters per second in pure Python `ctok`), eliminating the need for process worker pools.
- **Light**: zero runtime dependencies, embedded vocabularies, frozen Unicode tables (no host `regex` or `unicodedata` dependency), and 12.7x faster cold start (29 ms vs. 362 ms).

Only counting is ported; `tokenize()`, `pieces()`, `witness()`, and the `ctok` CLI are not part of `ctok-rs`.

## Install

Python (one `abi3` wheel per platform for Linux `manylinux`/`musllinux` `x86_64` + `aarch64`, Windows `x64`, and macOS `x86_64` + `arm64`; Python >= 3.10, zero runtime dependencies):

```bash
pip install ctok-rs
```

Building the Python package from source (requires a Rust toolchain):

```bash
pip install maturin
maturin develop --release
```

## Quick start

### Python

```python
import ctok_rs

ctok_rs.token_count("hello, world")  # 10 (default "3.0")
ctok_rs.token_count("hello, world", "4.7")  # 15
ctok_rs.token_count("hello, world", "4.8")  # 10

# Batch counting releases the GIL while counting in Rust
ctok_rs.token_counts(["", "hello, world"], "4.8")  # [6, 10]

# Inspection helpers matching ctok.normalize and ctok.marked_stream
ctok_rs.normalize("\u2018hello\u2019", "3.0")  # "'hello'"
ctok_rs.marked_stream("hello, world", "3.0")  # "⟨bow⟩hello⟨eow⟩,⟨eow⟩⟨bow⟩world⟨eow⟩"

# Non-str arguments raise TypeError; unknown versions raise NotImplementedError
```

Drop-in replacement for `ctok` counting imports:

```python
# Before: from ctok import token_count
from ctok_rs.compat import token_count

token_count("hello, world", "4.8")  # 10
```

`ctok_rs.compat` mirrors `ctok`'s signatures for `token_count`, `normalize`, and `marked_stream`. It also exposes `tokenize`, `pieces`, and `witness`, which delegate to upstream `ctok` if installed and raise `ImportError` (`not ported; install ctok==1.4.0`) otherwise.

### Use from Rust

Optional: add the crate as a git dependency in `Cargo.toml`.

```toml
ctok-rs = { git = "https://github.com/StevenTran0410/ctok-rs", tag = "v0.1.2" }
```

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

## Performance

Measured on AMD Ryzen 7 5700X 8-Core Processor (16 logical CPUs), 47.9 GiB RAM, Windows 11, Python 3.12.10, `ctok-rs` 0.1.2 (release build) against `ctok` 1.4.0, 2026-12-06; all counting is single-threaded. Every figure is the median of three full runs of `benchmarks/bench.py` (each run is best-of-5 for `ctok-rs`, best-of-2 for `ctok`). The machine was a normal desktop with unrelated background load (roughly 50% CPU in total during the runs), so absolute numbers vary by about 10-20% from run to run; the ratios between libraries are steadier.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/StevenTran0410/ctok-rs/main/docs/img/throughput-dark.svg">
  <img src="https://raw.githubusercontent.com/StevenTran0410/ctok-rs/main/docs/img/throughput-light.svg" alt="Horizontal bar chart of single-threaded throughput on version 3.0 across five corpora: ctok-rs counts 13.9 to 26.4 million characters per second, ctok 0.27 to 0.32 million. Other versions are in the table below." width="100%">
</picture>

<details>
<summary>Exact numbers</summary>

| Version | Dataset | Characters | ctok-rs (chars/s) | ctok (chars/s) | Speedup |
|---|---|---:|---:|---:|---:|
| 3.0 | UDHR | 5,041,903 | 21,255,798 | 269,877 | 78.8x |
| 3.0 | Rosetta Code | 1,328,822 | 20,006,564 | 265,165 | 75.4x |
| 3.0 | Rosetta Code held-out | 197,458 | 20,455,610 | 274,068 | 74.6x |
| 3.0 | MultiPL-E | 457,800 | 26,413,418 | 315,909 | 83.6x |
| 3.0 | synthetic text | 2,000,000 | 13,885,957 | 265,405 | 52.3x |
| 4.7 | UDHR | 5,041,903 | 20,737,000 | 333,672 | 62.1x |
| 4.7 | Rosetta Code | 1,328,822 | 24,110,469 | 343,798 | 70.1x |
| 4.7 | Rosetta Code held-out | 197,458 | 24,841,234 | 365,284 | 68.0x |
| 4.7 | MultiPL-E | 457,800 | 36,339,678 | 389,614 | 93.3x |
| 4.7 | synthetic text | 2,000,000 | 15,450,255 | 371,790 | 41.6x |
| 4.8 | UDHR | 5,041,903 | 22,592,977 | 342,847 | 65.9x |
| 4.8 | Rosetta Code | 1,328,822 | 23,323,878 | 331,575 | 70.3x |
| 4.8 | Rosetta Code held-out | 197,458 | 21,546,906 | 314,077 | 68.6x |
| 4.8 | MultiPL-E | 457,800 | 35,337,435 | 353,258 | 100.0x |
| 4.8 | synthetic text | 2,000,000 | 15,017,552 | 385,145 | 39.0x |

</details>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/StevenTran0410/ctok-rs/main/docs/img/speedup-dark.svg">
  <img src="https://raw.githubusercontent.com/StevenTran0410/ctok-rs/main/docs/img/speedup-light.svg" alt="Dot plot of ctok-rs speedup over ctok per corpus and version: 39.0x to 100.0x overall (52.3x to 83.6x on version 3.0, 41.6x to 93.3x on 4.7, 39.0x to 100.0x on 4.8)." width="100%">
</picture>

`ctok-rs` is 39x to 100x faster than `ctok` on every corpus and version (exact speedups are in the table under the throughput chart).

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/StevenTran0410/ctok-rs/main/docs/img/resources-dark.svg">
  <img src="https://raw.githubusercontent.com/StevenTran0410/ctok-rs/main/docs/img/resources-light.svg" alt="Two bar charts: cold start is 29 ms for ctok-rs vs 362 ms for ctok, and peak memory on the UDHR corpus is 59.9 MiB vs 95.5 MiB. Idle memory is equal at 29.4 vs 29.4 MiB." width="100%">
</picture>

<details>
<summary>Exact numbers</summary>

| | Cold start (import + first count, v3) | Idle RSS | Peak RSS on the UDHR corpus |
|---|---:|---:|---:|
| ctok-rs | 29 ms | 29.4 MiB | 59.9 MiB |
| ctok | 362 ms | 29.4 MiB | 95.5 MiB |

</details>

### Methodology

The synthetic text is 2,000,000 characters (deterministic mix of prose, code, JSON, numbers, URLs and several scripts); `ctok` counts a 500,000-character prefix of it because it is slow, so its figure is still characters per second. The upstream corpora are counted in full by both libraries. Throughput is single-threaded, best of N repetitions with warm vocabularies, and the table shows the median of three such runs; cold-start load latency and peak RSS memory are measured separately (median of the same three runs).

<details>
<summary>0.1.2 vs 0.1.1 (same machine, interleaved runs)</summary>

| | 0.1.1 | 0.1.2 |
|---|---:|---:|
| Native single-thread throughput, geomean over 5 corpora x 3 versions (7 rounds x 7 passes, median) | 14.2 M chars/s | 21.2 M chars/s (1.49x) |
| Throughput through Python `token_counts`, mean over the same 15 cells (2 passes x 7 runs, median) | 14.1 M chars/s | 21.3 M chars/s (1.50x) |
| 64-character `token_count` call, median | about 5 us | about 2.8 us |
| Peak working set, native, 2,000,000-character text | 81 MiB | 54 MiB |
| Peak working set, native, all five corpora | 95 MiB | 68 MiB |
| Python peak RSS on the UDHR corpus | 53.1 MiB | 53.0 MiB |
| Vocabulary load, v3 / v4.7 / v4.8 (native, median) | 26 / 5.7 / 5.7 ms | 22 / 5.2 / 5.3 ms |
| Wheel size | 684,511 bytes | 685,458 bytes |

</details>

Reproduce locally with `python benchmarks/bench.py`; the median of three runs is built with `python benchmarks/combine_runs.py run1.json run2.json run3.json --out ...`, and the combined results above are in [benchmarks/results/ryzen7-5700x-windows11-2026-12-06.json](https://github.com/StevenTran0410/ctok-rs/blob/main/benchmarks/results/ryzen7-5700x-windows11-2026-12-06.json). Charts are generated by `python benchmarks/plot.py` from the committed JSON (needs `matplotlib`).

## Accuracy

`ctok-rs` is verified on two axes: exact byte-for-byte parity with upstream `ctok` 1.4.0 across all shipped corpora, fuzz suites, and Unicode codepoints, and 100% exact-match reproduction of upstream's recorded `count_tokens` API values.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/StevenTran0410/ctok-rs/main/docs/img/accuracy-dark.svg">
  <img src="https://raw.githubusercontent.com/StevenTran0410/ctok-rs/main/docs/img/accuracy-light.svg" alt="Check-mark matrix: 0 mismatches against ctok 1.4.0 on v3, v4.7 and v4.8 across UDHR (501 texts), Rosetta Code (1,741), Rosetta Code held-out (250), MultiPL-E (22), fuzz (16,000) and every Unicode codepoint (3,344,384); plus exact matches with recorded count_tokens values on v3 and v4.7 for all four corpora (501/501, 1,741/1,741, 250/250, 22/22)." width="100%">
</picture>

<details>
<summary>Exact numbers: parity with upstream ctok 1.4.0</summary>

| Dataset | Texts | v3 mismatches | v4.7 mismatches | v4.8 mismatches |
|---|---:|---:|---:|---:|
| UDHR (501 languages) | 501 | 0 | 0 | 0 |
| Rosetta Code | 1,741 | 0 | 0 | 0 |
| Rosetta Code held-out | 250 | 0 | 0 | 0 |
| MultiPL-E (22 languages) | 22 | 0 | 0 | 0 |
| Fuzz (seeds 0-3, 4000 texts each) | 16,000 | 0 | 0 | 0 |
| Every codepoint: bare, in a word, after a space | 3,344,384 | 0 | 0 | 0 |

</details>

<details>
<summary>Exact numbers: recorded count_tokens API values</summary>

| Corpus | Documents | Recorded family | ctok matches recorded | ctok-rs matches recorded |
|---|---:|---|---:|---:|
| UDHR (501 languages) | 501 | v3 | 501 / 501 | 501 / 501 |
| UDHR (501 languages) | 501 | v4.7 | 501 / 501 | 501 / 501 |
| Rosetta Code | 1741 | v3 | 1741 / 1741 | 1741 / 1741 |
| Rosetta Code | 1741 | v4.7 | 1741 / 1741 | 1741 / 1741 |
| Rosetta Code held-out | 250 | v3 | 250 / 250 | 250 / 250 |
| Rosetta Code held-out | 250 | v4.7 | 250 / 250 | 250 / 250 |
| MultiPL-E (22 languages) | 22 | v3 | 22 / 22 | 22 / 22 |
| MultiPL-E (22 languages) | 22 | v4.7 | 22 / 22 | 22 / 22 |

</details>

Reproduce the parity checks locally with upstream `ctok==1.4.0` installed:

```bash
python tools/fuzz_parity.py --seeds 0-3 --n 20000
python tools/fuzz_parity.py --all-codepoints
pytest
```

Parity is pinned against `ctok` 1.4.0 running on Python 3.12 with `regex` 2026.5.9 and `unicodedata` 15.0.0 (`ctok_rs.UNICODE_PROVENANCE`). Because those Unicode tables are frozen at build time, results do not depend on the caller's Python or `regex` version. Accuracy relative to the live Claude API is identical to [upstream's measured accuracy](https://github.com/sanderland/ctok#measured-accuracy), neither better nor worse.

## Supported versions

| Requested version | Family | Model generation |
|---|---|---|
| `"3.0" <= version < "4.7"` | `v3` (default) | Claude 3 through Opus 4.6 |
| `"4.7" <= version < "4.8"` | `v4.7` | Opus 4.7 |
| `version >= "4.8"` | `v4.8` | Opus 4.8, Sonnet 5, and Fable 5 (`v4.7` vocabulary under a 6-token bow-less frame) |

Version routing rules match upstream `ctok`:
- `version` must be a `str` (`&str` in Rust); passing a `float` in Python raises `TypeError`.
- Dotted components are compared as integers, with missing trailing components treated as `0` (so `"5" == "5.0"` and `"4.10"` is after `"4.9"`).
- Versions below `"3.0"` or unparseable version strings raise `NotImplementedError` in Python and `Error::UnknownVersion` in Rust.

Versioning policy: `ctok-rs` X.Y.Z tracks upstream `ctok` 1.4.0 (`ctok_rs.UPSTREAM_CTOK_VERSION`); a new upstream release ships as a new `ctok-rs` minor version, while the patch number is for fixes of this port.

| `ctok-rs` | Upstream `ctok` |
|---|---|
| `0.1.x` | `1.4.0` |

## How it works

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/StevenTran0410/ctok-rs/main/docs/img/pipeline-dark.svg">
  <img src="https://raw.githubusercontent.com/StevenTran0410/ctok-rs/main/docs/img/pipeline-light.svg" alt="Pipeline diagram: text goes through normalization and marked-stream rewriting, a reverse trie over 48,813 (v3) or 15,283 (v4.7, v4.8) pieces, and minimum-cost tiling with frame overhead, and yields the token count." width="100%">
</picture>

Counting a single user message proceeds in three stages:

1. **Normalization stream**: Strips the reserved tool-call namespace tag after `<`, `</`, or `<//` before a non-bracket character (collapsing `<//` to `</`), and in `v3`/`v4.7` splits `Human:`/`Assistant:` after two or more newlines into turn markers. Ordinary text gets Unicode NFC, control and private-use stripping, space-like folding, curly-quote folding (`v3` only), run classification, case marking (`⟨shift⟩`, `⟨caps⟩`), word-boundary framing (`⟨bow⟩`, `⟨eow⟩`), and a seam rewrite.
2. **Reverse trie**: Indexes the family vocabulary of 48,813 pieces (`v3`) or 15,283 pieces (`v4.7` and `v4.8`) in a reverse character trie for fast suffix-to-start transitions during dynamic programming.
3. **Minimum-cost tiling**: Finds the minimum-cost tiling over the marked stream (breaking equal-cost ties in favor of the longest first tile while preserving right-to-left three-digit grouping on ASCII digit runs), prices uncovered characters by UTF-8 byte length, and adds the trailing-newline frame tail plus fixed per-message frame overhead (`v3`: 7, `v4.7`: 11, `v4.8`: 6).

Differences from upstream's implementation:
- Unicode facts and NFC data are frozen into [data/unicode_tables.bin](https://github.com/StevenTran0410/ctok-rs/blob/main/data/unicode_tables.bin) by [tools/gen_unicode_tables.py](https://github.com/StevenTran0410/ctok-rs/blob/main/tools/gen_unicode_tables.py), so `regex` and `unicodedata` are not needed at run time.
- Vocabularies are embedded in the binary and verified against pinned SHA-256 digests (`PIECES_V3_SHA256`, `PIECES_V4_7_SHA256`) at load time, failing loudly on any mismatch.
- `token_counts` releases the Python GIL while Rust processes the batch.

## Limitations

- **Counts only**: `tokenize()`, `pieces()`, `witness()`, and the CLI are not ported.
- **Upstream approximations apply**: `ctok-rs` reproduces `ctok` 1.4.0, including its documented omissions (see [upstream's README](https://github.com/sanderland/ctok#supported-families), such as Opus 5 trailing-whitespace behavior and later model offsets).
- **Frozen Unicode tables**: Unicode properties are frozen at Python 3.12 / Unicode 15.0.0 + `regex` 2026.5.9; codepoints assigned in newer Unicode versions follow that snapshot, whereas running upstream on a different Python/`regex` version may differ on newly assigned characters.
- **Unofficial reconstruction**: not Anthropic's tokenizer; counts for Claude models newer than upstream's tables follow upstream's families.
- **Input types**: accepts text only (`str` in Python, with lone surrogates folded to `U+FFFD` as in `ctok`; `&str` in Rust); version strings use ASCII-digit dotted components.

## FAQ

**Can I count Claude tokens without an API key?** Yes. `ctok_rs.token_count(text, "4.8")` runs locally and never contacts any server. See [Count Claude tokens offline in Python](https://github.com/StevenTran0410/ctok-rs/blob/main/docs/count-claude-tokens-offline.md).

**Is it exact?** It is exact relative to `ctok` 1.4.0 (zero mismatches on every parity check). Relative to the real Claude tokenizer it is as accurate as upstream `ctok` and no more; see [Accuracy](https://github.com/StevenTran0410/ctok-rs/blob/main/docs/accuracy.md).

**Is it official?** No. It is an unofficial port of `ctok` and is not affiliated with Anthropic or the `ctok` author.

**How is it different from `ctok`?** Same counts, implemented in Rust, counting only. See [ctok vs ctok-rs](https://github.com/StevenTran0410/ctok-rs/blob/main/docs/ctok-vs-ctok-rs.md).

More answers are in the [full FAQ](https://github.com/StevenTran0410/ctok-rs/blob/main/docs/faq.md).

## Documentation

- [Count Claude tokens offline in Python](https://github.com/StevenTran0410/ctok-rs/blob/main/docs/count-claude-tokens-offline.md)
- [How accurate is offline Claude token counting?](https://github.com/StevenTran0410/ctok-rs/blob/main/docs/accuracy.md)
- [ctok vs ctok-rs](https://github.com/StevenTran0410/ctok-rs/blob/main/docs/ctok-vs-ctok-rs.md)
- [FAQ](https://github.com/StevenTran0410/ctok-rs/blob/main/docs/faq.md)
- [llms.txt](https://github.com/StevenTran0410/ctok-rs/blob/main/llms.txt) (machine-readable project summary)

## Contributing

See [CONTRIBUTING.md](https://github.com/StevenTran0410/ctok-rs/blob/main/CONTRIBUTING.md) for guidelines. Every change must preserve exact parity with upstream `ctok` 1.4.0 (zero mismatches across all corpus, fuzz, and codepoint checks). Run the full suite locally with:

```bash
pytest
python tools/fuzz_parity.py --seeds 0-3 --n 20000
```

## Credits and license

> `ctok-rs` is a Rust port of [sanderland/ctok](https://github.com/sanderland/ctok) by Sander Land, based on the research documented in [On the biology of Claude's tokenizer](https://tokencontributions.substack.com/p/on-the-biology-of-claudes-tokenizer). The embedded vocabularies and counting logic are upstream's work, ported under the MIT license.

Licensed under the MIT License: Copyright (c) 2026 Sander Land and Copyright (c) 2026 StevenTran0410. See [LICENSE](https://github.com/StevenTran0410/ctok-rs/blob/main/LICENSE) and [LICENSE.upstream](https://github.com/StevenTran0410/ctok-rs/blob/main/LICENSE.upstream).

The test corpora (UDHR, Rosetta Code, MultiPL-E) are downloaded from upstream's repository for tests and benchmarks and are not redistributed here; each remains under its own license.

Claude and Anthropic are trademarks of Anthropic, PBC and are used only to describe compatibility.
