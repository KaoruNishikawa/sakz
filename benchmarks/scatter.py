"""Time sakz against matplotlib on a large scatter plot, stage by stage.

Run with `uv run --group benchmark python benchmarks/scatter.py [points]`.
"""

from __future__ import annotations

import io
import sys
import timeit
from collections.abc import Callable
from typing import Any

import matplotlib

matplotlib.use("Agg")

import matplotlib.pyplot as plt  # noqa: E402
import numpy as np  # noqa: E402

import sakz  # noqa: E402

N = int(sys.argv[1]) if len(sys.argv) > 1 else 200_000
rng = np.random.default_rng(0)
X, Y, Z, C = (rng.random(N) for _ in range(4))
LISTS = [a.tolist() for a in (X, Y, Z, C)]


def best(f: Callable[[], Any], seconds: float = 2.0) -> float:
    """The fastest run, in milliseconds."""
    f()
    once = timeit.timeit(f, number=1)
    repeat = max(3, min(20, int(seconds / max(once, 1e-6))))
    return min(timeit.repeat(f, number=1, repeat=repeat)) * 1e3


def sakz_plot(data: list[Any], three_d: bool) -> sakz.Figure:
    x, y, z, c = data
    fig, ax = sakz.subplots(size=(8, 6))
    if three_d:
        ax.scatter(x, y, z, values=c, size=20, animate=False)
    else:
        ax.scatter(x, y, values=c, size=20)
    return fig


def mpl_plot(data: list[Any], three_d: bool) -> Any:
    x, y, z, c = data
    fig = plt.figure(figsize=(8, 6))
    if three_d:
        fig.add_subplot(projection="3d").scatter(x, y, z, c=c, s=20)
    else:
        fig.add_subplot().scatter(x, y, c=c, s=20)
    return fig


def save(fig: Any, fmt: str) -> None:
    if isinstance(fig, sakz.Figure):
        fig.save(io.BytesIO(), format=fmt)
    else:
        fig.savefig(io.BytesIO(), format=fmt)


def main() -> None:
    print(f"{N} points, best time in ms")
    print(f"{'':28}{'sakz':>10}{'matplotlib':>12}")
    for three_d in (False, True):
        kind = "3D" if three_d else "2D"
        rows: list[tuple[str, Callable[[], Any], Callable[[], Any]]] = [
            (
                "scatter, numpy input",
                lambda: sakz_plot([X, Y, Z, C], three_d),
                lambda: plt.close(mpl_plot([X, Y, Z, C], three_d)),
            ),
            (
                "scatter, list input",
                lambda: sakz_plot(LISTS, three_d),
                lambda: plt.close(mpl_plot(LISTS, three_d)),
            ),
        ]
        sfig, mfig = sakz_plot([X, Y, Z, C], three_d), mpl_plot([X, Y, Z, C], three_d)
        for fmt in ("svg", "png"):
            rows.append(
                (f"save {fmt}", lambda f=fmt: save(sfig, f), lambda f=fmt: save(mfig, f))
            )
        for name, s, m in rows:
            print(f"{kind} {name:<25}{best(s):>10.1f}{best(m):>12.1f}")
        plt.close(mfig)


if __name__ == "__main__":
    main()
