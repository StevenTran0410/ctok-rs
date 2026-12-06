# Frequently asked questions about ctok-rs

`ctok-rs` is an unofficial Rust port of [sanderland/ctok](https://github.com/sanderland/ctok) `1.4.0` that reconstructs Claude token counts offline in Python and Rust. It matches `ctok.token_count` across all supported versions with zero runtime dependencies and no network calls.

## Does Anthropic publish a Claude tokenizer offline?

Per the [upstream `ctok` README](https://github.com/sanderland/ctok), `ctok` exists because Claude does not expose token boundaries. `ctok` and `ctok-rs` are unofficial reconstructions of Claude token counts built from measured vocabularies, normalization rules, and minimum-cost tiling; `ctok-rs` is not affiliated with Anthropic or the `ctok` author. For authoritative counts, use Anthropic's own `count_tokens` API, the source of the recorded values the `ctok` accuracy tables are measured against.

## Can I count tokens without an API key?

Yes. `ctok-rs` embeds the `v3` and `v4.7`/`v4.8` vocabulary data (`pieces_v3.json` and `pieces_v4_7.json`) and frozen Unicode tables directly in the compiled binary, so `token_count` and `token_counts` run completely offline with no API key or network access. See [count-claude-tokens-offline.md](count-claude-tokens-offline.md) for usage examples.

## Which Claude models and versions are supported?

Version routing matches upstream `ctok` `1.4.0`:

| Requested `version` | Family | Model generation |
|---|---|---|
| `"3.0" <= version < "4.7"` | `v3` (default) | Claude 3 through Opus 4.6 |
| `"4.7" <= version < "4.8"` | `v4.7` | Opus 4.7 |
| `version >= "4.8"` | `v4.8` | Opus 4.8, Sonnet 5, and Fable 5 (`v4.7` vocabulary under a 6-token `⟨bow⟩`-less frame) |

`version` must be a string with integer dotted components (`"5"` equals `"5.0"`, `"4.10"` sorts after `"4.9"`). Passing a non-string `version` raises `TypeError` in Python; versions below `"3.0"` or unparseable strings raise `NotImplementedError` in Python and `Error::UnknownVersion` in Rust. Upstream notes that Opus 5 trailing ASCII whitespace behavior and the Opus 5.5 +2 token offset are not modeled in `ctok` `1.4.0`.

## How exact is it?

`ctok-rs` is verified on two axes:

- **Parity with `ctok` `1.4.0`**: 0 mismatches across UDHR (501 texts), Rosetta Code (1,741), Rosetta Code held-out (250), MultiPL-E (22), fuzz suites (16,000 texts across seeds 0-3), and every Unicode codepoint tested bare, in a word, and after a space (3,344,384 inputs) on `v3`, `v4.7`, and `v4.8`.
- **Recorded `count_tokens` API values**: `ctok-rs` and `ctok` `1.4.0` both reproduce the recorded values (`501/501` UDHR, `1,741/1,741` Rosetta Code, `250/250` Rosetta Code held-out, and `22/22` MultiPL-E on `v3` and `v4.7`). Upstream's README also reports `962,053/962,054` exact matches on Goldfish (`v3`) and `962,054/962,054` (`v4.7`), with 0 under-counts across 2,276,929 `v3` texts and 2,328,425 `v4.7` texts, while noting that arbitrary inputs are not guaranteed.

See [accuracy.md](accuracy.md) for details.

## Is it official?

No. `ctok-rs` is an unofficial Rust port of [sanderland/ctok](https://github.com/sanderland/ctok) by Sander Land. It is not affiliated with, endorsed by, or supported by Anthropic or the `ctok` author.

## Is it Rust or Python?

Both. The core counter is written in Rust (`ctok-rs` crate) and packaged as a CPython extension module (`ctok_rs` on PyPI) via PyO3 with `abi3` wheels for Python >= 3.10 and zero runtime Python dependencies. In Rust projects, you can add `ctok-rs` as a git dependency in `Cargo.toml` (`ctok-rs = { git = "https://github.com/StevenTran0410/ctok-rs", tag = "v0.1.3" }`).

## Does it send data anywhere?

No. Neither the Rust library (`src/`) nor the Python wrapper (`python/ctok_rs/`) contains any network, HTTP, or socket code. All vocabularies and Unicode tables are compiled into the binary and verified by SHA-256 on load. (Only the standalone test/benchmark fixture loader in `tools/ctok_fixtures.py` fetches upstream corpora from GitHub if you run the optional parity/benchmark suites without `CTOK_FIXTURES_DIR` set.)

## How fast is it compared to `ctok`?

`ctok-rs` is tens of times faster than `ctok` in pure Python (see [README Performance](../README.md#performance)) on a single thread, eliminating the need for process worker pools, and `token_counts` releases the Python GIL while Rust processes batches (`threads=0` counts a batch on every core). See [ctok-vs-ctok-rs.md](ctok-vs-ctok-rs.md) for a fuller comparison.

## Does it support `tokenize()` or `pieces()`?

Not natively. `ctok-rs` only ports counting (`token_count`, `token_counts`) and the text inspection helpers `normalize` and `marked_stream`; `tokenize()`, `pieces()`, `witness()`, and the `ctok` CLI are not ported. If you use `from ctok_rs.compat import tokenize, pieces, witness`, those three functions delegate to upstream `ctok` when `ctok==1.4.0` is installed and raise `ImportError` otherwise. Per the upstream README, Claude does not expose token boundaries, so `ctok.tokenize()` returns one valid minimum-cost tiling rather than a claim about Anthropic's exact segmentation.

## What are the license and attribution terms?

`ctok-rs` is licensed under the MIT License (`Copyright (c) 2026 Sander Land` and `Copyright (c) 2026 StevenTran0410`). It ports the embedded vocabularies and counting logic from [sanderland/ctok](https://github.com/sanderland/ctok), which is based on [On the biology of Claude's tokenizer](https://tokencontributions.substack.com/p/on-the-biology-of-claudes-tokenizer). Test corpora (UDHR, Rosetta Code, MultiPL-E) are not redistributed in the repository and remain under their own licenses. Claude and Anthropic are trademarks of Anthropic, PBC.

## How do I run the parity tests?

Running parity tests against upstream `ctok` requires Python 3.12 with `ctok==1.4.0` and `regex==2026.5.9` installed, plus `pytest` and a local build of `ctok-rs` (`maturin develop --release`):

```bash
cargo test
pytest
python tools/fuzz_parity.py --seeds 0-3 --n 20000
python tools/fuzz_parity.py --all-codepoints
```

`pytest` runs the pure API and `compat` tests in any Python >= 3.10 environment and skips upstream parity tests if `ctok==1.4.0` or the corpora fixtures are unavailable.

## Where do I report bugs?

Report bugs on the [ctok-rs GitHub Issues](https://github.com/StevenTran0410/ctok-rs/issues) page (`https://github.com/StevenTran0410/ctok-rs/issues`). Include the input text, `version` string, and `ctok_rs.__version__` (and `ctok` `1.4.0` output if reporting a parity mismatch). If the discrepancy is between `ctok`/`ctok-rs` and the live Claude API, check [sanderland/ctok](https://github.com/sanderland/ctok) as well, since `ctok-rs` strictly tracks `ctok` `1.4.0`.
