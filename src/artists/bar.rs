use svg::node::element::{Group, Path};

use std::str::FromStr;

use super::{paint, px, span, Artist, RenderContext};
use crate::error::{Error, Result};
use crate::style::{Color, TAB10};
use crate::transform::{DataLimits, Interval, Scale, Transform};

/// Which way bars grow from their base.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BarOrientation {
    /// Upward along y, from positions on x, as matplotlib's `bar`.
    #[default]
    Vertical,
    /// Rightward along x, from positions on y, as matplotlib's `barh`.
    Horizontal,
}

impl FromStr for BarOrientation {
    type Err = Error;

    /// Parse `"vertical"` or `"horizontal"`.
    fn from_str(s: &str) -> Result<Self> {
        match s {
            "vertical" => Ok(Self::Vertical),
            "horizontal" => Ok(Self::Horizontal),
            _ => Err(Error::InvalidArgument(format!(
                "'{s}' is not a valid orientation; use 'vertical' or 'horizontal'"
            ))),
        }
    }
}

/// A bar plot: a rectangle for each value, from a base to the base plus
/// the value, centered at its position.
///
/// Create it with [`Axes::bar`](crate::Axes::bar) or
/// [`Axes::barh`](crate::Axes::barh), then chain setters:
///
/// ```
/// let mut fig = sakz::Figure::new();
/// let ax = &mut fig.subplots(1, 1)[0];
/// let x = ax.axis(sakz::AxisName::X).category_positions(["a", "b", "c"]);
/// ax.bar(x, vec![3.0, 5.0, 2.0])
///     .width(0.5)
///     .edgecolor("black")
///     .label("2025");
/// ```
///
/// The "position axis" is the one the positions are on, x for vertical
/// bars, and the "value axis" the other. Bars with a value that cannot be
/// shown, such as NaN, are left out.
#[derive(Clone, Debug)]
pub struct Bar {
    positions: Vec<f64>,
    values: Vec<f64>,
    orientation: BarOrientation,
    /// One base, or one for each bar.
    bottoms: Vec<f64>,
    width: f64,
    offset: f64,
    /// One color, or one for each bar.
    colors: Vec<Color>,
    edgecolor: Option<Color>,
    linewidth: f64,
    alpha: Option<f64>,
    label: Option<String>,
    zorder: f64,
}

impl Bar {
    /// Bars of `values` at `positions`.
    ///
    /// # Panics
    ///
    /// Panics if `positions` and `values` have different lengths.
    pub fn new(
        positions: impl Into<Vec<f64>>,
        values: impl Into<Vec<f64>>,
        orientation: BarOrientation,
    ) -> Self {
        let (positions, values) = (positions.into(), values.into());
        assert_eq!(
            positions.len(),
            values.len(),
            "positions and values must have the same length, got {} and {}",
            positions.len(),
            values.len()
        );
        Self {
            positions,
            values,
            orientation,
            bottoms: vec![0.0],
            width: 0.8,
            offset: 0.0,
            colors: vec![TAB10[0]],
            edgecolor: None,
            linewidth: 1.0,
            alpha: None,
            label: None,
            zorder: 1.0,
        }
    }

    pub fn len(&self) -> usize {
        self.positions.len()
    }

    pub fn is_empty(&self) -> bool {
        self.positions.is_empty()
    }

    /// Size of each bar along the position axis, in data units: the width of
    /// vertical bars and the height of horizontal ones. Default `0.8`.
    pub fn width(&mut self, width: f64) -> &mut Self {
        self.width = width.max(0.0);
        self
    }

    /// Where every bar starts on the value axis: the bottom of vertical bars
    /// and the left of horizontal ones. Default `0`.
    pub fn bottom(&mut self, bottom: f64) -> &mut Self {
        self.bottoms = vec![bottom];
        self
    }

    /// Where each bar starts on the value axis, as for stacking bars on
    /// others.
    ///
    /// # Panics
    ///
    /// Panics unless there is one value, or one for each bar.
    pub fn bottoms(&mut self, bottoms: impl Into<Vec<f64>>) -> &mut Self {
        self.bottoms = self.checked("bottoms", bottoms.into());
        self
    }

    /// Shift of every bar along the position axis, in data units, as for
    /// bars side by side at the same positions. Default `0`.
    pub fn offset(&mut self, offset: f64) -> &mut Self {
        self.offset = offset;
        self
    }

    /// Fill color of every bar.
    pub fn color(&mut self, color: impl Into<Color>) -> &mut Self {
        self.colors = vec![color.into()];
        self
    }

    /// Fill color of each bar.
    ///
    /// # Panics
    ///
    /// Panics unless there is one color, or one for each bar.
    pub fn colors<C: Into<Color>>(&mut self, colors: impl IntoIterator<Item = C>) -> &mut Self {
        let colors = colors.into_iter().map(Into::into).collect();
        self.colors = self.checked("colors", colors);
        self
    }

    /// Color of the outline. Default: no outline.
    pub fn edgecolor(&mut self, color: impl Into<Color>) -> &mut Self {
        self.edgecolor = Some(color.into());
        self
    }

    /// Width of the outline in points, if it has a color. Default `1`.
    pub fn linewidth(&mut self, width: f64) -> &mut Self {
        self.linewidth = width.max(0.0);
        self
    }

    /// Opacity of the bars, replacing the alpha of their colors.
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

    fn checked<T>(&self, name: &str, values: Vec<T>) -> Vec<T> {
        let n = self.len();
        assert!(
            values.len() == 1 || values.len() == n,
            "{name} must have 1 or {n} elements, got {}",
            values.len()
        );
        values
    }

    fn pick<T: Copy>(values: &[T], i: usize) -> T {
        values[if values.len() == 1 { 0 } else { i }]
    }

    /// The extent of the `i`-th bar along the position and value axes, in
    /// data coordinates, or `None` if it has no size to show.
    fn extent(&self, i: usize) -> Option<(Interval, Interval)> {
        let center = self.positions[i] + self.offset;
        let bottom = Self::pick(&self.bottoms, i);
        let top = bottom + self.values[i];
        if !center.is_finite() || !top.is_finite() {
            return None;
        }
        let half = self.width / 2.0;
        Some(((center - half, center + half), (bottom, top)))
    }

    /// Put an extent along the position and value axes into x and y.
    fn to_xy<T>(&self, along: T, value: T) -> (T, T) {
        match self.orientation {
            BarOrientation::Vertical => (along, value),
            BarOrientation::Horizontal => (value, along),
        }
    }

    /// The `i`-th bar in pixels, as two opposite corners, or `None` if it
    /// cannot be shown. A base that cannot be shown on its scale, as zero
    /// on a log scale, is put at the lower view limit.
    fn corners(&self, i: usize, t: &Transform) -> Option<((f64, f64), (f64, f64))> {
        let (along, value) = self.extent(i)?;
        let (x, y) = self.to_xy(along, value);
        let x = (
            pixel(x.0, t.x_scale, t.x_limits, |v| t.x(v))?,
            pixel(x.1, t.x_scale, t.x_limits, |v| t.x(v))?,
        );
        let y = (
            pixel(y.0, t.y_scale, t.y_limits, |v| t.y(v))?,
            pixel(y.1, t.y_scale, t.y_limits, |v| t.y(v))?,
        );
        Some(((x.0, y.0), (x.1, y.1)))
    }

    fn color_of(&self, i: usize) -> Color {
        let color = Self::pick(&self.colors, i);
        self.alpha.map_or(color, |a| color.with_alpha(a))
    }

    fn rectangle(&self, ctx: &RenderContext, a: (f64, f64), b: (f64, f64), fill: Color) -> Path {
        let d = format!(
            "M{} {}H{}V{}H{}Z",
            px(a.0),
            px(a.1),
            px(b.0),
            px(b.1),
            px(a.0)
        );
        let mut path = paint(Path::new().set("d", d), "fill", fill);
        if let Some(edge) = self.edgecolor.filter(|_| self.linewidth > 0.0) {
            let edge = self.alpha.map_or(edge, |a| edge.with_alpha(a));
            path = paint(path, "stroke", edge)
                .set("stroke-width", px(ctx.points_to_pixels(self.linewidth)));
        }
        path
    }
}

/// The pixel of `v` on an axis with `scale` and `lim`, through `to_pixels`;
/// for a value that cannot be shown, as zero on a log scale, the lower limit.
pub(super) fn pixel(
    v: f64,
    scale: Scale,
    lim: Interval,
    to_pixels: impl Fn(f64) -> f64,
) -> Option<f64> {
    if scale.is_valid(v) {
        Some(to_pixels(v))
    } else if v.is_finite() {
        Some(to_pixels(lim.0.min(lim.1)))
    } else {
        None
    }
}

impl Artist for Bar {
    fn data_limits(&self, scales: [Scale; 3]) -> Option<DataLimits> {
        let (along_scale, value_scale) = self.to_xy(scales[0], scales[1]);
        // NOTE: Each axis on its own, so that a base that cannot be shown,
        // as zero on a log scale, still leaves the width of the bar
        let extents: Vec<(Interval, Interval)> =
            (0..self.len()).filter_map(|i| self.extent(i)).collect();
        let along = span(
            &mut extents.iter().flat_map(|(a, _)| [a.0, a.1]),
            along_scale,
        )?;
        let value = span(
            &mut extents.iter().flat_map(|(_, v)| [v.0, v.1]),
            value_scale,
        )?;
        let (x, y) = self.to_xy(along, value);
        Some(DataLimits { x, y, z: None })
    }

    fn render(&self, ctx: &RenderContext) -> Group {
        let mut group = Group::new();
        if ctx.projection.is_some() {
            // NOTE: Bars in 3D axes are drawn with `Bar3D`
            return group;
        }
        for i in 0..self.len() {
            if let Some((a, b)) = self.corners(i, ctx.transform) {
                group = group.add(self.rectangle(ctx, a, b, self.color_of(i)));
            }
        }
        group
    }

    fn legend_handle(&self, ctx: &RenderContext, center: (f64, f64), length: f64) -> Option<Group> {
        let (x, y) = center;
        let (hw, hh) = (length / 2.0, length * 0.35 / 2.0);
        let path = self.rectangle(ctx, (x - hw, y - hh), (x + hw, y + hh), self.color_of(0));
        Some(Group::new().add(path))
    }

    fn display_points(&self, ctx: &RenderContext) -> Vec<(f64, f64)> {
        (0..self.len())
            .filter_map(|i| self.corners(i, ctx.transform))
            .flat_map(|(a, b)| {
                [
                    a,
                    (a.0, b.1),
                    (b.0, a.1),
                    b,
                    ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0),
                ]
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
        let bottoms = self.bottoms.clone();
        match self.orientation {
            BarOrientation::Vertical => [Vec::new(), bottoms, Vec::new()],
            BarOrientation::Horizontal => [bottoms, Vec::new(), Vec::new()],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::artists::Target;
    use crate::transform::Rectangle;

    fn render(bar: &Bar, x_scale: Scale, y_scale: Scale, y_limits: Interval) -> String {
        let transform = Transform {
            rectangle: Rectangle::new(0.0, 0.0, 100.0, 100.0),
            x_limits: (0.0, 10.0),
            y_limits,
            x_scale,
            y_scale,
        };
        let ctx = RenderContext {
            transform: &transform,
            dpi: 72.0,
            projection: None,
            target: Target::Vector,
            id: "test",
        };
        bar.render(&ctx).to_string()
    }

    #[test]
    fn draws_a_rectangle_for_each_bar() {
        let mut bar = Bar::new(
            vec![2.0, 5.0],
            vec![4.0, f64::NAN],
            BarOrientation::Vertical,
        );
        bar.width(2.0);
        let svg = render(&bar, Scale::Linear, Scale::Linear, (0.0, 10.0));
        assert_eq!(svg.matches("<path").count(), 1);
        assert!(svg.contains(r#"d="M10 100H30V60H10Z""#), "{svg}");
    }

    #[test]
    fn grows_rightward_when_horizontal() {
        let mut bar = Bar::new(vec![5.0], vec![3.0], BarOrientation::Horizontal);
        bar.bottom(1.0).offset(1.0);
        let svg = render(&bar, Scale::Linear, Scale::Linear, (0.0, 10.0));
        assert!(svg.contains(r#"d="M10 44H40V36H10Z""#), "{svg}");
        assert_eq!(bar.sticky_edges(), [vec![1.0], vec![], vec![]]);
    }

    #[test]
    fn starts_at_the_lower_limit_on_a_log_scale() {
        let bar = Bar::new(vec![5.0], vec![100.0], BarOrientation::Vertical);
        let svg = render(&bar, Scale::Linear, Scale::Log, (1.0, 1000.0));
        assert!(svg.contains(r#"d="M46 100H54V33.33H46Z""#), "{svg}");
        let limits = bar
            .data_limits([Scale::Linear, Scale::Log, Scale::Linear])
            .unwrap();
        assert_eq!((limits.x, limits.y), ((4.6, 5.4), (100.0, 100.0)));
    }

    #[test]
    fn stacks_on_bottoms() {
        let mut bar = Bar::new(vec![1.0, 2.0], vec![1.0, 2.0], BarOrientation::Vertical);
        bar.bottoms(vec![3.0, 4.0]).colors(["red", "blue"]);
        let limits = bar.data_limits([Scale::Linear; 3]).unwrap();
        assert_eq!(limits.x, (0.6, 2.4));
        assert_eq!(limits.y, (3.0, 6.0));
        let svg = render(&bar, Scale::Linear, Scale::Linear, (0.0, 10.0));
        assert!(svg.contains("#ff0000") && svg.contains("#0000ff"));
    }

    #[test]
    #[should_panic(expected = "bottoms must have 1 or 2 elements")]
    fn checks_the_number_of_bottoms() {
        Bar::new(vec![1.0, 2.0], vec![1.0, 2.0], BarOrientation::Vertical).bottoms(vec![0.0; 3]);
    }
}
