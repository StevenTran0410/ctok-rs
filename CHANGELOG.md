# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.1.3] - 2026-12-06

### Added

- The Rust crate is published on [crates.io](https://crates.io/crates/ctok-rs) (`cargo add ctok-rs`); before, it was a git dependency only.
- `token_counts(texts, version, threads=N)` (Python) and `TokenCounter::count_batch_threads` / `token_counts_threads` (Rust) count a batch on several threads: `1` (the default) is the calling thread, `0` uses every core, and batches under 64 KiB stay serial. Counts do not depend on `threads`. On version 3.0, 8 threads are 3.3x to 5.9x faster than 1 thread on the multi-text corpora; a batch of one text does not speed up.
- `memory_bytes(version)` (Python) and `TokenCounter::memory_bytes` / `memory_bytes` (Rust): heap bytes held by a loaded vocabulary.
- Free-threaded Python 3.14t: the module declares `gil_used = false`, `cp314t` wheels are built for Linux `manylinux`, Windows and macOS, and a test checks that counting on Python threads uses more than 1.3 CPU seconds per wall second. pyo3 is bumped from 0.23 to 0.29.
- Release safety: a gate job (tag equals the `Cargo.toml` version, `cargo test`, `pytest`) runs before any wheel is built; manual release runs have a `dry_run` input (default on) that skips publishing; every built wheel and the sdist is installed into a fresh environment and run through the test suite; a manual `bench.yml` workflow runs the benchmark on one pinned CPU of a GitHub runner and writes the machine to the job summary. These workflow changes were checked with actionlint but not run on GitHub before the release.
- `BENCHMARKS.md` (method and full tables), `DEVELOPMENT.md` (how it is fast, how a release is made), three bundled benchmark corpora (prose, code, web; sources and licences in `benchmarks/corpora/NOTICE.md`), latency p50/p99 per call, RSS after loading the vocabulary, CPU seconds per million characters and a thread-scaling table in `benchmarks/bench.py`.

### Changed

- Faster counting, identical counts (0 mismatches against ctok 1.4.0 on the corpora, the fuzz suites and every Unicode codepoint, serial and threaded): the marked stream is cut wherever no vocabulary piece can span two neighbouring characters, the cost of every segment of up to 12 characters is cached per thread (4,096 entries), and the segments are tiled with the same DP as before. Single-threaded native throughput is 1.44x that of 0.1.2 (geometric mean over 8 corpora x 3 versions, 1.10x to 1.81x per cell); Python `token_counts` is 1.43x; a 64-character `token_count` call has a p50 of 1.4 us instead of 2.1 us.
- No peak-memory regression: Python peak RSS on the UDHR corpus is 60.8 MiB against 60.6 MiB for 0.1.2 (the cache is 164 KB per counting thread). The abi3 wheel grows from 686,688 to 719,046 bytes.
- README charts show `ctok`, `ctok-rs` 0.1.2 and `ctok-rs` 0.1.3 side by side; chart URLs carry a `?v=0.1.3` cache-buster.

### Dropped after measuring

- An ASCII byte path that skips widening the text to `Vec<char>` (that step is 2.5% to 3.7% of the counting time) and a 128-entry ASCII table for the trie root (+0.6% geometric mean, inside the noise) were not kept.
## [0.1.2] - 2026-12-06

### Changed

- Faster counting, identical counts (0 mismatches against ctok 1.4.0 on the corpora, the fuzz suites and every Unicode codepoint): about 1.5x single-threaded native throughput versus 0.1.1 (geomean over 5 corpora x 3 versions; 1.3x to 1.9x per cell), and a 64-character call is about 2x faster through Python.
- Scratch buffers are reused per thread, capped at 65,536 elements so a very large text does not stay pinned in memory; the single-character vocabulary set is a bitmap, byte-floor membership uses packed integer keys, text normalization is a single pass, and the trie is one flat open-addressing table whose slots pack key, child id and terminal flag into a `u64`.
- Per-character Unicode facts are carried as one `u16` instead of a 16-byte struct (lowercase mappings are looked up only for cased words); ASCII-only text takes an 8-byte-chunk fast path through normalization and the NFC check.
- Peak memory while counting a 2,000,000-character text drops from 81 MiB to 54 MiB (native); Python peak RSS on the UDHR corpus is unchanged.
- Texts of 2^32 characters or more are rejected with a panic instead of being counted (the DP indices are `u32`).

## [0.1.1] - 2026-12-06

### Changed

- README: charts for throughput, speedup, start-up and memory, and accuracy; exact numbers kept in collapsible tables.
- PyPI only: the crates.io badge, install line and release job are removed.
 change to the counting code: counts are identical to 0.1.0.

## [0.1.0] - 2026-12-06

### Added

- Initial release of `ctok-rs` (Rust crate `ctok-rs` / `ctok_rs` and Python distribution `ctok-rs`).
- Exact port of upstream `ctok` 1.4.0 counting path covering tokenizer families `v3`, `v4.7`, and `v4.8`.
- Embedded upstream vocabularies (`data/pieces_v3.json`, `data/pieces_v4_7.json`) verified at load time via SHA-256 pins.
- Frozen Unicode tables (`data/unicode_tables.bin`) generated from Python 3.12.10, `unicodedata` 15.0.0, and `regex` 2026.5.9.
- PyO3 Python bindings (`abi3`, Python >= 3.10) exposing `token_count`, `token_counts` (batch, GIL-releasing), `normalize`, `marked_stream`, `__version__`, `UPSTREAM_CTOK_VERSION`, and `UNICODE_PROVENANCE`.
- `ctok_rs.compat` drop-in module accelerating `token_count`, `normalize`, and `marked_stream` while lazily delegating `tokenize`, `pieces`, and `witness` to upstream `ctok` when installed.
- Parity test suite and benchmarks against upstream `ctok`.
- CI and trusted-publishing release workflows.

[Unreleased]: https://github.com/StevenTran0410/ctok-rs/compare/v0.1.0...HEAD
[0.1.0]: https://github.com/StevenTran0410/ctok-rs/releases/tag/v0.1.0
