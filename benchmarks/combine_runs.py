"""Combine several bench.py --json runs into one result file holding per-cell medians.

    python benchmarks/combine_runs.py run1.json run2.json run3.json --out OUT.json

Throughput and time fields become the median over the runs and the speedup is recomputed from the
medians; the min-max spread of every ctok-rs throughput is kept under `spread`.
"""

from __future__ import annotations

import argparse
import copy
import json
import statistics
from pathlib import Path

ROW_FIELDS = (
    "ctok_rs_batch_seconds",
    "ctok_rs_batch_chars_per_sec",
    "ctok_rs_loop_seconds",
    "ctok_rs_loop_chars_per_sec",
    "ctok_seconds",
    "ctok_chars_per_sec",
)
SUMMARY_FIELDS = ("cold_start_seconds", "idle_rss_mib", "loaded_rss_mib", "peak_rss_mib")


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    ap.add_argument("runs", nargs="+", type=Path)
    ap.add_argument("--out", type=Path, required=True)
    args = ap.parse_args()

    runs = [json.loads(p.read_text(encoding="utf-8")) for p in args.runs]
    out = copy.deepcopy(runs[0])
    out["config"]["runs"] = len(runs)
    out["config"]["statistic"] = "median over runs (each run is best-of-N)"
    out["spread"] = {}
    for version, rows in out["results"].items():
        for i, row in enumerate(rows):
            cells = [r["results"][version][i] for r in runs]
            for field in ROW_FIELDS:
                values = [c[field] for c in cells if c[field] is not None]
                if values:
                    row[field] = statistics.median(values)
            row["speedup"] = (
                row["ctok_rs_batch_chars_per_sec"] / row["ctok_chars_per_sec"]
                if row["ctok_chars_per_sec"]
                else None
            )
            batch = [c["ctok_rs_batch_chars_per_sec"] for c in cells]
            out["spread"][f"{version}/{row['dataset']}"] = [min(batch), max(batch)]
    out["spread"]["summary"] = {}
    for lib, stats in out["summary"].items():
        for field in SUMMARY_FIELDS:
            values = [
                r["summary"][lib][field] for r in runs if r["summary"][lib].get(field) is not None
            ]
            if values:
                stats[field] = statistics.median(values)
                out["spread"]["summary"][f"{lib}/{field}"] = [min(values), max(values)]
        for size, cell in stats.get("latency", {}).items():
            for stat in cell:
                values = [r["summary"][lib]["latency"][size][stat] for r in runs]
                cell[stat] = statistics.median(values)
                out["spread"]["summary"][f"{lib}/latency/{size}/{stat}"] = [
                    min(values),
                    max(values),
                ]
    for i, row in enumerate(out.get("scaling", [])):
        cells = [r["scaling"][i] for r in runs]
        for field in ("chars_per_sec", "cpu_seconds_per_mchar"):
            row[field] = statistics.median(c[field] for c in cells)
        key = f"scaling/{row['version']}/{row['dataset']}/{row['threads']}"
        out["spread"][key] = [
            min(c["chars_per_sec"] for c in cells),
            max(c["chars_per_sec"] for c in cells),
        ]
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(json.dumps(out, indent=2) + "\n", encoding="utf-8")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
