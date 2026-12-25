use svg::node::element::Group;

use super::bar3d::Footprint;
use super::histogram::{bin_of, checked_range, share, weight};
use super::{span, Artist, Bar3D, Bins, RenderContext, Statistic};
use crate::style::{Color, ColorMapping, Colormap};
use crate::transform::{DataLimits, Interval, Scale};

/// A histogram of pairs of values: the points `(x[k], y[k])` sorted into
/// bins over a grid, with a 3D bar on each bin as high as the number of
/// points in it. Axes holding it are drawn in 3D.
///
/// Create it with [`Axes::histogram3d`](crate::Axes::histogram3d), then
/// chain setters:
///
/// ```
/// use sakz::Statistic;
///
/// let mut fig = sakz::Figure::new();
/// let ax = &mut fig.subplots(1, 1)[0];
/// let hist = ax
///     .histogram3d(vec![0.1, 0.4, 0.5, 0.9], vec![0.2, 0.3, 0.8, 0.9])
///     .bins(2)
///     .statistic(Statistic::Fraction)
///     .colormap("viridis");
/// assert_eq!(hist.heights(), &[vec![0.5, 0.0], vec![0.0, 0.5]]);
/// ```
///
/// Points with a value that cannot be shown, such as NaN, and points
/// outside the bins are left out, and so are bins with nothing in them.
/// Each bin holds the values from its lower edge up to its upper one, and
/// the last also those on its upper edge.
#[derive(Clone, Debug)]
pub struct Histogram3D {
    x: Vec<f64>,
    y: Vec<f64>,
    weights: Option<Vec<f64>>,
    x_bins: Bins,
    y_bins: Bins,
    x_range: Option<Interval>,
    y_range: Option<Interval>,
    statistic: Statistic,
    size: f64,
    /// Computed from the above whenever one of them changes.
    x_edges: Vec<f64>,
    y_edges: Vec<f64>,
    heights: Vec<Vec<f64>>,
    /// The bars drawn, which also keep how they look.
    bars: Bar3D,
}

impl Histogram3D {
    /// A histogram of the points `(x[k], y[k])`, in 10 by 10 bins of the
    /// same width.
    ///
    /// # Panics
    ///
    /// Panics if `x` and `y` have different lengths.
    pub fn new(x: impl Into<Vec<f64>>, y: impl Into<Vec<f64>>) -> Self {
        let (x, y) = (x.into(), y.into());
        assert_eq!(
            x.len(),
            y.len(),
            "x and y must have the same length, got {} and {}",
            x.len(),
            y.len()
        );
        let mut histogram = Self {
            x,
            y,
            weights: None,
            x_bins: Bins::default(),
            y_bins: Bins::default(),
            x_range: None,
            y_range: None,
            statistic: Statistic::default(),
            size: 0.8,
            x_edges: Vec::new(),
            y_edges: Vec::new(),
            heights: Vec::new(),
            bars: Bar3D::new(Vec::new(), Vec::new(), Vec::new()),
        };
        histogram.count();
        histogram
    }

    /// The edges of the bins along x, one more than there are bins.
    pub fn x_edges(&self) -> &[f64] {
        &self.x_edges
    }

    /// The edges of the bins along y, one more than there are bins.
    pub fn y_edges(&self) -> &[f64] {
        &self.y_edges
    }

    /// The height of each bin, as set with [`Histogram3D::statistic`]: a
    /// row for each bin along y, with a height for each bin along x.
    pub fn heights(&self) -> &[Vec<f64>] {
        &self.heights
    }

    /// The number of bins.
    pub fn len(&self) -> usize {
        (self.x_edges.len() - 1) * (self.y_edges.len() - 1)
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// How the values are sorted into bins along both x and y. Default 10
    /// bins each.
    ///
    /// # Panics
    ///
    /// Panics if there are no bins, or if the edges do not increase.
    pub fn bins(&mut self, bins: impl Into<Bins>) -> &mut Self {
        let bins = bins.into();
        bins.check();
        (self.x_bins, self.y_bins) = (bins.clone(), bins);
        self.count();
        self
    }

    /// How the values are sorted into bins along x.
    ///
    /// # Panics
    ///
    /// As for [`Histogram3D::bins`].
    pub fn x_bins(&mut self, bins: impl Into<Bins>) -> &mut Self {
        let bins = bins.into();
        bins.check();
        self.x_bins = bins;
        self.count();
        self
    }

    /// How the values are sorted into bins along y.
    ///
    /// # Panics
    ///
    /// As for [`Histogram3D::bins`].
    pub fn y_bins(&mut self, bins: impl Into<Bins>) -> &mut Self {
        let bins = bins.into();
        bins.check();
        self.y_bins = bins;
        self.count();
        self
    }

    /// The lowest and highest x the bins cover, if they are given as a
    /// number of bins. Default: those of the data.
    ///
    /// # Panics
    ///
    /// Panics unless `min < max`, both finite.
    pub fn x_range(&mut self, min: f64, max: f64) -> &mut Self {
        self.x_range = Some(checked_range(min, max));
        self.count();
        self
    }

    /// The lowest and highest y the bins cover, as for
    /// [`Histogram3D::x_range`].
    ///
    /// # Panics
    ///
    /// Panics unless `min < max`, both finite.
    pub fn y_range(&mut self, min: f64, max: f64) -> &mut Self {
        self.y_range = Some(checked_range(min, max));
        self.count();
        self
    }

    /// The weight of each point, which it adds to its bin instead of 1.
    ///
    /// # Panics
    ///
    /// Panics unless there is a weight for each point.
    pub fn weights(&mut self, weights: impl Into<Vec<f64>>) -> &mut Self {
        let weights = weights.into();
        assert_eq!(
            weights.len(),
            self.x.len(),
            "weights must have one weight for each value, {}, got {}",
            self.x.len(),
            weights.len()
        );
        self.weights = Some(weights);
        self.count();
        self
    }

    /// What the heights show. Default [`Statistic::Count`]; a
    /// [`Statistic::Density`] is per unit of area.
    pub fn statistic(&mut self, statistic: Statistic) -> &mut Self {
        self.statistic = statistic;
        self.count();
        self
    }

    /// How much of its bin each bar takes along x and y, from `0` to `1`,
    /// on the scales of the axes. Default `0.8`.
    pub fn size(&mut self, size: f64) -> &mut Self {
        self.size = size.clamp(0.0, 1.0);
        self.update_bars();
        self
    }

    /// Color every bar with `color`.
    pub fn color(&mut self, color: impl Into<Color>) -> &mut Self {
        self.bars.color(color);
        self
    }

    /// Color each bar by its height through `colormap`, a [`Colormap`] or the
    /// name of a built-in one.
    pub fn colormap(&mut self, colormap: impl Into<Colormap>) -> &mut Self {
        self.bars.colormap(colormap);
        self
    }

    /// How heights are spread over the colormap. Default linear.
    pub fn color_scale(&mut self, scale: Scale) -> &mut Self {
        self.bars.color_scale(scale);
        self
    }

    /// The heights mapped to the two ends of the colormap; `None` for an end
    /// keeps it at the lowest or highest height.
    pub fn color_range(
        &mut self,
        min: impl Into<Option<f64>>,
        max: impl Into<Option<f64>>,
    ) -> &mut Self {
        self.bars.color_range(min, max);
        self
    }

    /// Whether the sides are darker than the tops. Default `true`.
    pub fn shade(&mut self, shade: bool) -> &mut Self {
        self.bars.shade(shade);
        self
    }

    /// Color of the edges. Default: no edges.
    pub fn edgecolor(&mut self, color: impl Into<Color>) -> &mut Self {
        self.bars.edgecolor(color);
        self
    }

    /// Width of the edges in points, if they have a color. Default `0.5`.
    pub fn linewidth(&mut self, width: f64) -> &mut Self {
        self.bars.linewidth(width);
        self
    }

    /// Opacity of the bars, replacing the alpha of their colors.
    pub fn alpha(&mut self, alpha: f64) -> &mut Self {
        self.bars.alpha(alpha);
        self
    }

    /// Label shown in the legend.
    pub fn label(&mut self, label: impl Into<String>) -> &mut Self {
        Bar3D::label(&mut self.bars, label);
        self
    }

    /// Drawing order; artists with a lower zorder are drawn first. Default `1`.
    pub fn zorder(&mut self, zorder: f64) -> &mut Self {
        Bar3D::zorder(&mut self.bars, zorder);
        self
    }

    /// The points with their weights, of those that can be binned.
    fn weighted(&self) -> impl Iterator<Item = (f64, f64, f64)> + '_ {
        let (x_scale, y_scale) = (self.x_bins.scale(), self.y_bins.scale());
        (0..self.x.len())
            .map(|k| (self.x[k], self.y[k], weight(self.weights.as_deref(), k)))
            .filter(move |(x, y, w)| x_scale.is_valid(*x) && y_scale.is_valid(*y) && w.is_finite())
    }

    /// Compute the edges and heights of the bins, and the bars on them.
    fn count(&mut self) {
        self.x_edges = self
            .x_bins
            .edges(self.x_range, self.weighted().map(|(x, _, _)| x));
        self.y_edges = self
            .y_bins
            .edges(self.y_range, self.weighted().map(|(_, y, _)| y));
        let (nx, ny) = (self.x_edges.len() - 1, self.y_edges.len() - 1);
        let mut sums = vec![vec![0.0; nx]; ny];
        for (x, y, w) in self.weighted() {
            if let (Some(i), Some(j)) = (bin_of(&self.x_edges, x), bin_of(&self.y_edges, y)) {
                sums[j][i] += w;
            }
        }
        let total: f64 = sums.iter().flatten().sum();
        self.heights = sums
            .into_iter()
            .zip(self.y_edges.windows(2))
            .map(|(row, y)| {
                row.into_iter()
                    .zip(self.x_edges.windows(2))
                    .map(|(sum, x)| match self.statistic {
                        Statistic::Count => sum,
                        Statistic::Fraction => share(sum, total),
                        Statistic::Density => share(sum, total) / ((x[1] - x[0]) * (y[1] - y[0])),
                    })
                    .collect()
            })
            .collect();
        self.update_bars();
    }

    fn update_bars(&mut self) {
        let footprint = Footprint::Bins {
            x_edges: self.x_edges.clone(),
            y_edges: self.y_edges.clone(),
            size: self.size,
        };
        // NOTE: Empty bins have no bar; heights that are not finite are left out
        let heights = self
            .heights
            .iter()
            .map(|row| {
                row.iter()
                    .map(|&h| if h == 0.0 { f64::NAN } else { h })
                    .collect()
            })
            .collect();
        self.bars.set_bars(footprint, heights);
    }
}

impl Artist for Histogram3D {
    fn data_limits(&self, scales: [Scale; 3]) -> Option<DataLimits> {
        // NOTE: All the bins, empty ones too, along x and y
        let z = self.bars.data_limits(scales)?.z;
        Some(DataLimits {
            x: span(&mut self.x_edges.iter().copied(), scales[0])?,
            y: span(&mut self.y_edges.iter().copied(), scales[1])?,
            z,
        })
    }

    fn render(&self, ctx: &RenderContext) -> Group {
        self.bars.render(ctx)
    }

    fn legend_handle(&self, ctx: &RenderContext, center: (f64, f64), length: f64) -> Option<Group> {
        self.bars.legend_handle(ctx, center, length)
    }

    fn display_points(&self, ctx: &RenderContext) -> Vec<(f64, f64)> {
        self.bars.display_points(ctx)
    }

    fn zorder(&self) -> f64 {
        Artist::zorder(&self.bars)
    }

    fn label(&self) -> Option<&str> {
        Artist::label(&self.bars)
    }

    fn color_mapping(&self) -> Option<ColorMapping> {
        self.bars.color_mapping()
    }

    fn sticky_edges(&self) -> [Vec<f64>; 3] {
        let outer = |edges: &[f64]| vec![edges[0], edges[edges.len() - 1]];
        [
            outer(&self.x_edges),
            outer(&self.y_edges),
            self.bars.sticky_edges()[2].clone(),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::artists::Target;
    use crate::projection::{Projection3D, View};
    use crate::transform::{Rectangle, Transform};

    fn sample() -> Histogram3D {
        let mut histogram = Histogram3D::new(
            vec![0.5, 1.5, 1.5, 1.2, 9.0, f64::NAN],
            vec![0.5, 0.5, 1.5, 1.5, 0.5, 0.5],
        );
        histogram.bins([0.0, 1.0, 2.0]);
        histogram
    }

    #[test]
    fn counts_points_in_a_grid_of_bins() {
        let histogram = sample();
        assert_eq!(histogram.len(), 4);
        assert_eq!(histogram.heights(), &[vec![1.0, 1.0], vec![0.0, 2.0]]);
    }

    #[test]
    fn bins_each_axis_on_its_own() {
        let mut histogram = sample();
        histogram.x_bins(1).x_range(0.0, 4.0).y_bins(Bins::Count {
            count: 2,
            scale: Scale::Log,
        });
        assert_eq!(histogram.x_edges(), &[0.0, 4.0]);
        assert_eq!(histogram.y_edges().len(), 3);
        assert_eq!(histogram.heights(), &[vec![2.0], vec![2.0]]);
    }

    #[test]
    fn normalizes_by_area() {
        let mut histogram = sample();
        histogram
            .weights(vec![1.0, 1.0, 1.0, 2.0, 1.0, 1.0])
            .statistic(Statistic::Density)
            .bins([0.0, 1.0, 3.0]);
        assert_eq!(histogram.heights(), &[vec![0.2, 0.1], vec![0.0, 0.15]]);
    }

    #[test]
    fn spans_every_bin_and_draws_the_full_ones() {
        let histogram = sample();
        let limits = histogram.data_limits([Scale::Linear; 3]).unwrap();
        assert_eq!((limits.x, limits.y), ((0.0, 2.0), (0.0, 2.0)));
        assert_eq!(limits.z, Some((0.0, 2.0)));
        let projection = Projection3D {
            animation: crate::projection::Animation::Smil,
            rectangle: Rectangle::new(0.0, 0.0, 200.0, 200.0),
            limits: [(0.0, 2.0), (0.0, 2.0), (0.0, 2.0)],
            scales: [Scale::Linear; 3],
            view: View {
                rotation: None,
                ..View::default()
            },
        };
        let transform = Transform {
            rectangle: projection.rectangle,
            x_limits: (0.0, 1.0),
            y_limits: (0.0, 1.0),
            x_scale: Scale::Linear,
            y_scale: Scale::Linear,
        };
        let ctx = RenderContext {
            transform: &transform,
            dpi: 72.0,
            projection: Some(&projection),
            target: Target::Vector,
            id: "test",
        };
        // NOTE: Three faces of each of the three bars with points in them
        let svg = histogram.render(&ctx).to_string();
        assert_eq!(svg.matches("<path").count(), 9, "{svg}");
    }

    #[test]
    #[should_panic(expected = "x and y must have the same length")]
    fn checks_the_lengths() {
        Histogram3D::new(vec![0.0], vec![0.0, 1.0]);
    }
}
