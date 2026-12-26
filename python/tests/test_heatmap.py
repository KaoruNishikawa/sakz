import re

import numpy as np
import pytest

import sakz


@pytest.fixture
def fig_ax():
    return sakz.subplots()


@pytest.fixture
def ax(fig_ax):
    return fig_ax[1]


def paths(svg: str) -> list[str]:
    return re.findall(r"<path [^>]*>", svg)


def texts(svg: str) -> list[str]:
    return [t.strip() for t in re.findall(r"<text[^>]*>([^<]*)</text>", svg)]


class TestHeatmap:
    def test_returns_the_heatmap(self, ax):
        heatmap = ax.heatmap([[1, 2, 3], [4, 5, 6]])
        assert isinstance(heatmap, sakz.Heatmap)
        assert len(heatmap) == 6
        # NOTE: Cells around the indices, with no margins
        assert ax.get_limits("x") == pytest.approx((-0.5, 2.5))
        assert ax.get_limits("y") == pytest.approx((-0.5, 1.5))

    def test_places_cells_at_their_centers(self, ax):
        ax.heatmap([0, 1, 3], [10], [[1, 2, 3]])
        assert ax.get_limits("x") == pytest.approx((-0.5, 4.0))
        assert ax.get_limits("y") == pytest.approx((9.5, 10.5))

    def test_accepts_a_2d_array(self, fig_ax):
        fig, ax = fig_ax
        values = np.arange(12, dtype=float).reshape(3, 4)
        values[0, 0] = np.nan
        ax.heatmap(values)
        # NOTE: The cell with NaN is left empty
        cells = [p for p in paths(fig.to_svg()) if re.search(r'd="M[^"]*H[^"]*V[^"]*H[^"]*Z"', p)]
        assert len(cells) >= 11

    def test_takes_categories(self, fig_ax):
        fig, ax = fig_ax
        ax.heatmap(["Mon", "Tue"], ["AM", "PM"], [[1, 2], [3, 4]])
        assert {"Mon", "Tue", "AM", "PM"} <= set(texts(fig.to_svg()))

    def test_writes_values_in_cells(self, fig_ax):
        fig, ax = fig_ax
        ax.heatmap([[0.25, 1.5], [2, 3.14159]], annotate=True)
        assert {"0.25", "1.5", "2", "3.14"} <= set(texts(fig.to_svg()))
        ax.heatmap([[0.25, 1.5]], annotate=True, decimals=3, fontsize=6)
        assert {"0.250", "1.500"} <= set(texts(fig.to_svg()))

    def test_rasterizes_on_request(self, fig_ax):
        fig, ax = fig_ax
        ax.heatmap(np.ones((50, 50)), rasterize=True)
        assert fig.to_svg().count("<image") == 1

    def test_shows_a_colorbar(self, fig_ax):
        fig, ax = fig_ax
        heatmap = ax.heatmap([[1, 2]], colormap="magma", color_range=(0, 10))
        fig.colorbar(heatmap, label="count")
        svg = fig.to_svg()
        assert "count" in texts(svg)
        assert "10" in texts(svg)

    @pytest.mark.parametrize(
        ("args", "message"),
        [
            (([0, 1], [0, 1], [[1, 2]]), "values must have a row for each y: 2 rows, got 1"),
            (
                ([0, 1], [0], [[1]]),
                "each row of values must have a value for each x: 2, got 1 in row 0",
            ),
            (([[1, 2], [3]],), "each row of values must have a value for each x: 2, got 1 in row 1"),
        ],
    )
    def test_checks_the_shape_of_values(self, ax, args, message):
        with pytest.raises(ValueError, match=re.escape(message)):
            ax.heatmap(*args)

    @pytest.mark.parametrize(
        ("kwargs", "message"),
        [
            ({"size": 0.5}, "'size' only applies to 3D heatmaps"),
            ({"animate": True}, "'animate' only applies to 3D heatmaps"),
            ({"decimals": 2}, "give annotate=True"),
            ({"fontsize": 8, "annotate": False}, "give annotate=True"),
            ({"linewidth": -1}, "linewidth must not be negative"),
            ({"alpha": 2}, "alpha must be within 0..1"),
            ({"colormap": "nope"}, "nope"),
        ],
    )
    def test_checks_arguments(self, ax, kwargs, message):
        with pytest.raises(ValueError, match=re.escape(message)):
            ax.heatmap([[1]], **kwargs)

    def test_takes_one_three_or_four_arrays(self, ax):
        with pytest.raises(TypeError, match=r"\(values\), \(x, y, values\) or \(x, y, z, values\)"):
            ax.heatmap([0], [[1]])


class TestHeatmap3D:
    def test_returns_the_heatmap(self, ax):
        values = np.arange(24, dtype=float).reshape(2, 3, 4)
        heatmap = ax.heatmap(np.arange(4), np.arange(3), np.arange(2), values, animate=False)
        assert isinstance(heatmap, sakz.Heatmap3D)
        assert len(heatmap) == 24
        assert ax.get_limits("z") == pytest.approx((-0.5, 1.5))

    def test_draws_three_faces_of_each_box(self, fig_ax):
        fig, ax = fig_ax
        values = np.ones((2, 2, 2))
        values[1, 1, 1] = np.nan
        ax.heatmap([0, 1], [0, 1], [0, 1], values, size=0.5, animate=False)
        faces = [p for p in paths(fig.to_svg()) if "fill=" in p]
        assert len(faces) >= 7 * 3

    def test_turns_with_a_group_for_each_quarter(self, fig_ax):
        fig, ax = fig_ax
        ax.heatmap([0, 1], [0], [0], [[[1, 2]]])
        ax.set_rotation(4.0, frames=8)
        # NOTE: The frame's quarters as well as the cells'
        assert fig.to_svg().count('class="szq"') >= 4

    def test_shows_a_colorbar(self, fig_ax):
        fig, ax = fig_ax
        heatmap = ax.heatmap([0, 1], [0], ["low"], [[[1, 2]]], animate=False)
        fig.colorbar(heatmap, label="density")
        svg = fig.to_svg()
        assert {"density", "low"} <= set(texts(svg))

    @pytest.mark.parametrize(
        ("values", "message"),
        [
            ([[[1, 2]]], "values must have a layer for each z: 2 layers, got 1"),
            ([[[1, 2]], [[1, 2], [3, 4]]], "values must have a row for each y in layer 1: 1 rows, got 2"),
            ([[[1, 2]], [[1]]], "each row of values must have a value for each x: 2, got 1 in layer 1, row 0"),
        ],
    )
    def test_checks_the_shape_of_values(self, ax, values, message):
        with pytest.raises(ValueError, match=re.escape(message)):
            ax.heatmap([0, 1], [0], [0, 1], values)

    @pytest.mark.parametrize(
        ("kwargs", "message"),
        [
            ({"annotate": True}, "'annotate' only applies to 2D heatmaps"),
            ({"rasterize": True}, "'rasterize' only applies to 2D heatmaps"),
            ({"size": 1.5}, "size must be within 0..1, got 1.5"),
        ],
    )
    def test_checks_arguments(self, ax, kwargs, message):
        with pytest.raises(ValueError, match=re.escape(message)):
            ax.heatmap([0], [0], [0], [[[1]]], **kwargs)
