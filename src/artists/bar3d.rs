use std::cmp::Ordering;

use svg::node::element::{Group, Path};
use svg::node::Blob;

use super::{
    paint, polyline_d, px, span, write_paint, write_polyline_d, Artist, RenderContext, Target,
};
use crate::projection::{Camera, Point3, Projection3D, Turn};
use crate::style::{Color, ColorMapping, Colormap, TAB10};
use crate::transform::{DataLimits, Scale};

/// Brightness of the sides of bars facing along x and y, relative to their
/// tops, so that the faces of a bar stand apart.
const SHADE_X: f64 = 0.8;
const SHADE_Y: f64 = 0.65;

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

    /// The visible faces of every block from `facing`, from back to front,
    /// as closed runs of corners in the unit space, with their colors.
    fn faces(&self, blocks: &[Block], facing: Facing) -> Vec<(Vec<Point3>, Color)> {
        let mut order: Vec<&Block> = blocks.iter().collect();
        order.sort_by(|a, b| facing.compare(a, b));
        order
            .into_iter()
            .flat_map(|block| {
                let shade = |f: f64| {
                    if self.shade {
                        shaded(block.color, f)
                    } else {
                        block.color
                    }
                };
                facing
                    .faces(block)
                    .into_iter()
                    .zip([shade(SHADE_X), shade(SHADE_Y), block.color])
            })
            .collect()
    }

    /// The color of the edges, if they are drawn.
    fn edge(&self) -> Option<Color> {
        let edge = self.edgecolor.filter(|_| self.linewidth > 0.0)?;
        Some(self.alpha.map_or(edge, |a| edge.with_alpha(a)))
    }

    /// A group drawing the edges of the faces in it.
    fn edge_group(&self, ctx: &RenderContext) -> Group {
        let group = Group::new();
        match self.edge() {
            Some(edge) => paint(group, "stroke", edge)
                .set("stroke-width", px(ctx.points_to_pixels(self.linewidth)))
                .set("stroke-linejoin", "round"),
            None => group,
        }
    }

    /// Write the face through the `corners` seen by `camera`, filled with
    /// `color`, as markup; `animation` writes the elements animating it.
    fn write_face(
        out: &mut String,
        camera: &Camera,
        corners: &[Point3],
        color: Color,
        animation: impl FnOnce(&mut String),
    ) {
        out.push_str(r#"<path d=""#);
        write_polyline_d(out, [corners.iter().map(|u| camera.project(*u))]);
        out.push('"');
        write_paint(out, "fill", color);
        out.push('>');
        animation(out);
        out.push_str("</path>");
    }

    /// The bars as seen in the first frame.
    fn render_still(&self, ctx: &RenderContext, projection: &Projection3D) -> Group {
        let facing = Facing::at(projection.view.azimuth, projection.view.elevation);
        let camera = projection.camera();
        let mut out = String::new();
        for (corners, color) in self.faces(&self.blocks(projection), facing) {
            Self::write_face(&mut out, &camera, &corners, color, |_| {});
        }
        self.edge_group(ctx).add(Blob::new(out))
    }

    /// The bars turning with the view. Which faces are seen, and the order
    /// they are drawn in, change only when the view turns past an axis, so
    /// there is a group of faces for each of the four quarters of the turn,
    /// shown only while the view is in it.
    fn render_turning(&self, ctx: &RenderContext, projection: &Projection3D, turn: &Turn) -> Group {
        let frames = turn.frames();
        let camera = projection.camera();
        let elevation = projection.view.elevation;
        // NOTE: What is seen between a frame and the next, from the middle
        let facings: Vec<Facing> = (0..frames)
            .map(|k| Facing::at(turn.azimuth_at(k as f64 + 0.5), elevation))
            .collect();
        let mut distinct: Vec<Facing> = Vec::new();
        for facing in &facings {
            if !distinct.contains(facing) {
                distinct.push(*facing);
            }
        }

        let blocks = self.blocks(projection);
        let mut group = self.edge_group(ctx);
        for facing in distinct {
            let visible: Vec<bool> = facings.iter().map(|f| *f == facing).collect();
            // NOTE: The faces only need to move right while they are seen
            let keyframes: Vec<usize> = (0..=frames)
                .filter(|&k| {
                    k == 0
                        || k == frames
                        || visible[k - 1]
                        || visible.get(k).copied().unwrap_or(false)
                })
                .collect();
            let mut out = String::new();
            for (corners, color) in self.faces(&blocks, facing) {
                Self::write_face(&mut out, &camera, &corners, color, |out| {
                    turn.write_polyline(out, &[&corners], Some(&keyframes));
                });
            }
            group = group.add(
                Group::new()
                    .set("visibility", if visible[0] { "visible" } else { "hidden" })
                    .add(turn.visibility(&visible))
                    .add(Blob::new(out)),
            );
        }
        group
    }
}

/// A bar as a box in the unit space of a projection.
#[derive(Clone, Copy, Debug)]
struct Block {
    lo: Point3,
    hi: Point3,
    color: Color,
}

impl Block {
    fn center(&self) -> Point3 {
        (
            (self.lo.0 + self.hi.0) / 2.0,
            (self.lo.1 + self.hi.1) / 2.0,
            (self.lo.2 + self.hi.2) / 2.0,
        )
    }
}

/// Which side of the unit box the viewer is on along each axis: `true` for
/// the high side.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Facing {
    x: bool,
    y: bool,
    z: bool,
}

impl Facing {
    fn at(azimuth: f64, elevation: f64) -> Self {
        let (sin_a, cos_a) = azimuth.to_radians().sin_cos();
        let (sin_e, cos_e) = elevation.to_radians().sin_cos();
        Self {
            x: cos_a * cos_e > 0.0,
            y: sin_a * cos_e > 0.0,
            z: sin_e > 0.0,
        }
    }

    /// Which of two blocks is drawn first: the farther one.
    ///
    /// Blocks of a grid in different columns are apart along x, so the one
    /// on the viewer's side along x is in front, whatever their rows; blocks
    /// in the same column are apart along y.
    fn compare(&self, a: &Block, b: &Block) -> Ordering {
        let toward = |v: f64, high: bool| if high { v } else { -v };
        let (a, b) = (a.center(), b.center());
        toward(a.0, self.x)
            .total_cmp(&toward(b.0, self.x))
            .then(toward(a.1, self.y).total_cmp(&toward(b.1, self.y)))
    }

    /// The three faces of `block` the viewer sees: along x, along y and the
    /// top or bottom, each a closed run of corners.
    fn faces(&self, block: &Block) -> [Vec<Point3>; 3] {
        let (lo, hi) = (block.lo, block.hi);
        let pick = |high: bool, l: f64, h: f64| if high { h } else { l };
        let x = pick(self.x, lo.0, hi.0);
        let y = pick(self.y, lo.1, hi.1);
        let z = pick(self.z, lo.2, hi.2);
        let close = |corners: [Point3; 4]| {
            let mut run = corners.to_vec();
            run.push(corners[0]);
            run
        };
        [
            close([
                (x, lo.1, lo.2),
                (x, hi.1, lo.2),
                (x, hi.1, hi.2),
                (x, lo.1, hi.2),
            ]),
            close([
                (lo.0, y, lo.2),
                (hi.0, y, lo.2),
                (hi.0, y, hi.2),
                (lo.0, y, hi.2),
            ]),
            close([
                (lo.0, lo.1, z),
                (hi.0, lo.1, z),
                (hi.0, hi.1, z),
                (lo.0, hi.1, z),
            ]),
        ]
    }
}

/// `color` with its red, green and blue scaled by `factor`.
fn shaded(color: Color, factor: f64) -> Color {
    Color::rgba(
        color.r * factor,
        color.g * factor,
        color.b * factor,
        color.a,
    )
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
        match (ctx.target, projection.turn()) {
            (Target::Vector, Some(turn)) => self.render_turning(ctx, projection, &turn),
            _ => self.render_still(ctx, projection),
        }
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
    fn draws_farther_bars_first() {
        // NOTE: From the default view, at azimuth -60, the viewer is on the
        // high side of x and the low side of y
        let facing = Facing::at(-60.0, 30.0);
        assert_eq!(
            facing,
            Facing {
                x: true,
                y: false,
                z: true
            }
        );
        let blocks: Vec<Block> = [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)]
            .into_iter()
            .map(|(x, y)| Block {
                lo: (x, y, 0.0),
                hi: (x + 0.5, y + 0.5, 1.0),
                color: Color::BLACK,
            })
            .collect();
        let mut order: Vec<&Block> = blocks.iter().collect();
        order.sort_by(|a, b| facing.compare(a, b));
        let starts: Vec<(f64, f64)> = order.iter().map(|b| (b.lo.0, b.lo.1)).collect();
        assert_eq!(starts, [(0.0, 1.0), (0.0, 0.0), (1.0, 1.0), (1.0, 0.0)]);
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
        let still = render(
            &grid(),
            &projection(Some(rotation)),
            Target::Raster {
                width: 1,
                height: 1,
            },
        );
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
