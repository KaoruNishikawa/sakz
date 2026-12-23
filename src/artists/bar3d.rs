use svg::node::element::{Group, Path};

use super::blocks::{self, Block};
use super::{paint, polyline_d, span, Artist, RenderContext};
use crate::projection::{Point3, Projection3D};
use crate::style::{Color, ColorMapping, Colormap, TAB10};
use crate::transform::{DataLimits, Scale};

/// How the bars of a [`Bar3D`] are colored.
#[derive(Clone, Debug, PartialEq)]
pub enum BarColor {
    /// Every bar in one color.
    Single(Color),
    /// Each bar by its height, through a colormap.
    Heights(Colormap),
}

/// 3D bars over a grid: a box at each point `(x[i], y[j])`, from a base up
/// by the height `z[j][i]`, as matplotlib's `bar3d` for a grid. Axes holding
/// it are drawn in 3D.
///
/// Create it with [`Axes::bar3d`](crate::Axes::bar3d), then chain setters:
///
/// ```
/// let mut fig = sakz::Figure::new();
/// fig.subplots(1, 1)[0]
///     .bar3d(vec![0.0, 1.0, 2.0], vec![0.0, 1.0], vec![vec![1.0, 2.0, 3.0], vec![2.0, 4.0, 1.0]])
///     .colormap("viridis")
///     .width(0.6);
/// ```
///
/// The bars are drawn in order from back to front, which is exact as long
/// as they do not overlap: [`Bar3D::width`] and [`Bar3D::depth`] at most the
/// spacing of the grid. Bars with a height that cannot be shown, such as
/// NaN, are left out.
#[derive(Clone, Debug)]
pub struct Bar3D {
    x: Vec<f64>,
    y: Vec<f64>,
    /// Rows of heights, one for each y, with one height for each x.
    heights: Vec<Vec<f64>>,
    bottom: f64,
    width: f64,
    depth: f64,
    color: BarColor,
    color_scale: Scale,
    color_range: (Option<f64>, Option<f64>),
    shade: bool,
    edgecolor: Option<Color>,
    linewidth: f64,
    alpha: Option<f64>,
    label: Option<String>,
    zorder: f64,
}

impl Bar3D {
    /// Bars at each point of the grid of `x` and `y`, `z[j][i]` high at
    /// `(x[i], y[j])`.
    ///
    /// # Panics
    ///
    /// Panics unless `z` has a row for each y, and each row a height for
    /// each x.
    pub fn new(
        x: impl Into<Vec<f64>>,
        y: impl Into<Vec<f64>>,
        z: impl Into<Vec<Vec<f64>>>,
    ) -> Self {
        let (x, y, heights) = (x.into(), y.into(), z.into());
        assert_eq!(
            heights.len(),
            y.len(),
            "z must have a row for each y: {} rows, got {}",
            y.len(),
            heights.len()
        );
        for (j, row) in heights.iter().enumerate() {
            assert_eq!(
                row.len(),
                x.len(),
                "each row of z must have a height for each x: {}, got {} in row {j}",
                x.len(),
                row.len()
            );
        }
        Self {
            x,
            y,
            heights,
            bottom: 0.0,
            width: 0.8,
            depth: 0.8,
            color: BarColor::Single(TAB10[0]),
            color_scale: Scale::Linear,
            color_range: (None, None),
            shade: true,
            edgecolor: None,
            linewidth: 0.5,
            alpha: None,
            label: None,
            zorder: 1.0,
        }
    }

    /// The number of bars, one for each point of the grid.
    pub fn len(&self) -> usize {
        self.x.len() * self.y.len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Size of each bar along x, in data units. Default `0.8`.
    pub fn width(&mut self, width: f64) -> &mut Self {
        self.width = width.max(0.0);
        self
    }

    /// Size of each bar along y, in data units. Default `0.8`.
    pub fn depth(&mut self, depth: f64) -> &mut Self {
        self.depth = depth.max(0.0);
        self
    }

    /// Where every bar starts on z. Default `0`.
    pub fn bottom(&mut self, bottom: f64) -> &mut Self {
        self.bottom = bottom;
        self
    }

    /// Color every bar with `color`.
    pub fn color(&mut self, color: impl Into<Color>) -> &mut Self {
        self.color = BarColor::Single(color.into());
        self
    }

    /// Color each bar by its height through `colormap`, a [`Colormap`] or the
    /// name of a built-in one.
    pub fn colormap(&mut self, colormap: impl Into<Colormap>) -> &mut Self {
        self.color = BarColor::Heights(colormap.into());
        self
    }

    /// How heights are spread over the colormap. Default linear; on a log
    /// scale, heights that are not positive have no color.
    pub fn color_scale(&mut self, scale: Scale) -> &mut Self {
        self.color_scale = scale;
        self
    }

    /// The heights mapped to the two ends of the colormap; `None` for an end
    /// keeps it at the lowest or highest height.
    pub fn color_range(
        &mut self,
        min: impl Into<Option<f64>>,
        max: impl Into<Option<f64>>,
    ) -> &mut Self {
        self.color_range = (min.into(), max.into());
        self
    }

    /// Whether the sides are darker than the tops. Default `true`.
    pub fn shade(&mut self, shade: bool) -> &mut Self {
        self.shade = shade;
        self
    }

    /// Color of the edges. Default: no edges.
    pub fn edgecolor(&mut self, color: impl Into<Color>) -> &mut Self {
        self.edgecolor = Some(color.into());
        self
    }

    /// Width of the edges in points, if they have a color. Default `0.5`.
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

    /// Drawing order; artists with a lower zorder are drawn first. Default `1`.
    pub fn zorder(&mut self, zorder: f64) -> &mut Self {
        self.zorder = zorder;
        self
    }

    /// The bars that can be shown: their column, row and height.
    fn bars(&self) -> impl Iterator<Item = (usize, usize, f64)> + '_ {
        self.heights.iter().enumerate().flat_map(move |(j, row)| {
            row.iter()
                .enumerate()
                .filter(move |(i, h)| {
                    h.is_finite() && self.x[*i].is_finite() && self.y[j].is_finite()
                })
                .map(move |(i, h)| (i, j, *h))
        })
    }

    /// Two opposite corners of the bar at column `i` and row `j`, `h` high,
    /// in data coordinates.
    fn corners(&self, i: usize, j: usize, h: f64) -> (Point3, Point3) {
        let (x, y) = (self.x[i], self.y[j]);
        let (hw, hd) = (self.width / 2.0, self.depth / 2.0);
        (
            (x - hw, y - hd, self.bottom),
            (x + hw, y + hd, self.bottom + h),
        )
    }

    fn mapping(&self) -> Option<ColorMapping> {
        let BarColor::Heights(colormap) = &self.color else {
            return None;
        };
        Some(ColorMapping::new(
            colormap.clone(),
            self.color_scale,
            self.bars().map(|(_, _, h)| h),
            self.color_range,
        ))
    }

    /// The color of the top of a bar `h` high, or `None` if it has none.
    fn color_of(&self, h: f64, mapping: Option<&ColorMapping>) -> Option<Color> {
        let color = match &self.color {
            BarColor::Single(color) => *color,
            BarColor::Heights(_) => mapping?.color(h)?,
        };
        Some(self.alpha.map_or(color, |a| color.with_alpha(a)))
    }

    /// The bars as boxes in the unit space of the projection.
    fn blocks(&self, projection: &Projection3D) -> Vec<Block> {
        let mapping = self.mapping();
        // NOTE: A value that cannot be shown, as a base of zero on a log
        // scale, is put at the lower limit, as for 2D bars
        let unit = |(x, y, z): Point3| {
            let fix = |v: f64, axis: usize| {
                if projection.scales[axis].is_valid(v) {
                    v
                } else {
                    let (lo, hi) = projection.limits[axis];
                    lo.min(hi)
                }
            };
            projection.unit_point((fix(x, 0), fix(y, 1), fix(z, 2)))
        };
        self.bars()
            .filter_map(|(i, j, h)| {
                let (a, b) = self.corners(i, j, h);
                let (a, b) = (unit(a)?, unit(b)?);
                Some(Block {
                    lo: (a.0.min(b.0), a.1.min(b.1), a.2.min(b.2)),
                    hi: (a.0.max(b.0), a.1.max(b.1), a.2.max(b.2)),
                    color: self.color_of(h, mapping.as_ref())?,
                })
            })
            .collect()
    }

    /// A group drawing the edges of the faces in it.
    fn edge_group(&self, ctx: &RenderContext) -> Group {
        let edge = self
            .edgecolor
            .map(|e| self.alpha.map_or(e, |a| e.with_alpha(a)));
        blocks::edge_group(ctx, edge, self.linewidth)
    }
}

impl Artist for Bar3D {
    fn data_limits(&self, scales: [Scale; 3]) -> Option<DataLimits> {
        let corners: Vec<(Point3, Point3)> =
            self.bars().map(|(i, j, h)| self.corners(i, j, h)).collect();
        // NOTE: Each axis on its own, so that a base that cannot be shown,
        // as zero on a log scale, still leaves the width of the bar
        let axis = |pick: fn(Point3) -> f64, scale: Scale| {
            span(
                &mut corners.iter().flat_map(|(a, b)| [pick(*a), pick(*b)]),
                scale,
            )
        };
        Some(DataLimits {
            x: axis(|p| p.0, scales[0])?,
            y: axis(|p| p.1, scales[1])?,
            z: Some(axis(|p| p.2, scales[2])?),
        })
    }

    fn render(&self, ctx: &RenderContext) -> Group {
        let Some(projection) = ctx.projection else {
            return Group::new();
        };
        let group = self.edge_group(ctx);
        blocks::render(ctx, projection, &self.blocks(projection), self.shade, group)
    }

    fn legend_handle(&self, ctx: &RenderContext, center: (f64, f64), length: f64) -> Option<Group> {
        let mapping = self.mapping();
        let color = self
            .bars()
            .find_map(|(_, _, h)| self.color_of(h, mapping.as_ref()))?;
        let (x, y) = center;
        let (hw, hh) = (length / 2.0, length * 0.35 / 2.0);
        let d = polyline_d([[
            (x - hw, y - hh),
            (x + hw, y - hh),
            (x + hw, y + hh),
            (x - hw, y + hh),
            (x - hw, y - hh),
        ]]);
        Some(
            self.edge_group(ctx)
                .add(paint(Path::new().set("d", d), "fill", color)),
        )
    }

    fn display_points(&self, ctx: &RenderContext) -> Vec<(f64, f64)> {
        let Some(projection) = ctx.projection else {
            return Vec::new();
        };
        let camera = projection.camera();
        self.blocks(projection)
            .iter()
            .map(|block| camera.project(block.center()))
            .collect()
    }

    fn zorder(&self) -> f64 {
        self.zorder
    }

    fn label(&self) -> Option<&str> {
        self.label.as_deref()
    }

    fn color_mapping(&self) -> Option<ColorMapping> {
        self.mapping()
    }

    fn sticky_edges(&self) -> [Vec<f64>; 3] {
        [Vec::new(), Vec::new(), vec![self.bottom]]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::artists::Target;
    use crate::projection::{Rotation, View};
    use crate::transform::{Rectangle, Transform};

    fn projection(rotation: Option<Rotation>) -> Projection3D {
        Projection3D {
            rectangle: Rectangle::new(0.0, 0.0, 200.0, 200.0),
            limits: [(-0.5, 1.5), (-0.5, 1.5), (0.0, 4.0)],
            scales: [Scale::Linear; 3],
            view: View {
                rotation,
                ..View::default()
            },
        }
    }

    fn render(bars: &Bar3D, projection: &Projection3D, target: Target) -> String {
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
            projection: Some(projection),
            target,
            id: "test",
        };
        bars.render(&ctx).to_string()
    }

    fn grid() -> Bar3D {
        Bar3D::new(
            vec![0.0, 1.0],
            vec![0.0, 1.0],
            vec![vec![1.0, 2.0], vec![3.0, f64::NAN]],
        )
    }

    #[test]
    fn spans_the_bars() {
        let limits = grid().data_limits([Scale::Linear; 3]).unwrap();
        assert_eq!(limits.x, (-0.4, 1.4));
        assert_eq!(limits.y, (-0.4, 1.4));
        assert_eq!(limits.z, Some((0.0, 3.0)));
        assert_eq!(grid().sticky_edges()[2], vec![0.0]);
    }

    #[test]
    fn draws_three_faces_of_each_bar() {
        let svg = render(&grid(), &projection(None), Target::Vector);
        assert_eq!(svg.matches("<path").count(), 9);
        assert!(!svg.contains("<animate"));
    }

    #[test]
    fn turns_with_a_group_for_each_quarter() {
        let rotation = Rotation {
            period: 4.0,
            frames: 8,
        };
        let svg = render(&grid(), &projection(Some(rotation)), Target::Vector);
        assert_eq!(svg.matches(r#"attributeName="visibility""#).count(), 4);
        assert_eq!(svg.matches("<path").count(), 4 * 9);
        assert_eq!(svg.matches(r#"visibility="visible""#).count(), 1);
        // NOTE: Raster output shows the first frame only
        let still = render(&grid(), &projection(Some(rotation)), Target::Raster);
        assert_eq!(still.matches("<path").count(), 9);
    }

    #[test]
    fn colors_by_height() {
        let mut bars = grid();
        bars.colormap("viridis").shade(false);
        let mapping = bars.color_mapping().unwrap();
        assert_eq!(mapping.range, (1.0, 3.0));
        let svg = render(&bars, &projection(None), Target::Vector);
        let top = mapping.color(3.0).unwrap().to_hex_rgb();
        assert_eq!(svg.matches(&format!(r#"fill="{top}""#)).count(), 3);
    }

    #[test]
    #[should_panic(expected = "z must have a row for each y")]
    fn checks_the_shape_of_z() {
        Bar3D::new(vec![0.0], vec![0.0, 1.0], vec![vec![1.0]]);
    }
}
