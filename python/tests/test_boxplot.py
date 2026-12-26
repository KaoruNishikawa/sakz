import re

import numpy as np
import pytest

import sakz


def texts(svg: str) -> list[str]:
    return [t.strip() for t in re.findall(r"<text[^>]*>([^<]*)</text>", svg)]


@pytest.fixture
def fig_ax():
    return sakz.subplots()


@pytest.fixture
def ax(fig_ax):
    return fig_ax[1]


#: Quartiles 1.5 and 4.5, whiskers at 1 and 5, and the outliers -9 and 20.
SPREAD = [1, 2, 3, 4, 5, 20, -9]


class TestBoxPlot:
    def test_finds_what_each_box_shows(self, ax):
        boxes = ax.boxplot([SPREAD, [np.nan]])
        assert isinstance(boxes, sakz.BoxPlot)
        assert len(boxes) == 2
        assert repr(boxes) == "<BoxPlot of 2 boxes>"
        first, empty = boxes.get_statistics()
        assert first == {
            "median": 3.0,
            "quartiles": (1.5, 4.5),
            "whiskers": (1.0, 5.0),
            "outliers": [-9.0, 20.0],
        }
        assert empty is None

    def test_takes_one_set_alone(self, ax):
        assert len(ax.boxplot(SPREAD)) == 1
        assert len(ax.boxplot(np.array(SPREAD, dtype=float))) == 1

    def test_takes_a_box_for_each_row_of_an_array(self, ax):
        assert len(ax.boxplot(np.arange(12.0).reshape(3, 4))) == 3

    def test_places_boxes_at_positions_or_categories(self, fig_ax):
        fig, ax = fig_ax
        ax.boxplot(["a", "b"], [SPREAD, [1, 2, 3]])
        # Boxes 0.5 wide, with margins of 5% of their span
        assert ax.get_limits("x") == pytest.approx((-0.325, 1.325))
        assert {"a", "b"} <= set(texts(fig.to_svg()))

    @pytest.mark.parametrize(
        ("whiskers", "expected"),
        [(1.5, (1.0, 5.0)), ("extremes", (-9.0, 20.0)), ((0, 50), (-9.0, 3.0))],
    )
    def test_reaches_as_far_as_the_whiskers_say(self, ax, whiskers, expected):
        (statistics,) = ax.boxplot([SPREAD], whiskers=whiskers).get_statistics()
        assert statistics["whiskers"] == expected

    def test_lies_along_x_when_horizontal(self, ax):
        ax.boxplot([SPREAD], orientation="horizontal", outliers=False)
        assert ax.get_limits("x") == pytest.approx((0.8, 5.2))

    def test_draws_outliers_as_hollow_markers(self, fig_ax):
        fig, ax = fig_ax
        boxes = ax.boxplot([SPREAD], color="red", edgecolor="blue", label="spread")
        svg = fig.to_svg()
        assert svg.count("<use") == 2
        assert 'fill="#ff0000"' in svg and 'stroke="#0000ff"' in svg
        assert boxes.get_label() == "spread"
        boxes.set_linewidth(2)
        boxes.set_alpha(0.5)
        boxes.set_zorder(3)
        boxes.set_color("green")
        boxes.set_edgecolor("black")
        assert 'fill="#008000"' in fig.to_svg()

    @pytest.mark.parametrize(
        ("kwargs", "message"),
        [
            ({"whiskers": -1}, "at least 0"),
            ({"whiskers": "range"}, "not a valid reach"),
            ({"whiskers": (50, 10)}, "low <= high"),
            ({"orientation": "up"}, "orientation"),
            ({"width": -1}, "width"),
            ({"linewidth": -1}, "linewidth"),
            ({"alpha": 2}, "alpha"),
            ({"depth": 0.5}, "only applies to 3D box plots"),
            ({"shade": False}, "only applies to 3D box plots"),
        ],
    )
    def test_checks_arguments(self, ax, kwargs, message):
        with pytest.raises(ValueError, match=message):
            ax.boxplot([SPREAD], **kwargs)

    def test_checks_the_data(self, ax):
        with pytest.raises(ValueError, match="positions and data must have the same length"):
            ax.boxplot([0, 1, 2], [SPREAD])
        with pytest.raises(TypeError, match="data must be a set of values"):
            ax.boxplot(["a", "b"])
        with pytest.raises(TypeError, match=r"boxplot takes \(data\)"):
            ax.boxplot([0], [0], [0], [0])


class TestBoxPlot3D:
    def test_stands_a_box_on_each_point_of_the_grid(self, fig_ax):
        fig, ax = fig_ax
        boxes = ax.boxplot([0, 1], [0], [[SPREAD, [1, 2, 3]]], depth=0.4, animate=False)
        assert isinstance(boxes, sakz.BoxPlot3D)
        assert repr(boxes) == "<BoxPlot3D of 2 boxes>"
        (row,) = boxes.get_statistics()
        assert row[0]["outliers"] == [-9.0, 20.0]
        assert row[1]["median"] == 2.0
        svg = fig.to_svg()
        assert 'class="szv"' not in svg
        assert ax.get_limits("z")[0] < -9 and ax.get_limits("z")[1] > 20

    def test_turns_unless_asked_not_to(self, fig_ax):
        fig, ax = fig_ax
        ax.boxplot([0], [0], [[SPREAD]])
        assert 'class="szv"' in fig.to_svg()

    def test_takes_categories(self, fig_ax):
        fig, ax = fig_ax
        ax.boxplot(["a", "b"], ["low", "high"], [[SPREAD] * 2] * 2, animate=False)
        assert {"a", "b", "low", "high"} <= set(texts(fig.to_svg()))

    def test_checks_arguments(self, ax):
        with pytest.raises(ValueError, match="'orientation' only applies"):
            ax.boxplot([0], [0], [[SPREAD]], orientation="horizontal")
        with pytest.raises(ValueError, match="data must have a row for each y"):
            ax.boxplot([0], [0, 1], [[SPREAD]])
        with pytest.raises(ValueError, match="a set of values for each x"):
            ax.boxplot([0, 1], [0], [[SPREAD]])
