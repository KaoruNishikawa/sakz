"""Surfaces with the Python API: the same figure as `surface.rs`.

The plots turn slowly when the SVG output is opened in a browser.
Run with `uv run python examples/surface.py`.
"""

from __future__ import annotations

from pathlib import Path

import numpy as np

import sakz

OUTPUT = Path(__file__).parent / "output"


def ripple(x: np.ndarray, y: np.ndarray) -> np.ndarray:
    r = np.hypot(x, y)
    heights: np.ndarray = np.cos(2 * r) * np.exp(-(r**2) / 8)
    return heights


def hills(x: np.ndarray, y: np.ndarray) -> np.ndarray:
    return np.exp(-((x + 1) ** 2 + (y - 0.5) ** 2) / 1.5) - 0.6 * np.exp(
        -((x - 1.2) ** 2 + (y + 0.8) ** 2)
    )


def main() -> None:
    fig, axs = sakz.subplots(2, 2, size=(12, 9))
    (shaded, colored), (edged, bands) = axs
    fig.set_title("sakz surfaces", fontsize=16)

    # Shaded by how much each face turns away from the light; z has a row
    # for each y
    x = np.linspace(-3, 3, 30)
    shaded.surface(x, x, ripple(*np.meshgrid(x, x)))
    shaded.set_title("A shaded surface")

    surface = colored.surface(x, x, hills(*np.meshgrid(x, x)), colormap="coolwarm")
    fig.colorbar(surface, label="height")
    colored.set_title("Colored by height")

    coarse = np.linspace(-3, 3, 13)
    z = hills(*np.meshgrid(coarse, coarse))
    edged.surface(coarse, coarse, z, colormap="viridis")
    # A mesh over the same grid draws the edges of the faces
    edged.mesh(coarse, coarse, z, color="black", linewidth=0.4)
    edged.set_title("With a mesh over it")

    # Each band lies flat halfway between its levels
    fine = np.linspace(-3, 3, 60)
    filled = bands.contour3d(fine, fine, hills(*np.meshgrid(fine, fine)), levels=10,
                             style="filled", colormap="magma")
    fig.colorbar(filled, label="height")
    bands.set_title("A filled 3D contour plot")

    for ax in (shaded, colored, edged, bands):
        ax.set_label(x="x", y="y", z="z")

    OUTPUT.mkdir(exist_ok=True)
    fig.save(OUTPUT / "surface_py.svg")
    fig.save(OUTPUT / "surface_py.png")


if __name__ == "__main__":
    main()
