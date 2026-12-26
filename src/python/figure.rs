//! `Figure`, and how figures are previewed in Jupyter.

use std::path::PathBuf;
use std::str::FromStr;
use std::sync::Mutex;

use pyo3::exceptions::{PyOSError, PyRuntimeError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::{PyBytes, PyDict};

use crate::axes::Axes;
use crate::error::Error;
use crate::figure::{Figure, SubplotLayout};
use crate::saver::ImageFormat;

use super::args::{parse, style_label, ColorArg, TextArg};
use super::artists::{
    ArtistRef, PyBar3D, PyColorbar, PyContour, PyContour3D, PyHeatmap, PyHeatmap3D, PyHistogram3D,
    PyQuiver, PyQuiver3D, PyScatter, PyStreamplot, PyStreamplot3D, PySurface,
};
use super::axes::PyAxes;

/// An artist whose colors a colorbar can show.
#[derive(FromPyObject)]
enum Mappable<'py> {
    Scatter(PyRef<'py, PyScatter>),
    Bar3D(PyRef<'py, PyBar3D>),
    Contour(PyRef<'py, PyContour>),
    Contour3D(PyRef<'py, PyContour3D>),
    Heatmap(PyRef<'py, PyHeatmap>),
    Heatmap3D(PyRef<'py, PyHeatmap3D>),
    Histogram3D(PyRef<'py, PyHistogram3D>),
    Surface(PyRef<'py, PySurface>),
    Quiver(PyRef<'py, PyQuiver>),
    Quiver3D(PyRef<'py, PyQuiver3D>),
    Streamplot(PyRef<'py, PyStreamplot>),
    Streamplot3D(PyRef<'py, PyStreamplot3D>),
}

impl Mappable<'_> {
    fn at(&self) -> &ArtistRef {
        match self {
            Mappable::Scatter(scatter) => &scatter.at,
            Mappable::Bar3D(bars) => &bars.at,
            Mappable::Contour(contour) => &contour.at,
            Mappable::Contour3D(contour) => &contour.at,
            Mappable::Heatmap(heatmap) => &heatmap.at,
            Mappable::Heatmap3D(heatmap) => &heatmap.at,
            Mappable::Histogram3D(histogram) => &histogram.at,
            Mappable::Surface(surface) => &surface.at,
            Mappable::Quiver(quiver) => &quiver.at,
            Mappable::Quiver3D(quiver) => &quiver.at,
            Mappable::Streamplot(streamplot) => &streamplot.at,
            Mappable::Streamplot3D(streamplot) => &streamplot.at,
        }
    }
}

/// A figure: the whole image, holding one or more axes in a grid.
#[pyclass(name = "Figure", module = "sakz")]
pub struct PyFigure {
    pub(super) inner: Figure,
    /// Counts the calls to `subplots`, which replace the axes, so that handles
    /// to removed axes can tell.
    pub(super) generation: u64,
}

impl PyFigure {
    fn axes_handle(slf: &Bound<'_, Self>, index: usize) -> PyAxes {
        PyAxes {
            figure: slf.clone().unbind(),
            generation: slf.borrow().generation,
            index,
        }
    }
}

#[pymethods]
impl PyFigure {
    #[new]
    #[pyo3(signature = (size=None, dpi=None, facecolor=None))]
    fn new(
        size: Option<(f64, f64)>,
        dpi: Option<f64>,
        facecolor: Option<ColorArg>,
    ) -> PyResult<Self> {
        let mut inner = Figure::new();
        if let Some((width, height)) = size {
            check_size(width, height)?;
            inner.set_size_inches(width, height);
        }
        if let Some(dpi) = dpi {
            check_dpi(dpi)?;
            inner.set_dpi(dpi);
        }
        if let Some(color) = facecolor {
            inner.set_facecolor(color.to_color()?);
        }
        Ok(Self {
            inner,
            generation: 0,
        })
    }

    /// Replace the axes with a grid of `rows` x `columns` new axes. Returns
    /// a single Axes for a 1 x 1 grid, a list for a single row or column, and
    /// a list of rows otherwise; with `squeeze=False`, always a list of rows.
    #[pyo3(signature = (rows=1, columns=1, *, squeeze=true))]
    fn subplots(
        slf: &Bound<'_, Self>,
        rows: usize,
        columns: usize,
        squeeze: bool,
    ) -> PyResult<Py<PyAny>> {
        if rows == 0 || columns == 0 {
            return Err(PyValueError::new_err("rows and columns must be positive"));
        }
        {
            let mut fig = slf.borrow_mut();
            fig.inner.subplots(rows, columns);
            fig.generation += 1;
        }
        let py = slf.py();
        let mut grid: Vec<Vec<PyAxes>> = (0..rows)
            .map(|row| {
                (0..columns)
                    .map(|column| Self::axes_handle(slf, row * columns + column))
                    .collect()
            })
            .collect();
        let result = match (squeeze, rows, columns) {
            (true, 1, 1) => grid.remove(0).remove(0).into_pyobject(py)?.into_any(),
            (true, 1, _) => grid.remove(0).into_pyobject(py)?.into_any(),
            (true, _, 1) => grid
                .into_iter()
                .flatten()
                .collect::<Vec<_>>()
                .into_pyobject(py)?
                .into_any(),
            _ => grid.into_pyobject(py)?.into_any(),
        };
        Ok(result.unbind())
    }

    /// All axes, in row-major order.
    #[getter]
    fn axes(slf: &Bound<'_, Self>) -> Vec<PyAxes> {
        let n = slf.borrow().inner.axes().len();
        (0..n).map(|i| Self::axes_handle(slf, i)).collect()
    }

    /// Figure size in inches, as `set_size_inches(width, height)` or
    /// `set_size_inches((width, height))`.
    #[pyo3(signature = (width, height=None))]
    fn set_size_inches(&mut self, width: &Bound<'_, PyAny>, height: Option<f64>) -> PyResult<()> {
        let (width, height) = match height {
            Some(height) => (width.extract::<f64>()?, height),
            None => width.extract::<(f64, f64)>()?,
        };
        check_size(width, height)?;
        self.inner.set_size_inches(width, height);
        Ok(())
    }

    fn get_size_inches(&self) -> (f64, f64) {
        self.inner.size_inches()
    }

    #[getter]
    fn get_dpi(&self) -> f64 {
        self.inner.dpi()
    }

    #[setter]
    fn set_dpi(&mut self, dpi: f64) -> PyResult<()> {
        check_dpi(dpi)?;
        self.inner.set_dpi(dpi);
        Ok(())
    }

    fn set_facecolor(&mut self, color: ColorArg) -> PyResult<()> {
        self.inner.set_facecolor(color.to_color()?);
        Ok(())
    }

    /// A title above all axes.
    #[pyo3(signature = (text, *, fontsize=None, color=None, fontweight=None))]
    fn set_title(
        &mut self,
        text: TextArg,
        fontsize: Option<f64>,
        color: Option<ColorArg>,
        fontweight: Option<&str>,
    ) -> PyResult<()> {
        style_label(self.inner.set_title(text.0), fontsize, color, fontweight)
    }

    /// Position of the subplot grid, as fractions of the figure size.
    #[pyo3(signature = (left=None, bottom=None, right=None, top=None, column_spacing=None, row_spacing=None))]
    fn subplots_adjust(
        &mut self,
        left: Option<f64>,
        bottom: Option<f64>,
        right: Option<f64>,
        top: Option<f64>,
        column_spacing: Option<f64>,
        row_spacing: Option<f64>,
    ) -> PyResult<()> {
        let old = self.inner.subplot_layout();
        let params = SubplotLayout {
            left: left.unwrap_or(old.left),
            bottom: bottom.unwrap_or(old.bottom),
            right: right.unwrap_or(old.right),
            top: top.unwrap_or(old.top),
            column_spacing: column_spacing.unwrap_or(old.column_spacing),
            row_spacing: row_spacing.unwrap_or(old.row_spacing),
        };
        if params.left >= params.right || params.bottom >= params.top {
            return Err(PyValueError::new_err(
                "left must be less than right, and bottom less than top",
            ));
        }
        self.inner.subplots_adjust(params);
        Ok(())
    }

    /// Show a colorbar for the colors `mappable` maps its values to, beside
    /// its axes.
    #[pyo3(signature = (mappable, *, label=None))]
    fn colorbar(
        slf: &Bound<'_, Self>,
        mappable: Mappable<'_>,
        label: Option<TextArg>,
    ) -> PyResult<PyColorbar> {
        let at = mappable.at();
        if !at.figure.is(slf) {
            return Err(PyValueError::new_err("the artist is in another figure"));
        }
        let handle = PyColorbar {
            figure: slf.clone().unbind(),
            generation: at.generation,
            axes: at.axes,
        };
        let mut fig = slf.borrow_mut();
        let axes = fig.axes_mut(at.generation, at.axes)?;
        let has_values = axes
            .artists()
            .nth(at.artist)
            .is_some_and(|a| a.color_mapping().is_some());
        if !has_values {
            let hint = match mappable {
                Mappable::Scatter(_) => {
                    "the scatter plot has no values to map to colors; give it 'values'"
                }
                Mappable::Bar3D(_) | Mappable::Histogram3D(_) => {
                    "the bars are not colored by height; give them a 'colormap'"
                }
                Mappable::Surface(_) => "the faces are in one color; give them a 'colormap'",
                Mappable::Contour(_) | Mappable::Contour3D(_) => {
                    "the levels are in one color; give them a 'colormap'"
                }
                Mappable::Quiver(_)
                | Mappable::Quiver3D(_)
                | Mappable::Streamplot(_)
                | Mappable::Streamplot3D(_) => {
                    "the vectors are in one color; give them 'values' or a 'colormap'"
                }
                Mappable::Heatmap(_) | Mappable::Heatmap3D(_) => {
                    unreachable!("heatmaps always map their values to colors")
                }
            };
            return Err(PyValueError::new_err(hint));
        }
        let colorbar = axes.colorbar(at.artist);
        if let Some(label) = label {
            colorbar.set_label(label.0);
        }
        Ok(handle)
    }

    /// Save the figure to a path, or write it to a binary file object.
    ///
    /// The format is `format` if given, else the extension of the path, else
    /// PNG for file objects. One of `svg`, `png`, `jpg`/`jpeg`, `webp`, `avif`, `pdf`.
    #[pyo3(signature = (file, *, format=None))]
    fn save(&self, py: Python<'_>, file: &Bound<'_, PyAny>, format: Option<&str>) -> PyResult<()> {
        let format = format.map(parse::<ImageFormat>).transpose()?;
        if let Ok(path) = file.extract::<PathBuf>() {
            let format = match format {
                Some(format) => format,
                None => ImageFormat::from_path(&path)?,
            };
            let fig = &self.inner;
            return py.detach(|| fig.save_as(&path, format)).map_err(Into::into);
        }
        if file.hasattr("write")? {
            let fig = &self.inner;
            let bytes = py.detach(|| fig.to_bytes(format.unwrap_or(ImageFormat::Png)))?;
            file.call_method1("write", (PyBytes::new(py, &bytes),))?;
            return Ok(());
        }
        Err(PyOSError::new_err(
            "'file' must be a path or a binary file object",
        ))
    }

    /// The figure as an SVG document.
    fn to_svg(&self, py: Python<'_>) -> String {
        let fig = &self.inner;
        py.detach(|| fig.to_svg())
    }

    /// Shows the figure in Jupyter, as SVG or PNG; see `sakz.preview_format`.
    #[pyo3(signature = (include=None, exclude=None))]
    fn _repr_mimebundle_<'py>(
        &self,
        py: Python<'py>,
        include: Option<&Bound<'py, PyAny>>,
        exclude: Option<&Bound<'py, PyAny>>,
    ) -> PyResult<Bound<'py, PyDict>> {
        let allowed = |mime: &str| -> PyResult<bool> {
            let included = include.map_or(Ok(true), |i| i.contains(mime))?;
            let excluded = exclude.map_or(Ok(false), |e| e.contains(mime))?;
            Ok(included && !excluded)
        };
        let (svg_allowed, png_allowed) = (allowed(SVG_MIME)?, allowed(PNG_MIME)?);
        let preview = *PREVIEW.lock().unwrap_or_else(|e| e.into_inner());

        let fig = &self.inner;
        let bundle = PyDict::new(py);
        if !svg_allowed && !png_allowed {
            return Ok(bundle);
        }
        let svg = match preview.format {
            PreviewFormat::Png if png_allowed => None,
            _ if !svg_allowed => None,
            _ => Some(py.detach(|| fig.to_svg())),
        };
        // NOTE: In auto mode, the SVG is dropped for PNG when it is too large
        let svg = svg.filter(|svg| {
            !matches!(preview.format, PreviewFormat::Auto)
                || svg.len() <= preview.max_svg_bytes
                || !png_allowed
        });
        match svg {
            Some(svg) => bundle.set_item(SVG_MIME, svg)?,
            None => {
                let png = py.detach(|| fig.to_bytes(ImageFormat::Png))?;
                bundle.set_item(PNG_MIME, PyBytes::new(py, &png))?;
            }
        }
        Ok(bundle)
    }

    fn __repr__(&self) -> String {
        let (w, h) = self.inner.size_pixels();
        format!(
            "<Figure size {w}x{h} with {} Axes>",
            self.inner.axes().len()
        )
    }
}

impl PyFigure {
    pub(super) fn axes_mut(&mut self, generation: u64, index: usize) -> PyResult<&mut Axes> {
        if generation != self.generation {
            return Err(PyRuntimeError::new_err(
                "these axes were removed from the figure by a later call to subplots",
            ));
        }
        Ok(&mut self.inner.axes_mut()[index])
    }
}

fn check_size(width: f64, height: f64) -> PyResult<()> {
    if width > 0.0 && height > 0.0 && width.is_finite() && height.is_finite() {
        Ok(())
    } else {
        Err(PyValueError::new_err(format!(
            "figure size must be positive, got {width} x {height}"
        )))
    }
}

pub(super) fn check_dpi(dpi: f64) -> PyResult<()> {
    if dpi > 0.0 && dpi.is_finite() {
        Ok(())
    } else {
        Err(PyValueError::new_err(format!(
            "dpi must be positive, got {dpi}"
        )))
    }
}

const SVG_MIME: &str = "image/svg+xml";

const PNG_MIME: &str = "image/png";

/// The format figures are shown in, in Jupyter.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PreviewFormat {
    /// SVG, unless it is larger than `max_svg_bytes`; then PNG.
    Auto,
    Svg,
    Png,
}

impl FromStr for PreviewFormat {
    type Err = Error;

    fn from_str(s: &str) -> Result<Self, Error> {
        match s {
            "auto" => Ok(PreviewFormat::Auto),
            "svg" => Ok(PreviewFormat::Svg),
            "png" => Ok(PreviewFormat::Png),
            _ => Err(Error::InvalidArgument(format!(
                "'{s}' is not a valid preview format; use 'auto', 'svg' or 'png'"
            ))),
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct Preview {
    pub(super) format: PreviewFormat,
    max_svg_bytes: usize,
}

/// Large SVG makes notebooks slow to open and save.
const DEFAULT_MAX_SVG_BYTES: usize = 1_000_000;

static PREVIEW: Mutex<Preview> = Mutex::new(Preview {
    format: PreviewFormat::Auto,
    max_svg_bytes: DEFAULT_MAX_SVG_BYTES,
});

/// Choose the format figures are shown in, in Jupyter: `'svg'`, `'png'`, or
/// `'auto'` for SVG unless it is larger than `max_svg_bytes` (default 1 MB).
/// PNG shows 3D axes still.
#[pyfunction]
#[pyo3(signature = (format="auto", *, max_svg_bytes=DEFAULT_MAX_SVG_BYTES))]
pub(super) fn preview_format(format: &str, max_svg_bytes: usize) -> PyResult<()> {
    let format = parse::<PreviewFormat>(format)?;
    *PREVIEW.lock().unwrap_or_else(|e| e.into_inner()) = Preview {
        format,
        max_svg_bytes,
    };
    Ok(())
}
