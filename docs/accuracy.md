# How accurate is offline Claude token counting?

`ctok-rs` is an unofficial offline Claude token counter (not affiliated with Anthropic or the `ctok` author) that matches upstream [`ctok`](https://github.com/sanderland/ctok) 1.4.0 with zero mismatches across all tested corpora, fuzz suites, and Unicode codepoints. Because `ctok-rs` reproduces `ctok` 1.4.0 exactly, its accuracy against Anthropic's live Claude tokenizer is identical to upstream `ctok`: exact on nearly every document in upstream's recorded `count_tokens` datasets with zero under-counts recorded, though not guaranteed for arbitrary inputs or unmodeled newer model behavior. Use offline counts as fast local estimates, and call Anthropic's official `count_tokens` API endpoint whenever you need authoritative counts.

## ctok-rs vs. ctok: exact parity

[`ctok-rs`](https://github.com/StevenTran0410/ctok-rs) guarantees that `ctok_rs.token_count(text, v) == ctok.token_count(text, v)` for `ctok` 1.4.0 (`ctok_rs.UPSTREAM_CTOK_VERSION == "1.4.0"`), as well as matching `normalize` and `marked_stream`.

Parity is pinned against `ctok` 1.4.0 running on Python 3.12 with `regex` 2026.5.9 and `unicodedata` 15.0.0 (`ctok_rs.UNICODE_PROVENANCE`). Unicode facts and NFC tables are frozen at build time into `data/unicode_tables.bin`, and the embedded vocabularies (`data/pieces_v3.json` and `data/pieces_v4_7.json`) are checked against pinned SHA-256 digests (`PIECES_V3_SHA256`, `PIECES_V4_7_SHA256`) at load time, failing with an error on any mismatch.

### Parity with upstream ctok 1.4.0

From the [README Accuracy section](../README.md#accuracy):

| Dataset | Texts | v3 mismatches | v4.7 mismatches | v4.8 mismatches |
|---|---:|---:|---:|---:|
| UDHR (501 languages) | 501 | 0 | 0 | 0 |
| Rosetta Code | 1,741 | 0 | 0 | 0 |
| Rosetta Code held-out | 250 | 0 | 0 | 0 |
| MultiPL-E (22 languages) | 22 | 0 | 0 | 0 |
| Fuzz (seeds 0-3, 4000 texts each) | 16,000 | 0 | 0 | 0 |
| Every codepoint: bare, in a word, after a space | 3,344,384 | 0 | 0 | 0 |

### Recorded `count_tokens` API values

From the [README Accuracy section](../README.md#accuracy), comparing both implementations against upstream's recorded `count_tokens` values:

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

### How to reproduce parity checks

To run the parity checks locally against upstream `ctok`, install Python >= 3.12 with `ctok==1.4.0`, `regex==2026.5.9`, and `pytest>=8`, build the extension (`maturin develop --release`), and run:

```bash
pytest
python tools/fuzz_parity.py --seeds 0-3 --n 20000
python tools/fuzz_parity.py --all-codepoints
```

What each check runs:

- **`pytest`** (configured to run `tests/python`):
  - `tests/python/test_api.py` and `tests/python/test_compat.py` verify the `ctok_rs` and `ctok_rs.compat` APIs (delegation checks in `test_compat.py` skip if `ctok==1.4.0` is not installed).
  - `tests/python/test_parity_corpora.py` downloads and SHA-256-verifies the four `v1.4.0` upstream fixture corpora (`udhr`, `rosetta`, `rosetta_holdout`, `multipl_e`) into `~/.cache/ctok-rs/fixtures-v1.4.0` (or reads them from `CTOK_FIXTURES_DIR`), checks `ctok_rs.token_counts` against `ctok.token_count` across `"3.0"`, `"4.7"`, and `"4.8"`, and checks both against the recorded `count_tokens` values for `"3.0"` (`v3`) and `"4.7"` (`v4.7`). Parity tests skip cleanly when `ctok==1.4.0` or the fixtures are unavailable.
  - `tests/python/test_parity_fuzz.py` runs `tools/ctok_fuzz.py` for seeds `0`, `1`, and `2` (`1,500` texts per seed) across `"3.0"`, `"4.7"`, and `"4.8"`, plus `3,000` mixed-Unicode texts (`seed=1234`) covering controls, private-use characters, noncharacters, combining marks, regional indicators, astral codepoints, turn markers (`\n\nHuman:`, `\n\nAssistant:`), `antml:` namespace forms, and apostrophe contractions.
  - `tests/python/test_unicode_edges.py` sweeps all BMP scalars (`0x0000..0xD800` and `0xE000..0x10000`), all lone surrogates (`0xD800..0xE000`), and stride-17 astral codepoints (`0x10000..0x110000`) in three frames (bare, `"a" + ch + "b"`, `" " + ch`) on `"3.0"` and `"4.7"`, plus `400` targeted NFC test strings (`seed=5678`) checking `normalize`.
- **`tools/fuzz_parity.py`**: compares `ctok_rs.token_counts` against `ctok.token_count` on `"3.0"`, `"4.7"`, and `"4.8"`, exiting with status `1` if any mismatch occurs:
  - `--seeds 0-3 --n 20000` runs deterministic synthetic texts from `tools/ctok_fuzz.py` for seeds `0` through `3` at `20,000` texts per seed (`80,000` texts total; the README parity table uses `--seeds 0-3 --n 4000`).
  - `--all-codepoints` sweeps all `0x110000` (`1,114,112`) codepoints bare, in `"a" + c + "b"`, and in `" " + c` (plus an extra `chr(cp)` entry for lone surrogates `0xD800..0xE000`), totaling `3,344,384` texts.
- **`cargo test`**: runs the Rust unit and golden tests (`tests/api.rs` and `tests/data/`) without requiring Python or upstream `ctok`.

## ctok vs. the real Claude tokenizer

Accuracy relative to Anthropic's live Claude tokenizer is determined by upstream `ctok`, not by `ctok-rs` (see upstream's [Measured accuracy](https://github.com/sanderland/ctok#measured-accuracy) section). In upstream `ctok`'s README, Sander Land reports the following comparison between `ctok` and recorded `count_tokens` responses:

| corpus | role | v3 exact | v4.7 exact |
|---|---|---:|---:|
| Goldfish, 350 languages and 962,054 rows | mining | 962,053 | 962,054 |
| MultiPL-E, 22 programming languages | held out | 22 | 22 |
| Rosetta Code, 1,741 documents | mining | 1,741 | 1,741 |
| Rosetta Code, separate 250 documents | held out | 250 | 250 |
| UDHR, 501 languages | mining (in-sample since 2026-08-12) | 501 | 501 |

Upstream `ctok`'s README states the following caveats for those measurements:

- **v4.8+ omitted from the table**: v4.8+ is omitted because the table gates physical vocabularies; it reuses `v4.7`'s vocabulary (under a six-token frame).
- **No under-counts in stored sets**: the stored measurement sets contain no under-counts (`0` of `2,276,929` `v3` texts and `0` of `2,328,425` `v4.7` texts).
- **Not a guarantee for arbitrary input**: matching the stored sets does not guarantee the result for arbitrary input.
- **Mining vs. held-out corpora**: Goldfish, the main Rosetta Code sample, and UDHR informed piece selection (`mining`); MultiPL-E and the separate 250-document Rosetta Code sample did not (`held out`).
- **Unmodeled v4.8+ model behavior**: as documented in upstream `ctok`'s [Supported families](https://github.com/sanderland/ctok#supported-families) section, Opus 5 alone makes trailing ASCII whitespace free (which `ctok` intentionally does not model), and Opus 5.5 counts two tokens more than Opus 5 (an offset not yet modeled in `ctok`).

Because `ctok-rs` reproduces `ctok` 1.4.0, these same measurements, caveats, and omissions apply to `ctok-rs`.

## Practical guidance: estimates vs. the official API

Use `ctok-rs` (or `ctok`) as an offline estimate when you want fast, local token counts without network calls—for example, pre-flight size checks, document chunking, or filtering large batches of single-user-message strings:

```python
import ctok_rs

count = ctok_rs.token_count("hello, world", "4.8")  # 10
batch = ctok_rs.token_counts(["", "hello, world"], "4.8")  # [6, 10]
```

Call Anthropic's official `count_tokens` API endpoint instead when:

- **Authoritative counts are required**: the official Anthropic API `count_tokens` endpoint is the authority for Claude token counts (such as billing-sensitive checks or strict context-limit enforcement).
- **Inputs go beyond a single user message**: `ctok-rs` only counts a single user message (`str` in Python, `&str` in Rust).
- **Exact behavior on newer models matters**: `ctok` 1.4.0 (and therefore `ctok-rs`) does not model Opus 5's free trailing ASCII whitespace or Opus 5.5's two-token offset over Opus 5.

## See also

- [Count Claude tokens offline](count-claude-tokens-offline.md)
- [ctok vs. ctok-rs](ctok-vs-ctok-rs.md)
- [FAQ](faq.md)
- [ctok-rs repository](https://github.com/StevenTran0410/ctok-rs)
- [Upstream ctok repository](https://github.com/sanderland/ctok)
