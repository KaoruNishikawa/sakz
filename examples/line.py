"""Line plots with the Python API: the same figure as `line.rs`.

The 3D helix turns slowly when the SVG output is opened in a browser.
Run with `uv run python examples/line.py`.
"""

from __future__ import annotations

import math
from pathlib import Path

import sakz

OUTPUT = Path(__file__).parent / "output"


def main() -> None:
    fig, axs = sakz.subplots(2, 2, size=(12, 9))
    # Turning with CSS makes the SVG a fraction of the size, for Chromium and
    # Firefox browsers
    fig.set_animation("css")
    (waves, styles), (gaps, helix) = axs
    fig.set_title("sakz line plots", fontsize=16)

    # Format strings set the color, line style and marker at once
    x = [i * 0.1 for i in range(64)]
    waves.line(x, [math.sin(v) for v in x], label="sin")
    waves.line(x, [math.cos(v) for v in x], format="--", label="cos")
    waves.line(x[::4], [math.sin(v) * math.cos(v) for v in x[::4]], format="ko", label="sin·cos")
    waves.set_title("Format strings and a legend")
    waves.grid()
    waves.legend(location="lower left")

    for i, linestyle in enumerate(["-", "--", ":", "-."]):
        styles.line(
            [0, 1, 2, 3],
            [i, i + 0.5, i, i + 0.5],
            linestyle=linestyle,
            linewidth=1 + i,
            marker="os^D"[i],
            markerfacecolor="white",
            label=f"'{linestyle}', width {1 + i}",
        )
    styles.set_title("Line styles, widths and markers")
    styles.set_limits(y=(-0.25, 4.75))
    styles.legend(location="upper left", fontsize=9)

    # The line breaks where values are NaN, or not positive on a log scale
    x = [1 + i * 0.25 for i in range(40)]
    y = [math.nan if 12 <= i < 16 else math.exp(v) for i, v in enumerate(x)]
    gaps.line(x, y, marker=".", label="eˣ, with a gap")
    gaps.set_scale(y="log")
    gaps.set_title("A gap on a log scale")
    gaps.legend(location="upper left")

    # With z values, the axes are 3D; in SVG output they turn
    t = [i * 0.05 for i in range(300)]
    helix.line([math.cos(v) for v in t], [math.sin(v) for v in t], t, color="tab:purple")
    helix.set_title("A 3D line")
    helix.set_label(x="x", y="y", z="z")

    OUTPUT.mkdir(exist_ok=True)
    fig.save(OUTPUT / "line_py.svg")
    fig.save(OUTPUT / "line_py.png")


if __name__ == "__main__":
    main()
