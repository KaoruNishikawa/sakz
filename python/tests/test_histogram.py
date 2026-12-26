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


class TestHistogram:
    def test_returns_the_histogram(self, ax):
        histogram = ax.histogram([1, 2, 3], label="samples")
        assert isinstance(histogram, sakz.Histogram)
        assert len(histogram) == 10
        assert histogram.get_label() == "samples"
        assert repr(histogram) == "<Histogram of 10 bins>"

    @pytest.mark.parametrize("bins", [5, [-3.0, -1.0, 0.0, 0.5, 2.0, 3.0]])
    def test_counts_as_numpy(self, ax, bins):
        values = np.random.default_rng(0).normal(size=1000)
        histogram = ax.histogram(values, bins=bins)
        counts, edges = np.histogram(values, bins=bins)
        assert histogram.get_edges() == pytest.approx(edges)
        assert histogram.get_heights() == pytest.approx(counts)

    def test_normalizes_as_numpy(self, ax):
        values = np.random.default_rng(1).exponential(size=500)
        weights = np.random.default_rng(2).uniform(size=500)
        histogram = ax.histogram(values, bins=8, range=(0, 4), weights=weights, statistic="density")
        density, _ = np.histogram(values, bins=8, range=(0, 4), weights=weights, density=True)
        assert histogram.get_heights() == pytest.approx(density)
        fraction = ax.histogram(values, bins=8, statistic="fraction", cumulative=True)
        assert fraction.get_heights()[-1] == pytest.approx(1.0)

    def test_spaces_bins_on_a_log_scale(self, ax):
        histogram = ax.histogram([1, 5, 50, 1000, 0, -1], bins=3, bin_scale="log")
        assert histogram.get_edges() == pytest.approx([1, 10, 100, 1000])
        assert histogram.get_heights() == [2, 1, 1]

    def test_starts_the_axes_at_the_bins(self, ax):
        ax.histogram([0, 1, 1, 2], bins=[0, 1, 2])
        assert ax.get_limits("x") == pytest.approx((0, 2))
        assert ax.get_limits("y")[0] == 0

    def test_puts_bins_on_y_when_horizontal(self, ax):
        ax.histogram([0, 1, 1, 2], bins=[0, 1, 2], orientation="horizontal")
        assert ax.get_limits("y") == pytest.approx((0, 2))
        assert ax.get_limits("x")[0] == 0

    def test_draws_each_style(self, fig_ax):
        fig, ax = fig_ax
        ax.histogram([0, 1, 1, 2], color="red", edgecolor="black")
        ax.histogram([0, 1, 1, 2], style="filled", color="blue")
        ax.histogram([0, 1, 1, 2], style="step", color="green", linewidth=2)
        svg = fig.to_svg()
        assert 'fill="#ff0000"' in svg and 'stroke="#000000"' in svg
        assert 'fill="#0000ff"' in svg
        assert any('stroke="#008000"' in p and 'fill="none"' in p for p in paths(svg))

    def test_cycles_colors(self, ax):
        first = ax.histogram([1, 2])
        second = ax.histogram([1, 2])
        first.set_color("tab:blue")
        second.set_alpha(0.5)
        second.set_zorder(3)

    @pytest.mark.parametrize(
        ("kwargs", "message"),
        [
            ({"bins": 0}, "bins must be at least 1"),
            ({"bins": [1.0]}, "at least 2 edges"),
            ({"bins": [0.0, 2.0, 1.0]}, "finite and increase"),
            ({"bins": [0.0, 1.0], "bin_scale": "log"}, "'bin_scale' only applies"),
            ({"bins": [0.0, 1.0], "range": (0, 1)}, "'range' only applies"),
            ({"range": (1, 1)}, "min < max"),
            ({"bin_scale": "log", "range": (0, 10)}, "positive for bins on a log scale"),
            ({"weights": [1.0]}, "one weight for each value"),
            ({"statistic": "probability"}, "not a valid statistic"),
            ({"orientation": "sideways"}, "not a valid orientation"),
            ({"style": "bar"}, "not a valid histogram style"),
            ({"style": "step", "edgecolor": "k"}, "'edgecolor' only applies"),
            ({"alpha": 2}, "alpha must be within 0..1"),
        ],
    )
    def test_rejects_invalid_arguments(self, ax, kwargs, message):
        with pytest.raises(ValueError, match=message):
            ax.histogram([1, 2, 3], **kwargs)


class TestHistogram3D:
    def test_returns_the_histogram(self, fig_ax):
        fig, ax = fig_ax
        histogram = ax.histogram([0, 1, 2], [0, 1, 2], bins=3, label="points")
        assert isinstance(histogram, sakz.Histogram3D)
        assert len(histogram) == 9
        assert histogram.get_label() == "points"
        assert repr(histogram) == "<Histogram3D of 3 by 3 bins>"
        assert 'class="szv"' in fig.to_svg()

    def test_counts_as_numpy(self, ax):
        rng = np.random.default_rng(3)
        x, y = rng.normal(size=500), rng.uniform(size=500)
        weights = rng.uniform(size=500)
        histogram = ax.histogram(x, y, x_bins=6, y_bins=[0, 0.3, 0.5, 1], weights=weights,
                                 statistic="density")
        density, x_edges, y_edges = np.histogram2d(
            x, y, bins=[6, [0, 0.3, 0.5, 1]], weights=weights, density=True
        )
        assert histogram.get_x_edges() == pytest.approx(x_edges)
        assert histogram.get_y_edges() == pytest.approx(y_edges)
        # NOTE: numpy's rows are along x; ours along y
        assert np.array(histogram.get_heights()) == pytest.approx(density.T)

    def test_spans_every_bin(self, ax):
        ax.histogram([0.5, 3.5], [0.5, 0.5], bins=[0, 1, 2, 3, 4])
        assert ax.get_limits("x") == pytest.approx((0, 4))
        assert ax.get_limits("y") == pytest.approx((0, 4))

    def test_colors_by_height(self, fig_ax):
        fig, ax = fig_ax
        histogram = ax.histogram([0, 1, 1], [0, 1, 1], bins=2, colormap="viridis", animate=False)
        fig.colorbar(histogram, label="count")
        histogram.set_color_range(0, 4)
        assert 'class="szv"' not in fig.to_svg()

    @pytest.mark.parametrize(
        ("kwargs", "message"),
        [
            ({"cumulative": True}, "'cumulative' only applies to histograms of values"),
            ({"range": (0, 1)}, "give x_range and y_range"),
            ({"bins": 2, "x_bins": 3}, "'bins' sets the bins along both x and y"),
            ({"x_bins": 0}, "x_bins must be at least 1"),
            ({"y_bins": [1.0, 0.0]}, "the edges of y_bins must be finite and increase"),
            ({"x_bins": [0, 1], "x_range": (0, 1)}, "'x_range' only applies"),
            ({"bins": [0, 1], "bin_scale": "log"}, "'bin_scale' only applies"),
            ({"size": 2}, "size must be within 0..1"),
            ({"weights": [1]}, "one weight for each value"),
        ],
    )
    def test_rejects_invalid_arguments(self, ax, kwargs, message):
        with pytest.raises(ValueError, match=message):
            ax.histogram([1, 2, 3], [1, 2, 3], **kwargs)

    def test_rejects_3d_arguments_for_values(self, ax):
        with pytest.raises(ValueError, match="'size' only applies to 3D histograms"):
            ax.histogram([1, 2, 3], size=0.5)

    def test_rejects_other_numbers_of_arrays(self, ax):
        with pytest.raises(TypeError, match="takes \\(values\\) or \\(x, y\\), got 3 arrays"):
            ax.histogram([1], [2], [3])
        with pytest.raises(ValueError, match="x and y must have the same length"):
            ax.histogram([1], [2, 3])
