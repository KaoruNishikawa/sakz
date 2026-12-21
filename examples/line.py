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
    fig, axs = sakz.subplots(2, 2, figsize=(12, 9))
    (waves, styles), (gaps, helix) = axs
    fig.suptitle("sakz line plots", fontsize=16)

    # Format strings set the color, line style and marker at once
    x = [i * 0.1 for i in range(64)]
    waves.plot(x, [math.sin(v) for v in x], label="sin")
    waves.plot(x, [math.cos(v) for v in x], fmt="--", label="cos")
    waves.plot(x[::4], [math.sin(v) * math.cos(v) for v in x[::4]], fmt="ko", label="sin·cos")
    waves.set_title("Format strings and a legend")
    waves.grid()
    waves.legend(loc="lower left")

    for i, linestyle in enumerate(["-", "--", ":", "-."]):
        styles.plot(
            [0, 1, 2, 3],
            [i, i + 0.5, i, i + 0.5],
            linestyle=linestyle,
            linewidth=1 + i,
            marker="os^D"[i],
            markerfacecolor="white",
            label=f"'{linestyle}', width {1 + i}",
        )
    styles.set_title("Line styles, widths and markers")
    styles.set_ylim(-0.25, 4.75)
    styles.legend(loc="upper left", fontsize=9)

    # The line breaks where values are NaN, or not positive on a log scale
    x = [1 + i * 0.25 for i in range(40)]
    y = [math.nan if 12 <= i < 16 else math.exp(v) for i, v in enumerate(x)]
    gaps.plot(x, y, marker=".", label="eˣ, with a gap")
    gaps.set_yscale("log")
    gaps.set_title("A gap on a log scale")
    gaps.legend(loc="upper left")

    # With z values, the axes are 3D; in SVG output they turn
    t = [i * 0.05 for i in range(300)]
    helix.plot([math.cos(v) for v in t], [math.sin(v) for v in t], t, color="tab:purple")
    helix.set_title("A 3D line")
    helix.set_xlabel("x")
    helix.set_ylabel("y")
    helix.set_zlabel("z")

    OUTPUT.mkdir(exist_ok=True)
    fig.savefig(OUTPUT / "line_py.svg")
    fig.savefig(OUTPUT / "line_py.png")


if __name__ == "__main__":
    main()
