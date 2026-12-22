"""Bar plots with the Python API: the same figure as `bar.rs`.

The 3D bars turn slowly when the SVG output is opened in a browser.
Run with `uv run python examples/bar.py`.
"""

from __future__ import annotations

import math
from pathlib import Path

import sakz

OUTPUT = Path(__file__).parent / "output"

FRUITS = ["apple", "banana", "cherry", "grape"]


def main() -> None:
    fig, axs = sakz.subplots(2, 2, figsize=(12, 9))
    (grouped, stacked), (ranked, grid) = axs
    fig.suptitle("sakz bar plots", fontsize=16)

    # Bars side by side: names place the categories, offsets the series
    for i, (year, sales) in enumerate([(2024, [12, 7, 5, 9]), (2025, [14, 9, 4, 11])]):
        grouped.bar(FRUITS, sales, width=0.4, offset=0.4 * i - 0.2, label=str(year))
    grouped.set_title("Side by side")
    grouped.set_ylabel("sales")
    grouped.legend(loc="upper right")

    # Each series starts on the top of the ones below
    bottom = [0.0] * len(FRUITS)
    for region, sales in [("north", [5, 3, 2, 4]), ("south", [4, 2, 1, 3]), ("west", [3, 4, 1, 4])]:
        stacked.bar(FRUITS, sales, bottom=bottom, edgecolor="white", label=region)
        bottom = [b + s for b, s in zip(bottom, sales)]
    stacked.set_title("Stacked")
    stacked.legend()

    # Horizontal bars, a color for each
    languages = ["Rust", "Python", "C++", "Julia"]
    ranked.barh(languages, [9.1, 8.4, 6.2, 5.0], height=0.6,
                color=["tab:orange", "tab:blue", "tab:gray", "tab:purple"])
    ranked.set_title("Horizontal, a color for each bar")
    ranked.set_xlabel("score")

    # 3D bars over a grid, colored by height
    x = list(range(6))
    y = list(range(4))
    z = [[2 + math.sin(i / 2) * math.cos(j / 2) * 2 + j * 0.5 for i in x] for j in y]
    bars = grid.bar3d(x, y, z, width=0.7, depth=0.7, cmap="viridis")
    fig.colorbar(bars, label="height")
    grid.set_title("3D bars over a grid")
    grid.set_xlabel("x")
    grid.set_ylabel("y")
    grid.set_zlabel("z")

    OUTPUT.mkdir(exist_ok=True)
    fig.savefig(OUTPUT / "bar_py.svg")
    fig.savefig(OUTPUT / "bar_py.png")


if __name__ == "__main__":
    main()
