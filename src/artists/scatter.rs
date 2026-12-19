use svg::node::element::{Circle, Group};

use super::{px, Artist, RenderContext};
use crate::style::Color;
use crate::transform::{DataLimits, Scale, Transform};

/// A scatter plot: one marker at each `(x, y)`.
///
/// Create it with [`Axes::scatter`](crate::Axes::scatter), then chain setters:
///
/// ```
/// let mut fig = sakz::Figure::new();
/// fig.gca().scatter(vec![1.0, 2.0], vec![3.0, 4.0]).color("red").size(64.0);
/// ```
#[derive(Clone, Debug)]
pub struct Scatter {
    x: Vec<f64>,
    y: Vec<f64>,
    size: f64,
    color: Color,
    label: Option<String>,
    zorder: f64,
}

impl Scatter {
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
        Self {
            x,
            y,
            size: 36.0,
            color: crate::style::TAB10[0],
            label: None,
            zorder: 1.0,
        }
    }

    /// Marker area in points squared, like matplotlib's `s`. Default `36`.
    pub fn size(&mut self, size: f64) -> &mut Self {
        self.size = size;
        self
    }

    /// Marker color.
    pub fn color(&mut self, color: impl Into<Color>) -> &mut Self {
        self.color = color.into();
        self
    }

    /// Label shown in the legend.
    pub fn label(&mut self, label: impl Into<String>) -> &mut Self {
        self.label = Some(label.into());
        self
    }

    /// Drawing order; artists with a lower zorder are drawn first. Default `1`.
    pub fn zorder(&mut self, zorder: f64) -> &mut Self {
        self.zorder = zorder;
        self
    }

    pub fn len(&self) -> usize {
        self.x.len()
    }

    pub fn is_empty(&self) -> bool {
        self.x.is_empty()
    }

    fn points(&self) -> impl Iterator<Item = (f64, f64)> + '_ {
        self.x.iter().copied().zip(self.y.iter().copied())
    }

    fn style_group(&self) -> Group {
        Group::new()
            .set("fill", self.color.to_hex_rgb())
            .set("fill-opacity", self.color.a)
    }

    fn marker(&self, ctx: &RenderContext, (x, y): (f64, f64)) -> Circle {
        // NOTE: `size` is an area, as in matplotlib
        let radius = ctx.points_to_px(self.size.max(0.0).sqrt()) / 2.0;
        Circle::new()
            .set("cx", px(x))
            .set("cy", px(y))
            .set("r", px(radius))
    }
}

impl Artist for Scatter {
    fn data_limits(&self, xscale: Scale, yscale: Scale) -> Option<DataLimits> {
        DataLimits::from_points(self.points(), xscale, yscale)
    }

    fn render(&self, ctx: &RenderContext) -> Group {
        let mut group = self.style_group();
        for (x, y) in self.points() {
            if let Some(center) = ctx.transform.apply(x, y) {
                group = group.add(self.marker(ctx, center));
            }
        }
        group
    }

    fn legend_handle(&self, ctx: &RenderContext, center: (f64, f64)) -> Option<Group> {
        Some(self.style_group().add(self.marker(ctx, center)))
    }

    fn display_points(&self, transform: &Transform) -> Vec<(f64, f64)> {
        self.points()
            .filter_map(|(x, y)| transform.apply(x, y))
            .collect()
    }

    fn zorder(&self) -> f64 {
        self.zorder
    }

    fn label(&self) -> Option<&str> {
        self.label.as_deref()
    }
}
