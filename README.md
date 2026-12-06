<h1 align="center">ctok-rs</h1>

<p align="center">Offline Claude tokenizer and token counter for Python and Rust: no Anthropic API key, exact same counts as ctok, about 45-140x faster.</p>

<p align="center">
  <a href="https://github.com/StevenTran0410/ctok-rs/actions/workflows/ci.yml"><img src="https://github.com/StevenTran0410/ctok-rs/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
  <a href="https://pypi.org/project/ctok-rs/"><img src="https://img.shields.io/pypi/v/ctok-rs?label=pypi&cacheSeconds=3600" alt="PyPI"></a>
  <a href="https://pypi.org/project/ctok-rs/"><img src="https://img.shields.io/pypi/pyversions/ctok-rs?label=python&cacheSeconds=3600" alt="Python"></a>
  <a href="https://crates.io/crates/ctok-rs"><img src="https://img.shields.io/crates/v/ctok-rs?label=crates.io&cacheSeconds=3600" alt="crates.io"></a>
  <a href="https://docs.rs/ctok-rs"><img src="https://img.shields.io/docsrs/ctok-rs?label=docs.rs&cacheSeconds=3600" alt="docs.rs"></a>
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
- **Fast**: compiles the counting pipeline to Rust for about 45-140x higher throughput on a single thread (versus roughly 0.4-0.5 M characters per second in pure Python `ctok`), and `token_counts(..., threads=0)` spreads a batch over every core, eliminating the need for process worker pools.
- **Light**: zero runtime dependencies, embedded vocabularies, frozen Unicode tables (no host `regex` or `unicodedata` dependency), and 13.9x faster cold start (23 ms vs. 320 ms).

Only counting is ported; `tokenize()`, `pieces()`, `witness()`, and the `ctok` CLI are not part of `ctok-rs`.

## Install

Python (one `abi3` wheel per platform for Linux `manylinux`/`musllinux` `x86_64` + `aarch64`, Windows `x64`, and macOS `x86_64` + `arm64`; Python >= 3.10, zero runtime dependencies; plus `cp314t` wheels for the free-threaded build of Python 3.14 on Linux `manylinux`, Windows and macOS):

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

# Large batch on every core (threads=1 is the default; counts do not depend on it)
ctok_rs.token_counts(documents, "4.8", threads=0)

# Heap bytes held by a loaded vocabulary
ctok_rs.memory_bytes("4.8")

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

Optional: add the crate from [crates.io](https://crates.io/crates/ctok-rs) (`cargo add ctok-rs`), or in `Cargo.toml`:

```toml
ctok-rs = "0.1.3"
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

Measured on AMD Ryzen 7 5700X 8-Core Processor (16 logical CPUs), 47.9 GiB RAM, Windows 11, Python 3.12.10, `ctok-rs` 0.1.3 and 0.1.2 (release builds) against `ctok` 1.4.0, 2026-12-06. Counting is single-threaded unless a column says otherwise. Every figure is the median of three full runs of `benchmarks/bench.py` (each run is best-of-5 for `ctok-rs`, best-of-2 for `ctok`); 0.1.3, 0.1.2 and `ctok` were measured in the same session, with the runs of 0.1.3 and 0.1.2 interleaved. The machine was a normal desktop with unrelated background load, so absolute numbers move from run to run (the min-max spread of every cell is in the results files); the ratios are steadier. Method and the full tables, including the prose, code and web corpora, are in [BENCHMARKS.md](https://github.com/StevenTran0410/ctok-rs/blob/main/BENCHMARKS.md).

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/StevenTran0410/ctok-rs/main/docs/img/throughput-dark.svg?v=0.1.3">
  <img src="https://raw.githubusercontent.com/StevenTran0410/ctok-rs/main/docs/img/throughput-light.svg?v=0.1.3" alt="Horizontal bar chart of single-threaded throughput on version 3.0 across five corpora: ctok-rs 0.1.3 counts 22.9 to 59.3 million characters per second, ctok-rs 0.1.2 17.1 to 33.2, ctok 0.38 to 0.43 million. Other versions are in the table below." width="100%">
</picture>

<details>
<summary>Exact numbers</summary>

| Version | Dataset | Characters | ctok-rs 0.1.3 (chars/s) | ctok-rs 0.1.2 (chars/s) | ctok (chars/s) | 0.1.3 vs ctok | 0.1.3 vs 0.1.2 |
|---|---|---:|---:|---:|---:|---:|---:|
| 3.0 | UDHR | 5,041,903 | 27,204,767 | 23,147,448 | 384,200 | 70.8x | 1.18x |
| 3.0 | Rosetta Code | 1,328,822 | 33,853,440 | 23,466,848 | 378,486 | 89.4x | 1.44x |
| 3.0 | Rosetta Code held-out | 197,458 | 36,507,479 | 23,816,232 | 377,669 | 96.7x | 1.53x |
| 3.0 | MultiPL-E | 457,800 | 59,283,624 | 33,212,420 | 426,308 | 139.1x | 1.78x |
| 3.0 | synthetic text | 2,000,000 | 22,944,200 | 17,094,543 | 407,498 | 56.3x | 1.34x |
| 4.7 | UDHR | 5,041,903 | 28,900,515 | 26,639,314 | 490,359 | 58.9x | 1.08x |
| 4.7 | Rosetta Code | 1,328,822 | 37,646,029 | 27,482,141 | 426,008 | 88.4x | 1.37x |
| 4.7 | Rosetta Code held-out | 197,458 | 38,436,892 | 26,757,639 | 421,702 | 91.1x | 1.44x |
| 4.7 | MultiPL-E | 457,800 | 59,892,460 | 39,181,452 | 495,428 | 120.9x | 1.53x |
| 4.7 | synthetic text | 2,000,000 | 22,746,607 | 18,751,840 | 486,060 | 46.8x | 1.21x |
| 4.8 | UDHR | 5,041,903 | 29,453,465 | 26,831,135 | 452,475 | 65.1x | 1.10x |
| 4.8 | Rosetta Code | 1,328,822 | 38,237,831 | 28,586,469 | 431,408 | 88.6x | 1.34x |
| 4.8 | Rosetta Code held-out | 197,458 | 38,398,024 | 28,707,384 | 451,756 | 85.0x | 1.34x |
| 4.8 | MultiPL-E | 457,800 | 61,174,584 | 40,580,789 | 466,026 | 131.3x | 1.51x |
| 4.8 | synthetic text | 2,000,000 | 22,384,886 | 18,988,682 | 459,818 | 48.7x | 1.18x |

</details>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/StevenTran0410/ctok-rs/main/docs/img/speedup-dark.svg?v=0.1.3">
  <img src="https://raw.githubusercontent.com/StevenTran0410/ctok-rs/main/docs/img/speedup-light.svg?v=0.1.3" alt="Three panels (v3.0, v4.7, v4.8) with one dumbbell per corpus from ctok-rs 0.1.2 (hollow) to 0.1.3 (solid), speedup over ctok: 47x to 139x overall for 0.1.3 (56x to 139x on version 3.0, 47x to 121x on 4.7, 49x to 131x on 4.8)." width="100%">
</picture>

`ctok-rs` 0.1.3 is 47x to 139x faster than `ctok` on every corpus and version (exact speedups are in the table under the throughput chart), and 1.35x faster than 0.1.2 in the same measurement (geometric mean over those 15 cells).

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/StevenTran0410/ctok-rs/main/docs/img/resources-dark.svg?v=0.1.3">
  <img src="https://raw.githubusercontent.com/StevenTran0410/ctok-rs/main/docs/img/resources-light.svg?v=0.1.3" alt="Two bar charts: cold start is 23 ms for ctok-rs 0.1.3, 23 ms for 0.1.2 and 320 ms for ctok, and peak memory on the UDHR corpus is 60.8 MiB, 60.6 MiB and 96.3 MiB. Idle memory is equal at 30.3 vs 30.3 MiB." width="100%">
</picture>

<details>
<summary>Exact numbers</summary>

| | Cold start (import + first count, v3) | Idle RSS | RSS after loading the vocabulary | Peak RSS on the UDHR corpus |
|---|---:|---:|---:|---:|
| ctok-rs 0.1.3 | 23 ms | 30.3 MiB | 38.2 MiB | 60.8 MiB |
| ctok-rs 0.1.2 | 23 ms | 30.2 MiB | 38.2 MiB | 60.6 MiB |
| ctok 1.4.0 | 320 ms | 30.3 MiB | 80.7 MiB | 96.3 MiB |

</details>

### Latency per call

One `token_count` call on a synthetic text of the given length (version 3.0, Python, including the call overhead); p50 / p99 over 20,000, 5,000 and 1,000 calls for `ctok-rs` (2,000, 300 and 100 for `ctok`), in microseconds.

| | 64 characters | 1,000 characters | 10,000 characters |
|---|---:|---:|---:|
| ctok-rs 0.1.3 | 1.4 / 3.5 | 13.8 / 29.2 | 392.2 / 645.8 |
| ctok-rs 0.1.2 | 2.1 / 3.6 | 23.4 / 49.1 | 560.1 / 967.6 |
| ctok 1.4.0 | 169.5 / 351.4 | 2,674.3 / 5,114.9 | 26,832.6 / 40,903.7 |

### Several threads

`token_counts(texts, version, threads=N)` (default `threads=1`; `0` uses every core) hands out chunks of the batch to worker threads. On version 3.0, 8 threads count a batch 3.3x to 5.9x faster than 1 thread (million characters per second, Python, median of three runs):

| Dataset | 1 thread | 2 threads | 4 threads | 8 threads | 8 vs 1 |
|---|---:|---:|---:|---:|---:|
| UDHR | 25.4 | 46.4 | 74.9 | 135.5 | 5.3x |
| Rosetta Code | 29.0 | 52.6 | 96.4 | 170.1 | 5.9x |
| Rosetta Code held-out | 35.5 | 57.1 | 90.9 | 118.1 | 3.3x |
| MultiPL-E | 54.1 | 90.6 | 142.2 | 197.9 | 3.7x |
| synthetic text | 21.4 | 21.8 | 22.7 | 21.7 | 1.0x |
| prose (Gutenberg) | 31.0 | 52.6 | 103.6 | 174.8 | 5.6x |
| source code | 43.5 | 68.8 | 136.9 | 236.7 | 5.4x |
| web (HTML, CSS, JS) | 54.6 | 101.6 | 173.1 | 252.3 | 4.6x |

A batch of one text (the synthetic corpus) does not speed up, because one text is never split. Batches under 64 KiB of UTF-8 stay on the calling thread. The counts are identical for every `threads` value.

### Methodology

The synthetic text is 2,000,000 characters (deterministic mix of prose, code, JSON, numbers, URLs and several scripts); `ctok` counts a 500,000-character prefix of it because it is slow, so its figure is still characters per second. The upstream corpora are counted in full by both libraries. Throughput is single-threaded, best of N repetitions with warm vocabularies, and the table shows the median of three such runs; cold start, memory and latency are measured separately (median of the same three runs). `ctok-rs` 0.1.2 is the wheel from PyPI, 0.1.3 is built from this repository.

<details>
<summary>0.1.3 vs 0.1.2 (same machine, same session, interleaved runs)</summary>

| | 0.1.2 | 0.1.3 |
|---|---:|---:|
| Native single-thread throughput, geomean over 5 datasets x 3 versions (7 runs, median) | 26.7 M chars/s | 36.3 M chars/s (1.36x) |
| Native single-thread throughput, geomean over 8 datasets x 3 versions | 28.2 M chars/s | 40.8 M chars/s (1.44x) |
| Python `token_counts` throughput, geomean over 8 datasets x 3 versions (3 runs, median) | 27.6 M chars/s | 39.5 M chars/s (1.43x) |
| 64-character `token_count` call, p50 / p99 | 2.1 / 3.6 us | 1.4 / 3.5 us |
| 1,000-character `token_count` call, p50 / p99 | 23.4 / 49.1 us | 13.8 / 29.2 us |
| 10,000-character `token_count` call, p50 / p99 | 560.1 / 967.6 us | 392.2 / 645.8 us |
| Python peak RSS on the UDHR corpus | 60.6 MiB | 60.8 MiB |
| RSS after loading the vocabulary | 38.2 MiB | 38.2 MiB |
| Cold start (import + first count) | 23 ms | 23 ms |
| Wheel size (Windows x64, abi3) | 686,688 bytes | 719,046 bytes |
| Wheel size (Windows x64, free-threaded cp314t) | not published | 714,196 bytes |
| `memory_bytes()` (heap held by the vocabulary: v3 / v4.7 / v4.8) | not available | 2,295,856 / 722,992 / 722,992 bytes |

</details>

Reproduce locally with `python benchmarks/bench.py`; the median of three runs is built with `python benchmarks/combine_runs.py run1.json run2.json run3.json --out ...`, and the combined results above are in [benchmarks/results/ryzen7-5700x-windows11-2026-12-06-v0.1.3.json](https://github.com/StevenTran0410/ctok-rs/blob/main/benchmarks/results/ryzen7-5700x-windows11-2026-12-06-v0.1.3.json) (0.1.2 baseline: [ryzen7-5700x-windows11-2026-12-06-baseline-v0.1.2.json](https://github.com/StevenTran0410/ctok-rs/blob/main/benchmarks/results/ryzen7-5700x-windows11-2026-12-06-baseline-v0.1.2.json)). Charts are generated by `python benchmarks/plot.py --baseline <previous results>` from the committed JSON (needs `matplotlib`).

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

Parity is pinned against `ctok` 1.4.0 running on Python 3.12 with `regex` 2026.5.9 and `unicodedata` 15.0.0 (`ctok_rs.UNICODE_PROVENANCE`). Because those Unicode tables are frozen at build time, results do not depend on the caller's Python or `regex` version. Upstream `ctok` itself reads the running Python's Unicode data, so `ctok` on Python 3.14 (newer `unicodedata`) can differ from `ctok` on 3.12 on rare inputs; `ctok-rs` keeps the 3.12 tables on every Python, including the free-threaded 3.14t build. Accuracy relative to the live Claude API is identical to [upstream's measured accuracy](https://github.com/sanderland/ctok#measured-accuracy), neither better nor worse.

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
- `token_counts` releases the Python GIL while Rust processes the batch, and `threads=N` counts it on several threads; the tiling cuts the marked stream wherever no vocabulary piece can span two neighbouring characters and caches the cost of the short segments, which gives the same counts faster (see [DEVELOPMENT.md](https://github.com/StevenTran0410/ctok-rs/blob/main/DEVELOPMENT.md)).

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
- [Benchmarks: method and full tables](https://github.com/StevenTran0410/ctok-rs/blob/main/BENCHMARKS.md)
- [Development notes: how it is fast, how a release is made](https://github.com/StevenTran0410/ctok-rs/blob/main/DEVELOPMENT.md)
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
