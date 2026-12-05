# Tools

Developer scripts for generating embedded/golden data and checking parity against upstream ctok 1.4.0.

- `ctok_fixtures.py`: Locates or downloads upstream ctok 1.4.0 fixture corpora with SHA-256 verification.
- `ctok_fuzz.py`: Deterministic synthetic text generator targeting ctok 1.4.0 corner cases.
- `fuzz_parity.py`: Checks counting parity between `ctok_rs` and upstream `ctok` on fuzzed or all-codepoint inputs.
- `gen_unicode_tables.py`: Freezes host Python/unicodedata/regex facts from ctok 1.4.0 into `data/unicode_tables.bin`.
- `gen_golden_stream.py`: Regenerates `tests/data/ctok_stream_golden.jsonl` from upstream ctok 1.4.0.
- `gen_golden_tile.py`: Regenerates `tests/data/ctok_tile_golden.jsonl` from upstream ctok 1.4.0.
- `gen_golden_vocab.py`: Regenerates `tests/data/ctok_vocab_golden.json` from upstream ctok 1.4.0.
