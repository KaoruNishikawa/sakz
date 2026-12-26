import re

import pytest

import sakz
from sakz.tikz import Canvas


def nested_svgs(svg: str) -> list[str]:
    """The math in a figure: nested `svg` elements."""
    return re.findall(r"<svg [^>]*>", svg)[1:]


@pytest.fixture
def fig_ax():
    return sakz.subplots()


class TestMath:
    def test_text_between_dollars_is_typeset(self, fig_ax):
        fig, ax = fig_ax
        ax.set_label(x=r"speed $v$ [m/s]")
        ax.set_label(y=r"$\frac{\Delta V}{V_0}$")
        ax.set_title("no math here")
        svg = fig.to_svg()
        assert len(nested_svgs(svg)) == 2
        assert "no math here" in svg
        assert "speed" not in svg  # NOTE: Typeset text is drawn as outlines

    def test_escaped_or_unpaired_dollars_are_plain(self, fig_ax):
        fig, ax = fig_ax
        ax.set_label(x=r"costs $5")
        ax.set_label(y=r"\$5 to \$6")
        svg = fig.to_svg()
        assert nested_svgs(svg) == []
        assert "costs $5" in svg

    def test_invalid_math_raises(self, fig_ax):
        fig, ax = fig_ax
        with pytest.raises(ValueError, match="typeset"):
            ax.set_label(x=r"$\frac{1}$")
        with pytest.raises(ValueError, match="typeset"):
            ax.line([1, 2], label=r"$\nosuchcommand$")
        ax.set_ticks(x=[1, 2])
        with pytest.raises(ValueError, match="typeset"):
            ax.set_tick_labels(x=["$a$", "$}$"])
        with pytest.raises(ValueError, match="typeset"):
            fig.set_title("$x^$")

    def test_legend_tick_and_colorbar_labels(self, fig_ax):
        fig, ax = fig_ax
        sc = ax.scatter([1, 2], [3, 4], values=[0, 1], label=r"$\alpha$")
        ax.line([1, 2], [3, 4], label=r"$\beta$")
        ax.legend(title=r"$\gamma$")
        ax.set_ticks(x=[1, 2])
        ax.set_tick_labels(x=["$1$", r"$\pi$"])
        fig.colorbar(sc, label=r"$\delta$")
        assert len(nested_svgs(fig.to_svg())) == 6

    def test_color_and_alpha_apply_to_math(self, fig_ax):
        fig, ax = fig_ax
        ax.set_title("$x$", color=(1, 0, 0, 0.5))
        svg = fig.to_svg()
        (math,) = nested_svgs(svg)
        assert 'fill-opacity="0.5"' in math
        assert 'fill="#ff0000"' in svg

    def test_math_labels_on_3d_axes_turn_with_the_view(self):
        fig, ax = sakz.subplots()
        ax.line([0, 1], [0, 1], [0, 1])
        ax.set_label(x="$x$")
        svg = fig.to_svg()
        # NOTE: The label is placed anew in each quarter of the turn
        maths = re.findall(r'<svg [^>]*overflow="visible"[^>]*>.*?</svg>', svg, re.S)
        assert len(maths) > 1 and 'class="szq"' in svg

    def test_rasters_and_pdf_draw_math(self, fig_ax, tmp_path):
        fig, ax = fig_ax
        ax.set_label(x=r"$\int_0^1 x\,dx$")
        fig.save(tmp_path / "math.png")
        fig.save(tmp_path / "math.pdf")
        assert (tmp_path / "math.png").stat().st_size > 0
        assert (tmp_path / "math.pdf").read_bytes().startswith(b"%PDF")


class TestTikzMath:
    def test_nodes_are_sized_by_their_math(self):
        c = Canvas()
        fraction = c.node(r"$\frac{a}{b}$")
        letters = c.node("ab")
        height = lambda n: n.north.y - n.south.y  # noqa: E731
        assert height(fraction) > height(letters)
        assert len(nested_svgs(c.to_svg())) == 1

    def test_invalid_math_raises(self):
        with pytest.raises(ValueError, match="typeset"):
            Canvas().node(r"$\frac{a}$")
