use svg::node::element::Group;

use super::contour::LevelLines;
use super::{span, Artist, Contour, Levels, Line, RenderContext};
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
/// fig.subplots(1, 1)[0]
///     .contour3d(x.clone(), x, values)
///     .levels(5)
///     .colormap("plasma");
/// ```
///
/// The lines are found as those of a [`Contour`] are.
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

    /// Drawing order; artists with a lower zorder are drawn first. Default `2`.
    pub fn zorder(&mut self, zorder: f64) -> &mut Self {
        Contour::zorder(&mut self.contour, zorder);
        self
    }

    /// The levels lines are drawn at, in order.
    pub fn level_values(&self) -> Vec<f64> {
        self.contour.level_values()
    }

    /// The lines at each level that can be shown on `scales`, through the
    /// points that can be shown.
    fn level_lines(&self, scales: [Scale; 3]) -> Vec<LevelLines> {
        let grid = self.contour.grid();
        let usable =
            |(i, j): (usize, usize)| scales[0].is_valid(grid.x[i]) && scales[1].is_valid(grid.y[j]);
        let mut lines = self.contour.lines(&usable);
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
}

impl Artist for Contour3D {
    fn data_limits(&self, scales: [Scale; 3]) -> Option<DataLimits> {
        let flat = self.contour.data_limits(scales)?;
        // NOTE: The levels drawn, or the values if there are no lines, so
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
    use crate::artists::Target;
    use crate::projection::{Projection3D, Rotation, View};
    use crate::transform::{Rectangle, Transform};

    fn render(contour: &Contour3D, rotation: Option<Rotation>) -> String {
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
        contour.render(&ctx).to_string()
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
        assert_eq!(svg.matches("<animate").count(), 1, "{svg}");
    }
}
