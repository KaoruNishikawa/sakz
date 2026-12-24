use svg::node::element::Group;

use super::blocks::{self, Face, Facing};
use super::heatmap::check_rows;
use super::{px, span, Artist, RenderContext};
use crate::projection::{Point3, Projection3D};
use crate::style::{Color, ColorMapping, Colormap, TAB10};
use crate::transform::{DataLimits, Scale};

/// Where light falls on a shaded [`Surface`] from, in the unit space of the
/// axes: matplotlib's, from an azimuth of 225° and an altitude of 19.47°.
const LIGHT: Point3 = (-2.0 / 3.0, -2.0 / 3.0, 1.0 / 3.0);

/// How the faces of a [`Surface`] are colored.
#[derive(Clone, Debug, PartialEq)]
pub enum SurfaceColor {
    /// Every face in one color.
    Single(Color),
    /// Each face by its height, the mean of its corners, through a colormap.
    Heights(Colormap),
}

/// A surface over a grid: the height `z[j][i]` at `(x[i], y[j])`, drawn as a
/// face between each four neighboring points. Axes holding it are drawn in
/// 3D.
///
/// Create it with [`Axes::surface`](crate::Axes::surface), then chain
/// setters:
///
/// ```
/// let mut fig = sakz::Figure::new();
/// let x = vec![0.0, 1.0, 2.0];
/// let z = vec![vec![0.0, 1.0, 0.0], vec![1.0, 3.0, 1.0], vec![0.0, 1.0, 0.0]];
/// fig.subplots(1, 1)[0]
///     .surface(x.clone(), x, z)
///     .colormap("viridis")
///     .edgecolor("black");
/// ```
///
/// `x` and `y` should be in increasing or decreasing order. Faces with a
/// corner that cannot be shown, such as NaN, are left out. Every face is a
/// path in each quarter of a turn, so large grids make large SVG files: 30
/// by 30 points are about 5 MB with the default rotation of 72 frames, and
/// 3 MB with 36.
#[derive(Clone, Debug)]
pub struct Surface {
    x: Vec<f64>,
    y: Vec<f64>,
    /// Rows of heights, one for each y, with one height for each x.
    z: Vec<Vec<f64>>,
    color: SurfaceColor,
    color_scale: Scale,
    color_range: (Option<f64>, Option<f64>),
    /// `None` to shade faces in one color only.
    shade: Option<bool>,
    edgecolor: Option<Color>,
    linewidth: f64,
    alpha: Option<f64>,
    zorder: f64,
}

impl Surface {
    /// A surface through the heights `z[j][i]` at `(x[i], y[j])`.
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
        let (x, y, z) = (x.into(), y.into(), z.into());
        check_rows("z", &z, x.len(), y.len());
        Self {
            x,
            y,
            z,
            color: SurfaceColor::Single(TAB10[0]),
            color_scale: Scale::Linear,
            color_range: (None, None),
            shade: None,
            edgecolor: None,
            linewidth: 0.5,
            alpha: None,
            zorder: 1.0,
        }
    }

    /// The number of faces, one between each four neighboring points.
    pub fn len(&self) -> usize {
        self.x.len().saturating_sub(1) * self.y.len().saturating_sub(1)
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Color every face with `color`.
    pub fn color(&mut self, color: impl Into<Color>) -> &mut Self {
        self.color = SurfaceColor::Single(color.into());
        self
    }

    /// Color each face by its height through `colormap`, a [`Colormap`] or
    /// the name of a built-in one.
    pub fn colormap(&mut self, colormap: impl Into<Colormap>) -> &mut Self {
        self.color = SurfaceColor::Heights(colormap.into());
        self
    }

    /// How heights are spread over the colormap. Default linear; on a log
    /// scale, faces that are not above 0 have no color.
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

    /// Whether faces are darker the more they turn away from the light, as
    /// in matplotlib. Default: shaded in one color, and not through a
    /// colormap, so that the colors match those of a colorbar.
    pub fn shade(&mut self, shade: bool) -> &mut Self {
        self.shade = Some(shade);
        self
    }

    /// Color of the edges of the faces. Default: no edges.
    pub fn edgecolor(&mut self, color: impl Into<Color>) -> &mut Self {
        self.edgecolor = Some(color.into());
        self
    }

    /// Width of the edges in points, if they have a color. Default `0.5`.
    pub fn linewidth(&mut self, width: f64) -> &mut Self {
        self.linewidth = width.max(0.0);
        self
    }

    /// Opacity of the faces, replacing the alpha of their colors.
    pub fn alpha(&mut self, alpha: f64) -> &mut Self {
        self.alpha = Some(alpha.clamp(0.0, 1.0));
        self
    }

    /// Drawing order; artists with a lower zorder are drawn first. Default `1`.
    pub fn zorder(&mut self, zorder: f64) -> &mut Self {
        self.zorder = zorder;
        self
    }

    fn mapping(&self) -> Option<ColorMapping> {
        let SurfaceColor::Heights(colormap) = &self.color else {
            return None;
        };
        Some(ColorMapping::new(
            colormap.clone(),
            self.color_scale,
            self.z.iter().flatten().copied(),
            self.color_range,
        ))
    }

    /// The faces that can be shown, as their corners in the unit space, in
    /// order around them, with their colors.
    fn cells(&self, projection: &Projection3D) -> Vec<([Point3; 4], Color)> {
        let mapping = self.mapping();
        let shade = self
            .shade
            .unwrap_or(matches!(self.color, SurfaceColor::Single(_)));
        let mut cells = Vec::new();
        for j in 0..self.y.len().saturating_sub(1) {
            for i in 0..self.x.len().saturating_sub(1) {
                let nodes = [(i, j), (i + 1, j), (i + 1, j + 1), (i, j + 1)];
                let corners: Option<Vec<Point3>> = nodes
                    .iter()
                    .map(|&(i, j)| projection.unit_point((self.x[i], self.y[j], self.z[j][i])))
                    .collect();
                let Some(corners) = corners else {
                    continue;
                };
                let corners: [Point3; 4] = corners.try_into().expect("four corners");
                let height = nodes.iter().map(|&(i, j)| self.z[j][i]).sum::<f64>() / 4.0;
                let color = match (&self.color, &mapping) {
                    (SurfaceColor::Single(color), _) => Some(*color),
                    (SurfaceColor::Heights(_), Some(mapping)) => mapping.color(height),
                    (SurfaceColor::Heights(_), None) => None,
                };
                let Some(mut color) = color else {
                    continue;
                };
                if shade {
                    color = blocks::shaded(color, brightness(&corners));
                }
                cells.push((corners, self.alpha.map_or(color, |a| color.with_alpha(a))));
            }
        }
        cells
    }

    /// The faces seen from `facing`, from back to front.
    ///
    /// Seen from any direction, a line of sight passes over the cells of the
    /// grid in order along x and along y, so a cell farther along x, or as
    /// far along x and farther along y, is never in front.
    fn faces(cells: &[([Point3; 4], Color)], facing: Facing, style: Edges) -> Vec<Face> {
        let toward = |v: f64, high: bool| if high { v } else { -v };
        let center = |corners: &[Point3; 4]| {
            (
                corners.iter().map(|c| c.0).sum::<f64>(),
                corners.iter().map(|c| c.1).sum::<f64>(),
            )
        };
        let mut order: Vec<&([Point3; 4], Color)> = cells.iter().collect();
        order.sort_by(|a, b| {
            let (a, b) = (center(&a.0), center(&b.0));
            toward(a.0, facing.x)
                .total_cmp(&toward(b.0, facing.x))
                .then(toward(a.1, facing.y).total_cmp(&toward(b.1, facing.y)))
        });
        order
            .into_iter()
            .map(|(corners, color)| {
                let mut run = corners.to_vec();
                // NOTE: Filling closes the run anyway, so the first corner
                // is repeated only for the edges, which keeps SVG output
                // smaller. Sealing needs only one of the two faces along an
                // edge to outline it, and the face before along x does
                if style == Edges::Lines {
                    run.push(corners[0]);
                }
                Face {
                    corners: run,
                    color: *color,
                    sealed: style == Edges::Sealed,
                }
            })
            .collect()
    }
}

/// What is drawn along the edges of the faces of a [`Surface`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Edges {
    /// Nothing, as for faces that are not opaque.
    None,
    /// Lines in their own color.
    Lines,
    /// Each face's outline in its own color, which closes the gaps that
    /// anti-aliasing leaves where faces meet.
    Sealed,
}

/// Width in pixels of the outlines that seal faces together.
const SEAL_WIDTH: f64 = 1.0;

/// How bright a face through `corners` is in the light, from `0.3` facing
/// away from it to `1` facing it, as in matplotlib.
fn brightness(corners: &[Point3; 4]) -> f64 {
    let minus = |a: Point3, b: Point3| (a.0 - b.0, a.1 - b.1, a.2 - b.2);
    let (d1, d2) = (minus(corners[2], corners[0]), minus(corners[3], corners[1]));
    let normal = (
        d1.1 * d2.2 - d1.2 * d2.1,
        d1.2 * d2.0 - d1.0 * d2.2,
        d1.0 * d2.1 - d1.1 * d2.0,
    );
    let length = (normal.0 * normal.0 + normal.1 * normal.1 + normal.2 * normal.2).sqrt();
    if length == 0.0 {
        return 1.0;
    }
    // NOTE: The side facing up, whichever way the grid runs
    let up = if normal.2 < 0.0 { -1.0 } else { 1.0 } / length;
    let cosine = (normal.0 * LIGHT.0 + normal.1 * LIGHT.1 + normal.2 * LIGHT.2) * up;
    0.3 + 0.7 * (cosine + 1.0) / 2.0
}

impl Artist for Surface {
    fn data_limits(&self, scales: [Scale; 3]) -> Option<DataLimits> {
        Some(DataLimits {
            x: span(&mut self.x.iter().copied(), scales[0])?,
            y: span(&mut self.y.iter().copied(), scales[1])?,
            z: Some(span(&mut self.z.iter().flatten().copied(), scales[2])?),
        })
    }

    fn render(&self, ctx: &RenderContext) -> Group {
        let Some(projection) = ctx.projection else {
            return Group::new();
        };
        let cells = self.cells(projection);
        let edge = self
            .edgecolor
            .filter(|_| self.linewidth > 0.0)
            .map(|e| self.alpha.map_or(e, |a| e.with_alpha(a)));
        let (group, edges) = match edge {
            Some(_) => (blocks::edge_group(ctx, edge, self.linewidth), Edges::Lines),
            None if cells.iter().all(|(_, color)| color.a >= 1.0) => (
                Group::new()
                    .set("stroke-width", px(SEAL_WIDTH))
                    .set("stroke-linejoin", "round"),
                Edges::Sealed,
            ),
            None => (Group::new(), Edges::None),
        };
        blocks::render_faces(
            ctx,
            projection,
            &|facing| Self::faces(&cells, facing, edges),
            group,
        )
    }

    fn display_points(&self, ctx: &RenderContext) -> Vec<(f64, f64)> {
        let Some(projection) = ctx.projection else {
            return Vec::new();
        };
        let camera = projection.camera();
        self.cells(projection)
            .iter()
            .flat_map(|(corners, _)| corners.map(|c| camera.project(c)))
            .collect()
    }

    fn zorder(&self) -> f64 {
        self.zorder
    }

    fn color_mapping(&self) -> Option<ColorMapping> {
        self.mapping()
    }

    fn sticky_edges(&self) -> [Vec<f64>; 3] {
        let ends = |values: &[f64]| {
            [values.first(), values.last()]
                .into_iter()
                .flatten()
                .copied()
                .collect()
        };
        [ends(&self.x), ends(&self.y), Vec::new()]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::artists::Target;
    use crate::projection::{Rotation, View};
    use crate::transform::{Rectangle, Transform};

    fn projection(rotation: Option<Rotation>, elevation: f64) -> Projection3D {
        Projection3D {
            rectangle: Rectangle::new(0.0, 0.0, 200.0, 200.0),
            limits: [(0.0, 2.0), (0.0, 2.0), (0.0, 4.0)],
            scales: [Scale::Linear; 3],
            view: View {
                rotation,
                elevation,
                ..View::default()
            },
        }
    }

    fn render(surface: &Surface, projection: &Projection3D) -> String {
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
            target: Target::Vector,
            id: "test",
        };
        surface.render(&ctx).to_string()
    }

    fn peak() -> Surface {
        let x = vec![0.0, 1.0, 2.0];
        let z = vec![
            vec![0.0, 1.0, 0.0],
            vec![1.0, 4.0, 1.0],
            vec![0.0, 1.0, f64::NAN],
        ];
        Surface::new(x.clone(), x, z)
    }

    #[test]
    fn spans_the_grid_and_the_heights() {
        let surface = peak();
        assert_eq!(surface.len(), 4);
        let limits = surface.data_limits([Scale::Linear; 3]).unwrap();
        assert_eq!(
            (limits.x, limits.y, limits.z),
            ((0.0, 2.0), (0.0, 2.0), Some((0.0, 4.0)))
        );
    }

    #[test]
    fn leaves_out_faces_with_missing_corners() {
        assert_eq!(peak().cells(&projection(None, 30.0)).len(), 3);
    }

    #[test]
    fn draws_faces_farther_along_x_then_y_first() {
        let surface = Surface::new(
            vec![0.0, 1.0, 2.0],
            vec![0.0, 1.0, 2.0],
            vec![vec![0.0; 3]; 3],
        );
        let cells = surface.cells(&projection(None, 30.0));
        // NOTE: From the default view, the viewer is on the high side of x
        // and the low side of y
        let facing = Facing {
            x: true,
            y: false,
            z: true,
        };
        let corners: Vec<Point3> = Surface::faces(&cells, facing, Edges::None)
            .iter()
            .map(|face| face.corners[0])
            .collect();
        let unit = |v: f64| v / 2.0 - 0.5;
        let first = |x: f64, y: f64| (unit(x), unit(y), -0.5);
        assert_eq!(
            corners,
            [
                first(0.0, 1.0),
                first(0.0, 0.0),
                first(1.0, 1.0),
                first(1.0, 0.0)
            ]
        );
    }

    #[test]
    fn shades_faces_by_the_light() {
        let flat = [
            (0.0, 0.0, 0.0),
            (1.0, 0.0, 0.0),
            (1.0, 1.0, 0.0),
            (0.0, 1.0, 0.0),
        ];
        // NOTE: The light is a third of the way up
        assert!((brightness(&flat) - (0.3 + 0.7 * (4.0 / 3.0) / 2.0)).abs() < 1e-12);
        let mut reversed = flat;
        reversed.reverse();
        assert_eq!(brightness(&reversed), brightness(&flat));
        // NOTE: The light is toward low x, which a face rising along x faces
        let rising = [
            (0.0, 0.0, 0.0),
            (1.0, 0.0, 1.0),
            (1.0, 1.0, 1.0),
            (0.0, 1.0, 0.0),
        ];
        let falling = [
            (0.0, 0.0, 1.0),
            (1.0, 0.0, 0.0),
            (1.0, 1.0, 0.0),
            (0.0, 1.0, 1.0),
        ];
        assert!(brightness(&rising) > brightness(&flat));
        assert!(brightness(&flat) > brightness(&falling));
    }

    #[test]
    fn shades_only_one_color_unless_asked() {
        let mut surface = peak();
        surface.color("red");
        let colors = |s: &Surface| -> Vec<Color> {
            s.cells(&projection(None, 30.0))
                .iter()
                .map(|c| c.1)
                .collect()
        };
        assert!(colors(&surface).iter().all(|c| c.r < 1.0));
        surface.colormap("viridis");
        let mapping = surface.color_mapping().unwrap();
        assert_eq!(colors(&surface)[0], mapping.color(1.5).unwrap());
        surface.shade(true);
        assert_ne!(colors(&surface)[0], mapping.color(1.5).unwrap());
    }

    #[test]
    fn seals_opaque_faces_and_draws_edges_on_request() {
        let projection = projection(None, 30.0);
        let svg = render(&peak(), &projection);
        assert_eq!(svg.matches("<path").count(), 3);
        assert!(svg.contains(r#"stroke-width="1""#), "{svg}");
        assert_eq!(svg.matches(" stroke=").count(), 3, "{svg}");
        let mut surface = peak();
        surface.alpha(0.5);
        assert!(!render(&surface, &projection).contains("stroke"));
        surface.edgecolor("black");
        let svg = render(&surface, &projection);
        assert_eq!(svg.matches(" stroke=").count(), 1, "{svg}");
    }

    #[test]
    fn turns_with_the_view() {
        let rotation = Rotation {
            period: 4.0,
            frames: 8,
        };
        let svg = render(&peak(), &projection(Some(rotation), 30.0));
        assert_eq!(svg.matches(r#"attributeName="visibility""#).count(), 4);
        assert_eq!(svg.matches("<path").count(), 4 * 3);
    }

    #[test]
    #[should_panic(expected = "z must have a row for each y")]
    fn checks_the_shape_of_z() {
        Surface::new(vec![0.0], vec![0.0, 1.0], vec![vec![1.0]]);
    }
}
