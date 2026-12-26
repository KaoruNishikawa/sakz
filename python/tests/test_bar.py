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


class TestBar:
    def test_returns_the_bars(self, ax):
        bars = ax.bar([1, 2, 3], [3, 2, 1], label="bars")
        assert isinstance(bars, sakz.Bar)
        assert len(bars) == 3
        assert bars.get_label() == "bars"
        assert repr(bars) == "<Bar of 3 bars>"

    def test_starts_the_value_axis_at_the_base(self, ax):
        ax.bar([0, 1], [2, 4])
        assert ax.get_limits("y") == pytest.approx((0.0, 4.2))
        assert ax.get_limits("x") == pytest.approx((-0.49, 1.49))

    def test_places_categories_in_order(self, fig_ax):
        fig, ax = fig_ax
        ax.bar(["apple", "banana"], [3, 5], width=0.4, offset=-0.2)
        ax.bar(["banana", "cherry"], [1, 2], width=0.4, offset=0.2)
        assert ax.get_limits("x") == pytest.approx((-0.4 - 0.14, 2.4 + 0.14))
        svg = fig.to_svg()
        assert [t for t in texts(svg) if t.isalpha()] == ["apple", "banana", "cherry"]

    def test_stacks_bars_on_bottoms(self, ax):
        ax.bar(["a", "b"], [1, 2])
        ax.bar(["a", "b"], [3, 4], bottom=np.array([1.0, 2.0]))
        assert ax.get_limits("y")[1] == pytest.approx(6.3)

    def test_colors_each_bar(self, fig_ax):
        fig, ax = fig_ax
        ax.bar([1, 2], [1, 2], color=["red", "blue"], edgecolor="black", linewidth=2)
        svg = fig.to_svg()
        assert 'fill="#ff0000"' in svg and 'fill="#0000ff"' in svg
        assert svg.count('stroke="#000000"') >= 2

    def test_barh_grows_along_x(self, ax):
        ax.barh(["a", "b", "c"], [1, 2, 3], height=0.5, left=1)
        assert ax.get_limits("x") == pytest.approx((1.0, 4.15))
        assert ax.get_limits("y") == pytest.approx((-0.375, 2.375))

    def test_shows_in_the_legend(self, fig_ax):
        fig, ax = fig_ax
        ax.bar([1], [1], label="2025")
        ax.legend()
        assert "2025" in texts(fig.to_svg())

    @pytest.mark.parametrize(
        ("kwargs", "message"),
        [
            ({"bottom": [0, 1, 2]}, "'bottom' must have 1 or 2 elements"),
            ({"color": ["red"] * 3}, "'color' must have 1 or 2 elements"),
            ({"width": -1}, "width must not be negative"),
            ({"alpha": 2}, "alpha must be within 0..1"),
            ({"label": "$\\frac{$"}, "cannot typeset"),
        ],
    )
    def test_checks_arguments(self, ax, kwargs, message):
        with pytest.raises(ValueError, match=re.escape(message)):
            ax.bar([1, 2], [1, 2], **kwargs)

    def test_checks_lengths(self, ax):
        with pytest.raises(ValueError, match="same length"):
            ax.bar([1, 2], [1, 2, 3])

    def test_left_names_the_base_of_barh(self, ax):
        with pytest.raises(ValueError, match="'left' must have 1 or 2 elements"):
            ax.barh([1, 2], [1, 2], left=[0, 1, 2])


class TestBar3D:
    def test_returns_the_bars(self, ax):
        bars = ax.bar3d([0, 1, 2], [0, 1], [[1, 2, 3], [4, 5, 6]], label="grid")
        assert isinstance(bars, sakz.Bar3D)
        assert len(bars) == 6
        assert bars.get_label() == "grid"
        assert ax.get_limits("z") == pytest.approx((0.0, 6.3))

    def test_accepts_a_2d_array(self, fig_ax):
        fig, ax = fig_ax
        z = np.arange(12, dtype=float).reshape(3, 4)
        ax.bar3d(np.arange(4), np.arange(3), z, animate=False)
        # NOTE: Three faces of each bar
        assert len(paths(fig.to_svg())) >= 12 * 3

    def test_turns_with_a_group_for_each_quarter(self, fig_ax):
        fig, ax = fig_ax
        ax.bar3d([0, 1], [0, 1], [[1, 2], [3, 4]])
        ax.set_rotation(4.0, frames=8)
        # NOTE: The frame's quarters as well as the bars'
        assert fig.to_svg().count('class="szq"') >= 4

    def test_takes_categories(self, fig_ax):
        fig, ax = fig_ax
        ax.bar3d(["a", "b"], ["x", "y", "z"], np.ones((3, 2)), animate=False)
        svg = fig.to_svg()
        assert {"a", "b", "x", "y", "z"} <= set(texts(svg))

    def test_shows_a_colorbar_of_heights(self, fig_ax):
        fig, ax = fig_ax
        bars = ax.bar3d([0, 1], [0], [[1, 2]], colormap="viridis")
        fig.colorbar(bars, label="height")
        assert "height" in texts(fig.to_svg())

    def test_needs_a_cmap_for_a_colorbar(self, fig_ax):
        fig, ax = fig_ax
        bars = ax.bar3d([0, 1], [0], [[1, 2]])
        with pytest.raises(ValueError, match="give them a 'colormap'"):
            fig.colorbar(bars)

    @pytest.mark.parametrize(
        ("z", "message"),
        [
            ([[1, 2]], "z must have a row for each y: 2 rows, got 1"),
            ([[1, 2], [3]], "each row of z must have a height for each x: 2, got 1 in row 1"),
        ],
    )
    def test_checks_the_shape_of_z(self, ax, z, message):
        with pytest.raises(ValueError, match=re.escape(message)):
            ax.bar3d([0, 1], [0, 1], z)

    def test_takes_color_or_cmap(self, ax):
        with pytest.raises(ValueError, match="not both"):
            ax.bar3d([0], [0], [[1]], color="red", colormap="viridis")
