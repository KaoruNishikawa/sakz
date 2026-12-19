"""Fast and simple plotting library, with a matplotlib-like API.

>>> import sakz
>>> fig, ax = sakz.subplots()
>>> sc = ax.scatter([1, 2, 3], [3, 1, 2], c=[0.1, 0.5, 0.9], cmap="viridis")
>>> cb = fig.colorbar(sc, label="value")
>>> fig.savefig("scatter.png")
"""

from __future__ import annotations

from typing import Any

from ._sakz import Axes, Colorbar, Figure, Scatter

__all__ = ["Axes", "Colorbar", "Figure", "Scatter", "figure", "subplots"]


def figure(
    figsize: tuple[float, float] | None = None,
    dpi: float | None = None,
    facecolor: Any = None,
) -> Figure:
    """A new figure with no axes."""
    return Figure(figsize=figsize, dpi=dpi, facecolor=facecolor)


def subplots(
    nrows: int = 1,
    ncols: int = 1,
    *,
    squeeze: bool = True,
    figsize: tuple[float, float] | None = None,
    dpi: float | None = None,
) -> tuple[Figure, Any]:
    """A new figure and a grid of axes in it; see `Figure.subplots`."""
    fig = Figure(figsize=figsize, dpi=dpi)
    return fig, fig.subplots(nrows, ncols, squeeze=squeeze)
