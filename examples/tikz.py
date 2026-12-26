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
#: The radius of the states, in centimeters: half their size of 28 points.
RADIUS = 14 / (72 / 2.54)


def bend_height(distance: float, bend: float) -> float:
    """How far the middle of a curve between states `distance` apart, bent
    `bend` degrees by `to`, is from the line between their centers: where
    TikZ puts a node `midway` along it."""
    lift, spread = math.sin(math.radians(bend)), math.cos(math.radians(bend))
    # The curve leaves and enters the borders, and its control points reach
    # 0.3915 of the way between those ends, as in TikZ
    reach = 0.3915 * (distance - 2 * RADIUS * spread)
    return lift * (RADIUS + 0.75 * reach)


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

    # \draw[edge] (q0) to[bend left=30] node[midway, above] {a} (q1); ...
    for a, b, label, bend, steps in [
        (q0, q1, "a", 30, 1),
        (q1, q2, "b", 30, 1),
        (q2, q1, "a", 30, -1),
        (q2, q0, "b", 60, -2),
    ]:
        c.draw(a.to(b, bend=bend), style=EDGE)
        # Bent left, a curve rightward passes above the states, and one
        # leftward below them
        height = bend_height(2.5 * abs(steps), bend)
        c.node(label, at=between(a, b) + Point(0, height if steps > 0 else -height),
               anchor="south" if steps > 0 else "north")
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
    theta = 60
    with c.scope(shift=(10, 0), scale=2):
        # \draw[very thin, gray] (-1.2,-1.2) grid[step=0.5] (1.2,1.2);
        c.draw(Point(-1.2, -1.2).grid_to(Point(1.2, 1.2), step=0.5), color="gray!40",
               linewidth="very thin")
        # \draw[->] (-1.4,0) -- (1.4,0) node[right] {x};
        c.draw(Point(-1.4, 0) -- Point(1.4, 0), arrows="->")
        c.draw(Point(0, -1.4) -- Point(0, 1.4), arrows="->")
        c.node("$x$", at=(1.4, 0), anchor="west")
        c.node("$y$", at=(0, 1.4), anchor="south")
        c.draw(Point(0, 0).circle(1), linewidth="thick")

        # \filldraw[fill=green!20] (0,0) -- (3mm,0) arc (0:60:3mm) -- cycle;
        c.draw((Point(0, 0) -- Point(0.3, 0)).arc(start=0, end=theta, radius=0.3) -- cycle,
               fill="green!20", color="green!50!black")
        c.node(r"$\theta$", at=Polar(theta / 2, 0.45), fontsize=9)

        # \draw[red, very thick] (60:1) -- (60:1 |- 0,0); ...
        point = Polar(theta, 1)
        foot = Point(math.cos(math.radians(theta)), 0)
        c.draw(point -- foot, color="red", linewidth="very thick")
        c.draw(Point(0, 0) -- foot, color="blue", linewidth="very thick")
        c.draw(Point(0, 0) -- point, linewidth="semithick")
        # Low along the line, where the circle leaves room beside it
        c.node(r"$\sin\theta$", at=between(point, foot, 0.7) + Point(0.03, 0), anchor="west",
               color="red", fontsize=9)
        c.node(r"$\cos\theta$", at=between(Point(0, 0), foot) + Point(0, -0.05), anchor="north",
               color="blue", fontsize=9)
        c.draw(point.circle(0.04), fill="black")

        # \node[below left] at (-1,0) {-1}; ...: outside the circle, which
        # crosses the axes there
        for v in [-1, 1]:
            c.node(f"{v}", at=(v, 0), anchor="north east" if v < 0 else "north west",
                   fontsize=8)
            c.node(f"{v}", at=(0, v), anchor="north east" if v < 0 else "south east",
                   fontsize=8)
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
