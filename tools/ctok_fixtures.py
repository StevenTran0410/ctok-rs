"""Locate (or download) the upstream ctok test corpora used for parity tests and benchmarks.

The corpora are not redistributed in this repository. They are the files under `tests/fixtures/` of
upstream ctok at tag v1.4.0; they are fetched once into a cache directory and verified by SHA-256.

Set `CTOK_FIXTURES_DIR` to a directory that already holds them to skip the download.
"""

from __future__ import annotations

import gzip
import hashlib
import json
import os
import urllib.request
from collections.abc import Iterator
from pathlib import Path

UPSTREAM_TAG = "v1.4.0"
BASE_URL = f"https://raw.githubusercontent.com/sanderland/ctok/{UPSTREAM_TAG}/tests/fixtures/"

SHA256 = {
    "multipl_e.jsonl.gz": "47429c3eb17c1cf47bff425d94e20f37065071911ca6142f2035b1b82caf3381",
    "multipl_e_counts.json": "e889533e1a8331d4b58fa9184c3495408ca67dc450c5d6643bd5de731559d7f4",
    "rosetta.jsonl.gz": "7502a15923c4c9dddad31ecf844bdd1ccdeaf53cccea2a09c71771a8b5faba38",
    "rosetta_counts.json": "56d6a789e5dc7ffd99d5facce75b1737b9a027b1e91e567dae24c1310ba0c711",
    "rosetta_holdout.jsonl.gz": "6d64fc9ee52243ca0e438d5841b82f15f3bfc65df4d51019f8615459fecb7e65",
    "rosetta_holdout_counts.json": "58a7a5498d74f4561965267382066a2e42592c46f3110009d111ceb64342dce0",  # noqa: E501
    "udhr.jsonl.gz": "fbe66450b72d671f2faee70f466ab061792bd7127844b06133615453dd5acde0",
    "udhr_counts.json": "2ed419edd5b4751df863109a8f11af448ca908eb54bff3afa5088d56dc9929ff",
}

# corpus name -> field of a row that keys its recorded count
CORPORA = {"udhr": "f", "rosetta": "id", "rosetta_holdout": "id", "multipl_e": "lang"}
# family name -> ctok version string and the key of the recorded counts
FAMILIES = {"v3": "3.0", "v4.7": "4.7"}


def _sha256(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def fixtures_dir() -> Path:
    """Directory holding verified fixture files; downloads them on first use."""
    env = os.environ.get("CTOK_FIXTURES_DIR")
    root = Path(env) if env else Path.home() / ".cache" / "ctok-rs" / f"fixtures-{UPSTREAM_TAG}"
    root.mkdir(parents=True, exist_ok=True)
    for name, digest in SHA256.items():
        path = root / name
        if path.exists() and _sha256(path) == digest:
            continue
        if env:
            raise RuntimeError(f"{path} is missing or does not match the pinned SHA-256")
        with urllib.request.urlopen(BASE_URL + name, timeout=60) as resp:  # noqa: S310
            path.write_bytes(resp.read())
        if _sha256(path) != digest:
            path.unlink()
            raise RuntimeError(f"downloaded {name} does not match the pinned SHA-256")
    return root


def load_corpus(name: str, root: Path | None = None) -> Iterator[tuple[str, str]]:
    """Yield (key, text) for every document of one corpus."""
    root = root or fixtures_dir()
    key_field = CORPORA[name]
    with gzip.open(root / f"{name}.jsonl.gz", "rt", encoding="utf-8") as fh:
        for line in fh:
            if line.strip():
                row = json.loads(line)
                yield str(row[key_field]), row["text"]


def recorded_counts(name: str, family: str, root: Path | None = None) -> dict[str, int]:
    """The recorded `count_tokens` value of every document of one corpus for one family."""
    root = root or fixtures_dir()
    doc = json.loads((root / f"{name}_counts.json").read_text(encoding="utf-8"))
    return {k: int(v) for k, v in doc[family]["counts"].items()}
