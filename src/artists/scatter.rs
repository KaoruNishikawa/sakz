use std::borrow::Cow;

use svg::node::element::{Group, Path};

use super::{px, Artist, RenderContext, Target};
use crate::projection::Point3;
use crate::raster::{self, Layer, Stamp};
use crate::style::{Color, ColorMapping, Colormap, Marker, Norm, TAB10};
use crate::transform::{DataLimits, Rect, Scale};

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
///     .cmap("plasma")
///     .marker("^")
///     .sizes(vec![20.0, 40.0, 80.0]);
/// ```
///
/// Setters that take a value for each point panic if it does not have one
/// value, or one for each point.
#[derive(Clone, Debug)]
pub struct Scatter {
    x: Vec<f64>,
    y: Vec<f64>,
    z: Option<Vec<f64>>,
    sizes: Vec<f64>,
    marker: Marker,
    face: FaceColor,
    cmap: Colormap,
    norm: Norm,
    vmin: Option<f64>,
    vmax: Option<f64>,
    alpha: Option<f64>,
    edge: EdgeColor,
    linewidth: f64,
    label: Option<String>,
    zorder: f64,
}

impl Scatter {
    /// # Panics
    ///
    /// Panics if `x` and `y` have different lengths.
    pub fn new(x: impl Into<Vec<f64>>, y: impl Into<Vec<f64>>) -> Self {
        let (x, y) = (x.into(), y.into());
        assert_eq!(
            x.len(),
            y.len(),
            "x and y must have the same length, got {} and {}",
            x.len(),
            y.len()
        );
        Self {
            x,
            y,
            z: None,
            sizes: vec![36.0],
            marker: Marker::Circle,
            face: FaceColor::Single(TAB10[0]),
            cmap: Colormap::default(),
            norm: Norm::Linear,
            vmin: None,
            vmax: None,
            alpha: None,
            edge: EdgeColor::Face,
            linewidth: 1.5,
            label: None,
            zorder: 1.0,
        }
    }

    /// A 3D scatter plot. Axes holding it are drawn in 3D.
    ///
    /// # Panics
    ///
    /// Panics if `x`, `y` and `z` have different lengths.
    pub fn new_3d(x: impl Into<Vec<f64>>, y: impl Into<Vec<f64>>, z: impl Into<Vec<f64>>) -> Self {
        let mut scatter = Self::new(x, y);
        let z = z.into();
        assert_eq!(
            scatter.len(),
            z.len(),
            "x and z must have the same length, got {} and {}",
            scatter.len(),
            z.len()
        );
        scatter.z = Some(z);
        scatter
    }

    pub fn len(&self) -> usize {
        self.x.len()
    }

    pub fn is_empty(&self) -> bool {
        self.x.is_empty()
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
    /// value is NaN, or not positive with a log norm, are not drawn.
    pub fn values(&mut self, values: impl Into<Vec<f64>>) -> &mut Self {
        self.face = FaceColor::Values(self.checked("values", values.into()));
        self
    }

    /// Colormap for [`Scatter::values`], as a [`Colormap`] or a name such as
    /// `"viridis"`.
    pub fn cmap(&mut self, cmap: impl Into<Colormap>) -> &mut Self {
        self.cmap = cmap.into();
        self
    }

    pub fn norm(&mut self, norm: Norm) -> &mut Self {
        self.norm = norm;
        self
    }

    /// The value mapped to the low end of the colormap. Default: the smallest value.
    pub fn vmin(&mut self, vmin: f64) -> &mut Self {
        self.vmin = Some(vmin);
        self
    }

    /// The value mapped to the high end of the colormap. Default: the largest value.
    pub fn vmax(&mut self, vmax: f64) -> &mut Self {
        self.vmax = Some(vmax);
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

    fn checked<T>(&self, name: &str, values: Vec<T>) -> Vec<T> {
        assert!(
            values.len() == 1 || values.len() == self.len(),
            "{name} must have 1 or {} elements, got {}",
            self.len(),
            values.len()
        );
        values
    }

    fn points(&self) -> impl Iterator<Item = (f64, f64)> + '_ {
        self.x.iter().copied().zip(self.y.iter().copied())
    }

    /// The points in 3D, with 2D data at `z = 0`.
    fn points_3d(&self) -> impl Iterator<Item = Point3> + '_ {
        self.points().enumerate().map(|(i, (x, y))| {
            let z = self.z.as_ref().map_or(0.0, |z| z[i]);
            (x, y, z)
        })
    }

    /// Pixel positions of the points that can be shown, with their index.
    fn positions(&self, ctx: &RenderContext) -> Vec<(usize, (f64, f64))> {
        match ctx.projection {
            Some(projection) => {
                let mut visible: Vec<(usize, Point3)> = self
                    .points_3d()
                    .enumerate()
                    .filter(|(_, p)| projection.project(*p).is_some())
                    .collect();
                // NOTE: Draw from the back, so that nearer points cover
                // farther ones in the first frame
                visible.sort_by(|a, b| projection.depth(a.1).total_cmp(&projection.depth(b.1)));
                visible
                    .into_iter()
                    .filter_map(|(i, p)| Some((i, projection.project(p)?)))
                    .collect()
            }
            None => self
                .points()
                .enumerate()
                .filter_map(|(i, (x, y))| Some((i, ctx.transform.apply(x, y)?)))
                .collect(),
        }
    }

    fn mapping(&self) -> Option<ColorMapping> {
        let FaceColor::Values(values) = &self.face else {
            return None;
        };
        let scale = self.norm.scale();
        let valid = values.iter().copied().filter(|v| scale.is_valid(*v));
        let (lo, hi) = valid.fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), v| {
            (lo.min(v), hi.max(v))
        });
        let fallback = match self.norm {
            Norm::Linear => (0.0, 1.0),
            Norm::Log => (1.0, 10.0),
        };
        let (lo, hi) = if lo <= hi { (lo, hi) } else { fallback };
        Some(ColorMapping {
            cmap: self.cmap.clone(),
            norm: self.norm,
            range: (self.vmin.unwrap_or(lo), self.vmax.unwrap_or(hi)),
        })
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
        let d: Cow<str> = match shared_d {
            Some(d) => Cow::Borrowed(d),
            None => Cow::Owned(self.marker_d(ctx, self.size_of(i))?),
        };

        let mut path = Path::new().set("d", d.as_ref()).set(
            "transform",
            format!("translate({} {})", px(center.0), px(center.1)),
        );
        // NOTE: Line markers have no inside, so they are drawn in the face color
        let (fill, stroke) = if self.marker.is_filled() {
            (Some(face), edge)
        } else {
            (None, Some(face))
        };
        path = match fill {
            Some(fill) => with_paint(path, "fill", fill),
            None => path.set("fill", "none"),
        };
        if let Some(stroke) = stroke.filter(|_| self.linewidth > 0.0) {
            path = with_paint(path, "stroke", stroke);
        }
        Some(path)
    }

    fn marker_d(&self, ctx: &RenderContext, size: f64) -> Option<String> {
        // NOTE: `size` is an area, as in matplotlib
        (size > 0.0).then(|| self.marker.path(ctx.points_to_px(size.sqrt())))
    }

    /// Whether markers have an outline: line markers are only an outline.
    fn is_stroked(&self) -> bool {
        self.linewidth > 0.0 && (!self.marker.is_filled() || self.edge != EdgeColor::None)
    }

    /// Draw the markers into pixels covering `area`, as an SVG image.
    fn render_pixels(&self, ctx: &RenderContext, area: Rect) -> Group {
        let filled = self.marker.is_filled();
        let linewidth = if self.is_stroked() {
            ctx.points_to_px(self.linewidth)
        } else {
            0.0
        };
        // NOTE: `size` is an area, as in matplotlib
        let outline = |size: f64| {
            let size = ctx.points_to_px(size.sqrt());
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
        for (i, center) in self.positions(ctx) {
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
            .set("stroke-width", px(ctx.points_to_px(self.linewidth)))
            .set("stroke-linejoin", "round")
    }
}

fn with_paint(path: Path, attribute: &str, color: Color) -> Path {
    let path = path.set(attribute, color.to_hex_rgb());
    if color.a < 1.0 {
        path.set(format!("{attribute}-opacity"), color.a)
    } else {
        path
    }
}

impl Artist for Scatter {
    fn data_limits(&self, scales: [Scale; 3]) -> Option<DataLimits> {
        match self.z {
            Some(_) => DataLimits::from_points_3d(self.points_3d(), scales),
            None => DataLimits::from_points(self.points(), scales),
        }
    }

    fn render(&self, ctx: &RenderContext) -> Group {
        if let Target::Raster { width, height } = ctx.target {
            if self.len() >= PIXEL_MIN_POINTS {
                // NOTE: Artists are clipped to the axes in 2D, and not in 3D
                let canvas = Rect::new(0.0, 0.0, width as f64, height as f64);
                let area = match ctx.projection {
                    Some(_) => canvas,
                    None => ctx.transform.rect.intersection(&canvas),
                };
                return self.render_pixels(ctx, area);
            }
        }
        let mapping = self.mapping();
        let shared_d = match self.sizes.as_slice() {
            [size] => match self.marker_d(ctx, *size) {
                Some(d) => Some(d),
                None => return Group::new(),
            },
            _ => None,
        };

        let mut group = self.style_group(ctx);
        let points_3d: Vec<Point3> = self.points_3d().collect();
        for (i, center) in self.positions(ctx) {
            let marker = self.marker_element(ctx, i, center, mapping.as_ref(), shared_d.as_deref());
            let Some(mut marker) = marker else {
                continue;
            };
            if let Some(animation) = ctx
                .projection
                .and_then(|p| p.animate_translate(points_3d[i]))
            {
                marker = marker.add(animation);
            }
            group = group.add(marker);
        }
        group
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
        self.positions(ctx).into_iter().map(|(_, p)| p).collect()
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::projection::{Projection3D, Rotation, View};
    use crate::transform::{Rect, Transform};

    fn render(scatter: &Scatter) -> String {
        render_for(scatter, Target::Vector)
    }

    fn render_for(scatter: &Scatter, target: Target) -> String {
        let transform = Transform {
            rect: Rect::new(0.0, 0.0, 100.0, 100.0),
            xlim: (0.0, 10.0),
            ylim: (0.0, 10.0),
            xscale: Scale::Linear,
            yscale: Scale::Linear,
        };
        let ctx = RenderContext {
            transform: &transform,
            dpi: 72.0,
            projection: None,
            target,
        };
        scatter.render(&ctx).to_string()
    }

    #[test]
    fn draws_many_points_into_pixels_for_raster_output() {
        let raster = Target::Raster {
            width: 200,
            height: 200,
        };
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
    fn maps_values_to_colors() {
        let mut scatter = Scatter::new(vec![1.0, 2.0, 3.0], vec![1.0, 2.0, 3.0]);
        scatter.values(vec![0.0, f64::NAN, 10.0]).cmap("gray");
        let svg = render(&scatter);
        assert!(svg.contains(r##"fill="#000000""##));
        assert!(svg.contains(r##"fill="#ffffff""##));
        // NOTE: The NaN value is not drawn
        assert_eq!(svg.matches("<path").count(), 2);
    }

    #[test]
    fn uses_vmin_and_vmax() {
        let mut scatter = Scatter::new(vec![1.0], vec![1.0]);
        scatter.values(vec![5.0]).cmap("gray").vmin(0.0).vmax(10.0);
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
            rect: Rect::new(0.0, 0.0, 100.0, 100.0),
            xlim: (0.0, 1.0),
            ylim: (0.0, 1.0),
            xscale: Scale::Linear,
            yscale: Scale::Linear,
        };
        let projection = Projection3D {
            rect: transform.rect,
            lims: [(0.0, 1.0); 3],
            scales: [Scale::Linear; 3],
            view: View {
                elev: 0.0,
                azim: 0.0,
                rotation: Some(Rotation::default()),
            },
        };
        let ctx = RenderContext {
            transform: &transform,
            dpi: 72.0,
            projection: Some(&projection),
            target: Target::Vector,
        };
        // NOTE: Seen from +x, the point at x = 1 is in front
        let mut scatter = Scatter::new_3d(vec![1.0, 0.0], vec![0.5, 0.5], vec![0.5, 0.5]);
        scatter.colors(["red", "blue"]);
        let svg = scatter.render(&ctx).to_string();
        assert!(svg.find("#0000ff").unwrap() < svg.find("#ff0000").unwrap());
        assert_eq!(svg.matches("<animateTransform").count(), 2);
    }

    #[test]
    #[should_panic(expected = "sizes must have 1 or 2 elements, got 3")]
    fn rejects_mismatched_lengths() {
        Scatter::new(vec![1.0, 2.0], vec![1.0, 2.0]).sizes(vec![1.0, 2.0, 3.0]);
    }
}
