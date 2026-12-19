"""A 3D scatter plot with the Python API: the same figure as `scatter3d.rs`.

The SVG output turns slowly when opened in a browser, or shown in Jupyter.
Run with `uv run python examples/scatter3d.py`.
"""

from __future__ import annotations

import math
from pathlib import Path

import sakz

OUTPUT = Path(__file__).parent / "output"


def main() -> None:
    # A helix, colored by height
    t = [i * 0.08 for i in range(200)]

    fig, ax = sakz.subplots()
    sc = ax.scatter(
        [math.cos(v) for v in t],
        [math.sin(v) for v in t],
        zs=t,
        c=t,
        s=20,
        cmap="viridis",
        edgecolors="none",
    )
    fig.colorbar(sc, label="height")
    ax.set_title("3D scatter, turning in SVG")
    ax.set_xlabel("x")
    ax.set_ylabel("y")
    ax.set_zlabel("z")

    OUTPUT.mkdir(exist_ok=True)
    fig.savefig(OUTPUT / "scatter3d_py.svg")
    fig.savefig(OUTPUT / "scatter3d_py.png")


if __name__ == "__main__":
    main()
