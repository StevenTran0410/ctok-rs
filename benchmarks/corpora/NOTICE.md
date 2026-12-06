# Benchmark corpora

Three gzip-compressed text corpora used by `benchmarks/bench.py` next to the upstream ctok corpora. They are benchmark inputs only: they are not part of the `ctok-rs` package or wheels. Each is UTF-8 with LF newlines. `bench.py` splits them into documents of about 4,000 characters at line boundaries.

| File | Characters | SHA-256 of the decompressed text |
|---|---:|---|
| `prose.txt.gz` | 3,355,785 | `7cf7024e7bfc1856b458686e327ef185b47d30c60b914d6024f20b3c7bd214c1` |
| `code.txt.gz` | 2,273,172 | `50a16dbe23527bb7690c4588fbdd0680dbbecc6feaf009fba8690493c5def4c2` |
| `web.txt.gz` | 1,125,733 | `ca0c84791e6e910b63faad5b60bf4be8a41f740398e6dffe7a14b07f26113165` |

## prose

Four Project Gutenberg eBooks (public domain in the USA), header and licence footer removed, joined by blank lines: #1342 Pride and Prejudice, #2701 Moby Dick, #345 Dracula, #1661 The Adventures of Sherlock Holmes (`https://www.gutenberg.org/cache/epub/<number>/pg<number>.txt`).

## code

118 source files concatenated in path order, separated by blank lines (43 Python, 58 Rust, 1 JavaScript, 14 Go, 1 C, 1 C header). Copyright stays with the authors; each file is used under its project's licence:

| Project (commit) | Licence | Files |
|---|---|---|
| pallets/flask (49943b5) | BSD-3-Clause | `src/flask/**/*.py` |
| psf/requests (76dfda3) | Apache-2.0 | `src/requests/**/*.py` |
| serde-rs/serde (5be4690) | MIT OR Apache-2.0 | `*.rs` outside tests, benches and examples |
| lodash/lodash (2b5e6f7) | MIT | `lodash.js` |
| spf13/cobra (adbc881) | Apache-2.0 | root `*.go` without `*_test.go` |
| DaveGamble/cJSON (6d9f244) | MIT | `cJSON.c`, `cJSON.h` |

The full licence texts are in each project's repository (`https://github.com/<owner>/<repo>`).

## web

`dist/css/bootstrap.css`, `dist/js/bootstrap.bundle.js` and the 16 pages of `js/tests/visual/*.html` from twbs/bootstrap (commit 36e9d48), MIT licence (Copyright The Bootstrap Authors).
