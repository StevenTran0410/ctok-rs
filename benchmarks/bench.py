"""Reproducible throughput, cold-start, and peak-RSS benchmark for ctok-rs vs ctok."""

from __future__ import annotations

import argparse
import gzip
import importlib.metadata
import json
import math
import os
import platform
import random
import subprocess
import sys
import time
from datetime import datetime, timezone
from pathlib import Path
from typing import Any

REPO_ROOT = Path(__file__).resolve().parent.parent
TOOLS_DIR = REPO_ROOT / "tools"
if str(TOOLS_DIR) not in sys.path:
    sys.path.insert(0, str(TOOLS_DIR))

import ctok_fixtures  # noqa: E402
import ctok_rs  # noqa: E402

try:
    import ctok
except ImportError:
    ctok = None  # type: ignore[assignment]

_ENGLISH_WORDS = (
    "the",
    "quick",
    "brown",
    "fox",
    "jumps",
    "over",
    "lazy",
    "dog",
    "while",
    "stream",
    "token",
    "counter",
    "reconstructs",
    "boundaries",
    "across",
    "multiple",
    "scripts",
    "parser",
    "buffer",
    "memory",
    "throughput",
    "latency",
    "benchmark",
    "deterministic",
    "context",
    "window",
    "windowing",
    "prefix",
    "suffix",
    "normalizer",
    "unicode",
    "table",
    "lookup",
    "compact",
    "encoding",
    "decoder",
    "segment",
    "batch",
    "single",
    "average",
    "median",
    "sample",
    "report",
    "version",
    "release",
    "system",
    "hardware",
)
_IDENT_PARTS = ("parse", "count", "token", "chunk", "state", "cache", "index", "frame", "slice")
_URLS = (
    "https://example.com/docs/v1/reference?page=12&sort=asc#section-4",
    "https://api.example.org/v2/items/98431/metrics?window=3600",
    "http://localhost:8080/healthz?verbose=true",
)
_MULTISCRIPT_PASSAGES = (
    "\u4e16\u754c\u5404\u5730\u7684\u8bed\u8a00\u4e0e\u6587\u5b57\u5728\u6b64\u6df7\u5408\u3002",
    (
        "\u65e5\u672c\u8a9e\u306e\u30c8\u30fc\u30af\u30f3\u5316\u30c6\u30b9\u30c8"
        "\u6587\u7ae0\u3067\u3059\u3002"
    ),
    (
        "\u041f\u0440\u0438\u0432\u0435\u0442 \u043c\u0438\u0440: "
        "\u0442\u0435\u0441\u0442 "
        "\u043f\u0440\u043e\u0438\u0437\u0432\u043e\u0434\u0438\u0442\u0435\u043b\u044c"
        "\u043d\u043e\u0441\u0442\u0438 12345."
    ),
    (
        "\u0645\u0631\u062d\u0628\u0627 \u0628\u0627\u0644\u0639\u0627\u0644\u0645 "
        "\u0641\u064a \u0627\u062e\u062a\u0628\u0627\u0631 "
        "\u0627\u0644\u0646\u0635\u0648\u0635 "
        "\u0627\u0644\u0645\u062a\u0639\u062f\u062f\u0629."
    ),
    (
        "\u0928\u092e\u0938\u094d\u0924\u0947 \u0926\u0941\u0928\u093f\u092f\u093e, "
        "\u092f\u0939 \u090f\u0915 \u092a\u0930\u0940\u0915\u094d\u0937\u0923 "
        "\u0935\u093e\u0915\u094d\u092f \u0939\u0948\u0964"
    ),
    (
        "\u0393\u03b5\u03b9\u03b1 \u03c3\u03bf\u03c5 \u03ba\u03cc\u03c3\u03bc\u03b5, "
        "\u03b4\u03bf\u03ba\u03b9\u03bc\u03ae "
        "\u03b1\u03c0\u03cc\u03b4\u03bf\u03c3\u03b7\u03c2 2026."
    ),
    # Unicode escapes keep source ASCII while exercising Extended_Pictographic / ZWJ rules.
    "status ok \U0001f680\U0001f527\u2728 \U0001f469\u200d\U0001f4bb 100%",
)


def generate_synthetic_text(target_chars: int, seed: int = 42) -> str:
    """Generate a deterministic multi-domain string of target_chars characters.

    Cycles through five categories with a fixed PRNG so every regex and BPE
    pipeline stage is exercised:
      1. English prose built from an embedded word list.
      2. Source-code lines with indentation, braces, operators, camelCase, snake_case.
      3. Compact JSON objects with nested arrays, booleans, and numbers.
      4. Numeric sequences, decimals, hex literals, and URLs.
      5. Short passages in CJK, Cyrillic, Arabic, Devanagari, Greek, and emoji.
    """
    if target_chars <= 0:
        return ""
    rng = random.Random(seed)
    chunks: list[str] = []
    total = 0
    step = 0

    while total < target_chars:
        kind = step % 5
        if kind == 0:
            words = rng.choices(_ENGLISH_WORDS, k=18)
            line = " ".join(words).capitalize() + ".\n"
        elif kind == 1:
            a, b, c = rng.sample(_IDENT_PARTS, 3)
            camel = a + b.capitalize() + c.capitalize()
            snake = f"{a}_{b}_{c}"
            val = rng.randint(1, 9999)
            line = (
                f"    if ({camel} >= {val} && {snake} != 0) {{\n"
                f"        {snake} += ({camel} << 2) ^ 0x{val:x};\n"
                "    }\n"
            )
        elif kind == 2:
            ident = "_".join(rng.choices(_IDENT_PARTS, k=2))
            nums = [rng.randint(0, 500) for _ in range(4)]
            flag = "true" if step % 2 == 0 else "false"
            line = f'{{"id": {step}, "key": "{ident}", "ok": {flag}, "vals": {nums}}}\n'
        elif kind == 3:
            url = rng.choice(_URLS)
            num_a = rng.randint(1000, 999999)
            num_b = rng.random() * 1000.0
            line = f"ts={num_a} val={num_b:.4f} hex=0x{num_a:06x} ref={url}\n"
        else:
            line = rng.choice(_MULTISCRIPT_PASSAGES) + "\n"

        chunks.append(line)
        total += len(line)
        step += 1

    return "".join(chunks)[:target_chars]


def _cpu_model() -> str:
    system = platform.system()
    if system == "Windows":
        for cmd in (
            [
                "powershell",
                "-NoProfile",
                "-Command",
                "(Get-CimInstance Win32_Processor | Select-Object -First 1 -ExpandProperty Name)",
            ],
            ["wmic", "cpu", "get", "name"],
        ):
            try:
                proc = subprocess.run(cmd, capture_output=True, text=True, timeout=5, check=True)
                lines = [ln.strip() for ln in proc.stdout.splitlines() if ln.strip()]
                lines = [ln for ln in lines if ln.lower() != "name"]
                if lines:
                    return lines[0]
            except (OSError, subprocess.SubprocessError):
                continue
    elif system == "Linux":
        try:
            for line in Path("/proc/cpuinfo").read_text(encoding="utf-8").splitlines():
                if line.startswith("model name") and ":" in line:
                    return line.split(":", 1)[1].strip()
        except OSError:
            pass
    elif system == "Darwin":
        try:
            proc = subprocess.run(
                ["sysctl", "-n", "machdep.cpu.brand_string"],
                capture_output=True,
                text=True,
                timeout=5,
                check=True,
            )
            if proc.stdout.strip():
                return proc.stdout.strip()
        except (OSError, subprocess.SubprocessError):
            pass
    return platform.processor() or "unknown"


def collect_hardware_info() -> dict[str, Any]:
    """Collect host hardware and package version metadata without user paths."""
    total_ram_gib: float | None = None
    try:
        import psutil

        total_ram_gib = round(psutil.virtual_memory().total / (1024**3), 2)
    except ImportError:
        pass

    try:
        ctok_version: str | None = importlib.metadata.version("ctok")
    except importlib.metadata.PackageNotFoundError:
        ctok_version = None

    return {
        "os": platform.platform(),
        "cpu_model": _cpu_model(),
        "logical_cpus": os.cpu_count(),
        "total_ram_gib": total_ram_gib,
        "python_version": platform.python_version(),
        "ctok_rs_version": getattr(ctok_rs, "__version__", "unknown"),
        "ctok_version": ctok_version,
        "date_utc": datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
    }


EXTRA_CORPORA = ("prose", "code", "web")
CORPORA_DIR = REPO_ROOT / "benchmarks" / "corpora"
DOC_TARGET_CHARS = 4000


def load_extra_corpus(name: str) -> list[str]:
    """Split a bundled corpus into documents of about 4,000 characters at line boundaries."""
    text = gzip.decompress((CORPORA_DIR / f"{name}.txt.gz").read_bytes()).decode("utf-8")
    docs: list[str] = []
    cur: list[str] = []
    size = 0
    for line in text.splitlines(keepends=True):
        cur.append(line)
        size += len(line)
        if size >= DOC_TARGET_CHARS:
            docs.append("".join(cur))
            cur, size = [], 0
    if cur:
        docs.append("".join(cur))
    return docs


def load_datasets(synthetic_chars: int, seed: int) -> list[tuple[str, list[str]]]:
    """Load upstream corpora, the bundled prose/code/web corpora and the synthetic dataset."""
    root = ctok_fixtures.fixtures_dir()
    datasets: list[tuple[str, list[str]]] = []
    for name in ctok_fixtures.CORPORA:
        texts = [text for _, text in ctok_fixtures.load_corpus(name, root=root)]
        datasets.append((name, texts))
    datasets.append(("synthetic", [generate_synthetic_text(synthetic_chars, seed=seed)]))
    datasets.extend((name, load_extra_corpus(name)) for name in EXTRA_CORPORA)
    return datasets


def _load_single_dataset(name: str, synthetic_chars: int, seed: int) -> list[str]:
    if name == "synthetic":
        return [generate_synthetic_text(synthetic_chars, seed=seed)]
    if name in EXTRA_CORPORA:
        return load_extra_corpus(name)
    root = ctok_fixtures.fixtures_dir()
    return [text for _, text in ctok_fixtures.load_corpus(name, root=root)]


def _peak_rss_bytes() -> int | None:
    if sys.platform == "win32":
        try:
            import psutil

            return int(psutil.Process().memory_info().peak_wset)
        except (ImportError, AttributeError, OSError):
            return None

    try:
        import resource

        maxrss = int(resource.getrusage(resource.RUSAGE_SELF).ru_maxrss)
        return maxrss if sys.platform == "darwin" else maxrss * 1024
    except (ImportError, OSError):
        pass

    try:
        import psutil

        return int(psutil.Process().memory_info().rss)
    except (ImportError, OSError):
        return None


def _run_child_rss(lib: str, dataset: str, version: str, synthetic_chars: int, seed: int) -> int:
    if lib == "ctok_rs":
        import ctok_rs as mod
    elif lib == "ctok":
        import ctok as mod  # type: ignore[no-redef]
    else:
        raise ValueError(f"Unknown library: {lib}")

    if dataset == "loaded":
        mod.token_count("hello, world", version)
    elif dataset != "idle":
        texts = _load_single_dataset(dataset, synthetic_chars, seed)
        if lib == "ctok_rs":
            _ = mod.token_counts(texts, version)
        else:
            _ = [mod.token_count(t, version) for t in texts]

    peak = _peak_rss_bytes()
    print(json.dumps({"peak_rss_bytes": peak}))
    return 0


def measure_cold_start(lib: str, version: str) -> float:
    """Measure fresh-process import plus first token_count call in seconds."""
    code = (
        "import json, time; "
        f"t0 = time.perf_counter(); import {lib}; "
        f"{lib}.token_count('hello, world', {version!r}); "
        "t1 = time.perf_counter(); "
        "print(json.dumps({'seconds': t1 - t0}))"
    )
    proc = subprocess.run(
        [sys.executable, "-c", code],
        capture_output=True,
        text=True,
        check=True,
    )
    return float(json.loads(proc.stdout.strip())["seconds"])


def measure_peak_rss_mib(
    lib: str,
    dataset: str,
    version: str,
    synthetic_chars: int,
    seed: int,
) -> float | None:
    """Measure peak RSS (MiB) in a clean child process."""
    cmd = [
        sys.executable,
        str(Path(__file__).resolve()),
        "--child",
        lib,
        "--child-dataset",
        dataset,
        "--child-version",
        version,
        "--synthetic-chars",
        str(synthetic_chars),
        "--seed",
        str(seed),
    ]
    proc = subprocess.run(cmd, capture_output=True, text=True, check=True)
    peak_bytes = json.loads(proc.stdout.strip())["peak_rss_bytes"]
    if peak_bytes is None:
        return None
    return float(peak_bytes) / (1024**2)


LATENCY_SIZES = (64, 1_000, 10_000)
LATENCY_CALLS_RS = {64: 20_000, 1_000: 5_000, 10_000: 1_000}
LATENCY_CALLS_CTOK = {64: 2_000, 1_000: 300, 10_000: 100}


def _supports_threads() -> bool:
    try:
        ctok_rs.token_counts(["a"], "3.0", threads=1)
    except TypeError:
        return False
    return True


def measure_latency(count: Any, version: str, calls: dict[int, int]) -> dict[str, dict[str, float]]:
    """Per-call latency (p50, p99 in microseconds) of count() on texts of fixed length."""
    out: dict[str, dict[str, float]] = {}
    for size in LATENCY_SIZES:
        text = generate_synthetic_text(size, seed=7)
        for _ in range(min(200, calls[size])):
            count(text, version)
        samples: list[int] = []
        for _ in range(calls[size]):
            t0 = time.perf_counter_ns()
            count(text, version)
            samples.append(time.perf_counter_ns() - t0)
        samples.sort()
        out[str(size)] = {
            "p50_us": samples[len(samples) // 2] / 1000.0,
            "p99_us": samples[min(len(samples) - 1, int(len(samples) * 0.99))] / 1000.0,
        }
    return out


def measure_scaling(
    datasets: list[tuple[str, list[str]]], versions: list[str], threads_list: list[int], repeat: int
) -> list[dict[str, Any]]:
    """Best-of-N batch throughput and CPU seconds per million characters for each thread count."""
    rows: list[dict[str, Any]] = []
    for version in versions:
        for name, texts in datasets:
            chars = sum(len(t) for t in texts)
            for threads in threads_list:
                best_wall = float("inf")
                for _ in range(max(1, repeat)):
                    t0 = time.perf_counter()
                    ctok_rs.token_counts(texts, version, threads=threads)
                    best_wall = min(best_wall, time.perf_counter() - t0)
                # process_time is coarse on Windows (16 ms): measure CPU over >= 0.3 s
                reps = max(1, math.ceil(0.3 / best_wall))
                cpu0 = time.process_time()
                for _ in range(reps):
                    ctok_rs.token_counts(texts, version, threads=threads)
                cpu = (time.process_time() - cpu0) / reps
                rows.append(
                    {
                        "version": version,
                        "dataset": name,
                        "threads": threads,
                        "chars": chars,
                        "chars_per_sec": chars / best_wall,
                        "cpu_seconds_per_mchar": cpu / (chars / 1e6),
                    }
                )
    return rows


def _best_of(repeat: int, fn: Any) -> tuple[float, Any]:
    best = float("inf")
    last_result = None
    for _ in range(max(1, repeat)):
        t0 = time.perf_counter()
        last_result = fn()
        elapsed = time.perf_counter() - t0
        if elapsed < best:
            best = elapsed
    return best, last_result


def _assert_parity(
    dataset: str,
    version: str,
    rs_counts: list[int],
    ctok_counts: list[int],
) -> None:
    if len(rs_counts) != len(ctok_counts):
        raise AssertionError(
            f"Length mismatch in {dataset} (v{version}): "
            f"ctok_rs={len(rs_counts)} vs ctok={len(ctok_counts)}"
        )
    for idx, (rs_val, ctok_val) in enumerate(zip(rs_counts, ctok_counts, strict=True)):
        if rs_val != ctok_val:
            raise AssertionError(
                f"Parity mismatch in {dataset} (v{version}) at index {idx}: "
                f"ctok_rs={rs_val} != ctok={ctok_val}"
            )


def run_benchmarks(args: argparse.Namespace) -> dict[str, Any]:
    """Execute throughput, parity, cold-start, and peak-RSS benchmarks."""
    hardware = collect_hardware_info()
    use_ctok = not args.skip_ctok and ctok is not None
    if not args.skip_ctok and ctok is None:
        print(
            "Note: upstream 'ctok' is not importable; benchmarking ctok-rs only.",
            file=sys.stderr,
        )

    datasets = load_datasets(args.synthetic_chars, args.seed)
    largest_dataset = max(datasets, key=lambda item: sum(len(t) for t in item[1]))[0]

    # Warm up each library once per version so vocabulary loading stays outside timed loops.
    for version in args.versions:
        ctok_rs.token_count("warmup text", version)
        if use_ctok:
            ctok.token_count("warmup text", version)

    per_version: dict[str, list[dict[str, Any]]] = {}
    for version in args.versions:
        rows: list[dict[str, Any]] = []
        for name, texts in datasets:
            total_chars = sum(len(t) for t in texts)
            rs_batch_time, rs_batch_counts = _best_of(
                args.repeat,
                lambda ts=texts, v=version: ctok_rs.token_counts(ts, v),
            )
            rs_loop_time, rs_loop_counts = _best_of(
                args.repeat,
                lambda ts=texts, v=version: [ctok_rs.token_count(t, v) for t in ts],
            )
            _assert_parity(f"{name} (batch vs loop)", version, rs_batch_counts, rs_loop_counts)

            rs_batch_cps = total_chars / rs_batch_time if rs_batch_time > 0 else 0.0
            rs_loop_cps = total_chars / rs_loop_time if rs_loop_time > 0 else 0.0

            ctok_cps: float | None = None
            ctok_time: float | None = None
            ctok_chars: int | None = None
            speedup: float | None = None

            if use_ctok:
                if name == "synthetic" and args.ctok_synthetic_chars < total_chars:
                    ctok_texts = [texts[0][: args.ctok_synthetic_chars]]
                else:
                    ctok_texts = texts
                ctok_chars = sum(len(t) for t in ctok_texts)
                ctok_time, ctok_counts = _best_of(
                    args.ctok_repeat,
                    lambda ts=ctok_texts, v=version: [ctok.token_count(t, v) for t in ts],
                )
                rs_parity_counts = (
                    rs_batch_counts
                    if ctok_texts is texts
                    else [ctok_rs.token_count(t, version) for t in ctok_texts]
                )
                _assert_parity(name, version, rs_parity_counts, ctok_counts)
                ctok_cps = ctok_chars / ctok_time if ctok_time > 0 else 0.0
                speedup = rs_batch_cps / ctok_cps if ctok_cps > 0 else None

            rows.append(
                {
                    "dataset": name,
                    "chars": total_chars,
                    "ctok_chars": ctok_chars,
                    "ctok_rs_batch_seconds": rs_batch_time,
                    "ctok_rs_batch_chars_per_sec": rs_batch_cps,
                    "ctok_rs_loop_seconds": rs_loop_time,
                    "ctok_rs_loop_chars_per_sec": rs_loop_cps,
                    "ctok_seconds": ctok_time,
                    "ctok_chars_per_sec": ctok_cps,
                    "speedup": speedup,
                }
            )
        per_version[version] = rows

    probe_version = args.versions[0]
    libs = ["ctok_rs"] + (["ctok"] if use_ctok else [])
    summary: dict[str, dict[str, Any]] = {}
    for lib in libs:
        summary[lib] = {
            "cold_start_seconds": measure_cold_start(lib, probe_version),
            "idle_rss_mib": measure_peak_rss_mib(
                lib, "idle", probe_version, args.synthetic_chars, args.seed
            ),
            "loaded_rss_mib": measure_peak_rss_mib(
                lib, "loaded", probe_version, args.synthetic_chars, args.seed
            ),
            "peak_rss_mib": measure_peak_rss_mib(
                lib, largest_dataset, probe_version, args.synthetic_chars, args.seed
            ),
            "latency": measure_latency(
                ctok_rs.token_count if lib == "ctok_rs" else ctok.token_count,
                probe_version,
                LATENCY_CALLS_RS if lib == "ctok_rs" else LATENCY_CALLS_CTOK,
            ),
        }
    if hasattr(ctok_rs, "memory_bytes"):
        summary["ctok_rs"]["memory_bytes"] = {v: ctok_rs.memory_bytes(v) for v in args.versions}

    scaling: list[dict[str, Any]] = []
    if args.threads and _supports_threads():
        scaling = measure_scaling(datasets, args.versions, args.threads, args.repeat)

    return {
        "hardware": hardware,
        "config": {
            "versions": args.versions,
            "repeat": args.repeat,
            "ctok_repeat": args.ctok_repeat,
            "synthetic_chars": args.synthetic_chars,
            "ctok_synthetic_chars": args.ctok_synthetic_chars,
            "seed": args.seed,
            "threads": args.threads,
            "largest_dataset": largest_dataset,
            "probe_version": probe_version,
        },
        "results": per_version,
        "summary": summary,
        "scaling": scaling,
    }


def _fmt_rate(val: float | None) -> str:
    return "n/a" if val is None else f"{val:,.0f}"


def _fmt_mib(val: float | None) -> str:
    return "n/a" if val is None else f"{val:.1f}"


def format_markdown(report: dict[str, Any]) -> str:
    """Render hardware header, per-version throughput tables, and summary table."""
    hw = report["hardware"]
    cfg = report["config"]
    ram_str = f"{hw['total_ram_gib']} GiB" if hw["total_ram_gib"] is not None else "n/a"
    ctok_ver = hw["ctok_version"] or "not installed"

    lines = [
        "## Hardware & Environment",
        "",
        f"- **OS**: {hw['os']}",
        f"- **CPU**: {hw['cpu_model']} ({hw['logical_cpus']} logical CPUs)",
        f"- **RAM**: {ram_str}",
        f"- **Python**: {hw['python_version']}",
        f"- **ctok-rs**: {hw['ctok_rs_version']}",
        f"- **ctok**: {ctok_ver}",
        f"- **Date (UTC)**: {hw['date_utc']}",
        "",
    ]

    for version, rows in report["results"].items():
        lines.extend(
            [
                f"### Version {version}",
                "",
                "| dataset | chars | ctok-rs batch chars/s | ctok-rs loop chars/s "
                "| ctok chars/s | speedup |",
                "| --- | ---: | ---: | ---: | ---: | ---: |",
            ]
        )
        for row in rows:
            speedup_str = "n/a" if row["speedup"] is None else f"{row['speedup']:.2f}x"
            lines.append(
                f"| {row['dataset']} "
                f"| {row['chars']:,} "
                f"| {_fmt_rate(row['ctok_rs_batch_chars_per_sec'])} "
                f"| {_fmt_rate(row['ctok_rs_loop_chars_per_sec'])} "
                f"| {_fmt_rate(row['ctok_chars_per_sec'])} "
                f"| {speedup_str} |"
            )
        lines.append("")

    largest = cfg["largest_dataset"]
    probe_ver = cfg["probe_version"]
    lines.extend(
        [
            f"### Cold Start (v{probe_ver}) & Peak RSS ({largest})",
            "",
            f"| library | cold start (ms) | idle RSS (MiB) | RSS after load (MiB) "
            f"| peak RSS ({largest}, MiB) |",
            "| --- | ---: | ---: | ---: | ---: |",
        ]
    )
    for lib, stats in report["summary"].items():
        label = "ctok-rs" if lib == "ctok_rs" else lib
        cold_ms = stats["cold_start_seconds"] * 1000.0
        lines.append(
            f"| {label} "
            f"| {cold_ms:.1f} "
            f"| {_fmt_mib(stats['idle_rss_mib'])} "
            f"| {_fmt_mib(stats.get('loaded_rss_mib'))} "
            f"| {_fmt_mib(stats['peak_rss_mib'])} |"
        )
    lines.append("")

    lines.extend(
        [
            f"### Latency per call (v{probe_ver}, microseconds)",
            "",
            "| library | " + " | ".join(f"{s:,} chars p50 / p99" for s in LATENCY_SIZES) + " |",
            "| --- | " + " | ".join("---:" for _ in LATENCY_SIZES) + " |",
        ]
    )
    for lib, stats in report["summary"].items():
        label = "ctok-rs" if lib == "ctok_rs" else lib
        cells = [
            f"{stats['latency'][str(s)]['p50_us']:,.1f} / {stats['latency'][str(s)]['p99_us']:,.1f}"
            for s in LATENCY_SIZES
        ]
        lines.append(f"| {label} | " + " | ".join(cells) + " |")
    lines.append("")

    mem = report["summary"].get("ctok_rs", {}).get("memory_bytes")
    if mem:
        lines.append(
            "Vocabulary memory (`memory_bytes`): "
            + ", ".join(f"v{v} {b:,} B" for v, b in mem.items())
        )
        lines.append("")

    scaling = report.get("scaling") or []
    if scaling:
        threads_list = sorted({r["threads"] for r in scaling})
        lines.extend(
            [
                "### Thread scaling (`threads=N`): million chars/s (CPU s per million chars)",
                "",
                "| version | dataset | " + " | ".join(f"{t} thr" for t in threads_list) + " |",
                "| --- | --- | " + " | ".join("---:" for _ in threads_list) + " |",
            ]
        )
        by_key = {(r["version"], r["dataset"], r["threads"]): r for r in scaling}
        for version in report["results"]:
            for row in report["results"][version]:
                cells = []
                for t in threads_list:
                    r = by_key[(version, row["dataset"], t)]
                    cells.append(
                        f"{r['chars_per_sec'] / 1e6:.1f} ({r['cpu_seconds_per_mchar']:.3f})"
                    )
                lines.append(f"| {version} | {row['dataset']} | " + " | ".join(cells) + " |")
        lines.append("")
    return "\n".join(lines)


def build_parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(
        description="Benchmark ctok-rs against upstream ctok 1.4.0.",
    )
    parser.add_argument(
        "--versions",
        nargs="+",
        default=["3.0", "4.7", "4.8"],
        help="Model versions to benchmark (default: 3.0 4.7 4.8)",
    )
    parser.add_argument(
        "--repeat",
        type=int,
        default=5,
        help="Best-of-N repetitions for ctok-rs (default: 5)",
    )
    parser.add_argument(
        "--ctok-repeat",
        type=int,
        default=2,
        help="Best-of-N repetitions for ctok; run 1 warms its character caches (default: 2)",
    )
    parser.add_argument(
        "--synthetic-chars",
        type=int,
        default=2_000_000,
        help="Target length of generated synthetic text (default: 2000000)",
    )
    parser.add_argument(
        "--ctok-synthetic-chars",
        type=int,
        default=500_000,
        help="Prefix length of synthetic text counted by ctok (default: 500000)",
    )
    parser.add_argument(
        "--seed",
        type=int,
        default=42,
        help="PRNG seed for synthetic text generation (default: 42)",
    )
    parser.add_argument(
        "--threads",
        nargs="*",
        type=int,
        default=[1, 2, 4, 8],
        help="Thread counts for the scaling table; pass none to skip it (default: 1 2 4 8)",
    )
    parser.add_argument(
        "--json",
        dest="json_path",
        type=Path,
        default=None,
        help="Write benchmark results as JSON to PATH",
    )
    parser.add_argument(
        "--markdown",
        action=argparse.BooleanOptionalAction,
        default=True,
        help="Print results as GitHub Markdown tables (default: on)",
    )
    parser.add_argument(
        "--skip-ctok",
        action="store_true",
        help="Benchmark ctok-rs only and skip upstream ctok",
    )
    parser.add_argument(
        "--child",
        choices=["ctok_rs", "ctok"],
        default=None,
        help=argparse.SUPPRESS,
    )
    parser.add_argument("--child-dataset", default="idle", help=argparse.SUPPRESS)
    parser.add_argument("--child-version", default="3.0", help=argparse.SUPPRESS)
    return parser


def main(argv: list[str] | None = None) -> int:
    parser = build_parser()
    args = parser.parse_args(argv)

    if args.child is not None:
        return _run_child_rss(
            args.child,
            args.child_dataset,
            args.child_version,
            args.synthetic_chars,
            args.seed,
        )

    report = run_benchmarks(args)
    if args.json_path is not None:
        args.json_path.parent.mkdir(parents=True, exist_ok=True)
        args.json_path.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    if args.markdown:
        print(format_markdown(report))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
