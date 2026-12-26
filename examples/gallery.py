"""The pictures at the top of the README, with the Python API: the same
figures as `gallery.rs`, of other random samples.

The 3D plots turn slowly when the SVG output is opened in a browser.
Run with `uv run python examples/gallery.py`.
"""

from __future__ import annotations

import math
import random
from pathlib import Path

import sakz

OUTPUT = Path(__file__).parent / "output"


def normal(n: int, mean: float, deviation: float) -> list[float]:
    return [random.gauss(mean, deviation) for _ in range(n)]


def plots_2d() -> sakz.Figure:
    fig, axs = sakz.subplots(2, 3, size=(15, 8.5))
    (lines, scatter, bars), (histograms, heatmap, streams) = axs
    # No figure title, so little margin; room between the rows for the x labels
    fig.subplots_adjust(left=0.06, right=0.96, bottom=0.08, top=0.95, row_spacing=0.3)

    x = [i * 4 * math.pi / 200 for i in range(201)]
    damped = [math.exp(-v / 8) for v in x]
    lines.line(x, [math.sin(v) * d for v, d in zip(x, damped)], label=r"$e^{-x/8} \sin x$")
    lines.line(x, [math.cos(v) * d for v, d in zip(x, damped)], linestyle="--",
               label=r"$e^{-x/8} \cos x$")
    lines.line(x, damped, color="gray", linestyle=":")
    lines.set_title("Lines")
    lines.set_label(x="$x$")
    lines.legend()

    x, y = normal(300, 0, 1), normal(300, 0, 1)
    points = scatter.scatter(x, y, values=[math.hypot(a, b) for a, b in zip(x, y)],
                             colormap="viridis", size=25, edgecolors="white", linewidths=0.5)
    fig.colorbar(points, label="distance")
    scatter.set_aspect("equal")
    scatter.set_title("Scatter, colored by value")

    fruits = ["apple", "banana", "cherry", "grape"]
    for i, (year, sales) in enumerate([(2024, [12, 7, 5, 9]), (2025, [14, 9, 4, 11])]):
        bars.bar(fruits, sales, width=0.4, offset=0.4 * i - 0.2, label=str(year))
    bars.set_title("Bars")
    bars.set_label(y="sales")
    bars.legend(location="upper right")

    edges = [140 + 2.5 * i for i in range(25)]
    for values, label in [(normal(1000, 170, 8), "before"), (normal(1000, 178, 6), "after")]:
        histograms.histogram(values, bins=edges, alpha=0.6, edgecolor="white", label=label)
    histograms.set_title("Histograms")
    histograms.set_label(x="height [cm]")
    histograms.legend()

    visitors = [[12, 15, 11, 18, 25], [30, 28, 33, 31, 42], [22, 19, 24, 27, 38]]
    cells = heatmap.heatmap(["Mon", "Tue", "Wed", "Thu", "Fri"], ["morning", "noon", "evening"],
                            visitors, colormap="magma", edgecolor="white", linewidth=2,
                            annotate=True)
    fig.colorbar(cells, label="visitors")
    heatmap.set_title("Heatmap, with values in the cells")

    def eddy(x: float, y: float, cx: float, cy: float, strength: float) -> tuple[float, float]:
        dx, dy = x - cx, y - cy
        r2 = dx * dx + dy * dy + 0.3
        return -strength * dy / r2, strength * dx / r2

    def flow(x: float, y: float) -> tuple[float, float]:
        """Flow past two eddies turning opposite ways."""
        (au, av), (bu, bv) = eddy(x, y, -1, 0.3, 1), eddy(x, y, 1, -0.3, -1)
        return 0.4 + au + bu, av + bv

    x = [-3 + 6 * i / 89 for i in range(90)]
    y = [-2 + 4 * j / 59 for j in range(60)]
    u = [[flow(a, b)[0] for a in x] for b in y]
    v = [[flow(a, b)[1] for a in x] for b in y]
    fig.colorbar(streams.streamplot(x, y, u, v, colormap="plasma"), label="speed")
    streams.set_title("Stream plot, colored by speed")
    return fig


def plots_3d() -> sakz.Figure:
    fig, axs = sakz.subplots(2, 3, size=(13.5, 9))
    (helix, surface, contours), (bars, boxes, heatmap) = axs
    # 3D axes are square, so a grid of them needs little margin
    fig.subplots_adjust(left=0.03, right=0.97, bottom=0.02, top=0.95, column_spacing=0.12,
                        row_spacing=0.12)

    t = [i * 6 * math.pi / 60 for i in range(61)]
    x, y = [math.cos(v) for v in t], [math.sin(v) for v in t]
    helix.line(x, y, t, color="gray", zorder=0.5)
    helix.scatter(x, y, t, values=t, colormap="viridis", size=18, edgecolors="none")
    helix.set_title("Line and scatter")

    # A ripple, with a line of the mesh every 4 points of the surface
    grid = [-3 + 6 * i / 24 for i in range(25)]
    ripple = [[math.cos(1.5 * math.hypot(u, v)) * math.exp(-(u * u + v * v) / 10) for u in grid]
              for v in grid]
    surface.surface(grid, grid, ripple, colormap="viridis")
    surface.mesh(grid, grid, ripple, strides=4, color="black", linewidth=0.4)
    surface.set_title("Surface, with a mesh")

    # Two hills and two hollows
    fine = [-3 + 6 * i / 29 for i in range(30)]
    hills = [[math.sin(u) * math.cos(v) * math.exp(-(u * u + v * v) / 8) for u in fine]
             for v in fine]
    contours.contour3d(fine, fine, hills, levels=16, colormap="plasma")
    contours.set_title("Contour lines")

    columns, rows = list(range(4)), list(range(3))
    heights = [[2 + math.sin(i / 2) * math.cos(j / 2) * 2 + j * 0.5 for i in columns] for j in rows]
    bars.bar3d(columns, rows, heights, width=0.7, depth=0.7, colormap="plasma")
    bars.set_title("Bars")

    sites = [0, 1, 2]
    samples = [[normal(50, 3 + 2 * i + j, 0.6 + 0.4 * j) for i in sites] for j in sites]
    boxes.boxplot(sites, sites, samples, color="#f28e2b")
    boxes.set_title("Box plots")

    cube = [0, 1, 2]
    values = [[[math.exp(-((i - 1) ** 2 + (j - 1) ** 2 + (k - 1) ** 2) / 2) for i in cube]
               for j in cube] for k in cube]
    heatmap.heatmap(cube, cube, cube, values, size=0.6, colormap="viridis")
    heatmap.set_title("Heatmap")
    return fig


def main() -> None:
    random.seed(0)
    OUTPUT.mkdir(exist_ok=True)
    figures = {"gallery_2d": plots_2d(), "gallery_3d": plots_3d()}
    for name, fig in figures.items():
        fig.save(OUTPUT / f"{name}_py.svg")
        fig.save(OUTPUT / f"{name}_py.png")
    # The 3D plots turn in an animated image, too
    figures["gallery_3d"].save(OUTPUT / "gallery_3d_py.avif")


if __name__ == "__main__":
    main()
