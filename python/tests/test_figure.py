import io
import struct

import pytest

import sakz


def png_size(data: bytes) -> tuple[int, int]:
    assert data[:8] == b"\x89PNG\r\n\x1a\n"
    return struct.unpack(">II", data[16:24])


class TestSubplots:
    def test_single_axes(self):
        fig, ax = sakz.subplots()
        assert isinstance(fig, sakz.Figure)
        assert isinstance(ax, sakz.Axes)

    def test_row_and_column_are_flat_lists(self):
        _, row = sakz.subplots(1, 3)
        _, col = sakz.subplots(2, 1)
        assert len(row) == 3 and all(isinstance(ax, sakz.Axes) for ax in row)
        assert len(col) == 2 and all(isinstance(ax, sakz.Axes) for ax in col)

    def test_grid_is_list_of_rows(self):
        _, axs = sakz.subplots(2, 3)
        assert [len(row) for row in axs] == [3, 3]

    def test_no_squeeze(self):
        _, axs = sakz.subplots(squeeze=False)
        assert len(axs) == 1 and len(axs[0]) == 1

    def test_axes_property_and_figure_backref(self):
        fig, axs = sakz.subplots(1, 2)
        assert len(fig.axes) == 2
        assert axs[1].figure is fig

    def test_figure_starts_without_axes(self):
        fig = sakz.figure()
        assert fig.axes == []
        assert not hasattr(fig, "gca")

    def test_positive_grid(self):
        with pytest.raises(ValueError):
            sakz.subplots(0, 1)

    def test_replaced_axes_raise(self):
        fig, ax = sakz.subplots()
        fig.subplots(1, 2)
        with pytest.raises(RuntimeError, match="removed"):
            ax.scatter([1], [1])


class TestFigureSettings:
    def test_size_and_dpi(self):
        fig = sakz.figure(size=(4, 3), dpi=50)
        assert fig.get_size_inches() == (4, 3)
        assert fig.dpi == 50
        fig.set_size_inches(2, 1)
        fig.dpi = 100
        fig.subplots()
        buf = io.BytesIO()
        fig.save(buf)
        assert png_size(buf.getvalue()) == (200, 100)

    def test_size_as_tuple(self):
        fig = sakz.figure()
        fig.set_size_inches((5, 2))
        assert fig.get_size_inches() == (5, 2)

    @pytest.mark.parametrize("size", [(0, 1), (-1, 2)])
    def test_invalid_size(self, size):
        with pytest.raises(ValueError):
            sakz.figure(size=size)

    def test_invalid_dpi(self):
        fig = sakz.figure()
        with pytest.raises(ValueError):
            fig.dpi = 0

    def test_subplots_adjust(self):
        fig = sakz.figure()
        fig.subplots_adjust(left=0.2, column_spacing=0.5)
        with pytest.raises(ValueError):
            fig.subplots_adjust(left=0.95)

    def test_suptitle(self):
        fig, _ = sakz.subplots()
        fig.set_title("Overall", fontsize=20, fontweight="bold")
        assert "Overall" in fig.to_svg()
        with pytest.raises(ValueError, match="fontweight"):
            fig.set_title("x", fontweight="heavy")

    def test_repr(self):
        fig, _ = sakz.subplots(1, 2, size=(6, 3), dpi=100)
        assert repr(fig) == "<Figure size 600x300 with 2 Axes>"


class TestSavefig:
    @pytest.mark.parametrize(
        ("ext", "magic"),
        [
            ("png", b"\x89PNG"),
            ("svg", b"<svg"),
            ("pdf", b"%PDF"),
            ("jpg", b"\xff\xd8\xff"),
            ("webp", b"RIFF"),
        ],
    )
    def test_format_from_extension(self, tmp_path, ext, magic):
        fig, ax = sakz.subplots()
        ax.scatter([1, 2], [3, 4])
        path = tmp_path / f"out.{ext}"
        fig.save(path)
        assert path.read_bytes().startswith(magic)

    def test_str_path_and_explicit_format(self, tmp_path):
        fig, _ = sakz.subplots()
        path = tmp_path / "out.bin"
        fig.save(str(path), format="svg")
        assert path.read_bytes().startswith(b"<svg")

    def test_file_object(self):
        fig, _ = sakz.subplots()
        buf = io.BytesIO()
        fig.save(buf, format="svg")
        assert buf.getvalue().startswith(b"<svg")

    def test_unknown_format(self, tmp_path):
        fig, _ = sakz.subplots()
        with pytest.raises(ValueError):
            fig.save(tmp_path / "out.gif")
        with pytest.raises(ValueError):
            fig.save(io.BytesIO(), format="gif")

    def test_missing_directory(self, tmp_path):
        fig, _ = sakz.subplots()
        with pytest.raises(OSError):
            fig.save(tmp_path / "missing" / "out.png")



class TestPreview:
    @pytest.fixture(autouse=True)
    def reset(self):
        yield
        sakz.preview_format("auto")

    @pytest.fixture
    def fig(self):
        fig, ax = sakz.subplots()
        ax.scatter(range(100), range(100))
        return fig

    def test_small_figures_are_svg(self, fig):
        bundle = fig._repr_mimebundle_()
        assert list(bundle) == ["image/svg+xml"]
        assert bundle["image/svg+xml"].startswith("<svg")

    def test_large_figures_are_png(self, fig):
        sakz.preview_format("auto", max_svg_bytes=1000)
        bundle = fig._repr_mimebundle_()
        assert list(bundle) == ["image/png"]
        assert bundle["image/png"].startswith(b"\x89PNG")

    def test_forced_format(self, fig):
        sakz.preview_format("png")
        assert list(fig._repr_mimebundle_()) == ["image/png"]
        sakz.preview_format("svg", max_svg_bytes=1000)
        assert list(fig._repr_mimebundle_()) == ["image/svg+xml"]

    def test_include_and_exclude(self, fig):
        assert list(fig._repr_mimebundle_(exclude={"image/svg+xml"})) == ["image/png"]
        sakz.preview_format("png")
        assert list(fig._repr_mimebundle_(include=["image/svg+xml"])) == [
            "image/svg+xml"
        ]
        assert fig._repr_mimebundle_(include={"text/plain"}) == {}

    def test_invalid_format(self):
        with pytest.raises(ValueError, match="preview format"):
            sakz.preview_format("gif")


class TestAnimation:
    @staticmethod
    def turning() -> sakz.Figure:
        fig, ax = sakz.subplots()
        ax.bar3d([0, 1], [0, 1], [[1, 2], [3, 4]])
        return fig

    def test_animates_with_smil_unless_set(self):
        fig = self.turning()
        assert fig.get_animation() == "smil"
        svg = fig.to_svg()
        assert "<animate" in svg and "<style>" not in svg

    def test_animates_with_css(self):
        fig = self.turning()
        fig.set_animation("css")
        assert fig.get_animation() == "css"
        svg = fig.to_svg()
        assert "<animate" not in svg
        assert svg.count("<style>") == 1 and 'class="szv"' in svg

    def test_is_smaller_with_css(self):
        fig = self.turning()
        smil = len(fig.to_svg())
        fig.set_animation("css")
        assert len(fig.to_svg()) < smil / 2

    def test_rejects_unknown_animations(self):
        fig = self.turning()
        with pytest.raises(ValueError, match="'gif' is not a valid animation"):
            fig.set_animation("gif")  # type: ignore[arg-type]
