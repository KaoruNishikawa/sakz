from __future__ import annotations

import os
from collections.abc import Container, Sequence
from typing import Literal, Protocol, TypeAlias, TypedDict, Union, overload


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
#: Layers of rows of numbers: a sequence of grids, or a 3-dimensional array.
Grid3D: TypeAlias = Union[Sequence[Grid], _Array]
#: Numbers in an array of any shape up to 3D, which is flattened.
AnyFloats: TypeAlias = Union[Floats, Grid, Grid3D]
#: A color name or hex string, such as "tab:blue" or "#39f", or RGB(A) in 0..1.
ColorLike: TypeAlias = Union[
    str, tuple[float, float, float], tuple[float, float, float, float], Sequence[float]
]
FontWeight: TypeAlias = Literal["normal", "bold"]
StepPosition: TypeAlias = Literal["pre", "post", "mid"]
ScaleName: TypeAlias = Literal["linear", "log"]
AxisName: TypeAlias = Literal["x", "y", "z"]
#: View limits of an axis, `(min, max)`, where `None` keeps a bound autoscaled.
Limits: TypeAlias = tuple[Union[float, None], Union[float, None]]
LegendLocation: TypeAlias = Literal[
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
Statistic: TypeAlias = Literal["count", "fraction", "density"]
HistogramStyle: TypeAlias = Literal["bars", "filled", "step"]
ContourStyle: TypeAlias = Literal["lines", "filled"]
Orientation: TypeAlias = Literal["vertical", "horizontal"]
#: How far whiskers reach: a number of interquartile ranges, "extremes", or
#: (low, high) percentiles.
Whiskers: TypeAlias = Union[float, Literal["extremes"], tuple[float, float]]
ImageFormatName: TypeAlias = Literal["svg", "png", "jpg", "jpeg", "webp", "avif", "pdf"]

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
        size: tuple[float, float] | None = None,
        dpi: float | None = None,
        facecolor: ColorLike | None = None,
    ) -> None: ...
    # NOTE: What subplots returns depends on whether rows and columns are 1,
    # which type checkers can only tell for literal values
    @overload
    def subplots(
        self, rows: Literal[1] = 1, columns: Literal[1] = 1, *, squeeze: Literal[True] = True
    ) -> Axes:
        """Replace the axes with an `rows` x `columns` grid of new axes.

        Returns a single Axes for a 1 x 1 grid, a list for a single row or
        column, and a list of rows otherwise; with `squeeze=False`, always a
        list of rows.
        """
    @overload
    def subplots(
        self, rows: Literal[1] = 1, columns: int = ..., *, squeeze: Literal[True] = True
    ) -> list[Axes]: ...
    @overload
    def subplots(
        self, rows: int = ..., columns: Literal[1] = 1, *, squeeze: Literal[True] = True
    ) -> list[Axes]: ...
    @overload
    def subplots(
        self, rows: int = 1, columns: int = 1, *, squeeze: Literal[True] = True
    ) -> list[list[Axes]]: ...
    @overload
    def subplots(
        self, rows: int = 1, columns: int = 1, *, squeeze: Literal[False]
    ) -> list[list[Axes]]: ...
    @overload
    def subplots(
        self, rows: int = 1, columns: int = 1, *, squeeze: bool = True
    ) -> Axes | list[Axes] | list[list[Axes]]: ...
    @property
    def axes(self) -> list[Axes]: ...
    @overload
    def set_size_inches(self, width: float, height: float) -> None: ...
    @overload
    def set_size_inches(self, width: tuple[float, float]) -> None: ...
    def get_size_inches(self) -> tuple[float, float]: ...
    @property
    def dpi(self) -> float: ...
    @dpi.setter
    def dpi(self, dpi: float) -> None: ...
    def set_facecolor(self, color: ColorLike) -> None: ...
    def set_title(
        self,
        text: str,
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
        column_spacing: float | None = None,
        row_spacing: float | None = None,
    ) -> None: ...
    def colorbar(
        self,
        mappable: Scatter
        | Bar3D
        | Contour
        | Contour3D
        | Heatmap
        | Heatmap3D
        | Histogram3D
        | Surface
        | Quiver
        | Quiver3D
        | Streamplot
        | Streamplot3D,
        *,
        label: str | None = None,
    ) -> Colorbar:
        """A colorbar for the colors of a scatter plot colored by values, 3D
        bars or a 3D histogram colored by height, a heatmap, or a plot of a
        vector field colored through a colormap, to the right of its axes."""
    def save(
        self,
        file: str | os.PathLike[str] | _SupportsWrite,
        *,
        format: ImageFormatName | None = None,
    ) -> None:
        """Save the figure, in the format the extension names, or `format`.

        3D axes turn in SVG output, with CSS animation, and in AVIF output,
        an animated image of a turn; other formats show the start of it.
        """
    def to_svg(self) -> str: ...
    def _repr_mimebundle_(
        self, include: Container[str] | None = None, exclude: Container[str] | None = None
    ) -> dict[str, str | bytes]: ...

class Axes:
    """A plotting area in a figure."""

    @property
    def figure(self) -> Figure: ...
    @overload
    def line(
        self,
        y: Floats,
        /,
        *,
        format: str | None = None,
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
    ) -> Line: ...
    @overload
    def line(
        self,
        x: Floats,
        y: Floats,
        /,
        *,
        format: str | None = None,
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
    ) -> Line: ...
    @overload
    def line(
        self,
        x: Floats,
        y: Floats,
        z: Floats,
        /,
        *,
        format: str | None = None,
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
    ) -> Line:
        """A line through the points `(y)`, `(x, y)` or `(x, y, z)` in 3D, where
        `x` defaults to the indices of `y`.

        Positional arguments are the data, and keyword arguments how it is
        drawn. `format` is a matplotlib format string such as `"r--o"`: a color,
        a line style and a marker, each optional; the other keyword arguments
        override it. `linestyle` is `"-"`, `"--"`, `":"`, `"-."` or their names
        `"solid"`, `"dashed"`, `"dotted"`, `"dashdot"`; `marker="None"` and
        `linestyle="None"` draw no markers and no line.

        `animate` is as for `scatter`.
        """
    @overload
    def step(
        self,
        y: Floats,
        /,
        *,
        where: StepPosition = "pre",
        format: str | None = None,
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
    ) -> Line: ...
    @overload
    def step(
        self,
        x: Floats,
        y: Floats,
        /,
        *,
        where: StepPosition = "pre",
        format: str | None = None,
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
    ) -> Line: ...
    @overload
    def step(
        self,
        x: Floats,
        y: Floats,
        z: Floats,
        /,
        *,
        where: StepPosition = "pre",
        format: str | None = None,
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
    ) -> Line:
        """A step plot through the points `(y)`, `(x, y)` or `(x, y, z)` in 3D,
        as matplotlib's `step`: the value, y or in 3D z, changes at the start
        of each interval for `where="pre"`, at its end for `"post"`, and
        halfway for `"mid"`. In 3D, z steps along the path through `(x, y)`.

        The other arguments are as for `line`; markers stay at the points.
        """
    def scatter(
        self,
        x: Floats,
        y: Floats,
        z: Floats | None = None,
        /,
        *,
        size: float | Floats | None = None,
        color: ColorLike | Sequence[ColorLike] | None = None,
        values: Floats | None = None,
        marker: str | None = None,
        colormap: str | None = None,
        color_scale: ScaleName | None = None,
        color_range: Limits | None = None,
        alpha: float | None = None,
        linewidths: float | None = None,
        edgecolors: Literal["face", "none"] | ColorLike | Sequence[ColorLike] | None = None,
        label: str | None = None,
        zorder: float | None = None,
        rasterize: bool = False,
        animate: bool | None = None,
    ) -> Scatter:
        """A scatter plot of `y` against `x`, or a 3D one of `(x, y, z)`.

        Positional arguments are the data, and keyword arguments how it is
        drawn. `size` is the area of the markers in points squared, one or
        one for each point. `color` is one color or a color for each point;
        `values` is a number for each point, colored through `colormap` on
        `color_scale` within `color_range`, whose ends default to the lowest
        and highest values.

        `rasterize` draws the markers as an image in SVG and PDF output too,
        as they are in raster output when there are many: the file is much
        smaller and faster to make and to show, but the markers are pixels at
        the figure's dpi, and do not turn with 3D axes.

        `animate` turns the rotation of 3D axes in SVG output on or off.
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
        colormap: str | None = None,
        color_scale: ScaleName | None = None,
        color_range: Limits | None = None,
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
        `bottom` where they start on z. `color` colors every bar, and
        `colormap` colors each by its height, on `color_scale` within
        `color_range`.
        `shade` darkens the sides. `animate` is as for `scatter`.
        """
    @overload
    def contour(
        self,
        values: Grid,
        /,
        *,
        levels: int | Floats | None = None,
        style: ContourStyle | None = None,
        color: ColorLike | None = None,
        colormap: str | None = None,
        color_range: Limits | None = None,
        linewidth: float | None = None,
        linestyle: str | None = None,
        alpha: float | None = None,
        zorder: float | None = None,
    ) -> Contour:
        """A contour plot: `contour(values)` or `contour(x, y, values)` draws
        lines where `values[j][i]`, at `(x[i], y[j])`, crosses each level, so
        `values` has a row for each y, as a 2D array of shape
        `(len(y), len(x))`; `x` and `y` default to the indices of the columns
        and rows.

        `levels` is the levels, or a number: up to about that many levels at
        round values. `style` is "lines", or "filled" for bands of color
        between consecutive levels. `color` colors every level, and `colormap`
        each by its value within `color_range`. `linewidth` and `linestyle`
        are those of the lines. Values that are NaN leave a hole.
        """
    @overload
    def contour(
        self,
        x: Positions,
        y: Positions,
        values: Grid,
        /,
        *,
        levels: int | Floats | None = None,
        style: ContourStyle | None = None,
        color: ColorLike | None = None,
        colormap: str | None = None,
        color_range: Limits | None = None,
        linewidth: float | None = None,
        linestyle: str | None = None,
        alpha: float | None = None,
        zorder: float | None = None,
    ) -> Contour: ...
    @overload
    def contour3d(
        self,
        values: Grid,
        /,
        *,
        levels: int | Floats | None = None,
        color: ColorLike | None = None,
        colormap: str | None = None,
        color_range: Limits | None = None,
        linewidth: float | None = None,
        linestyle: str | None = None,
        alpha: float | None = None,
        zorder: float | None = None,
        animate: bool | None = None,
    ) -> Contour3D:
        """A 3D contour plot: the lines of `contour`, each lifted to its level
        on z. It takes the arguments of `contour` but `style`, and `animate`,
        as for `scatter`. Over a `surface` of the same values, the lines lie
        on it, and the surface hides those behind it.
        """
    @overload
    def contour3d(
        self,
        x: Positions,
        y: Positions,
        values: Grid,
        /,
        *,
        levels: int | Floats | None = None,
        color: ColorLike | None = None,
        colormap: str | None = None,
        color_range: Limits | None = None,
        linewidth: float | None = None,
        linestyle: str | None = None,
        alpha: float | None = None,
        zorder: float | None = None,
        animate: bool | None = None,
    ) -> Contour3D: ...
    @overload
    def surface(
        self,
        z: Grid,
        /,
        *,
        color: ColorLike | None = None,
        colormap: str | None = None,
        color_scale: ScaleName | None = None,
        color_range: Limits | None = None,
        shade: bool | None = None,
        alpha: float | None = None,
        zorder: float | None = None,
        animate: bool | None = None,
    ) -> Surface:
        """A surface: `surface(z)` or `surface(x, y, z)` draws a face between
        each four neighboring points of the heights `z[j][i]` at
        `(x[i], y[j])`, so `z` has a row for each y, as a 2D array of shape
        `(len(y), len(x))`; `x` and `y` default to the indices of the columns
        and rows.

        `color` colors every face, and `colormap` each by its height, on
        `color_scale` within `color_range`. `shade` darkens faces turned away
        from the light; it is on in one color and off through a colormap
        unless given. Faces with a corner that is NaN are left out. A `mesh`
        over the same grid draws the edges of the faces. `animate` is as for
        `scatter`.
        """
    @overload
    def surface(
        self,
        x: Positions,
        y: Positions,
        z: Grid,
        /,
        *,
        color: ColorLike | None = None,
        colormap: str | None = None,
        color_scale: ScaleName | None = None,
        color_range: Limits | None = None,
        shade: bool | None = None,
        alpha: float | None = None,
        zorder: float | None = None,
        animate: bool | None = None,
    ) -> Surface: ...
    @overload
    def mesh(
        self,
        z: Grid,
        /,
        *,
        strides: int | tuple[int, int] | None = None,
        color: ColorLike | None = None,
        linewidth: float | None = None,
        alpha: float | None = None,
        zorder: float | None = None,
        animate: bool | None = None,
    ) -> Mesh:
        """A mesh: `mesh(z)` or `mesh(x, y, z)` draws lines between neighboring
        points of the heights `z[j][i]` at `(x[i], y[j])`, as for `surface`.
        Over a surface of the same grid, the lines are the edges of its faces:
        surfaces and meshes are drawn together from back to front, so the
        surface hides the lines behind it.

        `strides`, a number or one for x and one for y, draws only every so many
        lines, as matplotlib's `cstride` and `rstride`, and the last; each still
        passes through every point along it, so that a fine surface keeps its
        colors under a sparser mesh. `color`, `linewidth` in points, and `alpha`
        style the lines. Lines to a point that is NaN are left out. `animate` is
        as for `scatter`.
        """
    @overload
    def mesh(
        self,
        x: Positions,
        y: Positions,
        z: Grid,
        /,
        *,
        strides: int | tuple[int, int] | None = None,
        color: ColorLike | None = None,
        linewidth: float | None = None,
        alpha: float | None = None,
        zorder: float | None = None,
        animate: bool | None = None,
    ) -> Mesh: ...
    @overload
    def heatmap(
        self,
        values: Grid,
        /,
        *,
        colormap: str | None = None,
        color_scale: ScaleName | None = None,
        color_range: Limits | None = None,
        edgecolor: ColorLike | None = None,
        linewidth: float | None = None,
        alpha: float | None = None,
        annotate: bool | None = None,
        decimals: int | None = None,
        fontsize: float | None = None,
        rasterize: bool | None = None,
        zorder: float | None = None,
    ) -> Heatmap:
        """A heatmap: `heatmap(values)` or `heatmap(x, y, values)` colors the
        cell at `(x[i], y[j])` by `values[j][i]`, so `values` has a row for
        each y, as a 2D array of shape `(len(y), len(x))`; `x` and `y` default
        to the indices of the columns and rows. `heatmap(x, y, z, values)` is
        a 3D heatmap, of boxes colored by `values[k][j][i]` at
        `(x[i], y[j], z[k])`, a 3D array of shape `(len(z), len(y), len(x))`.
        `x`, `y` and `z` are the centers of the cells: numbers, or names of
        categories as for `bar`.

        `colormap` colors the cells, on `color_scale` within `color_range`;
        cells with NaN are left empty. `edgecolor` and `linewidth` draw lines
        around them.

        For a heatmap, `annotate` writes each value in its cell, with
        `decimals` decimals in `fontsize` points, and `rasterize` draws the
        cells as an image in SVG and PDF output too. For a 3D heatmap, `size`
        is how much of its cell each box takes, `shade` darkens their sides,
        and `animate` is as for `scatter`.
        """
    @overload
    def heatmap(
        self,
        x: Positions,
        y: Positions,
        values: Grid,
        /,
        *,
        colormap: str | None = None,
        color_scale: ScaleName | None = None,
        color_range: Limits | None = None,
        edgecolor: ColorLike | None = None,
        linewidth: float | None = None,
        alpha: float | None = None,
        annotate: bool | None = None,
        decimals: int | None = None,
        fontsize: float | None = None,
        rasterize: bool | None = None,
        zorder: float | None = None,
    ) -> Heatmap: ...
    @overload
    def heatmap(
        self,
        x: Positions,
        y: Positions,
        z: Positions,
        values: Grid3D,
        /,
        *,
        colormap: str | None = None,
        color_scale: ScaleName | None = None,
        color_range: Limits | None = None,
        edgecolor: ColorLike | None = None,
        linewidth: float | None = None,
        alpha: float | None = None,
        size: float | None = None,
        shade: bool | None = None,
        zorder: float | None = None,
        animate: bool | None = None,
    ) -> Heatmap3D: ...
    @overload
    def boxplot(
        self,
        data: Floats | Grid,
        /,
        *,
        whiskers: Whiskers = 1.5,
        outliers: bool = True,
        width: float = 0.5,
        orientation: Orientation = "vertical",
        color: ColorLike | None = None,
        edgecolor: ColorLike = "black",
        linewidth: float = 1.0,
        alpha: float | None = None,
        label: str | None = None,
        zorder: float | None = None,
    ) -> BoxPlot:
        """A box plot: `boxplot(data)` or `boxplot(positions, data)` draws a box
        for each set of values in `data`, at `positions`: numbers, or names of
        categories as for `bar`, which default to 0, 1, 2, ... `data` is a
        sequence of sets, each a sequence or array of values, or one set
        alone; a 2D array gives a box for each row. `boxplot(x, y, data)` is a
        3D box plot, of a box for the set `data[j][i]` at `(x[i], y[j])`.

        Each box runs from the first to the third quartile, with a line at the
        median. `whiskers` is how far they reach: the farthest values within a
        number of interquartile ranges of the box, 1.5 unless given,
        "extremes", or `(low, high)` percentiles. `outliers` draws the values
        past them. `color` fills the boxes, and `edgecolor`, black unless
        given, colors the lines `linewidth` points wide. Values that are not
        finite are left out.

        `width` is the size of the boxes along the positions, and in 3D along
        x, with `depth` along y. `orientation` is "vertical", with the
        positions on x, or "horizontal". In 3D, `shade` darkens the sides of
        the boxes, and `animate` is as for `scatter`.
        """
    @overload
    def boxplot(
        self,
        positions: Positions,
        data: Floats | Grid,
        /,
        *,
        whiskers: Whiskers = 1.5,
        outliers: bool = True,
        width: float = 0.5,
        orientation: Orientation = "vertical",
        color: ColorLike | None = None,
        edgecolor: ColorLike = "black",
        linewidth: float = 1.0,
        alpha: float | None = None,
        label: str | None = None,
        zorder: float | None = None,
    ) -> BoxPlot: ...
    @overload
    def boxplot(
        self,
        x: Positions,
        y: Positions,
        data: Grid3D,
        /,
        *,
        whiskers: Whiskers = 1.5,
        outliers: bool = True,
        width: float = 0.5,
        depth: float = 0.5,
        color: ColorLike | None = None,
        edgecolor: ColorLike = "black",
        linewidth: float = 1.0,
        shade: bool = True,
        alpha: float | None = None,
        label: str | None = None,
        zorder: float | None = None,
        animate: bool | None = None,
    ) -> BoxPlot3D: ...
    @overload
    def histogram(
        self,
        values: Floats,
        /,
        *,
        bins: int | Floats = 10,
        bin_scale: ScaleName | None = None,
        range: tuple[float, float] | None = None,
        weights: Floats | None = None,
        statistic: Statistic = "count",
        cumulative: bool = False,
        orientation: Orientation = "vertical",
        style: HistogramStyle = "bars",
        bottom: float = 0.0,
        color: ColorLike | None = None,
        edgecolor: ColorLike | None = None,
        linewidth: float | None = None,
        alpha: float | None = None,
        label: str | None = None,
        zorder: float | None = None,
    ) -> Histogram:
        """A histogram of `values`: the values sorted into bins, with a bar for
        each bin as high as the number of values in it. Given `x` and `y`
        instead, a 3D histogram of the points `(x[k], y[k])`: a 3D bar on
        each bin of a grid.

        `bins` is a number of bins of the same width, spaced evenly on
        `bin_scale` over `range` or the range of the data, or the edges of the
        bins. `weights` are what each value adds to its bin instead of 1.
        `statistic` is what the heights show: "count", "fraction" of the
        values, or "density", the fraction per unit of width, or of area in
        3D. `cumulative` makes each bin hold all the values up to its upper
        edge. `orientation` is "vertical", with bins on x, or "horizontal",
        and `style` is "bars", "filled" or "step", an outline alone in
        `color`.

        In 3D, `bins` sets the bins along both x and y, and `x_bins` and
        `y_bins` each along one; `x_range` and `y_range` are the ranges they
        cover. `size` is how much of its bin each bar takes, and `colormap`,
        `color_scale`, `color_range`, `shade` and `animate` are as for
        `bar3d`.

        Values that cannot be shown, such as NaN, and values outside the bins
        are left out, and in 3D so are empty bins. Each bin holds the values
        from its lower edge up to its upper one, and the last also those on
        its upper edge.
        """
    @overload
    def histogram(
        self,
        x: Floats,
        y: Floats,
        /,
        *,
        bins: int | Floats | None = None,
        x_bins: int | Floats | None = None,
        y_bins: int | Floats | None = None,
        bin_scale: ScaleName | None = None,
        x_range: tuple[float, float] | None = None,
        y_range: tuple[float, float] | None = None,
        weights: Floats | None = None,
        statistic: Statistic = "count",
        size: float = 0.8,
        color: ColorLike | None = None,
        colormap: str | None = None,
        color_scale: ScaleName | None = None,
        color_range: Limits | None = None,
        shade: bool = True,
        edgecolor: ColorLike | None = None,
        linewidth: float | None = None,
        alpha: float | None = None,
        label: str | None = None,
        zorder: float | None = None,
        animate: bool | None = None,
    ) -> Histogram3D: ...
    @overload
    def quiver(
        self,
        x: AnyFloats,
        y: AnyFloats,
        u: AnyFloats,
        v: AnyFloats,
        /,
        *,
        length_scale: float | None = None,
        color: ColorLike | None = None,
        values: AnyFloats | None = None,
        colormap: str | None = None,
        color_scale: ScaleName | None = None,
        color_range: Limits | None = None,
        linewidth: float | None = None,
        headsize: float | None = None,
        alpha: float | None = None,
        label: str | None = None,
        zorder: float | None = None,
    ) -> Quiver:
        """A quiver plot: an arrow at each point `(x, y)` along the vector
        `(u, v)`, or, given `(x, y, z, u, v, w)`, a 3D one. The arrays may
        have any shape, such as the 2D arrays of `numpy.meshgrid`, and are
        flattened.

        Arrows are drawn in data units, `length_scale` long per unit of the
        vectors; by default, the longest is about as long as the arrows are
        apart. `color` colors every arrow, and `colormap` each by its
        `values`, one for each arrow, or by its length if none are given, on
        `color_scale` within `color_range`. `linewidth` is the width of the
        shafts and `headsize` the length of the heads, in points. Arrows with
        a value that is not finite are left out. `animate` is as for
        `scatter`.
        """
    @overload
    def quiver(
        self,
        x: AnyFloats,
        y: AnyFloats,
        z: AnyFloats,
        u: AnyFloats,
        v: AnyFloats,
        w: AnyFloats,
        /,
        *,
        length_scale: float | None = None,
        color: ColorLike | None = None,
        values: AnyFloats | None = None,
        colormap: str | None = None,
        color_scale: ScaleName | None = None,
        color_range: Limits | None = None,
        linewidth: float | None = None,
        headsize: float | None = None,
        alpha: float | None = None,
        label: str | None = None,
        zorder: float | None = None,
        animate: bool | None = None,
    ) -> Quiver3D: ...
    @overload
    def streamplot(
        self,
        x: Floats,
        y: Floats,
        u: Grid,
        v: Grid,
        /,
        *,
        density: float | None = None,
        color: ColorLike | None = None,
        values: Grid | None = None,
        colormap: str | None = None,
        color_scale: ScaleName | None = None,
        color_range: Limits | None = None,
        linewidth: float | None = None,
        headsize: float | None = None,
        alpha: float | None = None,
        label: str | None = None,
        zorder: float | None = None,
    ) -> Streamplot:
        """A stream plot: lines that follow the vectors `(u[j][i], v[j][i])`
        at `(x[i], y[j])` on a grid, so `u` and `v` have a row for each y,
        spread evenly over it with an arrowhead halfway along each, as
        matplotlib does. Given `(x, y, z, u, v, w)`, a 3D one, with the
        components given as layers for each z, as `values` of a 3D
        `heatmap`.

        `density` spreads the lines more closely, or more thinly below 1.
        `color` colors every line, and `colormap` each by `values`, given on
        the grid as the components are, or by how long the vectors are if
        none are given, on `color_scale` within `color_range`. `linewidth`
        is the width of the lines and `headsize` the length of the heads, in
        points. Lines stop where the vectors are not finite. `animate` is as
        for `scatter`.
        """
    @overload
    def streamplot(
        self,
        x: Floats,
        y: Floats,
        z: Floats,
        u: Grid3D,
        v: Grid3D,
        w: Grid3D,
        /,
        *,
        density: float | None = None,
        color: ColorLike | None = None,
        values: Grid3D | None = None,
        colormap: str | None = None,
        color_scale: ScaleName | None = None,
        color_range: Limits | None = None,
        linewidth: float | None = None,
        headsize: float | None = None,
        alpha: float | None = None,
        label: str | None = None,
        zorder: float | None = None,
        animate: bool | None = None,
    ) -> Streamplot3D: ...
    def set_limits(
        self,
        *,
        x: Limits | None = None,
        y: Limits | None = None,
        z: Limits | None = None,
    ) -> None:
        """View limits, as `(min, max)` for each axis given. `None` for a bound
        keeps it autoscaled, and `min > max` inverts the axis."""
    def get_limits(self, axis: AxisName, /) -> tuple[float, float]:
        """The view limits of an axis, autoscaled from the data where not set."""
    def set_scale(
        self,
        *,
        x: ScaleName | None = None,
        y: ScaleName | None = None,
        z: ScaleName | None = None,
    ) -> None: ...
    def set_label(
        self,
        *,
        x: str | None = None,
        y: str | None = None,
        z: str | None = None,
        label_padding: float | None = None,
        fontsize: float | None = None,
        color: ColorLike | None = None,
        fontweight: FontWeight | None = None,
    ) -> None:
        """The label of each axis given, all in the style given."""
    def set_title(
        self,
        label: str,
        *,
        fontsize: float | None = None,
        color: ColorLike | None = None,
        fontweight: FontWeight | None = None,
    ) -> None: ...
    def set_ticks(
        self,
        *,
        x: Floats | None = None,
        y: Floats | None = None,
        z: Floats | None = None,
    ) -> None:
        """Ticks at these positions on each axis given, instead of chosen ones."""
    def set_tick_labels(
        self,
        *,
        x: Sequence[str] | None = None,
        y: Sequence[str] | None = None,
        z: Sequence[str] | None = None,
    ) -> None:
        """Labels for the ticks set by `set_ticks` on each axis given, in order."""
    def grid(self, visible: bool = True, *, axis: Literal["both", "x", "y"] = "both") -> None: ...
    def legend(
        self,
        *,
        location: LegendLocation = "best",
        frame: bool = True,
        title: str | None = None,
        fontsize: float | None = None,
        columns: int = 1,
    ) -> None: ...
    def set_aspect(self, aspect: Literal["auto", "equal"] | float) -> None: ...
    def margins(self, *margins: float, x: float | None = None, y: float | None = None) -> None: ...
    def set_facecolor(self, color: ColorLike) -> None: ...
    def set_frame_on(self, on: bool) -> None: ...
    def set_axis_off(self) -> None:
        """Hide the frame, ticks, tick labels and axis labels."""
    def set_axis_on(self) -> None: ...
    def set_view(self, elevation: float | None = None, azimuth: float | None = None) -> None: ...
    def set_rotation(self, period: float | None = 12.0, *, frames: int = 120) -> None:
        """How 3D axes turn in SVG and AVIF output: a turn every `period`
        seconds, or still with `None`. Negative periods turn clockwise. AVIF
        output shows `frames` frames per turn."""

class Line:
    """A line, returned by `Axes.line`."""

    def get_label(self) -> str | None: ...
    def set_label(self, label: str) -> None: ...
    def set_color(self, color: ColorLike) -> None: ...
    def set_linewidth(self, width: float) -> None: ...
    def set_linestyle(self, style: str) -> None: ...
    def set_marker(self, marker: str) -> None: ...
    def set_markersize(self, size: float) -> None: ...
    def set_alpha(self, alpha: float) -> None: ...
    def set_zorder(self, level: float) -> None: ...
    def __len__(self) -> int: ...

class Scatter:
    """A scatter plot, returned by `Axes.scatter`."""

    def get_label(self) -> str | None: ...
    def set_label(self, label: str) -> None: ...
    def set_alpha(self, alpha: float) -> None: ...
    def set_colormap(self, colormap: str) -> None: ...
    def set_color_range(self, min: float | None = None, max: float | None = None) -> None: ...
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
    def set_colormap(self, colormap: str) -> None: ...
    def set_color_range(self, min: float | None = None, max: float | None = None) -> None: ...
    def set_alpha(self, alpha: float) -> None: ...
    def set_zorder(self, level: float) -> None: ...
    def __len__(self) -> int: ...

class BoxStatistics(TypedDict):
    """What a box shows of a set of values."""

    median: float
    #: The first and the third quartiles, where the box ends.
    quartiles: tuple[float, float]
    #: Where the whiskers end.
    whiskers: tuple[float, float]
    #: The values past the whiskers, in order.
    outliers: list[float]

class BoxPlot:
    """A box plot, returned by `Axes.boxplot`."""

    def get_statistics(self) -> list[BoxStatistics | None]:
        """What each box shows, or `None` for a set with no finite values."""
    def get_label(self) -> str | None: ...
    def set_label(self, label: str) -> None: ...
    def set_color(self, color: ColorLike) -> None: ...
    def set_edgecolor(self, color: ColorLike) -> None: ...
    def set_linewidth(self, width: float) -> None: ...
    def set_alpha(self, alpha: float) -> None: ...
    def set_zorder(self, level: float) -> None: ...
    def __len__(self) -> int: ...

class BoxPlot3D:
    """A 3D box plot, returned by `Axes.boxplot`."""

    def get_statistics(self) -> list[list[BoxStatistics | None]]:
        """What each box shows, in rows as the sets of values are, or `None`
        for a set with no finite values."""
    def get_label(self) -> str | None: ...
    def set_label(self, label: str) -> None: ...
    def set_color(self, color: ColorLike) -> None: ...
    def set_edgecolor(self, color: ColorLike) -> None: ...
    def set_linewidth(self, width: float) -> None: ...
    def set_alpha(self, alpha: float) -> None: ...
    def set_zorder(self, level: float) -> None: ...
    def __len__(self) -> int: ...

class Contour:
    """A contour plot, returned by `Axes.contour`."""

    def get_levels(self) -> list[float]:
        """The levels lines are drawn at and bands fill between, in order."""
    def set_color(self, color: ColorLike) -> None: ...
    def set_colormap(self, colormap: str) -> None: ...
    def set_color_range(self, min: float | None = None, max: float | None = None) -> None: ...
    def set_linewidth(self, width: float) -> None: ...
    def set_linestyle(self, style: str) -> None: ...
    def set_alpha(self, alpha: float) -> None: ...
    def set_zorder(self, level: float) -> None: ...

class Contour3D:
    """A 3D contour plot, returned by `Axes.contour3d`."""

    def get_levels(self) -> list[float]:
        """The levels lines are drawn at, in order."""
    def set_color(self, color: ColorLike) -> None: ...
    def set_colormap(self, colormap: str) -> None: ...
    def set_color_range(self, min: float | None = None, max: float | None = None) -> None: ...
    def set_linewidth(self, width: float) -> None: ...
    def set_linestyle(self, style: str) -> None: ...
    def set_alpha(self, alpha: float) -> None: ...
    def set_zorder(self, level: float) -> None: ...

class Surface:
    """A surface, returned by `Axes.surface`."""

    def set_color(self, color: ColorLike) -> None: ...
    def set_colormap(self, colormap: str) -> None: ...
    def set_color_range(self, min: float | None = None, max: float | None = None) -> None: ...
    def set_alpha(self, alpha: float) -> None: ...
    def set_zorder(self, level: float) -> None: ...
    def __len__(self) -> int: ...

class Mesh:
    """A mesh over a grid, returned by `Axes.mesh`."""

    def set_color(self, color: ColorLike) -> None: ...
    def set_linewidth(self, width: float) -> None: ...
    def set_alpha(self, alpha: float) -> None: ...
    def set_zorder(self, level: float) -> None: ...
    def __len__(self) -> int: ...

class Heatmap:
    """A heatmap, returned by `Axes.heatmap`."""

    def set_colormap(self, colormap: str) -> None: ...
    def set_color_range(self, min: float | None = None, max: float | None = None) -> None: ...
    def set_alpha(self, alpha: float) -> None: ...
    def set_zorder(self, level: float) -> None: ...
    def __len__(self) -> int: ...

class Heatmap3D:
    """A 3D heatmap, returned by `Axes.heatmap`."""

    def set_colormap(self, colormap: str) -> None: ...
    def set_color_range(self, min: float | None = None, max: float | None = None) -> None: ...
    def set_alpha(self, alpha: float) -> None: ...
    def set_zorder(self, level: float) -> None: ...
    def __len__(self) -> int: ...

class Histogram:
    """A histogram, returned by `Axes.histogram`."""

    def get_edges(self) -> list[float]:
        """The edges of the bins, one more than there are bins."""
    def get_heights(self) -> list[float]:
        """The height of each bin."""
    def get_label(self) -> str | None: ...
    def set_label(self, label: str) -> None: ...
    def set_color(self, color: ColorLike) -> None: ...
    def set_alpha(self, alpha: float) -> None: ...
    def set_zorder(self, level: float) -> None: ...
    def __len__(self) -> int: ...

class Histogram3D:
    """A 3D histogram, returned by `Axes.histogram` given x and y."""

    def get_x_edges(self) -> list[float]:
        """The edges of the bins along x, one more than there are bins."""
    def get_y_edges(self) -> list[float]:
        """The edges of the bins along y, one more than there are bins."""
    def get_heights(self) -> list[list[float]]:
        """The height of each bin: a row for each bin along y, with a height
        for each bin along x."""
    def get_label(self) -> str | None: ...
    def set_label(self, label: str) -> None: ...
    def set_color(self, color: ColorLike) -> None: ...
    def set_colormap(self, colormap: str) -> None: ...
    def set_color_range(self, min: float | None = None, max: float | None = None) -> None: ...
    def set_alpha(self, alpha: float) -> None: ...
    def set_zorder(self, level: float) -> None: ...
    def __len__(self) -> int: ...

class Quiver:
    """A quiver plot, returned by `Axes.quiver`."""

    def set_color(self, color: ColorLike) -> None: ...
    def set_colormap(self, colormap: str) -> None:
        """Color through `colormap`: by the values if given, or else by how
        long the vectors are."""
    def set_color_range(self, min: float | None = None, max: float | None = None) -> None: ...
    def set_linewidth(self, width: float) -> None: ...
    def set_headsize(self, size: float) -> None: ...
    def set_alpha(self, alpha: float) -> None: ...
    def set_zorder(self, level: float) -> None: ...

class Quiver3D:
    """A 3D quiver plot, returned by `Axes.quiver`."""

    def set_color(self, color: ColorLike) -> None: ...
    def set_colormap(self, colormap: str) -> None:
        """Color through `colormap`: by the values if given, or else by how
        long the vectors are."""
    def set_color_range(self, min: float | None = None, max: float | None = None) -> None: ...
    def set_linewidth(self, width: float) -> None: ...
    def set_headsize(self, size: float) -> None: ...
    def set_alpha(self, alpha: float) -> None: ...
    def set_zorder(self, level: float) -> None: ...

class Streamplot:
    """A stream plot, returned by `Axes.streamplot`."""

    def set_color(self, color: ColorLike) -> None: ...
    def set_colormap(self, colormap: str) -> None:
        """Color through `colormap`: by the values if given, or else by how
        long the vectors are."""
    def set_color_range(self, min: float | None = None, max: float | None = None) -> None: ...
    def set_linewidth(self, width: float) -> None: ...
    def set_headsize(self, size: float) -> None: ...
    def set_alpha(self, alpha: float) -> None: ...
    def set_zorder(self, level: float) -> None: ...

class Streamplot3D:
    """A 3D stream plot, returned by `Axes.streamplot`."""

    def set_color(self, color: ColorLike) -> None: ...
    def set_colormap(self, colormap: str) -> None:
        """Color through `colormap`: by the values if given, or else by how
        long the vectors are."""
    def set_color_range(self, min: float | None = None, max: float | None = None) -> None: ...
    def set_linewidth(self, width: float) -> None: ...
    def set_headsize(self, size: float) -> None: ...
    def set_alpha(self, alpha: float) -> None: ...
    def set_zorder(self, level: float) -> None: ...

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
    """Paths, nodes and figures in centimeters, behind `sakz.tikz.Canvas`, which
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
        padding: float | None,
        minimum_size: float,
        draw: ColorLike | None,
        linewidth: float,
        linestyle: str,
        fill: ColorLike | None,
    ) -> int: ...
    def add_figure(
        self,
        figure: Figure,
        at: tuple[float, float],
        *,
        anchor: str,
        x_vector: tuple[float, float],
        y_vector: tuple[float, float],
    ) -> None: ...
    def node_anchor(self, index: int, anchor: str) -> tuple[float, float]: ...
    def node_border_at(self, index: int, degrees: float) -> tuple[float, float]: ...
    def node_border_toward(
        self, index: int, point: tuple[float, float]
    ) -> tuple[float, float]: ...
    def figure(self, *, padding: float, dpi: float) -> Figure: ...
