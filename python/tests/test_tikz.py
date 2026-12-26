import io
import math
import re

import pytest

from sakz import Figure
from sakz.tikz import Canvas, Point, Path, Polar, Style, between, cycle
from sakz.tikz import _Builder


@pytest.fixture
def c():
    return Canvas()


def segments(canvas, path):
    """The segments of `path` on `canvas`, as (letter, points) pairs."""
    builder = _Builder(canvas)
    for op in path._ops:
        builder.add(op)
    return [
        (kind, [pytest.approx(v, abs=1e-9) for v in values])
        for kind, values in builder.segments
    ]


def paths(svg: str) -> list[str]:
    return re.findall(r"<path [^>]*>", svg)


# fmt: off
class TestOperators:
    def test_double_minus_draws_lines_and_cycle_closes(self, c):
        path = Point(0, 0) -- Point(2, 0) -- Point(2, 1) -- cycle
        assert segments(c, path) == [
            ("M", [0, 0]), ("L", [2, 0]), ("L", [2, 1]), ("Z", []),
        ]

    def test_a_tuple_can_start_a_path(self, c):
        assert segments(c, (1, 1) -- Point(2, 2)) == [("M", [1, 1]), ("L", [2, 2])]

    def test_plus_is_relative_without_moving_and_double_plus_moves(self, c):
        path = Point(1, 1) -- +Point(1, 0) -- +Point(0, 1) -- ++Point(-1, 0) -- +Point(0, -1)
        assert segments(c, path) == [
            ("M", [1, 1]), ("L", [2, 1]), ("L", [1, 2]), ("L", [0, 1]), ("L", [0, 0]),
        ]

    def test_bar_minus_goes_vertically_first(self, c):
        assert segments(c, Point(0, 0) | -Point(2, 1) -- Point(3, 0)) == [
            ("M", [0, 0]), ("L", [0, 1]), ("L", [2, 1]), ("L", [3, 0]),
        ]
        assert segments(c, Point(0, 0).horizontal_then_vertical(Point(2, 1))) == [
            ("M", [0, 0]), ("L", [2, 0]), ("L", [2, 1]),
        ]

    def test_polar_coordinates_are_degrees_and_radius(self, c):
        ((_, start), (_, end)) = segments(c, Point(0, 0) -- Polar(90, 2))
        assert end == [0, 2]

    def test_paths_are_immutable(self, c):
        base = Point(0, 0) -- Point(1, 0)
        longer = base -- Point(1, 1)
        assert len(segments(c, base)) == 2
        assert len(segments(c, longer)) == 3

    def test_triple_plus_is_an_error(self):
        with pytest.raises(TypeError):
            +++Point(1, 0)  # noqa: B002

    def test_plain_subtraction_is_not_a_path(self):
        with pytest.raises(TypeError):
            Point(1, 0) - Point(0, 1)  # type: ignore[operator]
# fmt: on


class TestShapes:
    def test_circle_keeps_the_path_at_its_center(self, c):
        segs = segments(c, Point(1, 0).circle(1).line_to(Point(3, 0)))
        assert segs[0] == ("M", [2, 0])
        assert [kind for kind, _ in segs] == ["M", "C", "C", "C", "C", "Z", "M", "L"]
        assert segs[-2] == ("M", [1, 0])

    def test_arc_starts_at_the_last_point(self, c):
        segs = segments(c, Point(1, 0).arc(start=0, end=180, radius=1))
        assert segs[0] == ("M", [1, 0])
        assert segs[-1][1][-2:] == [-1, 0]
        assert len(segs) == 3

    def test_rectangle_goes_around_and_ends_at_the_corner(self, c):
        segs = segments(c, Point(0, 0).rectangle_to(Point(2, 1)) -- Point(3, 3))
        assert segs == [
            ("M", [0, 0]),
            ("L", [2, 0]),
            ("L", [2, 1]),
            ("L", [0, 1]),
            ("Z", []),
            ("M", [2, 1]),
            ("L", [3, 3]),
        ]

    def test_grid_draws_lines_at_multiples_of_step(self, c):
        segs = segments(c, Point(0, 0).grid_to(Point(1, 2), step=1))
        lines = [(a[1], b[1]) for a, b in zip(segs[::2], segs[1::2])]
        assert lines == [
            ([0, 0], [0, 2]),
            ([1, 0], [1, 2]),
            ([0, 0], [1, 0]),
            ([0, 1], [1, 1]),
            ([0, 2], [1, 2]),
        ]

    def test_curve_controls_relative_to_their_ends(self, c):
        path = Point(0, 0).curve_to(Point(3, 0), controls=(+Point(1, 1), +Point(-1, 1)))
        assert segments(c, path)[1] == ("C", [1, 1, 2, 1, 3, 0])
        path = Point(0, 0).curve_to(Point(3, 0), controls=Point(1, 2))
        assert segments(c, path)[1] == ("C", [1, 2, 1, 2, 3, 0])

    def test_grid_step_must_be_positive(self):
        with pytest.raises(ValueError, match="step"):
            Point(0, 0).grid_to(Point(1, 1), step=0)


class TestNodes:
    def test_anchors_surround_the_center(self, c):
        a = c.node("text", at=(1, 2))
        assert (a.center.x, a.center.y) == (1, 2)
        assert a.north.y > 2 and a.north.x == 1
        assert a.south_west.x < 1 and a.south_west.y < 2
        assert a.anchor("north east") == a.north_east

    def test_anchor_is_put_at_the_position(self, c):
        a = c.node("text", at=(1, 2), anchor="south west")
        assert a.south_west.x == pytest.approx(1)
        assert a.south_west.y == pytest.approx(2)

    def test_longer_text_makes_wider_nodes(self, c):
        short = c.node("i")
        long = c.node("a much longer label")
        assert long.east.x - long.west.x > 4 * (short.east.x - short.west.x)

    def test_lines_stop_at_node_borders(self, c):
        a = c.node("A", at=(0, 0))
        b = c.node("B", at=(3, 0), shape="circle")
        ((_, start), (_, end)) = segments(c, a -- b)
        assert start == [a.east.x, 0]
        assert end == [b.west.x, 0]

    def test_bends_leave_at_the_bend_angle(self, c):
        a = c.node("A", at=(0, 0), shape="circle")
        b = c.node("B", at=(3, 0), shape="circle")
        ((_, start), (_, curve)) = segments(c, a.to(b, bend=30))
        assert start == [a.angle(30).x, a.angle(30).y]
        assert curve[-2:] == [b.angle(150).x, b.angle(150).y]

    def test_angle_anchors_are_on_the_border(self, c):
        a = c.node("", at=(0, 0), shape="circle", minimum_size=72 / 2.54, padding=0)
        p = a.angle(60)
        assert math.hypot(p.x, p.y) == pytest.approx(0.5)

    def test_invalid_options_are_errors(self, c):
        with pytest.raises(ValueError, match="anchor"):
            c.node("A", anchor="top")  # type: ignore[arg-type]
        with pytest.raises(ValueError, match="shape"):
            c.node("A", shape="star")  # type: ignore[arg-type]

    def test_between_is_the_midpoint(self, c):
        a = c.node("A", at=(0, 0))
        segs = segments(c, a.center -- between(Point(0, 0), Point(2, 4)))
        assert segs[1] == ("L", [1, 2])


class TestScopes:
    def test_scopes_move_coordinates_and_then_restore(self, c):
        with c.scope(shift=(1, 0), rotate=90, scale=2):
            assert segments(c, Point(0, 0) -- Point(1, 0)) == [("M", [1, 0]), ("L", [1, 2])]
            with c.scope(shift=(0, 1)):
                assert segments(c, Path(Point(0, 0))) == []
                assert segments(c, Point(0, 0) -- Point(0, 0)) == [
                    ("M", [-1, 0]),
                    ("L", [-1, 0]),
                ]
        assert segments(c, Point(0, 0) -- Point(1, 0)) == [("M", [0, 0]), ("L", [1, 0])]

    def test_relative_offsets_are_turned_with_the_scope(self, c):
        with c.scope(rotate=90):
            assert segments(c, Point(0, 0) -- +Point(1, 0))[1] == ("L", [0, 1])

    def test_anchors_are_not_moved_again(self, c):
        a = c.node("A", at=(1, 1))
        with c.scope(shift=(5, 5)):
            assert segments(c, a.center -- Point(0, 0)) == [("M", [1, 1]), ("L", [5, 5])]

    def test_options_are_inherited_and_overridden(self, c):
        with c.scope(color="red", linewidth="thick"):
            c.draw(Point(0, 0) -- Point(1, 0))
            c.draw(Point(0, 0) -- Point(1, 0), color="blue")
        c.draw(Point(0, 0) -- Point(1, 0))
        red, blue, black = paths(c.to_svg())
        assert 'stroke="#ff0000"' in red and 'stroke-width="1.11"' in red
        assert 'stroke="#0000ff"' in blue and 'stroke-width="1.11"' in blue
        assert 'stroke="#000000"' in black and 'stroke-width="0.56"' in black

    def test_scope_fill_only_colors_fill(self, c):
        with c.scope(fill="red"):
            c.draw(Point(0, 0) -- Point(1, 0))
            c.fill(Point(0, 0) -- Point(1, 0) -- Point(1, 1) -- cycle)
        drawn, filled = paths(c.to_svg())
        assert 'fill="none"' in drawn
        assert 'fill="#ff0000"' in filled and "stroke=" not in filled

    def test_vectors_slant_coordinates(self, c):
        with c.scope(x_vector=(1, 0.5), y_vector=(0, 2), shift=(1, 0)):
            assert segments(c, Point(0, 0) -- Point(2, 1)) == [("M", [1, 0]), ("L", [3, 3])]

    def test_parallel_vectors_are_an_error(self, c):
        with pytest.raises(ValueError, match="parallel"):
            with c.scope(x_vector=(1, 1), y_vector=(2, 2)):
                pass


class TestFigures:
    @staticmethod
    def figure(size=(1.0, 0.5)):
        fig = Figure(size=size)
        fig.subplots().line([0, 1], [0, 1], color="#123456")
        return fig

    def test_figures_keep_their_size(self):
        c = Canvas(padding=0)
        c.add_figure(self.figure(), at=(1, 1), anchor="south west")
        assert c.figure().get_size_inches() == pytest.approx((1, 0.5))
        assert "#123456" in c.to_svg()

    def test_scopes_scale_and_slant_figures(self):
        c = Canvas(padding=0)
        with c.scope(scale=2):
            c.add_figure(self.figure())
        assert c.figure().get_size_inches() == pytest.approx((2, 1))
        c = Canvas(padding=0)
        # A unit right in the figure also goes half a unit down
        with c.scope(x_vector=(1, -0.5)):
            c.add_figure(self.figure())
        assert c.figure().get_size_inches() == pytest.approx((1, 1))
        assert re.search(r'transform="matrix\(1 0.5 0 1 ', c.to_svg())

    def test_figures_are_put_by_their_anchor(self):
        c = Canvas(padding=0)
        c.draw(Point(0, 0) -- Point(0, 0), linewidth=0)
        c.add_figure(self.figure(), at=(0, 0), anchor="north east")
        # NOTE: The figure is below and left of the origin, 1 x 0.5 inches
        assert c.figure().get_size_inches() == pytest.approx((1, 0.5))
        assert re.search(r'transform="matrix\(1 0 0 1 0 0\)"', c.to_svg())

    def test_figures_are_drawn_as_they_were_added(self, c):
        fig = self.figure()
        c.add_figure(fig)
        fig.subplots().line([0, 1], [1, 0], color="#654321")
        svg = c.to_svg()
        assert "#123456" in svg and "#654321" not in svg

    def test_ids_of_figures_are_apart(self, c):
        fig = self.figure()
        c.add_figure(fig)
        c.add_figure(fig, at=(5, 0))
        ids = re.findall(r'clipPath id="([^"]+)"', c.to_svg())
        assert len(ids) == len(set(ids)) == 3


class TestStyles:
    def test_styles_merge_with_the_right_winning(self):
        merged = Style(color="red", linewidth=1) | Style(color="blue")
        assert merged == Style(color="blue", linewidth=1)

    def test_given_options_override_the_style(self, c):
        thick = Style(linewidth="ultra thick", color="red")
        c.draw(Point(0, 0) -- Point(1, 0), style=thick, color="blue")
        (path,) = paths(c.to_svg())
        assert 'stroke="#0000ff"' in path and 'stroke-width="2.22"' in path

    def test_fill_in_a_style_fills_drawn_paths(self, c):
        c.draw(Point(0, 0) -- Point(1, 0) -- Point(1, 1) -- cycle, style=Style(fill="red!50"))
        (path,) = paths(c.to_svg())
        assert 'fill="#ff8080"' in path

    def test_invalid_options_are_errors(self, c):
        with pytest.raises(ValueError, match="line width"):
            c.draw(Point(0, 0) -- Point(1, 0), linewidth="bold")  # type: ignore[arg-type]
        with pytest.raises(ValueError, match="arrow"):
            c.draw(Point(0, 0) -- Point(1, 0), arrows="=>")
        with pytest.raises(ValueError, match="color"):
            c.draw(Point(0, 0) -- Point(1, 0), color="red!200")


class TestOutput:
    def test_figure_fits_the_drawing_with_padding(self):
        c = Canvas(padding=0)
        c.draw(Point(0, 0) -- Point(2.54, 1.27), linewidth=0)
        assert c.figure().get_size_inches() == pytest.approx((1, 0.5))
        c = Canvas(padding=36)
        c.draw(Point(0, 0) -- Point(2.54, 1.27), linewidth=0)
        assert c.figure().get_size_inches() == pytest.approx((2, 1.5))

    def test_arrows_add_tips(self, c):
        c.draw(Point(0, 0) -- Point(1, 0), arrows="<->")
        assert len(paths(c.to_svg())) == 3

    def test_saves_and_shows_in_jupyter(self, c, tmp_path):
        c.draw(Point(0, 0).circle(1), fill="blue!20")
        c.node("x", at=(0, 0))
        c.save(tmp_path / "c.svg")
        assert (tmp_path / "c.svg").read_text().startswith("<svg")
        buffer = io.BytesIO()
        c.save(buffer, format="png")
        assert buffer.getvalue().startswith(b"\x89PNG")
        assert "image/svg+xml" in c._repr_mimebundle_()

    def test_empty_canvas_saves(self, c):
        assert c.to_svg().startswith("<svg")


class TestArithmetic:
    def test_adding_an_offset_moves_a_point(self, c):
        a = c.node("A", at=(1, 1))
        with c.scope(rotate=90):
            path = a.center -- (a.center + Point(1, 0)) -- (Point(0, 0) + Polar(0, 2))
            segs = segments(c, path)
        assert segs == [("M", [1, 1]), ("L", [1, 2]), ("L", [0, 2])]

    def test_only_offsets_can_be_added(self, c):
        a = c.node("A")
        with pytest.raises(TypeError, match="offset"):
            Point(0, 0) + a

    def test_sums_in_paths_need_parentheses(self, c):
        with pytest.raises(TypeError, match="parentheses"):
            Point(0, 0) -- Point(1, 0) + Point(1, 0)
