//! Things that are drawn inside axes.
//!
//! Every plot type implements [`Artist`], so that [`Axes`](crate::Axes) can
//! lay out, scale and draw it without knowing what it is. To add a new plot
//! type, implement [`Artist`] and add a method that creates it on
//! [`Axes`](crate::Axes).

mod bar;
mod bar3d;
mod blocks;
mod boxplot;
mod boxplot3d;
mod contour;
mod contour3d;
mod contouring;
pub mod drawing;
pub(crate) mod grid3d;
mod heatmap;
mod heatmap3d;
mod histogram;
mod histogram3d;
mod line;
mod mesh;
mod points;
mod scatter;
mod surface;

use std::any::Any;

use svg::node::element::Group;
use svg::Node;

use crate::projection::Projection3D;
use crate::style::{Color, ColorMapping};
use crate::transform::{DataLimits, Interval, Scale, Transform};

pub use bar::{Bar, BarOrientation};
pub use bar3d::{Bar3D, BarColor};
pub use boxplot::{BoxPlot, BoxStatistics, Whiskers};
pub use boxplot3d::BoxPlot3D;
pub use contour::{Contour, ContourColor, ContourStyle, Levels};
pub use contour3d::Contour3D;
pub use drawing::Drawing;
pub use heatmap::Heatmap;
pub use heatmap3d::Heatmap3D;
pub use histogram::{Bins, Histogram, HistogramStyle, Statistic};
pub use histogram3d::Histogram3D;
pub use line::Line;
pub use mesh::Mesh;
pub use scatter::{EdgeColor, FaceColor, Scatter};
pub use surface::{Surface, SurfaceColor};

/// What a figure is drawn for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    /// SVG or PDF, which stay vector.
    Vector,
    /// A raster image, of one pixel per SVG unit. Artists may then draw many
    /// marks straight into pixels.
    Raster,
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
    /// Unique in the document: ids the artist gives its elements start with it.
    pub id: &'a str,
}

impl RenderContext<'_> {
    /// Convert a length in points (1/72 inch) to pixels.
    pub fn points_to_pixels(&self, points: f64) -> f64 {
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

    /// Values of x, y and z that autoscaling does not pad past, such as the
    /// base of bars: an axis whose data starts or ends at one of them starts
    /// or ends exactly there.
    fn sticky_edges(&self) -> [Vec<f64>; 3] {
        Default::default()
    }
}

/// The lowest and highest of `values` that can be shown on `scale`, or
/// `None` if there are none.
pub(crate) fn span(values: &mut dyn Iterator<Item = f64>, scale: Scale) -> Option<Interval> {
    values.filter(|v| scale.is_valid(*v)).fold(None, |span, v| {
        Some(span.map_or((v, v), |(lo, hi): Interval| (lo.min(v), hi.max(v))))
    })
}

/// Paint `attribute`, `"fill"` or `"stroke"`, of an element with `color`,
/// with its opacity if it is not opaque.
pub(crate) fn paint<N: Node>(mut node: N, attribute: &str, color: Color) -> N {
    node.assign(attribute, color.to_hex_rgb());
    if color.a < 1.0 {
        node.assign(format!("{attribute}-opacity"), color.a);
    }
    node
}

/// Write the attributes of [`paint`] to `out`, as markup.
pub(crate) fn write_paint(out: &mut String, attribute: &str, color: Color) {
    use std::fmt::Write;

    let [r, g, b] = color.rgb8();
    write!(out, r##" {attribute}="#{r:02x}{g:02x}{b:02x}""##).expect("writing to a String");
    if color.a < 1.0 {
        write!(out, r#" {attribute}-opacity="{}""#, color.a).expect("writing to a String");
    }
}

/// SVG path data of polylines through the points of each run, in pixels.
pub(crate) fn polyline_d<R, P>(runs: R) -> String
where
    R: IntoIterator<Item = P>,
    P: IntoIterator<Item = (f64, f64)>,
{
    let mut d = String::new();
    write_polyline_d(&mut d, runs);
    d
}

/// Write the path data of [`polyline_d`] to `out`.
pub(crate) fn write_polyline_d<R, P>(out: &mut String, runs: R)
where
    R: IntoIterator<Item = P>,
    P: IntoIterator<Item = (f64, f64)>,
{
    use std::fmt::Write;

    for run in runs {
        for (i, (x, y)) in run.into_iter().enumerate() {
            let command = if i == 0 { 'M' } else { 'L' };
            write!(out, "{command}{} {}", px(x), px(y)).expect("writing to a String");
        }
    }
}

/// Round a pixel value to hundredths, to keep SVG output small.
pub(crate) fn px(v: f64) -> Pixels {
    Pixels(v)
}

/// A pixel value written rounded to hundredths, as `12.5` or `-3.07`.
///
/// Rounded values are written from integers: formatting floats in their
/// shortest form takes most of the time spent writing large SVGs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Pixels(f64);

impl std::fmt::Display for Pixels {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let hundredths = (self.0 * 100.0).round();
        // NOTE: Beyond this, values are not whole numbers of hundredths in
        // an i64; such values are off the image anyway
        if !hundredths.is_finite() || hundredths.abs() >= 1e15 {
            return write!(f, "{}", hundredths / 100.0);
        }
        let hundredths = hundredths as i64;
        let sign = if hundredths < 0 { "-" } else { "" };
        let (whole, fraction) = (hundredths.abs() / 100, hundredths.abs() % 100);
        match fraction {
            0 => write!(f, "{sign}{whole}"),
            _ if fraction % 10 == 0 => write!(f, "{sign}{whole}.{}", fraction / 10),
            _ => write!(f, "{sign}{whole}.{fraction:02}"),
        }
    }
}

impl From<Pixels> for svg::node::Value {
    fn from(pixels: Pixels) -> Self {
        pixels.to_string().into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_pixels_as_rounded_values() {
        for (value, text) in [
            (0.0, "0"),
            (-0.001, "0"),
            (12.5, "12.5"),
            (3.0749, "3.07"),
            (-3.075, "-3.08"),
            (0.1, "0.1"),
            (100.0, "100"),
            (-0.5, "-0.5"),
            (f64::NAN, "NaN"),
        ] {
            assert_eq!(px(value).to_string(), text, "{value}");
        }
        // NOTE: The same text as the shortest form of the rounded value
        for i in -2000..2000 {
            let v = i as f64 * 0.137;
            let rounded = (v * 100.0).round() / 100.0 + 0.0;
            assert_eq!(px(v).to_string(), rounded.to_string(), "{v}");
        }
    }
}
