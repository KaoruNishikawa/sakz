//! Orthographic projection of 3D data, optionally rotating with SMIL animation.

use std::fmt::Write;

use svg::node::element::{Animate, AnimateTransform};

#[cfg(doc)]
use crate::artists::polyline_d;
use crate::artists::{px, write_polyline_d};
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

    /// The camera looking from `azimuth`, at the view's elevation.
    fn camera_at(&self, azimuth: f64) -> Camera {
        let (sin_a, cos_a) = azimuth.to_radians().sin_cos();
        let (sin_e, cos_e) = self.view.elevation.to_radians().sin_cos();
        Camera {
            sin_a,
            cos_a,
            sin_e,
            cos_e,
            zoom: self.zoom(),
            center: (
                self.rectangle.x + self.rectangle.width / 2.0,
                self.rectangle.y + self.rectangle.height / 2.0,
            ),
        }
    }

    /// The camera of the first frame.
    pub(crate) fn camera(&self) -> Camera {
        self.camera_at(self.view.azimuth)
    }

    /// The cameras of one turn, or `None` without rotation.
    pub(crate) fn turn(&self) -> Option<Turn> {
        let rotation = self.view.rotation?;
        let frames = rotation.frames.max(1);
        let step = 360.0 * rotation.period.signum() / frames as f64;
        Some(Turn {
            cameras: (0..=frames)
                .map(|k| self.camera_at(self.view.azimuth + step * k as f64))
                .collect(),
            step,
            azimuth: self.view.azimuth,
            period: rotation.period.abs(),
        })
    }

    /// Pixel position of a data point in the first frame.
    pub fn project(&self, p: Point3) -> Option<(f64, f64)> {
        Some(self.camera().project(self.unit_point(p)?))
    }

    /// How close a data point is to the viewer in the first frame; higher is closer.
    pub fn depth(&self, p: Point3) -> f64 {
        self.unit_point(p)
            .map_or(f64::NEG_INFINITY, |u| self.camera().depth(u))
    }

    /// Animation moving an element that is drawn at the first frame's position
    /// of the data point `p`, with a `translate` transform, along with the rotation.
    pub fn animate_translate(&self, p: Point3) -> Option<AnimateTransform> {
        Some(self.turn()?.translate(self.unit_point(p)?))
    }

    /// Animation of the `d` attribute of a path drawn through runs of data
    /// points at the first frame's positions, along with the rotation. The
    /// path draws each run as a polyline: a move to its first point, and
    /// lines to the others.
    pub fn animate_polyline(&self, runs: &[Vec<Point3>]) -> Option<Animate> {
        let units: Vec<Vec<Point3>> = runs
            .iter()
            .map(|run| run.iter().map(|p| self.unit_point(*p)).collect())
            .collect::<Option<_>>()?;
        Some(self.turn()?.polyline(&units, None))
    }
}

/// The view from one azimuth, with its trigonometry worked out once: it
/// maps points of the unit box to pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Camera {
    sin_a: f64,
    cos_a: f64,
    sin_e: f64,
    cos_e: f64,
    zoom: f64,
    center: (f64, f64),
}

impl Camera {
    /// Pixel position of a point of the unit box.
    pub(crate) fn project(&self, (x, y, z): Point3) -> (f64, f64) {
        let horizontal = -x * self.sin_a + y * self.cos_a;
        let toward_viewer = x * self.cos_a + y * self.sin_a;
        let vertical = z * self.cos_e - toward_viewer * self.sin_e;
        (
            self.center.0 + horizontal * self.zoom,
            self.center.1 - vertical * self.zoom,
        )
    }

    /// How close a point of the unit box is to the viewer; higher is closer.
    pub(crate) fn depth(&self, (x, y, z): Point3) -> f64 {
        (x * self.cos_a + y * self.sin_a) * self.cos_e + z * self.sin_e
    }

    /// Pixels on screen per box unit at most: no segment of the box gets
    /// longer than this many times its length.
    pub(crate) fn zoom(&self) -> f64 {
        self.zoom
    }
}

/// The cameras of one turn of a rotating view, a frame each, from the first
/// frame back to it, and the animations moving elements along with it.
pub(crate) struct Turn {
    cameras: Vec<Camera>,
    /// Degrees turned from a frame to the next.
    step: f64,
    /// Azimuth of the first frame.
    azimuth: f64,
    /// Seconds per turn.
    period: f64,
}

impl Turn {
    /// The number of frames, not counting the return to the first one.
    pub(crate) fn frames(&self) -> usize {
        self.cameras.len() - 1
    }

    /// The azimuth at frame `k`, which may be between frames.
    pub(crate) fn azimuth_at(&self, k: f64) -> f64 {
        self.azimuth + self.step * k
    }

    /// An animation of `attribute` through `values`, one turn long, repeated.
    fn animate(&self, attribute: &str, values: String) -> Animate {
        Animate::new()
            .set("attributeName", attribute)
            .set("values", values)
            .set("dur", format!("{}s", self.period))
            .set("repeatCount", "indefinite")
    }

    /// Write the `values` of [`Turn::translate`] for the point `u` of the unit box.
    pub(crate) fn write_translate_values(&self, out: &mut String, u: Point3) {
        for (k, camera) in self.cameras.iter().enumerate() {
            let (x, y) = camera.project(u);
            let separator = if k == 0 { "" } else { ";" };
            write!(out, "{separator}{} {}", px(x), px(y)).expect("writing to a String");
        }
    }

    /// The SMIL element of [`Turn::translate`], written as markup.
    pub(crate) fn write_translate(&self, out: &mut String, u: Point3) {
        out.push_str(r#"<animateTransform attributeName="transform" type="translate" values=""#);
        self.write_translate_values(out, u);
        write!(
            out,
            r#"" dur="{}s" repeatCount="indefinite"/>"#,
            self.period
        )
        .expect("writing to a String");
    }

    /// Animation moving an element that is drawn at the first frame's
    /// position of the point `u` of the unit box, with a `translate`
    /// transform, along with the rotation.
    pub(crate) fn translate(&self, u: Point3) -> AnimateTransform {
        let mut values = String::new();
        self.write_translate_values(&mut values, u);
        AnimateTransform::new()
            .set("attributeName", "transform")
            .set("type", "translate")
            .set("values", values)
            .set("dur", format!("{}s", self.period))
            .set("repeatCount", "indefinite")
    }

    /// Animation of the `d` attribute of a path drawn through runs of points
    /// of the unit box, with [`polyline_d`](crate::artists::polyline_d),
    /// along with the rotation. With `keyframes`, frame numbers in increasing
    /// order from 0 to [`Turn::frames`], the positions are computed at those
    /// frames only, and the path moves straight between them, so frames may
    /// be left out where it is hidden.
    pub(crate) fn polyline<R: AsRef<[Point3]>>(
        &self,
        runs: &[R],
        keyframes: Option<&[usize]>,
    ) -> Animate {
        let mut values = String::new();
        self.write_polyline_values(&mut values, runs, keyframes);
        let animation = self.animate("d", values);
        match keyframes {
            Some(keyframes) => animation.set("keyTimes", self.key_times(keyframes)),
            None => animation,
        }
    }

    /// The SMIL element of [`Turn::polyline`], written as markup.
    pub(crate) fn write_polyline<R: AsRef<[Point3]>>(
        &self,
        out: &mut String,
        runs: &[R],
        keyframes: Option<&[usize]>,
    ) {
        out.push_str(r#"<animate attributeName="d" values=""#);
        self.write_polyline_values(out, runs, keyframes);
        if let Some(keyframes) = keyframes {
            write!(out, r#"" keyTimes="{}"#, self.key_times(keyframes))
                .expect("writing to a String");
        }
        write!(
            out,
            r#"" dur="{}s" repeatCount="indefinite"/>"#,
            self.period
        )
        .expect("writing to a String");
    }

    fn write_polyline_values<R: AsRef<[Point3]>>(
        &self,
        out: &mut String,
        runs: &[R],
        keyframes: Option<&[usize]>,
    ) {
        let mut write_frame = |i: usize, camera: &Camera| {
            if i > 0 {
                out.push(';');
            }
            write_polyline_d(
                out,
                runs.iter()
                    .map(|run| run.as_ref().iter().map(|u| camera.project(*u))),
            );
        };
        match keyframes {
            Some(keyframes) => {
                for (i, &k) in keyframes.iter().enumerate() {
                    write_frame(i, &self.cameras[k]);
                }
            }
            None => {
                for (i, camera) in self.cameras.iter().enumerate() {
                    write_frame(i, camera);
                }
            }
        }
    }

    /// Animation of the `visibility` attribute, given whether the element is
    /// seen between each frame and the next, along with the rotation.
    pub(crate) fn visibility(&self, visible: &[bool]) -> Animate {
        // NOTE: Discrete values hold from their key time to the next, so
        // only the frames where the visibility changes are needed
        let changes: Vec<usize> = (0..visible.len())
            .filter(|&k| k == 0 || visible[k - 1] != visible[k])
            .collect();
        let values = changes
            .iter()
            .map(|&k| if visible[k] { "visible" } else { "hidden" })
            .collect::<Vec<_>>()
            .join(";");
        self.animate("visibility", values)
            .set("calcMode", "discrete")
            .set("keyTimes", self.key_times(&changes))
    }

    /// Animations of the x and y attributes named `x_name` and `y_name`, for
    /// an element drawn at `at` the camera of each frame, in pixels.
    pub(crate) fn place(
        &self,
        (x_name, y_name): (&str, &str),
        at: impl Fn(&Camera) -> (f64, f64),
    ) -> [Animate; 2] {
        let (mut xs, mut ys) = (String::new(), String::new());
        for (k, camera) in self.cameras.iter().enumerate() {
            let (x, y) = at(camera);
            let separator = if k == 0 { "" } else { ";" };
            write!(xs, "{separator}{}", px(x)).expect("writing to a String");
            write!(ys, "{separator}{}", px(y)).expect("writing to a String");
        }
        [self.animate(x_name, xs), self.animate(y_name, ys)]
    }

    /// The `keyTimes` of `keyframes`, as fractions of the turn.
    fn key_times(&self, keyframes: &[usize]) -> String {
        let frames = self.frames();
        // NOTE: Two more decimals than frames have digits keep the times
        // apart and within a thousandth of a frame, and SVG output smaller
        // than writing them in full
        let decimals = frames.to_string().len() + 2;
        let mut times = String::new();
        for (i, &k) in keyframes.iter().enumerate() {
            let separator = if i == 0 { "" } else { ";" };
            let time = format!("{:.decimals$}", k as f64 / frames as f64);
            let time = time.trim_end_matches('0').trim_end_matches('.');
            write!(times, "{separator}{time}").expect("writing to a String");
        }
        times
    }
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
            Some((50.0, 50.0 + 1.5 * p.camera().zoom()))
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

    #[test]
    fn writes_key_times_short() {
        let turn = projection(Some(Rotation {
            period: 12.0,
            frames: 72,
        }))
        .turn()
        .unwrap();
        assert_eq!(turn.key_times(&[0, 1, 36, 72]), "0;0.0139;0.5;1");
    }
}
