from __future__ import annotations

import os
from collections.abc import Container, Sequence
from typing import Literal, Protocol, TypeAlias, Union, overload


class _SupportsWrite(Protocol):
    def write(self, data: bytes, /) -> object: ...

class _Array(Protocol):
    """An array such as numpy's, which is read through the buffer protocol."""

    def __len__(self) -> int: ...
    def __array__(self) -> object: ...

#: Numbers for each point: a sequence, or a 1-dimensional array.
Floats: TypeAlias = Union[Sequence[float], _Array]
#: Positions of bars: numbers, or names of categories.
Positions: TypeAlias = Union[Floats, Sequence[str]]
#: Rows of numbers: a sequence of rows, or a 2-dimensional array.
Grid: TypeAlias = Union[Sequence[Floats], _Array]
#: A color name or hex string, such as "tab:blue" or "#39f", or RGB(A) in 0..1.
ColorLike: TypeAlias = Union[
    str, tuple[float, float, float], tuple[float, float, float, float], Sequence[float]
]
FontWeight: TypeAlias = Literal["normal", "bold"]
ScaleName: TypeAlias = Literal["linear", "log"]
LegendLoc: TypeAlias = Literal[
    "best",
    "upper right",
    "upper left",
    "lower left",
    "lower right",
    "right",
    "center left",
    "center right",
    "lower center",
    "upper center",
    "center",
]
ImageFormatName: TypeAlias = Literal["svg", "png", "jpg", "jpeg", "webp", "pdf"]

def preview_format(
    format: Literal["auto", "svg", "png"] = "auto", *, max_svg_bytes: int = 1_000_000
) -> None:
    """Choose the format figures are shown in, in Jupyter.

    `'auto'` shows SVG unless it is larger than `max_svg_bytes`, and PNG
    otherwise. PNG shows 3D axes still.
    """

class Figure:
    """A figure: the whole image, holding one or more axes in a grid."""

    def __init__(
        self,
        figsize: tuple[float, float] | None = None,
        dpi: float | None = None,
        facecolor: ColorLike | None = None,
    ) -> None: ...
    # NOTE: What subplots returns depends on whether nrows and ncols are 1,
    # which type checkers can only tell for literal values
    @overload
    def subplots(
        self, nrows: Literal[1] = 1, ncols: Literal[1] = 1, *, squeeze: Literal[True] = True
    ) -> Axes:
        """Replace the axes with an `nrows` x `ncols` grid of new axes.

        Returns a single Axes for a 1 x 1 grid, a list for a single row or
        column, and a list of rows otherwise; with `squeeze=False`, always a
        list of rows.
        """
    @overload
    def subplots(
        self, nrows: Literal[1] = 1, ncols: int = ..., *, squeeze: Literal[True] = True
    ) -> list[Axes]: ...
    @overload
    def subplots(
        self, nrows: int = ..., ncols: Literal[1] = 1, *, squeeze: Literal[True] = True
    ) -> list[Axes]: ...
    @overload
    def subplots(
        self, nrows: int = 1, ncols: int = 1, *, squeeze: Literal[True] = True
    ) -> list[list[Axes]]: ...
    @overload
    def subplots(
        self, nrows: int = 1, ncols: int = 1, *, squeeze: Literal[False]
    ) -> list[list[Axes]]: ...
    @overload
    def subplots(
        self, nrows: int = 1, ncols: int = 1, *, squeeze: bool = True
    ) -> Axes | list[Axes] | list[list[Axes]]: ...
    @property
    def axes(self) -> list[Axes]: ...
    @overload
    def set_size_inches(self, w: float, h: float) -> None: ...
    @overload
    def set_size_inches(self, w: tuple[float, float]) -> None: ...
    def get_size_inches(self) -> tuple[float, float]: ...
    @property
    def dpi(self) -> float: ...
    @dpi.setter
    def dpi(self, dpi: float) -> None: ...
    def set_facecolor(self, color: ColorLike) -> None: ...
    def suptitle(
        self,
        t: str,
        *,
        fontsize: float | None = None,
        color: ColorLike | None = None,
        fontweight: FontWeight | None = None,
    ) -> None: ...
    def subplots_adjust(
        self,
        left: float | None = None,
        bottom: float | None = None,
        right: float | None = None,
        top: float | None = None,
        wspace: float | None = None,
        hspace: float | None = None,
    ) -> None: ...
    def colorbar(self, mappable: Scatter | Bar3D, *, label: str | None = None) -> Colorbar:
        """A colorbar for the colors of a scatter plot colored by values, or of
        3D bars colored by height, to the right of its axes."""
    def savefig(
        self,
        fname: str | os.PathLike[str] | _SupportsWrite,
        *,
        format: ImageFormatName | None = None,
    ) -> None: ...
    def to_svg(self) -> str: ...
    def _repr_mimebundle_(
        self, include: Container[str] | None = None, exclude: Container[str] | None = None
    ) -> dict[str, str | bytes]: ...

class Axes:
    """A plotting area in a figure."""

    @property
    def figure(self) -> Figure: ...
    @overload
    def plot(
        self,
        y: Floats,
        /,
        *,
        fmt: str | None = None,
        color: ColorLike | None = None,
        linestyle: str | None = None,
        linewidth: float | None = None,
        marker: str | None = None,
        markersize: float | None = None,
        markerfacecolor: ColorLike | None = None,
        markeredgecolor: ColorLike | None = None,
        markeredgewidth: float | None = None,
        alpha: float | None = None,
        label: str | None = None,
        zorder: float | None = None,
        animate: bool | None = None,
    ) -> list[Line]: ...
    @overload
    def plot(
        self,
        x: Floats,
        y: Floats,
        /,
        *,
        fmt: str | None = None,
        color: ColorLike | None = None,
        linestyle: str | None = None,
        linewidth: float | None = None,
        marker: str | None = None,
        markersize: float | None = None,
        markerfacecolor: ColorLike | None = None,
        markeredgecolor: ColorLike | None = None,
        markeredgewidth: float | None = None,
        alpha: float | None = None,
        label: str | None = None,
        zorder: float | None = None,
        animate: bool | None = None,
    ) -> list[Line]: ...
    @overload
    def plot(
        self,
        x: Floats,
        y: Floats,
        z: Floats,
        /,
        *,
        fmt: str | None = None,
        color: ColorLike | None = None,
        linestyle: str | None = None,
        linewidth: float | None = None,
        marker: str | None = None,
        markersize: float | None = None,
        markerfacecolor: ColorLike | None = None,
        markeredgecolor: ColorLike | None = None,
        markeredgewidth: float | None = None,
        alpha: float | None = None,
        label: str | None = None,
        zorder: float | None = None,
        animate: bool | None = None,
    ) -> list[Line]:
        """A line through the points `(y)`, `(x, y)` or `(x, y, z)` in 3D, where
        `x` defaults to the indices of `y`.

        Positional arguments are the data, and keyword arguments how it is
        drawn. `fmt` is a matplotlib format string such as `"r--o"`: a color,
        a line style and a marker, each optional; the other keyword arguments
        override it. `linestyle` is `"-"`, `"--"`, `":"`, `"-."` or their names
        `"solid"`, `"dashed"`, `"dotted"`, `"dashdot"`; `marker="None"` and
        `linestyle="None"` draw no markers and no line.

        Returns a list holding the one line, as matplotlib does, so that
        `line, = ax.plot(...)` works. `animate` is as for `scatter`.
        """
    def scatter(
        self,
        x: Floats,
        y: Floats,
        z: Floats | None = None,
        /,
        *,
        s: float | Floats | None = None,
        c: ColorLike | Sequence[ColorLike] | Floats | None = None,
        marker: str | None = None,
        cmap: str | None = None,
        norm: ScaleName | None = None,
        vmin: float | None = None,
        vmax: float | None = None,
        alpha: float | None = None,
        linewidths: float | None = None,
        edgecolors: Literal["face", "none"] | ColorLike | Sequence[ColorLike] | None = None,
        color: ColorLike | Sequence[ColorLike] | None = None,
        label: str | None = None,
        zorder: float | None = None,
        animate: bool | None = None,
    ) -> Scatter:
        """A scatter plot of `y` against `x`, or a 3D one of `(x, y, z)`.

        Positional arguments are the data, and keyword arguments how it is
        drawn. `c` is a color, a color for each point, or a number for each
        point, colored through `cmap` and `norm` between `vmin` and `vmax`.

        `animate` turns the SMIL rotation of 3D axes in SVG output on or off.
        It applies to the whole axes, as everything in them turns together;
        `set_rotation` sets its speed. By default, 3D axes turn.
        """
    def bar(
        self,
        x: Positions,
        height: Floats,
        /,
        *,
        width: float = 0.8,
        bottom: float | Floats | None = None,
        offset: float = 0.0,
        color: ColorLike | Sequence[ColorLike] | None = None,
        edgecolor: ColorLike | None = None,
        linewidth: float | None = None,
        alpha: float | None = None,
        label: str | None = None,
        zorder: float | None = None,
    ) -> Bar:
        """Vertical bars of `height` at the positions `x`: numbers, or names of
        categories, placed at 0, 1, 2, ... in the order they are first given
        and labeled on the axis.

        `width` is the size of the bars along x and `bottom` where they
        start, one value or one for each bar, as for stacking bars. `offset`
        shifts them along x, as for bars side by side at the same positions.
        `color` is one color or one for each bar.
        """
    def barh(
        self,
        y: Positions,
        width: Floats,
        /,
        *,
        height: float = 0.8,
        left: float | Floats | None = None,
        offset: float = 0.0,
        color: ColorLike | Sequence[ColorLike] | None = None,
        edgecolor: ColorLike | None = None,
        linewidth: float | None = None,
        alpha: float | None = None,
        label: str | None = None,
        zorder: float | None = None,
    ) -> Bar:
        """Horizontal bars of `width` at the positions `y`. `height` is their
        size along y and `left` where they start; the rest is as for `bar`."""
    def bar3d(
        self,
        x: Positions,
        y: Positions,
        z: Grid,
        /,
        *,
        width: float = 0.8,
        depth: float = 0.8,
        bottom: float = 0.0,
        color: ColorLike | None = None,
        cmap: str | None = None,
        norm: ScaleName | None = None,
        vmin: float | None = None,
        vmax: float | None = None,
        shade: bool = True,
        edgecolor: ColorLike | None = None,
        linewidth: float | None = None,
        alpha: float | None = None,
        label: str | None = None,
        zorder: float | None = None,
        animate: bool | None = None,
    ) -> Bar3D:
        """3D bars over the grid of `x` and `y`: `z[j][i]` high at
        `(x[i], y[j])`, so `z` has a row for each y, as a 2D array of shape
        `(len(y), len(x))`. `x` and `y` are numbers, or names of categories as
        for `bar`.

        `width` and `depth` are the sizes of the bars along x and y, and
        `bottom` where they start on z. `color` colors every bar, and `cmap`
        colors each by its height, through `norm` between `vmin` and `vmax`.
        `shade` darkens the sides. `animate` is as for `scatter`.
        """
    @overload
    def set_xlim(self, left: float | None = None, right: float | None = None) -> None: ...
    @overload
    def set_xlim(self, left: tuple[float | None, float | None]) -> None: ...
    @overload
    def set_ylim(self, bottom: float | None = None, top: float | None = None) -> None: ...
    @overload
    def set_ylim(self, bottom: tuple[float | None, float | None]) -> None: ...
    @overload
    def set_zlim(self, bottom: float | None = None, top: float | None = None) -> None: ...
    @overload
    def set_zlim(self, bottom: tuple[float | None, float | None]) -> None: ...
    def get_xlim(self) -> tuple[float, float]: ...
    def get_ylim(self) -> tuple[float, float]: ...
    def get_zlim(self) -> tuple[float, float]: ...
    def set_xscale(self, value: ScaleName) -> None: ...
    def set_yscale(self, value: ScaleName) -> None: ...
    def set_zscale(self, value: ScaleName) -> None: ...
    def set_xlabel(
        self,
        xlabel: str,
        *,
        labelpad: float | None = None,
        fontsize: float | None = None,
        color: ColorLike | None = None,
        fontweight: FontWeight | None = None,
    ) -> None: ...
    def set_ylabel(
        self,
        ylabel: str,
        *,
        labelpad: float | None = None,
        fontsize: float | None = None,
        color: ColorLike | None = None,
        fontweight: FontWeight | None = None,
    ) -> None: ...
    def set_zlabel(
        self,
        zlabel: str,
        *,
        labelpad: float | None = None,
        fontsize: float | None = None,
        color: ColorLike | None = None,
        fontweight: FontWeight | None = None,
    ) -> None: ...
    def set_title(
        self,
        label: str,
        *,
        fontsize: float | None = None,
        color: ColorLike | None = None,
        fontweight: FontWeight | None = None,
    ) -> None: ...
    def set_xticks(self, ticks: Sequence[float], labels: Sequence[str] | None = None) -> None: ...
    def set_yticks(self, ticks: Sequence[float], labels: Sequence[str] | None = None) -> None: ...
    def set_xticklabels(self, labels: Sequence[str]) -> None: ...
    def set_yticklabels(self, labels: Sequence[str]) -> None: ...
    def grid(self, visible: bool = True, *, axis: Literal["both", "x", "y"] = "both") -> None: ...
    def legend(
        self,
        *,
        loc: LegendLoc = "best",
        frameon: bool = True,
        title: str | None = None,
        fontsize: float | None = None,
        ncols: int = 1,
    ) -> None: ...
    def set_aspect(self, aspect: Literal["auto", "equal"] | float) -> None: ...
    def margins(self, *margins: float, x: float | None = None, y: float | None = None) -> None: ...
    def set_facecolor(self, color: ColorLike) -> None: ...
    def set_frame_on(self, b: bool) -> None: ...
    def set_axis_off(self) -> None:
        """Hide the frame, ticks, tick labels and axis labels."""
    def set_axis_on(self) -> None: ...
    def view_init(self, elev: float | None = None, azim: float | None = None) -> None: ...
    def set_rotation(self, period: float | None = 12.0, *, frames: int = 72) -> None: ...

class Line:
    """A line, returned in a list by `Axes.plot`."""

    def get_label(self) -> str | None: ...
    def set_label(self, label: str) -> None: ...
    def set_color(self, color: ColorLike) -> None: ...
    def set_linewidth(self, w: float) -> None: ...
    def set_linestyle(self, ls: str) -> None: ...
    def set_marker(self, marker: str) -> None: ...
    def set_markersize(self, sz: float) -> None: ...
    def set_alpha(self, alpha: float) -> None: ...
    def set_zorder(self, level: float) -> None: ...
    def __len__(self) -> int: ...

class Scatter:
    """A scatter plot, returned by `Axes.scatter`."""

    def get_label(self) -> str | None: ...
    def set_label(self, label: str) -> None: ...
    def set_alpha(self, alpha: float) -> None: ...
    def set_cmap(self, cmap: str) -> None: ...
    def set_clim(self, vmin: float | None = None, vmax: float | None = None) -> None: ...
    def set_zorder(self, level: float) -> None: ...
    def __len__(self) -> int: ...

class Bar:
    """Bars, returned by `Axes.bar` and `Axes.barh`."""

    def get_label(self) -> str | None: ...
    def set_label(self, label: str) -> None: ...
    def set_color(self, color: ColorLike) -> None: ...
    def set_alpha(self, alpha: float) -> None: ...
    def set_zorder(self, level: float) -> None: ...
    def __len__(self) -> int: ...

class Bar3D:
    """3D bars, returned by `Axes.bar3d`."""

    def get_label(self) -> str | None: ...
    def set_label(self, label: str) -> None: ...
    def set_color(self, color: ColorLike) -> None: ...
    def set_cmap(self, cmap: str) -> None: ...
    def set_clim(self, vmin: float | None = None, vmax: float | None = None) -> None: ...
    def set_alpha(self, alpha: float) -> None: ...
    def set_zorder(self, level: float) -> None: ...
    def __len__(self) -> int: ...

class Colorbar:
    """A colorbar, returned by `Figure.colorbar`."""

    def set_label(
        self,
        label: str,
        *,
        fontsize: float | None = None,
        color: ColorLike | None = None,
        fontweight: FontWeight | None = None,
    ) -> None: ...

class Drawing:
    """Paths and nodes in centimeters, behind `sakz.tikz.Canvas`, which
    resolves coordinates and options before passing them here."""

    def __init__(self) -> None: ...
    def path(
        self,
        segments: Sequence[tuple[Literal["M", "L", "C", "Z"], Sequence[float]]],
        *,
        color: ColorLike | None,
        linewidth: float,
        linestyle: str,
        fill: ColorLike | None,
        arrows: str,
    ) -> None: ...
    def node(
        self,
        text: str,
        at: tuple[float, float],
        *,
        anchor: str,
        fontsize: float,
        color: ColorLike,
        shape: str,
        inner_sep: float | None,
        minimum_size: float,
        draw: ColorLike | None,
        linewidth: float,
        linestyle: str,
        fill: ColorLike | None,
    ) -> int: ...
    def node_anchor(self, index: int, anchor: str) -> tuple[float, float]: ...
    def node_border_at(self, index: int, degrees: float) -> tuple[float, float]: ...
    def node_border_toward(
        self, index: int, point: tuple[float, float]
    ) -> tuple[float, float]: ...
    def figure(self, *, padding: float, dpi: float) -> Figure: ...
