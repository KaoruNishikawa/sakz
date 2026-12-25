use std::collections::BTreeMap;

use svg::node::element::Group;

use super::blocks::{Face, Facing, Paint};
use super::grid3d::{self, cell_at, farther_first, GridParts, Part};
use super::heatmap::check_rows;
use super::{span, Artist, RenderContext};
use crate::projection::{Point3, Projection3D};
use crate::style::{Color, Dash, TAB10};
use crate::transform::{DataLimits, Scale};

/// A mesh over a grid: lines between neighboring points of the heights
/// `z[j][i]` at `(x[i], y[j])`, as matplotlib's `plot_wireframe`. Axes
/// holding it are drawn in 3D.
///
/// Create it with [`Axes::mesh`](crate::Axes::mesh), then chain setters:
///
/// ```
/// let mut fig = sakz::Figure::new();
/// let x = vec![0.0, 1.0, 2.0];
/// let z = vec![vec![0.0, 1.0, 0.0], vec![1.0, 3.0, 1.0], vec![0.0, 1.0, 0.0]];
/// fig.subplots(1, 1)[0]
///     .mesh(x.clone(), x, z)
///     .color("black")
///     .linewidth(0.5);
/// ```
///
/// Over a [`Surface`](super::Surface) of the same grid, its lines are the
/// edges of the faces: surfaces and meshes in the same axes are drawn
/// together from back to front, so that the surface hides the lines behind
/// it. With [`Mesh::strides`], only some of the lines are drawn, so that a
/// fine surface keeps its colors under a sparser mesh. Lines to a point that
/// cannot be shown, such as NaN, are left out.
#[derive(Clone, Debug)]
pub struct Mesh {
    x: Vec<f64>,
    y: Vec<f64>,
    /// Rows of heights, one for each y, with one height for each x.
    z: Vec<Vec<f64>>,
    /// How many points apart the lines are, along x and along y.
    strides: (usize, usize),
    color: Color,
    linewidth: f64,
    alpha: Option<f64>,
    zorder: f64,
}

impl Mesh {
    /// A mesh through the heights `z[j][i]` at `(x[i], y[j])`.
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
            strides: (1, 1),
            color: TAB10[0],
            linewidth: 1.0,
            alpha: None,
            zorder: 2.0,
        }
    }

    /// The number of points of the grid.
    pub fn len(&self) -> usize {
        self.x.len() * self.y.len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Draw a line along y at every `x`-th point of x, and a line along x at
    /// every `y`-th point of y, as matplotlib's `cstride` and `rstride`. The
    /// first and last lines are always drawn, so that the mesh is closed at
    /// its edges, and each line still passes through every point along it,
    /// so that over a surface of the same grid it lies on the edges of the
    /// faces. Default `(1, 1)`, every line.
    ///
    /// # Panics
    ///
    /// Panics if either stride is 0.
    pub fn strides(&mut self, x: usize, y: usize) -> &mut Self {
        assert!(x > 0 && y > 0, "strides must be at least 1");
        self.strides = (x, y);
        self
    }

    /// Color of the lines.
    pub fn color(&mut self, color: impl Into<Color>) -> &mut Self {
        self.color = color.into();
        self
    }

    /// Width of the lines in points. Default `1`.
    pub fn linewidth(&mut self, width: f64) -> &mut Self {
        self.linewidth = width.max(0.0);
        self
    }

    /// Opacity of the lines, replacing the alpha of their color.
    pub fn alpha(&mut self, alpha: f64) -> &mut Self {
        self.alpha = Some(alpha.clamp(0.0, 1.0));
        self
    }

    /// Drawing order; artists with a lower zorder are drawn first, and
    /// first at each cell among surfaces and meshes. Default `2`, so that
    /// the lines over a surface are drawn after its faces.
    pub fn zorder(&mut self, zorder: f64) -> &mut Self {
        self.zorder = zorder;
        self
    }

    /// The lines that can be shown, ready to be drawn.
    pub(crate) fn prepare(&self, ctx: &RenderContext, projection: &Projection3D) -> MeshParts {
        let point = |(i, j): (usize, usize)| {
            projection.unit_point((self.x[i], self.y[j], *self.z[j].get(i)?))
        };
        let cell = |i: Option<usize>, j: Option<usize>| -> Option<(f64, f64)> {
            cell_at(projection, &self.x, &self.y, (i?, j?))
        };
        let mut lines = Vec::new();
        let (columns, rows) = (self.x.len(), self.y.len());
        let drawn = |index: usize, count: usize, stride: usize| {
            index.is_multiple_of(stride) || index + 1 == count
        };
        for j in 0..rows {
            for i in 0..columns {
                // NOTE: The lines to the next points along x and along y,
                // with the cells on either side of each, on the lines drawn
                let along_x = (i + 1 < columns && drawn(j, rows, self.strides.1)).then(|| {
                    (
                        (i + 1, j),
                        [cell(Some(i), j.checked_sub(1)), cell(Some(i), Some(j))],
                    )
                });
                let along_y = (j + 1 < rows && drawn(i, columns, self.strides.0)).then(|| {
                    (
                        (i, j + 1),
                        [cell(i.checked_sub(1), Some(j)), cell(Some(i), Some(j))],
                    )
                });
                for (to, sides) in [along_x, along_y].into_iter().flatten() {
                    let (Some(a), Some(b)) = (point((i, j)), point(to)) else {
                        continue;
                    };
                    lines.push(MeshLine {
                        ends: [a, b],
                        sides,
                    });
                }
            }
        }
        let color = self.alpha.map_or(self.color, |a| self.color.with_alpha(a));
        MeshParts {
            lines,
            color,
            width: ctx.points_to_pixels(self.linewidth),
        }
    }
}

/// A line of a [`Mesh`] between two neighboring points.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct MeshLine {
    /// In the unit space.
    ends: [Point3; 2],
    /// The centers of the cells on either side, on the plane of x and y,
    /// where there are cells.
    sides: [Option<(f64, f64)>; 2],
}

impl MeshLine {
    /// Where the line is drawn from `facing`: after the face of the cell on
    /// its side nearer the viewer, which it borders.
    fn at(&self, facing: Facing) -> (f64, f64) {
        match self.sides {
            [Some(a), Some(b)] => match farther_first(facing, a, b) {
                std::cmp::Ordering::Greater => a,
                _ => b,
            },
            [Some(side), None] | [None, Some(side)] => side,
            // NOTE: A grid of one row or column has no cells
            [None, None] => {
                let [a, b] = self.ends;
                ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0)
            }
        }
    }
}

/// The lines of a [`Mesh`], ready to be drawn.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct MeshParts {
    lines: Vec<MeshLine>,
    color: Color,
    /// In pixels.
    width: f64,
}

impl GridParts for MeshParts {
    fn parts(&self, facing: Facing) -> Vec<Part> {
        if self.width <= 0.0 {
            return Vec::new();
        }
        // NOTE: The lines drawn at one cell are one part, which keeps SVG
        // output smaller
        let mut parts: BTreeMap<(u64, u64), Part> = BTreeMap::new();
        for line in &self.lines {
            let at = line.at(facing);
            parts
                .entry((at.0.to_bits(), at.1.to_bits()))
                .or_insert_with(|| Part {
                    at,
                    face: Face {
                        runs: Vec::new(),
                        color: self.color,
                        paint: Paint::Line {
                            width: self.width,
                            dash: Dash::Solid,
                        },
                    },
                })
                .face
                .runs
                .push(line.ends.to_vec());
        }
        parts.into_values().collect()
    }
}

impl Artist for Mesh {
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
        grid3d::render(ctx, projection, &[Box::new(self.prepare(ctx, projection))])
    }

    fn display_points(&self, ctx: &RenderContext) -> Vec<(f64, f64)> {
        let Some(projection) = ctx.projection else {
            return Vec::new();
        };
        let camera = projection.camera();
        self.prepare(ctx, projection)
            .lines
            .iter()
            .map(|line| camera.project(line.ends[0]))
            .collect()
    }

    fn zorder(&self) -> f64 {
        self.zorder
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
    use crate::artists::{Surface, Target};
    use crate::projection::View;
    use crate::transform::{Rectangle, Transform};

    fn projection() -> Projection3D {
        Projection3D {
            animation: crate::projection::Animation::Smil,
            rectangle: Rectangle::new(0.0, 0.0, 200.0, 200.0),
            limits: [(0.0, 2.0), (0.0, 2.0), (0.0, 1.0)],
            scales: [Scale::Linear; 3],
            view: View {
                rotation: None,
                ..View::default()
            },
        }
    }

    /// Draw `f` with a context for `projection`.
    fn with_ctx<R>(projection: &Projection3D, f: impl FnOnce(&RenderContext) -> R) -> R {
        let transform = Transform {
            rectangle: projection.rectangle,
            x_limits: (0.0, 1.0),
            y_limits: (0.0, 1.0),
            x_scale: Scale::Linear,
            y_scale: Scale::Linear,
        };
        f(&RenderContext {
            transform: &transform,
            dpi: 72.0,
            projection: Some(projection),
            target: Target::Vector,
            id: "test",
        })
    }

    fn flat() -> (Vec<f64>, Vec<Vec<f64>>) {
        (vec![0.0, 1.0, 2.0], vec![vec![0.0; 3]; 3])
    }

    /// From the default view, the viewer is on the high side of x and the
    /// low side of y.
    const FACING: Facing = Facing {
        x: true,
        y: false,
        z: true,
    };

    #[test]
    fn draws_a_line_between_each_two_neighbors() {
        let (x, mut z) = flat();
        let projection = projection();
        let lines = |z: &[Vec<f64>]| {
            let mesh = Mesh::new(x.clone(), x.clone(), z.to_vec());
            with_ctx(&projection, |ctx| {
                mesh.prepare(ctx, &projection).lines.len()
            })
        };
        assert_eq!(lines(&z), 12);
        // NOTE: The two lines to a missing corner are left out
        z[2][2] = f64::NAN;
        assert_eq!(lines(&z), 10);
    }

    #[test]
    fn draws_every_line_of_a_stride_and_the_last() {
        // NOTE: Lines along y at x = 0, 2, 4 and 5, each of 3 segments,
        // and along x at y = 0, 2 and 3, each of 5
        let x: Vec<f64> = (0..6).map(f64::from).collect();
        let y: Vec<f64> = (0..4).map(f64::from).collect();
        let mut mesh = Mesh::new(x, y, vec![vec![0.0; 6]; 4]);
        mesh.strides(2, 2);
        let projection = projection();
        let lines = with_ctx(&projection, |ctx| mesh.prepare(ctx, &projection).lines);
        assert_eq!(lines.len(), 4 * 3 + 3 * 5);
        // NOTE: A line keeps the cells on either side of it, so that it is
        // drawn among the faces of a surface of the same grid
        assert!(lines
            .iter()
            .all(|line| line.sides.iter().any(Option::is_some)));
    }

    #[test]
    #[should_panic(expected = "strides must be at least 1")]
    fn rejects_a_stride_of_zero() {
        let (x, z) = flat();
        Mesh::new(x.clone(), x, z).strides(0, 1);
    }

    #[test]
    fn draws_each_line_at_the_nearer_cell_it_borders() {
        let (x, z) = flat();
        let projection = projection();
        let mesh = Mesh::new(x.clone(), x, z);
        let parts = with_ctx(&projection, |ctx| {
            mesh.prepare(ctx, &projection).parts(FACING)
        });
        // NOTE: Every cell draws lines: the ones toward high x and low y
        // draw the lines they share with their neighbors
        assert_eq!(parts.len(), 4);
        let lines: usize = parts.iter().map(|part| part.face.runs.len()).sum();
        assert_eq!(lines, 12);
        let nearest = parts
            .iter()
            .max_by(|a, b| grid3d::farther_first(FACING, a.at, b.at))
            .unwrap();
        assert_eq!(nearest.face.runs.len(), 4);
        assert_eq!(
            nearest.face.paint,
            Paint::Line {
                width: 1.0,
                dash: Dash::Solid
            }
        );
    }

    #[test]
    fn draws_lines_over_a_surface_after_their_faces() {
        let (x, z) = flat();
        let projection = projection();
        let mut surface = Surface::new(x.clone(), x.clone(), z.clone());
        surface.color("red");
        let mut mesh = Mesh::new(x.clone(), x, z);
        mesh.color("black");
        let svg = with_ctx(&projection, |ctx| {
            let prepared: Vec<Box<dyn GridParts>> = vec![
                Box::new(surface.prepare(&projection)),
                Box::new(mesh.prepare(ctx, &projection)),
            ];
            grid3d::render(ctx, &projection, &prepared).to_string()
        });
        // NOTE: A face, then the lines drawn at its cell, for each cell
        let paints: Vec<&str> = svg
            .split("<path")
            .skip(1)
            .map(|path| {
                if path.contains(r#"fill="none""#) {
                    "line"
                } else {
                    "face"
                }
            })
            .collect();
        assert_eq!(paints, ["face", "line"].repeat(4));
    }

    #[test]
    fn makes_the_axes_draw_surfaces_and_meshes_together() {
        let (x, z) = flat();
        let mut fig = crate::Figure::new();
        let ax = &mut fig.subplots(1, 1)[0];
        ax.set_rotation(None);
        ax.surface(x.clone(), x.clone(), z.clone());
        ax.line3d(vec![0.0, 2.0], vec![0.0, 2.0], vec![1.0, 1.0]);
        ax.mesh(x.clone(), x, z);
        let svg = fig.to_svg();
        let tags: Vec<&str> = svg
            .split("<path")
            .skip(1)
            .map(|path| &path[..path.find('>').unwrap()])
            .collect();
        let first_line = tags
            .iter()
            .position(|t| t.contains(r#"fill="none""#))
            .unwrap();
        let last_face = tags
            .iter()
            .rposition(|t| !t.contains(r#"fill="none""#))
            .unwrap();
        assert!(first_line < last_face, "{svg}");
    }
}
