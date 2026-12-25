//! Orthographic projection of 3D data, optionally rotating with SMIL or CSS
//! animation.

use std::fmt::Write;
use std::str::FromStr;

use svg::node::element::{Animate, AnimateTransform};

#[cfg(doc)]
use crate::artists::polyline_d;
use crate::artists::{px, write_compact_d, CompactNumbers, Precision, Run};
use crate::error::{Error, Result};
use crate::spin::Spin;
use crate::transform::{Interval, Rectangle, Scale};

/// A point in data coordinates.
pub type Point3 = (f64, f64, f64);

/// The least squash of the ground, the sine of the elevation, that an
/// [`Orbit`] undoes: below it, the scale undoing it would lose precision.
const MIN_SQUASH: f64 = 0.01;

/// How finely positions that move with the view are written.
const MOVING: Precision = Precision::Tenths;

/// Share of the axes area the box may take; the rest is for tick and axis labels.
const ROOM_FOR_LABELS: f64 = 0.75;

/// A continuous rotation of the view around the vertical axis.
///
/// It plays in SVG output viewed in a browser, drawn as the figure's
/// [`Animation`] says. Raster and PDF output show the first frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rotation {
    /// Seconds per turn. Negative values turn clockwise, seen from above.
    pub period: f64,
    /// Positions computed per turn; the motion between them is linear.
    /// [`Animation::Css`] turns smoothly, and needs no frames.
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

/// How SVG output animates the [`Rotation`] of 3D axes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Animation {
    /// SMIL animation of the place of everything drawn, in every frame. It
    /// plays in every browser, and other viewers show the first frame, but
    /// files get large.
    #[default]
    Smil,
    /// CSS animation of one angle, from which every shape works out its own
    /// place: files are a fraction of the size, and the turn is smooth. It
    /// needs CSS `@property` and `sin()`, which Chromium and Firefox
    /// browsers have; Safari may not play it, and viewers without CSS draw
    /// shapes out of place.
    Css,
}

impl FromStr for Animation {
    type Err = Error;

    /// Parse `"smil"` or `"css"`.
    fn from_str(s: &str) -> Result<Self> {
        match s {
            "smil" => Ok(Animation::Smil),
            "css" => Ok(Animation::Css),
            _ => Err(Error::InvalidArgument(format!(
                "'{s}' is not a valid animation; use 'smil' or 'css'"
            ))),
        }
    }
}

impl Animation {
    /// The name [`Animation::from_str`] parses.
    pub fn name(&self) -> &'static str {
        match self {
            Animation::Smil => "smil",
            Animation::Css => "css",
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
    pub animation: Animation,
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
    pub(crate) fn camera_at(&self, azimuth: f64) -> Camera {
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

    /// The cameras of one turn, or `None` without rotation, or with
    /// another [`Animation`] than SMIL.
    pub(crate) fn turn(&self) -> Option<Turn> {
        if self.animation != Animation::Smil {
            return None;
        }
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

    /// The turn drawn with CSS, or `None` without rotation, or with another
    /// [`Animation`] than CSS.
    pub(crate) fn spin(&self) -> Option<Spin> {
        if self.animation != Animation::Css {
            return None;
        }
        let rotation = self.view.rotation?;
        Some(Spin::new(
            self.camera(),
            self.view.azimuth,
            360.0 * rotation.period.signum(),
            rotation.period.abs(),
        ))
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
        Some(self.turn()?.polyline(&units))
    }
}

/// The view from one azimuth, with its trigonometry worked out once: it
/// maps points of the unit box to pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Camera {
    pub(crate) sin_a: f64,
    pub(crate) cos_a: f64,
    pub(crate) sin_e: f64,
    pub(crate) cos_e: f64,
    zoom: f64,
    pub(crate) center: (f64, f64),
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

    /// Where a point of the unit box is on its ground, the plane through the
    /// center of the box seen from straight above, turned to the view and
    /// in pixels from the center, with how high it is drawn above it.
    fn ground(&self, (x, y, z): Point3) -> ((f64, f64), f64) {
        let horizontal = -x * self.sin_a + y * self.cos_a;
        let toward_viewer = x * self.cos_a + y * self.sin_a;
        (
            (horizontal * self.zoom, toward_viewer * self.zoom),
            -z * self.cos_e * self.zoom,
        )
    }
}

/// How points turn with the view, drawn with transforms: a point is drawn
/// on its ground, which turns with the view and is squashed to it, and what
/// is drawn there turns back and is unsquashed, so that it only moves, along
/// the ellipse its point goes around.
///
/// That takes two animated turns that are the same for every point, where
/// each point would need its place in every frame.
pub(crate) struct Orbit {
    /// The camera of the first frame.
    camera: Camera,
    /// Degrees turned per turn, signed as the turn goes.
    degrees: f64,
    period: f64,
}

impl Orbit {
    /// Write the start of a group of points turning with the view, to be
    /// ended with `</g>`.
    pub(crate) fn write_start(&self, out: &mut String) {
        let (x, y) = self.camera.center;
        write!(
            out,
            r#"<g transform="translate({} {})scale(1 {:.6})">"#,
            px(x),
            px(y),
            self.camera.sin_e
        )
        .expect("writing to a String");
        self.write_turn(out, self.degrees);
    }

    /// The transform that undoes the squash of the ground.
    pub(crate) fn unsquash(&self) -> String {
        format!("scale(1 {:.6})", 1.0 / self.camera.sin_e)
    }

    /// Write the attributes of a `<use>` placing what it shows at the point
    /// `u` of the unit box, in a group of [`Orbit::write_start`]: what it
    /// shows is unsquashed with [`Orbit::unsquash`] itself. The `<use>` is
    /// to hold [`Orbit::write_turn_back`].
    pub(crate) fn write_use_place(&self, out: &mut String, u: Point3) {
        let ((x, y), lift) = self.camera.ground(u);
        // NOTE: A `<use>` moves what it shows by its `y` after its
        // transform, which is in the squashed ground
        write!(
            out,
            r#" transform="translate({} {})" y="{}""#,
            px(x),
            px(y),
            px(lift / self.camera.sin_e)
        )
        .expect("writing to a String");
    }

    /// Write the start of a group placing what it holds at the point `u` of
    /// the unit box, in a group of [`Orbit::write_start`], to be ended with
    /// `</g>`; what it holds is to have the transform of [`Orbit::lift`].
    pub(crate) fn write_place_start(&self, out: &mut String, u: Point3) {
        let ((x, y), _) = self.camera.ground(u);
        write!(out, r#"<g transform="translate({} {})">"#, px(x), px(y))
            .expect("writing to a String");
        self.write_turn_back(out);
    }

    /// The transform of what a group of [`Orbit::write_place_start`] holds
    /// for the point `u`: unsquashed, and drawn as high as the point is.
    pub(crate) fn lift(&self, u: Point3) -> String {
        let (_, lift) = self.camera.ground(u);
        format!("{}translate(0 {})", self.unsquash(), px(lift))
    }

    /// Write the animation turning what is placed on the ground back, so
    /// that it keeps facing the viewer.
    pub(crate) fn write_turn_back(&self, out: &mut String) {
        self.write_turn(out, -self.degrees);
    }

    fn write_turn(&self, out: &mut String, degrees: f64) {
        write!(
            out,
            r#"<animateTransform attributeName="transform" type="rotate" values="0;{degrees}" additive="sum" dur="{}s" repeatCount="indefinite"/>"#,
            self.period
        )
        .expect("writing to a String");
    }
}

/// The frames of a turn an animation goes through.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Frames {
    /// Every frame, from the first back to it.
    All,
    /// The `length` frames from `start`, and the next, repeated every
    /// `length` frames: for an element seen only in those frames, or fewer
    /// from `start`, as what it shows at other times is never seen.
    /// `length` divides the frames of the turn.
    Window { start: usize, length: usize },
    /// The frames numbered, in increasing order from 0 to [`Turn::frames`];
    /// the positions move straight between them.
    Picked(Vec<usize>),
}

/// A time in seconds, written to the microsecond, as `2.5` or `-0.833333`:
/// each repeat of a duration written so drifts from the turn by half a
/// microsecond at most, which takes hours to add up to a millisecond.
struct Seconds(f64);

impl std::fmt::Display for Seconds {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let text = format!("{:.6}", self.0);
        let text = text.trim_end_matches('0').trim_end_matches('.');
        f.write_str(if text == "-0" { "0" } else { text })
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
    /// How points turn with the view, drawn with transforms, or `None` if
    /// the view is too nearly level for the ground to be unsquashed.
    pub(crate) fn orbit(&self) -> Option<Orbit> {
        let camera = self.cameras[0];
        (camera.sin_e.abs() >= MIN_SQUASH).then_some(Orbit {
            camera,
            degrees: 360.0 * self.step.signum(),
            period: self.period,
        })
    }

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
        let mut numbers = CompactNumbers::new(out, MOVING.decimals());
        for (k, camera) in self.cameras.iter().enumerate() {
            if k > 0 {
                numbers.separator(';');
            }
            let (x, y) = camera.project(u);
            numbers.number(MOVING.steps_of(x));
            numbers.number(MOVING.steps_of(y));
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
    /// along with the rotation, through every frame.
    pub(crate) fn polyline<R: AsRef<[Point3]>>(&self, runs: &[R]) -> Animate {
        let runs: Vec<Run<Point3>> = runs
            .iter()
            .map(|run| Run {
                points: run.as_ref().to_vec(),
                closed: false,
            })
            .collect();
        let mut values = String::new();
        self.write_polyline_values(&mut values, &runs, &Frames::All);
        self.animate("d", values)
    }

    /// Animation of the `d` attribute of a path drawn through the runs of
    /// pixels `runs` gives for the camera of each frame, through every frame.
    pub(crate) fn runs(&self, runs: impl Fn(&Camera) -> Vec<Vec<(f64, f64)>>) -> Animate {
        let mut values = String::new();
        for (k, camera) in self.cameras.iter().enumerate() {
            if k > 0 {
                values.push(';');
            }
            write_compact_d(
                &mut values,
                runs(camera).into_iter().map(|run| (false, run)),
                MOVING,
            );
        }
        self.animate("d", values)
    }

    /// The SMIL element of [`Turn::polyline`], written as markup, through
    /// `frames` only.
    pub(crate) fn write_polyline(&self, out: &mut String, runs: &[Run<Point3>], frames: &Frames) {
        out.push_str(r#"<animate attributeName="d" values=""#);
        self.write_polyline_values(out, runs, frames);
        out.push('"');
        self.write_timing(out, frames);
        out.push_str("/>");
    }

    fn write_polyline_values(&self, out: &mut String, runs: &[Run<Point3>], frames: &Frames) {
        for (i, k) in self.frame_numbers(frames).enumerate() {
            if i > 0 {
                out.push(';');
            }
            let camera = &self.cameras[k];
            write_compact_d(
                out,
                runs.iter()
                    .map(|run| (run.closed, run.points.iter().map(|u| camera.project(*u)))),
                MOVING,
            );
        }
    }

    /// The numbers of the frames an animation through `frames` goes
    /// through, in order.
    fn frame_numbers<'a>(&self, frames: &'a Frames) -> Box<dyn Iterator<Item = usize> + 'a> {
        let count = self.frames();
        match frames {
            Frames::All => Box::new(0..=count),
            Frames::Window { start, length } => {
                Box::new((0..=*length).map(move |i| (start + i) % count))
            }
            Frames::Picked(keyframes) => Box::new(keyframes.iter().copied()),
        }
    }

    /// Write the timing attributes of an animation through `frames`.
    fn write_timing(&self, out: &mut String, frames: &Frames) {
        match frames {
            Frames::All => write!(out, r#" dur="{}s""#, self.period),
            Frames::Window { start, length } => {
                let duration = self.seconds_of(*length);
                // NOTE: The window starts a whole number of repeats after
                // the start of its first repeat, which may be before the
                // turn starts
                match start % length {
                    0 => write!(out, r#" dur="{}s""#, Seconds(duration)),
                    into => write!(
                        out,
                        r#" dur="{}s" begin="{}s""#,
                        Seconds(duration),
                        Seconds(self.seconds_of(into) - duration)
                    ),
                }
            }
            Frames::Picked(keyframes) => write!(
                out,
                r#" keyTimes="{}" dur="{}s""#,
                self.key_times(keyframes),
                self.period
            ),
        }
        .expect("writing to a String");
        out.push_str(r#" repeatCount="indefinite""#);
    }

    /// The time `frames` frames take, in seconds.
    fn seconds_of(&self, frames: usize) -> f64 {
        self.period * frames as f64 / self.frames() as f64
    }

    /// The frames an animation of an element seen only between the frames
    /// where `visible` is `true`, one for each frame and the next, needs to
    /// go through.
    pub(crate) fn frames_seen(&self, visible: &[bool]) -> Frames {
        let count = self.frames();
        let starts: Vec<usize> = (0..count)
            .filter(|&k| visible[k] && !visible[(k + count - 1) % count])
            .collect();
        // NOTE: Seen all along, or in one stretch of the turn. The window
        // is the stretch stretched to the next length that repeats a whole
        // number of times in the turn, if the frames that adds take less
        // room than the key times of the frames seen would
        match starts.as_slice() {
            [] if visible.iter().all(|&v| v) => return Frames::All,
            [start] => {
                let seen = (0..count)
                    .take_while(|i| visible[(start + i) % count])
                    .count();
                let length = (seen..=count)
                    .find(|&length| count.is_multiple_of(length))
                    .unwrap_or(count);
                if length - seen <= seen / 3 {
                    return Frames::Window {
                        start: *start,
                        length,
                    };
                }
            }
            _ => {}
        }
        Frames::Picked(
            (0..=count)
                .filter(|&k| {
                    k == 0
                        || k == count
                        || visible[k - 1]
                        || visible.get(k).copied().unwrap_or(false)
                })
                .collect(),
        )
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
        {
            let mut x_numbers = CompactNumbers::new(&mut xs, MOVING.decimals());
            let mut y_numbers = CompactNumbers::new(&mut ys, MOVING.decimals());
            for (k, camera) in self.cameras.iter().enumerate() {
                if k > 0 {
                    x_numbers.separator(';');
                    y_numbers.separator(';');
                }
                let (x, y) = at(camera);
                x_numbers.number(MOVING.steps_of(x));
                y_numbers.number(MOVING.steps_of(y));
            }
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
            animation: crate::projection::Animation::Smil,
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

    /// The turn of a view from `azimuth`, in `frames` frames.
    fn turn_from(azimuth: f64, frames: usize) -> Turn {
        let mut p = projection(Some(Rotation {
            period: 12.0,
            frames,
        }));
        p.view.azimuth = azimuth;
        p.turn().unwrap()
    }

    /// Whether each frame and the next are in the quarter turn of azimuths
    /// from `from` degrees.
    fn in_quarter(turn: &Turn, from: f64) -> Vec<bool> {
        (0..turn.frames())
            .map(|k| {
                let azimuth = turn.azimuth_at(k as f64 + 0.5).rem_euclid(360.0);
                (azimuth - from).rem_euclid(360.0) < 90.0
            })
            .collect()
    }

    #[test]
    fn moves_through_the_window_seen_only() {
        // NOTE: From -60 degrees, 5 degrees a frame, the quarter from 0
        // degrees is seen from frame 12 to 30, and from 270 degrees across
        // the end of the turn
        let turn = turn_from(-60.0, 72);
        let frames = turn.frames_seen(&in_quarter(&turn, 0.0));
        assert_eq!(
            frames,
            Frames::Window {
                start: 12,
                length: 18
            }
        );
        let mut out = String::new();
        turn.write_timing(&mut out, &frames);
        assert_eq!(out, r#" dur="3s" begin="-1s" repeatCount="indefinite""#);
        let across = turn.frames_seen(&in_quarter(&turn, 270.0));
        assert_eq!(
            across,
            Frames::Window {
                start: 66,
                length: 18
            }
        );
        assert_eq!(turn.frame_numbers(&across).count(), 19);
        assert_eq!(turn.frame_numbers(&across).nth(6), Some(0));
    }

    #[test]
    fn starts_a_window_between_milliseconds() {
        let turn = turn_from(-63.0, 72);
        let frames = turn.frames_seen(&in_quarter(&turn, 0.0));
        assert_eq!(
            frames,
            Frames::Window {
                start: 13,
                length: 18
            }
        );
        let mut out = String::new();
        turn.write_timing(&mut out, &frames);
        assert_eq!(
            out,
            r#" dur="3s" begin="-0.833333s" repeatCount="indefinite""#
        );
    }

    #[test]
    fn falls_back_to_key_times_without_a_window_that_repeats() {
        // NOTE: The windows of 70 frames are 17 or 18 frames long, and the
        // shortest length over them that divides 70 is 35
        let turn = turn_from(-60.0, 70);
        let frames = turn.frames_seen(&in_quarter(&turn, 0.0));
        assert!(matches!(frames, Frames::Picked(_)), "{frames:?}");
        let mut out = String::new();
        turn.write_timing(&mut out, &frames);
        assert!(out.contains("keyTimes"));
        assert_eq!(turn.frames_seen(&vec![true; turn.frames()]), Frames::All);
    }

    #[test]
    fn stretches_a_window_to_repeat_in_the_turn() {
        // NOTE: 19 frames seen of 72 repeat over 24
        let turn = turn_from(-60.0, 72);
        let visible: Vec<bool> = (0..72).map(|k| (10..29).contains(&k)).collect();
        assert_eq!(
            turn.frames_seen(&visible),
            Frames::Window {
                start: 10,
                length: 24
            }
        );
    }
}
