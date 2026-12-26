"""Vector fields with the Python API: the same figure as `vector_field.rs`.

The 3D plots turn slowly when the SVG output is opened in a browser, or
the AVIF output is shown. Run with `uv run python examples/vector_field.py`.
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
    fig, axs = sakz.subplots(2, 2, size=(12, 10))
    (arrows, lines), (arrows3d, lines3d) = axs
    fig.set_title("sakz vector fields", fontsize=16)

    # An arrow at each point of a grid, colored by speed
    x, y = np.meshgrid(np.linspace(-3, 3, 21), np.linspace(-2, 2, 15))
    fig.colorbar(arrows.quiver(x, y, *flow(x, y), colormap="viridis"), label="speed")
    arrows.set_aspect("equal")
    arrows.set_title("Arrows on a grid")

    # u and v have a row for each y, with a value for each x
    x, y = np.linspace(-3, 3, 90), np.linspace(-2, 2, 60)
    u, v = flow(*np.meshgrid(x, y))
    fig.colorbar(lines.streamplot(x, y, u, v, density=1.2, colormap="plasma"), label="speed")
    lines.set_aspect("equal")
    lines.set_title("Lines that follow the flow")

    # With "ij" indexing and the axes in the order z, y, x, the arrays have a
    # layer for each z, a row in it for each y, and a value in the row for each x
    grid = np.linspace(-1, 1, 5)
    zs, ys, xs = np.meshgrid(np.linspace(-1, 1, 3), grid, grid, indexing="ij")
    arrows3d.quiver(xs, ys, zs, *swirl(xs, ys, zs), colormap="viridis")
    arrows3d.set_title("Arrows in 3D")

    grid = np.linspace(-1, 1, 17)
    zs, ys, xs = np.meshgrid(grid, grid, grid, indexing="ij")
    lines3d.streamplot(grid, grid, grid, *swirl(xs, ys, zs), colormap="plasma")
    lines3d.set_title("Lines that follow the flow in 3D")

    OUTPUT.mkdir(exist_ok=True)
    for suffix in ["svg", "png", "avif"]:
        fig.save(OUTPUT / f"vector_field_py.{suffix}")


if __name__ == "__main__":
    main()
