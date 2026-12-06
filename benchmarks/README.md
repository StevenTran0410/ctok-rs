# Benchmarks

Compares `ctok-rs` (batch and single-call loop) against upstream `ctok` 1.4.0 on the upstream corpora (`udhr`, `rosetta`, `rosetta_holdout`, `multipl_e`) and a deterministic synthetic multi-script/code/JSON corpus.

## Usage

Run from the repository root with a Python environment that has `ctok_rs` (and optionally `ctok==1.4.0` and `psutil`) installed:

```bash
python benchmarks/bench.py
```

Common options:

- `--versions 3.0 4.7 4.8`: versions to benchmark (default: all three).
- `--repeat 5` / `--ctok-repeat 2`: best-of-N repetitions for `ctok-rs` / `ctok`.
- `--synthetic-chars 2000000` / `--ctok-synthetic-chars 500000`: synthetic dataset size and `ctok` prefix cap.
- `--json results.json`: write full hardware metadata and measurements as JSON.
- `--no-markdown`: suppress Markdown tables on stdout.
- `--skip-ctok`: benchmark `ctok-rs` only.

Set `CTOK_FIXTURES_DIR` to a pre-downloaded fixture directory to skip network fetches.

`python benchmarks/combine_runs.py run1.json run2.json run3.json --out OUT.json` merges several `--json` runs into per-cell medians (the README tables are the median of three runs).
