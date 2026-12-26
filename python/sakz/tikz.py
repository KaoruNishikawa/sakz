"""Drawings in the style of TikZ.

A `Canvas` is a TikZ picture: paths and nodes placed by coordinates, in
centimeters, saved at their own size.

>>> from sakz.tikz import Canvas, Point, Polar, cycle
>>> c = Canvas()
>>> c.draw(Point(0, 0) -- Point(2, 0) -- Point(2, 1) -- cycle, color="blue", fill="blue!20")
>>> a = c.node("A", at=(0, -1), draw=True)
>>> b = c.node("B", at=(3, -1), draw=True, shape="circle")
>>> c.draw(a -- b, arrows="->")
>>> c.draw(a.to(b, bend=30), arrows="->", linestyle="dashed")
>>> c.save("picture.svg")

Paths are written as in TikZ, with Python's operators:

- `a -- b` is a line to `b`, and `a -- cycle` closes the path
- `a | -b` goes vertically, then horizontally to `b`, as TikZ's `|-`; the
  other way round, `-|`, is `a.horizontal_then_vertical(b)`. Python reads
  `|` after `-`, so `a | -b -- c` works, but `a -- b | -c -- d` is `(a -- b) | (-c -- d)`
- `++Point(1, 0)` is relative to the last point, and moves it; `+Point(1, 0)` is
  relative too, but does not move it
- `a + Point(1, 0)` is `a` moved by an offset, as TikZ's `($(a)+(1,0)$)`, and
  `between(a, b)` the midpoint, as `($(a)!0.5!(b)$)`. In a path, put sums
  in parentheses, as `a -- (b + Point(1, 0))`: Python reads `+` and `-` in order
- methods add what has no operator: `.curve_to`, `.to`, `.circle`, `.arc`,
  `.rectangle_to` and `.grid_to`

`c.add_figure(fig, at=(0, 0))` puts a figure of plots in the picture, as
pgfplots' `axis` in a `tikzpicture`. In a `scope` it is moved, turned, scaled
and slanted with the scope's coordinates, text and all, so that a scope with
`x_vector=(1, -0.3)` tilts it onto a plane seen at an angle.

Formatters such as black and ruff write `a -- b` as `a - -b`, which means the
same; keep the TikZ spelling with `# fmt: off`, or use the methods.

Options are keyword arguments, as `color="red"` and `linewidth="thick"`, not
TikZ option strings. Node text may have math between dollar signs, as
`c.node(r"$\\alpha$")`. Colors include TikZ mixes, as `"red!30"` and
`"red!30!blue"`. Instead of `\\foreach`, use Python's `for`.
"""

from __future__ import annotations

import math
import os
from collections.abc import Container, Iterator
from contextlib import contextmanager
from dataclasses import dataclass, fields, replace
from typing import TYPE_CHECKING, Literal, NoReturn, Union

from ._sakz import Drawing

if TYPE_CHECKING:
    from ._sakz import ColorLike, Figure, ImageFormatName, _SupportsWrite

__all__ = [
    "Anchor",
    "Canvas",
    "Coordinate",
    "Node",
    "Point",
    "Path",
    "Polar",
    "Style",
    "between",
    "cycle",
]

#: TikZ's named line widths, in points.
LINE_WIDTHS = {
    "ultra thin": 0.1,
    "very thin": 0.2,
    "thin": 0.4,
    "semithick": 0.6,
    "thick": 0.8,
    "very thick": 1.2,
    "ultra thick": 1.6,
}

LineWidth = Union[
    float,
    Literal[
        "ultra thin",
        "very thin",
        "thin",
        "semithick",
        "thick",
        "very thick",
        "ultra thick",
    ],
]
AnchorName = Literal[
    "center",
    "north",
    "south",
    "east",
    "west",
    "north east",
    "north west",
    "south east",
    "south west",
]

#: How far the control points of a bent `to` are, as a fraction of the
#: distance between its ends: TikZ's, for `looseness=1`.
_BEND_CONTROL = 0.3915

#: Control point distance for a Bézier quarter circle of radius 1.
_KAPPA = 4 / 3 * (math.sqrt(2) - 1)

_Point = tuple[float, float]
#: A letter of SVG path data: move, line, cubic curve or close.
_Kind = Literal["M", "L", "C", "Z"]


def _linewidth(width: LineWidth) -> float:
    if isinstance(width, str):
        try:
            return LINE_WIDTHS[width.replace("_", " ")]
        except KeyError:
            names = ", ".join(repr(name) for name in LINE_WIDTHS)
            raise ValueError(
                f"{width!r} is not a valid line width; use a number of points or one of {names}"
            ) from None
    return float(width)


# ---------------------------------------------------------------------------
# Transforms


@dataclass(frozen=True)
class _Affine:
    """`(x, y) -> (a x + c y + e, b x + d y + f)`."""

    a: float = 1.0
    b: float = 0.0
    c: float = 0.0
    d: float = 1.0
    e: float = 0.0
    f: float = 0.0

    def apply(self, x: float, y: float) -> _Point:
        return (self.a * x + self.c * y + self.e, self.b * x + self.d * y + self.f)

    def linear(self, x: float, y: float) -> _Point:
        """Apply without the shift, to a direction or an offset."""
        return (self.a * x + self.c * y, self.b * x + self.d * y)

    def inverse(self, x: float, y: float) -> _Point:
        det = self.a * self.d - self.b * self.c
        x, y = x - self.e, y - self.f
        return ((self.d * x - self.c * y) / det, (-self.b * x + self.a * y) / det)

    def then(self, inner: _Affine) -> _Affine:
        """`inner` applied first, then `self`."""
        return _Affine(
            a=self.a * inner.a + self.c * inner.b,
            b=self.b * inner.a + self.d * inner.b,
            c=self.a * inner.c + self.c * inner.d,
            d=self.b * inner.c + self.d * inner.d,
            e=self.a * inner.e + self.c * inner.f + self.e,
            f=self.b * inner.e + self.d * inner.f + self.f,
        )


# ---------------------------------------------------------------------------
# Coordinates


class Coordinate:
    """A point a path can go through.

    Its operators build paths: `-a` is a line to `a`, so that `a -- b` is a
    path from `a` to `b`, and `+a` and `++a` make `a` relative.
    """

    def _resolve(self, transform: _Affine) -> _Point:
        """The point on the canvas."""
        raise NotImplementedError

    def _node(self) -> Node | None:
        """The node this coordinate is the center of, if any: paths to it
        stop at its border."""
        return None

    def __neg__(self) -> _LineTo:
        return _LineTo(self)

    def __pos__(self) -> _Relative:
        return _Relative(self, move=False)

    def __sub__(self, other: _LineTo) -> Path:
        if not isinstance(other, _LineTo):
            return NotImplemented
        return Path(self) - other

    def __or__(self, other: _LineTo) -> Path:
        if not isinstance(other, _LineTo):
            return NotImplemented
        return Path(self) | other

    def __add__(self, offset: Coordinate) -> Coordinate:
        """This point moved by `offset`, such as `Point(1, 0)`, which is turned
        and scaled with the scope, as a relative coordinate is."""
        if not isinstance(offset, Coordinate):
            return NotImplemented
        # NOTE: Fail here, not when the path is drawn, if it is no offset
        offset._vector()
        return _Shifted(self, offset)

    def _vector(self) -> _Point:
        """The coordinate as an offset, for relative coordinates."""
        raise TypeError(f"{self!r} cannot be used as an offset; use Point or Polar")

    # NOTE: The path methods start a path at this coordinate
    def line_to(self, target: Target) -> Path:
        return Path(self).line_to(target)

    def horizontal_then_vertical(self, target: Target) -> Path:
        return Path(self).horizontal_then_vertical(target)

    def vertical_then_horizontal(self, target: Target) -> Path:
        return Path(self).vertical_then_horizontal(target)

    def curve_to(self, target: Target, *, controls: Target | tuple[Target, Target]) -> Path:
        return Path(self).curve_to(target, controls=controls)

    def to(self, target: Target, *, bend: float = 0.0) -> Path:
        return Path(self).to(target, bend=bend)

    def circle(self, radius: float) -> Path:
        return Path(self).circle(radius)

    def arc(self, *, start: float, end: float, radius: float) -> Path:
        return Path(self).arc(start=start, end=end, radius=radius)

    def rectangle_to(self, corner: Target) -> Path:
        return Path(self).rectangle_to(corner)

    def grid_to(self, corner: Target, *, step: float = 1.0) -> Path:
        return Path(self).grid_to(corner, step=step)


@dataclass(frozen=True)
class Point(Coordinate):
    """A point in centimeters, as TikZ's `(x,y)`."""

    x: float
    y: float

    def _resolve(self, transform: _Affine) -> _Point:
        return transform.apply(self.x, self.y)

    def _vector(self) -> _Point:
        return (self.x, self.y)


@dataclass(frozen=True)
class Polar(Coordinate):
    """A point at `angle` degrees and `radius` centimeters from the origin,
    as TikZ's `(angle:radius)`."""

    angle: float
    radius: float

    def _vector(self) -> _Point:
        rad = math.radians(self.angle)
        return (self.radius * math.cos(rad), self.radius * math.sin(rad))

    def _resolve(self, transform: _Affine) -> _Point:
        return transform.apply(*self._vector())


@dataclass(frozen=True)
class Anchor(Coordinate):
    """A point of a node, as TikZ's `(a.north)`. It is fixed on the canvas,
    and scopes do not move it."""

    x: float
    y: float

    def _resolve(self, transform: _Affine) -> _Point:
        return (self.x, self.y)


@dataclass(frozen=True)
class _Between(Coordinate):
    a: Coordinate
    b: Coordinate
    t: float

    def _resolve(self, transform: _Affine) -> _Point:
        (ax, ay), (bx, by) = self.a._resolve(transform), self.b._resolve(transform)
        return (ax + (bx - ax) * self.t, ay + (by - ay) * self.t)


@dataclass(frozen=True)
class _Shifted(Coordinate):
    base: Coordinate
    offset: Coordinate

    def _resolve(self, transform: _Affine) -> _Point:
        x, y = self.base._resolve(transform)
        dx, dy = transform.linear(*self.offset._vector())
        return (x + dx, y + dy)


def between(a: Target, b: Target, t: float = 0.5) -> Coordinate:
    """The point a fraction `t` of the way from `a` to `b`, as TikZ's
    `($(a)!t!(b)$)`: the midpoint by default."""
    return _Between(_coordinate(a), _coordinate(b), t)


class _Cycle:
    """Where `-- cycle` closes a path."""

    def __neg__(self) -> _LineTo:
        return _LineTo(self)

    def __repr__(self) -> str:
        return "cycle"


#: Close the path, as TikZ's `cycle`: `a -- b -- cycle`.
cycle = _Cycle()


@dataclass(frozen=True)
class _Relative:
    """`+a` or `++a`: an offset from the last point."""

    offset: Coordinate
    move: bool

    def __pos__(self) -> _Relative:
        if self.move:
            raise TypeError("use + or ++ for a relative coordinate, not more")
        return _Relative(self.offset, move=True)

    def __neg__(self) -> _LineTo:
        return _LineTo(self)


@dataclass(frozen=True)
class _LineTo:
    """`-a`, the right-hand side of `--` and `|-`: the first target, and the
    lines after it, as in `a | -b -- c`, where Python reads `-b -- c` first."""

    target: Coordinate | _Relative | _Cycle
    rest: tuple[_Op, ...] = ()

    def __sub__(self, other: _LineTo) -> _LineTo:
        if not isinstance(other, _LineTo):
            return NotImplemented
        return _LineTo(self.target, (*self.rest, _line_or_close(other.target), *other.rest))

    def __rsub__(self, start: object) -> Path:
        # NOTE: For a tuple at the start of a path, as `(0, 0) -- Point(1, 1)`
        return Path(_target(start)) - self

    def __ror__(self, start: object) -> Path:
        return Path(_target(start)) | self


#: What a path can go to.
Target = Union[Coordinate, _Relative, tuple[float, float]]


def _coordinate(value: object) -> Coordinate:
    if isinstance(value, Coordinate):
        return value
    if isinstance(value, tuple) and len(value) == 2:
        return Point(*value)
    raise TypeError(f"expected a coordinate, such as Point(x, y), got {value!r}")


def _target(value: object) -> Coordinate | _Relative:
    return value if isinstance(value, _Relative) else _coordinate(value)


# ---------------------------------------------------------------------------
# Paths


@dataclass(frozen=True)
class _Move:
    target: Coordinate | _Relative


@dataclass(frozen=True)
class _Line:
    target: Coordinate | _Relative


@dataclass(frozen=True)
class _Corner:
    target: Coordinate | _Relative
    vertical_first: bool


@dataclass(frozen=True)
class _Curve:
    control1: Coordinate | _Relative
    control2: Coordinate | _Relative
    target: Coordinate | _Relative


@dataclass(frozen=True)
class _Bend:
    target: Coordinate | _Relative
    angle: float


@dataclass(frozen=True)
class _Close:
    pass


@dataclass(frozen=True)
class _Circle:
    radius: float


@dataclass(frozen=True)
class _Arc:
    start: float
    end: float
    radius: float


@dataclass(frozen=True)
class _Rectangle:
    corner: Coordinate | _Relative


@dataclass(frozen=True)
class _Grid:
    corner: Coordinate | _Relative
    step: float


_Op = Union[_Move, _Line, _Corner, _Curve, _Bend, _Close, _Circle, _Arc, _Rectangle, _Grid]


def _line_or_close(target: Coordinate | _Relative | _Cycle) -> _Line | _Close:
    return _Close() if isinstance(target, _Cycle) else _Line(target)


class Path:
    """A TikZ path: where it starts, then lines, curves and shapes.

    Paths are immutable: each operator and method returns a new path.
    """

    def __init__(self, start: Target) -> None:
        self._ops: tuple[_Op, ...] = (_Move(_target(start)),)

    @classmethod
    def _of(cls, ops: tuple[_Op, ...]) -> Path:
        path = cls.__new__(cls)
        path._ops = ops
        return path

    def _then(self, *ops: _Op) -> Path:
        return Path._of((*self._ops, *ops))

    def __sub__(self, other: _LineTo) -> Path:
        if not isinstance(other, _LineTo):
            return NotImplemented
        return self._then(_line_or_close(other.target), *other.rest)

    def __add__(self, other: object) -> NoReturn:
        raise TypeError(
            "a path and a coordinate cannot be added; "
            "put the sum in parentheses, as a -- (b + Point(1, 0))"
        )

    def __or__(self, other: _LineTo) -> Path:
        """`a | -b`, TikZ's `|-`: vertically, then horizontally to `b`."""
        if not isinstance(other, _LineTo):
            return NotImplemented
        if isinstance(other.target, _Cycle):
            raise TypeError("'| -cycle' is not a path; use '-- cycle'")
        return self._then(_Corner(other.target, vertical_first=True), *other.rest)

    def line_to(self, target: Target) -> Path:
        """A line to `target`, as `--`."""
        return self._then(_Line(_target(target)))

    def horizontal_then_vertical(self, target: Target) -> Path:
        """Horizontally, then vertically to `target`, as TikZ's `-|`."""
        return self._then(_Corner(_target(target), vertical_first=False))

    def vertical_then_horizontal(self, target: Target) -> Path:
        """Vertically, then horizontally to `target`, as TikZ's `|-`."""
        return self._then(_Corner(_target(target), vertical_first=True))

    def curve_to(self, target: Target, *, controls: Target | tuple[Target, Target]) -> Path:
        """A Bézier curve to `target`, as TikZ's `.. controls a and b ..`.

        `controls` is one control point, used twice, or two. As in TikZ, a
        relative first control is from the start, and a relative second one
        from `target`.
        """
        if isinstance(controls, tuple) and len(controls) == 2 and not _is_number_pair(controls):
            first, second = controls
        else:
            first = second = controls  # type: ignore[assignment]
        return self._then(_Curve(_target(first), _target(second), _target(target)))

    def to(self, target: Target, *, bend: float = 0.0) -> Path:
        """A line to `target`, or with `bend`, a curve leaving `bend` degrees
        to the left of the straight line, as TikZ's `to[bend left=bend]`;
        negative bends go right."""
        return self._then(_Bend(_target(target), bend))

    def close(self) -> Path:
        """Close the path, as `-- cycle`."""
        return self._then(_Close())

    def circle(self, radius: float) -> Path:
        """A circle around the last point, as TikZ's `circle (radius)`."""
        return self._then(_Circle(radius))

    def arc(self, *, start: float, end: float, radius: float) -> Path:
        """An arc from the last point, from `start` to `end` degrees of a circle
        of `radius`, as TikZ's `arc (start:end:radius)`."""
        return self._then(_Arc(start, end, radius))

    def rectangle_to(self, corner: Target) -> Path:
        """A rectangle from the last point to the opposite `corner`, as TikZ's
        `rectangle`."""
        return self._then(_Rectangle(_target(corner)))

    def grid_to(self, corner: Target, *, step: float = 1.0) -> Path:
        """Grid lines every `step` from the last point to the opposite
        `corner`, as TikZ's `grid`."""
        if not step > 0:
            raise ValueError(f"step must be positive, got {step}")
        return self._then(_Grid(_target(corner), step))

    def __repr__(self) -> str:
        return f"<Path with {len(self._ops)} parts>"


def _is_number_pair(value: object) -> bool:
    return isinstance(value, tuple) and all(isinstance(v, (int, float)) for v in value)


def _node_of(target: Coordinate | _Relative) -> Node | None:
    return target._node() if isinstance(target, Coordinate) else None


class _Builder:
    """Turns a path into segments on the canvas."""

    def __init__(self, canvas: Canvas) -> None:
        self.canvas = canvas
        self.transform = canvas._transform
        self.segments: list[tuple[_Kind, list[float]]] = []
        # NOTE: `last` is where the path is, `base` what relative coordinates
        # are from, and `pen` where the segments end, which differs after
        # shapes such as circles; `node` is set while the path is at one
        self.last: _Point = (0.0, 0.0)
        self.base: _Point = (0.0, 0.0)
        self.pen: _Point | None = None
        self.node: Node | None = None
        self.start: _Point | None = None

    def point(self, target: Coordinate | _Relative, *, origin: _Point | None = None) -> _Point:
        if isinstance(target, _Relative):
            dx, dy = self.transform.linear(*target.offset._vector())
            ox, oy = self.base if origin is None else origin
            return (ox + dx, oy + dy)
        return target._resolve(self.transform)

    def go(self, target: Coordinate | _Relative, point: _Point) -> None:
        """Make `point` the last point."""
        self.last = point
        if not (isinstance(target, _Relative) and not target.move):
            self.base = point
        self.node = _node_of(target)

    def emit(self, kind: _Kind, *points: _Point) -> None:
        self.segments.append((kind, [v for p in points for v in p]))
        if points:
            self.pen = points[-1]

    def begin(self, toward: _Point) -> None:
        """Start the next segment at the last point, or the border of the
        node there, toward `toward`, moving the pen there if needed."""
        self.move_pen(self.node._border_toward(toward) if self.node else self.last)

    def move_pen(self, start: _Point) -> None:
        if self.pen != start:
            self.emit("M", start)
            self.start = start

    def end(self, target: Coordinate | _Relative, point: _Point, toward: _Point) -> _Point:
        """Where a segment to `target` ends: `point`, or the border of the
        node there, toward `toward`."""
        node = _node_of(target)
        return node._border_toward(toward) if node else point

    def add(self, op: _Op) -> None:
        if isinstance(op, _Move):
            self.go(op.target, self.point(op.target))
            self.start = None
        elif isinstance(op, _Line):
            p = self.point(op.target)
            self.begin(p)
            self.emit("L", self.end(op.target, p, self.last))
            self.go(op.target, p)
        elif isinstance(op, _Corner):
            p = self.point(op.target)
            corner = (self.last[0], p[1]) if op.vertical_first else (p[0], self.last[1])
            self.begin(corner)
            self.emit("L", corner)
            self.emit("L", self.end(op.target, p, corner))
            self.go(op.target, p)
        elif isinstance(op, _Curve):
            p = self.point(op.target)
            c1 = self.point(op.control1, origin=self.last)
            c2 = self.point(op.control2, origin=p)
            self.begin(c1)
            self.emit("C", c1, c2, self.end(op.target, p, c2))
            self.go(op.target, p)
        elif isinstance(op, _Bend):
            self.bend(op)
        elif isinstance(op, _Close):
            if self.start is not None:
                self.emit("Z")
                self.pen = self.start
                self.last = self.base = self.start
                self.node = None
        elif isinstance(op, _Circle):
            self.circle(op.radius)
        elif isinstance(op, _Arc):
            self.arc(op)
        elif isinstance(op, _Rectangle):
            self.rectangle(op)
        elif isinstance(op, _Grid):
            self.grid(op)

    def bend(self, op: _Bend) -> None:
        p = self.point(op.target)
        node = _node_of(op.target)
        (x0, y0), (x1, y1) = self.last, p
        distance = math.hypot(x1 - x0, y1 - y0)
        if op.angle == 0 or distance == 0:
            self.begin(p)
            self.emit("L", self.end(op.target, p, self.last))
            self.go(op.target, p)
            return
        direction = math.degrees(math.atan2(y1 - y0, x1 - x0))
        out_angle, in_angle = direction + op.angle, direction + 180 - op.angle
        start = self.node._border_at(out_angle) if self.node else self.last
        end = node._border_at(in_angle) if node else p
        reach = _BEND_CONTROL * math.hypot(end[0] - start[0], end[1] - start[1])
        out_rad, in_rad = math.radians(out_angle), math.radians(in_angle)
        c1 = (start[0] + reach * math.cos(out_rad), start[1] + reach * math.sin(out_rad))
        c2 = (end[0] + reach * math.cos(in_rad), end[1] + reach * math.sin(in_rad))
        self.move_pen(start)
        self.emit("C", c1, c2, end)
        self.go(op.target, p)

    def circle(self, radius: float) -> None:
        center = self.last
        t = self.transform

        def at(x: float, y: float) -> _Point:
            dx, dy = t.linear(x * radius, y * radius)
            return (center[0] + dx, center[1] + dy)

        k = _KAPPA
        self.emit("M", at(1, 0))
        for (ax, ay), (bx, by), (px, py) in [
            ((1, k), (k, 1), (0, 1)),
            ((-k, 1), (-1, k), (-1, 0)),
            ((-1, -k), (-k, -1), (0, -1)),
            ((k, -1), (1, -k), (1, 0)),
        ]:
            self.emit("C", at(ax, ay), at(bx, by), at(px, py))
        self.emit("Z")
        # NOTE: As in TikZ, the path stays at the center
        self.pen = at(1, 0)

    def arc(self, op: _Arc) -> None:
        t = self.transform
        rad = math.radians(op.start)
        ox, oy = t.linear(op.radius * math.cos(rad), op.radius * math.sin(rad))
        center = (self.last[0] - ox, self.last[1] - oy)

        def at(degrees: float, scale: float = 1.0) -> _Point:
            r = math.radians(degrees)
            dx, dy = t.linear(op.radius * scale * math.cos(r), op.radius * scale * math.sin(r))
            return (center[0] + dx, center[1] + dy)

        def tangent(degrees: float, length: float) -> _Point:
            r = math.radians(degrees)
            return t.linear(-op.radius * length * math.sin(r), op.radius * length * math.cos(r))

        self.begin(at(op.start))
        sweep = op.end - op.start
        n = max(1, math.ceil(abs(sweep) / 90))
        step = sweep / n
        k = 4 / 3 * math.tan(math.radians(step) / 4)
        for i in range(n):
            a0, a1 = op.start + i * step, op.start + (i + 1) * step
            p0, p1 = at(a0), at(a1)
            t0, t1 = tangent(a0, k), tangent(a1, k)
            self.emit("C", (p0[0] + t0[0], p0[1] + t0[1]), (p1[0] - t1[0], p1[1] - t1[1]), p1)
        self.last = self.base = at(op.end)
        self.node = None

    def rectangle(self, op: _Rectangle) -> None:
        corner = self.point(op.corner)
        # NOTE: The sides follow the axes of the scope, so that a rotated
        # scope rotates the rectangle
        u0, v0 = self.transform.inverse(*self.last)
        u1, v1 = self.transform.inverse(*corner)
        t = self.transform
        self.emit("M", self.last)
        self.start = self.last
        self.emit("L", t.apply(u1, v0))
        self.emit("L", corner)
        self.emit("L", t.apply(u0, v1))
        self.emit("Z")
        self.pen = self.start
        self.go(op.corner, corner)

    def grid(self, op: _Grid) -> None:
        corner = self.point(op.corner)
        t = self.transform
        (u0, v0), (u1, v1) = t.inverse(*self.last), t.inverse(*corner)
        (u0, u1), (v0, v1) = sorted((u0, u1)), sorted((v0, v1))
        eps = 1e-9 * op.step

        def multiples(lo: float, hi: float) -> Iterator[float]:
            i = math.ceil(lo / op.step - eps)
            while i * op.step <= hi + eps:
                yield i * op.step
                i += 1

        for u in multiples(u0, u1):
            self.emit("M", t.apply(u, v0))
            self.emit("L", t.apply(u, v1))
        for v in multiples(v0, v1):
            self.emit("M", t.apply(u0, v))
            self.emit("L", t.apply(u1, v))
        self.go(op.corner, corner)


# ---------------------------------------------------------------------------
# Nodes


class Node(Coordinate):
    """A node on a canvas, returned by `Canvas.node`.

    As a coordinate it is its center, but paths to and from it stop at its
    border, as in TikZ. Its anchors are attributes, as `a.north_east`.
    """

    def __init__(self, drawing: Drawing, index: int, text: str) -> None:
        self._drawing = drawing
        self._index = index
        self.text = text

    def _resolve(self, transform: _Affine) -> _Point:
        return self._drawing.node_anchor(self._index, "center")

    def _node(self) -> Node:
        return self

    def _anchor(self, name: str) -> Anchor:
        return Anchor(*self._drawing.node_anchor(self._index, name))

    def anchor(self, name: AnchorName) -> Anchor:
        """The anchor named as in TikZ, such as `"north east"`."""
        return self._anchor(name)

    def angle(self, degrees: float) -> Anchor:
        """The point of the border at `degrees` from the center,
        counterclockwise from east, as TikZ's `(a.30)`."""
        return Anchor(*self._border_at(degrees))

    def _border_at(self, degrees: float) -> _Point:
        return self._drawing.node_border_at(self._index, degrees)

    def _border_toward(self, point: _Point) -> _Point:
        return self._drawing.node_border_toward(self._index, point)

    @property
    def center(self) -> Anchor:
        return self._anchor("center")

    @property
    def north(self) -> Anchor:
        return self._anchor("north")

    @property
    def south(self) -> Anchor:
        return self._anchor("south")

    @property
    def east(self) -> Anchor:
        return self._anchor("east")

    @property
    def west(self) -> Anchor:
        return self._anchor("west")

    @property
    def north_east(self) -> Anchor:
        return self._anchor("north east")

    @property
    def north_west(self) -> Anchor:
        return self._anchor("north west")

    @property
    def south_east(self) -> Anchor:
        return self._anchor("south east")

    @property
    def south_west(self) -> Anchor:
        return self._anchor("south west")

    def __repr__(self) -> str:
        return f"<Node {self.text!r}>"


# ---------------------------------------------------------------------------
# Styles


@dataclass(frozen=True)
class Style:
    """Options to reuse, as TikZ's `\\tikzset{name/.style={...}}`: pass it as
    `style=` to drawing methods and scopes. Options given there override it.

    As in TikZ, `fill` fills drawn paths and nodes, except in a scope, where
    it is only the color of `Canvas.fill`.
    """

    color: ColorLike | None = None
    fill: ColorLike | None = None
    linewidth: LineWidth | None = None
    linestyle: str | None = None
    arrows: str | None = None
    fontsize: float | None = None

    def __or__(self, other: Style) -> Style:
        """Both styles, with `other` winning where both set an option."""
        return replace(
            self,
            **{f.name: v for f in fields(other) if (v := getattr(other, f.name)) is not None},
        )


#: TikZ's defaults: thin black lines, 10-point text.
_DEFAULT = Style(color="black", linewidth="thin", linestyle="solid", arrows="-", fontsize=10)


# ---------------------------------------------------------------------------
# Canvas


class Canvas:
    """A TikZ picture: paths and nodes, in centimeters.

    Saved, it is as large as what is drawn, with `padding` points around it.
    """

    def __init__(self, *, padding: float = 2.0, dpi: float = 100.0) -> None:
        self.padding = padding
        self.dpi = dpi
        self._drawing = Drawing()
        self._transform = _Affine()
        self._style = _DEFAULT

    def _options(self, style: Style | None, **options: object) -> Style:
        """The scope's options, then `style`, then those given."""
        given = (style or Style()) | Style(**options)  # type: ignore[arg-type]
        merged = self._style | given
        # NOTE: A scope's fill is only a color for `fill`; paths and nodes are
        # filled only when they are given one
        return replace(merged, fill=given.fill)

    def draw(
        self,
        path: Path | Coordinate,
        *,
        style: Style | None = None,
        color: ColorLike | None = None,
        fill: ColorLike | None = None,
        linewidth: LineWidth | None = None,
        linestyle: str | None = None,
        arrows: str | None = None,
    ) -> None:
        """Draw a path, as TikZ's `\\draw`. With `fill`, also fill it, as
        `\\filldraw`. `arrows` is TikZ's arrow specification, as `"->"`,
        `"<->"` or `"-stealth"`."""
        o = self._options(
            style, color=color, fill=fill, linewidth=linewidth, linestyle=linestyle, arrows=arrows
        )
        self._path(path, o, stroke=True)

    def fill(
        self,
        path: Path | Coordinate,
        *,
        style: Style | None = None,
        color: ColorLike | None = None,
    ) -> None:
        """Fill a path, as TikZ's `\\fill`, in `color`, without its outline."""
        given = (style or Style()) | Style(fill=color)
        fill = given.fill or self._style.fill or (self._style | given).color
        self._path(path, replace(self._style, fill=fill), stroke=False)

    def _path(self, path: Path | Coordinate, o: Style, *, stroke: bool) -> None:
        path = path if isinstance(path, Path) else Path(path)
        builder = _Builder(self)
        for op in path._ops:
            builder.add(op)
        assert o.linewidth is not None and o.linestyle is not None
        assert o.arrows is not None
        self._drawing.path(
            builder.segments,
            color=o.color if stroke else None,
            linewidth=_linewidth(o.linewidth),
            linestyle=o.linestyle,
            fill=o.fill,
            arrows=o.arrows if stroke else "-",
        )

    def node(
        self,
        text: str,
        *,
        at: Target = (0.0, 0.0),
        anchor: AnchorName = "center",
        style: Style | None = None,
        color: ColorLike | None = None,
        draw: bool = False,
        fill: ColorLike | None = None,
        shape: Literal["rectangle", "circle"] = "rectangle",
        linewidth: LineWidth | None = None,
        linestyle: str | None = None,
        fontsize: float | None = None,
        padding: float | None = None,
        minimum_size: float = 0.0,
    ) -> Node:
        """Put text at `at`, as TikZ's `\\node`, and return the node.

        The node's `anchor` is put at `at`: `"south"` puts it above, as
        TikZ's `above`. `color` is of the text and border; `draw` draws the
        border, and `fill` fills the shape. `padding` and `minimum_size`
        are in points.
        """
        o = self._options(
            style, color=color, fill=fill, linewidth=linewidth, linestyle=linestyle, fontsize=fontsize
        )
        assert o.color is not None and o.fontsize is not None
        assert o.linewidth is not None and o.linestyle is not None
        point = _Builder(self).point(_target(at))
        index = self._drawing.node(
            text,
            point,
            anchor=anchor,
            fontsize=o.fontsize,
            color=o.color,
            shape=shape,
            padding=padding,
            minimum_size=minimum_size,
            draw=o.color if draw else None,
            linewidth=_linewidth(o.linewidth),
            linestyle=o.linestyle,
            fill=o.fill,
        )
        return Node(self._drawing, index, text)

    def add_figure(
        self,
        figure: Figure,
        *,
        at: Target = (0.0, 0.0),
        anchor: AnchorName = "center",
    ) -> None:
        """Put `figure`, as it is now, with its `anchor` at `at`, as pgfplots'
        `axis` in a TikZ picture.

        It keeps its size, in inches, unless a scope scales it. A scope moves,
        turns, scales and slants it with everything in it, text included; 3D
        axes in it are drawn still, at the start of their turn.
        """
        point = _Builder(self).point(_target(at))
        t = self._transform
        self._drawing.add_figure(
            figure,
            point,
            anchor=anchor,
            x_vector=(t.a, t.b),
            y_vector=(t.c, t.d),
        )

    @contextmanager
    def scope(
        self,
        *,
        shift: tuple[float, float] = (0.0, 0.0),
        rotate: float = 0.0,
        scale: float | tuple[float, float] = 1.0,
        x_vector: tuple[float, float] = (1.0, 0.0),
        y_vector: tuple[float, float] = (0.0, 1.0),
        style: Style | None = None,
        color: ColorLike | None = None,
        fill: ColorLike | None = None,
        linewidth: LineWidth | None = None,
        linestyle: str | None = None,
        arrows: str | None = None,
        fontsize: float | None = None,
    ) -> Iterator[None]:
        """Within the `with` block, move coordinates and set default options,
        as TikZ's `scope`.

        A point `(x, y)` goes to `x * x_vector + y * y_vector`, as TikZ's
        `x={(1,-0.3)}, y={(0,1)}`, which slants what is drawn; then it is
        scaled, rotated by `rotate` degrees, and shifted by `shift`
        centimeters. Node sizes, line widths and anchors of earlier nodes are
        not changed, but figures added with `add_figure` are.
        """
        if x_vector[0] * y_vector[1] - x_vector[1] * y_vector[0] == 0:
            raise ValueError(
                f"x_vector {x_vector} and y_vector {y_vector} are parallel, so they flatten the plane"
            )
        sx, sy = scale if isinstance(scale, tuple) else (scale, scale)
        cos, sin = math.cos(math.radians(rotate)), math.sin(math.radians(rotate))
        local = _Affine(
            a=cos * sx, b=sin * sx, c=-sin * sy, d=cos * sy, e=shift[0], f=shift[1]
        ).then(_Affine(a=x_vector[0], b=x_vector[1], c=y_vector[0], d=y_vector[1]))
        saved = (self._transform, self._style)
        self._transform = self._transform.then(local)
        self._style = self._style | (style or Style()) | Style(
            color=color,
            fill=fill,
            linewidth=linewidth,
            linestyle=linestyle,
            arrows=arrows,
            fontsize=fontsize,
        )
        try:
            yield
        finally:
            self._transform, self._style = saved

    def figure(self) -> Figure:
        """The picture as a figure, sized to fit it."""
        return self._drawing.figure(padding=self.padding, dpi=self.dpi)

    def save(
        self,
        file: str | os.PathLike[str] | _SupportsWrite,
        *,
        format: ImageFormatName | None = None,
    ) -> None:
        """Save the picture; see `Figure.save`."""
        self.figure().save(file, format=format)

    def to_svg(self) -> str:
        """The picture as an SVG document."""
        return self.figure().to_svg()

    def _repr_mimebundle_(
        self, include: Container[str] | None = None, exclude: Container[str] | None = None
    ) -> dict[str, str | bytes]:
        return self.figure()._repr_mimebundle_(include, exclude)

    def __repr__(self) -> str:
        return "<Canvas>"
