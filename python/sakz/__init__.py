from ._sakz import ffi, lib


class Figure:
    def __init__(self) -> None:
        self.fig = lib.sakz_figure_new()

    def __del__(self) -> None:
        lib.sakz_figure_free(self.fig)

    def save(self, filename: str) -> None:
        _filename = ffi.new("char[]", filename.encode())
        result = lib.sakz_figure_save(self.fig, _filename)
        if result != 0:
            raise RuntimeError("Failed to save figure")
