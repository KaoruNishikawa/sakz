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


#: A grid of 4 by 3 points and a vortex on it, turning counterclockwise.
GRID_X, GRID_Y = np.meshgrid(np.linspace(-1, 1, 4), np.linspace(-1, 1, 3))
VORTEX_U, VORTEX_V = -GRID_Y, GRID_X


def layers(value: float) -> list[list[list[float]]]:
    """A 3D field of 3 by 3 by 3 points, `value` at each."""
    return [[[value] * 3] * 3] * 3


class TestQuiver:
    def test_draws_an_arrow_at_each_point(self, fig_ax):
        fig, ax = fig_ax
        quiver = ax.quiver([0, 1, 2], [0, 0, 0], [1, 0, 1], [0, 1, 1])
        assert isinstance(quiver, sakz.Quiver)
        assert repr(quiver) == "<Quiver of arrows>"
        # One path in one color, with an outline of 7 corners for each arrow
        (arrows,) = [tag for tag in paths(fig.to_svg()) if "#1f77b4" in tag]
        assert arrows.count("z") == 3

    def test_flattens_grids(self, fig_ax):
        fig, ax = fig_ax
        ax.quiver(GRID_X, GRID_Y, VORTEX_U, VORTEX_V, color="black")
        # No point of the grid is at the center, so every arrow has a length
        (arrows,) = [tag for tag in paths(fig.to_svg()) if 'fill="#000000"' in tag]
        assert arrows.count("z") == 12

    def test_colors_by_length_or_values(self, fig_ax):
        fig, ax = fig_ax
        quiver = ax.quiver(GRID_X, GRID_Y, VORTEX_U, VORTEX_V, colormap="plasma")
        assert fig.colorbar(quiver, label="speed") is not None
        values = ax.quiver([0, 1], [0, 0], [1, 1], [0, 0], values=[0, 1], alpha=0.5)
        assert fig.colorbar(values) is not None
        assert 'fill-opacity="0.5"' in fig.to_svg()

    def test_needs_colors_for_a_colorbar(self, fig_ax):
        fig, ax = fig_ax
        quiver = ax.quiver([0], [0], [1], [0])
        with pytest.raises(ValueError, match="give them 'values' or a 'colormap'"):
            fig.colorbar(quiver)

    def test_scales_arrows(self, ax):
        ax.quiver([0], [0], [1], [0], length_scale=3)
        assert ax.get_limits("x")[1] >= 3

    def test_checks_arguments(self, ax):
        with pytest.raises(TypeError, match=r"quiver takes \(x, y, u, v\)"):
            ax.quiver([0], [0], [1])
        with pytest.raises(ValueError, match="x and v must have the same number of values"):
            ax.quiver([0, 1], [0, 1], [1, 1], [0])
        with pytest.raises(ValueError, match="values must have a value for each arrow"):
            ax.quiver([0], [0], [1], [0], values=[1, 2])
        with pytest.raises(ValueError, match="not both"):
            ax.quiver([0], [0], [1], [0], color="red", colormap="viridis")
        with pytest.raises(ValueError, match="length_scale must be above 0"):
            ax.quiver([0], [0], [1], [0], length_scale=0)
        with pytest.raises(ValueError, match="'animate' only applies to 3D quiver plots"):
            ax.quiver([0], [0], [1], [0], animate=True)


class TestQuiver3D:
    def test_turns_arrows_in_3d(self, fig_ax):
        fig, ax = fig_ax
        quiver = ax.quiver([0, 1], [0, 1], [0, 1], [1, 0], [0, 1], [1, 1], colormap="viridis")
        assert isinstance(quiver, sakz.Quiver3D)
        assert 'class="szv"' in fig.to_svg()
        assert fig.colorbar(quiver) is not None

    def test_draws_still_arrows_as_lines(self, fig_ax):
        fig, ax = fig_ax
        ax.quiver([0, 1], [0, 1], [0, 1], [1, 0], [0, 1], [1, 1], color="black", animate=False)
        svg = fig.to_svg()
        assert 'class="szv"' not in svg
        # Shafts and heads in one path of strokes
        assert re.search(r'<path d="m[^"]*" stroke="#000000"', svg)


class TestStreamplot:
    def test_follows_a_uniform_field(self, fig_ax):
        fig, ax = fig_ax
        x = np.linspace(0, 1, 5)
        streams = ax.streamplot(x, x, np.ones((5, 5)), np.zeros((5, 5)), density=0.2)
        assert isinstance(streams, sakz.Streamplot)
        assert repr(streams) == "<Streamplot of streamlines>"
        svg = fig.to_svg()
        # 6 lines across the grid, each with an arrowhead
        (lines,) = [tag for tag in paths(svg) if "#1f77b4" in tag and "stroke" in tag]
        assert lines.count("m") == 6
        (heads,) = [tag for tag in paths(svg) if 'fill="#1f77b4"' in tag]
        assert heads.count("z") == 6

    def test_colors_by_speed_or_values(self, fig_ax):
        fig, ax = fig_ax
        x, y = np.linspace(-1, 1, 4), np.linspace(-1, 1, 3)
        speed = ax.streamplot(x, y, VORTEX_U, VORTEX_V, colormap="magma", linewidth=2)
        assert fig.colorbar(speed) is not None
        given = ax.streamplot(x, y, VORTEX_U, VORTEX_V, values=GRID_X, color_range=(-2, 2))
        assert fig.colorbar(given) is not None

    def test_checks_arguments(self, ax):
        x, y = np.linspace(-1, 1, 4), np.linspace(-1, 1, 3)
        with pytest.raises(ValueError, match="u must have a row for each y"):
            ax.streamplot(x, y, VORTEX_U.T, VORTEX_V)
        with pytest.raises(ValueError, match="values must have a row for each y"):
            ax.streamplot(x, y, VORTEX_U, VORTEX_V, values=GRID_X.T)
        with pytest.raises(ValueError, match="density must be above 0"):
            ax.streamplot(x, y, VORTEX_U, VORTEX_V, density=0)
        with pytest.raises(TypeError, match=r"streamplot takes \(x, y, u, v\)"):
            ax.streamplot(x, y, VORTEX_U)


class TestStreamplot3D:
    def test_turns_lines_in_3d(self, fig_ax):
        fig, ax = fig_ax
        axis = [0, 1, 2]
        streams = ax.streamplot(axis, axis, axis, layers(0), layers(0), layers(1))
        assert isinstance(streams, sakz.Streamplot3D)
        assert 'class="szv"' in fig.to_svg()

    def test_checks_layers(self, ax):
        axis = [0, 1, 2]
        with pytest.raises(ValueError, match="w must have a layer for each z"):
            ax.streamplot(axis, axis, axis, layers(0), layers(0), layers(1)[:2])
        with pytest.raises(ValueError, match="'animate' only applies to 3D stream plots"):
            ax.streamplot(axis, axis, [[0] * 3] * 3, [[0] * 3] * 3, animate=False)
