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


class TestPlot:
    def test_returns_a_list_with_the_line(self, ax):
        lines = ax.plot([1, 2, 3], [3, 2, 1], label="line")
        assert isinstance(lines, list) and len(lines) == 1
        (line,) = lines
        assert isinstance(line, sakz.Line)
        assert len(line) == 3
        assert line.get_label() == "line"
        assert repr(line) == "<Line of 3 points>"

    def test_y_only_uses_indices_for_x(self, ax):
        ax.plot([5.0, 6.0, 7.0, 8.0, 9.0])
        assert ax.get_xlim() == pytest.approx((-0.2, 4.2))

    def test_accepts_numpy_arrays(self, ax):
        x = np.linspace(0, 1, 11)
        (line,) = ax.plot(x, np.sin(x), fmt="k:")
        assert len(line) == 11

    def test_format_string(self, fig_ax):
        fig, ax = fig_ax
        ax.plot([0, 1], [0, 1], fmt="r--s")
        (line, *markers) = paths(fig.to_svg())[-3:]
        assert 'stroke="#ff0000"' in line and "stroke-dasharray" in line
        assert all('fill="#ff0000"' in m for m in markers)

    def test_marker_only_format_draws_no_line(self, fig_ax):
        fig, ax = fig_ax
        ax.plot([0, 1, 2], [0, 1, 0], fmt="o")
        assert not any("stroke-linecap" in p for p in paths(fig.to_svg()))

    def test_keywords_override_the_format(self, fig_ax):
        fig, ax = fig_ax
        ax.plot([0, 1], [0, 1], fmt="r-", color="blue", linestyle="None", marker="x")
        svg = fig.to_svg()
        assert "#ff0000" not in svg
        assert not any("stroke-linecap" in p for p in paths(svg))
        assert 'stroke="#0000ff"' in svg

    def test_all_options(self, fig_ax):
        fig, ax = fig_ax
        ax.plot(
            [1, 2, 3],
            [3, 1, 2],
            color=(0.0, 0.5, 0.0),
            linestyle="dashdot",
            linewidth=3,
            marker="D",
            markersize=10,
            markerfacecolor="white",
            markeredgecolor="black",
            markeredgewidth=2,
            alpha=0.5,
            label="all",
            zorder=5,
        )
        ax.legend()
        svg = fig.to_svg()
        assert 'stroke-width="4.17"' in svg  # 3 points at 100 dpi
        assert 'stroke-opacity="0.5"' in svg
        assert 'fill="#ffffff"' in svg
        assert "all" in svg

    def test_setters(self, fig_ax):
        fig, ax = fig_ax
        (line,) = ax.plot([0, 1], [0, 1])
        line.set_color("tab:red")
        line.set_linewidth(4)
        line.set_linestyle("--")
        line.set_marker("o")
        line.set_markersize(3)
        line.set_alpha(0.25)
        line.set_zorder(0)
        line.set_label("set")
        svg = fig.to_svg()
        assert 'stroke="#d62728"' in svg and "stroke-dasharray" in svg
        line.set_marker("None")
        line.set_linestyle("None")
        assert not paths(fig.to_svg().split("clip-path=")[-1].split("</g>")[0])

    def test_breaks_at_nan(self, fig_ax):
        fig, ax = fig_ax
        ax.plot([0, 1, 2, 3], [0, 1, float("nan"), 3])
        # NOTE: The point after the NaN is alone, so only one run is drawn
        (line,) = [p for p in paths(fig.to_svg()) if "stroke-linecap" in p]
        assert line.count("M") == 1

    def test_three_arrays_make_a_3d_line(self, fig_ax):
        fig, ax = fig_ax
        (line,) = ax.plot([0, 1, 2], [0, 1, 0], [0, 0, 1])
        assert len(line) == 3
        assert ax.get_zlim() == pytest.approx((-0.05, 1.05))
        with pytest.raises(ValueError, match="x and z must have the same length"):
            ax.plot([0, 1], [0, 1], [0])

    def test_3d_line_turns(self, fig_ax):
        fig, ax = fig_ax
        t = np.linspace(0, 6, 50)
        ax.plot(np.cos(t), np.sin(t), t, animate=True)
        assert 'attributeName="d"' in fig.to_svg()
        ax.plot([0, 1], [0, 1], [0, 1], animate=False)
        assert 'attributeName="d"' not in fig.to_svg()

    def test_shares_the_color_cycle(self, fig_ax):
        fig, ax = fig_ax
        ax.plot([0, 1], [0, 1])
        ax.scatter([0, 1], [1, 0])
        svg = fig.to_svg()
        assert 'stroke="#1f77b4"' in svg and 'fill="#ff7f0e"' in svg


class TestPlotErrors:
    @pytest.mark.parametrize(
        "args",
        [(), ([1, 2],) * 4, ([1, 2], [1, 2], "r-"), ([1, 2], "r-", [1, 2])],
        ids=["none", "four-arrays", "format-last", "format-in-middle"],
    )
    def test_takes_only_data_positionally(self, ax, args):
        with pytest.raises(TypeError):
            ax.plot(*args)

    def test_format_string_is_a_keyword(self, ax):
        with pytest.raises(TypeError, match="fmt="):
            ax.plot([1, 2], [1, 2], "r-")

    def test_rejects_bad_values(self, ax):
        with pytest.raises(ValueError, match="same length"):
            ax.plot([1, 2], [1, 2, 3])
        with pytest.raises(ValueError, match="not a valid format"):
            ax.plot([1, 2], [1, 2], fmt="q")
        with pytest.raises(ValueError, match="line style"):
            ax.plot([1, 2], [1, 2], linestyle="~")
        with pytest.raises(ValueError, match="marker"):
            ax.plot([1, 2], [1, 2], marker="?")
        with pytest.raises(ValueError, match="alpha"):
            ax.plot([1, 2], [1, 2], alpha=2)
        with pytest.raises(ValueError, match="linewidth"):
            ax.plot([1, 2], [1, 2], linewidth=-1)
        with pytest.raises(ValueError, match="'animate' only applies to 3D lines"):
            ax.plot([1, 2], [1, 2], animate=True)
