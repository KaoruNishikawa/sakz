//! Things that are drawn inside axes.
//!
//! Every plot type implements [`Artist`], so that [`Axes`](crate::Axes) can
//! lay out, scale and draw it without knowing what it is. To add a new plot
//! type, implement [`Artist`] and add a method that creates it on
//! [`Axes`](crate::Axes).

pub mod drawing;
mod line;
mod scatter;

use std::any::Any;

use svg::node::element::Group;

use crate::projection::Projection3D;
use crate::style::ColorMapping;
use crate::transform::{DataLimits, Scale, Transform};

pub use drawing::Drawing;
pub use line::Line;
pub use scatter::{EdgeColor, FaceColor, Scatter};

/// What a figure is drawn for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    /// SVG or PDF, which stay vector.
    Vector,
    /// A raster image of `width` by `height` pixels, one per SVG unit.
    /// Artists may then draw many marks straight into pixels.
    Raster { width: u32, height: u32 },
}

/// What an artist needs to know to draw itself.
pub struct RenderContext<'a> {
    /// Maps data coordinates into the axes area, in pixels.
    pub transform: &'a Transform,
    /// Pixels per inch. Sizes given in points are converted with this.
    pub dpi: f64,
    /// Set when the axes are 3D. Artists then draw through it instead of
    /// `transform`, with 2D data placed at `z = 0`.
    pub projection: Option<&'a Projection3D>,
    pub target: Target,
}

impl RenderContext<'_> {
    /// Convert a length in points (1/72 inch) to pixels.
    pub fn points_to_px(&self, points: f64) -> f64 {
        points * self.dpi / 72.0
    }
}

/// Something that can be drawn inside [`Axes`](crate::Axes).
///
/// Artists are `Send + Sync`, so figures can be shared between threads.
pub trait Artist: Any + Send + Sync {
    /// The extent of the data this artist shows, used to autoscale the axes.
    /// Points that cannot be shown on the x, y and z scales must be left
    /// out. Giving z limits makes the axes 3D.
    fn data_limits(&self, scales: [Scale; 3]) -> Option<DataLimits>;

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
    /// centered at `center` and at most `length` wide, in pixels.
    fn legend_handle(
        &self,
        _ctx: &RenderContext,
        _center: (f64, f64),
        _length: f64,
    ) -> Option<Group> {
        None
    }

    /// Pixel positions of the data, which the legend tries not to cover.
    fn display_points(&self, _ctx: &RenderContext) -> Vec<(f64, f64)> {
        Vec::new()
    }

    /// How the artist maps values to colors, if it does, for a colorbar.
    fn color_mapping(&self) -> Option<ColorMapping> {
        None
    }
}

/// SVG path data of polylines through the points of each run, in pixels.
pub(crate) fn polyline_d<R, P>(runs: R) -> String
where
    R: IntoIterator<Item = P>,
    P: IntoIterator<Item = (f64, f64)>,
{
    use std::fmt::Write;

    let mut d = String::new();
    for run in runs {
        for (i, (x, y)) in run.into_iter().enumerate() {
            let command = if i == 0 { 'M' } else { 'L' };
            write!(d, "{command}{} {}", px(x), px(y)).expect("writing to a String");
        }
    }
    d
}

/// Round a pixel value, to keep SVG output small.
pub(crate) fn px(v: f64) -> f64 {
    let rounded = (v * 100.0).round() / 100.0;
    // NOTE: Adding zero turns -0 into 0, which would print as "-0"
    rounded + 0.0
}
