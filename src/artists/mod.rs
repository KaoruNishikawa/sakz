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
mod quiver;
mod scatter;
mod streamlines;
mod streamplot;
mod surface;
mod vectors;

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
pub use drawing::{Drawing, FigureInset};
pub use heatmap::Heatmap;
pub use heatmap3d::Heatmap3D;
pub use histogram::{Bins, Histogram, HistogramStyle, Statistic};
pub use histogram3d::Histogram3D;
pub use line::Line;
pub use mesh::Mesh;
pub use quiver::{Quiver, Quiver3D};
pub use scatter::{EdgeColor, FaceColor, Scatter};
pub use streamplot::{Streamplot, Streamplot3D};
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
/// Artists are `Send + Sync`, so figures can be shared between threads, and
/// `Clone`, so that they can be copied, as into a drawing by
/// [`Drawing::add_figure`].
pub trait Artist: Any + Send + Sync + CloneArtist {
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

/// Copies an artist behind a `Box<dyn Artist>`. Every artist that is
/// `Clone` has it.
pub trait CloneArtist {
    fn clone_artist(&self) -> Box<dyn Artist>;
}

impl<T: Artist + Clone> CloneArtist for T {
    fn clone_artist(&self) -> Box<dyn Artist> {
        Box::new(self.clone())
    }
}

impl Clone for Box<dyn Artist> {
    fn clone(&self) -> Self {
        self.clone_artist()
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

/// How finely positions in compact path data are written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Precision {
    /// To a tenth of a pixel, for positions that move, where finer steps do
    /// not show.
    Tenths,
    /// To a hundredth of a pixel.
    Hundredths,
}

impl Precision {
    /// Steps per pixel.
    fn steps(self) -> f64 {
        match self {
            Precision::Tenths => 10.0,
            Precision::Hundredths => 100.0,
        }
    }

    /// `v` in steps of this precision.
    pub(crate) fn steps_of(self, v: f64) -> i64 {
        (v * self.steps()).round() as i64
    }

    pub(crate) fn decimals(self) -> usize {
        match self {
            Precision::Tenths => 1,
            Precision::Hundredths => 2,
        }
    }
}

/// A run of points of a path, with whether it ends where it starts; its
/// last point is then left out, and the path closed back to the first.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Run<T> {
    pub points: Vec<T>,
    pub closed: bool,
}

/// `runs` as [`Run`]s, each closed if it ends where it starts. With `join`,
/// a run that starts where the one before ends goes on from it, which is
/// right for lines but changes what a fill covers.
///
/// Decided on the points themselves, not on where they are drawn, so that
/// paths of the same runs have the same commands in every frame.
pub(crate) fn tidy_runs<T, R>(runs: &[R], join: bool) -> Vec<Run<T>>
where
    T: PartialEq + Copy,
    R: AsRef<[T]>,
{
    let mut out: Vec<Run<T>> = Vec::new();
    for run in runs {
        let run = run.as_ref();
        let Some(first) = run.first() else {
            continue;
        };
        match out.last_mut() {
            Some(last) if join && last.points.last() == Some(first) => {
                last.points.extend_from_slice(&run[1..]);
            }
            _ => out.push(Run {
                points: run.to_vec(),
                closed: false,
            }),
        }
    }
    for run in &mut out {
        if run.points.len() > 2 && run.points.first() == run.points.last() {
            run.points.pop();
            run.closed = true;
        }
    }
    out
}

/// Write the path data of [`polyline_d`] to `out` as compactly as SVG
/// allows, rounded to `precision`: each run is a relative move followed by
/// implicit relative lines, closed if the run says so, and numbers are apart
/// only where they would run together, as in `m10.5 20 3-1.5.5.2z`.
///
/// The steps are taken between rounded positions, so that rounding does not
/// add up along a run.
pub(crate) fn write_compact_d<R, P>(out: &mut String, runs: R, precision: Precision)
where
    R: IntoIterator<Item = (bool, P)>,
    P: IntoIterator<Item = (f64, f64)>,
{
    let mut numbers = CompactNumbers::new(out, precision.decimals());
    // NOTE: The first move is from the origin, as a relative move at the
    // start of path data is taken as absolute
    let mut at = (0_i64, 0_i64);
    for (closed, run) in runs {
        let mut start = at;
        for (i, (x, y)) in run.into_iter().enumerate() {
            let rounded = (precision.steps_of(x), precision.steps_of(y));
            if i == 0 {
                numbers.command('m');
                start = rounded;
            }
            numbers.number(rounded.0 - at.0);
            numbers.number(rounded.1 - at.1);
            at = rounded;
        }
        if closed {
            // NOTE: Closing goes back to where the run started
            numbers.command('z');
            at = start;
        }
    }
}

/// Writes numbers, counted in steps of `10^-decimals`, with separators only
/// where needed.
pub(crate) struct CompactNumbers<'a> {
    out: &'a mut String,
    decimals: usize,
    /// Whether the last thing written was a number, and if so, whether it has
    /// a decimal point.
    last: Option<bool>,
}

impl<'a> CompactNumbers<'a> {
    pub(crate) fn new(out: &'a mut String, decimals: usize) -> Self {
        Self {
            out,
            decimals,
            last: None,
        }
    }

    pub(crate) fn command(&mut self, command: char) {
        self.out.push(command);
        self.last = None;
    }

    /// Write `steps` steps, as `-1.5`, `.25` or `3`.
    pub(crate) fn number(&mut self, steps: i64) {
        let scale = 10_i64.pow(self.decimals as u32);
        let (whole, mut fraction) = (steps.abs() / scale, steps.abs() % scale);
        let mut digits = self.decimals;
        while fraction != 0 && fraction % 10 == 0 {
            fraction /= 10;
            digits -= 1;
        }
        let has_dot = fraction != 0;
        let starts_with_dot = has_dot && whole == 0 && steps >= 0;
        // NOTE: A minus sign ends the number before it, and so does a second
        // decimal point
        let apart = match self.last {
            None => false,
            Some(_) if steps < 0 => false,
            Some(last_has_dot) => !(last_has_dot && starts_with_dot),
        };
        if apart {
            self.out.push(' ');
        }
        if steps < 0 {
            self.out.push('-');
        }
        use std::fmt::Write;
        if whole != 0 || !has_dot {
            write!(self.out, "{whole}").expect("writing to a String");
        }
        if has_dot {
            write!(self.out, ".{fraction:0digits$}").expect("writing to a String");
        }
        self.last = Some(has_dot);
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
    fn writes_compact_path_data() {
        let mut d = String::new();
        let runs = [
            vec![(10.5, 20.0), (13.5, 18.5), (14.0, 18.7)],
            vec![(14.04, 18.66), (4.0, 0.0)],
        ];
        write_compact_d(&mut d, runs.map(|run| (false, run)), Precision::Tenths);
        // NOTE: Each run a relative move, then lines from point to point,
        // the second run from the end of the first
        assert_eq!(d, "m10.5 20 3-1.5.5.2m0 0-10-18.7");
        let mut d = String::new();
        write_compact_d(
            &mut d,
            [(false, [(0.25, -0.5), (0.3, 0.0)])],
            Precision::Hundredths,
        );
        assert_eq!(d, "m.25-.5.05.5");
        // NOTE: After a close, the next run moves from where the last started
        let mut d = String::new();
        let runs = [
            (true, vec![(1.0, 1.0), (2.0, 1.0), (2.0, 2.0)]),
            (false, vec![(3.0, 3.0), (4.0, 3.0)]),
        ];
        write_compact_d(&mut d, runs, Precision::Tenths);
        assert_eq!(d, "m1 1 1 0 0 1zm2 2 1 0");
    }

    #[test]
    fn does_not_add_up_rounding_along_a_run() {
        let mut d = String::new();
        let run: Vec<(f64, f64)> = (0..1000).map(|i| (i as f64 * 0.04, 0.0)).collect();
        write_compact_d(&mut d, [(false, run)], Precision::Tenths);
        let mut x = 0.0;
        for number in d.trim_start_matches('m').split([' ', 'm']).step_by(2) {
            x += number.parse::<f64>().unwrap();
        }
        assert!((x - 39.96).abs() < 0.06, "{x}");
    }

    #[test]
    fn tidies_runs() {
        let square = vec![(0, 0), (1, 0), (1, 1), (0, 0)];
        let tidied = tidy_runs(&[square.clone(), vec![(0, 0), (5, 5)]], false);
        assert_eq!(
            tidied,
            [
                Run {
                    points: vec![(0, 0), (1, 0), (1, 1)],
                    closed: true
                },
                Run {
                    points: vec![(0, 0), (5, 5)],
                    closed: false
                }
            ]
        );
        // NOTE: Joined into one run, which then does not end where it starts
        let joined = tidy_runs(&[square, vec![(0, 0), (5, 5)]], true);
        assert_eq!(
            joined,
            [Run {
                points: vec![(0, 0), (1, 0), (1, 1), (0, 0), (5, 5)],
                closed: false
            }]
        );
        // NOTE: A line there and back is not closed
        let back = tidy_runs(&[vec![(0, 0), (0, 0)]], false);
        assert!(!back[0].closed);
    }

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
