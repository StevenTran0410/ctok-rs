"""Generate light and dark GitHub-friendly SVG charts from benchmark results.

Usage:
    python benchmarks/plot.py [--results PATH] [--parity PATH] [--out DIR]

Defaults resolve relative to the repository root:
    --results  latest non-parity JSON in benchmarks/results/
    --parity   latest parity-*.json in benchmarks/results/
    --out      docs/img/

Note:
    matplotlib is a dev-only dependency (install via ``pip install matplotlib``
    or the ``bench`` dependency group in ``pyproject.toml``).
"""

from __future__ import annotations

import argparse
from dataclasses import dataclass
import json
import math
from pathlib import Path
import re
from typing import Any

import matplotlib

# Force non-interactive SVG backend before importing pyplot.
matplotlib.use("svg")

from matplotlib.axes import Axes  # noqa: E402
from matplotlib.figure import Figure  # noqa: E402
from matplotlib.lines import Line2D  # noqa: E402
from matplotlib.patches import FancyArrowPatch, FancyBboxPatch, PathPatch, Rectangle  # noqa: E402
from matplotlib.path import Path as MplPath  # noqa: E402
import matplotlib.pyplot as plt  # noqa: E402

REPO_ROOT = Path(__file__).resolve().parent.parent
FIG_WIDTH_IN = 8.4
PT_PER_IN = 72.0
CARD_RADIUS_PT = 6.0  # ~8px at 96dpi CSS pixels
BAR_RADIUS_PT = 3.0  # ~4px at 96dpi CSS pixels
GENERIC_FONT_STACK = "system-ui, -apple-system, 'Segoe UI', Roboto, Helvetica, Arial, sans-serif"

CORPUS_ORDER: tuple[tuple[str, str], ...] = (
    ("udhr", "UDHR"),
    ("rosetta", "Rosetta Code"),
    ("rosetta_holdout", "Rosetta held-out"),
    ("multipl_e", "MultiPL-E"),
    ("synthetic", "Synthetic mix"),
)


@dataclass(frozen=True)
class Theme:
    name: str
    surface: str
    ink: str
    ink2: str
    grid: str
    axis: str
    border: str
    ctok_rs: str
    ctok: str
    ramp: tuple[str, str, str]
    good: str
    success_text: str
    check_wash: str
    box_wash: str


THEMES: dict[str, Theme] = {
    "light": Theme(
        name="light",
        surface="#ffffff",
        ink="#191919",
        ink2="#666666",
        grid="#e7e7e7",
        axis="#c2c2c2",
        border="#e3e3e3",
        ctok_rs="#257de0",
        ctok="#f47230",
        ramp=("#84b9f3", "#2370cd", "#0e3d7e"),
        good="#0aac23",
        success_text="#006c10",
        check_wash="#e8f6ea",
        box_wash="#f5f7fa",
    ),
    "dark": Theme(
        name="dark",
        surface="#0d1117",
        ink="#efefef",
        ink2="#9c9c9c",
        grid="#262c36",
        axis="#474747",
        border="#30363d",
        ctok_rs="#338ced",
        ctok="#e76624",
        ramp=("#9dc8f7", "#519ced", "#1b64be"),
        good="#0aac23",
        success_text="#53c556",
        check_wash="#12261a",
        box_wash="#161b22",
    ),
}


def resolve_repo_path(raw: str | Path) -> Path:
    """Resolve a path relative to the repository root unless already absolute."""
    path = Path(raw)
    return path if path.is_absolute() else REPO_ROOT / path


def find_default_inputs(results_dir: Path) -> tuple[Path, Path]:
    """Locate the latest benchmark JSON and parity JSON in benchmarks/results."""
    bench_files = sorted(p for p in results_dir.glob("*.json") if not p.name.startswith("parity-"))
    parity_files = sorted(results_dir.glob("parity-*.json"))
    if not bench_files:
        raise FileNotFoundError(f"No benchmark JSON found in {results_dir}")
    if not parity_files:
        raise FileNotFoundError(f"No parity-*.json found in {results_dir}")
    return bench_files[-1], parity_files[-1]


def build_rc_params(theme: Theme) -> dict[str, Any]:
    """Return deterministic, theme-aware matplotlib rcParams."""
    return {
        "svg.fonttype": "none",
        "svg.hashsalt": "ctok-rs-bench",
        "font.size": 10.0,
        "text.color": theme.ink,
        "axes.labelcolor": theme.ink,
        "axes.edgecolor": theme.axis,
        "axes.linewidth": 0.75,
        "axes.unicode_minus": False,
        "xtick.color": theme.axis,
        "ytick.color": theme.axis,
        "xtick.labelcolor": theme.ink2,
        "ytick.labelcolor": theme.ink,
        "grid.color": theme.grid,
        "grid.linewidth": 0.7,
        "grid.linestyle": "-",
    }


def new_card_figure(height_in: float, theme: Theme) -> Figure:
    """Create a transparent figure containing a rounded-corner card patch."""
    fig = plt.figure(figsize=(FIG_WIDTH_IN, height_in))
    fig.patch.set_alpha(0.0)
    inset_x = 0.015 / FIG_WIDTH_IN
    inset_y = 0.015 / height_in
    r_in = CARD_RADIUS_PT / PT_PER_IN
    card = FancyBboxPatch(
        (inset_x, inset_y),
        1.0 - 2.0 * inset_x,
        1.0 - 2.0 * inset_y,
        boxstyle=f"round,pad=0,rounding_size={r_in / FIG_WIDTH_IN}",
        mutation_aspect=FIG_WIDTH_IN / height_in,
        transform=fig.transFigure,
        facecolor=theme.surface,
        edgecolor=theme.border,
        linewidth=0.8,
        zorder=-10,
    )
    fig.patches.append(card)
    return fig


def add_header(
    fig: Figure,
    height_in: float,
    theme: Theme,
    title: str,
    subtitle: str | None = None,
) -> None:
    """Place left-aligned title and optional subtitle at the card's top padding."""
    left_x = 0.28 / FIG_WIDTH_IN
    title_y = 1.0 - 0.18 / height_in
    fig.text(
        left_x,
        title_y,
        title,
        fontsize=12.5,
        fontweight="semibold",
        color=theme.ink,
        ha="left",
        va="top",
    )
    if subtitle:
        sub_y = 1.0 - 0.44 / height_in
        fig.text(
            left_x,
            sub_y,
            subtitle,
            fontsize=9.5,
            color=theme.ink2,
            ha="left",
            va="top",
            linespacing=1.32,
        )


def style_axes_clean(ax: Axes, theme: Theme) -> None:
    """Apply recessive spines, transparent axes facecolor, and hairline ticks."""
    ax.set_facecolor("none")
    ax.spines["top"].set_visible(False)
    ax.spines["right"].set_visible(False)
    ax.spines["left"].set_color(theme.axis)
    ax.spines["bottom"].set_color(theme.axis)
    ax.tick_params(axis="x", colors=theme.axis, labelcolor=theme.ink2, labelsize=9.5, length=3.5)
    ax.tick_params(axis="y", colors=theme.axis, labelcolor=theme.ink, labelsize=10.0, length=0)


def draw_rounded_hbar(
    ax: Axes,
    y_center: float,
    width: float,
    height: float,
    color: str,
    zorder: int = 3,
) -> None:
    """Draw a horizontal bar with square baseline at x=0 and rounded right corners."""
    if width <= 0:
        return
    x0, x1 = 0.0, float(width)
    y0, y1 = y_center - height / 2.0, y_center + height / 2.0
    fig = ax.figure
    bbox = ax.get_position()
    ax_w_pt = bbox.width * fig.get_figwidth() * PT_PER_IN
    ax_h_pt = bbox.height * fig.get_figheight() * PT_PER_IN
    xlim = ax.get_xlim()
    ylim = ax.get_ylim()
    x_span = abs(xlim[1] - xlim[0])
    y_span = abs(ylim[1] - ylim[0])
    rx = min(BAR_RADIUS_PT * x_span / ax_w_pt, x1 * 0.45)
    ry = min(BAR_RADIUS_PT * y_span / ax_h_pt, height * 0.48)
    # Bezier handle factor k=0.5522847 approximates a quarter-circle arc.
    k = 0.5522847
    verts = [
        (x0, y0),
        (x1 - rx, y0),
        (x1 - rx + k * rx, y0),
        (x1, y0 + ry - k * ry),
        (x1, y0 + ry),
        (x1, y1 - ry),
        (x1, y1 - ry + k * ry),
        (x1 - rx + k * rx, y1),
        (x1 - rx, y1),
        (x0, y1),
        (x0, y0),
    ]
    codes = [
        MplPath.MOVETO,
        MplPath.LINETO,
        MplPath.CURVE4,
        MplPath.CURVE4,
        MplPath.CURVE4,
        MplPath.LINETO,
        MplPath.CURVE4,
        MplPath.CURVE4,
        MplPath.CURVE4,
        MplPath.LINETO,
        MplPath.CLOSEPOLY,
    ]
    patch = PathPatch(
        MplPath(verts, codes),
        facecolor=color,
        edgecolor="none",
        linewidth=0,
        zorder=zorder,
    )
    ax.add_patch(patch)


def postprocess_svg(svg_text: str) -> str:
    """Replace matplotlib font stacks with the generic system-ui stack."""
    cleaned = re.sub(
        r"font-family:\s*[^;\"]+",
        f"font-family: {GENERIC_FONT_STACK}",
        svg_text,
    )
    cleaned = re.sub(
        r"(font:\s*(?:[^;\"']+?\s+)?\d+(?:\.\d+)?(?:px|pt)\s+)[^;\"]+",
        rf"\1{GENERIC_FONT_STACK}",
        cleaned,
    )
    return cleaned


def save_svg(fig: Figure, path: Path) -> None:
    """Render figure to deterministic SVG, post-process fonts, and write to disk."""
    from io import StringIO

    buf = StringIO()
    fig.savefig(
        buf,
        format="svg",
        transparent=True,
        metadata={"Date": None, "Creator": None},
    )
    plt.close(fig)
    svg_text = postprocess_svg(buf.getvalue())
    path.write_text(svg_text, encoding="utf-8")
    print(path)


def format_m_chars(val_m: float) -> str:
    """Format million-chars/sec values cleanly (e.g. 14.7, 0.32)."""
    return f"{val_m:.1f}" if val_m >= 1.0 else f"{val_m:.2f}"


def plot_throughput(bench: dict[str, Any], theme: Theme, out_path: Path) -> None:
    """Render horizontal grouped throughput bars for version 3.0."""
    rows_by_name = {r["dataset"]: r for r in bench["results"]["3.0"]}
    labels = [label for _, label in CORPUS_ORDER]
    rs_vals = [rows_by_name[k]["ctok_rs_batch_chars_per_sec"] / 1e6 for k, _ in CORPUS_ORDER]
    ct_vals = [rows_by_name[k]["ctok_chars_per_sec"] / 1e6 for k, _ in CORPUS_ORDER]

    lo_m = round(min(rs_vals))
    hi_m = round(max(rs_vals))
    title = f"Throughput: ctok-rs counts {lo_m}-{hi_m} million characters per second"
    subtitle = (
        "Claude 3 to Opus 4.6 family (version 3.0), single thread, higher is better.\n"
        "Other versions: see the tables below the chart."
    )

    height_in = 3.85
    with plt.rc_context(build_rc_params(theme)):
        fig = new_card_figure(height_in, theme)
        add_header(fig, height_in, theme, title, subtitle)

        ax = fig.add_axes(
            [1.70 / FIG_WIDTH_IN, 0.62 / height_in, 6.38 / FIG_WIDTH_IN, 2.08 / height_in]
        )
        style_axes_clean(ax, theme)
        xmax = max(max(rs_vals), max(ct_vals)) * 1.15  # room for the value labels
        tick_step = 5 if xmax <= 40 else 10
        ax.set_xlim(0, xmax)
        ax.set_ylim(-0.6, len(CORPUS_ORDER) - 0.4)
        ax.invert_yaxis()
        ax.set_xticks(list(range(0, int(xmax) + 1, tick_step)))
        ax.set_yticks(range(len(CORPUS_ORDER)))
        ax.set_yticklabels(labels)
        ax.set_xlabel("million characters per second", fontsize=9.5, color=theme.ink2, labelpad=6)
        ax.xaxis.grid(True, zorder=0)
        ax.set_axisbelow(True)

        bar_h = 0.30
        gap = 0.06  # ~2px surface gap between pair bars
        offset = (bar_h + gap) / 2.0
        for idx, (rs_v, ct_v) in enumerate(zip(rs_vals, ct_vals)):
            draw_rounded_hbar(ax, idx - offset, rs_v, bar_h, theme.ctok_rs)
            draw_rounded_hbar(ax, idx + offset, ct_v, bar_h, theme.ctok)
            ax.text(
                rs_v + 0.35,
                idx - offset,
                format_m_chars(rs_v),
                fontsize=9.5,
                color=theme.ink,
                va="center",
                ha="left",
            )
            ax.text(
                ct_v + 0.35,
                idx + offset,
                format_m_chars(ct_v),
                fontsize=9.5,
                color=theme.ink,
                va="center",
                ha="left",
            )

        handles = [
            Rectangle((0, 0), 1, 1, facecolor=theme.ctok_rs, edgecolor="none", label="ctok-rs"),
            Rectangle((0, 0), 1, 1, facecolor=theme.ctok, edgecolor="none", label="ctok 1.4.0"),
        ]
        leg = ax.legend(
            handles=handles,
            loc="lower right",
            bbox_to_anchor=(1.0, 1.03),
            ncol=2,
            frameon=False,
            fontsize=9.5,
            handlelength=1.1,
            handleheight=0.8,
            columnspacing=1.4,
        )
        for txt in leg.get_texts():
            txt.set_color(theme.ink)

        save_svg(fig, out_path)


def plot_speedup(bench: dict[str, Any], theme: Theme, out_path: Path) -> None:
    """Render Cleveland dot plot of speedup across versions 3.0, 4.7, and 4.8."""
    versions = [("3.0", "v3.0", "o", 9.0), ("4.7", "v4.7", "D", 8.0), ("4.8", "v4.8", "s", 8.5)]
    labels = [label for _, label in CORPUS_ORDER]

    points: list[tuple[int, str, float]] = []
    for ver, _, _, _ in versions:
        by_ds = {r["dataset"]: r["speedup"] for r in bench["results"][ver]}
        for row_idx, (key, _) in enumerate(CORPUS_ORDER):
            points.append((row_idx, ver, float(by_ds[key])))

    min_pt = min(points, key=lambda p: p[2])
    max_pt = max(points, key=lambda p: p[2])
    title = f"{min_pt[2]:.0f}\u00d7 to {max_pt[2]:.0f}\u00d7 faster than ctok"
    subtitle = (
        "Per-corpus speedup of ctok-rs over ctok 1.4.0, by token-count version.\n"
        "Single thread, higher is better."
    )

    height_in = 3.60
    with plt.rc_context(build_rc_params(theme)):
        fig = new_card_figure(height_in, theme)
        add_header(fig, height_in, theme, title, subtitle)

        ax = fig.add_axes(
            [1.70 / FIG_WIDTH_IN, 0.50 / height_in, 6.38 / FIG_WIDTH_IN, 1.98 / height_in]
        )
        style_axes_clean(ax, theme)
        # Dot plot: a non-zero baseline is fine and keeps the overlapping dots apart.
        lo = max(0, int(math.floor((min_pt[2] - 6) / 10.0)) * 10)
        hi = int(math.ceil((max_pt[2] + 5) / 10.0)) * 10
        step = 10 if hi - lo <= 80 else 20
        ax.set_xlim(lo, hi)
        ax.set_ylim(-0.6, len(CORPUS_ORDER) - 0.4)
        ax.invert_yaxis()
        ticks = list(range(lo + step, hi, step))
        ax.set_xticks(ticks)
        ax.set_xticklabels([f"{t}\u00d7" for t in ticks])
        ax.set_yticks(range(len(CORPUS_ORDER)))
        ax.set_yticklabels(labels)
        ax.xaxis.grid(True, zorder=0)
        ax.set_axisbelow(True)

        for row_idx, (key, _) in enumerate(CORPUS_ORDER):
            row_vals = [
                float(next(r["speedup"] for r in bench["results"][v] if r["dataset"] == key))
                for v, _, _, _ in versions
            ]
            ax.plot(
                [min(row_vals), max(row_vals)],
                [row_idx, row_idx],
                color=theme.axis,
                linewidth=1.3,
                zorder=2,
            )

        for (ver, _, marker, msize), color in zip(versions, theme.ramp):
            by_ds = {r["dataset"]: r["speedup"] for r in bench["results"][ver]}
            xs = [float(by_ds[k]) for k, _ in CORPUS_ORDER]
            ys = list(range(len(CORPUS_ORDER)))
            ax.plot(
                xs,
                ys,
                linestyle="none",
                marker=marker,
                markersize=msize,
                markerfacecolor=color,
                markeredgecolor=theme.surface,
                markeredgewidth=1.5,
                zorder=4,
            )

        # Label only global min and max dots to avoid crowding close markers.
        min_x_off = -1.8 if min_pt[2] > 10 else 1.8
        min_ha = "right" if min_pt[2] > 10 else "left"
        ax.text(
            min_pt[2] + min_x_off,
            min_pt[0],
            f"{min_pt[2]:.0f}\u00d7",
            fontsize=9.5,
            fontweight="semibold",
            color=theme.ink,
            va="center",
            ha=min_ha,
        )
        max_x_off = 1.8 if max_pt[2] + 8 < hi else -1.8  # right of the dot while the axis has room
        max_ha = "left" if max_pt[2] + 8 < hi else "right"
        ax.text(
            max_pt[2] + max_x_off,
            max_pt[0],
            f"{max_pt[2]:.0f}\u00d7",
            fontsize=9.5,
            fontweight="semibold",
            color=theme.ink,
            va="center",
            ha=max_ha,
        )

        handles = [
            Line2D(
                [0],
                [0],
                linestyle="none",
                marker=marker,
                markersize=msize,
                markerfacecolor=color,
                markeredgecolor=theme.surface,
                markeredgewidth=1.5,
                label=vlabel,
            )
            for (_, vlabel, marker, msize), color in zip(versions, theme.ramp)
        ]
        leg = ax.legend(
            handles=handles,
            loc="lower right",
            bbox_to_anchor=(1.0, 1.03),
            ncol=3,
            frameon=False,
            fontsize=9.5,
            handletextpad=0.4,
            columnspacing=1.2,
        )
        for txt in leg.get_texts():
            txt.set_color(theme.ink)

        save_svg(fig, out_path)


def plot_resources(bench: dict[str, Any], theme: Theme, out_path: Path) -> None:
    """Render side-by-side small multiples for cold start and peak memory."""
    hw = bench["hardware"]
    rs_sum = bench["summary"]["ctok_rs"]
    ct_sum = bench["summary"]["ctok"]

    rs_cold_ms = rs_sum["cold_start_seconds"] * 1000.0
    ct_cold_ms = ct_sum["cold_start_seconds"] * 1000.0
    rs_peak = rs_sum["peak_rss_mib"]
    ct_peak = ct_sum["peak_rss_mib"]
    rs_idle = rs_sum["idle_rss_mib"]
    ct_idle = ct_sum["idle_rss_mib"]

    cold_ratio = ct_cold_ms / rs_cold_ms
    mem_ratio = ct_peak / rs_peak
    title = f"Cold start {cold_ratio:.1f}\u00d7 faster, peak memory {mem_ratio:.1f}\u00d7 lower"
    subtitle = (
        f"ctok-rs {hw['ctok_rs_version']} vs ctok {hw['ctok_version']}, lower is better. "
        f"Idle memory is equal ({rs_idle:.1f} vs {ct_idle:.1f} MiB)."
    )

    height_in = 2.75
    with plt.rc_context(build_rc_params(theme)):
        fig = new_card_figure(height_in, theme)
        add_header(fig, height_in, theme, title, subtitle)

        panel_y = 0.60 / height_in
        panel_h = 1.10 / height_in
        panel_w = 3.22 / FIG_WIDTH_IN
        ax_l = fig.add_axes([1.02 / FIG_WIDTH_IN, panel_y, panel_w, panel_h])
        ax_r = fig.add_axes([4.82 / FIG_WIDTH_IN, panel_y, panel_w, panel_h])

        panels = [
            (
                ax_l,
                "Cold start (import + first count)",
                [rs_cold_ms, ct_cold_ms],
                [f"{rs_cold_ms:.0f} ms", f"{ct_cold_ms:.0f} ms"],
                450.0,
                [0, 100, 200, 300, 400],
                "ms",
                True,
            ),
            (
                ax_r,
                "Peak memory on the UDHR corpus",
                [rs_peak, ct_peak],
                [f"{rs_peak:.1f} MiB", f"{ct_peak:.1f} MiB"],
                130.0,
                [0, 25, 50, 75, 100],
                "MiB",
                False,
            ),
        ]

        for ax, heading, vals, val_labels, xmax, ticks, unit, show_ylabels in panels:
            style_axes_clean(ax, theme)
            ax.set_xlim(0, xmax)
            ax.set_ylim(-0.55, 1.55)
            ax.invert_yaxis()
            ax.set_xticks(ticks)
            ax.set_yticks([0, 1])
            ax.set_yticklabels(["ctok-rs", "ctok"] if show_ylabels else ["", ""])
            ax.set_xlabel(unit, fontsize=9.5, color=theme.ink2, labelpad=5)
            ax.xaxis.grid(True, zorder=0)
            ax.set_axisbelow(True)
            ax.text(
                0.0,
                1.08,
                heading,
                transform=ax.transAxes,
                fontsize=10.0,
                fontweight="semibold",
                color=theme.ink,
                ha="left",
                va="bottom",
            )
            bar_h = 0.42
            draw_rounded_hbar(ax, 0.0, vals[0], bar_h, theme.ctok_rs)
            draw_rounded_hbar(ax, 1.0, vals[1], bar_h, theme.ctok)
            pad = xmax * 0.025
            for y_pos, val, vlabel in zip([0.0, 1.0], vals, val_labels):
                ax.text(
                    val + pad,
                    y_pos,
                    vlabel,
                    fontsize=9.5,
                    color=theme.ink,
                    va="center",
                    ha="left",
                )

        handles = [
            Rectangle((0, 0), 1, 1, facecolor=theme.ctok_rs, edgecolor="none", label="ctok-rs"),
            Rectangle((0, 0), 1, 1, facecolor=theme.ctok, edgecolor="none", label="ctok 1.4.0"),
        ]
        leg = fig.legend(
            handles=handles,
            loc="upper right",
            bbox_to_anchor=(1.0 - 0.28 / FIG_WIDTH_IN, 1.0 - 0.16 / height_in),
            ncol=2,
            frameon=False,
            fontsize=9.5,
            handlelength=1.1,
            handleheight=0.8,
            columnspacing=1.4,
        )
        for txt in leg.get_texts():
            txt.set_color(theme.ink)

        save_svg(fig, out_path)


def draw_check_tile(
    ax: Axes,
    cx: float,
    cy: float,
    w: float,
    h: float,
    label: str,
    passed: bool,
    theme: Theme,
) -> None:
    """Draw a rounded wash tile with a vector checkmark (if passed) and ink label."""
    fill = theme.check_wash if passed else theme.box_wash
    tile = FancyBboxPatch(
        (cx - w / 2.0, cy - h / 2.0),
        w,
        h,
        boxstyle="round,pad=0,rounding_size=3.5",
        facecolor=fill,
        edgecolor=theme.border if not passed else "none",
        linewidth=0.75 if not passed else 0,
        zorder=2,
    )
    ax.add_patch(tile)
    if passed:
        # Place check mark left of text with balanced horizontal padding.
        text_est = max(len(label) * 5.2, 8.0)
        group_w = 10.0 + 5.0 + text_est
        icon_x = cx - group_w / 2.0
        check_verts = [
            (icon_x, cy + 0.5),
            (icon_x + 3.0, cy + 3.5),
            (icon_x + 8.5, cy - 3.2),
        ]
        check_path = MplPath(check_verts, [MplPath.MOVETO, MplPath.LINETO, MplPath.LINETO])
        ax.add_patch(
            PathPatch(
                check_path,
                facecolor="none",
                edgecolor=theme.good,
                linewidth=1.8,
                capstyle="round",
                joinstyle="round",
                zorder=3,
            )
        )
        ax.text(
            icon_x + 13.5,
            cy + 0.4,
            label,
            fontsize=9.5,
            color=theme.ink,
            ha="left",
            va="center",
            zorder=3,
        )
    else:
        ax.text(
            cx,
            cy + 0.4,
            label,
            fontsize=9.5,
            fontweight="semibold",
            color=theme.ink,
            ha="center",
            va="center",
            zorder=3,
        )


def plot_accuracy(parity: dict[str, Any], theme: Theme, out_path: Path) -> None:
    """Render parity mismatch matrix and recorded count_tokens verification matrix."""
    mismatches = parity["mismatches"]
    recorded = parity["recorded"]
    mm_versions = parity["versions"]
    rec_versions = [v for v in ("v3", "v4.7") if all(v in r for r in recorded)]

    total_texts = sum(int(r["texts"]) for r in mismatches)
    total_mismatches = sum(int(r[v]) for r in mismatches for v in mm_versions)
    if total_mismatches == 0:
        title = f"0 mismatches across {total_texts:,} texts in every family"
    else:
        title = f"{total_mismatches:,} mismatches across {total_texts:,} texts"
    subtitle = (
        "Every check ran against upstream ctok 1.4.0 on all three families;\n"
        "recorded values are upstream's published count_tokens results."
    )

    height_in = 5.75
    w_pt = FIG_WIDTH_IN * PT_PER_IN
    h_pt = height_in * PT_PER_IN

    with plt.rc_context(build_rc_params(theme)):
        fig = new_card_figure(height_in, theme)
        add_header(fig, height_in, theme, title, subtitle)

        ax = fig.add_axes([0.0, 0.0, 1.0, 1.0])
        ax.set_facecolor("none")
        ax.set_xlim(0.0, w_pt)
        ax.set_ylim(h_pt, 0.0)
        ax.axis("off")

        left_x = 20.0
        col_xs = [322.0, 428.0, 534.0]
        right_edge = 584.0

        # Block A: mismatches against ctok 1.4.0
        y_a_hdr = 74.0
        ax.text(
            left_x,
            y_a_hdr,
            "Mismatches against ctok 1.4.0",
            fontsize=10.5,
            fontweight="semibold",
            color=theme.ink,
            ha="left",
            va="center",
        )
        for cx, ver in zip(col_xs, mm_versions):
            ax.text(
                cx,
                y_a_hdr,
                ver,
                fontsize=9.5,
                fontweight="semibold",
                color=theme.ink2,
                ha="center",
                va="center",
            )
        ax.plot([left_x, right_edge], [85.0, 85.0], color=theme.axis, linewidth=0.75)

        row_h_a = 30.0
        y_a_start = 89.0
        for idx, row in enumerate(mismatches):
            y_top = y_a_start + idx * row_h_a
            cy = y_top + row_h_a / 2.0
            ax.text(
                left_x,
                y_top + 9.5,
                row["dataset"],
                fontsize=9.5,
                color=theme.ink,
                ha="left",
                va="center",
            )
            ax.text(
                left_x,
                y_top + 21.5,
                f"{int(row['texts']):,} texts",
                fontsize=9.0,
                color=theme.ink2,
                ha="left",
                va="center",
            )
            for cx, ver in zip(col_xs, mm_versions):
                val = int(row[ver])
                draw_check_tile(ax, cx, cy, 80.0, 21.0, f"{val:,}", val == 0, theme)
            if idx < len(mismatches) - 1:
                y_sep = y_top + row_h_a
                ax.plot([left_x, right_edge], [y_sep, y_sep], color=theme.grid, linewidth=0.6)

        # Block B: recorded upstream count_tokens matches
        y_b_hdr = y_a_start + len(mismatches) * row_h_a + 18.0
        ax.text(
            left_x,
            y_b_hdr,
            "Exact match with recorded count_tokens values",
            fontsize=10.5,
            fontweight="semibold",
            color=theme.ink,
            ha="left",
            va="center",
        )
        for cx, ver in zip(col_xs, rec_versions):
            ax.text(
                cx,
                y_b_hdr,
                ver,
                fontsize=9.5,
                fontweight="semibold",
                color=theme.ink2,
                ha="center",
                va="center",
            )
        y_b_rule = y_b_hdr + 11.0
        ax.plot([left_x, right_edge], [y_b_rule, y_b_rule], color=theme.axis, linewidth=0.75)

        row_h_b = 25.0
        y_b_start = y_b_rule + 4.0
        for idx, row in enumerate(recorded):
            y_top = y_b_start + idx * row_h_b
            cy = y_top + row_h_b / 2.0
            docs = int(row["documents"])
            ax.text(
                left_x,
                cy,
                row["dataset"],
                fontsize=9.5,
                color=theme.ink,
                ha="left",
                va="center",
            )
            for cx, ver in zip(col_xs, rec_versions):
                matched = int(row[ver])
                draw_check_tile(
                    ax,
                    cx,
                    cy,
                    96.0,
                    19.0,
                    f"{matched:,} / {docs:,}",
                    matched == docs,
                    theme,
                )
            if idx < len(recorded) - 1:
                y_sep = y_top + row_h_b
                ax.plot([left_x, right_edge], [y_sep, y_sep], color=theme.grid, linewidth=0.6)

        save_svg(fig, out_path)


def plot_pipeline(theme: Theme, out_path: Path) -> None:
    """Render the horizontal token-counting pipeline flow diagram."""
    height_in = 1.65
    w_pt = FIG_WIDTH_IN * PT_PER_IN
    h_pt = height_in * PT_PER_IN

    with plt.rc_context(build_rc_params(theme)):
        fig = new_card_figure(height_in, theme)
        add_header(fig, height_in, theme, "How a count is computed")

        ax = fig.add_axes([0.0, 0.0, 1.0, 1.0])
        ax.set_facecolor("none")
        ax.set_xlim(0.0, w_pt)
        ax.set_ylim(h_pt, 0.0)
        ax.axis("off")

        nodes: list[tuple[float, float, float, str, str | None, bool]] = [
            (18.0, 40.0, 34.0, "Text", None, False),
            (
                72.0,
                174.0,
                56.0,
                "1. Normalize + mark stream",
                "NFC, case marks, word boundaries",
                True,
            ),
            (260.0, 118.0, 56.0, "2. Reverse trie", "48,813 / 15,283 pieces", True),
            (392.0, 106.0, 56.0, "3. Min-cost tiling", "DP + frame overhead", True),
            (512.0, 74.0, 34.0, "Token count", None, False),
        ]

        cy = 74.0
        for x, w, h, line1, line2, accented in nodes:
            y0 = cy - h / 2.0
            box = FancyBboxPatch(
                (x, y0),
                w,
                h,
                boxstyle="round,pad=0,rounding_size=4.5",
                facecolor=theme.box_wash,
                edgecolor=theme.border,
                linewidth=0.8,
                zorder=2,
            )
            ax.add_patch(box)
            if accented:
                accent = Rectangle(
                    (x, y0),
                    w,
                    3.0,
                    facecolor=theme.ctok_rs,
                    edgecolor="none",
                    zorder=3,
                )
                ax.add_patch(accent)
                accent.set_clip_path(box)

            cx = x + w / 2.0
            if line2 is None:
                ax.text(
                    cx,
                    cy + 0.5,
                    line1,
                    fontsize=9.5,
                    fontweight="semibold",
                    color=theme.ink,
                    ha="center",
                    va="center",
                    zorder=4,
                )
            else:
                ax.text(
                    cx,
                    cy - 8.0,
                    line1,
                    fontsize=9.5,
                    fontweight="semibold",
                    color=theme.ink,
                    ha="center",
                    va="center",
                    zorder=4,
                )
                ax.text(
                    cx,
                    cy + 10.5,
                    line2,
                    fontsize=9.0,
                    color=theme.ink2,
                    ha="center",
                    va="center",
                    zorder=4,
                )

        for left_node, right_node in zip(nodes, nodes[1:]):
            x_start = left_node[0] + left_node[1] + 2.0
            x_end = right_node[0] - 2.0
            arrow = FancyArrowPatch(
                (x_start, cy),
                (x_end, cy),
                arrowstyle="-|>,head_length=3.8,head_width=2.6",
                color=theme.ink2,
                linewidth=1.1,
                zorder=3,
            )
            ax.add_patch(arrow)

        save_svg(fig, out_path)


def parse_args() -> argparse.Namespace:
    """Parse CLI arguments."""
    parser = argparse.ArgumentParser(
        description="Generate GitHub-ready SVG charts from ctok-rs benchmark JSONs.",
    )
    parser.add_argument(
        "--results",
        type=str,
        default=None,
        help="Path to benchmark JSON (relative to repo root or absolute).",
    )
    parser.add_argument(
        "--parity",
        type=str,
        default=None,
        help="Path to parity JSON (relative to repo root or absolute).",
    )
    parser.add_argument(
        "--out",
        type=str,
        default="docs/img",
        help="Output directory for SVG files (default: docs/img).",
    )
    return parser.parse_args()


def main() -> None:
    args = parse_args()
    default_results, default_parity = find_default_inputs(REPO_ROOT / "benchmarks" / "results")
    results_path = resolve_repo_path(args.results) if args.results else default_results
    parity_path = resolve_repo_path(args.parity) if args.parity else default_parity
    out_dir = resolve_repo_path(args.out)
    out_dir.mkdir(parents=True, exist_ok=True)

    bench = json.loads(results_path.read_text(encoding="utf-8"))
    parity = json.loads(parity_path.read_text(encoding="utf-8"))

    for variant, theme in THEMES.items():
        plot_throughput(bench, theme, out_dir / f"throughput-{variant}.svg")
        plot_speedup(bench, theme, out_dir / f"speedup-{variant}.svg")
        plot_resources(bench, theme, out_dir / f"resources-{variant}.svg")
        plot_accuracy(parity, theme, out_dir / f"accuracy-{variant}.svg")
        plot_pipeline(theme, out_dir / f"pipeline-{variant}.svg")


if __name__ == "__main__":
    main()
