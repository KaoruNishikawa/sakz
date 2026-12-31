"""Step plots with the Python API: the same figure as `step.rs`.

The 3D plot turns slowly when the SVG output is opened in a browser, or the
AVIF output is shown. Run with `uv run python examples/step.py`.
"""

from __future__ import annotations

from pathlib import Path
from typing import Literal

import numpy as np

import sakz

OUTPUT = Path(__file__).parent / "output"


def main() -> None:
    fig, (steps, steps3d) = sakz.subplots(1, 2, size=(12, 5))
    fig.set_title("sakz step plots", fontsize=16)

    # The same points, stepping where each `where` says, over the points
    # joined straight
    x = np.arange(14.0)
    y = np.sin(x / 2)
    lines: list[tuple[int, Literal["pre", "mid", "post"], str]] = [
        (2, "pre", "C0"),
        (1, "mid", "C1"),
        (0, "post", "C2"),
    ]
    for offset, where, color in lines:
        steps.line(x, y + offset, color="0.7", linestyle="--", marker="o", markersize=4)
        steps.step(x, y + offset, where=where, color=color, label=f"where={where!r}")
    steps.legend(location="lower left")
    steps.set_label(x="$x$", y="$y$")
    steps.set_title("Where the value changes")

    # A step plot of counts in each month, one behind another for each year;
    # z steps along the path through (x, y)
    months = np.arange(1.0, 13.0)
    for year in range(4):
        counts = 5 + 3 * np.sin((months + 2 * year) / 2) + year
        steps3d.step(months, np.full_like(months, year), counts, where="mid")
    steps3d.set_label(x="month", y="year", z="count")
    steps3d.set_title("Steps in 3D")

    OUTPUT.mkdir(exist_ok=True)
    for suffix in ["svg", "png", "avif"]:
        fig.save(OUTPUT / f"step_py.{suffix}")


if __name__ == "__main__":
    main()
