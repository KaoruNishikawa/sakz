use svg::node::element::Group;

use super::blocks::{self, Block};
use super::heatmap::{cell_edges, edge_span, outer_edges};
use super::{Artist, RenderContext};
use crate::projection::Projection3D;
use crate::style::{BuiltinColormap, Color, ColorMapping, Colormap};
use crate::transform::{DataLimits, Scale};

/// A 3D heatmap: a box in each cell of a 3D grid, colored by its value
/// through a colormap. The cell at column `i`, row `j` and layer `k` is
/// centered at `(x[i], y[j], z[k])` and shows `values[k][j][i]`. Axes
/// holding it are drawn in 3D.
///
/// Create it with [`Axes::heatmap3d`](crate::Axes::heatmap3d), then chain
/// setters:
///
/// ```
/// let mut fig = sakz::Figure::new();
/// let values = vec![vec![vec![1.0, 2.0], vec![3.0, 4.0]], vec![vec![5.0, 6.0], vec![7.0, f64::NAN]]];
/// fig.subplots(1, 1)[0]
///     .heatmap3d(vec![0.0, 1.0], vec![0.0, 1.0], vec![0.0, 1.0], values)
///     .colormap("plasma")
///     .size(0.5);
/// ```
///
/// Cells span the grid as those of a [`Heatmap`](super::Heatmap) do, and
/// boxes take [`Heatmap3D::size`] of their cell, so that the boxes inside
/// can be seen between the outer ones. Cells with a value that has no
/// color, such as NaN, are left empty: set values to NaN to show only some.
#[derive(Clone, Debug)]
pub struct Heatmap3D {
    x: Vec<f64>,
    y: Vec<f64>,
    z: Vec<f64>,
    /// Layers of values, one for each z, each with a row for each y and a
    /// value for each x.
    values: Vec<Vec<Vec<f64>>>,
    size: f64,
    colormap: Colormap,
    color_scale: Scale,
    color_range: (Option<f64>, Option<f64>),
    shade: bool,
    edgecolor: Option<Color>,
    linewidth: f64,
    alpha: Option<f64>,
    zorder: f64,
}

impl Heatmap3D {
    /// Boxes in each cell of the grid of `x`, `y` and `z`, showing
    /// `values[k][j][i]` at `(x[i], y[j], z[k])`.
    ///
    /// # Panics
    ///
    /// Panics unless `values` has a layer for each z, each layer a row for
    /// each y, and each row a value for each x.
    pub fn new(
        x: impl Into<Vec<f64>>,
        y: impl Into<Vec<f64>>,
        z: impl Into<Vec<f64>>,
        values: impl Into<Vec<Vec<Vec<f64>>>>,
    ) -> Self {
        let (x, y, z, values) = (x.into(), y.into(), z.into(), values.into());
        assert_eq!(
            values.len(),
            z.len(),
            "values must have a layer for each z: {} layers, got {}",
            z.len(),
            values.len()
        );
        for (k, layer) in values.iter().enumerate() {
            assert_eq!(
                layer.len(),
                y.len(),
                "each layer of values must have a row for each y: {} rows, got {} in layer {k}",
                y.len(),
                layer.len()
            );
            for (j, row) in layer.iter().enumerate() {
                assert_eq!(
                    row.len(),
                    x.len(),
                    "each row of values must have a value for each x: {}, got {} in layer {k}, row {j}",
                    x.len(),
                    row.len()
                );
            }
        }
        Self {
            x,
            y,
            z,
            values,
            size: 0.6,
            colormap: BuiltinColormap::Viridis.into(),
            color_scale: Scale::Linear,
            color_range: (None, None),
            shade: true,
            edgecolor: None,
            linewidth: 0.5,
            alpha: None,
            zorder: 1.0,
        }
    }

    /// The number of cells.
    pub fn len(&self) -> usize {
        self.x.len() * self.y.len() * self.z.len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// How much of its cell each box takes along each axis, from `0` to `1`,
    /// where boxes of neighboring cells touch. Default `0.6`.
    pub fn size(&mut self, size: f64) -> &mut Self {
        self.size = size.clamp(0.0, 1.0);
        self
    }

    /// The colormap values are mapped through: a [`Colormap`] or the name of
    /// a built-in one. Default `"viridis"`.
    pub fn colormap(&mut self, colormap: impl Into<Colormap>) -> &mut Self {
        self.colormap = colormap.into();
        self
    }

    /// How values are spread over the colormap. Default linear; on a log
    /// scale, values that are not positive have no color.
    pub fn color_scale(&mut self, scale: Scale) -> &mut Self {
        self.color_scale = scale;
        self
    }

    /// The values mapped to the two ends of the colormap; `None` for an end
    /// keeps it at the lowest or highest value.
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

    /// Opacity of the boxes, replacing the alpha of the colormap.
    pub fn alpha(&mut self, alpha: f64) -> &mut Self {
        self.alpha = Some(alpha.clamp(0.0, 1.0));
        self
    }

    /// Drawing order; artists with a lower zorder are drawn first. Default `1`.
    pub fn zorder(&mut self, zorder: f64) -> &mut Self {
        self.zorder = zorder;
        self
    }

    fn mapping(&self) -> ColorMapping {
        ColorMapping::new(
            self.colormap.clone(),
            self.color_scale,
            self.values.iter().flatten().flatten().copied(),
            self.color_range,
        )
    }

    /// The boxes in the unit space of the projection.
    fn blocks(&self, projection: &Projection3D) -> Vec<Block> {
        // NOTE: Each box is its cell shrunk around the center, on the scale
        // of each axis
        let spans = |centers: &[f64], axis: usize| -> Vec<Option<(f64, f64)>> {
            let scale = projection.scales[axis];
            let edges = cell_edges(centers, scale);
            centers
                .iter()
                .enumerate()
                .map(|(i, &center)| {
                    let valid = [center, edges[i], edges[i + 1]]
                        .iter()
                        .all(|v| scale.is_valid(*v));
                    valid.then(|| {
                        let center = scale.forward(center);
                        let toward = |edge: f64| {
                            scale.inverse(center + (scale.forward(edge) - center) * self.size)
                        };
                        (toward(edges[i]), toward(edges[i + 1]))
                    })
                })
                .collect()
        };
        let (xs, ys, zs) = (spans(&self.x, 0), spans(&self.y, 1), spans(&self.z, 2));
        let mapping = self.mapping();
        let mut blocks = Vec::new();
        for (k, layer) in self.values.iter().enumerate() {
            for (j, row) in layer.iter().enumerate() {
                for (i, &value) in row.iter().enumerate() {
                    let (Some(x), Some(y), Some(z)) = (xs[i], ys[j], zs[k]) else {
                        continue;
                    };
                    let Some(color) = mapping.color(value) else {
                        continue;
                    };
                    let (Some(a), Some(b)) = (
                        projection.unit_point((x.0, y.0, z.0)),
                        projection.unit_point((x.1, y.1, z.1)),
                    ) else {
                        continue;
                    };
                    blocks.push(Block {
                        lo: (a.0.min(b.0), a.1.min(b.1), a.2.min(b.2)),
                        hi: (a.0.max(b.0), a.1.max(b.1), a.2.max(b.2)),
                        color: self.alpha.map_or(color, |a| color.with_alpha(a)),
                    });
                }
            }
        }
        blocks
    }
}

impl Artist for Heatmap3D {
    fn data_limits(&self, scales: [Scale; 3]) -> Option<DataLimits> {
        Some(DataLimits {
            x: edge_span(&cell_edges(&self.x, scales[0]), scales[0])?,
            y: edge_span(&cell_edges(&self.y, scales[1]), scales[1])?,
            z: Some(edge_span(&cell_edges(&self.z, scales[2]), scales[2])?),
        })
    }

    fn render(&self, ctx: &RenderContext) -> Group {
        let Some(projection) = ctx.projection else {
            return Group::new();
        };
        let edge = self
            .edgecolor
            .map(|e| self.alpha.map_or(e, |a| e.with_alpha(a)));
        let group = blocks::edge_group(ctx, edge, self.linewidth);
        blocks::render(ctx, projection, &self.blocks(projection), self.shade, group)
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

    fn color_mapping(&self) -> Option<ColorMapping> {
        Some(self.mapping())
    }

    fn sticky_edges(&self) -> [Vec<f64>; 3] {
        [
            outer_edges(&self.x),
            outer_edges(&self.y),
            outer_edges(&self.z),
        ]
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
            limits: [(-0.5, 1.5), (-0.5, 1.5), (-0.5, 1.5)],
            scales: [Scale::Linear; 3],
            view: View {
                rotation,
                ..View::default()
            },
        }
    }

    fn render(heatmap: &Heatmap3D, projection: &Projection3D, target: Target) -> String {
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
        heatmap.render(&ctx).to_string()
    }

    fn cube() -> Heatmap3D {
        let layer = |v: f64| vec![vec![v, v + 1.0], vec![v + 2.0, v + 3.0]];
        let mut values = vec![layer(0.0), layer(4.0)];
        values[1][1][1] = f64::NAN;
        Heatmap3D::new(vec![0.0, 1.0], vec![0.0, 1.0], vec![0.0, 1.0], values)
    }

    #[test]
    fn spans_the_cells() {
        let limits = cube().data_limits([Scale::Linear; 3]).unwrap();
        assert_eq!(limits.x, (-0.5, 1.5));
        assert_eq!(limits.z, Some((-0.5, 1.5)));
        assert_eq!(cube().len(), 8);
    }

    #[test]
    fn shrinks_boxes_within_their_cells() {
        let mut heatmap = cube();
        heatmap.size(0.5);
        let blocks = heatmap.blocks(&projection(None));
        // NOTE: The cell with NaN is left out
        assert_eq!(blocks.len(), 7);
        // NOTE: The first cell spans -0.5..0.5 of the data, and its box
        // -0.25..0.25, which is -0.375..-0.125 of the unit box
        let first = blocks[0];
        assert!((first.lo.0 + 0.375).abs() < 1e-12, "{first:?}");
        assert!((first.hi.2 + 0.125).abs() < 1e-12, "{first:?}");
    }

    #[test]
    fn draws_three_faces_of_each_box() {
        let svg = render(&cube(), &projection(None), Target::Vector);
        assert_eq!(svg.matches("<path").count(), 7 * 3);
    }

    #[test]
    fn turns_with_the_view() {
        let rotation = Rotation {
            period: 4.0,
            frames: 8,
        };
        let svg = render(&cube(), &projection(Some(rotation)), Target::Vector);
        assert_eq!(svg.matches(r#"attributeName="visibility""#).count(), 4);
        assert_eq!(svg.matches("<path").count(), 4 * 7 * 3);
    }

    #[test]
    #[should_panic(expected = "values must have a layer for each z")]
    fn checks_the_shape_of_values() {
        Heatmap3D::new(vec![0.0], vec![0.0], vec![0.0, 1.0], vec![vec![vec![1.0]]]);
    }
}
