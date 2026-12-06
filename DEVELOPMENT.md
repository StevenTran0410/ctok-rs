# Development notes

How `ctok-rs` counts tokens, why it is fast, and how a release is made. The contribution rules (tests, lint, 0 mismatches against upstream `ctok` 1.4.0) are in [CONTRIBUTING.md](CONTRIBUTING.md); the method behind every benchmark number is in [BENCHMARKS.md](BENCHMARKS.md).

## The counting path

For a text, `TokenCounter::count` does three things:

1. **Prepare** (`src/prepare.rs`): reserved-string recognition, NFC, control and private-use stripping, space-like characters folded to a space, optional quote folding. Pure ASCII text goes through an 8-byte-chunk fast path.
2. **Stream** (`src/stream.rs`): the normalized text is rewritten into the marked stream that upstream tiles: word-begin and word-end markers, case marks, byte escapes, turn markers. Per-character Unicode facts come from tables frozen into the crate (`data/unicode_tables.bin`), one `u16` per character.
3. **Tile** (`src/tile.rs`): the minimum number of vocabulary pieces that cover the stream, plus the frame overhead. A character that is no piece costs its byte-floor cost.

## Why it is fast

- **One flat trie.** The vocabulary pieces are inserted backwards into a single open-addressing table of `u64` slots (parent, character, child id and terminal flag packed together), so a lookup is one hash and usually one cache line. The tiling is a right-to-left dynamic programme that walks the trie from every end position and stops at the first miss.
- **Cut and cache.** Most neighbouring character pairs never occur inside any piece (`Trie::pair_spans`). Between such a pair no piece can reach across, so the minimum cost of the stream is exactly the sum over the segments between them. Segments are short and repeat constantly, so the cost of every segment of up to 12 characters sits in a small per-thread direct-mapped cache (4,096 entries of 40 bytes), keyed by the model and the characters. A miss runs the same DP on the segment; a longer segment runs the DP as before. The result is identical by construction and is tested against the whole-stream DP (unit tests, golden streams, corpora and fuzz parity).
- **No allocation in the hot loop.** Scratch buffers live per thread and are capped at 65,536 elements, so a huge text does not stay pinned in memory; short segments use arrays on the stack.
- **Parallel batches.** `count_batch_threads` and Python `token_counts(..., threads=N)` hand out chunks of about 16 KiB through an atomic cursor, biggest chunk first, on `std::thread::scope` threads, and put the counts back in order. Batches under 64 KiB stay on the calling thread. A single text is never split, because the DP runs right to left over the whole stream.
- **Embedded data.** The vocabularies and Unicode tables are `include_bytes!`'d; the vocabulary is checked against a pinned SHA-256 when it loads, so a corrupted vocabulary is an error, never a wrong count.

## What did not pay off

Measured and dropped, so they are not tried again without a new idea:

- An ASCII byte path that skips widening the text to `Vec<char>`: that widening is only 2.5% to 3.7% of the counting time, and the stream builder needs `char`s anyway.
- A 128-entry ASCII table for the trie root: +0.6% (geometric mean over 21 cells), inside the run-to-run noise.

## Releasing

1. Update the version in `Cargo.toml`, `CHANGELOG.md` and the `v0.x.y` tag in the docs.
2. Run the checks from CONTRIBUTING.md and the parity tools: `python tools/parity_report.py` and `python tools/fuzz_parity.py --all-codepoints`.
3. Run the release workflow by hand (Actions, Release, Run workflow) with `dry_run` ticked: it builds every wheel and the sdist, installs each into a fresh environment on its own platform and runs the test suite there, and publishes nothing.
4. Tag `vX.Y.Z` and push the tag. The gate job checks that the tag equals the version in `Cargo.toml` and that the tests pass; only then are the wheels built, tested and published.
5. Publish the Rust crate from the tagged commit: `cargo publish` (check first with `cargo publish --dry-run`).

`bench.yml` (manual) runs the benchmark three times on one pinned CPU of a GitHub runner and writes the machine and the results to the job summary; those numbers show trends, not the figures in the README, which come from a dedicated machine.
