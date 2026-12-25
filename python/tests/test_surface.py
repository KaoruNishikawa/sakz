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
    # NOTE: Faces of the quarters of the turn not seen first have no place
    # before their animations start
    return re.findall(r'<path(?: d="[^"]*")? fill="[^"]*"[^>]*>', svg)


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
        surface = ax.surface(PEAK, colormap="viridis", animate=False)
        assert fig.colorbar(surface) is not None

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


def lines(svg: str) -> list[str]:
    """The opening tags of the paths of mesh lines."""
    return [tag for tag in re.findall(r"<path [^>]*>", svg) if 'fill="none"' in tag]


def segments(svg: str) -> int:
    """The number of straight segments of the mesh lines in still output."""
    count = 0
    for tag in lines(svg):
        d = re.search(r' d="([^"]*)"', tag).group(1)
        numbers = re.findall(r"-?(?:\d+\.?\d*|\.\d+)", d)
        count += len(numbers) // 2 - d.count("m") + d.count("z")
    return count


class TestMesh:
    def test_draws_every_line_of_its_strides(self, fig_ax):
        fig, ax = fig_ax
        z = np.zeros((5, 5))
        mesh = ax.mesh(z, strides=2, animate=False)
        # NOTE: The lines at 0, 2 and 4 along each axis, each of 4 segments
        assert segments(fig.to_svg()) == 2 * 3 * 4
        mesh.set_linewidth(0)
        ax.mesh(z, strides=(1, 4), animate=False)
        assert segments(fig.to_svg()) == 5 * 4 + 2 * 4

    @pytest.mark.parametrize("strides", [0, (1, 0), (-1, 2)])
    def test_checks_its_strides(self, ax, strides):
        with pytest.raises(ValueError, match="strides must be at least 1"):
            ax.mesh(PEAK, strides=strides)

    def test_draws_a_line_between_each_two_neighbors(self, fig_ax):
        fig, ax = fig_ax
        mesh = ax.mesh(PEAK, color="black", linewidth=2, animate=False)
        assert len(mesh) == 9
        assert repr(mesh) == "<Mesh of 9 points>"
        svg = fig.to_svg()
        assert lines(svg)
        assert all('stroke="#000000"' in tag for tag in lines(svg))

    def test_leaves_out_lines_to_nan(self, fig_ax):
        fig, ax = fig_ax
        ax.mesh([[0, 1], [1, np.nan]], animate=False)
        assert len(lines(fig.to_svg())) == 1

    def test_draws_its_lines_among_the_faces_of_a_surface(self, fig_ax):
        fig, ax = fig_ax
        ax.surface(PEAK, animate=False)
        ax.mesh(PEAK, color="black", animate=False)
        tags = re.findall(r"<path [^>]*>", fig.to_svg())
        kinds = ["line" if 'fill="none"' in tag else "face" for tag in tags]
        assert kinds.index("line") < len(kinds) - 1 - kinds[::-1].index("face")

    def test_sets_its_style(self, fig_ax):
        fig, ax = fig_ax
        mesh = ax.mesh(PEAK, animate=False)
        mesh.set_color("red")
        mesh.set_alpha(0.5)
        mesh.set_linewidth(0)
        mesh.set_zorder(3)
        assert lines(fig.to_svg()) == []
        with pytest.raises(ValueError, match="linewidth"):
            mesh.set_linewidth(-1)

    @pytest.mark.parametrize(
        ("kwargs", "message"),
        [({"linewidth": -1}, "linewidth"), ({"alpha": 2}, "alpha")],
    )
    def test_checks_arguments(self, ax, kwargs, message):
        with pytest.raises(ValueError, match=message):
            ax.mesh(PEAK, **kwargs)

    def test_checks_the_data(self, ax):
        with pytest.raises(TypeError, match=r"mesh takes \(z\) or \(x, y, z\)"):
            ax.mesh([0, 1], PEAK)
