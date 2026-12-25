"""Histograms with the Python API: the same figure as `histogram.rs`, of
other random samples.

The 3D histograms turn slowly when the SVG output is opened in a browser.
Run with `uv run python examples/histogram.py`.
"""

from __future__ import annotations

import math
import random
from pathlib import Path

import sakz

OUTPUT = Path(__file__).parent / "output"


def normal(n: int, mean: float, deviation: float) -> list[float]:
    return [random.gauss(mean, deviation) for _ in range(n)]


def main() -> None:
    random.seed(0)
    fig, axs = sakz.subplots(2, 3, size=(15, 9))
    # Turning with CSS makes the SVG a fraction of the size, for Chromium and
    # Firefox browsers
    fig.set_animation("css")
    (samples, density, joint), (logarithmic, cumulative, apart) = axs
    fig.set_title("sakz histograms", fontsize=16)
    fig.subplots_adjust(row_spacing=0.35)  # room between the rows for the x labels

    # Two samples in the same bins, see-through to show where they overlap
    before, after = normal(1000, 170, 8), normal(1000, 178, 6)
    edges = [140 + 2.5 * i for i in range(25)]
    for values, label in [(before, "before"), (after, "after")]:
        samples.histogram(values, bins=edges, alpha=0.6, edgecolor="white", label=label)
    samples.set_title("Two samples in the same bins")
    samples.set_label(x="height [cm]", y="count")
    samples.legend()

    # The area of a density is 1, as of the curve it estimates
    density.histogram(normal(2000, 0, 1), bins=30, statistic="density", style="filled",
                      alpha=0.4, edgecolor="tab:blue", label="samples")
    x = [-4 + 0.04 * i for i in range(201)]
    density.line(x, [math.exp(-v * v / 2) / math.sqrt(2 * math.pi) for v in x],
                 color="black", label=r"$\frac{1}{\sqrt{2\pi}} e^{-x^2/2}$")
    density.set_title("Density, with the curve it estimates")
    density.set_label(y="density")
    density.legend()

    # Bins of the same width on a log scale, each spanning one factor
    sizes = [10**v for v in normal(3000, 1, 0.6)]
    logarithmic.histogram(sizes, bins=25, bin_scale="log", color="tab:green", edgecolor="white")
    logarithmic.set_scale(x="log")
    logarithmic.set_label(x="file size [kB]", y="count")
    logarithmic.set_title("Bins on a log scale")

    for values, label in [(before, "before"), (after, "after")]:
        cumulative.histogram(values, bins=50, range=(140, 200), statistic="fraction",
                             cumulative=True, orientation="horizontal", style="step",
                             linewidth=1.5, label=label)
    cumulative.set_title("Cumulative steps, horizontal")
    cumulative.set_label(x="fraction at or below", y="height [cm]")
    cumulative.legend(location="lower right")

    # Points (x[k], y[k]) in a grid of bins, a bar on each bin with points in it
    x = normal(3000, 0, 1)
    y = [0.8 * v + noise for v, noise in zip(x, normal(3000, 0, 0.6))]
    bars = joint.histogram(x, y, bins=12, x_range=(-3, 3), y_range=(-3, 3), colormap="viridis")
    fig.colorbar(bars, label="count")
    joint.set_title("3D histogram of two variables")
    joint.set_label(x="x", y="y")

    # Bins set along each axis on its own, as a fraction of all
    apart.histogram(before, after, x_bins=6, y_bins=[150, 170, 175, 180, 200],
                    statistic="fraction", size=1, color="tab:orange", edgecolor="black")
    apart.set_title("Bins set along x and y apart")
    apart.set_label(x="before [cm]", y="after [cm]", z="fraction")

    OUTPUT.mkdir(exist_ok=True)
    fig.save(OUTPUT / "histogram_py.svg")
    fig.save(OUTPUT / "histogram_py.png")


if __name__ == "__main__":
    main()
