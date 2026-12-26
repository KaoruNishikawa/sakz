//! Orthographic projection of 3D data, optionally rotating with CSS animation.

use crate::spin::Spin;
use crate::transform::{Interval, Rectangle, Scale};

/// A point in data coordinates.
pub type Point3 = (f64, f64, f64);

/// Share of the axes area the box may take; the rest is for tick and axis labels.
const ROOM_FOR_LABELS: f64 = 0.75;

/// A continuous rotation of the view around the vertical axis.
///
/// SVG output turns with CSS animation when viewed in a browser, and AVIF
/// output is an animated image of the turn. Other raster and PDF output
/// show the first frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rotation {
    /// Seconds per turn. Negative values turn clockwise, seen from above.
    pub period: f64,
    /// Frames per turn in AVIF output; SVG output turns smoothly, without
    /// frames.
    pub frames: usize,
}

impl Default for Rotation {
    fn default() -> Self {
        Self {
            period: 12.0,
            frames: 120,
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

impl View {
    /// The view at `moment`: a still one has turned as far as the rotation
    /// takes it by then.
    pub(crate) fn at(self, moment: Moment) -> View {
        match (moment, self.rotation) {
            (Moment::Still { seconds }, Some(rotation)) => View {
                azimuth: self.azimuth + 360.0 * seconds / rotation.period,
                rotation: None,
                ..self
            },
            _ => self,
        }
    }
}

/// When in the turn of their view 3D axes are drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Moment {
    /// Turning, as in SVG output.
    Turning,
    /// Still, `seconds` into the turn.
    Still { seconds: f64 },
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

    /// The turn drawn with CSS, or `None` without rotation, as for a view
    /// drawn still at a [`Moment`].
    pub(crate) fn spin(&self) -> Option<Spin> {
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
}
