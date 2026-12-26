//! The top level container: a canvas holding a grid of axes.

use std::path::Path;

use svg::node::element::Rectangle as SvgRectangle;
use svg::Document;

use crate::artists::{Artist, Drawing, Target};
use crate::avif;
use crate::axes::Axes;
use crate::axis::AxisName;
use crate::error::{Error, Result};
use crate::projection::{Moment, Rotation};
use crate::saver::{self, ImageFormat};
use crate::spin;
use crate::style::Color;
use crate::text::{self, HorizontalAlignment, Label, Placement, RichText, VerticalAlignment};
use crate::transform::{Rectangle, Scale};

/// Positions of the subplot grid, as fractions of the figure size, same as
/// matplotlib's `subplot_layout`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SubplotLayout {
    pub left: f64,
    pub right: f64,
    pub bottom: f64,
    pub top: f64,
    /// Horizontal space between subplots, as a fraction of the average width.
    pub column_spacing: f64,
    /// Vertical space between subplots, as a fraction of the average height.
    pub row_spacing: f64,
}

impl Default for SubplotLayout {
    fn default() -> Self {
        Self {
            left: 0.125,
            right: 0.9,
            bottom: 0.11,
            top: 0.88,
            column_spacing: 0.2,
            row_spacing: 0.2,
        }
    }
}

/// A figure: the whole image, holding one or more [`Axes`] in a grid.
///
/// ```no_run
/// let mut fig = sakz::Figure::new();
/// fig.subplots(1, 1)[0].scatter(vec![1.0, 2.0, 3.0], vec![2.0, 4.0, 1.0]);
/// fig.save("scatter.png").unwrap();
/// ```
#[derive(Clone)]
pub struct Figure {
    size: (f64, f64),
    dpi: f64,
    facecolor: Color,
    subplot_layout: SubplotLayout,
    title: Option<Label>,
    grid: (usize, usize),
    axes: Vec<Axes>,
}

impl Default for Figure {
    fn default() -> Self {
        Self {
            size: (6.4, 4.8),
            dpi: 100.0,
            facecolor: Color::WHITE,
            subplot_layout: SubplotLayout::default(),
            title: None,
            grid: (0, 0),
            axes: Vec::new(),
        }
    }
}

impl std::fmt::Debug for Figure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Figure")
            .field("size", &self.size)
            .field("dpi", &self.dpi)
            .field("axes", &self.axes.len())
            .finish_non_exhaustive()
    }
}

impl Figure {
    /// A 6.4 x 4.8 inch figure at 100 dpi, with no axes.
    pub fn new() -> Self {
        Self::default()
    }

    /// A figure of `drawing` at its own size, as a TikZ picture: a unit is
    /// [`Drawing::points_per_unit`] points, and the figure fits the drawing
    /// with `padding` points around it, and shows no axes.
    pub fn from_drawing(drawing: Drawing, padding: f64) -> Self {
        let unit = drawing.points_per_unit();
        let pad = padding.max(0.0) / unit;
        let ((x0, x1), (y0, y1)) = match drawing.data_limits([Scale::Linear; 3]) {
            Some(limits) => (limits.x, limits.y),
            None => ((0.0, 0.0), (0.0, 0.0)),
        };
        // NOTE: Keep at least a point of room, so that the limits never
        // collapse when the drawing is empty or a single point
        let min = 1.0 / unit;
        let (x0, x1) = (x0 - pad, x1.max(x0 + min) + pad);
        let (y0, y1) = (y0 - pad, y1.max(y0 + min) + pad);

        let mut fig = Self::new();
        fig.set_size_inches((x1 - x0) * unit / 72.0, (y1 - y0) * unit / 72.0)
            .subplots_adjust(SubplotLayout {
                left: 0.0,
                right: 1.0,
                bottom: 0.0,
                top: 1.0,
                ..SubplotLayout::default()
            });
        let ax = &mut fig.subplots(1, 1)[0];
        ax.set_frame_on(false);
        ax.axis(AxisName::X).set_limits(x0, x1).set_visible(false);
        ax.axis(AxisName::Y).set_limits(y0, y1).set_visible(false);
        ax.add_artist(drawing);
        fig
    }

    /// Figure size in inches. The image is `size * dpi` pixels.
    pub fn set_size_inches(&mut self, width: f64, height: f64) -> &mut Self {
        self.size = (width, height);
        self
    }

    /// Pixels per inch. Changes the image size, but not the layout.
    pub fn set_dpi(&mut self, dpi: f64) -> &mut Self {
        self.dpi = dpi;
        self
    }

    /// Figure size in inches.
    pub fn size_inches(&self) -> (f64, f64) {
        self.size
    }

    pub fn dpi(&self) -> f64 {
        self.dpi
    }

    pub fn set_facecolor(&mut self, color: impl Into<Color>) -> &mut Self {
        self.facecolor = color.into();
        self
    }

    /// A title for the whole figure, returned to change its style.
    pub fn set_title(&mut self, text: impl Into<RichText>) -> &mut Label {
        self.title.insert(Label::new(text, 12.0))
    }

    pub fn subplot_layout(&self) -> SubplotLayout {
        self.subplot_layout
    }

    pub fn subplots_adjust(&mut self, layout: SubplotLayout) -> &mut Self {
        self.subplot_layout = layout;
        self
    }

    /// Image size in pixels.
    pub fn size_pixels(&self) -> (u32, u32) {
        (
            (self.size.0 * self.dpi).round() as u32,
            (self.size.1 * self.dpi).round() as u32,
        )
    }

    /// Replace the axes with a grid of `rows` x `columns` new axes, and return
    /// them in row-major order.
    pub fn subplots(&mut self, rows: usize, columns: usize) -> &mut [Axes] {
        assert!(rows > 0 && columns > 0, "rows and columns must be positive");
        self.grid = (rows, columns);
        self.axes = (0..rows * columns).map(|_| Axes::new()).collect();
        &mut self.axes
    }

    pub fn axes(&self) -> &[Axes] {
        &self.axes
    }

    pub fn axes_mut(&mut self) -> &mut [Axes] {
        &mut self.axes
    }

    /// Pixel rectangle of the `index`-th cell of the subplot grid.
    fn subplot_rect(&self, index: usize) -> Rectangle {
        let (rows, columns) = (self.grid.0 as f64, self.grid.1);
        let (width, height) = (self.size.0 * self.dpi, self.size.1 * self.dpi);
        let p = &self.subplot_layout;

        let total_width = (p.right - p.left) * width;
        let total_height = (p.top - p.bottom) * height;
        // NOTE: Same as matplotlib's GridSpec: n cells and n - 1 gaps, where a
        // gap is `column_spacing` or `row_spacing` times a cell
        let cell_width = total_width / (columns as f64 + p.column_spacing * (columns as f64 - 1.0));
        let cell_height = total_height / (rows + p.row_spacing * (rows - 1.0));
        let (row, column) = (index / columns, index % columns);

        Rectangle::new(
            p.left * width + column as f64 * cell_width * (1.0 + p.column_spacing),
            (1.0 - p.top) * height + row as f64 * cell_height * (1.0 + p.row_spacing),
            cell_width,
            cell_height,
        )
    }

    /// The figure as an SVG document, in which 3D axes turn with CSS
    /// animation when viewed in a browser.
    pub fn to_svg(&self) -> String {
        self.render(Target::Vector, Moment::Turning)
    }

    /// The figure as SVG, for `target`, with 3D axes at `moment` of their
    /// turn: only vector output turns.
    fn render(&self, target: Target, moment: Moment) -> String {
        let (w, h) = (self.size.0 * self.dpi, self.size.1 * self.dpi);
        let mut doc = Document::new()
            .set("width", w)
            .set("height", h)
            .set("viewBox", (0, 0, w, h));
        // NOTE: Ids turning with CSS are made unique among the figures on a
        // page, as in a notebook, once the figure is drawn
        let spinning = target == Target::Vector && moment == Moment::Turning;
        let prefix = if spinning { spin::ID_PREFIX } else { "axes" };
        self.draw_into(&mut doc, target, moment, prefix);
        let svg = doc.to_string();
        if spinning {
            spin::finish(svg, w)
        } else {
            svg
        }
    }

    /// Add the background, axes and title to `parent`, in pixels of the
    /// figure, with ids of the axes starting with `prefix`.
    pub(crate) fn draw_into(
        &self,
        parent: &mut impl svg::Node,
        target: Target,
        moment: Moment,
        prefix: &str,
    ) {
        let (w, h) = (self.size.0 * self.dpi, self.size.1 * self.dpi);
        parent.append(
            SvgRectangle::new()
                .set("width", w)
                .set("height", h)
                .set("fill", self.facecolor.to_hex_rgb())
                .set("fill-opacity", self.facecolor.a),
        );
        for (i, axes) in self.axes.iter().enumerate() {
            let id = format!("{prefix}{i}");
            parent.append(axes.render(self.subplot_rect(i), self.dpi, target, moment, &id));
        }
        if let Some(title) = &self.title {
            let at = Placement::new(
                w / 2.0,
                0.02 * h,
                HorizontalAlignment::Center,
                VerticalAlignment::Top,
            );
            let size = title.style.fontsize * self.dpi / 72.0;
            parent.append(text::draw(
                &title.text,
                size,
                title.style.color,
                title.style.bold,
                at,
            ));
        }
    }

    /// The figure as non-premultiplied RGBA pixels, row by row, with 3D
    /// axes at the start of their turn.
    pub fn to_rgba(&self) -> Result<Vec<u8>> {
        self.rgba_at(0.0)
    }

    /// The figure as non-premultiplied RGBA pixels, row by row, with 3D
    /// axes `seconds` into their turn.
    fn rgba_at(&self, seconds: f64) -> Result<Vec<u8>> {
        let (width, height) = self.size_pixels();
        let svg = self.render(Target::Raster, Moment::Still { seconds });
        let options = usvg::Options {
            fontdb: text::system_fonts(),
            ..Default::default()
        };
        let tree =
            usvg::Tree::from_str(&svg, &options).map_err(|err| Error::Render(err.to_string()))?;
        let mut pixmap = tiny_skia::Pixmap::new(width, height)
            .ok_or_else(|| Error::Render(format!("cannot create a {width}x{height} image")))?;
        resvg::render(
            &tree,
            tiny_skia::Transform::identity(),
            &mut pixmap.as_mut(),
        );

        Ok(pixmap
            .pixels()
            .iter()
            .flat_map(|p| {
                let c = p.demultiply();
                [c.red(), c.green(), c.blue(), c.alpha()]
            })
            .collect())
    }

    /// The turn AVIF output shows: the slowest of the 3D axes that turn,
    /// in its frames. Others turn at their own speed meanwhile.
    fn turn(&self) -> Option<Rotation> {
        self.axes
            .iter()
            .filter(|axes| axes.is_3d())
            .filter_map(|axes| axes.rotation())
            .filter(|rotation| rotation.period.is_finite() && rotation.period != 0.0)
            .max_by(|a, b| a.period.abs().total_cmp(&b.period.abs()))
    }

    /// The figure as an AVIF image, animated through a turn of the 3D axes
    /// if they turn. AVIF has no transparency here: transparent pixels are
    /// blended over white.
    pub fn to_avif(&self) -> Result<Vec<u8>> {
        let (width, height) = self.size_pixels();
        let (frames, seconds_per_frame) = match self.turn() {
            Some(rotation) => {
                let frames = rotation.frames.max(1);
                (frames, rotation.period.abs() / frames as f64)
            }
            None => (1, 0.0),
        };
        avif::encode(width, height, frames, seconds_per_frame, &|k| {
            self.rgba_at(k as f64 * seconds_per_frame)
        })
    }

    /// The figure encoded in the given format.
    pub fn to_bytes(&self, format: ImageFormat) -> Result<Vec<u8>> {
        let (width, height) = self.size_pixels();
        match format {
            ImageFormat::Svg => Ok(self.to_svg().into_bytes()),
            ImageFormat::Png => saver::encode_png(&self.to_rgba()?, width, height),
            ImageFormat::Jpeg => saver::encode_jpeg(&self.to_rgba()?, width, height),
            ImageFormat::WebP => saver::encode_webp(&self.to_rgba()?, width, height),
            ImageFormat::Avif => self.to_avif(),
            ImageFormat::Pdf => {
                saver::encode_pdf(&self.render(Target::Vector, Moment::Still { seconds: 0.0 }))
            }
        }
    }

    /// Save the figure, in the format its extension names; see
    /// [`ImageFormat::from_path`].
    pub fn save(&self, path: impl AsRef<Path>) -> Result<()> {
        let path = path.as_ref();
        self.save_as(path, ImageFormat::from_path(path)?)
    }

    /// Save the figure in the given format, whatever the extension.
    pub fn save_as(&self, path: impl AsRef<Path>, format: ImageFormat) -> Result<()> {
        std::fs::write(path, self.to_bytes(format)?)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::artists::drawing::{DrawPath, Stroke};

    #[test]
    fn lays_out_single_axes_like_matplotlib() {
        let mut fig = Figure::new();
        fig.subplots(1, 1);
        let rectangle = fig.subplot_rect(0);
        assert!((rectangle.x - 80.0).abs() < 1e-9);
        assert!((rectangle.y - 57.6).abs() < 1e-9);
        assert!((rectangle.width - 496.0).abs() < 1e-9);
        assert!((rectangle.height - 369.6).abs() < 1e-9);
    }

    #[test]
    fn lays_out_grid_without_overlap() {
        let mut fig = Figure::new();
        fig.subplots(2, 3);
        let a = fig.subplot_rect(0);
        let b = fig.subplot_rect(1);
        let d = fig.subplot_rect(3);
        assert!(a.right() < b.x);
        assert!(a.bottom() < d.y);
        assert!((fig.subplot_rect(5).right() - 576.0).abs() < 1e-9);
    }

    #[test]
    fn rejects_unknown_format() {
        let fig = Figure::new();
        assert!(matches!(
            fig.save("out.bmp"),
            Err(Error::UnsupportedFormat(ext)) if ext == "bmp"
        ));
    }

    #[test]
    fn rasterizes_to_figure_size() {
        let mut fig = Figure::new();
        fig.set_size_inches(2.0, 1.0).set_dpi(50.0);
        fig.subplots(1, 1)[0].scatter(vec![0.0, 1.0], vec![0.0, 1.0]);
        assert_eq!(fig.to_rgba().unwrap().len(), 100 * 50 * 4);
    }

    /// A figure of 3D axes of every kind of shape that turns.
    fn turning() -> Figure {
        let mut fig = Figure::new();
        let axes = fig.subplots(1, 2);
        axes[0].bar3d(
            vec![0.0, 1.0],
            vec![0.0, 1.0],
            vec![vec![1.0, 2.0], vec![3.0, 4.0]],
        );
        axes[0].scatter3d(vec![0.0, 1.0], vec![1.0, 0.0], vec![2.0, 3.0]);
        let grid = vec![-1.0, 0.0, 1.0];
        let heights: Vec<Vec<f64>> = grid
            .iter()
            .map(|y| grid.iter().map(|x| x * x - y * y).collect())
            .collect();
        axes[1].surface(grid.clone(), grid, heights);
        let t: Vec<f64> = (0..40).map(|k| k as f64 * 0.3).collect();
        axes[1].line3d(
            t.iter().map(|t| t.cos()).collect::<Vec<_>>(),
            t.iter().map(|t| t.sin()).collect::<Vec<_>>(),
            t.clone(),
        );
        fig
    }

    /// The values of every `attribute="..."` in `svg`.
    fn values<'a>(svg: &'a str, attribute: &str) -> Vec<&'a str> {
        svg.split(&format!(r#" {attribute}=""#))
            .skip(1)
            .map(|rest| rest.split('"').next().unwrap())
            .collect()
    }

    #[test]
    fn turns_3d_axes_with_css() {
        let svg = turning().to_svg();
        assert_eq!(svg.matches("<style>").count(), 1);
        assert!(svg.contains("@property --szu"));
        assert!(svg.contains(r#"class="szo" style="--szr:calc(100cqw/"#));
        assert_eq!(svg.matches(r#"class="szv""#).count(), 2);
        assert!(!svg.contains("<animate"));
        assert!(!svg.contains(crate::spin::ID_PREFIX));
        // NOTE: Points, flat faces, a curved surface and a line in pieces
        for class in ["szp", "szx", "szy", "szz", "szz szs"] {
            assert!(svg.contains(&format!(r#"class="{class}""#)), "{class}");
        }
        let ids = values(&svg, "id");
        let uses = values(&svg, "href");
        assert!(!uses.is_empty());
        for href in uses {
            assert!(ids.contains(&&href[1..]), "{href} is not defined");
        }
    }

    #[test]
    fn draws_the_start_of_the_turn_still() {
        let fig = turning();
        let mut still = turning();
        for axes in still.axes_mut() {
            axes.set_rotation(None);
        }
        assert_eq!(fig.to_rgba().unwrap(), still.to_rgba().unwrap());
        let start = fig.render(Target::Vector, Moment::Still { seconds: 0.0 });
        assert_eq!(start, still.to_svg());
        // NOTE: A whole turn later, the view is back where it started
        let period = Rotation::default().period;
        assert_eq!(fig.rgba_at(period).unwrap(), fig.rgba_at(0.0).unwrap());
        assert_ne!(
            fig.rgba_at(period / 4.0).unwrap(),
            fig.rgba_at(0.0).unwrap()
        );
    }

    #[test]
    fn animates_avif_through_the_turn_of_3d_axes() {
        let mut fig = turning();
        fig.set_size_inches(1.0, 0.5).set_dpi(40.0);
        for axes in fig.axes_mut() {
            axes.set_rotation(Some(Rotation {
                period: 2.0,
                frames: 4,
            }));
        }
        let animated = fig.to_avif().unwrap();
        assert_eq!(&animated[8..12], b"avis");
        // NOTE: Without 3D axes turning, a still image
        let mut flat = Figure::new();
        flat.set_size_inches(1.0, 0.5).set_dpi(40.0);
        flat.subplots(1, 1)[0].line(vec![0.0, 1.0], vec![1.0, 0.0]);
        assert_eq!(&flat.to_avif().unwrap()[8..12], b"avif");
    }

    #[test]
    fn keeps_ids_apart_between_figures() {
        let first = turning();
        let mut second = turning();
        second.set_facecolor(Color::BLACK);
        let start = |svg: &str| values(svg, "id")[0].split('-').next().unwrap().to_string();
        let svg = first.to_svg();
        assert_eq!(first.to_svg(), svg, "the same every time");
        assert_ne!(start(&svg), start(&second.to_svg()));
    }

    #[test]
    fn clones_apart_from_the_original() {
        let mut original = Figure::new();
        original.subplots(1, 1)[0].line(vec![0.0, 1.0], vec![0.0, 1.0]);
        let copy = original.clone();
        original.axes_mut()[0].line(vec![0.0, 1.0], vec![1.0, 0.0]);
        assert_ne!(original.to_svg(), copy.to_svg());
        assert_eq!(copy.axes()[0].artists().count(), 1);
    }

    #[test]
    fn sizes_drawings_by_their_extent() {
        let mut drawing = Drawing::centimeters();
        let mut path = DrawPath::new();
        path.move_to((0.0, 0.0))
            .line_to((2.54, 1.27))
            .stroke(Stroke {
                width: 0.0,
                ..Stroke::default()
            });
        drawing.add_path(path);
        let fig = Figure::from_drawing(drawing, 36.0);
        let (w, h) = fig.size_inches();
        assert!((w - 2.0).abs() < 1e-12 && (h - 1.5).abs() < 1e-12);
        let svg = fig.to_svg();
        // NOTE: Half an inch of padding at 100 dpi, and y pointing down
        assert!(svg.contains(r#"d="M50 100L150 50""#), "{svg}");
    }
}
