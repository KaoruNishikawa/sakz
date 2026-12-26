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


def strokes(svg: str) -> list[str]:
    return re.findall(r'<path [^>]*fill="none"[^>]*>', svg)


#: A peak of 4 in the middle of a 3 by 3 grid.
PEAK = [[0, 1, 0], [1, 4, 1], [0, 1, 0]]


class TestContour:
    def test_returns_the_contour(self, ax):
        contour = ax.contour([0, 1, 2], [0, 1, 2], PEAK)
        assert isinstance(contour, sakz.Contour)
        assert contour.get_levels() == pytest.approx([0.5, 1, 1.5, 2, 2.5, 3, 3.5])
        assert repr(contour) == "<Contour of 7 levels>"

    def test_takes_levels_or_a_count(self, ax):
        assert ax.contour(PEAK, levels=[1, 3]).get_levels() == [1, 3]
        assert ax.contour(PEAK, levels=2).get_levels() == [2]
        filled = ax.contour(PEAK, levels=2, style="filled")
        assert filled.get_levels() == [0, 2, 4]

    def test_draws_a_line_for_each_level(self, fig_ax):
        fig, ax = fig_ax
        ax.contour(np.array(PEAK, dtype=float), levels=[1.5, 2.5], linestyle="--")
        lines = strokes(fig.to_svg())
        assert len(lines) == 2
        assert all("stroke-dasharray" in line for line in lines)

    def test_fills_bands(self, fig_ax):
        fig, ax = fig_ax
        contour = ax.contour(PEAK, levels=[0, 2, 4], style="filled", colormap="magma", alpha=0.5)
        svg = fig.to_svg()
        assert 'opacity="0.5"' in svg
        assert fig.colorbar(contour) is not None

    def test_puts_lines_over_bands(self, fig_ax):
        fig, ax = fig_ax
        ax.contour(PEAK, style="filled")
        ax.contour(PEAK, color="black", linewidth=0.5)
        svg = fig.to_svg()
        assert svg.index('fill="none"') > svg.index("fill=")

    def test_names_positions_of_categories(self, fig_ax):
        fig, ax = fig_ax
        ax.contour(["a", "b", "c"], [0, 1, 2], PEAK)
        assert ">b<" in fig.to_svg().replace("\n", "")

    def test_one_color_has_no_colorbar(self, fig_ax):
        fig, ax = fig_ax
        contour = ax.contour(PEAK, color="red")
        assert 'stroke="#ff0000"' in fig.to_svg()
        with pytest.raises(ValueError, match="give them a 'colormap'"):
            fig.colorbar(contour)

    def test_sets_the_look_later(self, fig_ax):
        fig, ax = fig_ax
        contour = ax.contour(PEAK, levels=[2])
        contour.set_color("blue")
        contour.set_linewidth(3)
        contour.set_linestyle(":")
        contour.set_zorder(5)
        line = strokes(fig.to_svg())[0]
        assert 'stroke="#0000ff"' in line
        # NOTE: 3 points at 100 dpi
        assert 'stroke-width="4.17"' in line
        with pytest.raises(ValueError, match="not a valid line style"):
            contour.set_linestyle("wavy")

    @pytest.mark.parametrize(
        ("kwargs", "message"),
        [
            ({"levels": 0}, "levels must be at least 1"),
            ({"levels": []}, "levels must have at least 1 level"),
            ({"levels": [2, 1]}, "levels must be finite and increase"),
            ({"levels": [1, float("nan")]}, "levels must be finite and increase"),
            ({"style": "dots"}, "not a valid contour style"),
            ({"color": "red", "colormap": "viridis"}, "give 'color' or 'colormap'"),
            ({"linewidth": -1}, "linewidth"),
            ({"alpha": 2}, "alpha"),
        ],
    )
    def test_checks_arguments(self, ax, kwargs, message):
        with pytest.raises(ValueError, match=message):
            ax.contour(PEAK, **kwargs)

    def test_checks_the_data(self, ax):
        with pytest.raises(TypeError, match=r"contour takes \(values\) or \(x, y, values\)"):
            ax.contour([0, 1], PEAK)
        with pytest.raises(ValueError, match="values must have a row for each y"):
            ax.contour([0, 1, 2], [0, 1], PEAK)
        with pytest.raises(ValueError, match="a value for each x"):
            ax.contour([0, 1], [0, 1, 2], PEAK)


class TestContour3D:
    def test_lifts_lines_in_3d_axes(self, fig_ax):
        fig, ax = fig_ax
        contour = ax.contour3d([0, 1, 2], [0, 1, 2], PEAK, levels=[1.5, 2.5], colormap="plasma")
        assert isinstance(contour, sakz.Contour3D)
        assert repr(contour) == "<Contour3D of 2 levels>"
        assert 'class="szv"' in fig.to_svg()
        ax.set_rotation(None)
        assert len(strokes(fig.to_svg())) >= 2
        assert fig.colorbar(contour) is not None

    def test_turns_unless_asked_not_to(self, fig_ax):
        fig, ax = fig_ax
        ax.contour3d(PEAK, animate=False)
        assert 'class="szv"' not in fig.to_svg()

    def test_lies_among_the_faces_of_a_surface(self, fig_ax):
        fig, ax = fig_ax
        ax.surface(PEAK, colormap="viridis", animate=False)
        ax.contour3d(PEAK, levels=[2], color="black", linestyle="--", animate=False)
        tags = re.findall(r"<path [^>]*>", fig.to_svg())
        # A face, then the piece of line across it, for each of the 4 cells
        lines = ['fill="none"' in tag for tag in tags[-8:]]
        assert lines == [False, True] * 4
        assert all("stroke-dasharray" in tag for tag in tags[-8:][1::2])

    def test_has_no_bands(self, ax):
        with pytest.raises(TypeError, match="style"):
            ax.contour3d(PEAK, style="filled")

    def test_checks_arguments(self, ax):
        with pytest.raises(ValueError, match="levels must be finite and increase"):
            ax.contour3d(PEAK, levels=[3, 3])
        with pytest.raises(TypeError, match=r"contour3d takes \(values\) or \(x, y, values\)"):
            ax.contour3d([0], [0], [0], [[[0]]])
