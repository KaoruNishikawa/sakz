//! The top level container: a canvas holding a grid of axes.

use std::path::Path;
use std::sync::{Arc, OnceLock};

use svg::node::element::Rectangle;
use svg::Document;

use crate::axes::Axes;
use crate::error::{Error, Result};
use crate::saver::{self, ImageFormat};
use crate::style::Color;
use crate::text::{self, HAlign, Label, Placement, RichText, VAlign};
use crate::transform::Rect;

/// Positions of the subplot grid, as fractions of the figure size, same as
/// matplotlib's `subplotpars`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SubplotParams {
    pub left: f64,
    pub right: f64,
    pub bottom: f64,
    pub top: f64,
    /// Horizontal space between subplots, as a fraction of the average width.
    pub wspace: f64,
    /// Vertical space between subplots, as a fraction of the average height.
    pub hspace: f64,
}

impl Default for SubplotParams {
    fn default() -> Self {
        Self {
            left: 0.125,
            right: 0.9,
            bottom: 0.11,
            top: 0.88,
            wspace: 0.2,
            hspace: 0.2,
        }
    }
}

/// A figure: the whole image, holding one or more [`Axes`] in a grid.
///
/// ```no_run
/// let mut fig = sakz::Figure::new();
/// fig.gca().scatter(vec![1.0, 2.0, 3.0], vec![2.0, 4.0, 1.0]);
/// fig.save("scatter.png").unwrap();
/// ```
pub struct Figure {
    figsize: (f64, f64),
    dpi: f64,
    facecolor: Color,
    subplotpars: SubplotParams,
    suptitle: Option<Label>,
    grid: (usize, usize),
    axes: Vec<Axes>,
}

impl Default for Figure {
    fn default() -> Self {
        Self {
            figsize: (6.4, 4.8),
            dpi: 100.0,
            facecolor: Color::WHITE,
            subplotpars: SubplotParams::default(),
            suptitle: None,
            grid: (0, 0),
            axes: Vec::new(),
        }
    }
}

impl Figure {
    /// A 6.4 x 4.8 inch figure at 100 dpi, with no axes.
    pub fn new() -> Self {
        Self::default()
    }

    /// Figure size in inches. The image is `size * dpi` pixels.
    pub fn set_size_inches(&mut self, width: f64, height: f64) -> &mut Self {
        self.figsize = (width, height);
        self
    }

    /// Pixels per inch. Changes the image size, but not the layout.
    pub fn set_dpi(&mut self, dpi: f64) -> &mut Self {
        self.dpi = dpi;
        self
    }

    /// Figure size in inches.
    pub fn size_inches(&self) -> (f64, f64) {
        self.figsize
    }

    pub fn dpi(&self) -> f64 {
        self.dpi
    }

    pub fn set_facecolor(&mut self, color: impl Into<Color>) -> &mut Self {
        self.facecolor = color.into();
        self
    }

    /// A title for the whole figure, returned to change its style.
    pub fn suptitle(&mut self, text: impl Into<RichText>) -> &mut Label {
        self.suptitle.insert(Label::new(text, 12.0))
    }

    pub fn subplotpars(&self) -> SubplotParams {
        self.subplotpars
    }

    pub fn subplots_adjust(&mut self, params: SubplotParams) -> &mut Self {
        self.subplotpars = params;
        self
    }

    /// Image size in pixels.
    pub fn size_px(&self) -> (u32, u32) {
        (
            (self.figsize.0 * self.dpi).round() as u32,
            (self.figsize.1 * self.dpi).round() as u32,
        )
    }

    /// Replace the axes with a grid of `nrows` x `ncols` new axes, and return
    /// them in row-major order.
    pub fn subplots(&mut self, nrows: usize, ncols: usize) -> &mut [Axes] {
        assert!(nrows > 0 && ncols > 0, "nrows and ncols must be positive");
        self.grid = (nrows, ncols);
        self.axes = (0..nrows * ncols).map(|_| Axes::new()).collect();
        &mut self.axes
    }

    /// The current axes: the first one, created if the figure has none.
    pub fn gca(&mut self) -> &mut Axes {
        if self.axes.is_empty() {
            self.subplots(1, 1);
        }
        &mut self.axes[0]
    }

    pub fn axes(&self) -> &[Axes] {
        &self.axes
    }

    pub fn axes_mut(&mut self) -> &mut [Axes] {
        &mut self.axes
    }

    /// Pixel rectangle of the `index`-th cell of the subplot grid.
    fn subplot_rect(&self, index: usize) -> Rect {
        let (nrows, ncols) = self.grid;
        let (w, h) = (self.figsize.0 * self.dpi, self.figsize.1 * self.dpi);
        let p = &self.subplotpars;

        let total_w = (p.right - p.left) * w;
        let total_h = (p.top - p.bottom) * h;
        // NOTE: Same as matplotlib's GridSpec: n cells and n - 1 gaps, where a
        // gap is `wspace` times a cell
        let cell_w = total_w / (ncols as f64 + p.wspace * (ncols as f64 - 1.0));
        let cell_h = total_h / (nrows as f64 + p.hspace * (nrows as f64 - 1.0));
        let (row, col) = (index / ncols, index % ncols);

        Rect::new(
            p.left * w + col as f64 * cell_w * (1.0 + p.wspace),
            (1.0 - p.top) * h + row as f64 * cell_h * (1.0 + p.hspace),
            cell_w,
            cell_h,
        )
    }

    /// The figure as an SVG document.
    pub fn to_svg(&self) -> String {
        let (w, h) = (self.figsize.0 * self.dpi, self.figsize.1 * self.dpi);
        let mut doc = Document::new()
            .set("width", w)
            .set("height", h)
            .set("viewBox", (0, 0, w, h))
            .add(
                Rectangle::new()
                    .set("width", w)
                    .set("height", h)
                    .set("fill", self.facecolor.to_hex_rgb())
                    .set("fill-opacity", self.facecolor.a),
            );
        for (i, axes) in self.axes.iter().enumerate() {
            doc = doc.add(axes.render(self.subplot_rect(i), self.dpi, &format!("axes{i}")));
        }
        if let Some(title) = &self.suptitle {
            let at = Placement::new(w / 2.0, 0.02 * h, HAlign::Center, VAlign::Top);
            let size = title.style.fontsize * self.dpi / 72.0;
            doc = doc.add(text::draw(
                &title.text,
                size,
                title.style.color,
                title.style.bold,
                at,
            ));
        }
        doc.to_string()
    }

    /// The figure as non-premultiplied RGBA pixels, row by row.
    pub fn to_rgba(&self) -> Result<Vec<u8>> {
        self.rasterize(&self.to_svg())
    }

    /// PNG of `svg`, which must be this figure's [`Figure::to_svg`]; saves
    /// drawing the figure again when the SVG is at hand.
    pub(crate) fn svg_to_png(&self, svg: &str) -> Result<Vec<u8>> {
        let (width, height) = self.size_px();
        saver::encode_png(&self.rasterize(svg)?, width, height)
    }

    fn rasterize(&self, svg: &str) -> Result<Vec<u8>> {
        let (width, height) = self.size_px();
        let options = usvg::Options {
            fontdb: system_fonts(),
            ..Default::default()
        };
        let tree =
            usvg::Tree::from_str(svg, &options).map_err(|err| Error::Render(err.to_string()))?;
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

    /// The figure encoded in the given format.
    pub fn to_bytes(&self, format: ImageFormat) -> Result<Vec<u8>> {
        let (width, height) = self.size_px();
        match format {
            ImageFormat::Svg => Ok(self.to_svg().into_bytes()),
            ImageFormat::Png => saver::encode_png(&self.to_rgba()?, width, height),
            ImageFormat::Jpeg => saver::encode_jpeg(&self.to_rgba()?, width, height),
            ImageFormat::WebP => saver::encode_webp(&self.to_rgba()?, width, height),
            ImageFormat::Pdf => saver::encode_pdf(&self.to_svg()),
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

/// System fonts, loaded once: loading them takes a while.
fn system_fonts() -> Arc<usvg::fontdb::Database> {
    static FONTS: OnceLock<Arc<usvg::fontdb::Database>> = OnceLock::new();
    FONTS
        .get_or_init(|| {
            let mut db = usvg::fontdb::Database::new();
            db.load_system_fonts();
            Arc::new(db)
        })
        .clone()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lays_out_single_axes_like_matplotlib() {
        let mut fig = Figure::new();
        fig.gca();
        let rect = fig.subplot_rect(0);
        assert!((rect.x - 80.0).abs() < 1e-9);
        assert!((rect.y - 57.6).abs() < 1e-9);
        assert!((rect.width - 496.0).abs() < 1e-9);
        assert!((rect.height - 369.6).abs() < 1e-9);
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
        fig.gca().scatter(vec![0.0, 1.0], vec![0.0, 1.0]);
        assert_eq!(fig.to_rgba().unwrap().len(), 100 * 50 * 4);
    }
}
