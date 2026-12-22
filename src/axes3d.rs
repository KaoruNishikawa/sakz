//! The frame of 3D axes: the box, ticks and labels, turning with the view.

use svg::node::element::{Group, Line};
use svg::Node as _;

use crate::artists::px;
use crate::axis::{Axis, Orientation};
use crate::projection::{Camera, Point3, Projection3D, Turn};
use crate::text::{self, HorizontalAlignment, Placement, RichText, TextStyle, VerticalAlignment};

const BOX_COLOR: &str = "#808080";
/// Length of tick marks, in box units.
const TICK_LENGTH: f64 = 0.03;
/// Distance of tick labels and axis labels from their edge, in box units.
const TICK_LABEL_DISTANCE: f64 = 0.12;
const AXIS_LABEL_DISTANCE: f64 = 0.3;

/// Draw the 12 edges of the box, and the ticks and labels of each axis.
pub(crate) fn render_frame(projection: &Projection3D, axes: [&Axis; 3], dpi: f64) -> Group {
    let to_pixels = |pt: f64| pt * dpi / 72.0;
    let scene = Scene {
        projection,
        camera: projection.camera(),
        turn: projection.turn(),
    };
    let mut group = Group::new();

    let mut edges = Group::new()
        .set("stroke", BOX_COLOR)
        .set("stroke-width", px(to_pixels(0.8)));
    for (a, b) in box_edges() {
        edges = edges.add(scene.line(a, b));
    }
    group = group.add(edges);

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

/// A point on the edge that carries the ticks of axis `i`, at position `t`
/// along it, pushed `distance` outward from the box.
fn on_axis_edge(i: usize, t: f64, distance: f64) -> Point3 {
    // NOTE: The x axis runs along the front bottom edge in matplotlib's
    // default view, y along the right bottom edge, and z along a back edge
    match i {
        0 => (t, -0.5 - distance, -0.5),
        1 => (0.5 + distance, t, -0.5),
        _ => (-0.5 - distance * 0.7, -0.5 - distance * 0.7, t),
    }
}

/// The frame's projection, with the cameras it is seen through worked out once.
struct Scene<'a> {
    projection: &'a Projection3D,
    camera: Camera,
    turn: Option<Turn>,
}

impl Scene<'_> {
    fn render_axis(&self, i: usize, axis: &Axis, dpi: f64) -> Group {
        let projection = self.projection;
        let to_pixels = |pt: f64| pt * dpi / 72.0;
        let params = axis.style();
        let mut group = Group::new();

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
        let ticks = axis.ticks(lim, length, dpi, orientation);

        let mut marks = Group::new()
            .set("stroke", params.color.to_hex_rgb())
            .set("stroke-width", px(to_pixels(params.major_width)));
        let label_style = TextStyle {
            fontsize: params.label_size * 0.9,
            color: params.label_color,
            bold: false,
        };
        for (value, label) in &ticks.major {
            let Some(t) = unit(*value) else {
                continue;
            };
            marks = marks.add(self.line(on_axis_edge(i, t, 0.0), on_axis_edge(i, t, TICK_LENGTH)));
            group = group.add(self.label_at(
                on_axis_edge(i, t, TICK_LABEL_DISTANCE),
                label,
                label_style,
                dpi,
            ));
        }
        group = group.add(marks);

        if let Some(label) = axis.label() {
            let at = on_axis_edge(i, 0.0, AXIS_LABEL_DISTANCE);
            group = group.add(self.label_at(at, &label.text, label.style, dpi));
        }
        group
    }

    /// A line between two points of the unit box, turning with the view.
    fn line(&self, a: Point3, b: Point3) -> Line {
        let (start, end) = (self.camera.project(a), self.camera.project(b));
        let mut line = Line::new()
            .set("x1", px(start.0))
            .set("y1", px(start.1))
            .set("x2", px(end.0))
            .set("y2", px(end.1));
        if let Some(turn) = &self.turn {
            for (point, names) in [(a, ("x1", "y1")), (b, ("x2", "y2"))] {
                for animation in turn.position(point, names, (0.0, 0.0)) {
                    line = line.add(animation);
                }
            }
        }
        line
    }

    /// Text centered at a point of the unit box, turning with the view.
    fn label_at(
        &self,
        at: Point3,
        content: &RichText,
        style: TextStyle,
        dpi: f64,
    ) -> svg::node::element::Element {
        let size = style.fontsize * dpi / 72.0;
        let (x, y) = self.camera.project(at);
        let placement =
            Placement::new(x, y, HorizontalAlignment::Center, VerticalAlignment::Center);
        let mut element = text::draw(content, size, style.color, style.bold, placement);
        let offset = text::position_offset(content, size, style.bold, placement);
        if let Some(turn) = &self.turn {
            for animation in turn.position(at, ("x", "y"), offset) {
                element.append(animation);
            }
        }
        element
    }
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
        let svg = render_frame(&projection, [&axis, &default, &default], 72.0).to_string();
        // NOTE: Four animated coordinates for each of the 12 edges at least
        assert!(svg.matches("<animate ").count() > 48);
        assert!(svg.contains("depth"));
    }
}
