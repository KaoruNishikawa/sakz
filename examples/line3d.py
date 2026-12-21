"""A 3D line plot with the Python API: the same figure as `line3d.rs`.

The SVG output turns slowly when opened in a browser, or shown in Jupyter.
Run with `uv run python examples/line3d.py`.
"""

from __future__ import annotations

from pathlib import Path

import sakz

OUTPUT = Path(__file__).parent / "output"


def lorenz(
    start: tuple[float, float, float], steps: int, dt: float
) -> tuple[list[float], list[float], list[float]]:
    """Points of the Lorenz system from `start`, by Euler steps of `dt`."""
    x, y, z = start
    xs, ys, zs = [], [], []
    for _ in range(steps):
        xs.append(x)
        ys.append(y)
        zs.append(z)
        dx, dy, dz = 10.0 * (y - x), x * (28.0 - z) - y, x * y - 8.0 / 3.0 * z
        x, y, z = x + dx * dt, y + dy * dt, z + dz * dt
    return xs, ys, zs


def main() -> None:
    fig, ax = sakz.subplots(figsize=(7, 6))

    # Two paths that start 0.001 apart, and soon part ways
    for start, label in [(1.0, "from x = 1"), (1.001, "from x = 1.001")]:
        x, y, z = lorenz((start, 1.0, 1.0), 2000, 0.01)
        ax.plot(x, y, zs=z, linewidth=0.8, label=label)
    ax.set_title("The Lorenz attractor, turning in SVG")
    ax.set_xlabel("x")
    ax.set_ylabel("y")
    ax.set_zlabel("z")
    ax.legend(loc="upper left")

    OUTPUT.mkdir(exist_ok=True)
    fig.savefig(OUTPUT / "line3d_py.svg")
    fig.savefig(OUTPUT / "line3d_py.png")


if __name__ == "__main__":
    main()
