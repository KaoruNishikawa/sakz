use svg::node::element::{Group, Path};

use super::blocks::{self, Block};
use super::{paint, polyline_d, span, Artist, RenderContext};
use crate::projection::{Point3, Projection3D};
use crate::style::{Color, ColorMapping, Colormap, TAB10};
use crate::transform::{DataLimits, Interval, Scale};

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
    footprint: Footprint,
    /// Rows of heights, one for each row of the footprint, with one height
    /// for each column.
    heights: Vec<Vec<f64>>,
    bottom: f64,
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
        let footprint = Footprint::Centered {
            x,
            y,
            width: 0.8,
            depth: 0.8,
        };
        Self::with_footprint(footprint, heights)
    }

    /// Bars `heights[j][i]` high on `footprint`, which has a row for each
    /// row of `heights` and a column for each height in it.
    pub(crate) fn with_footprint(footprint: Footprint, heights: Vec<Vec<f64>>) -> Self {
        Self {
            footprint,
            heights,
            bottom: 0.0,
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
        self.heights.iter().map(Vec::len).sum()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Size of each bar along x, in data units. Default `0.8`.
    pub fn width(&mut self, width: f64) -> &mut Self {
        if let Footprint::Centered { width: w, .. } = &mut self.footprint {
            *w = width.max(0.0);
        }
        self
    }

    /// Size of each bar along y, in data units. Default `0.8`.
    pub fn depth(&mut self, depth: f64) -> &mut Self {
        if let Footprint::Centered { depth: d, .. } = &mut self.footprint {
            *d = depth.max(0.0);
        }
        self
    }

    /// Replace the bars with `heights[j][i]` high ones on `footprint`.
    pub(crate) fn set_bars(&mut self, footprint: Footprint, heights: Vec<Vec<f64>>) {
        self.footprint = footprint;
        self.heights = heights;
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

    /// The bars that can be shown on `scales`: two opposite corners of each,
    /// in data coordinates, and its height.
    fn bars(&self, scales: [Scale; 3]) -> impl Iterator<Item = (Point3, Point3, f64)> + '_ {
        self.heights.iter().enumerate().flat_map(move |(j, row)| {
            row.iter().enumerate().filter_map(move |(i, &h)| {
                if !h.is_finite() {
                    return None;
                }
                let ((x0, x1), (y0, y1)) = self.footprint.extent(i, j, scales)?;
                Some(((x0, y0, self.bottom), (x1, y1, self.bottom + h), h))
            })
        })
    }

    /// The heights of the bars, for colors, which do not depend on scales.
    fn shown_heights(&self) -> impl Iterator<Item = f64> + '_ {
        self.bars([Scale::Linear; 3]).map(|(_, _, h)| h)
    }

    fn mapping(&self) -> Option<ColorMapping> {
        let BarColor::Heights(colormap) = &self.color else {
            return None;
        };
        Some(ColorMapping::new(
            colormap.clone(),
            self.color_scale,
            self.shown_heights(),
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
        self.bars(projection.scales)
            .filter_map(|(a, b, h)| {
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

/// Where the bars of a [`Bar3D`] stand on the xy-plane.
#[derive(Clone, Debug)]
pub(crate) enum Footprint {
    /// Centered at each point `(x[i], y[j])`, `width` by `depth` in data
    /// units.
    Centered {
        x: Vec<f64>,
        y: Vec<f64>,
        width: f64,
        depth: f64,
    },
    /// Within each bin between consecutive edges, taking `size` of the bin
    /// in each direction around its center, on the scales of the axes.
    Bins {
        x_edges: Vec<f64>,
        y_edges: Vec<f64>,
        size: f64,
    },
}

impl Footprint {
    /// The extent along x and y of the bar at column `i` and row `j`, or
    /// `None` if it cannot be placed on `scales`.
    fn extent(&self, i: usize, j: usize, scales: [Scale; 3]) -> Option<(Interval, Interval)> {
        match self {
            Footprint::Centered { x, y, width, depth } => {
                let (x, y) = (x[i], y[j]);
                if !x.is_finite() || !y.is_finite() {
                    return None;
                }
                let (hw, hd) = (width / 2.0, depth / 2.0);
                Some(((x - hw, x + hw), (y - hd, y + hd)))
            }
            Footprint::Bins {
                x_edges,
                y_edges,
                size,
            } => {
                let shrink = |lo: f64, hi: f64, scale: Scale| {
                    if !scale.is_valid(lo) || !scale.is_valid(hi) {
                        return None;
                    }
                    let (lo, hi) = (scale.forward(lo), scale.forward(hi));
                    let (center, half) = ((lo + hi) / 2.0, (hi - lo) * size / 2.0);
                    Some((scale.inverse(center - half), scale.inverse(center + half)))
                };
                Some((
                    shrink(x_edges[i], x_edges[i + 1], scales[0])?,
                    shrink(y_edges[j], y_edges[j + 1], scales[1])?,
                ))
            }
        }
    }
}

impl Artist for Bar3D {
    fn data_limits(&self, scales: [Scale; 3]) -> Option<DataLimits> {
        let corners: Vec<(Point3, Point3)> = self.bars(scales).map(|(a, b, _)| (a, b)).collect();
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
            .shown_heights()
            .find_map(|h| self.color_of(h, mapping.as_ref()))?;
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
            animation: crate::projection::Animation::Smil,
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
        // NOTE: Only the faces of the group seen first have a place before
        // their animations start, and each moves through its quarter only,
        // 2 of the 8 frames
        assert_eq!(svg.matches(r#"<path d=""#).count(), 9);
        let moves: Vec<&str> = svg
            .split(r#"<animate attributeName="d" "#)
            .skip(1)
            .map(|rest| &rest[..rest.find("/>").unwrap()])
            .collect();
        assert_eq!(moves.len(), 4 * 9);
        for animation in moves {
            let values = animation.split('"').nth(1).unwrap();
            assert_eq!(values.split(';').count(), 3);
            assert!(animation.contains(r#"dur="1s""#) && !animation.contains("keyTimes"));
        }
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
