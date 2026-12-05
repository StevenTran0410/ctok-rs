# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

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
