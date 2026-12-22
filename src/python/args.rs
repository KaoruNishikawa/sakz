//! Reading and checking the arguments of the Python API.

use pyo3::exceptions::{PyTypeError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::{PyBytes, PyMemoryView};

use crate::axis::{Axis, AxisName};
use crate::error::Error;
use crate::style::{Color, Dash, Marker};
use crate::text::{Label, RichText};
use crate::EdgeColor;

pub(super) fn parse<T: std::str::FromStr<Err = Error>>(s: &str) -> PyResult<T> {
    Ok(s.parse()?)
}

/// A color: a name or hex string, or an RGB(A) sequence of values in `0..=1`.
#[derive(FromPyObject)]
pub(super) enum ColorArg {
    Spec(String),
    Rgb([f64; 3]),
    Rgba([f64; 4]),
}

impl ColorArg {
    pub(super) fn to_color(&self) -> PyResult<Color> {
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

pub(super) fn colors(args: &[ColorArg]) -> PyResult<Vec<Color>> {
    args.iter().map(ColorArg::to_color).collect()
}

/// Text, with math between dollar signs that must typeset: invalid math
/// raises `ValueError`, as in matplotlib.
pub(super) struct TextArg(pub(super) String);

impl<'py> FromPyObject<'_, 'py> for TextArg {
    type Error = PyErr;

    fn extract(obj: Borrowed<'_, 'py, PyAny>) -> PyResult<Self> {
        let text: String = obj.extract()?;
        RichText::parse(text.as_str())?;
        Ok(TextArg(text))
    }
}

pub(super) fn texts(args: Vec<TextArg>) -> Vec<String> {
    args.into_iter().map(|t| t.0).collect()
}

/// A sequence of numbers.
///
/// Arrays such as numpy's are read through the buffer protocol: float64
/// arrays are copied in one go, and others converted by Python in C. Reading
/// them number by number would make a Python object for each.
pub(super) struct Floats(pub(super) Vec<f64>);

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
pub(super) enum NumberArg {
    One(f64),
    Many(Floats),
}

/// View limits of an axis, `(min, max)`, where `None` keeps a bound autoscaled.
pub(super) type Limits = (Option<f64>, Option<f64>);

#[derive(FromPyObject)]
pub(super) enum AspectArg {
    Ratio(f64),
    Name(String),
}

/// Apply matplotlib's text keyword arguments to a label.
pub(super) fn style_label(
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
    if let Some(weight) = fontweight {
        label.bold(parse_fontweight(weight)?);
    }
    Ok(())
}

/// Whether a matplotlib `fontweight` is bold.
pub(super) fn parse_fontweight(fontweight: &str) -> PyResult<bool> {
    match fontweight {
        "normal" => Ok(false),
        "bold" => Ok(true),
        other => Err(PyValueError::new_err(format!(
            "'{other}' is not a supported fontweight; use 'normal' or 'bold'"
        ))),
    }
}

/// The values given for the x, y and z axes, with their names. A method
/// that sets something on each axis given needs at least one.
pub(super) fn per_axis<T>(method: &str, values: [Option<T>; 3]) -> PyResult<Vec<(AxisName, T)>> {
    let given: Vec<(AxisName, T)> = AxisName::ALL
        .into_iter()
        .zip(values)
        .filter_map(|(name, value)| Some((name, value?)))
        .collect();
    if given.is_empty() {
        return Err(PyTypeError::new_err(format!(
            "{method} needs a value for at least one axis, as x=..., y=... or z=..."
        )));
    }
    Ok(given)
}

/// A per-point argument must have one value, or one value for each point.
pub(super) fn check_len(name: &str, len: usize, n: usize) -> PyResult<()> {
    if len == 1 || len == n {
        Ok(())
    } else {
        Err(PyValueError::new_err(format!(
            "'{name}' must have 1 or {n} elements, got {len}"
        )))
    }
}

pub(super) fn edge_arg(edgecolors: &Bound<'_, PyAny>, n: usize) -> PyResult<EdgeColor> {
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
pub(super) enum ColorsArg {
    One(ColorArg),
    Many(Vec<ColorArg>),
}

/// The colors of `n` items, from one color or one for each.
pub(super) fn colors_for(name: &str, arg: ColorsArg, n: usize) -> PyResult<Vec<Color>> {
    match arg {
        ColorsArg::One(color) => Ok(vec![color.to_color()?]),
        ColorsArg::Many(args) => {
            check_len(name, args.len(), n)?;
            colors(&args)
        }
    }
}

/// Positions of bars: numbers, or names of categories, placed on the axis
/// with `Axis::category_positions`.
#[derive(FromPyObject)]
pub(super) enum PositionsArg {
    Values(Floats),
    Names(Vec<String>),
}

impl PositionsArg {
    pub(super) fn len(&self) -> usize {
        match self {
            PositionsArg::Values(Floats(values)) => values.len(),
            PositionsArg::Names(names) => names.len(),
        }
    }

    /// The positions on `axis`, adding the names not yet on it.
    pub(super) fn on(self, axis: &mut Axis) -> Vec<f64> {
        match self {
            PositionsArg::Values(Floats(values)) => values,
            PositionsArg::Names(names) => axis.category_positions(names),
        }
    }
}

pub(super) fn check_not_negative(name: &str, value: Option<f64>) -> PyResult<()> {
    if value.is_some_and(|v| v < 0.0) {
        return Err(PyValueError::new_err(format!(
            "{name} must not be negative"
        )));
    }
    Ok(())
}

pub(super) fn check_alpha(alpha: Option<f64>) -> PyResult<()> {
    match alpha {
        Some(alpha) if !(0.0..=1.0).contains(&alpha) => Err(PyValueError::new_err(format!(
            "alpha must be within 0..1, got {alpha}"
        ))),
        _ => Ok(()),
    }
}

/// A line style, where `"None"`, `"none"`, `""` and `" "` mean no line, as
/// in matplotlib.
pub(super) fn parse_linestyle(linestyle: &str) -> PyResult<Option<Dash>> {
    match linestyle {
        "None" | "none" | "" | " " => Ok(None),
        _ => parse(linestyle).map(Some),
    }
}

/// A marker, where `"None"`, `"none"` and `""` mean no marker, as in matplotlib.
pub(super) fn parse_marker(marker: &str) -> PyResult<Option<Marker>> {
    match marker {
        "None" | "none" | "" => Ok(None),
        _ => parse(marker).map(Some),
    }
}

/// Call `setter` on `target` if `value` was given.
pub(super) fn apply<A, T>(target: &mut A, value: Option<T>, setter: impl Fn(&mut A, T) -> &mut A) {
    if let Some(value) = value {
        setter(target, value);
    }
}
