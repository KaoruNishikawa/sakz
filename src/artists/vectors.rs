//! What plots of vector fields share: how their arrows and lines are
//! colored, and how they are drawn, in 2D and in 3D.

use std::collections::BTreeMap;

use svg::node::element::{Group, Path};
use svg::node::Blob;

use super::{paint, px, write_compact_d, Precision, RenderContext, Run};
use crate::projection::{Point3, Projection3D};
use crate::spin::{self, Cut};
use crate::style::{Color, ColorMapping, Colormap};
use crate::transform::Scale;

/// How many colors of a colormap arrows and lines are drawn in. Those of
/// the same color are drawn as one path, which keeps output small.
const COLOR_STEPS: usize = 64;

/// The width of an arrowhead, as a share of its length.
const HEAD_WIDTH: f64 = 0.6;

/// How the arrows or lines of a plot of a vector field are colored.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Coloring<V> {
    /// All in one color.
    Single(Color),
    /// By how long the vectors are, through the colormap.
    Speed,
    /// By values given with the vectors, through the colormap.
    Values(V),
}

/// The colors of a plot of a vector field, where `V` holds the values it
/// can be colored by.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct FieldColors<V> {
    pub coloring: Coloring<V>,
    pub colormap: Colormap,
    pub scale: Scale,
    pub range: (Option<f64>, Option<f64>),
    pub alpha: Option<f64>,
}

impl<V> FieldColors<V> {
    pub(crate) fn new(color: Color) -> Self {
        Self {
            coloring: Coloring::Single(color),
            colormap: Colormap::default(),
            scale: Scale::Linear,
            range: (None, None),
            alpha: None,
        }
    }

    /// Color through `colormap`: by the values if given, or else by speed.
    pub(crate) fn set_colormap(&mut self, colormap: Colormap) {
        self.colormap = colormap;
        if let Coloring::Single(_) = self.coloring {
            self.coloring = Coloring::Speed;
        }
    }

    /// How `values`, those the vectors are colored by, map to colors, or
    /// `None` in one color.
    pub(crate) fn mapping(&self, values: impl Iterator<Item = f64>) -> Option<ColorMapping> {
        match self.coloring {
            Coloring::Single(_) => None,
            Coloring::Speed | Coloring::Values(_) => Some(ColorMapping::new(
                self.colormap.clone(),
                self.scale,
                values,
                self.range,
            )),
        }
    }

    /// The colors to draw in, with the mapping of `values` as [`mapping`](Self::mapping).
    pub(crate) fn palette(&self, values: impl Iterator<Item = f64>) -> Palette {
        let single = match self.coloring {
            Coloring::Single(color) => color,
            Coloring::Speed | Coloring::Values(_) => self.colormap.at(0.5),
        };
        Palette {
            mapping: self.mapping(values),
            single,
            alpha: self.alpha,
        }
    }
}

/// The colors arrows and lines are drawn in: one, or the steps of a
/// colormap.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Palette {
    mapping: Option<ColorMapping>,
    single: Color,
    alpha: Option<f64>,
}

impl Palette {
    /// The step of the colormap `value` is drawn in, `0` in one color, or
    /// `None` if it has no color, such as NaN.
    pub(crate) fn step(&self, value: f64) -> Option<usize> {
        match &self.mapping {
            None => Some(0),
            Some(mapping) => {
                let t = mapping.position(value)?.clamp(0.0, 1.0);
                Some((t * (COLOR_STEPS - 1) as f64).round() as usize)
            }
        }
    }

    /// The color of `step`.
    pub(crate) fn color(&self, step: usize) -> Color {
        let color = match &self.mapping {
            None => self.single,
            Some(mapping) => mapping.colormap.at(step as f64 / (COLOR_STEPS - 1) as f64),
        };
        self.alpha.map_or(color, |a| color.with_alpha(a))
    }

    /// The step a legend shows: the one color, or the middle of the
    /// colormap.
    pub(crate) fn legend_step(&self) -> usize {
        COLOR_STEPS / 2
    }
}

/// The setters plots of vector fields share, for a struct with the fields
/// `colors`, a [`FieldColors`], and `linewidth`, `headsize`, `label` and
/// `zorder`.
macro_rules! field_setters {
    () => {
        /// Draw everything in `color`.
        pub fn color(&mut self, color: impl Into<$crate::Color>) -> &mut Self {
            self.colors.coloring = $crate::artists::vectors::Coloring::Single(color.into());
            self
        }

        /// Color through `colormap`, a [`Colormap`](crate::Colormap) or the
        /// name of a built-in one: by the values if given, or else by how
        /// long the vectors are. Default `"viridis"`, used once values are
        /// given.
        pub fn colormap(&mut self, colormap: impl Into<$crate::Colormap>) -> &mut Self {
            self.colors.set_colormap(colormap.into());
            self
        }

        /// How values are spread over the colormap. Default linear; on a
        /// log scale, values that are not above 0 have no color, and what
        /// they would color is not drawn.
        pub fn color_scale(&mut self, scale: $crate::Scale) -> &mut Self {
            self.colors.scale = scale;
            self
        }

        /// The values mapped to the two ends of the colormap; `None` for an
        /// end keeps it at the lowest or highest value.
        pub fn color_range(
            &mut self,
            min: impl Into<Option<f64>>,
            max: impl Into<Option<f64>>,
        ) -> &mut Self {
            self.colors.range = (min.into(), max.into());
            self
        }

        /// Line width in points: the width of the shafts of arrows, or of
        /// lines.
        pub fn linewidth(&mut self, width: f64) -> &mut Self {
            self.linewidth = width.max(0.0);
            self
        }

        /// How long arrowheads are, in points.
        pub fn headsize(&mut self, size: f64) -> &mut Self {
            self.headsize = size.max(0.0);
            self
        }

        /// Opacity, replacing the alpha of the colors.
        pub fn alpha(&mut self, alpha: f64) -> &mut Self {
            self.colors.alpha = Some(alpha.clamp(0.0, 1.0));
            self
        }

        /// Label shown in the legend.
        pub fn label(&mut self, label: impl Into<String>) -> &mut Self {
            self.label = Some(label.into());
            self
        }

        /// Drawing order; artists with a lower zorder are drawn first.
        /// Default `2`, as for lines.
        pub fn zorder(&mut self, zorder: f64) -> &mut Self {
            self.zorder = zorder;
            self
        }
    };
}
pub(crate) use field_setters;

/// Shapes to draw, by the step of the palette they are drawn in.
pub(crate) type ByStep<T> = BTreeMap<usize, Vec<T>>;

/// Data units of arrow length per unit of the vectors, such that the
/// longest arrow is about as long as the arrows are apart. The vectors have
/// `components` along each axis, at `positions`; those that are not finite
/// are left out.
///
/// How far apart the arrows are along each axis is guessed from how many
/// different positions they have on it: on a grid, as many as its columns,
/// and scattered, about the `D`th root of their number.
pub(crate) fn auto_length_scale<const D: usize>(
    positions: [&[f64]; D],
    components: [&[f64]; D],
) -> f64 {
    let count = positions[0].len();
    let usable: Vec<usize> = (0..count)
        .filter(|&k| (0..D).all(|a| positions[a][k].is_finite() && components[a][k].is_finite()))
        .collect();
    if usable.is_empty() {
        return 1.0;
    }
    let mut distinct = [0.0; D];
    let mut span = [0.0; D];
    for a in 0..D {
        let mut values: Vec<f64> = usable.iter().map(|&k| positions[a][k]).collect();
        values.sort_by(f64::total_cmp);
        values.dedup();
        distinct[a] = values.len() as f64;
        span[a] = values[values.len() - 1] - values[0];
    }
    let product: f64 = distinct.iter().product();
    let exponent = if product > 1.0 {
        (usable.len() as f64).ln() / product.ln()
    } else {
        1.0
    };
    let mut spacing = [0.0; D];
    for a in 0..D {
        let cells = distinct[a].powf(exponent);
        spacing[a] = span[a] / (cells - 1.0).max(1.0);
    }
    // NOTE: Along an axis all arrows share, they are as far apart as along
    // the others
    let spread: Vec<f64> = spacing.iter().copied().filter(|s| *s > 0.0).collect();
    let fallback = if spread.is_empty() {
        1.0
    } else {
        spread.iter().sum::<f64>() / spread.len() as f64
    };
    for s in &mut spacing {
        if *s <= 0.0 {
            *s = fallback;
        }
    }
    let longest = usable
        .iter()
        .map(|&k| {
            (0..D)
                .map(|a| (components[a][k] / spacing[a]).powi(2))
                .sum::<f64>()
                .sqrt()
        })
        .fold(0.0, f64::max);
    if longest > 0.0 {
        0.9 / longest
    } else {
        1.0
    }
}

/// The outline of an arrow from `tail` to `tip`, in pixels, with a shaft
/// `width` wide and a head `head` long. An arrow shorter than its head is
/// drawn as a smaller arrow of the same shape. `None` if it has no length.
pub(crate) fn arrow(
    tail: (f64, f64),
    tip: (f64, f64),
    width: f64,
    head: f64,
) -> Option<Run<(f64, f64)>> {
    let (dx, dy) = (tip.0 - tail.0, tip.1 - tail.1);
    let length = dx.hypot(dy);
    if length <= 0.0 || !length.is_finite() {
        return None;
    }
    let shrink = if head > length { length / head } else { 1.0 };
    let (width, head) = (width * shrink, head * shrink);
    let (along, side) = ((dx / length, dy / length), (-dy / length, dx / length));
    let at = |back: f64, out: f64| {
        (
            tip.0 - along.0 * back + side.0 * out,
            tip.1 - along.1 * back + side.1 * out,
        )
    };
    let (shaft, spread) = (width / 2.0, head * HEAD_WIDTH / 2.0);
    Some(Run {
        points: vec![
            at(length, shaft),
            at(head, shaft),
            at(head, spread.max(shaft)),
            tip,
            at(head, -spread.max(shaft)),
            at(head, -shaft),
            at(length, -shaft),
        ],
        closed: true,
    })
}

/// The outline of an arrowhead `head` long pointing along `direction`, in
/// pixels, with its middle at `at`. `None` if the direction has no length.
pub(crate) fn arrowhead(
    at: (f64, f64),
    direction: (f64, f64),
    head: f64,
) -> Option<Run<(f64, f64)>> {
    let length = direction.0.hypot(direction.1);
    if length <= 0.0 || !length.is_finite() {
        return None;
    }
    let along = (direction.0 / length, direction.1 / length);
    let tip = (at.0 + along.0 * head / 2.0, at.1 + along.1 * head / 2.0);
    arrow(
        (tip.0 - along.0 * head, tip.1 - along.1 * head),
        tip,
        0.0,
        head,
    )
    .map(|mut run| {
        // NOTE: With no shaft, the head is a triangle
        run.points = vec![run.points[2], run.points[3], run.points[4]];
        run
    })
}

/// The two strokes of an arrowhead in the unit box, as one run through its
/// tip at `tip`, pointing along `direction` and `length` long. The strokes
/// spread sideways in a level plane, which looks the same from every
/// azimuth, or along x for an arrow straight up or down.
pub(crate) fn head_3d(tip: Point3, direction: Point3, length: f64) -> Option<Run<Point3>> {
    let norm = (direction.0.powi(2) + direction.1.powi(2) + direction.2.powi(2)).sqrt();
    if norm <= 0.0 || !norm.is_finite() || length <= 0.0 {
        return None;
    }
    let along = (direction.0 / norm, direction.1 / norm, direction.2 / norm);
    let level = along.0.hypot(along.1);
    let side = if level > 1e-6 {
        (along.1 / level, -along.0 / level, 0.0)
    } else {
        (1.0, 0.0, 0.0)
    };
    let spread = length * HEAD_WIDTH / 2.0;
    let corner = |out: f64| {
        (
            tip.0 - along.0 * length + side.0 * out,
            tip.1 - along.1 * length + side.1 * out,
            tip.2 - along.2 * length + side.2 * out,
        )
    };
    Some(Run {
        points: vec![corner(spread), tip, corner(-spread)],
        closed: false,
    })
}

/// Filled shapes, in pixels, a path for each color.
pub(crate) fn fills(shapes: ByStep<Run<(f64, f64)>>, palette: &Palette) -> Group {
    shapes
        .into_iter()
        .fold(Group::new(), |group, (step, runs)| {
            let mut d = String::new();
            write_compact_d(
                &mut d,
                runs.iter()
                    .map(|run| (run.closed, run.points.iter().copied())),
                Precision::Hundredths,
            );
            group.add(paint(Path::new().set("d", d), "fill", palette.color(step)))
        })
}

/// The group strokes `width` pixels wide are drawn in, joined round, as
/// lines of one color are drawn in pieces that meet at their ends.
fn stroke_group(width: f64) -> Group {
    Group::new()
        .set("fill", "none")
        .set("stroke-width", px(width))
        .set("stroke-linecap", "round")
        .set("stroke-linejoin", "round")
}

/// Lines `width` pixels wide, in pixels, a path for each color.
pub(crate) fn strokes(lines: ByStep<Run<(f64, f64)>>, palette: &Palette, width: f64) -> Group {
    lines
        .into_iter()
        .fold(stroke_group(width), |group, (step, runs)| {
            let mut d = String::new();
            write_compact_d(
                &mut d,
                runs.iter()
                    .map(|run| (run.closed, run.points.iter().copied())),
                Precision::Hundredths,
            );
            group.add(paint(
                Path::new().set("d", d),
                "stroke",
                palette.color(step),
            ))
        })
}

/// Lines `width` pixels wide in the unit box, seen through `projection`.
/// Each shape is a set of runs: as the axes turn, those of a shape are
/// drawn together where they lie flat, and in pieces where they do not.
pub(crate) fn strokes_3d(
    projection: &Projection3D,
    shapes: ByStep<Vec<Run<Point3>>>,
    palette: &Palette,
    width: f64,
) -> Group {
    let Some(spin) = projection.spin() else {
        let camera = projection.camera();
        let lines = shapes
            .into_iter()
            .map(|(step, shapes)| {
                let runs = shapes
                    .into_iter()
                    .flatten()
                    .map(|run| Run {
                        points: run.points.iter().map(|p| camera.project(*p)).collect(),
                        closed: run.closed,
                    })
                    .collect();
                (step, runs)
            })
            .collect();
        return strokes(lines, palette, width);
    };
    let mut group = Group::new();
    for (step, shapes) in shapes {
        let mut out = String::new();
        for shape in &shapes {
            for (plane, runs) in spin.pieces(shape, Cut::Lines) {
                out.push_str("<path");
                spin.write_shape(&mut out, &plane, &runs, "", None);
                out.push_str("/>");
            }
        }
        let color = paint(stroke_group(width), "stroke", palette.color(step));
        group = group.add(spin::restyle(color).add(Blob::new(out)));
    }
    group
}

/// Arrows from each tail to its tip, in data coordinates, through
/// `projection`, each drawn in the step of the palette given with it: a
/// shaft `width` pixels wide with a head of two strokes `head` pixels long,
/// at most half the arrow.
pub(crate) fn arrows_3d(
    projection: &Projection3D,
    arrows: impl Iterator<Item = (Point3, Point3, usize)>,
    palette: &Palette,
    width: f64,
    head: f64,
) -> Group {
    let head = head / projection.camera().zoom();
    let mut shapes: ByStep<Vec<Run<Point3>>> = BTreeMap::new();
    for (tail, tip, step) in arrows {
        let (Some(tail), Some(tip)) = (projection.unit_point(tail), projection.unit_point(tip))
        else {
            continue;
        };
        let direction = (tip.0 - tail.0, tip.1 - tail.1, tip.2 - tail.2);
        let length = (direction.0.powi(2) + direction.1.powi(2) + direction.2.powi(2)).sqrt();
        let Some(strokes) = head_3d(tip, direction, head.min(length / 2.0)) else {
            continue;
        };
        let shaft = Run {
            points: vec![tail, tip],
            closed: false,
        };
        shapes.entry(step).or_default().push(vec![shaft, strokes]);
    }
    strokes_3d(projection, shapes, palette, width)
}

/// The sample of an arrow for a legend, centered at `center` and `length`
/// wide, pointing right, with a shaft `width` points wide and a head `head`
/// points long.
pub(crate) fn legend_arrow(
    ctx: &RenderContext,
    center: (f64, f64),
    length: f64,
    palette: &Palette,
    width: f64,
    head: f64,
) -> Group {
    let (x, y) = center;
    let outline = arrow(
        (x - length / 2.0, y),
        (x + length / 2.0, y),
        ctx.points_to_pixels(width),
        ctx.points_to_pixels(head),
    );
    fills(
        BTreeMap::from([(palette.legend_step(), outline.into_iter().collect())]),
        palette,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spaces_arrows_on_a_grid_by_its_columns() {
        // NOTE: A grid of 3 columns 1 apart and 2 rows 10 apart
        let x = [0.0, 1.0, 2.0, 0.0, 1.0, 2.0];
        let y = [0.0, 0.0, 0.0, 10.0, 10.0, 10.0];
        let u = [1.0, 0.0, 0.0, 0.0, 0.0, 0.0];
        let v = [0.0, 0.0, 0.0, 0.0, 0.0, 2.0];
        let scale = auto_length_scale([&x, &y], [&u, &v]);
        // NOTE: The longest arrow, measured in spacings, is u = 1 along x
        assert!((scale - 0.9).abs() < 1e-12, "{scale}");
    }

    #[test]
    fn spaces_scattered_arrows_by_their_number() {
        let x = [0.0, 1.0, 2.0, 3.0];
        let y = [0.0, 3.0, 1.0, 2.0];
        let u = [1.0, 0.0, 0.0, 0.0];
        let v = [0.0; 4];
        // NOTE: 4 points scattered over 3 by 3 are about 3 apart
        let scale = auto_length_scale([&x, &y], [&u, &v]);
        assert!((scale - 2.7).abs() < 1e-9, "{scale}");
    }

    #[test]
    fn shrinks_arrows_shorter_than_their_head() {
        let long = arrow((0.0, 0.0), (10.0, 0.0), 1.0, 4.0).unwrap();
        assert_eq!(long.points[3], (10.0, 0.0));
        assert_eq!(long.points[0], (0.0, 0.5));
        assert_eq!(long.points[2], (6.0, 1.2));
        let short = arrow((0.0, 0.0), (2.0, 0.0), 1.0, 4.0).unwrap();
        assert_eq!(short.points[0], (0.0, 0.25));
        assert_eq!(short.points[2], (0.0, 0.6));
        assert!(arrow((1.0, 1.0), (1.0, 1.0), 1.0, 4.0).is_none());
    }

    #[test]
    fn spreads_heads_in_3d_level() {
        let head = head_3d((0.0, 0.0, 0.0), (1.0, 0.0, 1.0), 0.2).unwrap();
        let [left, tip, right] = head.points[..] else {
            panic!("a head has 3 points");
        };
        assert_eq!(tip, (0.0, 0.0, 0.0));
        // NOTE: The corners are level with each other, either side of the shaft
        assert!((left.2 - right.2).abs() < 1e-12);
        assert!((left.0 - right.0).abs() < 1e-12);
        assert!(left.1 != 0.0 && (left.1 + right.1).abs() < 1e-12);
        let up = head_3d((0.0, 0.0, 0.0), (0.0, 0.0, 1.0), 0.2).unwrap();
        assert!(up.points[0].0 > 0.0 && up.points[2].0 < 0.0);
    }

    #[test]
    fn draws_colormaps_in_steps() {
        let mut colors: FieldColors<Vec<f64>> = FieldColors::new(Color::BLACK);
        let palette = colors.palette([0.0, 1.0].into_iter());
        assert_eq!(palette.step(0.7), Some(0));
        colors.set_colormap(Colormap::default());
        assert_eq!(colors.coloring, Coloring::Speed);
        let palette = colors.palette([0.0, 1.0].into_iter());
        assert_eq!(palette.step(0.0), Some(0));
        assert_eq!(palette.step(1.0), Some(COLOR_STEPS - 1));
        assert_eq!(palette.step(f64::NAN), None);
    }
}
