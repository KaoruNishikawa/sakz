use svg::node::element::{Group, Path};

use super::contour::LevelLines;
use super::{
    paint, polyline_d, span, Artist, Contour, ContourStyle, Levels, Line, RenderContext, Target,
};
use crate::projection::{Point3, Projection3D};
use crate::style::{Color, ColorMapping, Colormap, Dash};
use crate::transform::{DataLimits, Scale};

/// A band of a filled 3D contour plot: the region between two levels, laid
/// flat at the height halfway between them.
#[derive(Clone, Debug, PartialEq)]
struct Band {
    height: f64,
    low: f64,
    high: f64,
    /// Polygons in data coordinates, on the plane of x and y.
    polygons: Vec<Vec<(f64, f64)>>,
}

/// A 3D contour plot of values on a grid: the lines where the values cross
/// each level, each lifted to its level on z, or bands of color between
/// levels, each laid flat halfway between them, as in matplotlib. The value
/// at column `i` and row `j` is `values[j][i]`, at `(x[i], y[j])`. Axes
/// holding it are drawn in 3D.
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
/// The lines and bands are found as those of a [`Contour`] are.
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

    /// Lines at each level, or bands between them. Default
    /// [`ContourStyle::Lines`].
    pub fn style(&mut self, style: ContourStyle) -> &mut Self {
        self.contour.style(style);
        self
    }

    /// The levels lines are drawn at and bands fill between: a [`Levels`], a count, or the levels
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

    /// Opacity of the lines or bands, replacing the alpha of their colors.
    pub fn alpha(&mut self, alpha: f64) -> &mut Self {
        self.contour.alpha(alpha);
        self
    }

    /// Drawing order; artists with a lower zorder are drawn first. Default
    /// `2` for lines and `1` for bands.
    pub fn zorder(&mut self, zorder: f64) -> &mut Self {
        Contour::zorder(&mut self.contour, zorder);
        self
    }

    /// The levels lines are drawn at and bands fill between, in order.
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

    /// The bands between each two levels with a height that can be shown on
    /// `scales`, through the points that can be shown, from the lowest.
    fn bands(&self, scales: [Scale; 3]) -> Vec<Band> {
        let grid = self.contour.grid();
        let usable = self.usable(scales);
        self.level_values()
            .windows(2)
            .filter_map(|pair| {
                let (low, high) = (pair[0], pair[1]);
                let height =
                    scales[2].inverse((scales[2].forward(low) + scales[2].forward(high)) / 2.0);
                if !(scales[2].is_valid(low) && scales[2].is_valid(high)) {
                    return None;
                }
                let polygons = grid.region(low, high, &usable);
                (!polygons.is_empty()).then_some(Band {
                    height,
                    low,
                    high,
                    polygons,
                })
            })
            .collect()
    }

    /// The heights lines or bands are drawn at.
    fn heights(&self, scales: [Scale; 3]) -> Vec<f64> {
        match self.contour.style {
            ContourStyle::Lines => self
                .level_lines(scales)
                .into_iter()
                .map(|lines| lines.level)
                .collect(),
            ContourStyle::Filled => self.bands(scales).into_iter().map(|b| b.height).collect(),
        }
    }

    /// The bands, from the farthest to the nearest: from the lowest when
    /// seen from above, as each lies flat. They stay in that order while
    /// the view turns.
    fn render_bands(&self, ctx: &RenderContext, projection: &Projection3D) -> Group {
        let mapping = self.contour.mapping();
        let camera = projection.camera();
        let turn = match ctx.target {
            Target::Vector => projection.turn(),
            Target::Raster => None,
        };
        let mut bands = self.bands(projection.scales);
        if projection.view.elevation.to_radians().sin() < 0.0 {
            bands.reverse();
        }
        let mut group = Group::new();
        for band in bands {
            let middle = (band.low + band.high) / 2.0;
            let Some(color) = self.contour.color_at(mapping.as_ref(), middle, true) else {
                continue;
            };
            let units: Vec<Vec<Point3>> = band
                .polygons
                .iter()
                .filter_map(|polygon| {
                    polygon
                        .iter()
                        .map(|&(x, y)| projection.unit_point((x, y, band.height)))
                        .collect()
                })
                .collect();
            let d = polyline_d(
                units
                    .iter()
                    .map(|run| run.iter().map(|u| camera.project(*u))),
            );
            let mut path = paint(Path::new().set("d", d), "fill", color);
            if let Some(turn) = &turn {
                path = path.add(turn.polyline(&units, None));
            }
            group = group.add(path);
        }
        group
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
        // NOTE: The heights drawn at, or the values if nothing is drawn, so
        // that the axes are 3D either way
        let z = span(&mut self.heights(scales).into_iter(), scales[2]).or_else(|| {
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
        match self.contour.style {
            ContourStyle::Lines => self
                .lines(projection.scales)
                .iter()
                .fold(Group::new(), |group, line| group.add(line.render(ctx))),
            ContourStyle::Filled => self.render_bands(ctx, projection),
        }
    }

    fn display_points(&self, ctx: &RenderContext) -> Vec<(f64, f64)> {
        let Some(projection) = ctx.projection else {
            return Vec::new();
        };
        match self.contour.style {
            ContourStyle::Lines => self
                .lines(projection.scales)
                .iter()
                .flat_map(|line| line.display_points(ctx))
                .collect(),
            ContourStyle::Filled => self
                .bands(projection.scales)
                .iter()
                .flat_map(|band| {
                    band.polygons
                        .iter()
                        .flatten()
                        .filter_map(|&(x, y)| projection.project((x, y, band.height)))
                        .collect::<Vec<_>>()
                })
                .collect(),
        }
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

    #[test]
    fn lays_bands_flat_halfway_between_levels() {
        let mut contour = peak();
        contour
            .levels([0.0, 2.0, 4.0, 9.0])
            .style(ContourStyle::Filled);
        let bands = contour.bands([Scale::Linear; 3]);
        // NOTE: Nothing reaches above 4
        let heights: Vec<f64> = bands.iter().map(|b| b.height).collect();
        assert_eq!(heights, [1.0, 3.0]);
        let limits = contour.data_limits([Scale::Linear; 3]).unwrap();
        assert_eq!(limits.z, Some((1.0, 3.0)));
        assert_eq!(Artist::zorder(&contour), 1.0);
    }

    #[test]
    fn draws_lower_bands_first_from_above() {
        let mut contour = peak();
        contour.levels([0.0, 2.0, 4.0]).style(ContourStyle::Filled);
        let mapping = contour.contour.mapping().unwrap();
        let (low, high) = (
            mapping.color(1.0).unwrap().to_hex_rgb(),
            mapping.color(3.0).unwrap().to_hex_rgb(),
        );
        let svg = render(&contour, None);
        assert_eq!(svg.matches("<path").count(), 2);
        assert!(svg.find(&low).unwrap() < svg.find(&high).unwrap(), "{svg}");
        let animated = render(
            &contour,
            Some(Rotation {
                period: 4.0,
                frames: 8,
            }),
        );
        assert_eq!(animated.matches("<animate").count(), 2);
    }
}
