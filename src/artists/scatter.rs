use std::fmt::Write;
use std::sync::Arc;

use svg::node::element::{Group, Path};
use svg::node::Blob;

use super::points::{Placed, Points};
use super::{paint, px, write_paint, Artist, RenderContext, Target};
use crate::projection::{Orbit, Turn};
use crate::raster::{self, Layer, Stamp};
use crate::spin::Spin;
use crate::style::{Color, ColorMapping, Colormap, Marker, TAB10};
use crate::transform::{DataLimits, Rectangle, Scale};

/// Scatter plots with at least this many points are drawn straight into
/// pixels for raster output. Fewer are cheaper to draw as SVG than to blend
/// into a layer covering the axes and embed it as an image.
const PIXEL_MIN_POINTS: usize = 500;

/// How the inside of markers is colored, like matplotlib's `c`.
#[derive(Clone, Debug, PartialEq)]
pub enum FaceColor {
    /// The same color for every point.
    Single(Color),
    /// A color for each point.
    PerPoint(Vec<Color>),
    /// A value for each point, mapped to a color through the colormap.
    Values(Vec<f64>),
}

/// How the outline of markers is colored, like matplotlib's `edgecolors`.
#[derive(Clone, Debug, PartialEq)]
pub enum EdgeColor {
    /// The same as the face color.
    Face,
    /// No outline.
    None,
    Single(Color),
    PerPoint(Vec<Color>),
}

/// Parses `"face"`, `"none"` or a color.
///
/// # Panics
///
/// Panics if the string is none of those; see [`Color::parse`].
impl From<&str> for EdgeColor {
    fn from(spec: &str) -> Self {
        match spec {
            "face" => EdgeColor::Face,
            "none" => EdgeColor::None,
            _ => EdgeColor::Single(Color::from(spec)),
        }
    }
}

impl From<Color> for EdgeColor {
    fn from(color: Color) -> Self {
        EdgeColor::Single(color)
    }
}

/// A scatter plot: a marker at each `(x, y)`, or `(x, y, z)` in 3D, whose
/// size and color can vary from point to point.
///
/// Create it with [`Axes::scatter`](crate::Axes::scatter), then chain setters
/// named after matplotlib's arguments:
///
/// ```
/// let mut fig = sakz::Figure::new();
/// fig.subplots(1, 1)[0]
///     .scatter(vec![1.0, 2.0, 3.0], vec![3.0, 4.0, 2.0])
///     .values(vec![0.1, 0.5, 0.9])
///     .colormap("plasma")
///     .marker("^")
///     .sizes(vec![20.0, 40.0, 80.0]);
/// ```
///
/// Setters that take a value for each point panic if it does not have one
/// value, or one for each point.
#[derive(Clone, Debug)]
pub struct Scatter {
    /// Shared with the line a scatter plot draws the markers of.
    points: Arc<Points>,
    sizes: Vec<f64>,
    marker: Marker,
    face: FaceColor,
    colormap: Colormap,
    color_scale: Scale,
    color_range: (Option<f64>, Option<f64>),
    alpha: Option<f64>,
    edge: EdgeColor,
    linewidth: f64,
    label: Option<String>,
    zorder: f64,
    rasterize: bool,
}

impl Scatter {
    /// # Panics
    ///
    /// Panics if `x` and `y` have different lengths.
    pub fn new(x: impl Into<Vec<f64>>, y: impl Into<Vec<f64>>) -> Self {
        Self::from_points(Arc::new(Points::new(x.into(), y.into())))
    }

    /// A 3D scatter plot. Axes holding it are drawn in 3D.
    ///
    /// # Panics
    ///
    /// Panics if `x`, `y` and `z` have different lengths.
    pub fn new_3d(x: impl Into<Vec<f64>>, y: impl Into<Vec<f64>>, z: impl Into<Vec<f64>>) -> Self {
        Self::from_points(Arc::new(Points::new_3d(x.into(), y.into(), z.into())))
    }

    /// A scatter plot of `points`, in the default style.
    pub(crate) fn from_points(points: Arc<Points>) -> Self {
        Self {
            points,
            sizes: vec![36.0],
            marker: Marker::Circle,
            face: FaceColor::Single(TAB10[0]),
            colormap: Colormap::default(),
            color_scale: Scale::Linear,
            color_range: (None, None),
            alpha: None,
            edge: EdgeColor::Face,
            linewidth: 1.5,
            label: None,
            zorder: 1.0,
            rasterize: false,
        }
    }

    pub fn len(&self) -> usize {
        self.points.len()
    }

    pub fn is_empty(&self) -> bool {
        self.points.is_empty()
    }

    /// Marker area in points squared, like matplotlib's `s`. Default `36`.
    pub fn size(&mut self, size: f64) -> &mut Self {
        self.sizes = vec![size];
        self
    }

    /// Marker area in points squared, for each point.
    pub fn sizes(&mut self, sizes: impl Into<Vec<f64>>) -> &mut Self {
        self.sizes = self.checked("sizes", sizes.into());
        self
    }

    /// Marker shape, as a [`Marker`] or a matplotlib code such as `"s"`.
    pub fn marker(&mut self, marker: impl Into<Marker>) -> &mut Self {
        self.marker = marker.into();
        self
    }

    /// One color for every point.
    pub fn color(&mut self, color: impl Into<Color>) -> &mut Self {
        self.face = FaceColor::Single(color.into());
        self
    }

    /// A color for each point.
    pub fn colors<C: Into<Color>>(&mut self, colors: impl IntoIterator<Item = C>) -> &mut Self {
        let colors = colors.into_iter().map(Into::into).collect();
        self.face = FaceColor::PerPoint(self.checked("colors", colors));
        self
    }

    /// A value for each point, colored through the colormap. Points whose
    /// value is NaN, or not positive on a log color scale, are not drawn.
    pub fn values(&mut self, values: impl Into<Vec<f64>>) -> &mut Self {
        self.face = FaceColor::Values(self.checked("values", values.into()));
        self
    }

    /// Colormap for [`Scatter::values`], as a [`Colormap`] or a name such as
    /// `"viridis"`.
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

    /// Opacity of faces and edges, replacing the alpha of their colors.
    pub fn alpha(&mut self, alpha: f64) -> &mut Self {
        self.alpha = Some(alpha.clamp(0.0, 1.0));
        self
    }

    /// Outline color: `"face"` (default), `"none"`, or a color.
    pub fn edgecolor(&mut self, edge: impl Into<EdgeColor>) -> &mut Self {
        self.edge = edge.into();
        self
    }

    /// An outline color for each point.
    pub fn edgecolors<C: Into<Color>>(&mut self, colors: impl IntoIterator<Item = C>) -> &mut Self {
        let colors = colors.into_iter().map(Into::into).collect();
        self.edge = EdgeColor::PerPoint(self.checked("edgecolors", colors));
        self
    }

    /// Outline width in points. Default `1.5`.
    pub fn linewidth(&mut self, width: f64) -> &mut Self {
        self.linewidth = width.max(0.0);
        self
    }

    /// Label shown in the legend.
    pub fn label(&mut self, label: impl Into<String>) -> &mut Self {
        self.label = Some(label.into());
        self
    }

    /// Drawing order; artists with a lower zorder are drawn first. Default `1`.
    pub fn zorder(&mut self, zorder: f64) -> &mut Self {
        self.zorder = zorder;
        self
    }

    /// Draw the markers as an image in SVG and PDF output too, as they are
    /// in raster output when there are many. The file is then much smaller
    /// and faster to make and to show, but the markers are pixels, at the
    /// figure's dpi, and do not turn with 3D axes. Default `false`.
    pub fn rasterize(&mut self, rasterize: bool) -> &mut Self {
        self.rasterize = rasterize;
        self
    }

    fn checked<T>(&self, name: &str, values: Vec<T>) -> Vec<T> {
        assert!(
            values.len() == 1 || values.len() == self.len(),
            "{name} must have 1 or {} elements, got {}",
            self.len(),
            values.len()
        );
        values
    }

    /// The points that can be shown. In 3D, they are drawn from the back,
    /// so that nearer points cover farther ones in the first frame.
    fn placed(&self, ctx: &RenderContext) -> Vec<Placed> {
        let mut placed = self.points.place(ctx);
        if let Some(projection) = ctx.projection {
            let camera = projection.camera();
            let depth = |p: &Placed| p.unit.map_or(f64::NEG_INFINITY, |u| camera.depth(u));
            placed.sort_by(|a, b| depth(a).total_cmp(&depth(b)));
        }
        placed
    }

    fn mapping(&self) -> Option<ColorMapping> {
        let FaceColor::Values(values) = &self.face else {
            return None;
        };
        Some(ColorMapping::new(
            self.colormap.clone(),
            self.color_scale,
            values.iter().copied(),
            self.color_range,
        ))
    }

    /// Face and edge color of the `i`-th point, or `None` if it has no color.
    fn colors_of(
        &self,
        i: usize,
        mapping: Option<&ColorMapping>,
    ) -> Option<(Color, Option<Color>)> {
        let pick = |colors: &[Color]| colors[if colors.len() == 1 { 0 } else { i }];
        let mut face = match &self.face {
            FaceColor::Single(color) => *color,
            FaceColor::PerPoint(colors) => pick(colors),
            FaceColor::Values(values) => {
                let value = values[if values.len() == 1 { 0 } else { i }];
                mapping?.color(value)?
            }
        };
        let mut edge = match &self.edge {
            EdgeColor::Face => Some(face),
            EdgeColor::None => None,
            EdgeColor::Single(color) => Some(*color),
            EdgeColor::PerPoint(colors) => Some(pick(colors)),
        };
        if let Some(alpha) = self.alpha {
            face = face.with_alpha(alpha);
            edge = edge.map(|e| e.with_alpha(alpha));
        }
        Some((face, edge))
    }

    fn size_of(&self, i: usize) -> f64 {
        self.sizes[if self.sizes.len() == 1 { 0 } else { i }]
    }

    /// Draw the `i`-th marker centered at `center`, in pixels. `shared_d` is
    /// the marker outline when every point has the same size.
    fn marker_element(
        &self,
        ctx: &RenderContext,
        i: usize,
        center: (f64, f64),
        mapping: Option<&ColorMapping>,
        shared_d: Option<&str>,
    ) -> Option<Path> {
        let (face, edge) = self.colors_of(i, mapping)?;
        let d = match shared_d {
            Some(d) => d.to_owned(),
            None => self.marker_d(ctx, self.size_of(i))?,
        };
        let mut path = Path::new().set("d", d).set(
            "transform",
            format!("translate({} {})", px(center.0), px(center.1)),
        );
        let (fill, stroke) = self.paint_of(face, edge);
        path = match fill {
            Some(fill) => paint(path, "fill", fill),
            None => path.set("fill", "none"),
        };
        if let Some(stroke) = stroke {
            path = paint(path, "stroke", stroke);
        }
        Some(path)
    }

    /// The fill and stroke of a marker with the colors `face` and `edge`.
    fn paint_of(&self, face: Color, edge: Option<Color>) -> (Option<Color>, Option<Color>) {
        // NOTE: Line markers have no inside, so they are drawn in the face color
        let (fill, stroke) = if self.marker.is_filled() {
            (Some(face), edge)
        } else {
            (None, Some(face))
        };
        (fill, stroke.filter(|_| self.linewidth > 0.0))
    }

    /// The face and edge colors of every point, when they are the same.
    fn uniform_colors(&self) -> Option<(Color, Option<Color>)> {
        let single_face = matches!(self.face, FaceColor::Single(_));
        let single_edge = !matches!(self.edge, EdgeColor::PerPoint(_));
        (single_face && single_edge && !self.is_empty())
            .then(|| self.colors_of(0, None))
            .flatten()
    }

    /// Draw the markers as SVG, written straight as markup: a plot may have
    /// a great many. Markers of the same size share one outline, placed with
    /// `<use>`, and colors that every marker has are set once on the group.
    fn render_markup(&self, ctx: &RenderContext) -> Group {
        let shared_d = match self.sizes.as_slice() {
            [size] => match self.marker_d(ctx, *size) {
                Some(d) => Some(d),
                None => return Group::new(),
            },
            _ => None,
        };
        let (turn, spin) = match (ctx.target, ctx.projection) {
            (Target::Vector, Some(p)) => (p.turn(), p.spin()),
            _ => (None, None),
        };
        let motion = match (&turn, spin) {
            (Some(turn), _) => turn.orbit().map_or(Motion::Frames(turn), Motion::Orbit),
            (None, Some(spin)) => Motion::Spin(spin),
            (None, None) => Motion::Still,
        };
        let mapping = self.mapping();
        let uniform = self.uniform_colors();
        let shared_id = format!("{}-marker", ctx.id);

        let mut out = String::new();
        if let Some(d) = &shared_d {
            write!(out, r#"<defs><path id="{shared_id}" d="{d}""#).expect("writing to a String");
            if let Motion::Orbit(orbit) = &motion {
                write!(out, r#" transform="{}""#, orbit.unsquash()).expect("writing to a String");
            }
            out.push_str("/></defs>");
        }
        if let Motion::Orbit(orbit) = &motion {
            orbit.write_start(&mut out);
        }
        for placed in self.placed(ctx) {
            let Some((face, edge)) = self.colors_of(placed.index, mapping.as_ref()) else {
                continue;
            };
            let (x, y) = (px(placed.pixel.0), px(placed.pixel.1));
            let orbiting = match (&motion, placed.unit) {
                (Motion::Orbit(orbit), Some(u)) => Some((orbit, u)),
                (Motion::Orbit(_) | Motion::Spin(_), None) => continue,
                _ => None,
            };
            let tag = match &shared_d {
                Some(_) => {
                    write!(out, r##"<use href="#{shared_id}""##).expect("writing to a String");
                    "use"
                }
                None => {
                    let Some(d) = self.marker_d(ctx, self.size_of(placed.index)) else {
                        continue;
                    };
                    if let Some((orbit, u)) = orbiting {
                        orbit.write_place_start(&mut out, u);
                    }
                    write!(out, r#"<path d="{d}""#).expect("writing to a String");
                    "path"
                }
            };
            // NOTE: The animation moves the marker through its transform
            match (orbiting, &shared_d, &motion) {
                (Some((orbit, u)), Some(_), _) => orbit.write_use_place(&mut out, u),
                (Some((orbit, u)), None, _) => {
                    write!(out, r#" transform="{}""#, orbit.lift(u)).expect("writing to a String")
                }
                (None, Some(_), Motion::Still) => {
                    write!(out, r#" x="{x}" y="{y}""#).expect("writing to a String")
                }
                (None, _, Motion::Spin(spin)) => {
                    if let Some(u) = placed.unit {
                        spin.write_point(&mut out, u);
                    }
                }
                (None, _, _) => {
                    write!(out, r#" transform="translate({x} {y})""#).expect("writing to a String")
                }
            }
            if uniform.is_none() {
                let (fill, stroke) = self.paint_of(face, edge);
                if let Some(fill) = fill {
                    write_paint(&mut out, "fill", fill);
                }
                if let Some(stroke) = stroke {
                    write_paint(&mut out, "stroke", stroke);
                }
            }
            match (&motion, placed.unit, &shared_d) {
                (Motion::Orbit(orbit), Some(_), Some(_)) => {
                    out.push('>');
                    orbit.write_turn_back(&mut out);
                    write!(out, "</{tag}>").expect("writing to a String");
                }
                (Motion::Orbit(_), Some(_), None) => out.push_str("/></g>"),
                (Motion::Frames(turn), Some(u), _) => {
                    out.push('>');
                    turn.write_translate(&mut out, u);
                    write!(out, "</{tag}>").expect("writing to a String");
                }
                _ => out.push_str("/>"),
            }
        }
        if let Motion::Orbit(_) = &motion {
            out.push_str("</g>");
        }

        let mut group = self.style_group(ctx);
        if !self.marker.is_filled() {
            group = group.set("fill", "none");
        }
        if let Some((face, edge)) = uniform {
            let (fill, stroke) = self.paint_of(face, edge);
            if let Some(fill) = fill {
                group = paint(group, "fill", fill);
            }
            if let Some(stroke) = stroke {
                group = paint(group, "stroke", stroke);
            }
        }
        group.add(Blob::new(out))
    }

    fn marker_d(&self, ctx: &RenderContext, size: f64) -> Option<String> {
        // NOTE: `size` is an area, as in matplotlib
        (size > 0.0).then(|| self.marker.path(ctx.points_to_pixels(size.sqrt())))
    }

    /// Whether markers have an outline: line markers are only an outline.
    fn is_stroked(&self) -> bool {
        self.linewidth > 0.0 && (!self.marker.is_filled() || self.edge != EdgeColor::None)
    }

    /// Draw the markers into pixels covering `area`, as an SVG image.
    fn render_pixels(&self, ctx: &RenderContext, area: Rectangle) -> Group {
        let filled = self.marker.is_filled();
        let linewidth = if self.is_stroked() {
            ctx.points_to_pixels(self.linewidth)
        } else {
            0.0
        };
        // NOTE: `size` is an area, as in matplotlib
        let outline = |size: f64| {
            let size = ctx.points_to_pixels(size.sqrt());
            if size > 0.0 {
                self.marker.shape(size).skia_path()
            } else {
                None
            }
        };
        let stamp =
            |size: f64, offset| Some(Stamp::new(&outline(size)?, filled, linewidth, offset));
        // NOTE: With a single size, stamps are made once for each subpixel
        // position; otherwise, for each point
        let shared: Option<Vec<Stamp>> = match self.sizes.as_slice() {
            [size] => match raster::subpixel_offsets()
                .map(|o| stamp(*size, o))
                .collect()
            {
                Some(stamps) => Some(stamps),
                None => return Group::new(),
            },
            _ => None,
        };
        let Some(mut layer) = Layer::new(area) else {
            return Group::new();
        };

        let mapping = self.mapping();
        for Placed {
            index: i,
            pixel: center,
            ..
        } in self.placed(ctx)
        {
            let Some((face, edge)) = self.colors_of(i, mapping.as_ref()) else {
                continue;
            };
            // NOTE: Line markers have no inside, so they are drawn in the face color
            let stroke = if filled { edge.unwrap_or(face) } else { face };
            match &shared {
                Some(stamps) => {
                    let (pixel, subpixel) = raster::snap(center);
                    layer.draw(&stamps[subpixel], pixel, face, stroke);
                }
                None => {
                    let pixel = (center.0.floor() as i32, center.1.floor() as i32);
                    let offset = (center.0 - pixel.0 as f64, center.1 - pixel.1 as f64);
                    if let Some(stamp) = stamp(self.size_of(i), offset) {
                        layer.draw(&stamp, pixel, face, stroke);
                    }
                }
            }
        }
        Group::new().add(layer.into_image())
    }

    fn style_group(&self, ctx: &RenderContext) -> Group {
        Group::new()
            .set("stroke-width", px(ctx.points_to_pixels(self.linewidth)))
            .set("stroke-linejoin", "round")
    }
}

impl Artist for Scatter {
    fn data_limits(&self, scales: [Scale; 3]) -> Option<DataLimits> {
        self.points.data_limits(scales)
    }

    fn render(&self, ctx: &RenderContext) -> Group {
        let pixels = match ctx.target {
            Target::Vector => self.rasterize,
            Target::Raster => self.len() >= PIXEL_MIN_POINTS,
        };
        if !pixels {
            return self.render_markup(ctx);
        }
        // NOTE: Artists are clipped to the axes in 2D. In 3D, the box takes
        // part of the axes, and markers may reach out of it by their size.
        let area = match ctx.projection {
            Some(projection) => {
                let largest = self.sizes.iter().copied().fold(0.0, f64::max);
                let reach = ctx.points_to_pixels(largest.sqrt() + self.linewidth);
                let r = projection.rectangle;
                Rectangle::new(
                    r.x - reach,
                    r.y - reach,
                    r.width + 2.0 * reach,
                    r.height + 2.0 * reach,
                )
            }
            None => ctx.transform.rectangle,
        };
        self.render_pixels(ctx, area)
    }

    fn legend_handle(
        &self,
        ctx: &RenderContext,
        center: (f64, f64),
        _length: f64,
    ) -> Option<Group> {
        let mapping = self.mapping();
        let first = (0..self.len()).find(|i| self.colors_of(*i, mapping.as_ref()).is_some())?;
        let marker = self.marker_element(ctx, first, center, mapping.as_ref(), None)?;
        Some(self.style_group(ctx).add(marker))
    }

    fn display_points(&self, ctx: &RenderContext) -> Vec<(f64, f64)> {
        self.points.place(ctx).iter().map(|p| p.pixel).collect()
    }

    fn zorder(&self) -> f64 {
        self.zorder
    }

    fn label(&self) -> Option<&str> {
        self.label.as_deref()
    }

    fn color_mapping(&self) -> Option<ColorMapping> {
        self.mapping()
    }
}

/// How markers move with a turning view.
enum Motion<'a> {
    Still,
    /// Along exact ellipses, with transforms.
    Orbit(Orbit),
    /// Through their place in every frame.
    Frames(&'a Turn),
    /// With CSS.
    Spin(Spin),
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::projection::{Projection3D, Rotation, View};
    use crate::transform::{Rectangle, Transform};

    fn render(scatter: &Scatter) -> String {
        render_for(scatter, Target::Vector)
    }

    fn render_for(scatter: &Scatter, target: Target) -> String {
        let transform = Transform {
            rectangle: Rectangle::new(0.0, 0.0, 100.0, 100.0),
            x_limits: (0.0, 10.0),
            y_limits: (0.0, 10.0),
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
        scatter.render(&ctx).to_string()
    }

    #[test]
    fn draws_many_points_into_pixels_for_raster_output() {
        let raster = Target::Raster;
        let few = Scatter::new(vec![1.0; 10], vec![1.0; 10]);
        assert!(!render_for(&few, raster).contains("<image"));

        let xs: Vec<f64> = (0..PIXEL_MIN_POINTS).map(|i| i as f64 / 100.0).collect();
        let many = Scatter::new(xs.clone(), xs);
        let svg = render_for(&many, raster);
        assert_eq!(svg.matches("<image").count(), 1);
        assert!(!svg.contains("<path"));
        // NOTE: The image covers the axes, where artists are clipped
        assert!(svg.contains(r#"width="100""#) && svg.contains(r#"height="100""#));
        assert!(render_for(&many, Target::Vector).contains("<path"));
    }

    #[test]
    fn draws_into_pixels_for_vector_output_when_asked() {
        let mut scatter = Scatter::new(vec![1.0, 2.0], vec![1.0, 2.0]);
        scatter.rasterize(true);
        let svg = render(&scatter);
        assert_eq!(svg.matches("<image").count(), 1);
        assert!(!svg.contains("<use"));
    }

    #[test]
    fn shares_one_outline_and_one_color() {
        let mut scatter = Scatter::new(vec![1.0, 2.0, 3.0], vec![1.0, 2.0, 3.0]);
        scatter.color("red");
        let svg = render(&scatter);
        assert_eq!(svg.matches("<path").count(), 1);
        assert_eq!(svg.matches(r##"<use href="#test-marker""##).count(), 3);
        assert_eq!(svg.matches("#ff0000").count(), 2, "{svg}");
        assert!(svg.contains(r#"x="10" y="90""#));
    }

    #[test]
    fn maps_values_to_colors() {
        let mut scatter = Scatter::new(vec![1.0, 2.0, 3.0], vec![1.0, 2.0, 3.0]);
        scatter.values(vec![0.0, f64::NAN, 10.0]).colormap("gray");
        let svg = render(&scatter);
        assert!(svg.contains(r##"fill="#000000""##));
        assert!(svg.contains(r##"fill="#ffffff""##));
        // NOTE: The NaN value is not drawn
        assert_eq!(svg.matches("<use").count(), 2);
    }

    #[test]
    fn uses_vmin_and_vmax() {
        let mut scatter = Scatter::new(vec![1.0], vec![1.0]);
        scatter
            .values(vec![5.0])
            .colormap("gray")
            .color_range(0.0, 10.0);
        assert!(render(&scatter).contains(r##"fill="#808080""##));
    }

    #[test]
    fn draws_line_markers_with_face_color() {
        let mut scatter = Scatter::new(vec![1.0], vec![1.0]);
        scatter.marker("x").color("red").edgecolor("blue");
        let svg = render(&scatter);
        assert!(svg.contains(r##"fill="none""##));
        assert!(svg.contains(r##"stroke="#ff0000""##));
    }

    #[test]
    fn applies_alpha_and_edges() {
        let mut scatter = Scatter::new(vec![1.0], vec![1.0]);
        scatter.color("red").edgecolor("none").alpha(0.5);
        let svg = render(&scatter);
        assert!(svg.contains(r#"fill-opacity="0.5""#));
        assert!(!svg.contains("stroke=\""));
    }

    #[test]
    fn skips_points_with_zero_size() {
        let mut scatter = Scatter::new(vec![1.0, 2.0], vec![1.0, 2.0]);
        scatter.sizes(vec![0.0, 4.0]);
        assert_eq!(render(&scatter).matches("<path").count(), 1);
    }

    #[test]
    fn animates_3d_points_back_to_front() {
        let transform = Transform {
            rectangle: Rectangle::new(0.0, 0.0, 100.0, 100.0),
            x_limits: (0.0, 1.0),
            y_limits: (0.0, 1.0),
            x_scale: Scale::Linear,
            y_scale: Scale::Linear,
        };
        let projection = Projection3D {
            animation: crate::projection::Animation::Smil,
            rectangle: transform.rectangle,
            limits: [(0.0, 1.0); 3],
            scales: [Scale::Linear; 3],
            view: View {
                elevation: 0.0,
                azimuth: 0.0,
                rotation: Some(Rotation::default()),
            },
        };
        let ctx = RenderContext {
            transform: &transform,
            dpi: 72.0,
            projection: Some(&projection),
            target: Target::Vector,
            id: "test",
        };
        // NOTE: Seen from +x, the point at x = 1 is in front
        let mut scatter = Scatter::new_3d(vec![1.0, 0.0], vec![0.5, 0.5], vec![0.5, 0.5]);
        scatter.colors(["red", "blue"]);
        let svg = scatter.render(&ctx).to_string();
        assert!(svg.find("#0000ff").unwrap() < svg.find("#ff0000").unwrap());
        assert_eq!(svg.matches("<animateTransform").count(), 2);
    }

    /// The numbers in `text` after the `n`-th `start`, counted from 0, up to
    /// the next `"`.
    fn numbers_after(text: &str, start: &str, n: usize) -> Vec<f64> {
        let (at, _) = text.match_indices(start).nth(n).unwrap();
        let rest = &text[at + start.len()..];
        rest[..rest.find('"').unwrap()]
            .split(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-'))
            .filter(|n| !n.is_empty())
            .map(|n| n.parse().unwrap())
            .collect()
    }

    #[test]
    fn turns_3d_points_on_their_orbits() {
        let transform = Transform {
            rectangle: Rectangle::new(0.0, 0.0, 100.0, 100.0),
            x_limits: (0.0, 1.0),
            y_limits: (0.0, 1.0),
            x_scale: Scale::Linear,
            y_scale: Scale::Linear,
        };
        let projection = Projection3D {
            animation: crate::projection::Animation::Smil,
            rectangle: transform.rectangle,
            limits: [(0.0, 1.0); 3],
            scales: [Scale::Linear; 3],
            view: View::default(),
        };
        let ctx = RenderContext {
            transform: &transform,
            dpi: 72.0,
            projection: Some(&projection),
            target: Target::Vector,
            id: "test",
        };
        let point = (0.9, 0.2, 0.7);
        let (x, y) = projection.project(point).unwrap();

        // NOTE: The group of markers turns and is squashed, and each marker
        // turns back; at the start, the transforms put it where the
        // projection does
        let scatter = Scatter::new_3d(vec![point.0], vec![point.1], vec![point.2]);
        let svg = scatter.render(&ctx).to_string();
        assert_eq!(svg.matches(r#"type="rotate""#).count(), 2);
        assert!(!svg.contains(r#"type="translate""#));
        let group = numbers_after(&svg, r#"<g transform="translate("#, 0);
        let (center, squash) = ((group[0], group[1]), group[3]);
        let unsquash = numbers_after(&svg, r#"transform="scale(1 "#, 0)[0];
        assert!((squash * unsquash - 1.0).abs() < 1e-5);
        let place = numbers_after(&svg, r##"<use href="#test-marker" transform=""##, 0);
        let lift = numbers_after(&svg, r#" y=""#, 0)[0];
        assert!((center.0 + place[0] - x).abs() < 0.01);
        assert!((center.1 + squash * (place[1] + lift) - y).abs() < 0.01);

        // NOTE: Markers of their own sizes are each placed by a group
        let mut sized = Scatter::new_3d(vec![point.0; 2], vec![point.1; 2], vec![point.2; 2]);
        sized.sizes(vec![10.0, 20.0]);
        let svg = sized.render(&ctx).to_string();
        assert_eq!(svg.matches(r#"type="rotate""#).count(), 3);
        let place = numbers_after(&svg, r#"<g transform="translate("#, 1);
        let lift = numbers_after(&svg, "translate(0 ", 0)[0];
        assert!((center.0 + place[0] - x).abs() < 0.01);
        assert!((center.1 + squash * place[1] + lift - y).abs() < 0.01);
    }

    #[test]
    #[should_panic(expected = "sizes must have 1 or 2 elements, got 3")]
    fn rejects_mismatched_lengths() {
        Scatter::new(vec![1.0, 2.0], vec![1.0, 2.0]).sizes(vec![1.0, 2.0, 3.0]);
    }
}
