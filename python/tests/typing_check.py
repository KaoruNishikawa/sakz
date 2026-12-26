"""Expected types of the public API, checked by mypy in `test_typing.py`.

Not run by pytest.
"""

import numpy as np
from typing_extensions import assert_type

import sakz


def check_subplots(n: int, squeeze: bool) -> None:
    assert_type(sakz.subplots(), tuple[sakz.Figure, sakz.Axes])
    assert_type(sakz.subplots(1, 1), tuple[sakz.Figure, sakz.Axes])
    assert_type(sakz.subplots(1, 3), tuple[sakz.Figure, list[sakz.Axes]])
    assert_type(sakz.subplots(columns=3), tuple[sakz.Figure, list[sakz.Axes]])
    assert_type(sakz.subplots(2), tuple[sakz.Figure, list[sakz.Axes]])
    assert_type(sakz.subplots(2, 1), tuple[sakz.Figure, list[sakz.Axes]])
    assert_type(sakz.subplots(2, 2), tuple[sakz.Figure, list[list[sakz.Axes]]])
    assert_type(
        sakz.subplots(1, 1, squeeze=False), tuple[sakz.Figure, list[list[sakz.Axes]]]
    )
    assert_type(
        sakz.subplots(n, n, squeeze=squeeze),
        tuple[sakz.Figure, sakz.Axes | list[sakz.Axes] | list[list[sakz.Axes]]],
    )

    fig = sakz.figure()
    assert_type(fig.subplots(), sakz.Axes)
    assert_type(fig.subplots(1, 4), list[sakz.Axes])
    assert_type(fig.subplots(3, 3), list[list[sakz.Axes]])


def check_axes() -> None:
    fig, ax = sakz.subplots()
    sc = ax.scatter([1, 2], [3, 4], values=[0.1, 0.2], marker="o")
    assert_type(sc, sakz.Scatter)
    assert_type(fig.colorbar(sc, label="value"), sakz.Colorbar)
    assert_type(ax.get_limits("x"), tuple[float, float])
    assert_type(ax.figure, sakz.Figure)
    assert_type(fig.axes, list[sakz.Axes])
    assert_type(fig.dpi, float)
    line = ax.line([1, 2], [3, 4], format="r--o", linewidth=2, label="line")
    assert_type(line, sakz.Line)
    assert_type(ax.line([1, 2, 3]), sakz.Line)
    assert_type(ax.line([1, 2], [3, 4], [5, 6], linestyle="None"), sakz.Line)
    assert_type(ax.bar(["a", "b"], [3, 4], bottom=[1, 2], color=["red", "blue"]), sakz.Bar)
    assert_type(ax.barh([1, 2], [3, 4], height=0.5, left=1), sakz.Bar)
    bars = ax.bar3d([0, 1], ["x"], [[1, 2]], colormap="viridis")
    assert_type(bars, sakz.Bar3D)
    assert_type(fig.colorbar(bars), sakz.Colorbar)
    heatmap = ax.heatmap([[1, 2], [3, 4]], annotate=True, decimals=1)
    assert_type(heatmap, sakz.Heatmap)
    assert_type(ax.heatmap(["a", "b"], [0, 1], [[1, 2], [3, 4]]), sakz.Heatmap)
    assert_type(fig.colorbar(heatmap), sakz.Colorbar)
    cells = ax.heatmap([0], [0, 1], ["low"], [[[1], [2]]], size=0.5)
    assert_type(cells, sakz.Heatmap3D)
    assert_type(fig.colorbar(cells), sakz.Colorbar)
    histogram = ax.histogram([1, 2, 2, 3], bins=[0, 2, 4], statistic="density", style="step")
    assert_type(histogram, sakz.Histogram)
    assert_type(histogram.get_heights(), list[float])
    assert_type(ax.histogram([1, 2], bins=4, bin_scale="log", orientation="horizontal"), sakz.Histogram)
    joint = ax.histogram([1, 2], [3, 4], x_bins=4, y_bins=[0, 2, 4], colormap="viridis")
    assert_type(joint, sakz.Histogram3D)
    assert_type(joint.get_heights(), list[list[float]])
    assert_type(fig.colorbar(joint), sakz.Colorbar)

    contour = ax.contour([[1, 2], [3, 4]], levels=[1.5, 2.5], style="filled", colormap="magma")
    assert_type(contour, sakz.Contour)
    assert_type(contour.get_levels(), list[float])
    assert_type(fig.colorbar(contour), sakz.Colorbar)
    assert_type(ax.contour(["a", "b"], [0, 1], [[1, 2], [3, 4]], levels=4), sakz.Contour)
    lifted = ax.contour3d([0, 1], [0, 1], [[1, 2], [3, 4]], linestyle="--", animate=False)
    assert_type(lifted, sakz.Contour3D)
    assert_type(fig.colorbar(lifted), sakz.Colorbar)
    assert_type(ax.contour3d([[1, 2], [3, 4]], levels=[1, 2, 3]), sakz.Contour3D)
    surface = ax.surface([0, 1], [0, 1], [[1, 2], [3, 4]], colormap="viridis", shade=True)
    assert_type(surface, sakz.Surface)
    assert_type(fig.colorbar(surface), sakz.Colorbar)
    mesh = ax.mesh([0, 1], [0, 1], [[1, 2], [3, 4]], color="k", linewidth=0.5)
    assert_type(mesh, sakz.Mesh)
    assert_type(len(ax.mesh([[1, 2], [3, 4]], alpha=0.5)), int)
    assert_type(ax.mesh([[1, 2], [3, 4]], strides=(2, 1)), sakz.Mesh)

    boxes = ax.boxplot([[1, 2, 3], [2, 3, 4]], whiskers="extremes", label="sets")
    assert_type(boxes, sakz.BoxPlot)
    statistics = boxes.get_statistics()[0]
    if statistics is not None:
        assert_type(statistics["whiskers"], tuple[float, float])
    assert_type(ax.boxplot(["a"], [[1, 2, 3]], whiskers=(5, 95)), sakz.BoxPlot)
    assert_type(ax.boxplot([1, 2, 3], orientation="horizontal"), sakz.BoxPlot)
    boxes3d = ax.boxplot([0], [0], [[[1, 2, 3]]], depth=0.4, shade=False, animate=False)
    assert_type(boxes3d, sakz.BoxPlot3D)
    assert_type(boxes3d.get_statistics(), list[list[sakz._sakz.BoxStatistics | None]])

    grid_x, grid_y = np.meshgrid([0.0, 1.0], [0.0, 1.0])
    arrows = ax.quiver(grid_x, grid_y, -grid_y, grid_x, colormap="viridis", headsize=4)
    assert_type(arrows, sakz.Quiver)
    assert_type(fig.colorbar(arrows), sakz.Colorbar)
    arrows3d = ax.quiver([0], [0], [0], [1], [0], [0], length_scale=0.5, animate=False)
    assert_type(arrows3d, sakz.Quiver3D)
    streams = ax.streamplot([0, 1], [0, 1], [[1, 1], [1, 1]], [[0, 0], [0, 0]], density=2)
    assert_type(streams, sakz.Streamplot)
    assert_type(fig.colorbar(streams), sakz.Colorbar)
    layer = [[1.0, 1.0], [1.0, 1.0]]
    streams3d = ax.streamplot([0, 1], [0, 1], [0, 1], [layer] * 2, [layer] * 2, [layer] * 2)
    assert_type(streams3d, sakz.Streamplot3D)

def check_rejected() -> None:
    fig, ax = sakz.subplots()
    ax.set_scale(x="symlog")  # type: ignore[arg-type]
    ax.legend(location="top")  # type: ignore[arg-type]
    fig.save(42)  # type: ignore[arg-type]
    ax.line([1, 2], [3, 4], "r-")  # type: ignore[arg-type]
    ax.heatmap([0], [0], [0], [[[1]]], annotate=True)  # type: ignore[call-overload]
    ax.scatter([1, 2], [3, 4], 10)  # type: ignore[arg-type]
    ax.bar([1, 2], [3, 4], 0.5)  # type: ignore[call-arg]
    ax.line(x=[1, 2], y=[3, 4])  # type: ignore[call-overload]
    ax.histogram([1, 2], style="bar")  # type: ignore[call-overload]
    ax.histogram([1, 2], [3, 4], cumulative=True)  # type: ignore[call-overload]
    ax.contour([[1, 2], [3, 4]], style="dots")  # type: ignore[call-overload]
    ax.contour3d([[1, 2], [3, 4]], style="filled")  # type: ignore[call-overload]
    ax.surface([[1, 2], [3, 4]], levels=3)  # type: ignore[call-overload]
    ax.surface([[1, 2], [3, 4]], edgecolor="k")  # type: ignore[call-overload]
    ax.mesh([[1, 2], [3, 4]], colormap="viridis")  # type: ignore[call-overload]
    ax.boxplot([[1, 2]], whiskers="range")  # type: ignore[call-overload]
    ax.boxplot([0], [0], [[[1, 2]]], orientation="horizontal")  # type: ignore[call-overload]
    ax.quiver([0], [0], [1], [0], animate=True)  # type: ignore[call-overload]
    ax.streamplot([0, 1], [0, 1], [[1, 1], [1, 1]], [[0, 0], [0, 0]], levels=3)  # type: ignore[call-overload]


def check_preview() -> None:
    sakz.preview_format("png", max_svg_bytes=10_000)
    sakz.preview_format("jpeg")  # type: ignore[arg-type]


def check_numpy() -> None:
    fig, ax = sakz.subplots()
    x = np.linspace(0, 1, 10)
    assert_type(ax.scatter(x, x, x, size=x, values=x), sakz.Scatter)
    ax.scatter(x, x, values=np.zeros((10, 3)))
    assert_type(ax.line(x, np.sin(x)), sakz.Line)


def check_tikz() -> None:
    from sakz.tikz import Anchor, Canvas, Node, Point, Path, Polar, cycle

    c = Canvas()
    # fmt: off
    assert_type(Point(0, 0) -- Point(1, 0), Path)
    assert_type(Point(0, 0) -- Point(1, 0) -- cycle, Path)
    assert_type(Point(0, 0) -- +Point(1, 0) -- ++Polar(30, 1), Path)
    assert_type((0, 0) -- Point(1, 0), Path)
    assert_type(Point(0, 0) | -Point(1, 1), Path)
    # fmt: on
    assert_type(Point(0, 0).circle(1), Path)
    a = c.node("A", at=(0, 0), anchor="north east", draw=True)
    assert_type(a, Node)
    assert_type(a.north, Anchor)
    assert_type(a.angle(30), Anchor)
    c.draw(a.to(Point(1, 1), bend=30), arrows="->", linewidth="thick", color="red!30")
    c.node("A", anchor="top")  # type: ignore[arg-type]
    c.draw(Point(0, 0) -- Point(1, 0), linewidth="bold")  # type: ignore[arg-type]
