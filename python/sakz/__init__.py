"""Fast and simple plotting library, with a matplotlib-like API.

>>> import sakz
>>> fig, ax = sakz.subplots()
>>> sc = ax.scatter([1, 2, 3], [3, 1, 2], values=[0.1, 0.5, 0.9], colormap="viridis")
>>> cb = fig.colorbar(sc, label="value")
>>> fig.save("scatter.png")
"""

from __future__ import annotations

from typing import TYPE_CHECKING, Literal, overload

from ._sakz import (
    Axes,
    Bar,
    Bar3D,
    BoxPlot,
    BoxPlot3D,
    Colorbar,
    Contour,
    Contour3D,
    Figure,
    Heatmap,
    Heatmap3D,
    Histogram,
    Histogram3D,
    Line,
    Mesh,
    Quiver,
    Quiver3D,
    Scatter,
    Streamplot,
    Streamplot3D,
    Surface,
    preview_format,
)

if TYPE_CHECKING:
    from ._sakz import ColorLike

__all__ = [
    "Axes",
    "Bar",
    "Bar3D",
    "BoxPlot",
    "BoxPlot3D",
    "Colorbar",
    "Contour",
    "Contour3D",
    "Figure",
    "Heatmap",
    "Heatmap3D",
    "Histogram",
    "Histogram3D",
    "Line",
    "Mesh",
    "Quiver",
    "Quiver3D",
    "Scatter",
    "Streamplot",
    "Streamplot3D",
    "Surface",
    "figure",
    "preview_format",
    "subplots",
]


def figure(
    size: tuple[float, float] | None = None,
    dpi: float | None = None,
    facecolor: ColorLike | None = None,
) -> Figure:
    """A new figure with no axes."""
    return Figure(size=size, dpi=dpi, facecolor=facecolor)


# NOTE: The overloads match `Figure.subplots`; see there.
@overload
def subplots(
    rows: Literal[1] = 1,
    columns: Literal[1] = 1,
    *,
    squeeze: Literal[True] = True,
    size: tuple[float, float] | None = None,
    dpi: float | None = None,
) -> tuple[Figure, Axes]: ...
@overload
def subplots(
    rows: Literal[1] = 1,
    columns: int = ...,
    *,
    squeeze: Literal[True] = True,
    size: tuple[float, float] | None = None,
    dpi: float | None = None,
) -> tuple[Figure, list[Axes]]: ...
@overload
def subplots(
    rows: int = ...,
    columns: Literal[1] = 1,
    *,
    squeeze: Literal[True] = True,
    size: tuple[float, float] | None = None,
    dpi: float | None = None,
) -> tuple[Figure, list[Axes]]: ...
@overload
def subplots(
    rows: int = 1,
    columns: int = 1,
    *,
    squeeze: Literal[True] = True,
    size: tuple[float, float] | None = None,
    dpi: float | None = None,
) -> tuple[Figure, list[list[Axes]]]: ...
@overload
def subplots(
    rows: int = 1,
    columns: int = 1,
    *,
    squeeze: Literal[False],
    size: tuple[float, float] | None = None,
    dpi: float | None = None,
) -> tuple[Figure, list[list[Axes]]]: ...
@overload
def subplots(
    rows: int = 1,
    columns: int = 1,
    *,
    squeeze: bool = True,
    size: tuple[float, float] | None = None,
    dpi: float | None = None,
) -> tuple[Figure, Axes | list[Axes] | list[list[Axes]]]: ...
def subplots(
    rows: int = 1,
    columns: int = 1,
    *,
    squeeze: bool = True,
    size: tuple[float, float] | None = None,
    dpi: float | None = None,
) -> tuple[Figure, Axes | list[Axes] | list[list[Axes]]]:
    """A new figure and a grid of axes in it.

    Returns a single Axes for a 1 x 1 grid, a list for a single row or column,
    and a list of rows otherwise; with `squeeze=False`, always a list of rows.
    """
    fig = Figure(size=size, dpi=dpi)
    return fig, fig.subplots(rows, columns, squeeze=squeeze)
