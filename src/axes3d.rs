//! The frame of 3D axes: the box, ticks and labels, turning with the view.

use svg::node::element::{Group, Path};
use svg::Node as _;

use std::collections::HashMap;

use svg::node::Blob;

use crate::artists::{px, write_compact_d, Precision, Run, Target};
use crate::axis::{Axis, Orientation};
use crate::projection::{Camera, Point3, Projection3D, Turn};
use crate::spin::{self, Cut, Spin};
use crate::text::{self, HorizontalAlignment, Placement, RichText, TextStyle, VerticalAlignment};

const BOX_COLOR: &str = "#808080";
/// Length of tick marks, in box units.
const TICK_LENGTH: f64 = 0.03;
/// Room between the tick marks and their labels, and between the tick
/// labels and the axis label, in points.
const TICK_LABEL_PAD: f64 = 3.0;
const AXIS_LABEL_PAD: f64 = 4.0;

/// Draw the 12 edges of the box, and the ticks and labels of each axis.
pub(crate) fn render_frame(
    target: Target,
    projection: &Projection3D,
    axes: [&Axis; 3],
    dpi: f64,
) -> Group {
    if let (Target::Vector, Some(spin)) = (target, projection.spin()) {
        return render_spinning_frame(projection, &spin, axes, dpi);
    }
    let to_pixels = |pt: f64| pt * dpi / 72.0;
    let scene = Scene {
        projection,
        camera: projection.camera(),
        turn: projection.turn(),
    };
    let mut group = Group::new();

    let edges: Vec<Ends> = box_edges()
        .into_iter()
        .map(|(a, b)| -> Ends { Box::new(move |camera| (camera.project(a), camera.project(b))) })
        .collect();
    group = group.add(
        scene
            .lines(&edges)
            .set("stroke", BOX_COLOR)
            .set("stroke-width", px(to_pixels(0.8))),
    );

    for (i, axis) in axes.iter().enumerate() {
        if axis.is_visible() {
            group = group.add(scene.render_axis(i, axis, dpi));
        }
    }
    group
}

/// The edges of the unit box, as pairs of corners.
fn box_edges() -> Vec<(Point3, Point3)> {
    let corner = |bits: usize| -> Point3 {
        let at = |bit: usize| if bits & (1 << bit) == 0 { -0.5 } else { 0.5 };
        (at(0), at(1), at(2))
    };
    let mut edges = Vec::new();
    for bits in 0..8 {
        for axis in 0..3 {
            if bits & (1 << axis) == 0 {
                edges.push((corner(bits), corner(bits | (1 << axis))));
            }
        }
    }
    edges
}

/// The edge of the box that carries the ticks of an axis in one view.
#[derive(Clone, Copy, Debug, PartialEq)]
struct AxisEdge {
    /// The axis, 0 for x, 1 for y and 2 for z.
    axis: usize,
    /// The point of the edge at the middle of the axis.
    middle: Point3,
    /// The direction away from the box, in box units, for ticks and labels.
    out: Point3,
}

impl AxisEdge {
    /// The edge that carries axis `i` seen through `camera`, as in
    /// matplotlib: x and y along the bottom edge nearest the viewer, and z
    /// along the vertical edge on the left.
    fn seen_by(camera: &Camera, i: usize) -> Self {
        // NOTE: Ties, as when the view is level or along an axis, keep the
        // edges of matplotlib's default view: x in front, y on the right and
        // z at the back left
        let bottom = if camera.depth((0.0, 0.0, 0.5)) < camera.depth((0.0, 0.0, -0.5)) {
            0.5
        } else {
            -0.5
        };
        let nearer = |a: Point3, b: Point3| {
            if camera.depth(a) > camera.depth(b) {
                a
            } else {
                b
            }
        };
        let (middle, out) = match i {
            0 => {
                let middle = nearer((0.0, 0.5, bottom), (0.0, -0.5, bottom));
                (middle, (0.0, middle.1 * 2.0, 0.0))
            }
            1 => {
                let middle = nearer((-0.5, 0.0, bottom), (0.5, 0.0, bottom));
                (middle, (middle.0 * 2.0, 0.0, 0.0))
            }
            _ => {
                let corners = [(-0.5, -0.5), (0.5, -0.5), (-0.5, 0.5), (0.5, 0.5)];
                let left = |&(x, y): &(f64, f64)| {
                    let at = (x, y, 0.0);
                    (camera.project(at).0, camera.depth(at))
                };
                let (x, y) = corners
                    .into_iter()
                    .min_by(|a, b| {
                        let ((ax, ad), (bx, bd)) = (left(a), left(b));
                        if (ax - bx).abs() > 1e-9 * camera.zoom() {
                            ax.total_cmp(&bx)
                        } else {
                            ad.total_cmp(&bd)
                        }
                    })
                    .expect("a box has corners");
                let diagonal = std::f64::consts::FRAC_1_SQRT_2;
                ((x, y, 0.0), (x * 2.0 * diagonal, y * 2.0 * diagonal, 0.0))
            }
        };
        Self {
            axis: i,
            middle,
            out,
        }
    }

    /// The point at position `t` along the axis, pushed `distance` box
    /// units away from the box.
    fn at(&self, t: f64, distance: f64) -> Point3 {
        let mut p = [
            self.middle.0 + self.out.0 * distance,
            self.middle.1 + self.out.1 * distance,
            self.middle.2 + self.out.2 * distance,
        ];
        p[self.axis] = t;
        (p[0], p[1], p[2])
    }

    /// The direction on screen in which ticks and labels go away from the
    /// edge, seen through `camera`, and how many pixels a box unit away from
    /// the box moves along it.
    ///
    /// This is the direction away from the box, unless that runs nearly
    /// along the axis on screen, as seen edge on: then it is across the
    /// axis, away from the center of the box, so that labels do not slide
    /// onto each other.
    fn outward(&self, camera: &Camera) -> ((f64, f64), f64) {
        let tiny = 1e-9 * camera.zoom();
        let unit = |(x, y): (f64, f64)| {
            let length = x.hypot(y);
            (length > tiny).then(|| ((x / length, y / length), length))
        };
        let (x0, y0) = camera.project(self.at(0.0, 0.0));
        let (x1, y1) = camera.project(self.at(0.0, 1.0));
        let away = unit((x1 - x0, y1 - y0));
        let (ax0, ay0) = camera.project(self.at(-0.5, 0.0));
        let (ax1, ay1) = camera.project(self.at(0.5, 0.0));
        let Some(((ax, ay), _)) = unit((ax1 - ax0, ay1 - ay0)) else {
            // NOTE: The axis is seen end on; any direction away will do
            return away.unwrap_or(((-1.0, 0.0), 0.0));
        };
        if let Some(((dx, dy), length)) = away {
            if (dx * ay - dy * ax).abs() > 0.3 {
                return ((dx, dy), length);
            }
        }
        // NOTE: Across the axis, away from the center, or by default left of
        // the vertical z axis and below the others
        let (cx, cy) = camera.project((0.0, 0.0, 0.0));
        let across = (-ay, ax);
        let side = across.0 * (x0 - cx) + across.1 * (y0 - cy);
        let fallback = if self.axis == 2 { -across.0 } else { across.1 };
        let sign = if side.abs() > tiny {
            side.signum()
        } else {
            fallback.signum()
        };
        let direction = (across.0 * sign, across.1 * sign);
        let per_unit = away.map_or(0.0, |((dx, dy), length)| {
            (dx * direction.0 + dy * direction.1).abs() * length
        });
        (direction, per_unit)
    }
}

/// Half the extent along the unit `direction` of a box `size` pixels wide
/// and high: how far its center must be from a line across `direction` for
/// the box to just clear it.
fn half_extent((width, height): (f64, f64), (dx, dy): (f64, f64)) -> f64 {
    (dx.abs() * width + dy.abs() * height) / 2.0
}

/// The width and height of text of `size` pixels.
fn text_size(content: &RichText, size: f64, bold: bool) -> (f64, f64) {
    match content.typeset(size, crate::style::Color::BLACK, bold) {
        Some(image) => (image.width, image.height),
        None => (content.width(size), 1.2 * size),
    }
}

/// The two ends of a line for a camera, in pixels.
type Ends<'a> = Box<dyn Fn(&Camera) -> ((f64, f64), (f64, f64)) + 'a>;

/// The frame's projection, with the cameras it is seen through worked out once.
struct Scene<'a> {
    projection: &'a Projection3D,
    camera: Camera,
    turn: Option<Turn>,
}

impl Scene<'_> {
    fn render_axis(&self, i: usize, axis: &Axis, dpi: f64) -> Group {
        let parts = AxisParts::new(self.projection, i, axis, dpi);
        let edge = |camera: &Camera| AxisEdge::seen_by(camera, i);
        let mut group = Group::new();
        let mut marks: Vec<Ends> = Vec::new();
        for &(t, _, _) in &parts.ticks {
            marks.push(Box::new(move |camera| {
                let edge = edge(camera);
                (
                    camera.project(edge.at(t, 0.0)),
                    camera.project(edge.at(t, TICK_LENGTH)),
                )
            }));
        }
        // NOTE: The edge carrying the axis is chosen in each frame, and the
        // labels placed on screen away from it: the tick labels just clear
        // the tick marks, and the axis label just clears the farthest of them
        for (t, label, size) in &parts.ticks {
            let (t, size) = (*t, *size);
            let at = |camera: &Camera| {
                let edge = edge(camera);
                let (direction, _) = edge.outward(camera);
                let distance = parts.tick_label_distance(camera, size);
                push(camera.project(edge.at(t, 0.0)), direction, distance)
            };
            group = group.add(self.label_at(at, label, parts.tick_style, dpi));
        }
        group = group.add(
            self.lines(&marks)
                .set("stroke", parts.color.as_str())
                .set("stroke-width", px(parts.width)),
        );
        if let Some(label) = &parts.label {
            let at = |camera: &Camera| {
                let edge = edge(camera);
                let (direction, _) = edge.outward(camera);
                let distance = parts.axis_label_distance(camera);
                push(camera.project(edge.at(0.0, 0.0)), direction, distance)
            };
            group = group.add(self.label_at(at, label.text, label.style, dpi));
        }
        group
    }

    /// One path of the lines between the ends each of `lines` gives for
    /// the camera, turning with the view: the lines of a group look alike,
    /// so they share one animation.
    fn lines(&self, lines: &[Ends]) -> Path {
        let runs = |camera: &Camera| -> Vec<Vec<(f64, f64)>> {
            lines
                .iter()
                .map(|ends| {
                    let (start, end) = ends(camera);
                    vec![start, end]
                })
                .collect()
        };
        let mut d = String::new();
        write_compact_d(
            &mut d,
            runs(&self.camera).into_iter().map(|run| (false, run)),
            Precision::Hundredths,
        );
        let mut path = Path::new().set("d", d);
        if let Some(turn) = &self.turn {
            path.append(turn.runs(runs));
        }
        path
    }

    /// Text centered at `at` the camera, in pixels, turning with the view.
    fn label_at(
        &self,
        at: impl Fn(&Camera) -> (f64, f64),
        content: &RichText,
        style: TextStyle,
        dpi: f64,
    ) -> svg::node::element::Element {
        let size = style.fontsize * dpi / 72.0;
        let (x, y) = at(&self.camera);
        let placement =
            Placement::new(x, y, HorizontalAlignment::Center, VerticalAlignment::Center);
        let mut element = text::draw(content, size, style.color, style.bold, placement);
        let (dx, dy) = text::position_offset(content, size, style.bold, placement);
        if let Some(turn) = &self.turn {
            let animations = turn.place(("x", "y"), |camera| {
                let (x, y) = at(camera);
                (x + dx, y + dy)
            });
            for animation in animations {
                element.append(animation);
            }
        }
        element
    }
}

/// An axis label, with the room it takes.
struct AxisLabel<'a> {
    text: &'a RichText,
    style: TextStyle,
    /// Width and height, in pixels.
    extent: (f64, f64),
}

/// What is drawn of an axis of 3D axes, but where: its ticks and labels,
/// with the room they take.
struct AxisParts<'a> {
    axis: usize,
    /// Color and width in pixels of the tick marks.
    color: String,
    width: f64,
    /// The major ticks: where along the axis, in box units, their labels,
    /// and how wide and high those are, in pixels.
    ticks: Vec<(f64, RichText, (f64, f64))>,
    tick_style: TextStyle,
    /// Room between the tick marks and their labels, in pixels.
    tick_pad: f64,
    label: Option<AxisLabel<'a>>,
    /// Room between the tick labels and the axis label, in pixels.
    label_pad: f64,
}

impl<'a> AxisParts<'a> {
    fn new(projection: &Projection3D, i: usize, axis: &'a Axis, dpi: f64) -> Self {
        let to_pixels = |pt: f64| pt * dpi / 72.0;
        let params = axis.style();
        let lim = projection.limits[i];
        // NOTE: The position of a value along axis i, in box units. The other
        // coordinates are set to their lower limits, which are always valid.
        let unit = |value: f64| {
            let mut data = [
                projection.limits[0].0,
                projection.limits[1].0,
                projection.limits[2].0,
            ];
            data[i] = value;
            let u = projection.unit_point((data[0], data[1], data[2]))?;
            Some([u.0, u.1, u.2][i])
        };
        let length = projection.rectangle.width.min(projection.rectangle.height) * 0.6;
        let orientation = if i == 2 {
            Orientation::Y
        } else {
            Orientation::X
        };
        let tick_style = TextStyle {
            fontsize: params.label_size * 0.9,
            color: params.label_color,
            bold: false,
        };
        let tick_size = to_pixels(tick_style.fontsize);
        let ticks = axis
            .ticks(lim, length, dpi, orientation)
            .major
            .into_iter()
            .filter_map(|(value, label)| {
                let t = unit(value)?;
                let size = text_size(&label, tick_size, false);
                Some((t, label, size))
            })
            .collect();
        let label = axis.label().map(|label| {
            let size = to_pixels(label.style.fontsize);
            AxisLabel {
                text: &label.text,
                style: label.style,
                extent: text_size(&label.text, size, label.style.bold),
            }
        });
        Self {
            axis: i,
            color: params.color.to_hex_rgb(),
            width: to_pixels(params.major_width),
            ticks,
            tick_style,
            tick_pad: to_pixels(TICK_LABEL_PAD),
            label,
            label_pad: to_pixels(AXIS_LABEL_PAD),
        }
    }

    /// How far from the axis, in pixels, the center of a tick label `size`
    /// pixels wide and high is placed seen through `camera`: just clear of
    /// the tick marks.
    fn tick_label_distance(&self, camera: &Camera, size: (f64, f64)) -> f64 {
        let (direction, per_unit) = AxisEdge::seen_by(camera, self.axis).outward(camera);
        TICK_LENGTH * per_unit + self.tick_pad + half_extent(size, direction)
    }

    /// How far from the axis, in pixels, the center of the axis label is
    /// placed seen through `camera`: just clear of the farthest tick label.
    fn axis_label_distance(&self, camera: &Camera) -> f64 {
        let (direction, per_unit) = AxisEdge::seen_by(camera, self.axis).outward(camera);
        let clearance = TICK_LENGTH * per_unit
            + self.tick_pad
            + self
                .ticks
                .iter()
                .map(|(_, _, size)| 2.0 * half_extent(*size, direction))
                .fold(0.0, f64::max);
        let extent = self.label.as_ref().map_or((0.0, 0.0), |label| label.extent);
        clearance + self.label_pad + half_extent(extent, direction)
    }
}

/// The frame turning with the view, drawn with CSS: the box, and for each
/// quarter of the turn, the axes on the edges that carry them in it, shown
/// only while the view is in it. The labels are placed as in the middle of
/// the quarter, at points of the box that turn with it.
fn render_spinning_frame(
    projection: &Projection3D,
    spin: &Spin,
    axes: [&Axis; 3],
    dpi: f64,
) -> Group {
    let to_pixels = |pt: f64| pt * dpi / 72.0;
    let mut edges = String::new();
    let closed = |points: Vec<Point3>| Run {
        points,
        closed: true,
    };
    let open = |points: Vec<Point3>| Run {
        points,
        closed: false,
    };
    let mut sides: Vec<Vec<Run<Point3>>> = [-0.5, 0.5]
        .into_iter()
        .map(|y| {
            vec![closed(vec![
                (-0.5, y, -0.5),
                (0.5, y, -0.5),
                (0.5, y, 0.5),
                (-0.5, y, 0.5),
            ])]
        })
        .collect();
    for x in [-0.5, 0.5] {
        sides.push(
            [-0.5, 0.5]
                .into_iter()
                .map(|z| open(vec![(x, -0.5, z), (x, 0.5, z)]))
                .collect(),
        );
    }
    for runs in &sides {
        write_spinning_lines(&mut edges, spin, runs);
    }
    let mut group = Group::new().add(
        spin::restyle(
            Group::new()
                .set("fill", "none")
                .set("stroke", BOX_COLOR)
                .set("stroke-width", to_pixels(0.8)),
        )
        .add(Blob::new(edges)),
    );

    // NOTE: What each quarter shows, in order, gathered so that what more
    // than one shows is written once
    let mut shown: Vec<(String, Vec<usize>)> = Vec::new();
    let mut index: HashMap<String, usize> = HashMap::new();
    let mut show = |markup: String, quarter: usize| match index.get(&markup) {
        Some(&k) => shown[k].1.push(quarter),
        None => {
            index.insert(markup.clone(), shown.len());
            shown.push((markup, vec![quarter]));
        }
    };
    for (i, axis) in axes.iter().enumerate() {
        if !axis.is_visible() {
            continue;
        }
        let parts = AxisParts::new(projection, i, axis, dpi);
        for (quarter, azimuth) in Spin::quarters().into_iter().enumerate() {
            let camera = projection.camera_at(azimuth);
            let edge = AxisEdge::seen_by(&camera, i);
            let (_, per_unit) = edge.outward(&camera);
            // NOTE: Pixels away from the axis in box units along the way out
            let units = |pixels: f64| pixels / per_unit.max(camera.zoom() * 0.1);
            let marks: Vec<Run<Point3>> = parts
                .ticks
                .iter()
                .map(|&(t, _, _)| open(vec![edge.at(t, 0.0), edge.at(t, TICK_LENGTH)]))
                .collect();
            let mut markup = format!(
                r#"<g fill="none" stroke="{}" style="{}">"#,
                parts.color,
                spin::stroke_style(parts.width, None)
            );
            write_spinning_lines(&mut markup, spin, &marks);
            markup.push_str("</g>");
            show(markup, quarter);
            for (t, label, size) in &parts.ticks {
                let at = edge.at(*t, units(parts.tick_label_distance(&camera, *size)));
                show(
                    spinning_text(spin, at, label, parts.tick_style, dpi),
                    quarter,
                );
            }
            if let Some(label) = &parts.label {
                let at = edge.at(0.0, units(parts.axis_label_distance(&camera)));
                show(
                    spinning_text(spin, at, label.text, label.style, dpi),
                    quarter,
                );
            }
        }
    }
    let mut sets: Vec<(Vec<usize>, String)> = Vec::new();
    for (markup, quarters) in shown {
        match sets.iter_mut().find(|(set, _)| *set == quarters) {
            Some((_, out)) => out.push_str(&markup),
            None => sets.push((quarters, markup)),
        }
    }
    for (quarters, markup) in sets {
        let mut quarter = Group::new();
        if let Some(style) = Spin::shown_in(&quarters) {
            quarter = quarter.set("style", style);
        }
        group = group.add(quarter.add(Blob::new(markup)));
    }
    group
}

/// Write paths of the lines of `runs`, turning with the view through `spin`.
fn write_spinning_lines(out: &mut String, spin: &Spin, runs: &[Run<Point3>]) {
    for (plane, runs) in spin.pieces(runs, Cut::Lines) {
        out.push_str("<path");
        spin.write_shape(out, &plane, &runs, "", None);
        out.push_str("/>");
    }
}

/// Text centered at the point `at` of the unit box, turning with the view
/// through `spin`, as markup.
fn spinning_text(
    spin: &Spin,
    at: Point3,
    content: &RichText,
    style: TextStyle,
    dpi: f64,
) -> String {
    let size = style.fontsize * dpi / 72.0;
    let placement = Placement::new(
        0.0,
        0.0,
        HorizontalAlignment::Center,
        VerticalAlignment::Center,
    );
    let (class, position) = spin.point(at);
    let mut element = text::draw(content, size, style.color, style.bold, placement);
    element.assign("class", class);
    if !position.is_empty() {
        element.assign("style", position);
    }
    element.to_string()
}

/// `point` moved `distance` pixels along the unit `direction`.
fn push((x, y): (f64, f64), (dx, dy): (f64, f64), distance: f64) -> (f64, f64) {
    (x + dx * distance, y + dy * distance)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::projection::{Rotation, View};
    use crate::transform::{Rectangle, Scale};

    #[test]
    fn has_twelve_distinct_edges() {
        let edges = box_edges();
        assert_eq!(edges.len(), 12);
        for (a, b) in edges {
            let differences = [a.0 != b.0, a.1 != b.1, a.2 != b.2];
            assert_eq!(differences.iter().filter(|d| **d).count(), 1);
        }
    }

    #[test]
    fn animates_edges_and_labels() {
        let projection = Projection3D {
            animation: crate::projection::Animation::Smil,
            rectangle: Rectangle::new(0.0, 0.0, 200.0, 200.0),
            limits: [(0.0, 1.0); 3],
            scales: [Scale::Linear; 3],
            view: View {
                rotation: Some(Rotation::default()),
                ..View::default()
            },
        };
        let mut axis = Axis::default();
        axis.set_label("depth");
        let default = Axis::default();
        let svg = render_frame(
            Target::Vector,
            &projection,
            [&axis, &default, &default],
            72.0,
        )
        .to_string();
        // NOTE: The 12 edges in one path, with 12 runs in each frame
        let edges = svg.split(r#"attributeName="d""#).nth(1).unwrap();
        let values = edges.split(r#"values=""#).nth(1).unwrap();
        let values = &values[..values.find('"').unwrap()];
        assert_eq!(values.split(';').count(), 73);
        assert!(values.split(';').all(|d| d.matches('m').count() == 12));
        assert!(svg.contains("depth"));
    }

    #[test]
    fn points_outward_in_every_view() {
        for elevation in [0.0, 30.0, 90.0] {
            for azimuth in (0..360).step_by(5) {
                let projection = Projection3D {
                    animation: crate::projection::Animation::Smil,
                    rectangle: Rectangle::new(0.0, 0.0, 200.0, 200.0),
                    limits: [(0.0, 1.0); 3],
                    scales: [Scale::Linear; 3],
                    view: View {
                        elevation,
                        azimuth: azimuth as f64,
                        rotation: None,
                    },
                };
                let camera = projection.camera();
                for i in 0..3 {
                    let ((dx, dy), per_unit) = AxisEdge::seen_by(&camera, i).outward(&camera);
                    assert!(
                        (dx.hypot(dy) - 1.0).abs() < 1e-9,
                        "{elevation} {azimuth} {i}"
                    );
                    assert!(per_unit >= 0.0);
                }
            }
        }
    }

    #[test]
    fn clears_a_box_along_a_direction() {
        assert_eq!(half_extent((40.0, 10.0), (1.0, 0.0)), 20.0);
        assert_eq!(half_extent((40.0, 10.0), (0.0, -1.0)), 5.0);
        let diagonal = std::f64::consts::FRAC_1_SQRT_2;
        let extent = half_extent((40.0, 10.0), (diagonal, diagonal));
        assert!((extent - 25.0 * diagonal).abs() < 1e-9);
    }

    #[test]
    fn puts_the_axis_label_beyond_wider_tick_labels() {
        let projection = |rotation| Projection3D {
            animation: crate::projection::Animation::Smil,
            rectangle: Rectangle::new(0.0, 0.0, 200.0, 200.0),
            limits: [(0.0, 1.0), (0.0, 1.0), (0.0, 0.125)],
            scales: [Scale::Linear; 3],
            view: View {
                rotation,
                ..View::default()
            },
        };
        let z_axis = |labels: [&str; 3]| {
            let mut axis = Axis::default();
            axis.set_ticks(vec![0.0, 0.05, 0.1]).set_tick_labels(labels);
            axis.set_label("height");
            axis
        };
        let default = Axis::default();
        let label_x = |axis: &Axis| -> f64 {
            let svg = render_frame(
                Target::Vector,
                &projection(None),
                [&default, &default, axis],
                72.0,
            )
            .to_string();
            let at = svg.find("height").expect("the label is drawn");
            let start = svg[..at].rfind(r#" x=""#).expect("the label has an x") + 4;
            let end = start + svg[start..].find('"').unwrap();
            svg[start..end].parse().unwrap()
        };
        let narrow = label_x(&z_axis(["0", "1", "2"]));
        let wide = label_x(&z_axis(["0.00000", "0.05000", "0.10000"]));
        // NOTE: The z axis is on the left in the default view
        assert!(wide < narrow - 10.0, "{wide} {narrow}");
        let axis = z_axis(["0", "1", "2"]);
        let svg = render_frame(
            Target::Vector,
            &projection(Some(Rotation::default())),
            [&axis; 3],
            72.0,
        )
        .to_string();
        assert!(!svg.contains("NaN"));
    }

    #[test]
    fn carries_the_axes_on_the_edges_facing_the_viewer() {
        let camera = |azimuth: f64| {
            Projection3D {
                animation: crate::projection::Animation::Smil,
                rectangle: Rectangle::new(0.0, 0.0, 200.0, 200.0),
                limits: [(0.0, 1.0); 3],
                scales: [Scale::Linear; 3],
                view: View {
                    azimuth,
                    rotation: None,
                    ..View::default()
                },
            }
            .camera()
        };
        let middles = |azimuth| {
            let camera = camera(azimuth);
            [0, 1, 2].map(|i| AxisEdge::seen_by(&camera, i).middle)
        };
        // NOTE: matplotlib's default view
        assert_eq!(
            middles(-60.0),
            [(0.0, -0.5, -0.5), (0.5, 0.0, -0.5), (-0.5, -0.5, 0.0)]
        );
        // NOTE: From the other side, the axes move to the edges now in front
        assert_eq!(
            middles(120.0),
            [(0.0, 0.5, -0.5), (-0.5, 0.0, -0.5), (0.5, 0.5, 0.0)]
        );
    }
}
