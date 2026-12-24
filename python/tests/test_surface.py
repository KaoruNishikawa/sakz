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


def faces(svg: str) -> list[str]:
    return re.findall(r'<path d="[^"]*" fill="[^"]*"[^>]*>', svg)


#: A peak of 4 in the middle of a 3 by 3 grid.
PEAK = [[0, 1, 0], [1, 4, 1], [0, 1, 0]]


class TestSurface:
    def test_returns_the_surface(self, ax):
        surface = ax.surface([0, 1, 2], [0, 1, 2], PEAK)
        assert isinstance(surface, sakz.Surface)
        assert len(surface) == 4
        assert repr(surface) == "<Surface of 4 faces>"

    def test_draws_a_face_in_each_quarter_of_the_turn(self, fig_ax):
        fig, ax = fig_ax
        ax.surface(np.array(PEAK, dtype=float))
        svg = fig.to_svg()
        assert len(faces(svg)) == 4 * 4
        assert svg.count('attributeName="visibility"') == 4

    def test_draws_one_frame_without_animation(self, fig_ax):
        fig, ax = fig_ax
        ax.surface(PEAK, animate=False)
        svg = fig.to_svg()
        assert len(faces(svg)) == 4
        assert "<animate" not in svg

    def test_leaves_out_faces_with_nan(self, fig_ax):
        fig, ax = fig_ax
        ax.surface([[0, 1], [1, np.nan]], animate=False)
        assert faces(fig.to_svg()) == []

    def test_colors_by_height(self, fig_ax):
        fig, ax = fig_ax
        surface = ax.surface(PEAK, colormap="viridis", edgecolor="black", animate=False)
        assert fig.colorbar(surface) is not None
        assert 'stroke="#000000"' in fig.to_svg()

    def test_one_color_has_no_colorbar(self, fig_ax):
        fig, ax = fig_ax
        surface = ax.surface(PEAK, color="red")
        with pytest.raises(ValueError, match="give them a 'colormap'"):
            fig.colorbar(surface)

    def test_shades_one_color(self, fig_ax):
        fig, ax = fig_ax
        ax.surface(PEAK, color="white", animate=False)
        assert not any('fill="#ffffff"' in face for face in faces(fig.to_svg()))
        fig, ax = sakz.subplots()
        ax.surface(PEAK, color="white", shade=False, animate=False)
        assert all('fill="#ffffff"' in face for face in faces(fig.to_svg()))

    @pytest.mark.parametrize(
        ("kwargs", "message"),
        [
            ({"color": "red", "colormap": "viridis"}, "give 'color' or 'colormap'"),
            ({"color_scale": "symlog"}, "symlog"),
            ({"linewidth": -1}, "linewidth"),
            ({"alpha": 2}, "alpha"),
        ],
    )
    def test_checks_arguments(self, ax, kwargs, message):
        with pytest.raises(ValueError, match=message):
            ax.surface(PEAK, **kwargs)

    def test_checks_the_data(self, ax):
        with pytest.raises(TypeError, match=r"surface takes \(z\) or \(x, y, z\)"):
            ax.surface([0, 1], PEAK)
        with pytest.raises(ValueError, match="z must have a row for each y"):
            ax.surface([0, 1, 2], [0, 1], PEAK)
