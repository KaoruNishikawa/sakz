//! Mapping from data coordinates to pixel coordinates.

/// A rectangle in pixel coordinates. `y` grows downward, as in SVG.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl Rect {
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

    pub fn intersects(&self, other: &Rect) -> bool {
        self.x < other.right()
            && other.x < self.right()
            && self.y < other.bottom()
            && other.y < self.bottom()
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

/// An interval on one axis, `(min, max)`.
pub type Interval = (f64, f64);

/// The extent of some data, in data coordinates.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DataLimits {
    pub x: Interval,
    pub y: Interval,
}

impl DataLimits {
    /// The limits of the points that can be shown on the given scales, or
    /// `None` if there are no such points.
    pub fn from_points(
        points: impl IntoIterator<Item = (f64, f64)>,
        xscale: Scale,
        yscale: Scale,
    ) -> Option<Self> {
        let mut limits: Option<Self> = None;
        for (x, y) in points {
            if !(xscale.is_valid(x) && yscale.is_valid(y)) {
                continue;
            }
            let point = Self {
                x: (x, x),
                y: (y, y),
            };
            limits = Some(match limits {
                Some(l) => l.union(&point),
                None => point,
            });
        }
        limits
    }

    pub fn union(&self, other: &Self) -> Self {
        Self {
            x: (self.x.0.min(other.x.0), self.x.1.max(other.x.1)),
            y: (self.y.0.min(other.y.0), self.y.1.max(other.y.1)),
        }
    }
}

/// Maps data coordinates into a pixel rectangle.
///
/// The view limits may be reversed (`min > max`) to invert an axis.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Transform {
    pub rect: Rect,
    pub xlim: Interval,
    pub ylim: Interval,
    pub xscale: Scale,
    pub yscale: Scale,
}

impl Transform {
    pub fn x(&self, x: f64) -> f64 {
        let (lo, hi) = (
            self.xscale.forward(self.xlim.0),
            self.xscale.forward(self.xlim.1),
        );
        self.rect.x + (self.xscale.forward(x) - lo) / (hi - lo) * self.rect.width
    }

    pub fn y(&self, y: f64) -> f64 {
        let (lo, hi) = (
            self.yscale.forward(self.ylim.0),
            self.yscale.forward(self.ylim.1),
        );
        // NOTE: Pixel y grows downward, data y grows upward
        self.rect.bottom() - (self.yscale.forward(y) - lo) / (hi - lo) * self.rect.height
    }

    /// The pixel position of a data point, or `None` if the point cannot be
    /// shown on the axes' scales, such as a NaN or a negative value on a log axis.
    pub fn apply(&self, x: f64, y: f64) -> Option<(f64, f64)> {
        if self.xscale.is_valid(x) && self.yscale.is_valid(y) {
            Some((self.x(x), self.y(y)))
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn transform(xscale: Scale) -> Transform {
        Transform {
            rect: Rect::new(10.0, 20.0, 100.0, 50.0),
            xlim: if xscale == Scale::Log {
                (1.0, 100.0)
            } else {
                (0.0, 10.0)
            },
            ylim: (0.0, 5.0),
            xscale,
            yscale: Scale::Linear,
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
        let limits = DataLimits::from_points(points, Scale::Log, Scale::Linear).unwrap();
        assert_eq!(limits.x, (1.0, 1.0));
        assert_eq!(limits.y, (2.0, 2.0));
    }
}
