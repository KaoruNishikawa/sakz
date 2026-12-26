"""Quiver plots with the Python API: the same figure as `quiver.rs`.

The 3D plot turns slowly when the SVG output is opened in a browser, or the
AVIF output is shown. Run with `uv run python examples/quiver.py`.
"""

from __future__ import annotations

from pathlib import Path

import numpy as np

import sakz

OUTPUT = Path(__file__).parent / "output"


def flow(x: np.ndarray, y: np.ndarray) -> tuple[np.ndarray, np.ndarray]:
    """Flow past two eddies turning opposite ways."""

    def eddy(cx: float, cy: float, strength: float) -> tuple[np.ndarray, np.ndarray]:
        dx, dy = x - cx, y - cy
        r2 = dx**2 + dy**2 + 0.3
        return -strength * dy / r2, strength * dx / r2

    (au, av), (bu, bv) = eddy(-1, 0.3, 1), eddy(1, -0.3, -1)
    return 0.4 + au + bu, av + bv


def swirl(
    x: np.ndarray, y: np.ndarray, z: np.ndarray
) -> tuple[np.ndarray, np.ndarray, np.ndarray]:
    """Flow turning about the z axis while rising in the middle and sinking
    at the edges."""
    r2 = x**2 + y**2
    return -y - 0.3 * x * z, x - 0.3 * y * z, 0.8 * (1 - 1.5 * r2)


def main() -> None:
    fig, (arrows, arrows3d) = sakz.subplots(1, 2, size=(12, 5))
    fig.set_title("sakz quiver plots", fontsize=16)

    # An arrow at each point of a grid, colored by speed; the arrays may have
    # any shape, and are flattened
    x, y = np.meshgrid(np.linspace(-3, 3, 21), np.linspace(-2, 2, 15))
    fig.colorbar(arrows.quiver(x, y, *flow(x, y), colormap="viridis"), label="speed")
    arrows.set_aspect("equal")
    arrows.set_title("Arrows on a grid")

    grid = np.linspace(-1, 1, 5)
    zs, ys, xs = np.meshgrid(np.linspace(-1, 1, 3), grid, grid, indexing="ij")
    arrows3d.quiver(xs, ys, zs, *swirl(xs, ys, zs), colormap="viridis")
    arrows3d.set_title("Arrows in 3D")

    OUTPUT.mkdir(exist_ok=True)
    for suffix in ["svg", "png", "avif"]:
        fig.save(OUTPUT / f"quiver_py.{suffix}")


if __name__ == "__main__":
    main()
