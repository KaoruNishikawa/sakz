import threading

import numpy as np
import pytest

import sakz


@pytest.fixture
def fig_ax():
    return sakz.subplots()


@pytest.fixture
def ax(fig_ax):
    return fig_ax[1]


class TestScatter:
    def test_returns_scatter(self, ax):
        sc = ax.scatter([1, 2, 3], [3, 2, 1], label="points")
        assert isinstance(sc, sakz.Scatter)
        assert len(sc) == 3
        assert sc.get_label() == "points"
        sc.set_label("renamed")
        assert sc.get_label() == "renamed"
        assert repr(sc) == "<Scatter of 3 points>"

    def test_accepts_any_sequence(self, ax):
        sc = ax.scatter(range(4), (0.5, 1, 2, 4))
        assert len(sc) == 4

    @pytest.mark.parametrize(
        "x",
        [
            np.arange(6.0),
            np.arange(0.0, 6.0, 0.5)[::2],
            np.arange(6, dtype=np.float32),
            np.arange(6),
            np.arange(6.0).astype(">f8"),
        ],
        ids=["float64", "strided", "float32", "int64", "big-endian"],
    )
    def test_accepts_numpy_arrays(self, ax, x):
        y = np.linspace(0, 1, 6)
        sc = ax.scatter(x, y, y, size=np.full(6, 5.0), values=y)
        assert len(sc) == 6
        assert ax.get_limits("x") == pytest.approx((-0.25, 5.25))

    def test_rasterize_draws_an_image_in_vector_output(self, ax, tmp_path):
        ax.scatter([1, 2, 3], [3, 1, 2], rasterize=True)
        svg = ax.figure.to_svg()
        assert svg.count("<image") == 1 and "<use" not in svg
        ax.figure.save(tmp_path / "rasterized.pdf")
        assert (tmp_path / "rasterized.pdf").read_bytes().startswith(b"%PDF")

    def test_rejects_2d_arrays(self, ax):
        with pytest.raises(ValueError, match="1-dimensional"):
            ax.scatter(np.zeros((2, 2)), [1, 2])

    def test_all_options(self, ax):
        ax.scatter(
            [1, 2, 3],
            [3, 2, 1],
            size=[10, 20, 30],
            values=[0.1, 0.5, 0.9],
            marker="D",
            colormap="viridis_r",
            color_scale="log",
            color_range=(0.1, 1.0),
            alpha=0.5,
            linewidths=2,
            edgecolors="k",
            zorder=3,
        )
        assert ax.figure.to_svg().count("<path") >= 3

    def test_length_mismatch(self, ax):
        with pytest.raises(ValueError, match="same length"):
            ax.scatter([1, 2], [1])
        with pytest.raises(ValueError, match="x and z"):
            ax.scatter([1, 2], [1, 2], [1])

    def test_takes_only_data_positionally(self, ax):
        with pytest.raises(TypeError):
            ax.scatter([1, 2], [1, 2], [1, 2], [10, 20])
        with pytest.raises(TypeError):
            ax.scatter(x=[1, 2], y=[1, 2])

    @pytest.mark.parametrize(
        "kwargs",
        [
            {"size": [1, 2]},
            {"marker": "?"},
            {"colormap": "nope"},
            {"color_scale": "sqrt"},
            {"alpha": 1.5},
            {"linewidths": -1},
            {"edgecolors": ["r", "g"]},
            {"color": "notacolor"},
            {"color": ["r", "g"]},
            {"color": [(1.5, 0, 0)] * 3},
            {"values": [1, 2]},
            {"color": "r", "values": [1, 2, 3]},
        ],
    )
    def test_invalid_arguments(self, ax, kwargs):
        with pytest.raises(ValueError):
            ax.scatter([1, 2, 3], [1, 2, 3], **kwargs)


class TestColors:
    def test_single_color_forms(self, ax):
        for color in ["red", "#39f", "C3", "0.5", (0.2, 0.4, 0.6), (0.2, 0.4, 0.6, 0.5)]:
            ax.scatter([1, 2], [1, 2], color=color)

    def test_color_cycle(self, ax):
        ax.scatter([1], [1])
        ax.scatter([2], [2])
        svg = ax.figure.to_svg()
        assert "#1f77b4" in svg and "#ff7f0e" in svg

    def test_per_point_colors(self, ax):
        ax.scatter([1, 2], [1, 2], color=["red", (0, 0, 1)])
        svg = ax.figure.to_svg()
        assert "#ff0000" in svg and "#0000ff" in svg

    def test_values_are_colormapped(self, ax):
        sc = ax.scatter([1, 2, 3], [1, 2, 3], values=[0.0, 0.5, 1.0])
        ax.figure.colorbar(sc)

    def test_three_numbers_as_color_are_rgb(self, ax):
        # Three numbers for three points: one RGB color, as they are a color
        sc = ax.scatter([1, 2, 3], [1, 2, 3], color=[1.0, 0.0, 0.0])
        assert "#ff0000" in ax.figure.to_svg()
        with pytest.raises(ValueError, match="no values"):
            ax.figure.colorbar(sc)

    def test_color_range(self, ax):
        sc = ax.scatter([1, 2], [1, 2], values=[5.0, 5.0], colormap="gray", color_range=(0, 10))
        assert "#808080" in ax.figure.to_svg()
        sc.set_color_range(max=5)
        assert "#ffffff" in ax.figure.to_svg()

    def test_edgecolors(self, ax):
        ax.scatter([1, 2], [1, 2], edgecolors="none")
        ax.scatter([1, 2], [1, 2], edgecolors="face")
        ax.scatter([1, 2], [1, 2], edgecolors=["k", "r"])
        ax.scatter([1, 2], [1, 2], edgecolors=(0, 0, 0, 0.5))


class TestColorbar:
    def test_colorbar(self, fig_ax):
        fig, ax = fig_ax
        sc = ax.scatter([1, 2, 3], [1, 2, 3], values=[1, 2, 3])
        cb = fig.colorbar(sc, label="value")
        assert isinstance(cb, sakz.Colorbar)
        cb.set_label("renamed", fontsize=12)
        svg = fig.to_svg()
        assert "renamed" in svg and "linearGradient" in svg

    def test_scatter_setters(self, fig_ax):
        fig, ax = fig_ax
        sc = ax.scatter([1, 2, 3], [1, 2, 3], values=[1, 2, 3])
        sc.set_colormap("plasma")
        sc.set_color_range(0, 10)
        sc.set_alpha(0.3)
        sc.set_zorder(5)
        with pytest.raises(ValueError):
            sc.set_colormap("nope")
        with pytest.raises(ValueError):
            sc.set_alpha(-0.1)
        fig.colorbar(sc)
        assert "10" in fig.to_svg()

    def test_other_figure(self, fig_ax):
        fig, _ = fig_ax
        _, other = sakz.subplots()
        sc = other.scatter([1], [1], values=[1])
        with pytest.raises(ValueError, match="another figure"):
            fig.colorbar(sc)


def test_figures_render_in_threads():
    errors = []

    def draw(i):
        try:
            fig, ax = sakz.subplots()
            ax.scatter(range(100), range(100), values=range(100))
            assert fig.to_svg().startswith("<svg")
        except Exception as err:  # noqa: BLE001
            errors.append(err)

    threads = [threading.Thread(target=draw, args=(i,)) for i in range(4)]
    for t in threads:
        t.start()
    for t in threads:
        t.join()
    assert errors == []
