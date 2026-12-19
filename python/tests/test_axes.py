import pytest

import sakz


@pytest.fixture
def ax():
    _, ax = sakz.subplots()
    return ax


class TestLimits:
    def test_autoscaled(self, ax):
        ax.scatter([0, 10], [0, 1])
        left, right = ax.get_xlim()
        assert left < 0 and right > 10

    def test_two_arguments(self, ax):
        ax.set_xlim(-1, 5)
        ax.set_ylim(2, 3)
        assert ax.get_xlim() == (-1, 5)
        assert ax.get_ylim() == (2, 3)

    def test_pair(self, ax):
        ax.set_xlim((0, 2))
        assert ax.get_xlim() == (0, 2)

    def test_one_side(self, ax):
        ax.scatter([1, 9], [1, 9])
        ax.set_xlim(right=20)
        left, right = ax.get_xlim()
        assert right == 20 and left < 1

    def test_pair_and_right(self, ax):
        with pytest.raises(ValueError):
            ax.set_xlim((0, 1), 2)

    def test_scale(self, ax):
        ax.scatter([1, 1000], [1, 2])
        ax.set_xscale("log")
        left, right = ax.get_xlim()
        assert 0 < left < 1 and right > 1000
        with pytest.raises(ValueError, match="scale"):
            ax.set_yscale("symlog")


class TestDecorations:
    def test_labels_and_title(self, ax):
        ax.set_xlabel("time", labelpad=8, color="tab:red")
        ax.set_ylabel("height", fontsize=14)
        ax.set_title("Title", fontweight="bold")
        svg = ax.figure.to_svg()
        assert "time" in svg and "height" in svg and "Title" in svg

    def test_ticks(self, ax):
        ax.set_xticks([0, 1, 2], labels=["zero", "one", "two"])
        assert "one" in ax.figure.to_svg()
        with pytest.raises(ValueError, match="labels"):
            ax.set_yticks([0, 1], labels=["a"])

    def test_grid(self, ax):
        ax.grid(axis="x")
        ax.grid(False)
        with pytest.raises(ValueError):
            ax.grid(axis="z")

    def test_legend(self, ax):
        ax.scatter([1], [1], label="first")
        ax.legend(loc="lower right", title="Legend", ncols=2, frameon=False)
        assert "first" in ax.figure.to_svg()
        with pytest.raises(ValueError, match="location"):
            ax.legend(loc="top")

    @pytest.mark.parametrize("aspect", ["auto", "equal", 2.0, 1])
    def test_aspect(self, ax, aspect):
        ax.set_aspect(aspect)

    @pytest.mark.parametrize("aspect", ["square", 0, -1.0])
    def test_invalid_aspect(self, ax, aspect):
        with pytest.raises(ValueError):
            ax.set_aspect(aspect)

    def test_margins(self, ax):
        ax.scatter([0, 10], [0, 10])
        ax.margins(0)
        assert ax.get_xlim() == (0, 10)
        ax.margins(0.1, 0)
        assert ax.get_xlim() == (-1, 11) and ax.get_ylim() == (0, 10)
        ax.margins(y=0.5)
        assert ax.get_ylim() == (-5, 15)
        with pytest.raises(ValueError):
            ax.margins(0.1, x=0.2)

    def test_axis_off(self, ax):
        ax.scatter([1, 2], [1, 2])
        ax.set_xlabel("hidden")
        ax.set_axis_off()
        assert "hidden" not in ax.figure.to_svg()
        ax.set_axis_on()
        assert "hidden" in ax.figure.to_svg()

    def test_frame_and_facecolor(self, ax):
        ax.set_facecolor((0.9, 0.9, 1.0))
        ax.set_frame_on(False)
        with pytest.raises(ValueError):
            ax.set_facecolor("notacolor")


class Test3D:
    def test_view_and_rotation(self, ax):
        ax.scatter([0, 1], [0, 1], zs=[0, 1])
        ax.set_zlabel("depth")
        ax.set_zlim(0, 2)
        assert ax.get_zlim() == (0, 2)
        ax.view_init(elev=10, azim=45)
        assert "animateTransform" in ax.figure.to_svg()
        ax.set_rotation(None)
        assert "animateTransform" not in ax.figure.to_svg()

    def test_animate_switch(self, ax):
        ax.scatter([0, 1], [0, 1], zs=[0, 1], animate=False)
        assert "animateTransform" not in ax.figure.to_svg()
        ax.scatter([0, 1], [1, 0], zs=[1, 0], animate=True)
        assert "animateTransform" in ax.figure.to_svg()

    def test_animate_keeps_speed(self, ax):
        ax.set_rotation(5)
        ax.scatter([0, 1], [0, 1], zs=[0, 1], animate=True)
        assert 'dur="5s"' in ax.figure.to_svg()

    def test_animate_needs_3d(self, ax):
        with pytest.raises(ValueError, match="3D"):
            ax.scatter([0, 1], [0, 1], animate=True)

    def test_invalid_rotation(self, ax):
        with pytest.raises(ValueError):
            ax.set_rotation(0)
        with pytest.raises(ValueError):
            ax.set_rotation(10, frames=0)
