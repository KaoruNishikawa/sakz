//! Mapping from data coordinates to pixel coordinates.

use std::str::FromStr;

use crate::error::{Error, Result};

/// A rectangle in pixel coordinates. `y` grows downward, as in SVG.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rectangle {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl Rectangle {
    pub fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    pub fn right(&self) -> f64 {
        self.x + self.width
    }

    pub fn bottom(&self) -> f64 {
        self.y + self.height
    }

    pub fn contains(&self, x: f64, y: f64) -> bool {
        x >= self.x && x <= self.right() && y >= self.y && y <= self.bottom()
    }

    pub fn intersects(&self, other: &Rectangle) -> bool {
        self.x < other.right()
            && other.x < self.right()
            && self.y < other.bottom()
            && other.y < self.bottom()
    }

    /// The area in both rectangles, with no width or height if there is none.
    pub fn intersection(&self, other: &Rectangle) -> Rectangle {
        let (x, y) = (self.x.max(other.x), self.y.max(other.y));
        let right = self.right().min(other.right()).max(x);
        let bottom = self.bottom().min(other.bottom()).max(y);
        Rectangle::new(x, y, right - x, bottom - y)
    }
}

/// How data values are laid out along an axis.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Scale {
    #[default]
    Linear,
    /// Base-10 logarithmic scale. Values `<= 0` cannot be shown.
    Log,
}

impl Scale {
    /// Map a data value to the linear space the axis is drawn in.
    pub fn forward(&self, v: f64) -> f64 {
        match self {
            Scale::Linear => v,
            Scale::Log => v.log10(),
        }
    }

    /// Inverse of [`Scale::forward`].
    pub fn inverse(&self, v: f64) -> f64 {
        match self {
            Scale::Linear => v,
            Scale::Log => 10f64.powf(v),
        }
    }

    /// Whether `v` can be shown on this scale.
    pub fn is_valid(&self, v: f64) -> bool {
        match self {
            Scale::Linear => v.is_finite(),
            Scale::Log => v.is_finite() && v > 0.0,
        }
    }
}

impl FromStr for Scale {
    type Err = Error;

    /// Parse a matplotlib scale name: `"linear"` or `"log"`.
    fn from_str(s: &str) -> Result<Self> {
        match s {
            "linear" => Ok(Scale::Linear),
            "log" => Ok(Scale::Log),
            _ => Err(Error::InvalidArgument(format!(
                "'{s}' is not a valid scale; use 'linear' or 'log'"
            ))),
        }
    }
}

/// An interval on one axis, `(min, max)`.
pub type Interval = (f64, f64);

/// The extent of some data, in data coordinates.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DataLimits {
    pub x: Interval,
    pub y: Interval,
    /// `None` for 2D data.
    pub z: Option<Interval>,
}

impl DataLimits {
    /// The limits of the 2D points that can be shown on the x and y scales,
    /// or `None` if there are no such points.
    pub fn from_points(
        points: impl IntoIterator<Item = (f64, f64)>,
        scales: [Scale; 3],
    ) -> Option<Self> {
        points
            .into_iter()
            .filter(|(x, y)| scales[0].is_valid(*x) && scales[1].is_valid(*y))
            .map(|(x, y)| Self {
                x: (x, x),
                y: (y, y),
                z: None,
            })
            .reduce(|a, b| a.union(&b))
    }

    /// The limits of the 3D points that can be shown on the scales, or
    /// `None` if there are no such points.
    pub fn from_points_3d(
        points: impl IntoIterator<Item = (f64, f64, f64)>,
        scales: [Scale; 3],
    ) -> Option<Self> {
        points
            .into_iter()
            .filter(|(x, y, z)| {
                scales[0].is_valid(*x) && scales[1].is_valid(*y) && scales[2].is_valid(*z)
            })
            .map(|(x, y, z)| Self {
                x: (x, x),
                y: (y, y),
                z: Some((z, z)),
            })
            .reduce(|a, b| a.union(&b))
    }

    pub fn union(&self, other: &Self) -> Self {
        let span = |a: Interval, b: Interval| (a.0.min(b.0), a.1.max(b.1));
        Self {
            x: span(self.x, other.x),
            y: span(self.y, other.y),
            z: match (self.z, other.z) {
                (Some(a), Some(b)) => Some(span(a, b)),
                (a, b) => a.or(b),
            },
        }
    }
}

/// Maps data coordinates into a pixel rectangle.
///
/// The view limits may be reversed (`min > max`) to invert an axis.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Transform {
    pub rectangle: Rectangle,
    pub x_limits: Interval,
    pub y_limits: Interval,
    pub x_scale: Scale,
    pub y_scale: Scale,
}

impl Transform {
    pub fn x(&self, x: f64) -> f64 {
        let (lo, hi) = (
            self.x_scale.forward(self.x_limits.0),
            self.x_scale.forward(self.x_limits.1),
        );
        self.rectangle.x + (self.x_scale.forward(x) - lo) / (hi - lo) * self.rectangle.width
    }

    pub fn y(&self, y: f64) -> f64 {
        let (lo, hi) = (
            self.y_scale.forward(self.y_limits.0),
            self.y_scale.forward(self.y_limits.1),
        );
        // NOTE: Pixel y grows downward, data y grows upward
        self.rectangle.bottom() - (self.y_scale.forward(y) - lo) / (hi - lo) * self.rectangle.height
    }

    /// The pixel position of a data point, or `None` if the point cannot be
    /// shown on the axes' scales, such as a NaN or a negative value on a log axis.
    pub fn apply(&self, x: f64, y: f64) -> Option<(f64, f64)> {
        if self.x_scale.is_valid(x) && self.y_scale.is_valid(y) {
            Some((self.x(x), self.y(y)))
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn transform(x_scale: Scale) -> Transform {
        Transform {
            rectangle: Rectangle::new(10.0, 20.0, 100.0, 50.0),
            x_limits: if x_scale == Scale::Log {
                (1.0, 100.0)
            } else {
                (0.0, 10.0)
            },
            y_limits: (0.0, 5.0),
            x_scale,
            y_scale: Scale::Linear,
        }
    }

    #[test]
    fn maps_corners_with_y_flipped() {
        let t = transform(Scale::Linear);
        assert_eq!(t.apply(0.0, 0.0), Some((10.0, 70.0)));
        assert_eq!(t.apply(10.0, 5.0), Some((110.0, 20.0)));
    }

    #[test]
    fn maps_log_scale() {
        let t = transform(Scale::Log);
        assert_eq!(t.apply(10.0, 0.0), Some((60.0, 70.0)));
        assert_eq!(t.apply(-1.0, 0.0), None);
    }

    #[test]
    fn skips_invalid_points_in_limits() {
        let points = [(1.0, 2.0), (f64::NAN, 0.0), (-3.0, 4.0)];
        let scales = [Scale::Log, Scale::Linear, Scale::Linear];
        let limits = DataLimits::from_points(points, scales).unwrap();
        assert_eq!(limits.x, (1.0, 1.0));
        assert_eq!(limits.y, (2.0, 2.0));
    }
}
