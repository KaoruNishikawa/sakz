"""Contour plots with the Python API: the same figure as `contour.rs`.

The 3D plot turns slowly when the SVG output is opened in a browser.
Run with `uv run python examples/contour.py`.
"""

from __future__ import annotations

from pathlib import Path

import numpy as np

import sakz

OUTPUT = Path(__file__).parent / "output"


def field(x: np.ndarray, y: np.ndarray) -> np.ndarray:
    """Two hills and a hollow."""

    def bump(cx: float, cy: float, width: float) -> np.ndarray:
        return np.exp(-((x - cx) ** 2 + (y - cy) ** 2) / (2 * width**2))

    return bump(-1, 0.5, 0.8) + 0.7 * bump(1.2, -0.4, 0.6) - 0.5 * bump(0.3, 1.6, 0.5)


def main() -> None:
    x = np.linspace(-3, 3, 80)
    y = 0.75 * x
    # values has a row for each y, with a value for each x
    values = field(*np.meshgrid(x, y))

    fig, axs = sakz.subplots(2, 2, size=(12, 9))

    # Turning with CSS makes the SVG a fraction of the size, for Chromium and

    # Firefox browsers

    fig.set_animation("css")
    (lines, bands), (holed, lifted) = axs
    fig.set_title("sakz contour plots", fontsize=16)

    fig.colorbar(lines.contour(x, y, values), label="height")
    lines.set_title("Lines at round levels")

    # Lines in one color drawn over the bands, at the same levels
    levels = np.arange(-4, 11) * 0.1
    filled = bands.contour(x, y, values, levels=levels, style="filled", colormap="RdBu_r",
                           color_range=(-1, 1))
    bands.contour(x, y, values, levels=levels, color="black", linewidth=0.5)
    fig.colorbar(filled, label="height")
    bands.set_title("Bands, with lines over them")

    # Values set to NaN leave a hole
    grid_x, grid_y = np.meshgrid(x, y)
    hole = (grid_x - 1.8) ** 2 + (grid_y - 1.2) ** 2 < 0.5
    fig.colorbar(holed.contour(x, y, np.where(hole, np.nan, values), levels=12, style="filled",
                               colormap="magma"))
    holed.set_aspect("equal")
    holed.set_title("Missing values leave a hole")

    lifted.contour3d(x, y, values, levels=12, colormap="viridis")
    lifted.set_label(x="x", y="y", z="height")
    lifted.set_title("Lines lifted to their levels")

    OUTPUT.mkdir(exist_ok=True)
    fig.save(OUTPUT / "contour_py.svg")
    fig.save(OUTPUT / "contour_py.png")


if __name__ == "__main__":
    main()
