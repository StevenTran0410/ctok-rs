"""Shared pytest fixtures and path setup for the Python test suite."""

from __future__ import annotations

import importlib.metadata
import sys
from pathlib import Path

import pytest

TOOLS_DIR = Path(__file__).resolve().parents[2] / "tools"
# Keep repository tools importable without relying on PYTHONPATH.
if str(TOOLS_DIR) not in sys.path:
    sys.path.insert(0, str(TOOLS_DIR))


@pytest.fixture(scope="session")
def upstream_ctok():
    """Return upstream ``ctok`` when version 1.4.0 is installed, otherwise skip."""
    ctok = pytest.importorskip("ctok")
    try:
        installed = importlib.metadata.version("ctok")
    except importlib.metadata.PackageNotFoundError:
        pytest.skip("ctok distribution metadata not found")
    if installed != "1.4.0":
        pytest.skip(f"requires ctok==1.4.0, found {installed}")
    return ctok


@pytest.fixture(scope="session")
def fixtures_dir() -> Path:
    """Locate or download upstream corpora, skipping cleanly when unavailable."""
    import ctok_fixtures

    try:
        return ctok_fixtures.fixtures_dir()
    except Exception as exc:
        pytest.skip(f"upstream fixtures unavailable: {exc}")
