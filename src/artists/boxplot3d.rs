use svg::node::element::{Group, Path};

use super::blocks::{self, Face, Facing, Paint};
use super::boxplot::OUTLIER_SIZE;
use super::grid3d::farther_first;
use super::{paint, polyline_d, span, Artist, BoxStatistics, RenderContext, Whiskers};
use crate::projection::{Point3, Projection3D};
use crate::style::{Color, Dash, TAB10};
use crate::transform::{DataLimits, Scale};

/// Brightness of the sides of the boxes facing along x and y, relative to
/// their tops, as for 3D bars.
const SHADE_X: f64 = 0.8;
const SHADE_Y: f64 = 0.65;

/// A 3D box plot over a grid: a box for the set of values `datasets[j][i]`
/// at each point `(x[i], y[j])`, from the first to the third quartile on z,
/// with a line around it at the median, whiskers out to the farthest values
/// within reach, and the outliers past them. Axes holding it are drawn in
/// 3D.
///
/// Create it with [`Axes::boxplot3d`](crate::Axes::boxplot3d), then chain
/// setters:
///
/// ```
/// let mut fig = sakz::Figure::new();
/// let datasets = vec![
///     vec![vec![1.0, 2.0, 3.0], vec![2.0, 5.0, 4.0]],
///     vec![vec![0.0, 1.0, 9.0], vec![3.0, 3.5, 4.0]],
/// ];
/// fig.subplots(1, 1)[0]
///     .boxplot3d(vec![0.0, 1.0], vec![0.0, 1.0], datasets)
///     .color("orange");
/// ```
///
/// The boxes are drawn from back to front, which is exact as long as they
/// do not overlap: [`BoxPlot3D::width`] and [`BoxPlot3D::depth`] at most the
/// spacing of the grid. Values that are not finite are left out, and so are
/// sets with no values left.
#[derive(Clone, Debug)]
pub struct BoxPlot3D {
    x: Vec<f64>,
    y: Vec<f64>,
    /// Rows of sets of values, one row for each y, with one set for each x.
    datasets: Vec<Vec<Vec<f64>>>,
    width: f64,
    depth: f64,
    whiskers: Whiskers,
    color: Color,
    edgecolor: Color,
    linewidth: f64,
    shade: bool,
    outliers: bool,
    alpha: Option<f64>,
    label: Option<String>,
    zorder: f64,
}

impl BoxPlot3D {
    /// A box for each set of values `datasets[j][i]`, at `(x[i], y[j])`.
    ///
    /// # Panics
    ///
    /// Panics unless `datasets` has a row for each y, and each row a set
    /// for each x.
    pub fn new(
        x: impl Into<Vec<f64>>,
        y: impl Into<Vec<f64>>,
        datasets: impl Into<Vec<Vec<Vec<f64>>>>,
    ) -> Self {
        let (x, y, datasets) = (x.into(), y.into(), datasets.into());
        assert_eq!(
            datasets.len(),
            y.len(),
            "datasets must have a row for each y: {} rows, got {}",
            y.len(),
            datasets.len()
        );
        for (j, row) in datasets.iter().enumerate() {
            assert_eq!(
                row.len(),
                x.len(),
                "each row of datasets must have a set for each x: {}, got {} in row {j}",
                x.len(),
                row.len()
            );
        }
        Self {
            x,
            y,
            datasets,
            width: 0.5,
            depth: 0.5,
            whiskers: Whiskers::default(),
            color: TAB10[0],
            edgecolor: Color::BLACK,
            linewidth: 1.0,
            shade: true,
            outliers: true,
            alpha: None,
            label: None,
            zorder: 1.0,
        }
    }

    /// The number of boxes, one for each point of the grid.
    pub fn len(&self) -> usize {
        self.x.len() * self.y.len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Size of each box along x, in data units. Default `0.5`.
    pub fn width(&mut self, width: f64) -> &mut Self {
        self.width = width.max(0.0);
        self
    }

    /// Size of each box along y, in data units. Default `0.5`.
    pub fn depth(&mut self, depth: f64) -> &mut Self {
        self.depth = depth.max(0.0);
        self
    }

    /// How far the whiskers reach. Default
    /// [`Whiskers::InterquartileRange`] of `1.5`.
    pub fn whiskers(&mut self, whiskers: Whiskers) -> &mut Self {
        self.whiskers = whiskers;
        self
    }

    /// Fill color of the boxes.
    pub fn color(&mut self, color: impl Into<Color>) -> &mut Self {
        self.color = color.into();
        self
    }

    /// Color of the lines: the edges of the boxes, the medians, the whiskers
    /// and the outliers. Default black.
    pub fn edgecolor(&mut self, color: impl Into<Color>) -> &mut Self {
        self.edgecolor = color.into();
        self
    }

    /// Width of the lines in points. Default `1`.
    pub fn linewidth(&mut self, width: f64) -> &mut Self {
        self.linewidth = width.max(0.0);
        self
    }

    /// Whether the sides of the boxes are darker than their tops. Default
    /// `true`.
    pub fn shade(&mut self, shade: bool) -> &mut Self {
        self.shade = shade;
        self
    }

    /// Whether the outliers are drawn. Default `true`.
    pub fn outliers(&mut self, outliers: bool) -> &mut Self {
        self.outliers = outliers;
        self
    }

    /// Opacity of the boxes and lines, replacing the alpha of their colors.
    pub fn alpha(&mut self, alpha: f64) -> &mut Self {
        self.alpha = Some(alpha.clamp(0.0, 1.0));
        self
    }

    /// Label shown in the legend.
    pub fn label(&mut self, label: impl Into<String>) -> &mut Self {
        self.label = Some(label.into());
        self
    }

    /// Drawing order; artists with a lower zorder are drawn first. Default
    /// `1`, as for 3D bars.
    pub fn zorder(&mut self, zorder: f64) -> &mut Self {
        self.zorder = zorder;
        self
    }

    /// What each box shows, in rows as the sets of values are, or `None`
    /// for a set with no finite values.
    pub fn statistics(&self) -> Vec<Vec<Option<BoxStatistics>>> {
        self.datasets
            .iter()
            .map(|row| {
                row.iter()
                    .map(|values| BoxStatistics::new(values, self.whiskers))
                    .collect()
            })
            .collect()
    }

    /// The boxes that can be shown on `scales`: their centers on x and y,
    /// with their statistics.
    fn boxes(&self, scales: [Scale; 3]) -> Vec<((f64, f64), BoxStatistics)> {
        let mut boxes = Vec::new();
        for (row, &y) in self.statistics().into_iter().zip(&self.y) {
            for (statistics, &x) in row.into_iter().zip(&self.x) {
                if let (Some(statistics), true) =
                    (statistics, scales[0].is_valid(x) && scales[1].is_valid(y))
                {
                    boxes.push(((x, y), statistics));
                }
            }
        }
        boxes
    }

    fn with_alpha(&self, color: Color) -> Color {
        self.alpha.map_or(color, |a| color.with_alpha(a))
    }

    /// The boxes in the unit space of `projection`, ready to be drawn.
    fn units(&self, projection: &Projection3D) -> Vec<UnitBox> {
        let (hw, hd) = (self.width / 2.0, self.depth / 2.0);
        // NOTE: A value that cannot be shown on z, as zero on a log scale,
        // is put at the lower limit, as for 3D bars
        let z_of = |z: f64| {
            if projection.scales[2].is_valid(z) {
                z
            } else {
                let (lo, hi) = projection.limits[2];
                lo.min(hi)
            }
        };
        let unit = |x: f64, y: f64, z: f64| projection.unit_point((x, y, z_of(z)));
        self.boxes(projection.scales)
            .into_iter()
            .filter_map(|((x, y), s)| {
                let lo = unit(x - hw, y - hd, s.quartiles.0)?;
                let hi = unit(x + hw, y + hd, s.quartiles.1)?;
                let center = unit(x, y, s.median)?;
                let height = |z: f64| unit(x, y, z).map(|p| p.2);
                let outliers = if self.outliers {
                    s.outliers.iter().filter_map(|&v| height(v)).collect()
                } else {
                    Vec::new()
                };
                Some(UnitBox {
                    lo: (lo.0.min(hi.0), lo.1.min(hi.1), lo.2.min(hi.2)),
                    hi: (lo.0.max(hi.0), lo.1.max(hi.1), lo.2.max(hi.2)),
                    center,
                    whiskers: (height(s.whiskers.0)?, height(s.whiskers.1)?),
                    outliers,
                })
            })
            .collect()
    }

    /// The faces and lines of every box seen from `facing`, from back to
    /// front, with lines `line_width` and outliers `dot` pixels wide.
    fn faces(&self, boxes: &[UnitBox], facing: Facing, line_width: f64, dot: f64) -> Vec<Face> {
        let mut order: Vec<&UnitBox> = boxes.iter().collect();
        order.sort_by(|a, b| {
            farther_first(facing, (a.center.0, a.center.1), (b.center.0, b.center.1))
        });
        let fill = self.with_alpha(self.color);
        let edge = self.with_alpha(self.edgecolor);
        let line = |runs: Vec<Vec<Point3>>, width: f64| Face {
            runs,
            color: edge,
            paint: Paint::Line {
                width,
                dash: Dash::Solid,
            },
        };
        let lines = |runs: Vec<Vec<Vec<Point3>>>| -> Vec<Face> {
            if line_width <= 0.0 {
                return Vec::new();
            }
            runs.into_iter()
                .map(|runs| line(runs, line_width))
                .collect()
        };
        let shade = |factor: f64| {
            if self.shade {
                blocks::shaded(fill, factor)
            } else {
                fill
            }
        };
        let mut faces = Vec::new();
        for unit in order {
            let (x, y) = (unit.center.0, unit.center.1);
            let (hx, hy) = ((unit.hi.0 - unit.lo.0) / 4.0, (unit.hi.1 - unit.lo.1) / 4.0);
            // NOTE: A flat square, half as wide as the box, at the end of a
            // whisker
            let cap = |z: f64| {
                vec![vec![
                    (x - hx, y - hy, z),
                    (x + hx, y - hy, z),
                    (x + hx, y + hy, z),
                    (x - hx, y + hy, z),
                    (x - hx, y - hy, z),
                ]]
            };
            let dots = |below: bool| -> Vec<Face> {
                let mut zs: Vec<f64> = unit
                    .outliers
                    .iter()
                    .copied()
                    .filter(|&z| (z < unit.lo.2) == below)
                    .collect();
                zs.sort_by(f64::total_cmp);
                // NOTE: A line from a point to itself, with round caps, is
                // a dot
                zs.into_iter()
                    .map(|z| line(vec![vec![(x, y, z), (x, y, z)]], dot))
                    .collect()
            };
            // NOTE: From above, what is below the box is farther, and is
            // drawn first, each part from the lowest
            let mut below = dots(true);
            below.extend(lines(vec![
                cap(unit.whiskers.0),
                vec![vec![(x, y, unit.whiskers.0), (x, y, unit.lo.2)]],
            ]));
            let mut above = lines(vec![
                vec![vec![(x, y, unit.hi.2), (x, y, unit.whiskers.1)]],
                cap(unit.whiskers.1),
            ]);
            above.extend(dots(false));
            let mut middle = self.box_faces(unit, facing, shade);
            middle.extend(lines(vec![median(unit, facing)]));
            if facing.z {
                faces.extend(below);
                faces.extend(middle);
                faces.extend(above);
            } else {
                faces.extend(above.into_iter().rev());
                faces.extend(middle);
                faces.extend(below.into_iter().rev());
            }
        }
        faces
    }

    /// The three faces of `unit` seen from `facing`.
    fn box_faces(&self, unit: &UnitBox, facing: Facing, shade: impl Fn(f64) -> Color) -> Vec<Face> {
        let (lo, hi) = (unit.lo, unit.hi);
        let pick = |high: bool, l: f64, h: f64| if high { h } else { l };
        let (x, y, z) = (
            pick(facing.x, lo.0, hi.0),
            pick(facing.y, lo.1, hi.1),
            pick(facing.z, lo.2, hi.2),
        );
        let fill = |corners: Vec<Point3>, color: Color| Face {
            runs: vec![corners],
            color,
            paint: Paint::Fill,
        };
        vec![
            fill(
                vec![
                    (x, lo.1, lo.2),
                    (x, hi.1, lo.2),
                    (x, hi.1, hi.2),
                    (x, lo.1, hi.2),
                    (x, lo.1, lo.2),
                ],
                shade(SHADE_X),
            ),
            fill(
                vec![
                    (lo.0, y, lo.2),
                    (hi.0, y, lo.2),
                    (hi.0, y, hi.2),
                    (lo.0, y, hi.2),
                    (lo.0, y, lo.2),
                ],
                shade(SHADE_Y),
            ),
            fill(
                vec![
                    (lo.0, lo.1, z),
                    (hi.0, lo.1, z),
                    (hi.0, hi.1, z),
                    (lo.0, hi.1, z),
                    (lo.0, lo.1, z),
                ],
                shade(1.0),
            ),
        ]
    }
}

/// The median of `unit`, around the two sides of it seen from `facing`.
fn median(unit: &UnitBox, facing: Facing) -> Vec<Vec<Point3>> {
    let (lo, hi) = (unit.lo, unit.hi);
    let pick = |high: bool, l: f64, h: f64| if high { h } else { l };
    let (x, y, m) = (
        pick(facing.x, lo.0, hi.0),
        pick(facing.y, lo.1, hi.1),
        unit.center.2,
    );
    let (other_x, other_y) = (pick(!facing.x, lo.0, hi.0), pick(!facing.y, lo.1, hi.1));
    vec![vec![(x, other_y, m), (x, y, m), (other_x, y, m)]]
}

/// A box of a [`BoxPlot3D`] in the unit space of a projection.
#[derive(Clone, Debug, PartialEq)]
struct UnitBox {
    lo: Point3,
    hi: Point3,
    /// The middle of the box on x and y, at the median.
    center: Point3,
    /// Where the whiskers end on z.
    whiskers: (f64, f64),
    /// The heights of the outliers drawn.
    outliers: Vec<f64>,
}

impl Artist for BoxPlot3D {
    fn data_limits(&self, scales: [Scale; 3]) -> Option<DataLimits> {
        let boxes = self.boxes(scales);
        let (hw, hd) = (self.width / 2.0, self.depth / 2.0);
        Some(DataLimits {
            x: span(
                &mut boxes.iter().flat_map(|((x, _), _)| [x - hw, x + hw]),
                scales[0],
            )?,
            y: span(
                &mut boxes.iter().flat_map(|((_, y), _)| [y - hd, y + hd]),
                scales[1],
            )?,
            z: Some(span(
                &mut boxes.iter().flat_map(|(_, s)| s.drawn(self.outliers)),
                scales[2],
            )?),
        })
    }

    fn render(&self, ctx: &RenderContext) -> Group {
        let Some(projection) = ctx.projection else {
            return Group::new();
        };
        let boxes = self.units(projection);
        let width = ctx.points_to_pixels(self.linewidth);
        // NOTE: Dots about as large as the markers of outliers in 2D
        let dot = ctx.points_to_pixels(OUTLIER_SIZE * 0.6);
        let group = blocks::edge_group(ctx, Some(self.with_alpha(self.edgecolor)), self.linewidth)
            .set("stroke-linecap", "round");
        let seen = |facing: Facing| self.faces(&boxes, facing, width, dot);
        blocks::render_faces(ctx, projection, &seen, group)
    }

    fn legend_handle(&self, ctx: &RenderContext, center: (f64, f64), length: f64) -> Option<Group> {
        let (x, y) = center;
        let (hw, hh) = (length / 2.0, length * 0.35 / 2.0);
        let d = polyline_d([[
            (x - hw, y - hh),
            (x + hw, y - hh),
            (x + hw, y + hh),
            (x - hw, y + hh),
            (x - hw, y - hh),
        ]]);
        let path = paint(Path::new().set("d", d), "fill", self.with_alpha(self.color));
        Some(
            blocks::edge_group(ctx, Some(self.with_alpha(self.edgecolor)), self.linewidth)
                .add(path),
        )
    }

    fn display_points(&self, ctx: &RenderContext) -> Vec<(f64, f64)> {
        let Some(projection) = ctx.projection else {
            return Vec::new();
        };
        let camera = projection.camera();
        self.units(projection)
            .iter()
            .flat_map(|unit| {
                let (x, y) = (unit.center.0, unit.center.1);
                [
                    (x, y, unit.whiskers.0),
                    (x, y, unit.whiskers.1),
                    unit.center,
                    unit.lo,
                    unit.hi,
                ]
            })
            .map(|p| camera.project(p))
            .collect()
    }

    fn zorder(&self) -> f64 {
        self.zorder
    }

    fn label(&self) -> Option<&str> {
        self.label.as_deref()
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
            limits: [(-0.5, 1.5), (-0.5, 1.5), (-10.0, 30.0)],
            scales: [Scale::Linear; 3],
            view: View {
                rotation,
                ..View::default()
            },
        }
    }

    fn render(boxes: &BoxPlot3D, projection: &Projection3D) -> String {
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
        boxes.render(&ctx).to_string()
    }

    /// Values with quartiles 1.5 and 4.5, whiskers at 1 and 5, and the
    /// outliers -9 and 20.
    fn spread() -> Vec<f64> {
        vec![1.0, 2.0, 3.0, 4.0, 5.0, 20.0, -9.0]
    }

    fn grid() -> BoxPlot3D {
        BoxPlot3D::new(
            vec![0.0, 1.0],
            vec![0.0],
            vec![vec![spread(), vec![f64::NAN]]],
        )
    }

    /// What each face of the one box of `grid` is, in the order drawn from
    /// `facing`.
    fn kinds(facing: Facing) -> Vec<&'static str> {
        let boxes = grid();
        let units = boxes.units(&projection(None));
        boxes
            .faces(&units, facing, 1.0, 4.0)
            .iter()
            .map(|face| match face.paint {
                Paint::Fill => "face",
                Paint::Line { width: 4.0, .. } => "outlier",
                Paint::Line { .. } if face.runs[0].len() == 3 => "median",
                Paint::Line { .. } => "line",
                Paint::Sealed => unreachable!("boxes are not sealed"),
            })
            .collect()
    }

    #[test]
    fn spans_the_whiskers_and_outliers() {
        let mut boxes = grid();
        let limits = boxes.data_limits([Scale::Linear; 3]).unwrap();
        // NOTE: The set with no values has no box
        assert_eq!((limits.x, limits.y), ((-0.25, 0.25), (-0.25, 0.25)));
        assert_eq!(limits.z, Some((-9.0, 20.0)));
        boxes.outliers(false);
        let limits = boxes.data_limits([Scale::Linear; 3]).unwrap();
        assert_eq!(limits.z, Some((1.0, 5.0)));
    }

    #[test]
    fn draws_what_is_below_a_box_first_from_above() {
        let above = Facing {
            x: true,
            y: false,
            z: true,
        };
        // NOTE: The outlier below, the lower cap and whisker, the three
        // faces seen, the median, the upper whisker and cap, and the
        // outlier above
        assert_eq!(
            kinds(above),
            [
                "outlier", "line", "line", "face", "face", "face", "median", "line", "line",
                "outlier"
            ]
        );
        let below = Facing { z: false, ..above };
        assert_eq!(
            kinds(below),
            [
                "outlier", "line", "line", "face", "face", "face", "median", "line", "line",
                "outlier"
            ]
        );
        let boxes = grid();
        let units = boxes.units(&projection(None));
        let heights = |facing: Facing| -> Vec<f64> {
            boxes
                .faces(&units, facing, 1.0, 4.0)
                .iter()
                .filter(|face| matches!(face.paint, Paint::Line { width, .. } if width == 4.0))
                .map(|face| face.runs[0][0].2)
                .collect()
        };
        // NOTE: The outlier at -9 first from above, and last from below
        assert!(heights(above)[0] < heights(above)[1]);
        assert!(heights(below)[0] > heights(below)[1]);
    }

    #[test]
    fn leaves_out_the_lines_without_a_width() {
        let mut boxes = grid();
        boxes.linewidth(0.0);
        let svg = render(&boxes, &projection(None));
        // NOTE: Three faces, and the two outliers
        assert_eq!(svg.matches("<path").count(), 5, "{svg}");
    }

    #[test]
    fn turns_with_a_group_for_each_quarter() {
        let rotation = Rotation {
            period: 4.0,
            frames: 8,
        };
        let svg = render(&grid(), &projection(Some(rotation)));
        assert_eq!(svg.matches(r#"attributeName="visibility""#).count(), 4);
        assert_eq!(svg.matches("<path").count(), 4 * 10);
    }

    #[test]
    #[should_panic(expected = "datasets must have a row for each y")]
    fn checks_the_shape_of_the_datasets() {
        BoxPlot3D::new(vec![0.0], vec![0.0, 1.0], vec![vec![vec![1.0]]]);
    }

    #[test]
    fn spans_the_box_on_a_log_scale() {
        let boxes = BoxPlot3D::new(
            vec![0.0],
            vec![0.0],
            vec![vec![vec![0.0, 1.0, 10.0, 100.0]]],
        );
        let scales = [Scale::Linear, Scale::Linear, Scale::Log];
        // NOTE: The lower whisker, at 0, cannot be shown; the box can
        let limits = boxes.data_limits(scales).unwrap();
        assert_eq!(limits.z, Some((0.75, 100.0)));
    }
}
