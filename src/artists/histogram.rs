use std::fmt::Write;
use std::str::FromStr;

use svg::node::element::{Group, Path};

use super::bar::pixel;
use super::{paint, px, span, Artist, BarOrientation, RenderContext};
use crate::error::{Error, Result};
use crate::style::{Color, TAB10};
use crate::transform::{DataLimits, Interval, Scale, Transform};

/// How values are sorted into the bins of a [`Histogram`].
#[derive(Clone, Debug, PartialEq)]
pub enum Bins {
    /// `count` bins of the same width on `scale`, over the range of the
    /// data or the range given with [`Histogram::range`]. On a log scale,
    /// each bin spans the same factor, and values `<= 0` are left out.
    Count { count: usize, scale: Scale },
    /// Bins between consecutive edges, which must increase.
    Edges(Vec<f64>),
}

impl Default for Bins {
    fn default() -> Self {
        Self::Count {
            count: 10,
            scale: Scale::Linear,
        }
    }
}

impl Bins {
    /// Panic unless there are bins, with edges that increase.
    pub(super) fn check(&self) {
        match self {
            Bins::Count { count, .. } => assert!(*count > 0, "bins must have at least 1 bin"),
            Bins::Edges(edges) => {
                assert!(edges.len() >= 2, "bins must have at least 2 edges");
                assert!(
                    edges.iter().all(|e| e.is_finite()) && edges.windows(2).all(|w| w[0] < w[1]),
                    "the edges of bins must be finite and increase, got {edges:?}"
                );
            }
        }
    }

    /// The scale values must be valid on to be binned.
    pub(super) fn scale(&self) -> Scale {
        match self {
            Bins::Count { scale, .. } => *scale,
            Bins::Edges(_) => Scale::Linear,
        }
    }

    /// The edges of the bins: given, or spaced evenly on their scale over
    /// `range` or the span of `values`.
    ///
    /// # Panics
    ///
    /// Panics if the range cannot be shown on the scale.
    pub(super) fn edges(
        &self,
        range: Option<Interval>,
        values: impl Iterator<Item = f64>,
    ) -> Vec<f64> {
        let (count, scale) = match self {
            Bins::Count { count, scale } => (*count, *scale),
            Bins::Edges(edges) => return edges.clone(),
        };
        let (min, max) = range.unwrap_or_else(|| {
            span(&mut values.filter(|v| scale.is_valid(*v)), scale).unwrap_or(match scale {
                Scale::Linear => (0.0, 1.0),
                Scale::Log => (1.0, 10.0),
            })
        });
        assert!(
            scale.is_valid(min),
            "range must be shown on the scale of the bins, got ({min}, {max}) on {scale:?}"
        );
        if min == max {
            // NOTE: One value; a bin of 1 around it in scale space
            let center = scale.forward(min);
            let (lo, step) = (center - 0.5, 1.0 / count as f64);
            return (0..=count)
                .map(|i| scale.inverse(lo + step * i as f64))
                .collect();
        }
        let (lo, hi) = (scale.forward(min), scale.forward(max));
        let step = (hi - lo) / count as f64;
        // NOTE: The ends exactly at the range, so that its ends fall in the bins
        (0..=count)
            .map(|i| match i {
                0 => min,
                _ if i == count => max,
                _ => scale.inverse(lo + step * i as f64),
            })
            .collect()
    }
}

impl From<usize> for Bins {
    /// `count` bins of the same width.
    fn from(count: usize) -> Self {
        Self::Count {
            count,
            scale: Scale::Linear,
        }
    }
}

impl From<Vec<f64>> for Bins {
    fn from(edges: Vec<f64>) -> Self {
        Self::Edges(edges)
    }
}

impl<const N: usize> From<[f64; N]> for Bins {
    fn from(edges: [f64; N]) -> Self {
        Self::Edges(edges.to_vec())
    }
}

/// What the height of each bin of a [`Histogram`] shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Statistic {
    /// The number of values in the bin, or the sum of their weights.
    #[default]
    Count,
    /// The share of the values in the bin, so that the heights add up to 1.
    Fraction,
    /// The share of the values per unit of width, so that the area of the
    /// bars is 1, as an estimate of the probability density.
    Density,
}

impl FromStr for Statistic {
    type Err = Error;

    /// Parse `"count"`, `"fraction"` or `"density"`.
    fn from_str(s: &str) -> Result<Self> {
        match s {
            "count" => Ok(Self::Count),
            "fraction" => Ok(Self::Fraction),
            "density" => Ok(Self::Density),
            _ => Err(Error::InvalidArgument(format!(
                "'{s}' is not a valid statistic; use 'count', 'fraction' or 'density'"
            ))),
        }
    }
}

/// How a [`Histogram`] is drawn.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum HistogramStyle {
    /// A filled bar for each bin, with an outline of each if it has an edge
    /// color.
    #[default]
    Bars,
    /// One filled shape under the steps, with an outline around it all if it
    /// has an edge color.
    Filled,
    /// The outline of the steps alone, in the color of the histogram.
    Step,
}

impl FromStr for HistogramStyle {
    type Err = Error;

    /// Parse `"bars"`, `"filled"` or `"step"`.
    fn from_str(s: &str) -> Result<Self> {
        match s {
            "bars" => Ok(Self::Bars),
            "filled" => Ok(Self::Filled),
            "step" => Ok(Self::Step),
            _ => Err(Error::InvalidArgument(format!(
                "'{s}' is not a valid histogram style; use 'bars', 'filled' or 'step'"
            ))),
        }
    }
}

/// A histogram: values sorted into bins, with a bar for each bin as high as
/// the number of values in it.
///
/// Create it with [`Axes::histogram`](crate::Axes::histogram), then chain
/// setters:
///
/// ```
/// use sakz::{Bins, Scale, Statistic};
///
/// let mut fig = sakz::Figure::new();
/// let ax = &mut fig.subplots(1, 1)[0];
/// let hist = ax
///     .histogram(vec![1.0, 2.0, 2.5, 3.0, 10.0, 100.0])
///     .bins(Bins::Count { count: 4, scale: Scale::Log })
///     .statistic(Statistic::Fraction)
///     .edgecolor("white");
/// assert_eq!(hist.heights().len(), 4);
/// ```
///
/// Values that cannot be shown, such as NaN, and values outside the bins are
/// left out. Each bin holds the values from its lower edge up to its upper
/// one, and the last also those on its upper edge.
#[derive(Clone, Debug)]
pub struct Histogram {
    values: Vec<f64>,
    weights: Option<Vec<f64>>,
    bins: Bins,
    range: Option<Interval>,
    statistic: Statistic,
    cumulative: bool,
    /// Computed from the above whenever one of them changes.
    edges: Vec<f64>,
    heights: Vec<f64>,
    orientation: BarOrientation,
    style: HistogramStyle,
    bottom: f64,
    color: Color,
    edgecolor: Option<Color>,
    linewidth: f64,
    alpha: Option<f64>,
    label: Option<String>,
    zorder: f64,
}

impl Histogram {
    /// A histogram of `values`, in 10 bins of the same width.
    pub fn new(values: impl Into<Vec<f64>>) -> Self {
        let mut histogram = Self {
            values: values.into(),
            weights: None,
            bins: Bins::default(),
            range: None,
            statistic: Statistic::default(),
            cumulative: false,
            edges: Vec::new(),
            heights: Vec::new(),
            orientation: BarOrientation::Vertical,
            style: HistogramStyle::default(),
            bottom: 0.0,
            color: TAB10[0],
            edgecolor: None,
            linewidth: 1.0,
            alpha: None,
            label: None,
            zorder: 1.0,
        };
        histogram.count();
        histogram
    }

    /// The edges of the bins, one more than there are bins.
    pub fn edges(&self) -> &[f64] {
        &self.edges
    }

    /// The height of each bin, as set with [`Histogram::statistic`] and
    /// [`Histogram::cumulative`].
    pub fn heights(&self) -> &[f64] {
        &self.heights
    }

    /// The number of bins.
    pub fn len(&self) -> usize {
        self.heights.len()
    }

    pub fn is_empty(&self) -> bool {
        self.heights.is_empty()
    }

    /// How the values are sorted into bins: a number of bins of the same
    /// width, or their edges. Default 10 bins.
    ///
    /// # Panics
    ///
    /// Panics if there are no bins, or if the edges do not increase.
    pub fn bins(&mut self, bins: impl Into<Bins>) -> &mut Self {
        let bins = bins.into();
        bins.check();
        self.bins = bins;
        self.count();
        self
    }

    /// The lowest and highest values the bins cover, if they are given as a
    /// number of bins. Default: those of the data.
    ///
    /// # Panics
    ///
    /// Panics unless `min < max`, both finite.
    pub fn range(&mut self, min: f64, max: f64) -> &mut Self {
        self.range = Some(checked_range(min, max));
        self.count();
        self
    }

    /// The weight of each value, which it adds to its bin instead of 1.
    ///
    /// # Panics
    ///
    /// Panics unless there is a weight for each value.
    pub fn weights(&mut self, weights: impl Into<Vec<f64>>) -> &mut Self {
        let weights = weights.into();
        assert_eq!(
            weights.len(),
            self.values.len(),
            "weights must have one weight for each value, {}, got {}",
            self.values.len(),
            weights.len()
        );
        self.weights = Some(weights);
        self.count();
        self
    }

    /// What the heights show. Default [`Statistic::Count`].
    pub fn statistic(&mut self, statistic: Statistic) -> &mut Self {
        self.statistic = statistic;
        self.count();
        self
    }

    /// Make each bin hold all the values up to its upper edge. A cumulative
    /// [`Statistic::Density`] shows the fraction, which ends at 1. Default
    /// `false`.
    pub fn cumulative(&mut self, cumulative: bool) -> &mut Self {
        self.cumulative = cumulative;
        self.count();
        self
    }

    /// Which way the bars grow: upward from bins on x, or rightward from
    /// bins on y. Default [`BarOrientation::Vertical`].
    pub fn orientation(&mut self, orientation: BarOrientation) -> &mut Self {
        self.orientation = orientation;
        self
    }

    /// How the histogram is drawn. Default [`HistogramStyle::Bars`].
    pub fn style(&mut self, style: HistogramStyle) -> &mut Self {
        self.style = style;
        self
    }

    /// Where the bars start on the value axis. Default `0`.
    pub fn bottom(&mut self, bottom: f64) -> &mut Self {
        self.bottom = bottom;
        self
    }

    /// Fill color, or the color of the outline for [`HistogramStyle::Step`].
    pub fn color(&mut self, color: impl Into<Color>) -> &mut Self {
        self.color = color.into();
        self
    }

    /// Color of the outline of filled styles. Default: no outline.
    pub fn edgecolor(&mut self, color: impl Into<Color>) -> &mut Self {
        self.edgecolor = Some(color.into());
        self
    }

    /// Width of the outline in points. Default `1`.
    pub fn linewidth(&mut self, width: f64) -> &mut Self {
        self.linewidth = width.max(0.0);
        self
    }

    /// Opacity of the histogram, replacing the alpha of its colors.
    pub fn alpha(&mut self, alpha: f64) -> &mut Self {
        self.alpha = Some(alpha.clamp(0.0, 1.0));
        self
    }

    /// Label shown in the legend.
    pub fn label(&mut self, label: impl Into<String>) -> &mut Self {
        self.label = Some(label.into());
        self
    }

    /// Drawing order; artists with a lower zorder are drawn first. Default
    /// `1`, under lines, as in matplotlib.
    pub fn zorder(&mut self, zorder: f64) -> &mut Self {
        self.zorder = zorder;
        self
    }

    /// The values with their weights, of those that can be binned.
    fn weighted(&self) -> impl Iterator<Item = (f64, f64)> + '_ {
        let scale = self.bins.scale();
        self.values
            .iter()
            .enumerate()
            .map(|(i, &v)| (v, weight(self.weights.as_deref(), i)))
            .filter(move |(v, w)| scale.is_valid(*v) && w.is_finite())
    }

    /// Compute the edges and heights of the bins.
    fn count(&mut self) {
        self.edges = self.bins.edges(self.range, self.weighted().map(|(v, _)| v));
        let mut sums = vec![0.0; self.edges.len() - 1];
        for (v, w) in self.weighted() {
            if let Some(i) = bin_of(&self.edges, v) {
                sums[i] += w;
            }
        }
        let total: f64 = sums.iter().sum();
        let share = |sum: f64| share(sum, total);
        self.heights = match (self.statistic, self.cumulative) {
            (Statistic::Count, false) => sums,
            (Statistic::Count, true) => running_sum(sums),
            (Statistic::Fraction | Statistic::Density, true) => {
                running_sum(sums.into_iter().map(share).collect())
            }
            (Statistic::Fraction, false) => sums.into_iter().map(share).collect(),
            (Statistic::Density, false) => sums
                .into_iter()
                .zip(self.edges.windows(2))
                .map(|(sum, e)| share(sum) / (e[1] - e[0]))
                .collect(),
        };
    }

    /// The upper end of each bin on the value axis.
    fn tops(&self) -> impl Iterator<Item = f64> + '_ {
        self.heights.iter().map(|h| self.bottom + h)
    }

    /// Put an extent along the bins and the values into x and y.
    fn to_xy<T>(&self, along: T, value: T) -> (T, T) {
        match self.orientation {
            BarOrientation::Vertical => (along, value),
            BarOrientation::Horizontal => (value, along),
        }
    }

    /// The pixel of a point at `along` on the bin axis and `value` on the
    /// value axis, or `None` if it cannot be shown.
    fn pixel(&self, t: &Transform, along: f64, value: f64) -> Option<(f64, f64)> {
        let (x, y) = self.to_xy(along, value);
        Some((
            pixel(x, t.x_scale, t.x_limits, |v| t.x(v))?,
            pixel(y, t.y_scale, t.y_limits, |v| t.y(v))?,
        ))
    }

    /// Each bin with a height, as two opposite corners in pixels.
    fn bars<'a>(&'a self, t: &'a Transform) -> impl Iterator<Item = ((f64, f64), (f64, f64))> + 'a {
        self.edges
            .windows(2)
            .zip(self.tops())
            .filter(|(_, top)| *top != self.bottom)
            .filter_map(|(e, top)| {
                Some((self.pixel(t, e[0], self.bottom)?, self.pixel(t, e[1], top)?))
            })
    }

    /// The outline of the steps, from the bottom at the first edge to the
    /// bottom at the last, in pixels.
    fn steps(&self, t: &Transform) -> Vec<(f64, f64)> {
        let (first, last) = (self.edges[0], self.edges[self.edges.len() - 1]);
        let mut points = Vec::with_capacity(2 * self.edges.len() + 2);
        points.extend(self.pixel(t, first, self.bottom));
        for (e, top) in self.edges.windows(2).zip(self.tops()) {
            points.extend(self.pixel(t, e[0], top));
            points.extend(self.pixel(t, e[1], top));
        }
        points.extend(self.pixel(t, last, self.bottom));
        points
    }

    fn with_alpha(&self, color: Color) -> Color {
        self.alpha.map_or(color, |a| color.with_alpha(a))
    }

    /// The outline color and width in pixels, if there is an outline.
    fn outline(&self, ctx: &RenderContext) -> Option<(Color, f64)> {
        let color = match self.style {
            HistogramStyle::Step => Some(self.color),
            HistogramStyle::Bars | HistogramStyle::Filled => self.edgecolor,
        }?;
        let width = ctx.points_to_pixels(self.linewidth);
        (width > 0.0).then(|| (self.with_alpha(color), width))
    }

    fn fill(&self, d: String) -> Path {
        paint(Path::new().set("d", d), "fill", self.with_alpha(self.color))
    }

    fn stroke(d: String, (color, width): (Color, f64)) -> Path {
        paint(Path::new().set("d", d).set("fill", "none"), "stroke", color)
            .set("stroke-width", px(width))
            .set("stroke-linejoin", "miter")
    }
}

/// `min` and `max` as a range of bins.
///
/// # Panics
///
/// Panics unless `min < max`, both finite.
pub(super) fn checked_range(min: f64, max: f64) -> Interval {
    assert!(
        min.is_finite() && max.is_finite() && min < max,
        "range must be finite with min < max, got ({min}, {max})"
    );
    (min, max)
}

/// The weight of the `i`-th value: its weight if there are weights, or 1.
pub(super) fn weight(weights: Option<&[f64]>, i: usize) -> f64 {
    weights.map_or(1.0, |w| w[i])
}

/// The share `sum` is of `total`, or 0 if there is nothing.
pub(super) fn share(sum: f64, total: f64) -> f64 {
    if total == 0.0 {
        0.0
    } else {
        sum / total
    }
}

/// The index of the bin between `edges` that holds `v`, if any.
pub(super) fn bin_of(edges: &[f64], v: f64) -> Option<usize> {
    let last = edges.len() - 1;
    if !(edges[0]..=edges[last]).contains(&v) {
        return None;
    }
    // NOTE: The last bin also holds its upper edge
    Some(edges.partition_point(|e| *e <= v).clamp(1, last) - 1)
}

fn running_sum(values: Vec<f64>) -> Vec<f64> {
    values
        .into_iter()
        .scan(0.0, |sum, v| {
            *sum += v;
            Some(*sum)
        })
        .collect()
}

/// SVG path data of rectangles between pairs of opposite corners.
fn rectangles_d(rectangles: impl Iterator<Item = ((f64, f64), (f64, f64))>) -> String {
    let mut d = String::new();
    for (a, b) in rectangles {
        write!(
            d,
            "M{} {}H{}V{}H{}Z",
            px(a.0),
            px(a.1),
            px(b.0),
            px(b.1),
            px(a.0)
        )
        .expect("writing to a String");
    }
    d
}

impl Artist for Histogram {
    fn data_limits(&self, scales: [Scale; 3]) -> Option<DataLimits> {
        let (along_scale, value_scale) = self.to_xy(scales[0], scales[1]);
        let along = span(&mut self.edges.iter().copied(), along_scale)?;
        let value = span(
            &mut std::iter::once(self.bottom).chain(self.tops()),
            value_scale,
        )?;
        let (x, y) = self.to_xy(along, value);
        Some(DataLimits { x, y, z: None })
    }

    fn render(&self, ctx: &RenderContext) -> Group {
        let group = Group::new();
        if ctx.projection.is_some() {
            return group;
        }
        let t = ctx.transform;
        // NOTE: All bars in one path, so that neighbors meet without a seam
        // and overlap nowhere
        match self.style {
            HistogramStyle::Bars => {
                let d = rectangles_d(self.bars(t));
                if d.is_empty() {
                    return group;
                }
                let group = group.add(self.fill(d.clone()));
                match self.outline(ctx) {
                    Some(outline) => group.add(Self::stroke(d, outline)),
                    None => group,
                }
            }
            HistogramStyle::Filled | HistogramStyle::Step => {
                let mut d = super::polyline_d([self.steps(t)]);
                // NOTE: Steps are open at the bottom, as in matplotlib
                let group = match self.style {
                    HistogramStyle::Filled => {
                        d.push('Z');
                        group.add(self.fill(d.clone()))
                    }
                    _ => group,
                };
                match self.outline(ctx) {
                    Some(outline) => group.add(Self::stroke(d, outline)),
                    None => group,
                }
            }
        }
    }

    fn legend_handle(&self, ctx: &RenderContext, center: (f64, f64), length: f64) -> Option<Group> {
        let (x, y) = center;
        let (hw, hh) = (length / 2.0, length * 0.35 / 2.0);
        let d = rectangles_d(std::iter::once(((x - hw, y - hh), (x + hw, y + hh))));
        let mut group = Group::new();
        if self.style != HistogramStyle::Step {
            group = group.add(self.fill(d.clone()));
        }
        if let Some(outline) = self.outline(ctx) {
            group = group.add(Self::stroke(d, outline));
        }
        Some(group)
    }

    fn display_points(&self, ctx: &RenderContext) -> Vec<(f64, f64)> {
        self.bars(ctx.transform)
            .flat_map(|(a, b)| {
                let (top_left, top_right) = match self.orientation {
                    BarOrientation::Vertical => ((a.0, b.1), b),
                    BarOrientation::Horizontal => ((b.0, a.1), b),
                };
                [top_left, top_right, ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0)]
            })
            .collect()
    }

    fn zorder(&self) -> f64 {
        self.zorder
    }

    fn label(&self) -> Option<&str> {
        self.label.as_deref()
    }

    fn sticky_edges(&self) -> [Vec<f64>; 3] {
        let along = vec![self.edges[0], self.edges[self.edges.len() - 1]];
        let (x, y) = self.to_xy(along, vec![self.bottom]);
        [x, y, Vec::new()]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::artists::Target;
    use crate::transform::Rectangle;

    fn render(histogram: &Histogram, x_limits: Interval, y_limits: Interval) -> String {
        let transform = Transform {
            rectangle: Rectangle::new(0.0, 0.0, 100.0, 100.0),
            x_limits,
            y_limits,
            x_scale: Scale::Linear,
            y_scale: Scale::Linear,
        };
        let ctx = RenderContext {
            transform: &transform,
            dpi: 72.0,
            projection: None,
            target: Target::Vector,
            id: "test",
        };
        histogram.render(&ctx).to_string()
    }

    #[test]
    fn counts_values_in_even_bins_over_the_data() {
        let histogram = Histogram::new(vec![0.0, 1.0, 1.5, 4.0, f64::NAN]);
        assert_eq!(histogram.len(), 10);
        assert_eq!(histogram.edges()[0], 0.0);
        assert_eq!(histogram.edges()[10], 4.0);
        // NOTE: The last bin holds its upper edge
        assert_eq!(
            histogram.heights(),
            &[1.0, 0.0, 1.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0]
        );
    }

    #[test]
    fn leaves_out_values_outside_the_edges() {
        let mut histogram = Histogram::new(vec![-1.0, 0.0, 0.5, 1.0, 2.0, 3.0]);
        histogram.bins([0.0, 1.0, 2.0]);
        assert_eq!(histogram.heights(), &[2.0, 2.0]);
        histogram.range(0.0, 4.0).bins(2);
        assert_eq!(histogram.edges(), &[0.0, 2.0, 4.0]);
        assert_eq!(histogram.heights(), &[3.0, 2.0]);
    }

    #[test]
    fn spaces_bins_evenly_on_a_log_scale() {
        let mut histogram = Histogram::new(vec![-1.0, 1.0, 5.0, 50.0, 1000.0]);
        histogram.bins(Bins::Count {
            count: 3,
            scale: Scale::Log,
        });
        let edges = histogram.edges();
        assert_eq!((edges[0], edges[3]), (1.0, 1000.0));
        assert!((edges[1] - 10.0).abs() < 1e-9 && (edges[2] - 100.0).abs() < 1e-9);
        assert_eq!(histogram.heights(), &[2.0, 1.0, 1.0]);
    }

    #[test]
    fn widens_a_single_value_to_a_bin() {
        let histogram = Histogram::new(vec![2.0, 2.0]);
        assert_eq!(histogram.edges()[0], 1.5);
        assert_eq!(histogram.edges()[10], 2.5);
        assert_eq!(histogram.heights().iter().sum::<f64>(), 2.0);
    }

    #[test]
    fn weighs_and_normalizes() {
        let mut histogram = Histogram::new(vec![0.5, 1.5, 1.5, 3.0]);
        histogram
            .bins([0.0, 1.0, 2.0, 4.0])
            .weights(vec![1.0, 1.0, 1.0, 2.0]);
        assert_eq!(histogram.heights(), &[1.0, 2.0, 2.0]);
        histogram.statistic(Statistic::Fraction);
        assert_eq!(histogram.heights(), &[0.2, 0.4, 0.4]);
        histogram.statistic(Statistic::Density);
        assert_eq!(histogram.heights(), &[0.2, 0.4, 0.2]);
        histogram.cumulative(true);
        assert_eq!(histogram.heights(), &[0.2, 0.6000000000000001, 1.0]);
        histogram.statistic(Statistic::Count);
        assert_eq!(histogram.heights(), &[1.0, 3.0, 5.0]);
    }

    #[test]
    fn draws_bars_in_one_path_without_empty_bins() {
        let mut histogram = Histogram::new(vec![1.0, 3.0, 3.5]);
        histogram.bins([0.0, 2.0, 4.0, 6.0]);
        let svg = render(&histogram, (0.0, 10.0), (0.0, 10.0));
        assert_eq!(svg.matches("<path").count(), 1, "{svg}");
        assert!(
            svg.contains(r#"d="M0 100H20V90H0ZM20 100H40V80H20Z""#),
            "{svg}"
        );
        histogram.edgecolor("white");
        let svg = render(&histogram, (0.0, 10.0), (0.0, 10.0));
        assert_eq!(svg.matches("<path").count(), 2, "{svg}");
    }

    #[test]
    fn draws_steps_as_one_outline() {
        let mut histogram = Histogram::new(vec![1.0, 3.0, 3.5]);
        histogram.bins([0.0, 2.0, 4.0]).style(HistogramStyle::Step);
        let svg = render(&histogram, (0.0, 10.0), (0.0, 10.0));
        assert_eq!(svg.matches("<path").count(), 1, "{svg}");
        assert!(
            svg.contains(r#"d="M0 100L0 90L20 90L20 80L40 80L40 100""#),
            "{svg}"
        );
        assert!(svg.contains(r#"fill="none""#), "{svg}");
        histogram.style(HistogramStyle::Filled);
        let svg = render(&histogram, (0.0, 10.0), (0.0, 10.0));
        assert_eq!(svg.matches("<path").count(), 1, "{svg}");
        assert!(!svg.contains(r#"fill="none""#), "{svg}");
    }

    #[test]
    fn grows_rightward_when_horizontal() {
        let mut histogram = Histogram::new(vec![1.0]);
        histogram
            .bins([0.0, 2.0])
            .orientation(BarOrientation::Horizontal)
            .bottom(1.0);
        let svg = render(&histogram, (0.0, 10.0), (0.0, 10.0));
        assert!(svg.contains(r#"d="M10 100H20V80H10Z""#), "{svg}");
        let limits = histogram.data_limits([Scale::Linear; 3]).unwrap();
        assert_eq!((limits.x, limits.y), ((1.0, 2.0), (0.0, 2.0)));
        assert_eq!(
            histogram.sticky_edges(),
            [vec![1.0], vec![0.0, 2.0], vec![]]
        );
    }

    #[test]
    #[should_panic(expected = "the edges of bins must be finite and increase")]
    fn checks_that_edges_increase() {
        Histogram::new(vec![1.0]).bins([0.0, 2.0, 1.0]);
    }

    #[test]
    fn parses_names() {
        assert_eq!("density".parse::<Statistic>().unwrap(), Statistic::Density);
        assert_eq!(
            "step".parse::<HistogramStyle>().unwrap(),
            HistogramStyle::Step
        );
        assert!("bar".parse::<HistogramStyle>().is_err());
    }
}
