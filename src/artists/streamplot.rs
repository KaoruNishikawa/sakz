use std::collections::BTreeMap;

use svg::node::element::Group;

use super::streamlines::Field;
use super::vectors::{
    arrowhead, field_setters, fills, head_3d, strokes, strokes_3d, ByStep, Coloring, FieldColors,
    Palette,
};
use super::{span, Artist, RenderContext, Run};
use crate::projection::{Point3, Projection3D};
use crate::style::{ColorMapping, TAB10};
use crate::transform::{DataLimits, Scale};

/// How many cells across streamlines are spread over in 2D at a density of
/// 1, as in matplotlib.
const CELLS_2D: f64 = 30.0;
/// How many cells across streamlines are spread over in 3D at a density of
/// 1: fewer than in 2D, as lines in front hide those behind.
const CELLS_3D: f64 = 5.0;

/// The data of a stream plot in `D` dimensions: a vector at each point of a
/// grid.
#[derive(Clone, Debug)]
struct Streams<const D: usize> {
    axes: [Vec<f64>; D],
    /// The components along each axis, with the first axis changing
    /// fastest.
    components: [Vec<f64>; D],
}

impl<const D: usize> Streams<D> {
    fn field(&self) -> Field<'_, D> {
        Field {
            axes: self.axes.each_ref().map(Vec::as_slice),
            components: self.components.each_ref().map(Vec::as_slice),
        }
    }

    fn points(&self) -> usize {
        self.axes.iter().map(Vec::len).product()
    }

    /// The value at each point of the grid that `colors` colors the lines
    /// by: given, or how long the vectors are.
    fn color_values<'a>(&self, colors: &'a FieldColors<Vec<f64>>) -> std::borrow::Cow<'a, [f64]> {
        match &colors.coloring {
            Coloring::Single(_) => vec![0.0; self.points()].into(),
            Coloring::Values(values) => values.as_slice().into(),
            Coloring::Speed => (0..self.points())
                .map(|k| {
                    (0..D)
                        .map(|a| self.components[a][k].powi(2))
                        .sum::<f64>()
                        .sqrt()
                })
                .collect::<Vec<f64>>()
                .into(),
        }
    }

    /// The streamlines, spread over `cells` cells across per unit of
    /// `density`, as points in data, in 3D with 2D ones at `z = 0`, each
    /// with the value it is colored by.
    fn lines(&self, cells: f64, density: f64, values: &[f64]) -> Vec<Vec<(Point3, f64)>> {
        let field = self.field();
        let count = ((cells * density).round() as usize).max(1);
        field
            .streamlines([count; D])
            .into_iter()
            .map(|line| {
                line.into_iter()
                    .map(|p| {
                        let data = field.data_at(p);
                        let point = (data[0], data[1], if D > 2 { data[2] } else { 0.0 });
                        (point, field.sample(values, p))
                    })
                    .collect()
            })
            .collect()
    }

    /// The extent of the grid that can be shown on `scales`.
    fn data_limits(&self, scales: [Scale; 3]) -> Option<DataLimits> {
        let extent = |a: usize| span(&mut self.axes[a].iter().copied(), scales[a]);
        Some(DataLimits {
            x: extent(0)?,
            y: extent(1)?,
            z: if D > 2 { Some(extent(2)?) } else { None },
        })
    }

    /// The ends of the grid, which autoscaling does not pad past.
    fn sticky_edges(&self) -> [Vec<f64>; 3] {
        std::array::from_fn(|a| {
            self.axes
                .get(a)
                .map(|axis| {
                    [axis.first(), axis.last()]
                        .into_iter()
                        .flatten()
                        .copied()
                        .collect()
                })
                .unwrap_or_default()
        })
    }
}

/// Flatten the rows of `values`, called `name`, given as `rows[j][i]` at
/// `(x[i], y[j])`, so that x changes fastest.
///
/// # Panics
///
/// Panics unless there is a row for each of `y` and a value in each row for
/// each of `x`.
fn flatten_rows(name: &str, rows: Vec<Vec<f64>>, x: usize, y: usize) -> Vec<f64> {
    assert_eq!(
        rows.len(),
        y,
        "{name} must have a row for each y: {y} rows, got {}",
        rows.len()
    );
    for (j, row) in rows.iter().enumerate() {
        assert_eq!(
            row.len(),
            x,
            "each row of {name} must have a value for each x: {x}, got {} in row {j}",
            row.len()
        );
    }
    rows.into_iter().flatten().collect()
}

/// Flatten the layers of `values`, called `name`, given as
/// `layers[k][j][i]` at `(x[i], y[j], z[k])`, so that x changes fastest,
/// then y.
///
/// # Panics
///
/// Panics unless there is a layer for each of `z`, a row in each layer for
/// each of `y`, and a value in each row for each of `x`.
fn flatten_layers(name: &str, layers: Vec<Vec<Vec<f64>>>, [x, y, z]: [usize; 3]) -> Vec<f64> {
    assert_eq!(
        layers.len(),
        z,
        "{name} must have a layer for each z: {z} layers, got {}",
        layers.len()
    );
    layers
        .into_iter()
        .enumerate()
        .flat_map(|(k, layer)| flatten_rows(&format!("layer {k} of {name}"), layer, x, y))
        .collect()
}

/// The pieces of a line between each point and the next, drawn in the
/// step of the palette of the value at their start, joined into runs where
/// they go on in the same color. Pieces with an end that cannot be shown,
/// or a value with no color, are left out.
fn colored_runs<T: Copy>(
    points: &[Option<T>],
    values: &[f64],
    palette: &Palette,
) -> ByStep<Run<T>> {
    let mut runs: ByStep<Run<T>> = BTreeMap::new();
    // NOTE: The step of the run being drawn, and the point it ends at
    let mut drawing: Option<(usize, usize)> = None;
    for i in 0..points.len().saturating_sub(1) {
        let (Some(start), Some(end), Some(step)) =
            (points[i], points[i + 1], palette.step(values[i]))
        else {
            drawing = None;
            continue;
        };
        match drawing {
            Some((s, at)) if s == step && at == i => {
                let run = runs.get_mut(&step).and_then(|r| r.last_mut());
                run.expect("the run being drawn").points.push(end);
            }
            _ => runs.entry(step).or_default().push(Run {
                points: vec![start, end],
                closed: false,
            }),
        }
        drawing = Some((step, i + 1));
    }
    runs
}

/// The piece of a line halfway along it, by `distance`: the index of its
/// start, which with the point after it can be shown.
fn middle<T: Copy>(points: &[Option<T>], distance: impl Fn(T, T) -> f64) -> Option<usize> {
    let pieces: Vec<(usize, f64)> = (0..points.len().saturating_sub(1))
        .filter_map(|i| Some((i, distance(points[i]?, points[i + 1]?))))
        .collect();
    let total: f64 = pieces.iter().map(|(_, length)| length).sum();
    let mut run = 0.0;
    for (i, length) in &pieces {
        run += length;
        if run >= total / 2.0 {
            return Some(*i);
        }
    }
    None
}

/// The sizes of the lines and their arrowheads, in points.
#[derive(Clone, Copy, Debug)]
struct Look {
    linewidth: f64,
    headsize: f64,
}

/// `lines`, each a point and value at a time, drawn in 2D axes, with an
/// arrowhead halfway along each.
fn render_2d(
    ctx: &RenderContext,
    lines: &[Vec<(Point3, f64)>],
    palette: &Palette,
    look: &Look,
) -> Group {
    let head = ctx.points_to_pixels(look.headsize);
    let mut runs: ByStep<Run<(f64, f64)>> = BTreeMap::new();
    let mut heads: ByStep<Run<(f64, f64)>> = BTreeMap::new();
    for line in lines {
        let pixels: Vec<Option<(f64, f64)>> = line
            .iter()
            .map(|((x, y, _), _)| ctx.transform.apply(*x, *y))
            .collect();
        let values: Vec<f64> = line.iter().map(|(_, value)| *value).collect();
        for (step, mut colored) in colored_runs(&pixels, &values, palette) {
            runs.entry(step).or_default().append(&mut colored);
        }
        let Some(i) = middle(&pixels, |a, b| (b.0 - a.0).hypot(b.1 - a.1)) else {
            continue;
        };
        let (Some(at), Some(next), Some(step)) =
            (pixels[i], pixels[i + 1], palette.step(values[i]))
        else {
            continue;
        };
        if let Some(outline) = arrowhead(at, (next.0 - at.0, next.1 - at.1), head) {
            heads.entry(step).or_default().push(outline);
        }
    }
    Group::new()
        .add(strokes(runs, palette, ctx.points_to_pixels(look.linewidth)))
        .add(fills(heads, palette))
}

/// `lines` drawn in the 3D axes of `projection`, as by [`render_2d`], with
/// arrowheads of two strokes.
fn render_3d(
    ctx: &RenderContext,
    projection: &Projection3D,
    lines: &[Vec<(Point3, f64)>],
    palette: &Palette,
    look: &Look,
) -> Group {
    let head = ctx.points_to_pixels(look.headsize) / projection.camera().zoom();
    let mut shapes: ByStep<Vec<Run<Point3>>> = BTreeMap::new();
    for line in lines {
        let units: Vec<Option<Point3>> = line
            .iter()
            .map(|(p, _)| projection.unit_point(*p))
            .collect();
        let values: Vec<f64> = line.iter().map(|(_, value)| *value).collect();
        for (step, colored) in colored_runs(&units, &values, palette) {
            let shapes = shapes.entry(step).or_default();
            shapes.extend(colored.into_iter().map(|run| vec![run]));
        }
        let distance = |a: Point3, b: Point3| {
            ((b.0 - a.0).powi(2) + (b.1 - a.1).powi(2) + (b.2 - a.2).powi(2)).sqrt()
        };
        let Some(i) = middle(&units, distance) else {
            continue;
        };
        let (Some(at), Some(next), Some(step)) = (units[i], units[i + 1], palette.step(values[i]))
        else {
            continue;
        };
        let direction = (next.0 - at.0, next.1 - at.1, next.2 - at.2);
        let length = distance(at, next);
        if length <= 0.0 {
            continue;
        }
        let tip = (
            at.0 + direction.0 / length * head / 2.0,
            at.1 + direction.1 / length * head / 2.0,
            at.2 + direction.2 / length * head / 2.0,
        );
        if let Some(strokes) = head_3d(tip, direction, head) {
            shapes.entry(step).or_default().push(vec![strokes]);
        }
    }
    strokes_3d(
        projection,
        shapes,
        palette,
        ctx.points_to_pixels(look.linewidth),
    )
}

/// The sample of a streamline for a legend: a line with an arrowhead
/// halfway along it, pointing right.
fn legend_line(
    ctx: &RenderContext,
    center: (f64, f64),
    length: f64,
    palette: &Palette,
    look: &Look,
) -> Group {
    let (x, y) = center;
    let step = palette.legend_step();
    let line = Run {
        points: vec![(x - length / 2.0, y), (x + length / 2.0, y)],
        closed: false,
    };
    let head = arrowhead(center, (1.0, 0.0), ctx.points_to_pixels(look.headsize));
    Group::new()
        .add(strokes(
            BTreeMap::from([(step, vec![line])]),
            palette,
            ctx.points_to_pixels(look.linewidth),
        ))
        .add(fills(
            BTreeMap::from([(step, head.into_iter().collect())]),
            palette,
        ))
}

/// A stream plot: lines that follow the vectors `(u[j][i], v[j][i])` given
/// at `(x[i], y[j])` on a grid, spread evenly over it, with an arrowhead
/// halfway along each, as matplotlib's `streamplot` draws them.
///
/// Create it with [`Axes::streamplot`](crate::Axes::streamplot), then chain
/// setters:
///
/// ```
/// let mut fig = sakz::Figure::new();
/// let x: Vec<f64> = (0..20).map(|i| f64::from(i) / 10.0 - 1.0).collect();
/// // NOTE: A vortex, turning counterclockwise
/// let u: Vec<Vec<f64>> = x.iter().map(|y| vec![-y; x.len()]).collect();
/// let v: Vec<Vec<f64>> = x.iter().map(|_| x.clone()).collect();
/// fig.subplots(1, 1)[0]
///     .streamplot(x.clone(), x, u, v)
///     .density(1.5)
///     .colormap("plasma");
/// ```
///
/// Lines start in the middle of cells, 30 across at a density of 1, that
/// no line has crossed, and stop where they leave the grid, reach a point
/// where the vectors are 0 or not finite, or enter a cell another line has
/// crossed. Lines too short to show are left out.
#[derive(Clone, Debug)]
pub struct Streamplot {
    streams: Streams<2>,
    colors: FieldColors<Vec<f64>>,
    density: f64,
    linewidth: f64,
    headsize: f64,
    label: Option<String>,
    zorder: f64,
}

impl Streamplot {
    /// # Panics
    ///
    /// Panics unless `u` and `v` have a row for each y, and each row a value
    /// for each x.
    pub fn new(
        x: impl Into<Vec<f64>>,
        y: impl Into<Vec<f64>>,
        u: impl Into<Vec<Vec<f64>>>,
        v: impl Into<Vec<Vec<f64>>>,
    ) -> Self {
        let (x, y) = (x.into(), y.into());
        let (nx, ny) = (x.len(), y.len());
        Self {
            streams: Streams {
                components: [
                    flatten_rows("u", u.into(), nx, ny),
                    flatten_rows("v", v.into(), nx, ny),
                ],
                axes: [x, y],
            },
            colors: FieldColors::new(TAB10[0]),
            density: 1.0,
            linewidth: 1.0,
            headsize: 5.0,
            label: None,
            zorder: 2.0,
        }
    }

    field_setters!();

    /// A value at each point of the grid, `values[j][i]` at `(x[i], y[j])`,
    /// that lines are colored by through the colormap.
    ///
    /// # Panics
    ///
    /// Panics unless `values` has a row for each y, and each row a value for
    /// each x.
    pub fn values(&mut self, values: impl Into<Vec<Vec<f64>>>) -> &mut Self {
        let [x, y] = &self.streams.axes;
        let values = flatten_rows("values", values.into(), x.len(), y.len());
        self.colors.coloring = Coloring::Values(values);
        self
    }

    /// How closely lines are spread: at 1, over 30 cells across. Default 1.
    pub fn density(&mut self, density: f64) -> &mut Self {
        self.density = density.max(0.0);
        self
    }

    fn look(&self) -> Look {
        Look {
            linewidth: self.linewidth,
            headsize: self.headsize,
        }
    }

    /// The lines, and the palette they are drawn in.
    fn lines(&self) -> (Vec<Vec<(Point3, f64)>>, Palette) {
        let values = self.streams.color_values(&self.colors);
        let palette = self.colors.palette(values.iter().copied());
        (self.streams.lines(CELLS_2D, self.density, &values), palette)
    }
}

impl Artist for Streamplot {
    fn data_limits(&self, scales: [Scale; 3]) -> Option<DataLimits> {
        self.streams.data_limits(scales)
    }

    fn render(&self, ctx: &RenderContext) -> Group {
        let (lines, palette) = self.lines();
        match ctx.projection {
            Some(projection) => render_3d(ctx, projection, &lines, &palette, &self.look()),
            None => render_2d(ctx, &lines, &palette, &self.look()),
        }
    }

    fn zorder(&self) -> f64 {
        self.zorder
    }

    fn label(&self) -> Option<&str> {
        self.label.as_deref()
    }

    fn legend_handle(&self, ctx: &RenderContext, center: (f64, f64), length: f64) -> Option<Group> {
        let palette = self.colors.palette(std::iter::empty());
        Some(legend_line(ctx, center, length, &palette, &self.look()))
    }

    fn display_points(&self, ctx: &RenderContext) -> Vec<(f64, f64)> {
        display_points(ctx, &self.lines().0)
    }

    fn color_mapping(&self) -> Option<ColorMapping> {
        self.colors
            .mapping(self.streams.color_values(&self.colors).iter().copied())
    }

    fn sticky_edges(&self) -> [Vec<f64>; 3] {
        self.streams.sticky_edges()
    }
}

/// Pixel positions of the points of `lines`.
fn display_points(ctx: &RenderContext, lines: &[Vec<(Point3, f64)>]) -> Vec<(f64, f64)> {
    let points = lines.iter().flatten().map(|(p, _)| *p);
    match ctx.projection {
        Some(projection) => points.filter_map(|p| projection.project(p)).collect(),
        None => points
            .filter_map(|(x, y, _)| ctx.transform.apply(x, y))
            .collect(),
    }
}

/// A 3D stream plot: lines that follow the vectors
/// `(u[k][j][i], v[k][j][i], w[k][j][i])` given at `(x[i], y[j], z[k])` on
/// a grid, spread evenly through it, with an arrowhead halfway along each.
/// Axes holding it are drawn in 3D.
///
/// Create it with [`Axes::streamplot3d`](crate::Axes::streamplot3d), then
/// chain setters:
///
/// ```
/// let mut fig = sakz::Figure::new();
/// let axis: Vec<f64> = (0..9).map(|i| f64::from(i) / 4.0 - 1.0).collect();
/// // NOTE: A helix: turning about z while rising
/// let layer = |f: &dyn Fn(f64, f64) -> f64| -> Vec<Vec<f64>> {
///     axis.iter().map(|y| axis.iter().map(|x| f(*x, *y)).collect()).collect()
/// };
/// let u = vec![layer(&|_, y| -y); axis.len()];
/// let v = vec![layer(&|x, _| x); axis.len()];
/// let w = vec![layer(&|_, _| 0.3); axis.len()];
/// fig.subplots(1, 1)[0]
///     .streamplot3d(axis.clone(), axis.clone(), axis, u, v, w)
///     .colormap("viridis");
/// ```
///
/// Lines are found as those of a [`Streamplot`] are, over 5 cells across at
/// a density of 1, and their arrowheads are two strokes that spread level,
/// so that they look the same as the axes turn.
#[derive(Clone, Debug)]
pub struct Streamplot3D {
    streams: Streams<3>,
    colors: FieldColors<Vec<f64>>,
    density: f64,
    linewidth: f64,
    headsize: f64,
    label: Option<String>,
    zorder: f64,
}

impl Streamplot3D {
    /// # Panics
    ///
    /// Panics unless `u`, `v` and `w` have a layer for each z, each layer a
    /// row for each y, and each row a value for each x.
    pub fn new(
        x: impl Into<Vec<f64>>,
        y: impl Into<Vec<f64>>,
        z: impl Into<Vec<f64>>,
        u: impl Into<Vec<Vec<Vec<f64>>>>,
        v: impl Into<Vec<Vec<Vec<f64>>>>,
        w: impl Into<Vec<Vec<Vec<f64>>>>,
    ) -> Self {
        let axes = [x.into(), y.into(), z.into()];
        let shape = [axes[0].len(), axes[1].len(), axes[2].len()];
        Self {
            streams: Streams {
                components: [
                    flatten_layers("u", u.into(), shape),
                    flatten_layers("v", v.into(), shape),
                    flatten_layers("w", w.into(), shape),
                ],
                axes,
            },
            colors: FieldColors::new(TAB10[0]),
            density: 1.0,
            linewidth: 1.0,
            headsize: 5.0,
            label: None,
            zorder: 2.0,
        }
    }

    field_setters!();

    /// A value at each point of the grid, `values[k][j][i]` at
    /// `(x[i], y[j], z[k])`, that lines are colored by through the colormap.
    ///
    /// # Panics
    ///
    /// Panics unless `values` has a layer for each z, each layer a row for
    /// each y, and each row a value for each x.
    pub fn values(&mut self, values: impl Into<Vec<Vec<Vec<f64>>>>) -> &mut Self {
        let shape = self.streams.axes.each_ref().map(Vec::len);
        let values = flatten_layers("values", values.into(), shape);
        self.colors.coloring = Coloring::Values(values);
        self
    }

    /// How closely lines are spread: at 1, over 5 cells across. Default 1.
    pub fn density(&mut self, density: f64) -> &mut Self {
        self.density = density.max(0.0);
        self
    }

    fn look(&self) -> Look {
        Look {
            linewidth: self.linewidth,
            headsize: self.headsize,
        }
    }

    /// The lines, and the palette they are drawn in.
    fn lines(&self) -> (Vec<Vec<(Point3, f64)>>, Palette) {
        let values = self.streams.color_values(&self.colors);
        let palette = self.colors.palette(values.iter().copied());
        (self.streams.lines(CELLS_3D, self.density, &values), palette)
    }
}

impl Artist for Streamplot3D {
    fn data_limits(&self, scales: [Scale; 3]) -> Option<DataLimits> {
        self.streams.data_limits(scales)
    }

    fn render(&self, ctx: &RenderContext) -> Group {
        let Some(projection) = ctx.projection else {
            return Group::new();
        };
        let (lines, palette) = self.lines();
        render_3d(ctx, projection, &lines, &palette, &self.look())
    }

    fn zorder(&self) -> f64 {
        self.zorder
    }

    fn label(&self) -> Option<&str> {
        self.label.as_deref()
    }

    fn legend_handle(&self, ctx: &RenderContext, center: (f64, f64), length: f64) -> Option<Group> {
        let palette = self.colors.palette(std::iter::empty());
        Some(legend_line(ctx, center, length, &palette, &self.look()))
    }

    fn display_points(&self, ctx: &RenderContext) -> Vec<(f64, f64)> {
        display_points(ctx, &self.lines().0)
    }

    fn color_mapping(&self) -> Option<ColorMapping> {
        self.colors
            .mapping(self.streams.color_values(&self.colors).iter().copied())
    }

    fn sticky_edges(&self) -> [Vec<f64>; 3] {
        self.streams.sticky_edges()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::style::{Color, Colormap};
    use crate::Figure;

    fn palette(values: &[f64]) -> Palette {
        let mut colors: FieldColors<Vec<f64>> = FieldColors::new(Color::BLACK);
        colors.set_colormap(Colormap::default());
        colors.palette(values.iter().copied())
    }

    #[test]
    fn joins_pieces_of_the_same_color() {
        let points = [Some(0), Some(1), Some(2), None, Some(4), Some(5), Some(6)];
        let values = [0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0];
        let runs = colored_runs(&points, &values, &palette(&[0.0, 1.0]));
        let first: Vec<Vec<i32>> = runs[&0].iter().map(|run| run.points.clone()).collect();
        assert_eq!(first, [vec![0, 1, 2], vec![4, 5]]);
        assert_eq!(runs[&63][0].points, [5, 6]);
    }

    #[test]
    fn finds_the_middle_of_a_line() {
        let points = [Some(0.0), Some(1.0), Some(5.0), Some(6.0)];
        assert_eq!(middle(&points, |a: f64, b| (b - a).abs()), Some(1));
        assert_eq!(middle(&[Some(0.0)], |a: f64, b| (b - a).abs()), None);
    }

    #[test]
    fn fits_the_axes_to_the_grid() {
        let axis = vec![0.0, 1.0, 2.0];
        let rows = vec![vec![1.0; 3]; 3];
        let streamplot = Streamplot::new(axis.clone(), axis, rows.clone(), rows);
        let limits = streamplot.data_limits([Scale::Linear; 3]).unwrap();
        assert_eq!(
            (limits.x, limits.y, limits.z),
            ((0.0, 2.0), (0.0, 2.0), None)
        );
        assert_eq!(streamplot.sticky_edges()[0], [0.0, 2.0]);
    }

    #[test]
    #[should_panic(expected = "each row of u must have a value for each x: 3, got 2 in row 1")]
    fn needs_a_vector_at_each_point() {
        let axis = vec![0.0, 1.0, 2.0];
        let u = vec![vec![1.0; 3], vec![1.0; 2], vec![1.0; 3]];
        Streamplot::new(axis.clone(), axis, u, vec![vec![1.0; 3]; 3]);
    }

    #[test]
    #[should_panic(expected = "layer 1 of values must have a row for each y: 2 rows, got 1")]
    fn needs_a_value_at_each_point_in_3d() {
        let axis = vec![0.0, 1.0];
        let layers = vec![vec![vec![1.0; 2]; 2]; 2];
        let mut streamplot = Streamplot3D::new(
            axis.clone(),
            axis.clone(),
            axis,
            layers.clone(),
            layers.clone(),
            layers,
        );
        streamplot.values(vec![vec![vec![1.0; 2]; 2], vec![vec![1.0; 2]]]);
    }

    #[test]
    fn turns_lines_in_3d() {
        let axis = vec![0.0, 1.0, 2.0];
        let zero = vec![vec![vec![0.0; 3]; 3]; 3];
        let up = vec![vec![vec![1.0; 3]; 3]; 3];
        let mut fig = Figure::new();
        let ax = &mut fig.subplots(1, 1)[0];
        ax.streamplot3d(axis.clone(), axis.clone(), axis, zero.clone(), zero, up)
            .color("#123456");
        let svg = fig.to_svg();
        let lines = svg
            .split(r##"stroke="#123456""##)
            .nth(1)
            .expect("a group of lines");
        let lines = &lines[..lines.find("</g>").unwrap()];
        // NOTE: A line up each of the 5 by 5 columns of cells, and a head on each
        assert_eq!(lines.matches("<path").count(), 50, "{lines}");
    }
}
