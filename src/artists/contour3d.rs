use std::collections::BTreeMap;

use svg::node::element::Group;

use super::blocks::{Face, Facing, Paint};
use super::contour::LevelLines;
use super::grid3d::{cell_at, GridParts, Part};
use super::{span, Artist, Contour, Levels, Line, RenderContext};
use crate::projection::{Point3, Projection3D};
use crate::style::{Color, ColorMapping, Colormap, Dash};
use crate::transform::{DataLimits, Scale};

/// A 3D contour plot of values on a grid: the lines where the values cross
/// each level, each lifted to its level on z. The value at column `i` and
/// row `j` is `values[j][i]`, at `(x[i], y[j])`. Axes holding it are drawn
/// in 3D.
///
/// Create it with [`Axes::contour3d`](crate::Axes::contour3d), then chain
/// setters:
///
/// ```
/// let mut fig = sakz::Figure::new();
/// let x = vec![0.0, 1.0, 2.0];
/// let values = vec![vec![0.0, 1.0, 0.0], vec![1.0, 3.0, 1.0], vec![0.0, 1.0, 0.0]];
/// let ax = &mut fig.subplots(1, 1)[0];
/// ax.surface(x.clone(), x.clone(), values.clone()).colormap("plasma");
/// // NOTE: Over a surface of the same values, the lines lie on it
/// ax.contour3d(x.clone(), x, values).levels(5).color("black");
/// ```
///
/// The lines are found as those of a [`Contour`] are. In axes that hold a
/// [`Surface`](super::Surface), they are drawn together with its faces from
/// back to front, so that the surface hides the lines behind it; each line
/// is then drawn in pieces across the cells of the grid, and a dash pattern
/// starts again in each.
#[derive(Clone, Debug)]
pub struct Contour3D {
    /// Finds the lines, and keeps how they look.
    contour: Contour,
}

impl Contour3D {
    /// A 3D contour plot of `values[j][i]` at `(x[i], y[j])`.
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
        Self {
            contour: Contour::new(x, y, values),
        }
    }

    /// The levels lines are drawn at: a [`Levels`], a count, or the levels
    /// themselves. Default `7`: up to about 7 lines at round values.
    ///
    /// # Panics
    ///
    /// Panics if there are no levels, or they do not increase.
    pub fn levels(&mut self, levels: impl Into<Levels>) -> &mut Self {
        self.contour.levels(levels);
        self
    }

    /// Draw every level in `color`.
    pub fn color(&mut self, color: impl Into<Color>) -> &mut Self {
        self.contour.color(color);
        self
    }

    /// Color each level through `colormap`, a [`Colormap`] or the name of a
    /// built-in one. Default `"viridis"`.
    pub fn colormap(&mut self, colormap: impl Into<Colormap>) -> &mut Self {
        self.contour.colormap(colormap);
        self
    }

    /// The values mapped to the two ends of the colormap; `None` for an end
    /// keeps it at the lowest or highest level.
    pub fn color_range(
        &mut self,
        min: impl Into<Option<f64>>,
        max: impl Into<Option<f64>>,
    ) -> &mut Self {
        self.contour.color_range(min, max);
        self
    }

    /// Width of the lines in points. Default `1.5`.
    pub fn linewidth(&mut self, width: f64) -> &mut Self {
        self.contour.linewidth(width);
        self
    }

    /// The dash pattern of the lines. Default solid.
    pub fn linestyle(&mut self, dash: Dash) -> &mut Self {
        self.contour.linestyle(dash);
        self
    }

    /// Opacity of the lines, replacing the alpha of their colors.
    pub fn alpha(&mut self, alpha: f64) -> &mut Self {
        self.contour.alpha(alpha);
        self
    }

    /// Drawing order; artists with a lower zorder are drawn first, and
    /// first at each cell among surfaces. Default `2`, so that lines over a
    /// surface are drawn after its faces.
    pub fn zorder(&mut self, zorder: f64) -> &mut Self {
        Contour::zorder(&mut self.contour, zorder);
        self
    }

    /// The levels lines are drawn at, in order.
    pub fn level_values(&self) -> Vec<f64> {
        self.contour.level_values()
    }

    /// Whether the point of the grid at column `i` and row `j` can be shown
    /// on `scales`.
    fn usable(&self, scales: [Scale; 3]) -> impl Fn((usize, usize)) -> bool + '_ {
        let grid = self.contour.grid();
        move |(i, j)| scales[0].is_valid(grid.x[i]) && scales[1].is_valid(grid.y[j])
    }

    /// The lines at each level that can be shown on `scales`, through the
    /// points that can be shown.
    fn level_lines(&self, scales: [Scale; 3]) -> Vec<LevelLines> {
        let mut lines = self.contour.lines(&self.usable(scales));
        lines.retain(|lines| scales[2].is_valid(lines.level));
        lines
    }

    /// The lines at each level, lifted to it.
    fn lines(&self, scales: [Scale; 3]) -> Vec<Line> {
        let mapping = self.contour.mapping();
        self.level_lines(scales)
            .into_iter()
            .map(|LevelLines { level, runs }| {
                let (xs, ys) = Contour::broken(&runs);
                let zs = vec![level; xs.len()];
                self.contour
                    .styled(mapping.as_ref(), level, Line::new_3d(xs, ys, zs))
            })
            .collect()
    }

    /// The lines in pieces across the cells of the grid, ready to be drawn
    /// among the faces of surfaces.
    pub(crate) fn prepare(&self, ctx: &RenderContext, projection: &Projection3D) -> ContourParts {
        let (scales, grid) = (projection.scales, self.contour.grid());
        let usable = self.usable(scales);
        let mapping = self.contour.mapping();
        let paint = Paint::Line {
            width: ctx.points_to_pixels(self.contour.linewidth),
            dash: self.contour.linestyle,
        };
        let mut parts = Vec::new();
        for level in self.level_values() {
            let color = self.contour.color_at(mapping.as_ref(), level, true);
            let (Some(color), true) = (color, scales[2].is_valid(level)) else {
                continue;
            };
            // NOTE: The pieces across one cell are one part, which keeps SVG
            // output smaller
            let mut cells: BTreeMap<(usize, usize), Vec<Vec<Point3>>> = BTreeMap::new();
            for segment in grid.segments(level, &usable) {
                let ends: Option<Vec<Point3>> = segment
                    .ends
                    .iter()
                    .map(|&(x, y)| projection.unit_point((x, y, level)))
                    .collect();
                if let Some(ends) = ends {
                    cells.entry(segment.cell).or_default().push(ends);
                }
            }
            parts.extend(cells.into_iter().filter_map(|(cell, runs)| {
                Some(Part {
                    at: cell_at(projection, grid.x, grid.y, cell)?,
                    face: Face { runs, color, paint },
                })
            }));
        }
        ContourParts { parts }
    }
}

/// The lines of a [`Contour3D`] in pieces across the cells of the grid,
/// ready to be drawn.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ContourParts {
    parts: Vec<Part>,
}

impl GridParts for ContourParts {
    fn parts(&self, _: Facing) -> Vec<Part> {
        self.parts.clone()
    }
}

impl Artist for Contour3D {
    fn data_limits(&self, scales: [Scale; 3]) -> Option<DataLimits> {
        let flat = self.contour.data_limits(scales)?;
        // NOTE: The levels with lines, or the values if there are none, so
        // that the axes are 3D either way
        let levels = self
            .level_lines(scales)
            .into_iter()
            .map(|lines| lines.level);
        let z = span(&mut levels.into_iter(), scales[2]).or_else(|| {
            span(
                &mut self.contour.grid().values.iter().flatten().copied(),
                scales[2],
            )
        });
        Some(DataLimits {
            z: Some(z.unwrap_or(match scales[2] {
                Scale::Linear => (0.0, 1.0),
                Scale::Log => (1.0, 10.0),
            })),
            ..flat
        })
    }

    fn render(&self, ctx: &RenderContext) -> Group {
        let Some(projection) = ctx.projection else {
            return Group::new();
        };
        self.lines(projection.scales)
            .iter()
            .fold(Group::new(), |group, line| group.add(line.render(ctx)))
    }

    fn display_points(&self, ctx: &RenderContext) -> Vec<(f64, f64)> {
        let Some(projection) = ctx.projection else {
            return Vec::new();
        };
        self.lines(projection.scales)
            .iter()
            .flat_map(|line| line.display_points(ctx))
            .collect()
    }

    fn zorder(&self) -> f64 {
        Artist::zorder(&self.contour)
    }

    fn color_mapping(&self) -> Option<ColorMapping> {
        self.contour.color_mapping()
    }

    fn sticky_edges(&self) -> [Vec<f64>; 3] {
        self.contour.sticky_edges()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::artists::grid3d;
    use crate::artists::Target;
    use crate::projection::{Projection3D, Rotation, View};
    use crate::transform::{Rectangle, Transform};

    /// Run `f` with a context for axes from 0 to 2 on x and y, and to 4 on
    /// z, turning by `rotation`.
    fn with_ctx<R>(
        rotation: Option<Rotation>,
        f: impl FnOnce(&RenderContext, &Projection3D) -> R,
    ) -> R {
        let projection = Projection3D {
            rectangle: Rectangle::new(0.0, 0.0, 200.0, 200.0),
            limits: [(0.0, 2.0), (0.0, 2.0), (0.0, 4.0)],
            scales: [Scale::Linear; 3],
            view: View {
                rotation,
                ..View::default()
            },
        };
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
            projection: Some(&projection),
            target: Target::Vector,
            id: "test",
        };
        f(&ctx, &projection)
    }

    fn render(contour: &Contour3D, rotation: Option<Rotation>) -> String {
        with_ctx(rotation, |ctx, _| contour.render(ctx).to_string())
    }

    fn peak() -> Contour3D {
        let x = vec![0.0, 1.0, 2.0];
        let values = vec![
            vec![0.0, 1.0, 0.0],
            vec![1.0, 4.0, 1.0],
            vec![0.0, 1.0, 0.0],
        ];
        Contour3D::new(x.clone(), x, values)
    }

    #[test]
    fn lifts_each_line_to_its_level() {
        let mut contour = peak();
        contour.levels([2.0, 3.0, 9.0]);
        let lines = contour.lines([Scale::Linear; 3]);
        assert_eq!(lines.len(), 2);
        let limits = contour.data_limits([Scale::Linear; 3]).unwrap();
        // NOTE: Only the levels with lines
        assert_eq!(limits.z, Some((2.0, 3.0)));
        assert_eq!(limits.x, (0.0, 2.0));
        assert_eq!(render(&contour, None).matches("<path").count(), 2);
    }

    #[test]
    fn is_3d_without_lines_too() {
        let mut contour = peak();
        contour.levels([9.0]);
        let limits = contour.data_limits([Scale::Linear; 3]).unwrap();
        assert_eq!(limits.z, Some((0.0, 4.0)));
    }

    #[test]
    fn turns_with_the_view() {
        let mut contour = peak();
        contour.levels([2.0]);
        let rotation = Rotation {
            period: 4.0,
            frames: 8,
        };
        let svg = render(&contour, Some(rotation));
        // NOTE: A level line lies on its plane, the same in every quarter
        assert!(svg.contains(r#"class="szz""#), "{svg}");
        assert!(!svg.contains("<animate"));
    }

    #[test]
    fn cuts_lines_into_pieces_across_cells() {
        let mut contour = peak();
        contour.levels([2.0]).linestyle(Dash::Dashed);
        let facing = Facing {
            x: true,
            y: false,
            z: true,
        };
        let (parts, level) = with_ctx(None, |ctx, projection| {
            let level = projection.unit_point((0.0, 0.0, 2.0)).unwrap().2;
            (contour.prepare(ctx, projection).parts(facing), level)
        });
        // NOTE: The loop around the peak crosses each of the four cells
        assert_eq!(parts.len(), 4);
        for part in &parts {
            assert!(part.face.runs.iter().flatten().all(|p| p.2 == level));
            assert!(matches!(
                part.face.paint,
                Paint::Line {
                    dash: Dash::Dashed,
                    ..
                }
            ));
        }
    }

    #[test]
    fn lies_among_the_faces_of_a_surface_only() {
        let x = vec![0.0, 1.0, 2.0];
        let values = vec![
            vec![0.0, 1.0, 0.0],
            vec![1.0, 4.0, 1.0],
            vec![0.0, 1.0, 0.0],
        ];
        let mut fig = crate::Figure::new();
        let ax = &mut fig.subplots(1, 1)[0];
        ax.set_rotation(None);
        ax.surface(x.clone(), x.clone(), values.clone());
        ax.contour3d(x.clone(), x.clone(), values.clone())
            .levels([2.0]);
        let svg = fig.to_svg();
        let lines: Vec<bool> = svg
            .split("<path")
            .skip(1)
            .map(|path| path[..path.find('>').unwrap()].contains(r#"fill="none""#))
            .collect();
        // NOTE: A face, then the piece of line across it, for each cell
        assert_eq!(lines[lines.len() - 8..], [false, true].repeat(4));

        // NOTE: Without a surface, lines are drawn whole
        let contour = Contour3D::new(x.clone(), x, values);
        with_ctx(None, |ctx, projection| {
            assert!(grid3d::prepare(&contour, ctx, projection, false).is_none());
            assert!(grid3d::prepare(&contour, ctx, projection, true).is_some());
        });
    }
}
