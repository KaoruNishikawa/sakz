"""Heatmaps with the Python API: the same figure as `heatmap.rs`.

The 3D heatmaps turn slowly when the SVG output is opened in a browser.
Run with `uv run python examples/heatmap.py`.
"""

from __future__ import annotations

from pathlib import Path

import numpy as np

import sakz

OUTPUT = Path(__file__).parent / "output"

MONTHS = ["Jan", "Feb", "Mar", "Apr", "May", "Jun"]
CITIES = ["Sapporo", "Tokyo", "Osaka", "Naha"]
TEMPERATURES = [
    [-3.2, -2.7, 1.1, 7.3, 13.0, 17.0],
    [5.4, 6.1, 9.4, 14.3, 18.8, 21.9],
    [6.2, 6.9, 10.0, 15.3, 20.0, 23.6],
    [17.3, 17.5, 19.1, 21.5, 24.2, 27.2],
]


def main() -> None:
    fig, axs = sakz.subplots(2, 2, size=(12, 9))
    # Turning with CSS makes the SVG a fraction of the size, for Chromium and
    # Firefox browsers
    fig.set_animation("css")
    (table, field), (cube, shell) = axs
    fig.set_title("sakz heatmaps", fontsize=16)

    # Names place the categories; values has a row for each y
    temperatures = table.heatmap(
        MONTHS, CITIES, TEMPERATURES, colormap="coolwarm", edgecolor="white", linewidth=2,
        annotate=True, decimals=1,
    )
    fig.colorbar(temperatures, label="mean temperature (°C)")
    table.set_title("Values written in their cells")

    # Drawn into pixels, so the SVG holds one image instead of 40000 cells
    x = np.linspace(-3, 3, 200)
    r = np.hypot(*np.meshgrid(x, x))
    waves = field.heatmap(x, x, np.sin(3 * r) * np.exp(-(r**2) / 6), colormap="magma",
                          rasterize=True)
    fig.colorbar(waves)
    field.set_aspect("equal")
    field.set_title("A dense field, drawn as an image")

    # values has a layer for each z, each with a row for each y
    grid = np.arange(6.0)
    z, y, x = np.meshgrid(grid, grid, grid, indexing="ij")
    density = np.exp(-((x - 2.5) ** 2 + (y - 2.5) ** 2 + (z - 2.5) ** 2) / 6)
    fig.colorbar(cube.heatmap(grid, grid, grid, density, size=0.5), label="density")
    cube.set_title("A 3D heatmap")

    # Cells set to NaN are left empty
    dense = np.where(density > 0.3, density, np.nan)
    cells = shell.heatmap(grid, grid, grid, dense, size=0.9, colormap="plasma",
                          edgecolor="black", linewidth=0.3)
    fig.colorbar(cells, label="density")
    shell.set_title("Only the cells above 0.3")
    for ax in (cube, shell):
        ax.set_label(x="x", y="y", z="z")

    OUTPUT.mkdir(exist_ok=True)
    fig.save(OUTPUT / "heatmap_py.svg")
    fig.save(OUTPUT / "heatmap_py.png")


if __name__ == "__main__":
    main()
