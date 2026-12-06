# Benchmarks

How the numbers in the [README](README.md#performance) are measured, and the full tables behind them. For how the counter is built, see [DEVELOPMENT.md](DEVELOPMENT.md).

## Method

- **Machine.** AMD Ryzen 7 5700X 8-Core Processor (8 cores, 16 logical CPUs), 47.9 GiB RAM, Windows 11, Python 3.12.10, release builds (`opt-level = 3`, fat LTO, one codegen unit). It was a normal desktop with other programs running, so single figures move by about 10-20% from run to run; ratios between libraries and versions are steadier. Every figure below is the median of the runs named in its section, and the spread is the min-max of those runs.
- **Libraries.** `ctok-rs` 0.1.3 built from this repository, `ctok-rs` 0.1.2 from PyPI, and upstream `ctok` 1.4.0 with `regex` 2026.5.9. All three ran in separate virtual environments, in the same session, interleaved (0.1.3, then 0.1.2, then the next round), with the same corpora and the same script (`benchmarks/bench.py`).
- **Native** figures (only in the 0.1.3 vs 0.1.2 table of the README and below) come from a small throwaway Rust program that calls `TokenCounter::count` over the same corpora: one warm-up pass, then the best of 5 passes; the table shows the median of 7 runs with the 0.1.2 and 0.1.3 builds alternating. The program is not part of the repository.
- **Throughput** is characters per second of `token_counts` (Python) on a warm vocabulary: the best of 5 passes inside a run for `ctok-rs`, the best of 2 for `ctok` (the first pass warms its caches); the table shows the median over 3 runs. It is single-threaded unless the column says otherwise. `ctok` counts a 500,000-character prefix of the synthetic text because it is slow; its figure is still characters per second.
- **Corpora.** The four upstream corpora (UDHR in 501 languages, Rosetta Code, Rosetta Code held-out, MultiPL-E), a deterministic synthetic multi-script text of 2,000,000 characters (one text), and three bundled corpora in `benchmarks/corpora/`: English prose (Project Gutenberg), source code in five languages, and web files (HTML, CSS, JavaScript). The bundled corpora are cut into documents of about 4,000 characters at line boundaries; their sources and licences are in `benchmarks/corpora/NOTICE.md`.
- **Memory.** Idle RSS is a fresh process that imported the package; "after load" is the same after counting `"hello, world"` once, which loads the vocabulary; peak RSS is a fresh process after counting the whole UDHR corpus (Windows peak working set). `memory_bytes` is the heap held by the loaded vocabulary as reported by `ctok_rs.memory_bytes()`.
- **Latency** is one `token_count` call on a text of 64, 1,000 or 10,000 characters of the synthetic mix: 20,000, 5,000 or 1,000 calls for `ctok-rs` (2,000, 300 or 100 for `ctok`), p50 and p99 per call, in microseconds, including the Python call overhead.
- **Cold start** is a fresh process: `import` plus the first `token_count` call.
- **Threads.** `token_counts(texts, version, threads=N)`; the CPU figure is process CPU seconds per million characters, so a value that stays flat while throughput rises means the extra threads add no overhead. A batch of one text (the synthetic corpus) cannot be split.
- **Correctness first.** Every run asserts that `ctok-rs` and `ctok` return the same count for every text of every corpus; the parity results are in the [README](README.md#accuracy).

Reproduce: `python benchmarks/bench.py --json run1.json` (three times), `python benchmarks/combine_runs.py run1.json run2.json run3.json --out combined.json`, `python benchmarks/plot.py --results combined.json --baseline <0.1.2 combined json>`. The combined files used here are in [benchmarks/results/](benchmarks/results/).

## Throughput, all 8 datasets (Python `token_counts`, single thread)
| Version | Dataset | Characters | ctok-rs 0.1.3 (chars/s) | ctok-rs 0.1.2 (chars/s) | ctok (chars/s) | 0.1.3 vs ctok | 0.1.3 vs 0.1.2 |
|---|---|---:|---:|---:|---:|---:|---:|
| 3.0 | UDHR | 5,041,903 | 27,204,767 | 23,147,448 | 384,200 | 70.8x | 1.18x |
| 3.0 | Rosetta Code | 1,328,822 | 33,853,440 | 23,466,848 | 378,486 | 89.4x | 1.44x |
| 3.0 | Rosetta Code held-out | 197,458 | 36,507,479 | 23,816,232 | 377,669 | 96.7x | 1.53x |
| 3.0 | MultiPL-E | 457,800 | 59,283,624 | 33,212,420 | 426,308 | 139.1x | 1.78x |
| 3.0 | synthetic text | 2,000,000 | 22,944,200 | 17,094,543 | 407,498 | 56.3x | 1.34x |
| 3.0 | prose (Gutenberg) | 3,355,785 | 34,350,241 | 20,304,975 | 343,294 | 100.1x | 1.69x |
| 3.0 | source code | 2,273,172 | 46,166,838 | 25,792,021 | 409,108 | 112.8x | 1.79x |
| 3.0 | web (HTML/CSS/JS) | 1,125,733 | 52,617,377 | 30,900,923 | 450,448 | 116.8x | 1.70x |
| 4.7 | UDHR | 5,041,903 | 28,900,515 | 26,639,314 | 490,359 | 58.9x | 1.08x |
| 4.7 | Rosetta Code | 1,328,822 | 37,646,029 | 27,482,141 | 426,008 | 88.4x | 1.37x |
| 4.7 | Rosetta Code held-out | 197,458 | 38,436,892 | 26,757,639 | 421,702 | 91.1x | 1.44x |
| 4.7 | MultiPL-E | 457,800 | 59,892,460 | 39,181,452 | 495,428 | 120.9x | 1.53x |
| 4.7 | synthetic text | 2,000,000 | 22,746,607 | 18,751,840 | 486,060 | 46.8x | 1.21x |
| 4.7 | prose (Gutenberg) | 3,355,785 | 38,620,761 | 26,214,736 | 421,903 | 91.5x | 1.47x |
| 4.7 | source code | 2,273,172 | 52,897,064 | 33,526,770 | 523,223 | 101.1x | 1.58x |
| 4.7 | web (HTML/CSS/JS) | 1,125,733 | 61,999,945 | 40,431,165 | 577,111 | 107.4x | 1.53x |
| 4.8 | UDHR | 5,041,903 | 29,453,465 | 26,831,135 | 452,475 | 65.1x | 1.10x |
| 4.8 | Rosetta Code | 1,328,822 | 38,237,831 | 28,586,469 | 431,408 | 88.6x | 1.34x |
| 4.8 | Rosetta Code held-out | 197,458 | 38,398,024 | 28,707,384 | 451,756 | 85.0x | 1.34x |
| 4.8 | MultiPL-E | 457,800 | 61,174,584 | 40,580,789 | 466,026 | 131.3x | 1.51x |
| 4.8 | synthetic text | 2,000,000 | 22,384,886 | 18,988,682 | 459,818 | 48.7x | 1.18x |
| 4.8 | prose (Gutenberg) | 3,355,785 | 38,649,407 | 24,798,957 | 409,600 | 94.4x | 1.56x |
| 4.8 | source code | 2,273,172 | 52,937,346 | 34,928,458 | 489,479 | 108.2x | 1.52x |
| 4.8 | web (HTML/CSS/JS) | 1,125,733 | 61,547,079 | 42,726,207 | 550,477 | 111.8x | 1.44x |

Speedup of 0.1.3 over ctok, 5 upstream datasets x 3 versions: 46.8x to 139.1x
Python batch 0.1.3 / 0.1.2 over all 24 cells: geomean 1.430, min 1.08, max 1.79

## Cold start and memory
| | Cold start (import + first count, v3) | Idle RSS | RSS after loading the vocabulary | Peak RSS on the UDHR corpus |
|---|---:|---:|---:|---:|
| ctok-rs 0.1.3 | 23 ms | 30.3 MiB | 38.2 MiB | 60.8 MiB |
| ctok-rs 0.1.2 | 23 ms | 30.2 MiB | 38.2 MiB | 60.6 MiB |
| ctok 1.4.0 | 320 ms | 30.3 MiB | 80.7 MiB | 96.3 MiB |

## Latency per call (version 3.0, microseconds)
| | 64 chars p50 / p99 | 1,000 chars p50 / p99 | 10,000 chars p50 / p99 |
|---|---:|---:|---:|
| ctok-rs 0.1.3 | 1.4 / 3.5 us | 13.8 / 29.2 us | 392.2 / 645.8 us |
| ctok-rs 0.1.2 | 2.1 / 3.6 us | 23.4 / 49.1 us | 560.1 / 967.6 us |
| ctok 1.4.0 | 169.5 / 351.4 us | 2,674.3 / 5,114.9 us | 26,832.6 / 40,903.7 us |

`memory_bytes()` (v3.0, v4.7, v4.8): v3.0 2,295,856 B, v4.7 722,992 B, v4.8 722,992 B

## Native single thread (million chars/s, median of 7 runs, min-max in brackets)
| Version | Dataset | 0.1.2 | 0.1.3 | ratio |
|---|---|---:|---:|---:|
| 3.0 | UDHR | 24.9 M (23.4-25.0) | 27.6 M (27.0-28.4) | 1.11x |
| 3.0 | Rosetta Code | 24.6 M (23.1-25.0) | 35.6 M (34.2-36.2) | 1.45x |
| 3.0 | Rosetta Code held-out | 24.2 M (23.5-25.1) | 37.9 M (37.1-38.1) | 1.56x |
| 3.0 | MultiPL-E | 34.4 M (34.0-35.3) | 62.2 M (60.5-63.1) | 1.81x |
| 3.0 | synthetic text | 18.2 M (17.8-18.3) | 23.7 M (23.5-24.0) | 1.30x |
| 3.0 | prose (Gutenberg) | 22.1 M (20.2-22.3) | 36.4 M (35.6-36.8) | 1.64x |
| 3.0 | source code | 27.5 M (24.6-27.8) | 49.5 M (46.1-50.0) | 1.80x |
| 3.0 | web (HTML/CSS/JS) | 32.0 M (29.0-32.6) | 57.1 M (49.8-57.8) | 1.79x |
| 4.7 | UDHR | 26.8 M (26.5-26.9) | 29.5 M (29.0-29.7) | 1.10x |
| 4.7 | Rosetta Code | 28.1 M (27.8-28.5) | 38.6 M (38.2-38.9) | 1.37x |
| 4.7 | Rosetta Code held-out | 28.0 M (27.7-28.3) | 39.4 M (38.6-39.9) | 1.41x |
| 4.7 | MultiPL-E | 39.9 M (38.1-40.0) | 61.7 M (60.6-62.9) | 1.55x |
| 4.7 | synthetic text | 19.1 M (18.7-19.2) | 23.4 M (19.8-23.7) | 1.23x |
| 4.7 | prose (Gutenberg) | 26.3 M (26.0-26.6) | 38.9 M (37.9-39.1) | 1.48x |
| 4.7 | source code | 34.2 M (33.3-34.7) | 52.9 M (52.2-53.2) | 1.55x |
| 4.7 | web (HTML/CSS/JS) | 39.7 M (38.2-41.0) | 62.1 M (58.3-63.0) | 1.56x |
| 4.8 | UDHR | 26.9 M (26.5-27.3) | 29.6 M (29.0-29.8) | 1.10x |
| 4.8 | Rosetta Code | 28.5 M (28.3-29.1) | 39.5 M (38.4-39.6) | 1.38x |
| 4.8 | Rosetta Code held-out | 28.5 M (28.1-29.0) | 40.2 M (39.5-40.5) | 1.41x |
| 4.8 | MultiPL-E | 40.2 M (39.5-40.5) | 62.6 M (61.5-63.2) | 1.56x |
| 4.8 | synthetic text | 19.1 M (18.6-19.2) | 23.7 M (22.8-23.8) | 1.24x |
| 4.8 | prose (Gutenberg) | 26.1 M (25.5-26.7) | 39.5 M (38.8-39.8) | 1.51x |
| 4.8 | source code | 34.8 M (33.3-35.0) | 54.4 M (53.8-54.5) | 1.56x |
| 4.8 | web (HTML/CSS/JS) | 41.1 M (34.7-41.8) | 63.4 M (62.9-63.6) | 1.54x |
Native geomean 0.1.3 / 0.1.2 over 24 cells, 7 runs: 1.445 (min 1.10, max 1.81)
Native geomean over the 5 README datasets x 3 versions: 1.358
Native absolute geomean (5 datasets x 3 versions): 0.1.2 26.7 M, 0.1.3 36.3 M chars/s

## Python thread scaling, version 3.0 (million chars/s)
| Dataset | 1 thread | 2 threads | 4 threads | 8 threads | 8 vs 1 |
|---|---:|---:|---:|---:|---:|
| UDHR | 25.4 | 46.4 | 74.9 | 135.5 | 5.3x |
| Rosetta Code | 29.0 | 52.6 | 96.4 | 170.1 | 5.9x |
| Rosetta Code held-out | 35.5 | 57.1 | 90.9 | 118.1 | 3.3x |
| MultiPL-E | 54.1 | 90.6 | 142.2 | 197.9 | 3.7x |
| synthetic text | 21.4 | 21.8 | 22.7 | 21.7 | 1.0x |
| prose (Gutenberg) | 31.0 | 52.6 | 103.6 | 174.8 | 5.6x |
| source code | 43.5 | 68.8 | 136.9 | 236.7 | 5.4x |
| web (HTML/CSS/JS) | 54.6 | 101.6 | 173.1 | 252.3 | 4.6x |

## Wheel sizes (Windows x64)
- 0.1.2: 686,688 bytes
- 0.1.3: 719,046 bytes
- 0.1.3 cp314t: 714,196 bytes
