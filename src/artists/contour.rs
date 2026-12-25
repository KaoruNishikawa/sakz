use std::fmt::Write;
use std::str::FromStr;

use svg::node::element::Group;

use super::contouring::Grid;
use super::heatmap::check_rows;
use super::{px, span, write_paint, Artist, Line, RenderContext};
use crate::error::{Error, Result};
use crate::style::{BuiltinColormap, Color, ColorMapping, Colormap, Dash};
use crate::ticks::nice_step;
use crate::transform::{DataLimits, Scale};

/// The values a [`Contour`] draws its lines at, or fills between.
#[derive(Clone, Debug, PartialEq)]
pub enum Levels {
    /// Levels at round values, chosen as ticks of an axis are, with steps
    /// that split the range of the values into at most `count + 1` parts,
    /// as matplotlib does. Lines are drawn at those within the range, and
    /// bands span all of it.
    Count(usize),
    /// These levels, which must increase.
    Values(Vec<f64>),
}

impl Default for Levels {
    fn default() -> Self {
        Self::Count(7)
    }
}

impl Levels {
    /// Panic unless there are levels, with values that increase.
    fn check(&self) {
        match self {
            Levels::Count(count) => assert!(*count > 0, "levels must have at least 1 level"),
            Levels::Values(values) => {
                assert!(!values.is_empty(), "levels must have at least 1 level");
                assert!(
                    values.iter().all(|v| v.is_finite()) && values.windows(2).all(|w| w[0] < w[1]),
                    "levels must be finite and increase, got {values:?}"
                );
            }
        }
    }
}

impl From<usize> for Levels {
    /// About `count` levels at round values.
    fn from(count: usize) -> Self {
        Self::Count(count)
    }
}

impl From<Vec<f64>> for Levels {
    fn from(values: Vec<f64>) -> Self {
        Self::Values(values)
    }
}

impl<const N: usize> From<[f64; N]> for Levels {
    fn from(values: [f64; N]) -> Self {
        Self::Values(values.to_vec())
    }
}

/// The lines of a contour plot at one level.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct LevelLines {
    pub(super) level: f64,
    /// Runs of points, each ending where it starts if it closes.
    pub(super) runs: Vec<Vec<(f64, f64)>>,
}

/// How a [`Contour`] is drawn.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ContourStyle {
    /// A line where the values cross each level.
    #[default]
    Lines,
    /// A band of color between each pair of consecutive levels.
    Filled,
}

impl FromStr for ContourStyle {
    type Err = Error;

    /// Parse `"lines"` or `"filled"`.
    fn from_str(s: &str) -> Result<Self> {
        match s {
            "lines" => Ok(Self::Lines),
            "filled" => Ok(Self::Filled),
            _ => Err(Error::InvalidArgument(format!(
                "'{s}' is not a valid contour style; use 'lines' or 'filled'"
            ))),
        }
    }
}

/// How the levels of a [`Contour`] are colored.
#[derive(Clone, Debug, PartialEq)]
pub enum ContourColor {
    /// Every level in one color.
    Single(Color),
    /// Each level, or each band by the level halfway through it, through a
    /// colormap.
    Levels(Colormap),
}

/// A contour plot of values on a grid: lines where the values cross each
/// level, or bands of color between levels. The value at column `i` and row
/// `j` is `values[j][i]`, at `(x[i], y[j])`.
///
/// Create it with [`Axes::contour`](crate::Axes::contour), then chain
/// setters:
///
/// ```
/// use sakz::ContourStyle;
///
/// let mut fig = sakz::Figure::new();
/// let x = vec![0.0, 1.0, 2.0];
/// let values = vec![vec![0.0, 1.0, 0.0], vec![1.0, 3.0, 1.0], vec![0.0, 1.0, 0.0]];
/// fig.subplots(1, 1)[0]
///     .contour(x.clone(), x, values)
///     .levels([0.5, 1.5, 2.5])
///     .style(ContourStyle::Filled)
///     .colormap("magma");
/// ```
///
/// Values run linearly between neighboring points of the grid, so `x` and
/// `y` should be in increasing or decreasing order. Lines stop at missing
/// values, such as NaN, and bands leave the cells around them empty.
#[derive(Clone, Debug)]
pub struct Contour {
    x: Vec<f64>,
    y: Vec<f64>,
    /// Rows of values, one for each y, with one value for each x.
    values: Vec<Vec<f64>>,
    levels: Levels,
    style: ContourStyle,
    color: ContourColor,
    color_range: (Option<f64>, Option<f64>),
    pub(super) linewidth: f64,
    pub(super) linestyle: Dash,
    alpha: Option<f64>,
    zorder: Option<f64>,
}

impl Contour {
    /// A contour plot of `values[j][i]` at `(x[i], y[j])`.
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
            levels: Levels::default(),
            style: ContourStyle::default(),
            color: ContourColor::Levels(BuiltinColormap::Viridis.into()),
            color_range: (None, None),
            linewidth: 1.5,
            linestyle: Dash::Solid,
            alpha: None,
            zorder: None,
        }
    }

    /// The levels lines are drawn at and bands fill between: a [`Levels`],
    /// a count, or the levels themselves. Default `7`: up to about 7 lines
    /// at round values.
    ///
    /// # Panics
    ///
    /// Panics if there are no levels, or they do not increase.
    pub fn levels(&mut self, levels: impl Into<Levels>) -> &mut Self {
        let levels = levels.into();
        levels.check();
        self.levels = levels;
        self
    }

    /// Lines at each level, or bands between them. Default
    /// [`ContourStyle::Lines`].
    pub fn style(&mut self, style: ContourStyle) -> &mut Self {
        self.style = style;
        self
    }

    /// Draw every level in `color`.
    pub fn color(&mut self, color: impl Into<Color>) -> &mut Self {
        self.color = ContourColor::Single(color.into());
        self
    }

    /// Color each level through `colormap`, a [`Colormap`] or the name of a
    /// built-in one. Default `"viridis"`.
    pub fn colormap(&mut self, colormap: impl Into<Colormap>) -> &mut Self {
        self.color = ContourColor::Levels(colormap.into());
        self
    }

    /// The values mapped to the two ends of the colormap; `None` for an end
    /// keeps it at the lowest or highest level.
    pub fn color_range(
        &mut self,
        min: impl Into<Option<f64>>,
        max: impl Into<Option<f64>>,
    ) -> &mut Self {
        self.color_range = (min.into(), max.into());
        self
    }

    /// Width of the lines in points. Default `1.5`.
    pub fn linewidth(&mut self, width: f64) -> &mut Self {
        self.linewidth = width.max(0.0);
        self
    }

    /// The dash pattern of the lines. Default solid.
    pub fn linestyle(&mut self, dash: Dash) -> &mut Self {
        self.linestyle = dash;
        self
    }

    /// Opacity of the lines or bands, replacing the alpha of their colors.
    pub fn alpha(&mut self, alpha: f64) -> &mut Self {
        self.alpha = Some(alpha.clamp(0.0, 1.0));
        self
    }

    /// Drawing order; artists with a lower zorder are drawn first. Default
    /// `2` for lines and `1` for bands, so that lines drawn over bands show.
    pub fn zorder(&mut self, zorder: f64) -> &mut Self {
        self.zorder = Some(zorder);
        self
    }

    /// The levels lines are drawn at and bands fill between, in order.
    pub fn level_values(&self) -> Vec<f64> {
        let count = match &self.levels {
            Levels::Values(values) => return values.clone(),
            Levels::Count(count) => *count,
        };
        let Some((min, max)) = span(&mut self.values.iter().flatten().copied(), Scale::Linear)
        else {
            return Vec::new();
        };
        if min == max {
            return Vec::new();
        }
        let step = nice_step(max - min, count + 1);
        let first = (min / step + 1e-9).floor() as i64;
        let last = (max / step - 1e-9).ceil() as i64;
        let levels = (first..=last).map(|k| k as f64 * step);
        match self.style {
            // NOTE: As in matplotlib, lines only at levels the values cross,
            // and bands that cover all the values
            ContourStyle::Lines => levels.filter(|l| min < *l && *l < max).collect(),
            ContourStyle::Filled => levels.collect(),
        }
    }

    pub(super) fn grid(&self) -> Grid<'_> {
        Grid {
            x: &self.x,
            y: &self.y,
            values: &self.values,
        }
    }

    pub(super) fn mapping(&self) -> Option<ColorMapping> {
        let ContourColor::Levels(colormap) = &self.color else {
            return None;
        };
        Some(ColorMapping::new(
            colormap.clone(),
            Scale::Linear,
            self.level_values().into_iter(),
            self.color_range,
        ))
    }

    /// The color of `level`, as mapped by `mapping`, with alpha if `alpha`.
    pub(super) fn color_at(
        &self,
        mapping: Option<&ColorMapping>,
        level: f64,
        alpha: bool,
    ) -> Option<Color> {
        let color = self.base_color(mapping, level)?;
        Some(match (self.alpha, alpha) {
            (Some(a), true) => color.with_alpha(a),
            _ => color,
        })
    }

    /// The color of `level`, as mapped by `mapping`, without alpha.
    fn base_color(&self, mapping: Option<&ColorMapping>, level: f64) -> Option<Color> {
        match (&self.color, mapping) {
            (ContourColor::Single(color), _) => Some(*color),
            (ContourColor::Levels(_), Some(mapping)) => mapping.color(level),
            (ContourColor::Levels(_), None) => None,
        }
    }

    /// `line` in the style of the lines, and the color of `level`.
    pub(super) fn styled(
        &self,
        mapping: Option<&ColorMapping>,
        level: f64,
        mut line: Line,
    ) -> Line {
        if let Some(color) = self.base_color(mapping, level) {
            line.color(color);
        }
        if let Some(alpha) = self.alpha {
            line.alpha(alpha);
        }
        line.linewidth(self.linewidth).linestyle(self.linestyle);
        line
    }

    /// The lines at each level, as their level and runs of points, through
    /// the points `usable` on the scales of the axes.
    pub(super) fn lines(&self, usable: &dyn Fn((usize, usize)) -> bool) -> Vec<LevelLines> {
        let grid = self.grid();
        self.level_values()
            .into_iter()
            .map(|level| LevelLines {
                level,
                runs: grid.lines(level, usable),
            })
            .filter(|lines| !lines.runs.is_empty())
            .collect()
    }

    /// The coordinates of runs, broken apart by NaN, as a [`Line`] takes them.
    pub(super) fn broken(runs: &[Vec<(f64, f64)>]) -> (Vec<f64>, Vec<f64>) {
        let mut xs = Vec::new();
        let mut ys = Vec::new();
        for (r, run) in runs.iter().enumerate() {
            if r > 0 {
                xs.push(f64::NAN);
                ys.push(f64::NAN);
            }
            for &(x, y) in run {
                xs.push(x);
                ys.push(y);
            }
        }
        (xs, ys)
    }

    fn render_lines(&self, ctx: &RenderContext, usable: &dyn Fn((usize, usize)) -> bool) -> Group {
        let mapping = self.mapping();
        let mut group = Group::new();
        for LevelLines { level, runs } in self.lines(usable) {
            let (xs, ys) = Self::broken(&runs);
            let line = self.styled(mapping.as_ref(), level, Line::new(xs, ys));
            group = group.add(line.render(ctx));
        }
        group
    }

    /// Each band as the region from its lower level up to the highest
    /// level, drawn over the bands below it.
    fn render_bands(&self, ctx: &RenderContext, usable: &dyn Fn((usize, usize)) -> bool) -> Group {
        let levels = self.level_values();
        let Some(&top) = levels.last() else {
            return Group::new();
        };
        let mapping = self.mapping();
        let grid = self.grid();
        let transform = ctx.transform;
        let mut bands = String::new();
        for pair in levels.windows(2) {
            // NOTE: Without alpha, which applies to all the bands at once
            let color = self.base_color(mapping.as_ref(), (pair[0] + pair[1]) / 2.0);
            let Some(color) = color else {
                continue;
            };
            // NOTE: Bands that meet would show the background faintly where
            // their anti-aliased edges meet; reaching up to the top level,
            // each band lies under the next ones instead
            let polygons = grid.region(pair[0], top, usable);
            if polygons.is_empty() {
                continue;
            }
            let mut d = String::new();
            for polygon in polygons {
                for (k, &(x, y)) in polygon.iter().enumerate() {
                    let command = if k == 0 { 'M' } else { 'L' };
                    write!(d, "{command}{} {}", px(transform.x(x)), px(transform.y(y)))
                        .expect("writing to a String");
                }
                d.push('Z');
            }
            write!(bands, r#"<path d="{d}""#).expect("writing to a String");
            write_paint(&mut bands, "fill", color);
            bands.push_str("/>");
        }
        let group = Group::new().add(svg::node::Blob::new(bands));
        match self.alpha {
            // NOTE: The bands overlap, so their opacity applies to them as a
            // whole
            Some(alpha) => group.set("opacity", alpha),
            None => group,
        }
    }
}

impl Artist for Contour {
    fn data_limits(&self, scales: [Scale; 3]) -> Option<DataLimits> {
        Some(DataLimits {
            x: span(&mut self.x.iter().copied(), scales[0])?,
            y: span(&mut self.y.iter().copied(), scales[1])?,
            z: None,
        })
    }

    fn render(&self, ctx: &RenderContext) -> Group {
        if ctx.projection.is_some() {
            // NOTE: Contour lines in 3D axes are drawn with `Contour3D`
            return Group::new();
        }
        let transform = ctx.transform;
        let usable = |(i, j): (usize, usize)| {
            transform.x_scale.is_valid(self.x[i]) && transform.y_scale.is_valid(self.y[j])
        };
        match self.style {
            ContourStyle::Lines => self.render_lines(ctx, &usable),
            ContourStyle::Filled => self.render_bands(ctx, &usable),
        }
    }

    fn zorder(&self) -> f64 {
        self.zorder.unwrap_or(match self.style {
            ContourStyle::Lines => 2.0,
            ContourStyle::Filled => 1.0,
        })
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
    use crate::transform::{Rectangle, Transform};

    fn render(contour: &Contour) -> String {
        let transform = Transform {
            rectangle: Rectangle::new(0.0, 0.0, 100.0, 100.0),
            x_limits: (0.0, 2.0),
            y_limits: (0.0, 2.0),
            x_scale: Scale::Linear,
            y_scale: Scale::Linear,
        };
        let ctx = RenderContext {
            transform: &transform,
            dpi: 72.0,
            projection: None,
            target: Target::Vector,
            id: "test",
        };
        contour.render(&ctx).to_string()
    }

    /// A peak of 4 in the middle of a 3 by 3 grid.
    fn peak() -> Contour {
        let x = vec![0.0, 1.0, 2.0];
        let values = vec![
            vec![0.0, 1.0, 0.0],
            vec![1.0, 4.0, 1.0],
            vec![0.0, 1.0, 0.0],
        ];
        Contour::new(x.clone(), x, values)
    }

    #[test]
    fn chooses_round_levels() {
        let mut contour = peak();
        // NOTE: Lines only where the values cross; bands over all of them
        assert_eq!(contour.level_values(), [0.5, 1.0, 1.5, 2.0, 2.5, 3.0, 3.5]);
        contour.style(ContourStyle::Filled);
        assert_eq!(contour.level_values().first(), Some(&0.0));
        assert_eq!(contour.level_values().last(), Some(&4.0));
        contour.levels(2);
        assert_eq!(contour.level_values(), [0.0, 2.0, 4.0]);
        contour.levels([1.0, 3.0]);
        assert_eq!(contour.level_values(), [1.0, 3.0]);
        let flat = Contour::new(vec![0.0, 1.0], vec![0.0, 1.0], vec![vec![1.0; 2]; 2]);
        assert!(flat.level_values().is_empty());
    }

    #[test]
    fn draws_a_line_for_each_level_in_its_color() {
        let mut contour = peak();
        contour.levels([2.0, 3.0]);
        let svg = render(&contour);
        assert_eq!(svg.matches("<path").count(), 2, "{svg}");
        let mapping = contour.mapping().unwrap();
        assert_eq!(mapping.range, (2.0, 3.0));
        for level in [2.0, 3.0] {
            let color = mapping.color(level).unwrap().to_hex_rgb();
            assert!(svg.contains(&format!(r#"stroke="{color}""#)), "{svg}");
        }
        contour.color("red");
        assert!(render(&contour).contains(r##"stroke="#ff0000""##));
        assert!(contour.color_mapping().is_none());
    }

    #[test]
    fn stacks_each_band_over_those_below() {
        let mut contour = peak();
        contour
            .levels([0.0, 2.0, 4.0])
            .style(ContourStyle::Filled)
            .alpha(0.5);
        let svg = render(&contour);
        assert_eq!(svg.matches("<path").count(), 2, "{svg}");
        // NOTE: The lower band spans the whole grid, merged along each row
        assert!(
            svg.contains(r#"d="M0 100L100 100L100 50L0 50ZM0 50L100 50L100 0L0 0Z""#),
            "{svg}"
        );
        // NOTE: The opacity applies to the bands as a whole, so where they
        // overlap does not show
        assert!(svg.contains(r#"opacity="0.5""#), "{svg}");
        assert!(!svg.contains("fill-opacity"), "{svg}");
        let mapping = contour.mapping().unwrap();
        let middle = mapping.color(1.0).unwrap().to_hex_rgb();
        assert!(svg.contains(&format!(r#"fill="{middle}""#)), "{svg}");
    }

    #[test]
    fn spans_the_grid_and_draws_lines_over_bands() {
        let mut contour = peak();
        let limits = contour.data_limits([Scale::Linear; 3]).unwrap();
        assert_eq!(
            (limits.x, limits.y, limits.z),
            ((0.0, 2.0), (0.0, 2.0), None)
        );
        assert_eq!(contour.sticky_edges()[0], [0.0, 2.0]);
        assert_eq!(Artist::zorder(&contour), 2.0);
        contour.style(ContourStyle::Filled);
        assert_eq!(Artist::zorder(&contour), 1.0);
        Contour::zorder(&mut contour, 3.0);
        assert_eq!(Artist::zorder(&contour), 3.0);
    }

    #[test]
    fn parses_styles() {
        assert_eq!(
            "filled".parse::<ContourStyle>().unwrap(),
            ContourStyle::Filled
        );
        assert!("dotted".parse::<ContourStyle>().is_err());
    }

    #[test]
    #[should_panic(expected = "levels must be finite and increase")]
    fn checks_that_levels_increase() {
        peak().levels([2.0, 1.0]);
    }
}
