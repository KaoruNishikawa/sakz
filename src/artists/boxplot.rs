use svg::node::element::{Group, Path};

use super::bar::pixel;
use super::{paint, polyline_d, px, Artist, BarOrientation, Line, RenderContext};
use crate::style::{Color, Marker, TAB10};
use crate::transform::{DataLimits, Interval, Scale};

/// How far the whiskers of a box reach from it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Whiskers {
    /// To the farthest values within this many interquartile ranges, the
    /// height of the box, beyond each end of it, as in matplotlib. Values
    /// past the whiskers are outliers.
    InterquartileRange(f64),
    /// To the smallest and the largest values, leaving no outliers.
    Extremes,
    /// To these percentiles of the values, from 0 to 100. Values past the
    /// whiskers are outliers.
    Percentiles(f64, f64),
}

impl Default for Whiskers {
    fn default() -> Self {
        Self::InterquartileRange(1.5)
    }
}

/// What a box shows of a set of values.
#[derive(Clone, Debug, PartialEq)]
pub struct BoxStatistics {
    pub median: f64,
    /// The first and the third quartiles, where the box ends.
    pub quartiles: Interval,
    /// Where the whiskers end.
    pub whiskers: Interval,
    /// The values past the whiskers, in order.
    pub outliers: Vec<f64>,
}

impl BoxStatistics {
    /// The statistics of the finite `values` with `whiskers`, or `None` if
    /// there are none. Quartiles and percentiles are interpolated linearly
    /// between the values, as numpy's are by default.
    pub fn new(values: &[f64], whiskers: Whiskers) -> Option<Self> {
        let mut sorted: Vec<f64> = values.iter().copied().filter(|v| v.is_finite()).collect();
        if sorted.is_empty() {
            return None;
        }
        sorted.sort_by(f64::total_cmp);
        let percentile = |p: f64| {
            let at = (p / 100.0).clamp(0.0, 1.0) * (sorted.len() - 1) as f64;
            let (below, above) = (at.floor() as usize, at.ceil() as usize);
            sorted[below] + (sorted[above] - sorted[below]) * (at - below as f64)
        };
        let quartiles = (percentile(25.0), percentile(75.0));
        let (first, last) = (sorted[0], sorted[sorted.len() - 1]);
        let whiskers = match whiskers {
            Whiskers::InterquartileRange(reach) => {
                let reach = reach * (quartiles.1 - quartiles.0);
                let (low, high) = (quartiles.0 - reach, quartiles.1 + reach);
                // NOTE: The values nearest the limits from inside, which the
                // box itself always reaches
                let low = sorted.iter().copied().find(|&v| v >= low).unwrap_or(first);
                let high = sorted
                    .iter()
                    .rev()
                    .copied()
                    .find(|&v| v <= high)
                    .unwrap_or(last);
                (low.min(quartiles.0), high.max(quartiles.1))
            }
            Whiskers::Extremes => (first, last),
            Whiskers::Percentiles(low, high) => (percentile(low), percentile(high)),
        };
        let outliers = sorted
            .iter()
            .copied()
            .filter(|&v| v < whiskers.0 || v > whiskers.1)
            .collect();
        Some(Self {
            median: percentile(50.0),
            quartiles,
            whiskers,
            outliers,
        })
    }

    /// The values drawn: the ends of the whiskers and the box, the median,
    /// and the outliers if `outliers`.
    pub(super) fn drawn(&self, outliers: bool) -> Vec<f64> {
        let mut values = vec![
            self.whiskers.0,
            self.quartiles.0,
            self.median,
            self.quartiles.1,
            self.whiskers.1,
        ];
        if outliers {
            values.extend(&self.outliers);
        }
        values
    }
}

/// Size of outlier markers in points.
pub(super) const OUTLIER_SIZE: f64 = 6.0;

/// A box plot: for each set of values, a box from the first to the third
/// quartile with a line at the median, whiskers out to the farthest values
/// within reach, and the outliers past them.
///
/// Create it with [`Axes::boxplot`](crate::Axes::boxplot), then chain
/// setters:
///
/// ```
/// let mut fig = sakz::Figure::new();
/// fig.subplots(1, 1)[0]
///     .boxplot(vec![0.0, 1.0], vec![vec![1.0, 2.0, 3.0, 9.0], vec![2.0, 3.0, 5.0]])
///     .whiskers(sakz::Whiskers::Extremes)
///     .width(0.4);
/// ```
///
/// The "position axis" is the one the positions are on, x for vertical
/// boxes, and the "value axis" the other. Values that are not finite are
/// left out, and so are sets with no values left.
#[derive(Clone, Debug)]
pub struct BoxPlot {
    positions: Vec<f64>,
    datasets: Vec<Vec<f64>>,
    orientation: BarOrientation,
    width: f64,
    whiskers: Whiskers,
    color: Color,
    edgecolor: Color,
    linewidth: f64,
    outliers: bool,
    alpha: Option<f64>,
    label: Option<String>,
    zorder: f64,
}

impl BoxPlot {
    /// A box for each set of values in `datasets`, at `positions`.
    ///
    /// # Panics
    ///
    /// Panics if `positions` and `datasets` have different lengths.
    pub fn new(
        positions: impl Into<Vec<f64>>,
        datasets: impl Into<Vec<Vec<f64>>>,
        orientation: BarOrientation,
    ) -> Self {
        let (positions, datasets) = (positions.into(), datasets.into());
        assert_eq!(
            positions.len(),
            datasets.len(),
            "positions and datasets must have the same length, got {} and {}",
            positions.len(),
            datasets.len()
        );
        Self {
            positions,
            datasets,
            orientation,
            width: 0.5,
            whiskers: Whiskers::default(),
            color: TAB10[0],
            edgecolor: Color::BLACK,
            linewidth: 1.0,
            outliers: true,
            alpha: None,
            label: None,
            zorder: 2.0,
        }
    }

    /// The number of boxes, one for each set of values.
    pub fn len(&self) -> usize {
        self.positions.len()
    }

    pub fn is_empty(&self) -> bool {
        self.positions.is_empty()
    }

    /// Size of each box along the position axis, in data units. Default
    /// `0.5`.
    pub fn width(&mut self, width: f64) -> &mut Self {
        self.width = width.max(0.0);
        self
    }

    /// How far the whiskers reach. Default
    /// [`Whiskers::InterquartileRange`] of `1.5`.
    pub fn whiskers(&mut self, whiskers: Whiskers) -> &mut Self {
        self.whiskers = whiskers;
        self
    }

    /// Fill color of the boxes.
    pub fn color(&mut self, color: impl Into<Color>) -> &mut Self {
        self.color = color.into();
        self
    }

    /// Color of the lines: the outlines of the boxes, the medians, the
    /// whiskers and the outliers. Default black.
    pub fn edgecolor(&mut self, color: impl Into<Color>) -> &mut Self {
        self.edgecolor = color.into();
        self
    }

    /// Width of the lines in points. Default `1`.
    pub fn linewidth(&mut self, width: f64) -> &mut Self {
        self.linewidth = width.max(0.0);
        self
    }

    /// Whether the outliers are drawn. Default `true`.
    pub fn outliers(&mut self, outliers: bool) -> &mut Self {
        self.outliers = outliers;
        self
    }

    /// Opacity of the boxes and lines, replacing the alpha of their colors.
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
    /// `2`, as for lines.
    pub fn zorder(&mut self, zorder: f64) -> &mut Self {
        self.zorder = zorder;
        self
    }

    /// What each box shows, or `None` for a set with no finite values.
    pub fn statistics(&self) -> Vec<Option<BoxStatistics>> {
        self.datasets
            .iter()
            .map(|values| BoxStatistics::new(values, self.whiskers))
            .collect()
    }

    /// The boxes that can be shown: their centers on the position axis,
    /// with their statistics.
    fn boxes(&self) -> impl Iterator<Item = (f64, BoxStatistics)> + '_ {
        self.positions
            .iter()
            .zip(self.statistics())
            .filter_map(|(&center, statistics)| {
                center.is_finite().then_some(())?;
                Some((center, statistics?))
            })
    }

    /// Put a value along the position axis and one on the value axis into
    /// x and y.
    fn to_xy<T>(&self, along: T, value: T) -> (T, T) {
        match self.orientation {
            BarOrientation::Vertical => (along, value),
            BarOrientation::Horizontal => (value, along),
        }
    }

    /// The pixel of the point `along` the position axis at `value`, or
    /// `None` if it cannot be shown. A value that cannot be shown on its
    /// scale, as zero on a log scale, is put at the lower view limit.
    fn pixel(&self, ctx: &RenderContext, along: f64, value: f64) -> Option<(f64, f64)> {
        let t = ctx.transform;
        let (x, y) = self.to_xy(along, value);
        Some((
            pixel(x, t.x_scale, t.x_limits, |v| t.x(v))?,
            pixel(y, t.y_scale, t.y_limits, |v| t.y(v))?,
        ))
    }

    fn with_alpha(&self, color: Color) -> Color {
        self.alpha.map_or(color, |a| color.with_alpha(a))
    }

    /// `path` filled in the color of the boxes and outlined in the color of
    /// the lines.
    fn painted(&self, ctx: &RenderContext, path: Path) -> Path {
        let path = paint(path, "fill", self.with_alpha(self.color));
        if self.linewidth <= 0.0 {
            return path;
        }
        paint(path, "stroke", self.with_alpha(self.edgecolor))
            .set("stroke-width", px(ctx.points_to_pixels(self.linewidth)))
    }

    /// The outliers that are drawn, as a line of markers alone.
    fn outlier_markers(&self) -> Option<Line> {
        if !self.outliers {
            return None;
        }
        let (mut along, mut values) = (Vec::new(), Vec::new());
        for (center, statistics) in self.boxes() {
            for v in statistics.outliers {
                along.push(center);
                values.push(v);
            }
        }
        let (x, y) = self.to_xy(along, values);
        let mut line = Line::new(x, y);
        line.linestyle(None)
            .marker(Marker::Circle)
            .markersize(OUTLIER_SIZE)
            .markerfacecolor(Color::TRANSPARENT)
            .markeredgecolor(self.with_alpha(self.edgecolor))
            .markeredgewidth(self.linewidth);
        Some(line)
    }
}

impl Artist for BoxPlot {
    fn data_limits(&self, scales: [Scale; 3]) -> Option<DataLimits> {
        let (along_scale, value_scale) = self.to_xy(scales[0], scales[1]);
        let half = self.width / 2.0;
        let boxes: Vec<(f64, BoxStatistics)> = self.boxes().collect();
        let along = super::span(
            &mut boxes.iter().flat_map(|(c, _)| [c - half, c + half]),
            along_scale,
        )?;
        let value = super::span(
            &mut boxes.iter().flat_map(|(_, s)| s.drawn(self.outliers)),
            value_scale,
        )?;
        let (x, y) = self.to_xy(along, value);
        Some(DataLimits { x, y, z: None })
    }

    fn render(&self, ctx: &RenderContext) -> Group {
        let mut group = Group::new();
        if ctx.projection.is_some() {
            // NOTE: Boxes in 3D axes are drawn with `BoxPlot3D`
            return group;
        }
        let (half, cap) = (self.width / 2.0, self.width / 4.0);
        let mut whiskers = Vec::new();
        let mut medians = Vec::new();
        let mut boxes = Group::new();
        for (c, s) in self.boxes() {
            let at = |along: f64, value: f64| self.pixel(ctx, along, value);
            let segment = |a: Option<(f64, f64)>, b: Option<(f64, f64)>| Some(vec![a?, b?]);
            for (end, quartile) in [(s.whiskers.0, s.quartiles.0), (s.whiskers.1, s.quartiles.1)] {
                whiskers.extend(segment(at(c, end), at(c, quartile)));
                whiskers.extend(segment(at(c - cap, end), at(c + cap, end)));
            }
            medians.extend(segment(at(c - half, s.median), at(c + half, s.median)));
            let corners: Option<Vec<(f64, f64)>> = [
                at(c - half, s.quartiles.0),
                at(c + half, s.quartiles.0),
                at(c + half, s.quartiles.1),
                at(c - half, s.quartiles.1),
                at(c - half, s.quartiles.0),
            ]
            .into_iter()
            .collect();
            if let Some(corners) = corners {
                let d = polyline_d([corners]);
                boxes = boxes.add(self.painted(ctx, Path::new().set("d", d)));
            }
        }
        let lines = |runs: Vec<Vec<(f64, f64)>>| {
            let path = Path::new()
                .set("d", polyline_d(runs))
                .set("fill", "none")
                .set("stroke-width", px(ctx.points_to_pixels(self.linewidth)));
            paint(path, "stroke", self.with_alpha(self.edgecolor))
        };
        if self.linewidth > 0.0 {
            group = group.add(lines(whiskers));
        }
        group = group.add(boxes);
        if self.linewidth > 0.0 {
            group = group.add(lines(medians));
        }
        if let Some(markers) = self.outlier_markers() {
            group = group.add(markers.render(ctx));
        }
        group
    }

    fn legend_handle(&self, ctx: &RenderContext, center: (f64, f64), length: f64) -> Option<Group> {
        let (x, y) = center;
        let (hw, hh) = (length / 2.0, length * 0.35 / 2.0);
        let d = polyline_d([[
            (x - hw, y - hh),
            (x + hw, y - hh),
            (x + hw, y + hh),
            (x - hw, y + hh),
            (x - hw, y - hh),
        ]]);
        Some(Group::new().add(self.painted(ctx, Path::new().set("d", d))))
    }

    fn display_points(&self, ctx: &RenderContext) -> Vec<(f64, f64)> {
        let half = self.width / 2.0;
        let mut points: Vec<(f64, f64)> = self
            .boxes()
            .flat_map(|(c, s)| {
                [
                    (c, s.whiskers.0),
                    (c, s.whiskers.1),
                    (c - half, s.quartiles.0),
                    (c + half, s.quartiles.1),
                    (c, s.median),
                ]
            })
            .filter_map(|(along, value)| self.pixel(ctx, along, value))
            .collect();
        if let Some(markers) = self.outlier_markers() {
            points.extend(markers.display_points(ctx));
        }
        points
    }

    fn zorder(&self) -> f64 {
        self.zorder
    }

    fn label(&self) -> Option<&str> {
        self.label.as_deref()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::artists::Target;
    use crate::transform::{Rectangle, Transform};

    fn render(boxes: &BoxPlot) -> String {
        let transform = Transform {
            rectangle: Rectangle::new(0.0, 0.0, 100.0, 100.0),
            x_limits: (0.0, 10.0),
            y_limits: (0.0, 10.0),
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
        boxes.render(&ctx).to_string()
    }

    #[test]
    fn finds_quartiles_as_numpy_does() {
        let s = BoxStatistics::new(&[4.0, 1.0, 3.0, 2.0, f64::NAN], Whiskers::default()).unwrap();
        // NOTE: numpy.percentile([1, 2, 3, 4], [25, 50, 75])
        assert_eq!((s.quartiles, s.median), ((1.75, 3.25), 2.5));
        assert_eq!(s.whiskers, (1.0, 4.0));
        assert!(s.outliers.is_empty());
        assert_eq!(BoxStatistics::new(&[f64::NAN], Whiskers::default()), None);
    }

    #[test]
    fn reaches_as_far_as_the_whiskers_say() {
        let values = [1.0, 2.0, 3.0, 4.0, 5.0, 20.0, -9.0];
        // NOTE: Quartiles 1.5 and 4.5, so values from -3 to 9 are in reach
        let s = BoxStatistics::new(&values, Whiskers::default()).unwrap();
        assert_eq!(s.quartiles, (1.5, 4.5));
        assert_eq!(
            (s.whiskers, s.outliers.clone()),
            ((1.0, 5.0), vec![-9.0, 20.0])
        );
        assert_eq!(s.drawn(true), [1.0, 1.5, 3.0, 4.5, 5.0, -9.0, 20.0]);
        assert_eq!(s.drawn(false), [1.0, 1.5, 3.0, 4.5, 5.0]);
        let s = BoxStatistics::new(&values, Whiskers::Extremes).unwrap();
        assert_eq!((s.whiskers, s.outliers.len()), ((-9.0, 20.0), 0));
        let s = BoxStatistics::new(&values, Whiskers::Percentiles(0.0, 50.0)).unwrap();
        assert_eq!(
            (s.whiskers, s.outliers),
            ((-9.0, 3.0), vec![4.0, 5.0, 20.0])
        );
    }

    #[test]
    fn draws_whiskers_boxes_medians_and_outliers() {
        let boxes = BoxPlot::new(
            vec![2.0, 5.0, 8.0],
            vec![
                vec![1.0, 2.0, 3.0, 4.0, 5.0, 9.5],
                vec![2.0, 4.0, 6.0],
                vec![f64::NAN],
            ],
            BarOrientation::Vertical,
        );
        let svg = render(&boxes);
        // NOTE: One path of whiskers, a box for each set with values, one
        // path of medians, and a hollow marker for the one outlier, 9.5
        assert_eq!(svg.matches("<path").count(), 5, "{svg}");
        assert_eq!(svg.matches("<use").count(), 1, "{svg}");
        assert!(svg.contains(r#"fill-opacity="0""#), "{svg}");
        let limits = boxes.data_limits([Scale::Linear; 3]).unwrap();
        assert_eq!(limits.x, (1.75, 5.25));
        assert_eq!(limits.y, (1.0, 9.5));
    }

    #[test]
    fn lies_along_x_when_horizontal() {
        let mut boxes = BoxPlot::new(
            vec![1.0],
            vec![vec![0.0, 1.0, 2.0, 3.0, 4.0]],
            BarOrientation::Horizontal,
        );
        boxes.outliers(false);
        let limits = boxes.data_limits([Scale::Linear; 3]).unwrap();
        assert_eq!((limits.x, limits.y), ((0.0, 4.0), (0.75, 1.25)));
        // NOTE: The box from 1 to 3 on x, and 0.75 to 1.25 on y
        assert!(
            render(&boxes).contains("M10 92.5L10 87.5L30 87.5L30 92.5"),
            "{}",
            render(&boxes)
        );
    }

    #[test]
    #[should_panic(expected = "positions and datasets must have the same length")]
    fn checks_the_number_of_positions() {
        BoxPlot::new(vec![1.0], Vec::<Vec<f64>>::new(), BarOrientation::Vertical);
    }
}
