//! Python bindings, built with the `python` feature into `sakz._sakz`.
//!
//! The classes mirror matplotlib's: a [`PyFigure`] owns the Rust [`Figure`],
//! and [`PyAxes`], [`PyLine`], [`PyScatter`], [`PyBar`], [`PyBar3D`] and
//! [`PyColorbar`] are handles that point into it. [`PyDrawing`] holds the paths and nodes behind `sakz.tikz.Canvas`. Arguments are checked here, so that invalid input raises a Python
//! exception instead of reaching a panicking Rust setter.

use std::path::PathBuf;
use std::str::FromStr;
use std::sync::Mutex;

use pyo3::exceptions::{PyOSError, PyRuntimeError, PyTypeError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::{PyBytes, PyDict, PyMemoryView, PyString, PyTuple};

use crate::artists::drawing::{Anchor, Arrows, DrawPath, Node, NodeShape, Segment, Stroke};
use crate::artists::Drawing;
use crate::axes::{Aspect, Axes};
use crate::axis::Axis;
use crate::error::Error;
use crate::figure::{Figure, SubplotParams};
use crate::legend::LegendLoc;
use crate::projection::Rotation;
use crate::saver::ImageFormat;
use crate::style::{Color, Colormap, Dash, LineFormat, Marker, Norm};
use crate::text::{Label, RichText};
use crate::transform::Scale;
use crate::{Artist, Bar, Bar3D, BarOrientation, EdgeColor, Line, Scatter};

impl From<Error> for PyErr {
    fn from(err: Error) -> Self {
        match err {
            Error::Io(err) => err.into(),
            Error::UnsupportedFormat(_) | Error::InvalidArgument(_) => {
                PyValueError::new_err(err.to_string())
            }
            Error::Render(_) => PyRuntimeError::new_err(err.to_string()),
        }
    }
}

fn parse<T: std::str::FromStr<Err = Error>>(s: &str) -> PyResult<T> {
    Ok(s.parse()?)
}

/// A color: a name or hex string, or an RGB(A) sequence of values in `0..=1`.
#[derive(FromPyObject)]
enum ColorArg {
    Spec(String),
    Rgb([f64; 3]),
    Rgba([f64; 4]),
}

impl ColorArg {
    fn to_color(&self) -> PyResult<Color> {
        let check = |values: &[f64]| {
            if values.iter().all(|v| (0.0..=1.0).contains(v)) {
                Ok(())
            } else {
                Err(PyValueError::new_err(format!(
                    "RGBA values must be within 0..1, got {values:?}"
                )))
            }
        };
        match self {
            ColorArg::Spec(spec) => Ok(Color::parse(spec)?),
            ColorArg::Rgb(c @ [r, g, b]) => check(c).map(|_| Color::rgb(*r, *g, *b)),
            ColorArg::Rgba(c @ [r, g, b, a]) => check(c).map(|_| Color::rgba(*r, *g, *b, *a)),
        }
    }
}

fn colors(args: &[ColorArg]) -> PyResult<Vec<Color>> {
    args.iter().map(ColorArg::to_color).collect()
}

/// Text, with math between dollar signs that must typeset: invalid math
/// raises `ValueError`, as in matplotlib.
struct TextArg(String);

impl<'py> FromPyObject<'_, 'py> for TextArg {
    type Error = PyErr;

    fn extract(obj: Borrowed<'_, 'py, PyAny>) -> PyResult<Self> {
        let text: String = obj.extract()?;
        RichText::parse(text.as_str())?;
        Ok(TextArg(text))
    }
}

fn texts(args: Vec<TextArg>) -> Vec<String> {
    args.into_iter().map(|t| t.0).collect()
}

/// A sequence of numbers.
///
/// Arrays such as numpy's are read through the buffer protocol: float64
/// arrays are copied in one go, and others converted by Python in C. Reading
/// them number by number would make a Python object for each.
struct Floats(Vec<f64>);

impl<'py> FromPyObject<'_, 'py> for Floats {
    type Error = PyErr;

    fn extract(obj: Borrowed<'_, 'py, PyAny>) -> PyResult<Self> {
        let Ok(view) = PyMemoryView::from(&obj) else {
            return Ok(Floats(obj.extract()?));
        };
        if view.getattr("ndim")?.extract::<usize>()? != 1 {
            return Err(PyValueError::new_err("expected a 1-dimensional array"));
        }
        let format = view.getattr("format")?.extract::<String>()?;
        // NOTE: numpy gives the byte order explicitly, as "<d" on little-endian machines
        let native = if cfg!(target_endian = "little") {
            "<d"
        } else {
            ">d"
        };
        if !matches!(format.as_str(), "d" | "@d" | "=d") && format != native {
            // NOTE: memoryview cannot convert some formats, such as
            // non-native byte orders, which are then read number by number
            let values = match view.call_method0("tolist") {
                Ok(list) => list.extract()?,
                Err(_) => obj.extract()?,
            };
            return Ok(Floats(values));
        }
        let bytes = view.call_method0("tobytes")?;
        let values = bytes
            .cast::<PyBytes>()?
            .as_bytes()
            .as_chunks::<8>()
            .0
            .iter()
            .map(|b| f64::from_ne_bytes(*b))
            .collect();
        Ok(Floats(values))
    }
}

/// One number, or one for each item, as matplotlib's `s` or `bottom`.
#[derive(FromPyObject)]
enum NumberArg {
    One(f64),
    Many(Floats),
}

/// `xlim` arguments: matplotlib accepts `set_xlim(left, right)` and
/// `set_xlim((left, right))`.
#[derive(FromPyObject)]
enum LimArg {
    Pair((Option<f64>, Option<f64>)),
    Value(f64),
}

fn limits(left: Option<LimArg>, right: Option<f64>) -> PyResult<(Option<f64>, Option<f64>)> {
    match (left, right) {
        (Some(LimArg::Pair(_)), Some(_)) => Err(PyValueError::new_err(
            "give the limits either as a (left, right) pair or as two arguments, not both",
        )),
        (Some(LimArg::Pair(pair)), None) => Ok(pair),
        (Some(LimArg::Value(left)), right) => Ok((Some(left), right)),
        (None, right) => Ok((None, right)),
    }
}

#[derive(FromPyObject)]
enum AspectArg {
    Ratio(f64),
    Name(String),
}

/// Apply matplotlib's text keyword arguments to a label.
fn style_label(
    label: &mut Label,
    fontsize: Option<f64>,
    color: Option<ColorArg>,
    fontweight: Option<&str>,
) -> PyResult<()> {
    if let Some(size) = fontsize {
        label.fontsize(size);
    }
    if let Some(color) = color {
        label.color(color.to_color()?);
    }
    match fontweight {
        None => {}
        Some("normal") => {
            label.bold(false);
        }
        Some("bold") => {
            label.bold(true);
        }
        Some(other) => {
            return Err(PyValueError::new_err(format!(
                "'{other}' is not a supported fontweight; use 'normal' or 'bold'"
            )))
        }
    }
    Ok(())
}

/// A per-point argument must have one value, or one value for each point.
fn check_len(name: &str, len: usize, n: usize) -> PyResult<()> {
    if len == 1 || len == n {
        Ok(())
    } else {
        Err(PyValueError::new_err(format!(
            "'{name}' must have 1 or {n} elements, got {len}"
        )))
    }
}

/// How matplotlib's `c` is read, given the number of points `n`.
enum FaceArg {
    Single(Color),
    PerPoint(Vec<Color>),
    Values(Vec<f64>),
}

fn face_arg(c: &Bound<'_, PyAny>, n: usize) -> PyResult<FaceArg> {
    if let Ok(spec) = c.extract::<String>() {
        return Ok(FaceArg::Single(Color::parse(&spec)?));
    }
    // NOTE: As in matplotlib, numbers are values to colormap when there is one
    // for each point, even if there are 3 or 4 of them, and an RGB(A) color
    // otherwise.
    if let Ok(Floats(values)) = c.extract::<Floats>() {
        if values.len() == n {
            return Ok(FaceArg::Values(values));
        }
        if let Ok(color) = c.extract::<ColorArg>() {
            return Ok(FaceArg::Single(color.to_color()?));
        }
        return Err(PyValueError::new_err(format!(
            "'c' has {} values, but there are {n} points",
            values.len()
        )));
    }
    if let Ok(args) = c.extract::<Vec<ColorArg>>() {
        check_len("c", args.len(), n)?;
        return Ok(FaceArg::PerPoint(colors(&args)?));
    }
    Err(PyValueError::new_err(
        "'c' must be a color, a sequence of colors, or a sequence of numbers",
    ))
}

fn edge_arg(edgecolors: &Bound<'_, PyAny>, n: usize) -> PyResult<EdgeColor> {
    if let Ok(spec) = edgecolors.extract::<String>() {
        return Ok(match spec.as_str() {
            "face" => EdgeColor::Face,
            "none" => EdgeColor::None,
            _ => EdgeColor::Single(Color::parse(&spec)?),
        });
    }
    if let Ok(color) = edgecolors.extract::<ColorArg>() {
        return Ok(EdgeColor::Single(color.to_color()?));
    }
    if let Ok(args) = edgecolors.extract::<Vec<ColorArg>>() {
        check_len("edgecolors", args.len(), n)?;
        return Ok(EdgeColor::PerPoint(colors(&args)?));
    }
    Err(PyValueError::new_err(
        "'edgecolors' must be 'face', 'none', a color, or a sequence of colors",
    ))
}

/// One color, or a color for each item.
#[derive(FromPyObject)]
enum ColorsArg {
    One(ColorArg),
    Many(Vec<ColorArg>),
}

/// Positions of bars: numbers, or names of categories, placed on the axis
/// with `Axis::category_positions`.
#[derive(FromPyObject)]
enum PositionsArg {
    Values(Floats),
    Names(Vec<String>),
}

impl PositionsArg {
    fn len(&self) -> usize {
        match self {
            PositionsArg::Values(Floats(values)) => values.len(),
            PositionsArg::Names(names) => names.len(),
        }
    }

    /// The positions on `axis`, adding the names not yet on it.
    fn on(self, axis: &mut Axis) -> Vec<f64> {
        match self {
            PositionsArg::Values(Floats(values)) => values,
            PositionsArg::Names(names) => axis.category_positions(names),
        }
    }
}

/// The keyword arguments `bar` and `barh` share, checked.
struct BarArgs {
    thickness: f64,
    base: Option<NumberArg>,
    offset: f64,
    color: Option<ColorsArg>,
    edgecolor: Option<ColorArg>,
    linewidth: Option<f64>,
    alpha: Option<f64>,
    label: Option<TextArg>,
    zorder: Option<f64>,
}

/// An artist whose colors a colorbar can show.
#[derive(FromPyObject)]
enum Mappable<'py> {
    Scatter(PyRef<'py, PyScatter>),
    Bar3D(PyRef<'py, PyBar3D>),
}

impl Mappable<'_> {
    fn at(&self) -> &ArtistRef {
        match self {
            Mappable::Scatter(scatter) => &scatter.at,
            Mappable::Bar3D(bars) => &bars.at,
        }
    }
}

fn check_not_negative(name: &str, value: Option<f64>) -> PyResult<()> {
    if value.is_some_and(|v| v < 0.0) {
        return Err(PyValueError::new_err(format!(
            "{name} must not be negative"
        )));
    }
    Ok(())
}

/// A figure: the whole image, holding one or more axes in a grid.
#[pyclass(name = "Figure", module = "sakz")]
pub struct PyFigure {
    inner: Figure,
    /// Counts the calls to `subplots`, which replace the axes, so that handles
    /// to removed axes can tell.
    generation: u64,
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
    #[pyo3(signature = (figsize=None, dpi=None, facecolor=None))]
    fn new(
        figsize: Option<(f64, f64)>,
        dpi: Option<f64>,
        facecolor: Option<ColorArg>,
    ) -> PyResult<Self> {
        let mut inner = Figure::new();
        if let Some((width, height)) = figsize {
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

    /// Replace the axes with an `nrows` x `ncols` grid of new axes. Returns
    /// a single Axes for a 1 x 1 grid, a list for a single row or column, and
    /// a list of rows otherwise; with `squeeze=False`, always a list of rows.
    #[pyo3(signature = (nrows=1, ncols=1, *, squeeze=true))]
    fn subplots(
        slf: &Bound<'_, Self>,
        nrows: usize,
        ncols: usize,
        squeeze: bool,
    ) -> PyResult<Py<PyAny>> {
        if nrows == 0 || ncols == 0 {
            return Err(PyValueError::new_err("nrows and ncols must be positive"));
        }
        {
            let mut fig = slf.borrow_mut();
            fig.inner.subplots(nrows, ncols);
            fig.generation += 1;
        }
        let py = slf.py();
        let mut rows: Vec<Vec<PyAxes>> = (0..nrows)
            .map(|row| {
                (0..ncols)
                    .map(|col| Self::axes_handle(slf, row * ncols + col))
                    .collect()
            })
            .collect();
        let result = match (squeeze, nrows, ncols) {
            (true, 1, 1) => rows.remove(0).remove(0).into_pyobject(py)?.into_any(),
            (true, 1, _) => rows.remove(0).into_pyobject(py)?.into_any(),
            (true, _, 1) => rows
                .into_iter()
                .flatten()
                .collect::<Vec<_>>()
                .into_pyobject(py)?
                .into_any(),
            _ => rows.into_pyobject(py)?.into_any(),
        };
        Ok(result.unbind())
    }

    /// All axes, in row-major order.
    #[getter]
    fn axes(slf: &Bound<'_, Self>) -> Vec<PyAxes> {
        let n = slf.borrow().inner.axes().len();
        (0..n).map(|i| Self::axes_handle(slf, i)).collect()
    }

    /// Figure size in inches, as `set_size_inches(w, h)` or `set_size_inches((w, h))`.
    #[pyo3(signature = (w, h=None))]
    fn set_size_inches(&mut self, w: &Bound<'_, PyAny>, h: Option<f64>) -> PyResult<()> {
        let (width, height) = match h {
            Some(h) => (w.extract::<f64>()?, h),
            None => w.extract::<(f64, f64)>()?,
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
    #[pyo3(signature = (t, *, fontsize=None, color=None, fontweight=None))]
    fn suptitle(
        &mut self,
        t: TextArg,
        fontsize: Option<f64>,
        color: Option<ColorArg>,
        fontweight: Option<&str>,
    ) -> PyResult<()> {
        style_label(self.inner.suptitle(t.0), fontsize, color, fontweight)
    }

    /// Position of the subplot grid, as fractions of the figure size.
    #[pyo3(signature = (left=None, bottom=None, right=None, top=None, wspace=None, hspace=None))]
    fn subplots_adjust(
        &mut self,
        left: Option<f64>,
        bottom: Option<f64>,
        right: Option<f64>,
        top: Option<f64>,
        wspace: Option<f64>,
        hspace: Option<f64>,
    ) -> PyResult<()> {
        let old = self.inner.subplotpars();
        let params = SubplotParams {
            left: left.unwrap_or(old.left),
            bottom: bottom.unwrap_or(old.bottom),
            right: right.unwrap_or(old.right),
            top: top.unwrap_or(old.top),
            wspace: wspace.unwrap_or(old.wspace),
            hspace: hspace.unwrap_or(old.hspace),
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
                    "the scatter plot has no values to map to colors; give it 'c' as numbers"
                }
                Mappable::Bar3D(_) => "the bars are not colored by height; give them a 'cmap'",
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
    /// PNG for file objects. One of `svg`, `png`, `jpg`/`jpeg`, `webp`, `pdf`.
    #[pyo3(signature = (fname, *, format=None))]
    fn savefig(
        &self,
        py: Python<'_>,
        fname: &Bound<'_, PyAny>,
        format: Option<&str>,
    ) -> PyResult<()> {
        let format = format.map(parse::<ImageFormat>).transpose()?;
        if let Ok(path) = fname.extract::<PathBuf>() {
            let format = match format {
                Some(format) => format,
                None => ImageFormat::from_path(&path)?,
            };
            let fig = &self.inner;
            return py.detach(|| fig.save_as(&path, format)).map_err(Into::into);
        }
        if fname.hasattr("write")? {
            let fig = &self.inner;
            let bytes = py.detach(|| fig.to_bytes(format.unwrap_or(ImageFormat::Png)))?;
            fname.call_method1("write", (PyBytes::new(py, &bytes),))?;
            return Ok(());
        }
        Err(PyOSError::new_err(
            "'fname' must be a path or a binary file object",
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
        let (w, h) = self.inner.size_px();
        format!(
            "<Figure size {w}x{h} with {} Axes>",
            self.inner.axes().len()
        )
    }
}

impl PyFigure {
    fn axes_mut(&mut self, generation: u64, index: usize) -> PyResult<&mut Axes> {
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

fn check_dpi(dpi: f64) -> PyResult<()> {
    if dpi > 0.0 && dpi.is_finite() {
        Ok(())
    } else {
        Err(PyValueError::new_err(format!(
            "dpi must be positive, got {dpi}"
        )))
    }
}

/// A plotting area in a figure.
#[pyclass(name = "Axes", module = "sakz")]
pub struct PyAxes {
    figure: Py<PyFigure>,
    generation: u64,
    index: usize,
}

impl PyAxes {
    /// Run `f` on the axes this handle points to.
    fn with<R>(&self, py: Python<'_>, f: impl FnOnce(&mut Axes) -> PyResult<R>) -> PyResult<R> {
        let mut fig = self.figure.bind(py).try_borrow_mut()?;
        f(fig.axes_mut(self.generation, self.index)?)
    }

    /// A reference to the artist added last to `axes`, which this handle points to.
    fn last_artist(&self, py: Python<'_>, axes: &Axes) -> ArtistRef {
        ArtistRef {
            figure: self.figure.clone_ref(py),
            generation: self.generation,
            axes: self.index,
            artist: axes.artists().count() - 1,
        }
    }
}

impl PyAxes {
    /// Add the bars of `bar` and `barh`.
    fn add_bars(
        &self,
        py: Python<'_>,
        orientation: BarOrientation,
        positions: PositionsArg,
        values: Vec<f64>,
        args: BarArgs,
    ) -> PyResult<PyBar> {
        let n = positions.len();
        if values.len() != n {
            return Err(PyValueError::new_err(format!(
                "positions and values must have the same length, got {n} and {}",
                values.len()
            )));
        }
        let (thickness_name, base_name) = match orientation {
            BarOrientation::Vertical => ("width", "bottom"),
            BarOrientation::Horizontal => ("height", "left"),
        };
        check_not_negative(thickness_name, Some(args.thickness))?;
        if let Some(NumberArg::Many(Floats(bases))) = &args.base {
            check_len(base_name, bases.len(), n)?;
        }
        let color = match args.color {
            Some(ColorsArg::One(color)) => Some(vec![color.to_color()?]),
            Some(ColorsArg::Many(colors_arg)) => {
                check_len("color", colors_arg.len(), n)?;
                Some(colors(&colors_arg)?)
            }
            None => None,
        };
        let edgecolor = args.edgecolor.map(|c| c.to_color()).transpose()?;
        check_not_negative("linewidth", args.linewidth)?;
        check_alpha(args.alpha)?;

        self.with(py, |axes| {
            let bar = match orientation {
                BarOrientation::Vertical => {
                    let x = positions.on(axes.xaxis());
                    axes.bar(x, values)
                }
                BarOrientation::Horizontal => {
                    let y = positions.on(axes.yaxis());
                    axes.barh(y, values)
                }
            };
            bar.width(args.thickness).offset(args.offset);
            match args.base {
                Some(NumberArg::One(base)) => {
                    bar.bottom(base);
                }
                Some(NumberArg::Many(Floats(bases))) => {
                    bar.bottoms(bases);
                }
                None => {}
            }
            apply(bar, color, |b, c| b.colors(c));
            apply(bar, edgecolor, Bar::edgecolor);
            apply(bar, args.linewidth, Bar::linewidth);
            apply(bar, args.alpha, Bar::alpha);
            apply(bar, args.label.map(|l| l.0), Bar::label);
            apply(bar, args.zorder, Bar::zorder);
            Ok(PyBar {
                at: self.last_artist(py, axes),
            })
        })
    }
}

fn check_alpha(alpha: Option<f64>) -> PyResult<()> {
    match alpha {
        Some(alpha) if !(0.0..=1.0).contains(&alpha) => Err(PyValueError::new_err(format!(
            "alpha must be within 0..1, got {alpha}"
        ))),
        _ => Ok(()),
    }
}

/// `animate` turns the rotation of 3D axes on or off, so it needs 3D data.
fn check_animate(animate: Option<bool>, z: Option<&[f64]>, what: &str) -> PyResult<()> {
    if animate.is_some() && z.is_none() {
        return Err(PyValueError::new_err(format!(
            "'animate' only applies to 3D {what}; give z as a third array"
        )));
    }
    Ok(())
}

fn set_animation(axes: &mut Axes, animate: Option<bool>) {
    match animate {
        Some(true) if axes.rotation().is_none() => {
            axes.set_rotation(Some(Rotation::default()));
        }
        Some(false) => {
            axes.set_rotation(None);
        }
        _ => {}
    }
}

/// A line style, where `"None"`, `"none"`, `""` and `" "` mean no line, as
/// in matplotlib.
fn parse_linestyle(linestyle: &str) -> PyResult<Option<Dash>> {
    match linestyle {
        "None" | "none" | "" | " " => Ok(None),
        _ => parse(linestyle).map(Some),
    }
}

/// A marker, where `"None"`, `"none"` and `""` mean no marker, as in matplotlib.
fn parse_marker(marker: &str) -> PyResult<Option<Marker>> {
    match marker {
        "None" | "none" | "" => Ok(None),
        _ => parse(marker).map(Some),
    }
}

/// The points of a plot, given positionally: `x`, `y` and, in 3D, `z`.
struct Data {
    x: Vec<f64>,
    y: Vec<f64>,
    z: Option<Vec<f64>>,
}

impl Data {
    /// The data of `plot`: `(y)`, `(x, y)` or `(x, y, z)`. `x` defaults to
    /// the indices of `y`.
    fn from_plot_args(args: &Bound<'_, PyTuple>) -> PyResult<Self> {
        let args: Vec<Bound<'_, PyAny>> = args.iter().collect();
        if args.iter().any(|a| a.is_instance_of::<PyString>()) {
            return Err(PyTypeError::new_err(
                "plot takes only data as positional arguments; give a format string as fmt=...",
            ));
        }
        let floats = |arg: &Bound<'_, PyAny>| arg.extract::<Floats>().map(|Floats(v)| v);
        let (x, y, z) = match args.as_slice() {
            [y] => {
                let y = floats(y)?;
                ((0..y.len()).map(|i| i as f64).collect(), y, None)
            }
            [x, y] => (floats(x)?, floats(y)?, None),
            [x, y, z] => (floats(x)?, floats(y)?, Some(floats(z)?)),
            _ => {
                return Err(PyTypeError::new_err(format!(
                    "plot takes (y), (x, y) or (x, y, z), got {} arrays; \
                     call plot once for each line",
                    args.len()
                )))
            }
        };
        Ok(Self { x, y, z })
    }

    /// Check that `y`, and `z` if given, have as many points as `x`.
    fn check_lengths(&self) -> PyResult<()> {
        let n = self.x.len();
        if self.y.len() != n {
            return Err(PyValueError::new_err(format!(
                "x and y must have the same length, got {n} and {}",
                self.y.len()
            )));
        }
        match &self.z {
            Some(z) if z.len() != n => Err(PyValueError::new_err(format!(
                "x and z must have the same length, got {n} and {}",
                z.len()
            ))),
            _ => Ok(()),
        }
    }
}

#[pymethods]
impl PyAxes {
    /// A scatter plot of `y` against `x`, or a 3D one of `(x, y, z)`.
    ///
    /// Positional arguments are the data, and keyword arguments, named as
    /// matplotlib's, how it is drawn. `c` is a color, a color for each point,
    /// or a number for each point, colored through `cmap` and `norm` between
    /// `vmin` and `vmax`.
    ///
    /// `animate` turns the SMIL rotation of 3D axes in SVG output on or off.
    /// It applies to the whole axes, as everything in them turns together;
    /// `set_rotation` sets its speed.
    #[pyo3(signature = (
        x, y, z=None, /, *, s=None, c=None, marker=None, cmap=None, norm=None,
        vmin=None, vmax=None, alpha=None, linewidths=None, edgecolors=None,
        color=None, label=None, zorder=None, animate=None,
    ))]
    #[allow(clippy::too_many_arguments)]
    fn scatter(
        &self,
        py: Python<'_>,
        x: Floats,
        y: Floats,
        z: Option<Floats>,
        s: Option<NumberArg>,
        c: Option<&Bound<'_, PyAny>>,
        marker: Option<&str>,
        cmap: Option<&str>,
        norm: Option<&str>,
        vmin: Option<f64>,
        vmax: Option<f64>,
        alpha: Option<f64>,
        linewidths: Option<f64>,
        edgecolors: Option<&Bound<'_, PyAny>>,
        color: Option<&Bound<'_, PyAny>>,
        label: Option<TextArg>,
        zorder: Option<f64>,
        animate: Option<bool>,
    ) -> PyResult<PyScatter> {
        let data = Data {
            x: x.0,
            y: y.0,
            z: z.map(|z| z.0),
        };
        let n = data.x.len();
        check_animate(animate, data.z.as_deref(), "scatter plots")?;
        data.check_lengths()?;
        let face = match (c, color) {
            (Some(_), Some(_)) => {
                return Err(PyValueError::new_err("give 'c' or 'color', not both"))
            }
            (Some(c), None) => Some(face_arg(c, n)?),
            (None, Some(color)) => match face_arg(color, n)? {
                FaceArg::Values(_) => {
                    return Err(PyValueError::new_err(
                        "'color' must be a color or a sequence of colors; give numbers as 'c'",
                    ))
                }
                face => Some(face),
            },
            (None, None) => None,
        };
        if let Some(NumberArg::Many(Floats(sizes))) = &s {
            check_len("s", sizes.len(), n)?;
        }
        check_alpha(alpha)?;
        if linewidths.is_some_and(|w| w < 0.0) {
            return Err(PyValueError::new_err("linewidths must not be negative"));
        }
        let marker = marker.map(parse::<Marker>).transpose()?;
        let cmap = cmap.map(Colormap::named).transpose()?;
        let norm = norm.map(parse::<Norm>).transpose()?;
        let edge = edgecolors.map(|e| edge_arg(e, n)).transpose()?;

        self.with(py, |axes| {
            set_animation(axes, animate);
            let scatter = match data.z {
                Some(z) => axes.scatter3d(data.x, data.y, z),
                None => axes.scatter(data.x, data.y),
            };
            match s {
                Some(NumberArg::One(size)) => {
                    scatter.size(size);
                }
                Some(NumberArg::Many(Floats(sizes))) => {
                    scatter.sizes(sizes);
                }
                None => {}
            }
            match face {
                Some(FaceArg::Single(color)) => {
                    scatter.color(color);
                }
                Some(FaceArg::PerPoint(colors)) => {
                    scatter.colors(colors);
                }
                Some(FaceArg::Values(values)) => {
                    scatter.values(values);
                }
                None => {}
            }
            apply(scatter, marker, Scatter::marker);
            apply(scatter, cmap, Scatter::cmap);
            apply(scatter, norm, Scatter::norm);
            apply(scatter, vmin, Scatter::vmin);
            apply(scatter, vmax, Scatter::vmax);
            apply(scatter, alpha, Scatter::alpha);
            apply(scatter, linewidths, Scatter::linewidth);
            apply(scatter, edge, Scatter::edgecolor);
            apply(scatter, label.map(|l| l.0), Scatter::label);
            apply(scatter, zorder, Scatter::zorder);
            Ok(PyScatter {
                at: self.last_artist(py, axes),
            })
        })
    }

    /// A line through the points `(y)`, `(x, y)` or `(x, y, z)` in 3D, where
    /// `x` defaults to the indices of `y`.
    ///
    /// Positional arguments are the data, and keyword arguments, named as
    /// matplotlib's, how it is drawn. `fmt` is a matplotlib format string
    /// such as `"r--o"`, which the other keyword arguments override. Returns
    /// a list holding the line, as matplotlib does; one call draws one line.
    /// `animate` is as for `scatter`.
    #[pyo3(signature = (
        *args, fmt=None, color=None, linestyle=None, linewidth=None, marker=None,
        markersize=None, markerfacecolor=None, markeredgecolor=None,
        markeredgewidth=None, alpha=None, label=None, zorder=None, animate=None,
    ))]
    #[allow(clippy::too_many_arguments)]
    fn plot(
        &self,
        py: Python<'_>,
        args: &Bound<'_, PyTuple>,
        fmt: Option<&str>,
        color: Option<ColorArg>,
        linestyle: Option<&str>,
        linewidth: Option<f64>,
        marker: Option<&str>,
        markersize: Option<f64>,
        markerfacecolor: Option<ColorArg>,
        markeredgecolor: Option<ColorArg>,
        markeredgewidth: Option<f64>,
        alpha: Option<f64>,
        label: Option<TextArg>,
        zorder: Option<f64>,
        animate: Option<bool>,
    ) -> PyResult<Vec<PyLine>> {
        let data = Data::from_plot_args(args)?;
        check_animate(animate, data.z.as_deref(), "lines")?;
        data.check_lengths()?;
        check_alpha(alpha)?;
        for (name, value) in [
            ("linewidth", linewidth),
            ("markersize", markersize),
            ("markeredgewidth", markeredgewidth),
        ] {
            if value.is_some_and(|v| v < 0.0) {
                return Err(PyValueError::new_err(format!(
                    "{name} must not be negative"
                )));
            }
        }
        let format = fmt.map(parse::<LineFormat>).transpose()?;
        let color = color.map(|c| c.to_color()).transpose()?;
        let linestyle = linestyle.map(parse_linestyle).transpose()?;
        let marker = marker.map(parse_marker).transpose()?;
        let markerfacecolor = markerfacecolor.map(|c| c.to_color()).transpose()?;
        let markeredgecolor = markeredgecolor.map(|c| c.to_color()).transpose()?;

        self.with(py, |axes| {
            set_animation(axes, animate);
            let line = match data.z {
                Some(z) => axes.plot3d(data.x, data.y, z),
                None => axes.plot(data.x, data.y),
            };
            apply(line, format, Line::format);
            apply(line, color, Line::color);
            apply(line, linestyle, Line::linestyle);
            match marker {
                Some(Some(marker)) => {
                    line.marker(marker);
                }
                Some(None) => {
                    line.remove_marker();
                }
                None => {}
            }
            apply(line, linewidth, Line::linewidth);
            apply(line, markersize, Line::markersize);
            apply(line, markerfacecolor, Line::markerfacecolor);
            apply(line, markeredgecolor, Line::markeredgecolor);
            apply(line, markeredgewidth, Line::markeredgewidth);
            apply(line, alpha, Line::alpha);
            apply(line, label.map(|l| l.0), Line::label);
            apply(line, zorder, Line::zorder);
            Ok(vec![PyLine {
                at: self.last_artist(py, axes),
            }])
        })
    }

    /// Vertical bars of `height` at the positions `x`: numbers, or names of
    /// categories, placed in the order they are first given and labeled on
    /// the axis.
    ///
    /// `width` is the size of the bars along x and `bottom` where they
    /// start, one value or one for each bar, as for stacking bars. `offset`
    /// shifts them along x, as for bars side by side at the same positions.
    /// `color` is one color or one for each bar.
    #[pyo3(signature = (
        x, height, /, *, width=0.8, bottom=None, offset=0.0, color=None, edgecolor=None,
        linewidth=None, alpha=None, label=None, zorder=None,
    ))]
    #[allow(clippy::too_many_arguments)]
    fn bar(
        &self,
        py: Python<'_>,
        x: PositionsArg,
        height: Floats,
        width: f64,
        bottom: Option<NumberArg>,
        offset: f64,
        color: Option<ColorsArg>,
        edgecolor: Option<ColorArg>,
        linewidth: Option<f64>,
        alpha: Option<f64>,
        label: Option<TextArg>,
        zorder: Option<f64>,
    ) -> PyResult<PyBar> {
        let args = BarArgs {
            thickness: width,
            base: bottom,
            offset,
            color,
            edgecolor,
            linewidth,
            alpha,
            label,
            zorder,
        };
        self.add_bars(py, BarOrientation::Vertical, x, height.0, args)
    }

    /// Horizontal bars of `width` at the positions `y`. `height` is their
    /// size along y and `left` where they start; the rest is as for `bar`.
    #[pyo3(signature = (
        y, width, /, *, height=0.8, left=None, offset=0.0, color=None, edgecolor=None,
        linewidth=None, alpha=None, label=None, zorder=None,
    ))]
    #[allow(clippy::too_many_arguments)]
    fn barh(
        &self,
        py: Python<'_>,
        y: PositionsArg,
        width: Floats,
        height: f64,
        left: Option<NumberArg>,
        offset: f64,
        color: Option<ColorsArg>,
        edgecolor: Option<ColorArg>,
        linewidth: Option<f64>,
        alpha: Option<f64>,
        label: Option<TextArg>,
        zorder: Option<f64>,
    ) -> PyResult<PyBar> {
        let args = BarArgs {
            thickness: height,
            base: left,
            offset,
            color,
            edgecolor,
            linewidth,
            alpha,
            label,
            zorder,
        };
        self.add_bars(py, BarOrientation::Horizontal, y, width.0, args)
    }

    /// 3D bars over the grid of `x` and `y`: `z[j][i]` high at `(x[i], y[j])`,
    /// so `z` has a row for each y. `x` and `y` are numbers, or names of
    /// categories as for `bar`.
    ///
    /// `width` and `depth` are the sizes of the bars along x and y, and
    /// `bottom` where they start on z. `color` colors every bar, and `cmap`
    /// colors each by its height, through `norm` between `vmin` and `vmax`.
    /// `shade` darkens the sides. `animate` is as for `scatter`.
    #[pyo3(signature = (
        x, y, z, /, *, width=0.8, depth=0.8, bottom=0.0, color=None, cmap=None, norm=None,
        vmin=None, vmax=None, shade=true, edgecolor=None, linewidth=None, alpha=None,
        label=None, zorder=None, animate=None,
    ))]
    #[allow(clippy::too_many_arguments)]
    fn bar3d(
        &self,
        py: Python<'_>,
        x: PositionsArg,
        y: PositionsArg,
        z: Vec<Floats>,
        width: f64,
        depth: f64,
        bottom: f64,
        color: Option<ColorArg>,
        cmap: Option<&str>,
        norm: Option<&str>,
        vmin: Option<f64>,
        vmax: Option<f64>,
        shade: bool,
        edgecolor: Option<ColorArg>,
        linewidth: Option<f64>,
        alpha: Option<f64>,
        label: Option<TextArg>,
        zorder: Option<f64>,
        animate: Option<bool>,
    ) -> PyResult<PyBar3D> {
        let z: Vec<Vec<f64>> = z.into_iter().map(|row| row.0).collect();
        if z.len() != y.len() {
            return Err(PyValueError::new_err(format!(
                "z must have a row for each y: {} rows, got {}",
                y.len(),
                z.len()
            )));
        }
        if let Some((j, row)) = z.iter().enumerate().find(|(_, row)| row.len() != x.len()) {
            return Err(PyValueError::new_err(format!(
                "each row of z must have a height for each x: {}, got {} in row {j}",
                x.len(),
                row.len()
            )));
        }
        if color.is_some() && cmap.is_some() {
            return Err(PyValueError::new_err("give 'color' or 'cmap', not both"));
        }
        check_not_negative("width", Some(width))?;
        check_not_negative("depth", Some(depth))?;
        check_not_negative("linewidth", linewidth)?;
        check_alpha(alpha)?;
        let color = color.map(|c| c.to_color()).transpose()?;
        let cmap = cmap.map(Colormap::named).transpose()?;
        let norm = norm.map(parse::<Norm>).transpose()?;
        let edgecolor = edgecolor.map(|c| c.to_color()).transpose()?;

        self.with(py, |axes| {
            set_animation(axes, animate);
            let x = x.on(axes.xaxis());
            let y = y.on(axes.yaxis());
            let bars = axes.bar3d(x, y, z);
            bars.width(width).depth(depth).bottom(bottom).shade(shade);
            apply(bars, color, Bar3D::color);
            apply(bars, cmap, Bar3D::cmap);
            apply(bars, norm, Bar3D::norm);
            apply(bars, vmin, Bar3D::vmin);
            apply(bars, vmax, Bar3D::vmax);
            apply(bars, edgecolor, Bar3D::edgecolor);
            apply(bars, linewidth, Bar3D::linewidth);
            apply(bars, alpha, Bar3D::alpha);
            apply(bars, label.map(|l| l.0), Bar3D::label);
            apply(bars, zorder, Bar3D::zorder);
            Ok(PyBar3D {
                at: self.last_artist(py, axes),
            })
        })
    }

    #[pyo3(signature = (left=None, right=None))]
    fn set_xlim(&self, py: Python<'_>, left: Option<LimArg>, right: Option<f64>) -> PyResult<()> {
        let (min, max) = limits(left, right)?;
        self.with(py, |axes| {
            axes.set_xlim(min, max);
            Ok(())
        })
    }

    #[pyo3(signature = (bottom=None, top=None))]
    fn set_ylim(&self, py: Python<'_>, bottom: Option<LimArg>, top: Option<f64>) -> PyResult<()> {
        let (min, max) = limits(bottom, top)?;
        self.with(py, |axes| {
            axes.set_ylim(min, max);
            Ok(())
        })
    }

    #[pyo3(signature = (bottom=None, top=None))]
    fn set_zlim(&self, py: Python<'_>, bottom: Option<LimArg>, top: Option<f64>) -> PyResult<()> {
        let (min, max) = limits(bottom, top)?;
        self.with(py, |axes| {
            axes.set_zlim(min, max);
            Ok(())
        })
    }

    /// The x view limits, autoscaled from the data where not set.
    fn get_xlim(&self, py: Python<'_>) -> PyResult<(f64, f64)> {
        self.with(py, |axes| Ok(axes.get_xlim()))
    }

    fn get_ylim(&self, py: Python<'_>) -> PyResult<(f64, f64)> {
        self.with(py, |axes| Ok(axes.get_ylim()))
    }

    fn get_zlim(&self, py: Python<'_>) -> PyResult<(f64, f64)> {
        self.with(py, |axes| Ok(axes.get_zlim()))
    }

    /// `'linear'` or `'log'`.
    fn set_xscale(&self, py: Python<'_>, value: &str) -> PyResult<()> {
        let scale = parse::<Scale>(value)?;
        self.with(py, |axes| {
            axes.set_xscale(scale);
            Ok(())
        })
    }

    fn set_yscale(&self, py: Python<'_>, value: &str) -> PyResult<()> {
        let scale = parse::<Scale>(value)?;
        self.with(py, |axes| {
            axes.set_yscale(scale);
            Ok(())
        })
    }

    fn set_zscale(&self, py: Python<'_>, value: &str) -> PyResult<()> {
        let scale = parse::<Scale>(value)?;
        self.with(py, |axes| {
            axes.set_zscale(scale);
            Ok(())
        })
    }

    #[pyo3(signature = (xlabel, *, labelpad=None, fontsize=None, color=None, fontweight=None))]
    fn set_xlabel(
        &self,
        py: Python<'_>,
        xlabel: TextArg,
        labelpad: Option<f64>,
        fontsize: Option<f64>,
        color: Option<ColorArg>,
        fontweight: Option<&str>,
    ) -> PyResult<()> {
        self.with(py, |axes| {
            if let Some(pad) = labelpad {
                axes.xaxis().set_labelpad(pad);
            }
            style_label(axes.set_xlabel(xlabel.0), fontsize, color, fontweight)
        })
    }

    #[pyo3(signature = (ylabel, *, labelpad=None, fontsize=None, color=None, fontweight=None))]
    fn set_ylabel(
        &self,
        py: Python<'_>,
        ylabel: TextArg,
        labelpad: Option<f64>,
        fontsize: Option<f64>,
        color: Option<ColorArg>,
        fontweight: Option<&str>,
    ) -> PyResult<()> {
        self.with(py, |axes| {
            if let Some(pad) = labelpad {
                axes.yaxis().set_labelpad(pad);
            }
            style_label(axes.set_ylabel(ylabel.0), fontsize, color, fontweight)
        })
    }

    #[pyo3(signature = (zlabel, *, labelpad=None, fontsize=None, color=None, fontweight=None))]
    fn set_zlabel(
        &self,
        py: Python<'_>,
        zlabel: TextArg,
        labelpad: Option<f64>,
        fontsize: Option<f64>,
        color: Option<ColorArg>,
        fontweight: Option<&str>,
    ) -> PyResult<()> {
        self.with(py, |axes| {
            if let Some(pad) = labelpad {
                axes.zaxis().set_labelpad(pad);
            }
            style_label(axes.set_zlabel(zlabel.0), fontsize, color, fontweight)
        })
    }

    #[pyo3(signature = (label, *, fontsize=None, color=None, fontweight=None))]
    fn set_title(
        &self,
        py: Python<'_>,
        label: TextArg,
        fontsize: Option<f64>,
        color: Option<ColorArg>,
        fontweight: Option<&str>,
    ) -> PyResult<()> {
        self.with(py, |axes| {
            style_label(axes.set_title(label.0), fontsize, color, fontweight)
        })
    }

    /// Ticks at fixed positions, optionally with labels.
    #[pyo3(signature = (ticks, labels=None))]
    fn set_xticks(
        &self,
        py: Python<'_>,
        ticks: Vec<f64>,
        labels: Option<Vec<TextArg>>,
    ) -> PyResult<()> {
        let labels = labels.map(texts);
        check_tick_labels(&ticks, labels.as_deref())?;
        self.with(py, |axes| {
            axes.set_xticks(ticks);
            if let Some(labels) = labels {
                axes.set_xticklabels(labels);
            }
            Ok(())
        })
    }

    #[pyo3(signature = (ticks, labels=None))]
    fn set_yticks(
        &self,
        py: Python<'_>,
        ticks: Vec<f64>,
        labels: Option<Vec<TextArg>>,
    ) -> PyResult<()> {
        let labels = labels.map(texts);
        check_tick_labels(&ticks, labels.as_deref())?;
        self.with(py, |axes| {
            axes.set_yticks(ticks);
            if let Some(labels) = labels {
                axes.set_yticklabels(labels);
            }
            Ok(())
        })
    }

    /// Labels for the ticks set by `set_xticks`.
    fn set_xticklabels(&self, py: Python<'_>, labels: Vec<TextArg>) -> PyResult<()> {
        self.with(py, |axes| {
            axes.set_xticklabels(texts(labels));
            Ok(())
        })
    }

    fn set_yticklabels(&self, py: Python<'_>, labels: Vec<TextArg>) -> PyResult<()> {
        self.with(py, |axes| {
            axes.set_yticklabels(texts(labels));
            Ok(())
        })
    }

    /// Show or hide grid lines; `axis` is `'both'`, `'x'` or `'y'`.
    #[pyo3(signature = (visible=true, *, axis="both"))]
    fn grid(&self, py: Python<'_>, visible: bool, axis: &str) -> PyResult<()> {
        let (x, y) = match axis {
            "both" => (true, true),
            "x" => (true, false),
            "y" => (false, true),
            _ => {
                return Err(PyValueError::new_err(format!(
                    "'{axis}' is not a valid axis; use 'both', 'x' or 'y'"
                )))
            }
        };
        self.with(py, |axes| {
            if x {
                axes.xaxis().grid(visible);
            }
            if y {
                axes.yaxis().grid(visible);
            }
            Ok(())
        })
    }

    /// Show a legend of the labeled scatter plots.
    #[pyo3(signature = (*, loc="best", frameon=true, title=None, fontsize=None, ncols=1))]
    fn legend(
        &self,
        py: Python<'_>,
        loc: &str,
        frameon: bool,
        title: Option<TextArg>,
        fontsize: Option<f64>,
        ncols: usize,
    ) -> PyResult<()> {
        let loc = parse::<LegendLoc>(loc)?;
        if ncols == 0 {
            return Err(PyValueError::new_err("ncols must be positive"));
        }
        self.with(py, |axes| {
            let legend = axes.legend();
            legend.loc(loc).frameon(frameon).ncols(ncols);
            if let Some(title) = title {
                legend.title(title.0);
            }
            if let Some(size) = fontsize {
                legend.fontsize(size);
            }
            Ok(())
        })
    }

    /// `'auto'`, `'equal'`, or how many times longer a unit on y is than on x.
    fn set_aspect(&self, py: Python<'_>, aspect: AspectArg) -> PyResult<()> {
        let aspect = match aspect {
            AspectArg::Name(name) => parse::<Aspect>(&name)?,
            AspectArg::Ratio(ratio) if ratio.is_finite() && ratio > 0.0 => Aspect::Ratio(ratio),
            AspectArg::Ratio(ratio) => {
                return Err(PyValueError::new_err(format!(
                    "aspect must be positive, got {ratio}"
                )))
            }
        };
        self.with(py, |axes| {
            axes.set_aspect(aspect);
            Ok(())
        })
    }

    /// Padding around the data when autoscaling, as a fraction of the data
    /// range: `margins(m)` for both axes, `margins(x, y)`, or by keyword.
    #[pyo3(signature = (*margins, x=None, y=None))]
    fn margins(
        &self,
        py: Python<'_>,
        margins: &Bound<'_, PyTuple>,
        x: Option<f64>,
        y: Option<f64>,
    ) -> PyResult<()> {
        let (x, y) = match (margins.len(), x, y) {
            (0, x, y) => (x, y),
            (1, None, None) => {
                let m = margins.get_item(0)?.extract::<f64>()?;
                (Some(m), Some(m))
            }
            (2, None, None) => (
                Some(margins.get_item(0)?.extract::<f64>()?),
                Some(margins.get_item(1)?.extract::<f64>()?),
            ),
            _ => {
                return Err(PyValueError::new_err(
                    "give one or two margins, or 'x' and 'y' by keyword, not both",
                ))
            }
        };
        if x.into_iter().chain(y).any(|m| m <= -0.5) {
            return Err(PyValueError::new_err("margins must be greater than -0.5"));
        }
        self.with(py, |axes| {
            if let Some(x) = x {
                axes.xaxis().set_margin(x);
            }
            if let Some(y) = y {
                axes.yaxis().set_margin(y);
            }
            Ok(())
        })
    }

    fn set_facecolor(&self, py: Python<'_>, color: ColorArg) -> PyResult<()> {
        let color = color.to_color()?;
        self.with(py, |axes| {
            axes.set_facecolor(color);
            Ok(())
        })
    }

    fn set_frame_on(&self, py: Python<'_>, b: bool) -> PyResult<()> {
        self.with(py, |axes| {
            axes.set_frame_on(b);
            Ok(())
        })
    }

    /// Hide the frame, ticks, tick labels and axis labels.
    fn set_axis_off(&self, py: Python<'_>) -> PyResult<()> {
        self.with(py, |axes| {
            show_axis(axes, false);
            Ok(())
        })
    }

    /// Undo `set_axis_off`.
    fn set_axis_on(&self, py: Python<'_>) -> PyResult<()> {
        self.with(py, |axes| {
            show_axis(axes, true);
            Ok(())
        })
    }

    /// The direction 3D axes are seen from, in degrees; matplotlib's defaults
    /// where not given.
    #[pyo3(signature = (elev=None, azim=None))]
    fn view_init(&self, py: Python<'_>, elev: Option<f64>, azim: Option<f64>) -> PyResult<()> {
        self.with(py, |axes| {
            axes.view_init(elev.unwrap_or(30.0), azim.unwrap_or(-60.0));
            Ok(())
        })
    }

    /// How 3D axes turn in SVG output: a turn every `period` seconds, or
    /// still with `None`. Negative periods turn clockwise.
    #[pyo3(signature = (period=12.0, *, frames=72))]
    fn set_rotation(&self, py: Python<'_>, period: Option<f64>, frames: usize) -> PyResult<()> {
        let rotation = match period {
            None => None,
            Some(period) if period != 0.0 && period.is_finite() && frames > 0 => {
                Some(Rotation { period, frames })
            }
            Some(_) => {
                return Err(PyValueError::new_err(
                    "period must be a nonzero number of seconds, and frames positive",
                ))
            }
        };
        self.with(py, |axes| {
            axes.set_rotation(rotation);
            Ok(())
        })
    }

    #[getter]
    fn figure(&self, py: Python<'_>) -> Py<PyFigure> {
        self.figure.clone_ref(py)
    }

    fn __repr__(&self) -> String {
        format!("<Axes {}>", self.index)
    }
}

fn show_axis(axes: &mut Axes, visible: bool) {
    axes.xaxis().set_visible(visible);
    axes.yaxis().set_visible(visible);
    axes.zaxis().set_visible(visible);
    axes.set_frame_on(visible);
}

fn check_tick_labels(ticks: &[f64], labels: Option<&[String]>) -> PyResult<()> {
    match labels {
        Some(labels) if labels.len() != ticks.len() => Err(PyValueError::new_err(format!(
            "there are {} ticks, but {} labels",
            ticks.len(),
            labels.len()
        ))),
        _ => Ok(()),
    }
}

/// Call `setter` on `target` if `value` was given.
fn apply<A, T>(target: &mut A, value: Option<T>, setter: impl Fn(&mut A, T) -> &mut A) {
    if let Some(value) = value {
        setter(target, value);
    }
}

/// Where an artist is: the `artist`-th of the `axes`-th axes of a figure.
struct ArtistRef {
    figure: Py<PyFigure>,
    generation: u64,
    axes: usize,
    artist: usize,
}

impl ArtistRef {
    /// Run `f` on the artist, which is an `A`.
    fn with<A: Artist, R>(&self, py: Python<'_>, f: impl FnOnce(&mut A) -> R) -> PyResult<R> {
        let mut fig = self.figure.bind(py).try_borrow_mut()?;
        let axes = fig.axes_mut(self.generation, self.axes)?;
        let artist = axes
            .artist_mut::<A>(self.artist)
            .expect("the handle points to an artist of its type");
        Ok(f(artist))
    }
}

/// A line, returned in a list by `Axes.plot`.
#[pyclass(name = "Line", module = "sakz")]
pub struct PyLine {
    at: ArtistRef,
}

impl PyLine {
    fn with<R>(&self, py: Python<'_>, f: impl FnOnce(&mut Line) -> R) -> PyResult<R> {
        self.at.with(py, f)
    }
}

#[pymethods]
impl PyLine {
    fn get_label(&self, py: Python<'_>) -> PyResult<Option<String>> {
        self.with(py, |l| Artist::label(l).map(str::to_owned))
    }

    fn set_label(&self, py: Python<'_>, label: TextArg) -> PyResult<()> {
        self.with(py, |l| {
            l.label(label.0);
        })
    }

    fn set_color(&self, py: Python<'_>, color: ColorArg) -> PyResult<()> {
        let color = color.to_color()?;
        self.with(py, |l| {
            l.color(color);
        })
    }

    fn set_linewidth(&self, py: Python<'_>, w: f64) -> PyResult<()> {
        if w < 0.0 {
            return Err(PyValueError::new_err("linewidth must not be negative"));
        }
        self.with(py, |l| {
            l.linewidth(w);
        })
    }

    fn set_linestyle(&self, py: Python<'_>, ls: &str) -> PyResult<()> {
        let dash = parse_linestyle(ls)?;
        self.with(py, |l| {
            l.linestyle(dash);
        })
    }

    fn set_marker(&self, py: Python<'_>, marker: &str) -> PyResult<()> {
        let marker = parse_marker(marker)?;
        self.with(py, |l| match marker {
            Some(marker) => {
                l.marker(marker);
            }
            None => {
                l.remove_marker();
            }
        })
    }

    fn set_markersize(&self, py: Python<'_>, sz: f64) -> PyResult<()> {
        if sz < 0.0 {
            return Err(PyValueError::new_err("markersize must not be negative"));
        }
        self.with(py, |l| {
            l.markersize(sz);
        })
    }

    fn set_alpha(&self, py: Python<'_>, alpha: f64) -> PyResult<()> {
        check_alpha(Some(alpha))?;
        self.with(py, |l| {
            l.alpha(alpha);
        })
    }

    fn set_zorder(&self, py: Python<'_>, level: f64) -> PyResult<()> {
        self.with(py, |l| {
            l.zorder(level);
        })
    }

    fn __len__(&self, py: Python<'_>) -> PyResult<usize> {
        self.with(py, |l| l.len())
    }

    fn __repr__(&self, py: Python<'_>) -> PyResult<String> {
        self.with(py, |l| format!("<Line of {} points>", l.len()))
    }
}

/// A scatter plot, returned by `Axes.scatter`.
#[pyclass(name = "Scatter", module = "sakz")]
pub struct PyScatter {
    at: ArtistRef,
}

impl PyScatter {
    fn with<R>(&self, py: Python<'_>, f: impl FnOnce(&mut Scatter) -> R) -> PyResult<R> {
        self.at.with(py, f)
    }
}

#[pymethods]
impl PyScatter {
    fn get_label(&self, py: Python<'_>) -> PyResult<Option<String>> {
        self.with(py, |s| Artist::label(s).map(str::to_owned))
    }

    fn set_label(&self, py: Python<'_>, label: TextArg) -> PyResult<()> {
        self.with(py, |s| {
            s.label(label.0);
        })
    }

    fn set_alpha(&self, py: Python<'_>, alpha: f64) -> PyResult<()> {
        check_alpha(Some(alpha))?;
        self.with(py, |s| {
            s.alpha(alpha);
        })
    }

    fn set_cmap(&self, py: Python<'_>, cmap: &str) -> PyResult<()> {
        let cmap = Colormap::named(cmap)?;
        self.with(py, |s| {
            s.cmap(cmap);
        })
    }

    /// The values mapped to the ends of the colormap.
    #[pyo3(signature = (vmin=None, vmax=None))]
    fn set_clim(&self, py: Python<'_>, vmin: Option<f64>, vmax: Option<f64>) -> PyResult<()> {
        self.with(py, |s| {
            apply(s, vmin, Scatter::vmin);
            apply(s, vmax, Scatter::vmax);
        })
    }

    fn set_zorder(&self, py: Python<'_>, level: f64) -> PyResult<()> {
        self.with(py, |s| {
            s.zorder(level);
        })
    }

    fn __len__(&self, py: Python<'_>) -> PyResult<usize> {
        self.with(py, |s| s.len())
    }

    fn __repr__(&self, py: Python<'_>) -> PyResult<String> {
        self.with(py, |s| format!("<Scatter of {} points>", s.len()))
    }
}

/// Bars, returned by `Axes.bar` and `Axes.barh`.
#[pyclass(name = "Bar", module = "sakz")]
pub struct PyBar {
    at: ArtistRef,
}

impl PyBar {
    fn with<R>(&self, py: Python<'_>, f: impl FnOnce(&mut Bar) -> R) -> PyResult<R> {
        self.at.with(py, f)
    }
}

#[pymethods]
impl PyBar {
    fn get_label(&self, py: Python<'_>) -> PyResult<Option<String>> {
        self.with(py, |b| Artist::label(b).map(str::to_owned))
    }

    fn set_label(&self, py: Python<'_>, label: TextArg) -> PyResult<()> {
        self.with(py, |b| {
            b.label(label.0);
        })
    }

    fn set_color(&self, py: Python<'_>, color: ColorArg) -> PyResult<()> {
        let color = color.to_color()?;
        self.with(py, |b| {
            b.color(color);
        })
    }

    fn set_alpha(&self, py: Python<'_>, alpha: f64) -> PyResult<()> {
        check_alpha(Some(alpha))?;
        self.with(py, |b| {
            b.alpha(alpha);
        })
    }

    fn set_zorder(&self, py: Python<'_>, level: f64) -> PyResult<()> {
        self.with(py, |b| {
            b.zorder(level);
        })
    }

    fn __len__(&self, py: Python<'_>) -> PyResult<usize> {
        self.with(py, |b| b.len())
    }

    fn __repr__(&self, py: Python<'_>) -> PyResult<String> {
        self.with(py, |b| format!("<Bar of {} bars>", b.len()))
    }
}

/// 3D bars, returned by `Axes.bar3d`.
#[pyclass(name = "Bar3D", module = "sakz")]
pub struct PyBar3D {
    at: ArtistRef,
}

impl PyBar3D {
    fn with<R>(&self, py: Python<'_>, f: impl FnOnce(&mut Bar3D) -> R) -> PyResult<R> {
        self.at.with(py, f)
    }
}

#[pymethods]
impl PyBar3D {
    fn get_label(&self, py: Python<'_>) -> PyResult<Option<String>> {
        self.with(py, |b| Artist::label(b).map(str::to_owned))
    }

    fn set_label(&self, py: Python<'_>, label: TextArg) -> PyResult<()> {
        self.with(py, |b| {
            b.label(label.0);
        })
    }

    fn set_color(&self, py: Python<'_>, color: ColorArg) -> PyResult<()> {
        let color = color.to_color()?;
        self.with(py, |b| {
            b.color(color);
        })
    }

    fn set_cmap(&self, py: Python<'_>, cmap: &str) -> PyResult<()> {
        let cmap = Colormap::named(cmap)?;
        self.with(py, |b| {
            b.cmap(cmap);
        })
    }

    /// The heights mapped to the ends of the colormap.
    #[pyo3(signature = (vmin=None, vmax=None))]
    fn set_clim(&self, py: Python<'_>, vmin: Option<f64>, vmax: Option<f64>) -> PyResult<()> {
        self.with(py, |b| {
            apply(b, vmin, Bar3D::vmin);
            apply(b, vmax, Bar3D::vmax);
        })
    }

    fn set_alpha(&self, py: Python<'_>, alpha: f64) -> PyResult<()> {
        check_alpha(Some(alpha))?;
        self.with(py, |b| {
            b.alpha(alpha);
        })
    }

    fn set_zorder(&self, py: Python<'_>, level: f64) -> PyResult<()> {
        self.with(py, |b| {
            b.zorder(level);
        })
    }

    fn __len__(&self, py: Python<'_>) -> PyResult<usize> {
        self.with(py, |b| b.len())
    }

    fn __repr__(&self, py: Python<'_>) -> PyResult<String> {
        self.with(py, |b| format!("<Bar3D of {} bars>", b.len()))
    }
}

/// A colorbar, returned by `Figure.colorbar`.
#[pyclass(name = "Colorbar", module = "sakz")]
pub struct PyColorbar {
    figure: Py<PyFigure>,
    generation: u64,
    axes: usize,
}

#[pymethods]
impl PyColorbar {
    #[pyo3(signature = (label, *, fontsize=None, color=None, fontweight=None))]
    fn set_label(
        &self,
        py: Python<'_>,
        label: TextArg,
        fontsize: Option<f64>,
        color: Option<ColorArg>,
        fontweight: Option<&str>,
    ) -> PyResult<()> {
        let mut fig = self.figure.bind(py).try_borrow_mut()?;
        let colorbar = fig
            .axes_mut(self.generation, self.axes)?
            .colorbar_mut()
            .ok_or_else(|| PyRuntimeError::new_err("the colorbar was removed"))?;
        style_label(colorbar.set_label(label.0), fontsize, color, fontweight)
    }
}

/// Paths and nodes in centimeters, built by `sakz.tikz.Canvas`, which
/// resolves coordinates and styles and passes plain points and options here.
#[pyclass(name = "Drawing", module = "sakz")]
pub struct PyDrawing {
    inner: Drawing,
}

/// A path segment from Python: a letter of SVG path data and its points, as
/// `("M", [x, y])`, `("L", [x, y])`, `("C", [x1, y1, x2, y2, x, y])` or `("Z", [])`.
fn segment(kind: &str, values: &[f64]) -> PyResult<Segment> {
    match (kind, values) {
        ("M", &[x, y]) => Ok(Segment::MoveTo((x, y))),
        ("L", &[x, y]) => Ok(Segment::LineTo((x, y))),
        ("C", &[ax, ay, bx, by, x, y]) => Ok(Segment::CurveTo((ax, ay), (bx, by), (x, y))),
        ("Z", &[]) => Ok(Segment::Close),
        _ => Err(PyValueError::new_err(format!(
            "invalid path segment {kind} {values:?}"
        ))),
    }
}

/// The stroke in `color`, or `None` for no color or no line style.
fn stroke(color: Option<ColorArg>, linewidth: f64, linestyle: &str) -> PyResult<Option<Stroke>> {
    check_linewidth(linewidth)?;
    let dash = parse_linestyle(linestyle)?;
    let (Some(color), Some(dash)) = (color, dash) else {
        return Ok(None);
    };
    Ok(Some(Stroke {
        color: color.to_color()?,
        width: linewidth,
        dash,
    }))
}

fn check_linewidth(linewidth: f64) -> PyResult<()> {
    if linewidth >= 0.0 && linewidth.is_finite() {
        Ok(())
    } else {
        Err(PyValueError::new_err(format!(
            "linewidth must be non-negative, got {linewidth}"
        )))
    }
}

#[pymethods]
impl PyDrawing {
    #[new]
    fn new() -> Self {
        Self {
            inner: Drawing::cm(),
        }
    }

    /// Add a path, stroked in `color` unless it is `None`, and filled with
    /// `fill` unless it is `None`.
    #[pyo3(signature = (segments, *, color, linewidth, linestyle, fill, arrows))]
    fn path(
        &mut self,
        segments: Vec<(String, Vec<f64>)>,
        color: Option<ColorArg>,
        linewidth: f64,
        linestyle: &str,
        fill: Option<ColorArg>,
        arrows: &str,
    ) -> PyResult<()> {
        let mut path = DrawPath::new();
        for (kind, values) in &segments {
            match segment(kind, values)? {
                Segment::MoveTo(p) => path.move_to(p),
                Segment::LineTo(p) => path.line_to(p),
                Segment::CurveTo(a, b, p) => path.curve_to(a, b, p),
                Segment::Close => path.close(),
            };
        }
        if let Some(stroke) = stroke(color, linewidth, linestyle)? {
            path.stroke(stroke);
        }
        if let Some(fill) = fill {
            path.fill(fill.to_color()?);
        }
        path.arrows(parse::<Arrows>(arrows)?);
        self.inner.add_path(path);
        Ok(())
    }

    /// Add a node, and return its index.
    #[pyo3(signature = (
        text, at, *, anchor, fontsize, color, shape, inner_sep, minimum_size,
        draw, linewidth, linestyle, fill,
    ))]
    #[allow(clippy::too_many_arguments)]
    fn node(
        &mut self,
        text: TextArg,
        at: (f64, f64),
        anchor: &str,
        fontsize: f64,
        color: ColorArg,
        shape: &str,
        inner_sep: Option<f64>,
        minimum_size: f64,
        draw: Option<ColorArg>,
        linewidth: f64,
        linestyle: &str,
        fill: Option<ColorArg>,
    ) -> PyResult<usize> {
        if !(fontsize > 0.0 && fontsize.is_finite()) {
            return Err(PyValueError::new_err(format!(
                "fontsize must be positive, got {fontsize}"
            )));
        }
        let mut node = Node::new(text.0, at);
        node.anchor(parse::<Anchor>(anchor)?)
            .fontsize(fontsize)
            .color(color.to_color()?)
            .shape(parse::<NodeShape>(shape)?)
            .minimum_size(minimum_size);
        if let Some(sep) = inner_sep {
            node.inner_sep(sep);
        }
        if let Some(stroke) = stroke(draw, linewidth, linestyle)? {
            node.draw(stroke);
        }
        if let Some(fill) = fill {
            node.fill(fill.to_color()?);
        }
        Ok(self.inner.add_node(node))
    }

    /// The point of node `index` named `anchor`.
    fn node_anchor(&self, index: usize, anchor: &str) -> PyResult<(f64, f64)> {
        let anchor = parse::<Anchor>(anchor)?;
        Ok(self
            .node_at(index)?
            .anchor_point(anchor, self.inner.points_per_unit()))
    }

    /// The point of the border of node `index` at `degrees` from its center.
    fn node_border_at(&self, index: usize, degrees: f64) -> PyResult<(f64, f64)> {
        Ok(self
            .node_at(index)?
            .border_at(degrees, self.inner.points_per_unit()))
    }

    /// The point of the border of node `index` toward `point`.
    fn node_border_toward(&self, index: usize, point: (f64, f64)) -> PyResult<(f64, f64)> {
        Ok(self
            .node_at(index)?
            .border_toward(point, self.inner.points_per_unit()))
    }

    /// A figure of the drawing at its own size, with `padding` points around it.
    #[pyo3(signature = (*, padding, dpi))]
    fn figure(&self, padding: f64, dpi: f64) -> PyResult<PyFigure> {
        check_dpi(dpi)?;
        let mut inner = Figure::from_drawing(self.inner.clone(), padding);
        inner.set_dpi(dpi);
        Ok(PyFigure {
            inner,
            generation: 0,
        })
    }
}

impl PyDrawing {
    fn node_at(&self, index: usize) -> PyResult<&Node> {
        self.inner
            .node(index)
            .ok_or_else(|| PyValueError::new_err(format!("no node with index {index}")))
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
    format: PreviewFormat,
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
fn preview_format(format: &str, max_svg_bytes: usize) -> PyResult<()> {
    let format = parse::<PreviewFormat>(format)?;
    *PREVIEW.lock().unwrap_or_else(|e| e.into_inner()) = Preview {
        format,
        max_svg_bytes,
    };
    Ok(())
}

#[pymodule]
mod _sakz {
    #[pymodule_export]
    use super::{
        preview_format, PyAxes, PyBar, PyBar3D, PyColorbar, PyDrawing, PyFigure, PyLine, PyScatter,
    };
}
