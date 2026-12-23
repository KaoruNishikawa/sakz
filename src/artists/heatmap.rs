use std::fmt::Write;

use svg::node::element::{Group, Path};
use svg::node::Blob;

use super::{paint, px, write_paint, Artist, RenderContext, Target};
use crate::raster::Layer;
use crate::style::{BuiltinColormap, Color, ColorMapping, Colormap};
use crate::text::{self, HorizontalAlignment, Placement, RichText, VerticalAlignment};
use crate::transform::{DataLimits, Interval, Rectangle, Scale};

/// A heatmap: a grid of cells, each colored by its value through a
/// colormap. The cell at column `i` and row `j` is centered at
/// `(x[i], y[j])` and shows `values[j][i]`.
///
/// Create it with [`Axes::heatmap`](crate::Axes::heatmap), then chain setters:
///
/// ```
/// let mut fig = sakz::Figure::new();
/// fig.subplots(1, 1)[0]
///     .heatmap(vec![0.0, 1.0, 2.0], vec![0.0, 1.0], vec![vec![1.0, 2.0, 3.0], vec![2.0, 4.0, 1.0]])
///     .colormap("magma")
///     .annotate(true);
/// ```
///
/// Cells reach halfway to their neighbors, and as far past the first and
/// last centers as halfway to the next ones, measured on the scale of the
/// axis; `x` and `y` should be in increasing or decreasing order. Cells with
/// a value that has no color, such as NaN, are left empty.
#[derive(Clone, Debug)]
pub struct Heatmap {
    x: Vec<f64>,
    y: Vec<f64>,
    /// Rows of values, one for each y, with one value for each x.
    values: Vec<Vec<f64>>,
    colormap: Colormap,
    color_scale: Scale,
    color_range: (Option<f64>, Option<f64>),
    edgecolor: Option<Color>,
    linewidth: f64,
    alpha: Option<f64>,
    annotation: Option<Annotation>,
    fontsize: f64,
    rasterize: bool,
    zorder: f64,
}

/// How values are written in their cells.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Annotation {
    /// Rounded to hundredths, without trailing zeros.
    Rounded,
    /// With this many decimals.
    Decimals(usize),
}

impl Heatmap {
    /// Cells at each point of the grid of `x` and `y`, showing `values[j][i]`
    /// at `(x[i], y[j])`.
    ///
    /// # Panics
    ///
    /// Panics unless `values` has a row for each y, and each row a value
    /// for each x.
    pub fn new(
        x: impl Into<Vec<f64>>,
        y: impl Into<Vec<f64>>,
        values: impl Into<Vec<Vec<f64>>>,
    ) -> Self {
        let (x, y, values) = (x.into(), y.into(), values.into());
        check_rows("values", &values, x.len(), y.len());
        Self {
            x,
            y,
            values,
            colormap: BuiltinColormap::Viridis.into(),
            color_scale: Scale::Linear,
            color_range: (None, None),
            edgecolor: None,
            linewidth: 0.5,
            alpha: None,
            annotation: None,
            fontsize: 10.0,
            rasterize: false,
            zorder: 1.0,
        }
    }

    /// The number of cells.
    pub fn len(&self) -> usize {
        self.x.len() * self.y.len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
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

    /// Color of lines around each cell. Default: no lines.
    pub fn edgecolor(&mut self, color: impl Into<Color>) -> &mut Self {
        self.edgecolor = Some(color.into());
        self
    }

    /// Width of the lines around cells in points, if they have a color.
    /// Default `0.5`.
    pub fn linewidth(&mut self, width: f64) -> &mut Self {
        self.linewidth = width.max(0.0);
        self
    }

    /// Opacity of the cells, replacing the alpha of the colormap.
    pub fn alpha(&mut self, alpha: f64) -> &mut Self {
        self.alpha = Some(alpha.clamp(0.0, 1.0));
        self
    }

    /// Whether each value is written in its cell, in black or white,
    /// whichever stands out from the cell. Values are rounded to hundredths
    /// unless [`Heatmap::decimals`] says otherwise. Default `false`.
    pub fn annotate(&mut self, annotate: bool) -> &mut Self {
        self.annotation = match (annotate, self.annotation) {
            (false, _) => None,
            (true, Some(annotation)) => Some(annotation),
            (true, None) => Some(Annotation::Rounded),
        };
        self
    }

    /// Write values in their cells with exactly `decimals` decimals.
    pub fn decimals(&mut self, decimals: usize) -> &mut Self {
        self.annotation = Some(Annotation::Decimals(decimals));
        self
    }

    /// Font size of the values written in cells, in points. Default `10`.
    pub fn fontsize(&mut self, size: f64) -> &mut Self {
        self.fontsize = size.max(0.0);
        self
    }

    /// Draw the cells as an image in SVG and PDF output too, as they always
    /// are in raster output, which keeps files of large grids small. Lines
    /// around cells and values written in them stay vector. Default `false`.
    pub fn rasterize(&mut self, rasterize: bool) -> &mut Self {
        self.rasterize = rasterize;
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
            self.values.iter().flatten().copied(),
            self.color_range,
        )
    }

    /// The cells that can be shown, as their corners in pixels, with their
    /// values and colors.
    fn cells(&self, ctx: &RenderContext) -> Vec<Cell> {
        let transform = ctx.transform;
        let pixels = |centers: &[f64], scale: Scale, to_pixels: &dyn Fn(f64) -> f64| {
            cell_edges(centers, scale)
                .into_iter()
                .map(|edge| {
                    if scale.is_valid(edge) {
                        to_pixels(edge)
                    } else {
                        f64::NAN
                    }
                })
                .collect::<Vec<f64>>()
        };
        let xs = pixels(&self.x, transform.x_scale, &|v| transform.x(v));
        let ys = pixels(&self.y, transform.y_scale, &|v| transform.y(v));
        let mapping = self.mapping();
        let color_at = |i: usize, j: usize| -> Option<Color> {
            let edges = [xs[i], xs[i + 1], ys[j], ys[j + 1]];
            if !edges.iter().all(|e| e.is_finite()) {
                return None;
            }
            let color = mapping.color(self.values[j][i])?;
            Some(self.alpha.map_or(color, |a| color.with_alpha(a)))
        };
        let colors: Vec<Vec<Option<Color>>> = (0..self.y.len())
            .map(|j| (0..self.x.len()).map(|i| color_at(i, j)).collect())
            .collect();
        let opaque = |i: usize, j: usize| {
            colors
                .get(j)
                .and_then(|row| row.get(i).copied().flatten())
                .is_some_and(|c| c.a >= 1.0)
        };
        let mut cells = Vec::new();
        for (j, row) in colors.iter().enumerate() {
            for (i, color) in row.iter().enumerate() {
                let Some(color) = *color else {
                    continue;
                };
                // NOTE: Anti-aliased edges are partly transparent, and would
                // show the background as faint lines where cells meet; so an
                // opaque cell reaches under the next ones, drawn over it
                let reach = |from: f64, to: f64, under: bool| {
                    if under && opaque(i, j) {
                        to + OVERLAP.copysign(to - from)
                    } else {
                        to
                    }
                };
                let (x0, y0) = (xs[i], ys[j]);
                let x1 = reach(x0, xs[i + 1], opaque(i + 1, j));
                let y1 = reach(y0, ys[j + 1], opaque(i, j + 1));
                cells.push(Cell {
                    area: Bounds::new(x0, xs[i + 1], y0, ys[j + 1]),
                    fill: Bounds::new(x0, x1, y0, y1),
                    value: self.values[j][i],
                    color,
                });
            }
        }
        cells
    }

    /// Each cell as a path filled with its color.
    ///
    /// The cells are not anti-aliased where the renderer allows, so that
    /// translucent cells do not show the background where they meet either.
    fn render_paths(&self, cells: &[Cell]) -> Group {
        let mut out = String::new();
        for cell in cells {
            out.push_str(r#"<path d=""#);
            cell.fill.write_outline(&mut out);
            out.push('"');
            write_paint(&mut out, "fill", cell.color);
            out.push_str("/>");
        }
        Group::new().add(
            Group::new()
                .set("shape-rendering", "crispEdges")
                .add(Blob::new(out)),
        )
    }

    /// The cells drawn into pixels covering `area`, as an image. Their edges
    /// are rounded to whole pixels, so that cells meet without seams.
    fn render_pixels(&self, cells: &[Cell], area: Rectangle) -> Group {
        let Some(mut layer) = Layer::new(area) else {
            return Group::new();
        };
        for cell in cells {
            let round = |v: f64| v.round() as i32;
            let area = cell.area;
            layer.fill(
                (round(area.left), round(area.top)),
                (round(area.right), round(area.bottom)),
                cell.color,
            );
        }
        Group::new().add(layer.into_image())
    }

    /// Lines around each cell.
    fn render_edges(&self, ctx: &RenderContext, cells: &[Cell]) -> Option<Path> {
        let edge = self.edgecolor.filter(|_| self.linewidth > 0.0)?;
        let edge = self.alpha.map_or(edge, |a| edge.with_alpha(a));
        let mut d = String::new();
        for cell in cells {
            cell.area.write_outline(&mut d);
        }
        let path = Path::new()
            .set("d", d)
            .set("fill", "none")
            .set("stroke-width", px(ctx.points_to_pixels(self.linewidth)));
        Some(paint(path, "stroke", edge))
    }

    /// The values written in their cells.
    fn render_annotations(&self, ctx: &RenderContext, cells: &[Cell]) -> Option<Group> {
        let annotation = self.annotation?;
        let size = ctx.points_to_pixels(self.fontsize);
        let mut group = Group::new();
        for cell in cells {
            let text = match annotation {
                Annotation::Rounded => px(cell.value).to_string(),
                Annotation::Decimals(decimals) => format!("{:.*}", decimals, cell.value),
            };
            let (x, y) = cell.area.center();
            let at = Placement::new(x, y, HorizontalAlignment::Center, VerticalAlignment::Center);
            let color = contrasting(cell.color);
            group = group.add(text::draw(&RichText::plain(text), size, color, false, at));
        }
        Some(group)
    }
}

/// How far, in pixels, an opaque cell reaches under the next ones.
const OVERLAP: f64 = 0.5;

/// A cell in pixels.
#[derive(Clone, Copy, Debug)]
struct Cell {
    area: Bounds,
    /// The area it is filled over, which may reach under its neighbors.
    fill: Bounds,
    value: f64,
    color: Color,
}

/// A rectangle in pixels, by its sides.
#[derive(Clone, Copy, Debug)]
struct Bounds {
    left: f64,
    right: f64,
    top: f64,
    bottom: f64,
}

impl Bounds {
    /// The rectangle between `x0` and `x1`, and `y0` and `y1`, in either order.
    fn new(x0: f64, x1: f64, y0: f64, y1: f64) -> Self {
        Self {
            left: x0.min(x1),
            right: x0.max(x1),
            top: y0.min(y1),
            bottom: y0.max(y1),
        }
    }

    fn center(&self) -> (f64, f64) {
        (
            (self.left + self.right) / 2.0,
            (self.top + self.bottom) / 2.0,
        )
    }

    fn write_outline(&self, out: &mut String) {
        write!(
            out,
            "M{} {}H{}V{}H{}Z",
            px(self.left),
            px(self.top),
            px(self.right),
            px(self.bottom),
            px(self.left)
        )
        .expect("writing to a String");
    }
}

/// Black or white, whichever stands out more from `background`.
fn contrasting(background: Color) -> Color {
    // NOTE: Relative luminance, as in WCAG; black and white contrast equally
    // with a luminance of about 0.18
    let linear = |c: f64| {
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    let luminance = 0.2126 * linear(background.r)
        + 0.7152 * linear(background.g)
        + 0.0722 * linear(background.b);
    if luminance > 0.18 {
        Color::BLACK
    } else {
        Color::WHITE
    }
}

/// Check that `rows` has a row for each of `rows_expected`, each with
/// `columns` values.
///
/// # Panics
///
/// Panics if not.
pub(crate) fn check_rows(name: &str, rows: &[Vec<f64>], columns: usize, rows_expected: usize) {
    assert_eq!(
        rows.len(),
        rows_expected,
        "{name} must have a row for each y: {rows_expected} rows, got {}",
        rows.len()
    );
    for (j, row) in rows.iter().enumerate() {
        assert_eq!(
            row.len(),
            columns,
            "each row of {name} must have a value for each x: {columns}, got {} in row {j}",
            row.len()
        );
    }
}

/// The edges of the cells around `centers`, one more than there are: halfway
/// between neighbors, and as far past the ends as halfway to the next ones,
/// on `scale`. A cell alone spans one unit of the scale. Edges next to a
/// center that cannot be shown on `scale` are NaN.
pub(crate) fn cell_edges(centers: &[f64], scale: Scale) -> Vec<f64> {
    let at: Vec<f64> = centers
        .iter()
        .map(|&c| {
            if scale.is_valid(c) {
                scale.forward(c)
            } else {
                f64::NAN
            }
        })
        .collect();
    let edges: Vec<f64> = match at.as_slice() {
        [] => Vec::new(),
        [only] => vec![only - 0.5, only + 0.5],
        [first, second, ..] => {
            let [.., before_last, last] = at.as_slice() else {
                unreachable!("at least two centers")
            };
            std::iter::once(first - (second - first) / 2.0)
                .chain(at.windows(2).map(|pair| (pair[0] + pair[1]) / 2.0))
                .chain(std::iter::once(last + (last - before_last) / 2.0))
                .collect()
        }
    };
    edges.into_iter().map(|t| scale.inverse(t)).collect()
}

/// The first and last edges of the cells around `centers`, for the sticky
/// edges of an axis. They depend on its scale, which is not known there, so
/// these are the edges on each scale.
pub(crate) fn outer_edges(centers: &[f64]) -> Vec<f64> {
    [Scale::Linear, Scale::Log]
        .into_iter()
        .flat_map(|scale| {
            let edges = cell_edges(centers, scale);
            [edges.first().copied(), edges.last().copied()]
        })
        .flatten()
        .filter(|edge| edge.is_finite())
        .collect()
}

/// The lowest and highest of the edges that can be shown on `scale`.
pub(crate) fn edge_span(edges: &[f64], scale: Scale) -> Option<Interval> {
    super::span(&mut edges.iter().copied(), scale)
}

impl Artist for Heatmap {
    fn data_limits(&self, scales: [Scale; 3]) -> Option<DataLimits> {
        Some(DataLimits {
            x: edge_span(&cell_edges(&self.x, scales[0]), scales[0])?,
            y: edge_span(&cell_edges(&self.y, scales[1]), scales[1])?,
            z: None,
        })
    }

    fn render(&self, ctx: &RenderContext) -> Group {
        if ctx.projection.is_some() {
            // NOTE: Heatmaps in 3D axes are drawn with `Heatmap3D`
            return Group::new();
        }
        let cells = self.cells(ctx);
        let mut group = match (ctx.target, self.rasterize) {
            (Target::Vector, false) => self.render_paths(&cells),
            _ => self.render_pixels(&cells, ctx.transform.rectangle),
        };
        if let Some(edges) = self.render_edges(ctx, &cells) {
            group = group.add(edges);
        }
        if let Some(annotations) = self.render_annotations(ctx, &cells) {
            group = group.add(annotations);
        }
        group
    }

    fn zorder(&self) -> f64 {
        self.zorder
    }

    fn color_mapping(&self) -> Option<ColorMapping> {
        Some(self.mapping())
    }

    fn sticky_edges(&self) -> [Vec<f64>; 3] {
        [outer_edges(&self.x), outer_edges(&self.y), Vec::new()]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::transform::Transform;

    fn render(heatmap: &Heatmap, target: Target) -> String {
        let transform = Transform {
            rectangle: Rectangle::new(0.0, 0.0, 100.0, 100.0),
            x_limits: (-0.5, 1.5),
            y_limits: (-0.5, 1.5),
            x_scale: Scale::Linear,
            y_scale: Scale::Linear,
        };
        let ctx = RenderContext {
            transform: &transform,
            dpi: 72.0,
            projection: None,
            target,
            id: "test",
        };
        heatmap.render(&ctx).to_string()
    }

    fn grid() -> Heatmap {
        Heatmap::new(
            vec![0.0, 1.0],
            vec![0.0, 1.0],
            vec![vec![1.0, 2.0], vec![3.0, f64::NAN]],
        )
    }

    #[test]
    fn puts_edges_halfway_between_centers() {
        assert_eq!(
            cell_edges(&[0.0, 1.0, 3.0], Scale::Linear),
            [-0.5, 0.5, 2.0, 4.0]
        );
        assert_eq!(cell_edges(&[2.0], Scale::Linear), [1.5, 2.5]);
        assert!(cell_edges(&[], Scale::Linear).is_empty());
        let log = cell_edges(&[1.0, 100.0], Scale::Log);
        let expected = [0.1, 10.0, 1000.0];
        for (edge, expected) in log.iter().zip(expected) {
            assert!((edge - expected).abs() < 1e-9 * expected, "{log:?}");
        }
    }

    #[test]
    fn spans_the_cells() {
        let limits = grid().data_limits([Scale::Linear; 3]).unwrap();
        assert_eq!(limits.x, (-0.5, 1.5));
        assert_eq!(limits.y, (-0.5, 1.5));
        assert_eq!(limits.z, None);
        assert_eq!(grid().sticky_edges()[0][..2], [-0.5, 1.5]);
    }

    #[test]
    fn draws_a_path_for_each_cell_with_a_color() {
        let svg = render(&grid(), Target::Vector);
        assert_eq!(svg.matches("<path").count(), 3);
        // NOTE: The cell at (0, 0) is the bottom left quarter, and reaches
        // under its neighbors to the right and above
        assert!(svg.contains(r#"d="M0 49.5H50.5V100H0Z""#), "{svg}");
        // NOTE: The cell at (1, 0) has no neighbor above with a color
        assert!(svg.contains(r#"d="M50 50H100V100H50Z""#), "{svg}");
        let mapping = grid().mapping();
        assert_eq!(mapping.range, (1.0, 3.0));
        let top = mapping.color(3.0).unwrap().to_hex_rgb();
        assert!(svg.contains(&format!(r#"fill="{top}""#)));
    }

    #[test]
    fn reaches_only_under_opaque_neighbors() {
        let mut heatmap = grid();
        heatmap.alpha(0.5);
        let svg = render(&heatmap, Target::Vector);
        assert!(svg.contains(r#"d="M0 50H50V100H0Z""#), "{svg}");
    }

    #[test]
    fn draws_cells_into_pixels_for_raster_output_or_on_request() {
        assert!(render(&grid(), Target::Raster).contains("<image"));
        let mut heatmap = grid();
        heatmap.rasterize(true).edgecolor("white");
        let svg = render(&heatmap, Target::Vector);
        assert_eq!(svg.matches("<image").count(), 1);
        // NOTE: The lines around cells stay vector
        assert_eq!(svg.matches("<path").count(), 1);
        // NOTE: Outlines of the three cells, in one path
        assert_eq!(svg.matches("ZM").count(), 2);
    }

    #[test]
    fn writes_values_in_contrasting_colors() {
        let mut heatmap = Heatmap::new(vec![0.0, 1.0], vec![0.0], vec![vec![0.25, 1.5]]);
        heatmap.annotate(true);
        let svg = render(&heatmap, Target::Vector);
        assert!(svg.contains("\n0.25\n"), "{svg}");
        assert!(svg.contains("\n1.5\n"), "{svg}");
        // NOTE: viridis runs from dark purple to light yellow
        assert!(svg.contains(r##"fill="#ffffff""##), "{svg}");
        assert!(svg.contains(r##"fill="#000000""##), "{svg}");
        heatmap.decimals(1);
        let svg = render(&heatmap, Target::Vector);
        assert!(svg.contains("\n0.2\n"), "{svg}");
        assert!(svg.contains("\n1.5\n"), "{svg}");
        heatmap.annotate(false);
        assert!(!render(&heatmap, Target::Vector).contains("<text"));
    }

    #[test]
    #[should_panic(expected = "values must have a row for each y")]
    fn checks_the_shape_of_values() {
        Heatmap::new(vec![0.0], vec![0.0, 1.0], vec![vec![1.0]]);
    }
}
