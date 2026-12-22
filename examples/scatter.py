"""Scatter plots with the Python API: the same figure as `scatter.rs`.

The 3D plots turn slowly when the SVG output is opened in a browser.
Run with `uv run python examples/scatter.py`.
"""

from __future__ import annotations

import math
import random
from pathlib import Path

import sakz

OUTPUT = Path(__file__).parent / "output"
MARKERS = "o . s D d ^ v < > p h H 8 * P X + x | _ 1 2 3 4".split()


def uniform(n: int, high: float) -> list[float]:
    return [random.uniform(0, high) for _ in range(n)]


def main() -> None:
    random.seed(0)
    fig, axs = sakz.subplots(2, 3, figsize=(15, 9))
    (cycle, log, mapped), (markers, helix, clusters) = axs
    fig.suptitle("sakz scatter plots", fontsize=16)
    fig.subplots_adjust(hspace=0.35)  # room between the rows for the x labels

    # Colors cycle through the default palette; labels go in the legend
    cycle.scatter(uniform(100, 10), uniform(100, 10), label="first")
    cycle.scatter(uniform(100, 10), uniform(100, 10), s=16, marker="s", label="second")
    cycle.set_title("Cycled colors and a legend")
    cycle.set_xlabel("x")
    cycle.set_ylabel("y")
    cycle.grid()
    cycle.legend()

    x = [10 ** (e - 1) for e in uniform(200, 4)]
    log.scatter(x, [v * v * 1e4 for v in x], marker="x", label="y = 10⁴x²")
    log.set_xscale("log")
    log.set_yscale("log")
    log.set_title("Log scales")
    log.set_xlabel("x")
    log.legend(loc="upper left")

    # Numbers as `c` are mapped to colors through the colormap
    x, y = uniform(150, 1), uniform(150, 1)
    distance = [math.hypot(a - 0.5, b - 0.5) for a, b in zip(x, y)]
    sc = mapped.scatter(
        x,
        y,
        s=[20 + 400 * d * d for d in distance],
        c=distance,
        cmap="plasma",
        alpha=0.7,
        edgecolors="black",
        linewidths=0.5,
    )
    fig.colorbar(sc, label="distance from center")
    mapped.set_title("Colors and sizes by value")
    mapped.set_aspect("equal")

    for i, marker in enumerate(MARKERS):
        markers.scatter([i % 6], [-(i // 6)], s=200, marker=marker, color="tab:blue")
    markers.set_title("Markers")
    markers.margins(0.15, 0.2)
    markers.set_axis_off()

    # With z values, the axes are 3D; in SVG output they turn
    t = [i * 0.08 for i in range(200)]
    sc = helix.scatter(
        [math.cos(v) for v in t],
        [math.sin(v) for v in t],
        t,
        c=t,
        s=20,
        cmap="viridis",
        edgecolors="none",
    )
    fig.colorbar(sc, label="height")
    helix.set_title("A 3D helix, colored by height")
    helix.set_xlabel("x")
    helix.set_ylabel("y")
    helix.set_zlabel("z")

    for center, label in [(2, "near"), (6, "far")]:
        x, y, z = ([v + center for v in uniform(60, 2)] for _ in range(3))
        clusters.scatter(x, y, z, label=label)
    clusters.set_title("3D, cycled colors and a legend")
    clusters.legend(loc="upper left")

    OUTPUT.mkdir(exist_ok=True)
    fig.savefig(OUTPUT / "scatter_py.svg")
    fig.savefig(OUTPUT / "scatter_py.png")


if __name__ == "__main__":
    main()
