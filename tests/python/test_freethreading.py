"""Threading tests: the GIL is released while counting, and stays off on a free-threaded build."""

from __future__ import annotations

import os
import sys
import sysconfig
import threading
import time

import ctok_rs
import pytest

FREE_THREADED_BUILD = bool(sysconfig.get_config_var("Py_GIL_DISABLED"))


@pytest.mark.skipif(not FREE_THREADED_BUILD, reason="needs a free-threaded (cp3xxt) interpreter")
def test_gil_stays_disabled_after_import() -> None:
    assert sys._is_gil_enabled() is False  # type: ignore[attr-defined]


def _documents() -> list[str]:
    return [f"Document {i}: hello, world! 12345 日本語\n" + "ab cd, " * 40_000 for i in range(8)]


def _count_on_threads(docs: list[str], n_threads: int) -> list[int]:
    results = [0] * len(docs)

    def work(lo: int) -> None:
        for i in range(lo, len(docs), n_threads):
            results[i] = ctok_rs.token_count(docs[i], "4.7")

    threads = [threading.Thread(target=work, args=(lo,)) for lo in range(n_threads)]
    for t in threads:
        t.start()
    for t in threads:
        t.join()
    return results


@pytest.mark.skipif((os.cpu_count() or 1) < 4, reason="needs at least 4 cores")
def test_counting_on_python_threads_runs_in_parallel() -> None:
    docs = _documents()
    expected = [ctok_rs.token_count(d, "4.7") for d in docs]  # also loads the vocabulary
    ratios = []
    for _ in range(3):
        cpu0, wall0 = time.process_time(), time.perf_counter()
        got = _count_on_threads(docs, 4)
        wall = time.perf_counter() - wall0
        ratios.append((time.process_time() - cpu0) / wall)
        assert got == expected
        assert wall > 0.003, "workload too small to measure"
    # CPU time over wall time: about 1 when the work is serialized, up to 4 with four busy threads.
    assert max(ratios) > 1.3, ratios
