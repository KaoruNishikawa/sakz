//! Plots in a TikZ-style drawing, built with the Rust API: the same square
//! wave and Fourier series as `examples/tikz_figure.py`, each plot tilted
//! onto a plane seen at an angle.
//!
//! A `FigureInset` puts a figure in a `Drawing`, and its basis tilts it, as
//! a TikZ scope with `x={(1,-0.2)}` would. Run with
//! `cargo run --example tikz_figure`.

use std::f64::consts::PI;

use sakz::artists::drawing::{Anchor, DrawPath, Drawing, FigureInset, Node, Point, Stroke};
use sakz::prelude::*;
use sakz::SubplotLayout;

/// The size of each plot, in inches.
const WIDTH: f64 = 3.3;
const HEIGHT: f64 = 1.5;
/// Where the axes are in each plot, as fractions of its size: with room
/// inside the plot for the tick labels and axis labels of the front one.
const LEFT: f64 = 0.17;
const RIGHT: f64 = 0.97;
const BOTTOM: f64 = 0.3;
const TOP: f64 = 0.95;
const TIME: (f64, f64) = (0.0, 4.0 * PI);
const AMPLITUDE: (f64, f64) = (-1.5, 1.5);
/// The harmonics of the square wave shown, with its first terms.
const HARMONICS: [usize; 4] = [1, 3, 5, 7];
/// Where a unit along the time axis of a plane goes: right, and a little down.
const TIME_VECTOR: Point = (1.0, -0.2);
/// How far successive planes are apart, in centimeters.
const DEPTH: Point = (1.1, 0.8);
const COLORS: [&str; 4] = ["C0", "C1", "C2", "C3"];
/// The background of the front plot and of the spectrum: white, but
/// translucent, so that what is behind shows through it, faded.
const BACKGROUND: Color = Color::rgba(1.0, 1.0, 1.0, 0.75);
/// TikZ's `very thin` and `very thick`, in points.
const VERY_THIN: f64 = 0.2;
const VERY_THICK: f64 = 1.2;

fn main() -> sakz::Result<()> {
    let ts: Vec<f64> = (0..=400).map(|i| TIME.1 * i as f64 / 400.0).collect();
    let mut drawing = Drawing::centimeters();
    let back = HARMONICS.len() as f64 + 0.8;
    // NOTE: A little beyond the end of the planes, clear of their lines
    let end = TIME.1 * 1.06;

    // From the back, so that nearer lines are drawn over farther ones
    for (depth, (n, color)) in HARMONICS.into_iter().zip(COLORS).enumerate().rev() {
        let figure = plot(&ts, harmonic(&ts, n), Color::parse(color)?, false);
        plane(&mut drawing, depth as f64 + 1.0, figure)?;
    }

    // The spectrum, on a plane along the right of the others, with the
    // frequency axis from the front back
    let last = HARMONICS.len() as f64 + 0.5;
    let [a, b, c, d] = [
        (0.0, AMPLITUDE.0),
        (last, AMPLITUDE.0),
        (last, AMPLITUDE.1),
        (0.0, AMPLITUDE.1),
    ]
    .map(|(depth, y)| on_plane(depth, end, y));
    let mut side = DrawPath::new();
    side.move_to(a)
        .line_to(b)
        .line_to(c)
        .line_to(d)
        .close()
        .stroke(Stroke {
            color: Color::parse("black!30")?,
            width: VERY_THIN,
            ..Stroke::default()
        })
        .fill(BACKGROUND);
    drawing.add_path(side);
    let mut axis = DrawPath::new();
    axis.move_to(on_plane(0.0, end, 0.0))
        .line_to(on_plane(back, end, 0.0))
        .stroke(Stroke::default())
        .arrows("->".parse()?);
    drawing.add_path(axis);
    let mut omega = Node::new(r"$\omega$", on_plane(back, end, 0.0));
    omega.anchor(Anchor::SouthWest);
    drawing.add_node(omega);

    for (depth, (n, color)) in HARMONICS.into_iter().zip(COLORS).enumerate() {
        let depth = depth as f64 + 1.0;
        let color = Color::parse(color)?;
        // The amplitude of each harmonic, at its frequency
        let mut bar = DrawPath::new();
        bar.move_to(on_plane(depth, end, 0.0))
            .line_to(on_plane(depth, end, 4.0 / (PI * n as f64)))
            .stroke(Stroke {
                color,
                width: VERY_THICK,
                ..Stroke::default()
            });
        drawing.add_path(bar);
        let text = if n > 1 {
            format!(r"${n}\omega_0$")
        } else {
            r"$\omega_0$".to_string()
        };
        let mut label = Node::new(text, on_plane(depth, end, 0.0));
        label.anchor(Anchor::NorthWest).fontsize(8.0);
        drawing.add_node(label);
    }

    let terms: Vec<Vec<f64>> = HARMONICS.iter().map(|&n| harmonic(&ts, n)).collect();
    let total: Vec<f64> = (0..ts.len())
        .map(|i| terms.iter().map(|term| term[i]).sum())
        .collect();
    let square: Vec<f64> = ts
        .iter()
        .map(|t| if t.sin() >= 0.0 { 1.0 } else { -1.0 })
        .collect();
    let mut front = plot(&ts, total, Color::BLACK, true);
    front.set_facecolor(BACKGROUND);
    front.axes_mut()[0]
        .line(ts.clone(), square)
        .color(Color::parse("black!40")?)
        .linestyle(Dash::Dashed)
        .linewidth(0.8);
    plane(&mut drawing, 0.0, front)?;

    // NOTE: As `Canvas(dpi=200)`, with its padding of 2 points
    let mut fig = Figure::from_drawing(drawing, 2.0);
    fig.set_dpi(200.0);
    std::fs::create_dir_all("examples/output")?;
    for extension in ["svg", "png", "pdf"] {
        fig.save(format!("examples/output/tikz_figure.{extension}"))?;
    }
    Ok(())
}

/// The `n`th term of the Fourier series of a square wave.
fn harmonic(ts: &[f64], n: usize) -> Vec<f64> {
    let n = n as f64;
    ts.iter().map(|t| 4.0 / (PI * n) * (n * t).sin()).collect()
}

/// A plot of `ys` against time, transparent but for its lines, so that
/// plots behind it show through.
fn plot(ts: &[f64], ys: Vec<f64>, color: Color, axes: bool) -> Figure {
    let mut fig = Figure::new();
    fig.set_size_inches(WIDTH, HEIGHT)
        .set_facecolor(Color::TRANSPARENT)
        .subplots_adjust(SubplotLayout {
            left: LEFT,
            right: RIGHT,
            bottom: BOTTOM,
            top: TOP,
            ..SubplotLayout::default()
        });
    let ax = &mut fig.subplots(1, 1)[0];
    ax.set_facecolor(Color::TRANSPARENT);
    ax.line(ts.to_vec(), ys).color(color).linewidth(1.2);
    ax.axis(AxisName::X).set_limits(TIME.0, TIME.1);
    ax.axis(AxisName::Y).set_limits(AMPLITUDE.0, AMPLITUDE.1);
    if axes {
        let x = ax.axis(AxisName::X);
        x.set_ticks([0.0, PI, 2.0 * PI, 3.0 * PI, 4.0 * PI])
            .set_tick_labels(["0", r"$\pi$", r"$2\pi$", r"$3\pi$", r"$4\pi$"]);
        x.set_label("$t$").fontsize(9.0);
        let y = ax.axis(AxisName::Y);
        y.set_ticks([-1.0, 0.0, 1.0])
            .set_tick_labels(["-1", "0", "1"]);
        y.set_label("$f(t)$").fontsize(9.0);
    } else {
        // NOTE: As Python's `set_axis_off`
        ax.set_frame_on(false);
        ax.axis(AxisName::X).set_visible(false);
        ax.axis(AxisName::Y).set_visible(false);
    }
    fig
}

/// The point at time `t` and amplitude `y` on the plane `depth` planes back,
/// in centimeters.
fn on_plane(depth: f64, t: f64, y: f64) -> Point {
    let u = (LEFT + (t - TIME.0) / (TIME.1 - TIME.0) * (RIGHT - LEFT)) * WIDTH * 2.54;
    let v =
        (BOTTOM + (y - AMPLITUDE.0) / (AMPLITUDE.1 - AMPLITUDE.0) * (TOP - BOTTOM)) * HEIGHT * 2.54;
    in_plane(depth, (u, v))
}

/// The point `(u, v)` centimeters from the bottom left of the plane `depth`
/// planes back, along its time and amplitude axes.
fn in_plane(depth: f64, (u, v): Point) -> Point {
    (
        depth * DEPTH.0 + u * TIME_VECTOR.0,
        depth * DEPTH.1 + u * TIME_VECTOR.1 + v,
    )
}

/// `figure` on the plane at `depth`, with its border drawn.
fn plane(drawing: &mut Drawing, depth: f64, figure: Figure) -> sakz::Result<()> {
    // \begin{scope}[shift={(depth*DEPTH)}, x={(1,-0.2)}] ... \end{scope}
    let mut inset = FigureInset::new(figure, (depth * DEPTH.0, depth * DEPTH.1));
    inset
        .anchor(Anchor::SouthWest)
        .basis(TIME_VECTOR, (0.0, 1.0));
    drawing.add_figure(inset);
    let (width, height) = (WIDTH * 2.54, HEIGHT * 2.54);
    let [a, b, c, d] = [(0.0, 0.0), (width, 0.0), (width, height), (0.0, height)]
        .map(|corner| in_plane(depth, corner));
    let mut outline = DrawPath::new();
    outline
        .move_to(a)
        .line_to(b)
        .line_to(c)
        .line_to(d)
        .close()
        .stroke(Stroke {
            color: Color::parse("black!30")?,
            width: VERY_THIN,
            ..Stroke::default()
        });
    drawing.add_path(outline);
    Ok(())
}
