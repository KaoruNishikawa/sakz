use std::collections::BTreeMap;

use svg::node::element::Group;

use super::vectors::{
    arrow, arrows_3d, auto_length_scale, field_setters, fills, legend_arrow, ByStep, Coloring,
    FieldColors, Palette,
};
use super::{Artist, RenderContext};
use crate::projection::{Point3, Projection3D};
use crate::style::{ColorMapping, TAB10};
use crate::transform::{DataLimits, Scale};

/// The data of a quiver plot in `D` dimensions: a vector at each point.
#[derive(Clone, Debug)]
struct Arrows<const D: usize> {
    positions: [Vec<f64>; D],
    components: [Vec<f64>; D],
}

impl<const D: usize> Arrows<D> {
    /// # Panics
    ///
    /// Panics unless every position and component, called `names` in
    /// order, has a value for each arrow.
    fn new(positions: [Vec<f64>; D], components: [Vec<f64>; D], names: &[&str]) -> Self {
        let count = positions[0].len();
        for (values, name) in positions.iter().chain(&components).zip(names) {
            assert_eq!(
                values.len(),
                count,
                "{} and {name} must have the same length, got {count} and {}",
                names[0],
                values.len(),
            );
        }
        Self {
            positions,
            components,
        }
    }

    fn len(&self) -> usize {
        self.positions[0].len()
    }

    /// Data units of arrow length per unit of the vectors: `given`, or
    /// enough to make the longest arrow about as long as the arrows are
    /// apart.
    fn scale(&self, given: Option<f64>) -> f64 {
        given.unwrap_or_else(|| {
            auto_length_scale::<D>(
                self.positions.each_ref().map(Vec::as_slice),
                self.components.each_ref().map(Vec::as_slice),
            )
        })
    }

    /// The value each arrow is colored by, as `colors` says: its own, or
    /// its length.
    fn color_values(&self, colors: &FieldColors<Vec<f64>>) -> Vec<f64> {
        match &colors.coloring {
            Coloring::Single(_) => vec![0.0; self.len()],
            Coloring::Values(values) => values.clone(),
            Coloring::Speed => (0..self.len())
                .map(|k| {
                    (0..D)
                        .map(|a| self.components[a][k].powi(2))
                        .sum::<f64>()
                        .sqrt()
                })
                .collect(),
        }
    }

    /// Check that `values` has a value for each arrow.
    ///
    /// # Panics
    ///
    /// Panics unless it does.
    fn check_values(&self, values: &[f64]) {
        assert_eq!(
            values.len(),
            self.len(),
            "values must have a value for each arrow: {}, got {}",
            self.len(),
            values.len()
        );
    }

    /// The arrows with a finite position and vector, each with its index,
    /// tail and tip, in data coordinates, `scale` data units long per unit
    /// of its vector.
    fn ends(&self, scale: f64) -> impl Iterator<Item = (usize, [f64; D], [f64; D])> + '_ {
        (0..self.len()).filter_map(move |k| {
            let tail: [f64; D] = std::array::from_fn(|a| self.positions[a][k]);
            let vector: [f64; D] = std::array::from_fn(|a| self.components[a][k]);
            if tail.iter().chain(&vector).any(|v| !v.is_finite()) {
                return None;
            }
            Some((
                k,
                tail,
                std::array::from_fn(|a| tail[a] + scale * vector[a]),
            ))
        })
    }

    /// [`Arrows::ends`] in 3D, with 2D arrows at `z = 0`.
    fn ends_3d(&self, scale: f64) -> impl Iterator<Item = (usize, Point3, Point3)> + '_ {
        let point = |p: [f64; D]| (p[0], p[1], if D > 2 { p[2] } else { 0.0 });
        self.ends(scale)
            .map(move |(k, tail, tip)| (k, point(tail), point(tip)))
    }

    /// The extent of the tails and tips that can be shown on `scales`.
    fn data_limits(&self, scale: f64, scales: [Scale; 3]) -> Option<DataLimits> {
        let ends = self.ends_3d(scale).flat_map(|(_, tail, tip)| [tail, tip]);
        if D > 2 {
            DataLimits::from_points_3d(ends, scales)
        } else {
            DataLimits::from_points(ends.map(|(x, y, _)| (x, y)), scales)
        }
    }

    /// The arrows drawn as `look` says in the 3D axes of `projection`.
    fn render_3d(
        &self,
        ctx: &RenderContext,
        projection: &Projection3D,
        look: &Look,
        palette: &Palette,
        values: &[f64],
    ) -> Group {
        let arrows = self
            .ends_3d(look.scale)
            .filter_map(|(k, tail, tip)| Some((tail, tip, palette.step(values[k])?)));
        arrows_3d(
            projection,
            arrows,
            palette,
            ctx.points_to_pixels(look.linewidth),
            ctx.points_to_pixels(look.headsize),
        )
    }

    /// Pixel positions of the tails and tips.
    fn display_points(&self, ctx: &RenderContext, scale: f64) -> Vec<(f64, f64)> {
        match ctx.projection {
            Some(projection) => self
                .ends_3d(scale)
                .flat_map(|(_, tail, tip)| [projection.project(tail), projection.project(tip)])
                .flatten()
                .collect(),
            None => self
                .ends(scale)
                .flat_map(|(_, tail, tip)| {
                    [
                        ctx.transform.apply(tail[0], tail[1]),
                        ctx.transform.apply(tip[0], tip[1]),
                    ]
                })
                .flatten()
                .collect(),
        }
    }
}

/// How the arrows are drawn: data units per unit of the vectors, and sizes
/// in points.
#[derive(Clone, Copy, Debug)]
struct Look {
    scale: f64,
    linewidth: f64,
    headsize: f64,
}

/// A quiver plot: an arrow at each point `(x[k], y[k])` along the vector
/// `(u[k], v[k])`.
///
/// Create it with [`Axes::quiver`](crate::Axes::quiver), then chain setters:
///
/// ```
/// let mut fig = sakz::Figure::new();
/// let x = vec![0.0, 1.0, 0.0, 1.0];
/// let y = vec![0.0, 0.0, 1.0, 1.0];
/// let u = vec![1.0, 0.5, 0.0, -0.5];
/// let v = vec![0.0, 0.5, 1.0, 0.5];
/// // NOTE: Colored by how long the vectors are
/// fig.subplots(1, 1)[0].quiver(x, y, u, v).colormap("plasma");
/// ```
///
/// Arrows are drawn in data units, from `(x, y)` to `(x + s * u, y + s * v)`,
/// where the length scale `s` makes the longest arrow about as long as the
/// arrows are apart, unless set. Arrows with a value that is not finite are
/// left out.
#[derive(Clone, Debug)]
pub struct Quiver {
    arrows: Arrows<2>,
    colors: FieldColors<Vec<f64>>,
    length_scale: Option<f64>,
    linewidth: f64,
    headsize: f64,
    label: Option<String>,
    zorder: f64,
}

impl Quiver {
    /// # Panics
    ///
    /// Panics unless `x`, `y`, `u` and `v` have the same length.
    pub fn new(
        x: impl Into<Vec<f64>>,
        y: impl Into<Vec<f64>>,
        u: impl Into<Vec<f64>>,
        v: impl Into<Vec<f64>>,
    ) -> Self {
        Self {
            arrows: Arrows::new(
                [x.into(), y.into()],
                [u.into(), v.into()],
                &["x", "y", "u", "v"],
            ),
            colors: FieldColors::new(TAB10[0]),
            length_scale: None,
            linewidth: 1.2,
            headsize: 6.0,
            label: None,
            zorder: 2.0,
        }
    }

    pub fn len(&self) -> usize {
        self.arrows.len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    field_setters!();

    /// A value for each arrow, colored through the colormap.
    ///
    /// # Panics
    ///
    /// Panics unless there is a value for each arrow.
    pub fn values(&mut self, values: impl Into<Vec<f64>>) -> &mut Self {
        let values = values.into();
        self.arrows.check_values(&values);
        self.colors.coloring = Coloring::Values(values);
        self
    }

    /// Data units of arrow length per unit of the vectors. Default: enough
    /// to make the longest arrow about as long as the arrows are apart.
    pub fn length_scale(&mut self, scale: impl Into<Option<f64>>) -> &mut Self {
        self.length_scale = scale.into();
        self
    }

    fn look(&self) -> Look {
        Look {
            scale: self.arrows.scale(self.length_scale),
            linewidth: self.linewidth,
            headsize: self.headsize,
        }
    }
}

impl Artist for Quiver {
    fn data_limits(&self, scales: [Scale; 3]) -> Option<DataLimits> {
        self.arrows.data_limits(self.look().scale, scales)
    }

    fn render(&self, ctx: &RenderContext) -> Group {
        let look = self.look();
        let values = self.arrows.color_values(&self.colors);
        let palette = self.colors.palette(values.iter().copied());
        if let Some(projection) = ctx.projection {
            return self
                .arrows
                .render_3d(ctx, projection, &look, &palette, &values);
        }
        let width = ctx.points_to_pixels(look.linewidth);
        let head = ctx.points_to_pixels(look.headsize);
        let mut shapes: ByStep<_> = BTreeMap::new();
        for (k, tail, tip) in self.arrows.ends(look.scale) {
            let (Some(tail), Some(tip), Some(step)) = (
                ctx.transform.apply(tail[0], tail[1]),
                ctx.transform.apply(tip[0], tip[1]),
                palette.step(values[k]),
            ) else {
                continue;
            };
            if let Some(outline) = arrow(tail, tip, width, head) {
                shapes.entry(step).or_default().push(outline);
            }
        }
        fills(shapes, &palette)
    }

    fn zorder(&self) -> f64 {
        self.zorder
    }

    fn label(&self) -> Option<&str> {
        self.label.as_deref()
    }

    fn legend_handle(&self, ctx: &RenderContext, center: (f64, f64), length: f64) -> Option<Group> {
        let palette = self.colors.palette(std::iter::empty());
        Some(legend_arrow(
            ctx,
            center,
            length,
            &palette,
            self.linewidth,
            self.headsize,
        ))
    }

    fn display_points(&self, ctx: &RenderContext) -> Vec<(f64, f64)> {
        self.arrows.display_points(ctx, self.look().scale)
    }

    fn color_mapping(&self) -> Option<ColorMapping> {
        self.colors
            .mapping(self.arrows.color_values(&self.colors).into_iter())
    }
}

/// A 3D quiver plot: an arrow at each point `(x[k], y[k], z[k])` along the
/// vector `(u[k], v[k], w[k])`. Axes holding it are drawn in 3D.
///
/// Create it with [`Axes::quiver3d`](crate::Axes::quiver3d), then chain
/// setters:
///
/// ```
/// let mut fig = sakz::Figure::new();
/// let x = vec![0.0, 1.0, 0.0];
/// let y = vec![0.0, 0.0, 1.0];
/// let z = vec![0.0, 0.5, 1.0];
/// let u = vec![1.0, 0.0, 0.0];
/// let v = vec![0.0, 1.0, 0.0];
/// let w = vec![0.0, 0.0, 1.0];
/// fig.subplots(1, 1)[0].quiver3d(x, y, z, u, v, w).color("black");
/// ```
///
/// Arrows are drawn as those of a [`Quiver`] are, with heads of two strokes
/// that spread level, so that they look the same as the axes turn.
#[derive(Clone, Debug)]
pub struct Quiver3D {
    arrows: Arrows<3>,
    colors: FieldColors<Vec<f64>>,
    length_scale: Option<f64>,
    linewidth: f64,
    headsize: f64,
    label: Option<String>,
    zorder: f64,
}

impl Quiver3D {
    /// # Panics
    ///
    /// Panics unless `x`, `y`, `z`, `u`, `v` and `w` have the same length.
    pub fn new(
        x: impl Into<Vec<f64>>,
        y: impl Into<Vec<f64>>,
        z: impl Into<Vec<f64>>,
        u: impl Into<Vec<f64>>,
        v: impl Into<Vec<f64>>,
        w: impl Into<Vec<f64>>,
    ) -> Self {
        Self {
            arrows: Arrows::new(
                [x.into(), y.into(), z.into()],
                [u.into(), v.into(), w.into()],
                &["x", "y", "z", "u", "v", "w"],
            ),
            colors: FieldColors::new(TAB10[0]),
            length_scale: None,
            linewidth: 1.2,
            headsize: 6.0,
            label: None,
            zorder: 2.0,
        }
    }

    pub fn len(&self) -> usize {
        self.arrows.len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    field_setters!();

    /// A value for each arrow, colored through the colormap.
    ///
    /// # Panics
    ///
    /// Panics unless there is a value for each arrow.
    pub fn values(&mut self, values: impl Into<Vec<f64>>) -> &mut Self {
        let values = values.into();
        self.arrows.check_values(&values);
        self.colors.coloring = Coloring::Values(values);
        self
    }

    /// Data units of arrow length per unit of the vectors. Default: enough
    /// to make the longest arrow about as long as the arrows are apart.
    pub fn length_scale(&mut self, scale: impl Into<Option<f64>>) -> &mut Self {
        self.length_scale = scale.into();
        self
    }

    fn look(&self) -> Look {
        Look {
            scale: self.arrows.scale(self.length_scale),
            linewidth: self.linewidth,
            headsize: self.headsize,
        }
    }
}

impl Artist for Quiver3D {
    fn data_limits(&self, scales: [Scale; 3]) -> Option<DataLimits> {
        self.arrows.data_limits(self.look().scale, scales)
    }

    fn render(&self, ctx: &RenderContext) -> Group {
        let Some(projection) = ctx.projection else {
            return Group::new();
        };
        let values = self.arrows.color_values(&self.colors);
        let palette = self.colors.palette(values.iter().copied());
        self.arrows
            .render_3d(ctx, projection, &self.look(), &palette, &values)
    }

    fn zorder(&self) -> f64 {
        self.zorder
    }

    fn label(&self) -> Option<&str> {
        self.label.as_deref()
    }

    fn legend_handle(&self, ctx: &RenderContext, center: (f64, f64), length: f64) -> Option<Group> {
        let palette = self.colors.palette(std::iter::empty());
        Some(legend_arrow(
            ctx,
            center,
            length,
            &palette,
            self.linewidth,
            self.headsize,
        ))
    }

    fn display_points(&self, ctx: &RenderContext) -> Vec<(f64, f64)> {
        self.arrows.display_points(ctx, self.look().scale)
    }

    fn color_mapping(&self) -> Option<ColorMapping> {
        self.colors
            .mapping(self.arrows.color_values(&self.colors).into_iter())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Figure;

    #[test]
    fn reaches_to_the_tips_of_the_arrows() {
        let mut quiver = Quiver::new(
            vec![0.0, 1.0],
            vec![0.0, 0.0],
            vec![1.0, 0.0],
            vec![0.0, -2.0],
        );
        quiver.length_scale(0.5);
        let limits = quiver.data_limits([Scale::Linear; 3]).unwrap();
        assert_eq!(limits.x, (0.0, 1.0));
        assert_eq!(limits.y, (-1.0, 0.0));
        assert_eq!(limits.z, None);
    }

    #[test]
    fn leaves_out_arrows_that_are_not_finite() {
        let quiver = Quiver::new(
            vec![0.0, f64::NAN],
            vec![0.0, 0.0],
            vec![1.0, 1.0],
            vec![0.0, 0.0],
        );
        assert_eq!(quiver.arrows.ends(1.0).count(), 1);
    }

    #[test]
    #[should_panic(expected = "x and v must have the same length, got 2 and 1")]
    fn needs_a_vector_for_each_point() {
        Quiver::new(vec![0.0, 1.0], vec![0.0, 1.0], vec![1.0, 1.0], vec![0.0]);
    }

    #[test]
    #[should_panic(expected = "values must have a value for each arrow: 1, got 2")]
    fn needs_a_value_for_each_arrow() {
        Quiver::new(vec![0.0], vec![0.0], vec![1.0], vec![0.0]).values(vec![1.0, 2.0]);
    }

    #[test]
    fn colors_arrows_by_length() {
        let mut fig = Figure::new();
        let ax = &mut fig.subplots(1, 1)[0];
        ax.quiver(
            vec![0.0, 1.0],
            vec![0.0, 0.0],
            vec![1.0, 3.0],
            vec![0.0, 0.0],
        )
        .colormap("viridis");
        let mapping = ax.artists().next().unwrap().color_mapping().unwrap();
        assert_eq!(mapping.range, (1.0, 3.0));
        // NOTE: An arrow at each end of the colormap, a path for each color
        let svg = fig.to_svg();
        assert!(svg.contains(r##"fill="#440154""##) && svg.contains(r##"fill="#fde725""##));
    }

    #[test]
    fn lays_2d_arrows_flat_in_3d_axes() {
        let mut fig = Figure::new();
        let ax = &mut fig.subplots(1, 1)[0];
        ax.set_rotation(None);
        ax.line3d(vec![0.0, 1.0], vec![0.0, 1.0], vec![0.0, 1.0]);
        ax.quiver(vec![0.5], vec![0.5], vec![1.0], vec![0.0]);
        let svg = fig.to_svg();
        assert!(svg.contains(r##"stroke="#ff7f0e""##), "{svg}");
    }

    #[test]
    fn turns_arrows_in_3d() {
        let mut fig = Figure::new();
        let ax = &mut fig.subplots(1, 1)[0];
        ax.quiver3d(
            vec![0.0],
            vec![0.0],
            vec![0.0],
            vec![1.0],
            vec![0.0],
            vec![1.0],
        )
        .color("#123456");
        let svg = fig.to_svg();
        // NOTE: The shaft and head lie on one plane, drawn as one path
        let arrows = svg
            .split(r##"stroke="#123456""##)
            .nth(1)
            .expect("a group of arrows");
        let arrows = &arrows[..arrows.find("</g>").unwrap()];
        assert_eq!(arrows.matches("<path").count(), 1, "{arrows}");
    }
}
