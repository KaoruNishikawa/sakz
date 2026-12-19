//! Things that are drawn inside axes.
//!
//! Every plot type implements [`Artist`], so that [`Axes`](crate::Axes) can
//! lay out, scale and draw it without knowing what it is. To add a new plot
//! type, implement [`Artist`] and add a method that creates it on
//! [`Axes`](crate::Axes).

mod scatter;

use std::any::Any;

use svg::node::element::Group;

use crate::transform::{DataLimits, Scale, Transform};

pub use scatter::Scatter;

/// What an artist needs to know to draw itself.
pub struct RenderContext<'a> {
    /// Maps data coordinates into the axes area, in pixels.
    pub transform: &'a Transform,
    /// Pixels per inch. Sizes given in points are converted with this.
    pub dpi: f64,
}

impl RenderContext<'_> {
    /// Convert a length in points (1/72 inch) to pixels.
    pub fn points_to_px(&self, points: f64) -> f64 {
        points * self.dpi / 72.0
    }
}

/// Something that can be drawn inside [`Axes`](crate::Axes).
pub trait Artist: Any {
    /// The extent of the data this artist shows, used to autoscale the axes.
    /// Points that cannot be shown on the given scales must be left out.
    fn data_limits(&self, xscale: Scale, yscale: Scale) -> Option<DataLimits>;

    /// Draw the artist as an SVG group, in pixel coordinates.
    fn render(&self, ctx: &RenderContext) -> Group;

    /// Artists with a lower zorder are drawn first, under the others.
    fn zorder(&self) -> f64 {
        1.0
    }

    /// The label shown for this artist in the legend, if any.
    fn label(&self) -> Option<&str> {
        None
    }

    /// The sample of this artist drawn next to its label in the legend,
    /// centered at `center`, in pixels.
    fn legend_handle(&self, _ctx: &RenderContext, _center: (f64, f64)) -> Option<Group> {
        None
    }

    /// Pixel positions of the data, which the legend tries not to cover.
    fn display_points(&self, _transform: &Transform) -> Vec<(f64, f64)> {
        Vec::new()
    }
}

/// Round a pixel value, to keep SVG output small.
pub(crate) fn px(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}
