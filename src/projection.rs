//! Orthographic projection of 3D data, optionally rotating with SMIL animation.

use std::fmt::Write;

use svg::node::element::{Animate, AnimateTransform};

use crate::artists::{polyline_d, px};
use crate::transform::{Interval, Rectangle, Scale};

/// A point in data coordinates.
pub type Point3 = (f64, f64, f64);

/// Share of the axes area the box may take; the rest is for tick and axis labels.
const ROOM_FOR_LABELS: f64 = 0.75;

/// A continuous rotation of the view around the vertical axis.
///
/// It is drawn with SMIL animation, so it plays in SVG output viewed in a
/// browser. Raster and PDF output show the first frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rotation {
    /// Seconds per turn. Negative values turn clockwise, seen from above.
    pub period: f64,
    /// Positions computed per turn; the motion between them is linear.
    pub frames: usize,
}

impl Default for Rotation {
    fn default() -> Self {
        Self {
            period: 12.0,
            frames: 72,
        }
    }
}

/// The direction 3D axes are seen from, in degrees, as matplotlib's `set_view`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    /// Angle above the x-y plane.
    pub elevation: f64,
    /// Angle around the z axis, from the x axis.
    pub azimuth: f64,
    /// `None` for a still image.
    pub rotation: Option<Rotation>,
}

impl Default for View {
    fn default() -> Self {
        Self {
            elevation: 30.0,
            azimuth: -60.0,
            rotation: Some(Rotation::default()),
        }
    }
}

/// Maps data coordinates in a box to pixels, seen from a [`View`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Projection3D {
    pub rectangle: Rectangle,
    pub limits: [Interval; 3],
    pub scales: [Scale; 3],
    pub view: View,
}

impl Projection3D {
    /// The point in the box's own space, a cube from -0.5 to 0.5, or `None`
    /// if it cannot be shown on the scales.
    pub(crate) fn unit_point(&self, p: Point3) -> Option<Point3> {
        let mut out = [0.0; 3];
        for (i, v) in [p.0, p.1, p.2].into_iter().enumerate() {
            let scale = self.scales[i];
            if !scale.is_valid(v) {
                return None;
            }
            let (lo, hi) = (
                scale.forward(self.limits[i].0),
                scale.forward(self.limits[i].1),
            );
            out[i] = (scale.forward(v) - lo) / (hi - lo) - 0.5;
        }
        Some((out[0], out[1], out[2]))
    }

    /// Pixels per box unit. Constant for every azimuth, so that the box keeps
    /// its size while it turns, and leaves room for the axis labels.
    fn zoom(&self) -> f64 {
        let (sin_e, cos_e) = self.view.elevation.to_radians().sin_cos();
        // NOTE: The farthest a corner of the cube reaches from the center,
        // horizontally and vertically, at any azimuth
        let half_width = 0.5 * 2f64.sqrt();
        let half_height = 0.5 * cos_e.abs() + half_width * sin_e.abs();
        let fit = (self.rectangle.width / (2.0 * half_width))
            .min(self.rectangle.height / (2.0 * half_height));
        fit * ROOM_FOR_LABELS
    }

    fn project_at(&self, (x, y, z): Point3, azimuth: f64) -> (f64, f64) {
        let (sin_a, cos_a) = azimuth.to_radians().sin_cos();
        let (sin_e, cos_e) = self.view.elevation.to_radians().sin_cos();
        let horizontal = -x * sin_a + y * cos_a;
        let toward_viewer = x * cos_a + y * sin_a;
        let vertical = z * cos_e - toward_viewer * sin_e;
        let zoom = self.zoom();
        (
            self.rectangle.x + self.rectangle.width / 2.0 + horizontal * zoom,
            self.rectangle.y + self.rectangle.height / 2.0 - vertical * zoom,
        )
    }

    /// Pixel position of a data point in the first frame.
    pub fn project(&self, p: Point3) -> Option<(f64, f64)> {
        Some(self.project_unit(self.unit_point(p)?))
    }

    /// Pixel position of a point of the unit box in the first frame.
    pub(crate) fn project_unit(&self, u: Point3) -> (f64, f64) {
        self.project_at(u, self.view.azimuth)
    }

    /// How close a data point is to the viewer in the first frame; higher is closer.
    pub fn depth(&self, p: Point3) -> f64 {
        let Some((x, y, z)) = self.unit_point(p) else {
            return f64::NEG_INFINITY;
        };
        let (sin_a, cos_a) = self.view.azimuth.to_radians().sin_cos();
        let (sin_e, cos_e) = self.view.elevation.to_radians().sin_cos();
        (x * cos_a + y * sin_a) * cos_e + z * sin_e
    }

    /// The number of frames of a turn, or `None` without rotation.
    pub(crate) fn frame_count(&self) -> Option<usize> {
        self.view.rotation.map(|r| r.frames.max(1))
    }

    /// The azimuth at frame `k` of the rotation, which may be between
    /// frames; the view's azimuth without rotation.
    pub(crate) fn azimuth_at(&self, k: f64) -> f64 {
        match self.view.rotation {
            Some(rotation) => {
                let step = 360.0 * rotation.period.signum() / rotation.frames.max(1) as f64;
                self.view.azimuth + step * k
            }
            None => self.view.azimuth,
        }
    }

    /// Pixel position of a point of the unit box at frame `k`.
    pub(crate) fn project_unit_at_frame(&self, u: Point3, k: usize) -> (f64, f64) {
        self.project_at(u, self.azimuth_at(k as f64))
    }

    /// Pixel positions of a point of the unit box over one turn, from the
    /// first frame back to it, or `None` without rotation.
    fn frames(&self, u: Point3) -> Option<Vec<(f64, f64)>> {
        let frames = self.frame_count()?;
        Some(
            (0..=frames)
                .map(|k| self.project_unit_at_frame(u, k))
                .collect(),
        )
    }

    fn duration(&self) -> String {
        let period = self.view.rotation.map_or(0.0, |r| r.period.abs());
        format!("{period}s")
    }

    /// An animation of `attribute` through `values`, one turn long, repeated.
    fn animate(&self, attribute: &str, values: String) -> Animate {
        Animate::new()
            .set("attributeName", attribute)
            .set("values", values)
            .set("dur", self.duration())
            .set("repeatCount", "indefinite")
    }

    /// Animation moving an element that is drawn at the first frame's position
    /// of the data point `p`, with a `translate` transform, along with the rotation.
    pub fn animate_translate(&self, p: Point3) -> Option<AnimateTransform> {
        let frames = self.frames(self.unit_point(p)?)?;
        let values = join(frames.iter().map(|(x, y)| format!("{} {}", px(*x), px(*y))));
        Some(
            AnimateTransform::new()
                .set("attributeName", "transform")
                .set("type", "translate")
                .set("values", values)
                .set("dur", self.duration())
                .set("repeatCount", "indefinite"),
        )
    }

    /// Animation of the `d` attribute of a path drawn through runs of data
    /// points at the first frame's positions, with [`polyline_d`], along with
    /// the rotation.
    pub fn animate_polyline(&self, runs: &[Vec<Point3>]) -> Option<Animate> {
        let units: Vec<Vec<Point3>> = runs
            .iter()
            .map(|run| run.iter().map(|p| self.unit_point(*p)).collect())
            .collect::<Option<_>>()?;
        let keyframes: Vec<usize> = (0..=self.frame_count()?).collect();
        self.animate_unit_polyline(&units, &keyframes)
    }

    /// Animation of the `d` attribute of a path drawn through runs of points
    /// of the unit box, with [`polyline_d`], along with the rotation. The
    /// positions are computed at `keyframes` only: frame numbers in
    /// increasing order, from 0 to [`Projection3D::frame_count`]. The path
    /// moves straight between them, so frames may be left out where it is
    /// hidden.
    pub(crate) fn animate_unit_polyline(
        &self,
        runs: &[Vec<Point3>],
        keyframes: &[usize],
    ) -> Option<Animate> {
        let frames = self.frame_count()?;
        let values = join(keyframes.iter().map(|&k| {
            polyline_d(
                runs.iter()
                    .map(|run| run.iter().map(move |u| self.project_unit_at_frame(*u, k))),
            )
        }));
        let animation = self.animate("d", values);
        if keyframes.len() == frames + 1 {
            return Some(animation);
        }
        let times = join(
            keyframes
                .iter()
                .map(|&k| (k as f64 / frames as f64).to_string()),
        );
        Some(animation.set("keyTimes", times))
    }

    /// Animation of the `visibility` attribute, given whether the element is
    /// seen between each frame and the next, along with the rotation.
    pub(crate) fn animate_visibility(&self, visible: &[bool]) -> Option<Animate> {
        let frames = self.frame_count()?;
        // NOTE: Discrete values hold from their key time to the next, so
        // only the frames where the visibility changes are needed
        let changes: Vec<(usize, bool)> = visible
            .iter()
            .enumerate()
            .filter(|(k, v)| *k == 0 || visible[k - 1] != **v)
            .map(|(k, v)| (k, *v))
            .collect();
        let names = |v: bool| if v { "visible" } else { "hidden" };
        let values = join(changes.iter().map(|(_, v)| names(*v).to_owned()));
        let times = join(
            changes
                .iter()
                .map(|(k, _)| (*k as f64 / frames as f64).to_string()),
        );
        Some(
            self.animate("visibility", values)
                .set("calcMode", "discrete")
                .set("keyTimes", times),
        )
    }

    /// Animations of the x and y attributes named `x_name` and `y_name`, for
    /// an element drawn at the point `u` of the unit box, shifted by `offset`
    /// pixels.
    pub(crate) fn animate_position(
        &self,
        u: Point3,
        (x_name, y_name): (&str, &str),
        offset: (f64, f64),
    ) -> Option<[Animate; 2]> {
        let frames = self.frames(u)?;
        Some([
            self.animate(
                x_name,
                join(frames.iter().map(|(x, _)| px(x + offset.0).to_string())),
            ),
            self.animate(
                y_name,
                join(frames.iter().map(|(_, y)| px(y + offset.1).to_string())),
            ),
        ])
    }
}

fn join(values: impl Iterator<Item = String>) -> String {
    let mut out = String::new();
    for (i, v) in values.enumerate() {
        if i > 0 {
            out.push(';');
        }
        write!(out, "{v}").expect("writing to a String");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn projection(rotation: Option<Rotation>) -> Projection3D {
        Projection3D {
            rectangle: Rectangle::new(0.0, 0.0, 100.0, 100.0),
            limits: [(0.0, 1.0); 3],
            scales: [Scale::Linear; 3],
            view: View {
                elevation: 0.0,
                azimuth: 0.0,
                rotation,
            },
        }
    }

    #[test]
    fn projects_center_to_center() {
        let p = projection(None);
        assert_eq!(p.project((0.5, 0.5, 0.5)), Some((50.0, 50.0)));
        assert_eq!(
            p.project((0.5, 0.5, -1.0)),
            Some((50.0, 50.0 + 1.5 * p.zoom()))
        );
    }

    #[test]
    fn looks_along_x_from_the_side() {
        // NOTE: At azimuth 0 and elevation 0, y runs to the right and z up
        let p = projection(None);
        let (x, y) = p.project((0.5, 1.0, 1.0)).unwrap();
        assert!(x > 50.0 && y < 50.0);
        assert!(p.depth((1.0, 0.5, 0.5)) > p.depth((0.0, 0.5, 0.5)));
    }

    #[test]
    fn animates_a_full_turn() {
        let p = projection(Some(Rotation {
            period: 4.0,
            frames: 4,
        }));
        let animate = p.animate_translate((1.0, 0.5, 0.5)).unwrap().to_string();
        assert!(animate.contains(r#"dur="4s""#));
        let values = animate.split("values=\"").nth(1).unwrap();
        let frames: Vec<&str> = values.split('"').next().unwrap().split(';').collect();
        assert_eq!(frames.len(), 5);
        assert_eq!(frames.first(), frames.last());
        assert!(projection(None)
            .animate_translate((0.0, 0.0, 0.0))
            .is_none());
    }
}
