//! Drawings in the style of TikZ, built with the Rust API: the same state
//! machine and unit circle as `examples/tikz.py`.
//!
//! Rust has no TikZ-like syntax: a picture is a `Drawing` of `DrawPath`s and
//! `Node`s, placed in centimeters. The few helpers below stand for the TikZ
//! path operations they are named after; comments give the TikZ each part
//! stands for. Run with `cargo run --example tikz`.

use sakz::artists::drawing::{Anchor, Arrows, DrawPath, Drawing, Node, NodeShape, Point, Stroke};
use sakz::prelude::*;

/// TikZ's `semithick` and `very thick`, in points.
const SEMITHICK: f64 = 0.6;
const VERY_THICK: f64 = 1.2;

/// How far the control points of `to[bend left]` reach, as a fraction of the
/// distance between the ends, as TikZ.
const BEND_CONTROL: f64 = 0.3915;

fn main() -> sakz::Result<()> {
    let mut drawing = Drawing::centimeters();
    automaton(&mut drawing)?;
    unit_circle(&mut drawing)?;

    // NOTE: The figure is sized to the drawing, with 6 points around it
    let mut fig = Figure::from_drawing(drawing, 6.0);
    std::fs::create_dir_all("examples/output")?;
    fig.save("examples/output/tikz.svg")?;
    // NOTE: A small picture; twice the pixels keep it sharp when shown large
    fig.set_dpi(200.0);
    fig.save("examples/output/tikz.png")?;
    Ok(())
}

/// A state machine that accepts words ending in "ab".
fn automaton(drawing: &mut Drawing) -> sakz::Result<()> {
    let unit = drawing.points_per_unit();
    // \tikzset{state/.style={circle, draw, fill=blue!10, semithick}}
    let semithick = Stroke {
        width: SEMITHICK,
        ..Stroke::default()
    };
    let fill = Color::parse("blue!10")?;
    // \tikzset{edge/.style={-stealth, semithick}}
    let edge: Arrows = "-stealth".parse()?;

    // \node[state] (q0) at (0,0) {$q_0$}; ...
    let states: Vec<Node> = ["$q_0$", "$q_1$", "$q_2$"]
        .into_iter()
        .enumerate()
        .map(|(i, name)| {
            let mut node = Node::new(name, (2.5 * i as f64, 0.0));
            node.shape(NodeShape::Circle)
                .minimum_size(28.0)
                .draw(semithick)
                .fill(fill);
            node
        })
        .collect();
    for node in &states {
        drawing.add_node(node.clone());
    }
    let [q0, q1, q2] = [&states[0], &states[1], &states[2]];

    // \node[state, double] ... : a second circle around the accepting state
    let mut ring = circle(q2.center(unit), 0.6);
    ring.stroke(semithick);
    drawing.add_path(ring);

    // \draw[edge] ($(q0.west)+(-0.8,0)$) node[left] {start} -- (q0);
    let start = shift(q0.anchor_point(Anchor::West, unit), (-0.8, 0.0));
    let mut label = Node::new("start", start);
    label.anchor(Anchor::East);
    drawing.add_node(label);
    let mut path = DrawPath::new();
    path.move_to(start)
        .line_to(q0.border_toward(start, unit))
        .stroke(semithick)
        .arrows(edge);
    drawing.add_path(path);

    // \draw[edge] (q0) to[bend left=30] node[midway, above] {a} (q1); ...
    for (a, b, text, angle) in [
        (q0, q1, "a", 30.0),
        (q1, q2, "b", 30.0),
        (q2, q1, "a", 30.0),
        (q2, q0, "b", 60.0),
    ] {
        let curve = bend(a, b, angle, unit);
        let mut path = DrawPath::new();
        path.move_to(curve[0])
            .curve_to(curve[1], curve[2], curve[3])
            .stroke(semithick)
            .arrows(edge);
        drawing.add_path(path);
        // NOTE: Bent left, a curve rightward passes above the states, and
        // one leftward below them
        let mut label = Node::new(text, middle(curve));
        label.anchor(if b.center(unit).0 > a.center(unit).0 {
            Anchor::South
        } else {
            Anchor::North
        });
        drawing.add_node(label);
    }

    // \draw[edge] (q0) to[loop below] node {b} (q0); ...
    for (state, text, direction) in [(q0, "b", -90.0), (q1, "a", 90.0)] {
        let (out, back) = (direction + 25.0, direction - 25.0);
        let (from, to) = (state.border_at(out, unit), state.border_at(back, unit));
        let mut path = DrawPath::new();
        path.move_to(from)
            .curve_to(
                shift(from, polar(out, 0.9)),
                shift(to, polar(back, 0.9)),
                to,
            )
            .stroke(semithick)
            .arrows(edge);
        drawing.add_path(path);
        let mut label = Node::new(
            text,
            shift(state.border_at(direction, unit), polar(direction, 0.7)),
        );
        label.anchor(if direction > 0.0 {
            Anchor::South
        } else {
            Anchor::North
        });
        drawing.add_node(label);
    }
    Ok(())
}

/// sin and cos of an angle on the unit circle.
fn unit_circle(drawing: &mut Drawing) -> sakz::Result<()> {
    let theta: f64 = 60.0;
    // \begin{scope}[shift={(10,0)}, scale=2]: Rust has no scopes, so this
    // places each point, and lengths are scaled by hand
    let scale = 2.0;
    let at = |(x, y): Point| (10.0 + scale * x, scale * y);
    let stroke = |color: &str, width: f64| -> sakz::Result<Stroke> {
        Ok(Stroke {
            color: Color::parse(color)?,
            width,
            ..Stroke::default()
        })
    };

    // \draw[very thin, gray!40] (-1.2,-1.2) grid[step=0.5] (1.2,1.2);
    let mut grid = DrawPath::new();
    for i in -2..=2 {
        let v = 0.5 * i as f64;
        grid.move_to(at((v, -1.2))).line_to(at((v, 1.2)));
        grid.move_to(at((-1.2, v))).line_to(at((1.2, v)));
    }
    grid.stroke(stroke("gray!40", 0.2)?);
    drawing.add_path(grid);

    // \draw[->] (-1.4,0) -- (1.4,0) node[right] {$x$}; ...
    for (from, to, text, anchor) in [
        ((-1.4, 0.0), (1.4, 0.0), "$x$", Anchor::West),
        ((0.0, -1.4), (0.0, 1.4), "$y$", Anchor::South),
    ] {
        let mut axis = DrawPath::new();
        axis.move_to(at(from))
            .line_to(at(to))
            .stroke(Stroke::default())
            .arrows("->".parse()?);
        drawing.add_path(axis);
        let mut label = Node::new(text, at(to));
        label.anchor(anchor);
        drawing.add_node(label);
    }
    let mut unit_circle = circle(at((0.0, 0.0)), scale);
    unit_circle.stroke(stroke("black", 0.8)?);
    drawing.add_path(unit_circle);

    // \filldraw[fill=green!20, draw=green!50!black]
    //     (0,0) -- (3mm,0) arc (0:60:3mm) -- cycle;
    let mut wedge = DrawPath::new();
    wedge.move_to(at((0.0, 0.0))).line_to(at((0.3, 0.0)));
    arc(&mut wedge, at((0.0, 0.0)), 0.3 * scale, 0.0, theta);
    wedge
        .close()
        .fill(Color::parse("green!20")?)
        .stroke(stroke("green!50!black", 0.4)?);
    drawing.add_path(wedge);
    let mut label = Node::new(r"$\theta$", at(polar(theta / 2.0, 0.45)));
    label.fontsize(9.0);
    drawing.add_node(label);

    // \draw[red, very thick] (60:1) -- (60:1 |- 0,0); ...
    let point = polar(theta, 1.0);
    let foot = (theta.to_radians().cos(), 0.0);
    for (from, to, color, width) in [
        (point, foot, "red", VERY_THICK),
        ((0.0, 0.0), foot, "blue", VERY_THICK),
        ((0.0, 0.0), point, "black", SEMITHICK),
    ] {
        let mut line = DrawPath::new();
        line.move_to(at(from))
            .line_to(at(to))
            .stroke(stroke(color, width)?);
        drawing.add_path(line);
    }
    // NOTE: sin is low along its line, where the circle leaves room beside it
    for (text, place, anchor, color) in [
        (
            r"$\sin\theta$",
            shift(lerp(point, foot, 0.7), (0.03, 0.0)),
            Anchor::West,
            "red",
        ),
        (
            r"$\cos\theta$",
            shift(midpoint((0.0, 0.0), foot), (0.0, -0.05)),
            Anchor::North,
            "blue",
        ),
    ] {
        let mut label = Node::new(text, at(place));
        label
            .anchor(anchor)
            .color(Color::parse(color)?)
            .fontsize(9.0);
        drawing.add_node(label);
    }
    let mut dot = circle(at(point), 0.04 * scale);
    dot.fill(Color::BLACK);
    drawing.add_path(dot);

    // \node[below left] at (-1,0) {-1}; ...: outside the circle, which
    // crosses the axes there
    for v in [-1.0, 1.0] {
        let (x_anchor, y_anchor) = if v < 0.0 {
            (Anchor::NorthEast, Anchor::NorthEast)
        } else {
            (Anchor::NorthWest, Anchor::SouthEast)
        };
        for (place, anchor) in [((v, 0.0), x_anchor), ((0.0, v), y_anchor)] {
            let mut label = Node::new(format!("{v}"), at(place));
            label.anchor(anchor).fontsize(8.0);
            drawing.add_node(label);
        }
    }
    Ok(())
}

/// `p` moved by `delta`, as TikZ's `($(p)+(delta)$)`.
fn shift(p: Point, delta: Point) -> Point {
    (p.0 + delta.0, p.1 + delta.1)
}

/// The point halfway between `a` and `b`, as TikZ's `($(a)!0.5!(b)$)`.
fn midpoint(a: Point, b: Point) -> Point {
    lerp(a, b, 0.5)
}

/// The point `t` of the way from `a` to `b`, as TikZ's `($(a)!t!(b)$)`.
fn lerp(a: Point, b: Point, t: f64) -> Point {
    (a.0 + t * (b.0 - a.0), a.1 + t * (b.1 - a.1))
}

/// The middle of a Bézier curve through `[start, control, control, end]`:
/// where TikZ puts a node `midway` along it.
fn middle([p0, p1, p2, p3]: [Point; 4]) -> Point {
    (
        (p0.0 + 3.0 * (p1.0 + p2.0) + p3.0) / 8.0,
        (p0.1 + 3.0 * (p1.1 + p2.1) + p3.1) / 8.0,
    )
}

/// The point at `degrees` and `radius` from the origin, as TikZ's
/// `(degrees:radius)`.
fn polar(degrees: f64, radius: f64) -> Point {
    let (sin, cos) = degrees.to_radians().sin_cos();
    (radius * cos, radius * sin)
}

/// A circle, as TikZ's `(center) circle (radius)`: four Bézier curves.
fn circle(center: Point, radius: f64) -> DrawPath {
    let mut path = DrawPath::new();
    path.move_to(shift(center, (radius, 0.0)));
    arc(&mut path, center, radius, 0.0, 360.0);
    path.close();
    path
}

/// Continue `path` with an arc around `center` from `start` to `end`
/// degrees, as TikZ's `arc (start:end:radius)`. The path must be at the
/// start of the arc.
fn arc(path: &mut DrawPath, center: Point, radius: f64, start: f64, end: f64) {
    // NOTE: A Bézier curve follows a circle closely up to a quarter turn
    let sweep = end - start;
    let n = (sweep.abs() / 90.0).ceil().max(1.0);
    let step = sweep / n;
    let k = 4.0 / 3.0 * (step.to_radians() / 4.0).tan();
    for i in 0..n as usize {
        let (a0, a1) = (start + i as f64 * step, start + (i + 1) as f64 * step);
        let (p0, p1) = (
            shift(center, polar(a0, radius)),
            shift(center, polar(a1, radius)),
        );
        // NOTE: The tangent at an angle is the radius turned a quarter
        let (t0, t1) = (polar(a0 + 90.0, k * radius), polar(a1 + 90.0, k * radius));
        path.curve_to(shift(p0, t0), shift(p1, (-t1.0, -t1.1)), p1);
    }
}

/// A Bézier curve from node `a` to node `b`, as its start, controls and end,
/// leaving `angle` degrees to the left of the straight line, as TikZ's
/// `(a) to[bend left=angle] (b)`. It starts and ends on the borders of the
/// nodes.
fn bend(a: &Node, b: &Node, angle: f64, unit: f64) -> [Point; 4] {
    let (from, to) = (a.center(unit), b.center(unit));
    let direction = (to.1 - from.1).atan2(to.0 - from.0).to_degrees();
    let (out, into) = (direction + angle, direction + 180.0 - angle);
    let (start, end) = (a.border_at(out, unit), b.border_at(into, unit));
    let reach = BEND_CONTROL * (end.0 - start.0).hypot(end.1 - start.1);
    [
        start,
        shift(start, polar(out, reach)),
        shift(end, polar(into, reach)),
        end,
    ]
}
