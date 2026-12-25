"""Box plots with the Python API: the same figure as `boxplot.rs`, of other
random samples.

The 3D boxes turn slowly when the SVG output is opened in a browser.
Run with `uv run python examples/boxplot.py`.
"""

from __future__ import annotations

import random
from pathlib import Path

import sakz

OUTPUT = Path(__file__).parent / "output"


def normal(n: int, mean: float, deviation: float) -> list[float]:
    return [random.gauss(mean, deviation) for _ in range(n)]


def main() -> None:
    random.seed(0)
    fig, axs = sakz.subplots(2, 2, size=(12, 10))
    # Turning with CSS makes the SVG a fraction of the size, for Chromium and
    # Firefox browsers
    fig.set_animation("css")
    (categories, lying), (groups, grid) = axs
    fig.set_title("sakz box plots", fontsize=16)
    fig.subplots_adjust(row_spacing=0.35)  # room between the rows for the x labels

    # Positions can be names of categories, as for bars
    days = ["Mon", "Tue", "Wed", "Thu", "Fri"]
    spreads = [(12, 3), (10, 2), (15, 5), (11, 2.5), (18, 6)]
    categories.boxplot(days, [normal(60, mean, deviation) for mean, deviation in spreads])
    categories.set_label(y="wait [min]")
    categories.set_title("Boxes by category")

    sizes = [normal(200, 50 + 8 * k, 10) for k in range(4)]
    lying.boxplot(["A", "B", "C", "D"], sizes, orientation="horizontal", whiskers=(5, 95),
                  color="#b0c4de", width=0.6)
    lying.set_label(x="size", y="batch")
    lying.set_title("Whiskers at the 5th and 95th percentiles")

    # Groups side by side, shifted from the positions of the groups
    doses = [1, 2, 3]
    groups.boxplot([d - 0.2 for d in doses], [normal(40, 5, 1.5) for _ in doses], width=0.35,
                   label="placebo")
    groups.boxplot([d + 0.2 for d in doses], [normal(40, 5 + 1.5 * d, 1.5) for d in doses],
                   width=0.35, label="treated")
    groups.set_label(x="dose", y="response")
    groups.legend()
    groups.set_title("Two groups side by side")

    # A set of values at each point of a grid, in rows for each y
    x, y = [0, 1, 2, 3], [0, 1, 2]
    datasets = [[normal(50, i + 2 * j, 0.5 + 0.3 * i) for i in x] for j in y]
    grid.boxplot(x, y, datasets, color="orange")
    grid.set_label(x="x", y="y", z="value")
    grid.set_title("3D boxes over a grid")

    OUTPUT.mkdir(exist_ok=True)
    fig.save(OUTPUT / "boxplot_py.svg")
    fig.save(OUTPUT / "boxplot_py.png")


if __name__ == "__main__":
    main()
