"""Fast and simple plotting library, with a matplotlib-like API.

>>> import sakz
>>> fig, ax = sakz.subplots()
>>> sc = ax.scatter([1, 2, 3], [3, 1, 2], c=[0.1, 0.5, 0.9], cmap="viridis")
>>> cb = fig.colorbar(sc, label="value")
>>> fig.savefig("scatter.png")
"""

from __future__ import annotations

from typing import TYPE_CHECKING, Literal, overload

from ._sakz import Axes, Bar, Bar3D, Colorbar, Figure, Line, Scatter, preview_format

if TYPE_CHECKING:
    from ._sakz import ColorLike

__all__ = [
    "Axes",
    "Bar",
    "Bar3D",
    "Colorbar",
    "Figure",
    "Line",
    "Scatter",
    "figure",
    "preview_format",
    "subplots",
]


def figure(
    figsize: tuple[float, float] | None = None,
    dpi: float | None = None,
    facecolor: ColorLike | None = None,
) -> Figure:
    """A new figure with no axes."""
    return Figure(figsize=figsize, dpi=dpi, facecolor=facecolor)


# NOTE: The overloads match `Figure.subplots`; see there.
@overload
def subplots(
    nrows: Literal[1] = 1,
    ncols: Literal[1] = 1,
    *,
    squeeze: Literal[True] = True,
    figsize: tuple[float, float] | None = None,
    dpi: float | None = None,
) -> tuple[Figure, Axes]: ...
@overload
def subplots(
    nrows: Literal[1] = 1,
    ncols: int = ...,
    *,
    squeeze: Literal[True] = True,
    figsize: tuple[float, float] | None = None,
    dpi: float | None = None,
) -> tuple[Figure, list[Axes]]: ...
@overload
def subplots(
    nrows: int = ...,
    ncols: Literal[1] = 1,
    *,
    squeeze: Literal[True] = True,
    figsize: tuple[float, float] | None = None,
    dpi: float | None = None,
) -> tuple[Figure, list[Axes]]: ...
@overload
def subplots(
    nrows: int = 1,
    ncols: int = 1,
    *,
    squeeze: Literal[True] = True,
    figsize: tuple[float, float] | None = None,
    dpi: float | None = None,
) -> tuple[Figure, list[list[Axes]]]: ...
@overload
def subplots(
    nrows: int = 1,
    ncols: int = 1,
    *,
    squeeze: Literal[False],
    figsize: tuple[float, float] | None = None,
    dpi: float | None = None,
) -> tuple[Figure, list[list[Axes]]]: ...
@overload
def subplots(
    nrows: int = 1,
    ncols: int = 1,
    *,
    squeeze: bool = True,
    figsize: tuple[float, float] | None = None,
    dpi: float | None = None,
) -> tuple[Figure, Axes | list[Axes] | list[list[Axes]]]: ...
def subplots(
    nrows: int = 1,
    ncols: int = 1,
    *,
    squeeze: bool = True,
    figsize: tuple[float, float] | None = None,
    dpi: float | None = None,
) -> tuple[Figure, Axes | list[Axes] | list[list[Axes]]]:
    """A new figure and a grid of axes in it.

    Returns a single Axes for a 1 x 1 grid, a list for a single row or column,
    and a list of rows otherwise; with `squeeze=False`, always a list of rows.
    """
    fig = Figure(figsize=figsize, dpi=dpi)
    return fig, fig.subplots(nrows, ncols, squeeze=squeeze)
