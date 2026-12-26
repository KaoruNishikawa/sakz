"""Plots in a TikZ-style drawing: a square wave and its Fourier series, each
plot tilted onto a plane seen at an angle, as on tikz.net.

The planes stand one behind another along a frequency axis: the square wave
in front, then the sine waves that add up to it, with its spectrum beside.
Run with `uv run python examples/tikz_figure.py`.
"""

from __future__ import annotations

import math
from pathlib import Path

from sakz import Figure
from sakz.tikz import Canvas, Point, cycle

OUTPUT = Path(__file__).parent / "output"

#: The size of each plot, in inches.
WIDTH, HEIGHT = 3.3, 1.5
#: Where the axes are in each plot, as fractions of its size: with room
#: inside the plot for the tick labels and axis labels of the front one.
LEFT, RIGHT, BOTTOM, TOP = 0.17, 0.97, 0.3, 0.95
TIME = (0.0, 4 * math.pi)
AMPLITUDE = (-1.5, 1.5)
#: The harmonics of the square wave shown, with its first terms.
HARMONICS = [1, 3, 5, 7]
#: Where a unit along the time axis of a plane goes: right, and a little down.
TIME_VECTOR = (1.0, -0.2)
#: How far successive planes are apart, in centimeters.
DEPTH = (1.1, 0.8)
COLORS = ["C0", "C1", "C2", "C3"]
#: The background of the front plot and of the spectrum: white, but
#: translucent, so that what is behind shows through it, faded.
BACKGROUND = (1.0, 1.0, 1.0, 0.75)

ts = [TIME[1] * i / 400 for i in range(401)]


def harmonic(n: int) -> list[float]:
    """The `n`th term of the Fourier series of a square wave."""
    return [4 / (math.pi * n) * math.sin(n * t) for t in ts]


def plot(ys: list[float], color: str, *, axes: bool) -> Figure:
    """A plot of `ys` against time, transparent but for its lines, so that
    plots behind it show through."""
    fig = Figure(size=(WIDTH, HEIGHT), facecolor="none")
    fig.subplots_adjust(left=LEFT, right=RIGHT, bottom=BOTTOM, top=TOP)
    ax = fig.subplots()
    ax.set_facecolor("none")
    ax.line(ts, ys, color=color, linewidth=1.2)
    ax.set_limits(x=TIME, y=AMPLITUDE)
    if axes:
        ax.set_ticks(x=[0, math.pi, 2 * math.pi, 3 * math.pi, 4 * math.pi], y=[-1, 0, 1])
        ax.set_tick_labels(x=["0", r"$\pi$", r"$2\pi$", r"$3\pi$", r"$4\pi$"], y=["-1", "0", "1"])
        ax.set_label(x="$t$", y="$f(t)$", fontsize=9)
    else:
        ax.set_axis_off()
    return fig


def on_plane(depth: float, t: float, y: float) -> Point:
    """The point at time `t` and amplitude `y` on the plane `depth` planes
    back, in centimeters."""
    u = (LEFT + (t - TIME[0]) / (TIME[1] - TIME[0]) * (RIGHT - LEFT)) * WIDTH * 2.54
    v = (BOTTOM + (y - AMPLITUDE[0]) / (AMPLITUDE[1] - AMPLITUDE[0]) * (TOP - BOTTOM)) * HEIGHT * 2.54
    return Point(depth * DEPTH[0] + u * TIME_VECTOR[0], depth * DEPTH[1] + u * TIME_VECTOR[1] + v)


# NOTE: Formatters would write `a -- b` as `a - -b`, which means the same
# fmt: off
def plane(c: Canvas, depth: float, figure: Figure) -> None:
    """`figure` on the plane at `depth`, with its border drawn."""
    # \begin{scope}[shift={(depth*DEPTH)}, x={(1,-0.2)}] ... \end{scope}
    with c.scope(shift=(depth * DEPTH[0], depth * DEPTH[1]), x_vector=TIME_VECTOR):
        c.add_figure(figure, at=(0, 0), anchor="south west")
        c.draw(Point(0, 0).rectangle_to(Point(WIDTH * 2.54, HEIGHT * 2.54)),
               color="black!30", linewidth="very thin")


def main() -> None:
    c = Canvas(dpi=200)
    back = len(HARMONICS) + 0.8
    # A little beyond the end of the planes, clear of their lines
    end = TIME[1] * 1.06

    # From the back, so that nearer lines are drawn over farther ones
    for depth, n, color in reversed(list(zip(range(1, 5), HARMONICS, COLORS))):
        plane(c, depth, plot(harmonic(n), color, axes=False))

    # The spectrum, on a plane along the right of the others, with the
    # frequency axis from the front back
    side = [on_plane(depth, end, y) for depth, y in [(0, AMPLITUDE[0]), (len(HARMONICS) + 0.5, AMPLITUDE[0]),
                                                    (len(HARMONICS) + 0.5, AMPLITUDE[1]), (0, AMPLITUDE[1])]]
    c.draw(side[0] -- side[1] -- side[2] -- side[3] -- cycle, color="black!30", fill=BACKGROUND,
           linewidth="very thin")
    c.draw(on_plane(0, end, 0).line_to(on_plane(back, end, 0)), arrows="->")
    c.node(r"$\omega$", at=on_plane(back, end, 0), anchor="south west")
    for depth, n, color in zip(range(1, 5), HARMONICS, COLORS):
        # The amplitude of each harmonic, at its frequency
        top = on_plane(depth, end, 4 / (math.pi * n))
        c.draw(on_plane(depth, end, 0).line_to(top), color=color, linewidth="very thick")
        c.node(f"${n}\\omega_0$" if n > 1 else r"$\omega_0$", at=on_plane(depth, end, 0),
               anchor="north west", fontsize=8)

    total = [sum(values) for values in zip(*(harmonic(n) for n in HARMONICS))]
    square = [1.0 if math.sin(t) >= 0 else -1.0 for t in ts]
    front = plot(total, "black", axes=True)
    front.set_facecolor(BACKGROUND)
    front.axes[0].line(ts, square, color="black!40", linestyle="dashed", linewidth=0.8)
    plane(c, 0, front)

    OUTPUT.mkdir(exist_ok=True)
    for extension in ["svg", "png", "pdf"]:
        c.save(OUTPUT / f"tikz_figure_py.{extension}")
# fmt: on


if __name__ == "__main__":
    main()
