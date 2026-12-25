"""Meshes with the Python API: the same figure as `mesh.rs`.

The plots turn slowly when the SVG output is opened in a browser.
Run with `uv run python examples/mesh.py`.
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


def main() -> None:
    fig, (wireframe, thin, crossing) = sakz.subplots(1, 3, size=(15, 6))
    # Turning with CSS makes the SVG a fraction of the size, for Chromium and
    # Firefox browsers
    fig.set_animation("css")
    fig.set_title("sakz meshes", fontsize=16)

    # In the next color of the cycle, unless given; z has a row for each y
    x = np.linspace(-3, 3, 15)
    xx, yy = np.meshgrid(x, x)
    wireframe.mesh(x, x, (xx**2 - yy**2) / 9)
    wireframe.set_title("A wireframe")

    fine = np.linspace(-3, 3, 30)
    thin.mesh(fine, fine, ripple(*np.meshgrid(fine, fine)), color="#333333", linewidth=0.4)
    thin.set_title("Thin lines on a fine grid")

    # Lines of meshes hide nothing, so both show through each other
    crossing.mesh(x, x, np.exp(-(xx**2 + yy**2) / 2))
    crossing.mesh(x, x, 0.5 + 0.12 * (xx + yy), color="crimson", alpha=0.6)
    crossing.set_title("Two meshes that cross")

    for ax in (wireframe, thin, crossing):
        ax.set_label(x="x", y="y", z="z")

    OUTPUT.mkdir(exist_ok=True)
    fig.save(OUTPUT / "mesh_py.svg")
    fig.save(OUTPUT / "mesh_py.png")


if __name__ == "__main__":
    main()
