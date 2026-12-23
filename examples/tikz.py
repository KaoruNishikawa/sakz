"""Drawings in the style of TikZ: a state machine and a unit circle.

Comments give the TikZ each part stands for.
Run with `uv run python examples/tikz.py`.
"""

from __future__ import annotations

import math
from pathlib import Path

from sakz.tikz import Canvas, Node, Point, Polar, Style, between, cycle

OUTPUT = Path(__file__).parent / "output"

# \tikzset{state/.style={circle, draw, fill=blue!10, semithick}}
STATE = Style(fill="blue!10", linewidth="semithick")
# \tikzset{edge/.style={-stealth, semithick}}
EDGE = Style(arrows="-stealth", linewidth="semithick")


# NOTE: Formatters would write `a -- b` as `a - -b`, which means the same
# fmt: off
def automaton(c: Canvas) -> None:
    """A state machine that accepts words ending in "ab"."""
    # \node[state] (q0) at (0,0) {q0}; ...
    q0, q1, q2 = (
        c.node(name, at=(2.5 * i, 0), shape="circle", draw=True, minimum_size=28,
               style=STATE)
        for i, name in enumerate(["$q_0$", "$q_1$", "$q_2$"])
    )
    # \node[state, double] ... : a second circle around the accepting state
    c.draw(q2.center.circle(0.6), linewidth="semithick")

    # \draw[edge] ($(q0.west)+(-0.8,0)$) node[left] {start} -- (q0);
    start = q0.west + Point(-0.8, 0)
    c.node("start", at=start, anchor="east")
    c.draw(start -- q0, style=EDGE)

    # \draw[edge] (q0) to[bend left=30] node[above] {a} (q1); ...
    for a, b, label, bend, below in [
        (q0, q1, "a", 30, 0.35),
        (q1, q2, "b", 30, 0.35),
        (q2, q1, "a", 30, -0.65),
        (q2, q0, "b", 60, -1.95),
    ]:
        c.draw(a.to(b, bend=bend), style=EDGE)
        c.node(label, at=between(a, b) + Point(0, below),
               anchor="south" if below > 0 else "north")
    loop(c, q0, "b", direction=-90)
    loop(c, q1, "a", direction=90)


def loop(c: Canvas, state: Node, label: str, *, direction: float) -> None:
    """A loop out of a state, as TikZ's `to[loop above]`."""
    out, back = direction + 25, direction - 25
    c.draw(state.angle(out).curve_to(state.angle(back),
                                     controls=(+Polar(out, 0.9), +Polar(back, 0.9))),
           style=EDGE)
    up = math.sin(math.radians(direction)) > 0
    c.node(label, at=state.angle(direction) + Polar(direction, 0.7),
           anchor="south" if up else "north")


def unit_circle(c: Canvas) -> None:
    """sin and cos of an angle on the unit circle."""
    theta = 50
    with c.scope(shift=(10, 0), scale=1.6):
        # \draw[very thin, gray] (-1.2,-1.2) grid[step=0.5] (1.2,1.2);
        c.draw(Point(-1.2, -1.2).grid_to(Point(1.2, 1.2), step=0.5), color="gray!40",
               linewidth="very thin")
        # \draw[->] (-1.4,0) -- (1.4,0) node[right] {x};
        c.draw(Point(-1.4, 0) -- Point(1.4, 0), arrows="->")
        c.draw(Point(0, -1.4) -- Point(0, 1.4), arrows="->")
        c.node("$x$", at=(1.4, 0), anchor="west")
        c.node("$y$", at=(0, 1.4), anchor="south")
        c.draw(Point(0, 0).circle(1), linewidth="thick")

        # \filldraw[fill=green!20] (0,0) -- (3mm,0) arc (0:50:3mm) -- cycle;
        c.draw((Point(0, 0) -- Point(0.3, 0)).arc(start=0, end=theta, radius=0.3) -- cycle,
               fill="green!20", color="green!50!black")
        c.node(r"$\theta$", at=Polar(theta / 2, 0.45), fontsize=9)

        # \draw[red, very thick] (30:1cm) -- +(0,-0.5); ...
        point = Polar(theta, 1)
        foot = Point(math.cos(math.radians(theta)), 0)
        c.draw(point -- foot, color="red", linewidth="very thick")
        c.draw(Point(0, 0) -- foot, color="blue", linewidth="very thick")
        c.draw(Point(0, 0) -- point, linewidth="semithick")
        c.node(r"$\sin\theta$", at=between(point, foot) + Point(0.05, 0), anchor="west",
               color="red", fontsize=9)
        c.node(r"$\cos\theta$", at=between(Point(0, 0), foot) + Point(0, -0.05), anchor="north",
               color="blue", fontsize=9)
        c.draw(point.circle(0.04), fill="black")

        # \foreach \x in {-1, 1} \node[below left] at (\x,0) {\x};
        for x in [-1, 1]:
            c.node(f"{x}", at=(x, 0), anchor="north east", fontsize=8)
            c.node(f"{x}", at=(0, x), anchor="north east", fontsize=8)
# fmt: on


def main() -> None:
    c = Canvas(padding=6)
    automaton(c)
    unit_circle(c)

    OUTPUT.mkdir(exist_ok=True)
    c.save(OUTPUT / "tikz_py.svg")
    # A small picture; twice the pixels keep it sharp when shown large
    fig = c.figure()
    fig.dpi = 200
    fig.save(OUTPUT / "tikz_py.png")


if __name__ == "__main__":
    main()
